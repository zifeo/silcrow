# tree-sitter-sql

A grammar of the structure SQL dialects share, written for Silcrow and published under its license: statements up to their `;`, parenthesised lists and their members, strings, comments and routine bodies. It names no clause and no type, so a construct one vendor adds parses as tokens.

A pin needs where a statement starts and ends, not what it means. The published grammars read the clauses of a dialect and fail the file on one they lack: over 69 files of PostgreSQL and SQLite, `tree-sitter-sequel` 0.3.13 parsed 41 and `tree-sitter-sql-polyglot` 0.1.1 parsed 36. `tree-sitter-postgres` 19.0.0 parsed 68, reads PostgreSQL alone and adds 15 MB to the binary. This one parses the 69.

`src/scanner.c` is written by hand. `src/parser.c` and `src/tree_sitter/*.h` are generated from `grammar.js` with `tree-sitter generate` of tree-sitter-cli 0.27.2. `build.rs` compiles both C files.
