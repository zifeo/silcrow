use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

/// A CI job skips the hook probe, and these tests read it.
fn run(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    common::silcrow()
        .env_remove("CI")
        .current_dir(dir)
        .args(args)
        .assert()
}

#[test]
fn a_ci_job_probes_no_hook() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    run(root, &["install", "--write"]).success();
    fs::remove_file(root.join(".git/hooks/pre-commit")).unwrap();
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("pre-commit is missing"));
    for ci in ["true", "1"] {
        common::silcrow()
            .env("CI", ci)
            .current_dir(root)
            .args(["check"])
            .assert()
            .success()
            .stdout(predicate::str::contains("pre-commit").not());
        common::silcrow()
            .env("CI", ci)
            .current_dir(root)
            .args(["list"])
            .assert()
            .success()
            .stderr(predicate::str::contains("pre-commit").not());
    }
    common::silcrow()
        .env("CI", "false")
        .current_dir(root)
        .args(["check"])
        .assert()
        .success()
        .stdout(predicate::str::contains("pre-commit is missing"));
}

fn git_cmd(dir: &Path) -> std::process::Command {
    let bin = Path::new(env!("CARGO_BIN_EXE_silcrow")).parent().unwrap();
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(dir)
        .env("PATH", path)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null");
    for var in common::CI_VARS {
        cmd.env_remove(var);
    }
    cmd
}

