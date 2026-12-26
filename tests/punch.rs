//! A pinned span nested in another is cut out of it (rr512n5e2.c). A pin that only where those
//! cuts sit moved since `HEAD` held it is re-pinned by `fix` with no reading (t01d8tt8q.l); any
//! other move under it stays a drift to read and accept (t01d8tt8q.k); and the review names what
//! a nested pin newly cuts out (b97mwqfe3.e).

use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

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

fn git(dir: &Path, args: &[&str]) {
    let out = git_cmd(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// The run's stdout then stderr, and whether it passed.
fn run(dir: &Path, args: &[&str]) -> (String, bool) {
    let out = common::silcrow()
        .env_remove("CI")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    (
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
        out.status.success(),
    )
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let (text, ok) = run(dir, args);
    assert!(ok, "silcrow {args:?}:\n{text}");
    text
}

fn read(dir: &Path) -> String {
    fs::read_to_string(dir.join("src/lib.rs")).unwrap()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// `src/lib.rs` with `from` replaced by `to`, once.
fn edit(dir: &Path, from: &str, to: &str) {
    let text = read(dir);
    assert!(text.contains(from), "no `{from}` in\n{text}");
    write(dir, "src/lib.rs", &text.replacen(from, to, 1));
}

const NOTE: &str = "# Fees\n\n**§ +outer A fee is charged once.**\n\n- (a) The fee adds one.\n\n**§ +inner A fee is rounded.**\n";

const CODE: &str = "pub fn charge(total: u32) -> u32 {\n    // \u{a7} +outer.a\n    let base = total + 1;\n    let fee = base * 2;\n    let rounded = fee / 10;\n    rounded + base\n}\n\npub fn round(x: u32) -> u32 {\n    // \u{a7} +inner\n    x / 10\n}\n";

const FEE: &str = "    let fee = base * 2;\n";

/// `FEE` inside a stretch of the inner law.
fn nested(inner: &str) -> String {
    format!("    // § {inner}\n{FEE}    // § end {inner}\n")
}

/// A project whose `charge` carries the outer clause, with the inner law's stretch around `FEE`
/// when `nest`, minted, pinned and committed: the outer address and the inner id.
fn tree(nest: bool) -> (tempfile::TempDir, String, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    ok(root, &["install", "--write"]);
    write(root, "docs/decisions/fees.md", NOTE);
    write(root, "src/lib.rs", CODE);
    ok(root, &["fix", "--write"]);
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    let ids: Vec<String> = note
        .split("id=\"")
        .skip(1)
        .map(|rest| rest[..9].to_string())
        .collect();
    let (outer, inner) = (format!("{}.a", ids[0]), ids[1].clone());
    ok(root, &["check"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "init"]);
    if nest {
        edit(root, FEE, &nested(&inner));
        ok(root, &["fix", "--write"]);
        ok(root, &["check"]);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "--no-verify", "-m", "nest"]);
    }
    (dir, outer, inner)
}

/// The marker line of `address`, digest included, in `charge`.
fn marker(dir: &Path, address: &str) -> String {
    read(dir)
        .lines()
        .find(|line| line.trim().starts_with(&format!("// § {address}@")))
        .unwrap_or_else(|| panic!("no pin of {address}"))
        .to_string()
}

fn fixable(address: &str) -> String {
    format!("§ {address} reads what the last commit that held its pin")
}

fn drifted(address: &str) -> String {
    format!("§ {address} changed since its pin")
}

/// The `accept` line `check` prints, if any.
fn accept_line(text: &str) -> &str {
    text.lines()
        .find(|line| line.contains("accept them in one call"))
        .unwrap_or("")
}

/// t01d8tt8q.l, b97mwqfe3.e: a nested marker placed and pinned leaves the pin around it for
/// `fix`, named as no drift and out of the `accept` line; `fix` re-pins it, in the same run that
/// pins the nested marker too, and the review names what the nested pin cuts out.
#[test]
fn a_nested_pin_placed_leaves_the_pin_around_it_to_fix() {
    let (dir, outer, inner) = tree(false);
    let root = dir.path();
    let held = marker(root, &outer);
    edit(root, FEE, &nested(&inner));
    let fixed = ok(root, &["fix", "--write"]);
    assert!(
        fixed.contains(&format!("REPIN src/lib.rs:2: § {outer}")),
        "{fixed}"
    );
    assert_ne!(marker(root, &outer), held);
    ok(root, &["check"]);
    // The nested pin placed with the outer digest as `HEAD` held it: `check` names `fix`.
    let repinned = marker(root, &outer);
    edit(root, &repinned, &held);
    let (text, passed) = run(root, &["check"]);
    assert!(!passed, "{text}");
    assert!(text.contains(&fixable(&outer)), "{text}");
    assert!(text.contains("Run `silcrow fix` to re-pin it."), "{text}");
    assert!(!text.contains(&drifted(&outer)), "{text}");
    assert!(!accept_line(&text).contains(&outer), "{text}");
    ok(root, &["fix", "--write"]);
    assert_eq!(marker(root, &outer), repinned);
    ok(root, &["check"]);
    let review = ok(root, &["diff", "--md"]);
    assert!(
        review.contains(&format!("§ {inner} now cuts 1 line(s) out of its span")),
        "{review}"
    );
}

/// t01d8tt8q.l: the pre-commit hook re-pins the pin around a nested marker it pins.
#[test]
fn the_pre_commit_hook_re_pins_the_pin_around_a_nested_marker() {
    let (dir, outer, inner) = tree(false);
    let root = dir.path();
    let held = marker(root, &outer);
    edit(root, FEE, &nested(&inner));
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "nest"]);
    assert_ne!(marker(root, &outer), held);
    ok(root, &["check"]);
}

