# Identity

Git versions the files. Git is not the primary key of a law. A law keeps one name across branches, merges, renames and the reformat of its sentence, because every marker and every cite in the tree is written against that name. This note binds how the id is written and minted, what it never depends on, which ids stay taken, how a change of form renames a law, and how its history is read back.

## Alphabet

Crockford base32 normalises on read, so a person who copies an id into a comment and slips between `l` and `1` repairs the graph instead of breaking it. It is exactly five bits a symbol, so encoding is a bit slice. Leaving out `u` avoids most unfortunate words in a token people read every day. Base62 and base58 lost because markdown anchors, URLs and case-insensitive filesystems all drop case. A leading letter costs about half a bit and makes `#<id>` a valid CSS selector and a safe anchor.

**§ <a id="n71fgy5xw">n71fgy5xw</a> Every minted token is written in Crockford base32, the ten digits and the letters but `i`, `l`, `o` and `u`, and a law id opens with a letter.**

- (a) An id or a digest is read without case, `i` and `l` as `1` and `o` as `0`, in a marker, an end and a mention alike.

- (b) `check` warns on a token not written in canonical form, and `fix` writes it lowercase with the digits.

A law id opens with a letter because some renderers read it as an HTML anchor id, which must open with one, and an id must not read as a number. Asked by the owner on 2026-09-02 and 2026-09-03: nine-character tokens in Crockford base32, with no character that reads as another; the opening letter approved by the owner on 2026-12-03.

## The law id

The id hashes the carrying sentence alone, so a law keeps its name while its clauses grow and its head moves. Two branches that write the same sentence mint the same id, which lets a law be minted offline with no coordination and still merge as one law.

Nine characters give 22 × 32⁸ reachable ids, about 2⁴⁴·⁵. At 300 000 ids minted over the life of a tree the chance of any collision is about 0.19 %, and a collision is loud: the CLI sees the duplicate and refuses it, and the writer rewords one sentence. Eight characters would give 5.8 % at the same count. The id is the only minted token sized against the whole tree: a digest only has to tell one pin from its own past.

BLAKE3 is read as an extendable-output function, so forty-five bits is a length asked for rather than a digest cut down by an unstated rule. Its default digest is a prefix of the same stream, so `b3sum` checks an id. The spec is frozen by its authors rather than by a standards body, and the versioned scheme is the escape if that judgement ages badly.

Canonicalisation is written out to the character, because every unstated step is a place where two implementations diverge. Emphasis is stripped so a reformat never reads as an amendment. Backticks keep their content, because there case and punctuation are the meaning: `amount < 1000` and `amount > 1000` must not share an id. Letters outside ASCII are folded, so `é` composed or decomposed mints one id and a project can write its laws in French or Japanese.

**§ <a id="nk4k8tqpr">nk4k8tqpr</a> A law id is the hash of its carrying sentence alone, minted by the CLI, and `check` fails a law whose sentence no longer hashes to its id.**

- (a) The hash reads the words of the carrying sentence alone, so its clauses, the context around it, the head `§`, the id, its anchor wrap and its alias anchors change without moving the id.

