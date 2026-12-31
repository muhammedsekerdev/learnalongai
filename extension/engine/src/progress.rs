//! What the user knows, by topic: the step its repeats are on, and which of
//! its questions they've answered. Days are whole days since 1970 (UTC), so
//! nothing depends on the hour someone sits down.
//!
//! Steps: 0 not begun; 1 to 6 waiting for that repeat, 1, 2, 4, 8, 16 and
//! 32 days after the last answer; 7 green, for good. An older LearnAlongAI had
//! one more: its 8 is green too.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Repeats a topic takes to be green.
pub const REPEATS: u8 = 6;
pub const GREEN: u8 = REPEATS + 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    #[serde(default)]
    pub topics: BTreeMap<String, TopicProgress>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TopicProgress {
    pub step: u8,
    /// The day the wait for the next repeat counts from.
    pub last: i64,
    /// The day it last went a step up: one a day at most.
    #[serde(default)]
    pub up: Option<i64>,
    /// The highest level answered right, which opens the next one.
    #[serde(default)]
    pub level: u8,
    #[serde(default)]
    pub questions: BTreeMap<String, Asked>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    /// Whether the last answer was right.
    pub known: bool,
    pub day: i64,
}

/// Why a question is asked, which decides what a right answer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// It's about the code being written.
    Code,
    /// Its repeat is due.
    Due,
    /// Next from the basics up.
    Basics,
    /// It counts for a badge again, by the server's own notes.
    Badge,
}

/// Where a topic is for its badges, by what the server saw itself: slower than
/// here, where questions about code count early. A topic it has no notes of
/// counts at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counted {
    pub step: u8,
    /// The first day a right answer counts again; none once green.
    #[serde(default)]
    pub next: Option<i64>,
}

/// By topic.
pub type Counts = BTreeMap<String, Counted>;

/// Days between the answer before and repeat `step` (1 to 6).
pub fn interval(step: u8) -> i64 {
    1 << (step.clamp(1, REPEATS) - 1)
}

/// What a Junior topic on this step is worth: 1, 2, 4, 8 and so on up to 32, and
/// nothing before the first right answer. Steps aren't added up, so a step
/// back halves it. The last repeat brings none: green keeps its 32 for good.
/// A harder rank's topic is worth `Index::times` that.
pub fn points(step: u8) -> u32 {
    if step == 0 { 0 } else { 1 << (step.min(REPEATS) - 1) }
}

impl TopicProgress {
    pub fn green(&self) -> bool {
        self.step >= GREEN
    }

    /// The day its next repeat is due; none before the first right answer and
    /// once green.
    pub fn due(&self) -> Option<i64> {
        (1..=REPEATS).contains(&self.step).then(|| self.last + interval(self.step))
    }

    pub fn is_due(&self, today: i64) -> bool {
        self.due().is_some_and(|day| day <= today)
    }

    pub fn knows(&self, question: &str) -> bool {
        self.questions.get(question).is_some_and(|q| q.known)
    }

    pub fn asked(&self, question: &str) -> Option<i64> {
        self.questions.get(question).map(|q| q.day)
    }
}

/// A step before and after an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    pub from: u8,
    pub to: u8,
}

impl Progress {
    pub fn of(&self, topic: &str) -> TopicProgress {
        self.topics.get(topic).cloned().unwrap_or_default()
    }

    /// The developer score: every topic once, however many roadmaps share it,
    /// also those of roadmaps that aren't on any more. `times` is what a
    /// topic's rank multiplies its points by.
    pub fn score(&self, times: impl Fn(&str) -> u32) -> u32 {
        self.topics.iter().map(|(id, t)| points(t.step) * times(id)).sum()
    }

