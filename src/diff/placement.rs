//! What a reviewer needs beside a new or moved pin to judge where its marker sits: the code that
//! left or entered its read, the uses after its span, the callers of its function and the calls
//! it follows to no body.

use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{
    byte_line, punched_in, side_text, span_side, strip_digests, Change, FileMap, Kind, Side,
    SpanSide, RED_AT_BASE, UNSHOWN_MOVE,
};
use crate::span_lang;

/// How many lines each list shows before it counts the rest.
pub(super) const SHOWN: usize = 5;

/// One line of a list: its file from the workspace root, its 1-based line, and either the code
/// it holds or what stands there, a body or a name, in words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Entry {
    pub(super) path: String,
    pub(super) line: usize,
    pub(super) text: String,
    pub(super) code: bool,
}

impl Entry {
    fn code(path: &str, line: usize, text: String) -> Self {
        Self {
            path: path.to_string(),
            line,
            text,
            code: true,
        }
    }

    fn words(path: &str, line: usize, text: String) -> Self {
        Self {
            path: path.to_string(),
            line,
            text,
            code: false,
        }
    }
}

/// One list of lines under a pin, the first `SHOWN` of them, and how many more there are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Listed {
    pub(super) lines: Vec<Entry>,
    pub(super) more: usize,
}

impl Listed {
    fn of(mut all: Vec<Entry>) -> Self {
        // § b97mwqfe3.c@6vs5b
        all.sort();
        all.dedup();
        let more = all.len().saturating_sub(SHOWN);
        all.truncate(SHOWN);
        Self { lines: all, more }
        // § end b97mwqfe3.c
    }

    pub(super) fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// The lists the review shows under one new or moved pin.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Placement {
    pub(super) left: Listed,
    pub(super) entered: Listed,
    pub(super) uses: Listed,
    pub(super) callers: Listed,
    pub(super) unread: Listed,
    /// Each pinned span nested in the span that now cuts out lines its read held, with their
    /// count.
    pub(super) cut: Listed,
    /// Only marker, `end` and mark lines moved the pin: every file it reads on either side
    /// reads the same without them, and its marker sits in the same construct.
    pub(super) annotations: bool,
}

impl Placement {
    pub(super) fn is_empty(&self) -> bool {
        [
            &self.left,
            &self.entered,
            &self.uses,
            &self.callers,
            &self.unread,
            &self.cut,
        ]
        .iter()
        .all(|list| list.is_empty())
    }

    /// Each list in the order the review prints them, with its label.
    pub(super) fn lists(&self) -> [(&'static str, &Listed); 6] {
        [
            ("left its read", &self.left),
            ("nested pins", &self.cut),
            ("entered its read", &self.entered),
            ("used after its span", &self.uses),
            ("calls its function in its file", &self.callers),
            ("calls it follows to no body", &self.unread),
        ]
    }

    /// The same lists with every path read from the workspace root.
    pub(super) fn prefixed(mut self, prefix: &str) -> Self {
        for list in [
            &mut self.left,
            &mut self.entered,
            &mut self.uses,
            &mut self.callers,
            &mut self.unread,
            &mut self.cut,
        ] {
            for entry in &mut list.lines {
                entry.path = format!("{prefix}{}", entry.path);
            }
        }
        self
    }
}

/// Whether `line` is a Silcrow annotation: a marker, an `end` or a follow mark.
fn annotation(line: &str) -> bool {
    !crate::marker::markers_in_line(line).is_empty()
        || crate::marker::end_in_line(line).is_some()
        || crate::follow::parse_call_mark(line).is_some()
        || crate::follow::parse_decl_mark(line).is_some()
}

/// Keep indentation and literal contents when deciding whether only annotations moved.
fn unannotated(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|line| !annotation(line))
}

/// Trim lines only for matching the code that entered or left a read.
fn code_of(text: &str) -> impl Iterator<Item = String> + '_ {
    unannotated(text).map(|line| strip_digests(line.trim()))
}

/// The lines of code a side's read of a pin holds in its own file: its span and the
/// stretches it reads around it, each line that names something, trimmed.
fn read_lines(span: &SpanSide) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let shown = std::iter::once(span.span.as_str()).chain(span.reads.iter().map(|r| r.1.as_str()));
    for text in shown {
        for line in code_of(text) {
            if line.chars().any(char::is_alphanumeric) {
                out.insert(line);
            }
        }
    }
    out
}

/// The lines of `from` that `less` does not hold.
fn beyond(from: &BTreeSet<String>, less: &BTreeSet<String>) -> Vec<String> {
    from.difference(less).cloned().collect()
}

/// The 1-based line `code` first stands on in `text`, read as `code_of` reads it.
fn line_of(text: &str, code: &str) -> Option<usize> {
    text.lines()
        .position(|line| !annotation(line) && strip_digests(line.trim()) == code)
        .map(|idx| idx + 1)
}