/// t01d8tt8q.l, t01d8tt8q.k: a nested `§ end` moved down one statement over the same code
/// leaves the pin around it to `fix`, while the nested pin itself, whose own span moved, stays
/// a drift to read.
#[test]
fn a_moved_nested_end_leaves_the_outer_to_fix_and_the_inner_a_drift() {
    let (dir, outer, inner) = tree(true);
    let root = dir.path();
    let end = format!("    // § end {inner}\n");
    let rounded = "    let rounded = fee / 10;\n";
    edit(root, &format!("{end}{rounded}"), &format!("{rounded}{end}"));
    let (text, passed) = run(root, &["check"]);
    assert!(!passed, "{text}");
    assert!(text.contains(&fixable(&outer)), "{text}");
    assert!(text.contains(&drifted(&inner)), "{text}");
    let line = accept_line(&text);
    assert!(line.contains(&inner) && !line.contains(&outer), "{text}");
    // j38jtk0t2: `diff` names the same error, and the drift is what it reviews.
    let (review, passed) = run(root, &["diff"]);
    assert!(passed, "{review}");
    assert!(
        review.contains("the graph is broken (1 error(s))"),
        "{review}"
    );
    assert!(review.contains(&fixable(&outer)), "{review}");
    let held = marker(root, &outer);
    let (fixed, _) = run(root, &["fix", "--write"]);
    assert_ne!(marker(root, &outer), held, "{fixed}");
    let (text, passed) = run(root, &["check"]);
    assert!(!passed && text.contains(&drifted(&inner)), "{text}");
    assert!(!text.contains(&format!("§ {outer} ")), "{text}");
    ok(root, &["accept", &inner, "--write"]);
    ok(root, &["check"]);
}

/// t01d8tt8q.l: a nested marker deleted over the same code leaves the pin around it to `fix`.
#[test]
fn a_deleted_nested_marker_leaves_the_outer_to_fix() {
    let (dir, outer, inner) = tree(true);
    let root = dir.path();
    let text = read(root);
    let start = text.find(&format!("    // § {inner}@")).unwrap();
    let line_end = start + text[start..].find('\n').unwrap() + 1;
    write(
        root,
        "src/lib.rs",
        &format!("{}{}", &text[..start], &text[line_end..]),
    );
    edit(root, &format!("    // § end {inner}\n"), "");
    let (text, passed) = run(root, &["check"]);
    assert!(!passed, "{text}");
    assert!(text.contains(&fixable(&outer)), "{text}");
    assert!(!text.contains(&drifted(&outer)), "{text}");
    ok(root, &["fix", "--write"]);
    ok(root, &["check"]);
}

/// The outer pin under `change`, applied with the nested marker placed or moved, stays a drift
/// that `check` names for `accept` and `fix` leaves as it was.
fn stays_a_drift(nest: bool, change: impl Fn(&Path, &str)) {
    let (dir, outer, inner) = tree(nest);
    let root = dir.path();
    let held = marker(root, &outer);
    change(root, &inner);
    let (fixed, _) = run(root, &["fix", "--write"]);
    assert_eq!(marker(root, &outer), held, "{fixed}");
    let (text, passed) = run(root, &["check"]);
    assert!(!passed, "{text}");
    assert!(text.contains(&drifted(&outer)), "{text}");
    assert!(!text.contains(&fixable(&outer)), "{text}");
    assert!(accept_line(&text).contains(&outer), "{text}");
}

