# Contract

A pin exists so that an agent cannot edit the code of a law without a person noticing. It is not a proof against an adversary: a comparing `check` in CI and the review in `diff` handle the deliberate change. Every language has an unbounded set of forms by which a name or a statement changes what a span does, through scope, imports, `cfg`, mutation or control flow, and modelling them did not converge: each form closed opened the next.

So a pin reads a closure: a least set of syntactic units, built by a fixed list of rules that read syntax alone and narrowed only by a closed list. Two forms hash alike only when the language reads them as one program, or under a closed list of erasures. Python annotations are hashed: pydantic, FastAPI and dataclasses read them at run time. Everything outside the closure is unread by definition, so a limit is the complement of the rules and never a clause. A case either follows from the rules, and is a named test, or it is a stated limit of [limits.md](limits.md). An audit finding outside these two pages is not a defect of Silcrow.

Reading whole units costs noise rather than a missed read. The README describes that noise.

## The laws

**§ <a id="xs2e8kj86">xs2e8kj86</a> A marker is a comment that opens its own line and reads `§ [<project>:]<id>[.<letter>][@<digest>]`, in a comment syntax of its file.**

- (a) A marker, an end or a mark is a comment, and text inside a string, a heredoc, a template or a code block reads as that text.

- (b) A comment that opens with `§` and an id-shaped token but is not a well-formed marker fails `check`.

- (c) A marker pays the code duty of its law or clause when its file matches the `code` list of the `AGENTS.md` block, and a Markdown file never pays it.

- (d) Each active clause, or an active law with none, owes a marker that pays its code duty, and each active public promise owes a marker of itself or of a clause in a file the `docs` list matches. An unknown attribute fails `check`.

- (e) `code` and `docs` are lists of patterns read as `notes` is: `install` writes `code` as every file, `**/*`, and `docs` empty, and a block a commit holds reads so where it omits them.

- (f) A file the `docs` list matches is documentation, in any language with a comment syntax, whatever `code` matches, and a marker in any other Markdown file that is not a decision note fails `check`.

- (g) In a file with no tested grammar whose string rules Silcrow does not know, a line that opens like a marker below a quote left open fails `check`, since it may lie inside a string.

- (h) A `§ one` marker reads `§ one` and a comma-separated list of such addresses, each with its own digest, and it fails `check` when its list names an address twice or a law beside one of its own clauses.

- (i) In Markdown a marker is an HTML comment, and in MDX, whose compiler refuses one, also a `{/* */}` comment.

- (j) A public promise fails `check` while the `docs` list of its block is empty, named with the attribute to set.

- (k) Under `test-markers="error"`, which `install` writes, a marker in test code fails `check`, named with the attribute. Under `warn` it pays the code duty with a warning, and under `allow` without one.

- (l) `test-markers` may follow its value with rules `<glob>:<value>`, each glob read as a pattern of the `notes` list, and the last rule whose glob matches a file of test code sets the value there.

- (m) In TSX and JSX a marker is also the comment of an expression container, `{/* */}`, the one comment JSX children hold.

A large host keeps a conformance suite, where a test is the one carrier of a law its compiled module decides, beside unit tests that carry none. One value per project forced it to fail that suite or to admit a marker in every test. Path rules keep one attribute, so the block stays the one place that sets the policy, and `install` keeps them as written.

A Dockerfile instruction later in its stage can override a pinned one, `USER root` after `USER app`, and the pin of one instruction does not read it. The replayed hosts held no pinned Dockerfile, and no such override in their recent hundreds of commits, so the override stays a stated limit rather than a wider read.

**§ <a id="rr512n5e2">rr512n5e2</a> A marker's span is the smallest grouping construct that holds it, or the lines from it to the `§ end` line of its address below it.**

- (a) In Markdown the span is the marker's section, up to the next heading of its level or higher. With no tested grammar and no `§ end`, it runs to the end of the file.

- (b) Each `§ end` closes the nearest marker of its address above it, and one that closes none fails `check`.

- (c) A span strictly inside another is cut out of it and leaves one hole token, or none when only the close of the outer span follows it.

- (d) An address has at most one marker in a span, and a span that holds no statement once the spans nested in it are cut out fails `check`.

- (e) A marker that no span holds pins nothing and fails `check` and `fix`.

