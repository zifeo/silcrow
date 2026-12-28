use anyhow::{bail, Context, Result};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::check;
use crate::git;
use crate::hash;
use crate::log;
use crate::parse;
use crate::resolve;
use crate::timing;
use crate::workspace::Workspace;

/// Hooks belong to the workspace: each event runs on every project that is not external.
pub fn run(ws: &Workspace, event: &str, args: &[String]) -> Result<()> {
    // § anabq1wt3.b@13pg8
    match event {
        "pre-commit" => pre_commit(ws),
        "post-merge" => post_merge(ws, args),
        "post-rewrite" => post_rewrite(ws, args),
        // § one nvvzsjhp1.f@q9r5r
        "commit-msg" => {
            eprintln!(
                "silcrow: `commit-msg` is no hook of this release, and a script an older one wrote runs it: run `silcrow install`, which deletes that script."
            );
            Ok(())
        }
        "pre-merge-commit" => pre_merge_commit(ws),
        "pre-push" => pre_push(ws),
        other => bail!("unknown hook event `{other}`"),
    }
}

/// Checks a merge as the index holds it before git commits it: a failing merge into a shared
/// branch is refused, and one into a branch that is not shared warned on, as `pre-commit` does.
fn pre_merge_commit(ws: &Workspace) -> Result<()> {
    // § kehczgymw.a@5e4mx
    let changes = git::changes(&ws.root, &["diff", "--cached"])?;
    let scope = Scope::of(ws, &changes, None)?;
    if scope.is_empty() {
        return Ok(());
    }
    let index = IndexTree::export(&ws.root, &scope)?;
    let outcome = check_index(ws, &index, &scope);
    index.remove()?;
    // Git read the copy as the worktree of this index, so its stat data names the copy:
    // `git merge --abort` refuses a stale index.
    git::output(&ws.root, &["update-index", "-q", "--refresh"])?;
    match outcome? {
        Outcome::Passed => Ok(()),
        Outcome::Refused => {
            println!("\n`pre-merge-commit` refused the merge: repair each error, then commit the merge with `git commit`.");
            crate::cache::flush();
            std::process::exit(1)
        }
        Outcome::Warned(branch) => {
            let_through("pre-merge-commit", &branch);
            Ok(())
        }
    }
}

/// The check of the index, as `pre-commit` reads it, with nothing fixed.
fn check_index(ws: &Workspace, index: &IndexTree, scope: &Scope) -> Result<Outcome> {
    // The merge is judged as the index holds it, its harness and its default branch included,
    // so no unstaged edit of the worktree reaches it.
    let copy = index_workspace(ws, &index.dir)?;
    let mut report = validate_copy(ws, &copy, scope)?;
    report.errors.extend(scope.stray_markers(&copy)?);
    if report.is_closed() {
        check::print_report(&report, false, None, false, &check::Owned::Off);
        return Ok(Outcome::Passed);
    }
    let (outcome, _) = failed(&copy)?;
    let warned = matches!(outcome, Outcome::Warned(_));
    check::print_report(&report, false, None, warned, &check::Owned::Off);
    Ok(outcome)
}

/// Checks the commit of each branch a push updates on the remote, when the remote already
/// holds that branch or it is the default branch, and refuses the push when one fails. Git
/// writes one line per ref on stdin: local ref, local object, remote ref, remote object.
fn pre_push(ws: &Workspace) -> Result<()> {
    // § kehczgymw.b@54fak
    let mut input = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut input)?;
    let absent = |sha: &str| sha.bytes().all(|b| b == b'0');
    let mut checked = BTreeSet::new();
    let mut refused = Vec::new();
    for line in input.lines().filter(|line| !line.trim().is_empty()) {
        let [_, local, remote_ref, remote] = line.split_whitespace().collect::<Vec<_>>()[..] else {
            bail!("pre-push: git wrote a line that is not `<local ref> <local object> <remote ref> <remote object>`: {line:?}");
        };
        if absent(local) || !remote_ref.starts_with("refs/heads/") || checked.contains(local) {
            continue;
        }
        // A checkout of the pushed commit, where `HEAD` names it: its own block names the
        // default branch, and no edit of the worktree or branch checked out reaches the check.
        let tree = crate::side::Tree::at(&ws.root, local)?;
        let dirs: Vec<&Path> = tree.ws.local().iter().map(|p| p.dir.as_path()).collect();
        // A commit that holds no project has nothing to check.
        if dirs.is_empty() {
            continue;
        }
        let default = crate::published::held_branch(&tree.ws.root, &dirs)?.name;
        if absent(remote) && remote_ref != format!("refs/heads/{default}") {
            continue;
        }
        checked.insert(local.to_string());
        if !commit_passes(ws, &tree, local)? {
            refused.push(remote_ref.trim_start_matches("refs/heads/").to_string());
        }
    }
    if !refused.is_empty() {
        println!(
            "\n`pre-push` refused the push: {} would share a commit that fails `check`. Repair each error, commit, then push again.",
            refused.join(", ")
        );
        crate::cache::flush();
        std::process::exit(1);
    }
    Ok(())
}

/// The check of the tree `rev` commits, read from a copy written out as the index is, so no
/// edit, untracked file or move in the worktree reaches it.
fn commit_report(ws: &Workspace, rev: &str, scope: &Scope) -> Result<check::CheckReport> {
    tree_report(ws, IndexTree::commit(&ws.root, rev, scope)?, scope)
}

fn tree_report(ws: &Workspace, tree: IndexTree, scope: &Scope) -> Result<check::CheckReport> {
    let report = index_workspace(ws, &tree.dir).and_then(|copy| {
        let mut report = validate_copy(ws, &copy, scope)?;
        report.errors.extend(scope.stray_markers(&copy)?);
        Ok(report)
    });
    tree.remove()?;
    report
}

/// Whether the commit `rev`, checked out at `tree`, passes `check`, and its report printed when
/// it does not.
fn commit_passes(ws: &Workspace, tree: &crate::side::Tree, rev: &str) -> Result<bool> {
    let report = index_workspace(ws, &tree.ws.root).and_then(|copy| {
        let mut report = validate_copy(ws, &copy, &Scope::Every)?;
        report.errors.extend(stray_markers(&copy)?);
        Ok(report)
    })?;
    if report.is_closed() {
        return Ok(true);
    }
    println!("Commit {} fails `check`:", crate::published::short(rev));
    check::print_report(&report, false, None, false, &check::Owned::Off);
    Ok(false)
}

/// Whether a change of the file at `path` may move others from one project to another, or in or
/// out of what git lists.
fn moves_a_bound(path: &str) -> bool {
    let bounds = ["AGENTS.md", ".gitignore", ".gitattributes", ".gitmodules"];
    let name = path.rsplit('/').next().unwrap_or(path);
    bounds.iter().any(|bound| name.eq_ignore_ascii_case(bound))
}

