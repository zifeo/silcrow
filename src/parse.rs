use anyhow::{Context, Result};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::hash;
use crate::marker;
use crate::walk;

pub use crate::model::{
    Adoption, Clause, FormError, Law, Location, Pointer, PointerKind, Scan, Target,
};

use crate::marker::{DIGEST, ID, PROJECTPATH};

/// `§ <projectpath>:<id>[.<letter>]`: a reference into a project, never a declaration.
static QUALIFIED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"§\s*({PROJECTPATH}):({ID})(?:\.([a-z]+))?\b")).expect("qualified regex")
});

static QUALIFIED_OPEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^\s*(?:\*\*)?\s*§\s*{PROJECTPATH}:{ID}")).expect("qualified open regex")
});

static ADOPT_RE: LazyLock<Regex> = LazyLock::new(|| {
    // § v8b14v6pn.a@fc47c
    Regex::new(&format!(
        r"^\s*\*\*§\s*({PROJECTPATH}):({ID})(?:\.([a-z]+))?\*\*\s*$"
    ))
    .expect("adopt regex")
});

static CITE_TEXT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^(?:§\s*)?({PROJECTPATH}):(.+)$")).expect("cite text regex")
});

static SIGN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"\(\s*§\s*<a\s+id="({ID})">{ID}</a>\s*\)|§\s*<a\s+id="({ID})">{ID}</a>|\(\s*§\s*({ID})\s*\)|§\s+({ID})\b"#
    ))
    .expect("marker regex")
});

static HEADING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.+?)\s*$").expect("heading regex"));

static MD_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[([^\]]*)\]\(((?:[^)\s]*\.md)?#[^)\s]*)\)").expect("md link regex")
});

static ANCHOR_RE: LazyLock<Regex> = LazyLock::new(|| {
    // § h36xkjqaa.b@vvezb
    Regex::new(&format!(r"#({ID})(?:\.([a-z]+))?(?:@{DIGEST})?\b")).expect("anchor regex")
});

static LETTER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\(([a-z]+)\)(?:\s+|$)").expect("letter token regex"));

static STRAY_LETTER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:(?:[-*+]|\d+[.)])\s*)?\(([a-z]+)\)(?:\s|$)").expect("stray letter regex")
});

static PROVISIONAL_DECLARE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"§\s*\+([a-z0-9-]+)").expect("provisional declare regex"));

static MENTION_RE: LazyLock<Regex> = LazyLock::new(|| {
    // § n71fgy5xw.b@0m86a
    Regex::new(&format!(r"§\s*({})(?:\.([a-z]+))?\b", marker::ID_READ)).expect("mention regex")
});

pub fn scan_root(root: &Path) -> Result<Scan> {
    // § q3ckz9sm8@w8b2c
    // § v28tpyq3p.a@cf54h
    let mut notes = Vec::new();
    for path in walk::decision_files(root)? {
        let text = crate::side::read_to_string(&path)
            .with_context(|| format!("read {}", path.display()))?;
        let rel = PathBuf::from(display_path(&path, root));
        notes.push((rel, text));
    }
    let mut scan = scan_notes(&notes);
    // § end v28tpyq3p.a
    // The code walk also holds the documentation, which the doc walk below reads with its
    // mentions: a Markdown file outside `docs` is read for its markers alone.
    let project = walk::Project::at(root)?;
    let code: Vec<PathBuf> = walk::code_files(root)?
        .into_iter()
        .filter(|path| !project.is_doc(path.strip_prefix(root).unwrap_or(path)))
        .collect();
    for found in crate::par::map(code, |_| 1, |path| file_markers(root, &path, false)) {
        scan.pointers.extend(found?.pointers);
    }
    // § xs2e8kj86.f@3n1jc
    let docs = walk::doc_files(root)?;
    scan.doc_files = docs
        .iter()
        .map(|path| PathBuf::from(display_path(path, root)))
        .collect();
    for found in crate::par::map(docs, |_| 1, |path| file_markers(root, &path, true)) {
        let found = found?;
        scan.pointers.extend(found.pointers);
        scan.mentions.extend(found.mentions);
        scan.struck_mentions.extend(found.struck_mentions);
    }
    // § end xs2e8kj86.f
    Ok(scan)
}

/// The markers of one file, and its mentions when `mentions`, read on any thread.
fn file_markers(root: &Path, path: &Path, mentions: bool) -> Result<Scan> {
    let text =
        crate::side::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let rel = PathBuf::from(display_path(path, root));
    let mut scan = Scan::default();
    extract_markers(&rel, &text, &mut scan);
    // § mwneg21bd.d@b84gv
    if mentions {
        extract_mentions(&rel, &text, &mut scan);
        extract_doc_cites(&rel, &text, &mut scan);
    }
    // § end mwneg21bd.d
    Ok(scan)
}

/// The cite links of a documentation file: a link whose text is the id it targets, so a heading
/// anchor that happens to read like an id is not a cite.
fn extract_doc_cites(path: &Path, text: &str, scan: &mut Scan) {
    // § nth5nbchz.a@5fwpp
    let lines: Vec<&str> = text.lines().collect();
    let mut fence = fence_mask(&lines);
    mask_agents_block(path, text, &mut fence);
    for (idx, line) in lines.iter().enumerate() {
        if fence[idx] || !line.contains('#') {
            continue;
        }
        for caps in MD_LINK_RE.captures_iter(&mask_inline_code(line)) {
            let Some((project, id, letter)) = cite_target(&caps[1], &caps[2]) else {
                continue;
            };
            let label = caps[1].trim().trim_start_matches('§').trim_start();
            let label = match CITE_TEXT_RE.captures(label) {
                Some(named) if project.is_some() => named.get(2).map_or("", |m| m.as_str()),
                _ => label,
            };
            if !label.to_ascii_lowercase().starts_with(&id) {
                continue;
            }
            scan.pointers.push(Pointer {
                kind: PointerKind::Cite,
                project,
                name: id.clone(),
                target: pointer_target(id, letter),
                loc: Location {
                    path: path.to_path_buf(),
                    line: idx + 1,
                },
            });
        }
    }
}

pub fn scan_notes(notes: &[(PathBuf, String)]) -> Scan {
    // § v9apefaqs@t3sev
    let mut scan = Scan::default();
    for (rel, text) in notes {
        parse_note_text(rel, text, &mut scan);
    }
    lint_duplicate_ids(&mut scan);
    scan
}

pub fn scan_text(path: &Path, text: &str) -> Scan {
    let mut scan = Scan::default();
    parse_note_text(path, text, &mut scan);
    scan
}

pub fn parse_note_text(path: &Path, text: &str, scan: &mut Scan) {
    // § pxmeee9ra.c@ex1pt
    let raw: Vec<&str> = text.lines().collect();
    let fence = fence_mask(&raw);
    // The note is read with each draft `?` and each public `!` taken out, so a law reads, hashes
    // and mints as the same law written without them.
    let unmarked = |rows: &dyn Fn(usize) -> bool| {
        let mut marked: HashMap<usize, Marks> = HashMap::new();
        let plain: Vec<std::borrow::Cow<'_, str>> = raw
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let row = line.trim_start().starts_with('|');
                match unmark(line).filter(|_| !fence[i] && (!row || rows(i))) {
                    Some((plain, marks)) => {
                        marked.insert(i + 1, marks);
                        std::borrow::Cow::Owned(plain)
                    }
                    None => std::borrow::Cow::Borrowed(*line),
                }
            })
            .collect();
        (plain, marked)
    };
    let (mut plain, mut marked) = unmarked(&|_| true);
    // § pxmeee9ra.g@506xa
    // A row's `?` is a draft mark only in a table that letters its rows under a law, which
    // only the laws read without it show.
    let draft_rows = marked
        .keys()
        .any(|line| raw[line - 1].trim_start().starts_with('|'));
    if draft_rows {
        let lines: Vec<&str> = plain.iter().map(|line| line.as_ref()).collect();
        let mut laws = Scan::default();
        extract_laws(path, &lines, &fence, &mut laws);
        let rows: HashSet<usize> = laws
            .laws
            .iter()
            .flat_map(|law| &law.clauses)
            .map(|clause| clause.loc.line - 1)
            .collect();
        (plain, marked) = unmarked(&|i| rows.contains(&i));
    }
    // § end pxmeee9ra.g
    let lines: Vec<&str> = plain.iter().map(|line| line.as_ref()).collect();
    // § end pxmeee9ra.c
    extract_pointers(path, &lines, &fence, scan);
    let first = scan.laws.len();
    extract_laws(path, &lines, &fence, scan);
    // § pxmeee9ra.b@frve4
    let draft = |line: usize| marked.get(&line).is_some_and(|m| m.draft);
    for law in &mut scan.laws[first..] {
        law.draft = draft(law.loc.line);
        for clause in &mut law.clauses {
            clause.draft = law.draft || draft(clause.loc.line);
        }
    }
    // § end pxmeee9ra.b
    // § q3ckz9sm8.e@fct0e
    for law in &mut scan.laws[first..] {
        let marks = marked.get(&law.loc.line).copied().unwrap_or_default();
        law.public = marks.public;
        // § q3ckz9sm8.f@9jg3v
        if marks.misordered {
            scan.form_errors.push(FormError {
                loc: law.loc.clone(),
                message: format!(
                    "the head of § {} opens `§?!`: a draft public promise opens `§!?`, its `?` last as a clause writes `(a)?`. Run `silcrow fix`",
                    law.id
                ),
            });
        }
        // § end q3ckz9sm8.f
    }
    // § end q3ckz9sm8.e
    reject_leftovers(path, &lines, &fence, first, scan);
    reject_html_comments(path, &lines, &fence, scan);
}

/// A law head that opens `§` with its marks: `!` for a public promise, `?` for a draft, and
/// both for a draft public promise.
static HEAD_MARKS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s*(?:\*\*)?\s*)§(!\?|\?!|!|\?)").expect("head marks regex"));

/// A clause item, or a table row's first cell, whose letter token reads `(x)?` or `(+)?`.
static DRAFT_CLAUSE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*(?:- |\|\s*)\((?:[a-z]+|\+)\))\?(\s|$)").expect("draft clause regex")
});

/// The marks of a law head or a clause item: a draft `?`, a public `!`, and whether a head
/// writes them in the order `§?!`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Marks {
    pub draft: bool,
    pub public: bool,
    pub misordered: bool,
}

/// `line` without the marks of its law head or of its clause item, and those marks, or `None`
/// when it writes none: a `?` or a `!` anywhere else is text.
pub(crate) fn unmark(line: &str) -> Option<(String, Marks)> {
    // § pxmeee9ra.g@3d0cr
    if let Some(caps) = HEAD_MARKS_RE.captures(line) {
        let plain = format!("{}§{}", &caps[1], &line[caps.get(0)?.end()..]);
        let marks = Marks {
            draft: caps[2].contains('?'),
            public: caps[2].contains('!'),
            misordered: &caps[2] == "?!",
        };
        return (!declare_ids(&plain).is_empty()).then_some((plain, marks));
    }
    DRAFT_CLAUSE_RE.is_match(line).then(|| {
        let marks = Marks {
            draft: true,
            ..Marks::default()
        };
        (
            DRAFT_CLAUSE_RE.replace(line, "${1}${2}").into_owned(),
            marks,
        )
    })
}

/// `line`, a law head or a clause item written without marks, with `marks`, a head's in the
/// order `§!?`.
pub(crate) fn remark(line: &str, marks: Marks) -> String {
    // § pxmeee9ra.g@37rag
    if letter_token(line).is_some() || table_letter(line).is_some() || opens_plus(line) {
        return match marks.draft {
            true => line.replacen(')', ")?", 1),
            false => line.to_string(),
        };
    }
    if declare_ids(line).is_empty() {
        return line.to_string();
    }
    let sign = match (marks.public, marks.draft) {
        (true, true) => "§!?",
        (true, false) => "§!",
        (false, true) => "§?",
        (false, false) => return line.to_string(),
    };
    line.replacen('§', sign, 1)
}

