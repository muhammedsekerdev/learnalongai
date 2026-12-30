//! Kuana Dojo: asks about the code an agent is writing, on a card under its
//! session, and brings each topic back until it's known. The rules are in
//! `dojo-engine`; here they meet Kuana.
//!
//! - `store`: what's kept in the extension's folder (progress, packs, cards);
//! - `cards`: the question, its answer, and the changes to read;
//! - `map`: the roadmap drawn as a skill tree;
//! - `ninja`: the Ninja exam on a card and on the map;
//! - `ranking`: the optional ranking: joining, its questions, its view;
//! - this file: what happens when.
//!
//! Build: `cargo build --release --target wasm32-wasip2`, then copy
//! `target/wasm32-wasip2/release/kuana_dojo.wasm` to `kuana.wasm` beside
//! `extension.toml`.

// The bindings' own functions have as many arguments as the calls do.
#[allow(clippy::too_many_arguments)]
mod bindings {
    wit_bindgen::generate!({ path: "wit", world: "extension", pub_export_macro: true });
}

mod cards;
mod map;
mod ninja;
mod ranking;
mod store;

use dojo_engine::{
    changes::{self, Sign},
    choose, matching,
    packs::{Index, Topic},
    progress::{GREEN, Why},
};
use bindings::{
    Event, Guest, TreeItem, export,
    kuana::extension::{
        host,
        types::{PickItem, Status, Tone},
    },
};
use serde_json::Value;
use store::{App, CardState, Chosen, Code, Reading, ReadingPiece, SessionState};

const VIEW: &str = "skills";
/// Before the name of a language that isn't ready.
const SOON: &str = "soon:";
/// How long the agent has to write something to ask about, before the card
/// asks a repeat or the next basic question instead.
const WAIT_FOR_CODE: u32 = 12;
/// Lines of the user's code beside a question.
const CODE_LINES: usize = 12;
/// The most pieces of one turn's changes kept to read.
const MAX_PIECES: usize = 200;

struct Dojo;

fn timer(session: &str) -> String {
    format!("ask:{session}")
}

/// Shows what a session's state says should be on its card.
fn show(app: &App, session: &str) -> Result<(), String> {
    host::show_card(session, cards::of(app, session).as_ref())
}

/// Puts a question on the session's card. False when there's none to ask.
fn ask(app: &mut App, session: &str, pick: Option<(String, String, Why)>, code: Option<Code>) -> Result<bool, String> {
    let Some((topic, question, why)) = pick else { return Ok(false) };
    let Some(options) = app.topic(&topic).and_then(|t| t.questions.iter().find(|q| q.id == question)).map(|q| q.options.len()) else {
        return Ok(false);
    };
    let state = app.session(session);
    state.asked = true;
    state.reading_open = false;
    state.exam = None;
    state.ranked = None;
    state.card = Some(CardState { topic, question, why, order: store::shuffled(options), picked: None, moved: None, code });
    app.save_sessions()?;
    show(app, session)?;
    Ok(true)
}

fn picked(pick: Option<choose::Pick>) -> Option<(String, String, Why)> {
    pick.map(|p| (p.topic.id.clone(), p.question.id.clone(), p.why))
}

/// The next question, about `about` when that has a topic that's on.
fn next(app: &App, about: &[(String, f32)]) -> Option<(String, String, Why)> {
    picked(choose::next(&app.on(), about, &app.kept.progress, store::today()))
}

/// The exam or a ranking question waits for its answer on the card: nothing
/// takes its place.
fn waits(app: &mut App, session: &str) -> bool {
    let state = app.session(session);
    state.exam.as_ref().is_some_and(ninja::Shown::waiting) || state.ranked.as_ref().is_some_and(ranking::Asked::waiting)
}

/// The session a question asked for goes under.
fn last_session(app: &App) -> Result<String, String> {
    app.sessions.last.clone().ok_or_else(|| app.t("Önce bir ajan sohbeti aç ve bir şey yaz: sorular onun altında çıkar", "Open an agent session and send a prompt first: questions show under it"))
}