- (f) Two markers whose spans are identical, or overlap without one holding the other, fail `check`, whatever their addresses.

- (g) In Rust, Python, JavaScript and TypeScript, a span fails `check` when every statement it holds outside its nested spans is a call, or a `return` or `await` of one, to a name the project declares and the closure does not follow, with only names or fields of names as receivers and arguments.

- (h) A `§ one` marker spans the statement or member right below it in its construct, its attributes and nested blocks included, and in Markdown the block element below it. With nothing below it in its construct, or in a file with no tested grammar, it fails `check`.

- (i) A member is read from syntax alone: a field, an argument, a match arm or case clause, an enum variant, an object or dict entry, a class member, an element of an HTML document, a CSS declaration, an HCL attribute, a YAML entry or item, a Cedar policy, a Dockerfile instruction, or a Prisma block or field.

- (j) A `§ end` that closes a `§ one` marker fails `check`, and the addresses of one list count as one marker.

- (k) In TSX and JSX, a marker among the children of an element spans the child right below it, an element, a self-closing element or an expression container, as a `§ one` marker does, and with no such child below it fails `check`.

- (l) A marker that no construct holds, on the line above a module-level function or a Cedar policy, spans it as a `§ one` marker would, its attributes, decorators and annotations included.

- (m) In YAML and a Dockerfile, where an entry or an instruction is its own grouping construct, every marker spans the mapping entry, sequence item or instruction right below it as a `§ one` marker does, nested entries included, and a Dockerfile pin reads no instruction after its own.

- (n) In the token tree of a Rust macro, a marker spans the tokens right below it up to the next `,` or `;` of that tree, or through a `{ }` group after `=>`, as a `§ one` marker does.

- (o) A Rust field initializer and match arm group what they hold: a marker between the name and the value of a field, or before the guard of an arm, spans that field or arm.

A React host decides in its JSX what a person sees, and a JSX child holds no statement a marker could name.

**§ <a id="d1bc2zca5">d1bc2zca5</a> A pin is the digest of the closure of its span, and `check` fails when the digest computed now differs from it or cannot be computed.**

- (a) The digest hashes an injective, deterministic serialisation of the normalised units of the closure, where each followed body enters as the hash of its cycle of calls.

- (b) It is five Crockford symbols: the low 25 bits of the first four BLAKE3 bytes read big-endian, the least significant five bits first.

- (c) A unit of the closure that cannot be read or lies in a top-level item that does not parse fails `check`, `fix` and `accept`, as does an error that may swallow code after it, in a file the closure reads or the cone of a name denoting nothing. No other parse error fails, and a failing unit is never skipped.

- (d) The closure is read from one snapshot per project of its regular files. A symbolic link, the code of another project and anything outside the tree are never read.

- (e) `fix` pins a bare marker with a span unless it drifted, and such a bare marker fails `check`.

- (f) The serialisation, the normalisation, the closure rules, the grammars, the digest length and the id function are the hashing scheme. A change to any is a version bump; in a project its remint lands alone in a `Silcrow-Op: remint` commit, and in Silcrow's own repository with the change that makes it.