/// A clause item or a table row's first cell that opens with the provisional letter `(+)`.
fn opens_plus(line: &str) -> bool {
    let t = line.trim_start();
    t.strip_prefix("- ")
        .or_else(|| t.strip_prefix('|').map(str::trim_start))
        .is_some_and(|rest| rest.starts_with("(+)"))
}

/// `line` without the `?` that makes its law head or its clause item a draft, its `!` kept, or
/// `None` when it writes no draft.
pub(crate) fn undraft(line: &str) -> Option<String> {
    let (plain, marks) = unmark(line)?;
    marks.draft.then(|| {
        remark(
            &plain,
            Marks {
                draft: false,
                ..marks
            },
        )
    })
}

/// `line`, a law head or a clause item written without a draft `?`, with it.
pub(crate) fn redraft(line: &str) -> String {
    let (plain, marks) = unmark(line).unwrap_or_else(|| (line.to_string(), Marks::default()));
    remark(
        &plain,
        Marks {
            draft: true,
            ..marks
        },
    )
}

/// `patch` with each head written as a plain `**§ `: adding or dropping a mark is no step of a
/// law's lineage.
pub(crate) fn plain_heads(patch: &str) -> String {
    static MARKED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\*\*§[!?]{1,2} ").expect("marked head regex"));
    MARKED.replace_all(patch, "**§ ").into_owned()
}

/// A decision note reads the same without the CLI, so it hides nothing in an HTML comment.
fn reject_html_comments(path: &Path, lines: &[&str], fence: &[bool], scan: &mut Scan) {
    // § jhee7aqvb.b@8kcet
    for (idx, line) in lines.iter().enumerate() {
        if fence[idx] || !mask_inline_code(line).contains("<!--") {
            continue;
        }
        scan.form_errors.push(FormError {
            loc: Location {
                path: path.to_path_buf(),
                line: idx + 1,
            },
            message: "an HTML comment in a decision note: a note carries none, so write it as prose or delete it".to_string(),
        });
    }
}

/// A struck clause, a tombstone or an alias anchor that no law of the note holds can only be
/// what a deletion left behind.
fn reject_leftovers(path: &Path, lines: &[&str], fence: &[bool], first: usize, scan: &mut Scan) {
    // § wt9yvd3gw.e@wkm1r
    let mut held = HashSet::new();
    for law in &scan.laws[first..] {
        held.extend(law.loc.line..=law.end);
        for al in &law.clauses {
            held.extend(al.loc.line..=al.end);
        }
    }
    let reported: HashSet<usize> = scan
        .form_errors
        .iter()
        .filter(|e| e.loc.path == path)
        .map(|e| e.loc.line)
        .collect();
    for (idx, line) in lines.iter().enumerate() {
        if fence[idx]
            || held.contains(&(idx + 1))
            || reported.contains(&(idx + 1))
            || !declare_ids(line).is_empty()
        {
            continue;
        }
        let item = letter_token(line);
        let retired = item
            .as_ref()
            .or(table_letter(line).as_ref())
            .is_some_and(|(_, rest)| is_struck(line) || is_tombstone(rest));
        let message = if retired {
            "a struck clause or a tombstone that no law holds: delete the leftover of the removed law"
        } else if !hash::aliases_in(line).is_empty() {
            "an alias anchor outside a law head: delete the leftover of the removed law"
        } else if item.is_some() {
            // § wqhsnrn8a.d@gztpx
            "a clause item that attaches to no law: no head opens its section above it. Move it under the head of its law, or drop its letter"
        } else {
            continue;
        };
        scan.form_errors.push(FormError {
            loc: Location {
                path: path.to_path_buf(),
                line: idx + 1,
            },
            message: message.to_string(),
        });
    }
}

/// The lines inside a code fence, fence lines included, as CommonMark reads a fence: a run of
/// at least three backticks or tildes opens it, a backtick fence with no backtick after its
/// run, and a run of the same character at least as long with only whitespace after closes it.
/// A fence that never closes runs to the end.
pub fn fence_mask(lines: &[&str]) -> Vec<bool> {
    // § xs2e8kj86.a@aq74x
    let mut out = vec![false; lines.len()];
    let mut open: Option<(char, usize)> = None;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let run = |c: char| trimmed.chars().take_while(|&x| x == c).count();
        match open {
            Some((c, n)) => {
                out[i] = true;
                let len = run(c);
                if len >= n && trimmed[len..].trim().is_empty() {
                    open = None;
                }
            }
            None => {
                let fence = ['`', '~'].into_iter().find_map(|c| {
                    let len = run(c);
                    let info = &trimmed[len.min(trimmed.len())..];
                    (len >= 3 && !(c == '`' && info.contains('`'))).then_some((c, len))
                });
                if fence.is_some() {
                    out[i] = true;
                    open = fence;
                }
            }
        }
    }
    out
}

fn extract_laws(path: &Path, lines: &[&str], fence: &[bool], scan: &mut Scan) {
    // § q3ckz9sm8.b@4aaam
    let bounds = section_bounds(lines.len(), &section_headings(lines, fence));
    for (start, end) in bounds {
        let mut marks = Vec::new();
        for i in start..end {
            if fence[i] {
                continue;
            }
            if adopt(path, lines, fence, i, scan) {
                continue;
            }
            reject_stray_sign(path, lines[i], i, scan);
            let ids = declare_ids(lines[i]);
            // § n71fgy5xw@fkkh3
            if ids.is_empty() && line_opens_with_sign(lines[i]) {
                scan.form_errors.push(FormError {
                    loc: Location {
                        path: path.to_path_buf(),
                        line: i + 1,
                    },
                    message: "§ opens this paragraph without a valid Crockford id".to_string(),
                });
            }
            // § end n71fgy5xw
            for id in ids {
                if !hash::is_provisional_id(&id) && !hash::is_crockford_id(&id) {
                    // § n71fgy5xw@khjz2
                    scan.form_errors.push(FormError {
                        loc: Location {
                            path: path.to_path_buf(),
                            line: i + 1,
                        },
                        message: format!("§ {id} is not a valid Crockford id"),
                    });
                    continue;
                }
                marks.push((i, id));
            }
        }
        for (carry_idx, id) in marks {
            match infer_law(
                path,
                lines,
                fence,
                carry_idx,
                &id,
                end,
                &mut scan.form_errors,
            ) {
                Ok(law) => {
                    lint_letter_order(&law, &mut scan.lints);
                    lint_letter_gap(&law, &mut scan.lints);
                    scan.laws.push(law);
                }
                Err(err) => scan.form_errors.push(err),
            }
        }
    }
}

/// A single letter written after a later one reads as an insertion that took a single letter,
/// where an insertion between two letters takes a compound. Moving the line changes no letter.
fn lint_letter_order(law: &Law, lints: &mut Vec<crate::model::Lint>) {
    // § wqhsnrn8a.b@mejde
    let mut last: Option<&str> = None;
    for clause in &law.clauses {
        let Some(letter) = clause.letter.as_deref().filter(|l| l.len() == 1) else {
            continue;
        };
        match last {
            Some(prev) if letter < prev => lints.push(crate::model::Lint {
                loc: clause.loc.clone(),
                message: format!(
                    "clause ({letter}) of § {} is written after ({prev}): an insertion between two letters takes a compound letter. Move it above ({prev}), or write it as a compound under the letter it narrows",
                    law.id
                ),
                gap: None,
            }),
            _ => last = Some(letter),
        }
    }
}

/// A clause line carries no id, so git cannot find a deleted letter the way it finds an id: the
/// tombstone is the only reservation `check` can read in the tree alone.
fn lint_letter_gap(law: &Law, lints: &mut Vec<crate::model::Lint>) {
    // § p3d0xmb3t.a@njy2c
    let singles: Vec<(char, &Clause)> = law
        .clauses
        .iter()
        .filter_map(|c| {
            let letter = c.letter.as_deref()?;
            let mut chars = letter.chars();
            let first = chars.next()?;
            chars.next().is_none().then_some((first, c))
        })
        .collect();
    let Some(&(last, clause)) = singles.iter().max_by_key(|(l, _)| *l) else {
        return;
    };
    for gap in ('a'..last).filter(|g| singles.iter().all(|(l, _)| l != g)) {
        lints.push(crate::model::Lint {
            loc: clause.loc.clone(),
            message: format!(
                "§ {} writes ({last}) and not ({gap}): a retired letter stays in the tree while its law does. Write ({gap}) back struck or as the tombstone `- ({gap}) **Retired.**`, so no clause takes it again",
                law.id
            ),
            gap: Some((law.id.clone(), gap.to_string())),
        });
    }
}

fn section_headings(lines: &[&str], fence: &[bool]) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if fence[i] {
            continue;
        }
        if let Some((level, _)) = parse_heading(line) {
            if level == 2 {
                out.push(i);
            }
        }
    }
    out
}

fn section_bounds(n: usize, headings: &[usize]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if headings.is_empty() {
        if n > 0 {
            out.push((0, n));
        }
        return out;
    }
    if headings[0] > 0 {
        out.push((0, headings[0]));
    }
    for (k, &idx) in headings.iter().enumerate() {
        let end = headings.get(k + 1).copied().unwrap_or(n);
        out.push((idx, end));
    }
    out
}

