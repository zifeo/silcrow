//! What a run shows, normalised so two runs that may differ only in what the context model
//! sets aside compare equal: the root path, commit hashes, dates and ages, and the mode line.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::repo::{Out, Repo};

/// How one run is started: where, and with which environment on top of the isolation.
#[derive(Debug, Clone, Default)]
pub struct Ctx {
    /// The working directory, from the root.
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub unset: Vec<String>,
    /// A checkout other than the repo's root, such as a linked worktree, the run starts in.
    pub root: Option<PathBuf>,
    /// Standard output is a terminal.
    pub tty: bool,
}

impl Ctx {
    pub fn env(mut self, k: &str, v: &str) -> Ctx {
        self.env.push((k.to_string(), v.to_string()));
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obs {
    pub ok: bool,
    pub lines: Vec<String>,
}

impl Obs {
    pub fn differs(&self, other: &Obs) -> Option<String> {
        if self == other {
            return None;
        }
        let mut out = Vec::new();
        if self.ok != other.ok {
            out.push(format!(
                "exit: reference ok={}, perturbed ok={}",
                self.ok, other.ok
            ));
        }
        let a: std::collections::BTreeSet<_> = self.lines.iter().collect();
        let b: std::collections::BTreeSet<_> = other.lines.iter().collect();
        for l in a.difference(&b).take(6) {
            out.push(format!("- {l}"));
        }
        for l in b.difference(&a).take(6) {
            out.push(format!("+ {l}"));
        }
        if a == b && self.lines != other.lines {
            out.push("same lines in another order".into());
        }
        Some(out.join("\n"))
    }
}

pub fn run(repo: &Repo, ctx: &Ctx, args: &[&str]) -> Out {
    let cwd = match &ctx.root {
        None => ctx.cwd.clone(),
        Some(root) => root
            .strip_prefix(repo.root())
            .unwrap_or(root)
            .join(&ctx.cwd),
    };
    match ctx.tty {
        true => repo.run_tty(&cwd, args, &ctx.env, &ctx.unset),
        false => repo.run(&cwd, args, &ctx.env, &ctx.unset),
    }
}

pub fn observe(repo: &Repo, ctx: &Ctx, args: &[&str]) -> Obs {
    let out = run(repo, ctx, args);
    let mut roots = vec![repo.root().to_path_buf(), repo.home().to_path_buf()];
    if let Some(r) = &ctx.root {
        roots.push(r.clone());
    }
    Obs {
        ok: out.ok,
        lines: normalise(&out.text, &roots, &hashes(repo)),
    }
}

/// Every commit hash the repository holds.
pub fn hashes(repo: &Repo) -> Vec<String> {
    let o = repo.git_with(Path::new(""), &["rev-list", "--all", "--reflog"], false);
    if !o.ok {
        return Vec::new();
    }
    o.text.lines().map(str::to_string).collect()
}

static HEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9a-f]{7,40}\b").unwrap());
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d{4}-\d{2}-\d{2}(T[\d:]+Z?)?\b").unwrap());
// Row 44 shows ages and dates in the locale's words, so the French ones the locale delta sets
// normalise as the English ones do.
static AGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b\d+ (second|minute|hour|day|week|month|year)s? ago\b|\bil y a \d+ \p{L}+")
        .unwrap()
});
static WORD_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d{1,2} \p{L}+\.? \d{4}\b").unwrap());

pub fn normalise_text(text: &str, roots: &[PathBuf], hashes: &[String]) -> String {
    let mut t = text.to_string();
    for r in roots {
        if let Ok(c) = r.canonicalize() {
            t = t.replace(&c.display().to_string(), "<root>");
        }
        t = t.replace(&r.display().to_string(), "<root>");
    }
    let t = HEX.replace_all(&t, |c: &regex::Captures| {
        let h = &c[0];
        if hashes.iter().any(|k| k.starts_with(h)) {
            "<sha>".to_string()
        } else {
            h.to_string()
        }
    });
    let t = DATE.replace_all(&t, "<date>");
    let t = WORD_DATE.replace_all(&t, "<date>");
    AGE.replace_all(&t, "<age>").into_owned()
}