/// Whether the staged change holds no file of a project and brings no marker outside them, read
/// from its paths alone: finding every project of a large repository would cost most of a commit
/// that none of them reads.
pub fn touches_no_project(root: &Path) -> Result<bool> {
    let changes = git::changes(root, &["diff", "--cached"])?;
    let paths: BTreeSet<&str> = changes
        .iter()
        .flat_map(|change| [change.old.as_str(), change.new.as_str()])
        .collect();
    if paths.iter().any(|path| moves_a_bound(path)) {
        return Ok(false);
    }
    let dirs: BTreeSet<&Path> = paths
        .iter()
        .flat_map(|path| Path::new(*path).ancestors().skip(1))
        .collect();
    if dirs
        .iter()
        .any(|dir| crate::walk::is_project(&root.join(dir)))
    {
        return Ok(false);
    }
    // A block the index holds and the worktree does not still makes a project of the commit.
    let blocks: Vec<String> = dirs
        .iter()
        .map(|dir| crate::walk::slashed(&dir.join("AGENTS.md")).to_string())
        .collect();
    let blocks: Vec<&str> = blocks.iter().map(String::as_str).collect();
    if !blocks_among(root, None, &blocks)?.is_empty() {
        return Ok(false);
    }
    let paths: Vec<&str> = paths.into_iter().collect();
    Ok(paths.is_empty()
        || git::grep_in(root, &["--cached", "-F", "-e", "§"], None, &paths)?.is_empty())
}

/// Those of the `AGENTS.md` at `paths` that carry a Silcrow block, in the tree `rev` or in the
/// index. One that quotes the tag in a sentence makes no project, and one git cannot read as
/// text may.
fn blocks_among(root: &Path, rev: Option<&str>, paths: &[&str]) -> Result<Vec<git::TopPath>> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let holds: &[&str] = match rev {
        Some(_) => &["-F", "-e", "<silcrow"],
        None => &["--cached", "-F", "-e", "<silcrow"],
    };
    let mut held = Vec::new();
    for path in git::grep_in(root, holds, rev, paths)? {
        let object = git::objects(root, |git| git.at(rev.unwrap_or_default(), &path))?;
        if object
            .and_then(git::Object::text)
            .is_none_or(|text| crate::scheme::has_block(&text))
        {
            held.push(path);
        }
    }
    Ok(held)
}

/// The pattern, as `git grep -E` reads it, of a reference to an id of the project at `key`, in
/// any letter a marker may write it with.
fn names_project(key: &str) -> String {
    format!("{}:[0-9A-Za-z]{{9}}", key.replace('.', "[.]"))
}

/// The key of a project at `dir`, relative to the root.
fn key_of(dir: &Path) -> String {
    match dir.as_os_str().is_empty() {
        true => ".".to_string(),
        false => crate::walk::slashed(dir).to_string(),
    }
}

/// The projects a change can break: each one that holds a file it changed, and each that cites a
/// project whose notes it changed, since a pin reads the text of the law it cites. Every project
/// when the change may move a file from one project to another, or in or out of what git lists.
enum Scope {
    Every,
    Some {
        keys: BTreeSet<String>,
        /// A changed file outside every project, which may hold a stray marker.
        outside: bool,
    },
}

impl Scope {
    /// The scope of `changes`, in the tree `rev` or in the index.
    fn of(ws: &Workspace, changes: &[git::Change], rev: Option<&str>) -> Result<Self> {
        // § gyhzk1qye.g@gcn1h
        let paths: BTreeSet<&str> = changes
            .iter()
            .flat_map(|change| [change.old.as_str(), change.new.as_str()])
            .collect();
        if paths.iter().any(|path| moves_a_bound(path)) {
            return Ok(Self::Every);
        }
        // The projects of the tree the hook checks, which an edit of the worktree may hide.
        let listed: Vec<git::TopPath> = match rev {
            Some(rev) => git::tree(&ws.root, rev, "")?
                .into_iter()
                .map(|(_, path)| path)
                .collect(),
            None => git::ls_files(&ws.root, None, &["--cached"])?,
        };
        let blocks: Vec<&str> = listed
            .iter()
            .map(git::TopPath::as_str)
            .filter(|path| path.rsplit('/').next() == Some("AGENTS.md"))
            .collect();
        let held = blocks_among(&ws.root, rev, &blocks)?;
        let mut dirs: BTreeSet<PathBuf> = held
            .iter()
            .filter_map(|path| Some(Path::new(path.as_str()).parent()?.to_path_buf()))
            .collect();
        dirs.extend(
            ws.local()
                .iter()
                .filter_map(|project| Some(project.dir.strip_prefix(&ws.root).ok()?.to_path_buf())),
        );
        // Every project above the file, not the nearest alone: one whose block git cannot read
        // as text may be no project.
        let projects_of = |path: &str| -> Vec<String> {
            Path::new(path)
                .ancestors()
                .skip(1)
                .filter(|dir| dirs.contains(*dir))
                .map(key_of)
                .collect()
        };
        let mut outside = false;
        let mut keys = BTreeSet::new();
        for path in &paths {
            let holders = projects_of(path);
            outside |= holders.is_empty();
            keys.extend(holders);
        }
        // A project reads of another the text of the laws it cites, which its notes hold.
        let named: Vec<String> = paths
            .iter()
            .filter(|path| crate::marker::is_markdown(Path::new(path)))
            .flat_map(|path| projects_of(path))
            .collect::<BTreeSet<_>>()
            .iter()
            .map(|key| names_project(key))
            .collect();
        if !named.is_empty() {
            let mut args = match rev {
                Some(_) => vec!["-E"],
                None => vec!["--cached", "-E"],
            };
            args.extend(named.iter().flat_map(|key| ["-e", key.as_str()]));
            let citing = git::grep(&ws.root, &args, rev, ".")?;
            keys.extend(citing.iter().flat_map(|path| projects_of(path.as_str())));
        }
        Ok(Self::Some { keys, outside })
    }

    /// The scope of what `HEAD` changed since `before`, a commit git replaced or moved on from.
    fn since(ws: &Workspace, before: Option<&str>) -> Result<Self> {
        match before.map(|before| git::changes(&ws.root, &["diff", before, "HEAD"])) {
            Some(Ok(changes)) => Self::of(ws, &changes, Some("HEAD")),
            // With no such commit, or one git no longer holds, nothing says what changed.
            _ => Ok(Self::Every),
        }
    }

    /// Whether a check of this scope reads the file at `rel`: one of its projects, one outside
    /// every project that the change may have marked, or the Markdown of another project, which
    /// holds every block and every note.
    fn reads(&self, rel: &Path) -> bool {
        let Self::Some { keys, outside } = self else {
            return true;
        };
        rel.extension().is_some_and(|ext| ext == "md")
            || rel
                .ancestors()
                .skip(1)
                .any(|dir| keys.contains(&key_of(dir)))
            || *outside
    }

    fn is_empty(&self) -> bool {
        matches!(self, Self::Some { keys, outside: false } if keys.is_empty())
    }

    /// The projects of `copy` in this scope.
    fn projects<'a>(&self, copy: &'a Workspace) -> Vec<&'a crate::workspace::ProjectRef> {
        let mut projects = copy.local();
        if let Self::Some { keys, .. } = self {
            projects.retain(|project| keys.contains(&project.key));
        }
        projects
    }

    /// The markers outside every project, read only when the change may have brought one.
    fn stray_markers(&self, copy: &Workspace) -> Result<Vec<String>> {
        match self {
            Self::Some { outside: false, .. } => Ok(Vec::new()),
            _ => stray_markers(copy),
        }
    }
}

fn pre_commit(ws: &Workspace) -> Result<()> {
    // § gyhzk1qye.c@ewp9j
    let changes = git::changes(&ws.root, &["diff", "--cached"])?;
    let scope = timing::phase("find the projects of the change", || {
        Scope::of(ws, &changes, None)
    })?;
    if scope.is_empty() {
        return Ok(());
    }
    let staged: Vec<PathBuf> = changes
        .iter()
        .map(|change| PathBuf::from(change.new.as_str()))
        .collect();
    let index = timing::phase("write the index out", || {
        IndexTree::export(&ws.root, &scope)
    })?;
    let outcome = fix_and_check_index(ws, &index, &staged, &scope);
    timing::phase("remove the copy", || index.remove())?;
    match outcome? {
        Outcome::Passed => Ok(()),
        Outcome::Refused => {
            crate::cache::flush();
            std::process::exit(1)
        }
        Outcome::Warned(branch) => {
            let_through("pre-commit", &branch);
            Ok(())
        }
    }
}

