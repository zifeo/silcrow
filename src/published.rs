use anyhow::{bail, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::git::{changes, log_changes, objects, ok, run as git, Batch, Change, Object, TopPath};
use crate::hash;
use crate::model::Law;
use crate::parse;
use crate::walk;

/// What the notes declared at a base commit: the published state `squash`, `accept` and
/// `fix --remint` read.
pub struct Published {
    laws: Vec<Law>,
}

/// The branch every project in `projects` names in the `default-branch` attribute of its
/// `AGENTS.md` block. One workspace publishes to one branch, so they must agree.
pub fn branch(projects: &[&Path]) -> Result<String> {
    // § f46qcnawn.f@njr6w
    let mut named: Vec<(PathBuf, String)> = Vec::new();
    for dir in projects {
        let path = dir.join("AGENTS.md");
        let text = crate::side::read_to_string(&path).unwrap_or_default();
        let Some(branch) = crate::policy::attr_or_default(&text, "default-branch") else {
            bail!(
                "{}: no Silcrow block. Run `silcrow install --write` to write it.",
                path.display()
            );
        };
        named.push((path, branch));
    }
    let Some((_, first)) = named.first() else {
        bail!("no project names a `default-branch`. Run `silcrow install --write`.");
    };
    if named.iter().any(|(_, branch)| branch != first) {
        let list: Vec<String> = named
            .iter()
            .map(|(path, branch)| format!("{} names `{branch}`", path.display()))
            .collect();
        bail!(
            "the projects of one workspace name different default branches: {}",
            list.join(", ")
        );
    }
    Ok(first.clone())
}

/// The branch `install` writes into `default-branch`: the remote default branch, else the current
/// branch.
pub fn default_branch(root: &Path) -> Result<String> {
    if let Ok(remote) = git(
        root,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    ) {
        if let Some(branch) = remote.strip_prefix("origin/") {
            return Ok(branch.to_string());
        }
    }
    match git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]) {
        Ok(branch) => Ok(branch),
        Err(_) => bail!(
            "cannot name the default branch: `origin/HEAD` is not set and `HEAD` is detached. Run `git remote set-head origin --auto` or check out the default branch, then `silcrow install --write`."
        ),
    }
}

/// The fork point of `HEAD` with the default branch the blocks of `projects` name, read locally
/// or as `origin/<branch>`.
pub fn fork_point(root: &Path, projects: &[&Path]) -> Result<String> {
    let published = held_branch(root, projects)?.name;
    let target = branch_ref(root, &published)?;
    git(root, &["merge-base", &target, "HEAD"])
}

/// A merge target a forge names in its own variable.
#[derive(Debug, PartialEq, Eq)]
pub enum MergeTarget {
    /// A branch, read as `origin/<name>`.
    Branch { var: &'static str, name: String },
    /// A commit that is already the merge-base.
    Commit { var: &'static str, sha: String },
}

/// The variables that name a merge target by its branch, after `GITHUB_BASE_REF` and the
/// merge-base GitLab names, in the order they are read.
const TARGET_BRANCHES: [&str; 6] = [
    "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
    "BITBUCKET_PR_DESTINATION_BRANCH",
    "SYSTEM_PULLREQUEST_TARGETBRANCH",
    "CHANGE_TARGET",
    "BUILDKITE_PULL_REQUEST_BASE_BRANCH",
    "CI_COMMIT_TARGET_BRANCH",
];

/// The merge target a forge names through `env`, an empty variable read as absent.
pub fn merge_target(env: impl Fn(&str) -> Option<String>) -> Option<MergeTarget> {
    // § j44p1s9z8.h@zzxaj
    let read = |var: &str| {
        env(var)
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let branch = |var: &'static str, name: String| MergeTarget::Branch {
        var,
        name: name
            .strip_prefix("refs/heads/")
            .map(str::to_string)
            .unwrap_or(name),
    };
    if let Some(name) = read("GITHUB_BASE_REF") {
        return Some(branch("GITHUB_BASE_REF", name));
    }
    let var = "CI_MERGE_REQUEST_DIFF_BASE_SHA";
    if let Some(sha) = read(var) {
        return Some(MergeTarget::Commit { var, sha });
    }
    TARGET_BRANCHES
        .into_iter()
        .find_map(|var| read(var).map(|name| branch(var, name)))
}

/// The merge-base of `HEAD` and `target` in the clone at `root`, which fails and names the
/// fetch when the clone does not hold the target or the history that joins it to `HEAD`.
pub fn merge_point(root: &Path, target: &MergeTarget) -> Result<String> {
    // § j44p1s9z8.j@m4sxm
    match target {
        MergeTarget::Commit { var, sha } => {
            git(root, &["rev-parse", "--verify", "--quiet", &format!("{sha}^{{commit}}")])
                .map_err(|_| {
                    anyhow::anyhow!(
                        "`{var}` names the merge-base {sha}, and this clone does not hold it. Fetch it, `git fetch origin {sha}`, then run `silcrow check` again."
                    )
                })
        }
        MergeTarget::Branch { var, name } => {
            let remote = format!("origin/{name}");
            let held = format!("refs/remotes/{remote}");
            if !ok(root, &["rev-parse", "--verify", "--quiet", &held]) {
                bail!(
                    "`{var}` names the merge target `{name}`, and this clone does not hold `{remote}`. Fetch it, `git fetch origin {name}`, or the whole history, `fetch-depth: 0` for actions/checkout, then run `silcrow check` again."
                );
            }
            git(root, &["merge-base", &remote, "HEAD"]).map_err(|_| {
                anyhow::anyhow!(
                    "`{remote}` and `HEAD` share no commit this clone holds, since it is shallow. Fetch the history, `git fetch --unshallow origin {name}`, or `fetch-depth: 0` for actions/checkout, then run `silcrow check` again."
                )
            })
        }
    }
}

/// The branch every comparison is held to, and the value of `default-branch` it was read past.
pub struct Held {
    pub name: String,
    /// When the tree names another branch: that value, and where it was written, a commit or
    /// the worktree, while `name` was published and does not hold that change.
    pub rewritten: Option<(String, String)>,
}

/// `HEAD` is the branch the projects publish to, with a commit on it, or a detached `HEAD` at
/// that branch's tip.
pub fn on_default_branch(root: &Path, projects: &[&Path]) -> Result<bool> {
    if !crate::side::has_commit(root) {
        return Ok(false);
    }
    let published = held_branch(root, projects)?.name;
    match git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]) {
        Ok(name) => Ok(name == published),
        // A detached `HEAD` at the tip writes what a commit there would publish.
        Err(_) => {
            let tip = branch_ref(root, &published)?;
            Ok(git(root, &["rev-parse", "HEAD"])? == git(root, &["rev-parse", &tip])?)
        }
    }
}

// § one f46qcnawn.d@nsftq, qmvyyezgg.e@f057t
/// The default branch as the published side holds it. The tree names a branch in
/// `default-branch`, and the first-parent history of `HEAD` and the worktree may each have changed
/// that value. A change is landed when the branch named before it holds it at its tip. The oldest
/// change that has not landed was made away from the branch it is judged by, so that branch
/// stays the default one: a change of `default-branch` never chooses the comparison it is held
/// to.
pub fn held_branch(root: &Path, projects: &[&Path]) -> Result<Held> {
    let named = branch(projects)?;
    crate::side::require_history(root)?;
    let head = git(root, &["rev-parse", "--verify", "-q", "HEAD"]).ok();
    let mut held: Option<(String, String)> = None;
    for dir in projects {
        let Some((before, at)) = unlanded(dir, head.as_deref())? else {
            continue;
        };
        if let Some((other, _)) = held.as_ref().filter(|(other, _)| *other != before) {
            bail!(
                "the projects of one workspace were published to different branches before `default-branch` changed: `{other}` and `{before}`"
            );
        }
        held = Some((before, at));
    }
    Ok(match held {
        Some((name, at)) => Held {
            name,
            rewritten: Some((named, at)),
        },
        None => Held {
            name: named,
            rewritten: None,
        },
    })
}

