use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::address::{self, Address};
use crate::hash;
use crate::marker::MarkerAddr;
use crate::parse;
use crate::published;
use crate::remove;
use crate::resolve;
use crate::span;
use crate::workspace::{ProjectRef, Workspace};
use crate::write;

/// Accept each address as it now stands, in the project it names, an address given twice once.
/// `here` is the project the verb runs in, which names each address back as it was typed.
pub fn run(ws: &Workspace, here: &ProjectRef, addrs: &[Address], dry_run: bool) -> Result<()> {
    // § xnsbksxv6.k@febh9
    let mut unique: Vec<&Address> = Vec::new();
    for addr in addrs {
        if !unique.contains(&addr) {
            unique.push(addr);
        }
    }
    unique.sort_by(|a, b| {
        (&a.project.key, &a.id, &a.letter).cmp(&(&b.project.key, &b.id, &b.letter))
    });
    // A remint is accepted alone, so several addresses read as several in every project.
    let several = unique.len() > 1;
    // § xnsbksxv6.l@eh468
    let mut by_project: Vec<(&ProjectRef, Vec<&Address>)> = Vec::new();
    for addr in unique {
        let at = match addr.project.external {
            true => here,
            false => addr.project,
        };
        match by_project.iter_mut().find(|(p, _)| p.key == at.key) {
            Some((_, of)) => of.push(addr),
            None => by_project.push((at, vec![addr])),
        }
    }
    // An address names one law wherever its markers sit: a project that pins the law of another
    // re-pins those markers with it, as that project's `accept` of the qualified address does.
    let locals = ws.local();
    let mut scans: BTreeMap<String, parse::Scan> = BTreeMap::new();
    let mut pinned_elsewhere: Vec<(&ProjectRef, &Address)> = Vec::new();
    for (project, addrs) in by_project.iter().filter(|(p, _)| !p.external) {
        let scan = parse::scan_root(&project.dir)?;
        for addr in addrs {
            let repins = match step(ws, project, &scan, addr) {
                Ok(Step::Repin(_)) => true,
                Ok(Step::Law(law)) => hash::mint_id(&law.name) == law.id,
                _ => false,
            };
            if !repins {
                continue;
            }
            for other in locals.iter().filter(|q| q.key != project.key) {
                if !scans.contains_key(&other.key) {
                    scans.insert(other.key.clone(), parse::scan_root(&other.dir)?);
                }
                let pins = scans[&other.key].pointers.iter().any(|p| {
                    p.kind == crate::model::PointerKind::Implements
                        && p.project.as_deref() == Some(project.key.as_str())
                        && matches!(&p.target, crate::model::Target::Stable { id, .. } if *id == addr.id)
                });
                if pins {
                    pinned_elsewhere.push((other, addr));
                }
            }
        }
    }
    for (other, addr) in pinned_elsewhere {
        match by_project.iter_mut().find(|(p, _)| p.key == other.key) {
            Some((_, of)) => of.push(addr),
            None => by_project.push((other, vec![addr])),
        }
    }
    by_project.sort_by(|a, b| a.0.key.cmp(&b.0.key));
    // A dry run and a write fail alike, before either prints a step.
    if by_project.len() > 1 {
        // The run itself starts again from the tree the dry read staged nothing into.
        crate::side::unstaged_after(|| -> Result<()> {
            for (project, addrs) in &by_project {
                crate::out::held(|| run_in(ws, here, project, addrs, several, true)).0?;
            }
            Ok(())
        })?;
    }
    for (project, addrs) in &by_project {
        if by_project.len() == 1 {
            run_in(ws, here, project, addrs, several, dry_run)?;
            continue;
        }
        let (result, written) =
            crate::out::held(|| run_in(ws, here, project, addrs, several, dry_run));
        crate::out::release(tag_repins(&written, &project.key).as_bytes());
        result?;
    }
    // § end xnsbksxv6.l
    Ok(())
}

/// `written`, with each re-pin step tagged with `key`, the project it writes in, as every other
/// step of a run over several projects is.
fn tag_repins(written: &[u8], key: &str) -> String {
    // § z50y8eyxx.h@9hh0w
    String::from_utf8_lossy(written)
        .split_inclusive('\n')
        .map(|line| {
            let step = line.trim_start();
            match step.starts_with("REPIN ") || step.starts_with("would REPIN ") {
                true => format!("{}[{key}] {step}", &line[..line.len() - step.len()]),
                false => line.to_string(),
            }
        })
        .collect()
}

fn run_in(
    ws: &Workspace,
    here: &ProjectRef,
    project: &ProjectRef,
    addrs: &[&Address],
    several: bool,
    dry_run: bool,
) -> Result<()> {
    match addrs {
        [addr] if !several => run_one(ws, here, project, addr, dry_run),
        _ => run_many(ws, here, project, addrs, dry_run),
    }
}

