#!/usr/bin/env bash
# From the repository root, preview the same notes a stable tag would publish.
set -euo pipefail

fail() {
  echo "release notes: $*" >&2
  exit 1
}

[[ $# -le 1 ]] || fail "usage: bash scripts/release-notes.sh [vX.Y.Z]"
version=$(cargo metadata --locked --no-deps --format-version 1 |
  jq -er '.packages[] | select(.name == "silcrow") | .version')
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "expected a stable version, got $version"
[[ $# == 0 || $1 == "v$version" ]] || fail "tag $1 does not match Cargo.toml (v$version)"

# Looking up the version alone would also accept an old entry after a missed bump.
title=$(parse-changelog --title CHANGELOG.md)
[[ $title == "[$version] - "* && ${title#* - } =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] ||
  fail "expected [$version] - YYYY-MM-DD as the latest entry, got $title"

notes=$(parse-changelog CHANGELOG.md "$version")
awk '
  /^#/ { upgrade = ($0 == "### Upgrade"); next }
  upgrade && /[^[:space:]]/ && !/^\[.*\]:/ { found = 1 }
  END { exit !found }
' <<< "$notes" || fail "add upgrade instructions under ### Upgrade for $version"
printf '%s\n' "$notes"