/// The oldest change of `default-branch` in the block of the project at `dir`, by the worktree or
/// by a commit of the first-parent history of `HEAD`, that has not landed: the value before it
/// and where it was made. `head` is the commit `HEAD` names.
fn unlanded(dir: &Path, head: Option<&str>) -> Result<Option<(String, String)>> {
    let now = crate::side::read_to_string(dir.join("AGENTS.md"))
        .ok()
        .and_then(|text| crate::policy::attr_or_default(&text, "default-branch"));
    // § faq86xmas.j@57cf9
    let kept = head.and_then(|head| {
        crate::cache::memo(dir, head, &"default-branch history", || {
            branch_history(dir).ok()
        })
    });
    let (at_head, commits) = match (head, kept) {
        (None, _) => (None, Vec::new()),
        (Some(_), Some(history)) => history,
        (Some(_), None) => branch_history(dir)?,
    };
    // § end faq86xmas.j
    let mut changes = vec![(None, at_head, now)];
    for (commit, before, after) in commits {
        changes.push((Some(commit), before, after));
    }
    let mut found = None;
    for (commit, before, after) in changes {
        let Some(before) = before.filter(|before| Some(before) != after.as_ref()) else {
            continue;
        };
        let landed = match (commit.as_deref(), find_branch_ref(dir, &before)?) {
            (Some(commit), Some(target)) => {
                ok(dir, &["merge-base", "--is-ancestor", commit, &target])
            }
            _ => false,
        };
        if !landed {
            let at = commit.map_or("the worktree".to_string(), |c| short(&c).to_string());
            found = Some((before, at));
        }
    }
    Ok(found)
}

/// The value of `default-branch` in the block of the project at `dir` at `HEAD`, and each commit
/// of the first-parent history of `HEAD` that changed that `AGENTS.md`, wherever it held the
/// project, with the value before it and after it.
fn branch_history(dir: &Path) -> Result<BranchHistory> {
    let at = locate(dir, "HEAD")?;
    let Some(agents) = at.path(Path::new("AGENTS.md")) else {
        return Ok((None, Vec::new()));
    };
    let commits = agents_changes(&at.top, "HEAD", &agents, &FIRST_PARENT)?;
    objects(&at.top, |git| {
        let mut value_at = |rev: &str, path: &TopPath| -> Result<Option<String>> {
            Ok(git.at(rev, path)?.and_then(Object::text).and_then(|text| {
                crate::policy::attr_or_default(&crate::scheme::at_commit(&text), "default-branch")
            }))
        };
        let at_head = value_at("HEAD", &agents)?;
        let mut out = Vec::new();
        for (commit, change) in commits {
            let after = value_at(&commit, &change.new)?;
            let before = match change.status {
                'A' | 'C' => None,
                _ => value_at(&format!("{commit}^1"), &change.old)?,
            };
            out.push((commit, before, after));
        }
        Ok((at_head, out))
    })
}

/// Each commit `git log <walk>` finds that changed the `AGENTS.md` at `path` of `rev`, newest
/// first, with the path it held on each side, through its renames only: a copy, as of the root
/// `AGENTS.md` into a new project, starts a file of its own.
fn agents_changes(
    top: &Path,
    rev: &str,
    path: &TopPath,
    walk: &[&str],
) -> Result<Vec<(String, Change)>> {
    let args = [&["log", "--follow"], walk, &[rev, "--", path.as_str()]].concat();
    let mut copied = false;
    Ok(log_changes(top, &args)?
        .into_iter()
        .filter_map(|(commit, changes)| Some((commit, changes.into_iter().next()?)))
        .take_while(|(_, change)| !std::mem::replace(&mut copied, change.status == 'C'))
        .collect())
}

/// The walk of the commits a branch held as its own, a merge read against its first parent.
const FIRST_PARENT: [&str; 2] = ["--first-parent", "--diff-merges=first-parent"];

type BranchHistory = (
    Option<String>,
    Vec<(String, Option<String>, Option<String>)>,
);

/// The current branch when it is not shared: neither the default branch the blocks of
/// `projects` name, nor the name of a remote-tracking ref of any remote.
pub fn unshared(root: &Path, projects: &[&Path]) -> Result<Option<String>> {
    // § pga7yfvm9.e@s538f
    let Ok(current) = git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]) else {
        return Ok(None);
    };
    // § pga7yfvm9.f@q5kp6
    let remotes = git(
        root,
        &["for-each-ref", "--format=%(refname)", "refs/remotes"],
    )?;
    let tracked = remotes.lines().any(|name| {
        name.strip_prefix("refs/remotes/")
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(_, branch)| branch == current)
    });
    // § end pga7yfvm9.f
    // The held default branch is read from history, which a shallow clone cuts, and it is needed
    // only for a branch that is not tracked and that the worktree or `HEAD` names: a change made
    // in the history of the current branch away from it has landed there.
    if tracked {
        return Ok(None);
    }
    let named = branch(projects)?;
    let at_head = |dir: &&Path| {
        agents_at(dir, "HEAD").ok().flatten().and_then(|text| {
            crate::policy::attr_or_default(&crate::scheme::at_commit(&text), "default-branch")
        })
    };
    if current != named
        && projects
            .iter()
            .all(|dir| at_head(dir) != Some(current.clone()))
    {
        return Ok(Some(current));
    }
    let default = held_branch(root, projects)?.name;
    Ok((current != default).then_some(current))
}

fn branch_ref(root: &Path, published: &str) -> Result<String> {
    match find_branch_ref(root, published)? {
        Some(target) => Ok(target),
        None => bail!(
            "the default branch `{published}` is neither a local branch nor `origin/{published}`: fetch it, `git fetch origin {published}`. Only `silcrow diff <ref>` compares with a tree you name without it"
        ),
    }
}

/// The branch `name` as a ref, `None` when neither the local branch nor `origin/<name>`
/// exists. When both do, the one that holds the other, so a local branch behind its remote
/// never hides what was published since. Two that diverged fail.
fn find_branch_ref(root: &Path, name: &str) -> Result<Option<String>> {
    // § f46qcnawn.c@p0qkn
    let local = format!("refs/heads/{name}");
    let remote = format!("refs/remotes/origin/{name}");
    let exists = |r: &str| ok(root, &["rev-parse", "--verify", "--quiet", r]);
    let holds = |a: &str, b: &str| ok(root, &["merge-base", "--is-ancestor", b, a]);
    Ok(match (exists(&local), exists(&remote)) {
        (true, true) if holds(&local, &remote) => Some(local),
        (true, true) if holds(&remote, &local) => Some(remote),
        (true, true) => bail!(
            "the default branch `{name}` and `origin/{name}` have diverged, and neither holds the other: pull or push `{name}` so one holds the other. Only `silcrow diff <ref>` compares with a tree you name until then"
        ),
        (true, false) => Some(local),
        (false, true) => Some(remote),
        (false, false) => None,
    })
}

