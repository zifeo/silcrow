# Model of context

Sound is a relation between runs: the same object in the same visible situation reaches the same fate whatever the verb, the step order or the hidden context. The models of a law, a clause, an id and a pointer in [model.md](../model.md) say what each state becomes once the situation is known. They never said which inputs make up that situation, so each verb decided on its own which tree, which base and which spelling of an address it read, and most defects of the 2026-12 audits sat there: the table was right and its input was wrong. This model lists every input that can differ between two runs and says, per class of verb, whether it is visible, and may change a result, or hidden, and may not. Each row is marked on the test harness code that checks it, `tests/oracle`, which varies the hidden inputs of a generated repository and compares the runs.

A verb reads one of four things, and each row says what an input is to each:

- the tree: `check`, `fix`, `accept`, `squash`, `compress`, `eject`, `install`, `list`, `stats`, and the new side of `diff` and of `diff <rev>`, which read the worktree, untracked files git does not ignore included;
- the point: the published side of a comparing `check`, of `diff`, `squash`, `compress`, `accept` and `fix --remint`, one commit, the comparison point of [f46qcnawn](../compare.md#f46qcnawn);
- revisions: `diff A..B`, `diff A...B`, `log`, `stats --history`, the history counts of `list`, `post-merge`, `post-rewrite` and `pre-push`, which read commits only;
- the index: `pre-commit` and `pre-merge-commit`, which read the index, and a nested external project from the worktree.

A result is the findings and the steps a run prints and the tree, index and refs it leaves, read after the root path, commit hashes, ages and the `would` of a dry run are set aside. A visible input that fails is a named error that writes nothing.

The laws left four cases open. A detached `HEAD` at the default branch's tip counts as on the default branch, so `squash` and `compress` write there only with `--on-default-branch`. `pre-commit` on a detached `HEAD` blocks as on a shared branch. An address qualified with the project the verb runs in is the local address for every verb. A file whose name is not UTF-8 is read like any other, its path printed lossily. The model follows from P6, a check at the change by content, which a check whose result moves with what nobody changed cannot be, and from P1, which finds a law by its id and not by where it lives ([theory.md](../theory.md)).

## The repository

**§ <a id="g4vqb5q5m">g4vqb5q5m</a> A verb's result depends only on what is visible to the person who runs it: two runs of one verb whose repositories agree on every input a row below marks visible to that verb leave the same result.**

| row | input | the tree | the point | revisions | the index | governed by |
|---|---|---|---|---|---|---|
| (a) | the name of the checked-out branch, at one commit | hidden, visible to the `--on-default-branch` gate | hidden | hidden | visible: it decides whether the branch is shared | [m2gcm2ckr.a](../lifecycle.md#m2gcm2ckr), [m2gcm2ckr.b](../lifecycle.md#m2gcm2ckr), [wt9yvd3gw.f](../lifecycle.md#wt9yvd3gw), [pga7yfvm9.f](../git.md#pga7yfvm9) |
| (b) | the commit `HEAD` names | visible | visible | hidden: a range names its ends | visible | [f46qcnawn](../compare.md#f46qcnawn), [t01d8tt8q.b](markers.md#t01d8tt8q), [cme63msgx.b](../diff.md#cme63msgx) |
| (c) | a detached or an attached `HEAD` at one commit, a detached `HEAD` at the default branch's tip being on the default branch | hidden | hidden | hidden | visible: a detached `HEAD` blocks as a shared branch | [m2gcm2ckr.a](../lifecycle.md#m2gcm2ckr), [m2gcm2ckr.b](../lifecycle.md#m2gcm2ckr), [pga7yfvm9.f](../git.md#pga7yfvm9) |
| (d) | the `default-branch` value, `main` where the block omits it | visible | visible | visible | visible | [f46qcnawn.f](../compare.md#f46qcnawn) |
| (e) | a change of `default-branch` the branch it leaves does not hold yet | hidden | hidden | hidden | hidden | [f46qcnawn.d](../compare.md#f46qcnawn) |
| (f) | the default branch as a local branch, as `origin/<branch>`, as both equal, or as both with one ahead | hidden | hidden | hidden | hidden | [f46qcnawn.c](../compare.md#f46qcnawn) |
| (g) | the default branch diverged from `origin/<branch>`, or absent | visible: `own` reads `null` | fails | fails | fails | [f46qcnawn.c](../compare.md#f46qcnawn), [j7vy53sbp.c](../cli/check.md#j7vy53sbp) |
| (h) | ~~the depth of the default branch, one commit or many~~ | ~~hidden~~ | ~~hidden~~ | ~~hidden~~ | ~~hidden~~ | ~~[sh08cg85f.j](../model.md#sh08cg85f), [pxb8k3rpp.g](../model.md#pxb8k3rpp), [m2gcm2ckr.c](../lifecycle.md#m2gcm2ckr)~~ |
| (i) | `origin/HEAD` | visible to `install`, hidden to the rest | hidden | hidden | hidden | [qmvyyezgg.a](block.md#qmvyyezgg), [f46qcnawn](../compare.md#f46qcnawn) |
| (j) | a remote-tracking ref of the current branch, for any remote | hidden | hidden | hidden | visible: it shares the branch | [pga7yfvm9.f](../git.md#pga7yfvm9) |
| (k) | `CI` set to a value that is not false | visible | visible | hidden | hidden | [j44p1s9z8.h](../compare.md#j44p1s9z8), [j44p1s9z8.i](../compare.md#j44p1s9z8), [jktfe2atw.b](../git.md#jktfe2atw), [jktfe2atw.d](../git.md#jktfe2atw) |
| (l) | which forge variable names one merge target | hidden | hidden | hidden | hidden | [j44p1s9z8.h](../compare.md#j44p1s9z8) |
| (m) | `--base <rev>` | visible | visible | hidden | hidden | [j44p1s9z8.h](../compare.md#j44p1s9z8), [f46qcnawn](../compare.md#f46qcnawn) |
| (n) | uncommitted edits of the worktree | visible | hidden | hidden | hidden | [cme63msgx.b](../diff.md#cme63msgx), [f46qcnawn.g](../compare.md#f46qcnawn), [gyhzk1qye.d](../git.md#gyhzk1qye) |
| (o) | an edit staged or left unstaged in one worktree | hidden | hidden | hidden | visible | [gyhzk1qye.d](../git.md#gyhzk1qye), [pga7yfvm9.b](../git.md#pga7yfvm9) |
| (p) | untracked files git does not ignore | visible: a `check` by hand warns | hidden | hidden | hidden | [r4dndth75.c](../projects.md#r4dndth75), [pga7yfvm9.d](../git.md#pga7yfvm9) |
| (q) | ignored files, and nested checkouts under a dot directory | hidden | hidden | hidden | hidden | [r4dndth75.c](../projects.md#r4dndth75), [r4dndth75.g](../projects.md#r4dndth75) |
| (r) | a move, committed, staged with `git mv` or plain | visible as the new layout | hidden to every published fact | hidden | visible as the index holds it | [h36xkjqaa](../identity.md#h36xkjqaa), [cmx8g7zp2.c](../identity.md#cmx8g7zp2), [as48vtffh](../projects.md#as48vtffh), P1 |
| (s) | one project at the root against the same project nested under a root project, with no pointer across | hidden but for the path prefix of its output | hidden | hidden | hidden | [r4dndth75.b](../projects.md#r4dndth75), [szrkbrw70.a](../projects.md#szrkbrw70) |
| (t) | a nested project moved, extracted or deleted in the worktree | visible | hidden | hidden | visible | [f46qcnawn.g](../compare.md#f46qcnawn), [jysxdrpj5](../projects.md#jysxdrpj5) |
| (u) | an external project, behind a nested `.git` | visible, read to resolve and never written | visible | visible | visible, from the worktree | [r4dndth75.d](../projects.md#r4dndth75), [gyhzk1qye.d](../git.md#gyhzk1qye) |
| (v) | another checkout: a linked worktree, a sibling worktree, a working directory below the project | hidden | hidden | hidden | hidden | [egfcsmhyg.e](../projects.md#egfcsmhyg), [gyhzk1qye.a](../git.md#gyhzk1qye), [xn501ngys](../cli.md#xn501ngys) |
| (w) | the depth of the default branch, one commit or many | hidden | hidden | visible to `stats --history`, which counts the commits of its range, and hidden to the rest | hidden | [sh08cg85f.j](../model.md#sh08cg85f), [pxb8k3rpp.g](../model.md#pxb8k3rpp), [m2gcm2ckr.c](../lifecycle.md#m2gcm2ckr), [bx4hdwv3s.c](../cli.md#bx4hdwv3s) |
| (x) | a file name that git prints between quotes: one that holds a quote or a control character | hidden | hidden | hidden | hidden | [h36xkjqaa](../identity.md#h36xkjqaa), [cme63msgx.b](../diff.md#cme63msgx) |
| (y) | an attribute of the tree that steers how git prints a file, such as `-diff` or a conversion program | hidden | hidden | hidden | hidden | [cme63msgx.b](../diff.md#cme63msgx), [jed5hb8sa.d](../cli.md#jed5hb8sa) |
| (z) | a project moved in the same commit as a change of its block | visible as the new layout and the new block | hidden | hidden, visible to `stats --history`, which counts from the move | visible as the index holds it | [f46qcnawn.d](../compare.md#f46qcnawn), [f46qcnawn.g](../compare.md#f46qcnawn), [s4rc762ft](../identity.md#s4rc762ft) |

`stats --history` counts the commits of the first-parent history of the default branch ([bx4hdwv3s](../cli.md#bx4hdwv3s)), so (h) gave way to a row that shows the depth to it alone.

## The run

**§ <a id="d0ta3jafx">d0ta3jafx</a> The address, the arguments and the environment of a run change its result only as a row below marks them visible to its verb.**

| row | input | the tree | the point | revisions | the index | governed by |
|---|---|---|---|---|---|---|
| (a) | the spelling of one address: `svc:x` from the root, `x` under `-C svc` or from a directory of `svc`, any case, a Crockford homoglyph, an alias anchor for its law | hidden | hidden | hidden | hidden | [szrkbrw70](../projects.md#szrkbrw70), [xn501ngys](../cli.md#xn501ngys), [n71fgy5xw](../identity.md#n71fgy5xw), [b73qzqyt9](../identity.md#b73qzqyt9), [tavfa9ps9.f](../model.md#tavfa9ps9) |
| (b) | an address a verb takes qualified with the project it runs in, `svc:x` under `-C svc` or `.:x` at the root | hidden: it is the local `x` | hidden: it is the local `x` | hidden: it is the local `x` | hidden: it is the local `x` | [szrkbrw70.c](../projects.md#szrkbrw70), [x2btw6k6f.a](../projects.md#x2btw6k6f) |
| (c) | the order of the addresses, and an address given twice | hidden | hidden | hidden | hidden | [xnsbksxv6.k](../identity.md#xnsbksxv6), [wt9yvd3gw](../lifecycle.md#wt9yvd3gw) |
| (d) | one address per run against several in one run | hidden when each passes alone and none remints, and otherwise visible, with nothing written for any | hidden | hidden | hidden | [xnsbksxv6.k](../identity.md#xnsbksxv6), [xnsbksxv6.h](../identity.md#xnsbksxv6) |
| (e) | `--dry-run` against `--write` | hidden for the steps, their digests and their order, visible for `would` after the project tag, the closing line and the tree left byte-identical | hidden | hidden | hidden | [z50y8eyxx](../dev-mode.md#z50y8eyxx), [j3m715h92.b](../dev-mode.md#j3m715h92) |
| (f)? | a release against a development build | visible as the default mode and the mode line on stderr alone | hidden | hidden | hidden: a hook writes in both | [j3m715h92.a](../dev-mode.md#j3m715h92), [j3m715h92.c](../dev-mode.md#j3m715h92), [j3m715h92.d](../dev-mode.md#j3m715h92), [j3m715h92.f](../dev-mode.md#j3m715h92) |
| (g) | ~~a hook against a run by hand~~ | ~~hidden~~ | ~~hidden~~ | ~~hidden~~ | ~~visible: the hook reads the index, warns on an unshared branch and acts on every project, and on a shared branch passes as `check --all` on the commit it would record~~ | ~~[gyhzk1qye.d](../git.md#gyhzk1qye), [gyhzk1qye.f](../git.md#gyhzk1qye), [pga7yfvm9.e](../git.md#pga7yfvm9)~~ |
| (ga) | a hook against a run by hand | hidden | hidden | hidden | visible: the hook reads the index, warns on an unshared branch and acts on the projects the change can break, and on a shared branch, where `check --all` passed before the change, it passes as `check --all` on the commit it would record | [gyhzk1qye.d](../git.md#gyhzk1qye), [gyhzk1qye.g](../git.md#gyhzk1qye), [pga7yfvm9.e](../git.md#pga7yfvm9) |
| (h) | a temporary path a verb makes, such as `.git/silcrow-index` | hidden | hidden | hidden | hidden | [z0xqn70bp](../cli.md#z0xqn70bp) |
| (i) | ~~git absent~~ | ~~visible: a plain `check` reads the tree alone~~ | ~~fails~~ | ~~fails~~ | ~~not run~~ | ~~[f46qcnawn.a](../compare.md#f46qcnawn), [f46qcnawn](../compare.md#f46qcnawn)~~ |
| (j) | git with no commit | visible: `own` reads `null` | visible: nothing is published | fails | visible | [j7vy53sbp.c](../cli/check.md#j7vy53sbp), [sh08cg85f.j](../model.md#sh08cg85f) |
| (k) | ~~a shallow clone~~ | ~~hidden~~ | ~~fails~~ | ~~fails~~ | ~~hidden~~ | ~~[f46qcnawn.e](../compare.md#f46qcnawn), [j44p1s9z8.j](../compare.md#j44p1s9z8)~~ |
| (l) | an operation in progress with a conflict | fails | fails | fails | fails | [fcknw57x1](../git.md#fcknw57x1) |
| (m) | spaces and non-ASCII UTF-8 in file and note names | hidden | hidden | hidden | hidden | [h36xkjqaa](../identity.md#h36xkjqaa) |
| (n) | a file name that is not UTF-8 | hidden: it is read like any other, its path printed lossily | hidden | hidden | hidden | [r4dndth75.f](../projects.md#r4dndth75), [h36xkjqaa](../identity.md#h36xkjqaa) |
| (o) | a project path outside the path grammar | fails | fails | fails | fails | [as48vtffh.a](../projects.md#as48vtffh) |
| (p) | CRLF line endings | hidden | hidden | hidden | hidden | [k6rfj5k37.a](../contract/normalisation.md#k6rfj5k37), [limits](../limits.md) A4 |
| (q) | file content that is not UTF-8 | visible: it fails, or is skipped with a warning | visible | visible | visible | [r4dndth75.f](../projects.md#r4dndth75) |
| (r) | the derivation cache, warm, cold or `SILCROW_CACHE=off` | hidden | hidden | hidden | hidden | [faq86xmas](../cache.md#faq86xmas) |
| (s) | the git configuration of the person: `core.quotePath`, `color.ui`, `diff.noprefix`, `diff.renames`, `diff.external`, `core.autocrlf`, `log.showSignature` | hidden | hidden | hidden | hidden | [h36xkjqaa](../identity.md#h36xkjqaa), [limits](../limits.md) A4 |
| (t) | `core.hooksPath` or a hook manager | visible to `install` and to the hook probe of `check`, hidden to the rest | hidden | hidden | visible: git runs the hooks it names | [nvvzsjhp1.e](../harness/install.md#nvvzsjhp1), [jktfe2atw](../git.md#jktfe2atw) |
| (u) | a block attribute written at its default against omitted | hidden | hidden | hidden | hidden | [qmvyyezgg.d](block.md#qmvyyezgg), [mx2v8eyd9](../harness.md#mx2v8eyd9) |
| (v) | the clock, the locale, a TTY, `PAGER` and `COLUMNS` | hidden to every fate, visible to ages and paint in text | hidden | hidden | hidden | [v0nc7pmm7](../cli.md#v0nc7pmm7), [nfzrg1qsg](../cli/upgrade.md#nfzrg1qsg) |
| (va) | `SILCROW_TIMINGS` | visible on stderr alone | visible on stderr alone | visible on stderr alone | visible on stderr alone | [v0nc7pmm7](../cli.md#v0nc7pmm7) |
| (w) | ~~the agent skill directories under `HOME`~~ | ~~visible to `install`, hidden to the rest~~ | ~~hidden~~ | ~~hidden~~ | ~~hidden~~ | ~~[k3v7hb6mk](../harness.md#k3v7hb6mk), [hqv22s05t](../harness.md#hqv22s05t)~~ |
| (x) | the agent skill directories under `HOME` | hidden | hidden | hidden | hidden | [ptdmqhab4](../harness.md#ptdmqhab4) |
| (y) | git absent | visible: a plain `check` reads the tree alone, and fails where the tree holds a letter gap or a struck mention of what it lacks, which only history judges | fails | fails | not run | [f46qcnawn.h](../compare.md#f46qcnawn), [f46qcnawn](../compare.md#f46qcnawn) |
| (z) | a shallow clone | hidden where the tree holds no letter gap and no struck mention of what it lacks, and otherwise fails | fails | fails | hidden | [f46qcnawn.e](../compare.md#f46qcnawn), [f46qcnawn.h](../compare.md#f46qcnawn), [j44p1s9z8.j](../compare.md#j44p1s9z8) |
