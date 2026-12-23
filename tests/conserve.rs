//! A write of Silcrow keeps the state of every pin (t01d8tt8q, § pzfzza8xe). Each writing
//! verb runs on one tree whose pins it touches: in each project a pin that holds, one that had
//! drifted, and one that holds around a marker that had drifted, all three on code the write
//! moves something under. The states are read by `check` before and after it.
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[path = "matrix/repo.rs"]
#[allow(dead_code)]
mod repo;

mod common;

use repo::{Repo, Template};

const CODE: [&str; 2] = ["src/m.py", "svc/src/m.py"];

/// Two projects whose code pins the same laws of the root, published.
struct World {
    r: Repo,
    gone: String,
    named: String,
    citing: String,
}

fn functions(prefix: &str) -> String {
    ["held", "drifted", "around"]
        .map(|name| {
            format!(
                "def {name}(amount, log):\n    # § {prefix}+citing.a\n    log.append(1)\n    # § {prefix}+gone\n    if amount > 100:\n        raise ValueError(\"limit\")\n    # § end {prefix}+gone\n    return amount\n"
            )
        })
        .join("\n\n")
}

fn world() -> World {
    static BUILT: OnceLock<(Template, [String; 3])> = OnceLock::new();
    let (template, [gone, named, citing]) = BUILT.get_or_init(build);
    World {
        r: Repo::from(template),
        gone: gone.clone(),
        named: named.clone(),
        citing: citing.clone(),
    }
}

fn build() -> (Template, [String; 3]) {
    let r = Repo::empty();
    Template::init(&r, &["svc"]);
    let block = r.read("AGENTS.md");
    let start = block.find("docs=\"").unwrap();
    let end = start + 6 + block[start + 6..].find('"').unwrap();
    let block = format!("{}docs=\"docs/*.md{}", &block[..start], &block[end..]);
    r.write("AGENTS.md", &block);
    r.write(
        "docs/decisions/a.md",
        "# A\n\n**§ +gone An amount over the limit is refused.**\n\n**§ +named A name is trimmed before it is read.**\n",
    );
    r.write(
        "docs/decisions/b.md",
        "# B\n\n**§ +citing An error names the field.**\n\n- (+) The field is named as [+named](a.md#+named) reads it.\n",
    );
    r.write(
        "src/n.py",
        "def trim(name):\n    # § +named\n    return name.strip()\n",
    );
    r.write(CODE[0], &functions(""));
    r.write(CODE[1], &functions(".:"));
    let guide = ["Held", "Drifted"]
        .map(|title| format!("## {title}\n\n<!-- § +citing -->\nAn error names it.\n"));
    r.write("docs/guide.md", &format!("# Guide\n\n{}", guide.join("\n")));
    r.ok("", &["fix", "--all", "--write"]);
    r.commit("main");
    let id = |rel: &str, sentence: &str| {
        let note = r.read(rel);
        let line = note.lines().find(|l| l.contains(sentence)).unwrap();
        line.split("id=\"").nth(1).unwrap()[..9].to_string()
    };
    let gone = id("docs/decisions/a.md", "over the limit");
    let named = id("docs/decisions/a.md", "is trimmed");
    let citing = id("docs/decisions/b.md", "names the field");
    let o = r.sx("", &["check", "--all"]);
    assert!(o.ok, "{}", o.text);
    (Template::snapshot(&r), [gone, named, citing])
}

impl World {
    /// Edits the code of `drifted` outside its nested span, and that of `around` inside it.
    fn drift(&self) {
        for rel in CODE {
            let code = self.r.read(rel);
            let (before, after) = code.split_once("def drifted").unwrap();
            let after = after.replacen("append(1)", "append(2)", 1);
            let (middle, last) = after.split_once("def around").unwrap();
            let last = last.replacen("> 100", "> 200", 1);
            let code = format!("{before}def drifted{middle}def around{last}");
            self.r.write(rel, &code);
        }
        self.r.replace("docs/guide.md", "Drifted", "Drifted since");
    }

