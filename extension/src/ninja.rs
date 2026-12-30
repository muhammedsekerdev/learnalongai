//! The Ninja exam where the user sees it: a card's questions one after the
//! other, how it ended, and its place on the map. The rules are in
//! `dojo_engine::exam`.
//!
//! Whether an answer was right isn't said until the end, and then only which
//! topics were missed: some roadmaps have few more hard questions than an
//! exam asks, and they'd be learned by heart for the next one.

use dojo_engine::{
    exam::{Closed, Ended, PASS, QUESTIONS, Road, WAIT},
    packs::Topic,
};
use serde::{Deserialize, Serialize};

use crate::{
    bindings::kuana::extension::{
        host,
        types::{Card, CardChoice, MapMeter, Tone},
    },
    cards,
    store::{self, App, Chosen},
};

/// Clicks on an exam's card begin with this; an option is
/// `exam:<question>:<its place in the pack>`, so a second click on it doesn't
/// answer the question that came after.
pub const CLICK: &str = "exam:";
const LATER: &str = "exam:later";
/// Missed topics named on the last card.
const MISSED: usize = 12;

/// What an exam shows on a session's card.
#[derive(Clone, Serialize, Deserialize)]
pub enum Shown {
    Question {
        road: Road,
        topic: String,
        question: String,
        /// The options as shown, by their place in the pack.
        order: Vec<usize>,
    },
    Ended(Ended),
}

impl Shown {
    pub fn waiting(&self) -> bool {
        matches!(self, Shown::Question { .. })
    }
}

fn title(app: &App, road: &Road) -> String {
    let chosen = Chosen { track: road.track.clone(), language: road.language.clone(), rank: String::new() };
    app.title_of(&chosen).unwrap_or_default()
}

/// What the exam of a roadmap says of itself in a few words, and whether a
/// click does something: how far it is, how long to wait, or what's missing.
fn state(app: &App, chosen: &Chosen) -> (String, Tone, bool) {
    let (road, exams) = (app.road(chosen), &app.kept.exams);
    let last = exams.last(&road).map(|e| format!("{}/{}", e.right, e.of)).unwrap_or_default();
    if let Some((_, _, at, of)) = exams.now(&road) {
        return (app.t(&format!("Soru {at}/{of} · devam et"), &format!("Question {at}/{of} · go on")), Tone::Warning, true);
    }
    match exams.open(&road, &app.all_topics_of(chosen), &app.kept.progress, store::today()) {
        Ok(()) => (app.t(&format!("Sınava gir · {QUESTIONS} soru"), &format!("Take the exam · {QUESTIONS} questions")), Tone::Normal, true),
        Err(Closed::Passed) => (app.t(&format!("Geçtin · {last} · puan ×1,5"), &format!("Passed · {last} · points ×1.5")), Tone::Success, false),
        Err(Closed::Wait(days)) => (app.t(&format!("{last} · {days} gün sonra yeniden"), &format!("{last} · again in {}", cards::in_days(days))), Tone::Muted, true),
        Err(Closed::Topics(_) | Closed::Empty) => (app.t("Senior'dan sonra sınavla · puan ×1,5", "By exam, after Senior · points ×1.5"), Tone::Muted, true),
    }
}

/// Its place after the ranks on the map.
pub fn meter(app: &App, chosen: &Chosen, id: &str, label: &str) -> MapMeter {
    let (detail, tone, click) = state(app, chosen);
    let road = app.road(chosen);
    let (done, total) = match app.kept.exams.now(&road) {
        Some((_, _, at, of)) => (at as u32 - 1, of as u32),
        None => (app.kept.exams.passed(&road).into(), 1),
    };
    MapMeter { id: id.into(), label: label.into(), detail: Some(detail), done, total, tone, selected: false, command: click.then(|| "ninja".into()) }
}

/// What a list of things to do with a roadmap says beside its exam.
pub fn detail(app: &App, chosen: &Chosen) -> String {
    state(app, chosen).0
}

