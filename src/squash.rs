use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::model::{Clause, Law, Target};
use crate::parse;
use crate::published;
use crate::remove::Cut;
use crate::workspace::Workspace;
use crate::write::{self, WritePlan};

pub struct SquashPlan {
    pub writes: WritePlan,
    pub actions: Vec<String>,
}

pub fn plan(ws: &Workspace, root: &Path) -> Result<SquashPlan> {
    // § m2gcm2ckr.a@9vybx
    let point = match crate::base::published(ws)? {
        Some(at) if ws.on_default_branch()? => Some(at),
        Some(fork) => Some(ws.held_point(&fork)?),
        None => None,
    };
    // § m2gcm2ckr.c@h3syn
    // One predicate on a branch and on the default branch, so the tree is the same whether the
    // squash ran before the merge or after it, pushed or reviewed: what the first-parent history
    // of the default branch held active is published, and only `compress` retires it.
    let active = match &point {
        Some(point) => published::held_active(root, point)?,
        None => published::HeldActive::default(),
    };
    let published_letters = |law: &Law| {
        active.law(law).then(|| {
            std::iter::once(&law.id)
                .chain(&law.aliases)
                .flat_map(|id| active.letters.get(id).into_iter().flatten().cloned())
                .collect()
        })
    };
    // § end m2gcm2ckr.c
    let scan = parse::scan_root(root)?;
    let key = ws
        .local()
        .into_iter()
        .find(|p| p.dir == root)
        .map(|p| p.key.clone())
        .ok_or_else(|| anyhow::anyhow!("{} is no project of the workspace", root.display()))?;
    let mut others = Vec::new();
    for other in ws.local().into_iter().filter(|p| p.key != key) {
        others.push((other.key.clone(), parse::scan_root(&other.dir)?));
    }
    let removal = removals(
        &scan,
        &Others {
            key: &key,
            scans: &others,
        },
        &published_letters,
    )?;
    let aliases = alias_map(&scan);
    let mut writes = Vec::new();
    let mut actions = Vec::new();
    let files: BTreeSet<&PathBuf> = removal
        .edits
        .keys()
        .chain(removal.unmention.keys())
        .collect();
    for rel in files {
        let original = crate::side::read_to_string(root.join(rel))?;
        let mut cut = note_cut(removal.edits.get(rel).unwrap_or(&BTreeSet::new()));
        // § tavfa9ps9.n@a6wht
        for &line in removal.unmention.get(rel).into_iter().flatten() {
            let text = original.lines().nth(line - 1).unwrap_or_default();
            let names = |project: Option<&str>, id: &str, letter: Option<&str>| {
                project.is_none_or(|p| p == key) && removal.names(&aliases, id, letter)
            };
            match parse::drop_struck_mentions(text, names) {
                Some(next) if next.is_empty() => cut.line(line),
                Some(next) => {
                    cut.rewrites.insert(line, next);
                }
                None => {}
            }
        }
        // § end tavfa9ps9.n
        let next = cut.apply(&original);
        if crate::write::changes(&original, &next) {
            actions.push(format!("SQUASH {}", rel.display()));
            writes.push((rel.clone(), next));
        }
    }
    Ok(SquashPlan {
        writes: WritePlan { writes },
        actions,
    })
}

/// The lines `squash` deletes in each note.
type Edits = BTreeMap<PathBuf, BTreeSet<usize>>;

/// The letters the default branch held active for a law up to the comparison point, `None` when
/// it never held the law active.
type Base<'a> = &'a dyn Fn(&Law) -> Option<BTreeSet<String>>;

/// This project's key and the scans of every other project of the workspace, whose qualified
/// pointers can name what `squash` erases here.
struct Others<'a> {
    key: &'a str,
    scans: &'a [(String, parse::Scan)],
}