// § one cmx8g7zp2.b@wbrwr, n78k6apjw.f@gbv79, n78k6apjw.g@67cj6, n78k6apjw.h@131r2
/// The ids of `ids` that a removed law carried: the first-parent history of the default
/// branch held them in the decision notes of the project at `dir`, and neither its tip nor
/// `HEAD` declares them as a law's id or alias anchor, or the fork point of `HEAD` with that
/// branch declares them and `HEAD` does not. A law `HEAD` still declares is the
/// branch's to merge, not a law minted again. Outside git, or before the first commit, there is
/// no published history and nothing was removed from it.
pub fn frozen(
    root: &Path,
    projects: &[&Path],
    dir: &Path,
    ids: &BTreeSet<String>,
) -> Result<BTreeSet<String>> {
    if ids.is_empty() {
        return Ok(BTreeSet::new());
    }
    if !crate::side::has_commit(root) {
        return Ok(BTreeSet::new());
    }
    let head = declared_at(dir, "HEAD")?;
    let ids: BTreeSet<String> = ids.difference(&head).cloned().collect();
    if ids.is_empty() {
        return Ok(ids);
    }
    let tip = branch_ref(root, &held_branch(root, projects)?.name)?;
    let mut out = removed_at(dir, &tip, &ids)?;
    // The fork point declares a law the branch took out, as `compress` does, and the tip still
    // holds it until the merge.
    let fork = git(root, &["merge-base", &tip, "HEAD"])?;
    out.extend(declared_at(dir, &fork)?.intersection(&ids).cloned());
    Ok(out)
}

