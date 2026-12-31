//! What the user sees. A question has its text, code and explanation in the
//! panel, where there's room to read, and its options at the top of the view,
//! to click. The status bar item gives the same options as a pick list. Under
//! them in the view is the skill tree.
//!
//! A pick list holds the extension's thread while it's open, and Kuana gives
//! up on events that wait two minutes. So a question isn't read in one: it
//! only takes the answer.

use learnalongai_engine::{
    changes::Sign,
    packs::{Branch, Question, Topic},
    progress::{GREEN, Moved, REPEATS, TopicProgress, Why},
};

use crate::{
    bindings::kuana::extension::types::{PickItem, Tone, TreeItem},
    ninja, ranking,
    store::{self, App, CardState, Chosen},
};

/// A click that says something is wrong with the question.
pub const REPORT: &str = "report";
/// The row that changes the language.
pub const SPEAK: &str = "speak";
/// The question's own row.
pub const QUESTION: &str = "question";
/// The panel's text doesn't wrap by itself.
const WIDTH: usize = 100;

pub struct Card {
    pub title: String,
    pub detail: String,
    pub text: Vec<String>,
    /// The user's code it's about, under its place.
    pub code: Option<(String, Vec<(Sign, String)>)>,
    pub choices: Vec<Choice>,
    pub note: Vec<String>,
    /// What isn't an answer.
    pub actions: Vec<Choice>,
}

#[derive(Clone)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub tone: Tone,
}

pub fn choice(id: impl Into<String>, label: impl Into<String>, tone: Tone) -> Choice {
    Choice { id: id.into(), label: label.into(), tone }
}

/// The card there is now, if any.
pub fn of(app: &App) -> Option<Card> {
    match (&app.exam, &app.card) {
        (Some(shown), _) => ninja::card(app, shown),
        (None, Some(card)) => question(app, card),
        _ => None,
    }
}

pub fn report(app: &App) -> Choice {
    choice(REPORT, app.t("Şikayet et", "Report"), Tone::Muted)
}

/// A question as the panel shows it: its text, since when it's so, its code.
pub fn asked(q: &Question, turkish: bool) -> Vec<String> {
    let mut text = q.text.get(turkish).to_string();
    if let Some(since) = &q.since {
        text.push_str(&format!(" ({since}+)"));
    }
    let mut lines = vec![text];
    if let Some(code) = &q.code {
        lines.push(String::new());
        lines.extend(code.lines().map(|line| format!("    {line}")));
    }
    lines
}

fn question(app: &App, card: &CardState) -> Option<Card> {
    let turkish = app.turkish();
    let topic = app.topic(&card.topic)?;
    let q = topic.questions.iter().find(|q| q.id == card.question)?;
    let progress = app.kept.progress.of(&topic.id);
    let step = card.moved.map_or(progress.step, |m| m.from);
    let why = match card.why {
        Why::Code => app.t("yazılan koddan", "from this code"),
        Why::Due => app.t(&format!("tekrar {step}/{REPEATS}"), &format!("repeat {step}/{REPEATS}")),
        Why::Badge => app.t("rozetin için", "for your badge"),
        Why::Basics if step == 0 => app.t("yeni konu", "new topic"),
        Why::Basics => app.t("yeni soru", "new question"),
    };
    // Two roadmaps can name a topic alike: say whose it is, unless they share it.
    let whose: Vec<&str> = app.kept.tracks.iter().filter(|c| app.topics_of(c).contains(&topic.id.as_str())).filter_map(|c| Some(app.track_of(c)?.1.title.get(turkish))).collect();
    let detail = match whose[..] {
        [one] if app.kept.tracks.len() > 1 => format!("{why} · {one}"),
        _ => why,
    };
    let choices = card
        .order
        .iter()
        .filter_map(|ix| q.options.get(*ix).map(|o| (*ix, o)))
        .map(|(ix, option)| {
            let tone = match card.picked {
                Some(_) if ix == q.answer => Tone::Success,
                Some(picked) if ix == picked => Tone::Error,
                Some(_) => Tone::Muted,
                None => Tone::Normal,
            };
            choice(format!("option:{ix}"), option.get(turkish), tone)
        })
        .collect();
    let mut note = Vec::new();
    let mut actions = Vec::new();
    match card.picked {
        None => actions.push(choice("later", app.t("Sonra", "Later"), Tone::Muted)),
        Some(picked) => {
            let head = if picked == q.answer { app.t("Doğru.", "Right.") } else { app.t("Yanlış.", "Not quite.") };
            note = vec![format!("{head} {}", q.why.get(turkish)), String::new(), format!("{}{}", gained(app, &topic.id, card.moved), next_repeat(app, &progress))];
            actions.push(choice("more", app.t("Bir soru daha", "Another question"), Tone::Normal));
            if card.code.is_some() {
                actions.push(choice("open", app.t("Kodu dosyada aç", "Open the code"), Tone::Muted));
            }
            if let Some(url) = topic.docs.first() {
                note.push(format!("{}: {url}", app.t("Resmi doküman", "Official documentation")));
                actions.push(choice("docs", app.t("Resmi dokümanı aç", "Open the official documentation"), Tone::Muted));
            }
            actions.push(choice("done", app.t("Bitti", "Done"), Tone::Muted));
        }
    }
    actions.push(report(app));
    let place = |c: &store::Code| format!("{}:{}", c.path.rsplit(['/', '\\']).next().unwrap_or(&c.path), c.line);
    Some(Card {
        title: topic.title.get(turkish).to_string(),
        detail,
        text: asked(q, turkish),
        code: card.code.as_ref().map(|c| (place(c), c.lines.clone())),
        choices,
        note,
        actions,
    })
}