    /// Notes an answer. Right: one step up when it's the topic's first, its
    /// repeat is due, or it was about the code being written (then at most
    /// one step a day); otherwise the question is known and the step stays.
    /// Wrong: one step back, never below the first repeat.
    pub fn answer(&mut self, topic: &str, question: &str, level: u8, right: bool, why: Why, today: i64) -> Moved {
        let t = self.topics.entry(topic.to_string()).or_default();
        let from = t.step;
        let due = t.is_due(today);
        t.questions.insert(question.to_string(), Asked { known: right, day: today });
        if t.green() {
            return Moved { from, to: from };
        }
        if right {
            t.level = t.level.max(level);
            if t.up != Some(today) && (from == 0 || due || why == Why::Code) {
                t.step += 1;
                t.up = Some(today);
                t.last = today;
            }
        } else {
            t.step = from.saturating_sub(1).max(from.min(1));
            t.last = today;
        }
        Moved { from, to: t.step }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_repeats_take_63_days() {
        let mut p = Progress::default();
        let start = 20_000;
        let mut days = Vec::new();
        for day in start.. {
            let t = p.of("linq");
            if t.green() {
                break;
            }
            if t.step == 0 || t.is_due(day) {
                p.answer("linq", &format!("q{day}"), 1, true, Why::Due, day);
                days.push(day - start);
            }
        }
        assert_eq!(days, [0, 1, 3, 7, 15, 31, 63]);
        assert_eq!(p.of("linq").due(), None, "green: never due again");
    }

    #[test]
    fn a_wrong_answer_goes_one_step_back() {
        let mut p = Progress::default();
        p.topics.insert("t".into(), TopicProgress { step: 6, last: 100, level: 2, ..Default::default() });
        assert_eq!(p.answer("t", "q", 2, false, Why::Due, 132), Moved { from: 6, to: 5 });
        assert_eq!(p.of("t").due(), Some(132 + 16), "16 days again, then 32");
        assert!(!p.of("t").knows("q"));
        assert_eq!(p.answer("t", "q", 2, true, Why::Due, 148), Moved { from: 5, to: 6 });
        assert_eq!(p.of("t").due(), Some(148 + 32));
        // The first repeat is the floor, and a topic never begun stays so.
        p.topics.insert("first".into(), TopicProgress { step: 1, last: 1, ..Default::default() });
        assert_eq!(p.answer("first", "q", 1, false, Why::Due, 2), Moved { from: 1, to: 1 });
        assert_eq!(p.answer("new", "q", 1, false, Why::Basics, 2), Moved { from: 0, to: 0 });
    }

    #[test]
    fn code_moves_a_topic_early_but_once_a_day() {
        let mut p = Progress::default();
        p.topics.insert("t".into(), TopicProgress { step: 3, last: 100, ..Default::default() });
        // Four days' wait, answered about code on day 101: eight from there.
        assert_eq!(p.answer("t", "a", 1, true, Why::Code, 101), Moved { from: 3, to: 4 });
        assert_eq!(p.of("t").due(), Some(109));
        assert_eq!(p.answer("t", "b", 1, true, Why::Code, 101), Moved { from: 4, to: 4 });
        assert_eq!(p.answer("t", "c", 1, true, Why::Code, 102), Moved { from: 4, to: 5 });
        // Asked for no such reason, it's known and the wait goes on.
        assert_eq!(p.answer("t", "d", 1, true, Why::Basics, 103), Moved { from: 5, to: 5 });
        assert_eq!(p.of("t").due(), Some(102 + 16));
        assert!(p.of("t").knows("d"));
    }

    #[test]
    fn points_double_by_step_and_fall_with_it() {
        let score = |p: &Progress| p.score(|_| 1);
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8].map(points), [0, 1, 2, 4, 8, 16, 32, 32, 32]);
        let mut p = Progress::default();
        assert_eq!(score(&p), 0);
        p.topics.insert("a".into(), TopicProgress { step: 4, last: 100, ..Default::default() });
        p.topics.insert("b".into(), TopicProgress { step: GREEN, ..Default::default() });
        assert_eq!(score(&p), 8 + 32);
        assert_eq!(p.score(|id| if id == "a" { 4 } else { 1 }), 32 + 32, "by its rank");
        p.answer("a", "q", 1, false, Why::Due, 108);
        assert_eq!(score(&p), 4 + 32, "a step back takes its points");
        p.answer("b", "q", 1, false, Why::Code, 108);
        assert_eq!(score(&p), 4 + 32, "green stays");
    }

    #[test]
    fn progress_reads_back() {
        let mut p = Progress::default();
        p.answer("t", "a", 2, true, Why::Basics, 5);
        assert_eq!(serde_json::from_str::<Progress>(&serde_json::to_string(&p).unwrap()).unwrap(), p);
        assert_eq!(serde_json::from_str::<Progress>("{}").unwrap(), Progress::default());
    }
}
