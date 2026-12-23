use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::conserve;
use crate::marker::MarkerAddr;
use crate::model::{Law, PointerKind, Scan, Target};
use crate::parse;
use crate::published;
use crate::span;
use crate::walk;
use crate::workspace::{ProjectRef, Workspace};
use crate::write::{self, WritePlan};

/// What leaves the tree: a struck law of `project`, named by its id or an alias anchor, or one
/// of its letters.
#[derive(Clone)]
struct Gone<'a> {
    project: &'a str,
    ids: BTreeSet<String>,
    letter: Option<&'a str>,
}

impl Gone<'_> {
    /// A reference written in project `from`, qualified or not.
    fn names(&self, from: &str, qualifier: Option<&str>, id: &str, letter: Option<&str>) -> bool {
        qualifier.unwrap_or(from) == self.project
            && self.ids.contains(id)
            && self.letter.is_none_or(|l| letter == Some(l))
    }
}

/// Every address one run takes markers from, so each file is cut once from the text it read.
struct Gones<'a>(Vec<Gone<'a>>);

impl Gones<'_> {
    fn names(&self, from: &str, qualifier: Option<&str>, id: &str, letter: Option<&str>) -> bool {
        self.0.iter().any(|g| g.names(from, qualifier, id, letter))
    }
}

/// The 1-based lines to delete in one file. A block also takes the blank line above it, the
/// separator every paragraph of a note carries.
#[derive(Clone, Default)]
pub(crate) struct Cut {
    lines: BTreeSet<usize>,
    blocks: BTreeSet<usize>,
    /// Lines that stay with another text: a `§ one` line that keeps the entries of other laws,
    /// or a tombstone.
    pub(crate) rewrites: BTreeMap<usize, String>,
}

impl Cut {
    pub(crate) fn block(&mut self, start: usize, end: usize) {
        self.blocks.insert(start);
        self.lines.extend(start..=end);
    }

    /// Deletes line `n` alone, with no separator.
    pub(crate) fn line(&mut self, n: usize) {
        self.lines.insert(n);
    }

    pub(crate) fn apply(&self, text: &str) -> String {
        let out: Vec<&str> = self.kept(text).into_iter().map(|(_, line)| line).collect();
        let mut next = out.join("\n");
        if text.ends_with('\n') && !next.is_empty() {
            next.push('\n');
        }
        next
    }

    /// The lines of `text` that stay, each with its 0-based line there.
    fn kept<'a>(&'a self, text: &'a str) -> Vec<(usize, &'a str)> {
        let mut out: Vec<(usize, &str)> = Vec::new();
        for (idx, line) in text.lines().enumerate() {
            let n = idx + 1;
            if let Some(next) = self.rewrites.get(&n) {
                out.push((idx, next));
                continue;
            }
            if !self.lines.contains(&n) {
                out.push((idx, line));
                continue;
            }
            let starts = self.blocks.contains(&n) && !self.lines.contains(&(n - 1));
            if starts && out.last().is_some_and(|(_, l)| l.trim().is_empty()) {
                out.pop();
            }
        }
        out
    }
}

/// Every file to cut, keyed by its project and its path in that project.
pub(crate) type Cuts = BTreeMap<(String, PathBuf), Cut>;

/// `accept` on struck laws or clauses: their markers, explicit ends and adoptions go in every
/// project in one write, and their struck text stays.
pub fn unmark_struck(
    ws: &Workspace,
    project: &ProjectRef,
    scan: &Scan,
    targets: &[(&Law, Option<&str>)],
    typed: Option<&str>,
    dry_run: bool,
) -> Result<()> {
    unmark_struck_in(ws, project, scan, targets, typed, dry_run, false)
}

