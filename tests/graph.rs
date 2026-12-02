use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

mod common;

/// A CI job skips the hook probe, and these tests read it.
fn com() -> Command {
    let mut com = common::silcrow();
    com.env_remove("CI");
    com
}

fn project_tree() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
    fs::write(
        dir.path().join("AGENTS.md"),
        "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph: silcrow check. Skill: silcrow skill.\n</silcrow>\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("docs/decisions/graph.md"),
        "## Runtime without us\n\n**§ kwk5d4ekm The workload fails open.**\n- (a) Retry for 30s.\n- (b) Never fail closed.\n- (c) Extra duty.\n",
    )
    .unwrap();
    dir
}

#[test]
fn list_shows_law() {
    let dir = project_tree();
    com()
        .current_dir(dir.path())
        .arg("list")
        .assert()
        .success()
        .stdout(predicates::str::contains("The workload fails open."));
}

#[test]
fn list_long_shows_lettered_clauses() {
    let dir = project_tree();
    com()
        .current_dir(dir.path())
        .args(["list", "--long", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"letter\": \"a\""))
        .stdout(predicates::str::contains("\"letter\": \"b\""))
        .stdout(predicates::str::contains("\"letter\": \"c\""))
        .stdout(predicates::str::contains("kwk5d4ekm.1").not())
        .stdout(predicates::str::contains("kwk5d4ekm.2").not());
}

#[test]
fn list_two_markers_make_two_laws() {
    let dir = project_tree();
    fs::write(
        dir.path().join("docs/decisions/two.md"),
        "## Two laws\n\n**§ abcdefgh1 First.**\n**§ abcdefgh2 Second.**\n",
    )
    .unwrap();
    com()
        .current_dir(dir.path())
        .arg("list")
        .assert()
        .success()
        .stdout(predicates::str::contains("abcdefgh1"))
        .stdout(predicates::str::contains("abcdefgh2"))
        .stderr(predicates::str::contains("warning").not());
}

#[test]
fn list_walks_subfolder() {
    let dir = project_tree();
    fs::create_dir_all(dir.path().join("docs/decisions/cli")).unwrap();
    fs::write(
        dir.path().join("docs/decisions/cli/list.md"),
        "**§ xyzabcde1 Nested law.**\n",
    )
    .unwrap();
    com()
        .current_dir(dir.path())
        .args(["list", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains("xyzabcde1"))
        .stdout(predicates::str::contains("cli/list.md"));
}

fn git(dir: &std::path::Path, args: &[&str]) {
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

/// A tree whose graph is closed, committed on `main`: `diff` refuses anything less.
fn closed_tree() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(
        dir.path().join("docs/decisions/graph.md"),
        "## Runtime without us\n\n**§ +workload The workload fails open.**\n\n- (a) Retry for 30s.\n\n- (b) Never fail closed.\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("src/lib.rs"),
        "pub fn run() {\n    // § +workload.a\n    retry();\n}\n\npub fn halt() {\n    // § +workload.b\n    retry();\n}\n\npub fn extra() {\n    retry();\n}\n\nfn retry() {}\n",
    )
    .unwrap();
    git(dir.path(), &["init", "-b", "main", "--template="]);
    com()
        .current_dir(dir.path())
        .args(["install", "--write"])
        .assert()
        .success();
    com()
        .current_dir(dir.path())
        .args(["fix", "--write"])
        .assert()
        .success();
    com()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .success();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "--no-verify", "-m", "init"]);
    let note = fs::read_to_string(dir.path().join("docs/decisions/graph.md")).unwrap();
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

fn add_landed_clause(dir: &std::path::Path, id: &str) {
    let note = dir.join("docs/decisions/graph.md");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, format!("{text}\n- (d) New clause.\n")).unwrap();
    let lib = dir.join("src/lib.rs");
    let text = fs::read_to_string(&lib).unwrap();
    fs::write(
        &lib,
        text.replace(
            "pub fn extra() {\n",
            &format!("pub fn extra() {{\n    // § {id}.d\n"),
        ),
    )
    .unwrap();
    com()
        .current_dir(dir)
        .args(["fix", "--write"])
        .assert()
        .success();
    com().current_dir(dir).arg("check").assert().success();
}

#[test]
fn diff_names_the_errors_of_a_broken_graph_first_and_still_reviews() {
    let (dir, id) = closed_tree();
    let note = dir.path().join("docs/decisions/graph.md");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, format!("{text}\n- (d) Unlanded.\n")).unwrap();
    com()
        .current_dir(dir.path())
        .args(["diff", "--md"])
        .assert()
        .success()
        .stderr(predicates::str::contains(
            "silcrow: the graph is broken (1 error(s)), so the review leaves out what they keep it from reading.",
        ))
        .stderr(predicates::str::contains("  ERR docs/decisions/graph.md"))
        .stdout(predicates::str::contains(format!("## § {id}")));
    com()
        .current_dir(dir.path())
        .args(["log", &id])
        .assert()
        .failure()
        .stderr(predicates::str::contains("the graph is broken"));
}