/// The line edits `squash` makes in each note, or the refusal when a pointer would dangle.
fn removals(scan: &parse::Scan, others: &Others, published: Base) -> Result<Removal> {
    let mut edits: Edits = BTreeMap::new();
    let mut dropped_laws = BTreeSet::new();
    let mut dropped_keys = BTreeSet::new();
    for law in &scan.laws {
        let base_letters = published(law);
        // § sh08cg85f.j@k6w0p
        if law.struck && base_letters.is_none() {
            dropped_laws.insert(law.id.clone());
            let file = edits.entry(law.loc.path.clone()).or_default();
            file.extend(law.loc.line..=law.end);
        }
        // § end sh08cg85f.j
        let held_in = |l: &str| base_letters.as_ref().is_some_and(|s| s.contains(l));
        for al in &law.clauses {
            let Some(letter) = &al.letter else {
                continue;
            };
            let key = format!("{}.{letter}", law.id);
            let held = held_in(letter);
            // § one mstqr8xqs.f@xv5ne, pxb8k3rpp.g@23ed7, pxb8k3rpp.h@47n3f
            if dropped_laws.contains(&law.id)
                || !(keeps(law, al, held) || has_kept_compound(law, letter, &held_in))
            {
                dropped_keys.insert(key);
                let file = edits.entry(al.loc.path.clone()).or_default();
                file.extend(al.loc.line..=al.end);
            }
        }
    }
    let (dangling, unmention) =
        dangling_pointers(scan, others, &edits, &dropped_laws, &dropped_keys);
    // § one tavfa9ps9.j@7h9hn
    if !dangling.is_empty() {
        bail!(
            "squash would leave pointers to what it erases. Repoint or remove them first:\n  {}",
            dangling.join("\n  ")
        );
    }
    Ok(Removal {
        edits,
        unmention,
        laws: dropped_laws,
        keys: dropped_keys,
    })
}

/// What `squash` erases: the lines it deletes in each note, the lines of Markdown that lose a
/// struck mention of it, and the laws and the `id.letter` keys it erases.
struct Removal {
    edits: Edits,
    unmention: Edits,
    laws: BTreeSet<String>,
    keys: BTreeSet<String>,
}

impl Removal {
    /// Whether a mention of this project, by its id, read through `aliases`, and its letter,
    /// names what `squash` erases.
    fn names(&self, aliases: &BTreeMap<&str, &str>, id: &str, letter: Option<&str>) -> bool {
        let law = aliases.get(id).copied().unwrap_or(id);
        self.laws.contains(law) || letter.is_some_and(|l| self.keys.contains(&format!("{law}.{l}")))
    }
}

/// Each alias anchor of `scan`, with the id of the law whose head carries it.
fn alias_map(scan: &parse::Scan) -> BTreeMap<&str, &str> {
    scan.laws
        .iter()
        .flat_map(|law| law.aliases.iter().map(|a| (a.as_str(), law.id.as_str())))
        .collect()
}

/// Whether `squash` keeps `clause` for itself: the default branch held it active, or it and its
/// law are active.
fn keeps(law: &Law, clause: &Clause, held: bool) -> bool {
    held || (!law.struck && !clause.struck)
}

/// Whether a compound under `letter`, at any depth, is one `squash` keeps for itself, `held`
/// telling the letters the default branch held active.
pub(crate) fn has_kept_compound(law: &Law, letter: &str, held: &dyn Fn(&str) -> bool) -> bool {
    // § pxb8k3rpp.h@zjmd4
    law.clauses.iter().any(|c| {
        c.letter.as_deref().is_some_and(|l| {
            l.len() > letter.len() && l.starts_with(letter) && keeps(law, c, held(l))
        })
    })
}

pub fn run(ws: &Workspace, root: &Path, on_default_branch: bool, dry_run: bool) -> Result<()> {
    // § m2gcm2ckr.b@646hg
    ws.require_branch("squash", on_default_branch)?;
    // § end m2gcm2ckr.b
    // § mstqr8xqs.d@mtt1h
    // silcrow:follow
    let squash = plan(ws, root)?;
    for action in &squash.actions {
        println!("  {}", crate::out::step(dry_run, action));
    }
    if squash.writes.writes.is_empty() {
        println!("\n✓ Nothing to squash.");
        return Ok(());
    }
    write::apply(&squash.writes, root, dry_run)?;
    if dry_run {
        println!("\nRun with --write to apply.");
    } else {
        println!("\n✓ Squash complete.");
    }
    Ok(())
}

