# Lifecycle

A law is declared, cited, implemented, and one day retired. The society that edits the tree is multiplayer: people and harnesses write on several branches at once, and nothing coordinates them but the files. So every step of a law's life has to be visible where the law is written, and nothing may disappear unseen, or a marker written last month would silently stop meaning what its author read.

## Four verbs

There is no verb `apply`. A marker on every function would turn the graph into decoration: a reader could no longer tell which comment is load-bearing, so the bound on markers is stated as one a writer can meet rather than as a ratio. A declaration outside a decision note would put a law where no reader looks for one, so code and documentation may only point at a law.

**§ <a id="p9e62dtvr">p9e62dtvr</a> Four verbs act on the graph: declare, cite, retire, and implement.**

- (a) Only a decision note declares a law. An implementation may cite a law and never declares one.

- (b) Retiring a law or a clause withdraws it, and its id and its letter stay taken.

- (c) Implementing is a marker in code or documentation, never a written keyword, and the project policy names which surfaces a law owes.

- (d) A marker sits on code that carries the law or the clause it names.

## Drafts

A spec is often written before its code, on a branch or on the default branch itself, and a law that owed its markers at once would fail `check` until the code landed. A draft is declared and active, so a cite, a mention or a plan can name it while it waits for its code. The `?` sits where the writer already looks, on the sign of the head or after the letter of a clause, and it is never hashed, so implementing a draft moves no id and no pin. A marker on a draft would pin code to a promise the tree still calls unimplemented, so the marker is what ends the draft: `fix` drops the `?` that a marker names. A draft may land on the default branch, and a promise that lands there without its code is one a person approves. A published law made a draft again loses the duty its markers paid. So a comparing check names both for the person who merges ([j44p1s9z8.g](compare.md#j44p1s9z8)).

A draft is a promise without its code, and one left waiting for months is forgotten or no longer meant, so its age shows wherever drafts are listed. The age reads the line as written, so a law made a draft again is as old as its `?`, and a reworded draft is a promise restated.

**§ <a id="pxmeee9ra">pxmeee9ra</a> A law head that opens `§?`, or a clause whose letter reads `(<letter>)?`, declares a draft: a law or a clause the tree holds before its code.**

- (a) The draft forms are `**§? <id> <sentence>**`, `**§? +<name> <sentence>**`, the same opened `§!?` for a public promise, `- (<letter>)? <text>` and `- (+)? <text>`, and a `?` anywhere else in a note is text.

- (b) Every clause of a draft law is a draft.

- (c) A law or a clause hashes as the same text with or without its `?`, so its law id and every pin, in its own project or in one that pins the law qualified, hold when the `?` comes or goes.

- (d) A draft is a declared and active law or clause: a cite, a mention or a link to it resolves, and its id is minted and taken as any other.

- (e) `list`, `log` and `stats` show which laws and clauses are drafts, and `list` writes each as its note does.

- (f) The age of a draft is the date of the earliest commit that adds its head or its clause line as the tree writes it, its `?` included.

**§ <a id="wy8jqnvbm">wy8jqnvbm</a> The code and documentation duties bind every active law and clause that is not a draft.**

- (a) A marker that names a draft, a clause of a draft law included, fails `check`, and its message says to drop the `?`.

- (b) An adoption owes each address it names once the declaring project drops its `?`.

**§ <a id="t4mm4dk9z">t4mm4dk9z</a> `fix` drops the `?` of each draft that a marker of its project names, so a draft is implemented by its code, its marker and a run of `fix`.**

- (a) When it drops the `?` of a draft law, each clause of it that no marker names takes a `?` of its own and stays a draft.

## Nothing disappears unseen

Git versions the files, and a law that reached the default branch may already be implemented, cited, or read by someone on another branch. Deleting it while it is active would leave their pointers resolving to nothing, or worse, to a later law under the same letter. Silcrow is a review aid, not a gate on history: `check` reads the tree as it stands and does not refuse a deletion that leaves nothing behind. The strike is how a law retires, and the removal of a published strike is how it leaves the tree. A deletion is shown where a person approves the change: `diff` lists every law, clause, and alias anchor that the comparison point wrote and the change deleted ([n4fbh9vd4.b](diff.md#n4fbh9vd4)), as removed when the comparison point held it struck and as deleted when nothing struck it first, and a pointer left on a deleted id fails `check` as unresolved.

## Strike

One form, at the site of the law, on every branch, so the diff shows the withdrawal and the law reads as dead where it was declared. Both ids stay legible in the diff: the struck one is dead, the new one is active, and the marker that pointed at the first moves to the second in the same commit. A struck law that comes back to life is a decision reversed, and it reads as one.

```markdown
**§ 7k2m9x1ab ~~Control plane down: the workload fails open.~~**

**§ 9p4c3m8x2 Control plane down: the workload fails closed.**
```

The example is context only.

**§ <a id="zrj8yeg6g">zrj8yeg6g</a> A law or a clause retires by a strike of its text in place, on every branch.**

- (a) A law is struck as `**§ <id> ~~<sentence>~~**` and a clause as `- (<letter>) ~~<text>~~`. A tilde pair inside backticks is no strike.

- (b) A struck carrying sentence retires the law and every clause under it.

- (c) A marker on a struck or retired clause, a tombstone included, fails `check`.

- (d) A law that the comparison point held struck and the other side declares active reads in `diff` as revived.

## Contradictions

Later-wins needs a total order git does not supply, and more-specific-wins needs a judge. Neither is deterministic, so a contradiction is a defect the writer resolves, and the resolution is visible as a strike beside its successor.

**§ <a id="jnxf0eakp">jnxf0eakp</a> Two active laws that contradict each other are a defect, resolved by striking one and declaring its successor under a new id.**

- (a) The two laws stand equal until the strike, whatever their order, their scope or their cites.

- (b) A person resolves a contradiction: `check` may warn on one and passes it.

- (c) A condition that narrows a law is a clause of that law.

## Squash

On a branch the note is a journal of amendments. On the default branch it is the current law, and git holds the chronology. `squash` gives the notes squash-merge semantics: what only lived on a branch was never published, so it goes, and what was published keeps the record a reader needs. A clause letter stays either way, as a one-line tombstone, since a letter that came back would give an old `id.c` a new meaning. The base is decidable from git, which is what makes the branch-born case safe to delete. Run late on the default branch, the first parent already carries the law, so a late run can leave a tombstone it could have removed, and it never removes a published law. A tree that is not yet squashed is legible, not broken, so nothing runs `squash` behind a person's back.

**§ <a id="n5tk6t1rx">n5tk6t1rx</a> `squash` is a step a person runs by hand.**

- (a) Its base is the fork point with the default branch, or on that branch the first parent of `HEAD`, and it runs on a branch before its merge or on the default branch right after it.

**§ <a id="mstqr8xqs">mstqr8xqs</a> `squash` deletes what was never published and keeps every letter it leaves taken.**

- (a) A struck law absent from the base is deleted with its body and its clauses. A struck law present at the base stays as it is, for `accept` to remove.

- (b) A struck clause becomes the tombstone `(<letter>) **Retired.**` without its body, except one absent from the base with an active compound under it, which stays as written so no compound loses its parent.

- (c) It refuses, and writes nothing, while a marker or a cite outside the removed lines names a clause or a law it would remove or tombstone. It names each one.

- (d) Every id it leaves reads as it did before the squash.

## Removal

A strike keeps a published law in its note so that every branch reads it as retired before it goes. Once the published tree holds the strike, the text has done that work, and a note that kept every retired law forever would bury the active ones. The removal is the second half of a retirement, in a change of its own that a person reviews: the law goes with every pointer that only existed for it, and git keeps the record. It waits for the published strike for two reasons. A branch forked before the strike must first read the law as retired. And `diff` can then tell the two apart: what the comparison point held struck and the change dropped is removed, what it held active is deleted. A removal touches only what pointed at the law, and the pins around a deleted marker held before it went, so they are re-pinned with it rather than handed to `accept` as drifts.

A clause of a law that stays is never removed. Its tombstone is one line, and it is the only reservation of its letter that `check`, which reads the tree alone, can hold against the same letter written again by hand. A clause line carries no id, so git cannot find a letter in history the way it finds an id. A removed law needs no such line: its head carried its id, `git log -S` finds the id in the published history, and the id stays taken ([cmx8g7zp2.b](identity.md#cmx8g7zp2)).

**§ <a id="vw7bmw3s3">vw7bmw3s3</a> `accept <id>` on a struck law removes it from the tree with everything that only existed for it, once the published tree holds it struck or never held it.**

- (a) It deletes the law with its body, its clauses and its alias anchors, and in every project of the workspace each marker, explicit end and adoption of it and each line that holds nothing but references to it. No other line changes.

- (b) It refuses, and writes nothing, while the text of another law or a sentence of prose cites the law. It names each one.

- (c) While the published tree holds the law active, it deletes only the markers, explicit ends and adoptions of the law, and the struck text stays. On a struck clause it does the same for that clause alone.

- (d) A pin that held before the removal, and whose span or followed callee the removal moved, is re-pinned in the same run. A pin that had drifted stays drifted.

- (e) What it removes reads struck in its note: a struck law, or a struck clause.

- (f) A struck clause, a tombstone or an alias anchor that no law of its note holds fails `check`.
