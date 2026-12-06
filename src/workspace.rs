use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use crate::model::Scan;
use crate::parse;
use crate::walk;

static PROJECTPATH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!("^{}$", crate::marker::PROJECTPATH)).expect("project path regex")
});

/// The git toplevel and every project at or below it.
pub struct Workspace {
    pub root: PathBuf,
    pub projects: Vec<ProjectRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRef {
    /// The project directory relative to the workspace root, `/`-separated; `.` for the root.
    pub key: String,
    pub dir: PathBuf,
    /// Behind a nested `.git`: read for resolution, never checked or written.
    pub external: bool,
}

/// The notes of every project but one, scanned for the laws they declare.
pub struct LawScans {
    pub own: String,
    pub scans: BTreeMap<String, Scan>,
}

impl LawScans {
    /// These scans without the drafts of every other project: only a marker of its own project
    /// implements a draft, so a marker of this one never pins it.
    pub fn without_drafts(&self) -> LawScans {
        // § tavfa9ps9.e@j2wv4
        let mut scans = self.scans.clone();
        for (_, scan) in scans.iter_mut().filter(|(key, _)| **key != self.own) {
            scan.laws.retain(|law| !law.draft);
            for law in &mut scan.laws {
                law.clauses.retain(|clause| !clause.draft);
            }
        }
        LawScans {
            own: self.own.clone(),
            scans,
        }
    }
}

/// The id git names a blob of `bytes` by in a repository whose objects are named by SHA-1.
pub fn blob_id(bytes: &[u8]) -> String {
    let mut sha = sha1_smol::Sha1::new();
    sha.update(format!("blob {}\0", bytes.len()).as_bytes());
    sha.update(bytes);
    sha.digest().to_string()
}

/// The workspace root above `start`: the git toplevel, or `start` outside git.
pub fn root_of(start: &Path) -> PathBuf {
    start
        .ancestors()
        .find(|dir| crate::side::exists(dir.join(".git")))
        .unwrap_or(start)
        .to_path_buf()
}

impl Workspace {
    pub fn discover(start: &Path) -> Result<Self> {
        // § r4dndth75.a@m0yc5
        Self::at(root_of(start))
    }

    /// The workspace whose root is `root`, whether or not git holds it.
    pub fn at(root: PathBuf) -> Result<Self> {
        let mut projects = Vec::new();
        let listed = walk::listed_dirs(&root)?;
        collect_projects(&root, &root, false, listed.as_ref(), false, &mut projects)?;
        projects.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(Self { root, projects })
    }

    pub fn get(&self, key: &str) -> Option<&ProjectRef> {
        self.projects.iter().find(|project| project.key == key)
    }

    /// The nearest project at or above `dir`, never above the workspace root.
    pub fn enclosing(&self, dir: &Path) -> Option<&ProjectRef> {
        dir.ancestors()
            .take_while(|d| d.starts_with(&self.root))
            .find_map(|d| self.projects.iter().find(|project| project.dir == d))
    }

    /// The project a verb acts on from `dir`.
    pub fn require(&self, dir: &Path) -> Result<&ProjectRef> {
        // § egfcsmhyg.e@bfdn4
        let Some(project) = self.enclosing(dir) else {
            bail!(
                "{} is in no Silcrow project. Projects: {}. Run from a project, or pass `--all` where the verb takes it.",
                dir.display(),
                self.list()
            );
        };
        if project.external {
            bail!(
                "project `{}` is behind a nested `.git`: it is read for resolution, never checked or written",
                project.key
            );
        }
        Ok(project)
    }

    /// Every project a verb may check or write.
    pub fn local(&self) -> Vec<&ProjectRef> {
        // § r4dndth75.d@qs4p6
        self.projects
            .iter()
            .filter(|project| !project.external)
            .collect()
    }

    /// `HEAD` is the default branch of the workspace.
    pub fn on_default_branch(&self) -> Result<bool> {
        let dirs: Vec<&Path> = self.local().iter().map(|p| p.dir.as_path()).collect();
        crate::published::on_default_branch(&self.root, &dirs)
    }

    /// Refuses `verb` on the default branch unless the person asked for it there.
    pub fn require_branch(&self, verb: &str, on_default_branch: bool) -> Result<()> {
        if !on_default_branch && self.on_default_branch()? {
            anyhow::bail!(
                "`{verb}` writes on a branch, where its change is reviewed before the merge. To run it on the default branch, pass `--on-default-branch`."
            );
        }
        Ok(())
    }

    /// The newest commit of the first-parent history of the default branch that `base` holds.
    pub fn held_point(&self, base: &str) -> Result<String> {
        let dirs: Vec<&Path> = self.local().iter().map(|p| p.dir.as_path()).collect();
        crate::published::held_point(&self.root, &dirs, base)
    }

    /// The ids of `ids` that a removed law of the project at `dir` carried.
    pub fn frozen(&self, dir: &Path, ids: &BTreeSet<String>) -> Result<BTreeSet<String>> {
        let dirs: Vec<&Path> = self.local().iter().map(|p| p.dir.as_path()).collect();
        crate::published::frozen(&self.root, &dirs, dir, ids)
    }

    /// Every letter the first-parent history of the default branch wrote for a law of the
    /// project at `dir`, by each id and alias anchor its head carried.
    pub fn held_letters(&self, dir: &Path) -> Result<BTreeMap<String, BTreeSet<String>>> {
        let dirs: Vec<&Path> = self.local().iter().map(|p| p.dir.as_path()).collect();
        let tip = crate::published::tip(&self.root, &dirs)?;
        crate::published::held_letters(dir, &tip)
    }

