//! An agent's turns as Kuana tells them, and what the extension shows.
//! Build it first: `cargo build --release --target wasm32-wasip2`.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use wasmtime::{
    Config, Engine, Store,
    component::{Component, HasSelf, Linker, ResourceTable},
};
use wasmtime_wasi::{DirPerms, FilePerms, WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};

wasmtime::component::bindgen!({ path: "../wit", world: "extension" });

use kuana::extension::{
    host::Host,
    types::{Diagnostic, EditorState, HttpResponse, PanelContent, PickItem, ProcessOutput, ResultNode, Span, Status, TextEdit, Tone},
};

const PACKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs");
const WASM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/wasm32-wasip2/release/learnalongai.wasm");

/// The ranking server, for the tests that set it.
const SERVER: &str = "https://ranking.test";

struct Fake {
    wasi: WasiCtx,
    table: ResourceTable,
    settings: Value,
    /// Answers to the pick lists to come.
    picks: Vec<&'static str>,
    /// What the panel shows: its title and its lines.
    panel: Option<(String, Vec<String>)>,
    /// The lists the user was given to pick from.
    lists: Vec<Vec<PickItem>>,
    /// The project's files by path, and what they were in the last commit.
    files: HashMap<String, String>,
    commits: HashMap<String, String>,
    root: &'static str,
    /// Files that were read, in the project and in Git.
    seen: Vec<String>,
    downloads: Vec<String>,
    /// A file whose download fails.
    broken: Option<&'static str>,
    opened: Vec<(String, Option<u32>)>,
    notes: Vec<String>,
    status: Option<Status>,
    timers: Vec<String>,
    /// The keychain.
    secrets: HashMap<String, String>,
    /// What the ranking server is asked next, in turn, and answers.
    server: Vec<(&'static str, u16, Value)>,
    /// What it was asked: the method and path, the key, the body.
    told: Vec<(String, Option<String>, Value)>,
    /// The only program there is beside Git, and what it was run with.
    program: &'static str,
    ran: Vec<String>,
    /// What the user was asked to copy.
    copied: Vec<String>,
    /// What the user types when asked.
    typed: Option<String>,
}

impl WasiView for Fake {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl kuana::extension::types::Host for Fake {}

impl Host for Fake {
    fn refresh(&mut self, _: String, _: Option<String>) {}
    fn show_panel(&mut self, panel: String, title: Option<String>, content: PanelContent) {
        assert_eq!(panel, "question");
        let PanelContent::Text(lines) = content else { panic!("the panel shows text") };
        assert!(lines.iter().all(|l| !l.contains('\n')), "each line on its own: {lines:?}");
        self.panel = Some((title.unwrap(), lines));
    }
    fn open_file(&mut self, path: String, line: Option<u32>) -> Result<(), String> {
        self.opened.push((path, line));
        Ok(())
    }
    fn notify(&mut self, _: Tone, message: String, _: Option<String>) {
        self.notes.push(message);
    }
    fn ask_input(&mut self, _: String, initial: String, _: bool) -> Option<String> {
        self.copied.push(initial);
        self.typed.take()
    }
    fn confirm(&mut self, _: String, _: String, _: String) -> bool {
        true
    }
    fn settings(&mut self) -> String {
        self.settings.to_string()
    }
    fn project_root(&mut self) -> Option<String> {
        Some(self.root.into())
    }
    fn secret_get(&mut self, key: String) -> Option<String> {
        self.secrets.get(&key).cloned()
    }
    fn secret_set(&mut self, key: String, value: Option<String>) -> Result<(), String> {
        match value {
            Some(value) => self.secrets.insert(key, value),
            None => self.secrets.remove(&key),
        };
        Ok(())
    }
    fn set_diagnostics(&mut self, _: String, _: Vec<Diagnostic>) {}
    fn run_in_terminal(&mut self, _: String, _: String) -> Result<(), String> {
        Err("no".into())
    }
    fn run_process(&mut self, program: String, args: Vec<String>, cwd: Option<String>) -> Result<ProcessOutput, String> {
        if program == "git" {
            assert_eq!(args[..2], ["cat-file", "blob"]);
            let path = format!("{}/{}", cwd.unwrap(), args[2].strip_prefix("HEAD:./").unwrap());
            let old = self.commits.get(&path).cloned();
            self.seen.push(format!("HEAD:{path}"));
            return Ok(ProcessOutput { status: if old.is_some() { 0 } else { 128 }, stdout: old.unwrap_or_default(), stderr: String::new() });
        }
        if program != self.program {
            return Err("no such program".into());
        }
        self.ran.extend(args);
        Ok(ProcessOutput { status: 1, stdout: String::new(), stderr: String::new() })
    }
    fn http_request(&mut self, method: String, url: String, headers: Vec<(String, String)>, body: Option<Vec<u8>>) -> Result<HttpResponse, String> {
        if let Some(path) = url.strip_prefix(SERVER) {
            let asked = format!("{method} {path}");
            // A test that says nothing of badges has a server from before them.
            if asked == "GET /me/badges" && self.server.first().is_none_or(|(expected, ..)| *expected != asked) {
                return Ok(HttpResponse { status: 404, headers: vec![], body: vec![] });
            }
            assert!(!self.server.is_empty(), "{asked} wasn't expected");
            let (expected, status, answer) = self.server.remove(0);
            assert_eq!(asked, expected);
            let key = headers.into_iter().find(|(name, _)| name == "Authorization").map(|(_, value)| value);
            self.told.push((asked, key, body.map_or(Value::Null, |b| serde_json::from_slice(&b).unwrap())));
            return Ok(HttpResponse { status, headers: vec![], body: answer.to_string().into_bytes() });
        }
        let file = url.strip_prefix("http://127.0.0.1/packs/").ok_or(format!("unexpected address {url}"))?;
        self.downloads.push(file.to_string());
        if self.broken == Some(file) {
            return Err("the connection was lost".into());
        }
        let body = std::fs::read(format!("{PACKS}/{file}")).map_err(|e| e.to_string())?;
        Ok(HttpResponse { status: 200, headers: vec![], body })
    }
    fn read_project_file(&mut self, path: String) -> Result<String, String> {
        self.seen.push(path.clone());
        self.files.get(&path).cloned().ok_or(format!("{path} isn't there"))
    }
    fn editor(&mut self, _: Option<String>, _: bool) -> Result<Option<EditorState>, String> {
        Ok(None)
    }
    fn apply_edits(&mut self, _: String, _: u64, _: Vec<TextEdit>) -> Result<u64, String> {
        Err("no".into())
    }
    fn set_selections(&mut self, _: String, _: u64, _: Vec<Span>) -> Result<(), String> {
        Err("no".into())
    }
    fn write_project_file(&mut self, _: String, _: String) -> Result<(), String> {
        Err("no".into())
    }
    fn pick(&mut self, _: String, items: Vec<PickItem>) -> Option<String> {
        self.lists.push(items.clone());
        let id = (!self.picks.is_empty()).then(|| self.picks.remove(0))?;
        assert!(items.iter().any(|i| i.id == id), "{id} isn't in the list");
        Some(id.to_string())
    }
    fn show_results(&mut self, _: String, _: Vec<ResultNode>) -> Result<(), String> {
        Ok(())
    }
    fn set_status(&mut self, _: String, status: Option<Status>) {
        self.status = status;
    }
    fn set_timer(&mut self, name: String, _: u32, _: bool) {
        self.timers.push(name);
    }
    fn clear_timer(&mut self, name: String) {
        self.timers.retain(|t| *t != name);
    }
    fn spawn_process(&mut self, _: String, _: String, _: Vec<String>, _: Option<String>, _: Option<String>) -> Result<(), String> {
        Err("no".into())
    }
    fn kill_process(&mut self, _: String) {}
    fn append_panel(&mut self, _: String, _: Vec<String>) {}
}

/// The question as the user sees it, in the view and the panel.
#[derive(Clone, Debug)]
struct Card {
    title: String,
    detail: String,
    /// Each option's id, text and tone.
    choices: Vec<(String, String, Tone)>,
    actions: Vec<String>,
    /// The panel's, on one line.
    text: String,
}

struct App {
    store: Store<Fake>,
    code: Extension,
}

/// An empty folder of its own for one test.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl App {
    fn start(dir: &PathBuf) -> App {
        let engine = Engine::new(Config::new().wasm_component_model(true)).unwrap();
        let component = Component::from_file(&engine, WASM).expect("build the extension first");
        let mut linker = Linker::new(&engine);
        let mut wasi = wasmtime_wasi::p2::bindings::sync::LinkOptions::default();
        wasi.cli_exit_with_code(true);
        wasmtime_wasi::p2::add_to_linker_with_options_sync(&mut linker, &wasi).unwrap();
        Extension::add_to_linker::<_, HasSelf<_>>(&mut linker, |s: &mut Fake| s).unwrap();
        let wasi = WasiCtxBuilder::new().preopened_dir(dir, ".", DirPerms::all(), FilePerms::all()).unwrap().build();
        let fake = Fake {
            wasi,
            table: ResourceTable::new(),
            settings: json!({ "source": "http://127.0.0.1/packs/", "language": "en", "questions": true, "announce": true }),
            picks: vec![],
            panel: None,
            lists: vec![],
            files: HashMap::new(),
            commits: HashMap::new(),
            root: "C:/shop",
            seen: vec![],
            downloads: vec![],
            broken: None,
            opened: vec![],
            notes: vec![],
            status: None,
            timers: vec![],
            secrets: HashMap::new(),
            server: vec![],
            told: vec![],
            program: "explorer",
            ran: vec![],
            copied: vec![],
            typed: None,
        };
        let mut store = Store::new(&engine, fake);
        let code = Extension::instantiate(&mut store, &component, &linker).unwrap();
        code.call_activate(&mut store).unwrap().unwrap();
        App { store, code }
    }

