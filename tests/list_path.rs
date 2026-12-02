use assert_cmd::Command;
use serde_json::Value;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

fn com() -> Command {
    let mut com = common::silcrow();
    com.env_remove("CI");
    com
}

const NOTE: &str = "**§ +second A refund over the limit needs a second approval.**\n\n- (+) The requester is never the approver.\n\n**§ +target A refund goes back to how the customer paid.**\n";

const PAY: &str = "use crate::same::same_person;

const LIMIT: u32 = 500;

pub fn can_pay(amount: u32, by: &str, who: &str) -> bool {\n    // § +second
    if amount <= LIMIT {
        return true;
    }\n    // § +second.a
    let ok = !same_person(by, who);\n    // § end +second.a
    ok
}

pub fn target(paid_with: &str) -> String {\n    // § +target
    paid_with.to_string()
}

pub fn unrelated() -> u32 {
    7
}
";

const SAME: &str = "pub fn same_person(a: &str, b: &str) -> bool {
    a == b
}
";

fn tree() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join("docs/decisions")).unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("AGENTS.md"),
        "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph: silcrow check.\n</silcrow>\n",
    )
    .unwrap();
    fs::write(root.join("docs/decisions/refunds.md"), NOTE).unwrap();
    fs::write(root.join("src/pay.rs"), PAY).unwrap();
    fs::write(root.join("src/same.rs"), SAME).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    git(&["init", "-q", "-b", "main", "--template="]);
    for args in [["install", "--write"], ["fix", "--write"]] {
        com().current_dir(root).args(args).assert().success();
    }
    git(&["add", "."]);
    com().current_dir(root).arg("check").assert().success();
    dir
}

fn list(root: &Path, paths: &[&str]) -> Value {
    let mut com = com();
    com.current_dir(root).args(["list", "--json"]);
    for path in paths {
        com.args(["--path", path]);
    }
    let out = com.assert().success().get_output().stdout.clone();
    serde_json::from_slice(&out).unwrap()
}

/// Each listed marker as `address reads path:line`, each minted id written back as the name
/// the tree gave it.
fn markers(list: &Value) -> Vec<String> {
    let names: Vec<(String, &str)> = list["laws"]
        .as_array()
        .unwrap()
        .iter()
        .map(|law| {
            let name = law["name"].as_str().unwrap();
            let id = law["id"].as_str().unwrap().to_string();
            (
                id,
                if name.contains("approval") {
                    "second"
                } else {
                    "target"
                },
            )
        })
        .collect();
    let named = |address: &str| {
        names
            .iter()
            .fold(address.to_string(), |a, (id, name)| a.replace(id, name))
    };
    list["laws"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|law| law["markers"].as_array().unwrap().clone())
        .map(|m| {
            format!(
                "{} {} {}:{}",
                named(m["address"].as_str().unwrap()),
                m["reads"].as_str().unwrap(),
                m["path"].as_str().unwrap(),
                m["line"]
            )
        })
        .collect()
}

#[test]
fn a_line_of_a_law_span_lists_that_law_with_its_sentence_and_no_clause() {
    let dir = tree();
    let out = list(dir.path(), &["src/pay.rs:18"]);
    assert_eq!(markers(&out), ["target span src/pay.rs:17"]);
    let law = &out["laws"][0];
    assert_eq!(law["name"], "A refund goes back to how the customer paid.");
    assert_eq!(law["note"], "docs/decisions/refunds.md");
    assert_eq!(law["clauses"], serde_json::json!([]));
}

#[test]
fn a_line_of_a_clause_stretch_lists_the_clause_and_not_the_law_it_is_cut_from() {
    let dir = tree();
    let out = list(dir.path(), &["src/pay.rs:11"]);
    assert_eq!(markers(&out), ["second.a span src/pay.rs:10"]);
    let clauses = &out["laws"][0]["clauses"];
    assert_eq!(clauses.as_array().unwrap().len(), 1);
    assert_eq!(clauses[0]["text"], "The requester is never the approver.");
}

#[test]
fn a_line_before_a_span_in_its_function_lists_the_pin_that_reads_it() {
    let dir = tree();
    let out = list(dir.path(), &["src/pay.rs:8"]);
    let found = markers(&out);
    assert!(
        found.contains(&"second.a before src/pay.rs:10".to_string()),
        "{found:?}"
    );
    assert!(
        found.contains(&"second span src/pay.rs:6".to_string()),
        "{found:?}"
    );
}

#[test]
fn a_followed_callee_in_another_file_lists_the_pin_of_its_caller() {
    let dir = tree();
    let out = list(dir.path(), &["src/same.rs:2"]);
    assert_eq!(markers(&out), ["second.a follows src/pay.rs:10"]);
}

