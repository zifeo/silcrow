# Comparison

A check on a laptop holds the tree to its own laws. A check in CI and the review in `diff` compare it with a published tree, and this note binds which tree that is and what a comparing check names for the person who merges.

## The comparison point

`check` must pass on a laptop with no remote, in an archive, outside git: it holds the tree to its own laws. The review and a check in CI compare, and what they compare against decides what a person is shown, so the change under review must not be able to choose it. The default branch is therefore named in the block, `main` where the block names none, a fixed value rather than a guess from the remote, and the merge target by the forge, and a change of that name counts only once the branch it leaves has taken it in. A cut history would read as a whole one that never held a removed law, so a shallow clone fails rather than guess.

**§ <a id="f46qcnawn">f46qcnawn</a> A verb that compares reads the published tree at one comparison point: the fork point of `HEAD` with the default branch, `HEAD` itself on that branch, the tree `--base` names, or for `check` under `CI` the merge-base of the merge target the forge names. Outside git it fails.**

- (a) ~~`check` without `CI` and `--base` holds the tree to itself alone and runs outside git: it reads the fork point only to order its findings and to place a structural drift, as [j7vy53sbp](cli/check.md#j7vy53sbp) says, never to pass or fail one.~~

- (b) ~~The default branch is the `default-branch` attribute of the block, the same in every project of the workspace. A block without it fails and names the repair, and no branch name is assumed.~~

- (c) When a local branch and `origin/<branch>` both exist, the one that holds the other is read, and two that diverged fail.

- (d) A change of `default-branch` applies once the branch it changes away from holds it at its tip, local or as `origin/<branch>`. Until then that branch stays the default branch, so no change to the block chooses the tree it is held to.

- (e) A verb that reads the history of the default branch fails in a shallow clone rather than read a cut history as whole.

- (f) The default branch is the `default-branch` attribute of the block, `main` where the block omits it, and the same in every project of the workspace. A project with no block fails and names `install`.

- (g) A revision read by a comparison, by `log`, by `post-merge`, by the history counts of `list` or by `stats --history` is read under the block it holds, its `notes`, `docs` and `tests` lists included, and with the nested projects it holds, so no later change to either, on the branch or in the worktree, changes what it held.

- (h) `check` without `CI` and `--base` runs outside git, and reads the default branch's history only to order findings, place a structural drift and judge a letter gap or a struck mention of what the tree lacks. A tree holding neither is judged alone; one holding either fails outside git, in a shallow clone and without the default branch.

## The check in CI

A pin guards code against an unnoticed change, and `accept` is how an agent says a change was meant. Nothing stops an agent from accepting its own change, and nothing has to: the merge is the approval. A check that compares names what a person must see before the merge and fails only on what breaks the graph, or on a draft where the block refuses one at the merge ([k4b5m9ywj](#k4b5m9ywj)), so a legitimate `accept` never turns CI red. It names a pin whose digest left, a pin added for a law it held, the text a pin hashes, a deleted or reminted law, a new law or clause, a draft, a public promise made or made plain, and the block that decides the rest. A rewording reaches no reviewer through a pin when no pin moved, so the text is named on its own. One predicate decides a scheme remint for this check and for `diff`, so the two never disagree on what a person must read. A pin can keep its digest while what it reads moved, so the check prints the packet of `diff --md` whenever it holds a change under a law, named or not, and the person who merges reads it in the job summary of a forge that offers one.

The point is the merge-base of the merge target, since a review covers what the merge request brings. A forge names that target in its own variable, so the change never chooses it. A CI clone is often shallow, and a target it does not hold fails rather than fall back to another tree, which no person chose to compare against. A run with `CI` and a forge variable set is that check wherever it runs: on a laptop whose clone holds the target as a local branch alone it fails the same, and the run without `CI` is the local check. A comparing check still fails a head that carries a taken id ([cmx8g7zp2.b](identity.md#cmx8g7zp2)) and a clause written on a burned letter ([p3d0xmb3t.c](grammar.md#p3d0xmb3t)), since each gives a token a second meaning, and a strike it holds that the change revives or rewrites ([sh08cg85f.g](model.md#sh08cg85f), [sh08cg85f.o](model.md#sh08cg85f), [pxb8k3rpp.o](model.md#pxb8k3rpp), [pxb8k3rpp.n](model.md#pxb8k3rpp)), since a published strike is terminal. One project's comparison can move a pin of another, so it reads them all.

A pin pairs with its published self inside its file and its named construct. In a file without a tested grammar, and between twin constructs whose enclosing constructs bear the same names, pins pair by digest alone, and a marker moved between such twins passes.

**§ <a id="j44p1s9z8">j44p1s9z8</a> A `check` that compares names every change to what its comparison point held that a person must see, and passes on it.**

- (a) A pin of the point is named when its address, read through its alias anchors, no longer carries its digest in the same named construct of its file, followed through renames. A pin the tree adds for an address the point held, a draft included, is named as added.

- (b) A pin the point did not hold, inside the span of a pin it held for another address, is named, since the code it takes leaves the outer pin.

- (c) A law of the point is named when the tree deletes it, strikes it, keeps its id only as an alias anchor, changes the text its pins hash, of its head or of a clause it held active, or changes its context, the prose between its head and its clauses that no pin hashes, even when no pin moved.

- (d) Each attribute of a Silcrow block that the tree writes otherwise than the point is named.

- (e) A pin whose only change is a hashing scheme remint, by the predicate of [n4fbh9vd4.d](diff.md#n4fbh9vd4), passes unnamed.

- (f) It reads every project of the workspace, as `--all` does.

- (g) A law or a clause is named when the point held it as no draft and the tree makes it a draft, since the `?` waives its duty, or when it is a draft the point did not hold. A `?` dropped with the markers that pay its duty is named through those pins, by (a).

- (h) Under `CI`, the point is the merge-base of `HEAD` and the merge target the forge names: `GITHUB_BASE_REF`, `CI_MERGE_REQUEST_DIFF_BASE_SHA`, `CI_MERGE_REQUEST_TARGET_BRANCH_NAME`, `BITBUCKET_PR_DESTINATION_BRANCH`, `SYSTEM_PULLREQUEST_TARGETBRANCH`, `CHANGE_TARGET`, `BUILDKITE_PULL_REQUEST_BASE_BRANCH` or `CI_COMMIT_TARGET_BRANCH`, a branch read as `origin/<branch>`. `--base` names the point anywhere.

- (i) Under `CI` with no merge target and no `--base`, `check` checks coherence and says in one line that it compared nothing.

- (j) A merge target the clone does not hold fails `check`, which names the fetch that brings it.

- (k) It prints a summary of the changes it names, counted per law, and of the shared causes of the packet with their `accept` commands, then the `diff --md` packet whenever it holds a law or a change of the block, and appends both to the file `GITHUB_STEP_SUMMARY` names. Its closing list groups the named changes per law.

  - (ka) With `--review-out <file>`, it writes the summary and the packet it appends to `GITHUB_STEP_SUMMARY` to that file, empty when it names no change, so a forge with no job summary, GitLab among them, keeps the packet as an artifact the person who merges opens.

- (l) A law or a clause the point did not hold, a draft aside, is named, and so is a law whose head the tree makes a public promise or makes plain.

## Drafts at the merge

A draft lets a person write a spec before its code on a branch, and a comparing check names each new one for the person who merges. A project may also hold its default branch to promises its code keeps, so its block can make each draft the tree holds an error of the comparing check, the gate a merge request meets. A local check still lists drafts apart, so a branch can hold a spec before its code. A hook checks the commit it would record as `check --all` with no comparison point does ([d0ta3jafx.g](model/context.md#d0ta3jafx)), and names no merge target, so it lists drafts apart too, and the comparing check in CI is the gate.

Asked by the owner on 2026-12-07: a project can refuse drafts at the merge, as Substantial's CI does with a script reading `check --json`.

**§ <a id="k4b5m9ywj">k4b5m9ywj</a> The `drafts` attribute of the `AGENTS.md` block sets whether a comparing `check` admits the drafts of its project or fails while the tree holds one.**

- (a) `drafts="allow"` admits a draft, and `drafts="error"` fails on it. Any other value fails `check`, which names both forms.

- (b) Under `drafts="error"`, a comparing `check` names each draft of the project as an error, with its text and its age as the local check lists it.

- (c) A `check` with no comparison point, `--all` included, lists each draft apart under either value, and so does each hook, which checks the commit it would record with none.
