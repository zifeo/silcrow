//! A run that reuses the store prints exactly what a run without it prints, whatever moved
//! since the store was written.

use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// What `silcrow` prints and how it exits, run with `env` set.
fn run(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> (String, Option<i32>) {
    let mut com = common::silcrow();
    com.current_dir(dir).args(args);
    com.env_remove("SILCROW_CACHE")
        .env_remove("SILCROW_CACHE_VERIFY");
    for (key, value) in env {
        com.env(key, value);
    }
    let out = com.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (text, out.status.code())
}

/// Runs `args` with the store, then with its answers derived again, then without a store, and
/// asserts all three print the same and exit alike.
fn same_as_fresh(dir: &Path, args: &[&str]) -> String {
    let cached = run(dir, args, &[]);
    let verified = run(dir, args, &[("SILCROW_CACHE_VERIFY", "1")]);
    let fresh = run(dir, args, &[("SILCROW_CACHE", "off")]);
    assert_eq!(cached, fresh, "{args:?} with the store");
    assert_eq!(verified, fresh, "{args:?} with every answer derived again");
    fresh.0
}

/// A Rust project whose two pins follow `fee` in another file, pinned and committed, with its
/// store written by a first `check`.
fn tree() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/fees.md",
        "# Fees\n\n**§ +fees A fee is computed from its amount.**\n\n- (+) A refund pays the fee back.\n\n- (+) A charge adds the fee.\n",
    );
    write(root, "src/lib.rs", "mod fee;\nmod refund;\nmod charge;\n");
    write(
        root,
        "src/fee.rs",
        "pub fn fee(amount: u32) -> u32 {\n    amount / 10\n}\n\npub fn cap(amount: u32) -> u32 {\n    amount.min(500)\n}\n",
    );
    write(
        root,
        "src/refund.rs",
        "use crate::fee::fee;\n\npub fn refund(amount: u32) -> u32 {\n    // § +fees.a\n    amount + fee(amount)\n}\n",
    );
    write(
        root,
        "src/charge.rs",
        "use crate::fee::fee;\n\npub fn charge(amount: u32) -> u32 {\n    // § +fees.b\n    amount - fee(amount)\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"], &[]);
    let (out, code) = run(root, &["fix", "--write"], &[]);
    assert_eq!(code, Some(0), "{out}");
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "init"]);
    let out = same_as_fresh(root, &["check"]);
    assert!(out.contains("Graph is closed"), "{out}");
    dir
}

fn store(root: &Path) -> std::path::PathBuf {
    root.join(".git/silcrow/cache")
}

/// Every entry file of the store, each named by its 64-digit key.
fn entry_files(root: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let mut dirs = vec![store(root)];
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.file_name().unwrap().len() == 64 {
                out.push(path);
            }
        }
    }
    out
}

#[test]
fn a_first_run_writes_the_store_under_the_git_directory_and_git_tracks_none_of_it() {
    let dir = tree();
    let root = dir.path();
    assert!(!entry_files(root).is_empty());
    let (status, _) = run(root, &["check"], &[]);
    assert!(status.contains("Graph is closed"));
    let out = std::process::Command::new("git")
        .args(["status", "--porcelain", "--ignored"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty());
}

#[test]
fn a_run_after_a_check_parses_only_the_file_that_changed() {
    let dir = tree();
    let root = dir.path();
    let trace = [("SILCROW_CACHE_TRACE", "1")];
    let (out, _) = run(root, &["check"], &trace);
    assert!(out.contains("silcrow cache: 0 file(s) parsed"), "{out}");
    let text = fs::read_to_string(root.join("src/fee.rs")).unwrap();
    write(root, "src/fee.rs", &text.replace("min(500)", "min(501)"));
    let (out, _) = run(root, &["check"], &trace);
    assert!(out.contains("Graph is closed"), "{out}");
    assert!(out.contains("silcrow cache: 1 file(s) parsed"), "{out}");
}

#[test]
fn a_run_after_a_check_parses_no_typescript_or_python_file() {
    let dir = tree();
    let root = dir.path();
    write(root, "src/a.ts", "export const cap = 500;\n");
    write(root, "src/b.py", "cap = 500\n");
    run(root, &["check"], &[]);
    let (out, _) = run(root, &["check"], &[("SILCROW_CACHE_TRACE", "1")]);
    assert!(out.contains("silcrow cache: 0 file(s) parsed"), "{out}");
}

#[test]
fn an_edit_that_keeps_the_size_and_the_time_of_a_file_moves_its_pins() {
    let dir = tree();
    let root = dir.path();
    let path = root.join("src/fee.rs");
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("amount / 10", "amount / 20")).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(before)
        .unwrap();
    let out = same_as_fresh(root, &["check"]);
    assert!(out.contains("changed since its pin"), "{out}");
}