    fn tell(&mut self, name: &str, path: Option<&str>, data: Value) {
        let data = Some(data.as_str().map_or_else(|| data.to_string(), str::to_string));
        let event = Event { name: name.into(), path: path.map(Into::into), language: None, data };
        self.code.call_on_event(&mut self.store, &event).unwrap().unwrap();
    }

    /// An agent begins a turn.
    fn begin(&mut self) {
        self.tell("agent-started", None, json!({ "session": "s", "agent": "kuana" }));
    }

    /// An agent has changed a file from what it was in the last commit.
    fn edit(&mut self, path: &str, old: Option<&str>, new: &str) {
        self.write(path, old, new);
        self.tell("agent-edited", Some(path), json!({ "session": "s", "agent": "kuana" }));
    }

    fn write(&mut self, path: &str, old: Option<&str>, new: &str) {
        let fake = self.store.data_mut();
        fake.files.insert(path.into(), new.into());
        match old {
            Some(old) => fake.commits.insert(path.into(), old.into()),
            None => fake.commits.remove(path),
        };
    }

    fn end(&mut self, files: &[&str]) {
        self.tell("agent-finished", None, json!({ "session": "s", "agent": "kuana", "files": files }));
    }

    /// Clicks a row under the question.
    fn click(&mut self, choice: &str) {
        let shown = self.card().expect("a question to answer");
        assert!(shown.choices.iter().any(|c| c.0 == choice) || shown.actions.contains(&choice.to_string()), "{choice} isn't there: {shown:?}");
        self.command("answer", Some(choice)).unwrap();
    }

    fn command(&mut self, name: &str, target: Option<&str>) -> Result<(), String> {
        self.code.call_run_command(&mut self.store, name, target).unwrap()
    }

    fn rows(&mut self, parent: Option<&str>) -> Vec<TreeItem> {
        self.code.call_children(&mut self.store, "skills", parent).unwrap().unwrap()
    }

    fn ranking(&mut self) -> Vec<TreeItem> {
        self.code.call_children(&mut self.store, "skills", Some("ranking")).unwrap().unwrap()
    }

    /// The rows under the ranking's, by their ids.
    fn ranking_ids(&mut self) -> Vec<String> {
        self.ranking().into_iter().map(|row| row.id).collect()
    }

    /// The topic of a question that waits to be opened.
    fn ready(&mut self) -> Option<String> {
        let row = self.rows(None).into_iter().find(|r| r.id == "question")?;
        (row.label == "A question is ready").then(|| row.detail.unwrap())
    }

    /// The question asked now, opened by the user if it wasn't.
    fn card(&mut self) -> Option<Card> {
        if self.ready().is_some() {
            self.command("status", None).unwrap();
        }
        let rows = self.rows(None);
        let head = rows.iter().find(|r| r.id == "question").filter(|r| r.detail.is_some())?.clone();
        let of = |kind: &str| -> Vec<TreeItem> { rows.iter().filter(|r| r.kind.as_deref() == Some(kind)).cloned().collect() };
        let choices: Vec<_> = of("option").into_iter().map(|r| (r.id, r.label.split_once(") ").unwrap().1.to_string(), r.tone)).collect();
        let (title, lines) = self.store.data().panel.clone().expect("the panel shows it");
        assert_eq!(title, format!("{} · {}", head.label, head.detail.as_ref().unwrap()));
        let text = lines.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(choices.iter().all(|(_, label, _)| text.contains(&label.split_whitespace().collect::<Vec<_>>().join(" "))), "the options are in the panel: {text}");
        Some(Card { title: head.label, detail: head.detail.unwrap(), choices, actions: of("action").into_iter().map(|r| r.id).collect(), text })
    }

    /// The ids of the right option and of a wrong one.
    fn right(&mut self) -> (String, String) {
        let card = self.card().unwrap();
        for pack in ["dotnet", "laravel", "backend-common", "mysql", "git"] {
            let pack: Value = serde_json::from_slice(&std::fs::read(format!("{PACKS}/{pack}.json")).unwrap()).unwrap();
            for branch in pack["branches"].as_array().unwrap() {
                for topic in branch["topics"].as_array().unwrap().iter().filter(|t| t["title"]["en"] == card.title.as_str()) {
                    for q in topic["questions"].as_array().unwrap().iter().filter(|q| q["kind"] == "choice") {
                        let labels: Vec<&str> = q["options"].as_array().unwrap().iter().map(|o| o["en"].as_str().unwrap()).collect();
                        if labels.iter().all(|l| card.choices.iter().any(|c| c.1 == *l)) {
                            let right = q["answer"].as_u64().unwrap();
                            return (format!("option:{right}"), format!("option:{}", (right + 1) % labels.len() as u64));
                        }
                    }
                }
            }
        }
        panic!("the question isn't in the packs: {card:?}");
    }

    /// A roadmap's ranks and its exam: id, what's beside it, tone.
    fn ranks(&mut self, track: &str) -> Vec<(String, String, Tone)> {
        self.rows(Some(&format!("track:{track}"))).into_iter().map(|r| (r.id, r.detail.unwrap(), r.tone)).collect()
    }

    /// The branches in the view, by pack and id.
    fn branches(&mut self) -> Vec<String> {
        self.rows(None).into_iter().filter_map(|r| r.id.strip_prefix("branch:").map(str::to_string)).collect()
    }

    /// How many topics all branches have.
    fn topics(&mut self) -> usize {
        self.branches().iter().map(|b| self.rows(Some(&format!("branch:{b}"))).len()).sum()
    }

    fn score(&mut self) -> String {
        self.rows(None).into_iter().find(|r| r.id == "score").unwrap().detail.unwrap()
    }

