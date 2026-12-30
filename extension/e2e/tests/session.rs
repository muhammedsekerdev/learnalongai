//! An agent's turns as Kuana tells them, and what the extension shows.
//! Build it first: `cargo build --release --target wasm32-wasip2`.

use std::{collections::HashMap, path::PathBuf};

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
    types::{Card, Diagnostic, EditorState, HttpResponse, ItemMap, LineChange, PanelContent, PickItem, ProcessOutput, ResultNode, Span, Status, TextEdit, Tone},
};

const PACKS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs");
const WASM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/wasm32-wasip2/release/kuana_dojo.wasm");

/// The ranking server, for the tests that set it.
const SERVER: &str = "https://dojo.test";

struct Fake {
    wasi: WasiCtx,
    table: ResourceTable,
    settings: Value,
    /// Answers to the pick lists to come.
    picks: Vec<&'static str>,
    cards: HashMap<String, Option<Card>>,
    downloads: Vec<String>,
    /// A file whose download fails.
    broken: Option<&'static str>,
    opened: Vec<(String, Option<u32>)>,
    notes: Vec<String>,
    status: Option<Status>,
    /// The map in its tab, once opened.
    map: Option<ItemMap>,
    timers: Vec<String>,
    /// The keychain.
    secrets: HashMap<String, String>,
    /// What the ranking server is asked next, in turn, and answers.
    server: Vec<(&'static str, u16, Value)>,
    /// What it was asked: the method and path, the key, the body.
    told: Vec<(String, Option<String>, Value)>,
    /// The only program there is, and what it was run with.
    program: &'static str,
    ran: Vec<String>,
    /// What the user was asked to copy.
    copied: Vec<String>,
}

impl WasiView for Fake {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
    }
}

impl kuana::extension::types::Host for Fake {}

