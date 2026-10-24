#!/usr/bin/env bash
# Evaluate the Smalltalk doit in FILE with the worktree's release manytalk over the bench's image.
#   runst.sh FILE [run options ...]
set -u
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
file=$1
shift
"$WT/target/release/manytalk" run --image "${IMAGE:-$WT/target/release/gc-costs-kernel.mtimage}" "$@" --eval "$(cat "$file")"
