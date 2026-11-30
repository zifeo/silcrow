//! A draft law or clause, written with `?`, is declared and listed but owes no marker until a
//! marker names it and `fix` drops the `?`.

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

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn edit(dir: &Path, rel: &str, from: &str, to: &str) {
    let text = read(dir, rel);
    assert!(text.contains(from), "{from:?} not in {text}");
    write(dir, rel, &text.replacen(from, to, 1));
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    String::from_utf8(run(dir, args).get_output().stdout.clone()).unwrap()
}

const NOTE: &str = "docs/decisions/graph.md";
const LIB: &str = "src/lib.rs";

/// A law with two implemented clauses, committed on `main` with its graph closed.
fn closed_tree() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        NOTE,
        "## Runtime without us\n\n**§ +workload The workload fails open.**\n\n- (a) Retry for 30s.\n\n- (b) Never fail closed.\n",
    );
    write(
        root,
        LIB,
        "pub fn run() {\n    // § +workload.a\n    retry();\n}\n\npub fn halt() {\n    // § +workload.b\n    retry();\n}\n\npub fn extra() {\n    retry();\n}\n\nfn retry() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "init"]);
    let id = read(root, NOTE).split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

fn ids(note: &str) -> Vec<String> {
    note.split("<a id=\"")
        .skip(1)
        .map(|rest| rest[..9].to_string())
        .collect()
}

#[test]
fn a_draft_law_and_a_draft_clause_pass_check_with_no_marker_and_are_listed() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let lib = read(root, LIB);
    let note = read(root, NOTE);
    write(
        root,
        NOTE,
        &format!("{note}\n- (c)? Retry with backoff.\n\n- (+)? Log each retry.\n\n**§? +payout A refund is paid within a day.**\n\n- (+) Weekends count.\n"),
    );
    run(root, &["check"]).failure();
    let fixed = stdout(root, &["fix", "--write"]);
    assert!(fixed.contains("MINT +payout"), "{fixed}");
    let note = read(root, NOTE);
    assert!(note.contains("- (d)? Log each retry."), "{note}");
    assert!(note.contains("**§? <a id=\""), "{note}");
    assert!(note.contains("- (a) Weekends count."), "{note}");
    let payout = ids(&note)[1].clone();
    assert_eq!(read(root, LIB), lib, "a draft moves no pin");
    let out = stdout(root, &["check"]);
    assert!(out.contains("Not implemented, not pinned:"), "{out}");
    for line in [
        format!("§ {id}.c Retry with backoff."),
        format!("§ {id}.d Log each retry."),
        format!("§ {payout} A refund is paid within a day."),
        format!("§ {payout}.a Weekends count."),
    ] {
        assert!(out.contains(&line), "{line} in {out}");
    }
    assert!(!out.contains("ERR") && !out.contains("WRN"), "{out}");
    assert!(
        out.contains("0 error(s), 0 warning(s), 4 draft(s)."),
        "{out}"
    );
    run(root, &["check"]).success();
    let listed = stdout(root, &["list", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&listed).unwrap();
    let laws = json["decisions"][0]["laws"].as_array().unwrap();
    assert_eq!(laws[0]["draft"], false);
    assert_eq!(laws[0]["clauses"][2]["draft"], true);
    assert_eq!(laws[1]["draft"], true);
    assert_eq!(
        laws[1]["clauses"][0]["draft"], true,
        "a clause of a draft law"
    );
    let stats = stdout(root, &["stats", "--json"]);
    assert!(stats.contains("\"drafts\": 4"), "{stats}");
    git(root, &["add", "."]);
    git(root, &["commit", "--no-verify", "-m", "drafts"]);
    let log = stdout(root, &["log", &payout]);
    assert!(
        log.contains(&format!("draft  {payout}, {payout}.a")),
        "{log}"
    );
    assert!(log.contains("declare"), "{log}");
}

#[test]
fn a_marker_on_a_draft_fails_and_fix_drops_the_mark() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, NOTE);
    write(
        root,
        NOTE,
        &format!("{note}\n- (c)? Retry with backoff.\n\n**§? +payout A refund is paid within a day.**\n\n- (a) Weekends count.\n\n- (b) Holidays count.\n"),
    );
    run(root, &["fix", "--write"]).success();
    let payout = ids(&read(root, NOTE))[1].clone();
    let pins: Vec<String> = read(root, LIB)
        .lines()
        .filter(|l| l.contains('@'))
        .map(str::to_string)
        .collect();
    edit(
        root,
        LIB,
        "pub fn extra() {\n",
        &format!("pub fn extra() {{\n    // § {id}.c\n    retry();\n    // § end {id}.c\n    // § {payout}.a\n"),
    );
    run(root, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "`{id}.c` names a draft, which owes no marker and is never pinned"
        )))
        .stdout(predicates::str::contains(format!(
            "`{payout}.a` names a draft"
        )))
        .stdout(predicates::str::contains("`silcrow fix`"));
    let fixed = stdout(root, &["fix", "--write"]);
    for action in [
        format!("IMPLEMENT {id}.c"),
        format!("IMPLEMENT {payout}"),
        format!("DRAFT {payout}.b"),
    ] {
        assert!(fixed.contains(&action), "{action} in {fixed}");
    }
    let note = read(root, NOTE);
    assert!(note.contains("- (c) Retry with backoff."), "{note}");
    assert!(note.contains(&format!("**§ <a id=\"{payout}\">")), "{note}");
    assert!(note.contains("- (a) Weekends count."), "{note}");
    assert!(note.contains("- (b)? Holidays count."), "{note}");
    assert_eq!(ids(&note)[1], payout, "dropping the mark moves no id");
    let lib = read(root, LIB);
    for pin in &pins {
        assert!(lib.contains(pin.as_str()), "{pin} kept in {lib}");
    }
    let out = stdout(root, &["check"]);
    assert!(
        out.contains(&format!("§ {payout}.b Holidays count.")),
        "{out}"
    );
    run(root, &["check"]).success();
}