/// The ids of `ids` that the first-parent history of `tip` held in the decision notes of the
/// project at `dir`, wherever its `notes` list put them then, and that `tip` declares as no
/// law's id or alias anchor.
pub fn removed_at(dir: &Path, tip: &str, ids: &BTreeSet<String>) -> Result<BTreeSet<String>> {
    // § n78k6apjw.g@4cc6a
    crate::side::require_history(dir)?;
    let declared = declared_at(dir, tip)?;
    let ids: Vec<&String> = ids.iter().filter(|id| !declared.contains(*id)).collect();
    if ids.is_empty() {
        return Ok(BTreeSet::new());
    }
    let history = NoteHistory::of(dir, tip)?;
    let mut out = BTreeSet::new();
    for id in ids {
        // The pickaxe only names the commits that wrote or took an occurrence of the id: a
        // cite, a mention or a fenced example counts there, so each such note is parsed at the
        // commit and at its first parent for a head or an alias anchor that carries it.
        let written = history.written(tip, &[&format!("-S{id}")])?;
        let carried = objects(&history.top, |git| {
            for (commit, path) in &written {
                for rev in [commit.clone(), format!("{commit}^1")] {
                    let Some(text) = git.at(&rev, path)?.and_then(Object::text) else {
                        continue;
                    };
                    if parse::scan_text(Path::new(path.as_str()), &text)
                        .laws
                        .iter()
                        .any(|law| &law.id == id || law.aliases.contains(id))
                    {
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        })?;
        if carried {
            out.insert(id.clone());
        }
    }
    Ok(out)
}

/// The decision notes of a project over a history, wherever its lists put them then.
struct NoteHistory {
    top: PathBuf,
    lists: Vec<(PathBuf, walk::Notes)>,
    /// The nested projects the tip holds, from the repository root.
    nested: Vec<PathBuf>,
}

impl NoteHistory {
    fn of(dir: &Path, tip: &str) -> Result<Self> {
        // § cmx8g7zp2.c@qw8zh
        let top = crate::workspace::root_of(dir);
        let own = dir.strip_prefix(&top).unwrap_or(Path::new(""));
        let nested = projects_at(dir, tip)?;
        Ok(Self {
            lists: note_lists(dir, tip)?,
            nested: nested.into_iter().map(|dir| own.join(dir)).collect(),
            top,
        })
    }

    /// Each version of a note the first-parent history of `tip` wrote or deleted, newest first:
    /// the commit and the path, of those `filter` keeps.
    fn written(&self, tip: &str, filter: &[&str]) -> Result<Vec<(String, TopPath)>> {
        let dirs: BTreeSet<String> = self
            .lists
            .iter()
            .flat_map(|(project, notes)| notes.roots().into_iter().map(|root| project.join(root)))
            .map(|path| match path.to_string_lossy() {
                path if path.is_empty() => ".".to_string(),
                path => path.into_owned(),
            })
            .collect();
        let mut args = [
            &["log", "--no-renames"],
            &FIRST_PARENT[..],
            filter,
            &[tip, "--"],
        ]
        .concat();
        args.extend(dirs.iter().map(String::as_str));
        Ok(log_changes(&self.top, &args)?
            .into_iter()
            .flat_map(|(commit, changes)| {
                let paths = changes.into_iter().map(|change| change.new);
                paths.map(move |path| (commit.clone(), path))
            })
            .filter(|(_, path)| held_by(&self.lists, &self.nested, Path::new(path.as_str())))
            .collect())
    }
}

/// Whether `rel`, from the repository root, is a note one of `lists` matches, outside every
/// project `nested` names below it.
fn held_by(lists: &[(PathBuf, walk::Notes)], nested: &[PathBuf], rel: &Path) -> bool {
    lists.iter().any(|(project, notes)| {
        rel.strip_prefix(project)
            .is_ok_and(|inner| notes.holds(inner))
            && !nested.iter().any(|other| {
                other != project && other.starts_with(project) && rel.starts_with(other)
            })
    })
}

/// Every id and alias anchor the decision notes of the project at `dir` declare at `rev`.
pub(crate) fn declared_at(dir: &Path, rev: &str) -> Result<BTreeSet<String>> {
    Ok(at(dir, rev)?
        .laws
        .iter()
        .flat_map(|law| std::iter::once(&law.id).chain(&law.aliases))
        .cloned()
        .collect())
}

/// Every `notes` list of the project at `dir` that the first-parent history of `tip` named,
/// each with the project directory it reads from, relative to the repository root: one per path
/// its `AGENTS.md` held, followed through renames from `tip` and from `HEAD` so a moved project
/// still reads the notes it held, and per list each version held, so moved notes do too.
fn note_lists(dir: &Path, tip: &str) -> Result<Vec<(PathBuf, walk::Notes)>> {
    // § cmx8g7zp2.c@e5rd1
    let mut versions = Vec::new();
    for rev in [tip, "HEAD"] {
        if !ok(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{rev}^{{commit}}"),
            ],
        ) {
            continue;
        }
        // Followed from where `rev` held the project, which a move, committed or not, changes.
        let at = locate(dir, rev)?;
        if versions.is_empty() {
            let here = format!("{}AGENTS.md", at.here);
            versions.push((tip.to_string(), TopPath::new(here)));
        }
        let Some(agents) = at.path(Path::new("AGENTS.md")) else {
            continue;
        };
        let changed = agents_changes(&at.top, rev, &agents, &FIRST_PARENT)?;
        versions.extend(
            changed
                .into_iter()
                .map(|(commit, change)| (commit, change.new)),
        );
    }
    objects(&crate::workspace::root_of(dir), |git| {
        let mut out = Vec::new();
        for (rev, path) in &versions {
            // § r40mp2y8s.c@nfkah
            let agents = git.at(rev, path)?.and_then(Object::text);
            // A list that leaves its project names notes that were never this project's.
            let Ok(notes) = walk::Notes::at_commit(agents.as_deref()) else {
                continue;
            };
            let project = Path::new(path.as_str()).parent();
            out.push((project.unwrap_or(Path::new("")).to_path_buf(), notes));
        }
        Ok(out)
    })
}

/// The newest commit of the first-parent history of the default branch that `base` holds: what
/// that branch had published by the comparison point. A merge-base on a branch that merged
/// before reaches the branch's own commits through its first parents, which the default branch
/// never held.
pub fn held_point(root: &Path, projects: &[&Path], base: &str) -> Result<String> {
    // § n78k6apjw.h@80wy6
    let branch = held_branch(root, projects)?.name;
    let Some(tip) = find_branch_ref(root, &branch)? else {
        bail!(
            "a comparing check reads what the default branch `{branch}` held by the comparison point, and this clone holds neither `{branch}` nor `origin/{branch}`. Fetch it, `git fetch origin {branch}`, or the whole history, `fetch-depth: 0` for actions/checkout, then run `silcrow check` again."
        );
    };
    let chain = git(root, &["rev-list", "--first-parent", &tip])?;
    let chain: Vec<&str> = chain.lines().collect();
    let holds = |at: &str| ok(root, &["merge-base", "--is-ancestor", at, base]);
    // The commits `base` holds are the oldest run of the chain.
    let (mut lo, mut hi) = (0, chain.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        match holds(chain[mid]) {
            true => hi = mid,
            false => lo = mid + 1,
        }
    }
    match chain.get(lo) {
        Some(at) => Ok(at.to_string()),
        None => bail!("`{base}` shares no history with the default branch `{branch}`"),
    }
    // § end n78k6apjw.h
}

/// Every letter the first-parent history of `tip` wrote for a law in the decision notes of the
/// project at `dir`, keyed by each id and alias anchor its head carried then. Each version of
/// each note is read once.
pub fn held_letters(dir: &Path, tip: &str) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    history_laws(dir, tip, |law| {
        let letters: BTreeSet<String> = law
            .clauses
            .iter()
            .filter_map(|c| c.letter.clone())
            .collect();
        for id in std::iter::once(&law.id).chain(&law.aliases) {
            out.entry(id.clone())
                .or_default()
                .extend(letters.iter().cloned());
        }
    })?;
    Ok(out)
}

/// What the first-parent history of `tip` held active in the decision notes of the project at
/// `dir`: each id and alias anchor of a law it held unstruck, and per such id each letter of a
/// clause it held unstruck under it. What it held only struck, as a merge that brings a law
/// born and struck on its branch, is what `squash --on-default-branch` may erase.
pub fn held_active(dir: &Path, tip: &str) -> Result<HeldActive> {
    let mut out = HeldActive::default();
    history_laws(dir, tip, |law| {
        if law.struck {
            return;
        }
        let letters: BTreeSet<String> = law
            .clauses
            .iter()
            .filter(|c| !c.struck)
            .filter_map(|c| c.letter.clone())
            .collect();
        for id in std::iter::once(&law.id).chain(&law.aliases) {
            out.laws.insert(id.clone());
            out.letters
                .entry(id.clone())
                .or_default()
                .extend(letters.iter().cloned());
        }
    })?;
    Ok(out)
}

#[derive(Default)]
pub struct HeldActive {
    pub laws: BTreeSet<String>,
    pub letters: BTreeMap<String, BTreeSet<String>>,
}

impl HeldActive {
    /// Whether `law`, by its id or an alias anchor, was held active.
    pub fn law(&self, law: &Law) -> bool {
        std::iter::once(&law.id)
            .chain(&law.aliases)
            .any(|id| self.laws.contains(id))
    }

    /// Whether clause `letter` of `law` was held active.
    pub fn letter(&self, law: &Law, letter: &str) -> bool {
        std::iter::once(&law.id).chain(&law.aliases).any(|id| {
            self.letters
                .get(id)
                .is_some_and(|held| held.contains(letter))
        })
    }
}

/// Runs `each` on every law of each version of each decision note the first-parent history of
/// `tip` wrote for the project at `dir`, each version read once.
fn history_laws(dir: &Path, tip: &str, mut each: impl FnMut(Law)) -> Result<()> {
    crate::side::require_history(dir)?;
    let history = NoteHistory::of(dir, tip)?;
    let written = history.written(tip, &[])?;
    let mut read = BTreeSet::new();
    let notes = objects(&history.top, |git| {
        let mut notes = Vec::new();
        for (commit, path) in &written {
            let Some(object) = git.at(commit, path)? else {
                continue;
            };
            if read.insert(object.id.clone()) {
                notes.extend(
                    object
                        .note(Path::new(path.as_str()))?
                        .map(|text| (path, text)),
                );
            }
        }
        Ok(notes)
    })?;
    for (path, text) in notes {
        for law in parse::scan_text(Path::new(path.as_str()), &text).laws {
            each(law);
        }
    }
    Ok(())
}

/// The default branch as a ref `held_letters` reads: local or `origin/<branch>`, whichever
/// holds the other.
pub fn tip(root: &Path, projects: &[&Path]) -> Result<String> {
    branch_ref(root, &held_branch(root, projects)?.name)
}

/// `root` is the project directory: a `<base>:./<path>` spec reads its paths relative to it,
/// so a nested project reads the notes its own `notes` list names.
pub fn at(root: &Path, base: &str) -> Result<Published> {
    // § jysxdrpj5@hcned
    let notes = notes_at(root, base)?;
    Ok(Published {
        laws: parse::scan_notes(&notes).laws,
    })
}

/// The decision notes of the project at `root` as `base` holds them, each path relative to
/// `root`.
pub fn notes_at(root: &Path, base: &str) -> Result<Vec<(PathBuf, String)>> {
    notes_in(root, base, Path::new(""))
}

/// As `notes_at`, those of the project at `dir` of the one at `root`, `""` for its own.
pub fn notes_in(root: &Path, base: &str, dir: &Path) -> Result<Vec<(PathBuf, String)>> {
    // § jysxdrpj5@asza1
    let at = locate(root, base)?;
    objects(&at.top, |git| {
        // A ref that names nothing would read as two absent directories, so it must name a tree.
        if git.read(&format!("{base}^{{tree}}"))?.is_none() {
            bail!("`{base}` names no tree: name a commit, a branch or a tag");
        }
        let agents = dir.join("AGENTS.md");
        let Some(held) = at.path(&agents) else {
            return Ok(Vec::new());
        };
        let text = match git.at(base, &held)? {
            Some(object) if object.kind == "blob" => Some(String::from_utf8(object.body)?),
            Some(object) => bail!("{base}:{} is not a blob: {}", agents.display(), object.kind),
            None => None,
        };
        let list = walk::Notes::at_commit(text.as_deref())
            .map_err(|e| anyhow::anyhow!("{base}:{}: {e}", agents.display()))?;
        let mut notes = Vec::new();
        for below in list.roots() {
            let path = at.path(&dir.join(&below)).expect("located above");
            if let Some(object) = git.at(base, &path)? {
                collect_notes(git, object, below, &list, &mut notes)?;
            }
        }
        let notes = notes.into_iter();
        Ok(notes.map(|(rel, text)| (dir.join(rel), text)).collect())
    })
}

/// Every file `rev` holds below `root`, relative to it.
pub fn files_at(root: &Path, rev: &str) -> Result<BTreeSet<PathBuf>> {
    Ok(listed_at(root, rev)?.1.into_iter().collect())
}

/// Where `rev` holds the project at `root`, and every file it holds there, relative to the
/// project.
fn listed_at(root: &Path, rev: &str) -> Result<(Located, Vec<PathBuf>)> {
    let at = locate(root, rev)?;
    let listed = match &at.dir {
        Some(dir) => crate::git::tree(&at.top, rev, dir)?,
        None => Vec::new(),
    };
    let files = listed.iter().filter_map(|(_, path)| at.inner(path));
    let files = files.collect();
    Ok((at, files))
}

/// The directories below `root`, relative to it, whose `AGENTS.md` at `rev` carries a Silcrow
/// block: the nested projects that `rev` holds.
pub fn projects_at(root: &Path, rev: &str) -> Result<Vec<PathBuf>> {
    let (at, listed) = listed_at(root, rev)?;
    let agents = listed.iter().filter(|path| path.ends_with("AGENTS.md"));
    objects(&at.top, |git| {
        let mut out = Vec::new();
        for path in agents {
            let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) else {
                continue;
            };
            let held = at.path(path).expect("listed under it");
            let object = git.at(rev, &held)?;
            if object.is_some_and(|object| {
                object.kind == "blob"
                    && crate::scheme::has_block(&String::from_utf8_lossy(&object.body))
            }) {
                out.push(dir.to_path_buf());
            }
        }
        Ok(out)
    })
}

