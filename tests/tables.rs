//! The model tables (docs/decisions/model.md, model/markers.md, model/block.md) read as state
//! tables, as SCR tables are checked: each live row is parsed into its from-states, steps,
//! condition and outcome over the explicit vocabulary of `tables/spec.rs`, then checked for
//! - overlap: two rows whose conditions can both hold for one state and step, with different
//!   outcomes;
//! - gap: a state and step a row covers whose conditions leave a case without a row, and a verb
//!   with no row at all for a state the table reaches;
//! - dead end: a state a row reaches that no row leaves and the law does not declare final;
//! - vocabulary: a condition written outside the "when" vocabulary.
//!
//! Struck rows are ignored. Laws are frozen while this lands, so every finding in the current
//! tables is listed in `tables/expected.rs` with its reason, and a finding that appears or goes
//! away fails the test until that list follows.
#[path = "tables/expected.rs"]
mod expected;
#[path = "tables/spec.rs"]
mod spec;

use spec::{Spec, BOOL, KINDS, SPECS, TARGETS, VARIANTS, VARS, WHEN};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const FILES: &[&str] = &[
    "docs/decisions/model.md",
    "docs/decisions/model/markers.md",
    "docs/decisions/model/block.md",
    "docs/decisions/model/context.md",
];
const STATE_HEADER: &str = "| row | from | step | when | to | what stays |";
// A context table has no step and no state: its rows rest on the relation tests of tests/oracle.
const CONTEXT_HEADER: &str =
    "| row | input | the tree | the point | revisions | the index | governed by |";
// The index of the rows the Quint model checks, which the context of model.md holds.
const QUINT_HEADER: &str = "| model | rows Quint checks | also |";

#[derive(Clone, Debug)]
enum F {
    True,
    Is(String, BTreeSet<String>),
    Not(Box<F>),
    And(Vec<F>),
    Or(Vec<F>),
}

struct Row {
    letter: String,
    from: Vec<(String, F)>,
    /// States the from cell names by name, not through `any state`.
    named: BTreeSet<String>,
    /// The pointer kinds and targets the from cell names one by one, `*` for every one.
    pairs: Vec<(String, String)>,
    steps: Vec<String>,
    when: F,
    to: String,
}

#[derive(Default)]
struct Findings {
    overlaps: BTreeSet<String>,
    gaps: BTreeSet<String>,
    dead_ends: BTreeSet<String>,
    vocabulary: BTreeSet<String>,
}

fn findings() -> &'static Findings {
    static ONCE: OnceLock<Findings> = OnceLock::new();
    ONCE.get_or_init(|| {
        let mut out = Findings::default();
        let tables = read_tables();
        let found: BTreeSet<&str> = tables.keys().map(String::as_str).collect();
        let specified: BTreeSet<&str> = SPECS.iter().map(|s| s.law).collect();
        assert_eq!(
            found, specified,
            "each state table of the models has a spec, and no more"
        );
        for spec in SPECS {
            let rows = parse_rows(spec, &tables[spec.law], &mut out.vocabulary);
            analyse(spec, &rows, &mut out);
        }
        out
    })
}

/// The live rows of each state table, keyed by the law whose head stands above it.
fn read_tables() -> BTreeMap<String, Vec<Vec<String>>> {
    let root = env!("CARGO_MANIFEST_DIR");
    let mut tables: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for file in FILES {
        let text = std::fs::read_to_string(format!("{root}/{file}")).unwrap();
        let mut law: Option<String> = None;
        let mut current: Option<String> = None;
        let mut previous = "";
        for line in text.lines() {
            const HEAD: &str = "**§ <a id=\"";
            if let Some(at) = line.find(HEAD) {
                law = Some(line[at + HEAD.len()..at + HEAD.len() + 9].to_string());
            }
            let is_row = line.starts_with('|');
            if is_row && !previous.starts_with('|') {
                assert!(
                    line == STATE_HEADER || line == CONTEXT_HEADER || line == QUINT_HEADER,
                    "{file}: a model table whose header is neither a state, a context nor the Quint index table: {line}"
                );
                current = (line == STATE_HEADER).then(|| {
                    let law = law
                        .clone()
                        .unwrap_or_else(|| panic!("{file}: a table under no law"));
                    assert!(!tables.contains_key(&law), "{law} has two tables");
                    tables.insert(law.clone(), Vec::new());
                    law
                });
            } else if is_row && !line.starts_with("|---") {
                if let Some(law) = &current {
                    let cells = cells(line);
                    if !struck(&cells) {
                        tables.get_mut(law).unwrap().push(cells);
                    }
                }
            }
            if !is_row {
                current = None;
            }
            previous = line;
        }
    }
    tables
}

fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    let mut out = vec![String::new()];
    let mut code = false;
    for c in inner.chars() {
        match c {
            '`' => {
                code = !code;
                out.last_mut().unwrap().push(c);
            }
            '|' if !code => out.push(String::new()),
            _ => out.last_mut().unwrap().push(c),
        }
    }
    out.iter().map(|c| c.trim().to_string()).collect()
}

/// A struck row has `~~` outside inline code, or is a tombstone.
fn struck(cells: &[String]) -> bool {
    cells.iter().any(|cell| {
        let mut code = false;
        let masked: String = cell
            .chars()
            .map(|c| {
                if c == '`' {
                    code = !code;
                }
                if code {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        masked.contains("~~") || masked.contains("**Retired.**")
    })
}

fn parse_rows(spec: &Spec, table: &[Vec<String>], vocabulary: &mut BTreeSet<String>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for cells in table {
        assert_eq!(
            cells.len(),
            6,
            "{}: a row of six cells: {cells:?}",
            spec.law
        );
        let letter = cells[0]
            .trim_end_matches('?')
            .trim_start_matches('(')
            .trim_end_matches(')')
            .to_string();
        let at = format!("{} ({letter})", spec.law);
        let (from, named, pairs) = parse_from(spec, &cells[1], &at);
        // `the same` repeats the step of the row above.
        let steps = if cells[2] == "the same" {
            rows.last()
                .unwrap_or_else(|| panic!("{at}: `the same` opens a table"))
                .steps
                .clone()
        } else {
            let phrases: Vec<&str> = spec.steps.iter().map(|s| s.0).collect();
            scan(&cells[2], &phrases, &[", or ", " or "])
                .unwrap_or_else(|rest| panic!("{at}: a step outside the vocabulary: {rest}"))
                .into_iter()
                .map(|(_, p)| lookup(spec.steps, p).to_string())
                .collect()
        };
        let when = parse_when(&cells[3], &at, vocabulary);
        let to = parse_to(spec, &cells[4], &at);
        rows.push(Row {
            letter,
            from,
            named,
            pairs,
            steps,
            when,
            to,
        });
    }
    rows
}

fn lookup<'a>(table: &'a [(&str, &str)], key: &str) -> &'a str {
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap()
}

fn all_states(spec: &Spec) -> Vec<String> {
    if spec.states.is_empty() {
        KINDS
            .iter()
            .flat_map(|k| TARGETS.iter().map(move |t| format!("{k}/{t}")))
            .collect()
    } else {
        spec.states.iter().map(|s| s.to_string()).collect()
    }
}

/// The states a from phrase names, and those it names by name.
fn expand(spec: &Spec, names: &str) -> (Vec<String>, BTreeSet<String>) {
    let mut out: Vec<String> = Vec::new();
    let mut named = BTreeSet::new();
    for item in names.split(',') {
        let (minus, item) = match item.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, item),
        };
        let states: Vec<String> = if item == "*" {
            spec.any.iter().map(|s| s.to_string()).collect()
        } else if let Some((k, t)) = item.split_once('/') {
            let ks: Vec<&str> = if k == "*" { KINDS.to_vec() } else { vec![k] };
            let ts: Vec<&str> = if t == "*" { TARGETS.to_vec() } else { vec![t] };
            ks.iter()
                .flat_map(|k| ts.iter().map(move |t| format!("{k}/{t}")))
                .collect()
        } else {
            assert!(spec.states.contains(&item), "{}: no state {item}", spec.law);
            named.insert(item.to_string());
            vec![item.to_string()]
        };
        if minus {
            out.retain(|s| !states.contains(s));
        } else {
            out.extend(states);
        }
    }
    (out, named)
}

