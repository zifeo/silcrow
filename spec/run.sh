#!/usr/bin/env bash
# The checks of silcrow.qnt, on a developer's machine (quint and its JVM from this folder's
# mise.toml). Usage: run.sh check | strawmen | verify | traces | full | verified
#   check     typecheck, the named scenarios, simulation with every invariant, each witness reached,
#             and the known findings still violated
#   strawmen  each rule dropped must reach harm (inv_harm)
#   verify    TLC over every state of silcrowSmall
#   traces    regenerate traces/ for the replayer (../tests/replay.rs): the scenarios and random runs
#   full      all of the above, then verified.sha256: the digest of the spec, this script and the
#             traces they passed on
#   verified  CI's check, without quint: verified.sha256 matches the files
set -euo pipefail
cd "$(dirname "$0")"
# Every quint call goes through quint.sh, so no evaluator outlives a killed run, within its budget.
quint() { ./quint.sh "$@"; }
INV="inv_squashKeepsLive inv_noDangling inv_aliasResolves inv_mergeFlagged inv_noStray inv_removedClean inv_letterFresh"
WITNESSES="wit_squashRefused wit_tombstoneBody wit_bornDeleted wit_keptForCompound wit_alias
  wit_collision wit_aliasChain wit_remintMerged wit_squashOnMain wit_removed wit_unmarked wit_frozen"
STRAWMEN="silcrowNoBlock silcrowNoDangling silcrowNoAlias silcrowNoJoin silcrowNoBurn"
# What the tool does today and the model shows wrong, kept out of inv_all: each must still be
# violated, so a fix shows up here first.
FINDINGS=""
SAMPLES=20000
# Random runs replayed against the real tool, with the scenarios: together they cover every step
# kind with every answer (../tests/replay.rs, COVERAGE).
SEEDS="1 2 3 4 5 6 7 8"

# A witness or a strawman must report a violation: a crash of quint is a failure too.
expect_violation() {
  local out
  if out=$("$@" 2>&1); then echo "FAIL, no violation: $*"; exit 1; fi
  if ! grep -q '\[violation\]' <<< "$out"; then echo "FAIL, quint failed without a violation: $*"; tail -5 <<< "$out"; exit 1; fi
  echo "ok, violation as expected: $*"
}

check() {
  quint typecheck silcrow.qnt
  quint typecheck silcrowTests.qnt
  quint typecheck silcrowCheck.qnt
  quint typecheck silcrowSmall.qnt
  quint test silcrowTests.qnt
  # shellcheck disable=SC2086
  quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=$SAMPLES --max-steps=40 --invariants $INV
  for w in $WITNESSES $FINDINGS; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=$SAMPLES --max-steps=40 --invariant "$w"
  done
}

strawmen() {
  for m in $STRAWMEN; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main="$m" --max-samples=200000 --max-steps=40 --invariant inv_harm
  done
}

verify() {
  quint verify silcrowSmall.qnt --main=silcrowSmall --backend=tlc --invariant=inv_all
}

traces() {
  mkdir -p traces && rm -f traces/*.itf.json
  quint test silcrowTests.qnt --out-itf='traces/{test}.itf.json' > /dev/null
  for s in $SEEDS; do
    quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=1 --max-steps=30 --seed="$s" \
      --out-itf="traces/random-$s.itf.json" > /dev/null
  done
  find traces -name '*.itf.json' | wc -l
}

# The sha256 of every file the checks read or wrote, in byte order of their names.
digest() {
  local sum=(shasum -a 256)
  if command -v sha256sum > /dev/null; then sum=(sha256sum); fi
  # shellcheck disable=SC2046
  "${sum[@]}" run.sh quint.sh mise.toml $(LC_ALL=C ls ./*.qnt traces/*.itf.json)
}

verified() {
  if [ -f verified.sha256 ] && [ "$(digest)" = "$(cat verified.sha256)" ]; then
    echo "ok, verified.sha256 matches the spec and its traces"
    return 0
  fi
  echo "FAIL: verified.sha256 does not match the spec or its traces: run spec/run.sh full and commit what it writes"
  return 1
}

full() {
  traces
  local before
  before=$(digest)
  check
  strawmen
  verify
  if [ "$(digest)" != "$before" ]; then
    echo "FAIL: the spec changed during the run: run it again"
    exit 1
  fi
  printf '%s\n' "$before" > verified.sha256
  echo "ok, verified.sha256 written"
}

case "${1:-}" in
check | strawmen | verify | traces | full | verified) "$1" ;;
*)
  echo "usage: run.sh check | strawmen | verify | traces | full | verified" >&2
  exit 2
  ;;
esac
