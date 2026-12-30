//! What the user sees: the card under a session and the skill tree.

use dojo_engine::{
    changes::Sign,
    packs::{Branch, Question, Topic},
    progress::{GREEN, Moved, REPEATS, TopicProgress, Why},
};

use crate::{
    bindings::kuana::extension::types::{Card, CardChoice, CardLine, LineChange, Tone, TreeItem},
    ninja, ranking,
    store::{self, App, CardState, Reading},
};

/// The most of the agent's closing words shown over its changes.
const SAID: usize = 1500;

fn choice(id: impl Into<String>, label: impl Into<String>, tone: Tone) -> CardChoice {
    CardChoice { id: id.into(), label: label.into(), tone }
}

fn lines(lines: &[(Sign, String)]) -> Vec<CardLine> {
    let change = |sign: &Sign| match sign {
        Sign::Same => LineChange::Same,
        Sign::Added => LineChange::Added,
        Sign::Removed => LineChange::Removed,
    };
    // Without the indentation all of them share: a card is narrow.
    let indent = |text: &str| text.len() - text.trim_start_matches([' ', '\t']).len();
    let shared = lines.iter().filter(|(_, text)| !text.trim().is_empty()).map(|(_, text)| indent(text)).min().unwrap_or(0);
    lines.iter().map(|(sign, text)| CardLine { change: change(sign), text: text.get(shared..).unwrap_or_default().to_string() }).collect()
}

/// Plain text for a Markdown part: `List<int>` and `a * b` stay as written.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '<' | '>' | '[' | ']' | '#' | '|' | '~' | '&' | '!') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn place(path: &str, line: u32) -> String {
    format!("{}:{line}", path.rsplit(['/', '\\']).next().unwrap_or(path))
}

fn doc_link(app: &App, topic: &Topic) -> String {
    topic.docs.first().map(|url| format!("[{}]({url})", app.t("Resmi doküman", "Official documentation"))).unwrap_or_default()
}

/// The card a session shows now, if any.
pub fn of(app: &App, session: &str) -> Option<Card> {
    let state = app.sessions.by_id.get(session)?;
    if app.kept.tracks.is_empty() {
        return Some(welcome(app));
    }
    if let Some(shown) = &state.exam {
        return ninja::card(app, shown);
    }
    if let Some(asked) = &state.ranked {
        return Some(ranking::card(app, asked));
    }
    match (&state.card, &state.reading) {
        (Some(card), reading) => question(app, card, reading.as_ref()),
        (None, Some(reading)) if state.reading_open => piece(app, reading),
        _ => None,
    }
}

fn welcome(app: &App) -> Card {
    Card {
        title: app.t("Beklerken öğren", "Learn while you wait"),
        detail: None,
        text: app.t(
            "Bir roadmap seç. Ajan çalışırken yazdığı kodla ilgili sorular burada çıkar. Yalnızca seçtiğin roadmap'in soruları indirilir.",
            "Choose a roadmap. While the agent works, questions about its code show here. Only that roadmap's questions are downloaded.",
        ),
        code_title: None,
        code: vec![],
        choices: vec![choice("choose-track", app.t("Roadmap seç", "Choose a roadmap"), Tone::Normal)],
        note: None,
        actions: vec![],
    }
}

/// A question as a card shows it: its text, since when it's so, its code.
pub fn asked(q: &Question, turkish: bool) -> String {
    let mut text = plain(q.text.get(turkish));
    if let Some(since) = &q.since {
        text.push_str(&format!(" _({}+)_", plain(since)));
    }
    if let Some(code) = &q.code {
        text.push_str(&format!("\n\n```\n{code}\n```"));
    }
    text
}

