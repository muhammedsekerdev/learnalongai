//! What Dojo keeps in its folder: `progress.json` (what the user knows, which
//! roadmap, what's off), `sessions.json` (what each agent session's card
//! shows), `ranking.json` (see `ranking`), and `packs/`. A file is written beside itself and moved into
//! place, so a crash never leaves half of one.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashSet},
    fs,
    hash::{BuildHasher, Hasher, RandomState},
    io,
    time::{SystemTime, UNIX_EPOCH},
};

use dojo_engine::{
    changes::{Piece, Sign},
    exam::{self, Exams, Road},
    packs::{Branch, Index, Pack, Question, Topic, Track},
    progress::{Moved, Progress, Why, points},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    bindings::kuana::extension::host,
    ninja,
    ranking::{self, Asked, Ranking},
};

const KEPT: &str = "progress.json";
const SESSIONS: &str = "sessions.json";
pub const RANKING: &str = "ranking.json";
const INDEX: &str = "packs/index.json";
/// Sessions whose card is remembered.
const MAX_SESSIONS: usize = 20;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The roadmaps questions come from.
    pub tracks: Vec<Chosen>,
    /// The one the map draws; the first when there's none.
    pub shown: Option<String>,
    // The only one, from before there could be several.
    #[serde(skip_serializing)]
    track: Option<String>,
    #[serde(skip_serializing)]
    language: Option<String>,
    #[serde(skip_serializing)]
    rank: String,
    /// Topics the user turned off; their progress stays.
    pub off: BTreeSet<String>,
    pub progress: Progress,
    /// The Ninja exams, of roadmaps that are on or not.
    pub exams: Exams,
}

/// A roadmap the user studies.
#[derive(Clone, Serialize, Deserialize)]
pub struct Chosen {
    pub track: String,
    /// The language's roadmap chosen for it, for one that has them.
    #[serde(default)]
    pub language: Option<String>,
    pub rank: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sessions {
    /// The one a prompt went to last, where a question asked for shows.
    pub last: Option<String>,
    pub by_id: BTreeMap<String, SessionState>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionState {
    /// Whether this prompt brought its question.
    pub asked: bool,
    pub card: Option<CardState>,
    pub reading: Option<Reading>,
    /// The Ninja exam, over everything else.
    pub exam: Option<ninja::Shown>,
    /// A ranking question, over whatever else the card has.
    pub ranked: Option<Asked>,
    /// The changes are on the card, not a question.
    pub reading_open: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CardState {
    pub topic: String,
    pub question: String,
    pub why: Why,
    /// The options as shown, by their place in the pack.
    pub order: Vec<usize>,
    /// The option clicked.
    pub picked: Option<usize>,
    pub moved: Option<Moved>,
    pub code: Option<Code>,
}

/// The user's own code a question is about.
#[derive(Clone, Serialize, Deserialize)]
pub struct Code {
    pub path: String,
    pub line: u32,
    pub lines: Vec<(Sign, String)>,
}

impl Code {
    pub fn added(&self) -> String {
        self.lines.iter().filter(|(sign, _)| *sign == Sign::Added).map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("\n")
    }
}

/// A turn's changes, read piece by piece.
#[derive(Clone, Serialize, Deserialize)]
pub struct Reading {
    /// The agent's closing words.
    pub said: String,
    pub pieces: Vec<ReadingPiece>,
    pub at: usize,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ReadingPiece {
    pub path: String,
    pub piece: Piece,
    pub topic: Option<String>,
}

pub struct App {
    pub kept: Kept,
    pub sessions: Sessions,
    pub ranking: Ranking,
    pub index: Option<Index>,
    /// The index as downloaded, until its packs are here too.
    unsaved_index: Option<Vec<u8>>,
    pub packs: Vec<Pack>,
    settings: Value,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs `f` with what's kept, read the first time, and the settings as they
/// are now.
pub fn with<T>(f: impl FnOnce(&mut App) -> Result<T, String>) -> Result<T, String> {
    APP.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = Some(App::load()?);
        }
        let app = slot.as_mut().expect("just made");
        app.settings = serde_json::from_str(&host::settings()).unwrap_or_default();
        f(app)
    })
}

/// Whole days since 1970, UTC.
pub fn today() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as i64)
}

/// 0 to `len` in a random order.
pub fn shuffled(len: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    for ix in (1..len).rev() {
        order.swap(ix, RandomState::new().build_hasher().finish() as usize % (ix + 1));
    }
    order
}

