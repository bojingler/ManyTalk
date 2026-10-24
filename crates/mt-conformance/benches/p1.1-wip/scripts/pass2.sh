#!/usr/bin/env bash
# Slice P1.1 after main moved (WS-A11.1 merged: `RuntimeDiagnostics collections` and `tagBudget`,
# the registration fix): the rows that depend on it, each group under the lock from a quiet reading.
# Usage: pass2.sh [label ...] (all groups by default).
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
M=$DIR/measure.sh
REL=$WT/target/release
BASE=$DIR/base-4ff745d
run() { # label limit -- command
  local label=$1 limit=$2
  shift 2
  "$M" "$label" "$limit" 7200 -- "$@"
  echo "$(date '+%H:%M:%S') $label exit $?" >> "$DIR/pass2.log"
}
labels=("$@")
sel() { [ ${#labels[@]} -eq 0 ] && return 0; for w in "${labels[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
sel build && NOQUIET=1 run build 1800 "$DIR/build_merged.sh"
sel gc2 && run gc2 3600 cargo bench -p mt-conformance --bench gc_costs -- --runs 5
sel horizon && run horizon 5400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only horizon
sel parks && run parks 3600 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only parks
sel checks && run checks 2400 cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling --workers 15
sel plain-merged && run plain-merged 2400 cargo bench -p mt-conformance --bench tx_costs -- --only plain --image "$REL/tx-costs-kernel.mtimage" --base-manytalk "$BASE/manytalk" --base-image "$BASE/tx-costs-kernel.mtimage"
sel soak-time && run soak-time 4000 "$DIR/soak_time.sh" 100
sel browser && run browser 1500 "$DIR/browser_session.sh" 10
echo "$(date '+%H:%M:%S') pass2 done" >> "$DIR/pass2.log"
