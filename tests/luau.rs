//! A `.lua` file that holds Luau pins as a `.luau` one, and a plain Lua file keeps its grammar.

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

fn read(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

/// A project with one law, whose id comes second, marked in `src/keep.py`.
fn project() -> (tempfile::TempDir, String) {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let status = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main", "--template="])
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success());
    write(root, "AGENTS.md", "<silcrow>\n</silcrow>\n");
    run(root, &["install", "--write"]).success();
    write(
        root,
        "docs/decisions/n.md",
        "# N\n\n**§ +cap A total never exceeds the cap.**\n",
    );
    write(
        root,
        "src/keep.py",
        "def keep(x):\n    # § +cap\n    return min(x, 9)\n",
    );
    run(root, &["fix", "--write"]).success();
    let id = read(root, "docs/decisions/n.md");
    let id = id.split("id=\"").nth(1).unwrap()[..9].to_string();
    (dir, id)
}

/// The digest of the one marker `text` holds.
fn digest(text: &str) -> String {
    let at = text.find('@').expect("a pinned marker") + 1;
    text[at..at + 5].to_string()
}

/// The pin of the plain script below as silcrow 0.5.2 wrote it.
const PLAIN: &str = "pn3m4";

const TYPED: [(&str, &str); 2] = [
    ("local", "-- § CAP\nlocal x: string = \"a\"\nreturn x\n"),
    (
        "alias",
        "-- § CAP\ntype T = { a: string }\nlocal t: T = { a = \"b\" }\nreturn t\n",
    ),
];

/// k6rfj5k37.n: each typed script pins to the digest its `.luau` twin has, passes `check` with
/// the fallback warning, and drifts on its own edit.
#[test]
fn a_lua_file_that_holds_luau_pins_as_its_luau_twin() {
    let (dir, id) = project();
    let root = dir.path();
    for (name, text) in TYPED {
        let text = text.replace("CAP", &id);
        write(root, &format!("src/{name}.lua"), &text);
        write(root, &format!("twin/{name}.luau"), &text);
    }
    run(root, &["fix", "--write"]).success();
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains(
            "src/local.lua: `.luau` has no tested grammar",
        ))
        .stdout(predicate::str::contains("does not parse").not());
    for (name, _) in TYPED {
        let (lua, luau) = (
            read(root, &format!("src/{name}.lua")),
            read(root, &format!("twin/{name}.luau")),
        );
        assert_eq!(digest(&lua), digest(&luau), "{name}");
    }
    let local = read(root, "src/local.lua");
    write(root, "src/local.lua", &local.replace("\"a\"", "\"b\""));
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/local.lua:1: § {id} changed since its pin"
        )));
    run(root, &["accept", &id, "--write"]).success();
    run(root, &["check"]).success();
}

/// k6rfj5k37.n: a plain Lua file keeps the grammar, which reads through its layout, and its pin
/// is the one an earlier release wrote.
#[test]
fn a_plain_lua_file_keeps_its_grammar_and_its_pin() {
    let (dir, id) = project();
    let root = dir.path();
    let text = format!("local function f(a)\n  -- § {id}\n  return a + 1\nend\nreturn f\n");
    write(root, "src/plain.lua", &text);
    run(root, &["fix", "--write"]).success();
    let pinned = read(root, "src/plain.lua");
    assert_eq!(digest(&pinned), PLAIN);
    write(
        root,
        "src/plain.lua",
        &pinned.replace("a + 1", "a   +   1 -- one more"),
    );
    run(root, &["check"])
        .success()
        .stdout(predicate::str::contains("no tested grammar").not());
}

/// k6rfj5k37.n: a file broken in Lua and in Luau still fails, at its line.
#[test]
fn a_lua_file_broken_in_both_languages_still_fails() {
    let (dir, id) = project();
    let root = dir.path();
    for broken in [
        "local x: string =",
        "type T = { a:",
        "type T = { a: tréing }",
        "return a +",
    ] {
        let text = format!("local function f()\n  -- § {id}\n  {broken}\n  return 1\nend\n");
        write(root, "src/broken.lua", &text);
        run(root, &["fix", "--write"]).failure();
        run(root, &["check"])
            .failure()
            .stdout(predicate::str::contains(
                "does not parse with the tree-sitter grammar",
            ))
            .stderr(predicate::str::contains("panicked").not())
            .stdout(predicate::str::contains("src/broken.lua:"));
    }
}

/// k6rfj5k37.n: a type added to a pinned Lua file, or taken out, drifts its pin, and `check`,
/// `diff` and `accept` read both sides.
#[test]
fn a_script_that_gains_or_loses_its_types_drifts_and_is_accepted() {
    let (dir, id) = project();
    let root = dir.path();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    };
    let plain = format!("local function f(a)\n  -- § {id}\n  return a + 1\nend\nreturn f\n");
    write(root, "src/f.lua", &plain);
    run(root, &["fix", "--write"]).success();
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "plain"]);
    let typed = |text: &str| text.replace("f(a)", "f(a: number)");
    let plain = |text: &str| text.replace("f(a: number)", "f(a)");
    for (step, edit) in [
        ("typed", &typed as &dyn Fn(&str) -> String),
        ("plain", &plain),
    ] {
        write(root, "src/f.lua", &edit(&read(root, "src/f.lua")));
        run(root, &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "src/f.lua:2: § {id} changed since its pin"
            )));
        run(root, &["diff", "--law", &id])
            .success()
            .stdout(predicate::str::contains("src/f.lua"));
        run(root, &["accept", &id, "--write"]).success();
        run(root, &["check"]).success();
        git(&["commit", "-qam", step, "--no-verify"]);
    }
}

/// k6rfj5k37.n, d1bc2zca5.f: silcrow 0.5.2 pinned a function with no type in a script typed
/// elsewhere, and a plain script. `fix --remint` re-pins the first, and the second keeps its pin.
#[test]
fn a_remint_carries_a_typed_script_the_last_release_pinned() {
    let (dir, id) = project();
    let root = dir.path();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    };
    let plain = format!("local function f(a)\n  -- § {id}@{PLAIN}\n  return a + 1\nend\n");
    let mixed = format!("{plain}\nlocal function g(x: number)\n  return x\nend\nreturn f\n");
    write(root, "src/plain.lua", &format!("{plain}return f\n"));
    write(root, "src/mixed.lua", &mixed);
    let now = common::binary_scheme();
    common::record_scheme(root, &now.replace("lua=30", "lua=26"));
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "by 0.5.2"]);
    run(root, &["check"])
        .failure()
        .stdout(predicate::str::contains("fix --remint"));
    run(root, &["fix", "--remint", "--write"]).success();
    assert_eq!(digest(&read(root, "src/plain.lua")), PLAIN);
    assert_ne!(digest(&read(root, "src/mixed.lua")), PLAIN);
    run(root, &["check"]).success();
}
