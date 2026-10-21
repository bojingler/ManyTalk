# ADR-019 D.8 and D.9: the commit clock and the §34.4 measurements (slice WS-T2.3)

The benches beside this file measure what ADR-019 D.8 and D.9 ask, over the real runtime: the
`tm` and `shared` modules of `mt-authority` on the real heap, the interpreter on the kernel image,
the release `manytalk` binary. They are std only, `harness = false`, and never run by `cargo test`
or `scripts/check.sh`, which only check that they compile.

| bench | measures | ADR-019 |
|---|---|---|
| `commit_clock` | 8-read/4-write commits with and without the tick: commits per second, aborts and read-version extensions per commit, the wasted work of aborted attempts, D.8's rule | D.8; D.9 "conflict recovery" (wasted work), "the stripes and the commit clock" |
| `tm_costs` | ordinary and transactional accesses per kind of location, commits by location, extensions by read-set size, reads at 1, 4 and 16 threads, the false-sharing probe | D.9 "conflict detection", "the stripes", the probe on the real layout |
| `tx_costs` | an empty transaction, undo-logged writes, shared accesses inside and outside attempts, an exported failure by size and the reserved failure, an internal retry by logged entry and discarded byte, the `Plain` loop against e4b4bfb | D.9 "rollback coverage", "conflict detection", "conflict recovery", "failure publication", C.1 |

## Method

- **Timing.** The spike's method as WS-T2.0 fixed it (`spikes/versioned-cell/RESULTS.md` (6),
  "Harness change"): the origin taken before the threads are spawned, the threads released together
  by a barrier, each stamping its own start and end, a parallel phase the span from the earliest
  start to the latest end; one warm-up and the median of the timed runs (7 by default). Where two
  variants are compared — with and without the tick, inside and outside an attempt, this build and
  e4b4bfb — their runs alternate.
- **Load.** Every section prints the one-minute load average before and after it and marks a
  section whose load exceeded 1.5; a marked section is repeated or reported as marked.
- **Image measurements** run through `manytalk run --eval` on an image built from `corpus/`; each
  doit times its own loop with `SystemClock monotonicMillis`, so process start and image load stay
  outside. A loop of `Transaction atomic: [ body ]` has a twin `[ body ] value`, the same block
  activation outside an attempt; the added cost per operation is the twins' difference less an
  empty transaction's per attempt.

## Commands

```
cargo bench -p mt-conformance --bench commit_clock
cargo bench -p mt-conformance --bench tm_costs
CARGO_PROFILE_BENCH_LTO=thin cargo bench -p mt-conformance --bench tm_costs -- --only ordinary,readers
cargo build --release -p manytalk
CARGO_TARGET_DIR=<dir>/fi-target cargo build --release --features fault-injection -p manytalk
git archive e4b4bfb | tar -x -C <dir>/e4b4bfb
(cd <dir>/e4b4bfb && CARGO_TARGET_DIR=<dir>/e4b4bfb-target cargo build --release -p manytalk)
<dir>/e4b4bfb-target/release/manytalk build <dir>/e4b4bfb/corpus -o <dir>/e4b4bfb.mtimage
cargo bench -p mt-conformance --bench tx_costs -- --fi-manytalk <dir>/fi-target/release/manytalk \
    --base-manytalk <dir>/e4b4bfb-target/release/manytalk --base-image <dir>/e4b4bfb.mtimage
```

`-- --quick` makes any of them a smoke run (workloads a sixteenth as long, three runs).

## Results

Measured in phase 2 of the slice, on a quiet machine: the tables, the load during each run and
D.8's decision follow here.
