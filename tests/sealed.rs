//! A record the `sealed` list of the block names is never rewritten.

use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

fn run(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    let mut com = common::silcrow();
    com.env_remove("CI");
    com.current_dir(dir).args(args).assert()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

const NOTE: &str = "docs/decisions/n.md";
const RUN: &str = "history/sealed/one.md";

/// A project whose block carries `attrs`, with one law marked in code, whose id comes second, and
/// two records that cite it: the page of a run and the same page elsewhere.
fn project(attrs: &str) -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let status = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main", "--template="])
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success());
    write(
        root,
        "AGENTS.md",
        &format!("<silcrow{attrs}>\n</silcrow>\n"),
    );
    run(root, &["install", "--write"]).success();
    write(
        root,
        NOTE,
        "# N\n\n**§ +cap A total never exceeds the cap.**\n",
    );
    write(
        root,
        "src/keep.py",
        "def keep(x):\n    # § +cap\n    return min(x, 9)\n",
    );
    run(root, &["fix", "--write"]).success();
    let id = read(root, NOTE).split("id=\"").nth(1).unwrap()[..9].to_string();
    let page = format!("# Run\n\nPlayed against [{id}](../../docs/decisions/n.md#{id}), § {id}.\n");
    write(root, RUN, &page);
    write(root, "history/open/one.md", &page);
    (dir, id)
}

/// The id of the law of `NOTE` once `accept` reminted it under a new sentence.
fn remint(root: &Path, old: &str) -> String {
    let note = read(root, NOTE);
    write(
        root,
        NOTE,
        &note.replace("A total never exceeds", "A total stays under"),
    );
    run(root, &["accept", old, "--write"]).success();
    let note = read(root, NOTE);
    let head = note.lines().find(|line| line.starts_with("**§")).unwrap();
    let new = head.split("</a> ").next().unwrap();
    let new = new[new.len() - 9..].to_string();
    assert_ne!(new, old);
    new
}

/// fdx2semgz.a: `fix`, `accept` and `fix --remint` leave a sealed record byte for byte, and
/// `check` passes over the id it keeps, while the same page outside the list follows the law.
#[test]
fn a_remint_leaves_a_sealed_record_as_it_was() {
    let (dir, old) = project(" sealed=\"history/sealed/**\"");
    let root = dir.path();
    let page = read(root, RUN);
    let new = remint(root, &old);
    run(root, &["fix", "--write"]).success();
    run(root, &["fix", "--remint", "--write"]).success();
    assert_eq!(read(root, RUN), page);
    let other = read(root, "history/open/one.md");
    assert!(other.contains(&new) && !other.contains(&old), "{other}");
    run(root, &["check"]).success();
}

/// fdx2semgz.b: without the list the record follows the law, as any Markdown does.
#[test]
fn a_record_no_list_names_follows_its_law() {
    let (dir, old) = project("");
    let new = remint(dir.path(), &old);
    let page = read(dir.path(), RUN);
    assert!(page.contains(&new) && !page.contains(&old), "{page}");
}

/// fdx2semgz.a: a marker in a sealed file binds nothing, so its law owes one elsewhere.
#[test]
fn a_marker_in_a_sealed_file_pays_no_duty() {
    let (dir, id) = project(" sealed=\"src/**\"");
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id} has no code marker"
        )));
}

/// fdx2semgz.a: the resolution of a digest conflict leaves a sealed file alone, and `fix` names it.
#[test]
fn a_conflict_in_a_sealed_file_is_left_to_the_person() {
    let (dir, id) = project(" sealed=\"old/**\"");
    let root = dir.path();
    let text = format!(
        "def f(x):\n<<<<<<< a\n    # § {id}@aaaaa\n=======\n    # § {id}@bbbbb\n>>>>>>> b\n    return x\n"
    );
    write(root, "old/f.py", &text);
    run(root, &["fix", "--write"])
        .failure()
        .stderr(predicate::str::contains("old/f.py"));
    assert_eq!(read(root, "old/f.py"), text);
}

/// fdx2semgz.b, fdx2semgz.c: a list that matches the block's own file, a decision note or a path
/// outside the project fails, naming it.
#[test]
fn a_sealed_list_over_what_silcrow_writes_fails() {
    let (dir, _) = project("");
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    for (list, said) in [
        ("**/AGENTS.md", "the `sealed` list matches `AGENTS.md`"),
        ("docs/**", "docs/decisions/n.md is a decision note"),
        (
            "../runs/**",
            "the `sealed` pattern `../runs/**` leaves the project",
        ),
    ] {
        let tag = format!("<silcrow sealed=\"{list}\"");
        write(root, "AGENTS.md", &block.replacen("<silcrow", &tag, 1));
        for verb in [&["check"][..], &["fix", "--write"]] {
            let out = run(root, verb).failure().get_output().clone();
            let out = [out.stdout, out.stderr].concat();
            let out = String::from_utf8_lossy(&out);
            assert!(out.contains(said), "{list} {verb:?}: {out}");
        }
    }
}

/// qmvyyezgg.b: `install` keeps the list the block writes.
#[test]
fn install_keeps_the_sealed_list() {
    let (dir, _) = project(" sealed=\"history/sealed/** !history/sealed/open/**\"");
    let block = read(dir.path(), "AGENTS.md");
    assert!(
        block.contains("sealed=\"history/sealed/** !history/sealed/open/**\""),
        "{block}"
    );
}
