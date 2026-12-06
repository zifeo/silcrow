#!/usr/bin/env bash
# The checks of silcrow.qnt, on a developer's machine (quint and its JVM from this folder's
# mise.toml). Usage: run.sh check | strawmen | verifyWork | verifyMain | verifyMixed | traces | full [--force]
# | verified
#   check     typecheck, the named scenarios, simulation with every invariant, each witness reached,
#             and the known findings still violated
#   strawmen  each rule dropped must reach harm (inv_harm)
#   verifyWork, verifyMain, verifyMixed
#             TLC over every state of one piece, one law and one work branch: the whole model within
#             ten steps is out of reach, as edits on main and on the branch multiply its states by
#             about five a step, 15 million within seven; so the branch edits and merges into a main
#             that edits nothing (silcrowWork) and main edits alone (silcrowMain), each within ten
#             steps, and the two mixed within seven (silcrowMixed), each piece with its own record
#   traces    regenerate traces/ for the replayer (../tests/replay.rs): the scenarios and random runs
#   full      each stage above whose inputs differ from its record in verified.sha256, then its
#             new record; full --force runs every stage
#   verified  CI's check, without quint: every stage's inputs match its record in verified.sha256
# verified.sha256 holds one line per stage, the digest of what it read when it last passed: its
# files, its own lines of this script with the settings they use, and for traces what it wrote.
set -euo pipefail
cd "$(dirname "$0")"
# Every quint call goes through quint.sh, so no evaluator outlives a killed run, within its budget.
quint() { ./quint.sh "$@"; }
INV="inv_squashKeepsLive inv_noDangling inv_aliasResolves inv_mergeFlagged inv_noStray inv_removedClean inv_letterFresh inv_acceptKeepsText
  inv_squashKeepsHeld inv_squashErasesUnheld inv_squashThenCompare inv_fixRefusesBurned inv_mintUnique
  inv_lawModel inv_clauseModel inv_idModel inv_toolKeepsPublished inv_onlyCompressRemoves inv_strikeTerminal
  inv_heldLetterKept inv_compoundHasParent inv_tombFromPublished inv_takenNotMinted inv_strikeHeld inv_pointersFollow"
WITNESSES="wit_squashRefused wit_tombstoneBody wit_bornDeleted wit_keptForCompound wit_alias
  wit_collision wit_aliasChain wit_remintMerged wit_squashOnMain wit_removed wit_unmarked wit_frozen
  wit_remintBack wit_heldOnce wit_compareFails wit_unmarkedClause wit_erasedHeldStruck wit_editOnMain
  wit_burnedRefused wit_duplicate wit_aliasTaken wit_compressActive"
STRAWMEN="silcrowNoBlock silcrowNoDangling silcrowNoAlias silcrowNoJoin silcrowNoBurn
  silcrowNoPublished silcrowNoKeep silcrowNoParent silcrowNoFrozen silcrowNoFollow silcrowNoCompare
  silcrowNoHeld silcrowNoExempt silcrowNoRevive silcrowNoDup"
# Each invariant with a strawman that must break it, so none holds only by being unreachable.
MODEL_STRAWMEN="silcrowNoKeep:inv_squashKeepsLive silcrowNoDangling:inv_noDangling silcrowNoAlias:inv_aliasResolves
  silcrowNoJoin:inv_mergeFlagged silcrowNoBlock:inv_noStray silcrowNoPublished:inv_removedClean
  silcrowNoBurn:inv_letterFresh silcrowNoKeep:inv_acceptKeepsText silcrowNoHeld:inv_squashKeepsHeld
  silcrowNoPublished:inv_lawModel silcrowNoPublished:inv_onlyCompressRemoves
  silcrowNoPublished:inv_clauseModel silcrowNoPublished:inv_tombFromPublished silcrowNoAlias:inv_idModel
  silcrowNoKeep:inv_toolKeepsPublished silcrowNoKeep:inv_strikeTerminal silcrowNoBurn:inv_heldLetterKept
  silcrowNoParent:inv_compoundHasParent silcrowNoFrozen:inv_takenNotMinted silcrowNoFollow:inv_pointersFollow
  silcrowNoCompare:inv_strikeHeld silcrowNoHeld:inv_squashErasesUnheld silcrowNoExempt:inv_squashThenCompare
  silcrowNoRevive:inv_fixRefusesBurned silcrowNoDup:inv_mintUnique"
# What the tool does today and the model shows wrong, kept out of inv_all: each must still be
# violated, so a fix shows up here first.
FINDINGS="fnd_orphanCompound fnd_tombErased fnd_squashAfterOwnMerge"
SAMPLES=20000
# A witness or a finding stops at its first violation, so a high cap costs only one that fails.
HUNT=200000
# Random runs replayed against the real tool, with the scenarios: together they cover every step
# kind with every answer (../tests/replay.rs, COVERAGE).
SEEDS="1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16"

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
  quint typecheck silcrowWork.qnt
  quint typecheck silcrowMain.qnt
  quint typecheck silcrowMixed.qnt
  quint test silcrowTests.qnt
  # shellcheck disable=SC2086
  quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=$SAMPLES --max-steps=40 --invariants $INV
  for w in $WITNESSES $FINDINGS; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=$HUNT --max-steps=40 --invariant "$w"
  done
}