// ---- The panel ----

/// `text` in lines of at most `WIDTH`, cut between words, each but the first
/// as far in as `under`. Lines of code are left as they are.
fn wrap(out: &mut Vec<String>, first: &str, under: &str, text: &str) {
    let mut line = first.to_string();
    let mut empty = true;
    for word in text.split_whitespace() {
        if !empty && line.chars().count() + 1 + word.chars().count() > WIDTH {
            out.push(std::mem::replace(&mut line, under.to_string()));
            empty = true;
        }
        if !empty {
            line.push(' ');
        }
        line.push_str(word);
        empty = false;
    }
    out.push(line);
}

fn paragraphs(out: &mut Vec<String>, lines: &[String]) {
    for line in lines {
        match line.starts_with("    ") {
            true => out.push(line.clone()),
            false => wrap(out, "", "", line),
        }
    }
}

/// A, B, C…: what an option is called in the panel and on its row.
fn letter(at: usize) -> char {
    (b'A' + at as u8) as char
}

pub fn panel(app: &App, card: &Card) -> Vec<String> {
    let mut out = Vec::new();
    paragraphs(&mut out, &card.text);
    if let Some((place, code)) = &card.code {
        out.extend([String::new(), place.clone()]);
        // Without the indentation all of them share.
        let indent = |text: &str| text.len() - text.trim_start_matches([' ', '\t']).len();
        let shared = code.iter().filter(|(_, text)| !text.trim().is_empty()).map(|(_, text)| indent(text)).min().unwrap_or(0);
        out.extend(code.iter().map(|(sign, text)| {
            let sign = match sign {
                Sign::Same => ' ',
                Sign::Added => '+',
                Sign::Removed => '-',
            };
            format!("  {sign} {}", text.get(shared..).unwrap_or_default().replace('\t', "    "))
        }));
    }
    if !card.choices.is_empty() {
        out.push(String::new());
    }
    for (at, option) in card.choices.iter().enumerate() {
        let mark = match option.tone {
            Tone::Success => '✓',
            Tone::Error => '✗',
            _ => ' ',
        };
        wrap(&mut out, &format!("{mark} {}) ", letter(at)), "     ", &option.label);
    }
    out.push(String::new());
    if card.note.is_empty() && !card.choices.is_empty() {
        out.push(app.t("Cevap için LearnAlongAI görünümünde bir şıkka ya da durum çubuğunda LearnAlongAI'a tıkla.", "To answer, click an option in the LearnAlongAI view, or LearnAlongAI in the status bar."));
    }
    paragraphs(&mut out, &card.note);
    out
}

// ---- What can be clicked ----