impl Host for Fake {
    fn refresh(&mut self, _: String, _: Option<String>) {}
    fn show_panel(&mut self, _: String, _: Option<String>, _: PanelContent) {}
    fn open_file(&mut self, path: String, line: Option<u32>) -> Result<(), String> {
        self.opened.push((path, line));
        Ok(())
    }
    fn notify(&mut self, _: Tone, message: String, _: Option<String>) {
        self.notes.push(message);
    }
    fn ask_input(&mut self, _: String, initial: String, _: bool) -> Option<String> {
        self.copied.push(initial);
        None
    }
    fn confirm(&mut self, _: String, _: String, _: String) -> bool {
        true
    }
    fn settings(&mut self) -> String {
        self.settings.to_string()
    }
    fn project_root(&mut self) -> Option<String> {
        None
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
    fn run_process(&mut self, program: String, args: Vec<String>, _: Option<String>) -> Result<ProcessOutput, String> {
        if program != self.program {
            return Err("no such program".into());
        }
        self.ran.extend(args);
        Ok(ProcessOutput { status: 1, stdout: String::new(), stderr: String::new() })
    }
    fn http_request(&mut self, method: String, url: String, headers: Vec<(String, String)>, body: Option<Vec<u8>>) -> Result<HttpResponse, String> {
        if let Some(path) = url.strip_prefix(SERVER) {
            let asked = format!("{method} {path}");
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
    fn read_project_file(&mut self, _: String) -> Result<String, String> {
        Err("no".into())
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
    fn show_card(&mut self, session: String, card: Option<Card>) -> Result<(), String> {
        // Kuana's own limits (src/agents/card.rs).
        if let Some(card) = &card {
            assert!(card.code.len() <= 60 && card.choices.len() <= 8 && card.actions.len() <= 6, "too much for a card");
            let mut ids: Vec<_> = card.choices.iter().chain(&card.actions).map(|c| &c.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), card.choices.len() + card.actions.len(), "each choice has its own id");
        }
        self.cards.insert(session, card);
        Ok(())
    }
    fn show_map(&mut self, map: ItemMap, open: bool) -> Result<(), String> {
        if open || self.map.is_some() {
            self.map = Some(map);
        }
        Ok(())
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

struct Dojo {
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

impl Dojo {
    fn start(dir: &PathBuf) -> Dojo {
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
            settings: json!({ "source": "http://127.0.0.1/packs/", "language": "en", "questions": true, "show-changes": true }),
            picks: vec![],
            cards: HashMap::new(),
            downloads: vec![],
            broken: None,
            opened: vec![],
            notes: vec![],
            status: None,
            map: None,
            timers: vec![],
            secrets: HashMap::new(),
            server: vec![],
            told: vec![],
            program: "explorer",
            ran: vec![],
            copied: vec![],
        };
        let mut store = Store::new(&engine, fake);
        let code = Extension::instantiate(&mut store, &component, &linker).unwrap();
        code.call_activate(&mut store).unwrap().unwrap();
        Dojo { store, code }
    }

    fn tell(&mut self, name: &str, path: Option<&str>, data: Value) {
        let data = Some(data.as_str().map_or_else(|| data.to_string(), str::to_string));
        let event = Event { name: name.into(), path: path.map(Into::into), language: None, data };
        self.code.call_on_event(&mut self.store, &event).unwrap().unwrap();
    }

    fn prompt(&mut self, prompt: &str) {
        self.tell("agent-started", None, json!({ "session": "s", "agent": "kuana", "prompt": prompt }));
    }

    fn click(&mut self, choice: &str) {
        let shown = self.card().expect("a card to click");
        assert!(shown.choices.iter().chain(&shown.actions).any(|c| c.id == choice), "{choice} isn't on the card: {:?} {:?}", shown.choices, shown.actions);
        self.tell("card-answered", None, json!({ "session": "s", "choice": choice }));
    }

    fn command(&mut self, name: &str, target: Option<&str>) -> Result<(), String> {
        self.code.call_run_command(&mut self.store, name, target).unwrap()
    }

    fn rows(&mut self, parent: Option<&str>) -> Vec<kuana::extension::types::TreeItem> {
        self.code.call_children(&mut self.store, "skills", parent).unwrap().unwrap()
    }

    fn ranking(&mut self) -> Vec<kuana::extension::types::TreeItem> {
        self.code.call_children(&mut self.store, "ranking", None).unwrap().unwrap()
    }

    /// The ranking view's rows, by their ids.
    fn ranking_ids(&mut self) -> Vec<String> {
        self.ranking().into_iter().map(|row| row.id).collect()
    }

    fn card(&self) -> Option<Card> {
        self.store.data().cards.get("s").cloned().flatten()
    }

    /// The id of the right option of the question on the card.
    fn right(&self) -> (String, String) {
        let card = self.card().unwrap();
        for pack in ["dotnet", "laravel", "backend-common", "mysql", "git"] {
            let pack: Value = serde_json::from_slice(&std::fs::read(format!("{PACKS}/{pack}.json")).unwrap()).unwrap();
            for branch in pack["branches"].as_array().unwrap() {
                for topic in branch["topics"].as_array().unwrap().iter().filter(|t| t["title"]["en"] == card.title.as_str()) {
                    for q in topic["questions"].as_array().unwrap().iter().filter(|q| q["kind"] == "choice") {
                        let labels: Vec<&str> = q["options"].as_array().unwrap().iter().map(|o| o["en"].as_str().unwrap()).collect();
                        let same = labels.iter().all(|l| card.choices.iter().any(|c| c.label == *l));
                        if same {
                            let right = q["answer"].as_u64().unwrap();
                            return (format!("option:{right}"), format!("option:{}", (right + 1) % labels.len() as u64));
                        }
                    }
                }
            }
        }
        panic!("the question isn't in the packs: {card:?}");
    }

    fn with_track(dir: &PathBuf, track: &'static str, rank: &'static str) -> Dojo {
        let mut dojo = Dojo::start(dir);
        dojo.store.data_mut().picks = vec![track, rank];
        dojo.command("choose-track", None).unwrap();
        dojo
    }
}

const OLD: &str = "public class OrderService\n{\n    public string GetOrder(int id)\n    {\n        return _http.GetStringAsync($\"/orders/{id}\").Result;\n    }\n}\n";
const NEW: &str = "public class OrderService\n{\n    public async Task<string> GetOrderAsync(int id)\n    {\n        return await _http.GetStringAsync($\"/orders/{id}\");\n    }\n}\n";

fn edit() -> Value {
    json!({ "session": "s", "agent": "kuana", "old": OLD, "new": NEW })
}

fn end() -> Value {
    json!({ "session": "s", "agent": "kuana", "answer": "It no longer **blocks**.", "files": [{ "path": "C:/shop/OrderService.cs", "change": "modified", "before": OLD, "after": NEW }] })
}

#[test]
fn choosing_a_roadmap_downloads_only_its_packs() {
    let mut dojo = Dojo::start(&folder("choose"));
    dojo.prompt("Make GetOrder async");
    assert_eq!(dojo.card().unwrap().title, "Learn while you wait");
    dojo.store.data_mut().picks = vec!["dotnet", "junior"];
    dojo.click("choose-track");
    assert_eq!(dojo.store.data().downloads, ["index.json", "dotnet.json", "git.json", "design.json"]);
    let card = dojo.card().unwrap();
    assert_eq!(card.detail.as_deref(), Some("new topic"));
    assert_eq!((card.choices.len(), card.actions.len()), (3, 1), "three options, and Later");
    // The larger roadmap needs two more packs; those it has aren't fetched again.
    dojo.store.data_mut().picks = vec!["backend", "dotnet", "senior"];
    dojo.command("choose-track", None).unwrap();
    assert_eq!(dojo.store.data().downloads[4..], ["index.json", "backend-common.json", "mysql.json"]);
}

#[test]
fn a_question_is_about_the_code_being_written() {
    let dir = folder("code");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "middle");
    dojo.prompt("Fix the order service");
    assert!(dojo.card().is_none(), "nothing written yet");
    assert_eq!(dojo.store.data().timers, ["ask:s"]);
    dojo.tell("agent-edited", Some("C:/shop/OrderService.cs"), edit());
    let card = dojo.card().unwrap();
    assert_eq!(card.detail.as_deref(), Some("from this code"));
    assert!(card.title.to_lowercase().contains("async"), "{}", card.title);
    assert_eq!(card.code_title.as_deref(), Some("OrderService.cs:3"));
    assert!(card.code.iter().any(|l| l.change == LineChange::Added && l.text.contains("await")));
    assert!(card.code.iter().any(|l| l.change == LineChange::Removed && l.text.contains(".Result")));
    assert!(card.note.is_none(), "no answer is given away");

    // The timer and the end leave the question waiting for its answer.
    dojo.tell("timer", None, json!("ask:s"));
    dojo.tell("agent-finished", None, end());
    assert_eq!(dojo.card().unwrap().title, card.title);
    assert!(dojo.store.data().timers.is_empty());

    let (right, _) = dojo.right();
    dojo.click(&right);
    let answered = dojo.card().unwrap();
    let note = answered.note.unwrap();
    assert!(note.starts_with("**Right.**") && note.contains("Next repeat in 1 day (1/7)") && note.contains("](https://"), "{note}");
    assert_eq!(answered.choices.iter().filter(|c| c.tone == Tone::Success).count(), 1);

    // Then the changes, with the agent's words first.
    dojo.click("read");
    let changes = dojo.card().unwrap();
    assert_eq!((changes.title.as_str(), changes.detail.as_deref()), ("What changed", Some("1/1")));
    assert_eq!(changes.text, "It no longer **blocks**.");
    dojo.click("open");
    assert_eq!(dojo.store.data().opened, [("C:/shop/OrderService.cs".to_string(), Some(1))]);
    dojo.click("done");
    assert!(dojo.card().is_none());

    // All of it is there after a restart.
    drop(dojo);
    let mut dojo = Dojo::start(&dir);
    let rows = dojo.rows(None);
    let topics: Vec<_> = rows.iter().filter(|r| r.expandable).map(|r| r.id.clone()).collect();
    let topics: Vec<_> = topics.iter().flat_map(|b| dojo.rows(Some(b))).collect();
    assert_eq!(topics.iter().filter(|t| t.detail.as_deref() == Some("1/7 · in 1 day")).count(), 1);
}

#[test]
fn a_wrong_answer_teaches_and_later_leaves_nothing() {
    let mut dojo = Dojo::with_track(&folder("wrong"), "dotnet", "junior");
    dojo.prompt("Hello");
    dojo.tell("timer", None, json!("ask:s"));
    let first = dojo.card().unwrap();
    let (right, wrong) = dojo.right();
    dojo.click(&wrong);
    let card = dojo.card().unwrap();
    assert!(card.note.as_ref().unwrap().starts_with("**Not quite.**"));
    let tone = |id: &str| card.choices.iter().find(|c| c.id == id).unwrap().tone;
    assert_eq!((tone(&right), tone(&wrong)), (Tone::Success, Tone::Error));
    // A click on another option after that changes nothing.
    dojo.tell("card-answered", None, json!({ "session": "s", "choice": right }));
    assert!(dojo.card().unwrap().note.unwrap().starts_with("**Not quite.**"));
    dojo.click("more");
    assert_ne!(dojo.card().unwrap().text, first.text);
    dojo.click("later");
    assert!(dojo.card().is_none());
}

#[test]
fn one_can_study_a_single_branch() {
    let mut dojo = Dojo::start(&folder("only"));
    dojo.store.data_mut().picks = vec!["backend", "dotnet", "senior"];
    dojo.command("choose-track", None).unwrap();
    let sql = dojo.rows(None).into_iter().find(|r| r.id.starts_with("branch:mysql/")).unwrap();
    dojo.command("only", Some(&sql.id)).unwrap();
    let names: Vec<String> = dojo.rows(Some(&sql.id)).into_iter().map(|t| t.label).collect();
    dojo.prompt("Hello");
    dojo.tell("timer", None, json!("ask:s"));
    for _ in 0..5 {
        let card = dojo.card().unwrap();
        assert!(names.contains(&card.title), "{} isn't in {}", card.title, sql.label);
        let (right, _) = dojo.right();
        dojo.click(&right);
        dojo.click("more");
    }
    // C# code isn't asked about while its topics are off.
    dojo.tell("card-closed", None, json!({ "session": "s" }));
    dojo.prompt("Hello again");
    dojo.tell("agent-edited", Some("C:/shop/OrderService.cs"), edit());
    assert_ne!(dojo.card().map(|c| c.detail), Some(Some("from this code".into())));
    dojo.command("all-on", None).unwrap();
    assert!(dojo.rows(None).iter().all(|r| r.kind.as_deref() != Some("branch-off")));
}

#[test]
fn the_map_shows_where_the_user_is() {
    // The groups of a map that are branches, not the choices beside them.
    fn branches(map: &ItemMap) -> Vec<kuana::extension::types::MapGroup> {
        map.groups.iter().filter(|g| g.id.contains('/')).cloned().collect()
    }
    let mut dojo = Dojo::with_track(&folder("map"), "dotnet", "junior");
    assert!(dojo.store.data().map.is_none(), "only when asked for");
    assert_eq!(dojo.store.data().status.as_ref().unwrap().text, "Dojo", "the way to it");
    dojo.command("map", None).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    let meters: Vec<_> = map.meters.iter().map(|m| (m.label.as_str(), m.selected)).collect();
    assert_eq!(meters, [("Junior", true), ("Middle", false), ("Senior", false), ("Ninja", false)]);
    let ids: Vec<_> = map.groups.iter().map(|g| &g.id).collect();
    assert!(map.groups.iter().any(|g| !g.needs.is_empty()) && map.groups.iter().all(|g| g.needs.iter().all(|n| ids.contains(&n))), "branches are joined");
    assert_eq!(branches(&map).iter().map(|g| g.items.len()).sum::<usize>(), 33, "as far as Junior");
    assert!(branches(&map).iter().flat_map(|g| &g.items).all(|i| i.done == 0 && i.total == 8));

    // A click on a rank grows the tree up to it, and back.
    for (rank, topics) in [("middle", 64), ("senior", 76), ("junior", 33)] {
        dojo.command("rank", Some(rank)).unwrap();
        let map = dojo.store.data().map.clone().unwrap();
        assert_eq!(branches(&map).iter().map(|g| g.items.len()).sum::<usize>(), topics, "{rank}");
        assert!(map.meters.iter().all(|m| m.selected == (m.id == rank)));
        // Code architecture is in a pack of its own, and still grows from .NET's branches.
        if let Some(shared) = map.groups.iter().find(|g| g.id == "design/architecture") {
            assert_eq!(shared.needs, ["dotnet/dependency-injection", "dotnet/ef-core"]);
            assert_eq!(branches(&map).last().unwrap().id, "design/architecture", "after the roadmap's own");
        } else {
            assert_eq!(rank, "junior");
        }
    }

    // A click asks about that topic, and the answer shows on the open map.
    dojo.prompt("Hello");
    let topic = branches(&map)[0].items[0].clone();
    dojo.command(topic.command.as_deref().unwrap(), Some(&topic.id)).unwrap();
    assert_eq!(dojo.card().unwrap().title, topic.label);
    let (right, _) = dojo.right();
    dojo.click(&right);
    let map = dojo.store.data().map.clone().unwrap();
    assert_eq!((branches(&map)[0].items[0].done, map.meters[0].done), (1, 1));
}

#[test]
fn a_backend_developer_chooses_the_language() {
    let mut dojo = Dojo::start(&folder("language"));
    dojo.store.data_mut().picks = vec!["backend", "none", "senior"];
    dojo.command("choose-track", None).unwrap();
    assert_eq!(dojo.store.data().downloads, ["index.json", "backend-common.json", "mysql.json", "git.json"], "no C# unless it's chosen");
    dojo.command("map", None).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    assert!(map.title.ends_with("Backend Developer"), "{}", map.title);
    let choose = map.groups.iter().find(|g| g.id == "language").expect("the languages are on the map");
    assert!(!map.groups.iter().any(|g| g.id.starts_with("dotnet/")));

    // One that isn't ready says so, and changes nothing.
    let soon = choose.items.iter().find(|i| i.label == "JavaScript / TypeScript").unwrap();
    dojo.command(soon.command.as_deref().unwrap(), Some(&soon.id)).unwrap();
    assert!(dojo.store.data().notes.last().unwrap().contains("JavaScript / TypeScript"));
    let before = dojo.store.data().downloads.len();

    dojo.command("language", Some("dotnet")).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    assert!(map.title.ends_with("Backend Developer · C# / .NET"), "the same map, by its id: {}", map.title);
    assert!(map.groups.iter().any(|g| g.id.starts_with("dotnet/")) && !map.groups.iter().any(|g| g.id == "language"));
    assert_eq!(dojo.store.data().downloads[before..], ["dotnet.json", "design.json"]);
    let rows = dojo.rows(None);
    assert!(rows.iter().any(|r| r.id == "track:backend" && r.label == "Backend Developer · C# / .NET · Senior"));

    // Another language: its topics take the place of C#'s.
    dojo.command("language", Some("laravel")).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    assert!(map.title.ends_with("Backend Developer · PHP / Laravel"), "{}", map.title);
    assert!(map.groups.iter().any(|g| g.id == "laravel/eloquent") && !map.groups.iter().any(|g| g.id.starts_with("dotnet/")));
    dojo.command("only", Some("branch:laravel/eloquent")).unwrap();
    dojo.prompt("Hello");
    let php = json!({ "session": "s", "agent": "kuana", "old": "", "new": "<?php\n$orders = Order::with('customer')->get();\n" });
    dojo.tell("agent-edited", Some("C:/shop/OrderController.php"), php);
    let card = dojo.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_deref()), ("Eager loading and N+1", Some("from this code")));
}

#[test]
fn a_python_developer_is_asked_about_their_code() {
    let mut dojo = Dojo::with_track(&folder("python"), "python", "senior");
    assert_eq!(dojo.store.data().downloads, ["index.json", "python.json", "git.json", "design.json"]);
    dojo.command("map", None).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    assert!(["python/fastapi", "python/sqlalchemy", "python/py-testing"].iter().all(|id| map.groups.iter().any(|g| g.id == *id)));
    dojo.prompt("Hello");
    let new = "orders = session.scalars(select(Order).options(selectinload(Order.items), joinedload(Order.customer))).all()\n";
    dojo.tell("agent-edited", Some("C:/shop/orders.py"), json!({ "session": "s", "agent": "kuana", "old": "", "new": new }));
    let card = dojo.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_deref()), ("N+1 and eager loading", Some("from this code")));
}