/// `unmark_struck`, `staged` writing a copy of the tree that the caller writes back with the
/// rest of its run, or shows for a dry run, and naming no outcome of its own.
pub fn unmark_struck_in(
    ws: &Workspace,
    project: &ProjectRef,
    scan: &Scan,
    targets: &[(&Law, Option<&str>)],
    typed: Option<&str>,
    dry_run: bool,
    staged: bool,
) -> Result<()> {
    // § a74wk4ecd@pk17d
    // Run from another project, the address names its project as the person typed it.
    let label = match typed {
        Some(typed) => typed.to_string(),
        None => targets
            .iter()
            .map(|(law, letter)| match letter {
                Some(letter) => format!("{}.{letter}", law.id),
                None => law.id.clone(),
            })
            .collect::<Vec<_>>()
            .join(", § "),
    };
    // § a74wk4ecd.a@mawdz
    let gone = Gones(
        targets
            .iter()
            .map(|(law, letter)| Gone {
                project: &project.key,
                ids: std::iter::once(&law.id)
                    .chain(&law.aliases)
                    .cloned()
                    .collect(),
                letter: *letter,
            })
            .collect(),
    );
    // § end a74wk4ecd.a
    let mut cuts = Cuts::new();
    let mut actions = Vec::new();
    for other in ws.local() {
        let owned;
        let other_scan = if other.key == project.key {
            scan
        } else {
            owned = parse::scan_root(&other.dir)?;
            &owned
        };
        unmark(&gone, other, other_scan, &mut cuts, &mut actions)?;
        strike_mentions(&gone, other, other_scan, &mut cuts, &mut actions)?;
    }
    // § end a74wk4ecd
    for action in &actions {
        crate::say!("  {}", crate::out::step(dry_run, action));
    }
    let tail = " Its struck text stays in its note as the record of the retirement.";
    if cuts.is_empty() {
        if !staged {
            crate::say!("✓ § {label} carries no marker.{tail}");
        }
        return Ok(());
    }
    let again = format!("accept {}", label.replace(", § ", " "));
    // Staged, the copy is written as `--write` writes it, and each step is said as the run says
    // it.
    if write_cuts(ws, &cuts, dry_run && !staged, dry_run, &again, tail)? && !staged {
        crate::say!("✓ Removed the markers of § {label}.{tail}");
    }
    Ok(())
}

