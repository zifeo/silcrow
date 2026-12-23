# Eject

A team that stops using Silcrow keeps its decision notes, because the problems, the options that lost, and the laws are still the record of why the code is the way it is. `eject` removes the machinery and leaves that record as plain prose a stranger can read: what holds, its clauses lettered in order, and no id that points nowhere once the anchors are gone. A struck law and a struck clause stay in git history, which is the record of what Silcrow did, so `eject` deletes them from the prose and never touches the history.

**§ <a id="qeka6zh48">qeka6zh48</a> `silcrow eject` removes Silcrow from a project and leaves its notes as plain prose.**

- (a) `eject` acts on the nearest project, and `--all` on every project that is not external. An external project is never written.

- (b) ~~In code and documentation, every line that is a marker, an explicit end, or a follow mark is deleted. No other line changes.~~

- (c) ~~In a decision note, an active law head keeps its bold sentence and loses its `§`, its id, and its anchors. An active clause stays as the list item it is.~~

- (d) ~~An adoption, a struck law, a struck clause and a tombstone are deleted, with the body the parser attaches to each.~~

- (e) ~~A cite link is replaced by its link text.~~

- (f) The Silcrow block is removed from the `AGENTS.md` of each project it ejects. A file left with only whitespace is deleted.

- (g) ~~When no project that is not external remains, each skill file an older release wrote, the pointer and each native copy, recognised as ours, and each git hook whose script is the one `install` writes are deleted. A file it does not recognise is left alone.~~

- (h) `eject` refuses, and writes nothing, while a project it leaves in place holds a reference qualified with the path of a project it ejects. It names each one.

- (i) `eject` writes the worktree alone, and the commits, the refs and the index stay as they were.

- (j) An adoption and a tombstone are deleted, with the body the parser attaches to each.

- (k) ~~A struck law head keeps its struck sentence in bold and loses its `§`, its id and its anchors, and a struck clause stays as the list item it is.~~

- (l) In a decision note, a law head, active or a draft, keeps its bold sentence and loses its `§` with its marks, its id and its anchors. A clause, active or a draft, stays as the list item or the table row it is, and a draft one loses the `?` after its letter.

- (m) When no project that is not external remains, each git hook whose script is the one `install` writes, or the `commit-msg` script an older release wrote, is deleted, and a hook with any other script is left alone.

- (n) In code and documentation, every line that is a marker, an explicit end, or a follow mark is deleted, and every other line keeps its text, apart from the cites its comments and its prose hold.

- (o) In a decision note, a documentation file and a code comment, a cite whose text is a law id, with or without a clause letter, is deleted, with its parentheses when they hold nothing else, and with the `, ` or ` and ` that joins it to another cite.

- (p) A cite whose text is other than a law id keeps its text and its link without the fragment that names the law, and a cite to a law of its own note keeps its text alone.

- (q) A reference `[<id>]`, its id in backticks or not, that names a law is a cite whose text is its id. A link reference definition whose label is a law id is deleted with its line, and any other loses the fragment that names a law.

- (r) A struck law is deleted with its clauses and the context between them, and a struck clause is deleted with the body the parser attaches to it.

- (s) The clauses each remaining law keeps, active or a draft, are lettered (a), (b), (c) in the order its note writes them, and each letter of its own the law's text names as `(x)` is written as the letter its clause now holds.

- (t) A mention `§ <id>` or `§ <id>.<letter>` that names a law, struck or not, is a cite whose text is its id.

Asked by the owner on 2026-11-15: an `eject` that removes Silcrow from code and docs; struck laws kept as prose, approved by the owner on 2026-12-03. Asked by the owner on 2026-12-04: `eject` takes off the draft mark of a clause as it does of a head, so (l) replaces (c). Decided by the owner on 2026-12-06: `eject` reads no skill file an older release wrote, since very few projects installed one, so (g) gave way to (m). Decided by the owner on 2026-12-07, after an `eject` left ids that pointed nowhere and letters with gaps: `eject` deletes struck laws and struck clauses, letters what remains in order, and deletes each cite that is only an id, in notes and in code comments alike, so (b) gave way to (n), (e) to (o), (p) and (q), and (k) to (r) and (s).
