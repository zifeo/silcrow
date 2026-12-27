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

/// fcknw57x1.c, d0ta3jafx.e: a dry run reads a conflict it resolves as the write leaves it, so
/// both pass or fail alike, and the dry run shows the resolution and writes nothing.
#[test]
fn a_dry_fix_reads_the_conflicts_it_resolves_as_the_write_does() {
    let (dir, clause) = repinned_twice("merge", "return int(x)", "return int(x) + 0");
    let root = dir.path();
    git(root, &["add", "pay.py"]);
    let conflicted = read(root, "pay.py");
    let dry = run(root, &["fix", "--dry-run"]);
    let stdout = String::from_utf8_lossy(&dry.get_output().stdout).to_string();
    let dry_ok = dry.get_output().status.success();
    assert!(
        stdout.contains(&format!("would RESOLVE pay.py:2 § {clause}")),
        "{stdout}"
    );
    assert!(stdout.contains(&format!("+    # § {clause}\n")), "{stdout}");
    assert_eq!(read(root, "pay.py"), conflicted);
    let wrote = run(root, &["fix", "--write"]);
    assert_eq!(
        dry_ok,
        wrote.get_output().status.success(),
        "{stdout}\n{wrote:?}"
    );
    let error = |o: &assert_cmd::assert::Assert| {
        String::from_utf8_lossy(&o.get_output().stderr)
            .lines()
            .filter(|l| l.starts_with("Error"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(error(&dry), error(&wrote));
    let (dir, _) = repinned_twice("merge", "return int(x)", "return int(x) + 0");
    let root = dir.path();
    git(root, &["add", "pay.py"]);
    run(root, &["fix", "--all", "--write"])
        .failure()
        .stderr(predicate::str::contains(
            "wrote only the conflicts it resolved",
        ));
    assert!(!read(root, "pay.py").contains("<<<<<<<"));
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

/// d0ta3jafx.a, d0ta3jafx.h: a hook checks a copy of the tree, and spells each command a finding
/// names as `check --all` spells it from the worktree's root, never qualifying the project the
/// run stands in.
#[test]
fn a_hook_spells_the_commands_of_its_own_project_unqualified() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "pay"]);
    let code = read(root, "pay.py");
    write(root, "pay.py", &code.replace("int(x)", "int(x) + 0"));
    git(root, &["add", "pay.py"]);
    let (out, ok) = commit(root, "drift");
    assert!(!ok, "{out}");
    let by_hand = String::from_utf8(
        run(root, &["check", "--all"])
            .failure()
            .get_output()
            .stdout
            .clone(),
    )
    .unwrap();
    let advice = |text: &str| {
        text.lines()
            .filter(|line| line.contains("changed since its pin"))
            .map(|line| line[line.find("`silcrow").unwrap()..].to_string())
            .collect::<Vec<_>>()
    };
    assert!(!advice(&out).is_empty(), "{out}");
    assert_eq!(advice(&out), advice(&by_hand), "{out}");
    assert!(!out.contains(".:"), "{out}");
}

/// A project with a lettered clause and a letter the default branch struck: a shallow clone,
/// hidden to `fix` and the index (d0ta3jafx.z), commits as a full clone does, and a letter revived
/// there fails the comparing `check` in both, while only a full clone's `fix` judges it
/// (pxb8k3rpp.o).
#[test]
fn a_burned_letter_meets_the_same_fate_in_a_shallow_and_a_full_clone() {
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +pay Pay rounds down.**\n\n- (a) Cents drop.\n\n- (b) Halves drop.\n",
    );
    write(
        root,
        "pay.py",
        "def pay(x):\n    # § +pay.a\n    return int(x)\n\n\ndef half(x):\n    # § +pay.b\n    return x // 2\n",
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "laws"]);
    let note = read(root, "docs/decisions/n.md");
    let id = note.split("<a id=\"").nth(1).unwrap()[..9].to_string();
    write(
        root,
        "docs/decisions/n.md",
        &note.replace("- (b) Halves drop.", "- (b) ~~Halves drop.~~"),
    );
    run(root, &["accept", &format!("{id}.b"), "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "strike"]);
    let clones = tempdir().unwrap();
    let url = format!("file://{}", root.display());
    git(clones.path(), &["clone", "-q", &url, "full"]);
    git(
        clones.path(),
        &["clone", "-q", "--depth", "1", &url, "shallow"],
    );
    for name in ["full", "shallow"] {
        let clone = clones.path().join(name);
        run(&clone, &["install", "--write"]).success();
        write(&clone, "b.txt", "clean\n");
        git(&clone, &["add", "b.txt"]);
        let (out, ok) = commit(&clone, "clean");
        assert!(ok, "{name}: {out}");
        let note = read(&clone, "docs/decisions/n.md");
        write(
            &clone,
            "docs/decisions/n.md",
            &note.replace("~~Halves drop.~~", "Halves drop."),
        );
        let code = read(&clone, "pay.py");
        write(
            &clone,
            "pay.py",
            &code.replace("def half(x):\n", &format!("def half(x):\n    # § {id}.b\n")),
        );
        let fix = run(&clone, &["fix", "--write"]);
        match name {
            "full" => {
                fix.failure().stderr(predicate::str::contains(
                    "an active clause on a letter the default branch held struck",
                ));
            }
            _ => {
                fix.success();
            }
        }
        run(&clone, &["check", "--base", "HEAD"]).failure();
    }
}

/// A merge that brings into a shared branch a clause the default branch lettered after the
/// branch forked is not a letter given again (pxb8k3rpp.o): what the default branch wrote after
/// the point is new to the branch, not deleted.
#[test]
fn a_merge_brings_in_letters_the_default_branch_added_after_the_fork() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    git(root, &["checkout", "-q", "-b", "side"]);
    write(root, "notes.txt", "side\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "side"]);
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    git(root, &["push", "-q", "--no-verify", "origin", "side"]);
    git(root, &["checkout", "-q", "main"]);
    let note = read(root, "docs/decisions/n.md");
    let id = note.split("<a id=\"").nth(1).unwrap()[..9].to_string();
    write(
        root,
        "docs/decisions/n.md",
        &format!("{note}\n- (b) Halves drop.\n"),
    );
    let code = read(root, "pay.py");
    write(
        root,
        "pay.py",
        &format!("{code}\n\ndef half(x):\n    # § {id}.b\n    return x // 2\n"),
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "b"]);
    git(root, &["push", "-q", "--no-verify", "origin", "main"]);
    git(root, &["checkout", "-q", "side"]);
    git(root, &["merge", "-q", "--no-ff", "--no-commit", "main"]);
    let (out, ok) = commit(root, "merge main");
    assert!(ok, "{out}");
}

