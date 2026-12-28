# Normalisation

A pin hashes its closure as the language reads it, not as its bytes are laid out, so a formatter rewrite moves no pin and a change of behaviour always does. Where the two cannot be told apart, the bytes win. Parentheses are the sharpest case: `() => ({ id })` returns an object and `() => { id }` runs a block with a label, and the host with the most JavaScript holds 761 arrow bodies of the first form, so parentheses fall only where a closed list of positions proves the grammar reads the same without them. Replaying the published hosts, the equal forms a formatter writes spared 52 of 3,786 drifts, each a change of comments or layout alone.

**§ <a id="k6rfj5k37">k6rfj5k37</a> Two forms normalise alike only when the language reads them as one program, or under a listed erasure. When equality cannot be shown, the bytes are kept.**

- (a) Equal forms: comments, whitespace between tokens and in Markdown or HTML prose, a CRLF line break, a trailing separator, and the alternate spellings the shape cases list, parentheses among them only in a closed list of positions where the grammar reads the same program without them.

  - (aa) A WIT doc comment, `///` or `/** */`, is a comment, as a Rust doc comment is.

- (b) Erasures, which may hide a behaviour change: TypeScript type syntax, Rust lifetimes, and Rust attributes that only document, lint, hint or mark tests.

- (c) ~~Erasures too: the name and visibility of a followed declaration or of one around the span, and a followed call, written as the hashes of the cycles it denotes, with the member's name in a cycle of several.~~

- (d) ~~A local is written as its binding site when every site that binds it lies in the closure, or in a span nested in the span that reads it, and nothing reads it by its name. Every language but Rust, Python, JavaScript and TypeScript keeps every name.~~

- (e) With no tested grammar, comments are those of a table by extension, a line opening with `//`, `#` or `-- ` in an extension the table does not name opens no string, the text is composed to NFC, and whitespace runs collapse inside literals too.

- (f) Law text outside a fence is read composed to NFC, with whitespace runs collapsed and its head, ids and anchor wraps stripped. A fence keeps its bytes.

- (g) The shape cases under `src/shape_cases/` specify the tested grammars and the serialisation of each.

- (h) A YAML or `.tpl` file under a `templates` directory is a Helm template, and each Go template action `{{ }}` in it reads as its bytes: one alone on its line as a line of its own, one beside other text as text of the scalar that holds it.

- (i) In a systemd unit, the value of a directive reads as its bytes, each line a backslash continues included, and a comment line among them reads as a comment.

- (j) In Rust, Python, JavaScript and TypeScript, a name is written as its binding site only when its whole scope lies inside a function, every site that binds it lies in the closure or a span nested in the reading span, and no caller, class, format string or macro reads it by name. Every other name keeps its text.

- (k) Erasures too: the name of a followed function or constant or of a declaration around the span, the visibility of any declaration followed or around the span, and a followed call, written as the hashes of the cycles it denotes, with the member's name in a cycle of several. A followed class keeps its name, read at run time.

- (l) In SQL, an optimizer hint `/*+ */` and a MySQL `/*! */` are code, since the engine runs them.

- (m) The dollar-quoted body of a SQL routine reads as the SQL it holds when it opens with a word that opens a SQL body and its quotes, comments and brackets close in it, and as its bytes otherwise, since in Python the indentation decides.

- (n) A `.lua` file that does not parse as Lua and parses as Luau reads as a `.luau` file does, with no tested grammar.

A pin on a Django setting, a Next.js route handler or two error classes stayed when the name changed, since a module name was numbered as a local and a TypeScript class name was erased as a type. A framework, an importer or a macro reads such a name, so numbering is the exception a function body proves.

A protobuf field reads its number, its type and its name: the binary encoding reads the number and the type, while the JSON mapping and the generated code read the name. A WIT doc comment documents the interface, as a Rust one does. Lua binds a `local` whose initialiser reads the outer name it shadows, so its names keep their text.

An editor colours `.lua` and opens `.luau` as plain text, so projects keep typed scripts under the first, where the Lua grammar takes a type for a syntax error. The Luau grammar tree-sitter publishes, last released in 2024, failed on 16 of the 17 valid scripts of one project, on `typeof(...)` among others, so a Luau parser decides what the file is and the fallback pins it. A file broken in both languages stays Lua and fails, since nothing shows what it means.
