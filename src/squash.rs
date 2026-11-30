use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::model::{Law, Target};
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
    // § n5tk6t1rx.a@hzmqd
    let base = match ws.base_ref("HEAD^1")? {
        Some(base) => Some(published::at(root, &base)?),
        None => None,
    };
    let scan = parse::scan_root(root)?;
    let edits = removals(&scan, &|law| base.as_ref()?.letters_of(law))?;
    let mut writes = Vec::new();
    let mut actions = Vec::new();
    for (rel, file_edits) in edits {
        let original = std::fs::read_to_string(root.join(&rel))?;
        let next = squash_text(&original, &file_edits);
        if next != original {
            actions.push(format!("SQUASH {}", rel.display()));
            writes.push((rel, next));
        }
    }
    Ok(SquashPlan {
        writes: WritePlan { writes },
        actions,
    })
}

type Edits = BTreeMap<PathBuf, BTreeMap<usize, Edit>>;

/// The letters the base published for a law, `None` when the base did not publish it.
type Base<'a> = &'a dyn Fn(&Law) -> Option<BTreeSet<String>>;

/// The line edits `squash` makes in each note, or the refusal when a pointer would dangle.
fn removals(scan: &parse::Scan, published: Base) -> Result<Edits> {
    // § mstqr8xqs.a@gqjzj
    let mut edits: Edits = BTreeMap::new();
    let mut dropped_laws = BTreeSet::new();
    let mut dropped_keys = BTreeSet::new();
    for law in &scan.laws {
        let base_letters = published(law);
        if law.struck && base_letters.is_some() {
            // A struck law the base published stays as it is, its clauses with it.
            continue;
        }
        if law.struck {
            dropped_laws.insert(law.id.clone());
            let file = edits.entry(law.loc.path.clone()).or_default();
            for line in law.loc.line..=law.end {
                file.insert(line, Edit::Delete);
            }
        }
        for al in &law.clauses {
            let Some(letter) = &al.letter else {
                continue;
            };
            let key = format!("{}.{letter}", law.id);
            // § mstqr8xqs.b@k3kep
            let edit = if dropped_laws.contains(&law.id) {
                Edit::Delete
            } else if !al.struck {
                continue;
            } else if base_letters.as_ref().is_some_and(|l| l.contains(letter)) {
                Edit::Tombstone(letter.clone())
            } else if has_live_compound(law, letter) {
                continue;
            } else {
                Edit::Tombstone(letter.clone())
            };
            // § end mstqr8xqs.b
            dropped_keys.insert(key);
            let file = edits.entry(al.loc.path.clone()).or_default();
            file.insert(al.loc.line, edit);
            for line in al.loc.line + 1..=al.end {
                file.insert(line, Edit::Delete);
            }
        }
    }
    let dangling = dangling_pointers(scan, &edits, &dropped_laws, &dropped_keys);
    if !dangling.is_empty() {
        bail!(
            "squash would leave pointers to removed clauses. Remove them first:\n  {}",
            dangling.join("\n  ")
        );
    }
    Ok(edits)
}

