//! The ranking: optional, in a view of its own. Until the user joins or asks
//! to look, nothing is sent. The server (`server/`) asks these questions and
//! checks the answers itself, so its score isn't the one kept here.
//!
//! The session's key is in the system keychain; `ranking.json` has only the
//! name to show and the roadmap looked at.

use dojo_engine::packs::Both;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;

use crate::{
    bindings::kuana::extension::{
        host,
        types::{Card, CardChoice, PickItem, Tone, TreeItem},
    },
    cards,
    store::{self, App},
};

pub const VIEW: &str = "ranking";
pub const TIMER: &str = "sign-in";
/// Clicks on a ranking question's card begin with this.
const OPTION: &str = "rank:";
const MORE: &str = "rank-more";
const LATER: &str = "rank-later";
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
}

#[derive(Default)]
pub struct Ranking {
    pub kept: Kept,
    signing_in: Option<Started>,
    shown: Option<Shown>,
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

/// A question the server asked, on a session's card.
#[derive(Clone, Serialize, Deserialize)]
pub struct Asked {
    id: String,
    topic: Both,
    text: Both,
    code: Option<String>,
    options: Vec<Both>,
    /// The option clicked, and what the server said of it.
    #[serde(default)]
    answer: Option<(usize, Answer)>,
}

impl Asked {
    pub fn waiting(&self) -> bool {
        self.answer.is_none()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    right: bool,
    right_choice: usize,
    why: Both,
    docs: Vec<String>,
    points: i32,
    /// The day of the next repeat, "2027-01-02" (UTC).
    due: Option<String>,
}

// ---- The server ----

/// The server's address without its last slash. A key goes there, so only a
/// secure one, or the user's own computer.
fn server(app: &App) -> Result<String, String> {
    let address = app.text_setting("server").trim_end_matches('/').to_string();
    let own = address.strip_prefix("http://127.0.0.1").is_some_and(|rest| rest.is_empty() || rest.starts_with(':'));
    if address.is_empty() {
        Err(app.t("Sıralama sunucusu henüz yayında değil", "The ranking server isn't online yet"))
    } else if own || address.starts_with("https://") {
        Ok(address)
    } else {
        Err(app.t("Sıralama sunucusunun adresi https:// ile başlamalı", "The ranking server's address must begin with https://"))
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
        .map_err(|e| format!("{} ({e})", app.t("Sıralama sunucusuna ulaşılamadı", "Couldn't reach the ranking server")))?;
    match reply.status {
        429 => Err(app.t("Çok hızlı gidiyorsun, biraz sonra yeniden dene", "That's too fast: try again in a while")),
        status @ 500.. => Err(app.t(&format!("Sıralama sunucusu hata verdi ({status})"), &format!("The ranking server failed ({status})"))),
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
    serde_json::from_slice(body).map_err(|e| format!("{}: {e}", app.t("Sıralama sunucusunun cevabı anlaşılmadı", "The ranking server's answer doesn't read")))
}

fn unexpected(app: &App, status: u16) -> String {
    app.t(&format!("Sıralama sunucusu beklenmeyen bir cevap verdi ({status})"), &format!("The ranking server gave an unexpected answer ({status})"))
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
    host::refresh(VIEW, None);
    open_browser(app)
}

/// Opens the sign-in page in the user's own browser; when that can't be done
/// here, shows its address to copy.
fn open_browser(app: &App) -> Result<(), String> {
    let Some(started) = &app.ranking.signing_in else { return Ok(()) };
    let address = format!("{}/sign-in/{}", server(app)?, started.id);
    // Windows, Linux, macOS: only one of them is there. What it answers says
    // nothing (explorer's is 1 when all is well); the server knows.
    let opened = ["explorer", "xdg-open", "open"].iter().any(|program| host::run_process(program, std::slice::from_ref(&address), None).is_ok());
    if !opened {
        host::ask_input(&app.t("Bu adresi tarayıcında aç", "Open this address in your browser"), &address, false);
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
            app.ranking.shown = None;
            app.save_ranking()?;
            host::notify(Tone::Success, &app.t(&format!("Sıralamaya @{name} olarak katıldın"), &format!("You joined the ranking as @{name}")), None);
        }
        Ok(_) => {
            stop_waiting(app);
            host::notify(Tone::Normal, &app.t("Sıralamaya giriş tamamlanmadı", "The sign-in wasn't finished"), None);
        }
    }
    host::refresh(VIEW, None);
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
    app.ranking.shown = None;
    app.save_ranking()?;
    for state in app.sessions.by_id.values_mut() {
        state.ranked = None;
    }
    app.save_sessions()?;
    host::refresh(VIEW, None);
    Ok(())
}

pub fn command(app: &mut App, name: &str) -> Result<(), String> {
    match name {
        "rank-join" => sign_in(app),
        "rank-browser" => open_browser(app),
        "rank-cancel" => {
            stop_waiting(app);
            host::refresh(VIEW, None);
            Ok(())
        }
        "rank-refresh" => {
            load(app)?;
            host::refresh(VIEW, None);
            Ok(())
        }
        "rank-track" => choose_track(app),
        "rank-ask" => {
            let session = app.sessions.last.clone().ok_or_else(|| app.t("Önce bir ajan sohbeti aç ve bir şey yaz: sorular onun altında çıkar", "Open an agent session and send a prompt first: questions show under it"))?;
            ask(app, &session)
        }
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

fn choose_track(app: &mut App) -> Result<(), String> {
    let row = |id: &str, label: String| PickItem { id: id.into(), label, detail: None, icon: None };
    let mut items = vec![row("all", app.t("Hepsi", "All of them"))];
    items.extend(app.index.iter().flat_map(|i| &i.tracks).map(|t| row(&t.id, t.title.get(app.turkish()).to_string())));
    let Some(picked) = host::pick(&app.t("Hangi roadmap'in sıralaması?", "Which roadmap's ranking?"), &items) else { return Ok(()) };
    app.ranking.kept.track = (picked != "all").then_some(picked);
    app.save_ranking()?;
    load(app)?;
    host::refresh(VIEW, None);
    Ok(())
}

// ---- Questions ----

fn ask(app: &mut App, session: &str) -> Result<(), String> {
    if app.kept.tracks.is_empty() {
        return Err(app.t("Önce bir roadmap seç", "Choose a roadmap first"));
    }
    let roadmaps: Vec<_> = app.kept.tracks.iter().map(|c| json!({ "track": c.track, "language": app.language_of(c), "rank": c.rank })).collect();
    let body = json!({ "roadmaps": roadmaps, "off": app.kept.off });
    match send_mine(app, "POST", "/questions/next", Some(body))? {
        (200, body) => {
            let asked = read(app, &body)?;
            app.session(session).ranked = Some(asked);
            app.save_sessions()?;
            crate::show(app, session)
        }
        (204, _) => {
            host::notify(Tone::Normal, &app.t("Bugünlük sıralama sorusu kalmadı", "No more ranking questions for today"), Some(&app.t("Tekrarların günü gelince yeniden sorulur.", "Repeats come back on their day.")));
            Ok(())
        }
        (status, _) => Err(unexpected(app, status)),
    }
}

/// A click on the card of a ranking question.
pub fn answered(app: &mut App, session: &str, choice: &str) -> Result<(), String> {
    if choice == MORE {
        return ask(app, session);
    }
    if choice == LATER {
        // It stays open on the server, and comes first the next time.
        app.session(session).ranked = None;
        app.save_sessions()?;
        return crate::show(app, session);
    }
    let Some(picked) = choice.strip_prefix(OPTION).and_then(|n| n.parse::<usize>().ok()) else { return Ok(()) };
    let Some(asked) = app.session(session).ranked.clone().filter(Asked::waiting) else { return Ok(()) };
    match send_mine(app, "POST", &format!("/questions/{}/answer", asked.id), Some(json!({ "choice": picked })))? {
        (200, body) => {
            let answer = read(app, &body)?;
            app.session(session).ranked = Some(Asked { answer: Some((picked, answer)), ..asked });
            app.save_sessions()?;
            // The view loads the new places when it's drawn.
            app.ranking.shown = None;
            host::refresh(VIEW, None);
            crate::show(app, session)
        }
        // Answered already, perhaps on another computer.
        (404 | 409, _) => ask(app, session),
        (status, _) => Err(unexpected(app, status)),
    }
}

pub fn card(app: &App, asked: &Asked) -> Card {
    let turkish = app.turkish();
    let mut text = cards::plain(asked.text.get(turkish));
    if let Some(code) = &asked.code {
        text.push_str(&format!("\n\n```\n{code}\n```"));
    }
    let choice = |id: &str, label: String, tone| CardChoice { id: id.into(), label, tone };
    let choices = asked.options.iter().enumerate().map(|(ix, option)| {
        let (mark, tone) = match &asked.answer {
            Some((_, answer)) if ix == answer.right_choice => ("✓ ", Tone::Success),
            Some((picked, _)) if ix == *picked => ("✗ ", Tone::Error),
            Some(_) => ("", Tone::Muted),
            None => ("", Tone::Normal),
        };
        choice(&format!("{OPTION}{ix}"), format!("{mark}{}", option.get(turkish)), tone)
    });
    let note = asked.answer.as_ref().map(|(_, answer)| {
        let head = if answer.right { app.t("Doğru.", "Right.") } else { app.t("Yanlış.", "Not quite.") };
        let points = cards::in_points(app, answer.points.unsigned_abs());
        let mut parts = Vec::new();
        match answer.points {
            1.. => parts.push(format!("**+{points}**")),
            0 => {}
            _ => parts.push(format!("**−{points}**")),
        }
        if let Some(due) = &answer.due {
            parts.push(app.t(&format!("Sonraki tekrar: {due}"), &format!("Next repeat: {due}")));
        }
        if let Some(url) = answer.docs.first() {
            parts.push(format!("[{}]({url})", app.t("Resmi doküman", "Official documentation")));
        }
        format!("**{head}** {}\n\n{}", cards::plain(answer.why.get(turkish)), parts.join(" · "))
    });
    let more = choice(MORE, app.t("Bir sıralama sorusu daha", "Another ranking question"), Tone::Normal);
    let later = |done: bool| choice(LATER, if done { app.t("Bitti", "Done") } else { app.t("Sonra", "Later") }, Tone::Muted);
    Card {
        title: asked.topic.get(turkish).to_string(),
        detail: Some(app.t("sıralama sorusu", "ranking question")),
        text,
        code_title: None,
        code: vec![],
        choices: choices.collect(),
        note,
        actions: if asked.waiting() { vec![later(false)] } else { vec![more, later(true)] },
    }
}

// ---- The view ----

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
        items.push(row("me", format!("@{name}"), detail, "circle-check", Tone::Success, None));
        items.push(row("ask", app.t("Sıralama sorusu sor", "Ask me a ranking question"), None, "play", Tone::Normal, Some("rank-ask")));
    } else {
        items.push(row("join", app.t("GitHub ile katıl", "Join with GitHub"), Some(app.t("yalnızca adın alınır", "only your name is taken")), "link", Tone::Normal, Some("rank-join")));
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
