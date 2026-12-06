//! `accept <id>` on a struck law takes its markers and keeps its text, wherever it runs, and
//! `compress <id>` abrogates a published strike, across a two-project workspace.
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

const BLOCK: &str = "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph.\n</silcrow>\n";

/// The root block of `workspace`: its guide, manual and readme are its public documentation.
const DOCS_BLOCK: &str = "<silcrow notes=\"docs/decisions/**/*.md\" docs=\"docs/guide.md docs/manual.md README.md\">\nGraph.\n</silcrow>\n";

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(["-c", "core.hooksPath=/dev/null"])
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

fn out(assert: &assert_cmd::assert::Assert) -> String {
    let o = assert.get_output();
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn head_id(dir: &Path, rel: &str, sentence: &str) -> String {
    let note = read(dir, rel);
    let line = note
        .lines()
        .find(|l| l.contains(sentence))
        .unwrap_or_else(|| panic!("no head `{sentence}` in {note}"));
    line.split("id=\"").nth(1).unwrap()[..9].to_string()
}

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "--no-verify", "-m", msg]);
}

/// Merge `branch` into `main` as a pull request would, and stay on `main`.
fn publish(dir: &Path, branch: &str) {
    git(dir, &["checkout", "-q", "main"]);
    git(dir, &["merge", "-q", "--no-ff", "--no-edit", branch]);
}

/// Every `(kind, address, old text)` of the laws of one status of `diff --json`.
fn group(dir: &Path, key: &str) -> Vec<(String, String, String)> {
    let assert = run(dir, &["diff", "--json"]).success();
    let json: serde_json::Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    let mut found = Vec::new();
    let laws = json["laws"].as_array().unwrap();
    for law in laws.iter().filter(|law| law["status"] == key) {
        let clauses = law["clauses"].as_array().unwrap();
        let changes = law["sentence"]["changes"].as_array().unwrap().iter().chain(
            clauses
                .iter()
                .flat_map(|c| c["changes"].as_array().unwrap()),
        );
        for change in changes {
            found.push((
                change["kind"].as_str().unwrap().to_string(),
                change["address"].as_str().unwrap().to_string(),
                change["old"].as_str().unwrap_or("").to_string(),
            ));
        }
    }
    found.sort();
    found
}

const RULES: &str = "docs/decisions/rules.md";
const LIB_NOTE: &str = "lib/docs/decisions/lib.md";

