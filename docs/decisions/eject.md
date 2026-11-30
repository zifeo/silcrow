# Eject

A team that stops using Silcrow keeps its decision notes, because the problems, the options that lost, and the laws are still the record of why the code is the way it is. `eject` removes the machinery and leaves that record as plain prose a stranger can read. Git history is the record of what Silcrow did, so `eject` never touches it.

**§ <a id="qeka6zh48">qeka6zh48</a> `silcrow eject` removes Silcrow from a project and leaves its notes as plain prose.**

- (a) `eject` acts on the nearest project, and `--all` on every project that is not external. An external project is never written.

- (b) In code and documentation, every line that is a marker, an explicit end, or a follow mark is deleted. No other line changes.

- (c) In a decision note, an active law head keeps its bold sentence and loses its `§`, its id, and its anchors. An active clause stays as the list item it is.

- (d) An adoption, a struck law, a struck clause and a tombstone are deleted, with the body the parser attaches to each.

- (e) A cite link is replaced by its link text.

- (f) The Silcrow block is removed from the `AGENTS.md` of each project it ejects. A file left with only whitespace is deleted.

- (g) When no project that is not external remains, the skill pointer, each native skill copy recognised as ours, and each git hook whose script is the one `install` writes are deleted. A file it does not recognise is left alone.

- (h) `eject` refuses, and writes nothing, while a project it leaves in place holds a reference qualified with the path of a project it ejects. It names each one.

- (i) `eject` writes the worktree alone, and the commits, the refs and the index stay as they were.