#[test]
fn a_go_developer_is_asked_about_their_code() {
    let mut dojo = Dojo::with_track(&folder("go"), "go", "senior");
    assert_eq!(dojo.store.data().downloads, ["index.json", "go.json", "git.json", "design.json"]);
    dojo.command("map", None).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    assert!(["go/go-concurrency", "go/go-database", "go/go-testing"].iter().all(|id| map.groups.iter().any(|g| g.id == *id)));
    dojo.prompt("Hello");
    let new = "g, ctx := errgroup.WithContext(ctx)\ng.SetLimit(8)\nfor _, u := range urls {\n\tg.Go(func() error { return fetch(ctx, u) })\n}\nif err := g.Wait(); err != nil {\n\treturn err\n}\n";
    dojo.tell("agent-edited", Some("C:/shop/fetch.go"), json!({ "session": "s", "agent": "kuana", "old": "", "new": new }));
    let card = dojo.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_deref()), ("Worker pools and errgroup", Some("from this code")));
}

#[test]
fn git_is_asked_about_in_any_language() {
    let mut dojo = Dojo::with_track(&folder("git"), "laravel", "junior");
    dojo.command("map", None).unwrap();
    let map = dojo.store.data().map.clone().unwrap();
    let ids: Vec<_> = map.groups.iter().map(|g| g.id.as_str()).filter(|id| id.starts_with("git/")).collect();
    assert_eq!(ids, ["git/git-basics"], "as far as Junior");
    dojo.prompt("Hello");
    let new = "/vendor/\nnode_modules/\n*.log\n";
    dojo.tell("agent-edited", Some("C:/shop/.gitignore"), json!({ "session": "s", "agent": "kuana", "old": "", "new": new }));
    let card = dojo.card().unwrap();
    assert_eq!((card.title.as_str(), card.detail.as_deref()), (".gitignore", Some("from this code")));
}

