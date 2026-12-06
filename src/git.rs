//! The one place Silcrow starts git. Every command reads git's output the same way whatever the
//! person's configuration says, so a setting such as `color.ui=always` or `core.quotePath`
//! never reaches what a verb parses (d0ta3jafx.s).
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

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

/// Each setting of the person's git configuration that changes the text git prints, held to
/// git's own default. `-c` outranks every configuration file.
const OUTPUT_CONFIG: [&str; 13] = [
    "core.quotePath=false",
    "color.ui=never",
    "color.diff=never",
    "diff.noprefix=false",
    "diff.mnemonicPrefix=false",
    "diff.relative=false",
    "diff.renames=true",
    "diff.external=",
    "log.showSignature=false",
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

/// A `git` command run in `dir`. In another repository than the process's own, a submodule or
/// a nested clone, it drops the variables that bind git to one repository, as git does for a
/// submodule: a hook's `GIT_INDEX_FILE` names the index of its own repository.
pub fn git(dir: &Path) -> std::process::Command {
    // § gyhzk1qye.d@pvdfj
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(dir);
    for setting in OUTPUT_CONFIG {
        cmd.args(["-c", setting]);
    }
    let repo = std::fs::canonicalize(root_of(dir)).ok();
    if repo.is_none() || repo != *OWN_REPO {
        for var in LOCAL_GIT_ENV {
            cmd.env_remove(var);
        }
    }
    cmd
}