/// Re-pin several addresses in one reading of the tree, and unmark each struck one, after every
/// one of them resolved, so a failing address writes nothing for any.
fn run_many(
    ws: &Workspace,
    here: &ProjectRef,
    project: &ProjectRef,
    addrs: &[&Address],
    dry_run: bool,
) -> Result<()> {
    // § xnsbksxv6.k@nv5fk
    let scan = parse::scan_root(&project.dir)?;
    let typed: Vec<String> = addrs.iter().map(|addr| addr.from(here)).collect();
    let mut repins = Vec::new();
    let mut unmarks = Vec::new();
    let mut declared = Vec::new();
    for (resolved, addr) in addrs.iter().zip(&typed) {
        match step(ws, project, &scan, resolved) {
            Ok(Step::Repin(at)) => repins.push(at),
            Ok(Step::Law(law)) if hash::mint_id(&law.name) == law.id => repins.push(law.id.clone()),
            Ok(Step::Unmark(law, letter)) => unmarks.push((law, letter)),
            Ok(Step::Declared(declaring, local)) => {
                // Its refusals read the declaring project's history, which the copy below
                // lacks: each is settled here, on the tree.
                let theirs = parse::scan_root(&declaring.dir)?;
                let own = address::resolve(ws, Some(&declaring), &local)?;
                if let Err(e) = step(ws, &declaring, &theirs, &own) {
                    return Err(e.context(format!("§ {addr} fails, so nothing was written")));
                }
                declared.push((declaring, local, addr.as_str()));
            }
            Ok(Step::Law(_)) => bail!(
                "§ {addr} would remint a law, which is accepted alone: run `silcrow accept {addr}` on its own. Nothing was written."
            ),
            Err(e) => return Err(e.context(format!("§ {addr} fails, so nothing was written"))),
        }
    }
    refuse_unhashable(&project.dir, &repins)?;
    let mode = if dry_run { Mode::DryRun } else { Mode::Write };
    if unmarks.is_empty() && declared.is_empty() {
        return repin_as(ws, project, &repins, mode, &typed.join(" "));
    }
    let targets: Vec<(&crate::model::Law, Option<&str>)> = unmarks
        .iter()
        .map(|(law, letter)| (*law, letter.as_deref()))
        .collect();
    if repins.is_empty() && declared.is_empty() {
        return remove::unmark_struck(ws, project, &scan, &targets, None, dry_run);
    }
    // Every step runs on a copy, each reading what the one before wrote, and the tree takes
    // their result in one write.
    let sandbox = write::Sandbox::of(ws)?;
    let here = sandbox.project(project)?.clone();
    if !targets.is_empty() {
        remove::unmark_struck_in(&sandbox.ws, &here, &scan, &targets, None, dry_run, true)?;
    }
    // § zrsmexfjm.g@ccz7k
    // A struck address of another project is accepted as its declaring project accepts it.
    for (declaring, local, addr) in &declared {
        // An external project is read where it is: the copy holds only local ones, and
        // nothing is written there.
        let there = match declaring.external {
            true => declaring.clone(),
            false => sandbox.project(declaring)?.clone(),
        };
        let theirs = parse::scan_root(&there.dir)?;
        let own = address::resolve(&sandbox.ws, Some(&there), local)?;
        let Step::Unmark(law, letter) = step(&sandbox.ws, &there, &theirs, &own)? else {
            bail!(
                "§ {addr} is no struck address of project `{}`",
                declaring.key
            );
        };
        remove::unmark_struck_in(
            &sandbox.ws,
            &there,
            &theirs,
            &[(law, letter.as_deref())],
            Some(addr),
            dry_run,
            true,
        )?;
    }
    // § end zrsmexfjm.g
    if !repins.is_empty() {
        let mode = if dry_run { Mode::Sandbox } else { Mode::Staged };
        repin_in(&sandbox.ws, &here, &repins, mode)?;
    }
    let all = typed.join(" ");
    if dry_run {
        sandbox.show(ws)?;
        nothing_written(&all);
    } else {
        sandbox.commit(ws)?;
        crate::say!("✓ Accepted {}.", shown(&typed));
    }
    Ok(())
}

