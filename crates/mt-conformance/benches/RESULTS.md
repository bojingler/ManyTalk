# ADR-019 D.8–D.9, ADR-020 Q, ADR-021 E: the commit clock and §34.4's measurements (WS-T2.3, WS-F4.3, WS-P1.1)

The benches beside this file measure what ADR-019 D.8 and D.9, ADR-020 Q and ADR-021 E ask, over
the real runtime: the `tm` and `shared` modules of `mt-authority` on the real heap, the interpreter
on the kernel image, the release `manytalk` binary. They are std only, `harness = false`, and never
run by `cargo test` or `scripts/check.sh`, which only check that they compile. ADR-020 Q's
measurements, closed child transactions, are the section "ADR-020 Q" below; the first pass of M7's
§34.4 baseline over every category of ADR-021 E.1 — the four benches rerun on the M7.0 base and the
two M7 adds — is the section "The §34.4 baseline, pass 1" after it.

| bench | measures | record |
|---|---|---|
| `commit_clock` | 8-read/4-write commits with and without the tick: commits per second, aborts and read-version extensions per commit, the wasted work of aborted attempts, D.8's rule | ADR-019 D.8; D.9 "conflict recovery" (wasted work), "the stripes and the commit clock" |
| `tm_costs` | ordinary and transactional accesses per kind of location, commits by location, extensions by read-set size, reads at 1, 4 and 16 threads, the false-sharing probe | ADR-019 D.9 "conflict detection", "the stripes", the probe on the real layout |
| `tx_costs` | an empty transaction, undo-logged writes, shared accesses inside and outside attempts, an exported failure by size and the reserved failure, an internal retry by logged entry and discarded byte, the `Plain` loop against e4b4bfb | ADR-019 D.9 "rollback coverage", "conflict detection", "conflict recovery", "failure publication", C.1 |
| `family_costs` | `atomicNested:` layers and their logged writes and discards, a member's overhead, a member's read path, re-executions and a doom, an establishment by contribution size, R_est's deduplication, the fold, a family extension, the witness, candidates parked at a preceding grant, relabels, discards and a member's first chunk, and G.5's program inside a transaction on 1 to 15 workers under windows 0 and 16 | ADR-020 Q.1, Q.2 |
| `sched_costs` | ADR-011's futures demo, request, task, future and fork round trips, what the creator pays to establish a child's context, a result's and a failure's publication, and the tags G.5's program, the futures demo and the stage-6 soak's selection issue (the tag budget's horizon) | ADR-021 E.1 "explicit scheduling overhead", "context establishment", "result and failure publication"; E.4 (h) |
| `gc_costs` | the collector's pause over live heaps of 10 MB to 1 GB at 1, 4 and 15 workers, against the root set at a burst's peak and after its release, collections against the allocation rate, the pauses' share of G.5's run | ADR-021 E.1 "garbage collection" (§29.1, D31) |

**The outcome.** D.8's rule keeps the tick: without it disjoint commits at 15 workers run 2.1 times
as fast, which the rule's first condition asks, but aborts plus read-version extensions per commit
rise by half on the 1 024-location mix, where its second allows a fifth. Neither variant stays
below 10 M commits per second, so per-cluster and per-region clocks are not considered. `tm::NoTick`
stays, measurable behind `mt-authority`'s feature `commit-no-tick`; keeping it costs the default
nothing (each clock is its own monomorphised commit).

## Method

- **Timing.** The spike's method as WS-T2.0 fixed it (`spikes/versioned-cell/RESULTS.md` (6),
  "Harness change"): the origin taken before the threads are spawned, the threads released together
  by a barrier, each stamping its own start and end, a parallel phase the span from the earliest
  start to the latest end; one warm-up and the median of 7 timed runs. Where two variants are
  compared — with and without the tick, inside and outside an attempt, this build and e4b4bfb —
  their runs alternate.
