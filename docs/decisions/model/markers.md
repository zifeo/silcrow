# Model of markers

A marker is the one pointer that carries a digest, and an adoption is the one that owes markers in another tree, so their states are the ones a verb can lose without a strike: a pin re-pinned without a reading, an adoption left owing a struck law. The models of a law, a clause, an id and a pointer are in [model.md](../model.md).

## Pin

A pin is the digest of what its marker's closure read, and only a person who read a drift turns it back into a pin. The source is `check::check_span_pins`, `span::pin_bare`, `span::drifted_bare`, `span::punch_only`, `resolve::repin_punched`, `accept::write_repins`, `resolve::run_remint_digests`, `conflict::resolve_digests` and `span::unhashable`.

**§ <a id="t01d8tt8q">t01d8tt8q</a> A marker is bare, pinned, drifted or unreadable, and only `accept` turns a drift back into a pin.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | none | a writer writes a marker on the code that carries its address | a span holds it | bare | |
| (b) | bare | `fix` | no pin of its address that `HEAD` held, or the last commit that held one when `HEAD` holds it bare, has left its file | pinned to the digest of its closure | |
| (c) | bare | `fix` | a pin of its address that `HEAD` held, or the last commit that held one when `HEAD` holds it bare, has left its file | drifted, and `fix` fails | |
| (d) | ~~pinned~~ | ~~an edit of what its closure reads~~ | | ~~drifted: `check` fails and names what moved, `diff --law`, then `accept`~~ | |
| (e) | drifted | `accept` of its address, `--drifted` or `--path` | | pinned | |
| (f) | pinned | a remint of its address | nothing else it reads moved | pinned to the new digest | |
| (g) | pinned | `fix --remint` after a scheme change | it held at `HEAD` and nothing it reads moved since | pinned under the new scheme | |
| (h) | pinned | a merge conflict on its digest alone, then `fix` | | bare and drifted, for `accept` | |
| (i) | any state | a unit of its closure cannot be read | | unreadable: `check`, `fix` and `accept` fail | |
| (j) | pinned | `accept` of its struck address, or `compress` | | deleted | each pin around it that held, re-pinned |
| (k) | pinned | an edit of what its closure reads | it did not hold at `HEAD`, or what it reads with no nested span cut out moved since | drifted: `check` fails and names what moved, `diff --law`, then `accept` | |
| (l) | pinned | an edit of what its closure reads | it held at `HEAD`, and what it reads with no nested span cut out stayed since | pinned to the digest of its closure by `fix`, which `check` names until then | |

A pinned span nested in another is cut out of it, [rr512n5e2.c](../contract.md#rr512n5e2), so placing, moving or removing a nested pin moves the digest of the pin around it while no code that pin reads moves. The theory counts such a drift as noise (P3): held out, other markers' lines were noise in 11 of 11 drifts, about 30% of a pool of 1,760 drifts ([theory](../theory.md)). With identical code, a nested marker added then pinned, its `§ end` moved down one statement, or its lines deleted each drifted the pin around it, which `check` then asked to read and accept. So a pin whose closure, read with no nested span cut out, reads as `HEAD` read it is re-pinned by `fix` with no reading, and the review still names each nested pin that newly cuts lines out of it, [b97mwqfe3](../diff.md#b97mwqfe3). Its digest is rewritten rather than left as it was: a stale digest would drift again at the next edit of the nested code, as one to read. Only a pin `HEAD` held qualifies, since a commit that skipped the hooks may hold an edit nobody read, and a nested pin moved together with an edit of any code the pin reads uncut stays a drift to read. Asked by the owner on 2026-12-08.

A verb of Silcrow moves what a pin reads as often as a person does: it repairs the path of a cite in the text of a law, writes a new id, deletes a marker inside a span, pins one there. Read as a drift, that asks a person to accept an edit nobody made. Re-pinned by its file or its address alone, it hides an edit of the same span nobody read. So a verb compares pin by pin: it notes which hold on the tree it starts from, and after its write re-pins those alone.

**§ <a id="pzfzza8xe">pzfzza8xe</a> A write of Silcrow keeps the state of every pin: one that held still holds, one that had drifted stays drifted, the drift of a marker it deletes passes to the pin around it, and only `accept` of its address turns a drift into a pin.**

It binds `fix`, `accept`, `squash`, `compress`, `eject` and the hooks alike. A deleted marker no longer cuts its span out of the pin around it, so an unread edit of that span is now read there, and that pin drifts for it. A drift (l) re-pins is no drift to read, so (l) agrees.

## Adoption

An adoption takes another project's law as a duty, so it owes markers exactly while the declaring project holds that law active and implemented, and it leaves with the address it names. The source is `check::check_adoptions`, `resolve::plan_remap_qualified`, `remove::unmark` and `eject::refuse_dangling`.

**§ <a id="zrsmexfjm">zrsmexfjm</a> An adoption owes the markers of the address it names while that address is active and no draft, and leaves the tree with that address.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | none | a writer writes a bold qualified head alone | another project declares the address active | owed: qualified markers in the adopter's tree | |
| (b) | none | the same | the address is no law or clause of that project, the project does not exist, or it is the adopter's own | `check` fails it | |
| (c) | owed | the declaring project makes the address a draft | | waiting, owing nothing | |
| (d) | waiting | the declaring project drops its `?` | | owed | |
| (e) | owed or waiting | `accept` remints the law | | the same state under the new id | its duty |
| (f) | owed or waiting | the declaring project strikes the address, its law or its clause | | refused: `check` fails it and names `accept <projectpath>:<address>` | |
| (g) | refused | `accept` of the struck address, or `compress` | | deleted with its body, the lists, tables and indented lines right below it | |
| (h) | any state | `eject` of the adopter | | deleted with its body | |
| (i) | any state | `eject` of the declaring project | the adopter stays | unchanged, and `eject` refuses and names it | |
