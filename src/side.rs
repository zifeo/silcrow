//! What a verb reads: the worktree, or one commit. A verb of the revisions class reads commits
//! alone, so no uncommitted edit, untracked file, move or deletion in the worktree reaches its
//! result (g4vqb5q5m, f46qcnawn.g), and every revision it names resolves here, failing in
//! Silcrow's words outside git, before the first commit, in a shallow clone or on a name git
//! does not know.
#![allow(clippy::disallowed_methods)]

use anyhow::{bail, Result};
use std::path::{Path, PathBuf};

use crate::workspace::{ProjectRef, Workspace};

/// The text an earlier step of this run resolved for a worktree file and has not written yet.
static STAGED: std::sync::Mutex<std::collections::BTreeMap<PathBuf, String>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

/// Has every later read of `path` in this run read `text`, as if a step had written it.
pub fn stage(path: PathBuf, text: String) {
    STAGED.lock().expect("the staged texts").insert(path, text);
}

pub fn staged(path: &Path) -> Option<String> {
    STAGED.lock().expect("the staged texts").get(path).cloned()
}

/// Runs `read`, then forgets every text it staged.
pub fn unstaged_after<T>(read: impl FnOnce() -> T) -> T {
    let before = STAGED.lock().expect("the staged texts").clone();
    let out = read();
    *STAGED.lock().expect("the staged texts") = before;
    out
}

/// The text of the worktree file at `path`, as an earlier step of the run left it.
pub fn read_to_string(path: impl AsRef<Path>) -> std::io::Result<String> {
    match staged(path.as_ref()) {
        Some(text) => Ok(text),
        None => std::fs::read_to_string(path),
    }
}

/// The bytes of the worktree file at `path`, as an earlier step of the run left it.
pub fn read(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    match staged(path.as_ref()) {
        Some(text) => Ok(text.into_bytes()),
        None => std::fs::read(path),
    }
}

/// The entries of the worktree directory at `path`.
pub fn read_dir(path: impl AsRef<Path>) -> std::io::Result<std::fs::ReadDir> {
    std::fs::read_dir(path)
}

/// The metadata of the worktree path `path`, links followed.
pub fn metadata(path: impl AsRef<Path>) -> std::io::Result<std::fs::Metadata> {
    std::fs::metadata(path)
}

/// Whether the worktree holds `path`.
pub fn exists(path: impl AsRef<Path>) -> bool {
    path.as_ref().exists()
}

/// Whether the worktree holds a file at `path`.
pub fn is_file(path: impl AsRef<Path>) -> bool {
    path.as_ref().is_file()
}

/// Whether the worktree holds a directory at `path`.
pub fn is_dir(path: impl AsRef<Path>) -> bool {
    path.as_ref().is_dir()
}

/// Whether `root` is in a git worktree.
pub fn in_git(root: &Path) -> bool {
    crate::git::git(root)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|out| out.status.success())
}

/// Whether `HEAD` names a commit: false outside git and on a branch with no commit yet.
pub fn has_commit(root: &Path) -> bool {
    crate::git::git(root)
        .args(["rev-parse", "--verify", "-q", "HEAD"])
        .output()
        .is_ok_and(|out| out.status.success())
}

pub(crate) fn is_shallow(root: &Path) -> bool {
    crate::git::git(root)
        .args(["rev-parse", "--is-shallow-repository"])
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).trim() == "true")
}

/// The history reads fail outside git, and in a shallow clone rather than read a cut history as
/// the whole.
pub fn require_history(root: &Path) -> Result<()> {
    // § f46qcnawn.e@z6fnf
    if !in_git(root) {
        bail!(
            "silcrow reads git history here, and `{}` is in no git repository",
            root.display()
        );
    }
    if is_shallow(root) {
        bail!(
            "this clone is shallow: silcrow reads the history of the repository, for the default branch, the ids removed laws carried, the letters it wrote and the age and counts of each law, and a shallow clone cuts it. Fetch the whole history: `git fetch --unshallow`, or `fetch-depth: 0` for actions/checkout."
        );
    }
    Ok(())
}

/// As `require_history`, and fails on a branch with no commit yet, where no revision is read.
pub fn require_commits(root: &Path) -> Result<()> {
    require_history(root)?;
    if !has_commit(root) {
        bail!("this branch has no commit yet, and silcrow reads its history: commit first");
    }
    Ok(())
}