- **A quiet machine** has a total CPU usage below 5 % (the owner's definition): user + sys of the
  second sample of `top -l 2 -n 0 -s 2`. Every section reads it just before it and just after it,
  its own threads having ended, and prints it beside the one-minute load average; a section whose
  reading was 5 % or more is marked and was repeated. The load average is no measure of quiet here:
  on this macOS machine it stays near 3 when the CPU is 95 % idle, and it counts the bench's own
  15 workers.
- **The D.8 workload** is the spike's table (3) and WS-T2.0's (6d): a transaction reads 8 random
  locations, writes each of the first 4 back incremented and commits; an attempt that meets a
  conflict retries at once with fresh locations (the spike's convention, no backoff), keeping its
  age (A.1); a read-version extension is counted where a read raised the attempt's `rv`; the
  clock and every location are reset between runs. Ages come in blocks of 4 096 from a shared
  counter — the TM alone, as WS-T2.0 measured it — or, for comparison, one per attempt from a
  shared counter, as `atomicRun` draws attempt ids from `World::next_attempt_id`.
- **Image measurements** run through `manytalk run --eval` on an image built from `corpus/`; each
  doit times its own loop with `SystemClock monotonicMillis`, so process start and image load stay
  outside. A loop of `Transaction atomic: [ body ]` has a twin `[ body ] value`, the same block
  activation outside an attempt; the added cost per operation is the twins' difference less the
  empty transaction's per attempt. An internal retry is measured in-process, on the kernel image
  booted as `tm_support::ExecSession` boots it, by timing `Interpreter::retry_attempt` and the steps
  to the next attempt's entry on a process stepped to a known state of its logs.

## Machine and runs

Apple M4 Max, 16 cores (12 performance, 4 efficiency), macOS 27 (Darwin 27.0.0); rustc 1.99.1;
the `bench` profile (release: `opt-level = 3`, no LTO, 16 codegen units) unless stated. The tree:
the slice merged with `main` at 78b3f1b — M5 complete, WS-A9.4, WS-X1.2, WS-E6.2, WS-D5's round 2
and WS-K4 in —, measured on 2026-10-21 from 12:13 to 13:37 with no other agent running; the
owner's monitors (`macmon`, `powermetrics`, Activity Monitor) and the agent's own process ran
throughout, and macOS's own daemons woke now and then (below).

Every section's CPU usage (user + sys, `top`) before and after it, and the one-minute load
average; **bold** marks a reading of 5 % or more. A marked section was repeated and its tables come
from a quiet repeat, except where every repeat was marked too (said where it applies). The first
three `commit_clock` runs predate the CPU rule and were bracketed by the load and by the other
processes' share of the CPU (`ps`), given here in per cent of the machine.

| start | bench | section | CPU before / after, % | load before / after | tables from it |
|---|---|---|---|---|---|
| 12:13 | `commit_clock` run 1 | cells, ages in blocks | other processes 3.6 / 1.0 | 1.02 / 4.49 | reproducibility |
| 12:34 | `commit_clock` | cells, one id per attempt | other processes 1.9 / 2.3 | 1.39 / 6.20 | reproducibility |
| 12:40 | `commit_clock` | stripes, ages in blocks | other processes 1.9 / 4.0 | 1.47 / 4.61 | reproducibility |
| 12:43 | `commit_clock` run 2 | cells, ages in blocks | 4.4 / 3.9 | 3.32 / 5.59 | D.8 |
| | | cells, one id per attempt | 3.5 / 3.7 | 5.22 / 6.51 | D.8 |
| | | stripes, ages in blocks | 4.2 / **8.5** | 6.07 / 7.49 | repeated |
| 12:45 | `tm_costs` | ordinary | 3.9 / **5.6** | 7.13 / 6.72 | repeated |
| | | transactional | 5.0 (below 5 before rounding) / 4.5 | 6.50 / 5.28 | repeated |
| | | readers | 3.1 / 3.7 | 4.94 / 7.27 | D.9 |
| | | false sharing | 4.5 / 3.8 | 6.77 / 8.69 | D.9 |
| | | fixtures | 4.0 / 4.3 | 8.24 / 7.90 | D.9 |
| 12:46 | `tm_costs`, thin LTO | ordinary | 3.6 / 4.2 | 7.50 / 7.22 | LTO |
| | | transactional | 4.3 / **5.0** | 6.88 / 5.88 | repeated |
| | | readers | 4.1 / **5.4** | 5.88 / 9.21 | repeated |
| 12:47 | `commit_clock`, thin LTO | cells | **5.2** / 3.9 | 8.02 / 9.17 | repeated |
| | | stripes | 4.0 / 3.9 | 8.51 / 9.23 | LTO |
| 12:48 | `tx_costs` | rollback | 4.0 / 4.0 | 9.21 / 5.12 | D.9 |
| | | detection | 3.9 / **12.1** | 5.03 / 2.96 | repeated |
| | | failures | **22.4** / 3.4 | 2.96 / 3.07 | repeated |
| | | retry | 3.5 / 4.2 | 2.99 / 2.99 | D.9 |
| | | plain | 4.4 / 3.5 | 2.91 / 3.92 | D.9 |
| 12:51 | `commit_clock` run 3 | all three | **24.1–25.2** | 4.41 / 13.42 | reproducibility (marked) |
| 13:19 | `tx_costs` | rollback, detection, failures | **4.8 / 15.3**, **14.8** / 3.7, **5.2 / 5.2** | 17.3 / 3.1 | detection's range |
| 13:21 | `tm_costs` | ordinary, transactional | 4.0 / 4.1, 4.0 / 3.7 | 2.98 / 2.79 | D.9 |
| 13:22 | `tm_costs`, thin LTO | transactional, readers | 3.8 / **5.0**, 4.3 / 3.6 | 2.52 / 5.44 | LTO (readers) |
| 13:23 | `commit_clock`, thin LTO | cells | 4.5 / 3.6 | 5.06 / 5.23 | LTO |
| 13:23 | `commit_clock` run 4 | all three | **8.4** / 4.0, 4.9 / **5.1**, 4.1 / **5.0** | 4.81 / 10.64 | reproducibility (marked) |
| 13:25 | `commit_clock` | stripes | 4.5 / 4.4 | 5.92 / 8.66 | D.8 (stripes) |
| 13:26 | `tm_costs`, thin LTO | transactional | **5.9** / 4.0 | 7.60 / 6.41 | — |
| 13:27 | `tx_costs` | rollback, detection, failures | **5.4** / 4.4, 4.9 / **10.8**, **10.6 / 10.2** | 5.57 / 2.79 | detection's range |
| 13:30 | `tm_costs`, thin LTO | transactional | 4.4 / **25.1** | 2.34 / 3.27 | LTO (transactional, marked) |
| 13:31 | `tx_costs` | rollback, detection, failures | 4.0 / **12.5**, **42.0** / 4.5, 4.1 / 4.4 | 3.26 / 3.43 | D.9 (failures), detection's range |
| 13:36 | `tx_costs` | retry, plain | 4.9 / **5.3**, 4.0 / **5.3** | 1.83 / 2.26 | reproducibility (marked) |

From 12:50 to 13:18 macOS's `mediaanalysisd` held about 3.3 cores (a fifth of the machine's CPU),
which marked the later sections of the 12:48 `tx_costs` run and every section of `commit_clock`
run 3; after it, `signpost_reporter`, `corespotlightd` and `WindowServer` woke in bursts of one
core or more. Two measurements stayed marked through four runs each — the image-level detection
loops and the thin-LTO build's transactional costs —; their runs agree within their noise, and
they are given as marked.

## D.8: the commit clock

### The rule's table: `SharedStorage` cells, ages in blocks (the TM alone)

Run 2 (12:43, CPU 4.4 % before and 3.9 % after); commits per second are the median run's,
aborts and extensions per commit the totals over the seven timed runs.

| workload | workers | tick, M commits/s | no-tick, M commits/s | no-tick / tick | aborts per commit, tick / no-tick | extensions per commit, tick / no-tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|---:|---:|
| disjoint | 1 | 2.60 | 2.52 | 0.97 | 0 / 0 | 0 / 0.141 | 0 / 0.141 |
| disjoint | 4 | 9.37 | 9.92 | 1.06 | 0 / 0 | 0 / 0.080 | 0 / 0.080 |
| disjoint | 8 | 13.42 | 18.03 | 1.34 | 0 / 0 | 0 / 0.063 | 0 / 0.063 |
| **disjoint** | **15** | **13.23** | **27.67** | **2.09** | 0 / 0 | 0 / 0.053 | 0 / 0.053 |
| 1M | 1 | 2.37 | 2.33 | 0.98 | 0 / 0 | 0 / 0.004 | 0 / 0.004 |
| 1M | 15 | 12.12 | 17.18 | 1.42 | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1024 | 1 | 2.59 | 2.56 | 0.99 | 0 / 0 | 0 / 0.141 | 0 / 0.141 |
| 1024 | 4 | 7.47 | 7.80 | 1.04 | 0.052 / 0.053 | 0.033 / 0.179 | 0.085 / 0.232 (+173 %) |
| 1024 | 8 | 7.90 | 8.65 | 1.09 | 0.113 / 0.111 | 0.067 / 0.228 | 0.179 / 0.339 (+89 %) |
| **1024** | **15** | 8.15 | 9.98 | 1.22 | 0.221 / 0.221 | 0.134 / 0.315 | **0.355 / 0.536 (+51 %)** |
| 64 | 4 | 3.56 | 3.69 | 1.04 | 0.854 / 0.852 | 0.263 / 1.019 | 1.117 / 1.871 (+68 %) |
| 64 | 8 | 2.10 | 2.25 | 1.07 | 1.702 / 1.677 | 0.532 / 1.351 | 2.234 / 3.028 (+36 %) |
| 64 | 15 | 1.41 | 1.60 | 1.13 | 3.502 / 3.417 | 0.885 / 2.000 | 4.387 / 5.418 (+23 %) |

Run 1 (12:13, before the quiet rule was defined by the CPU usage: load 1.02, the other processes
0.57 cores, about 3.6 % of the machine) gave the same within 3 %: disjoint at 15 workers 13.00
against 27.03 M commits/s (×2.08), the 1 024-location mix at 15 workers 0.354 against 0.536
aborts plus extensions per commit (+51 %). Two later runs, both marked, agree as well: run 3
(12:51, under `mediaanalysisd`) ×2.04 and +53 %, run 4 (13:23, CPU 8.4 % before) ×2.06 and +52 %.

**D.8's rule.** It adopts no-tick when no-tick (a) at least doubles the disjoint aggregate commit
rate at 15 workers and (b) raises aborts plus extensions per commit by at most 20 % on the
1 024-location mix. (a) holds narrowly (×2.08 and ×2.09); (b) fails at every worker count that
contends (+51 % at 15 workers, +89 % at 8, +173 % at 4). **The tick stays.** The best rates are
13.4 M commits/s with the tick and 27.7 M without, both above 10 M, so per-cluster and per-region
clocks are not considered.

**Why the extensions.** Aborts per commit are the same with and without the tick (0.221 at 15
workers on the 1 024-location mix, and their reasons too: validation failures 0.16, older holders
0.04, invalidated reads 0.02); what rises is the read-version extensions, 0.134 to 0.315 per commit.
Without the tick a commit releases its orecs at `max(GVC, v) + 1` while the clock stays, so a new
attempt's `rv := GVC` lies below every version committed since the clock last moved, and its first
read of such a location must extend — sample the clock with `fetch_max`, revalidate its read set,
recheck — where the ticking clock would have covered it. Single-threaded the extension rate is the
chance that a read meets a location written since (0.141 per commit at 1 024 locations, 0.536 at
64). The extension's `fetch_max` and revalidation replace the commit's `fetch_add`: no-tick commits
run faster wherever the clock's line is contended (×1.07–2.09 at 8 and 15 workers), but each
extension revalidates the attempt's read set, and that conflict-detection work is what the rule's
second condition bounds.

### Ages from one shared counter per attempt (as `atomicRun` draws attempt ids)

Run 2 (CPU 3.5 % before, 3.7 % after; a separate run at 12:34 agrees within 2 %):

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| disjoint | 8 | 12.43 | 14.01 | 1.13 | 0 / 0.060 |
| disjoint | 15 | 12.36 | 15.69 | 1.27 | 0 / 0.041 |
| 1M | 15 | 11.30 | 13.47 | 1.19 | 0.000 / 0.005 |
| 1024 | 15 | 7.88 | 9.23 | 1.17 | 0.343 / 0.496 (+44 %) |
| 64 | 15 | 1.42 | 1.60 | 1.13 | 4.298 / 5.260 (+22 %) |

The runtime's own read-modify-write per attempt, `World::next_attempt_id`'s `fetch_add` on one
shared line, caps what no-tick gains: ×1.27 instead of ×2.09 on disjoint commits at 15 workers. A
no-tick clock would pay only with attempt ids drawn per worker (blocks of a shared counter, as the
first table's ages are).

### Region-0 slots under their stripes (D.1's stripes and D.8's clock)

The same workloads over the slots of region-0 objects, each location under its stripe of the
session's 2^18 (the repeat at 13:25, CPU 4.5 % before, 4.4 % after; runs at 12:40 and 12:43 agree
within 4 %):

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| disjoint | 1 | 4.61 | 4.54 | 0.98 | 0 / 0.141 |
| disjoint | 8 | 14.24 | 23.70 | 1.67 | 0 / 0.067 |
| disjoint | 15 | 13.06 | 36.15 | 2.77 | 0.000 / 0.055 |
| 1M | 15 | 11.63 | 17.35 | 1.49 | 0.002 / 0.010 |
| 1024 | 4 | 10.40 | 11.67 | 1.12 | 0.082 / 0.228 (+179 %) |
| 1024 | 15 | 7.59 | 9.09 | 1.20 | 0.337 / 0.495 (+47 %) |
| 64 | 15 | 1.08 | 1.25 | 1.16 | 4.736 / 5.575 (+18 %) |

Stripes give the same verdict — no-tick gains ×2.8 on disjoint commits at 15 workers and raises
the 1 024-location mix's aborts plus extensions by 47 % — and the same 13 M commits/s ceiling with
the tick: a striped location's cheaper read raises the single-threaded rate (4.6 M/s against 2.6),
not the ticking clock's bound. Disjoint workers' stripes can collide — each 1 024-slot object takes
1 024 consecutive stripes from a start its identity hash chooses —, which shows as the 0.001
aborts per commit of disjoint stripes at 15 workers in the 12:43 run: false conflicts, which
§16.7.1 permits.

### Single-threaded and with thin LTO

An 8-read/4-write commit costs about 385 ns over cells and 217 ns over stripes single-threaded (2.60
and 4.61 M commits/s): a cell's versioned read costs twice a stripe's on the real runtime
(`tm_costs` below), the reverse of the spike's model (0.91 ns for the inline cell against 1.26 for
a stripe, its (6a)), because the real cell's read re-checks the storage's layout through the
heap's accessors. A thin-LTO build (13:23, CPU 4.5 %
before, 3.6 % after, for cells; 12:47, 4.0 % and 3.9 %, for stripes) raises the single-threaded
rates to 3.17 and 5.08 M/s (+22 % and +10 %) and leaves the clock-bound rate with the tick at 15
workers where it was (13.4 and 13.0 M/s); without the tick it reaches 32.2 and 36.1 M/s. D.8's
verdict does not change under LTO: ×2.41 on disjoint cells at 15 workers, +51 % aborts plus
extensions on the 1 024-location mix.

