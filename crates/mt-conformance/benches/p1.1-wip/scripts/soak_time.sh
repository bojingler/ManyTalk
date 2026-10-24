#!/usr/bin/env bash
# The stage-6 soak's selection over seeds 1..N under the parallel executor, as scripts/stage6-gate.sh
# runs its soak step (the filters read from the script), on a fresh image of the tree: its wall
# time per seed, the denominator of the soak's tag rate (ADR-021 E.4 h).
#   soak_time.sh N
set -u
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
seeds=${1:-100}
IMG=$DIR/soak-kernel.mtimage
"$WT/target/release/manytalk" build "$WT/corpus" -o "$IMG" > /dev/null
filters=()
while IFS= read -r f; do filters+=(--filter "$f"); done < <(
  awk '/^soak_filters=\(/{on=1; next} on && /^\)/{on=0} on' "$WT/scripts/stage6-gate.sh" |
  grep -o -- "--filter [^ ]*\|--filter '[^']*'" | sed -e "s/^--filter //" -e "s/^'//" -e "s/'$//")
echo "filters: ${#filters[@]}"
start=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
"$WT/target/release/manytalk" test --image "$IMG" --parallel --seeds "1..$seeds" "${filters[@]}" > "$DIR/logs/soak-tests.log" 2>&1
status=$?
end=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
tail -1 "$DIR/logs/soak-tests.log"
echo "status $status; wall $(echo "$end - $start" | bc) s over $seeds seeds"