    pub fn list(&self) -> String {
        if self.projects.is_empty() {
            return "none".to_string();
        }
        self.projects
            .iter()
            .map(|project| format!("`{}`", project.key))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn law_scans(&self, own: &str) -> Result<LawScans> {
        self.law_scans_of(own, |_| true)
    }

    /// The scans `law_scans` reads, of the projects `read` keeps alone: every other project
    /// keeps its key with an empty scan, so its notes are never read.
    pub fn law_scans_of(&self, own: &str, read: impl Fn(&str) -> bool) -> Result<LawScans> {
        let mut scans = BTreeMap::new();
        for project in self.projects.iter().filter(|project| project.key != own) {
            let scan = match read(&project.key) {
                true => scan_laws(&project.dir)?,
                false => Scan::default(),
            };
            scans.insert(project.key.clone(), scan);
        }
        Ok(LawScans {
            own: own.to_string(),
            scans,
        })
    }
}

/// A path relative to the workspace root, from one relative to a project.
pub fn in_workspace(key: &str, rel: &Path) -> PathBuf {
    if key == "." {
        rel.to_path_buf()
    } else {
        Path::new(key).join(rel)
    }
}

fn scan_laws(dir: &Path) -> Result<Scan> {
    let mut notes = Vec::new();
    for path in walk::decision_files(dir)? {
        let text = crate::side::read_to_string(&path)
            .with_context(|| format!("read {}", path.display()))?;
        notes.push((PathBuf::from(parse::display_path(&path, dir)), text));
    }
    Ok(parse::scan_notes(&notes))
}

/// Every project at or below `dir`. In git, `listed` holds each directory that holds a file git
/// tracks or does not ignore. Below a directory it lacks, `ignored`, only a nested checkout
/// holds a project.
fn collect_projects(
    root: &Path,
    dir: &Path,
    external: bool,
    listed: Option<&std::collections::HashSet<PathBuf>>,
    ignored: bool,
    out: &mut Vec<ProjectRef>,
) -> Result<()> {
    if !ignored && walk::is_project(dir) {
        out.push(ProjectRef {
            key: project_key(root, dir)?,
            dir: dir.to_path_buf(),
            external,
        });
    }
    for entry in crate::side::read_dir(dir)? {
        // § r4dndth75.g@f81c6
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        if walk::skips_dir(&path)? {
            continue;
        }
        let nested_repo = crate::side::exists(path.join(".git"));
        if nested_repo && !PROJECTPATH_RE.is_match(&relative_key(root, &path)?) {
            continue;
        }
        // A nested repository lists its own files: git lists it from here as one entry.
        if nested_repo {
            collect_projects(root, &path, true, None, false, out)?;
            continue;
        }
        // § r4dndth75.c@edn3d
        let unlisted = ignored || listed.is_some_and(|listed| !listed.contains(&path));
        // § end r4dndth75.c
        collect_projects(root, &path, external, listed, unlisted, out)?;
    }
    Ok(())
}

fn project_key(root: &Path, dir: &Path) -> Result<String> {
    // § as48vtffh.a@eb5rm
    let key = relative_key(root, dir)?;
    if !PROJECTPATH_RE.is_match(&key) {
        bail!(
            "project `{key}` has a path a qualified reference cannot name: segments are `[A-Za-z0-9_-][A-Za-z0-9._-]*`"
        );
    }
    Ok(key)
}

/// The `/`-separated path of `dir` from the workspace root, `.` for the root.
fn relative_key(root: &Path, dir: &Path) -> Result<String> {
    let rel = dir.strip_prefix(root).unwrap_or(dir);
    let mut parts = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            _ => bail!("project {} is not below the workspace root", dir.display()),
        }
    }
    Ok(if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: &str = "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n";

    #[test]
    fn projects_are_keyed_by_path_and_external_behind_a_nested_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join("AGENTS.md"), BLOCK).unwrap();
        std::fs::create_dir_all(root.join("packages/billing/async")).unwrap();
        std::fs::write(root.join("packages/billing/AGENTS.md"), BLOCK).unwrap();
        std::fs::write(root.join("packages/billing/async/AGENTS.md"), BLOCK).unwrap();
        std::fs::create_dir_all(root.join("vendor/lib/.git")).unwrap();
        std::fs::write(root.join("vendor/lib/AGENTS.md"), BLOCK).unwrap();
        let ws = Workspace::discover(&root.join("packages/billing/async")).unwrap();
        assert_eq!(ws.root, root);
        let keys: Vec<_> = ws
            .projects
            .iter()
            .map(|h| (h.key.as_str(), h.external))
            .collect();
        assert_eq!(
            keys,
            vec![
                (".", false),
                ("packages/billing", false),
                ("packages/billing/async", false),
                ("vendor/lib", true),
            ]
        );
        let near = ws.enclosing(&root.join("packages/billing/src")).unwrap();
        assert_eq!(near.key, "packages/billing");
        assert!(ws.require(&root.join("vendor/lib")).is_err());
    }

    #[test]
    fn a_dir_in_no_project_lists_the_projects() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("a/AGENTS.md"), BLOCK).unwrap();
        let ws = Workspace::discover(root).unwrap();
        let err = ws.require(root).unwrap_err().to_string();
        assert!(err.contains("`a`"), "{err}");
    }
}
