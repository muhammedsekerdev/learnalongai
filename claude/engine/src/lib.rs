//! LearnAlongAI's rules for Claude Code. The rules themselves are in `learnalongai-engine`,
//! the same ones every editor uses; here they're called with JSON and answer with
//! JSON, so the TypeScript side has none of its own.
//!
//! Build: `node build.mjs` in `claude/`.

use std::cell::RefCell;

use learnalongai_engine::{
    changes::{self, Piece, Sign},
    choose, matching,
    packs::{Index, Pack, Topic},
    private,
    progress::{Counts, GREEN, Progress, REPEATS, Why, points},
};
use serde::Deserialize;
use serde_json::{Value, json};

/// Lines of the user's code beside a question.
const CODE_LINES: usize = 12;

#[derive(Default)]
struct Rules {
    index: Option<Index>,
    /// With the checksum each was checked by.
    packs: Vec<(String, Pack)>,
}

/// A roadmap the user studies, as every editor keeps it.
#[derive(Clone, Deserialize)]
struct Chosen {
    track: String,
    #[serde(default)]
    language: Option<String>,
    rank: String,
}

/// A piece of a file as the edit's own diff has it: lines that begin with
/// ` `, `+` or `-`.
#[derive(Deserialize)]
struct Hunk {
    line: u32,
    lines: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Call {
    /// The list of roadmaps and packs.
    Open { index: String },
    /// The packs these roadmaps need, and whether each is here.
    Needs { tracks: Vec<Chosen> },
    /// A pack's text, taken only when it's the one the index names.
    Add { id: String, text: String },
    /// The next question: about the changed code, of one topic, or whichever is next.
    Pick {
        tracks: Vec<Chosen>,
        progress: Progress,
        today: i64,
        #[serde(default)]
        path: String,
        /// The project's folder.
        #[serde(default)]
        root: String,
        #[serde(default)]
        hunks: Vec<Hunk>,
        #[serde(default)]
        topic: Option<String>,
        /// The server's notes for badges, for who wants repeats for them.
        #[serde(default)]
        counts: Option<Counts>,
    },
    Answer { progress: Progress, topic: String, question: String, choice: usize, about_code: bool, today: i64 },
    /// Whether each file is private, for an editor that reads them itself: it asks first.
    Private {
        paths: Vec<String>,
        /// The project's folder, when the paths are whole.
        #[serde(default)]
        root: String,
    },
    /// What the panel shows.
    View { tracks: Vec<Chosen>, progress: Progress, today: i64 },
}

fn extension_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().and_then(|name| name.rsplit_once('.')).map_or("", |(_, ext)| ext)
}

/// The path from the project's folder on; whole when it's outside.
fn within<'a>(path: &'a str, root: &str) -> &'a str {
    let is_mark = |c: u8| matches!(c, b'/' | b'\\');
    let root = root.trim_end_matches(['/', '\\']);
    match path.as_bytes().split_at_checked(root.len()) {
        Some((start, [mark, ..])) if !root.is_empty() && is_mark(*mark) && start.iter().zip(root.as_bytes()).all(|(a, b)| a.eq_ignore_ascii_case(b) || is_mark(*a) && is_mark(*b)) => &path[root.len() + 1..],
        _ => path,
    }
}

/// The engine goes by the path in the project, so `secret-santa/` has ordinary
/// files; but one opened in `.ssh` itself has none.
fn is_private(path: &str, root: &str) -> bool {
    private::in_key_folder(root) || private::is_private(within(path, root))
}

/// The diff's hunks as pieces: each one's old and new lines, cut by the same
/// rule as in every editor, and without what may hold a password.
fn pieces(path: &str, root: &str, hunks: &[Hunk]) -> Vec<Piece> {
    if is_private(path, root) {
        return Vec::new();
    }
    let path = within(path, root);
    let side = |hunk: &Hunk, not: char| -> String { hunk.lines.iter().filter(|l| !l.starts_with(not) && !l.starts_with('\\')).map(|l| format!("{}\n", l.get(1..).unwrap_or_default().trim_end_matches('\r'))).collect() };
    hunks
        .iter()
        .flat_map(|hunk| {
            let found = private::pieces(path, &side(hunk, '+'), &side(hunk, '-'));
            found.into_iter().map(|piece| Piece { line: piece.line + hunk.line.saturating_sub(1), ..piece })
        })
        .collect()
}