/// `compress`: each struck law it names leaves the tree with everything that only existed for
/// it, and each struck clause becomes its tombstone, once the published tree holds the strike.
pub fn compress(
    ws: &Workspace,
    project: &ProjectRef,
    addrs: &[String],
    typed: &str,
    on_default_branch: bool,
    dry_run: bool,
) -> Result<()> {
    // § wt9yvd3gw.f@6jnq1
    ws.require_branch("compress", on_default_branch)?;
    // § end wt9yvd3gw.f
    // § wt9yvd3gw@tc4k7
    let root = project.dir.as_path();
    let scan = parse::scan_root(root)?;
    let base = match crate::base::published(ws)? {
        Some(base) => Some(published::at(root, &base)?),
        None => None,
    };
    let mut seen = BTreeSet::new();
    let mut targets: Vec<(&Law, Option<String>)> = Vec::new();
    let mut refused = Vec::new();
    for addr in addrs.iter().filter(|a| seen.insert(a.as_str())) {
        // § wt9yvd3gw.c@z2vbr
        let (id, letter) = match addr.split_once('.') {
            Some((id, letter)) => (id, Some(letter)),
            None => (addr.as_str(), None),
        };
        let Some(law) = scan
            .laws
            .iter()
            .find(|law| law.id == id || law.aliases.iter().any(|a| a == id))
        else {
            refused.push(format!(
                "§ {addr}: no declared law of this project carries it."
            ));
            continue;
        };
        let held = base.as_ref().and_then(|b| b.law_of(law));
        match letter {
            None if !law.struck => {
                refused.push(format!("§ {addr} is active: strike it first."));
            }
            None if !held.is_some_and(|h| h.struck) => refused.push(format!(
                "§ {addr} is struck, and the published tree, the fork point with the default branch, does not hold the strike yet: commit the strike on the default branch, and on a branch take that commit in, before `compress`."
            )),
            // § one sh08cg85f.k@f7vjc
            None => targets.push((law, None)),
            Some(letter) => {
                let clause = law
                    .clauses
                    .iter()
                    .find(|al| al.letter.as_deref() == Some(letter));
                let held_struck = held.is_some_and(|h| {
                    h.clauses
                        .iter()
                        .any(|al| al.letter.as_deref() == Some(letter) && al.struck)
                });
                match clause {
                    None => refused.push(format!("§ {id} has no clause ({letter}).")),
                    Some(al) if parse::is_tombstone_clause(al) => refused.push(format!(
                        "§ {addr} is a tombstone already: its text was compressed."
                    )),
                    Some(_) if law.struck => refused.push(format!(
                        "§ {addr} is a clause of a struck law: compress § {} instead.",
                        law.id
                    )),
                    Some(al) if !al.struck => {
                        refused.push(format!("§ {addr} is active: strike it first."));
                    }
                    Some(_) if !held_struck => refused.push(format!(
                        "§ {addr} is struck, and the published tree, the fork point with the default branch, does not hold the strike yet: commit the strike on the default branch, and on a branch take that commit in, before `compress`."
                    )),
                    // § one pxb8k3rpp.i@3yvhf
                    Some(_) => targets.push((law, Some(letter.to_string()))),
                }
            }
        }
        // § end wt9yvd3gw.c
    }
    let mut cuts = Cuts::new();
    let mut actions = Vec::new();
    let mut gones = Vec::new();
    let text = |rel: &Path| crate::side::read_to_string(root.join(rel));
    for (law, letter) in &targets {
        let gone = Gone {
            project: &project.key,
            ids: std::iter::once(&law.id)
                .chain(&law.aliases)
                .cloned()
                .collect(),
            letter: letter.as_deref(),
        };
        let cut = cuts
            .entry((project.key.clone(), law.loc.path.clone()))
            .or_default();
        match letter {
            None => {
                // § wt9yvd3gw.a@97vzs
                cut.block(law.loc.line, law.end);
                for al in &law.clauses {
                    cut.block(al.loc.line, al.end);
                }
                actions.push(format!(
                    "REMOVE {}:{} § {}",
                    law.loc.path.display(),
                    law.loc.line,
                    law.id
                ));
                // § end wt9yvd3gw.a
            }
            Some(letter) => {
                // § wt9yvd3gw.b@341x0
                let al = law
                    .clauses
                    .iter()
                    .find(|al| al.letter.as_deref() == Some(letter.as_str()))
                    .expect("a clause the address resolved to");
                let line = text(&law.loc.path)?
                    .lines()
                    .nth(al.loc.line - 1)
                    .unwrap_or_default()
                    .to_string();
                if let Some(stone) = tombstone(&line, letter) {
                    cut.rewrites.insert(al.loc.line, stone);
                }
                for body in al.loc.line + 1..=al.end {
                    cut.block(body, body);
                }
                actions.push(format!(
                    "ABROGATE {}:{} § {}.{letter}",
                    law.loc.path.display(),
                    al.loc.line,
                    law.id
                ));
                // § end wt9yvd3gw.b
            }
        }
        gones.push((gone, letter.is_none().then_some(*law)));
    }
    // Every target's lines and every adoption body are cut before any reference is read, so a
    // reference that goes with them refuses nothing, whatever the order of the addresses.
    let others: Vec<(&ProjectRef, Option<Scan>)> = ws
        .local()
        .into_iter()
        .map(|other| {
            let owned = (other.key != project.key)
                .then(|| parse::scan_root(&other.dir))
                .transpose()?;
            Ok((other, owned))
        })
        .collect::<Result<_>>()?;
    let all = Gones(gones.iter().map(|(gone, _)| gone.clone()).collect());
    for (other, owned) in &others {
        let other_scan = owned.as_ref().unwrap_or(&scan);
        unmark(&all, other, other_scan, &mut cuts, &mut actions)?;
    }
    for (gone, leaving) in &gones {
        for (other, owned) in &others {
            let other_scan = owned.as_ref().unwrap_or(&scan);
            drop_references(
                gone,
                other,
                other_scan,
                *leaving,
                &mut cuts,
                &mut actions,
                &mut refused,
            )?;
        }
    }
    if !refused.is_empty() {
        // § wt9yvd3gw.c@7qhp9
        bail!(
            "compress refuses, and nothing was written:\n  {}",
            refused.join("\n  ")
        );
        // § end wt9yvd3gw.c
    }
    for action in &actions {
        crate::say!("  {}", crate::out::step(dry_run, action));
    }
    // § z0xqn70bp@vv14p
    let flag = match on_default_branch {
        true => " --on-default-branch",
        false => "",
    };
    // § end z0xqn70bp
    if write_cuts(
        ws,
        &cuts,
        dry_run,
        dry_run,
        &format!("compress {typed}{flag}"),
        "",
    )? {
        crate::say!("✓ Compressed § {typed}.");
    }
    Ok(())
}