#[test]
fn a_lost_roadmap_list_comes_back() {
    let dir = folder("lost");
    drop(Dojo::with_track(&dir, "python", "junior"));
    std::fs::remove_file(dir.join("packs/index.json")).unwrap();
    let mut dojo = Dojo::start(&dir);
    dojo.store.data_mut().broken = Some("index.json");
    assert!(dojo.command("map", None).is_err(), "it says why there's no map");
    dojo.store.data_mut().broken = None;
    dojo.command("map", None).unwrap();
    let map = dojo.store.data().map.clone().expect("the map opens");
    assert!(map.title.ends_with("Python Developer"), "{}", map.title);
    assert!(dir.join("packs/index.json").exists());
}

#[test]
fn several_roadmaps_are_on_at_once() {
    let dir = folder("several");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "junior");
    dojo.store.data_mut().picks = vec!["laravel", "middle"];
    dojo.command("choose-track", None).unwrap();
    assert_eq!(dojo.store.data().downloads, ["index.json", "dotnet.json", "git.json", "design.json", "index.json", "laravel.json"], "both stay");
    let heads = |dojo: &mut Dojo| -> Vec<String> { dojo.rows(None).into_iter().filter(|r| r.id.starts_with("track:")).map(|r| r.label).collect() };
    assert_eq!(heads(&mut dojo), [".NET Developer · Junior", "PHP Laravel Developer · Middle"]);

    let branches: Vec<String> = dojo.rows(None).into_iter().filter(|r| r.expandable).map(|r| r.label).collect();
    assert!(branches.contains(&"Testing · PHP / Laravel".to_string()) && branches.contains(&"Testing · .NET".to_string()) && branches.contains(&"Eloquent".to_string()), "{branches:?}");

    // Questions come from both, in turn.
    dojo.prompt("Hello");
    dojo.tell("timer", None, json!("ask:s"));
    let mut from = Vec::new();
    for _ in 0..6 {
        from.push(dojo.card().unwrap().detail.unwrap());
        let (right, _) = dojo.right();
        dojo.click(&right);
        dojo.click("more");
    }
    let (net, php) = ("new topic · .NET Developer", "new topic · PHP Laravel Developer");
    assert_eq!(from, [net, php, net, php, net, php], "and say which they're from");

    // The map draws one at a time, and goes over to the other with a click.
    dojo.command("map", None).unwrap();
    let packs = |dojo: &Dojo| -> Vec<String> {
        let map = dojo.store.data().map.clone().unwrap();
        let mut packs: Vec<String> = map.groups.iter().filter_map(|g| Some(g.id.split_once('/')?.0.to_string())).collect();
        packs.dedup();
        packs
    };
    assert_eq!(packs(&dojo), ["laravel", "git"], "the one added last");
    let map = dojo.store.data().map.clone().unwrap();
    let mine = map.groups.iter().find(|g| g.id == "tracks").unwrap();
    assert_eq!(mine.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), [".NET Developer", "PHP Laravel Developer", "Add or change roadmaps"]);
    dojo.command(mine.items[0].command.as_deref().unwrap(), Some(&mine.items[0].id)).unwrap();
    assert_eq!(packs(&dojo), ["dotnet", "git"]);
    // Ranks are each roadmap's own: the one shown changes, the other doesn't.
    dojo.command("rank", Some("senior")).unwrap();
    assert_eq!(heads(&mut dojo), [".NET Developer · Senior", "PHP Laravel Developer · Middle"]);

    // Still so after a restart. Stopping one keeps what's known of it.
    drop(dojo);
    let mut dojo = Dojo::start(&dir);
    assert_eq!(heads(&mut dojo).len(), 2);
    dojo.store.data_mut().picks = vec!["laravel", "drop-track"];
    dojo.command("choose-track", None).unwrap();
    assert_eq!(heads(&mut dojo), [".NET Developer · Senior"]);
    assert!(!dir.join("packs/laravel.json").exists());
    dojo.command("drop-track", Some("track:dotnet")).unwrap();
    assert_eq!(heads(&mut dojo).len(), 1, "the last one stays");
    dojo.store.data_mut().picks = vec!["laravel", "junior"];
    dojo.command("choose-track", None).unwrap();
    let basics = dojo.rows(Some("branch:laravel/php-basics"));
    assert!(basics.iter().any(|t| t.detail.as_deref() == Some("1/7 · in 1 day")), "as it was left");
}