fn infer_law(
    path: &Path,
    lines: &[&str],
    fence: &[bool],
    carry_idx: usize,
    id: &str,
    section_end: usize,
    errors: &mut Vec<FormError>,
) -> Result<Law, FormError> {
    // § sh08cg85f.a@4yfm8
    let raw = lines[carry_idx];
    let loc_err = || Location {
        path: path.to_path_buf(),
        line: carry_idx + 1,
    };
    let carry_text = carrying_block(raw).ok_or_else(|| FormError {
        loc: loc_err(),
        message: "§ has no determinable carrying block".to_string(),
    })?;
    // § wqhsnrn8a.g@7mfby
    if letter_token(raw).is_some() {
        errors.push(FormError {
            loc: loc_err(),
            message: format!("carrying line of § {id} must not carry a letter"),
        });
    }
    // § end wqhsnrn8a.g
    let mut clauses: Vec<Clause> = Vec::new();
    let mut acc = Attached::new(carry_idx);
    let mut seen = HashSet::new();
    let mut owner = Owner::Head;
    let mut prev_blank = false;
    let mut table_rows_letter: Option<bool> = None;
    // The rows of the table being read that come before its first lettered row.
    let mut table_header: Option<Vec<&str>> = None;
    let err_at = |j: usize, message: String| FormError {
        loc: Location {
            path: path.to_path_buf(),
            line: j + 1,
        },
        message,
    };
    for j in carry_idx + 1..section_end {
        let raw = lines[j];
        if fence[j] {
            // § wqhsnrn8a.e@htxdc
            acc.attach(&owner, j, raw);
            prev_blank = false;
            continue;
        }
        if let Some((level, _)) = parse_heading(raw) {
            if level == 2 {
                break;
            }
            owner = Owner::Free;
            acc.attach(&owner, j, raw);
            prev_blank = false;
            continue;
        }
        if !declare_ids(raw).is_empty() {
            break;
        }
        if raw.trim().is_empty() {
            prev_blank = true;
            table_rows_letter = None;
            table_header = None;
            continue;
        }
        if raw.trim_start().starts_with('|') {
            let rows_letter = *table_rows_letter.get_or_insert(matches!(owner, Owner::Head));
            let lettered = if rows_letter { table_letter(raw) } else { None };
            prev_blank = false;
            // § one pxb8k3rpp.a@qxq88
            if rows_letter && provisional_letter(raw.trim_start().trim_start_matches('|')) {
                // § fxas3vhge.e@1mg7m
                errors.push(err_at(j, unlettered(id)));
            }
            let Some((letter, rest)) = lettered else {
                // § wqhsnrn8a.f@91fmx
                if rows_letter
                    && matches!(owner, Owner::Head)
                    && !provisional_letter(raw.trim_start().trim_start_matches('|'))
                {
                    table_header.get_or_insert_with(Vec::new).push(raw);
                }
                acc.attach(&owner, j, raw);
                continue;
            };
            if let Some(parent) = parent_letter(&letter).filter(|p| !seen.contains(*p)) {
                // § wqhsnrn8a.b@v8r4t
                errors.push(err_at(
                    j,
                    format!(
                        "compound clause ({letter}) for § {id} has no parent ({parent}) before it"
                    ),
                ));
                owner = Owner::Free;
                continue;
            }
            if !seen.insert(letter.clone()) {
                // § wqhsnrn8a.c@ze9ec
                errors.push(err_at(
                    j,
                    format!("duplicate clause letter ({letter}) for § {id}"),
                ));
                continue;
            }
            owner = Owner::Clause(clauses.len());
            acc.open(j, rest);
            clauses.push(Clause {
                header: table_header.get_or_insert_with(Vec::new).join("\n"),
                // The text keeps the letter cell, so the row has as many cells as its header.
                text: clean_body(raw.trim()),
                ..new_clause(path, j, letter, rest, raw)
            });
            continue;
        }
        table_rows_letter = None;
        table_header = None;
        if let Some((letter, rest)) = letter_token(raw) {
            prev_blank = false;
            if let Some(parent) = parent_letter(&letter) {
                // § wqhsnrn8a.b@xm2f4
                if !seen.contains(parent) {
                    errors.push(err_at(
                        j,
                        format!("compound clause ({letter}) for § {id} has no parent ({parent}) before it"),
                    ));
                    owner = Owner::Free;
                    continue;
                }
            }
            if !seen.insert(letter.clone()) {
                // § wqhsnrn8a.c@035j0
                errors.push(err_at(
                    j,
                    format!("duplicate clause letter ({letter}) for § {id}"),
                ));
                owner = Owner::Free;
                continue;
            }
            owner = Owner::Clause(clauses.len());
            acc.open(j, rest);
            clauses.push(new_clause(path, j, letter, rest, raw));
            continue;
        }
        // § one pxb8k3rpp.a@j8hcw
        if split_indent(raw)
            .1
            .strip_prefix("- ")
            .is_some_and(provisional_letter)
        {
            // § fxas3vhge.e@030nr
            errors.push(err_at(j, unlettered(id)));
        }
        // § wqhsnrn8a.d@ggnaj
        if let Some(letter) = stray_letter(raw) {
            errors.push(err_at(
                j,
                format!("({letter}) opens a line but is not a clause: write `- ({letter})`, or reword the line"),
            ));
        }
        // § end wqhsnrn8a.d
        // § wqhsnrn8a.a@k1h8q
        let continues = !prev_blank || split_indent(raw).0 >= 2;
        prev_blank = false;
        if !continues {
            owner = Owner::Free;
        }
        acc.attach(&owner, j, raw);
        // § end wqhsnrn8a.a
    }
    let last_clause = clauses.last().map_or(0, |c| c.loc.line - 1);
    let mut context = String::new();
    let mut prev = None;
    for (j, raw) in acc.free.into_iter().filter(|(j, _)| *j < last_clause) {
        match prev {
            None => {}
            Some(p) if p + 1 == j => context.push('\n'),
            Some(_) => context.push_str("\n\n"),
        }
        context.push_str(&raw);
        prev = Some(j);
    }
    for (al, (body, end)) in clauses.iter_mut().zip(acc.bodies) {
        al.body = body.join("\n");
        al.end = end + 1;
    }
    // § zrj8yeg6g.f@hpy17
    let heads = std::iter::once((carry_idx, None));
    let lettered = clauses.iter().map(|c| (c.loc.line - 1, c.letter.as_ref()));
    for (j, letter) in heads.chain(lettered) {
        if struck_in_part(lines[j]) {
            let address = letter.map_or(id.to_string(), |letter| format!("{id}.{letter}"));
            errors.push(err_at(
                j,
                format!("§ {address} is struck in part, and a strike retires the whole of it: open the strike where its text opens, strike every cell of a row, and write the wording that stays as a successor"),
            ));
        }
    }
    // § end zrj8yeg6g.f
    let mut law_name = strip_letter_token(&carry_text);
    // § one fxas3vhge@gzvky
    if let Some(name) = id.strip_prefix('+') {
        let head =
            Regex::new(&format!(r"^§\s*\+{}\s*", regex::escape(name))).expect("head name regex");
        law_name = head.replace(&law_name, "").into_owned();
    }
    Ok(Law {
        id: id.to_string(),
        name: law_name,
        body: acc.head.join("\n"),
        end: acc.head_end + 1,
        context,
        aliases: hash::aliases_in(raw),
        loc: Location {
            path: path.to_path_buf(),
            line: carry_idx + 1,
        },
        clauses,
        struck: is_struck(lines[carry_idx]),
        draft: false,
        public: false,
    })
}

enum Owner {
    Head,
    Clause(usize),
    Free,
}

/// The lines each owner holds, with the index of the last one it reached.
struct Attached {
    head: Vec<String>,
    head_end: usize,
    bodies: Vec<(Vec<String>, usize)>,
    /// The lines no owner holds, with their index.
    free: Vec<(usize, String)>,
}

impl Attached {
    fn new(carry_idx: usize) -> Self {
        Self {
            head: Vec::new(),
            head_end: carry_idx,
            bodies: Vec::new(),
            free: Vec::new(),
        }
    }

    fn open(&mut self, j: usize, rest: &str) {
        self.bodies.push((vec![rest.to_string()], j));
    }

    fn attach(&mut self, owner: &Owner, j: usize, raw: &str) {
        match owner {
            Owner::Head => {
                self.head.push(raw.to_string());
                self.head_end = j;
            }
            Owner::Clause(k) => {
                let (body, end) = &mut self.bodies[*k];
                body.push(raw.to_string());
                *end = j;
            }
            Owner::Free => self.free.push((j, raw.to_string())),
        }
    }
}

fn new_clause(path: &Path, j: usize, letter: String, rest: &str, raw: &str) -> Clause {
    // § pxb8k3rpp.d@d6mgq
    Clause {
        letter: Some(letter),
        text: clean_body(rest),
        body: String::new(),
        header: String::new(),
        end: j + 1,
        struck: is_struck(raw) || is_tombstone(rest),
        draft: false,
        loc: Location {
            path: path.to_path_buf(),
            line: j + 1,
        },
    }
}

/// Whether `text` opens with the provisional letter `(+)`, which `fix` replaces.
fn provisional_letter(text: &str) -> bool {
    text.trim_start()
        .strip_prefix("(+)")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
}

const UNLETTERED: &str = "still carries the provisional letter (+)";

fn unlettered(id: &str) -> String {
    format!("a clause of § {id} {UNLETTERED}, which must be lettered before integration. Run `silcrow fix` to letter it.")
}

/// Whether a form error is the one a clause written `(+)` raises until `fix` letters it.
pub fn names_provisional_letter(message: &str) -> bool {
    message.contains(UNLETTERED)
}

/// A table row whose first cell opens with a letter token: `| (a) text | ... |`.
fn table_letter(raw: &str) -> Option<(String, &str)> {
    // § wqhsnrn8a.f@vyr8h
    let cell = raw.trim_start().strip_prefix('|')?.trim_start();
    let caps = LETTER_RE.captures(cell)?;
    let letter = caps.get(1)?.as_str().to_string();
    Some((letter, cell[caps.get(0)?.end()..].trim_start()))
}

/// A letter token opening a line that is not a `- (x)` item, after any bullet, `-`, `*`, `+`,
/// `1.` or `1)`, and any run of whitespace.
fn stray_letter(raw: &str) -> Option<String> {
    STRAY_LETTER_RE.captures(raw).map(|c| c[1].to_string())
}

fn parent_letter(letter: &str) -> Option<&str> {
    (letter.len() > 1).then(|| &letter[..letter.len() - 1])
}

fn strip_letter_token(s: &str) -> String {
    LETTER_RE.replace(s, "").trim_start().to_string()
}

fn carrying_block(raw: &str) -> Option<String> {
    // § q3ckz9sm8.d@cpaf4
    // § q3ckz9sm8.c@h8jgv
    if parse_heading(raw).is_some() || parse_bullet(raw).is_some() {
        return None;
    }
    // § end q3ckz9sm8.c
    // § q3ckz9sm8.b@3trgh
    if !line_opens_with_sign(raw) {
        return None;
    }
    // § end q3ckz9sm8.b
    let text = clean_body(split_indent(raw).1);
    has_carrying_text(&text).then_some(text)
}

fn line_opens_with_sign(line: &str) -> bool {
    let t = line.trim_start().trim_start_matches("**").trim_start();
    t.starts_with('§') || t.starts_with("(§")
}

fn extract_pointers(path: &Path, lines: &[&str], fence: &[bool], scan: &mut Scan) {
    // § nth5nbchz.a@7r8hm
    for (idx, line) in lines.iter().enumerate() {
        if fence[idx] {
            continue;
        }
        let loc = Location {
            path: path.to_path_buf(),
            line: idx + 1,
        };
        for caps in MD_LINK_RE.captures_iter(&mask_inline_code(line)) {
            if let Some((project, id, letter)) = cite_target(&caps[1], &caps[2]) {
                scan.pointers.push(Pointer {
                    kind: PointerKind::Cite,
                    project,
                    name: id.clone(),
                    target: pointer_target(id, letter),
                    loc: loc.clone(),
                });
            }
        }
    }
}

fn extract_markers(path: &Path, text: &str, scan: &mut Scan) {
    // § v28tpyq3p.b@84gn7
    let fenced = crate::span::unmarked_lines(path, text, None);
    for (idx, line) in text.lines().enumerate() {
        if fenced[idx] {
            continue;
        }
        let loc = Location {
            path: path.to_path_buf(),
            line: idx + 1,
        };
        for marker in marker::markers_in_line(line) {
            scan.pointers.push(Pointer {
                kind: PointerKind::Implements,
                project: marker.project.clone(),
                name: marker.id.clone(),
                target: pointer_target(marker.id, marker.letter),
                loc: loc.clone(),
            });
        }
    }
}

/// Sets in `mask` the lines of the `<silcrow>` block when `path` is an `AGENTS.md`.
fn mask_agents_block(path: &Path, text: &str, mask: &mut [bool]) {
    // § yymjgaqr0.e@zvwpb
    if path.file_name().and_then(|n| n.to_str()) != Some("AGENTS.md") {
        return;
    }
    let Some((start, end)) = crate::harness::block_range(text) else {
        return;
    };
    let first = text[..start].matches('\n').count();
    let last = text[..end].matches('\n').count();
    mask[first..=last].fill(true);
}