#[test]
fn diff_reads_a_drifted_pin() {
    let (dir, id) = closed_tree();
    let lib = dir.path().join("src/lib.rs");
    let text = fs::read_to_string(&lib).unwrap();
    fs::write(&lib, text.replacen("retry();", "retry();\n    retry();", 1)).unwrap();
    com()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .failure()
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`, then accept it with the other drifts you read"
        )));
    com()
        .current_dir(dir.path())
        .args(["diff", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!(
            "\"address\": \"{id}.a\""
        )))
        .stdout(predicates::str::contains("\"kind\": \"drift\""))
        .stdout(predicates::str::contains("retry();\\n    retry();"))
        .stdout(predicates::str::contains("\"new\": \"Retry for 30s.\""));
    com()
        .current_dir(dir.path())
        .args(["log", &id])
        .assert()
        .failure()
        .stderr(predicates::str::contains("the graph is broken"));
}

#[test]
fn check_is_quiet_unless_verbose() {
    let (dir, id) = closed_tree();
    com()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "✓ Graph is closed. 2 reference(s) resolved, 0 error(s), 0 warning(s).",
        ))
        .stdout(predicates::str::contains("OK").not())
        .stdout(predicates::str::contains("no documentation marker").not());
    com()
        .current_dir(dir.path())
        .args(["check", "--verbose"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!("OK  {id}.a")))
        .stdout(predicates::str::contains("ABS").not())
        .stdout(predicates::str::contains("WRN").not())
        .stdout(predicates::str::contains("optional").not());
    edit(dir.path(), "AGENTS.md", " docs=\"\"", " docs=\"README.md\"");
    run(dir.path(), &["check"]).success();
    edit(dir.path(), "docs/decisions/graph.md", "**§ <a", "**§! <a");
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "docs/decisions/graph.md:3: § {id} has no documentation marker"
        )));
    write(
        dir.path(),
        "README.md",
        &format!("# Guide\n\n<!-- § {id}.a -->\nIt retries for thirty seconds.\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicates::str::contains(
            "0 error(s), 0 warning(s), doc 1 verified.\n",
        ))
        .stdout(predicates::str::contains("ABS").not());
}

#[test]
fn a_marker_twice_in_one_span_fails() {
    let (dir, id) = closed_tree();
    let lib = dir.path().join("src/lib.rs");
    let text = fs::read_to_string(&lib).unwrap();
    fs::write(
        &lib,
        text.replacen(
            "    retry();",
            &format!("    {{\n        // § {id}.a\n        retry();\n    }}"),
            1,
        ),
    )
    .unwrap();
    com()
        .current_dir(dir.path())
        .args(["fix", "--write"])
        .assert()
        .success();
    com()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {id}.a has two markers in one span, again at line 4."
        )));
}

#[test]
fn a_repo_without_a_block_is_not_installed() {
    let dir = tempdir().unwrap();
    git(dir.path(), &["init", "-b", "main", "--template="]);
    for args in [&["check"][..], &["check", "--all"], &["list"], &["diff"]] {
        com()
            .current_dir(dir.path())
            .args(args)
            .assert()
            .failure()
            .stderr(predicates::str::contains(
                "Silcrow is not installed here: no `AGENTS.md` carries a Silcrow block. Run `silcrow install`.",
            ))
            .stderr(predicates::str::contains("differs from this binary").not());
    }
}

#[test]
fn a_drift_in_a_file_with_no_tested_grammar_names_its_stretch_or_its_text() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(
        root,
        "src/pay.go",
        &format!(
            "package pay\n\nfunc Pay() int {{\n\t// § {id}.a\n\treturn 1\n\t// § end {id}.a\n}}\n"
        ),
    );
    com()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-qm", "go"]);
    let pinned = read(root, "src/pay.go");
    write(root, "src/pay.go", &pinned.replace("return 1", "return 2"));
    com()
        .current_dir(root)
        .arg("check")
        .assert()
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/pay.go:4: § {id}.a changed since its pin"
        )))
        .stdout(predicates::str::contains(
            ": its stretch reads otherwise since the last commit that held this pin.",
        ));
    write(root, "src/pay.go", &pinned);
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Retry for 30s.", "Retry for 60s."),
    );
    com()
        .current_dir(root)
        .arg("check")
        .assert()
        .failure()
        .stdout(predicates::str::contains("src/pay.go:4: § "))
        .stdout(predicates::str::contains(".a changed since its pin"))
        .stdout(predicates::str::contains(
            "its law or clause text reads otherwise since the last commit",
        ));
}

#[test]
fn a_folder_outside_git_without_a_block_names_git_init_first() {
    let dir = tempdir().unwrap();
    com()
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "this folder is in no git repository, where `silcrow install` writes. Run `git init`, then `silcrow install`.",
        ));
}

#[test]
fn diff_shows_changed_clause() {
    let (dir, id) = closed_tree();
    add_landed_clause(dir.path(), &id);
    com()
        .current_dir(dir.path())
        .args(["diff", "--json"])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!("{id}.d")))
        .stdout(predicates::str::contains("New clause."));
}

#[test]
fn diff_address_keeps_only_that_clause() {
    let (dir, id) = closed_tree();
    add_landed_clause(dir.path(), &id);
    com()
        .current_dir(dir.path())
        .args(["diff", "--json", "--law", &format!("{id}.d")])
        .assert()
        .success()
        .stdout(predicates::str::contains(format!("{id}.d")))
        .stdout(predicates::str::contains("New clause."));
    com()
        .current_dir(dir.path())
        .args(["diff", "--json", "--law", &format!("{id}.b")])
        .assert()
        .success()
        .stdout(predicates::str::contains("\"laws\": [],\n"));
    // An address no law declares fails, and a positional id-shaped token is a revision.
    com()
        .current_dir(dir.path())
        .args(["diff", "--law", "abcdefgh1"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("names no law or clause"));
    com()
        .current_dir(dir.path())
        .args(["diff", &format!("{id}.d")])
        .assert()
        .failure();
}

const BLOCK: &str = "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph.\n</silcrow>\n";

fn write(dir: &std::path::Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn law_id(dir: &std::path::Path, rel: &str) -> String {
    let note = fs::read_to_string(dir.join(rel)).unwrap();
    note.split("id=\"").nth(1).unwrap()[..9].to_string()
}

fn run(dir: &std::path::Path, args: &[&str]) -> assert_cmd::assert::Assert {
    com().current_dir(dir).args(args).assert()
}

/// A root project with a nested `packages/billing` project, itself holding a nested
/// `packages/billing/async` project, each closed and committed on `main`.
fn monorepo() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(
        root,
        "docs/decisions/retention.md",
        "# Retention\n\n**§ +retention Records are kept for seven years.**\n\n- (a) Delete after seven years.\n\n- (b) Log every deletion.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn purge() {\n    // § +retention.a\n    // § +retention.b\n    delete();\n    // § end +retention.b\n    delete();\n}\n\nfn delete() {}\n",
    );
    write(root, "packages/billing/AGENTS.md", BLOCK);
    write(
        root,
        "packages/billing/docs/decisions/invoice.md",
        "# Invoice\n\n**§ +invoice An invoice is final once sent.**\n",
    );
    write(
        root,
        "packages/billing/src/lib.rs",
        "pub fn send() {\n    // § +invoice\n    mark();\n}\n\nfn mark() {}\n",
    );
    write(root, "packages/billing/async/AGENTS.md", BLOCK);
    write(
        root,
        "packages/billing/async/docs/decisions/queue.md",
        "# Queue\n\n**§ +queue A job runs at most once.**\n",
    );
    write(
        root,
        "packages/billing/async/src/lib.rs",
        "pub fn run() {\n    // § +queue\n    once();\n}\n\nfn once() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    for project in [".", "packages/billing", "packages/billing/async"] {
        run(&root.join(project), &["install", "--write"]).success();
    }
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "init"]);
    dir
}

#[test]
fn a_check_reads_the_notes_of_another_project_only_when_a_reference_needs_them() {
    let dir = monorepo();
    let root = dir.path();
    let path = root.join("packages/billing/async/docs/decisions/unread.md");
    fs::write(&path, b"# Unread\n\n\xff\xfe\n").unwrap();
    run(&root.join("packages/billing"), &["check"]).success();
    let queue = law_id(root, "packages/billing/async/docs/decisions/queue.md");
    write(
        root,
        "packages/billing/src/once.rs",
        &format!("pub fn once() {{\n    // § packages/billing/async:{queue}\n    run();\n}}\n"),
    );
    run(&root.join("packages/billing"), &["check"])
        .failure()
        .stderr(predicates::str::contains("unread.md"));
}

#[test]
fn a_project_does_not_scan_its_nested_projects() {
    let dir = monorepo();
    let root = dir.path();
    let invoice = law_id(root, "packages/billing/docs/decisions/invoice.md");
    run(root, &["list", "--json"])
        .success()
        .stdout(predicates::str::contains("Records are kept"))
        .stdout(predicates::str::contains(invoice.as_str()).not());
    write(
        root,
        "packages/billing/async/docs/decisions/more.md",
        "# More\n\n**§ abcdefgh1 An unlanded law.**\n",
    );
    run(root, &["check"]).success();
    run(&root.join("packages/billing"), &["check"]).success();
    run(&root.join("packages/billing/async"), &["check"]).failure();
}

#[test]
fn check_all_aggregates_every_project() {
    let dir = monorepo();
    let root = dir.path();
    write(
        root,
        "packages/billing/async/docs/decisions/more.md",
        "# More\n\n**§ abcdefgh1 An unlanded law.**\n",
    );
    run(root, &["check", "--all"])
        .failure()
        .stdout(predicates::str::contains(
            "[packages/billing/async] docs/decisions/more.md:3: § abcdefgh1 has no code marker",
        ));
    run(root, &["list", "--all", "--json"])
        .success()
        .stdout(predicates::str::contains(
            "\"project\": \"packages/billing/async\"",
        ));
}

#[test]
fn check_json_names_each_finding_with_its_project_file_and_line() {
    let dir = monorepo();
    let root = dir.path();
    write(
        root,
        "packages/billing/async/docs/decisions/more.md",
        "# More\n\n**§ abcdefgh1 An unlanded law.**\n",
    );
    let out = run(root, &["check", "--all", "--json"]).failure();
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(json["closed"], false, "{json}");
    assert_eq!(json["filter"], serde_json::Value::Null, "{json}");
    let finding = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| {
            f["text"]
                .as_str()
                .unwrap()
                .contains("§ abcdefgh1 has no code marker")
        })
        .unwrap_or_else(|| panic!("{json}"));
    // Fields only grow: each one of this list stays, under its name, in every later release.
    let keys = |value: &serde_json::Value| -> Vec<String> {
        value.as_object().unwrap().keys().cloned().collect()
    };
    for key in ["closed", "counts", "filter", "findings"] {
        assert!(keys(&json).contains(&key.to_string()), "{key}: {json}");
    }
    for key in ["resolved", "errors", "warnings", "drafts", "named"] {
        assert!(
            keys(&json["counts"]).contains(&key.to_string()),
            "{key}: {json}"
        );
    }
    for key in [
        "kind", "project", "path", "line", "address", "cause", "text", "own",
    ] {
        assert!(keys(finding).contains(&key.to_string()), "{key}: {json}");
    }
    assert_eq!(finding["kind"], "error", "{json}");
    assert_eq!(finding["project"], "packages/billing/async", "{json}");
    assert_eq!(finding["path"], "docs/decisions/more.md", "{json}");
    assert_eq!(finding["line"], 3, "{json}");
    assert_eq!(finding["address"], "abcdefgh1", "{json}");
    assert_eq!(finding["cause"], serde_json::Value::Null, "{json}");
    assert!(json["counts"]["errors"].as_u64().unwrap() >= 1, "{json}");
    let compared = run(root, &["check", "--all", "--json", "--base", "HEAD"]).failure();
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&compared)).unwrap();
    assert_eq!(json["closed"], false, "{json}");
    let stderr = String::from_utf8_lossy(&compared.get_output().stderr).to_string();
    assert!(stderr.contains("# Silcrow review"), "{stderr}");
    let untargeted = com()
        .current_dir(root)
        .env("CI", "true")
        .args(["check", "--all", "--json"])
        .assert()
        .failure();
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&untargeted)).unwrap();
    assert_eq!(json["closed"], false, "{json}");
    let stderr = String::from_utf8_lossy(&untargeted.get_output().stderr).to_string();
    assert!(stderr.contains("this check compared nothing"), "{stderr}");
    let clean = run(&root.join("packages/billing"), &["check", "--json"]).success();
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&clean)).unwrap();
    assert_eq!(json["closed"], true, "{json}");
    assert_eq!(json["findings"], serde_json::json!([]), "{json}");
}

/// A project closed on `main`, then given a debt there: a marker in `src/old.rs` that points
/// to no law. `keep` reads `check` in `src/rule.rs` through its pin.
fn indebted_main() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(
        root,
        "docs/decisions/keep.md",
        "# Keep\n\n**§ +keep A record is kept while its rule holds.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn keep() {\n    // § +keep\n    if check() {\n        stop();\n    }\n}\n\nfn stop() {}\n",
    );
    write(
        root,
        "src/rule.rs",
        "pub fn check() -> bool {\n    true\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    write(
        root,
        "src/old.rs",
        "pub fn old() {\n    // § abcdefgh9\n    let x = 1;\n}\n",
    );
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "init"]);
    dir
}

/// A drift a change causes through a file it adds or deletes, or a block it edits, reads no file
/// the change touched, and is still the change's own; `check --path` of that file keeps it,
/// while the debt of the default branch stays old.
#[test]
fn a_drift_a_new_homonym_a_deleted_callee_or_a_block_edit_causes_is_the_changes_own() {
    let dir = indebted_main();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feat"]);
    let own = |path: &str| {
        let out = run(root, &["check", "--json"]).failure();
        let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
        let found: Vec<serde_json::Value> = json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["path"] == path && f["kind"] == "error")
            .map(|f| f["own"].clone())
            .collect();
        assert!(!found.is_empty(), "{path}: {json}");
        found.iter().all(|own| *own == true)
    };
    // A homonym of the followed body in a new file leaves the call ambiguous.
    write(
        root,
        "src/other.rs",
        "pub fn check() -> bool {\n    false\n}\n",
    );
    assert!(own("src/lib.rs"));
    assert!(!own("src/old.rs"));
    run(root, &["check", "--path", "src/other.rs"])
        .failure()
        .stdout(predicates::str::contains("src/lib.rs:2: § "));
    fs::remove_file(root.join("src/other.rs")).unwrap();
    // The file of the followed body deleted.
    fs::remove_file(root.join("src/rule.rs")).unwrap();
    assert!(own("src/lib.rs"));
    git(root, &["checkout", "-q", "--", "src/rule.rs"]);
    // A `tests` glob that makes the followed body test code.
    let block = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &block.replace("tests=\"conventions\"", "tests=\"src/rule.rs\""),
    );
    assert!(own("src/lib.rs"));
    assert!(!own("src/old.rs"));
}

#[test]
fn check_prints_the_findings_of_the_change_before_those_already_there_at_the_fork_point() {
    let dir = indebted_main();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feat"]);
    // The pin of `keep` drifts in a file the branch left alone, through the body it follows.
    write(
        root,
        "src/rule.rs",
        "pub fn check() -> bool {\n    false\n}\n",
    );
    write(
        root,
        "src/new.rs",
        "pub fn new() {\n    // § abcdefgh8\n    let y = 2;\n}\n",
    );
    let text = stdout_of(&run(root, &["check"]).failure());
    let heading = text
        .find("Already there at the fork point with the default branch, ")
        .unwrap_or_else(|| panic!("{text}"));
    let (mine, before) = text.split_at(heading);
    assert!(mine.contains("src/new.rs:2"), "{text}");
    assert!(mine.contains("src/lib.rs:2: § "), "{text}");
    assert!(!mine.contains("src/old.rs"), "{text}");
    assert!(before.contains("src/old.rs:2"), "{text}");
    assert!(
        before.contains("in files this change left as they were:"),
        "{text}"
    );
    let out = run(root, &["check", "--json"]).failure();
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    let own = |path: &str| {
        json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["path"] == path && f["kind"] == "error")
            .map(|f| f["own"].clone())
            .collect::<Vec<_>>()
    };
    for (path, owned) in [
        ("src/new.rs", true),
        ("src/lib.rs", true),
        ("src/old.rs", false),
    ] {
        let found = own(path);
        assert!(!found.is_empty(), "{path}: {json}");
        assert!(found.iter().all(|own| *own == owned), "{path}: {json}");
    }
    // Once the body is restored, nothing of the change is left, and the debt still fails.
    write(
        root,
        "src/rule.rs",
        "pub fn check() -> bool {\n    true\n}\n",
    );
    fs::remove_file(root.join("src/new.rs")).unwrap();
    let text = stdout_of(&run(root, &["check"]).failure());
    assert!(
        text.starts_with("Already there at the fork point with the default branch, "),
        "{text}"
    );
    // On the default branch the fork point is `HEAD`: an uncommitted edit is the change.
    git(root, &["checkout", "-q", "main"]);
    write(
        root,
        "src/old.rs",
        "pub fn old() {\n    // § abcdefgh9\n    let x = 3;\n}\n",
    );
    let text = stdout_of(&run(root, &["check"]).failure());
    assert!(!text.contains("Already there"), "{text}");
}

#[test]
fn check_prints_the_steps_of_a_scheme_change_once_before_its_findings() {
    let dir = indebted_main();
    let root = dir.path();
    // The heading names the fork point, `HEAD` on the default branch, which each commit moves.
    let unheaded = |text: &str| {
        text.lines()
            .filter(|line| !line.starts_with("Already there at "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let before = unheaded(&stdout_of(&run(root, &["check"]).failure()));
    let json_before = stdout_of(&run(root, &["check", "--json"]).failure());
    git(
        root,
        &[
            "commit",
            "--no-verify",
            "--allow-empty",
            "-q",
            "-m",
            "chore: pinned by another release\n\nSilcrow-Scheme: 24",
        ],
    );
    let text = stdout_of(&run(root, &["check"]).failure());
    let steps = format!(
        "The history of HEAD records hashing scheme 24, and this binary hashes with scheme {}",
        binary_scheme()
    );
    let steps = steps.as_str();
    assert!(text.starts_with(steps), "{text}");
    assert_eq!(text.matches(steps).count(), 1, "{text}");
    for step in [
        "1. `silcrow fix --remint` rewrites each pin that held under scheme 24",
        "2. Commit that change alone",
        "3. Read each drift left with `silcrow diff --law <address>`, then accept them all in one call, `silcrow accept <address> <address>...`, or with `silcrow accept --drifted` once every drift is read.",
    ] {
        assert!(text.contains(step), "{step}: {text}");
    }
    let (_, findings) = text.split_once("\n\n").unwrap();
    assert_eq!(unheaded(findings), before);
    let out = run(root, &["check", "--json"]).failure();
    assert_eq!(stdout_of(&out), json_before);
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(stderr.contains(steps), "{stderr}");
    git(
        root,
        &[
            "commit",
            "--no-verify",
            "--allow-empty",
            "-q",
            "-m",
            &format!("chore: remint\n\nSilcrow-Scheme: {}", binary_scheme()),
        ],
    );
    assert_eq!(
        unheaded(&stdout_of(&run(root, &["check"]).failure())),
        before
    );
}

#[test]
fn check_outside_git_says_once_why_it_does_not_group_its_findings() {
    let dir = project_tree();
    let text = stdout_of(&run(dir.path(), &["check"]).failure());
    assert_eq!(
        text.matches("Findings not grouped by change: ").count(),
        1,
        "{text}"
    );
    let out = run(dir.path(), &["check", "--json"]).failure();
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    let findings = json["findings"].as_array().unwrap();
    assert!(!findings.is_empty(), "{json}");
    assert!(findings.iter().all(|f| f["own"].is_null()), "{json}");
}

#[test]
fn a_filtered_check_fails_only_on_what_it_keeps_and_says_so() {
    let dir = monorepo();
    let root = dir.path();
    write(
        root,
        "packages/billing/async/docs/decisions/more.md",
        "# More\n\n**§ abcdefgh1 An unlanded law.**\n",
    );
    let kept = stdout_of(&run(root, &["-C", "packages/billing/async", "check"]).failure());
    assert!(kept.contains("§ abcdefgh1 has no code marker"), "{kept}");
    let other = stdout_of(&run(root, &["-C", "packages/billing", "check"]).success());
    assert!(!other.contains("abcdefgh1"), "{other}");
    assert!(other.contains("✓ Graph is closed. "), "{other}");
    run(root, &["check", "--all", "--project", "packages/billing"])
        .failure()
        .stderr(predicates::str::contains("--project"));
    let async_dir = root.join("packages/billing/async");
    run(&async_dir, &["check", "--path", "src/lib.rs"])
        .success()
        .stdout(predicates::str::contains("Filtered by `--path src/lib.rs`"));
    run(&async_dir, &["check", "--path", "docs/decisions/more.md"])
        .failure()
        .stdout(predicates::str::contains("§ abcdefgh1 has no code marker"));
    run(
        root,
        &[
            "check",
            "--all",
            "--path",
            "packages/billing/async/docs/decisions/more.md",
        ],
    )
    .failure();
    run(root, &["check", "--path", "../elsewhere.rs"])
        .failure()
        .stderr(predicates::str::contains("outside the workspace"));
    run(root, &["check", "--path", "src/gone.rs"])
        .failure()
        .stderr(predicates::str::contains(
            "`--path src/gone.rs` names no file",
        ));
    run(root, &["check", "--path", ".git/HEAD"])
        .failure()
        .stderr(predicates::str::contains("names a file no project reads"));
}

#[test]
fn check_path_keeps_the_drift_of_a_pin_that_reads_that_file() {
    let dir = indebted_main();
    let root = dir.path();
    write(
        root,
        "src/rule.rs",
        "pub fn check() -> bool {\n    false\n}\n",
    );
    let text = stdout_of(&run(root, &["check", "--path", "src/rule.rs"]).failure());
    assert!(text.contains("src/lib.rs:2: § "), "{text}");
    assert!(!text.contains("src/old.rs"), "{text}");
    let text = stdout_of(&run(root, &["check", "--path", "docs/decisions/keep.md"]).failure());
    assert!(text.contains("src/lib.rs:2: § "), "{text}");
    write(
        root,
        "src/rule.rs",
        "pub fn check() -> bool {\n    true\n}\n",
    );
    run(root, &["check", "--path", "src/rule.rs"]).success();
}

#[test]
fn fix_all_fixes_every_other_project_when_one_fails() {
    let dir = monorepo();
    let root = dir.path();
    let billing = read(root, "packages/billing/src/lib.rs");
    write(
        root,
        "packages/billing/src/lib.rs",
        &billing.replace("    mark();\n}", "    mark(\n}"),
    );
    let async_note = "packages/billing/async/docs/decisions/queue.md";
    let queue = read(root, async_note);
    write(
        root,
        async_note,
        &format!("{queue}\n**§? +later A job retries later.**\n"),
    );
    let out = run(root, &["fix", "--all", "--write"]).failure();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(
        stderr.contains("fix failed in 1 project(s), and fixed every other:\n[packages/billing] "),
        "{stderr}"
    );
    assert!(stderr.contains("cannot be hashed"), "{stderr}");
    assert!(!read(root, async_note).contains("+later"));
}

#[test]
fn dash_c_runs_a_verb_as_if_started_in_that_directory() {
    let dir = monorepo();
    let root = dir.path();
    let elsewhere = tempdir().unwrap();
    let billing = root.join("packages/billing");
    let invoice = law_id(root, "packages/billing/docs/decisions/invoice.md");
    run(
        elsewhere.path(),
        &["-C", billing.to_str().unwrap(), "list", "--json"],
    )
    .success()
    .stdout(predicates::str::contains(invoice.as_str()));
    run(
        elsewhere.path(),
        &["-C", root.to_str().unwrap(), "check", "--all"],
    )
    .success();
    let missing = root.join("no/such/dir");
    run(
        elsewhere.path(),
        &["-C", missing.to_str().unwrap(), "check"],
    )
    .failure()
    .stderr(predicates::str::contains("no directory to run in"));
}

#[test]
fn a_nested_checkout_no_reference_can_name_is_not_read() {
    let dir = monorepo();
    let root = dir.path();
    git(
        root,
        &[
            "worktree",
            "add",
            "-q",
            ".claude/worktrees/agent-1",
            "-b",
            "agent-1",
        ],
    );
    let copy = root.join(".claude/worktrees/agent-1");
    assert!(copy.join(".git").is_file());
    write(
        &copy,
        "docs/decisions/more.md",
        "# More\n\n**§ abcdefgh1 An unlanded law.**\n",
    );
    for args in [&["check", "--all"][..], &["check"], &["fix", "--all"]] {
        run(root, args).success();
    }
    run(root, &["list", "--all", "--json"])
        .success()
        .stdout(predicates::str::contains(".claude").not());
}

#[test]
fn a_qualified_marker_resolves_and_an_unknown_project_is_relocated() {
    let dir = monorepo();
    let root = dir.path();
    let invoice = law_id(root, "packages/billing/docs/decisions/invoice.md");
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    write(
        root,
        "src/lib.rs",
        &format!("{lib}\npub fn bill() {{\n    // § packages/nope:{invoice}\n    let sent = send();\n}}\n"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`packages/nope:{invoice}` names no project"
        )));
    run(root, &["fix", "--write"]).success();
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(
        lib.contains(&format!("// § packages/billing:{invoice}@")),
        "{lib}"
    );
    run(root, &["check", "--verbose"])
        .success()
        .stdout(predicates::str::contains(format!(
            "packages/billing:{invoice}"
        )));
    run(&root.join("packages/billing"), &["check"]).success();
}

#[test]
fn fix_strips_a_qualifier_naming_its_own_project() {
    let dir = monorepo();
    let billing = dir.path().join("packages/billing");
    let invoice = law_id(&billing, "docs/decisions/invoice.md");
    let lib = fs::read_to_string(billing.join("src/lib.rs")).unwrap();
    write(
        &billing,
        "src/lib.rs",
        &lib.replace(
            &format!("// § {invoice}@"),
            &format!("// § packages/billing:{invoice}@"),
        ),
    );
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains(
            "qualified with its own project path",
        ));
    run(&billing, &["fix", "--write"]).success();
    assert_eq!(fs::read_to_string(billing.join("src/lib.rs")).unwrap(), lib);
    run(&billing, &["check"]).success();
}

#[test]
fn an_adoption_owes_a_marker_and_an_origin_edit_fails_its_pin() {
    let dir = monorepo();
    let root = dir.path();
    let billing = root.join("packages/billing");
    let retention = law_id(root, "docs/decisions/retention.md");
    let note = fs::read_to_string(billing.join("docs/decisions/invoice.md")).unwrap();
    write(
        &billing,
        "docs/decisions/invoice.md",
        &format!("{note}\n**§ .:{retention}.a**\n"),
    );
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ .:{retention}.a has no code marker"
        )));
    run(&billing, &["fix", "--write"]).success();
    let adopted = fs::read_to_string(billing.join("docs/decisions/invoice.md")).unwrap();
    assert!(
        adopted.contains(&format!("**§ .:{retention}.a**")),
        "{adopted}"
    );
    let lib = fs::read_to_string(billing.join("src/lib.rs")).unwrap();
    write(
        &billing,
        "src/lib.rs",
        &format!(
            "{lib}\npub fn expire() {{\n    // § .:{retention}.a\n    let gone = drop();\n}}\n"
        ),
    );
    run(&billing, &["fix", "--write"]).success();
    run(&billing, &["check"]).success();
    let origin = fs::read_to_string(root.join("docs/decisions/retention.md")).unwrap();
    write(
        root,
        "docs/decisions/retention.md",
        &origin.replace("Delete after seven years.", "Delete after eight years."),
    );
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ .:{retention}.a changed since its pin"
        )));
    run(
        &billing,
        &["accept", &format!(".:{retention}.a"), "--write"],
    )
    .success();
    run(&billing, &["check"]).success();
}

#[test]
fn adopting_a_missing_or_struck_clause_fails() {
    let dir = monorepo();
    let billing = dir.path().join("packages/billing");
    let queue = law_id(&billing, "async/docs/decisions/queue.md");
    let note = fs::read_to_string(billing.join("docs/decisions/invoice.md")).unwrap();
    write(
        &billing,
        "docs/decisions/invoice.md",
        &format!("{note}\n**§ packages/billing/async:{queue}.z**\n"),
    );
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains("never declared"));
    write(
        &billing,
        "docs/decisions/invoice.md",
        &format!("{note}\n**§ packages/billing/async:{queue}**\n"),
    );
    let origin = billing.join("async/docs/decisions/queue.md");
    let text = fs::read_to_string(&origin).unwrap();
    fs::write(
        &origin,
        text.replace("A job runs at most once.", "~~A job runs at most once.~~"),
    )
    .unwrap();
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains("adopts a struck clause"));
}

fn files_under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().is_some_and(|name| name == ".git") {
            continue;
        }
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

#[test]
fn eject_leaves_plain_prose_and_no_harness() {
    let dir = monorepo();
    let root = dir.path();
    let billing = root.join("packages/billing");
    let retention = law_id(root, "docs/decisions/retention.md");
    let origin = fs::read_to_string(root.join("docs/decisions/retention.md")).unwrap();
    write(
        root,
        "docs/decisions/retention.md",
        &format!("{origin}\n- (c) ~~Notify the owner.~~\n\n  | Who | When |\n  | - | - |\n"),
    );
    edit(root, "AGENTS.md", " docs=\"\"", " docs=\"docs/guide.md\"");
    write(
        root,
        "docs/guide.md",
        &format!("# Guide\n\n## Retention\n\n<!-- § {retention} -->\nRecords stay seven years.\n"),
    );
    let note = fs::read_to_string(billing.join("docs/decisions/invoice.md")).unwrap();
    write(
        &billing,
        "docs/decisions/invoice.md",
        &format!(
            "{note}\nIt follows [.:{retention}](../../../../docs/decisions/retention.md#{retention}).\n\n**§ .:{retention}.a**\n"
        ),
    );
    let lib = fs::read_to_string(billing.join("src/lib.rs")).unwrap();
    write(
        &billing,
        "src/lib.rs",
        &format!("{lib}\n// silcrow:technical\npub fn expire() {{\n    // § .:{retention}.a\n    let gone = drop();\n}}\n"),
    );
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "graph"]);
    assert!(root.join(".git/hooks/pre-commit").is_file());
    assert!(root.join(".agents/skills/silcrow/SKILL.md").is_file());

    run(root, &["eject", "--write"])
        .failure()
        .stderr(predicates::str::contains(format!(
            "[packages/billing] src/lib.rs:10: § .:{retention}"
        )));
    run(root, &["eject", "--all"])
        .success()
        .stdout(predicates::str::contains("DELETE AGENTS.md"));
    assert!(root.join("AGENTS.md").is_file());

    run(root, &["eject", "--all", "--write"]).success();
    for project in [".", "packages/billing", "packages/billing/async"] {
        assert!(!root.join(project).join("AGENTS.md").exists(), "{project}");
    }
    assert!(!root.join(".agents").exists());
    assert!(!root.join(".git/hooks/pre-commit").exists());
    let mut files = Vec::new();
    files_under(root, &mut files);
    for path in &files {
        let text = fs::read_to_string(path).unwrap();
        assert!(!text.contains('§'), "{}:\n{text}", path.display());
        assert!(!text.contains("silcrow:"), "{}:\n{text}", path.display());
    }
    assert_eq!(
        fs::read_to_string(root.join("docs/decisions/retention.md")).unwrap(),
        "# Retention\n\n**Records are kept for seven years.**\n\n- (a) Delete after seven years.\n\n- (b) Log every deletion.\n"
    );
    assert_eq!(
        fs::read_to_string(billing.join("docs/decisions/invoice.md")).unwrap(),
        format!("# Invoice\n\n**An invoice is final once sent.**\n\nIt follows .:{retention}.\n")
    );

    // With the root block back, one project walks the whole ejected tree: no law, marker, or cite.
    // The clause items the ejected laws kept attach to no head, and only they fail.
    run(root, &["install", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "ejected"]);
    run(root, &["check", "--all"])
        .failure()
        .stdout(predicates::str::contains(
            "Graph is broken. 0 reference(s) resolved, 2 error(s)",
        ))
        .stdout(predicates::str::contains(
            "docs/decisions/retention.md:5: a clause item that attaches to no law",
        ))
        .stdout(predicates::str::contains(
            "docs/decisions/retention.md:7: a clause item that attaches to no law",
        ));
    run(root, &["list", "--all", "--json"])
        .success()
        .stdout(predicates::str::contains("Records are kept").not());
}

/// `closed_tree` with the bodies of `run` and `halt` rewritten, so the pins of both clauses drift.
fn drift_run(dir: &std::path::Path) {
    let lib = dir.join("src/lib.rs");
    let text = fs::read_to_string(&lib).unwrap();
    fs::write(
        &lib,
        text.replace(
            "    retry();\n}\n\npub fn",
            "    retry(); log();\n}\n\npub fn",
        ),
    )
    .unwrap();
}

/// After a merge, a tree can hold digests a commit wrote under this binary's scheme while the
/// history of `HEAD` records another, last: a drift there moved by its code, not the scheme.
/// `check` names what moved since that commit, `fix --remint` says it cannot show the pin held,
/// and both name one `accept` of every drift.
#[test]
fn a_drift_under_a_digest_this_scheme_wrote_names_its_code_and_one_accept() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let msg = format!("init\n\nSilcrow-Scheme: {}", binary_scheme());
    git(root, &["commit", "--amend", "--no-verify", "-qm", &msg]);
    let older = "the other side\n\nSilcrow-Scheme: 1";
    git(
        root,
        &["commit", "--allow-empty", "--no-verify", "-qm", older],
    );
    git(root, &["checkout", "-qb", "work"]);
    drift_run(root);
    git(root, &["commit", "-qam", "merge", "--no-verify"]);
    let out = stdout_of(&run(root, &["check"]).failure());
    let line = out
        .lines()
        .find(|l| l.contains(&format!("§ {id}.a changed")))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(!line.contains("hashing scheme moved"), "{line}");
    assert!(
        line.contains("the commit that wrote its digest under this binary's scheme"),
        "{line}"
    );
    assert!(
        line.contains(&format!("`silcrow diff --law {id}.a`")),
        "{line}"
    );
    assert!(
        !line.contains(&format!("run `silcrow accept {id}.a`")),
        "{line}"
    );
    assert!(
        out.contains(&format!(
            "accept them in one call: `silcrow accept {id}.a {id}.b`."
        )),
        "{out}"
    );
    let out = stdout_of(&run(root, &["fix", "--remint", "--write"]).success());
    assert!(
        out.contains(&format!("DRIFT src/lib.rs:2: § {id}.a")),
        "{out}"
    );
    assert!(
        out.contains("nothing shows that scheme 1 pinned it"),
        "{out}"
    );
    assert!(!out.contains("code moved"), "{out}");
    assert!(!out.contains("No pinned span digests to remint"), "{out}");
    assert!(
        out.contains(&format!(
            "accept them in one call: `silcrow accept {id}.a {id}.b`, or `silcrow accept --drifted`"
        )),
        "{out}"
    );
}

/// `src/lib.rs` with the digest of every marker of `id` cut off.
fn strip_digests(dir: &std::path::Path, id: &str) -> String {
    read(dir, "src/lib.rs")
        .lines()
        .map(|line| match line.split_once('@') {
            Some((head, _)) if line.contains(&format!("§ {id}")) => head.to_string(),
            _ => line.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[test]
fn fix_leaves_a_drifted_bare_marker_to_accept_and_a_comparing_check_names_it() {
    let (dir, id) = closed_tree();
    git(dir.path(), &["checkout", "-q", "-b", "work"]);
    drift_run(dir.path());
    write(dir.path(), "src/lib.rs", &strip_digests(dir.path(), &id));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {id}.a is bare, and HEAD pinned it here as @"
        )))
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`, then accept it with the other drifts you read"
        )))
        .stdout(predicates::str::contains("Run `silcrow fix` to pin it").not());
    run(dir.path(), &["fix", "--write"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {id}.a carried @"
        )))
        .stderr(predicates::str::contains(
            "2 bare marker(s) drifted since HEAD",
        ));
    let lib = read(dir.path(), "src/lib.rs");
    assert!(lib.contains(&format!("§ {id}.a\n")), "{lib}");
    assert!(lib.contains(&format!("§ {id}.b\n")), "{lib}");
    for letter in ["a", "b"] {
        run(
            dir.path(),
            &["accept", &format!("{id}.{letter}"), "--write"],
        )
        .success();
    }
    let lib = read(dir.path(), "src/lib.rs");
    assert!(lib.contains(&format!("§ {id}.a@")), "{lib}");
    assert!(lib.contains(&format!("§ {id}.b@")), "{lib}");
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {id}.a carries @"
        )))
        .stdout(predicates::str::contains("it was re-pinned"));
}

/// A marker whose digest a merge or a hand removed, over a span that drifted since `HEAD`, is a
/// drift: `accept --drifted` takes it, with `--path` too, as it takes a pinned one.
#[test]
fn accept_drifted_takes_a_bare_marker_that_drifted() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    drift_run(root);
    write(root, "src/lib.rs", &strip_digests(root, &id));
    for args in [
        &["accept", "--drifted", "--path", "src/lib.rs", "--write"][..],
        &["accept", "--drifted", "--write"][..],
    ] {
        let out = stdout_of(&run(root, args).success());
        for addr in [format!("{id}.a"), format!("{id}.b")] {
            assert!(out.contains(&format!("§ {addr}\n")), "{out}");
        }
        let lib = read(root, "src/lib.rs");
        assert!(lib.contains(&format!("§ {id}.a@")), "{lib}");
        assert!(lib.contains(&format!("§ {id}.b@")), "{lib}");
        run(root, &["check"]).success();
        write(root, "src/lib.rs", &strip_digests(root, &id));
    }
}

/// The one `accept` a report names lists each address once, however many of its markers drifted.
#[test]
fn fix_names_each_drifted_address_once_in_its_accept() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(
        root,
        "src/lib.rs",
        &read(root, "src/lib.rs").replace(
            "pub fn extra() {\n",
            &format!("pub fn extra() {{\n    // § {id}.a\n"),
        ),
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["commit", "-qam", "two markers", "--no-verify"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    write(
        root,
        "src/lib.rs",
        &read(root, "src/lib.rs").replace("    retry();\n}", "    retry(); log();\n}"),
    );
    write(root, "src/lib.rs", &strip_digests(root, &id));
    let out = stdout_of(&run(root, &["fix", "--write"]).failure());
    assert_eq!(
        out.matches(&format!("§ {id}.a carried @")).count(),
        2,
        "{out}"
    );
    assert!(
        out.contains(&format!("`silcrow accept {id}.a {id}.b`,")),
        "{out}"
    );
}

/// A file `git mv` moved keeps the pins `HEAD` held at its old path, so a stripped digest over
/// a drifted span stays bare there too, and an unchanged one is pinned again.
#[test]
fn fix_leaves_a_drifted_bare_marker_bare_in_a_file_git_reads_as_renamed() {
    let (dir, id) = closed_tree();
    git(dir.path(), &["checkout", "-q", "-b", "work"]);
    drift_run(dir.path());
    write(dir.path(), "src/lib.rs", &strip_digests(dir.path(), &id));
    git(dir.path(), &["mv", "src/lib.rs", "src/moved.rs"]);
    run(dir.path(), &["fix", "--write"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/moved.rs:2: § {id}.a carried @"
        )))
        .stderr(predicates::str::contains(
            "bare marker(s) drifted since HEAD",
        ));
    let moved = read(dir.path(), "src/moved.rs");
    assert!(moved.contains(&format!("§ {id}.a\n")), "{moved}");
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/moved.rs:2: § {id}.a is bare, and HEAD pinned it here as @"
        )));
    git(dir.path(), &["reset", "-q", "--hard"]);
    assert!(!dir.path().join("src/moved.rs").exists());
    write(dir.path(), "src/lib.rs", &strip_digests(dir.path(), &id));
    git(dir.path(), &["mv", "src/lib.rs", "src/moved.rs"]);
    run(dir.path(), &["fix", "--write"]).success();
    assert!(read(dir.path(), "src/moved.rs").contains(&format!("§ {id}.a@")));
    run(dir.path(), &["check"]).success();
}

#[test]
fn fix_pins_a_bare_marker_moved_to_another_file_as_the_base_pinned_it() {
    let (dir, id) = closed_tree();
    git(dir.path(), &["checkout", "-q", "-b", "work"]);
    let bare = strip_digests(dir.path(), &id);
    fs::remove_file(dir.path().join("src/lib.rs")).unwrap();
    write(dir.path(), "src/moved.rs", &bare);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/moved.rs:2: § {id}.a is not pinned."
        )));
    run(dir.path(), &["fix", "--write"]).success();
    assert!(read(dir.path(), "src/moved.rs").contains(&format!("§ {id}.a@")));
    run(dir.path(), &["check", "--base", "main"]).success();
}

