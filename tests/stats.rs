use assert_cmd::Command;
use serde_json::Value;
use std::fs;
use tempfile::tempdir;

mod common;

fn com() -> Command {
    let mut com = common::silcrow();
    com.env_remove("CI");
    com
}

const PAY: &str = "const LIMIT: u32 = 5;

fn helper(x: u32) -> u32 {
    x + LIMIT
}

pub fn pay(x: u32) -> u32 {\n    // § abcdefgh1@00000
    helper(x)
}

pub fn other(x: u32) -> u32 {
    let y = x;\n    // § abcdefgh1.a@00000
    helper(y)
}

pub fn bare() -> u32 {\n    // § abcdefgh1.c
    1
}
";

#[test]
fn stats_counts_laws_pins_and_files() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(
        dir.path().join("AGENTS.md"),
        "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph: silcrow check.\n</silcrow>\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("docs/decisions/pay.md"),
        "**§ abcdefgh1 A refund is paid once.**\n\n- (a) One two three four.\n\n- (b) ~~Struck clause.~~\n\n- (c) Five six.\n\n**§ abcdefgh2 ~~Old law.~~**\n\n- (a) Gone.\n",
    )
    .unwrap();
    fs::write(dir.path().join("src/pay.rs"), PAY).unwrap();
    let out = com()
        .current_dir(dir.path())
        .args(["stats", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stats: Value = serde_json::from_slice(&out).unwrap();

    let total = &stats["laws"]["total"];
    assert_eq!(total["laws"], 2);
    assert_eq!(total["clauses"], 4);
    assert_eq!(total["struck_clauses"], 2);
    assert_eq!(total["active_clauses"], 2);
    assert_eq!(total["words_mean"], 3.0);
    assert_eq!(total["words_max"], 4);
    assert_eq!(total["longest"], "abcdefgh1.a");
    let law_text = "A refund is paid once.One two three four.Five six.";
    assert_eq!(total["bytes"], law_text.len());
    assert_eq!(stats["laws"]["notes"][0]["path"], "docs/decisions/pay.md");

    let pins = &stats["pins"];
    assert_eq!(pins["markers"], 3);
    assert_eq!(pins["pinned"], 2);
    assert_eq!(pins["bare"], 1);
    let law = &pins["laws"][0];
    assert_eq!(law["law"], "abcdefgh1");
    assert_eq!(law["markers"], 3);
    assert_eq!(law["pins"], 2);
    assert_eq!(law["callees_max"], 2);
    assert_eq!(law["callees_mean"], 2.0);
    // Each pin reads the body that holds it, its signature but the name and `pub` its shape
    // leaves out, and `helper` and `LIMIT` whole.
    let at = |s: &str| PAY.find(s).unwrap();
    let span = |from: &str, to: &str| at(to) + to.len() - at(from);
    let helper = span("fn helper", "LIMIT\n}");
    let limit = span("const LIMIT", "5;");
    let pay = span("pub fn pay", "helper(x)\n}") - "pubpay".len();
    let other = span("pub fn other", "helper(y)\n}") - "pubother".len();
    assert_eq!(law["bytes_max"], other + helper + limit);
    assert_eq!(
        law["bytes_mean"],
        ((pay + other + 2 * (helper + limit)) as f64 / 2.0 * 10.0).round() / 10.0
    );
    let top = pins["top_callees"].as_array().unwrap();
    let names: Vec<&str> = top.iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["LIMIT", "helper"]);
    assert!(top.iter().all(|c| c["pins"] == 2));

    assert_eq!(stats["project"]["files"]["rust"], 1);
    assert_eq!(stats["project"]["references_resolved"], 3);
}