/// Takes the exam of a roadmap, or goes on with the one begun.
pub fn command(app: &mut App, target: Option<&str>) -> Result<(), String> {
    app.complete();
    let Some(chosen) = crate::meant(app, target) else { return crate::choose_track(app, None) };
    if !app.whole() {
        return Err(app.t("Sınav için bütün sorular gerekli: bağlantını denetleyip yeniden dene", "The exam needs all the questions: check your connection and try again"));
    }
    let (road, today) = (app.road(&chosen), store::today());
    let title = title(app, &road);
    let ids: Vec<String> = app.all_topics_of(&chosen).into_iter().map(str::to_string).collect();
    let topics: Vec<&str> = ids.iter().map(String::as_str).collect();
    if let Err(closed) = app.kept.exams.open(&road, &topics, &app.kept.progress, today) {
        let (message, detail) = match closed {
            Closed::Topics(n) => (
                app.t(&format!("{n} konu daha yeşil olmalı"), &format!("{n} more topics have to be green")),
                app.t(&format!("Ninja sınavı, {title} konularının hepsi Senior'a kadar yeşil olunca açılır."), &format!("The Ninja exam opens when every {title} topic up to Senior is green.")),
            ),
            Closed::Wait(days) => (
                app.t(&format!("Sınava {days} gün sonra yeniden girebilirsin"), &format!("You can take the exam again in {}", cards::in_days(days))),
                app.t("O zamana kadar kaçırdığın konulara bakabilirsin.", "Until then, you can read up on the topics you missed."),
            ),
            Closed::Passed => (app.t(&format!("{title}: zaten Ninja'sın"), &format!("{title}: you are a Ninja already")), String::new()),
            Closed::Empty => (app.t("Bu roadmap'in sınav sorusu yok", "This roadmap has no exam questions"), String::new()),
        };
        host::notify(Tone::Normal, &message, Some(&detail).filter(|d| !d.is_empty()).map(String::as_str));
        return Ok(());
    }
    let session = crate::last_session(app)?;
    if app.kept.exams.now(&road).is_none() {
        let right = (QUESTIONS * PASS).div_ceil(100);
        let sure = host::confirm(
            &app.t(&format!("Ninja sınavı: {title}"), &format!("The Ninja exam: {title}")),
            &app.t(
                &format!("{QUESTIONS} zor soru, geçmek için {right} doğru. Doğru cevaplar gösterilmez. Yarıda bırakıp sonra sürdürebilirsin. Kalırsan {WAIT} gün sonra yeniden girersin."),
                &format!("{QUESTIONS} hard questions, {right} right to pass. The right answers aren't shown. You can leave it and go on later. If you fail, you can take it again in {WAIT} days."),
            ),
            &app.t("Başla", "Begin"),
        );
        if !sure {
            return Ok(());
        }
        let shuffled: Vec<Topic> = store::shuffled(ids.len()).into_iter().filter_map(|ix| app.topic(&ids[ix]).cloned()).collect();
        let shuffled: Vec<&Topic> = shuffled.iter().collect();
        // Open, as asked above; only an exam without questions is left.
        app.kept.exams.begin(&road, &shuffled, &app.kept.progress, today).map_err(|_| app.t("Bu roadmap'in sınav sorusu yok", "This roadmap has no exam questions"))?;
        app.save_kept()?;
    }
    go_on(app, &session, &road)?;
    // The session may be behind the map it was clicked on.
    host::notify(Tone::Normal, &app.t("Sınav ajan sohbetinin altında", "The exam is under the agent session"), None);
    Ok(())
}

/// Puts the question asked now on the session's card.
fn go_on(app: &mut App, session: &str, road: &Road) -> Result<(), String> {
    // Without some packs, their questions would seem to be gone for good.
    if app.whole() {
        let mut exams = std::mem::take(&mut app.kept.exams);
        let ended = exams.keep(road, |topic, question| app.question(topic, question).is_some(), store::today());
        app.kept.exams = exams;
        app.save_kept()?;
        if let Some(ended) = ended {
            return finish(app, session, ended);
        }
    }
    let shown = app.kept.exams.now(road).and_then(|(topic, question, _, _)| {
        let options = app.question(topic, question)?.options.len();
        Some(Shown::Question { road: road.clone(), topic: topic.into(), question: question.into(), order: store::shuffled(options) })
    });
    put(app, session, shown)
}

fn put(app: &mut App, session: &str, shown: Option<Shown>) -> Result<(), String> {
    let state = app.session(session);
    state.asked = true;
    // It stays open on the server, and comes first the next time.
    state.ranked = None;
    state.exam = shown;
    app.save_sessions()?;
    crate::progressed(app);
    crate::show(app, session)
}