/// The options and actions as a pick list.
pub fn picks(card: &Card) -> Vec<PickItem> {
    let answered = card.choices.iter().any(|c| c.tone == Tone::Success);
    let options = card.choices.iter().enumerate().filter(|_| !answered).map(|(at, c)| PickItem { id: c.id.clone(), label: format!("{}) {}", letter(at), c.label), detail: None, icon: None });
    options.chain(card.actions.iter().map(|c| PickItem { id: c.id.clone(), label: c.label.clone(), detail: None, icon: Some(icon(&c.id).into()) })).collect()
}

fn icon(action: &str) -> &'static str {
    match action {
        REPORT => "comment",
        "more" => "play",
        "open" => "file-code",
        "docs" => "external-link",
        "done" => "check",
        _ => "x",
    }
}

fn row(id: String, label: String, detail: String, icon: &str, tone: Tone, kind: &str) -> TreeItem {
    TreeItem { id, label, detail: Some(detail).filter(|d| !d.is_empty()), icon: Some(icon.into()), tone, kind: Some(kind.into()), expandable: false, command: None }
}

/// The question at the top of the view: a row that opens it, then what can be
/// answered to it.
fn rows(app: &App) -> Vec<TreeItem> {
    let Some(card) = of(app) else {
        let ask = row(QUESTION.into(), app.t("Bana soru sor", "Ask me a question"), String::new(), "play", Tone::Normal, QUESTION);
        return vec![TreeItem { command: Some("ask".into()), ..ask }];
    };
    if !app.open {
        let ready = row(QUESTION.into(), app.t("Soru hazır", "A question is ready"), card.title, "play", Tone::Warning, QUESTION);
        return vec![TreeItem { command: Some("ask".into()), ..ready }];
    }
    let head = row(QUESTION.into(), card.title.clone(), card.detail.clone(), "bolt", Tone::Warning, QUESTION);
    let mut items = vec![TreeItem { command: Some("ask".into()), ..head }];
    let answer = |item: TreeItem| TreeItem { command: Some("answer".into()), ..item };
    items.extend(card.choices.iter().enumerate().map(|(at, c)| {
        let icon = match c.tone {
            Tone::Success => "circle-check",
            Tone::Error => "circle-x",
            _ => "square",
        };
        answer(row(c.id.clone(), format!("{}) {}", letter(at), c.label), String::new(), icon, c.tone, "option"))
    }));
    items.extend(card.actions.iter().map(|c| answer(row(c.id.clone(), c.label.clone(), String::new(), icon(&c.id), c.tone, "action"))));
    items
}

pub fn in_days(days: i64) -> String {
    if days == 1 { "1 day".into() } else { format!("{days} days") }
}

/// 1234 as the language writes it: 1.234 or 1,234.
pub fn number(app: &App, n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(&app.t(".", ","));
        }
        out.push(c);
    }
    out
}

/// "8 points".
pub fn in_points(app: &App, n: u32) -> String {
    let written = number(app, n);
    app.t(&format!("{written} puan"), &format!("{written} {}", if n == 1 { "point" } else { "points" }))
}

/// "+4 points · ", or nothing when the answer changed none.
fn gained(app: &App, topic: &str, moved: Option<Moved>) -> String {
    let gained = moved.map_or(0, |moved| app.gained(topic, moved));
    let points = in_points(app, gained.unsigned_abs() as u32);
    match gained {
        1.. => format!("+{points} · "),
        0 => String::new(),
        _ => format!("−{points} · "),
    }
}

/// "4 days to the next repeat (3/6)".
fn next_repeat(app: &App, p: &TopicProgress) -> String {
    match p.due() {
        _ if p.green() && ranking::counts(app).is_some() => app.t("Konu yeşil. Rozetin için yeniden sorulabilir", "The topic is green. It may be asked again for your badge"),
        _ if p.green() => app.t("Konu yeşil: bir daha sorulmaz", "The topic is green: it won't be asked again"),
        Some(day) => {
            let (days, step) = ((day - store::today()).max(0), p.step);
            app.t(&format!("Sonraki tekrar {days} gün sonra ({step}/{REPEATS})"), &format!("Next repeat in {} ({step}/{REPEATS})", in_days(days)))
        }
        None => app.t("Bu konu yeniden sorulacak", "This topic will be asked again"),
    }
}