fn git(dir: &Path, args: &[&str]) {
    let out = git_cmd(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A commit through the installed hooks: its output, stdout then stderr, and whether it passed.
fn commit(dir: &Path, msg: &str) -> (String, bool) {
    let out = git_cmd(dir)
        .args(["commit", "-q", "-m", msg])
        .output()
        .unwrap();
    (
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
        out.status.success(),
    )
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

/// A git repository with Silcrow installed at its root and nothing committed.
fn installed() -> tempfile::TempDir {
    let dir = tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main", "--template="]);
    run(dir.path(), &["install", "--write"]).success();
    dir
}

const LAW: &str = "# N\n\n**§ +pay Pay rounds down.**\n\n- (a) Cents drop.\n";
const CODE: &str = "def pay(x):\n    # § +pay.a\n    return int(x)\n";

/// A repository whose `pay.py` conflicts on line 2 under `op`, `merge` or `rebase`, stopped.
fn conflicted(op: &str) -> tempfile::TempDir {
    let dir = installed();
    let root = dir.path();
    write(root, "pay.py", "def pay(x):\n    return int(x)\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    git(root, &["checkout", "-q", "-b", "other"]);
    write(root, "pay.py", "def pay(x):\n    return round(x)\n");
    git(root, &["commit", "-q", "--no-verify", "-am", "other"]);
    git(root, &["checkout", "-q", "main"]);
    write(root, "pay.py", "def pay(x):\n    return float(x)\n");
    git(root, &["commit", "-q", "--no-verify", "-am", "main"]);
    let out = git_cmd(root).args([op, "other"]).output().unwrap();
    assert!(!out.status.success(), "{op} did not conflict: {out:?}");
    dir
}

#[test]
fn a_verb_that_reads_the_graph_stops_at_an_unresolved_conflict() {
    for (op, name) in [("merge", "a merge"), ("rebase", "a rebase")] {
        let dir = conflicted(op);
        let root = dir.path();
        for args in [
            &["check"][..],
            &["fix", "--write"],
            &["accept", "--drifted"],
            &["list"],
            &["diff"],
        ] {
            run(root, args).failure().stderr(
                predicate::str::contains(format!(
                    "{name} is in progress and left conflicts, so Silcrow reads no tree:\n  pay.py:2: a conflict block opens here\nResolve these conflicts, then run `silcrow check`."
                )),
            );
        }
        write(root, "pay.py", "def pay(x):\n    return int(x)\n");
        run(root, &["check"])
            .failure()
            .stderr(predicate::str::contains(
                "pay.py: git holds it unmerged with no conflict block left in it",
            ));
        git(root, &["add", "pay.py"]);
        run(root, &["check"]).success();
    }
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "notes.md",
        "x\n<<<<<<< HEAD\na\n||||||| base\nb\n=======\nc\n>>>>>>> other\n",
    );
    run(root, &["check"]).failure().stderr(predicate::str::contains(
        "no merge, rebase or cherry-pick is in progress, and the tree holds conflicts, so Silcrow reads no tree:\n  notes.md:2: a conflict block opens here",
    ));
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &format!("{agents}<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> other\n"),
    );
    let at = agents.lines().count() + 1;
    run(root, &["check"])
        .failure()
        .stderr(predicate::str::contains(format!(
            "  AGENTS.md:{at}: a conflict block opens here"
        )));
}

/// A merge stopped on `pay.py`, where both branches re-pinned `<id>.a`: `other` after editing
/// `c`, `main` after editing `edit_main` into `main_line`, under the conflict style `style`.
fn repinned_twice(style: &str, edit_main: &str, main_line: &str) -> (tempfile::TempDir, String) {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(
        root,
        "pay.py",
        "def pay(x):\n    # § +pay.a\n    a = 1\n    b = 2\n    c = 3\n    d = 4\n    return int(x)\n",
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    let note = read(root, "docs/decisions/n.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    let clause = format!("{id}.a");
    git(root, &["checkout", "-q", "-b", "other"]);
    write(
        root,
        "pay.py",
        &read(root, "pay.py").replace("c = 3", "c = 30"),
    );
    run(root, &["accept", &clause, "--write"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "other"]);
    git(root, &["checkout", "-q", "main"]);
    write(
        root,
        "pay.py",
        &read(root, "pay.py").replace(edit_main, main_line),
    );
    run(root, &["accept", &clause, "--write"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "main"]);
    let out = git_cmd(root)
        .args([
            "-c",
            &format!("merge.conflictStyle={style}"),
            "merge",
            "other",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success(), "the merge did not conflict: {out:?}");
    (dir, clause)
}

#[test]
fn fix_writes_bare_a_marker_whose_conflict_is_only_its_digest() {
    for style in ["merge", "diff3"] {
        let (dir, clause) = repinned_twice(style, "return int(x)", "return int(x) + 0");
        let root = dir.path();
        let conflicted = read(root, "pay.py");
        assert!(conflicted.contains("======="), "{style}");
        assert_eq!(
            conflicted.contains("|||||||"),
            style == "diff3",
            "{conflicted}"
        );
        let out = run(root, &["fix", "--write"]).failure();
        let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
        assert!(
            stdout.contains(&format!("  RESOLVE pay.py:2 § {clause}: the two sides of its conflict differ only in this digest")),
            "{style}: {stdout}"
        );
        assert!(
            stdout.contains(&format!(
                "then accept them in one call: `silcrow accept {clause}`."
            )),
            "{style}: {stdout}"
        );
        let stderr = String::from_utf8_lossy(&out.get_output().stderr).to_string();
        assert!(
            stderr.contains("pay.py: git holds it unmerged with no conflict block left in it"),
            "{style}: {stderr}"
        );
        assert_eq!(
            read(root, "pay.py"),
            "def pay(x):\n    # § ".to_string()
                + &clause
                + "\n    a = 1\n    b = 2\n    c = 30\n    d = 4\n    return int(x) + 0\n",
            "{style}"
        );
        git(root, &["add", "pay.py"]);
        run(root, &["fix", "--write"])
            .failure()
            .stdout(predicate::str::contains("accept"));
        run(root, &["accept", &clause, "--write"]).success();
        run(root, &["check"]).success();
    }
}

#[test]
fn fix_leaves_a_conflict_that_also_differs_in_code() {
    for style in ["merge", "diff3"] {
        let (dir, _) = repinned_twice(style, "a = 1", "a = 10");
        let root = dir.path();
        let before = read(root, "pay.py");
        assert!(before.contains("a = 10"), "{style}: {before}");
        run(root, &["fix", "--write"])
            .failure()
            .stdout(predicate::str::contains("RESOLVE").not())
            .stderr(predicate::str::contains(
                "a merge is in progress and left conflicts, so Silcrow reads no tree:\n  pay.py:2: a conflict block opens here",
            ));
        assert_eq!(read(root, "pay.py"), before, "{style}");
    }
}

#[test]
fn pre_commit_warns_on_a_branch_not_shared_and_blocks_once_it_is_shared() {
    let dir = installed();
    let root = dir.path();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "install"]);
    let broken = "def pay(x):\n    # § abcdefgh1\n    return int(x)\n";
    write(root, "pay.py", broken);
    git(root, &["add", "pay.py"]);
    let (out, ok) = commit(root, "on main");
    assert!(!ok, "{out}");
    assert!(out.contains("  ERR [.] pay.py:2: "), "{out}");
    git(root, &["checkout", "-q", "-b", "feature"]);
    let (out, ok) = commit(root, "draft");
    assert!(ok, "{out}");
    assert!(out.contains("  WRN [.] pay.py:2: "), "{out}");
    assert!(!out.contains("ERR"), "{out}");
    assert!(
        out.contains("✗ Graph is broken, each error reported as a warning."),
        "{out}"
    );
    assert!(out.contains("The branch `feature` is not shared"), "{out}");
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    git(root, &["push", "-q", "origin", "feature"]);
    write(root, "pay.py", &format!("{broken}\n# more\n"));
    git(root, &["add", "pay.py"]);
    let (out, ok) = commit(root, "shared");
    assert!(!ok, "{out}");
    assert!(out.contains("  ERR [.] pay.py:2: "), "{out}");
}

#[test]
fn a_merge_or_a_push_never_shares_what_a_branch_not_shared_let_through() {
    let dir = installed();
    let root = dir.path();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "install"]);
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    let (out, ok) = git_through_hooks(root, &["push", "-q", "origin", "main"]);
    assert!(ok, "{out}");
    // A branch that is not shared takes a broken pointer and a provisional law with a warning.
    git(root, &["checkout", "-q", "-b", "feat"]);
    write(
        root,
        "pay.py",
        "def pay(x):\n    # § abcdefgh1\n    return int(x)\n",
    );
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +newlaw A rule nobody minted.**\n",
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "draft");
    assert!(
        ok && out.contains("The branch `feat` is not shared"),
        "{out}"
    );
    // A merge commit into the default branch runs `pre-merge-commit`, which refuses it.
    git(root, &["checkout", "-q", "main"]);
    let (out, ok) = git_through_hooks(root, &["merge", "--no-ff", "-m", "merge feat", "feat"]);
    assert!(!ok, "{out}");
    assert!(out.contains("  ERR [.] pay.py:2: "), "{out}");
    assert!(
        out.contains("`pre-merge-commit` refused the merge"),
        "{out}"
    );
    git(root, &["merge", "--abort"]);
    // A push of the branch onto the default branch is refused.
    let (out, ok) = git_through_hooks(root, &["push", "origin", "feat:main"]);
    assert!(!ok, "{out}");
    assert!(out.contains("`pre-push` refused the push: main"), "{out}");
    assert!(out.contains("+newlaw"), "{out}");
    // A fast-forward runs no hook, and the push of the default branch it moved is refused.
    git(root, &["merge", "-q", "--ff-only", "feat"]);
    let (out, ok) = git_through_hooks(root, &["push", "origin", "main"]);
    assert!(!ok, "{out}");
    assert!(out.contains("pay.py:2"), "{out}");
    git(root, &["reset", "-q", "--hard", "origin/main"]);
    // A new branch shares nothing yet and goes through for review.
    let (out, ok) = git_through_hooks(root, &["push", "-q", "origin", "feat"]);
    assert!(ok, "{out}");
    // Once a remote-tracking ref bears its name, the branch is shared, even after the
    // default branch holds all of it.
    git(root, &["merge", "-q", "--ff-only", "feat"]);
    git(root, &["checkout", "-q", "feat"]);
    write(
        root,
        "pay.py",
        "def pay(x):\n    # § abcdefgh1\n    return int(x) + 0\n",
    );
    git(root, &["add", "pay.py"]);
    let (out, ok) = commit(root, "more");
    assert!(!ok, "{out}");
    assert!(out.contains("  ERR [.] pay.py:2: "), "{out}");
}

