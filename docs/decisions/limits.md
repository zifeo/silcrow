# Theorem and stated limits

The rules of a pin's closure are the laws of [contract.md](contract.md). This note states what they prove, what an auditor checks against them, and what lies outside them.

## The theorem

Let a tree pass `check`, and let any other tree replace it. Suppose a unit of a pin's closure normalises otherwise in the two trees, or the closures differ as sets of normalised units. Then `check` fails on that pin, or on the pin of the boundary or nested span that covers the unit, unless the change is one of the listed erasures or a 25-bit collision occurred, accidental only. Each followed cycle enters the hash of its caller as a 25-bit digest of its own, so a change in a body followed through d cycles collides with a chance of about (d+1) in 2^25. With a comparing `check` and `diff` against the merge target, every pin whose digest moved, every changed law text and every deleted published law is named to the person who merges. So no change to a covered unit reaches the default branch unseen.

The proof needs only an injective, deterministic serialisation, Merkle hashing of cycles, fail closed and the soundness of the equal forms. Semantic coverage is not part of it: what the behaviour of a span depends on is never fully inside its closure, in any language. What the closure reads is a product choice, measured and widened by decision.

## What an auditor checks

- **A1 Closure.** For each rule, the code reads at least the units it states, and narrows only by the closed lists of [pyw49tg9j](contract.md#pyw49tg9j) and [jncrstyg1](contract.md#jncrstyg1). A mutation of one token in a listed unit drifts the pin.
- **A2 Normalisation.** Two different programs that hash alike are a defect unless an equal form or an erasure of [k6rfj5k37](contract.md#k6rfj5k37) covers them. A form left unnormalised is noise, not a defect.
- **A3 Fail closed.** A unit of the closure that cannot be computed and does not fail.
- **A4 Encoding and determinism.** The serialisation is injective, and the digest is the same across operating systems, line endings, path order, index or worktree, and symbolic links.
- **A5 Comparisons.** A digest change, a law text change or a deletion that `diff` or a comparing `check` does not show.

A program whose behaviour changes through something outside the closure is a design proposal, logged for the user to decide by measured frequency. It is not a finding.

## Stated limits

These lie outside the closure, and a change to them moves no pin:

- the code after a span, but the rest of a loop or a call around it that [kv22y3ap6.c](contract.md#kv22y3ap6) reads;
- the body of a function that the code before the span calls or names as a value;
- the import lines of a followed body's file;
- a declaration outside the cone of the name that denotes it, with no `functional` or `follow` mark;
- a name the narrowings leave with more than one candidate, read as text;
- a Rust or TypeScript `enum` and its variants, read as text;
- a method called on a value other than a receiver or a capitalised name, trait dispatch, a method a subclass overrides, a function pointer, a trait object and an implicit call;
- a class named without a call, a base class constructor, and the `render` of a class component;
- a Rust struct, an instance attribute or field, and a type named only;
- an update of a constant inside a function, a class body or another file, or through another name or a spread, and a call in a top-level statement a constant brings, read as text;
- the body a renaming or default import binds, since the call follows the name it binds;
- a module system: re-exports, globs and star imports, `#[path]`, `export`, `__all__` and `cfg` choose nothing, so they leave every homonym a candidate, and a file's own declaration of a name a star import also binds is read alone;
- a dependency named like a project module, read as that module;
- a `macro_rules!` body, a name inside a Rust attribute, read as text, `build.rs`, and a constant named only inside a format string;
- data read at run time: `include_str!`, a JSON import, a file a program opens, the environment;
- a path alias other than a plain prefix of [pyw49tg9j.i](contract.md#pyw49tg9j): a pattern with `*` inside, several targets, a `tsconfig.json` it `extends`, a config that is not plain JSON, and a bundler's own alias;
- dynamic `import()`, `eval`, `setattr` or `globals()` with a computed name, a decorator at run time, and a name read at run time such as `__name__`;
- in Bash, variables, `source`, aliases and which shell runs the script;
- in Markdown, links to other files; in HTML and HCL, anything around the span; in CSS, a `white-space` rule;
- a Markdown hard break of two trailing spaces and the space between two inline HTML elements, read as prose whitespace;
- with no tested grammar, anything above the marker, a comment opener inside a heredoc or a sigil, read as a comment, and a line opening inside such a literal, read as a marker;
- nested spans reordered among themselves with no code of the outer span between them;
- two bodies whose shapes and callees hash the same, which are one body to a caller.
