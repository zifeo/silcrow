use predicates::prelude::*;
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

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "."]);
    git(dir, &["commit", "--no-verify", "-m", msg]);
}

fn json(dir: &Path, args: &[&str]) -> serde_json::Value {
    let mut args = args.to_vec();
    if !args.contains(&"--json") {
        args.push("--json");
    }
    let out = run(dir, &args).success();
    serde_json::from_slice(&out.get_output().stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.get_output().stdout)))
}

/// A law with clauses (a) and (b) pinned in `src/lib.rs`, closed and committed on `main`.
fn closed_tree() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/graph.md",
        "## Runtime without us\n\n**§ +workload The workload fails open.**\n\n- (a) Retry for 30s.\n\n- (b) Never fail closed.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    // § +workload.a\n    retry();\n}\n\npub fn halt() {\n    // § +workload.b\n    retry();\n}\n\npub fn extra() {\n    retry();\n}\n\nfn retry() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let note = read(root, "docs/decisions/graph.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

/// An agent worktree under a dot directory is a nested checkout no verb reads: `diff` lists
/// neither it nor anything in it under no law, and still lists an untracked file of the project.
#[test]
fn a_nested_checkout_is_left_out_of_the_changes_under_no_law() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    git(
        root,
        &["worktree", "add", "-q", ".claude/worktrees/w1", "-b", "w1"],
    );
    write(root, "notes.txt", "loose\n");
    let out = json(root, &["diff", "--json"]);
    let paths: Vec<&str> = out["ungoverned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["notes.txt"], "{out}");
}

/// A changed file whose path holds a space is listed under no law like any other.
#[test]
fn a_changed_path_with_a_space_is_listed_under_no_law() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    write(root, "c/sp ace.rs", "pub fn a() {}\n");
    write(root, "c/plain.rs", "pub fn b() {}\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "c"]);
    write(root, "c/sp ace.rs", "pub fn a() { let _ = 1; }\n");
    write(root, "c/plain.rs", "pub fn b() { let _ = 1; }\n");
    let out = json(root, &["diff", "--json"]);
    let mut paths: Vec<&str> = out["ungoverned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    paths.sort();
    assert_eq!(paths, ["c/plain.rs", "c/sp ace.rs"], "{out}");
}

/// `closed_tree` with a second pin of clause (a), over `extra`, whose span differs from the
/// first.
fn second_pin(root: &Path, id: &str) {
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n    retry();\n",
            &format!("pub fn extra() {{\n    // § {id}.a\n    retry();\n    log();\n"),
        ),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
}

/// Every change of the laws whose status the group `key` names, with each pin of their
/// places as a marker change, and the text of a part whose places moved and text did not as
/// its recall. `laws` names the laws changed otherwise: their text or their code.
fn group(json: &serde_json::Value, key: &str) -> Vec<serde_json::Value> {
    let statuses: &[&str] = match key {
        "declared" => &["new"],
        "laws" => &["text-changed", "changed"],
        key => &[key][..],
    };
    let mut out = Vec::new();
    for law in json["laws"]
        .as_array()
        .unwrap_or_else(|| panic!("no laws: {json}"))
        .iter()
        .filter(|law| statuses.contains(&law["status"].as_str().unwrap()))
    {
        let parts = std::iter::once(&law["sentence"]).chain(law["clauses"].as_array().unwrap());
        for part in parts {
            out.extend(part["changes"].as_array().unwrap().iter().cloned());
            let locations = part["locations"].as_array().unwrap();
            if !locations.is_empty() && part["text"]["old"] == part["text"]["new"] {
                out.push(serde_json::json!({
                    "kind": "recall",
                    "address": part["address"],
                    "new": part["text"]["new"],
                }));
            }
            for location in locations {
                for pin in location["pins"].as_array().unwrap() {
                    let kind = match pin["kind"].as_str().unwrap() {
                        "unchanged" => continue,
                        kind @ ("accepted" | "drift") => kind,
                        _ => "marker",
                    };
                    let mut change = pin.clone();
                    change["kind"] = kind.into();
                    change["address"] = part["address"].clone();
                    change["path"] = location["path"].clone();
                    change["callees"] = location["callees"].clone();
                    change["reads"] = location["reads"].clone();
                    out.push(change);
                }
            }
        }
    }
    out
}

fn addresses(changes: &[serde_json::Value], kind: &str) -> Vec<String> {
    let mut out: Vec<String> = changes
        .iter()
        .filter(|c| c["kind"] == kind)
        .map(|c| c["address"].as_str().unwrap().to_string())
        .collect();
    out.sort();
    out
}

#[test]
fn a_law_deleted_without_a_strike_lists_its_struck_clauses_too() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Never fail closed.", "~~Never fail closed.~~"),
    );
    let lib = read(root, "src/lib.rs");
    let b = lib
        .lines()
        .find(|l| l.contains(&format!("{id}.b")))
        .unwrap();
    write(root, "src/lib.rs", &lib.replace(&format!("{b}\n"), ""));
    run(root, &["check"]).success();
    commit(root, "strike b");
    write(root, "docs/decisions/graph.md", "## Runtime without us\n");
    write(root, "src/lib.rs", "pub fn run() {\n    retry();\n}\n");
    run(root, &["check"]).success();
    let diff = json(root, &["diff", "--json"]);
    assert_eq!(
        addresses(&group(&diff, "deleted"), "deleted"),
        vec![id.clone(), format!("{id}.a"), format!("{id}.b")],
        "{diff}"
    );
    assert!(group(&diff, "retired").is_empty(), "{diff}");
    assert!(group(&diff, "removed").is_empty(), "{diff}");
}

#[test]
fn a_renamed_note_and_code_file_read_as_moved() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(
        root,
        &["mv", "docs/decisions/graph.md", "docs/decisions/moved.md"],
    );
    git(root, &["mv", "src/lib.rs", "src/moved.rs"]);
    run(root, &["check"]).success();
    let diff = json(root, &["diff", "--json"]);
    assert!(group(&diff, "declared").is_empty(), "{diff}");
    assert!(group(&diff, "retired").is_empty(), "{diff}");
    let rest = group(&diff, "laws");
    assert_eq!(addresses(&rest, "moved"), vec![id], "{diff}");
    assert!(addresses(&rest, "marker").is_empty(), "{diff}");
}

#[test]
fn a_range_reads_its_right_end_and_not_the_worktree() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Retry for 30s.", "Retry for 40s."),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    commit(root, "forty");
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Retry for 40s.", "Retry for 50s."),
    );
    let diff = json(root, &["diff", "HEAD~1..HEAD", "--json"]).to_string();
    assert!(diff.contains("Retry for 40s."), "{diff}");
    assert!(!diff.contains("Retry for 50s."), "{diff}");
}

/// cme63msgx.a, g4vqb5q5m.b: a range whose ends `HEAD` names reads the same two commits as the
/// range of their hashes, in each spelling `git diff` takes.
#[test]
fn a_range_relative_to_head_reads_the_commits_head_names() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    for secs in [40, 50, 60] {
        let note = read(root, "docs/decisions/graph.md");
        let next = note.replacen(
            &format!("Retry for {}s.", secs - 10),
            &format!("Retry for {secs}s."),
            1,
        );
        write(root, "docs/decisions/graph.md", &next);
        run(root, &["accept", &format!("{id}.a"), "--write"]).success();
        commit(root, &format!("{secs}"));
    }
    let sha = |rev: &str| {
        let out = std::process::Command::new("git")
            .args(["rev-parse", rev])
            .current_dir(root)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let by_hash = json(
        root,
        &["diff", &format!("{}..{}", sha("HEAD~2"), sha("HEAD~1"))],
    );
    let text = by_hash.to_string();
    assert!(
        text.contains("Retry for 40s.") && text.contains("Retry for 50s."),
        "{text}"
    );
    assert!(!text.contains("Retry for 60s."), "{text}");
    assert_eq!(json(root, &["diff", "HEAD~2..HEAD~1"]), by_hash);
    assert_eq!(json(root, &["diff", "HEAD~2", "HEAD~1"]), by_hash);
}

#[test]
fn two_repinned_markers_of_one_address_in_one_file_are_accepted() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    second_pin(root, &id);
    commit(root, "second pin");
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("retry();", "retry(1);"));
    for letter in ["a", "b"] {
        run(root, &["accept", &format!("{id}.{letter}"), "--write"]).success();
    }
    run(root, &["check"]).success();
    let diff = json(root, &["diff", "--json"]);
    let accepted = group(&diff, "accepted");
    let a = format!("{id}.a");
    assert_eq!(
        addresses(&accepted, "accepted"),
        vec![a.clone(), a, format!("{id}.b")],
        "{diff}"
    );
    assert!(group(&diff, "laws").is_empty(), "{diff}");
}

#[test]
fn the_remint_line_stays_beside_other_changes() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    let digest = |letter: &str| {
        let pin = format!("§ {id}.{letter}@");
        let at = lib.find(&pin).unwrap() + pin.len();
        lib[at..at + 5].to_string()
    };
    let old = lib
        .replace(&digest("a"), "aaaaa")
        .replace(&digest("b"), "bbbbb");
    write(root, "src/lib.rs", &old);
    common::record_scheme(root, "1");
    commit(root, "old scheme");
    write(root, "src/lib.rs", &lib);
    common::record_scheme(root, &common::binary_scheme());
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n- (c) Log each retry.\n"),
    );
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n",
            &format!("pub fn extra() {{\n    // § {id}.c\n"),
        ),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    let diff = json(root, &["diff", "--json"]);
    assert_eq!(diff["remint"], true, "{diff}");
    assert_eq!(diff["pinned"], 2, "{diff}");
    assert_eq!(
        addresses(&group(&diff, "declared"), "clause"),
        vec![format!("{id}.c")],
        "{diff}"
    );
    let collapsed = {
        write(root, "src/lib.rs", &lib);
        write(root, "docs/decisions/graph.md", &note);
        json(root, &["diff", "--json"])
    };
    assert_eq!(collapsed["pinned"], 2, "{collapsed}");
    for key in ["block", "laws", "ungoverned"] {
        assert!(collapsed[key].is_array(), "{key}: {collapsed}");
    }
}

#[test]
fn a_new_pin_of_a_clause_recalls_the_clause_text() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    second_pin(root, &id);
    let diff = json(root, &["diff", "--json"]);
    let rest = group(&diff, "laws");
    let recall: Vec<_> = rest.iter().filter(|c| c["kind"] == "recall").collect();
    assert_eq!(recall.len(), 1, "{diff}");
    assert_eq!(recall[0]["address"], format!("{id}.a"), "{diff}");
    assert_eq!(recall[0]["new"], "Retry for 30s.", "{diff}");
}

#[test]
fn the_summary_counts_the_addresses_its_ok_lines_name() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    second_pin(root, &id);
    let out = run(root, &["check", "--verbose"]).success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let ok = stdout.lines().filter(|l| l.starts_with("  OK  ")).count();
    assert_eq!(ok, 2, "{stdout}");
    assert!(
        stdout.contains(&format!("OK  {id}.a")) && stdout.contains("2 pointer(s) resolved"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Graph is closed. 2 reference(s) resolved,"),
        "{stdout}"
    );
}

/// The `markers` line `log` prints for `id`.
fn log_counts(root: &Path, id: &str) -> (String, String) {
    let out = run(root, &["log", id]).success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let head = stdout.lines().next().unwrap_or_default().to_string();
    let counts = stdout
        .lines()
        .find(|l| l.trim_start().starts_with("markers"))
        .unwrap_or_else(|| panic!("{stdout}"))
        .to_string();
    (head, counts)
}

#[test]
fn log_reads_an_alias_as_its_law_and_counts_the_whole_lineage() {
    let (dir, old) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replacen("retry();", "retry(1);", 1),
    );
    for letter in ["a", "b"] {
        run(root, &["accept", &format!("{old}.{letter}"), "--write"]).success();
    }
    commit(root, "re-pin under the old id");
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "The workload fails open.",
            "The workload always fails open.",
        ),
    );
    run(root, &["accept", &old, "--write"]).success();
    let note = read(root, "docs/decisions/graph.md");
    let new = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    assert_ne!(new, old);
    assert!(note.contains(&format!("<a id=\"{old}\"></a>")), "{note}");
    run(root, &["check"]).success();
    commit(root, "accept");
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replacen("retry(1);", "retry(2);", 1),
    );
    for letter in ["a", "b"] {
        run(root, &["accept", &format!("{new}.{letter}"), "--write"]).success();
    }
    commit(root, "re-pin under the new id");
    let (head_new, counts_new) = log_counts(root, &new);
    let (head_old, counts_old) = log_counts(root, &old);
    assert_eq!(head_old, head_new);
    assert!(
        head_old.contains("The workload always fails open."),
        "{head_old}"
    );
    assert_eq!(counts_old, counts_new);
    assert!(counts_new.ends_with("re-pin 2"), "{counts_new}");
}

/// A remint reads as one law under its new id, its text changed and each pin it moved re-pinned
/// under it, never as a retirement beside a new law.
#[test]
fn a_remint_is_one_entry_from_the_old_id_to_the_new() {
    let (dir, old) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "The workload fails open.",
            "The workload always fails open.",
        ),
    );
    run(root, &["accept", &old, "--write"]).success();
    let new = read(root, "docs/decisions/graph.md")
        .split("id=\"")
        .nth(1)
        .unwrap()[..9]
        .to_string();
    assert_ne!(new, old);
    let diff = json(root, &["diff", "--json"]);
    let laws = diff["laws"].as_array().unwrap();
    assert_eq!(laws.len(), 1, "{diff}");
    assert_eq!(laws[0]["id"], new.as_str(), "{diff}");
    assert_eq!(laws[0]["status"], "reminted", "{diff}");
    assert_eq!(laws[0]["reminted_from"], old.as_str(), "{diff}");
    assert_eq!(
        laws[0]["sentence"]["text"]["old"], "The workload fails open.",
        "{diff}"
    );
    let pins: Vec<&serde_json::Value> = laws[0]["clauses"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|clause| clause["locations"].as_array().unwrap())
        .flat_map(|location| location["pins"].as_array().unwrap())
        .collect();
    assert_eq!(pins.len(), 2, "{diff}");
    assert!(pins.iter().all(|pin| pin["kind"] == "accepted"), "{diff}");
    let md = String::from_utf8(
        run(root, &["diff", "--md"])
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .unwrap();
    assert!(
        md.contains(&format!("## § {new}: reminted from {old} to {new}\n")),
        "{md}"
    );
    assert!(!md.contains("retired") && !md.contains(": new"), "{md}");
}