/// A shallow clone is hidden to `pre-commit` (d0ta3jafx.z): it passes, blocks on the tracked
/// default branch and warns on a new branch as a full clone does, without the history.
#[test]
fn pre_commit_in_a_shallow_clone_passes_blocks_and_warns_as_in_a_full_clone() {
    let dir = installed();
    let root = dir.path();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "install"]);
    write(root, "a.txt", "two\n");
    git(root, &["add", "a.txt"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "two"]);
    let clones = tempdir().unwrap();
    let url = format!("file://{}", root.display());
    git(clones.path(), &["clone", "-q", "--depth", "1", &url, "c"]);
    let clone = clones.path().join("c");
    assert_eq!(
        git_out(&clone, &["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    run(&clone, &["install", "--write"]).success();
    write(&clone, "b.txt", "clean\n");
    git(&clone, &["add", "b.txt"]);
    let (out, ok) = commit(&clone, "clean");
    assert!(ok, "{out}");
    let broken = "def pay(x):\n    # § abcdefgh1\n    return int(x)\n";
    write(&clone, "pay.py", broken);
    git(&clone, &["add", "pay.py"]);
    let (out, ok) = commit(&clone, "on main");
    assert!(!ok, "{out}");
    assert!(out.contains("  ERR [.] pay.py:2: "), "{out}");
    assert!(!out.contains("shallow"), "{out}");
    git(&clone, &["checkout", "-q", "-b", "feature"]);
    let (out, ok) = commit(&clone, "draft");
    assert!(ok, "{out}");
    assert!(out.contains("  WRN [.] pay.py:2: "), "{out}");
    assert!(out.contains("The branch `feature` is not shared"), "{out}");
}

/// kehczgymw.b, gyhzk1qye.d: `pre-push` reads a pushed commit as `pre-commit` reads the index:
/// a tracked build directory is a tracked directory, whose drift it refuses.
#[test]
fn pre_push_reads_a_commit_as_pre_commit_reads_the_index() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(
        root,
        "target/gen.py",
        "def gen(x):\n    # § +pay.a\n    return int(x)\n",
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    let (out, ok) = git_through_hooks(root, &["push", "-q", "origin", "main"]);
    assert!(ok, "{out}");
    write(
        root,
        "target/gen.py",
        &read(root, "target/gen.py").replace("int(x)", "int(x) + 1"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "drift");
    assert!(!ok, "pre-commit lets the drift through: {out}");
    git(root, &["commit", "-q", "--no-verify", "-m", "drift"]);
    let (out, ok) = git_through_hooks(root, &["push", "origin", "main"]);
    assert!(!ok, "pre-push lets the drift through: {out}");
    assert!(out.contains("target/gen.py"), "{out}");
}

/// kehczgymw.b, g4vqb5q5m.n: `pre-push` reads the pushed commit in a checkout of it, so an
/// `AGENTS.md` moved aside in the worktree and the branch checked out change nothing it says.
#[test]
fn pre_push_reads_the_pushed_commit_and_neither_the_worktree_nor_head() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    git(root, &["push", "-q", "--no-verify", "origin", "main"]);
    write(root, "notes.txt", "note\n");
    git(root, &["add", "notes.txt"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "note"]);
    fs::rename(root.join("AGENTS.md"), root.join("AGENTS.md.bak")).unwrap();
    let (out, ok) = git_through_hooks(root, &["push", "-q", "origin", "main"]);
    assert!(ok, "{out}");
    fs::rename(root.join("AGENTS.md.bak"), root.join("AGENTS.md")).unwrap();
    git(root, &["checkout", "-q", "-b", "bare"]);
    let pinned = read(root, "pay.py");
    let addr = pinned
        .lines()
        .find_map(|line| line.split("# § ").nth(1))
        .and_then(|marker| marker.split('@').next())
        .unwrap()
        .to_string();
    write(root, "pay.py", &pinned.replace("int(x)", "int(x) + 1"));
    run(root, &["accept", &addr, "--write"]).success();
    git(root, &["commit", "-q", "--no-verify", "-am", "drift"]);
    write(root, "pay.py", &unpinned(&read(root, "pay.py")));
    git(root, &["commit", "-q", "--no-verify", "-am", "bare"]);
    let (on_bare, ok) = git_through_hooks(root, &["push", "--dry-run", "origin", "bare:main"]);
    assert!(!ok, "{on_bare}");
    git(root, &["checkout", "-q", "main"]);
    let (on_main, _) = git_through_hooks(root, &["push", "--dry-run", "origin", "bare:main"]);
    assert_eq!(on_main, on_bare);
}

/// kehczgymw.a, gyhzk1qye.d: `pre-merge-commit` judges the merge as the index holds it, its
/// block included, so an `AGENTS.md` removed from the worktree alone changes nothing it says.
#[test]
fn pre_merge_commit_reads_the_block_the_index_holds() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    git(root, &["checkout", "-q", "-b", "side"]);
    write(
        root,
        "pay.py",
        &read(root, "pay.py").replace("int(x)", "round(x)"),
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "drift"]);
    git(root, &["checkout", "-q", "-b", "feat", "main"]);
    git(
        root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "merge",
            "-q",
            "--no-commit",
            "--no-ff",
            "side",
        ],
    );
    // The `accept` it names runs in the worktree, so only that line may read it.
    let judged = |out: String| {
        out.lines()
            .filter(|line| !line.contains("accept them in one call"))
            .collect::<Vec<_>>()
            .join(
                "
",
            )
    };
    let (with_block, ok) = output(run(root, &["hook", "pre-merge-commit"]));
    assert!(ok, "{with_block}");
    fs::remove_file(root.join("AGENTS.md")).unwrap();
    let (without, ok) = output(run(root, &["hook", "pre-merge-commit"]));
    assert!(ok, "{without}");
    assert_eq!(judged(without), judged(with_block));
}