## D.9: the §34.4 measurements

### Rollback coverage of owner-only storage (C.2–C.4)

`tx_costs`, loops through `manytalk run` (12:48, CPU 4.0 % before and after); outside, the loop's
own cost per operation; inside, what `Transaction atomic:` adds to it.

| measurement | attempts × operations | outside, ns per operation | added inside, ns per operation |
|---|---:|---:|---:|
| an empty transaction, `Transaction atomic: [ k ]` against `[ k ] value`: the entry checkpoint, two mode switches, the read-only commit (per attempt) | 400 000 × 1 | 140 | 1 003 |
| an owned read, `a at: i` (nothing to instrument) | 3 000 × 1 000 | 311 | 8.7 |
| an owned write, first in the attempt (undo-logged) | 3 000 × 1 000 | 360 | 10.3 |
| an owned write, repeated (the undo filter's hit) | 3 000 × 1 000 | 350 | 8.3 |

Inside an attempt every iteration of these loops pays the 8.7 ns the read shows — the code-epoch
comparison at each backward jump (B.10) and the chunks' attach and detach per quantum (B.8) —, so
the undo log itself adds 1–2 ns to a first write (1.6 here, 1.0 in the marked 13:31 run) and
nothing measurable to a repeated one.
Replaying the log costs 3.1 ns per entry (the retry below). The entry checkpoint and the mode
switches are measured together, as the empty transaction's 1.0 µs.

### Conflict detection on shared storage (D.2–D.5)

`tm_costs`, single-threaded over 1 024 L1-resident locations of each kind. Ordinary accesses
(D.2; the repeat at 13:21, CPU 4.0 % before, 4.1 % after), ns per access, the loop's index
generation included:

| access | read | write |
|---|---:|---:|
| the loop alone | 2.14 | 2.14 |
| the heap's relaxed accessor (`slot`, `set_slot`): an owned slot | 3.83 | 3.88 |
| the heap's SeqCst accessor (`slot_seqcst`, `set_slot_seqcst`): round 1's region-0 access | 3.78 | 3.88 |
| a `var` binding under its inline `OREC` (`plain_read`, `plain_write`) | 9.75 | 9.24 |
| a `SharedStorage` cell under its inline orec | 19.24 | 26.70 |
| a region-0 slot under its stripe | 8.91 | 9.19 |

Transactional accesses (D.3–D.5; the same run, CPU 4.0 % before, 3.7 % after), ns:

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an attempt's begin and read-only commit | 4.07 | 5.09 | 3.88 |
| a read with its read-set entry (64 per attempt) | 23.11 | 13.20 | 11.68 |
| a re-read of a recorded location (the dedup filter) | 22.56 | 9.62 | 9.36 |
| a redo write (8 per attempt) | 15.37 | 9.85 | 8.83 |
| a redo write (64 per attempt: through the index) | 15.88 | 13.39 | 15.01 |
| a rewrite of a buffered location | 11.87 | 6.01 | 5.81 |
| a commit of one written location: lock, tick, validate, write back, release | 20.08 | 16.67 | 14.08 |
| the same without the tick (`NoTick`) | 18.88 | 15.63 | 13.48 |
| a commit, per further written location (4 to 16) | 16.62 | 12.52 | 10.35 |
| a commit, per read location validated (0 to 64) | 4.66 | 4.57 | 1.83 |
| a read-version extension at a read set of 1 | 10.08 | 11.62 | 6.48 |
| a read-version extension at a read set of 8 | 34.47 | 38.15 | 15.94 |
| a read-version extension at a read set of 64 | 308.92 | 242.02 | 123.30 |

A transactional read costs 2.8–3.9 ns more than the ordinary one: its read-set entry. A cell costs
twice a binding or a stripe in both modes, because its versioned read re-checks the storage's
layout through the heap's out-of-line accessors (`cell_ok`, `load_cell`) where a binding's and a
stripe's find their words once (`pointer_body`). An uncontended tick costs 0.6–1.2 ns of a commit.
An extension revalidates the whole read set: 3.6–4.9 ns per entry over cells and bindings, whose
orecs are read through the heap's accessors, 1.9 ns over stripes, read straight from the table.

At the image level (`tx_costs`, loops of 2 000 attempts × 1 000 operations through `manytalk
run`), ns added per operation inside `Transaction atomic:`, less the empty transaction's share. All
four runs (12:48, 13:19, 13:27, 13:31) were marked — a burst of another process at a bracket each
time, 10.8 to 42 % —; they agree within the loops' noise (±5 ns of some 700 ms), and the table
gives their median and range:

| operation (the loop's own cost outside, ns) | added inside, median (range), ns |
|---|---:|
| a `SharedStorage` read, `s at: i` (231): the read-set entry | 17.8 (15.5–19.0) |
| a `SharedStorage` write, `s at: i put: k` (366): the redo entry and its share of a commit of 1 000 locations | 20.8 (13.5–22.5) |
| a `var` class variable read in a class method (341) | 10.0 (10.0–10.5) |
| a `var` class variable write, one location rewritten and committed (368) | 5.5 (−3.5–9.5) |
| a class-side `var` slot read, a stripe (345) | 6.8 (5.5–7.5) |
| a class-side `var` slot write, one location rewritten and committed (426) | −1.0 (−7.0–7.0) |

Less the 8.7 ns every loop iteration pays inside an attempt (the owned read above), a cell's
transactional read costs about 9 ns more than its ordinary one in a running program and a buffered
write with its commit about 12 ns more; a `var` binding's or a class-side slot's read costs within
2 ns of its ordinary versioned read, and rewriting one buffered location costs less than the
ordinary write's lock and release.

### Conflict recovery (B.6)

An internal retry, in-process (12:51, CPU 3.5 % before, 4.2 % after): a process stepped until
its attempt holds the logs of the first column, then `Interpreter::retry_attempt` timed — the
frames above the boundary dropped, the undo log replayed, the read set and redo buffer dropped,
the chunks discarded —, then the steps to the next attempt's entry (the retry point, the
backoff's yields, the entry checkpoint); medians of 15 retries.

| the attempt's logs | rollback, µs | re-entry, µs |
|---|---:|---:|
| 1 undo entry | 0.12 | 0.79 |
| 101 undo entries | 0.42 | 0.79 |
| 1 001 undo entries | 3.21 | 0.88 |
| 10 001 undo entries | 31.33 | 0.96 |
| 1 undo entry, 8 KiB allocated in the attempt | 0.12 | 0.83 |
| 1 undo entry, 128 KiB allocated | 0.12 | 0.79 |
| 1 undo entry, 1 MiB allocated | 0.12 | 0.79 |
| 1 undo entry, 1 000 cells read and written (read set and redo buffer of 1 000) | 0.25 | 0.88 |

A retry costs 0.12 µs plus 3.1 ns per undo entry replayed and 0.13 ns per read-set and redo entry
dropped; the discarded bytes cost nothing, since a discard marks the attempt's chunks and the next
collection reclaims them. The re-entry, 0.8–1.0 µs, includes 64 backoff yields (the later samples
are the sixth and later consecutive retries; B.9's backoff is min(2^k, 64) yields).

The wasted work per committed attempt in D.8's contended mixes (`commit_clock` run 2, cells, ages
in blocks; the reads and writes of attempts that then aborted, per commit):

| mix | workers | tick: reads, writes | no-tick: reads, writes |
|---|---:|---:|---:|
| 1 024 locations | 4 | 0.42, 0.21 | 0.42, 0.20 |
| 1 024 locations | 8 | 0.89, 0.44 | 0.87, 0.41 |
| 1 024 locations | 15 | 1.72, 0.82 | 1.70, 0.79 |
| 64 locations | 4 | 6.6, 3.1 | 6.5, 2.9 |
| 64 locations | 8 | 12.5, 5.4 | 11.8, 4.8 |
| 64 locations | 15 | 24.6, 9.7 | 22.4, 7.9 |

At 15 workers a committed transaction over 1 024 shared locations throws away a fifth of an
attempt (1.7 of its 8 reads, 0.8 of its 4 writes), over 64 about three attempts.

### Failure publication (L.3–L.7)

An exception signalled inside `Transaction atomic:` and handled outside it — the boundary's
encoding in the attempt's view, the rollback, the reconstruction after it and its signal (L.3–L.4)
— against the same exception signalled and handled outside an attempt; 20 000 failures per loop
(13:31's repeat, CPU 4.1 % before, 4.4 % after; the three runs before it, marked, agree within
0.6 µs):

| failure | outside, µs | inside, µs | added beyond the empty transaction, µs |
|---|---:|---:|---:|
| `Error signal: 'boundary'` (typed, `messageText`) | 1.90 | 16.45 | 13.6 |
| `ConformancePayloadFailure`, a value (`1 -> 2`, built in the attempt) and an empty bounded sequence | 3.35 | 20.15 | 15.8 |
| the same with a bounded sequence of 64 elements | 3.35 | 20.75 | 16.4 |
| the same with 1 024 elements (the reporting limit) | 3.35 | 36.75 | 32.4 |

An exported failure costs about 14–16 µs at the boundary, and its size adds 16 ns per element of a
bounded sequence encoded and reconstructed. **The reserved failure** (L.7), measured with a release
build of the feature `fault-injection` — every abort under `RuntimeFaultInjection failAt:
#duringFailureEncoding class: #reporting operation: #failureEncode nth: 1`, so that the encoding's
first allocation fails and the receiving domain gets the reserved `TransactionFailure` with
`#encodingExhaustion` —, costs 15.25 µs against 17.25 µs for the same abort under a governor that
never fires: 2.0 µs less than a normal export, whose description it does not allocate.

### The stripes and the commit clock (D.1, D.8)

`tm_costs`, reads in the spike's global-binding pattern (1 000 locations, one write per 10 000
reads) and 16 readers of one location, ns per operation per thread (the 12:45 run, CPU 3.1 % before,
3.7 % after):

| locations | 1 thread | 4 threads | 16 threads | 16 readers of one location |
|---|---:|---:|---:|---:|
| 1 000 bindings' `VALUE`, one SeqCst load (round 1's read) | 4.99 | 6.42 | 23.44 | 10.02 |
| 1 000 `var` bindings, inline `OREC` | 7.02 | 9.16 | 27.54 | 12.41 |
| 125 region-0 objects × 8 slots, stripes (class-side state) | 7.13 | 7.47 | 14.45 | 14.18 |
| 1 000 `SharedStorage` cells | 19.82 | 20.45 | 39.35 | 38.69 |

