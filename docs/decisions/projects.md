# Projects

One repository often holds several products, each with its own decisions, its own decision notes, and its own policy on what a law owes. A project is the unit that owns laws. Its tree stops at the next project, so two teams in one workspace can carry the same id without meeting, and a law of one project can still be cited, implemented, or adopted by another when the reference says which project it means.

## What a project is

**§ <a id="r4dndth75">r4dndth75</a> A project is a directory whose `AGENTS.md` carries a `<silcrow>` block, and its tree stops at the next project.**

- (a) A directory at or below the workspace root, the git toplevel or else the start directory, is a project when its `AGENTS.md` carries the block, with or without a decision note, and it reads its own policy.

- (b) The tree of a project, its code, documentation and decision notes, in the worktree or at a comparison point, stops at a nested project and at a nested `.git`, and a file outside every project is read by none.

- (c) In git the walk reads the tracked files and the untracked files git does not ignore, whatever their directory. Outside git it skips build and dependency directories.

- (d) A project behind a nested `.git` is external: its laws are read to resolve a reference, and no verb checks or writes it.

- (e) `check --all` and every hook fail on a marker or an end in a file outside every project, since no project checks it.

- (f) A file the walk reads that is not UTF-8 text, or that cannot be read, fails every verb that walks it, unless it can hold no marker: a binary file is then skipped as an image is, and text in another encoding is skipped with a warning.

- (g) The walk reads a nested checkout whose path a qualified reference can name, and skips one under a dot directory, as an agent worktree, since nothing could cite its laws.

- (h) A file with no extension is code only when its name alone picks a tested grammar, as `Dockerfile` and `Containerfile` do, and the walk reads no other.

Proposed by an agent, approved by the owner on 2026-11-15 with support for monorepos: a block alone makes a project, and projects nest.

A file is binary when it holds a NUL byte, as git reads it: encrypted, compiled and compressed content, which no editor writes a comment into, and UTF-16 text with it. Text in another encoding can hold no marker when its extension is no grammar Silcrow parses and no line of it, read as Latin-1 with a `§` written as Latin-1 or as UTF-8, opens with a comment shaped as a marker, an end or a `§ one`. A Latin-1 `.csv` that cites `§ 3` of a statute is skipped; a line shaped as a marker fails it, named, since soundness reads what may be a marker rather than skip it. Images, archives and compiled objects are not walked.

One list says which Markdown files hold decisions, and another, `docs`, which files are the public documentation, so a folder of drafts, archives or ideas is neither unless a list names it.

Not every law is a promise to a reader of the public documentation: a business rule may be private, and a technical one has no reader outside the team. A duty to document every law would push the private ones into public pages, or public prose written to justify the rest. So only a law written `§!`, a public promise, owes a documentation marker, and a plain law owes its code alone. A plain law may still carry a documentation marker, which pins the page that explains it.

**§ <a id="r40mp2y8s">r40mp2y8s</a> A project's decision notes are the Markdown files that the `notes` list of its block matches.**

- (a) The list holds gitignore-style patterns from the project root. A pattern opening with `!` excludes, and the last pattern that matches a path decides.

- (b) ~~`install` writes the list as `docs/decisions/**/*.md`, and a block a commit holds that omits it reads so. A written list that includes no path, or holds a pattern that is not a glob, fails `check`.~~

- (c) A pattern that is absolute or holds a `..` segment fails every verb that reads the notes, and a past `AGENTS.md` that held one names no notes in the history.

- (d) A list that matches no note while a marker of the project points to one of its laws fails `check`.

- (e) A written list that includes no path, or holds a pattern that is not a glob, fails `check`.

- (f) Whitespace separates the patterns of a list, so a pattern that holds a comma outside braces and brackets fails `check`, naming the list split at its commas.

Asked by the owner on 2026-11-17 and 2026-11-29: the block names the decision notes by glob, so a project can split its notes into groups.

A name the block carried could collide with another or drift from the tree. The path cannot, and a marker can spell it.

**§ <a id="as48vtffh">as48vtffh</a> A project is named by its directory relative to the workspace root, and its block carries no name.**

- (a) The root project is `.`, and any other is named by `/`-separated segments of a fixed grammar. A project whose path falls outside it fails every verb.

Asked by the owner on 2026-11-15: name a project by its path, which is stable, and whose move is an acceptable diff.

## Test code

A pin reads test code apart from the code it tests: a name in a test reaches the code under test, and a name in that code never reaches a test, so a helper a test declares cannot stand in for the function a law governs. `stats` counts test code apart for the same reason, and the history counts a re-pin with a test when its commit touched the test. Each language already says where its tests sit, by a directory or by a file name, so Silcrow reads that convention, and a project whose tests sit elsewhere names them in its block. One rule serves every reader, so the follow, the coverage, the history and the review never disagree on what a test is.