fn started(app: &mut App, session: &str, prompt: &str) -> Result<(), String> {
    app.complete();
    app.sessions.last = Some(session.to_string());
    let state = app.session(session);
    state.asked = false;
    state.reading = None;
    state.reading_open = false;
    let mut over = false;
    if !waits(app, session) {
        let state = app.session(session);
        over = state.exam.is_some();
        (state.exam, state.ranked) = (None, None);
    }
    app.save_sessions()?;
    if over {
        // How an exam ended: seen by now, and there may be nothing to ask next.
        show(app, session)?;
    }
    if !app.setting("questions") || waits(app, session) {
        return Ok(());
    }
    if app.kept.tracks.is_empty() {
        return show(app, session);
    }
    let about = matching::in_prompt(&app.packs, prompt);
    if let Some(pick) = next(app, &about).filter(|(_, _, why)| *why == Why::Code) {
        ask(app, session, Some(pick), None)?;
        return Ok(());
    }
    host::set_timer(&timer(session), WAIT_FOR_CODE, false);
    Ok(())
}

fn extension_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().and_then(|name| name.rsplit_once('.')).map_or("", |(_, ext)| ext)
}

fn edited(app: &mut App, session: &str, path: &str, old: &str, new: &str) -> Result<(), String> {
    if !app.setting("questions") || app.kept.tracks.is_empty() || app.session(session).asked || waits(app, session) {
        return Ok(());
    }
    let pieces = changes::pieces(old, new);
    let added: Vec<&str> = pieces.iter().flat_map(|p| p.added()).collect();
    let about = matching::in_code(&app.packs, extension_of(path), &added.join("\n"));
    let Some(pick) = next(app, &about).filter(|(_, _, why)| *why == Why::Code) else { return Ok(()) };
    let code = app.topic(&pick.0).and_then(|topic| code_about(topic, path, &pieces));
    ask(app, session, Some(pick), code)?;
    Ok(())
}

/// The added lines a topic is about, with what's around them.
fn code_about(topic: &Topic, path: &str, pieces: &[changes::Piece]) -> Option<Code> {
    pieces.iter().find_map(|piece| {
        let added: Vec<&str> = piece.lines.iter().map(|(sign, text)| if *sign == Sign::Added { text.as_str() } else { "" }).collect();
        let at = matching::best_line(topic, &added)?;
        // Only the change itself: a card is small, and the file is a click away.
        let (skipped, lines) = changes::trimmed(&piece.lines);
        let line = piece.line + skipped as u32;
        Some(Code { path: path.to_string(), line, lines: changes::around(lines, at.saturating_sub(skipped), CODE_LINES) })
    })
}

/// Nothing written to ask about in time (or by the end): a repeat, or the
/// next question from the basics up. One still waiting for its answer stays.
fn ask_anything(app: &mut App, session: &str) -> Result<(), String> {
    let state = app.session(session);
    let waiting = state.card.as_ref().is_some_and(|c| c.picked.is_none()) || state.exam.is_some() || state.ranked.is_some();
    if state.asked || waiting || !app.setting("questions") || app.kept.tracks.is_empty() {
        return Ok(());
    }
    let pick = next(app, &[]);
    ask(app, session, pick, None)?;
    Ok(())
}