/// The project at `root` as a revision holds it: the repository it is read from, which exists
/// even when the project's directory no longer does, its directory in it now, and the one it had
/// at that revision, `None` when the revision holds no such project. Each is `""` or ends in
/// `/`.
pub struct Located {
    pub top: PathBuf,
    pub here: String,
    pub dir: Option<String>,
}

impl Located {
    /// `rel`, relative to the project, as the revision names it.
    pub fn path(&self, rel: &Path) -> Option<TopPath> {
        let dir = self.dir.as_deref()?;
        Some(TopPath::new(format!("{dir}{}", rel.to_string_lossy())))
    }

    /// `path` relative to the project, none for a path outside it.
    pub fn inner(&self, path: &TopPath) -> Option<PathBuf> {
        path.under(self.dir.as_deref()?)
    }
}

/// Where `rev` holds the project at `root`. A nested project whose `AGENTS.md` `rev` does not
/// hold at its present path is followed from the worktree, through a `git mv` not yet
/// committed, to `HEAD`, through the renames of that file in the history of `HEAD`, as the
/// history of taken ids follows it, and to a revision past `HEAD` or off its history through
/// the rename git reads between the two, so a moved project reads what it published before the
/// move and what a later revision holds after it.
pub fn locate(root: &Path, rev: &str) -> Result<Located> {
    // § cmx8g7zp2.c@x2evb
    let top = crate::workspace::root_of(root);
    let rel = root.strip_prefix(&top).unwrap_or(Path::new(""));
    let here = match rel.to_string_lossy() {
        rel if rel.is_empty() => String::new(),
        rel => format!("{rel}/"),
    };
    let located = |dir: Option<&str>| {
        Ok(Located {
            top: top.clone(),
            here: here.clone(),
            dir: dir.map(str::to_string),
        })
    };
    let holds = |path: &TopPath| {
        let object = objects(&top, |git| git.at(rev, path))?;
        Ok::<_, anyhow::Error>(object.is_some_and(|object| object.kind == "blob"))
    };
    // A root project may be a nested one moved up, over a root `AGENTS.md` with no block.
    let block = |path: &TopPath| {
        let text = objects(&top, |git| git.at(rev, path))?.and_then(Object::text);
        Ok::<_, anyhow::Error>(text.is_some_and(|text| crate::scheme::has_block(&text)))
    };
    let at_root = here.is_empty();
    let holds = |path: &TopPath| match at_root {
        true => block(path),
        false => holds(path),
    };
    let agents = TopPath::new(format!("{here}AGENTS.md"));
    if holds(&agents)? {
        return located(Some(&here));
    }
    let origin = renames(&top, None)?.get(&agents).cloned();
    let origin = origin.unwrap_or_else(|| agents.clone());
    let past = renames(&top, Some(rev))?;
    let later = past.iter().find(|(_, from)| **from == origin);
    let followed = followed(&top, &origin)?;
    let moves = followed.iter().filter(|(_, change)| change.status == 'R');
    for path in std::iter::once(&origin)
        .chain(moves.map(|(_, change)| &change.old))
        .chain(later.map(|(to, _)| to))
        .filter(|path| **path != agents)
    {
        if holds(path)? {
            return located(path.as_str().strip_suffix("AGENTS.md"));
        }
    }
    located(at_root.then_some(""))
}

/// What `read` finds for `key`, read once a run.
fn once<K: Ord + Clone, V>(
    kept: &Mutex<BTreeMap<K, Arc<V>>>,
    key: K,
    read: impl FnOnce() -> Result<V>,
) -> Result<Arc<V>> {
    if let Some(hit) = kept.lock().expect("kept reads").get(&key) {
        return Ok(hit.clone());
    }
    let out = Arc::new(read()?);
    kept.lock().expect("kept reads").insert(key, out.clone());
    Ok(out)
}

/// Each `AGENTS.md` git reads as renamed from `HEAD`, new path to old: in the worktree when
/// `rev` is `None`, else in `rev`.
fn renames(top: &Path, rev: Option<&str>) -> Result<Arc<BTreeMap<TopPath, TopPath>>> {
    type Read = BTreeMap<(PathBuf, Option<String>), Arc<BTreeMap<TopPath, TopPath>>>;
    static READ: Mutex<Read> = Mutex::new(BTreeMap::new());
    once(&READ, (top.to_path_buf(), rev.map(str::to_string)), || {
        // An external project is asked for a revision of the repository that reads it, which its
        // own may not hold.
        let held = |rev: &str| ok(top, &["cat-file", "-e", &format!("{rev}^{{tree}}")]);
        if !crate::side::has_commit(top) || rev.is_some_and(|rev| !held(rev)) {
            return Ok(BTreeMap::new());
        }
        let new = match rev {
            Some(rev) => rev.to_string(),
            None => crate::side::worktree_tree(top)?,
        };
        let agents = ":(glob)**/AGENTS.md";
        let args = ["--no-literal-pathspecs", "diff", "HEAD", &new, "--", agents];
        let renamed = changes(top, &args)?.into_iter().filter(|c| c.status == 'R');
        Ok(renamed.map(|c| (c.new, c.old)).collect())
    })
}

/// The directory where `rev` held the project now at `root`, followed through its moves, or
/// `None` when `rev` held no such project.
pub fn dir_at(root: &Path, rev: &str) -> Result<Option<PathBuf>> {
    let at = locate(root, rev)?;
    Ok(at.dir.map(|dir| at.top.join(dir.trim_end_matches('/'))))
}

/// Each commit in the history of `HEAD` that changed the `AGENTS.md` it holds at `path`, newest
/// first, with the path it held then.
fn followed(top: &Path, path: &TopPath) -> Result<Arc<Vec<(String, Change)>>> {
    type Read = BTreeMap<(PathBuf, TopPath), Arc<Vec<(String, Change)>>>;
    static READ: Mutex<Read> = Mutex::new(BTreeMap::new());
    once(
        &READ,
        (top.to_path_buf(), path.clone()),
        || match objects(top, |git| git.at("HEAD", path))? {
            Some(_) => agents_changes(top, "HEAD", path, &[]),
            None => Ok(Vec::new()),
        },
    )
}

/// Every directory the project at `root` had in the history of `HEAD`, from the repository root
/// and as a pathspec, with the commits that changed its `AGENTS.md`.
pub fn held_dirs(root: &Path) -> Result<(BTreeSet<String>, Vec<String>)> {
    let at = locate(root, "HEAD")?;
    let mut dirs = BTreeSet::from([at.here.clone()]);
    let mut commits = Vec::new();
    if let Some(agents) = at.path(Path::new("AGENTS.md")) {
        for (commit, change) in followed(&at.top, &agents)?.iter() {
            commits.push(commit.clone());
            for path in [&change.old, &change.new] {
                dirs.extend(path.as_str().strip_suffix("AGENTS.md").map(str::to_string));
            }
        }
    }
    let spec = |dir: String| if dir.is_empty() { ".".into() } else { dir };
    Ok((dirs.into_iter().map(spec).collect(), commits))
}