#[test]
fn list_and_log_of_one_law_print_the_same_re_pin_remint_and_accept_counts() {
    let (dir, old) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replacen("retry();", "retry(1);", 1),
    );
    for letter in ["a", "b"] {
        run(root, &["accept", &format!("{old}.{letter}"), "--write"]).success();
    }
    commit(root, "re-pin");
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "The workload fails open.",
            "The workload always fails open.",
        ),
    );
    run(root, &["accept", &old, "--write"]).success();
    commit(root, "accept");
    let note = read(root, "docs/decisions/graph.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    let meta = &json(root, &["list", &id])["meta"];
    let (_, counts) = log_counts(root, &id);
    assert!(
        counts.ends_with(&format!(
            "remint {}  accept {}  re-pin {}",
            meta["remints"], meta["accepts"], meta["repins"]
        )),
        "{counts} {meta}"
    );
    assert_eq!(meta["accepts"], 1, "{meta}");
    assert!(meta["repins"].as_u64() > Some(0), "{meta}");
}

#[test]
fn diff_of_a_revision_git_cannot_resolve_fails_with_gits_own_message() {
    let (dir, _) = closed_tree();
    run(dir.path(), &["diff", "no-such-ref"])
        .failure()
        .stderr(predicate::str::contains(
            "`no-such-ref`: bad revision 'no-such-ref'",
        ));
}

#[test]
fn diff_of_a_law_address_names_the_law_flag() {
    let (dir, id) = closed_tree();
    for address in [id.clone(), format!("{id}.a"), format!("main..{id}")] {
        let law = address.trim_start_matches("main..");
        run(dir.path(), &["diff", &address])
            .failure()
            .stderr(predicate::str::contains(format!(
            "`{law}` names no revision, and reads as a law address: run `silcrow diff --law {law}`"
        )));
    }
}

#[test]
fn a_vanished_nested_project_shows_its_laws_deleted_and_a_comparing_check_names_it() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n\n- (a) Lib clause.\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +lib.a\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    commit(root, "nested project");
    let note = read(root, "lib/docs/decisions/lib.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    git(root, &["checkout", "-q", "-b", "feat"]);
    git(root, &["rm", "-q", "lib/AGENTS.md", "lib/src/l.rs"]);
    commit(root, "drop the project, keep its notes");
    run(root, &["check", "--all"]).success();
    let diff = json(root, &["diff", "--json", "main"]);
    assert_eq!(
        addresses(&group(&diff, "deleted"), "deleted"),
        vec![format!("lib:{id}"), format!("lib:{id}.a")],
        "{diff}"
    );
    run(root, &["check", "--all", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ lib:{id}.a was pinned @"
        )))
        .stdout(predicates::str::contains(
            "its project `lib` no longer exists",
        ))
        .stdout(predicates::str::contains(format!(
            "§ lib:{id} was published at"
        )));
}

/// j44p1s9z8.a, j44p1s9z8.c: a nested project whose whole directory left the tree still reads
/// at the point, and one that moved is no vanished project: it reads what it published at its
/// old path, and none of its pins drifts, as a pin hashes no path of its own project.
#[test]
fn a_nested_project_removed_whole_or_moved_reads_at_the_point() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n\n- (a) Lib clause.\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +lib.a\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    let note = read(root, "lib/docs/decisions/lib.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    git(root, &["checkout", "-q", "-b", "gone"]);
    git(root, &["rm", "-q", "-r", "lib"]);
    commit(root, "drop the whole project");
    run(root, &["check", "--all", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ lib:{id}.a was pinned @"
        )))
        .stdout(predicates::str::contains(format!(
            "§ lib:{id} was published at"
        )));
    git(root, &["checkout", "-q", "main"]);
    git(root, &["checkout", "-q", "-b", "moved"]);
    fs::create_dir_all(root.join("apps")).unwrap();
    git(root, &["mv", "lib", "apps/lib"]);
    commit(root, "move the project");
    run(root, &["check", "--all", "--base", "main"])
        .success()
        .stdout(predicates::str::contains("no longer exists").not())
        .stdout(predicates::str::contains("changed since its pin").not());
    // n4fbh9vd4.f: the review pairs the moved project with itself, as moved and not as removed
    // plus added.
    let out = stdout(&run(root, &["diff", "main", "--all", "--md"]).success());
    for gone in ["deleted", "new", "lib/AGENTS.md", &format!("§ lib:{id}")] {
        assert!(!out.contains(gone), "{gone}: {out}");
    }
    let o = run(root, &["diff", "main", "--md"]).success();
    let err = String::from_utf8_lossy(&o.get_output().stderr).into_owned();
    assert!(err.contains("Nested project(s) `apps/lib` differ"), "{err}");
}

/// g4vqb5q5m.t, d0ta3jafx.a: a move of a nested project in the worktree is hidden to `log`,
/// which reads revisions: the law it names through `diff --law` has the log it had before.
#[test]
fn log_reads_a_nested_project_moved_in_the_worktree_where_head_holds_it() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n",
    );
    write(root, "lib/src/l.rs", "// § +lib\nfn l() {}\n");
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    let note = read(root, "lib/docs/decisions/lib.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    // The age is read after the result, so the lines that carry it are set aside.
    let log = |dir: &Path, addr: &str| {
        stdout(&run(dir, &["log", addr]).success())
            .lines()
            .filter(|line| !line.contains(" ago)"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let before = log(root, &format!("lib:{id}"));
    assert!(before.contains("declare, test"), "{before}");
    fs::create_dir_all(root.join("apps")).unwrap();
    git(root, &["mv", "lib", "apps/lib"]);
    let addr = format!("apps/lib:{id}");
    run(root, &["diff", "--law", &addr]).success();
    assert_eq!(log(root, &addr), before);
    assert_eq!(log(&root.join("apps/lib"), &id), before);
}

/// sh08cg85f.j, wt9yvd3gw: a law a nested project published struck keeps its text through
/// `squash` after the project moved on the branch, and `compress` abrogates it there.
#[test]
fn a_moved_project_keeps_what_it_published_struck_until_compress() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +keep Lib law holds.**\n\n**§ +old Lib law goes.**\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +keep\n    go();\n}\n\nfn m() {\n    // § +old\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    let note = read(root, "lib/docs/decisions/lib.md");
    let old = note.split("id=\"").nth(2).unwrap()[..9].to_string();
    write(
        root,
        "lib/docs/decisions/lib.md",
        &note.replace("Lib law goes.", "~~Lib law goes.~~"),
    );
    run(&root.join("lib"), &["accept", &old, "--write"]).success();
    commit(root, "strike on main");
    git(root, &["checkout", "-q", "-b", "moved"]);
    fs::create_dir_all(root.join("apps")).unwrap();
    git(root, &["mv", "lib", "apps/lib"]);
    commit(root, "move the project");
    let lib = root.join("apps/lib");
    run(&lib, &["squash", "--write"])
        .success()
        .stdout(predicates::str::contains("Nothing to squash"));
    assert!(read(&lib, "docs/decisions/lib.md").contains("~~Lib law goes.~~"));
    run(&lib, &["compress", &old, "--write"]).success();
    assert!(!read(&lib, "docs/decisions/lib.md").contains("Lib law goes."));
}

/// m2gcm2ckr.c, n4fbh9vd4.j, n4fbh9vd4.k: a `git mv` of a nested project not yet committed reads
/// as the move it stages: `squash` keeps what the project published struck and `diff` pairs its
/// laws, and a range whose end holds the moved project reads it from a checkout of that end.
#[test]
fn an_uncommitted_move_of_a_nested_project_reads_as_a_move() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +keep Lib law holds.**\n\n**§ +old Lib law goes.**\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +keep\n    go();\n}\n\nfn m() {\n    // § +old\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    let note = read(root, "lib/docs/decisions/lib.md");
    let keep = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    let old = note.split("id=\"").nth(2).unwrap()[..9].to_string();
    write(
        root,
        "lib/docs/decisions/lib.md",
        &note.replace("Lib law goes.", "~~Lib law goes.~~"),
    );
    run(&root.join("lib"), &["accept", &old, "--write"]).success();
    commit(root, "strike on main");
    git(root, &["checkout", "-q", "-b", "moved"]);
    fs::create_dir_all(root.join("apps")).unwrap();
    git(root, &["mv", "lib", "apps/lib"]);
    let lib = root.join("apps/lib");
    run(&lib, &["squash", "--write"])
        .success()
        .stdout(predicates::str::contains("Nothing to squash"));
    assert!(read(&lib, "docs/decisions/lib.md").contains("~~Lib law goes.~~"));
    write(
        &lib,
        "src/l.rs",
        &read(&lib, "src/l.rs").replace("fn go() {}", "fn go() { let _ = 1; }"),
    );
    run(&lib, &["accept", &keep, "--write"]).success();
    let out = stdout(&run(root, &["diff", "main", "--all", "--md"]).success());
    assert!(out.contains(&format!("§ apps/lib:{keep}")), "{out}");
    for gone in ["deleted", &format!("§ lib:{keep}")] {
        assert!(!out.contains(gone), "{gone}: {out}");
    }
    commit(root, "move the project");
    git(root, &["checkout", "-q", "main"]);
    let out = stdout(&run(root, &["diff", "main..moved", "--all", "--md"]).success());
    assert!(out.contains(&format!("§ apps/lib:{keep}")), "{out}");
}

/// A recursive checkout of a branch that turned pinned code into a submodule reads that code
/// as an external project, which no run checks: a comparing check names each pin `main` held there.
#[test]
fn a_published_pin_whose_file_moved_behind_a_nested_repository_is_named_by_a_comparing_check() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(
        root,
        "bin/main.rs",
        &format!("pub fn wait() -> u8 {{\n    // § {id}.a\n    30\n}}\n\npub fn hold() -> bool {{\n    // § {id}.b\n    true\n}}\n"),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "carriers outside src");
    git(root, &["checkout", "-q", "-b", "feat"]);
    git(root, &["rm", "-q", "-r", "--cached", "src"]);
    git(
        &root.join("src"),
        &["init", "-q", "-b", "main", "--template="],
    );
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", "pub fn run() {\n    stop();\n}\n");
    commit(&root.join("src"), "external");
    commit(root, "src as a nested repository");
    run(root, &["check", "--all"]).success();
    let named = || {
        run(root, &["check", "--all", "--base", "main"])
            .success()
            .stdout(predicates::str::contains(format!(
                "src/lib.rs: § {id}.a was pinned @"
            )))
            .stdout(predicates::str::contains(format!(
                "src/lib.rs: § {id}.b was pinned @"
            )));
    };
    named();
    // The same pins behind the nested repository are not the project's either.
    write(root, "src/lib.rs", &lib);
    named();
}

#[test]
fn a_comparing_check_from_the_root_reads_and_names_a_change_in_a_nested_project() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n\n- (a) Lib clause.\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +lib.a\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    git(root, &["checkout", "-q", "-b", "feat"]);
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains("Nested project").not());
    let lib = read(root, "lib/src/l.rs");
    write(root, "lib/src/l.rs", &lib.replace("go();", "go(2);"));
    let id = law_of(root, "lib/docs/decisions/lib.md");
    run(
        &root.join("lib"),
        &["accept", &format!("{id}.a"), "--write"],
    )
    .success();
    commit(root, "accept in the nested project");
    for args in [
        &["check", "--base", "main"][..],
        &["check", "--all", "--base", "main"],
    ] {
        run(root, args)
            .success()
            .stdout(predicates::str::contains("Nested project").not())
            .stdout(predicates::str::contains("[lib] src/l.rs:"))
            .stdout(predicates::str::contains("it was re-pinned."))
            .stdout(predicates::str::contains("1 change(s) named."));
    }
}

#[test]
fn a_comparing_check_names_an_accept_beside_a_pin_of_the_same_digest() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n",
            &format!("pub fn extra() {{\n    // § {id}.a\n"),
        ),
    );
    run(root, &["fix", "--write"]).success();
    let lib = read(root, "src/lib.rs");
    let pins: Vec<&str> = lib
        .lines()
        .filter(|l| l.contains(&format!("§ {id}.a@")))
        .collect();
    assert_eq!(pins.len(), 2, "{lib}");
    assert_eq!(pins[0], pins[1], "{lib}");
    commit(root, "two pins of one digest");
    let at = lib.rfind("retry();").unwrap();
    write(
        root,
        "src/lib.rs",
        &format!("{}retry(2);{}", &lib[..at], &lib[at + "retry();".len()..]),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id}.a carries @")));
}

#[test]
fn a_comparing_check_passes_unnamed_the_pins_diff_folds_as_a_scheme_remint() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    let digest = |letter: &str| {
        let pin = format!("§ {id}.{letter}@");
        let at = lib.find(&pin).unwrap() + pin.len();
        lib[at..at + 5].to_string()
    };
    let old = lib
        .replace(&digest("a"), "aaaaa")
        .replace(&digest("b"), "bbbbb");
    write(root, "src/lib.rs", &old);
    common::record_scheme(root, "1");
    commit(root, "old scheme");
    write(root, "src/lib.rs", &lib);
    common::record_scheme(root, &common::binary_scheme());
    run(root, &["check"]).success();
    assert_eq!(json(root, &["diff", "--json"])["pinned"], 2);
    run(root, &["check", "--base", "main"]).success();
    write(
        root,
        "src/lib.rs",
        &lib.replacen("retry();", "retry(1);", 1),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id}.a carries @")));
}

#[test]
fn a_comparing_check_names_a_new_pin_nested_in_a_published_pin_of_another_address() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n- (c) Bill each retry.\n"),
    );
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replacen(
            "    retry();\n",
            &format!("    retry();\n    {{\n        // § {id}.c\n        bill();\n    }}\n"),
            1,
        ),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {id}.c is a new pin inside the span of § {id}.a"
        )));
}

