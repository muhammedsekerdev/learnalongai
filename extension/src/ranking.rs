//! The LearnAlongAI server (`server/`): the ranking, under a row of its own in the
//! view, and reports about questions. The ranking is optional: until the user
//! joins or asks to look, nothing is sent. Once joined, what's answered on the
//! cards goes there too, with the option clicked: the server checks it and
//! goes by the same rules. What was known before joining goes there first.
//! The server's own notes come back, with what was learned in other editors.
//!
//! The session's key is in the system keychain; `ranking.json` has the name
//! to show, the roadmap looked at and the answers that wait to be sent.

use learnalongai_engine::progress::{Asked, TopicProgress, Why};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;

use crate::{
    bindings::kuana::extension::{
        host,
        types::{PickItem, Tone, TreeItem},
    },
    cards, ninja,
    store::{self, App, CardState},
};

/// The row it opens under, and the kind of its rows with a menu.
pub const ROW: &str = "ranking";
pub const TIMER: &str = "sign-in";
/// Sends what waits to be sent.
pub const SYNC: &str = "sync";
/// Seconds until that's tried again without a connection.
const AGAIN: u32 = 300;
/// Seconds after which an agent's turn looks for what was learned elsewhere.
const FRESH: u64 = 600;
/// The most answers that wait; past it the oldest go.
const MOST_WAITING: usize = 500;
/// How often the server is asked whether the browser is done.
const ASK_EVERY: u32 = 3;
const KEY: &str = "ranking";

/// What's kept of the ranking between runs.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The GitHub name the user joined with.
    pub name: Option<String>,
    /// The roadmap whose ranking shows; none: all of them.
    pub track: Option<String>,
    /// Whether what was known before joining has been sent.
    brought: bool,
    /// Answers to send.
    waiting: Vec<Answer>,
}

#[derive(Default)]
pub struct Ranking {
    pub kept: Kept,
    signing_in: Option<Started>,
    shown: Option<Shown>,
    /// When the server's notes were last taken over, in seconds.
    fetched: Option<u64>,
}

impl Ranking {
    pub fn new(kept: Kept) -> Ranking {
        Ranking { kept, ..Default::default() }
    }
}

struct Shown {
    best: Vec<Standing>,
    mine: Option<Standing>,
}

#[derive(Deserialize)]
struct Started {
    id: String,
    secret: String,
    code: String,
}

#[derive(Deserialize)]
struct SignedIn {
    key: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    place: u32,
    git_hub_id: u64,
    name: String,
    score: u32,
}

/// An answer to a card, as the server takes it.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    topic: String,
    question: String,
    /// The option's place in the pack.
    choice: usize,
    about_code: bool,
    /// Whole days since 1970, UTC.
    day: i64,
}

/// What the server knows of the user.
#[derive(Deserialize)]
struct Known {
    topics: Vec<KnownTopic>,
}

#[derive(Deserialize)]
struct KnownTopic {
    id: String,
    step: u8,
    level: u8,
    last: i64,
    up: Option<i64>,
    questions: Vec<KnownQuestion>,
}

#[derive(Deserialize)]
struct KnownQuestion {
    id: String,
    known: bool,
    day: i64,
}

#[derive(Deserialize)]
struct Moved {
    to: u8,
}

// ---- The server ----

/// The server's address without its last slash. A key goes there, so only a
/// secure one, or the user's own computer.
fn server(app: &App) -> Result<String, String> {
    let address = app.text_setting("server").trim_end_matches('/').to_string();
    let own = address.strip_prefix("http://127.0.0.1").is_some_and(|rest| rest.is_empty() || rest.starts_with(':'));
    if address.is_empty() {
        Err(app.t("LearnAlongAI sunucusunun adresi ayarlarda boş", "The LearnAlongAI server's address is empty in the settings"))
    } else if own || address.starts_with("https://") {
        Ok(address)
    } else {
        Err(app.t("LearnAlongAI sunucusunun adresi https:// ile başlamalı", "The LearnAlongAI server's address must begin with https://"))
    }
}

