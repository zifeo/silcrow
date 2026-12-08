#!/usr/bin/env bash
# The checks of the spec, on a developer's machine (quint and its JVM from this folder's mise.toml).
# Usage: run.sh law | clause | id | pointer | traces | check | strawmen | verifyWork | verifyMain
# | verifyMixed | full [--force] | verified
# The spec is one model per object of docs/decisions/model.md, each alone in its file over the
# shared types and branches of silcrowCore.qnt, and the composed model (silcrow.qnt), which runs
# their rules together:
#   law, clause, id, pointer
#             the model of one object (silcrowLaw.qnt, ...): typecheck, simulation with every
#             invariant, each witness reached and each known finding still violated, each rule
#             dropped reaching harm, and TLC over every state of one law within ten steps, its
#             instances in silcrowLawCheck.qnt and TLC's alone in silcrowLawTlc.qnt, ...
#   traces    regenerate traces/ for the replayer (../tests/replay.rs): the composed model's
#             scenarios and random runs
#   check     the composed model: typecheck, the named scenarios, simulation with every invariant
#             that crosses objects, each witness reached
#   strawmen  each rule whose harm shows only across objects, dropped, must reach harm (inv_harm)
#   verifyWork, verifyMain, verifyMixed
#             TLC over every state of one piece of the composed model, one law and one work branch:
#             the whole model within ten steps is out of reach, as edits on main and on the branch
#             multiply its states by about five a step, 15 million within seven; so the branch edits
#             and merges into a main that edits nothing (silcrowWork) and main edits alone
#             (silcrowMain), each within ten steps, and the two mixed within seven (silcrowMixed)
#   full      each stage above whose inputs differ from its record in verified.sha256, then its
#             new record; full --force runs every stage
#   verified  CI's check, without quint: every stage's inputs match its record in verified.sha256
# verified.sha256 holds one line per stage, the digest of what it read when it last passed: the
# modules it reads without their comments, its own lines of this script with the settings they
# use, and for traces what it wrote. An object's model reruns its own stage only, its rules the
# composed stages too, and a comment or a blank line reruns nothing.
set -euo pipefail
cd "$(dirname "$0")"
# Every quint call goes through quint.sh, so no evaluator outlives a killed run, within its budget.
quint() { ./quint.sh "$@"; }

# Each object: its witnesses, the findings it must still violate, its strawmen, and each of its
# invariants with a strawman that must break it, so none holds only by being unreachable.
LAW_WITNESSES="wit_removed wit_erasedHeldStruck wit_squashOnMain wit_compressActive"
LAW_FINDINGS="fnd_squashAfterOwnMerge"
LAW_STRAWMEN="lawNoPublished lawNoKeep lawNoCompare lawNoHeld"
LAW_PAIRS="lawNoPublished:inv_lawModel lawNoPublished:inv_onlyCompressRemoves lawNoKeep:inv_acceptKeepsText
  lawNoKeep:inv_toolKeepsPublished lawNoKeep:inv_strikeTerminal lawNoHeld:inv_squashKeepsHeld
  lawNoHeld:inv_squashErasesUnheld lawNoKeep:inv_squashKeepsLive lawNoCompare:inv_strikeHeld"
CLAUSE_WITNESSES="wit_tombstoneBody wit_bornDeleted wit_keptForCompound wit_keptForHeldCompound wit_burnedRefused"
CLAUSE_FINDINGS="fnd_tombErased"
CLAUSE_STRAWMEN="clauseNoBlock clauseNoBurn clauseNoPublished clauseNoKeep clauseNoParent clauseNoCompare
  clauseNoHeld clauseNoExempt clauseNoRevive"
CLAUSE_PAIRS="clauseNoPublished:inv_clauseModel clauseNoBurn:inv_letterFresh clauseNoBurn:inv_heldLetterKept
  clauseNoParent:inv_compoundHasParent clauseNoPublished:inv_tombFromPublished clauseNoRevive:inv_fixRefusesBurned
  clauseNoBlock:inv_noStray clauseNoExempt:inv_squashThenCompare clauseNoParent:inv_squashKeepsParent
  clauseNoKeep:inv_squashKeepsLive clauseNoHeld:inv_squashKeepsHeld clauseNoHeld:inv_squashErasesUnheld
  clauseNoKeep:inv_strikeTerminal clauseNoCompare:inv_strikeHeld"
