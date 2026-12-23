//! The changes of a comparison that no marker covers and no pin reads: what a reviewer judges
//! for a rule that lacks a law or a marker.

use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::{path_of, FileMap, Side};
use crate::parse::Scan;
use crate::{fallback, git, span, span_lang};

/// One line range of a hunk: its first line and how many lines it holds.
type Range = (usize, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Hunk {
    pub(super) old: Range,
    pub(super) new: Range,
    /// Each removed line `-`, then each added line `+`, as git writes them.
    pub(super) lines: Vec<String>,
}

impl Hunk {
    fn of(hunk: &git::Hunk) -> Self {
        let [old, new] = hunk.ranges;
        let lines = hunk.lines.iter().map(|line| line.to_string()).collect();
        Self { old, new, lines }
    }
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
    // § gtp41g8tf@9g8yz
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
        // § gtp41g8tf.b@3mvd5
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
    let sides = super::Sides::read(root, base)?;
    let args = sides.args(root, base)?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let patch = git::patch(&sides.top, &args)?;
    let files = git::files(&patch)?.into_iter();
    Ok(files
        .filter_map(|file| {
            let path = |side: usize| {
                let path = sides.inner(side, file.paths[side].as_ref()?)?;
                Some(path_of(&path))
            };
            let (old_path, new_path) = (path(0), path(1));
            // Git reads as binary what holds a NUL, which no reviewer reads as lines.
            let binary = file.lines().any(|(_, _, line)| line.contains('\0'));
            let hunks = file.hunks.iter().filter(|_| !binary);
            Some(FileHunks {
                path: new_path.clone().or(old_path.clone())?,
                old_path,
                new_path,
                binary,
                hunks: hunks.map(Hunk::of).collect(),
            })
        })
        .collect())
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
    // § gtp41g8tf.a@s6w0r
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
            let markers = file.span_markers();
            let mut read: Vec<(usize, usize)> = Vec::new();
            for marker in &markers {
                read.push((marker.start, marker.end));
                let punch = span::punch_of(&markers, marker.line);
                let around = file.pin_reads(marker.start, marker.end, &punch);
                read.extend(around.into_iter().map(|(_, bytes)| bytes));
            }
            lines.extend(read.into_iter().flat_map(lines_of(text)));
        }
    }
    let Some(sides) = sides else {
        return out;
    };
    for (at, side) in sides.iter().enumerate() {
        let shown = |path: &Path| {
            let path = path_of(path);
            let path = renamed.get(&path).cloned().unwrap_or(path);
            files.contains_key(&path).then_some(path)
        };
        let file_at = |path: &Path| side.files.get(path).filter(|_| shown(path).is_some());
        for (rel, read) in side.follow.all_reads(side.files.values(), &file_at) {
            let Some((file, path)) = file_at(rel).zip(shown(rel)) else {
                continue;
            };
            let lines = out[at].entry(path).or_default();
            lines.extend(read.into_iter().flat_map(lines_of(&file.text)));
        }
    }
    out
}

/// The 1-based lines of `text` a range of its bytes stands on.
fn lines_of(text: &str) -> impl Fn((usize, usize)) -> std::ops::RangeInclusive<usize> {
    let breaks: Vec<usize> = text.match_indices('\n').map(|(at, _)| at).collect();
    let line = move |at: usize| breaks.partition_point(|&b| b < at) + 1;
    move |(start, end)| line(start)..=line(end.saturating_sub(1).max(start))
}

#[cfg(test)]
mod tests {
    use super::*;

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