/// Re-pin every address with a drifted pin in each of `projects`, after every address of every
/// project resolved to a re-pin and every pin of them hashes, so a failing one writes nothing.
/// With `paths`, absolute, only the drifted pins that sit in or read one of them, and no other
/// pin of their addresses: `label` names those flags.
pub fn run_drifted(
    ws: &Workspace,
    projects: &[&ProjectRef],
    paths: &[PathBuf],
    label: Option<&str>,
    dry_run: bool,
) -> Result<()> {
    // § xnsbksxv6.h@v3hfm
    let tagged = projects.len() > 1;
    let mut plans = Vec::new();
    for project in projects {
        let mut addrs = BTreeSet::new();
        let mut lines = BTreeSet::new();
        for (drift, reads) in crate::check::drifted_pins(ws, project)? {
            // § xnsbksxv6.i@j2g12
            if !paths.is_empty() && !reads.iter().any(|read| paths.contains(read)) {
                continue;
            }
            lines.insert((drift.path.clone(), drift.line - 1));
            // § end xnsbksxv6.i
            let addr = MarkerAddr {
                digest: None,
                ..drift.pin
            }
            .display();
            let named = format!(
                "DRIFTED {}{}:{} § {addr}",
                tag(tagged, project),
                drift.path.display(),
                drift.line,
            );
            crate::say!("  {}", crate::out::step(dry_run, &named));
            addrs.insert(addr);
        }
        let scan = parse::scan_root(&project.dir)?;
        for addr in &addrs {
            match step(ws, project, &scan, &address::resolve(ws, Some(project), addr)?) {
                Ok(Step::Repin(_)) => {}
                Ok(Step::Law(law)) if hash::mint_id(&law.name) == law.id => {}
                Ok(Step::Unmark(..) | Step::Declared(..)) => bail!(
                    "{}§ {addr} is struck: its markers go with `silcrow accept {addr}`, which keeps its text. Nothing was written.",
                    tag(tagged, project)
                ),
                Ok(Step::Law(_)) => bail!(
                    "{}§ {addr} would remint a law, which is accepted alone: run `silcrow accept {addr}` on its own. Nothing was written.",
                    tag(tagged, project)
                ),
                Err(e) => {
                    return Err(e.context(format!(
                        "{}§ {addr} fails, so nothing was written",
                        tag(tagged, project)
                    )))
                }
            }
        }
        let addrs: Vec<String> = addrs.into_iter().collect();
        refuse_unhashable(&project.dir, &addrs)?;
        plans.push((project, addrs, lines));
    }
    let mode = if dry_run { Mode::DryRun } else { Mode::Write };
    let again = match (tagged, label) {
        (true, None) => "--drifted --all".to_string(),
        (false, None) => "--drifted".to_string(),
        (true, Some(label)) => format!("--drifted --all {label}"),
        (false, Some(label)) => format!("--drifted {label}"),
    };
    // § xnsbksxv6.j@6q46z
    let mut planned = Vec::new();
    for (project, addrs, lines) in plans {
        let repins = match (addrs.is_empty(), paths.is_empty()) {
            (true, _) => None,
            (false, true) => Some(plan_as(ws, project, &addrs, mode)?),
            (false, false) => Some(plan_lines(ws, project, &addrs, &lines, mode)?),
        };
        planned.push((project, addrs, repins));
    }
    // § end xnsbksxv6.j
    let done = match paths.is_empty() {
        true => None,
        false => Some("✓ Re-pinned each pin named above, and no other pin of its address."),
    };
    for (project, addrs, repins) in planned {
        if tagged {
            crate::say!("[{}]", project.key);
        }
        let Some(repins) = repins else {
            crate::say!("✓ No pin drifts.");
            continue;
        };
        let done = done.map_or_else(|| format!("✓ Re-pinned {}.", shown(&addrs)), str::to_string);
        write_repins(ws, project, &repins, &addrs, mode, &again, &done)?;
    }
    Ok(())
}

/// The `[project] ` a line names when several projects are accepted at once.
fn tag(tagged: bool, project: &ProjectRef) -> String {
    match tagged {
        true => format!("[{}] ", project.key),
        false => String::new(),
    }
}

/// What accepting `addr` takes: a re-pin of the address it resolves to, a law to remint or
/// re-pin, or the markers of a struck law or clause to delete.
enum Step<'a> {
    Repin(String),
    Law(&'a parse::Law),
    Unmark(&'a parse::Law, Option<String>),
    /// A struck address of another project, accepted as its declaring project would.
    Declared(ProjectRef, String),
}

fn step<'a>(
    ws: &Workspace,
    project: &ProjectRef,
    scan: &'a parse::Scan,
    addr: &Address,
) -> Result<Step<'a>> {
    let origin = (addr.project.key != project.key).then_some(addr.project);
    let local = addr.local();
    let local = local.as_str();
    let (id, letter) = (addr.id.as_str(), addr.letter.as_deref());
    if id.len() != 9 {
        bail!(
            "accept expects `[projectpath:]id` or `[projectpath:]id.letter`, with a 9-character id"
        );
    }
    if let Some(declaring) = origin {
        // § zrsmexfjm.g@9xe35
        let theirs = parse::scan_root(&declaring.dir)?;
        let law = theirs.laws.iter().find(|law| law.id == id);
        let struck = law.is_some_and(|law| {
            law.struck
                || letter.is_some_and(|l| {
                    law.clauses
                        .iter()
                        .any(|al| al.letter.as_deref() == Some(l) && al.struck)
                })
        });
        if let Some(law) = law.filter(|_| struck) {
            let current = match letter {
                Some(letter) => format!("{}.{letter}", law.id),
                None => law.id.clone(),
            };
            return Ok(Step::Declared(declaring.clone(), current));
        }
        // § end zrsmexfjm.g
        return repin_qualified(ws, project, declaring, id, letter).map(Step::Repin);
    }
    let Some(law) = scan.laws.iter().find(|law| law.id == id) else {
        bail!("no declared law carries § {id}");
    };
    if let Some(letter) = letter {
        let Some(clause) = law
            .clauses
            .iter()
            .find(|al| al.letter.as_deref() == Some(letter))
        else {
            bail!("§ {id} has no clause ({letter})");
        };
        if law.struck || clause.struck {
            refuse_reworded(ws, project, law)?;
            return Ok(Step::Unmark(law, Some(letter.to_string())));
        }
        return Ok(Step::Repin(local.to_string()));
    }
    // § a74wk4ecd.c@r0crb
    if law.struck {
        refuse_reworded(ws, project, law)?;
        return Ok(Step::Unmark(law, None));
    }
    // § end a74wk4ecd.c
    Ok(Step::Law(law))
}

