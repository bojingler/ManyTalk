#!/usr/bin/env bash
# Slice P1.1's verification (the brief's "Verify before you commit"): scripts/check.sh; both
# executors' suites on a fresh image of the tree (the counts against the base's); the
# fault-injection build's suites; `cargo bench --no-run`. Logs in logs/verify-*.log.
set -u
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
L=$DIR/logs
cd "$WT" || exit 2
tag=${1:-now}
echo "== check.sh"; perl -e 'alarm 3600; exec @ARGV' scripts/check.sh > "$L/verify-$tag-check.log" 2>&1; echo "check.sh exit $?"; tail -3 "$L/verify-$tag-check.log"
echo "== release build and benches"; cargo build --release -p manytalk > "$L/verify-$tag-build.log" 2>&1 && cargo bench -p mt-conformance --no-run >> "$L/verify-$tag-build.log" 2>&1; echo "build exit $?"
CARGO_TARGET_DIR="$DIR/fi-target" cargo build --release --features fault-injection -p manytalk >> "$L/verify-$tag-build.log" 2>&1; echo "fi build exit $?"
IMG=$DIR/verify-kernel.mtimage
"$WT/target/release/manytalk" build corpus -o "$IMG" > /dev/null; echo "image exit $?"
"$WT/target/release/manytalk" inspect "$IMG" > "$L/verify-$tag-inspect.log" 2>&1
grep -E 'layout|^classes|^methods|primitives|actors' "$L/verify-$tag-inspect.log" | head -8
echo "== suites"
perl -e 'alarm 1800; exec @ARGV' "$WT/target/release/manytalk" test --image "$IMG" > "$L/verify-$tag-ref.log" 2>&1; echo "reference exit $?"; grep -E '^[0-9]+ tests:' "$L/verify-$tag-ref.log"
perl -e 'alarm 1800; exec @ARGV' "$WT/target/release/manytalk" test --image "$IMG" --parallel > "$L/verify-$tag-par.log" 2>&1; echo "parallel exit $?"; grep -E '^[0-9]+ tests:' "$L/verify-$tag-par.log"
FIMG=$DIR/verify-fi-kernel.mtimage
"$DIR/fi-target/release/manytalk" build corpus -o "$FIMG" > /dev/null
perl -e 'alarm 1800; exec @ARGV' "$DIR/fi-target/release/manytalk" test --image "$FIMG" > "$L/verify-$tag-fi-ref.log" 2>&1; echo "fi reference exit $?"; grep -E '^[0-9]+ tests:' "$L/verify-$tag-fi-ref.log"
perl -e 'alarm 1800; exec @ARGV' "$DIR/fi-target/release/manytalk" test --image "$FIMG" --parallel > "$L/verify-$tag-fi-par.log" 2>&1; echo "fi parallel exit $?"; grep -E '^[0-9]+ tests:' "$L/verify-$tag-fi-par.log"
