//! The LearnAlongAI server (`server/`): the ranking, under a row of its own in the
//! view, and reports about questions. The ranking is optional: until the user
//! joins or asks to look, nothing is sent. Once joined, what's answered on the
//! cards goes there too, with the option clicked: the server checks it and
//! goes by the same rules. What was known before joining goes there first.
//! The server's own notes come back, with what was learned in other editors.
//!
//! Badges are there too, for a GitHub profile: the server counts for them
//! what it saw itself, and shows one to others only once the user says so.
//!
//! The session's key is in the system keychain; `ranking.json` has the name
//! to show, the roadmap looked at and the answers that wait to be sent.

use learnalongai_engine::{
    packs::Both,
    progress::{Asked, Counted, Counts, TopicProgress, Why},
};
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
/// The row the badges are under, and what a badge's own row begins with.
pub const BADGES: &str = "badges";
const BADGE: &str = "badge:";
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
    /// Whether topics are asked again for badges, green ones too.
    repeat: bool,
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
    /// None from a server without them.
    badges: Option<Badges>,
    /// When the server's notes were last taken over, in seconds.
    fetched: Option<u64>,
}

impl Ranking {
    pub fn new(kept: Kept) -> Ranking {
        Ranking { kept, ..Default::default() }
    }
}

struct Badges {
    all: Vec<Badge>,
    counts: Counts,
}

/// A badge the user has or can get.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Badge {
    track: String,
    language: Option<String>,
    rank: String,
    title: Both,
    /// The day, as 2027-05-07; none on the way.
    earned_on: Option<String>,
    green: u32,
    topics: u32,
    percent: u32,
    public: bool,
    page: Option<String>,
    markdown: Option<Both>,
}

#[derive(Deserialize)]
struct MyBadges {
    badges: Vec<Badge>,
    topics: Vec<BadgeTopic>,
}

#[derive(Deserialize)]
struct BadgeTopic {
    id: String,
    #[serde(flatten)]
    counted: Counted,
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
    if app.ranking.kept.name.is_some() {
        load_badges(app)?;
    }
    app.ranking.shown = Some(Shown { best, mine });
    Ok(())
}

fn load_badges(app: &mut App) -> Result<(), String> {
    app.ranking.badges = match send_mine(app, "GET", "/me/badges", None)? {
        (200, body) => {
            let MyBadges { badges, topics } = read(app, &body)?;
            Some(Badges { all: badges, counts: topics.into_iter().map(|t| (t.id, t.counted)).collect() })
        }
        // A server from before there were any.
        _ => None,
    };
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
            (app.ranking.kept.repeat, app.ranking.badges) = (false, None);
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
    (app.ranking.kept.repeat, app.ranking.badges) = (false, None);
    (app.ranking.kept.brought, app.ranking.shown) = (false, None);
    app.ranking.kept.waiting.clear();
    app.save_ranking()?;
    host::refresh(crate::VIEW, None);
    Ok(())
}

