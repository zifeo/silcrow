# Names and cuts

A pin follows the names of its closure into the declarations they denote, as [kv22y3ap6.d](../contract.md#kv22y3ap6) says. Which declaration a name denotes is read from syntax alone, by a closed list of narrowings, and boundaries, the cone and follow marks cut what the closure reads. A name the list leaves with more than one candidate denotes none and keeps its text, a stated limit of [limits.md](../limits.md).

**§ <a id="pyw49tg9j">pyw49tg9j</a> A name denotes a declaration of its name in its language, JavaScript and TypeScript as one, and on its side of test code, only when this closed list leaves one.**

- (a) A local of a function around the name, and a method called on one, stay within the span that reads them and denote no declaration. A Bash function name reads as its function.

- (b) A bare name its own file declares at top level denotes that declaration, unless an import line of the file spells it from the project.

  - (ba) Outside Bash, a bare name that a function around it declares in its body denotes that declaration, the one of the innermost such function, before any other declaration of the name.

- (c) A receiver (`self`, `this`, `cls`, `Self`) narrows to members of the class or `impl` around it, a capitalised qualifier to its type's members, other names to non-members.

- (d) A lowercase qualifier, and a capitalised one (c) leaves empty, narrow to the files their last segment names, as a stem or package directory.

- (e) A narrowing to members or to files applies only when it leaves at least one declaration.

- (f) Rust declarations under a `cfg` other than `test` count as one.

- (g) A Rust type position, a function or class in a refutable pattern, a class read without a call, and a read through a receiver (c) leaves empty keep their text in the digest and denote no declaration.

- (h) A name outside the project by its text keeps its text in the digest and denotes no declaration: a path from `std`, `core`, `alloc` or an undeclared crate, a capitalised qualifier naming no declaration, or a name imported only from those or from no project file.

- (i) A JavaScript or TypeScript import whose specifier opens with a prefix that the nearest `tsconfig.json` `compilerOptions.paths` or `deno.json` `imports` maps, a plain prefix to one relative path, imports from the project path it maps to.

- (j) A Rust path whose head, or the `use` path that binds its head, starts at `crate` or at a crate a `Cargo.toml` of the project names narrows to the files of that crate, those whose nearest `Cargo.toml` is its own.

- (k) A bare JavaScript, TypeScript or Python name that a relative import binds under its own name narrows to the file the import names from the directory of its own file, with or without its extension, or to the package file, `index.*` or `__init__.py`, of the directory it names, unless that file re-exports or imports a module with a star.

- (l) A receiver narrows to the members the class or `impl` around it declares, else to those a class or `impl` of the same name declares in the same file, else, in Rust alone, anywhere in the project. In a Rust trait `impl` it takes every member of the type instead, since one the type declares itself hides the trait's.

- (m) A name inside a longer chain, `LIMIT` of `rates.LIMIT.get(k)`, denotes a declaration only when its qualifier narrows to it, since a chain mostly reads the members of a value.

A Python method handed its nested `def step` to the event loop, and `step` called the method that does the work. Another file of the project declared a top-level `step`, so the name had two declarations, denoted none, and an edit of that work drifted nothing. Python, JavaScript and Rust bind a nested function in the scope of the function around it, which a name inside that function reaches before any other. Bash defines a nested function for the whole program once its outer one runs, so there the other clauses decide.

A route's helper imported from `./proposals.ts` went unread while the client declared a function of the same name. The relative import is the module system's own answer, and reading it costs one path.

A Rust type spreads its members over several `impl` blocks and files, which a class of Python, JavaScript or TypeScript does not, so only a Rust receiver reads the members of its type across the project.

**§ <a id="jncrstyg1">jncrstyg1</a> Boundaries, the cone and follow marks cut the closure.**

- (a) A function whose own marker spans it whole, other than by a `§ end` stretch, is a boundary: callers do not read it, since its own pin guards it.

- (b) When the pin of a boundary drifts, `check` warns with, and `diff` shows, the laws whose spans reach it without reading it.

  - (ba) `check` gives that warning for a drift an edit caused, and names a drift whose only cause is a moved part of the hashing scheme by the steps of the scheme change alone.

- (c) `silcrow:technical` on a declaration: no caller reads it. `silcrow:functional`: every caller reads it, past the cone too. `silcrow:skip` on a call: it denotes nothing. `silcrow:follow`: it reads past a boundary and the cone.

- (d) Precedence: outside the tree, skip, technical, follow, functional, boundary, cone. A `silcrow:follow` method call that denotes nothing denotes the one method of its name, other than one around the call, that the language and test side of [pyw49tg9j](#pyw49tg9j) leave, and with none or several it denotes nothing.

- (e) A mark is a comment on the line above its declaration, past doc comments, attributes and decorators, or above a call line, where it marks each outermost call. One that names no mark or attaches to nothing fails `check`.

- (f) A call that denotes nothing, that a cut stops, or that stays inside its own cycle keeps its name text in the stream.

- (g) The cone: a name reaches a declaration only in the directory of the name's file or below it.

- (h) A `silcrow:follow` call that denotes nothing, a library call or a call on a value, passes the mark to the outermost calls and names it holds, down to those that denote a declaration. A mark that reaches none fails `check`.

A scheme change drifts every pin that reads a part that moved, boundaries included, while no code their callers reach moved: telling each caller's law to re-read sent a reader after nothing.