fn finish(app: &mut App, session: &str, ended: Ended) -> Result<(), String> {
    if ended.passed {
        let title = title(app, &ended.road);
        host::notify(Tone::Success, &app.t(&format!("{title}: Ninja oldun!"), &format!("{title}: you are a Ninja!")), Some(&app.t("Bu roadmap'in puanı artık 1,5 katı.", "This roadmap's points now count one and a half times.")));
    }
    put(app, session, Some(Shown::Ended(ended)))
}

/// A click on an exam's card.
pub fn answered(app: &mut App, session: &str, choice: &str) -> Result<(), String> {
    if choice == LATER {
        app.session(session).exam = None;
        app.save_sessions()?;
        return crate::show(app, session);
    }
    let Some(Shown::Question { road, topic, question, .. }) = app.session(session).exam.clone() else { return Ok(()) };
    let Some((clicked, option)) = choice.strip_prefix(CLICK).and_then(|c| c.rsplit_once(':')) else { return Ok(()) };
    if clicked != question {
        return Ok(());
    }
    let asked_now = app.kept.exams.now(&road).is_some_and(|(t, q, _, _)| t == topic && q == question);
    let right = app.question(&topic, &question).map(|q| option == q.answer.to_string());
    // Answered under another session already, or gone with an update.
    let (true, Some(right)) = (asked_now, right) else { return go_on(app, session, &road) };
    let ended = app.kept.exams.answer(&road, right, store::today());
    app.save_kept()?;
    match ended {
        Some(ended) => finish(app, session, ended),
        None => go_on(app, session, &road),
    }
}

pub fn card(app: &App, shown: &Shown) -> Option<Card> {
    match shown {
        Shown::Question { road, topic, question, order } => asked(app, road, topic, question, order),
        Shown::Ended(ended) => Some(result(app, ended)),
    }
}

fn asked(app: &App, road: &Road, topic: &str, question: &str, order: &[usize]) -> Option<Card> {
    let turkish = app.turkish();
    let q = app.question(topic, question)?;
    let (_, _, at, of) = app.kept.exams.now(road)?;
    let choices = order.iter().filter_map(|ix| Some(CardChoice { id: format!("{CLICK}{question}:{ix}"), label: q.options.get(*ix)?.get(turkish).to_string(), tone: Tone::Normal }));
    Some(Card {
        title: app.topic(topic)?.title.get(turkish).to_string(),
        detail: Some(app.t(&format!("Ninja sınavı {at}/{of} · {}", title(app, road)), &format!("Ninja exam {at}/{of} · {}", title(app, road)))),
        text: cards::asked(q, turkish),
        code_title: None,
        code: vec![],
        choices: choices.collect(),
        note: None,
        actions: vec![CardChoice { id: LATER.into(), label: app.t("Sonra devam et", "Go on later"), tone: Tone::Muted }],
    })
}

fn result(app: &App, ended: &Ended) -> Card {
    let turkish = app.turkish();
    let Ended { right, of, .. } = ended;
    let mut text = if ended.passed {
        app.t(&format!("**{of} sorudan {right} doğru.** Bu roadmap'in puanı artık 1,5 katı."), &format!("**{right} of {of} right.** This roadmap's points now count one and a half times."))
    } else {
        let need = (of * PASS).div_ceil(100);
        app.t(&format!("**{of} sorudan {right} doğru.** Geçmek için {need} gerekiyordu. {WAIT} gün sonra yeniden girebilirsin."), &format!("**{right} of {of} right.** It takes {need} to pass. You can take it again in {}.", cards::in_days(WAIT)))
    };
    let missed: Vec<String> = ended.missed.iter().filter_map(|id| app.topic(id)).map(|t| format!("- {}", cards::plain(t.title.get(turkish)))).collect();
    if !missed.is_empty() {
        text.push_str(&format!("\n\n{}\n\n{}", app.t("Kaçırdığın konular:", "Topics you missed:"), missed[..missed.len().min(MISSED)].join("\n")));
        if missed.len() > MISSED {
            let more = missed.len() - MISSED;
            text.push_str(&format!("\n\n{}", app.t(&format!("ve {more} konu daha"), &format!("and {more} more"))));
        }
    }
    Card {
        title: if ended.passed { app.t("Ninja oldun!", "You are a Ninja!") } else { app.t("Bu sefer olmadı", "Not this time") },
        detail: Some(title(app, &ended.road)),
        text,
        code_title: None,
        code: vec![],
        choices: vec![],
        note: None,
        actions: vec![CardChoice { id: LATER.into(), label: app.t("Bitti", "Done"), tone: Tone::Normal }],
    }
}