/// A root project and a `lib` project, committed on `main`. The root law `old` is published with
/// clauses (a) and (b), (b) with a table, an alias anchor from an accepted rewording, markers
/// and an explicit end in both projects, a cite link alone on its line, a doc mention, and in `lib` an
/// adoption of `old.a` and a qualified cite alone on its line. Returns `old`, its alias and the
/// id of `keep`, whose pin spans the marker of `old.a`.
fn workspace() -> (tempfile::TempDir, String, String, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", DOCS_BLOCK);
    write(root, "lib/AGENTS.md", BLOCK);
    write(
        root,
        RULES,
        "# Rules\n\n**§ +old The old rule holds.**\n\n- (a) First letter.\n\n- (b) Second letter.\n\n  | col | col |\n  | --- | --- |\n\n**§ +keep The kept rule holds.**\n\n- (a) Kept letter.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § +keep.a\n    let _ = keep();\n    // § +old.a\n    let _ = old();\n    // § end +old.a\n    let _ = more();\n}\n\npub fn other() {\n    // § +old.b\n    let _ = old_b();\n}\n",
    );
    write(
        root,
        "docs/guide.md",
        "# Guide\n\n- § +old\n\nRead § +keep.\n",
    );
    write(
        root,
        "docs/manual.md",
        "# Manual\n\n## Old\n\n<!-- § +old -->\nThe old rule.\n\n## Keep\n\n<!-- § +keep -->\nThe kept rule.\n",
    );
    write(root, LIB_NOTE, "# Lib\n\n**§ +lib The lib rule holds.**\n");
    write(
        root,
        "lib/src/lib.rs",
        "pub fn go() {\n    // § +lib\n    let _ = go();\n}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(&root.join("lib"), &["install", "--write"]).success();
    run(root, &["fix", "--all", "--write"]).success();
    let first = head_id(root, RULES, "The old rule holds.");
    write(
        root,
        "docs/decisions/other.md",
        &format!("# Other\n\n[{first}](rules.md#{first})\n\nWhy it matters.\n"),
    );
    commit(root, "init");
    git(root, &["checkout", "-q", "-b", "reword"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("The old rule holds.", "The old rule still holds."),
    );
    run(root, &["accept", &first, "--write"]).success();
    let old = head_id(root, RULES, "The old rule still holds.");
    let keep = head_id(root, RULES, "The kept rule holds.");
    assert!(read(root, RULES).contains(&format!("<a id=\"{first}\"></a>")));
    let lib_note = read(root, LIB_NOTE);
    write(
        root,
        LIB_NOTE,
        &format!("{lib_note}\n**§ .:{old}.a**\n\n- [.:{old}](../../{RULES}#{old})\n"),
    );
    let lib = read(root, "lib/src/lib.rs");
    write(
        root,
        "lib/src/lib.rs",
        &format!(
            "{lib}\npub fn q() {{\n    // § .:{old}.a\n    let _ = q();\n    // § end .:{old}.a\n}}\n"
        ),
    );
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    commit(root, "reword");
    publish(root, "reword");
    (dir, old, first, keep)
}

fn strike(root: &Path) {
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("The old rule still holds.", "~~The old rule still holds.~~"),
    );
}

/// The strike lands with `accept`, which takes the markers, and is published.
fn struck_and_published(root: &Path, old: &str) {
    git(root, &["checkout", "-q", "-b", "strike"]);
    strike(root);
    run(root, &["accept", old, "--write"]).success();
    let guide = read(root, "docs/guide.md");
    assert!(guide.contains(&format!("- ~~§ {old}~~")), "{guide}");
    run(root, &["check", "--all"]).success();
    commit(root, "strike");
    publish(root, "strike");
    git(root, &["checkout", "-q", "-b", "remove"]);
}

#[test]
fn accept_on_a_law_struck_on_the_branch_deletes_its_markers_and_keeps_its_text() {
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "strike"]);
    strike(root);
    let lib = read(root, "src/lib.rs");
    let keep_pin = lib
        .lines()
        .find(|l| l.contains(&format!("§ {keep}.a@")))
        .unwrap()
        .to_string();
    run(root, &["check", "--all"]).failure();
    let done = run(root, &["accept", &old, "--write"]).success();
    let said = out(&done);
    assert!(said.contains("Its struck text stays"), "{said}");
    assert!(
        said.contains(&format!("[.] REPIN src/lib.rs § {keep}.a")),
        "{said}"
    );
    let note = read(root, RULES);
    assert!(note.contains("~~The old rule still holds.~~"), "{note}");
    assert!(note.contains("- (b) Second letter."), "{note}");
    let lib = read(root, "src/lib.rs");
    assert_eq!(
        lib.lines().filter(|l| !l.contains(&format!("{keep}.a@"))).collect::<Vec<_>>().join("\n") + "\n",
        "pub fn run() {\n    let _ = keep();\n    let _ = old();\n    let _ = more();\n}\n\npub fn other() {\n    let _ = old_b();\n}\n"
    );
    assert!(
        !lib.contains(&keep_pin),
        "the pin around the removed marker is re-pinned: {lib}"
    );
    let lib_code = read(root, "lib/src/lib.rs");
    assert!(!lib_code.contains(&old), "{lib_code}");
    assert!(
        lib_code.contains("pub fn q() {\n    let _ = q();\n}\n"),
        "{lib_code}"
    );
    assert!(!read(root, LIB_NOTE).contains(&format!("**§ .:{old}.a**")));
    run(root, &["check", "--all"]).success();
    // The strike is not published, so the text stays whatever is asked again.
    let again = run(root, &["accept", &old, "--write"]).success();
    assert!(out(&again).contains("carries no marker"), "{}", out(&again));
    assert!(read(root, RULES).contains("~~The old rule still holds.~~"));
}