#[test]
fn stats_counts_the_clauses_and_sentences_over_sixty_words() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
    fs::write(
        dir.path().join("AGENTS.md"),
        "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph: silcrow check.\n</silcrow>\n",
    )
    .unwrap();
    let words = |n: usize| vec!["word"; n].join(" ");
    fs::write(
        dir.path().join("docs/decisions/pay.md"),
        format!(
            "**§ abcdefgh1 {}.**\n\n- (a) {}.\n\n- (b) {}.\n\n- (c) ~~{}.~~\n",
            words(61),
            words(60),
            words(70),
            words(80)
        ),
    )
    .unwrap();
    let out = com()
        .current_dir(dir.path())
        .args(["stats", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stats: Value = serde_json::from_slice(&out).unwrap();
    let total = &stats["laws"]["total"];
    assert_eq!(total["over_word_limit"], 2);
    assert_eq!(total["words_max"], 70);
    assert_eq!(total["longest"], "abcdefgh1.b");
}

fn git(dir: &std::path::Path, date: &str, args: &[&str]) {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

const NOTE: &str = "**§ aaaaaaaa1 A refund is paid once.**

- (a) Span clause.

- (b) Prefix clause.

- (c) Callee clause.

- (d) Import clause.

**§ bbbbbbbb2 A refund is logged.**
";

/// The code of the scripted history. Each part is replaced on its own, so one commit edits one.
const CODE: &str = "mod helper;
IMPORT

pub fn span_fn(x: u32) -> u32 {\n    // § aaaaaaaa1.a@0000a
    SPAN
}

pub fn prefix_fn(x: u32) -> u32 {
    PREFIX
    if y > 1 {\n        // § aaaaaaaa1.b@0000b
        return y + 1;
    }
    y
}

pub fn callee_fn(x: u32) -> u32 {\n    // § aaaaaaaa1.c@0000c
    local(x)
}

fn local(x: u32) -> u32 {
    CALLEE
}

pub fn import_fn(x: u32) -> u32 {\n    // § aaaaaaaa1.d@0000d
    step(x)
}

pub fn log_fn(x: u32) -> u32 {\n    // § bbbbbbbb2@aaaaa
    x
}
";

fn code(span: &str, prefix: &str, callee: &str, import: &str, digests: [&str; 4]) -> String {
    let mut text = CODE
        .replace("SPAN", span)
        .replace("PREFIX", prefix)
        .replace("CALLEE", callee)
        .replace("IMPORT", import);
    for (slot, digest) in ["@0000a", "@0000b", "@0000c", "@0000d"].iter().zip(digests) {
        text = text.replace(slot, &format!("@{digest}"));
    }
    text
}

/// A history of seven commits over three ISO weeks: a declaration, a span edit with a test, a
/// prefix, a callee and an import edit, a remint of the law, and an edit under no marker.
fn scripted_history(root: &std::path::Path) {
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let commit = |date: &str, msg: &str| {
        git(root, date, &["add", "-A"]);
        git(root, date, &["commit", "-q", "-m", msg]);
    };
    git(
        root,
        "2026-01-05T12:00:00Z",
        &["init", "-q", "-b", "main", "--template="],
    );
    write(
        "AGENTS.md",
        "<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\">\n</silcrow>\n",
    );
    write("docs/decisions/pay.md", NOTE);
    write("src/helper.rs", "pub fn step(x: u32) -> u32 {\n    x\n}\n");
    write("src/free.rs", "pub fn free() -> u32 {\n    1\n}\n");
    let (span, prefix, callee, import) = ("x + 1", "let y = x * 2;", "x + 3", "use helper::step;");
    let pins = ["aaaaa", "aaaaa", "aaaaa", "aaaaa"];
    write("src/lib.rs", &code(span, prefix, callee, import, pins));
    commit("2026-01-05T12:00:00Z", "declare");

    let pins = ["bbbbb", "aaaaa", "aaaaa", "aaaaa"];
    write("src/lib.rs", &code("x + 10", prefix, callee, import, pins));
    write(
        "tests/pay.rs",
        "#[test]\nfn pays_once() {\n    // § aaaaaaaa1.a@ccccc\n    assert_eq!(2, 2);\n}\n",
    );
    commit("2026-01-06T12:00:00Z", "span edit with its test");

    let pins = ["bbbbb", "bbbbb", "aaaaa", "aaaaa"];
    let prefix = "let y = x * 3;";
    write("src/lib.rs", &code("x + 10", prefix, callee, import, pins));
    commit("2026-01-12T12:00:00Z", "prefix edit");

    let pins = ["bbbbb", "bbbbb", "bbbbb", "aaaaa"];
    write("src/lib.rs", &code("x + 10", prefix, "x + 4", import, pins));
    let note = |f: &str| {
        NOTE.replace(
            "- (d) Import clause.\n",
            &format!("- (d) Import clause.\n\n- (e) Never re-pinned.\n\n- (f) {f}\n"),
        )
    };
    write("docs/decisions/pay.md", &note("Struck later."));
    commit("2026-01-13T12:00:00Z", "callee edit and two new clauses");

    let import = "use crate::helper::step;";
    let pins = ["bbbbb", "bbbbb", "bbbbb", "bbbbb"];
    write("src/lib.rs", &code("x + 10", prefix, "x + 4", import, pins));
    write("docs/decisions/pay.md", &note("~~Struck later.~~"));
    commit("2026-01-14T12:00:00Z", "import edit and a struck clause");

    write(
        "docs/decisions/pay.md",
        &note("~~Struck later.~~").replace(
            "**§ aaaaaaaa1 A refund is paid once.**",
            "**§ cccccccc3 A refund is paid exactly once.**",
        ),
    );
    let text =
        code("x + 10", prefix, "x + 4", import, ["ddddd"; 4]).replace("aaaaaaaa1", "cccccccc3");
    write("src/lib.rs", &text);
    write(
        "tests/pay.rs",
        "#[test]\nfn pays_once() {\n    // § cccccccc3.a@eeeee\n    assert_eq!(2, 2);\n}\n",
    );
    commit("2026-01-19T12:00:00Z", "remint the law");

    write("src/free.rs", "pub fn free() -> u32 {\n    2\n}\n");
    commit("2026-01-20T12:00:00Z", "an edit under no marker");
}

fn history(root: &std::path::Path, args: &[&str]) -> Value {
    let out = com()
        .current_dir(root)
        .args(["stats", "--history", "--json"])
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    serde_json::from_slice(&out).unwrap()
}

#[test]
fn history_counts_each_repin_under_its_cause_and_how_it_was_settled() {
    let dir = tempdir().unwrap();
    scripted_history(dir.path());
    let stats = history(dir.path(), &[]);
    assert_eq!(stats["range"]["commits"], 7);
    let address = |id: &str| -> Value {
        stats["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["address"] == id)
            .unwrap_or_else(|| panic!("{id} in {stats:#}"))
            .clone()
    };
    for (id, cause, with_test, neither) in [
        ("cccccccc3.a", "span", 1, 0),
        ("cccccccc3.b", "prefix", 0, 1),
        ("cccccccc3.c", "callee", 0, 1),
        ("cccccccc3.d", "import", 0, 1),
    ] {
        let counts = address(id);
        assert_eq!(counts["repins"], 2, "{id}: {counts:#}");
        assert_eq!(counts["causes"][cause], 1, "{id}: {counts:#}");
        assert_eq!(counts["causes"]["remint"], 1, "{id}: {counts:#}");
        assert_eq!(counts["with_test"], with_test, "{id}: {counts:#}");
        assert_eq!(counts["neither"], neither, "{id}: {counts:#}");
    }
    assert_eq!(stats["addresses"].as_array().unwrap().len(), 4);
    let total = &stats["total"];
    assert_eq!(total["repins"], 8);
    assert_eq!(total["causes"]["remint"], 4);
    assert_eq!(total["with_test"], 1);
    assert_eq!(total["neither"], 3);
    assert_eq!(
        stats["never_repinned"],
        serde_json::json!(["cccccccc3.e", "bbbbbbbb2"])
    );
    assert_eq!(
        stats["false_positive_floor"],
        serde_json::json!({"repins": 4, "unedited": 0, "percent": 0.0}),
        "each re-pin other than a remint followed an edit of code: {stats:#}"
    );
}

#[test]
fn history_totals_each_iso_week() {
    let dir = tempdir().unwrap();
    scripted_history(dir.path());
    let stats = history(dir.path(), &[]);
    let weeks = stats["weeks"].as_array().unwrap();
    let names: Vec<&str> = weeks.iter().map(|w| w["week"].as_str().unwrap()).collect();
    assert_eq!(names, ["2026-W02", "2026-W03", "2026-W04"]);
    let [first, second, third] = &weeks[..] else {
        unreachable!()
    };
    assert_eq!(first["commits"], 2);
    assert_eq!(first["governed_commits"], 2);
    assert_eq!(first["laws_added"], 2);
    assert_eq!(first["clauses_added"], 4);
    assert_eq!(first["markers_added"], 6);
    assert_eq!(first["repins"]["span"], 1);
    assert_eq!(second["commits"], 3);
    assert_eq!(second["governed_commits"], 3);
    assert_eq!(second["clauses_added"], 2);
    assert_eq!(second["clauses_struck"], 1);
    assert_eq!(second["laws_struck"], 0);
    for cause in ["prefix", "callee", "import"] {
        assert_eq!(second["repins"][cause], 1, "{cause}: {second:#}");
    }
    assert_eq!(third["commits"], 2);
    assert_eq!(third["governed_commits"], 1);
    assert_eq!(third["repins"]["remint"], 4);
    assert_eq!(third["markers_added"], 0);
    assert_eq!(third["laws_added"], 0);

    let since = history(dir.path(), &["--since", "2026-01-18"]);
    assert_eq!(since["range"]["commits"], 2);
    assert_eq!(since["weeks"].as_array().unwrap().len(), 1);
}

#[test]
fn history_json_holds_every_section_and_an_empty_range_counts_nothing() {
    let dir = tempdir().unwrap();
    scripted_history(dir.path());
    let stats = history(dir.path(), &["HEAD..HEAD"]);
    let keys: Vec<&String> = stats.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "addresses",
            "false_positive_floor",
            "never_repinned",
            "overhead",
            "range",
            "total",
            "weeks"
        ]
    );
    assert_eq!(stats["range"]["rev"], "HEAD..HEAD");
    assert_eq!(stats["range"]["commits"], 0);
    assert_eq!(stats["addresses"], serde_json::json!([]));
    assert_eq!(stats["weeks"], serde_json::json!([]));
    assert_eq!(stats["total"]["repins"], 0);
    let causes: Vec<&String> = stats["total"]["causes"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(
        causes,
        ["callee", "import", "other", "prefix", "remint", "span", "text", "unread"]
    );
    // An empty range re-pinned nothing, so every law and clause of the tree is listed.
    assert_eq!(
        stats["never_repinned"],
        serde_json::json!([
            "cccccccc3",
            "cccccccc3.a",
            "cccccccc3.b",
            "cccccccc3.c",
            "cccccccc3.d",
            "cccccccc3.e",
            "bbbbbbbb2"
        ])
    );
    let rust = stats["overhead"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["language"] == "rust")
        .unwrap()
        .clone();
    assert_eq!(rust["files"], 4);
    assert_eq!(rust["marker_lines"], 6);
    assert_eq!(rust["end_lines"], 0);
    let code = rust["code_lines"].as_u64().unwrap();
    assert_eq!(
        rust["percent"],
        ((6.0 / code as f64) * 1000.0).round() / 10.0
    );
}

/// Coverage counts, per language and kind, the non-blank lines, those a span holds and those a
/// pin reads, with test code apart, and the markers per active law.
#[test]
fn stats_counts_the_lines_spans_hold_and_pins_read() {
    let lib = "const LIMIT: u32 = 5;

fn helper(x: u32) -> u32 {
    x + LIMIT
}

pub fn pay(x: u32) -> u32 {\n    // § abcdefgh1@00000
    helper(x)
}

pub fn free() -> u32 {
    let unread = 2;
    unread
}

#[cfg(test)]
mod tests {
    #[test]
    fn t() {
        assert_eq!(super::free(), 2);
    }
}
";
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::create_dir_all(dir.path().join("tests")).unwrap();
    fs::write(
        dir.path().join("AGENTS.md"),
        "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph: silcrow check.\n</silcrow>\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("docs/decisions/pay.md"),
        "**§ abcdefgh1 A refund is paid once.**\n\n**§? abcdefgh2 A refund is paid in any currency.**\n\n**§ abcdefgh3 ~~Old law.~~**\n",
    )
    .unwrap();
    fs::write(dir.path().join("src/lib.rs"), lib).unwrap();
    fs::write(
        dir.path().join("tests/pay.rs"),
        "#[test]\nfn pays() {\n    assert_eq!(1, 1);\n}\n",
    )
    .unwrap();
    let out = com()
        .current_dir(dir.path())
        .args(["stats", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stats: Value = serde_json::from_slice(&out).unwrap();
    let coverage = &stats["coverage"];
    // One marker over the one law that is neither struck nor a draft.
    assert_eq!(coverage["markers_per_law"], 1.0);
    let rows = coverage["rows"].as_array().unwrap();
    let row = |lang: &str, kind: &str| {
        rows.iter()
            .find(|r| r["language"] == lang && r["kind"] == kind)
            .unwrap_or_else(|| panic!("no {lang} {kind} row in {rows:?}"))
    };
    let lines = |text: &str| text.lines().filter(|l| !l.trim().is_empty()).count();
    let (source, test) = (row("rust", "source"), row("rust", "test"));
    let tests_mod = lines(&lib[lib.find("mod tests").unwrap()..]);
    assert_eq!(
        source["lines"].as_u64().unwrap() + test["lines"].as_u64().unwrap(),
        (lines(lib) + 4) as u64
    );
    assert!(test["lines"].as_u64().unwrap() >= (tests_mod + 4) as u64);
    assert_eq!(test["zoned"], 0);
    assert_eq!(test["read"], 0);
    // The span holds the marker and the call, the pin reads the signature and the callees too,
    // and `free` is under no pin.
    let (zoned, read) = (
        source["zoned"].as_u64().unwrap(),
        source["read"].as_u64().unwrap(),
    );
    assert!(zoned >= 2, "{source}");
    assert!(read > zoned, "{source}");
    let free = lines(&lib[lib.find("pub fn free").unwrap()..lib.find("#[cfg(test)]").unwrap()]);
    assert!(
        read <= source["lines"].as_u64().unwrap() - free as u64,
        "{source}"
    );
    assert_eq!(row("code", "source")["lines"], source["lines"]);
}

/// Coverage counts test code by each language's convention, or by the `tests` list of the
/// block when it names one.
#[test]
fn coverage_reads_test_code_by_convention_or_by_the_tests_list() {
    let rows = |agents: &str| {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("app")).unwrap();
        fs::create_dir_all(dir.path().join("spec")).unwrap();
        fs::write(dir.path().join("AGENTS.md"), agents).unwrap();
        fs::write(dir.path().join("app/pay.py"), "def pay(x):\n    return x\n").unwrap();
        fs::write(
            dir.path().join("app/test_pay.py"),
            "def test_pay():\n    assert pay(1) == 1\n    assert pay(2) == 2\n",
        )
        .unwrap();
        fs::write(dir.path().join("spec/pay.py"), "def check():\n    pass\n").unwrap();
        let out = com()
            .current_dir(dir.path())
            .args(["stats", "--json"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let stats: Value = serde_json::from_slice(&out).unwrap();
        stats["coverage"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["language"] == "python")
            .map(|r| {
                format!(
                    "{} {} {}",
                    r["language"].as_str().unwrap(),
                    r["kind"].as_str().unwrap(),
                    r["lines"]
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        rows("<silcrow>\n</silcrow>\n"),
        ["python source 4", "python test 3"]
    );
    assert_eq!(
        rows("<silcrow tests=\"spec/**\">\n</silcrow>\n"),
        ["python source 5", "python test 2"]
    );
}

#[test]
fn coverage_leaves_out_the_decision_notes_and_agents_md() {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
    fs::write(
        dir.path().join("AGENTS.md"),
        "<silcrow>\n</silcrow>\n\nRules.\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("docs/decisions/fees.md"),
        "# Fees\n\n**§ +fee A fee is charged once.**\n",
    )
    .unwrap();
    fs::write(dir.path().join("README.md"), "# Pay\n\nIt pays.\n").unwrap();
    let out = com()
        .current_dir(dir.path())
        .args(["stats", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stats: Value = serde_json::from_slice(&out).unwrap();
    let markdown: Vec<u64> = stats["coverage"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["language"] == "markdown")
        .map(|r| r["lines"].as_u64().unwrap())
        .collect();
    assert_eq!(markdown, [2]);
}

/// A scheme migration that a merge brings, whose own commit also edits other code, counts each
/// pin it re-minted as a remint: nothing those pins read moved, and the recorded scheme did. A
/// callee that changed only the digest of a marker inside it moved nothing. A re-pin that moved
/// nothing it reads, with no scheme move, still counts as another read.
#[test]
fn history_counts_a_scheme_migration_a_merge_brings_as_a_remint() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let lib = |a: &str, b: &str| {
        format!(
            "pub fn caller(x: u32) -> u32 {{\n    // § aaaaaaaa1.a@{a}\n    helper(x)\n}}\n\nfn helper(x: u32) -> u32 {{\n    let y = x + 1;\n    // § aaaaaaaa1.b@{b}\n    let z = y * 2;\n    // § end aaaaaaaa1.b\n    z\n}}\n"
        )
    };
    let commit = |date: &str, msg: &[&str]| {
        git(root, date, &["add", "-A"]);
        let mut args = vec!["commit", "-q"];
        for part in msg {
            args.extend(["-m", part]);
        }
        git(root, date, &args);
    };
    git(
        root,
        "2026-01-05T12:00:00Z",
        &["init", "-q", "-b", "main", "--template="],
    );
    let block = |scheme: &str| {
        format!("<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\" scheme=\"{scheme}\">\n</silcrow>\n")
    };
    write("AGENTS.md", &block("24"));
    write(
        "docs/decisions/pay.md",
        "**§ aaaaaaaa1 A refund is paid once.**\n\n- (a) Caller clause.\n\n- (b) Helper clause.\n",
    );
    write("src/lib.rs", &lib("aaaaa", "aaaaa"));
    write("src/other.rs", "pub fn other() -> u32 {\n    1\n}\n");
    commit("2026-01-05T12:00:00Z", &["declare"]);

    write("src/lib.rs", &lib("aaaaa", "ccccc"));
    commit("2026-01-06T12:00:00Z", &["a digest by hand"]);

    git(
        root,
        "2026-01-07T12:00:00Z",
        &["checkout", "-q", "-b", "migrate"],
    );
    write("AGENTS.md", &block("25"));
    write("src/lib.rs", &lib("bbbbb", "ddddd"));
    write("src/other.rs", "pub fn other() -> u32 {\n    2\n}\n");
    commit("2026-01-07T12:00:00Z", &["migrate to scheme 25"]);
    git(root, "2026-01-08T12:00:00Z", &["checkout", "-q", "main"]);
    write("src/free.rs", "pub fn free() -> u32 {\n    1\n}\n");
    commit("2026-01-08T12:00:00Z", &["an edit under no marker"]);
    git(
        root,
        "2026-01-09T12:00:00Z",
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            "merge the migration",
            "migrate",
        ],
    );

    let stats = history(root, &[]);
    assert_eq!(stats["range"]["commits"], 4, "{stats:#}");
    let address = |id: &str| -> Value {
        stats["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["address"] == id)
            .unwrap_or_else(|| panic!("{id} in {stats:#}"))
            .clone()
    };
    let a = address("aaaaaaaa1.a");
    assert_eq!(a["repins"], 1, "{a:#}");
    assert_eq!(a["causes"]["remint"], 1, "{a:#}");
    let b = address("aaaaaaaa1.b");
    assert_eq!(b["repins"], 2, "{b:#}");
    assert_eq!(b["causes"]["other"], 1, "{b:#}");
    assert_eq!(b["causes"]["remint"], 1, "{b:#}");
    assert_eq!(stats["total"]["neither"], 1, "{stats:#}");
}

/// A re-pin that only a marker cut out of its span counts toward the floor of the
/// false-positive rate; one whose marker moved onto other code, one that followed a code edit,
/// and one whose new marker cut out code that changed with it do not.
#[test]
fn history_counts_a_repin_no_edit_of_what_it_reads_caused_as_the_false_positive_floor() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let write = |rel: &str, text: &str| {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let commit = |date: &str, msg: &str| {
        git(root, date, &["add", "-A"]);
        git(root, date, &["commit", "-q", "-m", msg]);
    };
    let lib = |pay: &str, other: &str| {
        format!(
            "pub fn pay(x: u32) -> u32 {{\n{pay}}}\n\npub fn other(x: u32) -> u32 {{\n{other}}}\n\nfn log(_y: u32) {{}}\n"
        )
    };
    git(
        root,
        "2026-01-05T12:00:00Z",
        &["init", "-q", "-b", "main", "--template="],
    );
    write(
        "AGENTS.md",
        "<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\">\n</silcrow>\n",
    );
    write(
        "docs/decisions/pay.md",
        "**§ aaaaaaaa1 A refund is paid once.**\n\n- (a) Pay clause.\n\n- (b) Log clause.\n",
    );
    write(
        "src/lib.rs",
        &lib(
            "    // § aaaaaaaa1.a@aaaaa\n    let y = x + 1;\n    log(y);\n    y\n",
            "    x * 2\n",
        ),
    );
    commit("2026-01-05T12:00:00Z", "declare");

    let cut = "    // § aaaaaaaa1.a@bbbbb\n    let y = x + 1;\n    // § one aaaaaaaa1.b@ccccc\n    log(y);\n    y\n";
    write("src/lib.rs", &lib(cut, "    x * 2\n"));
    commit("2026-01-06T12:00:00Z", "a marker cuts the log out");

    let unmarked = cut.replace("    // § aaaaaaaa1.a@bbbbb\n", "");
    write(
        "src/lib.rs",
        &lib(&unmarked, "    // § aaaaaaaa1.a@ddddd\n    x * 2\n"),
    );
    commit("2026-01-07T12:00:00Z", "the marker moves onto other code");

    write(
        "src/lib.rs",
        &lib(&unmarked, "    // § aaaaaaaa1.a@eeeee\n    x * 3\n"),
    );
    commit("2026-01-08T12:00:00Z", "a code edit");

    let pay = unmarked.replace("    // § one aaaaaaaa1.b@ccccc\n", "");
    write(
        "src/lib.rs",
        &lib(
            &pay,
            "    // § aaaaaaaa1.a@ggggg\n    let z = x;\n    // § one aaaaaaaa1.b@fffff\n    z * 4\n",
        ),
    );
    commit(
        "2026-01-08T13:00:00Z",
        "a marker cuts out a line that changed with it",
    );

    let stats = history(root, &[]);
    assert_eq!(
        stats["false_positive_floor"],
        serde_json::json!({"repins": 5, "unedited": 1, "percent": 20.0}),
        "{stats:#}"
    );
    assert_eq!(stats["weeks"][0]["unedited"], 1, "{stats:#}");
    let table = com()
        .current_dir(root)
        .args(["stats", "--history"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let table = String::from_utf8(table).unwrap();
    assert!(
        table.contains("False-positive floor: 1 of 5 re-pins other than remints (20.0%)"),
        "{table}"
    );
}

/// A file whose text holds the byte that opens each commit of the walk, as a protobuf fixture
/// git reads as text does, splits no commit.
#[test]
fn history_reads_a_patch_that_holds_the_record_byte() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    scripted_history(root);
    fs::write(
        root.join("src/fixture.bin"),
        "\u{1}\u{2}\u{1a}\u{5}\n\u{1}abc\n",
    )
    .unwrap();
    git(root, "2026-01-21T12:00:00Z", &["add", "-A"]);
    git(
        root,
        "2026-01-21T12:00:00Z",
        &["commit", "-q", "-m", "a fixture"],
    );
    let stats = history(root, &[]);
    assert_eq!(stats["range"]["commits"], 8, "{stats:#}");
    assert_eq!(stats["total"]["repins"], 8, "{stats:#}");
}
