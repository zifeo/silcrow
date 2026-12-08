# Model

Each object Silcrow keeps has states, and its fate was spread over one law per verb: `accept`, `squash`, `eject`, `note-words` and the mention warning each decided on their own what a struck law becomes, and five verbs treated it five ways until 0.4.0 aligned them by hand. A model law writes the fate of one object once. Each row is a clause: the state it leaves, the step, the condition a person can see, the state it reaches and what stays. Each row is marked on the code that performs that step, so a verb that moves an object otherwise drifts a pin of its row. A law of a verb keeps its refusals, its messages and its re-pins, and cites the row it performs.

A draft and an alias anchor are no objects of their own: they are states of a law, a clause and an id, so they live in these models. Under each head, the diagram draws the states the rows bind. It is context, and only the rows bind.

The models are laws like any other, at the same level as the laws of a verb, and the theory places them: a law, a clause, an id, a pointer and an adoption follow from P1, a pin from P6 and P3, and the block of `AGENTS.md` is an operational constraint ([theory.md](theory.md)). The Quint models, one per object in `spec/` and `spec/silcrow.qnt` for their rules together, check the rows the table names: at each step `inv_lawModel`, `inv_clauseModel` and `inv_idModel` find the row that moves each law, letter and id, and the other invariants named check what a row keeps or refuses. `spec/run.sh` simulates them and runs TLC over a one-law instance of each, and `tests/replay.rs` replays the runs of `spec/silcrow.qnt` through the binary. The model writes no draft, provisional head, `!`, mention, clause text or `eject`, so the other rows rest on `tests/rows.rs` and `tests/matrix.rs`, whose tests name the rows they walk, as the other models rest on the tests of the code their rows mark.

