//! LearnAlongAI in Kuana: asks about the code an agent is writing, in Kuana's own view
//! and panel, and brings each topic back until it's known. The rules are in
//! `learnalongai-engine`; here they meet Kuana.
//!
//! - `store`: what's kept in the extension's folder (progress, packs);
//! - `cards`: the question, its answer, and the skill tree;
//! - `code`: what an agent changed in a file;
//! - `ninja`: the Ninja exam;
//! - `ranking`: the server: the optional ranking, and reports about questions;
//! - this file: what happens when.
//!
//! Build: `cargo build --release --target wasm32-wasip2`, then copy
//! `target/wasm32-wasip2/release/learnalongai.wasm` to `kuana.wasm` beside
//! `extension.toml`.

// The bindings' own functions have as many arguments as the calls do.
#[allow(clippy::too_many_arguments)]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "extension", pub_export_macro: true });
}

mod cards;
mod code;
mod ninja;
mod ranking;
mod store;

use learnalongai_engine::{
    choose, matching,
    packs::Index,
    progress::{GREEN, REPEATS, Why},
};
use bindings::{
    Event, Guest, TreeItem, export,
    kuana::extension::{
        host,
        types::{PanelContent, PickItem, Status, Tone},
    },
};
use serde::Deserialize;
use store::{App, CardState, Chosen, Code};

const VIEW: &str = "skills";
const PANEL: &str = "question";
/// Before the name of a language that isn't ready.
const SOON: &str = "soon:";
/// The timer that brings the questions up to date, once a day.
const UPDATE: &str = "update";
/// How long the agent has to write something to ask about, before a repeat or
/// the next basic question is asked instead.
const WAIT_FOR_CODE: u32 = 12;
/// The most files of a turn looked at when it ends.
const FILES: usize = 10;

struct LearnAlongAI;

fn timer(session: &str) -> String {
    format!("ask:{session}")
}

/// Shows the question as it is now, wherever it's showing.
fn show(app: &App) {
    if app.open
        && let Some(card) = cards::of(app)
    {
        host::show_panel(PANEL, Some(&format!("{} · {}", card.title, card.detail)), &PanelContent::Text(cards::panel(app, &card)));
    }
    progressed(app);
}

type Question = (String, String, Why);

/// Makes this the question asked now. False when there's none to ask.
fn put(app: &mut App, pick: Option<Question>, code: Option<Code>, open: bool) -> bool {
    let Some((topic, question, why)) = pick else { return false };
    let Some(options) = app.question(&topic, &question).map(|q| q.options.len()) else { return false };
    app.exam = None;
    app.open = open;
    app.card = Some(CardState { topic, question, why, order: store::shuffled(options), picked: None, moved: None, code });
    show(app);
    true
}

/// A question for an agent's session: it waits until the user opens it.
fn offer(app: &mut App, session: &str, pick: Option<Question>, code: Option<Code>) {
    if !put(app, pick, code, false) {
        return;
    }
    app.asked.insert(session.to_string());
    if let Some(card) = cards::of(app).filter(|_| app.setting("announce")) {
        host::notify(Tone::Normal, &app.t(&format!("Soru hazır: {}", card.title), &format!("A question is ready: {}", card.title)), Some(&app.t("Açmak için durum çubuğunda LearnAlongAI'a tıkla.", "Click LearnAlongAI in the status bar to open it.")));
    }
}

fn picked(pick: Option<choose::Pick>) -> Option<Question> {
    pick.map(|p| (p.topic.id.clone(), p.question.id.clone(), p.why))
}

/// The next question, about `about` when that has a topic that's on.
fn next(app: &App, about: &[(String, f32)]) -> Option<Question> {
    picked(choose::next_with_badges(&app.on(), about, &app.kept.progress, ranking::counts(app), store::today()))
}

/// Whether nothing may take the question's place: an exam that waits for its
/// answer, or a question the user has open.
fn busy(app: &App) -> bool {
    app.exam.as_ref().is_some_and(ninja::Shown::waiting) || app.open && unanswered(app)
}

