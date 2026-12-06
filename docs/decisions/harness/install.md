# Install

`silcrow install` is the one verb that writes the harness. The reasons for its hooks, its worktrees and its hook managers are those of [hqv22s05t](../harness.md#hqv22s05t), which it replaced.

**§ <a id="nvvzsjhp1">nvvzsjhp1</a> `silcrow install` writes the `AGENTS.md` block and the hooks into the git root, and outside a git repository it fails.**

- (a) It names every file it writes, or would write in a dry run, the hooks included, and no file that is already current.

- (b) It never overwrites or counts as installed a git hook Silcrow did not write. It writes every other file, then fails and names each such hook with the line `silcrow hook <event> "$@"` to add to it.

- (c) It names a hook that is the copy `git init` made of the git template as that copy, with the choice to delete it, and a hook a hook manager it knows wrote with that manager.

- (d) In a linked git worktree, whose git directory is not the common one, `install` writes the block and no hook, and names the main checkout, where the shared hooks are installed, as `check` does for a hook that differs.

- (e) While a hook manager runs the hooks, `install` writes no hook and fails, naming the manager and, for each hook Silcrow does not run, the line `silcrow hook <event> "$@"` to add to it, and `install --dry-run` and `check` name the same. A hook manager runs the hooks while `core.hooksPath` is set, while the git config holds a `hook.*` entry, or while a file of the hooks directory is one that hk, husky, lefthook or pre-commit wrote and not the copy of the git template.

- (f) `install` deletes the `commit-msg` hook an older release of Silcrow wrote, an event this binary runs none of. Until then `check` names that hook, and `silcrow hook commit-msg` names `install` on stderr and lets the commit through.

Asked by the owner on 2026-12-05, for 0.4.0: `install` writes no skill, so [hqv22s05t](../harness.md#hqv22s05t) gave way and its clauses carry over, but its (d): with no skill in the repository, a home skill shadows nothing `install` writes.