/// A clause line cut to its letter and the tombstone `**Retired.**`. A row clause keeps a cell for
/// each column of its table.
pub(crate) fn tombstone(line: &str, letter: &str) -> Option<String> {
    let token = format!("({letter})");
    let pos = line.find(&token)?;
    let stone = format!("{} **Retired.**", &line[..pos + token.len()]);
    if !line.trim_start().starts_with('|') {
        return Some(stone);
    }
    // § wqhsnrn8a.i@09f86
    let rest = parse::mask_inline_code(&line[pos..]);
    let others = rest.trim_end().trim_end_matches('|').matches('|').count();
    Some(format!("{stone} |{}", " |".repeat(others)))
}

/// Writes every cut and re-pins the pins it alone moved, on a copy for a dry run, each re-pin
/// said as one it would take when `said_dry`. True when the tree was written.
pub(crate) fn write_cuts(
    ws: &Workspace,
    cuts: &Cuts,
    dry_run: bool,
    said_dry: bool,
    again: &str,
    tail: &str,
) -> Result<bool> {
    let held = conserve::Held::before(ws, &ws.local(), None)?;
    // A strike moves the text its own marker hashes, which the deletion settles: that marker
    // stood for its code when it holds under the words that were struck.
    let read = conserve::Held::before(ws, &ws.local(), Some(&conserve::unstruck))?;
    let unread = unread(ws, cuts, &read)?;
    // § z50y8eyxx.e@vmkmn
    let sandbox = if dry_run {
        Some(write::Sandbox::of(ws)?)
    } else {
        None
    };
    let target = sandbox.as_ref().map_or(ws, |s| &s.ws);
    let mut reads = apply_cuts(target, cuts, &held)?;
    // § pzfzza8xe@c6kwv
    // The code a deleted marker held as drifted is an edit nobody read, and a pin around it now
    // reads that code: only a pin that reads alike without those deletions is moved by the write
    // alone.
    if let Some((copy, cuts)) = &unread {
        let without = apply_cuts(&copy.ws, cuts, &held)?;
        reads.retain(|pin, (_, _, now)| without.get(pin).is_some_and(|(.., then)| then == now));
    }
    // § end pzfzza8xe
    // § one wt9yvd3gw.d@aqxhk, t01d8tt8q.j@qk6fx
    conserve::repin(target, reads, said_dry, &|_, _| {
        ": the removal moved its span or a callee it follows".to_string()
    })?;
    if let Some(sandbox) = &sandbox {
        sandbox.show(ws)?;
        crate::say!("\nNothing was written: run `silcrow {again} --write` to write it.{tail}");
        return Ok(false);
    }
    // § end z50y8eyxx.e
    Ok(true)
}