fn question(app: &App, card: &CardState, reading: Option<&Reading>) -> Option<Card> {
    let turkish = app.turkish();
    let topic = app.topic(&card.topic)?;
    let q = topic.questions.iter().find(|q| q.id == card.question)?;
    let progress = app.kept.progress.of(&topic.id);
    let step = card.moved.map_or(progress.step, |m| m.from);
    let why = match card.why {
        Why::Code => app.t("yazılan koddan", "from this code"),
        Why::Due => app.t(&format!("tekrar {step}/{REPEATS}"), &format!("repeat {step}/{REPEATS}")),
        Why::Basics if step == 0 => app.t("yeni konu", "new topic"),
        Why::Basics => app.t("yeni soru", "new question"),
    };
    // Two roadmaps can name a topic alike: say whose it is, unless they share it.
    let whose: Vec<&str> = app.kept.tracks.iter().filter(|c| app.topics_of(c).contains(&topic.id.as_str())).filter_map(|c| Some(app.track_of(c)?.1.title.get(turkish))).collect();
    let why = match whose[..] {
        [one] if app.kept.tracks.len() > 1 => format!("{why} · {one}"),
        _ => why,
    };
    let text = asked(q, turkish);

    let choices: Vec<CardChoice> = card
        .order
        .iter()
        .filter_map(|ix| q.options.get(*ix).map(|o| (*ix, o)))
        .map(|(ix, option)| {
            let (mark, tone) = match card.picked {
                Some(_) if ix == q.answer => ("✓ ", Tone::Success),
                Some(picked) if ix == picked => ("✗ ", Tone::Error),
                Some(_) => ("", Tone::Muted),
                None => ("", Tone::Normal),
            };
            choice(format!("option:{ix}"), format!("{mark}{}", option.get(turkish)), tone)
        })
        .collect();
    let mut note = None;
    let mut actions = Vec::new();
    match card.picked {
        None => actions.push(choice("later", app.t("Sonra", "Later"), Tone::Muted)),
        Some(picked) => {
            let right = picked == q.answer;
            let head = if right { app.t("Doğru.", "Right.") } else { app.t("Yanlış.", "Not quite.") };
            note = Some(format!("**{head}** {}\n\n{}{} · {}", plain(q.why.get(turkish)), gained(app, &topic.id, card.moved), next_repeat(app, &progress), doc_link(app, topic)));
            if card.code.is_some() {
                actions.push(choice("open", app.t("Kodu dosyada aç", "Open the code"), Tone::Muted));
            }
            if let Some(reading) = reading {
                let n = reading.pieces.len();
                actions.push(choice("read", app.t(&format!("Değişiklikleri oku ({n})"), &format!("Read the changes ({n})")), Tone::Muted));
            }
            actions.insert(0, choice("more", app.t("Bir soru daha", "Another question"), Tone::Normal));
        }
    }
    Some(Card {
        title: topic.title.get(turkish).to_string(),
        detail: Some(why),
        text,
        code_title: card.code.as_ref().map(|c| place(&c.path, c.line)),
        code: card.code.as_ref().map(|c| lines(&c.lines)).unwrap_or_default(),
        choices,
        note,
        actions,
    })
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
        1.. => format!("**+{points}** · "),
        0 => String::new(),
        _ => format!("**−{points}** · "),
    }
}

/// "4 days to the next repeat (3/7)".
fn next_repeat(app: &App, p: &TopicProgress) -> String {
    match p.due() {
        _ if p.green() => app.t("Konu yeşil: bir daha sorulmaz", "The topic is green: it won't be asked again"),
        Some(day) => {
            let (days, step) = ((day - store::today()).max(0), p.step);
            app.t(&format!("Sonraki tekrar {days} gün sonra ({step}/{REPEATS})"), &format!("Next repeat in {} ({step}/{REPEATS})", in_days(days)))
        }
        None => app.t("Bu konu yeniden sorulacak", "This topic will be asked again"),
    }
}

fn piece(app: &App, reading: &Reading) -> Option<Card> {
    let turkish = app.turkish();
    let shown = reading.pieces.get(reading.at)?;
    let (at, of) = (reading.at + 1, reading.pieces.len());
    let topic = shown.topic.as_ref().and_then(|id| app.topic(id));
    // What the agent said of it all, once, over the first piece.
    let mut text = String::new();
    if reading.at == 0 && !reading.said.trim().is_empty() {
        text = reading.said.chars().take(SAID).collect();
        if reading.said.chars().count() > SAID {
            text.push('…');
        }
    }
    let note = topic.map(|topic| {
        // An explanation of a question already answered: others would give answers away.
        let p = app.kept.progress.of(&topic.id);
        let known = topic.choices().filter(|q| p.asked(&q.id).is_some()).map(|q| q.why.get(turkish)).next();
        let told = known.map(|why| format!(": {}", plain(why))).unwrap_or_default();
        format!("**{}**{told} · {}", plain(topic.title.get(turkish)), doc_link(app, topic))
    });
    let mut actions = Vec::new();
    if at < of {
        actions.push(choice("next", app.t("Sonraki değişiklik", "Next change"), Tone::Normal));
    } else {
        actions.push(choice("done", app.t("Bitti", "Done"), Tone::Normal));
    }
    if at > 1 {
        actions.push(choice("previous", app.t("Önceki", "Previous"), Tone::Muted));
    }
    actions.push(choice("open", app.t("Dosyada aç", "Open in the file"), Tone::Muted));
    if topic.is_some() {
        actions.push(choice("ask-this", app.t("Bu kodla ilgili soru sor", "Ask me about this code"), Tone::Muted));
    }
    Some(Card {
        title: app.t("Neler değişti", "What changed"),
        detail: Some(format!("{at}/{of}")),
        text,
        code_title: Some(place(&shown.path, shown.piece.line)),
        code: lines(&shown.piece.lines),
        choices: vec![],
        note,
        actions,
    })
}