#[test]
fn accept_of_a_law_repins_every_letter_it_holds() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    run(dir.path(), &["check"]).failure();
    run(dir.path(), &["accept", &id, "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "REPIN src/lib.rs § {id}.a"
        )));
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["accept", &id, "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "✓ Every pin of § {id} already matches."
        )));
}

#[test]
fn accept_of_several_addresses_repins_each_once_and_lists_it() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    let (a, b) = (format!("{id}.a"), format!("{id}.b"));
    let preview = stdout_of(&run(dir.path(), &["accept", &a, &b]).success());
    assert!(
        preview.contains(&format!(
            "Nothing was written: run `silcrow accept {a} {b} --write` to write it."
        )),
        "{preview}"
    );
    let out = stdout_of(&run(dir.path(), &["accept", &a, &b, &a, "--write"]).success());
    for addr in [&a, &b] {
        assert_eq!(
            out.matches(&format!("REPIN src/lib.rs § {addr}\n")).count(),
            1,
            "{out}"
        );
    }
    assert!(out.contains(&format!("✓ Re-pinned § {a}, § {b}.")), "{out}");
    run(dir.path(), &["check"]).success();
}

#[test]
fn accept_drifted_takes_every_drifted_pin_and_names_each() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    let a = format!("{id}.a");
    let preview = stdout_of(&run(dir.path(), &["accept", "--drifted"]).success());
    assert!(
        preview.contains(&format!("DRIFTED src/lib.rs:2 § {a}\n")),
        "{preview}"
    );
    assert!(
        preview.contains("run `silcrow accept --drifted --write` to write it."),
        "{preview}"
    );
    run(dir.path(), &["check"]).failure();
    let out = stdout_of(&run(dir.path(), &["accept", "--drifted", "--write"]).success());
    for addr in [&a, &format!("{id}.b")] {
        assert!(
            out.contains(&format!("REPIN src/lib.rs § {addr}\n")),
            "{out}"
        );
    }
    run(dir.path(), &["check"]).success();
    let again = stdout_of(&run(dir.path(), &["accept", "--drifted", "--write"]).success());
    assert!(again.contains("✓ No pin drifts."), "{again}");
}

#[test]
fn accept_drifted_path_takes_only_the_drifted_pins_that_read_those_files() {
    let dir = indebted_main();
    let root = dir.path();
    fs::remove_file(root.join("src/old.rs")).unwrap();
    write(
        root,
        "docs/decisions/tally.md",
        "# Tally\n\n**§ +tally A tally counts every record once.**\n",
    );
    write(
        root,
        "src/count.rs",
        "pub fn tally() -> u32 {\n    // § +tally\n    let n = 1;\n    n\n}\n",
    );
    let keep = law_id(root, "docs/decisions/keep.md");
    write(
        root,
        "src/other.rs",
        &format!("pub fn other() -> u32 {{\n    // § {keep}\n    let n = 2;\n    n\n}}\n"),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-q", "-m", "more"]);
    // The pin in `src/lib.rs` reads `src/rule.rs`; the other pin of `keep`, and `tally`, drift
    // for edits of their own.
    write(
        root,
        "src/rule.rs",
        "pub fn check() -> bool {\n    false\n}\n",
    );
    write(
        root,
        "src/other.rs",
        &read(root, "src/other.rs").replace("= 2", "= 3"),
    );
    write(
        root,
        "src/count.rs",
        &read(root, "src/count.rs").replace("= 1", "= 4"),
    );
    let other = read(root, "src/other.rs");
    let preview =
        stdout_of(&run(root, &["accept", "--drifted", "--path", "src/rule.rs"]).success());
    assert!(
        preview.contains(&format!("would REPIN src/lib.rs:2 § {keep}\n")),
        "{preview}"
    );
    assert!(!preview.contains("src/other.rs"), "{preview}");
    assert!(!preview.contains("src/count.rs"), "{preview}");
    assert!(
        preview.contains("run `silcrow accept --drifted --path src/rule.rs --write` to write it."),
        "{preview}"
    );
    // A drifted pin whose law would remint fails the call, which writes nothing.
    let note = read(root, "docs/decisions/keep.md");
    write(
        root,
        "docs/decisions/keep.md",
        &note.replace("is kept while", "stays kept while"),
    );
    let lib = read(root, "src/lib.rs");
    run(
        root,
        &["accept", "--drifted", "--path", "src/rule.rs", "--write"],
    )
    .failure()
    .stderr(predicates::str::contains("would remint or remove a law"));
    assert_eq!(read(root, "src/lib.rs"), lib);
    write(root, "docs/decisions/keep.md", &note);
    let out = stdout_of(
        &run(
            root,
            &["accept", "--drifted", "--path", "src/rule.rs", "--write"],
        )
        .success(),
    );
    assert!(
        out.contains(&format!("REPIN src/lib.rs:2 § {keep}\n")),
        "{out}"
    );
    assert_eq!(read(root, "src/other.rs"), other);
    let left = stdout_of(&run(root, &["check"]).failure());
    assert!(!left.contains("src/lib.rs:2"), "{left}");
    assert!(left.contains("src/other.rs:2"), "{left}");
    assert!(left.contains("src/count.rs:2"), "{left}");
    run(
        root,
        &[
            "accept",
            "--drifted",
            "--path",
            "src/other.rs",
            "--path",
            "src/count.rs",
            "--write",
        ],
    )
    .success();
    run(root, &["check"]).success();
}

#[cfg(unix)]
#[test]
fn accept_drifted_all_names_what_a_refused_write_leaves() {
    use std::os::unix::fs::PermissionsExt;
    let dir = monorepo();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace("    delete();\n}", "    delete(); log();\n}"),
    );
    let billing = "packages/billing/src/lib.rs";
    let text = read(root, billing);
    write(root, billing, &text.replace("mark();", "mark(); mark();"));
    let locked = read(root, billing);
    fs::set_permissions(root.join(billing), fs::Permissions::from_mode(0o444)).unwrap();
    let out = run(root, &["accept", "--drifted", "--all", "--write"]).failure();
    fs::set_permissions(root.join(billing), fs::Permissions::from_mode(0o644)).unwrap();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(
        stderr.contains(
            "[packages/billing] a write failed: each file written before it holds its new pins"
        ),
        "{stderr}"
    );
    assert_eq!(read(root, billing), locked);
    run(root, &["check"]).success();
    run(root, &["check", "--all"])
        .failure()
        .stdout(predicates::str::contains(
            "[packages/billing] src/lib.rs:2: ",
        ));
}

#[test]
fn accept_drifted_all_writes_no_project_when_one_fails() {
    let dir = monorepo();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace("    delete();\n}", "    delete(); log();\n}"),
    );
    let billing = "packages/billing/async/src/lib.rs";
    let queue = read(root, billing);
    write(root, billing, &queue.replace("once();", "once(); twice();"));
    let note = "packages/billing/async/docs/decisions/queue.md";
    let text = read(root, note);
    write(
        root,
        note,
        &text.replace("at most once", "at most once, ever"),
    );
    let lib = read(root, "src/lib.rs");
    run(root, &["accept", "--drifted", "--all", "--write"])
        .failure()
        .stderr(predicates::str::contains("would remint or remove a law"));
    assert_eq!(read(root, "src/lib.rs"), lib);
    write(root, note, &text);
    let out = stdout_of(&run(root, &["accept", "--drifted", "--all", "--write"]).success());
    assert!(out.contains("[packages/billing/async]"), "{out}");
    assert!(out.contains("DRIFTED [.] src/lib.rs:"), "{out}");
    run(root, &["check", "--all"]).success();
}

#[test]
fn accept_of_a_law_and_one_of_its_clauses_repins_the_clause_once() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    let a = format!("{id}.a");
    let out = stdout_of(&run(dir.path(), &["accept", &id, &a, "--write"]).success());
    assert_eq!(
        out.matches(&format!("REPIN src/lib.rs § {a}\n")).count(),
        1,
        "{out}"
    );
    assert!(
        out.contains(&format!("REPIN src/lib.rs § {id}.b\n")),
        "{out}"
    );
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_failing_address_among_several_writes_nothing_and_is_named() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    let lib = read(dir.path(), "src/lib.rs");
    let a = format!("{id}.a");
    run(dir.path(), &["accept", &a, &format!("{id}.z"), "--write"])
        .failure()
        .stderr(predicates::str::contains(format!(
            "§ {id}.z fails, so nothing was written"
        )));
    assert_eq!(read(dir.path(), "src/lib.rs"), lib);
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("The workload fails open.", "The workload fails open now."),
    );
    run(dir.path(), &["accept", &a, &id, "--write"])
        .failure()
        .stderr(predicates::str::contains(format!(
            "§ {id} would remint or remove a law, which is accepted alone"
        )));
    assert_eq!(read(dir.path(), "src/lib.rs"), lib);
    assert_eq!(law_id(dir.path(), "docs/decisions/graph.md"), id);
}

#[test]
fn a_remint_re_pins_the_clause_pins_that_held_since_only_their_address_moved() {
    let (dir, id) = closed_tree();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("The workload fails open.", "The workload fails open now."),
    );
    run(dir.path(), &["fix", "--remint", "--write"]).success();
    let new = law_id(dir.path(), "docs/decisions/graph.md");
    assert_ne!(new, id);
    let lib = read(dir.path(), "src/lib.rs");
    assert!(lib.contains(&format!("§ {new}.a@")), "{lib}");
    run(dir.path(), &["check"]).success();
}

#[test]
fn punctuation_of_a_sentence_drifts_its_clause_pins_until_accept_of_the_law() {
    let (dir, id) = closed_tree();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("The workload fails open.", "The workload fails open!"),
    );
    assert_eq!(law_id(dir.path(), "docs/decisions/graph.md"), id);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {id}.a changed since its pin"
        )));
    run(dir.path(), &["accept", &id, "--write"]).success();
    run(dir.path(), &["check"]).success();
}

#[test]
fn accept_fails_naming_a_span_or_a_followed_body_that_does_not_parse() {
    let (dir, id) = closed_tree();
    let lib = read(dir.path(), "src/lib.rs");
    write(
        dir.path(),
        "src/lib.rs",
        &lib.replacen("retry();", "retry(;", 1),
    );
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"])
        .failure()
        .stdout(predicates::str::contains(
            "its file does not parse with the tree-sitter grammar at line 3",
        ))
        .stdout(predicates::str::contains("already matches").not());
    write(
        dir.path(),
        "src/lib.rs",
        &lib.replacen("retry();", "more();", 2),
    );
    write(
        dir.path(),
        "src/more.rs",
        "pub fn more() {\n    retry();\n}\n",
    );
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    write(
        dir.path(),
        "src/more.rs",
        "pub fn more() {\n    retry(;\n}\n",
    );
    run(dir.path(), &["accept", &format!("{id}.b"), "--write"])
        .failure()
        .stdout(predicates::str::contains(
            "follows a body whose file does not parse with the tree-sitter grammar at src/more.rs:2",
        ))
        .stdout(predicates::str::contains("already matches").not());
}

/// Error recovery can swallow the declaration of a callee, which then reads as text: a parse
/// error that runs into the span's top-level item fails `check`, `fix` and `accept`.
#[test]
fn a_parse_error_that_swallows_a_callee_fails_check_fix_and_accept() {
    let (dir, id) = closed_tree();
    let ok = format!("def g():\n    return 1\n\n\ndef f():\n    # § {id}.a\n    return g()\n");
    write(dir.path(), "src/app.py", &ok);
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let pinned = read(dir.path(), "src/app.py");
    write(
        dir.path(),
        "src/app.py",
        &pinned.replace("return 1", "return [1"),
    );
    let unhashable = || predicates::str::contains("cannot be hashed");
    run(dir.path(), &["check"]).failure().stdout(unhashable());
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"])
        .failure()
        .stdout(unhashable());
    run(dir.path(), &["fix", "--write"])
        .failure()
        .stdout(unhashable());
    run(dir.path(), &["check"]).failure().stdout(unhashable());
    assert_eq!(
        read(dir.path(), "src/app.py"),
        pinned.replace("return 1", "return [1")
    );
}

/// A merge left half done leaves conflict markers in a body that pins of two other files follow:
/// outside git, where `check` reads the tree, it fails, names the file, the line of the first
/// marker and the repair once, then the count of the pins it blocks and each of them on a line of
/// its own.
#[test]
fn conflict_markers_in_a_followed_file_are_named_once_above_every_pin_they_block() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(root, "src/helpers.py", "def fee(x):\n    return x + 1\n");
    for (file, name, letter) in [
        ("src/refund.py", "refund", "a"),
        ("src/bill.py", "bill", "b"),
    ] {
        write(
            root,
            file,
            &format!("from src.helpers import fee\n\n\ndef {name}(amount):\n    # § {id}.{letter}\n    return fee(amount)\n"),
        );
    }
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    // Inside git, `check` stops at a conflict block before it reads the tree.
    fs::remove_dir_all(root.join(".git")).unwrap();
    write(
        root,
        "src/helpers.py",
        "def fee(x):\n<<<<<<< HEAD\n    return x + 1\n=======\n    return x + 2\n>>>>>>> other\n",
    );
    let checked = run(root, &["check"]).failure();
    let stdout = String::from_utf8(checked.get_output().stdout.clone()).unwrap();
    let grouped = format!(
        "  ERR src/helpers.py:2: holds merge conflict markers at line 2: resolve them first. It does not parse with the tree-sitter grammar at line 2, so 2 pin(s) that read it cannot be hashed:\n      src/bill.py:5: § {id}.b\n      src/refund.py:5: § {id}.a\n"
    );
    assert!(stdout.contains(&grouped), "{stdout}");
    assert_eq!(stdout.matches("cannot be hashed").count(), 1, "{stdout}");
    assert!(stdout.contains(" 1 error(s)"), "{stdout}");
}

/// Conflict markers inside one function body block only the pins that read that function: a
/// pin that follows a clean function of the same file still hashes and still moves with it, in a
/// tree outside git that `check` reads.
#[test]
fn conflict_markers_in_one_body_leave_the_pins_of_clean_items_of_its_file_hashable() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let clean = "export function fee(x: number): number {\n  const base = x * 2;\n  return base + 1;\n}\n\nexport function cap(x: number): number {\n  return x + 3;\n}\n";
    write(root, "src/helpers.ts", clean);
    for (file, callee, letter) in [("src/refund.ts", "fee", "a"), ("src/bill.ts", "cap", "b")] {
        write(
            root,
            file,
            &format!("import {{ {callee} }} from \"./helpers\";\n\nexport function charge(amount: number): number {{\n  // § {id}.{letter}\n  return {callee}(amount) + 1;\n}}\n"),
        );
    }
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    // Inside git, `check` stops at a conflict block before it reads the tree.
    fs::remove_dir_all(root.join(".git")).unwrap();
    let conflicted = clean.replace(
        "  const base = x * 2;\n",
        "<<<<<<< HEAD\n  const base = x * 2;\n=======\n  const base = x * 3;\n>>>>>>> feature\n",
    );
    write(root, "src/helpers.ts", &conflicted);
    let checked = run(root, &["check"]).failure();
    let stdout = String::from_utf8(checked.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains(&format!(
            "so 1 pin(s) that read it cannot be hashed:\n      src/refund.ts:4: § {id}.a\n"
        )),
        "{stdout}"
    );
    assert!(!stdout.contains("src/bill.ts"), "{stdout}");
    write(
        root,
        "src/helpers.ts",
        &conflicted.replace("return x + 3;", "return x + 4;"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/bill.ts:4: § {id}.b changed since its pin"
        )));
}

/// A parse error in a third file may swallow the declaration a name of the span denotes, which
/// would then read as text and let its body change unseen: the pin fails, naming that file and
/// line, until the file parses, and `diff` names the error rather than a missing declaration.
#[test]
fn a_parse_error_in_the_cone_that_may_swallow_a_callee_fails_its_caller() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let helpers = "def other(x):\n    return [x,\n\n\ndef cap(charge):\n    return charge\n";
    write(root, "src/helpers.py", helpers);
    write(
        root,
        "src/refund.py",
        &format!("from src.helpers import cap\n\n\ndef refund(charge):\n    # § {id}.a\n    return cap(charge)\n"),
    );
    let swallowed = format!("src/refund.py:5: § {id}.a cannot be hashed: it reads `cap`, which denotes no declaration, and src/helpers.py does not parse with the tree-sitter grammar at line 2");
    run(root, &["fix", "--write"])
        .failure()
        .stdout(predicates::str::contains(swallowed.clone()));
    run(root, &["accept", &format!("{id}.a"), "--write"])
        .failure()
        .stdout(predicates::str::contains(swallowed.clone()));
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "ERR src/helpers.py:2: does not parse with the tree-sitter grammar at line 2 (a syntax error, or syntax the grammar does not know), which can hide a declaration, so 1 pin(s) that read it cannot be hashed:\n      src/refund.py:5: § {id}.a, which reads `cap`, a name that denotes no declaration\n"
        )));
    write(root, "src/helpers.py", &helpers.replace("[x,", "[x]"));
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    write(
        root,
        "src/helpers.py",
        &helpers
            .replace("[x,", "[x]")
            .replace("return charge", "return charge * 2"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/refund.py:5: § {id}.a changed since its pin"
        )));
}

/// Valid TypeScript the grammar does not know, an `import("..")` type, closed inside one
/// function: the pins of the other functions of its file, and one that follows one of them from
/// another file, still hash, and the last still moves with the body it follows. A pin that
/// follows the function fails, and its message does not call the code wrong.
#[test]
fn a_grammar_gap_closed_in_a_function_fails_only_the_pins_that_read_it() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let fs = format!(
        "import {{ mkdir, readdir }} from \"node:fs/promises\";\nimport type {{ Dirent }} from \"node:fs\";\n\nexport async function ensureDirs(directory: string): Promise<void> {{\n  // § {id}.a\n  const made = await mkdir(directory);\n}}\n\nexport function hex(bytes: Uint8Array): string {{\n  return Array.from(bytes, (b) => b.toString(16)).join(\"\");\n}}\n\nasync function walk(directory: string, keys: string[]): Promise<void> {{\n  let entries: Dirent[];\n  entries = await readdir(directory, {{ withFileTypes: true }});\n  for (const entry of entries) {{\n    if (entry.isDirectory()) await walk(`${{directory}}/${{entry.name}}`, keys);\n    else keys.push(entry.name);\n  }}\n}}\n\nexport async function listKeys(directory: string): Promise<string[]> {{\n  const keys: string[] = [];\n  // § {id}.b\n  await walk(directory, keys);\n  return keys;\n}}\n"
    );
    write(root, "src/fs.ts", &fs);
    write(
        root,
        "src/open.ts",
        &format!("import {{ hex }} from \"./fs.ts\";\n\nexport function opened(bytes: Uint8Array): string {{\n  // § {id}.b\n  return hex(bytes);\n}}\n"),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    let pinned = read(root, "src/fs.ts");
    write(
        root,
        "src/fs.ts",
        &pinned.replace(
            "let entries: Dirent[];",
            "let entries: import(\"node:fs\").Dirent[];",
        ),
    );
    let gap = "src/fs.ts:24: § {id}.b cannot be hashed: it follows a body whose file does not parse with the tree-sitter grammar at src/fs.ts:14 (a syntax error, or syntax the grammar does not know), which can hide a declaration the body reads.".replace("{id}", &id);
    let grouped = "ERR src/fs.ts:14: does not parse with the tree-sitter grammar at line 14 (a syntax error, or syntax the grammar does not know), which can hide a declaration, so 1 pin(s) that read it cannot be hashed:\n      src/fs.ts:24: § {id}.b\n".replace("{id}", &id);
    let checked = run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(grouped));
    let stdout = String::from_utf8(checked.get_output().stdout.clone()).unwrap();
    assert_eq!(stdout.matches("cannot be hashed").count(), 1, "{stdout}");
    assert!(!stdout.contains("changed since its pin"), "{stdout}");
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["accept", &format!("{id}.b"), "--write"])
        .failure()
        .stdout(predicates::str::contains(gap));
    let moved =
        read(root, "src/fs.ts").replace("b.toString(16)", "b.toString(16).padStart(2, \"0\")");
    write(root, "src/fs.ts", &moved);
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/open.ts:4: § {id}.b changed since its pin"
        )));
}

/// The scheme this binary implements, as `--version` writes it.
fn binary_scheme() -> String {
    let out = com().arg("--version").output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .rsplit_once("hashing scheme ")
        .unwrap()
        .1
        .to_string()
}

#[test]
fn remint_rewrites_digests_only_after_a_recorded_scheme_change_and_ids_otherwise() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(
        root,
        &[
            "commit",
            "--no-verify",
            "--allow-empty",
            "-m",
            &format!("scheme\n\nSilcrow-Scheme: {}", binary_scheme()),
        ],
    );
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("The workload fails open.", "The workload fails open now."),
    );
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains("DRIFT").not());
    assert_ne!(law_id(root, "docs/decisions/graph.md"), id);
    run(root, &["check"]).success();
}

/// A boundary drifted by the hashing scheme alone tells no caller's law to re-read: the scheme
/// moved no code they reach. An edit of its body does.
#[test]
fn a_boundary_the_scheme_alone_drifted_names_no_caller_to_re_read() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Billing\n\n**§ +tax VAT is seven percent.**\n\n**§ +total The total adds VAT.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn vat(x: u32) -> u32 {\n    // § +tax\n    x * 7\n}\n\npub fn total(x: u32) -> u32 {\n    // § +total\n    x + vat(x)\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["add", "."]);
    let msg = format!("init\n\nSilcrow-Scheme: {}", binary_scheme());
    git(root, &["commit", "--no-verify", "-qm", &msg]);
    let pinned = read(root, "src/lib.rs");
    let old: String = pinned
        .lines()
        .map(|line| match line.split_once('@') {
            Some((head, _)) => format!("{head}@00000\n"),
            None => format!("{line}\n"),
        })
        .collect();
    write(root, "src/lib.rs", &old);
    git(
        root,
        &["commit", "--no-verify", "-qam", "old\n\nSilcrow-Scheme: 1"],
    );
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(out.contains("the hashing scheme moved"), "{out}");
    assert!(!out.contains("callers carry"), "{out}");
    write(root, "src/lib.rs", &pinned.replace("x * 7", "x * 8"));
    let msg = format!("edit\n\nSilcrow-Scheme: {}", binary_scheme());
    git(root, &["commit", "--no-verify", "-qam", &msg]);
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(out.contains("drifted; callers carry § "), "{out}");
}