#[test]
fn two_files_of_one_size_swapped_read_as_swapped() {
    let dir = tree();
    let root = dir.path();
    let (a, b) = (root.join("src/refund.rs"), root.join("src/charge.rs"));
    let (ta, tb) = (
        fs::read_to_string(&a).unwrap(),
        fs::read_to_string(&b).unwrap(),
    );
    assert_eq!(ta.len(), tb.len());
    fs::write(&a, &tb).unwrap();
    fs::write(&b, &ta).unwrap();
    same_as_fresh(root, &["check"]);
}

#[test]
fn a_callee_edited_under_an_unchanged_caller_moves_the_caller_pin() {
    let dir = tree();
    let root = dir.path();
    let text = fs::read_to_string(root.join("src/fee.rs")).unwrap();
    write(
        root,
        "src/fee.rs",
        &text.replace("amount / 10", "amount / 10 + 1"),
    );
    let out = same_as_fresh(root, &["check"]);
    assert!(out.contains("src/refund.rs:4"), "{out}");
    assert!(out.contains("src/charge.rs:4"), "{out}");
}

#[test]
fn a_follow_mark_added_to_a_caller_reads_as_a_fresh_run_reads_it() {
    let dir = tree();
    let root = dir.path();
    let text = fs::read_to_string(root.join("src/refund.rs")).unwrap();
    write(
        root,
        "src/refund.rs",
        &text.replace("    amount + fee", "    // silcrow:skip\n    amount + fee"),
    );
    same_as_fresh(root, &["check"]);
}

#[test]
fn a_block_that_moves_a_file_into_test_code_reads_as_a_fresh_run_reads_it() {
    let dir = tree();
    let root = dir.path();
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    write(
        root,
        "AGENTS.md",
        &agents.replace("<silcrow ", "<silcrow tests=\"src/fee.rs\" "),
    );
    same_as_fresh(root, &["check"]);
}

#[test]
fn a_file_gaining_its_first_marker_and_one_that_stops_parsing_read_as_fresh() {
    let dir = tree();
    let root = dir.path();
    let text = fs::read_to_string(root.join("src/fee.rs")).unwrap();
    write(
        root,
        "src/fee.rs",
        &text.replace(
            "    amount.min(500)",
            "    // § +fees.a\n    amount.min(500)",
        ),
    );
    same_as_fresh(root, &["check"]);
    write(
        root,
        "src/fee.rs",
        &text.replace("amount / 10", "amount / (10"),
    );
    let out = same_as_fresh(root, &["check"]);
    assert!(out.contains("cannot be hashed"), "{out}");
}

#[test]
fn a_corrupt_or_truncated_store_costs_time_only() {
    let dir = tree();
    let root = dir.path();
    let files = entry_files(root);
    for (i, file) in files.iter().enumerate() {
        let bytes = fs::read(file).unwrap();
        match i % 3 {
            0 => fs::write(file, &bytes[..bytes.len() / 2]).unwrap(),
            1 => fs::write(file, b"not an entry").unwrap(),
            _ => {
                let mut flipped = bytes.clone();
                let last = flipped.len() - 1;
                flipped[last] ^= 0xff;
                fs::write(file, flipped).unwrap();
            }
        }
    }
    let out = same_as_fresh(root, &["check"]);
    assert!(out.contains("Graph is closed"), "{out}");
    fs::remove_dir_all(store(root)).unwrap();
    let out = same_as_fresh(root, &["check"]);
    assert!(out.contains("Graph is closed"), "{out}");
}

#[test]
fn two_runs_at_once_each_print_what_a_fresh_run_prints() {
    let dir = tree();
    let root = dir.path();
    fs::remove_dir_all(store(root)).unwrap();
    let text = fs::read_to_string(root.join("src/fee.rs")).unwrap();
    write(
        root,
        "src/fee.rs",
        &text.replace("amount / 10", "amount / 30"),
    );
    let fresh = run(root, &["check"], &[("SILCROW_CACHE", "off")]);
    let runs: Vec<_> = (0..4)
        .map(|_| {
            let root = root.to_path_buf();
            std::thread::spawn(move || run(&root, &["check"], &[]))
        })
        .collect();
    for handle in runs {
        assert_eq!(handle.join().unwrap(), fresh);
    }
    same_as_fresh(root, &["check"]);
}