/// d0ta3jafx.h, z0xqn70bp: `pre-push` names a drifted `AGENTS.md` of the pushed commit by its
/// path in the worktree, never by the copy it read.
#[test]
fn pre_push_names_a_drifted_block_by_its_worktree_path() {
    let dir = installed();
    let root = dir.path();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    git(root, &["push", "-q", "--no-verify", "origin", "main"]);
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replacen("</silcrow>", "Edited.\n</silcrow>", 1),
    );
    git(
        root,
        &["commit", "-q", "--no-verify", "-am", "edited block"],
    );
    let (out, ok) = git_through_hooks(root, &["push", "origin", "main"]);
    assert!(!ok, "{out}");
    let name = root.file_name().unwrap().to_str().unwrap();
    let line = out
        .lines()
        .find(|line| line.contains("AGENTS.md differs from this binary"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(line.contains(&format!("{name}/AGENTS.md")), "{line}");
}

/// g4vqb5q5m, gyhzk1qye.e: `post-merge` checks the commit the merge made, so a file the worktree
/// holds untracked reaches it no more than it reaches `pre-push`.
#[test]
fn post_merge_checks_the_merge_commit_and_not_the_worktree() {
    let dir = installed();
    let root = dir.path();
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    git(root, &["checkout", "-q", "-b", "side"]);
    write(root, "notes.txt", "side\n");
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "side"]);
    git(root, &["checkout", "-q", "main"]);
    write(
        root,
        "draft.py",
        "def draft():\n    # § abcdefgh1\n    pass\n",
    );
    let (out, ok) = git_through_hooks(root, &["merge", "-q", "--no-ff", "-m", "merge", "side"]);
    assert!(ok, "{out}");
    assert!(!out.contains("draft.py"), "{out}");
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
    git(root, &["add", "pay.py", "docs"]);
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
    git(root, &["add", "pay.py", "docs", "AGENTS.md"]);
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
    run(&wt, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains(format!(
            "install writes no git hook here: this is a linked worktree, which runs the hooks of the main checkout {}",
            checkout.display()
        )));
    assert!(!hooks.join("pre-commit").exists());
    run(main, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains(format!(
            "  WRITE {}",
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

/// f46qcnawn.g: each parent's changes read under the `notes` list that parent holds, so a law
/// edited where one parent kept its notes collides with a marker the other parent added while it
/// moved the notes elsewhere.
#[test]
fn post_merge_reads_each_parent_under_its_own_notes_list() {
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
    let agents =
        read(root, "AGENTS.md").replacen("<silcrow ", "<silcrow notes=\"rules/**/*.md\" ", 1);
    write(root, "AGENTS.md", &agents);
    fs::create_dir_all(root.join("rules")).unwrap();
    git(root, &["mv", "docs/decisions/n.md", "rules/n.md"]);
    let pay = read(root, "src/pay.rs");
    write(
        root,
        "src/pay.rs",
        &format!("{pay}\npub fn refund(x: u32) -> u32 {{\n    // § {id}.a\n    x / 100\n}}\n"),
    );
    git(
        root,
        &["commit", "-q", "--no-verify", "-am", "move the notes, mark"],
    );
    let (out, ok) = git_through_hooks(
        root,
        &["merge", "--no-ff", "--no-edit", "--no-verify", "text"],
    );
    assert!(ok, "{out}");
    assert!(
        out.contains(&format!(
            "semantic collision: § {id}: one parent changed the law, the other changed a marker"
        )),
        "{out}"
    );
}

/// f46qcnawn.g, dveb6b5vj.a: `post-merge` reads each parent with the nested projects it holds,
/// so a marker of the root's law in a directory one parent made a project still collides with
/// the other parent's edit of that law.
#[test]
fn post_merge_reads_each_parent_with_the_projects_it_holds() {
    let (dir, id) = nested_pins();
    let root = dir.path();
    write(
        root,
        "sub/foo.rs",
        &format!("pub fn foo() -> u32 {{\n    // § {id}.a\n    1\n}}\n"),
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(
        root,
        &["commit", "-q", "--no-verify", "-m", "marker in sub"],
    );
    git(root, &["checkout", "-q", "-b", "text"]);
    let note = read(root, "docs/decisions/n.md");
    write(
        root,
        "docs/decisions/n.md",
        &note.replace("Cents drop.", "Cents always drop."),
    );
    git(root, &["commit", "-q", "--no-verify", "-am", "text"]);
    git(root, &["checkout", "-q", "main"]);
    write(root, "sub/AGENTS.md", &read(root, "AGENTS.md"));
    write(
        root,
        "sub/foo.rs",
        &read(root, "sub/foo.rs").replace("    1\n", "    2\n"),
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "extract sub"]);
    let (out, ok) = git_through_hooks(
        root,
        &["merge", "--no-ff", "--no-edit", "--no-verify", "text"],
    );
    assert!(ok, "{out}");
    assert!(
        out.contains(&format!(
            "semantic collision: § {id}: one parent changed the law, the other changed a marker"
        )),
        "{out}"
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
    run(root, &["install", "--dry-run"])
        .success()
        .stderr(predicate::str::contains("  would DELETE "));
    assert!(old.exists());
    run(root, &["install", "--write"])
        .success()
        .stderr(predicate::str::contains("  DELETE ").and(predicate::str::contains("would").not()));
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

/// A repository on `main` whose `pay.py` marker of `pay` is pinned and committed, the id
/// returned.
fn pinned_on_main() -> (tempfile::TempDir, String) {
    let dir = installed();
    let root = dir.path();
    write(
        root,
        "docs/decisions/pay.md",
        "# N\n\n**§ +pay Pay rounds down.**\n",
    );
    write(
        root,
        "pay.py",
        "def pay(x):\n    # § +pay\n    return int(x)\n",
    );
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "main"]);
    let id = read(root, "pay.py")
        .split("# § ")
        .nth(1)
        .unwrap()
        .chars()
        .take(9)
        .collect();
    (dir, id)
}

/// Defect: a `default-branch` changed on the default branch in the same commit made it read as
/// a branch not shared, so a drift went through as a warning.
#[test]
fn a_default_branch_changed_on_the_default_branch_still_blocks_its_commit() {
    let (dir, _) = pinned_on_main();
    let root = dir.path();
    let agents =
        read(root, "AGENTS.md").replacen("<silcrow ", "<silcrow default-branch=\"other\" ", 1);
    write(root, "AGENTS.md", &agents);
    write(
        root,
        "pay.py",
        &read(root, "pay.py").replace("int(x)", "round(x)"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "bypass");
    assert!(!ok, "{out}");
    assert!(out.contains("  ERR [.] pay.py:2: "), "{out}");
    assert!(!out.contains("is not shared"), "{out}");
}

/// Defect: the one `accept` call of a refused commit named the copy of the index the hook reads,
/// gone once it returns.
#[test]
fn a_refused_commit_names_an_accept_that_runs_in_the_worktree() {
    let (dir, id) = pinned_on_main();
    let root = dir.path();
    write(
        root,
        "pay.py",
        &read(root, "pay.py").replace("int(x)", "round(x)"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "drift");
    assert!(!ok, "{out}");
    assert!(
        out.contains(&format!("in one call: `silcrow accept {id}`")),
        "{out}"
    );
    assert!(!out.contains("silcrow-index"), "{out}");
}

/// Defect: a bare drifted marker made `fix` fail inside `pre-commit`, which refused the commit on
/// a branch not shared instead of warning.
#[test]
fn a_bare_drift_on_a_branch_not_shared_warns_and_lets_the_commit_through() {
    let (dir, id) = pinned_on_main();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    write(
        root,
        "pay.py",
        &format!("def pay(x):\n    # § {id}\n    return round(x)\n"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "wip");
    assert!(ok, "{out}");
    assert!(out.contains("  WRN [.] pay.py:2: "), "{out}");
    assert!(!out.contains("ERR"), "{out}");
    assert!(out.contains("The branch `feature` is not shared"), "{out}");
    assert!(
        read(root, "pay.py").contains(&format!("# § {id}\n")),
        "nothing written back"
    );
}

/// pga7yfvm9.e, gyhzk1qye.d: on a branch not shared, a `fix` the hook cannot run is warned with
/// every other finding of the staged tree: its own error, a stray marker, and the harness by its
/// workspace path.
#[test]
fn a_refused_fix_on_a_branch_not_shared_warns_every_finding() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let sub = root.join("sub");
    git(root, &["init", "-q", "-b", "main", "--template="]);
    write(root, "sub/AGENTS.md", "<silcrow>\n</silcrow>\n");
    run(&sub, &["install", "--write"]).success();
    write(
        root,
        "sub/docs/decisions/x.md",
        "# X\n\n**§ +l1 One law.**\n\n**§ +l2 Two law.**\n",
    );
    run(&sub, &["fix", "--write"]).success();
    let note = read(root, "sub/docs/decisions/x.md");
    let ids: Vec<&str> = note.split("id=\"").skip(1).map(|s| &s[..9]).collect();
    let (one, two) = (ids[0].to_string(), ids[1].to_string());
    write(
        root,
        "sub/src/lib.rs",
        &format!("fn f() {{\n    // § {one}\n    let _ = 1;\n}}\nfn g() {{\n    // § {two}\n    let _ = 2;\n}}\n"),
    );
    run(&sub, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "main"]);
    let kept = format!("# X\n\n**§ <a id=\"{one}\">{one}</a> One law.**\n");
    write(root, "sub/docs/decisions/x.md", &kept);
    let code = read(root, "sub/src/lib.rs");
    write(
        root,
        "sub/src/lib.rs",
        &code[..code.find("fn g()").unwrap()],
    );
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "drop two"]);
    git(root, &["checkout", "-q", "-b", "feature"]);
    write(
        root,
        "sub/docs/decisions/x.md",
        &format!("{kept}\n**§ +l2 Two law.**\n"),
    );
    write(root, "outside.rs", &format!("// § {one}\nfn x() {{}}\n"));
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "wip");
    assert!(ok, "{out}");
    assert!(out.contains(&format!("WRN § +l2 mints {two}")), "{out}");
    assert!(out.contains("WRN outside.rs:1:"), "{out}");
    assert!(!out.contains("silcrow-index"), "{out}");
}

/// pga7yfvm9.e, gyhzk1qye.d: on a branch not shared, a commit let through is warned of what its
/// index records, a `+name` that `fix` minted in the copy of another project included, whether
/// `fix` failed or the check did.
#[test]
fn a_commit_let_through_is_warned_of_the_index_as_staged() {
    let dir = installed();
    let root = dir.path();
    for sub in ["a", "b"] {
        write(root, &format!("{sub}/AGENTS.md"), "<silcrow>\n</silcrow>\n");
        run(&root.join(sub), &["install", "--write"]).success();
        write(
            root,
            &format!("{sub}/docs/decisions/{sub}.md"),
            &format!("# {sub}\n\n**§ +{sub}1 Law {sub}.**\n"),
        );
        write(
            root,
            &format!("{sub}/src/lib.rs"),
            &format!("fn f() {{\n    // § +{sub}1\n    let _ = 1;\n}}\n"),
        );
        run(&root.join(sub), &["fix", "--write"]).success();
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "main"]);
    git(root, &["checkout", "-q", "-b", "feature"]);
    let unminted = |name: &str| {
        let note = read(root, "a/docs/decisions/a.md");
        write(
            root,
            "a/docs/decisions/a.md",
            &format!("{note}\n**§ +{name} Unminted law {name}.**\n"),
        );
        let code = read(root, "a/src/lib.rs");
        write(
            root,
            "a/src/lib.rs",
            &format!("{code}\nfn {name}() {{\n    // § +{name}\n    let _ = 2;\n}}\n"),
        );
    };
    unminted("a2");
    let b = read(root, "b/src/lib.rs");
    let pin = b.split('@').nth(1).unwrap()[..5].to_string();
    write(
        root,
        "b/src/lib.rs",
        &b.replace(&format!("@{pin}"), "")
            .replace("let _ = 1;", "let _ = 9;"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "fix fails");
    assert!(ok && out.contains("§ +a2 must be resolved"), "{out}");
    unminted("a3");
    let note = read(root, "b/docs/decisions/b.md");
    write(
        root,
        "b/docs/decisions/b.md",
        &format!("{note}\n**§ +b2 A law no code carries.**\n"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "check fails");
    assert!(ok && out.contains("§ +a3 must be resolved"), "{out}");
}

/// k4b5m9ywj.c: each hook checks the commit it would record with no comparison point, so under
/// `drafts="error"` a commit on the default branch, a merge into it and a push to it that hold
/// a draft go through, the draft listed apart.
#[test]
fn the_hooks_list_drafts_apart_under_drafts_error() {
    let dir = installed();
    let root = dir.path();
    let agents = read(root, "AGENTS.md");
    write(
        root,
        "AGENTS.md",
        &agents.replacen("<silcrow ", "<silcrow drafts=\"error\" ", 1),
    );
    write(root, "docs/decisions/n.md", LAW);
    write(root, "pay.py", CODE);
    run(root, &["fix", "--write"]).success();
    git(root, &["add", "."]);
    git(root, &["commit", "-q", "--no-verify", "-m", "base"]);
    git(root, &["checkout", "-q", "-b", "spec"]);
    write(
        root,
        "docs/decisions/n.md",
        &format!(
            "{}\n- (+)? A negative amount rounds toward zero.\n",
            read(root, "docs/decisions/n.md")
        ),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "a draft");
    assert!(ok, "{out}");
    git(root, &["checkout", "-q", "main"]);
    let (out, ok) = git_through_hooks(
        root,
        &["merge", "-q", "--no-ff", "-m", "merge the spec", "spec"],
    );
    assert!(ok, "pre-merge-commit refused the draft: {out}");
    assert!(out.contains("Not implemented, not pinned:"), "{out}");
    let remote = tempdir().unwrap();
    git(remote.path(), &["init", "-q", "--bare"]);
    git(
        root,
        &["remote", "add", "origin", remote.path().to_str().unwrap()],
    );
    let (out, ok) = git_through_hooks(root, &["push", "-q", "origin", "main"]);
    assert!(ok, "pre-push refused the draft: {out}");
    git(root, &["fetch", "-q", "origin"]);
    write(root, "pay.py", &format!("{}\n", read(root, "pay.py")));
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "on the shared default branch");
    assert!(ok, "pre-commit refused the draft: {out}");
    assert!(out.contains("Not implemented, not pinned:"), "{out}");
}

/// h36xkjqaa, pga7yfvm9.b: `pre-commit` pins and restages a file whose name git quotes.
#[cfg(unix)]
#[test]
fn pre_commit_fixes_a_staged_file_whose_name_git_quotes() {
    let dir = installed();
    let root = dir.path();
    let note = "docs/decisions/n.md";
    write(root, note, LAW);
    write(root, "pay.py", CODE);
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "pay");
    assert!(ok, "{out}");
    let id = read(root, note).split("id=\"").nth(1).unwrap()[..9].to_string();
    let code = "pay\"\u{1}\n\\.py";
    write(root, code, &CODE.replace("+pay", &id));
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "quoted");
    assert!(ok, "{out}");
    assert!(read(root, code).contains(&format!("# § {id}.a@")));
    assert_eq!(git_out(root, &["status", "--porcelain"]), "");
}