/// `closed_tree` with every pin as an older scheme wrote it, committed as that scheme.
fn old_scheme_tree() -> (tempfile::TempDir, String) {
    let (dir, id) = closed_tree();
    let lib = read(dir.path(), "src/lib.rs");
    let old: String = lib
        .lines()
        .map(|line| match line.split_once('@') {
            Some((head, _)) => format!("{head}@00000\n"),
            None => format!("{line}\n"),
        })
        .collect();
    write(dir.path(), "src/lib.rs", &old);
    git(
        dir.path(),
        &[
            "commit",
            "--no-verify",
            "-qam",
            "old scheme\n\nSilcrow-Scheme: 1",
        ],
    );
    run(dir.path(), &["check"]).failure();
    (dir, id)
}

#[test]
fn remint_digests_rewrites_every_pin_unchanged_since_head() {
    let (dir, _) = old_scheme_tree();
    run(dir.path(), &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains("DRIFT").not());
    run(dir.path(), &["check"]).success();
}

#[test]
fn remint_digests_never_repins_a_drifted_span() {
    let (dir, id) = old_scheme_tree();
    drift_run(dir.path());
    run(dir.path(), &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "DRIFT src/lib.rs:2: § {id}.a"
        )));
    assert!(read(dir.path(), "src/lib.rs").contains(&format!("§ {id}.a@00000")));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`"
        )));
}

/// A pin whose file a later commit changed outside what it reads cannot be shown to have held
/// under the old scheme: `fix --remint` says so, not that its code moved, and names the read and
/// the one `accept`. A pin whose inputs changed since `HEAD` is named as moved.
#[test]
fn remint_names_a_pin_it_cannot_show_held_apart_from_one_that_moved() {
    let (dir, id) = old_scheme_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n    retry();",
            "pub fn extra() {\n    retry(); log();",
        ),
    );
    git(
        root,
        &["commit", "-q", "--no-verify", "-am", "outside the pins"],
    );
    let out = stdout_of(&run(root, &["fix", "--remint"]).success());
    let line = out
        .lines()
        .find(|line| line.contains(&format!("DRIFT src/lib.rs:7: § {id}.b")))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        line.contains("nothing shows that scheme 1 pinned it"),
        "{line}"
    );
    assert!(!out.contains("code moved"), "{out}");
    assert!(
        out.contains(&format!(
            "Read each with `silcrow diff --law <address>`, then accept them in one call: `silcrow accept {id}.a {id}.b`"
        )),
        "{out}"
    );
    drift_run(root);
    let out = stdout_of(&run(root, &["fix", "--remint"]).success());
    let line = out
        .lines()
        .find(|line| line.contains(&format!("DRIFT src/lib.rs:2: § {id}.a")))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains("what it reads changed since HEAD"), "{line}");
}

/// A drift a commit with no hook left, still there after the remint commit, names what moved
/// since the commit that wrote its digest, not the scheme alone.
#[test]
fn a_drift_left_after_a_remint_names_what_moved_since_its_digest_was_written() {
    let (dir, id) = old_scheme_tree();
    let root = dir.path();
    drift_run(root);
    git(root, &["commit", "-q", "--no-verify", "-am", "drift"]);
    run(root, &["fix", "--remint", "--write"]).success();
    git(
        root,
        &[
            "commit",
            "-q",
            "--no-verify",
            "--allow-empty",
            "-am",
            &format!("remint\n\nSilcrow-Scheme: {}", binary_scheme()),
        ],
    );
    let out = stdout_of(&run(root, &["check"]).failure());
    let line = out
        .lines()
        .find(|line| line.contains(&format!("§ {id}.a changed")))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains("its span reads otherwise"), "{line}");
    assert!(line.contains("the commit that wrote its digest"), "{line}");
}

/// With no `Silcrow-Scheme` anywhere in the history and more pins drifted than held, `check`
/// prints the steps of a scheme change, `fix --remint` re-pins each pin whose inputs held since
/// the commit that wrote its digest, and after a drift both pins of the edited file keep theirs.
/// One drift beside a pin that holds is no scheme change, and prints no steps.
#[test]
fn with_no_recorded_scheme_every_pin_drifted_prints_the_steps_and_remints() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    let old: String = lib
        .lines()
        .map(|line| match line.split_once('@') {
            Some((head, _)) => format!("{head}@00000\n"),
            None => format!("{line}\n"),
        })
        .collect();
    write(root, "src/lib.rs", &old);
    git(root, &["commit", "--no-verify", "-qam", "pinned elsewhere"]);
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(
        out.starts_with("No commit in the history of HEAD records a hashing scheme"),
        "{out}"
    );
    let pinned = read(root, "src/lib.rs");
    let drifted = pinned.replacen("    retry();\n}", "    retry(); log();\n}", 1);
    write(root, "src/lib.rs", &drifted);
    git(root, &["commit", "--no-verify", "-qam", "drift"]);
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "DRIFT src/lib.rs:2: § {id}.a"
        )));
    assert!(read(root, "src/lib.rs").contains(&format!("§ {id}.a@00000")));
    git(root, &["reset", "-q", "--hard", "HEAD~1"]);
    run(root, &["fix", "--remint", "--write"]).success();
    run(root, &["check"]).success();
    let reminted = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &reminted.replacen("    retry();\n}", "    retry(); log();\n}", 1),
    );
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(!out.contains("records a hashing scheme"), "{out}");
}

/// `closed_tree` with a third clause pinned in a YAML file beside the two Rust pins, committed.
fn rust_and_yaml_tree() -> (tempfile::TempDir, String) {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n- (c) Deploy with retries.\n"),
    );
    write(
        root,
        "ci/deploy.yaml",
        &format!("deploy:\n  # § {id}.c\n  retries: 3\n  image: app\n"),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-qm", "deploy"]);
    (dir, id)
}

/// Writes every pin of `files` as another release wrote it, committed under the trailer `scheme`.
fn pinned_under(root: &std::path::Path, files: &[&str], scheme: &str) {
    for rel in files {
        let old: String = read(root, rel)
            .lines()
            .map(|line| match line.split_once('@') {
                Some((head, _)) => format!("{head}@00000\n"),
                None => format!("{line}\n"),
            })
            .collect();
        write(root, rel, &old);
    }
    git(
        root,
        &[
            "commit",
            "--no-verify",
            "-qam",
            &format!("pinned by another release\n\nSilcrow-Scheme: {scheme}"),
        ],
    );
}

/// A bump of the YAML part alone moves no Rust pin: the steps name YAML alone, `fix --remint`
/// rewrites the YAML pin and leaves the Rust pins, here written by no scheme, as they are, and
/// their drift names no scheme.
#[test]
fn a_yaml_bump_alone_remints_only_the_yaml_pins() {
    let (dir, id) = rust_and_yaml_tree();
    let root = dir.path();
    let scheme: Vec<String> = binary_scheme()
        .split(' ')
        .map(|part| match part.starts_with("yaml=") {
            true => "yaml=1".to_string(),
            false => part.to_string(),
        })
        .collect();
    let scheme = scheme.join(" ");
    assert!(scheme.contains("yaml=1"), "{scheme}");
    pinned_under(root, &["src/lib.rs", "ci/deploy.yaml"], &scheme);
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(
        out.contains(&format!(
            "records hashing scheme {scheme}, and this binary hashes with scheme {}: the scheme moved for yaml from 1 to ",
            binary_scheme()
        )),
        "{out}"
    );
    let yaml = out
        .lines()
        .find(|line| line.contains("ci/deploy.yaml"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        yaml.contains("the hashing scheme moved for yaml from 1 to "),
        "{yaml}"
    );
    let out = stdout_of(&run(root, &["fix", "--remint", "--write"]).success());
    assert!(out.contains("REMINT-DIGEST ci/deploy.yaml"), "{out}");
    let reminted = format!("REMINT ci/deploy.yaml:2: § {id}.c was reminted");
    assert!(out.contains(&reminted), "{out}");
    assert!(
        out.contains("byte(s) and 0 followed body(ies) now"),
        "{out}"
    );
    assert!(!out.contains("src/lib.rs"), "{out}");
    assert!(!read(root, "ci/deploy.yaml").contains("@00000"));
    assert_eq!(read(root, "src/lib.rs").matches("@00000").count(), 2);
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(!out.contains("ci/deploy.yaml"), "{out}");
    for clause in ["a", "b"] {
        let line = out
            .lines()
            .find(|line| line.contains(&format!("§ {id}.{clause} changed")))
            .unwrap_or_else(|| panic!("{out}"));
        assert!(!line.contains("hashing scheme"), "{line}");
    }
    // A check that compares across the remint names the pin it rewrote, with what it reads now.
    let msg = format!(
        "remint\n\nSilcrow-Op: remint\nSilcrow-Scheme: {}",
        binary_scheme()
    );
    git(root, &["commit", "--no-verify", "-qam", &msg]);
    let out = stdout_of(&run(root, &["check", "--base", "HEAD~1"]).failure());
    assert!(
        out.contains(&format!("ci/deploy.yaml:2: § {id}.c was reminted")),
        "{out}"
    );
}

/// Every pin hashes the text of its law, so a bump of the Markdown part remints the Rust pins
/// and the YAML pin alike.
#[test]
fn a_markdown_bump_remints_every_pin_whose_law_text_it_reads() {
    let (dir, id) = rust_and_yaml_tree();
    let root = dir.path();
    let scheme = format!("{} md=1", binary_scheme());
    pinned_under(root, &["src/lib.rs", "ci/deploy.yaml"], &scheme);
    let out = stdout_of(&run(root, &["check"]).failure());
    let rust = out
        .lines()
        .find(|line| line.contains(&format!("§ {id}.a changed")))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        rust.contains("the hashing scheme moved for md from 1 to "),
        "{rust}"
    );
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains("DRIFT").not());
    assert!(!read(root, "src/lib.rs").contains("@00000"));
    assert!(!read(root, "ci/deploy.yaml").contains("@00000"));
    run(root, &["check"]).success();
}

/// The single number older releases wrote reads as every part at that number.
#[test]
fn an_old_single_number_trailer_reads_as_every_part_at_that_number() {
    let (dir, _) = rust_and_yaml_tree();
    let root = dir.path();
    pinned_under(root, &["src/lib.rs", "ci/deploy.yaml"], "1");
    let out = stdout_of(&run(root, &["check"]).failure());
    assert!(
        out.starts_with("The history of HEAD records hashing scheme 1,"),
        "{out}"
    );
    let moved = out
        .lines()
        .next()
        .and_then(|line| line.split_once("the scheme moved for "))
        .unwrap_or_else(|| panic!("{out}"))
        .1;
    for part in ["core", "md", "rust", "js", "python", "yaml", "fallback"] {
        assert!(moved.contains(part), "{part}: {out}");
    }
    assert!(moved.contains(" from 1 to "), "{out}");
    run(root, &["fix", "--remint", "--write"]).success();
    run(root, &["check"]).success();
}

/// A history that records the single number first and parts later reads its last trailer: the
/// Rust pins that the first remint settled stay, the YAML pin a later bump moved remints, and
/// `log` and `stats --history` read both trailers.
#[test]
fn a_mixed_history_reads_its_last_trailer() {
    let (dir, id) = rust_and_yaml_tree();
    let root = dir.path();
    pinned_under(root, &["src/lib.rs", "ci/deploy.yaml"], "1");
    run(root, &["fix", "--remint", "--write"]).success();
    git(
        root,
        &[
            "commit",
            "--no-verify",
            "-qam",
            &format!(
                "remint\n\nSilcrow-Op: remint\nSilcrow-Scheme: {}",
                binary_scheme()
            ),
        ],
    );
    run(root, &["check"]).success();
    let rust = read(root, "src/lib.rs");
    pinned_under(
        root,
        &["ci/deploy.yaml"],
        &format!("{} yaml=1", binary_scheme()),
    );
    let out = stdout_of(&run(root, &["fix", "--remint", "--write"]).success());
    assert!(out.contains("REMINT-DIGEST ci/deploy.yaml"), "{out}");
    assert_eq!(read(root, "src/lib.rs"), rust);
    run(root, &["check"]).success();
    run(root, &["log", &id]).success();
    run(root, &["stats", "--history"]).success();
}

/// A commit that runs no hook, `--no-verify`, a cherry-pick or `git am`, can leave `HEAD` with a
/// pin that drifted under the scheme that wrote it: `HEAD` alone cannot tell, so a pin whose span
/// changed after the commit that wrote its digest keeps it, named for `accept`.
#[test]
fn remint_digests_never_repins_a_span_that_drifted_in_a_commit_with_no_hook() {
    let (dir, id) = old_scheme_tree();
    let root = dir.path();
    drift_run(root);
    git(root, &["commit", "-q", "--no-verify", "-am", "drift"]);
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "DRIFT src/lib.rs:2: § {id}.a"
        )));
    assert!(read(root, "src/lib.rs").contains(&format!("§ {id}.a@00000")));
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`"
        )));
}

#[test]
fn fix_has_one_remint_flag_and_no_base() {
    let (dir, _) = closed_tree();
    for flag in ["--remint-digests", "--base"] {
        run(dir.path(), &["fix", "--remint", flag, "HEAD"])
            .code(2)
            .stderr(predicates::str::contains(format!(
                "unexpected argument '{flag}'"
            )));
    }
}

#[test]
fn fix_pins_a_new_marker() {
    let (dir, id) = closed_tree();
    add_landed_clause(dir.path(), &id);
    let text = fs::read_to_string(dir.path().join("src/lib.rs")).unwrap();
    assert!(text.contains(&format!("§ {id}.d@")), "{text}");
}

/// The text of the JSON group `key`, up to the group printed after it.
fn diff_json(dir: &std::path::Path, args: &[&str]) -> serde_json::Value {
    let mut args = args.to_vec();
    if !args.contains(&"--json") {
        args.push("--json");
    }
    let out = run(dir, &args).success();
    serde_json::from_slice(&out.get_output().stdout).unwrap()
}

#[test]
fn diff_lists_a_repinned_behaviour_change_as_accepted() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    run(dir.path(), &["accept", &format!("{id}.b"), "--write"]).success();
    let json = diff_json(dir.path(), &["diff", "--json"]);
    assert_eq!(json["remint"], serde_json::Value::Null, "{json}");
    let law = law(&json, &id);
    assert_eq!(law["status"], "accepted", "{json}");
    let clause = &law["clauses"][0];
    assert_eq!(clause["text"]["new"], "Retry for 30s.", "{json}");
    let pin = &pins(clause)[0];
    assert_eq!(pin["kind"], "accepted", "{json}");
    assert!(pin["new"].as_str().unwrap().contains("log();"), "{json}");
    assert_eq!(json["laws"].as_array().unwrap().len(), 1, "{json}");
}

#[test]
fn diff_opens_with_a_struck_law_its_clauses_and_their_removed_markers() {
    let (dir, id) = closed_tree();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("The workload fails open.", "~~The workload fails open.~~"),
    );
    write(dir.path(), "src/lib.rs", "pub fn other() {}\n");
    let json = diff_json(dir.path(), &["diff", "--json"]);
    let law = law(&json, &id);
    assert_eq!(law["status"], "retired", "{json}");
    assert_eq!(law["sentence"]["status"], "retired", "{json}");
    assert_eq!(
        law["sentence"]["text"]["old"], "The workload fails open.",
        "{json}"
    );
    assert_eq!(law["note"], "docs/decisions/graph.md", "{json}");
    let clauses = law["clauses"].as_array().unwrap();
    let texts: Vec<(&str, &str)> = clauses
        .iter()
        .map(|c| {
            (
                c["address"].as_str().unwrap(),
                c["text"]["old"].as_str().unwrap(),
            )
        })
        .collect();
    let (a, b) = (format!("{id}.a"), format!("{id}.b"));
    assert_eq!(
        texts,
        [
            (a.as_str(), "Retry for 30s."),
            (b.as_str(), "Never fail closed.")
        ]
    );
    let pin = &pins(&clauses[0])[0];
    assert_eq!(pin["kind"], "removed", "{json}");
    assert!(
        pin["old"]
            .as_str()
            .unwrap()
            .starts_with(&format!("pub fn run() {{\n    // § {id}.a@")),
        "{json}"
    );
    assert_eq!(clauses[0]["locations"][0]["path"], "src/lib.rs", "{json}");
    assert_eq!(json["laws"].as_array().unwrap().len(), 1, "{json}");
}

#[test]
fn diff_lists_a_new_clause_as_declared() {
    let (dir, id) = closed_tree();
    add_landed_clause(dir.path(), &id);
    let json = diff_json(dir.path(), &["diff", "--json"]);
    let clause = law(&json, &id)["clauses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["letter"] == "d")
        .unwrap_or_else(|| panic!("{json}"))
        .clone();
    assert_eq!(clause["status"], "new", "{json}");
    assert_eq!(clause["text"]["new"], "New clause.", "{json}");
}

#[test]
fn diff_lists_a_behaviour_change_across_a_scheme_move_as_accepted() {
    let (dir, id) = closed_tree();
    git(
        dir.path(),
        &[
            "commit",
            "--no-verify",
            "--allow-empty",
            "-m",
            "old scheme\n\nSilcrow-Scheme: 1",
        ],
    );
    drift_run(dir.path());
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    run(dir.path(), &["accept", &format!("{id}.b"), "--write"]).success();
    run(dir.path(), &["diff", "--json", "HEAD"])
        .success()
        .stdout(predicates::str::contains("\"remint\": true").not())
        .stdout(predicates::str::contains("\"kind\": \"accepted\""))
        .stdout(predicates::str::contains("log();"));
}

#[test]
fn diff_folds_repins_over_the_same_spans_across_a_scheme_move() {
    let (dir, id) = closed_tree();
    let lib = read(dir.path(), "src/lib.rs");
    let digest = |letter: &str| {
        let pin = format!("§ {id}.{letter}@");
        let at = lib.find(&pin).unwrap() + pin.len();
        lib[at..at + 5].to_string()
    };
    let old = lib
        .replace(&digest("a"), "aaaaa")
        .replace(&digest("b"), "bbbbb");
    write(dir.path(), "src/lib.rs", &old);
    git(dir.path(), &["add", "."]);
    git(
        dir.path(),
        &[
            "commit",
            "--no-verify",
            "-m",
            "old scheme\n\nSilcrow-Scheme: 1",
        ],
    );
    write(dir.path(), "src/lib.rs", &lib);
    run(dir.path(), &["diff", "--json", "HEAD"])
        .success()
        .stdout(predicates::str::contains(
            "\"remint\": true,\n  \"pinned\": 2",
        ));
}

#[test]
fn diff_verbose_lists_each_pin_a_scheme_move_folds() {
    let (dir, id) = closed_tree();
    let lib = read(dir.path(), "src/lib.rs");
    let digest = |letter: &str| {
        let pin = format!("§ {id}.{letter}@");
        let at = lib.find(&pin).unwrap() + pin.len();
        lib[at..at + 5].to_string()
    };
    let old = lib
        .replace(&digest("a"), "aaaaa")
        .replace(&digest("b"), "bbbbb");
    write(dir.path(), "src/lib.rs", &old);
    git(
        dir.path(),
        &[
            "commit",
            "--no-verify",
            "-qam",
            "old scheme\n\nSilcrow-Scheme: 1",
        ],
    );
    write(dir.path(), "src/lib.rs", &lib);
    let folded = diff_json(dir.path(), &["diff", "--json", "HEAD"]);
    assert_eq!(folded["pinned"], 2, "{folded}");
    assert_eq!(folded["laws"], serde_json::json!([]), "{folded}");
    let listed = diff_json(dir.path(), &["diff", "--json", "HEAD", "--verbose"]);
    assert_eq!(listed["pinned"], 2, "{listed}");
    let changed: Vec<String> = parts(&listed)
        .iter()
        .filter(|part| pins(part).iter().any(|pin| pin["kind"] == "changed"))
        .map(|part| part["address"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(changed, [format!("{id}.a"), format!("{id}.b")], "{listed}");
}

#[test]
fn diff_shows_the_callee_that_drifted_an_unchanged_caller() {
    let (dir, id) = closed_tree();
    write(
        dir.path(),
        "src/lib.rs",
        &read(dir.path(), "src/lib.rs")
            .replace("fn retry() {}\n", "fn retry() {\n    once();\n}\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    run(dir.path(), &["accept", &format!("{id}.b"), "--write"]).success();
    run(dir.path(), &["check"]).success();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "--no-verify", "-m", "callee"]);
    write(
        dir.path(),
        "src/lib.rs",
        &read(dir.path(), "src/lib.rs").replace("    once();\n", "    twice();\n"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!("accept {id}.a")));
    let callee = |json: &serde_json::Value| {
        parts(json)
            .iter()
            .flat_map(|part| part["locations"].as_array().unwrap().clone())
            .flat_map(|location| location["callees"].as_array().unwrap().clone())
            .find(|callee| callee["name"] == "retry")
            .map(|callee| match callee["shared"].as_u64() {
                // A callee more than one place reads keeps its patch in `shared`.
                Some(at) => json["shared"][at as usize].clone(),
                None => callee,
            })
            .map(|callee| {
                (
                    callee["path"].as_str().unwrap().to_string(),
                    callee["old"].as_str().unwrap().to_string(),
                    callee["new"].as_str().unwrap().to_string(),
                )
            })
    };
    let want = Some((
        "src/lib.rs".to_string(),
        "fn retry() {\n    once();\n}".to_string(),
        "fn retry() {\n    twice();\n}".to_string(),
    ));
    let drifted = diff_json(dir.path(), &["diff", "--json", "HEAD"]);
    assert_eq!(callee(&drifted), want, "{drifted}");
    let kinds: Vec<serde_json::Value> = parts(&drifted)
        .iter()
        .flat_map(pins)
        .map(|p| p["kind"].clone())
        .collect();
    assert!(kinds.contains(&"drift".into()), "{drifted}");
    assert!(drifted.to_string().contains("Retry for 30s."), "{drifted}");
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    run(dir.path(), &["accept", &format!("{id}.b"), "--write"]).success();
    let accepted = diff_json(dir.path(), &["diff", "--json", "HEAD"]);
    assert_eq!(accepted["remint"], serde_json::Value::Null, "{accepted}");
    assert_eq!(callee(&accepted), want, "{accepted}");
}

fn read(dir: &std::path::Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

/// `closed_tree` with its carrying sentence reworded, the edit `accept` and `--remint` take.
fn reword(dir: &std::path::Path) {
    let note = read(dir, "docs/decisions/graph.md");
    write(
        dir,
        "docs/decisions/graph.md",
        &note.replace(
            "The workload fails open.",
            "The workload always fails open.",
        ),
    );
}

#[test]
fn fix_remint_keeps_a_published_legacy_id_through_a_later_accept() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a> The workload fails open.**\n\n- (a) Retry for 30s.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § abcdefgh1.a\n    retry();\n}\n\nfn retry() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "legacy scheme"]);
    git(root, &["checkout", "-b", "work"]);
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicates::str::contains(
            "ALIAS docs/decisions/graph.md keeps #abcdefgh1",
        ));
    assert!(read(root, "docs/decisions/graph.md").contains("<a id=\"abcdefgh1\"></a>"));
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    reword(root);
    let id = law_id(root, "docs/decisions/graph.md");
    run(root, &["accept", &id, "--write"]).success();
    run(
        root,
        &[
            "accept",
            &format!("{}.a", law_id(root, "docs/decisions/graph.md")),
            "--write",
        ],
    )
    .success();
    assert!(read(root, "docs/decisions/graph.md").contains("<a id=\"abcdefgh1\"></a>"));
    run(root, &["check"]).success();
}

