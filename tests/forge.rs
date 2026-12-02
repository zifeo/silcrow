//! What a forge does to a branch on its way to the default branch, run with the hooks installed:
//! a squash that rewrites the message or keeps the title alone, a rebase, a cherry-pick, a
//! branch rebased onto a target that moved, a merge commit, and a scheme change landing through
//! a squash. The hashing scheme lives in the tree, so none of them leaves a phantom scheme step.

use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

fn run(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    common::silcrow()
        .env_remove("CI")
        .current_dir(dir)
        .args(args)
        .assert()
}

/// Git with the `silcrow` under test first on `PATH`, so the installed hooks run it.
fn git_cmd(dir: &Path) -> std::process::Command {
    let bin = Path::new(env!("CARGO_BIN_EXE_silcrow")).parent().unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(dir)
        .env("PATH", path)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null");
    for var in common::CI_VARS {
        cmd.env_remove(var);
    }
    cmd
}

/// Runs git through the installed hooks, failing the test when git fails or a hook reports an
/// error, and returns what it printed.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_cmd(dir).args(args).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "git {args:?}:\n{text}");
    assert!(!text.contains("ERR "), "git {args:?}:\n{text}");
    assert!(!text.contains("✗"), "git {args:?}:\n{text}");
    text
}

fn git_line(dir: &Path, args: &[&str]) -> String {
    git(dir, args).trim().to_string()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

/// `check` passes with no error, no warning and no step of a scheme change.
fn clean(dir: &Path) {
    let out = run(dir, &["check"]).success();
    let text = String::from_utf8_lossy(&out.get_output().stdout).into_owned();
    assert!(text.contains(" 0 error(s), 0 warning(s)."), "{text}");
    assert!(!text.contains("hashing scheme"), "{text}");
}

/// A project on `main`, installed with its hooks, one law with two clauses pinned, committed
/// through the hooks. Returns the directory and the id of the law.
fn project() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/retry.md",
        "# Retry\n\n**§ +retry The worker retries a failed job.**\n\n- (a) Retry for 30s.\n\n- (b) Never retry a refused job.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § +retry.a\n    wait(30);\n}\n\npub fn refuse() {\n    // § +retry.b\n    drop_job();\n}\n\npub fn other() -> u32 {\n    1\n}\n\nfn wait(_s: u32) {}\n\nfn drop_job() {}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "-m", "init"]);
    let note = read(root, "docs/decisions/retry.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    assert_eq!(common::recorded_scheme(root), Some(common::binary_scheme()));
    clean(root);
    (dir, id)
}

/// On a new branch `feature`, a change of clause (a) and of its code, accepted and committed
/// through the hooks.
fn feature(root: &Path, id: &str) {
    git(root, &["checkout", "-q", "-b", "feature"]);
    let note = read(root, "docs/decisions/retry.md");
    write(
        root,
        "docs/decisions/retry.md",
        &note.replace("Retry for 30s.", "Retry for 60s."),
    );
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("wait(30);", "wait(60);"));
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    git(root, &["commit", "-q", "-am", "feat: retry for a minute"]);
    clean(root);
}

/// `main` moves under the branch: an edit outside every span, committed through the hooks.
fn main_moves(root: &Path) {
    git(root, &["checkout", "-q", "main"]);
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("    1\n}", "    2\n}"));
    git(root, &["commit", "-q", "-am", "chore: another change"]);
    clean(root);
}

/// The squash a forge writes on `main`, through the hooks, with `message` as the whole message.
fn squash(root: &Path, message: &str) {
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--squash", "feature"]);
    git(root, &["commit", "-q", "-m", message]);
}

#[test]
fn a_squash_with_a_rewritten_body_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    feature(root, &id);
    main_moves(root);
    squash(
        root,
        "Retry for a minute (#12)\n\n* feat: retry for a minute\n\nCo-authored-by: someone <s@example.com>",
    );
    assert!(read(root, "src/lib.rs").contains("wait(60);"));
    clean(root);
}

#[test]
fn a_squash_with_the_title_alone_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    feature(root, &id);
    main_moves(root);
    squash(root, "Retry for a minute");
    assert_eq!(
        git_line(root, &["log", "-1", "--format=%B"]),
        "Retry for a minute"
    );
    clean(root);
}

