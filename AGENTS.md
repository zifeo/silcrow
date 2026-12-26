# AGENTS, Silcrow

<silcrow test-markers="allow" scheme="26 md=25 rust=27 js=27 python=27 html=25 css=25 hcl=25 helm=28 cedar=25 dockerfile=25 prisma=25 jsonc=25 sql=29 fallback=25">
This repo follows [Silcrow](https://github.com/zifeo/silcrow).
Decisions: the notes the `notes` list matches, `docs/decisions/**/*.md` by default. Before any change, run `silcrow agent` and follow its output.
Engineering principles:
- Locality: keep behavior, data, and decisions close to where they are used, and fix a shared defect once at its source.
- Explicitness: make inputs, outputs, dependencies, and failure modes visible.
- Economy: use the smallest mechanism that completely solves the problem, reusing existing code before adding any, and finish every caller, test, and fixture it touches.
- Stability: preserve observable behavior, including error handling and validation, across refactors unless a law changes it.
- Decisions: state each law as a business decision, in plain and abstract words a person can reason about and steer behavior with, never as a restatement of the code, and leave out any value or detail with no reason behind it.
- Verifiability: prefer deterministic behavior that can be checked directly, leave a test for new non-trivial logic, and name what was skipped or left unchecked.
- Order: make it work, then make it right, then make it fast only when a measured need or a law demands it.
</silcrow>

This is Silcrow's own repo. Interactive sessions here may modify the framework's own laws (in `docs/decisions/`), not just a project's.

For this repository's changelog and release preparation, follow [silcrow-release](.agents/skills/silcrow-release/SKILL.md).

Every Silcrow invocation here is `cargo run -q -- <command>` (e.g. `cargo run -q -- list`). Do not call a `silcrow` binary on PATH. This tree is a development build: writes default to dry-run unless `--write` is passed. A project repo uses the installed `silcrow` binary. The contract is [docs/decisions/dev-mode.md](docs/decisions/dev-mode.md): read it before running a writing verb (`fix`, `accept`, `squash`, `compress`, `install`, `eject`) with `--write`.

## Design talk is not bound by the laws

This tree is the framework itself. When a session is exploring, comparing technologies, or arguing a design, the laws are material to read, not a constraint on the argument. That mode is explore: `cargo run -q -- agent explore`. Do not refuse an idea because a current law would forbid it. Do not steer a brainstorm toward what the graph already allows. A law that would block a better design is a candidate to amend, not a reason to stop.

Laws apply when the session starts changing the product: declaring, citing, striking, or writing code and docs that must carry a marker. At that point the graph is live, as for any project.

A brainstorm that later becomes an implementation is two phases. The first may contradict today's law. The second amends or implements.

Stay in the Cursor sandbox for `cargo` / `clippy` / tests. Do not
request `all` because of sccache. `enableSharedBuildCache` remaps
Cargo dirs. It does not cover the sccache daemon. Seatbelt denies
AF_UNIX / 127.0.0.1, so `.cargo/sccache-wrapper` skips sccache when
`CURSOR_SANDBOX` is set. `all` is not a compile workaround. Do not pin
`CARGO_TARGET_DIR`.

When a command is modified, its output (truncated if necessary) must be returned in the session.

The whole product is [README.md](README.md). Read it first.