#[test]
fn a_comparing_check_names_a_mark_added_to_a_published_clause_and_a_new_draft() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "work"]);
    let note = read(root, NOTE);
    write(
        root,
        NOTE,
        &format!("{note}\n**§? +payout A refund is paid within a day.**\n"),
    );
    run(root, &["fix", "--write"]).success();
    let payout = ids(&read(root, NOTE))[1].clone();
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!("§ {payout} is a draft")))
        .stdout(predicates::str::contains("did not hold"));
    let review = stdout(root, &["diff", "--md"]);
    assert!(
        review.contains("A draft: it owes no marker and is not pinned."),
        "{review}"
    );
    git(root, &["commit", "--no-verify", "-qam", "payout draft"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["merge", "-q", "--ff-only", "work"]);
    git(root, &["checkout", "-q", "work"]);
    run(root, &["check", "--base", "main"]).success();
    let note = read(root, NOTE);
    write(root, NOTE, &format!("{note}\n- (+)? Weekends count.\n"));
    run(root, &["fix", "--write"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {payout}.a is a draft"
        )));
    git(root, &["checkout", "-q", "--", NOTE]);
    run(root, &["check", "--base", "main"]).success();
    edit(root, NOTE, "- (b) Never", "- (b)? Never");
    let lib = read(root, LIB);
    let marker = lib
        .lines()
        .find(|l| l.contains(&format!("§ {id}.b@")))
        .unwrap()
        .to_string();
    edit(root, LIB, &format!("{marker}\n"), "");
    run(root, &["check"]).success();
    run(root, &["check", "--base", "main"])
        .success()
        .stdout(predicates::str::contains(format!(
            "§ {id}.b owed its markers at"
        )))
        .stdout(predicates::str::contains("makes it a draft"));
    let review = stdout(root, &["diff", "--md"]);
    assert!(
        review.contains(&format!("§ {id}: made a draft")),
        "{review}"
    );
    assert!(
        review.contains("Made a draft: it owes no marker and is not pinned."),
        "{review}"
    );
    let json = stdout(root, &["diff", "--json"]);
    assert!(json.contains("\"kind\": \"draft\""), "{json}");
}

