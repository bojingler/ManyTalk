#!/usr/bin/env bash
# Slice P1.1's measuring discipline (the owner's session rules): wait until the machine is quiet —
# total CPU (user + sys) of the second sample of `top -l 2 -n 0 -s 2` below 5 %, polled through
# top's own two-second sample, no fixed sleeps — and the lock file is free; take the lock with this
# script's pid and read the machine again; run the command in the worktree under a time limit, its
# output into logs/LABEL.log with the quiet reading (the one taken after the lock was held), the
# commit and the command; remove the lock (on every exit).
#
# The lock is not held while the machine is busy: a reading of 5 % or more after the lock was taken
# keeps it for at most HOLD_WAIT seconds (default 60) of further readings, then releases it and goes
# back to waiting, so that the other agents' heavy runs are not blocked by a wait for quiet.
# NOQUIET=1 (a heavy run that is no measurement: a build, a verification) takes the lock as soon as
# it is free and runs at once, so that nobody measures meanwhile.
# Exit 3 when no quiet window came within MAX_WAIT seconds (the lock released, nothing run).
#
#   measure.sh LABEL LIMIT_SECONDS MAX_WAIT_SECONDS -- command ...
set -u
LOCK=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/MEASURING
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
label=$1; limit=$2; maxwait=$3; shift 3
[ "${1:-}" = "--" ] && shift
holdwait=${HOLD_WAIT:-60}
mkdir -p "$DIR/logs"
log="$DIR/logs/$label.log"
cpu_line() { top -l 2 -n 0 -s 2 | grep "CPU usage" | tail -1; }
busy() { echo "$1" | sed -E 's/.*: ([0-9.]+)% user, ([0-9.]+)% sys.*/\1 \2/' | awk '{ print $1 + $2 }'; }
quiet() { awk -v b="$1" 'BEGIN { exit !(b < 5) }'; }
held=0
release() {
  if [ "$held" = 1 ] && [ "$(cat "$LOCK" 2>/dev/null)" = "$$" ]; then
    rm -f "$LOCK"
    echo "$(date '+%H:%M:%S') $label: lock released" >> "$DIR/measure.log"
  fi
  held=0
}
trap release EXIT
trap 'release; exit 130' INT TERM
start=$SECONDS
lowest=100; lowest_line=""
waited_out() {
  if [ $((SECONDS - start)) -ge "$maxwait" ]; then
    echo "$label: not quiet within $maxwait s (lowest reading $lowest %: $lowest_line)"
    echo "$(date '+%H:%M:%S') $label: not quiet within $maxwait s (lowest $lowest %)" >> "$DIR/measure.log"
    exit 3
  fi
}
note() { awk -v b="$1" -v l="$lowest" 'BEGIN { exit !(b < l) }' && { lowest=$1; lowest_line=$2; }; }
echo "$(date '+%H:%M:%S') $label: waiting (max $maxwait s)" >> "$DIR/measure.log"
while :; do
  # 1. a quiet reading and a free lock, without holding it
  if [ "${NOQUIET:-0}" != 1 ]; then
    line=$(cpu_line); b=$(busy "$line"); note "$b" "$line"
    if ! quiet "$b" || [ -e "$LOCK" ]; then waited_out; continue; fi
  elif [ -e "$LOCK" ]; then
    cpu_line > /dev/null; waited_out; continue
  fi
  # 2. the lock
  if ! ( set -C; echo $$ > "$LOCK" ) 2>/dev/null; then waited_out; continue; fi
  held=1
  echo "$(date '+%H:%M:%S') $label: lock taken by $$" >> "$DIR/measure.log"
  [ "${NOQUIET:-0}" = 1 ] && { line=$(cpu_line); b=$(busy "$line"); break; }
  # 3. a quiet reading after the lock was held, within HOLD_WAIT
  taken=$SECONDS; ok=0
  while [ $((SECONDS - taken)) -lt "$holdwait" ]; do
    line=$(cpu_line); b=$(busy "$line"); note "$b" "$line"
    if quiet "$b"; then ok=1; break; fi
  done
  [ "$ok" = 1 ] && break
  echo "$(date '+%H:%M:%S') $label: busy after the lock ($b %), released to wait" >> "$DIR/measure.log"
  release
  waited_out
done
echo "$(date '+%H:%M:%S') $label: quiet ($b %), running" >> "$DIR/measure.log"
cd "$WT" || exit 2
{
  echo "# $label"
  echo "# quiet reading after the lock was held: $line"
  echo "# started $(date '+%Y-%m-%d %H:%M:%S'); commit $(git -C "$WT" rev-parse --short HEAD)$(git -C "$WT" diff --quiet HEAD -- . ':!crates/mt-conformance/benches/RESULTS.md' ':!docs' ':!CHANGELOG.md' || echo ' (with uncommitted changes)')"
  echo "# command: $*"
} > "$log"
perl -e 'alarm shift; exec @ARGV' "$limit" "$@" >> "$log" 2>&1
status=$?
echo "# ended $(date '+%Y-%m-%d %H:%M:%S') with status $status; after: $(cpu_line)" >> "$log"
echo "$(date '+%H:%M:%S') $label: done, status $status" >> "$DIR/measure.log"
exit $status
