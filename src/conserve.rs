//! What every writing verb owes the pins of the tree it writes: each keeps its state.
use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::marker::{self, MarkerAddr};
use crate::model::Law;
use crate::resolve;
use crate::span::{self, CodeFile, PinTexts};
use crate::workspace::{ProjectRef, Workspace};
use crate::write::{self, WritePlan};

/// A pin of a file: its 0-based marker line and the digest it carries, which a rewrite of the
/// address it names keeps.
pub type Pin = (PathBuf, usize, String);

/// How a law's text is read for one more reading of its pins, given the key of its project.
pub type ReadAs<'a> = &'a dyn Fn(&str, &mut Law);

/// The pins of each project, by its key, that hold on the tree a write starts from.
pub struct Held(BTreeMap<String, BTreeSet<Pin>>);

/// What each pin that held hashes to on a later tree, with the line it stands on there. A pin
/// the write deleted, or one that tree cannot hash, has none.
pub type Reads = BTreeMap<(String, Pin), Read>;

type Read = (usize, MarkerAddr, String);

/// The 0-based line where a line of a file of a project stands after the write, if it stays.
pub type Kept<'a> = &'a dyn Fn(&str, &Path, usize) -> Option<usize>;

// § one xnsbksxv6.e@y5p6g, t01d8tt8q.f@k5nqv
/// Has each law of the project `owner` that `old` keys by its id read with the sentence it maps to:
/// a reworded law drifts its clause pins, which its remint takes back.
pub fn sentences<'a>(
    owner: &'a str,
    old: &'a BTreeMap<String, String>,
) -> impl Fn(&str, &mut Law) + 'a {
    move |key, law| {
        if let Some(sentence) = old.get(&law.id).filter(|_| key == owner) {
            law.name.clone_from(sentence);
        }
    }
}

/// Has each struck clause read without its tildes, as its pins hashed it until the strike.
pub fn unstruck(_: &str, law: &mut Law) {
    for clause in law.clauses.iter_mut().filter(|clause| clause.struck) {
        clause.body = crate::parse::without_strike(&clause.body);
    }
}

/// A write that keeps every line where it is.
pub fn in_place(_: &str, _: &Path, line: usize) -> Option<usize> {
    Some(line)
}

/// Every pin of the project at `root` that can be hashed, with its address and its digest now
/// under each of `texts`.
fn hashed(root: &Path, texts: &[PinTexts]) -> Result<Vec<(Pin, MarkerAddr, Vec<String>)>> {
    let code = CodeFile::read_all(root)?;
    let tests = crate::policy::TestPaths::at(root)?;
    let follow = crate::follow::FollowIndex::from_files(&code, &tests);
    let found = crate::par::map(
        code.iter().collect(),
        |file: &&CodeFile| file.text.len(),
        |file| {
            let mut out = Vec::new();
            if file.too_deep().is_some() {
                return out;
            }
            for (idx, line) in file.marker_lines() {
                if marker::is_one(line) && !file.has_span(idx) {
                    continue;
                }
                for pin in marker::markers_in_line(line) {
                    let now: Vec<String> = texts
                        .iter()
                        .filter_map(|texts| {
                            span::digest_at(file, idx, texts.of(&pin)?, &follow, false)
                        })
                        .collect();
                    if let Some((addr, digest)) = pin.split_digest() {
                        out.push(((file.rel.clone(), idx, digest), addr, now));
                    }
                }
            }
            out
        },
    );
    Ok(found.into_iter().flatten().collect())
}

impl Held {
    /// The pins of `projects` that hold on the tree of `ws`, under its law texts or under those
    /// `read_as` leaves each law with.
    pub fn before(
        ws: &Workspace,
        projects: &[&ProjectRef],
        read_as: Option<ReadAs>,
    ) -> Result<Self> {
        let mut held = BTreeMap::new();
        for project in projects {
            let mut texts = vec![resolve::project_pin_texts(ws, project)?];
            if let Some(edit) = read_as {
                let own = crate::parse::scan_root(&project.dir)?;
                let others = ws.law_scans(&project.key)?.without_drafts();
                texts.push(PinTexts::read_as(&own, &others, edit));
            }
            let pins = hashed(&project.dir, &texts)?
                .into_iter()
                .filter(|((_, _, digest), _, now)| now.contains(digest))
                .map(|(pin, ..)| pin)
                .collect();
            held.insert(project.key.clone(), pins);
        }
        Ok(Self(held))
    }

    pub fn holds(&self, key: &str, pin: &Pin) -> bool {
        self.0.get(key).is_some_and(|pins| pins.contains(pin))
    }

    /// What each pin hashes to on the tree of `ws`, which holds the same projects, once a write
    /// moved its line as `kept` says.
    pub fn reads(&self, ws: &Workspace, kept: Kept) -> Result<Reads> {
        let mut out = Reads::new();
        for (key, pins) in self.0.iter().filter(|(_, pins)| !pins.is_empty()) {
            let project = ws.get(key).with_context(|| format!("no project `{key}`"))?;
            let stands: BTreeMap<Pin, &Pin> = pins
                .iter()
                .filter_map(|pin| {
                    let line = kept(key, &pin.0, pin.1)?;
                    Some(((pin.0.clone(), line, pin.2.clone()), pin))
                })
                .collect();
            let texts = [resolve::project_pin_texts(ws, project)?];
            for (at, addr, now) in hashed(&project.dir, &texts)? {
                if let (Some(was), [now]) = (stands.get(&at), now.as_slice()) {
                    out.insert((key.clone(), (*was).clone()), (at.1, addr, now.clone()));
                }
            }
        }
        Ok(out)
    }
}

// § pzfzza8xe@wm1as
/// Rewrites, on the tree of `ws`, the digest of each pin `reads` gives another one than it
/// carries: it held before the write, and the write alone moved what it reads. Each is said as
/// a step, `why` ending its line. Gives the files written, by project key.
pub fn repin(
    ws: &Workspace,
    reads: Reads,
    dry_run: bool,
    why: &dyn Fn(&ProjectRef, &MarkerAddr) -> String,
) -> Result<Vec<(String, PathBuf)>> {
    let mut moved: BTreeMap<(String, PathBuf), Vec<Read>> = BTreeMap::new();
    for ((key, (rel, _, written)), read) in reads {
        if read.2 != written {
            moved.entry((key, rel)).or_default().push(read);
        }
    }
    for ((key, rel), pins) in &moved {
        let project = ws.get(key).with_context(|| format!("no project `{key}`"))?;
        // § z50y8eyxx.g@y7xgb
        for (_, addr, _) in pins {
            let (at, why) = (rel.display(), why(project, addr));
            let line = format!("[{key}] REPIN {at} § {}{why}", addr.display());
            crate::say!("  {}", crate::out::step(dry_run, &line));
        }
        let digests = pins
            .iter()
            .map(|(line, addr, now)| ((*line, addr.display()), now.clone()))
            .collect();
        let text = crate::side::read_to_string(project.dir.join(rel))?;
        let writes = span::rewrite_digests(&text, &digests)
            .map(|next| (rel.clone(), next))
            .into_iter()
            .collect();
        write::apply(&WritePlan { writes }, &project.dir, false)?;
    }
    Ok(moved.into_keys().collect())
}