pub fn command(app: &mut App, name: &str, target: Option<&str>) -> Result<(), String> {
    match name {
        "rank-badge" => badge(app, target.unwrap_or_default()),
        "rank-repeat" => repeat(app, !app.ranking.kept.repeat),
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
                &app.t("Sunucudaki puanın, cevapların ve rozetlerin silinir, geri alınamaz. Bu bilgisayardaki ilerlemen kalır.", "Your score, answers and badges on the server are deleted for good. Your progress on this computer stays."),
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
    host::pick(&format!("@{name}"), &items).map_or(Ok(()), |picked| command(app, &picked, None))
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

// ---- Badges ----

/// What the server counted for badges, for who wants repeats for them.
pub fn counts(app: &App) -> Option<&Counts> {
    app.ranking.badges.as_ref().filter(|_| app.ranking.kept.repeat).map(|b| &b.counts)
}

fn repeat(app: &mut App, on: bool) -> Result<(), String> {
    app.ranking.kept.repeat = on;
    app.save_ranking()?;
    host::refresh(crate::VIEW, None);
    Ok(())
}

impl Badge {
    fn id(&self) -> String {
        format!("{BADGE}{}/{}/{}", self.track, self.language.as_deref().unwrap_or_default(), self.rank)
    }

    /// "Middle · Backend Developer · C# / .NET".
    fn name(&self, app: &App) -> String {
        format!("{} · {}", app.rank_title(&self.rank), self.title.get(app.turkish()))
    }

    fn state(&self, app: &App) -> String {
        match &self.earned_on {
            Some(day) => app.t(&format!("kazanıldı · {day}"), &format!("earned · {day}")),
            None => app.t(&format!("yolunda · {}/{} konu · %{}", self.green, self.topics, self.percent), &format!("on the way · {}/{} topics · {}%", self.green, self.topics, self.percent)),
        }
    }
}

/// A click on a badge: shows it to everyone, with the line for a README, or
/// hides it again.
fn badge(app: &mut App, id: &str) -> Result<(), String> {
    let Some(badge) = app.ranking.badges.as_ref().and_then(|b| b.all.iter().find(|b| b.id() == id)).cloned() else { return Ok(()) };
    let name = badge.name(app);
    if !badge.public {
        let also = match badge.earned_on {
            Some(_) => app.t("kazandığın tarih", "the date you earned it"),
            None => app.t("ne kadar ilerlediğin", "how far you are"),
        };
        let sure = host::confirm(
            &app.t(&format!("{name} rozeti herkese açılsın mı?"), &format!("Show the badge {name} to everyone?")),
            &app.t(
                &format!("Herkes şunları görebilir: GitHub adın, GitHub Id'n, profil resmin, roadmap'in, kademen ve {also}. İstediğin zaman kapatabilirsin."),
                &format!("Everyone can see your GitHub name, GitHub ID, profile picture, roadmap, rank and {also}. You can hide it at any time."),
            ),
            &app.t("Herkese aç", "Show it"),
        );
        return if sure { show(app, &badge) } else { Ok(()) };
    }
    let row = |id: &str, label: String, detail: Option<String>| PickItem { id: id.into(), label, detail, icon: None };
    let items = [
        row("copy", app.t("README satırını göster", "Show the line for a README"), Some(app.t("kopyalayıp GitHub'a ekle", "copy it and add it on GitHub"))),
        row("page", app.t("Rozetin sayfasını aç", "Open the badge's page"), None),
        row("hide", app.t("Herkese kapat", "Hide it from everyone"), Some(app.t("adresi boş kalır", "its address becomes empty"))),
    ];
    match host::pick(&name, &items).as_deref() {
        Some("copy") => copy(app, &badge),
        Some("page") => badge.page.map_or(Ok(()), |page| open_address(app, &page)),
        Some("hide") => {
            let (status, _) = send_mine(app, "DELETE", &path(&badge), None)?;
            if status != 204 {
                return Err(unexpected(app, status));
            }
            host::notify(Tone::Success, &app.t("Rozetin artık herkese kapalı", "Your badge is hidden now"), Some(&app.t("GitHub, resmin eski kopyasını bir süre daha gösterebilir.", "GitHub may show an old copy of the picture for a while.")));
            again(app)
        }
        _ => Ok(()),
    }
}

fn path(badge: &Badge) -> String {
    let language = badge.language.as_ref().map(|l| format!("?language={l}")).unwrap_or_default();
    format!("/me/badges/{}/{}{language}", badge.track, badge.rank)
}

fn show(app: &mut App, badge: &Badge) -> Result<(), String> {
    let shown: Badge = match send_mine(app, "PUT", &path(badge), None)? {
        (200, body) => read(app, &body)?,
        (status, _) => return Err(unexpected(app, status)),
    };
    copy(app, &shown)?;
    if !app.ranking.kept.repeat {
        let sure = host::confirm(
            &app.t("Rozetin için tekrar soruları da gelsin mi?", "Ask you again for your badge too?"),
            &app.t(
                "Rozet için yalnızca sunucumuzun 1, 2, 4 … 32 gün arayla gördüğü doğru cevaplar sayılır. Açarsan burada yeşil olan konular da günü gelince yeniden sorulur.",
                "Badges count only the right answers our server saw 1, 2, 4 … 32 days apart. With this on, topics that are green here are asked again too when their day comes.",
            ),
            &app.t("Evet, sor", "Yes, ask me"),
        );
        if sure {
            repeat(app, true)?;
        }
    }
    again(app)
}

/// An extension can't reach the clipboard: the line is there to copy.
fn copy(app: &App, badge: &Badge) -> Result<(), String> {
    if let Some(markdown) = &badge.markdown {
        host::ask_input(&app.t("Bu satırı kopyala ve GitHub'daki README'ne yapıştır", "Copy this line into your README on GitHub"), markdown.get(app.turkish()), false);
    }
    Ok(())
}

/// The badges as they are now.
fn again(app: &mut App) -> Result<(), String> {
    load_badges(app)?;
    host::refresh(crate::VIEW, None);
    Ok(())
}

/// What's under the badges' row: those of the user's roadmaps, and every one
/// earned or shown.
pub fn badges(app: &App) -> Vec<TreeItem> {
    let Some(badges) = &app.ranking.badges else { return Vec::new() };
    let studied = |b: &Badge| app.chosen(&b.track).is_some_and(|c| app.language_of(c) == b.language.as_deref());
    let row = |id: String, label: String, detail: String, icon: &str, tone: Tone, command: &str| TreeItem {
        id,
        label,
        detail: Some(detail),
        icon: Some(icon.into()),
        tone,
        kind: None,
        expandable: false,
        command: Some(command.into()),
    };
    let mut items: Vec<TreeItem> = badges
        .all
        .iter()
        .filter(|b| b.public || b.earned_on.is_some() || studied(b))
        .map(|b| {
            let state = b.state(app);
            let detail = if b.public { app.t(&format!("herkese açık · {state}"), &format!("public · {state}")) } else { state };
            let (icon, tone) = if b.earned_on.is_some() { ("circle-check", Tone::Success) } else { ("tag", Tone::Normal) };
            row(b.id(), b.name(app), detail, icon, tone, "rank-badge")
        })
        .collect();
    let (on, icon) = if app.ranking.kept.repeat { (app.t("açık", "on"), "square-check") } else { (app.t("kapalı", "off"), "square") };
    items.push(row("repeat".into(), app.t("Rozet için tekrar sor", "Ask again for badges"), on, icon, Tone::Normal, "rank-repeat"));
    items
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

/// Whether the server's notes were taken over a short while ago.
fn fresh(app: &App) -> bool {
    app.ranking.fetched.is_some_and(|at| store::now().saturating_sub(at) < FRESH)
}

/// A window opened, or an agent began: sends what still waits, and looks for
/// what was learned in another editor since.
pub fn wake(app: &App) {
    if app.ranking.kept.name.is_some() && !fresh(app) {
        host::set_timer(SYNC, 2, false);
    }
}

/// The timer: sends what waits, and tries again later when that can't be done now.
pub fn sync(app: &mut App) -> Result<(), String> {
    if app.ranking.kept.name.is_none() {
        return Ok(());
    }
    match send_waiting(app).and_then(|moved_alike| if moved_alike && fresh(app) { Ok(()) } else { fetch(app) }) {
        // An answer may have counted for a badge.
        Ok(()) if app.ranking.kept.repeat => _ = load_badges(app),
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
    if let Some(badges) = &app.ranking.badges {
        let earned = badges.all.iter().filter(|b| b.earned_on.is_some()).count();
        let detail = app.t(&format!("{earned} kazanıldı"), &format!("{earned} earned"));
        items.push(TreeItem { expandable: true, ..row(BADGES, app.t("GitHub rozetleri", "GitHub badges"), Some(detail), "tag", Tone::Normal, None) });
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