/// The note cut as `compress` cuts a removed law: a run of deleted lines also takes the blank
/// line above it, which is the separator every law and clause carries.
fn note_cut(lines: &BTreeSet<usize>) -> Cut {
    // § mstqr8xqs.e@xnsp9
    let mut cut = Cut::default();
    for &line in lines {
        Cut::block(&mut cut, line, line);
    }
    cut
}

/// The pointers outside the erased lines that name what `squash` erases, as refusals, and the
/// lines of this project's Markdown whose struck mention of it goes with it.
fn dangling_pointers(
    scan: &parse::Scan,
    others: &Others,
    edits: &Edits,
    dropped_laws: &BTreeSet<String>,
    dropped_keys: &BTreeSet<String>,
) -> (Vec<String>, Edits) {
    // § mstqr8xqs.g@5v83f
    let current = alias_map(scan);
    let mut out = Vec::new();
    let mut unmention = Edits::new();
    // A struck mention counts too: once its letter is erased, a later clause could take it.
    let pointers = |scan: &'_ parse::Scan| {
        scan.pointers
            .iter()
            .chain(&scan.mentions)
            .map(|ptr| (false, ptr.clone()))
            .chain(scan.struck_mentions.iter().map(|ptr| (true, ptr.clone())))
            .collect::<Vec<_>>()
    };
    // A pointer qualified by another project names that project's law, even under the same id.
    let own = pointers(scan)
        .into_iter()
        .filter(|(_, ptr)| ptr.project.as_deref().is_none_or(|key| key == others.key))
        .map(|(struck, ptr)| (None, struck, ptr));
    let theirs = others.scans.iter().flat_map(|(key, other)| {
        let adoptions = other
            .adoptions
            .iter()
            .filter(|adoption| adoption.project == others.key)
            .map(|adoption| crate::model::Pointer {
                kind: crate::model::PointerKind::Implements,
                project: Some(adoption.project.clone()),
                name: String::new(),
                target: Target::Stable {
                    id: adoption.id.clone(),
                    letter: adoption.letter.clone(),
                },
                loc: adoption.loc.clone(),
            })
            .map(|ptr| (false, ptr));
        pointers(other)
            .into_iter()
            .filter(|(_, ptr)| ptr.project.as_deref() == Some(others.key))
            .chain(adoptions)
            .map(move |(struck, ptr)| (Some(key.as_str()), struck, ptr))
    });
    for (from, struck, ptr) in own.chain(theirs) {
        // § b73qzqyt9.b@g3t66
        let Target::Stable { id, letter } = &ptr.target else {
            continue;
        };
        let law = current.get(id.as_str()).copied().unwrap_or(id);
        let removed = dropped_laws.contains(law)
            || letter
                .as_ref()
                .is_some_and(|l| dropped_keys.contains(&format!("{law}.{l}")));
        let on_removed_line = from.is_none()
            && edits
                .get(&ptr.loc.path)
                .is_some_and(|file| file.contains(&ptr.loc.line));
        if !removed || on_removed_line {
            continue;
        }
        // § tavfa9ps9.n@k0bp4
        // A struck mention names what is gone already, so it goes too, unless the text of a law
        // that stays holds it, whose id or pins would move.
        if from.is_none()
            && struck
            && crate::marker::Dialect::of(&ptr.loc.path).is_markdown()
            && !in_law_text(scan, &ptr.loc.path, ptr.loc.line)
        {
            unmention
                .entry(ptr.loc.path.clone())
                .or_default()
                .insert(ptr.loc.line);
            continue;
        }
        // § end tavfa9ps9.n
        // § tavfa9ps9.j@pe8g8
        let label = match letter {
            Some(l) => format!("{id}.{l}"),
            None => id.clone(),
        };
        let tag = from.map_or(String::new(), |key| format!("[{key}] "));
        out.push(format!(
            "{tag}{}:{}: § {label}",
            ptr.loc.path.display(),
            ptr.loc.line
        ));
        // § end tavfa9ps9.j
    }
    out.sort();
    (out, unmention)
}

