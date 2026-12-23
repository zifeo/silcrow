use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::marker::{DIGEST, ID, PROJECTPATH};
use crate::workspace::{in_workspace, ProjectRef, Workspace};
use crate::write::{self, WritePlan};
use crate::{follow, harness, hook, marker, parse, walk};

/// Every change, keyed by the path from the workspace root.
#[derive(Default)]
struct Plan {
    texts: BTreeMap<PathBuf, String>,
    removes: BTreeSet<PathBuf>,
}

impl Plan {
    fn current(&self, root: &Path, rel: &Path) -> Result<String> {
        match self.texts.get(rel) {
            Some(text) => Ok(text.clone()),
            None => read(&root.join(rel)),
        }
    }

    fn set(&mut self, rel: PathBuf, original: &str, next: String) {
        if crate::write::changes(original, &next) {
            self.texts.insert(rel, next);
        }
    }

    fn remove(&mut self, rel: PathBuf) {
        self.texts.remove(&rel);
        self.removes.insert(rel);
    }
}

pub fn run(ws: &Workspace, projects: &[&ProjectRef], dry_run: bool) -> Result<()> {
    // § qeka6zh48.i@z6rna
    refuse_dangling(ws, projects)?;
    let laws = law_ids(ws)?;
    let mut plan = Plan::default();
    for project in projects {
        plan_project(ws, project, &laws, &mut plan)?;
    }
    plan_workspace(ws, projects, &mut plan)?;
    if plan.texts.is_empty() && plan.removes.is_empty() {
        println!("✓ Nothing to eject.");
        return Ok(());
    }
    for rel in plan.texts.keys() {
        println!("  {} {}", crate::out::step(dry_run, "EJECT"), rel.display());
    }
    for rel in &plan.removes {
        println!(
            "  {} {}",
            crate::out::step(dry_run, "DELETE"),
            rel.display()
        );
    }
    let writes = WritePlan {
        writes: plan.texts.into_iter().collect(),
    };
    write::apply(&writes, &ws.root, dry_run)?;
    let removes: Vec<PathBuf> = plan.removes.into_iter().collect();
    write::remove(&removes, &ws.root, dry_run)?;
    if dry_run {
        println!("\nRun with --write to apply.");
        return Ok(());
    }
    println!("\n✓ Silcrow ejected.");
    Ok(())
}

// § one qeka6zh48.h@mvqcg, zrsmexfjm.i@pzh3p
/// A project left in place must not point into a project that is ejected.
fn refuse_dangling(ws: &Workspace, projects: &[&ProjectRef]) -> Result<()> {
    let ejected: BTreeSet<&str> = projects
        .iter()
        .map(|project| project.key.as_str())
        .collect();
    let mut refs = Vec::new();
    for project in ws.local() {
        if ejected.contains(project.key.as_str()) {
            continue;
        }
        let scan = parse::scan_root(&project.dir)?;
        let named = scan
            .pointers
            .iter()
            .chain(&scan.mentions)
            .chain(&scan.struck_mentions)
            .filter_map(|p| {
                let key = p.project.as_deref()?;
                Some((key, crate::check::render_target(p), &p.loc))
            })
            .chain(scan.adoptions.iter().map(|a| {
                let address = match &a.letter {
                    Some(letter) => format!("{}.{letter}", a.id),
                    None => a.id.clone(),
                };
                (a.project.as_str(), address, &a.loc)
            }));
        for (key, id, loc) in named {
            if ejected.contains(key) {
                refs.push(format!(
                    "[{}] {}:{}: § {key}:{id}",
                    project.key,
                    loc.path.display(),
                    loc.line
                ));
            }
        }
    }
    if !refs.is_empty() {
        bail!(
            "eject would leave references into an ejected project. Remove them, or eject that project too:\n  {}",
            refs.join("\n  ")
        );
    }
    Ok(())
}

/// Every id a law of the workspace answers to, its aliases included.
fn law_ids(ws: &Workspace) -> Result<BTreeSet<String>> {
    let scans = ws.law_scans("")?;
    Ok(scans
        .scans
        .values()
        .flat_map(|scan| &scan.laws)
        .flat_map(|law| std::iter::once(&law.id).chain(&law.aliases))
        .cloned()
        .collect())
}

