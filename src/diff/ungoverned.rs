//! The changes of a comparison that no marker covers and no pin reads: what a reviewer judges
//! for a rule that lacks a law or a marker.

use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::{byte_line, path_of, FileMap, Side};
use crate::parse::Scan;
use crate::{fallback, span, span_lang};

/// One line range of a hunk: its first line and how many lines it holds.
type Range = (usize, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Hunk {
    pub(super) old: Range,
    pub(super) new: Range,
    /// Each removed line `-`, then each added line `+`, as git writes them.
    pub(super) lines: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct FileHunks {
    /// The path on the compared side, or on the comparison side for a deleted file.
    pub(super) path: String,
    pub(super) old_path: Option<String>,
    pub(super) new_path: Option<String>,
    pub(super) binary: bool,
    pub(super) hunks: Vec<Hunk>,
}

impl FileHunks {
    pub(super) fn added(&self) -> usize {
        self.hunks.iter().map(|h| h.new.1).sum()
    }

    pub(super) fn removed(&self) -> usize {
        self.hunks.iter().map(|h| h.old.1).sum()
    }

    pub(super) fn counts(&self) -> String {
        match self.binary {
            true => "binary".to_string(),
            false => format!("+{} -{}", self.added(), self.removed()),
        }
    }

    /// The file's hunks as a git patch, none for a binary file.
    pub(super) fn patch(&self) -> String {
        if self.hunks.is_empty() {
            return String::new();
        }
        let side = |path: &Option<String>, prefix: &str| {
            path.as_ref()
                .map_or("/dev/null".to_string(), |p| format!("{prefix}{p}"))
        };
        let old = self.old_path.as_deref().unwrap_or(&self.path);
        let new = self.new_path.as_deref().unwrap_or(&self.path);
        let mut out = format!(
            "diff --git a/{old} b/{new}\n--- {}\n+++ {}\n",
            side(&self.old_path, "a/"),
            side(&self.new_path, "b/")
        );
        for hunk in &self.hunks {
            out.push_str(&format!(
                "@@ -{},{} +{},{} @@\n",
                hunk.old.0, hunk.old.1, hunk.new.0, hunk.new.1
            ));
            for line in &hunk.lines {
                out.push_str(line);
                out.push('\n');
            }
        }
        out
    }
}

/// The lines of each file, by its path on the compared side, that a marker covers or a pin
/// reads, on each side.
pub(super) type Lines = BTreeMap<String, BTreeSet<usize>>;

/// Each hunk of the files `keep` holds that changed against `base` and that touches no line of
/// `governed`, file by file.
pub(super) fn ungoverned(
    root: &Path,
    base: &str,
    keep: impl Fn(&FileHunks) -> bool,
    governed: &[Lines; 2],
    texts: &FileMap,
    sides: Option<&[Side; 2]>,
) -> Result<Vec<FileHunks>> {
    // § gtp41g8tf@162qg
    let files = git_hunks(root, base)?;
    // § gtp41g8tf.b@9mg0k
    let rows = test_rows(texts, sides);
    // § end gtp41g8tf.b
    let mut out = Vec::new();
    for mut file in files.into_iter().filter(|file| keep(file)) {
        let empty = file.hunks.is_empty();
        let reads = sides_read(&file, texts, &rows);
        drop_governed(&mut file, governed, &reads);
        let created_or_gone = file.old_path.is_none() || file.new_path.is_none();
        if !file.hunks.is_empty() || file.binary || (empty && created_or_gone) {
            out.push(file);
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// What each line of one side of a file reads, by 1-based line: its code once comments go and
/// whitespace runs between tokens collapse, its indentation kept, `None` where that cannot be
/// shown, and whether Rust code compiled only for tests holds it.
#[derive(Default)]
struct Read {
    code: Vec<Option<String>>,
    tests: BTreeSet<usize>,
}

impl Read {
    /// `tests` the 0-based inclusive rows of the side's test code.
    fn of(rel: &Path, text: &str, tests: &[(usize, usize)]) -> Self {
        // § gtp41g8tf.b@t9h0p
        let file = span::CodeFile::new(rel.to_path_buf(), text.to_string());
        let tests = tests
            .iter()
            .flat_map(|&(first, last)| first + 1..=last + 1)
            .collect();
        let lines: Vec<(usize, &str)> = text
            .split_inclusive('\n')
            .scan(0, |at, line| {
                let start = *at;
                *at += line.len();
                Some((start, line))
            })
            .collect();
        // Whitespace inside a literal of a tested grammar is a byte of the program; with no
        // tested grammar its runs collapse too, as the fallback hashes them.
        let within = |ranges: &[(usize, usize)], at: usize| {
            ranges.iter().any(|&(start, end)| start <= at && at < end)
        };
        let mut field_text = Vec::new();
        let (comments, literals) = match (file.lang, file.tree()) {
            (Some(lang), Some(tree)) => {
                let mut comments = span_lang::comment_ranges(lang, tree);
                if lang.id == "html" {
                    // silcrow:follow
                    field_text = span_lang::textarea_ranges(text, tree);
                    comments.retain(|&(start, _)| !within(&field_text, start));
                }
                (comments, span_lang::literal_ranges(lang, tree))
            }
            (Some(_), None) => {
                return Self {
                    code: vec![None; lines.len()],
                    tests,
                }
            }
            (None, _) => {
                let ext = rel.extension().and_then(|e| e.to_str()).unwrap_or("?");
                (fallback::comment_ranges(ext, text), Vec::new())
            }
        };
        let code = lines
            .iter()
            .map(|&(start, line)| {
                if line.trim().is_empty() {
                    let literal = !within(&comments, start)
                        && file.lang.zip(file.tree()).is_some_and(|(lang, tree)| {
                            // silcrow:follow
                            span_lang::literal_whitespace(lang, text, tree, start)
                        });
                    return (!literal).then(String::new);
                }
                let end = start + line.len();
                // A literal that spans a line break reads its break: no line of it compares alone.
                let broken = literals
                    .iter()
                    .any(|&(from, to)| from < end && start < to && text[from..to].contains('\n'));
                if broken {
                    return None;
                }
                let mut out = String::new();
                for (rel, ch) in line.char_indices() {
                    let at = start + rel;
                    if within(&comments, at) {
                        continue;
                    }
                    if ch.is_whitespace() && !within(&literals, at) && !within(&field_text, at) {
                        if !out.ends_with(' ') {
                            out.push(' ');
                        }
                    } else {
                        out.push(ch);
                    }
                }
                // Indentation is syntax in Python and YAML, so it stays as written.
                // Keep spaces at the end of field text even when a real comment follows it.
                if within(&field_text, end - 1) {
                    return Some(out.trim_end_matches(['\r', '\n']).to_string());
                }
                let code = out.trim();
                let lead = &line[..line.len() - line.trim_start().len()];
                Some(match code.is_empty() {
                    true => String::new(),
                    false => format!("{lead}{code}"),
                })
            })
            .collect();
        // § end gtp41g8tf.b
        Self { code, tests }
    }

    /// The code of the 1-based lines `first..first + count` that hold some, or `None` when
    /// a line of them cannot be read so.
    fn code(&self, (first, count): Range) -> Option<Vec<&str>> {
        let mut out = Vec::new();
        for line in first..first + count {
            let code = self.code.get(line.checked_sub(1)?)?.as_deref()?;
            if !code.is_empty() {
                out.push(code);
            }
        }
        Some(out)
    }
}

/// The 0-based inclusive rows of Rust code compiled only for tests of each side, by path: read
/// over every file of the side when the diff read them, so a `mod` item of an untouched file
/// still makes test code of the file it loads, and over the touched files otherwise.
type TestRows = [BTreeMap<PathBuf, Vec<(usize, usize)>>; 2];

fn test_rows(texts: &FileMap, sides: Option<&[Side; 2]>) -> TestRows {
    // § gtp41g8tf.b@qbed6
    match sides {
        Some(sides) => sides
            .each_ref()
            .map(|side| span::test_rows_of(&side.files.values().collect::<Vec<_>>())),
        None => [0, 1].map(|at| {
            let files: Vec<span::CodeFile> = texts
                .iter()
                .filter_map(|(path, texts)| {
                    let text = [&texts.0, &texts.1][at].as_ref()?;
                    Some(span::CodeFile::new(PathBuf::from(path), text.clone()))
                })
                .collect();
            span::test_rows(&files)
        }),
    }
}

/// What each side of `file` reads, from the texts the comparison holds; a side it does not hold
/// reads as nothing.
fn sides_read(file: &FileHunks, files: &FileMap, rows: &TestRows) -> [Read; 2] {
    let Some((old, new)) = files.get(&file.path) else {
        return Default::default();
    };
    let paths = [&file.old_path, &file.new_path];
    let mut out: [Read; 2] = Default::default();
    for (side, text) in [old, new].into_iter().enumerate() {
        if let (Some(path), Some(text)) = (paths[side], text) {
            // The comparison point is read under the path the compared side gives the file.
            let tests = [Path::new(&file.path), Path::new(path)]
                .iter()
                .find_map(|p| rows[side].get(*p))
                .map_or(&[][..], Vec::as_slice);
            out[side] = Read::of(Path::new(path), text, tests);
        }
    }
    out
}

/// Whether the two sides of `hunk` read alike, each side whole known to `reads`.
fn alike(hunk: &Hunk, reads: &[Read; 2]) -> bool {
    // § gtp41g8tf.b@83w32
    fn side(read: &Read, range: Range) -> Option<Vec<&str>> {
        match range.1 {
            0 => Some(Vec::new()),
            _ => read.code(range),
        }
    }
    match (side(&reads[0], hunk.old), side(&reads[1], hunk.new)) {
        (Some(old), Some(new)) => old == new,
        _ => false,
    }
}

/// Keep of each hunk of `file` only its lines that carry code or data, that no governed line of
/// their side holds and that lie outside test code, each run of them a hunk of its own, and of
/// those runs the ones whose two sides read otherwise.
fn drop_governed(file: &mut FileHunks, governed: &[Lines; 2], reads: &[Read; 2]) {
    // § gtp41g8tf@aa71x
    let empty = BTreeSet::new();
    let old_lines = governed[0].get(&file.path).unwrap_or(&empty);
    let new_lines = governed[1].get(&file.path).unwrap_or(&empty);
    let mut kept = Vec::new();
    for hunk in &file.hunks {
        let (mut old, mut new) = (hunk.old.0, hunk.new.0);
        // A side with no line names the line before the change, as git writes it.
        if hunk.old.1 == 0 {
            old += 1;
        }
        if hunk.new.1 == 0 {
            new += 1;
        }
        let mut run: Option<Hunk> = None;
        for line in &hunk.lines {
            let removed = line.starts_with('-');
            let (read, lines, number) = if removed {
                (&reads[0], old_lines, old)
            } else {
                (&reads[1], new_lines, new)
            };
            // A blank line can be data inside a multiline literal or an unreadable file.
            let blank =
                line[1..].trim().is_empty() && !matches!(read.code.get(number - 1), Some(None));
            let governs = blank || lines.contains(&number) || read.tests.contains(&number);
            if governs {
                kept.extend(run.take());
            } else {
                let at = run.get_or_insert_with(|| Hunk {
                    old: (old - 1, 0),
                    new: (new - 1, 0),
                    lines: Vec::new(),
                });
                let side = if removed { &mut at.old } else { &mut at.new };
                if side.1 == 0 {
                    side.0 = if removed { old } else { new };
                }
                side.1 += 1;
                at.lines.push(line.clone());
            }
            if removed {
                old += 1;
            } else {
                new += 1;
            }
        }
        kept.extend(run);
    }
    kept.retain(|hunk| !alike(hunk, reads));
    file.hunks = kept;
}

/// The hunks git reads between `base` and the compared side, with no context line.
fn git_hunks(root: &Path, base: &str) -> Result<Vec<FileHunks>> {
    let moved = super::ProjectMove::read(root, base)?;
    let mut args = vec![
        "-c",
        "core.quotepath=off",
        "diff",
        "-U0",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--find-renames",
        "--diff-filter=ACDMR",
    ];
    let ends = super::compared(root, base)?;
    args.extend(ends.iter().map(String::as_str));
    // A project the point held elsewhere is read from the repository root over both of its
    // directories, so its files pair across the move.
    match &moved {
        None => args.push("--relative"),
        Some(moved) => args.extend(["--", moved.was.as_str(), moved.now.as_str()]),
    }
    let dir = moved.as_ref().map_or(root, |moved| moved.top.as_path());
    let out = crate::git::git(dir)
        .args(&args)
        .output()
        .with_context(|| format!("git {}", args.join(" ")))?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let mut files = parse_hunks(&String::from_utf8_lossy(&out.stdout))?;
    if let Some(moved) = &moved {
        let rel = |path: &PathBuf| path.to_string_lossy().into_owned();
        for file in &mut files {
            file.old_path = file
                .old_path
                .as_deref()
                .and_then(|p| moved.at_point(p))
                .map(|p| rel(&p));
            file.new_path = file
                .new_path
                .as_deref()
                .and_then(|p| moved.in_tree(p))
                .map(|p| rel(&p));
            if let Some(path) = file.new_path.as_ref().or(file.old_path.as_ref()) {
                file.path = path.clone();
            }
        }
    }
    Ok(files)
}

/// The files and hunks of a `git diff -U0` patch.
fn parse_hunks(patch: &str) -> Result<Vec<FileHunks>> {
    let unquote = |path: &str| path.trim_matches('"').to_string();
    // Git ends a `---` or `+++` header with a tab when its path holds a space; a path that
    // itself holds a tab is quoted.
    let named = |line: &str, prefix: &str| match line.strip_suffix('\t').unwrap_or(line) {
        "/dev/null" => None,
        path => {
            let path = unquote(path);
            Some(path.strip_prefix(prefix).unwrap_or(&path).to_string())
        }
    };
    let mut out: Vec<FileHunks> = Vec::new();
    let mut in_hunk = false;
    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let (old, new) = rest
                .split_once(" b/")
                .map(|(old, new)| {
                    (
                        {
                            let old = unquote(old);
                            old.strip_prefix("a/").unwrap_or(&old).to_string()
                        },
                        unquote(new),
                    )
                })
                .unwrap_or_else(|| (rest.to_string(), rest.to_string()));
            out.push(FileHunks {
                path: new.clone(),
                old_path: Some(old),
                new_path: Some(new),
                ..FileHunks::default()
            });
            in_hunk = false;
            continue;
        }
        let Some(file) = out.last_mut() else {
            continue;
        };
        if let Some(range) = line.strip_prefix("@@ ") {
            file.hunks.push(
                parse_range(range).with_context(|| format!("git diff: malformed hunk {line:?}"))?,
            );
            in_hunk = true;
            continue;
        }
        if in_hunk {
            if line.starts_with('+') || line.starts_with('-') {
                if let Some(hunk) = file.hunks.last_mut() {
                    hunk.lines.push(line.to_string());
                }
            }
            continue;
        }
        if let Some(path) = line.strip_prefix("--- ") {
            file.old_path = named(path, "a/");
        } else if let Some(path) = line.strip_prefix("+++ ") {
            file.new_path = named(path, "b/");
        } else if let Some(path) = line.strip_prefix("rename from ") {
            file.old_path = Some(unquote(path));
        } else if let Some(path) = line.strip_prefix("rename to ") {
            file.new_path = Some(unquote(path));
        } else if line.starts_with("new file mode") {
            file.old_path = None;
        } else if line.starts_with("deleted file mode") {
            file.new_path = None;
        } else if line.starts_with("Binary files ") {
            file.binary = true;
        }
        if let Some(path) = file.new_path.as_ref().or(file.old_path.as_ref()) {
            file.path = path.clone();
        }
    }
    Ok(out)
}

/// `-a[,b] +c[,d] @@...` as its two ranges, a missing count reading 1.
fn parse_range(range: &str) -> Option<Hunk> {
    let mut fields = range.split_whitespace();
    let side = |field: Option<&str>, sign: char| -> Option<Range> {
        let field = field?.strip_prefix(sign)?;
        let (start, len) = field.split_once(',').unwrap_or((field, "1"));
        Some((start.parse().ok()?, len.parse().ok()?))
    };
    let old = side(fields.next(), '-')?;
    let new = side(fields.next(), '+')?;
    Some(Hunk {
        old,
        new,
        lines: Vec::new(),
    })
}

/// The lines of each decision note a law, a clause or a cite of a side stands on, a note
/// renamed since keyed by its path on the compared side.
pub(super) fn note_lines(scan: &Scan, renamed: &BTreeMap<String, String>) -> Lines {
    // § gtp41g8tf.a@agz26
    let key = |path: &Path| {
        let path = path_of(path);
        renamed.get(&path).cloned().unwrap_or(path)
    };
    let mut out = Lines::new();
    for law in &scan.laws {
        let end = law
            .clauses
            .iter()
            .map(|clause| clause.end)
            .chain([law.end])
            .max()
            .unwrap_or(law.loc.line);
        out.entry(key(&law.loc.path))
            .or_default()
            .extend(law.loc.line..=end.max(law.loc.line));
    }
    for pointer in &scan.pointers {
        out.entry(key(&pointer.loc.path))
            .or_default()
            .insert(pointer.loc.line);
    }
    out
}

/// The lines of each file of `files` that a marker covers or a pin reads, on each side: every
/// marker line and span, the code before each span that its pin reads, and each body that a
/// pin of the project follows, through `sides` when the diff weighed its pins.
pub(super) fn governed(
    files: &FileMap,
    sides: Option<&[Side; 2]>,
    notes: [Lines; 2],
    renamed: &BTreeMap<String, String>,
) -> [Lines; 2] {
    // § gtp41g8tf.a@ybacw
    let mut out = notes;
    for (path, texts) in files {
        for (side, text) in [&texts.0, &texts.1].into_iter().enumerate() {
            let Some(text) = text else {
                continue;
            };
            let lines = out[side].entry(path.clone()).or_default();
            let rel = PathBuf::from(path);
            for row in span::marker_rows(&rel, text, None) {
                lines.insert(row.idx + 1);
            }
            let file = span::CodeFile::new(rel, text.clone());
            for marker in file.span_markers() {
                lines.extend(byte_lines(text, marker.start, marker.end));
                for (from, to, _) in file.prefix(marker.start, marker.end) {
                    lines.extend(byte_lines(text, from, to));
                }
                for (from, to, punch) in file.above(marker.start, marker.end) {
                    let mut at = from;
                    for (hole, past) in punch.into_iter().chain([(to, to)]) {
                        let kept = &text[at..hole.max(at)];
                        let lead = kept.len() - kept.trim_start().len();
                        if !kept.trim().is_empty() {
                            lines.extend(byte_lines(text, at + lead, at + kept.trim_end().len()));
                        }
                        at = at.max(past);
                    }
                }
            }
        }
    }
    let Some(sides) = sides else {
        return out;
    };
    for (at, side) in sides.iter().enumerate() {
        for (rel, file) in &side.files {
            let Some(markers) = side.markers.get(rel) else {
                continue;
            };
            for marker in markers {
                let punch = span::punch_of(markers, marker.line);
                let prefix = file.prefix(marker.start, marker.end);
                let callees =
                    side.follow
                        .followed_callees(rel, marker.start, marker.end, &punch, &prefix);
                for callee in callees {
                    let path = path_of(&callee.path);
                    let path = renamed.get(&path).cloned().unwrap_or(path);
                    let Some(text) = side.files.get(&callee.path).map(|f| f.text.as_str()) else {
                        continue;
                    };
                    if files.contains_key(&path) {
                        out[at].entry(path).or_default().extend(byte_lines(
                            text,
                            callee.start,
                            callee.end,
                        ));
                    }
                }
            }
        }
    }
    out
}

/// The 1-based lines the bytes `start..end` of `text` stand on.
fn byte_lines(text: &str, start: usize, end: usize) -> std::ops::RangeInclusive<usize> {
    byte_line(text, start)..=byte_line(text, end.saturating_sub(1).max(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_reads_as_its_files_and_hunks() {
        let patch = "diff --git a/src/a.ts b/src/a.ts\nindex 1..2 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -2 +2 @@ fn\n-  return a;\n+  return b;\n@@ -9,0 +10,2 @@\n+--- not a header\n+x\ndiff --git a/old.md b/new.md\nsimilarity index 100%\nrename from old.md\nrename to new.md\ndiff --git a/gone.rs b/gone.rs\ndeleted file mode 100644\n--- a/gone.rs\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b\ndiff --git a/i.png b/i.png\nBinary files a/i.png and b/i.png differ\n";
        let files = parse_hunks(patch).unwrap();
        assert_eq!(files.len(), 4, "{files:?}");
        assert_eq!(files[0].hunks.len(), 2);
        assert_eq!(files[0].hunks[0].old, (2, 1));
        assert_eq!(files[0].hunks[1].new, (10, 2));
        assert_eq!(files[0].hunks[1].lines, ["+--- not a header", "+x"]);
        assert_eq!(files[0].counts(), "+3 -1");
        assert_eq!(
            (files[1].old_path.as_deref(), files[1].path.as_str()),
            (Some("old.md"), "new.md")
        );
        assert_eq!(
            (files[2].new_path.as_deref(), files[2].path.as_str()),
            (None, "gone.rs")
        );
        assert!(files[2]
            .patch()
            .contains("+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b\n"));
        assert!(files[3].binary);
        assert_eq!(files[3].counts(), "binary");
    }

    /// gtp41g8tf.b: git writes one `a/` or `b/` before a path, so a top-level `a/` or `b/`
    /// directory stays in the path.
    #[test]
    fn a_path_under_a_top_level_a_or_b_keeps_its_directory() {
        let patch = "diff --git a/a/f.rs b/a/f.rs\n--- a/a/f.rs\n+++ b/a/f.rs\n@@ -1 +1 @@\n-1\n+2\ndiff --git a/b/f.rs b/b/f.rs\n--- a/b/f.rs\n+++ b/b/f.rs\n@@ -1 +1 @@\n-1\n+2\n";
        let files = parse_hunks(patch).unwrap();
        let paths: Vec<_> = files
            .iter()
            .map(|f| (f.old_path.as_deref(), f.path.as_str()))
            .collect();
        assert_eq!(
            paths,
            [(Some("a/f.rs"), "a/f.rs"), (Some("b/f.rs"), "b/f.rs")]
        );
    }

    #[test]
    fn a_blank_line_of_layout_splits_a_run_under_no_law() {
        let mut file = FileHunks {
            path: "src/a.rs".into(),
            old_path: Some("src/a.rs".into()),
            new_path: Some("src/a.rs".into()),
            binary: false,
            hunks: vec![
                Hunk {
                    old: (3, 1),
                    new: (3, 2),
                    lines: vec!["-".into(), "+".into(), "+   \t".into()],
                },
                Hunk {
                    old: (9, 0),
                    new: (10, 3),
                    lines: vec!["+x".into(), "+  ".into(), "+y".into()],
                },
            ],
        };
        drop_governed(
            &mut file,
            &[Lines::new(), Lines::new()],
            &Default::default(),
        );
        let lines: Vec<&[String]> = file.hunks.iter().map(|h| h.lines.as_slice()).collect();
        assert_eq!(lines, [&["+x".to_string()][..], &["+y".to_string()][..]]);
    }

    #[test]
    fn a_line_a_governed_line_of_its_side_holds_leaves_its_hunk() {
        let file = FileHunks {
            path: "src/a.rs".into(),
            old_path: Some("src/a.rs".into()),
            new_path: Some("src/a.rs".into()),
            binary: false,
            hunks: vec![
                Hunk {
                    old: (2, 1),
                    new: (2, 1),
                    lines: vec!["-a".into(), "+b".into()],
                },
                Hunk {
                    old: (5, 0),
                    new: (6, 1),
                    lines: vec!["+c".into()],
                },
                Hunk {
                    old: (9, 1),
                    new: (9, 0),
                    lines: vec!["-d".into()],
                },
            ],
        };
        let lines =
            |at: &[usize]| Lines::from([("src/a.rs".to_string(), at.iter().copied().collect())]);
        let keep = |governed: [Lines; 2]| {
            let mut kept = file.clone();
            drop_governed(&mut kept, &governed, &Default::default());
            kept.hunks
                .iter()
                .map(|h| h.lines[0].clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(keep([lines(&[9]), lines(&[6])]), ["-a"]);
        assert_eq!(keep([lines(&[2]), lines(&[])]), ["+b", "+c", "-d"]);
        assert_eq!(keep([lines(&[5]), lines(&[5, 7])]), ["-a", "+c", "-d"]);
        let mut mixed = FileHunks {
            hunks: vec![Hunk {
                old: (4, 0),
                new: (5, 3),
                lines: vec!["+x".into(), "+y".into(), "+z".into()],
            }],
            ..file.clone()
        };
        drop_governed(
            &mut mixed,
            &[Lines::new(), lines(&[6])],
            &Default::default(),
        );
        let runs: Vec<(Range, Range, usize)> = mixed
            .hunks
            .iter()
            .map(|h| (h.old, h.new, h.lines.len()))
            .collect();
        assert_eq!(runs, [((4, 0), (5, 1), 1), ((4, 0), (7, 1), 1)]);
    }
}
