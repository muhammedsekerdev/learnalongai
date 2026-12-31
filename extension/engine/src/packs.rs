//! What `tools/build.mjs` writes to `packs/`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Both {
    pub tr: String,
    pub en: String,
}

impl Both {
    pub fn get(&self, turkish: bool) -> &str {
        if turkish { &self.tr } else { &self.en }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Index {
    pub format: u32,
    pub packs: Vec<PackInfo>,
    pub ranks: Vec<Rank>,
    pub tracks: Vec<Track>,
    /// What a topic's points are multiplied by, where the server changed it.
    #[serde(default)]
    pub times: HashMap<String, u32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PackInfo {
    pub id: String,
    pub title: Both,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Rank {
    pub id: String,
    pub title: Both,
    /// The level its exam asks (Ninja); it has no topics of its own.
    #[serde(default)]
    pub exam: Option<u8>,
}

/// A roadmap: the topics each rank asks for.
#[derive(Clone, Debug, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: Both,
    /// What it's called where a language is chosen, if it's a language's.
    #[serde(default)]
    pub language: Option<Both>,
    /// The languages' roadmaps to choose from: with one, its ranks ask for
    /// that one's topics too.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Languages still being written, by name.
    #[serde(default)]
    pub soon: Vec<String>,
    /// The packs its own topics are in.
    pub packs: Vec<String>,
    #[serde(default)]
    pub junior: Vec<String>,
    #[serde(default)]
    pub middle: Vec<String>,
    #[serde(default)]
    pub senior: Vec<String>,
}

pub const FORMAT: u32 = 1;

impl Track {
    /// What to call it as a language: an index from before languages were
    /// chosen has only its title.
    pub fn language_name(&self) -> &Both {
        self.language.as_ref().unwrap_or(&self.title)
    }

    /// The topics of one rank.
    fn asks(&self, rank: &str) -> &[String] {
        match rank {
            "junior" => &self.junior,
            "middle" => &self.middle,
            _ => &self.senior,
        }
    }
}

impl Index {
    pub fn read(json: &str) -> Result<Index, String> {
        let index: Index = serde_json::from_str(json).map_err(|e| format!("index.json: {e}"))?;
        if index.format != FORMAT {
            return Err(format!("index.json has format {}, this version reads {FORMAT}", index.format));
        }
        Ok(index)
    }

    pub fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    /// What a topic's rank multiplies its points by: Junior 1, Middle 2,
    /// Senior 4. It has the same rank in every roadmap, so it counts alike
    /// whichever are on; the easiest if they ever differ, and 1 for a topic
    /// no roadmap has any more. The server may give one topic another number.
    pub fn times(&self, topic: &str) -> u32 {
        if let Some(times) = self.times.get(topic) {
            return *times;
        }
        let on = |asks: fn(&Track) -> &Vec<String>| self.tracks.iter().any(|t| asks(t).iter().any(|id| id == topic));
        if on(|t| &t.junior) {
            1
        } else if on(|t| &t.middle) {
            2
        } else if on(|t| &t.senior) {
            4
        } else {
            1
        }
    }

    /// `track`, after the language chosen for it if it has that one.
    fn sources(&self, track: &str, language: Option<&str>) -> Vec<&Track> {
        let Some(track) = self.track(track) else { return Vec::new() };
        let language = language.filter(|id| track.languages.iter().any(|l| l == id)).and_then(|id| self.track(id));
        language.into_iter().chain([track]).collect()
    }

    /// The packs `track` is made of with that language.
    pub fn packs_of(&self, track: &str, language: Option<&str>) -> Vec<&PackInfo> {
        let mut packs: Vec<&PackInfo> = Vec::new();
        for id in self.sources(track, language).into_iter().flat_map(|t| &t.packs) {
            if !packs.iter().any(|p| p.id == *id) {
                packs.extend(self.packs.iter().find(|p| p.id == *id));
            }
        }
        packs
    }

    /// The topics of `track` (and its language) up to `rank`, easier ranks
    /// first, each once.
    pub fn topics(&self, track: &str, language: Option<&str>, rank: &str) -> Vec<&str> {
        self.together(&[(track, language, rank)])
    }

    /// The topics of several roadmaps, each with its language and rank: rank
    /// by rank, a topic of each in turn, so none waits for another to end.
    /// One they share is there once.
    pub fn together(&self, roadmaps: &[(&str, Option<&str>, &str)]) -> Vec<&str> {
        const RANKS: [&str; 3] = ["junior", "middle", "senior"];
        let mut seen = HashSet::new();
        let mut topics = Vec::new();
        for (at, name) in RANKS.iter().enumerate() {
            let goes_there = |rank: &str| RANKS.iter().position(|r| *r == rank).unwrap_or(RANKS.len() - 1) >= at;
            let mut lists: Vec<_> = roadmaps
                .iter()
                .filter(|(_, _, rank)| goes_there(rank))
                .map(|(track, language, _)| self.sources(track, *language).into_iter().flat_map(|t| t.asks(name)).map(String::as_str))
                .collect();
            loop {
                let round: Vec<&str> = lists.iter_mut().filter_map(Iterator::next).collect();
                if round.is_empty() {
                    break;
                }
                topics.extend(round.into_iter().filter(|id| seen.insert(*id)));
            }
        }
        topics
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pack {
    pub id: String,
    pub title: Both,
    /// Extensions of the files its topics can be about; empty: any file.
    #[serde(default)]
    pub files: Vec<String>,
    pub branches: Vec<Branch>,
}

impl Pack {
    /// A downloaded pack, only if it's the one the index names.
    pub fn read(bytes: &[u8], sha256: &str) -> Result<Pack, String> {
        let found: String = Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect();
        if found != sha256 {
            return Err("the pack isn't the one the index names (its SHA-256 differs)".into());
        }
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Branch {
    pub id: String,
    #[serde(flatten)]
    pub title: Both,
    /// Branches (of its pack) that come before it.
    #[serde(default)]
    pub needs: Vec<String>,
    pub topics: Vec<Topic>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Topic {
    pub id: String,
    pub title: Both,
    #[serde(rename = "match")]
    pub words: Vec<String>,
    pub docs: Vec<String>,
    pub questions: Vec<Question>,
}

impl Topic {
    pub fn choices(&self) -> impl Iterator<Item = &Question> {
        self.questions.iter().filter(|q| q.kind == Kind::Choice)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Choice,
    Written,
    Coding,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Question {
    pub id: String,
    pub kind: Kind,
    pub level: u8,
    pub text: Both,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub options: Vec<Both>,
    #[serde(default)]
    pub answer: usize,
    #[serde(default)]
    pub why: Both,
    /// The version it needs ("C# 14").
    #[serde(default)]
    pub since: Option<String>,
}
