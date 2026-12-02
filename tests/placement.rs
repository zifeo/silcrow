//! What `diff` shows under a new or moved pin to judge where its marker sits, and the one
//! placement item that holds the pins only annotations moved.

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

fn run(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    common::silcrow().current_dir(dir).args(args).assert()
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn json(dir: &Path) -> serde_json::Value {
    let out = run(dir, &["diff", "--json"]).success();
    serde_json::from_slice(&out.get_output().stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.get_output().stdout)))
}

fn markdown(dir: &Path) -> String {
    let out = run(dir, &["diff", "--md"]).success();
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

const LIB: &str = concat!(
    "pub fn pay(amount: u32, account: &Account) -> Result<(), String> {\n",
    "    // § +limit.a\n",
    "    let limit = account.limit();\n",
    "    check(amount, limit)?;\n",
    "    log(amount);\n",
    "    Ok(())\n",
    "}\n",
    "\n",
    "fn check(amount: u32, limit: u32) -> Result<(), String> {\n",
    "    if amount > limit {\n",
    "        return Err(\"over\".into());\n",
    "    }\n",
    "    Ok(())\n",
    "}\n",
    "\n",
    "pub fn refuse(amount: u32, account: &Account) -> String {\n",
    "    match pay(amount, account) {\n",
    "        Ok(()) => \"ok\".into(),\n",
    "        Err(e) => e,\n",
    "    }\n",
    "}\n",
    "\n",
    "pub struct Account;\n",
    "impl Account {\n",
    "    pub fn limit(&self) -> u32 {\n",
    "        5\n",
    "    }\n",
    "}\n",
    "\n",
    "fn log(_: u32) {}\n",
);

/// A law whose clause (a) marks `pay` from the binding of the limit on, committed on `main`,
/// and the id `fix` minted for it.
fn paid_tree(lib: &str) -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/pay.md",
        "## Pay\n\n**§ +limit A payment over the limit is refused.**\n\n- (+) The limit is the account's own.\n",
    );
    write(root, "src/lib.rs", lib);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "init"]);
    let note = read(root, "docs/decisions/pay.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

/// The texts of one placement list.
fn texts(list: &serde_json::Value) -> Vec<String> {
    list["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["text"].as_str().unwrap().to_string())
        .collect()
}

/// The pins of every place of every law, with the law's id.
fn pins(out: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut found = Vec::new();
    for law in out["laws"].as_array().unwrap() {
        let parts = std::iter::once(&law["sentence"]).chain(law["clauses"].as_array().unwrap());
        for part in parts {
            for location in part["locations"].as_array().unwrap() {
                found.extend(location["pins"].as_array().unwrap().iter().cloned());
            }
        }
    }
    found
}

/// A `§ end` written right under the binding narrows the pin to the binding alone, and no code
/// changed: the pin leaves its law and folds into the placement item, which names the code
/// that left its read and the next line that uses the limit.
#[test]
fn an_early_end_folds_into_the_placement_item_with_what_left_and_the_use_after() {
    let (dir, id) = paid_tree(LIB);
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        &read(root, "src/lib.rs").replace(
            "    let limit = account.limit();\n",
            &format!("    let limit = account.limit();\n    // § end {id}.a\n"),
        ),
    );
    let out = json(root);
    assert_eq!(out["laws"].as_array().unwrap().len(), 0, "{out}");
    let placed = out["placement"].as_array().unwrap();
    assert_eq!(placed.len(), 1, "{out}");
    assert_eq!(placed[0]["address"], format!("{id}.a"));
    let placement = &placed[0]["placement"];
    let left = texts(&placement["left"]);
    assert!(
        left.contains(&"check(amount, limit)?;".to_string()),
        "{left:?}"
    );
    assert!(
        left.contains(&"the body of `check`".to_string()),
        "{left:?}"
    );
    assert_eq!(texts(&placement["uses"]), ["check(amount, limit)?;"]);
    assert_eq!(placement["uses"]["lines"][0]["line"], 5);
    let md = markdown(root);
    assert!(md.contains("## Placement"), "{md}");
    assert!(md.contains("1 pin moved only through annotations."), "{md}");
    assert!(
        md.contains("* Used after its span: `src/lib.rs:5` `check(amount, limit)?;`."),
        "{md}"
    );
}

/// A narrowing that also edits the code it cut out of the span is no annotation-only move: it
/// stays a drift under its law, with its placement under the pin.
#[test]
fn a_narrowing_that_edits_the_code_it_cut_out_stays_under_its_law() {
    let (dir, id) = paid_tree(LIB);
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        &read(root, "src/lib.rs").replace(
            "    let limit = account.limit();\n    check(amount, limit)?;\n",
            &format!("    let limit = account.limit();\n    // § end {id}.a\n    check(amount, limit + 1)?;\n"),
        ),
    );
    let out = json(root);
    assert_eq!(out["placement"].as_array().unwrap().len(), 0, "{out}");
    let pins = pins(&out);
    assert_eq!(pins.len(), 1, "{out}");
    let uses = texts(&pins[0]["placement"]["uses"]);
    assert_eq!(uses, ["check(amount, limit + 1)?;"], "{out}");
}