/// Every address `diff` lists as `how` against its comparison point: retired, removed or deleted.
fn gone(dir: &std::path::Path, how: &str) -> Vec<String> {
    let out = run(dir, &["diff", "--json"]).success();
    let json: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let mut found: Vec<String> = parts(&json)
        .into_iter()
        .flat_map(|part| part["changes"].as_array().unwrap().clone())
        .filter(|c| c["kind"] == how)
        .map(|c| c["address"].as_str().unwrap().to_string())
        .collect();
    found.sort();
    found
}

/// The sentence and the clauses of every law of a `diff --json` review.
fn parts(json: &serde_json::Value) -> Vec<serde_json::Value> {
    json["laws"]
        .as_array()
        .unwrap_or_else(|| panic!("no laws: {json}"))
        .iter()
        .flat_map(|law| {
            std::iter::once(law["sentence"].clone())
                .chain(law["clauses"].as_array().unwrap().clone())
        })
        .collect()
}

/// The law `id` of a `diff --json` review.
fn law<'a>(json: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    json["laws"]
        .as_array()
        .unwrap()
        .iter()
        .find(|law| law["id"] == id)
        .unwrap_or_else(|| panic!("no law {id}: {json}"))
}

/// Every pin of every place of `part`.
fn pins(part: &serde_json::Value) -> Vec<serde_json::Value> {
    part["locations"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|location| location["pins"].as_array().unwrap().clone())
        .collect()
}

#[test]
fn a_published_law_declared_again_under_a_new_id_passes_check_and_diff_lists_it_deleted() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a> The workload fails open.**\n\n- (a) Retry for 30s.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § abcdefgh1.a\n    retry();\n}\n\nfn retry() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "legacy scheme"]);
    git(root, &["checkout", "-b", "work"]);
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime\n\n**§ +workload The workload fails open.**\n\n- (a) Retry for 30s.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § +workload.a\n    retry();\n}\n\nfn retry() {}\n",
    );
    run(root, &["fix", "--write"]).success();
    let note = read(root, "docs/decisions/graph.md");
    assert!(!note.contains("abcdefgh1"), "{note}");
    run(root, &["check"]).success();
    let deleted = gone(root, "deleted");
    assert!(deleted.contains(&"abcdefgh1".to_string()), "{deleted:?}");
    assert!(deleted.contains(&"abcdefgh1.a".to_string()), "{deleted:?}");
    assert!(gone(root, "retired").is_empty());
}

#[test]
fn fix_remint_of_a_reworded_published_law_holds_it_through_its_alias() {
    let (dir, id) = closed_tree();
    git(dir.path(), &["checkout", "-b", "work"]);
    reword(dir.path());
    run(dir.path(), &["fix", "--remint", "--write"]).success();
    let note = read(dir.path(), "docs/decisions/graph.md");
    assert!(note.contains(&format!("<a id=\"{id}\"></a>")), "{note}");
    let new = law_id(dir.path(), "docs/decisions/graph.md");
    for letter in ["a", "b"] {
        run(
            dir.path(),
            &["accept", &format!("{new}.{letter}"), "--write"],
        )
        .success();
    }
    run(dir.path(), &["check"])
        .success()
        .stdout(predicates::str::contains("published").not());
}

#[test]
fn a_published_alias_anchor_deleted_passes_check_and_diff_lists_it_deleted() {
    let (dir, old) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-b", "remint"]);
    reword(root);
    run(root, &["accept", &old, "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "remint"]);
    git(root, &["branch", "-f", "main"]);
    git(root, &["checkout", "-b", "work"]);
    let note = read(root, "docs/decisions/graph.md");
    let anchor = format!("<a id=\"{old}\"></a>");
    assert!(note.contains(&anchor), "{note}");
    write(root, "docs/decisions/graph.md", &note.replace(&anchor, ""));
    run(root, &["check"]).success();
    assert_eq!(gone(root, "deleted"), vec![old]);
}

#[test]
fn a_pointer_on_an_alias_resolves_with_a_warning_and_fix_rewrites_it() {
    let (dir, old) = closed_tree();
    git(dir.path(), &["checkout", "-b", "work"]);
    reword(dir.path());
    run(dir.path(), &["accept", &old, "--write"]).success();
    let new = law_id(dir.path(), "docs/decisions/graph.md");
    assert_ne!(new, old);
    // A marker and a cite written on another branch, against the published id.
    let lib = read(dir.path(), "src/lib.rs");
    write(
        dir.path(),
        "src/lib.rs",
        &lib.replace(&format!("// § {new}.a@"), &format!("// § {old}.a@")),
    );
    write(
        dir.path(),
        "docs/decisions/other.md",
        &format!("# Other\n\nIt follows [§ {old}](graph.md#{old}).\n"),
    );
    run(dir.path(), &["check"])
        .success()
        .stdout(predicates::str::contains(format!(
            "`{old}.a` names an alias anchor of § {new}. Run `silcrow fix`"
        )))
        .stdout(predicates::str::contains(format!(
            "`{old}` names an alias anchor of § {new}."
        )));
    run(dir.path(), &["fix", "--write"]).success();
    assert_eq!(read(dir.path(), "src/lib.rs"), lib);
    assert_eq!(
        read(dir.path(), "docs/decisions/other.md"),
        format!("# Other\n\nIt follows [§ {new}](graph.md#{new}).\n")
    );
    assert!(read(dir.path(), "docs/decisions/graph.md").contains(&format!("<a id=\"{old}\"></a>")));
    run(dir.path(), &["check"])
        .success()
        .stdout(predicates::str::contains("alias anchor").not());
}

#[test]
fn fix_mints_a_provisional_cite_into_its_text_and_its_anchor() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/l1.md",
        "# L1\n\n**§ +l1 Rule one holds.**\n",
    );
    write(
        root,
        "docs/decisions/c1.md",
        "# C\n\nSee [§ +l1](l1.md#l1).\n\nAlso [+l1](l1.md#+l1).\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    let id = law_id(root, "docs/decisions/l1.md");
    assert_eq!(
        read(root, "docs/decisions/c1.md"),
        format!("# C\n\nSee [§ {id}](l1.md#{id}).\n\nAlso [{id}](l1.md#{id}).\n")
    );
}

#[test]
fn a_burned_letter_gone_from_the_tree_passes_check_and_diff_lists_it_removed() {
    let (dir, id) = closed_tree();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("- (b) Never fail closed.", "- (b) **Retired.**"),
    );
    let lib = read(dir.path(), "src/lib.rs");
    let marker = lib
        .lines()
        .find(|line| line.contains(&format!("§ {id}.b@")))
        .unwrap()
        .to_string();
    write(
        dir.path(),
        "src/lib.rs",
        &lib.replace(&format!("{marker}\n"), ""),
    );
    run(dir.path(), &["check"]).success();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "--no-verify", "-m", "retire b"]);
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("\n- (b) **Retired.**\n", ""),
    );
    run(dir.path(), &["check"]).success();
    assert_eq!(gone(dir.path(), "removed"), vec![format!("{id}.b")]);
}

#[test]
fn a_struck_law_deleted_passes_check_and_diff_lists_it_removed() {
    let (dir, id) = closed_tree();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &note.replace("The workload fails open.", "~~The workload fails open.~~"),
    );
    let lib = read(dir.path(), "src/lib.rs");
    let kept: Vec<&str> = lib.lines().filter(|l| !l.contains('§')).collect();
    write(dir.path(), "src/lib.rs", &(kept.join("\n") + "\n"));
    run(dir.path(), &["check"]).success();
    git(dir.path(), &["add", "."]);
    git(
        dir.path(),
        &["commit", "--no-verify", "-m", "retire the law"],
    );
    write(
        dir.path(),
        "docs/decisions/graph.md",
        "## Runtime without us\n",
    );
    run(dir.path(), &["check"]).success();
    assert_eq!(
        gone(dir.path(), "removed"),
        vec![id.clone(), format!("{id}.a"), format!("{id}.b")]
    );
}

#[test]
fn diff_runs_on_a_detached_head() {
    let (dir, _) = closed_tree();
    git(dir.path(), &["checkout", "--detach"]);
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["diff", "HEAD", "HEAD"]).success();
    run(dir.path(), &["diff", "HEAD"]).success();
    run(dir.path(), &["diff", "HEAD.."]).success();
}

#[test]
fn a_mention_in_a_documentation_file_is_a_cite_check_resolves() {
    let (dir, id) = closed_tree();
    let agents = read(dir.path(), "AGENTS.md");
    write(
        dir.path(),
        "AGENTS.md",
        &agents.replacen("<silcrow ", "<silcrow docs=\"README.md\" ", 1),
    );
    run(dir.path(), &["install", "--write"]).success();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &format!("{note}\n- (c) ~~Retired duty.~~\n"),
    );
    write(
        dir.path(),
        "README.md",
        &format!(
            "# Guide\n\nRetry holds, § {id}.a. The old duty § {id}.c is gone.\n\nEscaped: `§ hhhhhhhh7`.\n\n```\n§ hhhhhhhh7\n```\n\n<!-- § {id}.a -->\n"
        ),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicates::str::contains(format!(
            "README.md:3: `§ {id}.c` names a retired or struck clause."
        )))
        .stdout(predicates::str::contains("hhhhhhhh7").not());
    write(
        dir.path(),
        "README.md",
        &format!("# Guide\n\nSee § {id}.q and § hhhhhhhh7.\n"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "README.md:3: `{id}.q` points at clause (q), which § {id} never authored."
        )))
        .stdout(predicates::str::contains(
            "README.md:3: `hhhhhhhh7` points to a target that was never declared.",
        ));
}

#[test]
fn moving_the_decisions_folder_keeps_a_published_id_as_an_alias_anchor() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::rename(root.join("docs/decisions"), root.join("notes/decisions")).unwrap();
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    fs::write(
        root.join("AGENTS.md"),
        agents.replace(
            "notes=\"docs/decisions/**/*.md\"",
            "notes=\"notes/decisions/**/*.md\"",
        ),
    )
    .unwrap();
    edit(
        root,
        "notes/decisions/graph.md",
        "The workload fails open.",
        "The workload always fails open.",
    );
    run(root, &["accept", &id, "--write"])
        .success()
        .stdout(predicates::str::contains(format!("keeps #{id}")));
}

#[test]
fn a_comparing_check_names_each_repinned_address() {
    let (dir, id) = closed_tree();
    run(dir.path(), &["check", "--base", "main"]).success();
    git(dir.path(), &["checkout", "-q", "-b", "work"]);
    drift_run(dir.path());
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    run(dir.path(), &["accept", &format!("{id}.b"), "--write"]).success();
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {id}.a carries @"
        )))
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:7: § {id}.b carries @"
        )))
        .stdout(predicates::str::contains("it was re-pinned"))
        .stdout(predicates::str::starts_with(format!(
            "# Silcrow: 2 change(s) named for the person who merges\n\n- [.] § {id}: 2\n"
        )))
        .stdout(predicates::str::contains(format!(
            "  [.] § {id}, 2 change(s):\n"
        )))
        .stdout(predicates::str::contains("\n# Silcrow review against main\n"))
        .stdout(predicates::str::contains(format!(
            "### {id}.a: behaviour change accepted"
        )))
        .stdout(predicates::str::contains(
            "Changed since the comparison point, named for the person who merges, as the packet above shows:",
        ))
        .stdout(predicates::str::contains(
            "0 error(s), 0 warning(s), 2 change(s) named.",
        ));
}

#[test]
fn a_comparing_check_names_a_new_marker_beside_a_kept_pin_as_added() {
    let (dir, id) = closed_tree();
    git(dir.path(), &["checkout", "-q", "-b", "work"]);
    let lib = read(dir.path(), "src/lib.rs");
    write(
        dir.path(),
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n",
            &format!("pub fn extra() {{\n    // § {id}.a\n"),
        ),
    );
    run(dir.path(), &["accept", &format!("{id}.a"), "--write"]).success();
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:12: § {id}.a carries a pin main did not hold"
        )))
        .stdout(predicates::str::contains(
            "for an address it held: it was added.",
        ))
        .stdout(predicates::str::contains("1 change(s) named."));
}

#[test]
fn a_fresh_clone_on_a_detached_head_is_held_to_origin_of_the_default_branch() {
    let (origin, _) = closed_tree();
    let clone = tempdir().unwrap();
    let status = std::process::Command::new("git")
        .args(["clone", "-q", "--template="])
        .arg(origin.path())
        .arg(clone.path())
        .status()
        .unwrap();
    assert!(status.success());
    git(clone.path(), &["checkout", "-q", "--detach"]);
    git(clone.path(), &["branch", "-q", "-D", "main"]);
    run(clone.path(), &["check"])
        .success()
        .stdout(predicates::str::contains("pre-commit is missing"))
        .stdout(predicates::str::contains("differs").not());
    run(clone.path(), &["help"])
        .success()
        .stderr(predicates::str::contains("pre-commit").not())
        .stderr(predicates::str::contains("drift").not());
    let agents = read(clone.path(), "AGENTS.md");
    write(
        clone.path(),
        "AGENTS.md",
        &agents.replace(" default-branch=\"main\"", ""),
    );
    run(clone.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(
            "AGENTS.md: the Silcrow block omits `default-branch`",
        ))
        .stdout(predicates::str::contains("Run `silcrow install`"));
    run(clone.path(), &["diff", "--json"]).stderr(predicates::str::contains("the graph is broken"));
    run(clone.path(), &["install", "--write"])
        .success()
        .stderr(predicates::str::contains("wrote"))
        .stderr(predicates::str::contains("pre-commit"));
    assert!(read(clone.path(), "AGENTS.md").contains("default-branch=\"main\""));
    run(clone.path(), &["install", "--write"])
        .success()
        .stderr(predicates::str::contains("wrote").not());
    run(clone.path(), &["check"]).success();
}

#[test]
fn install_names_the_current_branch_default_without_an_origin() {
    let dir = tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "trunk", "--template="]);
    run(dir.path(), &["install", "--write"])
        .success()
        .stderr(predicates::str::contains("AGENTS.md"))
        .stderr(predicates::str::contains("hooks/pre-commit"))
        .stderr(predicates::str::contains("hooks/commit-msg"));
    assert!(read(dir.path(), "AGENTS.md").contains("default-branch=\"trunk\""));
}

#[test]
fn a_missing_code_marker_is_suggested_in_the_wrapper_of_its_language() {
    let dir = tempdir().unwrap();
    write(
        dir.path(),
        "docs/decisions/graph.md",
        "**§ +expiry The cache expires.**\n\n- (a) After one hour.\n\n- (b) On every deploy.\n",
    );
    write(
        dir.path(),
        "src/cache.py",
        "def expire():\n    # § +expiry.a\n    return 1\n",
    );
    git(dir.path(), &["init", "-q", "-b", "main", "--template="]);
    run(dir.path(), &["install", "--write"]).success();
    run(dir.path(), &["fix", "--write"]).success();
    let note = read(dir.path(), "docs/decisions/graph.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {id}.b has no code marker (`# § {id}.b` in a file the `code` list"
        )))
        .stdout(predicates::str::contains("`// §").not());
}

/// A committed tree with the law `+retry` and its clause (a), and `code` at `rel`, after `fix`.
fn retry_tree(rel: &str, code: &str) -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(
        root,
        "docs/decisions/retry.md",
        "# Retry\n\n**§ +retry A failed job is retried within a window.**\n\n- (a) The window is fourteen days.\n",
    );
    write(root, rel, code);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "init"]);
    let id = law_id(root, "docs/decisions/retry.md");
    (dir, id)
}

fn edit(dir: &std::path::Path, rel: &str, from: &str, to: &str) {
    let text = read(dir, rel);
    assert!(text.contains(from), "{text}");
    fs::write(dir.join(rel), text.replacen(from, to, 1)).unwrap();
}

#[test]
fn an_edit_of_a_constant_the_span_reads_fails_its_pin() {
    let (dir, id) = retry_tree(
        "src/lib.rs",
        "const WINDOW_DAYS: u32 = 14;\n\npub fn run() {\n    // § +retry.a\n    wait(WINDOW_DAYS);\n}\n",
    );
    let root = dir.path();
    run(root, &["check"]).success();
    edit(root, "src/lib.rs", "= 14;", "= 30;");
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {id}.a changed since its pin"
        )));
}

#[test]
fn an_edit_of_a_rust_let_annotation_fails_its_pin() {
    let (dir, id) = retry_tree(
        "src/lib.rs",
        "pub fn run() {\n    // § +retry.a\n    let seen: HashSet<u32> = collect();\n    wait(seen);\n}\n",
    );
    let root = dir.path();
    run(root, &["check"]).success();
    edit(root, "src/lib.rs", "HashSet<u32>", "BTreeSet<u32>");
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {id}.a changed since its pin"
        )));
}

#[test]
fn fix_pins_a_go_marker_with_the_fallback_and_check_warns_then_fails_on_an_edit() {
    let (dir, id) = retry_tree(
        "src/run.go",
        "func run() {\n\t// § +retry.a\n\twindow := 14\n}\n",
    );
    let root = dir.path();
    let go = read(root, "src/run.go");
    let token = go
        .split(&format!("§ {id}.a@"))
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .unwrap_or_else(|| panic!("not pinned: {go}"));
    assert_eq!(token.len(), 5, "{go}");
    run(root, &["check"])
        .success()
        .stdout(predicates::str::contains("fallback heuristic"))
        .stdout(predicates::str::contains("Add+tested+grammar"));
    edit(root, "src/run.go", "window := 14", "window := 30");
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`"
        )));
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["check"]).success();
    edit(
        root,
        "docs/decisions/retry.md",
        "fourteen days.\n",
        "fourteen days.\n\n- (b) A retry waits between tries.\n",
    );
    edit(
        root,
        "src/run.go",
        "}\n",
        &format!("}}\n\n// § {id}.b\nfunc pause() {{\n\tsleep()\n}}\n"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!("§ {id}.b is not pinned")));
    run(root, &["fix", "--write"])
        .success()
        .stdout(predicates::str::contains("src/run.go: `Go` has no tested grammar").count(1));
    assert!(read(root, "src/run.go").contains(&format!("§ {id}.b@")));
    run(root, &["check"])
        .success()
        .stdout(predicates::str::contains("WRN").count(1))
        .stdout(predicates::str::contains(
            "src/run.go: `Go` has no tested grammar",
        ))
        .stdout(predicates::str::contains("runs to the end of the file"))
        .stdout(predicates::str::contains("rust (.rs)"))
        .stdout(predicates::str::contains("Add+tested+grammar"))
        .stdout(predicates::str::contains("1 warning(s)"));
}

#[test]
fn accept_repins_a_scala_fallback_pin() {
    let (dir, id) = retry_tree(
        "src/Retry.scala",
        "object Retry {\n  // § +retry.a\n  val window = 14\n}\n",
    );
    let root = dir.path();
    assert!(read(root, "src/Retry.scala").contains(&format!("§ {id}.a@")));
    edit(root, "src/Retry.scala", "= 14", "= 30");
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`"
        )));
    run(root, &["accept", &format!("{id}.a"), "--write"])
        .success()
        .stdout(predicates::str::contains("already matches").not());
    run(root, &["check"]).success();
}

#[test]
fn check_fails_a_bare_marker_outside_src_that_fix_pins() {
    let (dir, id) = retry_tree(
        "rust/a.rs",
        "pub fn run() {\n    // § +retry.a\n    wait();\n}\n\nfn wait() {}\n",
    );
    let root = dir.path();
    assert!(read(root, "rust/a.rs").contains(&format!("§ {id}.a@")));
    write(
        root,
        "rust/a.rs",
        &format!("pub fn run() {{\n    // § {id}.a\n    wait();\n}}\n\nfn wait() {{}}\n"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "rust/a.rs:2: § {id}.a is not pinned. Run `silcrow fix` to pin it."
        )));
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
}

#[test]
fn check_holds_no_published_tree_and_runs_outside_git() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(
        root,
        "docs/decisions/retry.md",
        "# Retry\n\n**§ +retry A failed job is retried.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § +retry\n    wait();\n}\n\nfn wait() {}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    fs::remove_dir_all(root.join(".git")).unwrap();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .failure()
        .stderr(predicates::str::contains("not a git repository"));
}

#[test]
fn fix_qualifies_an_id_that_only_another_project_declares() {
    let dir = monorepo();
    let root = dir.path();
    let retention = law_id(root, "docs/decisions/retention.md");
    let invoice = law_id(root, "packages/billing/docs/decisions/invoice.md");
    write(
        root,
        "packages/billing/src/keep.rs",
        &format!("pub fn keep() {{\n    // § {retention}.a\n    let held = hold();\n    // § end {retention}.a\n    after();\n}}\n"),
    );
    write(
        root,
        "packages/billing/docs/decisions/archive.md",
        &format!("# Archive\n\nAn archive follows [{retention}](../../../../docs/decisions/retention.md#{retention}).\n"),
    );
    write(
        root,
        "src/send.rs",
        &format!("pub fn send_all() {{\n    // § {invoice}\n    let sent = send();\n}}\n"),
    );
    run(root, &["check", "--all"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "Project `.` declares it: run `silcrow fix` to write `.:{retention}.a`."
        )))
        .stdout(predicates::str::contains(format!(
            "Project `packages/billing` declares it: run `silcrow fix` to write `packages/billing:{invoice}`."
        )));
    run(root, &["fix", "--all", "--write"]).success();
    let keep = read(root, "packages/billing/src/keep.rs");
    assert!(
        keep.contains(&format!("    // § .:{retention}.a@")),
        "{keep}"
    );
    assert!(
        keep.contains(&format!("    // § end .:{retention}.a\n")),
        "{keep}"
    );
    assert_eq!(
        read(root, "packages/billing/docs/decisions/archive.md"),
        format!("# Archive\n\nAn archive follows [.:{retention}](../../../../docs/decisions/retention.md#{retention}).\n")
    );
    let send = read(root, "src/send.rs");
    assert!(
        send.contains(&format!("    // § packages/billing:{invoice}@")),
        "{send}"
    );
    run(root, &["check", "--all"]).success();
}

#[test]
fn fix_leaves_an_id_that_several_other_projects_declare() {
    let dir = monorepo();
    let root = dir.path();
    let queue = law_id(root, "packages/billing/async/docs/decisions/queue.md");
    write(
        root,
        "docs/decisions/jobs.md",
        "# Jobs\n\n**§ +jobs A job runs at most once.**\n",
    );
    write(
        root,
        "src/jobs.rs",
        "pub fn jobs() {\n    // § +jobs\n    once();\n}\n",
    );
    run(root, &["fix", "--write"]).success();
    assert_eq!(law_id(root, "docs/decisions/jobs.md"), queue);
    let marker = format!("pub fn bill_once() {{\n    // § {queue}\n    once();\n}}\n");
    write(root, "packages/billing/src/once.rs", &marker);
    run(&root.join("packages/billing"), &["fix", "--write"]).success();
    assert_eq!(read(root, "packages/billing/src/once.rs"), marker);
    run(&root.join("packages/billing"), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`{queue}` points to a target that was never declared."
        )))
        .stdout(predicates::str::contains("declares it").not());
}

