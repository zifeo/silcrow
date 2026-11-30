//! A `§ one` marker pins the statement or member below it, with a pin per address of its list.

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

/// A git repository at `dir` whose `AGENTS.md` block carries `attrs`, as `install` completes it.
fn install(dir: &Path, attrs: &str) {
    let status = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main", "--template="])
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(status.success());
    write(dir, "AGENTS.md", &format!("<silcrow{attrs}>\n</silcrow>\n"));
    run(dir, &["install", "--write"]).success();
}

const NOTE: &str = "# Fees\n\n**§ +fee A fee is charged once.**\n\n- (+) The fee is one unit.\n\n- (+) A refund returns the fee.\n\n**§ +cap A total never exceeds the cap.**\n";

/// Every address of `NOTE` but the fee's clause (a), marked once in its own span.
const REST: &str = "pub fn refund(total: u32) -> u32 {\n    // § FEE.b\n    total - 1\n}\n\npub fn capped(total: u32) -> u32 {\n    // § CAP\n    total.min(9)\n}\n";

struct Tree {
    dir: tempfile::TempDir,
    fee: String,
    cap: String,
}

impl Tree {
    /// A project with the laws of `NOTE` minted, `REST` as `src/lib.rs` unless `files` writes
    /// it, and each of `files` written with `FEE` and `CAP` standing for the ids.
    fn new(attrs: &str, files: &[(&str, &str)]) -> Self {
        let dir = tempdir().unwrap();
        install(dir.path(), attrs);
        write(dir.path(), "docs/decisions/fees.md", NOTE);
        run(dir.path(), &["fix", "--write"]);
        let note = read(dir.path(), "docs/decisions/fees.md");
        let ids: Vec<String> = note
            .split("id=\"")
            .skip(1)
            .map(|s| s[..9].to_string())
            .collect();
        let tree = Tree {
            dir,
            fee: ids[0].clone(),
            cap: ids[1].clone(),
        };
        if !files.iter().any(|(rel, _)| *rel == "src/lib.rs") {
            tree.put("src/lib.rs", REST);
        }
        for (rel, text) in files {
            tree.put(rel, text);
        }
        run(tree.path(), &["fix", "--write"]);
        tree
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn put(&self, rel: &str, text: &str) {
        write(
            self.path(),
            rel,
            &text.replace("FEE", &self.fee).replace("CAP", &self.cap),
        );
    }

    /// `rel` with `from` replaced by `to`, written back.
    fn edit(&self, rel: &str, from: &str, to: &str) {
        let text = read(self.path(), rel);
        assert!(text.contains(from), "{from} in {text}");
        write(self.path(), rel, &text.replacen(from, to, 1));
    }

    fn check_fails_with(&self, needle: &str) {
        run(self.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(needle));
    }
}

fn drifted(addr: &str) -> String {
    format!("§ {addr} changed since its pin")
}

/// The `§ one FEE.a` marker of `rel` pins `member`: an edit of it drifts the pin, and an edit of
/// `sibling`, the member after it, drifts nothing.
fn pins_member(rel: &str, code: &str, member: (&str, &str), sibling: (&str, &str)) {
    let tree = Tree::new("", &[(rel, code)]);
    run(tree.path(), &["check"]).success();
    tree.edit(rel, sibling.0, sibling.1);
    run(tree.path(), &["check"]).success();
    tree.edit(rel, member.0, member.1);
    tree.check_fails_with(&drifted(&format!("{}.a", tree.fee)));
}

#[test]
fn an_edit_of_the_statement_drifts_every_address_of_the_list_and_one_after_it_drifts_none() {
    let code = format!(
        "{REST}\npub fn charge(total: u32) -> u32 {{\n    let base = total * 2;\n    // § one FEE.a, CAP\n    let fee = base + 1;\n    let rest = 3;\n    fee + rest\n}}\n"
    );
    let tree = Tree::new("", &[("src/lib.rs", &code)]);
    let lib = read(tree.path(), "src/lib.rs");
    let list = lib.lines().find(|l| l.contains("§ one")).unwrap();
    assert_eq!(list.matches('@').count(), 2, "{list}");
    run(tree.path(), &["check"]).success();
    tree.edit("src/lib.rs", "let rest = 3;", "let rest = 4;");
    run(tree.path(), &["check"]).success();
    tree.edit("src/lib.rs", "let fee = base + 1;", "let fee = base + 2;");
    run(tree.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(drifted(&format!(
            "{}.a",
            tree.fee
        ))))
        .stdout(predicate::str::contains(drifted(&tree.cap)));
    run(
        tree.path(),
        &["accept", &format!("{}.a", tree.fee), "--write"],
    )
    .success();
    run(tree.path(), &["accept", &tree.cap, "--write"]).success();
    run(tree.path(), &["check"]).success();
}

#[test]
fn a_rust_field_variant_match_arm_and_argument_are_members() {
    pins_member(
        "src/config.rs",
        "pub struct Config {\n    // § one FEE.a\n    pub fee: u32,\n    pub rest: u32,\n}\n",
        ("pub fee: u32", "pub fee: u64"),
        ("pub rest: u32", "pub rest: u64"),
    );
    pins_member(
        "src/kind.rs",
        "pub enum Kind {\n    // § one FEE.a\n    Charged(u32),\n    Free(u32),\n}\n",
        ("Charged(u32)", "Charged(u64)"),
        ("Free(u32)", "Free(u64)"),
    );
    pins_member(
        "src/pick.rs",
        "pub fn pick(charged: bool) -> u32 {\n    match charged {\n        // § one FEE.a\n        true => 1,\n        false => 0,\n    }\n}\n",
        ("true => 1", "true => 2"),
        ("false => 0", "false => 3"),
    );
    pins_member(
        "src/total.rs",
        "pub fn total() -> u32 {\n    add(\n        // § one FEE.a\n        1,\n        4,\n    )\n}\n\nfn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n",
        ("        1,", "        2,"),
        ("        4,", "        5,"),
    );
}

#[test]
fn a_python_keyword_argument_dict_entry_and_class_attribute_are_members() {
    pins_member(
        "src/total.py",
        "def total():\n    return make(\n        # § one FEE.a\n        fee=1,\n        rest=4,\n    )\n",
        ("fee=1", "fee=2"),
        ("rest=4", "rest=5"),
    );
    pins_member(
        "src/limits.py",
        "LIMITS = {\n    # § one FEE.a\n    \"fee\": 1,\n    \"rest\": 4,\n}\n",
        ("\"fee\": 1", "\"fee\": 2"),
        ("\"rest\": 4", "\"rest\": 5"),
    );
    pins_member(
        "src/fees.py",
        "class Fees:\n    # § one FEE.a\n    fee = 1\n    rest = 4\n",
        ("fee = 1", "fee = 2"),
        ("rest = 4", "rest = 5"),
    );
}

#[test]
fn a_typescript_property_and_case_clause_are_members() {
    pins_member(
        "src/limits.ts",
        "export const limits = {\n  // § one FEE.a\n  fee: 1,\n  rest: 4,\n};\n",
        ("fee: 1", "fee: 2"),
        ("rest: 4", "rest: 5"),
    );
    pins_member(
        "src/pick.ts",
        "export function pick(k: string): number {\n  switch (k) {\n    // § one FEE.a\n    case \"fee\":\n      return 1;\n    case \"rest\":\n      return 4;\n  }\n  return 0;\n}\n",
        ("return 1;", "return 2;"),
        ("return 4;", "return 5;"),
    );
}

#[test]
fn a_markdown_one_marker_pins_the_block_element_below_it() {
    let tree = Tree::new(
        " docs=\"guide/**/*.md\"",
        &[
            (
                "src/lib.rs",
                &format!("{REST}\npub fn unit() -> u32 {{\n    // § FEE.a\n    1\n}}\n"),
            ),
            (
                "guide/fees.md",
                "# Fees\n\n<!-- § one FEE -->\nA fee is charged once.\n\n<!-- § CAP -->\nThe cap bounds a total.\n",
            ),
        ],
    );
    run(tree.path(), &["check"]).success();
    tree.edit("guide/fees.md", "The cap bounds", "The cap limits");
    tree.check_fails_with(&drifted(&tree.cap));
    run(tree.path(), &["accept", &tree.cap, "--write"]).success();
    run(tree.path(), &["check"]).success();
    tree.edit("guide/fees.md", "charged once", "charged one time");
    tree.check_fails_with(&drifted(&tree.fee));
}

/// `code` beside `REST`, with an extra function that marks the fee's clause (a) so only the
/// rule under test fails.
fn failing(code: &str, needle: &str) {
    let tree = Tree::new(
        "",
        &[(
            "src/lib.rs",
            &format!("{REST}\npub fn unit() -> u32 {{\n    // § FEE.a\n    1\n}}\n\n{code}"),
        )],
    );
    tree.check_fails_with(&needle.replace("FEE", &tree.fee).replace("CAP", &tree.cap));
}

#[test]
fn an_address_twice_in_one_list_fails() {
    failing(
        "pub fn charge() -> u32 {\n    // § one CAP, CAP\n    let x = 1;\n    x\n}\n",
        "§ CAP appears twice in one `§ one` list",
    );
}

#[test]
fn a_law_and_its_own_clause_in_one_list_fail() {
    failing(
        "pub fn charge() -> u32 {\n    // § one FEE, FEE.a\n    let x = 1;\n    x\n}\n",
        "§ FEE and its own clause § FEE.a share one `§ one` list",
    );
}

#[test]
fn an_end_that_names_a_one_marker_fails() {
    failing(
        "pub fn charge() -> u32 {\n    // § one CAP\n    let x = 1;\n    // § end CAP\n    x\n}\n",
        "`§ end CAP` closes a `§ one` marker",
    );
}

#[test]
fn a_one_marker_with_nothing_after_it_in_its_construct_fails() {
    failing(
        "pub fn charge() -> u32 {\n    let x = 1;\n    x\n    // § one CAP\n}\n",
        "`§ one` has no statement or member after it in its construct",
    );
}

#[test]
fn a_one_marker_and_another_marker_on_an_identical_span_fail() {
    failing(
        "pub fn charge() -> u32 {\n    let y = 2;\n    // § one CAP\n    {\n        // § FEE.b\n        let x = 1;\n        x + y\n    }\n}\n",
        "share one span",
    );
}

#[test]
fn a_one_marker_in_a_file_with_no_tested_grammar_fails() {
    let tree = Tree::new(
        "",
        &[
            (
                "src/lib.rs",
                &format!("{REST}\npub fn unit() -> u32 {{\n    // § FEE.a\n    1\n}}\n"),
            ),
            (
                "src/fee.go",
                "package fee\n\nfunc Fee() int {\n\t// § one CAP\n\treturn 1\n}\n",
            ),
        ],
    );
    tree.check_fails_with("src/fee.go:4: `§ one` needs a tested grammar");
}

#[test]
fn fix_mints_a_provisional_name_in_a_one_list() {
    let dir = tempdir().unwrap();
    install(dir.path(), "");
    write(dir.path(), "docs/decisions/fees.md", NOTE);
    write(
        dir.path(),
        "src/lib.rs",
        "pub fn charge(total: u32) -> u32 {\n    // § one +fee.a, +cap\n    let fee = total + 1;\n    fee\n}\n\npub fn refund(total: u32) -> u32 {\n    // § +fee.b\n    total - 1\n}\n",
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("provisional marker § +fee"))
        .stdout(predicate::str::contains("provisional marker § +cap"));
    run(dir.path(), &["fix", "--write"]).success();
    let lib = read(dir.path(), "src/lib.rs");
    let list = lib.lines().find(|l| l.contains("§ one")).unwrap();
    assert!(!list.contains('+'), "{list}");
    assert_eq!(list.matches('@').count(), 2, "{list}");
    run(dir.path(), &["check"]).success();
}

#[test]
fn removing_a_law_keeps_the_other_entries_of_a_one_list() {
    let code = format!(
        "{REST}\npub fn charge(total: u32) -> u32 {{\n    // § one FEE.a, CAP\n    let fee = total + 1;\n    fee\n}}\n"
    );
    let tree = Tree::new("", &[("src/lib.rs", &code)]);
    run(tree.path(), &["check"]).success();
    tree.edit(
        "docs/decisions/fees.md",
        "A total never exceeds the cap.",
        "~~A total never exceeds the cap.~~",
    );
    run(tree.path(), &["accept", &tree.cap, "--write"]).success();
    let lib = read(tree.path(), "src/lib.rs");
    let list = lib.lines().find(|l| l.contains("§ one")).unwrap();
    assert!(list.contains(&format!("§ one {}.a@", tree.fee)), "{list}");
    assert!(!list.contains(&tree.cap), "{list}");
}

#[test]
fn accept_of_a_reworded_law_rewrites_its_entry_in_a_one_list() {
    let code = format!(
        "{REST}\npub fn charge(total: u32) -> u32 {{\n    // § one FEE.a, CAP\n    let fee = total + 1;\n    fee\n}}\n"
    );
    let tree = Tree::new("", &[("src/lib.rs", &code)]);
    run(tree.path(), &["check"]).success();
    tree.edit(
        "docs/decisions/fees.md",
        "A total never exceeds the cap.",
        "A total stays within the cap.",
    );
    run(tree.path(), &["accept", &tree.cap, "--write"]).success();
    let note = read(tree.path(), "docs/decisions/fees.md");
    let new = note
        .split("id=\"")
        .nth(2)
        .map(|s| s[..9].to_string())
        .unwrap();
    assert_ne!(new, tree.cap);
    let lib = read(tree.path(), "src/lib.rs");
    let list = lib.lines().find(|l| l.contains("§ one")).unwrap();
    assert!(list.contains(&format!(", {new}@")), "{list}");
    run(tree.path(), &["check"]).success();
}