Against round 1's single sequentially consistent load the protocol adds 2.0 ns to a binding's read
and 2.1 ns to a stripe's single-threaded in this loop (6.0 and 5.1 ns in the first table's), and
2.4 and 4.2 ns per thread with 16 readers of one location: above D.1's budget (1 ns, 2 ns), as
WS-T2.2 found, and single-threaded mostly the heap's out-of-line accessors, which a thin-LTO build
halves (below). With 16 threads over 1 000 locations the slowest worker, on an efficiency core,
sets the span (WS-T2.0's (6c'')); the bindings are as slow there without the protocol (the SeqCst
row), so what makes the stripes faster is the footprint — 125 objects of 80 bytes against 1 000 of
40 —, not the orecs. D.8's clock over stripes is the section "Region-0 slots under their stripes"
above.

### WS-T2.0's false-sharing probe on the real layout

T writers, each writing a location of its own with the ordinary protocol (`plain_write`), ns per
write per thread (12:46, CPU 4.5 % before, 3.8 % after):

| layout (2^18 stripes) | 1 | 2 | 4 | 8 | 15 |
|---|---:|---:|---:|---:|---:|
| `var` bindings allocated one after the other (the image builder's layout, 40 bytes each) | 7.6 | 55.1 | 47.5 | 106.3 | 158.5 |
| `var` bindings each on lines of their own | 6.7 | 6.9 | 7.5 | 7.6 | 12.2 |
| one class's neighbouring class-side `var` slots (values and stripes neighbours) | 7.2 | 97.8 | 121.1 | 354.2 | 1 536.7 |
| one slot of separate objects (private value lines, stripes apart) | 7.2 | 7.3 | 7.4 | 8.0 | 12.9 |

And on the kernel image's own fixtures, booted in-process (CPU 4.0 % before, 4.3 % after): the
three `var` class variables of `TransactionRegionZeroBindings` lie 40 bytes apart, and three
writers pay 69.1 ns per write against 7.5 for one; the three class-side `var` slots of
`TransactionRegionZeroClassSide` (slots 16 to 18) cost 129.9 ns against 7.8. **False sharing shows
on the real layout, as WS-T2.0's model found**: neighbouring bindings and a class's neighbouring
class-side slots that several processes write pay 7 to 200 times a private write. No kernel
class declares `var` class-side state — only the fixtures of `Kernel-Tests` and the conformance
packages do —, so no corpus workload writes such neighbours from several processes, and D.1's
padding stays unbuilt.

### The `Plain` path (C.1)

C.1's dispatch-bound loop (`tx_costs`' `PLAIN`: one million iterations of `at:put:` and `at:`
primitives, `max:`, `OrderedCollection` sends and their instance-variable bytecodes) through
`manytalk run`, seven runs of each build alternating (12:50, CPU 4.4 % before, 3.5 % after):

