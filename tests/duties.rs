//! What a law owes: a marker in a file the `code` list matches, and for a public promise, a law
//! written `§!`, one in a file the `docs` list matches.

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

const LAW: &str = "# Fees\n\n**§ +fee A fee is charged once.**\n";

const PUBLIC: &str = "# Fees\n\n**§! +fee A fee is charged once.**\n";

const CODE: &str = "pub fn charge(total: u32) -> u32 {\n    // § +fee\n    total + 1\n}\n";

/// A project whose block carries `attrs`, one law, and its marker in `code_at`.
fn tree(attrs: &str, code_at: &str) -> tempfile::TempDir {
    note_tree(attrs, LAW, code_at)
}

/// A project whose block carries `attrs`, the law `note` declares, and its marker in `code_at`.
fn note_tree(attrs: &str, note: &str, code_at: &str) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    install(dir.path(), attrs);
    write(dir.path(), "docs/decisions/fees.md", note);
    write(dir.path(), code_at, CODE);
    run(dir.path(), &["fix", "--write"]).success();
    dir
}

fn law_id(dir: &Path) -> String {
    let note = fs::read_to_string(dir.join("docs/decisions/fees.md")).unwrap();
    note.split("id=\"").nth(1).unwrap()[..9].to_string()
}

#[test]
fn a_marker_pays_the_code_duty_only_in_a_file_the_code_glob_matches() {
    let dir = tree(" code=\"src/**\"", "scripts/fee.rs");
    let id = law_id(dir.path());
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id} has no code marker (`// § {id}` in a file the `code` list `src/**` matches)"
        )));
    let dir = tree(" code=\"src/**\"", "src/fee.rs");
    run(dir.path(), &["check"]).success();
    let dir = tree("", "scripts/fee.rs");
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_marker_in_test_code_fails_under_error_warns_under_warn_and_pays_the_code_duty_under_both_others(
) {
    for at in ["tests/fee.rs", "crates/pay/tests/fee.rs"] {
        for attrs in ["", " test-markers=\"error\""] {
            let dir = tree(attrs, at);
            run(dir.path(), &["check"])
                .failure()
                .stdout(predicate::str::contains(format!(
                    "ERR {at}:2: § {} sits in test code, and a marker there fails `check` under `test-markers=\"error\"`, the default.",
                    law_id(dir.path())
                )));
        }
        let dir = tree(" test-markers=\"warn\"", at);
        run(dir.path(), &["check"])
            .success()
            .stdout(predicate::str::contains(format!(
                "WRN {at}:2: § {} sits in test code, and the `AGENTS.md` block admits it with a warning under `test-markers=\"warn\"`.",
                law_id(dir.path())
            )))
            .stdout(predicate::str::contains("has no code marker").not())
            .stdout(predicate::str::contains("0 error(s), 1 warning(s)"));
        let dir = tree(" test-markers=\"allow\"", at);
        run(dir.path(), &["check"])
            .success()
            .stdout(predicate::str::contains("0 error(s), 0 warning(s)"));
    }
    let gated = "pub fn run() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn charges() {\n        // § +fee\n        assert_eq!(super::fee(1), 2);\n    }\n}\n\nfn fee(total: u32) -> u32 {\n    total + 1\n}\n";
    for (attrs, passes) in [("", false), (" test-markers=\"allow\"", true)] {
        let dir = tempdir().unwrap();
        install(dir.path(), attrs);
        write(dir.path(), "docs/decisions/fees.md", LAW);
        write(dir.path(), "src/lib.rs", gated);
        run(dir.path(), &["fix", "--write"]).success();
        let out = run(dir.path(), &["check"]);
        if passes {
            out.success();
        } else {
            out.failure()
                .stdout(predicate::str::contains("src/lib.rs:7: § "))
                .stdout(predicate::str::contains("sits in test code"));
        }
    }
    for (attr, says) in [
        (
            " test-markers=\"yes\"",
            "`test-markers=\"yes\"` is neither `error`, `warn` nor `allow`",
        ),
        (
            " test-markers=\"Allow\"",
            "`test-markers=\"Allow\"` is neither `error`, `warn` nor `allow`",
        ),
        (
            " test-markers=\"true\"",
            "`test-markers=\"true\"` is neither `error`, `warn` nor `allow`",
        ),
    ] {
        let dir = tree("", "src/fee.rs");
        block(dir.path(), attr);
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(says));
    }
}

