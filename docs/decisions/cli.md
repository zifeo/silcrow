# CLI

The CLI is the only reader that sees the whole graph at once, and its output says what to do next instead of what went right.

## Verbs

A person who can name every verb can predict what a command does before running it, and a verb that reads must never surprise them by writing. A stub promises a verb the tool does not keep, so there is none. The git hooks need an entry point of their own, but nobody types it, so it stays outside the set and out of `--help`.

**§ <a id="smn8drkh4">smn8drkh4</a> ~~The verb set is `list`, `diff`, `check`, `fix`, `accept`, `log`, `squash`, `agent`, `help`, `install`, `eject`, `upgrade` and `stats`. The set is closed, and every verb in it is implemented.~~**

- (a) `list`, `diff`, `check`, `log`, `agent`, `help` and `stats` never write. `fix`, `accept`, `squash`, `install` and `eject` write the tree, and `upgrade` writes only its own binary.

- (b) The git hooks enter through one hidden subcommand, `hook <event>`, which is not a verb a person runs.

- (c) `silcrow` with no verb prints the help that `silcrow help` prints, and reads no tree.

**§ <a id="anabq1wt3">anabq1wt3</a> The verb set is `list`, `diff`, `check`, `fix`, `accept`, `log`, `squash`, `compress`, `agent`, `help`, `install`, `eject`, `upgrade` and `stats`. The set is closed, and every verb in it is implemented.**

- (a) `list`, `diff`, `check`, `log`, `agent`, `help` and `stats` never write. `fix`, `accept`, `squash`, `compress`, `install` and `eject` write the tree, and `upgrade` writes only its own binary.

- (b) The git hooks enter through one hidden subcommand, `hook <event>`, which is not a verb a person runs.

- (c) `silcrow` with no verb prints the help that `silcrow help` prints, and reads no tree.

Asked by the owner verb by verb from 2026-09-06; the closed set approved on 2026-12-03.

Every verb acts on the project around its working directory. A script or an agent that drives several projects of a monorepo would change directory before each call, and an agent's shell may not keep a `cd` between two calls. `git -C` already answers this, and a person who knows git predicts what the same option does here.

**§ <a id="xn501ngys">xn501ngys</a> `silcrow -C <dir> <verb>` runs the verb as if it started in `<dir>`, as `git -C` does.**

- (a) A `<dir>` that is not a directory fails before any tree is read.

Asked by the owner on 2026-11-30.

## Fix

`fix` repairs form: the ids, letters and cite paths a writer may not pick, and the pins of markers nobody has judged yet. A pin that drifted is a behaviour change, and approving one is an act a person answers for, so it belongs to `accept` alone, and deleting its digest so that `fix` pins it again is no way around that. A hashing scheme change is the one event that moves digests while no code moves, those of every pin that reads a part it bumped, and only the pins that provably held are rewritten for it.

**§ <a id="jed5hb8sa">jed5hb8sa</a> `fix` mints provisional ids, rewrites pointers and cite links, and pins new bare markers, and it never re-pins a pin that drifted.**

- (a) `fix --remint` follows a hashing scheme change. When the block of the project records another scheme than this binary's, or none, it rewrites a pin of a moved part only when it held at `HEAD` and nothing it reads moved since, and names every other such pin for `accept`. Otherwise it remints each id that does not hash its sentence.

- (b) ~~A bare marker is pinned only to the digest of a pin of its address that `HEAD` held in its file, read at its old path after a rename git detects, and that the file no longer keeps. Otherwise it drifted: `fix` and the pre-commit hook leave it bare and fail, and `check` names `accept` for it, `--drifted` included.~~

- (c) To `fix --remint`, a block that records no scheme reads as one in which every part of the scheme moved.

- (d) A bare marker takes only the digest of a pin of its address that the file no longer keeps and `HEAD` held in it, or the last commit that held one when `HEAD` holds it bare, read at its old path after a rename git detects. Otherwise it drifted: `fix` and the pre-commit hook fail, and `check` names `accept`.