/// Sends a request: the status and the body.
fn send(app: &App, method: &str, path: &str, key: Option<&str>, body: Option<serde_json::Value>) -> Result<(u16, Vec<u8>), String> {
    let mut headers = vec![("Accept".to_string(), "application/json".to_string())];
    if let Some(key) = key {
        headers.push(("Authorization".into(), format!("Bearer {key}")));
    }
    let body = body.map(|b| {
        headers.push(("Content-Type".into(), "application/json".into()));
        b.to_string().into_bytes()
    });
    let reply = host::http_request(method, &format!("{}{path}", server(app)?), &headers, body.as_deref())
        .map_err(|e| format!("{} ({e})", app.t("LearnAlongAI sunucusuna ulaşılamadı", "Couldn't reach the LearnAlongAI server")))?;
    match reply.status {
        429 => Err(app.t("Çok hızlı gidiyorsun, biraz sonra yeniden dene", "That's too fast: try again in a while")),
        status @ 500.. => Err(app.t(&format!("LearnAlongAI sunucusu hata verdi ({status})"), &format!("The LearnAlongAI server failed ({status})"))),
        status => Ok((status, reply.body)),
    }
}

/// As `send`, for the user who joined. A key the server no longer takes signs them out here too.
fn send_mine(app: &mut App, method: &str, path: &str, body: Option<serde_json::Value>) -> Result<(u16, Vec<u8>), String> {
    let key = host::secret_get(KEY);
    if let Some(key) = &key {
        let (status, body) = send(app, method, path, Some(key), body)?;
        if status != 401 {
            return Ok((status, body));
        }
    }
    forget(app)?;
    Err(app.t("Oturumun bitmiş. Sıralamaya yeniden gir.", "Your session has ended. Sign in to the ranking again."))
}

fn read<T: DeserializeOwned>(app: &App, body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body).map_err(|e| format!("{}: {e}", app.t("LearnAlongAI sunucusunun cevabı anlaşılmadı", "The LearnAlongAI server's answer doesn't read")))
}

fn unexpected(app: &App, status: u16) -> String {
    app.t(&format!("LearnAlongAI sunucusu beklenmeyen bir cevap verdi ({status})"), &format!("The LearnAlongAI server gave an unexpected answer ({status})"))
}

fn load(app: &mut App) -> Result<(), String> {
    let query = app.ranking.kept.track.as_ref().map(|t| format!("?track={t}")).unwrap_or_default();
    let (status, body) = send(app, "GET", &format!("/ranking{query}"), None, None)?;
    if status == 404 && app.ranking.kept.track.take().is_some() {
        // A roadmap the server doesn't know (yet).
        app.save_ranking()?;
        return load(app);
    }
    if status != 200 {
        return Err(unexpected(app, status));
    }
    let best = read(app, &body)?;
    let mine = match app.ranking.kept.name {
        Some(_) => match send_mine(app, "GET", &format!("/me{query}"), None)? {
            (200, body) => Some(read(app, &body)?),
            _ => None,
        },
        None => None,
    };
    app.ranking.shown = Some(Shown { best, mine });
    Ok(())
}

// ---- Joining and leaving ----

fn sign_in(app: &mut App) -> Result<(), String> {
    let (status, body) = send(app, "POST", "/sign-in", None, None)?;
    if status != 200 {
        return Err(unexpected(app, status));
    }
    let started: Started = read(app, &body)?;
    // It becomes part of an address a program is run with.
    if !started.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(unexpected(app, status));
    }
    app.ranking.signing_in = Some(started);
    host::set_timer(TIMER, ASK_EVERY, true);
    host::refresh(crate::VIEW, None);
    open_browser(app)
}

fn open_browser(app: &App) -> Result<(), String> {
    let Some(started) = &app.ranking.signing_in else { return Ok(()) };
    open_page(app, &format!("/sign-in/{}", started.id))
}

/// Opens a page of the server in the user's own browser.
fn open_page(app: &App, path: &str) -> Result<(), String> {
    open_address(app, &format!("{}{path}", server(app)?))
}

