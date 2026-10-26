#!/usr/bin/env bash
# Slice P1.1's pass 2 under the coordinator's protocol of 2026-10-27: take the MEASURING lock first
# (this script's pid inside; waiting only while another holder has it), so that the other agents
# start no new heavy run; wait for quiet — total CPU (user + sys) of the second sample of
# `top -l 2 -n 0 -s 2` below 5 %, polled through top's own two-second sample — for at most
# QUIET_MAX seconds (default 1500); then run the groups back to back, each from a quiet reading
# taken while the lock is held, while the hold stays within HOLD_MAX seconds (default 3600, a
# group not started when its expected time would pass it); release the lock on every exit.
# Exit 3: not quiet within QUIET_MAX (lock released, nothing run). Exit 4: groups left for a later
# hold (listed in session.log).
#
#   session.sh GROUP ...      (gc2 soak-time browser parks checks checks-base plain-merged)
set -u
LOCK=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/MEASURING
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
REL=$WT/target/release
BASE=$DIR/base-4ff745d
quiet_max=${QUIET_MAX:-1500}
hold_max=${HOLD_MAX:-3600}
SLOG=$DIR/session.log
mkdir -p "$DIR/logs"
say() { echo "$(date '+%H:%M:%S') $*" >> "$SLOG"; }
cpu_line() { top -l 2 -n 0 -s 2 | grep "CPU usage" | tail -1; }
busy() { echo "$1" | sed -E 's/.*: ([0-9.]+)% user, ([0-9.]+)% sys.*/\1 \2/' | awk '{ print $1 + $2 }'; }
quiet() { awk -v b="$1" 'BEGIN { exit !(b < 5) }'; }
held=0
release() {
  if [ "$held" = 1 ] && [ "$(cat "$LOCK" 2>/dev/null)" = "$$" ]; then
    rm -f "$LOCK"
    say "lock released (held $((SECONDS - taken)) s)"
  fi
  held=0
}
trap release EXIT
trap 'release; exit 130' INT TERM
# The groups: expected seconds, time limit, command.
expect() {
  case $1 in
    gc2) echo 300 ;; soak-time) echo 450 ;; browser) echo 720 ;; parks) echo 360 ;;
    checks) echo 300 ;; checks-base) echo 300 ;; plain-merged) echo 150 ;; *) echo 600 ;;
  esac
}
group() {
  case $1 in
    gc2) perl -e 'alarm shift; exec @ARGV' 1800 cargo bench -p mt-conformance --bench gc_costs -- --runs 5 ;;
    soak-time) perl -e 'alarm shift; exec @ARGV' 2400 "$DIR/soak_time.sh" 100 ;;
    browser) perl -e 'alarm shift; exec @ARGV' 1200 "$DIR/browser_session.sh" 10 ;;
    parks) perl -e 'alarm shift; exec @ARGV' 1800 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only parks ;;
    checks) perl -e 'alarm shift; exec @ARGV' 1800 cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling --workers 15 ;;
    checks-base) perl -e 'alarm shift; exec @ARGV' 1800 cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling --workers 15 --manytalk "$BASE/manytalk" --image "$BASE/tx-costs-kernel.mtimage" ;;
    plain-merged) perl -e 'alarm shift; exec @ARGV' 1800 cargo bench -p mt-conformance --bench tx_costs -- --only plain --image "$REL/tx-costs-kernel.mtimage" --base-manytalk "$BASE/manytalk" --base-image "$BASE/tx-costs-kernel.mtimage" ;;
    *) echo "unknown group $1"; return 2 ;;
  esac
}
# 1. The lock, at once (waiting only while another holder has it).
while ! ( set -C; echo $$ > "$LOCK" ) 2>/dev/null; do
  say "the lock is held by $(cat "$LOCK" 2>/dev/null); waiting"
  cpu_line > /dev/null
done
held=1; taken=$SECONDS
say "lock taken by $$ for: $*"
# 2. Quiet, within QUIET_MAX.
lowest=100
while :; do
  line=$(cpu_line); b=$(busy "$line")
  awk -v b="$b" -v l="$lowest" 'BEGIN { exit !(b < l) }' && lowest=$b
  quiet "$b" && break
  if [ $((SECONDS - taken)) -ge "$quiet_max" ]; then
    say "not quiet within $quiet_max s (lowest $lowest %; last: $line)"
    top -l 2 -n 12 -s 2 -o cpu -stats pid,command,cpu 2>/dev/null | awk '/^PID/{n++} n==2' >> "$SLOG"
    exit 3
  fi
done
say "quiet after $((SECONDS - taken)) s ($b %)"
# 3. The groups, back to back.
left=("$@")
while [ ${#left[@]} -gt 0 ]; do
  g=${left[0]}
  if [ $((SECONDS - taken + $(expect "$g"))) -gt "$hold_max" ]; then
    say "the hold's budget leaves out: ${left[*]}"
    exit 4
  fi
  # a quiet reading before each group, at most 300 s
  start=$SECONDS
  while :; do
    line=$(cpu_line); b=$(busy "$line")
    quiet "$b" && break
    if [ $((SECONDS - start)) -ge 300 ]; then
      say "$g: not quiet within 300 s under the lock ($line); stopping"
      top -l 2 -n 12 -s 2 -o cpu -stats pid,command,cpu 2>/dev/null | awk '/^PID/{n++} n==2' >> "$SLOG"
      exit 4
    fi
  done
  log="$DIR/logs/$g.log"
  cd "$WT" || exit 2
  {
    echo "# $g"
    echo "# quiet reading after the lock was held: $line"
    echo "# started $(date '+%Y-%m-%d %H:%M:%S'); commit $(git -C "$WT" rev-parse --short HEAD)$(git -C "$WT" diff --quiet HEAD -- . ':!crates/mt-conformance/benches/RESULTS.md' ':!docs' ':!CHANGELOG.md' ':!crates/mt-conformance/benches/p1.1-wip' || echo ' (with uncommitted changes)'); binary built on 299dfb1 (22:39)"
    echo "# group: $g"
  } > "$log"
  say "$g: running ($b %)"
  group "$g" >> "$log" 2>&1
  status=$?
  echo "# ended $(date '+%Y-%m-%d %H:%M:%S') with status $status; after: $(cpu_line)" >> "$log"
  say "$g: done, status $status"
  left=("${left[@]:1}")
done
say "all groups done"
exit 0
