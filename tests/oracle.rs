//! The relation oracles of the model of context (docs/decisions/model/context.md): seeded worlds,
//! built through the binary, each checked by pairs of runs that must agree because they differ
//! only in what the model hides. `oracle_fast` runs the fixed seeds of `oracle/seeds.txt` in
//! plain `cargo test`; `oracle_deep` runs `SILCROW_ORACLE_CASES` worlds from
//! `SILCROW_ORACLE_SEED` under `SILCROW_ORACLE=deep`. A failure the code still has is listed in
//! `oracle/expected.rs`, each one with its seed, so the suite stays green only through that list.
#[path = "matrix/repo.rs"]
#[allow(dead_code)]
mod repo;

#[path = "oracle/axes.rs"]
mod axes;
#[path = "oracle/build.rs"]
mod build;
#[allow(dead_code)]
mod common;
#[path = "oracle/delta.rs"]
mod delta;
#[path = "oracle/expected.rs"]
mod expected;
#[path = "oracle/laws.rs"]
mod laws;
#[path = "oracle/obs.rs"]
mod obs;
#[path = "oracle/relations.rs"]
mod relations;
#[path = "oracle/spec.rs"]
mod spec;

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};

use relations::{Check, Failure, Scene, Unit};
use spec::{Bounds, WorldSpec};

/// How many simplifications a deep failure gets before its smallest world is reported.
const MAX_SHRINK: usize = 24;

fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn runner(seed: u64) -> TestRunner {
    let mut bytes = [0u8; 32];
    let mut s = seed;
    for chunk in bytes.chunks_mut(8) {
        s = splitmix(s);
        chunk.copy_from_slice(&s.to_le_bytes());
    }
    TestRunner::new_with_rng(
        Config {
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::from_seed(RngAlgorithm::ChaCha, &bytes),
    )
}

fn tree(seed: u64, b: Bounds) -> impl ValueTree<Value = WorldSpec> {
    spec::world(b).new_tree(&mut runner(seed)).unwrap()
}

/// A built world with its snapshot and what the checks read of it.
struct Built {
    world: build::World,
    tpl: repo::Template,
    facts: delta::Facts,
}

impl Built {
    fn new(spec: &WorldSpec) -> Built {
        let world = build::build(spec);
        let tpl = repo::Template::snapshot(&world.repo);
        let facts = delta::Facts::of(&world);
        Built { world, tpl, facts }
    }

    fn scene(&self) -> Scene<'_> {
        Scene {
            world: &self.world,
            tpl: &self.tpl,
            facts: &self.facts,
        }
    }
}

/// What one check of a world found: the check, `None` for the invariants of the build.
type Found = Vec<(Option<Check>, Failure)>;

/// Runs `unit` on `b`: the first of its checks that applies, tried in an order the seed rotates.
/// `None` when none applies.
fn run_unit(seed: u64, b: &Built, units: &[Unit], u: usize) -> Option<Found> {
    let unit = &units[u];
    let n = unit.checks.len();
    let start = (splitmix(seed ^ u as u64) % n as u64) as usize;
    let trace = std::env::var_os("SILCROW_ORACLE_TRACE").is_some();
    for k in 0..n {
        let c = &unit.checks[(start + k) % n];
        let t = Instant::now();
        let r = relations::run_check(&b.scene(), c);
        if trace {
            eprintln!(
                "seed {seed}: {c:?} {} in {:.1}s",
                if r.is_some() { "ran" } else { "skipped" },
                t.elapsed().as_secs_f64()
            );
        }
        if let Some(fs) = r {
            return Some(fs.into_iter().map(|f| (Some(c.clone()), f)).collect());
        }
    }
    None
}