fn finished(app: &mut App, session: &str, data: &Value) -> Result<(), String> {
    host::clear_timer(&timer(session));
    if app.setting("show-changes") {
        let mut pieces = Vec::new();
        for file in data["files"].as_array().into_iter().flatten() {
            let path = file["path"].as_str().unwrap_or_default();
            let change = file["change"].as_str().unwrap_or_default();
            let (before, after) = (file["before"].as_str(), file["after"].as_str());
            // A text that's missing where there is a file: a picture, or too long to be told.
            if (change != "added" && before.is_none()) || (change != "removed" && after.is_none()) {
                continue;
            }
            for piece in changes::pieces(before.unwrap_or_default(), after.unwrap_or_default()) {
                let about = matching::in_code(&app.packs, extension_of(path), &piece.added().join("\n"));
                let topic = about.into_iter().map(|(id, _)| id).find(|id| app.is_on(id));
                pieces.push(ReadingPiece { path: path.to_string(), piece, topic });
            }
        }
        pieces.truncate(MAX_PIECES);
        if !pieces.is_empty() {
            let said = data["answer"].as_str().unwrap_or_default().to_string();
            app.session(session).reading = Some(Reading { said, pieces, at: 0 });
        }
    }
    app.save_sessions()?;
    ask_anything(app, session)?;
    let state = app.session(session);
    // A question on the card stays, with a way on to the changes.
    if state.card.is_none() && state.reading.is_some() {
        state.reading_open = true;
        app.save_sessions()?;
    }
    if app.session(session).card.is_some() || app.session(session).reading_open {
        show(app, session)?;
    }
    Ok(())
}

fn answered(app: &mut App, session: &str, choice: &str) -> Result<(), String> {
    if choice.starts_with(ninja::CLICK) {
        return ninja::answered(app, session, choice);
    }
    if choice.starts_with("rank") {
        return ranking::answered(app, session, choice);
    }
    let today = store::today();
    if let Some(option) = choice.strip_prefix("option:").and_then(|n| n.parse::<usize>().ok()) {
        let Some(card) = app.session(session).card.clone().filter(|c| c.picked.is_none()) else { return Ok(()) };
        let Some((level, right)) = app.question(&card.topic, &card.question).map(|q| (q.level, q.answer == option)) else { return Ok(()) };
        let moved = app.kept.progress.answer(&card.topic, &card.question, level, right, card.why, today);
        app.save_kept()?;
        if let Some(card) = app.session(session).card.as_mut() {
            card.picked = Some(option);
            card.moved = Some(moved);
        }
        app.save_sessions()?;
        if moved.to == GREEN && moved.from < GREEN {
            let title = app.topic(&card.topic).map(|t| t.title.get(app.turkish()).to_string()).unwrap_or_default();
            host::notify(Tone::Success, &app.t(&format!("{title} yeşil oldu!"), &format!("{title} is green!")), Some(&app.t("7 tekrarın hepsini bildin. Konunun rozeti senin.", "You knew all 7 repeats. The topic's badge is yours.")));
        }
        progressed(app);
        return show(app, session);
    }
    let state = app.session(session);
    match choice {
        "later" | "done" => {
            // Not answered: nothing noted, so it comes again.
            let reading = state.card.take().is_some() && state.reading.is_some();
            state.reading_open = reading;
            if !reading {
                state.reading = None;
            }
        }
        "read" => {
            state.card = None;
            state.reading_open = state.reading.is_some();
        }
        "next" | "previous" => {
            if let Some(reading) = state.reading.as_mut() {
                let last = reading.pieces.len() - 1;
                reading.at = if choice == "next" { (reading.at + 1).min(last) } else { reading.at.saturating_sub(1) };
            }
        }
        "open" => {
            let place = match (&state.card, &state.reading) {
                (Some(CardState { code: Some(code), .. }), _) => Some((code.path.clone(), code.line)),
                (None, Some(reading)) => reading.pieces.get(reading.at).map(|p| (p.path.clone(), p.piece.line)),
                _ => None,
            };
            return place.map_or(Ok(()), |(path, line)| host::open_file(&path, Some(line)));
        }
        "more" => {
            // Another about the same code when there is one.
            let code = state.card.as_ref().and_then(|c| c.code.clone());
            let about = code.as_ref().map(|c| matching::in_code(&app.packs, extension_of(&c.path), &c.added())).unwrap_or_default();
            let pick = next(app, &about);
            let code = code.filter(|_| pick.as_ref().is_some_and(|(_, _, why)| *why == Why::Code));
            if !ask(app, session, pick, code)? {
                nothing_left(app);
            }
            return Ok(());
        }
        "ask-this" => {
            let Some(piece) = state.reading.as_ref().and_then(|r| r.pieces.get(r.at)).cloned() else { return Ok(()) };
            let about: Vec<(String, f32)> = piece.topic.iter().map(|t| (t.clone(), 1.)).collect();
            let Some(pick) = next(app, &about).filter(|(_, _, why)| *why == Why::Code) else {
                nothing_left(app);
                return Ok(());
            };
            let code = app.topic(&pick.0).and_then(|topic| code_about(topic, &piece.path, std::slice::from_ref(&piece.piece)));
            ask(app, session, Some(pick), code)?;
            return Ok(());
        }
        "choose-track" => {
            choose_track(app, None)?;
            let pick = next(app, &[]);
            if !ask(app, session, pick, None)? {
                return host::show_card(session, None);
            }
            return Ok(());
        }
        _ => return Ok(()),
    }
    app.save_sessions()?;
    show(app, session)
}

