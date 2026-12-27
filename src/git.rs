//! The one place Silcrow starts git and reads what it lists. Every command reads git's output
//! the same way whatever the person's configuration says, so a setting such as `color.ui=always`
//! or `core.quotePath` never reaches what a verb parses (d0ta3jafx.s). Paths are read between
//! NUL bytes, as git holds them, and patches as text, whatever an attribute says of the file.
#![allow(clippy::disallowed_methods)]

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::{LazyLock, Mutex};

use crate::workspace::root_of;

/// The variables `git rev-parse --local-env-vars` names: each binds a command to one
/// repository, which a hook sets for its own.
const LOCAL_GIT_ENV: [&str; 15] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX",
    "GIT_SHALLOW_FILE",
    "GIT_COMMON_DIR",
];

/// The variables that change the paths git matches or the context it prints.
const OUTPUT_ENV: [&str; 4] = [
    "GIT_DIFF_OPTS",
    "GIT_GLOB_PATHSPECS",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_ICASE_PATHSPECS",
];

/// Each setting of the person's git configuration that changes the text git prints, held to
/// git's own default. `-c` outranks every configuration file.
const OUTPUT_CONFIG: [&str; 23] = [
    "core.quotePath=false",
    "core.bigFileThreshold=512m",
    "color.ui=never",
    "color.diff=never",
    "color.grep=never",
    "diff.algorithm=myers",
    "diff.interHunkContext=0",
    "diff.renameLimit=1000",
    "diff.noprefix=false",
    "diff.mnemonicPrefix=false",
    "diff.srcPrefix=a/",
    "diff.dstPrefix=b/",
    "diff.relative=false",
    "diff.renames=true",
    "diff.external=",
    "diff.submodule=short",
    "diff.ignoreSubmodules=untracked",
    "log.showSignature=false",
    "log.showRoot=true",
    "log.decorate=false",
    "log.abbrevCommit=false",
    "log.follow=false",
    "log.date=default",
];

/// The repository the process runs in, which the git variables it inherits are for.
static OWN_REPO: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    let cwd = std::env::current_dir().ok()?;
    std::fs::canonicalize(root_of(&cwd)).ok()
});

/// A `git` command run in `dir`, each pathspec read as the path it writes. In another repository
/// than the process's own, a submodule or a nested clone, it drops the variables that bind git to
/// one repository, as git does for a submodule: a hook's `GIT_INDEX_FILE` names the index of its
/// own repository.
fn command(dir: &Path) -> Command {
    // § gyhzk1qye.d@fb3m2
    let mut cmd = Command::new("git");
    cmd.current_dir(dir);
    for setting in OUTPUT_CONFIG {
        cmd.args(["-c", setting]);
    }
    cmd.arg("--literal-pathspecs");
    for var in OUTPUT_ENV {
        cmd.env_remove(var);
    }
    let repo = std::fs::canonicalize(root_of(dir)).ok();
    if repo.is_none() || repo != *OWN_REPO {
        for var in LOCAL_GIT_ENV {
            cmd.env_remove(var);
        }
    }
    cmd
}

/// What `git <args>` leaves, its exit status for the caller to read.
pub fn output(dir: &Path, args: &[&str]) -> Result<Output> {
    // Only the readers below take a list of paths or a patch apart.
    debug_assert!(
        !matches!(args.first(), Some(&("ls-files" | "ls-tree" | "grep")))
            && !args
                .iter()
                .any(|arg| matches!(*arg, "-p" | "-U0" | "--name-only" | "--name-status")),
        "a listing of paths or a patch has its own reader: {args:?}"
    );
    finished(command(dir).args(args), args)
}

fn finished(cmd: &mut Command, args: &[&str]) -> Result<Output> {
    crate::timing::git(args, || cmd.output()).with_context(|| format!("git {}", args.join(" ")))
}