    fn with_track(dir: &PathBuf, track: &'static str, rank: &'static str) -> App {
        let mut app = App::start(dir);
        app.store.data_mut().picks = vec![track, rank];
        app.command("choose-track", None).unwrap();
        app
    }
}

const OLD: &str = "public class OrderService\n{\n    public string GetOrder(int id)\n    {\n        return _http.GetStringAsync($\"/orders/{id}\").Result;\n    }\n}\n";
const NEW: &str = "public class OrderService\n{\n    public async Task<string> GetOrderAsync(int id)\n    {\n        return await _http.GetStringAsync($\"/orders/{id}\");\n    }\n}\n";

const FILE: &str = "C:/shop/OrderService.cs";

#[test]
fn choosing_a_roadmap_downloads_only_its_packs() {
    let mut app = App::start(&folder("choose"));
    app.tell("project-opened", None, Value::Null);
    app.begin();
    assert_eq!(app.store.data().status.as_ref().unwrap().text, "LearnAlongAI · choose a roadmap");
    assert_eq!(app.rows(None)[0].command.as_deref(), Some("choose-track"));
    // The status bar leads to the roadmaps, then to a question.
    app.store.data_mut().picks = vec!["dotnet", "junior"];
    app.command("status", None).unwrap();
    assert_eq!(app.store.data().downloads, ["index.json", "dotnet.json", "git.json", "design.json"]);
    let card = app.card().unwrap();
    assert_eq!(card.detail, "new topic");
    assert_eq!((card.choices.len(), &card.actions[..]), (3, &["later".to_string(), "report".into()][..]));
    // The larger roadmap needs two more packs; those it has aren't fetched again.
    app.store.data_mut().picks = vec!["backend", "dotnet", "senior"];
    app.command("choose-track", None).unwrap();
    assert_eq!(app.store.data().downloads[4..], ["index.json", "backend-common.json", "mysql.json"]);
}

#[test]
fn a_question_is_about_the_code_being_written() {
    let dir = folder("code");
    let mut app = App::with_track(&dir, "dotnet", "middle");
    app.begin();
    assert!(app.card().is_none(), "nothing written yet");
    assert_eq!(app.store.data().timers, ["ask:s"]);
    app.edit(FILE, Some(OLD), NEW);
    // It says so, and waits for the user: nothing opens by itself.
    let title = app.ready().expect("a question");
    assert!(app.store.data().panel.is_none());
    assert_eq!(app.store.data().status.as_ref().unwrap().text, "LearnAlongAI · a question");
    assert_eq!(app.store.data().notes, [format!("A question is ready: {title}")]);
    let card = app.card().unwrap();
    assert_eq!((&card.title, card.detail.as_str()), (&title, "from this code"));
    assert!(title.to_lowercase().contains("async"), "{title}");
    assert_eq!(app.store.data().status.as_ref().unwrap().text, "LearnAlongAI · answer");
    assert!(card.text.contains("OrderService.cs:3") && card.text.contains("+ return await _http") && card.text.contains("- return _http"), "{}", card.text);
    assert!(!card.text.contains("Next repeat") && card.choices.iter().all(|c| c.2 == Tone::Normal), "no answer is given away");

    // The timer, more edits and the end leave the question waiting for its answer.
    app.tell("timer", None, json!("ask:s"));
    app.edit("C:/shop/B.cs", None, NEW);
    app.end(&[FILE, "C:/shop/B.cs"]);
    assert_eq!(app.card().unwrap().title, card.title);
    assert!(app.store.data().timers.is_empty());

    let (right, _) = app.right();
    app.click(&right);
    let answered = app.card().unwrap();
    assert!(answered.text.contains("Right.") && answered.text.contains("Next repeat in 1 day (1/6)") && answered.text.contains("Official documentation: https://"), "{}", answered.text);
    assert_eq!(answered.choices.iter().filter(|c| c.2 == Tone::Success).count(), 1);
    app.click("open");
    assert_eq!(app.store.data().opened, [(FILE.to_string(), Some(3))]);
    app.click("docs");
    assert!(app.store.data().ran[0].starts_with("https://"));
    app.click("done");
    assert!(app.card().is_none());

    // What's known is there after a restart.
    drop(app);
    let mut app = App::start(&dir);
    let rows = app.rows(None);
    let topics: Vec<_> = rows.iter().filter(|r| r.id.starts_with("branch:")).map(|r| r.id.clone()).collect();
    let topics: Vec<_> = topics.iter().flat_map(|b| app.rows(Some(b))).collect();
    assert_eq!(topics.iter().filter(|t| t.detail.as_deref() == Some("1/6 · in 1 day")).count(), 1);
}

/// An agent that doesn't say when it edits, a file that isn't in Git, and one
/// that hardly changed.
#[test]
fn what_an_agent_changed_is_found_in_the_files() {
    let mut app = App::with_track(&folder("changed"), "dotnet", "middle");
    app.begin();
    app.write(FILE, None, NEW);
    app.end(&[FILE]);
    let card = app.card().unwrap();
    assert!(card.detail == "from this code" && card.text.contains("+ return await _http"), "all of a new file is new: {card:?}");
    app.click("later");
    // Only what's new is asked about, not what the file had.
    app.begin();
    app.edit(FILE, Some(NEW), &format!("{NEW}// the end\n"));
    assert!(app.card().is_none());
    app.edit(FILE, Some(NEW), &NEW.replace('\n', "\r\n"));
    assert!(app.card().is_none(), "other line ends change nothing");
    // One that's gone, or isn't text.
    app.tell("agent-edited", Some("C:/shop/gone.cs"), json!({ "session": "s" }));
    app.edit("C:/shop/logo.cs", None, "await \0");
    assert!(app.card().is_none());
    app.end(&[FILE]);
    assert_eq!(app.card().unwrap().detail, "new topic", "nothing to ask of it: the next basic question");
}

#[test]
fn a_question_can_be_answered_from_the_status_bar() {
    let mut app = App::with_track(&folder("status"), "dotnet", "junior");
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let (right, _) = app.right();
    let labels: Vec<String> = app.card().unwrap().choices.into_iter().map(|c| c.1).collect();
    app.store.data_mut().picks = vec![right.leak()];
    app.command("status", None).unwrap();
    let list: Vec<String> = app.store.data().lists.last().unwrap().iter().map(|i| i.label.clone()).collect();
    assert_eq!(list[..3], [format!("A) {}", labels[0]), format!("B) {}", labels[1]), format!("C) {}", labels[2])]);
    assert!(app.card().unwrap().text.contains("Right."));
    // Then what comes after it; closing the list does nothing.
    app.command("status", None).unwrap();
    app.store.data_mut().picks = vec!["more"];
    app.command("status", None).unwrap();
    assert!(!app.store.data().lists.last().unwrap().iter().any(|i| i.id.starts_with("option:")), "it's answered");
    assert_eq!(app.card().unwrap().choices.len(), 3);
    assert_eq!(app.store.data().status.as_ref().unwrap().text, "LearnAlongAI · answer");
    app.click("later");
    assert_eq!(app.store.data().status.as_ref().unwrap().text, "LearnAlongAI");
}

/// Whether a file LearnAlongAI wrote has any of these; the packs aren't the user's.
fn written(dir: &Path, words: &[&str]) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.path().is_file()).any(|f| {
        let text = std::fs::read_to_string(f.path()).unwrap();
        words.iter().any(|w| text.contains(w))
    })
}

#[test]
fn the_code_is_neither_kept_nor_sent() {
    const THEIRS: [&str; 5] = ["OrderService", "GetOrder", "await _http", "no longer", "blocking"];
    let dir = folder("private");
    // What an older LearnAlongAI kept goes the first time this one is asked anything.
    for file in ["sessions.json", "sessions.json.new"] {
        std::fs::write(dir.join(file), json!({ "by_id": { "s": { "code": "await _http.Get();" } } }).to_string()).unwrap();
    }
    let mut app = joined(&dir);
    assert!(!written(&dir, &THEIRS) && !dir.join("sessions.json").exists());
    // Whatever a Kuana tells of the prompt and the answer changes nothing.
    app.tell("agent-started", None, json!({ "session": "s", "agent": "kuana", "prompt": "Fix the blocking GetOrder: use async/await and LINQ" }));
    assert!(app.card().is_none(), "a question waits for the code");
    app.edit(FILE, Some(OLD), NEW);
    assert!(app.card().unwrap().text.contains("await _http"));
    app.tell("agent-finished", None, json!({ "session": "s", "answer": "It no longer **blocks**.", "files": [FILE] }));
    assert!(!written(&dir, &THEIRS));
    let (right, _) = app.right();
    app.click(&right);
    assert!(!written(&dir, &THEIRS));
    app.store.data_mut().server = vec![("POST /me/progress", 204, Value::Null), ("GET /me/progress", 200, json!({ "topics": [] }))];
    app.tell("timer", None, json!("sync"));
    app.click("more");
    app.click("later");
    assert!(!written(&dir, &THEIRS));
    let sent = format!("{:?}", app.store.data().told);
    assert!(sent.contains("/me/progress") && !THEIRS.iter().any(|w| sent.contains(w)), "{sent}");
}

#[test]
fn passwords_stay_out_of_the_questions() {
    let mut app = App::with_track(&folder("passwords"), "dotnet", "junior");
    app.begin();
    // The same code is asked about in any other file. These aren't even read.
    let private = ["C:/shop/secrets.cs", "C:/shop/.env", "C:/shop/server.key", "C:/shop/k8s/secrets/db.yaml"];
    for path in private {
        app.edit(path, None, NEW);
        assert!(app.card().is_none(), "{path}");
    }
    app.end(&private);
    assert_eq!(app.card().unwrap().detail, "new topic");
    assert!(app.store.data().seen.is_empty(), "{:?}", app.store.data().seen);
    app.click("later");
    // A line with a password is left out of the code around it.
    app.begin();
    app.edit(FILE, Some(OLD), &NEW.replace("    {\n", "    {\n        var password = \"hunter2\";\n"));
    let card = app.card().unwrap();
    assert!(card.text.contains("+ …") && card.text.contains("+ return await") && !card.text.contains("hunter2"), "{}", card.text);
}

/// A project in a folder named for secrets has ordinary files.
#[test]
fn what_the_project_is_in_says_nothing_of_its_files() {
    let mut app = App::with_track(&folder("rotator"), "dotnet", "junior");
    app.store.data_mut().root = "C:/aws-secrets-rotator";
    app.begin();
    app.edit("C:/aws-secrets-rotator/.env", None, "/vendor/\n");
    assert!(app.store.data().seen.is_empty());
    app.edit("C:/aws-secrets-rotator/.gitignore", None, "/vendor/\nnode_modules/\n*.log\n");
    assert_eq!(app.ready().as_deref(), Some(".gitignore"));
}

/// Nor are the user's own keys read when their folder is the project.
#[test]
fn a_folder_of_keys_can_be_the_project() {
    let mut app = App::with_track(&folder("keys"), "dotnet", "junior");
    app.store.data_mut().root = "C:/Users/a/.aws";
    app.begin();
    app.edit("C:/Users/a/.aws/config", None, "/vendor/\n");
    app.edit("C:/Users/a/.aws/notes/Order.cs", None, NEW);
    assert!(app.store.data().seen.is_empty() && app.card().is_none());
}