    /// Each pin `check` calls drifted, by its file, the function or section that holds it, and
    /// whether it is the marker of the law `gone`.
    fn drifts(&self) -> BTreeSet<(String, String, bool)> {
        let o = self.r.sx("", &["check", "--all"]);
        let mut out = BTreeSet::new();
        for rel in CODE.iter().chain(&["src/n.py", "docs/guide.md"]) {
            let text = self.r.read(rel);
            let mut within = "";
            for (idx, line) in text.lines().enumerate() {
                if line.starts_with("def ") || line.starts_with("## ") {
                    within = line;
                }
                let (project, own) = match rel.strip_prefix("svc/") {
                    Some(own) => ("svc", own),
                    None => (".", *rel),
                };
                let at = format!("[{project}] {own}:{}: § ", idx + 1);
                let said = |l: &str| {
                    l.split_once(&at)
                        .is_some_and(|(_, after)| after.contains("changed since its pin"))
                };
                if o.text.lines().any(said) {
                    out.insert((rel.to_string(), within.into(), line.contains(&self.gone)));
                }
            }
        }
        out
    }

    fn accept_strike(&self) {
        self.r.strike_law(
            "docs/decisions/a.md",
            "An amount over the limit is refused.",
        );
    }
}

/// What a person changed before the verb runs, and the call.
type Case = (&'static str, fn(&World), fn(&World) -> Vec<String>);

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|a| a.to_string()).collect()
}

const CASES: [Case; 7] = [
    (
        "fix rewrites the path of a cite in a law's text",
        |w| {
            w.r.write("docs/decisions/core/a.md", &w.r.read("docs/decisions/a.md"));
            std::fs::remove_file(w.r.path("docs/decisions/a.md")).unwrap();
        },
        |_| args(&["fix", "--all"]),
    ),
    (
        "accept remints a law another one cites",
        |w| {
            w.r.replace("docs/decisions/a.md", "is trimmed before", "is cut before")
        },
        |w| args(&["accept", &w.named]),
    ),
    (
        "fix --remint remints a law another one cites",
        |w| {
            w.r.replace("docs/decisions/a.md", "is trimmed before", "is cut before")
        },
        |_| args(&["fix", "--all", "--remint"]),
    ),
    (
        "accept deletes the markers of a struck law",
        World::accept_strike,
        |w| args(&["accept", &w.gone]),
    ),
    (
        "compress deletes the markers of a struck law",
        |w| {
            w.accept_strike();
            w.r.commit("strike");
        },
        |w| args(&["compress", &w.gone, "--on-default-branch"]),
    ),
    (
        "squash deletes a struck mention",
        |w| {
            w.r.append(
                "docs/decisions/a.md",
                "\n**§ +brief A law of this change alone.**\n",
            );
            let guide = w.r.read("docs/guide.md");
            let guide = guide.replace("names it.\n", "names it.\n\n~~§ +brief~~\n");
            w.r.write("docs/guide.md", &guide);
            w.r.ok("", &["fix", "--write"]);
            w.r.strike_law("docs/decisions/a.md", "A law of this change alone.");
            for held in ["## Held", "## Drifted"] {
                assert!(w.r.read("docs/guide.md").contains(held));
            }
            w.r.ok("", &["accept", &w.citing, "--write"]);
        },
        |_| args(&["squash", "--on-default-branch"]),
    ),
    (
        "eject takes one project out",
        |_| {},
        |_| args(&["-C", "svc", "eject"]),
    ),
];