#[test]
fn a_commit_with_the_project_agents_md_unstaged_fails_naming_it() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    git(root, &["add", "pay.py", "docs", ".agents"]);
    let (out, ok) = commit(root, "first");
    assert!(!ok, "{out}");
    assert!(
        out.contains("AGENTS.md carries a Silcrow block in the worktree but not in the index"),
        "{out}"
    );
    git(root, &["add", "AGENTS.md"]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
    assert!(!read(root, "pay.py").contains('+'));
    write(root, "api/AGENTS.md", &read(root, "AGENTS.md"));
    write(root, "api/docs/decisions/n.md", LAW);
    write(root, "api/pay.py", CODE);
    git(root, &["add", "api/pay.py", "api/docs"]);
    let (out, ok) = commit(root, "api");
    assert!(!ok, "{out}");
    assert!(
        out.contains("api/AGENTS.md carries a Silcrow block"),
        "{out}"
    );
}

#[test]
fn a_refused_commit_mints_nothing_so_the_next_one_mints_every_pointer() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    git(root, &["add", "-A"]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
    let law = read(root, "docs/decisions/n.md") + "\n**§ +gate A gate holds.**\n";
    write(root, "docs/decisions/n.md", &law);
    write(
        root,
        "gate.py",
        "def gate(x):\n    # § +gate\n    return x > 0\n",
    );
    git(root, &["add", "docs/decisions/n.md"]);
    let (out, ok) = commit(root, "gate");
    assert!(!ok, "{out}");
    assert!(read(root, "docs/decisions/n.md").contains("§ +gate"));
    let staged = git_cmd(root)
        .args(["show", ":docs/decisions/n.md"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&staged.stdout).contains("§ +gate"));
    git(root, &["add", "gate.py"]);
    let (out, ok) = commit(root, "gate");
    assert!(ok, "{out}");
    assert!(!read(root, "docs/decisions/n.md").contains('+'));
    assert!(!read(root, "gate.py").contains('+'));
}

#[test]
fn fix_names_a_provisional_letter_it_writes_by_its_letter_line_only() {
    let dir = installed();
    let root = dir.path();
    let law = "# N\n\n**§ +lim A limit holds.**\n\n| Case | Limit |\n| --- | --- |\n| (+) Card | 500 |\n\n- (+) An item.\n\n**§ +other Another rule holds.**\n\n```\n- (+) Example.\n```\n";
    write(root, "docs/decisions/n.md", law);
    let out = run(root, &["fix", "--write"]).success();
    let out = String::from_utf8_lossy(&out.get_output().stdout).to_string()
        + &String::from_utf8_lossy(&out.get_output().stderr);
    assert!(out.contains("LETTER"), "{out}");
    assert!(!out.contains("provisional letter (+)"), "{out}");
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +lim A limit holds.**\n\n- (+) One.\n",
    );
    let out = run(root, &["fix"]).success();
    let out = String::from_utf8_lossy(&out.get_output().stdout).to_string()
        + &String::from_utf8_lossy(&out.get_output().stderr);
    assert!(out.contains("LETTER"), "{out}");
    assert!(!out.contains("provisional letter (+)"), "{out}");
}

#[test]
fn check_by_hand_warns_on_an_untracked_file_a_pin_reads_that_the_hook_does_not() {
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +pay Pay stays under the cap.**\n",
    );
    write(
        root,
        "pay.py",
        "from util import cap\n\ndef pay(x):\n    # § +pay\n    return x <= cap()\n",
    );
    write(root, "util.py", "def cap():\n    return 500\n");
    write(root, "notes.py", "def f():\n    # § +pay\n    return 1\n");
    run(root, &["fix", "--write"]).success();
    let warned = |rel: &str| predicate::str::contains(format!("{rel}: git does not track it"));
    run(root, &["check"])
        .success()
        .stdout(warned("util.py"))
        .stdout(predicate::str::contains(
            "util.py: git does not track it, and it holds a body a span follows",
        ))
        .stdout(warned("notes.py").not())
        .stdout(warned("pay.py").not());
    git(root, &["add", "pay.py", "docs", "AGENTS.md", ".agents"]);
    let (out, ok) = commit(root, "pay");
    assert!(!ok, "the hook reads no util.py and so another pin: {out}");
    git(root, &["add", "util.py"]);
    let (out, ok) = commit(root, "pay");
    assert!(ok, "{out}");
    run(root, &["check"])
        .success()
        .stdout(warned("util.py").not());
}

#[test]
fn check_by_hand_names_an_untracked_file_that_declares_a_name_a_span_calls() {
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +pay Pay stays under the cap.**\n",
    );
    write(
        root,
        "app/pay.py",
        "def pay(x):\n    # § +pay\n    return x <= shared()\n",
    );
    write(root, "app/common.py", "def shared():\n    return 500\n");
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "pay");
    assert!(ok, "{out}");
    // A second `shared` makes the name ambiguous by hand and not in the hook.
    write(root, "app/extra.py", "def shared():\n    return 1\n");
    run(root, &["check"]).stdout(predicate::str::contains(
        "app/extra.py: git does not track it, and it declares `shared`, which a span calls or reads",
    ));
    write(root, "app/extra.py", "def unrelated():\n    return 1\n");
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("app/extra.py").not());
}