// ---- The skill tree ----

/// Red until its third repeat, yellow until all of them, then green.
fn tone(step: u8) -> Tone {
    match step {
        GREEN.. => Tone::Success,
        3.. => Tone::Warning,
        _ => Tone::Error,
    }
}

const RANKS: [&str; 3] = ["junior", "middle", "senior"];

/// What's under a roadmap: its ranks, each with its own topics and points,
/// and its exam. A click on one makes it the goal.
fn ranks(app: &App, chosen: &Chosen) -> Vec<TreeItem> {
    let Some((index, track)) = app.track_of(chosen) else { return Vec::new() };
    let language = app.language_of(chosen);
    // Each rank's own topics: the ones the rank before doesn't ask for.
    let upto = RANKS.map(|rank| index.topics(&track.id, language, rank));
    let own = |rank: usize| upto[rank].iter().copied().filter(|id| !upto[..rank].iter().any(|before| before.contains(id))).collect::<Vec<_>>();
    let step = |id: &str| app.kept.progress.of(id).step.min(GREEN);
    let green = |rank: usize| own(rank).iter().filter(|id| step(id) == GREEN).count();
    let at = (0..RANKS.len()).find(|rank| green(*rank) < own(*rank).len());
    let mut items: Vec<TreeItem> = (0..RANKS.len())
        .map(|rank| {
            let (topics, green) = (own(rank), green(rank));
            // The points it has, of the most it can have.
            let points: u32 = topics.iter().map(|id| app.points(id, step(id))).sum();
            let most: u32 = topics.iter().map(|id| app.points(id, GREEN)).sum();
            let score = format!("{}/{}", number(app, points), in_points(app, most));
            let mut detail = app.t(&format!("{green}/{} yeşil · {score}", topics.len()), &format!("{green}/{} green · {score}", topics.len()));
            if at == Some(rank) {
                detail = app.t(&format!("buradasın · {detail}"), &format!("you are here · {detail}"));
            }
            let goal = RANKS[rank] == chosen.rank;
            let tone = if green == topics.len() { Tone::Success } else if points > 0 { Tone::Warning } else { Tone::Normal };
            let label = if goal { format!("{} · {}", app.rank_title(RANKS[rank]), app.t("hedefin", "your goal")) } else { app.rank_title(RANKS[rank]) };
            let item = row(format!("rank:{}/{}", chosen.track, RANKS[rank]), label, detail, if goal { "square-check" } else { "square" }, tone, "rank");
            TreeItem { command: Some("rank".into()), ..item }
        })
        .collect();
    if let Some(exam) = index.ranks.iter().find(|r| r.exam.is_some()) {
        let (detail, tone, click) = ninja::state(app, chosen);
        let item = row(format!("ninja:{}", chosen.track), exam.title.get(app.turkish()).into(), detail, "bolt", tone, "ninja");
        items.push(TreeItem { command: click.then(|| "ninja".into()), ..item });
    }
    items
}

fn topics(app: &App, branch: &Branch) -> Vec<TreeItem> {
    let wanted = app.wanted();
    let asked = branch.topics.iter().filter(|t| wanted.contains(&t.id));
    asked.map(|topic| topic_row(app, topic)).collect()
}

fn topic_row(app: &App, topic: &Topic) -> TreeItem {
    let p = app.kept.progress.of(&topic.id);
    let off = app.kept.off.contains(&topic.id);
    let detail = match p.due() {
        _ if off => app.t("kapalı", "off"),
        _ if p.green() => app.t("yeşil", "green"),
        None => app.t("başlanmadı", "not begun"),
        Some(day) if day <= store::today() => app.t(&format!("{}/{REPEATS} · tekrar zamanı", p.step), &format!("{}/{REPEATS} · due", p.step)),
        Some(day) => {
            let days = day - store::today();
            app.t(&format!("{}/{REPEATS} · {days} gün sonra", p.step), &format!("{}/{REPEATS} · in {}", p.step, in_days(days)))
        }
    };
    let icon = if p.green() { "circle-check" } else { "tag" };
    let (tone, kind) = if off { (Tone::Muted, "topic-off") } else { (tone(p.step), "topic-on") };
    TreeItem { command: Some("ask-topic".into()), ..row(format!("topic:{}", topic.id), topic.title.get(app.turkish()).into(), detail, icon, tone, kind) }
}