#[test]
fn dropping_a_mark_with_its_markers_names_them_as_added_and_reads_in_diff() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, NOTE);
    write(root, NOTE, &format!("{note}\n- (c)? Retry with backoff.\n"));
    run(root, &["check"]).success();
    git(root, &["commit", "--no-verify", "-qam", "draft"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    edit(
        root,
        LIB,
        "pub fn extra() {\n",
        &format!("pub fn extra() {{\n    // § {id}.c\n"),
    );
    run(root, &["fix", "--write"]).success();
    assert!(read(root, NOTE).contains("- (c) Retry with backoff."));
    run(root, &["check"]).success();
    let named = stdout(root, &["check", "--base", "main"]);
    assert!(
        named.contains(&format!("§ {id}.c carries a pin"))
            && named.contains("it was added.")
            && named.contains("1 change(s) named."),
        "{named}"
    );
    let review = stdout(root, &["diff", "--md"]);
    assert!(review.contains(&format!("### {id}.c: new")), "{review}");
    assert!(
        review.contains("No longer a draft: it owes its markers."),
        "{review}"
    );
}

#[test]
fn an_adoption_of_a_draft_owes_nothing_while_it_stays_a_draft() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let block = "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph.\n</silcrow>\n";
    write(root, "AGENTS.md", block);
    write(
        root,
        "docs/decisions/money.md",
        "# Money\n\n**§? +round Amounts round half to even.**\n\n- (a) Cents are kept.\n\n**§ +fee A fee is shown before payment.**\n\n- (a) In the currency of the order.\n\n- (b)? Before the cart too.\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn fee() {\n    // § +fee.a\n    show();\n}\n\nfn show() {}\n",
    );
    let shop = root.join("packages/shop");
    write(&shop, "AGENTS.md", block);
    write(
        &shop,
        "docs/decisions/shop.md",
        "# Shop\n\n**§ +cart A cart is kept a week.**\n",
    );
    write(
        &shop,
        "src/lib.rs",
        "pub fn keep() {\n    // § +cart\n    hold();\n}\n\nfn hold() {}\n",
    );
    git(root, &["init", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    run(&shop, &["install", "--write"]).success();
    run(root, &["fix", "--all", "--write"]).success();
    let ids = ids(&read(root, "docs/decisions/money.md"));
    let (round, fee) = (&ids[0], &ids[1]);
    let shop_note = read(&shop, "docs/decisions/shop.md");
    write(
        &shop,
        "docs/decisions/shop.md",
        &format!("{shop_note}\n**§ .:{round}**\n\n**§ .:{fee}.b**\n"),
    );
    run(root, &["check", "--all"]).success();
    edit(root, "docs/decisions/money.md", "**§? <a", "**§ <a");
    run(&shop, &["check"])
        .failure()
        .stdout(predicates::str::contains(format!(
            "§ .:{round}.a has no code marker"
        )))
        .stdout(predicates::str::contains(format!(".:{fee}.b has no code marker")).not());
}

#[test]
fn check_stats_and_list_path_show_each_draft_with_its_age() {
    let (dir, id) = closed_tree();
    let root = dir.path();
    let note = read(root, NOTE);
    write(root, NOTE, &format!("{note}\n- (c)? Retry with backoff.\n"));
    run(root, &["check"])
        .success()
        .stdout(predicates::str::contains(format!(
            ": (not committed) § {id}.c Retry with backoff."
        )));
    git(root, &["commit", "--no-verify", "-qam", "draft"]);
    let out = stdout(root, &["check"]);
    let today = String::from_utf8(
        std::process::Command::new("git")
            .args(["log", "-1", "--format=%ad", "--date=short"])
            .current_dir(root)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert!(
        out.contains(&format!(": (since {}, ", today.trim()))
            && out.contains(&format!("ago) § {id}.c Retry with backoff.")),
        "{out}"
    );
    let stats: serde_json::Value =
        serde_json::from_str(&stdout(root, &["stats", "--json"])).unwrap();
    assert_eq!(stats["laws"]["total"]["drafts"], 1);
    assert_eq!(stats["laws"]["oldest_draft"]["address"], format!("{id}.c"));
    assert_eq!(stats["laws"]["oldest_draft"]["since"], today.trim());
    let listed: serde_json::Value =
        serde_json::from_str(&stdout(root, &["list", "--json", "--path", "src/lib.rs:3"])).unwrap();
    assert_eq!(listed["drafts"][0]["address"], format!("{id}.c"));
    assert_eq!(listed["drafts"][0]["text"], "Retry with backoff.");
    let unrelated: serde_json::Value = serde_json::from_str(&stdout(
        root,
        &["list", "--json", "--path", "src/lib.rs:12"],
    ))
    .unwrap();
    assert_eq!(unrelated["drafts"], serde_json::json!([]));
}