/// A note and code pinned from it, fixed and committed on `main`, with the id of its first law.
fn pinned(note: &str, code: &str) -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "docs/decisions/r.md", note);
    write(root, "src/lib.rs", code);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let note = read(root, "docs/decisions/r.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

#[test]
fn the_packet_lists_a_kept_place_of_a_kept_text_with_no_patch() {
    let (dir, id) = pinned(
        "**§ +lim A limit holds for every payment.**\n",
        "pub fn pay(amount: u32) -> bool {\n    // § +lim\n    amount <= 500\n}\n",
    );
    let root = dir.path();
    write(
        root,
        "src/cash.rs",
        &read(root, "src/lib.rs").replace("pay(", "cash("),
    );
    commit(root, "a second place");
    write(
        root,
        "src/lib.rs",
        &read(root, "src/lib.rs").replace("<= 500", "<= 400"),
    );
    run(root, &["accept", &id, "--write"]).success();
    let packet = String::from_utf8(
        run(root, &["diff", "--md", "main"])
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .unwrap();
    assert!(
        packet.contains(&format!("`src/cash.rs:2`: span of {id}, unchanged.")),
        "{packet}"
    );
    assert!(!packet.contains("+++ b/src/cash.rs"), "{packet}");
    assert!(packet.contains("+    amount <= 400"), "{packet}");
}

#[test]
fn text_attached_under_a_head_shows_beside_it_and_drifts_its_law_pin() {
    let (dir, id) = pinned(
        "**§ +lim A limit holds for every payment.**\nAmounts are counted in euros.\n\n- (a) The first clause holds.\n",
        "pub fn pay(amount: u32) -> bool {\n    // § +lim\n    let cap = 500;\n    {\n        // § +lim.a\n        amount <= cap\n    }\n}\n",
    );
    let root = dir.path();
    let note = read(root, "docs/decisions/r.md");
    write(
        root,
        "docs/decisions/r.md",
        &note.replace("in euros", "in cents"),
    );
    run(root, &["check"]).failure();
    let diff = json(root, &["diff", "--json"]);
    let changes = group(&diff, "laws");
    let amended = changes
        .iter()
        .find(|c| c["kind"] == "amended")
        .unwrap_or_else(|| panic!("{diff}"));
    assert!(
        amended["new"]
            .as_str()
            .unwrap()
            .contains("counted in cents"),
        "{diff}"
    );
    let clause = format!("{id}.a");
    assert_eq!(
        addresses(&changes, "drift"),
        vec![id.clone(), clause.clone()],
        "{diff}"
    );
    run(root, &["accept", &clause, "--write"]).success();
    run(root, &["accept", &id, "--write"]).success();
    commit(root, "cents");
    let diff = json(root, &["diff", "main~1", "--json"]);
    let accepted = group(&diff, "accepted");
    assert_eq!(addresses(&accepted, "accepted"), vec![id, clause], "{diff}");
}

#[test]
fn a_table_header_binds_every_row_clause_and_shows_in_diff() {
    let (dir, id) = pinned(
        "**§ +lim A limit holds for every payment.**\n\n| Case | Limit |\n| --- | --- |\n| (a) Card | 500 |\n| (b) Cash | 100 |\n",
        "pub fn pay(amount: u32) -> bool {\n    // § +lim.a\n    amount <= 500\n}\n\npub fn cash(amount: u32) -> bool {\n    // § +lim.b\n    amount <= 100\n}\n",
    );
    let root = dir.path();
    let note = read(root, "docs/decisions/r.md");
    write(
        root,
        "docs/decisions/r.md",
        &note.replace("| Case | Limit |", "| Case | Minimum |"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id}.a changed since its pin"
        )))
        .stdout(predicate::str::contains(format!(
            "§ {id}.b changed since its pin"
        )));
    let diff = json(root, &["diff", "--json"]);
    let changes = group(&diff, "laws");
    let clause = changes
        .iter()
        .find(|c| c["kind"] == "clause" && c["address"] == format!("{id}.a"))
        .unwrap_or_else(|| panic!("{diff}"));
    assert!(
        clause["new"]
            .as_str()
            .unwrap()
            .contains("| Case | Minimum |"),
        "{diff}"
    );
    assert_eq!(
        addresses(&changes, "drift"),
        vec![format!("{id}.a"), format!("{id}.b")],
        "{diff}"
    );
}

#[test]
fn a_drifted_boundary_lists_in_json_the_laws_of_its_callers() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/r.md",
        "**§ +k Rule k holds.**\n\n- (a) K one.\n\n**§ +l Rule l holds.**\n\n- (a) L one.\n",
    );
    write(
        root,
        "src/lib.rs",
        "fn helper() {\n    // § +l.a\n    compute();\n}\n\nfn run() -> u8 {\n    // § +k.a\n    helper();\n    1\n}\n\nfn compute() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    commit(root, "init");
    let note = read(root, "docs/decisions/r.md");
    let k = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace("compute();", "compute(2);"),
    );
    let diff = json(root, &["diff", "--json"]);
    let drift = group(&diff, "laws")
        .into_iter()
        .find(|c| c["kind"] == "drift")
        .unwrap_or_else(|| panic!("{diff}"));
    assert_eq!(
        drift["callers"],
        serde_json::json!([format!("§ {k}.a (src/lib.rs:7)")]),
        "{diff}"
    );
}

#[test]
fn a_comparing_check_names_a_pin_repinned_after_its_clause_was_edited_in_place() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Retry for 30s.", "Retry for 60s."),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id}.a carries @")))
        .stdout(predicates::str::contains(format!("§ {id}.b")).not());
    let diff = json(root, &["diff", "--json"]);
    assert!(diff.get("remint").is_none(), "{diff}");
    let accepted = group(&diff, "accepted");
    assert_eq!(
        addresses(&accepted, "accepted"),
        vec![format!("{id}.a")],
        "{diff}"
    );
    assert_eq!(
        addresses(&accepted, "clause"),
        vec![format!("{id}.a")],
        "{diff}"
    );
}

/// A tree with one law `fee` pinned in the body of `fee.py`, committed on `main`, and a
/// branch `feat` checked out.
fn fee_tree() -> (tempfile::TempDir, String) {
    fee_tree_with("def fee(amount, cap=10):\n    # § +fee\n    return min(amount, cap)\n")
}

fn fee_tree_with(source: &str) -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +fee The fee is capped.**\n",
    );
    write(root, "fee.py", source);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    git(root, &["checkout", "-q", "-b", "feat"]);
    let id = law_of(root, "docs/decisions/n.md");
    (dir, id)
}

fn law_of(root: &Path, rel: &str) -> String {
    read(root, rel).split("id=\"").nth(1).unwrap()[..9].to_string()
}

#[test]
fn a_prefix_keeps_significant_whitespace_before_and_after_accept() {
    let (dir, id) = fee_tree_with(
        "def fee(vip):\n    price = 100\n    if vip:\n        price -= 10\n        price -= 20\n    # § one +fee\n    return price\n",
    );
    let root = dir.path();
    let original = read(root, "fee.py");
    write(root, "fee.py", &original.replace("price =", "price  ="));
    run(root, &["check"]).success();
    assert_eq!(json(root, &["diff"])["laws"], serde_json::json!([]));
    write(
        root,
        "fee.py",
        &original.replace("        price -= 20", "    price -= 20"),
    );
    run(root, &["check"]).failure();
    let review = || {
        run(root, &["diff", "--law", &id, "--md"])
            .success()
            .stdout(predicates::str::contains(
                "-        price -= 20\n+    price -= 20",
            ));
        let out = json(root, &["diff", "--law", &id]);
        let prefix = &out["laws"][0]["sentence"]["locations"][0]["reads"][0];
        assert_eq!(prefix["read"], "prefix", "{out}");
        for (side, line) in [("old", "        price -= 20"), ("new", "    price -= 20")] {
            assert!(prefix[side].as_str().unwrap().lines().any(|l| l == line));
        }
    };
    review();
    run(root, &["accept", &id, "--write"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(
            "the code before the span in its function, which changed",
        ));
    review();
}

#[test]
fn a_prefix_keeps_spaces_and_empty_lines_in_a_string() {
    let (dir, id) = fee_tree_with(
        "def fee(label):\n    name = label.split(\" \")[0]\n    note = \"\"\"first\nsecond\"\"\"\n    # § one +fee\n    return name + note\n",
    );
    let root = dir.path();
    let original = read(root, "fee.py");
    for (before, after, added) in [
        (
            "split(\" \")",
            "split(\"  \")",
            "+    name = label.split(\"  \")[0]\n",
        ),
        ("first\nsecond", "first\n\nsecond", "\n+\n"),
    ] {
        write(root, "fee.py", &original.replace(before, after));
        run(root, &["check"]).failure();
        run(root, &["diff", "--law", &id, "--md"])
            .success()
            .stdout(predicates::str::contains(added));
    }
}

#[test]
fn an_accepted_signature_change_is_an_accept_and_never_a_remint() {
    let (dir, id) = fee_tree();
    let root = dir.path();
    write(
        root,
        "fee.py",
        &read(root, "fee.py").replace("cap=10", "cap=1000"),
    );
    run(root, &["check"]).failure();
    run(root, &["accept", &id, "--write"]).success();
    commit(root, "raise the cap");
    let diff = json(root, &["diff", "--json", "main"]);
    assert!(diff.get("remint").is_none(), "{diff}");
    let accepted = group(&diff, "accepted");
    assert_eq!(addresses(&accepted, "accepted"), vec![id.clone()], "{diff}");
    let why = accepted.iter().find(|c| c["kind"] == "accepted").unwrap()["why"].clone();
    assert!(
        why.as_str()
            .unwrap()
            .contains("the code before the span in its function, which changed"),
        "{diff}"
    );
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id} carries @")));
}

#[test]
fn a_comparing_check_pairs_the_pins_of_an_address_file_by_file() {
    let (dir, id) = fee_tree();
    let root = dir.path();
    let published = read(root, "fee.py");
    write(
        root,
        "fee.py",
        &published.replace("min(amount, cap)", "amount"),
    );
    run(root, &["accept", &id, "--write"]).success();
    write(root, "copy.py", &published);
    run(root, &["check"]).success();
    commit(root, "accept, and the old body in a new file");
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "fee.py:2: § {id} carries @"
        )));
}

#[test]
fn a_comparing_check_names_a_repinned_nested_clause_pin_once() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +x The value is checked.**\n\n- (a) Outer.\n\n- (b) Inner.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn run(a: i32) {\n    // § +x.a\n    go();\n    {\n        // § +x.b\n        inner(a);\n    }\n}\n\nfn go() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let id = law_of(root, "docs/decisions/n.md");
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("inner(a)", "inner(a + 1)"));
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    run(root, &["check"]).success();
    let out = run(root, &["check", "--base", "main"]).success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert_eq!(stdout.matches(&format!("§ {id}.b ")).count(), 1, "{stdout}");
    assert!(stdout.contains(&format!("§ {id}.b carries @")), "{stdout}");
}

#[test]
fn a_law_deleted_beside_a_nested_project_of_the_same_id_shows_and_a_comparing_check_names_it() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let note = "# N\n\n**§ +x The value is checked.**\n";
    write(root, "docs/decisions/n.md", note);
    write(root, "sub/docs/decisions/n.md", note);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    let block = read(root, "AGENTS.md");
    write(root, "sub/AGENTS.md", &block);
    let code = "pub fn n() -> u8 {\n    // § +x\n    1\n}\n";
    write(root, "src/n.rs", code);
    write(root, "sub/src/n.rs", code);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    commit(root, "init");
    let id = law_of(root, "docs/decisions/n.md");
    assert_eq!(law_of(root, "sub/docs/decisions/n.md"), id);
    git(root, &["checkout", "-q", "-b", "feat"]);
    fs::remove_file(root.join("docs/decisions/n.md")).unwrap();
    fs::remove_file(root.join("src/n.rs")).unwrap();
    write(
        root,
        "sub/docs/decisions/n.md",
        &format!(
            "{}\n## More\n\nProse.\n",
            read(root, "sub/docs/decisions/n.md")
        ),
    );
    commit(root, "delete the root law");
    run(root, &["check", "--all"]).success();
    let diff = json(root, &["diff", "--json", "main"]);
    assert_eq!(
        addresses(&group(&diff, "deleted"), "deleted"),
        vec![id.clone()],
        "{diff}"
    );
    run(root, &["check", "--all", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "[.] docs/decisions/n.md:3: § {id} was published at"
        )));
}

#[test]
fn diff_reads_the_notes_of_each_side_from_its_own_decisions_list() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    let block =
        read(root, "AGENTS.md").replace("<silcrow ", "<silcrow notes=\"decisions/**/*.md\" ");
    write(root, "AGENTS.md", &block);
    run(root, &["install", "--write"]).success();
    write(
        root,
        "decisions/n.md",
        "# N\n\n**§ +x The value is checked.**\n\n- (a) First.\n",
    );
    let code = "pub fn first() -> u8 {\n    // § +x.a\n    1\n}\n";
    write(root, "src/n.rs", code);
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let id = law_of(root, "decisions/n.md");
    git(root, &["checkout", "-q", "-b", "feat"]);
    let note = read(root, "decisions/n.md").replace("First.", "First edited.");
    write(
        root,
        "decisions/n.md",
        &format!("{note}\n**§ +y Another law holds.**\n"),
    );
    write(
        root,
        "src/n.rs",
        &format!(
            "{}\npub fn other() -> u8 {{\n    // § +y\n    2\n}}\n",
            read(root, "src/n.rs")
        ),
    );
    run(root, &["fix", "--write"]).success();
    let diff = json(root, &["diff", "--json", "main"]);
    assert_eq!(
        addresses(&group(&diff, "laws"), "clause"),
        vec![format!("{id}.a")],
        "{diff}"
    );
    assert_eq!(
        addresses(&group(&diff, "declared"), "declared").len(),
        1,
        "{diff}"
    );
    commit(root, "edit");
    fs::create_dir_all(root.join("other")).unwrap();
    fs::rename(root.join("decisions"), root.join("other/decisions")).unwrap();
    write(
        root,
        "AGENTS.md",
        &block.replace(
            "notes=\"decisions/**/*.md\"",
            "notes=\"other/decisions/**/*.md\"",
        ),
    );
    run(root, &["install", "--write"]).success();
    let diff = json(root, &["diff", "--json", "HEAD"]);
    let moved = addresses(&group(&diff, "laws"), "moved");
    assert!(moved.len() == 2 && moved.contains(&id), "{diff}");
}

#[test]
fn a_range_is_held_to_the_graph_of_its_right_end_and_not_the_worktree() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feat"]);
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Never fail closed.", "Never fail closed, ever."),
    );
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    commit(root, "amend");
    write(
        root,
        "src/broken.rs",
        "fn b() {\n    // § +unminted\n    go();\n}\n",
    );
    run(root, &["diff", "--json", "main"])
        .success()
        .stderr(predicates::str::contains("the graph is broken"))
        .stderr(predicates::str::contains("+unminted"));
    let diff = json(root, &["diff", "--json", "main..feat"]);
    assert_eq!(
        addresses(&group(&diff, "accepted"), "clause"),
        vec![format!("{id}.b")],
        "{diff}"
    );
}

#[test]
fn a_newly_followed_function_that_already_stood_there_is_context_even_when_shared() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let path = "src/lib.rs";
    let helper = "fn report() {\n    record(42);\n}";
    let base = format!("{}\n{helper}\n", read(root, path));
    write(root, path, &base);
    commit(root, "existing helper");
    for callers in [1, 2] {
        let changed = base.replacen("retry();", "retry();\n    report();", callers);
        write(root, path, &changed);
        let line = changed.lines().position(|s| s == "fn report() {").unwrap() + 1;
        let packet = stdout(&run(root, &["diff", "--md"]).success());
        let why = "newly followed, unchanged (3 lines)";
        assert_eq!(packet.matches(why).count(), 1, "{packet}");
        let summary = format!("<details><summary><code>{path}:{line} · report</code> · {why}");
        assert!(packet.contains(&summary), "{packet}");
        assert!(packet.contains("+    report();"), "{packet}");
        assert!(
            packet.contains("\n fn report() {\n     record(42);\n }\n"),
            "{packet}"
        );
        assert!(!packet.contains("+fn report()"), "{packet}");
        let plain = stdout(&run(root, &["diff"]).success());
        assert_eq!(plain.matches(why).count(), 1, "{plain}");
        assert!(!plain.contains("record(42)"), "{plain}");
        let diff = json(root, &["diff"]);
        let body = if callers == 1 {
            &diff["laws"][0]["clauses"][0]["locations"][0]["callees"][0]
        } else {
            assert_eq!(
                packet.matches("shared cause 1 above").count(),
                2,
                "{packet}"
            );
            &diff["shared"][0]
        };
        assert!(body["old"].is_null(), "{diff}");
        assert_eq!(body["new"], helper, "{diff}");
        assert_eq!(body["why"], why, "{diff}");
    }
}