/// The added lines a topic is about, with what's around them.
fn code_about(topic: &Topic, pieces: &[Piece]) -> Option<Value> {
    pieces.iter().find_map(|piece| {
        let added: Vec<&str> = piece.lines.iter().map(|(sign, text)| if *sign == Sign::Added { text.as_str() } else { "" }).collect();
        let at = matching::best_line(topic, &added)?;
        let (skipped, lines) = changes::trimmed(&piece.lines);
        let at = at.saturating_sub(skipped);
        let shown = changes::around(lines, at, CODE_LINES);
        // `around` keeps the last lines whole: where what it shows begins.
        let start = at.saturating_sub(CODE_LINES / 2).min(lines.len().saturating_sub(CODE_LINES));
        let before = piece.lines[..skipped + start].iter().filter(|(sign, _)| *sign != Sign::Removed).count() as u32;
        let lines: Vec<String> = shown.iter().map(|(sign, text)| format!("{}{text}", match sign { Sign::Same => ' ', Sign::Added => '+', Sign::Removed => '-' })).collect();
        Some(json!({ "line": piece.line + before, "lines": lines }))
    })
}

impl Rules {
    fn index(&self) -> Result<&Index, String> {
        self.index.as_ref().ok_or_else(|| "no index".into())
    }

    fn language<'a>(index: &Index, chosen: &'a Chosen) -> Option<&'a str> {
        let track = index.track(&chosen.track)?;
        chosen.language.as_deref().filter(|id| track.languages.iter().any(|l| l == id))
    }

    fn wanted(&self, tracks: &[Chosen]) -> Result<Vec<&str>, String> {
        let index = self.index()?;
        let roadmaps: Vec<_> = tracks.iter().map(|c| (c.track.as_str(), Self::language(index, c), c.rank.as_str())).collect();
        Ok(index.together(&roadmaps))
    }

    /// The packs these roadmaps are made of, each once: its id and checksum.
    fn needs(&self, tracks: &[Chosen]) -> Result<Vec<(&str, &str)>, String> {
        let index = self.index()?;
        let mut needs = Vec::new();
        for pack in tracks.iter().flat_map(|c| index.packs_of(&c.track, Self::language(index, c))) {
            let pack = (pack.id.as_str(), pack.sha256.as_str());
            if !needs.contains(&pack) {
                needs.push(pack);
            }
        }
        Ok(needs)
    }

    fn has(&self, id: &str, sha256: &str) -> bool {
        self.packs.iter().any(|(sum, pack)| pack.id == id && sum == sha256)
    }

    fn topic(&self, id: &str) -> Option<&Topic> {
        self.packs.iter().flat_map(|(_, p)| &p.branches).flat_map(|b| &b.topics).find(|t| t.id == id)
    }

    fn worth(&self, topic: &str, step: u8) -> i64 {
        i64::from(points(step) * self.index.as_ref().map_or(1, |i| i.times(topic)))
    }

    /// The packs of these roadmaps only: code isn't about a topic that isn't studied.
    fn studied(&self, tracks: &[Chosen]) -> Result<Vec<Pack>, String> {
        let needs = self.needs(tracks)?;
        Ok(self.packs.iter().filter(|(sum, pack)| needs.contains(&(pack.id.as_str(), sum.as_str()))).map(|(_, pack)| pack.clone()).collect())
    }

    fn run(&mut self, call: Call) -> Result<Value, String> {
        match call {
            Call::Open { index } => {
                let index = Index::read(&index)?;
                let tracks: Vec<Value> = index.tracks.iter().map(|t| json!({ "id": t.id, "title": t.title, "language": t.language_name(), "languages": t.languages })).collect();
                let ranks: Vec<Value> = index.ranks.iter().filter(|r| r.exam.is_none()).map(|r| json!({ "id": r.id, "title": r.title })).collect();
                self.packs.retain(|(sum, pack)| index.packs.iter().any(|p| p.id == pack.id && p.sha256 == *sum));
                self.index = Some(index);
                Ok(json!({ "tracks": tracks, "ranks": ranks }))
            }
            Call::Needs { tracks } => {
                let needs = self.needs(&tracks)?;
                Ok(needs.iter().map(|(id, sum)| json!({ "id": id, "sha256": sum, "here": self.has(id, sum) })).collect())
            }
            Call::Add { id, text } => {
                let sum = self.index()?.packs.iter().find(|p| p.id == id).map(|p| p.sha256.clone()).ok_or("the index has no such pack")?;
                let pack = Pack::read(text.as_bytes(), &sum)?;
                self.packs.retain(|(_, p)| p.id != id);
                self.packs.push((sum, pack));
                Ok(Value::Null)
            }
            Call::Pick { tracks, progress, today, path, root, hunks, topic, counts } => {
                let on: Vec<&Topic> = self.wanted(&tracks)?.iter().filter_map(|id| self.topic(id)).collect();
                let pieces = pieces(&path, &root, &hunks);
                let pick = if let Some(id) = topic {
                    self.topic(&id).and_then(|t| choose::from_topic(t, &progress, today))
                } else if hunks.is_empty() {
                    choose::next_with_badges(&on, &[], &progress, counts.as_ref(), today)
                } else {
                    let added: Vec<&str> = pieces.iter().flat_map(Piece::added).collect();
                    let about = matching::in_code(&self.studied(&tracks)?, extension_of(&path), &added.join("\n"));
                    choose::next(&on, &about, &progress, today).filter(|p| p.why == Why::Code)
                };
                Ok(pick.map_or(Value::Null, |p| {
                    let q = p.question;
                    json!({
                        "topic": p.topic.id, "title": p.topic.title, "docs": p.topic.docs.first(),
                        "question": q.id, "text": q.text, "since": q.since, "sample": q.code,
                        "options": q.options, "answer": q.answer, "explain": q.why,
                        "why": p.why, "step": progress.of(&p.topic.id).step,
                        "code": if p.why == Why::Code { code_about(p.topic, &pieces) } else { None },
                    })
                }))
            }
            Call::Answer { mut progress, topic, question, choice, about_code, today } => {
                let q = self.topic(&topic).and_then(|t| t.questions.iter().find(|q| q.id == question)).ok_or("no such question")?;
                let right = q.answer == choice;
                let why = if about_code { Why::Code } else { Why::Basics };
                let moved = progress.answer(&topic, &question, q.level, right, why, today);
                let now = progress.of(&topic);
                Ok(json!({
                    "right": right, "from": moved.from, "to": moved.to, "gained": self.worth(&topic, moved.to) - self.worth(&topic, moved.from),
                    "inDays": now.due().map(|day| (day - today).max(0)), "green": moved.to >= GREEN, "repeats": REPEATS, "progress": progress,
                }))
            }
            Call::Private { paths, root } => Ok(paths.iter().map(|path| is_private(path, &root)).collect()),
            Call::View { tracks, progress, today } => {
                let index = self.index()?;
                let wanted = self.wanted(&tracks)?;
                let due = wanted.iter().filter(|id| progress.of(id).is_due(today)).count();
                let roadmaps: Vec<Value> = tracks.iter().filter_map(|chosen| self.roadmap(index, chosen, &progress, today)).collect();
                Ok(json!({ "score": progress.score(|id| index.times(id)), "due": due, "repeats": REPEATS, "roadmaps": roadmaps }))
            }
        }
    }

    /// A roadmap as a tree: its ranks, and its branches up to the rank chosen,
    /// each a level below the ones it builds on.
    fn roadmap(&self, index: &Index, chosen: &Chosen, progress: &Progress, today: i64) -> Option<Value> {
        index.track(&chosen.track)?;
        let language = Self::language(index, chosen);
        let step = |id: &str| progress.of(id).step.min(GREEN);
        let greens = |ids: &[&str]| ids.iter().filter(|id| step(id) == GREEN).count();

        // Each rank's own topics: the ones the rank before doesn't ask for.
        let mut before: Vec<&str> = Vec::new();
        let mut here = None;
        let mut ranks = Vec::new();
        for rank in index.ranks.iter().filter(|r| r.exam.is_none()) {
            let upto = index.topics(&chosen.track, language, &rank.id);
            let own: Vec<&str> = upto.iter().copied().filter(|id| !before.contains(id)).collect();
            before = upto;
            let green = greens(&own);
            if here.is_none() && green < own.len() {
                here = Some(rank.id.as_str());
            }
            ranks.push(json!({
                "id": rank.id, "title": rank.title, "green": green, "topics": own.len(),
                "done": own.iter().map(|id| u32::from(step(id))).sum::<u32>(), "total": own.len() * usize::from(GREEN),
                "points": own.iter().map(|id| self.worth(id, step(id))).sum::<i64>(), "most": own.iter().map(|id| self.worth(id, GREEN)).sum::<i64>(),
                "isGoal": rank.id == chosen.rank, "isHere": here == Some(rank.id.as_str()),
            }));
        }

        let topics = index.topics(&chosen.track, language, &chosen.rank);
        // In this roadmap's own order: a pack another one shares may have come first.
        let packs: Vec<&Pack> = index.packs_of(&chosen.track, language).iter().filter_map(|info| self.packs.iter().find(|(sum, p)| p.id == info.id && *sum == info.sha256).map(|(_, p)| p)).collect();
        // `dotnet/oop` names a branch of another pack.
        let named = |pack: &Pack, id: &str| if id.contains('/') { id.to_string() } else { format!("{}/{id}", pack.id) };
        let drawn: Vec<(String, &Pack, &learnalongai_engine::packs::Branch)> =
            packs.iter().flat_map(|pack| pack.branches.iter().map(move |b| (named(pack, &b.id), *pack, b))).filter(|(_, _, b)| b.topics.iter().any(|t| topics.contains(&t.id.as_str()))).collect();
        let needs: Vec<Vec<usize>> = drawn.iter().map(|(_, pack, b)| b.needs.iter().filter_map(|id| drawn.iter().position(|(other, ..)| *other == named(pack, id))).collect()).collect();
        let mut levels = vec![0usize; drawn.len()];
        // As many times as there are branches: enough for any tree, and an end for a circle.
        for _ in 0..drawn.len() {
            for (ix, needs) in needs.iter().enumerate() {
                levels[ix] = needs.iter().map(|n| levels[*n] + 1).max().unwrap_or(0).min(drawn.len());
            }
        }
        let branches: Vec<Value> = drawn
            .iter()
            .zip(levels)
            .zip(&needs)
            .map(|(((id, pack, branch), level), needs)| {
                let needs: Vec<&str> = needs.iter().map(|ix| drawn[*ix].0.as_str()).collect();
                let of_rank: Vec<&Topic> = branch.topics.iter().filter(|t| topics.contains(&t.id.as_str())).collect();
                let shown: Vec<Value> = of_rank
                    .iter()
                    .map(|t| json!({ "id": t.id, "title": t.title, "step": step(&t.id), "inDays": progress.of(&t.id).due().map(|day| (day - today).max(0)) }))
                    .collect();
                let ids: Vec<&str> = of_rank.iter().map(|t| t.id.as_str()).collect();
                json!({ "id": id, "title": branch.title, "pack": pack.id, "packTitle": pack.title, "level": level, "needs": needs, "green": greens(&ids), "isBegun": ids.iter().any(|id| step(id) > 0), "topics": shown })
            })
            .collect();
        Some(json!({ "track": chosen.track, "language": language, "rank": chosen.rank, "green": greens(&topics), "topics": topics.len(), "ranks": ranks, "branches": branches }))
    }
}

