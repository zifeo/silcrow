---
name: silcrow-release
description: Prepare a Silcrow release PR, choose a version, or draft or preview changelog entries in zifeo/silcrow. Use for maintaining this repository's releases.
---

# Prepare a Silcrow release

Follow the repository's `AGENTS.md`. This skill belongs to maintainers of this repository. `silcrow install` leaves it out of user projects.

## Find what changed

Use the previous stable tag on this branch. Fetch missing tags and history if needed. To reconstruct an older release, compare its two tags.

```sh
base=$(git describe --first-parent --tags --abbrev=0 --match 'v[0-9]*' --exclude '*-*' --exclude '*+*')
git log --first-parent --format='%h %s%n%b' "$base"..HEAD
cargo run -q -- diff --md "$base"
git diff "$base" -- src/scheme.rs src/harness.rs src/plane.rs src/hook.rs
```

Read the changed decisions and the changes under no law. Verify each user-visible outcome against the implementation or a regression test. Group related fixes by what the user experienced. A pin update alone says nothing about a behaviour change.

## Write the upgrade first

Keep `CHANGELOG.md` as the source for GitHub notes. For a draft, edit only `[Unreleased]` and leave the version alone. Entries can be assembled at release time.

Start each new release with `### Upgrade`. Give the installed CLI command `silcrow upgrade --version X.Y.Z` so the instructions still target that release later. State whether this alone suffices from the preceding stable release.

Check the actual installed block and hook templates before advising `silcrow install`. Compare the core and language scheme versions. If a remint is needed, name the affected projects or languages, explain `silcrow fix --remint` (`--all` for a monorepo), the separate migration commit and the review of remaining drifts.

Use short, past-tense bullets under the relevant Added, Changed, Fixed or Removed headings. Link the dated heading to the GitHub comparison with the previous stable tag. Keep the link definition in that section so it survives extraction.

## Prepare a version when requested

- Patch for compatible fixes and refinements that require no project migration.
- Minor for a new capability, a change of hashing scheme or a required project migration.
- Major for a break in the decision model or project format.

Promote the reviewed entries to `## [X.Y.Z] - YYYY-MM-DD` using the intended UTC publication date. Leave an empty `## [Unreleased]` above it. Run `cargo set-version X.Y.Z` from cargo-edit. Check `Cargo.toml`, `Cargo.lock` and the pinned installer, Action and container examples in `README.md`. Keep historical examples intact.

With jq and parse-changelog 0.6.16 available, preview the exact GitHub body with `bash scripts/release-notes.sh vX.Y.Z`. Run `bash tests/release_notes_test.sh`, `cargo test --locked` and the repository checks. For historical notes, use `parse-changelog CHANGELOG.md X.Y.Z` directly.

Preparation ends with the requested draft or PR. Publish only on an explicit release request. A stable tag on the verified merge commit starts publication. Existing GitHub notes stay unchanged on a rerun.