#[test]
fn a_newly_followed_function_shows_in_full_when_new_edited_or_ambiguous() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let path = "src/lib.rs";
    let lib = read(root, path);
    let old = "fn report() {\n    record(42);\n}\n";
    for (before, after) in [
        (String::new(), old.to_string()),
        (old.replace("42", "41"), old.to_string()),
        (format!("#[inline]\n{old}"), old.to_string()),
        (
            format!("{old}struct X;\nimpl X {{ {old} }}\n"),
            old.to_string(),
        ),
    ] {
        write(root, path, &format!("{lib}{before}"));
        git(root, &["add", "."]);
        git(
            root,
            &["commit", "--allow-empty", "--no-verify", "-m", "base"],
        );
        let changed = lib.replacen("retry();", "retry();\n    report();", 1);
        write(root, path, &format!("{changed}{after}"));
        let packet = stdout(&run(root, &["diff", "HEAD", "--md"]).success());
        assert!(!packet.contains("newly followed, unchanged"), "{packet}");
        assert!(
            packet.contains("+fn report() {\n+    record(42);"),
            "{packet}"
        );
    }
}

#[test]
fn a_newly_followed_method_keeps_a_changed_decorator_in_view() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let path = "src/log.ts";
    let src = format!(
        "class A {{\n  run() {{\n    // § {id}.a\n    retry();\n  }}\n  @memo(10)\n  report() {{\n    record(42);\n  }}\n}}\n"
    );
    write(root, path, &src);
    run(root, &["fix", "--write"]).success();
    commit(root, "method with decorator");
    let added = read(root, path).replace("retry();", "retry();\n    this.report();");
    write(root, path, &added);
    let packet = stdout(&run(root, &["diff", "--md"]).success());
    assert!(packet.contains("newly followed, unchanged"), "{packet}");
    write(root, path, &added.replace("@memo(10)", "@memo(20)"));
    let packet = stdout(&run(root, &["diff", "--md", "--law", &format!("{id}.a")]).success());
    assert!(!packet.contains("newly followed, unchanged"), "{packet}");
    assert!(packet.contains("+@memo(20)\n+  report() {"), "{packet}");

    // The call still resolves to A, even when looking up the method by name alone is ambiguous.
    let second = "class B { report() {} }\n";
    write(root, path, &format!("{src}{second}"));
    run(root, &["fix", "--write"]).success();
    commit(root, "same name on another class");
    write(
        root,
        path,
        &format!("{}{second}", added.replace("@memo(10)", "@memo(20)")),
    );
    let packet =
        stdout(&run(root, &["diff", "HEAD", "--md", "--law", &format!("{id}.a")]).success());
    assert!(!packet.contains("newly followed, unchanged"), "{packet}");
    assert!(packet.contains("+@memo(20)\n+  report() {"), "{packet}");
}

#[test]
fn a_callee_split_into_two_homonyms_is_no_longer_followed() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +x The value is checked.**\n",
    );
    write(
        root,
        "src/main.rs",
        "mod b;\nfn run(a: i32) -> i32 {\n    // § +x\n    helper(a) * 2\n}\nfn helper(a: i32) -> i32 {\n    a + 1\n}\n",
    );
    write(root, "src/b.rs", "pub fn other() {}\n");
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    commit(root, "init");
    let main = read(root, "src/main.rs")
        .replace("mod b;\n", "mod b;\nmod c;\n")
        .replace("fn helper(a: i32) -> i32 {\n    a + 1\n}\n", "");
    write(root, "src/main.rs", &main);
    write(
        root,
        "src/b.rs",
        "pub fn other() {}\npub fn helper(a: i32) -> i32 {\n    a\n}\n",
    );
    write(
        root,
        "src/c.rs",
        "pub fn helper(a: i32) -> i32 {\n    a + 1\n}\n",
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(
            "the followed callee `helper` in src/main.rs reads otherwise since the last commit",
        ));
    let diff = json(root, &["diff", "--json"]);
    let drift = group(&diff, "laws")
        .into_iter()
        .find(|c| c["kind"] == "drift")
        .unwrap_or_else(|| panic!("{diff}"));
    let gone: Vec<&str> = drift["callees"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["name"] == "helper" && c["new"].is_null())
        .map(|c| c["why"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(gone.len(), 1, "{diff}");
    assert!(gone[0].contains("src/b.rs, src/c.rs"), "{diff}");
    assert!(gone[0].contains("more than one candidate"), "{diff}");
}

#[test]
fn the_declarations_of_one_constant_show_each_on_its_line() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +x The value is checked.**\n",
    );
    write(
        root,
        "src/a.py",
        "LIM = 1\nLIM += 5\n\n\ndef run(a):\n    # § +x\n    return a <= LIM\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    commit(root, "init");
    let src = read(root, "src/a.py").replace("LIM += 5", "LIM += 6");
    write(root, "src/a.py", &src);
    let diff = json(root, &["diff", "--json"]);
    let drift = group(&diff, "laws")
        .into_iter()
        .find(|c| c["kind"] == "drift")
        .unwrap_or_else(|| panic!("{diff}"));
    let new = drift["callees"][0]["new"].as_str().unwrap_or_default();
    assert_eq!(new, "1: LIM = 1\n2: LIM += 6", "{diff}");
}

#[test]
fn a_callee_moved_to_another_file_pairs_by_name() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +x The value is checked.**\n",
    );
    write(
        root,
        "src/main.rs",
        "fn run(a: i32) -> i32 {\n    // § +x\n    helper(a)\n}\nfn helper(a: i32) -> i32 {\n    a + 1\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    commit(root, "init");
    let main = read(root, "src/main.rs")
        .replace("fn run", "mod c;\nuse c::helper;\nfn run")
        .replace("fn helper(a: i32) -> i32 {\n    a + 1\n}\n", "");
    write(root, "src/main.rs", &main);
    write(
        root,
        "src/c.rs",
        "pub fn helper(a: i32) -> i32 {\n    a + 2\n}\n",
    );
    let diff = json(root, &["diff", "--json"]);
    let drift = group(&diff, "laws")
        .into_iter()
        .find(|c| c["kind"] == "drift")
        .unwrap_or_else(|| panic!("{diff}"));
    let callees = drift["callees"].as_array().cloned().unwrap_or_default();
    assert_eq!(callees.len(), 1, "{diff}");
    assert!(callees[0]["why"].is_null(), "{diff}");
    assert!(
        callees[0]["path"]
            .as_str()
            .unwrap_or_default()
            .ends_with("c.rs"),
        "{diff}"
    );
}

#[test]
fn a_nested_project_diff_prints_its_paths_from_the_workspace_root() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n\n- (a) Lib clause.\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +lib.a\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    let lib = read(root, "lib/src/l.rs");
    write(root, "lib/src/l.rs", &lib.replace("go();", "go(2);"));
    let diff = json(&root.join("lib"), &["diff", "--json", "HEAD"]);
    let drift = group(&diff, "laws")
        .into_iter()
        .find(|c| c["kind"] == "drift")
        .unwrap_or_else(|| panic!("{diff}"));
    assert_eq!(drift["path"], "lib/src/l.rs", "{diff}");
}

/// `closed_tree` with a nested project `lib` holding law `lib`, clause (a) pinned in
/// `lib/src/l.rs`, committed. Returns the id of `lib`.
fn nested_lib(root: &Path) -> String {
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n\n- (a) Lib clause.\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "fn l() {\n    // § +lib.a\n    go();\n}\n\nfn go() {}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    commit(root, "nested project");
    law_of(root, "lib/docs/decisions/lib.md")
}

/// A shared cause in a nested project names `accept` of exactly its readers with `-C` of their
/// project, run from the workspace root, and that command re-pins them.
#[test]
fn a_shared_cause_in_a_nested_project_names_its_readers_with_their_project() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let block = read(root, "AGENTS.md");
    write(root, "lib/AGENTS.md", &block);
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n\n- (a) One.\n\n- (b) Two.\n",
    );
    write(
        root,
        "lib/src/l.rs",
        "pub fn one() -> u32 {\n    // § +lib.a\n    go() + 1\n}\n\npub fn two() -> u32 {\n    // § +lib.b\n    go() + 2\n}\n\nfn go() -> u32 {\n    1\n}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    run(root, &["check", "--all"]).success();
    commit(root, "nested project");
    let lib = law_of(root, "lib/docs/decisions/lib.md");
    let code = read(root, "lib/src/l.rs");
    write(root, "lib/src/l.rs", &code.replace("    1\n}", "    3\n}"));
    let diff = json(root, &["diff", "--json", "--all", "HEAD"]);
    let shared = diff["shared"].as_array().unwrap();
    assert_eq!(shared.len(), 1, "{diff}");
    assert_eq!(
        shared[0]["accept"],
        serde_json::json!([format!("silcrow accept lib:{lib}.a lib:{lib}.b")]),
        "{diff}"
    );
    run(
        root,
        &[
            "-C",
            "lib",
            "accept",
            &format!("{lib}.a"),
            &format!("{lib}.b"),
            "--write",
        ],
    )
    .success();
    run(root, &["check", "--all"]).success();
}

#[test]
fn diff_all_reads_every_project_from_the_root_with_qualified_ids() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = nested_lib(root);
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Never fail closed.", "Never fail closed, ever."),
    );
    let code = read(root, "lib/src/l.rs");
    write(root, "lib/src/l.rs", &code.replace("go();", "go(2);"));
    let diff = json(root, &["diff", "--json", "--all", "HEAD"]);
    let laws = group(&diff, "laws");
    assert_eq!(
        addresses(&laws, "clause"),
        vec![format!("{id}.b")],
        "{diff}"
    );
    assert_eq!(
        addresses(&laws, "drift"),
        vec![format!("{id}.b"), format!("lib:{lib}.a")],
        "the pin of the edited clause drifts too: {diff}"
    );
    let drift = laws
        .iter()
        .find(|c| c["kind"] == "drift" && c["address"] == format!("lib:{lib}.a"))
        .unwrap_or_else(|| panic!("{diff}"));
    assert_eq!(drift["path"], "lib/src/l.rs", "{diff}");
    let ids: Vec<&str> = diff["laws"]
        .as_array()
        .unwrap()
        .iter()
        .map(|law| law["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&format!("lib:{lib}").as_str()), "{diff}");
}

#[test]
fn diff_at_a_root_names_the_nested_projects_it_does_not_read() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let lib = nested_lib(root);
    let code = read(root, "lib/src/l.rs");
    write(root, "lib/src/l.rs", &code.replace("go();", "go(2);"));
    let out = run(root, &["diff", "--json", "HEAD"]).success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
    assert!(!stdout.contains(&lib), "{stdout}");
    assert!(
        stderr.contains("`lib`") && stderr.contains("silcrow diff --all"),
        "{stderr}"
    );
    let out = run(root, &["diff", "--json", "--all", "HEAD"]).success();
    assert!(out.get_output().stderr.is_empty());
}

fn stdout(out: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&out.get_output().stdout).to_string()
}

fn rev(root: &Path, name: &str) -> String {
    let out = std::process::Command::new("git")
        .args(["rev-parse", name])
        .current_dir(root)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn a_branch_that_names_itself_the_default_branch_is_held_to_the_branch_it_left() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let fork = rev(root, "HEAD");
    git(root, &["checkout", "-q", "-b", "evil"]);
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replace("<silcrow ", "<silcrow default-branch=\"evil\" "),
    );
    commit(root, "publish to the branch itself");
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replacen("retry();", "retry(9);", 1),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    commit(root, "tweak");
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(
            "AGENTS.md: the Silcrow block writes `default-branch=\"evil\"`",
        ))
        .stdout(predicates::str::contains(format!("§ {id}.a carries @")));
    let diff = json(root, &["diff", "--json"]);
    assert_eq!(diff["base"], fork.as_str(), "{diff}");
    assert_eq!(
        diff["block"],
        serde_json::json!([{"path": "AGENTS.md", "attribute": "default-branch", "old": "main", "new": "evil"}]),
        "{diff}"
    );
    assert!(!group(&diff, "accepted").is_empty(), "{diff}");
    run(root, &["install", "--dry-run"]).stdout(predicates::str::contains(
        "names `evil` in `default-branch`, a change made at",
    ));
}

#[test]
fn a_change_of_default_branch_lands_only_where_the_branch_it_leaves_holds_it() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feat"]);
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replacen("retry();", "retry(9);", 1),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replace("<silcrow ", "<silcrow default-branch=\"feat\" "),
    );
    commit(root, "publish feat");
    let clone = tempdir().unwrap();
    git(
        clone.path(),
        &[
            "clone",
            "-q",
            "--single-branch",
            "--branch",
            "feat",
            "--no-local",
            &format!("file://{}", root.display()),
            "c",
        ],
    );
    let single = clone.path().join("c");
    // The advice names only what works without the default branch.
    run(&single, &["diff", "--json"])
        .failure()
        .stderr(predicates::str::contains(
            "the default branch `main` is neither a local branch nor `origin/main`",
        ))
        .stderr(predicates::str::contains("check --base").not());
    run(&single, &["diff", "HEAD"]).success();
    git(root, &["branch", "-D", "main"]);
    run(root, &["diff", "--json"])
        .failure()
        .stderr(predicates::str::contains(
            "`main` is neither a local branch",
        ));
    git(root, &["branch", "main", "feat"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["checkout", "-q", "feat"]);
    assert_eq!(json(root, &["diff", "--json"])["base"], rev(root, "HEAD"));
    git(root, &["branch", "-D", "main"]);
    run(root, &["diff", "--json"])
        .failure()
        .stderr(predicates::str::contains(
            "`main` is neither a local branch",
        ));
}

#[test]
fn a_comparing_check_names_a_published_law_reworded_with_no_pin_moved() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    write(
        root,
        "src/refunds.rs",
        "pub fn approves(by: u32, asked: u32) -> bool {\n    // § +limit.a\n    by != asked\n}\n\npub fn lasts() -> u32 {\n    // § +limit.b\n    24\n}\n",
    );
    write(
        root,
        "docs/decisions/refunds.md",
        "## Refunds\n\n**§ +limit A refund > 500 needs a second approval.**\n\n- (+) The requester is not the approver.\n\n- (+) An approval lasts a day.\n",
    );
    run(root, &["fix", "--write"]).success();
    commit(root, "refunds");
    let note = read(root, "docs/decisions/refunds.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    git(root, &["checkout", "-q", "-b", "feat"]);
    run(root, &["check", "--base", "main"]).success();
    write(
        root,
        "docs/decisions/refunds.md",
        &note
            .replace("refund > 500", "refund < 500")
            .replace("is not the approver", "is the approver"),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "docs/decisions/refunds.md:3: § {id} was published at"
        )))
        .stdout(predicates::str::contains(
            "its head reads otherwise, (a) reads otherwise: read the change in `silcrow diff`.",
        ))
        .stdout(predicates::str::contains("(b) reads otherwise").not());
}

