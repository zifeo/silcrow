# Diff

`check` says whether the graph holds. It does not say what a person approves when they accept a change. `silcrow diff` is the review for that reading. Like `git diff`, it compares any two git refs, and it prints the change law by law: the text of each law and clause the change touched, then the code and docs that moved for it, so the reviewer reads the obligation and its code side by side. It ends with the changes no law governs. Comparison is local git. Display is [delta](https://github.com/dandavison/delta), or the TTY pager when delta is absent.

## What is shown

A comparing check names a change for the person who merges, who reads it in the packet. A change it names that `diff` does not show would leave that person nothing to read, so `diff` shows at least what a comparing check names, and every change to a law, a clause, a cite or a marker besides. Nothing deleted disappears unseen: a deletion reads as removed when the comparison point had struck it first, and as deleted when nothing struck it. A remint changes the words of a law and keeps its decision, so it reads as one law whose text changed, under both ids, never as a retirement beside a new law.

A pin that kept its digest can still hide a change: what it reads may have moved under a stable token, or its token may move for nothing but a new hashing scheme. The first is shown so it is read before `accept` takes it. The second folds into one line, since a hundred identical remint patches would bury the one real change, and it folds only when the remint is provable from both sides. When the block of the project at the comparison point records another version of a part of the scheme, this binary cannot read the digests it wrote for the pins that read that part, so those pins count as held there, and one red under its own scheme still folds.

**§ <a id="n4fbh9vd4">n4fbh9vd4</a> `silcrow diff` shows every change, against a comparison point, to a law, a clause, a cite or a marker, and at least every change a comparing check names.**

- (a) A law or a clause active at the point is retired when the other side strikes it, and one active only on the other side is new. A law whose id the other side keeps as an alias anchor of another head is one entry, reminted from the old id to the new, with its text change.

- (b) One that the point writes and the other side does not is removed when the point held it struck and deleted otherwise, and is shown with its last text and its clauses.

- (c) A pin whose digest held is shown as a drift when anything it reads moved: its span, the code it reads before its span, the YAML keys above its span and scalar entries around it, a followed callee, what a call resolves to, or the text it is bound to.

- (d) Pins whose only change is a hashing scheme remint fold into one line, and only when everything they read is the same on both sides and the scheme this binary implements reads the compared digest from both.

- (e) A pin that `diff` cannot read on either side fails the diff, named, and is never folded or dropped.

- (f) Each side reads the notes its own blocks declare, in the projects it holds, and keys a law by its project and its id. A nested project is read by its own `diff` or by `--all`, and one the comparison touched and left unread is named.

- (g) A law or a clause made a draft, no longer a draft, or new as one is shown with that transition, and the TTY writes its `?` as the note does.

- (h) A law made a public promise or made plain is shown with that transition, and the TTY writes its `!` as the note does.

- (i) A law whose context, the prose between its head and its clauses, reads otherwise on the two sides is shown with that context on both sides, as a change of its context.

- (j) A nested project whose `AGENTS.md` git reads as renamed since the point is read as moved: its own `diff` reads the point's side where the point held it, and its laws keep their pairing under the key of its new path.

- (k) A committed range is read from a checkout that holds every project its end holds, and one whose end holds a project the checkout lacks names that project and reads nothing.

## The comparison point

Git already knows every way to name a revision, and a grammar of its own would only disagree with it, so the arguments of `diff` are the revisions `git diff` takes and nothing else: a token that reads as both a commit and a law id keeps one meaning. A revision is compared with the worktree, so the review covers work not yet committed. A range is two commits, so the worktree has no part in it. A rename reads as a move, so a moved note or code file does not read as a deletion beside a new law.

**§ <a id="cme63msgx">cme63msgx</a> `diff` compares the published tree, or the revision its argument names, against the worktree, or compares the two ends of the range its argument names.**

- (a) Its arguments are revisions as `git diff` takes them: none, one revision, two revisions or `<a>..<b>` for their two ends, and `<a>...<b>` from their merge-base, each passed to git unmodified. One git cannot resolve fails with git's own message and a line naming the arguments `diff` takes, or, when it reads as a law address, naming `--law`.

- (b) A revision is compared with the worktree, uncommitted and untracked work included, and a range compares its two ends as committed.

- (c) A renamed file is read at its old path on the comparison side and at its new path on the other, and keeps its laws and its pins.

- (d) `--law <address>`, repeatable, keeps the laws and clauses it names, and an address that no law of either side declares fails.

- (e) Each end of a range names the commit git resolves for it in the repository where the run starts, so `HEAD` and a revision relative to it name the same commits in every spelling of the range.

## Review by law

The file is not the unit of the review: the law is. A reviewer, a person or another agent, judges one rule at a time, so everything that moved for a rule sits under it, whatever file or language holds it. A path is a place inside the rule. The reader's attention is finite, so the riskiest change comes first: a law takes the riskiest status of its addresses, and an address the riskiest of its changes. A drift that moved its own span is an edit of the code that decides the law, while one that moved only a callee, an import or its text is read through what it calls, so within a rank the first comes first.

**§ <a id="yjrm4q97t">yjrm4q97t</a> `diff` prints one entry per law the change touched, holding its sentence, each clause it touched, and under each address every place that moved for it.**

- (a) A place is a file, holding its pins on both sides, the code they read beyond their spans, and the followed callees that changed.

**§ <a id="kp6eeyee6">kp6eeyee6</a><a id="x6knpe5fd"></a> The review lists the laws by risk: deleted, retired, removed, then laws with updated pins, new laws, text changes, and the rest.**

- (a) A law with an address made a draft, or made plain, ranks after the removed ones, since the `?` or the dropped `!` drops a duty its markers paid.

- (b) Within one rank, a law one of whose drifts moved its own span comes before a law whose drifts moved only what its spans read.

## Placement

A marker is a claim, by a person or an agent, of where a decision lives, and review judges that claim ([theory](theory.md), P4). Most of the deciding code a first neutral audit found unread sat beside a marker placed on the wrong code: a `§ one` on a binding whose use decides, a `§ end` before the statement that takes effect, a result its caller words, the same law decided at another site. Telling a deciding line from plumbing takes meaning, so the pin keeps reading what it read, and the review puts beside each new or moved pin the lines that judgement needs, found by name as a pin finds its callees, for the reviewer to judge. Lists are short because attention is the budget (P3). A change that only moves markers, ends and marks keeps every behaviour and still changes what each pin covers, so its pins are read together, once per change, as one placement item.

**§ <a id="b97mwqfe3">b97mwqfe3</a> Under each new or moved pin, the review lists what judging its place needs: the code that left or entered its read, the lines after its span that use what it binds or writes, the callers in its file of a function whose result it reaches, and the calls it follows to no body, with their declarations.**

- (a) A line left or entered a pin's read when both sides hold it and only the pin's read of it changed, and a body when both sides declare it and only the pin's following of it changed.

- (b) A use after the span is a read, later in the function around the span, of a local the span binds, assigns, or calls a method on in a statement of its own, in a language whose locals the shape numbers.

- (c) Each list shows its first five lines, each with its `path:line`, and counts the rest.

- (d) The pins of a change that moved only through marker, `end` and mark lines, under the same text and construct, with every file they read holding the same code on both sides without those lines, fold into one placement item after the laws, each with its address, its place and its lists.

- (e) Of the lines that left a pin's read, those a pinned span nested in its span now holds are named once per nested pin, by its address and their count.

`fix` re-pins with no reading a pin that only the pinned spans nested in it moved, [t01d8tt8q](model/markers.md#t01d8tt8q), so the review says which nested pin cut what out of it, where a reader sees the read it lost. Asked by the owner on 2026-12-08.

## Under no law

A change no marker covers is either free of rules or carries a rule nobody declared, and only a reader can tell which. So the review ends with it, and the reader judges whether a rule hides there. A `--law` review reads only the laws it names, so it leaves this section out. An import line that a pin reads is governed by no marker, so its edit is listed here, under no law. A line whose two sides read alike once comments go and whitespace collapses runs as it ran, and test code verifies a behaviour without deciding it: on a blind sample of 30 hunks under no law, 10 were such lines, and none of the 8 that changed a behaviour a law states was.

**§ <a id="gtp41g8tf">gtp41g8tf</a> The review ends with each changed line that no marker covers and no pin reads, so a reviewer sees what no law governs.**

- (a) A marker governs its line and its span, a pin the code it reads beyond its span and each body it follows, and a decision note the lines of its laws, the context between a head and its clauses included, its clauses and its cites.

- (b) A run of changed lines is listed when its two sides read otherwise once comments go and whitespace runs collapse, as [k6rfj5k37.a](contract/normalisation.md#k6rfj5k37) and [k6rfj5k37.e](contract/normalisation.md#k6rfj5k37) read them, and a changed line when it lies outside test code, as [kwxna1ebv](projects.md#kwxna1ebv) reads it.

## One review

The review has one structure, whoever reads it. A person at a terminal reads patches, painted in their language, and needs no prose around them. A program reads JSON, under the flag [v0nc7pmm7](cli.md#v0nc7pmm7) gives every report. An agent that reviews another's change needs the patches and the question to answer under each law, so the packet is what one agent hands another, and the plain review shows the same patches without its prose. Every path reads from the workspace root, so the files of two projects never read as one. Replaying the published hosts, 662 shared causes appeared in 55 of the 139 commits with a drift, read by up to 51 places each, so a shared cause names the accept of exactly those places, where a re-pin of every drift in its file would approve drifts of other causes too.

**§ <a id="t0jfkh0n1">t0jfkh0n1</a><a id="pzp9mfhph"></a> `diff` prints the review as patches alone, as JSON under `--json` and as a markdown packet under `--md`, all of one structure with every path read from the workspace root.**

- (a) The packet asks under each law whether its places do what its text says, and under no law whether a change carries a rule that lacks a law or a marker.

A line patch shows a reworded sentence as two whole lines to compare by eye, and a changed row of a table as a line cut from its header. The packet is read as markdown, so it shows a change of a law on the structure its note writes, and keeps the patch folded under it for the reader who wants the lines. A fence is shown as its text on both sides, since Silcrow models no language and a mermaid diagram is one. A text that did not change reads as itself, never as a patch with no change in it.

- (b) The packet shows a changed law or clause as its new text, each changed run of words written `~~old~~ **new**`.

- (c) It shows a changed table as a table, each changed row marked and each changed cell written `~~old~~ **new**`, and a row clause with its letter cell.

- (d) It shows a changed list as a list, each added, removed or changed item marked.

- (e) It shows a changed fenced block, a diagram or any other, as its text before and after, each in a fence of its own, then the lines that changed.

- (f) Under each of these views, the raw patch of the text stays, folded.

- (g) A law or a clause whose text did not change shows its text as it reads, with no patch.

- (h) A place whose code did not change, under a law or clause whose text did not change, is listed in the packet by its path and line alone, with no patch.

- (i) ~~A changed input that more than one place reads, a followed callee or the YAML keys and entries around a span, shows once under shared causes, with each law and pin that reads it and one `accept` per project of exactly their addresses, and each place names it rather than repeat its patch.~~

- (j) A changed input that more than one place reads, a followed callee or the YAML keys and entries around a span, shows once under shared causes, with each law and pin that reads it and one `accept` of exactly their addresses, and each place names it rather than repeat its patch.

A function that a pin starts reading may have been there all along. Presenting its whole body as an addition makes the change that brought it into scope harder to find.

- (k) When a pin starts following a function, the review folds its body and gives its line count only if the same file on each side identifies one function of that name with identical source. Otherwise the review shows the full addition.

A pin of another project's law whose qualifier a move of that project rewrote shows under the law as each spelling names it, the old address removed and the new one added: the review reads the move as the drift it is ([kv22y3ap6.m](contract.md#kv22y3ap6)).