#[test]
fn a_test_markers_rule_sets_the_value_for_the_test_files_it_matches() {
    let rules = " test-markers=\"error tests/conformance/**:allow tests/conformance/slow/**:warn\"";
    let dir = tree(rules, "tests/conformance/fee.rs");
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("0 error(s), 0 warning(s)"));
    let dir = tree(rules, "tests/conformance/slow/fee.rs");
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains(
        "admits it with a warning under the `test-markers` rule `tests/conformance/slow/**:warn`",
    ));
    let dir = tree(rules, "tests/unit/fee.rs");
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(
            "sits in test code, and a marker there fails `check` under `test-markers=\"error\"`, the default.",
        ));
    run(dir.path(), &["install", "--write"]).success();
    assert!(fs::read_to_string(dir.path().join("AGENTS.md"))
        .unwrap()
        .contains(rules));
    block(dir.path(), " test-markers=\"error tests/**:never\"");
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(
            "the `test-markers` rule `tests/**:never` is not `<glob>:<value>`",
        ));
}

/// A line that opens like a marker inside a YAML block scalar, a string or a heredoc is text to
/// its grammar, so it fails `check` named by its line instead of pinning nothing.
#[test]
fn a_marker_inside_a_string_fails_naming_its_line() {
    let dir = tree("", "src/fee.rs");
    let id = law_id(dir.path());
    run(dir.path(), &["check"]).success();
    let cases = [
        (
            "ci/vector.yaml",
            format!("x: |\n  # § {id}@abcde\n  .a = 1\n  # § end {id}\n"),
            2,
        ),
        (
            "app/fee.py",
            format!("FIXTURE = \"\"\"\n# § {id}\nx = 1\n\"\"\"\n"),
            2,
        ),
        ("bin/fee.sh", format!("cat <<'EOF'\n# § {id}\nEOF\n"), 2),
        ("shop.toml", format!("note = \"\"\"\n# § {id}\n\"\"\"\n"), 2),
        (
            "conf/fee.k",
            format!("note = \"\"\"\n# § {id}\n\"\"\"\n"),
            2,
        ),
        (
            "templates/_fee.tpl",
            format!("{{{{- define \"fee\" -}}}}\nnote: |\n  # § {id}\n{{{{- end }}}}\n"),
            3,
        ),
        (
            "web/fee.ts",
            format!("export const t = `\n// § {id}\n`;\n"),
            2,
        ),
        (
            "web/fee.php",
            format!("<p>Don't pay twice.</p>\n<?php\n// § {id}@abcde\ncharge(1);\n"),
            3,
        ),
        (
            "app/fee.rb",
            format!("quoted = name =~ /'/\n# § {id}@abcde\ncharge(1)\n"),
            2,
        ),
        ("fee.conf", format!("a = 'x\n# § {id}\n'\n"), 2),
    ];
    for (rel, text, line) in &cases {
        write(dir.path(), rel, text);
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "{rel}:{line}: this line opens like a marker inside a string"
            )));
        fs::remove_file(dir.path().join(rel)).unwrap();
    }
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_marker_in_markdown_outside_docs_fails() {
    for doc in ["docs/architecture.md", "README.md", "notes/design.markdown"] {
        let dir = tree("", "src/fee.rs");
        let id = law_id(dir.path());
        write(
            dir.path(),
            doc,
            &format!("# Design\n\n<!-- § {id} -->\nA fee is charged once.\n"),
        );
        run(dir.path(), &["fix", "--write"]).success();
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "{doc}:3: § {id} sits in Markdown that is neither a decision note nor documentation"
            )));
    }
}

#[test]
fn markdown_never_pays_the_code_duty() {
    let dir = tempdir().unwrap();
    install(dir.path(), " docs=\"docs/**/*.md\"");
    write(dir.path(), "docs/decisions/fees.md", LAW);
    write(
        dir.path(),
        "docs/guide.md",
        "# Fees\n\n<!-- § +fee -->\nA fee is charged once.\n",
    );
    run(dir.path(), &["fix", "--write"]).success();
    let id = law_id(dir.path());
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id} has no code marker"
        )));
}

