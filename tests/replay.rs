//! Every trace of spec/traces through the silcrow binary, a few at a time, then the coverage: each
//! step kind with each answer the spec gives it must appear in some trace.
#[path = "replay/itf.rs"]
mod itf;
#[path = "replay/world.rs"]
mod world;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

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
    ("accept", true, "removed"),
    ("accept", false, "cited"),
    ("declare", false, "frozen"),
    ("schemeRemint", true, "valid"),
    ("schemeRemint", true, "same"),
    ("squash", true, "valid"),
    ("squash", true, "same"),
    ("squash", false, "dangling"),
    ("check", true, "valid"),
    ("check", false, "hash"),
    ("check", false, "unresolved"),
    ("check", false, "struck"),
    ("merge", true, "valid"),
    ("merge", false, "collision"),
];

#[test]
fn traces() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("spec/traces");
    let mut traces: Vec<(String, Vec<itf::State>)> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.to_string_lossy().ends_with(".itf.json"))
        .map(|p| {
            let name = p
                .file_name()
                .unwrap()
                .to_string_lossy()
                .trim_end_matches(".itf.json")
                .to_owned();
            let v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&p).expect("read")).expect("json");
            (name, itf::states(&v))
        })
        .collect();
    traces.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(!traces.is_empty(), "no traces in {}", dir.display());

    let next = AtomicUsize::new(0);
    let seen = Mutex::new(BTreeSet::new());
    let failures = Mutex::new(vec![]);
    let workers = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .min(8);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some((name, states)) = traces.get(i) else {
                    break;
                };
                match world::World::new().and_then(|mut w| w.replay(states)) {
                    Ok(steps) => {
                        eprintln!("ok: {name}, {} steps", steps.len());
                        seen.lock().unwrap().extend(steps);
                    }
                    Err(e) => failures.lock().unwrap().push(format!("{name}: {e}")),
                }
            });
        }
    });
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} trace(s) failed:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
    let seen = seen.into_inner().unwrap();
    let missing: Vec<_> = COVERAGE
        .iter()
        .filter(|(k, d, w)| !seen.contains(&(k.to_string(), *d, w.to_string())))
        .collect();
    assert!(missing.is_empty(), "no trace covers: {missing:?}");
}