/// Refuses a struck law reworded as it was struck, or whose published strike reads otherwise,
/// as `check` fails it.
fn refuse_reworded(ws: &Workspace, project: &ProjectRef, law: &parse::Law) -> Result<()> {
    // § sh08cg85f.p@0aq6y
    if !law.struck {
        return Ok(());
    }
    let tree = match base_of(ws, project)? {
        Some(base) => Some(published::at(&project.dir, &base)?),
        None => None,
    };
    let held = tree.as_ref().and_then(|t| t.law_of(law));
    let refuse = |refusal: String| match project.external {
        true => anyhow::anyhow!("[{}] {refusal}", project.key),
        false => anyhow::anyhow!("{refusal}"),
    };
    // § sh08cg85f.o@hperb
    if let Some(refusal) = held.and_then(|held| resolve::struck_text_moved(held, law)) {
        return Err(refuse(refusal));
    }
    // § end sh08cg85f.o
    match resolve::struck_reworded(held, law) {
        Some(refusal) => Err(refuse(refusal)),
        None => Ok(()),
    }
}

/// Accept a clause as it now stands. For a law whose sentence moved, remint the id,
/// rewrite every pointer, and keep the published id as an alias anchor in the head.
/// Then re-pin every marker of the clause.
fn run_one(
    ws: &Workspace,
    here: &ProjectRef,
    project: &ProjectRef,
    resolved: &Address,
    dry_run: bool,
) -> Result<()> {
    // § xnsbksxv6.b@mfwbg
    let root = project.dir.as_path();
    let scan = parse::scan_root(root)?;
    let addr = resolved.from(here);
    let addr = addr.as_str();
    let law = match step(ws, project, &scan, resolved)? {
        Step::Repin(at) => return repin(ws, project, &at, addr, dry_run),
        // § one a74wk4ecd@wvjwv, sh08cg85f.i@f757n, pxb8k3rpp.f@wn9zw
        Step::Unmark(law, letter) => {
            return remove::unmark_struck(
                ws,
                project,
                &scan,
                &[(law, letter.as_deref())],
                (here.key != project.key).then_some(addr),
                dry_run,
            )
        }
        // § one a74wk4ecd@p97hc, zrsmexfjm.g@1ybw6
        Step::Declared(declaring, local) => {
            let theirs = parse::scan_root(&declaring.dir)?;
            let own = address::resolve(ws, Some(&declaring), &local)?;
            let Step::Unmark(law, letter) = step(ws, &declaring, &theirs, &own)? else {
                bail!(
                    "§ {addr} is no struck address of project `{}`",
                    declaring.key
                );
            };
            return remove::unmark_struck(
                ws,
                &declaring,
                &theirs,
                &[(law, letter.as_deref())],
                Some(addr),
                dry_run,
            );
        }
        Step::Law(law) => law,
    };
    let id = law.id.as_str();
    let new_id = hash::mint_id(&law.name);
    let old_sentences = head_sentences(root, std::iter::once(law))?;
    let names = |q: &ProjectRef, of_id: &str, p: &MarkerAddr| {
        let here = match p.project.as_deref() {
            None => q.key == project.key,
            Some(key) => key == project.key,
        };
        // A law pin of this project re-pins with the accepted law below, one of another
        // project only here.
        here && (p.letter.is_some() || q.key != project.key) && p.id == of_id
    };
    if new_id == id {
        let held = sentence_held(ws, project, project, &old_sentences, &|p| {
            names(project, id, p)
        })?;
        if held.is_empty() {
            return repin(ws, project, id, addr, dry_run);
        }
        // Two steps, the second reading what the first wrote: a dry run runs both on a copy.
        let sandbox = if dry_run {
            Some(write::Sandbox::of(ws)?)
        } else {
            None
        };
        let target = sandbox.as_ref().map_or(ws, |s| &s.ws);
        let here = match &sandbox {
            Some(s) => s.project(project)?.clone(),
            None => project.clone(),
        };
        let texts = resolve::project_pin_texts(target, &here)?;
        let plan = span::repin_at(&here.dir, texts, &held, &|p| names(project, id, p))?;
        for (rel, _) in &plan.writes {
            crate::say!(
                "  {} {} § {id} clauses, the carrying sentence they hash moved",
                repin_word(dry_run),
                rel.display()
            );
        }
        write::apply(&plan, &here.dir, false)?;
        let mode = if dry_run { Mode::Sandbox } else { Mode::Write };
        let result = repin_in(target, &here, &[id.to_string()], mode);
        if let Some(sandbox) = &sandbox {
            sandbox.show(ws)?;
            nothing_written(addr);
        }
        return result;
    }
    // § sh08cg85f.o@24srw
    if let Some(base) = published_base(ws)? {
        let tree = crate::published::at(root, &base)?;
        if let Some(refusal) = tree
            .law_of(law)
            .and_then(|held| resolve::struck_text_moved(held, law))
        {
            bail!("{refusal}");
        }
    }
    // § end sh08cg85f.o
    // § cmx8g7zp2.a@nz767
    if let Some(other) = scan.laws.iter().find(|other| other.id == new_id) {
        bail!(
            "§ {id} would remint to {new_id}, which the law at {}:{} already carries: a duplicate id is refused. Reword one of the two carrying sentences.",
            other.loc.path.display(),
            other.loc.line
        );
    }
    // § end cmx8g7zp2.a
    // § cmx8g7zp2.d@ng877
    if let Some(keeper) = scan
        .laws
        .iter()
        .find(|other| other.loc != law.loc && other.aliases.contains(&new_id))
    {
        bail!(
            "§ {id} would remint to {new_id}, an alias anchor of § {} at {}:{}: an alias anchor is a taken id, and a marker or a cite of it resolves to the law that keeps it. Reword the carrying sentence.",
            keeper.id,
            keeper.loc.path.display(),
            keeper.loc.line
        );
    }
    // § end cmx8g7zp2.d
    if !law.aliases.contains(&new_id) {
        // § cmx8g7zp2.b@7ym03
        let frozen = ws.frozen(root, &BTreeSet::from([new_id.clone()]))?;
        if frozen.contains(&new_id) {
            bail!(
                "§ {id} would remint to {new_id}, which a removed law carried in the published history: an id never comes back with another meaning. Reword the carrying sentence."
            );
        }
    }
    refuse_unhashable(root, &[id.to_string()])?;
    // § sh08cg85f.e@92wwy
    let mut remap = BTreeMap::new();
    remap.insert(id.to_string(), new_id.clone());
    let mut own = resolve::plan_remap(root, remap.clone())?;
    // § z75jh6fxe@f5g0c
    let mut others = Vec::new();
    for other in ws
        .local()
        .into_iter()
        .filter(|other| other.key != project.key)
    {
        let plan = resolve::plan_remap_qualified(&other.dir, &project.key, &remap)?;
        own.kept.extend(plan.kept.iter().cloned());
        others.push((other, plan.plan));
    }
    // § end z75jh6fxe
    if law.aliases.contains(&new_id) {
        // § n78k6apjw.e@69q4b
        let Some((_, text)) = own
            .plan
            .writes
            .writes
            .iter_mut()
            .find(|(rel, _)| *rel == law.loc.path)
        else {
            bail!(
                "{}: the remint of § {id} rewrote no head",
                law.loc.path.display()
            );
        };
        *text = drop_alias(text, law.loc.line, &new_id)?;
    }
    // A cite left in another law's carrying sentence resolves through the alias anchor.
    // § one n78k6apjw.d@qqhp5
    let alias = is_published(ws, root, id)? || own.kept.contains(id);
    // § one n78k6apjw.c@c18dk
    if alias {
        // § b73qzqyt9@ww4cd
        let Some((_, text)) = own
            .plan
            .writes
            .writes
            .iter_mut()
            .find(|(rel, _)| *rel == law.loc.path)
        else {
            bail!(
                "{}: the remint of § {id} rewrote no head",
                law.loc.path.display()
            );
        };
        *text = add_alias(text, law.loc.line, &new_id, id)?;
    }
    // A clause pin of the law hashes its address: the ones that held before the remint
    // re-pin with it, since nothing they bind but the id moved.
    // § xnsbksxv6.e@5erky
    let citing = citing_addresses(ws, project, &scan, id)?;
    let cites = |q: &ProjectRef, p: &MarkerAddr| {
        let key = p.project.as_deref().unwrap_or(&q.key);
        let letter = p.letter.as_ref().map_or(String::new(), |l| format!(".{l}"));
        citing.contains(&format!("{key}:{}{letter}", p.id))
    };
    let mut held = Vec::new();
    for q in std::iter::once(project).chain(others.iter().map(|(other, _)| *other)) {
        let at = sentence_held(ws, project, q, &old_sentences, &|p| {
            names(q, id, p) || cites(q, p)
        })?;
        held.push((q, at));
    }
    for action in &own.plan.actions {
        crate::say!("  {}", crate::out::step(dry_run, action));
    }
    for warn in &own.plan.warnings {
        crate::say!("  {}", resolve::warning_line(dry_run, warn));
    }
    if alias {
        let line = format!("ALIAS {} keeps #{id}", law.loc.path.display());
        crate::say!("  {}", crate::out::step(dry_run, &line));
    }
    // § z50y8eyxx.e@t7kpq
    let sandbox = if dry_run {
        Some(write::Sandbox::of(ws)?)
    } else {
        None
    };
    let target = sandbox.as_ref().map_or(ws, |s| &s.ws);
    let at = |q: &ProjectRef| -> Result<ProjectRef> {
        Ok(match &sandbox {
            Some(s) => s.project(q)?.clone(),
            None => q.clone(),
        })
    };
    write::apply(&own.plan.writes, &at(project)?.dir, false)?;
    for (other, plan) in &others {
        for warn in &plan.warnings {
            crate::say!("  [{}] {}", other.key, resolve::warning_line(dry_run, warn));
        }
        write::apply(&plan.writes, &at(other)?.dir, false)?;
    }
    for (q, held_at) in &held {
        let q = at(q)?;
        let texts = resolve::project_pin_texts(target, &q)?;
        let plan = span::repin_at(&q.dir, texts, held_at, &|p| {
            names(&q, &new_id, p) || cites(&q, p)
        })?;
        for (rel, next) in &plan.writes {
            let old = crate::side::read_to_string(q.dir.join(rel))?;
            for pin in repinned(&old, next) {
                let what = if names(&q, &new_id, &pin) && pin.letter.is_none() {
                    format!("the law § {new_id}")
                } else if names(&q, &new_id, &pin) {
                    format!("a clause of § {new_id}")
                } else {
                    format!("a law that cites § {new_id}")
                };
                crate::say!(
                    "  {} {} § {}, {what}: only the id moved",
                    repin_word(dry_run),
                    rel.display(),
                    pin.display()
                );
            }
        }
        write::apply(&plan, &q.dir, false)?;
    }
    let mode = if dry_run { Mode::Sandbox } else { Mode::Write };
    let result = repin_in(target, &at(project)?, std::slice::from_ref(&new_id), mode);
    if let Some(sandbox) = &sandbox {
        sandbox.show(ws)?;
        nothing_written(addr);
    }
    // § end z50y8eyxx.e
    // § end xnsbksxv6.e
    // § end sh08cg85f.e
    // § xnsbksxv6.f@e2srs
    match (dry_run, result) {
        (false, Ok(())) => {
            crate::say!("✓ {id} -> {new_id}");
            Ok(())
        }
        (false, Err(e)) => Err(e.context(format!("§ {id} is reminted to {new_id} and written"))),
        (true, result) => result,
    }
    // § end xnsbksxv6.f
}