#[test]
fn a_docs_glob_owes_a_marker_of_every_public_promise_and_an_html_comment_pays_it() {
    let dir = note_tree(" docs=\"website/docs/**/*.html\"", PUBLIC, "src/fee.rs");
    let id = law_id(dir.path());
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id} has no documentation marker (`<!-- § {id} -->` or a comment in a file the `docs` list `website/docs/**/*.html` matches)"
        )));
    write(
        dir.path(),
        "website/docs/fees.html",
        &format!("<main>\n  <section>\n    <!-- § {id} -->\n    <p>A fee is charged once.</p>\n  </section>\n</main>\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("doc 1 verified"));
}

#[test]
fn a_file_the_docs_glob_matches_is_documentation_even_when_code_matches_it() {
    let dir = note_tree(" docs=\"site/**\"", PUBLIC, "site/fee.rs");
    let id = law_id(dir.path());
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id} has no code marker"
        )))
        .stdout(predicate::str::contains("no documentation marker").not());
}

#[test]
fn the_old_names_fail_as_unknown_attributes() {
    for (attrs, says) in [
        (" decisions=\"docs/decisions/**/*.md\"", "`decisions` is not an attribute of the block. The block reads `notes`, `default-branch`,"),
        (" published=\"main\"", "`published` is not an attribute of the block. The block reads `notes`, `default-branch`,"),
    ] {
        let dir = tempdir().unwrap();
        install(dir.path(), "");
        let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        write(
            dir.path(),
            "AGENTS.md",
            &agents.replacen("<silcrow", &format!("<silcrow{attrs}"), 1),
        );
        write(dir.path(), "docs/decisions/fees.md", LAW);
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(says));
    }
}

#[test]
fn install_writes_only_the_scheme_where_every_attribute_is_at_its_default() {
    let dir = tempdir().unwrap();
    install(dir.path(), "");
    let _ = fs::remove_file(dir.path().join("AGENTS.md"));
    run(dir.path(), &["install", "--write"]).success();
    let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert!(
        agents.starts_with(&format!(
            "<silcrow scheme=\"{}\">\n",
            common::binary_scheme()
        )),
        "{agents}"
    );
    write(
        dir.path(),
        "AGENTS.md",
        &agents.replace("<silcrow ", "<silcrow docs=\"site/**/*.html\" "),
    );
    run(dir.path(), &["install", "--write"]).success();
    let kept = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert!(kept.contains("docs=\"site/**/*.html\""), "{kept}");
}

#[test]
fn mentions_are_read_in_the_files_the_docs_glob_matches() {
    let guide = "# Guide\n\nA fee follows § abcdefgh9 here.\n";
    let dir = tree("", "src/fee.rs");
    write(dir.path(), "guide/fees.md", guide);
    run(dir.path(), &["check"]).success();
    let dir = tree(" docs=\"guide/**/*.md\"", "src/fee.rs");
    let id = law_id(dir.path());
    write(
        dir.path(),
        "guide/fees.md",
        &format!("{guide}\n<!-- § {id} -->\nThe fee.\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("guide/fees.md:3"))
        .stdout(predicate::str::contains("never declared"));
}

#[test]
fn diff_calls_a_pin_in_a_docs_file_of_any_type_a_doc_section() {
    let dir = tree(" docs=\"site/**/*.html\"", "src/fee.rs");
    let id = law_id(dir.path());
    let page = |text: &str| {
        format!(
            "<html><body>\n<section>\n<!-- § {id} -->\n<p>{text}</p>\n</section>\n</body></html>\n"
        )
    };
    write(
        dir.path(),
        "site/fees.html",
        &page("A fee is charged once."),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    };
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "base"]);
    let pinned = fs::read_to_string(dir.path().join("site/fees.html")).unwrap();
    write(
        dir.path(),
        "site/fees.html",
        &pinned.replace("charged once", "charged one time"),
    );
    run(dir.path(), &["diff", "--md", "HEAD"])
        .stdout(predicate::str::contains(format!("doc section of {id}")));
}

const NOTE: &str = "docs/decisions/fees.md";

fn words(dir: &Path) -> usize {
    fs::read_to_string(dir.join(NOTE))
        .unwrap()
        .split_whitespace()
        .count()
}

/// Pads the note of `dir` with prose to exactly `total` words.
fn pad_to(dir: &Path, total: usize) {
    let note = fs::read_to_string(dir.join(NOTE)).unwrap();
    let have = words(dir);
    assert!(have <= total, "{have} > {total}");
    let prose = vec!["word"; total - have].join(" ");
    write(dir, NOTE, &format!("{note}\n{prose}\n"));
    assert_eq!(words(dir), total);
}