#[test]
fn a_wrong_answer_teaches_and_later_leaves_nothing() {
    let mut app = App::with_track(&folder("wrong"), "dotnet", "junior");
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let first = app.card().unwrap();
    let (right, wrong) = app.right();
    app.click(&wrong);
    let card = app.card().unwrap();
    assert!(card.text.contains("Not quite."));
    let tone = |id: &str| card.choices.iter().find(|c| c.0 == id).unwrap().2;
    assert_eq!((tone(&right), tone(&wrong)), (Tone::Success, Tone::Error));
    // A click on another option after that changes nothing.
    app.command("answer", Some(&right)).unwrap();
    assert!(app.card().unwrap().text.contains("Not quite."));
    app.click("more");
    assert_ne!(app.card().unwrap().text, first.text);
    app.click("later");
    assert!(app.card().is_none());
}

#[test]
fn one_can_study_a_single_branch() {
    let mut app = App::start(&folder("only"));
    app.store.data_mut().picks = vec!["backend", "dotnet", "senior"];
    app.command("choose-track", None).unwrap();
    let sql = app.rows(None).into_iter().find(|r| r.id.starts_with("branch:mysql/")).unwrap();
    app.command("only", Some(&sql.id)).unwrap();
    let names: Vec<String> = app.rows(Some(&sql.id)).into_iter().map(|t| t.label).collect();
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    for _ in 0..5 {
        let card = app.card().unwrap();
        assert!(names.contains(&card.title), "{} isn't in {}", card.title, sql.label);
        let (right, _) = app.right();
        app.click(&right);
        app.click("more");
    }
    // C# code isn't asked about while its topics are off.
    app.click("later");
    app.begin();
    app.edit(FILE, Some(OLD), NEW);
    assert!(app.card().is_none());
    app.command("all-on", None).unwrap();
    assert!(app.rows(None).iter().all(|r| r.kind.as_deref() != Some("branch-off")));
}

#[test]
fn a_roadmap_opens_into_its_ranks() {
    let mut app = App::with_track(&folder("ranks"), "dotnet", "junior");
    assert_eq!(app.store.data().status.as_ref().unwrap().text, "LearnAlongAI", "the way to a question");
    let head = app.rows(None).into_iter().find(|r| r.id == "track:dotnet").unwrap();
    assert!(head.expandable && head.label == ".NET Developer · Junior" && head.detail.as_deref() == Some("0/33"));
    let ids: Vec<String> = app.ranks("dotnet").into_iter().map(|r| r.0).collect();
    assert_eq!(ids, ["rank:dotnet/junior", "rank:dotnet/middle", "rank:dotnet/senior", "ninja:dotnet"]);
    assert_eq!(app.topics(), 33, "as far as Junior");

    // A click on a rank grows the tree up to it, and back.
    for (rank, topics) in [("middle", 64), ("senior", 76), ("junior", 33)] {
        let row = app.rows(Some("track:dotnet")).into_iter().find(|r| r.id.ends_with(rank)).unwrap();
        app.command(row.command.as_deref().unwrap(), Some(&row.id)).unwrap();
        assert_eq!(app.topics(), topics, "{rank}");
        let goals: Vec<String> = app.rows(Some("track:dotnet")).into_iter().filter(|r| r.label.ends_with("your goal")).map(|r| r.id).collect();
        assert_eq!(goals, [format!("rank:dotnet/{rank}")]);
        // Code architecture is in a pack of its own, after the roadmap's.
        assert_eq!(app.branches().contains(&"design/architecture".to_string()), rank != "junior");
    }

    // A click on a topic asks about it, and the answer shows there.
    let branch = format!("branch:{}", app.branches()[0]);
    let topic = app.rows(Some(&branch))[0].clone();
    app.command(topic.command.as_deref().unwrap(), Some(&topic.id)).unwrap();
    assert_eq!(app.card().unwrap().title, topic.label);
    let (right, _) = app.right();
    app.click(&right);
    assert_eq!(app.rows(Some(&branch))[0].detail.as_deref(), Some("1/6 · in 1 day"));
    assert_eq!(app.ranks("dotnet")[0].2, Tone::Warning, "begun");
}

#[test]
fn a_backend_developer_chooses_the_language() {
    let mut app = App::start(&folder("language"));
    app.store.data_mut().picks = vec!["backend", "none", "senior"];
    app.command("choose-track", None).unwrap();
    assert_eq!(app.store.data().downloads, ["index.json", "backend-common.json", "mysql.json", "git.json"], "no C# unless it's chosen");
    let choose = app.rows(None).into_iter().find(|r| r.id == "language:backend").expect("the view offers the languages");
    assert!(!app.branches().iter().any(|b| b.starts_with("dotnet/")));

    // One that isn't ready says so, and changes nothing.
    app.store.data_mut().picks = vec!["soon:JavaScript / TypeScript"];
    app.command(choose.command.as_deref().unwrap(), Some(&choose.id)).unwrap();
    assert!(app.store.data().notes.last().unwrap().contains("JavaScript / TypeScript"));
    let before = app.store.data().downloads.len();

    app.store.data_mut().picks = vec!["dotnet"];
    app.command("language", Some(&choose.id)).unwrap();
    assert_eq!(app.store.data().downloads[before..], ["index.json", "dotnet.json", "design.json"]);
    let rows = app.rows(None);
    assert!(rows.iter().any(|r| r.id == "track:backend" && r.label == "Backend Developer · C# / .NET · Senior"));
    assert!(!rows.iter().any(|r| r.id == "language:backend"));
    assert!(app.branches().iter().any(|b| b.starts_with("dotnet/")));

    // Another language: its topics take the place of C#'s.
    app.store.data_mut().picks = vec!["laravel"];
    app.command("language", Some("track:backend")).unwrap();
    assert!(app.rows(None).iter().any(|r| r.label == "Backend Developer · PHP / Laravel · Senior"));
    let branches = app.branches();
    assert!(branches.iter().any(|b| b == "laravel/eloquent") && !branches.iter().any(|b| b.starts_with("dotnet/")));
    app.command("only", Some("branch:laravel/eloquent")).unwrap();
    app.begin();
    app.edit("C:/shop/OrderController.php", None, "<?php\n$orders = Order::with('customer')->get();\n");
    let card = app.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_str()), ("Eager loading and N+1", "from this code"));
}

#[test]
fn a_python_developer_is_asked_about_their_code() {
    let mut app = App::with_track(&folder("python"), "python", "senior");
    assert_eq!(app.store.data().downloads, ["index.json", "python.json", "git.json", "design.json"]);
    let branches = app.branches();
    assert!(["python/fastapi", "python/sqlalchemy", "python/py-testing"].iter().all(|id| branches.iter().any(|b| b == id)));
    app.begin();
    app.edit("C:/shop/orders.py", None, "orders = session.scalars(select(Order).options(selectinload(Order.items), joinedload(Order.customer))).all()\n");
    let card = app.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_str()), ("N+1 and eager loading", "from this code"));
}

#[test]
fn a_go_developer_is_asked_about_their_code() {
    let mut app = App::with_track(&folder("go"), "go", "senior");
    assert_eq!(app.store.data().downloads, ["index.json", "go.json", "git.json", "design.json"]);
    let branches = app.branches();
    assert!(["go/go-concurrency", "go/go-database", "go/go-testing"].iter().all(|id| branches.iter().any(|b| b == id)));
    app.begin();
    let new = "g, ctx := errgroup.WithContext(ctx)\ng.SetLimit(8)\nfor _, u := range urls {\n\tg.Go(func() error { return fetch(ctx, u) })\n}\nif err := g.Wait(); err != nil {\n\treturn err\n}\n";
    app.edit("C:/shop/fetch.go", None, new);
    let card = app.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_str()), ("Worker pools and errgroup", "from this code"));
}

#[test]
fn git_is_asked_about_in_any_language() {
    let mut app = App::with_track(&folder("git"), "laravel", "junior");
    let branches: Vec<String> = app.branches().into_iter().filter(|b| b.starts_with("git/")).collect();
    assert_eq!(branches, ["git/git-basics"], "as far as Junior");
    app.begin();
    app.edit("C:/shop/.gitignore", None, "/vendor/\nnode_modules/\n*.log\n");
    let card = app.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_str()), (".gitignore", "from this code"));
}

#[test]
fn a_lost_roadmap_list_comes_back() {
    let dir = folder("lost");
    drop(App::with_track(&dir, "python", "junior"));
    std::fs::remove_file(dir.join("packs/index.json")).unwrap();
    let mut app = App::start(&dir);
    app.store.data_mut().broken = Some("index.json");
    assert!(app.command("ask", None).is_err(), "it says why there's no question");
    app.store.data_mut().broken = None;
    app.command("ask", None).unwrap();
    assert!(app.card().is_some());
    assert!(app.rows(None).iter().any(|r| r.label == "Python Developer · Junior"));
    assert!(dir.join("packs/index.json").exists());
}