type From = (Vec<(String, F)>, BTreeSet<String>, Vec<(String, String)>);

fn parse_from(spec: &Spec, cell: &str, at: &str) -> From {
    let phrases: Vec<&str> = spec.from.iter().map(|f| f.0).collect();
    let parts = scan(cell, &phrases, &[", or ", " or ", ", "])
        .unwrap_or_else(|rest| panic!("{at}: a from state outside the vocabulary: {rest}"));
    let mut out: Vec<(String, F)> = Vec::new();
    let mut named = BTreeSet::new();
    let mut pairs = Vec::new();
    for (_, phrase) in parts {
        let (_, names, cond) = spec.from.iter().find(|f| f.0 == phrase).unwrap();
        pairs.extend(
            names
                .split(',')
                .filter(|item| !item.starts_with('-'))
                .filter_map(|item| item.split_once('/'))
                .map(|(k, t)| (k.to_string(), t.to_string())),
        );
        let (states, by_name) = expand(spec, names);
        named.extend(by_name);
        let cond = if cond.is_empty() {
            F::True
        } else {
            atoms(cond)
        };
        for s in states {
            match out.iter_mut().find(|(x, _)| *x == s) {
                Some((_, f)) => *f = F::Or(vec![f.clone(), cond.clone()]),
                None => out.push((s, cond.clone())),
            }
        }
    }
    (out, named, pairs)
}

fn parse_to(spec: &Spec, cell: &str, at: &str) -> String {
    let mut phrases: Vec<&(&str, &str)> = spec.to.iter().collect();
    phrases.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    phrases
        .into_iter()
        .find(|(p, _)| {
            cell.strip_prefix(p)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([',', ':', ' ']))
        })
        .map(|(_, o)| o.to_string())
        .unwrap_or_else(|| panic!("{at}: an outcome outside the vocabulary: {cell}"))
}

/// Splits `cell` into phrases of `phrases` joined by `connectives`, longest phrase first, each
/// with the connective before it; `Err` holds the text from where no phrase matches.
fn scan<'a>(
    cell: &str,
    phrases: &[&'a str],
    connectives: &[&'static str],
) -> Result<Vec<(&'static str, &'a str)>, String> {
    let mut sorted = phrases.to_vec();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.len()));
    let mut conns = connectives.to_vec();
    conns.sort_by_key(|c| std::cmp::Reverse(c.len()));
    let mut out = Vec::new();
    let mut rest = cell;
    let mut joint = "";
    loop {
        let phrase = sorted
            .iter()
            .find(|p| {
                rest.strip_prefix(**p).is_some_and(|after| {
                    after.is_empty() || conns.iter().any(|c| after.starts_with(c))
                })
            })
            .ok_or_else(|| rest.to_string())?;
        out.push((joint, *phrase));
        rest = &rest[phrase.len()..];
        if rest.is_empty() {
            return Ok(out);
        }
        joint = conns.iter().find(|c| rest.starts_with(**c)).unwrap();
        rest = &rest[joint.len()..];
    }
}