/// The lines of a run: the findings of a `--json` check sorted, any other JSON flattened, and
/// text as printed, the development build's mode line dropped.
pub fn normalise(text: &str, roots: &[PathBuf], hashes: &[String]) -> Vec<String> {
    let text = normalise_text(text, roots, hashes);
    let mut lines = Vec::new();
    let start = text
        .find("\n{")
        .map(|i| i + 1)
        .or_else(|| text.starts_with('{').then_some(0));
    let (before, json, after) = match start {
        Some(i) => {
            let mut it =
                serde_json::Deserializer::from_str(&text[i..]).into_iter::<serde_json::Value>();
            match it.next() {
                Some(Ok(v)) => {
                    let end = i + it.byte_offset();
                    (&text[..i], Some(v), &text[end..])
                }
                _ => (text.as_str(), None, ""),
            }
        }
        None => (text.as_str(), None, ""),
    };
    let keep = |l: &&str| {
        !l.starts_with("silcrow: dry-run:")
            && !l.starts_with("silcrow: write:")
            && !l.trim().is_empty()
    };
    lines.extend(before.lines().filter(keep).map(str::to_string));
    if let Some(v) = json {
        match v.get("findings").and_then(|f| f.as_array()) {
            Some(findings) => {
                let mut f: Vec<String> = findings
                    .iter()
                    .map(|f| {
                        format!(
                            "finding {}|{}|{}|{}|own={}|{}",
                            f["kind"].as_str().unwrap_or(""),
                            f["project"].as_str().unwrap_or("-"),
                            f["path"].as_str().unwrap_or("-"),
                            f["line"],
                            f["own"],
                            f["text"].as_str().unwrap_or("")
                        )
                    })
                    .collect();
                f.sort();
                lines.push(format!("closed={}", v["closed"]));
                lines.extend(f);
            }
            None => flatten("", &v, &mut lines),
        }
    }
    lines.extend(after.lines().filter(keep).map(str::to_string));
    lines
}

fn flatten(at: &str, v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, v) in m {
                flatten(&format!("{at}.{k}"), v, out);
            }
        }
        serde_json::Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                flatten(&format!("{at}[{i}]"), v, out);
            }
        }
        other => out.push(format!("{at}={other}")),
    }
}

/// What a writer may change: every file of the worktree, the hooks, the index, the refs and
/// `HEAD`. The derivation cache and git's own bookkeeping are left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitState {
    pub files: BTreeMap<String, Vec<u8>>,
    pub git: String,
}

pub fn state(repo: &Repo) -> GitState {
    let mut files = BTreeMap::new();
    collect(repo.root(), repo.root(), &mut files);
    let mut git = String::new();
    for args in [
        &["ls-files", "-s"][..],
        &["for-each-ref"],
        &["rev-parse", "HEAD"],
        &["symbolic-ref", "-q", "HEAD"],
    ] {
        git.push_str(&repo.git_with(Path::new(""), args, false).text);
    }
    GitState { files, git }
}

impl GitState {
    pub fn changed(&self, after: &GitState) -> Vec<String> {
        let mut out: Vec<String> = self
            .files
            .keys()
            .chain(after.files.keys())
            .filter(|k| self.files.get(*k) != after.files.get(*k))
            .cloned()
            .collect();
        out.sort();
        out.dedup();
        if self.git != after.git {
            out.push("<git index, refs or HEAD>".into());
        }
        out
    }
}

fn collect(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        let rel = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if rel == ".git/silcrow"
            || rel == ".git/objects"
            || rel == ".git/logs"
            || rel == ".git/index"
        {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            collect(root, &path, out);
        } else if meta.is_file() {
            out.insert(rel, std::fs::read(&path).unwrap_or_default());
        }
    }
}