#[test]
fn compress_removes_a_published_strike_with_everything_that_only_existed_for_it() {
    let (dir, old, first, keep) = workspace();
    let root = dir.path();
    struck_and_published(root, &old);
    let done = run(root, &["compress", &old, "--write"]).success();
    assert!(
        out(&done).contains(&format!("✓ Compressed § {old}.")),
        "{}",
        out(&done)
    );
    let note = read(root, RULES);
    assert_eq!(
        note,
        format!("# Rules\n\n**§ <a id=\"{keep}\">{keep}</a> The kept rule holds.**\n\n- (a) Kept letter.\n")
    );
    assert_eq!(
        read(root, "docs/decisions/other.md"),
        "# Other\n\nWhy it matters.\n"
    );
    assert_eq!(
        read(root, "docs/guide.md"),
        format!("# Guide\n\n- ~~§ {old}~~\n\nRead § {keep}.\n")
    );
    let lib_note = read(root, LIB_NOTE);
    assert!(!lib_note.contains(&old), "{lib_note}");
    for rel in ["src/lib.rs", "lib/src/lib.rs", LIB_NOTE] {
        assert!(!read(root, rel).contains(&old), "{rel}");
    }
    run(root, &["check", "--all"]).success();
    let removed = group(root, "removed");
    let addresses: Vec<(&str, &str)> = removed
        .iter()
        .filter(|(kind, _, _)| kind == "removed")
        .map(|(kind, address, _)| (kind.as_str(), address.as_str()))
        .collect();
    let a = format!("{old}.a");
    let b = format!("{old}.b");
    assert_eq!(
        addresses,
        vec![
            ("removed", old.as_str()),
            ("removed", a.as_str()),
            ("removed", b.as_str()),
            ("removed", first.as_str()),
        ],
        "{removed:?}"
    );
    let text = |address: &str| {
        removed
            .iter()
            .find(|(kind, a, _)| kind == "removed" && a == address)
            .map(|(_, _, old)| old.clone())
            .unwrap()
    };
    assert_eq!(text(&old), "~~The old rule still holds.~~");
    assert!(
        text(&b).contains("| col | col |"),
        "the full last text: {removed:?}"
    );
    assert!(group(root, "retired").is_empty());
    assert!(group(root, "deleted").is_empty());
}

#[test]
fn compress_refuses_while_a_law_or_prose_cites_it_and_writes_nothing() {
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    struck_and_published(root, &old);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace(
            "- (a) Kept letter.",
            &format!("- (a) Kept letter.\n\n- (b) It replaces [{old}](rules.md#{old})."),
        ),
    );
    let lib_note = read(root, LIB_NOTE);
    write(
        root,
        LIB_NOTE,
        &format!("{lib_note}\nIt follows [.:{old}](../../{RULES}#{old}) for now.\n"),
    );
    let before: Vec<String> = [
        "src/lib.rs",
        RULES,
        LIB_NOTE,
        "docs/guide.md",
        "docs/decisions/other.md",
    ]
    .iter()
    .map(|rel| read(root, rel))
    .collect();
    let refused = run(root, &["compress", &old, "--write"]).failure();
    let said = out(&refused);
    assert!(
        said.contains(&format!("[.] {RULES}:16: § {keep} names it in its text")),
        "{said}"
    );
    assert!(
        said.contains("[lib] docs/decisions/lib.md:5: names it in prose."),
        "{said}"
    );
    let after: Vec<String> = [
        "src/lib.rs",
        RULES,
        LIB_NOTE,
        "docs/guide.md",
        "docs/decisions/other.md",
    ]
    .iter()
    .map(|rel| read(root, rel))
    .collect();
    assert_eq!(before, after);
}

