# Silcrow changelog

Run `silcrow upgrade` for the latest release. Each **Upgrade** section targets the version named in its heading, starting from the preceding stable release. If you skip versions, read the intervening changes and run `silcrow check` in your project for the migration steps that apply. See [installation](README.md#what-it-installs) for a new project.

## [Unreleased]

## [0.5.3] - 2026-12-29

### Upgrade

Run `silcrow upgrade --version 0.5.3`, then `silcrow fix --remint` (add `--all` in a monorepo), and commit that change alone. The scheme moved for Lua alone: only a pin in a `.lua` file that holds Luau got a new digest, and the pins of a plain Lua file stayed. Upgrade every machine and CI before you write the new `sealed` attribute, since 0.5.2 refuses a block that holds it.

### Added

- The `sealed` attribute of the `AGENTS.md` block listed the records Silcrow must never rewrite, such as the pages of finished runs: `sealed="runs/**"`. No verb wrote or read them, so an id they cite stayed when `accept` reminted its law. Such a record had been rewritten as any Markdown. `check` failed on a list that matches `AGENTS.md` or a decision note.

### Fixed

- A `.lua` file that holds Luau, such as `local x: string` or `type T = { a: string }`, was read as a `.luau` file. Its pins had failed `check` as a file that does not parse. A plain Lua file kept its grammar, and a file broken in both languages still failed.

[0.5.3]: https://github.com/zifeo/silcrow/compare/v0.5.2...v0.5.3

## [0.5.2] - 2026-12-28

### Upgrade

Run `silcrow upgrade --version 0.5.2`, then `silcrow fix --remint` (add `--all` in a monorepo). Commit the migration separately. The scheme moved for SQL alone: only pins in `.sql` files needed new digests. A marker with no `§ end` in a `.sql` file read to the end of the file and now reads its statement, so read each law the remint names.

### Added

- SQL gained a tested grammar, for every dialect: a marker reads the statement below it, a function, procedure or trigger through the end of its body included, and a `§ one` marker reads one column or constraint. An edit of another table no longer moves the pin, and `check` no longer warns about `.sql` files.
- `SILCROW_TIMINGS=1` printed the time of each phase and of git on stderr, with no path and no id, so a slow run can be reported.

### Changed

- In a monorepo, a commit, a merge and a rebase checked only the projects they touched, and those that cite a project whose Markdown they changed. The hooks had copied the whole repository and checked every project each time. `pre-push` and `check --all` in CI still read them all. On a synthetic repository of 25 projects and 2,000 commits, a commit outside every project went from 8.4 seconds to 0.1, one that changed 100 pins from 3.8 to 2.1, and the check after a rebase from 8.4 to 1.1.
- Every command started faster in a large repository: it searched the whole tree for conflict markers and read every directory for a project before it did its work.
- A new or reminted law in a monorepo no longer cost a pattern per law and per line of every other project.
- `fix --remint` read the history of a large project faster: it moved one copy from commit to commit, where it had written the whole project again for each.
- `silcrow agent check` told an agent to run `check` once, before it hands a change on.

[0.5.2]: https://github.com/zifeo/silcrow/compare/v0.5.1...v0.5.2

## [0.5.1] - 2026-12-26

### Upgrade

Run `silcrow upgrade --version 0.5.1`. That alone suffices from 0.5.0: no remint and no reinstall was needed, and the agent reads the new instructions from the binary at its next session.

### Changed

- `diff` answered at least five times faster on a large monorepo, with the same output: it named the errors of every project in one parallel pass, and asked git each question once per run. On an adopted monorepo, the diff of one law went from 172 seconds to between 23 and 35.
- `silcrow agent` told an agent to speak first when a request breaks a law it does not mention: name the law and its reason, then offer to change it, make an exception or keep it. A request that names the law, or speaks of it as a decision to change, was carried out without asking again. Before, a clear request was enough for the agent to rewrite the law on its own.
- `silcrow agent explore` served any project whose session turns to design, where the laws are mentioned and hold nothing up. It had described itself as the mode of Silcrow's own repository.

[0.5.1]: https://github.com/zifeo/silcrow/compare/v0.5.0...v0.5.1

## [0.5.0] - 2026-12-24

### Upgrade

Run `silcrow upgrade --version 0.5.0`, then `silcrow fix --remint` (add `--all` in a monorepo). Commit the migration separately. The scheme moved for Rust, JavaScript, TypeScript, Python, Bash and Helm: only pins in those languages needed new digests. Read and accept each drift the remint named. No reinstall was needed.

Run `silcrow check` next. A strike that opened after the start of its text, or that left out a cell of a table row, now failed as a form error, while a reason written after the tildes stayed valid. A marker inside a string of a file with no tested grammar, which pinned nothing before, failed too.

### Added

- A law of conservation bound every command that writes: a pin that held still held, a pin that had drifted stayed drifted, and only `accept` approved a drift.
- The theory named four statements, reading, conservation, completeness and context, that an audit can check.

### Changed

- `fix --remint` settled each pin that read what it had read at the first commit that wrote its digest. It had asked a person to accept any pin whose file had changed at all since then.
- `check` failed a strike that opened after the start of its text, and asked for a successor.
- `silcrow agent author` asked for the reason of each law, what it protects or costs, in words any reader of the repository may read. Who asked, when and the words of a session stayed out of the notes, and `silcrow agent review` reported them. A note copied to a public repository had carried them along.

### Fixed

- A renamed module setting, exported constant, exported route handler, class or class field drifted the pins that read it. The digest had numbered some of those names as local ones, or dropped them as types.
- A pin followed a method called on `self` to the class around the call when another class had the same name, and followed constants built from other constants, calls on `self` inside a Rust macro, and swapped members of a call cycle.
- Bash expansions kept their whitespace and operators, and a Helm entry held the template actions below it. A field or a method inside a Rust macro, and an HTML tag in JSX, were no longer read as a local of the same name.
- `list --path` and reviews printed exactly the lines a pin read.
- `fix`, `accept`, `squash`, `compress` and `eject` no longer approved an unread edit beside the marker they rewrote, and no longer made a pin drift by their own writes. Struck text kept its wording, CRLF files kept their line endings, and strings and inline code that looked like pointers stayed as written.
- Reviews and hooks read files marked `-diff`, names that git prints between quotes, and a project moved in the same commit as its settings. A git configuration no longer changed what a review printed.
- A review numbered a changed line as the file holds it when that line stood right below a marker `accept` had re-pinned. `diff` and `log` read a file whose name holds a backslash, as systemd escapes one.
- A file whose name on disk differed from its name in git only by case or accents was read under the name in git. It had left every report in silence. A decision note that was not UTF-8 failed with its path.
- A nested project moved to the root of its repository kept its laws.

[0.5.0]: https://github.com/zifeo/silcrow/compare/v0.4.4...v0.5.0

## [0.4.4] - 2026-12-13

### Upgrade

Run `silcrow upgrade --version 0.4.4`. No reinstall or remint was needed.

### Fixed

- Silcrow found pins at their original paths when a project moved. After an amend or rebase, it checked the exact decision notes that changed, including paths containing newlines.
- Reviews preserved significant whitespace, decorators and the correct pin when two projects used the same law id.

### Changed

- Reviews distinguished updated, moved and removed pins. When a pin started following an existing function, the review folded its body only if both revisions identified the same unchanged source. The JSON status values stayed compatible.
- The agent guidance asked agents to trace a rule to its source and compare a new path with an existing one before changing behaviour.

[0.4.4]: https://github.com/zifeo/silcrow/compare/v0.4.3...v0.4.4

## [0.4.3] - 2026-12-11

### Upgrade

Run `silcrow upgrade --version 0.4.3`. No reinstall or remint was needed.

### Fixed

- A branch could merge a clause added on the default branch after the fork. The hooks had mistaken that new clause for the reuse of a retired letter.

[0.4.3]: https://github.com/zifeo/silcrow/compare/v0.4.2...v0.4.3

## [0.4.2] - 2026-12-09

### Upgrade

Run `silcrow upgrade --version 0.4.2`. No reinstall or remint was needed.

### Fixed

- Adding, moving or removing a nested pin could make the outer pin drift even when its code stayed the same. `fix` and the pre-commit hook re-pinned the outer span when that was the only change. Reviews showed which lines the nested pin covered.

[0.4.2]: https://github.com/zifeo/silcrow/compare/v0.4.1...v0.4.2

## [0.4.1] - 2026-12-08

### Upgrade

Run `silcrow upgrade --version 0.4.1`, then `silcrow fix --remint` (add `--all` in a monorepo). Commit the migration separately. The scheme gained Lua, Protobuf and WIT at 26. Only pins in those languages needed new digests.

### Added

- Silcrow gained tested grammars for Lua, Protobuf and WIT. A project could also set `drafts="error"` to block a merge with outstanding drafts.

### Changed

- `eject` removed struck laws and closed gaps in clause lettering. Commands printed for another project worked from any directory in the repository with `-C :/<path>`.

[0.4.1]: https://github.com/zifeo/silcrow/compare/v0.4.0...v0.4.1

## [0.4.0] - 2026-12-06

### Upgrade

Run `silcrow upgrade --version 0.4.0`, then `silcrow install` to refresh the project block. In 0.4.0, installation also removed the old Silcrow skill. Run `silcrow fix --remint` (add `--all` in a monorepo) and commit the migration separately. The core scheme moved from 25 to 26. Review each remaining drift.

### Changed

- Agents discovered Silcrow through `AGENTS.md` alone. The binary supplied the protocol through `silcrow agent`.
- `squash` kept decisions the default branch had held active. `compress` let a person shorten the record of a published strike.
- `check --json` reported the cause of each drift. The pre-push hook checked each pushed commit in isolation.

[0.4.0]: https://github.com/zifeo/silcrow/compare/v0.2.3...v0.4.0

## [0.2.3] - 2026-12-02

### Upgrade

Run `silcrow upgrade --version 0.2.3`, then `silcrow install` to retire the commit-msg hook and `silcrow fix --remint` to record the scheme in each project's `AGENTS.md`. The Helm scheme moved from 26 to 27.

### Changed

- The hashing scheme moved from commit trailers into the project tree, so squashing or rebasing a branch preserved it.
- Helm pins stopped following earlier template actions solely because they used the same variable. Reviews showed the code that entered or left a pin's scope when a marker moved.

[0.2.3]: https://github.com/zifeo/silcrow/compare/v0.2.2...v0.2.3

## [0.2.2] - 2026-12-02

### Upgrade

Run `silcrow upgrade --version 0.2.2`, then `silcrow fix --remint` (add `--all` in a monorepo). Commit the migration separately. The Helm, TOML, INI and KCL schemes moved to 26.

### Added

- Silcrow gained grammars for TOML, systemd units and KCL. It also recognised Helm `.tpl` files under `templates` and gave each named template its own scope.

### Changed

- `fix --remint` explained why it left an individual pin for review.

[0.2.2]: https://github.com/zifeo/silcrow/compare/v0.2.1...v0.2.2

## [0.2.1] - 2026-12-01

### Upgrade

Run `silcrow upgrade --version 0.2.1`, then `silcrow fix --remint` (add `--all` in a monorepo). Commit the migration separately. The scheme began tracking changes by language. Rust, JavaScript and TypeScript, Python and YAML moved to 26.

### Changed

- Pins followed names imported from relative paths in JavaScript, TypeScript and Python. A marker at the top of a YAML document covered the entire document.
- `check --review-out` wrote a review packet for any forge. When a hook manager was already installed, `install` printed the integration commands.

[0.2.1]: https://github.com/zifeo/silcrow/compare/v0.2.0...v0.2.1

## [0.2.0] - 2026-12-01

### Upgrade

Run `silcrow upgrade --version 0.2.0` and `silcrow fix --remint` for hashing scheme 25. Run `silcrow install` again to add the pre-push and pre-merge-commit hooks. Scripts reading JSON from a pipe needed an explicit `--json`.

### Added

- `accept` took multiple addresses in one operation. Reviews grouped pins that drifted for the same reason.
- Silcrow cached per-file analysis between runs and gained tested grammars for YAML, Helm, Cedar, Dockerfile, Prisma and JSONC.

[0.2.0]: https://github.com/zifeo/silcrow/compare/v0.1.0...v0.2.0

## [0.1.0] - 2026-11-30

### Added

- The first public release linked decisions in Markdown to the code that carried them. `silcrow check` detected drift, `silcrow diff` grouped changes by law and `silcrow accept` recorded reviewed changes.

[0.1.0]: https://github.com/zifeo/silcrow/releases/tag/v0.1.0