/// § pzfzza8xe, t01d8tt8q.j, xnsbksxv6.e: every verb that writes leaves each pin that held
/// holding and each that had drifted drifted, the drift of a marker it deletes on the pin around
/// it, and its dry run names the steps its write takes.
#[test]
fn a_write_keeps_the_state_of_every_pin() {
    for (name, change, call) in CASES {
        let w = world();
        change(&w);
        w.drift();
        let before = w.drifts();
        assert!(before.len() >= 4, "{name}: {before:?}");
        let mut call = call(&w);
        let steps = |out: &str| -> Vec<String> {
            out.lines()
                .filter(|l| l.contains("REPIN") || l.contains("UNMARK"))
                .map(|l| l.replace("would ", ""))
                .collect()
        };
        let dry: Vec<&str> = call.iter().map(String::as_str).collect();
        let dry = w.r.ok("", &dry);
        call.push("--write".into());
        let call: Vec<&str> = call.iter().map(String::as_str).collect();
        let wrote = w.r.ok("", &call);
        assert_eq!(steps(&dry), steps(&wrote), "{name}");
        let ejected = call.contains(&"eject");
        let unmarked = !w.r.read(CODE[0]).contains(&w.gone);
        let reminted = !w.r.read("src/n.py").contains(&w.named);
        let expected: BTreeSet<_> = before
            .into_iter()
            .filter(|(rel, ..)| !(ejected && rel.starts_with("svc/")))
            .filter(|(rel, ..)| !(reminted && rel == "src/n.py"))
            .map(|(rel, within, gone)| (rel, within, gone && !unmarked))
            .collect();
        assert_eq!(w.drifts(), expected, "{name}:\n{wrote}");
    }
}

/// § pzfzza8xe: the pre-commit hook moves a note and re-pins what the path of its cite moves
/// in every project, so the commit is closed.
#[test]
fn the_hook_repins_what_its_rewrite_moves() {
    let w = world();
    w.r.git(&["checkout", "-q", "-b", "br"]);
    std::fs::create_dir_all(w.r.path("docs/decisions/core")).unwrap();
    w.r.git(&["mv", "docs/decisions/a.md", "docs/decisions/core/a.md"]);
    let o = w.r.sx("", &["hook", "pre-commit"]);
    assert!(o.ok, "{}", o.text);
    let staged = w.r.git(&["diff", "--cached", "--name-only"]);
    for rel in CODE {
        assert!(staged.contains(rel), "{staged}");
    }
    assert_eq!(w.r.git(&["diff", "--name-only"]), "");
    let o = w.r.sx("", &["check", "--all"]);
    assert!(o.ok, "{}", o.text);
}

/// § pzfzza8xe, t01d8tt8q.l: a pin accepted since `HEAD` holds, so `fix`, which pins a marker
/// inside it, keeps it, and one that had drifted stays drifted.
#[test]
fn a_new_nested_pin_keeps_the_pin_around_it() {
    let w = world();
    for rel in CODE {
        let code = w.r.read(rel).replace("(\"limit\")", "(\"over\")");
        w.r.write(rel, &code);
    }
    w.r.ok("", &["accept", &w.citing, &w.gone, "--write"]);
    let o = w.r.sx("", &["check", "--all"]);
    assert!(o.ok, "{}", o.text);
    w.drift();
    let before = w.drifts();
    let raise = "        raise ValueError(\"over\")\n";
    for (rel, prefix) in CODE.iter().zip(["", ".:"]) {
        let addr = format!("{prefix}{}", w.named);
        let nested = format!("        # § {addr}\n{raise}        # § end {addr}\n");
        let code = w.r.read(rel).replace(raise, &nested);
        w.r.write(rel, &code);
    }
    let dry = w.r.ok("", &["fix", "--all"]);
    let wrote = w.r.ok("", &["fix", "--all", "--write"]);
    assert_eq!(dry.matches("would REPIN").count(), 2, "{dry}");
    assert_eq!(wrote.matches("REPIN").count(), 2, "{wrote}");
    assert_eq!(w.drifts(), before, "{wrote}");
}