/// Each `AGENTS.md` the tree `rev` holds below `root`, by its path relative to it and its blob
/// id. It decides what `agents_at` and `projects_at` read, so two revisions that list the same
/// hold the same block and the same nested projects.
pub fn agents_blobs_at(root: &Path, rev: &str) -> Result<Vec<(PathBuf, String)>> {
    type Listed = Arc<Vec<(PathBuf, String)>>;
    // Each tree is listed once by its id, so a history of thousands of commits reads only the
    // trees that changed.
    static TREES: Mutex<BTreeMap<String, Listed>> = Mutex::new(BTreeMap::new());
    fn listed(
        git: &mut Batch,
        trees: &mut BTreeMap<String, Listed>,
        tree: Object,
    ) -> Result<Listed> {
        let mut out = Vec::new();
        for (mode, name, id) in tree_entries(&tree)? {
            if mode == "40000" {
                let below = match trees.get(&id) {
                    Some(below) => below.clone(),
                    None => {
                        let Some(object) = git.read(&id)? else {
                            bail!("git cat-file --batch: {id} is missing");
                        };
                        listed(git, trees, object)?
                    }
                };
                out.extend(
                    below
                        .iter()
                        .map(|(rel, blob)| (Path::new(&name).join(rel), blob.clone())),
                );
            } else if name == "AGENTS.md" && mode != "160000" {
                out.push((PathBuf::from(name), id));
            }
        }
        let out = Arc::new(out);
        trees.insert(tree.id, out.clone());
        Ok(out)
    }
    let at = locate(root, rev)?;
    objects(&at.top, |git| {
        if git.read(&format!("{rev}^{{tree}}"))?.is_none() {
            bail!("`{rev}` names no tree");
        }
        let Some(dir) = at.path(Path::new("")) else {
            return Ok(Vec::new());
        };
        let Some(tree) = git.at(rev, &dir)?.filter(|o| o.kind == "tree") else {
            return Ok(Vec::new());
        };
        let mut trees = TREES.lock().expect("listed trees");
        let out = match trees.get(&tree.id) {
            Some(hit) => hit.clone(),
            None => listed(git, &mut trees, tree)?,
        };
        Ok(out.to_vec())
    })
}

/// Each entry of a tree object as its mode, its name and its object id.
fn tree_entries(tree: &Object) -> Result<Vec<(String, std::ffi::OsString, String)>> {
    let id_len = tree.id.len() / 2;
    let mut rest = tree.body.as_slice();
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (Some(sp), Some(nul)) = (
            rest.iter().position(|&b| b == b' '),
            rest.iter().position(|&b| b == 0),
        ) else {
            bail!("git cat-file --batch: malformed tree {}", tree.id);
        };
        let Some(raw) = rest.get(nul + 1..nul + 1 + id_len) else {
            bail!("git cat-file --batch: truncated tree {}", tree.id);
        };
        let mode = std::str::from_utf8(&rest[..sp])?.to_string();
        // Git stores a name as bytes, and one that is not UTF-8 in an unrelated directory must
        // not fail the walk.
        #[cfg(unix)]
        let name = std::ffi::OsStr::to_os_string(std::os::unix::ffi::OsStrExt::from_bytes(
            &rest[sp + 1..nul],
        ));
        #[cfg(not(unix))]
        let name =
            std::ffi::OsString::from(String::from_utf8_lossy(&rest[sp + 1..nul]).into_owned());
        let id: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        rest = &rest[nul + 1 + id_len..];
        out.push((mode, name, id));
    }
    Ok(out)
}

/// Every blob of the tree `rev` commits, written raw under `dest`: no attribute applies, so a
/// file marked `export-ignore` is there as `HEAD` holds it. A submodule is skipped.
pub fn write_tree(root: &Path, rev: &str, dest: &Path) -> Result<()> {
    write_blobs(root, rev, dest, &|_| true)
}

/// What the project at `project`, relative to `root`, reads of the tree `rev` commits, written as
/// `write_tree` does: its own files, and the Markdown of the others, which holds every block and
/// every note.
pub fn write_project_tree(root: &Path, rev: &str, project: &Path, dest: &Path) -> Result<()> {
    write_blobs(root, rev, dest, &|rel| in_project(rel, project))
}

/// Whether the project at `project` reads the file at `rel`: one of its own, or Markdown.
fn in_project(rel: &Path, project: &Path) -> bool {
    rel.starts_with(project) || rel.extension().is_some_and(|ext| ext == "md")
}

/// The blobs of the tree `rev` commits whose path `keep` holds, written as `write_tree` does.
pub fn write_blobs(
    root: &Path,
    rev: &str,
    dest: &Path,
    keep: &dyn Fn(&Path) -> bool,
) -> Result<()> {
    move_blobs(root, rev, dest, keep, None).map(drop)
}

/// What a project reads of one commit after another, in one directory. A step writes only what
/// differs from the commit before, so a walk of near commits costs their changes, not their trees.
pub struct ProjectCopy {
    dir: tempfile::TempDir,
    project: PathBuf,
    held: Option<Written>,
}

impl ProjectCopy {
    /// An empty copy of the project at `project`, relative to the root.
    pub fn of(project: &Path) -> Result<Self> {
        Ok(Self {
            dir: tempfile::tempdir()?,
            project: project.to_path_buf(),
            held: None,
        })
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn is_of(&self, project: &Path) -> bool {
        self.project == project
    }

    /// Makes the copy what `write_project_tree` writes of `rev`.
    pub fn move_to(&mut self, root: &Path, rev: &str) -> Result<()> {
        walk::forget_below(self.dir.path());
        let keep = |rel: &Path| in_project(rel, &self.project);
        let held = self.held.take();
        self.held = Some(move_blobs(root, rev, self.dir.path(), &keep, held)?);
        Ok(())
    }
}

/// An object a copy holds: its mode, its id and, for a tree, what the copy holds of it by name.
struct Written {
    mode: String,
    id: String,
    below: BTreeMap<std::ffi::OsString, Written>,
}

impl Written {
    fn is_tree(&self) -> bool {
        self.mode == "40000"
    }