- (b) The sentence is canonicalised in order: compose to NFC; keep each backtick code span, read as [nth5nbchz.c](grammar.md#nth5nbchz) reads it, as it stands without its backticks; on the prose, lowercase, decompose to NFKD, and drop combining marks and every character but letters, digits and spaces; collapse whitespace runs to one space and trim.

- (c) The hash is BLAKE3 read as an extendable-output function. Its first six bytes, big-endian with the three low bits dropped, give forty-five bits: the top five, reduced modulo twenty-two, index the letters, and the low forty give eight symbols, least significant five bits first. A change to any of this is a change of scheme.

- (d) Every law id is nine characters. There is no second legal length.

## What a key is not

A commit SHA loses to rewrite: squash and rebase mint new SHAs for the same work. Git notes lose to distribution: they are not fetched by default and rewrites drop them. A file path loses to the ordinary refactor. A positional clause suffix such as `id.2` loses to reorder.

**§ <a id="h36xkjqaa">h36xkjqaa</a> A law is found by its id alone, never by where its note lives or how git stores it.**

- (a) A rebase, a squash, a renamed note or a moved directory keeps every id whose words stay, and breaks no cite and no marker.

- (b) A cite targets a law by the id its link anchors and a clause by that id and the letter its link writes, whatever commit, store or path holds the note.

## Taken ids

An id is written into markers and cites that the CLI does not see when it mints: in other branches, in other projects, in a reader's memory. So an id, once it named a law, never names another one. A removed law needs no tombstone for this: its head carried its id, the published history holds it, and the CLI reads it back there. The history is read through every place the project's notes ever lived, so a project that moved keeps the ids its notes held before the move.

**§ <a id="cmx8g7zp2">cmx8g7zp2</a> An id names one law for the life of its project: a duplicate, an alias anchor and the id of a removed published law are never minted for another.**

- (a) Two laws of one id in a project fail `check`, and `fix` and `accept` refuse to mint a duplicate. The escape is to reword one of the two carrying sentences. Another project may carry the same id.

- (b) An id the first-parent history of the default branch held in the project's decision notes, and that the tip declares as no law's id or alias, is taken: `fix` and `accept` refuse it, minted or written by hand, and a comparing `check` fails a head that carries it.

- (c) That history is read at every path the project's `AGENTS.md` and its `notes` lists held, followed through their renames.

- (d) An alias anchor is a taken id: `check` fails a law whose id is another law's alias, and an alias that two laws keep.

## Accept

A typo in a carrying sentence remints its id, and every pointer to the old id then fails. Rewriting those pointers is a rename, not a retirement: the decision stays and only its words change. The same verb accepts a span whose code or text moved, after a person has read it against its law. It writes the tree and leaves the commit to the writer, so the rename lands as one reviewed change.

A remint moves the address that every pin of the law hashes, so each of those pins would drift for a change nobody needs to reread. `accept` re-pins them, and only them: a pin that had already drifted before the remint still waits for a person.

Example, context only: Alice fixes "bloqué" to "bloquer" in a carrying sentence, runs `silcrow accept s4w9k2nab`, and commits once. The CLI wrote the new id in the note and in every pointer, and re-pinned their spans.

Each call reads the whole tree, minutes in a large repository, so a change that drifted many pins is accepted in one call. A partial write would leave the writer to sort what was taken from what was not, so a failing address writes nothing. A remint or a removal changes the ids the other addresses name, so it stays a call of its own.

A refactor in a large repository can drift dozens of pins across several projects, and copying each address from `check` adds no reading. The reading is `diff`, and a comparing `check` names every re-pin for the person who merges, so taking every drifted pin at once is as visible as taking them one by one. In a repository that carries drift nobody has read yet, an agent that changed a few files approves the drift those files caused, and a pin left drifted by someone else is not its to take, so the files it touched choose the pins, by what each pin reads, as `check` reads a change. A merge writes bare a marker whose digest alone conflicted, so a drift under it shows only as a bare marker, and it is as much a drift to approve as one under its digest.

**§ <a id="xnsbksxv6">xnsbksxv6</a> `silcrow accept` takes a law or a clause as it now stands: it remints a law whose carrying sentence moved, rewrites every pointer to the old id, and re-pins the markers of the address.**

- (a) A pointer is a code marker, a documentation marker or a cite that names the id, anywhere in the change.

- (b) `accept` rewrites the tree and runs no `git commit`.

- (c) `accept` is for form: the decision stays and its words change. A change of sense is a new clause, or a strike and a successor.

- (d) ~~`accept` re-pins in the current project alone, but `--drifted --all`, which re-pins in every project as (h) says: on a law every pin of it, its clause markers included, naming each, and on a clause the pins of that clause. It never remints the law of another project, and no other verb re-pins a drifted pin.~~

- (e) A remint, by `accept` or `fix --remint`, re-pins each pin that held under the sentence `HEAD` declares and whose only moved input is the reminted address or a cite of the old id, in every project whose pointers it rewrites. Every other drifted pin stays drifted, but the pins of the address, which `accept` re-pins as (l) says.

- (f) When a pin of the address still drifts, `accept` writes what it can, names each drifting marker, and fails.

- (g) ~~`accept` takes several addresses and re-pins them in one reading of the tree, an address given twice counting once. When one of them fails, or would remint or remove a law, which is accepted alone, it names that address and writes nothing for any.~~

- (h) `accept --drifted` takes every address with a drifted pin in the project, or with `--all` in every project that is not external, names each pin it re-pins with its address, and writes nothing for any project when one address fails, as several addresses do. A bare marker that drifted, as [jed5hb8sa.d](cli.md#jed5hb8sa) reads one, is a drifted pin.

- (i) `accept --drifted --path <file>`, repeatable and refused as `check --path` refuses a path, re-pins only the drifted pins that read one of those files, as [kv22y3ap6.k](contract.md#kv22y3ap6) defines the files a pin reads, no other pin of their addresses, and writes nothing when one address fails, as (h) does.

- (j) `accept --drifted` plans the re-pins of every project before it writes a file. A write the disk refuses stops it and fails: each file written before it holds its new pins, every other file is as it was, and `check` names the drift left.

- (k) `accept` takes several addresses in one reading of the tree and one write, an address given twice counting once: it re-pins each active one and removes the markers of each struck one. When one of them fails, or would remint a law, which is accepted alone, it names that address and writes nothing for any.

- (l) `accept <address>` acts in the project the address names, whatever directory or spelling named it, and re-pins the pins of the address in every other project that is not external, where they sit; an address of an external project acts in the current project, where nothing is written. Addresses of several projects write nothing for any when one fails.

- (m) `accept --drifted` acts in the current project, or with `--all` in every project as (h) says. On a law `accept` re-pins every pin of it in the project it acts in, its clause markers included, naming each, and on a clause the pins of that clause. No other verb re-pins a drifted pin.

Settled on 2026-12-05 by the owner's principle that the model of context states ([d0ta3jafx](model/context.md#d0ta3jafx)): `svc:x` from the root and `x` under `-C svc` name one law, so `accept` gives them one fate wherever the pins of that law sit, and the struck (d) gave way.

## Aliases

A published id is already in other branches, other projects and links nobody controls. Rewriting the pointers of this tree does not reach them, so the reminted law keeps the old id as an alias anchor `<a id="<old>"></a>` in its head, and every old link still lands on it. An id nobody outside the change has seen needs no alias. A carrying sentence is never rewritten by another law's remint, since that would remint it in turn, so a cite of the old id inside one stays and the alias keeps it resolving.

**§ <a id="b73qzqyt9">b73qzqyt9</a> When a remint replaces a published id, the head keeps it as an alias anchor, so every pointer and link to it still resolves.**

- (a) A remint keeps an alias of an id that was published, or that another law's carrying sentence cites.

- (b) A pointer that names an alias resolves to the law that keeps it, and `check` warns. `fix` rewrites it to the current id, except in a minted carrying sentence, where it names `silcrow accept <id>` instead.

- (c) A remint never rewrites the carrying sentence of another law: a cite of the old id there stays as written and is named.

- (d) ~~A remint back to an id the law keeps as an alias drops that alias.~~

- (e) A law of the default branch is matched by its id or one of its aliases, never by its carrying sentence.

- (f) The text of a struck law or a struck clause keeps every pointer it holds as it was struck, and a remint keeps an alias of an id it names.

A strike the default branch holds keeps its text ([sh08cg85f.o](model.md#sh08cg85f), [pxb8k3rpp.n](model.md#pxb8k3rpp)). A path or an id repaired inside one fails the comparing `check` of the change that moved a note, which then asks a person to undo by hand what `fix` wrote.

The states an id takes across remints, squashes and removals are [n78k6apjw](model.md#n78k6apjw), and a remint back to an alias anchor is [n78k6apjw.e](model.md#n78k6apjw).

## Genealogy

The history of a law lives in git, so it travels with every clone and needs no store to keep in sync. The walk reads the commits that add or remove an id, and follows each remint to the id before it, in both directions. Re-pins and remints of its markers are counted from the same history. A commit counts as a scheme remint only when it changes the scheme the block of its project records and its patch moves nothing else but digests, ids and alias anchors. Both are read from the trees, which a forge carries whole through a squash or a rebase, so a rewritten message neither makes nor hides a remint. A token-only commit that re-pins a drift beside a hand edit of the scheme is counted as a remint: a known limit. `diff` and a comparing `check` read the scheme the blocks of the comparison point record, never one the branch writes.

```
$ silcrow log j9v4c2lab
[j9v4c2lab] accept, Alice, 2 Sep 2026
  - Le système doit bloqué les accès hors des heures ouvrées.
  + Le système doit bloquer les accès hors des heures ouvrées.
[s4w9k2nab] declare, Bob, 14 May 2026
  + Le système doit bloqué les accès hors des heures ouvrées.
```

**§ <a id="s4rc762ft">s4rc762ft</a> `silcrow log <id>` prints a law's genealogy from git alone: each declare, accept and retire step, with its date, its author and the diff of the carrying sentence, a strike in place being a retire.**

- (a) The walk follows the law through every remint in both directions, from any id or alias of its lineage. A commit renames a law only when it replaces the head of one id with the head of another.

- (b) `log` counts the re-pins and the remints of every marker of the lineage, and `--verbose` lists each re-pin commit. A commit is a remint only when it changes the scheme the block of its project records and its patch moves nothing else but digests, ids and alias anchors.

- (c) A step that is only a scheme remint is hidden unless `--verbose`.

- (d) `post-rewrite` fails when a law that existed before the rewrite has lost its history in git.

The age of a law is the first trace of its id in the repository, whatever file carries its head now, so moving a law between notes does not make it young.

**§ <a id="c5watr20f">c5watr20f</a> The age of a law is the date of the earliest commit that adds its id, in any form and in any file of the repository.**

- (a) `list`, `diff` and `log` read a law's age and its counts from one walk of its history, so they never disagree.