#[test]
fn the_developer_score_goes_up_and_down() {
    let dir = folder("score");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "junior");
    let score = |dojo: &mut Dojo| dojo.rows(None).into_iter().find(|r| r.id == "score").and_then(|r| r.detail).unwrap();
    assert_eq!(score(&mut dojo), "0 points");
    dojo.prompt("Hello");
    dojo.tell("timer", None, json!("ask:s"));
    let (right, _) = dojo.right();
    dojo.click(&right);
    assert!(dojo.card().unwrap().note.unwrap().contains("**+1 point** · "), "the card says what it brought");
    assert_eq!(score(&mut dojo), "1 point");

    // A topic shared by two roadmaps, and one of a roadmap that isn't on: each once.
    drop(dojo);
    let file = dir.join("progress.json");
    let mut kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    kept["progress"]["topics"] = json!({
        "git-commits": { "step": 8, "last": 1 },
        "git-ignore": { "step": 8, "last": 1 },
        "git-branches": { "step": 4, "last": 1 },
        "git-rebase": { "step": 8, "last": 1 },
        "git-bisect": { "step": 3, "last": 1 },
        "php-types": { "step": 8, "last": 1 },
    });
    std::fs::write(&file, kept.to_string()).unwrap();
    let mut dojo = Dojo::start(&dir);
    assert_eq!(score(&mut dojo), "344 points", "Middle twice, Senior four times");
    dojo.command("map", None).unwrap();
    let meters: Vec<String> = dojo.store.data().map.clone().unwrap().meters.into_iter().map(|m| m.detail.unwrap()).collect();
    let own = ["You are here · 2/33 green · 136/2,112 points", "1/31 green · 128/3,968 points", "0/12 green · 16/3,072 points", "By exam, after Senior · points ×1.5"];
    assert_eq!(meters, own, "the roadmap's own, of the most there are");
    assert!(dojo.store.data().map.as_ref().unwrap().text.as_ref().unwrap().starts_with("Your developer score: 344 points."));
    dojo.store.data_mut().picks = vec!["laravel", "junior"];
    dojo.command("choose-track", None).unwrap();
    assert_eq!(score(&mut dojo), "344 points", "Git counts once");

    // A wrong answer takes the topic a step back, and half its points.
    dojo.prompt("Hello");
    for (topic, lost, left) in [("git-branches", "**−4 points** · ", "340 points"), ("git-bisect", "**−8 points** · ", "332 points")] {
        dojo.command("ask-topic", Some(&format!("topic:{topic}"))).unwrap();
        let (_, wrong) = dojo.right();
        dojo.click(&wrong);
        let note = dojo.card().unwrap().note.unwrap();
        assert!(note.contains(lost), "{note}");
        assert_eq!(score(&mut dojo), left);
    }
}