ID_WITNESSES="wit_alias wit_aliasChain wit_remintMerged wit_frozen wit_remintBack wit_heldOnce wit_duplicate
  wit_aliasTaken"
ID_FINDINGS=""
ID_STRAWMEN="idNoAlias idNoFrozen idNoDup"
ID_PAIRS="idNoAlias:inv_idModel idNoDup:inv_mintUnique idNoFrozen:inv_takenNotMinted idNoAlias:inv_aliasResolves"
POINTER_WITNESSES="wit_squashRefused wit_unmarked wit_unmarkedClause"
POINTER_FINDINGS=""
POINTER_STRAWMEN="pointerNoDangling pointerNoPublished pointerNoFollow"
POINTER_PAIRS="pointerNoDangling:inv_noDangling pointerNoPublished:inv_removedClean pointerNoFollow:inv_pointersFollow"
# The composed model's.
WITNESSES="wit_collision wit_compareFails wit_editOnMain"
STRAWMEN="silcrowNoJoin silcrowNoPublished silcrowNoAlias"
PAIRS="silcrowNoJoin:inv_mergeFlagged silcrowNoPublished:inv_lawModel silcrowNoPublished:inv_clauseModel
  silcrowNoAlias:inv_idModel"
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

# The checks of one object's model: its file, its prefix, its witnesses and findings, its strawmen
# and its pairs.
object() {
  local file=$1 name=$2 check=${1%.qnt}Check.qnt w m p
  quint typecheck "$file"
  quint typecheck "$check"
  quint run --verbosity=1 "$check" --main="${name}Sim" --max-samples=$SAMPLES --max-steps=40 --invariant inv_all
  for w in $3; do
    expect_violation quint run --verbosity=1 "$check" --main="${name}Sim" --max-samples=$HUNT --max-steps=40 --invariant "$w"
  done
  for m in $4; do
    expect_violation quint run --verbosity=1 "$check" --main="$m" --max-samples=$HUNT --max-steps=40 --invariant inv_harm
  done
  for p in $5; do
    expect_violation quint run --verbosity=1 "$check" --main="${p%%:*}" --max-samples=$HUNT --max-steps=40 --invariant "${p#*:}"
  done
  quint typecheck "${file%.qnt}Tlc.qnt"
  quint verify "${file%.qnt}Tlc.qnt" --main="${name}Tlc" --backend=tlc --invariant=inv_all
}

law() { object silcrowLaw.qnt law "$LAW_WITNESSES $LAW_FINDINGS" "$LAW_STRAWMEN" "$LAW_PAIRS"; }
clause() { object silcrowClause.qnt clause "$CLAUSE_WITNESSES $CLAUSE_FINDINGS" "$CLAUSE_STRAWMEN" "$CLAUSE_PAIRS"; }
id() { object silcrowId.qnt id "$ID_WITNESSES $ID_FINDINGS" "$ID_STRAWMEN" "$ID_PAIRS"; }
pointer() { object silcrowPointer.qnt pointer "$POINTER_WITNESSES $POINTER_FINDINGS" "$POINTER_STRAWMEN" "$POINTER_PAIRS"; }

check() {
  quint typecheck silcrow.qnt
  quint typecheck silcrowTests.qnt
  quint typecheck silcrowCheck.qnt
  quint typecheck silcrowWork.qnt
  quint typecheck silcrowMain.qnt
  quint typecheck silcrowMixed.qnt
  quint test silcrowTests.qnt
  quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=$SAMPLES --max-steps=40 --invariant inv_all
  for w in $WITNESSES; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main=silcrowSim --max-samples=$HUNT --max-steps=40 --invariant "$w"
  done
}

