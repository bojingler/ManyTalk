#!/usr/bin/env bash
# 4ff745d's (pass 1's M7.0 base) release binary and its corpus image, rebuilt after the machine's
# restart wiped the scratch directory: the base of the `Plain` row's cross-check against the merged
# tree (tx_costs --base-manytalk/--base-image). The branch changes no runtime or corpus code, so
# this is pass 1's binary and image.
set -eu
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
SRC=$DIR/src-4ff745d
OUT=$DIR/base-4ff745d
rm -rf "$SRC"
mkdir -p "$SRC" "$OUT"
git -C "$WT" archive 4ff745d | tar -x -C "$SRC"
cd "$SRC"
CARGO_TARGET_DIR="$DIR/target-4ff745d" cargo build --release -p manytalk
cp "$DIR/target-4ff745d/release/manytalk" "$OUT/manytalk"
"$OUT/manytalk" --version
"$OUT/manytalk" build "$SRC/corpus" -o "$OUT/tx-costs-kernel.mtimage" > /dev/null
ls -la "$OUT"
