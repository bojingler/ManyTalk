#!/usr/bin/env bash
# Wait until FILE contains PATTERN (grep -E), polling every 2 s, at most SECONDS; exit 1 on timeout.
#   waitfor.sh FILE PATTERN SECONDS
f=$1; p=$2; limit=$3; start=$SECONDS
until grep -qE -- "$p" "$f" 2>/dev/null; do
  [ $((SECONDS - start)) -ge "$limit" ] && { echo "timeout after $limit s"; exit 1; }
  perl -e 'select(undef, undef, undef, 2)'
done
echo "found after $((SECONDS - start)) s"
