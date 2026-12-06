//! Throwaway repos for the matrix: a template is built once, held in memory, and written out for
//! each path, so a path costs only its own steps.
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::common::CI_VARS;

const BIN: &str = env!("CARGO_BIN_EXE_silcrow");

/// Git and the binary read no configuration of the machine that runs the suite, its home
/// included: `install` reads the skill directories under `HOME`.
fn isolate(com: &mut Command, home: &Path) {
    for var in CI_VARS {
        com.env_remove(var);
    }
    com.env("HOME", home)
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        // A detached `gc --auto` removes loose objects while a snapshot walks `.git`.
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "gc.auto")
        .env("GIT_CONFIG_VALUE_0", "0")
        .env("GIT_CONFIG_KEY_1", "maintenance.auto")
        .env("GIT_CONFIG_VALUE_1", "false");
}

pub struct Out {
    pub ok: bool,
    pub text: String,
}

pub struct Repo {
    dir: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Repo {
    pub fn empty() -> Repo {
        Repo {
            dir: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
        }
    }

    pub fn from(tpl: &Template) -> Repo {
        Repo::copy(tpl, true)
    }

    /// A copy of `tpl` that starts with a cold derivation cache, which `Repo::from` copies warm
    /// with the rest of `.git`.
    #[allow(dead_code)]
    pub fn from_without_cache(tpl: &Template) -> Repo {
        Repo::copy(tpl, false)
    }

    fn copy(tpl: &Template, cache: bool) -> Repo {
        let r = Repo::empty();
        for (rel, (bytes, mode)) in &tpl.files {
            if !cache && rel.starts_with(".git/silcrow/cache") {
                continue;
            }
            let path = r.path(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(*mode)).unwrap();
        }
        r
    }

    pub fn root(&self) -> &Path {
        self.dir.path()
    }

    /// The `HOME` every git and `silcrow` this repo runs reads.
    #[allow(dead_code)]
    pub fn home(&self) -> &Path {
        self.home.path()
    }

    /// `silcrow` from `cwd`, a path from the root, with `env` set and `unset` removed after the
    /// isolation, so a run can name a variable the isolation drops.
    #[allow(dead_code)]
    pub fn run(
        &self,
        cwd: &Path,
        args: &[&str],
        env: &[(String, String)],
        unset: &[String],
    ) -> Out {
        let mut com = Command::new(BIN);
        com.args(args).current_dir(self.root().join(cwd));
        isolate(&mut com, self.home());
        com.envs(env.iter().map(|(k, v)| (k, v)));
        for k in unset {
            com.env_remove(k);
        }
        let o = com.output().unwrap();
        Out {
            ok: o.status.success(),
            text: format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
        }
    }

    /// As `run`, with standard output a terminal: `script` gives the run a pseudo-terminal, and
    /// standard error goes to a file read after it, so the two streams keep the order `run` gives
    /// them.
    #[allow(dead_code)]
    pub fn run_tty(
        &self,
        cwd: &Path,
        args: &[&str],
        env: &[(String, String)],
        unset: &[String],
    ) -> Out {
        let err = self.home().join("tty-stderr");
        let line = std::iter::once(BIN)
            .chain(args.iter().copied())
            .map(|a| format!("'{}'", a.replace('\'', r"'\''")))
            .collect::<Vec<_>>()
            .join(" ");
        let line = format!("{line} 2>'{}'", err.display());
        let mut com = Command::new("/usr/bin/script");
        if cfg!(target_os = "macos") {
            com.args(["-q", "/dev/null", "/bin/sh", "-c", &line]);
        } else {
            com.args(["-qec", &line, "/dev/null"]);
        }
        com.current_dir(self.root().join(cwd))
            .stdin(std::process::Stdio::null());
        isolate(&mut com, self.home());
        com.envs(env.iter().map(|(k, v)| (k, v)));
        for k in unset {
            com.env_remove(k);
        }
        let o = com.output().unwrap();
        // `script` echoes the end of its input as `^D` and two backspaces, and writes CRLF.
        let out = String::from_utf8_lossy(&o.stdout)
            .replace("^D\u{8}\u{8}", "")
            .replace("\r\n", "\n");
        let stderr = std::fs::read_to_string(&err).unwrap_or_default();
        let _ = std::fs::remove_file(&err);
        Out {
            ok: o.status.success(),
            text: format!("{out}{stderr}"),
        }
    }

    /// Git with the hooks `install` wrote, a `silcrow` on `PATH` that is the binary under test,
    /// and every commit dated alike so a world rebuilt from its spec gets the same hashes.
    #[allow(dead_code)]
    pub fn git_with(&self, cwd: &Path, args: &[&str], hooked: bool) -> Out {
        let mut com = Command::new("git");
        if !hooked {
            com.args(["-c", "core.hooksPath=/dev/null"]);
        }
        com.args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(self.root().join(cwd));
        isolate(&mut com, self.home());
        com.env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z");
        if hooked {
            let bin = self.home().join("bin");
            if !bin.join("silcrow").exists() {
                std::fs::create_dir_all(&bin).unwrap();
                std::os::unix::fs::symlink(BIN, bin.join("silcrow")).unwrap();
            }
            let path = std::env::var("PATH").unwrap_or_default();
            com.env("PATH", format!("{}:{path}", bin.display()));
        }
        let o = com.output().unwrap();
        Out {
            ok: o.status.success(),
            text: format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
        }
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root().join(rel)
    }

    pub fn git_out(&self, args: &[&str]) -> Out {
        let mut com = Command::new("git");
        com.args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(self.root());
        isolate(&mut com, self.home());
        let o = com.output().unwrap();
        Out {
            ok: o.status.success(),
            text: format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
        }
    }

    pub fn git(&self, args: &[&str]) -> String {
        let o = self.git_out(args);
        assert!(
            o.ok,
            "git {args:?} in {}: {}",
            self.root().display(),
            o.text
        );
        o.text
    }

    pub fn commit(&self, msg: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--no-verify", "--allow-empty", "-m", msg]);
    }

    /// `silcrow` in the project `sub` of the repo, `""` for the root.
    pub fn sx(&self, sub: &str, args: &[&str]) -> Out {
        let mut com = Command::new(BIN);
        com.args(args).current_dir(self.path(sub));
        isolate(&mut com, self.home());
        let o = com.output().unwrap();
        Out {
            ok: o.status.success(),
            text: format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ),
        }
    }