#[test]
fn a_removed_id_is_never_minted_again() {
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    struck_and_published(root, &old);
    run(root, &["compress", &old, "--write"]).success();
    commit(root, "remove");
    publish(root, "remove");
    git(root, &["checkout", "-q", "-b", "again"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &format!("{note}\n**§ +back The old rule still holds.**\n"),
    );
    let refused = run(root, &["fix", "--write"]).failure();
    assert!(
        out(&refused).contains(&format!("§ +back mints {old}")),
        "{}",
        out(&refused)
    );
    assert!(
        out(&refused).contains("never comes back"),
        "{}",
        out(&refused)
    );
    write(
        root,
        RULES,
        &note.replace("The kept rule holds.", "The old rule still holds."),
    );
    let refused = run(root, &["accept", &keep, "--write"]).failure();
    assert!(
        out(&refused).contains(&format!("would remint to {old}")),
        "{}",
        out(&refused)
    );
    write(
        root,
        RULES,
        &note.replace("The kept rule holds.", "The old rule holds."),
    );
    // The first wording reminted with an alias anchor, then left with the law: frozen too.
    run(root, &["accept", &keep, "--write"]).failure();
}

#[test]
fn a_struck_clause_loses_its_markers_and_keeps_its_letter() {
    let (dir, old, _, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "clause"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("- (b) Second letter.", "- (b) ~~Second letter.~~"),
    );
    run(root, &["accept", &format!("{old}.b"), "--write"]).success();
    let lib = read(root, "src/lib.rs");
    assert!(!lib.contains(&format!("{old}.b")), "{lib}");
    assert!(lib.contains(&format!("§ {old}.a@")), "{lib}");
    assert!(read(root, RULES).contains("- (b) ~~Second letter.~~"));
    run(root, &["check", "--all"]).success();
}

#[test]
fn check_names_every_leftover_of_a_law_deleted_by_hand() {
    let (dir, old, first, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "hand"]);
    let note = read(root, RULES);
    let head = note.lines().find(|l| l.contains(&old)).unwrap().to_string();
    let left = note
        .replace(&format!("{head}\n"), &format!("<a id=\"{first}\"></a>\n"))
        .replace("- (a) First letter.", "")
        .replace("- (b) Second letter.", "- (b) **Retired.**");
    write(root, RULES, &left);
    let failed = run(root, &["check", "--all"]).failure();
    let said = out(&failed);
    for leftover in [
        format!("[.] {RULES}:3: an alias anchor outside a law head"),
        format!("[.] {RULES}:7: a struck clause or a tombstone that no law holds"),
        format!("[.] src/lib.rs:4: `{old}.a` points to a target that was never declared"),
        format!("[.] src/lib.rs:11: `{old}.b` points to a target that was never declared"),
        format!(
            "[.] docs/decisions/other.md:3: `{old}` points to a target that was never declared"
        ),
        format!("[.] docs/guide.md:3: `{old}` points to a target that was never declared"),
        format!("[lib] src/lib.rs:7: `.:{old}.a` points to a target that was never declared"),
        format!(
            "[lib] docs/decisions/lib.md:5: § .:{old}.a adopts what project `.` never declared"
        ),
        format!(
            "[lib] docs/decisions/lib.md:7: `.:{old}` points to a target that was never declared"
        ),
    ] {
        assert!(said.contains(&leftover), "{leftover}\n{said}");
    }
    let lib = read(root, "src/lib.rs");
    let marker = lib
        .lines()
        .find(|l| l.contains(&format!("§ {old}.a@")))
        .unwrap();
    write(root, "src/lib.rs", &lib.replace(&format!("{marker}\n"), ""));
    let failed = run(root, &["check"]).failure();
    let end = format!("src/lib.rs:5: `§ end {old}.a` closes no marker of {old}.a above it");
    assert!(out(&failed).contains(&end), "{}", out(&failed));
}

#[test]
fn a_cite_link_in_a_documentation_file_resolves_and_holds_a_removal() {
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    struck_and_published(root, &old);
    let guide = read(root, "docs/guide.md");
    write(
        root,
        "docs/guide.md",
        &format!("{guide}\n- [{old}](decisions/rules.md#{old})\n\nIt replaced [{old}.a](decisions/rules.md#{old}).\n\nSee [the structure](decisions/rules.md#structure).\n"),
    );
    write(
        root,
        "README.md",
        "# Readme\n\nRead [hzzzzzzzz](docs/decisions/rules.md#hzzzzzzzz).\n",
    );
    let failed = run(root, &["check"]).failure();
    let said = out(&failed);
    assert!(
        said.contains("README.md:3: `hzzzzzzzz` points to a target that was never declared"),
        "{said}"
    );
    assert!(!said.contains("structure"), "{said}");
    write(root, "README.md", "# Readme\n");
    run(root, &["check", "--all"]).success();
    let refused = run(root, &["compress", &old, "--write"]).failure();
    let said = out(&refused);
    assert!(
        said.contains("[.] docs/guide.md:9: names it in prose."),
        "{said}"
    );
    let guide = read(root, "docs/guide.md");
    write(
        root,
        "docs/guide.md",
        &guide.replace(
            &format!("It replaced [{old}.a](decisions/rules.md#{old}).\n\n"),
            "",
        ),
    );
    run(root, &["compress", &old, "--write"]).success();
    let guide = read(root, "docs/guide.md");
    assert!(!guide.contains(&format!("[{old}]")), "{guide}");
    assert!(guide.contains(&format!("- ~~§ {old}~~")), "{guide}");
    assert!(guide.contains(&format!("Read § {keep}.")), "{guide}");
    run(root, &["check", "--all"]).success();
}

