//! Which topics a piece of code is about, by their `match` words. Words such
//! as `static` or `switch` are in nearly every file, so a word counts by how
//! telling it is and by how many topics share it; one everyday word that
//! several topics share isn't enough to ask about any.

use std::collections::HashMap;

use crate::packs::{Pack, Topic};

/// The least a topic's words must add up to.
const ENOUGH: f32 = 1.;

/// How much a word tells: `.GroupBy(`, `StringBuilder` or `FOREIGN KEY` a lot,
/// `class` or `public` little, `in` next to nothing.
fn telling(word: &str) -> f32 {
    let letters = word.chars().filter(|c| c.is_alphanumeric()).count();
    let inner_capital = word.chars().skip(1).any(char::is_uppercase) && word.chars().any(char::is_lowercase);
    let marked = word.chars().any(|c| !c.is_alphanumeric());
    match letters {
        // Punctuation alone (`=>`, `??`) is everyday too.
        0..=2 => 0.25,
        _ if marked || inner_capital => 4.,
        _ => 1.,
    }
}

/// Whether `word` is in `text` as a word of its own where it begins or ends
/// with a letter: `Task` isn't in `TaskList`.
fn contains(text: &str, word: &str) -> bool {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !(part(word.chars().next()) && part(before)) && !(part(word.chars().next_back()) && part(after))
    })
}

fn topics<'a>(packs: &[&'a Pack]) -> impl Iterator<Item = &'a Topic> {
    packs.iter().flat_map(|p| p.branches.iter().flat_map(|b| &b.topics))
}

/// How many topics have each word.
fn shared<'a>(packs: &[&'a Pack]) -> HashMap<&'a str, f32> {
    let mut shared: HashMap<&str, f32> = HashMap::new();
    for topic in topics(packs) {
        for word in &topic.words {
            *shared.entry(word).or_default() += 1.;
        }
    }
    shared
}

fn ranked(mut found: Vec<(String, f32)>) -> Vec<(String, f32)> {
    found.retain(|(_, score)| *score >= ENOUGH);
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found
}

/// The topics `lines` (of a file with this extension) are about, the most
/// first.
pub fn in_code(packs: &[Pack], extension: &str, lines: &str) -> Vec<(String, f32)> {
    // Another language's `enum` doesn't make this one's less telling.
    let packs: Vec<&Pack> = packs.iter().filter(|p| p.files.is_empty() || p.files.iter().any(|f| f.eq_ignore_ascii_case(extension))).collect();
    let shared = shared(&packs);
    let score = |t: &Topic| t.words.iter().filter(|w| contains(lines, w)).map(|w| telling(w) / shared[w.as_str()]).sum();
    ranked(topics(&packs).map(|t| (t.id.clone(), score(t))).collect())
}

/// The topics a prompt names: only telling words count ("in" and "new" are
/// just English), or a topic's own name.
pub fn in_prompt(packs: &[Pack], prompt: &str) -> Vec<(String, f32)> {
    let packs: Vec<&Pack> = packs.iter().collect();
    let shared = shared(&packs);
    let prompt_lower = prompt.to_lowercase();
    let score = |t: &Topic| {
        let words: f32 = t.words.iter().filter(|w| telling(w) >= 4. && contains(prompt, w)).map(|w| telling(w) / shared[w.as_str()]).sum();
        let named = [&t.title.tr, &t.title.en].iter().any(|name| contains(&prompt_lower, &name.to_lowercase()));
        words + if named { 8. } else { 0. }
    };
    ranked(topics(&packs).map(|t| (t.id.clone(), score(t))).collect())
}

/// The line with the topic's most telling word, to show around it.
pub fn best_line(topic: &Topic, lines: &[&str]) -> Option<usize> {
    let score = |line: &str| topic.words.iter().filter(|w| contains(line, w)).map(|w| telling(w)).fold(0., f32::max);
    let (at, best) = lines.iter().map(|l| score(l)).enumerate().fold((0, 0.), |best, (ix, s)| if s > best.1 { (ix, s) } else { best });
    (best > 0.).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs::{Both, Branch};

    fn pack(files: &[&str], topics: &[(&str, &str, &[&str])]) -> Pack {
        let topics = topics.iter().map(|(id, name, words)| Topic {
            id: id.to_string(),
            title: Both { tr: name.to_string(), en: name.to_string() },
            words: words.iter().map(|w| w.to_string()).collect(),
            ..Default::default()
        });
        let branch = Branch { id: "b".into(), title: Both::default(), needs: vec![], topics: topics.collect() };
        Pack { id: "p".into(), title: Both::default(), files: files.iter().map(|f| f.to_string()).collect(), branches: vec![branch] }
    }

    fn sample() -> Vec<Pack> {
        vec![pack(
            &["cs"],
            &[
                ("async-await", "async ve await", &["async", "await", "Task", ".Result"]),
                ("thread-safety", "Thread safety", &["static", "Interlocked"]),
                ("testable", "Testable design", &["static", "TimeProvider"]),
                ("types", "Types", &["in", "struct"]),
                ("linq", "LINQ", &[".Where(", ".Select("]),
            ],
        )]
    }

    fn ids(found: Vec<(String, f32)>) -> Vec<String> {
        found.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn the_most_telling_topic_is_first() {
        let code = "public static async Task Go() {\n foreach (var x in list.Where(x => x > 1)) await x;\n}";
        assert_eq!(ids(in_code(&sample(), "cs", code)), ["linq", "async-await"]);
        // An everyday word two topics share, or `in`, asks about nothing.
        assert!(in_code(&sample(), "cs", "static int x; foreach (var a in b) {}").is_empty());
        assert!(in_code(&sample(), "js", code).is_empty(), "a C# pack isn't about JavaScript");
        assert!(in_code(&sample(), "cs", "TaskList awaiting;").is_empty(), "whole words only");
    }

    #[test]
    fn prompts_name_topics() {
        assert_eq!(ids(in_prompt(&sample(), "Bunu linq ile yaz")), ["linq"]);
        assert_eq!(ids(in_prompt(&sample(), "Use TimeProvider in the service")), ["testable"]);
        assert!(in_prompt(&sample(), "make a new class in the static folder").is_empty());
    }

    #[test]
    fn the_line_shown_has_the_telling_word() {
        let packs = sample();
        let linq = &packs[0].branches[0].topics[4];
        assert_eq!(best_line(linq, &["var a = 1;", "a.Where(x => x);", "}"]), Some(1));
        assert_eq!(best_line(linq, &["nothing"]), None);
    }
}