/// Builds the world of `seed` and runs `picked` on it.
fn run_world(
    seed: u64,
    spec: &WorldSpec,
    units: &[Unit],
    picked: &[usize],
) -> (Built, Found, Vec<usize>) {
    let t = Instant::now();
    let b = Built::new(spec);
    let mut found: Found = relations::invariants(&b.world)
        .into_iter()
        .map(|f| (None, f))
        .collect();
    if std::env::var_os("SILCROW_ORACLE_TRACE").is_some() {
        eprintln!("seed {seed}: built in {:.1}s", t.elapsed().as_secs_f64());
    }
    let mut reached = Vec::new();
    for &u in picked {
        if let Some(f) = run_unit(seed, &b, units, u) {
            reached.push(u);
            found.extend(f);
        }
    }
    (b, found, reached)
}

/// Whether the world `spec` still fails `check` with the key `key`.
fn still_fails(spec: &WorldSpec, check: Option<&Check>, key: &str) -> bool {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let b = Built::new(spec);
        match check {
            None => relations::invariants(&b.world)
                .iter()
                .any(|x| x.key() == key),
            Some(c) => relations::run_check(&b.scene(), c)
                .is_some_and(|fs| fs.iter().any(|x| x.key() == key)),
        }
    }));
    r.unwrap_or(false)
}

/// The smallest world proptest's shrinking reaches that still fails with the key `key`.
fn shrink(seed: u64, b: Bounds, check: Option<&Check>, key: &str) -> WorldSpec {
    let mut t = tree(seed, b);
    let mut best = t.current();
    if !t.simplify() {
        return best;
    }
    for _ in 0..MAX_SHRINK {
        let c = t.current();
        if still_fails(&c, check, key) {
            best = c;
            if !t.simplify() {
                break;
            }
        } else if !t.complicate() {
            break;
        }
    }
    best
}

fn script(seed: u64, spec: &WorldSpec, f: &Failure) -> String {
    let w = build::build(spec);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/oracle");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{seed}.sh"));
    let mut extra = vec![format!("# {}: {}", f.relation, f.probe)];
    extra.extend(f.repro.iter().cloned());
    if f.repro.is_empty() {
        extra.push(format!("silcrow {}", f.probe));
    }
    std::fs::write(&path, w.to_shell(&extra)).unwrap();
    path.display().to_string()
}

fn report(seed: u64, f: &Failure, spec: Option<&WorldSpec>, script: Option<&str>) -> String {
    let row = axes::AXES
        .iter()
        .find(|a| a.address == f.address)
        .map_or(String::new(), |a| format!(" ({})", a.input));
    let mut laws = vec![laws::law_text(f.address)];
    laws.extend(f.laws.iter().map(|l| laws::law_text(l)));
    let mut out = format!(
        "{}, row {} {}{row}: {}\n  probe: silcrow {}\n  laws:\n    {}\n  cause category: {}\n  seed: {seed}\n  replay: SILCROW_ORACLE=deep SILCROW_ORACLE_CASES=1 SILCROW_ORACLE_SEED={seed} cargo test --test oracle -- oracle_deep\n",
        f.relation,
        f.row,
        f.address,
        f.value,
        f.probe,
        laws.join("\n    "),
        f.category,
    );
    if let Some(p) = script {
        out.push_str(&format!("  script: {p}\n"));
    }
    if let Some(s) = spec {
        out.push_str(&format!("  shrunk world: {s:?}\n"));
    }
    out.push_str(&format!(
        "  differs:\n    {}\n",
        f.detail.lines().take(16).collect::<Vec<_>>().join("\n    ")
    ));
    out
}

fn fast_seeds() -> Vec<u64> {
    include_str!("oracle/seeds.txt")
        .lines()
        .filter_map(|l| l.split('#').next())
        .filter_map(|l| l.trim().parse().ok())
        .collect()
}