/// The text `git <args>` printed, or git's own message when it failed.
fn printed(out: Output, args: &[&str]) -> Result<String> {
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The trimmed text `git <args>` prints. It fails with git's message when git does.
pub fn run(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(printed(output(dir, args)?, args)?.trim().to_string())
}

/// What `git <args>` prints, `None` when it fails, asked once between two writes of the run.
pub fn once(dir: &Path, args: &[&str]) -> Option<String> {
    crate::walk::answered(dir, &args.join("\0"), || run(dir, args).ok())
}

/// Whether `git <args>` succeeds.
pub fn ok(dir: &Path, args: &[&str]) -> bool {
    output(dir, args).is_ok_and(|out| out.status.success())
}

/// `run` with the index at `index` in place of the repository's.
pub fn run_on(index: &Path, dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = command(dir);
    cmd.env("GIT_INDEX_FILE", index).args(args);
    Ok(printed(finished(&mut cmd, args)?, args)?.trim().to_string())
}

/// `run` with `input` on its standard input.
pub fn feed(dir: &Path, args: &[&str], input: &[u8]) -> Result<()> {
    let mut child = command(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Git's own message names a failure better than the pipe it closed.
    let sent = child.stdin.take().expect("piped stdin").write_all(input);
    printed(child.wait_with_output()?, args)?;
    Ok(sent?)
}

/// A path as git names it, from the top of the repository. A project below the top names the
/// same file by another path, so only `under` turns this one into a path of a project.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TopPath(String);

impl TopPath {
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path from `dir`, a directory from the top that ends in `/`, or `""` for the top.
    pub fn under(&self, dir: &str) -> Option<PathBuf> {
        self.0.strip_prefix(dir).map(PathBuf::from)
    }
}

/// `args` with `flags` right after the subcommand.
fn flagged<'a>(args: &[&'a str], flags: &[&'a str]) -> Vec<&'a str> {
    let at = args.iter().position(|arg| !arg.starts_with('-'));
    let (head, tail) = args.split_at(at.map_or(args.len(), |at| at + 1));
    [head, flags, tail].concat()
}

/// The fields `git <args>` prints between NUL bytes, `flags` right after the subcommand.
fn fields(dir: &Path, args: &[&str], flags: &[&str]) -> Result<Vec<String>> {
    let args = flagged(args, flags);
    let out = printed(finished(command(dir).args(&args), &args)?, &args)?;
    Ok(out.split_terminator('\0').map(str::to_string).collect())
}

/// The files `git ls-files <args>` lists, from the index at `index` when one stands in for the
/// repository's.
pub fn ls_files(dir: &Path, index: Option<&Path>, args: &[&str]) -> Result<Vec<TopPath>> {
    let mut cmd = command(dir);
    if let Some(index) = index {
        cmd.env("GIT_INDEX_FILE", index);
    }
    let args = [&["ls-files", "-z", "--full-name"], args].concat();
    let out = printed(finished(cmd.args(&args), &args)?, &args)?;
    Ok(out.split_terminator('\0').map(TopPath::new).collect())
}

/// Each entry `git <args>` lists, three fields and a path.
fn entries(dir: &Path, args: &[&str], flags: &[&str]) -> Result<Vec<([String; 3], TopPath)>> {
    fields(dir, args, flags)?
        .iter()
        .map(|entry| {
            let (meta, path) = entry.split_once('\t').unwrap_or_default();
            let meta: Vec<String> = meta.split(' ').map(str::to_string).collect();
            match meta.try_into() {
                Ok(meta) => Ok((meta, TopPath::new(path))),
                Err(_) => bail!("git {}: malformed entry {entry:?}", args.join(" ")),
            }
        })
        .collect()
}

/// Each entry of the index: its mode, its blob and its stage, then its path.
pub fn staged(dir: &Path) -> Result<Vec<([String; 3], TopPath)>> {
    entries(dir, &["ls-files"], &["-z", "--stage", "--full-name"])
}

/// The paths git does not track, then those it ignores, each directory it ignores whole and each
/// nested repository named once with a `/` at its end.
pub fn unstaged(dir: &Path) -> Result<(Vec<TopPath>, Vec<TopPath>)> {
    // Without the lock, `status` leaves the index as it is.
    let args = ["--no-optional-locks", "status"];
    let flags = [
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--ignored=traditional",
        "--no-renames",
    ];
    let (mut untracked, mut ignored) = (Vec::new(), Vec::new());
    for field in fields(dir, &args, &flags)? {
        match field.split_at_checked(3) {
            Some(("?? ", path)) => untracked.push(TopPath::new(path)),
            Some(("!! ", path)) => ignored.push(TopPath::new(path)),
            _ => {}
        }
    }
    Ok((untracked, ignored))
}

/// Each file the tree `rev` holds below `under`, a directory from the top, `""` for all: its
/// mode, its type and its object, then its path.
pub fn tree(top: &Path, rev: &str, under: &str) -> Result<Vec<([String; 3], TopPath)>> {
    let under = if under.is_empty() { "." } else { under };
    let args = ["ls-tree", rev, "--", under];
    entries(top, &args, &["-r", "-z", "--full-tree"])
}

/// The commits `revs` in the order of their dates, so a read of each in turn meets near trees.
pub fn by_date<'a>(dir: &Path, revs: impl Iterator<Item = &'a String>) -> Result<Vec<String>> {
    let revs: Vec<&str> = revs.map(String::as_str).collect();
    if revs.is_empty() {
        return Ok(Vec::new());
    }
    let sorted = run(
        dir,
        &[&["rev-list", "--no-walk=sorted"], &revs[..]].concat(),
    )?;
    Ok(sorted.lines().map(str::to_string).collect())
}

/// The files below `under` that `git grep <args>` matches, whatever an attribute says of them,
/// in the tree `rev` or in the worktree.
pub fn grep(dir: &Path, args: &[&str], rev: Option<&str>, under: &str) -> Result<Vec<TopPath>> {
    grep_in(dir, args, rev, &[under])
}

/// `grep` below each path of `under`, which is not empty: git reads no path as every path.
pub fn grep_in(
    dir: &Path,
    args: &[&str],
    rev: Option<&str>,
    under: &[&str],
) -> Result<Vec<TopPath>> {
    // A system refuses a command line past about a megabyte, which a commit of a vendored tree
    // reaches, and `git grep` reads its paths from nowhere else.
    const PATHS: usize = 500;
    let mut found = Vec::new();
    for under in under.chunks(PATHS) {
        found.extend(grep_once(dir, args, rev, under)?);
    }
    Ok(found)
}

fn grep_once(
    dir: &Path,
    args: &[&str],
    rev: Option<&str>,
    under: &[&str],
) -> Result<Vec<TopPath>> {
    let mut args = [&["grep", "--text", "-l", "-z", "--full-name"], args].concat();
    args.extend(rev);
    args.push("--");
    args.extend(under);
    let out = finished(command(dir).args(&args), &args)?;
    // `git grep` exits 1 when no line matches.
    if out.status.code() == Some(1) && out.stdout.is_empty() {
        return Ok(Vec::new());
    }
    let prefix = rev.map(|rev| format!("{rev}:")).unwrap_or_default();
    Ok(printed(out, &args)?
        .split_terminator('\0')
        .map(|path| TopPath::new(path.strip_prefix(&prefix).unwrap_or(path)))
        .collect())
}

/// A path a comparison touched, as each side names it: the two differ only for a rename, whose
/// status is `R`. Under `T` a file became a link, or a link a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub status: char,
    pub old: TopPath,
    pub new: TopPath,
}

