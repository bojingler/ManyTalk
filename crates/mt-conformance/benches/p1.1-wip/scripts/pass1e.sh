#!/usr/bin/env bash
# Slice P1.1's fourth repeats on the M7.0 base: the sizes' check of tm_costs in a quiet window,
# tx_costs' failures in a quiet window (its first run and half its sizes were marked), and the
# plans alone of `contexts`. Usage: pass1e.sh [label ...].
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
M=$DIR/measure.sh
P=$DIR/pads.sh
REL=$WT/target/release
FI=$DIR/fi-target/release/manytalk
run() { # label limit -- command
  local label=$1 limit=$2
  shift 2
  "$M" "$label" "$limit" 7200 -- "$@"
  echo "$(date '+%H:%M:%S') $label exit $?" >> "$DIR/pass1.log"
}
labels=("$@")
sel() { [ ${#labels[@]} -eq 0 ] && return 0; for w in "${labels[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
sel tx-failures && run tx-failures 2400 cargo bench -p mt-conformance --bench tx_costs -- --only failures --image "$REL/tx-costs-kernel.mtimage" --fi-manytalk "$FI" --fi-image "$DIR/fi-target/release/tx-costs-kernel.mtimage"
sel sched-ctx5 && run sched-ctx5 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts --image "$REL/sched-costs-kernel.mtimage"
sel tm-pads2 && run tm-pads2 2400 "$P" cargo bench -p mt-conformance --bench tm_costs -- --runs 5 --only ordinary,transactional
echo "$(date '+%H:%M:%S') pass1e done" >> "$DIR/pass1.log"