#[test]
fn a_marker_outside_every_project_fails_the_hooks_and_check_all() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    for project in ["a", "b"] {
        fs::create_dir_all(root.join(project)).unwrap();
        run(&root.join(project), &["install", "--write"]).success();
    }
    write(root, "top.rs", "fn f() {\n    // § +x\n    go();\n}\n");
    write(
        root,
        "README.md",
        "# R\n\n```\n<!-- § +y -->\n```\n\n<!-- § +z -->\n",
    );
    run(root, &["check", "--all"])
        .failure()
        .stdout(predicate::str::contains(
            "top.rs:2: `// § +x` is in a file outside every project",
        ))
        .stdout(predicate::str::contains("README.md:7: `<!-- § +z -->`"))
        .stdout(predicate::str::contains("+y").not());
    run(&root.join("a"), &["check"]).success();
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "first");
    assert!(!ok, "{out}");
    assert!(out.contains("top.rs:2"), "{out}");
}

#[test]
fn the_hook_resolves_a_pin_of_an_external_project_check_accepts() {
    let dir = installed();
    let root = dir.path();
    let lib = root.join("vendor/lib");
    fs::create_dir_all(&lib).unwrap();
    git(&lib, &["init", "-q", "-b", "main", "--template="]);
    write(&lib, "AGENTS.md", &read(root, "AGENTS.md"));
    write(
        &lib,
        "docs/decisions/l.md",
        "# L\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a> The lib rounds down.**\n\n- (a) Cents drop.\n",
    );
    git(&lib, &["add", "."]);
    git(&lib, &["commit", "-q", "--no-verify", "-m", "lib"]);
    write(
        root,
        "a.rs",
        "fn f() {\n    // § vendor/lib:abcdefgh1.a\n    let _ = go();\n}\n",
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    write(root, ".gitignore", "vendor/\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "ignored");
    assert!(ok, "{out}");
    fs::write(root.join(".gitignore"), "").unwrap();
    git(root, &["add", ".gitignore", "vendor/lib"]);
    let (out, ok) = commit(root, "gitlink");
    assert!(ok, "{out}");
}

/// A submodule's `.git` is a file, so the `GIT_INDEX_FILE` git hands the hook, relative to the
/// superproject, names no index there: git run inside the submodule must not inherit it.
#[test]
fn a_commit_through_the_hooks_passes_with_a_submodule_that_is_a_project() {
    let up = tempdir().unwrap();
    let lib = up.path().join("lib");
    fs::create_dir_all(&lib).unwrap();
    git(&lib, &["init", "-q", "-b", "main", "--template="]);
    run(&lib, &["install", "--write"]).success();
    write(&lib, "docs/decisions/l.md", LAW);
    write(&lib, "pay.py", CODE);
    run(&lib, &["fix", "--write"]).success();
    git(&lib, &["add", "."]);
    git(&lib, &["commit", "-q", "--no-verify", "-m", "lib"]);
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "root");
    assert!(ok, "{out}");
    git(
        root,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            lib.to_str().unwrap(),
            "vendor/lib",
        ],
    );
    assert!(root.join("vendor/lib/.git").is_file());
    let (out, ok) = commit(root, "submodule");
    assert!(ok, "{out}");
    write(
        root,
        "pay.py",
        &read(root, "pay.py").replace("int(x)", "int(x) "),
    );
    git(root, &["commit", "-qam", "touch"]);
}

