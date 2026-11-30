#!/usr/bin/env bash
# Runs quint so that its evaluator never outlives it, within a budget. quint (a launcher, then node)
# starts a quint_evaluator process and does not stop it when quint itself is killed: the evaluator,
# reparented to init, kept running a simulation for hours. quint runs in a process group of its
# own with a watchdog inside it, which kills the whole group once quint, this script or its caller
# is gone, whoever was killed and however, or once the run is over its time.
# The machine is shared by several agents, so as every quint.sh on it:
#   - one model run at a time, across every worktree and project: a lock directory, created
#     atomically, its owner written inside; a lock whose owner is gone is taken over;
#   - a fifth of the CPU left free: the run waits until enough cores are idle, its JVM sees only
#     the cores it may use, and it runs at the lowest priority.
# Usage: quint.sh <quint arguments>. Typechecks and tests skip the gate: they take a second.
set -uo pipefail
set -m
LOCK=${QUINT_LOCK:-$HOME/.cache/quint-run.lock}
FREE_SHARE=20
MAX_CORES=4
POLL=30
WAIT_TIMEOUT=${QUINT_WAIT_TIMEOUT:-21600}
RUN_TIMEOUT=${QUINT_RUN_TIMEOUT:-7200}

case "${1:-}" in typecheck | test | parse | compile) exec quint "$@" ;; esac

ncpu=$(sysctl -n hw.ncpu)
waited_until=$(($(date +%s) + WAIT_TIMEOUT))
waited() { [ "$(date +%s)" -ge "$waited_until" ] && { echo "quint.sh: waited $WAIT_TIMEOUT s: quint $*" >&2; exit 75; }; }

# Idle cores now, from top's CPU usage over one second: load averages count waiting threads too.
idle_cores() {
  top -l 2 -n 0 -s 1 | awk -v n="$ncpu" '/CPU usage/ { gsub("%", "", $7); idle = $7 } END { printf "%d", idle * n / 100 }'
}

mkdir -p "$(dirname "$LOCK")"
# shellcheck disable=SC2329 # invoked by the EXIT trap
release() { rm -f "$LOCK/owner"; rmdir "$LOCK" 2> /dev/null; }
until mkdir "$LOCK" 2> /dev/null; do
  owner=$(cat "$LOCK/owner" 2> /dev/null)
  pid=${owner%% *}
  if [ -n "$pid" ] && ! kill -0 "$pid" 2> /dev/null; then
    echo "quint.sh: lock of a finished run taken over: $owner" >&2
    rm -f "$LOCK/owner"
    rmdir "$LOCK" 2> /dev/null
    continue
  fi
  echo "quint.sh: waiting for the lock held by: ${owner:-unknown}" >&2
  waited "$@"
  sleep "$POLL"
done
trap release EXIT
echo "$$ $(date -u +%Y-%m-%dT%H:%M:%SZ) $(pwd) quint $*" > "$LOCK/owner"

reserve=$(((ncpu * FREE_SHARE + 99) / 100))
while :; do
  cores=$(($(idle_cores) - reserve))
  [ "$cores" -gt "$MAX_CORES" ] && cores=$MAX_CORES
  [ "$cores" -ge 1 ] && break
  echo "quint.sh: waiting for idle cores ($reserve of $ncpu kept free)" >&2
  waited "$@"
  sleep "$POLL"
done
echo "quint.sh: $cores cores: quint $*" >&2
# TLC runs as many workers as the JVM sees cores, and Apalache's threads follow.
export JAVA_TOOL_OPTIONS="-XX:ActiveProcessorCount=$cores"
# TLC keeps gigabytes of states in the temporary directory, which quint leaves behind when killed:
# each run gets its own, removed once the run's processes are gone.
run_tmp=$(mktemp -d "${TMPDIR:-/tmp}/quint-run.XXXXXX")
export TMPDIR=$run_tmp
# A verify starts an Apalache server of its own, so it neither uses nor stops another run's (8822 by default).
if [ "${1:-}" = verify ]; then set -- "$@" "--server-endpoint=localhost:$((20000 + $$ % 20000))"; fi
deadline=$(($(date +%s) + RUN_TIMEOUT))
caller=$PPID
self=$$
(
  group=$BASHPID
  (
    while kill -0 "$group" 2> /dev/null && kill -0 "$self" 2> /dev/null && kill -0 "$caller" 2> /dev/null; do
      if [ "$(date +%s)" -ge "$deadline" ]; then
        echo "quint.sh: stopped after $RUN_TIMEOUT s: quint $*" >&2
        break
      fi
      sleep 2
    done
    kill -TERM -- "-$group" 2> /dev/null
  ) &
  exec nice -n 19 quint "$@"
) &
q=$!
trap 'kill -TERM -- "-$q" 2> /dev/null' INT TERM
rc=0
wait "$q" || rc=$?
kill -TERM -- "-$q" 2> /dev/null
while kill -0 -- "-$q" 2> /dev/null; do sleep 0.2; done
rm -rf "$run_tmp"
exit "$rc"
