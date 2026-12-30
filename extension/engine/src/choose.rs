//! Which question comes next: one about the code being written, else a repeat
//! that's due, else the next from the basics up.

use std::cmp::Reverse;

use crate::{
    packs::{Question, Topic},
    progress::{Progress, TopicProgress, Why},
};

#[derive(Clone, Copy, Debug)]
pub struct Pick<'a> {
    pub topic: &'a Topic,
    pub question: &'a Question,
    pub why: Why,
}

/// The hardest level asked out of turn: middle questions wait until no simple
/// one is left in the topics that are on, hard ones until no middle one is.
fn band(topics: &[&Topic], progress: &Progress) -> u8 {
    let easiest = topics
        .iter()
        .filter_map(|t| {
            let p = progress.of(&t.id);
            if p.green() { None } else { t.choices().filter(|q| !p.knows(&q.id)).map(|q| q.level).min() }
        })
        .min();
    easiest.unwrap_or(4).max(2)
}

/// The highest level open in a topic: the one after the highest known (the
/// next it has questions for).
fn open_level(topic: &Topic, p: &TopicProgress) -> u8 {
    topic.choices().map(|q| q.level).filter(|l| *l > p.level).min().unwrap_or(4)
}

/// The simplest open question not known yet, not one asked today.
fn fresh<'a>(topic: &'a Topic, p: &TopicProgress, upto: u8, today: i64) -> Option<&'a Question> {
    let upto = upto.min(open_level(topic, p));
    topic.choices().filter(|q| q.level <= upto && !p.knows(&q.id) && p.asked(&q.id) != Some(today)).min_by_key(|q| q.level)
}

/// The question asked longest ago, never one from today.
fn oldest<'a>(topic: &'a Topic, p: &TopicProgress, today: i64) -> Option<&'a Question> {
    topic.choices().filter(|q| p.asked(&q.id).is_some_and(|day| day < today)).min_by_key(|q| p.asked(&q.id))
}

/// A question of one topic, for its repeat or because the code is about it.
fn of_topic<'a>(topic: &'a Topic, p: &TopicProgress, upto: u8, today: i64) -> Option<&'a Question> {
    fresh(topic, p, upto, today).or_else(|| oldest(topic, p, today))
}

/// `topics`: the ones that are on, in the roadmap's order. `about`: how much
/// the code is about each, the most first (`matching`).
pub fn next<'a>(topics: &[&'a Topic], about: &[(String, f32)], progress: &Progress, today: i64) -> Option<Pick<'a>> {
    let on: Vec<(&'a Topic, TopicProgress)> = topics.iter().map(|t| (*t, progress.of(&t.id))).filter(|(_, p)| !p.green()).collect();

    // Topics that can still go up today come before ones that already did.
    let mut code: Vec<_> = about.iter().filter_map(|(id, _)| on.iter().find(|(t, _)| t.id == *id)).collect();
    code.sort_by_key(|(_, p)| p.up == Some(today));
    for (topic, p) in code {
        if let Some(question) = of_topic(topic, p, 4, today) {
            return Some(Pick { topic, question, why: Why::Code });
        }
    }

    let band = band(topics, progress);
    let mut due: Vec<_> = on.iter().filter(|(_, p)| p.is_due(today)).collect();
    due.sort_by_key(|(_, p)| p.due());
    for (topic, p) in due {
        if let Some(question) = of_topic(topic, p, band, today) {
            return Some(Pick { topic, question, why: Why::Due });
        }
    }

    // Level by level; in one, topics not begun first, in the roadmap's order.
    on.iter()
        .enumerate()
        .filter_map(|(ix, (topic, p))| fresh(topic, p, band, today).map(|q| ((q.level, p.step > 0, ix), *topic, q)))
        .min_by_key(|(key, _, _)| *key)
        .map(|(_, topic, question)| Pick { topic, question, why: Why::Basics })
}

/// A question of the topic the user picked themselves.
pub fn from_topic<'a>(topic: &'a Topic, progress: &Progress, today: i64) -> Option<Pick<'a>> {
    let p = progress.of(&topic.id);
    let why = if p.is_due(today) { Why::Due } else { Why::Basics };
    of_topic(topic, &p, 4, today).map(|question| Pick { topic, question, why })
}