| build | runs, ms | median, ms |
|---|---|---:|
| this slice, merged with 78b3f1b | 3 458, 3 511, 3 531, 3 496, 3 508, 3 474, 3 478 | 3 496 |
| e4b4bfb (ADR-019's base), release build in its own target directory | 3 489, 3 511, 3 464, 3 446, 3 492, 3 441, 3 468 | 3 468 |

+0.8 %. A second pair of seven runs at 13:36 (marked: CPU 5.3 % after) gave 3 518 against
3 479 ms, +1.1 %, the retry's figures within 0.1 µs of the table above. Each build's runs spread
about ±1 %, so M5's `Plain` path is within that noise of e4b4bfb's — as each slice measured it
against its own base (M5.0 −0.7 %, WS-T2.2 −1.0 %, WS-A9.3 +0.7 %) — and costs at most 1 % more.

## Cross-crate inlining: a thin-LTO build, measured, not adopted

WS-T2.2 found a read's cost dominated by the heap's accessors, which no crate outside `mt-heap`
inlines: `SharedHeap::slot`, `pointer_body` and their kin are `#[inline]`, but the object lookup
behind them (`Space::shape_at`) is not, and the workspace has no LTO. The same benches built with
`CARGO_PROFILE_BENCH_LTO=thin` (in a target directory of their own) measure what cross-crate
inlining would gain; nothing of it is adopted — that is for M5's close.

| measure | release | thin LTO | change |
|---|---:|---:|---:|
| the heap's relaxed accessor, read (ns) | 3.83 | 2.36 | −38 % |
| the heap's SeqCst accessor, read (ns) | 3.78 | 2.40 | −37 % |
| a `var` binding, ordinary read / write (ns) | 9.75 / 9.24 | 5.03 / 7.55 | −48 % / −18 % |
| a region-0 slot (stripe), ordinary read / write (ns) | 8.91 / 9.19 | 5.48 / 7.62 | −38 % / −17 % |
| a `SharedStorage` cell, ordinary read / write (ns) | 19.24 / 26.70 | 16.83 / 21.33 | −13 % / −20 % |
| 16 readers of one `var` binding, per thread (ns) | 12.41 | 10.30 | −17 % |
| 16 readers of one stripe, per thread (ns) | 14.18 | 11.09 | −22 % |
| a transactional read with its read-set entry, cell / binding / stripe (ns) | 23.11 / 13.20 / 11.68 | 20.54 / 12.42 / 10.29 | −11 % / −6 % / −12 % |
| a commit of one written location, cell / binding / stripe (ns) | 20.08 / 16.67 / 14.08 | 15.60 / 12.05 / 13.26 | −22 % / −28 % / −6 % |
| 8-read/4-write commits, one worker, cells / stripes (M/s) | 2.60 / 4.61 | 3.17 / 5.08 | +22 % / +10 % |
| disjoint commits at 15 workers with the tick, cells (M/s) | 13.23 | 13.37 | +1 % |

The ordinary rows are 12:46's thin-LTO run (CPU 3.6 % before, 4.2 % after) against the 13:21
repeat, the readers 13:22's (4.3 %, 3.6 %) against 12:45's, the commits per second 13:23's and
12:47's (quiet) against 12:43's and 13:25's; the transactional rows' LTO run (13:30) and its three
repeats were all marked — CPU 5.0 to 25 % at a bracket — and agree within 8 %. With LTO the
protocol adds 2.6 ns to a binding's read and 3.1 ns to a stripe's over the heap's SeqCst load —
still above D.1's 1 ns —, 3.3 and 4.1 ns per thread with 16 readers of one location against
round 1's 6.97 ns load. Commits that the clock bounds do not move: inlining cheapens each access,
not the shared tick.

## ADR-020 Q: closed child transactions (slice WS-F4.3)

`family_costs` measures what ADR-020 Q.1 lists and Q.2 reports, on part 1's tree of WS-F4.3
(cf05b81: the relabel merges instead of sorting) with part 1's release binary and its image, whose
code is byte-identical to the tree's. No target depends on these numbers: the owner sets M6's
scaling target after them (D35, question 7).

**Method.** As above, with two additions: the measuring lock — each group of sections ran while
WS-F4.3 held a lock file that kept the other agent's builds and tests from starting, from a quiet
reading (below 5 %) taken after the lock was held —, and medians of 5 (`--runs 5`), G.5's scaling
rows medians of 3 as ADR-018 G.5 has them. Every image-level row is a doit timing itself with
`SystemClock monotonicMillis`, the operations of a row alternating run by run; the read path's
rows run over eight environment sizes (the threat below). The in-process sections boot the
kernel image as `tm_support::ExecSession` does, or drive `tm` and the heap directly.

**Machine and runs.** The M4 Max above, rustc 1.99.1, the `bench` profile; 2026-10-22, 22:55 to
23:40, the other agents starting no build or test while the lock was held. Each group's quiet
reading (the lock's, taken after the lock was held) and the bench's own readings before and after
each section:

| start | group | quiet reading | sections: CPU before / after, % | tables from it |
|---|---|---:|---|---|
| 22:55 | `scaling`, first set | 3.3 | **4.9 / 6.3** | agreement (within 8 %) |
| 23:00 | `conflict` with K = 100 000 | 4.5 | — | none: one worker passed the step budget |
| 23:00 | `layers`, `members`, `reads` | 3.9 | 3.5 / 3.0, 3.0 / 2.8, 2.7 / 2.8 | `layers`, `members` |
| 23:01 | `recovery`, `acceptor`, `witness`, `heap` | 3.4 | 3.6 / 2.7, **8.0** / 2.7, 3.4 / 2.7, 2.9 / 2.9 | `recovery`, `witness`, `heap` |
| 23:09 | `conflict` (K = 50 000) | 4.0 | 3.6 / 2.7 | `conflict` |
| 23:10 | `reads` over eight environments, `parks` with 10 000 members | 4.9 | 3.2 / 2.9; `parks` stopped (its setup, below) | `reads` |
| 23:21 | `acceptor` | 3.0 | 2.9 / 3.2 | `acceptor` |
| 23:21 | `scaling`, second set | 3.6 | 3.0 / 2.9 | `scaling` |
| 23:26 | profiles of 1 µs bodies (macOS `sample`) | 3.7 | — | the scaling section's profile |
| 23:27 | `parks`, 2 000 members, a first form of its table | 3.1 | 3.4 / 4.5 | agreement |
| 23:36 | `parks` | 3.5 | 4.7 / 3.1 | `parks` |

### Scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`

`scaling` (second set, CPU 3.0 % before, 2.9 % after): G.5's program with the operation inside
`Transaction atomic:` under window 0 (M6a's serial readiness) and window 16 (M6b's default), and
outside a transaction (M4), the three alternating run by run; elapsed ms, medians of 3, and the
speed-up over the inline loop of the same run (270, 1 040 and 1 020 ms for the three bodies).

| body (K) | workers | M4, ms | speed-up | window 0, ms | speed-up | window 16, ms | speed-up |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 µs (200 000) | 1 | 393 | 0.69× | 757 | 0.36× | 688 | 0.39× |
| | 2 | 221 | 1.21× | 1 007 | 0.27× | 546 | 0.50× |
| | 4 | 118 | 2.30× | 1 361 | 0.20× | 469 | 0.58× |
| | 8 | 83 | 3.29× | 1 853 | 0.15× | 919 | 0.29× |
| | 15 | 61 | 4.49× | 1 893 | 0.14× | 987 | 0.28× |
| 10 µs (100 000) | 1 | 1 117 | 0.92× | 1 287 | 0.81× | 1 257 | 0.82× |
| | 2 | 567 | 1.84× | 1 561 | 0.67× | 723 | 1.45× |
| | 4 | 288 | 3.62× | 1 753 | 0.59× | 425 | 2.44× |
| | 8 | 158 | 6.73× | 1 833 | 0.57× | 477 | 2.17× |
| | 15 | 102 | 10.23× | 1 937 | 0.54× | 582 | 1.78× |
| 100 µs (10 000) | 1 | 1 046 | 0.98× | 1 038 | 0.98× | 1 059 | 0.96× |
| | 2 | 523 | 1.95× | 1 145 | 0.89× | 545 | 1.87× |
| | 4 | 266 | 3.92× | 1 132 | 0.91× | 280 | 3.67× |
| | 8 | 137 | 7.44× | 1 136 | 0.90× | 161 | 6.38× |
| | 15 | 85 | 12.00× | 1 143 | 0.89× | 129 | 7.95× |

A member's overhead on one parallel worker, (elapsed − inline) / K: 2.10, 2.32 and 4.1 µs under
window 16, 2.42, 2.49 and 1.9 µs under window 0, against M4's 0.61, 0.89 and 2.2 µs (the 100 µs
bodies' figures, 10 000 invocations timed in milliseconds, are within ±1 µs). The first set
(22:55–23:00; its closing reading 6.3 %, marked) agrees within 8 % row by row.

Full conflict (`conflict`, CPU 3.6 % before, 2.7 % after): 50 000 bodies of 10 µs, each also
incrementing one shared counter (the inline loop 520 ms).

| workers | window 0, ms | speed-up | window 16, ms | speed-up |
|---:|---:|---:|---:|---:|
| 1 | 659 | 0.78× | 1 301 | 0.40× |
| 2 | 819 | 0.64× | 802 | 0.65× |
| 4 | 872 | 0.60× | 982 | 0.53× |
| 8 | 909 | 0.57× | 1 138 | 0.46× |
| 15 | 959 | 0.54× | 1 142 | 0.46× |

**Where it goes.** Window 0 runs the members one after another — every establishment readies one
position, an idle worker wakes to run it, and the owner wakes again — so it never beats the inline
loop and loses more with every worker the hand-offs cross. The window runs the members side by
side, and its bound is the one Q.2 named, the owner, one process establishing in order: 1 µs bodies
reach 0.58× at 4 workers and fall to 0.28× at 15; 10 µs bodies 2.44× at 4 workers and 1.78× at 15;
100 µs bodies, whose owner keeps up, 7.95× at 15. Profiled (macOS `sample`, 1 µs bodies, K = 600
000), the owner's acceptor holds 64 % of the sample periods on 4 workers and 81 % on 15, while the
workers wait for work 6 % and 72 % of theirs: past 4 workers the owner's establishment slows down —
the operation advances a member every 2.3 µs on 4 workers, the owner busy 1.5 µs of it, and every
4.9 µs on 15, the owner busy 4.0 µs —, because the locks it takes are the ones every worker's
members take too: the chunk table's (the members' `end_attempt` at their hand-in, their chunk
refills, the owner's `publish_tlab` before its relabel), the open-label map's, the ledger's
(`invocation_pid`, the establishment's ledger step, the members' settlement), the world's family
map (`World::family`) and the scheduler's (waking a sleeping worker); lock waits are 754 samples on
15 workers, 10 % of the workers' samples. Under full conflict every candidate's datum of the
counter is contradicted, so it runs twice: the window is never faster than serial readiness there,
and costs a second execution per member on one worker (ADR-020 J.2: the window bounds the work a
stale candidate can waste).

### Closed-child bookkeeping (Q.1; §34.4 "transaction tracking", "speculative bookkeeping")

`atomicNested:` inside an attempt, the reference executor (`layers`; CPU 3.5 % before, 3.0 %
after): 2 000 attempts of 100 operations each, ms and ns per operation.

| operation inside an attempt | ms | ns per operation | added over the block, ns |
|---|---:|---:|---:|
| an empty `Transaction atomicNested: [ k ]`: entry, checkpoint, label, reservation, merge | 210 | 1 050 | 905 |
| a flattened `Transaction atomic: [ k ]` | 154 | 770 | 625 |
| the block alone, `[ k ] value` | 29 | 145 | 0 |

A layer costs 280 ns more than a flattened `atomic:` and 0.9 µs over the block. Its logged writes,
200 attempts × 100 layers (or blocks) × 100 slots of an Array older than the transaction, each
against the same loop's reads:

| per entry | writes, ms | reads, ms | ns per entry |
|---|---:|---:|---:|
| a layer's write, undo-logged (the layer clears the filter at its entry), its merge included | 797 | 683 | 57 |
| the attempt's write without a layer (logged once per attempt, the filter's hit after) | 733 | 625 | 54 |
| a discarded layer's write and its replay | 1 123 | 1 015 | 54 |

Logging a write in a layer costs 3 ns over the filter's hit, as ADR-019's first write did (1–2
ns); the replay of a discarded layer's entries is below this loop's resolution, about 3 ns an
entry by ADR-019's in-process measurement (3.1 ns, "Conflict recovery" above). A layer's discard
otherwise costs its failure's export and reconstruction, which the reads' loop subtracts.

A member's overhead for an empty body (`members`; CPU 3.0 % before, 2.8 % after): K = 200 000,
(elapsed − the inline loop) / K, ADR-018 G.5's reading.

| executor | operation | inline loop, ms | elapsed, ms | µs per invocation | added over M4's, µs |
|---|---|---:|---:|---:|---:|
| one parallel worker | M4: `parallelCollect:` outside a transaction | 25 | 132 | 0.54 | — |
| one parallel worker | members inside `Transaction atomic:`, window 0 | 25 | 408 | 1.92 | 1.38 |
| one parallel worker | members inside `Transaction atomic:`, window 16 | 24 | 331 | 1.53 | 1.00 |
| the reference executor | M4: `parallelCollect:` outside a transaction | 25 | 186 | 0.81 | — |
| the reference executor | members inside `Transaction atomic:`, window 0 | 25 | 418 | 1.97 | 1.16 |
| the reference executor | members inside `Transaction atomic:`, window 16 | 25 | 367 | 1.71 | 0.90 |

A member — materialisation, its record and boundary, the hand-in, the establishment, the
settlement — costs 1.5 to 2.0 µs, 0.9 to 1.4 µs more than M4's invocation (ADR-018 G.5's
criterion for M4's: at most 1 µs). The window makes a member cheaper on one worker (1.53 against
1.92 µs): under window 0 each establishment readies one position and requests a driver for it,
under the window a driver claims several ready positions at once (ADR-020 K.4).

