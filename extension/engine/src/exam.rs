//! The Ninja exam: hard questions from all over a roadmap, once every topic
//! up to Senior is green. It can be left and gone on with later. A roadmap
//! whose exam is passed gives half as many points again.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{
    packs::Topic,
    progress::{Progress, points},
};

/// Questions in an exam, each from another topic; fewer if there aren't as many.
pub const QUESTIONS: usize = 40;
/// The level they are of.
pub const LEVEL: u8 = 4;
/// Right answers it takes, in a hundred: 34 of 40.
pub const PASS: usize = 85;
/// Days before a failed exam can be taken again.
pub const WAIT: i64 = 7;

/// A roadmap with the language chosen for it: each has an exam of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Road {
    pub track: String,
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exams {
    /// Begun and not over yet.
    going: Vec<Going>,
    /// How each roadmap's last one ended.
    ended: Vec<Ended>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Going {
    road: Road,
    /// Topic and question, in the order they're asked.
    left: Vec<(String, String)>,
    /// Topics answered wrong.
    #[serde(default)]
    missed: Vec<String>,
    right: usize,
    of: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    pub road: Road,
    pub day: i64,
    pub right: usize,
    pub of: usize,
    pub passed: bool,
    /// Topics answered wrong.
    #[serde(default)]
    pub missed: Vec<String>,
}

/// Why an exam can't begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// This many topics aren't green yet.
    Topics(usize),
    /// The last one was failed: this many days to go.
    Wait(i64),
    Passed,
    /// There's nothing to ask.
    Empty,
}

impl Exams {
    pub fn last(&self, road: &Road) -> Option<&Ended> {
        self.ended.iter().find(|e| e.road == *road)
    }

    /// Whether the roadmap's exam is passed: for good, also when topics are
    /// added to it later.
    pub fn passed(&self, road: &Road) -> bool {
        self.last(road).is_some_and(|e| e.passed)
    }

    /// The roadmaps whose exams are passed.
    pub fn ninjas(&self) -> impl Iterator<Item = &Road> {
        self.ended.iter().filter(|e| e.passed).map(|e| &e.road)
    }

    /// Whether an exam can begin, or go on. `topics`: all of the roadmap's, up
    /// to Senior.
    pub fn open(&self, road: &Road, topics: &[&str], progress: &Progress, today: i64) -> Result<(), Closed> {
        if self.passed(road) {
            return Err(Closed::Passed);
        }
        if self.going.iter().any(|g| g.road == *road) {
            return Ok(());
        }
        let left = topics.iter().filter(|id| !progress.of(id).green()).count();
        if left > 0 {
            return Err(Closed::Topics(left));
        }
        match self.last(road).map(|e| e.day + WAIT - today) {
            Some(days) if days > 0 => Err(Closed::Wait(days)),
            _ => Ok(()),
        }
    }

    /// Begins one, or goes on with the one begun. `topics` are the roadmap's,
    /// shuffled: the questions are the first ones' hardest.
    pub fn begin(&mut self, road: &Road, topics: &[&Topic], progress: &Progress, today: i64) -> Result<(), Closed> {
        let ids: Vec<&str> = topics.iter().map(|t| t.id.as_str()).collect();
        self.open(road, &ids, progress, today)?;
        if self.going.iter().any(|g| g.road == *road) {
            return Ok(());
        }
        let hard = |t: &&Topic| t.choices().find(|q| q.level == LEVEL).map(|q| (t.id.clone(), q.id.clone()));
        let left: Vec<_> = topics.iter().filter_map(hard).take(QUESTIONS).collect();
        if left.is_empty() {
            return Err(Closed::Empty);
        }
        self.going.push(Going { road: road.clone(), right: 0, of: left.len(), missed: Vec::new(), left });
        Ok(())
    }

    /// The topic and question asked now, and which one it is of how many.
    pub fn now(&self, road: &Road) -> Option<(&str, &str, usize, usize)> {
        let g = self.going.iter().find(|g| g.road == *road)?;
        let (topic, question) = g.left.first()?;
        Some((topic, question, g.of - g.left.len() + 1, g.of))
    }

    /// Notes the answer to the question asked now. How the exam ended, after
    /// its last one.
    pub fn answer(&mut self, road: &Road, right: bool, today: i64) -> Option<Ended> {
        let g = self.going.iter_mut().find(|g| g.road == *road && !g.left.is_empty())?;
        let (topic, _) = g.left.remove(0);
        if right {
            g.right += 1;
        } else {
            g.missed.push(topic);
        }
        self.end(road, today)
    }

    /// Leaves out the questions new packs don't have any more, so an exam
    /// never waits for one that can't be shown.
    pub fn keep(&mut self, road: &Road, there: impl Fn(&str, &str) -> bool, today: i64) -> Option<Ended> {
        let g = self.going.iter_mut().find(|g| g.road == *road)?;
        let before = g.left.len();
        g.left.retain(|(topic, question)| there(topic, question));
        g.of -= before - g.left.len();
        if g.of == 0 {
            // Not one was answered: it never was.
            self.going.retain(|g| g.road != *road);
            return None;
        }
        self.end(road, today)
    }

    fn end(&mut self, road: &Road, today: i64) -> Option<Ended> {
        let at = self.going.iter().position(|g| g.road == *road && g.left.is_empty())?;
        let Going { road, right, of, missed, .. } = self.going.remove(at);
        let ended = Ended { road, day: today, right, of, passed: right * 100 >= of * PASS, missed };
        self.ended.retain(|e| e.road != ended.road);
        self.ended.push(ended.clone());
        Some(ended)
    }
}