/// The markers of `next` whose pin differs from the one on the same line of `old`, as a re-pin
/// writes them in place.
fn repinned(old: &str, next: &str) -> Vec<MarkerAddr> {
    old.lines()
        .zip(next.lines())
        .filter(|(was, now)| was != now)
        .flat_map(|(was, now)| {
            let before = crate::marker::markers_in_line(was);
            crate::marker::markers_in_line(now)
                .into_iter()
                .filter(move |pin| !before.contains(pin))
        })
        .collect()
}

/// Every address, `<projectpath>:<id>[.<letter>]`, of a law other than `id` whose pinned text
/// names `id`: the remint rewrites that cite and nothing else they hash.
fn citing_addresses(
    ws: &Workspace,
    project: &ProjectRef,
    own: &parse::Scan,
    id: &str,
) -> Result<BTreeSet<String>> {
    let cite = regex::Regex::new(&format!(r"\b{id}\b"))?;
    let scans = ws.law_scans(&project.key)?;
    let mut out = BTreeSet::new();
    for (key, scan) in std::iter::once((&project.key, own)).chain(&scans.scans) {
        for law in scan.laws.iter().filter(|law| law.id != id) {
            if cite.is_match(&law.pin_text()) {
                out.insert(format!("{key}:{}", law.id));
            }
            for clause in &law.clauses {
                if let Some(letter) = clause
                    .letter
                    .as_ref()
                    .filter(|_| cite.is_match(&clause.body))
                {
                    out.insert(format!("{key}:{}.{letter}", law.id));
                }
            }
        }
    }
    Ok(out)
}