pub fn tree(app: &App, parent: Option<&str>) -> Vec<TreeItem> {
    let turkish = app.turkish();
    if let Some(parent) = parent {
        if let Some(chosen) = parent.strip_prefix("track:").and_then(|id| app.chosen(id)) {
            return ranks(app, chosen);
        }
        let branch = app.branches().find(|(p, b)| parent == format!("branch:{}/{}", p.id, b.id));
        return branch.map(|(_, branch)| topics(app, branch)).unwrap_or_default();
    }
    // Both names, so that either can be found by who reads only that one.
    let language = row(SPEAK.into(), "Dil / Language".into(), app.t("Türkçe", "English"), "type", Tone::Normal, SPEAK);
    let language = TreeItem { command: Some(SPEAK.into()), ..language };
    if app.shown().and_then(|c| app.track_of(c)).is_none() {
        let item = row("track".into(), app.t("Roadmap seç", "Choose a roadmap"), app.t("tıkla", "click"), "download", Tone::Warning, "track-none");
        return vec![TreeItem { command: Some("choose-track".into()), ..item }, ranking::head(app), language];
    }
    let mut items = rows(app);
    // All of them together; a roadmap's own is under its ranks.
    items.push(row("score".into(), app.t("Developer puanı", "Developer score"), in_points(app, app.score()), "bolt", Tone::Normal, "score"));
    items.extend([ranking::head(app), language]);
    for chosen in &app.kept.tracks {
        let (Some(title), Some((_, track))) = (app.title_of(chosen), app.track_of(chosen)) else { continue };
        let topics = app.topics_of(chosen);
        let known = topics.iter().filter(|id| app.kept.progress.of(id).green()).count();
        let detail = format!("{known}/{}", topics.len());
        let (icon, tone) = if known == topics.len() { ("circle-check", Tone::Success) } else { ("pin", Tone::Normal) };
        let head = row(format!("track:{}", chosen.track), format!("{title} · {}", app.rank_of(chosen)), detail, icon, tone, "track");
        items.push(TreeItem { expandable: true, ..head });
        if !track.languages.is_empty() && app.language_of(chosen).is_none() {
            let language = row(format!("language:{}", chosen.track), app.t("Dilini seç", "Choose your language"), app.t("tıkla", "click"), "code-xml", Tone::Warning, "language");
            items.push(TreeItem { command: Some("language".into()), ..language });
        }
    }
    let add = row("add-track".into(), app.t("Roadmap ekle ya da düzenle", "Add or change roadmaps"), String::new(), "plus", Tone::Muted, "add");
    items.push(TreeItem { command: Some("choose-track".into()), ..add });
    let wanted = app.wanted();
    let green = |ids: &[&String]| ids.iter().filter(|id| app.kept.progress.of(id).green()).count();
    let asked = |branch: &Branch| branch.topics.iter().any(|t| wanted.contains(&t.id));
    for (pack, branch) in app.branches().filter(|(_, b)| asked(b)) {
        let topics: Vec<&String> = branch.topics.iter().map(|t| &t.id).filter(|id| wanted.contains(id)).collect();
        // Two languages' "Security" are told apart by the language.
        let title = branch.title.get(turkish);
        let alike = app.branches().any(|(p, b)| p.id != pack.id && asked(b) && b.title.get(turkish) == title);
        let label = if alike { format!("{title} · {}", pack.title.get(turkish)) } else { title.to_string() };
        let off = topics.iter().all(|id| app.kept.off.contains(*id));
        let least = topics.iter().map(|id| app.kept.progress.of(id).step).min().unwrap_or(0);
        let detail = if off { app.t("kapalı", "off") } else { format!("{}/{}", green(&topics), topics.len()) };
        let (tone, kind) = if off { (Tone::Muted, "branch-off") } else { (tone(least), "branch-on") };
        items.push(TreeItem { expandable: true, ..row(format!("branch:{}/{}", pack.id, branch.id), label, detail, "folder", tone, kind) });
    }
    items
}