/// dveb6b5vj.a: a law one parent moved whole to another note is not one it changed, and a marker
/// in a file the other renamed is not one it added.
#[test]
fn post_merge_reads_a_moved_law_and_a_renamed_code_file_as_unchanged() {
    let (dir, id) = nested_pins();
    let root = dir.path();
    write(
        root,
        "docs/decisions/other.md",
        "# O\n\n**§ +other Another law holds.**\n",
    );
    write(root, "src/other.rs", "// § +other\npub fn other() {}\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "other");
    assert!(ok, "{out}");
    let (note, other) = (
        read(root, "docs/decisions/n.md"),
        read(root, "docs/decisions/other.md"),
    );
    git(root, &["checkout", "-q", "-b", "law"]);
    let law = &note[note.find("**").unwrap()..];
    write(root, "docs/decisions/n.md", "# N\n");
    write(root, "docs/decisions/other.md", &format!("{other}\n{law}"));
    git(
        root,
        &["commit", "-q", "--no-verify", "-am", "move the law"],
    );
    git(root, &["checkout", "-q", "main"]);
    git(root, &["mv", "src/pay.rs", "src/cents.rs"]);
    git(root, &["commit", "-q", "--no-verify", "-am", "rename"]);
    let args = ["merge", "--no-ff", "--no-edit", "--no-verify", "law"];
    let (out, ok) = git_through_hooks(root, &args);
    assert!(ok, "{out}");
    assert!(!out.contains("semantic collision: §"), "{id}: {out}");
    run(root, &["hook", "post-merge"]).success();
}

/// Projects `a`, `b` and `c` below a root that is none, each closed and committed on `main`. `b`
/// carries the law of `a`, whose id comes second.
fn three_projects() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main", "--template="]);
    write(root, "README.md", "# Root\n");
    // It quotes the tag, and a colon after a dot, as prose does: neither makes a project of the
    // root nor names one.
    write(
        root,
        "AGENTS.md",
        "# Root\n\nA project is a folder whose `AGENTS.md` holds a `<silcrow>` block.: see `a`.\n",
    );
    for key in ["a", "b", "c"] {
        write(root, &format!("{key}/AGENTS.md"), "# P\n");
        run(&root.join(key), &["install", "--write"]).success();
    }
    write(root, "a/docs/decisions/n.md", LAW);
    write(root, "a/pay.py", CODE);
    run(&root.join("a"), &["fix", "--write"]).success();
    let id = read(root, "a/pay.py");
    let id = id.split("# § ").nth(1).unwrap()[..9].to_string();
    write(
        root,
        "b/bill.py",
        &format!("def bill(x):\n    # § a:{id}.a\n    return int(x) + 1\n"),
    );
    write(
        root,
        "c/docs/decisions/n.md",
        "# C\n\n**§ +c A case keeps its limit.**\n\nThe rest.: none.\n",
    );
    write(
        root,
        "c/c.py",
        "def c(x):\n    # § +c\n    return min(x, 9)\n",
    );
    run(root, &["fix", "--all", "--write"]).success();
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "base");
    assert!(ok, "{out}");
    run(root, &["check", "--all"]).success();
    (dir, id)
}

