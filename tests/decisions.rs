//! Silcrow's own notes keep the clean-slate shape: no limit, noise or example inside a law,
//! no struck text left behind, and no letter skipped. Projects are not held to this.

use regex::Regex;
use std::fs;
use std::path::Path;

struct Law {
    at: String,
    sentence: String,
    clauses: Vec<Clause>,
}

struct Clause {
    at: String,
    letter: String,
    text: String,
}

fn laws() -> Vec<Law> {
    let anchor = Regex::new(r#"<a id="[^"]*">([^<]*)</a>"#).unwrap();
    let alias = Regex::new(r#"<a id="[^"]*"></a>"#).unwrap();
    let head = Regex::new(r"^\*\*§ (\S+) (.*)\*\*$").unwrap();
    let item = Regex::new(r"^\s*(?:- |\| )\(([a-z]+)\) (.*)$").unwrap();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/decisions");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    paths.sort();
    let mut out: Vec<Law> = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let text = fs::read_to_string(&path).unwrap();
        let mut fence: Option<String> = None;
        let mut in_clause = false;
        for (n, line) in text.lines().enumerate() {
            let at = format!("{name}:{}", n + 1);
            let trimmed = line.trim_start();
            let run: String = trimmed.chars().take_while(|&c| c == '`').collect();
            if run.len() >= 3 {
                match &fence {
                    None => fence = Some(run),
                    Some(open) if trimmed.trim_end() == open.as_str() => fence = None,
                    Some(_) => {}
                }
                continue;
            }
            if fence.is_some() {
                continue;
            }
            if line.trim().is_empty() {
                in_clause = false;
                continue;
            }
            let plain = alias.replace_all(line, "");
            let plain = anchor.replace_all(&plain, "$1");
            if let Some(c) = head.captures(&plain) {
                out.push(Law {
                    at,
                    sentence: c[2].to_string(),
                    clauses: Vec::new(),
                });
                in_clause = false;
            } else if let Some(c) = item.captures(line) {
                let law = out.last_mut().expect("a clause under a law");
                law.clauses.push(Clause {
                    at,
                    letter: c[1].to_string(),
                    text: c[2].to_string(),
                });
                in_clause = true;
            } else if in_clause {
                let clause = out.last_mut().unwrap().clauses.last_mut().unwrap();
                clause.text.push(' ');
                clause.text.push_str(line.trim());
            }
        }
    }
    assert!(out.len() > 50, "the notes hold Silcrow's laws");
    out
}

/// Every carrying sentence and clause, with where it sits.
fn sentences_and_clauses(laws: &[Law]) -> Vec<(&str, &str)> {
    laws.iter()
        .flat_map(|law| {
            std::iter::once((law.at.as_str(), law.sentence.as_str())).chain(
                law.clauses
                    .iter()
                    .map(|clause| (clause.at.as_str(), clause.text.as_str())),
            )
        })
        .collect()
}

#[test]
fn no_law_states_a_limit_noise_or_an_example() {
    // A limit is the complement of the closure rules, noise is measured, and an example is
    // context: none of them binds, so none sits inside a law.
    let banned = Regex::new(r"(?i)known limit|\bnoise\b").unwrap();
    let example = Regex::new(r"(?:^|[.!?]\s+)So\s").unwrap();
    let found: Vec<String> = sentences_and_clauses(&laws())
        .into_iter()
        .filter(|(_, text)| banned.is_match(text) || example.is_match(text))
        .map(|(at, text)| format!("{at}: {text}"))
        .collect();
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn no_law_or_clause_is_struck() {
    let found: Vec<String> = sentences_and_clauses(&laws())
        .into_iter()
        .filter(|(_, text)| text.starts_with("~~") || text.starts_with("**Retired.**"))
        .map(|(at, text)| format!("{at}: {text}"))
        .collect();
    assert!(found.is_empty(), "delete the struck text: {found:#?}");
}

#[test]
fn letters_have_no_gap() {
    let mut found = Vec::new();
    for law in laws() {
        let mut by_parent: Vec<(&str, Vec<char>)> = Vec::new();
        for clause in &law.clauses {
            let (parent, last) = clause.letter.split_at(clause.letter.len() - 1);
            let last = last.chars().next().unwrap();
            match by_parent.iter_mut().find(|(p, _)| *p == parent) {
                Some((_, letters)) => letters.push(last),
                None => by_parent.push((parent, vec![last])),
            }
        }
        for (parent, mut letters) in by_parent {
            letters.sort_unstable();
            let expected: Vec<char> = ('a'..='z').take(letters.len()).collect();
            if letters != expected {
                found.push(format!("{}: {parent}{letters:?}", law.at));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}
