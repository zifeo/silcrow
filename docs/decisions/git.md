# Git

Silcrow keeps no store beside the tree, so git is where its guarantees are enforced: a hook mints provisional references before they are committed and catches a merge that git saw as clean but that broke a law, and what history must tell later is written in the tree, which every merge carries whole. Hooks are local to one clone and a CI checkout has none, so a hook may report but `check` remains the gate.

## The probe

A harness that drifts from the binary gives an agent stale instructions, or a hook that no longer runs what this binary checks. A command that repaired it on its own would rewrite files nobody asked it to touch. So every command that reads a tree compares and reports, and one verb writes. A missing hook printed by every verb that only reads was noise an agent learned to filter, hundreds of times a session, so a hook is named where a person acts on it: by the `check` the hooks would run and by `install`, which writes them. A project that sits in a folder of a larger repository shares that repository's hooks, which its owners keep, so `check` reads hooks only where the git root is itself a project.

**§ <a id="xhnqr18y4">xhnqr18y4</a><a id="fgbh1bkcj"></a> ~~The commands that read a tree compare the `AGENTS.md` block with what this binary writes and name each skill file an older release wrote, and `check` and `install` compare the git hooks too, while only `install` writes the block and the hooks and only `eject` deletes them.~~**

- (a) The comparison reads alone, and it prints only what differs.

- (b) A differing `AGENTS.md` block or a skill file an older release wrote fails `check`, since git versions them, and warns under `CI`, whose binary may be another release than the one that wrote them. A differing git hook warns, since hooks are local to one clone.

- (c) Every other command reports a differing `AGENTS.md` block or a skill file an older release wrote on stderr and keeps its exit code, and leaves a git hook to `check` and `install`. `install` and `eject`, which write what the comparison reads, report none, and a hook reports through the `check` it runs.

- (d) In a CI job, with `CI` set to a value that is not false, only `install` reads a git hook, since the checkout has none.

- (e) A git hook another tool wrote is named only by `install`, since no change of the user's clears the report.

- (f) `check` reads the git hooks of a workspace whose git root is a project, since a git root that holds none keeps hooks for code Silcrow does not own.