fn unanswered(app: &App) -> bool {
    app.exam.is_none() && app.card.as_ref().is_some_and(|c| c.picked.is_none())
}

fn asks(app: &App, session: &str) -> bool {
    app.setting("questions") && !app.kept.tracks.is_empty() && !app.asked.contains(session) && !busy(app)
}

fn started(app: &mut App, session: &str) {
    app.complete();
    update_later(app);
    ranking::wake(app);
    app.asked.remove(session);
    if app.exam.as_ref().is_some_and(|exam| !exam.waiting()) {
        // How it ended has been read.
        (app.exam, app.open) = (None, false);
    }
    if asks(app, session) {
        host::set_timer(&timer(session), WAIT_FOR_CODE, false);
    }
}

/// An agent changed a file: asks about that, when there's something to ask.
fn edited(app: &mut App, session: &str, path: &str) {
    if !asks(app, session) {
        return;
    }
    let pieces = code::changed(path);
    let about = code::topics(app, path, &pieces);
    let Some(pick) = next(app, &about).filter(|(_, _, why)| *why == Why::Code) else { return };
    let code = app.topic(&pick.0).and_then(|topic| code::about(topic, path, &pieces));
    offer(app, session, Some(pick), code);
}

/// Nothing written to ask about in time (or by the end): a repeat, or the
/// next question from the basics up. One still waiting for its answer stays.
fn ask_anything(app: &mut App, session: &str) {
    if asks(app, session) && !unanswered(app) {
        let pick = next(app, &[]);
        offer(app, session, pick, None);
    }
}

fn finished(app: &mut App, session: &str, files: &[String]) {
    host::clear_timer(&timer(session));
    // Not every agent says when it edits; at the end Kuana knows the files.
    for path in files.iter().take(FILES) {
        edited(app, session, path);
    }
    ask_anything(app, session);
}