/// Opens an address in the user's own browser; when that can't be done here,
/// shows it to copy.
pub fn open_address(app: &App, address: &str) -> Result<(), String> {
    // Nothing a program could take for more than an address.
    let plain = address.starts_with("http") && address.chars().all(|c| c.is_ascii_alphanumeric() || "/:.-_~#?=&%+".contains(c));
    // Windows, Linux, macOS: only one of them is there. What it answers says
    // nothing (explorer's is 1 when all is well); the server knows.
    let opened = plain && ["explorer", "xdg-open", "open"].iter().any(|program| host::run_process(program, &[address.to_string()], None).is_ok());
    if !opened {
        host::ask_input(&app.t("Bu adresi tarayıcında aç", "Open this address in your browser"), address, false);
    }
    Ok(())
}

/// The timer: has the user finished in the browser?
pub fn check_sign_in(app: &mut App) -> Result<(), String> {
    let Some(started) = &app.ranking.signing_in else {
        host::clear_timer(TIMER);
        return Ok(());
    };
    let (path, secret) = (format!("/sign-in/{}/session", started.id), started.secret.clone());
    match send(app, "POST", &path, None, Some(json!({ "secret": secret }))) {
        // Not yet; or no connection just now, and the next time asks again.
        Ok((202, _)) | Err(_) => return Ok(()),
        Ok((200, body)) => {
            stop_waiting(app);
            let SignedIn { key, name } = read(app, &body)?;
            host::secret_set(KEY, Some(&key))?;
            app.ranking.kept.name = Some(name.clone());
            (app.ranking.kept.brought, app.ranking.shown, app.ranking.fetched) = (false, None, None);
            app.ranking.kept.waiting.clear();
            host::set_timer(SYNC, 1, false);
            app.save_ranking()?;
            host::notify(Tone::Success, &app.t(&format!("Sıralamaya @{name} olarak katıldın"), &format!("You joined the ranking as @{name}")), None);
        }
        Ok(_) => {
            stop_waiting(app);
            host::notify(Tone::Normal, &app.t("Sıralamaya giriş tamamlanmadı", "The sign-in wasn't finished"), None);
        }
    }
    host::refresh(crate::VIEW, None);
    Ok(())
}

fn stop_waiting(app: &mut App) {
    app.ranking.signing_in = None;
    host::clear_timer(TIMER);
}

/// Forgets who's signed in, on this computer.
fn forget(app: &mut App) -> Result<(), String> {
    host::secret_set(KEY, None)?;
    app.ranking.kept.name = None;
    (app.ranking.kept.brought, app.ranking.shown) = (false, None);
    app.ranking.kept.waiting.clear();
    app.save_ranking()?;
    host::refresh(crate::VIEW, None);
    Ok(())
}

pub fn command(app: &mut App, name: &str) -> Result<(), String> {
    match name {
        "rank-join" => sign_in(app),
        "rank-browser" => open_browser(app),
        "rank-privacy" => open_page(app, "/privacy/"),
        "rank-cancel" => {
            stop_waiting(app);
            host::refresh(crate::VIEW, None);
            Ok(())
        }
        "rank-refresh" => {
            if app.ranking.kept.name.is_some() {
                send_waiting(app)?;
                fetch(app)?;
            }
            load(app)?;
            host::refresh(crate::VIEW, None);
            Ok(())
        }
        "rank-track" => choose_track(app),
        "rank-me" => me(app),
        "rank-sign-out" => {
            if app.ranking.kept.name.is_none() {
                return Ok(());
            }
            // Signed out here even when the server can't be told.
            if let Some(key) = host::secret_get(KEY) {
                send(app, "DELETE", "/session", Some(&key), None).ok();
            }
            forget(app)
        }
        "rank-leave" => {
            let Some(name) = app.ranking.kept.name.clone() else { return Ok(()) };
            let sure = host::confirm(
                &app.t(&format!("@{name} sıralamadan silinsin mi?"), &format!("Remove @{name} from the ranking?")),
                &app.t("Sunucudaki puanın ve cevapların silinir, geri alınamaz. Bu bilgisayardaki ilerlemen kalır.", "Your score and answers on the server are deleted for good. Your progress on this computer stays."),
                &app.t("Sil", "Remove"),
            );
            if !sure {
                return Ok(());
            }
            match send_mine(app, "DELETE", "/me", None)? {
                (204, _) => forget(app),
                (status, _) => Err(unexpected(app, status)),
            }
        }
        _ => Ok(()),
    }
}