/// What the review shows under the pin of `change` when it is new or moved, none for any other
/// change or a pin in a file the compared side does not parse.
pub(super) fn placement_of(
    change: &Change,
    files: &FileMap,
    old: &Side,
    new: &Side,
) -> Result<Option<Placement>> {
    // § b97mwqfe3@af628
    if !matches!(change.kind, Kind::Marker | Kind::Drift | Kind::Accepted) {
        return Ok(None);
    }
    let (Some(path), Some(line)) = (change.new_path.as_deref(), change.lines[1]) else {
        return Ok(None);
    };
    let rel = Path::new(path);
    let (Some(file), Some(markers)) = (new.files.get(rel), new.markers.get(rel)) else {
        return Ok(None);
    };
    let text = file.text.as_str();
    let Some((_, (start, end), punch)) = punched_in(text, markers, line) else {
        return Ok(None);
    };
    let at = |byte: usize| {
        let line = byte_line(text, byte);
        let shown = text.lines().nth(line - 1).unwrap_or("").trim().to_string();
        Entry::code(path, line, shown)
    };
    let mut out = Placement::default();
    let mut calls = Vec::new();
    if let (Some(lang), Some(tree)) = (file.lang.filter(|_| file.parsed()), file.tree()) {
        let uses = span_lang::uses_after(lang, text, tree, (start, end), &punch);
        out.uses = Listed::of(uses.into_iter().map(at).collect());
        let callers = span_lang::result_callers(lang, text, tree, (start, end), &punch);
        out.callers = Listed::of(callers.into_iter().map(at).collect());
        calls = span_lang::span_calls(text, tree, (start, end), &punch);
    }
    let prefix = file.prefix(start, end);
    let followed: BTreeSet<String> = new
        .follow
        .followed_callees(rel, start, end, &punch, &prefix)
        .into_iter()
        .map(|callee| callee.name)
        .collect();
    let unread = calls
        .into_iter()
        .filter(|(name, at, _)| !followed.contains(name) && !new.follow.calls_local(rel, *at))
        .filter_map(|(name, name_at, reach)| {
            // A method reaches a member of a type its file names, a typed path one of that type;
            // one name several such types declare names none of them for a reader.
            let named = |owner: &Option<String>| match (&reach, owner.as_deref()) {
                (span_lang::Reach::Free, _) => true,
                (span_lang::Reach::Typed(ty), Some(owner)) if ty != "Self" => ty == owner,
                (_, Some(owner)) => text
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|word| word == owner),
                (_, None) => false,
            };
            let member = reach != span_lang::Reach::Free;
            let decls: Vec<(std::path::PathBuf, usize)> = new
                .follow
                .functions_named(&name, member)
                .into_iter()
                .filter(|(_, _, owner)| named(owner))
                .map(|(decl, byte, _)| (decl, byte))
                .collect();
            if member && decls.len() > 1 {
                return None;
            }
            let mut declared: Vec<String> = decls
                .iter()
                .map(|(decl, byte)| {
                    let line = new.files.get(decl).map_or(1, |f| byte_line(&f.text, *byte));
                    format!("{}:{line}", super::path_of(decl))
                })
                .collect();
            declared.sort();
            declared.dedup();
            (!declared.is_empty()).then(|| {
                Entry::words(
                    path,
                    byte_line(text, name_at),
                    format!("`{name}`, declared at {}", declared.join(", ")),
                )
            })
        })
        .collect();
    out.unread = Listed::of(unread);
    if !matches!(change.kind, Kind::Drift | Kind::Accepted) {
        return Ok(Some(out));
    }
    let (Some(old_path), Some(old_line)) = (change.old_path.as_deref(), change.lines[0]) else {
        return Ok(Some(out));
    };
    // § b97mwqfe3.a@95ngw
    // A drift holds its span where its marker line was: each side's marker line is read anew.
    let old_text = side_text(files, old, old_path, true)?;
    let bit = |text: &str, line: usize| {
        text.lines()
            .nth(line - 1)
            .map_or(String::new(), |l| l.trim().to_string())
    };
    let then = span_side(
        old_path,
        old_text,
        (Some(old_line), &bit(old_text, old_line)),
        old,
    )?;
    let now = span_side(path, text, (Some(line), &bit(text, line)), new)?;
    let (then_read, now_read) = (read_lines(&then), read_lines(&now));
    // A line both sides hold as often stood still: only the pin's read of it moved.
    let counts = |text: &str| {
        let mut out: BTreeMap<String, usize> = BTreeMap::new();
        for line in code_of(text) {
            *out.entry(line).or_default() += 1;
        }
        out
    };
    let (old_code, new_code) = (counts(old_text), counts(text));
    let still = |code: &String| {
        old_code
            .get(code)
            .is_some_and(|n| new_code.get(code) == Some(n))
    };
    let mut left: Vec<Entry> = beyond(&then_read, &now_read)
        .into_iter()
        .filter(still)
        .filter_map(|code| Some(Entry::code(path, line_of(text, &code)?, code)))
        .collect();
    let mut entered: Vec<Entry> = beyond(&now_read, &then_read)
        .into_iter()
        .filter(still)
        .filter_map(|code| Some(Entry::code(path, line_of(text, &code)?, code)))
        .collect();
    let bodies = |side: &SpanSide| -> BTreeMap<(String, String), usize> {
        side.callees
            .iter()
            .map(|(name, path, at, _)| ((path.clone(), name.clone()), *at))
            .collect()
    };
    let (then_bodies, now_bodies) = (bodies(&then), bodies(&now));
    for ((callee_path, name), at) in &then_bodies {
        if !now_bodies.contains_key(&(callee_path.clone(), name.clone()))
            && !new.follow.declarations_of(name).is_empty()
        {
            left.push(Entry::words(
                callee_path,
                *at,
                format!("the body of `{name}`"),
            ));
        }
    }
    for ((callee_path, name), at) in &now_bodies {
        if !then_bodies.contains_key(&(callee_path.clone(), name.clone()))
            && !old.follow.declarations_of(name).is_empty()
        {
            entered.push(Entry::words(
                callee_path,
                *at,
                format!("the body of `{name}`"),
            ));
        }
    }
    // § b97mwqfe3.e@7tz8y
    let cut = markers
        .iter()
        .filter(|m| m.addr.digest.is_some() && punch.contains(&(m.start, m.end)))
        .filter_map(|m| {
            let (first, last) = (byte_line(text, m.start), byte_line(text, m.end - 1));
            let n = left
                .iter()
                .filter(|entry| entry.code && (first..=last).contains(&entry.line))
                .count();
            let address = crate::marker::MarkerAddr {
                digest: None,
                ..m.addr.clone()
            };
            (n > 0).then(|| {
                Entry::words(
                    path,
                    m.line,
                    format!(
                        "§ {} now cuts {n} line(s) out of its span",
                        address.display()
                    ),
                )
            })
        })
        .collect();
    out.cut = Listed::of(cut);
    // § end b97mwqfe3.e
    out.left = Listed::of(left);
    out.entered = Listed::of(entered);
    // § end b97mwqfe3.a
    // § b97mwqfe3.d@refy3
    let callee_paths: BTreeSet<&str> = then
        .callees
        .iter()
        .chain(&now.callees)
        .map(|c| c.1.as_str())
        .filter(|read| *read != path && *read != old_path)
        .collect();
    // A file one side lacks, moved or deleted, moved what the pin reads.
    let same_code = unannotated(old_text).eq(unannotated(text))
        && callee_paths.into_iter().all(|read| {
            let path = Path::new(read);
            old.files
                .get(path)
                .zip(new.files.get(path))
                .is_some_and(|(a, b)| unannotated(&a.text).eq(unannotated(&b.text)))
        });
    out.annotations = same_code
        && then.binding == now.binding
        && !matches!(change.why.as_deref(), Some(UNSHOWN_MOVE | RED_AT_BASE));
    // § end b97mwqfe3.d
    Ok(Some(out))
}

