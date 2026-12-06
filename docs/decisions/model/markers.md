# Model of markers

A marker is the one pointer that carries a digest, and an adoption is the one that owes markers in another tree, so their states are the ones a verb can lose without a strike: a pin re-pinned without a reading, an adoption left owing a struck law. The models of a law, a clause, an id and a pointer are in [model.md](../model.md).

## Pin

A pin is the digest of what its marker's closure read, and only a person who read a drift turns it back into a pin. The source is `check::check_span_pins`, `span::pin_bare`, `span::drifted_bare`, `accept::write_repins`, `resolve::run_remint_digests`, `conflict::resolve_digests` and `span::unhashable`.

**§ <a id="t01d8tt8q">t01d8tt8q</a> A marker is bare, pinned, drifted or unreadable, and only `accept` turns a drift back into a pin.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | none | a writer writes a marker on the code that carries its address | a span holds it | bare | |
| (b) | bare | `fix` | no pin of its address that `HEAD` held, or the last commit that held one when `HEAD` holds it bare, has left its file | pinned to the digest of its closure | |
| (c) | bare | `fix` | a pin of its address that `HEAD` held, or the last commit that held one when `HEAD` holds it bare, has left its file | drifted, and `fix` fails | |
| (d) | pinned | an edit of what its closure reads | | drifted: `check` fails and names what moved, `diff --law`, then `accept` | |
| (e) | drifted | `accept` of its address, `--drifted` or `--path` | | pinned | |
| (f) | pinned | a remint of its address | nothing else it reads moved | pinned to the new digest | |
| (g) | pinned | `fix --remint` after a scheme change | it held at `HEAD` and nothing it reads moved since | pinned under the new scheme | |
| (h) | pinned | a merge conflict on its digest alone, then `fix` | | bare and drifted, for `accept` | |
| (i) | any state | a unit of its closure cannot be read | | unreadable: `check`, `fix` and `accept` fail | |
| (j) | pinned | `accept` of its struck address, or `compress` | | deleted | each pin around it that held, re-pinned |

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