/// The change of `status`, its paths read from `fields`.
fn change(status: &str, fields: &mut impl Iterator<Item = String>) -> Result<Change> {
    let kind = status.trim_start_matches('\n').chars().next();
    let (Some(status), Some(old)) = (kind, fields.next()) else {
        bail!("git --name-status: the status {status:?} names no path");
    };
    let new = match status {
        'R' | 'C' => fields.next().context("git --name-status: half a rename")?,
        _ => old.clone(),
    };
    Ok(Change {
        status,
        old: TopPath(old),
        new: TopPath(new),
    })
}

/// The paths `git diff <args>` reads as changed.
pub fn changes(dir: &Path, args: &[&str]) -> Result<Vec<Change>> {
    let mut fields = fields(dir, args, &["--name-status", "-z"])?.into_iter();
    let mut out = Vec::new();
    while let Some(status) = fields.next() {
        out.push(change(&status, &mut fields)?);
    }
    Ok(out)
}

/// The commits `git log <args>` walks, each with the paths it changed.
pub fn log_changes(dir: &Path, args: &[&str]) -> Result<Vec<(String, Vec<Change>)>> {
    let flags = ["--name-status", "-z", "--format=%x01%H"];
    let mut fields = fields(dir, args, &flags)?.into_iter();
    let mut out: Vec<(String, Vec<Change>)> = Vec::new();
    while let Some(field) = fields.next() {
        match (field.strip_prefix('\u{1}'), out.last_mut()) {
            (Some(commit), _) => out.push((commit.to_string(), Vec::new())),
            (None, Some((_, changes))) => changes.push(change(&field, &mut fields)?),
            (None, None) => bail!("git log: a path before any commit"),
        }
    }
    Ok(out)
}