fn plan_project(
    ws: &Workspace,
    project: &ProjectRef,
    laws: &BTreeSet<String>,
    plan: &mut Plan,
) -> Result<()> {
    for path in walk::decision_files(&project.dir)? {
        let text = read(&path)?;
        let rel = PathBuf::from(parse::display_path(&path, &project.dir));
        let next = demark_note(&rel, &text, laws);
        plan.set(in_workspace(&project.key, &rel), &text, next);
    }
    let mut files: BTreeSet<PathBuf> = walk::code_files(&project.dir)?.into_iter().collect();
    files.extend(walk::doc_files(&project.dir)?);
    for path in files {
        let text = read(&path)?;
        let rel = PathBuf::from(parse::display_path(&path, &project.dir));
        let next = uncite_file(&rel, &strip_marks(&rel, &text), laws);
        plan.set(in_workspace(&project.key, &rel), &text, next);
    }
    plan_agents(ws, project, plan)
}

// § one qeka6zh48.f@mnagg, qmvyyezgg.i@assxc
fn plan_agents(ws: &Workspace, project: &ProjectRef, plan: &mut Plan) -> Result<()> {
    let rel = in_workspace(&project.key, Path::new("AGENTS.md"));
    let text = plan.current(&ws.root, &rel)?;
    let next = harness::strip_block(&text)
        .with_context(|| format!("{} carries no Silcrow block", rel.display()))?;
    if next.trim().is_empty() {
        plan.remove(rel);
    } else {
        plan.texts.insert(rel, next);
    }
    Ok(())
}

/// The hooks belong to the workspace, so they go with its last project.
fn plan_workspace(ws: &Workspace, projects: &[&ProjectRef], plan: &mut Plan) -> Result<()> {
    // § qeka6zh48.m@5pgyt
    if !ws.local().iter().all(|project| projects.contains(project)) {
        return Ok(());
    }
    for path in hook::installed(&ws.root)? {
        plan.remove(path.strip_prefix(&ws.root).unwrap_or(&path).to_path_buf());
    }
    Ok(())
}

// § one qeka6zh48.n@ahvme, tavfa9ps9.o@m5jjj
fn strip_marks(rel: &Path, text: &str) -> String {
    // A follow mark holds no `§`, so the lines that open in a string are read from the
    // literals themselves, not from `span::unmarked_lines`.
    let unmarked = marker::unmarked_lines(marker::Dialect::of(rel), text);
    let literal = crate::span::lines_opening_in(text, &crate::span::literal_ranges(rel, text));
    text.split_inclusive('\n')
        .enumerate()
        .filter(|&(idx, line)| {
            unmarked.get(idx).copied().unwrap_or(false)
                || literal.get(idx).copied().unwrap_or(false)
                || !is_mark(line.trim_end_matches(['\n', '\r']))
        })
        .map(|(_, line)| line)
        .collect()
}

fn is_mark(line: &str) -> bool {
    marker::is_pointer_line(line)
        || follow::parse_decl_mark(line).is_some()
        || follow::parse_call_mark(line).is_some()
}