strawmen() {
  for m in $STRAWMEN; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main="$m" --max-samples=$HUNT --max-steps=40 --invariant inv_harm
  done
  for p in $PAIRS; do
    expect_violation quint run --verbosity=1 silcrowCheck.qnt --main="${p%%:*}" --max-samples=$HUNT --max-steps=40 --invariant "${p#*:}"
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

STAGES="law clause id pointer traces check strawmen verifyWork verifyMain verifyMixed"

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
      awk -v head="$n() {" '$0 == head || index($0, head " ") == 1 { p = 1 } p { print } p && ($0 == "}" || $0 ~ /; }$/) { exit } END { if (!p) exit 1 }' run.sh ||
        { echo "run.sh: no function $n() in run.sh" >&2; return 1; }
      ;;
    esac
  done
}

# A spec file as quint reads it, without its comments and blank lines, and with modules named
# only those modules: a module starts at `module <name> {` and ends at the next `}` alone on a
# line. A `//` within a string is not a comment.
code() {
  local file=$1
  shift
  [ -f "$file" ] || { echo "run.sh: no $file" >&2; return 1; }
  echo "== $file $*"
  sed -E -e 's#^(([^"/]|"[^"]*"|/[^/"])*)//.*$#\1#' -e 's/[[:space:]]+$//' "$file" |
    awk -v want=" $* " '
      NF == 0 { next }
      want == "  " { print; next }
      /^module [A-Za-z0-9_]+ \{$/ { p = index(want, " " $2 " ") > 0 }
      p { print }
      /^\}$/ { p = 0 }
    '
}

# What a stage reads. quint.sh runs quint and mise.toml pins its version, so every stage reads them,
# and every model reads silcrowCore.qnt. The composed stages read the rules of each object, not
# its model.
rules() {
  code silcrowCore.qnt && code silcrow.qnt && code silcrowLaw.qnt law && code silcrowClause.qnt clause &&
    code silcrowId.qnt id && code silcrowPointer.qnt pointer
}
inputs() {
  case $1 in
  law | clause | id | pointer)
    local up file
    up=$(tr '[:lower:]' '[:upper:]' <<< "$1")
    file=silcrow$(tr '[:lower:]' '[:upper:]' <<< "${1:0:1}")${1:1}.qnt
    lines "$1" object expect_violation "${up}_WITNESSES" "${up}_FINDINGS" "${up}_STRAWMEN" "${up}_PAIRS" SAMPLES HUNT &&
      sha quint.sh mise.toml && code silcrowCore.qnt && code "$file" && code "${file%.qnt}Check.qnt" && code "${file%.qnt}Tlc.qnt"
    ;;
  traces) lines traces SEEDS && sha quint.sh mise.toml && rules && code silcrowTests.qnt && code silcrowCheck.qnt silcrowSim ;;
  check)
    lines check expect_violation WITNESSES SAMPLES HUNT && sha quint.sh mise.toml && rules &&
      code silcrowTests.qnt && code silcrowCheck.qnt silcrowSim && code silcrowWork.qnt && code silcrowMain.qnt &&
      code silcrowMixed.qnt
    ;;
  strawmen) lines strawmen expect_violation STRAWMEN PAIRS HUNT && sha quint.sh mise.toml && rules && code silcrowCheck.qnt ;;
  verifyWork | verifyMain | verifyMixed) lines "$1" && sha quint.sh mise.toml && rules && code "silcrow${1#verify}.qnt" ;;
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
    echo "== $stage $(date +%T)"
    before=$(inputs "$stage")
    "$stage"
    after=$(inputs "$stage")
    if [ "$after" != "$before" ]; then
      echo "FAIL: the inputs of $stage changed during the run: run it again"
      exit 1
    fi
    d=$(digest "$stage")
    record "$stage" "$d"
    echo "ok, $stage recorded in verified.sha256 $(date +%T)"
  done
}

usage() {
  echo "usage: run.sh law | clause | id | pointer | traces | check | strawmen | verifyWork | verifyMain | verifyMixed | full [--force] | verified" >&2
  exit 2
}

case "${1:-}" in
law | clause | id | pointer | traces | check | strawmen | verifyWork | verifyMain | verifyMixed | verified) "$1" ;;
full)
  shift
  full "$@"
  ;;
*) usage ;;
esac