/// A condition: phrases of the vocabulary joined by `, and`, `, or` and `, ` (one list, its
/// joint named once), each part of phrases joined by ` and` or ` or`.
fn parse_when(cell: &str, at: &str, vocabulary: &mut BTreeSet<String>) -> F {
    if cell.is_empty() {
        return F::True;
    }
    let mut phrases: Vec<&str> = WHEN.iter().map(|w| w.0).collect();
    phrases.extend(VARIANTS.iter().map(|v| v.0));
    let Ok(parts) = scan(cell, &phrases, &[", and ", ", or ", ", ", " and ", " or "]) else {
        vocabulary.insert(format!("{at}: unknown \"{cell}\""));
        return F::Is(format!("?{at}"), BTreeSet::from(["true".to_string()]));
    };
    let mut groups: Vec<Vec<(&str, F)>> = vec![Vec::new()];
    let mut outer: BTreeSet<&str> = BTreeSet::new();
    for (joint, phrase) in parts {
        let f = match WHEN.iter().find(|w| w.0 == phrase) {
            Some((_, atoms_)) => atoms(atoms_),
            None => {
                let canonical = lookup(VARIANTS, phrase);
                vocabulary.insert(format!("{at}: \"{phrase}\" for \"{canonical}\""));
                parse_when(canonical, at, &mut BTreeSet::new())
            }
        };
        if joint.starts_with(',') {
            if joint != ", " {
                outer.insert(joint.trim_start_matches(", ").trim());
            }
            groups.push(Vec::new());
        }
        groups.last_mut().unwrap().push((joint.trim(), f));
    }
    let join = |op: &str, fs: Vec<F>| if op == "or" { F::Or(fs) } else { F::And(fs) };
    let inner: Vec<F> = groups
        .into_iter()
        .map(|group| {
            let ops: BTreeSet<&str> = group.iter().skip(1).map(|(j, _)| *j).collect();
            assert!(
                ops.len() <= 1,
                "{at}: `and` and `or` mixed without a comma: {cell}"
            );
            let op = ops.into_iter().next().unwrap_or("and");
            join(op, group.into_iter().map(|(_, f)| f).collect())
        })
        .collect();
    assert!(outer.len() <= 1, "{at}: `, and` and `, or` mixed: {cell}");
    assert!(
        inner.len() == 1 || !outer.is_empty(),
        "{at}: a list whose joint is never named: {cell}"
    );
    join(outer.into_iter().next().unwrap_or("and"), inner)
}

fn atoms(text: &str) -> F {
    F::And(
        text.split(" & ")
            .map(|atom| {
                let (var, values) = match atom.split_once('=') {
                    Some((var, values)) => (var, values.split('|').collect::<Vec<_>>()),
                    None => match atom.strip_prefix('!') {
                        Some(var) => (var, vec!["false"]),
                        None => (atom, vec!["true"]),
                    },
                };
                let domain = VARS
                    .iter()
                    .find(|(v, _)| *v == var)
                    .unwrap_or_else(|| panic!("no variable {var}"))
                    .1;
                assert!(
                    values.iter().all(|v| domain.contains(v)),
                    "{atom}: a value outside {var}"
                );
                F::Is(
                    var.to_string(),
                    values.iter().map(|v| v.to_string()).collect(),
                )
            })
            .collect(),
    )
}

fn vars(f: &F, out: &mut BTreeSet<String>) {
    match f {
        F::True => {}
        F::Is(v, _) => {
            out.insert(v.clone());
        }
        F::Not(f) => vars(f, out),
        F::And(fs) | F::Or(fs) => fs.iter().for_each(|f| vars(f, out)),
    }
}

fn eval(f: &F, env: &BTreeMap<String, String>) -> bool {
    match f {
        F::True => true,
        F::Is(v, values) => values.contains(&env[v]),
        F::Not(f) => !eval(f, env),
        F::And(fs) => fs.iter().all(|f| eval(f, env)),
        F::Or(fs) => fs.iter().any(|f| eval(f, env)),
    }
}

fn domain(spec: &Spec, var: &str) -> Vec<String> {
    let values = if var.starts_with('?') {
        BOOL
    } else {
        spec.domains
            .iter()
            .chain(VARS)
            .find(|(v, _)| *v == var)
            .unwrap()
            .1
    };
    values.iter().map(|v| v.to_string()).collect()
}