A conflict that only marker digests make is resolved by `fix` as [fcknw57x1.c](git.md#fcknw57x1) says.

## Check output

The output of `check`, its JSON, its filters and the order of its findings are in [cli/check.md](cli/check.md).

## Messages

An agent acts on what a message says. A message that claims more than the tree shows sends it after a cause that is not there, and one that names no repair leaves it to guess. A digest alone says only that it moved, not which input moved it, so a drifted pin reads the last commit that held it, as `diff` reads a drift, and names what moved, so an agent sent to read a callee reads that callee. Where no commit holds the pin, the message claims nothing it cannot show. The repair it names is an approval, so it asks for a read first. A linter autofix, `cargo clippy --fix`, `ruff check --fix` or `eslint --fix`, rewrites code into code the language may read otherwise, so its drift stays a drift and is read as any other. A label for drifts whose names, literals and calls all stayed was tried and dropped: replaying the published hosts, such drifts were 40 of 3,786, most of them a marker added inside the span, and the label covered a behaviour change among them, a match pattern given `(_)`.

**§ <a id="z0xqn70bp">z0xqn70bp</a> A message states only what the tree shows, and a `check` error that one command can repair names that command.**

- (a) A drifted pin names what moved since the last commit that holds it, under the id it held before a remint, as `diff` reads it: its span or stretch, the code before it, a followed callee by name, an import line, its law or clause text, or each moved part of the scheme it reads. Otherwise it names every input.

- (b) A drifted pin asks to read its span against its law or clause with `diff --law` of its address first, and a report of drifts names one `accept` of every drifted address it may approve, each once, never one call per address.

- (c) A callee that is no longer followed because its one declaration lies outside the directory of the caller's file and its subdirectories is named with that cause alone, in `check` and in `diff`.

- (d) A refused follow mark names the rule that refuses it, by id, and the form that would pass where one does: per candidate a call path or a `use` line that leaves it alone, a call through its type, or the spelling of a known mark. Otherwise it asks to remove the mark.

- (e) When the block records a scheme, a drifted pin under which nothing moved since the last commit that holds it names what moved since the commit that wrote its digest.

- (f) A drifted pin whose digest a commit wrote under this binary's scheme names what moved since that commit, and never the scheme, whatever scheme the block records.

- (g) When `fix --remint` leaves a pin, it names the cause it can show, what the pin reads changed since `HEAD` or no commit shows its digest held under the recorded scheme, then `diff --law` and one `accept` of all their addresses.

A merge brought digests of scheme 25 into a branch whose history recorded 24, and an agent resolved their conflicts by taking the other side. `check` blamed every drift on the scheme and `fix --remint` found nothing to remint, leaving no next step. A remint that then said the code of every pin it left had moved sent the reader after edits that were not there: the last commit to change a file a pin reads may change nothing the pin reads, or be a merge, which writes no digest.

A command names an address of another project qualified with that project's path, which reads alike from every directory of the workspace, so a directory below a project prints what the project prints and each command runs there. A command that takes no address, as `install` or `fix --remint`, reaches another project through a `-C` spelled from the project the run stands in, and runs as printed from that project's directory only.

## Reports

Each report has one structure, printed as text for a person and as JSON for a program. A pipe is no sign that a program reads it: an agent reads a command's text through a pipe, and CI and the hooks pipe the text a person reads. So every report reads the same wherever it goes, and JSON waits for its flag.

**§ <a id="v0nc7pmm7">v0nc7pmm7</a><a id="qv1t5fv0e"></a> `list`, `stats`, `diff` and `check` print their report as text wherever stdout goes, and as JSON under `--json`.**

Asked by the owner on 2026-11-30 for `check`; extended as approved on 2026-12-03.

## List

**§ <a id="kf718b2g7">kf718b2g7</a> `silcrow list` prints the active register: every law of the project's decision notes that is not struck, with its authored clauses.**

- (a) On a TTY the register is paged when it does not fit the screen, and there is no custom interactive view.

Every terminal already has a pager, and an interactive view of its own would be a second interface to keep in step with the first.

An agent about to edit code needs the rules that edit can break, and a whole decision note holds many it cannot touch. The pins already say which code each rule reads, so the same reading answers which rules an edit there drifts, and no second model of the code can disagree with `check`. The drafts of the same notes are promises of that topic still waiting for their code, which the edit may be the one to carry, so they print beside them. Each call reads the whole tree, so a tool asks about many lines in one call and needs to know which line each pin reads.

**§ <a id="k40z0sght">k40z0sght</a> `silcrow list --path <file>[:<line>]` prints each law and clause whose pin reads that file or that line, with its text, the rules an edit there can drift.**

- (a) In the files [kv22y3ap6.k](contract.md#kv22y3ap6) says it reads, a pin reads a line of its span, of the code before it that it hashes, of the YAML keys and scalar entries around it, of an import line spelling a name it calls, or of a body it follows, and each marker printed names which with its `path:line`.

- (b) A file the code walk does not read, a line past its end, and a path outside the project fail.

- (c) `silcrow agent code` tells an agent to run it on a file before it edits it.

- (d) It also prints the drafts of each note that declares a law it prints.

- (e) Each marker printed names every target it reads, as `path` or `path:line` from the project root, in its JSON and, when the call names several targets, in its text.

Proposed by an agent, approved by the owner on 2026-11-20.

## Stats

A law set grows by clauses and a pin by what it follows, and both cost a reader. The figures come from the scan, the parse and the follow index the other verbs already build, so the verb adds no analysis of its own and cannot disagree with them.

**§ <a id="a432vkc9m">a432vkc9m</a> `silcrow stats` prints the size of the project's law set and of what its pins read.**

- (a) Per language, with test code apart and the decision notes and `AGENTS.md` left out, it counts the lines that are not blank, the share a marker's span holds and the share some pin reads, and it counts the markers per active law.

- (b) It counts the drafts and names the oldest with its age.

How much of the code the laws govern shows in the share of its lines a span holds and the share a pin reads, the second near twice the first on the projects that adopted Silcrow first. A decision note and `AGENTS.md` are the Markdown the laws live in, not code they govern, so neither counts there. Whether the laws pay for themselves shows in their history: how often a pin moved, what moved it, and whether the commit that re-pinned it changed a test of its clause too. A re-pin that changed neither its own span nor a test is the closest a history comes to an accept by reflex, or a review for nothing. The causes are the reads `diff` shows a reviewer, so the measure and the review agree on why a pin moved, and it reads git alone, as `log` does. A history holds only what was committed: a drift that `check` stopped and the writer fixed before the commit never reaches it, and the measure cannot count the regressions a pin prevented that way.

A scheme migration reaches a busy branch inside a merge that brings other work, and its own commit often carries hand edits beside the digests, so neither changes only minted tokens. Each pin it re-minted still reads the same code on both sides, so a re-pin whose reads did not move, in a commit across which the recorded scheme of its language moved, is that remint. A followed callee whose only change is the digest of a marker inside it reads the same code, as a span does.

The [theory](theory.md) asks each release for the share of drifts that asked a re-read for nothing, judged on a sample. Only meaning tells a refactor that keeps the behaviour, so git alone gives a floor: the re-pins that followed no edit of what they read.

**§ <a id="bx4hdwv3s">bx4hdwv3s</a> `silcrow stats --history` prints, from git alone, how often each pin of the project moved over the first-parent history of the default branch, or of the range or date it names, what moved it and how each move was settled.**

- (a) A re-pin counts under the first cause that holds, in this order: a remint of its address or of the hashing scheme, its span, the code before it in its function or the attributes that govern it, a followed callee, an import line, the text of its law or clause, any other read, and a span this binary cannot read.

  - (aa) A re-pin is a remint of the hashing scheme when its commit changes the scheme the block of its project records and nothing else but minted tokens, or when nothing it reads moved and the scheme that block records for its file differs from the one it records at the first parent.

- (b) A re-pin counts with a test when its commit writes a marker of its address, or at law grain of a clause of its law, in test code, new or under its id with a new digest. One with no test, whose cause lies beyond its span and is neither a remint nor an unread span, counts as neither.

- (c) Per ISO week of its commit date, it counts the commits, those that change a line inside the span of a marker, the re-pins by cause, the laws and clauses declared and struck, and the markers added.

- (d) It lists each active law and clause of the tree, drafts aside, that no re-pin of the range reached, and per language the marker and end lines of the tree against its other lines that are not blank.

- (e) A re-pin counts under the id its law carries at the end of the range, followed through every remint.

- (f) In total and per week, it counts each re-pin other than a remint whose commit changed only markers, ends and follow marks in each file its pin reads before or after, kept its law text, and gave its pin no line it did not read, and prints their share of those re-pins as the floor of the false-positive rate.

`stats --history` walks the history of the path where the end of its range holds the project, so for a moved nested project its counts start at the commit that moved it there, while `log` follows the move.

## Upgrade

A binary installed from a release has no package manager to say that a newer one is out, so the CLI says it, and replaces itself from the same release assets the installer reads. A development build is built from its source and a release would overwrite that work, and a binary swap has no diff a dry run could show. The notice must never cost a command its result: it reads the network at most once a day, gives up fast, and stays silent wherever no person reads stderr.

**§ <a id="g24nqa18j">g24nqa18j</a> `silcrow upgrade` replaces the running binary with the latest GitHub release of `zifeo/silcrow`, or with the release `--version` names.**

- (a) It replaces nothing without a confirm, which `--yes` gives, and it refuses a development build.

- (b) It runs anywhere: the only tree it reads is the project around it, for the steps of [a4wspz4b2.c](git.md#a4wspz4b2), and a tree it cannot read changes neither what it installs nor its exit status.

- (c) It installs only the archive published under the exact name for its platform, and only when the `.sha256` published beside it matches, failing otherwise, as the installer does.

- (d) When GitHub holds no release by the name it asks for, the latest included, it fails naming that release as not published.

Asked by the owner on 2026-09-01 and 2026-11-16: an auto upgrade.

**§ <a id="nfzrg1qsg">nfzrg1qsg</a> When a newer release is out, a command prints one line on stderr that names `silcrow upgrade`.**

- (a) A command keeps its result and its exit code whatever the notice meets, and a fetch that fails or times out stays silent.

- (b) It reads the network at most once a day, and nothing is fetched or printed where no person reads stderr: off a TTY, in CI, in a development build, and for `hook` and `upgrade`.

Asked by the owner on 2026-11-16.