#[test]
fn several_roadmaps_are_on_at_once() {
    let dir = folder("several");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    app.store.data_mut().picks = vec!["laravel", "middle"];
    app.command("choose-track", None).unwrap();
    assert_eq!(app.store.data().downloads, ["index.json", "dotnet.json", "git.json", "design.json", "index.json", "laravel.json"], "both stay");
    let heads = |app: &mut App| -> Vec<String> { app.rows(None).into_iter().filter(|r| r.id.starts_with("track:")).map(|r| r.label).collect() };
    assert_eq!(heads(&mut app), [".NET Developer · Junior", "PHP Laravel Developer · Middle"]);

    let branches: Vec<String> = app.rows(None).into_iter().filter(|r| r.id.starts_with("branch:")).map(|r| r.label).collect();
    assert!(branches.contains(&"Testing · PHP / Laravel".to_string()) && branches.contains(&"Testing · .NET".to_string()) && branches.contains(&"Eloquent".to_string()), "{branches:?}");

    // Questions come from both, in turn.
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let mut from = Vec::new();
    for _ in 0..6 {
        from.push(app.card().unwrap().detail);
        let (right, _) = app.right();
        app.click(&right);
        app.click("more");
    }
    let (net, php) = ("new topic · .NET Developer", "new topic · PHP Laravel Developer");
    assert_eq!(from, [net, php, net, php, net, php], "and say which they're from");

    // Each has its own ranks: one changes, the other doesn't.
    app.command("rank", Some("rank:dotnet/senior")).unwrap();
    assert_eq!(heads(&mut app), [".NET Developer · Senior", "PHP Laravel Developer · Middle"]);

    // Still so after a restart. Stopping one keeps what's known of it.
    drop(app);
    let mut app = App::start(&dir);
    assert_eq!(heads(&mut app).len(), 2);
    app.store.data_mut().picks = vec!["laravel", "drop-track"];
    app.command("choose-track", None).unwrap();
    assert_eq!(heads(&mut app), [".NET Developer · Senior"]);
    assert!(!dir.join("packs/laravel.json").exists());
    app.command("drop-track", Some("track:dotnet")).unwrap();
    assert_eq!(heads(&mut app).len(), 1, "the last one stays");
    app.store.data_mut().picks = vec!["laravel", "junior"];
    app.command("choose-track", None).unwrap();
    let basics = app.rows(Some("branch:laravel/php-basics"));
    assert!(basics.iter().any(|t| t.detail.as_deref() == Some("1/6 · in 1 day")), "as it was left");
}

#[test]
fn the_developer_score_goes_up_and_down() {
    let dir = folder("score");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    assert_eq!(app.score(), "0 points");
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let (right, _) = app.right();
    app.click(&right);
    assert!(app.card().unwrap().text.contains("+1 point · "), "it says what it brought");
    assert_eq!(app.score(), "1 point");

    // A topic shared by two roadmaps, and one of a roadmap that isn't on: each once.
    drop(app);
    let file = dir.join("progress.json");
    let mut kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    kept["progress"]["topics"] = json!({
        "git-commits": { "step": 7, "last": 1 },
        "git-ignore": { "step": 7, "last": 1 },
        "git-branches": { "step": 4, "last": 1 },
        "git-rebase": { "step": 7, "last": 1 },
        "git-bisect": { "step": 3, "last": 1 },
        // From when green took one more repeat.
        "php-types": { "step": 8, "last": 1 },
    });
    std::fs::write(&file, kept.to_string()).unwrap();
    let mut app = App::start(&dir);
    assert_eq!(app.score(), "184 points", "Middle twice, Senior four times");
    let meters: Vec<String> = app.ranks("dotnet").into_iter().map(|r| r.1).collect();
    let own = ["you are here · 2/33 green · 72/1,056 points", "1/31 green · 64/1,984 points", "0/12 green · 16/1,536 points", "By exam, after Senior · points ×1.5"];
    assert_eq!(meters, own, "the roadmap's own, of the most there are");
    app.store.data_mut().picks = vec!["laravel", "junior"];
    app.command("choose-track", None).unwrap();
    assert_eq!(app.score(), "184 points", "Git counts once");

    // A wrong answer takes the topic a step back, and half its points.
    app.begin();
    for (topic, lost, left) in [("git-branches", "−4 points · ", "180 points"), ("git-bisect", "−8 points · ", "172 points")] {
        app.command("ask-topic", Some(&format!("topic:{topic}"))).unwrap();
        let (_, wrong) = app.right();
        app.click(&wrong);
        let text = app.card().unwrap().text;
        assert!(text.contains(lost), "{text}");
        assert_eq!(app.score(), left);
    }
}

#[test]
fn the_ninja_exam() {
    let dir = folder("ninja");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    let exam = |app: &mut App| app.ranks("dotnet").pop().unwrap().1;
    assert_eq!(exam(&mut app), "By exam, after Senior · points ×1.5");
    app.command("ninja", Some("ninja:dotnet")).unwrap();
    assert_eq!(app.store.data().notes.last().unwrap(), "76 more topics have to be green");

    // Everything up to Senior is green.
    drop(app);
    let file = dir.join("progress.json");
    let change = |f: &dyn Fn(&mut Value)| {
        let mut kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        f(&mut kept);
        std::fs::write(&file, kept.to_string()).unwrap();
    };
    let index: Value = serde_json::from_slice(&std::fs::read(format!("{PACKS}/index.json")).unwrap()).unwrap();
    let track = index["tracks"].as_array().unwrap().iter().find(|t| t["id"] == "dotnet").unwrap();
    let topics = ["junior", "middle", "senior"].iter().flat_map(|r| track[r].as_array().unwrap());
    let green: serde_json::Map<String, Value> = topics.map(|t| (t.as_str().unwrap().to_string(), json!({ "step": 7, "last": 1 }))).collect();
    change(&|kept| kept["progress"]["topics"] = green.clone().into());
    let mut app = App::start(&dir);
    assert_eq!(app.score(), "4,576 points");
    assert_eq!(exam(&mut app), "Take the exam · 40 questions");
    app.command("ninja", Some("ninja:dotnet")).unwrap();

    // Answers what it asks; the pack knows which is right.
    let pack = |name: &str| -> Value { serde_json::from_slice(&std::fs::read(format!("{PACKS}/{name}.json")).unwrap()).unwrap() };
    let packs = ["dotnet", "git", "design"].map(pack);
    let answer = |app: &mut App, right: bool| {
        let card = app.card().unwrap();
        assert!(!card.text.contains("Right.") && card.choices.iter().all(|c| c.2 == Tone::Normal), "it doesn't say what's right");
        let id = card.choices[0].0.split(':').nth(1).unwrap().to_string();
        let mut all = packs.iter().flat_map(|p| p["branches"].as_array().unwrap()).flat_map(|b| b["topics"].as_array().unwrap()).flat_map(|t| t["questions"].as_array().unwrap());
        let question = all.find(|q| q["id"] == id.as_str()).unwrap();
        assert_eq!((question["level"].as_u64(), question["kind"].as_str()), (Some(4), Some("choice")));
        let of = question["options"].as_array().unwrap().len() as u64;
        let click = format!("exam:{id}:{}", (question["answer"].as_u64().unwrap() + u64::from(!right)) % of);
        app.click(&click);
        (card.title, click)
    };
    assert_eq!(app.card().unwrap().detail, "Ninja exam 1/40 · .NET Developer");
    let (_, click) = answer(&mut app, false);
    app.command("answer", Some(&click)).unwrap();
    assert_eq!(app.card().unwrap().detail, "Ninja exam 2/40 · .NET Developer", "a second click isn't the next answer");
    assert_eq!(exam(&mut app), "Question 2/40 · go on");

    // Neither the agent's work nor a restart loses it.
    app.begin();
    app.edit(FILE, Some(OLD), NEW);
    app.end(&[FILE]);
    assert_eq!(app.card().unwrap().detail, "Ninja exam 2/40 · .NET Developer");
    app.click("exam:later");
    assert!(app.card().is_none_or(|c| !c.detail.starts_with("Ninja")));
    drop(app);
    let mut app = App::start(&dir);
    app.command("ninja", Some("track:dotnet")).unwrap();
    assert_eq!(app.card().unwrap().detail, "Ninja exam 2/40 · .NET Developer");

    // 33 of 40: failed, with what to read up on, and a week to do it.
    let mut asked = Vec::new();
    for n in 1..40 {
        asked.push(answer(&mut app, n > 6).0);
    }
    let card = app.card().unwrap();
    assert_eq!(card.title, "Not this time");
    assert!(card.text.starts_with("33 of 40 right. It takes 34 to pass. You can take it again in 7 days.") && card.text.matches(" - ").count() == 7, "{}", card.text);
    assert_eq!(exam(&mut app), "33/40 · again in 7 days");
    assert_eq!(app.score(), "4,576 points");
    asked.sort();
    asked.dedup();
    assert!(asked.len() > 35, "from all over");
    app.click("exam:later");
    app.command("ninja", None).unwrap();
    assert_eq!(app.store.data().notes.last().unwrap(), "You can take the exam again in 7 days");

    // A week later, 34 are enough. Only this roadmap's points go up.
    drop(app);
    change(&|kept| {
        let day = kept["exams"]["ended"][0]["day"].as_i64().unwrap();
        kept["exams"]["ended"][0]["day"] = (day - 7).into();
        kept["progress"]["topics"]["php-types"] = json!({ "step": 8, "last": 1 });
    });
    let mut app = App::start(&dir);
    app.command("ninja", None).unwrap();
    for n in 0..40 {
        answer(&mut app, n >= 6);
    }
    assert_eq!(app.card().unwrap().title, "You are a Ninja!");
    assert_eq!(app.store.data().notes.last().unwrap(), ".NET Developer: you are a Ninja!");
    assert_eq!(exam(&mut app), "Passed · 34/40 · points ×1.5");
    assert_eq!(app.score(), "6,896 points", "6,864 and PHP's 32");
    assert!(app.rows(None).iter().any(|r| r.label == ".NET Developer · Ninja"));
    app.begin();
    assert!(app.card().is_none_or(|c| c.title != "You are a Ninja!"), "it goes with the next prompt");
}

