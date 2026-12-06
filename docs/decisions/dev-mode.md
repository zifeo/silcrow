# Dev mode

Silcrow is developed with its own CLI, run from source on its own tree. A slip with a writing verb there rewrites the laws the session is reasoning about. So a development build simulates every write unless the write is asked for, and shows exactly what it would have written. A release build in a project behaves as a person expects a tool to behave, and writes.

## Default mode

**§ <a id="j3m715h92">j3m715h92</a> In a development build, a command that would write only simulates the write unless `--write` asks for it.**

- (a) A development build is one compiled with `debug_assertions` on. A release build is any other.

- (b) `--dry-run` and `--write` are accepted in every build and exclude each other: passing both is an error.

- (c) The default is `--dry-run` in a development build and `--write` in a release build.

- (d) A development build announces the effective mode on stderr before a command that writes acts.

- (e) ~~`--dry-run` and `--write` are flags of the verbs that write a tree, `fix`, `accept`, `squash`, `install` and `eject`, and of no other verb.~~

- (f) A git hook writes in every build.

- (g) `--dry-run` and `--write` are flags of the verbs that write a tree, `fix`, `accept`, `squash`, `compress`, `install` and `eject`, and of no other verb.

Asked by the owner on 2026-09-02: a development build dry runs by default, and a flag flips it.

## What a dry run shows

A dry run is only useful when a person can judge the write from it. A count or a list of paths hides the one line that matters, and digests shown from a plan rather than from the write mislead the reader who approves them.

**§ <a id="z50y8eyxx">z50y8eyxx</a> A dry run prints the exact text it would write and leaves the tree byte-identical.**

- (a) The output is a diff against the current content of each file it would touch, each changed run of lines with up to three unchanged lines around it. A file it would create is shown against an empty original, and a file it would delete against an empty result.

- (b) Every write it would make shows its content, whatever count, summary or list of paths stands beside it.

- (c) A dry run leaves `.git` as it was: its index, its commits and its refs.

- (d) A dry run exits zero when the plan is valid, and it does not attempt the write.

- (e) A dry run of a write whose steps each read what the step before wrote, a re-pin after a remint or after a removal, shows the text the last step leaves, so the digests it shows are the ones `--write` writes.

- (f) A line added or removed shows alone, and the lines around it read as unchanged.

- (g) A dry run of `accept` names each pin it would re-pin as `would REPIN`, and ends on one line that says nothing was written and names `--write`.

- (h) Each write step a dry run of `fix`, `accept`, `squash`, `compress`, `install` or `eject` names reads as one it would take, `would REPIN`, `would UNMARK`, `would MINT`, `would WRITE`, `would EJECT` and every other, after the project it names, and the same step under `--write` reads without `would`.

Asked by the owner on 2026-09-02: simulate a write without breaking the repository's own documentation.

## Repairing the harness

The probe reports a hook or an `AGENTS.md` block that differs from this binary, or a skill file an older release wrote, and never writes it ([xhnqr18y4](git.md#xhnqr18y4)). Only `silcrow install` writes the block and the hooks and deletes such a skill file, and it obeys the effective mode like every writing verb.

## Silcrow's own repository

A `silcrow` on the PATH is a release, older than the tree being changed, so in this repository it would answer with stale rules and a stale hashing scheme. No repository holds a skill file ([ptdmqhab4](harness.md#ptdmqhab4)), so only what the binary prints and the hook scripts differ.

**§ <a id="vz45j4qce">vz45j4qce</a> In the Silcrow repository, the skill text and the hook scripts run Silcrow as `cargo run -q --`, never as a `silcrow` on the PATH.**

- (a) The Silcrow repository is a workspace whose root `Cargo.toml` names the package `silcrow`.

Asked by the owner on 2026-09-01 and 2026-09-20: in this repository Silcrow runs through `cargo run`, never an installed binary.