/// Sets the attribute `attr`, ` name="value"`, in the opening tag: in place of the value the
/// block writes, else before `scheme`, where `install` writes it.
fn block(dir: &Path, attr: &str) {
    let mut agents = fs::read_to_string(dir.join("AGENTS.md")).unwrap();
    let name = attr.trim_start().split('=').next().unwrap();
    let tag_end = agents.find('>').unwrap();
    match agents[..tag_end].find(&format!(" {name}=\"")) {
        Some(at) => {
            let value_end = at + name.len() + 3;
            let close = value_end + agents[value_end..].find('"').unwrap() + 1;
            agents.replace_range(at..close, attr);
        }
        None => {
            let at = agents[..tag_end].find(" scheme=\"").unwrap_or(tag_end);
            agents.insert_str(at, attr);
        }
    }
    write(dir, "AGENTS.md", &agents);
}

#[test]
fn a_note_at_the_default_limit_passes_and_one_word_over_fails() {
    let dir = tree("", "src/fee.rs");
    pad_to(dir.path(), 3000);
    run(dir.path(), &["check"]).success();
    pad_to(dir.path(), 3001);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(
            "docs/decisions/fees.md: the note holds 3001 words of active text, past the limit of 3000 the `note-words` attribute of the `AGENTS.md` block sets. Split it by sub-topic into notes under `docs/decisions/fees/`, a directory of the same name.",
        ));
}

#[test]
fn struck_text_is_outside_the_word_count() {
    let dir = tree("", "src/fee.rs");
    pad_to(dir.path(), 3000);
    let note = fs::read_to_string(dir.path().join(NOTE)).unwrap();
    let words = vec!["word"; 50].join(" ");
    write(
        dir.path(),
        NOTE,
        &format!("{note}\n**§ abcdefgh9 ~~A retired rule {words}.~~**\n\n- (a) ~~Its letter {words}.~~\n"),
    );
    let checked = run(dir.path(), &["check"]);
    let said = String::from_utf8_lossy(&checked.get_output().stdout).to_string();
    assert!(!said.contains("past the limit"), "{said}");
}

#[test]
fn note_words_raises_and_lowers_the_limit() {
    let dir = tree("", "src/fee.rs");
    pad_to(dir.path(), 3500);
    run(dir.path(), &["check"]).failure();
    block(dir.path(), " note-words=\"error:3500\"");
    run(dir.path(), &["install", "--write"]).success();
    let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert!(
        agents.contains(" note-words=\"error:3500\" scheme=\""),
        "{agents}"
    );
    run(dir.path(), &["check"]).success();

    let dir = tree("", "src/fee.rs");
    let at = words(dir.path());
    block(dir.path(), &format!(" note-words=\"error:{at}\""));
    run(dir.path(), &["check"]).success();
    block_set(dir.path(), at - 1);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "the note holds {at} words of active text, past the limit of {}",
            at - 1
        )));
}

fn block_set(dir: &Path, limit: usize) {
    let agents = fs::read_to_string(dir.join("AGENTS.md")).unwrap();
    let start = agents.find(" note-words=\"").unwrap();
    let value = start + " note-words=\"".len();
    let end = value + agents[value..].find('"').unwrap() + 1;
    let mut text = agents.clone();
    text.replace_range(start..end, &format!(" note-words=\"error:{limit}\""));
    write(dir, "AGENTS.md", &text);
}

#[test]
fn a_note_words_value_of_neither_form_fails_and_names_both() {
    for value in ["3000", "0", "-1", "abc", "2.5", "", "warn:", "info:3000"] {
        let dir = tree("", "src/fee.rs");
        block(dir.path(), &format!(" note-words=\"{value}\""));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "`note-words=\"{value}\"` is not a positive integer after `error:` or `warn:`. Write `note-words=\"error:3000\"` to fail a note past 3000 words, or `note-words=\"warn:3000\"` to warn on it."
            )));
    }
}

