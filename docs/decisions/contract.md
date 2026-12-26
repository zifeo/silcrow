# Contract

A pin exists so that an agent cannot edit the code of a law without a person noticing. It is not a proof against an adversary: a comparing `check` in CI and the review in `diff` handle the deliberate change. Every language has an unbounded set of forms by which a name or a statement changes what a span does, through scope, imports, `cfg`, mutation or control flow, and modelling them did not converge: each form closed opened the next.

So a pin reads a closure: a least set of syntactic units, built by a fixed list of rules that read syntax alone and narrowed only by a closed list. Two forms hash alike only when the language reads them as one program, or under a closed list of erasures. Python annotations are hashed: pydantic, FastAPI and dataclasses read them at run time. Everything outside the closure is unread by definition, so a limit is the complement of the rules and never a clause. A case either follows from the rules, and is a named test, or it is a stated limit of [limits.md](limits.md). An audit finding outside these two pages is not a defect of Silcrow.

Reading whole units costs noise rather than a missed read. The README describes that noise.

## The laws

The form of a marker and the duty it pays are [xs2e8kj86](contract/markers.md#xs2e8kj86).

**§ <a id="rr512n5e2">rr512n5e2</a> A marker's span is the smallest grouping construct that holds it, or the lines from it to the `§ end` line of its address below it.**

- (a) In Markdown the span is the marker's section, up to the next heading of its level or higher. With no tested grammar and no `§ end`, it runs to the end of the file.

- (b) Each `§ end` closes the nearest marker of its address above it, and one that closes none fails `check`.

- (c) A pinned span strictly inside another is cut out of it and leaves one hole token, or none when only the close of the outer span follows it, and a bare one stays read by the outer pin until it is pinned.

- (d) An address has at most one marker in a span, and a span that holds no statement once the spans nested in it are cut out fails `check`.

- (e) A marker that no span holds pins nothing and fails `check` and `fix`.

- (f) Two markers whose spans are identical, or overlap without one holding the other, fail `check`, whatever their addresses.

- (g) In Rust, Python, JavaScript and TypeScript, a span fails `check` when every statement it holds outside its nested spans is a call, or a `return` or `await` of one, to a name the project declares and the closure does not follow, with only names or fields of names as receivers and arguments.

  - (ga) A call that denotes a boundary whose own marker carries the law of the span counts for (g) as followed, since that marker's pin guards the code that acts.

- (h) A `§ one` marker spans the statement or member right below it in its construct, its attributes and nested blocks included, and in Markdown the block element below it. With nothing below it in its construct, or in a file with no tested grammar, it fails `check`.

- (i) A member is read from syntax alone: a field, an argument, a match arm or case clause, an enum variant, an object or dict entry, a class member, an element of an HTML document, a CSS declaration, an HCL attribute, a YAML entry or item, a Cedar policy, a Dockerfile instruction, or a Prisma block or field.

  - (ia) A member is also a TOML table, array table or pair, a systemd section or directive, a KCL config entry, and a KCL check expression with its message.

- (j) A `§ end` that closes a `§ one` marker fails `check`, and the addresses of one list count as one marker.

- (k) In TSX and JSX, a marker among the children of an element spans the child right below it, an element, a self-closing element or an expression container, as a `§ one` marker does, and with no such child below it fails `check`.

- (l) A marker that no construct holds, on the line above a module-level function, a KCL schema, rule, mixin, protocol or assignment, or a Cedar policy, spans it as a `§ one` marker would, its attributes, decorators and annotations included.

  - (la) In protobuf and WIT the file is a grouping construct, and a marker that no other construct holds, on the line above a message, enum, service, `extend`, interface, world or nested package, spans that item as a `§ one` marker would.

- (m) In YAML, TOML, a systemd unit, a Dockerfile and a KCL config literal, where a member is its own grouping construct, every marker spans the member right below it as a `§ one` marker does, and a Dockerfile pin reads no instruction after its own.

- (n) In the token tree of a Rust macro, a marker spans the tokens right below it up to the next `,` or `;` of that tree, or through a `{ }` group after `=>`, as a `§ one` marker does.

- (o) A Rust field initializer and match arm group what they hold: a marker between the name and the value of a field, or before the guard of an arm, spans that field or arm.

- (p) `check` warns on a marker with no `§ end`, other than a `§ one`, below statements or members of its construct that its pin reads only because its span holds them, outside the code before a span on the statement or member right below the marker that [kv22y3ap6](#kv22y3ap6) reads, naming its line and their count.

  - (pa) The docstring that opens a Python module, class or function counts for (p) as no statement.

A marker above a method of an `impl`, a trait or a class, or among the attributes of a Terraform block, reads the whole construct, the members above it included, and an edit of a sibling drifts it. The span stays the construct, as the rule reads it, and the warning shows the read to the person who placed the marker: a `§ one`, a `§ end`, or the top of the construct says what was meant. The code before a span, from the outermost function around it or else from the top-level statement that holds it, as [kv22y3ap6.b](#kv22y3ap6) and [kv22y3ap6.c](#kv22y3ap6) read it, already holds the statements above a marker in a function, the entries above it in a top-level object literal and the attributes and constants above it in a top-level class or `impl`, so moving that marker changes nothing a pin reads.

- (q) In YAML, a marker with no `§ end`, other than a `§ one`, above the first key of a document spans the whole mapping of that document, in place of (m); a marker above any other entry spans that entry.

- (r) In a Helm template, a marker above a `define` action spans it through its matching `end`, as Go templates nest `if`, `range`, `with`, `define` and `block`.

- (s) The `§ end` stretch of another address that holds a marker is a grouping construct for it: a construct that reaches past the innermost such stretch gives way to that stretch.

- (t) In a Helm template, a YAML entry holds each action line below it that stands deeper than it, since the action renders the value of that entry.

- (u) A member is also an item of a parenthesised SQL list, a column or a constraint of a table among them.

- (v) In SQL a statement is a grouping construct, and a marker that no statement holds spans the one right below it as a `§ one` marker would. A statement that creates a routine or a trigger runs through the end of its body, the `;` inside it included.

A span that only calls a boundary of its own law guards that law through the boundary's pin, yet failed as guarding nothing. A Python docstring opens its construct by convention, so a marker right below it sits at its top, and the outer pin never reads a member that a pinned nested span cuts out.

A Kubernetes manifest carries its law above `apiVersion`, and the marker there read that one key, while 0.1 read the document to its end.

A Lua chunk reads as a Python module body: no construct, so a marker there spans a function below it or runs to its `§ end`. A protobuf or WIT file carries its law above `syntax` or `package`, as a manifest does above `apiVersion`, so the file is a construct, and an item below it is spanned as a module-level function is.

The most frequent misplacement an adoption sweep found was a `§ one` on a binding whose value the code below uses: the pin guards the name and not the decision. A name read again below is no sign of that, since a binding that holds the decision is read further down as well, so the review protocol asks the reviewer to judge each such marker.

Much of what a business forbids lives in a schema: a unique email, a row only its owner reads, an amount never negative. SQL has as many dialects as engines, and Silcrow reads the structure they share, since a pin needs where a statement starts and ends and not what each clause means.

A React host decides in its JSX what a person sees, and a JSX child holds no statement a marker could name.

**§ <a id="d1bc2zca5">d1bc2zca5</a> A pin is the digest of the closure of its span, and `check` fails when the digest computed now differs from it or cannot be computed.**

- (a) The digest hashes an injective, deterministic serialisation of the normalised units of the closure, where each followed body enters as the hash of its cycle of calls.

- (b) It is five Crockford symbols: the low 25 bits of the first four BLAKE3 bytes read big-endian, the least significant five bits first.

- (c) A unit of the closure that cannot be read or lies in a top-level item that does not parse fails `check`, `fix` and `accept`, as does an error that may swallow code after it, in a file the closure reads or the cone of a name denoting nothing. No other parse error fails, and a failing unit is never skipped.

- (d) The closure is read from one snapshot per project of its regular files. A symbolic link, the code of another project and anything outside the tree are never read.

- (e) `fix` pins a bare marker with a span unless it drifted, and such a bare marker fails `check`.

- (f) The serialisation, the normalisation, the closure rules, the grammars, the digest length and the id function are the hashing scheme, versioned by part. A change bumps each part whose pins it may move, one language's rules that language alone; in a project its remint lands alone, recording the new scheme, and in Silcrow's own repository with the change.

How a merge conflict marker line reads where no refusal stopped the run is [fcknw57x1.e](git.md#fcknw57x1).

- (g) A key repeated in a YAML mapping that holds or encloses a span fails `check`, naming both lines, since YAML readers disagree on which one wins.

- (h) The parts of the scheme are `core`, which every pin reads, `md` for law text and Markdown, and one part per language or family of languages that share rules, files with no tested grammar among them. A pin reads `core`, `md` and the parts of its file's language, and a Helm template reads `yaml` and `helm`.

- (i) `fix --remint` and a check that compares across a scheme change name each pin the change reminted, with the bytes and the followed bodies it reads now, since a digest that moves with nothing it reads means the new scheme reads it otherwise.

A remint once shrank YAML pins from the rest of a document to one key in silence: the rewrite is a change of what a law guards, and the person who merges reads it. The previous scheme cannot be run again, so a pin names what it reads now, not what it read before.

One version for the whole scheme made a new grammar, or a fix to the rules of one language, move every pin of every repository, and each move is a remint a person commits and a list of drifts to read. A pin of one language reads no rule of another, so a change in one language moves only its pins.

**§ <a id="kv22y3ap6">kv22y3ap6</a> The closure of a span holds at least these units.**

- (a) ~~The span and its address text: project path, id, letter, carrying sentence, the lines under the head, and at clause grain the clause body.~~

- (b) In Rust, Python, JavaScript, TypeScript, Bash, CSS, KCL and Lua: the code from the outermost function around the span to it, and the headers of classes, `impl`s or traits around it.

  - (ba) Of the arms before the one that holds the span, in a Rust or Python `match` and in a JavaScript or TypeScript `switch` that no loop of (b) holds, (b) reads the patterns and guards alone, and a `switch` case whose last statement is no `break`, `return`, `throw` or `continue` whole.

- (c) With no function around the span, (b) reads from its top-level statement, plus the rest of the outermost loop around it or of a call whose closure holds it.

  - (ca) In JavaScript and TypeScript, a span with no function declaration around it inside a closure passed to a call reads, in place of (c), that call from the name it calls, for the outermost such closure: a callback of a module-level chain reads its own route.

  - (cb) In JavaScript and TypeScript, a span with no function declaration around it inside a closure that an object entry holds, the outermost closure around it, reads in place of (c) that entry from its key to the span, and nothing after the span.

- (d) Each project declaration a name of the span or of a followed body denotes, transitively: a function or constant whole, a class by its header, constructors and non-method statements.

- (e) A constant is a Rust `const` or `static`, a top-level name of a Python, JavaScript or TypeScript file, or a class attribute or `static` field.

- (f) In Python, JavaScript and TypeScript, a constant brings as text every top-level statement of its file that holds its name as a token.

- (g) In the code (b) and (c) read, a call keeps its text, and an uncalled name that denotes no function counts as a span name.

- (h) ~~Of the import and `use` lines of the span's file, the import of each name that spells a name of the span or a segment of its qualifier, as its tokens: a line that imports several names is one import per name.~~

- (i) In Markdown, the destination and title of each reference link and image the span uses, and the text of each footnote it cites.

- (j) In YAML, from its document root down, the key of each mapping entry around the span, the scalar entries of each mapping around it, which name the item it sits in, and the position of each sequence item around it, since where a key sits decides what it configures.

  - (ja) **Retired.**

  - (jb) In a Helm template, a `define` body is its own document.

  - (jc) In TOML and a systemd unit, the header of the table, array table or section around the span, for the reason (j) gives.

- (k) The files a pin reads are those that hold a unit of its closure: the file of its span, the file of each declaration (d) brings, and the note that declares its law.

- (l) ~~The span and its address text: the path of the project that declares the law relative to the pin's own project, none for a law of its own project, then the id, the letter, the carrying sentence, the lines under the head, and at clause grain the clause body, so moving or nesting a project moves no pin.~~

- (m) The span and its address text: the path of the project that declares the law relative to the pin's own project, none for a law of its own project, then the id, the letter, the carrying sentence, the lines under the head, and at clause grain the clause body.

- (n) In Rust, Python, JavaScript and TypeScript, of the import and `use` lines of the span's file, the import of each name that spells a name of the span or a segment of its qualifier, as its tokens: a line that imports several names is one import per name.

A pin reads the imports of Lua, protobuf and WIT as no unit, as the [limits](limits.md) state, so [kv22y3ap6.h](#kv22y3ap6) gave way to [kv22y3ap6.n](#kv22y3ap6), which names the languages whose import lines a pin reads.

A pin hashes the address of its law relative to its own project, so moving or nesting a project drifts no pin, and the hashing scheme moves for it.

Moving or nesting a project drifts no pin it holds on its own laws, while a pin another project holds on them drifts once, since its address text names that project's path, and `accept` re-pins it. The hashing scheme stays.

Go reads a `define` as a template of its own, which Helm renders where it is included, so the YAML and the variables around it in its file are none of its context.

Which declaration a name denotes, and where boundaries, the cone and follow marks cut the closure, are [pyw49tg9j](contract/names.md#pyw49tg9j) and [jncrstyg1](contract/names.md#jncrstyg1).

**§ <a id="m6v1vwnh0">m6v1vwnh0</a> A pin reads exactly its closure.**

## Fail closed

A unit of the closure that cannot be computed leaves the digest undefined, and the pin fails, as [d1bc2zca5.c](#d1bc2zca5) says. Nothing is skipped to make a pin pass.

## The theorem and the stated limits

What these laws prove, what an auditor checks against them, and every stated limit outside them are in [limits.md](limits.md).