/// Says why a commit whose check failed goes through on `branch`, which is not shared, `hook`
/// being the hook that let it.
fn let_through(hook: &str, branch: &str) {
    // § pga7yfvm9.e@grc8j
    println!(
        "\nThe branch `{branch}` is not shared: it is not the default branch and no remote-tracking ref bears its name. So `{hook}` reported each error as a warning and let the commit through, writing nothing `fix` rewrote. Once the branch is pushed, they block a commit, and `pre-push` refuses to update a shared branch with them."
    );
}

/// What the check of a commit came to: it passed, it refuses the commit, or it failed on a
/// branch that is not shared, which it names, and lets the commit through.
enum Outcome {
    Passed,
    Refused,
    Warned(String),
}

/// The outcome of a failed check: a warning on a branch that is not shared, else a refusal,
/// with the tag its error lines print.
fn failed(ws: &Workspace) -> Result<(Outcome, &'static str)> {
    // § pga7yfvm9.e@fj25g
    let dirs: Vec<&Path> = ws.local().iter().map(|p| p.dir.as_path()).collect();
    Ok(match crate::published::unshared(&ws.root, &dirs)? {
        Some(branch) => (Outcome::Warned(branch), "WRN"),
        None => (Outcome::Refused, "ERR"),
    })
}

/// Fixes the index copy, carries each rewrite into the index and the worktree, then checks
/// the copy: the tree the commit records.
fn fix_and_check_index(
    ws: &Workspace,
    index: &IndexTree,
    staged: &[PathBuf],
    scope: &Scope,
) -> Result<Outcome> {
    // § gyhzk1qye.d@9es4c
    let copy = index_workspace(ws, &index.dir)?;
    let unstaged = unstaged_projects(ws, &copy);
    if !unstaged.is_empty() {
        let (outcome, tag) = failed(ws)?;
        println!(
            "  {tag} {} carries a Silcrow block in the worktree but not in the index, so the commit would be checked without its project. Stage it, then commit.",
            unstaged.join(", ")
        );
        return Ok(outcome);
    }
    let (fixed, written) = timing::phase("fix the staged files", || {
        crate::out::held(|| fix_index(&copy, index, staged, scope))
    });
    let mut rewritten = match fixed {
        Ok(rewritten) => {
            crate::out::release(&written);
            rewritten
        }
        Err(e) => {
            // § pga7yfvm9.e@mvh2p
            let (outcome, _) = failed(ws)?;
            let Outcome::Warned(_) = outcome else {
                crate::out::release(&written);
                return Err(e);
            };
            let report = staged_report(ws, scope)?;
            println!("  WRN {e:#}");
            check::print_report(&report, false, None, true, &check::Owned::Off);
            return Ok(outcome);
            // § end pga7yfvm9.e
        }
    };
    rewritten.sort();
    rewritten.dedup();
    // § pga7yfvm9.b@33yzr
    let partial: Vec<String> = rewritten
        .iter()
        .filter(|rel| differs_from_index(&ws.root, rel))
        .map(|rel| rel.display().to_string())
        .collect();
    if !partial.is_empty() {
        let (outcome, tag) = failed(ws)?;
        println!(
            "  {tag} {} is partially staged and `silcrow fix` would rewrite it, so the hook writes nothing. Stage each whole, or run `silcrow fix` and stage what it wrote, then commit.",
            partial.join(", ")
        );
        return Ok(outcome);
    }
    // § end pga7yfvm9.b
    let mut report = timing::phase("check", || validate_copy(ws, &copy, scope))?;
    report.harness = staged_harness(ws, &copy, scope)?;
    report.errors.extend(scope.stray_markers(&copy)?);
    if !report.is_closed() {
        // § pga7yfvm9.a@yz2pk
        // A failed check writes nothing back: an id minted for a `+name` that a file left
        // out of the index also names would leave that file a pointer `fix` cannot resolve.
        let (outcome, _) = failed(ws)?;
        let warned = matches!(outcome, Outcome::Warned(_));
        // A commit let through records the index as staged, not as `fix` left the copy.
        let report = match warned {
            true => staged_report(ws, scope)?,
            false => report,
        };
        check::print_report(&report, false, None, warned, &check::Owned::Off);
        return Ok(outcome);
    }
    check::print_report(&report, false, None, false, &check::Owned::Off);
    crate::walk::forget();
    for rel in &rewritten {
        std::fs::copy(index.dir.join(rel), ws.root.join(rel))?;
    }
    restage(&ws.root, &rewritten)?;
    Ok(Outcome::Passed)
}

/// The check of the index as staged, exported again: `fix` may have rewritten the copy it ran on.
fn staged_report(ws: &Workspace, scope: &Scope) -> Result<check::CheckReport> {
    let index = IndexTree::export(&ws.root, scope)?;
    let copy = index_workspace(ws, &index.dir)?;
    let mut report = validate_copy(ws, &copy, scope)?;
    report.harness = staged_harness(ws, &copy, scope)?;
    report.errors.extend(scope.stray_markers(&copy)?);
    Ok(report)
}

/// Runs `fix` on the staged paths of each project of the index copy, and returns each path it
/// rewrote, relative to the copy.
fn fix_index(
    copy: &Workspace,
    index: &IndexTree,
    staged: &[PathBuf],
    scope: &Scope,
) -> Result<Vec<PathBuf>> {
    let mut rewritten = Vec::new();
    // § gyhzk1qye.g@59wts
    let projects: Vec<(&crate::workspace::ProjectRef, Option<Vec<PathBuf>>)> = scope
        .projects(copy)
        .into_iter()
        .map(|project| {
            // § j3m715h92.f@fw770
            let rel = project.dir.strip_prefix(&index.dir).unwrap_or(&project.dir);
            let mine: Vec<PathBuf> = staged
                .iter()
                .filter_map(|path| path.strip_prefix(rel).ok().map(Path::to_path_buf))
                .collect();
            (project, Some(mine))
        })
        .collect();
    // Projects that rewrite no decision note read nothing another writes: they run beside
    // each other, and each prints in project order what it would have printed alone.
    match (projects.len() > 1).then(|| resolve::independent_plans(copy, &projects)) {
        Some(Some(plans)) => {
            let runs = crate::par::map(
                projects.iter().zip(plans).collect(),
                |_| 1,
                |((project, mine), plan)| {
                    let mine = mine.as_deref().unwrap_or_default();
                    crate::out::held(|| resolve::resolve_planned(copy, project, mine, plan))
                },
            );
            for (paths, written) in runs {
                crate::out::release(&written);
                rewritten.extend(paths?);
            }
        }
        _ => {
            for (project, mine) in &projects {
                let mine = mine.as_deref().unwrap_or_default();
                rewritten.extend(resolve::resolve_staged(copy, project, mine)?);
            }
        }
    }
    // § end gyhzk1qye.g
    Ok(rewritten)
}

/// The workspace the index holds. The index keeps a nested repository as a gitlink or not at
/// all, so each external project is read from the worktree.
fn index_workspace(ws: &Workspace, dir: &Path) -> Result<Workspace> {
    // § gyhzk1qye.d@hx4fj
    let mut copy = Workspace::discover(dir)?;
    for project in ws.projects.iter().filter(|project| project.external) {
        if copy.get(&project.key).is_none() {
            copy.projects.push(project.clone());
        }
    }
    copy.projects.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(copy)
}

