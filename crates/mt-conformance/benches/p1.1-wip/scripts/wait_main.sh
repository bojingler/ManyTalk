#!/usr/bin/env bash
# Waits (polling every 2 s, at most LIMIT seconds) until main moves past BASE; prints its log.
#   wait_main.sh BASE LIMIT
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
base=$1
limit=${2:-10800}
start=$SECONDS
while [ "$(git -C "$WT" rev-parse --short main)" = "$base" ]; do
  [ $((SECONDS - start)) -ge "$limit" ] && { echo "main still at $base after $limit s"; exit 1; }
  sleep 2
done
git -C "$WT" log main --oneline -5