    pub fn ok(&self, sub: &str, args: &[&str]) -> String {
        let o = self.sx(sub, args);
        assert!(o.ok, "silcrow {args:?} in {sub:?} failed:\n{}", o.text);
        o.text
    }

    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    pub fn try_read(&self, rel: &str) -> Option<String> {
        std::fs::read_to_string(self.path(rel)).ok()
    }

    pub fn write(&self, rel: &str, text: &str) {
        let path = self.path(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn append(&self, rel: &str, text: &str) {
        let old = if self.path(rel).exists() {
            self.read(rel)
        } else {
            String::new()
        };
        self.write(rel, &format!("{old}{text}"));
    }

    pub fn replace(&self, rel: &str, from: &str, to: &str) {
        let old = self.read(rel);
        assert!(old.contains(from), "no `{from}` in {rel}:\n{old}");
        self.write(rel, &old.replacen(from, to, 1));
    }

    /// Inserts `text` as lines right after the first line that contains `needle`.
    pub fn insert_after(&self, rel: &str, needle: &str, text: &str) {
        let old = self.read(rel);
        let at = old
            .find(needle)
            .unwrap_or_else(|| panic!("no `{needle}` in {rel}:\n{old}"));
        let eol = at + old[at..].find('\n').unwrap() + 1;
        self.write(rel, &format!("{}{text}{}", &old[..eol], &old[eol..]));
    }

    pub fn strike_law(&self, rel: &str, sentence: &str) {
        self.replace(
            rel,
            &format!("</a> {sentence}**"),
            &format!("</a> ~~{sentence}~~**"),
        );
    }

    pub fn strike_clause(&self, rel: &str, text: &str) {
        self.replace(rel, &format!(") {text}"), &format!(") ~~{text}~~"));
    }

    /// Every file of the worktree but `.git`, by its path from the root.
    pub fn tree(&self) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        walk(self.root(), self.root(), &mut |rel, path| {
            out.insert(
                rel,
                String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned(),
            );
        });
        out
    }

    /// What `fix` would do to a new law of `sentence` in the project `sub`: the id it mints, or
    /// the refusal it prints.
    pub fn mint_probe(&self, sub: &str, sentence: &str) -> Result<String, String> {
        let rel = if sub.is_empty() {
            "docs/decisions/zz-probe.md".to_string()
        } else {
            format!("{sub}/docs/decisions/zz-probe.md")
        };
        self.write(&rel, &format!("# Probe\n\n**§ +probe {sentence}**\n"));
        let o = self.sx(sub, &["fix"]);
        std::fs::remove_file(self.path(&rel)).unwrap();
        match o.text.split("MINT +probe -> ").nth(1) {
            Some(rest) => Ok(rest[..9].to_string()),
            None => Err(first_error(&o.text)),
        }
    }

    /// The letter `fix` would give a new clause of the active law `law` in note `rel`.
    pub fn letter_probe(&self, sub: &str, rel: &str, law: &str) -> Option<String> {
        let old = self.read(rel);
        let head = old.lines().find(|l| l.contains(&format!("id=\"{law}\"")))?;
        if head.contains("~~") {
            return None;
        }
        // The probe goes right under the head's body, after the law's last clause.
        let mut lines: Vec<&str> = old.lines().collect();
        let at = lines.iter().position(|l| *l == head).unwrap();
        let end = lines[at + 1..]
            .iter()
            .position(|l| l.starts_with("**§"))
            .map_or(lines.len(), |p| at + 1 + p);
        lines.insert(end, "- (+) A probe letter.\n");
        self.write(rel, &format!("{}\n", lines.join("\n")));
        let o = self.sx(sub, &["fix"]);
        self.write(rel, &old);
        let mark = format!("LETTER {law}.");
        let rest = o.text.split(&mark).nth(1)?;
        Some(
            rest.chars()
                .take_while(|c| c.is_ascii_lowercase())
                .collect(),
        )
    }

    /// What `check` says once a new clause, lettered by `fix`, goes under `law` in `rel`.
    pub fn check_after_new_clause(&self, rel: &str, law: &str) -> String {
        let old = self.read(rel);
        let mut lines: Vec<&str> = old.lines().collect();
        let Some(at) = lines
            .iter()
            .position(|l| l.contains(&format!("id=\"{law}\"")))
        else {
            return String::new();
        };
        let end = lines[at + 1..]
            .iter()
            .position(|l| l.starts_with("**§"))
            .map_or(lines.len(), |p| at + 1 + p);
        lines.insert(end, "- (+) A new clause.\n");
        self.write(rel, &format!("{}\n", lines.join("\n")));
        self.sx("", &["fix", "--write"]);
        let o = self.sx("", &["check", "--all"]);
        self.write(rel, &old);
        o.text
    }

    /// The findings of `check` (`--all` from the root), as `kind path text`.
    pub fn findings(&self, sub: &str, extra: &[&str]) -> (bool, Vec<String>) {
        let mut args = vec!["check", "--json"];
        args.extend(extra);
        let o = self.sx(sub, &args);
        let json: serde_json::Value =
            match serde_json::from_str(o.text.lines().last().unwrap_or("")) {
                Ok(v) => v,
                Err(_) => return (o.ok, vec![format!("crash {}", first_error(&o.text))]),
            };
        let mut out: Vec<String> = json["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                format!(
                    "{} {}",
                    f["kind"].as_str().unwrap(),
                    f["text"].as_str().unwrap()
                )
            })
            .collect();
        out.sort();
        (o.ok, out)
    }

    /// The end state of a path: the tree, what `check` finds, the fate of the first sentence's
    /// id, and the letter a new clause of `letter.1` in note `letter.0` would get.
    /// The end state is committed first: `fix` reads an id or a letter as taken from the history
    /// to `HEAD`, so a probe of an uncommitted removal reads another situation.
    pub fn fate(&self, sentence: Option<&str>, letter: Option<(&str, &str)>) -> Fate {
        self.commit("end");
        let tree = self.tree();
        let (check_ok, check) = self.findings("", &["--all"]);
        let mint = sentence.and_then(|s| self.mint_probe("", s).ok());
        let letter = letter.and_then(|(rel, law)| self.letter_probe("", rel, law));
        Fate {
            tree,
            check_ok,
            check,
            mint,
            letter,
        }
    }
}