How a merge conflict marker line reads where no refusal stopped the run is [fcknw57x1.e](git.md#fcknw57x1).

- (g) A key repeated in a YAML mapping that holds or encloses a span fails `check`, naming both lines, since YAML readers disagree on which one wins.

**§ <a id="kv22y3ap6">kv22y3ap6</a> The closure of a span holds at least these units.**

- (a) The span and its address text: project path, id, letter, carrying sentence, the lines under the head, and at clause grain the clause body.

- (b) In Rust, Python, JavaScript, TypeScript, Bash and CSS: the code from the outermost function around the span to it, and the headers of classes, `impl`s or traits around it.

- (c) With no function around the span, (b) reads from its top-level statement, plus the rest of the outermost loop around it or of a call whose closure holds it.

- (d) Each project declaration a name of the span or of a followed body denotes, transitively: a function or constant whole, a class by its header, constructors and non-method statements.

- (e) A constant is a Rust `const` or `static`, a top-level name of a Python, JavaScript or TypeScript file, or a class attribute or `static` field.

- (f) In Python, JavaScript and TypeScript, a constant brings as text every top-level statement of its file that holds its name as a token.

- (g) In the code (b) and (c) read, a call keeps its text, and an uncalled name that denotes no function counts as a span name.

- (h) Of the import and `use` lines of the span's file, the import of each name that spells a name of the span or a segment of its qualifier, as its tokens: a line that imports several names is one import per name.

- (i) In Markdown, the destination and title of each reference link and image the span uses, and the text of each footnote it cites.

- (j) In YAML, from its document root down, the key of each mapping entry around the span, the scalar entries of each mapping around it, which name the item it sits in, and the position of each sequence item around it, since where a key sits decides what it configures.

- (k) The files a pin reads are those that hold a unit of its closure: the file of its span, the file of each declaration (d) brings, and the note that declares its law.

**§ <a id="pyw49tg9j">pyw49tg9j</a> A name denotes a declaration of its name in its language, JavaScript and TypeScript as one, and on its side of test code, only when this closed list leaves one.**

- (a) A local of a function around the name, and a method called on one, stay within the span that reads them and denote no declaration. A Bash function name reads as its function.

- (b) A bare name its own file declares at top level denotes that declaration, unless an import line of the file spells it from the project.

- (c) A receiver (`self`, `this`, `cls`, `Self`) narrows to members of the class or `impl` around it, a capitalised qualifier to its type's members, other names to non-members.

- (d) A lowercase qualifier, and a capitalised one (c) leaves empty, narrow to the files their last segment names, as a stem or package directory.

- (e) A narrowing to members or to files applies only when it leaves at least one declaration.

- (f) Rust declarations under a `cfg` other than `test` count as one.

- (g) A Rust type position, a function or class in a refutable pattern, a class read without a call, and a read through a receiver (c) leaves empty keep their text in the digest and denote no declaration.

- (h) A name outside the project by its text keeps its text in the digest and denotes no declaration: a path from `std`, `core`, `alloc` or an undeclared crate, a capitalised qualifier naming no declaration, or a name imported only from those or from no project file.

- (i) A JavaScript or TypeScript import whose specifier opens with a prefix that the nearest `tsconfig.json` `compilerOptions.paths` or `deno.json` `imports` maps, a plain prefix to one relative path, imports from the project path it maps to.

- (j) A Rust path whose head, or the `use` path that binds its head, starts at `crate` or at a crate a `Cargo.toml` of the project names narrows to the files of that crate, those whose nearest `Cargo.toml` is its own.

**§ <a id="jncrstyg1">jncrstyg1</a> Boundaries, the cone and follow marks cut the closure.**

- (a) A function whose own marker spans it whole, other than by a `§ end` stretch, is a boundary: callers do not read it, since its own pin guards it.

- (b) When the pin of a boundary drifts, `check` warns with, and `diff` shows, the laws whose spans reach it without reading it.

- (c) `silcrow:technical` on a declaration: no caller reads it. `silcrow:functional`: every caller reads it, past the cone too. `silcrow:skip` on a call: it denotes nothing. `silcrow:follow`: it reads past a boundary and the cone.

- (d) Precedence: outside the tree, skip, technical, follow, functional, boundary, cone. A `silcrow:follow` method call that denotes nothing denotes the one method of its name, other than one around the call, that the language and test side of [pyw49tg9j](#pyw49tg9j) leave, and with none or several it denotes nothing.

- (e) A mark is a comment on the line above its declaration, past doc comments, attributes and decorators, or above a call line, where it marks each outermost call. One that names no mark or attaches to nothing fails `check`.

- (f) A call that denotes nothing, that a cut stops, or that stays inside its own cycle keeps its name text in the stream.

- (g) The cone: a name reaches a declaration only in the directory of the name's file or below it.

- (h) A `silcrow:follow` call that denotes nothing, a library call or a call on a value, passes the mark to the outermost calls and names it holds, down to those that denote a declaration. A mark that reaches none fails `check`.

**§ <a id="m6v1vwnh0">m6v1vwnh0</a> A pin reads exactly its closure.**

## Fail closed

A unit of the closure that cannot be computed leaves the digest undefined, and the pin fails, as [d1bc2zca5.c](#d1bc2zca5) says. Nothing is skipped to make a pin pass.

## The theorem and the stated limits

What these laws prove, what an auditor checks against them, and every stated limit outside them are in [limits.md](limits.md).
