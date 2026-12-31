//! What an agent changed in a file. Kuana only says which file it was: its text
//! is read from the project, and what it was from Git's last commit. Without
//! Git, or in a new file, all of it is new. It's only in memory.

use learnalongai_engine::{
    changes::{self, Piece, Sign},
    matching,
    packs::Topic,
    private,
};

use crate::{
    bindings::kuana::extension::host,
    store::{App, Code},
};

/// Lines of the user's code beside a question.
const LINES: usize = 12;
/// A longer file wasn't written by hand, nor to be read.
const LONGEST: usize = 1 << 20;

pub fn extension_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().and_then(|name| name.rsplit_once('.')).map_or("", |(_, ext)| ext)
}

/// A path from the project's folder on: what the project is in says nothing
/// of its files. None when it's a folder of keys, like `.ssh`.
fn in_project(path: &str) -> Option<String> {
    let root = host::project_root().unwrap_or_default();
    let inside = path.strip_prefix(root.as_str()).filter(|_| !root.is_empty()).unwrap_or(path);
    (!private::in_key_folder(&root)).then(|| inside.to_string())
}

/// The changes to a file since the last commit. None of a file that usually
/// holds passwords or keys: it isn't even read.
pub fn changed(path: &str) -> Vec<Piece> {
    let Some(inside) = in_project(path).filter(|inside| !private::is_private(inside)) else { return Vec::new() };
    let Ok(new) = host::read_project_file(path) else { return Vec::new() };
    if new.len() > LONGEST || new.contains('\0') {
        return Vec::new();
    }
    let old = committed(path).filter(|old| old.len() <= LONGEST).unwrap_or_default();
    // Git may keep other line ends than the file has.
    private::pieces(&inside, &old.replace("\r\n", "\n"), &new.replace("\r\n", "\n"))
}

fn committed(path: &str) -> Option<String> {
    let (folder, name) = path.rsplit_once(['/', '\\'])?;
    let args = ["cat-file".to_string(), "blob".into(), format!("HEAD:./{name}")];
    host::run_process("git", &args, Some(folder)).ok().filter(|out| out.status == 0).map(|out| out.stdout)
}

/// What topics the added lines are about, the most likely first.
pub fn topics(app: &App, path: &str, pieces: &[Piece]) -> Vec<(String, f32)> {
    let added: Vec<&str> = pieces.iter().flat_map(|p| p.added()).collect();
    matching::in_code(&app.packs, extension_of(path), &added.join("\n"))
}

/// The added lines a topic is about, with what's around them.
pub fn about(topic: &Topic, path: &str, pieces: &[Piece]) -> Option<Code> {
    pieces.iter().find_map(|piece| {
        let added: Vec<&str> = piece.lines.iter().map(|(sign, text)| if *sign == Sign::Added { text.as_str() } else { "" }).collect();
        let at = matching::best_line(topic, &added)?;
        // Only the change itself: the file is a click away.
        let (skipped, lines) = changes::trimmed(&piece.lines);
        let line = piece.line + skipped as u32;
        Some(Code { path: path.to_string(), line, lines: changes::around(lines, at.saturating_sub(skipped), LINES) })
    })
}