/// The check of a copy of the tree, each drifted pin's project named by its directory in the
/// worktree: the copy is gone once the hook returns, and its one `accept` call must run.
fn validate_copy(ws: &Workspace, copy: &Workspace, scope: &Scope) -> Result<check::CheckReport> {
    // § one k4b5m9ywj.c@8xpsn
    let mut report = check::validate(copy, &scope.projects(copy), true)?;
    for pin in report.pins.values_mut() {
        if let Ok(rel) = pin.dir.strip_prefix(&copy.root) {
            // `join` of an empty path would end the root with a separator.
            if !rel.as_os_str().is_empty() {
                pin.dir = ws.root.join(rel);
            } else {
                pin.dir = ws.root.clone();
            }
        }
    }
    // A harness finding names its file by its path, which reads as `check` prints it in the
    // worktree rather than as the copy's.
    let (copy_root, root) = (
        copy.root.display().to_string(),
        ws.root.display().to_string(),
    );
    for text in report.harness.iter_mut().chain(report.warnings.iter_mut()) {
        *text = text.replace(&copy_root, &root);
    }
    Ok(report)
}

/// The `AGENTS.md` of each project of the worktree that the index does not hold as a project.
fn unstaged_projects(ws: &Workspace, copy: &Workspace) -> Vec<String> {
    // § pga7yfvm9.g@w9nxy
    ws.local()
        .into_iter()
        .filter(|project| copy.get(&project.key).is_none_or(|staged| staged.external))
        .map(|project| {
            crate::workspace::in_workspace(&project.key, Path::new("AGENTS.md"))
                .display()
                .to_string()
        })
        .collect()
}

/// The versioned harness of the index that differs from what this binary writes, each named by
/// its path in the workspace: unstaged when the worktree holds it as this binary writes it.
fn staged_harness(ws: &Workspace, copy: &Workspace, scope: &Scope) -> Result<Vec<String>> {
    // § gyhzk1qye.d@a0qb4
    let versioned =
        |root: &Path, projects: Vec<&crate::workspace::ProjectRef>| -> Result<Vec<PathBuf>> {
            let mut out = Vec::new();
            for project in projects {
                if let Some(d) = crate::harness::project_drift(&project.dir)? {
                    out.push(d.path);
                }
            }
            Ok(out
                .into_iter()
                .map(|path| path.strip_prefix(root).unwrap_or(&path).to_path_buf())
                .collect())
        };
    let worktree = versioned(&ws.root, scope.projects(ws))?;
    Ok(versioned(&copy.root, scope.projects(copy))?
        .into_iter()
        .map(|rel| {
            if !worktree.contains(&rel) {
                format!(
                    "{} is not staged as `silcrow install` wrote it. Stage it, with `git add -f` when git ignores it.",
                    rel.display()
                )
            } else if crate::side::exists(copy.root.join(&rel)) {
                format!(
                    "{} differs from this binary. Run `silcrow install`, then stage it.",
                    rel.display()
                )
            } else {
                format!(
                    "{} is missing. Run `silcrow install`, then stage it.",
                    rel.display()
                )
            }
        })
        .collect())
}

/// Each marker or end in a file outside every project, which no project checks. A workspace
/// with no project has Silcrow installed nowhere, so it has none.
pub fn stray_markers(ws: &Workspace) -> Result<Vec<String>> {
    // § r4dndth75.e@td5ep
    let mut out = Vec::new();
    if ws.projects.is_empty() {
        return Ok(out);
    }
    for path in crate::walk::files_outside_projects(&ws.root)? {
        let text = crate::side::read_to_string(&path)
            .with_context(|| format!("read {}", path.display()))?;
        if !text.contains('§') {
            continue;
        }
        let dialect = crate::marker::Dialect::of(&path);
        let fenced = crate::marker::fenced_lines(dialect.is_markdown(), &text);
        let rel = path.strip_prefix(&ws.root).unwrap_or(&path);
        for (idx, line) in text.lines().enumerate() {
            let line = line.trim();
            if fenced[idx] || !crate::marker::opens_like_a_marker(line) || !dialect.opens_with(line)
            {
                continue;
            }
            out.push(format!(
                "{}:{}: `{line}` is in a file outside every project, so no project checks it. Move it into a project, or give its directory, or one above it, an `AGENTS.md` with a Silcrow block.",
                rel.display(),
                idx + 1
            ));
        }
    }
    Ok(out)
}

/// Whether the worktree holds `rel` with content the index does not: a partially staged file.
fn differs_from_index(root: &Path, rel: &Path) -> bool {
    !git::ok(root, &["diff", "--quiet", "--", &rel.to_string_lossy()])
}

/// The index, or the tree of a commit, written out beside the repository and read through the
/// same git directory, so the default branch resolves as from the worktree and every file of it
/// reads as tracked.
struct IndexTree {
    dir: PathBuf,
}

impl IndexTree {
    fn export(root: &Path, scope: &Scope) -> Result<Self> {
        let git_dir = git::run(root, &["rev-parse", "--absolute-git-dir"])?;
        let dir = PathBuf::from(&git_dir).join("silcrow-index");
        write_index(root, &dir, true, scope)?;
        crate::walk::forget();
        // § faq86xmas.f@fs4jc
        if std::env::var_os("SILCROW_CACHE_VERIFY").is_some() {
            let full = PathBuf::from(&git_dir).join("silcrow-index-full");
            write_index(root, &full, false, scope)?;
            let (fast, mut all) = (tree_of(&dir)?, tree_of(&full)?);
            all.retain(|rel, _| scope.reads(rel));
            std::fs::remove_dir_all(&full)?;
            if fast != all {
                bail!(
                    "the index written from the worktree differs from the index git writes at {}",
                    dir.display()
                );
            }
        }
        // § end faq86xmas.f
        std::fs::write(dir.join(".git"), format!("gitdir: {git_dir}\n"))?;
        Ok(Self { dir })
    }

    /// The tree `rev` commits, written out as the index is.
    fn commit(root: &Path, rev: &str, scope: &Scope) -> Result<Self> {
        let git_dir = git::run(root, &["rev-parse", "--absolute-git-dir"])?;
        let dir = PathBuf::from(&git_dir)
            .join(format!("silcrow-commit-{}", crate::published::short(rev)));
        if crate::side::exists(&dir) {
            remove_tree(&dir)?;
        }
        crate::published::write_blobs(root, rev, &dir, &|rel| scope.reads(rel))?;
        crate::walk::forget();
        std::fs::write(dir.join(".git"), format!("gitdir: {git_dir}\n"))?;
        Ok(Self { dir })
    }

    fn remove(&self) -> Result<()> {
        crate::walk::forget();
        remove_tree(&self.dir)
    }
}