/// § pzfzza8xe: `accept` of a marker written inside a pin that held keeps that pin, though the new
/// span is cut out of it, and its dry run says so.
#[test]
fn an_accept_of_a_nested_marker_keeps_the_pin_around_it() {
    let w = world();
    let raise = "        raise ValueError(\"limit\")\n";
    let nested = format!("        # § {0}\n{raise}        # § end {0}\n", w.named);
    w.r.write(CODE[0], &w.r.read(CODE[0]).replacen(raise, &nested, 1));
    let dry = w.r.ok("", &["accept", &w.named]);
    assert_eq!(dry.matches("[.] would REPIN").count(), 1, "{dry}");
    assert!(!w.r.read(CODE[0]).contains(&format!("§ {}@", w.named)));
    let wrote = w.r.ok("", &["accept", &w.named, "--write"]);
    assert_eq!(wrote.matches("[.] REPIN").count(), 1, "{wrote}");
    let o = w.r.sx("", &["check", "--all"]);
    assert!(o.ok, "{}", o.text);
}

/// b73qzqyt9.f: a project named in struck text may move, and the text keeps the name it was
/// struck with.
#[test]
fn a_struck_pointer_outlives_the_project_it_names() {
    let r = Repo::empty();
    Template::init(&r, &["svc"]);
    r.write(
        "svc/docs/decisions/a.md",
        "# A\n\n**§ +kept A name is trimmed before it is read.**\n",
    );
    r.write(
        "svc/src/n.py",
        "# § +kept\ndef trim(name):\n    return name.strip()\n",
    );
    r.ok("", &["fix", "--all", "--write"]);
    let note = r.read("svc/docs/decisions/a.md");
    let id = &note.split("id=\"").nth(1).unwrap()[..9];
    let cite = format!("[svc:{id}](../../svc/docs/decisions/a.md#{id})");
    r.write(
        "docs/decisions/b.md",
        &format!("# B\n\n**§ +errors An error names the field.**\n\n- (+) ~~It reads the name as {cite} does.~~\n"),
    );
    r.write(
        "src/m.py",
        "# § +errors\ndef fail(name):\n    raise ValueError(name)\n",
    );
    r.ok("", &["fix", "--all", "--write"]);
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.git(&["mv", "svc", "core"]);
    r.ok("", &["fix", "--all", "--write"]);
    r.commit("move");
    assert!(r.read("docs/decisions/b.md").contains(&cite));
    let o = r.sx("", &["check", "--all", "--base", "main"]);
    assert!(o.ok, "{}", o.text);
}

/// cmx8g7zp2.c: a nested project moved to the root of the repository, over a root `AGENTS.md` that
/// holds no block, is compared with what it published where it stood.
#[test]
fn a_project_moved_to_the_root_keeps_its_laws() {
    let r = Repo::empty();
    Template::init(&r, &["svc"]);
    r.write("AGENTS.md", "# Agents\n\nRead the guide.\n");
    r.write(
        "svc/docs/decisions/a.md",
        "# A\n\n**§ +kept A name is trimmed before it is read.**\n",
    );
    r.write(
        "svc/src/n.py",
        "# § +kept\ndef trim(name):\n    return name.strip()\n",
    );
    r.ok("svc", &["fix", "--write"]);
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.git(&["mv", "-f", "svc/AGENTS.md", "AGENTS.md"]);
    r.git(&["mv", "svc/docs", "docs"]);
    r.git(&["mv", "svc/src", "src"]);
    r.commit("move");
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(o.ok, "{}", o.text);
}

/// xnsbksxv6.l: a remint re-pins the drifted pins of its law in every project, as a re-pin does.
#[test]
fn a_remint_accepts_its_law_in_every_project() {
    let w = world();
    let code = "def trim(name):\n    # § .:+named\n    return name.strip()\n";
    w.r.write("svc/src/n.py", &code.replace("+named", &w.named));
    w.r.ok("", &["fix", "--all", "--write"]);
    w.r.commit("svc");
    for rel in ["src/n.py", "svc/src/n.py"] {
        w.r.replace(rel, "name.strip()", "name.strip(\" \")");
    }
    w.r.replace("docs/decisions/a.md", "is trimmed before", "is cut before");
    w.r.ok("", &["accept", &w.named, "--write"]);
    let o = w.r.sx("", &["check", "--all"]);
    assert!(o.ok, "{}", o.text);
}
