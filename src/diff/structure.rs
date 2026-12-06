//! The markdown packet shows a changed law or clause on the structure its note writes: its
//! words, the rows of its tables, the items of its lists and each fenced block. Silcrow models
//! no language, so a fence, a mermaid diagram included, is shown as text before and after.

use super::aligned_lines;
use super::review::fence;

/// One step of a pairing of two sequences, a removed item beside an added one read as changed.
enum Step {
    Same(String),
    Changed(String, String),
    Gone(String),
    Came(String),
}

fn steps(old: &[String], new: &[String]) -> Vec<Step> {
    let mut out = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    let mut came: Vec<String> = Vec::new();
    let flush = |gone: &mut Vec<String>, came: &mut Vec<String>, out: &mut Vec<Step>| {
        let mut came_all = came.drain(..);
        for old in gone.drain(..) {
            out.push(match came_all.next() {
                Some(new) => Step::Changed(old, new),
                None => Step::Gone(old),
            });
        }
        out.extend(came_all.map(Step::Came));
    };
    for line in aligned_lines(old, new) {
        let (sign, rest) = line.split_at(1);
        match sign {
            "-" => gone.push(rest.to_string()),
            "+" => came.push(rest.to_string()),
            _ => {
                flush(&mut gone, &mut came, &mut out);
                out.push(Step::Same(rest.to_string()));
            }
        }
    }
    flush(&mut gone, &mut came, &mut out);
    out
}

/// The words of `text`, a code span kept whole so a mark never lands inside one.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut ticks = 0;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            let run = chars[i..].iter().take_while(|&&c| c == '`').count();
            word.extend(&chars[i..i + run]);
            i += run;
            ticks = match ticks {
                0 => run,
                open if open == run => 0,
                open => open,
            };
            continue;
        }
        if c.is_whitespace() && ticks == 0 {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
        } else {
            word.push(c);
        }
        i += 1;
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// `text` struck once: a text already struck whole keeps its one strike, since four tildes
/// at the start of a line open a code fence.
fn struck(text: &str) -> String {
    match text.strip_prefix("~~").and_then(|t| t.strip_suffix("~~")) {
        Some(inner) if !inner.is_empty() && !inner.contains("~~") => text.to_string(),
        _ => format!("~~{text}~~"),
    }
}

/// `text` without a strike around its first line: a struck law or clause reads as its words,
/// which the view strikes once where they go.
fn unstruck(text: &str) -> String {
    let first = text.lines().next().unwrap_or("");
    let inner = first
        .strip_prefix("~~")
        .and_then(|t| t.strip_suffix("~~"))
        .filter(|inner| !inner.is_empty() && !inner.contains("~~"));
    match inner {
        Some(inner) => format!("{inner}{}", &text[first.len()..]),
        None => text.to_string(),
    }
}

/// `new` with each changed run of words written `~~old~~ **new**`.
fn marked_words(old: &str, new: &str) -> String {
    // § t0jfkh0n1.b@p22gh
    let mut out: Vec<String> = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    let mut came: Vec<String> = Vec::new();
    let flush = |gone: &mut Vec<String>, came: &mut Vec<String>, out: &mut Vec<String>| {
        if !gone.is_empty() {
            out.push(struck(&gone.join(" ")));
            gone.clear();
        }
        if !came.is_empty() {
            out.push(format!("**{}**", came.join(" ")));
            came.clear();
        }
    };
    for line in aligned_lines(&words(old), &words(new)) {
        let (sign, rest) = line.split_at(1);
        match sign {
            "-" => gone.push(rest.to_string()),
            "+" => came.push(rest.to_string()),
            _ => {
                flush(&mut gone, &mut came, &mut out);
                out.push(rest.to_string());
            }
        }
    }
    flush(&mut gone, &mut came, &mut out);
    out.join(" ")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Table,
    List,
    Fence,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Table => "table",
            Kind::List => "list",
            Kind::Fence => "fence",
        }
    }
}

struct Block {
    kind: Kind,
    lines: Vec<String>,
}

fn fence_open(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let c = trimmed.chars().next().filter(|&c| c == '`' || c == '~')?;
    let run = trimmed.chars().take_while(|&x| x == c).count();
    (run >= 3).then_some((c, run))
}