A marker sits on the code that decides its law. When a test marker paid the code duty everywhere, an adoption zoned a quarter of a host's tests and left the deciding code bare. Yet a host whose core is a compiled module holds a third of its marked laws only in conformance tests, and there a test is the one carrier. So a project admits test markers by its block, [xs2e8kj86.p](contract/markers.md#xs2e8kj86), and by default a marker stays on the deciding code.

**§ <a id="kwxna1ebv">kwxna1ebv</a> Test code is what the `tests` list of the project's block matches, or each language's convention when the block omits it, and in Rust an item compiled only for tests either way.**

- (a) The conventions are a file under a `tests/` directory, Go `*_test.go`, Python `test_*.py` and `*_test.py`, JavaScript and TypeScript `*.test.*`, `*.spec.*` and a file under `__tests__/`, and Java and Kotlin under `src/test/`.

- (b) ~~The `tests` list holds patterns read as the `notes` list is, or the word `conventions`, which `install` writes and which names each language's convention. A written list that includes no path fails `check`.~~

- (c) The follow, the coverage of `stats`, the history of `stats --history` and the changes `diff` lists under no law read test code by this one rule.

- (d) In Rust, a function under `#[test]`, or under an attribute whose path ends in `::test`, is test code wherever it sits.

- (e) A Rust `mod <name>;` item compiled only for tests makes test code of the whole file it loads, `<name>.rs` or `<name>/mod.rs` where Rust looks for it or the file its `#[path]` names, and of the files their own `mod` items load.

- (f) The `tests` list holds patterns read as the `notes` list is, or the word `conventions`, which names each language's convention. A written list that includes no path fails `check`.

An out-of-line `#[cfg(test)] mod tests;` read as test code only with a `#[path]`, so a marker in its `#[test]` functions passed under `test-markers="error"`.

## Qualified references

**§ <a id="szrkbrw70">szrkbrw70</a> A reference to a law of another project qualifies the id with that project's path, `<projectpath>:<id>`, and resolves only in that project.**

- (a) An unqualified reference resolves in the current project only, and never falls back to another.

- (b) ~~A qualified reference whose path names no project, or names the current project, fails `check`.~~