/// None when there's no such file yet. One that doesn't read is an error, so
/// it's never taken for a fresh start and written over.
pub fn read<T: DeserializeOwned>(path: &str) -> Result<Option<T>, String> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|e| format!("{path} doesn't read: {e}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{path}: {e}")),
    }
}

fn write(path: &str, bytes: &[u8]) -> Result<(), String> {
    let beside = format!("{path}.new");
    fs::write(&beside, bytes).and_then(|()| fs::rename(&beside, path)).map_err(|e| format!("couldn't save {path}: {e}"))
}

impl App {
    fn load() -> Result<App, String> {
        let mut kept: Kept = read(KEPT)?.unwrap_or_default();
        if let Some(track) = kept.track.take().filter(|_| kept.tracks.is_empty()) {
            kept.tracks.push(Chosen { track, language: kept.language.take(), rank: std::mem::take(&mut kept.rank) });
        }
        // Cards are only what was showing: a broken file starts over.
        let sessions = read(SESSIONS).ok().flatten().unwrap_or_default();
        let index = fs::read_to_string(INDEX).ok().and_then(|text| Index::read(&text).ok());
        let mut app = App { kept, sessions, ranking: Ranking::new(ranking::load_kept()?), index, unsaved_index: None, packs: Vec::new(), settings: Value::Null };
        if !app.kept.tracks.is_empty() {
            app.packs = app.needs().into_iter().filter_map(|(id, sha256)| Pack::read(&fs::read(format!("packs/{id}.json")).ok()?, &sha256).ok()).collect();
        }
        Ok(app)
    }

    pub fn save_kept(&self) -> Result<(), String> {
        write(KEPT, &serde_json::to_vec(&self.kept).map_err(|e| e.to_string())?)
    }

    pub fn save_sessions(&mut self) -> Result<(), String> {
        // Their ids begin with when they began: the oldest go first.
        while self.sessions.by_id.len() > MAX_SESSIONS {
            self.sessions.by_id.pop_first();
        }
        write(SESSIONS, &serde_json::to_vec(&self.sessions).map_err(|e| e.to_string())?)
    }

    pub fn save_ranking(&self) -> Result<(), String> {
        write(RANKING, &serde_json::to_vec(&self.ranking.kept).map_err(|e| e.to_string())?)
    }

    pub fn session(&mut self, id: &str) -> &mut SessionState {
        self.sessions.by_id.entry(id.to_string()).or_default()
    }

    // ---- Settings ----

    pub fn turkish(&self) -> bool {
        self.settings["language"] != "en"
    }

    pub fn t(&self, turkish: &str, english: &str) -> String {
        if self.turkish() { turkish } else { english }.to_string()
    }

    pub fn setting(&self, key: &str) -> bool {
        self.settings[key].as_bool().unwrap_or(true)
    }

    pub fn text_setting(&self, key: &str) -> &str {
        self.settings[key].as_str().unwrap_or_default().trim()
    }

    // ---- Packs ----

    pub fn chosen(&self, track: &str) -> Option<&Chosen> {
        self.kept.tracks.iter().find(|c| c.track == track)
    }

    /// The roadmap the map draws, and that ranks and languages are changed of.
    pub fn shown(&self) -> Option<&Chosen> {
        self.kept.shown.as_deref().and_then(|id| self.chosen(id)).or(self.kept.tracks.first())
    }

    pub fn track_of(&self, chosen: &Chosen) -> Option<(&Index, &Track)> {
        let index = self.index.as_ref()?;
        Some((index, index.track(&chosen.track)?))
    }