| model | rows Quint checks | also |
|---|---|---|
| law, [sh08cg85f](#sh08cg85f) | a with b, e to l, o, p | e: `inv_acceptKeepsText`; g, o: `inv_strikeHeld`, `inv_strikeTerminal`; i: `inv_removedClean`; j: `inv_squashKeepsHeld`, `inv_squashErasesUnheld`; k: `inv_onlyCompressRemoves`; o, p: `inv_toolKeepsPublished` |
| clause, [pxb8k3rpp](#pxb8k3rpp) | a with b, d to j, l, o | b: `inv_letterFresh`, `inv_heldLetterKept`; g: `inv_squashErasesUnheld`, `inv_squashThenCompare`; h: `inv_squashKeepsHeld`, `inv_squashKeepsParent`; i: `inv_tombFromPublished`; o: `inv_fixRefusesBurned` |
| id, [n78k6apjw](#n78k6apjw) | a, b, c when the base holds the law, d to h | b: `inv_mintUnique`; c, e: `inv_aliasResolves`; g, h: `inv_takenNotMinted` |
| pointer, [tavfa9ps9](#tavfa9ps9) | a, d, f, g, h, j, k, l | f, g: `inv_pointersFollow`; h, k, l: `inv_removedClean`; j: `inv_noDangling` |

The models of a marker's pin and of an adoption are in [model/markers.md](model/markers.md), the model of the block of `AGENTS.md` in [model/block.md](model/block.md), and the model of context, which inputs a verb may read, in [model/context.md](model/context.md), whose rows rest on the relation tests of `tests/oracle`.

## Law

A law is declared, implemented, struck and, much later, abrogated. The strike is terminal once the comparison point holds it: the record is appended to and not rewritten, so a decision reversed is a successor law, reworded, and never the tildes taken off a published strike. A strike that only exists on the branch is an edit its writer may undo. The source is the as-built: `parse::infer_law`, `resolve::plan_scoped`, `accept::run_one`, `squash::removals`, `remove::compress`, `diff::collect_deleted` and `eject::demark_note`.

**§ <a id="sh08cg85f">sh08cg85f</a> A law of a decision note is provisional, a draft, active or struck until it leaves the tree, and each step below moves it from one state to the next and keeps what its row names.**

```mermaid
stateDiagram-v2
  [*] --> provisional: write a head with a name
  provisional --> active: fix
  provisional --> draft: fix, a draft head
  draft --> active: fix, a marker names it
  active --> draft: add the draft mark, no marker names it
  active --> struck: strike in place
  draft --> struck: strike in place
  struck --> struck: accept, markers go
  struck --> erased: squash, never held active
  struck --> abrogated: compress, the base holds the strike
  erased --> [*]
  abrogated --> [*]
```

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | none | a writer opens a paragraph of a decision note with `§ +<name>` and a sentence | | provisional | |
| (b) | provisional | `fix`, or the `pre-commit` hook | its sentence hashes to an id the project holds for no law, no alias and no removed law | active, or a draft when its head opens `§?` | each pointer to the name, rewritten to the id |
| (c) | draft | `fix` | a marker of its project names it | active | its id and its pins, and a `?` on each clause no marker names |
| (d) | active | a writer adds `?` to its head | no marker names it | draft, which a comparing `check` names | its id and its clauses |
| (e) | active or draft | a writer rewords its sentence, then runs `accept` | | the same state under the id of the new sentence | its decision, its clauses, every pointer rewritten, the old id as an alias anchor when published or cited, each pin that held |
| (f) | active or draft | a writer strikes its sentence in place | | struck, with every clause | its id, its letters, its text, and its markers, which fail `check` until `accept` |
| (g) | struck | a writer removes its tildes | the comparison point holds it struck | struck still: a comparing `check` fails it and `diff` shows it revived | its strike, which a successor law reverses |
| (h) | struck | a writer removes its tildes | the comparison point holds it active or does not hold it | the state it had before the strike | its id and its clauses |
| (i) | struck | `accept <id>` | | struck and unmarked | its text in its note, and each documentation mention, struck in place |
| (j) | struck | `squash` | the first-parent history of the default branch held it active in no commit up to the comparison point | erased | nothing, and its id is free again unless the default branch held it |
| (k) | struck | `compress <id>` | the base holds it struck, and no law text or prose cites it | abrogated | its id, taken for the life of the project |
| (l) | any state | a writer deletes its lines | | deleted, which `diff` shows, as removed when the comparison point held it struck, and a comparing `check` names | its id, taken when the default branch held it, and each pointer to it, which fails |
| (m) | active or draft | a writer adds or drops the `!` of its head | | the same state, public or plain, which a comparing `check` names | its id and its pins |
| (n) | ~~any state~~ | ~~`eject`~~ | | ~~prose~~ | ~~an active sentence in bold, a struck one struck in bold~~ |
| (o) | struck | a writer edits the text between its tildes, or rewords it unstruck and strikes it again | the comparison point holds it struck | struck still: a comparing `check` fails it and says to restore the struck text, and `accept` and `fix --remint` refuse to remint it | its struck text as the point wrote it |
| (p) | active, draft or struck | a writer rewords it as it strikes it, or edits its struck text | its id does not hash the sentence and the base lacks that text | refused: `check` and `fix` say to restore it, and `accept` and `fix --remint` refuse it | its id and the text it was minted for |
| (q) | any state | `eject` | | prose, or deleted when struck | its sentence in bold |

## Clause and letter

A letter is an address a reader outside the branch may hold, so the default branch's letters are never given again while their law stays, and a letter only the branch knew is free once `squash` erases its clause. A clause born on the branch under a law the base holds is never published either, so when that law is struck `squash` erases it, whether the clause was struck before, after or never, and whether `squash` ran in between. The default branch holds a letter or an id from the first commit that carries it: `squash` erases what the first-parent history of the default branch never held active, the same before the merge and after it, and never what it held active, which only `compress` retires. A letter or an id the default branch held for one commit, even struck, stays taken, while one erased before the merge is free again. The source is `parse::new_clause`, `resolve::assign_provisional_letters`, `squash::removals`, `remove::compress` and `check::returned_tokens`.

**§ <a id="pxb8k3rpp">pxb8k3rpp</a> A clause is provisional, a draft, active, struck or a tombstone, and a letter the default branch held names that one clause while its law stays.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | none | a writer adds `- (+)`, or a `(+)` row to a table that letters its rows | | provisional, which `check` fails until `fix` letters it | |
| (b) | provisional | `fix` | a letter before `(z)` is free | active, or a draft written `(+)?`, on the letter after the last one its law writes, burned or held | |
| (c) | draft | `fix` | a marker of its project names it | active | its letter |
| (d) | active or draft | a writer strikes its text in place | | struck | its letter and its text |
| (e) | any state | a writer strikes its law | | retired with its law | its letter and its text |
| (f) | struck | `accept <id>.<letter>` | | struck and unmarked | its text |
| (g) | struck, or retired with its law | `squash`, or a writer deletes its line | the first-parent history of the default branch held it active in no commit up to the comparison point, and no compound `squash` keeps hangs under it | erased | nothing, and its letter is free again when the default branch never held it |
| (h) | struck, or retired with its law | `squash` | the first-parent history of the default branch held it active in a commit up to the comparison point, or a compound `squash` keeps hangs under it | unchanged | its line as written |
| (i) | struck | `compress <id>.<letter>` | its law is active or a draft, the base holds it struck, and no law text or prose cites it | the tombstone `(<letter>) **Retired.**` | its letter |
| (j) | held by the comparison point | a writer deletes its line | (g) does not erase it | a comparing `check` fails it | the letter the point wrote |
| (k) | ~~struck or a tombstone at the comparison point, or written in its history and gone~~ | ~~a writer writes an active clause on its letter, or removes its tildes~~ | | ~~refused: `fix` refuses it and a comparing `check` fails it~~ | ~~the letter the point held~~ |
| (l) | struck | a writer removes its tildes | the comparison point holds it active or does not hold it | the state it had before the strike | its letter and its text |
| (m) | ~~any state~~ | ~~`eject`~~ | | ~~its line, a draft one without the `?` after its letter, and a tombstone is deleted~~ | ~~its text~~ |
| (n) | struck, or retired with its law, at the comparison point | a writer edits its struck text | | a comparing `check` fails it and says to restore the struck text | its text as the point wrote it |
| (o) | struck or a tombstone at the comparison point, or written in its history and gone | a writer writes an active clause on its letter, or removes its tildes | | refused: `fix` in a full clone and a comparing `check` fail it | the letter the point held |
| (p) | any state | `eject` | | its line, lettered in order without `?`, or deleted when struck or a tombstone | its text |

A shallow clone cuts the history that tells a burned letter and is hidden from `fix` ([d0ta3jafx](model/context.md#d0ta3jafx)), so (k) gave way to (o): the comparing `check` still gates the letter.

## Id and alias anchor

An id is minted from a sentence, so two laws may never share one, and an id a reader outside the branch held keeps naming its law after a remint and after the law leaves. The source is `resolve::refuse_taken_ids`, `check::check_duplicate_declaration_ids`, `accept::run_one` and `published::frozen`.

**§ <a id="n78k6apjw">n78k6apjw</a> An id of a project is free, declared, an alias anchor or taken, and once the default branch held it, it names one law for the life of the project.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | free | `fix` or `accept` mints it for a sentence | | declared | |
| (b) | declared | `fix` or `accept` would mint it for a second law | | declared: the verb refuses and asks for a reworded sentence, and `check` fails two heads that carry it | the first law |
| (c) | declared | a remint of its law | the base holds it, or a carrying sentence cites it | an alias anchor in the head of the same law | every pointer to it, which resolves with a warning `fix` repairs |
| (d) | declared | a remint of its law | the base does not hold it and no carrying sentence cites it | free | |
| (e) | alias anchor | a remint back to it | | declared | |
| (f) | declared | `squash` erases its struck law | the default branch never held it | free | |
| (g) | declared or alias anchor | `compress` or a deletion takes its law | the default branch held it | taken: `fix` and `accept` refuse it and a comparing `check` fails a head that carries it | |
| (h) | declared | `squash` erases its struck law | the default branch held it, even struck for one commit | taken, as (g) | |
| (i) | alias anchor | `fix` or `accept` would mint it for a second law | | an alias anchor: the verb refuses and asks for a reworded sentence, and `check` fails a law whose id is another law's alias anchor | the law that keeps it |

## Pointer

A cite, a mention and a marker each name an address, and what a verb does with one follows from the state of that address, not from the verb. The source is `check::evaluate`, `parse::line_mentions`, `resolve::plan_remap`, `remove::unmark`, `remove::strike_mentions`, `squash::dangling_pointers`, `remove::drop_references` and `eject::strip_marks`.

**§ <a id="tavfa9ps9">tavfa9ps9</a> A cite, a mention or a marker names an address, and what `check` and each verb do with it follows from the state of that address.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | a cite to a struck address or a tombstone | `check` | | resolved, as history | |
| (b) | a mention to a struck address or a tombstone | `check` | | a warning that says to strike the mention or point it at the successor | |
| (c) | a mention a `~~` pair encloses in Markdown or MDX | `check` | its id and letter were held by the tree or by the history of the default branch of the project it names | history, which no warning names, and `check` fails one that names an address never held | its text |
| (d) | a marker to a struck address | `check` | | an error that names `accept <address>` | |
| (e) | a marker to a draft | `check` | | an error that names `fix`, which drops the `?`, or, for a marker of another project, says to implement the law in its own project first | |
| (f) | any pointer to an alias anchor | `fix` | outside a minted carrying sentence | the current id, after a `check` warning | its target |
| (g) | any pointer to a reminted id | `accept` or `fix --remint` | outside the carrying sentence of another law | the new id, in every project that is not external | its target |
| (h) | a marker, an end or an adoption of a struck address | `accept <address>` | | deleted in every project that is not external, each pin around it that held re-pinned | |
| (i) | a mention of a struck address in Markdown or MDX documentation | `accept <address>` | | struck in place | its text |
| (j) | any other pointer to what `squash` would erase | `squash` | | unchanged, and `squash` refuses and names it | |
| (k) | a cite or an unstruck mention in law text or prose to what `compress` takes | `compress` | | unchanged, and `compress` refuses and names it | |
| (l) | a marker, an end, or a line of references only, to what `compress` takes | `compress` | | deleted | |
| (m) | ~~a marker line, an end line, or a cite in a decision note~~ | ~~`eject`~~ | | ~~deleted, a cite as its link text~~ | |
| (n) | a struck mention of what `squash` erases, in Markdown or MDX of its project, outside the text of a law | `squash` | | deleted with its struck run, and its line with it when no word is left | |
| (o) | a marker or end line, or a cite in prose or a comment | `eject` | | deleted, or, when its text is no id, its text and link without the fragment | |