#[test]
fn an_unstaged_skill_pointer_fails_the_hook_by_its_workspace_path() {
    let dir = installed();
    let root = dir.path();
    write(root, ".gitignore", ".agents/\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "first");
    assert!(!ok, "{out}");
    assert!(
        out.contains(".agents/skills/silcrow/SKILL.md is not staged as `silcrow install` wrote it"),
        "{out}"
    );
    assert!(!out.contains("silcrow-index"), "{out}");
    git(root, &["add", "-f", ".agents"]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
}

/// Writes the hook script `rel` as git runs it, executable.
fn hook(dir: &Path, rel: &str, text: &str) {
    write(dir, rel, text);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.join(rel), fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[test]
fn install_refuses_a_foreign_hook_and_never_counts_it_installed() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    let hook_path = root.join(".git/hooks/pre-commit");
    hook(
        root,
        ".git/hooks/pre-commit",
        "#!/bin/sh\nnpx lint-staged\n",
    );
    let refused = format!(
        "{}: add `silcrow hook pre-commit \"$@\"` to it",
        hook_path.canonicalize().unwrap().display()
    );
    run(root, &["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(&refused));
    assert!(root.join("AGENTS.md").exists());
    assert!(!root.join(".git/hooks/commit-msg").exists());
    for event in ["post-merge", "post-rewrite", "pre-merge-commit", "pre-push"] {
        assert_eq!(
            read(root, &format!(".git/hooks/{event}")),
            format!("#!/bin/sh\nset -e\nexec silcrow hook {event} \"$@\"\n")
        );
    }
    assert_eq!(
        read(root, ".git/hooks/pre-commit"),
        "#!/bin/sh\nnpx lint-staged\n"
    );
    for chained in [
        "#!/bin/sh\nset -e\nsilcrow hook pre-commit \"$@\"\nnpx lint-staged\n",
        "#!/bin/sh\nset -e\nexec silcrow hook pre-commit \"$@\"\n\n",
    ] {
        hook(root, ".git/hooks/pre-commit", chained);
        run(root, &["install", "--write"])
            .failure()
            .stderr(predicate::str::contains(&refused));
        assert_eq!(read(root, ".git/hooks/pre-commit"), chained);
        run(root, &["install", "--dry-run"])
            .failure()
            .stderr(predicate::str::contains(&refused));
    }
    fs::write(&hook_path, b"#!/bin/sh\necho caf\xe9\n").unwrap();
    run(root, &["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(&refused));
    assert!(fs::read(&hook_path).unwrap().contains(&0xe9));
    let stale =
        "#!/bin/sh\nset -e\ncd '/elsewhere' && exec cargo run -q -- hook pre-commit \"$@\"\n";
    write(root, ".git/hooks/pre-commit", stale);
    run(root, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains("hooks/pre-commit"));
    assert_eq!(
        read(root, ".git/hooks/pre-commit"),
        "#!/bin/sh\nset -e\nexec silcrow hook pre-commit \"$@\"\n"
    );
}

#[test]
fn only_install_names_a_foreign_hook() {
    let dir = installed();
    let root = dir.path();
    let hook = root.join(".git/hooks/pre-commit").canonicalize().unwrap();
    write(
        root,
        ".git/hooks/pre-commit",
        "#!/bin/sh\nnpx lint-staged\n",
    );
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("WRN").not())
        .stdout(predicate::str::contains("pre-commit").not());
    run(root, &["list"])
        .stderr(predicate::str::contains("pre-commit").not())
        .stderr(predicate::str::contains("silcrow install").not());
    run(root, &["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(format!(
            "{}: add `silcrow hook pre-commit \"$@\"` to it",
            hook.display()
        )));
    run(root, &["install", "--dry-run"])
        .failure()
        .stderr(predicate::str::contains(format!(
            "{}: add `silcrow hook pre-commit \"$@\"` to it",
            hook.display()
        )));
}

#[test]
fn a_file_that_is_not_utf8_is_skipped_with_a_warning_or_fails_the_hook_named() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    fs::write(root.join("data.csv"), b"caf\xe9;1\n").unwrap();
    fs::write(root.join("model.npy"), b"\x93NUMPY\xa7\xff").unwrap();
    fs::write(root.join("statement.csv"), b"\x00GITCRYPT\x00\xa7\xff").unwrap();
    fs::write(root.join("law.csv"), b"Art. \xa7 3;caf\xe9\n").unwrap();
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
    assert!(
        out.contains("WRN [.] data.csv: it is not UTF-8 text, Silcrow parses no grammar of its extension, and no line of it is shaped as a marker, so no verb reads it"),
        "{out}"
    );
    assert!(
        out.contains("WRN [.] law.csv: it is not UTF-8 text"),
        "{out}"
    );
    assert!(!out.contains("model.npy"), "{out}");
    assert!(!out.contains("statement.csv"), "{out}");
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains(
            "WRN data.csv: it is not UTF-8 text",
        ));
    for (name, bytes) in [
        ("rates.py", &b"r = '\xe9'\n"[..]),
        ("notes.txt", &b"# \xa7 abcdefgh1.a\n\xff"[..]),
    ] {
        fs::write(root.join(name), bytes).unwrap();
        git(root, &["add", name]);
        let (out, ok) = commit(root, "bad");
        assert!(!ok, "{out}");
        assert!(
            out.contains(&format!("Error: {name} is not UTF-8 text")),
            "{out}"
        );
        run(root, &["check"])
            .failure()
            .stderr(predicate::str::contains(format!(
                "{name} is not UTF-8 text"
            )));
        git(root, &["rm", "-q", "--cached", name]);
        fs::remove_file(root.join(name)).unwrap();
    }
}

#[test]
fn install_in_a_linked_worktree_leaves_the_shared_hooks_to_the_main_checkout() {
    let dir = installed();
    let main = dir.path();
    git(main, &["add", "."]);
    git(main, &["commit", "-q", "--no-verify", "-m", "install"]);
    let hooks = main.join(".git/hooks");
    fs::remove_dir_all(&hooks).unwrap();
    let other = tempdir().unwrap();
    let wt = other.path().join("wt");
    git(main, &["worktree", "add", "-q", wt.to_str().unwrap()]);
    let checkout = main.canonicalize().unwrap();
    run(&wt, &["check"])
        .success()
        .stdout(predicate::str::contains("hooks/pre-commit is missing"))
        .stdout(predicate::str::contains(format!(
            "Run `silcrow install` in the main checkout {}",
            checkout.display()
        )));
    fs::remove_file(wt.join(".agents/skills/silcrow/SKILL.md")).unwrap();
    run(&wt, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains(format!(
            "install writes no git hook here: this is a linked worktree, which runs the hooks of the main checkout {}",
            checkout.display()
        )))
        .stderr(predicate::str::contains("SKILL.md"));
    assert!(!hooks.join("pre-commit").exists());
    run(main, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains(format!(
            "wrote {}",
            hooks.canonicalize().unwrap().join("pre-commit").display()
        )));
    run(&wt, &["check"])
        .success()
        .stdout(predicate::str::contains("WRN").not());
    run(main, &["check"])
        .success()
        .stdout(predicate::str::contains("WRN").not());
    write(&wt, "docs/decisions/n.md", LAW);
    write(&wt, "pay.py", CODE);
    git(&wt, &["add", "."]);
    let (out, ok) = commit(&wt, "law");
    assert!(ok, "{out}");
    assert!(!read(&wt, "pay.py").contains('+'), "the hook did not run");
}

#[test]
fn install_from_below_a_project_names_it() {
    let dir = installed();
    fs::create_dir_all(dir.path().join("sub")).unwrap();
    run(&dir.path().join("sub"), &["install", "--write"])
        .success()
        .stderr(predicate::str::contains(
            "install writes the block of project `.`",
        ));
    run(dir.path(), &["install", "--write"])
        .success()
        .stderr(predicate::str::contains("install writes the block").not());
}

/// A closed tree whose one file holds two pins of one address, committed under an older scheme
/// with a distinct digest each, as a real bump leaves them.
fn two_pins_under_an_old_scheme() -> (tempfile::TempDir, String, String) {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(
        root,
        "pay.py",
        "def pay(x):\n    # § +pay.a\n    return int(x)\n\n\ndef refund(x):\n    # § +pay.a\n    return -int(x)\n",
    );
    run(root, &["fix", "--write"]).success();
    run(root, &["check"]).success();
    let pinned = read(root, "pay.py");
    let mut old = String::new();
    let mut rank = 0;
    for line in pinned.lines() {
        match line.split_once('@') {
            Some((head, _)) => {
                old.push_str(&format!("{head}@{}\n", ["00000", "11111"][rank]));
                rank += 1;
            }
            None => old.push_str(&format!("{line}\n")),
        }
    }
    write(root, "pay.py", &old);
    common::record_scheme(root, "1");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "old"]);
    run(root, &["check"]).failure();
    (dir, pinned, old)
}