/// Git's own message in `stderr`, without the `fatal:` or `error:` it opens with.
pub fn git_says(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .map(|line| {
            let line = line.trim();
            ["fatal: ", "error: "]
                .iter()
                .find_map(|prefix| line.strip_prefix(prefix))
                .unwrap_or(line)
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The commit `rev` names.
pub fn commit(root: &Path, rev: &str) -> Result<String> {
    require_commits(root)?;
    let out = crate::git::git(root)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ])
        .output()?;
    if !out.status.success() {
        bail!("`{rev}` names no commit this clone holds");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The tree the worktree of the repository holding `root` commits after `git add -A`: `HEAD`
/// with every tracked edit, deletion and untracked file the ignore rules admit. It is built in a
/// scratch index, so what is staged never shows (g4vqb5q5m.o) and git pairs a moved file
/// whether or not its new path is tracked. Read anew each time: a verb may write in between.
pub fn worktree_tree(root: &Path) -> Result<String> {
    let run = |cmd: &mut std::process::Command, what: &str| -> Result<String> {
        let out = cmd.output()?;
        if !out.status.success() {
            bail!(
                "cannot read the worktree ({what}): {}",
                git_says(&out.stderr)
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let top = PathBuf::from(run(
        crate::git::git(root).args(["rev-parse", "--show-toplevel"]),
        "rev-parse",
    )?);
    let scratch = tempfile::tempdir()?;
    let index = scratch.path().join("index");
    let git = |args: &[&str]| {
        let mut cmd = crate::git::git(&top);
        cmd.env("GIT_INDEX_FILE", &index).args(args);
        cmd
    };
    if has_commit(&top) {
        // The real index lends its stat data alone, so unchanged files are not hashed again.
        let real = run(
            crate::git::git(&top).args([
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "index",
            ]),
            "rev-parse",
        )?;
        let seeded = copy_dated(Path::new(&real), &index).is_ok()
            && git(&["read-tree", "-m", "HEAD"]).output()?.status.success();
        if !seeded {
            run(&mut git(&["read-tree", "HEAD"]), "read-tree")?;
        }
    }
    // § r4dndth75.g@6kfmw
    // Git lists an untracked nested checkout as its directory, and no verb reads behind its
    // `.git`: the tree leaves it out.
    let nested: Vec<String> = run(
        &mut git(&[
            "ls-files",
            "--others",
            "--exclude-standard",
            "--full-name",
            ":/",
        ]),
        "ls-files",
    )?
    .lines()
    .filter(|rel| rel.ends_with('/'))
    .map(|rel| format!(":(exclude,top){rel}"))
    .collect();
    // § end r4dndth75.g
    let mut add = git(&["add", "-A", "--", ":/"]);
    add.args(&nested);
    run(&mut add, "add")?;
    run(&mut git(&["write-tree"]), "write-tree")
}

/// Copies the index at `from` to `to` with its modification time. Git hashes again a file whose
/// mtime is not older than its index file's, an edit within the clock's granularity of the last
/// index write, coarse on Linux: a copy dated now would trust the stat data of such a file and
/// miss a same-size edit.
fn copy_dated(from: &Path, to: &Path) -> std::io::Result<()> {
    let modified = std::fs::metadata(from)?.modified()?;
    std::fs::copy(from, to)?;
    std::fs::File::options()
        .write(true)
        .open(to)?
        .set_modified(modified)
}

/// The workspace as one commit holds it: a linked worktree of the repository, detached at that
/// commit, its index read from it and its files written from its blobs as committed. Its
/// blocks, notes, code and nested projects are what the commit holds, whatever the worktree
/// holds now, and git reads it as a checkout of that commit.
pub struct Tree {
    pub ws: Workspace,
    repo: PathBuf,
    dir: tempfile::TempDir,
}

impl Tree {
    pub fn at(root: &Path, rev: &str) -> Result<Tree> {
        let commit = commit(root, rev)?;
        let dir = tempfile::tempdir()?;
        let added = crate::git::git(root)
            .args(["-c", "core.hooksPath=/dev/null", "worktree", "add"])
            .args(["--no-checkout", "--detach"])
            .arg(dir.path())
            .arg(&commit)
            .output()?;
        if !added.status.success() {
            bail!(
                "cannot read `{rev}` as a checkout: {}",
                git_says(&added.stderr)
            );
        }
        let mut tree = Tree {
            ws: Workspace {
                root: dir.path().to_path_buf(),
                projects: Vec::new(),
            },
            repo: root.to_path_buf(),
            dir,
        };
        let read = crate::git::git(tree.dir.path())
            .args(["read-tree", &commit])
            .output()?;
        if !read.status.success() {
            bail!(
                "cannot read `{rev}` as a checkout: {}",
                git_says(&read.stderr)
            );
        }
        crate::published::write_tree(root, &commit, tree.dir.path())?;
        tree.ws = Workspace::at(tree.dir.path().to_path_buf())?;
        Ok(tree)
    }

    /// The project the commit holds at `dir`, a directory of the worktree, by its path there.
    pub fn here(&self, dir: &Path) -> Option<&ProjectRef> {
        let rel = dir.strip_prefix(&self.repo).ok()?;
        self.ws.enclosing(&self.ws.root.join(rel))
    }

    /// The project the commit `rev` checked out here holds for a run at `dir`, whose worktree
    /// project is `near`: the one it holds at `dir`, or, when the history of `HEAD` moved
    /// `near`, the one it holds where `near` was, whichever is innermost. It fails when the
    /// commit holds `near` nowhere, rather than read an enclosing project in its place.
    pub fn holding(
        &self,
        near: Option<&ProjectRef>,
        dir: &Path,
        rev: &str,
    ) -> Result<Option<&ProjectRef>> {
        let moved = match near {
            Some(project) => crate::published::dir_at(&project.dir, rev)?
                .and_then(|was| {
                    was.strip_prefix(&self.repo)
                        .ok()
                        .map(|rel| self.ws.root.join(rel))
                })
                .and_then(|was| self.ws.projects.iter().find(|p| p.dir == was)),
            None => None,
        };
        let held = [moved, self.here(dir)]
            .into_iter()
            .flatten()
            .max_by_key(|p| p.dir.components().count());
        let depth = |p: &ProjectRef, root: &Path| {
            p.dir
                .strip_prefix(root)
                .map_or(0, |rel| rel.components().count())
        };
        if let Some(near) = near {
            let shallower =
                held.is_none_or(|held| depth(held, &self.ws.root) < depth(near, &self.repo));
            if shallower {
                bail!(
                    "`{rev}` does not hold the project `{}` where this run stands, under its path or under one the history of `HEAD` moved it from, so nothing of it is there to read. Name a revision that holds it.",
                    near.key
                );
            }
        }
        Ok(held)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        // The repository keeps no trace of the checkout: its admin directory goes with it.
        let _ = crate::git::git(&self.repo)
            .args(["worktree", "remove", "--force"])
            .arg(self.dir.path())
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_says_drops_the_prefixes_and_blank_lines_of_each_line() {
        let stderr = b"fatal: bad revision 'x'\n\nerror: pathspec\n  hint: use --\n";
        assert_eq!(git_says(stderr), "bad revision 'x' pathspec hint: use --");
        assert_eq!(git_says(b""), "");
    }

    #[test]
    fn the_worktree_tree_holds_a_same_size_edit_dated_as_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let git = |args: &[&str]| {
            let out = crate::git::git(root)
                .args(args)
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@t")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@t")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let date = |path: &Path, at: std::time::SystemTime| {
            let file = std::fs::File::options().write(true).open(path).unwrap();
            file.set_modified(at).unwrap();
        };
        git(&["init", "-q", "-b", "main", "--template="]);
        // A coarse clock, as on Linux: the edit and both index writes fall in one tick, so the
        // stat data of the edited file reads as the index holds it.
        git(&["config", "core.trustctime", "false"]);
        let file = root.join("a.txt");
        std::fs::write(&file, "30\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "--no-verify", "-m", "init"]);
        let tick = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::fs::write(&file, "60\n").unwrap();
        date(&file, tick);
        date(&root.join(".git/index"), tick);
        assert_ne!(
            worktree_tree(root).unwrap(),
            git(&["rev-parse", "HEAD^{tree}"])
        );
    }

    #[test]
    fn the_probes_tell_a_directory_from_a_file_and_from_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        std::fs::write(&file, "x").unwrap();
        assert!(is_dir(dir.path()) && !is_file(dir.path()));
        assert!(is_file(&file) && !is_dir(&file));
        let none = dir.path().join("none");
        assert!(!exists(&none) && !is_dir(&none) && !is_file(&none));
    }
}