/// Writes the index as a tree at `dir`. With `from_worktree`, a staged file the worktree holds
/// as staged is copied from it, and git writes the rest.
fn write_index(root: &Path, dir: &Path, from_worktree: bool, scope: &Scope) -> Result<()> {
    if crate::side::exists(dir) {
        remove_tree(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    let prefix = format!("--prefix={}/", dir.display());
    let rest = match from_worktree {
        true => cloned_from_worktree(root, dir, scope),
        false => None,
    };
    match rest {
        Some(rest) if rest.is_empty() => Ok(()),
        Some(rest) => {
            let args = ["checkout-index", "--force", &prefix, "-z", "--stdin"];
            git::feed(root, &args, (rest.join("\0") + "\0").as_bytes())
        }
        None => git::run(root, &["checkout-index", "--force", &prefix, "--all"]).map(drop),
    }
}

/// Removes the tree at `dir`, its files on every core, then its directories, deepest first.
fn remove_tree(dir: &Path) -> Result<()> {
    let mut files = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    let mut at = 0;
    while at < dirs.len() {
        for item in crate::side::read_dir(&dirs[at])? {
            let item = item?;
            match item.file_type()?.is_dir() {
                true => dirs.push(item.path()),
                false => files.push(item.path()),
            }
        }
        at += 1;
    }
    for removed in crate::par::map_many(files, std::fs::remove_file) {
        removed?;
    }
    for dir in dirs.iter().rev() {
        std::fs::remove_dir(dir)?;
    }
    Ok(())
}

/// Every file and link under `dir`, by its path, with its bytes or target and whether it runs.
fn tree_of(dir: &Path) -> Result<std::collections::BTreeMap<PathBuf, (Vec<u8>, bool)>> {
    let mut out = std::collections::BTreeMap::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(at) = dirs.pop() {
        for item in crate::side::read_dir(&at)? {
            let path = item?.path();
            let meta = std::fs::symlink_metadata(&path)?;
            let rel = path.strip_prefix(dir).unwrap_or(&path).to_path_buf();
            if meta.is_dir() {
                dirs.push(path);
            } else if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path)?;
                out.insert(rel, (target.to_string_lossy().as_bytes().to_vec(), false));
            } else {
                out.insert(rel, (crate::side::read(&path)?, runs(&meta)));
            }
        }
    }
    Ok(out)
}

/// Copies into `dir` each staged file whose worktree bytes are its staged blob, checked on the
/// copy itself, and returns the paths git has to write: every other entry of the index. None
/// when the index cannot be read this way, which a full export then covers: a conflict, a
/// sparse checkout, or a repository whose objects are not named by SHA-1.
fn cloned_from_worktree(root: &Path, dir: &Path, scope: &Scope) -> Option<Vec<String>> {
    // § pga7yfvm9@56q44
    let format = git::run(root, &["rev-parse", "--show-object-format"]).ok()?;
    let sparse = git::run(root, &["config", "--bool", "core.sparseCheckout"]).ok();
    if format != "sha1" || sparse.as_deref() == Some("true") {
        return None;
    }
    let mut entries = git::staged(root).ok()?;
    entries.retain(|(_, path)| scope.reads(Path::new(path.as_str())));
    // A name that is not UTF-8 reads with a replacement character, and only git can write it.
    let unread = |path: &git::TopPath| path.as_str().contains('\u{fffd}');
    if entries
        .iter()
        .any(|([_, _, stage], path)| stage != "0" || unread(path))
    {
        return None;
    }
    let copied = crate::par::map_many(entries, |([mode, blob, _], path)| {
        let path = path.as_str();
        let same = matches!(mode.as_str(), "100644" | "100755")
            && copy_if_staged(&root.join(path), &dir.join(path), &blob, mode == "100755");
        (!same).then(|| path.to_string())
    });
    Some(copied.into_iter().flatten().collect())
}

/// Copies the regular file `from` to `to` and keeps the copy only when it holds the blob `blob`
/// with the executable bit `executable`, as git would write it.
fn copy_if_staged(from: &Path, to: &Path, blob: &str, executable: bool) -> bool {
    let regular = std::fs::symlink_metadata(from).is_ok_and(|m| m.file_type().is_file());
    let copied = regular
        && to
            .parent()
            .is_some_and(|p| std::fs::create_dir_all(p).is_ok())
        && std::fs::copy(from, to).is_ok();
    if !copied {
        return false;
    }
    let held = crate::side::read(to).is_ok_and(|bytes| crate::workspace::blob_id(&bytes) == blob);
    let mode = crate::side::metadata(to).is_ok_and(|m| runs(&m) == executable);
    if held && mode {
        return true;
    }
    let _ = std::fs::remove_file(to);
    false
}