fn is_item(line: &str) -> bool {
    let trimmed = line.trim_start();
    if ["- ", "* ", "+ "].iter().any(|b| trimmed.starts_with(b)) {
        return true;
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    digits > 0
        && [". ", ") "]
            .iter()
            .any(|b| trimmed[digits..].starts_with(b))
}

/// The blocks of `text` in order: paragraphs, tables, lists and fences.
fn blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut open: Option<(char, usize)> = None;
    let mut joined = true;
    for line in text.lines() {
        if let Some((c, run)) = open {
            out.last_mut()
                .expect("a fence is open")
                .lines
                .push(line.to_string());
            let trimmed = line.trim();
            if trimmed.chars().all(|x| x == c) && trimmed.len() >= run {
                open = None;
                joined = false;
            }
            continue;
        }
        if line.trim().is_empty() {
            joined = false;
            continue;
        }
        let kind = if let Some(fence) = fence_open(line) {
            open = Some(fence);
            Kind::Fence
        } else if line.trim_start().starts_with('|') {
            Kind::Table
        } else if is_item(line) {
            Kind::List
        } else if joined && out.last().is_some_and(|b| b.kind == Kind::List) {
            // An unmarked line right under an item continues that item.
            Kind::List
        } else {
            Kind::Text
        };
        match out.last_mut() {
            Some(last) if joined && last.kind == kind && kind != Kind::Fence => {
                last.lines.push(line.to_string());
            }
            _ => out.push(Block {
                kind,
                lines: vec![line.to_string()],
            }),
        }
        joined = open.is_none();
    }
    out
}

/// A text that did not change, each block apart so a table or a fence after a sentence still
/// reads as one.
pub(super) fn plain(text: &str) -> String {
    let shown: Vec<String> = blocks(text).iter().map(|b| b.lines.join("\n")).collect();
    shown.join("\n\n")
}

/// The structured view of a law or clause text that changed between `old` and `new`.
pub(super) fn view(old: Option<&str>, new: Option<&str>) -> String {
    let side = |text: Option<&str>| blocks(&unstruck(text.unwrap_or("")));
    let (old, new) = (side(old), side(new));
    let keys = |blocks: &[Block]| -> Vec<String> {
        blocks.iter().map(|b| b.kind.key().to_string()).collect()
    };
    let (mut at_old, mut at_new) = (0, 0);
    let mut out = String::new();
    let empty: Vec<String> = Vec::new();
    for line in aligned_lines(&keys(&old), &keys(&new)) {
        let (sign, key) = line.split_at(1);
        let (was, is) = match sign {
            "-" => {
                at_old += 1;
                (&old[at_old - 1].lines, &empty)
            }
            "+" => {
                at_new += 1;
                (&empty, &new[at_new - 1].lines)
            }
            _ => {
                at_old += 1;
                at_new += 1;
                (&old[at_old - 1].lines, &new[at_new - 1].lines)
            }
        };
        out.push_str(&match key {
            "table" => marked_table(was, is),
            "list" => marked_list(was, is),
            "fence" => marked_fence(was, is),
            _ => format!("{}\n\n", marked_words(&was.join(" "), &is.join(" "))),
        });
    }
    out
}

fn cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = row.strip_suffix('|').unwrap_or(row);
    row.split('|').map(|cell| cell.trim().to_string()).collect()
}

fn is_rule(row: &str) -> bool {
    cells(row).iter().all(|cell| {
        let dashes = cell.trim_matches(':');
        !dashes.is_empty() && dashes.chars().all(|c| c == '-')
    })
}

/// The rows of a table up to its rule, and the rows after it.
fn split_header(rows: &[String]) -> (Vec<String>, Vec<String>) {
    match rows.iter().position(|row| is_rule(row)) {
        Some(rule) => (rows[..rule].to_vec(), rows[rule + 1..].to_vec()),
        None => (Vec::new(), rows.to_vec()),
    }
}

fn marked_cell(old: &str, new: &str) -> String {
    match (old.is_empty(), new.is_empty()) {
        _ if old == new => new.to_string(),
        (true, _) => format!("**{new}**"),
        (_, true) => struck(old),
        _ => format!("{} **{new}**", struck(old)),
    }
}

fn row(mark: &str, cells: &[String]) -> String {
    format!("| {mark} | {} |\n", cells.join(" | "))
}