/// A paragraph between a head and its clauses binds nothing and no pin hashes it, so it moves
/// no pin: `diff` still shows it under its law and a comparing check names it. A paragraph
/// after the last clause stays under no law.
#[test]
fn a_change_of_the_context_between_a_head_and_its_clauses_is_shown_and_named() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feat"]);
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "- (a) Retry for 30s.",
            "A workload of the billing team fails closed.\n\n- (a) Retry for 30s.",
        ),
    );
    run(root, &["check"]).success();
    commit(root, "context");
    let packet = stdout(&run(root, &["diff", "--md", "main"]).success());
    assert!(
        packet.contains(&format!("## § {id}: context changed")),
        "{packet}"
    );
    assert!(
        packet.contains("**A workload of the billing team fails closed.**"),
        "{packet}"
    );
    assert!(!packet.contains("Changes under no law"), "{packet}");
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {id} was published at"
        )))
        .stdout(predicates::str::contains(
            "its context, the prose between its head and its clauses, reads otherwise",
        ));
    git(root, &["checkout", "-q", "main"]);
    git(root, &["checkout", "-q", "-b", "after"]);
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\nA workload of the billing team fails closed.\n"),
    );
    commit(root, "after");
    let diff = json(root, &["diff", "main"]);
    assert_eq!(diff["laws"], serde_json::json!([]), "{diff}");
    assert_eq!(
        diff["ungoverned"][0]["path"], "docs/decisions/graph.md",
        "{diff}"
    );
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains("context").not());
}

/// A patch leaves out marker lines and shows the real code around them, and a pin whose marker
/// alone went shows its code as it stands, not as deleted.
#[test]
fn a_patch_shows_the_code_and_no_marker_and_a_lone_removed_marker_keeps_its_code() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    write(
        root,
        "docs/decisions/pay.md",
        "## Pay\n\n**§ +cap A payment over the cap is refused.**\n\n- (+) A refused payment is logged.\n",
    );
    write(
        root,
        "src/pay.rs",
        "pub fn pay(amount: u32) -> bool {\n    // § +cap\n    if amount > 500 {\n        return false;\n    }\n    // § +cap.a\n    note(amount);\n    // § end +cap.a\n    true\n}\n\nfn note(_: u32) {}\n",
    );
    run(root, &["fix", "--write"]).success();
    commit(root, "pay");
    let pay = read(root, "src/pay.rs");
    let law = pay
        .lines()
        .find(|l| l.contains("§ ") && !l.contains('.') && !l.contains("end"))
        .unwrap()
        .to_string();
    write(
        root,
        "src/pay.rs",
        &pay.replace(&format!("{law}\n"), "")
            .replace("> 500", "> 600"),
    );
    let packet = stdout(&run(root, &["diff", "--md"]).success());
    assert!(!packet.contains("@DIGEST"), "{packet}");
    assert!(!packet.contains("-    //"), "{packet}");
    assert!(
        packet.contains("-    if amount > 500 {\n+    if amount > 600 {"),
        "{packet}"
    );
    write(root, "src/pay.rs", &pay.replace(&format!("{law}\n"), ""));
    let packet = stdout(&run(root, &["diff", "--md"]).success());
    assert!(packet.contains(": pin removed\n"), "{packet}");
    assert!(!packet.contains("pin updated"), "{packet}");
    assert!(
        packet.contains("removed. Only its marker went: the code it spanned stands unchanged."),
        "{packet}"
    );
    assert!(!packet.contains("-pub fn pay"), "{packet}");
    assert!(packet.contains(" pub fn pay"), "{packet}");
}

#[test]
fn a_revision_git_cannot_resolve_fails_with_git_s_message_and_the_arguments_diff_takes() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    for args in [
        &["diff", "nosuchref"][..],
        &["diff", "main", "nosuchref"],
        &["diff", "main...nosuchref"],
    ] {
        run(root, args)
            .failure()
            .stderr(predicates::str::contains("bad revision 'nosuchref'"))
            .stderr(predicates::str::contains(
                "`silcrow diff` takes revisions as `git diff` does",
            ));
    }
    run(root, &["diff", "HEAD^!"])
        .failure()
        .stderr(predicates::str::contains(
            "`HEAD^!`: Needed a single revision",
        ));
    run(root, &["diff", "--json", "main"]).success();
    run(root, &["diff", "--json", "main..HEAD"]).success();
}

#[test]
fn a_comparing_check_names_a_weakened_block_attribute() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replace("<silcrow ", "<silcrow code=\"src/**\" "),
    );
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(
            "the Silcrow block writes `code=\"src/**\"`, and",
        ));
    let diff = json(root, &["diff", "--json"]);
    assert_eq!(diff["block"][0]["attribute"], "code", "{diff}");
    assert_eq!(diff["block"][0]["old"], "**/*", "{diff}");
}

#[test]
fn a_local_default_branch_behind_origin_reads_the_origin_one_and_two_diverged_fail() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let old = rev(root, "HEAD");
    write(root, "README.md", "published since\n");
    commit(root, "published since");
    let newer = rev(root, "HEAD");
    git(root, &["update-ref", "refs/remotes/origin/main", &newer]);
    git(root, &["checkout", "-q", "-b", "feat"]);
    git(root, &["branch", "-f", "main", &old]);
    assert_eq!(json(root, &["diff", "--json"])["base"], newer.as_str());
    git(root, &["checkout", "-q", "main"]);
    write(root, "README.md", "local only\n");
    commit(root, "local only");
    git(root, &["checkout", "-q", "feat"]);
    run(root, &["diff", "--json"])
        .failure()
        .stderr(predicates::str::contains(
            "the default branch `main` and `origin/main` have diverged",
        ));
}

#[test]
fn a_comparing_check_fails_in_a_shallow_clone_and_names_the_full_fetch() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    write(root, "README.md", "second\n");
    commit(root, "second");
    let clone = tempdir().unwrap();
    git(
        clone.path(),
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            "--no-local",
            &format!("file://{}", root.display()),
            "c",
        ],
    );
    let shallow = clone.path().join("c");
    run(&shallow, &["check"]).success();
    run(&shallow, &["check", "--base", "HEAD"])
        .failure()
        .stderr(predicates::str::contains("this clone is shallow"))
        .stderr(predicates::str::contains("fetch-depth: 0"));
}

/// The age of a law and its counts come from its history, which a shallow clone cuts: `log`
/// and `diff` refuse it, a named base included, rather than report a wrong date.
#[test]
fn log_and_diff_fail_in_a_shallow_clone_and_name_the_full_fetch() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(root, "README.md", "second\n");
    commit(root, "second");
    let clone = tempdir().unwrap();
    git(
        clone.path(),
        &[
            "clone",
            "-q",
            "--depth",
            "1",
            "--no-local",
            &format!("file://{}", root.display()),
            "c",
        ],
    );
    let shallow = clone.path().join("c");
    for args in [
        vec!["log", id.as_str()],
        vec!["diff", "--json"],
        vec!["diff", "--json", "HEAD"],
        vec!["diff", "--json", "HEAD", "HEAD"],
    ] {
        run(&shallow, &args)
            .failure()
            .stderr(predicates::str::contains("this clone is shallow"))
            .stderr(predicates::str::contains("fetch-depth: 0"))
            .stderr(predicates::str::contains("git fetch --unshallow"));
    }
    run(root, &["log", &id]).success();
    run(root, &["diff", "--json", "HEAD"]).success();
}

#[test]
fn a_pin_red_on_the_published_branch_that_the_branch_repins_is_an_accept() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("retry();", "retry(9);"));
    commit(root, "drift merged without the hooks");
    git(root, &["checkout", "-q", "-b", "feat"]);
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    commit(root, "repin");
    let diff = json(root, &["diff", "--json"]);
    assert!(diff.get("remint").is_none(), "{diff}");
    let accepted = group(&diff, "accepted");
    assert_eq!(
        addresses(&accepted, "accepted"),
        vec![format!("{id}.a"), format!("{id}.b")],
        "{diff}"
    );
    assert!(
        accepted.iter().any(|c| c["why"]
            .as_str()
            .is_some_and(|w| w.contains("did not hold there"))),
        "{diff}"
    );
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {id}.a carries @")));
}

/// A law pinned in the first of two functions that read alike but for their names.
fn twin_tree() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/t.md",
        "# T\n\n**§ +twin A refund over five hundred needs approval.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn needs_approval(a: u32) -> bool {\n    // § +twin\n    a > 500\n}\n\npub fn needs_approval_legacy(a: u32) -> bool {\n    a > 500\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let id = law_of(root, "docs/decisions/t.md");
    (dir, id)
}

#[test]
fn a_nested_move_has_the_same_label_on_the_law_and_its_local_marker() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    write(root, "lib/AGENTS.md", &read(root, "AGENTS.md"));
    write(
        root,
        "lib/docs/decisions/m.md",
        "**§ +cap Prices have a cap.**\n",
    );
    let path = "lib/src/pay.rs";
    write(
        root,
        path,
        "fn now() {\n    // § +cap\n    cap(5);\n}\nfn then() {\n    cap(5);\n}\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested");
    let before = read(root, path);
    let marker = before.lines().nth(1).unwrap();
    let after = before
        .replacen(&format!("{marker}\n    cap(5)"), "    cap(6)", 1)
        .replace("fn then() {\n", &format!("fn then() {{\n{marker}\n"));
    write(root, path, &after);
    let packet = stdout(&run(root, &["diff", "--all", "--md"]).success());
    assert!(packet.contains(": pin moved\n"), "{packet}");
    assert!(packet.contains(", pin moved."), "{packet}");
    assert!(!packet.contains("pin updated"), "{packet}");
}

#[test]
fn repinning_one_address_of_a_statement_leaves_the_other_in_place() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let path = "src/joint.rs";
    write(
        root,
        path,
        &format!("fn joint() {{\n    // § one {id}.a, {id}.b\n    go(1);\n}}\n"),
    );
    run(root, &["fix", "--write"]).success();
    commit(root, "shared statement");
    let note = "docs/decisions/graph.md";
    write(
        root,
        note,
        &read(root, note).replace("Never fail closed.", "Always fail open."),
    );
    write(root, path, &read(root, path).replace("go(1)", "go( 1 )"));
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    let packet = stdout(&run(root, &["diff", "--md"]).success());
    assert!(!packet.contains("pin moved"), "{packet}");
    assert!(
        packet.contains(&format!("### {id}.a: code changed")),
        "{packet}"
    );
    assert!(
        packet.contains(&format!("### {id}.b: pin updated")),
        "{packet}"
    );
}

#[test]
fn a_marker_moved_onto_a_twin_that_reads_alike_is_an_accept() {
    let (dir, id) = twin_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    let pin = lib.lines().nth(1).unwrap().to_string();
    let moved = lib
        .replacen(&format!("{pin}\n    a > 500"), "    a > 5000", 1)
        .replace(
            "_legacy(a: u32) -> bool {\n",
            &format!("_legacy(a: u32) -> bool {{\n{pin}\n"),
        );
    write(root, "src/lib.rs", &moved);
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "src/lib.rs:6: § {id} pins `needs_approval_legacy` now, and"
        )))
        .stdout(predicates::str::contains("pinned `needs_approval` with @"));
    let packet = stdout(&run(root, &["diff", "--md"]).success());
    assert!(
        packet.contains(&format!("## § {id}: pin moved\n")),
        "{packet}"
    );
    assert!(!packet.contains("pin updated"), "{packet}");
    let diff = json(root, &["diff", "--json"]);
    let accepted = group(&diff, "accepted");
    let change = accepted
        .iter()
        .find(|c| c["kind"] == "accepted")
        .unwrap_or_else(|| panic!("{diff}"));
    assert!(
        change["why"]
            .as_str()
            .unwrap()
            .contains("moved from `needs_approval`"),
        "{diff}"
    );
}

#[test]
fn a_marker_moved_to_another_held_file_names_its_file_and_leads_the_diff_with_spans() {
    let (dir, _) = twin_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    let pin = lib.lines().nth(1).unwrap().to_string();
    write(
        root,
        "src/legacy.rs",
        "pub fn needs_approval(a: u32) -> bool {\n    a > 500\n}\n",
    );
    commit(root, "legacy");
    write(
        root,
        "src/lib.rs",
        &lib.replacen(&format!("{pin}\n    a > 500"), "    a > 5000", 1),
    );
    write(
        root,
        "src/legacy.rs",
        &format!("pub fn needs_approval(a: u32) -> bool {{\n{pin}\n    a > 500\n}}\n"),
    );
    run(root, &["check"]).success();
    let out = run(root, &["check", "--base", "HEAD"]).success();
    let text = stdout(&out);
    assert!(
        text.contains("no marker of it in this file carries that pin now")
            && text.contains("src/legacy.rs carries that pin now")
            && !text.contains("no file the tree holds now carries that pin"),
        "{text}"
    );
    let diff = json(root, &["diff", "--json", "HEAD"]);
    let accepted = group(&diff, "accepted");
    let span = |path: &str, side: &str| {
        accepted
            .iter()
            .find(|c| c["kind"] == "marker" && c["path"] == path)
            .and_then(|c| c[side].as_str().map(str::to_string))
            .unwrap_or_else(|| panic!("{diff}"))
    };
    assert!(span("src/lib.rs", "old").starts_with("pub fn needs_approval(a: u32)"));
    assert!(span("src/legacy.rs", "new").contains(&format!("{pin}\n    a > 500\n}}")));
    assert!(group(&diff, "laws").is_empty(), "{diff}");
}

#[test]
fn accept_of_a_law_repins_its_clause_markers_and_names_each() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n",
            &format!("pub fn extra() {{\n    // § {id}\n"),
        ),
    );
    run(root, &["fix", "--write"]).success();
    commit(root, "law-grain pin");
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("retry();", "retry(2);"));
    let preview = stdout(&run(root, &["accept", &id]).success());
    for addr in [id.clone(), format!("{id}.a"), format!("{id}.b")] {
        assert!(
            preview.contains(&format!("would REPIN src/lib.rs § {addr}\n")),
            "{preview}"
        );
    }
    let out = stdout(&run(root, &["accept", &id, "--write"]).success());
    for addr in [id.clone(), format!("{id}.a"), format!("{id}.b")] {
        assert!(
            out.contains(&format!("  REPIN src/lib.rs § {addr}\n")),
            "{out}"
        );
    }
    assert!(out.contains(&format!("✓ Re-pinned § {id}.")), "{out}");
    run(root, &["check"]).success();
    let lib = read(root, "src/lib.rs");
    write(root, "src/lib.rs", &lib.replace("retry(2);", "retry(3);"));
    let clause = stdout(&run(root, &["accept", &format!("{id}.a"), "--write"]).success());
    assert!(
        clause.contains(&format!("REPIN src/lib.rs § {id}.a\n"))
            && !clause.contains(&format!("§ {id}.b\n")),
        "{clause}"
    );
}

