#!/usr/bin/env bash
# Slice P1.1's measurements on the M7.0 base, one group of sections per hold of the lock
# (measure.sh: the lock, a quiet reading after it, the time limit); the groups in order, each
# label's output in logs/LABEL.log. Usage: pass1.sh [label ...] (all groups by default).
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
M=$DIR/measure.sh
FI=$DIR/fi-target/release/manytalk
BASE=$DIR/e4b4bfb-target/release/manytalk
BASEIMG=$DIR/e4b4bfb.mtimage
run() { # label limit -- command
  local label=$1 limit=$2
  shift 2
  "$M" "$label" "$limit" 5400 -- "$@"
  echo "$(date '+%H:%M:%S') $label exit $?" >> "$DIR/pass1.log"
}
labels=("$@")
sel() { [ ${#labels[@]} -eq 0 ] && return 0; for w in "${labels[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
sel tm && run tm 1200 cargo bench -p mt-conformance --bench tm_costs
sel clock && run clock 1800 cargo bench -p mt-conformance --bench commit_clock
sel tx && run tx 3600 cargo bench -p mt-conformance --bench tx_costs -- --fi-manytalk "$FI" --base-manytalk "$BASE" --base-image "$BASEIMG"
sel fam-a && run fam-a 3600 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only layers,members,reads,parks
sel fam-b && run fam-b 1800 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only recovery,acceptor,witness,heap
sel fam-scaling && run fam-scaling 2400 cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling
sel fam-conflict && run fam-conflict 1200 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only conflict
sel sched-a && run sched-a 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only futures
sel sched-b && run sched-b 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts,publication
sel gc && run gc 2400 cargo bench -p mt-conformance --bench gc_costs -- --runs 5 --only heap,roots,rate
echo "$(date '+%H:%M:%S') pass1 done" >> "$DIR/pass1.log"
