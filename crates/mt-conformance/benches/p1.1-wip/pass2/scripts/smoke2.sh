#!/usr/bin/env bash
# Smoke runs (no measurement) of the sections that read WS-A11.1's counters, on the merged tree:
# gc_costs' heap counters and serial section, sched_costs' horizon.
set -u
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
cd "$WT" || exit 2
cargo bench -p mt-conformance --bench gc_costs -- --quick --only heap,serial
echo "gc_costs exit $?"
cargo bench -p mt-conformance --bench sched_costs -- --quick --only horizon
echo "sched_costs exit $?"