### Conflict recovery (Q.1; §34.4 "conflict recovery")

Re-executions (`recovery`, in-process, one parallel worker; CPU 3.6 % before, 2.7 % after): 20 000
members of about 10 µs, each incrementing one shared counter and writing n further cells, so that
every candidate's datum of the counter is contradicted and it re-executes as the head; member
executions counted by the session's attempt ids; elapsed is the wall clock around the evaluation.

| redo entries per execution | window | elapsed, ms | member executions | re-executions | µs per re-execution beyond window 0 |
|---:|---:|---:|---:|---:|---:|
| 0 | 0 | 281 | 20 000 | 0 | — |
| 0 | 16 | 558 | 39 999 | 19 999 | 13.8 |
| 16 | 0 | 413 | 20 000 | 0 | — |
| 16 | 16 | 818 | 39 999 | 19 999 | 20.2 |
| 256 | 0 | 2 178 | 20 000 | 0 | — |
| 256 | 16 | 4 349 | 39 999 | 19 999 | 108.6 |

Every member but the first re-executes once under the window on one worker. A re-execution costs
the wasted execution again — the 10 µs body, the member's 1.5 µs and its writes, about 0.4 µs each
in the interpreter (the 16 and 256 rows) — plus about 2 µs to discard the contribution and restart:
the window gains nothing under full conflict and costs every member a second execution.

