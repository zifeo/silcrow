//! One trace through the silcrow binary, in a throwaway git repository: each model state rendered
//! as notes and code, each step run with the binary and `--write`, its answer compared with the
//! spec's, then the files and the register compared with the state.
//!
//! The environment is built from nothing: its own HOME and git config, a test identity, the PATH
//! of the system. Nothing of the caller is read.
use super::itf::{Law, State, Step, Tree};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type Res<T> = Result<T, String>;

const S: &str = "\u{a7}";
const LAWS: [i64; 2] = [1, 2];
const LETTERS: [&str; 3] = ["a", "aa", "b"];
const SLOTS: [&str; 3] = ["p1", "p2", "c1"];
const WORDS: [&str; 3] = ["zero", "one", "two"];
const LEGACY: i64 = 9;

fn sentence(n: i64, ver: i64) -> String {
    format!(
        "Rule {} holds at version {}.",
        WORDS[n as usize], WORDS[ver as usize]
    )
}

fn letter_text(n: i64, k: &str) -> String {
    format!("Letter {k} of rule {}.", WORDS[n as usize])
}

fn note_path(n: i64) -> String {
    format!("docs/decisions/l{n}.md")
}

fn slot_path(slot: &str) -> String {
    if slot.starts_with('c') {
        format!("docs/decisions/{slot}.md")
    } else {
        format!("src/{slot}.rs")
    }
}

fn ptr_letter(p: i64) -> &'static str {
    match p % 10 {
        0 => "",
        c => LETTERS[c as usize - 1],
    }
}

/// The note of law `n`: its head as `fix` writes it, or provisional, then each letter in
/// authoring order with its body.
fn note(n: i64, law: Option<&Law>, ids: &Ids, provisional: bool) -> Res<String> {
    let mut out = format!("# L{n}\n");
    let Some(l) = law else {
        return Ok(out);
    };
    let words = sentence(n, l.ver);
    let text = if l.struck {
        format!("~~{words}~~")
    } else {
        words
    };
    if provisional {
        out += &format!("\n**{S} +l{n} {text}**\n");
    } else {
        let id = ids.get(l.id)?;
        let mut aliases = String::new();
        for a in &l.aliases {
            aliases += &format!("<a id=\"{}\"></a>", ids.get(*a)?);
        }
        out += &format!("\n**{S} <a id=\"{id}\">{id}</a>{aliases} {text}**\n");
    }
    for k in LETTERS {
        let Some(&a) = l.als.get(k) else {
            continue;
        };
        let indent = if k == "aa" { "  " } else { "" };
        let line = match a % 3 {
            0 => letter_text(n, k),
            1 => format!("~~{}~~", letter_text(n, k)),
            _ => "**Retired.**".to_string(),
        };
        out += &format!("\n{indent}- ({k}) {line}\n");
        for _ in 0..a / 3 {
            out += &format!("\n{indent}  | col | col |\n{indent}  | --- | --- |\n");
        }
    }
    Ok(out)
}

/// The text of a slot. A code pointer is a marker inside a function body, written bare: its
/// digest is a value `fix` derives, which the model abstracts away.
fn pointer(slot: &str, p: i64, ids: &Ids) -> Res<String> {
    let id = ids.get(p / 10)?;
    let k = ptr_letter(p);
    let address = if k.is_empty() {
        id.clone()
    } else {
        format!("{id}.{k}")
    };
    Ok(if slot.starts_with('c') {
        format!("# C\n\nSee [{S} {id}](l{}.md#{id}).\n", (p / 10) / 10)
    } else {
        format!("fn {slot}() -> u8 {{\n    // {S} {address}\n    run()\n}}\n")
    })
}

/// `text` with the digest of each marker dropped, `// § id@abcde` read as `// § id`.
fn bare(text: &str) -> String {
    let marker = format!("// {S} ");
    text.split_inclusive('\n')
        .map(
            |line| match (line.trim_start().starts_with(&marker), line.find('@')) {
                (true, Some(at)) => {
                    let end = line[at..].find('\n').map_or(line.len(), |n| at + n);
                    format!("{}{}", &line[..at], &line[end..])
                }
                _ => line.to_string(),
            },
        )
        .collect()
}