#[test]
fn a_rebase_merge_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    feature(root, &id);
    main_moves(root);
    git(root, &["checkout", "-q", "feature"]);
    let out = git(root, &["rebase", "-q", "main"]);
    // `post-rewrite` checked the rewritten tree.
    assert!(out.contains("✓ Graph is closed."), "{out}");
    clean(root);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--ff-only", "feature"]);
    clean(root);
}

#[test]
fn a_cherry_pick_onto_another_branch_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    git(root, &["branch", "release"]);
    feature(root, &id);
    let picked = git_line(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "-q", "release"]);
    git(root, &["cherry-pick", picked.as_str()]);
    assert!(read(root, "src/lib.rs").contains("wait(60);"));
    clean(root);
}

#[test]
fn a_branch_rebased_onto_a_target_that_moved_then_merged_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    feature(root, &id);
    main_moves(root);
    // The target moves under a law too: a clause the branch did not touch.
    let note = read(root, "docs/decisions/retry.md");
    write(
        root,
        "docs/decisions/retry.md",
        &note.replace(
            "Never retry a refused job.",
            "Never retry a job the queue refused.",
        ),
    );
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    git(root, &["commit", "-q", "-am", "docs: name the queue"]);
    clean(root);
    git(root, &["checkout", "-q", "feature"]);
    git(root, &["rebase", "-q", "main"]);
    clean(root);
    git(root, &["checkout", "-q", "main"]);
    let out = git(
        root,
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge branch 'feature'",
            "feature",
        ],
    );
    assert!(out.contains("post-merge semantic collision check"), "{out}");
    clean(root);
}

#[test]
fn a_merge_commit_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    feature(root, &id);
    main_moves(root);
    git(
        root,
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "Merge branch 'feature'",
            "feature",
        ],
    );
    let parents = git_line(root, &["log", "-1", "--format=%P"]);
    assert_eq!(parents.split_whitespace().count(), 2, "{parents}");
    clean(root);
}

/// A remint lands through a squash whose message the forge wrote: the scheme the block records
/// moves with the digests, so `check` names no scheme step after it, and `log` and
/// `stats --history` read the squash as a remint from its content.
#[test]
fn a_scheme_change_landing_through_a_squash_leaves_a_clean_check() {
    let (dir, id) = project();
    let root = dir.path();
    // As an older release left `main`: its pins and the scheme its block records.
    let lib = read(root, "src/lib.rs");
    let older: String = lib
        .lines()
        .map(|line| match line.split_once('@') {
            Some((head, _)) => format!("{head}@00000\n"),
            None => format!("{line}\n"),
        })
        .collect();
    write(root, "src/lib.rs", &older);
    common::record_scheme(root, "1");
    git(
        root,
        &[
            "commit",
            "-q",
            "--no-verify",
            "-am",
            "chore: pinned by an older release",
        ],
    );
    let steps = run(root, &["check"]).failure();
    let steps = String::from_utf8_lossy(&steps.get_output().stdout).into_owned();
    assert!(
        steps.starts_with("The Silcrow block of `AGENTS.md` records hashing scheme 1,"),
        "{steps}"
    );
    git(root, &["checkout", "-q", "-b", "feature"]);
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicate::str::contains("DRIFT").not());
    assert_eq!(common::recorded_scheme(root), Some(common::binary_scheme()));
    git(root, &["commit", "-q", "-am", "chore: remint"]);
    clean(root);
    squash(root, "Upgrade Silcrow");
    clean(root);
    let log = run(root, &["log", &id, "--verbose"]).success();
    let log = String::from_utf8_lossy(&log.get_output().stdout).into_owned();
    assert!(log.contains("re-pin 0"), "{log}");
    assert!(log.contains("remint 2"), "{log}");
    let stats = run(root, &["stats", "--history", "--json"]).success();
    let stats: serde_json::Value = serde_json::from_slice(&stats.get_output().stdout).unwrap();
    for clause in ["a", "b"] {
        let address = stats["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["address"] == format!("{id}.{clause}"))
            .unwrap_or_else(|| panic!("{stats:#}"));
        assert_eq!(address["causes"]["remint"], 2, "{address:#}");
        assert_eq!(address["repins"], 2, "{address:#}");
    }
}