thread_local! {
    static RULES: RefCell<Rules> = RefCell::default();
}

/// One call: `{ "ok": … }` or `{ "error": "…" }`.
pub fn answer(request: &[u8]) -> Vec<u8> {
    let result = serde_json::from_slice(request).map_err(|e| e.to_string()).and_then(|call| RULES.with_borrow_mut(|rules| rules.run(call)));
    let reply = match result {
        Ok(ok) => json!({ "ok": ok }),
        Err(error) => json!({ "error": error }),
    };
    reply.to_string().into_bytes()
}

/// Room for a request of `len` bytes, which `call` takes back.
#[unsafe(no_mangle)]
pub extern "C" fn room(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

/// Runs the request at `at`; the reply is a length (4 bytes, little-endian)
/// and that many bytes of JSON, until `done` takes it.
///
/// # Safety
/// `at` is from `room(len)`, with `len` bytes written there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call(at: *mut u8, len: usize) -> *mut u8 {
    // SAFETY: as the caller promises.
    let request = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len)) };
    let reply = answer(&request);
    let mut out = Vec::with_capacity(reply.len() + 4);
    out.extend_from_slice(&(reply.len() as u32).to_le_bytes());
    out.extend_from_slice(&reply);
    Box::into_raw(out.into_boxed_slice()).cast()
}