#[test]
fn remint_digests_pairs_two_pins_of_one_address_by_rank_under_a_bump() {
    let (dir, pinned, old) = two_pins_under_an_old_scheme();
    let root = dir.path();
    write(root, "pay.py", &old.replace("-int(x)", "-round(x)"));
    let id = pinned.split("§ ").nth(1).unwrap()[..9].to_string();
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicate::str::contains(format!(
            "DRIFT pay.py:7: § {id}.a"
        )))
        .stdout(predicate::str::contains(format!(
            "REMINT pay.py:2: § {id}.a was reminted"
        )))
        .stdout(predicate::str::contains("DRIFT pay.py:2").not());
    let now = read(root, "pay.py");
    let first = pinned.lines().nth(1).unwrap();
    assert!(now.contains(first), "{now}");
    assert!(now.contains(&format!("§ {id}.a@11111")), "{now}");

    let (dir, _, old) = two_pins_under_an_old_scheme();
    let root = dir.path();
    let (pay, refund) = old.split_once("\n\n\n").unwrap();
    write(root, "pay.py", &format!("{refund}\n\n{pay}\n"));
    run(root, &["fix", "--remint", "--write"])
        .success()
        .stdout(predicate::str::contains(format!(
            "DRIFT pay.py:2: § {id}.a"
        )))
        .stdout(predicate::str::contains(format!(
            "DRIFT pay.py:7: § {id}.a"
        )));
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = git_cmd(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// stdout then stderr of a git command run through the installed hooks, and whether it passed.
fn git_through_hooks(dir: &Path, args: &[&str]) -> (String, bool) {
    let out = git_cmd(dir).args(args).output().unwrap();
    (
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
        out.status.success(),
    )
}

/// `installed` with a law whose clause (b) is pinned in a block nested in the span of (a),
/// committed through the hooks. Returns the law id.
fn nested_pins() -> (tempfile::TempDir, String) {
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +pay Pay rounds down.**\n\n- (a) Cents drop.\n\n- (b) A positive amount keeps whole units.\n",
    );
    write(
        root,
        "src/pay.rs",
        "pub fn pay(x: u32) -> u32 {\n    // § +pay.a\n    if x > 0 {\n        // § +pay.b\n        return x / 100;\n    }\n    0\n}\n",
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "pay");
    assert!(ok, "{out}");
    let note = read(root, "docs/decisions/n.md");
    let id = note.split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

#[test]
fn post_rewrite_after_an_amend_that_breaks_a_nested_span_fails_and_keeps_the_amended_commit() {
    let (dir, id) = nested_pins();
    let root = dir.path();
    let old = git_out(root, &["rev-parse", "HEAD"]);
    let pay = read(root, "src/pay.rs");
    write(root, "src/pay.rs", &pay.replace("x / 100", "x / 10"));
    let (out, ok) = git_through_hooks(
        root,
        &["commit", "-q", "--amend", "--no-verify", "-am", "pay"],
    );
    assert!(ok, "{out}");
    assert!(
        out.contains(&format!("src/pay.rs:4: § {id}.b changed since its pin")),
        "{out}"
    );
    let new = git_out(root, &["rev-parse", "HEAD"]);
    assert_ne!(new, old);
    assert!(git_out(root, &["show", "HEAD:src/pay.rs"]).contains("x / 10"));
    common::silcrow()
        .env_remove("CI")
        .current_dir(root)
        .args(["hook", "post-rewrite", "amend"])
        .write_stdin(format!("{old} {new}\n"))
        .assert()
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/pay.rs:4: § {id}.b changed since its pin"
        )));
    assert_eq!(git_out(root, &["rev-parse", "HEAD"]), new);
}

#[test]
fn post_merge_after_one_parent_edits_a_law_and_the_other_its_marker_fails_and_keeps_the_merge() {
    let (dir, id) = nested_pins();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "text"]);
    let note = read(root, "docs/decisions/n.md");
    write(
        root,
        "docs/decisions/n.md",
        &note.replace("Cents drop.", "Cents always drop."),
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "text"]);
    git(root, &["checkout", "-q", "main"]);
    let pay = read(root, "src/pay.rs");
    write(
        root,
        "src/pay.rs",
        &format!("{pay}\npub fn refund(x: u32) -> u32 {{\n    // § {id}.a\n    x / 100\n}}\n"),
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "marker"]);
    // `pre-merge-commit` refuses this broken merge into `main`, so it is skipped to reach the
    // `post-merge` that git still runs.
    let (out, ok) = git_through_hooks(root, &["merge", "--no-ff", "--no-edit", "text"]);
    assert!(
        !ok && out.contains("`pre-merge-commit` refused the merge"),
        "{out}"
    );
    git(root, &["merge", "--abort"]);
    let (out, ok) = git_through_hooks(
        root,
        &["merge", "--no-ff", "--no-edit", "--no-verify", "text"],
    );
    assert!(ok, "{out}");
    let collision = format!(
        "semantic collision: § {id}: one parent changed the law, the other changed a marker"
    );
    assert!(out.contains(&collision), "{out}");
    let parents = git_out(root, &["rev-list", "--parents", "-n", "1", "HEAD"]);
    assert_eq!(parents.split_whitespace().count(), 3, "{parents}");
    run(root, &["hook", "post-merge"])
        .failure()
        .stdout(predicate::str::contains(collision));
    assert_eq!(
        git_out(root, &["rev-list", "--parents", "-n", "1", "HEAD"]),
        parents
    );
}

