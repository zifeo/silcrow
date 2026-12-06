//! Standard output, held per thread while one project of several runs beside the others, so
//! each project's lines print together and in project order.

use std::cell::RefCell;
use std::fmt::Arguments;
use std::io::Write;

thread_local! {
    static HELD: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// Writes `args` and a newline to standard output, or to what this thread holds.
pub fn line(args: Arguments<'_>) {
    let held = HELD.with(|held| {
        let mut held = held.borrow_mut();
        let buffer = held.as_mut()?;
        let _ = writeln!(buffer, "{args}");
        Some(())
    });
    if held.is_none() {
        println!("{args}");
    }
}

/// Runs `f` with this thread's standard output held, and returns what it wrote. A hold inside
/// another gives the outer one back when it returns.
pub fn held<T>(f: impl FnOnce() -> T) -> (T, Vec<u8>) {
    let outer = HELD.with(|held| held.borrow_mut().replace(Vec::new()));
    let value = f();
    let written = HELD
        .with(|held| std::mem::replace(&mut *held.borrow_mut(), outer))
        .unwrap_or_default();
    (value, written)
}

/// Writes what a thread held to standard output, or to the hold around it.
pub fn release(written: &[u8]) {
    let kept = HELD.with(|held| {
        let mut held = held.borrow_mut();
        held.as_mut()
            .map(|buffer| buffer.extend_from_slice(written))
    });
    if kept.is_some() {
        return;
    }
    let mut stdout = std::io::stdout().lock();
    if let Err(e) = stdout.write_all(written) {
        // The words `println!` panics with, which a closed pipe exits quietly on.
        panic!("failed printing to stdout: {e}");
    }
}

/// `println!` through `out::line`.
#[macro_export]
macro_rules! say {
    () => {
        $crate::out::line(format_args!(""))
    };
    ($($arg:tt)*) => {
        $crate::out::line(format_args!($($arg)*))
    };
}

/// A write step as a run prints it: a dry run says it would take it, after any project tag.
pub fn step(dry_run: bool, line: &str) -> String {
    // § z50y8eyxx.h@4he9k
    if !dry_run {
        return line.to_string();
    }
    match line
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
    {
        Some((tag, rest)) => format!("[{tag}] would {rest}"),
        None => format!("would {line}"),
    }
}
