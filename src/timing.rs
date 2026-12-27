//! Where the time of a run went, printed on stderr when `SILCROW_TIMINGS` is set, so a slow run
//! can be reported from a repository nobody else can read: it names phases and git subcommands,
//! never a path or an id.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

static START: LazyLock<Option<Instant>> =
    LazyLock::new(|| std::env::var_os("SILCROW_TIMINGS").map(|_| Instant::now()));
static PHASES: Mutex<Vec<(&str, Duration)>> = Mutex::new(Vec::new());
static GIT: Mutex<BTreeMap<String, (usize, Duration)>> = Mutex::new(BTreeMap::new());

/// Starts the clock of the run.
pub fn start() {
    LazyLock::force(&START);
}

// § d0ta3jafx.va@rptk1
/// `work`, its time counted under `name`. Phases of projects that run beside each other add up
/// to more than the run.
pub fn phase<T>(name: &'static str, work: impl FnOnce() -> T) -> T {
    if START.is_none() {
        return work();
    }
    let at = Instant::now();
    let out = work();
    let mut phases = PHASES.lock().expect("phases");
    match phases.iter_mut().find(|(known, _)| *known == name) {
        Some((_, total)) => *total += at.elapsed(),
        None => phases.push((name, at.elapsed())),
    }
    out
}

// § d0ta3jafx.va@x7qps
/// `work`, one git process, counted under its subcommand.
pub fn git<T>(args: &[&str], work: impl FnOnce() -> T) -> T {
    if START.is_none() {
        return work();
    }
    let at = Instant::now();
    let out = work();
    let verb = args.iter().find(|arg| !arg.starts_with('-'));
    let mut git = GIT.lock().expect("git processes");
    let row = git
        .entry(verb.copied().unwrap_or("git").to_string())
        .or_default();
    row.0 += 1;
    row.1 += at.elapsed();
    out
}

/// Prints what the run counted, once.
pub fn print() {
    static PRINTED: AtomicBool = AtomicBool::new(false);
    let Some(start) = *START else {
        return;
    };
    if PRINTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let ms = |time: Duration| time.as_millis();
    eprintln!("silcrow timings: {} ms in all", ms(start.elapsed()));
    for (name, time) in PHASES.lock().expect("phases").iter() {
        eprintln!("  {:>7} ms  {name}", ms(*time));
    }
    let git = GIT.lock().expect("git processes");
    let mut rows: Vec<_> = git.iter().collect();
    rows.sort_by_key(|(_, (_, time))| std::cmp::Reverse(*time));
    for (verb, (count, time)) in rows {
        eprintln!("  {:>7} ms  git {verb}, {count} process(es)", ms(*time));
    }
}