- (c) A qualified reference whose path names no project, or names the current project, fails `check`, but for a mention a `~~` pair encloses in Markdown or MDX, which is history and is read as [tavfa9ps9.c](model.md#tavfa9ps9) says.

A struck mention is the record of how the product changed, as a struck law is, so (b) gave way: such a mention is read as history, and one qualified with the current project names the local address there, as the argument of a verb does ([d0ta3jafx.b](model/context.md#d0ta3jafx)).

Proposed by an agent, approved by the owner on 2026-11-15: a project path and `:` qualify a reference, and an unqualified one never falls back.

A reference that names the wrong project, or none, is a slip `fix` can repair when the tree says which project was meant. When several projects declare the id, the tree does not say, and `fix` does not guess.

**§ <a id="x2btw6k6f">x2btw6k6f</a> `fix` points a reference at the one project that declares its id, and changes nothing when several do.**

- (a) It strips a qualifier that names the current project, except on an adoption.

- (b) It rewrites a qualified path that names no project, and qualifies an unqualified pointer whose id the current project does not declare, with the path of the one other project that declares it.

Proposed by an agent, approved by the owner on 2026-11-15: `fix` points a reference at the one project that declares its id.

**§ <a id="y0gymc763">y0gymc763</a> A qualified pin hashes the clause as the declaring project writes it, so an edit there fails the pin in every project that implements it.**

## Duties

**§ <a id="cheh1xt61">cheh1xt61</a> A project owes markers for the laws it declares and the clauses it adopts, and only its own markers pay them.**

A project that depends on a law of another project, and wants the duty to implement it in its own tree, adopts it. The adoption is a bold head with no sentence, so it cannot be mistaken for a second declaration of the same law.

**§ <a id="v8b14v6pn">v8b14v6pn</a> A paragraph that is a bold qualified head alone, `§ <projectpath>:<id>` or `§ <projectpath>:<id>.<letter>`, adopts that law or that clause.**

- (a) An adoption declares nothing, and a qualified head that carries a sentence fails `check`.

- (b) An adopted law owes each of its active clauses, or itself when it has none, and an adopted clause owes itself, under the adopter's policy and with qualified markers in the adopter's tree.

- (c) ~~Adopting a struck clause, a clause the named project never declared, a project that does not exist, or a law of the adopter's own project fails `check`.~~

Asked by the owner on 2026-11-15: adopt another project's laws one law at a time.

An adoption's states are [zrsmexfjm](model/markers.md#zrsmexfjm). Its (c) named no struck law and no repair, against [z0xqn70bp](cli.md#z0xqn70bp): an adoption of an address its project does not declare fails ([zrsmexfjm.b](model/markers.md#zrsmexfjm)), and one of a struck law or clause fails and names `accept`, which deletes it ([zrsmexfjm.f](model/markers.md#zrsmexfjm)).

## Verbs across projects

**§ <a id="egfcsmhyg">egfcsmhyg</a> Every verb acts on the nearest project that encloses the working directory, and with `--all` on every project that is not external.**

- (a) ~~The search walks up from the working directory and never above the workspace root. From a directory in no project a verb fails and lists the projects, unless it takes `--all`.~~

- (b) `check --all` fails when any project fails, and names the project of each finding.

- (c) ~~In a workspace with no project, a verb that acts on a project fails, with or without `--all`, with one message that Silcrow is not installed there, and names `silcrow install`, after `git init` outside git.~~

- (d) ~~When `fix --all` fails in one project, it still fixes every other, then fails naming each project that failed with its error.~~

- (e) The search walks up from the working directory and never above the workspace root. From a directory in no project a verb other than `install` fails and lists the projects, unless it takes `--all`.

- (f) `install` writes the block of the nearest project that encloses the working directory, naming it on stderr when it is not the working directory, and where none encloses it makes the working directory a project.

- (g) When `fix --all` fails in one project, it writes nothing for any beyond the conflicts [fcknw57x1](git.md#fcknw57x1) resolves first, and fails naming each project that failed with its error.

- (h) In a workspace with no project, a verb that acts on a project of the worktree fails, with or without `--all`, with one message that Silcrow is not installed there, and names `silcrow install`, after `git init` outside git. `log`, `diff A..B` and `stats --history A..B` read their projects from the commit instead.

The struck (c) failed `log`, `diff A..B` and `stats --history A..B` in a worktree whose `AGENTS.md` was deleted or moved, while they read commits alone and the worktree is hidden to them ([g4vqb5q5m](model/context.md#g4vqb5q5m)); [egfcsmhyg.h](#egfcsmhyg) succeeds it. `stats --history` with no range still names its default branch from the worktree's block.

Proposed by an agent, approved by the owner on 2026-11-15: a verb acts on the nearest project, `install` making one where none encloses it, and `--all` on every one. Asked by the owner on 2026-11-30: `fix --all` fixes the other projects when one fails.

The struck (a) failed `install` in a directory of no project, where it makes one; [egfcsmhyg.e](#egfcsmhyg) succeeds it and [egfcsmhyg.f](#egfcsmhyg) states what `install` does.

One project's unparsable pin is no reason to leave the minted ids and new pins of the others undone, and a run that stopped at the first failure would hide every later one until the next run. Settled on 2026-12-05 by the owner's principle that the model of context states ([d0ta3jafx](model/context.md#d0ta3jafx)): a run that fails writes nothing, so the struck (d) gave way, and the run still names every project that fails.

The published tree is one comparison point for the whole workspace, and a project's notes there are those its own list named at that point, so moving the notes or changing the list hides no published law.

**§ <a id="jysxdrpj5">jysxdrpj5</a> The published laws of each project are read from the notes that its `notes` list, as its `AGENTS.md` declares it at the one fork point computed for the workspace, matches there.**

**§ <a id="z75jh6fxe">z75jh6fxe</a> `accept` of a law rewrites the pointers to it in every project that is not external: the unqualified ones in its own project, and elsewhere those qualified with its project's path, cite anchors included.**

Proposed by an agent, approved by the owner on 2026-11-15: `accept` rewrites a law's id across the whole monorepo.

**§ <a id="ave4h4m3g">ave4h4m3g</a> ~~The hooks and the skill pointer belong to the workspace, and the `AGENTS.md` block belongs to each project.~~**

- (a) The hooks and the skill pointer are compared and written at the workspace root, once.

- (b) `install` writes the block of the nearest project, or of the working directory when no project encloses it.

- (c) Each hook event runs on every project that is not external.

Retired on 2026-12-03, with no request of the owner behind it: [k3v7hb6mk.c](harness.md#k3v7hb6mk) and [gyhzk1qye.a](git.md#gyhzk1qye) carry where the skill pointer and the hooks live, [egfcsmhyg.f](#egfcsmhyg) the project `install` writes, and [gyhzk1qye.f](git.md#gyhzk1qye) the projects a hook acts on.
