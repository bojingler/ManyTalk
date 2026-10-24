#!/usr/bin/env bash
# The other binaries tx_costs compares with (RESULTS.md "Commands"): this tree's release build with
# the feature fault-injection in a target directory of its own, and e4b4bfb's (ADR-019's base)
# release build with its image.
set -eu
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
cd "$WT"
CARGO_TARGET_DIR="$DIR/fi-target" cargo build --release --features fault-injection -p manytalk
"$DIR/fi-target/release/manytalk" --version
cd "$DIR/e4b4bfb"
CARGO_TARGET_DIR="$DIR/e4b4bfb-target" cargo build --release -p manytalk
"$DIR/e4b4bfb-target/release/manytalk" build "$DIR/e4b4bfb/corpus" -o "$DIR/e4b4bfb.mtimage" > /dev/null
ls -la "$DIR/e4b4bfb.mtimage"