/// Every file a tree renders to, by path; a slot with no pointer has no file.
fn render(t: &Tree, ids: &Ids) -> Res<BTreeMap<String, Option<String>>> {
    let mut out = BTreeMap::new();
    for n in LAWS {
        out.insert(note_path(n), Some(note(n, t.laws.get(&n), ids, false)?));
    }
    for slot in SLOTS {
        let text = match t.ptrs.get(slot) {
            Some(&p) => Some(pointer(slot, p, ids)?),
            None => None,
        };
        out.insert(slot_path(slot), text);
    }
    Ok(out)
}

/// The real id of each model id, learned when the binary mints it. Distinct model ids must get
/// distinct real ids, and a model id always the same one.
#[derive(Default)]
struct Ids(BTreeMap<i64, String>);

impl Ids {
    fn get(&self, id: i64) -> Res<String> {
        self.0
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("model id {id} was never minted"))
    }

    fn learn(&mut self, id: i64, real: &str) -> Res<()> {
        if let Some(known) = self.0.get(&id) {
            if known != real {
                return Err(format!(
                    "model id {id} is {known}, the tree now says {real}"
                ));
            }
            return Ok(());
        }
        if let Some((other, _)) = self.0.iter().find(|(_, r)| r.as_str() == real) {
            return Err(format!("model ids {other} and {id} both mint {real}"));
        }
        self.0.insert(id, real.to_string());
        Ok(())
    }
}

/// The address each line of `out` names as drifted since its pin, with the `diff --law` it names.
fn drifted(out: &str) -> Vec<String> {
    out.lines()
        .filter(|l| l.contains("changed since its pin"))
        .filter_map(|l| l.split("silcrow diff --law ").nth(1))
        .filter_map(|rest| rest.split('`').next())
        .map(str::to_string)
        .collect()
}

/// A law or clause the report names with no code marker. The model abstracts which code carries
/// a law, as a block that switched the code duty off once let the replay do.
fn unowed(line: &str) -> bool {
    line.contains("has no code marker")
}

/// The kinds of error a `check` or `post-merge` report names, as silcrow.qnt's `errs`. A drift
/// since a pin is outside the model's alphabet, since the model abstracts pins: it is dropped,
/// and so is a missing code marker.
fn categories(out: &str) -> Res<Vec<String>> {
    let mut found = BTreeSet::new();
    for line in out.lines().filter(|l| {
        l.trim_start().starts_with("ERR") && !l.contains("changed since its pin") && !unowed(l)
    }) {
        let kind = if line.contains("content-hash does not match") {
            "hash"
        } else if line.contains("was never declared") || line.contains("never authored") {
            "unresolved"
        } else if line.contains("points at a struck law")
            || line.contains("points at a retired clause")
        {
            "struck"
        } else if line.contains("semantic collision") {
            "collision"
        } else {
            return Err(format!("an error the model does not know: {line}"));
        };
        found.insert(kind.to_string());
    }
    Ok(found.into_iter().collect())
}

pub struct World {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    ids: Ids,
    at: String,
}

