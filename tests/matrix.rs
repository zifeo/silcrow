//! The same object in the same visible situation reaches the same fate whatever the verb, the
//! step order or the hidden context. Each family below generates paths through the real binary in
//! throwaway repos, groups the paths that must agree, compares their end states, and checks the
//! group against the rows of the models (docs/decisions/model.md, model/markers.md) it cites.
#[path = "matrix/repo.rs"]
mod repo;

mod common;

use repo::{actions, clause_line, parallel, Fate, Repo, Template, MONO};
use std::collections::BTreeMap;

/// The paths of each group, by the group's name: each path's name and its fate.
type Groups = BTreeMap<String, Vec<(String, Fate)>>;

/// The path whose fate most paths of the group reach, the reference of the group.
fn majority(paths: &[(String, Fate)]) -> &(String, Fate) {
    let at = (0..paths.len())
        .max_by_key(|&i| paths.iter().filter(|(_, f)| *f == paths[i].1).count())
        .unwrap();
    &paths[at]
}

/// Paths of one group must reach one fate: the fate most of them reach is the reference, each
/// other one is compared to it, and every disagreement is collected so a run names them all.
fn agree(family: &str, groups: Groups) -> Vec<String> {
    let mut failures = Vec::new();
    for (group, paths) in groups {
        let (first_name, first) = majority(&paths);
        for (name, fate) in paths.iter().filter(|(_, f)| f != first) {
            if let Some(diff) = first.differs(fate) {
                failures.push(format!(
                    "{family} [{group}]: `{name}` differs from `{first_name}`: {diff}"
                ));
            }
        }
    }
    failures
}

/// Groups the paths by the key each one returned, and names each path that broke.
fn collect(
    family: &str,
    results: Vec<Result<(String, String, Fate), String>>,
) -> (Groups, Vec<String>) {
    let mut groups = Groups::new();
    let mut failures = Vec::new();
    for r in results {
        match r {
            Ok((group, name, fate)) => groups.entry(group).or_default().push((name, fate)),
            Err(e) => failures.push(format!("{family}: a path broke: {e}")),
        }
    }
    (groups, failures)
}