#[test]
fn an_architect_and_a_sql_specialist() {
    let dir = folder("architect");
    let mut app = App::with_track(&dir, "software-architect", "senior");
    assert_eq!(app.topics(), 50);
    assert_eq!(app.branches()[0], "architecture/arch-foundations", "the basics first");

    app.store.data_mut().picks = vec!["sql", "senior"];
    app.command("choose-track", None).unwrap();
    assert!(app.rows(None).iter().any(|r| r.id == "track:sql" && r.detail.as_deref() == Some("0/41")));
    // SQL being written brings an SQL question, with the line.
    app.begin();
    let query = "SELECT city, COUNT(*)\nFROM customers\nGROUP BY city;\n";
    app.edit("C:/shop/report.sql", None, query);
    let card = app.card().unwrap();
    assert!(card.detail.starts_with("from this code"), "{}", card.detail);
    assert!(card.text.contains("report.sql:"));
    assert_eq!(app.rows(Some("branch:sql/sql-joins")).len(), 7);
}

#[test]
fn a_half_done_update_loses_no_questions() {
    let dir = folder("half");
    drop(App::with_track(&dir, "dotnet", "senior"));
    // As an earlier release left it: another .NET pack, and nothing shared.
    let path = |file: &str| dir.join("packs").join(file);
    let mut older = std::fs::read(path("dotnet.json")).unwrap();
    older.push(b'\n');
    let sha256: String = Sha256::digest(&older).iter().map(|b| format!("{b:02x}")).collect();
    let mut index: Value = serde_json::from_slice(&std::fs::read(path("index.json")).unwrap()).unwrap();
    index["packs"].as_array_mut().unwrap().iter_mut().find(|p| p["id"] == "dotnet").unwrap()["sha256"] = json!(sha256);
    index["tracks"].as_array_mut().unwrap().iter_mut().find(|t| t["id"] == "dotnet").unwrap()["packs"] = json!(["dotnet"]);
    std::fs::write(path("dotnet.json"), &older).unwrap();
    std::fs::write(path("index.json"), index.to_string()).unwrap();
    std::fs::remove_file(path("design.json")).unwrap();
    let branches = || App::start(&dir).rows(None).iter().filter(|r| r.id.starts_with("branch:")).count();
    let before = branches();
    assert!(before > 5, "{before}");

    // The list of roadmaps is looked at and closed.
    let mut app = App::start(&dir);
    app.command("choose-track", None).unwrap();
    drop(app);
    assert_eq!(branches(), before, "after closing the list");

    // The connection is lost after the first pack.
    let mut app = App::start(&dir);
    app.store.data_mut().broken = Some("design.json");
    assert!(app.command("update", None).is_err());
    drop(app);
    assert_eq!(branches(), before, "after half a download");

    let mut app = App::start(&dir);
    app.command("update", None).unwrap();
    drop(app);
    let all = before + 4;
    assert_eq!(branches(), all, "code architecture and Git's three have come");

    // A pack that went missing comes back by itself, with a question or a prompt.
    for by in ["ask", "prompt"] {
        std::fs::write(path("dotnet.json"), "").unwrap();
        let mut app = App::start(&dir);
        if by == "ask" { app.command("ask", None).unwrap() } else { app.begin() }
        assert_eq!(app.store.data().downloads, ["index.json", "dotnet.json"], "{by}");
        assert_eq!(app.rows(None).iter().filter(|r| r.id.starts_with("branch:")).count(), all, "{by}");
    }
    let mut app = App::start(&dir);
    app.command("ask", None).unwrap();
    assert!(app.store.data().downloads.is_empty(), "nothing is asked for when all is here");
}

#[test]
fn an_older_roadmap_list_still_offers_its_languages() {
    let dir = folder("older");
    drop(App::with_track(&dir, "dotnet", "junior"));
    // As the first version left it: C# was part of the roadmap, without a name.
    let read = |file: &str| -> Value { serde_json::from_slice(&std::fs::read(dir.join(file)).unwrap()).unwrap() };
    let mut index = read("packs/index.json");
    for track in index["tracks"].as_array_mut().unwrap() {
        track.as_object_mut().unwrap().retain(|key, _| key != "language" && key != "soon");
    }
    std::fs::write(dir.join("packs/index.json"), index.to_string()).unwrap();
    let mut kept = read("progress.json");
    let kept_now = kept.as_object_mut().unwrap();
    kept_now.remove("tracks");
    kept_now.remove("shown");
    kept_now.insert("track".into(), json!("backend"));
    kept_now.insert("rank".into(), json!("junior"));
    std::fs::write(dir.join("progress.json"), kept.to_string()).unwrap();

    // The list is looked at, and closed.
    let labels = |app: &mut App| -> Vec<String> {
        app.command("language", Some("language:backend")).unwrap();
        app.store.data().lists.last().unwrap().iter().map(|i| i.label.clone()).collect()
    };
    let mut app = App::start(&dir);
    app.store.data_mut().settings["source"] = json!("");
    assert_eq!(labels(&mut app)[..4], [".NET Developer", "PHP Laravel Developer", "Python Developer", "Go Developer"], "without a connection, by the roadmap's title");
    assert!(app.rows(None).iter().any(|r| r.label == "Backend Developer · Junior"), "what was chosen is still on");

    app.store.data_mut().settings["source"] = json!("http://127.0.0.1/packs/");
    assert_eq!(labels(&mut app)[..4], ["C# / .NET", "PHP / Laravel", "Python / FastAPI", "Go"]);
}

#[test]
fn settings_and_mistakes() {
    let dir = folder("settings");
    let mut app = App::start(&dir);
    app.store.data_mut().settings = json!({ "source": "", "language": "tr" });
    let told = app.command("choose-track", None).unwrap_err();
    assert!(told.contains("adresi yok"), "{told}");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    app.store.data_mut().settings["questions"] = json!(false);
    app.begin();
    app.edit(FILE, Some(OLD), NEW);
    app.end(&[FILE]);
    assert!(app.card().is_none() && app.store.data().seen.is_empty(), "nothing is even read");
    // Asked for, a question still comes.
    app.command("ask", None).unwrap();
    assert_eq!(app.card().unwrap().choices.len(), 3);
    app.click("later");
    // Without a word when it's ready.
    app.store.data_mut().settings["questions"] = json!(true);
    app.store.data_mut().settings["announce"] = json!(false);
    app.begin();
    app.edit(FILE, Some(OLD), NEW);
    assert!(app.ready().is_some() && app.store.data().notes.is_empty());
}

/// What the server answers, copied from the real one.
fn best() -> Value {
    json!([{ "place": 1, "gitHubId": 5, "name": "ada", "score": 66 }, { "place": 2, "gitHubId": 7, "name": "deniz", "score": 4 }])
}

fn me(score: u32) -> Value {
    json!({ "place": 2, "gitHubId": 7, "name": "deniz", "score": score })
}

/// Someone who has a roadmap and has joined the ranking.
fn joined(dir: &PathBuf) -> App {
    join(App::with_track(dir, "dotnet", "junior"))
}

fn join(mut app: App) -> App {
    let fake = app.store.data_mut();
    fake.settings["server"] = json!(SERVER);
    fake.server = vec![
        ("POST /sign-in", 200, json!({ "id": "abc-1_2", "secret": "s3cret", "code": "K7Q-2MP", "url": "https://elsewhere.test" })),
        ("POST /sign-in/abc-1_2/session", 202, Value::Null),
        ("POST /sign-in/abc-1_2/session", 200, json!({ "key": "the-key", "name": "deniz" })),
    ];
    app.command("rank-join", None).unwrap();
    assert_eq!(app.store.data().timers, ["sign-in"]);
    let rows = app.ranking();
    assert_eq!((rows[0].id.as_str(), rows[0].label.as_str()), ("code", "Code: K7Q-2MP"));
    app.tell("timer", None, json!("sign-in"));
    assert!(app.store.data().secrets.is_empty(), "not yet");
    app.tell("timer", None, json!("sign-in"));
    assert_eq!(app.store.data().timers, ["sync"], "what's known here is sent next");
    assert_eq!(app.store.data().secrets["ranking"], "the-key");
    assert_eq!(app.store.data().told[1].2, json!({ "secret": "s3cret" }));
    app
}