/// A click on an option or an action of the question.
fn answered(app: &mut App, choice: &str) -> Result<(), String> {
    if choice == cards::REPORT {
        return ranking::report(app);
    }
    if choice.starts_with(ninja::CLICK) {
        return ninja::answered(app, choice);
    }
    let Some(card) = app.card.clone() else { return Ok(()) };
    if let Some(option) = choice.strip_prefix("option:").and_then(|n| n.parse::<usize>().ok()) {
        if card.picked.is_some() {
            return Ok(());
        }
        let Some((level, right)) = app.question(&card.topic, &card.question).map(|q| (q.level, q.answer == option)) else { return Ok(()) };
        let moved = app.kept.progress.answer(&card.topic, &card.question, level, right, card.why, store::today());
        app.save_kept()?;
        app.card = Some(CardState { picked: Some(option), moved: Some(moved), ..card.clone() });
        app.open = true;
        ranking::note(app, &card, option)?;
        if moved.to == GREEN && moved.from < GREEN {
            let title = app.topic(&card.topic).map(|t| t.title.get(app.turkish()).to_string()).unwrap_or_default();
            host::notify(Tone::Success, &app.t(&format!("{title} yeşil oldu!"), &format!("{title} is green!")), Some(&app.t(&format!("{REPEATS} tekrarın hepsini bildin. Konu tamamlandı."), &format!("You knew all {REPEATS} repeats. The topic is done."))));
        }
        show(app);
        return Ok(());
    }
    match choice {
        // Not answered: nothing noted, so it comes again.
        "later" | "done" => {
            (app.card, app.open) = (None, false);
            progressed(app);
        }
        "open" => return card.code.map_or(Ok(()), |code| host::open_file(&code.path, Some(code.line))),
        "docs" => {
            let url = app.topic(&card.topic).and_then(|t| t.docs.first()).cloned();
            return url.map_or(Ok(()), |url| ranking::open_address(app, &url));
        }
        "more" => {
            // Another about the same code when there is one.
            let about = card.code.as_ref().map(|c| matching::in_code(&app.packs, code::extension_of(&c.path), &c.added())).unwrap_or_default();
            let pick = next(app, &about);
            let code = card.code.filter(|_| pick.as_ref().is_some_and(|(_, _, why)| *why == Why::Code));
            if !put(app, pick, code, true) {
                nothing_left(app);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Opens the question that waits, or asks one.
fn ask(app: &mut App) -> Result<(), String> {
    if app.kept.tracks.is_empty() {
        choose_track(app, None)?;
    }
    app.complete();
    if app.shown().is_some_and(|c| app.track_of(c).is_none()) {
        // It says why the questions can't come.
        app.download_index()?;
    }
    if unanswered(app) || app.exam.as_ref().is_some_and(ninja::Shown::waiting) {
        app.open = true;
        show(app);
        return Ok(());
    }
    let pick = next(app, &[]);
    if !put(app, pick, None, true) && !app.kept.tracks.is_empty() {
        nothing_left(app);
    }
    Ok(())
}

/// A click on the status bar: opens the question; when it's open, gives what
/// can be answered to it. The list is only for that: see `cards`.
fn status_clicked(app: &mut App) -> Result<(), String> {
    let Some(card) = cards::of(app).filter(|_| app.open) else { return ask(app) };
    let choice = host::pick(&card.title, &cards::picks(&card));
    choice.map_or(Ok(()), |choice| answered(app, &choice))
}

fn nothing_left(app: &App) {
    host::notify(Tone::Normal, &app.t("Bugünlük sorulacak soru kalmadı", "No more questions for today"), Some(&app.t("Yanlış bildiklerin yarın yeniden gelir.", "The ones you missed come back tomorrow.")));
}

/// Shows what the user knows now.
fn progressed(app: &App) {
    host::refresh(VIEW, None);
    status(app);
}

/// Turkish to English and back, everywhere it shows.
fn speak(app: &mut App) -> Result<(), String> {
    app.kept.english = Some(app.turkish());
    app.save_kept()?;
    show(app);
    Ok(())
}

fn update_later(app: &App) {
    if app.stale() {
        host::set_timer(UPDATE, 3, false);
    }
}

/// The timer: the newest questions. Without a connection, those there are go on.
fn update(app: &mut App) -> Result<(), String> {
    if app.stale() && app.download_index().and_then(|()| app.download_packs()).is_ok() {
        app.save_kept()?;
        progressed(app);
    }
    Ok(())
}

fn status(app: &App) {
    let due = choose::due(&app.on(), &app.kept.progress, store::today()).len();
    let (text, tone, does) = if app.kept.tracks.is_empty() {
        (app.t("LearnAlongAI · roadmap seç", "LearnAlongAI · choose a roadmap"), Tone::Normal, app.t("roadmap seç", "choose a roadmap"))
    } else if unanswered(app) || app.exam.as_ref().is_some_and(ninja::Shown::waiting) {
        match app.open {
            true => (app.t("LearnAlongAI · cevapla", "LearnAlongAI · answer"), Tone::Warning, app.t("şıkları göster", "show the options")),
            false => (app.t("LearnAlongAI · soru hazır", "LearnAlongAI · a question"), Tone::Warning, app.t("soruyu aç", "open the question")),
        }
    } else if due > 0 {
        (app.t(&format!("LearnAlongAI · {due} tekrar"), &format!("LearnAlongAI · {due} to repeat")), Tone::Normal, app.t("soru sor", "ask me a question"))
    } else {
        ("LearnAlongAI".into(), Tone::Normal, app.t("soru sor", "ask me a question"))
    };
    let status = Status { text, icon: Some("bolt".into()), tone, tooltip: Some(format!("LearnAlongAI: {does}")) };
    host::set_status("question", Some(&status));
}

fn item(id: &str, label: &str, detail: Option<String>) -> PickItem {
    PickItem { id: id.into(), label: label.into(), detail, icon: None }
}

/// The roadmap a row or a command's target stands for: the one it names, else
/// the one shown.
fn meant(app: &App, target: Option<&str>) -> Option<Chosen> {
    let named = target.and_then(|t| ["track:", "language:", "ninja:"].iter().find_map(|kind| t.strip_prefix(kind)));
    named.map_or_else(|| app.shown(), |id| app.chosen(id)).cloned()
}

/// Adds a roadmap: asks for it, its language if it has them and how far, and
/// downloads only what those need. One that's there already is changed.
fn choose_track(app: &mut App, target: Option<&str>) -> Result<(), String> {
    if let Some(chosen) = target.and_then(|t| t.strip_prefix("track:")).and_then(|id| app.chosen(id)).cloned() {
        return change_track(app, &chosen);
    }
    app.download_index()?;
    let turkish = app.turkish();
    let index = app.index.clone().ok_or("no index")?;
    let topics = |n: usize| Some(app.t(&format!("{n} konu"), &format!("{n} topics")));
    let tracks: Vec<PickItem> = index
        .tracks
        .iter()
        .map(|t| {
            if let Some(chosen) = app.chosen(&t.id) {
                let title = app.title_of(chosen).unwrap_or_default();
                let rank = app.rank_title(&chosen.rank);
                let detail = app.t(&format!("{rank} · açık, düzenle"), &format!("{rank} · on, change it"));
                return PickItem { icon: Some("check".into()), ..item(&t.id, &title, Some(detail)) };
            }
            let detail = if t.languages.is_empty() { topics(index.topics(&t.id, None, "senior").len()) } else { Some(app.t("dilini sen seçersin", "you choose its language")) };
            item(&t.id, t.title.get(turkish), detail)
        })
        .collect();
    let ask = if app.kept.tracks.is_empty() { app.t("Hangi roadmap?", "Which roadmap?") } else { app.t("Roadmap ekle ya da açık olanı düzenle", "Add a roadmap, or change one that's on") };
    let Some(track) = host::pick(&ask, &tracks) else { return Ok(()) };
    if let Some(chosen) = app.chosen(&track).cloned() {
        return change_track(app, &chosen);
    }
    let Some(language) = pick_language(app, &index, &track) else { return Ok(()) };
    let Some(rank) = pick_rank(app, &index, &track, language.as_deref()) else { return Ok(()) };
    app.choose(Chosen { track, language, rank })?;
    progressed(app);
    Ok(())
}

/// What can be done with a roadmap that's on.
fn change_track(app: &mut App, chosen: &Chosen) -> Result<(), String> {
    let Some((_, track)) = app.track_of(chosen) else { return Ok(()) };
    let mut items = vec![item("rank", &app.t("Kademeyi değiştir", "Change the rank"), Some(app.rank_title(&chosen.rank)))];
    if !track.languages.is_empty() {
        items.push(item("language", &app.t("Dili değiştir", "Change the language"), None));
    }
    items.push(item("ninja", &app.t("Ninja sınavı", "Ninja exam"), Some(ninja::detail(app, chosen))));
    if app.kept.tracks.len() > 1 {
        items.push(item("drop-track", &app.t("Bırak", "Stop it"), Some(app.t("ilerlemen kalır", "your progress stays"))));
    }
    let Some(picked) = host::pick(&app.title_of(chosen).unwrap_or_default(), &items) else { return Ok(()) };
    command(app, &picked, Some(&format!("track:{}", chosen.track)))
}

fn drop_track(app: &mut App, target: Option<&str>) -> Result<(), String> {
    let Some(chosen) = meant(app, target) else { return Ok(()) };
    if app.kept.tracks.len() < 2 {
        host::notify(Tone::Normal, &app.t("Bu tek roadmap'in", "This is your only roadmap"), Some(&app.t("Bırakmadan önce başka bir roadmap ekle.", "Add another before you stop it.")));
        return Ok(());
    }
    let title = app.title_of(&chosen).unwrap_or_default();
    app.drop_track(&chosen.track)?;
    host::notify(Tone::Normal, &app.t(&format!("{title} bırakıldı"), &format!("Stopped {title}")), Some(&app.t("İlerlemen duruyor. Yeniden eklersen kaldığın yerden sürer.", "Your progress is kept. Add it again to go on from there.")));
    progressed(app);
    Ok(())
}

/// The language for a roadmap: Some(None) for none of them (or when it has
/// none), None when the user chose nothing.
fn pick_language(app: &App, index: &Index, track: &str) -> Option<Option<String>> {
    let track = index.track(track)?;
    if track.languages.is_empty() {
        return Some(None);
    }
    let languages = track.languages.iter().filter_map(|id| index.track(id));
    let mut items: Vec<PickItem> = languages
        .map(|t| {
            let n = index.topics(&t.id, None, "senior").len();
            item(&t.id, t.language_name().get(app.turkish()), Some(app.t(&format!("{n} konu eklenir"), &format!("adds {n} topics"))))
        })
        .collect();
    items.extend(track.soon.iter().map(|name| item(&format!("{SOON}{name}"), name, Some(app.t("hazırlanıyor", "being written")))));
    items.push(item("none", &app.t("Dil seçmeden", "Without a language"), Some(app.t("yalnızca ortak konular", "only the shared topics"))));
    let picked = host::pick(&app.t("Hangi dille çalışıyorsun?", "Which language do you work in?"), &items)?;
    if let Some(name) = picked.strip_prefix(SOON) {
        soon(app, name);
        return None;
    }
    Some((picked != "none").then_some(picked))
}

fn soon(app: &App, name: &str) {
    host::notify(
        Tone::Normal,
        &app.t(&format!("{name} soruları hazırlanıyor"), &format!("The questions for {name} are being written")),
        Some(&app.t("O gelene kadar ortak konularla çalışabilirsin.", "Until then you can study the shared topics.")),
    );
}

fn pick_rank(app: &App, index: &Index, track: &str, language: Option<&str>) -> Option<String> {
    let ranks = index.ranks.iter().filter(|r| r.exam.is_none());
    let items: Vec<PickItem> = ranks
        .map(|r| {
            let n = index.topics(track, language, &r.id).len();
            item(&r.id, r.title.get(app.turkish()), Some(app.t(&format!("{n} konu"), &format!("{n} topics"))))
        })
        .collect();
    host::pick(&app.t("Hedefin hangi kademe?", "Which rank are you after?"), &items)
}

/// Changes a roadmap's language.
fn choose_language(app: &mut App, target: Option<&str>) -> Result<(), String> {
    let Some(chosen) = meant(app, target) else { return choose_track(app, None) };
    // The newest languages, when there's a connection.
    app.download_index().ok();
    let Some((index, track)) = app.track_of(&chosen).map(|(i, t)| (i.clone(), t.clone())) else { return Ok(()) };
    if track.languages.is_empty() {
        host::notify(Tone::Normal, &app.t("Bu roadmap'in dili sabit", "This roadmap has one language"), Some(&app.t("Dil seçmek için Backend Developer'ı seç.", "Choose Backend Developer to pick a language.")));
        return Ok(());
    }
    let Some(language) = pick_language(app, &index, &track.id) else { return Ok(()) };
    app.choose(Chosen { language, ..chosen })?;
    progressed(app);
    Ok(())
}

/// Changes how far a roadmap goes; `target` is one of its ranks, or the
/// roadmap.
fn choose_rank(app: &mut App, target: Option<&str>) -> Result<(), String> {
    let clicked = target.and_then(|t| t.strip_prefix("rank:")?.split_once('/'));
    let chosen = clicked.map_or_else(|| meant(app, target), |(track, _)| app.chosen(track).cloned());
    let Some(chosen) = chosen else { return choose_track(app, None) };
    let Some((index, track)) = app.track_of(&chosen).map(|(i, t)| (i.clone(), t.clone())) else { return Ok(()) };
    let Some(rank) = clicked.map(|(_, rank)| rank.to_string()).or_else(|| pick_rank(app, &index, &track.id, app.language_of(&chosen))) else { return Ok(()) };
    app.choose(Chosen { rank, ..chosen })?;
    progressed(app);
    Ok(())
}

/// The topics an item of the view stands for.
fn topics_under(app: &App, item: &str) -> Vec<String> {
    if let Some(topic) = item.strip_prefix("topic:") {
        return vec![topic.to_string()];
    }
    let wanted = app.wanted();
    app.branches().find(|(pack, b)| item == format!("branch:{}/{}", pack.id, b.id)).map(|(_, b)| b.topics.iter().map(|t| t.id.clone()).filter(|id| wanted.contains(id)).collect()).unwrap_or_default()
}

fn command(app: &mut App, name: &str, target: Option<&str>) -> Result<(), String> {
    let under = target.map(|t| topics_under(app, t)).unwrap_or_default();
    match name {
        _ if ranking::owns(name) => return ranking::command(app, name, target),
        cards::SPEAK => return speak(app),
        "choose-track" => return choose_track(app, target),
        "drop-track" => return drop_track(app, target),
        "language" => return choose_language(app, target),
        "rank" => return choose_rank(app, target),
        "ninja" => return ninja::command(app, target),
        "update" => {
            app.download_index()?;
            if !app.kept.tracks.is_empty() {
                app.download_packs()?;
            }
            host::notify(Tone::Success, &app.t("Sorular güncel", "The questions are up to date"), None);
        }
        "ask" => return ask(app),
        "status" => return status_clicked(app),
        "answer" => return match target {
            Some(choice) => answered(app, choice),
            None => status_clicked(app),
        },
        "ask-topic" => {
            let pick = under.first().and_then(|id| app.topic(id)).and_then(|t| picked(choose::from_topic(t, &app.kept.progress, store::today())));
            if !put(app, pick, None, true) {
                nothing_left(app);
            }
            return Ok(());
        }
        "turn-off" => app.kept.off.extend(under),
        "turn-on" => app.kept.off.retain(|id| !under.contains(id)),
        "only" if !under.is_empty() => app.kept.off = app.wanted().into_iter().filter(|id| !under.contains(id)).collect(),
        "all-on" => app.kept.off.clear(),
        _ => return Ok(()),
    }
    app.save_kept()?;
    progressed(app);
    Ok(())
}

/// What Kuana says of an agent: which files it changed, never their text.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Told {
    session: String,
    files: Vec<String>,
}

impl Guest for LearnAlongAI {
    fn activate() -> Result<(), String> {
        Ok(())
    }

    fn children(_view: String, parent: Option<String>) -> Result<Vec<TreeItem>, String> {
        store::with(|app| {
            Ok(match parent.as_deref() {
                Some(ranking::ROW) => ranking::tree(app),
                Some(ranking::BADGES) => ranking::badges(app),
                parent => cards::tree(app, parent),
            })
        })
    }

    fn run_command(name: String, target: Option<String>) -> Result<(), String> {
        store::with(|app| command(app, &name, target.as_deref()))
    }

    fn on_event(event: Event) -> Result<(), String> {
        let told: Told = event.data.as_deref().and_then(|d| serde_json::from_str(d).ok()).unwrap_or_default();
        let session = told.session.as_str();
        store::with(|app| match event.name.as_str() {
            "project-opened" => {
                status(app);
                ranking::wake(app);
                update_later(app);
                Ok(())
            }
            "settings-changed" => {
                progressed(app);
                Ok(())
            }
            "agent-started" => {
                started(app, session);
                Ok(())
            }
            "agent-edited" => {
                edited(app, session, event.path.as_deref().unwrap_or_default());
                Ok(())
            }
            "agent-finished" => {
                finished(app, session, &told.files);
                Ok(())
            }
            "timer" => match event.data.as_deref().and_then(|name| name.strip_prefix("ask:")) {
                Some(session) => {
                    ask_anything(app, session);
                    Ok(())
                }
                None => match event.data.as_deref() {
                    Some(ranking::TIMER) => ranking::check_sign_in(app),
                    Some(ranking::SYNC) => ranking::sync(app),
                    Some(UPDATE) => update(app),
                    _ => Ok(()),
                },
            },
            _ => Ok(()),
        })
    }
}

export!(LearnAlongAI with_types_in bindings);