    fn remove(&self, path: &Path) -> Result<()> {
        match self.is_tree() {
            true => std::fs::remove_dir_all(path)?,
            false => std::fs::remove_file(path)?,
        }
        Ok(())
    }
}

/// Makes `dest`, which holds `held`, the blobs of the tree `rev` commits whose path `keep` holds.
fn move_blobs(
    root: &Path,
    rev: &str,
    dest: &Path,
    keep: &dyn Fn(&Path) -> bool,
    held: Option<Written>,
) -> Result<Written> {
    objects(root, |git| {
        let Some(tree) = git.read(&format!("{rev}^{{tree}}"))? else {
            bail!("`{rev}` names no tree");
        };
        move_tree(git, tree, dest, Path::new(""), keep, held)
    })
}

fn move_tree(
    git: &mut Batch,
    tree: Object,
    dest: &Path,
    at: &Path,
    keep: &dyn Fn(&Path) -> bool,
    held: Option<Written>,
) -> Result<Written> {
    std::fs::create_dir_all(dest)?;
    let mut held = held.map(|held| held.below).unwrap_or_default();
    let mut entries = tree_entries(&tree)?;
    entries.retain(|(mode, name, _)| mode == "40000" || (mode != "160000" && keep(&at.join(name))));
    let mut below = BTreeMap::new();
    // What goes is removed before anything is written: on a disk that ignores case, a file
    // renamed by case alone is one file.
    for (mode, name, id) in &entries {
        let Some(was) = held.remove(name) else {
            continue;
        };
        if was.mode == *mode && (was.is_tree() || was.id == *id) {
            below.insert(name.clone(), was);
        } else {
            was.remove(&dest.join(name))?;
        }
    }
    for (name, was) in &held {
        was.remove(&dest.join(name))?;
    }
    for (mode, name, id) in entries {
        let written = match below.remove(&name) {
            Some(was) if was.id == id => was,
            was => {
                let Some(object) = git.read(&id)? else {
                    bail!("git cat-file --batch: {id} is missing");
                };
                let (path, rel) = (dest.join(&name), at.join(&name));
                match object.kind == "tree" {
                    true => move_tree(git, object, &path, &rel, keep, was)?,
                    false => write_blob(object, mode, &path)?,
                }
            }
        };
        below.insert(name, written);
    }
    Ok(Written {
        mode: "40000".to_string(),
        id: tree.id,
        below,
    })
}

fn write_blob(object: Object, mode: String, path: &Path) -> Result<Written> {
    match (mode.as_str(), object.kind.as_str()) {
        #[cfg(unix)]
        ("120000", "blob") => std::os::unix::fs::symlink(std::str::from_utf8(&object.body)?, path)?,
        (_, "blob") if path.ends_with("AGENTS.md") => match std::str::from_utf8(&object.body) {
            Ok(text) => std::fs::write(path, crate::scheme::at_commit(text).as_bytes())?,
            Err(_) => std::fs::write(path, &object.body)?,
        },
        (_, "blob") => std::fs::write(path, &object.body)?,
        (_, kind) => bail!("git cat-file --batch: {} is a {kind}", path.display()),
    }
    Ok(Written {
        mode,
        id: object.id,
        below: BTreeMap::new(),
    })
}

/// Every note `list` matches under `object` at `path`, depth first in tree order as
/// `git ls-tree -r` lists them.
/// A directory below the project root whose `AGENTS.md` carries a block is a nested project,
/// whose notes are its own.
fn collect_notes(
    git: &mut Batch,
    object: Object,
    path: PathBuf,
    list: &walk::Notes,
    notes: &mut Vec<(PathBuf, String)>,
) -> Result<()> {
    // § r4dndth75.b@cxgjm
    if object.kind != "tree" {
        let name = path.to_string_lossy();
        if !list.holds(&path) {
            return Ok(());
        }
        if object.kind != "blob" {
            bail!(
                "git cat-file --batch: {name} is not a blob: {}",
                object.kind
            );
        }
        notes.extend(object.note(&path)?.map(|text| (path, text)));
        return Ok(());
    }
    let entries = tree_entries(&object)?;
    if !path.as_os_str().is_empty() {
        for (mode, name, id) in &entries {
            if *name != *"AGENTS.md" || mode == "160000" {
                continue;
            }
            if let Some(agents) = git.read(id)? {
                if agents.kind == "blob"
                    && crate::scheme::has_block(&String::from_utf8_lossy(&agents.body))
                {
                    return Ok(());
                }
            }
        }
    }
    for (mode, name, id) in entries {
        let child = path.join(&name);
        // A submodule is a commit in another repository: `ls-tree` lists it, it holds no
        // notes of this one.
        if mode == "160000" {
            if list.holds(&child) {
                bail!(
                    "git cat-file --batch: {} is not a blob: commit",
                    child.display()
                );
            }
            continue;
        }
        let Some(object) = git.read(&id)? else {
            bail!("git cat-file --batch: {id} is missing");
        };
        collect_notes(git, object, child, list, notes)?;
    }
    Ok(())
}

/// The digests each address carried at `base`, keyed by the address without its digest, each
/// with the path of every marker that carried it, so two pins of one digest count twice. One
/// `git grep` names the files of the base that hold a `§`, and each is read whole, so a line
/// inside a string is no marker. A file of a project nested in `root` at `base` is that
/// project's, even when the tree no longer holds it, and so is a file of a nested project the
/// tree now holds, which its own run checks. A file the tree has since put behind a nested
/// repository, which no run checks, keeps the pins `base` held there, so a comparing check names
/// each one the tree lost.
pub fn pinned_at(
    root: &Path,
    base: &str,
) -> Result<BTreeMap<crate::marker::MarkerAddr, BTreeMap<String, Vec<PathBuf>>>> {
    let at = locate(root, base)?;
    let Some(dir) = at.dir.as_deref() else {
        return Ok(BTreeMap::new());
    };
    let under = if dir.is_empty() { "." } else { dir };
    let marked = crate::git::grep(&at.top, &["-F", "§"], Some(base), under)?;
    let project = walk::Project::at_rev(root, base)?;
    let nested = projects_at(root, base)?;
    let mut pins: BTreeMap<crate::marker::MarkerAddr, BTreeMap<String, Vec<PathBuf>>> =
        BTreeMap::new();
    let rels = marked.iter().filter_map(|path| at.inner(path));
    // The boundaries are those `base` held: a directory made a project since was the parent's
    // then.
    let rels: Vec<PathBuf> = rels
        .filter(|rel| !nested.iter().any(|dir| rel.starts_with(dir)) && project.holds_code(rel))
        .collect();
    for (rel, text) in rels.iter().zip(blobs_at(root, base, &rels)?) {
        let Some(text) = text else {
            continue;
        };
        for row in crate::span::marker_rows(rel, &text, None) {
            for pin in row.markers {
                if let Some((addr, digest)) = pin.split_digest() {
                    pins.entry(addr)
                        .or_default()
                        .entry(digest)
                        .or_default()
                        .push(rel.to_path_buf());
                }
            }
        }
    }
    Ok(pins)
}

impl Published {
    pub fn laws(&self) -> &[Law] {
        &self.laws
    }

    /// Ids and `id.letter` keys present at base.
    pub fn keys(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for law in &self.laws {
            out.insert(law.id.clone());
            for al in &law.clauses {
                if let Some(letter) = &al.letter {
                    out.insert(format!("{}.{letter}", law.id));
                }
            }
        }
        out
    }

    /// The letters the base published for `law`, found there by id or by one of its alias
    /// anchors. `None` when the base did not publish it.
    pub fn letters_of(&self, law: &Law) -> Option<BTreeSet<String>> {
        Some(
            self.law_of(law)?
                .clauses
                .iter()
                .filter_map(|al| al.letter.clone())
                .collect(),
        )
    }