pub(crate) fn extract_mentions(path: &Path, text: &str, scan: &mut Scan) {
    // § mwneg21bd.c@vx4w6
    let lines: Vec<&str> = text.lines().collect();
    let mut fence = marker::fenced_lines(true, text);
    mask_agents_block(path, text, &mut fence);
    let mdx = marker::Dialect::of(path) == marker::Dialect::Mdx;
    // § a74wk4ecd.d@z571k
    // A strike reads as one only in Markdown and MDX, where `accept` writes it.
    let strikes = marker::Dialect::of(path).is_markdown();
    // § end a74wk4ecd.d
    for (idx, line) in lines.iter().enumerate() {
        // § szrkbrw70.c@qya57
        let pointer = marker::is_pointer_line(line);
        let opened = line.trim_start();
        let comment = opened.starts_with("<!--") || (mdx && opened.starts_with("{/*"));
        if fence[idx] || !line.contains('§') || (pointer && comment) {
            continue;
        }
        for found in line_mentions(line) {
            let mention = Pointer {
                kind: PointerKind::Cite,
                project: found.project,
                name: found.id.clone(),
                target: pointer_target(found.id, found.letter),
                loc: Location {
                    path: path.to_path_buf(),
                    line: idx + 1,
                },
            };
            match found.struck && strikes {
                true => scan.struck_mentions.push(mention),
                false => scan.mentions.push(mention),
            }
        }
    }
}

/// A mention found on a line: its byte span, its address, and whether a strike encloses it.
struct LineMention {
    start: usize,
    end: usize,
    project: Option<String>,
    id: String,
    letter: Option<String>,
    struck: bool,
}

/// The mentions of a prose line, qualified ones first, outside inline code. A mention a `~~`
/// pair encloses is struck: it names what the text retired.
fn line_mentions(line: &str) -> Vec<LineMention> {
    // § tavfa9ps9.c@19b4w
    let unquoted = mask_inline_code(line);
    let marks: Vec<usize> = unquoted.match_indices("~~").map(|(at, _)| at).collect();
    let struck = |start: usize, end: usize| {
        marks
            .chunks(2)
            .any(|pair| pair.len() == 2 && pair[0] < start && end <= pair[1])
    };
    let mut out = Vec::new();
    for caps in QUALIFIED_RE.captures_iter(&unquoted) {
        let m = caps.get(0).expect("whole match");
        out.push(LineMention {
            start: m.start(),
            end: m.end(),
            project: Some(caps[1].to_string()),
            id: hash::normalise_id(&caps[2]),
            letter: caps.get(3).map(|l| l.as_str().to_string()),
            struck: struck(m.start(), m.end()),
        });
    }
    let prose = mask_re(&unquoted, &QUALIFIED_RE);
    for caps in MENTION_RE.captures_iter(&prose) {
        let m = caps.get(0).expect("whole match");
        out.push(LineMention {
            start: m.start(),
            end: m.end(),
            project: None,
            id: hash::normalise_id(&caps[1]),
            letter: caps.get(2).map(|l| l.as_str().to_string()),
            struck: struck(m.start(), m.end()),
        });
    }
    // § end tavfa9ps9.c
    out
}

/// `line` with each mention that `names` picks, by its project, id and letter, struck in place,
/// or `None` when it holds none.
pub(crate) fn strike_mentions(
    line: &str,
    names: impl Fn(Option<&str>, &str, Option<&str>) -> bool,
) -> Option<String> {
    let mut spans: Vec<(usize, usize)> = line_mentions(line)
        .into_iter()
        .filter(|m| !m.struck && names(m.project.as_deref(), &m.id, m.letter.as_deref()))
        .map(|m| (m.start, m.end))
        .collect();
    if spans.is_empty() {
        return None;
    }
    spans.sort();
    let mut out = line.to_string();
    for (start, end) in spans.into_iter().rev() {
        out.insert_str(end, "~~");
        out.insert_str(start, "~~");
    }
    Some(out)
}

/// `line` without each struck run, `~~` to `~~`, that holds a mention `names` picks, or `None`
/// when it holds none. A line left with no word is `Some("")`.
pub(crate) fn drop_struck_mentions(
    line: &str,
    names: impl Fn(Option<&str>, &str, Option<&str>) -> bool,
) -> Option<String> {
    let unquoted = mask_inline_code(line);
    let marks: Vec<usize> = unquoted.match_indices("~~").map(|(at, _)| at).collect();
    let mut runs: Vec<(usize, usize)> = line_mentions(line)
        .into_iter()
        .filter(|m| m.struck && names(m.project.as_deref(), &m.id, m.letter.as_deref()))
        .filter_map(|m| {
            marks
                .chunks(2)
                .find(|pair| pair.len() == 2 && pair[0] < m.start && m.end <= pair[1])
                .map(|pair| (pair[0], pair[1] + 2))
        })
        .collect();
    if runs.is_empty() {
        return None;
    }
    runs.sort();
    runs.dedup();
    let mut out = line.to_string();
    for (start, end) in runs.into_iter().rev() {
        // The space before a run goes with it, so no double space is left behind.
        let start = match out[..start].ends_with(' ')
            && out[end..].starts_with([' ', '.', ',', ';', ':', ')'])
        {
            true => start - 1,
            false => start,
        };
        out.replace_range(start..end, "");
    }
    if !out.chars().any(char::is_alphanumeric) {
        out.clear();
    }
    Some(out)
}

/// `text` with every marker, end and mention id, and every digest, in canonical form: what
/// `fix` writes for a pointer read through case or a Crockford homoglyph.
pub fn canonical_pointers(markdown: bool, text: &str) -> String {
    // § n71fgy5xw.b@gps48
    let fenced = marker::fenced_lines(markdown, text);
    let mut out = String::with_capacity(text.len());
    for (idx, line) in text.split_inclusive('\n').enumerate() {
        let bare = line.trim_end_matches(['\n', '\r']);
        let eol = &line[bare.len()..];
        if fenced[idx] {
            out.push_str(line);
            continue;
        }
        let canonical = marker::canonical_line(bare);
        if canonical != bare || !markdown || marker::is_pointer_line(bare) {
            out.push_str(&canonical);
            out.push_str(eol);
            continue;
        }
        let prose = mask_re(&mask_inline_code(bare), &QUALIFIED_RE);
        let mut fixed = bare.to_string();
        for caps in MENTION_RE.captures_iter(&prose) {
            let m = caps.get(1).expect("mention id");
            fixed.replace_range(m.range(), &hash::normalise_id(m.as_str()));
        }
        out.push_str(&fixed);
        out.push_str(eol);
    }
    out
}

fn pointer_target(id: String, letter: Option<String>) -> Target {
    Target::Stable { id, letter }
}

fn anchor_target(url: &str) -> Option<(String, Option<String>)> {
    // § h36xkjqaa.b@6zvws
    let c = ANCHOR_RE.captures(url)?;
    Some((c[1].to_string(), c.get(2).map(|m| m.as_str().to_string())))
}

/// The fragment names the law. The letter of a clause is in the link text, `[id.c](note#id)`,
/// since a note has no anchor per letter. A link text `<projectpath>:<id>` names the project.
fn cite_target(text: &str, url: &str) -> Option<(Option<String>, String, Option<String>)> {
    // § nth5nbchz.a@10sny
    let (id, letter) = anchor_target(url)?;
    let (project, text) = match CITE_TEXT_RE.captures(text.trim()) {
        Some(caps) if caps[2].starts_with(id.as_str()) => (
            Some(caps[1].to_string()),
            caps.get(2).map_or("", |m| m.as_str()),
        ),
        _ => (None, text.trim()),
    };
    if letter.is_some() {
        return Some((project, id, letter));
    }
    let named = text
        .strip_prefix(id.as_str())
        .and_then(|rest| rest.strip_prefix('.'))
        .filter(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_lowercase()))
        .map(str::to_string);
    Some((project, id, named))
}

fn declare_ids(line: &str) -> Vec<String> {
    // § q3ckz9sm8.b@cjyfn
    if !line_opens_with_sign(line) {
        return Vec::new();
    }
    let searchable = mask_re(&mask_non_declare(line), &QUALIFIED_RE);
    let mut ids: Vec<String> = SIGN_RE
        .captures_iter(&searchable)
        .filter_map(|c| capture_id(&c))
        .collect();
    // § fxas3vhge.a@5aqe5
    for caps in PROVISIONAL_DECLARE_RE.captures_iter(&searchable) {
        ids.push(format!("+{}", &caps[1]));
    }
    // § end fxas3vhge.a
    ids
}

fn mask_non_declare(line: &str) -> String {
    let mut s = mask_inline_code(line);
    s = mask_re(&s, &MD_LINK_RE);
    s
}

/// A paragraph that opens with a qualified marker adopts and declares nothing.
fn adopt(path: &Path, lines: &[&str], fence: &[bool], idx: usize, scan: &mut Scan) -> bool {
    // § v8b14v6pn.a@vzvtc
    let line = lines[idx];
    if !QUALIFIED_OPEN_RE.is_match(line) {
        return false;
    }
    let loc = Location {
        path: path.to_path_buf(),
        line: idx + 1,
    };
    match ADOPT_RE.captures(line) {
        Some(caps) => scan.adoptions.push(Adoption {
            project: caps[1].to_string(),
            id: caps[2].to_string(),
            letter: caps.get(3).map(|m| m.as_str().to_string()),
            loc,
            end: adoption_end(lines, fence, idx),
        }),
        None => scan.form_errors.push(FormError {
            loc,
            message: "a qualified marker adopts and carries no sentence: write `**§ <projectpath>:<id>**` alone on its paragraph".to_string(),
        }),
    }
    true
}

/// The 1-based last line of the body of the adoption at `idx`: each list, table, fence or
/// indented line below it, across blank lines, up to a heading, a head or a prose paragraph.
fn adoption_end(lines: &[&str], fence: &[bool], idx: usize) -> usize {
    let mut end = idx;
    for (j, raw) in lines.iter().enumerate().skip(idx + 1) {
        let body = fence[j]
            || split_indent(raw).0 >= 2
            || raw.trim_start().starts_with('|')
            || parse_bullet(raw).is_some();
        if raw.trim().is_empty() {
            continue;
        }
        if !body || parse_heading(raw).is_some() || line_opens_with_sign(raw) {
            break;
        }
        end = j;
    }
    end + 1
}

fn reject_stray_sign(path: &Path, line: &str, idx: usize, scan: &mut Scan) {
    // § q3ckz9sm8.b@7jg6d
    if line_opens_with_sign(line) {
        return;
    }
    let searchable = mask_non_declare(line);
    if SIGN_RE.is_match(&searchable)
        || PROVISIONAL_DECLARE_RE.is_match(&searchable)
        || QUALIFIED_RE.is_match(&searchable)
    {
        scan.form_errors.push(FormError {
            loc: Location {
                path: path.to_path_buf(),
                line: idx + 1,
            },
            message: "§ does not open a paragraph".to_string(),
        });
        return;
    }
    // § q3ckz9sm8.c@rffq9
    if parse_heading(line).is_some() && searchable.contains('§') {
        scan.form_errors.push(FormError {
            loc: Location {
                path: path.to_path_buf(),
                line: idx + 1,
            },
            message: "a heading never carries `§`: it is a boundary and binds nothing. Move the law to a paragraph of its own, or write the sign in backticks".to_string(),
        });
    }
    // § end q3ckz9sm8.c
}