/// Repeats that are due, the longest waiting first.
pub fn due<'a>(topics: &[&'a Topic], progress: &Progress, today: i64) -> Vec<&'a Topic> {
    let mut due: Vec<_> = topics.iter().filter(|t| progress.of(&t.id).is_due(today)).copied().collect();
    due.sort_by_key(|t| Reverse(today - progress.of(&t.id).due().unwrap_or(today)));
    due
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs::Kind;

    fn topic(id: &str, levels: &[u8]) -> Topic {
        let questions = levels.iter().enumerate().map(|(n, level)| Question { id: format!("{id}{n}"), kind: Kind::Choice, level: *level, ..Default::default() });
        Topic { id: id.into(), questions: questions.collect(), ..Default::default() }
    }

    fn asked(topics: &[&Topic], about: &[&str], p: &Progress, today: i64) -> Option<(String, Why)> {
        let about: Vec<_> = about.iter().map(|id| (id.to_string(), 1.)).collect();
        next(topics, &about, p, today).map(|pick| (pick.question.id.clone(), pick.why))
    }

    #[test]
    fn code_comes_first_then_repeats_then_the_basics() {
        let (a, b, c) = (topic("a", &[1, 2]), topic("b", &[1, 2]), topic("c", &[1, 2]));
        let on = [&a, &b, &c];
        let mut p = Progress::default();
        assert_eq!(asked(&on, &[], &p, 10), Some(("a0".into(), Why::Basics)));
        p.answer("a", "a0", 1, true, Why::Basics, 10);
        assert_eq!(asked(&on, &[], &p, 10), Some(("b0".into(), Why::Basics)));
        assert_eq!(asked(&on, &[], &p, 11), Some(("a1".into(), Why::Due)));
        assert_eq!(asked(&on, &["c"], &p, 11), Some(("c0".into(), Why::Code)));
        // A topic that's off isn't asked, whatever the code is about.
        assert_eq!(asked(&[&b], &["c"], &p, 11), Some(("b0".into(), Why::Basics)));
    }

    #[test]
    fn the_longest_waiting_repeat_is_first() {
        let (a, b) = (topic("a", &[1, 1]), topic("b", &[1, 1]));
        let mut p = Progress::default();
        p.answer("b", "b0", 1, true, Why::Basics, 1);
        p.answer("a", "a0", 1, true, Why::Basics, 3);
        assert_eq!(asked(&[&a, &b], &[], &p, 9), Some(("b1".into(), Why::Due)));
        assert_eq!(due(&[&a, &b], &p, 9).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    }

    #[test]
    fn harder_levels_wait_for_the_simple_ones_unless_the_code_asks() {
        let (a, b) = (topic("a", &[1, 2, 3, 4]), topic("b", &[1, 2]));
        let on = [&a, &b];
        let mut p = Progress::default();
        p.answer("a", "a0", 1, true, Why::Basics, 1);
        p.answer("a", "a1", 2, true, Why::Basics, 1);
        // a's middle question is open, but b has simple ones left.
        assert_eq!(asked(&on, &[], &p, 1), Some(("b0".into(), Why::Basics)));
        assert_eq!(asked(&on, &["a"], &p, 1), Some(("a2".into(), Why::Code)));
        // A repeat of a, meanwhile, asks a simple one again.
        assert_eq!(asked(&on, &[], &p, 2), Some(("a0".into(), Why::Due)));
        p.answer("b", "b0", 1, true, Why::Basics, 1);
        p.answer("b", "b1", 2, true, Why::Basics, 1);
        // None simple left anywhere: middle; the hard one isn't open before it.
        assert_eq!(asked(&on, &[], &p, 1), Some(("a2".into(), Why::Basics)));
        p.answer("a", "a2", 3, true, Why::Basics, 1);
        assert_eq!(asked(&on, &[], &p, 1), Some(("a3".into(), Why::Basics)));
    }

    #[test]
    fn only_what_is_on_counts_for_whats_left() {
        let (a, b) = (topic("a", &[1, 3]), topic("b", &[1]));
        let mut p = Progress::default();
        p.answer("a", "a0", 1, true, Why::Basics, 1);
        assert_eq!(asked(&[&a, &b], &[], &p, 1), Some(("b0".into(), Why::Basics)));
        assert_eq!(asked(&[&a], &[], &p, 1), Some(("a1".into(), Why::Basics)));
    }

    #[test]
    fn a_question_isnt_asked_twice_a_day_and_green_topics_never() {
        let a = topic("a", &[1, 1]);
        let mut p = Progress::default();
        p.answer("a", "a0", 1, false, Why::Basics, 1);
        assert_eq!(asked(&[&a], &["a"], &p, 1), Some(("a1".into(), Why::Code)));
        p.answer("a", "a1", 1, false, Why::Code, 1);
        assert_eq!(asked(&[&a], &["a"], &p, 1), None);
        assert_eq!(asked(&[&a], &[], &p, 2), Some(("a0".into(), Why::Basics)));
        p.topics.get_mut("a").unwrap().step = crate::progress::GREEN;
        assert_eq!(asked(&[&a], &["a"], &p, 400), None);
    }
}