#[test]
fn the_ninja_exam() {
    let dir = folder("ninja");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "junior");
    dojo.command("map", None).unwrap();
    let meter = |dojo: &Dojo| {
        let meter = dojo.store.data().map.clone().unwrap().meters.pop().unwrap();
        (meter.detail.unwrap(), meter.done, meter.total)
    };
    assert_eq!(meter(&dojo), ("By exam, after Senior · points ×1.5".into(), 0, 1));
    dojo.command("ninja", Some("ninja")).unwrap();
    assert_eq!(dojo.store.data().notes.last().unwrap(), "76 more topics have to be green");
    let score = |dojo: &mut Dojo| dojo.rows(None).into_iter().find(|r| r.id == "score").and_then(|r| r.detail).unwrap();

    // Everything up to Senior is green.
    drop(dojo);
    let file = dir.join("progress.json");
    let change = |f: &dyn Fn(&mut Value)| {
        let mut kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        f(&mut kept);
        std::fs::write(&file, kept.to_string()).unwrap();
    };
    let index: Value = serde_json::from_slice(&std::fs::read(format!("{PACKS}/index.json")).unwrap()).unwrap();
    let track = index["tracks"].as_array().unwrap().iter().find(|t| t["id"] == "dotnet").unwrap();
    let topics = ["junior", "middle", "senior"].iter().flat_map(|r| track[r].as_array().unwrap());
    let green: serde_json::Map<String, Value> = topics.map(|t| (t.as_str().unwrap().to_string(), json!({ "step": 8, "last": 1 }))).collect();
    change(&|kept| kept["progress"]["topics"] = green.clone().into());
    let mut dojo = Dojo::start(&dir);
    assert_eq!(score(&mut dojo), "9,152 points");
    dojo.command("map", None).unwrap();
    assert_eq!(meter(&dojo).0, "Take the exam · 40 questions");
    assert!(dojo.command("ninja", Some("ninja")).unwrap_err().starts_with("Open an agent session"), "a card needs one");
    dojo.prompt("Hello");
    dojo.command("ninja", Some("ninja")).unwrap();

    // Answers what the card asks; the pack knows which is right.
    let pack = |name: &str| -> Value { serde_json::from_slice(&std::fs::read(format!("{PACKS}/{name}.json")).unwrap()).unwrap() };
    let packs = ["dotnet", "git", "design"].map(pack);
    let answer = |dojo: &mut Dojo, right: bool| {
        let card = dojo.card().unwrap();
        assert!(card.note.is_none() && card.choices.iter().all(|c| c.tone == Tone::Normal), "it doesn't say what's right");
        let id = card.choices[0].id.split(':').nth(1).unwrap().to_string();
        let mut all = packs.iter().flat_map(|p| p["branches"].as_array().unwrap()).flat_map(|b| b["topics"].as_array().unwrap()).flat_map(|t| t["questions"].as_array().unwrap());
        let question = all.find(|q| q["id"] == id.as_str()).unwrap();
        assert_eq!((question["level"].as_u64(), question["kind"].as_str()), (Some(4), Some("choice")));
        let of = question["options"].as_array().unwrap().len() as u64;
        let click = format!("exam:{id}:{}", (question["answer"].as_u64().unwrap() + u64::from(!right)) % of);
        dojo.click(&click);
        (card.title, click)
    };
    assert_eq!(dojo.card().unwrap().detail.as_deref(), Some("Ninja exam 1/40 · .NET Developer"));
    let (_, click) = answer(&mut dojo, false);
    dojo.tell("card-answered", None, json!({ "session": "s", "choice": click }));
    assert_eq!(dojo.card().unwrap().detail.as_deref(), Some("Ninja exam 2/40 · .NET Developer"), "a second click isn't the next answer");
    assert_eq!(meter(&dojo), ("Question 2/40 · go on".into(), 1, 40));

    // Neither the agent's work nor a restart loses it.
    dojo.prompt("Hello again");
    dojo.tell("agent-edited", Some("C:/shop/OrderService.cs"), edit());
    dojo.tell("agent-finished", None, end());
    assert_eq!(dojo.card().unwrap().detail.as_deref(), Some("Ninja exam 2/40 · .NET Developer"));
    dojo.click("exam:later");
    assert!(dojo.card().is_none_or(|c| !c.detail.unwrap().starts_with("Ninja")));
    drop(dojo);
    let mut dojo = Dojo::start(&dir);
    dojo.command("map", None).unwrap();
    dojo.command("ninja", Some("track:dotnet")).unwrap();
    assert_eq!(dojo.card().unwrap().detail.as_deref(), Some("Ninja exam 2/40 · .NET Developer"));

    // 33 of 40: failed, with what to read up on, and a week to do it.
    let mut asked = Vec::new();
    for n in 1..40 {
        asked.push(answer(&mut dojo, n > 6).0);
    }
    let card = dojo.card().unwrap();
    assert_eq!(card.title, "Not this time");
    assert!(card.text.starts_with("**33 of 40 right.** It takes 34 to pass. You can take it again in 7 days.") && card.text.matches("\n- ").count() == 7, "{}", card.text);
    assert_eq!(meter(&dojo).0, "33/40 · again in 7 days");
    assert_eq!(score(&mut dojo), "9,152 points");
    asked.sort();
    asked.dedup();
    assert!(asked.len() > 35, "from all over");
    dojo.click("exam:later");
    dojo.command("ninja", None).unwrap();
    assert_eq!(dojo.store.data().notes.last().unwrap(), "You can take the exam again in 7 days");

    // A week later, 34 are enough. Only this roadmap's points go up.
    drop(dojo);
    change(&|kept| {
        let day = kept["exams"]["ended"][0]["day"].as_i64().unwrap();
        kept["exams"]["ended"][0]["day"] = (day - 7).into();
        kept["progress"]["topics"]["php-types"] = json!({ "step": 8, "last": 1 });
    });
    let mut dojo = Dojo::start(&dir);
    dojo.command("map", None).unwrap();
    dojo.command("ninja", None).unwrap();
    for n in 0..40 {
        answer(&mut dojo, n >= 6);
    }
    assert_eq!(dojo.card().unwrap().title, "You are a Ninja!");
    assert_eq!(dojo.store.data().notes.last().unwrap(), ".NET Developer: you are a Ninja!");
    assert_eq!(meter(&dojo), ("Passed · 34/40 · points ×1.5".into(), 1, 1));
    assert_eq!(score(&mut dojo), "13,792 points", "13,728 and PHP's 64");
    assert!(dojo.rows(None).iter().any(|r| r.label == ".NET Developer · Ninja"));
    dojo.prompt("Thanks");
    assert!(dojo.card().is_none_or(|c| c.title != "You are a Ninja!"), "it goes with the next prompt");
}

#[test]
fn an_architect_and_a_sql_specialist() {
    let dir = folder("architect");
    let mut dojo = Dojo::with_track(&dir, "software-architect", "senior");
    dojo.command("map", None).unwrap();
    let count = |dojo: &Dojo| -> usize { dojo.store.data().map.as_ref().unwrap().groups.iter().filter(|g| g.id.contains('/')).map(|g| g.items.len()).sum() };
    assert_eq!(count(&dojo), 50);
    let map = dojo.store.data().map.clone().unwrap();
    let design = map.groups.iter().find(|g| g.id == "architecture/arch-design").unwrap();
    assert_eq!(design.needs, ["architecture/arch-patterns", "design/architecture"], "joined across packs");
    assert_eq!(map.groups.iter().find(|g| g.id.contains('/')).unwrap().id, "architecture/arch-foundations", "the basics first");

    dojo.store.data_mut().picks = vec!["sql", "senior"];
    dojo.command("choose-track", None).unwrap();
    assert_eq!(count(&dojo), 41);
    // SQL being written brings an SQL question, with the line.
    dojo.prompt("Count customers by city");
    let query = "SELECT city, COUNT(*)\nFROM customers\nGROUP BY city;\n";
    dojo.tell("agent-edited", Some("C:/shop/report.sql"), json!({ "session": "s", "agent": "kuana", "old": "", "new": query }));
    let card = dojo.card().unwrap();
    assert!(card.detail.as_deref().unwrap().starts_with("from this code"), "{:?}", card.detail);
    assert!(card.code_title.as_deref().unwrap().starts_with("report.sql:"));
    assert_eq!(dojo.rows(Some("branch:sql/sql-joins")).len(), 7);
}

