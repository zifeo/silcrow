# Silcrow changelog

Run `silcrow upgrade` for the latest release. Each **Upgrade** section targets the version named in its heading, starting from the preceding stable release. If you skip versions, read the intervening changes and run `silcrow check` in your project for the migration steps that apply. See [installation](README.md#what-it-installs) for a new project.

## [Unreleased]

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