/// Writes `cuts` on the tree of `ws`, and what each pin of `held` hashes to once they are.
fn apply_cuts(ws: &Workspace, cuts: &Cuts, held: &conserve::Held) -> Result<conserve::Reads> {
    let mut stands: BTreeMap<(&str, &Path), BTreeMap<usize, usize>> = BTreeMap::new();
    for ((key, rel), cut) in cuts {
        let dir = &local(ws, key)?.dir;
        let text = crate::side::read_to_string(dir.join(rel))?;
        let kept = cut.kept(&text).into_iter().enumerate();
        stands.insert((key, rel), kept.map(|(now, (was, _))| (was, now)).collect());
        let writes = vec![(rel.clone(), cut.apply(&text))];
        write::apply(&WritePlan { writes }, dir, false)?;
    }
    held.reads(ws, &|key, rel, line| match stands.get(&(key, rel)) {
        Some(stands) => stands.get(&line).copied(),
        None => Some(line),
    })
}

fn local<'a>(ws: &'a Workspace, key: &str) -> Result<&'a ProjectRef> {
    ws.get(key).with_context(|| format!("no project `{key}`"))
}

/// `cuts` with each marker they delete that does not hold left in place with its end, and the
/// copy of the tree to write them on. None when every marker they delete holds.
fn unread(
    ws: &Workspace,
    cuts: &Cuts,
    held: &conserve::Held,
) -> Result<Option<(write::Sandbox, Cuts)>> {
    let mut left = cuts.clone();
    let mut found = false;
    for ((key, rel), cut) in &mut left {
        let text = crate::side::read_to_string(local(ws, key)?.dir.join(rel))?;
        let ends = span::file_ends(rel, &text).pairs;
        for row in span::marker_rows(rel, &text, None) {
            let stays = match cut.rewrites.get(&(row.idx + 1)) {
                Some(next) => crate::marker::markers_in_line(next),
                None if cut.lines.contains(&(row.idx + 1)) => Vec::new(),
                None => continue,
            };
            let mut gone = row.markers.iter().filter(|m| !stays.contains(m));
            if gone.all(|m| {
                let digest = m.digest.clone().unwrap_or_default();
                held.holds(key, &(rel.clone(), row.idx, digest))
            }) {
                continue;
            }
            found = true;
            for idx in std::iter::once(&row.idx).chain(ends.get(&row.idx)) {
                cut.lines.remove(&(idx + 1));
                cut.rewrites.remove(&(idx + 1));
            }
        }
    }
    match found {
        true => Ok(Some((write::Sandbox::of(ws)?, left))),
        false => Ok(None),
    }
}

/// Every marker and explicit end of the law in one project, and every adoption of it there.
fn unmark(
    gone: &Gones,
    project: &ProjectRef,
    scan: &Scan,
    cuts: &mut Cuts,
    actions: &mut Vec<String>,
) -> Result<()> {
    // § a74wk4ecd@pgq4w
    // § tavfa9ps9.h@3v98t
    let mut files: BTreeSet<PathBuf> = walk::code_files(&project.dir)?.into_iter().collect();
    files.extend(walk::doc_files(&project.dir)?);
    for path in files {
        let text = crate::side::read_to_string(&path)?;
        if !text.contains('§') {
            continue;
        }
        let rel = PathBuf::from(parse::display_path(&path, &project.dir));
        for row in span::marker_rows(&rel, &text, None) {
            let idx = row.idx;
            let from = project.key.as_str();
            let names = |addr: &MarkerAddr| {
                gone.names(
                    from,
                    addr.project.as_deref(),
                    &addr.id,
                    addr.letter.as_deref(),
                )
            };
            let kept = crate::marker::is_one(row.line)
                .then(|| crate::marker::drop_from_one(row.line, names))
                .flatten();
            for addr in row.markers.into_iter().chain(row.end) {
                if names(&addr) {
                    let cut = cuts.entry((project.key.clone(), rel.clone())).or_default();
                    match &kept {
                        Some(next) => {
                            cut.rewrites.insert(idx + 1, next.clone());
                        }
                        None => {
                            cut.lines.insert(idx + 1);
                        }
                    }
                    actions.push(format!(
                        "[{}] UNMARK {}:{} § {}",
                        project.key,
                        rel.display(),
                        idx + 1,
                        addr.display()
                    ));
                }
            }
        }
    }
    // § one zrsmexfjm.g@dkedz
    for adoption in &scan.adoptions {
        if adoption.project == project.key
            || !gone.names(
                &project.key,
                Some(&adoption.project),
                &adoption.id,
                adoption.letter.as_deref(),
            )
        {
            continue;
        }
        let line = adoption.loc.line;
        cuts.entry((project.key.clone(), adoption.loc.path.clone()))
            .or_default()
            .block(line, adoption.end);
        actions.push(format!(
            "[{}] UNADOPT {}:{line}",
            project.key,
            adoption.loc.path.display()
        ));
    }
    // § end tavfa9ps9.h
    Ok(())
}