#[test]
fn a_half_done_update_loses_no_questions() {
    let dir = folder("half");
    drop(Dojo::with_track(&dir, "dotnet", "senior"));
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
    let branches = || Dojo::start(&dir).rows(None).iter().filter(|r| r.expandable).count();
    let before = branches();
    assert!(before > 5, "{before}");

    // The list of roadmaps is looked at and closed.
    let mut dojo = Dojo::start(&dir);
    dojo.command("choose-track", None).unwrap();
    drop(dojo);
    assert_eq!(branches(), before, "after closing the list");

    // The connection is lost after the first pack.
    let mut dojo = Dojo::start(&dir);
    dojo.store.data_mut().broken = Some("design.json");
    assert!(dojo.command("update", None).is_err());
    drop(dojo);
    assert_eq!(branches(), before, "after half a download");

    let mut dojo = Dojo::start(&dir);
    dojo.command("update", None).unwrap();
    drop(dojo);
    let all = before + 4;
    assert_eq!(branches(), all, "code architecture and Git's three have come");

    // A pack that went missing comes back by itself, with the map or a prompt.
    for by in ["map", "prompt"] {
        std::fs::write(path("dotnet.json"), "").unwrap();
        let mut dojo = Dojo::start(&dir);
        if by == "map" { dojo.command("map", None).unwrap() } else { dojo.prompt("Hello") }
        assert_eq!(dojo.store.data().downloads, ["index.json", "dotnet.json"], "{by}");
        assert_eq!(dojo.rows(None).iter().filter(|r| r.expandable).count(), all, "{by}");
    }
    let mut dojo = Dojo::start(&dir);
    dojo.command("map", None).unwrap();
    assert!(dojo.store.data().downloads.is_empty(), "nothing is asked for when all is here");
}

#[test]
fn an_older_roadmap_list_still_offers_its_languages() {
    let dir = folder("older");
    drop(Dojo::with_track(&dir, "dotnet", "junior"));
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

    let labels = |dojo: &Dojo| -> Vec<String> {
        let map = dojo.store.data().map.clone().unwrap();
        map.groups.iter().find(|g| g.id == "language").unwrap().items.iter().map(|i| i.label.clone()).collect()
    };
    let mut dojo = Dojo::start(&dir);
    dojo.store.data_mut().settings["source"] = json!("");
    dojo.command("map", None).unwrap();
    assert_eq!(labels(&dojo), [".NET Developer", "PHP Laravel Developer", "Python Developer", "Go Developer"], "without a connection, by the roadmap's title");
    assert!(dojo.rows(None).iter().any(|r| r.label == "Backend Developer · Junior"), "what was chosen is still on");

    dojo.store.data_mut().settings["source"] = json!("http://127.0.0.1/packs/");
    dojo.command("map", None).unwrap();
    assert_eq!(labels(&dojo)[..4], ["C# / .NET", "PHP / Laravel", "Python / FastAPI", "Go"]);
}

#[test]
fn settings_and_mistakes() {
    let dir = folder("settings");
    let mut dojo = Dojo::start(&dir);
    dojo.store.data_mut().settings = json!({ "source": "", "language": "tr" });
    let told = dojo.command("choose-track", None).unwrap_err();
    assert!(told.contains("adresi yok"), "{told}");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "junior");
    assert!(dojo.command("ask", None).unwrap_err().contains("Open an agent session"));
    dojo.store.data_mut().settings["questions"] = json!(false);
    dojo.prompt("Hello");
    dojo.tell("agent-edited", Some("C:/shop/OrderService.cs"), edit());
    dojo.tell("agent-finished", None, end());
    assert_eq!(dojo.card().unwrap().title, "What changed", "questions are off, reading isn't");
    dojo.store.data_mut().settings["show-changes"] = json!(false);
    dojo.click("done");
    dojo.prompt("Hello");
    dojo.tell("agent-finished", None, end());
    assert!(dojo.card().is_none());
    // Asked for, a question still comes.
    dojo.command("ask", None).unwrap();
    assert_eq!(dojo.card().unwrap().choices.len(), 3);
}

/// What the server answers, copied from the real one.
fn best() -> Value {
    json!([{ "place": 1, "gitHubId": 5, "name": "ada", "score": 66 }, { "place": 2, "gitHubId": 7, "name": "deniz", "score": 4 }])
}

fn me(score: u32) -> Value {
    json!({ "place": 2, "gitHubId": 7, "name": "deniz", "score": score })
}

fn ranking_question() -> Value {
    json!({
        "id": "b64fe08a-1f81-4503-b4ee-b0ba19542223", "topicId": "value-reference-types",
        "topic": { "tr": "Değer ve referans tipleri", "en": "Value and reference types" }, "level": 1,
        "text": { "tr": "Hangisi değer tipidir?", "en": "Which of these is a value type?" }, "code": null,
        "options": [{ "tr": "string", "en": "string" }, { "tr": "struct", "en": "struct" }, { "tr": "class", "en": "class" }],
    })
}

/// Someone who has a roadmap and has joined the ranking.
fn joined(dir: &PathBuf) -> Dojo {
    let mut dojo = Dojo::with_track(dir, "dotnet", "junior");
    let fake = dojo.store.data_mut();
    fake.settings["server"] = json!(SERVER);
    fake.server = vec![
        ("POST /sign-in", 200, json!({ "id": "abc-1_2", "secret": "s3cret", "code": "K7Q-2MP", "url": "https://elsewhere.test" })),
        ("POST /sign-in/abc-1_2/session", 202, Value::Null),
        ("POST /sign-in/abc-1_2/session", 200, json!({ "key": "the-key", "name": "deniz" })),
    ];
    dojo.command("rank-join", None).unwrap();
    assert_eq!(dojo.store.data().timers, ["sign-in"]);
    let rows = dojo.ranking();
    assert_eq!((rows[0].id.as_str(), rows[0].label.as_str()), ("code", "Code: K7Q-2MP"));
    dojo.tell("timer", None, json!("sign-in"));
    assert!(dojo.store.data().secrets.is_empty(), "not yet");
    dojo.tell("timer", None, json!("sign-in"));
    assert!(dojo.store.data().timers.is_empty());
    assert_eq!(dojo.store.data().secrets["ranking"], "the-key");
    assert_eq!(dojo.store.data().told[1].2, json!({ "secret": "s3cret" }));
    dojo
}

