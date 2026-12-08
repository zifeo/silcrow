# Grammar

How the CLI reads a law out of markdown: where the head sits, how clauses are addressed, how a note cites a law without declaring one, and what `fix` repairs against what `check` fails. The head is the only strict structure in a note. Everything around it is free prose, so the grammar has to be small enough that a reader never wonders whether a line binds.

## The head

A law opens its own paragraph. One declaring position means a cite can never be mistaken for a law, and a reader scanning the note in bold sees every definition. The CLI wraps the id in an anchor, `§ <a id="<id>"><id></a>`, so a link jumps to the exact law. A heading is where a reader's section ends, and a section gets renamed, so a heading never declares.

```
**§ <id> The carrying sentence.**
```

A law the public documentation promises to its readers is a public promise, and its head says so where a reader of the note looks first: `**§! <id> The carrying sentence.**`. The mark is a property of the law, not of its words, so it is never hashed, as a draft's `?` is not, and adding it moves no id and no pin. A draft of a public promise carries both marks, the `?` last, since a clause writes its draft mark after its letter and the `?` is the mark that comes and goes.

Across projects a law is named `<projectpath>:<id>`, so two projects may carry the same id. The project path and its grammar are in [projects.md](projects.md).

**§ <a id="q3ckz9sm8">q3ckz9sm8</a> A law is a paragraph that opens with its head `§ <id>` and its carrying sentence, and the id is the law's key within its project.**

- (a) The canonical head is `**§ <id> <carrying sentence>**` on one line, bold from the sign through the sentence, with the anchor wrap around the id. `fix` writes a missing wrap.

- (b) Only the opening of a paragraph declares. In a decision note, a `§` with an id anywhere else fails `check`, unless a link or a code span holds it.

- (c) A heading is a boundary that binds nothing, and a `§` with an id in it fails `check`, as (b) says.

- (d) A head with no carrying sentence binds nothing and fails `check`, except a bold qualified head alone, which is an adoption.

- (e) A head that opens `§!`, `**§! <id> <sentence>**` or `**§! +<name> <sentence>**`, declares a public promise, and its `!`, like a draft's `?`, is never hashed.

- (f) A draft public promise opens `§!?`, and `check` fails a head that opens `§?!`, which `fix` writes `§!?`.

## Clauses

A clause is authored with its letter, not inferred from where it sits. The letter travels with the text, so it survives cut-paste and reorder, and the address `id.a` never shifts. A positional number would repoint every marker below an insertion without anything failing. A clause is a list item so that a preview shows one block per letter and the nest of compound letters. A clause is one promise, and one that runs to a paragraph has taken in a second promise, a reason or an example, so its length is counted.

**§ <a id="wqhsnrn8a">wqhsnrn8a</a> A clause is a `- (<letter>)` list item under the head of its law, and its letter, not its position, is its address.**

- (a) The letter token opens the item: `(a)`, `(b)`, `(aa)`. An unlettered line is context and binds nothing.

- (b) An insertion between two letters takes a compound letter, a child of its prefix nested under it, and no neighbour is renumbered. A compound with no parent, or before its parent, fails `check`.

- (c) Two clauses of one letter in a law fail `check`.

- (d) A line that opens with a letter token and is not a `- (x)` item fails `check`, and so does an item that attaches to no law.

- (e) The body of a clause is its item and every table, fence, diagram or indented line after it, up to the next item, head, heading or prose paragraph. A `§` inside a body does not declare.

- (f) A table directly under a head may letter its rows: a row whose first cell opens with `(x)` is the clause (x), and the rows above its first lettered row bind with every row clause of the table.

- (g) `fix` writes each clause on its own line as a `- (x)` item, a blank line above it, indented one step per extra letter.

- (h) `check` warns on an active clause or carrying sentence of more than 60 words and fails one of more than 120, naming its address and its count.

- (i) A row clause is struck with the text of each of its cells struck, `| (<letter>) | ~~<text>~~ |`, and its tombstone is its row with `(<letter>) **Retired.**` in its first cell and every other cell empty, so its table keeps its columns.

## Letters

