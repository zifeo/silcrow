# Markers

A law that lives only in a note is a wish. The marker is where the tree says which code or which documentation carries a law out, and its form, its span and its pin are the model of [contract.md](contract.md).

Where a marker goes is guidance, printed by `silcrow agent code`, `silcrow agent adopt` and `silcrow agent review`: the block that holds the clause first, and a `§ end` only when the rest of the block is not governed by the clause. A stretch cut shorter than its block leaves the code after it unread, so an edit there moves no pin while the clause still governs it. A `§ one` marker narrows the span to the statement or member below it, a field, an argument, a match arm or a dict entry, and lists every address that statement carries alone, each with its own pin: it fits only where that statement carries the whole clause, since a value computed there and used further down leaves the use unread, and the block takes it. A mention is the other way a document points at a law: a cite in prose, read and resolved but never pinned. A manual names laws in plain text more often than it links them, so a mention is resolved like any cite, and one that names a retired clause warns rather than fails, since the prose around it may still be true history.

## Mentions

**§ <a id="mwneg21bd">mwneg21bd</a> A `§ <id>` or `§ <id>.<letter>` written in the prose of a documentation file is a mention, a cite that `check` resolves.**

- (a) A mention whose id or letter no law declared fails `check`.

- (b) ~~A mention of a struck or retired clause warns.~~

- (c) A mention stands in prose: a `§` in inline code or a code fence reads as text, and one in a marker or an end reads as that marker or end, never as a cite.

- (d) A documentation file is one the `docs` list of the `AGENTS.md` block matches, and mentions are read there.

A mention of a struck address or a tombstone warns and says to strike the mention or point it at the successor ([tavfa9ps9.b](model.md#tavfa9ps9)), and a mention a `~~` pair encloses is history, which may name what is gone and never what no law held ([tavfa9ps9.c](model.md#tavfa9ps9)).