fn nothing_left(app: &App) {
    host::notify(Tone::Normal, &app.t("Bugünlük sorulacak soru kalmadı", "No more questions for today"), Some(&app.t("Yanlış bildiklerin yarın yeniden gelir.", "The ones you missed come back tomorrow.")));
}

/// Shows what the user knows now, wherever it's showing.
fn progressed(app: &App) {
    host::refresh(VIEW, None);
    if let Some(map) = map::of(app) {
        host::show_map(&map, false).ok();
    }
    status(app);
}

fn status(app: &App) {
    let due = choose::due(&app.on(), &app.kept.progress, store::today()).len();
    // Always there: it's the way to the map.
    let text = if due > 0 { app.t(&format!("Dojo · {due} tekrar"), &format!("Dojo · {due} to repeat")) } else { "Dojo".into() };
    let status = Status {
        text,
        icon: Some("folder-tree".into()),
        tone: if due > 0 { Tone::Warning } else { Tone::Normal },
        tooltip: Some(app.t("Kuana Dojo: beceri haritasını aç", "Kuana Dojo: open the skill map")),
    };
    host::set_status("dojo", Some(&status));
}

fn item(id: &str, label: &str, detail: Option<String>) -> PickItem {
    PickItem { id: id.into(), label: label.into(), detail, icon: None }
}

