use anyhow::{bail, Context, Result};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use unicode_normalization::UnicodeNormalization;

/// Set by a run whose own writes are the only ones to its tree and each goes through `forget`:
/// between two writes every walk of one directory lists the same files, so each listing is
/// read once.
static READ_ONLY: AtomicBool = AtomicBool::new(false);

type Listing = Option<HashSet<PathBuf>>;
type Listings = Mutex<HashMap<(PathBuf, Vec<String>), Listing>>;

fn listings() -> &'static Listings {
    static CACHE: OnceLock<Listings> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// One walk, filled by the first thread that asks for it while the others wait on it.
type Slot = Arc<Mutex<Option<Vec<PathBuf>>>>;
type Walks = Mutex<HashMap<(&'static str, PathBuf), Slot>>;

fn walks() -> &'static Walks {
    static CACHE: OnceLock<Walks> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Marks the run as one whose walks are read once between its writes.
pub fn read_only_run() {
    READ_ONLY.store(true, Ordering::Relaxed);
}

type Answers = Mutex<HashMap<(PathBuf, String), Option<String>>>;

fn answers() -> &'static Answers {
    static CACHE: OnceLock<Answers> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// What git answers to `question` about `root`, `None` for its failure, asked once between two
/// writes of a run `read_only_run` marked: starting git costs more than most of its answers.
pub fn answered(
    root: &Path,
    question: &str,
    ask: impl FnOnce() -> Option<String>,
) -> Option<String> {
    if !READ_ONLY.load(Ordering::Relaxed) {
        return ask();
    }
    let key = (root.to_path_buf(), question.to_string());
    if let Some(held) = answers().lock().expect("git answers").get(&key) {
        return held.clone();
    }
    // The lock is not held here: one question may ask another.
    let answer = ask();
    answers()
        .lock()
        .expect("git answers")
        .insert(key, answer.clone());
    answer
}

/// Drops every listing, walk and answer read so far, as a write to the tree may create or delete
/// a file.
pub fn forget() {
    answers().lock().expect("git answers").clear();
    listings().lock().expect("listing cache").clear();
    walks().lock().expect("walk cache").clear();
}

/// `forget`, for what was read at or below `dir` alone: a directory whose writer is its one reader.
pub fn forget_below(dir: &Path) {
    let elsewhere = |path: &Path| !path.starts_with(dir);
    let mut answers = answers().lock().expect("git answers");
    answers.retain(|(root, _), _| elsewhere(root));
    let mut listings = listings().lock().expect("listing cache");
    listings.retain(|(root, _), _| elsewhere(root));
    let mut walks = walks().lock().expect("walk cache");
    walks.retain(|(_, root), _| elsewhere(root));
}

/// `walk()` of `root`, once between two writes of a run `read_only_run` marked.
fn walked(
    kind: &'static str,
    root: &Path,
    walk: impl Fn() -> Result<Vec<PathBuf>>,
) -> Result<Vec<PathBuf>> {
    if !READ_ONLY.load(Ordering::Relaxed) {
        return walk();
    }
    let slot = Arc::clone(
        walks()
            .lock()
            .expect("walk cache")
            .entry((kind, root.to_path_buf()))
            .or_default(),
    );
    let mut slot = slot.lock().expect("walk slot");
    if let Some(found) = slot.as_ref() {
        return Ok(found.clone());
    }
    let found = walk()?;
    *slot = Some(found.clone());
    Ok(found)
}

/// `path` with `/` between its directories on every system. Elsewhere than on Windows a backslash
/// is a character of a name, as systemd escapes one in the name of a unit.
pub fn slashed(path: &Path) -> String {
    path.to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

#[cfg_attr(not(test), allow(dead_code))]
pub const CODE_EXTS: &[&str] = &[
    "rs",
    "ts",
    "mts",
    "cts",
    "tsx",
    "js",
    "jsx",
    "mjs",
    "cjs",
    "py",
    "html",
    "htm",
    "css",
    "hcl",
    "tf",
    "tfvars",
    "sh",
    "bash",
    "yaml",
    "yml",
    "cedar",
    "dockerfile",
    "containerfile",
    "prisma",
    "jsonc",
    "toml",
    "service",
    "mount",
    "socket",
    "timer",
    "path",
    "target",
    "k",
    "lua",
    "proto",
    "wit",
    "sql",
    "md",
];

const SKIP_EXTS: &[&str] = &[
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "ico",
    "bmp",
    "tif",
    "tiff",
    "heic",
    "avif",
    "psd",
    "pdf",
    "zip",
    "gz",
    "tgz",
    "bz2",
    "xz",
    "zst",
    "7z",
    "rar",
    "tar",
    "wasm",
    "so",
    "dylib",
    "a",
    "o",
    "rlib",
    "rmeta",
    "bin",
    "exe",
    "dll",
    "class",
    "jar",
    "pyc",
    "pyo",
    "woff",
    "woff2",
    "ttf",
    "otf",
    "eot",
    "mp3",
    "mp4",
    "wav",
    "flac",
    "ogg",
    "m4a",
    "mov",
    "mkv",
    "avi",
    "webm",
    "lock",
    "sock",
    "npy",
    "npz",
    "pkl",
    "parquet",
    "feather",
    "arrow",
    "avro",
    "h5",
    "hdf5",
    "onnx",
    "pt",
    "pth",
    "safetensors",
    "sqlite",
    "sqlite3",
    "db",
    "xlsx",
    "xls",
    "docx",
    "pptx",
];

/// Build and dependency directories, which the walk skips only outside git, where nothing says
/// which files belong to the project.
const SKIP_DIRS: &[&str] = &["target", "node_modules", ".cargo"];

/// Whether a walk leaves out the directory at `path`: `.git`, and a directory named in
/// `SKIP_DIRS` outside git or, in git, holding no file git tracks or does not ignore.
pub fn skips_dir(path: &Path) -> Result<bool> {
    // § r4dndth75.b@1rny9
    let name = path.file_name().unwrap_or_default();
    if name == ".git" {
        return Ok(true);
    }
    if !SKIP_DIRS.iter().any(|skip| name == *skip) {
        return Ok(false);
    }
    if let Some(held) = held_in_listing(path) {
        return Ok(!held);
    }
    match git_listed(path)? {
        Some(listed) => Ok(listed.is_empty()),
        None => Ok(!crate::side::exists(
            crate::workspace::root_of(path).join(".git"),
        )),
    }
}

/// A directory is a project when its `AGENTS.md` carries a Silcrow block, under any tag the
/// harness accepts.
pub fn is_project(dir: &Path) -> bool {
    // § r4dndth75.a@h62y4
    crate::side::read_to_string(dir.join("AGENTS.md"))
        .is_ok_and(|text| crate::scheme::has_block(&text))
}

/// A walk from a project never enters a nested project or a nested repository.
fn is_boundary(dir: &Path) -> bool {
    // § r4dndth75.b@z2kcy
    crate::side::exists(dir.join(".git")) || is_project(dir)
}

pub struct Project {
    pub root: PathBuf,
    pub notes: Notes,
    /// The public documentation, the `docs` list of the block.
    pub docs: Patterns,
    /// The test code, the `tests` list of the block or each language's convention.
    pub tests: crate::policy::TestPaths,
    /// The records no verb reads or writes, the `sealed` list of the block.
    pub sealed: Patterns,
    /// The nested projects a revision holds, relative to the root, or `None` for the worktree,
    /// whose boundaries are read on disk.
    nested: Option<BTreeSet<PathBuf>>,
}

impl Project {
    pub fn at(root: &Path) -> Result<Self> {
        let agents = crate::side::read_to_string(root.join("AGENTS.md")).ok();
        Self::configured(root, agents.as_deref())
    }

    /// The project at `root` as revision `rev` holds it: the block it held and the nested
    /// projects it held, nothing read from the worktree.
    pub fn at_rev(root: &Path, rev: &str) -> Result<Self> {
        // § f46qcnawn.g@8k85b
        let agents = crate::published::agents_at(root, rev)?;
        let mut project = Self::configured(
            root,
            agents.as_deref().map(crate::scheme::at_commit).as_deref(),
        )?;
        project.nested = Some(
            crate::published::projects_at(root, rev)?
                .into_iter()
                .collect(),
        );
        Ok(project)
    }

    /// `at_rev` of the commit `sha`, read once a run for each set of `AGENTS.md` blobs a commit
    /// holds: a history whose blocks never change reads them once.
    pub fn at_commit(root: &Path, sha: &str) -> Result<Arc<Self>> {
        type Read = HashMap<(PathBuf, Vec<(PathBuf, String)>), Arc<Project>>;
        static READ: OnceLock<Mutex<Read>> = OnceLock::new();
        let key = (
            root.to_path_buf(),
            crate::published::agents_blobs_at(root, sha)?,
        );
        let read = READ.get_or_init(Mutex::default);
        if let Some(project) = read.lock().expect("project cache").get(&key) {
            return Ok(project.clone());
        }
        let project = Arc::new(Self::at_rev(root, sha)?);
        read.lock()
            .expect("project cache")
            .insert(key, project.clone());
        Ok(project)
    }

    fn configured(root: &Path, agents: Option<&str>) -> Result<Self> {
        let policy =
            crate::policy::ProjectPolicy::from_agents(agents).map_err(anyhow::Error::msg)?;
        Ok(Self {
            root: root.to_path_buf(),
            notes: Notes::from_agents(agents)
                .map_err(|e| anyhow::anyhow!("{}: {e}", root.join("AGENTS.md").display()))?,
            docs: policy.docs,
            tests: policy.tests,
            sealed: policy.sealed,
            nested: None,
        })
    }

    /// Whether the file at `rel` belongs to this project and to no project nested in it, nor to
    /// a repository nested in the worktree.
    pub fn owns(&self, rel: &Path) -> bool {
        let mut dir = rel.parent();
        while let Some(d) = dir.filter(|d| !d.as_os_str().is_empty()) {
            let boundary = match &self.nested {
                Some(nested) => nested.contains(d),
                None => is_boundary(&self.root.join(d)),
            };
            if boundary {
                return false;
            }
            dir = d.parent();
        }
        true
    }

    /// Whether the file at `rel`, relative to the project root, is public documentation: the
    /// `docs` list matches it and it is no decision note.
    pub fn is_doc(&self, rel: &Path) -> bool {
        !self.is_note(rel) && self.docs.matches(rel)
    }

    /// Whether the file at `rel`, relative to the project root, is a decision note.
    pub fn is_note(&self, rel: &Path) -> bool {
        self.notes.holds(rel)
    }

    /// Whether a file at `rel`, relative to the project root, is code or a documentation
    /// surface by its own path.
    pub fn holds_code(&self, rel: &Path) -> bool {
        // § fdx2semgz.a@1tfzb
        if self.sealed.matches(rel) {
            return false;
        }
        // § end fdx2semgz.a
        // § r4dndth75.h@a2j4r
        let Some(ext) = rel.extension().and_then(|e| e.to_str()) else {
            // A name alone picks a grammar, as `Dockerfile` does.
            return crate::span_lang::lang_for_path(rel).is_some();
        };
        // § end r4dndth75.h
        !SKIP_EXTS.contains(&ext) && !self.is_note(rel)
    }
}

/// The list a block's `notes` attribute writes when it omits it.
pub const DEFAULT_NOTES: &str = "docs/decisions/**/*.md";

/// A list of patterns of a block attribute, relative to the project root, split on spaces, as in
/// a gitignore. One that opens with `!` excludes, the last pattern that matches a path decides
/// it, and a pattern that matches a directory matches every path below it.
#[derive(Clone, Debug, Default)]
pub struct Patterns {
    patterns: Vec<(bool, String, globset::GlobMatcher)>,
}

/// Each matcher is compiled from its pattern, so the patterns decide equality.
impl PartialEq for Patterns {
    fn eq(&self, other: &Self) -> bool {
        let key = |p: &Self| -> Vec<(bool, String)> {
            p.patterns.iter().map(|(b, s, _)| (*b, s.clone())).collect()
        };
        key(self) == key(other)
    }
}

impl Patterns {
    /// The patterns of `list`, the value of the attribute `attr`. A list that includes no path is
    /// `Ok` only when it is empty, and then matches nothing.
    pub fn parse(attr: &str, list: &str) -> Result<Self> {
        // § r40mp2y8s.a@ngn7n
        let mut patterns = Vec::new();
        for raw in list.split_whitespace() {
            let (include, body) = match raw.strip_prefix('!') {
                Some(rest) => (false, rest),
                None => (true, raw),
            };
            // § r40mp2y8s.c@4qgqh
            if body.starts_with(['/', '\\']) || Path::new(body).is_absolute() {
                bail!("the `{attr}` pattern `{raw}` is an absolute path: write it relative to the project");
            }
            let segments: Vec<&str> = body
                .split(['/', '\\'])
                .filter(|s| !s.is_empty() && *s != ".")
                .collect();
            if segments.contains(&"..") {
                bail!("the `{attr}` pattern `{raw}` leaves the project through `..`: write it inside the project");
            }
            // § end r40mp2y8s.c
            // § r40mp2y8s.f@pyhy0
            let (mut depth, mut class) = (0usize, false);
            for c in body.chars() {
                match c {
                    ']' if class => class = false,
                    _ if class => {}
                    '[' => class = true,
                    '{' => depth += 1,
                    '}' => depth = depth.saturating_sub(1),
                    ',' if depth == 0 => bail!(
                        "the `{attr}` pattern `{raw}` holds a comma outside braces: whitespace separates the patterns of a list, so write `{}`, and `[,]` matches a comma in a name",
                        body.split(',').collect::<Vec<_>>().join(" ")
                    ),
                    _ => {}
                }
            }
            // § end r40mp2y8s.f
            if segments.is_empty() {
                bail!("the `{attr}` pattern `{raw}` names no path");
            }
            let glob = segments.join("/");
            let matcher = globset::GlobBuilder::new(&glob)
                .literal_separator(true)
                .backslash_escape(true)
                .build()
                .map_err(|e| anyhow::anyhow!("the `{attr}` pattern `{raw}` is not a glob: {e}"))?
                .compile_matcher();
            patterns.push((include, glob, matcher));
        }
        if !patterns.is_empty() && !patterns.iter().any(|(include, ..)| *include) {
            bail!("the `{attr}` list `{list}` includes no path");
        }
        Ok(Self { patterns })
    }

    /// Whether the list includes no path.
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// Whether the list matches `rel`, relative to the project root.
    pub fn matches(&self, rel: &Path) -> bool {
        let rel = slashed(rel);
        let rel = Path::new(&rel);
        self.patterns
            .iter()
            .rev()
            .find(|(_, _, glob)| {
                rel.ancestors()
                    .any(|p| !p.as_os_str().is_empty() && glob.is_match(p))
            })
            .is_some_and(|(include, ..)| *include)
    }
}

/// The `notes` list of a block, the patterns of its decision notes.
#[derive(Clone, Debug)]
pub struct Notes {
    patterns: Patterns,
}

impl Notes {
    /// The list of `agents`, an `AGENTS.md` text, or `DEFAULT_NOTES` when its block omits it.
    pub fn from_agents(agents: Option<&str>) -> Result<Self> {
        // § mx2v8eyd9.d@r33te
        match agents.and_then(|text| crate::scheme::attr_from_agents(text, "notes")) {
            Some(list) => Self::parse(&list),
            None => Self::parse(DEFAULT_NOTES),
        }
    }

    /// The list of `agents`, an `AGENTS.md` text that a commit holds, read as that commit wrote
    /// it.
    pub fn at_commit(agents: Option<&str>) -> Result<Self> {
        Self::from_agents(agents.map(crate::scheme::at_commit).as_deref())
    }

    pub fn parse(list: &str) -> Result<Self> {
        // § r40mp2y8s.e@xf1c9
        let patterns = Patterns::parse("notes", list)?;
        if patterns.is_empty() {
            bail!("the `notes` list `{list}` includes no path: name the decision notes, or omit the attribute for `{DEFAULT_NOTES}`");
        }
        Ok(Self { patterns })
    }

    /// Whether `rel`, relative to the project root, is a Markdown file the list matches.
    pub fn holds(&self, rel: &Path) -> bool {
        // § r40mp2y8s.a@q5zkb
        rel.extension().and_then(|e| e.to_str()) == Some("md") && self.patterns.matches(rel)
    }

    /// The paths, relative to the project root, at or below which every path the list includes
    /// lies: the literal segments that open each including pattern.
    pub fn roots(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self
            .patterns
            .patterns
            .iter()
            .filter(|(include, ..)| *include)
            .map(|(_, glob, _)| {
                glob.split('/')
                    .take_while(|s| !s.contains(['*', '?', '[', '{', '\\']))
                    .collect()
            })
            .collect();
        out.sort();
        out.dedup();
        let all = out.clone();
        out.retain(|dir| {
            !all.iter()
                .any(|other| other != dir && dir.starts_with(other))
        });
        out
    }
}

pub fn decision_files(root: &Path) -> Result<Vec<PathBuf>> {
    // § r40mp2y8s@zg28c
    walked("notes", root, || {
        let project = Project::at(root)?;
        let mut out = Vec::new();
        walk(root, &mut out, &|path| {
            project.is_note(path.strip_prefix(&project.root).unwrap_or(path))
        })?;
        // § fdx2semgz.c@hzhcd
        let rel = |path: &Path| {
            path.strip_prefix(&project.root)
                .unwrap_or(path)
                .to_path_buf()
        };
        if let Some(note) = out
            .iter()
            .map(|p| rel(p))
            .find(|p| project.sealed.matches(p))
        {
            bail!(
                "{} is a decision note, and the `sealed` list of `AGENTS.md` matches it: Silcrow writes the ids of its laws there. Exclude it from `sealed`, or from `notes`.",
                slashed(&note)
            );
        }
        // § end fdx2semgz.c
        Ok(out)
    })
}

pub fn doc_files(root: &Path) -> Result<Vec<PathBuf>> {
    // § xs2e8kj86.f@463sd
    let project = Project::at(root)?;
    Ok(code_files(root)?
        .into_iter()
        .filter(|path| project.is_doc(path.strip_prefix(&project.root).unwrap_or(path)))
        .collect())
}

pub fn code_files(root: &Path) -> Result<Vec<PathBuf>> {
    // § xs2e8kj86.f@ejrg5
    walked("code", root, || {
        read_each(code_candidates(root)?, ReadAs::Text)
    })
}

/// The files in another text encoding that the code walk of `root` skips, each of which `check`
/// names. A binary file is skipped unnamed, as an image is.
pub fn skipped_files(root: &Path) -> Result<Vec<PathBuf>> {
    read_each(code_candidates(root)?, ReadAs::Foreign)
}

/// The `paths` read as `want`, in order, failing on the first that cannot be read.
fn read_each(paths: Vec<PathBuf>, want: ReadAs) -> Result<Vec<PathBuf>> {
    let read = crate::par::map_many(paths, |path| read_as(&path).map(|read| (path, read)));
    let mut out = Vec::new();
    for found in read {
        let (path, read) = found?;
        if read == want {
            out.push(path);
        }
    }
    Ok(out)
}

fn code_candidates(root: &Path) -> Result<Vec<PathBuf>> {
    walked("candidates", root, || {
        let project = Project::at(root)?;
        let mut out = Vec::new();
        walk(root, &mut out, &|path| {
            project.holds_code(path.strip_prefix(&project.root).unwrap_or(path))
        })?;
        Ok(out)
    })
}

/// How the walk reads a file.
#[derive(Debug, PartialEq, Eq)]
enum ReadAs {
    /// UTF-8 text, which the walk reads.
    Text,
    /// Binary, which the walk skips.
    Binary,
    /// Text in another encoding that can carry no marker, which the walk skips.
    Foreign,
}

/// How the walk reads the file at `path`. A file that is not UTF-8 text is skipped when it can
/// carry no marker: a binary one, or text in another encoding whose extension is no grammar
/// Silcrow parses and that holds no line shaped as a marker. Fails, naming it, on any other
/// file that is not UTF-8 text or cannot be read.
fn read_as(path: &Path) -> Result<ReadAs> {
    // § r4dndth75.f@bqe1e
    let bytes = crate::side::read(path).with_context(|| format!("read {}", path.display()))?;
    if std::str::from_utf8(&bytes).is_ok() {
        return Ok(ReadAs::Text);
    }
    if is_binary(&bytes) {
        return Ok(ReadAs::Binary);
    }
    // The hook walks a copy of the index inside the git directory, so the path is named from
    // the root of the tree it is in.
    let shown = path
        .ancestors()
        .skip(1)
        .find(|dir| crate::side::exists(dir.join(".git")))
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .display();
    if crate::span_lang::lang_for_path(path).is_some() {
        bail!("{shown} is not UTF-8 text, and Silcrow parses its extension: save it as UTF-8");
    }
    if holds_marker_shape(&bytes) {
        bail!(
            "{shown} is not UTF-8 text, and a line of it is shaped as a marker Silcrow cannot read: save it as UTF-8, or stop tracking it"
        );
    }
    Ok(ReadAs::Foreign)
}

/// Whether the bytes are binary as git reads them: they hold a NUL, as encrypted, compiled and
/// compressed content does and text in an 8-bit encoding never does.
fn is_binary(bytes: &[u8]) -> bool {
    bytes.contains(&0)
}

/// Whether a line of the bytes, read as Latin-1 with a `§` written as Latin-1 or as UTF-8,
/// opens shaped as a marker.
fn holds_marker_shape(bytes: &[u8]) -> bool {
    let text: String = bytes.iter().map(|&b| char::from(b)).collect();
    text.replace("\u{c2}§", "§")
        .trim_start_matches("\u{ef}\u{bb}\u{bf}")
        .lines()
        .any(crate::marker::shaped_as_marker)
}

/// The files under the workspace `root` that the walk of no project reaches, none when `root`
/// is itself a project. Like a project walk, it stops at every project and nested `.git`, and
/// leaves out the files `read_as` skips.
pub fn files_outside_projects(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    if is_project(root) {
        return Ok(found);
    }
    walk(root, &mut found, &|path| {
        path.extension()
            .and_then(|e| e.to_str())
            .is_none_or(|ext| !SKIP_EXTS.contains(&ext))
    })?;
    let mut out = Vec::new();
    for path in found {
        if read_as(&path)? == ReadAs::Text {
            out.push(path);
        }
    }
    Ok(out)
}

/// Whether a file at `rel` in the project, one git tracks at some revision and present on disk
/// or not, is one `code_files` walks.
pub fn walks_to(project: &Project, rel: &Path) -> bool {
    project.owns(rel) && project.holds_code(rel)
}

/// Whether a file at `rel` in the project lies behind a repository nested in `root`, which no
/// run reads.
pub fn behind_nested_repo(root: &Path, rel: &Path) -> bool {
    dirs_of(rel).any(|d| crate::side::exists(root.join(d).join(".git")))
}

/// The directories between a project root and the file at `rel`, innermost first.
fn dirs_of(rel: &Path) -> impl Iterator<Item = &Path> {
    rel.ancestors()
        .skip(1)
        .filter(|d| !d.as_os_str().is_empty())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, keep: &dyn Fn(&Path) -> bool) -> Result<()> {
    if !crate::side::is_dir(dir) {
        return Ok(());
    }
    let mut listed = git_listed(dir)?;
    let mut stops = Vec::new();
    let mut meet = |path: &Path| listed.as_mut().is_none_or(|files| files.remove(path));
    descend(
        dir,
        out,
        &mut |path| meet(path) && keep(path),
        &mut |stop| stops.push(stop),
    )?;
    out.sort();
    // § r4dndth75.c@9qajv
    let mut unmet: Vec<PathBuf> = listed
        .into_iter()
        .flatten()
        .filter(|path| !stops.iter().any(|stop| path.starts_with(stop)) && keep(path))
        .collect();
    unmet.sort();
    // Such a file reads under the name git lists. When git lists both names, the disk holds the
    // file of one alone, which the walk met.
    let met = out.len();
    for path in unmet {
        let Some(spelled) = respelled(dir, &path)?.map(|rel| dir.join(rel)) else {
            continue;
        };
        let stopped = stops.iter().any(|stop| spelled.starts_with(stop));
        if !stopped && out[..met].binary_search(&spelled).is_err() {
            out.push(path);
        }
    }
    out.sort();
    // § end r4dndth75.c
    Ok(())
}

/// The name under `dir` the disk gives the file `path`, when it differs from it only by case or
/// by Unicode composition: a disk that reads both names as one opens the file by either, and
/// git keeps the one it was added under.
fn respelled(dir: &Path, path: &Path) -> Result<Option<PathBuf>> {
    let regular = std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
    if !regular {
        return Ok(None);
    }
    let real = std::fs::canonicalize(path)?;
    let (Ok(real), Ok(name)) = (
        real.strip_prefix(std::fs::canonicalize(dir)?),
        path.strip_prefix(dir),
    ) else {
        return Ok(None);
    };
    let fold = |path: &Path| {
        path.to_string_lossy()
            .nfc()
            .collect::<String>()
            .to_lowercase()
    };
    Ok((real != name && fold(real) == fold(name)).then(|| real.to_path_buf()))
}

/// The files under `dir` that git tracks or that are untracked and not ignored, none outside
/// git, where every file counts.
fn git_listed(dir: &Path) -> Result<Option<HashSet<PathBuf>>> {
    // § r4dndth75.c@abgqs
    git_ls_files(dir, &["--cached", "--others", "--exclude-standard"])
}

/// Whether a file git tracks or does not ignore lies below `path`, read from the listing of its
/// repository when the run holds one: asking git for each build directory starts a process each.
fn held_in_listing(path: &Path) -> Option<bool> {
    if !READ_ONLY.load(Ordering::Relaxed) {
        return None;
    }
    let which = ["--cached", "--others", "--exclude-standard"];
    let key = (
        crate::workspace::root_of(path),
        which.iter().map(|w| w.to_string()).collect(),
    );
    let listings = listings().lock().expect("listing cache");
    let files = listings.get(&key)?.as_ref()?;
    Some(files.iter().any(|file| file.starts_with(path)))
}

/// What git lists of a repository that says where its projects are.
pub struct RepoListing {
    /// Each directory whose `AGENTS.md` git tracks, or that holds a file git tracks or does not
    /// ignore beside an `AGENTS.md` git ignores.
    pub blocks: BTreeSet<PathBuf>,
    /// Each nested repository, a submodule or a checkout git does not track.
    pub nested: BTreeSet<PathBuf>,
    /// Each directory git ignores whole.
    pub ignored: BTreeSet<PathBuf>,
}

/// The listing of the repository at `root`, none outside a git repository git can read. One
/// walk of the tree answers it, and the run keeps the files it lists for its later walks.
pub fn listing(root: &Path) -> Result<Option<RepoListing>> {
    if !crate::side::in_git(root) || in_index_tree(root) {
        return Ok(None);
    }
    let Ok(staged) = crate::git::staged(root) else {
        return Ok(None);
    };
    let Ok((untracked, ignored)) = crate::git::unstaged(root) else {
        return Ok(None);
    };
    let names_block = |path: &Path| {
        path.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("AGENTS.md"))
    };
    let mut out = RepoListing {
        blocks: BTreeSet::new(),
        nested: BTreeSet::new(),
        ignored: BTreeSet::new(),
    };
    let mut files = HashSet::new();
    let mut tracked = HashSet::new();
    for ([mode, _, _], rel) in staged {
        let path = root.join(rel.as_str());
        if mode == "160000" {
            out.nested.insert(path.clone());
        }
        tracked.insert(path);
    }
    for rel in untracked {
        let path = root.join(rel.as_str());
        if rel.as_str().ends_with('/') {
            out.nested.insert(path.clone());
        }
        files.insert(path);
    }
    files.extend(tracked.iter().cloned());
    let mut hidden = BTreeSet::new();
    for rel in ignored {
        let path = root.join(rel.as_str());
        if rel.as_str().ends_with('/') {
            out.ignored.insert(path);
        } else if names_block(&path) {
            hidden.extend(path.parent().map(Path::to_path_buf));
        }
    }
    for path in files.iter().filter(|path| names_block(path)) {
        out.blocks.extend(path.parent().map(Path::to_path_buf));
    }
    // A block git ignores counts where git lists a file beside or below it.
    hidden.retain(|dir| files.iter().any(|file| file.starts_with(dir)));
    out.blocks.append(&mut hidden);
    if READ_ONLY.load(Ordering::Relaxed) {
        let mut held = listings().lock().expect("listing cache");
        let key = |which: &[&str]| {
            (
                root.to_path_buf(),
                which.iter().map(|w| w.to_string()).collect::<Vec<_>>(),
            )
        };
        held.insert(key(&["--cached"]), Some(tracked));
        held.insert(
            key(&["--cached", "--others", "--exclude-standard"]),
            Some(files),
        );
    }
    Ok(Some(out))
}

/// The files under `dir` that git does not track and does not ignore, which the walk reads and
/// the index the hooks check does not hold. None outside git and in the hooks' index tree.
pub fn untracked_files(dir: &Path) -> Result<BTreeSet<PathBuf>> {
    // Listing what is not tracked walks the whole tree, and the run may hold that walk already.
    if READ_ONLY.load(Ordering::Relaxed) {
        let tracked = git_ls_files(dir, &["--cached"])?.unwrap_or_default();
        let listed = git_listed(dir)?.unwrap_or_default();
        return Ok(listed.difference(&tracked).cloned().collect());
    }
    let listed = git_ls_files(dir, &["--others", "--exclude-standard"])?;
    Ok(listed.into_iter().flatten().collect())
}

fn git_ls_files(dir: &Path, which: &[&str]) -> Result<Option<HashSet<PathBuf>>> {
    if !READ_ONLY.load(Ordering::Relaxed) {
        return list_files(dir, which);
    }
    let key = (
        dir.to_path_buf(),
        which.iter().map(|w| w.to_string()).collect(),
    );
    if let Some(found) = listings().lock().expect("listing cache").get(&key) {
        return Ok(found.clone());
    }
    let found = list_files(dir, which)?;
    listings()
        .lock()
        .expect("listing cache")
        .insert(key, found.clone());
    Ok(found)
}

/// Whether `root` is the tree the hooks write the index out as, inside the git directory itself
/// with a `.git` file pointing back to it: git cannot list from there, and every file of it is
/// staged.
fn in_index_tree(root: &Path) -> bool {
    let link = crate::side::read_to_string(root.join(".git")).unwrap_or_default();
    link.trim()
        .strip_prefix("gitdir: ")
        .is_some_and(|git_dir| root.starts_with(git_dir))
}

fn list_files(dir: &Path, which: &[&str]) -> Result<Option<HashSet<PathBuf>>> {
    let root = crate::workspace::root_of(dir);
    if !crate::side::exists(root.join(".git")) || in_index_tree(&root) {
        return Ok(None);
    }
    // From the root: a hook gets GIT_INDEX_FILE relative to the root, which a nested project
    // directory would resolve wrongly.
    let under = match dir.strip_prefix(&root) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy(),
        _ => ".".into(),
    };
    let files = crate::git::ls_files(&root, None, &[which, &["--", &under]].concat())?;
    let files = files.iter().map(|rel| root.join(rel.as_str()));
    Ok(Some(files.collect()))
}

