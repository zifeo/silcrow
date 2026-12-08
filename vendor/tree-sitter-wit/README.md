# tree-sitter-wit

The WIT grammar of [bytecodealliance/tree-sitter-wit](https://github.com/bytecodealliance/tree-sitter-wit), vendored at tag `v1.4.0`, commit `da195e4e3a670187abdddee948a115dbe30ebc21`: `grammar.js`, and `src/parser.c`, `src/scanner.c` and `src/tree_sitter/*.h` as upstream generated them, unpatched. The grammar is published under the Apache License 2.0 with the LLVM exception in `LICENSE`. `build.rs` compiles both C files, since the parser calls the external scanner.

The crate `tree-sitter-wit` on crates.io is another, older grammar that links `tree-sitter` itself, so this one is vendored rather than taken as a dependency.
