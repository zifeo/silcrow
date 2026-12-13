#!/usr/bin/env bash
# Exercise the same Cargo metadata and changelog parser used at publication.
set -euo pipefail

script="$(cd "$(dirname "$0")/.." && pwd)/scripts/release-notes.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
mkdir src
touch src/lib.rs
cat > Cargo.toml <<'EOF'
[package]
name = "silcrow"
version = "1.2.3"
edition = "2021"
EOF

cat > expected <<'EOF'
### Upgrade

Run `silcrow upgrade`.

### Fixed

- A fix.

[1.2.3]: https://github.com/zifeo/silcrow/compare/v1.2.2...v1.2.3
EOF

{
  printf '%s\n' '## [Unreleased]' 'Future change.' '## [1.2.3] - 2026-01-02'
  cat expected
  printf '%s\n' '## [1.2.2] - 2026-01-01' 'Older notes.'
} > CHANGELOG.md

bash "$script" > preview
bash "$script" v1.2.3 > tagged
diff -u expected preview
diff -u preview tagged

refuses() {
  if bash "$script" "$@" > notes 2> error || [[ -s notes || ! -s error ]]; then
    echo "expected rejection with a diagnostic and no release notes for $*" >&2
    exit 1
  fi
}

refuses v1.2.2
refuses v1.2.3-beta.1
cp CHANGELOG.md original
sed 's/1\.2\.3/1.2.4/g' original > CHANGELOG.md
refuses
sed '/^## \[1\.2\.3\]/i\
## [1.2.4] - 2026-01-03
' original > CHANGELOG.md
refuses
sed '/^Run /d' original > CHANGELOG.md
refuses
sed '/^### Upgrade/d' original > CHANGELOG.md
refuses
echo "Release note checks passed."