/// The note as plain prose: a struck law, a struck clause, a tombstone and an adoption go, every
/// head loses its marker, the clauses left are lettered in order, and each cite goes or keeps
/// its text.
fn demark_note(rel: &Path, text: &str, laws: &BTreeSet<String>) -> String {
    let scan = parse::scan_text(rel, text);
    let mut cut = Cut::default();
    let mut heads = BTreeSet::new();
    let mut drafts = BTreeSet::new();
    let mut letters = BTreeMap::new();
    let mut renames = Vec::new();
    for law in &scan.laws {
        // § one qeka6zh48.j@r5j44, qeka6zh48.r@9jc5z
        if law.struck {
            let last = law
                .clauses
                .iter()
                .map(|al| al.end)
                .fold(law.end, usize::max);
            cut.lines(law.loc.line, last);
            continue;
        }
        heads.insert(law.loc.line);
        let mut kept: Vec<_> = law.clauses.iter().filter(|al| !al.struck).collect();
        for al in law.clauses.iter().filter(|al| al.struck) {
            cut.lines(al.loc.line, al.end);
        }
        // § one qeka6zh48.s@gfs89, pxb8k3rpp.p@3axdc
        kept.sort_by_key(|al| al.loc.line);
        let mut rename = BTreeMap::new();
        for (n, al) in kept.iter().enumerate() {
            letters.insert(al.loc.line, nth_letter(n));
            if let Some(old) = &al.letter {
                rename.insert(old.clone(), nth_letter(n));
            }
            if al.draft {
                drafts.insert(al.loc.line);
            }
        }
        let last = law
            .clauses
            .iter()
            .map(|al| al.end)
            .fold(law.end, usize::max);
        renames.push((law.loc.line..=last, rename));
    }
    // § one zrsmexfjm.h@6kb9m, qeka6zh48.j@zaqx6
    for adoption in &scan.adoptions {
        cut.lines(adoption.loc.line, adoption.end);
    }
    let fence = parse::fenced(text);
    let mut out: Vec<String> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (idx, line) in lines.iter().copied().enumerate() {
        let n = idx + 1;
        if cut.lines.contains(&n) {
            if cut.starts.contains(&n) {
                pop_blank(&mut out);
            }
            continue;
        }
        if fence[idx] {
            out.push(line.to_string());
            continue;
        }
        // § one qeka6zh48.l@s5wzv, sh08cg85f.q@3qa2x
        let mut line = if heads.contains(&n) {
            parse::demark_head(line)
        } else if drafts.contains(&n) {
            parse::undraft(line).unwrap_or_else(|| line.to_string())
        } else {
            line.to_string()
        };
        if let Some((_, rename)) = renames.iter().find(|(span, _)| span.contains(&n)) {
            line = rename_letters(&line, rename);
        }
        if let Some(letter) = letters.get(&n) {
            line = parse::reletter(&line, letter);
        }
        prose_line(&line, lines.get(idx + 1).copied(), laws, &mut out);
    }
    let mut joined = out.join("\n");
    if text.ends_with('\n') && !joined.is_empty() {
        joined.push('\n');
    }
    joined
}

static LETTER_MENTION_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(([a-z]+)\)").expect("letter mention regex"));

// § qeka6zh48.s@x91jh
/// A line of a law with each letter of its own clauses it names, `(x)` outside inline code,
/// written as `rename` letters that clause now.
fn rename_letters(line: &str, rename: &BTreeMap<String, String>) -> String {
    let masked = parse::mask_inline_code(line);
    let mut out = line.to_string();
    for caps in LETTER_MENTION_RE
        .captures_iter(&masked)
        .collect::<Vec<_>>()
        .iter()
        .rev()
    {
        let old = caps.get(1).expect("a letter");
        if let Some(new) = rename.get(old.as_str()) {
            out.replace_range(old.range(), new);
        }
    }
    out
}

/// The `n`th letter from `(a)`, two letters past `(z)`.
fn nth_letter(n: usize) -> String {
    let letter = |i: usize| char::from(b'a' + (i % 26) as u8);
    match n {
        0..26 => letter(n).to_string(),
        _ => format!("{}{}", letter(n / 26 - 1), letter(n)),
    }
}

/// A line of Markdown prose pushed to `out` with its cites taken out, or dropped with the blank
/// line above it when nothing is left of it. A list item whose text goes on in `after`, the line
/// below, keeps its bullet.
fn prose_line(line: &str, after: Option<&str>, laws: &BTreeSet<String>, out: &mut Vec<String>) {
    let next = match definition(line, laws) {
        Some(Definition::Gone) => String::new(),
        Some(Definition::Kept(next)) => next,
        None => uncite(line, laws),
    };
    if next == line {
        out.push(next);
    } else if let Some(prev) = out.last_mut().filter(|prev| is_tail(prev, &next)) {
        prev.push_str(next.trim());
    } else if !next.chars().any(char::is_alphanumeric)
        && !(ITEM_RE.is_match(&next) && after.is_some_and(|after| is_deeper(after, line)))
    {
        pop_blank(out);
    } else {
        out.push(next.trim_end().to_string());
    }
}

/// Whether `line` holds text and is indented more than `item`.
fn is_deeper(line: &str, item: &str) -> bool {
    let indent = |line: &str| line.len() - line.trim_start().len();
    !line.trim().is_empty() && indent(line) > indent(item)
}

/// Whether `rest`, what a cite at the head of a wrapped line left of it, is punctuation that
/// closes the sentence of `prev`.
fn is_tail(prev: &str, rest: &str) -> bool {
    let rest = rest.trim();
    !prev.trim().is_empty() && !rest.is_empty() && rest.chars().all(|c| ".,;:!?)".contains(c))
}