#[test]
fn a_drifted_harness_fails_check_but_never_blocks_diff_or_log() {
    let (dir, id) = closed_tree();
    let skill = dir.path().join(".agents/skills/silcrow/SKILL.md");
    fs::write(&skill, "---\nname: silcrow\n---\nold\n").unwrap();
    edit(
        dir.path(),
        "AGENTS.md",
        "Engineering principles:",
        "Principles:",
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(
            "SKILL.md differs from this binary",
        ))
        .stdout(predicates::str::contains(
            "AGENTS.md differs from this binary",
        ));
    for args in [vec!["log", id.as_str()], vec!["diff", "--json"]] {
        run(dir.path(), &args)
            .success()
            .stderr(predicates::str::contains(
                "SKILL.md differs from this binary",
            ))
            .stderr(predicates::str::contains(
                "AGENTS.md differs from this binary",
            ));
    }
}

#[test]
fn install_dry_run_prints_the_text_it_would_write() {
    let dir = tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main", "--template="]);
    run(dir.path(), &["install", "--dry-run"])
        .success()
        .stdout(predicates::str::contains(
            "+++ b/.agents/skills/silcrow/SKILL.md",
        ))
        .stdout(predicates::str::contains(
            "+Run `silcrow agent` immediately.",
        ))
        .stdout(predicates::str::contains("+++ b/AGENTS.md"))
        .stdout(predicates::str::contains(
            "+<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\"",
        ))
        .stdout(predicates::str::contains("+++ b/.git/hooks/pre-commit"))
        .stdout(predicates::str::contains("+exec silcrow hook pre-commit"));
    assert!(!dir.path().join(".agents").exists());
    assert!(!dir.path().join("AGENTS.md").exists());
    assert!(!dir.path().join(".git/hooks/pre-commit").exists());

    run(dir.path(), &["install", "--write"]).success();
    edit(
        dir.path(),
        ".agents/skills/silcrow/SKILL.md",
        "Follow that output strictly.",
        "Follow it.",
    );
    run(dir.path(), &["install", "--dry-run"])
        .success()
        .stdout(predicates::str::contains(
            "-Run `silcrow agent` immediately. Follow it.",
        ))
        .stdout(predicates::str::contains(
            "+Run `silcrow agent` immediately. Follow that output strictly.",
        ))
        .stdout(predicates::str::contains("+++ b/AGENTS.md").not());
}

#[test]
fn a_clause_edit_of_digits_signs_or_punctuation_fails_its_pin() {
    let (dir, _) = closed_tree();
    let note = dir.path().join("docs/decisions/graph.md");
    let landed = fs::read_to_string(&note).unwrap();
    for edited in [
        "Retry for 3.0s.",
        "Retry for <30s.",
        "Retry for -30s.",
        "Retry for 30%s.",
    ] {
        fs::write(&note, landed.replace("Retry for 30s.", edited)).unwrap();
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains("drift").or(predicate::str::contains("accept")));
    }
    fs::write(&note, landed.replace("Retry for 30s.", "Retry  for\t30s.")).unwrap();
    run(dir.path(), &["check"]).success();
}

#[test]
fn an_uppercase_marker_resolves_and_fix_writes_it_canonical() {
    let (dir, id) = closed_tree();
    let upper = id.to_ascii_uppercase().replace('1', "l").replace('0', "O");
    write(
        dir.path(),
        "src/more.rs",
        &format!("pub fn more() {{\n    // § {upper}.b\n    retry();\n}}\n"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("canonical form"))
        .stdout(predicate::str::contains("is not pinned"));
    run(dir.path(), &["fix", "--write"]).success();
    let more = fs::read_to_string(dir.path().join("src/more.rs")).unwrap();
    assert!(more.contains(&format!("// § {id}.b@")), "{more}");
    run(dir.path(), &["check"]).success();
    write(
        dir.path(),
        "src/more.rs",
        &format!("pub fn more() {{\n    // § {id},b\n    retry();\n}}\n"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("opens like a marker but is none"));
    run(dir.path(), &["fix", "--write"]).success();
    let more = fs::read_to_string(dir.path().join("src/more.rs")).unwrap();
    assert!(more.contains(&format!("// § {id},b\n")), "{more}");
}

#[test]
fn moving_a_helper_within_the_cone_keeps_the_pin_and_out_of_it_drifts() {
    let (dir, id) = closed_tree();
    write(
        dir.path(),
        "src/pay.rs",
        &format!("pub fn pay() {{\n    // § {id}.a\n    fee();\n}}\n"),
    );
    write(
        dir.path(),
        "src/fee.rs",
        "pub fn fee() {\n    charge(2);\n}\n",
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let moved = |from: &str, to: &str| {
        let to = dir.path().join(to);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::rename(dir.path().join(from), to).unwrap();
    };
    moved("src/fee.rs", "src/billing/fee.rs");
    run(dir.path(), &["check"]).success();
    let fee = |n: u32| {
        write(
            dir.path(),
            "src/billing/fee.rs",
            &format!("pub fn fee() {{\n    charge({n});\n}}\n"),
        )
    };
    fee(3);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("src/pay.rs"));
    fee(2);
    run(dir.path(), &["check"]).success();
    // The caller moves below the helper's directory: the helper leaves its cone.
    moved("src/pay.rs", "src/pay/pay.rs");
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("src/pay/pay.rs"));
}

#[test]
fn a_callee_that_left_the_cone_is_named_with_that_cause_alone() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(
        root,
        "src/pay/pay.rs",
        &format!("pub fn pay() {{\n    // § {id}.a\n    let cap = 500;\n    fee(cap);\n}}\n"),
    );
    write(
        root,
        "src/pay/fee.rs",
        "pub fn fee(cap: u32) {\n    charge(2);\n}\n",
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "pay"]);
    fs::rename(root.join("src/pay/fee.rs"), root.join("src/fee.rs")).unwrap();
    git(root, &["add", "."]);
    let cause = "the callee `fee`, declared in src/fee.rs alone, lies outside the directory of src/pay/pay.rs and its subdirectories, where an unmarked call follows, so it is followed no more since the last commit";
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains(cause))
        .stdout(predicate::str::contains("read otherwise").not());
    let out = run(root, &["diff", "--md"]).success();
    let out = String::from_utf8_lossy(&out.get_output().stdout).into_owned();
    assert!(
        out.contains("No longer followed: the one declaration of `fee`, in src/fee.rs, lies outside the directory of src/pay/pay.rs and its subdirectories"),
        "{out}"
    );
    assert!(!out.contains("more than one candidate"), "{out}");
    // A homonym leaves the cause open, so the message names every candidate cause.
    write(
        root,
        "src/other/fee.rs",
        "pub fn fee() {\n    charge(3);\n}\n",
    );
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains(cause).not());
}

fn git_out(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn pre_commit_checks_the_index_and_not_the_worktree() {
    let (dir, _) = closed_tree();
    let lib = dir.path().join("src/lib.rs");
    let landed = fs::read_to_string(&lib).unwrap();
    fs::write(
        &lib,
        landed.replace("    retry();\n}\n\npub", "    retry(2);\n}\n\npub"),
    )
    .unwrap();
    git(dir.path(), &["add", "src/lib.rs"]);
    fs::write(&lib, &landed).unwrap();
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["hook", "pre-commit"])
        .failure()
        .stdout(predicate::str::contains("src/lib.rs:2"));
}

#[test]
fn pre_commit_refuses_a_partially_staged_file_fix_would_rewrite() {
    let (dir, _) = closed_tree();
    let note = dir.path().join("docs/decisions/graph.md");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, format!("{text}\n**§ +late A late law.**\n")).unwrap();
    let lib = dir.path().join("src/lib.rs");
    let landed = fs::read_to_string(&lib).unwrap();
    let staged = landed.replace("pub fn extra() {\n", "pub fn extra() {\n    // § +late\n");
    fs::write(&lib, &staged).unwrap();
    git(dir.path(), &["add", "."]);
    fs::write(&lib, format!("{staged}\npub fn unstaged() {{}}\n")).unwrap();
    run(dir.path(), &["hook", "pre-commit"]).failure().stdout(
        predicate::str::contains("src/lib.rs").and(predicate::str::contains("partially staged")),
    );
    let index = git_out(dir.path(), &["show", ":src/lib.rs"]);
    assert!(!index.contains("unstaged"), "{index}");
    assert!(index.contains("// § +late\n"), "{index}");
}

#[test]
fn pre_commit_fixes_a_fully_staged_file_in_the_index_and_the_worktree() {
    let (dir, _) = closed_tree();
    let note = dir.path().join("docs/decisions/graph.md");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, format!("{text}\n**§ +late A late law.**\n")).unwrap();
    let lib = dir.path().join("src/lib.rs");
    let landed = fs::read_to_string(&lib).unwrap();
    fs::write(
        &lib,
        landed.replace("pub fn extra() {\n", "pub fn extra() {\n    // § +late\n"),
    )
    .unwrap();
    git(dir.path(), &["add", "."]);
    run(dir.path(), &["hook", "pre-commit"]).success();
    let index = git_out(dir.path(), &["show", ":src/lib.rs"]);
    assert!(!index.contains("+late"), "{index}");
    assert!(index.contains('@'), "{index}");
    assert_eq!(index, fs::read_to_string(&lib).unwrap());
    assert_eq!(git_out(dir.path(), &["diff", "--name-only"]), "");
}

#[test]
fn bare_silcrow_announces_no_write_mode() {
    let (dir, _) = closed_tree();
    com()
        .current_dir(dir.path())
        .assert()
        .success()
        .stderr(predicate::str::contains("dry-run").not());
}

#[test]
fn every_verb_that_reads_the_published_tree_holds_the_workspace_to_one_branch() {
    let dir = monorepo();
    let root = dir.path();
    let billing = root.join("packages/billing");
    let agents = read(&billing, "AGENTS.md");
    write(
        &billing,
        "AGENTS.md",
        &agents.replace("default-branch=\"main\"", "default-branch=\"other\""),
    );
    for args in [&["diff", "--json"][..], &["squash"][..]] {
        run(root, args)
            .failure()
            .stderr(predicates::str::contains("different default branches"));
    }
}

/// `closed_tree` on a `work` branch, its `src/lib.rs` rewritten by `edit` from the published text.
fn work_on_lib(dir: &std::path::Path, edit: impl Fn(&str) -> String) {
    git(dir, &["checkout", "-q", "-b", "work"]);
    let lib = read(dir, "src/lib.rs");
    write(dir, "src/lib.rs", &edit(&lib));
}

fn marker_line<'a>(text: &'a str, addr: &str) -> &'a str {
    text.lines()
        .find(|line| line.contains(&format!("§ {addr}@")))
        .unwrap_or_else(|| panic!("no pin of {addr} in {text}"))
}

#[test]
fn a_comparing_check_names_a_published_pin_moved_to_a_redeclared_letter() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    edit(
        root,
        "docs/decisions/graph.md",
        "- (b) Never fail closed.",
        "- (b) ~~Never fail closed.~~\n\n- (c) Never fail closed.",
    );
    work_on_lib(root, |lib| {
        let b = format!("{}\n", marker_line(lib, &format!("{id}.b")));
        lib.replace(&b, "").replace(
            "pub fn extra() {\n    retry();\n",
            &format!("pub fn extra() {{\n    // § {id}.c\n    retry();\n    log();\n"),
        )
    });
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id}.b was pinned @")))
        .stdout(predicates::str::contains("no longer exists"));
}

#[test]
fn a_comparing_check_names_a_published_pin_left_bare() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    work_on_lib(root, |lib| {
        let b = format!("{}\n", marker_line(lib, &format!("{id}.b")));
        format!("// § {id}.b\nuse std::fmt;\n{}", lib.replace(&b, ""))
    });
    run(root, &["fix", "--write"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:1: § {id}.b is outside every span, so it pins nothing"
        )));
    assert!(read(root, "src/lib.rs").starts_with(&format!("// § {id}.b\n")));
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:1: § {id}.b is outside every span, so it pins nothing."
        )));
    run(root, &["check", "--base", "main"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:1: § {id}.b is bare, and"
        )));
}