fn first_error(text: &str) -> String {
    text.lines()
        .find(|l| l.contains("Error") || l.contains("ERR") || l.contains("refuse"))
        .unwrap_or_else(|| text.lines().last().unwrap_or(""))
        .trim()
        .to_string()
}

fn walk(root: &Path, dir: &Path, f: &mut dyn FnMut(String, &Path)) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.file_name().unwrap() == ".git" {
            continue;
        }
        if path.is_dir() {
            walk(root, &path, f);
        } else {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            f(rel, &path);
        }
    }
}

fn walk_all(root: &Path, dir: &Path, out: &mut BTreeMap<String, (Vec<u8>, u32)>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        let meta = std::fs::symlink_metadata(&path).unwrap();
        if meta.is_dir() {
            walk_all(root, &path, out);
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            out.insert(
                rel,
                (std::fs::read(&path).unwrap(), meta.permissions().mode()),
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fate {
    pub tree: BTreeMap<String, String>,
    pub check_ok: bool,
    pub check: Vec<String>,
    /// The id `fix` mints for the probed sentence, `None` when it refuses.
    pub mint: Option<String>,
    pub letter: Option<String>,
}

impl Fate {
    pub fn differs(&self, other: &Fate) -> Option<String> {
        let mut out = Vec::new();
        let keys: std::collections::BTreeSet<_> =
            self.tree.keys().chain(other.tree.keys()).collect();
        for k in keys {
            let (a, b) = (self.tree.get(k), other.tree.get(k));
            if a != b {
                out.push(format!(
                    "file {k}:\n--- reference\n{}\n--- this path\n{}",
                    a.map_or("(absent)", String::as_str),
                    b.map_or("(absent)", String::as_str)
                ));
            }
        }
        if self.check_ok != other.check_ok || self.check != other.check {
            out.push(format!(
                "check: reference ok={} {:?}, this path ok={} {:?}",
                self.check_ok, self.check, other.check_ok, other.check
            ));
        }
        if self.mint != other.mint {
            out.push(format!(
                "id probe: reference {:?}, this path {:?}",
                self.mint, other.mint
            ));
        }
        if self.letter != other.letter {
            out.push(format!(
                "letter probe: reference {:?}, this path {:?}",
                self.letter, other.letter
            ));
        }
        (!out.is_empty()).then(|| out.join("\n"))
    }
}

/// The line of clause `letter` of law `law` in `note`, if the law writes it.
pub fn clause_line<'a>(note: &'a str, law: &str, letter: &str) -> Option<&'a str> {
    let mut lines = note
        .lines()
        .skip_while(|l| !l.contains(&format!("id=\"{law}\"")));
    lines.next()?;
    lines
        .take_while(|l| !l.starts_with("**§"))
        .find(|l| l.trim_start().starts_with(&format!("- ({letter})")))
}

/// The action lines a writing verb prints, `  VERB ...`, which its dry-run must print alike. A
/// dry-run writes a re-pin it plans as `would REPIN`.
pub fn actions(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with("  "))
        .map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("would ").unwrap_or(l);
            match l.strip_prefix('[').and_then(|r| r.split_once("] ")) {
                Some((project, rest)) => {
                    format!(
                        "[{project}] {}",
                        rest.strip_prefix("would ").unwrap_or(rest)
                    )
                }
                None => l.to_string(),
            }
        })
        .filter(|l| {
            let body = l.split_once("] ").map_or(l.as_str(), |(_, r)| r);
            body.split(' ')
                .next()
                .is_some_and(|w| w.len() > 2 && w.chars().all(|c| c.is_ascii_uppercase()))
        })
        .collect()
}