/// A file of code or documentation with the cites of its prose, or of its comments, taken out.
fn uncite_file(rel: &Path, text: &str, laws: &BTreeSet<String>) -> String {
    if marker::is_markdown(rel) {
        let fence = parse::fenced(text);
        let mut out = Vec::new();
        let lines: Vec<&str> = text.lines().collect();
        for (idx, line) in lines.iter().enumerate() {
            match fence[idx] {
                true => out.push(line.to_string()),
                false => prose_line(line, lines.get(idx + 1).copied(), laws, &mut out),
            }
        }
        let mut joined = out.join("\n");
        if text.ends_with('\n') && !joined.is_empty() {
            joined.push('\n');
        }
        return joined;
    }
    uncite_comments(text, &crate::span::comment_ranges(rel, text), laws)
}

// § one qeka6zh48.o@mj4qf, qeka6zh48.q@rq7ca
/// `text` with the cites of each comment line taken out, and each line that is only a comment
/// holding the definition of an id deleted, with the empty comment line that opened it.
fn uncite_comments(text: &str, comments: &[(usize, usize)], laws: &BTreeSet<String>) -> String {
    let mut lines: Vec<Option<String>> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let (start, end) = (at, at + line.trim_end_matches(['\n', '\r']).len());
        at += line.len();
        let first = comments.partition_point(|&(_, e)| e <= start);
        let Some(&(from, to)) = comments.get(first).filter(|&&(s, _)| s < end) else {
            lines.push(Some(line.to_string()));
            continue;
        };
        let (from, to) = (from.max(start) - start, to.min(end) - start);
        let comment = &line[from..to];
        let lead = COMMENT_LEAD_RE.find(comment).map_or(0, |m| m.end());
        let whole = line[..from].trim().is_empty();
        let next = match definition(&comment[lead..], laws) {
            Some(Definition::Gone) if whole => {
                if lines
                    .last()
                    .is_some_and(|prev| prev.as_deref().is_some_and(is_bare_lead))
                    && !opens_comment(
                        text[at..].lines().next().unwrap_or_default(),
                        &comment[..lead],
                    )
                {
                    lines.pop();
                    lines.push(None);
                }
                lines.push(None);
                continue;
            }
            Some(Definition::Kept(def)) => def,
            _ => uncite(&comment[lead..], laws),
        };
        let prev = lines.last_mut().and_then(Option::as_mut);
        if next != comment[lead..] && !next.trim().is_empty() {
            if let Some(prev) = prev.filter(|prev| {
                opens_comment(prev, &comment[..lead])
                    && is_tail(
                        &prev[COMMENT_LEAD_RE.find(prev).map_or(0, |m| m.end())..],
                        &next,
                    )
            }) {
                let ending = &prev[prev.trim_end_matches(['\n', '\r']).len()..];
                *prev = format!("{}{}{ending}", prev.trim_end(), next.trim());
                continue;
            }
        }
        lines.push(Some(format!(
            "{}{}{}{}",
            &line[..from],
            &comment[..lead],
            next,
            &line[to..]
        )));
    }
    lines.into_iter().flatten().collect()
}

/// A comment line that holds its opening token alone, such as `//!`.
fn is_bare_lead(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && COMMENT_LEAD_RE.find(t).is_some_and(|m| m.end() == t.len())
}

/// Whether `line` is a comment that opens with `lead`, a comment line of the same block.
fn opens_comment(line: &str, lead: &str) -> bool {
    !lead.trim().is_empty() && line.trim_start().starts_with(lead.trim())
}

static COMMENT_LEAD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?://[/!]?|/\*+!?|\*|#|--)?\s?").expect("comment lead regex")
});

/// A cite text that is an id, qualified or not, with or without a letter or backticks.
static ID_TEXT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^`?(?:§\s*)?(?:{PROJECTPATH}:)?({ID})(?:\.[a-z]+)?`?$"
    ))
    .expect("id text regex")
});

/// A url fragment that names a law: its id, a letter, a digest.
static FRAGMENT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^{ID}(?:\.[a-z]+)?(?:@{DIGEST})?$")).expect("law fragment regex")
});

