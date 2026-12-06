# tree-sitter-kcl

The KCL grammar of [kcl-lang/tree-sitter-kcl](https://github.com/kcl-lang/tree-sitter-kcl), vendored at commit `9d104d10d98fe8be2c7a04e8bd91008d59641cdf`: `grammar.js`, and `src/parser.c`, `src/scanner.c` and `src/tree_sitter/*.h` as generated from it. The grammar is published under the Apache License 2.0 in `LICENSE`. `build.rs` compiles both C files, since the parser calls the external scanner.

One patch to `grammar.js`: the `decorators` rule also takes a schema attribute, as `@info(...)` above `name: str` or `name?: str = ""` declares it. `src/parser.c` is regenerated from it with `tree-sitter generate` of tree-sitter-cli 0.27.2, the version upstream pins, which regenerates the unpatched grammar byte for byte. The other files are as upstream generated them.
