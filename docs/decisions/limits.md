# Theorem and stated limits

The rules of a pin's closure are the laws of [contract.md](contract.md). This note states what they prove, what an auditor checks against them, and what lies outside them.

## The theorem

Let a tree pass `check`, and let any other tree replace it. Suppose a unit of a pin's closure normalises otherwise in the two trees, or the closures differ as sets of normalised units. Then `check` fails on that pin, or on the pin of the boundary or nested span that covers the unit, unless the change is one of the listed erasures or a 25-bit collision occurred, accidental only. Each followed cycle enters the hash of its caller as a 25-bit digest of its own, so a change in a body followed through d cycles collides with a chance of about (d+1) in 2^25. With a comparing `check` and `diff` against the merge target, every pin whose digest moved, every changed law text and every deleted published law is named to the person who merges. So no change to a covered unit reaches the default branch unseen.

The proof needs only an injective, deterministic serialisation, Merkle hashing of cycles, fail closed and the soundness of the equal forms. Semantic coverage is not part of it: what the behaviour of a span depends on is never fully inside its closure, in any language. What the closure reads is a product choice, measured and widened by decision.

## What an auditor checks

- **A1 Closure.** For each rule, the code reads at least the units it states, and narrows only by the closed lists of [pyw49tg9j](contract/names.md#pyw49tg9j) and [jncrstyg1](contract/names.md#jncrstyg1). A mutation of one token in a listed unit drifts the pin.
- **A2 Normalisation.** Two different programs that hash alike are a defect unless an equal form or an erasure of [k6rfj5k37](contract/normalisation.md#k6rfj5k37) covers them. A form left unnormalised is noise, not a defect.
- **A3 Fail closed.** A unit of the closure that cannot be computed and does not fail.
- **A4 Encoding and determinism.** The serialisation is injective, and the digest is the same across operating systems, line endings, path order, index or worktree, and symbolic links.
- **A5 Comparisons.** A digest change, a law text change or a deletion that `diff` or a comparing `check` does not show.

A program whose behaviour changes through something outside the closure is a design proposal, logged for the user to decide by measured frequency. It is not a finding.

## Stated limits

These lie outside the closure, and a change to them moves no pin:

- the code after a span, but the rest of a loop or a call around it that [kv22y3ap6.c](contract.md#kv22y3ap6) reads, a JSX sibling after a child a marker spans included;
- a JSX comment, `{/* */}`, erased as any comment;
- the body of a function that the code before the span calls or names as a value;
- the import lines of a followed body's file;
- the other names of an import line, beside the one a span spells;
- a declaration outside the cone of the name that denotes it, with no `functional` or `follow` mark;
- a name the narrowings leave with more than one candidate, and one inside a longer chain that its qualifier does not name, such as `LIMIT` of `r.LIMIT.get(k)` after `import * as r`, read as text;
- a Rust or TypeScript `enum` and its variants, read as text;
- a method called on a value other than a receiver or a capitalised name, trait dispatch, a method a subclass overrides, a function pointer, a trait object and an implicit call;
- a class named without a call, a base class constructor, and the `render` of a class component;
- a Rust struct, an instance attribute or field, and a type named only;
- an update of a constant inside a function, a class body or another file, or through another name or a spread, and a call in a top-level statement a constant brings, read as text;
- the body a renaming or default import binds, since the call follows the name it binds;
- a module system beyond the relative import of [pyw49tg9j](contract/names.md#pyw49tg9j): re-exports, globs and star imports, `#[path]`, `export`, `__all__`, `cfg`, a module path that is not relative and the segments of a Rust `use` path after its crate choose nothing, so they leave every homonym a candidate, and a file's own declaration of a name a star import also binds is read alone;
- a dependency named like a project module, read as that module;
- a `macro_rules!` body, a name inside a Rust attribute, read as text, a method called on `self` with a turbofish inside the arguments of a macro, `build.rs`, and a constant named only inside a format string;
- data read at run time: `include_str!`, a JSON import, a file a program opens, the environment;
- a path alias other than a plain prefix of [pyw49tg9j.i](contract/names.md#pyw49tg9j): a pattern with `*` inside, several targets, a `tsconfig.json` it `extends`, a config that is not plain JSON, and a bundler's own alias;
- in TypeScript, a name or a closing bracket followed at once by `<`, text a type argument may hold, `>` and a template, read as a tagged template whose type arguments are erased, as ``a<b ? {x} : y > `t` `` is;
- dynamic `import()`, `eval`, `setattr` or `globals()` with a computed name, a decorator at run time, and a name read at run time such as `__name__`;
- in Bash, variables, `source`, aliases and which shell runs the script;
- in Lua, the function or variable a name denotes, a `local function` of the same file included, read as the name's text, `require`, metatables and the environment a script runs in;
- in Markdown, links to other files; in HTML, HCL, Cedar, Prisma, JSONC, protobuf, WIT and SQL, anything around the span, the message, type or interface a protobuf or WIT name refers to and the files it imports included; in TOML and a systemd unit, anything around the span but the header of its table or section, and a later directive or drop-in that overrides a pinned one; in YAML, anything around the span but the keys and item positions above it and the scalar entries of each mapping around it, before or after the span, the nested collections of the mappings around it and the document it sits in included; in a Dockerfile, anything around the span, its parser directives, `ARG` values and base image included, and a later instruction of the stage that overrides the pinned one, `USER root` after a pinned `USER app`, or a later `ENTRYPOINT`, `CMD`, `WORKDIR`, or `ENV` or `ARG` of the same name; in CSS, a `white-space` rule;
- in SQL, a later statement or migration that alters or drops what a pinned one creates, the table a pinned column belongs to, and the case of a keyword or an unquoted name, which moves a pin though most engines ignore it;
- in SQL, a routine with no `BEGIN` and `END` around its body, or that declares before its `BEGIN` as Oracle does, read as ending at its first `;`, statements that no `;` separates, read as one, a backslash before a quote in a MySQL string, and the data lines of a `COPY ... FROM stdin`;
- a YAML alias, read as its text and not as the node its anchor names;
- in KCL, the schema, lambda or constant a name denotes, read as the name's text, and the expressions of a `check:` block after its first, which the grammar reads as statements of the schema around it;
- in a Helm template, the YAML an action renders, read as the action's text, the actions around a span, a variable bound before the span by any action, an `if`, `range` or `with` block, read by its name alone, the YAML around a `define` span or outside the `define` body that holds a span, a `define` or the `end` that closes it that does not open its line, which opens no document of its own, and an action inside a YAML comment, read as a comment;
- a Markdown hard break of two trailing spaces and the space between two inline HTML elements, read as prose whitespace;
- a `.json` file other than the JSONC configs, strict JSON with no comment to hold a marker, and a `.json5` file, which no grammar compatible with this build parses, both read by the fallback;
- with no tested grammar, anything above the marker, a comment opener inside a heredoc or a sigil, read as a comment, and a line opening inside such a literal, read as a marker;
- with no tested grammar, a string nested in an interpolation of a Kotlin, Swift or Scala string, whose `//` reads as a comment, and a backslash before a closing quote in PowerShell, which reads as an escape;
- in Python, a name of a function read through `locals()` or `vars()`;
- a JSX entity such as `&nbsp;` before a line break, and the whitespace inside the value of the old `ENV KEY value` form of a Dockerfile, both read as prose whitespace;
- to a remint of the hashing scheme, an edit nobody accepted that the commit which first wrote the digest holds too, as a squash of both does;
- nested spans reordered among themselves with no code of the outer span between them;
- two bodies whose shapes and callees hash the same, which are one body to a caller.

## Rewrites that still move a pin

A formatter rewrite reads as an equal form wherever the language reads both forms as one program, measured on rustfmt, ruff format, `ruff check --select I --fix`, deno fmt and gofmt at several line widths and styles over the shape cases, the test fixtures and Silcrow's own sources. These rewrites still move a pin, as noise and never as a missed read:

- with no tested grammar, Go among them, a space added or dropped between two tokens, `x:=0` against `x := 0`, and parentheses gofmt drops, since no rule tells two tokens apart from one there;
- the code of a Markdown fence and of a code span, which renders as written: deno fmt formats the code of a fence it knows the language of and trims a space at one end of a code span;
- a closure body inside the arguments of a Rust macro, which rustfmt wraps in braces at a narrow width, since the grammar reads a macro's arguments as tokens;
- a JavaScript or TypeScript block that holds a declaration or more than one statement, whose braces scope its names or group its statements, and `const` against `let`, which decides whether a name may be bound again;
- a YAML comment line right below a key that holds only an anchor, `key: &a`, which deno fmt moves onto the key's line, where a marker no longer opens its line and fails `check`.

A linter autofix, `cargo clippy --fix`, `ruff check --fix` or `eslint --fix`, rewrites code into code Silcrow does not prove equal and moves a pin, which is read and accepted as any drift.