pub(crate) fn rewrite_parse_form(body: &str) -> String {
    // § dvd9ggj68@04cy6
    let lines: Vec<&str> = body.lines().collect();
    let fence = fence_mask(&lines);
    let mut out = Vec::with_capacity(lines.len().saturating_mul(2));
    for (i, line) in lines.iter().enumerate() {
        if fence[i] {
            out.push((*line).to_string());
            continue;
        }
        let (plain, marks) = unmark(line).unwrap_or_else(|| (line.to_string(), Marks::default()));
        // § wqhsnrn8a.g@h5yfh
        let next = rewrite_clause_indent(&rewrite_carrying_bold(&plain));
        if letter_token(&next).is_some() {
            if let Some(prev) = out.last() {
                if !prev.is_empty() {
                    out.push(String::new());
                }
            }
        }
        // § end wqhsnrn8a.g
        out.push(remark(&next, marks));
    }
    let mut joined = out.join("\n");
    if body.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn rewrite_carrying_bold(line: &str) -> String {
    // § q3ckz9sm8.a@cpb3h
    if !line_opens_with_sign(line) || carrying_block(line).is_none() {
        return line.to_string();
    }
    if paragraph_carrying_is_bold(line) {
        return line.to_string();
    }
    let (indent, body) = split_indent(line);
    format!("{}**{}**", " ".repeat(indent), body.trim_end())
}

fn rewrite_clause_indent(line: &str) -> String {
    let Some((letter, rest)) = letter_token(line) else {
        return line.to_string();
    };
    let want = 2 * letter.len().saturating_sub(1);
    let item = if rest.is_empty() {
        format!("- ({letter})")
    } else {
        format!("- ({letter}) {rest}")
    };
    format!("{}{item}", " ".repeat(want))
}

fn paragraph_carrying_is_bold(raw: &str) -> bool {
    let t = raw.trim();
    (t.starts_with("**§") || t.starts_with("**(§")) && t.ends_with("**") && t.len() > 4
}

fn lint_duplicate_ids(scan: &mut Scan) {
    // § cmx8g7zp2.d@3p8kf
    let mut anchors: HashMap<&str, &Law> = HashMap::new();
    let mut taken = Vec::new();
    for law in &scan.laws {
        for alias in &law.aliases {
            match anchors.get(alias.as_str()) {
                Some(first) if first.loc != law.loc => taken.push(FormError {
                    loc: law.loc.clone(),
                    message: format!(
                        "alias anchor `{alias}` is also kept by § {} at {}:{}: an alias anchor is a taken id",
                        first.id,
                        first.loc.path.display(),
                        first.loc.line
                    ),
                }),
                _ => {
                    anchors.insert(alias, law);
                }
            }
        }
    }
    for law in &scan.laws {
        if let Some(keeper) = anchors.get(law.id.as_str()).filter(|k| k.loc != law.loc) {
            taken.push(FormError {
                loc: law.loc.clone(),
                message: format!(
                    "§ {} is an alias anchor of § {} at {}:{}, so it names that law: an alias anchor is a taken id. Reword this carrying sentence and run `silcrow accept {}`",
                    law.id,
                    keeper.id,
                    keeper.loc.path.display(),
                    keeper.loc.line,
                    law.id
                ),
            });
        }
    }
    scan.form_errors.extend(taken);
    // § cmx8g7zp2.a@mv941
    let mut first: HashMap<String, Location> = HashMap::new();
    for law in &scan.laws {
        // § fxas3vhge.a@tbkaa
        if hash::is_provisional_id(&law.id) {
            continue;
        }
        // § end fxas3vhge.a
        if let Some(first_loc) = first.get(&law.id) {
            scan.form_errors.push(FormError {
                loc: law.loc.clone(),
                message: format!(
                    "duplicate id `{}` (first at {}:{})",
                    law.id,
                    first_loc.path.display(),
                    first_loc.line
                ),
            });
        } else {
            first.insert(law.id.clone(), law.loc.clone());
        }
    }
    // § end cmx8g7zp2.a
}

fn mask_re(text: &str, re: &Regex) -> String {
    let mut out = text.to_string();
    let spans: Vec<_> = re.find_iter(text).map(|m| (m.start(), m.end())).collect();
    for (start, end) in spans {
        out.replace_range(start..end, &" ".repeat(end - start));
    }
    out
}

/// `line` with each code span blanked byte for byte, its backticks included. A run of
/// backticks opens a span that the next run of the same length closes, as in markdown and as
/// the id canonicalisation reads it, so a double-backtick span may hold a single backtick. An
/// unclosed run is prose.
pub(crate) fn mask_inline_code(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut prose = 0;
    for span in code_spans(line) {
        out.push_str(&line[prose..span.start]);
        out.push_str(&" ".repeat(span.len()));
        prose = span.end;
    }
    out.push_str(&line[prose..]);
    out
}

/// The byte range of each code span of `line`, its backticks included, as `mask_inline_code`
/// blanks them.
pub(crate) fn code_spans(line: &str) -> Vec<std::ops::Range<usize>> {
    // § nth5nbchz.c@9rbep
    let bytes = line.as_bytes();
    let run = |at: usize| bytes[at..].iter().take_while(|&&b| b == b'`').count();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'`' {
            i += 1;
            continue;
        }
        let open = run(i);
        let mut j = i + open;
        let close = loop {
            if j >= bytes.len() {
                break None;
            }
            if bytes[j] != b'`' {
                j += 1;
                continue;
            }
            let n = run(j);
            if n == open {
                break Some(j + n);
            }
            j += n;
        };
        match close {
            Some(end) => {
                spans.push(i..end);
                i = end;
            }
            None => i += open,
        }
    }
    spans
}

fn capture_id(caps: &regex::Captures) -> Option<String> {
    for i in 1..=4 {
        if let Some(m) = caps.get(i) {
            return Some(m.as_str().to_string());
        }
    }
    None
}

fn parse_heading(line: &str) -> Option<(usize, String)> {
    let caps = HEADING_RE.captures(line.trim_end())?;
    Some((caps[1].len(), caps[2].to_string()))
}

fn parse_bullet(line: &str) -> Option<(usize, &str)> {
    let (indent, rest) = split_indent(line);
    for prefix in ["- ", "* ", "+ "] {
        if let Some(body) = rest.strip_prefix(prefix) {
            return Some((indent, body));
        }
    }
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 {
        if let Some(body) = rest.get(digits..)?.strip_prefix(". ") {
            return Some((indent, body));
        }
    }
    None
}

fn letter_token(line: &str) -> Option<(String, &str)> {
    // § wqhsnrn8a.a@rn14b
    let body = split_indent(line).1.strip_prefix("- ")?;
    let caps = LETTER_RE.captures(body)?;
    let letter = caps.get(1)?.as_str().to_string();
    let rest = body[caps.get(0)?.end()..].trim_start();
    Some((letter, rest))
}

fn split_indent(line: &str) -> (usize, &str) {
    let mut cols = 0;
    let mut bytes = 0;
    for (i, c) in line.char_indices() {
        match c {
            ' ' => {
                cols += 1;
                bytes = i + 1;
            }
            '\t' => {
                cols += 4;
                bytes = i + 1;
            }
            _ => break,
        }
    }
    (cols, &line[bytes..])
}

fn clean_body(s: &str) -> String {
    let unaliased = hash::strip_aliases(s);
    let stripped = SIGN_RE.replace_all(&unaliased, "");
    let mut unstruck = String::with_capacity(stripped.len());
    let mut prose = 0;
    for span in code_spans(&stripped) {
        unstruck.push_str(&stripped[prose..span.start].replace("~~", ""));
        unstruck.push_str(&stripped[span.clone()]);
        prose = span.end;
    }
    unstruck.push_str(&stripped[prose..].replace("~~", ""));
    let collapsed = collapse_ws(&unstruck);
    let trimmed = collapsed.trim_matches(|c: char| c == '*' || c == '_');
    tidy_punct(&collapse_ws(trimmed))
}

fn tidy_punct(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == ' ' && i + 1 < chars.len() && ".,;:!?".contains(chars[i + 1]) {
            continue;
        }
        out.push(*c);
    }
    out
}

fn has_carrying_text(text: &str) -> bool {
    text.chars().any(|c| c.is_alphanumeric())
}

/// `(x) **Retired.**` is the burned letter on the default branch, and a row clause writes it in its
/// first cell with every other cell empty.
fn is_tombstone(body: &str) -> bool {
    // § wqhsnrn8a.i@s1rsp
    body.trim()
        .strip_prefix("**Retired.**")
        .is_some_and(|cells| cells.chars().all(|c| c == '|' || c.is_whitespace()))
}

/// A parsed clause that is a tombstone, as a list item or as a row.
pub(crate) fn is_tombstone_clause(clause: &Clause) -> bool {
    clause.struck && (clause.text == "Retired." || is_tombstone_line(&clause.text))
}

/// A clause line that is a tombstone, `- (x) **Retired.**`.
pub(crate) fn is_tombstone_line(line: &str) -> bool {
    line.split_once(')')
        .is_some_and(|(_, rest)| is_tombstone(rest))
}

fn is_struck(s: &str) -> bool {
    // § zrj8yeg6g.a@zyeg1
    mask_inline_code(s).contains("~~")
}

/// `text` without the tildes of its strikes, a pair inside inline code kept.
pub fn without_strike(text: &str) -> String {
    let line = |line: &str| {
        let mut out = line.to_string();
        let masked = mask_inline_code(line);
        for (at, tildes) in masked.rmatch_indices("~~") {
            out.replace_range(at..at + tildes.len(), "");
        }
        out
    };
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

/// Whether the head, item or row `line` strikes some of its words and leaves others.
fn struck_in_part(line: &str) -> bool {
    if !is_struck(line) {
        return false;
    }
    let head = demark_head(line);
    let row = table_letter(line);
    let is_row = row.is_some();
    let text = letter_token(line)
        .or(row)
        .map_or(head.as_str(), |(_, rest)| rest);
    // What follows a strike that opens its text is the reason of the strike, as writers put it.
    if !is_row && text.trim_start().starts_with("~~") {
        return false;
    }
    STRIKE_RE
        .replace_all(&mask_inline_code(text), "")
        .chars()
        .any(char::is_alphanumeric)
}

/// A strike of a line, one that does not close running to its end.
static STRIKE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"~~.*?(?:~~|$)").expect("strike regex"));

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

static HEAD_MARK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"^(\s*(?:\*\*)?\s*)(?:\(\s*§\s*<a\s+id="{ID}">{ID}</a>\s*\)|§[!?]{{0,2}}\s*<a\s+id="{ID}">{ID}</a>|\(\s*§\s*{ID}\s*\)|§[!?]{{0,2}}\s+{ID}\b|§[!?]{{0,2}}\s*\+[a-z0-9-]+)(?:\s*<a\s+id="{ID}"\s*></a>)*\s*"#
    ))
    .expect("head mark regex")
});

/// Which lines of a note sit inside a code fence, fence lines included.
pub(crate) fn fenced(text: &str) -> Vec<bool> {
    fence_mask(&text.lines().collect::<Vec<_>>())
}

/// A law head with its marker, its anchor, and its alias anchors taken out.
pub(crate) fn demark_head(line: &str) -> String {
    HEAD_MARK_RE.replace(line, "${1}").into_owned()
}

/// Each cite link of a line outside inline code, as `extract_pointers` reads them: its byte
/// range, its text and its url.
pub(crate) fn cite_links(line: &str) -> Vec<(std::ops::Range<usize>, String, String)> {
    // Masked byte for byte, so a match offset is an offset of `line`.
    let masked = mask_inline_code(line);
    MD_LINK_RE
        .find_iter(&masked)
        .filter_map(|m| {
            let caps = MD_LINK_RE.captures(&line[m.range()])?;
            cite_target(&caps[1], &caps[2])?;
            Some((m.range(), caps[1].to_string(), caps[2].to_string()))
        })
        .collect()
}

static CLAUSE_LETTER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*(?:-\s+|\|\s*))\((?:[a-z]+|\+)\)").expect("clause letter regex")
});

/// A clause item or row with its letter written `letter`.
pub(crate) fn reletter(line: &str, letter: &str) -> String {
    CLAUSE_LETTER_RE
        .replace(line, format!("${{1}}({letter})").as_str())
        .into_owned()
}