// ---- The skill tree ----

/// Red until its third repeat, yellow until all seven, then green.
fn tone(step: u8) -> Tone {
    match step {
        GREEN.. => Tone::Success,
        3.. => Tone::Warning,
        _ => Tone::Error,
    }
}

pub fn tree(app: &App, parent: Option<&str>) -> Vec<TreeItem> {
    let turkish = app.turkish();
    let wanted = app.wanted();
    let green = |ids: &[&String]| ids.iter().filter(|id| app.kept.progress.of(id).green()).count();
    let row = |id: String, label: String, detail: String, icon: &str, tone: Tone, kind: &str| TreeItem {
        id,
        label,
        detail: Some(detail),
        icon: Some(icon.into()),
        tone,
        kind: Some(kind.into()),
        expandable: false,
        command: None,
    };
    if let Some(parent) = parent {
        let Some((_, branch)) = app.branches().find(|(p, b)| parent == format!("branch:{}/{}", p.id, b.id)) else { return Vec::new() };
        let topics = branch.topics.iter().filter(|t| wanted.contains(&t.id));
        return topics
            .map(|topic| {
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
                TreeItem { command: Some("ask-topic".into()), ..row(format!("topic:{}", topic.id), topic.title.get(turkish).into(), detail, icon, tone, kind) }
            })
            .collect();
    }
    if app.shown().and_then(|c| app.track_of(c)).is_none() {
        let hint = app.t("tıkla", "click");
        let item = row("track".into(), app.t("Roadmap seç", "Choose a roadmap"), hint, "download", Tone::Normal, "track");
        return vec![TreeItem { command: Some("choose-track".into()), ..item }];
    }
    let map = row("map".into(), app.t("Beceri haritası", "Skill map"), app.t("aç", "open"), "folder-tree", Tone::Normal, "map");
    // All of them together; a roadmap's own is on its map.
    let score = row("score".into(), app.t("Developer puanı", "Developer score"), in_points(app, app.score()), "bolt", Tone::Normal, "score");
    let mut items = vec![TreeItem { command: Some("map".into()), ..score }, TreeItem { command: Some("map".into()), ..map }];
    for chosen in &app.kept.tracks {
        let (Some(title), Some((_, track))) = (app.title_of(chosen), app.track_of(chosen)) else { continue };
        let topics = app.topics_of(chosen);
        let known = topics.iter().filter(|id| app.kept.progress.of(id).green()).count();
        let detail = format!("{known}/{}", topics.len());
        let (icon, tone) = if known == topics.len() { ("circle-check", Tone::Success) } else { ("pin", Tone::Normal) };
        let head = row(format!("track:{}", chosen.track), format!("{title} · {}", app.rank_of(chosen)), detail, icon, tone, "track");
        items.push(TreeItem { command: Some("choose-track".into()), ..head });
        if !track.languages.is_empty() && app.language_of(chosen).is_none() {
            let language = row(format!("language:{}", chosen.track), app.t("Dilini seç", "Choose your language"), app.t("tıkla", "click"), "code-xml", Tone::Warning, "language");
            items.push(TreeItem { command: Some("language".into()), ..language });
        }
    }
    let add = row("add-track".into(), app.t("Roadmap ekle", "Add a roadmap"), app.t("tıkla", "click"), "plus", Tone::Muted, "add");
    items.push(TreeItem { command: Some("choose-track".into()), ..add });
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