#[test]
fn a_removed_id_written_by_hand_or_under_a_moved_docs_base_is_refused() {
    let (dir, old, _, _) = workspace();
    let root = dir.path();
    struck_and_published(root, &old);
    run(root, &["compress", &old, "--write"]).success();
    commit(root, "remove");
    publish(root, "remove");
    git(root, &["checkout", "-q", "-b", "hand"]);
    let note = read(root, RULES);
    let hand = format!("{note}\n**§ <a id=\"{old}\">{old}</a> The old rule still holds.**\n");
    write(root, RULES, &hand);
    let refused = run(root, &["fix"]).failure();
    assert!(
        out(&refused).contains(&format!("§ {old} is declared")),
        "{}",
        out(&refused)
    );
    commit(root, "hand");
    let failed = run(root, &["check", "--base", "main"]).failure();
    assert!(
        out(&failed).contains(&format!("§ {old} is declared, and a removed law carried")),
        "{}",
        out(&failed)
    );
    // In CI, the merge target the forge names is the point, and a taken id still fails there.
    git(root, &["update-ref", "refs/remotes/origin/main", "main"]);
    let failed = common::silcrow()
        .current_dir(root)
        .env("CI", "true")
        .env("GITHUB_BASE_REF", "main")
        .args(["check"])
        .assert()
        .failure();
    assert!(
        out(&failed).contains(&format!("§ {old} is declared, and a removed law carried")),
        "{}",
        out(&failed)
    );
    git(root, &["checkout", "-q", "main"]);
    git(root, &["mv", "docs", "doc"]);
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replace("notes=\"docs/decisions/", "notes=\"doc/decisions/"),
    );
    commit(root, "move docs");
    let moved = RULES.replacen("docs/", "doc/", 1);
    write(
        root,
        &moved,
        &format!("{note}\n**§ +back The old rule still holds.**\n"),
    );
    let refused = run(root, &["fix"]).failure();
    assert!(
        out(&refused).contains(&format!("§ +back mints {old}")),
        "{}",
        out(&refused)
    );
}

#[test]
fn an_alias_anchor_is_a_taken_id() {
    let (dir, old, first, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "again"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &format!("{note}\n**§ +back The old rule holds.**\n\n- (a) Again.\n"),
    );
    let refused = run(root, &["fix", "--write"]).failure();
    assert!(
        out(&refused).contains(&format!(
            "§ +back mints {first}, an alias anchor of § {old}"
        )),
        "{}",
        out(&refused)
    );
    write(
        root,
        RULES,
        &format!("{note}\n**§ <a id=\"{first}\">{first}</a> The old rule holds.**\n"),
    );
    let failed = run(root, &["check"]).failure();
    assert!(
        out(&failed).contains(&format!("§ {first} is an alias anchor of § {old}")),
        "{}",
        out(&failed)
    );
    write(
        root,
        RULES,
        &note.replace("The kept rule holds.", "The old rule holds."),
    );
    let keep = head_id(root, RULES, "The old rule holds.");
    let refused = run(root, &["accept", &keep, "--write"]).failure();
    assert!(
        out(&refused).contains(&format!("would remint to {first}, an alias anchor")),
        "{}",
        out(&refused)
    );
}