#[test]
fn a_rebase_that_moves_head_reads_as_a_fresh_run_reads_it() {
    let dir = tree();
    let root = dir.path();
    let text = fs::read_to_string(root.join("src/fee.rs")).unwrap();
    git(root, &["checkout", "-q", "-b", "side"]);
    write(
        root,
        "src/fee.rs",
        &text.replace("amount / 10", "amount / 40"),
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "side"]);
    same_as_fresh(root, &["check"]);
    git(root, &["checkout", "-q", "main"]);
    write(
        root,
        "src/charge.rs",
        &fs::read_to_string(root.join("src/charge.rs"))
            .unwrap()
            .replace("amount - fee", "amount.saturating_sub(fee"),
    );
    write(
        root,
        "src/charge.rs",
        &fs::read_to_string(root.join("src/charge.rs"))
            .unwrap()
            .replace("fee(amount)\n", "fee(amount))\n"),
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "main"]);
    git(root, &["checkout", "-q", "side"]);
    git(root, &["rebase", "-q", "main"]);
    same_as_fresh(root, &["check"]);
    same_as_fresh(root, &["diff", "main", "--md"]);
}

#[test]
fn a_draft_committed_after_a_check_reads_its_commit_as_a_fresh_run_reads_it() {
    let dir = tree();
    let root = dir.path();
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    write(
        root,
        "docs/decisions/fees.md",
        &format!("{note}\n**§? +audit Every charge is logged.**\n"),
    );
    let (out, code) = run(root, &["fix", "--write"], &[]);
    assert_eq!(code, Some(0), "{out}");
    let out = same_as_fresh(root, &["check", "--json"]);
    assert!(out.contains("(not committed)"), "{out}");
    // An age in seconds moves between the runs it compares.
    let date = "--date=2026-01-02T12:00:00Z";
    git(root, &["commit", "-q", "--no-verify", date, "-am", "draft"]);
    let out = same_as_fresh(root, &["check", "--json"]);
    assert!(out.contains("(since 2026-01-02, "), "{out}");
}

/// Fetching the rest of a shallow history moves no `HEAD` and dates each draft otherwise.
#[test]
fn a_draft_read_in_a_shallow_clone_reads_its_commit_once_the_history_is_whole() {
    let dir = tree();
    let root = dir.path();
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    let draft = format!("{note}\n**§? +audit Every charge is logged.**\n");
    write(root, "docs/decisions/fees.md", &draft);
    run(root, &["fix", "--write"], &[]);
    let commit = |day: &str| {
        let date = format!("--date=2026-01-{day}T12:00:00Z");
        git(root, &["commit", "-q", "--no-verify", &date, "-am", "c"]);
    };
    commit("02");
    write(root, "src/lib.rs", "mod charge;\nmod fee;\nmod refund;\n");
    commit("03");
    let clones = tempdir().unwrap();
    let url = format!("file://{}", root.display());
    let args = ["clone", "-q", "--template=", "--depth=1", &url, "clone"];
    git(clones.path(), &args);
    let clone = clones.path().join("clone");
    same_as_fresh(&clone, &["check", "--json"]);
    git(&clone, &["fetch", "-q", "--unshallow"]);
    let out = same_as_fresh(&clone, &["check", "--json"]);
    assert!(out.contains("(since 2026-01-02, "), "{out}");
}

#[test]
fn every_verb_that_reads_the_tree_prints_what_a_fresh_run_prints() {
    let dir = tree();
    let root = dir.path();
    let text = fs::read_to_string(root.join("src/fee.rs")).unwrap();
    write(
        root,
        "src/fee.rs",
        &text.replace("amount / 10", "amount / 50"),
    );
    for args in [
        &["check"][..],
        &["diff", "--md"],
        &["list", "--path", "src/fee.rs", "--json"],
        &["stats", "--json"],
        &["accept", "--drifted", "--dry-run"],
    ] {
        same_as_fresh(root, args);
    }
}

/// The `pre-commit` hook with every reused answer derived again and the index it writes from
/// the worktree compared with the one git writes: its output and whether it let the commit
/// through.
fn pre_commit(root: &Path) -> (String, Option<i32>) {
    let verified = run(
        root,
        &["hook", "pre-commit"],
        &[("SILCROW_CACHE_VERIFY", "1")],
    );
    assert!(
        !verified.0.contains("differs from the index git writes"),
        "{}",
        verified.0
    );
    verified
}

const FEE: &str = "src/fee.rs";

fn fee(root: &Path) -> String {
    fs::read_to_string(root.join(FEE)).unwrap()
}

