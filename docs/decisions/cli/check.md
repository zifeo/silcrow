# Check output

Output says what to do next, not what went right. A line per resolved reference would bury the one error that matters, so it waits for `--verbose`, and a summary that counted lines nobody can see would be a claim nobody can check.

**§ <a id="cd5y5pa34">cd5y5pa34</a> By default `check` prints only what needs an action, followed by one summary line.**

- (a) Every error and every warning is printed. A resolved reference and an absent optional marker print a line only under `--verbose`, and each count of the summary matches the lines it stands for.

- (b) ~~It prints each draft address with its text and its age under a heading of its own, as neither an error nor a warning, since each waits for its code, and the summary line counts the drafts.~~

- (c) When a parse error keeps pins from being hashed, it prints that error once, at its file and line, then the count of those pins and each pin on a line of its own, and names the conflict markers the file holds as [fcknw57x1.d](../git.md#fcknw57x1) says.

- (d) It prints each draft address with its text and its age under a heading of its own, as neither an error nor a warning, and the summary line counts the drafts, but for each draft that [k4b5m9ywj.b](../compare.md#k4b5m9ywj) names as an error.

A draft waits for its code. Since 2026-12-07 a project may refuse one at the merge, so (d) took the place of (b).

One file that does not parse, often a merge left half done, sits in the closure of hundreds of pins across files that have nothing else in common. A line per pin repeating the same cause buries the one repair, while a pin left out would hide that its rule is unchecked.

An editor, a bot or an agent reads the findings of `check` as data, and a line meant for a person changes its words when its advice improves. So `check` also prints them as JSON whose fields only grow, under the flag [v0nc7pmm7](../cli.md#v0nc7pmm7) gives every report. A program that acts on a finding needs the address it names and what moved under a drift, never a pattern over words that change.

**§ <a id="gbcb9abtz">gbcb9abtz</a> `check --json` prints its findings as one JSON object, of the schema the README documents, in place of the text report, with the same exit status.**

- (a) Each finding carries its kind, `error`, `warning`, `draft` or `named`, its project, the file, line and address it names where it names one, what moved under a drifted pin where the report names it, and its text as the text report prints it.

- (b) A comparing check prints its packet on stderr, and a check under `CI` that compares nothing says so on stderr, so stdout holds the object alone.

- (c) Each field keeps its name and its meaning in every later release, and new fields may join them.

Asked by the owner on 2026-11-30: a `check --json` output, where findings were read with grep.

In a repository of hundreds of laws, an agent that edited one file needs the findings it can act on, and a person on one team those of its project, which `silcrow -C <dir> check` checks alone. A filter that passed a broken graph without saying so would make a green run a claim nobody can check, and CI runs `check` unfiltered, so a filtered run speaks for what it kept. An edit of a followed body drifts pins in other files, so a filter that kept only the lines naming the edited file would pass while the drift it caused waits elsewhere, and a path that names nothing a project reads would pass on nothing.

**§ <a id="awnw08yp4">awnw08yp4</a> `check --path <file>` keeps the findings in that file, and a filtered `check` fails only on a finding it keeps.**

- (a) `--path` is repeatable and reads a path from the working directory, and a path outside the workspace, a path that names no file, or a file no project reads as code, a decision note or its `AGENTS.md`, fails.

- (b) A finding outside the filter is neither printed nor counted, and the summary line names the filter.

- (c) A finding is in a file when it names that file, or when it is a drifted pin that reads the file, as [kv22y3ap6.k](../contract.md#kv22y3ap6) defines the files a pin reads.

Asked by the owner on 2026-11-30: a `--path` filter on `check`; extended to fail only on a finding it keeps, as approved on 2026-12-03.

## Own findings first

A large repository adopts its laws over months, and its default branch carries errors nobody has repaired yet. A person who sees them mixed with the errors their own change caused cannot tell which are theirs, and fixes neither. The files a change touched since it left the default branch are the ones it answers for, and a drifted pin moves for any file it reads, so a change to a followed body or to the note of its law makes that drift its own. A finding that names no file cannot be placed, so it stays with the change rather than be called old. The grouping only orders what `check` prints: a debt the branch found is still an error, so the exit status stays. A new homonym, a deleted body or a new test glob moves a pin through no file it reads, and on the largest published host 55 of 100 commits add, delete or rename a file, so such a drift is placed by whether its pin held at the fork point.

**§ <a id="j7vy53sbp">j7vy53sbp</a> A `check` prints first the findings of its change, then under a heading of their own the findings already there at the fork point with the default branch.**

- (a) A finding is of the change when it names no file, when the file it names changed since the fork point, in a commit, the index or the worktree, or when it is a drifted pin that reads a changed file, as [kv22y3ap6.k](../contract.md#kv22y3ap6) defines the files a pin reads.

- (b) The fork point is the merge-base of `HEAD` with the default branch, or `HEAD` on the default branch, and a comparing check reads its comparison point instead.

- (c) `check --json` gives each finding `own`, `true` or `false`, or `null` where no fork point can be read, outside git, before the first commit, or with the default branch absent, and a text report then says why once.

- (d) The grouping changes no finding, no count and no exit status, and a comparing check prints its findings in one list.

- (e) When the change adds, deletes or renames a file or edits a block, a drifted pin that held at the fork point is of the change too, and `check --path` of one of those files keeps it: a new homonym, a removed body or a new test glob moved it.

- (f) A finding that names a law the change declares otherwise than the fork point, by its head, its body, a clause or a strike, is of the change too, wherever it stands.

- (g) An `AGENTS.md` whose only change since the fork point is a change of `default-branch` that has not applied, as [f46qcnawn.d](../compare.md#f46qcnawn) says, counts as unchanged for (a) and (e).

## Wide pins

A pin that reads far more than its law needs drifts on every edit of what it reads, and people learn to accept drifts unread. `stats` showed such pins, but people look at `check`. An adopted monorepo held a pin reading 748 KB and 478 bodies, and no block attribute set a bound, so the bound is the product's, read off the measured pins.

**§ <a id="wwam5ewba">wwam5ewba</a> `check` warns on a pin that reads more than 64 KiB or follows more than 64 bodies, naming its bytes and its bodies and advising a narrower span.**

- (a) The warning names the followed body that adds the most bytes to the read, with its file and its bytes.

On 2026-12-01 Silcrow's own tree held 995 pins and the adopted monorepo 17,273. Over both, the median pin read 1 KB and one body, the 99th percentile 30 KB and 22 bodies, the 99.5th 52 KB and 40, the 99.9th 66 KB and 82. The bound of 64 KiB or 64 bodies sits past the 99.5th percentile, 64 times the median read, and `check` flags 22 pins in Silcrow and 15 in the monorepo's `check --all`.

The bytes of a wide pin sit mostly in a few followed bodies: the widest pin of the audit read 54 KB of followed bodies over 10 files and 2 KB of its own span. A count alone does not say where a boundary, a `silcrow:technical` mark or a narrower span cuts the most.
