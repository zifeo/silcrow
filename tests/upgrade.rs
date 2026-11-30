use assert_cmd::Command;
use predicates::prelude::*;

mod common;

fn com() -> Command {
    common::silcrow()
}

#[test]
fn upgrade_is_a_verb() {
    com()
        .arg("-h")
        .assert()
        .success()
        .stdout(predicate::str::contains("upgrade"));
    com()
        .args(["upgrade", "-h"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--version"))
        .stdout(predicate::str::contains("--yes"));
}

// Test binaries are development builds, so this never reaches the network.
#[test]
fn a_development_build_refuses_upgrade_outside_any_project() {
    let dir = tempfile::tempdir().unwrap();
    com()
        .current_dir(dir.path())
        .arg("upgrade")
        .assert()
        .failure()
        .stderr(predicate::str::contains("`cargo build`"))
        .stderr(predicate::str::contains("not installed here").not());
}

#[test]
fn a_development_build_prints_no_release_notice() {
    let dir = tempfile::tempdir().unwrap();
    com()
        .env("XDG_CACHE_HOME", dir.path())
        .env_remove("CI")
        .arg("help")
        .assert()
        .success()
        .stderr(predicate::str::contains("silcrow upgrade").not());
    assert!(!dir.path().join("silcrow").exists());
}
