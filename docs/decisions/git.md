# Git

Silcrow keeps no store beside the tree, so git is where its guarantees are enforced: a hook mints provisional references before they are committed, catches a merge that git saw as clean but that broke a law, and leaves a trailer that lets history be read back. Hooks are local to one clone and a CI checkout has none, so a hook may report but `check` remains the gate.

## The probe

A harness that drifts from the binary gives an agent stale instructions, or a hook that no longer runs what this binary checks. A command that repaired it on its own would rewrite files nobody asked it to touch. So every command that reads a tree compares and reports, and one verb writes. A missing hook printed by every verb that only reads was noise an agent learned to filter, hundreds of times a session, so a hook is named where a person acts on it: by the `check` the hooks would run and by `install`, which writes them. A project that sits in a folder of a larger repository shares that repository's hooks, which its owners keep, so `check` reads hooks only where the git root is itself a project.

**§ <a id="fgbh1bkcj">fgbh1bkcj</a> The commands that read a tree compare the `AGENTS.md` block and the skill pointer with what this binary writes, and `check` and `install` the git hooks too, while only `install` writes them and only `eject` deletes them.**

- (a) The comparison reads alone, and it prints only what differs.

- (b) A differing `AGENTS.md` block or skill pointer fails `check`, since git versions them, and warns under `CI`, whose binary may be another release than the one that wrote them. A differing git hook warns, since hooks are local to one clone.

- (c) Every other command reports a differing `AGENTS.md` block or skill pointer on stderr and keeps its exit code, and leaves a git hook to `check` and `install`. `install` and `eject`, which write what the comparison reads, report none, and a hook reports through the `check` it runs.

- (d) In a CI job, with `CI` set to a value that is not false, only `install` reads a git hook, since the checkout has none.

- (e) A git hook another tool wrote is named only by `install`, since no change of the user's clears the report.

- (f) `check` reads the git hooks of a workspace whose git root is a project, since a git root that holds none keeps hooks for code Silcrow does not own.

## Hooks

Git runs a hook as a script in a directory it chooses. The script stays a few lines and every rule lives in the binary, so an upgrade changes what a hook does without rewriting the file, and a hook does nothing a person could not do by hand.

**§ <a id="gyhzk1qye">gyhzk1qye</a> Silcrow's git hooks are thin scripts where git runs them, and every rule they apply lives in the binary.**

- (a) They live in the hooks directory git reads: `core.hooksPath` when it is set, and for a linked worktree that of the common git directory, so every worktree shares one script. A tree with no `.git` has no hooks.

- (b) A `.git` file whose hooks directory cannot be resolved fails the verb.

- (c) A script names no path and runs `silcrow hook <event>`, which does nothing a person cannot do by hand with the verbs and the trailers.

- (d) A hook that runs before a commit reads the change, the harness included, from the index and not the worktree, so it judges what the commit records. A project behind a nested `.git` is read from the worktree, since the index holds it at most as a gitlink.

- (e) A hook that runs after git acted, `post-merge` or `post-rewrite`, reports and exits non-zero on failure, and never undoes what git did.

Git runs `pre-commit` only for `git commit`, and `commit-msg` for `git commit` and `git merge`. A `cherry-pick` or a `revert` that applies without a conflict, and `git am`, land a commit through none of the four hooks, so `check --all` in CI is the gate for them. A `cherry-pick` resumed with `--continue` after a conflict commits through `git commit`, which runs both.

A provisional reference must not reach the default branch, and a commit must record the tree that was checked. A commit that `check` refuses must not leave behind ids that no commit records, so a `+name` waits for the commit that passes.

**§ <a id="gx7m90jhm">gx7m90jhm</a> `pre-commit` mints the provisional references and pins the new markers of the staged change, then checks it, so the commit records the tree that was checked.**

- (a) A refused commit writes nothing: what `fix` rewrote reaches the worktree and the index only when `check` passes.

- (b) A partially staged file that `fix` would rewrite is refused, and nothing is written.

- (c) When the worktree holds a project whose `AGENTS.md` the index does not hold as one, the commit fails and names it, so a commit is never checked under other projects than the worktree's.

- (d) `check` run by hand warns on an untracked file that changes what a pin reads, and names it, since a hook and a CI checkout do not read it.

A rebase or an amend lands code that was checked in another history: a nested span may break, and a law genealogy may stop walking.

**§ <a id="rwvvdms6f">rwvvdms6f</a> `post-rewrite` checks the tree after a rebase or `commit --amend` against the commit the rewrite replaced.**

A merge can be clean for git and still broken for the graph. One parent changes a carrying sentence, the other changes a marker that points at that id, and git merges both without a conflict. That case is the reason `post-merge` exists.

**§ <a id="dveb6b5vj">dveb6b5vj</a> `post-merge` fails on a merge in which one parent changed the text of a law and the other a marker of that law, which git merges without a conflict.**

- (a) The comparison joins on the project and the law id across every file either parent changed since the merge base. A marker's project is its qualifier, or else the project it sits in.

`log` walks a law across rewordings, and a remint after a scheme change moves every digest at once. A trailer lets `log` tell that commit from a re-pin without reading digests of a scheme no binary implements any longer.

**§ <a id="k2xswz12t">k2xswz12t</a> `commit-msg` records the hashing scheme in a trailer and marks a commit that only reminted.**

- (a) It appends `Silcrow-Scheme: <n>` when the scheme of this binary differs from the last one the history of `HEAD` records, or that history records none. It never rewrites the subject.

- (b) It appends `Silcrow-Op: remint` to a staged change that moves only digests, ids and alias anchors while the scheme of this binary differs from one the history records.

- (c) A trailer goes only on a staged change that names a law the workspace declares.

The hook cannot read the scheme it replaces, so it cannot tell a remint from an accept that moves only digests, such as a re-pin after a clause of an external project changed. While the scheme differs, both are marked `Silcrow-Op: remint`.
