use assert_cmd::Command;
use predicates::prelude::*;

mod common;

fn com() -> Command {
    common::silcrow()
}

#[test]
fn test_help() {
    com()
        .arg("-h")
        .assert()
        .success()
        .stdout(predicate::str::contains("doctor").not())
        .stdout(predicate::str::contains("install"))
        .stdout(predicate::str::contains("--user").not());
}

#[test]
fn test_version() {
    com()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("silcrow "));
}

#[test]
fn test_diff_help_names_address() {
    com()
        .args(["diff", "-h"])
        .assert()
        .success()
        .stdout(predicate::str::contains("[REV]..."))
        .stdout(predicate::str::contains("--law <ADDRESS>"))
        .stdout(predicate::str::contains("--base").not());
}

#[test]
fn test_review_is_not_a_verb() {
    com()
        .arg("review")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand 'review'"));
}

#[test]
fn skill_and_user_install_are_gone() {
    com().arg("skill").assert().failure();
    com().args(["install", "--user"]).assert().failure();
}

#[test]
fn test_agent_index_and_explore() {
    com()
        .arg("agent")
        .assert()
        .success()
        .stdout(predicate::str::contains("Silcrow agent"))
        .stdout(predicate::str::contains("`author`"));
    com()
        .args(["agent", "explore"])
        .assert()
        .success()
        .stdout(predicate::str::contains("subject, not the judge"));
}

#[test]
fn agent_index_tells_every_file_to_state_the_product_as_it_is_or_as_decided() {
    com()
        .arg("agent")
        .assert()
        .success()
        .stdout(predicate::str::contains("## Every file you write"))
        .stdout(predicate::str::contains(
            "A decided promise whose code is not written yet is a draft",
        ))
        .stdout(predicate::str::contains("states the past as past"))
        .stdout(predicate::str::contains(
            "Write a current limit as the supported scope",
        ))
        .stdout(predicate::str::contains(
            "A promise no person decided goes to the issue tracker, never into the tree.",
        ));
}

#[test]
fn agent_gives_the_form_of_a_law_for_review_and_asks_it_of_each_law() {
    com()
        .args(["agent", "author"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "in the present indicative and the active voice, with the product or an actor as its subject",
        ))
        .stdout(predicate::str::contains("never RFC 2119 capitals"))
        .stdout(predicate::str::contains("Give each clause one of five shapes"))
        .stdout(predicate::str::contains("`If <unwanted>, then ...`"))
        .stdout(predicate::str::contains("as a table of row clauses"))
        .stdout(predicate::str::contains("as a mermaid diagram in the clause body"))
        .stdout(predicate::str::contains("as a sub-list under its item"))
        .stdout(predicate::str::contains(
            "A term a clause defines is used as that clause defines it, in every note.",
        ));
    for topic in ["adopt", "review"] {
        com()
            .args(["agent", topic])
            .assert()
            .success()
            .stdout(predicate::str::contains(
                "singular, verifiable and unambiguous",
            ))
            .stdout(predicate::str::contains(
                "vague word such as fast, appropriate or as needed",
            ))
            .stdout(
                predicate::str::contains("a table of row clauses would read it better").or(
                    predicate::str::contains("reads no better as a table of row clauses"),
                ),
            );
    }
}

#[test]
fn agent_prints_adopt_and_review() {
    com()
        .args(["agent", "adopt"])
        .assert()
        .success()
        .stdout(predicate::str::contains("# Facet: Adopt"))
        .stdout(predicate::str::contains("Gap finder:"))
        .stdout(predicate::str::contains("`docs/silcrow-adoption.md`"));
    com()
        .args(["agent", "review"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Spawn one finder per law entry."))
        .stdout(predicate::str::contains(
            "Spawn one fresh verifier per finding.",
        ));
}

#[test]
fn agent_names_cargo_run_only_in_the_silcrow_repository() {
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::create_dir(elsewhere.path().join(".git")).unwrap();
    com()
        .current_dir(elsewhere.path())
        .arg("agent")
        .assert()
        .success()
        .stdout(predicate::str::contains("`silcrow agent <topic>`"))
        .stdout(predicate::str::contains("cargo run").not());
    let silcrow = tempfile::tempdir().unwrap();
    std::fs::create_dir(silcrow.path().join(".git")).unwrap();
    std::fs::write(
        silcrow.path().join("Cargo.toml"),
        "[package]\nname = \"silcrow\"\n",
    )
    .unwrap();
    com()
        .current_dir(silcrow.path())
        .arg("agent")
        .assert()
        .success()
        .stdout(predicate::str::contains("`cargo run -q -- agent <topic>`"));
}

#[test]
fn help_lists_exactly_the_fourteen_verbs() {
    let out = com().arg("-h").assert().success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let verbs: Vec<&str> = stdout
        .split("Commands:\n")
        .nth(1)
        .unwrap()
        .lines()
        .take_while(|line| !line.is_empty())
        .map(|line| line.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(
        verbs,
        [
            "list", "diff", "check", "fix", "squash", "accept", "log", "stats", "agent", "install",
            "eject", "upgrade", "help"
        ],
        "{stdout}"
    );
}

#[test]
fn dry_run_and_write_together_are_a_usage_error() {
    let dir = tempfile::tempdir().unwrap();
    for verb in ["fix", "squash", "install"] {
        com()
            .current_dir(dir.path())
            .args([verb, "--dry-run", "--write"])
            .assert()
            .code(2)
            .stderr(predicate::str::contains(
                "the argument '--dry-run' cannot be used with '--write'",
            ));
    }
}

#[test]
fn check_takes_base_alone_and_fix_takes_it_with_remint() {
    let dir = tempfile::tempdir().unwrap();
    com()
        .current_dir(dir.path())
        .args(["check", "--deny-accept"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "unexpected argument '--deny-accept'",
        ));
    com()
        .args(["check", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--base"))
        .stdout(predicate::str::contains("--deny-accept").not());
    com()
        .current_dir(dir.path())
        .args(["fix", "--base", "HEAD"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unexpected argument '--base'"));
}

#[test]
fn only_the_verbs_that_write_take_write_and_dry_run() {
    for verb in ["fix", "accept", "squash", "install", "eject"] {
        com()
            .args([verb, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("--write"))
            .stdout(predicate::str::contains("--dry-run"));
    }
    com()
        .args(["upgrade", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--yes"));
    for verb in ["list", "diff", "check", "log", "stats", "agent", "upgrade"] {
        com()
            .args([verb, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("--write").not())
            .stdout(predicate::str::contains("--dry-run").not());
        for flag in ["--write", "--dry-run"] {
            com()
                .args([verb, flag])
                .assert()
                .code(2)
                .stderr(predicate::str::contains(format!(
                    "unexpected argument '{flag}'"
                )));
        }
    }
}