/// A shortcut reference whose text is an id, `[<id>]` or ``[`<id>`]``, or a mention, `§ <id>`,
/// struck or not.
// § one qeka6zh48.t@42jhe
static REFERENCE_RE: LazyLock<Regex> = LazyLock::new(|| {
    let address = format!(r"(?:{PROJECTPATH}:)?({ID})\b(?:\.[a-z]+\b)?");
    Regex::new(&format!(
        r"\[`?(?:§\s*)?{address}`?\]|~~§\s*{address}~~|§\s*{address}"
    ))
    .expect("reference regex")
});

static DEFINITION_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^( {0,3}\[([^\]]+)\]:\s*)(\S+)(.*)$").expect("link definition regex")
});

/// The id a cite text writes, or `None` for other text.
fn id_text(text: &str) -> Option<&str> {
    ID_TEXT_RE
        .captures(text.trim())
        .and_then(|caps| caps.get(1))
        .map(|m| m.as_str())
}

/// The path of `url` without the fragment that names a law, or `None` when its fragment
/// names none.
fn unfragment(url: &str) -> Option<&str> {
    let (path, fragment) = url.split_once('#')?;
    FRAGMENT_RE.is_match(fragment).then_some(path)
}

enum Definition {
    Gone,
    Kept(String),
}

/// What becomes of a link reference definition: one whose label is a law id goes, any other
/// loses the fragment that names a law. `None` for a line that defines nothing to change.
fn definition(line: &str, laws: &BTreeSet<String>) -> Option<Definition> {
    // § qeka6zh48.q@s3jgv
    let caps = DEFINITION_RE.captures(line)?;
    if id_text(&caps[2]).is_some_and(|id| laws.contains(id)) {
        return Some(Definition::Gone);
    }
    match unfragment(&caps[3])? {
        "" => Some(Definition::Gone),
        path => Some(Definition::Kept(format!("{}{path}{}", &caps[1], &caps[4]))),
    }
}

struct Cite {
    range: std::ops::Range<usize>,
    /// What the cite becomes, or `None` when it goes.
    keeps: Option<String>,
}

/// A Markdown list item, quoted or not, up to its text, which a task box may open.
static ITEM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\s>]*(?:[-*+]|\d+[.)])(?:\s+\[[ xX]\])?\s*$").expect("list item regex")
});

const JOINERS: [&str; 3] = [", and ", ", ", " and "];

// § one qeka6zh48.o@3d62r, qeka6zh48.p@tk1an, qeka6zh48.q@ea7ns
/// A line with each cite whose text is an id taken out, with its parentheses or bold marks when
/// they hold nothing else and the joiner to its neighbour, and each other cite as its text and its link
/// without the fragment that names a law.
fn uncite(line: &str, laws: &BTreeSet<String>) -> String {
    let mut cites: Vec<Cite> = Vec::new();
    for (range, text, url) in parse::cite_links(line) {
        let Some(path) = unfragment(&url) else {
            continue;
        };
        let keeps = match (id_text(&text), path) {
            (Some(_), _) => None,
            (None, "") => Some(text),
            (None, path) => Some(format!("[{text}]({path})")),
        };
        cites.push(Cite { range, keeps });
    }
    let masked = parse::mask_inline_code(line);
    for caps in REFERENCE_RE.captures_iter(line) {
        let range = caps.get(0).expect("whole match").range();
        let id = caps.iter().skip(1).flatten().next().expect("an id");
        let linked = line[range.clone()].starts_with('[')
            && (line[range.end..].starts_with(['(', '[']) || line[..range.start].ends_with(']'));
        if !masked.is_char_boundary(range.start)
            || !masked[range.start..].starts_with(['[', '~', '§'])
            || linked
            || !laws.contains(id.as_str())
            || cites
                .iter()
                .any(|c| c.range.start < range.end && range.start < c.range.end)
        {
            continue;
        }
        cites.push(Cite { range, keeps: None });
    }
    if cites.is_empty() {
        return line.to_string();
    }
    cites.sort_by_key(|c| c.range.start);
    let mut groups: Vec<Vec<Cite>> = Vec::new();
    for cite in cites {
        match groups.last_mut() {
            Some(group)
                if JOINERS.contains(
                    &&line[group.last().expect("a group holds a cite").range.end..cite.range.start],
                ) =>
            {
                group.push(cite)
            }
            _ => groups.push(vec![cite]),
        }
    }
    let mut out = line.to_string();
    let mut taken = line.len();
    for group in groups.iter().rev() {
        let (mut start, mut end) = (group[0].range.start, group[group.len() - 1].range.end);
        let mut joined = String::new();
        for (i, cite) in group.iter().enumerate() {
            if let Some(keeps) = &cite.keeps {
                if !joined.is_empty() {
                    joined.push_str(&line[group[i - 1].range.end..cite.range.start]);
                }
                joined.push_str(keeps);
            }
        }
        if joined.is_empty() {
            for (open, close) in [("(", ")"), ("**", "**")] {
                if line[..start].ends_with(open) && line[end..].starts_with(close) {
                    start -= open.len();
                    end += close.len();
                }
            }
            let rest = line[end..].trim_start_matches([':', ',', ';', ' ']);
            if ITEM_RE.is_match(&line[..start]) && !rest.is_empty() {
                end = line.len() - rest.len();
            } else if line[end..].starts_with(' ') {
                end += 1;
            } else if line[..start].ends_with(' ') {
                start -= 1;
            }
        }
        // The group after this one may have taken the space between them.
        end = end.min(taken);
        taken = start;
        out.replace_range(start..end, &joined);
    }
    out
}