/// Every mention of a struck address in the documentation of one project, struck in its turn.
fn strike_mentions(
    gone: &Gones,
    project: &ProjectRef,
    scan: &Scan,
    cuts: &mut Cuts,
    actions: &mut Vec<String>,
) -> Result<()> {
    // § a74wk4ecd.d@9jwsd
    let from = project.key.as_str();
    let names = |qualifier: Option<&str>, id: &str, letter: Option<&str>| {
        gone.names(from, qualifier, id, letter)
    };
    let lines: BTreeSet<(&PathBuf, usize)> = scan
        .mentions
        .iter()
        .filter(|ptr| {
            let Target::Stable { id, letter } = &ptr.target;
            names(ptr.project.as_deref(), id, letter.as_deref())
        })
        .map(|ptr| (&ptr.loc.path, ptr.loc.line))
        .collect();
    // A strike reads as one only in Markdown and MDX. Elsewhere the mention stays and warns.
    // § one tavfa9ps9.i@y9ffs
    for (path, line) in lines
        .into_iter()
        .filter(|(path, _)| crate::marker::Dialect::of(path).is_markdown())
    {
        let text = crate::side::read_to_string(project.dir.join(path))?;
        let Some(next) = text
            .lines()
            .nth(line - 1)
            .and_then(|l| parse::strike_mentions(l, names))
        else {
            continue;
        };
        cuts.entry((from.to_string(), path.clone()))
            .or_default()
            .rewrites
            .insert(line, next);
        actions.push(format!("[{from}] STRIKE {}:{line}", path.display()));
    }
    // § end a74wk4ecd.d
    Ok(())
}

/// Every cite and mention of what `compress` takes in one project: a line that holds only
/// references to it goes, and any other one refuses.
/// The text of `leaving`, a law that goes as a whole, holds no reference that refuses.
fn drop_references(
    gone: &Gone,
    project: &ProjectRef,
    scan: &Scan,
    leaving: Option<&Law>,
    cuts: &mut Cuts,
    actions: &mut Vec<String>,
    refused: &mut Vec<String>,
) -> Result<()> {
    // § wt9yvd3gw.a@es3dm
    let key = project.key.as_str();
    let refs: Vec<_> = scan
        .pointers
        .iter()
        .filter(|p| p.kind == PointerKind::Cite)
        .chain(&scan.mentions)
        .collect();
    let names = |ptr: &crate::model::Pointer| {
        let Target::Stable { id, letter } = &ptr.target;
        gone.names(key, ptr.project.as_deref(), id, letter.as_deref())
    };
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    for ptr in refs.iter().filter(|p| names(p)) {
        let (path, line) = (&ptr.loc.path, ptr.loc.line);
        let cut = cuts.entry((key.to_string(), path.clone())).or_default();
        if cut.lines.contains(&line) || cut.rewrites.contains_key(&line) {
            continue;
        }
        // § tavfa9ps9.k@xjsxn
        let at = format!("[{key}] {}:{line}", path.display());
        // § wt9yvd3gw.c@bfq18
        let own = leaving.filter(|_| key == gone.project);
        if let Some(holder) = law_text_at(scan, own, path, line) {
            refused.push(format!("{at}: § {holder} names it in its text, and its id or its pins would move. Rewrite it first."));
            continue;
        }
        // § end wt9yvd3gw.c
        if !texts.contains_key(path) {
            texts.insert(
                path.clone(),
                crate::side::read_to_string(project.dir.join(path))?,
            );
        }
        let text = texts[path].lines().nth(line - 1).unwrap_or_default();
        let alone = refs
            .iter()
            .filter(|p| p.loc.path == *path && p.loc.line == line)
            .all(|p| names(p));
        if alone && parse::is_reference_only(text) {
            // § tavfa9ps9.l@p44qv
            cut.block(line, line);
            actions.push(format!("UNCITE {at}"));
        } else {
            refused.push(format!("{at}: names it in prose."));
        }
        // § end tavfa9ps9.k
    }
    Ok(())
}