/// Whether line `line` of `path` is in the head, the context or a clause of a law of `scan`.
fn in_law_text(scan: &parse::Scan, path: &Path, line: usize) -> bool {
    scan.laws
        .iter()
        .filter(|law| law.loc.path == path)
        .any(|law| {
            let end = law
                .clauses
                .iter()
                .map(|al| al.end)
                .max()
                .unwrap_or(law.end)
                .max(law.end);
            (law.loc.line..=end).contains(&line)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Location, Pointer, PointerKind};
    use crate::note_gen::{self, Rendered};
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    /// A base given as its published keys, `id` and `id.letter`, matched by id only.
    fn removals_at(scan: &parse::Scan, keys: &BTreeSet<String>) -> Result<Edits> {
        let others = Others {
            key: ".",
            scans: &[],
        };
        removals(scan, &others, &|law: &Law| {
            keys.contains(&law.id).then(|| {
                keys.iter()
                    .filter_map(|k| k.strip_prefix(&format!("{}.", law.id)))
                    .map(str::to_string)
                    .collect()
            })
        })
        .map(|removal| removal.edits)
    }

    fn squash_text(original: &str, lines: &BTreeSet<usize>) -> String {
        note_cut(lines).apply(original)
    }

    #[test]
    fn deletes_each_line_with_the_blank_line_above_it() {
        let text = "## T\n\n**§ abcdefgh1 ~~Born and withdrawn here.~~**\n\n- (a) ~~Its letter.~~\n\n**§ abcdefgh2 Live law.**\n\n- (a) ~~Published, see `§`.~~\n\n  - (aa) ~~Born here.~~\n\n- (b) Still live.\n";
        let next = squash_text(text, &BTreeSet::from([3, 5, 11]));
        assert_eq!(
            next,
            "## T\n\n**§ abcdefgh2 Live law.**\n\n- (a) ~~Published, see `§`.~~\n\n- (b) Still live.\n"
        );
    }

    #[test]
    fn a_removed_clause_takes_its_table() {
        let keep = crate::hash::mint_id("Live law stays.");
        let gone = crate::hash::mint_id("Born and withdrawn here.");
        let text = format!(
            "**§ {keep} Live law stays.**\n\n- (a) Kept.\n\n**§ {gone} ~~Born and withdrawn here.~~**\n\n- (a) ~~A letter with a table.~~\n\n  | col | col |\n  | --- | --- |\n  | x   | y   |\n\n- (b) ~~Other.~~\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let published = BTreeSet::from([keep.clone(), format!("{keep}.a")]);
        let edits = removals_at(&scan, &published).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {keep} Live law stays.**\n\n- (a) Kept.\n")
        );
    }

    #[test]
    fn an_unpublished_struck_clause_goes_with_its_body() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n- (a) ~~Born here.~~\n\n  More words.\n\n  | col | col |\n  | --- | --- |\n\n- (b) Kept.\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let published = BTreeSet::from([id.clone(), format!("{id}.b")]);
        let edits = removals_at(&scan, &published).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {id} Live law stays.**\n\n- (b) Kept.\n")
        );
    }

    #[test]
    fn a_published_struck_clause_stays_as_written() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n- (a) ~~Published letter.~~\n\n  More words.\n\n- (b) Kept.\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let published = BTreeSet::from([id.clone(), format!("{id}.a"), format!("{id}.b")]);
        let edits = removals_at(&scan, &published).unwrap();
        assert!(edits.is_empty(), "{edits:?}");
    }

    #[test]
    fn a_struck_row_clause_goes_alone_and_a_published_one_stays() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n| row | from | to |\n| --- | --- | --- |\n| (a) | ~~x~~ | ~~y~~ |\n| (b) | ~~born~~ | ~~here~~ |\n| (c) | live | row |\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        assert!(scan.laws[0].clauses[1].struck);
        let published = BTreeSet::from([id.clone(), format!("{id}.a"), format!("{id}.c")]);
        let edits = removals_at(&scan, &published).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {id} Live law stays.**\n\n| row | from | to |\n| --- | --- | --- |\n| (a) | ~~x~~ | ~~y~~ |\n| (c) | live | row |\n")
        );
    }

    #[test]
    fn a_live_compound_keeps_its_struck_parent() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n- (a) ~~Born here.~~\n\n  - (aa) ~~Born here too.~~\n\n  - (ab) Live.\n\n- (b) ~~Gone.~~\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let edits = removals_at(&scan, &BTreeSet::from([id.clone()])).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {id} Live law stays.**\n\n- (a) ~~Born here.~~\n\n  - (ab) Live.\n")
        );
    }

    #[test]
    fn an_unpublished_struck_clause_frees_its_letter() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n- (a) Kept.\n\n- (b) ~~Born here.~~\n\n  Its body.\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let edits = removals_at(&scan, &BTreeSet::from([id.clone(), format!("{id}.a")])).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {id} Live law stays.**\n\n- (a) Kept.\n")
        );
    }

    #[test]
    fn a_struck_published_law_stays_as_it_is() {
        let id = crate::hash::mint_id("Withdrawn law.");
        let text = format!(
            "**§ {id} ~~Withdrawn law.~~**\n\n- (a) ~~Its letter.~~\n\n  Body.\n\n- (b) Other.\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let published = BTreeSet::from([id.clone(), format!("{id}.a"), format!("{id}.b")]);
        let edits = removals_at(&scan, &published).unwrap();
        assert!(edits.is_empty(), "{edits:?}");
    }

    #[test]
    fn a_struck_published_law_loses_the_clauses_only_the_branch_held() {
        let id = crate::hash::mint_id("Withdrawn law.");
        for (b, c) in [
            ("~~Struck here.~~", "Born here."),
            ("Born here.", "~~Born here too.~~"),
        ] {
            let text = format!(
                "**§ {id} ~~Withdrawn law.~~**\n\n- (a) Published.\n\n- (b) {b}\n\n  Body.\n\n- (c) {c}\n"
            );
            let scan = parse::scan_text(Path::new(NOTE), &text);
            let edits =
                removals_at(&scan, &BTreeSet::from([id.clone(), format!("{id}.a")])).unwrap();
            assert_eq!(
                squash_text(&text, &edits[Path::new(NOTE)]),
                format!("**§ {id} ~~Withdrawn law.~~**\n\n- (a) Published.\n")
            );
        }
    }

    #[test]
    fn a_doc_mention_of_a_removed_clause_refuses() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!("**§ {id} Live law stays.**\n\n- (a) ~~Born here.~~\n\n- (b) Kept.\n");
        let mut scan = parse::scan_text(Path::new(NOTE), &text);
        scan.mentions.push(Pointer {
            kind: PointerKind::Cite,
            project: None,
            name: id.clone(),
            target: Target::Stable {
                id: id.clone(),
                letter: Some("a".into()),
            },
            loc: Location {
                path: PathBuf::from("docs/guide.md"),
                line: 1,
            },
        });
        let err = removals_at(&scan, &BTreeSet::from([id.clone()])).unwrap_err();
        assert!(err.to_string().contains("docs/guide.md:1"), "{err}");
    }

    /// tavfa9ps9.n: a struck mention in this project's Markdown goes with what it names, and
    /// one in code still refuses.
    #[test]
    fn a_struck_doc_mention_goes_with_what_squash_erases() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!("**§ {id} Live law stays.**\n\n- (a) ~~Born here.~~\n\n- (b) Kept.\n");
        let mention = |path: &str| Pointer {
            kind: PointerKind::Cite,
            project: None,
            name: id.clone(),
            target: Target::Stable {
                id: id.clone(),
                letter: Some("a".into()),
            },
            loc: Location {
                path: PathBuf::from(path),
                line: 3,
            },
        };
        let others = Others {
            key: ".",
            scans: &[],
        };
        let held = |law: &Law| (law.id == id).then(BTreeSet::new);
        let mut scan = parse::scan_text(Path::new(NOTE), &text);
        scan.struck_mentions.push(mention("README.md"));
        let removal = removals(&scan, &others, &held).unwrap();
        assert_eq!(
            removal.unmention.get(Path::new("README.md")),
            Some(&BTreeSet::from([3]))
        );
        scan.struck_mentions.push(mention("src/lib.rs"));
        let err = removals(&scan, &others, &held).err().unwrap();
        assert!(err.to_string().contains("src/lib.rs:3"), "{err}");
    }

    #[test]
    fn leaves_untouched_text_alone() {
        let text = "**Retire § abcdefgh1.**\n";
        assert_eq!(squash_text(text, &BTreeSet::new()), text);
    }

    const NOTE: &str = "docs/decisions/note.md";

    fn prop_squash_config() -> ProptestConfig {
        ProptestConfig {
            cases: 256,
            failure_persistence: None,
            ..ProptestConfig::default()
        }
    }

    fn prop_scan_with_pointers(r: &Rendered) -> parse::Scan {
        let mut scan = parse::scan_text(Path::new(NOTE), &r.text);
        for p in &r.code_pointers {
            scan.pointers.push(Pointer {
                kind: PointerKind::Implements,
                project: None,
                name: p.id.clone(),
                target: Target::Stable {
                    id: p.id.clone(),
                    letter: p.letter.clone(),
                },
                loc: Location {
                    path: PathBuf::from("src/marker.rs"),
                    line: p.line,
                },
            });
        }
        scan
    }

    fn prop_squash_note(r: &Rendered) -> Result<String> {
        let edits = removals_at(&prop_scan_with_pointers(r), &r.published)?;
        Ok(match edits.get(Path::new(NOTE)) {
            Some(file) => squash_text(&r.text, file),
            None => r.text.clone(),
        })
    }

    /// What `now` lost of `base`: a law found by neither its id nor an alias anchor, a letter
    /// gone from under it, or a strike undone.
    fn lost(base: &parse::Scan, now: &parse::Scan) -> Vec<String> {
        let mut out = Vec::new();
        for old in base
            .laws
            .iter()
            .filter(|l| !crate::hash::is_provisional_id(&l.id))
        {
            let Some(new) = now
                .laws
                .iter()
                .find(|l| l.id == old.id || l.aliases.contains(&old.id))
            else {
                out.push(old.id.clone());
                continue;
            };
            if old.struck && !new.struck {
                out.push(format!("{} revived", old.id));
            }
            for al in &old.clauses {
                let Some(letter) = &al.letter else {
                    continue;
                };
                match new
                    .clauses
                    .iter()
                    .find(|n| n.letter.as_deref() == Some(letter))
                {
                    None => out.push(format!("{}.{letter}", old.id)),
                    Some(n) if al.struck && !n.struck => {
                        out.push(format!("{}.{letter} revived", old.id))
                    }
                    Some(_) => {}
                }
            }
        }
        out
    }

    /// What squash must do to each clause, read from the parser and the published keys.
    fn prop_fates(
        scan: &parse::Scan,
        published: &BTreeSet<String>,
    ) -> BTreeMap<String, &'static str> {
        let mut out = BTreeMap::new();
        for law in &scan.laws {
            let law_gone = law.struck && !published.contains(&law.id);
            let law_kept = law.struck && published.contains(&law.id);
            out.insert(law.id.clone(), if law_gone { "delete" } else { "keep" });
            for al in &law.clauses {
                let letter = al.letter.as_deref().unwrap_or("");
                let key = format!("{}.{letter}", law.id);
                let live_compound = law.clauses.iter().any(|c| {
                    let l = c.letter.as_deref().unwrap_or("");
                    !c.struck && l.len() > letter.len() && l.starts_with(letter)
                });
                let fate = if law_gone {
                    "delete"
                } else if law_kept {
                    if published.contains(&key) {
                        "keep"
                    } else {
                        "delete"
                    }
                } else if !al.struck || published.contains(&key) || live_compound {
                    "keep"
                } else {
                    "delete"
                };
                out.insert(key, fate);
            }
        }
        out
    }

    fn prop_non_blank(lines: impl IntoIterator<Item = String>) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for line in lines {
            if !line.trim().is_empty() {
                *out.entry(line).or_insert(0) += 1;
            }
        }
        out
    }

    proptest! {
        #![proptest_config(prop_squash_config())]

        #[test]
        fn squash_keeps_live_clause_text(note in note_gen::gen_note(false, false)) {
            let r = note.render();
            let before = parse::scan_text(Path::new(NOTE), &r.text);
            let fate = prop_fates(&before, &r.published);
            let after = parse::scan_text(Path::new(NOTE), &prop_squash_note(&r).unwrap());
            prop_assert!(before.form_errors.is_empty(), "{:?}", before.form_errors);
            prop_assert!(after.form_errors.is_empty(), "{:?}", after.form_errors);
            for law in &before.laws {
                let now = after.laws.iter().find(|l| l.id == law.id);
                if fate[&law.id] == "delete" {
                    prop_assert!(now.is_none(), "law {} survived", law.id);
                    continue;
                }
                let now = now.unwrap();
                prop_assert_eq!(&now.name, &law.name);
                prop_assert_eq!(&now.body, &law.body, "head body of {}", law.id);
                for al in &law.clauses {
                    let letter = al.letter.as_deref().unwrap();
                    let key = format!("{}.{letter}", law.id);
                    let now_al = now.clauses.iter().find(|a| a.letter.as_deref() == Some(letter));
                    match fate[&key] {
                        "delete" => prop_assert!(now_al.is_none(), "{} survived", key),
                        _ => {
                            let now_al = now_al.unwrap();
                            prop_assert_eq!(&now_al.text, &al.text);
                            prop_assert_eq!(&now_al.body, &al.body, "body of {}", key);
                        }
                    }
                }
                prop_assert_eq!(now.clauses.len(), law.clauses.iter().filter(|a| {
                    fate[&format!("{}.{}", law.id, a.letter.as_deref().unwrap())] != "delete"
                }).count());
            }
        }

        #[test]
        fn squash_removes_every_line_of_a_removed_clause(note in note_gen::gen_note(false, false)) {
            let r = note.render();
            let before = parse::scan_text(Path::new(NOTE), &r.text);
            let fate = prop_fates(&before, &r.published);
            let squashed = prop_squash_note(&r).unwrap();
            let lines: Vec<&str> = r.text.lines().collect();
            let mut gone = Vec::new();
            for law in &before.laws {
                if fate[&law.id] == "delete" {
                    gone.push(lines[law.loc.line - 1].to_string());
                    gone.extend(law.body.lines().map(str::to_string));
                }
                for al in &law.clauses {
                    let key = format!("{}.{}", law.id, al.letter.as_deref().unwrap());
                    if fate[&key] == "delete" {
                        gone.push(lines[al.loc.line - 1].to_string());
                        gone.extend(al.body.lines().skip(1).map(str::to_string));
                    }
                }
            }
            let mut expected = prop_non_blank(r.text.lines().map(str::to_string));
            for line in gone {
                if line.trim().is_empty() {
                    continue;
                }
                let n = expected.get_mut(&line).unwrap();
                *n -= 1;
                if *n == 0 {
                    expected.remove(&line);
                }
            }
            let kept = squashed.lines().map(str::to_string);
            prop_assert_eq!(prop_non_blank(kept), expected, "\n{}\n---\n{}", r.text, squashed);
        }

        #[test]
        fn squash_keeps_every_published_law_letter_and_strike(note in note_gen::gen_note(false, false)) {
            let r = note.render();
            let base = parse::scan_text(Path::new(NOTE), &r.base);
            let before = parse::scan_text(Path::new(NOTE), &r.text);
            prop_assert_eq!(lost(&base, &before), Vec::<String>::new());
            let after = parse::scan_text(Path::new(NOTE), &prop_squash_note(&r).unwrap());
            prop_assert_eq!(lost(&base, &after), Vec::<String>::new());
        }

        #[test]
        fn squash_refuses_exactly_on_an_outside_pointer(note in note_gen::gen_note(false, true)) {
            let r = note.render();
            let refused = prop_squash_note(&r).is_err();
            prop_assert_eq!(refused, r.expect_refusal, "\n{}\n{:?}", r.text, r.code_pointers);
        }
    }
}