/// A line that holds nothing but references: once every cite link and `§` mention is taken
/// out, no letter or digit is left. Inline code counts as content.
pub(crate) fn is_reference_only(line: &str) -> bool {
    if line.contains('`') {
        return false;
    }
    let unlinked = MD_LINK_RE.replace_all(line, |caps: &regex::Captures<'_>| {
        if cite_target(&caps[1], &caps[2]).is_some() {
            String::new()
        } else {
            caps[0].to_string()
        }
    });
    let rest = QUALIFIED_RE.replace_all(&unlinked, "");
    let rest = MENTION_RE.replace_all(&rest, "");
    !rest.chars().any(char::is_alphanumeric)
}

pub(crate) fn display_path(path: &Path, root: &Path) -> String {
    crate::walk::slashed(path.strip_prefix(root).unwrap_or(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strike_comes_off_and_a_quoted_tilde_pair_stays() {
        assert_eq!(
            without_strike("~~Write `~~x~~` here.~~\n~~and there~~"),
            "Write `~~x~~` here.\nand there"
        );
    }

    #[test]
    fn a_strike_pair_inside_a_code_span_is_text() {
        assert_eq!(
            clean_body("a mention a `~~` pair encloses, ~~struck~~"),
            "a mention a `~~` pair encloses, struck"
        );
    }

    #[test]
    fn a_struck_mention_goes_with_its_struck_run() {
        let names = |_: Option<&str>, id: &str, _: Option<&str>| id == "bca0crzqy";
        assert_eq!(
            drop_struck_mentions("Currency: ~~§ bca0crzqy~~.", names).as_deref(),
            Some("Currency:.")
        );
        assert_eq!(
            drop_struck_mentions("- ~~§ bca0crzqy~~", names).as_deref(),
            Some("")
        );
        assert_eq!(drop_struck_mentions("Live § bca0crzqy.", names), None);
        assert_eq!(drop_struck_mentions("~~§ abcdefgh1~~ stays", names), None);
    }

    #[test]
    fn a_decision_note_with_an_html_comment_is_a_defect() {
        let note = "# N\n\n<!-- a plain html comment -->\n\nProse <!-- inline --> here, `<!-- quoted -->` not.\n\n```\n<!-- fenced -->\n```\n";
        let scan = scan_text(Path::new("docs/decisions/n.md"), note);
        let lines: Vec<usize> = scan
            .form_errors
            .iter()
            .filter(|e| e.message.contains("HTML comment"))
            .map(|e| e.loc.line)
            .collect();
        assert_eq!(lines, vec![3, 5]);
    }

    #[test]
    fn a_struck_clause_a_tombstone_or_an_alias_anchor_no_law_holds_is_a_leftover() {
        let s = scan("# N\n\n<a id=\"abcdefgh9\"></a>\n\n- (b) **Retired.**\n\n- (c) ~~Gone.~~\n\n- (d) Context.\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a><a id=\"abcdefgh2\"></a> Kept.**\n\n- (a) ~~Struck.~~\n\n- (b) **Retired.**\n\n```\n- (e) ~~Fenced.~~\n```\n");
        let lines: Vec<usize> = s.form_errors.iter().map(|e| e.loc.line).collect();
        assert_eq!(lines, [3, 5, 7, 9], "{:?}", s.form_errors);
        assert!(s.form_errors[0].message.contains("alias anchor"));
        assert!(s.form_errors[1].message.contains("tombstone"));
        assert!(s.form_errors[3].message.contains("attaches to no law"));
    }

    #[test]
    fn a_clause_item_a_heading_cuts_from_its_head_fails() {
        let s = scan("# N\n\n**§ abcdefgh1 Kept.**\n\n## Inserted\n\n- (a) First.\n\n- (b) Second.\n\n**§ abcdefgh2 Other.**\n\n- (a) Held.\n");
        let lines: Vec<usize> = s.form_errors.iter().map(|e| e.loc.line).collect();
        assert_eq!(lines, [7, 9], "{:?}", s.form_errors);
        assert!(s.laws[0].clauses.is_empty());
        assert_eq!(
            letters_of(&Scan {
                laws: s.laws[1..].to_vec(),
                ..Scan::default()
            }),
            ["a"]
        );
    }

    #[test]
    fn a_duplicate_letter_is_reported_once() {
        let s = scan("**§ abcdefgh1 Kept.**\n\n- (a) One.\n\n- (a) Again.\n");
        assert_eq!(s.form_errors.len(), 1, "{:?}", s.form_errors);
    }

    #[test]
    fn a_heading_never_carries_the_sign() {
        let s = scan("# N\n\n## § Heading words\n\n## The `§` sign\n");
        let lines: Vec<usize> = s.form_errors.iter().map(|e| e.loc.line).collect();
        assert_eq!(lines, [3], "{:?}", s.form_errors);
        assert!(s.form_errors[0].message.contains("heading never carries"));
    }

    #[test]
    fn a_single_letter_after_a_later_one_warns() {
        let s = scan("**§ abcdefgh1 Kept.**\n\n- (a) One.\n\n- (c) Three.\n\n- (ca) Narrow.\n\n- (b) Two.\n\n- (d) Four.\n");
        let lines: Vec<usize> = s.lints.iter().map(|l| l.loc.line).collect();
        assert_eq!(lines, [9], "{:?}", s.lints);
        assert!(s.lints[0]
            .message
            .contains("(b) of § abcdefgh1 is written after (c)"));
        assert!(s.form_errors.is_empty(), "{:?}", s.form_errors);
    }

    #[test]
    fn an_id_an_alias_anchor_keeps_is_taken() {
        let s = scan_notes(&[(
            PathBuf::from("docs/decisions/t.md"),
            "**§ <a id=\"abcdefgh1\">abcdefgh1</a><a id=\"abcdefgh2\"></a> Kept.**\n\n**§ <a id=\"abcdefgh2\">abcdefgh2</a> Again.**\n\n**§ <a id=\"abcdefgh3\">abcdefgh3</a><a id=\"abcdefgh2\"></a> Third.**\n".to_string(),
        )]);
        let found: Vec<(usize, bool)> = s
            .form_errors
            .iter()
            .map(|e| (e.loc.line, e.message.contains("taken id")))
            .collect();
        assert_eq!(found, [(5, true), (3, true)], "{:?}", s.form_errors);
    }

    #[test]
    fn a_line_of_references_alone_holds_no_word() {
        assert!(is_reference_only("- § abcdefgh1"));
        assert!(is_reference_only("- [lib:abcdefgh1](../n.md#abcdefgh1)."));
        assert!(!is_reference_only(
            "See [abcdefgh1](n.md#abcdefgh1) for history."
        ));
        assert!(!is_reference_only("- § abcdefgh1 `code`"));
        assert!(!is_reference_only("- [a page](guide.md)"));
    }

    #[test]
    fn a_fenced_doc_marker_is_not_a_marker() {
        let text = "Prose.\n```\n<!-- § abcdefgh1.a -->\n```\n<!-- § abcdefgh2 -->\n";
        let mut scan = Scan::default();
        extract_markers(Path::new("docs/guide.md"), text, &mut scan);
        let ids: Vec<_> = scan.pointers.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(ids, ["abcdefgh2"]);
    }

    #[test]
    fn an_indented_code_block_holds_no_marker_or_mention() {
        let text = "Prose.\n\n    <!-- § abcdefgh1.a -->\n    see § abcdefgh3\n\n- item\n\n    <!-- § abcdefgh2 -->\n";
        let mut scan = Scan::default();
        extract_markers(Path::new("docs/guide.md"), text, &mut scan);
        extract_mentions(Path::new("docs/guide.md"), text, &mut scan);
        let ids: Vec<_> = scan.pointers.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(ids, ["abcdefgh2"]);
        assert!(scan.mentions.is_empty(), "{:?}", scan.mentions);
    }

    #[test]
    fn the_agents_md_block_holds_no_mention_or_cite() {
        let text = "<silcrow notes=\"docs/decisions/**/*.md\">\n- Locality: see § abcdefgh1 and [abcdefgh2](docs/decisions/n.md#abcdefgh2).\n</silcrow>\n\nSee § abcdefgh3 and [abcdefgh4](docs/decisions/n.md#abcdefgh4).\n";
        let mut scan = Scan::default();
        extract_mentions(Path::new("AGENTS.md"), text, &mut scan);
        extract_doc_cites(Path::new("AGENTS.md"), text, &mut scan);
        let mentions: Vec<_> = scan.mentions.iter().map(|p| p.name.as_str()).collect();
        let cites: Vec<_> = scan.pointers.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(mentions, ["abcdefgh3"]);
        assert_eq!(cites, ["abcdefgh4"]);
        let mut scan = Scan::default();
        extract_mentions(Path::new("docs/guide.md"), text, &mut scan);
        extract_doc_cites(Path::new("docs/guide.md"), text, &mut scan);
        assert_eq!(scan.mentions.len(), 2, "{:?}", scan.mentions);
        assert_eq!(scan.pointers.len(), 2, "{:?}", scan.pointers);
    }

    #[test]
    fn relative_cite_reads_the_letter_from_the_link_text() {
        let s = scan("# N\n\nSee [abcdefgh1.c](verbs.md#abcdefgh1) and [abcdefgh2](#abcdefgh2).\n");
        let targets: Vec<_> = s.pointers.iter().map(|p| p.target.clone()).collect();
        assert_eq!(
            targets,
            vec![
                Target::Stable {
                    id: "abcdefgh1".into(),
                    letter: Some("c".into())
                },
                Target::Stable {
                    id: "abcdefgh2".into(),
                    letter: None
                },
            ]
        );
    }

    fn scan(md: &str) -> Scan {
        let mut scan = Scan::default();
        parse_note_text(Path::new("docs/decisions/t.md"), md, &mut scan);
        scan
    }

    fn letters_of(s: &Scan) -> Vec<&str> {
        s.laws[0]
            .clauses
            .iter()
            .filter_map(|a| a.letter.as_deref())
            .collect()
    }

    #[test]
    fn a_mention_inside_a_double_backtick_span_is_code() {
        let mut s = Scan::default();
        extract_mentions(
            Path::new("README.md"),
            "Write `` `§ abcdefgh1` `` or ``§ abcdefgh2``, read § abcdefgh3 and `x` § abcdefgh4.\n",
            &mut s,
        );
        let named: Vec<&str> = s.mentions.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(named, ["abcdefgh3", "abcdefgh4"]);
        assert_eq!(mask_inline_code("a ``b`c`` d").len(), "a ``b`c`` d".len());
    }

    #[test]
    fn a_single_letter_gap_without_a_tombstone_warns() {
        let s = scan("**§ abcdefgh1 Law.**\n\n- (a) One.\n\n- (c) Three.\n\n  - (ca) Nested.\n");
        let messages: Vec<&str> = s.lints.iter().map(|l| l.message.as_str()).collect();
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].starts_with("§ abcdefgh1 writes (c) and not (b)"));
        let s =
            scan("**§ abcdefgh1 Law.**\n\n- (a) ~~One.~~\n\n- (b) **Retired.**\n\n- (c) Three.\n");
        assert!(s.lints.is_empty(), "{:?}", s.lints);
    }

    #[test]
    fn lettered_clauses_are_detected() {
        let s = scan(
            "## Title\n\n**§ abcdefgh1 First idea.**\n- (a) First idea.\n- (b) Second idea.\n",
        );
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert_eq!(letters_of(&s), ["a", "b"]);
        assert!(s.laws[0].clauses[0].text.contains("First idea"));
        assert!(s.laws[0].clauses[1].text.contains("Second idea"));
    }

    #[test]
    fn unlettered_siblings_are_context() {
        let s = scan(
            "## Title\n\n**§ abcdefgh1 Binding sentence.**\n- (a) Binding sentence.\n- plain context\n  - (aa) nested letter.\n",
        );
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(letters_of(&s), ["a", "aa"]);
    }

    #[test]
    fn duplicate_letter_is_form_error() {
        let s = scan(
            "## Title\n\n**§ abcdefgh1 First.**\n- (a) First.\n- (a) Duplicate.\n- (b) Other.\n",
        );
        assert!(s.form_errors.iter().any(|e| e
            .message
            .contains("duplicate clause letter (a) for § abcdefgh1")));
        assert_eq!(letters_of(&s), ["a", "b"]);
    }

    #[test]
    fn compound_letter_sorts_between_a_and_b() {
        let s = scan(
            "## Title\n\n**§ abcdefgh1 First.**\n- (a) First.\n- (aa) Compound.\n- (b) Second.\n",
        );
        let mut letters = letters_of(&s);
        letters.sort();
        assert_eq!(letters, ["a", "aa", "b"]);
    }

    #[test]
    fn letter_and_trailing_marker_do_not_declare() {
        let s = scan("## Title\n\n(a) The workload fails open (§ abcdefgh1).\n");
        assert_eq!(s.laws.len(), 0);
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("does not open a paragraph")));
    }

    #[test]
    fn section_sign_line_without_letter_has_zero_clauses() {
        let s = scan("## Title\n\n**§ abcdefgh1 The workload fails open.**\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert_eq!(s.laws[0].id, "abcdefgh1");
        assert!(s.laws[0].clauses.is_empty());
    }

    #[test]
    fn multiple_laws_in_one_section_carry_their_own_text() {
        let s = scan(
            "## Section A\n\n**§ abcdefgh1 First law here.**\n**§ abcdefgh2 Second law here.**\n",
        );
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 2);
        assert_eq!(s.laws[0].id, "abcdefgh1");
        assert!(s.laws[0].name.contains("First law here"));
        assert_eq!(s.laws[1].id, "abcdefgh2");
        assert!(s.laws[1].name.contains("Second law here"));
    }

    #[test]
    fn section_sign_in_heading_does_not_declare() {
        let s = scan("## Runtime without us § abcdefgh1\n\n(a) fails open.\n");
        assert_eq!(s.laws.len(), 0);
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("does not open a paragraph")));
    }

    #[test]
    fn document_without_titles_compiles() {
        let s = scan("**§ abcdefgh1 First law here.**\n**§ abcdefgh2 Second law here.**\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 2);
        assert!(s.laws[0].name.contains("First law here"));
        assert!(s.laws[1].name.contains("Second law here"));
    }

    #[test]
    fn two_markers_in_one_section_make_two_laws() {
        let s = scan("## Title\n\n**§ abcdefgh1 First.**\n**§ abcdefgh2 Second.**\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 2);
        assert_eq!(s.laws[0].id, "abcdefgh1");
        assert_eq!(s.laws[1].id, "abcdefgh2");
    }

    #[test]
    fn fenced_section_sign_is_ignored() {
        let s = scan(
            "## Title\n\n```\n§ abcdefgh1\n```\n\n**§ abcdefgh2 Real law.**\n- (a) Real law.\n",
        );
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert_eq!(s.laws[0].id, "abcdefgh2");
        assert_eq!(s.laws[0].clauses[0].letter.as_deref(), Some("a"));
    }

    #[test]
    fn code_marker_marker_is_implements_pointer() {
        let mut scan = Scan::default();
        extract_markers(
            Path::new("src/foo.rs"),
            "// § abcdefgh1\nfn main() {}\n",
            &mut scan,
        );
        assert_eq!(scan.pointers.len(), 1);
        assert_eq!(scan.pointers[0].kind, PointerKind::Implements);
        let Target::Stable { id, letter } = &scan.pointers[0].target;
        assert_eq!(id, "abcdefgh1");
        assert!(letter.is_none());
    }

    #[test]
    fn clause_marker_resolves_to_letter() {
        let mut scan = Scan::default();
        extract_markers(Path::new("src/foo.rs"), "// § abcdefgh1.a\n", &mut scan);
        assert_eq!(scan.pointers.len(), 1);
        let Target::Stable { id, letter } = &scan.pointers[0].target;
        assert_eq!(id, "abcdefgh1");
        assert_eq!(letter.as_deref(), Some("a"));
    }

    #[test]
    fn provisional_declare_is_detected() {
        let s = scan("## Title\n\n**§ +runtime The graph fails open.**\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert_eq!(s.laws[0].id, "+runtime");
    }

    #[test]
    fn invalid_crockford_id_is_rejected() {
        let s = scan("## Title\n\n**§ abciefgh1 Bad id.**\n");
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("Crockford")));
        assert_eq!(s.laws.len(), 0);
    }

    #[test]
    fn doc_html_marker_is_implements_pointer() {
        let mut scan = Scan::default();
        extract_markers(
            Path::new("docs/guide.md"),
            "Some prose.\n<!-- § abcdefgh1 -->\n",
            &mut scan,
        );
        assert_eq!(scan.pointers.len(), 1);
        assert_eq!(scan.pointers[0].kind, PointerKind::Implements);
        let Target::Stable { id, letter } = &scan.pointers[0].target;
        assert_eq!(id, "abcdefgh1");
        assert!(letter.is_none());
    }

    #[test]
    fn amends_line_is_a_form_error() {
        let md = "## Law\n\n**§ abcdefgh1 Binding sentence.**\n\n## Amendment\n\nAmends § abcdefgh1\n(g) Exported report must carry the retention date.\n";
        let s = scan(md);
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("§ does not open a paragraph")));
        assert!(s.laws[0].clauses.is_empty());
    }

    #[test]
    fn bare_floating_marker_is_form_error_not_duplicate_lint() {
        let s = scan("## Title\n\n§ abcdefgh1\n");
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("no determinable carrying block")));
        assert!(!s
            .lints
            .iter()
            .any(|l| l.message.contains("no carrying sentence")));
    }

    #[test]
    fn paragraph_law_without_bold_still_declares() {
        let s = scan("## Title\n\n§ abcdefgh1 A binding sentence.\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert_eq!(s.laws[0].id, "abcdefgh1");
    }

    #[test]
    fn paragraph_law_with_bold_declares() {
        let s = scan("## Title\n\n**§ abcdefgh1 A binding sentence.**\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
    }

    #[test]
    fn heading_and_trailing_markers_are_form_errors() {
        let s = scan("## Runtime without us § abcdefgh1\n\n(a) fails open (§ abcdefgh2).\n");
        assert_eq!(s.laws.len(), 0);
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("does not open a paragraph")));
    }

    #[test]
    fn rewrite_wraps_paragraph_bold() {
        let out = rewrite_parse_form("§ abcdefgh1 A binding sentence.\n");
        assert_eq!(out, "**§ abcdefgh1 A binding sentence.**\n");
    }

    #[test]
    fn rewrite_indents_compound_clause() {
        let out = rewrite_parse_form(
            "**§ abcdefgh1 First.**\n- (a) First.\n- (aa) Compound.\n- (b) Second.\n",
        );
        assert_eq!(
            out,
            "**§ abcdefgh1 First.**\n\n- (a) First.\n\n  - (aa) Compound.\n\n- (b) Second.\n"
        );
    }

    #[test]
    fn lettered_line_outside_a_dash_item_is_form_error() {
        for text in [
            "## T\n\n**§ abcdefgh1 First.**\n\n(a) Prose that opens with a letter.\n",
            "## T\n\n**§ abcdefgh1 First.**\n\n* (a) Other bullet.\n",
        ] {
            let s = scan(text);
            assert!(letters_of(&s).is_empty());
            assert!(
                s.form_errors
                    .iter()
                    .any(|e| e.message.contains("write `- (a)`")),
                "{:?}",
                s.form_errors
            );
        }
    }

    #[test]
    fn attached_table_and_fence_belong_to_the_clause() {
        let s = scan(
            "## T\n\n**§ abcdefgh1 First.**\n\n- (a) Flow:\n\n```mermaid\nA --> B\n```\n\n| k | v |\n| - | - |\n| x | y |\n\nFree prose.\n\n```\nnot attached\n```\n\n- (b) Second.\n",
        );
        assert_eq!(s.form_errors.len(), 0, "{:?}", s.form_errors);
        let a = &s.laws[0].clauses[0];
        assert!(a.body.contains("A --> B"));
        assert!(a.body.contains("| x | y |"));
        assert!(!a.body.contains("Free prose"));
        assert!(!a.body.contains("not attached"));
        assert_eq!(s.laws[0].clauses[1].body, "Second.");
    }

    #[test]
    fn lines_under_a_head_bind_its_law_grain_pin() {
        let s = scan(
            "## T\n\n**§ abcdefgh1 First.**\nStill the head paragraph.\n\n  An indented line.\n\nFree prose.\n\n- (a) Letter.\n",
        );
        assert_eq!(s.form_errors.len(), 0, "{:?}", s.form_errors);
        let law = &s.laws[0];
        assert!(
            law.body.contains("Still the head paragraph."),
            "{}",
            law.body
        );
        assert!(law.body.contains("An indented line."), "{}", law.body);
        assert!(!law.body.contains("Free prose"), "{}", law.body);
        assert_eq!(letters_of(&s), ["a"]);
    }

    #[test]
    fn lettered_table_rows_under_a_head_are_clauses() {
        let s = scan(
            "## T\n\n**§ abcdefgh1 Events.**\n\n| Event | Effect |\n| --- | --- |\n| (a) Declared | minted |\n| (b) Edited | remints |\n\n- (c) After.\n",
        );
        assert_eq!(s.form_errors.len(), 0, "{:?}", s.form_errors);
        assert_eq!(letters_of(&s), ["a", "b", "c"]);
        assert!(s.laws[0].clauses[1].body.contains("remints"));
        assert!(s.laws[0].body.contains("| Event | Effect |"));
    }

    /// The text of a row clause, which `diff` recalls under its header, keeps its letter cell,
    /// so the row has as many cells as the header. Its pinned body does not change.
    #[test]
    fn a_row_clause_keeps_its_letter_cell_in_its_text() {
        let s = scan(
            "## T\n\n**§ abcdefgh1 Bounds.**\n\n| Case | Upper bound |\n| --- | --- |\n| (a) | small is 10 |\n| (b) big | is 100 |\n",
        );
        assert_eq!(s.form_errors.len(), 0, "{:?}", s.form_errors);
        let cells = |row: &str| row.matches('|').count();
        let [a, b] = &s.laws[0].clauses[..] else {
            panic!("two row clauses");
        };
        assert_eq!(a.text, "| (a) | small is 10 |");
        assert_eq!(b.text, "| (b) big | is 100 |");
        for clause in [a, b] {
            assert_eq!(cells(&clause.text), cells("| Case | Upper bound |"));
        }
        assert_eq!(a.body, "| small is 10 |");
        assert_eq!(b.body, "big | is 100 |");
    }

    #[test]
    fn lettered_rows_inside_a_clause_are_labels() {
        let s = scan(
            "## T\n\n**§ abcdefgh1 Events.**\n\n- (a) The table:\n\n| (a) Declared | minted |\n| (b) Edited | remints |\n",
        );
        assert_eq!(s.form_errors.len(), 0, "{:?}", s.form_errors);
        assert_eq!(letters_of(&s), ["a"]);
        assert!(s.laws[0].clauses[0].body.contains("(b) Edited"));
    }

    #[test]
    fn remote_retire_is_form_error() {
        let s = scan("## T\n\n**Retire § abcdefgh1.**\n");
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("§ does not open a paragraph")));
    }

    #[test]
    fn compound_without_parent_is_form_error() {
        let s = scan("**§ abcdefgh1 First.**\n- (aa) Orphan.\n");
        assert!(s.form_errors.iter().any(|e| e
            .message
            .contains("compound clause (aa) for § abcdefgh1 has no parent (a)")));
        assert!(s.laws[0].clauses.is_empty());
    }

    #[test]
    fn a_table_row_compound_without_parent_is_form_error() {
        let s = scan("**§ abcdefgh1 First.**\n\n| Row | Rule |\n| --- | --- |\n| (aa) Orphan | x |\n| (b) Next | y |\n");
        assert!(
            s.form_errors.iter().any(|e| e
                .message
                .contains("compound clause (aa) for § abcdefgh1 has no parent (a)")),
            "{:?}",
            s.form_errors
        );
        let letters: Vec<_> = s.laws[0]
            .clauses
            .iter()
            .filter_map(|c| c.letter.clone())
            .collect();
        assert_eq!(letters, vec!["b".to_string()]);
    }

    #[test]
    fn a_misformed_clause_item_is_reported() {
        for line in [
            "-  (b) Two spaces.",
            "-\t(d) A tab.",
            "1) (c) Numbered.",
            "*   (e) Star.",
        ] {
            let s = scan(&format!("**§ abcdefgh1 First.**\n\n- (a) One.\n\n{line}\n"));
            assert!(
                s.form_errors
                    .iter()
                    .any(|e| e.message.contains("opens a line but is not a clause")),
                "{line}: {:?}",
                s.form_errors
            );
        }
    }

    #[test]
    fn compound_before_parent_is_form_error() {
        let s = scan("**§ abcdefgh1 First.**\n- (aa) Early.\n- (a) Parent.\n");
        assert!(s.form_errors.iter().any(|e| e
            .message
            .contains("compound clause (aa) for § abcdefgh1 has no parent (a)")));
    }

    #[test]
    fn fence_after_clause_does_not_declare_or_drop_next() {
        let s = scan("**§ abcdefgh1 First.**\n- (a) Parent.\n```\n§ xyzzzzzz1\n```\n- (b) Next.\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert_eq!(letters_of(&s), ["a", "b"]);
        assert!(s.laws.iter().all(|law| law.id != "xyzzzzzz1"));
    }

    #[test]
    fn struck_carrying_sentence_withdraws() {
        let s = scan("**§ abcdefgh1 ~~A withdrawn sentence.~~**\n");
        assert_eq!(s.form_errors.len(), 0);
        assert_eq!(s.laws.len(), 1);
        assert!(s.laws[0].struck);
    }

    #[test]
    fn retired_tombstone_is_dead() {
        let s = scan("**§ abcdefgh1 A law.**\n\n- (a) **Retired.**\n\n- (b) Live.\n");
        assert!(s.laws[0].clauses[0].struck);
        assert!(!s.laws[0].clauses[1].struck);
    }

    #[test]
    fn tilde_pair_in_code_span_is_not_a_strike() {
        let s = scan("**§ abcdefgh1 A law.**\n\n- (a) The form is `~~<sentence>~~` on the line.\n");
        assert!(!s.laws[0].struck);
        assert!(!s.laws[0].clauses[0].struck);
    }

    #[test]
    fn qualified_cite_names_its_project() {
        let s = scan("# N\n\nSee [packages/billing:7k2m9x1ab.a](../../packages/billing/docs/decisions/x.md#7k2m9x1ab) and [7k2m9x1ac](#7k2m9x1ac).\n");
        assert_eq!(s.form_errors, vec![]);
        let got: Vec<_> = s
            .pointers
            .iter()
            .map(|p| (p.project.clone(), p.target.clone()))
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    Some("packages/billing".to_string()),
                    Target::Stable {
                        id: "7k2m9x1ab".into(),
                        letter: Some("a".into())
                    }
                ),
                (
                    None,
                    Target::Stable {
                        id: "7k2m9x1ac".into(),
                        letter: None
                    }
                ),
            ]
        );
    }

    #[test]
    fn a_sign_in_parentheses_in_prose_is_a_stray_sign() {
        for reference in ["(§ abcdefgh2)", "(§ packages/billing:abcdefgh2)"] {
            let s = scan(&format!(
                "# N\n\n**§ abcdefgh1 Rule.**\n\n- (a) One *builds on {reference}*.\n\n*builds on {reference}*, more.\n"
            ));
            let lines: Vec<usize> = s.form_errors.iter().map(|e| e.loc.line).collect();
            assert_eq!(lines, [5, 7], "{reference}: {:?}", s.form_errors);
            assert!(s.pointers.is_empty(), "{reference}");
        }
    }

    #[test]
    fn qualified_marker_names_its_project() {
        let mut scan = Scan::default();
        extract_markers(
            Path::new("src/foo.rs"),
            "// § packages/billing:7k2m9x1ab.a@k3n7q\n<!-- § .:7k2m9x1ab -->\n",
            &mut scan,
        );
        let projects: Vec<_> = scan.pointers.iter().map(|p| p.project.as_deref()).collect();
        assert_eq!(projects, vec![Some("packages/billing"), Some(".")]);
    }

    #[test]
    fn a_bare_qualified_paragraph_adopts() {
        let s = scan("## T\n\n**§ packages/billing:7k2m9x1ab**\n\n**§ .:7k2m9x1ac.b**\n");
        assert_eq!(s.form_errors, vec![]);
        assert!(s.laws.is_empty());
        let got: Vec<_> = s
            .adoptions
            .iter()
            .map(|a| (a.project.as_str(), a.id.as_str(), a.letter.as_deref()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("packages/billing", "7k2m9x1ab", None),
                (".", "7k2m9x1ac", Some("b"))
            ]
        );
    }

    #[test]
    fn a_qualified_marker_with_a_sentence_is_a_form_error() {
        let s = scan("**§ billingxx:7k2m9x1ab Some sentence.**\n");
        assert!(s.laws.is_empty());
        assert!(s.adoptions.is_empty());
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("carries no sentence")));
    }

    #[test]
    fn a_qualified_marker_in_prose_is_stray() {
        let s = scan("**§ abcdefgh1 A law.**\n\nSee § packages/billing:7k2m9x1ab here.\n");
        assert!(s
            .form_errors
            .iter()
            .any(|e| e.message.contains("does not open a paragraph")));
    }

    #[test]
    fn duplicate_ids_across_notes_are_linted() {
        let mut scan = Scan::default();
        parse_note_text(
            Path::new("docs/decisions/a.md"),
            "**§ abcdefgh1 First law.**\n",
            &mut scan,
        );
        parse_note_text(
            Path::new("docs/decisions/b.md"),
            "**§ abcdefgh1 Second law.**\n",
            &mut scan,
        );
        lint_duplicate_ids(&mut scan);
        assert!(scan
            .form_errors
            .iter()
            .any(|e| e.message.contains("duplicate id `abcdefgh1`")));
    }

    #[test]
    fn a_draft_head_or_clause_reads_as_the_law_written_without_its_mark() {
        let plain = "## T\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a> A rule holds.**\n\n- (a) One.\n\n  - (aa) Narrowed.\n\n- (b) Two.\n";
        let draft = "## T\n\n**§? <a id=\"abcdefgh1\">abcdefgh1</a> A rule holds.**\n\n- (a)? One.\n\n  - (aa)? Narrowed.\n\n- (b) Two.\n";
        let (p, d) = (scan(plain), scan(draft));
        assert!(d.form_errors.is_empty(), "{:?}", d.form_errors);
        let (pl, dl) = (&p.laws[0], &d.laws[0]);
        assert!(dl.draft && !pl.draft);
        assert!(
            dl.clauses.iter().all(|c| c.draft),
            "a clause of a draft law is a draft"
        );
        let undrafted = |law: &Law| Law {
            draft: false,
            clauses: law
                .clauses
                .iter()
                .map(|c| Clause {
                    draft: false,
                    ..c.clone()
                })
                .collect(),
            ..law.clone()
        };
        assert_eq!(undrafted(dl), undrafted(pl));
    }

    #[test]
    fn a_draft_clause_of_a_law_that_is_none_is_a_draft_alone() {
        let s = scan("**§ abcdefgh1 Rule.**\n\n- (a) One.\n\n- (b)? Two.\n\n- (+)? Three.\n");
        let law = &s.laws[0];
        assert!(!law.draft);
        let drafts: Vec<(&str, bool)> = law
            .clauses
            .iter()
            .map(|c| (c.letter.as_deref().unwrap(), c.draft))
            .collect();
        assert_eq!(drafts, [("a", false), ("b", true)]);
        assert!(s
            .form_errors
            .iter()
            .any(|e| names_provisional_letter(&e.message)));
    }

    #[test]
    fn a_question_mark_anywhere_else_is_text() {
        let note = "**§ abcdefgh1 Does it hold? It does.**\n\n- (a) Why? Because.\n\n- Is (b)? a label.\n\n  `- (c)? quoted`\n\n```\n**§? abcdefgh2 Fenced.**\n- (d)? Fenced.\n```\n\nProse §? and (e)? stay.\n\n- (f)?Glued.\n";
        let s = scan(note);
        assert_eq!(s.laws.len(), 1);
        let law = &s.laws[0];
        assert_eq!(law.name, "Does it hold? It does.");
        assert!(!law.draft);
        assert_eq!(letters_of(&s), ["a"]);
        assert_eq!(law.clauses[0].text, "Why? Because.");
        assert!(!law.clauses[0].draft);
        assert!(law.body.is_empty() || !law.body.contains("(d)"));
        assert_eq!(undraft("Prose §? and (e)? stay."), None);
        assert_eq!(undraft("**§? not a head**"), None);
        assert_eq!(undraft("- (f)?Glued."), None);
    }

    #[test]
    fn a_public_mark_reads_beside_the_draft_mark_and_neither_is_hashed() {
        let scan = |text: &str| scan_text(Path::new("n.md"), text).laws.remove(0);
        let plain = scan("**§ abcdefgh1 A rule holds.**\n");
        for (head, public, draft) in [
            ("§!", true, false),
            ("§!?", true, true),
            ("§?!", true, true),
        ] {
            let law = scan(&format!("**{head} abcdefgh1 A rule holds.**\n"));
            assert_eq!((law.public, law.draft), (public, draft), "{head}");
            assert_eq!(
                (law.id.as_str(), law.name.as_str()),
                (plain.id.as_str(), plain.name.as_str())
            );
        }
        assert_eq!(
            undraft("**§!? abcdefgh1 A rule.**").as_deref(),
            Some("**§! abcdefgh1 A rule.**")
        );
        assert_eq!(
            undraft("**§?! abcdefgh1 A rule.**").as_deref(),
            Some("**§! abcdefgh1 A rule.**")
        );
        assert_eq!(
            redraft("**§! abcdefgh1 A rule.**"),
            "**§!? abcdefgh1 A rule.**"
        );
        assert_eq!(undraft("**§! abcdefgh1 A rule.**"), None);
        assert_eq!(
            plain_heads("+**§!? x\n-**§! x\n+**§? x\n"),
            "+**§ x\n-**§ x\n+**§ x\n"
        );
        let misordered = scan_text(Path::new("n.md"), "**§?! abcdefgh1 A rule holds.**\n");
        assert!(misordered.form_errors[0].message.contains("opens `§!?`"));
        assert_eq!(
            rewrite_parse_form("**§?! abcdefgh1 A rule holds.**\n"),
            "**§!? abcdefgh1 A rule holds.**\n"
        );
    }

    #[test]
    fn fix_form_keeps_the_draft_mark_of_a_head_and_a_clause() {
        let body = "§? abcdefgh1 Rule.\n- (a)? One.\n- (aa)? Narrowed.\n";
        assert_eq!(
            rewrite_parse_form(body),
            "**§? abcdefgh1 Rule.**\n\n- (a)? One.\n\n  - (aa)? Narrowed.\n"
        );
        assert_eq!(
            demark_head("**§? <a id=\"abcdefgh1\">abcdefgh1</a> Rule.**"),
            "**Rule.**"
        );
    }
}