impl World {
    pub fn new() -> Res<World> {
        let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let root = tmp.path().join("repo");
        let home = tmp.path().join("home");
        for dir in [&root, &home] {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(
            home.join("gitconfig"),
            "[user]\n\tname = test\n\temail = test@test\n[init]\n\tdefaultBranch = main\n",
        )
        .map_err(|e| e.to_string())?;
        Ok(World {
            _tmp: tmp,
            root,
            home,
            ids: Ids::default(),
            at: "main".into(),
        })
    }

    fn run(&self, program: &str, args: &[&str]) -> Res<(bool, String)> {
        let out = Command::new(program)
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin:/usr/local/bin")
            .env("HOME", &self.home)
            .env("GIT_CONFIG_GLOBAL", self.home.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("LC_ALL", "C")
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        Ok((out.status.success(), text))
    }

    fn git(&self, args: &[&str]) -> Res<String> {
        match self.run("git", args)? {
            (true, out) => Ok(out),
            (false, out) => Err(format!("git {}: {out}", args.join(" "))),
        }
    }

    fn silcrow(&self, args: &[&str]) -> Res<(bool, String)> {
        self.run(env!("CARGO_BIN_EXE_silcrow"), args)
    }

    fn must(&self, args: &[&str]) -> Res<String> {
        match self.silcrow(args)? {
            (true, out) => Ok(out),
            (false, out) => Err(format!("silcrow {} failed:\n{out}", args.join(" "))),
        }
    }

    fn checkout(&mut self, b: &str) -> Res<()> {
        if self.at != b {
            self.git(&["checkout", "-q", b])?;
            self.at = b.to_string();
        }
        Ok(())
    }

    fn commit(&self) -> Res<()> {
        self.git(&["add", "-A"])?;
        if !self.run("git", &["diff", "--cached", "--quiet"])?.0 {
            self.git(&["commit", "-q", "--no-verify", "-m", "step"])?;
        }
        Ok(())
    }

    fn write(&self, files: &BTreeMap<String, Option<String>>) -> Res<()> {
        for (rel, text) in files {
            let path = self.root.join(rel);
            match text {
                Some(text) => {
                    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                    std::fs::write(&path, text).map_err(|e| format!("{rel}: {e}"))?;
                }
                None if path.exists() => std::fs::remove_file(&path).map_err(|e| e.to_string())?,
                None => {}
            }
        }
        Ok(())
    }

    /// Recomputes every digest after a write, as a user does after an edit: each code marker is
    /// written bare, then `fix` pins it against the code and the law text as they stand. A
    /// marker `fix` leaves bare as a drift since `HEAD` gets the digest `fix` names for it,
    /// since the model abstracts pins: a re-pin through `accept` would remint a law whose
    /// sentence the model edited, or remove the marker of a clause it struck.
    fn settle(&self) -> Res<()> {
        for slot in SLOTS.iter().filter(|slot| !slot.starts_with('c')) {
            let path = self.root.join(slot_path(slot));
            if let Some(text) = read(&path)? {
                std::fs::write(&path, bare(&text)).map_err(|e| e.to_string())?;
            }
        }
        let (ok, out) = self.silcrow(&["fix", "--write"])?;
        if ok {
            return Ok(());
        }
        let drifts: Vec<(&str, usize, &str, &str)> = out
            .lines()
            .filter(|l| l.contains("`fix` pins no drift"))
            .filter_map(|l| {
                let (at, rest) = l.trim().strip_prefix("ERR ")?.split_once(": § ")?;
                let (rel, line) = at.rsplit_once(':')?;
                let (addr, rest) = rest.split_once(' ')?;
                let now = rest.split(" hashes to @").nth(1)?.split(' ').next()?;
                Some((rel, line.parse().ok()?, addr, now))
            })
            .collect();
        if drifts.is_empty() {
            return Err(format!("silcrow fix --write failed while settling:\n{out}"));
        }
        for (rel, line, addr, now) in drifts {
            let path = self.root.join(rel);
            let text = read(&path)?.unwrap_or_default();
            let lines: Vec<String> = text
                .lines()
                .enumerate()
                .map(|(idx, l)| match idx + 1 == line {
                    true => l.replacen(&format!("{S} {addr}"), &format!("{S} {addr}@{now}"), 1),
                    false => l.to_string(),
                })
                .collect();
            std::fs::write(&path, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
        }
        match self.silcrow(&["fix", "--write"])? {
            (true, _) => Ok(()),
            (false, out) => Err(format!("silcrow fix --write failed while settling:\n{out}")),
        }
    }

    /// Merges `b` into the checked-out branch and re-pins each drifted marker before the merge
    /// commit, so the hook reads the merge itself. `fix` is not run there: it would also rewrite
    /// a pointer through an alias the other side minted, which the hook must see as it is. A conflict whose every hunk differs only in
    /// the digests of markers takes either side, since a digest is derived, never merged by
    /// hand. Any other conflict fails, as the model expects none.
    fn merge(&self, b: &str) -> Res<()> {
        let merged = self
            .run("git", &["merge", "-q", "--no-ff", "--no-commit", b])?
            .0;
        if !merged {
            let conflicted = self.git(&["diff", "--name-only", "--diff-filter=U"])?;
            for rel in conflicted.lines().filter(|l| !l.is_empty()) {
                let text = read(&self.root.join(rel))?.unwrap_or_default();
                if !only_digests_conflict(&text) {
                    return Err(format!(
                        "git merge {b}: {rel} conflicts beyond digests:\n{text}"
                    ));
                }
                self.git(&["checkout", "--ours", "--", rel])?;
            }
        }
        self.repin_drifted()?;
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "--no-verify", "--no-edit"])?;
        Ok(())
    }

    /// Runs `accept --write` on each address whose pin `check` names as drifted.
    fn repin_drifted(&self) -> Res<()> {
        let (_, out) = self.silcrow(&["check"])?;
        self.accept_all(&drifted(&out))
    }

    fn accept_all(&self, addrs: &[String]) -> Res<()> {
        for addr in addrs {
            self.must(&["accept", addr, "--write"])?;
        }
        Ok(())
    }

    /// The id the note of law `n` now carries in its head.
    fn head_id(&self, n: i64) -> Res<String> {
        let text = read(&self.root.join(note_path(n)))?.unwrap_or_default();
        let start = text
            .find("<a id=\"")
            .ok_or_else(|| format!("{} carries no minted head:\n{text}", note_path(n)))?;
        Ok(text[start + 7..start + 16].to_string())
    }

    fn learn(&mut self, t: &Tree) -> Res<()> {
        for (n, law) in &t.laws {
            let real = self.head_id(*n)?;
            self.ids.learn(law.id, &real)?;
        }
        Ok(())
    }

    /// The checked-out tree is the state's: every file it renders to, then the live register.
    fn expect(&self, t: &Tree) -> Res<()> {
        for (rel, want) in render(t, &self.ids)? {
            // A file that holds no pointer reads as absent: a marker file `accept` emptied, or
            // a function whose marker it removed, which is only the scaffold of a pointer.
            let got = read(&self.root.join(&rel))?
                .filter(|text| !text.is_empty() && (rel.ends_with(".md") || text.contains(S)))
                .map(|text| bare(&text));
            if got != want {
                return Err(format!(
                    "{rel} differs from the model.\n--- model\n{}\n--- binary\n{}",
                    want.as_deref().unwrap_or("(absent)"),
                    got.as_deref().unwrap_or("(absent)")
                ));
            }
        }
        self.expect_register(t)
    }

    fn expect_register(&self, t: &Tree) -> Res<()> {
        let out = self.must(&["list", "--long", "--json"])?;
        let json = &out[out.find('{').ok_or("list printed no JSON")?..];
        let json = &json[..=json.rfind('}').ok_or("list printed no JSON")?];
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("list: {e}"))?;
        let mut got = BTreeSet::new();
        for note in v["decisions"].as_array().ok_or("list: no decisions")? {
            for law in note["laws"].as_array().ok_or("list: no laws")? {
                let letters: Vec<(String, String)> = law["clauses"]
                    .as_array()
                    .ok_or("list: no clauses")?
                    .iter()
                    .map(|a| {
                        (
                            a["letter"].as_str().unwrap_or("").to_string(),
                            a["text"].as_str().unwrap_or("").to_string(),
                        )
                    })
                    .collect();
                got.insert((
                    law["id"].as_str().unwrap_or("").to_string(),
                    law["name"].as_str().unwrap_or("").to_string(),
                    letters,
                ));
            }
        }
        let mut want = BTreeSet::new();
        for (n, law) in t.laws.iter().filter(|(_, l)| !l.struck) {
            // A struck clause and a tombstone bind nothing, so the register leaves them out.
            let letters = LETTERS
                .iter()
                .filter(|k| law.als.get(**k).is_some_and(|a| a % 3 == 0))
                .map(|k| (k.to_string(), letter_text(*n, k)))
                .collect();
            want.insert((self.ids.get(law.id)?, sentence(*n, law.ver), letters));
        }
        if got != want {
            return Err(format!(
                "the register differs from the model.\n--- model\n{want:?}\n--- list\n{got:?}"
            ));
        }
        Ok(())
    }

