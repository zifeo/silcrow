//! The published base and the comparison point, each defined once: every verb that reads what
//! is published, or compares against a point, takes them from here (f46qcnawn).

use anyhow::{bail, Result};
use std::path::Path;

use crate::workspace::Workspace;

/// The base a change lands on: the fork point of `HEAD` with the default branch, read locally
/// or as `origin/<branch>`, so a detached `HEAD` is held like any branch, and `HEAD` itself on
/// the default branch. None before the first commit. Outside git it fails.
pub fn published(ws: &Workspace) -> Result<Option<String>> {
    // § f46qcnawn@3fr0q
    if !crate::side::in_git(&ws.root) {
        bail!("silcrow compares against git history: not a git repository");
    }
    if !crate::side::has_commit(&ws.root) {
        return Ok(None);
    }
    let dirs: Vec<&Path> = ws.local().iter().map(|p| p.dir.as_path()).collect();
    if crate::published::on_default_branch(&ws.root, &dirs)? {
        return resolved(&ws.root, "HEAD");
    }
    crate::published::fork_point(&ws.root, &dirs).map(Some)
}

/// As `published`, and none outside git, where nothing is published.
pub fn published_if_any(ws: &Workspace) -> Result<Option<String>> {
    match crate::side::has_commit(&ws.root) {
        true => published(ws),
        false => Ok(None),
    }
}

/// The revision a person names as the comparison point, verified as a commit this clone holds.
pub fn named(root: &Path, rev: &str) -> Result<String> {
    if !crate::side::in_git(root) {
        bail!("silcrow compares against git history: not a git repository");
    }
    if resolved(root, rev)?.is_none() {
        bail!(
            "`--base {rev}` names no commit this clone holds. Fetch it, `git fetch origin {rev}`, or name a revision `git rev-parse` resolves."
        );
    }
    Ok(rev.to_string())
}

/// The commit `rev` names, none when git resolves none.
fn resolved(root: &Path, rev: &str) -> Result<Option<String>> {
    let out = crate::git::git(root)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ])
        .output()?;
    Ok(out
        .status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()))
}

/// The comparison point of a verb that compares: the revision it names, else the published
/// base, which a branch with no commit yet lacks.
pub fn point(ws: &Workspace, root: &Path, rev: Option<String>) -> Result<String> {
    // § cme63msgx.a@y0h28
    crate::side::require_history(root)?;
    if let Some(rev) = rev {
        return Ok(rev);
    }
    match published(ws)? {
        Some(base) => Ok(base),
        None => bail!(
            "this branch has no commit yet, so nothing is published to compare against: commit first, or name a revision"
        ),
    }
}