/// The roadmap a row or a command's target stands for: the one it names, else
/// the one shown.
fn meant(app: &App, target: Option<&str>) -> Option<Chosen> {
    let named = target.and_then(|t| t.strip_prefix("track:").or(t.strip_prefix("language:")));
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
                return item(&t.id, &format!("✓ {title}"), Some(app.t(&format!("{rank} · açık, düzenle"), &format!("{rank} · on, change it"))));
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
    let mut items = vec![item("show-track", &app.t("Haritada göster", "Show on the map"), None), item("rank", &app.t("Kademeyi değiştir", "Change the rank"), Some(app.rank_title(&chosen.rank)))];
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

/// Changes a roadmap's language; `target` is one clicked on the map, or a
/// roadmap.
fn choose_language(app: &mut App, target: Option<&str>) -> Result<(), String> {
    let Some(chosen) = meant(app, target) else { return choose_track(app, None) };
    let Some((index, track)) = app.track_of(&chosen).map(|(i, t)| (i.clone(), t.clone())) else { return Ok(()) };
    if track.languages.is_empty() {
        host::notify(Tone::Normal, &app.t("Bu roadmap'in dili sabit", "This roadmap has one language"), Some(&app.t("Dil seçmek için Backend Developer'ı seç.", "Choose Backend Developer to pick a language.")));
        return Ok(());
    }
    if let Some(name) = target.and_then(|t| t.strip_prefix(SOON)) {
        soon(app, name);
        return Ok(());
    }
    let clicked = target.filter(|id| track.languages.iter().any(|l| l == id)).map(|id| Some(id.to_string()));
    let Some(language) = clicked.or_else(|| pick_language(app, &index, &track.id)) else { return Ok(()) };
    app.choose(Chosen { language, ..chosen })?;
    progressed(app);
    Ok(())
}

/// Changes how far a roadmap goes; `target` is a rank clicked on the map, or
/// a roadmap.
fn choose_rank(app: &mut App, target: Option<&str>) -> Result<(), String> {
    let Some(chosen) = meant(app, target) else { return choose_track(app, None) };
    let Some((index, track)) = app.track_of(&chosen).map(|(i, t)| (i.clone(), t.clone())) else { return Ok(()) };
    let clicked = target.filter(|id| index.ranks.iter().any(|r| r.id == *id && r.exam.is_none())).map(str::to_string);
    let Some(rank) = clicked.or_else(|| pick_rank(app, &index, &track.id, app.language_of(&chosen))) else { return Ok(()) };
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
        _ if ranking::owns(name) => return ranking::command(app, name),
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
        "ask" | "ask-topic" => {
            if app.kept.tracks.is_empty() {
                choose_track(app, None)?;
            }
            let session = last_session(app)?;
            let pick = match under.first() {
                Some(id) => app.topic(id).and_then(|t| picked(choose::from_topic(t, &app.kept.progress, store::today()))),
                None => next(app, &[]),
            };
            if !ask(app, &session, pick, None)? {
                nothing_left(app);
            } else if target.is_some() {
                // The session may be behind the map it was clicked on.
                host::notify(Tone::Normal, &app.t("Soru ajan sohbetinin altında", "The question is under the agent session"), None);
            }
            return Ok(());
        }
        "map" | "show-track" => {
            if name == "show-track"
                && let Some(chosen) = meant(app, target)
            {
                app.kept.shown = Some(chosen.track);
                app.save_kept()?;
            }
            let no_language = |app: &App| app.shown().is_some_and(|c| app.language_of(c).is_none() && app.track_of(c).is_some_and(|(_, t)| !t.languages.is_empty()));
            if app.kept.tracks.is_empty() {
                choose_track(app, None)?;
            } else if no_language(app) {
                // The languages there are now; without a connection, those known.
                app.download_index().and_then(|()| app.download_packs()).ok();
            } else {
                app.complete();
            }
            if app.shown().is_some_and(|c| app.track_of(c).is_none()) {
                // Still unknown: this says why, or offers those there are.
                choose_track(app, None)?;
            }
            return map::of(app).map_or(Ok(()), |map| host::show_map(&map, true));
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

impl Guest for Dojo {
    fn activate() -> Result<(), String> {
        Ok(())
    }

    fn children(view: String, parent: Option<String>) -> Result<Vec<TreeItem>, String> {
        store::with(|app| Ok(if view == ranking::VIEW { ranking::tree(app) } else { cards::tree(app, parent.as_deref()) }))
    }

    fn run_command(name: String, target: Option<String>) -> Result<(), String> {
        store::with(|app| command(app, &name, target.as_deref()))
    }

    fn on_event(event: Event) -> Result<(), String> {
        let data: Value = event.data.as_deref().and_then(|d| serde_json::from_str(d).ok()).unwrap_or_default();
        let session = data["session"].as_str().unwrap_or_default();
        store::with(|app| match event.name.as_str() {
            "project-opened" => {
                status(app);
                Ok(())
            }
            "settings-changed" => {
                progressed(app);
                Ok(())
            }
            "agent-started" => started(app, session, data["prompt"].as_str().unwrap_or_default()),
            "agent-edited" => edited(app, session, event.path.as_deref().unwrap_or_default(), data["old"].as_str().unwrap_or_default(), data["new"].as_str().unwrap_or_default()),
            "agent-finished" => finished(app, session, &data),
            "card-answered" => answered(app, session, data["choice"].as_str().unwrap_or_default()),
            "card-closed" => {
                *app.session(session) = SessionState { asked: true, ..Default::default() };
                app.save_sessions()
            }
            "timer" => match event.data.as_deref().and_then(|name| name.strip_prefix("ask:")) {
                Some(session) => ask_anything(app, session),
                None if event.data.as_deref() == Some(ranking::TIMER) => ranking::check_sign_in(app),
                None => Ok(()),
            },
            _ => Ok(()),
        })
    }
}

export!(Dojo with_types_in bindings);