fn has_live_compound(law: &Law, letter: &str) -> bool {
    // § mstqr8xqs.b@j0my2
    law.clauses.iter().any(|c| {
        !c.struck
            && c.letter
                .as_deref()
                .is_some_and(|l| l.len() > letter.len() && l.starts_with(letter))
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Edit {
    Delete,
    Tombstone(String),
}

pub fn run(ws: &Workspace, root: &Path, dry_run: bool) -> Result<()> {
    // § mstqr8xqs.d@cr8pk
    let plan = plan(ws, root)?;
    for action in &plan.actions {
        println!("  {action}");
    }
    if plan.writes.writes.is_empty() {
        println!("\n✓ Nothing to squash.");
        return Ok(());
    }
    write::apply(&plan.writes, root, dry_run)?;
    if dry_run {
        println!("\nRun with --write to apply.");
    } else {
        println!("\n✓ Squash complete.");
    }
    Ok(())
}

/// The note cut as `accept` cuts a removed law: a run of deleted lines also takes the blank line
/// above it, which is the separator every law and clause carries.
fn squash_text(original: &str, edits: &BTreeMap<usize, Edit>) -> String {
    // § mstqr8xqs.b@mf1n0
    let lines: Vec<&str> = original.lines().collect();
    let mut cut = Cut::default();
    for (&line, edit) in edits {
        match edit {
            Edit::Delete => Cut::block(&mut cut, line, line),
            Edit::Tombstone(letter) => {
                let text = lines.get(line - 1).copied().unwrap_or_default();
                let token = format!("({letter})");
                if let Some(pos) = text.find(&token) {
                    let stone = format!("{} **Retired.**", &text[..pos + token.len()]);
                    cut.rewrites.insert(line, stone);
                }
            }
        }
    }
    Cut::apply(&cut, original)
}

fn dangling_pointers(
    scan: &parse::Scan,
    edits: &Edits,
    dropped_laws: &BTreeSet<String>,
    dropped_keys: &BTreeSet<String>,
) -> Vec<String> {
    // § mstqr8xqs.c@b9xt7
    let current: BTreeMap<&str, &str> = scan
        .laws
        .iter()
        .flat_map(|law| law.aliases.iter().map(|a| (a.as_str(), law.id.as_str())))
        .collect();
    let mut out = Vec::new();
    for ptr in scan.pointers.iter().chain(&scan.mentions) {
        let Target::Stable { id, letter } = &ptr.target else {
            continue;
        };
        // § b73qzqyt9.b@gnpfg
        let law = current.get(id.as_str()).copied().unwrap_or(id);
        let removed = dropped_laws.contains(law)
            || letter
                .as_ref()
                .is_some_and(|l| dropped_keys.contains(&format!("{law}.{l}")));
        let on_removed_line = edits
            .get(&ptr.loc.path)
            .is_some_and(|file| file.contains_key(&ptr.loc.line));
        if removed && !on_removed_line {
            let label = match letter {
                Some(l) => format!("{id}.{l}"),
                None => id.clone(),
            };
            out.push(format!(
                "{}:{}: § {label}",
                ptr.loc.path.display(),
                ptr.loc.line
            ));
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Location, Pointer, PointerKind};
    use crate::note_gen::{self, Rendered};
    use proptest::prelude::*;
    use std::collections::BTreeMap;

    fn edits(list: &[(usize, Edit)]) -> BTreeMap<usize, Edit> {
        list.iter().cloned().collect()
    }

    /// A base given as its published keys, `id` and `id.letter`, matched by id only.
    fn removals_at(scan: &parse::Scan, keys: &BTreeSet<String>) -> Result<Edits> {
        removals(scan, &|law: &Law| {
            keys.contains(&law.id).then(|| {
                keys.iter()
                    .filter_map(|k| k.strip_prefix(&format!("{}.", law.id)))
                    .map(str::to_string)
                    .collect()
            })
        })
    }

    #[test]
    fn deletes_unpublished_and_tombstones_published() {
        let text = "## T\n\n**§ abcdefgh1 ~~Born and withdrawn here.~~**\n\n- (a) ~~Its letter.~~\n\n**§ abcdefgh2 Live law.**\n\n- (a) ~~Published, see `§`.~~\n\n  - (aa) ~~Born here.~~\n\n- (b) Still live.\n";
        let next = squash_text(
            text,
            &edits(&[
                (3, Edit::Delete),
                (5, Edit::Delete),
                (9, Edit::Tombstone("a".into())),
                (11, Edit::Delete),
            ]),
        );
        assert_eq!(
            next,
            "## T\n\n**§ abcdefgh2 Live law.**\n\n- (a) **Retired.**\n\n- (b) Still live.\n"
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
    fn a_tombstone_drops_its_body() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n- (a) ~~Published letter.~~\n\n  More words.\n\n  | col | col |\n  | --- | --- |\n\n- (b) Kept.\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let published = BTreeSet::from([id.clone(), format!("{id}.a"), format!("{id}.b")]);
        let edits = removals_at(&scan, &published).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {id} Live law stays.**\n\n- (a) **Retired.**\n\n- (b) Kept.\n")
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
            format!("**§ {id} Live law stays.**\n\n- (a) ~~Born here.~~\n\n  - (aa) **Retired.**\n\n  - (ab) Live.\n\n- (b) **Retired.**\n")
        );
    }

    #[test]
    fn an_unpublished_struck_clause_keeps_its_letter_as_a_tombstone() {
        let id = crate::hash::mint_id("Live law stays.");
        let text = format!(
            "**§ {id} Live law stays.**\n\n- (a) Kept.\n\n- (b) ~~Born here.~~\n\n  Its body.\n"
        );
        let scan = parse::scan_text(Path::new(NOTE), &text);
        let edits = removals_at(&scan, &BTreeSet::from([id.clone(), format!("{id}.a")])).unwrap();
        assert_eq!(
            squash_text(&text, &edits[Path::new(NOTE)]),
            format!("**§ {id} Live law stays.**\n\n- (a) Kept.\n\n- (b) **Retired.**\n")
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

    #[test]
    fn leaves_untouched_text_alone() {
        let text = "**Retire § abcdefgh1.**\n";
        assert_eq!(squash_text(text, &BTreeMap::new()), text);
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
                } else if law_kept || !al.struck || (!published.contains(&key) && live_compound) {
                    "keep"
                } else {
                    "tombstone"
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
                        "tombstone" => {
                            let now_al = now_al.unwrap();
                            prop_assert!(now_al.struck, "{} lost", key);
                            prop_assert_eq!(now_al.body.as_str(), "**Retired.**", "body of {}", key);
                        }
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
            let after = parse::scan_text(Path::new(NOTE), &squashed);
            let lines: Vec<&str> = r.text.lines().collect();
            let mut gone = Vec::new();
            for law in &before.laws {
                if fate[&law.id] == "delete" {
                    gone.push(lines[law.loc.line - 1].to_string());
                    gone.extend(law.body.lines().map(str::to_string));
                }
                for al in &law.clauses {
                    let key = format!("{}.{}", law.id, al.letter.as_deref().unwrap());
                    match fate[&key] {
                        "delete" => {
                            gone.push(lines[al.loc.line - 1].to_string());
                            gone.extend(al.body.lines().skip(1).map(str::to_string));
                        }
                        "tombstone" => {
                            gone.push(lines[al.loc.line - 1].to_string());
                            gone.extend(al.body.lines().skip(1).map(str::to_string));
                        }
                        _ => {}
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
            let stones: BTreeSet<usize> = after
                .laws
                .iter()
                .flat_map(|law| law.clauses.iter().filter(|al| {
                    fate.get(&format!("{}.{}", law.id, al.letter.as_deref().unwrap())) == Some(&"tombstone")
                }).map(|al| al.loc.line))
                .collect();
            let kept = squashed
                .lines()
                .enumerate()
                .filter(|(i, _)| !stones.contains(&(i + 1)))
                .map(|(_, l)| l.to_string());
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
