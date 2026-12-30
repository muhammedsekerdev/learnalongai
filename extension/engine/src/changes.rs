//! An agent's change to a file, cut into pieces small enough to read one by
//! one, each with its removed and added lines.

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

/// The most lines a piece has; a longer change is cut into several.
pub const PIECE: usize = 32;
/// Unchanged lines shown around a change.
const CONTEXT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sign {
    Same,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Its first line in the new text, 1-based: where the file opens.
    pub line: u32,
    pub lines: Vec<(Sign, String)>,
}

impl Piece {
    pub fn added(&self) -> Vec<&str> {
        self.lines.iter().filter(|(sign, _)| *sign == Sign::Added).map(|(_, text)| text.as_str()).collect()
    }
}

pub fn pieces(old: &str, new: &str) -> Vec<Piece> {
    let diff = TextDiff::from_lines(old, new);
    let mut pieces = Vec::new();
    for group in diff.grouped_ops(CONTEXT) {
        let mut line = group.first().map_or(0, |op| op.new_range().start) as u32 + 1;
        let changes: Vec<(Sign, String)> = group
            .iter()
            .flat_map(|op| diff.iter_changes(op))
            .map(|change| {
                let sign = match change.tag() {
                    ChangeTag::Equal => Sign::Same,
                    ChangeTag::Insert => Sign::Added,
                    ChangeTag::Delete => Sign::Removed,
                };
                (sign, change.value().trim_end_matches(['\n', '\r']).to_string())
            })
            .collect();
        for lines in changes.chunks(PIECE) {
            // Unchanged lines left over at the end aren't worth a piece.
            if lines.iter().any(|(sign, _)| *sign != Sign::Same) {
                pieces.push(Piece { line, lines: lines.to_vec() });
            }
            line += lines.iter().filter(|(sign, _)| *sign != Sign::Removed).count() as u32;
        }
    }
    pieces
}

/// The lines from the first changed one to the last, and how many were left
/// out before them.
pub fn trimmed(lines: &[(Sign, String)]) -> (usize, &[(Sign, String)]) {
    let changed = |(sign, _): &(Sign, String)| *sign != Sign::Same;
    let first = lines.iter().position(changed).unwrap_or(0);
    let last = lines.iter().rposition(changed).map_or(lines.len(), |ix| ix + 1);
    (first, &lines[first..last])
}

/// Up to `most` lines of `lines` around `at`.
pub fn around<T: Clone>(lines: &[T], at: usize, most: usize) -> Vec<T> {
    let start = at.saturating_sub(most / 2).min(lines.len().saturating_sub(most));
    lines[start..(start + most).min(lines.len())].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_shows_old_and_new_with_its_place() {
        let old = "a\nb\nc\nd\ne\nf\n";
        let found = pieces(old, "a\nb\nc\nD\ne\nf\n");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 2);
        let signs: Vec<_> = found[0].lines.iter().map(|(s, t)| (*s, t.as_str())).collect();
        assert_eq!(signs, [(Sign::Same, "b"), (Sign::Same, "c"), (Sign::Removed, "d"), (Sign::Added, "D"), (Sign::Same, "e"), (Sign::Same, "f")]);
        assert_eq!(found[0].added(), ["D"]);
        let (skipped, change) = trimmed(&found[0].lines);
        assert_eq!((skipped, change.len()), (2, 2), "only d and D");
        assert!(pieces(old, old).is_empty());
    }

    #[test]
    fn a_long_new_file_comes_in_pieces() {
        let new: String = (1..=70).map(|n| format!("line {n}\n")).collect();
        let found = pieces("", &new);
        assert_eq!(found.iter().map(|p| (p.line, p.lines.len())).collect::<Vec<_>>(), [(1, 32), (33, 32), (65, 6)]);
    }

    #[test]
    fn lines_around_a_place() {
        let lines: Vec<u32> = (0..10).collect();
        assert_eq!(around(&lines, 5, 4), [3, 4, 5, 6]);
        assert_eq!(around(&lines, 0, 4), [0, 1, 2, 3]);
        assert_eq!(around(&lines, 9, 4), [6, 7, 8, 9]);
        assert_eq!(around(&lines, 1, 40).len(), 10);
    }
}