A doom with its whole-transaction retry (`recovery`, through `manytalk run`, one parallel worker,
window 16; the same section): 20 000 members of about 10 µs, each reading a cell the parent read;
an ordinary task writes that cell after a delay, so the next member's read extends, finds the
parent's retained read stale and dooms the transaction (E.3), which retries once. The task reads the
clock and the family's frontier (`RuntimeDiagnostics attempts`) at its write, the parent its
retries.

| members' redo entries | the write, ms after the start | members established at the write | elapsed without a doom, ms | with the doom, ms | retries | the doom's cost beyond the work it discards, ms |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 66 | 4 960 | 262 | 336 | 1 | 8 |
| 0 | 133 | 9 674 | 264 | 402 | 1 | 5 |
| 0 | 199 | 14 942 | 263 | 462 | 1 | 0 |
| 64 | 196 | 4 786 | 767 | 979 | 1 | 16 |
| 64 | 391 | 9 972 | 784 | 1 166 | 1 | −9 |
| 64 | 585 | 15 066 | 779 | 1 360 | 1 | −4 |

A doom costs the transaction the work it discards — everything done before the write, which the
retry does again — and nothing measurable beyond it: the last column, the elapsed time less the
write's time and less the retry's (the run without a doom), stays within the runs' spread of a few
to sixteen milliseconds, whatever the members established and their redo entries. Its own work —
the abandonment of at most a window's members, about 2 µs each by the re-executions above, the
outer rollback (ADR-019: 0.12 µs and 3.1 ns per undo entry; these members log none) and the
re-entry — comes to tens of microseconds by those measurements, below this clock's resolution.

### The acceptor (Q.1, ADR-020 D.1–D.4)

An establishment's validation and merge at the tm level (`acceptor`, its repeat: CPU 2.9 % before,
3.2 % after; the first run's opening reading was 8.0 %, the numbers within 10 %):
`tm::validate_contribution`, `Delta::establish` and the parent's undo append for 2 000
contributions built beforehand, the loop timed, ns per establishment.

| contribution | ns per establishment | R_est after the last | D after the last |
|---|---:|---:|---:|
| empty (a head) | 11.9 | 0 | 0 |
| 1 read-set entry | 26.1 | 2 000 | 0 |
| 16 read-set entries | 199.8 | 32 000 | 0 |
| 256 read-set entries | 1 934.8 | 32 768 | 0 |
| 1 redo entry (the same cells in every member) | 12.8 | 0 | 1 |
| 16 redo entries | 85.4 | 0 | 16 |
| 256 redo entries | 1 136.2 | 0 | 256 |
| 16 undo entries | 43.3 | 0 | 0 |
| 256 undo entries | 609.5 | 0 | 0 |
| 16 verdict entries (D.2's item 3) | 21.3 | 0 | 0 |
| 256 verdict entries | 261.9 | 0 | 0 |
| a candidate's 16 reads with their datums (D.2's item 2 against D of 16) | 427.4 | 32 000 | 16 |
| a candidate's 256 reads with their datums | 4 217.4 | 32 768 | 16 |