/// Adds to `out` each regular file below `dir` that `keep` holds, and names each directory it
/// stops at.
fn descend(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    keep: &mut dyn FnMut(&Path) -> bool,
    stop: &mut dyn FnMut(PathBuf),
) -> Result<()> {
    for entry in crate::side::read_dir(dir)? {
        // § d1bc2zca5.d@vemea
        let entry = entry?;
        let path = entry.path();
        if entry.file_name() == ".git" {
            continue;
        }
        let kind = entry.file_type()?;
        // A link may point out of the tree, at a body that differs per machine or is absent.
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if is_boundary(&path) || skips_dir(&path)? {
                stop(path);
                continue;
            }
            descend(&path, out, keep, stop)?;
        } else if kind.is_file() && keep(&path) {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A disk that ignores case or composition opens a file by a name git lists and the walk
    /// never meets: it is read under that name, once.
    #[test]
    fn a_file_the_disk_spells_otherwise_than_git_reads_under_the_name_git_lists() {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            crate::git::run(dir.path(), args).unwrap();
        };
        git(&["init", "-q"]);
        for file in ["Util.py", "gone.py", "caf\u{e9}.py"] {
            std::fs::write(dir.path().join(file), "x = 1\n").unwrap();
        }
        git(&["add", "-A"]);
        std::fs::remove_file(dir.path().join("gone.py")).unwrap();
        let read = || {
            let mut out = Vec::new();
            walk(dir.path(), &mut out, &|_| true).unwrap();
            out
        };
        let listed = read();
        assert_eq!(listed.len(), 2);
        if !dir.path().join("UTIL.PY").exists() {
            return;
        }
        for (from, to) in [("Util.py", "util.py"), ("caf\u{e9}.py", "cafe\u{301}.py")] {
            std::fs::rename(dir.path().join(from), dir.path().join(to)).unwrap();
            assert_eq!(read(), listed);
            std::fs::rename(dir.path().join(to), dir.path().join(from)).unwrap();
        }
        // Git holds both names, of which the disk holds one file.
        let blob = crate::git::run(dir.path(), &["rev-parse", ":Util.py"]).unwrap();
        git(&[
            "-c",
            "core.ignoreCase=false",
            "update-index",
            "--add",
            "--cacheinfo",
        ]
        .iter()
        .copied()
        .chain([format!("100644,{blob},util.py").as_str()])
        .collect::<Vec<_>>());
        assert_eq!(read(), listed);
    }

    #[test]
    fn a_decisions_pattern_outside_the_project_or_not_a_glob_is_refused() {
        for list in [
            "/abs/docs/**",
            "../docs/**",
            "docs/../../x",
            "docs/[",
            "!docs/archive/**",
            "",
            "!",
        ] {
            assert!(Notes::parse(list).is_err(), "{list:?}");
        }
        let block = "<silcrow notes=\"\">\n</silcrow>\n";
        assert!(Notes::from_agents(Some(block)).is_err());
    }

    #[test]
    fn the_default_decisions_list_is_docs_decisions_and_only_when_omitted() {
        let notes = Notes::from_agents(Some("<silcrow>\n</silcrow>\n")).unwrap();
        assert!(notes.holds(Path::new("docs/decisions/x.md")));
        assert!(notes.holds(Path::new("docs/decisions/cli/x.md")));
        assert!(!notes.holds(Path::new("docs/guide.md")));
        assert!(!notes.holds(Path::new("docs/decisions/x.rs")));
        assert!(!notes.holds(Path::new("src/docs/decisions/x.md")));
        assert_eq!(notes.roots(), [PathBuf::from("docs/decisions")]);
        let explicit =
            Notes::from_agents(Some("<silcrow notes=\"notes/*.md\">\n</silcrow>\n")).unwrap();
        assert!(!explicit.holds(Path::new("docs/decisions/x.md")));
    }

    #[test]
    fn a_custom_decisions_list_excludes_with_a_later_negation() {
        let notes =
            Notes::parse("./docs/**/*.md !docs/archive/** docs/archive/keep.md rules").unwrap();
        assert!(notes.holds(Path::new("docs/x.md")));
        assert!(notes.holds(Path::new("docs/a/b/x.md")));
        assert!(!notes.holds(Path::new("docs/archive/old.md")));
        assert!(!notes.holds(Path::new("docs/archive/deep/old.md")));
        assert!(notes.holds(Path::new("docs/archive/keep.md")));
        assert!(
            notes.holds(Path::new("rules/pay.md")),
            "a directory covers its files"
        );
        assert!(!notes.holds(Path::new("readme.md")));
        assert_eq!(
            notes.roots(),
            [PathBuf::from("docs"), PathBuf::from("rules")]
        );
        let star = Notes::parse("*.md").unwrap();
        assert!(star.holds(Path::new("x.md")));
        assert!(!star.holds(Path::new("docs/x.md")), "`*` stops at a `/`");
        assert_eq!(star.roots(), [PathBuf::new()]);
    }

    #[test]
    fn documentation_is_what_the_docs_list_matches_outside_the_notes() {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["docs/decisions", "docs/archive", "docs/ideation", "notes"] {
            std::fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        for (rel, text) in [
            ("docs/guide.md", "guide"),
            ("docs/decisions/x.md", "law"),
            ("docs/archive/old.md", "old"),
            ("docs/ideation/idea.md", "idea"),
            ("notes/n.md", "note"),
        ] {
            std::fs::write(dir.path().join(rel), text).unwrap();
        }
        let rels = |files: Vec<PathBuf>| -> Vec<String> {
            files
                .iter()
                .map(|p| slashed(p.strip_prefix(dir.path()).unwrap()))
                .collect()
        };
        std::fs::write(dir.path().join("AGENTS.md"), "<silcrow>\n</silcrow>\n").unwrap();
        assert!(doc_files(dir.path()).unwrap().is_empty());
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow docs=\"docs/**/*.md notes/**\">\n</silcrow>\n",
        )
        .unwrap();
        assert_eq!(
            rels(decision_files(dir.path()).unwrap()),
            ["docs/decisions/x.md"]
        );
        let docs = rels(doc_files(dir.path()).unwrap());
        for kept in [
            "docs/archive/old.md",
            "docs/ideation/idea.md",
            "docs/guide.md",
            "notes/n.md",
        ] {
            assert!(docs.contains(&kept.to_string()), "{kept}: {docs:?}");
        }
        assert!(
            !docs.contains(&"docs/decisions/x.md".to_string()),
            "{docs:?}"
        );
        let code = rels(code_files(dir.path()).unwrap());
        assert!(
            code.contains(&"docs/archive/old.md".to_string()),
            "{code:?}"
        );
        assert!(
            !code.contains(&"docs/decisions/x.md".to_string()),
            "{code:?}"
        );
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow notes=\"notes/**/*.md docs/**/*.md !docs/guide.md\" docs=\"**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        assert_eq!(
            rels(decision_files(dir.path()).unwrap()),
            [
                "docs/archive/old.md",
                "docs/decisions/x.md",
                "docs/ideation/idea.md",
                "notes/n.md"
            ]
        );
        assert_eq!(
            rels(doc_files(dir.path()).unwrap()),
            ["AGENTS.md", "docs/guide.md"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_walk_skips_a_symlinked_file_and_directory() {
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("lib.py"), "def fee():\n    return 1\n").unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("app.py"), "import lib\n").unwrap();
        std::os::unix::fs::symlink(outside.path().join("lib.py"), dir.path().join("lib.py"))
            .unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("vendor")).unwrap();
        let files = code_files(dir.path()).unwrap();
        assert_eq!(files, vec![dir.path().join("app.py")]);
    }

    #[test]
    fn walk_stops_at_a_nested_project_and_a_nested_repository() {
        let dir = tempfile::tempdir().unwrap();
        let block = "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n";
        std::fs::write(dir.path().join("AGENTS.md"), block).unwrap();
        std::fs::create_dir_all(dir.path().join("pkg/src")).unwrap();
        std::fs::write(dir.path().join("pkg/AGENTS.md"), block).unwrap();
        std::fs::write(dir.path().join("pkg/src/lib.rs"), "").unwrap();
        std::fs::create_dir_all(dir.path().join("vendor/x/.git")).unwrap();
        std::fs::write(dir.path().join("vendor/x/lib.rs"), "").unwrap();
        std::fs::create_dir_all(dir.path().join("plain")).unwrap();
        std::fs::write(dir.path().join("plain/AGENTS.md"), "# no block\n").unwrap();
        std::fs::write(dir.path().join("plain/lib.rs"), "").unwrap();
        let files = code_files(dir.path()).unwrap();
        let rels: Vec<_> = files
            .iter()
            .map(|p| {
                p.strip_prefix(dir.path())
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert!(rels.contains(&"plain/lib.rs".to_string()), "{rels:?}");
        assert!(!rels.iter().any(|r| r.starts_with("pkg/")), "{rels:?}");
        assert!(!rels.iter().any(|r| r.starts_with("vendor/")), "{rels:?}");
    }

    #[test]
    fn in_git_the_walk_reads_tracked_and_unignored_untracked_files_only() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let status = crate::test_git()
                .args(args)
                .current_dir(root)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(
            root.join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\" docs=\"*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::write(root.join(".gitignore"), ".venv/\nlocal.py\nnotes.md\n").unwrap();
        std::fs::create_dir_all(root.join(".venv/lib")).unwrap();
        std::fs::create_dir_all(root.join("docs/decisions")).unwrap();
        for (rel, text) in [
            ("tracked.py", "x = 1\n"),
            ("new.py", "x = 2\n"),
            ("local.py", "x = 3\n"),
            (".venv/lib/util.py", "x = 4\n"),
            ("forced.py", "x = 5\n"),
            ("guide.md", "# Guide\n"),
            ("notes.md", "# Notes\n"),
            ("docs/decisions/x.md", "# X\n"),
        ] {
            std::fs::write(root.join(rel), text).unwrap();
        }
        git(&["add", "tracked.py", "AGENTS.md", ".gitignore"]);
        git(&["add", "-f", "forced.py"]);
        std::fs::write(
            root.join(".gitignore"),
            ".venv/\nlocal.py\nnotes.md\nforced.py\n",
        )
        .unwrap();
        let rels = |files: Vec<PathBuf>| -> Vec<String> {
            files
                .iter()
                .map(|p| p.strip_prefix(root).unwrap().to_string_lossy().into_owned())
                .collect()
        };
        let code = rels(code_files(root).unwrap());
        for kept in ["tracked.py", "new.py", "forced.py"] {
            assert!(code.contains(&kept.to_string()), "{kept}: {code:?}");
        }
        for dropped in ["local.py", ".venv/lib/util.py"] {
            assert!(!code.contains(&dropped.to_string()), "{dropped}: {code:?}");
        }
        let docs = rels(doc_files(root).unwrap());
        assert!(docs.contains(&"guide.md".to_string()), "{docs:?}");
        assert!(!docs.contains(&"notes.md".to_string()), "{docs:?}");
        assert_eq!(rels(decision_files(root).unwrap()), ["docs/decisions/x.md"]);
    }

    #[test]
    fn in_git_a_build_directory_name_skips_only_what_git_does_not_list() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let status = crate::test_git()
                .args(args)
                .current_dir(root)
                .output()
                .unwrap()
                .status;
            assert!(status.success(), "git {args:?}");
        };
        std::fs::write(
            root.join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::write(root.join(".gitignore"), "/target/\n").unwrap();
        for rel in [
            "app/target/rules.py",
            "web/node_modules/lib.js",
            "target/debug/out.rs",
        ] {
            std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
            std::fs::write(root.join(rel), "x = 1\n").unwrap();
        }
        let rels = || -> Vec<String> {
            code_files(root)
                .unwrap()
                .iter()
                .map(|p| p.strip_prefix(root).unwrap().to_string_lossy().into_owned())
                .collect()
        };
        let outside = rels();
        for dropped in ["app/target/rules.py", "web/node_modules/lib.js"] {
            assert!(!outside.contains(&dropped.to_string()), "{outside:?}");
        }
        git(&["init", "-q"]);
        git(&["add", "app/target/rules.py"]);
        let code = rels();
        for kept in ["app/target/rules.py", "web/node_modules/lib.js"] {
            assert!(code.contains(&kept.to_string()), "{kept}: {code:?}");
        }
        assert!(!code.iter().any(|r| r.starts_with("target/")), "{code:?}");
        let project = Project::at(root).unwrap();
        assert!(walks_to(&project, Path::new("app/target/rules.py")));
    }

    #[test]
    fn the_index_tree_inside_the_git_directory_reads_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let status = crate::test_git()
            .args(["init", "-q"])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success());
        let git_dir = root.join(".git").canonicalize().unwrap();
        let tree = git_dir.join("silcrow-index");
        std::fs::create_dir_all(&tree).unwrap();
        std::fs::write(
            tree.join(".git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        std::fs::write(
            tree.join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::write(tree.join("staged.py"), "x = 1\n").unwrap();
        let code = code_files(&tree).unwrap();
        assert!(code.contains(&tree.join("staged.py")), "{code:?}");
    }

    #[test]
    fn code_files_include_fallback_exts_and_skip_binaries() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("main.go"), "package main\n").unwrap();
        std::fs::write(dir.path().join("pic.png"), []).unwrap();
        let files = code_files(dir.path()).unwrap();
        let names: Vec<_> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"main.go".to_string()));
        assert!(names.contains(&"AGENTS.md".to_string()));
        assert!(!names.contains(&"pic.png".to_string()));
    }

    /// A file that is not UTF-8 is skipped only when it can carry no marker: a binary one,
    /// unnamed, or text in another encoding that no grammar reads and where no line is shaped as
    /// a marker, named. Any other fails, named.
    #[test]
    fn a_file_that_is_not_utf8_is_skipped_only_when_it_can_carry_no_marker() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n",
        )
        .unwrap();
        std::fs::write(root.join("data.csv"), b"caf\xe9;1\n").unwrap();
        std::fs::write(
            root.join("law.csv"),
            b"Art. \xa7 3;# \xa7 abc\n-- \xa7 Gesetzbuch\n",
        )
        .unwrap();
        std::fs::write(
            root.join("statement.csv"),
            b"\x00GITCRYPT\x00\x8f# \xa7 abcdefgh1.a\n\xe9",
        )
        .unwrap();
        std::fs::write(root.join("model.npy"), b"\x93NUMPY\xa7\xff").unwrap();
        std::fs::write(root.join("blob"), b"\xff\xfe\x00").unwrap();
        std::fs::write(root.join("ok.py"), "x = 1\n").unwrap();
        let names = |files: Vec<PathBuf>| -> Vec<String> {
            files
                .iter()
                .map(|p| p.strip_prefix(root).unwrap().display().to_string())
                .collect()
        };
        assert_eq!(names(code_files(root).unwrap()), ["AGENTS.md", "ok.py"]);
        assert_eq!(names(skipped_files(root).unwrap()), ["data.csv", "law.csv"]);
        for (name, bytes, why) in [
            (
                "bad.py",
                &b"x = '\xe9'\n"[..],
                "Silcrow parses its extension",
            ),
            (
                "latin1.txt",
                &b"caf\xe9\n# \xa7 abcdefgh1.a\n"[..],
                "shaped as a marker",
            ),
            (
                "utf8.txt",
                &b"x \xff\n// \xc2\xa7 one +draft\n"[..],
                "shaped as a marker",
            ),
        ] {
            std::fs::write(root.join(name), bytes).unwrap();
            let err = format!("{:#}", code_files(root).unwrap_err());
            assert!(
                err.contains(&root.join(name).display().to_string()),
                "{err}"
            );
            assert!(err.contains(why), "{err}");
            assert!(skipped_files(root).is_err());
            std::fs::remove_file(root.join(name)).unwrap();
        }
        let ws = tempfile::tempdir().unwrap();
        std::fs::create_dir(ws.path().join("app")).unwrap();
        std::fs::write(
            ws.path().join("app/AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::write(ws.path().join("data.csv"), b"caf\xe9;1\n").unwrap();
        std::fs::create_dir_all(ws.path().join("finance/bank")).unwrap();
        std::fs::write(
            ws.path().join("finance/bank/s.csv"),
            b"\x00GITCRYPT\x00\xa7",
        )
        .unwrap();
        let outside = files_outside_projects(ws.path()).unwrap();
        assert!(outside.is_empty(), "{outside:?}");
        std::fs::write(ws.path().join("stray.py"), b"# \xa7 x\n\xff").unwrap();
        let err = format!("{:#}", files_outside_projects(ws.path()).unwrap_err());
        assert!(err.contains("stray.py"), "{err}");
    }
}