#[test]
fn a_letter_the_published_history_held_is_never_given_again() {
    let (dir, old, _, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "drop"]);
    let note = read(root, RULES);
    let dropped = note.replace(
        "- (b) Second letter.\n\n  | col | col |\n  | --- | --- |\n",
        "",
    );
    assert_ne!(dropped, note);
    write(root, RULES, &dropped);
    let lib = read(root, "src/lib.rs");
    let marker = lib
        .lines()
        .find(|l| l.contains(&format!("§ {old}.b@")))
        .unwrap();
    write(root, "src/lib.rs", &lib.replace(&format!("{marker}\n"), ""));
    run(root, &["check"]).success();
    let failed = run(root, &["check", "--base", "main"]).failure();
    assert!(
        out(&failed).contains(&format!("§ {old}.b was written at")),
        "{}",
        out(&failed)
    );
    commit(root, "drop");
    publish(root, "drop");
    git(root, &["checkout", "-q", "-b", "add"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace(
            "- (a) First letter.\n",
            "- (a) First letter.\n\n- (+) Third letter.\n",
        ),
    );
    run(root, &["fix", "--write"]).success();
    assert!(
        read(root, RULES).contains("- (c) Third letter."),
        "{}",
        read(root, RULES)
    );
}

#[test]
fn a_removed_id_stays_taken_after_its_project_moves() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(root, "svc/AGENTS.md", BLOCK);
    let gone = "**§ +gone The service retries.**\n";
    write(root, "svc/docs/decisions/n.md", &format!("# N\n\n{gone}"));
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(&root.join("svc"), &["install", "--write"]).success();
    run(root, &["fix", "--all", "--write"]).success();
    let id = head_id(root, "svc/docs/decisions/n.md", "The service retries.");
    commit(root, "declare");
    write(
        root,
        "svc/docs/decisions/n.md",
        "# N\n\n**§ +kept Other.**\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "remove");
    git(root, &["mv", "svc", "moved"]);
    commit(root, "move on main");
    let note = read(root, "moved/docs/decisions/n.md");
    write(
        root,
        "moved/docs/decisions/n.md",
        &format!("{note}\n{gone}"),
    );
    let refused = run(root, &["fix", "--all"]).failure();
    assert!(
        out(&refused).contains(&format!("§ +gone mints {id}")),
        "{}",
        out(&refused)
    );
    write(root, "moved/docs/decisions/n.md", &note);
    git(root, &["checkout", "-q", "-b", "work"]);
    git(root, &["mv", "moved", "again"]);
    commit(root, "move on the branch");
    write(
        root,
        "again/docs/decisions/n.md",
        &format!("{note}\n{gone}"),
    );
    let refused = run(root, &["fix", "--all"]).failure();
    assert!(
        out(&refused).contains(&format!("§ +gone mints {id}")),
        "{}",
        out(&refused)
    );
}

#[test]
fn accept_keeps_a_published_strike_on_a_branch_and_on_main() {
    let (dir, old, _, _) = workspace();
    let root = dir.path();
    struck_and_published(root, &old);
    let note = read(root, RULES);
    let again = run(root, &["accept", &old, "--write"]).success();
    assert!(
        out(&again).contains("Its struck text stays"),
        "{}",
        out(&again)
    );
    assert_eq!(read(root, RULES), note);
    git(root, &["checkout", "-q", "main"]);
    let on_main = run(root, &["accept", &old, "--write"]).success();
    assert!(
        out(&on_main).contains("carries no marker"),
        "{}",
        out(&on_main)
    );
    assert_eq!(read(root, RULES), note);
    run(root, &["check", "--all"]).success();
}

#[test]
fn accept_keeps_a_law_born_and_struck_on_the_branch() {
    let (dir, _, _, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "born"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &format!("{note}\n**§ +born A rule born here holds.**\n"),
    );
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &format!("{lib}\npub fn born() {{\n    // § +born\n    let _ = born();\n}}\n"),
    );
    run(root, &["fix", "--write"]).success();
    let born = head_id(root, RULES, "A rule born here holds.");
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("A rule born here holds.", "~~A rule born here holds.~~"),
    );
    run(root, &["accept", &born, "--write"]).success();
    assert!(read(root, RULES).contains("~~A rule born here holds.~~"));
    assert!(!read(root, "src/lib.rs").contains(&born));
    run(root, &["check", "--all"]).success();
}