/// gyhzk1qye.g: a commit that touches no project says nothing and reads none, and a marker it
/// brings outside every project is still refused.
#[test]
fn a_commit_outside_every_project_ends_at_once() {
    let (dir, id) = three_projects();
    let root = dir.path();
    write(root, "c/c.py", &read(root, "c/c.py").replace("9", "8"));
    git(root, &["commit", "-q", "--no-verify", "-am", "break c"]);
    write(root, "README.md", "# Root\n\nMore.\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "docs");
    assert!(ok, "{out}");
    assert_eq!(out, "");
    write(root, "tool.py", &format!("# § a:{id}.a\nx = 1\n"));
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "stray");
    assert!(!ok, "{out}");
    assert!(
        out.contains("tool.py:1:") && out.contains("outside every project"),
        "{out}"
    );
}

/// gyhzk1qye.g: a commit of more paths than one command line holds is read whole.
#[test]
fn a_commit_of_a_vendored_tree_outside_every_project_passes() {
    let (dir, id) = three_projects();
    let root = dir.path();
    let deep = ["d".repeat(200), "e".repeat(200), "f".repeat(200)].join("/");
    for n in 0..3500 {
        write(root, &format!("vendor/{deep}/{n}.js"), "x\n");
    }
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "vendor");
    assert!(ok, "{out}");
    for n in 0..3500 {
        write(root, &format!("vendor/{deep}/{n}.js"), "y\n");
    }
    write(root, "vendor/z.py", &format!("# § a:{id}.a\nx = 1\n"));
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "stray");
    assert!(!ok && out.contains("vendor/z.py:1:"), "{out}");
}