#[test]
fn nothing_is_sent_before_joining() {
    let dir = folder("ranking-alone");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    let head = app.rows(None).into_iter().find(|r| r.id == "ranking").unwrap();
    assert!(head.expandable && head.label == "Ranking" && head.detail.as_deref() == Some("optional"));
    assert_eq!(app.ranking_ids(), ["join", "privacy", "look"]);
    assert!(app.command("rank-join", None).unwrap_err().contains("is empty in the settings"));
    app.store.data_mut().settings["server"] = json!("http://ranking.test");
    assert!(app.command("rank-join", None).unwrap_err().contains("https://"));
    app.store.data_mut().settings["server"] = json!(SERVER);
    assert_eq!(app.ranking_ids(), ["join", "privacy", "look"], "any request would have failed the test");
    // Looking needs no name.
    app.store.data_mut().server = vec![("GET /ranking", 200, best())];
    app.command("rank-refresh", None).unwrap();
    assert_eq!(app.ranking_ids(), ["join", "privacy", "track", "player:5", "player:7"]);
    assert_eq!(app.store.data().told[0].1, None);
}

#[test]
fn joining_opens_the_browser_and_keeps_the_key_out_of_files() {
    let dir = folder("ranking-join");
    let mut app = joined(&dir);
    assert_eq!(app.store.data().ran, [format!("{SERVER}/sign-in/abc-1_2")], "the server's own words aren't run");
    app.store.data_mut().server = vec![("GET /ranking", 200, best()), ("GET /me", 200, me(4))];
    let rows = app.ranking();
    assert_eq!(rows[0].label, "@deniz");
    assert_eq!(rows[0].detail.as_deref(), Some("place 2 · 4 points"));
    assert_eq!(rows.last().unwrap().tone, Tone::Success, "my own row stands out");
    assert_eq!(app.store.data().told.last().unwrap().1.as_deref(), Some("Bearer the-key"));
    assert_eq!(app.ranking().len(), rows.len(), "drawn again without asking again");
    assert!(app.rows(None).iter().any(|r| r.id == "ranking" && r.detail.as_deref() == Some("place 2")));
    let kept = std::fs::read_to_string(dir.join("ranking.json")).unwrap();
    assert!(kept.contains("deniz") && !kept.contains("the-key"), "{kept}");
    // Still joined the next time.
    let secrets = app.store.data().secrets.clone();
    let mut again = App::start(&dir);
    let fake = again.store.data_mut();
    (fake.settings["server"], fake.secrets) = (json!(SERVER), secrets);
    fake.server = vec![("GET /ranking", 200, best()), ("GET /me", 200, me(4))];
    assert_eq!(again.ranking()[0].label, "@deniz");
}

#[test]
fn privacy_is_one_click_from_joining() {
    let mut app = App::with_track(&folder("ranking-privacy"), "dotnet", "junior");
    app.store.data_mut().settings["server"] = json!(SERVER);
    let rows = app.ranking();
    assert_eq!((rows[0].id.as_str(), rows[1].id.as_str()), ("join", "privacy"));
    app.command(rows[1].command.as_ref().unwrap(), None).unwrap();
    assert_eq!(app.store.data().ran, [format!("{SERVER}/privacy/")]);
    assert!(app.store.data().told.is_empty(), "nothing is sent for it");
}

#[test]
fn a_browser_that_cannot_be_opened_leaves_the_address() {
    let dir = folder("ranking-no-browser");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    let fake = app.store.data_mut();
    (fake.settings["server"], fake.program) = (json!(SERVER), "none");
    fake.server = vec![("POST /sign-in", 200, json!({ "id": "x", "secret": "s", "code": "AAA-BBB" })), ("POST /sign-in/x/session", 410, Value::Null)];
    app.command("rank-join", None).unwrap();
    assert_eq!(app.store.data().copied, [format!("{SERVER}/sign-in/x")]);
    // Refused in the browser, or too late.
    app.tell("timer", None, json!("sign-in"));
    assert!(app.store.data().timers.is_empty() && app.store.data().secrets.is_empty());
    assert_eq!(app.ranking_ids(), ["join", "privacy", "look"]);
}

#[test]
fn answers_go_to_the_ranking() {
    let dir = folder("ranking-answers");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    let answer = |app: &mut App| {
        app.begin();
        app.tell("timer", None, json!("ask:s"));
        let (right, _) = app.right();
        app.click(&right);
        right.strip_prefix("option:").unwrap().parse::<u64>().unwrap()
    };
    // Before joining nothing waits to be sent.
    answer(&mut app);
    assert!(!app.store.data().timers.contains(&"sync".to_string()));

    // What was known comes along once.
    app.store.data_mut().timers.clear();
    let mut app = join(app);
    app.store.data_mut().server = vec![("POST /me/progress", 204, Value::Null), ("GET /me/progress", 200, json!({ "topics": [] }))];
    app.tell("timer", None, json!("sync"));
    let told = app.store.data().told[3].clone();
    assert_eq!(told.1.as_deref(), Some("Bearer the-key"));
    let topics = told.2["topics"].as_array().unwrap();
    assert_eq!((topics.len(), &topics[0]["step"], topics[0]["questions"].as_array().unwrap().len()), (1, &json!(1), 1));

    // An answer waits for a connection, also over a restart.
    app.store.data_mut().timers.clear();
    let choice = answer(&mut app);
    assert!(app.store.data().timers.contains(&"sync".to_string()));
    app.store.data_mut().server = vec![("POST /answers", 503, Value::Null)];
    app.tell("timer", None, json!("sync"));
    let secrets = app.store.data().secrets.clone();
    let mut app = App::start(&dir);
    let fake = app.store.data_mut();
    (fake.settings["server"], fake.secrets) = (json!(SERVER), secrets);
    app.tell("project-opened", None, Value::Null);
    assert_eq!(app.store.data().timers, ["sync"]);
    app.store.data_mut().server = vec![("POST /answers", 200, json!({ "right": true, "from": 0, "to": 1, "points": 1 })), ("GET /me/progress", 200, json!({ "topics": [] }))];
    app.tell("timer", None, json!("sync"));
    let told = app.store.data().told[0].2.clone();
    assert_eq!((&told["choice"], &told["aboutCode"]), (&json!(choice), &json!(false)));
    assert!(told["day"].as_i64().unwrap() > 20_000 && told["topic"].is_string() && told["question"].is_string(), "{told}");
    // Sent once, and just looked: another window asks nothing.
    app.store.data_mut().timers.clear();
    app.tell("project-opened", None, Value::Null);
    assert!(app.store.data().timers.is_empty());
    app.tell("timer", None, json!("sync"));
}

#[test]
fn what_is_learned_in_another_editor_shows_here() {
    let dir = folder("ranking-elsewhere");
    let mut app = joined(&dir);
    let today = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() / 86_400;
    let known = |step: u8| json!({ "topics": [{ "id": "value-reference-types", "step": step, "level": 1, "last": today, "up": today, "questions": [{ "id": "b409fd0d3c", "known": true, "day": today }] }] });
    // Another editor was sending at the same moment: this one tries again.
    app.store.data_mut().server = vec![("POST /me/progress", 409, Value::Null)];
    app.tell("timer", None, json!("sync"));
    assert_eq!(app.score(), "0 points");
    app.store.data_mut().server = vec![("POST /me/progress", 204, Value::Null), ("GET /me/progress", 200, known(3))];
    app.tell("timer", None, json!("sync"));
    assert_eq!(app.score(), "4 points");

    // The server says an answer did something else than here: it's asked again.
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let (right, _) = app.right();
    app.click(&right);
    assert_eq!(app.score(), "5 points");
    app.store.data_mut().server = vec![("POST /answers", 200, json!({ "right": true, "from": 1, "to": 2, "points": 1 })), ("GET /me/progress", 200, known(4))];
    app.tell("timer", None, json!("sync"));
    assert_eq!(app.score(), "9 points");

    // Without a connection what's here stays.
    let secrets = app.store.data().secrets.clone();
    let mut app = App::start(&dir);
    let fake = app.store.data_mut();
    (fake.settings["server"], fake.secrets) = (json!(SERVER), secrets);
    fake.server = vec![("GET /me/progress", 503, Value::Null)];
    app.tell("timer", None, json!("sync"));
    assert_eq!((app.score().as_str(), &app.store.data().timers[..]), ("9 points", &["sync".to_string()][..]));
}

fn today() -> u64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() / 86_400
}

/// What the server says of badges: the Junior one of .NET, and what it counted.
fn badges(public: bool, topics: Value) -> Value {
    let markdown = json!({ "tr": "<a>tr</a>", "en": "<a>en</a>" });
    let badge = |track: &str, public: bool| {
        json!({ "track": track, "language": null, "rank": "junior", "title": { "tr": track, "en": track }, "earnedOn": null, "green": 1, "topics": 50, "percent": 7,
            "public": public, "page": public.then(|| format!("{SERVER}/b/abc")), "markdown": public.then(|| markdown.clone()) })
    };
    json!({ "badges": [badge("dotnet", public), badge("go", false)], "topics": topics })
}

