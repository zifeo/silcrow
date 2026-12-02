use anyhow::{bail, Context, Result};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::check;
use crate::hash;
use crate::log;
use crate::parse;
use crate::resolve;
use crate::workspace::Workspace;

/// Hooks belong to the workspace: each event runs on every project that is not external.
pub fn run(ws: &Workspace, event: &str, args: &[String]) -> Result<()> {
    // § smn8drkh4.b@2wqm7
    match event {
        "pre-commit" => pre_commit(ws),
        "post-merge" => post_merge(ws),
        "post-rewrite" => post_rewrite(ws, args),
        // § one hqv22s05t.g@pw8jg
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
    // § kehczgymw.a@mvsc6
    let index = IndexTree::export(&ws.root)?;
    let outcome = check_index(ws, &index);
    index.remove()?;
    // Git read the copy as the worktree of this index, so its stat data names the copy:
    // `git merge --abort` refuses a stale index.
    crate::workspace::git(&ws.root)
        .args(["update-index", "-q", "--refresh"])
        .status()?;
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
fn check_index(ws: &Workspace, index: &IndexTree) -> Result<Outcome> {
    let copy = index_workspace(ws, index)?;
    let mut report = check::validate(&copy, &copy.local(), true)?;
    report.harness = staged_harness(ws, &copy)?;
    report.errors.extend(stray_markers(&copy)?);
    if report.is_closed() {
        check::print_report(&report, false, None, false, &check::Owned::Off);
        return Ok(Outcome::Passed);
    }
    let (outcome, _) = failed(ws)?;
    let warned = matches!(outcome, Outcome::Warned(_));
    check::print_report(&report, false, None, warned, &check::Owned::Off);
    Ok(outcome)
}

/// Checks the commit of each branch a push updates on the remote, when the remote already
/// holds that branch or it is the default branch, and refuses the push when one fails. Git
/// writes one line per ref on stdin: local ref, local object, remote ref, remote object.
fn pre_push(ws: &Workspace) -> Result<()> {
    // § kehczgymw.b@hq4me
    let dirs: Vec<&Path> = ws.local().iter().map(|p| p.dir.as_path()).collect();
    let default = format!("refs/heads/{}", crate::published::branch(&dirs)?);
    let mut input = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut input)?;
    let absent = |sha: &str| sha.bytes().all(|b| b == b'0');
    let mut checked = BTreeSet::new();
    let mut refused = Vec::new();
    for line in input.lines().filter(|line| !line.trim().is_empty()) {
        let [_, local, remote_ref, remote] = line.split_whitespace().collect::<Vec<_>>()[..] else {
            bail!("pre-push: git wrote a line that is not `<local ref> <local object> <remote ref> <remote object>`: {line:?}");
        };
        let held = !absent(remote) || remote_ref == default;
        if absent(local) || !remote_ref.starts_with("refs/heads/") || !held {
            continue;
        }
        if checked.insert(local.to_string()) && !commit_passes(ws, local)? {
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

/// Whether the tree `rev` commits passes `check`, read from a copy outside the repository, and
/// its report printed when it does not.
fn commit_passes(ws: &Workspace, rev: &str) -> Result<bool> {
    let dir = std::env::temp_dir().join(format!(
        "silcrow-push-{}-{}",
        std::process::id(),
        crate::published::short(rev)
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    let report = crate::published::write_tree(&ws.root, rev, &dir).and_then(|()| {
        let copy = Workspace::at(dir.clone())?;
        let mut report = check::validate(&copy, &copy.local(), true)?;
        report.errors.extend(stray_markers(&copy)?);
        Ok(report)
    });
    std::fs::remove_dir_all(&dir)?;
    let report = report?;
    if report.is_closed() {
        return Ok(true);
    }
    println!("Commit {} fails `check`:", crate::published::short(rev));
    check::print_report(&report, false, None, false, &check::Owned::Off);
    Ok(false)
}

fn pre_commit(ws: &Workspace) -> Result<()> {
    // § gyhzk1qye.c@126v5
    let staged = staged_paths(&ws.root)?;
    let index = IndexTree::export(&ws.root)?;
    let outcome = fix_and_check_index(ws, &index, &staged);
    index.remove()?;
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
    // § pga7yfvm9.e@47f7p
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
    // § pga7yfvm9.e@m3spw
    let dirs: Vec<&Path> = ws.local().iter().map(|p| p.dir.as_path()).collect();
    Ok(match crate::published::unshared(&ws.root, &dirs)? {
        Some(branch) => (Outcome::Warned(branch), "WRN"),
        None => (Outcome::Refused, "ERR"),
    })
}

/// Fixes the index copy, carries each rewrite into the index and the worktree, then checks
/// the copy: the tree the commit records.
fn fix_and_check_index(ws: &Workspace, index: &IndexTree, staged: &[PathBuf]) -> Result<Outcome> {
    // § gyhzk1qye.d@81ddh
    let copy = index_workspace(ws, index)?;
    let unstaged = unstaged_projects(ws, &copy);
    if !unstaged.is_empty() {
        let (outcome, tag) = failed(ws)?;
        println!(
            "  {tag} {} carries a Silcrow block in the worktree but not in the index, so the commit would be checked without its project. Stage it, then commit.",
            unstaged.join(", ")
        );
        return Ok(outcome);
    }
    let mut rewritten = Vec::new();
    // § ave4h4m3g.c@dpsvj
    let projects: Vec<(&crate::workspace::ProjectRef, Option<Vec<PathBuf>>)> = copy
        .local()
        .into_iter()
        .map(|project| {
            // § j3m715h92.f@xrasx
            let rel = project.dir.strip_prefix(&index.dir).unwrap_or(&project.dir);
            let mine: Vec<PathBuf> = staged
                .iter()
                .filter_map(|path| path.strip_prefix(rel).ok().map(Path::to_path_buf))
                .collect();
            (project, Some(mine))
        })
        .collect();
    let mut fixed = |project: &crate::workspace::ProjectRef, paths: Option<Vec<PathBuf>>| {
        let rel = project.dir.strip_prefix(&index.dir).unwrap_or(&project.dir);
        rewritten.extend(paths.into_iter().flatten().map(|path| rel.join(path)));
    };
    // Projects that rewrite no decision note read nothing another writes: they run beside
    // each other, and each prints in project order what it would have printed alone.
    match (projects.len() > 1).then(|| resolve::independent_plans(&copy, &projects)) {
        Some(Some(plans)) => {
            let runs = crate::par::map(
                projects.iter().zip(plans).collect(),
                |_| 1,
                |((project, mine), plan)| {
                    let mine = mine.as_deref().unwrap_or_default();
                    crate::out::held(|| resolve::resolve_planned(&copy, project, mine, false, plan))
                },
            );
            for ((project, _), (paths, written)) in projects.iter().zip(runs) {
                crate::out::release(&written);
                fixed(project, paths?);
            }
        }
        _ => {
            for (project, mine) in &projects {
                let mine = mine.as_deref().unwrap_or_default();
                fixed(
                    project,
                    resolve::resolve_staged(&copy, project, mine, false)?,
                );
            }
        }
    }
    // § end ave4h4m3g.c
    rewritten.sort();
    rewritten.dedup();
    // § pga7yfvm9.b@37217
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
    let mut report = check::validate(&copy, &copy.local(), true)?;
    report.harness = staged_harness(ws, &copy)?;
    report.errors.extend(stray_markers(&copy)?);
    if !report.is_closed() {
        // § pga7yfvm9.a@9ynav
        // A failed check writes nothing back: an id minted for a `+name` that a file left
        // out of the index also names would leave that file a pointer `fix` cannot resolve.
        let (outcome, _) = failed(ws)?;
        check::print_report(
            &report,
            false,
            None,
            matches!(outcome, Outcome::Warned(_)),
            &check::Owned::Off,
        );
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

/// The workspace the index holds. The index keeps a nested repository as a gitlink or not at
/// all, so each external project is read from the worktree.
fn index_workspace(ws: &Workspace, index: &IndexTree) -> Result<Workspace> {
    // § gyhzk1qye.d@ctdmj
    let mut copy = Workspace::discover(&index.dir)?;
    for project in ws.projects.iter().filter(|project| project.external) {
        if copy.get(&project.key).is_none() {
            copy.projects.push(project.clone());
        }
    }
    copy.projects.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(copy)
}

/// The `AGENTS.md` of each project of the worktree that the index does not hold as a project.
fn unstaged_projects(ws: &Workspace, copy: &Workspace) -> Vec<String> {
    // § pga7yfvm9.c@7s2aq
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
fn staged_harness(ws: &Workspace, copy: &Workspace) -> Result<Vec<String>> {
    // § gyhzk1qye.d@9m5hv
    let versioned =
        |root: &Path, projects: Vec<&crate::workspace::ProjectRef>| -> Result<Vec<PathBuf>> {
            let mut out = Vec::new();
            for d in crate::harness::workspace_drift(root)? {
                if d.versioned {
                    out.push(d.path);
                }
            }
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
    let worktree = versioned(&ws.root, ws.local())?;
    Ok(versioned(&copy.root, copy.local())?
        .into_iter()
        .map(|rel| {
            if !worktree.contains(&rel) {
                format!(
                    "{} is not staged as `silcrow install` wrote it. Stage it, with `git add -f` when git ignores it.",
                    rel.display()
                )
            } else if copy.root.join(&rel).exists() {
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
    // § r4dndth75.e@bxwhx
    let mut out = Vec::new();
    if ws.projects.is_empty() {
        return Ok(out);
    }
    for path in crate::walk::files_outside_projects(&ws.root)? {
        let text =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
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
    !crate::workspace::git(root)
        .args(["diff", "--quiet", "--"])
        .arg(rel)
        .status()
        .is_ok_and(|status| status.success())
}

/// The index written out as a tree beside the repository, read through the same git
/// directory so the default branch resolves as from the worktree.
struct IndexTree {
    dir: PathBuf,
}

impl IndexTree {
    fn export(root: &Path) -> Result<Self> {
        let git_dir = git_line(root, &["rev-parse", "--absolute-git-dir"])?;
        let dir = PathBuf::from(&git_dir).join("silcrow-index");
        write_index(root, &dir, true)?;
        crate::walk::forget();
        // § faq86xmas.f@e6c0w
        if std::env::var_os("SILCROW_CACHE_VERIFY").is_some() {
            let full = PathBuf::from(&git_dir).join("silcrow-index-full");
            write_index(root, &full, false)?;
            let (fast, all) = (tree_of(&dir)?, tree_of(&full)?);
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

    fn remove(&self) -> Result<()> {
        crate::walk::forget();
        remove_tree(&self.dir)
    }
}

/// Writes the index as a tree at `dir`. With `from_worktree`, a staged file the worktree holds
/// as staged is copied from it, and git writes the rest.
fn write_index(root: &Path, dir: &Path, from_worktree: bool) -> Result<()> {
    if dir.exists() {
        remove_tree(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    let mut checkout = crate::workspace::git(root);
    checkout
        .args(["checkout-index", "--force"])
        .arg(format!("--prefix={}/", dir.display()));
    let rest = match from_worktree {
        true => cloned_from_worktree(root, dir),
        false => None,
    };
    let ok = match rest {
        Some(rest) if rest.is_empty() => true,
        Some(rest) => {
            checkout
                .args(["-z", "--stdin"])
                .stdin(std::process::Stdio::piped());
            let mut child = checkout.spawn()?;
            let mut stdin = child.stdin.take().expect("piped stdin");
            let paths: Vec<u8> = rest.iter().flat_map(|p| p.bytes().chain([0])).collect();
            std::io::Write::write_all(&mut stdin, &paths)?;
            drop(stdin);
            child.wait()?.success()
        }
        None => checkout.arg("--all").status()?.success(),
    };
    if !ok {
        bail!(
            "git checkout-index could not write the index to {}",
            dir.display()
        );
    }
    Ok(())
}

/// Removes the tree at `dir`, its files on every core, then its directories, deepest first.
fn remove_tree(dir: &Path) -> Result<()> {
    let mut files = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    let mut at = 0;
    while at < dirs.len() {
        for item in std::fs::read_dir(&dirs[at])? {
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
        for item in std::fs::read_dir(&at)? {
            let path = item?.path();
            let meta = std::fs::symlink_metadata(&path)?;
            let rel = path.strip_prefix(dir).unwrap_or(&path).to_path_buf();
            if meta.is_dir() {
                dirs.push(path);
            } else if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path)?;
                out.insert(rel, (target.to_string_lossy().as_bytes().to_vec(), false));
            } else {
                out.insert(rel, (std::fs::read(&path)?, runs(&meta)));
            }
        }
    }
    Ok(out)
}

/// Copies into `dir` each staged file whose worktree bytes are its staged blob, checked on the
/// copy itself, and returns the paths git has to write: every other entry of the index. None
/// when the index cannot be read this way, which a full export then covers: a conflict, a
/// sparse checkout, or a repository whose objects are not named by SHA-1.
fn cloned_from_worktree(root: &Path, dir: &Path) -> Option<Vec<String>> {
    // § pga7yfvm9@zsq1m
    let format = git_line(root, &["rev-parse", "--show-object-format"]).ok()?;
    let sparse = git_line(root, &["config", "--bool", "core.sparseCheckout"]).ok();
    if format != "sha1" || sparse.as_deref() == Some("true") {
        return None;
    }
    let out = crate::workspace::git(root)
        .args(["ls-files", "--stage", "-z"])
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let mut entries = Vec::new();
    for record in out.stdout.split(|&b| b == 0).filter(|r| !r.is_empty()) {
        let record = std::str::from_utf8(record).ok()?;
        let (meta, path) = record.split_once('\t')?;
        let mut fields = meta.split(' ');
        let (mode, blob, stage) = (fields.next()?, fields.next()?, fields.next()?);
        if stage != "0" {
            return None;
        }
        entries.push((mode.to_string(), blob.to_string(), path.to_string()));
    }
    let copied = crate::par::map_many(entries, |(mode, blob, path)| {
        let same = matches!(mode.as_str(), "100644" | "100755")
            && copy_if_staged(&root.join(&path), &dir.join(&path), &blob, mode == "100755");
        (!same).then_some(path)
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
    let held = std::fs::read(to).is_ok_and(|bytes| crate::workspace::blob_id(&bytes) == blob);
    let mode = std::fs::metadata(to).is_ok_and(|m| runs(&m) == executable);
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

fn git_line(root: &Path, args: &[&str]) -> Result<String> {
    let out = crate::workspace::git(root).args(args).output()?;
    if !out.status.success() {
        bail!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn staged_paths(root: &Path) -> Result<Vec<PathBuf>> {
    let out = crate::workspace::git(root)
        .args(["diff", "--cached", "--name-only"])
        .output()?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect())
}

fn restage(root: &Path, paths: &[PathBuf]) -> Result<()> {
    for rel in paths {
        let Some(path) = rel.to_str() else {
            continue;
        };
        let status = crate::workspace::git(root)
            .args(["add", "--", path])
            .status()?;
        if !status.success() {
            bail!("git add failed for {}", rel.display());
        }
    }
    Ok(())
}

fn post_merge(ws: &Workspace) -> Result<()> {
    eprintln!("silcrow: post-merge semantic collision check");
    let mut report = check::validate(ws, &ws.local(), true)?;
    report.errors.extend(stray_markers(ws)?);
    // § dveb6b5vj@et8mm
    let merge_report = crate::merge::parent_conflicts(ws)?;
    report.errors.extend(merge_report.errors);
    report.warnings.extend(merge_report.warnings);
    // § end dveb6b5vj
    // § gyhzk1qye.e@2adk2
    if !check::print_report(&report, false, None, false, &check::Owned::Off) {
        crate::cache::flush();
        std::process::exit(1);
    }
    // § end gyhzk1qye.e
    Ok(())
}

fn post_rewrite(ws: &Workspace, args: &[String]) -> Result<()> {
    // § rwvvdms6f@na3cq
    let before = rewritten_commit(
        &ws.root,
        args.first().map(String::as_str),
        &mut std::io::stdin().lock(),
    )?;
    let mut report = check::validate(ws, &ws.local(), true)?;
    report.errors.extend(stray_markers(ws)?);
    for project in ws.local() {
        let (genealogy_errors, genealogy_warnings) =
            verify_rewrite_genealogy(&project.dir, before.as_deref())?;
        report.errors.extend(genealogy_errors);
        report.warnings.extend(genealogy_warnings);
    }
    // § gyhzk1qye.e@nha2h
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
    // § rwvvdms6f@f88xj
    if kind == Some("amend") {
        let mut line = String::new();
        stdin.read_line(&mut line)?;
        let Some(old) = line.split_whitespace().next() else {
            bail!("post-rewrite after an amend got no `<old> <new>` line on stdin");
        };
        return Ok(Some(old.to_string()));
    }
    let out = crate::workspace::git(root)
        .args(["rev-parse", "--verify", "-q", "ORIG_HEAD"])
        .output()?;
    Ok(out
        .status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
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
    let out = crate::workspace::git(root)
        .args(["diff", "--relative", "--name-only", before, "HEAD"])
        .output()?;
    if !out.status.success() {
        return Ok(BTreeSet::new());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect())
}

fn pre_rewrite_law_ids(root: &Path, before: &str) -> Result<BTreeSet<String>> {
    let mut ids = BTreeSet::new();
    let project = crate::walk::Project::at(root)?;
    let out = crate::workspace::git(root)
        .args(["ls-tree", "-r", "--name-only", before, "--"])
        .args(
            project
                .notes
                .roots()
                .iter()
                .map(|dir| match dir.as_os_str().is_empty() {
                    true => Path::new("."),
                    false => dir.as_path(),
                }),
        )
        .output()?;
    if !out.status.success() {
        return Ok(ids);
    }
    for rel in String::from_utf8_lossy(&out.stdout).lines() {
        if rel.is_empty() || !project.is_note(Path::new(rel)) {
            continue;
        }
        let scan = scan_at_rev(root, before, &PathBuf::from(rel));
        for law in scan.laws {
            if !hash::is_provisional_id(&law.id) {
                ids.insert(law.id);
            }
        }
    }
    Ok(ids)
}

fn scan_at_rev(root: &Path, rev: &str, rel: &Path) -> parse::Scan {
    let spec = format!("{}:./{}", rev, rel.to_string_lossy());
    let out = crate::workspace::git(root)
        .args(["show", &spec])
        .output()
        .ok();
    let Some(out) = out else {
        return parse::Scan::default();
    };
    if !out.status.success() {
        return parse::Scan::default();
    }
    let Ok(text) = String::from_utf8(out.stdout) else {
        return parse::Scan::default();
    };
    parse::scan_text(rel, &text)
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
    // § gyhzk1qye.c@v6yd6
    // Git runs a hook from the root of the worktree that commits, so the script names no
    // path and every linked worktree shares it.
    if is_silcrow_repo(root) {
        // § vz45j4qce@3a4ef
        format!("#!/bin/sh\nset -e\nexec cargo run -q -- hook {event} \"$@\"\n")
    } else {
        format!("#!/bin/sh\nset -e\nexec silcrow hook {} \"$@\"\n", event)
    }
}

/// The hooks directory git runs for the worktree at `root`, `None` when `root` has no `.git` or
/// is the index tree a hook writes inside the git directory. A linked worktree's `.git` is a
/// file, and its hooks are those of the common git directory.
pub fn hooks_dir(root: &Path) -> Result<Option<PathBuf>> {
    // § gyhzk1qye.a@46j8d
    let dot_git = root.join(".git");
    if !dot_git.exists() {
        return Ok(None);
    }
    if dot_git.is_file() {
        let link = std::fs::read_to_string(&dot_git)?;
        // § gyhzk1qye.b@39thf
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
        let path = PathBuf::from(git_line(root, &["rev-parse", "--git-path", "hooks"])?);
        return Ok(Some(if path.is_absolute() {
            path
        } else {
            root.join(path)
        }));
    }
    let out = crate::workspace::git(root)
        .args(["config", "--get", "core.hooksPath"])
        .output()?;
    let configured = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || configured.is_empty() {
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
    // § hqv22s05t.g@svnb2
    RETIRED
        .iter()
        .map(|event| dir.join(event))
        .filter(|path| {
            let event = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            std::fs::read_to_string(path).is_ok_and(|text| is_ours(&text, event))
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
    // § hqv22s05t.fa@jx21y
    let path = git_line(root, &["config", "--get", "core.hooksPath"]).unwrap_or_default();
    if !path.is_empty() {
        return Ok(Some(format!("`core.hooksPath` ({path})")));
    }
    let out = crate::workspace::git(root)
        .args(["config", "--name-only", "--get-regexp", r"^hook\."])
        .output()?;
    let entry = String::from_utf8_lossy(&out.stdout);
    if let Some(name) = entry.lines().next() {
        return Ok(Some(format!("the git config entry `{name}`")));
    }
    let Some(dir) = hooks_dir(root)? else {
        return Ok(None);
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(None);
    };
    let mut hooks: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_file() && path.extension().is_none_or(|ext| ext != "sample"))
        .collect();
    hooks.sort();
    Ok(hooks.into_iter().find_map(|path| {
        if template_copy(root, &path).is_some() {
            return None;
        }
        let tool = manager_wrote(&std::fs::read(&path).ok()?)?;
        let shown = path.strip_prefix(root).unwrap_or(&path);
        Some(format!("{tool} (`{}`)", shown.display()))
    }))
}

/// The hook manager that wrote a hook whose text is `text`, among those Silcrow knows.
fn manager_wrote(text: &[u8]) -> Option<&'static str> {
    // § hqv22s05t.c@8bjbw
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
        std::fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        true
    }
}

fn hook_state(root: &Path, path: &Path, event: &str) -> HookState {
    // § hqv22s05t.b@2jqvh
    match std::fs::read(path) {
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
    // § gyhzk1qye.a@5tngq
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
        .filter(|(path, body)| std::fs::read_to_string(path).ok().as_deref() == Some(body.as_str()))
        .map(|(path, _)| path)
        .collect();
    out.extend(retired_ours(&dir));
    Ok(out)
}

/// Where a hook Silcrow did not write came from, and what to do with it: the copy of the git
/// template `git init` made, which a person may delete. The file of a hook manager names that
/// manager through `hook_manager`.
pub fn foreign_origin(root: &Path, path: &Path) -> Option<String> {
    // § hqv22s05t.c@xx2am
    let template = template_copy(root, path)?;
    Some(format!(
        "it is the copy of `{}` that `git init` made from your git template, not a hook of this repository: delete it and run `silcrow install` again to write Silcrow's, or add the line to keep both",
        template.display()
    ))
}

/// The hook of the git template that the file at `path` is the copy of, byte for byte.
fn template_copy(root: &Path, path: &Path) -> Option<PathBuf> {
    let text = std::fs::read(path).ok()?;
    let template = template_dir(root)?.join("hooks").join(path.file_name()?);
    (std::fs::read(&template).ok()? == text).then_some(template)
}

/// The template directory `git init` copies hooks from: `GIT_TEMPLATE_DIR`, else
/// `init.templateDir`, a leading `~/` read from `HOME`.
fn template_dir(root: &Path) -> Option<PathBuf> {
    let dir = match std::env::var("GIT_TEMPLATE_DIR") {
        Ok(dir) if !dir.is_empty() => dir,
        _ => git_line(root, &["config", "--get", "init.templateDir"])
            .ok()
            .filter(|dir| !dir.is_empty())?,
    };
    Some(match dir.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME")?).join(rest),
        None => PathBuf::from(dir),
    })
}

/// Fails on each hook another tool wrote, naming the line to add to it.
fn refuse_foreign(root: &Path) -> Result<()> {
    // § hqv22s05t.b@phtv9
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
    // § hqv22s05t.e@j0wvm
    if !root.join(".git").is_file() {
        return Ok(None);
    }
    let dirs = git_line(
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
    let list = git_line(root, &["worktree", "list", "--porcelain"])?;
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
    // § gyhzk1qye.c@dp310
    let Some(dir) = hooks_dir(root)? else {
        return Ok(());
    };
    // § hqv22s05t.e@kngep
    if let Some(main) = main_checkout(root)? {
        eprintln!(
            "install writes no git hook here: this is a linked worktree, which runs the hooks of the main checkout {}. Run `silcrow install` there to write them.",
            main.display()
        );
        return Ok(());
    }
    // § end hqv22s05t.e
    // § hqv22s05t.g@7kjb2
    for path in retired_ours(&dir) {
        let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        crate::write::remove(&[rel], root, dry_run)?;
        if !dry_run {
            eprintln!("deleted {}", path.display());
        }
    }
    // § end hqv22s05t.g
    // § hqv22s05t.f@06hf0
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
    // § end hqv22s05t.f
    for event in EVENTS {
        // § hqv22s05t.a@8rem3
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
    // § vz45j4qce.a@y0rmj
    std::fs::read_to_string(root.join("Cargo.toml"))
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
