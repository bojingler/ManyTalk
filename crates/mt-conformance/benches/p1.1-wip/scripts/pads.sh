#!/usr/bin/env bash
# E.2's environment-size check (RESULTS.md "Threats to validity": the environment's size): the
# command run once per environment size, the environment grown by one variable P11_PAD of 0 to
# 3 584 bytes in steps of 512, so the process's stack — and every `manytalk run` child's, which
# inherits the environment — starts at eight offsets. Run under measure.sh; each size's output in
# order on standard output, headed by its size.
#
#   pads.sh command ...
set -u
for pad in 0 512 1024 1536 2048 2560 3072 3584; do
  echo "=== P11_PAD $pad bytes"
  P11_PAD=$(printf '%*s' "$pad" '' | tr ' ' x) "$@"
done