/// What can be done from the user's own row.
fn me(app: &mut App) -> Result<(), String> {
    let Some(name) = app.ranking.kept.name.clone() else { return Ok(()) };
    let row = |id: &str, label: String, detail: Option<String>| PickItem { id: id.into(), label, detail, icon: None };
    let items = [
        row("rank-refresh", app.t("Sıralamayı yenile", "Refresh the ranking"), None),
        row("rank-sign-out", app.t("Çıkış yap", "Sign out"), Some(app.t("puanın sıralamada kalır", "your score stays in the ranking"))),
        row("rank-leave", app.t("Sıralamadan ayrıl", "Leave the ranking"), Some(app.t("sunucudaki puanın silinir", "your score on the server is deleted"))),
        row("rank-privacy", app.t("Gizlilik", "Privacy"), Some(app.t("ne gönderilir, ne saklanır", "what is sent and kept"))),
    ];
    host::pick(&format!("@{name}"), &items).map_or(Ok(()), |picked| command(app, &picked))
}

fn choose_track(app: &mut App) -> Result<(), String> {
    let row = |id: &str, label: String| PickItem { id: id.into(), label, detail: None, icon: None };
    let mut items = vec![row("all", app.t("Hepsi", "All of them"))];
    items.extend(app.index.iter().flat_map(|i| &i.tracks).map(|t| row(&t.id, t.title.get(app.turkish()).to_string())));
    let Some(picked) = host::pick(&app.t("Hangi roadmap'in sıralaması?", "Which roadmap's ranking?"), &items) else { return Ok(()) };
    app.ranking.kept.track = (picked != "all").then_some(picked);
    app.save_ranking()?;
    load(app)?;
    host::refresh(crate::VIEW, None);
    Ok(())
}

// ---- Answers and reports ----

/// Notes an answer to a card for the ranking, for who joined it. It's sent
/// once the explanation shows.
pub fn note(app: &mut App, card: &CardState, choice: usize) -> Result<(), String> {
    if app.ranking.kept.name.is_none() {
        return Ok(());
    }
    let waiting = &mut app.ranking.kept.waiting;
    waiting.push(Answer { topic: card.topic.clone(), question: card.question.clone(), choice, about_code: card.why == Why::Code, day: store::today() });
    waiting.drain(..waiting.len().saturating_sub(MOST_WAITING));
    host::set_timer(SYNC, 1, false);
    app.save_ranking()
}

/// A window opened, or an agent began: sends what still waits, and looks for
/// what was learned in another editor since.
pub fn wake(app: &App) {
    let fresh = app.ranking.fetched.is_some_and(|at| store::now().saturating_sub(at) < FRESH);
    if app.ranking.kept.name.is_some() && !fresh {
        host::set_timer(SYNC, 2, false);
    }
}

/// The timer: sends what waits, and tries again later when that can't be done now.
pub fn sync(app: &mut App) -> Result<(), String> {
    if app.ranking.kept.name.is_none() {
        return Ok(());
    }
    match send_waiting(app).and_then(|moved_alike| if moved_alike && app.ranking.fetched.is_some() { Ok(()) } else { fetch(app) }) {
        Ok(()) => {}
        // The session has ended: the user should know.
        Err(e) if app.ranking.kept.name.is_none() => return Err(e),
        Err(_) => host::set_timer(SYNC, AGAIN, false),
    }
    // The view loads the new places when it's drawn.
    app.ranking.shown = None;
    host::refresh(crate::VIEW, None);
    Ok(())
}

