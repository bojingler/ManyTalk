#!/usr/bin/env bash
# Slice P1.1's second repeats on the M7.0 base: the first section of a bench run was marked again and
# again right after the bench built its image (the image's file freshly written), so the repeats pass
# the image the bench built before (`--image`, the same corpus); `tm_costs`' readers after another
# section; and the `Plain` loop's cross-check, this binary over C8.0's corpus (270a85f, built with it)
# against its own image, alternating. Usage: pass1c.sh [label ...] (all groups by default).
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
M=$DIR/measure.sh
REL=$WT/target/release
run() { # label limit -- command
  local label=$1 limit=$2
  shift 2
  "$M" "$label" "$limit" 5400 -- "$@"
  echo "$(date '+%H:%M:%S') $label exit $?" >> "$DIR/pass1.log"
}
labels=("$@")
sel() { [ ${#labels[@]} -eq 0 ] && return 0; for w in "${labels[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }
sel tm-readers2 && run tm-readers2 900 cargo bench -p mt-conformance --bench tm_costs -- --only ordinary,readers
sel sched-demo2 && run sched-demo2 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only futures-demo --image "$REL/sched-costs-kernel.mtimage"
sel sched-ctx2 && run sched-ctx2 2400 cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts --image "$REL/sched-costs-kernel.mtimage"
sel gc-heap2 && run gc-heap2 2400 cargo bench -p mt-conformance --bench gc_costs -- --runs 5 --only heap --image "$REL/gc-costs-kernel.mtimage"
sel plain-cross && run plain-cross 2400 cargo bench -p mt-conformance --bench tx_costs -- --only plain --image "$REL/tx-costs-kernel.mtimage" --base-manytalk "$REL/manytalk" --base-image "$DIR/c80.mtimage"
echo "$(date '+%H:%M:%S') pass1c done" >> "$DIR/pass1.log"