/// What the review shows under each new or moved pin, by its file and its line on the compared
/// side.
pub(super) type Placements = BTreeMap<(String, usize), Placement>;

/// A pin only annotation lines moved, with what the placement item lists under it.
pub(super) type Placed = (Change, Placement);

/// The changes of one project with the pins that moved only through annotation lines taken out,
/// what the review shows under each other new or moved pin, and those pins, each with its
/// lists, every path of the lists read from the workspace root through `shown`.
pub(super) fn sort(
    changes: Vec<Change>,
    files: &FileMap,
    old: &Side,
    new: &Side,
    shown: &str,
) -> Result<(Vec<Change>, Placements, Vec<Placed>)> {
    // § b97mwqfe3.d@7end5
    // A pin whose law or clause text changed too is read with that text, under its law.
    let worded: BTreeSet<String> = changes
        .iter()
        .filter(|c| !c.is_marker())
        .map(|c| c.address.clone())
        .collect();
    let worded = |address: &str| {
        worded.contains(address) || worded.contains(&super::split_address(address).0)
    };
    let mut kept = Vec::new();
    let mut placements = Placements::new();
    let mut placed = Vec::new();
    for change in changes {
        let Some(placement) = placement_of(&change, files, old, new)? else {
            kept.push(change);
            continue;
        };
        let placement = placement.prefixed(shown);
        if placement.annotations && !worded(&change.address) {
            placed.push((change, placement));
            continue;
        }
        if let (Some(path), Some(line)) = (change.new_path.clone(), change.lines[1]) {
            placements.insert((path, line), placement);
        }
        kept.push(change);
    }
    // § end b97mwqfe3.d
    Ok((kept, placements, placed))
}
