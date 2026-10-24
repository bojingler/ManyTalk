#!/usr/bin/env bash
# Slice P1.1's measuring discipline (the owner's session rules): wait until the lock file is free and
# take it with this script's pid; wait until the machine is quiet — total CPU (user + sys) of the
# second sample of `top -l 2 -n 0 -s 2` below 5 %, polled through top's own two-second sample, no
# fixed sleeps —; run the command in the worktree under a time limit, its output into
# logs/LABEL.log with the quiet reading, the commit and the command; remove the lock (on every exit).
# Exit 3 when no quiet window came within MAX_WAIT seconds (the lock released, nothing run).
#
#   measure.sh LABEL LIMIT_SECONDS MAX_WAIT_SECONDS -- command ...
set -u
LOCK=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/MEASURING
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
label=$1; limit=$2; maxwait=$3; shift 3
[ "${1:-}" = "--" ] && shift
mkdir -p "$DIR/logs"
log="$DIR/logs/$label.log"
cpu_line() { top -l 2 -n 0 -s 2 | grep "CPU usage" | tail -1; }
busy() { echo "$1" | sed -E 's/.*: ([0-9.]+)% user, ([0-9.]+)% sys.*/\1 \2/' | awk '{ print $1 + $2 }'; }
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
while :; do
  if ( set -C; echo $$ > "$LOCK" ) 2>/dev/null; then held=1; break; fi
  if [ $((SECONDS - start)) -ge "$maxwait" ]; then
    echo "$label: the lock was not free within $maxwait s (held by $(cat "$LOCK" 2>/dev/null))"
    exit 3
  fi
  cpu_line > /dev/null
done
echo "$(date '+%H:%M:%S') $label: lock taken by $$" >> "$DIR/measure.log"
while :; do
  line=$(cpu_line)
  b=$(busy "$line")
  # NOQUIET=1: a heavy run that is no measurement (a smoke run, a build) holds the lock only, so
  # that nobody measures meanwhile.
  if [ "${NOQUIET:-0}" = 1 ] || awk -v b="$b" 'BEGIN { exit !(b < 5) }'; then break; fi
  if [ $((SECONDS - start)) -ge "$maxwait" ]; then
    echo "$label: not quiet within $maxwait s ($line)"
    echo "$(date '+%H:%M:%S') $label: not quiet within $maxwait s ($line)" >> "$DIR/measure.log"
    exit 3
  fi
done
echo "$(date '+%H:%M:%S') $label: quiet ($b %), running" >> "$DIR/measure.log"
cd "$WT" || exit 2
{
  echo "# $label"
  echo "# quiet reading after the lock was held: $line"
  echo "# started $(date '+%Y-%m-%d %H:%M:%S'); commit $(git -C "$WT" rev-parse --short HEAD)$(git -C "$WT" diff --quiet HEAD -- . ':!crates/mt-conformance/benches/RESULTS.md' || echo ' (with uncommitted changes)')"
  echo "# command: $*"
} > "$log"
perl -e 'alarm shift; exec @ARGV' "$limit" "$@" >> "$log" 2>&1
status=$?
echo "# ended $(date '+%Y-%m-%d %H:%M:%S') with status $status; after: $(cpu_line)" >> "$log"
echo "$(date '+%H:%M:%S') $label: done, status $status" >> "$DIR/measure.log"
exit $status