    /// The language chosen for a roadmap: none when it has no languages, or
    /// the user hasn't chosen one.
    pub fn language_of<'a>(&self, chosen: &'a Chosen) -> Option<&'a str> {
        let (_, track) = self.track_of(chosen)?;
        chosen.language.as_deref().filter(|id| track.languages.iter().any(|l| l == id))
    }

    /// "Backend Developer · C# / .NET".
    pub fn title_of(&self, chosen: &Chosen) -> Option<String> {
        let (index, track) = self.track_of(chosen)?;
        let title = track.title.get(self.turkish());
        let language = self.language_of(chosen).and_then(|id| index.track(id)).map(|t| t.language_name().get(self.turkish()));
        Some(language.map_or_else(|| title.to_string(), |l| format!("{title} · {l}")))
    }

    /// The points a topic has on a step, by its rank.
    pub fn points(&self, topic: &str, step: u8) -> u32 {
        points(step) * self.times(topic)
    }

    fn times(&self, topic: &str) -> u32 {
        self.index.as_ref().map_or(1, |i| i.times(topic))
    }

    /// The developer score.
    pub fn score(&self) -> u32 {
        exam::score(&self.kept.progress, |topic| self.times(topic), &self.ninja_topics())
    }

    /// The topics of the roadmaps whose exams are passed.
    fn ninja_topics(&self) -> HashSet<&str> {
        self.index.iter().flat_map(|i| self.kept.exams.ninjas().flat_map(|r| i.topics(&r.track, r.language.as_deref(), "senior"))).collect()
    }

    /// The points an answer moved the score by, up or down: half as many
    /// again on a Ninja's roadmap (one that got new topics since).
    pub fn gained(&self, topic: &str, moved: Moved) -> i64 {
        let gained = i64::from(self.points(topic, moved.to)) - i64::from(self.points(topic, moved.from));
        if self.ninja_topics().contains(topic) { gained * 3 / 2 } else { gained }
    }

    /// What a roadmap's exam goes by.
    pub fn road(&self, chosen: &Chosen) -> Road {
        Road { track: chosen.track.clone(), language: self.language_of(chosen).map(str::to_string) }
    }

    /// The rank the user is after there, or Ninja once they are.
    pub fn rank_of(&self, chosen: &Chosen) -> String {
        let ninja = self.index.iter().flat_map(|i| &i.ranks).find(|r| r.exam.is_some()).filter(|_| self.kept.exams.passed(&self.road(chosen)));
        self.rank_title(ninja.map_or(&chosen.rank, |r| &r.id))
    }

    pub fn rank_title(&self, rank: &str) -> String {
        self.index.iter().flat_map(|i| &i.ranks).find(|r| r.id == rank).map_or(rank, |r| r.title.get(self.turkish())).to_string()
    }

    /// The topics one roadmap asks for up to its rank.
    pub fn topics_of(&self, chosen: &Chosen) -> Vec<&str> {
        self.index.as_ref().map(|i| i.topics(&chosen.track, self.language_of(chosen), &chosen.rank)).unwrap_or_default()
    }

    /// All of a roadmap's topics, whichever rank the user is after.
    pub fn all_topics_of(&self, chosen: &Chosen) -> Vec<&str> {
        self.index.as_ref().map(|i| i.topics(&chosen.track, self.language_of(chosen), "senior")).unwrap_or_default()
    }

    /// The packs the roadmaps are made of, each once, with their checksums.
    fn needs(&self) -> Vec<(String, String)> {
        let mut needs = Vec::new();
        for pack in self.kept.tracks.iter().filter_map(|c| Some(self.track_of(c)?.0.packs_of(&c.track, self.language_of(c)))).flatten() {
            let pack = (pack.id.clone(), pack.sha256.clone());
            if !needs.contains(&pack) {
                needs.push(pack);
            }
        }
        needs
    }

    /// Gets the packs that should be here and aren't, if there are any, and the
    /// list of roadmaps when it doesn't know a chosen one. Without a
    /// connection, what there is goes on working.
    pub fn complete(&mut self) {
        if !self.whole() {
            self.download_index().and_then(|()| self.download_packs()).ok();
        }
    }

    /// Whether the roadmaps are known and all their packs are here.
    pub fn whole(&self) -> bool {
        self.kept.tracks.iter().all(|c| self.track_of(c).is_some()) && self.packs.len() >= self.needs().len()
    }

    fn download(&self, file: &str) -> Result<Vec<u8>, String> {
        let source = self.settings["source"].as_str().unwrap_or_default().trim_end_matches('/');
        if source.is_empty() {
            return Err(self.t(
                "Soru paketlerinin adresi yok. Ayarlar → Eklentiler → Kuana Dojo → \"Where packs come from\" alanına yaz.",
                "There's no address for the question packs. Set it in Settings → Extensions → Kuana Dojo → \"Where packs come from\".",
            ));
        }
        let url = format!("{source}/{file}");
        let reply = host::http_request("GET", &url, &[], None)?;
        if reply.status != 200 {
            return Err(format!("{url}: HTTP {}", reply.status));
        }
        Ok(reply.body)
    }

    /// Gets the newest list of roadmaps and packs. It's saved with the packs it
    /// names: beside older ones it would leave them unreadable.
    pub fn download_index(&mut self) -> Result<(), String> {
        let bytes = self.download("index.json")?;
        let index = Index::read(&String::from_utf8_lossy(&bytes))?;
        self.index = Some(index);
        self.unsaved_index = Some(bytes);
        Ok(())
    }

    /// Adds a roadmap, or changes the language and rank of one there is, and
    /// shows it.
    pub fn choose(&mut self, chosen: Chosen) -> Result<(), String> {
        let shown = Some(chosen.track.clone());
        let mut tracks = self.kept.tracks.clone();
        match tracks.iter_mut().find(|c| c.track == chosen.track) {
            Some(there) => *there = chosen,
            None => tracks.push(chosen),
        }
        self.go_over(tracks, shown)
    }

    pub fn drop_track(&mut self, track: &str) -> Result<(), String> {
        let tracks = self.kept.tracks.iter().filter(|c| c.track != track).cloned().collect();
        self.go_over(tracks, self.kept.shown.clone())
    }

    /// Goes over to these roadmaps once their packs are here; when they can't
    /// be had, everything stays as it was.
    fn go_over(&mut self, tracks: Vec<Chosen>, shown: Option<String>) -> Result<(), String> {
        let before = (std::mem::replace(&mut self.kept.tracks, tracks), std::mem::replace(&mut self.kept.shown, shown));
        if let Err(e) = self.download_packs() {
            (self.kept.tracks, self.kept.shown) = before;
            return Err(e);
        }
        self.save_kept()
    }

    /// Downloads the packs the roadmaps need and don't have, and removes the
    /// ones they don't need. Progress is by topic, so none is lost.
    pub fn download_packs(&mut self) -> Result<(), String> {
        let (mut packs, mut new) = (Vec::new(), Vec::new());
        let needs = self.needs();
        for (id, sha256) in &needs {
            let path = format!("packs/{id}.json");
            let have = fs::read(&path).ok().and_then(|bytes| Pack::read(&bytes, sha256).ok());
            packs.push(match have {
                Some(pack) => pack,
                None => {
                    let bytes = self.download(&format!("{id}.json"))?;
                    let pack = Pack::read(&bytes, sha256).map_err(|e| format!("{id}: {e}"))?;
                    new.push((path, bytes));
                    pack
                }
            });
        }
        // Only once all of them are here.
        fs::create_dir_all("packs").map_err(|e| e.to_string())?;
        for (path, bytes) in new {
            write(&path, &bytes)?;
        }
        if let Some(bytes) = &self.unsaved_index {
            write(INDEX, bytes)?;
            self.unsaved_index = None;
        }
        for pack in self.index.iter().flat_map(|i| &i.packs).filter(|p| !needs.iter().any(|(id, _)| *id == p.id)) {
            fs::remove_file(format!("packs/{}.json", pack.id)).ok();
        }
        self.packs = packs;
        Ok(())
    }

    pub fn branches(&self) -> impl Iterator<Item = (&Pack, &Branch)> {
        self.packs.iter().flat_map(|p| p.branches.iter().map(move |b| (p, b)))
    }

    pub fn topic(&self, id: &str) -> Option<&Topic> {
        self.branches().flat_map(|(_, b)| &b.topics).find(|t| t.id == id)
    }

    pub fn question(&self, topic: &str, question: &str) -> Option<&Question> {
        self.topic(topic)?.questions.iter().find(|q| q.id == question)
    }

    /// The topics the roadmaps ask for up to their ranks, in turn.
    pub fn wanted(&self) -> Vec<String> {
        let Some(index) = &self.index else { return Vec::new() };
        let roadmaps: Vec<_> = self.kept.tracks.iter().map(|c| (c.track.as_str(), self.language_of(c), c.rank.as_str())).collect();
        index.together(&roadmaps).into_iter().map(str::to_string).collect()
    }

    pub fn is_on(&self, topic: &str) -> bool {
        !self.kept.off.contains(topic) && self.wanted().iter().any(|id| id == topic)
    }

    /// The topics questions come from: wanted and not turned off.
    pub fn on(&self) -> Vec<&Topic> {
        let mut seen = HashSet::new();
        self.wanted().iter().filter(|id| !self.kept.off.contains(*id) && seen.insert((*id).clone())).filter_map(|id| self.topic(id)).collect()
    }
}