/// t01d8tt8q.k: a nested marker placed over code it changes leaves the outer a drift to read.
#[test]
fn a_nested_pin_placed_over_an_edit_it_cuts_out_stays_a_drift() {
    stays_a_drift(false, |root, inner| {
        let edited = nested(inner).replace("base * 2", "base * 3");
        edit(root, FEE, &edited);
    });
}

/// t01d8tt8q.k: a nested marker placed with an edit elsewhere in the outer span stays a drift.
#[test]
fn a_nested_pin_placed_with_an_edit_elsewhere_in_the_outer_stays_a_drift() {
    stays_a_drift(false, |root, inner| {
        edit(root, FEE, &nested(inner));
        edit(root, "    rounded + base\n", "    rounded + base + 1\n");
    });
}

/// t01d8tt8q.k: a nested `§ end` moved over a line it changes leaves the outer a drift.
#[test]
fn a_nested_end_moved_over_an_edit_stays_a_drift() {
    stays_a_drift(true, |root, inner| {
        let end = format!("    // § end {inner}\n");
        edit(
            root,
            &format!("{end}    let rounded = fee / 10;\n"),
            &format!("    let rounded = fee / 100;\n{end}"),
        );
    });
}

/// t01d8tt8q.k: a nested marker placed while the outer clause text changes stays a drift.
#[test]
fn a_nested_pin_placed_with_a_clause_text_edit_stays_a_drift() {
    stays_a_drift(false, |root, inner| {
        edit(root, FEE, &nested(inner));
        let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
        let note = note.replace("The fee adds one.", "The fee adds one, once.");
        write(root, "docs/decisions/fees.md", &note);
    });
}

/// t01d8tt8q.k: a binding added inside a pinned nested span can shadow a name the outer reads
/// after it, so it drifts the outer as one to read.
#[test]
fn a_binding_added_inside_a_nested_span_drifts_the_outer() {
    stays_a_drift(true, |root, _| {
        edit(root, FEE, &format!("{FEE}    let base = 0;\n"));
    });
}

/// t01d8tt8q.k: a pin `HEAD` held drifted, committed past the hooks, stays a drift when a
/// nested marker is placed in it later, though nothing it reads moved since `HEAD`.
#[test]
fn a_pin_head_held_drifted_stays_a_drift_when_a_nested_pin_is_placed() {
    stays_a_drift(false, |root, inner| {
        edit(root, "    rounded + base\n", "    rounded + base + 1\n");
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "--no-verify", "-m", "unread"]);
        edit(root, FEE, &nested(inner));
    });
}

/// t01d8tt8q.l: in a project moved since `HEAD` and not yet committed, a nested marker placed
/// leaves the pin around it to `fix`, which reads `HEAD` where it held the project.
#[test]
fn a_nested_pin_placed_in_a_project_moved_since_head_leaves_the_pin_around_it_to_fix() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    ok(root, &["install", "--write"]);
    let app = root.join("app");
    write(
        &app,
        "AGENTS.md",
        "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
    );
    ok(&app, &["install", "--write"]);
    write(&app, "docs/decisions/fees.md", NOTE);
    write(&app, "src/lib.rs", CODE);
    ok(root, &["fix", "--all", "--write"]);
    let note = fs::read_to_string(app.join("docs/decisions/fees.md")).unwrap();
    let ids: Vec<String> = note
        .split("id=\"")
        .skip(1)
        .map(|rest| rest[..9].to_string())
        .collect();
    let (outer, inner) = (format!("{}.a", ids[0]), ids[1].clone());
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "init"]);
    git(root, &["mv", "app", "pay"]);
    let pay = root.join("pay");
    let held = marker(&pay, &outer);
    edit(&pay, FEE, &nested(&inner));
    let fixed = ok(&pay, &["fix", "--write"]);
    assert!(
        fixed.contains(&format!("REPIN src/lib.rs:2: § {outer}")),
        "{fixed}"
    );
    assert_ne!(marker(&pay, &outer), held);
    ok(&pay, &["check"]);
}