#[test]
fn a_block_reads_an_omitted_attribute_at_its_default_and_install_adds_none() {
    // § mx2v8eyd9@yfwdr
    let dir = tree("", "src/fee.rs");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    let full = agents.replacen(
        "<silcrow ",
        "<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\" code=\"**/*\" docs=\"\" tests=\"conventions\" test-markers=\"error\" note-words=\"error:3000\" ",
        1,
    );
    write(dir.path(), "AGENTS.md", &full);
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["install", "--write"]).success();
    assert_eq!(
        fs::read_to_string(dir.path().join("AGENTS.md")).unwrap(),
        full
    );
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "every default written"]);
    git(&["checkout", "-q", "-b", "work"]);
    write(dir.path(), "AGENTS.md", &agents);
    run(dir.path(), &["check", "--base", "main"])
        .success()
        .stdout(predicate::str::contains("Silcrow block writes").not());
    run(dir.path(), &["install", "--write"]).success();
    assert_eq!(
        fs::read_to_string(dir.path().join("AGENTS.md")).unwrap(),
        agents
    );
}

#[test]
fn note_words_fails_past_an_error_limit_and_warns_past_a_warn_limit() {
    let past =
        "docs/decisions/fees.md: the note holds 3001 words of active text, past the limit of 3000";
    for (attr, fails) in [("error:3000", true), ("warn:3000", false)] {
        let dir = tree("", "src/fee.rs");
        pad_to(dir.path(), 3001);
        block(dir.path(), &format!(" note-words=\"{attr}\""));
        let out = run(dir.path(), &["check"]);
        if fails {
            out.failure()
                .stdout(predicate::str::contains(format!("ERR {past}")));
        } else {
            out.success()
                .stdout(predicate::str::contains(format!("WRN {past}")));
        }
        run(dir.path(), &["install", "--write"]).success();
        let agents = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        assert!(
            agents.contains(&format!(" note-words=\"{attr}\" scheme=\"")),
            "{agents}"
        );
    }
}

#[test]
fn a_comparing_check_reads_a_change_of_note_words_as_a_change_of_the_block() {
    let dir = tree("", "src/fee.rs");
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "fees"]);
    git(&["checkout", "-q", "-b", "work"]);
    block(dir.path(), " note-words=\"error:4000\"");
    run(dir.path(), &["check", "--base", "main"])
        .success()
        .stdout(predicate::str::contains(
            "the Silcrow block writes `note-words=\"error:4000\"`, and",
        ))
        .stdout(predicate::str::contains(
            "wrote `note-words=\"error:3000\"`",
        ));
}

#[test]
fn a_plain_law_owes_code_alone_and_may_carry_a_documentation_marker() {
    let dir = tree(" docs=\"website/docs/**/*.html\"", "src/fee.rs");
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("documentation marker").not());
    let id = law_id(dir.path());
    write(
        dir.path(),
        "website/docs/fees.html",
        &format!("<main>\n  <section>\n    <!-- § {id} -->\n    <p>A fee is charged once.</p>\n  </section>\n</main>\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("doc 1 verified"));
}

#[test]
fn a_public_promise_fails_while_docs_is_empty_and_its_mark_is_never_hashed() {
    let public = note_tree("", PUBLIC, "src/fee.rs");
    let id = law_id(public.path());
    assert_eq!(id, law_id(tree("", "src/fee.rs").path()));
    let note = fs::read_to_string(public.path().join("docs/decisions/fees.md")).unwrap();
    assert!(
        note.contains(&format!("**§! <a id=\"{id}\">{id}</a> A fee")),
        "{note}"
    );
    run(public.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {id} is a public promise, written `§!`, and the `docs` list of the block is empty"
        )))
        .stdout(predicate::str::contains(
            "Name the public documentation in `docs`",
        ));
}

#[test]
fn a_draft_public_promise_opens_bang_question_and_owes_nothing() {
    let dir = tempdir().unwrap();
    install(dir.path(), "");
    write(
        dir.path(),
        "docs/decisions/fees.md",
        "# Fees\n\n**§!? +fee A fee is charged once.**\n",
    );
    run(dir.path(), &["fix", "--write"]).success();
    let id = law_id(dir.path());
    let note = fs::read_to_string(dir.path().join("docs/decisions/fees.md")).unwrap();
    assert!(note.contains(&format!("**§!? <a id=\"{id}\">")), "{note}");
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains(format!(
            "§ {id} A fee is charged once."
        )));
    write(
        dir.path(),
        "docs/decisions/fees.md",
        &note.replace("**§!? ", "**§?! "),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "the head of § {id} opens `§?!`: a draft public promise opens `§!?`"
        )));
    run(dir.path(), &["fix", "--write"]).success();
    let fixed = fs::read_to_string(dir.path().join("docs/decisions/fees.md")).unwrap();
    assert_eq!(fixed, note);
}