/// Every valuation of the variables `fs` read under which `f` holds.
fn models(spec: &Spec, fs: &[&F], f: &F) -> Vec<BTreeMap<String, String>> {
    let mut names = BTreeSet::new();
    fs.iter().for_each(|g| vars(g, &mut names));
    let mut envs = vec![BTreeMap::new()];
    for name in names {
        envs = envs
            .into_iter()
            .flat_map(|env| {
                domain(spec, &name)
                    .into_iter()
                    .map(|value| {
                        let mut env = env.clone();
                        env.insert(name.clone(), value);
                        env
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    envs.into_iter().filter(|env| eval(f, env)).collect()
}

/// Valuations written compactly: cases that differ in one variable merge, and a variable that
/// takes every value it can take among `possible` is dropped.
fn describe(possible: &[BTreeMap<String, String>], envs: &[BTreeMap<String, String>]) -> String {
    let mut range: BTreeMap<&String, BTreeSet<&String>> = BTreeMap::new();
    for env in possible {
        for (k, v) in env {
            range.entry(k).or_default().insert(v);
        }
    }
    let mut cases: Vec<BTreeMap<String, BTreeSet<String>>> = envs
        .iter()
        .map(|env| {
            env.iter()
                .map(|(k, v)| (k.clone(), BTreeSet::from([v.clone()])))
                .collect()
        })
        .collect();
    'merge: loop {
        for i in 0..cases.len() {
            for j in i + 1..cases.len() {
                let differ: Vec<String> = cases[i]
                    .keys()
                    .filter(|k| cases[i][*k] != cases[j][*k])
                    .cloned()
                    .collect();
                if differ.len() <= 1 {
                    let other = cases.remove(j);
                    if let Some(k) = differ.first() {
                        cases[i].get_mut(k).unwrap().extend(other[k].clone());
                    }
                    continue 'merge;
                }
            }
        }
        break;
    }
    let text: Vec<String> = cases
        .iter()
        .map(|case| {
            let atoms: Vec<String> = case
                .iter()
                .filter(|(k, v)| v.len() < range[k].len())
                .map(|(k, v)| format!("{k}={}", v.iter().cloned().collect::<Vec<_>>().join("|")))
                .collect();
            if atoms.is_empty() {
                "always".to_string()
            } else {
                atoms.join(" & ")
            }
        })
        .collect();
    text.join(" ; ")
}

fn implied(spec: &Spec, state: &str) -> F {
    spec.implies
        .iter()
        .find(|(s, _)| *s == state)
        .map_or(F::True, |(_, f)| atoms(f))
}

fn analyse(spec: &Spec, rows: &[Row], out: &mut Findings) {
    let states = all_states(spec);
    let steps: BTreeSet<&String> = rows.iter().flat_map(|r| &r.steps).collect();
    let mut overlaps: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut gaps: BTreeMap<(String, String, String), BTreeSet<String>> = BTreeMap::new();
    let mut silent: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let law = format!("{} {}", spec.object, spec.law);
    let reached: BTreeSet<&str> = rows
        .iter()
        .filter(|r| !r.to.starts_with(['=', '^', '!']))
        .flat_map(|r| r.to.split('|'))
        .collect();
    let left: BTreeSet<&str> = rows
        .iter()
        .flat_map(|r| r.named.iter().map(String::as_str))
        .collect();
    let terminal = |state: &str| spec.terminal.iter().any(|(s, _)| *s == state);
    let dead_ends: Vec<&str> = reached
        .into_iter()
        .filter(|s| !left.contains(s) && !terminal(s))
        .collect();
    for state in &dead_ends {
        out.dead_ends.insert(format!("{law} {state}"));
    }
    for state in &states {
        let base = implied(spec, state);
        for step in &steps {
            let meets =
                |(s, at): &(&str, &[&str])| *s != step.as_str() || at.contains(&state.as_str());
            if !spec.only.iter().all(meets) {
                continue;
            }
            let group: Vec<(&Row, F)> = rows
                .iter()
                .filter(|r| r.steps.contains(step))
                .filter_map(|r| {
                    let (_, from) = r.from.iter().find(|(s, _)| s == state)?;
                    Some((r, F::And(vec![from.clone(), r.when.clone()])))
                })
                .collect();
            let outcome = |r: &Row| {
                if r.to == "=" {
                    state.clone()
                } else {
                    r.to.clone()
                }
            };
            for (i, (a, fa)) in group.iter().enumerate() {
                for (b, fb) in &group[i + 1..] {
                    let both = F::And(vec![base.clone(), fa.clone(), fb.clone()]);
                    if outcome(a) != outcome(b) && !models(spec, &[&both], &both).is_empty() {
                        overlaps
                            .entry((a.letter.clone(), b.letter.clone()))
                            .or_default()
                            .insert(format!("{state} on {step}"));
                    }
                }
            }
            if !group.is_empty() {
                let conds: Vec<&F> = group.iter().map(|(_, f)| f).collect();
                let mut all = conds.clone();
                all.push(&base);
                let rest = F::And(vec![
                    base.clone(),
                    F::Not(Box::new(F::Or(conds.into_iter().cloned().collect()))),
                ]);
                let left = models(spec, &all, &rest);
                if !left.is_empty() {
                    let letters: Vec<String> = group
                        .iter()
                        .map(|(r, _)| format!("({})", r.letter))
                        .collect();
                    let possible = models(spec, &all, &base);
                    gaps.entry((
                        step.to_string(),
                        letters.join(""),
                        describe(&possible, &left),
                    ))
                    .or_default()
                    .insert(state.clone());
                }
            } else if let Some((_, premise)) = spec.verbs.iter().find(|(v, _)| v == step) {
                // A state no row leaves is a dead end already, and one no object stands in or
                // one the law declares final meets no verb.
                let stands = !terminal(state)
                    && !dead_ends.contains(&state.as_str())
                    && !spec.absent.contains(&state.as_str());
                let premise = if premise.is_empty() {
                    F::True
                } else {
                    atoms(premise)
                };
                let both = F::And(vec![base.clone(), premise]);
                let met = !models(spec, &[&both], &both).is_empty();
                if stands && met && in_scope(spec, rows, step, state) {
                    silent
                        .entry(step.to_string())
                        .or_default()
                        .insert(state.clone());
                }
            }
        }
    }
    for ((a, b), at) in overlaps {
        let at: Vec<String> = at.into_iter().collect();
        out.overlaps
            .insert(format!("{law} ({a})/({b}): {}", at.join(", ")));
    }
    for ((step, letters, left), at) in gaps {
        let at: Vec<String> = at.into_iter().collect();
        out.gaps.insert(format!(
            "{law} {step} at {} under {letters}: no row when {left}",
            at.join(", ")
        ));
    }
    for (step, at) in silent {
        let at: Vec<String> = at.into_iter().collect();
        out.gaps
            .insert(format!("{law} {step} at {}: no row", at.join(", ")));
    }
}

/// A pointer step reaches the kinds and targets its own rows name; any other verb reaches every
/// state the table holds an object in.
fn in_scope(spec: &Spec, rows: &[Row], step: &str, state: &str) -> bool {
    if !spec.states.is_empty() {
        return true;
    }
    let (kind, target) = state.split_once('/').unwrap();
    let named: Vec<&(String, String)> = rows
        .iter()
        .filter(|r| r.steps.iter().any(|s| s == step))
        .flat_map(|r| &r.pairs)
        .collect();
    named.iter().any(|(k, _)| k == kind) && named.iter().any(|(_, t)| t == target)
}

fn compare(what: &str, found: &BTreeSet<String>, expected: &[(&str, &str)]) {
    let listed: BTreeSet<String> = expected.iter().map(|(k, _)| k.to_string()).collect();
    assert_eq!(
        listed.len(),
        expected.len(),
        "{what}: an expected finding listed twice"
    );
    let new: Vec<&String> = found.difference(&listed).collect();
    let gone: Vec<&String> = listed.difference(found).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "{what}: findings not listed in tables/expected.rs:\n{}\nlisted findings no longer found:\n{}",
        new.iter().map(|s| format!("  {s:?}")).collect::<Vec<_>>().join("\n"),
        gone.iter().map(|s| format!("  {s:?}")).collect::<Vec<_>>().join("\n"),
    );
}

#[test]
fn no_two_live_rows_overlap_beyond_the_listed_ones() {
    compare("overlap", &findings().overlaps, expected::OVERLAPS);
}

#[test]
fn every_state_and_step_has_a_row_beyond_the_listed_gaps() {
    compare("gap", &findings().gaps, expected::GAPS);
}

#[test]
fn every_state_reached_is_left_or_final_beyond_the_listed_ones() {
    compare("dead end", &findings().dead_ends, expected::DEAD_ENDS);
}

#[test]
fn every_condition_is_written_in_the_vocabulary_beyond_the_listed_ones() {
    compare("vocabulary", &findings().vocabulary, expected::VOCABULARY);
}

/// The check finds what it claims on a table written to hold one of each finding, and skips a
/// struck row.
#[test]
fn a_planted_overlap_gap_and_dead_end_are_found_and_a_struck_row_is_not() {
    let spec = &SPECS[0];
    let table: Vec<Vec<String>> = [
        "| (a) | struck | `squash` | the default branch held it | erased | |",
        "| (b) | struck | `squash` | the comparison point holds it struck | struck still | |",
        "| (c) | active | `squash` | the base holds it | prose | |",
        "| (d) | ~~struck~~ | ~~`squash`~~ | | ~~deleted~~ | |",
    ]
    .iter()
    .map(|line| cells(line))
    .filter(|cells| !struck(cells))
    .collect();
    let mut out = Findings::default();
    let rows = parse_rows(spec, &table, &mut out.vocabulary);
    assert_eq!(rows.len(), 3);
    analyse(spec, &rows, &mut out);
    assert_eq!(
        out.overlaps,
        BTreeSet::from(["law sh08cg85f (a)/(b): struck on squash".to_string()])
    );
    assert!(
        out.gaps.contains(
            "law sh08cg85f squash at struck under (a)(b): no row when default_held=false & point=absent|active|draft"
        ),
        "{:?}",
        out.gaps
    );
    assert!(
        out.gaps
            .contains("law sh08cg85f squash at draft, provisional: no row"),
        "{:?}",
        out.gaps
    );
    assert_eq!(
        out.dead_ends,
        BTreeSet::from(["law sh08cg85f prose".to_string()])
    );
    assert_eq!(out.vocabulary.len(), 1, "{:?}", out.vocabulary);
}

/// The parser reads what the tables mean: a cell outside the vocabulary fails, and a condition
/// parses to the predicate its words name.
#[test]
fn a_condition_parses_with_comma_joints_looser_than_bare_ones() {
    let spec = &SPECS[1];
    let mut seen = BTreeSet::new();
    let f = parse_when(
        "the first-parent history of the default branch held it active in no commit up to the comparison point, and its law is struck or no active compound hangs under it",
        "t",
        &mut seen,
    );
    for env in models(spec, &[&f], &F::True) {
        let held = env["history_active"] == "false"
            && (env["law"] == "struck" || env["compound"] == "false");
        assert_eq!(eval(&f, &env), held, "{env:?}");
    }
    let f = parse_when("the base holds it", "t", &mut seen);
    assert!(matches!(f, F::And(_)));
    assert_eq!(seen.len(), 1, "a variant is a vocabulary finding");
    parse_when("a person feels like it", "t", &mut seen);
    assert_eq!(
        seen.len(),
        2,
        "an unknown condition is a vocabulary finding"
    );
}