const REFUNDS_NOTE: &str = "# Refunds\n\n**§ +second-approval A refund over 500 is paid only after a second person approves it.**\n\n- (+) The person who requested the refund cannot be its approver.\n\n**§ +target A refund goes back to the payment method the customer paid with.**\n";
const REFUNDS_CODE: &str = "const LIMIT = 500;\n\nexport function canPay(refund: Refund): boolean {\n  // § +second-approval\n  if (refund.amount <= LIMIT) {\n    return true;\n  }\n  // § +second-approval.a\n  const approvers = refund.approvals.filter((who) => !samePerson(who, refund.requestedBy));\n  // § end +second-approval.a\n  return approvers.length >= 1;\n}\n\nfunction samePerson(a: string, b: string): boolean {\n  return a === b;\n}\n\nexport function refundTarget(order: { paidWith: string }): string {\n  // § +target\n  return order.paidWith;\n}\n";
const REFUNDS_GUIDE: &str = "# Refunds\n\n## Where the money goes\n\n<!-- § +target -->\nThe refund goes back to the card or account you paid with.\n\n## Approvals\n\n<!-- § +second-approval -->\nRefunds over 500 need a second approver.\n";

/// The ids a note declares, in order.
fn ids(note: &str) -> Vec<String> {
    note.split("<a id=\"")
        .skip(1)
        .map(|rest| rest[..9].to_string())
        .collect()
}

/// The README's refunds tree, published on `main`, then a branch that edits the callee of the
/// approval clause and accepts it, retires the refund target for a successor that allows store
/// credit, in code and in the guide, and edits a formatter no law governs. Returns the ids of
/// the approval law, the retired law and its successor.
fn refunds_review() -> (tempfile::TempDir, [String; 3]) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, "docs/decisions/refunds.md", REFUNDS_NOTE);
    write(root, "src/refunds.ts", REFUNDS_CODE);
    write(root, "docs/guide/refunds.md", REFUNDS_GUIDE);
    write(
        root,
        "src/format.ts",
        "export function money(cents: number): string {\n  return (cents / 100).toFixed(2);\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replace("<silcrow ", "<silcrow docs=\"docs/guide/**/*.md\" "),
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let [approval, target] =
        <[String; 2]>::try_from(ids(&read(root, "docs/decisions/refunds.md"))).unwrap();
    git(root, &["checkout", "-q", "-b", "store-credit"]);
    let code = read(root, "src/refunds.ts");
    write(
        root,
        "src/refunds.ts",
        &code.replace(
            "return a === b;",
            "return a.toLowerCase() === b.toLowerCase();",
        ),
    );
    run(root, &["accept", &format!("{approval}.a"), "--write"]).success();
    let note = read(root, "docs/decisions/refunds.md");
    let sentence = "A refund goes back to the payment method the customer paid with.";
    write(
        root,
        "docs/decisions/refunds.md",
        &note.replace(
            &format!("</a> {sentence}**"),
            &format!("</a> ~~{sentence}~~**\n\n**§ +credit A refund goes back to the payment method the customer paid with, or to store credit when the customer asks for it.**"),
        ),
    );
    run(root, &["accept", &target, "--write"]).success();
    let code = read(root, "src/refunds.ts");
    write(
        root,
        "src/refunds.ts",
        &code.replace(
            "export function refundTarget(order: { paidWith: string }): string {\n  return order.paidWith;\n}\n",
            "export function refundTarget(order: { paidWith: string; wantsCredit: boolean }): string {\n  // § +credit\n  if (order.wantsCredit) {\n    return \"store-credit\";\n  }\n  return order.paidWith;\n}\n",
        ),
    );
    write(
        root,
        "docs/guide/refunds.md",
        &read(root, "docs/guide/refunds.md").replace(
            "The refund goes back to the card or account you paid with.",
            "<!-- § +credit -->\nThe refund goes back to the card or account you paid with, or to store credit if you ask for it.",
        ),
    );
    write(
        root,
        "src/format.ts",
        "export function money(cents: number): string {\n  return (cents / 100).toFixed(2) + \" EUR\";\n}\n",
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    let ids = ids(&read(root, "docs/decisions/refunds.md"));
    (dir, [approval, target, ids[2].clone()])
}

#[test]
fn the_review_holds_each_law_with_its_places_and_lists_what_no_law_governs() {
    let (dir, [approval, target, credit]) = refunds_review();
    let diff = json(dir.path(), &["diff"]);
    let laws: Vec<(&str, &str)> = diff["laws"]
        .as_array()
        .unwrap()
        .iter()
        .map(|law| (law["id"].as_str().unwrap(), law["status"].as_str().unwrap()))
        .collect();
    assert_eq!(
        laws,
        [
            (target.as_str(), "retired"),
            (approval.as_str(), "accepted"),
            (credit.as_str(), "new"),
        ],
        "{diff}"
    );
    let retired = &diff["laws"][0]["sentence"]["locations"];
    let places: Vec<(&str, bool, &str)> = retired
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["path"].as_str().unwrap(),
                l["doc"].as_bool().unwrap(),
                l["pins"][0]["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        places,
        [
            ("docs/guide/refunds.md", true, "removed"),
            ("src/refunds.ts", false, "removed")
        ],
        "the code and the doc section of the retired law sit under it: {diff}"
    );
    let approval_law = &diff["laws"][1];
    assert_eq!(
        approval_law["sentence"]["status"],
        serde_json::Value::Null,
        "{diff}"
    );
    assert_eq!(
        approval_law["sentence"]["locations"],
        serde_json::json!([]),
        "{diff}"
    );
    let clause = &approval_law["clauses"][0];
    assert_eq!(clause["status"], "accepted", "{diff}");
    let place = &clause["locations"][0];
    assert_eq!(place["pins"][0]["kind"], "accepted", "{diff}");
    assert_eq!(
        place["pins"][0]["lines"],
        serde_json::json!([8, 8]),
        "{diff}"
    );
    assert_eq!(
        place["callees"][0]["name"], "samePerson",
        "the callee sits under its clause: {diff}"
    );
    assert!(
        approval_law["check"]
            .as_str()
            .unwrap()
            .contains(&format!("{approval}.a")),
        "{diff}"
    );
    let ungoverned = diff["ungoverned"].as_array().unwrap();
    assert_eq!(
        ungoverned.len(),
        1,
        "only the formatter is under no law: {diff}"
    );
    assert_eq!(ungoverned[0]["path"], "src/format.ts", "{diff}");
    assert_eq!(
        (
            ungoverned[0]["added"].as_u64(),
            ungoverned[0]["removed"].as_u64()
        ),
        (Some(1), Some(1))
    );
    assert_eq!(
        ungoverned[0]["hunks"][0]["lines"],
        serde_json::json!([
            "-  return (cents / 100).toFixed(2);",
            "+  return (cents / 100).toFixed(2) + \" EUR\";"
        ]),
        "{diff}"
    );
}

#[test]
fn the_markdown_packet_reads_the_same_review_rule_by_rule() {
    let (dir, [approval, target, credit]) = refunds_review();
    let packet = stdout(&run(dir.path(), &["diff", "--md"]).success());
    let at = |needle: &str| {
        packet
            .find(needle)
            .unwrap_or_else(|| panic!("{needle}\n{packet}"))
    };
    let order = [
        at("# Silcrow review against "),
        at("3 laws: 1 retired, 1 pin updated, 1 new. 1 file changed under no law."),
        at(&format!("## § {target}: retired\n")),
        at("diff --git a/docs/guide/refunds.md b/docs/guide/refunds.md\n"),
        at(&format!("## § {approval}: pin updated\n")),
        at(&format!(
            "Check: does the code below still do what {approval}.a says?"
        )),
        at(&format!("### {approval}.a: pin updated\n")),
        at("> The person who requested the refund cannot be its approver.\n"),
        at(&format!(
            "@@ -9,1 +9,1 @@ span of {approval}.a, pin updated\n"
        )),
        at("@@ -14,3 +14,3 @@ followed callee samePerson\n"),
        at("+  return a.toLowerCase() === b.toLowerCase();\n"),
        at(&format!("## § {credit}: new\n")),
        at("## Changes under no law\n"),
        at("* `src/format.ts`: +1 -1\n"),
        at("+  return (cents / 100).toFixed(2) + \" EUR\";\n"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{packet}");
    let mut fenced = false;
    for line in packet.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            assert!(
                !line.starts_with(['-', '+', ' ']),
                "no line outside a fence reads as a hunk line to delta: {line:?}\n{packet}"
            );
        }
    }
    assert!(!fenced, "{packet}");
}

/// A law whose only change is a row clause and a diagram: the packet shows its sentence as it
/// reads, the row as a table row with its letter cell, the diagram before and after, and each
/// raw patch folded.
#[test]
fn the_markdown_packet_shows_a_changed_row_and_diagram_on_their_structure() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let note = "# Refunds\n\n**§? +flow A refund follows its state.**\n\n| Clause | State | Event | Next |\n|---|---|---|---|\n| (+) | open | approve | approved |\n| (+) | approved | pay | paid |\n\n- (+) The flow:\n\n  ```mermaid\n  stateDiagram-v2\n    open --> approved: approve\n    approved --> paid: pay\n  ```\n";
    write(root, "docs/decisions/r.md", note);
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let id = read(root, "docs/decisions/r.md")
        .split("id=\"")
        .nth(1)
        .unwrap()[..9]
        .to_string();
    let note = read(root, "docs/decisions/r.md");
    write(
        root,
        "docs/decisions/r.md",
        &note
            .replace("| pay | paid |", "| pay | settled |")
            .replace("approved --> paid: pay", "approved --> settled: pay"),
    );
    let packet = stdout(&run(root, &["diff", "--md"]).success());
    let at = |needle: &str| {
        packet
            .find(needle)
            .unwrap_or_else(|| panic!("{needle}\n{packet}"))
    };
    let order = [
        at(&format!("## § {id}: text changed\n")),
        at("> A refund follows its state.\n>\n> | Clause | State | Event | Next |\n"),
        at(&format!("### {id}.b: text changed\n")),
        at("|  | Clause | State | Event | Next |\n| --- | --- | --- | --- | --- |\n| changed | (b) | approved | pay | ~~paid~~ **settled** |\n"),
        at(&format!("<details>\n<summary>Patch of {id}.b</summary>\n")),
        at("-| (b) | approved | pay | paid |\n+| (b) | approved | pay | settled |\n"),
        at(&format!("### {id}.c: text changed\n")),
        at("Before:\n\n```mermaid\nstateDiagram-v2\n  open --> approved: approve\n  approved --> paid: pay\n```\n"),
        at("After:\n\n```mermaid\nstateDiagram-v2\n  open --> approved: approve\n  approved --> settled: pay\n```\n"),
        at("Changed lines:\n\n```diff\n-  approved --> paid: pay\n+  approved --> settled: pay\n```\n"),
        at(&format!("<summary>Patch of {id}.c</summary>")),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{packet}");
    assert!(
        !packet.contains(&format!("text of {id}\n")),
        "a sentence that did not change shows no patch: {packet}"
    );
    let diff = json(root, &["diff", "--json"]);
    let row = &diff["laws"][0]["clauses"][0]["text"]["new"];
    assert_eq!(
        row.as_str().unwrap(),
        "| Clause | State | Event | Next |\n|---|---|---|---|\n| (b) | approved | pay | settled |",
        "{diff}"
    );
}

#[test]
fn an_address_keeps_one_law_and_drops_the_changes_under_no_law() {
    let (dir, [approval, ..]) = refunds_review();
    let diff = json(dir.path(), &["diff", "--law", &approval]);
    assert_eq!(diff["laws"].as_array().unwrap().len(), 1, "{diff}");
    assert_eq!(diff["ungoverned"], serde_json::json!([]), "{diff}");
    let packet = stdout(&run(dir.path(), &["diff", "--md", "--law", &approval]).success());
    assert!(!packet.contains("Changes under no law"), "{packet}");
    run(dir.path(), &["diff", "--md", "--json"])
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn a_line_no_marker_covers_and_no_pin_reads_is_under_no_law() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "pub fn extra() {\n    retry();\n}\n",
            "pub fn extra() {\n    retry();\n    log();\n}\n",
        )
        .replace("fn retry() {}\n", "fn retry() {\n    once();\n}\n"),
    );
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace(
            "## Runtime without us\n",
            "## Runtime without us\n\nWhy it fails open.\n",
        ),
    );
    write(root, "notes.txt", "loose\n");
    let diff = json(root, &["diff"]);
    let files: Vec<(&str, u64)> = diff["ungoverned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["path"].as_str().unwrap(), f["added"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        files,
        [
            ("docs/decisions/graph.md", 1),
            ("notes.txt", 1),
            ("src/lib.rs", 1)
        ],
        "prose, an untracked file and an unmarked function, never the callee a pin follows: {diff}"
    );
    let lib_hunks = &diff["ungoverned"][2]["hunks"];
    assert_eq!(lib_hunks.as_array().unwrap().len(), 1, "{diff}");
    assert_eq!(
        lib_hunks[0]["lines"],
        serde_json::json!(["+    log();"]),
        "{diff}"
    );
    let drift = group(&diff, "laws");
    assert!(
        drift
            .iter()
            .any(|c| c["kind"] == "drift" && c["address"] == format!("{id}.a")),
        "the new callee drifts the clause pins that call it: {diff}"
    );
}

#[test]
fn check_names_what_moved_under_a_drifted_pin_since_the_commit_that_holds_it() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace("fn retry() {}", "fn retry() { halt(); }"),
    );
    let out = run(root, &["check"]).failure();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    for addr in ["a", "b"] {
        let line = stdout
            .lines()
            .find(|l| l.contains(&format!("§ {id}.{addr} changed")))
            .unwrap_or_else(|| panic!("{stdout}"));
        assert!(
            line.contains("the followed callee `retry` in src/lib.rs reads otherwise since the last commit that held this pin."),
            "{line}"
        );
    }
    let out = run(root, &["check", "--json"]).failure();
    let report: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let finding = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["address"] == format!("{id}.a"))
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(
        finding["cause"], "the followed callee `retry` in src/lib.rs reads otherwise",
        "{report}"
    );
    write(
        root,
        "src/lib.rs",
        &lib.replace(
            "    retry();\n}\n\npub fn halt",
            "    retry();\n    retry();\n}\n\npub fn halt",
        ),
    );
    let out = run(root, &["check"]).failure();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(
        stdout
            .lines()
            .any(|l| l.contains(&format!("§ {id}.a changed"))
                && l.contains("its span reads otherwise")),
        "{stdout}"
    );
    assert!(!stdout.contains(&format!("§ {id}.b changed")), "{stdout}");
    let note = read(root, "docs/decisions/graph.md");
    write(root, "src/lib.rs", &lib);
    write(
        root,
        "docs/decisions/graph.md",
        &note.replace("Retry for 30s.", "Retry for 60s."),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains(
            "its law or clause text reads otherwise since the last commit",
        ));
    write(root, "docs/decisions/graph.md", &note);
    write(
        root,
        "src/lib.rs",
        &lib.replace("pub fn run() {\n", "pub fn run() {\n    let _x = 1;\n"),
    );
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    let accepted = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &accepted.replace("let _x = 1;", "let _x = 2;"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id}.a changed since its pin @"
        )))
        .stdout(predicate::str::contains(
            "one of what it reads moved: its span, the code before it, a followed callee, an import line, its law or clause text, its project path or a part of the scheme.",
        ));
}