/// A repo built once, every file of it with `.git` held in memory, and the ids its laws got.
pub struct Template {
    files: BTreeMap<String, (Vec<u8>, u32)>,
    ids: BTreeMap<String, String>,
    pub note_a: String,
    pub src: String,
}

impl Template {
    pub fn id(&self, name: &str) -> &str {
        &self.ids[name]
    }

    /// Every file of `r`, `.git` included, with no law named.
    #[allow(dead_code)]
    pub fn snapshot(r: &Repo) -> Template {
        Template::capture(r, &[])
    }

    fn capture(r: &Repo, names: &[(&str, &str, &str)]) -> Template {
        let mut ids = BTreeMap::new();
        for (name, rel, sentence) in names {
            let note = r.read(rel);
            let line = note
                .lines()
                .find(|l| l.contains(sentence))
                .unwrap_or_else(|| panic!("no `{sentence}` in {note}"));
            ids.insert(
                name.to_string(),
                line.split("id=\"").nth(1).unwrap()[..9].to_string(),
            );
        }
        let mut files = BTreeMap::new();
        walk_all(r.root(), r.root(), &mut files);
        Template {
            files,
            ids,
            note_a: r.try_read("docs/decisions/a.md").unwrap_or_default(),
            src: r.try_read("src/lib.rs").unwrap_or_default(),
        }
    }

    pub fn init(r: &Repo, subs: &[&str]) {
        r.git(&["init", "-q", "-b", "main", "--template="]);
        // The guide is documentation, where a mention is read and struck.
        r.write("AGENTS.md", "<silcrow docs=\"docs/*.md\">\n</silcrow>\n");
        for sub in subs {
            r.write(&format!("{sub}/AGENTS.md"), "<silcrow>\n</silcrow>\n");
        }
        r.ok("", &["install", "--write"]);
        for sub in subs {
            r.ok(sub, &["install", "--write"]);
        }
        r.commit("init");
        r.git(&["tag", "init"]);
    }