/// How every patch is printed: no context line, the prefixes `files` reads, and no program or
/// conversion of the person's.
const PATCH: [&str; 7] = [
    "-p",
    "-U0",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// A command that prints the patches of `git <args>`, each file as text: an attribute such as
/// `-diff` hides no line.
pub fn patch_command(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = command(dir);
    cmd.args(flagged(args, &[&PATCH[..], &["--text"]].concat()));
    cmd
}

/// The patches of `git <args>`, each file as text.
pub fn patch(dir: &Path, args: &[&str]) -> Result<String> {
    printed(finished(&mut patch_command(dir, args), args)?, args)
}

/// The patches of a whole history, `git <args>`. Its images printed as text would fill the
/// memory, so git tells a binary file by its content, past every attribute the tree holds. A git
/// before 2.41 still reads those.
pub fn history(dir: &Path, args: &[&str]) -> Result<String> {
    let mut cmd = command(dir);
    let no_attributes = run(dir, &["hash-object", "-t", "tree", "--stdin"])?;
    cmd.env("GIT_ATTR_SOURCE", no_attributes)
        .args(["-c", "core.attributesFile=/dev/null"])
        .args(flagged(args, &PATCH));
    printed(finished(&mut cmd, args)?, args)
}

/// A run of changed lines: the first line and the count of each side, and each removed line `-`,
/// then each added line `+`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk<'a> {
    pub ranges: [(usize, usize); 2],
    pub lines: Vec<&'a str>,
}

/// One file of a patch: its path on each side that holds it, and its hunks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePatch<'a> {
    pub paths: [Option<TopPath>; 2],
    pub hunks: Vec<Hunk<'a>>,
}

impl FilePatch<'_> {
    /// The hunks as git writes them.
    pub fn text(&self) -> String {
        let hunk = |hunk: &Hunk| format!("@@\n{}\n", hunk.lines.join("\n"));
        self.hunks.iter().map(hunk).collect()
    }

    /// Each changed line: its side, 0 the old one, its 1-based number there and its text.
    pub fn lines(&self) -> impl Iterator<Item = (usize, usize, &str)> {
        self.hunks.iter().flat_map(|hunk| {
            let mut next = hunk.ranges.map(|(first, _)| first);
            hunk.lines.iter().map(move |line| {
                let side = usize::from(line.starts_with('+'));
                next[side] += 1;
                (side, next[side] - 1, &line[1..])
            })
        })
    }
}