/// # Safety
/// `at` is from `call`, whose reply was `len` bytes long.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn done(at: *mut u8, len: usize) {
    // SAFETY: as the caller promises.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, len + 4)) });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(call: Value) -> Value {
        let reply: Value = serde_json::from_slice(&answer(call.to_string().as_bytes())).unwrap();
        assert!(reply["error"].is_null(), "{reply}");
        reply["ok"].clone()
    }

    #[test]
    fn a_hunk_is_shown_where_it_is_in_the_file() {
        let hunk = Hunk { line: 40, lines: [" a", " b", "-old", "+new", " c", " d"].map(String::from).to_vec() };
        let found = pieces("a.cs", "", &[hunk]);
        assert_eq!((found.len(), found[0].line, found[0].added()), (1, 40, vec!["new"]));
        let topic = Topic { words: vec!["new".into()], ..Default::default() };
        assert_eq!(code_about(&topic, &found), Some(json!({ "line": 42, "lines": ["-old", "+new"] })));
    }

    #[test]
    fn passwords_and_private_files_are_left_out() {
        let hunk = || Hunk { line: 1, lines: ["+var all = orders.Where(o => o.IsOpen);", "+var password = \"hunter2-hunter2\";"].map(String::from).to_vec() };
        assert!(pieces("C:\\shop\\.env", "", &[hunk()]).is_empty());
        let shown = format!("{:?}", pieces("a.cs", "", &[hunk()]));
        assert!(shown.contains("IsOpen") && !shown.contains("hunter2"), "{shown}");
    }

    /// The real packs: a changed C# file brings a question about it, and an answer moves its topic.
    #[test]
    fn the_real_packs_ask_about_real_code() {
        let packs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs");
        let read = |name: &str| std::fs::read_to_string(format!("{packs}/{name}.json")).unwrap();
        ask(json!({ "call": "open", "index": read("index") }));
        let tracks = json!([{ "track": "dotnet", "rank": "junior" }]);
        for pack in ask(json!({ "call": "needs", "tracks": tracks })).as_array().unwrap() {
            let id = pack["id"].as_str().unwrap();
            ask(json!({ "call": "add", "id": id, "text": read(id) }));
        }
        assert!(ask(json!({ "call": "needs", "tracks": tracks })).as_array().unwrap().iter().all(|p| p["here"] == true));

        let hunks = json!([{ "line": 1, "lines": ["+using System.Linq;", "+var big = numbers.Where(n => n > 10).Select(n => n * 2).ToList();"] }]);
        let pick = ask(json!({ "call": "pick", "tracks": tracks, "progress": {}, "today": 100, "path": "a/B.cs", "hunks": hunks }));
        assert_eq!(pick["why"], "Code");
        assert!(pick["code"]["lines"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().contains(".Where(")), "{pick}");
        // Code about nothing that's studied asks nothing; without code, the basics.
        assert!(ask(json!({ "call": "pick", "tracks": tracks, "progress": {}, "today": 100, "path": "a.txt", "hunks": [{ "line": 1, "lines": ["+hello"] }] })).is_null());
        assert_eq!(ask(json!({ "call": "pick", "tracks": tracks, "progress": {}, "today": 100 }))["why"], "Basics");

        let right = ask(json!({ "call": "answer", "progress": {}, "topic": pick["topic"], "question": pick["question"], "choice": pick["answer"], "aboutCode": true, "today": 100 }));
        assert_eq!((&right["right"], &right["to"], &right["inDays"]), (&json!(true), &json!(1), &json!(1)));
        let view = ask(json!({ "call": "view", "tracks": tracks, "progress": right["progress"], "today": 101 }));
        assert_eq!((&view["due"], &view["score"]), (&json!(1), &right["gained"]));

        // The tree: every topic of the rank once, a branch below what it builds on, and the ranks' own topics.
        let road = &view["roadmaps"][0];
        let branches = road["branches"].as_array().unwrap();
        assert_eq!(branches.iter().map(|b| b["topics"].as_array().unwrap().len() as u64).sum::<u64>(), road["topics"].as_u64().unwrap());
        assert!(branches[0]["level"] == 0 && branches.iter().any(|b| b["level"] == 1), "{road}");
        let ranks = road["ranks"].as_array().unwrap();
        assert_eq!((ranks.len(), &ranks[0]["done"], &ranks[0]["isGoal"], &ranks[0]["isHere"], &ranks[1]["isHere"]), (3, &json!(1), &json!(true), &json!(true), &json!(false)));
        assert_eq!(ranks[0]["points"], right["gained"]);
    }

    #[test]
    fn a_path_counts_from_the_project_on() {
        let hunk = |lines: &[&str]| [Hunk { line: 1, lines: lines.iter().map(|l| l.to_string()).collect() }];
        let asks = |path: &str, root: &str| !pieces(path, root, &hunk(&["+a: 1"])).is_empty();
        assert!(asks("C:\\x\\aws-secrets-rotator\\app\\a.yaml", "c:/x/aws-secrets-rotator/"));
        assert!(asks("/x/aws-secrets-rotator/a.yaml", "/x/aws-secrets-rotator"));
        for (path, root) in [
            ("/x/shop/secrets/a.yaml", "/x/shop"),
            ("/x/shop/.env", "/x/shop"),
            // Outside the project the whole path counts, and so does one that only begins alike.
            ("/x/secrets/a.yaml", "/x/shop"),
            ("/x/secrets-old/a.yaml", "/x/secrets"),
            ("/x/secrets/a.yaml", ""),
            // The project is the folder with the keys.
            ("/home/a/.aws/config", "/home/a/.aws"),
            ("C:\\Users\\a\\.ssh\\config", "C:\\Users\\a\\.ssh\\"),
        ] {
            assert!(!asks(path, root), "{path} in {root}");
        }
        // Only its line end changed.
        assert!(pieces("a.cs", "", &hunk(&["-int a;\r", "+int a;"])).is_empty());
    }

    #[test]
    fn an_editor_can_ask_whether_files_are_private() {
        assert_eq!(ask(json!({ "call": "private", "paths": ["src/a.cs", ".env", "secrets/a.yaml"] })), json!([false, true, true]));
        assert_eq!(ask(json!({ "call": "private", "paths": ["/x/secrets/a.yaml", "/x/secrets/.env"], "root": "/x/secrets" })), json!([false, true]));
        assert_eq!(ask(json!({ "call": "private", "paths": ["config"], "root": "/home/a/.aws" })), json!([true]));
    }
}