/// The developer score with the exams: topics of a roadmap whose exam is
/// passed (`ninja`) give half as many points again, and once however many
/// such roadmaps share them. `times` as for `Progress::score`.
pub fn score(progress: &Progress, times: impl Fn(&str) -> u32, ninja: &HashSet<&str>) -> u32 {
    let (mut plain, mut more) = (0, 0);
    for (id, topic) in &progress.topics {
        let points = points(topic.step) * times(id);
        *if ninja.contains(id.as_str()) { &mut more } else { &mut plain } += points;
    }
    plain + more * 3 / 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        packs::{Kind, Question},
        progress::{GREEN, TopicProgress},
    };

    fn road(track: &str) -> Road {
        Road { track: track.into(), language: None }
    }

    /// Topics of one simple and one hard question each.
    fn topics(n: usize) -> Vec<Topic> {
        let question = |id: String, level| Question { id, kind: Kind::Choice, level, ..Default::default() };
        (0..n).map(|i| Topic { id: format!("t{i}"), questions: vec![question(format!("easy{i}"), 1), question(format!("hard{i}"), 4)], ..Default::default() }).collect()
    }

    fn green(topics: &[Topic]) -> Progress {
        Progress { topics: topics.iter().map(|t| (t.id.clone(), TopicProgress { step: GREEN, ..Default::default() })).collect() }
    }

    /// Takes the whole exam with this many right answers.
    fn take(exams: &mut Exams, road: &Road, right: usize, today: i64) -> Ended {
        for n in 0.. {
            if let Some(ended) = exams.answer(road, n < right, today) {
                return ended;
            }
        }
        unreachable!()
    }

    #[test]
    fn it_opens_once_every_topic_is_green() {
        let topics = topics(50);
        let all: Vec<&Topic> = topics.iter().collect();
        let mut progress = green(&topics);
        progress.topics.get_mut("t7").unwrap().step = GREEN - 1;
        progress.topics.remove("t9");
        let mut exams = Exams::default();
        assert_eq!(exams.begin(&road("go"), &all, &progress, 100), Err(Closed::Topics(2)));
        assert_eq!(exams.now(&road("go")), None);

        exams.begin(&road("go"), &all, &green(&topics), 100).unwrap();
        assert_eq!(exams.now(&road("go")), Some(("t0", "hard0", 1, 40)), "a hard one, of 40");
        assert_eq!(exams.now(&road("sql")), None, "each roadmap has its own");
    }

    #[test]
    fn it_takes_34_of_40_and_a_week_after_failing() {
        let topics = topics(50);
        let all: Vec<&Topic> = topics.iter().collect();
        let (progress, go) = (green(&topics), road("go"));
        let mut exams = Exams::default();
        exams.begin(&go, &all, &progress, 100).unwrap();
        let ended = take(&mut exams, &go, 33, 100);
        assert_eq!((ended.right, ended.of, ended.passed), (33, 40, false));
        assert_eq!(ended.missed, ["t33", "t34", "t35", "t36", "t37", "t38", "t39"]);
        assert_eq!(exams.begin(&go, &all, &progress, 100), Err(Closed::Wait(7)));
        assert_eq!(exams.begin(&go, &all, &progress, 106), Err(Closed::Wait(1)));
        exams.begin(&go, &all, &progress, 107).unwrap();
        assert!(take(&mut exams, &go, 34, 107).passed);
        assert!(exams.passed(&go) && !exams.passed(&road("sql")));
        assert_eq!(exams.begin(&go, &all, &progress, 200), Err(Closed::Passed));
        assert_eq!(exams.ninjas().collect::<Vec<_>>(), [&go]);
    }

    #[test]
    fn it_goes_on_where_it_was_left() {
        let topics = topics(50);
        let all: Vec<&Topic> = topics.iter().collect();
        let (progress, go) = (green(&topics), road("go"));
        let mut exams = Exams::default();
        exams.begin(&go, &all, &progress, 100).unwrap();
        exams.answer(&go, true, 100);
        let mut exams: Exams = serde_json::from_str(&serde_json::to_string(&exams).unwrap()).unwrap();
        // Beginning again neither starts over nor asks for new topics.
        exams.begin(&go, &all, &Progress::default(), 130).unwrap();
        assert_eq!(exams.now(&go), Some(("t1", "hard1", 2, 40)));

        // An update that takes questions away makes it shorter.
        assert_eq!(exams.keep(&go, |topic, _| topic != "t1" && topic != "t5", 130), None);
        assert_eq!(exams.now(&go), Some(("t2", "hard2", 2, 38)));
        let ended = exams.keep(&go, |_, _| false, 130).unwrap();
        assert_eq!((ended.right, ended.of, ended.passed), (1, 1, true));

        let mut none = Exams::default();
        none.begin(&go, &all, &progress, 100).unwrap();
        assert_eq!(none.keep(&go, |_, _| false, 100), None);
        assert_eq!(none.open(&go, &["t0"], &progress, 100), Ok(()), "no answer, no result");
        assert_eq!(serde_json::from_str::<Exams>("{}").unwrap(), Exams::default());
    }

    #[test]
    fn a_ninja_roadmap_gives_half_again() {
        let step = |step| TopicProgress { step, ..Default::default() };
        // 64 Junior and 128 Middle of the roadmap, 64 of another one.
        let progress = Progress { topics: [("a", GREEN), ("b", GREEN), ("c", GREEN)].map(|(id, s)| (id.to_string(), step(s))).into() };
        let times = |id: &str| if id == "b" { 2 } else { 1 };
        assert_eq!(score(&progress, times, &HashSet::new()), 256);
        assert_eq!(score(&progress, times, &HashSet::new()), progress.score(times));
        assert_eq!(score(&progress, times, &HashSet::from(["a", "b"])), 192 * 3 / 2 + 64);
        assert_eq!(score(&progress, times, &HashSet::from(["a", "b", "c", "gone"])), 384);
    }
}
