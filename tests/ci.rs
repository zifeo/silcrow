//! A `check` in CI compares against the merge-base of the merge target the forge names, names
//! each change a person must see without failing on it, and fails on a target the clone lacks.

use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "--no-verify", "-m", msg]);
}

/// `check` in `dir` under the CI variables of `vars`, every other one of the suite's job unset.
fn check(dir: &Path, vars: &[(&str, &str)], args: &[&str]) -> assert_cmd::assert::Assert {
    let mut com = common::silcrow();
    for (var, value) in vars {
        com.env(var, value);
    }
    com.current_dir(dir).arg("check").args(args).assert()
}

/// A law pinned on `main`, which `origin/main` also names, and a branch `work` that re-pins it.
fn repinned() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        "docs/decisions/fees.md",
        "# Fees\n\n**§ +fee A fee is charged once.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn fee() -> u32 {\n    // § +fee\n    1\n}\n",
    );
    git(root, &["init", "-q", "-b", "main", "--template="]);
    common::silcrow()
        .current_dir(root)
        .args(["install", "--write"])
        .assert()
        .success();
    common::silcrow()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    commit(root, "fees");
    git(root, &["update-ref", "refs/remotes/origin/main", "main"]);
    let main = git(root, &["rev-parse", "main"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    let lib = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    write(root, "src/lib.rs", &lib.replace("    1\n", "    2\n"));
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    common::silcrow()
        .current_dir(root)
        .args(["accept", &id, "--write"])
        .assert()
        .success();
    commit(root, "charge two");
    (dir, main)
}

const NAMED: &str =
    "Changed since the comparison point, named for the person who merges, as the packet above shows:";

#[test]
fn each_forge_variable_names_the_merge_target_and_the_check_names_the_re_pin() {
    let (dir, main) = repinned();
    let root = dir.path();
    for (var, value) in [
        ("GITHUB_BASE_REF", "main"),
        ("CI_MERGE_REQUEST_DIFF_BASE_SHA", main.as_str()),
        ("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "main"),
        ("BITBUCKET_PR_DESTINATION_BRANCH", "main"),
        ("SYSTEM_PULLREQUEST_TARGETBRANCH", "refs/heads/main"),
        ("CHANGE_TARGET", "main"),
        ("BUILDKITE_PULL_REQUEST_BASE_BRANCH", "main"),
        ("CI_COMMIT_TARGET_BRANCH", "main"),
    ] {
        check(root, &[("CI", "true"), (var, value)], &[])
            .success()
            .stdout(predicate::str::starts_with(
                "# Silcrow: 1 change(s) named for the person who merges\n",
            ))
            .stdout(predicate::str::contains(format!(
                "\n# Silcrow review against {main}\n"
            )))
            .stdout(predicate::str::contains("behaviour change accepted"))
            .stdout(predicate::str::contains(NAMED))
            .stdout(predicate::str::contains("it was re-pinned."))
            .stdout(predicate::str::contains(
                "0 error(s), 0 warning(s), 1 change(s) named.",
            ));
    }
}

#[test]
fn the_diff_base_gitlab_names_wins_over_its_target_branch_and_an_empty_variable_is_absent() {
    let (dir, main) = repinned();
    let root = dir.path();
    check(
        root,
        &[
            ("CI", "true"),
            ("CI_MERGE_REQUEST_DIFF_BASE_SHA", main.as_str()),
            ("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "gone"),
        ],
        &[],
    )
    .success()
    .stdout(predicate::str::contains("1 change(s) named."));
    check(
        root,
        &[
            ("CI", "true"),
            ("GITHUB_BASE_REF", ""),
            ("CHANGE_TARGET", "main"),
        ],
        &[],
    )
    .success()
    .stdout(predicate::str::contains("1 change(s) named."));
}

#[test]
fn ci_with_no_merge_target_checks_coherence_and_says_it_compared_nothing() {
    let (dir, _) = repinned();
    let root = dir.path();
    for vars in [
        &[("CI", "true")][..],
        &[("CI", "true"), ("GITHUB_BASE_REF", "")][..],
    ] {
        check(root, vars, &[])
            .success()
            .stdout(predicate::str::contains(
                "CI names no merge target and no `--base` is given: this check compared nothing, and holds the tree to itself alone.",
            ))
            .stdout(predicate::str::contains("Silcrow review").not())
            .stdout(predicate::str::contains("named").not());
    }
}

#[test]
fn a_merge_base_held_without_the_default_branch_fails_and_names_the_fetch() {
    let (dir, main) = repinned();
    let root = dir.path();
    git(root, &["update-ref", "-d", "refs/remotes/origin/main"]);
    git(root, &["branch", "-q", "-D", "main"]);
    check(
        root,
        &[("CI", "true"), ("CI_MERGE_REQUEST_DIFF_BASE_SHA", main.as_str())],
        &[],
    )
    .failure()
    .stderr(predicate::str::contains(
        "a comparing check reads what the default branch `main` held by the comparison point, and this clone holds neither `main` nor `origin/main`. Fetch it, `git fetch origin main`",
    ));
}

#[test]
fn a_merge_target_the_clone_does_not_hold_fails_and_names_the_fetch() {
    let (dir, _) = repinned();
    let root = dir.path();
    check(root, &[("CI", "true"), ("GITHUB_BASE_REF", "release")], &[])
        .failure()
        .stderr(predicate::str::contains(
            "`GITHUB_BASE_REF` names the merge target `release`, and this clone does not hold `origin/release`. Fetch it, `git fetch origin release`, or the whole history, `fetch-depth: 0` for actions/checkout, then run `silcrow check` again.",
        ));
    let sha = "0123456789abcdef0123456789abcdef01234567";
    check(
        root,
        &[("CI", "true"), ("CI_MERGE_REQUEST_DIFF_BASE_SHA", sha)],
        &[],
    )
    .failure()
    .stderr(predicate::str::contains(format!(
        "`CI_MERGE_REQUEST_DIFF_BASE_SHA` names the merge-base {sha}, and this clone does not hold it. Fetch it, `git fetch origin {sha}`"
    )));
}

#[test]
fn base_names_the_point_outside_ci_and_wins_over_the_forge_in_it() {
    let (dir, main) = repinned();
    let root = dir.path();
    check(root, &[], &[])
        .success()
        .stdout(predicate::str::contains("Silcrow review").not())
        .stdout(predicate::str::contains("compared nothing").not());
    check(root, &[], &["--base", "main"])
        .success()
        .stdout(predicate::str::starts_with(
            "# Silcrow: 1 change(s) named for the person who merges\n",
        ))
        .stdout(predicate::str::contains(
            "\n# Silcrow review against main\n",
        ))
        .stdout(predicate::str::contains("1 change(s) named."));
    check(
        root,
        &[("CI", "true"), ("GITHUB_BASE_REF", "release")],
        &["--base", &main],
    )
    .success()
    .stdout(predicate::str::contains("1 change(s) named."));
}

/// A project on `main`, published as `origin/main`, whose block names the public docs, with a
/// plain law and a public promise each with its code and doc marker, then a branch `work`.
fn published_tree() -> (tempfile::TempDir, [String; 2]) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    write(
        root,
        "AGENTS.md",
        "<silcrow docs=\"docs/guide/**/*.md\">\n</silcrow>\n",
    );
    common::silcrow()
        .current_dir(root)
        .args(["install", "--write"])
        .assert()
        .success();
    write(
        root,
        "docs/decisions/fees.md",
        "# Fees\n\n**§ +fee A fee is charged once.**\n\n**§! +cap A fee never passes ten.**\n",
    );
    write(
        root,
        "src/lib.ts",
        "export function fee(total: number): number {\n  // § +fee\n  return total + 1;\n}\n\nexport function cap(total: number): number {\n  // § +cap\n  return Math.min(total, 10);\n}\n",
    );
    write(
        root,
        "docs/guide/fees.md",
        "# Fees\n\n## Cap\n\n<!-- § +cap -->\nA fee never passes ten.\n",
    );
    common::silcrow()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    commit(root, "fees");
    git(root, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    let ids: Vec<String> = note
        .split("id=\"")
        .skip(1)
        .map(|s| s[..9].to_string())
        .collect();
    (dir, [ids[0].clone(), ids[1].clone()])
}

/// A pin whose digest held while what it reads moved, here an erased TypeScript type, names
/// nothing and still prints the packet, and the packet reaches the job summary file.
#[test]
fn a_comparing_check_prints_the_packet_for_a_drift_under_a_stable_digest_and_appends_the_summary() {
    let (dir, _) = published_tree();
    let root = dir.path();
    let lib = fs::read_to_string(root.join("src/lib.ts")).unwrap();
    write(
        root,
        "src/lib.ts",
        &lib.replacen("fee(total: number)", "fee(total: bigint)", 1),
    );
    commit(root, "a type");
    let summary = root.join("summary.md");
    write(root, "summary.md", "Earlier step.\n");
    check(
        root,
        &[
            ("CI", "true"),
            ("GITHUB_BASE_REF", "main"),
            ("GITHUB_STEP_SUMMARY", summary.to_str().unwrap()),
        ],
        &[],
    )
    .success()
    .stdout(predicate::str::contains("# Silcrow review against"))
    .stdout(predicate::str::contains("code changed"))
    .stdout(predicate::str::contains(NAMED).not());
    let written = fs::read_to_string(&summary).unwrap();
    assert!(
        written.starts_with("Earlier step.\n# Silcrow review against"),
        "{written}"
    );
    assert!(written.contains("code changed"), "{written}");
}

/// On GitLab, which names its merge target but has no job summary, `--review-out` writes the
/// packet to a file a job keeps as an artifact, and empties it when nothing is to review.
#[test]
fn a_comparing_check_on_gitlab_writes_the_packet_to_the_review_out_file() {
    let (dir, _) = published_tree();
    let root = dir.path();
    let gitlab = [
        ("CI", "true"),
        ("GITLAB_CI", "true"),
        ("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", "main"),
    ];
    write(root, "silcrow-review.md", "stale\n");
    check(
        root,
        &gitlab,
        &["--all", "--review-out", "silcrow-review.md"],
    )
    .success();
    let written = fs::read_to_string(root.join("silcrow-review.md")).unwrap();
    assert_eq!(written, "", "nothing to review");
    let lib = fs::read_to_string(root.join("src/lib.ts")).unwrap();
    write(
        root,
        "src/lib.ts",
        &lib.replacen("fee(total: number)", "fee(total: bigint)", 1),
    );
    commit(root, "a type");
    let out = check(
        root,
        &gitlab,
        &["--all", "--review-out", "silcrow-review.md"],
    )
    .success();
    let printed = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let written = fs::read_to_string(root.join("silcrow-review.md")).unwrap();
    assert!(written.starts_with("# Silcrow review against"), "{written}");
    assert!(written.contains("code changed"), "{written}");
    assert!(printed.contains(&written), "{printed}\n---\n{written}");
}

/// A new law with its code, a new clause, and a public promise made plain or a plain law made
/// public are each named and shown.
#[test]
fn a_comparing_check_names_a_new_law_a_new_clause_and_each_public_transition() {
    let (dir, [fee, cap]) = published_tree();
    let root = dir.path();
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    // `fee` turns public and takes a clause, `cap` turns plain, and a law is added.
    let note = note
        .replace(
            &format!("**§ <a id=\"{fee}\""),
            &format!("**§! <a id=\"{fee}\""),
        )
        .replace(
            &format!("**§! <a id=\"{cap}\""),
            &format!("**§ <a id=\"{cap}\""),
        )
        .replace(
            "A fee is charged once.**\n",
            "A fee is charged once.**\n\n- (+) A refund returns the fee.\n",
        );
    write(
        root,
        "docs/decisions/fees.md",
        &format!("{note}\n**§ +payout A payout is sent weekly.**\n"),
    );
    let lib = fs::read_to_string(root.join("src/lib.ts")).unwrap();
    write(
        root,
        "src/lib.ts",
        &format!("{lib}\nexport function payout(): string {{\n  // § +payout\n  return \"weekly\";\n}}\n"),
    );
    common::silcrow()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    let lib = fs::read_to_string(root.join("src/lib.ts")).unwrap();
    write(
        root,
        "src/lib.ts",
        &format!(
            "{lib}\nexport function refund(total: number): number {{\n  // § {fee}.a\n  return total - 1;\n}}\n"
        ),
    );
    let guide = fs::read_to_string(root.join("docs/guide/fees.md")).unwrap();
    write(
        root,
        "docs/guide/fees.md",
        &format!("{guide}\n## Charge\n\n<!-- § {fee} -->\nA fee is charged once.\n"),
    );
    common::silcrow()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    commit(root, "a payout, a refund clause and swapped promises");
    let out = check(root, &[], &["--base", "main"]).success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    for named in [
        " is a law main did not hold, a promise the tree adds.".to_string(),
        format!("§ {fee}.a is a clause main did not hold"),
        format!("§ {fee} was a plain law at main, and the tree makes it a public promise"),
        format!("§ {cap} was a public promise at main, and the tree makes it plain"),
        format!("## § {cap}: made plain"),
        "Made a public promise: it owes a documentation marker".to_string(),
    ] {
        assert!(stdout.contains(&named), "{named}\n{stdout}");
    }
}

/// A law pinned on `main` under a block writing `drafts="<value>"`, or omitting it, and a branch
/// `work` that adds a draft law and a draft clause of the pinned law.
fn drafted(value: Option<&str>) -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    let attr = value.map_or(String::new(), |value| format!(" drafts=\"{value}\""));
    write(root, "AGENTS.md", &format!("<silcrow{attr}>\n</silcrow>\n"));
    common::silcrow()
        .current_dir(root)
        .args(["install", "--write"])
        .assert()
        .success();
    write(
        root,
        "docs/decisions/fees.md",
        "# Fees\n\n**§ +fee A fee is charged once.**\n",
    );
    write(
        root,
        "src/lib.rs",
        "pub fn fee() -> u32 {\n    // § +fee\n    1\n}\n",
    );
    common::silcrow()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    commit(root, "fees");
    git(root, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(root, &["checkout", "-q", "-b", "work"]);
    let note = fs::read_to_string(root.join("docs/decisions/fees.md")).unwrap();
    write(
        root,
        "docs/decisions/fees.md",
        &format!("{note}\n- (+)? A fee is waived for staff.\n\n**§? +refund A fee is refunded on request.**\n"),
    );
    common::silcrow()
        .current_dir(root)
        .args(["fix", "--write"])
        .assert()
        .success();
    commit(root, "a spec before its code");
    dir
}

const NOT_IMPLEMENTED: &str = "Not implemented, not pinned:";

/// k4b5m9ywj.b: under `drafts="error"`, a comparing check, by `--base` or by the merge target of
/// the forge, names each draft the tree holds as an error with its age, and fails.
#[test]
fn a_comparing_check_fails_on_each_draft_under_drafts_error() {
    let dir = drafted(Some("error"));
    let root = dir.path();
    for (vars, args) in [
        (&[][..], &["--base", "main"][..]),
        (&[][..], &["--all", "--base", "main"][..]),
        (&[("CI", "true"), ("GITHUB_BASE_REF", "main")][..], &[][..]),
    ] {
        let out = check(root, vars, args).failure();
        let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
        let refused: Vec<&str> = stdout
            .lines()
            .filter(|line| line.contains("is a draft, and `drafts=\"error\"` in the `AGENTS.md` block fails a comparing `check`"))
            .collect();
        assert_eq!(refused.len(), 2, "{args:?}\n{stdout}");
        assert!(
            refused
                .iter()
                .all(|line| line.contains("ERR") && line.contains("(since ")),
            "{stdout}"
        );
        assert!(
            refused
                .iter()
                .any(|line| line.ends_with("Its text: A fee is waived for staff.")),
            "{stdout}"
        );
        assert!(
            refused
                .iter()
                .any(|line| line.ends_with("Its text: A fee is refunded on request.")),
            "{stdout}"
        );
        assert!(!stdout.contains(NOT_IMPLEMENTED), "{stdout}");
        assert!(stdout.contains("2 error(s)"), "{stdout}");
    }
    let out = check(root, &[], &["--base", "main", "--json"]).failure();
    let json: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    assert_eq!(json["counts"]["errors"], 2, "{json}");
    assert_eq!(json["counts"]["drafts"], 0, "{json}");
    let errors: Vec<&serde_json::Value> = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == "error")
        .collect();
    assert_eq!(errors.len(), 2, "{json}");
    assert!(
        errors
            .iter()
            .all(|f| f["path"] == "docs/decisions/fees.md" && f["address"].is_string()),
        "{json}"
    );
}

/// k4b5m9ywj.c, cd5y5pa34.d: under `drafts="error"`, a check with no comparison point, `--all`
/// or under `CI` with no merge target, lists each draft apart and passes.
#[test]
fn a_check_with_no_comparison_point_lists_drafts_apart_under_drafts_error() {
    let dir = drafted(Some("error"));
    let root = dir.path();
    for (vars, args) in [
        (&[][..], &[][..]),
        (&[][..], &["--all"][..]),
        (&[("CI", "true")][..], &["--all"][..]),
    ] {
        let out = check(root, vars, args).success();
        let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
        assert!(stdout.contains(NOT_IMPLEMENTED), "{args:?}\n{stdout}");
        assert!(
            stdout.contains("0 error(s), 0 warning(s), 2 draft(s)"),
            "{stdout}"
        );
        assert!(!stdout.contains("drafts=\"error\"` in the"), "{stdout}");
    }
}

/// k4b5m9ywj.a: `drafts="allow"`, written or omitted, admits a draft in a comparing check, which
/// names each new one for the person who merges and passes.
#[test]
fn a_comparing_check_admits_drafts_under_drafts_allow() {
    for value in [Some("allow"), None] {
        let dir = drafted(value);
        let root = dir.path();
        let out = check(root, &[], &["--base", "main"]).success();
        let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
        assert!(stdout.contains(NOT_IMPLEMENTED), "{value:?}\n{stdout}");
        assert!(
            stdout.contains("0 error(s), 0 warning(s), 2 draft(s)"),
            "{value:?}\n{stdout}"
        );
        assert!(!stdout.contains("drafts=\"error\"` in the"), "{stdout}");
    }
}

/// k4b5m9ywj.a: a `drafts` value other than `allow` and `error` fails `check` and `install`,
/// naming both forms.
#[test]
fn a_drafts_value_other_than_allow_or_error_fails_naming_both() {
    let dir = drafted(None);
    let root = dir.path();
    let agents = fs::read_to_string(root.join("AGENTS.md")).unwrap();
    write(
        root,
        "AGENTS.md",
        &agents.replacen("<silcrow ", "<silcrow drafts=\"warn\" ", 1),
    );
    for verb in [&["check"][..], &["install", "--write"][..]] {
        let out = common::silcrow()
            .current_dir(root)
            .args(verb)
            .assert()
            .failure();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.get_output().stdout),
            String::from_utf8_lossy(&out.get_output().stderr)
        );
        assert!(
            text.contains("`drafts=\"warn\"` is neither `allow` nor `error`")
                && text.contains("`drafts=\"allow\"`")
                && text.contains("`drafts=\"error\"`"),
            "{verb:?}: {text}"
        );
    }
}