Burning a letter when its clause retires costs nothing and closes the one failure that would otherwise be silent: a stale `id.c` left in some file would resolve, to a different obligation than the one its author read. The tree alone cannot remember a letter deleted by hand, so `fix` and a comparing check read the published history for it.

**§ <a id="s6aqqwvmc">s6aqqwvmc</a> ~~A clause carries an authored letter and no minted token, and a letter its law once gave is never given again.~~**

- (a) A retired clause keeps its letter in the tree, struck or as a tombstone, while its law stays.

- (b) `fix` gives a clause written `(+)` the letter after the last one its law writes, burned, or held in the first-parent history of the default branch, and fails past `(z)`, outside git or without a default branch rather than guess.

- (c) A comparing `check` fails a letter the comparison point wrote and the tree no longer writes, and an active clause on a letter the point holds struck or as a tombstone, or that its history wrote.

A letter's fate is [pxb8k3rpp](model.md#pxb8k3rpp): a clause born on a branch and erased there by `squash` leaves its letter free, since no reader outside the branch held it ([pxb8k3rpp.g](model.md#pxb8k3rpp)).

**§ <a id="p3d0xmb3t">p3d0xmb3t</a> A clause carries an authored letter and no minted token, and a letter the default branch held for its law is never given again.**

- (a) A clause the first-parent history of the default branch held active up to the comparison point keeps its letter in the tree, struck or as a tombstone, while its law stays. One it never held active may go, as `squash` erases it, and its letter stays taken once the default branch held it.

- (b) `fix` gives a clause written `(+)` the letter after the last one its law writes, burned, or held in the first-parent history of the default branch, and fails past `(z)`, outside git or without a default branch rather than guess.

- (c) A comparing `check` fails a letter the comparison point wrote and the tree no longer writes, unless `squash` would erase its clause, and an active clause on a letter the point holds struck or as a tombstone, or that its history wrote.

Before the first commit no history tells a letter [p3d0xmb3t.a](#p3d0xmb3t) lets go from one it keeps, so `check` warns of the gap that `squash --on-default-branch` leaves there until that commit.

## Cites

A cite names a law from somewhere else and binds nothing by itself. Every link with a `#<id>` fragment is read, so a cite of an id or a letter that never existed fails. A bare id in prose is turned into a link so a reader can follow it, but never inside a carrying sentence already minted, since the link would change the words its id hashes. Backticks are the escape for a token that must stay literal.

**§ <a id="nth5nbchz">nth5nbchz</a> A cite names a law or a clause without declaring it, and `check` fails a cite whose id no law declares or whose letter its law never authored.**

- (a) In a note a cite is a markdown link whose text is `<id>` or `<id>.<letter>`, qualified as `<projectpath>:<id>` for a law of another project, and whose target is the note path with the `#<id>` fragment.

- (b) ~~A cite may name a struck law or clause.~~

- (c) Backticks escape a `§`, an id or a letter token as markdown reads a code span: a run of backticks closes at the next run of the same length, and an unclosed run is prose.

- (d) `fix` writes a bare id that names a declared law as a link to it, but leaves it as written in a carrying sentence minted before.

A cite of a struck address or a tombstone resolves as history: that is [tavfa9ps9.a](model.md#tavfa9ps9), with every other pointer in [tavfa9ps9](model.md#tavfa9ps9).

## The writing surface

A note is read by people first. HTML comments would make the grammar invisible in a preview, and a marker in a note would make the note claim to implement what it declares.

**§ <a id="jhee7aqvb">jhee7aqvb</a> A decision note is plain markdown a stranger can read without the CLI.**

- (a) ~~`check` fails an HTML comment or a marker in a decision note: a note declares, it does not implement. Harness files, `AGENTS.md` and `SKILL.md`, may carry machine markup.~~

- (b) `check` fails an HTML comment or a marker in a decision note: a note declares, it does not implement. The harness file, `AGENTS.md`, may carry machine markup.

Decided by the owner on 2026-12-06: Silcrow writes no skill file, so (a) gave way to (b).

## Repair

A form error that has one right answer is a chore for a person and a trap for an agent, so `fix` writes it. One with several answers is a decision, so `check` names it and waits.

**§ <a id="dvd9ggj68">dvd9ggj68</a> `fix` writes every parse repair it can determine, and `check` fails what it cannot.**