Few projects installed a release that wrote a skill file, so [xhnqr18y4](#xhnqr18y4) gave way to [jktfe2atw](#jktfe2atw).

**§ <a id="jktfe2atw">jktfe2atw</a> The commands that read a tree compare the `AGENTS.md` block with what this binary writes, and `check` and `install` compare the git hooks too, while only `install` writes the block and the hooks and only `eject` deletes them.**

- (a) The comparison reads alone, and it prints only what differs.

- (b) A differing `AGENTS.md` block fails `check`, since git versions it, and warns under `CI`, whose binary may be another release than the one that wrote it. A differing git hook warns, since hooks are local to one clone.

- (c) Every other command reports a differing `AGENTS.md` block on stderr and keeps its exit code, and leaves a git hook to `check` and `install`. `log`, `stats --history` and a `diff` of a range, which read commits alone, and `install` and `eject`, which write what it reads, report none, and a hook reports through its `check`.

- (d) In a CI job, with `CI` set to a value that is not false, only `install` reads a git hook, since the checkout has none.

- (e) A git hook another tool wrote is named only by `install`, since no change of the user's clears the report.

- (f) `check` reads the git hooks of a workspace whose git root is a project, since a git root that holds none keeps hooks for code Silcrow does not own.

## Conflicts

A merge, a rebase or a cherry-pick that stops on a conflict leaves marker lines in the files, `<<<<<<<`, `=======` and `>>>>>>>`, that no grammar parses. A verb that read that tree would bury the one cause under an error for every span the conflict breaks, and a fix written on top of it would be lost in the resolution. So the verbs that read the graph look at git first, and stop at the conflict.

Two branches that each re-pin one marker can merge cleanly in the code and still conflict on the line of the marker, since each side wrote its own digest. Either digest may hash code the merge no longer holds, and picking one would approve a drift nobody read. Writing the marker bare hands its pin to `accept`, as a lost pin is, so `fix` resolves that conflict, and only that one, before it stops.

What the refusal does not catch, a tree outside git or a stray marker line that forms no full block, reaches the graph. One file that does not parse there sits in the closure of hundreds of pins, so `check` names its markers once. A merge left half done opens its marker lines at the left margin, where a declaration would start, so read as code they made one conflict inside a function body fail every pin of its file. No declaration starts on a marker line, so a pin that reads only the clean items of that file keeps its digest, and one that reads the conflicted item still fails.

**§ <a id="fcknw57x1">fcknw57x1</a> While a conflict is unresolved, `check`, `fix`, `accept`, `list` and `diff` fail before they read the graph, naming the operation in progress and each conflicted file with its first conflict line, and `fix` first resolves each conflict that only marker digests make.**

- (a) A conflict is a path git holds unmerged, or a file of a project that git tracks or does not ignore holding a conflict block: a line opening with `<<<<<<<`, then one with `=======`, then one with `>>>>>>>`.

- (b) The message names the rebase, cherry-pick or merge that `REBASE_HEAD`, `CHERRY_PICK_HEAD` or `MERGE_HEAD` records, or says that none is, and says to resolve the conflicts, then run `silcrow check`.

- (c) `fix` resolves a conflict block whose two sides are equal once every marker digest is removed by writing their common text, each marker whose digest differs bare, and names each such address to read and `accept`. It leaves every other block as it is, and fails on every conflict left, a path git still holds unmerged included.

- (d) Where the refusal does not stop the run, outside git or at a stray marker line that forms no full block, `check` names the conflict markers of a file whose parse error keeps pins from being hashed, and says to resolve them first.

- (e) Where the refusal does not stop the run, a parse error swallows code after it only through a line that is no conflict marker: `<<<<<<<`, `|||||||` or `>>>>>>>` followed by a space or the line end, or `=======` alone.

## Hooks

Git runs a hook as a script in a directory it chooses. The script stays a few lines and every rule lives in the binary, so an upgrade changes what a hook does without rewriting the file, and a hook does nothing a person could not do by hand.

**§ <a id="gyhzk1qye">gyhzk1qye</a> Silcrow's git hooks are thin scripts where git runs them, and every rule they apply lives in the binary.**

- (a) They live in the `hooks` directory of the common git directory, the one git reads while no `core.hooksPath` is set, so every worktree shares one script, and a tree with no `.git` has none.

- (b) A `.git` file whose hooks directory cannot be resolved fails the verb.

- (c) A script names no path and runs `silcrow hook <event>`, which does nothing a person cannot do by hand with the verbs.

- (d) A hook that runs before a commit reads the change, the harness included, from the index and not the worktree, so it judges what the commit records. A project behind a nested `.git` is read from the worktree, since the index holds it at most as a gitlink.

- (e) A hook that runs after git acted, `post-merge` or `post-rewrite`, reports and exits non-zero on failure, and never undoes what git did.

- (f) ~~Every hook event acts on every project of the workspace that is not external, as `--all` does.~~

- (g) `pre-push` acts on every project of the workspace that is not external, as `--all` does. Every other event acts on each that holds a file the change touches, on each that cites a project whose Markdown it touches, and on every one when the change touches an `AGENTS.md` or a file that tells git what to list.

Hooks follow from P6 in the [theory](theory.md): a hook checks the whole change. A project outside (g) reads as before.

A repository whose hooks a manager runs, through `core.hooksPath` or its own configuration, had Silcrow's scripts written beside the manager's, where git never ran them or where they replaced what the manager wrote. The manager owns the hooks there, and the person adds Silcrow's line to it.

Git runs `pre-commit` only for `git commit`, `pre-merge-commit` for a merge that makes a merge commit, and `pre-push` for a push. A `cherry-pick` or a `revert` that applies without a conflict, and `git am`, land a commit through none of the commit hooks, so `pre-push` and `check --all` in CI are the gate for them. A `cherry-pick` resumed with `--continue` after a conflict commits through `git commit`, which runs `pre-commit`.

A provisional reference must not reach the default branch, and a commit on a shared branch must record the tree that was checked. A commit that `check` refuses must not leave behind ids that no commit records, so a `+name` waits for the commit that passes.

A branch nobody else has seen is a draft. A hook that blocks its work-in-progress commits teaches a writer `--no-verify`, which skips every hook, and the history of a local branch is rewritten before it lands anyway. The graph matters once the branch is shared: then the hook blocks, and CI and the comparing check hold the change to the graph whatever the hook did. A rule that read which commits a remote holds called a branch unshared again once the default branch had merged it, so later commits on a pushed branch only warned. A remote-tracking ref of the branch's name says it is shared, in one read a person can check with `git branch -r`. Shared is not published: a published law or tree is the one the default branch holds at the comparison point of [f46qcnawn](compare.md#f46qcnawn), and a shared branch is any branch a remote holds.

**§ <a id="pga7yfvm9">pga7yfvm9</a><a id="gx7m90jhm"></a> `pre-commit` mints the provisional references and pins the new markers of the staged change, then checks it, so a commit on a shared branch records a tree that passed the check.**

- (a) A refused commit writes nothing: what `fix` rewrote reaches the worktree and the index only when `check` passes.

- (b) A partially staged file that `fix` would rewrite is refused, and nothing is written.

- (c) ~~When the worktree holds a project whose `AGENTS.md` the index does not hold as one, the commit fails and names it, so a commit is never checked under other projects than the worktree's.~~

- (d) `check` run by hand warns on an untracked file that changes what a pin reads, and names it, since a hook and a CI checkout do not read it.

- (e) While the current branch is not shared, `pre-commit` prints each finding as a warning, says the branch is not shared, and lets the commit through, writing nothing `fix` rewrote. Once the branch is shared, it blocks as (a) to (c) say.

- (f) A branch is shared when it is the default branch, or when a remote-tracking ref of its name exists for any remote.

- (g) When the change touches a project and the worktree holds one whose `AGENTS.md` the index does not hold, the commit fails and names it, so a commit is never checked under other projects than the worktree's.

The warning on a branch nobody shares must not become a way to share what it let through. A merge into the default branch runs no `pre-commit`, and a push shares what it carries whatever branch it was committed on. So the gate sits where the change becomes shared: at a merge commit into a shared branch and at a push that updates a branch a remote already holds or the default branch. A new branch pushed for review shares nothing yet, and CI checks it anyway.

**§ <a id="kehczgymw">kehczgymw</a> `pre-merge-commit` and `pre-push` run `check` on the tree that a merge commit or a push lands on a shared branch, and block it when the check fails.**

- (a) `pre-merge-commit` checks the merge as the index holds it, and on a branch that is not shared prints each finding as a warning and lets it through, as `pre-commit` does.

- (b) `pre-push` checks the commit of each ref it pushes to the default branch or to a branch the remote already holds, and lets a new branch and a deleted ref through unchecked.

A fast-forward merge runs no hook, so what it lands is checked by the push that shares it.

A rebase or an amend lands code that was checked in another history: a nested span may break, and a law genealogy may stop walking.

**§ <a id="rwvvdms6f">rwvvdms6f</a> `post-rewrite` checks the tree after a rebase or `commit --amend` against the commit the rewrite replaced.**

A merge can be clean for git and still broken for the graph. One parent changes a carrying sentence, the other changes a marker that points at that id, and git merges both without a conflict. That case is the reason `post-merge` exists.

**§ <a id="dveb6b5vj">dveb6b5vj</a> `post-merge` fails on a merge in which one parent changed the text of a law and the other a marker of that law, which git merges without a conflict.**

- (a) The comparison joins on the project and the law id across every file either parent changed since the merge base. A marker's project is its qualifier, or else the project it sits in.

## The hashing scheme

A binary of another scheme reads every pin of the parts it bumped as drifted at once, so it has to know which scheme wrote the pins of a project, to name the remint they need and to let `log` tell that remint from a re-pin. That fact lived in a trailer of the commit message, and a forge rewrites the message of a squash: one keeps whatever body the merger passes, another writes the title of the request alone. A release of Silcrow landed by a squash without it, and every `check` on its default branch then printed the steps of a scheme change that had not happened. The tree is what every merge, squash, rebase and cherry-pick carries whole, so the block of each project records the scheme its pins were written in, and the remint changes it in the same patch as the digests it rewrites. A commit written before the block recorded a scheme reads as recording none.

A block that records no scheme is where every project an older release pinned starts. Reading it as this binary's scheme would hide the remint a scheme change needs behind a wall of drifts, so `check` stops there with the one command that records it, which re-pins what it can show held and names the rest. A project that holds no pin was pinned under no scheme, so this binary's is the one its first pins take, and `install` records it.

**§ <a id="sz5rb62rg">sz5rb62rg</a> The Silcrow block of each project records the hashing scheme its pins were written in, and `fix --remint` writes it in the change that remints them.**

- (a) `fix --remint` writes this binary's scheme in the `scheme` attribute of the block of each project it remints, once each pin there holds under that scheme or is named for `accept`.

- (b) `install` keeps the scheme a block records, and writes this binary's in a block that records none while no file of the project holds a pin.

- (c) `check` fails a worktree block that records no scheme, naming `silcrow fix --remint`, which records it.

- (d) The attribute writes the version most parts of the scheme share, then `<part>=<version>` for each part at another. A part it omits reads at that first version, so the single number of an older release reads as every part at that number.

- (e) A command reads the scheme of a revision from the blocks its tree holds.

- (f) `fix` without `--remint`, `accept` and `compress` refuse a project whose worktree block records no scheme, with the error `check` gives it, and pin nothing.

- (g) A block that records a part of the scheme above this binary's was written by a newer release: `check` names `silcrow upgrade` in place of the steps, and `fix --remint` fails naming it, so no older binary moves a project back.

A binary of another scheme reads every pin of the parts it bumped as drifted at once. A person who meets hundreds of drifts with no word of why accepts them all unread, or one by one for days, and a remint mixed into a change hides the drift that change caused. The block already records which scheme the project was pinned with, so the binary can name the order that keeps the remint a commit of its own and leaves every real drift to be read.

**§ <a id="k2xswz12t">k2xswz12t</a> ~~`commit-msg` records the hashing scheme in a trailer and marks a commit that only reminted.~~**

- (a) It appends `Silcrow-Scheme: <scheme>` when the scheme of this binary differs from the last one the history of `HEAD` records, or that history records none. It never rewrites the subject.

- (b) It appends `Silcrow-Op: remint` to a staged change that moves only digests, ids and alias anchors while the scheme of this binary differs from one the history records.

- (c) A trailer goes only on a staged change that names a law the workspace declares.

- (d) The trailer writes the version most parts of the scheme share, then `<part>=<version>` for each part at another. A part it omits reads at that first version, so the single number of an older release reads as every part at that number.

**§ <a id="jc61m72fb">jc61m72fb</a><a id="dfkjbzska"></a> ~~When the hashing scheme the block of a project records differs from this binary's, `check` prints once, before its findings, the steps that move the project to this binary's scheme.~~**

- (a) The steps are `silcrow fix --remint`, with `--all` when the workspace holds several projects, a commit of that remint alone, then each drift left read with `silcrow diff --law <address>` and accepted with `silcrow accept <address>...`, or with `silcrow accept --drifted` once every drift is read.

- (b) The steps hide, reorder and reword no finding, and change no count and no exit status. With `--json` they go to stderr, so stdout holds the object alone.

- (c) `silcrow upgrade`, run inside a project, prints the same steps after it replaced the binary when the new binary's scheme differs from one a block records, and names `fix --remint` for a block that records none. When the project cannot be read, it says so on stderr, naming `silcrow check`, and keeps the exit status of the upgrade.

- (d) `silcrow --version` names the hashing scheme of the binary beside its version, written as a block records it.

- (e) The steps name the `AGENTS.md` of each project whose block records another scheme, with the scheme it records.

- (f) The steps name each part of the scheme that moved, with its version in the history and in this binary.

An older binary never moves a project back. A block a newer release wrote asks for `silcrow upgrade`, and the remint that would rewrite its scheme downward is refused.

**§ <a id="a4wspz4b2">a4wspz4b2</a> When the hashing scheme the block of a project records is older than this binary's in some part and newer in none, `check` prints once, before its findings, the steps that move the project to this binary's scheme.**

- (a) The steps are `silcrow fix --remint`, with `--all` when the workspace holds several projects, a commit of that remint alone, then each drift left read with `silcrow diff --law <address>` and accepted with `silcrow accept <address>...`, or with `silcrow accept --drifted` once every drift is read.

- (b) The steps hide, reorder and reword no finding, and change no count and no exit status. With `--json` they go to stderr, so stdout holds the object alone.

- (c) `silcrow upgrade`, run inside a project, prints the same steps after it replaced the binary when the new binary's scheme differs from one a block records, and names `fix --remint` for a block that records none. When the project cannot be read, it says so on stderr, naming `silcrow check`, and keeps the exit status of the upgrade.

- (d) `silcrow --version` names the hashing scheme of the binary beside its version, written as a block records it.

- (e) The steps name the `AGENTS.md` of each project whose block records another scheme, with the scheme it records.

- (f) The steps name each part of the scheme that moved, with its version in the history and in this binary.
