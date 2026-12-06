//! Every trace of spec/traces through the silcrow binary, one test per trace so the runner spreads
//! them, then the coverage: each step kind with each answer the spec gives it must appear in some
//! trace.
#[path = "replay/itf.rs"]
mod itf;
#[path = "replay/world.rs"]
mod world;

use std::collections::BTreeSet;
use std::path::PathBuf;

/// (kind, done, why) the traces must cover together.
const COVERAGE: &[(&str, bool, &str)] = &[
    ("init", true, ""),
    ("declare", true, ""),
    ("addClause", true, ""),
    ("strike", true, ""),
    ("unstrike", true, ""),
    ("remove", true, ""),
    ("editLaw", true, ""),
    ("addPointer", true, ""),
    ("removePointer", true, ""),
    ("rebranch", true, ""),
    ("accept", true, "alias"),
    ("accept", true, "remint"),
    ("accept", true, "same"),
    ("accept", true, "unmarked"),
    ("compress", true, "removed"),
    ("compress", true, "tomb"),
    ("compress", false, "unpublished"),
    ("compress", false, "cited"),
    ("declare", false, "frozen"),
    ("schemeRemint", true, "valid"),
    ("schemeRemint", true, "same"),
    ("accept", false, "struckAtBase"),
    ("accept", false, "frozen"),
    ("accept", false, "struckMoved"),
    ("schemeRemint", false, "struckMoved"),
    ("acceptMany", false, "struckMoved"),
    ("acceptMany", true, "unmarked"),
    ("acceptMany", false, "alone"),
    ("compare", true, "valid"),
    ("compare", false, "revived"),
    ("compare", false, "struckText"),
    ("compare", false, "burned"),
    ("compare", false, "dropped"),
    ("schemeRemint", false, "struckAtBase"),
    ("schemeRemint", false, "frozen"),
    ("squash", true, "valid"),
    ("squash", true, "same"),
    ("squash", false, "dangling"),
    ("check", true, "valid"),
    ("check", false, "hash"),
    ("check", false, "unresolved"),
    ("check", false, "struck"),
    ("merge", true, "valid"),
    ("merge", false, "collision"),
    ("declare", false, "burned"),
    ("declare", false, "duplicate"),
    ("declare", false, "aliasTaken"),
    ("addClause", false, "burned"),
    ("accept", false, "duplicate"),
    ("accept", false, "aliasTaken"),
    ("schemeRemint", false, "duplicate"),
    ("schemeRemint", false, "aliasTaken"),
    ("compress", false, "active"),
    ("compress", false, "tombAlready"),
    ("compress", false, "lawStruck"),
    ("check", false, "orphan"),
];

fn traces_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("spec/traces")
}

fn states(name: &str) -> Vec<itf::State> {
    let path = traces_dir().join(format!("{name}.itf.json"));
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let v: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    itf::states(&v)
}

fn replay(name: &str) {
    let states = states(name);
    match world::World::new().and_then(|mut w| w.replay(&states)) {
        Ok(steps) => eprintln!("ok: {name}, {} steps", steps.len()),
        Err(e) => panic!("{name}: {e}"),
    }
}

macro_rules! traces {
    ($($test:ident => $name:literal),+ $(,)?) => {
        const TRACES: &[&str] = &[$($name),+];
        $(
            #[test]
            fn $test() {
                replay($name);
            }
        )+
    };
}

traces! {
    accept_clause => "acceptClauseTest",
    accept_remint => "acceptRemintTest",
    alias_chain => "aliasChainTest",
    alias_taken => "aliasTakenTest",
    born_squash => "bornSquashTest",
    accept_many => "acceptManyTest",
    burned_fix => "burnedFixTest",
    burned_letter => "burnedLetterTest",
    collision => "collisionTest",
    compound => "compoundTest",
    compress_parent => "compressParentTest",
    compress_on_main => "compressOnMainTest",
    compress_refusals => "compressRefusalsTest",
    dangling => "danglingTest",
    deleted => "deletedTest",
    dropped_letter => "droppedLetterTest",
    duplicate => "duplicateTest",
    erased_in_review => "erasedInReviewTest",
    held_on_main => "heldOnMainTest",
    orphan_compound => "orphanCompoundTest",
    orphan_compound_branch => "orphanCompoundBranchTest",
    own_history => "ownHistoryTest",
    random_1 => "random-1",
    random_2 => "random-2",
    random_3 => "random-3",
    random_4 => "random-4",
    random_5 => "random-5",
    random_6 => "random-6",
    random_7 => "random-7",
    random_8 => "random-8",
    random_9 => "random-9",
    random_10 => "random-10",
    random_11 => "random-11",
    random_12 => "random-12",
    random_13 => "random-13",
    random_14 => "random-14",
    random_15 => "random-15",
    random_16 => "random-16",
    remint_alias => "remintAliasTest",
    remint_back => "remintBackTest",
    remint_frozen => "remintFrozenTest",
    remint_reword => "remintRewordTest",
    remint_swap => "remintSwapTest",
    remint => "remintTest",
    remove => "removeTest",
    squash_after_merge => "squashAfterMergeTest",
    squash_alias => "squashAliasTest",
    squash_on_main => "squashOnMainTest",
    squash_retired => "squashRetiredTest",
    strike_join => "strikeJoinTest",
    struck_at_base => "struckAtBaseTest",
    struck_moved => "struckMovedTest",
    tomb_erased => "tombErasedTest",
    tombstone => "tombstoneTest",
    unresolved => "unresolvedTest",
}

#[test]
fn every_trace_has_its_test() {
    let mut found: Vec<String> = std::fs::read_dir(traces_dir())
        .unwrap_or_else(|e| panic!("{}: {e}", traces_dir().display()))
        .map(|e| {
            e.expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter_map(|name| name.strip_suffix(".itf.json").map(str::to_owned))
        .collect();
    found.sort();
    let mut listed: Vec<&str> = TRACES.to_vec();
    listed.sort();
    assert_eq!(found, listed);
}

/// A trace's test passes only when the binary answers each step as the model does, so the steps
/// the traces record are the steps the binary was seen to take.
#[test]
fn the_traces_cover_every_step_kind_and_answer() {
    let mut seen = BTreeSet::new();
    for name in TRACES {
        let states = states(name);
        assert!(!states.is_empty(), "{name} holds no state");
        seen.insert(("init".to_string(), true, String::new()));
        for state in &states[1..] {
            let step = &state.last;
            seen.insert((step.kind.clone(), step.done, step.why.clone()));
        }
    }
    let missing: Vec<_> = COVERAGE
        .iter()
        .filter(|(k, d, w)| !seen.contains(&(k.to_string(), *d, w.to_string())))
        .collect();
    assert!(missing.is_empty(), "no trace covers: {missing:?}");
}