#[test]
fn a_merge_and_a_rebase_through_the_hooks_leave_a_struck_unpublished_law_in_its_note() {
    let (dir, _) = nested_pins();
    let root = dir.path();
    let struck = "~~A law born on the branch.~~";
    git(root, &["checkout", "-q", "-b", "work"]);
    let note = read(root, "docs/decisions/n.md");
    write(
        root,
        "docs/decisions/n.md",
        &format!("{note}\n**§ +born A law born on the branch.**\n"),
    );
    run(root, &["fix", "--write"]).success();
    let minted = read(root, "docs/decisions/n.md");
    write(
        root,
        "docs/decisions/n.md",
        &minted.replace("A law born on the branch.", struck),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "born");
    assert!(ok, "{out}");
    git(root, &["checkout", "-q", "main"]);
    write(root, "other.txt", "other\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "other");
    assert!(ok, "{out}");
    git(root, &["checkout", "-q", "work"]);
    let (out, ok) = git_through_hooks(root, &["rebase", "main"]);
    assert!(ok, "{out}");
    assert!(read(root, "docs/decisions/n.md").contains(struck));
    git(root, &["checkout", "-q", "main"]);
    let (out, ok) = git_through_hooks(root, &["merge", "--no-ff", "--no-edit", "work"]);
    assert!(ok, "{out}");
    assert!(out.contains("post-merge"), "{out}");
    assert!(read(root, "docs/decisions/n.md").contains(struck));
}

#[test]
fn install_writes_no_hook_under_core_hooks_path_and_check_reads_the_hooks_there() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    git(root, &["config", "core.hooksPath", "custom/hooks"]);
    run(root, &["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(
            "`core.hooksPath` (custom/hooks) manages this repository's git hooks",
        ));
    assert!(!root.join("custom/hooks/pre-commit").exists());
    assert!(!root.join(".git/hooks/pre-commit").exists());
    fs::create_dir_all(root.join("custom/hooks")).unwrap();
    for event in ["pre-commit", "post-merge", "post-rewrite"] {
        let path = root.join("custom/hooks").join(event);
        let script = format!("#!/bin/sh\nset -e\nexec silcrow hook {event} \"$@\"\n");
        fs::write(&path, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("custom/hooks/post-merge").not())
        .stdout(predicate::str::contains(
            "custom/hooks/pre-push is missing: `core.hooksPath` (custom/hooks) manages",
        ));
}

#[test]
fn only_check_names_a_missing_hook_and_install_eject_and_a_hook_print_no_drift_report() {
    let dir = installed();
    let root = dir.path();
    git(root, &["add", "."]);
    fs::remove_file(root.join(".git/hooks/post-merge")).unwrap();
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("post-merge is missing"));
    for args in [&["list"][..], &["stats"], &["diff"]] {
        run(root, args).stderr(predicate::str::contains("post-merge").not());
    }
    for args in [&["install"][..], &["eject"], &["hook", "pre-commit"]] {
        run(root, args)
            .success()
            .stderr(predicate::str::contains("is missing").not())
            .stderr(predicate::str::contains("to write them").not());
    }
}

#[test]
fn a_git_file_that_names_no_gitdir_fails_install_and_check() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    write(root, ".git", "not a pointer\n");
    write(
        root,
        "AGENTS.md",
        "<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\">\nx\n</silcrow>\n",
    );
    run(root, &["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(
            ".git is a file that names no `gitdir:`, so its hooks cannot be found",
        ));
    run(root, &["check"])
        .failure()
        .stderr(predicate::str::contains(".git"));
}

#[test]
fn install_outside_a_git_repository_fails_and_writes_nothing() {
    let dir = tempdir().unwrap();
    run(dir.path(), &["install", "--write"])
        .failure()
        .stderr(predicate::str::contains("no git repository here"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn check_reads_no_hook_where_the_git_root_holds_no_project() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    let app = root.join("apps/pay");
    fs::create_dir_all(&app).unwrap();
    run(&app, &["install", "--write"]).success();
    assert!(app.join("AGENTS.md").exists() && !root.join("AGENTS.md").exists());
    for hook in ["pre-commit", "post-merge"] {
        let _ = fs::remove_file(root.join(".git/hooks").join(hook));
    }
    run(&app, &["check"])
        .success()
        .stdout(predicate::str::contains("is missing").not());
    run(root, &["install", "--write"]).success();
    fs::remove_file(root.join(".git/hooks/pre-commit")).unwrap();
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("pre-commit is missing"));
}

#[test]
fn install_names_a_hook_the_git_template_copied_and_one_a_hook_manager_wrote() {
    let template = tempdir().unwrap();
    hook(
        template.path(),
        "hooks/pre-commit",
        "#!/bin/sh\necho global\n",
    );
    let dir = tempdir().unwrap();
    let root = dir.path();
    let init = git_cmd(root)
        .args(["init", "-q", "-b", "main"])
        .arg(format!("--template={}", template.path().display()))
        .status()
        .unwrap();
    assert!(init.success());
    let with_template = |args: &[&str]| {
        common::silcrow()
            .env_remove("CI")
            .env("GIT_TEMPLATE_DIR", template.path())
            .current_dir(root)
            .args(args)
            .assert()
    };
    with_template(&["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(
            "that `git init` made from your git template, not a hook of this repository: delete it and run `silcrow install` again",
        ))
        .stderr(predicate::str::contains("silcrow hook pre-commit \"$@\""));
    assert_eq!(
        read(root, ".git/hooks/pre-commit"),
        "#!/bin/sh\necho global\n"
    );
    with_template(&["install", "--dry-run"])
        .failure()
        .stderr(predicate::str::contains(
            "that `git init` made from your git template",
        ));
    hook(
        root,
        ".git/hooks/pre-commit",
        "#!/usr/bin/env sh\n. \"$(dirname -- \"$0\")/_/husky.sh\"\nnpx lint-staged\n",
    );
    with_template(&["install", "--write"])
        .failure()
        .stderr(predicate::str::contains(
            "husky (`.git/hooks/pre-commit`) manages this repository's git hooks",
        ));
    fs::remove_file(root.join(".git/hooks/pre-commit")).unwrap();
    with_template(&["install", "--write"]).success();
    assert_eq!(
        read(root, ".git/hooks/pre-commit"),
        "#!/bin/sh\nset -e\nexec silcrow hook pre-commit \"$@\"\n"
    );
}

#[test]
fn check_and_list_print_a_provisional_draft_with_its_sentence_once() {
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "docs/decisions/fees.md",
        "# Fees\n\n**§? +fee A fee is charged once.**\n",
    );
    run(root, &["check"]).stdout(predicate::str::contains(
        "docs/decisions/fees.md:3: § +fee A fee is charged once.",
    ));
    run(root, &["list", "--json"])
        .success()
        .stdout(predicate::str::contains(
            "\"name\": \"A fee is charged once.\"",
        ));
}