/// A marker moved to another function reads other code: it stays a drift under its law, never
/// folds.
#[test]
fn a_marker_moved_to_another_function_stays_under_its_law() {
    let (dir, id) = paid_tree(LIB);
    let root = dir.path();
    let marker = read(root, "src/lib.rs")
        .lines()
        .find(|l| l.contains(&format!("§ {id}.a")))
        .unwrap()
        .to_string();
    let moved = read(root, "src/lib.rs")
        .replace(&format!("{marker}\n"), "")
        .replace(
            "    match pay(amount, account) {\n",
            &format!("{marker}\n    match pay(amount, account) {{\n"),
        );
    write(root, "src/lib.rs", &moved);
    let out = json(root);
    assert_eq!(out["placement"].as_array().unwrap().len(), 0, "{out}");
    assert_eq!(pins(&out).len(), 1, "{out}");
}

/// A code edit inside the span keeps the pin under its law, and its placement names the
/// caller of `pay`, whose result the span reaches, and the method it calls on a value, which
/// it follows to no body.
#[test]
fn a_code_edit_shows_the_callers_and_the_calls_it_does_not_follow() {
    let (dir, _) = paid_tree(LIB);
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        &read(root, "src/lib.rs").replace("    log(amount);\n", "    log(amount + 1);\n"),
    );
    let out = json(root);
    assert_eq!(out["placement"].as_array().unwrap().len(), 0, "{out}");
    let pins = pins(&out);
    let placement = &pins[0]["placement"];
    assert_eq!(
        texts(&placement["callers"]),
        ["match pay(amount, account) {"],
        "{out}"
    );
    assert_eq!(
        texts(&placement["unread"]),
        ["`limit`, declared at src/lib.rs:25"],
        "{out}"
    );
    let md = markdown(root);
    assert!(
        md.contains(
            "* Calls its function in its file: `src/lib.rs:17` `match pay(amount, account) {`."
        ),
        "{md}"
    );
}

/// A new `§ one` pin on a binding read by eight later lines shows the first five uses and counts the
/// other three.
#[test]
fn a_list_shows_five_lines_and_counts_the_rest() {
    let (dir, id) = paid_tree(LIB);
    let root = dir.path();
    let uses: String = (1..=8)
        .map(|n| format!("    log(total + {n});\n"))
        .collect();
    let lib = format!(
        "{}\npub fn sum(amount: u32) {{\n    // § one {id}\n    let total = amount * 2;\n{uses}}}\n",
        read(root, "src/lib.rs")
    );
    write(root, "src/lib.rs", &lib);
    let out = json(root);
    let pin = pins(&out)
        .into_iter()
        .find(|p| p["placement"]["uses"]["more"].as_u64().is_some())
        .unwrap_or_else(|| panic!("{out}"));
    let uses = &pin["placement"]["uses"];
    assert_eq!(uses["lines"].as_array().unwrap().len(), 5, "{out}");
    assert_eq!(uses["more"], 3, "{out}");
    let md = markdown(root);
    assert!(md.contains("; and 3 more."), "{md}");
}

/// Two pins that `end` lines narrowed in one change, beside a new skip mark, with no code edit,
/// are two entries of one placement item.
#[test]
fn pins_only_annotations_moved_share_one_placement_item() {
    let lib = LIB.replace(
        "    if amount > limit {\n",
        "    // § +limit\n    if amount > limit {\n",
    );
    let (dir, id) = paid_tree(&lib);
    let root = dir.path();
    let edited = read(root, "src/lib.rs")
        .replace(
            "    let limit = account.limit();\n",
            &format!(
                "    let limit = account.limit();\n    // § end {id}.a\n    // silcrow:skip\n"
            ),
        )
        .replace(
            "        return Err(\"over\".into());\n    }\n",
            &format!("        return Err(\"over\".into());\n    }}\n    // § end {id}\n"),
        );
    write(root, "src/lib.rs", &edited);
    let out = json(root);
    let placed = out["placement"].as_array().unwrap();
    let addresses: Vec<&str> = placed
        .iter()
        .map(|p| p["address"].as_str().unwrap())
        .collect();
    assert_eq!(addresses, [id.clone(), format!("{id}.a")], "{out}");
    assert_eq!(out["laws"].as_array().unwrap().len(), 0, "{out}");
}