#[test]
fn diff_ranks_a_law_whose_drift_moved_its_span_before_one_that_moved_only_a_callee() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/pay.md",
        "# Pay\n\n**§ +p A payment is retried.**\n\n**§ +q A refund is capped.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn pay() {\n    // § +p\n    retry();\n}\n\npub fn refund() {\n    // § +q\n    cap();\n}\n\nfn retry() {}\n\nfn cap() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    commit(root, "init");
    let note = read(root, "docs/decisions/pay.md");
    let ids: Vec<String> = note
        .split("id=\"")
        .skip(1)
        .map(|rest| rest[..9].to_string())
        .collect();
    let (p, q) = (ids[0].clone(), ids[1].clone());
    let lib = read(root, "src/lib.rs");
    // The law first by id moves only through its callee, the other through its own span.
    let (by_callee, by_span) = if p < q { (&p, &q) } else { (&q, &p) };
    let (callee_fn, span_call) = if by_callee == &p {
        ("fn retry() {}", "    cap();\n")
    } else {
        ("fn cap() {}", "    retry();\n")
    };
    let edited = lib
        .replace(callee_fn, &callee_fn.replace("{}", "{ let _ = 1; }"))
        .replacen(span_call, &format!("{span_call}{span_call}"), 1);
    write(root, "src/lib.rs", &edited);
    let diff = json(root, &["diff", "--json"]);
    let order: Vec<&str> = diff["laws"]
        .as_array()
        .unwrap()
        .iter()
        .map(|law| law["id"].as_str().unwrap())
        .collect();
    assert_eq!(order, [by_span.as_str(), by_callee.as_str()], "{diff}");
}

/// A block a commit holds is read in the names of its time, so a branch that renames the
/// attributes is held to the notes and the branch its base named, and a rename that keeps a value
/// changes nothing.
#[test]
fn a_comparison_across_the_rename_reads_the_base_block_in_its_old_names() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    fs::rename(root.join("docs/decisions"), root.join("rules")).unwrap();
    let agents = read(root, "AGENTS.md");
    let renamed = |notes: &str, branch: &str, markers: &str| {
        agents.replace(
            "<silcrow ",
            &format!("<silcrow {notes}=\"rules/**/*.md\" {branch} test-markers=\"{markers}\" "),
        )
    };
    write(
        root,
        "AGENTS.md",
        &renamed("decisions", "published=\"main\"", "true"),
    );
    commit(root, "a block of an older binary");
    let fork = rev(root, "HEAD");
    git(root, &["checkout", "-q", "-b", "evil"]);
    write(
        root,
        "AGENTS.md",
        &renamed("notes", "default-branch=\"evil\"", "allow"),
    );
    write(root, "rules/graph.md", "## Runtime without us\n");
    write(
        root,
        "src/lib.rs",
        "pub fn run() {\n    retry();\n}\n\nfn retry() {}\n",
    );
    commit(root, "rename the attributes and delete the law");
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(
            "AGENTS.md: the Silcrow block writes `default-branch=\"evil\"`",
        ))
        .stdout(predicates::str::contains("`notes=").not())
        .stdout(predicates::str::contains("`test-markers=").not());
    let diff = json(root, &["diff", "--json"]);
    assert_eq!(diff["base"], fork.as_str(), "{diff}");
    assert_eq!(
        diff["block"],
        serde_json::json!([
            {"path": "AGENTS.md", "attribute": "default-branch", "old": "main", "new": "evil"},
        ]),
        "{diff}"
    );
    assert_eq!(
        addresses(&group(&diff, "deleted"), "deleted"),
        vec![id.clone(), format!("{id}.a"), format!("{id}.b")],
        "{diff}"
    );
}

/// One callee two laws follow, and a third whose own span changed too, is shown once as a
/// shared cause naming each pin, each place refers to it, JSON carries the grouping, and
/// `accept --drifted --path` re-pins the pins that follow it and leaves a drift of another cause
/// in another file.
#[test]
fn a_callee_several_laws_follow_is_shown_once_as_a_shared_cause() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/rules.md",
        "## Rules\n\n**§ +one The first rule holds.**\n\n**§ +two The second rule holds.**\n\n**§ +three The third rule holds.**\n\n**§ +four The fourth rule holds.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn first(x: u32) -> u32 {\n    // § +one\n    helper(x) + 1\n}\n\npub fn second(x: u32) -> u32 {\n    // § +two\n    helper(x) * 3\n}\n\npub fn third(x: u32) -> u32 {\n    // § +three\n    helper(x) - 1\n}\n\nfn helper(x: u32) -> u32 {\n    x * 2\n}\n",
    );
    // A pin in the file `--path` names is taken whatever moved it, so the other cause sits apart.
    write(
        root,
        "src/four.rs",
        "pub fn fourth(x: u32) -> u32 {\n    // § +four\n    x + 7\n}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "init");
    let lib = read(root, "src/lib.rs");
    write(
        root,
        "src/lib.rs",
        &lib.replace("x * 2", "x * 4")
            .replace("helper(x) - 1", "helper(x) - 2"),
    );
    let four = read(root, "src/four.rs");
    write(root, "src/four.rs", &four.replace("x + 7", "x + 8"));
    let review =
        String::from_utf8(run(root, &["diff", "--md"]).get_output().stdout.clone()).unwrap();
    assert!(review.contains("## Shared causes"), "{review}");
    assert!(
        review.contains("### Shared cause 1: followed callee `helper` in `src/lib.rs`"),
        "{review}"
    );
    assert_eq!(review.matches("+    x * 4").count(), 1, "{review}");
    assert_eq!(
        review.matches("shared cause 1 above").count(),
        3,
        "{review}"
    );
    assert!(review.contains("whose own span changed too"), "{review}");
    assert!(review.contains("helper(x) - 2"), "{review}");
    let diff = json(root, &["diff", "--json"]);
    let shared = diff["shared"].as_array().unwrap();
    assert_eq!(shared.len(), 1, "{diff}");
    assert_eq!(shared[0]["name"], "helper", "{diff}");
    let readers: Vec<&str> = shared[0]["readers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["address"].as_str().unwrap())
        .collect();
    assert_eq!(readers.len(), 3, "{diff}");
    // The command names exactly the readers, never the fourth law whose drift has another
    // cause.
    let command = format!("silcrow accept {}", readers.join(" "));
    assert_eq!(shared[0]["accept"], serde_json::json!([command]), "{diff}");
    assert!(review.contains(&format!("    {command}\n")), "{review}");
    let callees: Vec<&serde_json::Value> = diff["laws"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|law| law["sentence"]["locations"].as_array().unwrap())
        .flat_map(|location| location["callees"].as_array().unwrap())
        .collect();
    assert_eq!(callees.len(), 3, "{diff}");
    assert!(
        callees
            .iter()
            .all(|c| c["shared"] == 0 && c.get("new").is_none()),
        "{diff}"
    );
    let summary = root.join("summary.md");
    let compared = common::silcrow()
        .current_dir(root)
        .env("GITHUB_STEP_SUMMARY", &summary)
        .args(["check", "--base", "main"])
        .assert();
    let printed = String::from_utf8(compared.get_output().stdout.clone()).unwrap();
    let appended = fs::read_to_string(&summary).unwrap();
    for text in [&printed, &appended] {
        assert!(
            text.contains("- shared cause 1: followed callee `helper` in `src/lib.rs`, 3 pin(s)"),
            "{text}"
        );
        assert_eq!(text.matches("+    x * 4").count(), 1, "{text}");
    }
    fs::remove_file(&summary).unwrap();
    run(
        root,
        &["accept", "--drifted", "--path", "src/lib.rs", "--write"],
    )
    .success();
    let checked = run(root, &["check"]).failure();
    let out = String::from_utf8(checked.get_output().stdout.clone()).unwrap();
    assert_eq!(out.matches("changed since its pin").count(), 1, "{out}");
    assert!(out.contains("src/four.rs:2:"), "{out}");
}

/// A YAML pin reads the keys, the scalar entries and the item positions above its span:
/// `check` names them as the cause, `diff` shows the change under the law with that reason and
/// nothing under no law, and `list --path` names the pin for those lines.
#[test]
fn a_yaml_key_above_a_span_is_a_read_of_its_pin() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, "docs/decisions/graph.md");
    write(
        root,
        "docs/decisions/graph.md",
        &format!("{note}\n- (c) C.\n"),
    );
    let pod = format!("spec:\n  containers:\n    - name: app\n      securityContext:\n        # § {id}.c\n        privileged: false\n");
    write(root, "k8s/pod.yaml", &pod);
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    commit(root, "pod");
    let pinned = read(root, "k8s/pod.yaml");
    for edit in [
        pinned.replace("securityContext:", "securityContextX:"),
        pinned.replace("    - name: app\n", "    - name: init\n    - name: app\n"),
        pinned.replace("name: app", "name: api"),
    ] {
        write(root, "k8s/pod.yaml", &edit);
        run(root, &["check"])
            .failure()
            .stdout(predicate::str::contains(
                "a key or an entry above it reads otherwise",
            ));
        let diff = json(root, &["diff", "HEAD", "--json"]);
        assert_eq!(diff["laws"].as_array().unwrap().len(), 1, "{diff}");
        assert_eq!(diff["ungoverned"], serde_json::json!([]), "{diff}");
        let review = String::from_utf8(
            run(root, &["diff", "HEAD", "--md"])
                .get_output()
                .stdout
                .clone(),
        )
        .unwrap();
        assert!(
            review.contains("the digest reads the keys and entries above the span, which changed"),
            "{review}"
        );
    }
    write(root, "k8s/pod.yaml", &pinned);
    let listed = json(root, &["list", "--path", "k8s/pod.yaml:4", "--json"]);
    assert_eq!(
        listed["laws"][0]["markers"][0]["reads"], "above",
        "{listed}"
    );
}