fn output(assert: assert_cmd::assert::Assert) -> (String, bool) {
    let out = assert.get_output();
    (
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
        out.status.success(),
    )
}

/// `text` with every digest of its markers removed.
fn unpinned(text: &str) -> String {
    text.lines()
        .map(|line| match line.contains("# § ") {
            true => line.split('@').next().unwrap().to_string(),
            false => line.to_string(),
        })
        .map(|line| line + "\n")
        .collect()
}

#[test]
fn a_digest_removed_from_a_drifted_span_stays_bare_and_names_accept() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    git(root, &["add", "-A"]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
    let pinned = read(root, "pay.py");
    let addr = pinned
        .lines()
        .find_map(|line| line.split("# § ").nth(1))
        .and_then(|marker| marker.split('@').next())
        .unwrap()
        .to_string();
    let drifted = unpinned(&pinned).replace("int(x)", "round(x)");
    write(root, "pay.py", &drifted);
    let (out, ok) = output(run(root, &["fix", "--write"]));
    assert!(!ok, "{out}");
    assert!(out.contains("it drifted, and `fix` pins no drift"), "{out}");
    assert!(out.contains(&format!("silcrow accept {addr}")), "{out}");
    assert_eq!(read(root, "pay.py"), drifted);
    let (out, ok) = output(run(root, &["check"]));
    assert!(!ok, "{out}");
    assert!(out.contains("is bare, and HEAD pinned it here as"), "{out}");
    assert!(out.contains(&format!("silcrow accept {addr}")), "{out}");
    assert!(!out.contains("Run `silcrow fix` to pin it"), "{out}");
    git(root, &["add", "pay.py"]);
    let (out, ok) = commit(root, "drift");
    assert!(!ok, "{out}");
    assert!(out.contains(&format!("silcrow accept {addr}")), "{out}");
    assert_eq!(read(root, "pay.py"), drifted);

    write(root, "pay.py", &unpinned(&pinned));
    let (out, ok) = output(run(root, &["fix", "--write"]));
    assert!(ok, "an unchanged span is pinned again: {out}");
    assert_eq!(read(root, "pay.py"), pinned);

    write(root, "pay.py", &drifted);
    run(root, &["accept", &addr, "--write"]).success();
    assert!(!read(root, "pay.py").contains(&format!("§ {addr}\n")));
    run(root, &["check"]).success();
}

#[test]
fn a_new_bare_marker_beside_every_pin_head_held_is_pinned() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    git(root, &["add", "-A"]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
    let pinned = read(root, "pay.py");
    let addr = pinned
        .lines()
        .find_map(|line| line.split("# § ").nth(1))
        .and_then(|marker| marker.split('@').next())
        .unwrap()
        .to_string();
    write(
        root,
        "refund.py",
        &format!("def refund(x):\n    # § {addr}\n    return int(-x)\n"),
    );
    write(
        root,
        "pay.py",
        &format!("{pinned}\ndef fee(x):\n    # § {addr}\n    return int(x / 10)\n"),
    );
    let (out, ok) = output(run(root, &["fix", "--write"]));
    assert!(ok, "{out}");
    assert!(read(root, "refund.py").contains(&format!("§ {addr}@")));
    assert!(!read(root, "pay.py").contains(&format!("§ {addr}\n")));
    run(root, &["check"]).success();
}

/// The `commit-msg` script an older release wrote lets a commit through while it names `install`,
/// `check` names it, `install` deletes it and writes every other hook, and `eject` deletes one an
/// install left.
#[test]
fn install_deletes_the_commit_msg_hook_an_older_release_wrote() {
    let dir = installed();
    let root = dir.path();
    let old = root.join(".git/hooks/commit-msg");
    let write_old = || {
        fs::write(
            &old,
            "#!/bin/sh\nset -e\nexec silcrow hook commit-msg \"$@\"\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&old, fs::Permissions::from_mode(0o755)).unwrap();
        }
    };
    write_old();
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "first");
    assert!(ok, "{out}");
    assert!(
        out.contains("`commit-msg` is no hook of this release")
            && out.contains("`silcrow install`"),
        "{out}"
    );
    let body = git_cmd(root)
        .args(["log", "-1", "--format=%B"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&body.stdout).trim(), "first");
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains(
            "commit-msg is a hook an older release of Silcrow wrote for an event this binary runs none of. Run `silcrow install`.",
        ));
    run(root, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains("deleted "));
    assert!(!old.exists());
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("commit-msg").not());
    run(root, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains("commit-msg").not());
    write_old();
    run(root, &["eject", "--write"]).success();
    assert!(!old.exists());
    assert!(!root.join(".git/hooks/pre-commit").exists());
}

/// A `commit-msg` hook another tool wrote is no script of an older release: `install` and
/// `check` leave it alone.
#[test]
fn install_leaves_a_commit_msg_hook_another_tool_wrote() {
    let dir = installed();
    let root = dir.path();
    let foreign = "#!/bin/sh\nnpx commitlint --edit \"$1\"\n";
    fs::write(root.join(".git/hooks/commit-msg"), foreign).unwrap();
    run(root, &["install", "--write"]).success();
    assert_eq!(read(root, ".git/hooks/commit-msg"), foreign);
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("commit-msg").not());
}