#[test]
fn oracle_fast() {
    let started = Instant::now();
    let units = relations::units();
    let seeds = fast_seeds();
    assert!(!seeds.is_empty(), "oracle/seeds.txt lists no seed");
    let n = seeds.len();
    let cases: Vec<(usize, u64)> = seeds.iter().copied().enumerate().collect();
    // Phase one: each world runs the units whose index falls to it.
    let results = repo::parallel(cases, |(i, seed)| {
        let spec = tree(seed, spec::FAST).current();
        let picked: Vec<usize> = (0..units.len()).filter(|u| u % n == i).collect();
        let t = Instant::now();
        let (b, found, reached) = run_world(seed, &spec, &units, &picked);
        if std::env::var_os("SILCROW_ORACLE_TRACE").is_some() {
            eprintln!(
                "seed {seed}: {:.1}s, units {picked:?}, reached {reached:?}",
                t.elapsed().as_secs_f64()
            );
        }
        (seed, b, found, reached)
    });
    let mut built = Vec::new();
    let mut seen: BTreeMap<(u64, String), Failure> = BTreeMap::new();
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    let mut problems = Vec::new();
    for (i, r) in results.into_iter().enumerate() {
        match r {
            Ok((seed, b, found, got)) => {
                reached.extend(got);
                for (_, f) in found {
                    seen.entry((seed, f.key())).or_insert(f);
                }
                built.push((seed, b));
            }
            Err(e) => problems.push(format!(
                "the world of seed {} broke the harness: {e}",
                seeds[i]
            )),
        }
    }
    // Phase two: a unit its world could not apply runs on the first other world it applies to.
    let platform: &[&str] = if cfg!(target_os = "macos") {
        // APFS refuses a file name that is not UTF-8 (EILSEQ), so row 36 is reached on Linux.
        &["MR1 row 36"]
    } else {
        &[]
    };
    let missing: Vec<usize> = (0..units.len())
        .filter(|u| !reached.contains(u) && !platform.contains(&units[*u].name.as_str()))
        .collect();
    let second = repo::parallel(missing.clone(), |u| {
        built
            .iter()
            .find_map(|(seed, b)| run_unit(*seed, b, &units, u).map(|f| (*seed, f)))
    });
    for (u, r) in missing.iter().zip(second) {
        match r {
            Ok(Some((seed, found))) => {
                reached.insert(*u);
                for (_, f) in found {
                    seen.entry((seed, f.key())).or_insert(f);
                }
            }
            Ok(None) => problems.push(format!(
                "no fast seed reaches the unit `{}`: add a seed to oracle/seeds.txt that does",
                units[*u].name
            )),
            Err(e) => problems.push(format!(
                "the unit `{}` broke the harness: {e}",
                units[*u].name
            )),
        }
    }
    let expected: BTreeMap<(u64, String), &expected::Expected> = expected::EXPECTED
        .iter()
        .filter(|e| seeds.contains(&e.seed))
        .map(|e| ((e.seed, e.key.to_string()), e))
        .collect();
    for ((seed, key), f) in &seen {
        if !expected.contains_key(&(*seed, key.clone())) {
            problems.push(format!(
                "unexpected failure:\n{}",
                report(*seed, f, None, None)
            ));
        }
    }
    for ((seed, key), e) in &expected {
        if !seen.contains_key(&(*seed, key.clone())) {
            problems.push(format!(
                "expected failure no longer fails, remove it from oracle/expected.rs: seed {seed}, {key} (breaks {})",
                e.law
            ));
        }
    }
    eprintln!(
        "oracle_fast: {n} worlds, {} of {} units reached, {:?} not reachable on this platform, {} listed failures, {:.1}s",
        reached.len(),
        units.len(),
        platform,
        seen.len(),
        started.elapsed().as_secs_f64()
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn required(var: &str) -> u64 {
    let v = std::env::var(var).unwrap_or_else(|_| {
        panic!("SILCROW_ORACLE=deep needs {var}: set SILCROW_ORACLE_CASES and SILCROW_ORACLE_SEED")
    });
    v.parse()
        .unwrap_or_else(|_| panic!("{var}={v} is not a non-negative integer"))
}

#[test]
fn oracle_deep() {
    if std::env::var("SILCROW_ORACLE").as_deref() != Ok("deep") {
        eprintln!("oracle_deep runs under SILCROW_ORACLE=deep only");
        return;
    }
    let started = Instant::now();
    let cases = required("SILCROW_ORACLE_CASES") as usize;
    let base = required("SILCROW_ORACLE_SEED");
    let mut seeds = vec![base];
    while seeds.len() < cases {
        seeds.push(splitmix(*seeds.last().unwrap()));
    }
    let units = relations::units();
    let results = repo::parallel(seeds.clone(), |seed| {
        let spec = tree(seed, spec::DEEP).current();
        let mut picked: Vec<usize> = spec
            .picks
            .iter()
            .map(|p| *p as usize % units.len())
            .collect();
        picked.sort();
        picked.dedup();
        let (_, found, reached) = run_world(seed, &spec, &units, &picked);
        (seed, found, reached)
    });
    let ran = Instant::now();
    let mut first: BTreeMap<String, (u64, Option<Check>, Failure, usize)> = BTreeMap::new();
    let mut reached: BTreeMap<String, usize> = BTreeMap::new();
    let mut broken = Vec::new();
    for (i, r) in results.into_iter().enumerate() {
        match r {
            Ok((seed, found, got)) => {
                for u in got {
                    *reached.entry(units[u].name.clone()).or_default() += 1;
                }
                for (c, f) in found {
                    first.entry(f.cause()).or_insert((seed, c, f, 0)).3 += 1;
                }
            }
            Err(e) => broken.push(format!(
                "seed {}: {}",
                seeds[i],
                e.lines().next().unwrap_or("")
            )),
        }
    }
    let known: BTreeSet<&str> = expected::EXPECTED.iter().map(|e| e.key).collect();
    let distinct: Vec<(String, u64, Option<Check>, Failure, usize)> = first
        .into_iter()
        .map(|(cause, (seed, c, f, n))| (cause, seed, c, f, n))
        .collect();
    // A listed failure is already reduced in expected.rs; one shrink per new key is enough.
    let mut to_shrink: BTreeMap<String, (u64, Option<Check>, Failure)> = BTreeMap::new();
    for (_, seed, c, f, _) in &distinct {
        if !known.contains(f.key().as_str()) {
            to_shrink
                .entry(f.key())
                .or_insert((*seed, c.clone(), f.clone()));
        }
    }
    let keys: Vec<String> = to_shrink.keys().cloned().collect();
    let shrunk: BTreeMap<String, (WorldSpec, String)> = keys
        .iter()
        .cloned()
        .zip(repo::parallel(
            to_shrink.into_values().collect(),
            |(seed, c, f)| {
                let small = shrink(seed, spec::DEEP, c.as_ref(), &f.key());
                let path = script(seed, &small, &f);
                (small, path)
            },
        ))
        .filter_map(|(k, r)| r.ok().map(|v| (k, v)))
        .collect();
    let shrink_done = Instant::now();
    let mut out = String::new();
    let mut unexpected = 0;
    for (cause, seed, _, f, n) in &distinct {
        let (small, path) = match shrunk.get(&f.key()) {
            Some((small, path)) => (Some(small.clone()), Some(path.clone())),
            None => (None, None),
        };
        let listed = known.contains(f.key().as_str());
        if !listed {
            unexpected += 1;
        }
        out.push_str(&format!(
            "### {cause}\n{n} worlds, {}\n{}\n",
            if listed {
                "listed in expected.rs"
            } else {
                "NOT LISTED"
            },
            report(*seed, f, small.as_ref(), path.as_deref())
        ));
    }
    let summary = format!(
        "oracle_deep: {cases} worlds from seed {base}, {} distinct failures ({unexpected} not listed), {} harness breaks, run {:.0}s, shrink {:.0}s\nunits reached: {reached:?}\nbreaks: {broken:#?}\n",
        distinct.len(),
        broken.len(),
        ran.duration_since(started).as_secs_f64(),
        shrink_done.duration_since(ran).as_secs_f64()
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/oracle");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join(format!("deep-{base}.md")),
        format!("{summary}\n{out}"),
    )
    .unwrap();
    eprintln!("{summary}");
    assert!(
        unexpected == 0 && broken.is_empty(),
        "{unexpected} failure(s) not in oracle/expected.rs; the report is target/oracle/deep-{base}.md"
    );
}
