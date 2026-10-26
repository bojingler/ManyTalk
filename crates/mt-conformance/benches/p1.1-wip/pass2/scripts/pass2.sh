#!/usr/bin/env bash
# Slice P1.1 after main moved (WS-A11.1 merged: `RuntimeDiagnostics collections` and `tagBudget`,
# the registration fix): the rows that depend on it, each group under the lock from a quiet reading
# (measure.sh waits for a quiet reading before it takes the lock and reads again after).
# `checks-base` runs the same scaling rows with 4ff745d's binary and image on today's machine (the
# restart updated macOS 27.0 to 27.2), so that the code's move and the system's are told apart.
# Usage: pass2.sh [label ...] (all groups by default). MAXWAIT per group, default 5400 s.
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
M=$DIR/measure.sh
REL=$WT/target/release
BASE=$DIR/base-4ff745d
maxwait=${MAXWAIT:-5400}
run() { # label limit -- command
  local label=$1 limit=$2
  shift 2
  "$M" "$label" "$limit" "$maxwait" -- "$@"
  echo "$(date '+%H:%M:%S') $label exit $?" >> "$DIR/pass2.log"
}
labels=("$@")
sel() { [ ${#labels[@]} -eq 0 ] && return 0; for w in "${labels[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
echo "$(date '+%H:%M:%S') pass2 start: ${labels[*]:-all}" >> "$DIR/pass2.log"
sel horizon && run horizon 3600 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only horizon
sel gc2 && run gc2 3600 cargo bench -p mt-conformance --bench gc_costs -- --runs 5
sel checks && run checks 2400 cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling --workers 15
sel checks-base && run checks-base 2400 cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling --workers 15 --manytalk "$BASE/manytalk" --image "$BASE/tx-costs-kernel.mtimage"
sel plain-merged && run plain-merged 2400 cargo bench -p mt-conformance --bench tx_costs -- --only plain --image "$REL/tx-costs-kernel.mtimage" --base-manytalk "$BASE/manytalk" --base-image "$BASE/tx-costs-kernel.mtimage"
sel parks && run parks 3600 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only parks
sel soak-time && run soak-time 4000 "$DIR/soak_time.sh" 100
sel browser && run browser 1500 "$DIR/browser_session.sh" 10
echo "$(date '+%H:%M:%S') pass2 done" >> "$DIR/pass2.log"
