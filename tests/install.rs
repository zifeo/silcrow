use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;

mod common;

fn com() -> Command {
    common::silcrow()
}

fn installed() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let status = std::process::Command::new("git")
        .args(["init", "-q", "--template="])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    com()
        .current_dir(dir.path())
        .args(["install", "--write"])
        .assert()
        .success();
    dir
}

/// A block with attributes the binary does not know fails `install` as it fails `check`, each
/// named, and nothing is written; a block whose attributes it knows still installs.
#[test]
fn install_fails_on_a_block_with_unknown_attributes_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let status = std::process::Command::new("git")
        .args(["init", "-q", "--template="])
        .current_dir(dir.path())
        .status()
        .unwrap();
    assert!(status.success());
    let block = "<silcrow decisions=\"docs/decisions/**/*.md\" published=\"main\">\n</silcrow>\n";
    fs::write(dir.path().join("AGENTS.md"), block).unwrap();
    for mode in ["--write", "--dry-run"] {
        com()
            .current_dir(dir.path())
            .args(["install", mode])
            .assert()
            .failure()
            .stderr(predicate::str::contains(
                "`decisions` and `published` are not attributes of the block. The block reads `notes`, `default-branch`,",
            ))
            .stderr(predicate::str::contains("`install` writes no file"));
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("AGENTS.md")).unwrap(),
        block
    );
    assert!(!dir.path().join(".agents").exists());
    assert!(!dir.path().join(".git/hooks/pre-commit").exists());
    com()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .failure()
        .stdout(predicate::str::contains(
            "`decisions` and `published` are not attributes of the block.",
        ));
    fs::write(
        dir.path().join("AGENTS.md"),
        "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
    )
    .unwrap();
    com()
        .current_dir(dir.path())
        .args(["install", "--write"])
        .assert()
        .success();
    assert!(fs::read_to_string(dir.path().join("AGENTS.md"))
        .unwrap()
        .contains("default-branch=\""));
}

#[test]
fn a_dry_run_of_install_names_a_stale_skill_pointer_and_never_writes() {
    let dir = installed();
    com()
        .current_dir(dir.path())
        .args(["install", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("---").not());
    let skill = dir.path().join(".agents/skills/silcrow/SKILL.md");
    fs::write(&skill, "---\nname: silcrow\n---\nold\n").unwrap();
    com()
        .current_dir(dir.path())
        .args(["install", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "--- a/.agents/skills/silcrow/SKILL.md",
        ))
        .stdout(predicate::str::contains("-old"));
    assert_eq!(
        fs::read_to_string(&skill).unwrap(),
        "---\nname: silcrow\n---\nold\n"
    );
}

#[test]
fn a_dry_run_of_install_names_a_missing_hook_and_a_hook_of_another_tool() {
    let dir = installed();
    let hooks = dir.path().join(".git/hooks");
    fs::write(hooks.join("pre-commit"), "#!/bin/sh\nnpx lint-staged\n").unwrap();
    fs::remove_file(hooks.join("post-merge")).unwrap();
    com()
        .current_dir(dir.path())
        .args(["install", "--dry-run"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("+++ b/.git/hooks/post-merge"))
        .stderr(predicate::str::contains("pre-commit"));
    assert!(!hooks.join("post-merge").exists());
}

#[test]
fn a_dry_run_of_install_names_a_home_skill_that_shadows_the_pointer_and_never_writes() {
    let dir = installed();
    let home = tempfile::tempdir().unwrap();
    com()
        .current_dir(dir.path())
        .env("HOME", home.path())
        .args(["install", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("home skill").not());
    let shadow = home.path().join(".claude/skills/silcrow");
    fs::create_dir_all(&shadow).unwrap();
    fs::write(shadow.join("SKILL.md"), "---\nname: silcrow\n---\nmine\n").unwrap();
    com()
        .current_dir(dir.path())
        .env("HOME", home.path())
        .args(["install", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "{} is a home skill named silcrow",
            shadow.display()
        )));
    com()
        .current_dir(dir.path())
        .env("HOME", home.path())
        .args(["install", "--write"])
        .assert()
        .success()
        .stdout(predicate::str::contains("home skill").not());
    assert_eq!(
        fs::read_to_string(shadow.join("SKILL.md")).unwrap(),
        "---\nname: silcrow\n---\nmine\n"
    );
}