/// gyhzk1qye.g: a commit checks the projects it touches and those that cite a law it may have
/// moved, and no other.
#[test]
fn a_commit_checks_the_projects_it_can_break_alone() {
    let (dir, _) = three_projects();
    let root = dir.path();
    write(root, "c/c.py", &read(root, "c/c.py").replace("9", "8"));
    git(root, &["commit", "-q", "--no-verify", "-am", "break c"]);
    write(root, "a/new.py", "x = 1\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "a alone");
    assert!(ok && !out.contains("[c]"), "{out}");
    // Code of `a` alone changes no law, so a break of `b`, which cites `a`, waits for its own.
    let bill = read(root, "b/bill.py");
    write(root, "b/bill.py", &bill.replace("+ 1", "+ 2"));
    git(root, &["commit", "-q", "--no-verify", "-am", "break b"]);
    write(root, "a/new.py", "x = 2\n");
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "a code alone");
    assert!(ok && !out.contains("[b]"), "{out}");
    write(root, "b/bill.py", &bill);
    git(root, &["commit", "-q", "--no-verify", "-am", "mend b"]);
    // The law of `a` moves, its own pins accepted: the pin of `b` reads the old text.
    let note = read(root, "a/docs/decisions/n.md");
    write(
        root,
        "a/docs/decisions/n.md",
        &note.replace("Cents drop.", "Cents never round up."),
    );
    run(&root.join("a"), &["accept", "--drifted", "--write"]);
    git(root, &["add", "a"]);
    let (out, ok) = commit(root, "a moves its law");
    assert!(!ok, "{out}");
    assert!(
        out.contains("[b] bill.py:2:") && !out.contains("[c]"),
        "{out}"
    );
}