/// Takes over the server's notes of what the user knows. Only once nothing
/// waits to be sent: they have it all then.
fn fetch(app: &mut App) -> Result<(), String> {
    let (status, body) = send_mine(app, "GET", "/me/progress", None)?;
    if status != 200 {
        return Err(unexpected(app, status));
    }
    let known: Known = read(app, &body)?;
    app.ranking.fetched = Some(store::now());
    let mut changed = false;
    for topic in known.topics {
        let theirs = TopicProgress { step: topic.step, last: topic.last, up: topic.up, level: topic.level, questions: topic.questions.into_iter().map(|q| (q.id, Asked { known: q.known, day: q.day })).collect() };
        if app.kept.progress.of(&topic.id) != theirs {
            app.kept.progress.topics.insert(topic.id, theirs);
            changed = true;
        }
    }
    if changed {
        app.save_kept()?;
        crate::progressed(app);
    }
    Ok(())
}

/// Whether every answer moved its topic to where it is here.
fn send_waiting(app: &mut App) -> Result<bool, String> {
    let mut alike = app.ranking.kept.brought;
    if !app.ranking.kept.brought {
        let topics = app.kept.progress.topics.iter().map(|(id, t)| {
            let questions: Vec<_> = t.questions.iter().map(|(id, q)| json!({ "id": id, "known": q.known, "day": q.day })).collect();
            json!({ "id": id, "step": t.step, "level": t.level, "last": t.last, "up": t.up, "questions": questions })
        });
        let body = json!({ "topics": topics.collect::<Vec<_>>() });
        match send_mine(app, "POST", "/me/progress", Some(body))?.0 {
            // The answers that wait are in it.
            204 => app.ranking.kept.waiting.clear(),
            status => return Err(unexpected(app, status)),
        }
        app.ranking.kept.brought = true;
        app.save_ranking()?;
    }
    while let Some(answer) = app.ranking.kept.waiting.first().cloned() {
        let body = serde_json::to_value(&answer).map_err(|e| e.to_string())?;
        match send_mine(app, "POST", "/answers", Some(body))? {
            (200, body) => alike &= read::<Moved>(app, &body)?.to == app.kept.progress.of(&answer.topic).step,
            // A question the server doesn't have (any more) can't count.
            (400 | 404, _) => {}
            (status, _) => return Err(unexpected(app, status)),
        }
        app.ranking.kept.waiting.remove(0);
        app.save_ranking()?;
    }
    Ok(alike)
}

/// Something is wrong with the question asked now: asks what, and tells
/// the server. It has the user's name only if they joined the ranking.
pub fn report(app: &App) -> Result<(), String> {
    let question = match (&app.exam, &app.card) {
        (Some(ninja::Shown::Question { question, .. }), _) => question.clone(),
        (None, Some(card)) => card.question.clone(),
        _ => return Ok(()),
    };
    let Some(note) = host::ask_input(&app.t("Bu soruda yanlış olan ne? (kısaca yaz)", "What's wrong with this question? (a few words)"), "", false) else { return Ok(()) };
    let note: String = note.trim().chars().take(1000).collect();
    if note.chars().count() < 3 {
        return Err(app.t("Şikayet gönderilmedi: ne olduğunu birkaç kelimeyle yaz", "Not sent: say what's wrong in a few words"));
    }
    let body = json!({ "question": question, "note": note, "language": if app.turkish() { "tr" } else { "en" } });
    match send(app, "POST", "/reports", host::secret_get(KEY).as_deref(), Some(body))?.0 {
        204 => {
            host::notify(Tone::Success, &app.t("Şikayetin iletildi, teşekkürler", "Your report was sent, thank you"), Some(&app.t("Soru düzeltilirse güncellemeyle sana da gelir.", "If the question is fixed, you get it with an update.")));
            Ok(())
        }
        404 => Err(app.t("Sunucu bu soruyu tanımıyor. Soruları güncelle.", "The server doesn't know this question. Update the questions.")),
        status => Err(unexpected(app, status)),
    }
}

// ---- In the view ----

/// The row the ranking opens under.
pub fn head(app: &App) -> TreeItem {
    let mine = app.ranking.shown.as_ref().and_then(|s| s.mine.as_ref()).filter(|m| m.score > 0);
    let detail = match (&app.ranking.kept.name, mine) {
        (_, Some(m)) => app.t(&format!("{}. sıra", m.place), &format!("place {}", m.place)),
        (Some(name), None) => format!("@{name}"),
        (None, _) => app.t("isteğe bağlı", "optional"),
    };
    TreeItem {
        id: ROW.into(),
        label: app.t("Sıralama", "Ranking"),
        detail: Some(detail),
        icon: Some("hash".into()),
        tone: Tone::Normal,
        kind: Some(ROW.into()),
        expandable: true,
        command: None,
    }
}

