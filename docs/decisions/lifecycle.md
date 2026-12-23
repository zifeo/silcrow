# Lifecycle

A law is declared, cited, implemented, and one day retired. The society that edits the tree is multiplayer: people and harnesses write on several branches at once, and nothing coordinates them but the files. So every step of a law's life has to be visible where the law is written, and nothing may disappear unseen, or a marker written last month would silently stop meaning what its author read.

## Four verbs

There is no verb `apply`. A marker on every function would turn the graph into decoration: a reader could no longer tell which comment is load-bearing, so the bound on markers is stated as one a writer can meet rather than as a ratio. A declaration outside a decision note would put a law where no reader looks for one, so code and documentation may only point at a law.

**§ <a id="p9e62dtvr">p9e62dtvr</a> ~~Four verbs act on the graph: declare, cite, retire, and implement.~~**

- (a) Only a decision note declares a law. An implementation may cite a law and never declares one.

- (b) Retiring a law or a clause withdraws it, and its id and its letter stay taken.

- (c) Implementing is a marker in code or documentation, never a written keyword, and the project policy names which surfaces a law owes.

- (d) A marker sits on code that carries the law or the clause it names.

Its (b) held a letter taken even when `squash` erased a clause only the branch knew, against [p3d0xmb3t.a](grammar.md#p3d0xmb3t), and retiring is no verb of its own: it is a step of the model of a law, [sh08cg85f](model.md#sh08cg85f), of a clause, [pxb8k3rpp](model.md#pxb8k3rpp), and of an id, [n78k6apjw](model.md#n78k6apjw). Its successor keeps the other three.

**§ <a id="v28tpyq3p">v28tpyq3p</a> Three verbs act on the graph: declare, cite and implement.**

- (a) Only a decision note declares a law. An implementation may cite a law and never declares one.

- (b) Implementing is a marker in code or documentation, never a written keyword, and the project policy names which surfaces a law owes.

- (c) A marker sits on code that carries the law or the clause it names.

## Drafts

A spec is often written before its code, on a branch or on the default branch itself, and a law that owed its markers at once would fail `check` until the code landed. A draft is declared and active, so a cite, a mention or a plan can name it while it waits for its code. The `?` sits where the writer already looks, on the sign of the head or after the letter of a clause, and it is never hashed, so implementing a draft moves no id and no pin. A marker on a draft would pin code to a promise the tree still calls unimplemented, so the marker is what ends the draft: `fix` drops the `?` that a marker names. A draft may land on the default branch, and a promise that lands there without its code is one a person approves. A published law made a draft again loses the duty its markers paid. So a comparing check names both for the person who merges ([j44p1s9z8.g](compare.md#j44p1s9z8)).

A draft is a promise without its code, and one left waiting for months is forgotten or no longer meant, so its age shows wherever drafts are listed. The age reads the line as written, so a law made a draft again is as old as its `?`, and a reworded draft is a promise restated.

**§ <a id="pxmeee9ra">pxmeee9ra</a> A law head that opens `§?`, or a clause whose letter reads `(<letter>)?`, declares a draft: a law or a clause the tree holds before its code.**

- (a) ~~The draft forms are `**§? <id> <sentence>**`, `**§? +<name> <sentence>**`, the same opened `§!?` for a public promise, `- (<letter>)? <text>` and `- (+)? <text>`, and a `?` anywhere else in a note is text.~~

- (b) Every clause of a draft law is a draft.

- (c) A law or a clause hashes as the same text with or without its `?`, so its law id and every pin, in its own project or in one that pins the law qualified, hold when the `?` comes or goes.

- (d) A draft is a declared and active law or clause: a cite, a mention or a link to it resolves, and its id is minted and taken as any other.

- (e) `list`, `log` and `stats` show which laws and clauses are drafts, and `list` writes each as its note does.

- (f) The age of a draft is the date of the earliest commit that adds its head or its clause line as the tree writes it, its `?` included.

Its (a) named no draft form for a row of a table that letters its rows, so `fix` could only implement such a law whole, and wrote the `?` of a row it kept a draft onto the first `§` of the row's text. Its successor, [pxmeee9ra.g](lifecycle.md#pxmeee9ra), adds the row forms.

- (g) The draft forms are `**§? <id> <sentence>**`, `**§? +<name> <sentence>**`, the same opened `§!?` for a public promise, `- (<letter>)? <text>`, `- (+)? <text>`, and a table row whose first cell opens `(<letter>)?` or `(+)?` under a law whose table letters its rows, and a `?` anywhere else in a note is text.

**§ <a id="wy8jqnvbm">wy8jqnvbm</a> The code and documentation duties bind every active law and clause that is not a draft.**

- (a) ~~A marker that names a draft, a clause of a draft law included, fails `check`, and its message says to drop the `?`.~~

- (b) An adoption owes each address it names once the declaring project drops its `?`.

**§ <a id="t4mm4dk9z">t4mm4dk9z</a> `fix` drops the `?` of each draft that a marker of its project names, so a draft is implemented by its code, its marker and a run of `fix`.**

- (a) When it drops the `?` of a draft law, each clause of it that no marker names takes a `?` of its own and stays a draft.

## Nothing disappears unseen

Git versions the files, and a law that reached the default branch may already be implemented, cited, or read by someone on another branch. Deleting it while it is active would leave their pointers resolving to nothing, or worse, to a later law under the same letter. Silcrow is a review aid, not a gate on history: `check` reads the tree as it stands and does not refuse a deletion that leaves nothing behind. The strike is how a law retires, and its struck text stays where it was declared. A person who abrogates a published strike to shorten a note takes it out of the tree in a change of its own. A deletion is shown where a person approves the change: `diff` lists every law, clause, and alias anchor that the comparison point wrote and the change deleted ([n4fbh9vd4.b](diff.md#n4fbh9vd4)), as removed when the comparison point held it struck and as deleted when nothing struck it first, and a pointer left on a deleted id fails `check` as unresolved.

## Strike

One form, at the site of the law, on every branch, so the diff shows the withdrawal and the law reads as dead where it was declared. Both ids stay legible in the diff: the struck one is dead, the new one is active, and the marker that pointed at the first moves to the second in the same commit. A decision reversed is a successor law, reworded, declared beside the strike, so the record keeps both.

```markdown
**§ 7k2m9x1ab ~~Control plane down: the workload fails open.~~**

**§ 9p4c3m8x2 Control plane down: the workload fails closed.**
```

The example is context only.

**§ <a id="zrj8yeg6g">zrj8yeg6g</a> A law or a clause retires by a strike of its text in place, on every branch.**

- (a) A law is struck as `**§ <id> ~~<sentence>~~**` and a clause as `- (<letter>) ~~<text>~~`. A tilde pair inside backticks is no strike.

- (b) ~~A struck carrying sentence retires the law and every clause under it.~~

- (c) ~~A marker on a struck or retired clause, a tombstone included, fails `check`.~~

- (d) ~~A law that the comparison point held struck and the other side declares active reads in `diff` as revived.~~

- (e) ~~A strike retires the whole of a sentence or a text, and one of a part of it is a form error.~~

- (f) A strike that opens a sentence or a text retires the whole of it, and what follows its closing tildes is the reason of the strike. One that opens further on, or that leaves out a cell of a row, is a form error.

Read as a strike, a part would retire words that stay, and read as active it would bind words its writer took out. The wording that stays is a successor. Writers put the reason of a strike or its successor right after the tildes: all 13 texts an adopted monorepo struck and went on after were such a reason, and none was a part left in force. A writer who meant the rest to stay learns it from the marker, which fails on a retired address.

What a strike does next is written in the models: a struck law retires every clause under it ([sh08cg85f.f](model.md#sh08cg85f), [pxb8k3rpp.e](model.md#pxb8k3rpp)), a marker on a retired address fails ([tavfa9ps9.d](model.md#tavfa9ps9)), and a strike the comparison point holds is terminal: removing its tildes fails a comparing `check`, for a law ([sh08cg85f.g](model.md#sh08cg85f)) as for a clause ([pxb8k3rpp.o](model.md#pxb8k3rpp)), and `diff` shows it revived. A decision reversed is a successor law, reworded. A strike only the branch holds is an edit its writer may undo ([sh08cg85f.h](model.md#sh08cg85f), [pxb8k3rpp.l](model.md#pxb8k3rpp)).

## Contradictions

Later-wins needs a total order git does not supply, and more-specific-wins needs a judge. Neither is deterministic, so a contradiction is a defect the writer resolves, and the resolution is visible as a strike beside its successor.

**§ <a id="jnxf0eakp">jnxf0eakp</a> Two active laws that contradict each other are a defect, resolved by striking one and declaring its successor under a new id.**

- (a) The two laws stand equal until the strike, whatever their order, their scope or their cites.

- (b) A person resolves a contradiction: `check` may warn on one and passes it.

- (c) A condition that narrows a law is a clause of that law.

## Squash

On a branch the note is a journal of amendments: designs tried and dropped before anyone else read them. `squash` gives the notes squash-merge semantics: what the default branch never held active was never a rule in force for any reader, so it goes, and what it held active stays exactly as written, struck text included. `squash` erases, it never abrogates: only `compress` retires what the default branch held active. A clause born and struck on the branch goes like a law born there. One a compound `squash` keeps hangs under stays, so no compound loses its parent. The rule is one predicate, read from git: the first-parent history of the default branch up to the comparison point, the fork point on a branch and `HEAD` on the default branch. So `squash` leaves the same tree before the merge and after a merge commit or a squash merge, and a comparing `check` takes in review the erasure it would take pushed. A fast-forward is no merge: it lands the branch's commits on the default branch as its own, so what they held active the default branch held, and stays. Only the tokens differ: an id or a letter erased before the merge is free again, since no reader outside the branch held it, and one the default branch held for a commit, even struck, stays taken. A write on the default branch skips the review a pull request gives, so `squash` writes there only when a person asks for it with `--on-default-branch`. A tree that is not yet squashed is legible, not broken, so nothing runs `squash` behind a person's back.

**§ <a id="n5tk6t1rx">n5tk6t1rx</a> ~~`squash` is a step a person runs by hand.~~**

- (a) Its base is the fork point with the default branch, or on that branch the first parent of `HEAD`, and it runs on a branch before its merge or on the default branch right after it.

**§ <a id="m2gcm2ckr">m2gcm2ckr</a> `squash` is a step a person runs by hand, and it erases the same before the merge and after it.**

- (a) Its comparison point is `HEAD` on the default branch, and elsewhere the newest commit of the first-parent history of the default branch that the fork point holds, so a detached `HEAD` and a branch at one commit share it.

- (b) On the default branch it writes only with `--on-default-branch`.

- (c) It erases a struck law or clause that the first-parent history of the default branch held active in no commit up to its comparison point, whether the branch bore it or a merge brought it.

A squash run on the default branch by mistake rewrites what others hold, so it runs by hand before the merge, and on the default branch only behind a flag.

What `squash` erases and keeps is the row of `squash` in the models: a struck law the default branch never held active is erased ([sh08cg85f.j](model.md#sh08cg85f)), a struck clause it never held active is erased unless a compound it keeps hangs under it ([pxb8k3rpp.g](model.md#pxb8k3rpp), [pxb8k3rpp.h](model.md#pxb8k3rpp)), so no compound loses its parent, a struck mention of what it erases goes with it, and the id or the letter it frees is free again unless the default branch held it ([n78k6apjw.f](model.md#n78k6apjw)). The words around that mention stay as written: a sentence that led to it, as `see` before it, is the person's to mend.

**§ <a id="mstqr8xqs">mstqr8xqs</a> `squash` deletes what was never published and keeps every letter it leaves taken.**

- (a) ~~A struck law absent from the base is deleted with its body and its clauses. A struck law present at the base stays as it is, for `accept` to remove.~~

- (b) ~~A struck clause becomes the tombstone `(<letter>) **Retired.**` without its body, except one absent from the base with an active compound under it, which stays as written so no compound loses its parent.~~

- (c) ~~It refuses, and writes nothing, while a marker or a cite outside the removed lines names a clause or a law it would remove or tombstone. It names each one.~~

- (d) Every id it leaves reads as it did before the squash.

- (e) It erases a law or a clause with its body and the blank line above it.

- (f) A struck law the default branch held active stays as written, with each clause it held active and every clause a held one nests under, and loses every other clause.

- (g) It refuses, and writes nothing, while a marker, a cite, a mention, or a struck mention in another project or in the text of a law, outside the erased lines names a clause or a law it would erase, so no erased letter is given again under a name that still points at it. It names each one.

## Retirement and abrogation

A struck law stays in its note as the record of how the product changed, the way a repealed article stays in a code, and an agent that loads the note reads that history without asking git. So retiring a law deletes what pointed at it and leaves its text: `accept` on a struck law or clause takes its markers, explicit ends and adoptions in every project, and re-pins the pins around them, which held before they went, rather than handing them back as drifts. It does the same on a branch and on the default branch, so its result never depends on what the published tree holds.

A mention of a retired address in the documentation is struck with it, so the guide keeps the history and reads it as history; a cite in the text of another law stays as written, since rewriting it would change that law. A note that keeps every strike grows, and its struck text costs a reader's context while `note-words` counts only active text. Abrogation answers that: `compress` is the explicit step a person takes to shorten a note, in a change of its own that a person reviews, never a routine step of a retirement. A law leaves the tree with every pointer that only existed for it, and git keeps the record. A clause of a law that stays becomes a tombstone, the only reservation of its letter that `check`, which reads the tree alone, can hold against the same letter written again by hand: a clause line carries no id, so git cannot find a letter in history the way it finds an id. A removed law needs no such line: its head carried its id, `git log -S` finds the id in the published history, and the id stays taken ([cmx8g7zp2.b](identity.md#cmx8g7zp2)). `compress` waits for the published strike for two reasons. A branch forked before the strike must first read the law as retired. And `diff` can then tell the two apart: what the comparison point held struck and the change dropped is removed, what it held active is deleted.

The state each step leaves is a row of a model: `accept` of a struck address is [sh08cg85f.i](model.md#sh08cg85f) and [pxb8k3rpp.f](model.md#pxb8k3rpp), `compress` is [sh08cg85f.k](model.md#sh08cg85f) and [pxb8k3rpp.i](model.md#pxb8k3rpp), and what they do to each pointer is [tavfa9ps9](model.md#tavfa9ps9). The laws below keep their refusals, their messages and their re-pins.

**§ <a id="vw7bmw3s3">vw7bmw3s3</a> ~~`accept <id>` on a struck law removes it from the tree with everything that only existed for it, once the published tree holds it struck or never held it.~~**

- (a) It deletes the law with its body, its clauses and its alias anchors, and in every project of the workspace each marker, explicit end and adoption of it and each line that holds nothing but references to it. No other line changes.

- (b) It refuses, and writes nothing, while the text of another law or a sentence of prose cites the law. It names each one.

- (c) While the published tree holds the law active, it deletes only the markers, explicit ends and adoptions of the law, and the struck text stays. On a struck clause it does the same for that clause alone.

- (d) A pin that held before the removal, and whose span or followed callee the removal moved, is re-pinned in the same run. A pin that had drifted stays drifted.

- (e) What it removes reads struck in its note: a struck law, or a struck clause.

- (f) A struck clause, a tombstone or an alias anchor that no law of its note holds fails `check`.

**§ <a id="a74wk4ecd">a74wk4ecd</a> `accept <address>` on a struck law or clause deletes its markers, explicit ends and adoptions in every project of the workspace, and its struck text stays in its note.**

- (a) It acts alike on a branch and on the default branch, whatever the published tree holds.

- (b) ~~A pin that held before, and whose span or followed callee a deleted marker moved, is re-pinned in the same run. A pin that had drifted stays drifted.~~

- (c) What it unmarks reads struck in its note: a struck law, a struck clause, or a clause of a struck law.

- (d) It strikes in place each mention of that address in the Markdown and MDX documentation of every project, `~~§ <address>~~`, leaves a mention in any other file as written, where it warns, and leaves a cite in the text of a law as written.

What (b) said of one verb, [pzfzza8xe](model/markers.md#pzfzza8xe) says of each.

**§ <a id="wt9yvd3gw">wt9yvd3gw</a> `compress <address>...` abrogates each struck law or clause it names whose strike the published tree holds.**

- (a) A law leaves the tree with its body, its clauses and its alias anchors, and in every project of the workspace each marker, explicit end and adoption of it and each line that holds nothing but references to it. No other line changes.

- (b) A struck clause of an active law becomes the tombstone `(<letter>) **Retired.**` without its body, and its markers, explicit ends and adoptions go as a law's do.

- (c) It refuses, names each reason, and writes nothing while an address it names is active, its strike is not held by the published tree, or the text of another law or a sentence of prose cites it.

- (d) A pin that held before, and whose span or followed callee the abrogation moved, is re-pinned in the same run. A pin that had drifted stays drifted.

- (e) A struck clause, a tombstone or an alias anchor that no law of its note holds fails `check`.

- (f) Its base is the fork point with the default branch. On the default branch it writes only with `--on-default-branch`, and its base is then `HEAD`.
