#!/usr/bin/env bash
# Slice P1.1's repeats on the M7.0 base: the sections a CPU reading marked, and the rows that moved
# beyond noise measured over eight environment sizes (pads.sh; E.2). One group per hold of the lock.
# Usage: pass1b.sh [label ...] (all groups by default).
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
M=$DIR/measure.sh
P=$DIR/pads.sh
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
sel tm-readers && run tm-readers 900 cargo bench -p mt-conformance --bench tm_costs -- --only readers
sel tm-pads && run tm-pads 2400 "$P" cargo bench -p mt-conformance --bench tm_costs -- --runs 5 --only ordinary,transactional
sel tx-pads && run tx-pads 5400 "$P" cargo bench -p mt-conformance --bench tx_costs -- --runs 3 --only detection,failures,plain --fi-manytalk "$FI" --base-manytalk "$BASE" --base-image "$BASEIMG"
sel fam-b2 && run fam-b2 1800 cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only recovery,witness
sel scaling-pads && run scaling-pads 3600 "$P" cargo bench -p mt-conformance --bench family_costs -- --only scaling --workers 1
sel sched-demo && run sched-demo 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only futures-demo
sel sched-ctx && run sched-ctx 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts
sel gc && run gc 3600 cargo bench -p mt-conformance --bench gc_costs -- --runs 5 --only heap,roots,rate
echo "$(date '+%H:%M:%S') pass1b done" >> "$DIR/pass1.log"