    /// The repository main starts from: the block, the skill, no hooks, one law.
    fn init(&mut self, s: &State) -> Res<()> {
        self.git(&["init", "-q", "-b", "main", "--template="])?;
        std::fs::write(
            self.root.join("AGENTS.md"),
            "# Project\n\n<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .map_err(|e| e.to_string())?;
        self.must(&["install", "--write"])?;
        // Hooks are a clone's machine state: the replay runs post-merge itself, after each merge.
        let hooks = self.root.join(".git/hooks");
        if hooks.exists() {
            std::fs::remove_dir_all(&hooks).map_err(|e| e.to_string())?;
        }
        let main = &s.trees["main"];
        let law = &main.laws[&1];
        let mut files = render(&Tree::default(), &self.ids)?;
        if law.id % 10 == LEGACY {
            self.ids.learn(law.id, "abcdefgh1")?;
            files.insert(note_path(1), Some(note(1, Some(law), &self.ids, false)?));
            self.write(&files)?;
        } else {
            files.insert(note_path(1), Some(note(1, Some(law), &self.ids, true)?));
            self.write(&files)?;
            self.must(&["fix", "--write"])?;
            self.learn(main)?;
        }
        self.settle()?;
        self.commit()?;
        for b in s.trees.keys().filter(|b| *b != "main") {
            self.git(&["branch", b])?;
        }
        self.expect(main)
    }

    /// Run the step that led to `s` from `prev`, compare the answer, and return its
    /// (kind, done, why).
    fn step(&mut self, prev: &State, s: &State) -> Res<(String, bool, String)> {
        let st: &Step = &s.last;
        let b = st.branch.as_str();
        let (done, why) = match st.kind.as_str() {
            "declare" => {
                self.checkout(b)?;
                // A refused declaration leaves the model's tree as it was: its text is the
                // provisional law the person wrote, whose id hashes the sentence alone.
                let written = Law {
                    id: 0,
                    struck: false,
                    ver: 0,
                    aliases: Vec::new(),
                    als: BTreeMap::from([("a".to_string(), 0)]),
                };
                let law = s.trees[b].laws.get(&st.law).unwrap_or(&written);
                let text = note(st.law, Some(law), &self.ids, true)?;
                self.write(&BTreeMap::from([(note_path(st.law), Some(text))]))?;
                let (ok, out) = self.silcrow(&["fix", "--write"])?;
                if !ok && out.contains("never comes back") {
                    self.write(&render(&prev.trees[b], &self.ids)?)?;
                    self.settle()?;
                    (false, "frozen".to_string())
                } else if !ok {
                    return Err(format!("silcrow fix --write failed:\n{out}"));
                } else {
                    self.learn(&s.trees[b])?;
                    (true, String::new())
                }
            }
            "addClause" | "strike" | "unstrike" | "remove" | "editLaw" | "addPointer"
            | "removePointer" => {
                self.checkout(b)?;
                self.write(&render(&s.trees[b], &self.ids)?)?;
                self.settle()?;
                (true, String::new())
            }
            "rebranch" => {
                self.git(&["checkout", "-q", "-B", b, "main"])?;
                self.at = b.to_string();
                (true, String::new())
            }
            "accept" => {
                self.checkout(b)?;
                let id = self.ids.get(prev.trees[b].laws[&st.law].id)?;
                let (ok, out) = self.silcrow(&["accept", &id, "--write"])?;
                let refused = if out.contains("Rewrite each one") {
                    "cited"
                } else if out.contains("never comes back") {
                    "frozen"
                } else {
                    ""
                };
                if !ok && refused.is_empty() {
                    return Err(format!("silcrow accept failed:\n{out}"));
                }
                if !ok {
                    (false, refused.to_string())
                } else {
                    self.learn(&s.trees[b])?;
                    let why = if out.contains("Removed the markers")
                        || out.contains("carries no marker")
                    {
                        "unmarked"
                    } else if out.contains("Removed §") {
                        "removed"
                    } else if out.contains("ALIAS") {
                        "alias"
                    } else if out.contains("REMAP") {
                        "remint"
                    } else {
                        "same"
                    };
                    (true, why.to_string())
                }
            }
            "schemeRemint" => {
                self.checkout(b)?;
                let out = self.must(&["fix", "--remint", "--write"])?;
                self.learn(&s.trees[b])?;
                let why = if out.contains("REMINT") {
                    "valid"
                } else {
                    "same"
                };
                (true, why.to_string())
            }
            "squash" => {
                self.checkout(b)?;
                let (ok, out) = self.silcrow(&["squash", "--write"])?;
                let why = if !ok && out.contains("squash would leave pointers") {
                    "dangling"
                } else if ok && out.contains("Nothing to squash") {
                    "same"
                } else if ok {
                    "valid"
                } else {
                    return Err(format!("squash failed:\n{out}"));
                };
                (ok, why.to_string())
            }
            "check" => {
                self.checkout(b)?;
                self.repin_drifted()?;
                let (ok, out) = self.silcrow(&["check"])?;
                self.answer(st, ok, &out)?
            }
            "merge" => {
                self.checkout(b)?;
                self.repin_drifted()?;
                self.commit()?;
                let (ok, out) = self.silcrow(&["check"])?;
                let owed_only = categories(&out).is_ok_and(|errs| errs.is_empty());
                if !ok && !owed_only {
                    return Err(format!(
                        "CI would not merge {b}: silcrow check failed:\n{out}"
                    ));
                }
                self.checkout("main")?;
                self.merge(b)?;
                let (ok, out) = self.silcrow(&["hook", "post-merge"])?;
                self.answer(st, ok, &out)?
            }
            other => return Err(format!("unknown step kind {other}")),
        };
        self.commit()?;
        let acted = if st.kind == "merge" { "main" } else { b };
        self.checkout(acted)?;
        self.expect(&s.trees[acted])?;
        Ok((st.kind.clone(), done, why))
    }

    /// A check or post-merge report: the exit code, then the kinds of error, must be the model's.
    /// A report that fails on drifts alone reads as passing, and each drift it names is then
    /// accepted, as the person would before the next step.
    fn answer(&self, st: &Step, ok: bool, out: &str) -> Res<(bool, String)> {
        let errs = categories(out)?;
        let drifts = drifted(out);
        let ok = ok || (errs.is_empty() && (!drifts.is_empty() || out.lines().any(unowed)));
        if errs != st.errs || ok != errs.is_empty() {
            return Err(format!(
                "{} on {}: the model reports {:?}, the binary {:?} (exit ok: {ok}):\n{out}",
                st.kind, st.branch, st.errs, errs
            ));
        }
        self.accept_all(&drifts)?;
        Ok((ok, st.why.clone()))
    }

    pub fn replay(&mut self, states: &[State]) -> Res<Vec<(String, bool, String)>> {
        self.init(&states[0])?;
        let mut seen = vec![("init".to_string(), true, String::new())];
        for (i, pair) in states.windows(2).enumerate() {
            let st = &pair[1].last;
            let got = self
                .step(&pair[0], &pair[1])
                .map_err(|e| format!("step {} ({} on {}): {e}", i + 1, st.kind, st.branch))?;
            if got.1 != st.done || got.2 != st.why {
                return Err(format!(
                    "step {} ({} on {}): the model answers ({}, {}), the binary ({}, {})",
                    i + 1,
                    st.kind,
                    st.branch,
                    st.done,
                    st.why,
                    got.1,
                    got.2
                ));
            }
            seen.push(got);
        }
        Ok(seen)
    }
}

/// Whether every conflict hunk of `text`, a file git left conflicted, reads alike on both sides
/// once the digests of markers are dropped.
fn only_digests_conflict(text: &str) -> bool {
    let (mut ours, mut theirs) = (String::new(), String::new());
    let mut side = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with("<<<<<<< ") {
            side = 1;
        } else if line.starts_with("=======") && side == 1 {
            side = 2;
        } else if line.starts_with(">>>>>>> ") && side == 2 {
            if bare(&ours) != bare(&theirs) {
                return false;
            }
            ours.clear();
            theirs.clear();
            side = 0;
        } else if side == 1 {
            ours.push_str(line);
        } else if side == 2 {
            theirs.push_str(line);
        }
    }
    side == 0
}

fn read(path: &Path) -> Res<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}