#[test]
fn a_constant_a_span_reads_lists_that_pin() {
    let dir = tree();
    let found = markers(&list(dir.path(), &["src/pay.rs:3"]));
    assert!(
        found.contains(&"second follows src/pay.rs:6".to_string()),
        "{found:?}"
    );
}

#[test]
fn an_import_line_that_spells_a_name_a_span_calls_lists_that_pin() {
    let dir = tree();
    let found = markers(&list(dir.path(), &["src/pay.rs:1"]));
    assert_eq!(found, ["second.a imports src/pay.rs:10"]);
}

#[test]
fn a_whole_file_lists_every_pin_that_reads_it_once() {
    let dir = tree();
    let found = markers(&list(dir.path(), &["src/pay.rs", "src/pay.rs:11"]));
    assert_eq!(
        found,
        [
            "second span src/pay.rs:6",
            "second.a span src/pay.rs:10",
            "target span src/pay.rs:17",
        ]
    );
}

#[test]
fn a_line_no_pin_reads_lists_nothing() {
    let dir = tree();
    let out = list(dir.path(), &["src/pay.rs:22"]);
    assert_eq!(out["laws"], serde_json::json!([]));
}

#[test]
fn a_path_resolves_from_the_working_directory() {
    let dir = tree();
    let out = com()
        .current_dir(dir.path().join("src"))
        .args(["list", "--json", "--path", "same.rs:2"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(markers(&out), ["second.a follows src/pay.rs:10"]);
}

#[test]
fn a_missing_file_a_line_past_the_end_and_an_id_beside_it_fail() {
    let dir = tree();
    com()
        .current_dir(dir.path())
        .args(["list", "--path", "src/none.rs"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("no file of this tree"));
    com()
        .current_dir(dir.path())
        .args(["list", "--path", "src/same.rs:9"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("has 3 line(s)"));
    com()
        .current_dir(dir.path())
        .args(["list", "--path", "src/same.rs", "second"])
        .assert()
        .failure();
}

#[test]
fn an_edit_of_a_listed_callee_drifts_exactly_the_pins_listed_for_it() {
    let dir = tree();
    let root = dir.path();
    let listed = markers(&list(root, &["src/same.rs:2"]));
    fs::write(root.join("src/same.rs"), SAME.replace("a == b", "a != b")).unwrap();
    let out = com().current_dir(root).arg("check").assert().failure();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let drifts: Vec<&str> = stdout
        .lines()
        .filter(|line| line.contains("changed since its pin"))
        .collect();
    assert_eq!(listed, ["second.a follows src/pay.rs:10"]);
    assert_eq!(drifts.len(), 1, "{stdout}");
    assert!(drifts[0].contains("src/pay.rs:10"), "{stdout}");
}

/// Each listed marker as `address: target, target`, ids named as `markers` names them.
fn targets(list: &Value) -> Vec<String> {
    let named = markers(list);
    list["laws"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|law| law["markers"].as_array().unwrap().clone())
        .zip(named)
        .map(|(m, named)| {
            let address = named.split(' ').next().unwrap().to_string();
            let read: Vec<&str> = m["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_str().unwrap())
                .collect();
            format!("{address}: {}", read.join(", "))
        })
        .collect()
}

#[test]
fn one_call_over_several_lines_names_the_lines_each_pin_reads() {
    let dir = tree();
    let out = list(
        dir.path(),
        &[
            "src/pay.rs:18",
            "src/same.rs:2",
            "src/pay.rs:8",
            "src/pay.rs:22",
        ],
    );
    assert_eq!(
        targets(&out),
        [
            "second: src/pay.rs:8",
            "second.a: src/same.rs:2, src/pay.rs:8",
            "target: src/pay.rs:18",
        ]
    );
}

#[test]
fn a_whole_file_target_is_named_by_its_path() {
    let dir = tree();
    let out = list(dir.path(), &["src/same.rs"]);
    assert_eq!(targets(&out), ["second.a: src/same.rs"]);
}

#[test]
fn the_text_names_the_targets_only_when_several_were_asked() {
    let dir = tree();
    let text = |paths: &[&str]| {
        let mut com = com();
        com.current_dir(dir.path()).arg("list");
        for path in paths {
            com.args(["--path", path]);
        }
        String::from_utf8(com.assert().success().get_output().stdout.clone()).unwrap()
    };
    let one = text(&["src/pay.rs:18"]);
    assert!(!one.contains(" for "), "{one}");
    let several = text(&["src/pay.rs:18", "src/same.rs:2"]);
    let target = several
        .lines()
        .find(|line| line.contains("src/pay.rs:17"))
        .unwrap();
    assert!(target.ends_with("  for src/pay.rs:18"), "{several}");
    let follows = several
        .lines()
        .find(|line| line.trim_start().starts_with("follows "))
        .unwrap();
    assert!(follows.ends_with("  for src/same.rs:2"), "{several}");
}