#[cfg(unix)]
fn runs(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn runs(_: &std::fs::Metadata) -> bool {
    false
}

fn restage(root: &Path, paths: &[PathBuf]) -> Result<()> {
    for rel in paths {
        git::run(root, &["add", "--", &rel.to_string_lossy()])?;
    }
    Ok(())
}

fn post_merge(ws: &Workspace, args: &[String]) -> Result<()> {
    eprintln!("silcrow: post-merge semantic collision check");
    // A squash merge records no commit: what it merged is the index the next commit records.
    let squash = args.first().is_some_and(|flag| flag == "1");
    // `git merge` leaves the commit it started from in `ORIG_HEAD`.
    let before = git::run(&ws.root, &["rev-parse", "--verify", "-q", "ORIG_HEAD"]).ok();
    let scope = match (squash, before) {
        (true, _) => Scope::of(ws, &git::changes(&ws.root, &["diff", "--cached"])?, None)?,
        (false, before) => Scope::since(ws, before.as_deref())?,
    };
    let mut report = match squash {
        true => {
            let report = tree_report(ws, IndexTree::export(&ws.root, &scope)?, &scope)?;
            // As in `pre_merge_commit`: the export left the index's stat data naming the copy.
            git::output(&ws.root, &["update-index", "-q", "--refresh"])?;
            report
        }
        false => commit_report(ws, "HEAD", &scope)?,
    };
    // § dveb6b5vj@dpfxg
    let merge_report = crate::merge::parent_conflicts(ws)?;
    report.errors.extend(merge_report.errors);
    report.warnings.extend(merge_report.warnings);
    // § end dveb6b5vj
    // § gyhzk1qye.e@t6jx1
    if !check::print_report(&report, false, None, false, &check::Owned::Off) {
        crate::cache::flush();
        std::process::exit(1);
    }
    // § end gyhzk1qye.e
    Ok(())
}

fn post_rewrite(ws: &Workspace, args: &[String]) -> Result<()> {
    // § rwvvdms6f@xmrf5
    let before = rewritten_commit(
        &ws.root,
        args.first().map(String::as_str),
        &mut std::io::stdin().lock(),
    )?;
    let scope = Scope::since(ws, before.as_deref())?;
    let mut report = commit_report(ws, "HEAD", &scope)?;
    for project in scope.projects(ws) {
        let (genealogy_errors, genealogy_warnings) =
            verify_rewrite_genealogy(&project.dir, before.as_deref())?;
        report.errors.extend(genealogy_errors);
        report.warnings.extend(genealogy_warnings);
    }
    // § gyhzk1qye.e@dmxrn
    if !check::print_report(&report, false, None, false, &check::Owned::Off) {
        crate::cache::flush();
        std::process::exit(1);
    }
    // § end gyhzk1qye.e
    Ok(())
}

/// The commit a rewrite replaced: the old commit git passes on stdin for an amend, which leaves
/// `ORIG_HEAD` where an earlier command put it, else `ORIG_HEAD`, which a rebase sets.
fn rewritten_commit(
    root: &Path,
    kind: Option<&str>,
    stdin: &mut dyn std::io::BufRead,
) -> Result<Option<String>> {
    // § rwvvdms6f@0k36t
    if kind == Some("amend") {
        let mut line = String::new();
        stdin.read_line(&mut line)?;
        let Some(old) = line.split_whitespace().next() else {
            bail!("post-rewrite after an amend got no `<old> <new>` line on stdin");
        };
        return Ok(Some(old.to_string()));
    }
    Ok(git::run(root, &["rev-parse", "--verify", "-q", "ORIG_HEAD"]).ok())
}

const GENEALOGY_CAP: usize = 50;

fn verify_rewrite_genealogy(
    root: &Path,
    before: Option<&str>,
) -> Result<(Vec<String>, Vec<String>)> {
    let scan = parse::scan_root(root)?;
    let live: Vec<(String, PathBuf)> = scan
        .laws
        .iter()
        .filter(|law| !hash::is_provisional_id(&law.id))
        .map(|law| (law.id.clone(), law.loc.path.clone()))
        .collect();
    let (changed, existed_before) = match before {
        Some(before) => (
            rewrite_changed_paths(root, before)?,
            pre_rewrite_law_ids(root, before)?,
        ),
        None => (BTreeSet::new(), BTreeSet::new()),
    };
    let (ids, capped) = select_genealogy_ids(&live, &changed, GENEALOGY_CAP);
    let (errors, mut warnings) = if ids.is_empty() {
        (Vec::new(), Vec::new())
    } else {
        log::genealogy_check(root, &ids, &existed_before)
    };
    warnings.extend(capped);
    Ok((errors, warnings))
}

fn rewrite_changed_paths(root: &Path, before: &str) -> Result<BTreeSet<PathBuf>> {
    let here = crate::published::locate(root, "HEAD")?.here;
    let changes = git::changes(root, &["diff", before, "HEAD"]).unwrap_or_default();
    let paths = changes.iter().filter_map(|change| change.new.under(&here));
    Ok(paths.collect())
}

fn pre_rewrite_law_ids(root: &Path, before: &str) -> Result<BTreeSet<String>> {
    let commit = format!("{before}^{{commit}}");
    if !git::ok(root, &["rev-parse", "--verify", "--quiet", &commit]) {
        return Ok(BTreeSet::new());
    }
    // The historical note reader locates the project at that commit and walks blobs by id.
    Ok(crate::published::at(root, before)?
        .laws()
        .iter()
        .filter(|law| !hash::is_provisional_id(&law.id))
        .map(|law| law.id.clone())
        .collect())
}

/// Every live law under the cap, else only the laws of changed notes, with a warning that
/// names the cap and how many laws went unverified.
fn select_genealogy_ids(
    live: &[(String, PathBuf)],
    changed: &BTreeSet<PathBuf>,
    cap: usize,
) -> (Vec<String>, Option<String>) {
    if live.len() < cap {
        return (live.iter().map(|(id, _)| id.clone()).collect(), None);
    }
    let ids: Vec<String> = live
        .iter()
        .filter(|(_, path)| changed.contains(path))
        .map(|(id, _)| id.clone())
        .collect();
    let skipped = live.len() - ids.len();
    let warning = (skipped > 0).then(|| {
        format!(
            "genealogy: {} live laws reach GENEALOGY_CAP ({cap}): verified the {} in changed notes, skipped {skipped}",
            live.len(),
            ids.len()
        )
    });
    (ids, warning)
}

pub fn script(root: &Path, event: &str) -> String {
    // § gyhzk1qye.c@dzjtd
    // Git runs a hook from the root of the worktree that commits, so the script names no
    // path and every linked worktree shares it.
    if is_silcrow_repo(root) {
        // § vz45j4qce@rar4w
        format!("#!/bin/sh\nset -e\nexec cargo run -q -- hook {event} \"$@\"\n")
    } else {
        format!("#!/bin/sh\nset -e\nexec silcrow hook {} \"$@\"\n", event)
    }
}

/// The hooks directory git runs for the worktree at `root`, `None` when `root` has no `.git` or
/// is the index tree a hook writes inside the git directory. A linked worktree's `.git` is a
/// file, and its hooks are those of the common git directory.
pub fn hooks_dir(root: &Path) -> Result<Option<PathBuf>> {
    // § gyhzk1qye.a@gx55s
    let dot_git = root.join(".git");
    if !crate::side::exists(&dot_git) {
        return Ok(None);
    }
    if crate::side::is_file(&dot_git) {
        let link = crate::side::read_to_string(&dot_git)?;
        // § gyhzk1qye.b@vh7k3
        let Some(git_dir) = link.trim().strip_prefix("gitdir: ") else {
            bail!(
                "{} is a file that names no `gitdir:`, so its hooks cannot be found",
                dot_git.display()
            );
        };
        // § end gyhzk1qye.b
        if root.starts_with(git_dir) {
            return Ok(None);
        }
        let path = PathBuf::from(git::run(root, &["rev-parse", "--git-path", "hooks"])?);
        return Ok(Some(if path.is_absolute() {
            path
        } else {
            root.join(path)
        }));
    }
    let configured = git::once(root, &["config", "--get", "core.hooksPath"]).unwrap_or_default();
    if configured.is_empty() {
        return Ok(Some(dot_git.join("hooks")));
    }
    let path = PathBuf::from(configured);
    Ok(Some(if path.is_absolute() {
        path
    } else {
        root.join(path)
    }))
}

const EVENTS: [&str; 5] = [
    "pre-commit",
    "post-merge",
    "post-rewrite",
    "pre-merge-commit",
    "pre-push",
];

/// The events an older release wrote a hook for and this binary runs none of.
const RETIRED: [&str; 1] = ["commit-msg"];

/// Each hook of a retired event whose script an older release of Silcrow wrote.
fn retired_ours(dir: &Path) -> Vec<PathBuf> {
    // § nvvzsjhp1.f@0jcmb
    RETIRED
        .iter()
        .map(|event| dir.join(event))
        .filter(|path| {
            let event = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            crate::side::read_to_string(path).is_ok_and(|text| is_ours(&text, event))
        })
        .collect()
}

/// Whether `path` names the hook of an event this binary runs none of.
pub fn is_retired(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| RETIRED.contains(&name))
}

/// What manages the git hooks of the repository at `root`, if anything does: a `core.hooksPath`,
/// a `hook.*` git config entry, or a file of the hooks directory that a hook manager wrote and
/// that is not the copy of the git template. Silcrow then writes no hook of its own.
pub fn hook_manager(root: &Path) -> Result<Option<String>> {
    // § nvvzsjhp1.e@pyspb
    let path = git::once(root, &["config", "--get", "core.hooksPath"]).unwrap_or_default();
    if !path.is_empty() {
        return Ok(Some(format!("`core.hooksPath` ({path})")));
    }
    let entry = git::run(root, &["config", "--get-regexp", r"^hook\."]).unwrap_or_default();
    if let Some(name) = entry.split_whitespace().next() {
        return Ok(Some(format!("the git config entry `{name}`")));
    }
    let Some(dir) = hooks_dir(root)? else {
        return Ok(None);
    };
    let Ok(entries) = crate::side::read_dir(&dir) else {
        return Ok(None);
    };
    let mut hooks: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            crate::side::is_file(path) && path.extension().is_none_or(|ext| ext != "sample")
        })
        .collect();
    hooks.sort();
    Ok(hooks.into_iter().find_map(|path| {
        if template_copy(root, &path).is_some() {
            return None;
        }
        let tool = manager_wrote(&crate::side::read(&path).ok()?)?;
        let shown = path.strip_prefix(root).unwrap_or(&path);
        Some(format!("{tool} (`{}`)", shown.display()))
    }))
}

/// The hook manager that wrote a hook whose text is `text`, among those Silcrow knows.
fn manager_wrote(text: &[u8]) -> Option<&'static str> {
    // § nvvzsjhp1.c@dq9ck
    let text = String::from_utf8_lossy(text);
    [
        ("\"${HK:-1}\"", "hk"),
        ("husky", "husky"),
        ("lefthook", "lefthook"),
        ("pre-commit.com", "pre-commit"),
        ("pre_commit", "pre-commit"),
    ]
    .into_iter()
    .find(|(needle, _)| text.contains(needle))
    .map(|(_, tool)| tool)
}