strawmen() {
  for m in $STRAWMEN; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main="$m" --max-samples=200000 --max-steps=40 --invariant inv_harm
  done
  for p in $MODEL_STRAWMEN; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main="${p%%:*}" --max-samples=200000 --max-steps=40 --invariant "${p#*:}"
  done
}

verifyWork() {
  quint verify silcrowWork.qnt --main=silcrowWork --backend=tlc --invariant=inv_all
}

verifyMain() {
  quint verify silcrowMain.qnt --main=silcrowMain --backend=tlc --invariant=inv_all
}

verifyMixed() {
  quint verify silcrowMixed.qnt --main=silcrowMixed --backend=tlc --invariant=inv_all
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

STAGES="traces check strawmen verifyWork verifyMain verifyMixed"

sha() {
  if command -v sha256sum > /dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

# The text of each function named, from this file, and the value of each setting named: an edit
# elsewhere in this script reruns no stage.
lines() {
  local n
  for n in "$@"; do
    case $n in
    # Not [A-Z]: bash 3.2 on macOS matches lowercase names with it under a UTF-8 locale.
    [[:upper:]]*) printf '%s=%s\n' "$n" "${!n}" ;;
    *)
      awk -v head="$n() {" '$0 == head { p = 1 } p { print } p && $0 == "}" { exit } END { if (!p) exit 1 }' run.sh ||
        { echo "run.sh: no function $n() in run.sh" >&2; return 1; }
      ;;
    esac
  done
}

# What a stage reads. quint.sh runs quint and mise.toml pins its version, so every stage reads them.
inputs() {
  case $1 in
  traces) lines traces SEEDS && sha quint.sh mise.toml silcrow.qnt silcrowTests.qnt silcrowCheck.qnt ;;
  check)
    lines check expect_violation INV WITNESSES FINDINGS SAMPLES HUNT &&
      sha quint.sh mise.toml silcrow.qnt silcrowTests.qnt silcrowCheck.qnt silcrowWork.qnt silcrowMain.qnt silcrowMixed.qnt
    ;;
  strawmen) lines strawmen expect_violation STRAWMEN MODEL_STRAWMEN && sha quint.sh mise.toml silcrow.qnt silcrowCheck.qnt ;;
  verifyWork | verifyMain | verifyMixed) lines "$1" && sha quint.sh mise.toml silcrow.qnt "silcrow${1#verify}.qnt" ;;
  esac
}

# A stage's record: the digest of its inputs and, for traces, of the traces it wrote, in byte order
# of their names. Command substitutions drop set -e, hence each || return.
digest() {
  local text written
  text=$(inputs "$1") || return 1
  if [ "$1" = traces ]; then
    written=$(LC_ALL=C ls traces/*.itf.json) || return 1
    # shellcheck disable=SC2086
    text+=$'\n'$(sha $written) || return 1
  fi
  sha <<< "$text" | cut -d' ' -f1
}

recorded() {
  if [ -f verified.sha256 ]; then awk -v s="$1" '$2 == s { print $1 }' verified.sha256; fi
}

# Writes the stage's digest into verified.sha256 and keeps the other stages' records.
record() {
  local s d out=""
  for s in $STAGES; do
    if [ "$s" = "$1" ]; then d=$2; else d=$(recorded "$s"); fi
    if [ -n "$d" ]; then out+="$d  $s"$'\n'; fi
  done
  printf '%s' "$out" > verified.sha256
}

verified() {
  local s d stale=""
  for s in $STAGES; do
    d=$(digest "$s")
    if [ "$d" != "$(recorded "$s")" ]; then stale+=" $s"; fi
  done
  if [ -z "$stale" ]; then
    echo "ok, verified.sha256 matches the inputs of every stage"
    return 0
  fi
  echo "FAIL: the inputs of these stages no longer match verified.sha256:$stale. Run spec/run.sh full and commit what it writes"
  return 1
}

# Each stage is recorded once it passes, so a failure later in the run keeps what passed before it.
full() {
  local force="" stage d before after todo=""
  case "$*" in
  "") ;;
  --force) force=1 ;;
  *) usage ;;
  esac
  for stage in $STAGES; do
    d=$(digest "$stage")
    if [ -n "$force" ] || [ "$d" != "$(recorded "$stage")" ]; then todo+=" $stage"; fi
  done
  if [ -z "$todo" ]; then
    echo "ok, every stage matches verified.sha256: nothing to run"
    return 0
  fi
  echo "stages to run:$todo"
  for stage in $todo; do
    before=$(inputs "$stage")
    "$stage"
    after=$(inputs "$stage")
    if [ "$after" != "$before" ]; then
      echo "FAIL: the inputs of $stage changed during the run: run it again"
      exit 1
    fi
    d=$(digest "$stage")
    record "$stage" "$d"
    echo "ok, $stage recorded in verified.sha256"
  done
}

usage() {
  echo "usage: run.sh check | strawmen | verifyWork | verifyMain | verifyMixed | traces | full [--force] | verified" >&2
  exit 2
}

case "${1:-}" in
check | strawmen | verifyWork | verifyMain | verifyMixed | traces | verified) "$1" ;;
full)
  shift
  full "$@"
  ;;
*) usage ;;
esac