/// What's under it.
pub fn tree(app: &mut App) -> Vec<TreeItem> {
    // Only who joined is asked for without a click.
    let failed = if app.ranking.kept.name.is_some() && app.ranking.shown.is_none() { load(app).err() } else { None };
    let row = |id: &str, label: String, detail: Option<String>, icon: &str, tone: Tone, command: Option<&str>| TreeItem {
        id: id.into(),
        label,
        detail,
        icon: Some(icon.into()),
        tone,
        kind: None,
        expandable: false,
        command: command.map(str::to_string),
    };
    let mut items = Vec::new();
    if let Some(started) = &app.ranking.signing_in {
        items.push(row("code", app.t(&format!("Kod: {}", started.code), &format!("Code: {}", started.code)), Some(app.t("tarayıcıdakiyle aynı olmalı", "the browser must show the same")), "key", Tone::Warning, None));
        items.push(row("browser", app.t("Tarayıcıyı yeniden aç", "Open the browser again"), None, "external-link", Tone::Normal, Some("rank-browser")));
        items.push(row("cancel", app.t("Vazgeç", "Cancel"), None, "x", Tone::Muted, Some("rank-cancel")));
    } else if let Some(name) = &app.ranking.kept.name {
        let mine = app.ranking.shown.as_ref().and_then(|s| s.mine.as_ref());
        let detail = mine.map(|m| match m.score {
            0 => app.t("henüz puanın yok", "no points yet"),
            score => format!("{} · {}", app.t(&format!("{}. sıra", m.place), &format!("place {}", m.place)), cards::in_points(app, score)),
        });
        items.push(row("me", format!("@{name}"), detail, "circle-check", Tone::Success, Some("rank-me")));
    } else {
        items.push(row("join", app.t("GitHub ile katıl", "Join with GitHub"), Some(app.t("adın ve puanın herkese açık olur", "your name and score become public")), "link", Tone::Normal, Some("rank-join")));
        items.push(row("privacy", app.t("Gizlilik", "Privacy"), Some(app.t("ne gönderilir, ne saklanır", "what is sent and kept")), "shield-check", Tone::Muted, Some("rank-privacy")));
    }
    if let Some(failed) = failed {
        items.push(row("failed", failed, None, "triangle-alert", Tone::Warning, Some("rank-refresh")));
    }
    let Some(shown) = &app.ranking.shown else {
        if app.ranking.kept.name.is_none() {
            items.push(row("look", app.t("Sıralamaya bak", "Look at the ranking"), None, "eye", Tone::Normal, Some("rank-refresh")));
        }
        return items;
    };
    let track = app.ranking.kept.track.as_ref().map(|id| app.index.as_ref().and_then(|i| i.track(id)).map_or(id.as_str(), |t| t.title.get(app.turkish())).to_string());
    items.push(row("track", app.t("Roadmap", "Roadmap"), Some(track.unwrap_or_else(|| app.t("hepsi", "all of them"))), "folder-tree", Tone::Normal, Some("rank-track")));
    if shown.best.is_empty() {
        items.push(row("nobody", app.t("Burada henüz kimse yok", "Nobody is here yet"), None, "minus", Tone::Muted, None));
    }
    let me = shown.mine.as_ref().map(|m| m.git_hub_id);
    items.extend(shown.best.iter().map(|s| {
        let tone = if Some(s.git_hub_id) == me { Tone::Success } else { Tone::Normal };
        row(&format!("player:{}", s.git_hub_id), format!("{}. {}", s.place, s.name), Some(cards::in_points(app, s.score)), "hash", tone, None)
    }));
    items
}

/// Whether a command is the ranking's.
pub fn owns(name: &str) -> bool {
    name.starts_with("rank-")
}

pub fn load_kept() -> Result<Kept, String> {
    Ok(store::read(store::RANKING)?.unwrap_or_default())
}
