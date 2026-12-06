# Model of the block

The block of `AGENTS.md` holds a project's policy and the scheme its pins were written in, so every verb reads it and only `install`, `fix --remint` and `eject` write it. The models of a law and of its pointers are in [model.md](../model.md).

## The block of `AGENTS.md`

The block is the one place a project writes its policy, and its fate follows from a request of the owner, not from a premise. The source is `harness::install_block_and_hooks`, `plane::install`, `published::block_changes`, `harness::project_drift`, `resolve::record_scheme`, `policy::explicit_at` and `eject::plan_agents`.

**§ <a id="qmvyyezgg">qmvyyezgg</a> The `AGENTS.md` block of a project is absent, current or differing from this binary, and each step below moves it and keeps what its row names.**

| row | from | step | when | to | what stays |
|---|---|---|---|---|---|
| (a) | absent | `install` | | current, writing each attribute not at its default, `default-branch` from `origin/HEAD` or the current branch when that is not `main`, then `scheme` | the rest of `AGENTS.md` |
| (b) | current or differing | `install` | every attribute is known and readable | current | each attribute the block writes, at its value, and its scheme |
| (c) | any state | `install` or `check` | an attribute is unknown or a value unreadable | unchanged, and both fail and name it | |
| (d) | current | a writer writes an attribute at its default, or drops it | | current, under the same policy, and no comparison names it | |
| (e) | current | a writer changes an attribute | | current, and a comparing `check` names it | the previous `default-branch`, until the branch it leaves holds the change |
| (f) | current | a binary that writes other block text runs | | differing: `check` fails, warns under `CI`, and every other verb reports it on stderr | |
| (g) | recording another scheme | `fix --remint` | each pin holds under this binary's scheme or is named for `accept` | recording this binary's scheme | |
| (h) | recording no scheme | `check`, or a verb that writes pins | | `check` fails, and `fix` without `--remint`, `accept` and `compress` refuse, each naming `fix --remint` | |
| (i) | any state | `eject` | | absent, and a file left with only whitespace is deleted | the rest of `AGENTS.md` |

Asked by the owner on 2026-12-03: attributes that read at their defaults when omitted ([mx2v8eyd9](../harness.md#mx2v8eyd9)).