/// The law, other than `leaving`, whose head or clause holds that line.
fn law_text_at(scan: &Scan, leaving: Option<&Law>, path: &Path, line: usize) -> Option<String> {
    scan.laws
        .iter()
        .filter(|law| leaving.is_none_or(|l| l.id != law.id) && law.loc.path == path)
        .find(|law| {
            (law.loc.line..=law.end).contains(&line)
                || law
                    .clauses
                    .iter()
                    .any(|al| (al.loc.line..=al.end).contains(&line))
        })
        .map(|law| law.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_takes_its_blank_line_and_a_marker_line_goes_alone() {
        let mut cut = Cut::default();
        cut.block(3, 3);
        cut.block(5, 5);
        let note = "# A\n\n**§ abcdefgh1 ~~Old.~~**\n\n- (a) ~~First.~~\n\n**§ abcdefgh2 Kept.**\n";
        assert_eq!(cut.apply(note), "# A\n\n**§ abcdefgh2 Kept.**\n");
        let mut cut = Cut::default();
        cut.lines.insert(2);
        let code = "fn f() {\n    // § abcdefgh1\n\n    g();\n}\n";
        assert_eq!(cut.apply(code), "fn f() {\n\n    g();\n}\n");
    }

    #[test]
    fn a_row_clause_tombstone_keeps_the_columns_of_its_table() {
        assert_eq!(
            tombstone("- (b) ~~Struck.~~", "b").as_deref(),
            Some("- (b) **Retired.**")
        );
        assert_eq!(
            tombstone("| (b) | ~~from~~ | ~~`a | b`~~ | ~~to~~ |", "b").as_deref(),
            Some("| (b) **Retired.** | | | |")
        );
        assert_eq!(
            tombstone("| (c) ~~Edited~~ | ~~remints~~", "c").as_deref(),
            Some("| (c) **Retired.** | |")
        );
        let note = "**§ abcdefgh1 Law.**\n\n| row | from | to |\n| --- | --- | --- |\n| (a) | x | y |\n| (b) **Retired.** | | |\n";
        let law = &parse::scan_text(Path::new("n.md"), note).laws[0];
        assert!(law.clauses[1].struck, "{:?}", law.clauses[1]);
    }

    #[test]
    fn a_law_is_named_by_any_of_its_ids_from_its_project_or_qualified() {
        let gone = Gone {
            project: ".",
            ids: BTreeSet::from(["abcdefgh1".to_string(), "abcdefgh2".to_string()]),
            letter: None,
        };
        assert!(gone.names(".", None, "abcdefgh1", Some("a")));
        assert!(gone.names("lib", Some("."), "abcdefgh2", None));
        assert!(!gone.names("lib", None, "abcdefgh1", None));
        assert!(!gone.names(".", None, "abcdefgh3", None));
        let clause = Gone {
            letter: Some("b"),
            ..gone
        };
        assert!(clause.names(".", None, "abcdefgh1", Some("b")));
        assert!(!clause.names(".", None, "abcdefgh1", Some("a")));
        assert!(!clause.names(".", None, "abcdefgh1", None));
    }
}