fn report(failures: Vec<String>) {
    assert!(
        failures.is_empty(),
        "{} failure(s):\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

// ---------------------------------------------------------------------------------------------
// Squash order: strike, accept and squash in every order, with squash run at any subset of
// intermediate points, end on the fate of one final squash.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Edit {
    /// Adds clause (b) under the law with a marker, lettered by `fix`.
    AddB,
    StrikeB,
    StrikeA,
    StrikeLaw,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Base {
    /// The default branch holds the law with (a), active.
    Active,
    /// The branch declares the law: the base holds nothing.
    Nothing,
}

fn orders(edits: &[Edit]) -> Vec<Vec<Edit>> {
    fn rec(left: &[Edit], acc: &mut Vec<Edit>, out: &mut Vec<Vec<Edit>>) {
        if left.is_empty() {
            out.push(acc.clone());
            return;
        }
        for i in 0..left.len() {
            let e = left[i];
            // A clause is added before it is struck and before its law is.
            if e != Edit::AddB && left.contains(&Edit::AddB) {
                continue;
            }
            let mut rest = left.to_vec();
            rest.remove(i);
            acc.push(e);
            rec(&rest, acc, out);
            acc.pop();
        }
    }
    let mut out = Vec::new();
    rec(edits, &mut Vec::new(), &mut out);
    out
}

#[test]
fn squash_order() {
    let edit_sets: &[&[Edit]] = &[
        &[Edit::AddB, Edit::StrikeB, Edit::StrikeLaw],
        &[Edit::AddB, Edit::StrikeLaw],
        &[Edit::AddB, Edit::StrikeB],
        &[Edit::StrikeA, Edit::StrikeLaw],
        &[Edit::AddB, Edit::StrikeB, Edit::StrikeA, Edit::StrikeLaw],
    ];
    let mut cases = Vec::new();
    for base in [Base::Active, Base::Nothing] {
        for set in edit_sets {
            for order in orders(set) {
                // Whether a squash also runs after every edit, besides the final one.
                for squashes in [false, true] {
                    for deferred in [false, true] {
                        cases.push((base, set.to_vec(), order.clone(), squashes, deferred));
                    }
                }
            }
        }
    }
    let tpl = Template::single();
    let results = parallel(cases, |(base, set, order, squashes, deferred)| {
        let r = Repo::from(tpl);
        let law = tpl.id("law");
        if base == Base::Nothing {
            r.git(&["checkout", "-q", "-b", "work", "init"]);
            r.write("docs/decisions/a.md", &tpl.note_a);
            r.write("src/lib.rs", &tpl.src);
            r.ok("", &["fix", "--write"]);
            r.commit("born");
        } else {
            r.git(&["checkout", "-q", "-b", "work"]);
        }
        let mut struck = Vec::new();
        // A squash that already erased a clause or the law leaves an edit of it nothing to do.
        let gone = |text: &str| !r.read("docs/decisions/a.md").contains(text);
        for edit in &order {
            let address = match edit {
                Edit::AddB => {
                    r.insert_after(
                        "docs/decisions/a.md",
                        "Each retry waits one second.",
                        "\n- (+) Each retry logs its attempt.\n",
                    );
                    r.append(
                        "src/lib.rs",
                        &format!("\n// § {law}.b\npub fn log() {{}}\n"),
                    );
                    r.ok("", &["fix", "--write"]);
                    None
                }
                Edit::StrikeB if gone("Each retry logs its attempt.") => None,
                Edit::StrikeA if gone("Each retry waits one second.") => None,
                Edit::StrikeLaw if gone("The service retries a failed upload.") => None,
                Edit::StrikeB => {
                    r.strike_clause("docs/decisions/a.md", "Each retry logs its attempt.");
                    Some(format!("{law}.b"))
                }
                Edit::StrikeA => {
                    r.strike_clause("docs/decisions/a.md", "Each retry waits one second.");
                    Some(format!("{law}.a"))
                }
                Edit::StrikeLaw => {
                    r.strike_law(
                        "docs/decisions/a.md",
                        "The service retries a failed upload.",
                    );
                    Some(law.to_string())
                }
            };
            if let Some(address) = address {
                if deferred {
                    struck.push(address);
                } else {
                    r.ok("", &["accept", &address, "--write"]);
                }
            }
            r.commit(&format!("{edit:?}"));
            if squashes {
                // A refusal here writes nothing, so it cannot change the end state.
                r.sx("", &["squash", "--write"]);
                r.commit("squash");
            }
        }
        if deferred && !struck.is_empty() {
            let mut args = vec!["accept"];
            args.extend(struck.iter().map(String::as_str));
            args.push("--write");
            r.ok("", &args);
            r.commit("accept");
        }
        r.ok("", &["squash", "--write"]);
        let erased = base == Base::Nothing && set.contains(&Edit::StrikeLaw);
        let lettered = set.contains(&Edit::AddB) && !set.contains(&Edit::StrikeLaw);
        let fate = r.fate(
            erased.then_some("The service retries a failed upload."),
            lettered.then_some(("docs/decisions/a.md", law)),
        );
        let name = format!("{order:?} squash-each={squashes} deferred={deferred}");
        let group = format!("{base:?} {set:?}");
        (group, name, fate)
    });
    let paths = results.len();
    let (groups, mut failures) = collect("squash_order", results);
    for (group, paths) in &groups {
        let fate = &majority(paths).1;
        let base = if group.starts_with("Active") {
            Base::Active
        } else {
            Base::Nothing
        };
        let has = |e: &str| group.contains(e);
        let note = &fate.tree["docs/decisions/a.md"];
        let law = tpl.id("law");
        let law_struck = has("StrikeLaw");
        let mut expect = |ok: bool, row: &str, what: &str| {
            if !ok {
                failures.push(format!("squash_order [{group}]: {row}: {what}\n{note}"));
            }
        };
        let head = note.lines().find(|l| l.contains(&format!("id=\"{law}\"")));
        if law_struck && base == Base::Nothing {
            expect(
                head.is_none(),
                "sh08cg85f.j",
                "a struck law the base lacks is erased",
            );
            expect(
                fate.mint == Some(law.to_string()),
                "n78k6apjw.f",
                "its id is free again",
            );
        } else if law_struck {
            expect(
                head.is_some_and(|h| h.contains("~~")),
                "mstqr8xqs.f",
                "a struck law the base holds stays struck",
            );
        } else {
            expect(
                head.is_some_and(|h| !h.contains("~~")),
                "sh08cg85f",
                "the law stays active",
            );
        }
        let a = clause_line(note, law, "a");
        if has("StrikeA") && base == Base::Active {
            expect(
                a.is_some_and(|l| l.contains("~~")),
                "pxb8k3rpp.h",
                "a struck clause the base holds stays",
            );
        }
        if has("StrikeA") && base == Base::Nothing {
            expect(
                a.is_none(),
                "pxb8k3rpp.g",
                "a struck clause the base lacks is erased",
            );
        }
        if has("AddB") {
            let b = clause_line(note, law, "b");
            if has("StrikeB") || law_struck {
                expect(
                    b.is_none(),
                    "pxb8k3rpp.g",
                    "a clause the base never held, struck or retired with its law, is erased",
                );
                if !law_struck {
                    expect(
                        fate.letter.as_deref() == Some("b"),
                        "pxb8k3rpp.g",
                        "its letter is free again",
                    );
                }
            } else {
                expect(b.is_some(), "pxb8k3rpp", "an active clause stays");
            }
        }
        for address in [format!("{law}.b"), format!("{law}.a"), law.to_string()] {
            if fate.tree["src/lib.rs"].contains(&format!("§ {address}@")) {
                let struck = (address.ends_with(".b") && has("StrikeB"))
                    || (address.ends_with(".a") && has("StrikeA"))
                    || law_struck;
                expect(
                    !struck,
                    "tavfa9ps9.h",
                    &format!("the marker of struck {address} is gone"),
                );
            }
        }
    }
    failures.extend(agree("squash_order", groups));
    eprintln!("squash_order: {paths} paths");
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// Context: the same change squashed or compressed on a branch, on the default branch with the
// flag, and on a detached `HEAD` at the default branch's tip reaches one fate, and a dry-run
// announces exactly what the write does.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Change {
    /// A law born and struck in the change.
    BornLaw,
    /// Clause (b) born and struck in the change, under the published law.
    BornClause,
    /// The published clause (a) struck.
    StruckA,
    /// The published law struck.
    StruckLaw,
}

const BORN: &str = "The service caches each upload.";
const LAW: &str = "The service retries a failed upload.";

/// Applies `change` to the worktree, unmarked as `accept` leaves it.
fn apply(r: &Repo, law: &str, change: Change) {
    let note = "docs/decisions/a.md";
    match change {
        Change::BornLaw => {
            r.append(note, &format!("\n**§ +born {BORN}**\n"));
            r.append("src/lib.rs", "\n// § +born\npub fn cache() {}\n");
            r.ok("", &["fix", "--write"]);
            r.strike_law(note, BORN);
            let born = head_id(&r.read(note), BORN);
            r.ok("", &["accept", &born, "--write"]);
        }
        Change::BornClause => {
            r.insert_after(
                note,
                "Each retry waits one second.",
                "\n- (+) Each retry logs its attempt.\n",
            );
            r.append(
                "src/lib.rs",
                &format!("\n// § {law}.b\npub fn log() {{}}\n"),
            );
            r.ok("", &["fix", "--write"]);
            r.strike_clause(note, "Each retry logs its attempt.");
            r.ok("", &["accept", &format!("{law}.b"), "--write"]);
        }
        Change::StruckA => {
            r.strike_clause(note, "Each retry waits one second.");
            r.ok("", &["accept", &format!("{law}.a"), "--write"]);
        }
        Change::StruckLaw => {
            r.strike_law(note, LAW);
            r.ok("", &["accept", law, "--write"]);
        }
    }
}

fn head_id(note: &str, sentence: &str) -> String {
    let line = note.lines().find(|l| l.contains(sentence)).unwrap();
    line.split("id=\"").nth(1).unwrap()[..9].to_string()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Branch,
    Main,
    Detached,
    MainNoFlag,
    DetachedNoFlag,
}

/// Runs `verb` dry, then with `--write`, and names a dry-run that announced other actions.
fn dry_then_write(r: &Repo, args: &[&str], failures: &mut Vec<String>, path: &str) -> repo::Out {
    let dry = r.sx("", args);
    let mut wargs = args.to_vec();
    wargs.push("--write");
    let wet = r.sx("", &wargs);
    if actions(&dry.text) != actions(&wet.text) || dry.ok != wet.ok {
        failures.push(format!(
            "{path}: the dry-run announced other actions than the write:\n--- dry-run\n{}\n--- write\n{}",
            dry.text, wet.text
        ));
    }
    wet
}

/// A run on a detached `HEAD` at the default branch's tip lands on that branch, as its push
/// would, so the probes read the same published history as a run on the branch itself.
fn land(r: &Repo, place: Place) {
    if matches!(place, Place::Detached | Place::DetachedNoFlag) {
        r.commit("landed");
        r.git(&["branch", "-q", "-f", "main", "HEAD"]);
        r.git(&["checkout", "-q", "main"]);
    }
}

#[test]
fn context() {
    let tpl = Template::single();
    let law = tpl.id("law").to_string();
    let mut cases: Vec<(String, Place, Option<Change>)> = Vec::new();
    for change in [
        Change::BornLaw,
        Change::BornClause,
        Change::StruckA,
        Change::StruckLaw,
    ] {
        for place in [
            Place::Branch,
            Place::Main,
            Place::Detached,
            Place::MainNoFlag,
            Place::DetachedNoFlag,
        ] {
            cases.push(("squash".into(), place, Some(change)));
        }
    }
    for object in ["compress law", "compress clause"] {
        for place in [Place::Branch, Place::Main, Place::Detached] {
            cases.push((object.into(), place, None));
        }
    }
    // The base holds nothing: a branch off the commit of the block alone, and the root commit.
    cases.push(("no base".into(), Place::Branch, None));
    cases.push(("no base".into(), Place::Main, None));
    let results = parallel(cases, |(verb, place, change)| {
        let mut failures = Vec::new();
        let r;
        let name = format!("{verb} {change:?} {place:?}");
        let flag: &[&str] = match place {
            Place::Main | Place::Detached => &["--on-default-branch"],
            _ => &[],
        };
        if verb == "no base" {
            if place == Place::Branch {
                r = Repo::from(tpl);
                r.git(&["checkout", "-q", "-b", "work", "init"]);
                r.git(&["checkout", "main", "--", "docs", "src"]);
            } else {
                r = Repo::from(tpl);
                // The root commit holds the block, the note and the strike together.
                r.git(&["checkout", "-q", "--orphan", "root"]);
            }
            apply(&r, &law, Change::StruckLaw);
            r.commit("struck");
            if place == Place::Main {
                r.git(&["branch", "-q", "-D", "main"]);
                r.git(&["branch", "-q", "-m", "main"]);
            }
            let args: Vec<&str> = if place == Place::Main {
                vec!["squash", "--on-default-branch"]
            } else {
                vec!["squash"]
            };
            dry_then_write(&r, &args, &mut failures, &name);
            let fate = r.fate(Some(LAW), None);
            if fate.tree["docs/decisions/a.md"].contains(LAW) {
                failures.push(format!(
                    "{name}: sh08cg85f.j: a struck law no base holds is erased"
                ));
            }
            let group = if place == Place::Main {
                format!("{verb} on the default branch")
            } else {
                verb
            };
            return (group, name, fate, failures);
        }
        r = Repo::from(tpl);
        if let Some(change) = change {
            if place == Place::Branch {
                r.git(&["checkout", "-q", "-b", "work"]);
            }
            apply(&r, &law, change);
            r.commit("change");
            if matches!(place, Place::Detached | Place::DetachedNoFlag) {
                r.git(&["checkout", "-q", "--detach", "main"]);
            }
            let mut args = vec!["squash"];
            args.extend(flag);
            dry_then_write(&r, &args, &mut failures, &name);
            land(&r, place);
            // Once the default branch held an id or a letter, even for one commit, it stays
            // taken (n78k6apjw.g), so a change born and erased there frees nothing.
            let group = match place {
                Place::MainNoFlag | Place::DetachedNoFlag => {
                    format!("{verb} {change:?} without the flag")
                }
                Place::Main | Place::Detached => format!("{verb} {change:?} on the default branch"),
                Place::Branch => format!("{verb} {change:?}"),
            };
            let sentence = (change == Change::BornLaw).then_some(BORN);
            let letter =
                (change == Change::BornClause).then_some(("docs/decisions/a.md", law.as_str()));
            let fate = r.fate(sentence, letter);
            return (group, name, fate, failures);
        }
        let clause = verb == "compress clause";
        if clause {
            apply(&r, &law, Change::StruckA);
        } else {
            apply(&r, &law, Change::StruckLaw);
        }
        r.commit("strike");
        match place {
            Place::Branch => {
                r.git(&["checkout", "-q", "-b", "work"]);
            }
            Place::Detached => {
                r.git(&["checkout", "-q", "--detach", "main"]);
            }
            _ => {}
        }
        let address = if clause {
            format!("{law}.a")
        } else {
            law.clone()
        };
        let mut args = vec!["compress", address.as_str()];
        args.extend(flag);
        dry_then_write(&r, &args, &mut failures, &name);
        land(&r, place);
        let fate = if clause {
            r.fate(None, Some(("docs/decisions/a.md", law.as_str())))
        } else {
            r.fate(Some(LAW), None)
        };
        (verb, name, fate, failures)
    });
    let mut failures = Vec::new();
    let mut flat = Vec::new();
    for r in results {
        match r {
            Ok((group, name, fate, f)) => {
                failures.extend(f);
                flat.push(Ok((group, name, fate)));
            }
            Err(e) => flat.push(Err(e)),
        }
    }
    let paths = flat.len();
    let (groups, broke) = collect("context", flat);
    failures.extend(broke);
    for (group, paths) in &groups {
        let fate = &majority(paths).1;
        let note = &fate.tree["docs/decisions/a.md"];
        let mut expect = |ok: bool, row: &str, what: &str| {
            if !ok {
                failures.push(format!("context [{group}]: {row}: {what}\n{note}"));
            }
        };
        let head = note.lines().find(|l| l.contains(&format!("id=\"{law}\"")));
        match group.as_str() {
            "squash BornLaw on the default branch" => {
                expect(
                    !note.contains(BORN),
                    "sh08cg85f.j",
                    "a law born and struck in the change is erased",
                );
                expect(
                    fate.mint.is_none(),
                    "n78k6apjw.h",
                    "the default branch held its id, which stays taken",
                );
            }
            "squash BornClause on the default branch" => {
                expect(
                    clause_line(note, &law, "b").is_none(),
                    "pxb8k3rpp.g",
                    "a clause born and struck is erased",
                );
                expect(
                    fate.letter.as_deref() == Some("c"),
                    "pxb8k3rpp.o",
                    "the default branch held its letter",
                );
            }
            "squash BornLaw" => {
                expect(
                    !note.contains(BORN),
                    "sh08cg85f.j",
                    "a law born and struck in the change is erased",
                );
                expect(fate.mint.is_some(), "n78k6apjw.f", "its id is free again");
            }
            "squash BornClause" => {
                expect(
                    clause_line(note, &law, "b").is_none(),
                    "pxb8k3rpp.g",
                    "a clause born and struck is erased",
                );
                expect(
                    fate.letter.as_deref() == Some("b"),
                    "pxb8k3rpp.g",
                    "its letter is free again",
                );
            }
            "squash StruckA" => expect(
                clause_line(note, &law, "a").is_some_and(|l| l.contains("~~")),
                "pxb8k3rpp.h",
                "a struck clause the base holds stays as written",
            ),
            "squash StruckLaw" => expect(
                head.is_some_and(|h| h.contains("~~")),
                "mstqr8xqs.f",
                "a struck law the base holds stays",
            ),
            "compress law" => {
                expect(
                    head.is_none(),
                    "sh08cg85f.k",
                    "a published strike compressed leaves the tree",
                );
                expect(fate.mint.is_none(), "n78k6apjw.g", "its id stays taken");
            }
            "compress clause" => {
                expect(
                    clause_line(note, &law, "a").is_some_and(|l| l.contains("**Retired.**")),
                    "pxb8k3rpp.i",
                    "a compressed clause is a tombstone",
                );
                expect(
                    fate.letter.as_deref() == Some("b"),
                    "pxb8k3rpp.i",
                    "its letter stays held",
                );
            }
            _ => {}
        }
    }
    // The trees agree across all three places, whatever the probes say.
    let mut trees: BTreeMap<&str, (&str, &Fate)> = BTreeMap::new();
    for (group, paths) in &groups {
        let key = group.trim_end_matches(" on the default branch");
        let (name, fate) = (&paths[0].0, &paths[0].1);
        match trees.get(key) {
            None => {
                trees.insert(key, (name, fate));
            }
            Some((first, reference)) if reference.tree != fate.tree => {
                let probe = |f: &Fate| Fate {
                    mint: None,
                    letter: None,
                    ..f.clone()
                };
                failures.push(format!(
                    "context [{key}]: `{name}` differs from `{first}`: {}",
                    probe(reference).differs(&probe(fate)).unwrap_or_default()
                ));
            }
            Some(_) => {}
        }
    }
    failures.extend(agree("context", groups));
    eprintln!("context: {paths} paths");
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// Accept: struck addresses accepted one by one, together, in any grouping and order, or a
// qualified one from its own project, reach one tree.

/// Every ordered partition of `items` into blocks.
fn ordered_partitions<T: Clone>(items: &[T]) -> Vec<Vec<Vec<T>>> {
    if items.is_empty() {
        return vec![vec![]];
    }
    let (first, rest) = (&items[0], &items[1..]);
    let mut out = Vec::new();
    for partition in ordered_partitions(rest) {
        // `first` joins an existing block, or opens a new one at any position.
        for i in 0..partition.len() {
            let mut p = partition.clone();
            p[i].insert(0, first.clone());
            out.push(p);
        }
        for i in 0..=partition.len() {
            let mut p = partition.clone();
            p.insert(i, vec![first.clone()]);
            out.push(p);
        }
    }
    out
}

/// The monorepo with, on `main`, a mention of `rone` in the root guide, and from the root a
/// qualified marker, an adoption and a mention of `svc:sone`.
fn mono_with_pointers(tpl: &Template) -> Repo {
    let r = Repo::from(tpl);
    let (rone, sone) = (tpl.id("rone"), tpl.id("sone"));
    r.write(
        "docs/guide.md",
        &format!("# Guide\n\nRead § {rone}.\n\nRead § svc:{sone}.\n"),
    );
    r.write(
        "src/q.rs",
        &format!(
            "// § svc:{sone}\npub fn drained() {{}}\n\n// § svc:{sone}.a\npub fn waited() {{}}\n"
        ),
    );
    r.append("docs/decisions/r.md", &format!("\n**§ svc:{sone}**\n"));
    r.ok("", &["fix", "--all", "--write"]);
    r.commit("pointers");
    r
}

#[test]
fn accept_sets() {
    let tpl = Template::mono();
    let (rone, rtwo, sone) = (tpl.id("rone"), tpl.id("rtwo"), tpl.id("sone"));
    let all = [rone.to_string(), format!("{rtwo}.a"), format!("svc:{sone}")];
    let mut cases = Vec::new();
    for mask in 1..8usize {
        let subset: Vec<String> = (0..3)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| all[i].clone())
            .collect();
        for partition in ordered_partitions(&subset) {
            cases.push((subset.clone(), partition.clone(), false));
            if partition
                .iter()
                .any(|b| b.len() == 1 && b[0].starts_with("svc:"))
            {
                cases.push((subset.clone(), partition, true));
            }
        }
    }
    let results = parallel(cases, |(subset, partition, from_svc)| {
        let mut failures = Vec::new();
        let r = mono_with_pointers(tpl);
        r.git(&["checkout", "-q", "-b", "work"]);
        for address in &subset {
            match address.as_str() {
                a if a == rone => r.strike_law("docs/decisions/r.md", MONO[0].2),
                a if a.starts_with("svc:") => r.strike_law("svc/docs/decisions/s.md", MONO[2].2),
                _ => r.strike_clause("docs/decisions/r.md", "The signature names its key."),
            }
        }
        r.commit("strike");
        let name = format!("{partition:?} from_svc={from_svc}");
        for block in &partition {
            let (sub, local);
            let mut args = vec!["accept"];
            if from_svc && block.len() == 1 && block[0].starts_with("svc:") {
                sub = "svc";
                local = block[0].trim_start_matches("svc:").to_string();
                args.push(&local);
            } else {
                sub = "";
                args.extend(block.iter().map(String::as_str));
            }
            let dry = r.sx(sub, &args);
            args.push("--write");
            let wet = r.sx(sub, &args);
            if !wet.ok {
                failures.push(format!(
                    "accept_sets {name}: `accept {block:?}` in {sub:?} refused:\n{}",
                    wet.text
                ));
            }
            if actions(&dry.text) != actions(&wet.text) {
                failures.push(format!(
                    "accept_sets {name}: the dry-run of `accept {block:?}` announced other actions:\n--- dry-run\n{}\n--- write\n{}",
                    dry.text, wet.text
                ));
            }
        }
        let fate = r.fate(None, None);
        (format!("{subset:?}"), name, fate, failures)
    });
    let mut failures = Vec::new();
    let mut flat = Vec::new();
    for r in results {
        match r {
            Ok((group, name, fate, f)) => {
                failures.extend(f);
                flat.push(Ok((group, name, fate)));
            }
            Err(e) => flat.push(Err(e)),
        }
    }
    let paths = flat.len();
    let (groups, broke) = collect("accept_sets", flat);
    failures.extend(broke);
    for (group, paths) in &groups {
        let fate = &majority(paths).1;
        let mut expect = |ok: bool, row: &str, what: &str| {
            if !ok {
                failures.push(format!("accept_sets [{group}]: {row}: {what}"));
            }
        };
        let code: String = ["src/g.rs", "src/q.rs", "svc/src/w.rs"]
            .iter()
            .filter_map(|f| fate.tree.get(*f))
            .cloned()
            .collect();
        let guide = &fate.tree["docs/guide.md"];
        if group.contains(&format!("\"{rone}\"")) {
            expect(
                fate.tree["docs/decisions/r.md"].contains(&format!("~~{}~~", MONO[0].2)),
                "sh08cg85f.i",
                "the struck text stays",
            );
            expect(
                !code.contains(&format!("§ {rone}@")) && !code.contains(&format!("§ {rone}.a@")),
                "tavfa9ps9.h",
                "its markers go",
            );
            expect(
                guide.contains(&format!("~~§ {rone}~~")),
                "tavfa9ps9.i",
                "its mention is struck in place",
            );
        }
        if group.contains(&format!("{rtwo}.a")) {
            expect(
                fate.tree["docs/decisions/r.md"].contains("~~The signature names its key.~~"),
                "pxb8k3rpp.f",
                "the struck text stays",
            );
            expect(
                !code.contains(&format!("§ {rtwo}.a@")),
                "tavfa9ps9.h",
                "its marker goes",
            );
        }
        if group.contains("svc:") {
            expect(
                fate.tree["svc/docs/decisions/s.md"].contains(&format!("~~{}~~", MONO[2].2)),
                "sh08cg85f.i",
                "the struck text stays",
            );
            expect(
                !code.contains(&format!("§ {sone}")) && !code.contains(&format!("§ svc:{sone}")),
                "tavfa9ps9.h",
                "its markers go in every project",
            );
            expect(
                !fate.tree["docs/decisions/r.md"].contains(&format!("**§ svc:{sone}**")),
                "zrsmexfjm.g",
                "the adoption goes",
            );
            expect(
                guide.contains(&format!("~~§ svc:{sone}~~")),
                "tavfa9ps9.i",
                "its qualified mention is struck in place",
            );
        }
        expect(
            fate.check_ok,
            "a74wk4ecd",
            &format!(
                "`check --all` passes once every struck address is accepted: {:?}",
                fate.check
            ),
        );
    }
    failures.extend(agree("accept_sets", groups));
    eprintln!("accept_sets: {paths} paths");
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// Pointers: a marker, a mention, a struck mention and a cite reach the same fate whether they
// name a law of their own project or, qualified, a law of another one.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Active,
    /// A draft no marker of its project names, `?` added to its head.
    Draft,
    /// Struck, its markers in its project still there.
    Struck,
    /// An address no project ever held.
    Never,
}

/// The kinds of pointer, each in a file of its own so a finding is told by its path.
const KINDS: &[(&str, &str)] = &[
    ("marker", "src/p.rs"),
    ("mention", "docs/mention.md"),
    ("struck mention", "docs/struck.md"),
    ("cite", "docs/decisions/cite.md"),
];

/// What `check --all` says on each pointer file: `error`, `warning` or `clean`. A finding names
/// its path from its project's root, so one test reads both sides.
fn verdicts(r: &Repo) -> Vec<String> {
    let (_, findings) = r.findings("", &["--all"]);
    KINDS
        .iter()
        .map(|(kind, file)| {
            let on = |k: &str| {
                findings
                    .iter()
                    .any(|f| f.starts_with(k) && f.contains(&format!(" {file}:")))
            };
            let verdict = if on("error") {
                "error"
            } else if on("warning") {
                "warning"
            } else {
                "clean"
            };
            format!("{kind}: {verdict}")
        })
        .collect()
}

#[test]
fn pointers() {
    let tpl = Template::mono();
    let stwo = tpl.id("stwo");
    let mut cases = Vec::new();
    for state in [State::Active, State::Draft, State::Struck, State::Never] {
        for qualified in [false, true] {
            cases.push((state, qualified));
        }
    }
    let results = parallel(cases, |(state, qualified)| {
        let r = Repo::from(tpl);
        r.git(&["checkout", "-q", "-b", "work"]);
        let note = "svc/docs/decisions/s.md";
        match state {
            State::Active | State::Never => {}
            State::Draft => {
                r.replace(
                    note,
                    &format!("**§ <a id=\"{stwo}\""),
                    &format!("**§? <a id=\"{stwo}\""),
                );
                r.replace(
                    note,
                    "- (a) Each log line names the job.",
                    "- (a)? Each log line names the job.",
                );
                let code = r.read("svc/src/w.rs");
                let kept: Vec<&str> = code
                    .split("\n\n")
                    .filter(|b| !b.contains(&format!("§ {stwo}")))
                    .collect();
                r.write(
                    "svc/src/w.rs",
                    &format!("{}\n", kept.join("\n\n").trim_end()),
                );
            }
            State::Struck => r.strike_law(note, MONO[3].2),
        }
        let id = if state == State::Never {
            "abcdefgh1"
        } else {
            stwo
        };
        // A local pointer lives in `svc` beside the law; a qualified one in the root.
        let (prefix, address, link) = if qualified {
            (
                "",
                format!("svc:{id}"),
                format!("../../svc/docs/decisions/s.md#{id}"),
            )
        } else {
            ("svc/", id.to_string(), format!("s.md#{id}"))
        };
        let at = |rel: &str| format!("{prefix}{rel}");
        r.write(
            &at("src/p.rs"),
            &format!("// § {address}\npub fn pointed() {{}}\n"),
        );
        r.write(
            &at("docs/mention.md"),
            &format!("# Mention\n\nRead § {address}.\n"),
        );
        r.write(
            &at("docs/struck.md"),
            &format!("# Struck\n\nRead ~~§ {address}~~.\n"),
        );
        r.write(
            &at("docs/decisions/cite.md"),
            &format!("# Cite\n\nThis note reads [{address}]({link}) as its source.\n"),
        );
        if !qualified {
            // The `svc` guide is documentation too, as the root's is.
            let agents =
                r.read("svc/AGENTS.md")
                    .replacen("<silcrow", "<silcrow docs=\"docs/*.md\"", 1);
            r.write("svc/AGENTS.md", &agents);
        }
        r.commit("pointers");
        let before = verdicts(&r);
        let fixed = r.sx("", &["fix", "--all", "--write"]);
        r.commit("fixed");
        let after = verdicts(&r);
        let head = r
            .read(note)
            .lines()
            .find(|l| l.contains(&format!("id=\"{stwo}\"")))
            .unwrap()
            .to_string();
        (state, qualified, before, after, head, fixed.ok)
    });
    let mut failures = Vec::new();
    // By state: (qualified, verdicts before `fix`, after it, the law's head, `fix` passed).
    type Side = (bool, Vec<String>, Vec<String>, String, bool);
    let mut by_state: BTreeMap<String, Vec<Side>> = BTreeMap::new();
    for r in results {
        match r {
            Ok((state, qualified, before, after, head, fixed)) => by_state
                .entry(format!("{state:?}"))
                .or_default()
                .push((qualified, before, after, head, fixed)),
            Err(e) => failures.push(format!("pointers: a path broke: {e}")),
        }
    }
    for (state, paths) in &by_state {
        if paths.len() != 2 {
            continue;
        }
        let (local, qualified) = if paths[0].0 {
            (&paths[1], &paths[0])
        } else {
            (&paths[0], &paths[1])
        };
        // Only a marker of its own project implements a draft, so past `check` the two differ.
        let draft = state == "Draft";
        if local.1 != qualified.1
            || (!draft
                && (local.2 != qualified.2 || local.3 != qualified.3 || local.4 != qualified.4))
        {
            failures.push(format!(
                "pointers [{state}]: a qualified pointer reaches another fate than a local one:\n  local:     check {:?}, after fix {:?}, fix ok={}, head {}\n  qualified: check {:?}, after fix {:?}, fix ok={}, head {}",
                local.1, local.2, local.4, local.3, qualified.1, qualified.2, qualified.4, qualified.3
            ));
        }
        for (side, (_, before, after, head, _)) in [("local", local), ("qualified", qualified)] {
            let mut expect = |ok: bool, row: &str, what: &str| {
                if !ok {
                    failures.push(format!("pointers [{state} {side}]: {row}: {what}: check {before:?}, after fix {after:?}"));
                }
            };
            let has = |v: &[String], s: &str| v.iter().any(|x| x == s);
            match state.as_str() {
                "Active" => expect(
                    after.iter().all(|v| v.ends_with("clean")),
                    "t01d8tt8q.b",
                    "every pointer to an active law resolves once `fix` pinned the bare marker",
                ),
                "Draft" => {
                    expect(
                        has(before, "marker: error"),
                        "tavfa9ps9.e",
                        "a marker to a draft fails `check`",
                    );
                    match side {
                        "local" => {
                            expect(
                                !head.contains("§?"),
                                "sh08cg85f.c",
                                "`fix` makes a draft a marker of its project names active",
                            );
                            expect(
                                has(after, "marker: clean"),
                                "sh08cg85f.c",
                                "the marker resolves once `fix` dropped the `?`",
                            );
                        }
                        _ => {
                            expect(
                                head.contains("§?"),
                                "sh08cg85f.c",
                                "a qualified marker leaves the draft of another project a draft",
                            );
                            expect(
                                has(after, "marker: error"),
                                "tavfa9ps9.e",
                                "a qualified marker to a draft fails until its project implements it",
                            );
                        }
                    }
                }
                "Struck" => {
                    expect(
                        has(before, "marker: error"),
                        "tavfa9ps9.d",
                        "a marker to a struck law fails `check`",
                    );
                    expect(
                        has(before, "mention: warning"),
                        "tavfa9ps9.b",
                        "a mention of a struck law warns",
                    );
                    expect(
                        has(before, "struck mention: clean"),
                        "tavfa9ps9.c",
                        "a struck mention of a held law is history",
                    );
                    expect(
                        has(before, "cite: clean"),
                        "tavfa9ps9.a",
                        "a cite to a struck law resolves as history",
                    );
                }
                "Never" => {
                    expect(
                        has(before, "struck mention: error"),
                        "tavfa9ps9.c",
                        "a struck mention of an address never held fails",
                    );
                    expect(
                        has(before, "marker: error"),
                        "tavfa9ps9",
                        "a marker of an address never held fails",
                    );
                }
                _ => {}
            }
        }
    }
    eprintln!(
        "pointers: {} paths",
        by_state.values().map(Vec::len).sum::<usize>()
    );
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// A struck mention of a law the tree declares is history in a committed repo, before the first
// commit and outside git alike.

#[test]
fn struck_mention_history() {
    let tpl = Template::single();
    let law = tpl.id("law");
    let mut cases = Vec::new();
    for place in ["committed", "no commit", "no git"] {
        for mention in [false, true] {
            cases.push((place, mention));
        }
    }
    let results = parallel(cases, |(place, mention)| {
        let r = Repo::from(tpl);
        if place != "committed" {
            std::fs::remove_dir_all(r.path(".git")).unwrap();
        }
        if place == "no commit" {
            r.git(&["init", "-q", "-b", "main", "--template="]);
        }
        if mention {
            r.write(
                "docs/guide.md",
                &format!("# Guide\n\nThe retry rule was ~~§ {law}~~.\n"),
            );
        }
        let (ok, findings) = r.findings("", &[]);
        (place, mention, ok, findings)
    });
    let mut failures = Vec::new();
    for r in &results {
        match r {
            Ok((place, mention, ok, findings)) => {
                if !ok {
                    failures.push(format!(
                        "struck_mention_history [{place}, mention={mention}]: tavfa9ps9.c: a struck mention of a law the tree declares is history, and `check` passes: {findings:?}"
                    ));
                }
            }
            Err(e) => failures.push(format!("struck_mention_history: a path broke: {e}")),
        }
    }
    eprintln!("struck_mention_history: {} paths", results.len());
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// Remint: `accept <id>` and `fix --remint` on a reworded law reach one tree, with every pointer
// in every project, and refuse alike what neither may mint.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reword {
    /// A sentence no law carries.
    Fresh,
    /// The sentence of another law of the same project.
    Duplicate,
    /// Reworded and struck at once.
    Struck,
}

#[test]
fn remint() {
    let tpl = Template::mono();
    let mut cases = Vec::new();
    for svc in [false, true] {
        for reword in [Reword::Fresh, Reword::Duplicate, Reword::Struck] {
            // `fix --remint` reads nothing for a person, so a pin over the moved sentence stays
            // drifted (t01d8tt8q.d) until `accept` of the new id, which `accept` alone does at once.
            for verb in ["accept", "fix --remint, accept"] {
                cases.push((svc, reword, verb));
            }
        }
    }
    let results = parallel(cases, |(svc, reword, verb)| {
        let mut failures = Vec::new();
        let r = mono_with_pointers(tpl);
        let (name, sub, note, other) = if svc {
            ("sone", "svc", "svc/docs/decisions/s.md", MONO[3].2)
        } else {
            ("rone", "", "docs/decisions/r.md", MONO[1].2)
        };
        let id = tpl.id(name);
        let old = if svc { MONO[2].2 } else { MONO[0].2 };
        // A cite in the prose of the root's note, qualified when the law lives in `svc`.
        let (address, link) = if svc {
            (
                format!("svc:{id}"),
                format!("../../svc/docs/decisions/s.md#{id}"),
            )
        } else {
            (id.to_string(), format!("r.md#{id}"))
        };
        r.append(
            "docs/decisions/r.md",
            &format!("\nThis note reads [{address}]({link}) as a source.\n"),
        );
        r.commit("cite");
        r.git(&["checkout", "-q", "-b", "work"]);
        let new = match reword {
            Reword::Fresh => "The service refuses an unsigned call.".to_string(),
            Reword::Duplicate => other.to_string(),
            Reword::Struck => "The service refuses an unsigned call.".to_string(),
        };
        r.replace(note, &format!("</a> {old}**"), &format!("</a> {new}**"));
        if reword == Reword::Struck {
            r.strike_law(note, &new);
        }
        r.commit("reword");
        let mut args: Vec<&str> = if verb == "accept" {
            vec!["accept", id]
        } else {
            vec!["fix", "--remint"]
        };
        let dry = r.sx(sub, &args);
        args.push("--write");
        let wet = r.sx(sub, &args);
        if actions(&dry.text) != actions(&wet.text) {
            failures.push(format!(
                "remint {verb} {reword:?} svc={svc}: the dry-run announced other actions:\n--- dry-run\n{}\n--- write\n{}",
                dry.text, wet.text
            ));
        }
        if verb.starts_with("fix") && wet.ok {
            let new_id = head_id(&r.read(note), &new);
            let then = r.sx(sub, &["accept", &new_id, "--write"]);
            if !then.ok {
                failures.push(format!("remint {verb} {reword:?} svc={svc}: `accept {new_id}` after `fix --remint` refused:\n{}", then.text));
            }
        }
        if svc && wet.ok {
            // The root reads the moved sentence through its qualified markers: their drift is
            // the root's to accept, since a remint re-pins only a pin whose sole moved input is
            // the id (xnsbksxv6.e, xnsbksxv6.l).
            let new_id = format!("svc:{}", head_id(&r.read(note), &new));
            let then = r.sx("", &["accept", &new_id, "--write"]);
            if !then.ok {
                failures.push(format!(
                    "remint {verb} {reword:?}: the root's `accept {new_id}` refused:\n{}",
                    then.text
                ));
            }
        }
        let fate = r.fate(None, None);
        (
            format!("svc={svc} {reword:?}"),
            verb.to_string(),
            fate,
            failures,
            wet.ok,
            id.to_string(),
        )
    });
    let mut failures = Vec::new();
    let mut flat = Vec::new();
    let mut verbs_ok = BTreeMap::new();
    for r in results {
        match r {
            Ok((group, name, fate, f, ok, id)) => {
                failures.extend(f);
                verbs_ok.insert((group.clone(), name.clone()), (ok, id));
                flat.push(Ok((group, name, fate)));
            }
            Err(e) => flat.push(Err(e)),
        }
    }
    let paths = flat.len();
    let (groups, broke) = collect("remint", flat);
    failures.extend(broke);
    for (group, paths) in &groups {
        for (verb, fate) in paths {
            let (ok, id) = &verbs_ok[&(group.clone(), verb.clone())];
            let mut expect = |good: bool, row: &str, what: &str| {
                if !good {
                    failures.push(format!(
                        "remint [{group}] {verb}: {row}: {what}: check {:?}",
                        fate.check
                    ));
                }
            };
            let all: String = fate.tree.values().cloned().collect();
            if group.ends_with("Fresh") {
                expect(*ok, "sh08cg85f.e", "a reworded law is reminted");
                expect(
                    fate.check_ok,
                    "tavfa9ps9.g",
                    "every pointer in every project follows the new id",
                );
                let pointers = all.matches(&format!("§ {id}")).count()
                    + all.matches(&format!("§ svc:{id}")).count();
                let anchors = all.matches(&format!("id=\"{id}\"")).count();
                expect(
                    pointers == 0,
                    "tavfa9ps9.g",
                    &format!("no pointer names the old id `{id}` ({pointers} left)"),
                );
                expect(
                    anchors == 1,
                    "n78k6apjw.c",
                    "the old id stays as an alias anchor in the head of the same law",
                );
            } else if group.ends_with("Duplicate") {
                expect(
                    !*ok,
                    "n78k6apjw.b",
                    "a remint to the id of another law is refused",
                );
                expect(
                    !fate.check_ok,
                    "n78k6apjw.b",
                    "`check` fails the reworded law",
                );
            } else {
                expect(
                    !*ok,
                    "sh08cg85f",
                    "a law reworded and struck at once is refused a remint",
                );
            }
        }
    }
    failures.extend(agree("remint", groups));
    eprintln!("remint: {paths} paths");
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// Eject: every kind of qualified pointer from a project that stays into the ejected one makes
// `eject` refuse and write nothing.

#[test]
fn eject() {
    let tpl = Template::mono();
    let stwo = tpl.id("stwo");
    let pointers: Vec<(&str, &str, String)> = vec![
        ("none", "", String::new()),
        (
            "marker",
            "src/p.rs",
            format!("// § svc:{stwo}\npub fn pointed() {{}}\n"),
        ),
        (
            "adoption",
            "docs/decisions/adopt.md",
            format!("# Adopt\n\n**§ svc:{stwo}.a**\n"),
        ),
        (
            "mention",
            "docs/mention.md",
            format!("# Mention\n\nRead § svc:{stwo}.\n"),
        ),
        (
            "struck mention",
            "docs/struck.md",
            format!("# Struck\n\nRead ~~§ svc:{stwo}~~.\n"),
        ),
        (
            "cite",
            "docs/decisions/cite.md",
            format!(
                "# Cite\n\nThis note reads [svc:{stwo}](../../svc/docs/decisions/s.md#{stwo}) as its source.\n"
            ),
        ),
    ];
    let results = parallel(pointers, |(kind, file, text)| {
        let r = Repo::from(tpl);
        if !file.is_empty() {
            r.write(file, &text);
            if kind == "adoption" {
                r.write(
                    "src/adopted.rs",
                    &format!("// § svc:{stwo}.a\npub fn named() {{}}\n"),
                );
            }
            r.ok("", &["fix", "--all", "--write"]);
        }
        r.commit("pointer");
        let before = r.tree();
        let out = r.sx("svc", &["eject", "--write"]);
        let unchanged = r.tree() == before;
        let (check_ok, findings) = r.findings("", &[]);
        (kind, out.ok, unchanged, check_ok, findings, out.text)
    });
    let mut failures = Vec::new();
    for r in &results {
        match r {
            Ok((kind, ok, unchanged, check_ok, findings, text)) => {
                if *kind == "adoption" && !text.contains(&format!("adopt.md:3: § svc:{stwo}.a")) {
                    failures.push(format!(
                        "eject [adoption]: qeka6zh48.h: the refusal names the adopted clause with its letter: {text}"
                    ));
                }
                if *kind == "none" {
                    if !ok || !check_ok {
                        failures.push(format!("eject [none]: qeka6zh48: eject succeeds and the root still checks: {findings:?}"));
                    }
                } else if *ok || !unchanged {
                    failures.push(format!(
                        "eject [{kind}]: qeka6zh48.h, zrsmexfjm.i: a qualified {kind} into the ejected project makes `eject` refuse and write nothing (ok={ok}, unchanged={unchanged}, check after: {findings:?})"
                    ));
                }
            }
            Err(e) => failures.push(format!("eject: a path broke: {e}")),
        }
    }
    eprintln!("eject: {} paths", results.len());
    report(failures);
}

// ---------------------------------------------------------------------------------------------
// Merge: what a branch bore and struck is erased whether `squash` ran before the merge, on the
// default branch after it, or on a branch a pull request lands after it, each landing passes a
// comparing check, and the id or letter is free again only when the default branch never held it.

#[test]
fn merge_squash() {
    let tpl = Template::single();
    let law = tpl.id("law").to_string();
    let mut cases = Vec::new();
    for change in [Change::BornLaw, Change::BornClause] {
        for path in [
            "squash, merge",
            "squash, squash merge",
            "merge, squash",
            "squash merge, squash",
            "merge, detached squash",
            "squash merge, squash in a pull request",
        ] {
            cases.push((change, path));
        }
    }
    let results = parallel(cases, |(change, path)| {
        let r = Repo::from(tpl);
        r.git(&["checkout", "-q", "-b", "work"]);
        apply(&r, &law, change);
        r.commit("change");
        // Each landing of a squash is checked against what it lands on, as its review would be.
        let mut comparing = Vec::new();
        let mut compare = |r: &Repo, base: &str| {
            let o = r.sx("", &["check", "--base", base]);
            if !o.ok {
                comparing.push(format!("comparing check: {}", o.text.trim()));
            }
        };
        let before = path.starts_with("squash,");
        if before {
            r.ok("", &["squash", "--write"]);
            r.commit("squashed");
            compare(&r, "main");
        }
        r.git(&["checkout", "-q", "main"]);
        if path.contains("squash merge") {
            r.git(&["merge", "-q", "--squash", "work"]);
            r.commit("squash merge");
        } else {
            r.git(&["merge", "-q", "--no-ff", "--no-edit", "work"]);
        }
        if path.contains("pull request") {
            r.git(&["checkout", "-q", "-b", "cleanup"]);
            r.ok("", &["squash", "--write"]);
            r.commit("squashed");
            compare(&r, "main");
            r.git(&["checkout", "-q", "main"]);
            r.git(&["merge", "-q", "--ff-only", "cleanup"]);
        } else if !before {
            if path.contains("detached") {
                r.git(&["checkout", "-q", "--detach", "main"]);
            }
            r.ok("", &["squash", "--on-default-branch", "--write"]);
            land(
                &r,
                if path.contains("detached") {
                    Place::Detached
                } else {
                    Place::Main
                },
            );
            r.commit("squashed");
            compare(&r, "HEAD~1");
        }
        let mut fate = match change {
            Change::BornLaw => r.fate(Some(BORN), None),
            _ => r.fate(None, Some(("docs/decisions/a.md", law.as_str()))),
        };
        fate.check.extend(comparing);
        // The path ends in `check` after a new clause, which owes no erased letter back.
        if matches!(change, Change::BornClause) {
            let said = r.check_after_new_clause("docs/decisions/a.md", &law);
            fate.check.extend(
                said.lines()
                    .filter(|l| l.contains("a retired letter stays"))
                    .map(|l| format!("after a new clause: {}", l.trim())),
            );
        }
        let held = if before {
            "never held"
        } else {
            "held by the default branch"
        };
        (format!("{change:?} {held}"), path.to_string(), fate)
    });
    let paths = results.len();
    let (groups, mut failures) = collect("merge_squash", results);
    let mut trees: BTreeMap<String, (String, BTreeMap<String, String>)> = BTreeMap::new();
    for (group, paths) in &groups {
        let (name, fate) = majority(paths);
        let note = &fate.tree["docs/decisions/a.md"];
        let mut expect = |ok: bool, row: &str, what: &str| {
            if !ok {
                failures.push(format!("merge_squash [{group}]: {row}: {what}\n{note}"));
            }
        };
        expect(
            !fate.check.iter().any(|l| l.starts_with("comparing check")),
            "m2gcm2ckr.c",
            "a comparing check passes each landing of the squash",
        );
        match group.as_str() {
            "BornLaw never held" => {
                expect(!note.contains(BORN), "sh08cg85f.j", "the law is erased");
                expect(fate.mint.is_some(), "n78k6apjw.f", "its id is free again");
            }
            "BornLaw held by the default branch" => {
                expect(!note.contains(BORN), "sh08cg85f.j", "the law is erased");
                expect(
                    fate.mint.is_none(),
                    "n78k6apjw.h",
                    "the default branch held its id, which stays taken",
                );
            }
            "BornClause never held" => {
                expect(
                    clause_line(note, &law, "b").is_none(),
                    "pxb8k3rpp.g",
                    "the clause is erased",
                );
                expect(
                    fate.letter.as_deref() == Some("b"),
                    "pxb8k3rpp.g",
                    "its letter is free again",
                );
            }
            "BornClause held by the default branch" => {
                expect(
                    clause_line(note, &law, "b").is_none(),
                    "pxb8k3rpp.g",
                    "the clause is erased",
                );
                expect(
                    fate.letter.as_deref() == Some("c"),
                    "pxb8k3rpp.o",
                    "the default branch held its letter",
                );
                expect(
                    !fate
                        .check
                        .iter()
                        .any(|l| l.starts_with("after a new clause")),
                    "p3d0xmb3t.a",
                    "a letter the default branch held only struck is owed no tombstone",
                );
            }
            _ => {}
        }
        // Before or after the merge, the tree is the same.
        let key = format!("{:?}", group.split(' ').next());
        match trees.get(&key) {
            Some((first, tree)) if *tree != fate.tree => failures.push(format!(
                "merge_squash [{key}]: `{name}` leaves another tree than `{first}`"
            )),
            Some(_) => {}
            None => {
                trees.insert(key, (name.clone(), fate.tree.clone()));
            }
        }
    }
    failures.extend(agree("merge_squash", groups));
    eprintln!("merge_squash: {paths} paths");
    report(failures);
}