    /// The law of the base that `law` is, found by id or by one of its alias anchors.
    pub fn law_of(&self, law: &Law) -> Option<&Law> {
        // § b73qzqyt9.e@f8b7m
        let published = || self.laws.iter().filter(|b| !hash::is_provisional_id(&b.id));
        published()
            .find(|b| b.id == law.id)
            .or_else(|| published().find(|b| law.aliases.contains(&b.id)))
    }
}

/// A commit id cut to 9 characters, any other revision as named.
pub fn short(rev: &str) -> &str {
    let full = matches!(rev.len(), 40 | 64) && rev.bytes().all(|b| b.is_ascii_hexdigit());
    if full {
        &rev[..9]
    } else {
        rev
    }
}

// § one n4fbh9vd4@asmhh, qmvyyezgg.d@2ak2v, mx2v8eyd9.b@39emc
/// Each attribute of the Silcrow block that `old` and `new`, two texts of one `AGENTS.md`,
/// write differently, with the value each writes. A side without a block names no change:
/// the project is new, or gone, and is read as such.
pub fn block_changes(
    old: Option<&str>,
    new: Option<&str>,
) -> Vec<(&'static str, Option<String>, Option<String>)> {
    let (Some(old), Some(new)) = (
        old.filter(|t| crate::scheme::has_block(t)),
        new.filter(|t| crate::scheme::has_block(t)),
    ) else {
        return Vec::new();
    };
    let value = |text: &str, attr: &str| {
        crate::policy::attr_or_default(&crate::scheme::at_commit(text), attr)
            .map(|v| v.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    crate::policy::DEFAULTS
        .into_iter()
        .map(|(attr, _)| (attr, value(old, attr), value(new, attr)))
        .filter(|(_, old, new)| old != new)
        .collect()
}

/// The `AGENTS.md` of the project at `dir` as `rev` holds it.
pub fn agents_at(dir: &Path, rev: &str) -> Result<Option<String>> {
    Ok(blobs_at(dir, rev, &[PathBuf::from("AGENTS.md")])?
        .pop()
        .flatten())
}

/// The text of each of `rels`, relative to `root`, as `rev` holds it: `None` when it holds no
/// text file there.
pub fn blobs_at(root: &Path, rev: &str, rels: &[PathBuf]) -> Result<Vec<Option<String>>> {
    let at = locate(root, rev)?;
    let read = |git: &mut Batch, rel: &PathBuf| match at.path(rel) {
        Some(path) => Ok(git.at(rev, &path)?.and_then(Object::text)),
        None => Ok(None),
    };
    objects(&at.top, |git| {
        rels.iter().map(|rel| read(git, rel)).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(published: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let attr = published.map_or(String::new(), |b| format!(" default-branch=\"{b}\""));
        std::fs::write(
            dir.path().join("AGENTS.md"),
            format!("<silcrow{attr}>\n</silcrow>\n"),
        )
        .unwrap();
        dir
    }

    #[test]
    fn write_tree_keeps_an_export_ignored_file() {
        let dir = project(Some("main"));
        let run = |args: &[&str]| {
            let out = crate::test_git()
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(
            dir.path().join(".gitattributes"),
            "src/x.rs export-ignore\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("src/x.rs"), "fn f() {}\r\n").unwrap();
        run(&["init", "-q", "-b", "main"]);
        run(&["add", "-A"]);
        run(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "--no-verify",
            "-m",
            "x",
        ]);
        let head = tempfile::tempdir().unwrap();
        write_tree(dir.path(), "HEAD", head.path()).unwrap();
        assert_eq!(
            crate::side::read(head.path().join("src/x.rs")).unwrap(),
            b"fn f() {}\r\n",
            "the blob, byte for byte"
        );
        assert!(crate::side::is_file(head.path().join("AGENTS.md")));
        let other = tempfile::tempdir().unwrap();
        write_project_tree(dir.path(), "HEAD", Path::new("libs/a"), other.path()).unwrap();
        assert!(crate::side::is_file(other.path().join("AGENTS.md")));
        assert!(!crate::side::exists(other.path().join("src/x.rs")));
    }

    /// Every path below `dir` with what it is: a directory, the target of a link, or bytes.
    fn listed(dir: &Path, at: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(dir.join(at)).unwrap() {
            let entry = entry.unwrap();
            let rel = at.join(entry.file_name());
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                out.insert(rel.clone(), None);
                listed(dir, &rel, out);
            } else if kind.is_symlink() {
                let to = std::fs::read_link(entry.path()).unwrap();
                let to = format!("-> {}", to.display());
                out.insert(rel, Some(to.into_bytes()));
            } else {
                out.insert(rel, Some(std::fs::read(entry.path()).unwrap()));
            }
        }
    }

    /// A copy moved from commit to commit, in any order, holds what a copy written whole holds:
    /// a file changed, deleted, renamed by case alone, or turned into a directory or a link.
    #[test]
    fn a_copy_moved_to_a_commit_equals_one_written_whole() {
        let dir = project(None);
        let root = dir.path();
        let git = |args: &[&str]| {
            let out = crate::test_git()
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .current_dir(root)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}");
        };
        let put = |rel: &str, text: &str| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        git(&["init", "-q", "-b", "main"]);
        let commit = |tag: &str| {
            git(&["add", "-A"]);
            git(&["commit", "-q", "--no-verify", "-m", tag]);
            git(&["tag", tag]);
        };
        for rel in [
            "a/x.rs",
            "a/Case.rs",
            "a/kind",
            "a/deep/er/y.rs",
            "b/z.rs",
            "b/n.md",
        ] {
            put(rel, &format!("{rel}\n"));
        }
        commit("one");
        put("a/x.rs", "changed\n");
        std::fs::remove_file(root.join("a/kind")).unwrap();
        put("a/kind/in.rs", "in\n");
        std::fs::remove_dir_all(root.join("a/deep")).unwrap();
        commit("two");
        git(&["mv", "a/Case.rs", "a/case.rs"]);
        std::fs::remove_dir_all(root.join("a/kind")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("x.rs", root.join("a/kind")).unwrap();
        std::fs::remove_dir_all(root.join("b")).unwrap();
        commit("three");
        let mut copy = ProjectCopy::of(Path::new("a")).unwrap();
        for rev in ["one", "two", "three", "one", "three", "two", "two", "one"] {
            copy.move_to(root, rev).unwrap();
            let whole = tempfile::tempdir().unwrap();
            write_project_tree(root, rev, Path::new("a"), whole.path()).unwrap();
            let (mut moved, mut fresh) = (BTreeMap::new(), BTreeMap::new());
            listed(copy.path(), Path::new(""), &mut moved);
            listed(whole.path(), Path::new(""), &mut fresh);
            assert_eq!(moved, fresh, "{rev}");
        }
    }

    /// f46qcnawn.g: a revision's blocks are keyed by the `AGENTS.md` blobs it holds, so a commit
    /// that changes only code shares the read of its parent and one that changes a nested block
    /// does not.
    #[test]
    fn agents_blobs_change_only_with_an_agents_file() {
        let dir = project(None);
        let git = |args: &[&str]| {
            let out = crate::test_git()
                .args(args)
                .current_dir(dir.path())
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        let commit = |msg: &str| {
            git(&["add", "-A"]);
            git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "--no-verify",
                "-m",
                msg,
            ]);
            git(&["rev-parse", "HEAD"])
        };
        std::fs::create_dir_all(dir.path().join("svc/src")).unwrap();
        std::fs::write(dir.path().join("svc/AGENTS.md"), "<silcrow>\n</silcrow>\n").unwrap();
        std::fs::write(dir.path().join("svc/src/x.rs"), "fn f() {}\n").unwrap();
        git(&["init", "-q", "-b", "main"]);
        let first = commit("first");
        std::fs::write(dir.path().join("svc/src/x.rs"), "fn g() {}\n").unwrap();
        let code = commit("code");
        std::fs::write(dir.path().join("svc/AGENTS.md"), "no block\n").unwrap();
        let nested = commit("nested");
        let at = |rev: &str| agents_blobs_at(dir.path(), rev).unwrap();
        let names: Vec<PathBuf> = at(&first).into_iter().map(|(rel, _)| rel).collect();
        assert_eq!(
            names,
            [PathBuf::from("AGENTS.md"), PathBuf::from("svc/AGENTS.md")]
        );
        assert_eq!(at(&first), at(&code));
        assert_ne!(at(&code), at(&nested));
        assert_eq!(
            agents_blobs_at(&dir.path().join("svc"), &first).unwrap(),
            [(PathBuf::from("AGENTS.md"), at(&first)[1].1.clone())]
        );
        assert!(agents_blobs_at(dir.path(), "no-such-rev").is_err());
        let first_read = walk::Project::at_commit(dir.path(), &first).unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &first_read,
            &walk::Project::at_commit(dir.path(), &code).unwrap()
        ));
        let x = Path::new("svc/src/x.rs");
        assert!(!first_read.owns(x));
        assert!(walk::Project::at_commit(dir.path(), &nested)
            .unwrap()
            .owns(x));
    }

    #[test]
    fn short_cuts_only_a_full_commit_id() {
        let sha = "1199022b52b84041b485c718fb89e2e409245985";
        assert_eq!(short(sha), "1199022b5");
        assert_eq!(short("origin/main"), "origin/main");
        assert_eq!(short("refs/heads/release-2026"), "refs/heads/release-2026");
        assert_eq!(short("HEAD^1"), "HEAD^1");
    }

    #[test]
    fn default_branch_reads_main_when_omitted_and_is_shared_by_every_project() {
        let main = project(Some("main"));
        let omitted = project(None);
        let trunk = project(Some("trunk"));
        let bare = tempfile::tempdir().unwrap();
        assert_eq!(branch(&[main.path(), omitted.path()]).unwrap(), "main");
        let err = branch(&[main.path(), bare.path()]).unwrap_err().to_string();
        assert!(err.contains("silcrow install --write"), "{err}");
        let err = branch(&[omitted.path(), trunk.path()])
            .unwrap_err()
            .to_string();
        assert!(err.contains("different default branches"), "{err}");
    }
}