#[test]
fn a_badge_is_shown_and_hidden_only_when_asked() {
    let mut app = joined(&folder("badges"));
    let row = |app: &mut App, parent: &str, id: &str| app.rows(Some(parent)).into_iter().find(|r| r.id == id);
    let me = json!({ "place": 1, "gitHubId": 7, "name": "ada", "score": 0 });
    let drawn = |badges: Value| vec![("GET /ranking", 200, json!([])), ("GET /me", 200, me.clone()), ("GET /me/badges", 200, badges)];

    // An older server has none: nothing of them shows, and nothing fails.
    app.store.data_mut().server = drawn(Value::Null)[..2].to_vec();
    assert!(!app.ranking_ids().iter().any(|id| id == "badges" || id == "failed"));

    app.store.data_mut().server = [vec![("POST /me/progress", 204, Value::Null), ("GET /me/progress", 200, json!({ "topics": [] }))], drawn(badges(false, json!([])))].concat();
    app.command("rank-refresh", None).unwrap();
    assert_eq!(row(&mut app, "ranking", "badges").unwrap().detail.as_deref(), Some("0 earned"));
    // Only those of the user's roadmaps.
    let ids: Vec<_> = app.rows(Some("badges")).into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["badge:dotnet//junior", "repeat"]);
    assert_eq!(row(&mut app, "badges", "badge:dotnet//junior").unwrap().detail.as_deref(), Some("on the way · 1/50 topics · 7%"));
    assert_eq!(row(&mut app, "badges", "repeat").unwrap().detail.as_deref(), Some("off"));

    // Shown: the line for a README, and repeats for it.
    let one = badges(true, json!([]))["badges"][0].clone();
    app.store.data_mut().server = vec![("PUT /me/badges/dotnet/junior", 200, one), ("GET /me/badges", 200, badges(true, json!([])))];
    app.command("rank-badge", Some("badge:dotnet//junior")).unwrap();
    assert_eq!(app.store.data().copied.last().unwrap(), "<a>en</a>");
    assert_eq!(row(&mut app, "badges", "badge:dotnet//junior").unwrap().detail.as_deref(), Some("public · on the way · 1/50 topics · 7%"));
    assert_eq!(row(&mut app, "badges", "repeat").unwrap().detail.as_deref(), Some("on"));

    app.store.data_mut().picks = vec!["page"];
    app.command("rank-badge", Some("badge:dotnet//junior")).unwrap();
    assert_eq!(app.store.data().ran.last().unwrap(), &format!("{SERVER}/b/abc"));
    let fake = app.store.data_mut();
    (fake.picks, fake.server) = (vec!["hide"], vec![("DELETE /me/badges/dotnet/junior", 204, Value::Null), ("GET /me/badges", 200, badges(false, json!([])))]);
    app.command("rank-badge", Some("badge:dotnet//junior")).unwrap();
    assert!(app.store.data().notes.last().unwrap().contains("hidden") && app.store.data().server.is_empty());
}

#[test]
fn green_topics_come_again_for_a_badge_once_turned_on() {
    let mut app = joined(&folder("badge-repeats"));
    let green = json!({ "topics": [{ "id": "value-reference-types", "step": 7, "level": 1, "last": 1, "up": 1, "questions": [{ "id": "b409fd0d3c", "known": true, "day": 1 }] }] });
    app.store.data_mut().server = vec![("POST /me/progress", 204, Value::Null), ("GET /me/progress", 200, green)];
    app.tell("timer", None, json!("sync"));
    let ask = |app: &mut App| {
        app.begin();
        app.tell("timer", None, json!("ask:s"));
        app.card().unwrap()
    };
    assert_eq!(ask(&mut app).detail, "new topic");
    app.click("later");

    let counted = |next: u64| badges(false, json!([{ "id": "value-reference-types", "step": 2, "next": next }]));
    let sync = |app: &mut App, next: u64| {
        app.store.data_mut().server = vec![("GET /me/badges", 200, counted(next))];
        app.tell("timer", None, json!("sync"));
    };
    app.command("rank-repeat", None).unwrap();
    sync(&mut app, today() + 1);
    assert_eq!(ask(&mut app).detail, "new topic", "its day hasn't come");
    app.click("later");
    sync(&mut app, today());
    assert_eq!(ask(&mut app).detail, "for your badge");
    let (right, _) = app.right();
    app.click(&right);
    assert!(app.card().unwrap().text.contains("asked again for your badge"));

    // It goes to the server like any answer, and isn't said to be about code.
    app.store.data_mut().server = vec![("POST /answers", 200, json!({ "right": true, "from": 7, "to": 7, "points": 0 })), ("GET /me/badges", 200, counted(today() + 4))];
    app.tell("timer", None, json!("sync"));
    let told = &app.store.data().told;
    assert_eq!(told[told.len() - 2].2["aboutCode"], json!(false));
    assert_eq!(ask(&mut app).detail, "new topic");
}

#[test]
fn a_wrong_question_can_be_reported_without_joining() {
    let mut app = App::with_track(&folder("report"), "dotnet", "junior");
    app.store.data_mut().settings["server"] = json!(SERVER);
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let card = app.card().unwrap();
    // Changed their mind: nothing is sent.
    app.click("report");
    let fake = app.store.data_mut();
    (fake.typed, fake.server) = (Some(" Two answers are right ".into()), vec![("POST /reports", 204, Value::Null)]);
    app.click("report");
    let (_, key, body) = app.store.data().told.last().unwrap().clone();
    assert_eq!((key, &body["note"], &body["language"]), (None, &json!("Two answers are right"), &json!("en")));
    assert_eq!(body["question"].as_str().unwrap().len(), 10);
    assert!(app.store.data().notes.last().unwrap().contains("thank you"));
    assert_eq!(app.card().unwrap().title, card.title, "the question stays");
}

#[test]
fn the_language_is_switched_from_the_view() {
    let dir = folder("speak");
    let mut app = App::with_track(&dir, "dotnet", "junior");
    app.begin();
    app.tell("timer", None, json!("ask:s"));
    let row = |app: &mut App| app.rows(None).into_iter().find(|r| r.id == "speak").unwrap();
    assert_eq!((row(&mut app).detail.as_deref(), row(&mut app).command.as_deref()), (Some("English"), Some("speak")));
    let english = app.card().unwrap();
    app.command("speak", None).unwrap();
    let turkish = app.card().unwrap();
    assert_ne!(english.text, turkish.text);
    assert!(app.rows(None).iter().any(|r| r.id == "report" && r.label == "Şikayet et"));
    assert!(app.rows(None).iter().any(|r| r.label == "Sıralama"));
    // Kept, whatever the setting says; and back.
    let mut app = App::start(&dir);
    assert_eq!(row(&mut app).detail.as_deref(), Some("Türkçe"));
    app.command("speak", None).unwrap();
    assert_eq!(row(&mut app).detail.as_deref(), Some("English"));
}

#[test]
fn questions_are_brought_up_to_date_once_a_day() {
    let dir = folder("daily");
    drop(App::with_track(&dir, "dotnet", "junior"));
    let mut app = App::start(&dir);
    app.tell("project-opened", None, Value::Null);
    assert!(app.store.data().timers.is_empty(), "downloaded today");
    let file = dir.join("progress.json");
    let mut kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    kept["updated"] = json!(20_000);
    std::fs::write(&file, kept.to_string()).unwrap();
    let mut app = App::start(&dir);
    app.tell("project-opened", None, Value::Null);
    assert_eq!(app.store.data().timers, ["update"]);
    app.tell("timer", None, json!("update"));
    app.tell("timer", None, json!("update"));
    assert_eq!(app.store.data().downloads, ["index.json"], "the packs are the same");
}

#[test]
fn leaving_and_an_ended_session_sign_out_here() {
    let dir = folder("ranking-leave");
    let mut app = joined(&dir);
    app.store.data_mut().server = vec![("DELETE /me", 204, Value::Null)];
    app.command("rank-leave", None).unwrap();
    assert!(app.store.data().secrets.is_empty());
    assert_eq!(app.ranking_ids(), ["join", "privacy", "look"]);

    // From my own row.
    let mut app = joined(&folder("ranking-out"));
    let fake = app.store.data_mut();
    (fake.picks, fake.server) = (vec!["rank-sign-out"], vec![("DELETE /session", 204, Value::Null)]);
    app.command("rank-me", None).unwrap();
    assert!(app.store.data().secrets.is_empty());

    let mut app = joined(&folder("ranking-ended"));
    app.begin();
    app.store.data_mut().server = vec![("POST /me/progress", 401, Value::Null)];
    assert!(app.command("rank-refresh", None).unwrap_err().contains("Sign in to the ranking again"));
    assert!(app.store.data().secrets.is_empty());
    assert_eq!(app.ranking_ids(), ["join", "privacy", "look"]);
}