#[test]
fn accept_keeps_a_struck_law_with_no_published_tree() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(root, RULES, "# Rules\n\n**§ +gone The rule holds.**\n");
    write(
        root,
        "src/lib.rs",
        "pub fn go() {\n    // § +gone\n    let _ = go();\n}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    let gone = head_id(root, RULES, "The rule holds.");
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("The rule holds.", "~~The rule holds.~~"),
    );
    run(root, &["accept", &gone, "--write"]).success();
    assert!(read(root, RULES).contains("~~The rule holds.~~"));
    assert!(!read(root, "src/lib.rs").contains(&gone));
}

#[test]
fn accept_unmarks_a_struck_address_among_others() {
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "many"]);
    strike(root);
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace("let _ = keep();", "let _ = keep2();"),
    );
    run(root, &["accept", &old, &format!("{keep}.a"), "--write"]).success();
    assert!(read(root, RULES).contains("~~The old rule still holds.~~"));
    assert!(!read(root, "src/lib.rs").contains(&old));
    run(root, &["check", "--all"]).success();
}

#[test]
fn compress_tombstones_a_published_struck_clause() {
    let (dir, old, _, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "clause"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("- (b) Second letter.", "- (b) ~~Second letter.~~"),
    );
    let b = format!("{old}.b");
    run(root, &["accept", &b, "--write"]).success();
    let refused = run(root, &["compress", &b, "--write"]).failure();
    assert!(
        out(&refused).contains("does not hold the strike yet"),
        "{}",
        out(&refused)
    );
    commit(root, "strike b");
    publish(root, "clause");
    git(root, &["checkout", "-q", "-b", "compress"]);
    run(root, &["compress", &b, "--write"]).success();
    let note = read(root, RULES);
    assert!(note.contains("- (b) **Retired.**"), "{note}");
    assert!(!note.contains("| col | col |"), "{note}");
    assert!(note.contains("- (a) First letter."), "{note}");
    run(root, &["check", "--all"]).success();
}

#[test]
fn compress_refuses_an_active_or_unpublished_address_and_writes_nothing() {
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "early"]);
    strike(root);
    run(root, &["accept", &old, "--write"]).success();
    let note = read(root, RULES);
    let refused = run(root, &["compress", &old, &keep, "--write"]).failure();
    let said = out(&refused);
    assert!(
        said.contains(&format!(
            "§ {old} is struck, and the published tree, the fork point with the default branch, does not hold the strike yet: commit the strike on the default branch, and on a branch take that commit in, before `compress`."
        )),
        "{said}"
    );
    assert!(said.contains(&format!("§ {keep} is active")), "{said}");
    assert_eq!(read(root, RULES), note);
}

#[test]
fn squash_leaves_a_published_struck_clause_as_written() {
    let (dir, old, _, _) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "clause"]);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("- (b) Second letter.", "- (b) ~~Second letter.~~"),
    );
    run(root, &["accept", &format!("{old}.b"), "--write"]).success();
    let struck = read(root, RULES);
    run(root, &["squash", "--write"]).success();
    assert_eq!(read(root, RULES), struck);
}

#[test]
fn accept_of_two_struck_laws_cuts_a_doc_marker_and_a_mention_in_one_file_in_one_write() {
    // § a74wk4ecd.d@taa1w
    let (dir, old, _, keep) = workspace();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "strike"]);
    let manual = read(root, "docs/manual.md");
    write(
        root,
        "docs/manual.md",
        &manual.replace(
            "The old rule.\n",
            &format!("The old rule.\n\nSee § {keep}.\n"),
        ),
    );
    strike(root);
    let note = read(root, RULES);
    write(
        root,
        RULES,
        &note.replace("The kept rule holds.", "~~The kept rule holds.~~"),
    );
    run(root, &["accept", &old, &keep, "--write"]).success();
    assert_eq!(
        read(root, "docs/manual.md"),
        format!("# Manual\n\n## Old\n\nThe old rule.\n\nSee ~~§ {keep}~~.\n\n## Keep\n\nThe kept rule.\n")
    );
    let guide = read(root, "docs/guide.md");
    assert!(guide.contains(&format!("- ~~§ {old}~~")), "{guide}");
    assert!(guide.contains(&format!("Read ~~§ {keep}~~.")), "{guide}");
    run(root, &["check", "--all"]).success();
}