#[test]
fn the_hook_checks_a_staged_file_edited_again_in_the_worktree_as_staged() {
    let dir = tree();
    let root = dir.path();
    let pinned = fee(root);
    write(root, FEE, &pinned.replace("amount / 10", "amount / 20"));
    git(root, &["add", FEE]);
    write(root, FEE, &pinned);
    let (out, code) = pre_commit(root);
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("changed since its pin"), "{out}");
    write(root, FEE, &pinned.replace("min(500)", "min(501)"));
    git(root, &["add", FEE]);
    write(root, FEE, &pinned.replace("amount / 10", "amount / 20"));
    let (out, code) = pre_commit(root);
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn the_hook_checks_a_staged_edit_that_kept_the_size_and_the_time_of_the_file() {
    let dir = tree();
    let root = dir.path();
    let pinned = fee(root);
    write(root, FEE, &pinned.replace("amount / 10", "amount / 20"));
    git(root, &["add", FEE]);
    let path = root.join(FEE);
    let staged_at = fs::metadata(&path).unwrap().modified().unwrap();
    fs::write(&path, &pinned).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(staged_at)
        .unwrap();
    let (out, code) = pre_commit(root);
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("changed since its pin"), "{out}");
}

#[test]
fn the_hook_checks_a_partially_staged_file_as_staged() {
    let dir = tree();
    let root = dir.path();
    let pinned = fee(root);
    write(root, FEE, &pinned.replace("min(500)", "min(501)"));
    git(root, &["add", FEE]);
    write(
        root,
        FEE,
        &pinned
            .replace("min(500)", "min(501)")
            .replace("amount / 10", "amount / 20"),
    );
    let (out, code) = pre_commit(root);
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn the_hook_checks_a_staged_deletion_the_worktree_still_holds() {
    let dir = tree();
    let root = dir.path();
    git(root, &["rm", "-q", "--cached", "src/charge.rs"]);
    let (out, code) = pre_commit(root);
    assert_ne!(code, Some(0), "{out}");
    assert!(root.join("src/charge.rs").exists());
}

#[test]
fn the_hook_checks_a_staged_new_file_the_worktree_no_longer_holds() {
    let dir = tree();
    let root = dir.path();
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    let id = &note.split("id=\"").nth(1).unwrap()[..9];
    write(
        root,
        "src/extra.rs",
        &format!("pub fn extra(x: u32) -> u32 {{\n    // § {id}.a@zzzzz\n    x * 3\n}}\n"),
    );
    git(root, &["add", "src/extra.rs"]);
    fs::remove_file(root.join("src/extra.rs")).unwrap();
    let (out, code) = pre_commit(root);
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("src/extra.rs"), "{out}");
}

/// Two sibling projects whose pins follow a function each, pinned and committed.
fn two_projects() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    for name in ["alpha", "beta"] {
        write(
            root,
            &format!("{name}/docs/decisions/rules.md"),
            &format!("# Rules\n\n**§ +{name}-rule The {name} total is computed once.**\n"),
        );
        write(
            root,
            &format!("{name}/src/lib.rs"),
            &format!("pub fn total(x: u32) -> u32 {{\n    // § +{name}-rule\n    helper(x) + 1\n}}\n\nfn helper(x: u32) -> u32 {{\n    x * 2\n}}\n"),
        );
        let (out, code) = run(&root.join(name), &["install", "--write"], &[]);
        assert_eq!(code, Some(0), "{out}");
    }
    let (out, code) = run(root, &["fix", "--all", "--write"], &[]);
    assert_eq!(code, Some(0), "{out}");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "init"]);
    dir
}

#[test]
fn projects_that_both_fail_report_in_project_order_on_every_run() {
    let dir = two_projects();
    let root = dir.path();
    for name in ["alpha", "beta"] {
        let path = root.join(name).join("src/lib.rs");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.replace("x * 2", "x * (2")).unwrap();
    }
    for args in [&["fix", "--all"][..], &["check", "--all"]] {
        let first = run(root, args, &[]);
        assert_ne!(first.1, Some(0), "{}", first.0);
        let (alpha, beta) = (
            first.0.find("[alpha]").unwrap(),
            first.0.find("[beta]").unwrap(),
        );
        assert!(alpha < beta, "{}", first.0);
        for _ in 0..5 {
            assert_eq!(run(root, args, &[]), first, "{args:?}");
        }
    }
    git(root, &["add", "."]);
    let first = pre_commit(root);
    assert_ne!(first.1, Some(0), "{}", first.0);
    for _ in 0..5 {
        assert_eq!(pre_commit(root), first);
    }
}
