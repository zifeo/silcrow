# Markers in code

A marker is the one place where the tree says which code or which documentation carries a law out. It has to be read the same by every tool that walks the file, written in the file's own comment syntax so no compiler or formatter refuses it, and told apart from text that only looks like one. This note states its form and the duty it pays. Its span and its pin are [contract.md](../contract.md).

**§ <a id="xs2e8kj86">xs2e8kj86</a> A marker is a comment that opens its own line and reads `§ [<project>:]<id>[.<letter>][@<digest>]`, in a comment syntax of its file.**

- (a) A marker, an end or a mark is a comment, and text inside a string, a heredoc, a template or a code block reads as that text.

- (b) A comment that opens with `§` and an id-shaped token but is not a well-formed marker fails `check`.

- (c) A marker pays the code duty of its law or clause when its file matches the `code` list of the `AGENTS.md` block, and a Markdown file never pays it.

- (d) Each active clause, or an active law with none, owes a marker that pays its code duty, and each active public promise owes a marker of itself or of a clause in a file the `docs` list matches. An unknown attribute fails `check`.

- (e) ~~`code` and `docs` are lists of patterns read as `notes` is: `install` writes `code` as every file, `**/*`, and `docs` empty, and a block a commit holds reads so where it omits them.~~

- (f) A file the `docs` list matches is documentation, in any language with a comment syntax, whatever `code` matches, and a marker in any other Markdown file that is not a decision note fails `check`.

- (g) ~~In a file with no tested grammar whose string rules Silcrow does not know, a line that opens like a marker below a quote left open fails `check`, since it may lie inside a string.~~

- (h) A `§ one` marker reads `§ one` and a comma-separated list of such addresses, each with its own digest, and it fails `check` when its list names an address twice or a law beside one of its own clauses.

- (i) In Markdown a marker is an HTML comment, and in MDX, whose compiler refuses one, also a `{/* */}` comment.

- (j) A public promise fails `check` while the `docs` list of its block is empty, named with the attribute to set.

- (k) ~~Under `test-markers="error"`, which `install` writes, a marker in test code fails `check`, named with the attribute. Under `warn` it pays the code duty with a warning, and under `allow` without one.~~

- (l) `test-markers` may follow its value with rules `<glob>:<value>`, each glob read as a pattern of the `notes` list, and the last rule whose glob matches a file of test code sets the value there.

- (m) In TSX and JSX a marker is also the comment of an expression container, `{/* */}`, the one comment JSX children hold.

- (n) ~~In a file of a tested grammar other than Markdown, a line that opens like a marker inside a string, a heredoc or a YAML block scalar fails `check`, named by its line, since the grammar reads it as text and it pins nothing.~~

- (o) `code` and `docs` are lists of patterns read as `notes` is.

- (p) Under `test-markers="error"`, the default, a marker in test code fails `check`, named with the attribute. Under `warn` it pays the code duty with a warning, and under `allow` without one.

- (q) In a file other than Markdown, a line that opens like a marker inside a string, a heredoc or a YAML block scalar fails `check`, named by its line, since it reads as text and pins nothing. With no tested grammar, a quote left open above it opens such a string.

A marker in a YAML `source: |` block carried a digest nothing verified, and `check` passed. An apostrophe in the prose of a PHP page, or a quote in a Ruby pattern, did the same to every marker below it, so one rule covers each language.

A large host keeps a conformance suite, where a test is the one carrier of a law its compiled module decides, beside unit tests that carry none. One value per project forced it to fail that suite or to admit a marker in every test. Path rules keep one attribute, so the block stays the one place that sets the policy, and `install` keeps them as written.

A Dockerfile instruction later in its stage can override a pinned one, `USER root` after `USER app`, and the pin of one instruction does not read it. The replayed hosts held no pinned Dockerfile, and no such override in their recent hundreds of commits, so the override stays a stated limit rather than a wider read.