/// Every changed line `diff` lists under no law, file by file.
fn under_no_law(root: &Path) -> Vec<String> {
    let out = json(root, &["diff"]);
    out["ungoverned"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|file| {
            file["hunks"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|hunk| hunk["lines"].as_array().unwrap().clone())
                .map(|line| line.as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// `closed_tree` with a file no law reads, committed.
fn plain_tree(rel: &str, text: &str) -> tempfile::TempDir {
    let (dir, _) = closed_tree();
    write(dir.path(), rel, text);
    commit(dir.path(), "plain");
    dir
}

const PLAIN: &str = "pub fn plain(x: u32) -> u32 {\n    let y = x + 1; // add one\n    y\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds() {\n        assert_eq!(super::plain(1), 2);\n    }\n}\n";

#[test]
fn a_change_of_comments_and_whitespace_alone_is_under_no_law_no_longer() {
    let dir = plain_tree("src/plain.rs", PLAIN);
    let root = dir.path();
    let edited = PLAIN
        .replace("// add one", "// one more")
        .replace("let y = x + 1;", "let  y = x   + 1;")
        .replace("pub fn plain", "/// Adds one.\npub fn plain");
    write(root, "src/plain.rs", &edited);
    assert_eq!(under_no_law(root), Vec::<String>::new());
    write(
        root,
        "src/plain.rs",
        &edited.replace("    y\n}", "    y * 2\n}"),
    );
    assert_eq!(
        under_no_law(root),
        [
            "-    let y = x + 1; // add one",
            "-    y",
            "+    let  y = x   + 1; // one more",
            "+    y * 2"
        ],
        "a run that changes code is listed whole"
    );
}

#[test]
fn a_line_of_a_rust_test_module_is_under_no_law_no_longer() {
    let dir = plain_tree("src/plain.rs", PLAIN);
    let root = dir.path();
    write(
        root,
        "src/plain.rs",
        &PLAIN.replace("plain(1), 2", "plain(2), 3"),
    );
    assert_eq!(under_no_law(root), Vec::<String>::new());
}

#[test]
fn an_empty_line_inside_a_multiline_string_stays_under_no_law() {
    let dir = plain_tree("src/plain.py", "print(\"\"\"first\nsecond\"\"\")\n");
    write(
        dir.path(),
        "src/plain.py",
        "print(\"\"\"first\n\nsecond\"\"\")\n",
    );
    assert_eq!(under_no_law(dir.path()), ["+"]);
}

#[test]
fn a_blank_line_in_an_expression_or_comment_is_layout_even_in_literal_text() {
    for (path, source, layout) in [
        (
            "src/plain.js",
            "const label = `price:\n${\n  amount\n}`;\n",
            "{",
        ),
        (
            "src/plain.html",
            "<pre>price:\n<!--first\nsecond--></pre>\n",
            "first",
        ),
    ] {
        let dir = plain_tree(path, source);
        let insert = |after: &str| {
            write(
                dir.path(),
                path,
                &source.replace(after, &format!("{after}\n")),
            );
            under_no_law(dir.path())
        };
        assert!(insert(layout).is_empty(), "{path}");
        assert_eq!(insert("price:"), ["+"], "{path}");
    }
}

#[test]
fn comment_delimiters_in_a_textarea_are_part_of_the_value() {
    let path = "src/plain.html";
    let source = "<TEXTAREA name=\"label\">price:\n<!--first\nsecond--></TEXTAREA>\n";
    let dir = plain_tree(path, source);
    write(dir.path(), path, &source.replace("first\n", "first\n\n"));
    assert_eq!(under_no_law(dir.path()), ["+"]);
    write(dir.path(), path, &source.replace("second", "third"));
    assert_eq!(
        under_no_law(dir.path()),
        ["-second--></TEXTAREA>", "+third--></TEXTAREA>"]
    );
    let with_comment = "<textarea><!--a\nb--></textarea><!--old-->\n";
    let dir = plain_tree(path, with_comment);
    write(dir.path(), path, &with_comment.replace("old", "new"));
    assert!(under_no_law(dir.path()).is_empty());

    let value = "<textarea><!--a\nb-->one two</textarea>\n";
    let dir = plain_tree(path, value);
    write(dir.path(), path, &value.replace("one two", "one  two"));
    assert_eq!(
        under_no_law(dir.path()),
        ["-b-->one two</textarea>", "+b-->one  two</textarea>"]
    );
}

#[test]
fn indentation_and_the_spaces_of_a_string_stay_under_no_law() {
    let python = "def f(x):\n    if x:\n        a()\n    b()\n";
    let dir = plain_tree("src/plain.py", python);
    let root = dir.path();
    write(
        root,
        "src/plain.py",
        &python.replace("    b()\n", "        b()\n"),
    );
    assert_eq!(under_no_law(root), ["-    b()", "+        b()"]);
    let rust = "pub fn label() -> &'static str {\n    \"a b\"\n}\n";
    write(root, "src/plain.py", python);
    write(root, "src/label.rs", rust);
    commit(root, "label");
    write(root, "src/label.rs", &rust.replace("a b", "a  b"));
    assert_eq!(under_no_law(root), ["-    \"a b\"", "+    \"a  b\""]);
}

#[test]
fn test_code_by_its_path_or_its_rust_items_is_under_no_law_no_longer() {
    let dir = plain_tree(
        "tests/pay.rs",
        "#[test]\nfn pays() {\n    assert_eq!(1, 1);\n}\n",
    );
    let root = dir.path();
    write(
        root,
        "src/checks_test.py",
        "def test_one():\n    assert 1\n",
    );
    write(
        root,
        "src/plain.rs",
        "pub fn plain() -> u32 {\n    1\n}\n\n#[cfg(test)]\nmod checks;\n\n#[test]\nfn loose() {\n    assert_eq!(super::plain(), 1);\n}\n",
    );
    write(
        root,
        "src/plain/checks.rs",
        "#[test]\nfn one() {\n    let a = 1;\n    assert_eq!(a, 1);\n}\n",
    );
    commit(root, "tests");
    write(
        root,
        "tests/pay.rs",
        "#[test]\nfn pays() {\n    assert_eq!(2, 2);\n}\n",
    );
    write(
        root,
        "src/checks_test.py",
        "def test_one():\n    assert 2\n",
    );
    write(
        root,
        "src/plain/checks.rs",
        "#[test]\nfn one() {\n    let a = 2;\n    assert_eq!(a, 2);\n}\n",
    );
    assert_eq!(
        under_no_law(root),
        Vec::<String>::new(),
        "a file a test-only `mod` item loads is test code though that item did not change"
    );
    let plain = read(root, "src/plain.rs");
    write(
        root,
        "src/plain.rs",
        &plain.replace("super::plain(), 1", "super::plain(), 2"),
    );
    assert_eq!(under_no_law(root), Vec::<String>::new());
    write(root, "src/plain.rs", &plain.replace("    1\n}", "    3\n}"));
    assert_eq!(under_no_law(root), ["-    1", "+    3"]);
}

/// The id `rel`, a note of `root`, mints first.
fn first_id(root: &Path, rel: &str) -> String {
    read(root, rel).split("id=\"").nth(1).unwrap()[..9].to_string()
}

/// `closed_tree` with a nested project `lib`, one law of it pinned over `go()`, and its id.
fn nested_tree() -> (tempfile::TempDir, String) {
    let (dir, _) = closed_tree();
    let root = dir.path();
    write(root, "lib/AGENTS.md", &read(root, "AGENTS.md"));
    write(
        root,
        "lib/docs/decisions/lib.md",
        "**§ +lib Lib law holds.**\n",
    );
    write(root, "lib/src/l.rs", "// § +lib\nfn l() {\n    go();\n}\n");
    run(root, &["fix", "--all", "--write"]).success();
    commit(root, "nested project");
    let id = first_id(root, "lib/docs/decisions/lib.md");
    (dir, id)
}

/// d0ta3jafx.s, cme63msgx.b: git writes a name that holds a quote or a control byte between
/// quotes, and every read of a comparison, of the history of a law and of the ids it took still
/// finds the file.
#[cfg(unix)]
#[test]
fn a_name_git_quotes_is_read_as_any_other() {
    let (dir, _) = closed_tree();
    let root = dir.path();
    let (note, code) = ("docs/decisions/q\"\u{e9}.md", "src/q\"\u{1}\n\u{e9}.rs");
    write(root, note, "**§ +odd The odd law holds.**\n");
    write(root, code, "// § +odd\nfn odd() {\n    go();\n}\n");
    run(root, &["fix", "--write"]).success();
    commit(root, "odd names");
    let id = first_id(root, note);
    git(root, &["checkout", "-q", "-b", "work"]);
    write(root, note, &read(root, note).replace("holds", "stands"));
    write(root, code, &read(root, code).replace("go()", "stop()"));
    run(root, &["accept", &id, "--write"]).success();
    let out = json(root, &["diff", "main"]).to_string();
    assert!(out.contains("The odd law stands."), "{out}");
    assert!(out.contains("stop();"), "{out}");
    commit(root, "edit both");
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains("The odd law stands."));
    let (head, counts) = log_counts(root, &id);
    assert!(head.contains("The odd law stands."), "{head}");
    assert!(
        counts.contains("code 1  doc 0  remint 0  accept 1"),
        "{counts}"
    );
    run(root, &["stats", "--history"]).success();
    // A name of the history that git quotes hides no id a removed law took.
    git(root, &["checkout", "-q", "main"]);
    fs::remove_file(root.join(note)).unwrap();
    fs::remove_file(root.join(code)).unwrap();
    commit(root, "remove the law");
    git(root, &["checkout", "-q", "-b", "again"]);
    write(
        root,
        "docs/decisions/again.md",
        "**§ <a id=\"abcdefgh1\">abcdefgh1</a> The odd law holds.**\n",
    );
    run(root, &["fix", "--remint", "--write"])
        .failure()
        .stderr(predicates::str::contains(format!(
            "§ abcdefgh1 mints {id}: a removed law carried that id"
        )));
}

/// d0ta3jafx.s: a setting of git that changes the text it prints reaches no verb.
#[test]
fn no_git_setting_changes_what_a_verb_reads() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    git(root, &["mv", "src/lib.rs", "src/moved.rs"]);
    git(
        root,
        &["mv", "docs/decisions/graph.md", "docs/decisions/moved.md"],
    );
    write(
        root,
        "src/moved.rs",
        &read(root, "src/moved.rs").replace("    retry();\n}\n\nfn", "    log();\n}\n\nfn"),
    );
    write(root, "vendor/x.txt", "x\n");
    git(
        &root.join("vendor"),
        &["init", "-q", "-b", "main", "--template="],
    );
    commit(&root.join("vendor"), "vendored");
    commit(root, "move");
    let read = |settings: &[(&str, &str)]| -> Vec<String> {
        [
            &["diff", "main", "--json"][..],
            &["check", "--base", "main"],
            &["log", &id],
            &["stats", "--history", "main..work"],
        ]
        .iter()
        .map(|args| {
            // The age `log` prints moves with the clock.
            let mut cmd = common::silcrow();
            cmd.current_dir(root)
                .args(*args)
                .env("GIT_CONFIG_COUNT", settings.len().to_string());
            for (at, (key, value)) in settings.iter().enumerate() {
                cmd.env(format!("GIT_CONFIG_KEY_{at}"), key)
                    .env(format!("GIT_CONFIG_VALUE_{at}"), value);
            }
            let out = stdout(&cmd.assert().success());
            let kept = out.lines().filter(|line| !line.contains(" ago)"));
            kept.collect::<Vec<_>>().join("\n")
        })
        .collect()
    };
    let plain = read(&[]);
    assert!(plain[0].contains("+Subproject commit"), "{}", plain[0]);
    for setting in [
        ("diff.renameLimit", "1"),
        ("diff.srcPrefix", "x/"),
        ("diff.dstPrefix", "y/"),
        ("diff.interHunkContext", "50"),
        ("diff.external", "/usr/bin/false"),
        ("log.showRoot", "false"),
        ("color.grep", "always"),
        ("core.bigFileThreshold", "1"),
        ("diff.submodule", "log"),
        ("diff.ignoreSubmodules", "all"),
    ] {
        assert_eq!(read(&[setting]), plain, "{setting:?}");
    }
}

/// h36xkjqaa: a backslash is a character of a file name, as systemd escapes one in a unit.
#[test]
fn a_drift_in_a_file_whose_name_holds_a_backslash_is_reviewed() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let unit = r"units/dev-disk-by\x2dlabel.mount";
    write(root, unit, &format!("# § {id}.a\n[Mount]\nWhat=/dev/a\n"));
    run(root, &["fix", "--write"]).success();
    commit(root, "unit");
    write(root, unit, &read(root, unit).replace("/dev/a", "/dev/b"));
    run(root, &["diff", "--law", &format!("{id}.a")])
        .success()
        .stdout(
            predicates::str::contains("+What=/dev/b")
                .and(predicates::str::contains(r"by\x2dlabel")),
        );
}

/// d0ta3jafx.s, jed5hb8sa.d, z0xqn70bp.e: an attribute that calls a file binary for a diff hides
/// no pin of it, from `fix`, from a comparing check or from the counts of `log`.
#[test]
fn an_attribute_that_hides_a_file_from_git_diff_hides_no_pin() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    write(root, ".gitattributes", "*.rs -diff\n*.md -diff\n");
    commit(root, "attributes");
    let lib = read(root, "src/lib.rs");
    git(root, &["checkout", "-q", "-b", "work"]);
    // Bare over a changed span, against the pins `HEAD` holds.
    let bare: Vec<&str> = lib
        .lines()
        .map(|line| line.split_once('@').map_or(line, |(kept, _)| kept))
        .collect();
    let drifted = format!("{}\n", bare.join("\n")).replacen("retry();", "go();", 1);
    write(root, "src/lib.rs", &drifted);
    run(root, &["fix", "--write"])
        .failure()
        .stdout(predicates::str::contains(format!("§ {id}.a carried @")));
    write(root, "src/lib.rs", &lib.replacen("retry();", "go();", 1));
    run(root, &["accept", &format!("{id}.a"), "--write"]).success();
    commit(root, "accept");
    let out = stdout(&run(root, &["check", "--base", "main"]).success());
    assert!(!out.contains("was added"), "{out}");
    let out = stdout(&run(root, &["log", &id]).success());
    assert!(out.contains("re-pin 1"), "{out}");
}

/// jed5hb8sa.d: in a nested project too, a bare marker committed over a pin keeps the digest it
/// lost, and `fix` pins no drift there.
#[test]
fn fix_leaves_a_committed_bare_marker_of_a_nested_project_bare_over_a_drift() {
    let (dir, id) = nested_tree();
    let root = dir.path();
    let code = read(root, "lib/src/l.rs");
    let bare = code.replacen(code.lines().next().unwrap(), &format!("// § {id}"), 1);
    write(root, "lib/src/l.rs", &bare);
    commit(root, "bare");
    write(root, "lib/src/l.rs", &bare.replace("go()", "stop()"));
    run(&root.join("lib"), &["fix", "--write"])
        .failure()
        .stdout(predicates::str::contains(format!("§ {id} carried @")));
}

/// A repository whose one project is `svc`, below a top that is none, and the id of its law.
fn svc_tree() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    write(root, "svc/AGENTS.md", "<silcrow>\n</silcrow>\n");
    write(root, "svc/docs/decisions/a.md", "**§ +a A law holds.**\n");
    write(root, "svc/src/a.rs", "// § +a\nfn a() {\n    go();\n}\n");
    let svc = root.join("svc");
    run(&svc, &["install", "--write"]).success();
    run(&svc, &["fix", "--write"]).success();
    commit(root, "init");
    let id = first_id(root, "svc/docs/decisions/a.md");
    (dir, id)
}

/// f46qcnawn.d: a branch that moves its one project and names itself in `default-branch` in the
/// same commit is still held to the branch it left.
#[test]
fn a_moved_project_never_picks_the_branch_it_is_compared_with() {
    let (dir, id) = svc_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    git(root, &["mv", "svc", "app"]);
    let agents = read(root, "app/AGENTS.md");
    let named = agents.replacen("<silcrow", "<silcrow default-branch=\"work\"", 1);
    write(root, "app/AGENTS.md", &named);
    let code = read(root, "app/src/a.rs").replace("go()", "stop()");
    write(root, "app/src/a.rs", &code);
    let app = root.join("app");
    run(&app, &["accept", &id, "--write"]).success();
    commit(root, "move and rename the branch");
    let out = json(&app, &["diff"]).to_string();
    assert!(out.contains("stop();"), "{out}");
}

/// s4rc762ft, f46qcnawn.g: `log` reads the history of a project at every path it held.
#[test]
fn log_follows_a_nested_project_whose_move_is_committed() {
    let (dir, id) = nested_tree();
    let root = dir.path();
    let (lib, note) = (root.join("lib"), "lib/docs/decisions/lib.md");
    let code = read(root, "lib/src/l.rs").replace("go()", "stop()");
    write(root, "lib/src/l.rs", &code);
    run(&lib, &["accept", &id, "--write"]).success();
    commit(root, "accept");
    let text = read(root, note).replace("Lib law holds", "Lib law stands");
    write(root, note, &text);
    run(&lib, &["accept", &id, "--write"]).success();
    commit(root, "reword");
    let id = first_id(root, note);
    let log = |dir: &str| {
        let out = stdout(&run(&root.join(dir), &["log", &id]).success());
        let kept = out.lines().filter(|line| !line.contains(" ago)"));
        kept.collect::<Vec<_>>().join("\n")
    };
    let before = log("lib");
    assert!(before.contains("accept 1  re-pin 1"), "{before}");
    fs::create_dir_all(root.join("apps")).unwrap();
    git(root, &["mv", "lib", "apps/lib"]);
    commit(root, "move the project");
    assert_eq!(log("apps/lib"), before);
}

/// n4fbh9vd4.d, d1bc2zca5.d: a pinned file replaced by a link leaves the project, whose walk
/// follows none, and `diff` lists the pin it took.
#[cfg(unix)]
#[test]
fn a_pinned_file_replaced_by_a_link_reads_as_gone() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    fs::remove_file(root.join("src/lib.rs")).unwrap();
    std::os::unix::fs::symlink("../AGENTS.md", root.join("src/lib.rs")).unwrap();
    let out = json(root, &["diff"]);
    let pins = &out["laws"][0]["clauses"][0]["locations"][0]["pins"];
    assert_eq!(out["laws"][0]["id"], id, "{out}");
    assert_eq!(pins[0]["kind"], "removed", "{out}");
}

/// cme63msgx.b: a file git no longer tracks and now ignores is deleted for a comparison, though
/// the disk still holds it.
#[test]
fn a_file_left_on_the_disk_once_git_ignores_it_reads_as_deleted() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    write(root, ".gitignore", "src/lib.rs\n");
    git(root, &["rm", "-q", "--cached", "src/lib.rs"]);
    commit(root, "ignore the code");
    let out = json(root, &["diff", "main"]).to_string();
    assert!(out.contains(&format!("{id}.a")), "{out}");
    run(root, &["check", "--base", "main"])
        .failure()
        .stdout(predicates::str::contains("cannot be read").not());
}