/// The files of a patch this module printed. A line of a file never reads as a header: git opens
/// each with its sign, and a file's headers all come before its first hunk.
pub fn files(patch: &str) -> Result<Vec<FilePatch<'_>>> {
    let named = |field: &str, prefix: &str| -> Result<Option<TopPath>> {
        // Git closes a name that holds a space with a tab.
        let field = unquoted(field.strip_suffix('\t').unwrap_or(field));
        match field.strip_prefix(prefix) {
            Some(path) => Ok(Some(TopPath::new(path))),
            None if field == "/dev/null" => Ok(None),
            None => bail!("git: a patch names `{field}`, not a path under `{prefix}`"),
        }
    };
    let mut out: Vec<FilePatch> = Vec::new();
    for line in patch.lines() {
        if let Some(names) = line.strip_prefix("diff --git ") {
            // The two names are one but for a rename, which writes each on a line of its own.
            let name = unquoted(names.get(..names.len() / 2).unwrap_or_default());
            let name = name.strip_prefix("a/").map(TopPath::new);
            out.push(FilePatch {
                paths: [name.clone(), name],
                hunks: Vec::new(),
            });
            continue;
        }
        let Some(file) = out.last_mut() else {
            continue;
        };
        if let Some(range) = line.strip_prefix("@@ ") {
            file.hunks.push(Hunk {
                ranges: ranges(range).with_context(|| format!("git: malformed hunk {line:?}"))?,
                lines: Vec::new(),
            });
        } else if let Some(hunk) = file.hunks.last_mut() {
            if line.starts_with(['+', '-']) {
                hunk.lines.push(line);
            }
        } else if let Some(name) = line.strip_prefix("--- ") {
            file.paths[0] = named(name, "a/")?;
        } else if let Some(name) = line.strip_prefix("+++ ") {
            file.paths[1] = named(name, "b/")?;
        } else if let Some(name) = line.strip_prefix("rename from ") {
            file.paths[0] = Some(TopPath(unquoted(name)));
        } else if let Some(name) = line.strip_prefix("rename to ") {
            file.paths[1] = Some(TopPath(unquoted(name)));
        } else if line.starts_with("new file mode") {
            file.paths[0] = None;
        } else if line.starts_with("deleted file mode") {
            file.paths[1] = None;
        }
    }
    Ok(out)
}

/// `-a[,b] +c[,d] @@...` as its two ranges, a missing count reading 1.
fn ranges(range: &str) -> Option<[(usize, usize); 2]> {
    let mut fields = range.split_whitespace();
    let mut side = |sign: char| {
        let field = fields.next()?.strip_prefix(sign)?;
        let (first, count) = field.split_once(',').unwrap_or((field, "1"));
        Some((first.parse().ok()?, count.parse().ok()?))
    };
    Some([side('-')?, side('+')?])
}