/// The carrying sentence `HEAD` holds for each of `laws` whose sentence the tree changed, by
/// id: what its clause pins hashed until the sentence moved.
pub(crate) fn head_sentences<'a>(
    root: &Path,
    laws: impl Iterator<Item = &'a crate::model::Law>,
) -> Result<BTreeMap<String, String>> {
    let born = crate::git::git(root)
        .args(["rev-parse", "--verify", "-q", "HEAD"])
        .output()?;
    if !born.status.success() {
        return Ok(BTreeMap::new());
    }
    let head = published::at(root, "HEAD")?;
    Ok(laws
        .filter_map(|law| {
            let old = head.law_of(law)?;
            (old.name != law.name).then(|| (law.id.clone(), old.name.clone()))
        })
        .collect())
}

// § one xnsbksxv6.e@z2sqw, t01d8tt8q.f@04gz7
/// The pins of project `q` that `of` accepts and that hold, under the texts of the tree or
/// under those with each law of `owner` that `old` keys read with the sentence it maps to:
/// nothing they bind but that carrying sentence, or the id it mints, moved.
pub(crate) fn sentence_held(
    ws: &Workspace,
    owner: &ProjectRef,
    q: &ProjectRef,
    old: &BTreeMap<String, String>,
    of: &dyn Fn(&MarkerAddr) -> bool,
) -> Result<BTreeSet<(std::path::PathBuf, usize)>> {
    let mut held = span::held_pins(&q.dir, resolve::project_pin_texts(ws, q)?, of)?;
    if !old.is_empty() {
        let texts = span::PinTexts::with_sentences(
            &parse::scan_root(&q.dir)?,
            &ws.law_scans(&q.key)?,
            &owner.key,
            old,
        );
        held.extend(span::held_pins(&q.dir, texts, of)?);
    }
    Ok(held)
}

/// Fails, naming each parse error, when a pin of `addrs` cannot be hashed: a re-pin would
/// otherwise leave its old digest and report it as matching.
fn refuse_unhashable(root: &Path, addrs: &[String]) -> Result<()> {
    // § d1bc2zca5.c@w3fvz
    let errors = span::unhashable(root, &|p| addrs.contains(&p.display()))?;
    if errors.is_empty() {
        return Ok(());
    }
    for err in &errors {
        crate::say!("  {err}");
    }
    bail!(
        "{} pin(s) of {} cannot be hashed: write the code each line above names so the grammar parses it, then run `silcrow accept {}` again",
        errors.len(),
        shown(addrs),
        addrs.join(" ")
    )
}