/// A changed table as a table, a first column marking each row that changed, came or went.
fn marked_table(old: &[String], new: &[String]) -> String {
    // § t0jfkh0n1.c@wc5qd
    let (old_head, old_body) = split_header(old);
    let (new_head, new_body) = split_header(new);
    let head: Vec<String> = match (old_head.first(), new_head.first()) {
        (Some(was), Some(is)) => {
            let (was, is) = (cells(was), cells(is));
            (0..was.len().max(is.len()))
                .map(|i| {
                    let at = |side: &[String]| side.get(i).cloned().unwrap_or_default();
                    marked_cell(&at(&was), &at(&is))
                })
                .collect()
        }
        (Some(one), None) | (None, Some(one)) => cells(one),
        (None, None) => {
            let width = old_body.iter().chain(&new_body).map(|r| cells(r).len());
            vec![String::new(); width.max().unwrap_or(1)]
        }
    };
    let mut out = row("", &head);
    out.push_str(&row("---", &vec!["---".to_string(); head.len()]));
    for step in steps(&old_body, &new_body) {
        out.push_str(&match step {
            Step::Same(r) => row("", &cells(&r)),
            Step::Changed(was, is) => {
                let (was, is) = (cells(&was), cells(&is));
                let marked: Vec<String> = (0..was.len().max(is.len()))
                    .map(|i| {
                        let at = |side: &[String]| side.get(i).cloned().unwrap_or_default();
                        marked_cell(&at(&was), &at(&is))
                    })
                    .collect();
                row("changed", &marked)
            }
            Step::Gone(r) => row(
                "removed",
                &cells(&r)
                    .iter()
                    .map(|c| marked_cell(c, ""))
                    .collect::<Vec<_>>(),
            ),
            Step::Came(r) => row(
                "added",
                &cells(&r)
                    .iter()
                    .map(|c| marked_cell("", c))
                    .collect::<Vec<_>>(),
            ),
        });
    }
    // § end t0jfkh0n1.c
    out.push('\n');
    out
}

/// The items of a list, each with its own continuation lines, as one flat list: a line of the
/// packet that opens with `-`, `+` or a space would read to delta as a line of a hunk.
fn items(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        let line = line.trim();
        match out.last_mut() {
            Some(item) if !is_item(line) => {
                item.push(' ');
                item.push_str(line);
            }
            _ => out.push(line.to_string()),
        }
    }
    out
}

/// An item as its bullet, `*` for any unordered one, and its text.
fn bullet(item: &str) -> (&str, &str) {
    let mark = item.find(' ').unwrap_or(item.len());
    let text = item[mark..].trim_start();
    match &item[..mark] {
        "-" | "+" | "*" => ("*", text),
        ordered => (ordered, text),
    }
}

/// A changed list as a list, each item that changed, came or went marked.
fn marked_list(old: &[String], new: &[String]) -> String {
    // § t0jfkh0n1.d@jw2yt
    let mut out = String::new();
    for step in steps(&items(old), &items(new)) {
        out.push_str(&match step {
            Step::Same(item) => {
                let (mark, text) = bullet(&item);
                format!("{mark} {text}\n")
            }
            Step::Changed(was, is) => {
                let (mark, text) = bullet(&is);
                format!("{mark} *changed:* {}\n", marked_words(bullet(&was).1, text))
            }
            Step::Gone(was) => {
                let (mark, text) = bullet(&was);
                format!("{mark} *removed:* {}\n", struck(text))
            }
            Step::Came(is) => {
                let (mark, text) = bullet(&is);
                format!("{mark} *added:* **{text}**\n")
            }
        });
    }
    // § end t0jfkh0n1.d
    out.push('\n');
    out
}