#[test]
fn nothing_is_sent_before_joining() {
    let dir = folder("ranking-alone");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "junior");
    assert_eq!(dojo.ranking_ids(), ["join", "look"]);
    assert!(dojo.command("rank-join", None).unwrap_err().contains("isn't online yet"));
    dojo.store.data_mut().settings["server"] = json!("http://dojo.test");
    assert!(dojo.command("rank-join", None).unwrap_err().contains("https://"));
    dojo.store.data_mut().settings["server"] = json!(SERVER);
    assert_eq!(dojo.ranking_ids(), ["join", "look"], "any request would have failed the test");
    // Looking needs no name.
    dojo.store.data_mut().server = vec![("GET /ranking", 200, best())];
    dojo.command("rank-refresh", None).unwrap();
    assert_eq!(dojo.ranking_ids(), ["join", "track", "player:5", "player:7"]);
    assert_eq!(dojo.store.data().told[0].1, None);
}

#[test]
fn joining_opens_the_browser_and_keeps_the_key_out_of_files() {
    let dir = folder("ranking-join");
    let mut dojo = joined(&dir);
    assert_eq!(dojo.store.data().ran, [format!("{SERVER}/sign-in/abc-1_2")], "the server's own words aren't run");
    dojo.store.data_mut().server = vec![("GET /ranking", 200, best()), ("GET /me", 200, me(4))];
    let rows = dojo.ranking();
    assert_eq!(rows[0].label, "@deniz");
    assert_eq!(rows[0].detail.as_deref(), Some("place 2 · 4 points"));
    assert_eq!(rows.last().unwrap().tone, Tone::Success, "my own row stands out");
    assert_eq!(dojo.store.data().told.last().unwrap().1.as_deref(), Some("Bearer the-key"));
    assert_eq!(dojo.ranking().len(), rows.len(), "drawn again without asking again");
    let kept = std::fs::read_to_string(dir.join("ranking.json")).unwrap();
    assert!(kept.contains("deniz") && !kept.contains("the-key"), "{kept}");
    // Still joined the next time.
    let secrets = dojo.store.data().secrets.clone();
    let mut again = Dojo::start(&dir);
    let fake = again.store.data_mut();
    (fake.settings["server"], fake.secrets) = (json!(SERVER), secrets);
    fake.server = vec![("GET /ranking", 200, best()), ("GET /me", 200, me(4))];
    assert_eq!(again.ranking()[0].label, "@deniz");
}

#[test]
fn a_browser_that_cannot_be_opened_leaves_the_address() {
    let dir = folder("ranking-no-browser");
    let mut dojo = Dojo::with_track(&dir, "dotnet", "junior");
    let fake = dojo.store.data_mut();
    (fake.settings["server"], fake.program) = (json!(SERVER), "none");
    fake.server = vec![("POST /sign-in", 200, json!({ "id": "x", "secret": "s", "code": "AAA-BBB" })), ("POST /sign-in/x/session", 410, Value::Null)];
    dojo.command("rank-join", None).unwrap();
    assert_eq!(dojo.store.data().copied, [format!("{SERVER}/sign-in/x")]);
    // Refused in the browser, or too late.
    dojo.tell("timer", None, json!("sign-in"));
    assert!(dojo.store.data().timers.is_empty() && dojo.store.data().secrets.is_empty());
    assert_eq!(dojo.ranking_ids(), ["join", "look"]);
}

#[test]
fn a_ranking_question_is_checked_by_the_server() {
    let dir = folder("ranking-question");
    let mut dojo = joined(&dir);
    dojo.store.data_mut().settings["questions"] = json!(false);
    dojo.prompt("Hello");
    dojo.store.data_mut().server = vec![("POST /questions/next", 200, ranking_question())];
    dojo.command("rank-ask", None).unwrap();
    assert_eq!(dojo.store.data().told.last().unwrap().2, json!({ "roadmaps": [{ "track": "dotnet", "language": null, "rank": "junior" }], "off": [] }));
    let card = dojo.card().unwrap();
    assert_eq!((card.title.as_str(), card.choices.len()), ("Value and reference types", 3));

    // The agent goes on working: the question stays until it's answered.
    dojo.store.data_mut().settings["questions"] = json!(true);
    dojo.prompt("Make it async");
    dojo.tell("agent-edited", Some("C:/shop/OrderService.cs"), edit());
    assert_eq!(dojo.card().unwrap().title, "Value and reference types");

    let answer = json!({ "right": true, "rightChoice": 1, "why": { "tr": "struct değer tipidir.", "en": "A struct is a value type." }, "docs": ["https://learn.microsoft.com/x"], "from": 0, "to": 1, "points": 1, "due": "2027-01-02" });
    dojo.store.data_mut().server = vec![("POST /questions/b64fe08a-1f81-4503-b4ee-b0ba19542223/answer", 200, answer)];
    dojo.click("rank:1");
    assert_eq!(dojo.store.data().told.last().unwrap().2, json!({ "choice": 1 }));
    let card = dojo.card().unwrap();
    assert_eq!(card.choices[1].label, "✓ struct");
    let note = card.note.unwrap();
    assert!(note.contains("+1 point") && note.contains("2027-01-02"), "{note}");
    // A second click on an option does nothing (the fake server would refuse).
    dojo.click("rank:0");
    // The score kept here is its own.
    assert!(dojo.rows(None).iter().any(|r| r.id == "score" && r.detail.as_deref() == Some("0 points")));

    dojo.store.data_mut().server = vec![("POST /questions/next", 204, Value::Null)];
    dojo.click("rank-more");
    assert!(dojo.store.data().notes.last().unwrap().contains("No more ranking questions"));
    dojo.click("rank-later");
    assert_ne!(dojo.card().map(|c| c.title), Some("Value and reference types".to_string()));
}

#[test]
fn leaving_and_an_ended_session_sign_out_here() {
    let dir = folder("ranking-leave");
    let mut dojo = joined(&dir);
    dojo.store.data_mut().server = vec![("DELETE /me", 204, Value::Null)];
    dojo.command("rank-leave", None).unwrap();
    assert!(dojo.store.data().secrets.is_empty());
    assert_eq!(dojo.ranking_ids(), ["join", "look"]);

    let mut dojo = joined(&folder("ranking-ended"));
    dojo.prompt("Hello");
    dojo.store.data_mut().server = vec![("POST /questions/next", 401, Value::Null)];
    assert!(dojo.command("rank-ask", None).unwrap_err().contains("Sign in to the ranking again"));
    assert!(dojo.store.data().secrets.is_empty());
    assert_eq!(dojo.ranking_ids(), ["join", "look"]);
}
