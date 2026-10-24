#!/usr/bin/env bash
# Slice P1.1's third repeats on the M7.0 base, with the benches settling before their first
# section (support::settle): `contexts` with the plans alone, `gc_costs`' heap (the largest graph
# first), and the `Plain` loop's image cross-check. Usage: pass1d.sh [label ...].
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
M=$DIR/measure.sh
REL=$WT/target/release
run() { # label limit -- command
  local label=$1 limit=$2
  shift 2
  "$M" "$label" "$limit" 7200 -- "$@"
  echo "$(date '+%H:%M:%S') $label exit $?" >> "$DIR/pass1.log"
}
labels=("$@")
sel() { [ ${#labels[@]} -eq 0 ] && return 0; for w in "${labels[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
sel sched-ctx3 && run sched-ctx3 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts --image "$REL/sched-costs-kernel.mtimage"
sel gc-heap3 && run gc-heap3 2400 cargo bench -p mt-conformance --bench gc_costs -- --runs 5 --only heap --image "$REL/gc-costs-kernel.mtimage"
sel plain-cross2 && run plain-cross2 2400 cargo bench -p mt-conformance --bench tx_costs -- --only plain --image "$REL/tx-costs-kernel.mtimage" --base-manytalk "$REL/manytalk" --base-image "$DIR/c80.mtimage"
echo "$(date '+%H:%M:%S') pass1d done" >> "$DIR/pass1.log"