/// The line `silcrow hook <event> "$@"` to add where a manager runs the hook of `event`.
pub fn call_line(root: &Path, event: &str) -> String {
    let script = script(root, event);
    let exec = script.lines().last().unwrap_or_default();
    exec.replacen("exec ", "", 1)
}

/// Whether `text` is a script some Silcrow writes for `event`, whatever its build and its
/// repository path, so `install` may overwrite it.
fn is_ours(text: &str, event: &str) -> bool {
    let event = regex::escape(event);
    regex::Regex::new(&format!(
        r#"^#!/bin/sh\nset -e\n(?:cd '[^'\n]*' && )?exec (?:silcrow|cargo run -q --) hook {event} "\$@"\n$"#
    ))
    .expect("hook script regex")
    .is_match(text)
}

/// The state of the hook of `event` against what this binary writes.
enum HookState {
    Current,
    Write(Option<String>),
    /// A file Silcrow did not write: it is never read, overwritten or counted as installed.
    Foreign,
}

/// Whether git runs the file at `path`: on Unix, only when it is executable.
fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        crate::side::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        true
    }
}

fn hook_state(root: &Path, path: &Path, event: &str) -> HookState {
    // § nvvzsjhp1.b@swqcy
    match crate::side::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => HookState::Write(None),
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(old) if old == script(root, event) && executable(path) => HookState::Current,
            Ok(old) if is_ours(&old, event) => HookState::Write(Some(old)),
            _ => HookState::Foreign,
        },
        Err(_) => HookState::Foreign,
    }
}

/// Hooks whose script differs from the one this binary writes, each with the line
/// `silcrow hook <event> "$@"` to add to it when another tool wrote it.
pub fn drift(root: &Path) -> Result<Vec<(PathBuf, Option<String>)>> {
    // § gyhzk1qye.a@05t8w
    let Some(dir) = hooks_dir(root)? else {
        return Ok(Vec::new());
    };
    let mut out: Vec<(PathBuf, Option<String>)> = EVENTS
        .iter()
        .filter_map(|event| {
            let path = dir.join(event);
            match hook_state(root, &path, event) {
                HookState::Current => None,
                HookState::Write(_) => Some((path, None)),
                HookState::Foreign => Some((path, Some(call_line(root, event)))),
            }
        })
        .collect();
    out.extend(retired_ours(&dir).into_iter().map(|path| (path, None)));
    Ok(out)
}

/// Hooks whose script is the one this binary writes, so `eject` may delete them.
pub fn installed(root: &Path) -> Result<Vec<PathBuf>> {
    let Some(dir) = hooks_dir(root)? else {
        return Ok(Vec::new());
    };
    let mut out: Vec<PathBuf> = EVENTS
        .iter()
        .map(|event| (dir.join(event), script(root, event)))
        .filter(|(path, body)| {
            crate::side::read_to_string(path).ok().as_deref() == Some(body.as_str())
        })
        .map(|(path, _)| path)
        .collect();
    out.extend(retired_ours(&dir));
    Ok(out)
}

/// Where a hook Silcrow did not write came from, and what to do with it: the copy of the git
/// template `git init` made, which a person may delete. The file of a hook manager names that
/// manager through `hook_manager`.
pub fn foreign_origin(root: &Path, path: &Path) -> Option<String> {
    // § nvvzsjhp1.c@pwfgn
    let template = template_copy(root, path)?;
    Some(format!(
        "it is the copy of `{}` that `git init` made from your git template, not a hook of this repository: delete it and run `silcrow install` again to write Silcrow's, or add the line to keep both",
        template.display()
    ))
}

/// The hook of the git template that the file at `path` is the copy of, byte for byte.
fn template_copy(root: &Path, path: &Path) -> Option<PathBuf> {
    let text = crate::side::read(path).ok()?;
    let template = template_dir(root)?.join("hooks").join(path.file_name()?);
    (crate::side::read(&template).ok()? == text).then_some(template)
}

/// The template directory `git init` copies hooks from: `GIT_TEMPLATE_DIR`, else
/// `init.templateDir`, a leading `~/` read from `HOME`.
fn template_dir(root: &Path) -> Option<PathBuf> {
    let dir = match std::env::var("GIT_TEMPLATE_DIR") {
        Ok(dir) if !dir.is_empty() => dir,
        _ => git::once(root, &["config", "--get", "init.templateDir"])
            .filter(|dir| !dir.is_empty())?,
    };
    Some(match dir.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME")?).join(rest),
        None => PathBuf::from(dir),
    })
}

/// Fails on each hook another tool wrote, naming the line to add to it.
fn refuse_foreign(root: &Path) -> Result<()> {
    // § nvvzsjhp1.b@w54j1
    let foreign: Vec<String> = drift(root)?
        .into_iter()
        .filter_map(|(path, line)| {
            let line = line?;
            Some(match foreign_origin(root, &path) {
                Some(origin) => format!("  {}: {origin}, `{line}`", path.display()),
                None => format!("  {}: add `{line}` to it", path.display()),
            })
        })
        .collect();
    if !foreign.is_empty() {
        bail!(
            "another tool wrote these git hooks, so `silcrow install` leaves them, writes the others, and does not count them as installed. Silcrow does not read them: add the line to each to run Silcrow there, and let `silcrow check --all` in CI be the gate:\n{}",
            foreign.join("\n")
        );
    }
    Ok(())
}

/// The main checkout of the repository when `root` is a linked worktree, whose git directory is
/// not the common one every worktree shares.
pub fn main_checkout(root: &Path) -> Result<Option<PathBuf>> {
    // § nvvzsjhp1.d@7x03k
    if !crate::side::is_file(root.join(".git")) {
        return Ok(None);
    }
    let dirs = git::run(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
        ],
    )?;
    let Some((own, common)) = dirs.split_once('\n') else {
        bail!(
            "git rev-parse names no common git directory for {}",
            root.display()
        );
    };
    if own.trim() == common.trim() {
        return Ok(None);
    }
    let list = git::run(root, &["worktree", "list", "--porcelain"])?;
    let Some(main) = list
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("worktree "))
    else {
        bail!(
            "git worktree list names no main checkout for {}",
            root.display()
        );
    };
    Ok(Some(PathBuf::from(main)))
}