/// A changed fenced block before and after, each in a fence of its own, then the lines that
/// changed.
fn marked_fence(old: &[String], new: &[String]) -> String {
    // § t0jfkh0n1.e@edxp4
    let dedent = |lines: &[String]| -> Vec<String> {
        let margin = lines.first().map_or(0, |l| l.len() - l.trim_start().len());
        lines
            .iter()
            .map(|l| {
                let cut = l.len() - l.trim_start().len();
                l[cut.min(margin)..].to_string()
            })
            .collect()
    };
    let (old, new) = (dedent(old), dedent(new));
    let mut out = String::new();
    for (label, side) in [("Before", &old), ("After", &new)] {
        if !side.is_empty() {
            out.push_str(&format!("{label}:\n\n{}\n\n", side.join("\n")));
        }
    }
    let changed: String = aligned_lines(&old, &new)
        .into_iter()
        .filter(|line| !line.starts_with(' '))
        .map(|line| format!("{line}\n"))
        .collect();
    if !old.is_empty() && !new.is_empty() && !changed.is_empty() {
        out.push_str(&format!("Changed lines:\n\n{}", fence(&changed)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchanged_text_keeps_its_blocks_apart() {
        assert_eq!(
            plain("A refund follows its state.\n| Clause | State |\n|---|---|"),
            "A refund follows its state.\n\n| Clause | State |\n|---|---|"
        );
    }

    #[test]
    fn words_change_in_place_and_a_code_span_stays_whole() {
        assert_eq!(
            marked_words("A refund over 500 is paid.", "A refund over 1000 is paid."),
            "A refund over ~~500~~ **1000** is paid."
        );
        assert_eq!(
            marked_words("Holds when `a < b` today.", "Holds when `a > b` today."),
            "Holds when ~~`a < b`~~ **`a > b`** today."
        );
        assert_eq!(marked_words("", "New law."), "**New law.**");
    }

    /// Four tildes at the start of a line open a fence, which would swallow the rest of the
    /// packet: a text struck already is struck once.
    #[test]
    fn a_struck_text_is_struck_once() {
        assert_eq!(
            view(Some("~~A refund goes back.~~"), None),
            "~~A refund goes back.~~\n\n"
        );
        assert_eq!(
            view(Some("A refund goes back."), None),
            "~~A refund goes back.~~\n\n"
        );
        assert_eq!(
            view(Some("~~A refund.~~"), Some("A refund.\nRevives it.")),
            "A refund. **Revives it.**\n\n"
        );
        assert_eq!(marked_cell("~~paid~~", ""), "~~paid~~");
        assert_eq!(marked_cell("paid", ""), "~~paid~~");
        assert_eq!(marked_words("~~a b~~", ""), "~~a b~~");
    }

    #[test]
    fn a_changed_table_marks_its_row_and_each_changed_cell() {
        let old = "| Clause | State | Next |\n|---|---|---|\n| (a) | open | approved |\n| (b) | approved | paid |";
        let new = "| Clause | State | Next |\n|---|---|---|\n| (a) | open | approved |\n| (b) | approved | settled |\n| (c) | settled | closed |";
        assert_eq!(
            view(Some(old), Some(new)),
            "|  | Clause | State | Next |\n\
             | --- | --- | --- | --- |\n\
             |  | (a) | open | approved |\n\
             | changed | (b) | approved | ~~paid~~ **settled** |\n\
             | added | **(c)** | **settled** | **closed** |\n\n"
        );
    }

    #[test]
    fn a_changed_list_marks_each_item() {
        let old = "Five shapes:\n\n  - always;\n  - when;\n  - while.";
        let new = "Five shapes:\n\n  - always;\n  - when an event;\n  - where.";
        assert_eq!(
            view(Some(old), Some(new)),
            "Five shapes:\n\n* always;\n* *changed:* ~~when;~~ **when an event;**\n* *changed:* ~~while.~~ **where.**\n\n"
        );
        let added = view(Some("- one"), Some("- one\n- two"));
        assert_eq!(added, "* one\n* *added:* **two**\n\n");
        let ordered = view(Some("1. one"), None);
        assert_eq!(ordered, "1. *removed:* ~~one~~\n\n");
    }

    #[test]
    fn a_changed_fence_shows_before_after_and_the_changed_lines() {
        let old = "The flow:\n  ```mermaid\n  stateDiagram-v2\n    approved --> paid: pay\n  ```";
        let new =
            "The flow:\n  ```mermaid\n  stateDiagram-v2\n    approved --> settled: pay\n  ```";
        let shown = view(Some(old), Some(new));
        assert!(shown.starts_with("The flow:\n\n"), "{shown}");
        assert!(
            shown.contains(
                "Before:\n\n```mermaid\nstateDiagram-v2\n  approved --> paid: pay\n```\n\n"
            ),
            "{shown}"
        );
        assert!(
            shown.contains(
                "After:\n\n```mermaid\nstateDiagram-v2\n  approved --> settled: pay\n```\n\n"
            ),
            "{shown}"
        );
        assert!(
            shown.ends_with(
                "Changed lines:\n\n```diff\n-  approved --> paid: pay\n+  approved --> settled: pay\n```\n\n"
            ),
            "{shown}"
        );
    }
}