/// A name of a patch header as the file system holds it: git writes one that holds a quote, a
/// backslash or a control byte between quotes, those bytes escaped as C escapes them.
fn unquoted(name: &str) -> String {
    let Some(quoted) = name.strip_prefix('"').and_then(|n| n.strip_suffix('"')) else {
        return name.to_string();
    };
    let mut out = Vec::new();
    let mut bytes = quoted.bytes();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        out.push(match bytes.next().unwrap_or(b'\\') {
            b'a' => 7,
            b'b' => 8,
            b't' => b'\t',
            b'n' => b'\n',
            b'v' => 11,
            b'f' => 12,
            b'r' => b'\r',
            high @ b'0'..=b'3' => bytes
                .by_ref()
                .take(2)
                .fold(high - b'0', |sum, digit| sum * 8 + (digit & 7)),
            other => other,
        });
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub struct Object {
    pub id: String,
    pub kind: String,
    pub body: Vec<u8>,
}

impl Object {
    /// The text of a file, none for another kind of object or a file that is not UTF-8.
    pub fn text(self) -> Option<String> {
        String::from_utf8(self.body)
            .ok()
            .filter(|_| self.kind == "blob")
    }

    /// The text of the decision note at `path`. One that is not UTF-8 fails, named: left unread,
    /// it would drop its laws from what the revision published.
    pub fn note(self, path: &Path) -> Result<Option<String>> {
        let (id, blob) = (self.id.clone(), self.kind == "blob");
        let text = self.text();
        if blob && text.is_none() {
            bail!(
                "the note `{}` is not UTF-8 in git object {id}",
                path.display()
            );
        }
        Ok(text)
    }
}

/// One `git cat-file --batch` read object by object.
pub struct Batch {
    top: PathBuf,
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

/// Runs `read` on the one `git cat-file --batch` of the repository at `top` that the whole run
/// shares, so a read per commit of a long history starts no process. `read` starts no other one.
pub fn objects<T>(top: &Path, read: impl FnOnce(&mut Batch) -> Result<T>) -> Result<T> {
    static GITS: Mutex<BTreeMap<PathBuf, Batch>> = Mutex::new(BTreeMap::new());
    let mut gits = GITS.lock().expect("git readers");
    if !gits.contains_key(top) {
        gits.insert(top.to_path_buf(), Batch::start(top)?);
    }
    let git = gits.get_mut(top).expect("started above");
    let out = read(git);
    // A reader that failed half way leaves bytes no other can take apart.
    if out.is_err() {
        gits.remove(top);
    }
    out
}

impl Batch {
    fn start(top: &Path) -> Result<Self> {
        let mut child = command(top)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Ok(Self {
            top: top.to_path_buf(),
            stdin: child.stdin.take().expect("piped stdin"),
            stdout: BufReader::new(child.stdout.take().expect("piped stdout")),
            child,
        })
    }

    /// The file at `path` in the tree `rev`, or what else it holds there.
    pub fn at(&mut self, rev: &str, path: &TopPath) -> Result<Option<Object>> {
        self.read(&format!("{rev}:{}", path.as_str()))
    }

    /// The object `spec` names, or `None` when it names none.
    pub fn read(&mut self, spec: &str) -> Result<Option<Object>> {
        // The batch protocol is one name per line, so a name that spans two is resolved first.
        if spec.contains('\n') {
            return match run(&self.top, &["rev-parse", "--verify", "--quiet", spec]) {
                Ok(id) => self.read(&id),
                Err(_) => Ok(None),
            };
        }
        // git exits at once outside a repository, and the write then fails with a broken pipe
        // before its message is read, so a failed write falls through to read git's stderr.
        let sent = writeln!(self.stdin, "{spec}").and_then(|()| self.stdin.flush());
        let mut header = String::new();
        if sent.is_ok() {
            self.stdout.read_line(&mut header)?;
        }
        let header = header.trim_end_matches('\n');
        if header.is_empty() {
            let mut err = String::new();
            if let Some(stderr) = self.child.stderr.as_mut() {
                stderr.read_to_string(&mut err)?;
            }
            bail!("git cat-file --batch failed: {}", err.trim());
        }
        if header == format!("{spec} missing") || header.ends_with(" submodule") {
            return Ok(None);
        }
        let (id, kind, size) = match header.split(' ').collect::<Vec<_>>()[..] {
            [id, kind, size] => (id, kind, size.parse::<usize>()?),
            _ => bail!("git cat-file --batch: {spec}: {header}"),
        };
        let mut body = vec![0; size + 1];
        self.stdout.read_exact(&mut body)?;
        if body.pop() != Some(b'\n') {
            bail!("git cat-file --batch: {spec} is not terminated");
        }
        Ok(Some(Object {
            id: id.to_string(),
            kind: kind.to_string(),
            body,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(file: &FilePatch) -> [Option<String>; 2] {
        file.paths.clone().map(|path| path.map(|path| path.0))
    }

    #[test]
    fn a_patch_reads_as_its_files_and_hunks() {
        let patch = "diff --git a/src/a.ts b/src/a.ts\nindex 1..2 100644\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -2 +2 @@ fn\n-  return a;\n+  return b;\n@@ -9,0 +10,2 @@\n+--- not a header\n+x\ndiff --git a/old.md b/new.md\nsimilarity index 100%\nrename from old.md\nrename to new.md\ndiff --git a/gone.rs b/gone.rs\ndeleted file mode 100644\n--- a/gone.rs\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-a\n-b\ndiff --git \"a/q\\\"\\001.rs\" \"b/q\\\"\\001.rs\"\nnew file mode 100644\n--- /dev/null\n+++ \"b/q\\\"\\001.rs\"\n@@ -0,0 +1 @@\n+x\n";
        let files = files(patch).unwrap();
        assert_eq!(files.len(), 4, "{files:?}");
        assert_eq!(files[0].hunks.len(), 2);
        assert_eq!(files[0].hunks[0].ranges[0], (2, 1));
        assert_eq!(files[0].hunks[1].ranges[1], (10, 2));
        assert_eq!(files[0].hunks[1].lines, ["+--- not a header", "+x"]);
        let lines: Vec<_> = files[0].lines().collect();
        assert_eq!(
            lines[1..3],
            [(1, 2, "  return b;"), (1, 10, "--- not a header")]
        );
        assert_eq!(
            paths(&files[1]),
            [Some("old.md".into()), Some("new.md".into())]
        );
        assert_eq!(paths(&files[2]), [Some("gone.rs".into()), None]);
        assert_eq!(files[2].text(), "@@\n-a\n-b\n");
        assert_eq!(paths(&files[3]), [None, Some("q\"\u{1}.rs".into())]);
    }

    /// gtp41g8tf.b: git writes one `a/` or `b/` before a path, so a top-level `a/` or `b/`
    /// directory stays in the path.
    #[test]
    fn a_path_under_a_top_level_a_or_b_keeps_its_directory() {
        let patch = "diff --git a/a/f.rs b/a/f.rs\n--- a/a/f.rs\n+++ b/a/f.rs\n@@ -1 +1 @@\n-1\n+2\ndiff --git a/b/f.rs b/b/f.rs\nold mode 100644\nnew mode 100755\n";
        let files = files(patch).unwrap();
        assert_eq!(
            paths(&files[0]),
            [Some("a/f.rs".into()), Some("a/f.rs".into())]
        );
        assert_eq!(
            paths(&files[1]),
            [Some("b/f.rs".into()), Some("b/f.rs".into())]
        );
    }

    #[test]
    fn a_quoted_name_reads_as_the_bytes_it_escapes() {
        assert_eq!(unquoted("plain \\n.rs"), "plain \\n.rs");
        assert_eq!(
            unquoted(r#""a\"b\\c\n\t\001\303\251.rs""#),
            "a\"b\\c\n\t\u{1}\u{e9}.rs"
        );
    }

    #[test]
    fn a_listing_of_changes_reads_every_status_and_name() {
        let dir = tempfile::tempdir().unwrap();
        let top = std::fs::canonicalize(dir.path()).unwrap();
        run(&top, &["init", "-q", "--template="]).unwrap();
        let commit = || {
            run(&top, &["add", "-A"]).unwrap();
            let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
            let args = ["commit", "-q", "--no-gpg-sign", "-m", "c"];
            run(&top, &[&who[..], &args].concat()).unwrap();
        };
        std::fs::write(top.join("old name"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(top.join("gone"), "x\n").unwrap();
        commit();
        std::fs::rename(top.join("old name"), top.join("new")).unwrap();
        std::fs::remove_file(top.join("gone")).unwrap();
        commit();
        let change = |status, old: &str, new: &str| Change {
            status,
            old: TopPath::new(old),
            new: TopPath::new(new),
        };
        let expected = [change('D', "gone", "gone"), change('R', "old name", "new")];
        assert_eq!(
            changes(&top, &["diff", "HEAD~1", "HEAD"]).unwrap(),
            expected
        );
        let log = log_changes(&top, &["log", "-M"]).unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].1, expected);
        assert_eq!(log[1].1.len(), 2);
    }
}