/// Writes each hook that is missing or Silcrow's own, then fails on each hook another tool
/// wrote. A linked worktree leaves the hooks it shares to the main checkout.
pub fn install(root: &Path, dry_run: bool) -> Result<()> {
    // § gyhzk1qye.c@xhn7z
    let Some(dir) = hooks_dir(root)? else {
        return Ok(());
    };
    // § nvvzsjhp1.d@nmdv9
    if let Some(main) = main_checkout(root)? {
        eprintln!(
            "install writes no git hook here: this is a linked worktree, which runs the hooks of the main checkout {}. Run `silcrow install` there to write them.",
            main.display()
        );
        return Ok(());
    }
    // § end nvvzsjhp1.d
    // § nvvzsjhp1.f@ps03b
    for path in retired_ours(&dir) {
        let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        eprintln!(
            "  {} {}",
            crate::out::step(dry_run, "DELETE"),
            path.display()
        );
        crate::write::remove(&[rel], root, dry_run)?;
    }
    // § end nvvzsjhp1.f
    // § nvvzsjhp1.e@0qqwj
    if let Some(manager) = hook_manager(root)? {
        let lines: Vec<String> = EVENTS
            .iter()
            .filter(|event| {
                !matches!(
                    hook_state(root, &dir.join(event), event),
                    HookState::Current
                )
            })
            .map(|event| format!("  {event}: {}", call_line(root, event)))
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        bail!(
            "{manager} manages this repository's git hooks, so `silcrow install` writes none of its own. Add each line to the hook of its event where {manager} runs it, and let `silcrow check --all` in CI be the gate:\n{}",
            lines.join("\n")
        );
    }
    // § end nvvzsjhp1.e
    for event in EVENTS {
        // § nvvzsjhp1.a@kk2fd
        let path = dir.join(event);
        let HookState::Write(old) = hook_state(root, &path, event) else {
            continue;
        };
        let body = script(root, event);
        crate::harness::write_file(
            root,
            &path,
            old.as_deref().unwrap_or_default(),
            &body,
            dry_run,
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if !dry_run {
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    refuse_foreign(root)
}

/// The Silcrow repository: a workspace whose root `Cargo.toml` names the package `silcrow`.
pub fn is_silcrow_repo(root: &Path) -> bool {
    // § vz45j4qce.a@ndk00
    crate::side::read_to_string(root.join("Cargo.toml"))
        .is_ok_and(|t| t.lines().any(|line| line.trim() == "name = \"silcrow\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_hook_script_uses_cargo_run() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), "name = \"silcrow\"\n").unwrap();
        let s = script(dir.path(), "pre-commit");
        assert!(s.contains("cargo run -q -- hook pre-commit"));
    }

    fn scratch_git(dir: &Path) -> impl Fn(&[&str]) -> String + '_ {
        move |args: &[&str]| {
            let out = crate::test_git()
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args([
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(args)
                .current_dir(dir)
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
    }

    #[test]
    fn an_amend_is_compared_against_the_commit_it_replaced_not_a_stale_orig_head() {
        let dir = tempfile::tempdir().unwrap();
        let git = scratch_git(dir.path());
        let write = |rel: &str, text: &str| {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        git(&["init", "-q"]);
        write("a.md", "a\n");
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "a"]);
        write("b.md", "b\n");
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "b"]);
        git(&["reset", "-q", "--soft", "HEAD~1"]);
        git(&["commit", "-q", "-m", "b again"]);
        let replaced = git(&["rev-parse", "HEAD"]);
        write("c.md", "c\n");
        git(&["add", "."]);
        git(&["commit", "-q", "--amend", "-m", "b and c"]);
        let stale = git(&["rev-parse", "ORIG_HEAD"]);
        assert_ne!(stale, replaced);
        let new = git(&["rev-parse", "HEAD"]);
        let stdin = format!("{replaced} {new}\n");
        let before = rewritten_commit(dir.path(), Some("amend"), &mut stdin.as_bytes())
            .unwrap()
            .unwrap();
        assert_eq!(before, replaced);
        assert_eq!(
            rewrite_changed_paths(dir.path(), &before).unwrap(),
            BTreeSet::from([PathBuf::from("c.md")])
        );
        assert_eq!(
            rewritten_commit(dir.path(), Some("rebase"), &mut "".as_bytes()).unwrap(),
            Some(stale)
        );
        assert!(rewritten_commit(dir.path(), Some("amend"), &mut "".as_bytes()).is_err());
    }

    /// A rewrite whose replaced commit held the project in another directory reads the laws
    /// that commit held there, so their genealogy is still verified.
    #[test]
    fn the_laws_before_a_rewrite_are_read_where_the_replaced_commit_held_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let git = scratch_git(dir.path());
        let write = |rel: &str, text: &str| {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        git(&["init", "-q"]);
        write(
            "old/AGENTS.md",
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        );
        write(
            "old/docs/decisions/n.md",
            "# N\n\n**§ <a id=\"k7m2x9p4a\">k7m2x9p4a</a> A law.**\n",
        );
        // A note name can span lines even though a cat-file batch request cannot.
        #[cfg(unix)]
        write(
            "old/docs/decisions/a\nb.md",
            "# Other\n\n**§ <a id=\"c2ptr2t4v\">c2ptr2t4v</a> A second law.**\n",
        );
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "init"]);
        let before = git(&["rev-parse", "HEAD"]);
        git(&["mv", "old", "new"]);
        git(&["commit", "-q", "-m", "move"]);
        let ids = pre_rewrite_law_ids(&dir.path().join("new"), &before).unwrap();
        let expected = BTreeSet::from([
            "k7m2x9p4a".to_string(),
            #[cfg(unix)]
            "c2ptr2t4v".to_string(),
        ]);
        assert_eq!(ids, expected);

        // At the cap only changed notes are checked. Their paths must match the scan.
        #[cfg(unix)]
        {
            let moved = git(&["rev-parse", "HEAD"]);
            write(
                "new/docs/decisions/a\nb.md",
                "# Changed\n\n**§ <a id=\"c2ptr2t4v\">c2ptr2t4v</a> A second law.**\n",
            );
            git(&["commit", "-qam", "change note"]);
            let project = dir.path().join("new");
            let changed = rewrite_changed_paths(&project, &moved).unwrap();
            let live = [
                (
                    "k7m2x9p4a".to_string(),
                    PathBuf::from("docs/decisions/n.md"),
                ),
                (
                    "c2ptr2t4v".to_string(),
                    PathBuf::from("docs/decisions/a\nb.md"),
                ),
            ];
            assert_eq!(
                select_genealogy_ids(&live, &changed, live.len()).0,
                ["c2ptr2t4v"]
            );
        }
    }

    #[test]
    fn a_script_silcrow_writes_is_ours_in_every_build_and_path() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let ours = script(root, "pre-commit");
        assert!(is_ours(&ours, "pre-commit"));
        assert!(!is_ours(&ours, "post-merge"));
        assert!(is_ours(
            "#!/bin/sh\nset -e\ncd '/x y' && exec cargo run -q -- hook pre-commit \"$@\"\n",
            "pre-commit"
        ));
        assert!(!is_ours(
            "#!/bin/sh\nset -e\nexec silcrow hook pre-commit \"$@\"\nnpx lint-staged\n",
            "pre-commit"
        ));
    }

    #[test]
    fn select_genealogy_ids_uses_all_when_small() {
        let live = vec![
            ("aaaaaaaab".into(), PathBuf::from("docs/decisions/a.md")),
            ("bbbbbbbbc".into(), PathBuf::from("docs/decisions/b.md")),
        ];
        let changed = BTreeSet::from([PathBuf::from("docs/decisions/a.md")]);
        let (ids, capped) = select_genealogy_ids(&live, &changed, 50);
        assert_eq!(ids.len(), 2);
        assert!(capped.is_none());
    }

    #[test]
    fn select_genealogy_ids_samples_changed_when_large() {
        let mut live = Vec::new();
        for i in 0..60 {
            live.push((
                format!("id{i:07}"),
                PathBuf::from(format!("docs/decisions/f{i}.md")),
            ));
        }
        let changed = BTreeSet::from([
            PathBuf::from("docs/decisions/f0.md"),
            PathBuf::from("docs/decisions/f59.md"),
        ]);
        let (ids, capped) = select_genealogy_ids(&live, &changed, 50);
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"id0000000".to_string()));
        assert!(ids.contains(&"id0000059".to_string()));
        let warning = capped.expect("a capped run warns");
        assert!(warning.contains("GENEALOGY_CAP (50)"), "{warning}");
        assert!(warning.contains("skipped 58"), "{warning}");
    }
}