/// The addresses as a line names them: `§ a, § b`.
fn shown(addrs: &[String]) -> String {
    addrs
        .iter()
        .map(|addr| format!("§ {addr}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A marker of another project's clause is re-pinned here; the law itself is that project's.
fn repin_qualified(
    ws: &Workspace,
    project: &ProjectRef,
    declaring: &ProjectRef,
    id: &str,
    letter: Option<&str>,
) -> Result<String> {
    // § xnsbksxv6.l@5g7mb
    let origin = declaring.key.as_str();
    let scans = ws.law_scans(&project.key)?;
    let Some(law) = scans.scans[&declaring.key]
        .laws
        .iter()
        .find(|law| law.id == id)
    else {
        bail!("project `{origin}` declares no § {id}");
    };
    Ok(match letter {
        Some(letter) => {
            if !law
                .clauses
                .iter()
                .any(|al| al.letter.as_deref() == Some(letter))
            {
                bail!("§ {origin}:{id} has no clause ({letter})");
            }
            format!("{origin}:{id}.{letter}")
        }
        None => format!("{origin}:{id}"),
    })
}

/// An id the base does not hold is provisional, so its remint keeps no alias anchor.
/// The comparison point `accept` reads what is published from: none outside git, where nothing
/// is.
fn published_base(ws: &Workspace) -> Result<Option<String>> {
    crate::base::published_if_any(ws)
}

/// The published base of the repository that holds `project`: an external project keeps its
/// history in its own.
fn base_of(ws: &Workspace, project: &ProjectRef) -> Result<Option<String>> {
    match project.external {
        true => published_base(&Workspace::discover(&project.dir)?),
        false => published_base(ws),
    }
}

fn is_published(ws: &Workspace, root: &Path, id: &str) -> Result<bool> {
    // § b73qzqyt9.a@c6ksr
    let Some(base) = published_base(ws)? else {
        return Ok(false);
    };
    Ok(published::at(root, &base)?.keys().contains(id))
}

/// The head at `line` without the alias anchor of `id`, which it now carries as its id.
pub(crate) fn drop_alias(text: &str, line: usize, id: &str) -> Result<String> {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let Some(head) = lines.get_mut(line - 1) else {
        bail!("head of § {id} is not at line {line}");
    };
    *head = head.replace(&format!("<a id=\"{id}\"></a>"), "");
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

pub fn add_alias(text: &str, line: usize, new_id: &str, old_id: &str) -> Result<String> {
    let anchor = format!("<a id=\"{new_id}\">{new_id}</a>");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let Some(head) = lines.get_mut(line - 1) else {
        bail!("head of § {new_id} is not at line {line}");
    };
    let Some(pos) = head.find(&anchor) else {
        bail!("head of § {new_id} carries no anchor to alias");
    };
    head.insert_str(pos + anchor.len(), &format!("<a id=\"{old_id}\"></a>"));
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Write,
    DryRun,
    /// A step of a dry run inside a `write::Sandbox`: it writes the copy, and the run shows
    /// the result once at its end.
    Sandbox,
    /// A step of a write inside a `write::Sandbox`, which the run writes back at its end.
    Staged,
}

/// Re-pins `addr`, a dry run naming `silcrow accept <typed> --write` as the write.
fn repin(
    ws: &Workspace,
    project: &ProjectRef,
    addr: &str,
    typed: &str,
    dry_run: bool,
) -> Result<()> {
    let mode = if dry_run { Mode::DryRun } else { Mode::Write };
    repin_as(ws, project, &[addr.to_string()], mode, typed)
}

fn repin_in(ws: &Workspace, project: &ProjectRef, addrs: &[String], mode: Mode) -> Result<()> {
    repin_as(ws, project, addrs, mode, &addrs.join(" "))
}

/// Re-pins `addrs`, a dry run naming `silcrow accept <again> --write` as the write.
fn repin_as(
    ws: &Workspace,
    project: &ProjectRef,
    addrs: &[String],
    mode: Mode,
    again: &str,
) -> Result<()> {
    let repins = plan_as(ws, project, addrs, mode)?;
    let done = format!("✓ Re-pinned {}.", shown(addrs));
    write_repins(ws, project, &repins, addrs, mode, again, &done)
}

/// The re-pins of one project, planned before any file is written, with the line that names
/// each.
struct Repins {
    plan: write::WritePlan,
    named: Vec<String>,
}

/// The re-pins of every marker of `addrs` in the project, a law taking each of its clauses.
fn plan_as(ws: &Workspace, project: &ProjectRef, addrs: &[String], mode: Mode) -> Result<Repins> {
    // § xnsbksxv6.m@9xers
    let root = project.dir.as_path();
    refuse_unhashable(root, addrs)?;
    let texts = resolve::project_pin_texts(ws, project)?;
    let addrs = &with_aliases(ws, project, addrs)?;
    // A law takes every pin of it, its clause markers included.
    let laws: BTreeSet<&str> = addrs
        .iter()
        .map(String::as_str)
        .filter(|addr| {
            !addr
                .rsplit_once(':')
                .map_or(*addr, |(_, local)| local)
                .contains('.')
        })
        .collect();
    let of = |p: &crate::marker::MarkerAddr| {
        let shown = p.display();
        addrs.contains(&shown)
            || shown
                .rsplit_once('.')
                .is_some_and(|(law, _)| laws.contains(law))
    };
    let plan = span::repin_where(root, &texts, &of)?;
    let mut named = Vec::new();
    for (rel, next) in &plan.writes {
        let text = crate::side::read_to_string(root.join(rel))?;
        let moved: BTreeSet<String> = repinned(&text, next)
            .into_iter()
            .filter(|p| of(p))
            .map(|p| MarkerAddr { digest: None, ..p }.display())
            .collect();
        for pin in moved {
            named.push(format!(
                "  {} {} § {pin}",
                repin_word(matches!(mode, Mode::DryRun | Mode::Sandbox)),
                rel.display()
            ));
        }
    }
    // § end xnsbksxv6.m
    Ok(Repins { plan, named })
}

/// `addrs` with each spelling through an alias anchor its law's head keeps: a marker that names
/// an alias is a pin of the law that keeps it.
fn with_aliases(ws: &Workspace, project: &ProjectRef, addrs: &[String]) -> Result<Vec<String>> {
    let mut scans: BTreeMap<String, parse::Scan> = BTreeMap::new();
    let mut out = addrs.to_vec();
    for addr in addrs {
        let (prefix, local) = match addr.rsplit_once(':') {
            Some((key, local)) => (format!("{key}:"), local),
            None => (String::new(), addr.as_str()),
        };
        let (id, letter) = match local.split_once('.') {
            Some((id, letter)) => (id, format!(".{letter}")),
            None => (local, String::new()),
        };
        let declaring = match prefix.strip_suffix(':') {
            Some(key) => match ws.get(key) {
                Some(found) => found,
                None => continue,
            },
            None => project,
        };
        if !scans.contains_key(&declaring.key) {
            scans.insert(declaring.key.clone(), parse::scan_root(&declaring.dir)?);
        }
        let Some(law) = scans[&declaring.key].laws.iter().find(|law| law.id == id) else {
            continue;
        };
        out.extend(
            law.aliases
                .iter()
                .map(|alias| format!("{prefix}{alias}{letter}")),
        );
    }
    Ok(out)
}

/// Names each re-pin of `repins` and writes them, a dry run naming `silcrow accept <again>
/// --write` as the write, and a write ending on `done`.
fn write_repins(
    ws: &Workspace,
    project: &ProjectRef,
    repins: &Repins,
    addrs: &[String],
    mode: Mode,
    again: &str,
    done: &str,
) -> Result<()> {
    // § xnsbksxv6.f@y7qjy
    for line in &repins.named {
        crate::say!("{line}");
    }
    // § t01d8tt8q.e@e76af
    if repins.plan.writes.is_empty() {
        crate::say!("✓ Every pin of {} already matches.", shown(addrs));
        return Ok(());
    }
    // § xnsbksxv6.j@hsr15
    write::apply(&repins.plan, &project.dir, mode == Mode::DryRun).with_context(|| {
        format!(
            "[{}] {}",
            project.key,
            crate::check::spelled(ws, project, "a write failed: each file written before it holds its new pins, every other file is as it was. Run `silcrow check` for the drift left.")
        )
    })?;
    // § end xnsbksxv6.j
    // § end t01d8tt8q.e
    match mode {
        Mode::DryRun => nothing_written(again),
        Mode::Write => crate::say!("{done}"),
        Mode::Sandbox | Mode::Staged => {}
    }
    Ok(())
}

/// The re-pins of the markers of `addrs` on `lines`, each a file and 0-based line, and of no
/// other pin of them.
fn plan_lines(
    ws: &Workspace,
    project: &ProjectRef,
    addrs: &[String],
    lines: &BTreeSet<(PathBuf, usize)>,
    mode: Mode,
) -> Result<Repins> {
    // § xnsbksxv6.i@m7r6t
    let root = project.dir.as_path();
    let texts = resolve::project_pin_texts(ws, project)?;
    let of = |p: &MarkerAddr| addrs.contains(&p.display());
    let plan = span::repin_at(root, texts, lines, &of)?;
    let mut named = Vec::new();
    for (rel, next) in &plan.writes {
        let text = crate::side::read_to_string(root.join(rel))?;
        for (idx, (was, now)) in text.lines().zip(next.lines()).enumerate() {
            if was == now {
                continue;
            }
            for pin in crate::marker::markers_in_line(was)
                .into_iter()
                .filter(|p| of(p))
            {
                named.push(format!(
                    "  {} {}:{} § {}",
                    repin_word(matches!(mode, Mode::DryRun | Mode::Sandbox)),
                    rel.display(),
                    idx + 1,
                    MarkerAddr {
                        digest: None,
                        ..pin
                    }
                    .display()
                ));
            }
        }
    }
    Ok(Repins { plan, named })
}

/// The word of a re-pin line: what a dry run would do, or what the write did.
fn repin_word(dry_run: bool) -> &'static str {
    // § z50y8eyxx.g@twrrg
    match dry_run {
        true => "would REPIN",
        false => "REPIN",
    }
}

/// The last line of a dry run of `accept`.
fn nothing_written(addr: &str) {
    // § z50y8eyxx.g@ytxa7
    crate::say!("\nNothing was written: run `silcrow accept {addr} --write` to write it.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_sits_after_the_anchor() {
        let text = "# N\n\n**§ <a id=\"vv137kd0v\">vv137kd0v</a> Sentence.**\n";
        let out = add_alias(text, 3, "vv137kd0v", "n0k16nsjq").unwrap();
        assert_eq!(
            out,
            "# N\n\n**§ <a id=\"vv137kd0v\">vv137kd0v</a><a id=\"n0k16nsjq\"></a> Sentence.**\n"
        );
        assert_eq!(hash::aliases_in(&out), vec!["n0k16nsjq".to_string()]);
    }

    #[test]
    fn a_remint_back_drops_the_alias_of_its_own_id() {
        let text = "# N\n\n**§ <a id=\"n0k16nsjq\">n0k16nsjq</a><a id=\"n0k16nsjq\"></a><a id=\"abcdefgh1\"></a> Sentence.**\n";
        assert_eq!(
            drop_alias(text, 3, "n0k16nsjq").unwrap(),
            "# N\n\n**§ <a id=\"n0k16nsjq\">n0k16nsjq</a><a id=\"abcdefgh1\"></a> Sentence.**\n"
        );
    }
}