Per entry: a read-set entry 7.5 ns — validated (D.2's item 1) and joined to R_est —, a redo entry
4.4 ns (folded into D), an undo entry 2.3 ns (appended to the parent's log), a verdict entry 1.0 ns,
a candidate's datum 8.9 ns more than a head's read (D.2's item 2, a lookup in D under the delta
lock). R_est holds 32 768 entries after 256 reads because the pool has 32 768 cells and the
members' reads wrap around it. The establishment's tm work is thus small against a member's whole
cost — 1.5 to 2 µs on one worker for an empty body (above) — and against the owner's time per
establishment on many workers, 1.5 µs on 4 and 4.0 µs on 15 (the scaling section's profiles).

R_est's deduplication (2 000 members, 16 reads each, `n` members reading each input):

| members reading one input | ns per establishment | R_est after the last |
|---:|---:|---:|
| 1 | 224.0 | 32 000 |
| 16 | 140.2 | 2 000 |
| 2 000 | 145.3 | 16 |

The fold by family size (C.6; each member 16 reads and 4 redo entries of its own cells, nothing
owned, so D goes to the parent's redo buffer):

| members | fold, µs | R_est | D |
|---:|---:|---:|---:|
| 16 | 2.21 | 256 | 64 |
| 256 | 28.62 | 4 096 | 1 024 |
| 4 096 | 314.92 | 32 768 | 16 384 |

about 6 ns per retained read and redo entry folded. A family extension (D.1 step 1, C.4–C.5:
sample, revalidate R_P ∪ R_est, raise):

| retained reads, R_P + R_est | ns per family extension |
|---:|---:|
| 0 + 0 | 9.1 |
| 64 + 0 | 289.3 |
| 0 + 64 | 256.1 |
| 512 + 512 | 4 329.9 |
| 4 096 + 4 096 | 33 758.1 |

4.1 to 4.5 ns per retained read revalidated: a member's read that meets a newer version pays it
for the whole family's retained reads, as an attempt's extension does for its own (ADR-019 D.3:
3.6–4.9 ns).

### The read path inside a member (Q.1, ADR-020 C.3)

2 000 000 reads of one `SharedStorage` cell by one member (or an outer attempt, or no
transaction), one parallel worker, window 0 (`reads`; CPU 3.2 % before, 2.9 % after): each row over
eight environment sizes, padded by 0 to 3 584 bytes in steps of 512, three runs each, the rows
alternating; the median and the range of the 24 runs.

| read | ms (range) | ns per read | added over the ordinary read, ns |
|---|---:|---:|---:|
| an ordinary read, no transaction | 480 (471–496) | 240.0 | 0 |
| an outer attempt's read (its read set; ADR-019 D.3) | 490 (485–505) | 245.0 | 5.0 |
| a member's read answered by its own redo | 461 (454–503) | 230.5 | −9.5 |
| a head's read answered by D — its predecessor's write, under the delta lock | 475 (468–486) | 237.5 | −2.5 |
| a member's read answered by the frozen view P — the parent's write | 478 (468–515) | 239.0 | −1.0 |
| a member's base read: its own redo, D and P missed, then the base, the read set's filter after the first | 519 (512–581) | 259.5 | 19.5 |

A read the view answers — own redo, D, P — costs no more than an ordinary read: a lookup replaces
the orec's read. A member's base read costs about 15 ns more than an outer attempt's, the view's
three misses (D's under the delta lock, which a head takes at every read) before the base. Each
loop is a re-read of one location: the read-set filter keeps the base read's entry to one. A family
extension by retained reads is in the acceptor's last table: about 4.2 ns per retained read
revalidated.

The first set, one environment only (`cargo bench`'s), gave 476, 550, 460, 477, 472 and 515 ms:
the outer attempt's row 55 ms slower there, the row WS-F4.2 found to depend on the environment.

### The authority witness (Q.1; D35, question 10)

In-process, at the tm level (`witness`; CPU 3.4 % before, 2.7 % after), 50 000 entries per run:

| witness operation | ns per entry |
|---|---:|
| a verdict entry recorded (the slow path's record, its filter missed) | 15.6 |
| a verdict entry the filter drops (a duplicate) | 16.0 |
| a candidate's datum recorded | 3.3 |
| a datum the filter drops (a re-read of the same word) | 2.5 |
| D.2's item 3 at an establishment, per verdict entry (`verdicts_hold`) | 0.5 |
| D.2's item 2 at an establishment, per datum, D holding 50 000 entries (`witness_holds`) | 3.5 |

A verdict entry costs 16 ns whether the filter drops it or not: the filter's way is a SipHash of
the entry (`WitnessLog::way`, `std`'s `DefaultHasher`), where a datum's is a multiply-and-shift
mix of its location and word (3.3 ns). The share of a member's checks that take the slow path is
not measured: nothing counts the barrier's fast and slow paths, and a counter on the fast path
would change what it measures. By D.3's construction a member starts with empty caches, so its
first check of each subject takes the slow path and records one entry, and every later check of
it hits the cache; G.5's bodies make no check at all (their storage is their own and their inputs
immutable).

Candidates parked at a preceding position's grant (`parks`, through `manytalk run`; CPU 4.7 %
before, 3.1 % after): 2 000 members under `BorrowRequest exclusiveEach:`, member j lent slot j of a
shared region's Array, each reading its predecessor's slot — under the window a candidate parks
there for its turn (J.3), then meets the slot returned to the region and `OwnershipError` — or its
successor's, denied at once by a later position's grant; the four operations alternating, ms.

| workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | the parks, µs per member |
|---:|---:|---:|---:|---:|---:|
| 1 | 44 | 74 | 67 | 67 | 15 |
| 15 | 58 | 80 | 79 | 65 | 18 |

The two denials cost differently — under window 0 a read of the predecessor's slot, its grant
returned, is denied about 11 µs sooner than a read of the successor's, under a live grant —, so
the last column compares what the window does to each: (the predecessor's, window 16 − window 0) −
(the successor's, window 16 − window 0). A member that parks costs 15 to 18 µs more than one the
window lets run on: the park under its `ReExecute` frame, the wake at its turn, the promotion and
the access run again, and on 15 workers the wait itself, its predecessor running first. How often
a candidate parks is not counted: here, by construction, every member that starts before its
predecessor's establishment. Registering the 2 000 footprints in one region (`RegionControl >>
registerRangeOf:from:length:`), before the timed operation, takes 3.5 s, and the time grows
quadratically: a first try with 10 000 members was stopped after more than 80 s in one run.

### The heap's and the witness's share (Q.1; §29.1)

A relabel into the parent's label and a discard, per member or layer of one chunk, in-process on
a heap that no collection compacts meanwhile (`heap`; CPU 2.9 % before and after):

| members relabelled into the parent so far | ns per relabel, chunks in order (window 0) | ns per relabel, a window's candidates' chunks interleaved (16 labels, 3 chunks each, taking turns) |
|---:|---:|---:|
| 1 000 | 31.4 | 44.8 |
| 10 000 | 29.3 | 38.8 |
| 100 000 | 29.0 | 37.5 |

A relabel costs 30 to 45 ns whatever the parent's list holds — part 1's merge; before it, the sort
of the whole list made it grow with the list. A discard costs 23 ns (100 000 discards); a layer's
merge is the same relabel, into the enclosing label.

G.5's bodies, 2 000 members inside a transaction on the booted image, counted before any
collection: each member's label opens one first chunk of 128 words (`NESTED_CHUNK_WORDS`) and uses
26 words of it, for L = 5 and L = 50 alike, so 102 words (816 bytes) per member stay unused until
the next collection — 1.6 MiB for 2 000 members, 80 MB for G.5's 100 000: space handed out of the
active semispace, so collections come sooner (§29.1). Q.2's fourth lever, members' small
allocations sharing a chunk the family holds, is what would recover it.

R_est's size after deduplication is in the acceptor's table above: one entry per (orec, version)
— 16 for 2 000 members reading the same 16 inputs, 32 000 for 2 000 reading 16 inputs each.

## Commands

```
cargo bench -p mt-conformance --bench commit_clock
cargo bench -p mt-conformance --bench tm_costs
CARGO_TARGET_DIR=<dir>/lto-target CARGO_PROFILE_BENCH_LTO=thin \
    cargo bench -p mt-conformance --bench tm_costs --bench commit_clock --no-run
cargo build --release -p manytalk
CARGO_TARGET_DIR=<dir>/fi-target cargo build --release --features fault-injection -p manytalk
git archive --format=tar --output=<dir>/e4b4bfb.tar e4b4bfb && tar -xf <dir>/e4b4bfb.tar -C <dir>/e4b4bfb
(cd <dir>/e4b4bfb && CARGO_TARGET_DIR=<dir>/e4b4bfb-target cargo build --release -p manytalk)
<dir>/e4b4bfb-target/release/manytalk build <dir>/e4b4bfb/corpus -o <dir>/e4b4bfb.mtimage
cargo bench -p mt-conformance --bench tx_costs -- --fi-manytalk <dir>/fi-target/release/manytalk \
    --base-manytalk <dir>/e4b4bfb-target/release/manytalk --base-image <dir>/e4b4bfb.mtimage
# ADR-020 Q (slice WS-F4.3), one group of sections at a time under the measuring lock:
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only scaling
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only conflict
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only layers,members,reads,parks
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only recovery,acceptor,witness,heap
```

`-- --quick` makes any of them a smoke run (workloads a sixteenth as long, three runs); `--runs N`
sets the timed runs, `--only a,b` the sections (by name), and `commit_clock` takes `--kinds
cell,stripe` and `--ids blocks,per-attempt`; `family_costs` takes `--manytalk PATH --image PATH`
(WS-F4.3 passed part 1's release binary and its image) and `--workers 1,2,4,8,15` for `scaling` and
`conflict`, whose rows are medians of 3 whatever `--runs` says (ADR-018 G.5's method). Phase 2 ran
each binary under a time limit with the CPU usage and the load recorded before and after it, and
repeated the sections a reading of 5 % or more had marked once the machine was quiet again.

## Threats to validity

- **Background work.** macOS's own daemons woke during the runs; every table above comes from a
  section whose CPU readings before and after it were below 5 % — but the image-level detection
  loops and the thin-LTO transactional costs, marked through four runs each and given as marked —,
  and a burst inside a section is not excluded. 15 workers on 16 cores leave the 4 efficiency
  cores to the slowest workers, which set the span, as WS-T2.0's (6c'') found.
- **The TM in isolation.** `commit_clock` drives `tm::Tx` directly: no interpreter, no backoff,
  fresh locations on a retry, the logs reused across transactions (the runtime allocates a record
  per transaction), ages without the runtime's per-attempt id draw unless stated.
- **Image loops** carry the interpreter's ~300 ns per iteration; the per-operation figures are
  differences of loops of 1 to 3 s timed in milliseconds, so a few ns are within their noise.
- **The environment's size** (found by WS-F4.2, 2026-10-22): it moves the process's stack, and
  the in-attempt `SharedStorage` read loop of `tx_costs` takes 498 to 1 043 ms on one build and
  491 to 975 ms on another over 64 environments padded by 0 to 4 032 bytes (medians 515 and 504
  ms), so one fixed environment — `cargo bench`'s — can land a build on a slow offset whose code
  on that path did not change (53 ns added per read against 19–23, and 18–21 ns through a
  one-line wrapper script). A row that moves between builds whose code on its path is identical
  is measured over several environment sizes before it is believed.
- **Families on many workers** (WS-F4.3): a transaction's family is bounded by its owner, one
  process establishing in order, and the owner's establishment takes locks every other worker's
  members take too — the chunk table's, the ledger's, the family's slots, the scheduler's queues
  —, so the scaling rows measure that contention as much as the bodies: they fall past 4 workers
  for 1 and 10 µs bodies, and a run's spread grows with the workers. They are medians of 3, as
  ADR-018 G.5 has them, and each row's three operations alternate run by run.
- **Millisecond clocks.** The image-level doits time themselves with `SystemClock
  monotonicMillis`; the doom's own cost, a difference of such times, is within a millisecond or
  two, and the in-process re-executions are timed by the wall clock around a doit's evaluation,
  its compilation included (the same for both windows).
- **The tm level is not the interpreter.** `family_costs`' `acceptor` and `witness` sections drive
  `tm` on records the bench builds, without the interpreter's establishment — the relabel, the
  ledger, the wake and the arrival —, which the empty member's overhead and part 1's profiles
  cover; their per-entry costs are of L1-resident cells.
- **One machine, one compiler**; no CPU pinning on macOS.
