#!/usr/bin/env bash
# The release binary and the benches of the tree merged with main (slice P1.1's pass after WS-A11.1).
set -eu
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
cd "$WT"
cargo build --release -p manytalk
cargo bench -p mt-conformance --no-run
"$WT/target/release/manytalk" --version
"$WT/target/release/manytalk" build "$WT/corpus" -o "$WT/target/release/tx-costs-kernel.mtimage" > /dev/null
"$WT/target/release/manytalk" run --image "$WT/target/release/tx-costs-kernel.mtimage" --eval '{ RuntimeDiagnostics tagBudget size. RuntimeDiagnostics collections size }'