    /// One project on `main`: commit `init` (tagged) holds the block alone, the next one the
    /// note `a.md` with `law` and its clause (a), and `other` with its (a), each marked in
    /// `src/lib.rs`, and a guide that mentions `law`.
    pub fn single() -> &'static Template {
        static T: OnceLock<Template> = OnceLock::new();
        T.get_or_init(|| {
            let r = Repo::empty();
            Template::init(&r, &[]);
            r.write(
                "docs/decisions/a.md",
                "# A\n\n**§ +law The service retries a failed upload.**\n\n- (+) Each retry waits one second.\n\n**§ +other The service logs each upload.**\n\n- (+) Each log line names the file.\n",
            );
            r.write(
                "src/lib.rs",
                "// § +law\npub fn up() {}\n\n// § +law.a\npub fn wait() {}\n\n// § +other\npub fn log() {}\n\n// § +other.a\npub fn name() {}\n",
            );
            r.ok("", &["fix", "--write"]);
            r.commit("base");
            Template::capture(
                &r,
                &[
                    ("law", "docs/decisions/a.md", "The service retries a failed upload."),
                    ("other", "docs/decisions/a.md", "The service logs each upload."),
                ],
            )
        })
    }
}

/// The sentences of the monorepo template, by the name its laws were declared with.
pub const MONO: &[(&str, &str, &str)] = &[
    (
        "rone",
        "docs/decisions/r.md",
        "The gateway rejects an unsigned request.",
    ),
    (
        "rtwo",
        "docs/decisions/r.md",
        "The gateway signs each response.",
    ),
    (
        "sone",
        "svc/docs/decisions/s.md",
        "The worker drains its queue before it stops.",
    ),
    (
        "stwo",
        "svc/docs/decisions/s.md",
        "The worker logs each job it drops.",
    ),
];

impl Template {
    /// A root project and a `svc` project on `main`, each with two laws of one clause (a), each
    /// marked in its own code, and no pointer across the two.
    pub fn mono() -> &'static Template {
        static T: OnceLock<Template> = OnceLock::new();
        T.get_or_init(|| {
            let r = Repo::empty();
            Template::init(&r, &["svc"]);
            r.write(
                "docs/decisions/r.md",
                "# R\n\n**§ +rone The gateway rejects an unsigned request.**\n\n- (+) The gateway logs each rejection.\n\n**§ +rtwo The gateway signs each response.**\n\n- (+) The signature names its key.\n",
            );
            r.write(
                "src/g.rs",
                "// § +rone\npub fn reject() {}\n\n// § +rone.a\npub fn log() {}\n\n// § +rtwo\npub fn sign() {}\n\n// § +rtwo.a\npub fn key() {}\n",
            );
            r.write(
                "svc/docs/decisions/s.md",
                "# S\n\n**§ +sone The worker drains its queue before it stops.**\n\n- (+) The worker waits for each job.\n\n**§ +stwo The worker logs each job it drops.**\n\n- (+) Each log line names the job.\n",
            );
            r.write(
                "svc/src/w.rs",
                "// § +sone\npub fn drain() {}\n\n// § +sone.a\npub fn wait() {}\n\n// § +stwo\npub fn drop_log() {}\n\n// § +stwo.a\npub fn name() {}\n",
            );
            r.ok("", &["fix", "--all", "--write"]);
            r.commit("base");
            Template::capture(&r, MONO)
        })
    }
}

/// Runs `f` over every case on a pool of threads, results in the order of the cases, a panic of
/// one case as its `Err` so a run names every path that broke.
pub fn parallel<C: Send, R: Send>(
    cases: Vec<C>,
    f: impl Fn(C) -> R + Sync,
) -> Vec<Result<R, String>> {
    let n = cases.len();
    let cases: Vec<std::sync::Mutex<Option<C>>> = cases
        .into_iter()
        .map(|c| std::sync::Mutex::new(Some(c)))
        .collect();
    let results: Vec<std::sync::Mutex<Option<Result<R, String>>>> =
        (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(4, |p| p.get());
    std::thread::scope(|s| {
        for _ in 0..workers.min(n.max(1)) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= n {
                    break;
                }
                let case = cases[i].lock().unwrap().take().unwrap();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(case))).map_err(
                    |e| {
                        e.downcast_ref::<String>()
                            .cloned()
                            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_default()
                    },
                );
                *results[i].lock().unwrap() = Some(r);
            });
        }
    });
    results
        .into_iter()
        .map(|r| r.into_inner().unwrap().unwrap())
        .collect()
}
