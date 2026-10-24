#!/usr/bin/env bash
# The tag budget around a browser session (ADR-021 E.4 h; slice P1.1): a throw-away server on port
# 8799 over a fresh image, `RuntimeDiagnostics tagBudget` read through the WebSocket protocol, then
# tools/browser_check.py's legs in a loop (the default leg, --two-tabs, --regions, --attempts,
# --edit; headless Chrome on MT_DEVTOOLS_PORT=9345) until MINUTES have passed, the budget read
# again, the server stopped by its exact pid. The server's log holds the session token: it stays in
# this scratch directory and is never copied anywhere.
#
#   browser_session.sh [MINUTES]
set -u
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
WT=/Users/thiloschmid/dev/ManyTalk/.claude/worktrees/agent-a6f1cf3521c270865
BIN=$WT/target/release/manytalk
IMG=$DIR/serve-kernel.mtimage
LOG=$DIR/logs/browser-session.log
SERVE=$DIR/logs/serve-8799.private.log
minutes=${1:-10}
export MT_DEVTOOLS_PORT=9345
mkdir -p "$DIR/logs"
: > "$LOG"
"$BIN" build "$WT/corpus" -o "$IMG" > /dev/null || { echo "image build failed" >> "$LOG"; exit 1; }
"$BIN" serve --image "$IMG" --port 8799 < /dev/null > "$SERVE" 2>&1 &
pid=$!
echo "server pid $pid" >> "$LOG"
stop() { kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; echo "server $pid stopped $(date '+%H:%M:%S')" >> "$LOG"; }
trap stop EXIT
url=""
for _ in $(seq 1 60); do
  url=$(grep -o 'http://127.0.0.1:8799/?token=[0-9a-f]*' "$SERVE" | head -1)
  [ -n "$url" ] && break
  sleep 1
done
[ -n "$url" ] || { echo "the server did not come up" >> "$LOG"; exit 1; }
b0=$(python3 "$DIR/ws_eval.py" "$url" 'RuntimeDiagnostics tagBudget')
t0=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
echo "before: $b0 at $t0" >> "$LOG"
end=$((SECONDS + minutes * 60))
runs=0
while [ $SECONDS -lt $end ]; do
  for leg in default --two-tabs --regions --attempts --edit; do
    [ $SECONDS -ge $end ] && break
    flag=()
    [ "$leg" != default ] && flag=("$leg")
    perl -e 'alarm 300; exec @ARGV' python3 "$WT/tools/browser_check.py" ${flag[@]+"${flag[@]}"} "$url" "$DIR/logs/leg.png" > "$DIR/logs/leg.json" 2>&1
    status=$?
    runs=$((runs + 1))
    ok=$(grep -c '"ok": true' "$DIR/logs/leg.json")
    echo "$(date '+%H:%M:%S') leg $leg status $status ok-fields $ok" >> "$LOG"
  done
done
b1=$(python3 "$DIR/ws_eval.py" "$url" 'RuntimeDiagnostics tagBudget')
t1=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
echo "after: $b1 at $t1; legs run: $runs" >> "$LOG"
