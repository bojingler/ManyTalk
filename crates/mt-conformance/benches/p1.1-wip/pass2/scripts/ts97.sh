#!/usr/bin/env bash
# Diagnostic (no measurement): TaskSchedulingTest's tests run twice in one image under
# `manytalk run --workers 15`, each a Task of its own, as the soak composition runs them; a time
# limit of 40 s, the Transcript's lines show where a pass stops.
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
perl -e 'alarm 40; exec @ARGV' "$WT/target/release/manytalk" run --image "$WT/target/release/sched-costs-kernel.mtimage" --workers "${WORKERS:-15}" --eval "$(cat "$DIR/ts97.st")"
echo "exit $?"