#[test]
fn accept_of_an_alias_clause_that_check_names_re_pins_it_under_its_spelling() {
    let (dir, old) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    reword(root);
    run(root, &["accept", &old, "--write"])
        .success()
        .stdout(predicates::str::contains(format!("keeps #{old}")));
    let new = law_id(root, "docs/decisions/graph.md");
    assert_ne!(new, old);
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        &format!("pub fn extra() {{\n    // § {old}.a@aaaaa\n"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {old}.a changed since its pin @aaaaa"
        )))
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {old}.a`"
        )));
    run(root, &["accept", &format!("{old}.a"), "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "REPIN src/lib.rs § {old}.a"
        )));
    let lib = read(root, "src/lib.rs");
    assert!(
        marker_line(&lib, &format!("{old}.a")).contains("// § "),
        "{lib}"
    );
    assert!(!lib.contains("@aaaaa"), "{lib}");
    run(root, &["check"]).success();
}

#[test]
fn a_comparing_check_names_a_remint_of_a_published_id() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    reword(root);
    run(root, &["accept", &id, "--write"]).success();
    run(root, &["check"]).success();
    let new = law_id(root, "docs/decisions/graph.md");
    assert_ne!(new, id);
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {new} was reminted from the published § {id}"
        )));
}

#[test]
fn a_comparing_check_names_a_published_law_grafted_as_an_alias_of_another() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime\n\n**§ +one The workload fails open.**\n\n**§ +two The cache is cold on boot.**\n",
    );
    let kept_code = "pub fn run() {\n    // § +one\n    let open = true;\n}\n";
    write(
        root,
        "src/lib.rs",
        &format!("{kept_code}\npub fn boot() {{\n    // § +two\n    let cold = true;\n}}\n"),
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "init"]);
    let pinned = read(root, "src/lib.rs");
    let kept_code = &pinned[..pinned.find("\npub fn boot").unwrap() + 1];
    let note = read(root, "docs/decisions/graph.md");
    let ids: Vec<&str> = note
        .split("<a id=\"")
        .skip(1)
        .map(|rest| &rest[..9])
        .collect();
    let (kept, gone) = (ids[0], ids[1]);
    write(
        root,
        "docs/decisions/graph.md",
        &format!(
            "## Runtime\n\n**§ <a id=\"{kept}\">{kept}</a><a id=\"{gone}\"></a> The workload fails open.**\n"
        ),
    );
    write(root, "src/lib.rs", kept_code);
    run(root, &["check", "--all"]).success();
    run(root, &["check", "--all", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {gone} was published at main, and the tree keeps its id only as an alias anchor of § {kept}, which main published apart: it was deleted."
        )));
}

/// A law struck at the published tree comes back as it was published, or the revival is a text
/// change a comparing check names and `diff` shows against that text.
#[test]
fn a_comparing_check_names_a_revived_law_whose_clause_reads_otherwise() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime\n\n**§ +one The workload fails open.**\n\n- (a) Retry for 30s.\n\n- (b) Never fail closed.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § +one.a\n    let wait = 30;\n}\n\npub fn hold() {\n    // § +one.b\n    let open = true;\n}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    let active = read(root, "docs/decisions/graph.md");
    let marked = read(root, "src/lib.rs");
    let id = law_id(root, "docs/decisions/graph.md");
    let sentence = "The workload fails open.";
    let struck = active.replace(sentence, &format!("~~{sentence}~~"));
    write(root, "docs/decisions/graph.md", &struck);
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    let wait = 30;\n}\n",
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "struck"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    write(root, "docs/decisions/graph.md", &active);
    write(root, "src/lib.rs", &marked);
    run(root, &["check", "--base", "main"]).success();
    write(
        root,
        "docs/decisions/graph.md",
        &active.replace("Retry for 30s.", "Retry for 90s."),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {id} was published struck at "
        )))
        .stdout(predicates::str::contains(
            ", and the tree revives it with text it did not publish, (a) reads otherwise",
        ));
    let json = diff_json(root, &["diff", "--json"]);
    let clauses = &law(&json, &id)["clauses"];
    assert_eq!(clauses[0]["status"], "text-changed", "{clauses}");
    assert_eq!(clauses[0]["text"]["old"], "Retry for 30s.", "{clauses}");
    assert_eq!(
        clauses[1]["text"]["old"],
        serde_json::Value::Null,
        "{clauses}"
    );
}

#[test]
fn a_comparing_check_names_a_pin_moved_from_law_to_clause_grain() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        &format!("pub fn extra() {{\n    // § {id}\n"),
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "law grain"]);
    work_on_lib(root, |lib| {
        let law = marker_line(lib, &id).to_string();
        lib.replace(&law, &format!("    // § {id}.b\n    log();"))
    });
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id} was pinned @")));
}

#[test]
fn fix_never_gives_a_new_clause_a_letter_the_published_tree_held() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    edit(
        root,
        "docs/decisions/graph.md",
        "\n\n- (b) Never fail closed.",
        "",
    );
    let lib = read(root, "src/lib.rs");
    let b = format!("{}\n", marker_line(&lib, &format!("{id}.b")));
    write(root, "src/lib.rs", &lib.replace(&b, ""));
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n- (+) Fail closed after a minute.\n"),
    );
    run(root, &["fix", "--write"]).success();
    let note = read(root, "docs/decisions/graph.md");
    assert!(note.contains("- (c) Fail closed after a minute."), "{note}");
}

#[test]
fn fix_refuses_to_letter_a_new_clause_outside_git() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "AGENTS.md", BLOCK);
    write(
        root,
        "docs/decisions/retry.md",
        "# Retry\n\n**§ +retry A failed job is retried.**\n\n- (+) Wait a minute.\n",
    );
    run(root, &["fix", "--write"])
        .failure()
        .stderr(predicates::str::contains("never held"))
        .stderr(predicates::str::contains("not a git repository"));
    assert!(read(root, "docs/decisions/retry.md").contains("- (+) Wait a minute."));
}

/// `closed_tree` on a `work` branch with its law reminted by `accept`, so its head keeps the
/// published id as an alias anchor. Returns the new id.
fn aliased_tree(dir: &std::path::Path, id: &str) -> String {
    git(dir, &["checkout", "-q", "-b", "work"]);
    reword(dir);
    run(dir, &["accept", id, "--write"]).success();
    let new = law_id(dir, "docs/decisions/graph.md");
    assert!(read(dir, "docs/decisions/graph.md").contains(&format!("<a id=\"{id}\"></a>")));
    new
}

fn cite_more(dir: &std::path::Path, id: &str) {
    write(
        dir,
        "docs/decisions/more.md",
        &format!("# More\n\n**§ +more A retry follows [{id}](graph.md#{id}).**\n"),
    );
    write(
        dir,
        "src/more.rs",
        "pub fn more() {\n    // § +more\n    wait();\n}\n\nfn wait() {}\n",
    );
}

#[test]
fn fix_rewrites_an_alias_cite_in_a_provisional_sentence_before_minting_it() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let new = aliased_tree(root, &id);
    cite_more(root, &id);
    run(root, &["fix", "--write"]).success();
    let more = read(root, "docs/decisions/more.md");
    assert!(more.contains(&format!("[{new}](graph.md#{new})")), "{more}");
    run(root, &["check"]).success();
}

#[test]
fn fix_leaves_an_alias_cite_in_a_minted_sentence_and_names_accept() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    cite_more(root, &id);
    run(root, &["fix", "--write"]).success();
    let minted = law_id(root, "docs/decisions/more.md");
    let more = read(root, "docs/decisions/more.md");
    reword(root);
    run(root, &["accept", &id, "--write"]).success();
    // The cite as another branch wrote it, merged after the remint.
    write(root, "docs/decisions/more.md", &more);
    run(root, &["fix", "--write"])
        .success()
        .stdout(predicates::str::contains(format!(
            "silcrow accept {minted}"
        )));
    assert_eq!(read(root, "docs/decisions/more.md"), more);
    run(root, &["check"]).success();
}

#[test]
fn a_sentence_that_mints_another_laws_id_is_refused_before_any_write() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = fs::read_to_string(root.join("docs/decisions/graph.md")).unwrap();
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    let added = format!(
        "{note}\n**§ +twin The workload fails open.**\n\n- (a) Twin clause.\n\n**§ +other Another rule holds.**\n\n- (a) Other clause.\n"
    );
    write(root, "docs/decisions/graph.md", &added);
    let code = format!("{lib}\npub fn twin() {{\n    // § +twin.a\n    twin();\n}}\n");
    write(root, "src/lib.rs", &code);
    run(root, &["fix", "--write"])
        .failure()
        .stdout(predicate::str::contains("MINT").not())
        .stderr(predicate::str::contains(format!(
            "§ +twin mints {id}, which the law at docs/decisions/graph.md:3 already carries"
        )));
    assert_eq!(fs::read_to_string(root.join("src/lib.rs")).unwrap(), code);
    write(
        root,
        "docs/decisions/graph.md",
        &added.replace(
            "**§ +twin The workload fails open.**",
            "**§ +twin A twin rule holds.**",
        ),
    );
    run(root, &["fix", "--write"]).success();
    let twin = fs::read_to_string(root.join("docs/decisions/graph.md")).unwrap();
    let twin_id = twin.split("id=\"").nth(2).unwrap()[..9].to_string();
    write(
        root,
        "docs/decisions/graph.md",
        &twin.replace("A twin rule holds.", "The workload fails open."),
    );
    let before = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    run(root, &["accept", &twin_id, "--write"])
        .failure()
        .stdout(predicate::str::contains("REMAP").not())
        .stderr(predicate::str::contains(format!(
            "§ {twin_id} would remint to {id}, which the law at docs/decisions/graph.md:3 already carries"
        )));
    assert_eq!(fs::read_to_string(root.join("src/lib.rs")).unwrap(), before);
}

#[test]
fn fix_refuses_two_heads_of_one_provisional_name_naming_both_before_any_write() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    let added = format!("{note}\n**§ +twin A first rule holds.**\n");
    write(root, "docs/decisions/graph.md", &added);
    let first = added.lines().position(|l| l.contains("§ +twin")).unwrap() + 1;
    let other = "## Other\n\n**§ +twin A second rule holds.**\n";
    write(root, "docs/decisions/other.md", other);
    let code = format!(
        "{}\npub fn twin() {{\n    // § +twin\n    twin();\n}}\n",
        read(root, "src/lib.rs")
    );
    write(root, "src/lib.rs", &code);
    for args in [&["fix"][..], &["fix", "--write"]] {
        run(root, args)
            .failure()
            .stdout(predicate::str::contains("MINT").not())
            .stderr(predicate::str::contains("§ +twin"))
            .stderr(predicate::str::contains(format!(
                "docs/decisions/graph.md:{first}"
            )))
            .stderr(predicate::str::contains("docs/decisions/other.md:3"));
    }
    assert_eq!(read(root, "docs/decisions/graph.md"), added);
    assert_eq!(read(root, "docs/decisions/other.md"), other);
    assert_eq!(read(root, "src/lib.rs"), code);
}

#[test]
fn fix_then_check_is_closed_with_a_followed_call_right_after_the_marker() {
    let dir = tempdir().unwrap();
    git(dir.path(), &["init", "-b", "main", "--template="]);
    run(dir.path(), &["install", "--write"]).success();
    write(
        dir.path(),
        "docs/decisions/pay.md",
        "## Pay\n\n**§ +pay Pay always rounds down.**\n\n- (a) In Python.\n\n- (b) In JavaScript.\n\n- (c) In Rust.\n",
    );
    write(
        dir.path(),
        "app/run.py",
        "def caller():\n    # § +pay.a\n    helper(1)\n\n\ndef helper(x):\n    return x\n",
    );
    write(
        dir.path(),
        "web/run.js",
        "export function caller() {\n  // § +pay.b\n  helper(1);\n}\n\nfunction helper(x) {\n  return x;\n}\n",
    );
    write(
        dir.path(),
        "src/main.rs",
        "fn main() {\n    // § +pay.c\n    helper(1);\n}\n\nfn helper(x: u32) -> u32 {\n    x\n}\n",
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let id = law_id(dir.path(), "docs/decisions/pay.md");
    for (rel, letter) in [
        ("app/run.py", "a"),
        ("web/run.js", "b"),
        ("src/main.rs", "c"),
    ] {
        let text = fs::read_to_string(dir.path().join(rel)).unwrap();
        let bare: String = text
            .lines()
            .map(|line| match line.split_once('@') {
                Some((head, _)) if line.contains(&format!("§ {id}.{letter}")) => head.to_string(),
                _ => line.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        write(dir.path(), rel, &bare);
    }
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_commit_through_the_installed_hooks_passes_in_a_workspace_with_a_nested_project() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    run(root, &["install", "--write"]).success();
    fs::create_dir_all(root.join("lib")).unwrap();
    fs::write(
        root.join("lib/AGENTS.md"),
        fs::read_to_string(root.join("AGENTS.md")).unwrap(),
    )
    .unwrap();
    write(
        root,
        "docs/decisions/pay.md",
        "## Pay\n\n**§ +pay Pay always rounds down.**\n\n- (a) Cents are dropped.\n",
    );
    write(
        root,
        "src/pay.py",
        "def pay(x):\n    # § +pay.a\n    return int(x)\n",
    );
    write(
        root,
        "lib/docs/decisions/fee.md",
        "## Fee\n\n**§ +fee A fee is never negative.**\n\n- (a) Below zero it is zero.\n",
    );
    write(
        root,
        "lib/src/fee.py",
        "def fee(x):\n    # § +fee.a\n    return max(x, 0)\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    let bin = std::path::Path::new(env!("CARGO_BIN_EXE_silcrow"))
        .parent()
        .unwrap()
        .to_path_buf();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let commit = |msg: &str| {
        git(root, &["add", "."]);
        let mut com = std::process::Command::new("git");
        for var in common::CI_VARS {
            com.env_remove(var);
        }
        let out = com
            .args(["commit", "-q", "-m", msg])
            .current_dir(root)
            .env("PATH", &path)
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    commit("laws");
    write(
        root,
        "lib/src/fee.py",
        &fs::read_to_string(root.join("lib/src/fee.py"))
            .unwrap()
            .replace("max(x, 0)", "max(0, x)"),
    );
    let stale = std::process::Command::new("git")
        .args(["commit", "-q", "-am", "swap"])
        .current_dir(root)
        .env("PATH", &path)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(!stale.status.success(), "{stale:?}");
    assert!(
        String::from_utf8_lossy(&stale.stderr).contains("fee"),
        "{stale:?}"
    );
}

/// `closed_tree` with clause (b) retired on `main` by `retire`, its marker dropped, then a
/// `work` branch that writes (b) again as an active clause pinned over `extra`.
fn reuse_retired_letter(retire: &str) -> (tempfile::TempDir, String) {
    let (dir, id) = closed_tree();
    let root = dir.path();
    edit(
        root,
        "docs/decisions/graph.md",
        "- (b) Never fail closed.\n",
        retire,
    );
    let lib = read(root, "src/lib.rs");
    let b = format!("{}\n", marker_line(&lib, &format!("{id}.b")));
    write(root, "src/lib.rs", &lib.replace(&b, ""));
    run(root, &["check"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "retire b"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    let note = read(root, "docs/decisions/graph.md");
    let note = match note.find("- (b)") {
        Some(at) => format!("{}- (b) Log every retry.\n", &note[..at]),
        None => format!("{note}\n- (b) Log every retry.\n"),
    };
    write(root, "docs/decisions/graph.md", &note);
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        &format!("pub fn extra() {{\n    // § {id}.b\n"),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    (dir, id)
}

#[test]
fn a_comparing_check_fails_a_clause_on_a_letter_published_as_a_tombstone() {
    let (dir, id) = reuse_retired_letter("- (b) **Retired.**\n");
    run(dir.path(), &["check", "--base", "main"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {id}.b is an active clause on a letter that "
        )));
}

#[test]
fn a_comparing_check_fails_a_clause_on_a_letter_the_published_history_wrote() {
    let (dir, id) = reuse_retired_letter("");
    run(dir.path(), &["check", "--base", "main"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ {id}.b is an active clause on a letter that "
        )))
        .stdout(predicates::str::contains("or that its history wrote"));
}

#[test]
fn a_remint_dry_run_prints_the_digests_the_write_writes() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    reword(root);
    let before = read(root, "src/lib.rs");
    let dry = run(root, &["accept", &id]).success();
    let dry = String::from_utf8_lossy(&dry.get_output().stdout).into_owned();
    assert_eq!(read(root, "src/lib.rs"), before);
    run(root, &["accept", &id, "--write"]).success();
    let after = read(root, "src/lib.rs");
    let pins: Vec<&str> = after.lines().filter(|l| l.contains('@')).collect();
    assert!(!pins.is_empty(), "{after}");
    for pin in pins {
        assert!(dry.contains(&format!("+{pin}\n")), "{pin} not in\n{dry}");
    }
}

#[test]
fn a_removal_dry_run_prints_the_outer_re_pin() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    edit(
        root,
        "docs/decisions/graph.md",
        "- (b) Never fail closed.",
        "- (b) ~~Never fail closed.~~",
    );
    write(
        root,
        "src/lib.rs",
        &format!("pub fn run() {{\n    // § {id}.a\n    retry();\n    // § {id}.b\n    log();\n    // § end {id}.b\n    done();\n}}\n"),
    );
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "bare layout"]);
    run(root, &["fix", "--write"]).success();
    let before = read(root, "src/lib.rs");
    let dry = run(root, &["accept", &format!("{id}.b")]).success();
    let dry = String::from_utf8_lossy(&dry.get_output().stdout).into_owned();
    assert_eq!(read(root, "src/lib.rs"), before);
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    let after = read(root, "src/lib.rs");
    let outer = marker_line(&after, &format!("{id}.a"));
    assert_ne!(outer, marker_line(&before, &format!("{id}.a")));
    assert!(
        dry.contains(&format!("+{outer}\n")),
        "{outer} not in\n{dry}"
    );
}

#[test]
fn a_remint_re_pins_the_clause_pins_of_a_law_that_cites_it() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n**§ +audit Every retry is logged.**\n\n- (a) It logs what [{id}](#{id}) retries.\n"),
    );
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        "pub fn log_retry() {\n    // § +audit\n    retry();\n}\n\npub fn extra() {\n    // § +audit.a\n",
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "audit"]);
    reword(root);
    run(root, &["accept", &id, "--write"]).success();
    run(root, &["check"]).success();
}

#[test]
fn a_remint_moves_no_caller_of_a_boundary_of_the_law() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n**§ +audit Every retry is logged.**\n"),
    );
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        &format!("pub fn guard() {{\n    // § {id}\n    retry();\n}}\n\npub fn audit() {{\n    // § +audit\n    let _ = guard();\n}}\n\npub fn checked() {{\n    // § +audit\n    let _ = guard();\n}}\n\npub fn extra() {{\n"),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "audit"]);
    reword(root);
    edit(
        root,
        "src/lib.rs",
        "    let _ = guard();\n}\n\npub fn extra",
        "    let _ = guard();\n    log();\n}\n\npub fn extra",
    );
    let lib = read(root, "src/lib.rs");
    let audit_line = lib
        .lines()
        .skip_while(|l| !l.contains("fn audit"))
        .nth(1)
        .unwrap();
    let audit = audit_line
        .trim()
        .trim_start_matches("// § ")
        .split('@')
        .next()
        .unwrap();
    let accepted = run(root, &["accept", &id, "--write"]).success();
    let accepted = String::from_utf8_lossy(&accepted.get_output().stdout).into_owned();
    assert!(!accepted.contains(&format!("§ {audit},")), "{accepted}");
    let out = run(root, &["check"]).failure();
    let out = String::from_utf8_lossy(&out.get_output().stdout).into_owned();
    assert_eq!(out.matches("changed since its pin").count(), 1, "{out}");
    let lib = read(root, "src/lib.rs");
    let drifted = lib.lines().position(|l| l.contains("fn checked")).unwrap() + 2;
    assert!(
        out.contains(&format!("src/lib.rs:{drifted}:")),
        "only the caller that changed stays drifted: {out}"
    );
}

#[test]
fn fix_remint_moves_no_caller_of_a_boundary_of_the_law() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n**§ +audit Every retry is logged.**\n"),
    );
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        &format!("pub fn guard() {{\n    // § {id}\n    retry();\n}}\n\npub fn audit() {{\n    // § +audit\n    let _ = guard();\n}}\n\npub fn extra() {{\n"),
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "audit"]);
    reword(root);
    run(root, &["fix", "--remint", "--write"]).success();
    run(root, &["check"]).success();
}

#[test]
fn fix_links_a_bare_id_in_a_new_carrying_sentence_before_it_mints() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n**§ +audit The system logs what {id} retries.**\n"),
    );
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        "pub fn extra() {\n    // § +audit\n",
    );
    run(root, &["fix", "--write"]).success();
    assert!(read(root, "docs/decisions/graph.md").contains(&format!("[{id}](#{id}) retries.**")));
    run(root, &["check"]).success();
}

#[test]
fn a_re_accept_back_to_the_first_sentence_keeps_no_alias_of_its_own_id() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    reword(root);
    run(root, &["accept", &id, "--write"]).success();
    // A clause pin hashes the carrying sentence, and accept re-pins those that held under the
    // sentence HEAD declares (xnsbksxv6.e), so the first accept is committed.
    git(root, &["add", "-A"]);
    git(root, &["commit", "--no-verify", "-m", "reworded"]);
    let new = law_id(root, "docs/decisions/graph.md");
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "The workload always fails open.",
            "The workload fails open.",
        ),
    );
    run(root, &["accept", &new, "--write"]).success();
    let note = read(root, "docs/decisions/graph.md");
    assert_eq!(note.matches(&format!("id=\"{id}\"")).count(), 1, "{note}");
    run(root, &["check"]).success();
}

/// `closed_tree` with a function returning a raw string that holds a pinned marker of `id`.a,
/// committed on `main`.
fn tree_with_a_marker_in_a_string() -> (tempfile::TempDir, String) {
    let (dir, id) = closed_tree();
    let lib = read(dir.path(), "src/lib.rs");
    write(
        dir.path(),
        "src/lib.rs",
        &format!("{lib}\npub fn sample() -> &'static str {{\n    r\"\n// § {id}.a@aaaaa\n// § end {id}.a\n\"\n}}\n"),
    );
    fails_on_the_string_alone(dir.path(), &["check"]);
    git(dir.path(), &["commit", "-qam", "sample", "--no-verify"]);
    (dir, id)
}

/// `check` with `args` fails only on the lines that open like a marker inside a string: they
/// pin nothing, so no pin drifts or stays bare through them.
fn fails_on_the_string_alone(root: &std::path::Path, args: &[&str]) {
    let out = stdout_of(&run(root, args).failure());
    let errors: Vec<&str> = out.lines().filter(|l| l.contains("ERR ")).collect();
    assert!(!errors.is_empty(), "{out}");
    assert!(
        errors
            .iter()
            .all(|l| l.contains("opens like a marker inside a string")),
        "{out}"
    );
}

#[test]
fn a_marker_line_inside_a_string_is_no_pin_to_a_comparing_check_or_diff() {
    let (dir, _) = tree_with_a_marker_in_a_string();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("@aaaaa", "@bbbbb"));
    fails_on_the_string_alone(root, &["check", "--base", "main"]);
    git(root, &["commit", "-qam", "edit the sample", "--no-verify"]);
    let diff = diff_json(root, &["diff", "main"]);
    assert_eq!(diff["laws"], serde_json::json!([]), "{diff}");
    let edit = &diff["ungoverned"][0];
    assert_eq!(
        edit["path"], "src/lib.rs",
        "a string edit is under no law: {diff}"
    );
    assert!(
        edit["hunks"][0]["lines"][1]
            .as_str()
            .unwrap()
            .contains("bbbbb"),
        "{diff}"
    );
}

#[test]
fn removing_a_clause_keeps_a_marker_line_inside_a_string() {
    let (dir, id) = tree_with_a_marker_in_a_string();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("- (a) Retry for 30s.", "- (a) ~~Retry for 30s.~~"),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    let lib = read(root, "src/lib.rs");
    assert!(!lib.contains(&format!("    // § {id}.a@")), "{lib}");
    assert!(
        lib.contains(&format!("\n// § {id}.a@aaaaa\n// § end {id}.a\n")),
        "{lib}"
    );
}

#[test]
fn fix_leaves_a_provisional_reference_inside_a_string() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "# G\n\n**§ +workload The workload fails open.**\n\n- (a) Retry for 30s.\n",
    );
    let lib = "pub fn run() {\n    // § +workload.a\n    retry();\n}\n\nfn retry() {}\n\npub fn sample() -> &'static str {\n    r\"\n// § +workload.a\n\"\n}\n\npub fn name() -> &'static str {\n    \"§ +workload\"\n}\n";
    write(root, "src/lib.rs", lib);
    let script = "x = 1\n# § +workload.a\ny = \"§ +workload\"\n";
    write(root, "src/a.rb", script);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    let id = law_id(root, "docs/decisions/graph.md");
    let lib = read(root, "src/lib.rs");
    assert!(lib.contains(&format!("    // § {id}.a@")), "{lib}");
    assert!(lib.contains("r\"\n// § +workload.a\n\""), "{lib}");
    assert!(lib.contains("\"§ +workload\""), "{lib}");
    let script = read(root, "src/a.rb");
    assert!(script.contains(&format!("# § {id}.a@")), "{script}");
    assert!(script.contains("y = \"§ +workload\""), "{script}");
    fails_on_the_string_alone(root, &["check"]);
}

#[test]
fn a_remint_and_eject_keep_a_marker_line_inside_a_string() {
    let (dir, id) = tree_with_a_marker_in_a_string();
    let root = dir.path();
    let held = format!("\n// § {id}.a@aaaaa\n// § end {id}.a\n");
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "The workload fails open.",
            "The workload fails open, always.",
        ),
    );
    run(root, &["accept", &id, "--write"]).success();
    let new = law_id(root, "docs/decisions/graph.md");
    assert_ne!(new, id);
    let lib = read(root, "src/lib.rs");
    assert!(lib.contains(&format!("    // § {new}.a@")), "{lib}");
    assert!(lib.contains(&held), "{lib}");
    run(root, &["eject", "--write"]).success();
    let lib = read(root, "src/lib.rs");
    assert!(!lib.contains(&format!("    // § {new}.a@")), "{lib}");
    assert!(lib.contains(&held), "{lib}");
}

fn stdout_of(out: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&out.get_output().stdout).to_string()
}

/// The id of the `nth` head of `rel`, counting from 1.
fn nth_id(dir: &std::path::Path, rel: &str, nth: usize) -> String {
    read(dir, rel).split("id=\"").nth(nth).unwrap()[..9].to_string()
}

/// `closed_tree` with a law `+late` and its marker in `extra`, not yet minted.
fn add_late_law(dir: &std::path::Path) {
    let note = read(dir, "docs/decisions/graph.md");
    write(
        dir,
        "docs/decisions/graph.md",
        &format!("{note}\n**§ +late A late law.**\n"),
    );
    edit(
        dir,
        "src/lib.rs",
        "pub fn extra() {\n",
        "pub fn extra() {\n    // § +late\n",
    );
}

/// `HEAD`, every ref and the index, as git prints them.
fn git_state(dir: &std::path::Path) -> String {
    [
        &["rev-parse", "HEAD"][..],
        &["for-each-ref"],
        &["ls-files", "--stage"],
    ]
    .iter()
    .map(|args| git_out(dir, args))
    .collect()
}

#[test]
fn bare_silcrow_prints_the_help_and_reads_no_tree() {
    let (dir, _) = closed_tree();
    drift_run(dir.path());
    let help = com().arg("help").output().unwrap();
    let outside = tempfile::tempdir().unwrap();
    for at in [dir.path(), outside.path()] {
        let bare = com().current_dir(at).output().unwrap();
        assert_eq!(bare.status.code(), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&bare.stdout),
            String::from_utf8_lossy(&help.stdout)
        );
    }
}

#[test]
fn fix_never_re_pins_an_edited_span_and_check_still_names_accept() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    let drifted = read(dir.path(), "src/lib.rs");
    run(dir.path(), &["fix", "--write"]).success();
    assert_eq!(read(dir.path(), "src/lib.rs"), drifted);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`silcrow diff --law {id}.a`, then accept it with the other drifts you read"
        )));
}

#[test]
fn a_drift_line_names_what_moved_or_every_input_its_digest_reads() {
    let (dir, id) = closed_tree();
    drift_run(dir.path());
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {id}.a changed since its pin @"
        )))
        .stdout(predicates::str::contains(
            ": its span reads otherwise since the last commit that held this pin.",
        ));
    git(dir.path(), &["update-ref", "-d", "HEAD"]);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(
            ": its span, a followed callee, its law or clause text or its project path reads otherwise.",
        ));
}

/// A rewrite that keeps every name, literal and call still reads as a drift like any other:
/// `return` changes what the function gives back, and no label sends it to an accept of many.
#[test]
fn a_drift_whose_names_literals_and_calls_read_alike_is_named_as_any_drift() {
    let (dir, id) = closed_tree();
    let lib = read(dir.path(), "src/lib.rs");
    // `return` is a keyword, so only the syntax around the call moved under (a), while (b)
    // calls once more.
    let edited = lib.replacen(
        "    retry();\n}\n\npub fn halt",
        "    return retry();\n}\n\npub fn halt",
        1,
    );
    let (head, tail) = edited.split_once("pub fn halt").unwrap();
    let tail = tail.replacen("    retry();", "    retry();\n    retry();", 1);
    fs::write(
        dir.path().join("src/lib.rs"),
        format!("{head}pub fn halt{tail}"),
    )
    .unwrap();
    let out = stdout_of(&run(dir.path(), &["check"]).failure());
    let line = |addr: &str| {
        out.lines()
            .find(|l| l.contains(&format!("§ {addr} changed since its pin")))
            .unwrap_or_else(|| panic!("{addr} in {out}"))
            .to_string()
    };
    for addr in [format!("{id}.a"), format!("{id}.b")] {
        assert!(
            line(&addr).ends_with(&format!(
                "Read it against its law or clause with `silcrow diff --law {addr}`, then accept it with the other drifts you read, in one `silcrow accept <address>...`."
            )),
            "{out}"
        );
    }
    assert!(!out.contains("mechanical"), "{out}");
    let json = stdout_of(&run(dir.path(), &["check", "--json"]).failure());
    assert!(!json.contains("\"mechanical\""), "{json}");
}

#[test]
fn fix_write_ends_its_stdout_with_one_line_that_opens_with_a_check_mark() {
    let (dir, _) = closed_tree();
    let ends_once = |dir: &std::path::Path| {
        let stdout = stdout_of(&run(dir, &["fix", "--write"]).success());
        let marked: Vec<&str> = stdout
            .lines()
            .filter(|line| line.starts_with('✓'))
            .collect();
        assert_eq!(marked.len(), 1, "{stdout}");
        assert_eq!(stdout.lines().last(), marked.first().copied(), "{stdout}");
    };
    ends_once(dir.path());
    add_late_law(dir.path());
    ends_once(dir.path());
    run(dir.path(), &["check"]).success();
}

#[test]
fn accept_of_a_reworded_published_law_names_each_re_pin_and_commits_nothing() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n**§ +audit Every retry is logged.**\n\n- (a) It logs what [{id}](#{id}) retries.\n"),
    );
    edit(
        root,
        "src/lib.rs",
        "pub fn extra() {\n",
        "pub fn extra() {\n    // § +audit.a\n",
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "audit"]);
    let audit = nth_id(root, "docs/decisions/graph.md", 2);
    git(root, &["checkout", "-q", "-b", "work"]);
    let head = git_out(root, &["rev-parse", "HEAD"]);
    reword(root);
    let stdout = stdout_of(&run(root, &["accept", &id, "--write"]).success());
    let new = law_id(root, "docs/decisions/graph.md");
    for line in [
        format!("REPIN src/lib.rs § {new}.a, a clause of § {new}"),
        format!("REPIN src/lib.rs § {new}.b, a clause of § {new}"),
        format!("REPIN src/lib.rs § {audit}.a, a law that cites § {new}"),
    ] {
        assert!(stdout.contains(&line), "{line}\n{stdout}");
    }
    assert_eq!(git_out(root, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        git_out(root, &["status", "--porcelain"]),
        " M docs/decisions/graph.md\n M src/lib.rs\n"
    );
    run(root, &["check"]).success();
}

#[test]
fn a_comparing_check_names_each_clause_pin_a_remint_re_pinned_as_accepted_and_none_as_gone() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    reword(root);
    run(root, &["accept", &id, "--write"]).success();
    let new = law_id(root, "docs/decisions/graph.md");
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: § {new}.a carries @"
        )))
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:7: § {new}.b carries @"
        )))
        .stdout(predicates::str::contains("it was re-pinned"))
        .stdout(predicates::str::contains("its marker moved or its pin was removed").not());
}

#[test]
fn check_verbose_opens_with_the_count_of_files_it_scans() {
    let (dir, _) = closed_tree();
    let stdout = stdout_of(&run(dir.path(), &["check", "--verbose"]).success());
    let count = stdout
        .strip_prefix("Scanning ")
        .and_then(|rest| rest.split_once(" files...\n"))
        .map(|(count, _)| count);
    assert!(
        count.is_some_and(|count| count.parse::<usize>().is_ok_and(|count| count > 0)),
        "{stdout}"
    );
    run(dir.path(), &["check"])
        .success()
        .stdout(predicates::str::contains("Scanning").not());
}

#[test]
fn a_reworded_carrying_sentence_names_accept_for_a_change_of_form() {
    let (dir, id) = closed_tree();
    reword(dir.path());
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "docs/decisions/graph.md:3: § {id} content-hash does not match its carrying sentence. For a change of form run `silcrow accept {id}`."
        )));
}

#[test]
fn a_drifted_block_or_skill_pointer_line_of_check_names_install() {
    let (dir, _) = closed_tree();
    fs::write(
        dir.path().join(".agents/skills/silcrow/SKILL.md"),
        "---\nname: silcrow\n---\nold\n",
    )
    .unwrap();
    edit(
        dir.path(),
        "AGENTS.md",
        "Engineering principles:",
        "Principles:",
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(
            "AGENTS.md differs from this binary. Run `silcrow install`.",
        ))
        .stdout(predicates::str::contains(
            "SKILL.md differs from this binary. Run `silcrow install`.",
        ));
    common::silcrow()
        .env("CI", "true")
        .current_dir(dir.path())
        .arg("check")
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "AGENTS.md differs from this binary. Run `silcrow install`.",
        ))
        .stdout(predicates::str::contains("  WRN "))
        .stdout(predicates::str::contains("  ERR ").not());
}

#[test]
fn list_of_an_id_prints_that_law_with_its_declared_date_and_age_and_no_other_law() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(
        root,
        "docs/decisions/other.md",
        "## Other\n\n**§ abcdefgh1 Another law.**\n",
    );
    run(root, &["list", "--json"])
        .success()
        .stdout(predicates::str::contains("abcdefgh1"));
    let json = diff_json(root, &["list", &id]);
    assert_eq!(json["id"], id.as_str(), "{json}");
    assert_eq!(json["meta"]["markers"]["code"], 2, "{json}");
    assert!(json["meta"]["declared_on"].is_string(), "{json}");
    assert!(json["meta"]["age"].is_string(), "{json}");
    assert!(!json.to_string().contains("abcdefgh1"), "{json}");
}

#[test]
fn list_and_log_read_an_id_without_case_and_log_fails_on_an_unknown_id() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let json = diff_json(root, &["list", &id.to_ascii_uppercase()]);
    assert_eq!(json["id"], id.as_str(), "{json}");
    run(root, &["log", &id.to_ascii_uppercase()])
        .success()
        .stdout(predicates::str::contains(format!(
            "[{id}] The workload fails open."
        )));
    run(root, &["log", "zzzzzzzz9"])
        .failure()
        .stderr(predicates::str::contains("no law `zzzzzzzz9`"))
        .stdout(predicates::str::is_empty());
}

/// MDX, whose compiler refuses an HTML comment, takes its markers in `{/* */}`; Markdown, where
/// that form renders as text, does not.
#[test]
fn an_mdx_page_takes_its_doc_marker_in_an_mdx_comment() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    edit(root, "AGENTS.md", " docs=\"\"", " docs=\"site/**/*.mdx\"");
    edit(root, "docs/decisions/graph.md", "**§ <a", "**§! <a");
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "has no documentation marker (`{{/* § {id} */}}`"
        )));
    write(
        root,
        "site/guide.md",
        &format!("# Guide\n\n{{/* § {id} */}}\n\nRetry.\n"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains("has no documentation marker"));
    write(
        root,
        "site/guide.mdx",
        &format!("# Guide\n\n## Retry\n\n{{/* § {id} */}}\n\nRetry for 30s.\n\n{{/* § end {id} */}}\n\nMore.\n"),
    );
    run(root, &["fix", "--write"]).success();
    let page = fs::read_to_string(root.join("site/guide.mdx")).unwrap();
    assert!(page.contains(&format!("{{/* § {id}@")), "{page}");
    assert!(page.contains(" */}\n"), "{page}");
    run(root, &["check"]).success();
    edit(root, "site/guide.mdx", "More.", "Much more.");
    run(root, &["check"]).success();
    edit(root, "site/guide.mdx", "30s", "60s");
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains("site/guide.mdx"));
}

#[test]
fn a_marker_after_a_byte_order_mark_and_a_markdown_file_by_any_extension_count() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    write(root, "src/lib.rs", &format!("\u{feff}{lib}"));
    write(
        root,
        "src/job.go",
        &format!("\u{feff}// § {id}.a\npackage job\n"),
    );
    run(root, &["fix", "--write"]).success();
    let job = fs::read_to_string(root.join("src/job.go")).unwrap();
    assert!(job.starts_with(&format!("\u{feff}// § {id}.a@")), "{job}");
    run(root, &["check"]).success();
    edit(
        root,
        "AGENTS.md",
        " docs=\"\"",
        " docs=\"GUIDE.MD guide.markdown page.mdx\"",
    );
    for name in ["GUIDE.MD", "guide.markdown", "page.mdx"] {
        write(
            root,
            name,
            &format!("# Guide\n\n<!-- § {id} -->\n\nRetry.\n"),
        );
    }
    run(root, &["fix", "--write"]).success();
    for name in ["GUIDE.MD", "guide.markdown", "page.mdx"] {
        let text = fs::read_to_string(root.join(name)).unwrap();
        assert!(text.contains(&format!("<!-- § {id}@")), "{name}: {text}");
    }
    let report = run(root, &["check", "--verbose"]).success();
    let out = String::from_utf8_lossy(&report.get_output().stdout).to_string();
    assert!(out.contains("job.go: `Go` has no tested grammar"), "{out}");
    for name in ["GUIDE.MD", "guide.markdown", "page.mdx"] {
        assert!(!out.contains(&format!("{name}: `")), "{out}");
    }
}