/// Lines to delete, 1-based. Each span also takes the blank line above it, the separator
/// every law and clause carries.
#[derive(Default)]
struct Cut {
    lines: BTreeSet<usize>,
    starts: BTreeSet<usize>,
}

impl Cut {
    fn lines(&mut self, start: usize, end: usize) {
        self.starts.insert(start);
        self.lines.extend(start..=end);
    }
}

fn pop_blank(out: &mut Vec<String>) {
    if out.last().is_some_and(|line| line.trim().is_empty()) {
        out.pop();
    }
}

fn read(path: &Path) -> Result<String> {
    crate::side::read_to_string(path).with_context(|| format!("read {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_every_mark_line_and_nothing_else() {
        let text = "fn a() {\n    // § abcdefgh1.a@k3n7q\n    # § packages/billing:abcdefgh2\n    let x = 1; // § abcdefgh1\n    // § end abcdefgh1.a\n    // silcrow:skip\n    -- silcrow:technical\n}\n<!-- § abcdefgh1 -->\n<!-- § end abcdefgh1 -->\n";
        assert_eq!(
            strip_marks(Path::new("a.txt"), text),
            "fn a() {\n    let x = 1; // § abcdefgh1\n}\n"
        );
    }

    #[test]
    fn keeps_a_mark_line_inside_a_string() {
        let text = "fn a() {\n    // § abcdefgh1.a@k3n7q\n    let s = r\"\n// § abcdefgh1.a@k3n7q\n// silcrow:skip\n\";\n}\n";
        assert_eq!(
            strip_marks(Path::new("src/a.rs"), text),
            "fn a() {\n    let s = r\"\n// § abcdefgh1.a@k3n7q\n// silcrow:skip\n\";\n}\n"
        );
        let doc = "# § abcdefgh1.a\n\n<!-- § abcdefgh1.a@k3n7q -->\nProse.\n";
        assert_eq!(
            strip_marks(Path::new("docs/guide.md"), doc),
            "# § abcdefgh1.a\n\nProse.\n"
        );
    }

    fn laws(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn demarks_a_note_deletes_its_strikes_and_letters_what_remains() {
        let text = "# N\n\nWhy ([abcdefgh3.a](o.md#abcdefgh3)), and `[x](o.md#abcdefgh3)` stays.\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a><a id=\"abcdefgh2\"></a> Live law.**\n\n| A | B |\n| - | - |\n\n- (a) Kept, unlike (b), as (d) says.\n\n- (b) ~~Struck.~~\n\n  ```text\n  attached\n  ```\n\n- (c) **Retired.**\n\n- (d) Kept too.\n\nContext stays.\n\n**§ abcdefgh4 ~~Struck law.~~**\n\n- (a) ~~Its letter.~~\n\nWhy it went.\n\n**§ packages/billing:abcdefgh5**\n\nEnd.\n";
        assert_eq!(
            demark_note(Path::new("docs/decisions/n.md"), text, &laws(&[])),
            "# N\n\nWhy, and `[x](o.md#abcdefgh3)` stays.\n\n**Live law.**\n\n| A | B |\n| - | - |\n\n- (a) Kept, unlike (b), as (b) says.\n\n- (b) Kept too.\n\nContext stays.\n\nWhy it went.\n\nEnd.\n"
        );
    }

    #[test]
    fn letters_the_clauses_left_in_order() {
        let text = "# N\n\n**§ abcdefgh1 Starts at b.**\n\n- (a) **Retired.**\n\n- (b) First.\n\n- (c) Second, after (b).\n\n**§ abcdefgh2 Has a gap.**\n\n- (a) One.\n\n- (c) Two.\n\n- (d) Three.\n\n**§ abcdefgh3 Has a compound letter.**\n\n- (l) One.\n\n- (la) Two.\n\n- (m) Three.\n\n**§? abcdefgh4 A draft.**\n\n- (a)? ~~Gone.~~\n\n- (b)? Draft one.\n\n- (c) Active.\n\n**§ abcdefgh5 Rows.**\n\n| row | rule |\n| --- | --- |\n| (a) | ~~Gone.~~ |\n| (b)? | Draft row. |\n| (c) | Active row. |\n";
        assert_eq!(
            demark_note(Path::new("docs/decisions/n.md"), text, &laws(&[])),
            "# N\n\n**Starts at b.**\n\n- (a) First.\n\n- (b) Second, after (a).\n\n**Has a gap.**\n\n- (a) One.\n\n- (b) Two.\n\n- (c) Three.\n\n**Has a compound letter.**\n\n- (a) One.\n\n- (b) Two.\n\n- (c) Three.\n\n**A draft.**\n\n- (a) Draft one.\n\n- (b) Active.\n\n**Rows.**\n\n| row | rule |\n| --- | --- |\n| (a) | Draft row. |\n| (b) | Active row. |\n"
        );
        assert_eq!(nth_letter(0), "a");
        assert_eq!(nth_letter(25), "z");
        assert_eq!(nth_letter(26), "aa");
        assert_eq!(nth_letter(27), "ab");
    }

    #[test]
    fn a_cite_that_is_an_id_goes_with_its_parentheses_and_joiners() {
        let none = laws(&["abcdefgh9"]);
        for (line, want) in [
            ("A rule ([abcdefgh1](a.md#abcdefgh1)) holds.", "A rule holds."),
            ("A rule ([abcdefgh1.b](#abcdefgh1)).", "A rule."),
            ("A rule (§ abcdefgh9.b) and `§ abcdefgh9`.", "A rule and `§ abcdefgh9`."),
            ("Once ~~§ svc:abcdefgh9~~, now § abcdefgh8.", "Once, now § abcdefgh8."),
            ("Read [the rule § abcdefgh9 states](x.md).", "Read [the rule states](x.md)."),
            ("Both ([abcdefgh1](a.md#abcdefgh1), [abcdefgh2](b.md#abcdefgh2)).", "Both."),
            ("Both ([abcdefgh1](a.md#abcdefgh1) and [lib:abcdefgh2](../b.md#abcdefgh2)).", "Both."),
            ("As [abcdefgh1](a.md#abcdefgh1) says.", "As says."),
            ("- [abcdefgh1](a.md#abcdefgh1) opens it.", "- opens it."),
            ("Read ([the store](store.md#abcdefgh1)).", "Read ([the store](store.md))."),
            ("Read [the rule](#abcdefgh1@k3n7q) here.", "Read the rule here."),
            (
                "See ([the store](store.md#abcdefgh1), [abcdefgh2](b.md#abcdefgh2) and [the bucket](b.md#abcdefgh3)).",
                "See ([the store](store.md) and [the bucket](b.md)).",
            ),
            ("A heading [link](guide.md#a-heading) stays.", "A heading [link](guide.md#a-heading) stays."),
            ("Code `[abcdefgh1](a.md#abcdefgh1)` stays.", "Code `[abcdefgh1](a.md#abcdefgh1)` stays."),
        ] {
            assert_eq!(uncite(line, &none), want, "{line}");
        }
    }

    #[test]
    fn a_reference_to_a_law_is_a_cite_and_its_definition_goes() {
        let known = laws(&["abcdefgh1", "abcdefgh2"]);
        for (line, want) in [
            ("A rule ([abcdefgh1.b]).", "A rule."),
            ("It closes ([abcdefgh1.b], [abcdefgh2]).", "It closes."),
            (
                "The keywords of [`abcdefgh1`]: `a`, `b`.",
                "The keywords of: `a`, `b`.",
            ),
            (
                "Not a law [abcdefgh9] nor [`transfers`].",
                "Not a law [abcdefgh9] nor [`transfers`].",
            ),
            (
                "In code `[abcdefgh1]` stays.",
                "In code `[abcdefgh1]` stays.",
            ),
        ] {
            assert_eq!(uncite(line, &known), want, "{line}");
        }
        assert!(matches!(
            definition("[`abcdefgh1`]: ../../docs/decisions/schema.md", &known),
            Some(Definition::Gone)
        ));
        assert!(matches!(
            definition("[abcdefgh2]: schema.md#abcdefgh2", &known),
            Some(Definition::Gone)
        ));
        assert!(matches!(
            definition("[the schema]: schema.md#abcdefgh2 \"title\"", &known),
            Some(Definition::Kept(next)) if next == "[the schema]: schema.md \"title\""
        ));
        assert!(definition("[guide]: guide.md#a-heading", &known).is_none());
        let note = "# N\n\nAs [abcdefgh1] says.\n\n[abcdefgh1]: n.md#abcdefgh1\n[the schema]: s.md#abcdefgh2\n";
        assert_eq!(
            demark_note(Path::new("docs/decisions/n.md"), note, &known),
            "# N\n\nAs says.\n[the schema]: s.md\n"
        );
    }

    #[test]
    fn uncites_the_comments_of_code_and_leaves_its_strings_and_names() {
        let known = laws(&["abcdefgh1", "abcdefgh2"]);
        let text = "//! Writing a schema, checked first\n//! ([abcdefgh1](../docs/decisions/s.md#abcdefgh1)).\n//! With [`abcdefgh2`]: `a`.\n//!\n//! [`abcdefgh2`]: ../docs/decisions/s.md\n\n/// A rule ([abcdefgh1.b], [abcdefgh2]).\nfn abcdefgh1() -> &'static str {\n    \"[abcdefgh1] ([abcdefgh2](a.md#abcdefgh2))\" // as [abcdefgh1.c] says\n}\n";
        assert_eq!(
            uncite_file(Path::new("src/lib.rs"), text, &known),
            "//! Writing a schema, checked first.\n//! With: `a`.\n\n/// A rule.\nfn abcdefgh1() -> &'static str {\n    \"[abcdefgh1] ([abcdefgh2](a.md#abcdefgh2))\" // as says\n}\n"
        );
        let doc = "# Guide\n\nRetention ([abcdefgh1](decisions/r.md#abcdefgh1)) holds.\n\n- [abcdefgh1](decisions/r.md#abcdefgh1).\n\n```text\n[abcdefgh1](decisions/r.md#abcdefgh1)\n```\n";
        assert_eq!(
            uncite_file(Path::new("docs/guide.md"), doc, &known),
            "# Guide\n\nRetention holds.\n\n```text\n[abcdefgh1](decisions/r.md#abcdefgh1)\n```\n"
        );
        let list = "- § abcdefgh1: the rule\n1. [abcdefgh2](r.md#abcdefgh2), the next\n";
        assert_eq!(
            uncite_file(Path::new("docs/guide.md"), list, &known),
            "- the rule\n1. the next\n"
        );
        let items = "- § abcdefgh1\n  caps a refund.\n- [ ] § abcdefgh1: port it\n- **§ abcdefgh2**: bold\n- § abcdefgh1\n\n> - § abcdefgh1: quoted\n- § abcdefgh1: § abcdefgh2\n- § abcdefgh1; § abcdefgh2 holds\nAs § abcdefgh1 § abcdefgh2\n";
        assert_eq!(
            uncite_file(Path::new("docs/guide.md"), items, &known),
            "-\n  caps a refund.\n- [ ] port it\n- bold\n\n> - quoted\n- holds\nAs\n"
        );
    }

    #[test]
    fn strips_the_block_and_its_separator() {
        let text = "<silcrow notes=\"docs/decisions/**/*.md\">\nx\n</silcrow>\n\n# Mine\n";
        assert_eq!(harness::strip_block(text).as_deref(), Some("# Mine\n"));
        assert_eq!(
            harness::strip_block("<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n")
                .as_deref(),
            Some("")
        );
    }
}