/// gyhzk1qye.g: a digest carried from another project, and one written before its law changed,
/// are refused in the project the commit touches.
#[test]
fn a_commit_refuses_a_digest_that_reads_another_tree() {
    let (dir, id) = three_projects();
    let root = dir.path();
    let pinned = read(root, "b/bill.py");
    let pin = pinned.lines().nth(1).unwrap().trim();
    write(
        root,
        "c/taken.py",
        &format!("def taken(x):\n    {pin}\n    return round(x)\n"),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "taken");
    assert!(!ok && out.contains("[c] taken.py:2:"), "{out}");
    git(root, &["rm", "-q", "--cached", "c/taken.py"]);
    fs::remove_file(root.join("c/taken.py")).unwrap();
    let note = read(root, "a/docs/decisions/n.md");
    write(
        root,
        "a/docs/decisions/n.md",
        &note.replace("Cents drop.", "Cents stay."),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "reused");
    assert!(
        !ok && out.contains(&format!("[a] pay.py:2: § {id}.a changed")),
        "{out}"
    );
}

/// gyhzk1qye.g: a rebase and a merge are checked once, on the projects they changed.
#[test]
fn a_rebase_and_a_merge_check_the_projects_they_changed() {
    let (dir, _) = three_projects();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "side"]);
    for n in 0..3 {
        write(root, &format!("a/s{n}.py"), "x = 1\n");
        git(root, &["add", "."]);
        git(root, &["commit", "-q", "--no-verify", "-m", "side"]);
    }
    git(root, &["checkout", "-q", "main"]);
    write(root, "c/c.py", &read(root, "c/c.py").replace("9", "8"));
    git(root, &["commit", "-q", "--no-verify", "-am", "break c"]);
    git(root, &["checkout", "-q", "side"]);
    let rebase = git_cmd(root)
        .args(["rebase", "-q", "main"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&rebase.stderr).into_owned();
    // Git sends what a hook prints to its standard error. The rebase brought the break of `c` under `side`, and nothing of `a` or `b` moved.
    assert_eq!(out.matches("Graph is broken").count(), 1, "{out}");
    assert!(out.contains("[c] c.py:2:") && !out.contains("[a]"), "{out}");
    git(root, &["checkout", "-q", "main"]);
    let merge = git_cmd(root)
        .args(["merge", "-q", "--ff-only", "side"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&merge.stderr).into_owned();
    // `side` adds files to `a` alone, and `c` was broken on `main` before it.
    assert!(!out.contains("[c]"), "{out}");
}

/// gyhzk1qye.g: a change of a block may move any file from one project to another.
#[test]
fn a_commit_that_changes_a_block_checks_every_project() {
    let (dir, _) = three_projects();
    let root = dir.path();
    write(root, "c/c.py", &read(root, "c/c.py").replace("9", "8"));
    git(root, &["commit", "-q", "--no-verify", "-am", "break c"]);
    write(
        root,
        "a/AGENTS.md",
        &format!("{}\nMore.\n", read(root, "a/AGENTS.md")),
    );
    git(root, &["add", "."]);
    let (out, ok) = commit(root, "block");
    assert!(!ok && out.contains("[c] c.py:2:"), "{out}");
}