#[test]
fn list_long_json_carries_the_age_of_each_law() {
    let (dir, id) = closed_tree();
    let json = diff_json(dir.path(), &["list", "--long", "--json"]);
    let law = &json["decisions"][0]["laws"][0];
    assert_eq!(law["id"], id.as_str(), "{json}");
    assert!(law["meta"]["declared_on"].is_string(), "{json}");
    assert!(law["meta"]["age"].is_string(), "{json}");
}

#[test]
fn a_marker_on_a_struck_clause_or_a_tombstone_fails_check() {
    let (dir, id) = closed_tree();
    let note = "docs/decisions/graph.md";
    edit(
        dir.path(),
        note,
        "- (a) Retry for 30s.",
        "- (a) ~~Retry for 30s.~~",
    );
    edit(
        dir.path(),
        note,
        "- (b) Never fail closed.",
        "- (b) **Retired.**",
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:2: `{id}.a` points at a retired clause. Run `silcrow accept {id}.a` to remove its markers."
        )))
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:7: `{id}.b` points at a retired clause. Run `silcrow accept {id}.b` to remove its markers."
        )));
}

#[test]
fn a_marker_on_a_struck_law_fails_check_naming_the_accept_that_removes_it() {
    let (dir, id) = closed_tree();
    edit(
        dir.path(),
        "src/lib.rs",
        "pub fn extra() {\n    retry();",
        &format!("pub fn extra() {{\n    // § {id}\n    retry();"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    edit(
        dir.path(),
        "docs/decisions/graph.md",
        "The workload fails open.**",
        "~~The workload fails open.~~**",
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`{id}` points at a struck law. Run `silcrow accept {id}` to remove its markers."
        )))
        .stdout(predicates::str::contains(format!(
            "`{id}.a` points at a retired clause. Run `silcrow accept {id}.a` to remove its markers."
        )));
    run(dir.path(), &["accept", &id, "--write"]).success();
    run(dir.path(), &["check"])
        .stdout(predicates::str::contains("points at a struck law").not())
        .stdout(predicates::str::contains("points at a retired clause").not());
}

#[test]
fn accept_of_an_active_law_or_clause_deletes_no_line_of_any_note() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    drift_run(root);
    let lines = read(root, "src/lib.rs").lines().count();
    for addr in [format!("{id}.a"), format!("{id}.b"), id.clone()] {
        run(root, &["accept", &addr, "--write"]).success();
        assert_eq!(read(root, "docs/decisions/graph.md"), note, "{addr}");
        assert_eq!(read(root, "src/lib.rs").lines().count(), lines, "{addr}");
    }
    run(root, &["check"]).success();
}

#[test]
fn accept_of_a_reworded_law_never_published_remints_it_with_no_alias_anchor() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    add_late_law(root);
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "late"]);
    let late = nth_id(root, "docs/decisions/graph.md", 2);
    edit(
        root,
        "docs/decisions/graph.md",
        "A late law.",
        "A later law.",
    );
    run(root, &["accept", &late, "--write"]).success();
    let note = read(root, "docs/decisions/graph.md");
    assert!(note.contains("A later law."), "{note}");
    assert!(!note.contains(&late), "{note}");
    assert!(!read(root, "src/lib.rs").contains(&late));
    run(root, &["check"]).success();
}

#[test]
fn squash_keeps_a_published_law_the_branch_strikes_under_an_id_that_keeps_it_as_alias() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = "docs/decisions/graph.md";
    git(root, &["checkout", "-q", "-b", "work"]);
    let text = read(root, note);
    write(
        root,
        note,
        &format!("{text}\n**§ +born A law born on the branch.**\n"),
    );
    run(root, &["fix", "--write"]).success();
    edit(
        root,
        note,
        "A law born on the branch.",
        "~~A law born on the branch.~~",
    );
    reword(root);
    run(root, &["accept", &id, "--write"]).success();
    edit(
        root,
        note,
        "The workload always fails open.",
        "~~The workload always fails open.~~",
    );
    run(root, &["squash", "--write"]).success();
    let squashed = read(root, note);
    assert!(
        squashed.contains(&format!(
            "<a id=\"{id}\"></a> ~~The workload always fails open.~~**"
        )),
        "{squashed}"
    );
    assert!(!squashed.contains("born on the branch"), "{squashed}");
}

#[test]
fn squash_leaves_a_provisional_name_as_written() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    add_late_law(root);
    let note = read(root, "docs/decisions/graph.md");
    run(root, &["squash", "--write"]).success();
    assert_eq!(read(root, "docs/decisions/graph.md"), note);
    assert!(note.contains("**§ +late A late law.**"), "{note}");
}

#[test]
fn squash_on_the_published_branch_reads_the_first_parent_of_head_as_its_base() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let note = "docs/decisions/graph.md";
    git(root, &["checkout", "-q", "-b", "work"]);
    let text = read(root, note);
    write(
        root,
        note,
        &format!("{text}\n**§ +born A law born on the branch.**\n"),
    );
    run(root, &["fix", "--write"]).success();
    edit(
        root,
        note,
        "A law born on the branch.",
        "~~A law born on the branch.~~",
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "born"]);
    git(root, &["checkout", "-q", "main"]);
    git(
        root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "merge",
            "-q",
            "--no-ff",
            "--no-edit",
            "work",
        ],
    );
    assert!(read(root, note).contains("born on the branch"));
    run(root, &["squash", "--write"]).success();
    let squashed = read(root, note);
    assert!(!squashed.contains("born on the branch"), "{squashed}");
    run(root, &["check"]).success();
}

#[test]
fn log_hides_a_step_that_is_only_a_scheme_remint_unless_verbose() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a> The workload fails open.**\n\n- (a) Retry for 30s.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § abcdefgh1.a\n    retry();\n}\n\nfn retry() {}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "legacy"]);
    run(root, &["fix", "--remint", "--write"]).success();
    git(root, &["add", "."]);
    git(
        root,
        &[
            "commit",
            "-q",
            "--no-verify",
            "-m",
            "remint\n\nSilcrow-Op: remint",
        ],
    );
    let new = law_id(root, "docs/decisions/graph.md");
    run(root, &["log", &new])
        .success()
        .stdout(predicates::str::contains("[abcdefgh1] declare, "))
        .stdout(predicates::str::contains(format!("[{new}] remint, ")).not());
    run(root, &["log", &new, "--verbose"])
        .success()
        .stdout(predicates::str::contains(format!("[{new}] remint, ")));
}

#[test]
fn list_warns_on_a_duplicate_id_naming_both_places() {
    let dir = project_tree();
    write(
        dir.path(),
        "docs/decisions/two.md",
        "## Two\n\n**§ kwk5d4ekm Another law.**\n",
    );
    run(dir.path(), &["list", "--json"])
        .success()
        .stderr(predicates::str::contains(
            "warning: docs/decisions/two.md:3: duplicate law id kwk5d4ekm, first carried at docs/decisions/graph.md:3",
        ));
}

#[test]
fn a_link_cite_of_a_struck_clause_in_a_note_passes_check_with_no_warning() {
    let (dir, id) = closed_tree();
    let note = read(dir.path(), "docs/decisions/graph.md");
    write(
        dir.path(),
        "docs/decisions/graph.md",
        &format!("{note}\n- (c) ~~Retry forever.~~\n\nIt once retried forever, [{id}.c](graph.md#{id}).\n"),
    );
    run(dir.path(), &["check", "--verbose"])
        .success()
        .stdout(predicates::str::contains(format!("OK  {id}.c")))
        .stdout(predicates::str::contains("0 error(s), 0 warning(s)"));
}

#[test]
fn fix_rewrites_a_provisional_name_after_code_as_it_rewrites_a_mention() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    add_late_law(root);
    edit(
        root,
        "src/lib.rs",
        "    // § +late\n",
        "    // § +late\n    late(); // see § +late\n",
    );
    run(root, &["fix", "--write"]).success();
    let late = nth_id(root, "docs/decisions/graph.md", 2);
    let lib = read(root, "src/lib.rs");
    assert!(
        lib.contains(&format!("    late(); // see § {late}\n")),
        "{lib}"
    );
    run(root, &["check"]).success();
}

#[test]
fn fix_fails_listing_the_projects_when_a_qualified_path_names_none_and_several_declare_the_id() {
    let dir = monorepo();
    let root = dir.path();
    let queue = law_id(root, "packages/billing/async/docs/decisions/queue.md");
    write(
        root,
        "docs/decisions/jobs.md",
        "# Jobs\n\n**§ +jobs A job runs at most once.**\n",
    );
    write(
        root,
        "src/jobs.rs",
        "pub fn jobs() {\n    // § +jobs\n    once();\n}\n",
    );
    run(root, &["fix", "--write"]).success();
    assert_eq!(law_id(root, "docs/decisions/jobs.md"), queue);
    let marker =
        format!("pub fn bill_once() {{\n    // § packages/nope:{queue}\n    once();\n}}\n");
    write(root, "packages/billing/src/once.rs", &marker);
    run(&root.join("packages/billing"), &["fix", "--write"])
        .failure()
        .stderr(predicates::str::contains(format!(
            "`packages/nope:{queue}` names no project, and the id is declared in several: `.`, `packages/billing/async`."
        )));
    assert_eq!(read(root, "packages/billing/src/once.rs"), marker);
}

#[test]
fn fix_rewrites_a_qualified_cite_after_the_declaring_note_of_another_project_moves() {
    let dir = monorepo();
    let root = dir.path();
    let billing = root.join("packages/billing");
    let retention = law_id(root, "docs/decisions/retention.md");
    let cite = |path: &str| {
        format!("# Archive\n\nAn archive follows [.:{retention}](../../../../docs/decisions/{path}#{retention}).\n")
    };
    write(&billing, "docs/decisions/archive.md", &cite("retention.md"));
    run(&billing, &["check"]).success();
    fs::create_dir_all(root.join("docs/decisions/keep")).unwrap();
    fs::rename(
        root.join("docs/decisions/retention.md"),
        root.join("docs/decisions/keep/retention.md"),
    )
    .unwrap();
    run(&billing, &["fix", "--write"]).success();
    assert_eq!(
        read(&billing, "docs/decisions/archive.md"),
        cite("keep/retention.md")
    );
    run(&billing, &["check"]).success();
}

#[test]
fn a_marker_in_another_project_pays_no_duty_of_the_project_that_declares_its_law() {
    let dir = monorepo();
    let root = dir.path();
    let retention = law_id(root, "docs/decisions/retention.md");
    write(
        root,
        "src/lib.rs",
        &format!(
            "pub fn purge() {{\n    // § {retention}.b\n    delete();\n}}\n\nfn delete() {{}}\n"
        ),
    );
    write(
        root,
        "packages/billing/src/purge.rs",
        &format!(
            "pub fn purge() {{\n    // § .:{retention}.a\n    delete();\n}}\n\nfn delete() {{}}\n"
        ),
    );
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "bare layout"]);
    run(root, &["fix", "--all", "--write"]).success();
    run(&root.join("packages/billing"), &["check"]).success();
    run(root, &["check", "--all"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "[.] docs/decisions/retention.md:5: § {retention}.a has no code marker"
        )))
        .stdout(predicates::str::contains("1 error(s)"));
}

#[test]
fn adopting_a_law_of_no_project_or_of_its_own_project_fails() {
    let dir = monorepo();
    let root = dir.path();
    let billing = root.join("packages/billing");
    let retention = law_id(root, "docs/decisions/retention.md");
    let invoice = law_id(&billing, "docs/decisions/invoice.md");
    let note = read(&billing, "docs/decisions/invoice.md");
    write(
        &billing,
        "docs/decisions/invoice.md",
        &format!("{note}\n**§ packages/nope:{retention}**\n"),
    );
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ packages/nope:{retention} names no project"
        )));
    write(
        &billing,
        "docs/decisions/invoice.md",
        &format!("{note}\n**§ packages/billing:{invoice}**\n"),
    );
    run(&billing, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ packages/billing:{invoice} adopts a law of its own project"
        )));
}

#[test]
fn a_project_path_outside_the_grammar_fails_every_verb() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(root, ".tools/AGENTS.md", &read(root, "AGENTS.md"));
    for args in [
        &["check"][..],
        &["list"],
        &["diff"],
        &["log", id.as_str()],
        &["stats"],
        &["fix"],
        &["squash"],
        &["accept", id.as_str()],
        &["eject"],
        &["install"],
        &["agent"],
        &["help"],
    ] {
        run(root, args).failure().stderr(predicates::str::contains(
            "project `.tools` has a path a qualified reference cannot name",
        ));
    }
}

#[test]
fn a_writing_verb_of_a_development_build_announces_its_mode_before_it_acts() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    let addr = format!("{id}.a");
    for args in [
        &["fix"][..],
        &["accept", addr.as_str()],
        &["squash"],
        &["install"],
        &["eject"],
    ] {
        run(root, args)
            .success()
            .stderr(predicates::str::starts_with(
                "silcrow: dry-run: nothing will be written\n",
            ));
    }
    run(root, &["fix", "--write"])
        .success()
        .stderr(predicates::str::starts_with(
            "silcrow: write: the tree will be modified\n",
        ));
}

#[test]
fn an_accept_dry_run_names_what_it_would_repin_and_shows_only_the_changed_hunks() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    drift_run(root);
    let lib = read(root, "src/lib.rs");
    let addr = format!("{id}.a");
    let out = stdout_of(&run(root, &["accept", &addr]).success());
    assert!(
        out.contains(&format!("  would REPIN src/lib.rs § {addr}\n")),
        "{out}"
    );
    assert!(!out.contains("  REPIN"), "{out}");
    assert!(out.contains("@@ -1,"), "{out}");
    assert!(
        !out.contains(" fn retry() {}"),
        "an unchanged line far from the pin: {out}"
    );
    assert!(
        out.ends_with(&format!(
            "\nNothing was written: run `silcrow accept {addr} --write` to write it.\n"
        )),
        "{out}"
    );
    assert_eq!(read(root, "src/lib.rs"), lib);
    let out = stdout_of(&run(root, &["accept", &addr, "--write"]).success());
    assert!(
        out.contains(&format!("  REPIN src/lib.rs § {addr}\n")),
        "{out}"
    );
}

#[test]
fn an_eject_dry_run_shows_a_file_it_deletes_against_an_empty_result() {
    let (dir, _) = closed_tree();
    let skill = read(dir.path(), ".agents/skills/silcrow/SKILL.md");
    let stdout = stdout_of(&run(dir.path(), &["eject"]).success());
    let header = "--- a/.agents/skills/silcrow/SKILL.md\n+++ b/.agents/skills/silcrow/SKILL.md\n";
    let at = stdout.find(header).unwrap_or_else(|| panic!("{stdout}")) + header.len();
    let shown: Vec<&str> = stdout[at..]
        .lines()
        .take_while(|line| !line.is_empty())
        .collect();
    let mut removed = vec![format!("@@ -1,{} +0,0 @@", skill.lines().count())];
    removed.extend(skill.lines().map(|line| format!("-{line}")));
    assert_eq!(shown, removed, "{stdout}");
    assert_eq!(read(dir.path(), ".agents/skills/silcrow/SKILL.md"), skill);
}

#[test]
fn a_dry_run_of_fix_or_accept_leaves_head_the_index_and_every_ref() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    add_late_law(root);
    git(root, &["add", "."]);
    let state = git_state(root);
    run(root, &["fix"])
        .success()
        .stdout(predicates::str::contains("MINT +late"));
    reword(root);
    run(root, &["accept", &id])
        .success()
        .stdout(predicates::str::contains(format!("REMAP {id} -> ")));
    assert_eq!(git_state(root), state);
}

/// The tree walks recurse once per level: a file nested a few thousand levels deep is read, and
/// one deeper than the limit fails with an error that names it rather than overflow the stack.
#[test]
fn a_deeply_nested_file_is_read_or_named_and_never_aborts() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let nested = |n: usize| {
        format!(
            "function f() {{\n  // § {id}.a\n  return {}{};\n}}\n",
            "[".repeat(n),
            "]".repeat(n)
        )
    };
    write(root, "src/deep.js", &nested(2_000));
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    write(root, "src/deep.js", &nested(12_000));
    let named = || predicates::str::contains("src/deep.js: its syntax tree nests deeper than");
    run(root, &["check"]).failure().stdout(named());
    run(root, &["fix", "--write"]).failure().stdout(named());
    run(root, &["accept", &format!("{id}.a"), "--write"])
        .failure()
        .stdout(named());
}

/// A reader that closes stdout early, as `| head -1` does, ends the run as `SIGPIPE` would, with
/// no panic report.
#[test]
fn a_closed_stdout_ends_the_run_quietly() {
    let (dir, id) = closed_tree();
    for args in [vec!["list"], vec!["log", id.as_str()]] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut com = std::process::Command::new(env!("CARGO_BIN_EXE_silcrow"));
        for var in common::CI_VARS {
            com.env_remove(var);
        }
        let out = com
            .current_dir(dir.path())
            .args(&args)
            .stdout(writer)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!stderr.contains("panicked"), "{args:?}: {stderr}");
        assert_eq!(out.status.code(), Some(141), "{args:?}: {stderr}");
    }
}

#[test]
fn eject_write_leaves_head_every_ref_and_the_index() {
    let (dir, _) = closed_tree();
    let state = git_state(dir.path());
    run(dir.path(), &["eject", "--write"]).success();
    assert!(!dir.path().join("AGENTS.md").exists());
    assert_eq!(git_state(dir.path()), state);
}
