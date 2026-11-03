# ADR-019 D.8–D.9, ADR-020 Q, ADR-021 E, ADR-022 G: the commit clock and §34.4's measurements (WS-T2.3, WS-F4.3, WS-P1.1, WS-P1.2, WS-P1.3, WS-P2.1)

The benches beside this file measure what ADR-019 D.8 and D.9, ADR-020 Q and ADR-021 E ask, over
the real runtime: the `tm` and `shared` modules of `mt-authority` on the real heap, the interpreter
on the kernel image, the release `manytalk` binary. They are std only, `harness = false`, and never
run by `cargo test` or `scripts/check.sh`, which only check that they compile. ADR-020 Q's
measurements, closed child transactions, are the section "ADR-020 Q" below; the first pass of M7's
§34.4 baseline over every category of ADR-021 E.1 — the four benches rerun on the M7.0 base and the
two M7 adds — is the section "The §34.4 baseline, pass 1" after it, and the experiments of E.4
(a)–(c), (f), (g) and F.4 with their rules decided, and the release profile, are the section "E.4's
experiments and the release profile" after that (slice WS-P1.2); the baseline ManyTalk
0.1 publishes, every category measured again on the release candidate, is the section
"ManyTalk 0.1: the §34.4 baseline (release candidate 554287f)" after them (slice WS-P1.3),
re-checked on the release tree in the section after it (slice WS-P1.4), the one
`tools/baseline_check.py` reads until M8; the section after that measures every category again on
a second machine, an Apple M3 Ultra, and is not the baseline (slice WS-P1.5), nor is the next, an
A/B experiment on the parallel workers' idle wait on both machines (slice WS-A11.6). M8's pass 1 of
the flag-off baseline on the M8.0 base (slice WS-P2.1) follows them, the section
`tools/baseline_check.py` reads from then on, and after it its sibling, restricted Level 0's
numbers behind `--level0`, which is not the baseline (ADR-022 G.1).

| bench | measures | record |
|---|---|---|
| `commit_clock` | 8-read/4-write commits with and without the tick: commits per second, aborts and read-version extensions per commit, the wasted work of aborted attempts, D.8's rule | ADR-019 D.8; D.9 "conflict recovery" (wasted work), "the stripes and the commit clock" |
| `tm_costs` | ordinary and transactional accesses per kind of location, commits by location, extensions by read-set size, reads at 1, 4 and 16 threads, the false-sharing probe | ADR-019 D.9 "conflict detection", "the stripes", the probe on the real layout |
| `tx_costs` | an empty transaction, undo-logged writes, shared accesses inside and outside attempts, an exported failure by size and the reserved failure, an internal retry by logged entry and discarded byte, the `Plain` loop against e4b4bfb; since WS-P1.2 every image-level section on several builds (`--build`) and G.5's program on each (`g5`) | ADR-019 D.9 "rollback coverage", "conflict detection", "conflict recovery", "failure publication", C.1; ADR-021 E.4 (a)'s flag, (c)'s builds |
| `family_costs` | `atomicNested:` layers and their logged writes and discards, a member's overhead, a member's read path, re-executions and a doom, an establishment by contribution size, R_est's deduplication, the fold, a family extension, the witness, candidates parked at a preceding grant, relabels, discards and a member's first chunk, and G.5's program inside a transaction on 1 to 15 workers under windows 0 and 16; since WS-P2.1 the release gate's three checks warm too (`--warm`: three operations in one process, the first discarded) | ADR-020 Q.1, Q.2; ADR-022 J row 2 |
| `sched_costs` | ADR-011's futures demo, request, task, future and fork round trips, what the creator pays to establish a child's context, a result's and a failure's publication, and the tags G.5's program, the futures demo and the stage-6 soak's selection issue (the tag budget's horizon); since WS-P1.2 a long string's `at:` and `size`, G.5's program with allocating callbacks, and class-side data through each form | ADR-021 E.1 "explicit scheduling overhead", "context establishment", "result and failure publication"; E.4 (h), (b), (f); F.4 |
| `gc_costs` | the collector's pause over live heaps of 10 MB to 1 GB at 1, 4 and 15 workers, against the root set at a burst's peak and after its release, collections against the allocation rate, the pauses' share of G.5's run; since WS-P1.2 the first collection after a burst of G.5's members and the pauses' share of the soak's selection | ADR-021 E.1 "garbage collection" (§29.1, D31); E.4 (g) |
| `level0_costs` | restricted Level 0, the flag on against the flag off (`manytalk run --level0`): an attempt and a hand-off, the flag on with no candidate taken over C.1's `Plain` loop (`idle`), attempts a guard drops and attempts without overlap (`thrash`), the n-way kernels of independent pure sends, a pure `collect:` and the corpus's own work (WS-P2.1) | ADR-022 G.1–G.5: "speculative bookkeeping", "fallback progress", the win |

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

## The §34.4 baseline, pass 1 (M7.0 base 4ff745d)

ADR-021 E.1 to E.5, slice WS-P1.1 (K's first slice of WS-P1): every §34.4 category of E.1 measured
once on the M7.0 base, before the release candidate's pass (P1.3, round 3) that
`tools/baseline_check.py` will read. The four benches of M5 and M6 are rerun as the sections above
have them and compared with their last recorded numbers (ADR-019 D.9 on 78b3f1b, 2026-10-21; ADR-020
Q on cf05b81, 2026-10-22); the two benches M7 adds, `sched_costs` and `gc_costs`, are measured for
the first time; E.4 (h)'s horizon is the section's end. **Nothing here decides**: E.4's experiments
and rules are slice P1.2's (round 2), their fixes A11.2's; §34.4 asks for a baseline, not targets
(E.3), and the two ratified numbers and the owner's new target (D37, question 3) are reported as
they stand.

**The tree.** The slice's branch, whose runtime and corpus are main 4ff745d's — round 1 merged but
WS-A11.1 (M7.0, C8.0, D7.1, H1.1, B6.1, E8.1 with the frame decoder's fix, B7.1, B6.2, C8.1) —: the
slice changes benches and documents only, so `target/release/manytalk` built from it is 4ff745d's
binary, and every bench builds its image from `corpus/` beside the binary
(`tx-costs-kernel.mtimage`, `family-costs-kernel.mtimage`, `sched-costs-kernel.mtimage`,
`gc-costs-kernel.mtimage`: the same corpus, so the same image). `tx_costs`' other builds are those
of "Commands": the feature `fault-injection` in a target directory of its own, and e4b4bfb's release
build with its image. The rows that read WS-A11.1's counters (`RuntimeDiagnostics collections`,
`tagBudget`) and `parks`, whose registration A11.1 fixes, are measured after main moved — pass 2, on
the branch merged with main 449d84c (WS-A11.1, as 299dfb1; with 1919179's test-only fix as e319680),
whose runtime and corpus are 449d84c's (B6.3 and A11.1 added: 541 classes, 5 953 methods) —, after
the owner's machine restarted on macOS 27.2: each of those tables names its tree, and the rows pass
1 measured too were taken there with 4ff745d's binary and image beside the merged ones (the target's
checks, the `Plain` loop), so that the system's move and the code's are told apart.

**Method** (E.2; the sections above): a quiet machine before every section — total CPU (user + sys)
of the second sample of `top -l 2 -n 0 -s 2` below 5 % —, read by the bench before and after each
section and marked for a repeat at 5 % or more; the measuring lock (a file the other agents honour
before their heavy runs: WS-A11.1 and WS-B6.3 built, tested and measured beside this slice), held
for one group of sections at a time from a quiet reading taken after it was held; medians of 5
(`--runs 5`; `tm_costs`, `commit_clock` and `tx_costs` keep their default of 7), the scaling rows
medians of 3 (ADR-018 G.5); the operations of a row alternating run by run, and two builds compared
alternating (`tx_costs`' `plain`); no table from a section the bench marked (a marked section was
repeated; where every repeat was marked too, the table says so); and a row that moved beyond noise
measured again over eight environment sizes before it is believed — the environment grown by one
variable of 0 to 3 584 bytes in steps of 512 for the bench and every `manytalk run` it starts
(`P11_PAD`; `family_costs`' `reads` pads its own, `MT_PAD`), the median of the eight sizes' medians
and their range reported.

**Machine and runs.** The M4 Max above, macOS 27 (Darwin 27.0.0), rustc 1.99.1, the `bench`
profile; 2026-10-24 from 18:16 to 21:18 on the M7.0 base (the commits c61b78f, 07033a2 and 861a476
of this branch, the benches' own changes between them; the runtime and corpus 4ff745d's
throughout); after main moved, pass 2 on macOS 27.2 (Darwin 27.2.0, after the owner's restart) with
the binaries built on 299dfb1 (WS-A11.1 merged; 2026-10-26 22:39) and 4ff745d's rebuilt beside
them: 2026-10-26 23:14–23:35 and 2026-10-27 13:22–14:33, three holds of the lock (13:12–13:55,
14:06–14:19, 14:30–14:33), each taken first and then held for a quiet reading, at most 60
minutes, ten minutes apart. The owner's monitors (`macmon`,
`powermetrics`, iStat Menus) and macOS's daemons ran throughout. Each group's quiet reading (taken
after the lock was held) and the bench's own readings before and after each section; **bold** marks
5 % or more:

| start | group | quiet reading | sections: CPU before / after, % | tables from it |
|---|---|---:|---|---|
| 18:16 | `tm_costs` | 3.3 | `ordinary` 4.0 / 4.0, `transactional` 4.0 / 3.3, `readers` **8.5** / 4.2, `false-sharing` 3.5 / 3.5, `fixtures` 4.1 / 4.0 | all but `readers` |
| 18:17 | `commit_clock` | 4.0 | cells in blocks 3.9 / 4.2, cells per attempt 4.0 / 3.5, stripes 4.0 / 4.1 | all |
| 18:19 | `tx_costs` with the fault-injection build and e4b4bfb | 3.6 | `rollback` 3.8 / 4.0, `detection` 3.6 / **8.9**, `failures` **14.5** / 3.4, `retry` 3.2 / 3.2, `plain` **5.6** / 3.1 | `rollback`, `retry` |
| 18:23 | `family_costs --runs 5 --only layers,members,reads,parks` | 3.7 | 3.8 / 3.3, 3.3 / 4.1, 4.1 / 3.5, `parks` **5.7** / 3.9 | `layers`, `members`, `reads` |
| 18:36 | `family_costs --runs 5 --only recovery,acceptor,witness,heap` | 4.4 | `recovery` **6.0** / 3.8, `acceptor` 3.0 / 3.4, `witness` **5.0** / 3.4, `heap` 3.2 / 3.3 | `acceptor`, `heap` |
| 18:38 | `family_costs --runs 3 --only scaling` | 4.2 | 4.2 / 4.2 | `scaling` |
| 18:43 | `family_costs --runs 5 --only conflict` | 4.6 | 3.8 / 3.5 | `conflict` |
| 18:44 | `sched_costs --runs 5 --only futures` | 3.9 | `futures-demo` **5.0** / 3.3, `futures-loops` 3.5 / 4.5 | `futures-loops` |
| 18:46 | `sched_costs --runs 5 --only contexts,publication` | 4.9 | `contexts` **10.2** / 4.5, `publication` 4.7 / 4.3 | `publication` |
| 18:48 | `gc_costs --runs 5 --only heap,roots,rate` | 4.5 | — | none: the 1 GB graph of 80-byte objects passed `run`'s step budget on one worker (16-slot objects since) |
| 19:00 | `tm_costs --only readers` | 4.1 | **6.0** / 3.3 | — |
| 19:00 | `tm_costs --runs 5 --only ordinary,transactional` over eight environment sizes | 4.4 | 4 of 16 sections quiet, the rest 5.0–11.7 (another agent's tests from 19:02) | agreement |
| 19:04 | `tx_costs --runs 3 --only detection,failures,plain` over eight sizes | 4.2 | `rollback` 6 of 8 quiet, `detection` 8 of 8, `failures` 4 of 8, `plain` 7 of 8 | `detection`, `plain`, `rollback`'s and `failures`' sizes' check |
| 19:22 | `family_costs --runs 5 --only recovery,witness` | 3.5 | 2.9 / 3.4, 3.4 / 3.5 | `recovery`, `witness` |
| 19:24 | `family_costs --only scaling --workers 1` over eight sizes | 4.1 | 6 of 8 quiet | the sizes' check |
| 19:34 | `sched_costs --runs 5 --only futures-demo` | 3.0 | **6.4** / 3.5 | agreement |
| 19:36 | `sched_costs --runs 5 --only contexts` | 3.3 | **5.5** / 3.5 | agreement |
| 19:37 | `gc_costs --runs 5 --only heap,roots,rate` | 4.5 | `heap` **10.6** / 3.8, `roots` 3.4 / 3.2, `rate` 3.1 / 4.4 | `roots`, `rate` |
| 19:46 | `tm_costs --only ordinary,readers` | 3.0 | **5.0** / 3.2, 3.6 / 3.2 | `readers` |
| 19:46 | `sched_costs --runs 5 --only futures-demo --image …` | 4.8 | 4.4 / 3.3 | `futures-demo` |
| 19:49 | `sched_costs --runs 5 --only contexts --image …` | 4.2 | 3.2 / 3.1 | agreement (before the plans alone) |
| 19:49 | `gc_costs --runs 5 --only heap --image …` | 3.3 | 4.5 / **5.3** | agreement |
| 19:52 | `tx_costs --only plain`, this binary over its image and C8.0's | 4.7 | **8.7** / 4.1 | agreement |
| 20:18 | `sched_costs --runs 5 --only contexts --image …`, the plans alone added | 4.2 | 4.9 / **5.6** | agreement (a debug test of another agent started in its last seconds) |
| 20:47 | `gc_costs --runs 5 --only heap --image …` | 3.9 | **8.4** / 3.6 | agreement |
| 20:49 | `tx_costs --only plain`, the cross-check | 3.5 | 3.4 / 4.6 | the cross-check |
| 20:55 | `sched_costs --runs 5 --only contexts --image …` | 4.5 | **5.4** / 4.0 | agreement |
| 21:05 | `tx_costs --only failures --image …` with the fault-injection build | 4.7 | `rollback` **5.3** / 3.6, `failures` 4.3 / 3.4 | `failures` |
| 21:06 | `sched_costs --runs 5 --only contexts --image …` | 4.5 | 3.0 / **25.6** | agreement |
| 21:12 | `tm_costs --runs 5 --only ordinary,transactional` over eight sizes, again | 4.6 | 8 of 16 sections quiet | agreement |
| 21:17 | `sched_costs --runs 5 --only contexts --image …`, the plans alone included | 4.2 | 3.8 / 4.0 | `contexts` |
| 22:02 | `gc_costs --runs 5 --only heap`, on 1c7dbcf (B6.3 merged) | 4.8 | 3.2 / 3.7 | `heap` |
| 23:14 (10-26) | pass 2: `sched_costs --runs 5 --only horizon` on e319680 | 4.9 | 4.5 / 3.5 | the horizon's G.5 and futures rows, the soak's tags |
| 13:22 (10-27) | `gc_costs --runs 5` | 4.4 | `heap` 4.2 / **5.9**, `roots` **8.4** / **7.0**, `rate` 4.9 / **5.8**, `serial` **5.5** / 3.3 | — |
| 13:25 | `gc_costs --runs 5 --only heap,rate,roots,serial --image …` | 4.1 | `heap` 3.4 / **5.9**, `roots` **5.0** / 3.8, `rate` **9.0** / **8.4**, `serial` 4.9 / 3.2 | `serial` |
| 13:29 | `gc_costs --runs 5 --only heap,rate,roots --image …` | 3.5 | `heap` 3.1 / **19.6**, `roots` **25.2** / **9.8**, `rate` **9.1** / 3.6 | agreement |
| 13:32 | `family_costs --runs 3 --only scaling --workers 15` | 4.1 | **5.2** / **10.5** | — |
| 13:33 | the same, `--image …` | 4.1 | 3.8 / 3.1 | the checks, WS-A11.1 merged |
| 13:35 | the same with 4ff745d's binary and image | 2.7 | **6.2** / **6.4** | — |
| 13:36 | the same, again | 4.5 | 4.8 / 3.9 | the checks, 4ff745d |
| 13:38 | `tx_costs --only plain`, the merged tree against 4ff745d's | 4.7 | **7.6** / **5.2** | — |
| 13:39 | the same, again | 4.9 | 2.9 / 3.4 | the `Plain` cross-check |
| 13:40 | `family_costs --runs 5 --only parks` | 4.6 | 4.0 / 4.1 | `parks` |
| 13:42 | the soak's wall time (`manytalk test --parallel --seeds 1..100`, the gate's filters) | 4.3 | — / **5.6** | agreement |
| 13:45 | the browser session (ten minutes of `tools/browser_check.py`'s legs) | 4.8 | — / **20.2** (Chrome's exit) | the browser's rate |
| 14:06 | `gc_costs --runs 5 --only heap --image …` | 4.3 | **7.2** / **5.9** | — |
| 14:09 | the same | 4.8 | **5.5** / **22.8** | — |
| 14:12 | the same | 3.0 | 2.6 / 3.9 | `heap`'s counters |
| 14:14 | `gc_costs --runs 5 --only roots` | 4.1 | 3.8 / **15.1** | — |
| 14:15 | `gc_costs --runs 5 --only rate --image …` | 4.5 | **5.8** / 4.8 | — |
| 14:16 | the soak's wall time, again | 4.4 | — / 4.8 | the soak's rate |
| 14:30 | `gc_costs --runs 5 --only roots`, three times (hold 3) | 4.5, 3.8, 5.0 | **5.4** / **5.0**, 4.8 / **7.9**, **5.4** / **14.6** | agreement with pass 1's table, which stands |
| 14:32 | `gc_costs --runs 5 --only rate --image …` | 2.8 | 2.9 / 2.5 | the pauses' share of `rate` |

### The categories at a glance

One line per category of E.1 (§34.4's nine); the parts below have the tables, their conditions and
the comparisons.

| §34.4 category | program | this pass | last recorded |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | a future 4.1 µs on one worker; 10 µs futures 1.93× on 15 workers; G.5's 10 µs bodies **10.17×** on 15, 0.61 µs an invocation; a request 3.8 µs, a scope of one fork 6.1 µs | 4.04 µs, 2.02× (A7.3); 10.23×, 0.89 µs (WS-F4.3) |
| context establishment | `sched_costs --only contexts` | `childCreate` 1.7 µs, a future 1.95; `futureUnder: #(a)` 28 µs, of it the plan 22; a fork under a read-only borrow 49 µs, of it the plan 36 | new |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's miss rate | `Plain` +9.4 % against e4b4bfb, the image's (+8.4 % for the same binary over C8.0's corpus); an owned read 306 ns a loop iteration; the miss rate P1.2's (`barrier-stats`) | +0.8 % (78b3f1b); 311 ns |
| transaction tracking | `tx_costs`, `tm_costs` | an owned write in an attempt +12 ns, an empty transaction 0.98 µs; a transactional read +1.7–3.4 ns (14.8 ns a binding, 15.0 a stripe); a `var` class variable's read in an attempt +18.5 ns | +10.3 ns, 1.00 µs; 13.2, 11.7 ns; +10.0 ns (78b3f1b) |
| speculative bookkeeping | `family_costs` | a layer 0.93 µs over the block; a member 1.50 µs (window 16, one worker); an establishment 11.7 ns and 7.9 per read-set entry; a relabel 28–40 ns | 0.91, 1.53 µs; 11.9 and 7.5 ns; 29–45 ns (WS-F4.3) |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | a retry 0.12 µs + 3.1 ns per undo entry; 0.357 aborts and extensions per commit on 1 024 locations at 15 workers; a re-execution 13.6 µs | unchanged (78b3f1b, WS-F4.3) |
| fallback progress | — | not applicable: Level 0 disabled (A.2) | — |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | a failure across a transaction's boundary 15.7 µs; a future's result 2.35 µs a round trip, its typed failure 7.95 µs more, a transfer claim 15 µs more | 13.6 µs (78b3f1b); new |
| garbage collection | `gc_costs` | 0.35 ms of pause per MB live (1 GB: 352 ms), +2–3 % from 1 to 15 workers; 10 000 live obligations 0.04–2.6 ms; peak-following roots ≤ 1.7 µs; collections per MB allocated 0.023–0.064; G.5's run collects once, its pause 4.3 % of the 10 µs operation on 15 workers (9.4 % for 1 µs bodies) | new |

### Explicit scheduling overhead (ADR-011's futures demo, G.5: `sched_costs`, `family_costs`)

**ADR-011's futures demo** (`sched_costs --runs 5 --only futures-demo`, the repeat at 19:46 over the
image the first run built, CPU 4.4 / 3.3; the first run, 18:44, was marked at its opening reading,
5.0 %, and agrees within 3 %): K independent futures from one producer, in batches, against the same
loops inline; medians of 3, the executors alternating run by run. In parentheses the M2 exit's
"after" column (ADR-011 Evidence) and, for the 10 µs futures, slice A7.3's re-run (ADR-018).

| body (K, batch) | executor | inline, ms | futures, ms | speed-up | µs of overhead per future |
|---|---|---:|---:|---:|---:|
| 10 µs (100 000, 10 000) | reference | 1 036 | 1 460 | 0.71× (0.71×) | 4.24 |
| | 1 worker | 1 013 | 1 425 | 0.71× (0.73×) | 4.12 (A7.3: 4.04) |
| | 2 workers | 1 024 | 771 | 1.33× (1.36×) | |
| | 4 workers | 1 028 | 438 | 2.35× (2.41×) | |
| | 8 workers | 1 024 | 511 | 2.00× (2.00×) | |
| | 15 workers | 1 013 | 525 | 1.93× (1.95×; A7.3 2.02×) | |
| 100 µs (10 000, 10 000) | reference | 1 023 | 1 069 | 0.96× (0.94×) | 4.6 |
| | 1 worker | 1 012 | 1 061 | 0.95× (0.94×) | 4.9 |
| | 4 workers | 1 015 | 271 | 3.75× (3.69×) | |
| | 8 workers | 1 018 | 149 | 6.83× (6.62×) | |
| | 15 workers | 1 013 | 96 | 10.55× (10.25×) | |
| 1 ms (1 000, 1 000) | reference | 1 035 | 1 024 | 1.01× (1.01×) | |
| | 1 worker | 1 023 | 1 020 | 1.00× (1.00×) | |
| | 4 workers | 1 027 | 261 | 3.93× (3.95×) | |
| | 8 workers | 1 035 | 136 | 7.61× (7.58×) | |
| | 15 workers | 1 041 | 86 | 12.10× (11.99×) | |

Unchanged since M2's exit: a future's explicit scheduling overhead — creation, settlement, one
`value` — is 4.1 µs on one worker and 4.2 µs on the reference executor (the 100 µs and 1 ms rows'
figures, a few ms over 10 000 and 1 000 futures, are within their clocks' noise), and 10 µs futures
from one producer peak near 2.4× on 4 workers: one producer creates a future every 4 µs.

**ADR-018 G.5's program outside a transaction**, M4's rows of `family_costs --runs 3 --only scaling`
(18:38, CPU 4.2 / 4.2; medians of 3, the three operations alternating), against WS-F4.3's set
(cf05b81):

| body (K) | workers | elapsed, ms | speed-up | WS-F4.3 | µs per invocation on one worker |
|---|---:|---:|---:|---:|---:|
| 1 µs (200 000) | 1 | 389 | 0.69× | 0.69× | 0.61 (0.61) |
| | 4 | 116 | 2.30× | 2.30× | |
| | 15 | 57 | 4.68× | 4.49× | |
| 10 µs (100 000) | 1 | 1 091 | 0.94× | 0.92× | 0.61 (0.89) |
| | 4 | 285 | 3.58× | 3.62× | |
| | 8 | 160 | 6.45× | 6.73× | |
| | 15 | 101 | **10.17×** | 10.23× | |
| 100 µs (10 000) | 1 | 1 021 | 1.00× | 0.98× | 0.0 (2.2; ±1 µs) |
| | 15 | 84 | 12.06× | 12.00× | |

**The round trips one at a time** (`sched_costs --runs 5 --only futures`' `futures-loops`, 18:44,
CPU 3.5 / 4.5): µs per round trip beyond the bare block (`[ i ] value`, 0.12 µs), medians of 5, the
rows alternating; 50 000 iterations (20 000 forks of one scope).

| round trip | reference | 1 worker | 15 workers |
|---|---:|---:|---:|
| an actor request, `(ref request: #yourself) value` | 4.06 | 3.76 | 6.28 |
| `(Task execute: [ i ]) value` | 2.56 | 2.66 | 4.88 |
| `([ i ] future) value` | 2.22 | 2.34 | 5.26 |
| `TaskScope run:` with one `fork:` and its `join` | 5.88 | 6.08 | 10.96 |
| a fork of one scope of 20 000, one `join` (per fork) | 3.38 | 3.28 | 4.13 |

One at a time, every round trip waits for its child: on 15 workers a child starts on another worker
and the creator waits for its wake — 2 to 5 µs more than on one worker, where the creator's
worker runs the child itself. A request costs a future's round trip and 1.4–1.8 µs more (the
mailbox, the turn's admission and the reply), a scope with one fork 2.6 futures' worth (the scope's
record and its aggregate, its join), a fork among many 1 µs more than a future on one worker.

### Context establishment (`sched_costs --only contexts`, new)

What the creator pays to establish a child's context (§34.4): its loop of 20 000 establishments
(10 000 forks) timed while the children run on the three other workers of four, every child awaited
afterwards; medians of 5, the rows alternating. From the repeat at 21:17 over the image built before
(CPU 3.8 / 4.0); six earlier runs, five of them marked at a bracket, agree within 2 %.

| establishment | µs |
|---|---:|
| a future with no capture, `[ 7 ] future` | 1.95 |
| the primitive alone (`privateSpawnUnder: #() transferTo: nil on: nil controlled: false`, `childCreate`) | 1.70 |
| an empty plan, `[ 7 ] futureUnder: #()` | 15.85 |
| one snapshot entry, `[ a1 ] futureUnder: #(a1)` | 27.85 |
| eight snapshot entries, `[ a1 + … + a8 ] futureUnder: #(a1 … a8)` | 226.30 |
| eight captured immutable bindings, `[ x1 + … + x8 ] future` | 3.45 |
| `asSafeCallable` construction, one captured binding | 1.20 |
| a turn's start: `ref send: #yourself` and the turn, pipelined (per message) | 3.20 |
| a fork of one scope, `scope fork: [ i ]`, joined (per fork) | 3.90 |
| the same under `BorrowRequest readOnly:` of a region's whole footprint (per fork) | 49.20 |
| `TransferResult build: [ Array with: i ]` (a region, its allocation domain, a unit) | 13.10 |
| the plan alone, `#(a1) asCapturePlan asIndependentPlan` | 22.25 |
| the plan alone, eight names | 263.30 |
| a read-only borrow's plan alone, `TaskScope plan: … for: #fork` | 36.20 |

Apart: `childCreate` itself costs 1.7 µs of a future's 1.95 (the wrapper — `future`'s send and its
`#childAccepted` checkpoint — 0.25); a captured immutable binding, validated and copied, 0.19 µs;
and **the plan is the establishment**: `futureUnder: #()` costs 14 µs more than `future`, the first
snapshot entry 12 µs more, each further one 28 µs — eight names 226 µs —, and a read-only borrow
45 µs a fork; built alone, the plans cost as much (22, 263 and 36 µs). A plan is built in Smalltalk
at every establishment — `Array >> asCapturePlan` makes a `CapturePlan` value
(`snapshotting:borrowing:allocating:`: the allocation domain's check, the names deduplicated through
an `OrderedCollection`, the snapshot key sorted and joined in a `StringBuilder`, the request key's
chain of `Association`s, the value completed), a structured plan checked again for its operation
(`TaskScope plan:for:`) — and runs 343 bytecodes for an empty plan, 712 for one name and 8 432 for
eight (`RuntimeDiagnostics processes`' steps over 4 000 constructions), against 22 for `[ 7 ]
future`'s own. A literal plan is a constant: for P1.2 and A11.2 (ADR-021's implementation notes of
this slice).

### Ownership checks (C.1: `tx_costs`' `Plain` loop; the owned loop)

**The `Plain` loop** (C.1's dispatch-bound loop, `tx_costs`' `plain`): this build against e4b4bfb's
(ADR-019's base, its release build and image in a target directory of their own), alternating run
by run. The first run (18:22, marked: CPU 5.6 % before) gave 3 808 against 3 464 ms, **+9.9 %**,
where 78b3f1b measured +0.8 %; over eight environment sizes (19:04–19:22, seven of the eight
sections quiet; five runs of each build per size):

| environment, bytes | 0 | 512 | 1 024 | 1 536 | 2 048 | 2 560 | 3 072 | 3 584 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| this build, ms | 3 809 | 3 804 | 5 064 | 4 490 | 3 803 | 3 796 | 3 775 | 3 816 |
| e4b4bfb, ms | 3 475 | 3 465 | 3 485 | 3 475 | 3 521 | 3 484 | 3 484 | 3 473 |

The median of the eight is 3 806 against 3 480 ms, **+9.4 %**, believed: six sizes put this build
9–10 % above e4b4bfb, and two land on slow stack offsets (+29 % and +45 %) that e4b4bfb's binary
does not have. The loop's code is the interpreter's send, primitive and instance-variable paths,
which M6 and M7 did not change; what changed is the image: M7.0's integrator located its own 5–6 %
of this section (3 634–3 655 against 3 439–3 453 ms) in the image's object placement — the method
cache indexes by the selector Symbol's address (`send::MethodCache::index`), and a corpus that grows
moves the loop's hot selectors across its slots —, and round 1 added some 1 500 methods since
(`Kernel-Compiler` above all: 4 289 methods at M7.0, 5 830 now). **The cross-check** (20:49, CPU
3.4 / 4.6): this binary runs the loop in 3 798 ms over its own image and in 3 504 over one built
from C8.0's corpus (270a85f; 442 classes, 4 294 methods), seven runs of each alternating — the
same code 8.4 % faster over the smaller image, within 1 % of e4b4bfb's. The move is the image's.

**The owned loop** (`tx_costs`' `rollback`, outside an attempt; the over-eight-sizes medians):
`a at: i` 305.8 ns per iteration (311 at 78b3f1b), `a at: i put: k` 356.3 and 345.0 (360, 350).
The barrier's per-access cost on owned storage is in `tm_costs`' heap accessor rows (3.79 ns
relaxed, 3.75 SeqCst, unchanged). The miss rate of the barrier's caches (E.4 a) needs the
`barrier-stats` counters, P1.2's.

### Transaction tracking: rollback and conflict detection (ADR-019 D.9: `tx_costs`, `tm_costs`)

**Rollback coverage** (`tx_costs`' `rollback`; 18:19, CPU 3.8 / 4.0, and over eight environment
sizes, 19:04–19:22, six of eight quiet): ns added per operation inside `Transaction atomic:`, less
the empty transaction's share; 78b3f1b's in the last column.

| operation | first run (18:19) | eight sizes: median (range) | 78b3f1b |
|---|---:|---:|---:|
| an empty transaction, per attempt | 990 | 981 (973–1 013) | 1 003 |
| an owned write, first in the attempt (undo-logged) | 13.3 | 12.0 (10.0–27.7) | 10.3 |
| an owned write, repeated (the undo filter's hit) | 10.3 | 9.7 (−0.3–13.7) | 8.3 |
| an owned read | 9.3 | 13.3 (7.3–21.4) | 8.7 |

Within the loops' noise of a few ns: 1 to 5 ns above 78b3f1b, of the order of the in-attempt access
cost ADR-020's round 1 found on these loops (2–3 %, 7–10 ns, after WS-A10.2's merge); E.4 c's builds
measure it again (P1.2's).

**Conflict detection at the image level** (`tx_costs`' `detection`): the first run (18:20) was
marked (8.9 % after) and put the `SharedStorage` read at **91 ns** added (645 ms inside against 461
outside) — the environment trap WS-F4.2 found on this very row —; over eight environment sizes,
every section quiet (19:04–19:22):

| operation (the loop's own cost outside, ns) | added inside, median (range), ns | 78b3f1b, median (range) |
|---|---:|---:|
| a `SharedStorage` read (228.0) | 20.8 (19.0–38.5) | 17.8 (15.5–19.0) |
| a `SharedStorage` write, its share of a commit of 1 000 (361.0) | 21.0 (13.5–27.5) | 20.8 (13.5–22.5) |
| a `var` class variable read in a class method (334.3) | **18.5 (13.5–30.0)** | 10.0 (10.0–10.5) |
| a `var` class variable write, one location rewritten and committed (360.8) | 15.3 (2.5–150.0) | 5.5 (−3.5–9.5) |
| a class-side `var` slot read, a stripe (338.0) | **16.8 (15.0–23.5)** | 6.8 (5.5–7.5) |
| a class-side `var` slot write, rewritten and committed (429.0) | 10.5 (2.5–164.0) | −1.0 (−7.0–7.0) |

Two rows moved and hold at every size: a `var` class variable's and a class-side slot's read inside
an attempt cost 8–10 ns more than at 78b3f1b — the binding's and the stripe's transactional read in
`tm_costs` 1.6 and 3.4 ns of it (below), the rest not located by this pass (the class-side store
path's scan of M7.0's declarations record is on the writes, not the reads; for P1.2's builds and
bisection, E.4 c). The writes' ranges hold one slow size each (150 and 164 ns).

**Conflict detection on the real heap** (`tm_costs`, 18:16, CPU 4.0 / 4.0 and 4.0 / 3.3; the same
over eight environment sizes twice, 19:00 and 21:12, 12 of the 32 sections quiet — another agent's
tests marked the others — and every median within 0.2 ns of the quiet run's): ns, 78b3f1b's in
parentheses.

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an attempt's begin and read-only commit | 4.32 (4.07) | 4.36 (5.09) | 4.26 (3.88) |
| a read with its read-set entry (64 per attempt) | 24.78 (23.11) | **14.98 (13.20)** | **15.03 (11.68)** |
| eight sizes: median (range) | 24.63 (24.31–24.81) | 14.80 (14.72–14.93) | 15.04 (14.99–15.26) |
| a re-read of a recorded location | 24.68 (22.56) | **11.70 (9.62)** | **12.23 (9.36)** |
| eight sizes | 24.57 (24.53–25.03) | 11.42 (11.33–11.61) | 12.02 (11.90–12.32) |
| a redo write (8 per attempt) | 15.42 (15.37) | 9.04 (9.85) | 8.84 (8.83) |
| a redo write (64 per attempt) | 16.31 (15.88) | 14.17 (13.39) | 15.59 (15.01) |
| a rewrite of a buffered location | 11.96 (11.87) | 6.10 (6.01) | 6.09 (5.81) |
| a commit of one written location | 20.55 (20.08) | 16.60 (16.67) | 14.07 (14.08) |
| the same without the tick | 18.37 (18.88) | 14.95 (15.63) | 14.10 (13.48) |
| a commit, per further written location | 18.78 (16.62) | 13.50 (12.52) | 11.07 (10.35) |
| a commit, per read location validated | 4.27 (4.66) | 4.37 (4.57) | 1.86 (1.83) |
| a read-version extension at a read set of 1 / 8 / 64 | 9.18 / 36.12 / 265.45 (10.08 / 34.47 / 308.92) | 10.88 / 35.75 / 273.44 (11.62 / 38.15 / 242.02) | 5.98 / 17.21 / 119.04 (6.48 / 15.94 / 123.30) |

A transactional read costs 1.7 to 3.4 ns more than at 78b3f1b — a binding's 13.2 → 14.8, a stripe's
11.7 → 15.0 ns —, believed over eight environment sizes (ranges of 0.2–0.5 ns): `Tx::read` has asked
the family's view and the witness on every read since M6 (WS-T4.1 part 2, 7c8153d: the view's
lookup; WS-T4.2, de25cc2: the datum's test), a test each that an outer attempt fails. The ordinary
accesses are unchanged (a binding 8.89 / 9.47 ns against 9.75 / 9.24, a cell 19.23 / 25.33 against
19.24 / 26.70, a stripe 9.36 / 9.16 against 8.91 / 9.19; the heap's accessors 3.79 / 3.85 and 3.75 /
3.86 against 3.83 / 3.88 and 3.78 / 3.88).

**Reads at 1, 4 and 16 threads** (`tm_costs`' `readers`; the first run's section and its repeat
were marked at their opening reading, 8.5 and 6.0 %; from the second repeat, 19:46, after the
`ordinary` section, CPU 3.6 / 3.2), ns per read per thread, 78b3f1b's in parentheses:

| locations | 1 thread | 4 threads | 16 threads | 16 readers of one location |
|---|---:|---:|---:|---:|
| 1 000 bindings' `VALUE`, one SeqCst load | 5.01 (4.99) | 6.36 (6.42) | 21.90 (23.44) | 10.36 (10.02) |
| 1 000 `var` bindings, inline `OREC` | 7.10 (7.02) | 9.52 (9.16) | 27.16 (27.54) | 13.67 (12.41) |
| 125 region-0 objects × 8 slots, stripes | 7.25 (7.13) | 7.74 (7.47) | 15.01 (14.45) | 14.34 (14.18) |
| 1 000 `SharedStorage` cells | 20.05 (19.82) | 21.61 (20.45) | 40.48 (39.35) | 39.88 (38.69) |

Unchanged (an ordinary read, no attempt). **The false-sharing probe** (`false-sharing`, 18:17, CPU
3.5 / 3.5; `fixtures` 4.1 / 4.0), unchanged too: neighbouring `var` bindings 7.3, 55.3, 47.9, 108.5
and 154.0 ns per write at 1, 2, 4, 8 and 15 writers (7.6, 55.1, 47.5, 106.3, 158.5), on lines of
their own 6.7 to 12.8 (6.7 to 12.2); one class's neighbouring class-side slots 7.1 to 1 546.3 (7.2
to 1 536.7), separate objects 7.0 to 13.1 (7.2 to 12.9); the kernel image's fixtures 7.8 → 50.4 ns
for three writers of `TransactionRegionZeroBindings` (7.5 → 69.1) and 7.9 → 121.7 for
`TransactionRegionZeroClassSide`'s slots (7.8 → 129.9).

### Speculative bookkeeping (ADR-020 Q.1: `family_costs`, rerun)

`family_costs --runs 5 --only layers,members,reads,parks` (18:23, CPU 3.8 / 3.3, 3.3 / 4.1 and 4.1 /
3.5 for the first three) and `--only recovery,acceptor,witness,heap` (18:36; `acceptor` 3.0 / 3.4,
`heap` 3.2 / 3.3), against WS-F4.3's (cf05b81) in parentheses:

| measurement | this pass | WS-F4.3 |
|---|---:|---:|
| an empty `atomicNested:` layer over the block, ns | 925 | 905 |
| a flattened `atomic:` inside the attempt over the block, ns | 615 | 625 |
| a layer's undo-logged write, its merge included, ns per entry | 56.0 | 57 |
| the attempt's write without a layer, ns per entry | 54.5 | 54 |
| a discarded layer's write and its replay, ns per entry | 57.5 | 54 |
| a member's overhead, empty body, one worker: M4 / window 0 / window 16, µs | 0.55 / 1.91 / 1.50 | 0.54 / 1.92 / 1.53 |
| the same on the reference executor, µs | 0.81 / 1.98 / 1.73 | 0.81 / 1.97 / 1.71 |
| 2 000 000 reads, over eight environment sizes: ordinary / outer attempt / own redo / D / P / base, ms | 485 / 497 / 468 / 482 / 481 / 524 | 480 / 490 / 461 / 475 / 478 / 519 |
| an establishment: empty / 16 reads / 256 reads, ns | 11.7 / 210.3 / 2 038.6 | 11.9 / 199.8 / 1 934.8 |
| an establishment: 16 / 256 redo entries, ns | 85.6 / 1 143.1 | 85.4 / 1 136.2 |
| an establishment: 16 / 256 undo entries, ns | 24.1 / 621.9 | 43.3 / 609.5 |
| an establishment: 16 / 256 verdict entries, ns | 23.3 / 257.2 | 21.3 / 261.9 |
| a candidate's 16 / 256 reads with their datums, ns | 415.4 / 3 985.2 | 427.4 / 4 217.4 |
| R_est's deduplication, 1 / 16 / 2 000 members per input, ns | 197.1 / 145.9 / 141.5 | 224.0 / 140.2 / 145.3 |
| the fold of 16 / 256 / 4 096 members, µs | 2.25 / 28.17 / 302.5 | 2.21 / 28.62 / 314.92 |
| a family extension, 0+0 / 64+0 / 0+64 / 512+512 / 4 096+4 096 retained reads, ns | 9.1 / 289.9 / 257.6 / 4 216.6 / 34 055.4 | 9.1 / 289.3 / 256.1 / 4 329.9 / 33 758.1 |
| a relabel after 1 000 / 10 000 / 100 000 members, in order, ns | 31.4 / 28.7 / 27.8 | 31.4 / 29.3 / 29.0 |
| the same, a window's candidates interleaved, ns | 39.6 / 36.8 / 36.7 | 44.8 / 38.8 / 37.5 |
| a discard of one chunk, ns | 23.9 | 23 |
| a member's first chunk, words unused (G.5's bodies) | 102 of 128 | 102 of 128 |

Nothing moved beyond its noise: the establishment's rows within 5 % but 16 undo entries, faster
(24.1 against 43.3 ns, 256 entries unchanged — the first measurement's outlier, the slope of 2.3 ns
per entry holding from 16 to 256 now). The witness's and recovery's rows: below, "Conflict recovery"
and the witness's line.

**Candidates parked at a preceding position's grant, 10 000 members** (`family_costs --runs 5 --only
parks`; pass 2, 2026-10-27 13:40 on e319680, CPU 4.0 / 4.1; pass 1's run was marked, and WS-A11.1's
registration fix brings the 10 000 members' setup back, where WS-F4.3 measured 2 000): ms for the
four operations, the last column (the predecessor's, window 16 − window 0) − (the successor's,
window 16 − window 0) per member, WS-F4.3's 2 000 members (cf05b81) in parentheses:

| workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | the parks, µs per member |
|---:|---:|---:|---:|---:|---:|
| 1 | 642 (44) | 1 419 (74) | 1 177 (67) | 1 155 (67) | 79.9 (15) |
| 15 | 715 (58) | 1 410 (80) | 1 281 (79) | 970 (65) | 100.6 (18) |

A member that parks costs 80 µs on one worker and 101 on 15 — five to six times the 15 to 18 µs of
2 000 members —, and the denials grew with the family too: a read of the predecessor's returned slot
64 µs a member under window 0 (22 at 2 000), of the successor's live grant 118 (34). A park's and a
denial's cost grow with the family's size, not per member alone — what grows (the registrations,
the grants, the waiting candidates) is not located by this pass (P1.2's, E.4).

### Conflict recovery (ADR-019 B.6, D.8; ADR-020 E: `tx_costs`, `commit_clock`, `family_costs`)

**An internal retry** (`tx_costs`' `retry`, 18:19, CPU 3.2 / 3.2), µs, 78b3f1b's in parentheses:
rollback 0.12 (0.12) with 1 undo entry, 0.46 (0.42) with 101, 3.21 (3.21) with 1 001, 30.83
(31.33) with 10 001, 0.12 (0.12) whatever was allocated (8 KiB to 1 MiB), 0.21 (0.25) with 1 000
cells read and written; re-entry 0.83–0.88 (0.79–0.96), 64 backoff yields. Unchanged: 0.12 µs
plus 3.1 ns per undo entry replayed.

**D.8's workload** (`commit_clock`, 18:17, every section quiet: 3.9 / 4.2, 4.0 / 3.5, 4.0 / 4.1),
run 2 of 78b3f1b in parentheses:

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| cells, disjoint | 1 | 2.51 (2.60) | 2.48 (2.52) | 0.99 | 0 / 0.141 |
| cells, disjoint | 15 | 13.27 (13.23) | 25.77 (27.67) | 1.94 (2.09) | 0 / 0.053 |
| cells, 1 024 | 15 | 8.12 (8.15) | 9.91 (9.98) | 1.22 | 0.357 / 0.538 (0.355 / 0.536), +51 % (+51 %) |
| cells, 64 | 15 | 1.40 (1.41) | 1.58 (1.60) | 1.13 | 4.383 / 5.388 (4.387 / 5.418) |
| cells, one id per attempt, disjoint | 15 | 12.36 (12.36) | 15.51 (15.69) | 1.25 (1.27) | 0 / 0.042 |
| cells, one id per attempt, 1 024 | 15 | 7.76 (7.88) | 9.02 (9.23) | 1.16 | 0.345 / 0.495 (0.343 / 0.496) |
| stripes, disjoint | 1 | 4.22 (4.61) | 4.17 (4.54) | 0.99 | 0 / 0.141 |
| stripes, disjoint | 15 | 12.74 (13.06) | 31.83 (36.15) | 2.50 (2.77) | 0.003 / 0.060 |
| stripes, 1 024 | 15 | 7.62 (7.59) | 8.95 (9.09) | 1.17 | 0.342 / 0.499 (0.337 / 0.495) |

D.8's rule decides as before — no-tick at most ×1.94 on disjoint commits at 15 workers, +51 %
aborts plus extensions on the 1 024-location mix — and the tick stays. The wasted work per commit
(D.9) is unchanged: on 1 024 locations at 15 workers 1.73 reads and 0.82 writes of aborted attempts
with the tick (1.72, 0.82), on 64 locations 24.5 and 9.6 (24.6, 9.7). The single-threaded rate over
stripes fell 8.5 % (4.22 against 4.61 M/s, 237 against 217 ns a commit): its eight reads each pay
the 2.5–3.4 ns more a transactional read costs since M6 (the "Transaction tracking" table below,
measured over eight environment sizes) — `Tx::read` asks the family's view and the witness on every
read (WS-T4.1 part 2, 7c8153d; WS-T4.2, de25cc2), a test each for an outer attempt —; over cells,
whose read costs twice a stripe's, the same 20 ns are 3.5 %.

**Closed children** (`family_costs`' `recovery`, its repeat at 19:23, CPU 2.9 / 3.4 — the first run,
18:36, marked at its opening reading, 6.0 %, agrees within 4 % —, and `conflict`, 18:43, CPU 3.8 /
3.5), WS-F4.3's in parentheses: a re-execution under window 16 costs 13.6 µs beyond window 0 (13.8)
with no redo entries, 20.5 (20.2) with 16 and 113.6 (108.6) with 256; a doom costs the work it
discards and nothing measurable beyond it (−1, −9 and 8 ms with no redo entries, 6, −14 and −2 ms
with 64, within the runs' spread as before). Under full conflict, 50 000 bodies of 10 µs each
incrementing one counter, window 0 / window 16 take 684 / 1 335 ms on one worker (659 / 1 301), 887
/ 996 on 4 (872 / 982) and 968 / 1 132 on 15 (959 / 1 142), the inline loop 515 ms (520): unchanged.
The witness (`witness`, 19:24, CPU 3.4 / 3.5): a verdict entry recorded 15.6 ns (15.6), dropped as a
duplicate 13.8 (16.0), a datum 3.4 (3.3), dropped 2.5 (2.5), D.2's items 3 and 2 per entry 0.55 and
3.5 (0.5, 3.5).

### Fallback progress

Not applicable: Level 0 is disabled in 0.1 (ADR-021 A.2), and the staged-conformance statement says
so (`docs/conformance.md`); nothing to measure.

### Result and failure publication (ADR-019 L.3–L.7: `tx_costs`' failures; children: `sched_costs`)

**A failure across a transaction's boundary** (`tx_costs`' `failures`): the first run (18:21) was
marked (14.5 % before); the table is the repeat's (21:05, CPU 4.3 / 3.4), µs per failure, 20 000
failures per loop, with the medians and ranges of the eight environment sizes (19:04–19:22, four of
the eight sections quiet) beside it:

| failure | outside | inside | added beyond the empty transaction | eight sizes: median (range) | 78b3f1b | M6 round 1 (89e6034), inside |
|---|---:|---:|---:|---:|---:|---:|
| `Error signal: 'boundary'` (typed) | 1.85 | 18.55 | **15.71** | 15.5 (15.4–20.1) | 13.6 | 16.25–16.30 |
| `ConformancePayloadFailure`, 0 elements | 3.25 | 23.00 | **18.76** | 18.4 (18.2–24.1) | 15.8 | 19.10–19.75 |
| the same, 64 elements | 3.20 | 24.20 | **20.01** | 19.6 (19.4–20.7) | 16.4 | 19.95–20.25 |
| the same, 1 024 elements | 3.20 | 40.40 | **36.21** | 35.7 (35.4–35.9) | 32.4 | 35.10–35.15 |
| the reserved failure (L.7), against the same abort under a governor that never fires | 19.80 | 17.85 | −1.95 | −2.4 (−2.9 – −1.3) | −2.0 | — |

An exported failure costs 2 to 3 µs more than at 78b3f1b and at M6's round 1, believed (every size's
range starts above the old figures). The boundary's encoder and the rollback did not change since;
the image did — round 1 grew the corpus by a third, and the export's and the reconstruction's
Smalltalk side (the describers, `FailureDescription`, the escape schemas) runs over sends whose
cache placement moves with it, as the `Plain` loop's cross-check shows for its own ("Ownership
checks"). Not located by this pass (P1.2's builds and bisection, E.4 c). The size's cost is
unchanged: 17 ns per element of a bounded sequence.

**An independent child's result or failure**, observed (`sched_costs --runs 5 --only publication`,
18:47, CPU 4.7 / 4.3): 20 000 round trips on one parallel worker, each creating the child, running
it, settling it — its result published, its failure encoded at its boundary — and observing it;
medians of 5, the rows alternating.

| publication | µs per round trip | beyond the plain future's, µs |
|---|---:|---:|
| a SmallInteger through `value`, `([ i ] future) value` | 2.35 | — |
| the same through `awaitOutcome` (an `Outcome` as data) | 2.35 | 0.00 |
| a value validated for repeated sharing, `([ i -> 2 ] future) value` | 3.60 | 1.25 |
| a transfer result and its claim (`TransferResult build:`, the unit escrowed, `claim`) | 17.40 | 15.05 |
| a failed future's typed reconstruction (`Error signal:`, handled around `value`) | 10.30 | 7.95 |
| the same failure as data (`awaitOutcome`) | 8.50 | 6.15 |
| `ConformancePayloadFailure` with a bounded sequence of 64 elements, typed | 14.70 | 12.35 |

A failure's export (the trusted encoder at the child's boundary, F.3) and its description cost
about 6 µs, its typed reconstruction and signal 1.8 µs more, 64 elements of payload 4.4 µs more —
the same order as an exported failure at a transaction's boundary (above: 15.7 µs, of which the
rollback and the boundary's own work); a transfer result costs its region, unit and escrow, the
`TransferResult build:` alone 13.1 µs of it ("Context establishment").

### Garbage collection (§29.1, D31: `gc_costs`, new)

**Pauses over live heaps** (`gc_costs --runs 5 --only heap`, 22:02 on 1c7dbcf — B6.3 merged —,
CPU 3.2 / 3.7; the three runs on the M7.0 base, 19:37, 19:49 and 20:47, each marked at one bracket,
agree within 1 %): a graph of small objects held by the invoking process — pages of 1 000 Arrays of
16 slots (144 bytes) — built, one collection forced to settle it, then R collections forced and
timed by the doit's clock; the workers other than the invoker's idle, their roots lent; medians of
5, the worker counts alternating. The live heap is the graph and the image's own (about 10 MB, the
`roots` section's base). Pass 2 read WS-A11.1's counters (`RuntimeDiagnostics collections`; the
same section on e319680, 2026-10-27 14:12, CPU 2.6 / 3.9; its five other runs that day, each
marked at one bracket, all within 1 % of it): the runtime's own pause per
collection equals the doit's wall time within 0.1 ms — the stop and the restart cost nothing
measurable beside the copy —; the live heap after a collection is the graph, its pages (8 bytes an
object) and the image's 10.5 MB — 20.5, 116.0 and 1 066.5 MB —, so 0.31 to 0.34 ms of pause per MB
live; and a collection visits 2 319 roots on one worker, 2 421 on 4 and 2 795 on 15, 34 more per
worker (each worker's lent roots). Its times: 6.35 / 6.50 / 6.60 ms for 10 MB, 38.1 / 38.9 / 39.2
for 100 MB, 352.6 / 360.4 / 363.6 for 1 GB on 1 / 4 / 15 workers, within 1 % of the table's.

| graph | objects | 1 worker, ms | 4 workers, ms | 15 workers, ms | ms per MB live (1 worker) |
|---:|---:|---:|---:|---:|---:|
| 10 MB | 73 000 | 6.40 | 6.35 | 6.55 | 0.32 (20 MB live) |
| 100 MB | 729 000 | 37.9 | 38.7 | 38.7 | 0.34 (110 MB) |
| 1 GB | 7 282 000 | 352.4 | 360.6 | 360.2 | 0.35 (1 010 MB) |

A pause grows with the live heap — 0.35 ms per MB, about 2.8 GB/s, 48 ns per object of 144 bytes,
the single collector's copy (ADR-011: 80 MB, 2.0 M objects in 65 ms, 1.2 GB/s, 32 ns per object
under 16 allocating workers) — and barely with the workers: 2–3 % more from 1 to 15, the handshake
and the lent roots of idle workers.

**Pauses against the root set** (`gc_costs --only roots`, 19:37, CPU 3.4 / 3.2): in-process, the
kernel image booted under the reference executor, each kind in a fresh session grown to a burst's
peak — 10 000 records (4 000 actors: the in-process ledger's actor table holds 4 096) — and
released; each shared root source traced alone with a counting visitor (median of 5, outside a
collection), and the collection's pause (`Heap::stats`, the copy with the world stopped; the mean of
5 forced collections). Pass 2 ran the section seven times over three holds (2026-10-27 on e319680):
every run was marked, its closing reading 5.0 to 15.1 % — the in-process sessions' own end, the
section lasting 2 to 12 s —, and its numbers agree with the table's within a few % (the children's
peak pause 4.91 ms, the leases' 5.62, the released rows 2.88 to 3.06 ms): this table, unmarked,
stands.

| kind (records at the peak) | state | roots: authority / world / scheduler / ledger | µs per trace: authority / world / scheduler / ledger | pause, ms | live, MB |
|---|---|---|---|---:|---:|
| children, futures parked on a gate (10 000) | base | 6 / 0 / 0 / 20 | 0.0 / 0.0 / 0.2 / 0.2 | 3.10 | 10.0 |
| | peak | 8 / 2 / 190 015 / 20 022 | 0.0 / 0.0 / 423.3 / 43.0 | 4.95 | 13.0 |
| | released | 10 / 5 / 15 / 20 | 0.0 / 0.1 / 0.4 / 0.2 | 3.24 | 10.5 |
| endpoints, pending `TransferReceiver`s (10 000) | base | 6 / 0 / 0 / 20 | 0.0 / 0.0 / 0.2 / 0.1 | 2.98 | 10.0 |
| | peak | 9 / 2 / 16 / 30 022 | 0.0 / 0.0 / 0.2 / 52.3 | 3.21 | 10.5 |
| | released | 10 / 5 / 15 / 20 | 0.0 / 0.1 / 0.4 / 0.2 | 2.98 | 10.0 |
| leases and grants, forks under a read-only borrow (10 000) | base | 6 / 0 / 0 / 20 | 0.0 / 0.0 / 0.2 / 0.1 | 2.96 | 10.0 |
| | peak | 10 / 2 / 190 053 / 30 035 | 9.8 / 0.0 / 500.8 / 57.4 | 5.55 | 14.0 |
| | released | 10 / 5 / 15 / 20 | 0.0 / 0.1 / 0.4 / 0.4 | 3.19 | 10.0 |
| actors, idle, then closed (4 000) | base | 6 / 0 / 0 / 20 | 0.0 / 0.0 / 0.2 / 0.1 | 3.29 | 10.0 |
| | peak | 4 008 / 2 / 55 / 20 025 | 6.5 / 0.0 / 0.3 / 31.5 | 3.33 | 10.0 |
| | released | 10 / 5 / 15 / 20 | 0.3 / 0.0 / 0.4 / 1.2 | 3.06 | 10.0 |
| regions, explicit `OwnedRegion`s (10 000) | base | 6 / 0 / 0 / 20 | 0.0 / 0.0 / 0.2 / 0.1 | 2.97 | 10.0 |
| | peak | 10 009 / 2 / 16 / 22 | 17.4 / 0.1 / 0.3 / 0.2 | 3.56 | 11.5 |
| | released | 10 / 5 / 15 / 20 | 0.6 / 0.1 / 0.3 / 0.1 | 2.96 | 10.0 |

Live records cost the pause what their roots and the objects behind them cost: a parked process 19
roots and its stack, 0.09–0.12 ms of pause per 10⁴ roots with the stacks copied (children, leases);
an endpoint three roots, 0.08 ms per 10⁴; an actor six, 0.02 ms; a region one control object, 0.59
ms per 10⁴ with what it holds; the traces themselves are small — the scheduler's walk 42 ns per
parked process (2.2 ns per root), the ledger's 4–5 ns per record —, so 10 000 live obligations cost
0.04 to 2.6 ms of pause, what 0.1 to 7 MB of live heap costs. **The roots that follow a peak**
(ADR-011's note) are measured apart in the released rows: after 4 000 actors the ledger's trace (the
actor table's walk to its high-water mark) takes 1.2 µs against 0.1–0.2 at the base, after 10 000
regions the authority tables' (the `regions` map's buckets) 0.6 µs against 0.0, after 10 000
children the scheduler's 0.4 against 0.2 µs, after 10 000 grants 0.4 against 0.1 — microseconds
against pauses of 3 ms, below 0.05 % each and below the pause's own spread (the released rows'
pauses, 2.96 to 3.24 ms). The ledger's slabs, live bitmaps since A15–A16, follow their live records:
0.2 µs after every burst. E.4 (g)'s rule weighs them (P1.2).

**Collections against the allocation rate** (`gc_costs --only rate`, 19:39, CPU 3.1 / 4.4): G.5's
10 µs bodies, K = 100 000, each allocating 16 Arrays of 16 slots (2 304 bytes; 220 MB per
operation), as `parallelCollect:` callbacks and as futures (batches of 10 000); collections counted
by a forced collection on either side; medians of 3.

| bodies | workers | elapsed, ms | collections | per second | allocated, MB/s | collections per MB |
|---|---:|---:|---:|---:|---:|---:|
| allocating callbacks | 1 | 1 558 | 9 | 5.8 | 141 | 0.041 |
| | 2 | 813 | 9 | 11.1 | 270 | 0.041 |
| | 4 | 435 | 9 | 20.7 | 505 | 0.041 |
| | 8 | 245 | 5 | 20.4 | 897 | 0.023 |
| | 15 | 177 | 5 | 28.2 | 1 241 | 0.023 |
| allocating futures | 1 | 1 866 | 11 | 5.9 | 118 | 0.050 |
| | 2 | 1 009 | 11 | 10.9 | 218 | 0.050 |
| | 4 | 581 | 14 | 24.1 | 378 | 0.064 |
| | 8 | 545 | 10 | 18.3 | 403 | 0.046 |
| | 15 | 560 | 10 | 17.9 | 392 | 0.046 |

Collections per second follow the aggregate allocation rate — 6 a second at 120–140 MB/s on one
worker, 18 to 28 at 400 MB/s to 1.2 GB/s on 15 — at one collection per 16 to 43 MB allocated: the
threshold grows with the workers, up to the initial size per worker (`Heap::collect`'s rule,
ADR-011 A.2), so 8 and 15 workers collect less often per MB. The allocating futures stop scaling
past 4 workers (3.2× on 4, 3.3× on 15: one producer, as the futures demo's 10 µs bodies), the
callbacks reach 8.8× on 15. Pass 2 reads the pauses' share with WS-A11.1's counters
(`gc_costs --only rate` on e319680, 2026-10-27 14:32, CPU 2.9 / 2.5; the same collections, the
times 1 to 5 % above the table's): the pauses are 1.9 % of the allocating callbacks' operation on
one worker, 3.6 % on 2, 6.9 % on 4 and 8 and **10.3 %** on 15, and 1.6 to 5.9 % of the futures'.
A collection stops every worker, so its share grows with the speed-up the workers give.

**The pauses' share of G.5's run** (`gc_costs --only serial`, pass 2: 2026-10-27 13:28 on e319680,
CPU 4.9 / 3.2; the first run, 13:25, marked at its opening reading, 5.5 %, agrees within half a
point): G.5's program verbatim — compute-only callbacks, K = 100 000 (200 000 for the 1 µs bodies,
10 000 for the 100 µs) —, its operation bracketed by `RuntimeDiagnostics collections`; medians of
3, the rows alternating.

| body | workers | inline, ms | elapsed, ms | speed-up | collections | pauses, ms | serial fraction of the operation | live after, MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 1 | 1 080 | 1 166 | 0.93× | 1 | 3.85 | 0.33 % | 11.5 |
| 10 µs | 4 | 1 091 | 306 | 3.57× | 1 | 3.89 | 1.27 % | 11.5 |
| 10 µs | 15 | 1 111 | 105 | 10.58× | 1 | 4.51 | **4.29 %** | 11.5 |
| 1 µs | 15 | 289 | 59 | 4.90× | 1 | 5.56 | 9.42 % | 13.1 |
| 100 µs | 15 | 1 086 | 88 | 12.34× | 0 | 0 | 0 | — |

G.5's operation collects once — a pause of 3.9 to 5.6 ms over an 11.5 MB live heap —, so the pause
is a serial fraction that grows with the speed-up: 0.3 % of the operation on one worker, 1.3 % on 4,
4.3 % on 15 (9.4 % for the 1 µs bodies, whose operation is shorter); without it the 10 µs bodies
would reach 11.1× on 15 workers instead of 10.6×. The 100 µs bodies' 10 000 callbacks do not
collect.

### The tag budget's horizon (E.4 h; D37, question 10)

**What is counted.** `RuntimeDiagnostics tagBudget` (slice WS-A11.1: `{ issued. retired. credits.
remaining }`). An image lineage can issue 2³² − 3 subdivision tags (ADR-001's 32-bit tags, ADR-018
G.3) and reissues none — a region's tag stays spent after the region retires; the census and the
reissue are M8's (D37, question 10) —, so the horizon is the tags still available, 4 294 967 286
in a fresh kernel image (its build and boot issued 7), over a workload's rate: the hours of that
work, without a pause, before the lineage's next region creation fails with `ResourceExhausted`
(G.3). A child spends a tag when it allocates — its default region is created at its first
allocation, from the credit its admission secured; a child that settles without allocating hands
the credit back (G.3) —, and the tag stays spent when the region retires.

**Structured operations and futures** (`sched_costs --runs 5 --only horizon`, 2026-10-26 23:14 on
e319680 — WS-A11.1 merged —, CPU 4.5 / 3.5; the budget read around the operation; medians of 5,
the workloads alternating run by run):

| workload | workers | operation, ms | tags issued | retired by the reading after it | tags per second | horizon, hours |
|---|---:|---:|---:|---:|---:|---:|
| G.5's program, 10 µs bodies, compute-only callbacks (K = 100 000) | 1 | 1 166 | 0 | 0 | 0 | — |
| | 15 | 110 | 0 | 0 | 0 | — |
| the same, each callback allocating one small object (E.4 f) | 1 | 1 308 | 100 000 | 99 840 | 76 450 | 15.6 |
| | 15 | 158 | 100 000 | 99 979 | 632 900 | **1.9** |
| ADR-011's futures demo, 10 µs bodies (100 000 futures in batches of 10 000) | 1 | 1 495 | 0 | 0 | 0 | — |
| | 15 | 539 | 0 | 0 | 0 | — |

Compute-only callbacks and futures spend no tag; a callback that allocates one Array spends one,
its region retiring as the callback settles. At G.5's pace on 15 workers that is 633 000 tags a
second: **a lineage running allocating callbacks without a pause exhausts its tags in 1.9 hours**,
15.6 hours on one worker.

**The stage-6 soak** (ADR-021's notes of slice P1.1, departure 8): its selection — the 37 filters
of `scripts/stage6-gate.sh`, 108 test classes, 884 tests — composed in the same run (`manytalk run
--workers 15`, a run per class, every test a `Task` of its own, three passes): **8 350 tags issued
per pass**, that is per seed, 6 382 of them retired by the class's last reading. The composition's
own time is not the soak's — it neither clears the checkpoint trace between tests nor times them
out, as `manytalk test` does, so `TaskSchedulingTest`'s second pass waits on a checkpoint its first
arrived at (stopped, its 9 tests not counted) —, so the rate's denominator is the soak's own wall
time (2026-10-27 14:16, CPU 4.4 / 4.8; the first run, 13:42, took 198.5 s and read 5.6 % after its
own exit): `manytalk test --parallel --seeds 1..100` with the gate's filters, 893 tests (849
passing, 44 skipped), 197.3 s, **1.97 s a seed**: 4 230 tags a second, **a horizon of 282 hours**
(twelve days) of soaking without a pause.
One `manytalk test` run is one lineage: the gate's 1 000 seeds spend 8.4 million tags, 0.19 % of
the budget.

**A browser session** (2026-10-27 13:45, CPU 4.8 before; `browser_session.sh 10`): a throw-away
`manytalk serve` on port 8799 over a fresh image, ten minutes of `tools/browser_check.py`'s legs in
a loop — the default leg, `--two-tabs`, `--regions`, `--attempts` and `--edit`, twelve of each,
every one exiting 0; headless Chrome on DevTools port 9345 —, `RuntimeDiagnostics tagBudget` read
through the WebSocket protocol before and after, the server stopped by its pid: 1 312 tags issued
in 606 s (1 233 retired), **2.2 a second**, a horizon of 551 000 hours — 63 years.

**The horizon.** A lineage's tags go where children allocate: G.5's program with allocating
callbacks exhausts them in 1.9 hours on 15 workers and 15.6 on one, the soak in 282 hours, a browser
session in decades; compute-only callbacks and futures spend none. The known limits' sentence (D7's
statement, H1's CHANGELOG): *an image lineage issues at most 2³² − 3 region tags and reissues none
before M8 (D37, question 10); every child process that allocates spends one, so parallel callbacks
that each allocate exhaust a lineage in about two hours on 15 workers (sixteen on one), while
compute-only callbacks and futures spend none, the stage-6 soak about 8 400 a seed (twelve days of
soaking) and a browser session about 130 a minute (decades).*

### The two ratified numbers and the owner's target (E.3; D37, question 3)

From `family_costs --runs 3 --only scaling` (18:38, CPU 4.2 / 4.2), medians of 3; in pass 2 the
same rows on 15 workers (`--workers 15`, 2026-10-27 on macOS 27.2) with 4ff745d's binary and image
(13:36, CPU 4.8 / 3.9) and with the branch's merged with WS-A11.1 (e319680; 13:33, CPU 3.8 / 3.1):

| check | measured | criterion | WS-F4.3 (cf05b81) | pass 2: 4ff745d | pass 2: WS-A11.1 merged |
|---|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5) | **10.17×** | at least 8× | 10.23× | 10.34× | 10.52× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2) | **7.86×** | at least 7× | 7.95× | 7.69× | 7.93× |
| **the owner's target**: G.5's 10 µs bodies inside one transaction on 15 workers, M4 parity | **1.79×** (window 16; 0.54× under window 0) | at least 8× | 1.78× | 1.82× (0.54×) | 1.95× (0.57×) |

Pass 2 tells the system's move from the code's: 4ff745d's binary on macOS 27.2 gives what it gave
on 27.0 within 2 %; the tree with WS-A11.1 gives 10.52×, 7.93× and 1.95×, its operations within −1
to +4 % of 4ff745d's (the target's 569 ms against 574) while the inline loops they are divided by
run 5 to 7 % slower (1 094–1 107 ms against 1 023–1 044) — the placement WS-A11.1's notes report for
`family_costs`' inline loop —: the speed-ups' rise is the denominator's, not the family's.

Both regression checks hold. **The gap A11.2 was to close**: the target asks for 128 ms or less
where the operation takes 573 — 4.5 times faster on 15 workers, 1.79× to 8× —, and the family's
speed-up falls from 2.47× on 4 workers to 2.15× on 8 and 1.79× on 15 where M4's rises to 10.17×. The
bound is the one ADR-020 Q.2 and WS-F4.3's profiles named: the owner, one process establishing every
member in order, its establishment slowed past 4 workers by the locks every worker's members take
too. The levers E.4 (d) names: the structural ones — a head establishing itself, a delta published
as an immutable snapshot, a family chunk for the members' small allocations, a larger window — and
the three local bottlenecks — the pass trace's clock read at every unscripted checkpoint in parallel
mode (`Scheduler::pass_unscripted`), the verdict filter's SipHash (`WitnessLog::way`), the member's
first chunk of 128 words (102 unused per member, measured again above). This pass changes nothing of
them (E.4, P1.2's experiments, A11.2's fixes). WS-A11.2, merged after this pass, has the family's
members establish their own successes and raised the target's row to 6.02× on 15 workers: its notes
carry the later numbers, and P1.3 measures the release candidate.

### What moved beyond noise, and what this pass did

Every row that moved was measured again over eight environment sizes (above) before it was believed;
none was decided on (E.4's rules are P1.2's).

1. **The `Plain` loop, +9.4 % against e4b4bfb** (78b3f1b: +0.8 %; M7.0: tx_costs' section 5–6 %
   slower than its base). Believed over eight sizes. The cross-check (`tx_costs --only plain` with
   this binary as both builds, its own image against one built from C8.0's corpus, 270a85f: 442
   classes and 4 294 methods against 538 and 5 830; 20:49, CPU 3.4 / 4.6, seven runs of each
   alternating) puts **the same binary 8.4 % faster over the smaller image** — 3 504 against 3 798
   ms, within 1 % of e4b4bfb's 3 480 —: the move is the image's, not the code's, M7.0's finding
   grown with round 1's corpus (the method cache indexes by the selector Symbol's address,
   `send::MethodCache::index`). Pass 2 confirms it the other way round (`tx_costs --only plain`,
   the branch merged with WS-A11.1 against 4ff745d's binary and image, 2026-10-27 13:39, CPU 2.9 /
   3.4): with B6.3's and A11.1's classes (541 and 5 953 methods) the loop takes 3 536 ms against
   4ff745d's 3 799 — 6.9 % faster, within 2 % of e4b4bfb's pass-1 figure —, and 4ff745d's 3 799
   equals pass 1's 3 798, so macOS 27.2 moved nothing here: the corpus moves the loop's placement,
   either way.
2. **A transactional read in the TM, +1.7 to 3.4 ns** (`tm_costs`: a binding 13.2 → 14.8, a stripe
   11.7 → 15.0 ns; ranges of 0.2–0.5 ns over eight sizes): the family view's lookup and the
   witness's test that every `Tx::read` makes since M6 (WS-T4.1 part 2, WS-T4.2). It accounts for
   `commit_clock`'s single-threaded commits over stripes, 8.5 % slower (eight reads a commit).
3. **A `var` class variable's and a class-side slot's read inside an attempt, +8 to 10 ns** at the
   image level (`tx_costs`' `detection`, every size quiet): the TM's 2–3 ns of item 2 and more that
   this pass did not locate.
4. **An exported failure at a transaction's boundary, +2 to 3 µs** (`tx_costs`' `failures`; also
   against M6's round 1): not located; the image's growth is the suspect (item 1).
5. **G.5's 10 µs bodies inside a transaction on one worker, +1.6 to 2.3 %** (`family_costs`'
   `scaling --workers 1` over eight sizes: window 0 1 317 ms, 1 305–1 340, against 1 287; window 16
   1 277, 1 265–1 293, against 1 257), while M4's rows are 2 % faster (1 092 against 1 117) and
   empty-bodied members unchanged (`members`): the bodies' work inside the attempt (items 2 and 3),
   not the member's bookkeeping — 0.2 to 0.4 µs a member of 10 µs. On 15 workers nothing moved
   (1.79× against 1.78×).
6. **Not moved**: the in-attempt `SharedStorage` read's 91 ns of the first run — the environment
   trap WS-F4.2 found on this row —, 20.8 ns (19.0–38.5) over eight sizes against 17.8, the TM's
   item 2. And `commit_clock`'s no-tick disjoint commits at 15 workers (25.8 against 27.7 M/s, the
   efficiency cores' spread): D.8's rule decides as before.

For P1.2 (E.4 c measures `tm_costs` and `tx_costs` under three builds, and bisects round 1's
in-attempt cost on the `rollback` rows if `#[inline]` does not recover it): items 1 to 5 are its
material; item 1 says a code-placement experiment must hold the image fixed — the method cache's
slots, not the interpreter, decide the `Plain` loop's 9 %, and pass 2's larger corpus took them
back. Pass 2 adds two for E.4: `parks`' cost per member grows with the family (80 to 101 µs a park
at 10 000 members against 15 to 18 at 2 000, "Speculative bookkeeping"), and a collection's pause
is 4.3 % of G.5's 10 µs operation on 15 workers and 10.3 % of the allocating callbacks'. This
section is the pass on the round-1 base: WS-A11.2's notes carry the later numbers of the rows it
moved, and P1.3 measures the release candidate.

## E.4's experiments and the release profile (slice WS-P1.2, main 1d12046)

ADR-021 E.4 (a), (b), (c), (f), (g) and F.4, slice WS-P1.2 (K's second slice of WS-P1): each
experiment as E.4 describes it, each rule applied as written, and the release profile 0.1 ships
written out. **The rules decide**: what a rule adopts is built here when it is local — `#[inline]`
(c), the profile —, and otherwise handed to slice A11.3 with its rule's threshold, to be measured
again after the build; a decided "stays" changes nothing. E.4 (d), (e) and (h) are slices A11.2,
A11.4, A11.1 and P1.1's. This section's heading leaves out the words `tools/baseline_check.py`
looks for, so the baseline it reads stays pass 1's until P1.3 adds the release candidate's.

**The tree.** Main 1d12046 (rounds 1 and 2 merged but this slice and A11.3; 546 classes, 6 309
methods, layout 8). Main moved twice while the slice measured, both merged before the final
verification (7cce792): to 1e8a3b9 (slice WS-A11.4: documents and tools only) and to 2b8b868
(slice WS-K7: the corpus four methods larger, 6 313, and `crates/manytalk`'s output; no runtime
crate). The rows a corpus change can move were measured again **on the merged tree** — C.1's
`Plain` loop, the owned loops and the failures of main 2b8b868 against the slice merged, the flag's
sound variant, E.4 (f) — and the others' verdicts cross-checked there ((b), F.4, `parks`, (g)'s
burst and the soak); the counts, the in-process `tm_costs` and `roots`, and the M6 pair's
in-attempt cost do not depend on the corpus. Every binary is a release build from a `git archive`
of the commit its table names, in a target directory of its own, `manytalk` beside its bench
binaries; the base binary is main 1d12046's. An experiment that compares binaries holds the image
fixed (P1.1's lesson: the corpus moves the method cache's placement): the image main 1d12046's
binary built from its corpus — on the merged tree main 2b8b868's —, unless a table names another.

**Method** (E.2; the sections above): the measuring lock shared with the other slices, taken first
and then held for a quiet reading — total CPU (user + sys) of the second sample of `top -l 2 -n 0
-s 2` below 5 % —, at most 25 minutes' wait and at most 60 minutes a hold, ten minutes between
holds, the groups back to back each from a quiet reading (a group that found none in five minutes
ended its hold); every section brackets itself with readings and is marked at 5 % or more, and no
table takes a row from a marked run — a marked section was repeated, or its marked rounds left out,
as each table says —; medians of 5 (`--runs 5`), the scaling rows medians of 3; builds and
operations alternating run by run; a row that moves between builds whose code on its path is
identical measured again over environment sizes (`P11_PAD`) before it is believed.

**Machine and runs.** The M4 Max above, macOS 27.2 (Darwin 27.2.0), rustc 1.99.1, the `bench`
profile (release: `opt-level = 3`, no LTO, 16 codegen units — the profile this slice writes out);
2026-10-27. The owner's monitors (`macmon`, `powermetrics`, iStat Menus) and macOS's daemons ran
throughout; macOS's media analysis (`mediaanalysisd`, about 3.4 cores for twenty minutes to an hour
at a time), a Time Machine backup and a large file copy kept the machine above 5 % for long
stretches, and two other checkouts' debug test runs ran during a hold's wait for quiet (another
worktree's 16:34–16:47, the main checkout's 17:20–17:36), which the holds waited out. Each group's
quiet reading and its sections' readings before and after; **bold** marks 5 % or more:

| hold | the lock | the first quiet reading | groups, each from a quiet reading (CPU %) | marked, so repeated later |
|---|---|---|---|---|
| A | 16:34–17:02 | 16:47, 4.8 % | the release build's time (4.8); `tm_costs` under the three builds, five rounds (4.3); `tx_costs` under the three builds (4.6); the M6 pair's `rollback` (4.1) | `tm_costs` runs (eleven of the 39 in Holds A and 2, left out of the medians); `Plain`; the M6 pair |
| 2 | 17:12–18:08 | 17:36, 3.6 % | `tm_costs`' `transactional`, three rounds (3.6); `Plain` under the three builds (3.9); the M6 pair over four environment sizes (no quiet reading in five minutes: run, every size marked) | `Plain`; the M6 pair |
| 3 | 18:18–18:26 | none (28–73 %: other checkouts' builds) | — (released to cut the groups short) | |
| 3b | 18:36–19:06 | 18:54, 4.5 % | the flag on the slice's tree (4.5); then no quiet reading in five minutes | the flag |
| 4 | 19:16–20:09 | 19:38, 4.6 % | 21 groups (2.1–4.9): (f), (b), the flag on both trees, (g)'s burst, roots and soak, `parks`, F.4, `Plain` under the three builds, the M6 pair over four sizes | (f); the burst; `parks` at 2 000; the M6 pair's 3 072 bytes; the flag's `Plain` and G.5 on main 1d12046 (each at one reading); the profiles (their doit's error) |
| H1 | 20:19–20:36 | 20:24, 3.6 % | (f) (3.6); (g)'s burst (2.7); `parks` at 2 000 (2.8); the M6 pair's 3 072 bytes (2.1); the flag's `Plain` on main 1d12046 (3.3); its owned loops and G.5 there (3.7); the profiles (no report: `sample` attached before the time limit's wrapper had exec'd, run again at 20:37 with the lock free) | (f); the flag's owned loops and G.5 on main 1d12046 (dropped once main moved) |
| M1 | 20:46–21:11 | 20:46, 3.4 % | on the merged tree: (f) (3.4); `Plain`, the owned loops, G.5 and the failures under four builds (2.3–3.2); (b) and F.4, `parks`, the burst and the soak on main 2b8b868 (1.9–3.5); `Plain` and G.5 over four environment sizes (1.8–4.9) | `Plain` without a size and at 1 024 bytes; G.5 at 1 024 and 2 048 |
| M2 | 21:21–21:26 | 21:21, 2.3 % | the four repeated (2.3–4.0) | `Plain` at 1 024 bytes again (left out) |

**The rules at a glance** (each decided under its table below):

| experiment | the rule's quantity | measured | the rule | outcome |
|---|---|---:|---|---|
| E.4 (a), the placement | misses from collisions, the highest workload | 0.000 49 % (the soak's) | > 0.5 %: hash or 2-way | **stays**, direct-mapped by `tag & 15` |
| E.4 (a), the home-tag flag | the sound variant's gain on `Plain`, and G.5 (one / 15 workers), on the merged tree | 2.3 %; G.5 2.0 / 2.1 % slower (0.9 % on `Plain` before the merge) | ≥ 2 % (10 % on the tight loop) without a loss elsewhere | **dropped** (recorded; branches kept) |
| E.4 (b) | the prefix check's share of the ASCII loop at 16 K | 18.3 % (17.7 % on the merged tree) | > 10 % | **the ASCII mark adopted**, for A11.3 |
| E.4 (c) | `#[inline]`'s share of thin LTO's gain on the shared-read rows | 109 % | ≥ 80 %: `#[inline]`; < 50 %: thin LTO | **`#[inline]` adopted**, built (f520bc9); `lto = false` |
| E.4 (c), round 1's cost | the M6 pair's in-attempt difference, without / with `#[inline]` | 1.5–2.7 % / 0.0–0.5 % | bisect if `#[inline]` does not recover it | **recovered** by `#[inline]` |
| E.4 (f) | allocating callbacks' share of compute-only callbacks' speed-up, 15 workers | 69.5 % | ≥ 90 %: not needed | **the worker-local batch**, for A11.3 |
| E.4 (g) | the largest share of a pause after a burst | 0.04 % (the family's first chunks ≤ 3 %, noise) | > 5 %: fix | **recorded**, none fixed |
| F.4 | a shared region's gain over ADR-014's items 1–3 | 0.7–1.6× (9× over a `SharedCache` lookup) | ≥ 2× and a kernel class asking | **recorded**, nothing adopted |
| `parks` (no rule) | a park, µs a member, at 2 000 / 10 000 members | 14.5–16 / 81–96 | locate the cause | **located**: every access walks the family's grants (`of_region`, `ranges_of`), the admission validates them in pairs; for M8 |

### E.4 (a): the barrier's cache placement — the collision rate

**The counts** (the measuring build of the feature `barrier-stats`, 3fa4479 — main 1d12046 and the
feature's counters, nothing else —, `cargo build --release --features barrier-stats -p manytalk`;
2026-10-27 15:58–16:05). Counts do not depend on the machine's load, so these runs needed no quiet
reading. Each report is the line `manytalk` writes as its command returns under
`MANYTALK_BARRIER_STATS` (`docs/development.md`). The workloads: the whole suite under each
executor (`manytalk test`, 1597 tests: 1553 passing, 44 skipped under both, as on main); ADR-018
G.5's program (10 µs bodies, K = 100 000) outside a transaction on 15 workers and on one, and inside
one transaction on 15 (window 16); the stage-6 soak's selection over 20 seeds (`manytalk test
--parallel --seeds 1..20` with `scripts/stage6-gate.sh`'s 40 soak filters: 929 tests, 885 passing,
44 skipped); a browser session (`tools/browser_check.py --edit` against a throw-away `manytalk serve
--port 8799`, headless Chrome on DevTools port 9345, every `ok` of the leg true, the server stopped
cleanly by the end of its standard input).

| workload | accesses | decided by the tag (values, runtime objects, region 0) | probes of the read and write sets | misses, % of the probes | first use | after a flush | **collision** | (way held another tag) | third set: hits / refills | verdicts never cached | refused | flushes | **collision rate** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the suite, reference executor | 120 830 811 | 21 128 918 | 99 701 893 | 28 941 (0.029 %) | 9 519 | 5 810 | **31** | 39 | 10 384 / 850 | 2 231 | 116 | 22 820 | **0.000 03 %** |
| the suite, parallel executor (15 workers) | 120 688 347 | 20 977 290 | 99 711 057 | 47 738 (0.048 %) | 9 365 | 4 976 | **38** | 47 | 30 167 / 846 | 2 231 | 115 | 19 913 | **0.000 04 %** |
| G.5's program, 15 workers | 200 190 | 100 033 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** | 0 | 0 / 0 | 0 | 0 | 16 | **0** |
| G.5's program, one worker | 200 203 | 100 034 | 100 169 | 4 (0.004 %) | 2 | 2 | **0** | 0 | 0 / 0 | 0 | 0 | 2 | **0** |
| G.5's program inside one transaction, 15 workers | 200 191 | 100 034 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** | 0 | 0 / 0 | 0 | 0 | 753 | **0** |
| the stage-6 soak's selection, seeds 1..20 | 145 733 169 | 29 608 494 | 116 124 675 | 455 377 (0.392 %) | 118 691 | 64 879 | **567** | 705 | 207 686 / 16 894 | 44 620 | 2 040 | 410 124 | **0.000 49 %** |
| a browser session (`--edit`) | 14 944 720 | 1 526 248 | 13 418 472 | 1 034 (0.008 %) | 169 | 865 | **0** | 0 | 0 / 0 | 0 | 0 | 774 | **0** |

A context remembers the last 8 distinct tags each way of its read and write sets admitted since its
last flush; no way forgot one in any workload (the counter `forgotten` stayed 0), so every
collision is counted. **E.4 (a)'s rule** asks for more than 0.5 % misses from collisions in any
workload before the placement changes: the highest rate is the soak's, 567 collisions in 116
million probes, 0.000 49 % — a thousand times below. **The placement stays** — direct-mapped by
`tag & 15`, ADR-002's default; nothing is built, no amendment. The misses that do occur are a tag's
first use in a process (child processes start with empty caches) and its first use after a flush —
at a park, a safepoint, a grant's acceptance or return: the runtime's way of carrying a verdict
change to the caches —, the third set's hits for shared regions' tags, and the verdicts never
cached (writes under a lease, range-checked storage), together under 0.4 % of the probes in the
busiest workload. G.5's callbacks make no protected access of their own (their bodies touch
temporaries only): its hundred thousand probes are the invoker's.

### E.4 (a): the per-method home-tag flag (a prototype, on side branches)

**The prototype.** The Rust toolchain marks a method or block whose bytecodes access `self`'s
slots — bit 16 of its `NUM_TEMPS` SmallInteger, set at lowering from the bytecodes
(`mt_bytecode::layout::home_tag_flag`) and masked by every reader; every protected access a method's
own bytecodes make is to `self`'s slots (a global is region 0 or immutable, an outer temporary a
runtime-protected context), so the flag marks the code that has a receiver-variable bytecode. An
activation of such code checks once whether its receiver is the process's own storage — its tag the
home's, or a structured child's default lease's — and records it in the frame; its
receiver-variable bytecodes then read and write without the barrier's dispatch, an attempt's mode
still told of an owned write first. Two variants: **the upper bound** (branch `p1.2-home-tag-flag`,
f63ab9d), E.4 (a)'s words as they stand — nothing re-checked during the activation, so a grant
accepted meanwhile that suspends the owner's own access is not honoured —, and **the sound variant**
(407ae4f), which also asks the write set at activation and skips only while the context's caches
have not been flushed since (a flush count in `AuthorityContext`, compared at each access): a
suspending grant's acceptance flushes the caches, which ends the skipping as it ends the cached
admission. Both prototypes pass the whole suite (1597 tests, 1553 passing, 44 skipped); no test
exercises the upper bound's gap. The flagged image the prototype's binary builds from main
1d12046's corpus is the unflagged one's size, every object in its place (1 710 bytes differ, the
flag bits); each prototype's binary also ran the unflagged image — **its control**: the
prototype's code without the skip. Measured on three trees: the slice's with `#[inline]` (f520bc9;
the prototypes rebuilt on it as d2cbc0b and 4fdb0c3, branch `p1.2-home-tag-flag-inline`), main
1d12046, and the slice merged with main 2b8b868 (the sound variant only), the tree a build would
land on once main had moved.

**On the slice's tree** (`tx_costs --runs 5 --only plain` / `g5` / `rollback --build
inline-base=… --build bound-control=… --build bound=… --build sound-control=… --build sound=…`,
the five alternating run by run; Hold 4, 19:40–19:51, every section quiet: 2.6 / 3.0, 2.7 / 2.6,
2.3 / 2.4 %):

| build | C.1's `Plain` loop, ms | against the base | the tight owned loop outside an attempt: read / first write / repeated write, ms | G.5, one worker: elapsed, ms | G.5, 15 workers: elapsed, ms (speed-up) |
|---|---:|---:|---:|---:|---:|
| base: the slice's tree (f520bc9) | 2 978 | — | 814 / 944 / 923 | 1 001 | 96 (9.96×) |
| the upper bound's control | 3 021 | +1.4 % | 808 / 921 / 911 | 1 009 | 95 (10.04×) |
| **the upper bound** | 2 910 | **−2.3 %** | 810 / 923 / 913 | 998 | 97 (9.79×) |
| the sound variant's control | 3 013 | +1.2 % | 819 / 942 / 921 | 1 023 | 95 (10.09×) |
| **the sound variant** | 2 950 | **−0.9 %** | 820 / 941 / 926 | 1 009 | 99 (9.88×) |

**On main 1d12046** (the same command with the base's builds — base, f63ab9d's and 407ae4f's
binaries over the unflagged and the flagged image; the tight loop: Hold 4, 20:04, 2.2 / 3.3 %;
`Plain`: Hold H1, 20:28, 2.2 / 3.7 % — Hold 4's run, marked at its closing reading, agrees within
1 % —; G.5's two runs were marked, at a reading each):

| build | `Plain`, ms | against the base | the tight owned loop: read / first write / repeated write, ms | against the base |
|---|---:|---:|---:|---:|
| base: main 1d12046 | 3 496 | — | 918 / 1 043 / 1 021 | — |
| the upper bound's control | 3 508 | +0.3 % | 937 / 1 094 / 1 056 | +2.1 / +4.9 / +3.4 % |
| **the upper bound** | 3 380 | **−3.3 %** | 940 / 1 096 / 1 056 | **+2.4 / +5.1 / +3.4 %** |
| the sound variant's control | 3 493 | −0.1 % | 916 / 1 073 / 1 035 | −0.2 / +2.9 / +1.4 % |
| **the sound variant** | 3 368 | **−3.7 %** | 917 / 1 069 / 1 033 | **−0.1 / +2.5 / +1.2 %** |

**On the merged tree**, the tree a build would now land on (main moved to 2b8b868 meanwhile, whose
corpus moves the dispatch-bound loop's placement): the sound variant applied to it (f520bc9..4fdb0c3
over 7cce792) beside the slice merged, both over the image main 2b8b868's binary builds from its
corpus and the sound variant's binary over the flagged image it builds from the same corpus (1 710
bytes differ again); `Plain` and G.5 over four environments — `P11_PAD` of 0, 2 048 and 3 072 bytes
and none for `Plain` (the 1 024 bytes' section was marked twice at its closing reading, its runs
−2.4 and −1.8 %), 0 to 3 072 for G.5 —, the median and range; the tight loop at one size (Hold M1,
20:48, 2.0 / 1.5 %). Hold M1, 20:48–21:11, and Hold M2, 21:21–21:26, every section of the table
quiet (1.5 to 3.8 % before and after):

| build | `Plain`, ms | against the base | the tight owned loop: read / first write / repeated write, ms | G.5, one worker: elapsed, ms | against the base | G.5, 15 workers: elapsed, ms | against the base |
|---|---:|---:|---:|---:|---:|---:|---:|
| base: the slice merged (7cce792) | 2 969 (2 935–3 009) | — | 813 / 936 / 925 | 992 (980–1 022) | — | 95 (95–98) | — |
| the sound variant's control | 3 003 (2 906–3 024) | +1.1 % | 810 / 938 / 915 | 1 007 (1 001–1 007) | +1.5 % | 96 (95–98) | +0.5 % |
| **the sound variant** | 2 901 (2 859–2 920) | **−2.3 %** | 811 / 937 / 918 | 1 011 (1 005–1 021) | **+2.0 %** | 97 (97–97) | **+2.1 %** |

What the skip saves is the barrier's dispatch on the receiver-variable bytecodes of
`OrderedCollection`'s `addLast:`, `removeFirst`, `size` and `isEmpty` in the `Plain` loop: against
its own control 2.1 % on the slice's tree and 3.4 % on the merged one (the upper bound 3.7 % on the
slice's); the mechanism costs 1.1–1.4 % on `Plain` where nothing is flagged on those two trees,
nothing on main 1d12046 (the frame's new fields written at every activation, the flag tested at
every receiver-variable bytecode); on G.5's operation the mechanism and the sound variant's check at
the activation of flagged code — the write set asked — cost about 2 % (the control alone 1.5 % on
one worker, 0.5 % on 15): G.5's bodies have no receiver-variable bytecode, but the code that runs
them does. The tight owned loop's accesses are primitives (`at:`, `at:put:`), whose own barrier the
flag leaves: it gains nothing there. The skip's gain moves with the image's placement as much as
with the binary — 0.9 % over main 1d12046's corpus on the slice's tree, 2.3 % over 2b8b868's —, as
P1.1 found the `Plain` loop does.

**E.4 (a)'s rule for the flag**: adopted when it gains at least 2 % on dispatch-bound code or 10 %
on the tight loop without a loss elsewhere; read on the sound variant, the one a build could ship
(the upper bound clears 2 % only by skipping the check soundness needs). On the merged tree it
gains **2.3 %** on `Plain` but runs G.5's operation **2.0 % slower on one worker and 2.1 % on 15**
(medians over four environments), nothing gained on the tight loop: a loss elsewhere. On the
slice's tree before the merge it gained 0.9 %, under 2 %; on main 1d12046 3.7 %, with the tight
loop's writes 1.2–2.5 % slower. On no tree does the flag gain 2 % without a loss elsewhere: **the
flag is dropped** — recorded, not built; the prototype's branches stay (`p1.2-home-tag-flag`,
`p1.2-home-tag-flag-inline`), nothing goes to A11.3.

### E.4 (b): constant-time indexing of long strings

`sched_costs --runs 5 --only strings` (Hold 4, 19:40, from a quiet reading of 2.6 %; the section 2.3
% before, 4.5 % after; main 1d12046's binary and image): a String of n copies of one character
built with `StringBuilder`, then `1 to: n do: [ :i | s at: i ]` (or `s size`) in passes repeated to
the calls given, one worker; ns per call, medians of 5, the rows alternating run by run.

| string | send | characters | calls | ms | ns per call |
|---|---|---:|---:|---:|---:|
| ASCII (`a`) | `at:` | 16 | 1 048 576 | 227 | 216.5 |
| ASCII | `at:` | 1 024 | 1 048 576 | 222 | 211.7 |
| ASCII | `at:` | 16 384 | 1 048 576 | 278 | **265.1** |
| non-ASCII (`ä`, two bytes in UTF-8) | `at:` | 16 | 1 048 576 | 244 | 232.7 |
| non-ASCII | `at:` | 1 024 | 262 144 | 237 | 904.1 |
| non-ASCII | `at:` | 16 384 | 16 384 | 187 | 11 413.6 |
| ASCII | `size` | 16 | 1 048 576 | 207 | 197.4 |
| ASCII | `size` | 1 024 | 1 048 576 | 206 | 196.5 |
| ASCII | `size` | 16 384 | 131 072 | 37 | 282.3 |
| non-ASCII | `size` | 16 | 1 048 576 | 224 | 213.6 |
| non-ASCII | `size` | 1 024 | 65 536 | 58 | 885.0 |
| non-ASCII | `size` | 16 384 | 16 384 | 172 | 10 498.0 |

An ASCII `at:` costs 216.5 ns in the loop over 16 characters — its prefix at most two words — and
265.1 ns over 16 384: the word-at-a-time prefix check (`<[u8]>::is_ascii` over the bytes up to the
index, 1 K words at the average index of 8 K) costs about **48.6 ns a character, 18.3 % of the
ASCII loop at 16 K**. A non-ASCII `at:` decodes its prefix, 11.4 µs a call at 16 K (a loop over
the characters of a 16 K string is quadratic: 0.19 s); `size` scans the whole string, ASCII 282 ns
at 16 K, non-ASCII 10.5 µs. **E.4 (b)'s rule** adopts the ASCII mark — a format kind set at
completion only (ADR-001's amendment), so that `at:` and `size` are O(1) for an all-ASCII `String`,
`Symbol` or `ByteArray` — when the prefix check costs more than 10 % of the ASCII loop at 16 K:
**18.3 % — adopted, for slice A11.3 to build** and measure again against the same threshold.
Non-ASCII strings keep O(index) `at:` (the 32-bit representation recorded for the day a hot path
needs it, E.4 b). On the merged tree (main 2b8b868's binary and image; Hold M1, 20:54, the section
2.1 % before, 2.8 % after) an ASCII `at:` costs 213.6 ns over 16 characters and 259.4 ns over
16 384: **17.7 %**, the same verdict.

### E.4 (c): `#[inline]` against thin LTO, and the release profile

**The builds** (ADR-019 D.9 "Inlining"; D34): the **current profile** — the slice's tree at
af5dd54, whose runtime is main 1d12046's (the measuring counters compile out) —; **`#[inline]`** on
the accessors a shared read crosses crates for — 0b4bf2d on the branch `p1.2-inline`:
`SharedHeap`'s `header0`, `header1`, `format`, `class_index`, `len`, `object_words`, `branch`,
`is_completed`, `tag`, `ident_hash`, `word`, `set_word`, `byte`; `Space::shape_at` behind every
inlined slot accessor (`slot`, `pointer_body`, `slot_seqcst`), with `body_words` and
`Shape::total_words`; `mt-core`'s header helpers on that path (`Header0`'s and `Header1`'s field
reads, `Format::from_u8`, `holds_oops`, `ClassIndex::get`) —; and **thin LTO**, af5dd54 under
`CARGO_PROFILE_RELEASE_LTO=thin` and `CARGO_PROFILE_BENCH_LTO=thin`. Each built from an empty
target directory of its own, `manytalk` and the benches.

**The release build's time** (`cargo build --release -p manytalk` from an empty target directory,
the three alternating, three rounds; Hold A, 16:47–16:48, from a quiet reading of 4.8 %):

| build | rounds, s | median, s | against the current profile |
|---|---|---:|---:|
| current profile | 7.23, 7.10, 7.22 | 7.22 | — |
| `#[inline]` | 7.13, 7.08, 7.21 | 7.13 | −1 % |
| thin LTO | 7.27, 7.27, 7.42 | 7.27 | +1 % |

Building the seven benches after it takes 4.2, 4.0 and 14.3 s: thin LTO links every bench binary
across all the crates. The release build is the one the rule weighs.

**`tm_costs`** (`--only ordinary,transactional --runs 3`, each build's own bench binary, the three
in turn: five rounds in Hold A, 16:48–16:54, and three more of `transactional` in Hold 2,
17:37–17:41): ns per access, the median over the rounds of each run's median of three timed runs
after a warm-up; the eleven of 39 section runs the bench marked (another checkout's tests ending,
then a file copy) are left out, so each value is the median of four to six unmarked rounds. The
shared-read rows E.4 (c) weighs first, then the rest:

| row | current profile | `#[inline]` | thin LTO | thin LTO's gain | `#[inline]`'s gain | recovered |
|---|---:|---:|---:|---:|---:|---:|
| a `var` binding's ordinary read (`plain_read`) | 9.62 | 5.26 | 5.16 | 4.46 | 4.37 | 98 % |
| a `SharedStorage` cell's ordinary read | 19.35 | 16.21 | 16.70 | 2.65 | 3.14 | 118 % |
| a region-0 slot's (a stripe's) ordinary read | 9.37 | 5.57 | 5.50 | 3.87 | 3.79 | 98 % |
| a transactional read with its read-set entry (64 per attempt), binding | 14.77 | 13.91 | 13.84 | 0.93 | 0.86 | 93 % |
| the same, cell | 24.74 | 20.71 | 21.62 | 3.12 | 4.03 | 129 % |
| the same, stripe | 14.74 | 11.80 | 12.19 | 2.55 | 2.94 | 115 % |
| **the six shared-read rows** | | | | **17.58** | **19.13** | **109 %** |
| the heap's relaxed accessor, read / write | 3.78 / 3.84 | 2.36 / 2.46 | 2.37 / 2.46 | | | 101 % / 100 % |
| the heap's SeqCst accessor, read / write | 3.76 / 3.87 | 2.44 / 2.38 | 2.42 / 2.50 | | | 99 % / 108 % |
| a binding's / a cell's / a stripe's ordinary write | 9.22 / 25.41 / 9.16 | 6.98 / 19.34 / 7.56 | 7.07 / 21.61 / 7.59 | | | 104 / 160 / 102 % |
| an attempt's begin and read-only commit, binding / cell / stripe | 4.29 / 4.67 / 4.28 | 4.29 / 4.50 / 4.25 | 3.62 / 3.82 / 3.60 | | | 1 / 19 / 4 % |
| a commit of one written location, binding / cell / stripe | 16.20 / 20.15 / 14.21 | 13.04 / 16.88 / 13.31 | 12.34 / 16.05 / 12.46 | | | 82 / 80 / 51 % |
| a redo write (8 per attempt), binding / cell / stripe | 8.99 / 15.09 / 8.93 | 6.21 / 11.67 / 7.26 | 8.57 / 14.12 / 8.68 | | | 663 / 353 / 655 % |
| a read-version extension at a read set of 64, binding / cell / stripe | 259.3 / 255.6 / 112.7 | 193.7 / 197.1 / 122.5 | 188.3 / 213.3 / 115.8 | | | 92 / 138 / — |
| the loop alone | 2.37 | 2.37 | 2.35 | | | — |

**E.4 (c)'s rule**: `#[inline]` is adopted when it recovers at least 80 % of thin LTO's gain on the
shared-read rows, thin LTO only when `#[inline]` recovers less than 50 % and the release build stays
under twice its time. `#[inline]` recovers **109 %** (every row 93–129 %): **`#[inline]` is
adopted** — built on the slice's branch (f520bc9), in the same commit as ADR-019's Evidence and
D34's note — and **thin LTO is not**; the profile keeps `lto = false`. Beyond the reads, `#[inline]`
gains as thin LTO does or more on most rows (a redo write, where thin LTO gains almost nothing, 2–4
ns); the attempt's begin and commit gain under thin LTO alone (0.7–0.9 ns: the tick and the orecs'
code it leaves out of line); one row is slower with it, a stripe's read-version extension at 64
reads (112.7 → 122.5 ns, thin LTO 115.8).

**The image-level rows** under the same builds (`tx_costs --runs 5 --only
rollback,detection,failures,plain --build current=… --build inline=… --build thin-lto=…`, the
three alternating round by round over the base image; Hold A, 16:54–17:01, the `rollback`,
`detection` and `failures` sections quiet: 4.0 / 2.7, 4.4 / 2.7, 3.1 / 4.8 %): ms per loop, and ns
added per operation inside `Transaction atomic:` less the empty transaction's share:

| row | current: outside / inside, ms | added | `#[inline]`: outside / inside | added | thin LTO: outside / inside | added |
|---|---:|---:|---:|---:|---:|---:|
| an empty transaction (400 000 attempts; ns added per attempt) | 60 / 453 | 982.5 | 53 / 394 | 852.5 | 50 / 396 | 865.0 |
| an owned write, first in the attempt (3 000 × 1 000) | 1 042 / 1 110 | 21.7 | 932 / 989 | 18.2 | 922 / 983 | 19.5 |
| an owned write, repeated | 1 023 / 1 092 | 22.0 | 921 / 964 | 13.5 | 899 / 950 | 16.1 |
| an owned read | 928 / 971 | 13.4 | 814 / 858 | 13.8 | 796 / 842 | 14.5 |
| a `SharedStorage` read (2 000 × 1 000) | 473 / 511 | 18.0 | 405 / 449 | 21.2 | 399 / 448 | 23.6 |
| a `SharedStorage` write | 734 / 769 | 16.5 | 629 / 671 | 20.2 | 628 / 684 | 27.1 |
| a `var` class variable read | 664 / 707 | 20.5 | 596 / 631 | 16.7 | 581 / 625 | 21.1 |
| a `var` class variable write | 721 / 750 | 13.5 | 637 / 659 | 10.2 | 622 / 657 | 16.6 |
| a class-side `var` slot read | 673 / 715 | 20.0 | 601 / 646 | 21.7 | 587 / 633 | 22.1 |
| a class-side `var` slot write | 853 / 890 | 17.5 | 740 / 766 | 12.2 | 734 / 771 | 17.6 |
| an exported failure, `Error signal:` (20 000; µs: outside / inside, added) | 1.90 / 19.70 | 16.8 | 1.60 / 16.80 | 14.4 | 1.55 / 17.65 | 15.2 |
| the same, `ConformancePayloadFailure`, 0 / 64 / 1 024 elements, µs added | | 17.4 / 19.5 / 37.5 | | 14.7 / 17.0 / 29.4 | | 15.7 / 17.9 / 31.0 |

Every loop runs 10–15 % faster with `#[inline]` and 11–17 % with thin LTO, outside an attempt and
inside it alike — the interpreter reaches the heap's accessors at every bytecode, so what a shared
read gains every send and every slot gains —; the added costs, differences of loops of about a
second (±2 ns), move both ways within their noise, but the exported failures, 2–8 µs cheaper (the
boundary's encoder and the reconstruction run over the same accessors).

**C.1's `Plain` loop** under the three builds (`tx_costs --runs 5 --only plain --build …`, the
builds alternating run by run over the base image; Hold 4, 19:45, the section 3.0 % before, 2.3 %
after — the two earlier sets, 16:59 and 17:41, were marked at a bracket and agree within 2 %):

| build | runs, ms | median, ms | against the current profile |
|---|---|---:|---:|
| current profile | 3 478, 3 477, 3 489, 3 471, 3 471 | 3 477 | — |
| `#[inline]` | 3 061, 3 002, 2 980, 3 086, 3 002 | 3 002 | **−13.7 %** |
| thin LTO | 2 903, 2 889, 2 888, 2 882, 2 881 | 2 888 | **−16.9 %** |

Thin LTO would run the dispatch-bound loop 3.8 % faster than `#[inline]` does; the rule weighs the
shared-read rows, where `#[inline]` recovers all of thin LTO's gain, and adopts `#[inline]` — the
3.8 % is for the owner (D37 question 5 confirmed a thin-LTO profile should the rule choose it; it
did not).

**The release profile**, as `Cargo.toml` now writes it: `[profile.release] opt-level = 3, lto =
false, codegen-units = 16, debug = false` — Cargo's defaults made explicit, the LTO line the rule's
— and `[profile.profiling] inherits = "release", debug = "line-tables-only"` for sample profiles
(`cargo build --profile profiling -p manytalk`, into `target/profiling/`). One finding: writing
out `codegen-units = 16`, the default's own value, changes the release binary's code — 3 136 bytes
more `__text` of 3.29 MB (0.1 %), the other three lines nothing, each line built alone over main
1d12046's sources (the binary's size 5 504 656 against 5 503 008 bytes) —, most likely because Cargo
then folds the setting into every crate's metadata hash, which seeds the codegen-unit
partitioning: the same code laid out anew. The rows that compare builds above were measured without
the section; the flag's measurement below runs the slice's tree with it (`inline-base`).

**Round 1's in-attempt access cost** (ADR-020 "Round 1's costs": an access inside an attempt 2–3 %
slower since WS-A10.2's merge, the hypothesis code generation). The three builds' `rollback` rows
above move inside and outside an attempt alike; the cost itself is a difference between two trees,
so it was measured on them: the X2.1 merge (92b886f, before WS-A10.2) and WS-A10.2's merge (31c3341)
— WS-A10.2's code is one commit (9082790), so that pair is the bisection of M6's round-1 merges —,
each built from its tree, both running the X2.1 merge's image (a binary experiment holds the image
fixed), and each again with 0b4bf2d's `#[inline]` patch applied (`patch -p1`, clean on both): the
four builds alternating round by round, `--runs 3`, over environment sizes of 0, 1 024, 2 048 and
3 072 bytes (Hold 4, 19:51–19:56, the first three sizes' sections quiet: 2.9 / 2.9, 2.4 / 2.2, 3.5 /
1.7 %; the fourth's, marked there at its closing reading, repeated in Hold H1, 20:26, 1.8 / 3.1 %).
ms per loop, the median over the four sizes (range), inside an attempt / outside:

| loop (3 000 × 1 000) | X2.1 merge: inside / outside | WS-A10.2 merge | **inside** | X2.1 + `#[inline]` | WS-A10.2 + `#[inline]` | **inside** |
|---|---:|---:|---:|---:|---:|---:|
| an owned read | 955 (952–957) / 918 | 974 (969–977) / 927 | **+2.0 %** | 856 (852–862) / 821 | 860 (857–862) / 833 | **+0.5 %** |
| an owned write, first in the attempt | 1 104 (1 101–1 113) / 1 065 | 1 121 (1 116–1 125) / 1 074 | **+1.5 %** | 985 (977–994) / 954 | 985 (981–989) / 962 | **0.0 %** |
| an owned write, repeated | 1 072 (1 069–1 077) / 1 032 | 1 100 (1 091–1 107) / 1 040 | **+2.7 %** | 959 (952–961) / 933 | 961 (954–962) / 943 | **+0.2 %** |

Without `#[inline]` the cost holds at every size — WS-A10.2's binary 1.5–2.7 % slower inside an
attempt, the ranges apart for the read and the repeated write, against 0.8–1.0 % outside; with the
patch on both trees the in-attempt loops agree within 0.5 % (the outside ones 0.8–1.5 % apart:
placement). **`#[inline]` recovers round 1's in-attempt cost**, and its cause is the code
generation ADR-020 supposed, most likely this: the in-attempt path calls across crates into
`mt-heap` — the attempt's mode asks `heap.tag` and the attempt's ownership before an owned write's
undo entry —, whose out-of-line calls and their placement WS-A10.2's larger crates (`mt-authority`'s
`fresh.rs` and `grants.rs` above all) moved; inlined, nothing is left to move. No bisection inside
9082790 was needed; nothing else is to fix.

**On the merged tree**: what the slice changes on main as it now stands — the slice merged with
main 2b8b868 (7cce792) against main 2b8b868, whose corpus slice WS-K7 grew by four methods (6 313),
which moves the dispatch-bound loop's placement —, both over the image main 2b8b868's binary builds
from its corpus (Hold M1): `tx_costs --runs 5 --only rollback` (20:48, the section 2.0 % before, 1.5
% after; the flag's two builds alternating beside them, above; the twins of `--only failures`,
20:52, agree within 1 %), `--only failures` (20:53, 2.4 / 2.1 %) and `--only plain` over four
environments, the flag's measurement above (21:01–21:22, 1.8 to 3.1 % before and after):

| row | main 2b8b868 | the slice merged | change |
|---|---:|---:|---:|
| C.1's `Plain` loop, ms (the median over four environments, range) | 3 460 (3 353–3 467) | 2 969 (2 935–3 009) | **−14.2 %** |
| an owned read, outside / inside an attempt, ms | 902 / 955 | 813 / 849 | −9.9 / −11.1 % |
| an owned write, first in the attempt | 1 024 / 1 109 | 936 / 978 | −8.6 / −11.8 % |
| an owned write, repeated | 1 002 / 1 074 | 925 / 953 | −7.7 / −11.3 % |
| an empty transaction, ns added per attempt | 987.5 | 862.5 | −125 ns |
| an exported failure, `Error signal:`, µs added inside an attempt | 16.29 | 14.14 | −2.2 µs |
| the same, `ConformancePayloadFailure` of 0 / 64 / 1 024 elements | 17.29 / 19.54 / 37.03 | 14.69 / 16.84 / 28.99 | −2.6 / −2.7 / −8.0 µs |

### E.4 (f): fresh subdivisions and the tables' write lock

`sched_costs --runs 5 --only subdivisions` on the tree A11.3 builds on — the slice merged with main
2b8b868 (7cce792), its binary over the image main 2b8b868's binary builds from its corpus; Hold M1,
20:46, the section 1.7 % before, 3.0 % after. The two runs on main 1d12046's binary and image, Hold
4 at 19:38 and Hold H1 at 20:24, were each marked at their closing reading (20.0 and 7.1 %) and
are not rows; they gave 73.3 and 74.6 % on 15 workers: ADR-018 G.5's program — K = 100 000 bodies
of L = 50 iterations (10 µs) — with
compute-only callbacks and with allocating ones, each answering `(Array with: acc) first`: one small
object, the callback's first allocation, which creates its default lease's fresh subdivision
(ADR-018 A9.1, G.3) under the authority tables' write lock. Through `manytalk run` on 1 to 15
workers, medians of 3 (G.5's method), the two programs alternating run by run; each program's
speed-up is over its own inline loop, the allocating loop allocating the same object in the
invoker's own region:

| workers | compute-only: inline, ms | elapsed, ms | speed-up | allocating: inline, ms | elapsed, ms | speed-up | **allocating / compute-only speed-up** |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 928 | 976 | 0.95× | 1 038 | 1 091 | 0.95× | 100.1 % |
| 2 | 947 | 515 | 1.84× | 1 032 | 556 | 1.86× | 100.9 % |
| 4 | 953 | 272 | 3.50× | 1 058 | 298 | 3.55× | 101.3 % |
| 8 | 961 | 145 | 6.63× | 1 053 | 178 | 5.92× | 89.3 % |
| 15 | 959 | 94 | 10.20× | 1 049 | 148 | 7.09× | **69.5 %** |

**E.4 (f)'s precondition**: allocating callbacks reach **69.5 %** of compute-only callbacks'
speed-up on 15 workers, below the 90 % at which the remedy is not needed: **the worker-local batch
of subdivision records and tag credits is slice A11.3's to build**, measured after it on this
section against the same 90 % (and every `tx_costs` and `family_costs` row no slower); this table is
its "before". The gap opens past four workers, as a section every callback enters once, serialised,
would: the 110 ms the allocations add to the inline loop on one worker (1 038 − 928 ms) add 54 ms to
the operation on 15 workers (148 − 94 ms), a speed-up of 2× where the computation reaches 10.2×.
With `#[inline]` the computation got faster and the section did not, so the share is lower than on
main 1d12046's binary (73.3 and 74.6 % in the two marked runs); P1.1's horizon measured the same
two programs (2026-10-26, e319680: 1 166 / 110 and 1 308 / 158 ms, 78 %).

### E.4 (g): collection against live heap and roots

**The roots that follow a peak** (ADR-011's note), each with its share of a typical pause after a
burst — what its trace costs after the release beyond the base, over the pause after the release —.
P1.1's `roots` table ("The §34.4 baseline, pass 1", "Garbage collection") decides the rule as it
stands; this slice reran the section on its own tree (`gc_costs --runs 5 --only roots`, in-process:
the bench's own runtime, the slice's with `#[inline]`; Hold 4, 19:58, the section 2.9 % before, 2.8
% after), which agrees within a few tenths of a µs:

| root that follows a peak | the burst (records at the peak) | trace after the release beyond the base, µs: P1.1 / this rerun | pause after the release, ms: P1.1 / rerun | **share** |
|---|---|---:|---:|---:|
| the actor table's high-water mark (the ledger's walk) | 4 000 actors, idle, then closed | 1.1 / 0.9 (+0.3 in the authority tables) | 3.06 / 3.05 | **0.036 % / 0.039 %** |
| `AuthorityTables::trace`'s regions map | 10 000 explicit regions | 0.6 / 0.6 | 2.96 / 3.10 | **0.020 % / 0.019 %** |
| the grant table's `by_lease` (the authority tables' trace) | 10 000 forks under a read-only borrow | 0.0 / 0.0 | 3.19 / 3.12 | **0 / 0** |
| the scheduler's slot shards | 10 000 futures parked on a gate | 0.2 / 0.1 | 3.24 / 3.28 | **0.006 % / 0.003 %** |
| (the ledger's slabs, live bitmaps since A15–A16, after the leases) | 10 000 leases and grants | 0.3 / 0.1 | 3.19 / 3.12 | 0.009 % / 0.003 % |

**The collection after a burst of G.5's members** (slice WS-A11.2's hand-over: every member of G.5's
operation inside a transaction opens a first chunk of its own, so 100 000 members leave 100 000
chunks in the chunk table and positions in the parent's label list until the next collection):
`gc_costs --runs 5 --only burst` — both semispaces warmed by two collections first, then G.5's
operation (10 µs bodies, K = 100 000), then two forced collections, each read from
`RuntimeDiagnostics collections` (`totalMillis`); the residue is the first pause less the second —
what the burst left that the next collection walks (the chunk table's entries, the label list of
the family's members, the scheduler's and the ledger's records) beside the live heap both copy.
Main 1d12046's binary and image; Hold H1, 20:25, the section 3.4 % before, 2.7 % after (Hold 4's
run, 19:42, was marked at its closing reading); medians of 3, the rows alternating run by run:

| G.5's operation, K = 100 000 | workers | operation, ms | collections during it | first collection after it, ms | the next, ms | **the residue, ms** | its share of the first pause | roots visited, first / next | live after, MB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| inside one transaction (window 16: a member's first chunk each) | 15 | 158 | 0 | 3.54 | 3.48 | **0.06** | 1.7 % | 2 809 / 2 809 | 11.8 |
| outside a transaction (M4) | 15 | 97 | 0 | 3.43 | 3.49 | **−0.05** | −1.6 % | 2 808 / 2 808 | 11.8 |
| inside one transaction | 1 | 1 175 | 0 | 3.50 | 3.40 | **0.10** | 3.0 % | 2 333 / 2 333 | 11.8 |
| outside a transaction | 1 | 1 127 | 0 | 3.56 | 3.48 | **0.07** | 2.1 % | 2 332 / 2 332 | 11.8 |

The 100 000 first chunks leave no residue apart from the noise of a pause's reading (±0.1 ms, the
rows outside a transaction, where no chunk is opened, as large): at most 0.1 ms, 3 % of the first
pause. No collection falls inside the operation (the heap's threshold is not reached), so the
first collection after it is the one the residue would burden. On the merged tree (main 2b8b868's
binary and image; Hold M1, 20:57, 2.4 / 2.2 %) the residue is 0.15 ms inside one transaction on 15
workers (4.2 % of the first pause) against 0.06 ms outside (1.7 %), and 0.11 ms both ways on one
worker: the first chunks again at most 0.1 ms beyond the rows without them.

**E.4 (g)'s rule**: a root that follows a peak is fixed in A11.3 (a live bitmap like the ledger's,
or shrinking a sparse map at retirement) when its share of a typical pause after a burst exceeds 5
%. The largest is the actor table's high-water mark, **0.04 %**, a hundred times below, and the
family's first chunks reach at most 3 % within the noise: **every root recorded, none fixed**. A
parallel copying collector stays after M7 (D31): the pauses' serial fraction below bounds no row of
this baseline.

**The pauses' serial fraction** — P1.1's for G.5's run: a collection's pause 4.3 % of G.5's 10 µs
operation on 15 workers (9.4 % for 1 µs bodies, 0.3 % on one worker) —, and the stage-6 soak's
selection's (`gc_costs --runs 1 --only soak`; Hold 4, 20:00–20:04, the section 1.7 % before, 3.9 %
after): `scripts/stage6-gate.sh`'s 40 soak filters, 111 test classes, one `manytalk run --workers
15` per class, every selected test once as a `Task` of its own, `RuntimeDiagnostics collections`
read around each class's tests:

| binary and image | test classes | tests | not succeeding here (skips, the plain build's injection tests) | the tests' time, s | collections | pauses, ms | per collection, ms | **the pauses' share** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| main 1d12046 | 111 | 923 | 87 | 6.75 | 186 | 602.9 | 3.24 | **8.9 %** |
| main 2b8b868 (the merged tree's corpus; Hold M1, 20:57, 1.7 / 2.6 %) | 111 | 925 | 87 | 6.77 | 188 | 604.1 | 3.21 | **8.9 %** |

The selection collects about once every 36 ms of its tests — thirteen of its classes force
collections themselves (`RuntimeDiagnostics collectGarbage`), and each class runs in a fresh process
whose heap starts small — so its pauses are 8.9 % of its tests' time, against 4.3 % for G.5's 10 µs
operation on 15 workers.

### F.4: shared allocation for class-side objects

`sched_costs --runs 5 --only classSide` (Hold 4, 19:44, the section 4.6 % before, 2.5 % after; main
1d12046's binary and image): the SmallInteger 42 read a million times through each form, held as a
class side would hold it — a constant (the doit's temporary), ADR-014's item 4 (a slot of an object
allocated in a shared region, §4.14.5, every access a shared access), the region-0 shared cells
(through Kernel-Tests' fixtures `TransactionRegionZeroBindings`' `var` class variable and
`TransactionRegionZeroClassSide`'s class-side `var` slot, the fixtures' class methods the read's
send), items 1 and 2 (a `ProcessLocal`'s and a `DynamicBinding`'s value, a bound `WriteOnce`), item
3 (a `SharedCache` lookup) and a `SharedDictionary` read; one worker, medians of 5, the rows
alternating run by run.

| read of the datum | ns per read | beyond the loop's, ns |
|---|---:|---:|
| the loop with a literal | 152 | 0 |
| a constant (the doit's temporary) | 145 | −7 |
| **item 4: a slot of a shared region's object** | 352 | **200** |
| a `var` class variable, through its class method | 330 | 178 |
| a class-side `var` slot, through its class method | 334 | 182 |
| item 1: `ProcessLocal default: 42`, `value` | 458 | 306 |
| item 1: `DynamicBinding default: 42`, `value` (outside any binding) | 297 | 145 |
| item 2: a bound `WriteOnce`, `value` | 477 | 325 |
| item 3: `SharedCache at: #datum ifAbsent:` | 1 979 | 1 827 |
| `SharedDictionary at: #datum` | 2 117 | 1 965 |

The per-access costs behind them are `tm_costs`' (E.4 c's table above): a stripe's ordinary read,
what a shared region's slot pays, 9.4 ns (5.6 with `#[inline]`); a `var` binding's 9.6 (5.3). At the
image level a shared region's object costs 200 ns a read beyond the loop — the `at:` send, the
third set's probe, the versioned read —, the shared cells' 178–182 ns, a dynamic binding's default
145, a process-local value 306, a bound write-once cell 325, a `SharedCache` lookup 1 827 and a
`SharedDictionary` read 1 965 (their Smalltalk-side bucket walks). **F.4**: the corpus adopts a
shared-region class-side object only where a kernel class has such state and the measurement shows
at least a 2× gain over items 1–3; the shared region gains 9× over a `SharedCache` lookup and
1.5–1.6× over a process-local or write-once read, and costs 1.4× a dynamic binding's — no 2× gain
over items 1–3 —, and no kernel class has such state (F.3): **recorded, nothing adopted**. On the
merged tree (main 2b8b868's binary and image; Hold M1, 20:55, 2.1 / 3.0 %) every row is within 4 %
of this table's: a shared region's slot 199 ns beyond the loop, a `SharedCache` lookup 1 796, a
`SharedDictionary` read 2 039.

### `parks`' growth with the family (the brief's item 7; no rule of E.4)

`family_costs --runs 5 --only parks --parks-members 10000` and `2000` (main 1d12046's binary and
image — WS-A11.2 changed the family's slots and wakes since P1.1 measured —; 10 000: Hold 4, 19:42,
the section 1.7 % before, 2.2 % after; 2 000: Hold H1, 20:26, 3.1 % before, 1.6 % after — Hold 4's
run, 19:43, marked at its closing reading, agrees within 1 ms a row): member j of a
family lent slot j of a shared region's Array (`BorrowRequest exclusiveEach:`, one footprint a
member) reads its predecessor's slot — under window 16 a candidate parks at the preceding
position's grant for its turn (J.3) — or its successor's, denied at once; the four operations
alternating run by run, ms, and per member:

| members | workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | **the parks, µs per member** | the predecessor's denial (window 0), µs per member | the successor's denial (window 0), µs per member |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 000 | 1 | 45 | 73 | 65 | 64 | **14.5** | 22.5 | 32.5 |
| | 15 | 58 | 77 | 79 | 66 | **16.0** | 29.0 | 39.5 |
| 10 000 | 1 | 611 | 1 409 | 1 150 | 1 135 | **81.3** | 61.1 | 115.0 |
| | 15 | 704 | 1 384 | 1 261 | 983 | **95.8** | 70.4 | 126.1 |

The parks column is (the predecessor's, window 16 − window 0) − (the successor's, window 16 − window
0) per member, as WS-F4.3 and P1.1 read it. **The growth stays** after WS-A11.2: a park costs
14.5–16 µs a member at 2 000 and 81–96 µs at 10 000 — five times the members, five and a half to six
times the cost a member (P1.1: 80–101 µs) —, and the denials under window 0 grow alike (22.5 → 61.1
µs a member for the predecessor's returned slot, 32.5 → 115.0 µs for the successor's live grant, one
worker): a member's access to the shared Array costs time proportional to the family's size, so the
operation's time grows with its square. On the merged tree (main 2b8b868's binary and image; Hold
M1, 20:56, 2.2 / 1.8 %) the rows agree within 1.5 µs a member: 15.0 / 16.5 µs a park at 2 000,
81.1 / 94.6 at 10 000.

**The cause** (`cargo build --profile profiling -p manytalk` over main 1d12046's sources with the
profile written out; macOS `sample`, 1 ms intervals, over 4 seconds of the operation run five times
in one process on one worker, 20:37–20:39 — a profile's shares do not need a quiet machine): the
share of the interpreter thread's samples in each part, inclusive:

| profile | the barrier's slow path (`verdict_at`) | its `decide` | the region's walk (`subtree_verdict`) | `local_exclusion` | the admission (`admit_operation`) | its `validate_grants` | the park, the wake, the promotion |
|---|---:|---:|---:|---:|---:|---:|---:|
| 10 000 members, the predecessor's slot, window 16 (the parks) | **71.8 %** | 60.6 % | 20.4 % | 7.0 % | **20.0 %** | 14.6 % | < 0.1 % |
| 10 000, the successor's slot, window 16 (denied at once) | **67.1 %** | 53.9 % | 19.3 % | 9.0 % | **22.4 %** | 15.2 % | — |
| 10 000, the predecessor's slot, window 0 (nobody parks) | **42.7 %** | 40.7 % | 12.8 % | 0 | **41.1 %** | 28.8 % | 0.3 % |
| 2 000, the predecessor's slot, window 16 | 58.0 % | 50.8 % | 14.0 % | 4.8 % | 22.0 % | 8.8 % | — |

A member's access to the lent Array is decided per access: while a range grant lives over its
subdivision the barrier caches no verdict (ADR-019 J.3, J.6), so every access takes the slow path,
`AuthorityTables::verdict_at`. There `shared_region_verdict` (under `subtree_verdict`) walks every
live grant of the shared region (`GrantTable::of_region`, `covers_sub` for each) to find none that
covers the subdivision — range grants never do —, `decide` walks every live range grant over the
object's identity hash (`GrantTable::ranges_of`: `range_overlaps` and a `by_lease` lookup for each)
for the one that suspends the access, and `local_exclusion`, a refusal's search for a
transaction-local exclusion, walks them once more. With one grant a member, each walk is as long as
the family — 10 000 entries at 10 000 members, a few nanoseconds each —, so an access costs time
proportional to the family's size. The operation's admission validates the members' grants against
each other (`validate_grants`, `coverages_overlap`, at the borrow's resolution and again at its
installation), pairs of the family's grants. The park itself — the `ReExecute` frame, the wake at
the turn, the promotion — does not show (under 0.1 % of the samples): **a park costs one more walk
of the family's grants, its access run again**, which is why the parks column grows like the
denials: what a park costs beyond the 14.5–16 µs it costs at 2 000 members is those walks.

**For M8, not A11.3** (no rule of E.4 asks for it, and no row of 0.1 depends on a family of
thousands of per-member range grants over one object; the fix is in the grant decision every
protected access shares, `crates/mt-authority/src/grants.rs`, not `families.rs`): index the grants
so that an access finds the grants over its own slots without walking the others — the region's
range grants apart from its subtree grants (`of_region`'s walk then skips them), the range grants of
an object ordered by their first slot (found in O(log n), as WS-A11.1 made the footprints'
registration), and the admission's validation against the same index. Measured by `family_costs
--only parks --parks-members 2000,10000`: a park's and a denial's cost a member at 10 000 within
the 2 000 members' (14.5–16 µs a park).

## ManyTalk 0.1: the §34.4 baseline (release candidate 554287f)

ADR-021 E.1 to E.6, slice WS-P1.3 (K's round-3 slice of WS-P1): every §34.4 category of E.1
measured on the release candidate of ManyTalk 0.1, the section E.3 asks for and the release gate's
step 5 reads (`tools/baseline_check.py`, J.1). It reruns on the candidate what pass 1 and slice P1.2
ran — `tx_costs`, `tm_costs`, `commit_clock`, `family_costs`, `sched_costs` and `gc_costs`, their
sections as `docs/development.md` lists them —, and records E.4's decisions with their experiments
and outcomes, the three checks, the tag budget's horizon and the machine (E.6). **Nothing here
decides**: E.4's rules were applied by slices P1.2, A11.2, A11.3, A11.4 and A11.5, D38 set the
third check, and §34.4 asks for a baseline, not targets (E.3).

**Commit:** `554287f` (the release candidate)

**The tree.** Main 554287f, every slice of M7 merged: rounds 1 and 2, A11.4 with D38's outcome, K7,
P1.2 with `#[inline]` and the release profile written out, A11.3 with the ASCII kind (runtime layout
version 9), A11.5 with the worker-local batch of subdivision records. A fresh image from its corpus
has 547 classes and 6 322 methods (`manytalk inspect`: 37 732 completed byte values, 35 424 of the
ASCII kind). The slice changes documents only, so its branch's binary is the candidate's. Every
binary is a release build of a `git archive` of its commit in a target directory of its own (paths
of equal length), over the image it built from its own corpus: **the candidate** (`cand`); beside
it where a table says so **main 32e8193** (`p12`: P1.2's merge — `#[inline]` and the profile,
layout 8 —, the base A11.3 and A11.5 measured against, so that the candidate's code meets P1.2's in
one session), **b2dc524** (`d38`: A11.2's merge, the runtime D38's 6.04× was measured on, before
`#[inline]`), **e4b4bfb** (ADR-019's base, C.1's `Plain` reference) and the candidate's
**fault-injection build** (`--features fault-injection`, for the reserved failure). The benches are
the candidate's bench binaries, run directly with `--manytalk` and `--image`.

**Method** (E.2; the sections above): the measuring lock taken first — no other agent ran — and
then held for a quiet reading, total CPU (user + sys) of the second sample of `top -l 2 -n 0 -s 2`
below 5 %, at most 25 minutes' wait and 60 minutes a hold, ten minutes between holds; every section
brackets itself with readings and is marked at 5 % or more, and no table takes a row from a marked
run — a marked section was repeated, as the runs' table says —; medians of 5 (`tm_costs` and
`commit_clock` keep their default of 7, as pass 1 ran them), the scaling rows medians of 3 (ADR-018
G.5); the operations of a row and the builds alternating run by run. **The comparison** follows
P1.2's notes: `#[inline]` moved every image-level row by 10 to 17 % and the corpus moves C.1's
`Plain` loop by a point or more, so a row of the candidate is read against P1.2's tables of builds
side by side and against main 32e8193 alternating with it here, not against pass 1's number alone;
a row that moved on code whose path is identical is measured again over environment sizes
(`MT_PAD`) before it is believed.

**The machine** (E.6): Apple M4 Max, 16 cores (12 performance, 4 efficiency), 128 GB; macOS 27.2
(build 26B123, Darwin 27.2.0); `rustc 1.99.1 (58cf8f9c3 2026-10-13)` and `cargo 1.99.1 (5f94df478
2026-08-27)`, the stable channel `rust-toolchain.toml` names; the release profile as `Cargo.toml`
writes it — `[profile.release] opt-level = 3, lto = false, codegen-units = 16, debug = false`,
which the `bench` profile inherits. Measured on 2026-10-28 from 05:10 to 06:57; the owner's monitors
(`powermetrics`, iStat Menus) and macOS's daemons ran throughout. Each hold's quiet reading and its
sections' readings before and after; **bold** marks 5 % or more:

| hold | the lock | the first quiet reading | groups (each section's CPU before / after, %) | marked, so repeated |
|---|---|---|---|---|
| 1 | 05:10:56–05:29:44 | 05:10:58, 3.1 % | the checks (the command's opening reading **23.8**, left out); `family_costs --runs 3 --only scaling` 3.5 / 2.0; `tm_costs`: `ordinary` 2.8 / **6.0**, `transactional` 2.3 / 2.1, `readers` 1.6 / 2.7, `false-sharing` 2.5 / 1.3, `fixtures` 2.8 / 1.9; `commit_clock` 2.1 / 3.4, 1.6 / 3.4, 2.5 / 4.0; `tx_costs` with two builds: `rollback` 3.4 / 1.7, `detection` 1.7 / 3.7, `failures` 1.5 / 2.8, `retry` 2.3 / 1.6, `plain` 1.7 / 1.7, `g5` **10.9** / 2.9; `family_costs --only conflict` 4.0 / 2.3; `recovery` 2.8 / 1.8, `acceptor` 2.5 / 2.1, `witness` 1.6 / 1.9, `heap` 3.3 / 2.6; then the repeats: the checks 2.3 / 2.3, 1.7 / 2.1, 2.1 / **12.8**, `tm_costs --only ordinary` 2.3 / 1.7, `tx_costs --only g5` 3.4 / 3.7 | the checks (the 100 µs row in Hold 2) |
| 2 | 05:39:46–05:58:50 | 05:39:48, 1.6 % | the checks 3.1 / 1.7, 1.6 / 2.3, 1.7 / 2.2; `family_costs`: `layers` 2.1 / 1.8, `members` 3.1 / 2.6, `reads` 1.8 / **17.7**, `parks` **17.9** / 2.1; `sched_costs`: `futures-demo` 2.3 / 1.7, `futures-loops` 2.0 / 2.5, `contexts` 2.2 / 2.0, `publication` **15.2** / **20.5** (macOS's `corespotlightd` at about three cores), `strings` with two builds 2.5 / 2.8, `subdivisions` with two builds 2.2 / 1.6, `classSide` 2.7 / 2.5; `reads` again 1.7 / 1.6, `parks` again 1.6 / **11.2** | `publication`, `subdivisions` (a second session), `parks` (Holds 3 and 4) |
| 3 | 06:08:52–06:28:21 | 06:08:57, 1.7 %; since this hold every command from a quiet reading of its own | `publication` 2.2 / 2.3; `gc_costs`: `heap` 2.0 / 2.2, `roots` 1.7 / 1.8, `rate` 1.5 / 1.5, `serial` 2.1 / 1.8, `burst` 1.8 / 3.9, `soak` 2.0 / 2.2; the horizon 2.6 / 2.2; the soak's wall time (100 seeds) 4.0 / 2.2; `subdivisions` again 2.5 / 1.9; `parks` again 1.8 / **5.8** | `parks` (Hold 4) |
| 4 | 06:38:25–06:42:47 | 06:38:27, 1.9 % | over environment sizes, the candidate and main 32e8193 alternating (the commands' readings): G.5's 1 µs bodies inside one transaction on one worker 1.6 / 2.4 and on eight 1.9 / 1.7, its 10 µs bodies on one 1.9 / 2.6; `family_costs --only acceptor,heap` at three sizes of its own environment 1.5–2.3 / 1.6–2.9; `parks` 2.4 / 1.9 | — |
| the gate's step 5 | 06:52:51–06:57:00, taken and released by `tools/baseline_check.py` itself | 2.6 % (the tool's), the bench settling at 1.9 % | `MT_MEASURING_LOCK=<the lock> python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --with-benches` on the branch at 7d02b43: `cargo build --release -p manytalk` (up to date) and `family_costs --runs 3 --only scaling` 1.6 / 2.1, the bench's three checks 10.20×, 8.94× and 6.02×; every check passes | — |

Between the holds, with the lock free, the measuring build's counts (E.4 a; counts do not depend on
the machine's load): 06:00–06:03.

### The categories at a glance

One line per category of E.1 (§34.4's nine); the parts below have the tables, their conditions and
the comparisons.

| §34.4 category | program | this pass: the candidate 554287f | pass 1 (4ff745d) |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | a future 3.2 µs on one worker; 10 µs futures 2.18× on 15 workers; G.5's 10 µs bodies **10.17×** on 15, 0.36 µs an invocation; a request 3.1 µs, a scope of one fork 5.1 µs | 4.1 µs; 1.93×; 10.17×, 0.61 µs; 3.8, 6.1 µs |
| context establishment | `sched_costs --only contexts` | `childCreate` 1.45 µs, a future 1.65; `futureUnder: #(a1)` 25 µs, of it the plan 20; a fork under a read-only borrow 44 µs, of it the plan 32 | 1.7, 1.95; 28, 22; 49, 36 µs |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | `Plain` 12.8 % below e4b4bfb (2 978 against 3 414 ms); an owned read 274 ns a loop iteration; collisions at most 0.000 70 % of the probes (the soak's), all misses at most 0.41 % | 9.4 % above e4b4bfb; 306 ns; P1.2: 0.000 49 %, 0.39 % |
| transaction tracking | `tx_costs`, `tm_costs` | an empty transaction 0.84 µs; an owned write in an attempt +13.5 ns; a transactional read 13.1 ns a binding, 11.4 a stripe (an ordinary one 5.5 each) | 0.98 µs; +12.0 ns; 15.0, 15.0 (8.9, 9.4) |
| speculative bookkeeping | `family_costs` | a layer 0.76 µs over the block; a member 0.81 µs (window 16, one worker); an establishment 12.3 ns and 6.2 per read-set entry; a relabel 26–40 ns | 0.93, 1.50 µs; 11.7 and 7.9 ns; 28–40 ns |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | a retry 0.12 µs + 2.3 ns per undo entry; 0.359 aborts and extensions per commit on 1 024 locations at 15 workers (D.8's rule: the tick stays); a re-execution 85.8 µs (256 redo entries) | 0.12 µs + 3.1 ns; 0.357; 113.6 µs |
| fallback progress | — | not applicable: Level 0 disabled (A.2) | — |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | a failure across a transaction's boundary 14.1 µs; a future's result 1.8 µs a round trip, its typed failure 6.5 µs more, a transfer claim 12.2 µs more | 15.7 µs; 2.35, 7.95, 15.05 µs |
| garbage collection | `gc_costs` | 0.31–0.34 ms of pause per MB live (1 GB: 349 ms), +3 % from 1 to 15 workers; 10 000 live obligations 0.2–2.5 ms; peak-following roots ≤ 1.6 µs (0.05 %); G.5's run collects once, its pause 4.8 % of the 10 µs operation on 15 workers; 10.5 % of the soak's tests | 0.35 ms (352); 0.04–2.6 ms; 1.7 µs; 4.3 %; P1.2: 8.9 % |

### Explicit scheduling overhead (ADR-011's futures demo, G.5: `sched_costs`, `family_costs`)

**ADR-011's futures demo** (`sched_costs --runs 5 --only futures`' `futures-demo`, Hold 2, 05:45,
2.3 % before, 1.7 % after): K independent futures from one producer, in batches, against the same
loops inline; medians of 3, the executors alternating run by run; pass 1's in parentheses.

| body (K, batch) | executor | inline, ms | futures, ms | speed-up | µs of overhead per future |
|---|---|---:|---:|---:|---:|
| 10 µs (100 000, 10 000) | reference | 968 | 1 326 | 0.73× (0.71×) | 3.58 (4.24) |
| | 1 worker | 978 | 1 300 | 0.75× (0.71×) | **3.22** (4.12) |
| | 2 workers | 985 | 710 | 1.39× (1.33×) | |
| | 4 workers | 976 | 393 | 2.48× (2.35×) | |
| | 8 workers | 978 | 445 | 2.20× (2.00×) | |
| | 15 workers | 987 | 453 | 2.18× (1.93×) | |
| 100 µs (10 000, 10 000) | reference | 959 | 994 | 0.96× (0.96×) | 3.5 (4.6) |
| | 1 worker | 966 | 997 | 0.97× (0.95×) | 3.1 (4.9) |
| | 4 workers | 962 | 249 | 3.86× (3.75×) | |
| | 8 workers | 969 | 141 | 6.87× (6.83×) | |
| | 15 workers | 970 | 90 | 10.78× (10.55×) | |
| 1 ms (1 000, 1 000) | reference | 962 | 943 | 1.02× (1.01×) | |
| | 1 worker | 959 | 971 | 0.99× (1.00×) | |
| | 4 workers | 951 | 243 | 3.91× (3.93×) | |
| | 8 workers | 968 | 129 | 7.50× (7.61×) | |
| | 15 workers | 981 | 81 | 12.11× (12.10×) | |

A future's explicit scheduling overhead — creation, settlement, one `value` — is **3.2 µs** on one
worker and 3.6 µs on the reference executor (pass 1 4.1 and 4.2, `#[inline]` and round 2 between),
and 10 µs futures from one producer peak at 2.5× on 4 workers: one producer creates a future every
3.9 µs.

**ADR-018 G.5's program outside a transaction**, M4's rows of `family_costs --runs 3 --only
scaling` (Hold 1, 05:12, 3.5 / 2.0 %; medians of 3, the three operations alternating), pass 1's in
parentheses:

| body (K) | workers | elapsed, ms | speed-up | µs per invocation on one worker |
|---|---:|---:|---:|---:|
| 1 µs (200 000) | 1 | 338 (389) | 0.76× (0.69×) | 0.41 (0.61) |
| | 4 | 105 (116) | 2.46× (2.30×) | |
| | 15 | 53 (57) | 4.92× (4.68×) | |
| 10 µs (100 000) | 1 | 1 020 (1 091) | 0.96× (0.94×) | 0.36 (0.61) |
| | 4 | 263 (285) | 3.78× (3.58×) | |
| | 8 | 148 (160) | 6.59× (6.45×) | |
| | 15 | 96 (101) | **10.17×** (10.17×) | |
| 100 µs (10 000) | 1 | 968 (1 021) | 1.01× (1.00×) | — |
| | 15 | 81 (84) | 11.73× (12.06×) | |

An invocation costs 0.36–0.41 µs on one worker (pass 1 0.61; `tx_costs`' `g5`, Hold 1's quiet
repeat at 05:29, 0.35 µs on the candidate and 0.38 on main 32e8193): the speed-ups are pass 1's or
higher though every inline loop runs 4–5 % faster (`#[inline]`), so the operations ran faster
still.

**The round trips one at a time** (`sched_costs --runs 5 --only futures`' `futures-loops`, Hold 2,
05:47, 2.0 / 2.5 %): µs per round trip beyond the bare block (`[ i ] value`, 0.10 µs), medians of 5,
the rows alternating; 50 000 iterations (20 000 forks of one scope); pass 1's in parentheses.

| round trip | reference | 1 worker | 15 workers |
|---|---:|---:|---:|
| an actor request, `(ref request: #yourself) value` | 3.36 (4.06) | 3.10 (3.76) | 5.46 (6.28) |
| `(Task execute: [ i ]) value` | 2.14 (2.56) | 2.16 (2.66) | 4.90 (4.88) |
| `([ i ] future) value` | 1.90 (2.22) | 1.96 (2.34) | 5.12 (5.26) |
| `TaskScope run:` with one `fork:` and its `join` | 5.10 (5.88) | 5.06 (6.08) | 8.48 (10.96) |
| a fork of one scope of 20 000, one `join` (per fork) | 2.90 (3.38) | 2.80 (3.28) | 3.45 (4.13) |

Every round trip on one worker costs 15–19 % less than in pass 1; on 15 workers, where the creator
waits for a child another worker runs, the request, the scope and its forks 13 to 23 % less, a task
or a future as before.

### Context establishment (`sched_costs --only contexts`)

`sched_costs --runs 5 --only contexts` (Hold 2, 05:47, 2.2 / 2.0 %): the creator's loop of 20 000
establishments (10 000 forks) timed while the children run on the three other workers of four,
every child awaited afterwards; medians of 5, the rows alternating; pass 1's in parentheses.

| establishment | µs |
|---|---:|
| a future with no capture, `[ 7 ] future` | 1.65 (1.95) |
| the primitive alone (`childCreate`) | 1.45 (1.70) |
| an empty plan, `[ 7 ] futureUnder: #()` | 13.55 (15.85) |
| one snapshot entry, `[ a1 ] futureUnder: #(a1)` | 24.95 (27.85) |
| eight snapshot entries | 195.70 (226.30) |
| eight captured immutable bindings, `[ x1 + … + x8 ] future` | 2.85 (3.45) |
| `asSafeCallable` construction, one captured binding | 1.00 (1.20) |
| a turn's start: `ref send: #yourself` and the turn, pipelined (per message) | 2.75 (3.20) |
| a fork of one scope, `scope fork: [ i ]`, joined (per fork) | 3.20 (3.90) |
| the same under `BorrowRequest readOnly:` of a region's whole footprint (per fork) | 44.10 (49.20) |
| `TransferResult build: [ Array with: i ]` | 10.85 (13.10) |
| the plan alone, `#(a1) asCapturePlan asIndependentPlan` | 19.75 (22.25) |
| the plan alone, eight names | 190.20 (263.30) |
| a read-only borrow's plan alone, `TaskScope plan: … for: #fork` | 31.60 (36.20) |

Every row 10–28 % below pass 1 (`#[inline]`; the eight names' plan 28 %), the shape unchanged:
`childCreate` is 1.45 µs of a future's 1.65 and **the plan is the establishment** — an empty plan
12 µs more than `future`, the first snapshot entry 11 µs more, each further one 24 µs, a read-only
borrow 41 µs a fork, the plans built alone as dear (20, 190 and 32 µs). Building a literal plan once
— P1.1's finding, the owner's to place — is not in 0.1.

### Ownership checks (C.1: `tx_costs`' `Plain` loop and the owned loops; the barrier's misses)

**C.1's `Plain` loop** (`tx_costs --runs 5 --build cand=… --build p12=… --base-manytalk <e4b4bfb>
--base-image <e4b4bfb's image>`, Hold 1, 05:23, the section 1.7 % before and after): the three
builds alternating run by run, ms per million iterations.

| build | runs, ms | median, ms | against e4b4bfb |
|---|---|---:|---:|
| the candidate | 2 957, 3 003, 2 919, 2 988, 2 978 | 2 978 | **−12.8 %** |
| main 32e8193 (P1.2's merge) | 3 015, 2 927, 3 042, 2 935, 3 018 | 3 015 | −11.7 % |
| e4b4bfb (ADR-019's base), over its own image | 3 433, 3 402, 3 429, 3 404, 3 414 | 3 414 | — |

Through the tables of builds: pass 1 put 4ff745d's binary 9.4 % above e4b4bfb (3 806 against 3 480
ms, the image's placement); P1.2's `#[inline]` ran the loop 13.7 % faster on main 1d12046 and 14.2 %
on its merged tree (2 969 against 3 460 ms); A11.3 and A11.5 left it where P1.2 left it (2 994 and
3 017 against their base's 2 998); the candidate runs it in 2 978 ms, main 32e8193 in 3 015 beside
it: **12.8 % below ADR-019's base**, where pass 1 stood 9.4 % above it. The owned loops outside an
attempt (the next part's `rollback` rows): `a at: i` 274 ns per iteration (pass 1 305.8), `a at: i
put: k` 313.7 and 308.7 ns (356.3 and 345.0), P1.2's merged tree's within 1.1 %. The barrier's
per-access cost on owned storage is `tm_costs`' heap accessors, 2.35 ns relaxed and 2.43 ns SeqCst
for a read (pass 1 3.79 and 3.75; P1.2's `#[inline]` 2.36 and 2.44).

**The miss rate of the barrier's caches** (E.4 a): the measuring build of the candidate (`cargo
build --release --features barrier-stats -p manytalk` over 554287f's tree, in a target directory of
its own), its report (`MANYTALK_BARRIER_STATS`) over the workloads P1.2 counted but the browser
session — the suite under each executor, G.5's program (10 µs bodies) outside a transaction on 15
and on one worker and inside one on 15, the stage-6 soak's selection over seeds 1..20 (`manytalk
test --parallel --seeds 1..20` with the gate's 40 filters) —, between Holds 2 and 3, 06:00–06:03
(counts do not depend on the machine's load):

| workload | accesses | decided by the tag | probes of the read and write sets | misses, % of the probes | first use | after a flush | **collisions** | third set: hits / refills | never cached | refused | flushes | **collision rate** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the suite, reference executor (1606 tests) | 120 574 011 | 20 990 183 | 99 583 828 | 47 394 (0.048 %) | 9 004 | 5 015 | **16** | 30 167 / 846 | 2 231 | 115 | 19 955 | **0.000 016 %** |
| the suite, parallel executor (15 workers) | 120 719 694 | 21 153 450 | 99 566 244 | 28 100 (0.028 %) | 9 173 | 5 907 | **26** | 9 797 / 850 | 2 231 | 116 | 22 815 | **0.000 026 %** |
| G.5's program, 15 workers | 200 177 | 100 032 | 100 145 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 16 | **0** |
| G.5's program, one worker | 200 177 | 100 032 | 100 145 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 2 | **0** |
| G.5's program inside one transaction, 15 workers | 200 178 | 100 033 | 100 145 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 168 | **0** |
| the stage-6 soak's selection, seeds 1..20 (931 tests) | 139 618 972 | 30 098 769 | 109 520 203 | 445 156 (0.406 %) | 116 137 | 66 058 | **769** | 198 641 / 16 891 | 44 622 | 2 038 | 414 892 | **0.000 70 %** |

No way forgot a tag (`forgotten` 0), so every collision is counted. The highest rate is the soak's,
769 collisions in 110 million probes — **0.000 70 %, seven hundred times under E.4 (a)'s 0.5 %**
(P1.2 counted 0.000 49 % there on main 1d12046): the placement stays as decided. The soak's other
misses — first uses, first uses after a flush, the third set's shared tags and the verdicts never
cached — come to 0.41 % of its probes (P1.2 0.39 %). P1.2's browser session counted no collision in
13.4 million probes and is not rerun. One correction to P1.2's table: its two suite rows carry each
other's executor — the reference executor's count is the deterministic one, and the candidate's
reference run counts exactly P1.2's "parallel" row's third set, 30 167 hits and 846 refills.

### Transaction tracking: rollback and conflict detection (ADR-019 D.9: `tx_costs`, `tm_costs`)

**Rollback coverage** (`tx_costs`' `rollback`, the same command, Hold 1, 05:19, 3.4 % before, 1.7 %
after): ns added per operation inside `Transaction atomic:`, less the empty transaction's share,
the two builds alternating round by round; the loops in ms outside / inside an attempt beside them
(3 000 attempts × 1 000 operations; 400 000 empty attempts), and P1.2's `#[inline]` build (main
1d12046's image) and pass 1 (the median over eight environment sizes).

| operation | candidate: added | ms | main 32e8193: added | ms | P1.2, `#[inline]`: added | ms | pass 1: added |
|---|---:|---:|---:|---:|---:|---:|---:|
| an empty transaction, per attempt | 837.5 | 52 / 387 | 847.5 | 51 / 390 | 852.5 | 53 / 394 | 981 |
| an owned write, first in the attempt (undo-logged) | 13.5 | 941 / 984 | 14.8 | 937 / 984 | 18.2 | 932 / 989 | 12.0 |
| an owned write, repeated (the undo filter's hit) | 8.2 | 926 / 953 | 9.2 | 924 / 954 | 13.5 | 921 / 964 | 9.7 |
| an owned read | 10.8 | 822 / 857 | 11.8 | 816 / 854 | 13.8 | 814 / 858 | 13.3 |

The loops run where P1.2's `#[inline]` put them (within 1 %) and the added costs within their few
ns of noise: an empty transaction 0.84 µs (pass 1 0.98, 78b3f1b 1.00), an owned write's undo entry
and the in-attempt iteration together 8 to 14 ns. Inside an attempt the candidate's loops run 2.9
to 4.6 % above their twins outside, main 32e8193's 3.2 to 5.0 % (P1.2's `#[inline]` build's 4.7 to
6.1 %).

**Conflict detection at the image level** (`tx_costs`' `detection`, the same command, Hold 1,
05:20, 1.7 % before, 3.7 % after): ns added per operation inside `Transaction atomic:` (the loop's
own cost outside in parentheses), 2 000 attempts × 1 000 operations.

| operation | candidate | main 32e8193 | P1.2, `#[inline]` | pass 1, eight sizes | 78b3f1b |
|---|---:|---:|---:|---:|---:|
| a `SharedStorage` read, `s at: i` | 17.7 (204.0) | 19.7 (200.5) | 21.2 | 20.8 (228.0) | 17.8 |
| a `SharedStorage` write, its share of a commit of 1 000 | 15.2 (316.0) | 18.7 (313.5) | 20.2 | 21.0 (361.0) | 20.8 |
| a `var` class variable read in a class method | 15.7 (298.0) | 13.2 (298.0) | 16.7 | 18.5 (334.3) | 10.0 |
| a `var` class variable write, one location rewritten and committed | 10.2 (319.0) | 8.7 (320.0) | 10.2 | 15.3 (360.8) | 5.5 |
| a class-side `var` slot read, a stripe | 14.7 (303.0) | 15.2 (302.0) | 21.7 | 16.8 (338.0) | 6.8 |
| a class-side `var` slot write, rewritten and committed | 8.2 (372.5) | 9.2 (371.0) | 12.2 | 10.5 (429.0) | −1.0 |

Every loop outside an attempt runs 10–13 % faster than in pass 1 (`#[inline]`), and the added costs
are within the 2–3 ns these differences of one-second loops carry, the two builds alike. The two
reads pass 1 found 8–10 ns dearer than at 78b3f1b (its item 3) cost 15.7 and 14.7 ns here — 2–3 ns
under pass 1's medians, 5–8 ns over 78b3f1b's —; not located further, as pass 1 left them.

**Conflict detection on the real heap** (`tm_costs`, the candidate's bench binary, in-process; Hold
1, 05:16, `transactional` 2.3 % before, 2.1 % after; `ordinary` from its repeat at 05:28, 2.3 /
1.7 %, the first run's closing reading having been 6.0 %): ns, pass 1's (4ff745d) and P1.2's
`#[inline]` build's in parentheses where they measured the row.

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an ordinary read (`plain_read`) | 16.74 (19.23; 16.21) | 5.46 (8.89; 5.26) | 5.45 (9.36; 5.57) |
| an ordinary write (`plain_write`) | 19.32 (25.33; 19.34) | 7.38 (9.47; 6.98) | 7.35 (9.16; 7.56) |
| an attempt's begin and read-only commit | 4.36 (4.32; 4.50) | 4.95 (4.36; 4.29) | 4.27 (4.26; 4.25) |
| a read with its read-set entry (64 per attempt) | 20.20 (24.78; 20.71) | 13.14 (14.98; 13.91) | 11.41 (15.03; 11.80) |
| a re-read of a recorded location | 19.98 (24.68) | 9.83 (11.70) | 10.13 (12.23) |
| a redo write (8 per attempt) | 11.60 (15.42; 11.67) | 6.10 (9.04; 6.21) | 7.11 (8.84; 7.26) |
| a redo write (64 per attempt) | 12.42 (16.31) | 10.02 (14.17) | 12.21 (15.59) |
| a rewrite of a buffered location | 9.33 (11.96) | 4.54 (6.10) | 5.08 (6.09) |
| a commit of one written location | 16.87 (20.55; 16.88) | 12.71 (16.60; 13.04) | 13.09 (14.07; 13.31) |
| the same without the tick | 14.58 (18.37) | 11.20 (14.95) | 11.46 (14.10) |
| a commit, per further written location | 13.25 (18.78) | 9.79 (13.50) | 9.74 (11.07) |
| a commit, per read location validated | 3.33 (4.27) | 3.62 (4.37) | 2.05 (1.86) |
| a read-version extension at a read set of 1 / 8 / 64 | 7.46 / 30.77 / 203.22 (9.18 / 36.12 / 265.45) | 7.63 / 27.48 / 196.37 (10.88 / 35.75 / 273.44) | 5.02 / 18.85 / 114.88 (5.98 / 17.21 / 119.04) |

The heap's accessors: 2.35 / 2.43 ns relaxed and 2.43 / 2.47 SeqCst (read / write), the loop alone
2.14 (pass 1 3.79 / 3.85 and 3.75 / 3.86). Every row is within 0.8 ns of P1.2's `#[inline]` build
(the extensions at 64 reads within 7 %): the shared reads cost what P1.2 measured, 3 to 4 ns below
pass 1, and a transactional read with its read-set entry 7.7 ns more than the ordinary read over a
binding, 6.0 over a stripe and 3.5 over a cell. **Reads at 1, 4 and 16 threads**
(`readers`, 1.6 / 2.7 %), ns per read per thread, pass 1's in parentheses: 1 000 bindings' `VALUE`
3.49 / 4.19 / 17.33 and 6.76 with 16 readers of one location (5.01 / 6.36 / 21.90, 10.36); `var`
bindings 5.66 / 6.77 / 24.31, 9.93 (7.10 / 9.52 / 27.16, 13.67); stripes 6.19 / 6.33 / 12.04, 11.17
(7.25 / 7.74 / 15.01, 14.34); cells 16.52 / 16.79 / 29.74, 29.25 (20.05 / 21.61 / 40.48, 39.88).
**The false-sharing probe** (`false-sharing`, 2.5 / 1.3 %; `fixtures`, 2.8 / 1.9 %): neighbouring
`var` bindings 5.2, 30.9, 35.0, 82.8 and 106.8 ns per write at 1, 2, 4, 8 and 15 writers (pass 1
7.3, 55.3, 47.9, 108.5, 154.0), on lines of their own 5.2 to 9.1; one class's neighbouring
class-side slots 5.8 to 1 533.1 (7.1 to 1 546.3), separate objects 5.8 to 10.0; the kernel image's
fixtures 5.6 → 45.9 ns for three writers of `TransactionRegionZeroBindings` (7.8 → 50.4) and 6.1 →
106.6 for `TransactionRegionZeroClassSide`'s slots (7.9 → 121.7): neighbours still pay 8 to 260
times a private write, and no kernel class declares `var` class-side state (D.1's padding stays
unbuilt).

### Speculative bookkeeping (ADR-020 Q.1: `family_costs`, rerun)

`family_costs --runs 5`: `--only layers,members` (Hold 2, 05:41, 2.1 / 1.8 and 3.1 / 2.6 %), `--only
reads` (its repeat, Hold 2, 05:56, 1.7 / 1.6 %: the first run's closing reading was 17.7 %, its
medians within 1 ms of the repeat's), `--only parks --parks-members 2000,10000` (Hold 4, 06:41, 2.4
/ 1.9 %; its three earlier runs, each marked at one bracket — 17.9 % opening, 11.2 and 5.8 % closing
—, agree with it within 2 ms a row) and `--only recovery,acceptor,witness,heap` (Hold 1, 05:25:
`acceptor` 2.5 / 2.1, `witness` 1.6 / 1.9, `heap` 3.3 / 2.6 %), against pass 1 (4ff745d) and, where
slice A11.2 moved a row, its head (11b00e6):

| measurement | the candidate | pass 1 | A11.2's head |
|---|---:|---:|---:|
| an empty `atomicNested:` layer over the block, ns | 755 | 925 | — |
| a flattened `atomic:` inside the attempt over the block, ns | 515 | 615 | — |
| a layer's undo-logged write, its merge included / the attempt's own / a discarded layer's, ns per entry | 51.5 / 44.0 / 47.0 | 56.0 / 54.5 / 57.5 | 57.5 / 49.0 / 54.0 |
| a member's overhead, empty body, one worker: M4 / window 0 / window 16, µs | **0.38 / 0.80 / 0.81** | 0.55 / 1.91 / 1.50 | 0.59 / 0.96 / 0.96 |
| the same on the reference executor, µs | 0.64 / 1.78 / 1.56 | 0.81 / 1.98 / 1.73 | — / 1.97 / 1.70 |
| 2 000 000 reads over eight environment sizes: ordinary / outer attempt / own redo / D / P / base, ms | 436 / 443 / 415 / 427 / 428 / 465 | 485 / 497 / 468 / 482 / 481 / 524 | — |
| an establishment: empty / 16 reads / 256 reads, ns | 12.3 / 164.7 / 1 611.7 | 11.7 / 210.3 / 2 038.6 | — |
| an establishment: 16 / 256 redo entries, ns | 67.3 / 869.9 | 85.6 / 1 143.1 | — |
| an establishment: 16 / 256 undo entries, ns | 23.7 / 577.4 | 24.1 / 621.9 | — |
| an establishment: 16 / 256 verdict entries, ns | 20.9 / 257.6 | 23.3 / 257.2 | — |
| a candidate's 16 / 256 reads with their datums, ns | 336.5 / 3 070.5 | 415.4 / 3 985.2 | — |
| R_est's deduplication, 1 / 16 / 2 000 members per input, ns | 164.5 / 116.9 / 113.4 | 197.1 / 145.9 / 141.5 | — |
| the fold of 16 / 256 / 4 096 members, µs | 2.04 / 24.71 / 252.38 | 2.25 / 28.17 / 302.5 | — |
| a family extension, 0+0 / 64+0 / 0+64 / 512+512 / 4 096+4 096 retained reads, ns | 9.1 / 223.2 / 202.6 / 3 209.7 / 25 605.5 | 9.1 / 289.9 / 257.6 / 4 216.6 / 34 055.4 | — |
| the witness: a verdict entry recorded / dropped, ns | **5.48 / 4.45** | 15.6 / 13.8 | 5.52 / 3.96 |
| the witness: a datum recorded / dropped; D.2's item 3 / item 2 per entry, ns | 3.32 / 2.24; 0.54 / 2.75 | 3.4 / 2.5; 0.55 / 3.5 | 3.35 / 2.23; 0.53 / 3.48 |
| a relabel after 1 000 / 10 000 / 100 000 members, in order / interleaved, ns | 30.9 / 28.7 / 26.4; 39.8 / 35.4 / 36.2 | 31.4 / 28.7 / 27.8; 39.6 / 36.8 / 36.7 | — |
| a discard of one chunk, ns | 23.6 | 23.9 | — |
| a member's first chunk, words used of / unused (G.5's bodies) | **26 of 32 / 6** | 102 of 128 unused | 26 of 32 / 6 |

**Candidates parked at a preceding position's grant** (`parks`): ms for the four operations,
alternating run by run, and per member the parks' cost and the two denials under window 0; P1.2's
on main 1d12046 in parentheses (pass 1's parks 79.9 and 100.6 µs at 10 000 members).

| members | workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | the parks, µs per member | the predecessor's denial (window 0), µs per member | the successor's denial (window 0), µs per member |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 000 | 1 | 40 | 70 | 60 | 60 | 15.0 (14.5) | 20.0 (22.5) | 30.0 (32.5) |
| | 15 | 53 | 76 | 75 | 63 | 17.5 (16.0) | 26.5 (29.0) | 37.5 (39.5) |
| 10 000 | 1 | 570 | 1 356 | 1 111 | 1 105 | 79.2 (81.3) | 57.0 (61.1) | 111.1 (115.0) |
| | 15 | 676 | 1 336 | 1 214 | 975 | 89.9 (95.8) | 67.6 (70.4) | 121.4 (126.1) |

What moved is what round 2 built: a member costs 0.80 µs on one worker — under ADR-018 G.5's 1 µs
for M4's invocation, 0.4 µs over M4's — where pass 1 measured 1.50 to 1.91 (A11.2: the members
establish their own successes; E.4 d's bottlenecks); the witness's verdict entry 5.5 ns where
SipHash took 15.6 (A11.2's cheap mix); a member's first chunk 32 words with 6 unused where 128 left
102 (A11.2). Layers cost 8 to 19 % less and a member's reads 10–11 % less than in pass 1
(`#[inline]`), the read path's shape unchanged: a read the view answers costs no more than an
ordinary read, a member's base read 14.5 ns more. The establishment's tm work — code round 2 left
alone but for the witness's mix — runs 12 to 25 % faster than in pass 1 over most rows of 100 ns or
more (the undo and verdict entries' as before), as on main 32e8193 in A11.3's session (a family
extension over 4 096 + 4 096 retained reads 25 568 ns there, 25 606 here, 34 055 in pass 1):
`#[inline]` again. **These in-process rows are the bench binary's layout's as much as the code's**
(A11.5's hand-over), so they were read again over three sizes of the bench's own environment (Hold
4, 06:41, `P11_PAD` of 0, 1 280 and 2 560 bytes, every section quiet: 1.5–2.3 % before, 1.6–2.9 %
after): at 1 280 and 2 560 bytes the establishment's rows of 100 ns or more match the table within 4
% (a family extension over 64 retained reads 15 % slower at 2 560), but at the smallest size an
extension ran three times slower (84 233 ns over 4 096 + 4 096 retained reads, 660 over 64) and the
fold of 4 096 members 35 % slower — on code the candidate shares with main 32e8193, a stack offset's
effect, believed for no build —, and an in-order relabel at 1 000 members read 40 ns at all three
sizes against Hold 1's 30.9 (A11.5 met the same row at 31 and 43 ns in two sessions of one binary).
`parks` keeps the growth P1.2 located — a park and a denial cost time proportional to the family's
size, every access walking the family's grants, named for M8 — and runs 2 to 6 % below P1.2's rows,
as A11.5 found with `subdivision` kept a call.

### Conflict recovery (ADR-019 B.6, D.8; ADR-020 E: `tx_costs`, `commit_clock`, `family_costs`)

**An internal retry** (`tx_costs`' `retry`, in-process on the booted image, Hold 1, 05:21, 2.3 %
before, 1.6 % after), µs, pass 1's in parentheses: rollback 0.12 (0.12) with 1 undo entry, 0.38
(0.46) with 101, 2.42 (3.21) with 1 001, 23.08 (30.83) with 10 001, 0.12 (0.12) whatever was
allocated (8 KiB to 1 MiB), 0.25 (0.21) with 1 000 cells read and written; re-entry 0.79–0.92
(0.83–0.88), 64 backoff yields. A retry costs 0.12 µs plus **2.3 ns per undo entry** replayed (3.1
in pass 1: `#[inline]`; A11.3 measured 22.9 µs at 10 001 entries on main 32e8193).

**D.8's workload** (`commit_clock`, the candidate's bench binary, Hold 1, 05:17, every section
quiet: 2.1 / 3.4, 1.6 / 3.4, 2.5 / 4.0 %), pass 1's in parentheses:

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| cells, disjoint | 1 | 3.10 (2.51) | 3.06 (2.48) | 0.99 | 0 / 0.141 |
| cells, disjoint | 15 | 13.36 (13.27) | 33.33 (25.77) | **2.49** (1.94) | 0 / 0.053 |
| cells, 1 024 | 15 | 8.67 (8.12) | 10.87 (9.91) | 1.25 | 0.359 / 0.535, **+49 %** (0.357 / 0.538, +51 %) |
| cells, 64 | 15 | 1.44 (1.40) | 1.63 (1.58) | 1.14 | 4.391 / 5.425 (4.383 / 5.388) |
| cells, one id per attempt, disjoint | 15 | 12.72 (12.36) | 16.11 (15.51) | 1.27 | 0 / 0.039 |
| cells, one id per attempt, 1 024 | 15 | 8.50 (7.76) | 10.04 (9.02) | 1.18 | 0.324 / 0.470 (0.345 / 0.495) |
| stripes, disjoint | 1 | 4.90 (4.22) | 4.83 (4.17) | 0.99 | 0 / 0.141 |
| stripes, disjoint | 15 | 12.91 (12.74) | 40.08 (31.83) | 3.10 (2.50) | 0.003 / 0.060 |
| stripes, 1 024 | 15 | 7.67 (7.62) | 9.41 (8.95) | 1.23 | 0.306 / 0.486 (0.342 / 0.499) |

**D.8's rule decides as before: the tick stays.** No-tick now more than doubles the disjoint
commits at 15 workers (×2.49, its first condition, which pass 1's ×1.94 missed), but raises aborts
plus extensions by 49 % on the 1 024-location mix, where the second allows 20 %. Single-threaded
commits run 23 % faster over cells and 16 % over stripes (`#[inline]`: 323 ns a commit against 398,
the thin-LTO rates ADR-019 measured, 3.17 and 5.08 M/s); the clock-bound rate with the tick at 15
workers does not move (13.4 and 12.9 M/s), as ADR-019 found under LTO. The wasted work per commit
(D.9) is unchanged: on 1 024 locations at 15 workers 1.71 reads and 0.81 writes of aborted attempts
with the tick (pass 1 1.73, 0.82), on 64 locations 24.8 and 9.8 (24.5, 9.6).

**Closed children** (`family_costs --runs 5 --only recovery` and `--only conflict`, Hold 1, 05:25
and 05:24, 2.8 / 1.8 and 4.0 / 2.3 %), against pass 1 and slice A11.2's head (11b00e6): under
window 16 on the section's one worker, members of 0 and 16 redo entries **no longer re-execute**
(20 000 executions for 20 000 members — a member that hands in establishes itself, so its successor
starts as the head, A11.2's change); 256 redo entries still re-execute every member once, **85.8 µs
a re-execution** beyond window 0 (pass 1 113.6, A11.2 100.2). A doom costs the work it discards and
nothing measurable beyond it: −5 to 7 ms with 0 and 64 redo entries (pass 1 −14 to 8). Under full
conflict — 50 000 bodies of 10 µs each incrementing one counter, the inline loop 484–497 ms —
window 0 runs at 0.81, 0.83, 0.83, 0.83 and 0.85× on 1, 2, 4, 8 and 15 workers (pass 1 0.75× on
one, 0.53× on 15; A11.2's head 0.84–0.85×) and window 16 at 0.83, 0.69, 0.56, 0.50 and 0.48× (pass
1 0.39× on one, 0.45× on 15; A11.2's head 0.84, 0.72, 0.60, 0.54, 0.52×): every candidate's datum
of the counter is contradicted, so the window never beats serial readiness there (ADR-020 J.2).

### Fallback progress

Not applicable: Level 0 is disabled in 0.1 (ADR-021 A.2), and the staged-conformance statement says
so (`docs/conformance.md`); nothing to measure.

### Result and failure publication (ADR-019 L.3–L.7: `tx_costs`' failures; children: `sched_costs`)

**A failure across a transaction's boundary** (`tx_costs`' `failures`, the command of "Ownership
checks", Hold 1, 05:22, 1.5 % before, 2.8 % after; the reserved failure with the candidate's
fault-injection build): µs per failure, 20 000 failures per loop, the two builds alternating round
by round; P1.2's merged tree (main 2b8b868's corpus with `#[inline]`) and pass 1 (the median over
eight environment sizes) beside them.

| failure | candidate: outside / inside | added beyond the empty transaction | main 32e8193: added | P1.2's merged tree | pass 1 |
|---|---:|---:|---:|---:|---:|
| `Error signal: 'boundary'` (typed) | 1.55 / 16.50 | **14.11** | 14.15 | 14.14 | 15.5 |
| `ConformancePayloadFailure`, 0 elements | 2.65 / 18.20 | 14.71 | 14.90 | 14.69 | 18.4 |
| the same, 64 elements | 2.70 / 20.35 | 16.81 | 16.85 | 16.84 | 19.6 |
| the same, 1 024 elements | 2.65 / 32.55 | 29.06 | 29.10 | 28.99 | 35.7 |
| the reserved failure (L.7), against the same abort under a governor that never fires | 17.00 / 15.10 | −1.90 | — | — | −2.4 |

An exported failure costs 14.1 µs at the boundary, as on P1.2's merged tree to within 0.1 µs (pass
1's +2–3 µs over 78b3f1b gone with `#[inline]`, P1.2 found), its size 14 ns per element of a bounded
sequence, and the reserved failure 1.9 µs less than a normal export, whose description it does not
allocate.

**An independent child's result or failure**, observed (`sched_costs --runs 5 --only publication`,
Hold 3, 06:09, 2.2 % before, 2.3 % after — Hold 2's run, 05:48, met macOS's `corespotlightd` at
about three cores, 15.2 and 20.5 %, and is left out): 20 000 round trips on one parallel worker,
each creating the child, running it, settling it and observing it; medians of 5, the rows
alternating; pass 1's in parentheses.

| publication | µs per round trip | beyond the plain future's, µs |
|---|---:|---:|
| a SmallInteger through `value`, `([ i ] future) value` | 1.80 (2.35) | — |
| the same through `awaitOutcome` (an `Outcome` as data) | 1.85 (2.35) | 0.05 (0.00) |
| a value validated for repeated sharing, `([ i -> 2 ] future) value` | 2.85 (3.60) | 1.05 (1.25) |
| a transfer result and its claim (`TransferResult build:`, the unit escrowed, `claim`) | 13.95 (17.40) | 12.15 (15.05) |
| a failed future's typed reconstruction (`Error signal:`, handled around `value`) | 8.30 (10.30) | **6.50** (7.95) |
| the same failure as data (`awaitOutcome`) | 6.85 (8.50) | 5.05 (6.15) |
| `ConformancePayloadFailure` with a bounded sequence of 64 elements, typed | 12.15 (14.70) | 10.35 (12.35) |

Every round trip 17 to 23 % cheaper than in pass 1 (`#[inline]`), the shape unchanged: a failure's
export at the child's boundary and its description about 5 µs, its typed reconstruction 1.5 µs
more, 64 elements of payload 3.9 µs more; a transfer result its region, unit and escrow.

### Garbage collection (§29.1, D31: `gc_costs`)

`gc_costs --runs 5 --only heap,roots,rate,serial,burst` (Hold 3, 06:09: `heap` 2.0 % before, 2.2 %
after; `roots` 1.7 / 1.8; `rate` 1.5 / 1.5; `serial` 2.1 / 1.8; `burst` 1.8 / 3.9 %) and `gc_costs
--runs 1 --only soak` (Hold 3, 06:13, 2.0 / 2.2 %), the candidate's binary and image; pass 1's (its
pass 2 for the rows that read WS-A11.1's counters) and P1.2's in parentheses.

**Pauses over live heaps** (`heap`: a graph of 144-byte objects held by the invoker, one collection
forced to settle it, then R forced and timed; medians of 5, the worker counts alternating):

| graph | objects | 1 worker, ms | 4 workers, ms | 15 workers, ms | live after, MB | ms per MB live | roots visited, 1 / 4 / 15 workers |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 MB | 73 000 | 6.65 (6.40) | 6.60 (6.35) | 6.85 (6.55) | 21.5 (20.5) | 0.31 (0.32) | 2 344 / 2 446 / 2 820 |
| 100 MB | 729 000 | 38.2 (37.9) | 38.9 (38.7) | 39.1 (38.7) | 117.0 (116.0) | 0.33 (0.34) | (2 319 / 2 421 / 2 795) |
| 1 GB | 7 282 000 | 349.0 (352.4) | 359.8 (360.6) | 361.2 (360.2) | 1 067.5 (1 066.5) | 0.33 (0.35) | |

The runtime's pause per collection equals the doit's wall time within 0.1 ms; **0.31 to 0.34 ms of
pause per MB live**, 3 % more from 1 to 15 workers — the single collector's copy, as in pass 1 —;
the image's own live heap is about 11.5 MB (10.5 in pass 2), and a collection visits 25 roots more
than in pass 2 on every worker count.

**Pauses against the root set** (`roots`, in-process on the booted image under the reference
executor, each kind grown to a burst's peak and released; pauses the mean of 5 forced collections):

| kind (records at the peak) | pause at the base / the peak / after the release, ms | roots added at the peak | ms per 10⁴ roots | the traces after the release beyond the base, µs | its share of the pause after the release |
|---|---:|---:|---:|---:|---:|
| children, futures parked on a gate (10 000) | 3.36 / 5.32 / 3.52 (3.10 / 4.95 / 3.24) | 210 021 | 0.09 | 0.3 | 0.009 % |
| endpoints, pending `TransferReceiver`s (10 000) | 3.27 / 3.56 / 3.27 (2.98 / 3.21 / 2.98) | 30 023 | 0.10 | 0.3 | 0.009 % |
| leases and grants, forks under a read-only borrow (10 000) | 3.27 / 5.80 / 3.27 (2.96 / 5.55 / 3.19) | 220 074 | 0.12 | 0.5 | 0.015 % |
| actors, idle, then closed (4 000) | 3.26 / 3.48 / 3.25 (3.29 / 3.33 / 3.06) | 24 064 | 0.09 | 1.6 (1.1) | **0.049 %** (0.036 %) |
| regions, explicit `OwnedRegion`s (10 000) | 3.25 / 3.83 / 3.28 (2.97 / 3.56 / 2.96) | 10 023 | 0.57 | 0.7 (0.6) | 0.021 % (0.020 %) |

Live records cost the pause what their roots and the objects behind them cost — 0.09 to 0.12 ms per
10⁴ roots with parked stacks, 0.57 ms per 10⁴ regions with what they hold —, so 10 000 live
obligations cost 0.2 to 2.5 ms of pause; **the roots that follow a peak** cost at most 1.6 µs after
the release (the actor table's walk to its high-water mark), **0.05 % of a pause**, a hundred times
under E.4 (g)'s 5 %. Every pause is about 0.3 ms longer than pass 1's (the image's growth by 1 MB,
which every collection copies).

**Collections against the allocation rate** (`rate`: G.5's 10 µs bodies, K = 100 000, each
allocating 16 Arrays of 16 slots, 220 MB per operation; medians of 3):

| bodies | workers | elapsed, ms | collections | per second | allocated, MB/s | collections per MB | the pauses' share |
|---|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks | 1 | 1 449 (1 558) | 8 (9) | 5.5 | 152 | 0.036 | 2.0 % (1.9 %) |
| | 4 | 406 (435) | 8 (9) | 19.7 | 541 | 0.036 | 7.4 % (6.9 %) |
| | 8 | 222 (245) | 5 (5) | 22.5 | 990 | 0.023 | 8.7 % (6.9 %) |
| | 15 | 144 (177) | 4 (5) | 27.8 | 1 526 | 0.018 | **10.7 %** (10.3 %) |
| allocating futures | 1 | 1 721 (1 866) | 9 (11) | 5.2 | 128 | 0.041 | 1.8 % |
| | 4 | 515 (581) | 9 (14) | 17.5 | 427 | 0.041 | 6.1 % |
| | 15 | 504 (560) | 9 (10) | 17.9 | 436 | 0.041 | 6.3 % |

Allocating callbacks run 10.1 times as fast on 15 workers as on one (pass 1 8.8 times: A11.5's
batch takes their subdivision records off the tables' write lock) and allocate 1.5 GB/s, one
collection per 55 MB; a collection stops every worker, so its share grows with the speed-up: 10.7 %
of the operation on 15 workers.

**The pauses' share of G.5's run** (`serial`: G.5's program verbatim, compute-only callbacks;
medians of 3, the rows alternating):

| body | workers | inline, ms | elapsed, ms | speed-up | collections | pauses, ms | serial fraction of the operation |
|---|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 1 | 972 | 1 009 | 0.96× | 1 | 4.37 | 0.43 % (0.33 %) |
| 10 µs | 4 | 983 | 272 | 3.61× | 1 | 4.36 | 1.60 % (1.27 %) |
| 10 µs | 15 | 983 | 95 | 10.35× | 1 | 4.53 | **4.77 %** (4.29 %) |
| 1 µs | 15 | 258 | 52 | 4.96× | 1 | 4.89 | 9.41 % (9.42 %) |
| 100 µs | 15 | 952 | 80 | 11.90× | 0 | 0 | 0 |

G.5's operation collects once, a pause of 4.4 to 4.9 ms over a live heap of 12.5 MB (pass 1 3.9 to
5.6 ms over 11.5): 4.8 % of the 10 µs operation on 15 workers, which runs a little faster than in
pass 1 (95 ms against 105) while its pause grew with the image (4.53 ms against 4.51).

**The collection after a burst of G.5's members** (`burst`; E.4 g's row, P1.2's in parentheses):
inside one transaction on 15 workers the first collection after the operation pauses 3.56 ms and
the next 3.52, a residue of 0.04 ms (0.06), 1.2 % of the first pause; outside a transaction −0.01
(−0.05); on one worker 0.08 and 0.10 ms (0.10, 0.07) — the members' 100 000 first chunks leave
nothing beyond a pause's noise.

**The pauses' share of the stage-6 soak's selection** (`gc_costs --runs 1 --only soak`, Hold 3,
06:13, 2.0 % before, 2.2 % after): the 40 filters of `scripts/stage6-gate.sh`, 111 test classes,
one `manytalk run --workers 15` per class, every selected test once as a `Task`, `RuntimeDiagnostics
collections` read around each class's tests: 925 tests (87 not succeeding here: skips and the plain
build's injection tests) in 5.81 s of tests, 187 collections, 610.8 ms of pauses, 3.27 ms each —
**10.5 % of the tests' time** (P1.2: 8.9 %, 186 collections of 3.24 ms in 6.75 s). The tests run
14 % faster than on P1.2's tree and the pauses do not, so their share rose; G.5's 10 µs operation
on 15 workers pays 4.8 %, the allocating callbacks 10.7 %.

### The decisions of E.4

Each decision with its experiment, its rule and its outcome, and where it is recorded; the two
remedies the rules adopted — (b) and (f) — measured again on the candidate, beside main 32e8193
(before them) in the same runs, below the table.

| E.4 | the experiment | the rule | outcome | recorded |
|---|---|---|---|---|
| (a) the barrier's cache placement | the `barrier-stats` measuring build's counts over the suite under each executor, G.5's program, the stage-6 soak's selection over 20 seeds and a browser session | more than 0.5 % of the probes missing by collision in any of them: hash the tag into the slot or go 2-way | **stays**, direct-mapped by `tag & 15`: collisions at most 0.000 49 % of the probes (P1.2, the soak's); **on the candidate at most 0.000 70 %** (the soak's, below) | P1.2: "E.4 (a): the barrier's cache placement — the collision rate"; "Ownership checks" above |
| (a) the per-method home-tag flag | a prototype on side branches, its sound variant against its control on `Plain`, the tight owned loop and G.5, on three trees | at least 2 % on dispatch-bound code or 10 % on the tight loop, without a loss elsewhere | **dropped**: 2.3 % on `Plain` on the merged tree but G.5 2.0–2.1 % slower; on no tree 2 % without a loss | P1.2: "E.4 (a): the per-method home-tag flag"; branches `p1.2-home-tag-flag` and `p1.2-home-tag-flag-inline` |
| (b) constant-time indexing of long strings | `sched_costs --only strings`: the prefix check's share of the ASCII `at:` loop at 16 K | more than 10 %: the ASCII mark; after the build, at most 10 % | **adopted** at 18.3 % (P1.2), **built** as the ASCII kind (A11.3: 19.3 % → −5.4 %); **on the candidate −5.9 %, on main 32e8193 20.0 %** | P1.2: "E.4 (b)"; ADR-021's notes of slice A11.3; below |
| (c) `#[inline]` against thin LTO, and the release profile | `tm_costs` and `tx_costs` under three builds; the release build's time | `#[inline]` at 80 % or more of thin LTO's gain on the shared-read rows; thin LTO only under 50 % | **`#[inline]` adopted** (109 %), `lto = false`, the profile written out; round 1's in-attempt cost recovered by it; the candidate's shared reads within 0.8 ns of P1.2's `#[inline]` build ("Transaction tracking") | P1.2: "E.4 (c)"; ADR-019 D.9 "Inlining" |
| (d) Q.2's levers and WS-F4.3's bottlenecks | `family_costs --only scaling,conflict`; the owner's target, D37 question 3 | a step kept when it moves the target row and no `family_costs` row is slower | A11.2: the three bottlenecks and the members establishing their own successes **kept**, 1.90× → 6.02×; A11.4: the holder's runs **not kept**, 6.04×; D38: the row's check **at least 5×**, the remaining levers M8's; **on the candidate 5.68×** ("The checks") | ADR-021's notes of slices A11.2 and A11.4; "Owner decision D38"; ADR-020's amendment |
| (e) the quadratic footprint registration | a defect, not a measurement | 10 000 footprints in one region in under 100 ms | **fixed** by A11.1: 81–82 ms for 10 000 (101 572 ms before), O(log n) a registration; `parks` at 10 000 members measurable since | ADR-021's notes of slice A11.1 |
| (f) fresh subdivisions without the tables' write lock | `sched_costs --only subdivisions`: allocating callbacks' share of compute-only callbacks' speed-up on 15 workers | under 90 %: the worker-local batch, kept when it reaches 90 % with no `tx_costs` or `family_costs` row slower | **needed** at 69.5 % (P1.2), **built and kept** (A11.5: 70.2 % → 100.0 %); **on the candidate 95.1 % and 98.5 % in two sessions, on main 32e8193 70.0 % and 69.3 %** | P1.2: "E.4 (f)"; ADR-021's notes of slice A11.5; below |
| (g) collection against live heap and roots | `gc_costs --only roots,burst,serial,soak` | a root that follows a peak fixed when its share of a pause after a burst exceeds 5 % | **recorded, none fixed**: the largest 0.04 % (the actor table's high-water mark); a pause 4.3 % of G.5's 10 µs operation on 15 workers, 8.9 % of the soak's tests; on the candidate the largest 0.05 %, a pause 4.8 % of G.5's operation and 10.5 % of the soak's tests ("Garbage collection") | P1.1 and P1.2: "Garbage collection", "E.4 (g)" |
| (h) reissuing retired tags | `sched_costs --only horizon`: the tags G.5's program, the futures demo and the soak's selection issue | measure and publish, the reissue built in M8 (D37, question 10) | **published**: 1.3 hours of allocating callbacks on 15 workers on the candidate (P1.1: 1.9 on the round-1 base), the batches' reserve at most 960 tags | P1.1: "The tag budget's horizon"; ADR-021's notes of slice A11.5; "The tag budget's horizon" below |
| F.4 shared allocation for class-side objects | `sched_costs --only classSide` | at least 2× over ADR-014's items 1–3 and a kernel class asking | **recorded, nothing adopted**; on the candidate the shared region's slot 179 ns a read beyond the loop, 0.72× a dynamic binding's default (128 ns) | P1.2: "F.4"; below |

**E.4 (b) after its build** (`sched_costs --runs 5 --only strings --offsets 8 --build cand=…
--build p12=…`, Hold 2, 05:48, the section 2.5 % before, 2.8 % after): every row the median over
eight word offsets of its String (a pad Array of 0 to 7 slots first), the rows and the builds
alternating run by run, one worker; ns per call.

| string | send | characters | the candidate | its String's kind | main 32e8193 | A11.3's after (d2a0060) / base |
|---|---|---:|---:|---|---:|---:|
| ASCII (`a`) | `at:` | 16 | 188.8 | ASCII | 190.7 | 186.9 / 191.7 |
| ASCII | `at:` | 1 024 | 178.3 | ASCII | 188.8 | 176.4 / 188.8 |
| ASCII | `at:` | 16 384 | **178.3** | ASCII | **238.4** | 177.4 / 237.5 |
| non-ASCII (`ä`) | `at:` | 16 | 212.7 | plain | 209.8 | 211.7 / 211.7 |
| non-ASCII | `at:` | 1 024 | 831.6 | plain | 888.8 | 888.8 / 900.3 |
| non-ASCII | `at:` | 16 384 | 10 559.1 | plain | 10 070.8 | 10 620.1 / 10 559.1 |
| ASCII | `size` | 16 | 178.3 | ASCII | 175.5 | 176.4 / 176.4 |
| ASCII | `size` | 1 024 | 167.8 | ASCII | 171.7 | 165.9 / 172.6 |
| ASCII | `size` | 16 384 | **160.2** | ASCII | **259.4** | 160.2 / 259.4 |
| non-ASCII | `size` | 16 | 193.6 | plain | 189.8 | 191.7 / 189.8 |
| non-ASCII | `size` | 1 024 | 854.5 | plain | 824.0 | 839.2 / 854.5 |
| non-ASCII | `size` | 16 384 | 11 230.5 | plain | 11 535.6 | 11 596.7 / 11 779.8 |
| ASCII but the last (`ä` last) | `at:` | 16 384 | 238.4 | plain | 236.5 | 255.6 / 238.4 |
| ASCII but the last | `size` | 16 384 | 4 394.5 | plain | 4 394.5 | 4 577.6 / 4 577.6 |

**The prefix check's share of the ASCII loop at 16 K: −5.9 % on the candidate** ((178.3 − 188.8) /
178.3; main 32e8193, without the kind, 20.0 %): at most 10 %, as E.4 (b) asks after the build — an
ASCII `at:` at 16 384 characters costs what one at 16 does, `size` at 16 K what it costs at 16. The
non-ASCII rows decode their prefix as before (within −6 to +5 % of main 32e8193's, the noise of rows
decoding thousands of characters a call). The row A11.3 found 7.2 % slower on its build, a String
ASCII but its last character, `at:` at 16 K — the unchanged prefix-check path, whose scan loop its
build had placed across a 128-byte boundary — reads **238.4 ns on the candidate against 236.5 on
main 32e8193 (+0.8 %)** at every one of the eight offsets within 3 %: the candidate's layout does
not have it, as A11.3 expected placement to move again.

**E.4 (f) after its build** (`sched_costs --runs 5 --only subdivisions --build cand=… --build
p12=…`, Hold 2, 05:53, the section 2.2 % before, 1.6 % after, and again in Hold 3, 06:25, 2.5 / 1.9
%): G.5's program (K = 100 000 bodies of L = 50) with compute-only callbacks and with callbacks that
each allocate one small object — the callback's first allocation, which takes its default lease's
subdivision record from its worker's batch on the candidate and creates it under the tables' write
lock on main 32e8193 —, medians of 3 (G.5's method), the programs and the builds alternating run by
run; each program's speed-up over its own inline loop.

| workers | the candidate, Hold 2: compute-only (inline / elapsed, ms), allocating | share | the candidate, Hold 3 | share | main 32e8193, Hold 2 / Hold 3: share |
|---:|---|---:|---|---:|---:|
| 1 | 0.96× (967 / 1 012), 0.97× (1 072 / 1 100) | 102.0 % | 0.97× (987 / 1 019), 0.97× (1 064 / 1 101) | 99.8 % | 101.4 % / 100.6 % |
| 2 | 1.87× (985 / 527), 1.86× (1 071 / 575) | 99.7 % | 1.87× (981 / 525), 1.85× (1 074 / 582) | 98.8 % | 97.9 % / 98.9 % |
| 4 | 3.66× (989 / 270), 3.65× (1 070 / 293) | 99.7 % | 3.56× (983 / 276), 3.59× (1 069 / 298) | 100.7 % | 95.7 % / 98.3 % |
| 8 | 6.55× (969 / 148), 6.50× (1 079 / 166) | 99.3 % | 6.71× (979 / 146), 6.32× (1 062 / 168) | 94.3 % | 92.2 % / 91.2 % |
| 15 | 10.04× (974 / 97), 9.55× (1 050 / 110) | **95.1 %** | 9.91× (981 / 99), 9.76× (1 064 / 109) | **98.5 %** | 70.0 % / 69.3 % |

**Allocating callbacks reach 95.1 % and 98.5 % of compute-only callbacks' speed-up on 15 workers
in two sessions** (A11.5: 100.0 %, its base 70.2 %), main 32e8193 70.0 % and 69.3 % beside them: E.4
(f)'s 90 % holds on the candidate. The allocating operation takes 109–110 ms on 15 workers against
150 on main 32e8193; the share moves with the compute-only operation's milliseconds (97 and 99 ms,
a point and a half each), which is why A11.5's "about 97–100 %" reads 95–99 % here.

### The checks: the two ratified numbers and D38's check of the owner's target (E.3; J.1 step 5)

ADR-018 G.5's program — K bodies of L iterations, `parallelCollect:` callbacks, the inline loop and
the operation timed in one process — on 15 workers, the window 16 the default inside a transaction.
Two programs measure it: `family_costs --runs 3 --only scaling` (Hold 1, 05:12, 3.5 % before, 2.0 %
after; medians of 3, the three operations alternating run by run; the rows the release gate's
`--with-benches` reruns), and the doit of that section through `manytalk run --workers 15` with the
candidate, main 32e8193 and b2dc524 alternating run by run, one warm-up each and medians of 5, as
slice A11.4 measured D38's number (Hold 2, 05:40, every row quiet: 3.1 / 1.7, 1.6 / 2.3, 1.7 / 2.2
%; Hold 1's run at 05:27 agrees, its 100 µs row marked at its closing reading, 12.8 %, and left
out). The `measured` column is the ratified rows' `scaling` figure and the target row's medians of
5:

| check | measured | criterion | `scaling`, medians of 3 | medians of 5: the candidate, Hold 2 / Hold 1 | main 32e8193 | b2dc524 (D38's runtime) | pass 1 (4ff745d) |
|---|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | **10.17×** | at least 8× | 10.17× (976 / 96 ms) | 10.09× / 10.01× | 10.07× | 10.09× | 10.17× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | **8.79×** | at least 7× | 8.79× (958 / 109 ms) | 8.75× / — | 8.87× | 9.10× | 7.86× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target, 8× by D37 question 3) | **5.68×** (window 16; 0.89× under window 0) | at least 5× | 5.70× (975 / 171 ms) | 5.68× (949 / 167 ms) / 5.82× (966 / 166 ms) | 5.74× | 6.22× | 1.79× |

**All three checks hold on the candidate.** The target row reads 5.68× and 5.82× in two sessions
(run by run 5.44–6.04×) and 5.70× in `scaling`: within D38's history of the row, 5.39–6.04× across
sessions and trees, and above its check by 0.7. Its operation takes what D38's runtime's takes —
166–167 ms against b2dc524's 169–172 in the same rounds —; what sets the ratio is its denominator:
`#[inline]` runs the inline loop 10 % faster (949–966 ms against b2dc524's 1 051–1 083), so the same
operation is a smaller multiple of it, 5.7–5.8× where b2dc524 reads 6.2–6.3× (D38's 6.04×, A11.4's
session). Main 32e8193, `#[inline]` without A11.3 and A11.5, reads the row as the candidate does
(5.74× and 5.79×). The ratified rows hold with their margins: 10.17× against 8× (pass 1 10.17×) and
8.79× against 7× (pass 1 7.86×, before A11.2's members establishing their own successes). **The
release gate's step 5** then ran on this branch as the gate runs it, `tools/baseline_check.py
--with-benches` under the measuring lock (06:52–06:57, the section 1.6 % before, 2.1 % after): the
recorded checks above pass, and its rerun of `family_costs --runs 3 --only scaling` reads 10.20×,
8.94× and 6.02× — every check holds, without and with the benches.

### The tag budget's horizon (E.4 h; D37, question 10)

**What is counted** (pass 1's "The tag budget's horizon"): `RuntimeDiagnostics tagBudget`, `{
issued. retired. credits. remaining }`; an image lineage issues at most 2³² − 3 subdivision tags and
reissues none before M8, so the horizon is the tags still available over a workload's rate. Since
slice A11.5 a worker takes 64 tags at a time into its batch of reserved subdivision records, and a
batch's unused tags are **reserved**: neither issued nor available, so `remaining` is fewer by them
— at most 64 a worker, 960 on 15 workers, while the batches are open —, and `issued` counts the
records created exactly as before (one a child that allocates).

**Structured operations and futures** (`sched_costs --runs 5 --only horizon`, the candidate, Hold
3, 06:16, 2.6 % before, 2.2 % after; the budget read around the operation; medians of 5, the
workloads alternating run by run; pass 1's on e319680 in parentheses):

| workload | workers | operation, ms | tags issued | tags per second | horizon, hours |
|---|---:|---:|---:|---:|---:|
| G.5's program, 10 µs bodies, compute-only callbacks (K = 100 000) | 1 | 983 (1 166) | 0 | 0 | — |
| | 15 | 98 (110) | 0 | 0 | — |
| the same, each callback allocating one small object (E.4 f) | 1 | 1 097 (1 308) | 100 000 | 91 158 (76 450) | 13.1 (15.6) |
| | 15 | 107 (158) | 100 000 | 934 579 (632 900) | **1.3** (1.9) |
| ADR-011's futures demo, 10 µs bodies (100 000 futures in batches of 10 000) | 1 | 1 322 (1 495) | 0 | 0 | — |
| | 15 | 452 (539) | 0 | 0 | — |

**The horizon moved: allocating callbacks exhaust a lineage in 1.3 hours on 15 workers, where pass 1
measured 1.9.** A child still spends one tag when it allocates; what changed is how fast they come:
A11.5's batch took the subdivision record off the tables' write lock, so G.5's allocating callbacks
run in 107 ms instead of 158 on 15 workers — 935 000 tags a second instead of 633 000 —, and on one
worker in 1 097 ms instead of 1 308 (13.1 hours instead of 15.6). The batches' reserve, 960 tags on
15 workers, is a millisecond of that rate.

**The stage-6 soak**: its selection composed as pass 1 composed it (the 40 filters of
`scripts/stage6-gate.sh`, 111 test classes, a `manytalk run --workers 15` per class, every test a
`Task`, three passes; `TaskSchedulingTest`'s second pass again waits on a checkpoint its first
arrived at and ran out of `run`'s step budget, its 9 tests not counted, as in pass 1): **8 431 tags
issued per pass**, that is per seed (pass 1 8 350), 6 401 retired by the class's last reading. Its
denominator, the soak's own wall time (`manytalk test --image <the candidate's> --parallel --seeds
1..100` with the gate's filters; Hold 3, 06:21, from a quiet reading of 4.0 %, 2.2 % after it): 931
tests (887 passing, 44 skipped) in 235.9 s, **2.36 s a seed** (pass 1 1.97 over 893 tests): 3 574
tags a second, **a horizon of 334 hours**, fourteen days of soaking (pass 1 282 hours). The gate's
1 000 seeds spend 8.4 million tags, 0.2 % of the budget.

**A browser session** is pass 1's (2026-10-27, `tools/browser_check.py`'s legs for ten minutes
against a throw-away server): 1 312 tags in 606 s, 2.2 a second, decades. Not rerun: a session's
tags are its children's first allocations, one each, which neither A11.3 nor A11.5 changed in number
(A11.5 changed where a record comes from, not whether one is spent), and its horizon is four orders
of magnitude from the others.

**The known limits' sentence** (for the statement's known limits in `docs/conformance.md` and the
CHANGELOG's 0.1.0 section), this pass's: *an image lineage issues at most 2³² − 3 region tags and
reissues none before M8 (D37, question 10); every child process that allocates spends one, so
parallel callbacks that each allocate exhaust a lineage in about an hour and a quarter on 15 workers
(thirteen hours on one), while compute-only callbacks and futures spend none, the stage-6 soak about
8 400 a seed (two weeks of soaking) and a browser session about 130 a minute (decades).*

### What moved against pass 1 and P1.2, and what was checked over environment sizes

Read through the tables of builds side by side, as P1.2's notes ask, every move is one a slice of
rounds 2 and 3 made and measured — none is new to this pass:

1. **`#[inline]` (P1.2)** moved every image-level loop: C.1's `Plain` loop from 9.4 % above e4b4bfb
   (pass 1, the image's placement) to 12.8 % below it, within 1.2 % of main 32e8193 beside it; the
   owned and shared loops 10–13 % faster, G.5's inline loops 4–5 %; the TM's shared reads 3 to 4 ns
   cheaper (within 0.8 ns of P1.2's `#[inline]` build); a future 3.2 µs instead of 4.1, every
   establishment and publication and every round trip on one worker 10 to 28 % cheaper; an exported
   failure 14.1 µs instead of 15.7 (pass 1's +2–3 µs gone); a retry 2.3 ns an undo entry instead of
   3.1; single-threaded commits 16 to 23 % faster; the in-process establishment rows 12 to 25 %.
2. **The closed children of round 2 (A11.2, A11.4)**: the owner's target row from 1.79× to 5.68× on
   15 workers (D38's check, at least 5×), 100 µs bodies inside one transaction from 7.86× to 8.79×;
   a member 0.80 µs on one worker instead of 1.50–1.91; under full conflict window 0 at 0.81–0.85×
   instead of 0.53–0.75×; no re-execution of short members on one worker; the witness's verdict
   entry 5.5 ns; a member's first chunk 32 words.
3. **The ASCII kind (A11.3)**: an ASCII `at:` and `size` at 16 384 characters cost what they cost at
   16 (the prefix check's share −5.9 %, 20.0 % on main 32e8193 beside it).
4. **The worker-local batch (A11.5)**: allocating callbacks at 95–99 % of compute-only callbacks'
   speed-up on 15 workers (70 % on main 32e8193 beside them), so their tags come faster: **the tag
   budget's horizon falls from 1.9 to 1.3 hours** of allocating callbacks on 15 workers (from 15.6
   to 13.1 on one), and the stage-6 soak's from 282 to 334 hours (more tests a seed). The
   collector's share of the allocating callbacks' operation is 10.7 % on 15 workers, of the soak's
   tests 10.5 % (P1.2 8.9 %): the work got faster, the pauses did not.
5. **The image** grew by about 1 MB (547 classes, 6 322 methods, the ASCII kind's bytes), so every
   collection copies about 0.3 ms more.

**Checked over environment sizes** (E.2: a row that moves on code whose path is identical is
believed only over several sizes; Hold 4, 06:38–06:41, the candidate and main 32e8193 alternating
run by run, medians of 5 at `MT_PAD` 0, 1 280 and 2 560 bytes, each command from a quiet reading,
1.6–2.0 % before, 1.7–2.6 % after):

| row | the candidate: elapsed, ms (range) | main 32e8193 | against main 32e8193 |
|---|---:|---:|---:|
| G.5's 1 µs bodies inside one transaction, window 16, one worker (K = 200 000) | 450 (446–450) | 451 (443–452) | −0.2 % |
| the same on eight workers | 311 (309–311) | 313 (313–315) | −0.6 % |
| G.5's 10 µs bodies inside one transaction, window 16, one worker (K = 100 000) | 1 104 (1 093–1 109) | 1 095 (1 092–1 096) | +0.8 % |

A11.5 found G.5's 1 µs bodies inside a transaction 1.5–2.6 % slower on every build of its slice and
on its controls, the barrier's work counted alike (placement, its notes), and handed the candidate's
row to this pass: **on the candidate it is main 32e8193's at every size**, the placement A11.5 met
gone with the merge's layout. Pass 1's item 5, G.5's 10 µs bodies inside a transaction on one worker
1.6–2.3 % above its predecessor's, reads +0.8 % against P1.2's tree (+1.2 %, −0.2 % and +1.1 % by
size): within the loop's noise. The in-process `acceptor` and `heap` rows over three sizes of the
bench's own environment: "Speculative bookkeeping" (a stack offset's threefold family extension at
one size, believed for no build).

## ManyTalk 0.1: the §34.4 baseline, re-checked on the release tree (9b2c121)

ADR-021 E.3, E.6 and J.1 step 5, slice WS-P1.4 (K's round 3): the release candidate's baseline (the
section above, slice P1.3's) re-checked on the release tree of ManyTalk 0.1, main 9b2c121. Two
fixes merged after the candidate, so `tools/baseline_check.py` answered "re-measure" for the section
above, rightly: it names a tree that is no longer the release's. By the integrator's decision this
is **a targeted re-check, not a full re-measure**: what the two fixes can move is measured again on
the release tree, the candidate beside it where a row compares, and every other row is carried over
from the candidate's section, row by row with the reason. This is the section the release gate's
step 5 reads. **Nothing here decides**: E.4's decisions, D38's check and the horizon's publication
stand as the candidate's section records them.

**Commit:** `9b2c121` (the release tree of ManyTalk 0.1)

**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu`
`4` — the release machine as the benches read it from `sysctl`, the Apple M4 Max of the
conditions below (12 performance and 4 efficiency cores), whose three checks bind (ADR-021 E.6;
D39). `tools/baseline_check.py` compares it with the machine it runs on: elsewhere a rerun of the
regression rows is data, and the step passes with the note "not the release machine (D39)"
(ADR-022 J row 10). Written by slice WS-D8.1 on 2026-10-29 from the release machine's own `sysctl`
— P1.4's conditions name the chip and its cores, not the model identifier.

**The tree, and what changed since 554287f.** Main 9b2c121 is the candidate with slice WS-K8
(fb78a03) and slice WS-K9 (9b2c121) merged, beside documents (P1.3's section, the CHANGELOG's 0.1.0
cut). No `*.rs` or `Cargo.*` file changed, so the release binaries are the candidate's code: the
release tree's `manytalk`, a release build of a `git archive` of 9b2c121 in a target directory of
its own, is **byte-identical** to the candidate's (5 618 640 bytes, SHA-256 `d859a574…`), and so is
its measuring build (`--features barrier-stats`); the bench binaries differ from the candidate's
only in the source path they embed (`CARGO_MANIFEST_DIR`, of equal length) and in the Mach-O UUID
and ad-hoc signature that follow from it. What changed is the image and what runs on it:

- **WS-K8**: one assertion of one test, `corpus/Kernel-Tests/PackageManagerTest.class.st`
  (`Smalltalk allClasses count:` → `IdentityObject subclasses count:`), which the suite and the
  stage-6 soak's selection run — and with them `sched_costs`' `horizon` and `gc_costs`' `soak`,
  which compose that selection, and E.4 (a)'s counts over the suite and the soak's seeds;
- **WS-K9**: the browser's panes, `web/mt-browser.js` and `web/style.css`, and the embedded assets
  regenerated into `corpus/Web-Assets/WebAssets.class.st`: the image grows by 21 152 bytes, all of
  it heap (11 353 872 → 11 375 024 bytes; still 547 classes, 6 322 methods, 37 732 completed byte
  values, 35 424 of the ASCII kind), which every collection copies and the suite's `HttpServerTest`
  serves and compares.

**What is measured again** (the brief's items, and one more):

1. **The three checks** (E.3, D38): `family_costs --runs 3 --only scaling`, the rows the gate's
   `--with-benches` reruns, on the release tree; the target row and the two ratified rows as medians
   of 5 through `manytalk run --workers 15`, the release tree and the candidate alternating run by
   run (A11.4's and P1.3's form).
2. **The soak's composition**, of which K8's test is part: `sched_costs --runs 5 --only horizon`
   (the soak's tags per seed) on the release tree, the soak's own wall time over 100 parallel seeds
   with the stage-6 gate's filters on the release tree and on the candidate (the horizon's
   denominator), and `gc_costs --runs 1 --only soak` (the pauses' share of the soak's tests) on
   both.
3. **The image's size**: `gc_costs --runs 5 --only heap,roots` on the release tree and on the
   candidate, alternating invocation by invocation.
4. **E.4 (a)'s counts over the workloads that run the changes** — the suite under each executor and
   the soak's selection over seeds 1..20 —, which the slice's brief would have carried over: the
   measuring build over the release tree's image, between holds (counts do not depend on the
   machine's load).

**Method** (E.2, as the candidate's section ran it): the measuring lock taken first — no other agent
ran — and then held for a quiet reading, total CPU (user + sys) of the second sample of `top -l 2 -n
0 -s 2` below 5 %, at most 25 minutes' wait and 60 minutes a hold, ten minutes between holds, every
command from a quiet reading of its own (P1.3's `hold2.sh`); every section brackets itself with
readings and is marked at 5 % or more, and no table takes a row from a marked run — the marked runs
were repeated, as the holds' table says —; medians as the candidate's section took them. The builds:
**the release tree** (`rel`), a release build of a `git archive` of 9b2c121 in a target directory of
its own with its bench binaries, over the image it built from its own corpus; and **the candidate**
(`cand`) beside it where a row compares, P1.3's own binaries and image (its scratch tree identical
to a fresh `git archive` of 554287f), the two builds' paths of equal length. Where both run they
alternate: run by run in the checks, invocation by invocation in `gc_costs`' `heap` and `roots`, and
the soak's wall time in the order release tree, candidate, candidate, release tree over two holds.
The benches are each tree's own bench binaries, run directly with `--manytalk` and `--image`; their
in-process sections boot their own tree's corpus.

**The machine** (E.6): the candidate's section's — Apple M4 Max, 16 cores (12 performance, 4
efficiency), 128 GB; macOS 27.2 (build 26B123, Darwin 27.2.0); `rustc 1.99.1 (58cf8f9c3 2026-10-13)`
and `cargo 1.99.1 (5f94df478 2026-08-27)`; the release profile `Cargo.toml` writes (`opt-level = 3,
lto = false, codegen-units = 16, debug = false`). Measured on 2026-10-28 from 10:48 to 12:38; the
owner's monitors (`powermetrics`, iStat Menus) and macOS's daemons ran throughout, and macOS's media
analysis (`mediaanalysisd`, about three cores) came back about every 25 minutes from 11:11 on. Each
hold's quiet reading and its commands' readings — the benches' and the checks' own sections', the
hold's for the soak's wall time —; **bold** marks 5 % or more:

| hold | the lock | the first quiet reading | commands (each section's CPU before / after, %) | marked, so repeated |
|---|---|---|---|---|
| 1 | 10:48:40–11:16:34 | 10:48:45, 3.9 % | the checks 3.9 / 4.1, 3.3 / 3.5, 3.2 / 3.4; `family_costs --runs 3 --only scaling` 3.4 / **5.2**; `sched_costs --only horizon` 3.1 / 3.2 (the hold's reading after the command 7.8 %); the soak's wall time, the release tree 4.5 / 2.5, the candidate 2.6 / 3.1; `gc_costs --only soak`, the release tree 2.7 / **23.6** (`mediaanalysisd` from 11:11); then no quiet reading within 5 minutes, the candidate's `soak` left for Hold 2 | `scaling` (Holds 2 to 4), the release tree's `soak` (Hold 2) |
| 2 | 11:26:41–11:55:12 | 11:26:43, 3.6 % | `scaling` **6.2** / 3.4; `gc_costs --only soak`, the release tree 2.9 / 3.6, the candidate 3.5 / **25.6**; the soak's wall time, the candidate 4.1 / 3.8, the release tree 2.8 / 3.5; `gc_costs --only heap,roots` (`heap`; `roots`), the release tree 2.9 / **6.4**; 3.9 / 2.7, the candidate **5.3** / 3.1; **5.4** / 2.9, the release tree 2.6 / 3.0; 3.3 / 3.2, the candidate **6.7** / **28.7**; **26.3** / 4.0 | `scaling`, the candidate's `soak`, `heap` and `roots` (Hold 3) |
| 3 | 12:05:16–12:20:23 | 12:05:19, 3.4 % | `scaling` 3.3 / **22.4**; the candidate's `soak` **5.8** / **24.1**; `heap,roots`, the candidate **6.7** / 3.4; **13.5** / **5.7**, the release tree 4.0 / **10.7**; 3.8 / 3.0, the candidate 4.1 / 3.2; 3.2 / 3.3 | `scaling`, the candidate's `soak` (Hold 4) |
| 4 | 12:30:25–12:37:53 | 12:30:28, 3.1 % | `scaling` 4.1 / 3.1; the candidate's `soak` 3.9 / **24.8** | the candidate's `soak` not again: its section's quiet run stands for it |

Between Holds 1 and 2, with the lock free, the measuring build's counts (E.4 a; counts do not depend
on the machine's load): 11:16–11:18.

### The categories on the release tree

One line per category of E.1 (§34.4's nine): the value re-checked on the release tree, or the
candidate's value carried over from the section above with the reason it carries over. Every
program a row carries over runs the candidate's code — the same `manytalk`, byte for byte, the same
bench code — over doits and fixtures that load neither K8's test nor K9's assets; the image they run
on differs from the candidate's by 21 152 bytes of asset strings, which the re-checked collector
rows below price.

| §34.4 category | program | on the release tree 9b2c121 | why it is re-checked or carried over |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | **re-checked**: G.5's 10 µs bodies **10.26×** on 15 workers, 0.45 µs an invocation on one (1 µs bodies; `scaling`); carried over from the release candidate's section (554287f): a future 3.2 µs on one worker; 10 µs futures 2.18× on 15 workers; a request 3.1 µs, a scope of one fork 5.1 µs | G.5's rows are the release gate's (J.1 step 5), so they are the release tree's; the futures demo and the round trips are `sched_costs` doits over the kernel's future, task, actor and scope classes, untouched by K8 and K9 |
| context establishment | `sched_costs --only contexts` | carried over from the release candidate's section (554287f): `childCreate` 1.45 µs, a future 1.65; `futureUnder: #(a1)` 25 µs, of it the plan 20; a fork under a read-only borrow 44 µs, of it the plan 32 | doits over the kernel's plan and child classes, which the two changes leave alone |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | **re-counted**: collisions at most 0.000 83 % of the probes (the soak's 20 seeds), all misses at most 0.43 %; carried over from the release candidate's section (554287f): `Plain` 12.8 % below e4b4bfb (2 978 against 3 414 ms); an owned read 274 ns a loop iteration | E.4 (a)'s workloads, the suite and the soak's selection, run both changes, so they were counted again (counts do not depend on the machine's load); C.1's loop and the owned loops are `tx_costs` doits over the kernel's integer and array classes |
| transaction tracking | `tx_costs`, `tm_costs` | carried over from the release candidate's section (554287f): an empty transaction 0.84 µs; an owned write in an attempt +13.5 ns; a transactional read 13.1 ns a binding, 11.4 a stripe (an ordinary one 5.5 each) | `tx_costs`' doits and in-process retry, `tm_costs` on the heap's own cells and the kernel's fixture classes: none loads K8's test or K9's assets |
| speculative bookkeeping | `family_costs` | carried over from the release candidate's section (554287f): a layer 0.76 µs over the block; a member 0.81 µs (window 16, one worker); an establishment 12.3 ns and 6.2 per read-set entry; a relabel 26–40 ns | `family_costs`' image-level sections are doits over the kernel's collection and transaction classes, its in-process sections the bench's own records; G.5's bodies inside one transaction are re-checked with the checks (below) |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | carried over from the release candidate's section (554287f): a retry 0.12 µs + 2.3 ns per undo entry; 0.359 aborts and extensions per commit on 1 024 locations at 15 workers (D.8's rule: the tick stays); a re-execution 85.8 µs (256 redo entries) | `commit_clock` drives the TM alone, without an image; the retry and the families' recovery rows are doits and in-process records that load neither change |
| fallback progress | — | not applicable: Level 0 disabled (A.2) | the release tree's statement says so, as the candidate's did |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | carried over from the release candidate's section (554287f): a failure across a transaction's boundary 14.1 µs; a future's result 1.8 µs a round trip, its typed failure 6.5 µs more, a transfer claim 12.2 µs more | doits over the kernel's exception, outcome and transfer classes, which the two changes leave alone |
| garbage collection | `gc_costs` | **re-checked**: 0.31–0.34 ms of pause per MB live (1 GB: 352 ms on one worker), the candidate's beside it within 1.5 %; 10 000 live obligations 0.2–2.5 ms; peak-following roots ≤ 1.6 µs (0.05 %); 10.7 % of the soak's tests (the candidate's section 10.5 %); carried over from the release candidate's section (554287f): G.5's run collects once, its pause 4.8 % of the 10 µs operation on 15 workers; allocating callbacks 10.7 % of theirs | the image's 21 152 more bytes, which every collection copies, and the soak's selection, which runs K8's test: `heap`, `roots` and `soak` measured again; `rate`, `serial` and `burst` are G.5's doits, which load neither change, their pauses longer by 0.007 ms at the rate `heap` measures |

### The checks on the release tree (E.3; J.1 step 5)

ADR-018 G.5's program — K bodies of L iterations, `parallelCollect:` callbacks, the inline loop and
the operation timed in one process — on 15 workers, the window 16 the default inside a transaction,
as the candidate's section measured it. Two programs: `family_costs --runs 3 --only scaling` on the
release tree (Hold 4, 12:30, 4.1 % before, 3.1 % after; Holds 1 to 3's runs, each marked at one of
its readings — 5.2 % closing, 6.2 % opening, 22.4 % closing —, are left out), and the doit of that
section through `manytalk run --workers 15`, the release tree and the candidate alternating run by
run, one warm-up each and medians of 5 (Hold 1, 10:48, every row quiet: 3.9 / 4.1, 3.3 / 3.5, 3.2
/ 3.4 %). The `measured` column is the release tree's: the ratified rows' `scaling` figure and the
target row's medians of 5.

| check | measured | criterion | `scaling` on the release tree, medians of 3 | medians of 5: the release tree | the candidate beside it | the candidate's section: `scaling` / medians of 5 |
|---|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | **10.26×** | at least 8× | 10.26× (975 / 95 ms) | 10.25× (984 / 96 ms) | 9.96× (966 / 97 ms) | 10.17× / 10.09× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | **8.81×** | at least 7× | 8.81× (978 / 111 ms) | 8.66× (953 / 110 ms) | 8.74× (961 / 110 ms) | 8.79× / 8.75× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target, 8× by D37 question 3) | **5.72×** (window 16; 0.89× under window 0) | at least 5× | 5.56× (957 / 172 ms) | 5.72× (956 / 167 ms) | 5.68× (971 / 171 ms) | 5.70× / 5.68× |

**All three checks hold on the release tree**, with the margins the candidate's section found: the
ratified rows 10.26× against 8× and 8.81× against 7× (the candidate's section 10.17× and 8.79×),
D38's row 5.72× against 5× (5.68×). In the runs alternating with the candidate, the release tree
reads every row within the candidate's run-by-run spread — D38's row 5.59–5.85× against 5.08–5.78×
—: the same binary over two images, the release tree's larger by asset strings G.5's doit never
reads. Over the four `scaling` runs, the marked ones included, the three rows read 9.93–10.26×,
8.52–8.81× and 5.56–5.76×, so D38's row stood 0.56 to 0.76 over its check in five readings. An
invocation on one worker costs 0.45 µs over 1 µs bodies (the candidate's section 0.41); over 10 µs
bodies the figure is the difference of two one-second loops in one process, 0.73 µs in the quiet
run and 0.17 to 0.54 in the marked ones (the candidate's section 0.36).

### The soak's composition and the tag budget's horizon (E.4 h)

**The soak's tags** (`sched_costs --runs 5 --only horizon`, the release tree, Hold 1, 10:54, 3.1 %
before, 3.2 % after; the budget read around the operation; medians of 5, the workloads alternating
run by run; the candidate's section's in parentheses):

| workload | workers | operation, ms | tags issued | tags per second | horizon, hours |
|---|---:|---:|---:|---:|---:|
| G.5's program, 10 µs bodies, compute-only callbacks (K = 100 000) | 1 | 1 012 (983) | 0 | 0 | — |
| | 15 | 100 (98) | 0 | 0 | — |
| the same, each callback allocating one small object (E.4 f) | 1 | 1 111 (1 097) | 100 000 | 90 009 (91 158) | 13.3 (13.1) |
| | 15 | 112 (107) | 100 000 | 892 857 (934 579) | **1.3** (1.3) |
| ADR-011's futures demo, 10 µs bodies (100 000 futures in batches of 10 000) | 1 | 1 278 (1 322) | 0 | 0 | — |
| | 15 | 455 (452) | 0 | 0 | — |

These rows load neither change and read as the candidate's: allocating callbacks exhaust a lineage
in 1.3 hours on 15 workers and 13.3 on one. The stage-6 soak's selection, composed as the
candidate's section composed it (the 40 filters of `scripts/stage6-gate.sh`, 111 test classes, a
`manytalk run --workers 15` per class, every test a `Task`, three passes), issues **8 432 tags per
pass**, that is per seed (the candidate 8 431), 6 399 retired by the class's last reading: K8's
check issues no tag, as its notes measured. `TaskSchedulingTest`'s second pass again waited on a
checkpoint its first arrived at; it had not reached `run`'s step budget after 120 s, where the
candidate's ended there, and the slice's scratch watcher stopped it by its exact pid: its 9 tests
not counted, as in every pass since pass 1.

**The soak's own wall time** (`manytalk test --parallel --seeds 1..100` with the gate's filters,
each run from a quiet reading of its own; 931 tests in every run, 887 passing and the plain build's
44 injection tests skipped):

| hold, order | the release tree: s (a seed) | the candidate: s (a seed) | readings before / after, % |
|---|---:|---:|---|
| Hold 1, 11:01 and 11:04: the release tree, then the candidate | 194.6 (1.946) | 235.5 (2.355) | 4.5 / 2.5; 2.6 / 3.1 |
| Hold 2, 11:38 and 11:42: the candidate, then the release tree | 195.5 (1.955) | 238.2 (2.382) | 4.1 / 3.8; 2.8 / 3.5 |

**K8 runs the soak 17.6 % faster**: 1.95 s a seed on the release tree against 2.37 on the candidate
beside it (the candidate's section 2.36). The class-definition test's check sorted every class the
session had linked, at every seed — some 2 900 more classes by the 100th seed of this selection
(K8's notes, item 6) —, and now counts `IdentityObject`'s subclasses. At 8 432 tags a seed, 1.95 s a
seed is 4 320 tags a second: **a horizon of 276 hours, eleven and a half days of soaking** (the
candidate's section: 334 hours, two weeks). The soak spends its tags faster, not more of them: the
gate's 1 000 seeds still spend 8.4 million, 0.2 % of the budget.

**A browser session** is pass 1's (the candidate's section says why): 2.2 tags a second, decades.

**The known limits' sentence** (the statement's in `docs/conformance.md`, the CHANGELOG's 0.1.0
section), the release tree's: *an image lineage issues at most 2³² − 3 region tags and reissues none
before M8 (D37, question 10); every child process that allocates spends one, so parallel callbacks
that each allocate exhaust a lineage in about an hour and a quarter on 15 workers (thirteen hours on
one), while compute-only callbacks and futures spend none, the stage-6 soak about 8 400 a seed
(eleven and a half days of soaking) and a browser session about 130 a minute (decades).* Only the
soak's figure moved: two weeks on the candidate.

### The collector on the release tree's image (`gc_costs --only heap,roots,soak`)

**Pauses over live heaps** (`heap`: a graph of 144-byte objects held by the invoker, one collection
forced to settle it, then R forced and timed; medians of 5, the worker counts alternating; ms per
forced collection, the doit's wall time): the release tree's quiet run (Hold 2, 11:51, 2.6 % before,
3.0 % after) and the candidate's (Hold 3, 12:18, 4.1 / 3.2 %) of the seven invocations the two
trees made alternating — the other five each marked at one reading, every one of their rows within
1.5 % of its tree's quiet run —; the candidate's section's in parentheses.

| graph | objects | the release tree: 1 / 4 / 15 workers, ms | the candidate: 1 / 4 / 15 workers, ms | live after, MB | ms per MB live | roots visited, 1 / 4 / 15 workers |
|---:|---:|---:|---:|---:|---:|---:|
| 10 MB | 73 000 | 6.60 / 6.75 / 6.85 | 6.70 / 6.70 / 6.90 (6.65 / 6.60 / 6.85) | 21.5 | 0.31–0.32 | 2 344 / 2 446 / 2 820 |
| 100 MB | 729 000 | 38.4 / 38.9 / 39.3 | 38.4 / 39.0 / 39.4 (38.2 / 38.9 / 39.1) | 117.0 | 0.33–0.34 | |
| 1 GB | 7 282 000 | 351.8 / 361.0 / 363.4 | 351.6 / 360.4 / 364.0 (349.0 / 359.8 / 361.2) | 1 067.5 | 0.33–0.34 | |

The release tree's pauses are the candidate's: every row within 1.5 % of the candidate's beside it
and within 2.3 % of the candidate's section, 0.31 to 0.34 ms of pause per MB live on both, the same
live heaps after the collections and the same roots visited. The image's 21 152 more bytes are 0.007
ms of a pause at that rate, below the rows' noise.

**Pauses against the root set** (`roots`, in-process on each tree's booted image under the reference
executor, each kind grown to a burst's peak and released; pauses the mean of 5 forced collections):
the release tree's quiet run (Hold 2, 11:52, 3.3 / 3.2 %) and the candidate's (Hold 3, 12:20, 3.2 /
3.3 %):

| kind (records at the peak) | pause at the base / the peak / after the release, ms: the release tree | the candidate | ms per 10⁴ roots: the release tree / the candidate | the traces after the release beyond the base, µs: the release tree / the candidate |
|---|---:|---:|---:|---:|
| children, futures parked on a gate (10 000) | 3.41 / 5.24 / 3.52 | 3.27 / 5.21 / 3.41 | 0.09 / 0.09 | 0.2 / 0.4 |
| endpoints, pending `TransferReceiver`s (10 000) | 3.28 / 3.57 / 3.28 | 3.21 / 3.46 / 3.16 | 0.10 / 0.08 | 0.3 / 0.3 |
| leases and grants, forks under a read-only borrow (10 000) | 3.31 / 5.80 / 3.24 | 3.22 / 5.76 / 3.22 | 0.11 / 0.12 | 0.5 / 0.5 |
| actors, idle, then closed (4 000) | 3.28 / 3.47 / 3.32 | 3.21 / 3.40 / 3.19 | 0.08 / 0.08 | 1.6 / 1.5 |
| regions, explicit `OwnedRegion`s (10 000) | 3.31 / 3.87 / 3.26 | 3.31 / 3.84 / 3.19 | 0.56 / 0.53 | 0.7 / 0.7 |

The base pause, a collection of the booted image's own heap, reads 3.28 to 3.41 ms on the release
tree and 3.21 to 3.31 on the candidate in these two runs, 3.25–3.41 over the release tree's three
runs and 3.21–3.46 over the candidate's four, marked ones included (the candidate's section
3.25–3.36): the spread of one run against another, not the image's 21 KB. Live records cost what
they cost on the candidate — 10 000 live obligations 0.2 to 2.5 ms of pause —, and **the roots that
follow a peak** at most 1.6 µs after the release on both trees (the actor table's walk to its
high-water mark), 0.05 % of a pause: E.4 (g)'s outcome stands.

**The pauses' share of the stage-6 soak's selection** (`gc_costs --runs 1 --only soak`, one pass
composed as the candidate's section composed it: the 40 filters, 111 test classes, one `manytalk run
--workers 15` per class, every selected test once as a `Task`, `RuntimeDiagnostics collections` read
around each class's tests; 925 tests, 87 not succeeding here, skips and the plain build's injection
tests):

| tree | run | the tests' time, s | collections | pauses, ms | pause per collection, ms | the pauses' share of the tests' time |
|---|---|---:|---:|---:|---:|---:|
| the release tree | Hold 2, 11:31 (2.9 / 3.6 %) | 5.89 | 192 | 632.3 | 3.29 | **10.73 %** |
| the candidate | its section (P1.3's Hold 3, 06:13, 2.0 / 2.2 %) | 5.81 | 187 | 610.8 | 3.27 | 10.51 % |

The release tree's tests pay 10.7 % of their time to the collector, the candidate's 10.5 % in its
section. This slice's three runs of the candidate, each marked at its closing reading by macOS's
media analysis (24–26 %), read 11.00, 10.62 and 10.35 % and are left out, as is the release tree's
first run, marked the same way (10.77 %): the share does not move beyond a run's spread. K8's check
costs this composition little — each class runs in a fresh session of some 580 linked classes,
where the old check took 43 to 45 ms (K8's notes) —, unlike the soak itself, which runs each test's
seeds one after another in one session.

**Carried over** from the release candidate's section (554287f): `rate` (allocating callbacks 10.1
times as fast on 15 workers as on one, one collection per 55 MB, 10.7 % of the operation on 15
workers), `serial` (G.5's operation collects once, its pause 4.8 % of the 10 µs operation on 15
workers) and `burst` (the members' 100 000 first chunks leave nothing beyond a pause's noise): G.5's
doits, which load neither change, their collections copying the image's 21 152 more bytes — 0.007 ms
of a pause of 3.3 to 4.9 ms at the rate `heap` measures, under 0.2 %.

### E.4 (a)'s counts on the release tree's image

The measuring build of the release tree (`cargo build --release --features barrier-stats -p
manytalk` over 9b2c121's tree, in a target directory of its own: byte-identical to the candidate's,
which the candidate's section counted with), its report (`MANYTALK_BARRIER_STATS`) over the two
workloads that run the changes — the suite under each executor, where `PackageManagerTest` runs K8's
check and `HttpServerTest` serves K9's assets and compares them byte by byte, and the stage-6 soak's
selection over seeds 1..20 with the gate's 40 filters —, between Holds 1 and 2, 11:16–11:18, the
lock free (counts do not depend on the machine's load); the candidate's section's counts in
parentheses:

| workload | accesses | decided by the tag | probes of the read and write sets | misses, % of the probes | first use | after a flush | **collisions** | third set: hits / refills | never cached | refused | flushes | **collision rate** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the suite, reference executor (1606 tests) | 120 697 345 (120 574 011) | 20 963 035 | 99 734 310 | 47 395 (0.048 %) | 9 004 | 5 016 | **16** (16) | 30 167 / 846 | 2 231 | 115 | 19 955 | **0.000 016 %** |
| the suite, parallel executor (15 workers) | 120 843 933 (120 719 694) | 21 133 047 | 99 710 886 | 27 189 (0.027 %) | 8 989 | 6 081 | **39** (26) | 8 883 / 850 | 2 232 | 115 | 22 272 | **0.000 039 %** |
| the stage-6 soak's selection, seeds 1..20 (931 tests) | 131 108 505 (139 618 972) | 27 076 850 | 104 031 655 | 445 674 (0.428 %) | 116 919 | 64 909 | **865** (769) | 199 429 / 16 892 | 44 620 | 2 040 | 407 342 | **0.000 83 %** |

No way forgot a tag (`forgotten` 0), so every collision is counted. The reference executor's count,
the deterministic one, moved by the two changes alone: 123 334 more protected accesses of 120.6
million (0.1 %: 150 482 more probes, 27 148 fewer decided by the tag), one more miss — a first use
after a flush — and the same 16 collisions; the parallel executor's counts vary from run to run. The
soak's 20 seeds made 8.5 million fewer accesses (6.1 %) — the sort K8's check no longer makes, which
grew with the seeds — and **865 collisions in 104.0 million probes, 0.000 83 %** (the candidate's
769, 0.000 70 %): six hundred times under E.4 (a)'s 0.5 %, so the placement stays as decided. The
soak's other misses come to 0.43 % of its probes (0.41 %). G.5's three workloads run neither change,
so their counts are the candidate's section's (4 misses in 100 145 probes, no collision), as P1.2's
browser session is (no collision in 13.4 million probes).

### What moved against the candidate, and what did not

1. **The soak's time** (K8): its 100 seeds run 17.6 % faster, 1.95 s a seed against the candidate's
   2.37 beside it, so **the horizon's soak figure falls from 334 to 276 hours**, from two weeks to
   eleven and a half days of soaking, its tags per seed unchanged (8 432); the statement's known
   limits take the release tree's sentence.
2. **The soak's barrier counts** (K8): 6.1 % fewer protected accesses over its 20 seeds, collisions
   0.000 83 % of the probes; E.4 (a)'s outcome unchanged.
3. **Nothing else.** The three checks read as the candidate's beside them and as its section's; the
   collector's pauses over live heaps and root sets are within 1.5 % of the candidate's beside them,
   the image's 21 152 more bytes 0.007 ms a pause, below the noise; the soak's pauses' share is
   within a run's spread of the candidate's; the horizon's other rows, the suite (1606 tests, 1562
   passing and 44 skipped under each executor) and the reference executor's barrier counts, but for
   the changes' own accesses, are the candidate's. The rows carried over stand as the candidate's
   section measured them (the categories' table says why each carries over).

## ManyTalk 0.1 on a second machine: §34.4's categories on an Apple M3 Ultra (studio1, 36770fa)

ADR-021 E.1, E.2 and E.6, slice WS-P1.5 (K's round 3): the owner asked, before the tag `v0.1.0`,
for a clean installation of ManyTalk from GitHub on a second machine with another CPU configuration,
the full release gate and the measuring there. This section is the measuring: every §34.4 category
of E.1 on studio1, an Apple M3 Ultra, by the six benches as the release candidate's section ran
them, over the release tree 36770fa cloned from GitHub — its binary the release machine's code byte
for byte, its image the same bytes —, the scaling rows and the release gate's three checks on 15
workers, the checks' count, beside the release machine's, and at studio1's own sizes, 23 and 31
workers. **It is not the baseline.** ManyTalk 0.1 publishes the release machine's (E.6), the
section above, which the release gate's step 5 reads; this heading does not name the baseline, so
`tools/baseline_check.py` keeps reading that one. Nothing here decides. The clean installation, the
gate's steps on studio1 and the browser legs through a tunnel are ADR-021's "Implementation notes
of slice P1.5".

**Commit:** `36770fa` (the release tree, cloned from GitHub on studio1)

**The machine.** studio1 (`MacStudio1-C4`): an Apple M3 Ultra — two M3 Max dies joined by
UltraFusion —, 32 cores, 24 performance cores in four clusters of six (16 MB of L2 each) and 8
efficiency cores in two clusters of four, 512 GB; macOS 27.0 (build 26A428, Darwin 27.0.0); the
release's compiler, rustup's `stable`, `rustc 1.99.1 (58cf8f9c3 2026-10-13)` and `cargo 1.99.1
(5f94df478 2026-08-27)`, Xcode's SDK 27.0 and ld-27037.1 as on the release machine; Python 3.15.2.
The release machine (E.6): an Apple M4 Max, 16 cores, 12 performance cores in two clusters of six
and 4 efficiency cores, 128 GB, macOS 27.2. **The worker counts**: 15 workers are the release
machine's cores less one — its 12 performance cores and three efficiency cores, which set the span
of a parallel operation — and fewer than studio1's performance cores; studio1's own sizes are 23,
its performance cores less one, and 31, its cores less one, the parallel executor's default there,
on which the gate's soak ran. Which cores macOS gives the workers is its own choice: there is no
pinning ("Threats to validity" below).

**The binaries.** Each a release build of a `git archive` of its commit in a target directory of
its own under `~/dev/ManyTalk-release/p15` on studio1, over the image it built from its own corpus
(the candidate's section's form): the release tree 36770fa (`rel`), with its bench binaries, its
fault-injection build and its measuring build (`--features barrier-stats`), and beside it where a
table compares, the candidate's section's three: main 32e8193 (`p12`, P1.2's merge, before the
ASCII kind and the batch), b2dc524 (`d38`, the runtime D38's 6.04× was measured on, before
`#[inline]`) and e4b4bfb (C.1's base). The release tree's `manytalk` is the release machine's code
byte for byte: of its 5 618 640 bytes 47 differ from P1.4's build of 9b2c121 on the release machine
— the 16 of the Mach-O `LC_UUID` and 31 in the ad-hoc signature's hash of the page that holds it —;
its image is the release tree's image on the release machine, byte for byte (SHA-256 `2368d4f9…`);
the bench binaries carry the candidate's names (`tx_costs-b67d56352ab4bc3a`, …). A release build of
`manytalk` takes 7 s on studio1.

**Method** (E.2, as the candidate's section ran it): studio1's own measuring lock
(`~/dev/ManyTalk-release/MEASURING`, the one its gate's step 5 takes), taken first and held for a
quiet reading on studio1 — total CPU (user + sys) of the second sample of `top -l 2 -n 0 -s 2`
below 5 %, which on 32 cores leaves 1.6 cores to others —, at most 25 minutes' wait and 60 minutes
a hold, ten minutes between holds, every command from a quiet reading of its own (P1.3's
`hold2.sh`); every section brackets itself with readings and is marked at 5 % or more, and no table
takes a row from a marked run; medians as the candidate's section took them; the builds alternating
run by run where a row compares. Other users' processes ran on studio1 throughout — the owner's
console session and terminals, a `btop` — and nothing of theirs was stopped; the machine was
quieter than the release machine's sessions, every section's readings between 0.4 and 3.0 %.
Measured on 2026-10-28 from 15:23 to 17:03, after studio1's release gate (13:25–15:20). Each
hold's quiet reading and its commands' readings; **bold** marks 5 % or more:

| hold | the lock | the first quiet reading | commands (each section's CPU before / after, %) | marked, so repeated |
|---|---|---|---|---|
| the gate's step 5 | 15:01–15:06, taken and released by `tools/baseline_check.py` itself | 1.6 % (the tool's) | `family_costs --runs 3 --only scaling` 0.6 / 0.5: the gate's rerun of the regression rows | — |
| the counts | 15:23–15:27, no lock (counts do not depend on the machine's load) | — | the measuring build over the suite (three runs), G.5's program (five) and the soak's 20 seeds (two) | — |
| 1 | 15:26:59–15:49:25 | 15:27:01, 1.0 % | the checks on 15 workers with three builds 0.6 / 0.5, 0.5 / 0.5, 0.5 / 1.1; `family_costs --runs 3 --only scaling` on 1 to 31 workers 0.5 / 0.6; the checks on 23 workers 0.6 / 0.7, 0.5 / 0.7, 0.4 / 0.7 and on 31 0.6 / 0.6, 0.6 / 0.4, 0.5 / 0.8; `tm_costs`: `ordinary` 0.6 / 0.6, `transactional` 0.8 / 0.5, `readers` 0.6 / 0.4, `false-sharing` 1.2 / 0.6, `fixtures` 0.6 / 0.8; `commit_clock` 0.5 / 1.0, 0.4 / 0.5, 0.6 / 0.5; `tx_costs` with two builds: `rollback` 0.5 / 1.0, `detection` 0.6 / 0.5, `failures` 1.1 / 0.5, `retry` 0.7 / 0.5, `plain` 1.1 / 1.2, `g5` 0.6 / 0.4; `family_costs --only conflict` on 1 to 31 workers 0.6 / 0.5; `recovery` 0.4 / 0.5, `acceptor` 0.6 / 0.5, `witness` 0.5 / 0.5, `heap` 0.5 / 0.4 | none |
| 2 | 15:59:26–16:17:30 | 15:59:29, 0.9 % | `family_costs`: `layers` 0.5 / 0.6, `members` 0.8 / 0.7, `reads` 0.5 / 0.5, `parks` 0.5 / 0.6; `sched_costs`: `futures-demo` on 1 to 31 workers 0.5 / 0.6, `futures-loops` 0.5 / 0.6, `contexts` 0.5 / 1.0, `publication` 0.5 / 0.5, `strings` with two builds 0.5 / 0.5, `subdivisions` with two builds on 1 to 31 workers 0.5 / 1.1, `classSide` 0.5 / 0.5 | none |
| 3 | 16:27:31–16:49:00 | 16:27:33, 1.9 % | `gc_costs`: `heap` 0.7 / 0.8, `roots` 0.9 / 0.8, `rate` on 1 to 31 workers 1.0 / 0.6, `serial` 0.5 / 2.0, `burst` 2.3 / 3.0, `soak` 0.6 / 0.6; the horizon 0.7 / 0.6; the soak's wall time over 100 seeds on 31 workers 0.8 / 1.0 and on 15 0.7 / 1.1 | none |
| 4 | 16:59:01–17:03:17 | 16:59:03, 1.4 % | over three environment sizes, the release tree and b2dc524 alternating (the commands' readings): G.5's 10 µs bodies inside one transaction on 15 workers 0.7 / 0.9, outside one 1.3 / 0.5, its 100 µs bodies inside one 0.8 / 0.8; the checks on 15 workers with three builds again 0.8 / 0.6, 0.6 / 0.6, 0.5 / 0.6 | none |

### The categories at a glance

One line per category of E.1 (§34.4's nine); the parts below have the tables, their conditions and
the comparisons. The release machine's figures are the release tree's where the section above
re-checked them and the candidate's otherwise, its binary the release tree's.

| §34.4 category | program | studio1: the release tree 36770fa | the release machine (the sections above) |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | a future 4.05 µs on one worker; 10 µs futures 2.29× on 4 workers, 1.92× on 15; G.5's 10 µs bodies **11.18×** on 15, 15.92× on 23, 17.05× on 31; a request 3.46 µs, a scope of one fork 5.68 µs | 3.22 µs; 2.48×, 2.18×; 10.26×; 3.10, 5.06 µs |
| context establishment | `sched_costs --only contexts` | `childCreate` 1.70 µs, a future 1.95; `futureUnder: #(a1)` 30 µs, of it the plan 22; a fork under a read-only borrow 54 µs, of it the plan 36 | 1.45, 1.65; 25, 20; 44, 32 µs |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | `Plain` 10.2 % below e4b4bfb (3 605 against 4 014 ms); an owned read 316 ns a loop iteration; collisions at most 0.000 83 % of the probes, all misses at most 0.44 % | 12.8 % below (2 978 against 3 414); 274 ns; 0.000 83 %, 0.43 % |
| transaction tracking | `tx_costs`, `tm_costs` | an empty transaction 0.98 µs; an owned write in an attempt +11.0 ns; a transactional read 14.6 ns a binding or a stripe (an ordinary one 6.2 and 6.6) | 0.84 µs; +13.5 ns; 13.1, 11.4 (5.5 each) |
| speculative bookkeeping | `family_costs` | a layer 0.82 µs over the block; a member 0.90 µs (window 16, one worker); an establishment 11.8 ns and 7.2 per read-set entry; a relabel 30–49 ns | 0.76, 0.81 µs; 12.3 and 6.2 ns; 26–40 ns |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | a retry 0.12 µs + 2.4 ns per undo entry; 0.367 aborts and extensions per commit on 1 024 locations at 15 workers (D.8's rule: the tick stays); a re-execution 101 µs (256 redo entries) | 0.12 µs + 2.3 ns; 0.359; 85.8 µs |
| fallback progress | — | not applicable: Level 0 disabled (A.2) | — |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | a failure across a transaction's boundary 17.1 µs; a future's result 2.2 µs a round trip, its typed failure 8.1 µs more, a transfer claim 15.4 µs more | 14.1 µs; 1.8, 6.5, 12.2 µs |
| garbage collection | `gc_costs` | 0.34–0.41 ms of pause per MB live (1 GB: 404 ms on one worker), +9 % from 1 to 15 workers; 10 000 live obligations 0.2–2.8 ms; peak-following roots ≤ 1.7 µs (0.05 %); G.5's run collects once, its pause 4.85 % of the 10 µs operation on 15 workers; 10.0 % of the soak's tests | 0.31–0.34 ms (352 ms), +3 %; 0.2–2.5 ms; 1.6 µs; 4.8 %; 10.7 % |

### Explicit scheduling overhead (ADR-011's futures demo, G.5: `sched_costs`, `family_costs`)

**ADR-011's futures demo** (`sched_costs --runs 5 --only futures --workers 1,2,4,8,15,23,31`'
`futures-demo`, Hold 2, 16:03, 0.5 % before, 0.6 % after): K independent futures from one producer,
in batches, against the same loops inline; medians of 3, the executors alternating run by run; the
release machine's, from the candidate's section, in parentheses.

| body (K, batch) | executor | inline, ms | futures, ms | speed-up | µs of overhead per future |
|---|---|---:|---:|---:|---:|
| 10 µs (100 000, 10 000) | reference | 1 101 | 1 535 | 0.72× (0.73×) | 4.34 (3.58) |
| | 1 worker | 1 090 | 1 495 | 0.73× (0.75×) | **4.05** (3.22) |
| | 2 workers | 1 085 | 815 | 1.33× (1.39×) | |
| | 4 workers | 1 097 | 478 | 2.29× (2.48×) | |
| | 8 workers | 1 091 | 543 | 2.01× (2.20×) | |
| | 15 workers | 1 104 | 575 | 1.92× (2.18×) | |
| | 23 workers | 1 094 | 573 | 1.91× | |
| | 31 workers | 1 080 | 588 | 1.84× | |
| 100 µs (10 000, 10 000) | reference | 1 084 | 1 163 | 0.93× (0.96×) | 7.9 (3.5) |
| | 1 worker | 1 064 | 1 126 | 0.94× (0.97×) | 6.2 (3.1) |
| | 4 workers | 1 066 | 310 | 3.44× (3.86×) | |
| | 8 workers | 1 071 | 169 | 6.34× (6.87×) | |
| | 15 workers | 1 081 | 100 | 10.81× (10.78×) | |
| | 23 workers | 1 082 | 74 | 14.62× | |
| | 31 workers | 1 056 | 68 | 15.53× | |
| 1 ms (1 000, 1 000) | reference | 1 088 | 1 112 | 0.98× (1.02×) | |
| | 1 worker | 1 073 | 1 085 | 0.99× (0.99×) | |
| | 4 workers | 1 093 | 299 | 3.66× (3.91×) | |
| | 8 workers | 1 093 | 155 | 7.05× (7.50×) | |
| | 15 workers | 1 089 | 84 | 12.96× (12.11×) | |
| | 23 workers | 1 091 | 56 | 19.48× | |
| | 31 workers | 1 072 | 49 | 21.88× | |

A future's explicit scheduling overhead — creation, settlement, one `value` — is **4.05 µs** on one
worker and 4.34 µs on the reference executor (the release machine 3.22 and 3.58), and the inline
loops run 12 % slower than there (1 064–1 104 ms against 951–987): one core of the M3 Ultra against
one of the M4 Max. 10 µs futures from one producer peak at 2.29× on 4 workers, the producer's bound
as on the release machine; 100 µs and 1 ms futures keep scaling past 15 workers, to 15.5× and 21.9×
on 31.

**ADR-018 G.5's program outside a transaction**, M4's rows of `family_costs --runs 3 --only scaling
--workers 1,2,4,8,15,23,31` (Hold 1, 15:28, 0.5 % before, 0.6 % after; medians of 3, the three
operations alternating), the release machine's — the release tree's quiet `scaling` run, P1.4's
Hold 4 — in parentheses:

| body (K) | workers | elapsed, ms | speed-up | µs per invocation on one worker |
|---|---:|---:|---:|---:|
| 1 µs (200 000) | 1 | 419 (342) | 0.70× (0.74×) | 0.62 (0.45) |
| | 4 | 127 (100) | 2.34× (2.56×) | |
| | 15 | 63 (52) | 4.71× (5.02×) | |
| | 23 | 56 | 5.27× | |
| | 31 | 53 | 5.58× | |
| 10 µs (100 000) | 1 | 1 206 (1 044) | 0.94× (0.93×) | 0.76 (0.73) |
| | 4 | 328 (271) | 3.47× (3.62×) | |
| | 8 | 177 (146) | 6.40× (6.82×) | |
| | 15 | 101 (95) | **11.18×** (10.26×) | |
| | 23 | 71 | **15.92×** | |
| | 31 | 66 | **17.05×** | |
| 100 µs (10 000) | 1 | 1 138 (993) | 0.98× (0.99×) | — |
| | 15 | 83 (82) | 13.52× (12.05×) | |
| | 23 | 56 | 19.77× | |
| | 31 | 48 | 22.81× | |

G.5's operation outside a transaction scales further on studio1 than the release machine can: on
15 workers 11.18× against 10.26× — room on fifteen of studio1's 24 performance cores, where three of
the release machine's fifteen workers run on its efficiency cores — and on studio1's own sizes
15.92× and 17.05×. An invocation costs 0.62–0.76 µs on one worker (the release machine 0.45–0.73;
`tx_costs`' `g5`, Hold 1, 0.84 µs on the release tree and 0.75 on main 32e8193): differences of
one-second loops, within a few tenths of a µs.

**The round trips one at a time** (`sched_costs --runs 5 --only futures`' `futures-loops`, Hold 2,
16:06, 0.5 / 0.6 %): µs per round trip beyond the bare block (`[ i ] value`, 0.12 µs), medians of
5, the rows alternating; 50 000 iterations (20 000 forks of one scope); the release machine's in
parentheses.

| round trip | reference | 1 worker | 15 workers |
|---|---:|---:|---:|
| an actor request, `(ref request: #yourself) value` | 3.82 (3.36) | 3.46 (3.10) | 6.14 (5.46) |
| `(Task execute: [ i ]) value` | 2.42 (2.14) | 2.44 (2.16) | 5.14 (4.90) |
| `([ i ] future) value` | 2.16 (1.90) | 2.18 (1.96) | 5.84 (5.12) |
| `TaskScope run:` with one `fork:` and its `join` | 5.78 (5.10) | 5.68 (5.06) | 9.06 (8.48) |
| a fork of one scope of 20 000, one `join` (per fork) | 3.38 (2.90) | 3.23 (2.80) | 3.88 (3.45) |

Every round trip costs 5 to 17 % more than on the release machine, on one worker as on 15.

### Context establishment (`sched_costs --only contexts`)

`sched_costs --runs 5 --only contexts` (Hold 2, 16:06, 0.5 % before, 1.0 % after): the creator's
loop of 20 000 establishments (10 000 forks) timed while the children run on the three other
workers of four, every child awaited afterwards; medians of 5, the rows alternating; the release
machine's in parentheses.

| establishment | µs |
|---|---:|
| a future with no capture, `[ 7 ] future` | 1.95 (1.65) |
| the primitive alone (`childCreate`) | 1.70 (1.45) |
| an empty plan, `[ 7 ] futureUnder: #()` | 15.90 (13.55) |
| one snapshot entry, `[ a1 ] futureUnder: #(a1)` | 29.85 (24.95) |
| eight snapshot entries | 229.00 (195.70) |
| eight captured immutable bindings, `[ x1 + … + x8 ] future` | 3.40 (2.85) |
| `asSafeCallable` construction, one captured binding | 1.15 (1.00) |
| a turn's start: `ref send: #yourself` and the turn, pipelined (per message) | 3.15 (2.75) |
| a fork of one scope, `scope fork: [ i ]`, joined (per fork) | 4.10 (3.20) |
| the same under `BorrowRequest readOnly:` of a region's whole footprint (per fork) | 53.60 (44.10) |
| `TransferResult build: [ Array with: i ]` | 13.60 (10.85) |
| the plan alone, `#(a1) asCapturePlan asIndependentPlan` | 22.30 (19.75) |
| the plan alone, eight names | 222.40 (190.20) |
| a read-only borrow's plan alone, `TaskScope plan: … for: #fork` | 35.80 (31.60) |

Every row 13 to 28 % above the release machine's, the shape the same: `childCreate` 1.70 µs of a
future's 1.95, and the plan is the establishment — an empty plan 14 µs more than `future`, the
first snapshot entry 14 µs more, each further one 28 µs, a read-only borrow 50 µs a fork.

### Ownership checks (C.1: `tx_costs`' `Plain` loop and the owned loops; the barrier's misses)

**C.1's `Plain` loop** (`tx_costs --runs 5 --build rel=… --build p12=… --base-manytalk <e4b4bfb>
--base-image <its image>`, Hold 1, 15:45, the section 1.1 % before, 1.2 % after): the three builds
alternating run by run, ms per million iterations; the release machine's from the candidate's
section.

| build | studio1: runs, ms | median, ms | against e4b4bfb | the release machine: median, ms | against e4b4bfb |
|---|---|---:|---:|---:|---:|
| the release tree | 3 540, 3 663, 3 590, 3 605, 3 613 | 3 605 | **−10.2 %** | 2 978 | −12.8 % |
| main 32e8193 (P1.2's merge) | 3 582, 3 603, 3 630, 3 615, 3 521 | 3 603 | −10.2 % | 3 015 | −11.7 % |
| e4b4bfb (ADR-019's base), over its own image | 4 005, 4 066, 4 049, 4 014, 3 997 | 4 014 | — | 3 414 | — |

The dispatch-bound loop takes 21 % longer on studio1 (3 605 against 2 978 ms; e4b4bfb's 18 %), and
the release tree stays below ADR-019's base, by 10.2 % where the release machine measured 12.8 %:
`#[inline]`'s gain holds on the M3 Ultra, a few points smaller. The owned loops outside an attempt
(the next part's `rollback` rows): `a at: i` 316 ns per iteration (the release machine 274), `a at:
i put: k` 370.3 and 359.7 ns (313.7 and 308.7). The barrier's per-access cost on owned storage is
`tm_costs`' heap accessors, 2.73 ns relaxed and 2.85 ns SeqCst for a read (2.35 and 2.43), the loop
alone 2.31 (2.14).

**The miss rate of the barrier's caches** (E.4 a): the release tree's measuring build on studio1,
its report (`MANYTALK_BARRIER_STATS`) over the suite under the reference executor and under the
parallel executor on 31 workers (studio1's default) and 15, G.5's program (10 µs bodies) outside a
transaction on 15, 31 and one worker and inside one on 15 and 31, and the stage-6 soak's selection
over seeds 1..20 on 31 and on 15 workers (`manytalk test --parallel --seeds 1..20` with the gate's
40 filters, and with `--workers 15`), 15:23–15:27, before Hold 1 (counts do not depend on the
machine's load):

| workload | accesses | decided by the tag | probes of the read and write sets | misses, % of the probes | first use | after a flush | **collisions** | third set: hits / refills | never cached | refused | flushes | **collision rate** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the suite, reference executor (1606 tests) | 120 665 414 (120 697 345) | 20 940 014 | 99 725 400 | 47 395 (0.048 %) | 9 004 | 5 016 | **16** (16) | 30 167 / 846 | 2 231 | 115 | 19 955 | **0.000 016 %** |
| the suite, parallel executor, 31 workers | 120 786 071 | 21 074 595 | 99 711 476 | 29 233 (0.029 %) | 9 055 | 6 171 | **41** | 10 769 / 850 | 2 231 | 116 | 21 207 | **0.000 041 %** |
| the suite, parallel executor, 15 workers | 120 811 825 (120 843 933) | 21 082 893 | 99 728 932 | 28 786 (0.029 %) | 9 019 | 6 250 | **57** (39) | 10 262 / 851 | 2 232 | 115 | 21 754 | **0.000 057 %** |
| G.5's program, 15 workers | 200 190 (200 177) | 100 033 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** (0) | 0 / 0 | 0 | 0 | 16 | **0** |
| G.5's program, 31 workers | 200 163 | 100 031 | 100 132 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 32 | **0** |
| G.5's program, one worker | 200 203 (200 177) | 100 034 | 100 169 | 4 (0.004 %) | 2 | 2 | **0** (0) | 0 / 0 | 0 | 0 | 2 | **0** |
| G.5's program inside one transaction, 15 workers | 200 191 (200 178) | 100 034 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** (0) | 0 / 0 | 0 | 0 | 83 | **0** |
| G.5's program inside one transaction, 31 workers | 200 191 | 100 034 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 162 | **0** |
| the stage-6 soak's selection, seeds 1..20, 31 workers (931 tests) | 130 712 412 | 26 714 262 | 103 998 150 | 457 706 (0.440 %) | 113 298 | 70 508 | **847** | 209 501 / 16 892 | 44 620 | 2 040 | 382 909 | **0.000 81 %** |
| the same, 15 workers | 130 635 224 (131 108 505) | 26 590 338 | 104 044 886 | 453 565 (0.436 %) | 112 179 | 73 788 | **868** (865) | 203 173 / 16 897 | 44 623 | 2 037 | 391 099 | **0.000 83 %** |

No way forgot a tag (`forgotten` 0), so every collision is counted. The highest rate is the soak's
on 15 workers, 868 collisions in 104.0 million probes — **0.000 83 %, six hundred times under E.4
(a)'s 0.5 %**, the release tree's rate on the release machine (865, 0.000 83 %) —, and on studio1's
31 workers 0.000 81 %: the placement stays as decided. **The reference executor's count, the
deterministic one, is the release machine's in every slow path**: the same 47 395 misses, 9 004
first uses, 5 016 first uses after a flush, 16 collisions, 30 167 hits and 846 refills of the third
set, 2 231 verdicts never cached, 115 refusals and 19 955 flushes; only its hits differ, 23 021
fewer reads of completed values and 8 910 fewer probes (0.03 % of 120.7 million accesses) — loops
whose trip count follows the clock somewhere in the suite, most likely the waits on a service's
completion, which run in real time; not located. The soak's other misses come to 0.44 % of its
probes (the release machine 0.43 %).

### Transaction tracking: rollback and conflict detection (ADR-019 D.9: `tx_costs`, `tm_costs`)

**Rollback coverage** (`tx_costs`' `rollback`, the command of "Ownership checks", Hold 1, 15:40,
0.5 % before, 1.0 % after): ns added per operation inside `Transaction atomic:`, less the empty
transaction's share, the two builds alternating round by round; the loops in ms outside / inside an
attempt beside them (3 000 attempts × 1 000 operations; 400 000 empty attempts); the release
machine's, the candidate's, in the last two columns.

| operation | studio1, the release tree: added | ms | main 32e8193: added | the release machine: added | ms |
|---|---:|---:|---:|---:|---:|
| an empty transaction, per attempt | 980.0 | 61 / 453 | 977.5 | 837.5 | 52 / 387 |
| an owned write, first in the attempt (undo-logged) | 11.0 | 1 111 / 1 147 | 13.7 | 13.5 | 941 / 984 |
| an owned write, repeated (the undo filter's hit) | 10.4 | 1 079 / 1 113 | 9.4 | 8.2 | 926 / 953 |
| an owned read | 12.7 | 948 / 989 | 8.4 | 10.8 | 822 / 857 |

An empty transaction costs **0.98 µs** (the release machine 0.84), an owned write's undo
entry and the in-attempt iteration together 8 to 14 ns as there; inside an attempt the loops run
3.2 to 4.3 % above their twins outside (2.9 to 4.6 %).

**Conflict detection at the image level** (`tx_costs`' `detection`, the same command, Hold 1,
15:41, 0.6 % before, 0.5 % after): ns added per operation inside `Transaction atomic:` (the loop's
own cost outside in parentheses), 2 000 attempts × 1 000 operations.

| operation | studio1: the release tree | main 32e8193 | the release machine |
|---|---:|---:|---:|
| a `SharedStorage` read, `s at: i` | 22.5 (241.5) | 20.5 (241.0) | 17.7 (204.0) |
| a `SharedStorage` write, its share of a commit of 1 000 | 22.5 (372.0) | 22.5 (373.0) | 15.2 (316.0) |
| a `var` class variable read in a class method | 17.0 (344.0) | 17.5 (346.5) | 15.7 (298.0) |
| a `var` class variable write, one location rewritten and committed | 9.0 (370.0) | 10.0 (371.5) | 10.2 (319.0) |
| a class-side `var` slot read, a stripe | 16.5 (350.5) | 15.0 (354.0) | 14.7 (303.0) |
| a class-side `var` slot write, rewritten and committed | 14.5 (437.5) | 10.0 (442.5) | 8.2 (372.5) |

The loops outside an attempt take 15 to 18 % longer than on the release machine, and the added
costs — differences of one-second loops, with their 2–3 ns of noise — read −1 to +7 ns beside the
release machine's, the two builds alike.

**Conflict detection on the real heap** (`tm_costs`, the release tree's bench binary, in-process;
Hold 1, 15:36, `ordinary` 0.6 % before and after, `transactional` 0.8 / 0.5 %): ns, the release
machine's (the candidate's section) in parentheses.

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an ordinary read (`plain_read`) | 18.74 (16.74) | 6.16 (5.46) | 6.55 (5.45) |
| an ordinary write (`plain_write`) | 25.48 (19.32) | 8.17 (7.38) | 8.48 (7.35) |
| an attempt's begin and read-only commit | 4.94 (4.36) | 4.46 (4.95) | 4.46 (4.27) |
| a read with its read-set entry (64 per attempt) | 23.22 (20.20) | 14.59 (13.14) | 14.62 (11.41) |
| a re-read of a recorded location | 23.02 (19.98) | 11.28 (9.83) | 11.33 (10.13) |
| a redo write (8 per attempt) | 13.84 (11.60) | 7.10 (6.10) | 8.47 (7.11) |
| a redo write (64 per attempt) | 14.60 (12.42) | 11.64 (10.02) | 14.11 (12.21) |
| a rewrite of a buffered location | 11.34 (9.33) | 5.04 (4.54) | 5.70 (5.08) |
| a commit of one written location | 20.64 (16.87) | 15.07 (12.71) | 13.05 (13.09) |
| the same without the tick | 17.96 (14.58) | 13.54 (11.20) | 11.05 (11.46) |
| a commit, per further written location | 15.58 (13.25) | 11.85 (9.79) | 11.19 (9.74) |
| a commit, per read location validated | 3.83 (3.33) | 3.71 (3.62) | 2.15 (2.05) |
| a read-version extension at a read set of 1 / 8 / 64 | 9.27 / 33.06 / 233.42 (7.46 / 30.77 / 203.22) | 8.56 / 31.94 / 230.25 (7.63 / 27.48 / 196.37) | 5.26 / 19.75 / 122.61 (5.02 / 18.85 / 114.88) |

The heap's accessors: 2.73 / 2.82 ns relaxed and 2.85 / 2.94 SeqCst (read / write), the loop alone
2.31 (2.35 / 2.43, 2.43 / 2.47 and 2.14). Most rows lie 10 to 20 % above the release machine's, none
more than 32 % and a few at or under it: a transactional read with its read-set entry costs 8.4 ns
more than the ordinary read over a binding (7.7 on the release machine), 8.1 over a stripe (6.0) and
4.5 over a cell (3.5). **Reads at 1, 4 and 16 threads** (`readers`, 0.6 / 0.4 %), ns per read per
thread, the release machine's in parentheses: 1 000 bindings' `VALUE` 4.14 / 5.46 / 25.19 and 7.20
with 16 readers of one location (3.49 / 4.19 / 17.33, 6.76); `var` bindings 6.92 / 9.10 / 33.85,
10.88 (5.66 / 6.77 / 24.31, 9.93); stripes 7.43 / 7.76 / 13.69, 11.21 (6.19 / 6.33 / 12.04, 11.17);
cells 19.47 / 20.35 / 34.55, 33.83 (16.52 / 16.79 / 29.74, 29.25) — on 16 threads the reads of
bindings cost 1.4 times the release machine's, where one thread pays 1.2 times. **The false-sharing
probe** (`false-sharing`, 1.2 / 0.6 %; `fixtures`, 0.6 / 0.8 %): neighbouring `var` bindings 6.1,
36.2, 36.9, 61.5 and 111.3 ns per write at 1, 2, 4, 8 and 15 writers (5.2, 30.9, 35.0, 82.8, 106.8),
on lines of their own 6.1 to 6.5; one class's neighbouring class-side slots 6.9 to 1 576.5 (5.8 to
1 533.1), separate objects 6.9 to 7.3; the kernel image's fixtures 6.2 → 38.5 ns for three writers
of `TransactionRegionZeroBindings` (5.6 → 45.9) and 7.2 → 128.8 for
`TransactionRegionZeroClassSide`'s slots (6.1 → 106.6): neighbours pay what they pay on the release
machine.

### Speculative bookkeeping (ADR-020 Q.1: `family_costs`, rerun)

`family_costs --runs 5`: `--only layers,members,reads,parks --parks-members 2000,10000` (Hold 2,
15:59: `layers` 0.5 / 0.6, `members` 0.8 / 0.7, `reads` 0.5 / 0.5, `parks` 0.5 / 0.6 %) and `--only
recovery,acceptor,witness,heap` (Hold 1, 15:47: `acceptor` 0.6 / 0.5, `witness` 0.5 / 0.5, `heap`
0.5 / 0.4 %), against the release machine (the candidate's section):

| measurement | studio1 | the release machine |
|---|---:|---:|
| an empty `atomicNested:` layer over the block, ns | 820 | 755 |
| a flattened `atomic:` inside the attempt over the block, ns | 560 | 515 |
| a layer's undo-logged write, its merge included / the attempt's own / a discarded layer's, ns per entry | 59.0 / 48.5 / 52.0 | 51.5 / 44.0 / 47.0 |
| a member's overhead, empty body, one worker: M4 / window 0 / window 16, µs | **0.47 / 0.88 / 0.90** | 0.38 / 0.80 / 0.81 |
| the same on the reference executor, µs | 0.75 / 1.96 / 1.68 | 0.64 / 1.78 / 1.56 |
| 2 000 000 reads over eight environment sizes: ordinary / outer attempt / own redo / D / P / base, ms | 485 / 501 / 469 / 482 / 482 / 524 | 436 / 443 / 415 / 427 / 428 / 465 |
| an establishment: empty / 16 reads / 256 reads, ns | 11.8 / 196.7 / 1 849.7 | 12.3 / 164.7 / 1 611.7 |
| an establishment: 16 / 256 redo entries, ns | 72.7 / 1 015.7 | 67.3 / 869.9 |
| an establishment: 16 / 256 undo entries, ns | 24.5 / 675.5 | 23.7 / 577.4 |
| an establishment: 16 / 256 verdict entries, ns | 24.8 / 280.2 | 20.9 / 257.6 |
| a candidate's 16 / 256 reads with their datums, ns | 370.4 / 3 504.3 | 336.5 / 3 070.5 |
| R_est's deduplication, 1 / 16 / 2 000 members per input, ns | 187.5 / 142.7 / 136.1 | 164.5 / 116.9 / 113.4 |
| the fold of 16 / 256 / 4 096 members, µs | 2.17 / 24.00 / 266.25 | 2.04 / 24.71 / 252.38 |
| a family extension, 0+0 / 64+0 / 0+64 / 512+512 / 4 096+4 096 retained reads, ns | 10.0 / 262.5 / 235.8 / 3 775.9 / 30 108.4 | 9.1 / 223.2 / 202.6 / 3 209.7 / 25 605.5 |
| the witness: a verdict entry recorded / dropped, ns | 5.09 / 4.76 | 5.48 / 4.45 |
| the witness: a datum recorded / dropped; D.2's item 3 / item 2 per entry, ns | 2.96 / 2.65; 0.58 / 3.20 | 3.32 / 2.24; 0.54 / 2.75 |
| a relabel after 1 000 / 10 000 / 100 000 members, in order / interleaved, ns | 39.7 / 33.9 / 30.4; 49.2 / 45.1 / 45.8 | 30.9 / 28.7 / 26.4; 39.8 / 35.4 / 36.2 |
| a discard of one chunk, ns | 26.1 | 23.6 |
| a member's first chunk, words used of / unused (G.5's bodies) | 26 of 32 / 6 | 26 of 32 / 6 |

**Candidates parked at a preceding position's grant** (`parks`): ms for the four operations,
alternating run by run, and per member the parks' cost and the two denials under window 0; the
release machine's in parentheses.

| members | workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | the parks, µs per member | the predecessor's denial (window 0), µs per member | the successor's denial (window 0), µs per member |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 000 | 1 | 47 | 83 | 71 | 70 | 18.5 (15.0) | 23.5 (20.0) | 35.5 (30.0) |
| | 15 | 63 | 89 | 89 | 71 | 22.0 (17.5) | 31.5 (26.5) | 44.5 (37.5) |
| 10 000 | 1 | 662 | 1 589 | 1 309 | 1 297 | 93.9 (79.2) | 66.2 (57.0) | 130.9 (111.1) |
| | 15 | 803 | 1 588 | 1 462 | 1 136 | 111.1 (89.9) | 80.3 (67.6) | 146.2 (121.4) |

On one worker a member costs **0.88–0.90 µs**, 10 % above the release machine's 0.80–0.81 — what one
core of studio1 costs any loop —, a layer 820 ns over the block; the read path's shape is the
release machine's, a read the view answers costing no more than an ordinary read and a member's base
read 19.5 ns more (14.5). The tm-level rows lie between 11 % under and 28 % over the release
machine's, most 10 to 20 % over (the witness's entries as fast, the relabels the dearest, rows P1.3
found moving with the bench binary's layout), `parks` 16 to 26 % over with the growth P1.2 located
(a park and a denial cost time proportional to the family's size, named for M8). A member's own
bookkeeping, then, is no dearer on studio1 than its core is slower: what bounds G.5's 10 µs bodies
inside a transaction on many workers ("The checks" below) is not in these rows.

### Conflict recovery (ADR-019 B.6, D.8; ADR-020 E: `tx_costs`, `commit_clock`, `family_costs`)

**An internal retry** (`tx_costs`' `retry`, in-process on the booted image, Hold 1, 15:43, 0.7 %
before, 0.5 % after), µs, the release machine's in parentheses: rollback 0.12 (0.12) with 1 undo
entry, 0.38 (0.38) with 101, 2.58 (2.42) with 1 001, 24.29 (23.08) with 10 001, 0.12 (0.12) whatever
was allocated (8 KiB to 1 MiB), 0.25 (0.25) with 1 000 cells read and written; re-entry 0.83–1.08
(0.79–0.92), 64 backoff yields. A retry costs 0.12 µs plus **2.4 ns per undo entry** replayed (2.3).

**D.8's workload** (`commit_clock`, the release tree's bench binary, Hold 1, 15:38, every section
quiet: 0.5 / 1.0, 0.4 / 0.5, 0.6 / 0.5 %), the release machine's in parentheses:

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| cells, disjoint | 1 | 2.66 (3.10) | 2.54 (3.06) | 0.96 | 0 / 0.141 |
| cells, disjoint | 8 | 12.01 | 18.63 | 1.55 | 0 / 0.064 |
| cells, disjoint | 15 | 10.83 (13.36) | 29.50 (33.33) | **2.72** (2.49) | 0 / 0.052 |
| cells, 1 024 | 15 | 6.39 (8.67) | 8.47 (10.87) | 1.33 | 0.367 / 0.519, **+41 %** (0.359 / 0.535, +49 %) |
| cells, 64 | 15 | 1.15 (1.44) | 1.32 (1.63) | 1.15 | 4.375 / 5.306 (4.391 / 5.425) |
| cells, one id per attempt, disjoint | 15 | 10.15 (12.72) | 12.63 (16.11) | 1.24 | 0 / 0.040 |
| cells, one id per attempt, 1 024 | 15 | 6.31 (8.50) | 7.82 (10.04) | 1.24 | 0.353 / 0.471 (0.324 / 0.470) |
| stripes, disjoint | 1 | 4.27 (4.90) | 4.09 (4.83) | 0.96 | 0 / 0.141 |
| stripes, disjoint | 15 | 10.54 (12.91) | 35.46 (40.08) | 3.36 (3.10) | 0.003 / 0.060 |
| stripes, 1 024 | 15 | 5.96 (7.67) | 7.69 (9.41) | 1.29 | 0.310 / 0.475 (0.306 / 0.486) |

**D.8's rule reads on studio1 as on the release machine: the tick stays.** No-tick more than doubles
the disjoint commits at 15 workers (×2.72), its first condition, but raises aborts plus extensions
by 41 % on the 1 024-location mix, where its second allows 20 %. Single-threaded commits run 13 to
14 % slower than on the release machine (one core); the clock-bound rate with the tick peaks at 8
workers, 12.0 M/s, and falls to 10.8 at 15 — every writing commit ticks the one clock, whose line
now travels between cores further apart —, 19 % under the release machine's 13.4. The wasted work
per commit (D.9): on 1 024 locations at 15 workers 1.69 reads and 0.79 writes of aborted attempts
with the tick (1.71, 0.81), on 64 locations 24.6 and 9.7 (24.8, 9.8).

**Closed children** (`family_costs --runs 5 --only recovery` and `--only conflict --workers
1,2,4,8,15,23,31`, Hold 1, 15:47 and 15:46, 0.4 / 0.5 and 0.6 / 0.5 %), the release machine's in
parentheses: under window 16 on the section's one worker members of 0 and 16 redo entries do not
re-execute, as there; 256 redo entries re-execute every member once, **101.1 µs a re-execution**
beyond window 0 (85.8). A doom costs the work it discards and nothing measurable beyond it: −4 to
10 ms (−5 to 7). Under full conflict — 50 000 bodies of 10 µs each incrementing one counter, the
inline loop 554–567 ms (484–497) — window 0 runs at 0.82 to 0.86× on 1 to 31 workers (0.81 to 0.85×
on 1 to 15) and window 16 at 0.83, 0.69, 0.55, 0.53, 0.50, 0.46 and 0.48× on 1, 2, 4, 8, 15, 23 and
31 workers (0.83, 0.69, 0.56, 0.50 and 0.48× on 1 to 15): the release machine's shape, every
candidate's datum of the counter contradicted, so that the window never beats serial readiness.

### Fallback progress

Not applicable: Level 0 is disabled in 0.1 (ADR-021 A.2), on studio1 as on the release machine.

### Result and failure publication (ADR-019 L.3–L.7: `tx_costs`' failures; children: `sched_costs`)

**A failure across a transaction's boundary** (`tx_costs`' `failures`, the command of "Ownership
checks", Hold 1, 15:42, 1.1 % before, 0.5 % after; the reserved failure with the release tree's
fault-injection build): µs per failure, 20 000 failures per loop, the two builds alternating round
by round; the release machine's candidate beside them.

| failure | studio1: outside / inside | added beyond the empty transaction | main 32e8193: added | the release machine: added |
|---|---:|---:|---:|---:|
| `Error signal: 'boundary'` (typed) | 1.85 / 19.95 | **17.12** | 17.37 | 14.11 |
| `ConformancePayloadFailure`, 0 elements | 3.20 / 22.35 | 18.17 | 18.12 | 14.71 |
| the same, 64 elements | 3.20 / 24.55 | 20.37 | 20.47 | 16.81 |
| the same, 1 024 elements | 3.20 / 38.65 | 34.47 | 34.32 | 29.06 |
| the reserved failure (L.7), against the same abort under a governor that never fires | 21.20 / 18.30 | −2.90 | — | −1.90 |

An exported failure costs **17.1 µs** at the boundary (the release machine 14.1, 21 % less), its
size 16 ns per element of a bounded sequence (14), and the reserved failure 2.9 µs less than a
normal export, whose description it does not allocate.

**An independent child's result or failure**, observed (`sched_costs --runs 5 --only publication`,
Hold 2, 16:08, 0.5 % before and after): 20 000 round trips on one parallel worker, each creating the
child, running it, settling it and observing it; medians of 5, the rows alternating; the release
machine's in parentheses.

| publication | µs per round trip | beyond the plain future's, µs |
|---|---:|---:|
| a SmallInteger through `value`, `([ i ] future) value` | 2.20 (1.80) | — |
| the same through `awaitOutcome` (an `Outcome` as data) | 2.20 (1.85) | 0.00 (0.05) |
| a value validated for repeated sharing, `([ i -> 2 ] future) value` | 3.40 (2.85) | 1.20 (1.05) |
| a transfer result and its claim (`TransferResult build:`, the unit escrowed, `claim`) | 17.55 (13.95) | 15.35 (12.15) |
| a failed future's typed reconstruction (`Error signal:`, handled around `value`) | 10.25 (8.30) | **8.05** (6.50) |
| the same failure as data (`awaitOutcome`) | 8.40 (6.85) | 6.20 (5.05) |
| `ConformancePayloadFailure` with a bounded sequence of 64 elements, typed | 14.60 (12.15) | 12.40 (10.35) |

Every round trip 19 to 26 % above the release machine's, the shape unchanged.

### Garbage collection (§29.1, D31: `gc_costs`)

`gc_costs --runs 5 --only heap,roots,rate,serial,burst --workers 1,2,4,8,15,23,31` (Hold 3, 16:27:
`heap` 0.7 % before, 0.8 % after; `roots` 0.9 / 0.8; `rate` 1.0 / 0.6; `serial` 0.5 / 2.0; `burst`
2.3 / 3.0 %) and `gc_costs --runs 1 --only soak` (Hold 3, 16:31, 0.6 / 0.6 %), the release tree's
binary and image; the release machine's in parentheses — the release tree's for `heap`, `roots` and
`soak` (P1.4), the candidate's for the others.

**Pauses over live heaps** (`heap`: a graph of 144-byte objects held by the invoker, one collection
forced to settle it, then R forced and timed; medians of 5, the worker counts alternating):

| graph | objects | 1 worker, ms | 4 workers, ms | 15 workers, ms | live after, MB | ms per MB live | roots visited, 1 / 4 / 15 workers |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 MB | 73 000 | 7.30 (6.60) | 7.55 (6.75) | 7.70 (6.85) | 21.5 | 0.34–0.36 (0.31–0.32) | 2 344 / 2 446 / 2 820 |
| 100 MB | 729 000 | 42.3 (38.4) | 44.8 (38.9) | 45.5 (39.3) | 117.0 | 0.36–0.39 (0.33–0.34) | |
| 1 GB | 7 282 000 | 403.8 (351.8) | 437.0 (361.0) | 438.6 (363.4) | 1 067.5 | 0.38–0.41 (0.33–0.34) | |

The runtime's pause per collection equals the doit's wall time within 0.1 ms: **0.34 to 0.41 ms of
pause per MB live**, the single collector's copy 10 to 15 % slower than the release machine's on one
worker, and 9 % more from 1 to 15 workers on the largest graph where the release machine adds 3 %;
the live heaps and the roots visited are the release machine's.

**Pauses against the root set** (`roots`, in-process on the booted image under the reference
executor, each kind grown to a burst's peak and released; pauses the mean of 5 forced collections):

| kind (records at the peak) | pause at the base / the peak / after the release, ms | roots added at the peak | ms per 10⁴ roots | the traces after the release beyond the base, µs | its share of the pause after the release |
|---|---:|---:|---:|---:|---:|
| children, futures parked on a gate (10 000) | 3.40 / 5.52 / 3.64 (3.41 / 5.24 / 3.52) | 210 021 | 0.10 (0.09) | 0.4 (0.2) | 0.011 % |
| endpoints, pending `TransferReceiver`s (10 000) | 3.38 / 3.67 / 3.39 (3.28 / 3.57 / 3.28) | 30 023 | 0.10 (0.10) | 0.3 (0.3) | 0.009 % |
| leases and grants, forks under a read-only borrow (10 000) | 3.40 / 6.21 / 3.40 (3.31 / 5.80 / 3.24) | 220 074 | 0.13 (0.11) | 0.5 (0.5) | 0.015 % |
| actors, idle, then closed (4 000) | 3.41 / 3.65 / 3.41 (3.28 / 3.47 / 3.32) | 24 064 | 0.10 (0.08) | 1.7 (1.6) | **0.050 %** |
| regions, explicit `OwnedRegion`s (10 000) | 3.26 / 3.86 / 3.32 (3.31 / 3.87 / 3.26) | 10 023 | 0.59 (0.56) | 0.7 (0.7) | 0.021 % |

The root set costs studio1's pauses what it costs the release machine's: 10 000 live obligations 0.2
to 2.8 ms of pause, **the roots that follow a peak** at most 1.7 µs after the release (the actor
table's walk to its high-water mark), 0.05 % of a pause, a hundred times under E.4 (g)'s 5 %; the
base pause, a collection of the booted image's own heap, 3.26 to 3.41 ms (3.28 to 3.41).

**Collections against the allocation rate** (`rate`: G.5's 10 µs bodies, K = 100 000, each
allocating 16 Arrays of 16 slots, 220 MB per operation; medians of 3):

| bodies | workers | elapsed, ms | collections | per second | allocated, MB/s | collections per MB | the pauses' share |
|---|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks | 1 | 1 632 (1 449) | 8 (8) | 4.9 | 135 | 0.036 | 1.9 % (2.0 %) |
| | 4 | 478 (406) | 8 (8) | 16.7 | 460 | 0.036 | 7.0 % (7.4 %) |
| | 8 | 276 (222) | 5 (5) | 18.1 | 796 | 0.023 | 7.6 % (8.7 %) |
| | 15 | 160 (144) | 4 (4) | 25.0 | 1 373 | 0.018 | **10.7 %** (10.7 %) |
| | 23 | 114 | 3 | 26.3 | 1 927 | 0.014 | 11.3 % |
| | 31 | 110 | 3 | 27.3 | 1 998 | 0.014 | 11.9 % |
| allocating futures | 1 | 1 920 (1 721) | 9 (9) | 4.7 | 114 | 0.041 | 1.7 % (1.8 %) |
| | 4 | 629 (515) | 9 (9) | 14.3 | 349 | 0.041 | 5.6 % (6.1 %) |
| | 15 | 634 (504) | 9 (9) | 14.2 | 347 | 0.041 | 5.7 % (6.3 %) |
| | 31 | 632 | 9 | 14.2 | 348 | 0.041 | 5.8 % |

Allocating callbacks run 10.2 times as fast on 15 workers as on one (the release machine 10.1), 14.8
times on 31, where they allocate 2.0 GB/s, one collection per 73 MB; a collection stops every
worker, so its share grows with the speed-up, to 11.9 % of the operation on 31 workers.

**The pauses' share of G.5's run** (`serial`: G.5's program verbatim, compute-only callbacks;
medians of 3, the rows alternating; the release machine's serial fraction in parentheses):

| body | workers | inline, ms | elapsed, ms | speed-up | collections | pauses, ms | serial fraction of the operation |
|---|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 1 | 1 119 | 1 180 | 0.95× | 1 | 4.68 | 0.40 % (0.43 %) |
| 10 µs | 4 | 1 096 | 326 | 3.36× | 1 | 5.22 | 1.60 % (1.60 %) |
| 10 µs | 15 | 1 108 | 102 | 10.86× | 1 | 4.95 | **4.85 %** (4.77 %) |
| 1 µs | 15 | 292 | 64 | 4.56× | 1 | 5.64 | 8.81 % (9.41 %) |
| 100 µs | 15 | 1 084 | 84 | 12.90× | 0 | 0 | 0 |

G.5's operation collects once, a pause of 4.7 to 5.6 ms over a live heap of 12.5 MB (the release
machine 4.4 to 4.9): 4.85 % of the 10 µs operation on 15 workers.

**The collection after a burst of G.5's members** (`burst`; E.4 g's row, the release machine's in
parentheses): inside one transaction on 15 workers the first collection after the operation pauses
3.93 ms and the next 3.82, a residue of 0.11 ms (0.04), 2.7 % of the first pause; outside a
transaction 0.09 (−0.01); on one worker 0.16 and 0.01 ms (0.08, 0.10) — the members' 100 000 first
chunks leave a tenth of a millisecond at most.

**The pauses' share of the stage-6 soak's selection** (`gc_costs --runs 1 --only soak`, Hold 3,
16:31, 0.6 % before and after): the 40 filters of `scripts/stage6-gate.sh`, 111 test classes, one
`manytalk run --workers 15` per class, every selected test once as a `Task`, `RuntimeDiagnostics
collections` read around each class's tests: 925 tests (87 not succeeding here: skips and the plain
build's injection tests) in 6.80 s of tests, 191 collections, 682.5 ms of pauses, 3.57 ms each —
**10.0 % of the tests' time** (the release tree on the release machine: 5.89 s, 192 collections of
3.29 ms, 10.7 %).

### The checks on 15 workers and at studio1's own sizes (E.3; J.1 step 5)

ADR-018 G.5's program — K bodies of L iterations, `parallelCollect:` callbacks, the inline loop and
the operation timed in one process —, the window 16 the default inside a transaction, as the release
machine's sections measured it. Three programs on studio1: the release gate's own step 5
(`baseline_check.py --with-benches`: `family_costs --runs 3 --only scaling` under studio1's lock,
15:01–15:06, the section 0.6 % before and 0.5 % after); `family_costs --runs 3 --only scaling
--workers 1,2,4,8,15,23,31` (Hold 1, 15:28, 0.5 / 0.6 %); and that section's doit through `manytalk
run --workers W`, medians of 5 — on 15 workers the release tree, main 32e8193 and b2dc524
alternating run by run, one warm-up each, as the candidate's section ran them (Hold 1, 15:27: 0.6 /
0.5, 0.5 / 0.5 and 0.5 / 1.1 %; again in Hold 4, 17:02, 0.8 / 0.6, 0.6 / 0.6 and 0.5 / 0.6 %), on 23
and 31 workers the release tree alone (Hold 1, 15:35 and 15:36, every reading under 1 %). The
release machine's columns: the release tree's section (P1.4) and the gate's rerun there the same
afternoon (the integrator's run, a run the bench marked).

| check | criterion | studio1: the gate's rerun, `scaling` | `scaling`, Hold 1 | medians of 5, Hold 1: the release tree / main 32e8193 / b2dc524 | medians of 5, Hold 4: the release tree / main 32e8193 / b2dc524 | the release machine: the section's `measured` | the gate's rerun there |
|---|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | at least 8× | **11.10×** (1 132 / 102 ms) | 11.18× | 10.83× / 11.18× / 11.43× | 10.53× / 10.75× / 10.88× | 10.26× | 9.68× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | at least 7× | **11.35×** (1 112 / 98 ms) | 11.58× | 11.64× / 11.16× / 11.04× | 11.17× / 10.91× / 10.38× | 8.81× | 8.64× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target) | at least 5× | **4.50×** (1 138 / 253 ms) | 4.32× | 4.78× / 4.57× / 5.03× | 4.27× / 4.60× / 5.16× | 5.72× | 5.41× |

**On studio1 the two ratified checks hold with wider margins than on the release machine, and D38's
check fails**: G.5's 10 µs bodies inside one transaction read 4.27 to 4.78× on 15 workers (run by
run 4.16 to 5.04× in the two sessions), under the 5× the release gate asks, b2dc524 — D38's own
runtime, 6.22 to 6.30× on the release machine — at 5.03× and 5.16× beside them; the ratified rows
read 10.49 to 11.18× and 10.95 to 11.64× in every program and session, against 8× and 7×. Over three
sizes of the process's environment (E.2; Hold 4, 16:59–17:02, `MT_PAD` of 0, 1 280 and 2 560 bytes,
the release tree and b2dc524 alternating run by run, medians of 5 per size; the commands' readings
0.7 / 0.9, 1.3 / 0.5 and 0.8 / 0.8 %) the row reads 4.54× on the release tree (4.18 to 4.56× by
size) and 4.87× on b2dc524 (4.80 to 4.88×), the ratified rows 10.49× and 10.95× on the release tree
(10.85× and 10.39× on b2dc524): the row is under its check at every size, so no stack placement
explains it. On studio1's own sizes:

| row | 15 workers: `scaling` / medians of 5 | 23 workers | 31 workers |
|---|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction | 11.18× / 10.83× | 15.92× / 16.06× | 17.05× / 17.17× |
| G.5's 100 µs bodies inside one transaction, window 16 | 11.58× / 11.64× | 11.50× / 11.51× | 11.46× / 11.37× |
| G.5's 10 µs bodies inside one transaction, window 16 | 4.32× / 4.78× | 4.49× / 4.54× | 4.55× / 4.17× |
| G.5's 1 µs bodies inside one transaction, window 16 (`scaling`) | 0.66× | 0.62× | 0.58× |

**Why D38's row is lower on studio1**, as far as the numbers tell. Its operation — 100 000 members
of about 10 µs inside one transaction under the window 16 — takes 248 to 271 ms on studio1 from
8 workers to 31 (`scaling`: 271, 261, 248 and 248 ms on 8, 15, 23 and 31), where the release
machine's still falls from 221 ms on 8 workers to 172 on 15 (P1.4's quiet `scaling` run): on studio1
the operation reaches its bound by 8 workers, about 2.5 µs a member, which more workers do not
shorten. That bound is serial — a family establishes its members in their logical order, A11.4's
bound left to M8, "the operation's supply of drivers and the members' wait for their turn" —, and
its step is not dearer by a member's own work: on one worker a member costs 0.88–0.90 µs on studio1
against 0.80–0.81 (`members`), and the tm-level establishment, the fold and the witness run within
about 20 % of the release machine's ("Speculative bookkeeping"), about what one of the M3 Ultra's
cores costs every loop. What is dearer on studio1 is what passes between cores: the commit clock's
one line, ticked by every writing commit, carries 10.8 million commits a second at 15 workers
against 13.4, falling from 12.0 at 8 workers; reads of shared bindings on 16 threads cost 1.4 times
the release machine's where one thread pays 1.2 times; and studio1's 24 performance cores sit in
four clusters on two dies joined by UltraFusion, where the release machine's 12 sit in two clusters
on one. A member's turn in the chain is a hand-off between the workers that ran its neighbours, and
that hand-off is what the M3 Ultra lengthens; macOS gives no way to pin the workers to one die, so
the attribution is not taken further. To 100 µs bodies the chain's 2.5 µs a member is no bound:
inside a transaction they reach 11.6× on 15 workers (8.8× on the release machine, three of whose
fifteen workers run on efficiency cores) and level off at 96 ms from 15 workers on, where under the
default window, 16 candidates past the frontier, at most 17 members run at once whatever the workers
(ADR-020 J.2). D38 set the check at the value measured on the release machine less the margin the
ratified checks keep (E.3); on the M3 Ultra the same binary reads the row under it.

### The tag budget's horizon on studio1 (E.4 h)

**Structured operations and futures** (`sched_costs --runs 5 --only horizon`, Hold 3, 16:35, 0.7 %
before, 0.6 % after; the budget read around the operation; medians of 5, the workloads alternating
run by run; on 23 and 31 workers the allocating rows of `subdivisions`, the same program, Hold 2;
the release tree's on the release machine in parentheses):

| workload | workers | operation, ms | tags issued | tags per second | horizon, hours |
|---|---:|---:|---:|---:|---:|
| G.5's program, 10 µs bodies, compute-only callbacks (K = 100 000) | 1 | 1 162 (1 012) | 0 | 0 | — |
| | 15 | 104 (100) | 0 | 0 | — |
| the same, each callback allocating one small object (E.4 f) | 1 | 1 273 (1 111) | 100 000 | 78 555 (90 009) | 15.2 (13.3) |
| | 15 | 125 (112) | 100 000 | 800 000 (892 857) | **1.5** (1.3) |
| | 23 (`subdivisions`) | 91 | 100 000 | 1 098 901 | **1.1** |
| | 31 (`subdivisions`) | 95 | 100 000 | 1 052 632 | **1.1** |
| ADR-011's futures demo, 10 µs bodies (100 000 futures in batches of 10 000) | 1 | 1 495 (1 278) | 0 | 0 | — |
| | 15 | 561 (455) | 0 | 0 | — |

On studio1 a lineage of allocating callbacks lasts **1.5 hours** on 15 workers (the release machine
1.3: one core is slower, the operation 125 ms against 112), 15.2 on one, and **about 1.1 hours** on
its own sizes, where the operation takes 91 and 95 ms, 1.1 million tags a second. The stage-6 soak's
selection, composed as the release machine's sections composed it, issues **8 432 tags per pass**,
the release tree's count on the release machine, `TaskSchedulingTest`'s second pass again ending at
`run`'s step budget, its 9 tests not counted. Its own wall time over 100 seeds (`manytalk test
--parallel --seeds 1..100` with the gate's filters, Hold 3, 16:41 and 16:45, the readings 0.8 / 1.0
and 0.7 / 1.1 %; 931 tests, 887 passing and 44 skipped, each time) is **2.38 s a seed on 31
workers** and 2.36 on 15 (the release machine 1.95): the soak runs each test's seeds one after
another, so one core's speed sets it and the workers do not. Its tags last **337 hours** on studio1,
fourteen days of soaking (276 on the release machine); the gate's 1 000 seeds took 3.83 s a seed
there and spent 8.4 million tags, 0.2 % of the budget. A browser session is pass 1's.

### What differs on studio1, and why where it can be told

1. **One core**: every single-threaded loop runs 10 to 21 % slower than on the release machine — the
   interpreter's loops 12 to 18 %, C.1's dispatch-bound loop 21 %, the TM's accesses mostly 10 to
   20 %, the round trips, establishments and publications 5 to 28 % —: the M3 Ultra's performance
   cores against the M4 Max's. The shapes are the release machine's: every ratio within a category
   — a transactional read over an ordinary one, a member over an M4 invocation, the plan over the
   child — as there.
2. **More cores**: what is parallel scales further — G.5's operation outside a transaction 11.2× on
   15 workers, fifteen performance cores (10.3× on the release machine), 15.9× on 23 and 17.1× on
   31; 1 ms futures 21.9× on 31; 100 µs bodies inside one transaction 11.6× on 15 (8.8×).
3. **What crosses cores is dearer**: the commit clock's contended tick at 15 workers 19 % slower,
   reads of shared bindings on 16 threads 1.4 times the release machine's, and the closed
   children's serial establishment at about 2.5 µs a member from 8 workers on, so that **D38's row
   reads 4.2 to 4.8× from 15 to 31 workers, under its 5×**: the release gate fails its step 5 on
   studio1 by this row alone. E.4 (f)'s batch keeps allocating callbacks at 91 % of compute-only
   callbacks' speed-up on 15 workers (95–99 % on the release machine), still over its 90 %, and at
   86 % on 23 and 74 % on 31 workers; without the batch (main 32e8193) they reach 55 % on 15 and
   25 % on 31 (70 % on the release machine).
4. **What does not differ**: the binary's code and the image, byte for byte; the reference
   executor's barrier counts in every slow path; the collisions' rate (at most 0.000 83 % of the
   probes); the soak's tags per pass (8 432); E.4's decisions as their rules read them — D.8's tick
   stays, the barrier's placement stays, the ASCII kind holds (−6.0 %), F.4 adopts nothing (0.71×)
   —; the collector's share of the soak's tests (10.0 %), of G.5's run (4.85 %) and of the
   allocating callbacks on 15 workers (10.7 %).

## The workers' idle wait on macOS: an A/B experiment (slice WS-A11.6)

ADR-011 A.2's idle wait, slice WS-A11.6 (M7's round 3): an A/B experiment the owner approved on
2026-10-28, to tell why D38's row — G.5's 10 µs bodies inside one transaction under the window 16 —
reads 4.27 to 4.78× on 15 workers on studio1's M3 Ultra (the section above), under its 5×, where the
release machine reads 5.72×, and whether a change of the parallel workers' idle wait brings it over.
The owner had watched studio1 with btop (a 2 s rate) and rarely seen more than five cores above 20
%, and suspected macOS of putting several mostly idle workers — polling, waiting, parking — on one
core or on efficiency cores; his proposal was a micro variation of the waits and parks, derived from
random numbers drawn at start-up, one per possible worker, to disrupt virtual deadlocks and
scheduling artefacts. **It is not the baseline and adopts nothing**: this heading does not name the
baseline, so `tools/baseline_check.py` keeps reading P1.4's section, and the switches exist only on
the slice's branch (commit `09d483f` over main `100b034`, kept as the local branch
`a11.6-idle-switches`), not in the release; whether any of it is adopted is the owner's decision.

**The switches** (`crates/mt-sched/src/idle_switches.rs` on the branch): environment variables
read once when a parallel scheduler is made, every one off by default — with none set the idle
wait is the release's: at most 4 workers of a pool polling at once, 512 rounds each with a
`yield_now` every 64, then a park of the executor's 2 ms, and a worker whose park ended unclaimed
and without work *dozing*, parking at once next time —, so that one binary runs every arm:

- `MT_SCHED_JITTER=<amplitude>`, the owner's arm: one 64-bit number per possible worker, drawn at
  start-up from `MT_SCHED_JITTER_SEED` (the harness gave every run its own), varies that worker's
  park timeout by its high half and its spin count by its low half, each uniformly by up to the
  amplitude around the release's value — at 0.5 a worker parks 1 to 3 ms and polls 256 to 768
  rounds —, and with the spin count the poll's yield interval, so that a worker's whole rhythm
  differs from its neighbours'; the host's worker is one of the possible workers;
- `MT_SCHED_SPIN=<spinners>,<spins>,<doze 0|1>`, hot workers: more pollers (a number at least the
  pool's lets every worker poll), longer polls, dozing off;
- `MT_SCHED_QOS=interactive`: every worker thread, the host's included, asks for
  `QOS_CLASS_USER_INTERACTIVE` (`pthread_set_qos_class_self_np`) as it enters the executor loop;
- `MT_SCHED_STATS=1`, the instrumentation, printed to standard error when the session's workers
  stop: per worker its idle waits, polls and parks and how each park ended — claimed by a push,
  unclaimed after its timeout, or early —, each push wake's latency (the pusher's time stamp at
  its unpark against the worker's at its return from the park, a histogram with a bin from 1.8 to
  2.5 ms around the timeout), the wakes its own pushes paid, its QoS class, and the CPU each of its
  quanta started on (`pthread_cpu_number_np`) with that CPU's kind, cluster and die.

**How the CPUs are named.** `sysctl hw.perflevel0` and `hw.perflevel1` count the performance and
efficiency cores (studio1 24 and 8, this machine 12 and 4); the device tree
(`ioreg -p IODeviceTree -n cpus`) gives each CPU's `logical-cpu-id` with its `cluster-type`,
`logical-cluster-id` and `die-id`, and `pthread_cpu_number_np` answers the `logical-cpu-id`: on this
machine three of four spinning threads at `QOS_CLASS_BACKGROUND`, which macOS keeps to the
efficiency cores, sampled CPUs 0 to 3 only, the device tree's efficiency cluster (the fourth stayed
on the performance cores it had started on). **studio1**: die 0 holds CPUs 0–3 (efficiency,
cluster 0), 4–9 and 10–15 (performance, clusters 1 and 2), die 1 holds 16–19 (efficiency, cluster
3), 20–25 and 26–31 (performance, clusters 4 and 5). **This machine** (one die): 0–3 efficiency
(cluster 0), 4–9 and 10–15 performance (clusters 1 and 2). The stats print the map they read.

**The program** (P1.3's checks, the doit of `family_costs`' `scaling` section): ADR-018 G.5's 10 µs
bodies, K = 100 000 and L = 50, the inline loop and the operation timed in one process through
`manytalk run --workers W` — D38's row inside one transaction under `--speculation-window 16`,
and as the control the same bodies outside a transaction, the first ratified row; the speed-up
is the inline loop over the operation. The stats ran the operation alone, three times in one
process inside `(1 to: 3) collect:`, so that their counts describe the operation and not the inline
loop, during which the host computes and every other worker idles; that shape turned out to run
the release machine's operation slower than the check's doit does (the last part of this section).

**The arms**, all one binary but `rel`:

| arm | switches | what it asks |
|---|---|---|
| A | none | the branch's binary with every switch off: the release's idle wait |
| rel | — | main 100b034's binary, the release code byte for byte: what the switches cost while off |
| S | `MT_SCHED_STATS=1` | the instrumentation alone: what it costs |
| B1, B2 | `MT_SCHED_JITTER=0.1`, `0.5`, a seed per run | the owner's arm: each worker's park timeout and spin count varied by up to 10 and 50 % |
| C1 | `MT_SCHED_SPIN=64,4096,0` | hot workers: every worker may poll, 4 096 rounds, no dozing |
| C2 | `MT_SCHED_SPIN=64,32768,0` | hotter: 32 768 rounds a poll |
| D | `MT_SCHED_QOS=interactive` | every worker thread asks for `QOS_CLASS_USER_INTERACTIVE` |
| E | B2's and D's together | the combination of the two arms that read best in session 1 |

**The method.** One binary for every arm — the branch's release build of `09d483f`, a `git archive`
built in a target directory of its own on each machine — and beside it main 100b034's the same way
(`rel`: on this machine `d859a574…`, P1.4's release binary, on studio1 `37a51903…`, P1.5's), both
over the release image (`2368d4f9…`); the experiment's binaries of the two machines differ in 48
bytes, the Mach-O `LC_UUID` and the signature's page hash. The arms alternated run by run after a
warm-up run of each, medians of 5; every run was bracketed by CPU readings (total CPU, user + sys,
of the second sample of `top -l 2 -n 0 -s 2`; the reading after a run is the next one's before
it), and a run at 5 % or more was marked and repeated after a quiet reading. Every arm's
environment was padded to one size (`MT_PAD`), so that the arms differ in their switches' values,
not in where the stack lies (E.2). Two sessions: session 1 every arm, session 2 the candidates and
E, the jitter seeded anew. Each machine's own measuring lock, taken first and held for a quiet
reading — at most 25 minutes' wait, 60 minutes a hold, ten minutes between holds —, the two
machines measuring at the same time. **studio1** (macOS 27.0), commands from an ssh session under
`nohup`, every thread there at the default QoS class (`0x15`, the host's included): six holds
(18:42–19:04 session 1 and its stats, 19:13–19:27 session 2, 19:37 and 19:47–19:50 the probe, the
scaling and the CPU time, 20:47–20:49 and 20:59–21:01 the shapes), every reading 0.3 to 4.8 % but
two marked runs, repeated. **This machine** (macOS 27.2), commands from the slice's shell, the
host's thread at `0x21` (`QOS_CLASS_USER_INTERACTIVE`) and the pool's at `0x15`: the first hold met
the owner's video call (Teams at half a core with the camera's codecs, 10 to 24 % in all) and found
no quiet reading in 25 minutes; the second ran session 1's D38 row between bursts (19:19–19:31)
until macOS's media analysis (`mediaanalysisd`, three cores, for over an hour) stopped it in the
control row; the third found no quiet reading; the fourth (20:27–20:44) ran the probe, the CPU time,
the stats, the control row of session 1 in full, the scaling and session 2; the fifth and sixth
(20:54–20:56, 21:06–21:08) the shapes. Of this machine's runs 37 were marked and repeated, of
studio1's 2; every row below comes from runs read at 0.3 to 4.9 %.

### D38's row and the control under every arm

**D38's row** — G.5's 10 µs bodies inside one transaction, window 16 —, the speed-up and in
parentheses the operation's milliseconds, medians of 5 per arm and session (`—`: the arm did not
run in that session):

| arm | studio1, 15 workers: session 1 / 2 | 23 workers | 31 workers | this machine, 15 workers |
|---|---|---|---|---|
| A | 4.25× (253) / 4.55× (240) | 4.26× (254) / 4.27× (253) | 4.27× (253) / 4.33× (252) | 5.49× (176) / 5.52× (174) |
| rel | 4.51× (236) / 4.45× (240) | 4.33× (245) / 4.18× (254) | 4.08× (263) / 4.11× (262) | 5.51× (176) / 5.47× (175) |
| S | 4.88× (224) / 4.64× (233) | 4.23× (255) / — | 4.34× (250) / — | 5.51× (176) / 5.53× (175) |
| B1 | 4.56× (242) / — | 4.48× (250) / — | 4.36× (259) / — | 5.70× (175) / — |
| B2 | 4.89× (228) / 4.63× (241) | 4.44× (254) / 4.24× (265) | 4.52× (256) / 4.56× (257) | 5.66× (176) / 5.65× (175) |
| C1 | 4.16× (260) / — | 4.07× (268) / — | 3.74× (293) / — | 4.77× (202) / — |
| C2 | 3.97× (276) / — | 3.97× (282) / — | 2.98× (400) / — | 3.85× (252) / — |
| D | 4.69× (232) / 4.77× (226) | 4.27× (252) / 4.35× (248) | 4.19× (258) / 4.23× (256) | 5.51× (176) / 5.48× (175) |
| E | — / 4.69× (239) | — / 4.51× (249) | — / 4.50× (262) | — / 5.63× (175) |

**The control** — the same bodies outside a transaction, the first ratified row:

| arm | studio1, 15 workers: session 1 / 2 | 23 workers | 31 workers | this machine, 15 workers |
|---|---|---|---|---|
| A | 10.32× (104) / 10.45× (103) | 14.96× (72) / 15.24× (71) | 16.66× (65) / 16.91× (64) | 10.11× (95) / 10.08× (95) |
| rel | 10.42× (102) / 10.13× (105) | 15.04× (71) / 15.00× (71) | 16.77× (64) / 16.75× (64) | 9.94× (97) / 9.78× (97) |
| S | 10.53× (103) / 10.44× (103) | 15.20× (71) / — | 17.17× (63) / — | 9.82× (98) / 9.95× (96) |
| B1 | 10.74× (103) / — | 15.26× (74) / — | 17.37× (65) / — | 10.14× (97) / — |
| B2 | 10.73× (104) / 10.82× (103) | 15.27× (74) / 15.62× (73) | 17.55× (65) / 18.38× (64) | 9.94× (99) / 10.12× (97) |
| C1 | 10.68× (102) / — | 14.85× (73) / — | 17.12× (64) / — | 10.06× (95) / — |
| C2 | 10.73× (103) / — | 15.73× (71) / — | 18.42× (64) / — | 10.27× (94) / — |
| D | 10.36× (104) / 10.45× (103) | 15.00× (72) / 15.23× (71) | 16.92× (64) / 16.98× (64) | 10.04× (96) / 9.85× (97) |
| E | — / 10.84× (103) | — / 15.92× (72) | — / 18.03× (65) | — / 10.31× (95) |

**No arm is a candidate for 0.1**: none brings studio1's D38 row to 5× on 15 workers in either
session — the best are B2 at 4.89× and 4.63× (228 and 241 ms), S, the stats alone, at 4.88× and
4.64×, and D at 4.69× and 4.77× (232 and 226 ms) —, and on studio1's own sizes every arm reads 4.1
to 4.6× but the polling ones. Read by the operation's milliseconds, every arm that does not poll
lies within the spread of the release binary's own runs, which read 236 and 240 ms on 15 workers
where A, the same code, read 253 and 240 (run by run every such arm spans about 215 to 270 ms); on
this machine every such arm reads 174 to 176 ms in both sessions: the switches neither shorten nor
lengthen the operation. **The polling arms cost**: C1 2.8 to 15.8 % and C2 9.1 to 58 % more than A
on studio1 (C2 400 ms on 31 workers), and on this machine C1 +15 % and C2 +43 % (202 and 252 ms
against 176). **The jitter's ratio is inflated**: B1, B2 and E run the inline loop 2.2 to 8.1 %
slower than A in the same session, the more so the more workers idle — 2.2 to 3.7 % on 15 workers,
3.4 to 4.3 % on 23, 4.5 to 8.1 % on 31, 2.6 to 3.1 % on this machine —, while A's inline loop stays
at 1 075 to 1 091 ms from 15 workers to 31; the control shows it plainly, B2 at 18.38× on 31
workers against A's 16.91× over the same 64 ms operation. Which part of a jittered idle worker's
wakeups slows the host's loop is not established: their deadlines no longer coincide, so what the
kernel serves together for A it serves apart for B. The inline loop in ms, D38's row:

| arm | studio1, 15 workers: session 1 / 2 | 23 workers | 31 workers | this machine, 15 workers |
|---|---|---|---|---|
| A | 1 075 / 1 091 | 1 082 / 1 080 | 1 080 / 1 091 | 967 / 961 |
| rel | 1 064 / 1 069 | 1 062 / 1 061 | 1 074 / 1 077 | 969 / 958 |
| S | 1 093 / 1 082 | 1 078 / — | 1 084 / — | 969 / 967 |
| B1 | 1 104 / — | 1 119 / — | 1 129 / — | 997 / — |
| B2 | 1 115 / 1 115 | 1 129 / 1 123 | 1 157 / 1 172 | 996 / 989 |
| C1 | 1 081 / — | 1 090 / — | 1 095 / — | 963 / — |
| C2 | 1 097 / — | 1 119 / — | 1 194 / — | 969 / — |
| D | 1 087 / 1 078 | 1 076 / 1 078 | 1 080 / 1 083 | 970 / 959 |
| E | — / 1 120 | — / 1 123 | — / 1 179 | — / 986 |

### What the stats tell

`MT_SCHED_STATS` over the operation alone (three in a process), medians over the group's stats
runs, both sessions; the cores are the workers' time neither parked nor polling, the time parked
and the time polling, in cores; a timed-out park is the median of the workers' mean durations of
the parks that timed out:

| machine, workers, row, arm (runs) | cores busy / parked / polling | parks a second; timed out; a timed-out park | push wakes: mean µs; under 20 µs; at 1.8 ms or later | quanta on efficiency cores | the main die's share; clusters at 10 % or more |
|---|---|---|---|---:|---|
| studio1, 15, D38's row, A (5) | 11.5 / 3.5 / 0.02 | 1 799; 58 %; 2.92 ms | 13.0; 89 %; 0 of 2 780 | 0.0 % | 98 %; 2 |
| studio1, 15, D38's row, B2 (5) | 11.5 / 3.5 / 0.01 | 2 034; 59 %; 2.50 ms | 10.7; 93 %; 0 of 2 677 | 0.0 % | 98 %; 2 |
| studio1, 15, D38's row, C1 (2) | 11.1 / 3.6 / 0.28 | 1 587; 56 %; 2.97 ms | 8.4; 99 %; 0 of 1 101 | 0.0 % | 78 %; 3 |
| studio1, 15, D38's row, C2 (2) | 11.2 / 0.4 / 3.40 | 163; 69 %; 3.01 ms | 12.9; 90 %; 0 of 88 | 0.0 % | 88 %; 3 |
| studio1, 15, D38's row, D (5) | 11.3 / 3.6 / 0.01 | 1 711; 58 %; 2.94 ms | 12.1; 90 %; 0 of 2 576 | 0.0 % | 98 %; 2 |
| studio1, 15, D38's row, E (3) | 11.5 / 3.5 / 0.01 | 2 108; 64 %; 2.35 ms | 11.0; 91 %; 0 of 1 472 | 0.0 % | 97 %; 2 |
| studio1, 15, control, A (5) | 14.7 / 0.3 / 0.00 | 365; 1 %; 2.73 ms | 11.2; 84 %; 0 of 291 | 0.0 % | 80 %; 3 |
| studio1, 23, D38's row, A (2) | 11.9 / 11.1 / 0.02 | 4 455; 76 %; 2.92 ms | 9.8; 95 %; 0 of 1 505 | 0.0 % | 79 %; 3 |
| studio1, 31, D38's row, A (2) | 12.1 / 18.9 / 0.02 | 7 219; 83 %; 2.94 ms | 10.8; 94 %; 0 of 1 675 | 0.0 % | 86 %; 2.5 |
| studio1, 31, D38's row, C2 (2) | 12.0 / 0.6 / 18.35 | 237; 81 %; 3.01 ms | 15.1; 77 %; 0 of 75 | 10.1 % | 61 %; 4 |
| studio1, 31, control, A (2) | 29.9 / 1.0 / 0.02 | 1 443; 11 %; 2.68 ms | 16.2; 78 %; 0 of 248 | 11.2 % | 51 %; 4 |
| this machine, 15, D38's row, A (3) | 11.1 / 3.8 / 0.06 | 3 074; 22 %; 2.82 ms | 12.5; 89 %; 0 of 4 853 | 0.2 % | 100 %; 2 |
| this machine, 15, D38's row, B2 (3) | 11.1 / 3.8 / 0.05 | 3 408; 29 %; 2.70 ms | 13.3; 90 %; 0 of 4 776 | 0.1 % | 100 %; 2 |
| this machine, 15, D38's row, C1 (3) | 10.8 / 2.3 / 1.91 | 3 412; 8 %; 2.97 ms | 9.2; 96 %; 0 of 6 668 | 1.6 % | 100 %; 2 |
| this machine, 15, D38's row, C2 (3) | 10.6 / 0.4 / 4.00 | 145; 64 %; 3.01 ms | 11.8; 85 %; 0 of 110 | 3.9 % | 100 %; 2 |
| this machine, 15, D38's row, D (3) | 11.1 / 3.8 / 0.05 | 3 050; 23 %; 2.85 ms | 13.1; 91 %; 0 of 4 303 | 0.1 % | 100 %; 2 |
| this machine, 15, D38's row, E (3) | 11.0 / 3.9 / 0.05 | 3 442; 24 %; 2.60 ms | 12.8; 90 %; 0 of 5 177 | 0.1 % | 100 %; 2 |
| this machine, 15, control, A (3) | 14.6 / 0.4 / 0.00 | 441; 13 %; 2.90 ms | 109.4; 84 %; 0 of 177 | 8.3 % | 100 %; 2 |

1. **No wake is late, none lost.** No push wake on either machine resumed its worker at its
   timeout: the 1.8–2.5 ms bin and the one beyond are empty. On studio1, of 39 222 stamped push
   wakes 25 took 100 µs or more, one between 1 and 1.8 ms, 93.4 % under 20 µs, the mean 7 to 13 µs
   (up to 21 under C2); on this machine, of 28 492, 91.7 % under 20 µs, the mean 7 to 13 µs in
   D38's row, and 45 between 1 and 1.8 ms, 37 of them in the control on 15 workers, where fifteen
   busy workers fill the machine's sixteen cores and a woken worker waits for one (the control's
   mean there 109 µs). ADR-011 A.2's protocol holds: no virtual deadlock in its sharp form, and
   nothing for a jitter to spread.
2. **No efficiency core.** D38's quanta started on an efficiency core 0.0 % of the time on studio1
   on 15 and 23 workers under every arm (on 31, 1.1 % under C1 and 10 % under C2, whose pollers fill
   the machine) and 0.1 to 0.2 % on this machine but under the polling arms (1.6 and 3.9 %); the
   control used them for 11 % on studio1's 31 workers and 8 % on this machine's 15.
3. **One die, and no core shared by idle workers.** macOS keeps D38's operation on one die's two
   performance clusters — 97 to 99 % of the quanta in most runs on studio1, die 0 or die 1 run by
   run, where the control spreads over all four (50 to 80 % on the busier die); this machine has one
   die and two such clusters, and the operation uses both. That is the operation's own demand,
   **about twelve cores**: its workers are busy (neither parked nor polling) 11.1 to 12.5 cores'
   worth whatever the pool — 15, 23 or 31 workers, every arm —, 10.6 to 11.1 on this machine, and
   the process's CPU time over its wall time says the same (the table after this list): the busy
   workers are running, and the further workers park (3.5, 11.1 and 18.9 cores of them under A on
   studio1's 15, 23 and 31 workers). The runs macOS spread over both of studio1's dies without
   polling (D and E on 15 workers, 238 to 250 ms) were no slower than its one-die runs (241 ms).
4. **The parks are idle workers', not lost hand-offs**: on studio1 58 % of the parks time out
   unclaimed on 15 workers, 76 to 87 % on 23 and 31 — workers with nothing to do for 2 ms —; on this
   machine's 15 workers 22 %, its idle workers claimed more often (about 540 push wakes an operation
   against 185). A timed-out park of the release's 2 ms lasts 2.7 to 2.9 ms on both machines (timer
   slack; `QOS_CLASS_USER_INTERACTIVE` does not shorten it).
5. **Hot workers spread, and cost.** C1's workers still park, half their parks timing out on
   studio1; C2's poll through the gaps, 3.4 cores of 15 workers polling and 18.4 of 31 there, 4.0 of
   15 here. On studio1 busy pollers make macOS spread the process over both dies; on both machines
   they take cores the members need, the operation's busy cores staying at 11 to 12 while it slows.
6. **QoS is granted and changes nothing measurable**: every thread moved from `0x15` to `0x21`, the
   placement stayed one die's two clusters, the wakes and the timeouts as A's.

**The process's CPU time** over its wall time, the operation alone three times in one process under
A (`getrusage` of the child's user and system time; each run bracketed by CPU readings, one of this
machine's opened at 10.2 %), in cores:

| machine, workers | D38's row: cores (three runs) | the control |
|---|---|---|
| studio1, 15 | 11.08, 11.16, 11.06 | 13.96, 13.98, 14.03 |
| studio1, 23 | 11.51, 11.34, 11.79 | 20.72, 20.73, 20.71 |
| studio1, 31 | 11.96, 11.87, 11.99 | 27.34, 27.44, 27.76 |
| this machine, 15 | 10.91, 10.85, 10.84 | 13.97, 13.69, 13.89 |

### What binds, and what a hand-off between cores costs

**The family's serial establishment**, A11.4's bound and M8's by D38 — the members establish in
their logical order, each establishment a step of a chain that passes between the workers that ran
its neighbours, and the operation keeps about as many workers busy as its drivers' supply allows
(A11.4 counted about 11 live drivers on 15 workers). The operation alone under A by workers, in the
stats' shape (medians of two stats runs — on 15 workers three to five —, the mean of the last two of
three operations; the busy cores from the stats; µs a member is the operation over K):

| workers | studio1: D38's row, ms (µs a member) | busy cores | the control, ms | this machine: D38's row, ms (µs a member) | busy cores | the control, ms |
|---:|---:|---:|---:|---:|---:|---:|
| 2 | 711 (7.11) | 2.0 | 596 | 625 (6.25) | 2.0 | 528 |
| 4 | 404 (4.04) | 4.0 | 330 | 344 (3.44) | 4.0 | 268 |
| 6 | 293 (2.93) | 5.9 | 226 | 253 (2.53) | 5.9 | 184 |
| 8 | 277 (2.77) | 7.9 | 175 | 246 (2.46) | 7.9 | 144 |
| 12 | 224 (2.24) | 11.4 | 124 | 211 (2.11) | 11.0 | 98 |
| 15 | 242 (2.42) | 11.5 | 103 | 211 (2.11) | 11.1 | 92 |
| 23 | 250 (2.50) | 11.9 | 72 | — | — | — |
| 31 | 258 (2.58) | 12.1 | 64 | — | — | — |

On both machines the operation gets faster up to 12 workers, all of them busy, and from there it
does not: its demand stays at about eleven to twelve busy workers, and the further workers park.
On studio1 six workers sat in one or two clusters, eight and more in two of one die.

**A hand-off between cores** (a scratch probe, `pingpong`, never committed: P pairs of threads at
once, in each pair one thread writes a number into a cache line of its own and waits for the other's
answer, 1 000 round trips a batch, 2 000 batches a pair; a batch counts only when both threads
stayed on one CPU through it, by `pthread_cpu_number_np`, and is classed by the device tree's map;
the median round trip in ns, with the pairs at once and the batches classed so):

| the two threads' CPUs | studio1: median ns a round trip (pairs at once, batches) | this machine |
|---|---|---|
| same cluster (PP) | 74 (1 pair, 1 760); 75 (4 pairs, 6 908); 77 (8 pairs, 15 094); 77 (12 pairs, 22 974) | 65 (1 pair, 1 999); 74 (4 pairs, 7 079); 76 (8 pairs, 10 739) |
| other cluster, same die (PP) | 249 (4 pairs, 1 084); 366 (8 pairs, 438); 240 (12 pairs, 32) | 241 (4 pairs, 895); 284 (8 pairs, 2 043) |
| other die (PP) | 346 (8 pairs, 456); 346 (12 pairs, 977) | — |
| same cluster (EE) | 123 (1 pair, 218) | 82 (4 pairs, 16); 82 (8 pairs, 1 260) |
| other cluster, same die (PE) | — | 309 (8 pairs, 931) |
| other cluster, same die (EP) | — | 299 (8 pairs, 795) |
| other die (EE) | 447 (1 pair, 10) | — |
| other die (PE) | 464 (1 pair, 1) | — |

A cache line's round trip between the two performance clusters of a die costs three to four times
one within a cluster on both machines — 240 to 366 ns on studio1 and 241 to 284 on this machine,
against 65 to 77 ns —, studio1's crossing up to 30 % dearer when eight pairs bounce at once, and a
crossing of studio1's dies 346 ns. A member's establishment reads what its member wrote on another
core — the contribution, the slot, the frontier, the scope record, the chunk table's and the labels'
locks —, and twelve busy workers do not fit one cluster of six, so the chain's steps pay such
crossings on both machines. With the same eleven to twelve busy workers, studio1's operation costs
about 25 % more CPU than this machine's (2.6 to 3.1 core-seconds an operation against 2.1 to 2.4,
the shapes' stats below): its cores 10 to 20 % slower (the section above) and its crossings dearer
under load. The idle wait is not on that path: its wakes take about 10 µs, the workers it parks have
no work to take, and the arms that keep them hot take cores from the chain.

**The owner's btop reading** follows from the program's shape: each run spends 1.1 s in the inline
loop on one core and a quarter of a second in the operation on one die's twelve cores, so a 2 s
sample of runs back to back shows one core high, twelve at about 15 % and the rest idle.

### Beside the experiment: where the operation sits, and what runs before it

The stats' shape — three operations inside `(1 to: 3) collect:` — ran this machine's D38 operation
at about 211 ms where the check's doit runs it at 175, while on studio1 both read about 240. Two
short experiments followed (scratch `shapes.py` and `shapes2.py`, never committed; arm A, 15
workers, the shapes alternating run by run after a warm-up, four rounds, every run bracketed by
CPU readings; studio1's holds 5 and 6, this machine's 5 and 6): the operation's milliseconds as the
process's first operation and as its later ones, medians and ranges:

| D38's row: what runs, and where the operation sits | studio1: the first operation, ms | its later ones | this machine: the first | its later ones |
|---|---:|---:|---:|---:|
| the check's doit: the inline loop, then the operation at the doit's top level | 248.5 (228–277) | — | 174.5 (173–178) | — |
| the operation once at the doit's top level | 261 (247–273) | — | 175.5 (175–178) | — |
| three operations at the doit's top level | 232 (218–233) | 220.5 (202–240) | 173.5 (171–207) | 174 (171–192) |
| the operation once inside a block sent `value:` | 246.5 (239–250) | — | 173.5 (172–175) | — |
| the inline loop, then three operations inside `(1 to: 3) collect:` | 260.5 (251–269) | 246 (242–258) | 227 (226–228) | 215 (211–227) |
| a 1 s sleep, then three operations inside `collect:` | 293 (285–319) | 247.5 (241–261) | 241 (238–245) | 214 (211–226) |
| three operations inside `collect:`, the stats' shape | 265.5 (234–278) | 239 (222–256) | 225.5 (224–226) | 211 (209–225) |

| the control: what runs, and where the operation sits | studio1: the first operation, ms | its later ones | this machine: the first | its later ones |
|---|---:|---:|---:|---:|
| the check's doit: the inline loop, then the operation at the doit's top level | 104 (102–108) | — | 96.5 (95–99) | — |
| the inline loop, then three operations inside `(1 to: 3) collect:` | 104 (103–104) | 103.5 (103–105) | 96 (95–99) | 91.5 (90–95) |
| a 1 s sleep, then three operations inside `collect:` | 141 (138–142) | 104 (102–109) | 119.5 (119–124) | 91 (90–93) |
| three operations inside `collect:`, the stats' shape | 102.5 (100–103) | 103 (101–106) | 98 (96–99) | 91 (90–92) |

**On the release machine the operation's place in the doit matters by a quarter**: medians of 173
to 176 ms at the doit's top level, once or three times, or inside a block sent `value:`, whatever
ran before it — the check's shape —, and 209 to 245 ms whenever it runs from inside `collect:` (the
stats' shape, about 4.5× had the check run so). Its stats in the two shapes (two runs each) show
the same eleven to twelve busy workers (11.4–11.7 and 11.0) on the same die, and about 14 % more CPU
an operation from inside `collect:` (2.40 against 2.10 core-seconds) with more idle cycling (650 to
725 parks an operation against 500): the operation's own work, not the idle wait; what in the
runtime makes it dearer there is not established.

**On studio1 the place matters less** (inside `collect:` about 10 % slower; its stats there 11.0 to
11.9 busy workers, 2.6 to 2.7 core-seconds an operation at the top level and 2.8 to 3.1 inside
`collect:`) **and a process's first operation pays**: every shape's first operation takes 218 to
319 ms, the later ones 202 to 261, the top level's later ones 220 ms (202–240) — the check, a
process's first operation at the top level, reads 228 to 277 ms there, and a top-level operation
that is not a process's first would read about 4.9 to 5.3×. The control moves only after a 1 s
sleep, on both machines (a first operation 119–142 ms against 90–109): a short idle second is paid
at the next start, the inline loop's busy second is not. So the two machines' gap in D38's row
depends on the doit: about 13 % warm inside `collect:`, 27 % warm at the top level, 42 % in the
check's own shape.

### The switches' cost

- **Every switch off** (A against `rel`, the same code but the new module): the operation within
  the release binary's spread on both machines (studio1's D38 row 253 and 240 ms against 236 and
  240, the control 104 and 103 against 102 and 105; this machine 176 and 174 against 176 and 175,
  the control 95 and 95 against 97 and 97); studio1's inline loop 1 to 2 % slower in A than in
  `rel` (1 075–1 091 against 1 061–1 077 ms; this machine 961–967 against 958–969), a code-layout
  effect of the kind E.2 names: the branch's binary is 63 040 bytes larger.
- **The stats alone** (S against A): the operation within A's spread on both machines (studio1 224
  and 233 against 253 and 240 ms on 15 workers, 255 and 250 against 254 and 253 on 23 and 31; this
  machine 176 and 175 against 176 and 174), the inline loop as A's: per quantum a
  `pthread_cpu_number_np` of about 1 ns and three or four counter updates, per idle wait up to five
  clock readings.

## ManyTalk 0.2: the §34.4 baseline, pass 1 on the M8.0 base (9e0b819)

ADR-022 G.1–G.4, J row 2 and L.4, slice WS-P2.1 (M8's measuring stream in round 1): every §34.4
category of ADR-021 E.1 measured with the flag off on main 9e0b819, the merge of slice M8.0, as
slice P1.3 ran them, so that every later slice of M8 is compared with a base that carries M8.0's
dispatch and the barrier's `GUARDED` test; the release gate's three checks measured warm beside
the cold ones (J row 2); and the release tree of ManyTalk 0.1 (9b2c121, P1.4's section) beside
M8.0 wherever a row compares in the same runs. From this section on `tools/baseline_check.py` reads
the baseline here, the last section whose heading names the §34.4 baseline; restricted Level 0's
rows are in the next section, whose heading does not.

**Commit:** `9e0b819` (the merge of slice M8.0)

**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu`
`4` — the release machine as the benches read it from `sysctl`, the Apple M4 Max of P1.3's and
P1.4's sections (12 performance and 4 efficiency cores, 128 GB; macOS 27.2, build 26B123), whose
three checks bind (ADR-021 E.6; D39; ADR-022 J row 10).

**The trees.** Every binary is a release build of a `git archive` of its commit in a target
directory of its own (paths of equal length), over the image it built from its own corpus: M8.0
(`m80`, 9e0b819: `manytalk` SHA-256 `dadfd643…`, 5 654 320 bytes, its image `8e5dfab0…`), the
release tree (`rel`, 9b2c121: `d859a574…`, 5 618 640 bytes, P1.4's binary, its image `2368d4f9…`,
P1.5's) and e4b4bfb (C.1's base); M8.0's measuring build (`--features barrier-stats`) and its
fault-injection build beside them. The benches are e773b04's — this slice's benches over 9e0b819's
crates, whose `manytalk` is 9e0b819's byte for byte —, run directly with `--manytalk` and `--image`;
their in-process sections run 9e0b819's crates and boot its corpus; the release tree's own bench
binaries run where an in-process row compares (`tm_costs`). Nothing the slice's branch merged from
main after 9e0b819 (slices WS-H2.1, WS-D8.1, WS-E9.0, WS-B8.1, WS-L1.1, WS-A12.2 and WS-A12.1, the
ADRs' documents) is in any binary or image measured; after the machine's restart of 2026-10-29 the
same trees were built again, byte for byte.

**Method** (E.2, as P1.3 ran it). The measuring lock first — the slices measuring beside this one
(A12.1, A12.2, B8.1, L1.1) took it between this slice's holds, and no heavy job ran while it was
held —, then a quiet reading: total CPU (user + sys) of the second sample of `top -l 2 -n 0 -s 2`
below 5 %, at most 25 minutes' wait and 60 minutes a hold, ten minutes between holds. Every command
starts from a quiet reading of its own and is repeated, up to three times a hold, when one of its
sections was marked — read at 5 % or more before or after it —; no table takes a row from a marked
section. Medians of 5 (the scaling section's of 3, as the gate's rerun takes them); where two
builds run they alternate run by run (round by round in `tx_costs`), and where a bench takes one
build, its invocations alternate. The runner is the scratch `hold.py` of this slice (P1.3's
`hold2.sh`'s rules), its log quoted below.

**The conditions** (E.6): Apple M4 Max, 16 cores (12 performance, 4 efficiency), 128 GB; macOS 27.2
(build 26B123, Darwin 27.2.0); `rustc 1.99.1 (58cf8f9c3 2026-10-13)` and `cargo 1.99.1 (5f94df478
2026-08-27)`; the release profile `Cargo.toml` writes (`opt-level = 3, lto = false, codegen-units =
16, debug = false`). Measured on 2026-10-29 from 14:25 to 18:46 and, after the owner's account
switch and the machine's restart, on 2026-10-30 from 03:57 to 06:19; the owner's monitors
(`powermetrics`, iStat Menus, `macmon`) and Little Snitch ran throughout, and macOS's Biome daemons
(`biomesyncd`, `BiomeAgent`, together about three-quarters of a core) came and went — most of the
marks. Each hold's quiet reading and its commands; **bold** marks 5 % or more:

| hold | the lock | the first quiet reading | commands (each section's CPU before / after, %) | marked, so repeated |
|---|---|---|---|---|
| 1 (2026-10-29) | 14:25:11–14:50:12 | none within 25 minutes (the last **52.3**) | — | everything (Hold 2) |
| 2 | 15:40:15–15:57:48 | 15:41:35, 4.9 % | the checks (the command's closing reading **12.2**); `family_costs --runs 3 --only scaling --warm` (**12.6** closing); then no quiet reading within 5 minutes (the last **56.7**) | both (Hold 3) |
| 3 | 16:56:40–17:46:31 | 16:56:44, 4.7 % | the checks three times, every row but one marked at one reading or two (4.8 to 25; the quiet row, 17:01, 4.5 / 4.5); `level0_costs --only idle` marked at its opening reading (**6.1**), again 4.7 / 3.7; `Plain` at 0 bytes 3.4 / 4.8; at 1 280 bytes 5.3 / **13.2**, **5.6** / 4.9, 4.1 / **12.2**; at 2 560 twice marked, then 4.5 / 4.7; `scaling --warm` three times, each marked | the checks, `Plain` at 1 280 bytes and `scaling --warm` (Hold 5) |
| 4 | 18:27:24–18:46:29 | 18:27, 4.4 % | `tx_costs --only rollback,detection,failures` with both builds, marked at one section, again 3.9 / 3.1, 3.6 / 3.6, 3.5 / 3.8; `retry` three times, each marked (closing **10.5**, **6.8**); `g5` 4.7 / 4.1; `tm_costs` three times, each marked at one section or more; the release tree's `tm_costs` once marked, then quiet; `commit_clock` three times, each marked; the hold stopped at 18:46 for the owner's account switch | `retry`, `tm_costs` (both trees: the machine's restart lost the scratch directory and the release tree's quiet output with it) and `commit_clock` (Hold 5) |
| 5 (2026-10-30) | 03:57:03–04:20:14 | 03:57:40, 3.8 % | the checks, cold 4.1 / 4.9, 3.0 / 3.2, 4.5 / 4.1 and warm 3.4 / 3.5, 3.8 / 3.4, 3.6 / 3.0 (two rows at a second try: 5.0 / **5.6**, 3.4 / **5.9**); `Plain` at 1 280 bytes 3.1 / 3.2; `scaling --warm` 4.0 / 4.5; `retry` 4.2 / 4.7; `tm_costs` with every section quiet at its third run (3.8 / 3.9, 4.5 / 3.8, 4.4 / 4.3, 4.7 / 4.8, 3.7 / 3.9; the first two marked at `readers` **5.0** / 4.7 and at `transactional` 4.9 / **5.1** and `fixtures` **17.6** / **18.7**); the release tree's `tm_costs --only ordinary,transactional` 3.2 / 4.0, 4.5 / 4.0; `commit_clock` three times — the cells' ages in blocks 4.4 / 3.1, **7.1** / **8.0**, 4.6 / 3.3; the cells' per-attempt ids 4.6 / **5.3**, **9.7** / **19.2**, **5.1** / 3.6; the stripes 3.7 / **5.6**, **15.7** / **6.4**, 4.2 / 4.4 —; `family_costs`: `conflict` 4.7 / 3.3, `recovery` 4.4 / 4.5, `acceptor,witness,heap` 3.4 / 3.6, **7.6** / **16.3**, **14.9** / **12.9**, again 3.5 / 4.3, 3.6 / 3.1, 3.3 / 3.8 | `commit_clock`'s per-attempt section (Hold 6) |
| 6 | 04:40:46–05:08:25 | 04:40:49, 4.3 % | `commit_clock --kinds cell --ids per-attempt` **5.5** / 3.1, **5.3** / 4.1, 3.6 / 4.0; `family_costs`: `layers` 4.1 / 4.9, `members` 3.9 / 4.1, `reads` **7.3** / **5.1**, again 3.9 / 3.5, `parks` 3.4 / 3.6; `sched_costs`: `futures-demo` **5.1** / 4.8, again 3.6 / 4.3, `futures-loops` 3.9 / 4.5, `contexts` 3.6 / 4.3, `publication` 3.2 / 3.7, `classSide` 3.6 / 4.9, `strings` with both builds 4.3 / **17.6** (macOS's Spotlight indexing), again 4.1 / 3.7, `subdivisions` with both builds 4.7 / 4.8 | — |
| 7 | 05:18:25–06:05:07 | 05:18:29, just under 5 % (5.0 rounded) | the checks' cold doits at 1 280 and 2 560 bytes, both trees (rows 4.4 / 4.0, 3.7 / 3.5, 4.7 / 3.7, 4.9 / 4.5, 3.6 / 4.4, 4.8 / 3.6; four at a second or third try after 4.7 / **7.0**, 4.9 / **5.1**, 4.7 / **5.1**, 3.5 / **5.4**, 4.7 / **5.0**, 3.5 / **5.1**); `family_costs --only members` M8.0 4.0 / 4.8, the release tree 3.8 / 4.7, M8.0 3.6 / 4.6, the release tree **5.0** / 3.2, 4.7 / **7.2**, **8.9** / 4.8; `sched_costs --only futures-loops` M8.0 **8.3** / 4.4, again 4.1 / 4.9, the release tree 3.6 / 4.0, M8.0 **5.4** / 3.7, again 3.9 / 3.4, the release tree **11.7** / **5.1**, **5.2** / 4.9, **5.3** / **9.8**; `--only publication` M8.0 **5.3** / **5.3**, again 4.0 / 4.2, the release tree 3.3 / 3.3, M8.0 **6.3** / 4.9, again 4.1 / 3.4, the release tree 3.5 / 3.1; `gc_costs`: `heap` 4.6 / 3.2, `roots` 3.7 / 4.3, `rate` 4.0 / **5.5**, again 3.9 / 3.7, `serial` 3.6 / 3.8, `burst` **5.9** / 4.2, again 3.4 / 4.2, `soak` 4.3 / 3.9; `sched_costs --only horizon` 4.0 / 4.1; the soak's wall time, M8.0 from 4.1 (4.2 after), the release tree from 4.9 (4.7); `level0_costs --only attempt,handoff,thrash,collect` 3.8 / 4.9, 4.5 / 4.4, 4.6 / **5.3**, 4.3 / 3.5, again 3.9 / 4.2, 4.3 / 3.3, 4.2 / 3.8, 4.3 / 3.6; `--quick --only kernels,corpus` 4.4 / 3.6, 4.0 / **8.6**, again 4.1 / 4.9, 3.4 / 3.7; then E.4 (a)'s counts, 06:03–06:05, without quiet readings | the release tree's second `members` and `futures-loops` (Hold 8) |
| 8 | 06:15:07–06:18:50 | 06:15:09, 4.6 % | `family_costs --only members` M8.0 4.2 / **5.3**, 4.1 / **5.9**, then 4.1 / 4.1, the release tree 3.8 / 3.6; `sched_costs --only futures-loops` M8.0 4.0 / **14.7**, **11.6** / 3.4, then 4.6 / 3.5, the release tree 4.6 / 4.0 | — |

### The categories at a glance

One line per category of E.1 (§34.4's nine); the parts below have the tables, their conditions and
the comparisons. P1.4's section re-checked the checks, the counts and the collector's rows on the
release tree and carried the others over from P1.3's section (554287f, the release tree's binary
byte for byte); its column gives them as it gives them.

| §34.4 category | program | this pass: M8.0 (9e0b819) | P1.4's section (9b2c121; carried-over rows P1.3's) |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | a future 3.1 µs on one worker; 10 µs futures 2.08× on 15 workers; G.5's 10 µs bodies **9.99×** on 15, 0.46 µs an invocation on one (1 µs bodies); a request 3.1 µs, a scope of one fork 5.1 µs | 3.2 µs; 2.18×; 10.26×, 0.45 µs; 3.1, 5.1 µs |
| context establishment | `sched_costs --only contexts` | `childCreate` 1.55 µs, a future 1.70; `futureUnder: #(a1)` 25 µs, of it the plan 19; a fork under a read-only borrow 44 µs, of it the plan 31.5 | 1.45, 1.65; 25, 20; 44, 32 µs |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | `Plain` 11.0 to 11.6 % below e4b4bfb over three environment sizes, the release tree's within 1.5 % beside it; an owned read 267 ns a loop iteration; collisions at most 0.000 81 % of the probes (the soak's), all misses at most 0.43 % | 12.8 % below e4b4bfb (2 978 against 3 414 ms); 274 ns; collisions at most 0.000 83 %, all misses at most 0.43 % |
| transaction tracking | `tx_costs`, `tm_costs` | an empty transaction 0.85 µs; an owned write in an attempt +15.2 ns; a transactional read 13.2 ns a binding, 11.7 a stripe (an ordinary one 4.9 and 5.5) | 0.84 µs; +13.5 ns; 13.1, 11.4 (5.5, 5.5) |
| speculative bookkeeping | `family_costs` | a layer 0.77 µs over the block; a member 0.89 µs (window 16, one worker); an establishment 10.6 ns and 6.3 per read-set entry; a relabel 31–43 ns | 0.76, 0.81 µs; 12.3 and 6.2 ns; 26–40 ns |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | a retry 0.12 µs + 2.3 ns per undo entry; 0.345 aborts and extensions per commit on 1 024 locations at 15 workers (D.8's rule: the tick stays); a re-execution 86.4 µs (256 redo entries) | 0.12 µs + 2.3 ns; 0.359; 85.8 µs |
| fallback progress | — | not applicable: a flag-off baseline, restricted Level 0 disabled without `--level0` (A.2); the flag's cost when nothing is taken is the next section's `idle` row | not applicable: Level 0 disabled (A.2) |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | a failure across a transaction's boundary 14.25 µs (the release tree's 14.10 beside it); a future's result 1.9 µs a round trip, its typed failure 6.9 µs more, a transfer claim 12.65 µs more | 14.1 µs; 1.8, 6.5, 12.2 µs |
| garbage collection | `gc_costs` | 0.31–0.35 ms of pause per MB live (1 GB: 356 ms on one worker); 10 000 live obligations 0.2–2.5 ms; peak-following roots ≤ 1.5 µs (0.05 %); 10.9 % of the soak's tests; G.5's run collects once, its pause 4.65 % of the 10 µs operation on 15 workers; allocating callbacks 10.9 % of theirs | 0.31–0.34 ms of pause per MB live (1 GB: 352 ms on one worker); 10 000 live obligations 0.2–2.5 ms; peak-following roots ≤ 1.6 µs (0.05 %); 10.7 % of the soak's tests; G.5's run collects once, its pause 4.8 % of the 10 µs operation on 15 workers; allocating callbacks 10.7 % of theirs |

### The checks, cold and warm: the two ratified numbers and D38's check (E.3; J.1 step 5; J row 2)

ADR-018 G.5's program — K bodies of L iterations, `parallelCollect:` callbacks, the inline loop and
the operation timed in one process — on 15 workers, the window 16 the default inside a transaction,
as P1.3's and P1.4's sections measured it, and **warm** beside it (ADR-022 J row 2): the cold doit's
inline loop and then three operations at the doit's top level, the first discarded and the median of
the other two — reported, never checked: the criterion stays the cold number's (D40, question 4).
Two programs: `family_costs --runs 3 --only scaling --warm` on M8.0 (Hold 5, 04:02, 4.0 % before,
4.5 % after; its runs in Holds 2 and 3, each marked at one reading or more, left out), whose scaling
table gives the cold rows and whose table "The checks warm" the warm ones (medians of 3 runs, the
three doits alternating; operations 2 and 3 of every run pooled); and the same doits through
`manytalk run --workers 15 [--speculation-window 16]`, M8.0 and the release tree alternating run by
run, one warm-up each, medians of 5 (Hold 5, 03:57–04:00, every row from a quiet reading of its own:
cold 4.1 / 4.9, 3.0 / 3.2, 4.5 / 4.1 %, warm 3.4 / 3.5, 3.8 / 3.4, 3.6 / 3.0 %; two rows quiet at
their second try). The `measured` column is M8.0's, as P1.3 and P1.4 took it: the ratified rows'
`scaling` figure and the target row's medians of 5; the first `warm` column is the bench's, the
number `tools/baseline_check.py` prints beside each check.

| check | measured | criterion | warm: `scaling --warm` on M8.0, operations 2 and 3 (its first operation) | `scaling` on M8.0, medians of 3 | medians of 5: M8.0 | the release tree beside it | warm, medians of 5: M8.0 / the release tree (their first operations) | P1.4's section: `scaling` / medians of 5 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | **9.99×** | at least 8× | 10.73× (10.17×) | 9.99× (959 / 96 ms) | 9.97× (967 / 97 ms) | 10.22× (991 / 97 ms) | 10.76× / 10.76× (9.92× / 10.00×) | 10.26× / 10.25× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | **8.41×** | at least 7× | 8.57× (8.57×) | 8.41× (942 / 112 ms) | 8.66× (953 / 110 ms) | 8.71× (975 / 112 ms) | 8.53× / 8.68× (8.53× / 8.45×) | 8.81× / 8.66× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target, 8× by D37 question 3) | **5.76×** (window 16; 0.84× under window 0) | at least 5× | 5.76× (5.58×) | 5.31× (950 / 179 ms) | 5.76× (967 / 168 ms) | 5.90× (992 / 168 ms) | 5.75× / 6.09× (5.72× / 5.88×) | 5.56× / 5.72× |

**All three checks hold on M8.0**: 9.99× against 8×, 8.41× against 7× and D38's row 5.76× against
5×, the release tree beside it in the same runs at 10.22×, 8.71× and 5.90×. **Warm, they read
10.73×, 8.57× and 5.76×** in the bench (10.76×, 8.53× and 5.75× in the medians of 5): a warm
operation of 10 µs bodies outside a transaction reads 5 to 8 % above the first operation of its
process, as A11.6 found; inside a transaction the warm operations read within 3.5 % of the first
(5.58× → 5.76×, 8.57× → 8.57×). M8.0 reads every check 0.6 to 2.4 % below the release tree in the
alternating runs, and not by its operations, which take the release tree's milliseconds (97 and 97,
110 and 112, 168 and 168 ms): **its inline loops run 2.3 to 2.5 % faster** (967 against 991 ms, 953
/ 975, 967 / 992), so the same operation is a smaller multiple of them — `scaling`'s 100 µs row
reads 8.41× against P1.4's 8.81× the same way, its operation 112 ms against 111, its inline loop 942
against 978. **Over two more sizes of the environment** (E.2's trap; Hold 7, 05:18–05:22, the cold
doits, `MT_PAD` of 1 280 and 2 560 bytes, the builds alternating run by run, medians of 5, every row
from a quiet reading of its own — 4.4 / 4.0, 3.7 / 3.5, 4.7 / 3.7, 4.9 / 4.5, 3.6 / 4.4, 4.8 / 3.6 %
—, four of the six at a second or third try):

| check | 1 280 bytes: M8.0 (inline / operation, ms) | the release tree | 2 560 bytes: M8.0 | the release tree |
|---|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction | 10.09× (959 / 95) | 10.31× (1 000 / 97) | 9.83× (963 / 98) | 10.11× (991 / 98) |
| Q.2's 100 µs bodies inside one transaction | 8.58× (944 / 110) | 8.65× (977 / 113) | 8.48× (941 / 111) | 8.62× (974 / 113) |
| G.5's 10 µs bodies inside one transaction | 5.52× (933 / 169) | 6.07× (1 007 / 166) | 5.57× (952 / 171) | 5.90× (997 / 169) |

Every check holds at every size, and at every size M8.0's inline loops run 2.8 to 7.3 % faster than
the release tree's while its operations take the release tree's milliseconds within 3: the move is
the binary's, not a stack offset. M8.0's `run_for` keeps its `Plain` arm and adds the two skeleton
modes out of line (the binary 35 680 bytes larger), and in its layout G.5's arithmetic loop runs
faster while C.1's dispatch-bound loop runs as before ("Ownership checks"); not located further.
D38's row, whose inline loop moved most (933 against 1 007 ms at 1 280 bytes), reads 0.14 to 0.55
below the release tree's over the three sizes for that reason alone, and 0.52 to 0.76 above its
check. An invocation on one worker costs 0.46 µs over 1 µs bodies (P1.4 0.45, P1.3 0.41).

**The bench's warm table at 8 and 15 workers** (the same run; ms, medians of 3; the scaling
table's cold row beside it):

| check | workers | inline loop, ms | first operation, ms | operations 2 and 3, ms | cold: the first operation's speed-up | warm: speed-up of operations 2 and 3 | cold: the scaling table's row |
|---|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction | 8 | 957 | 145 | 142 | 6.60× | 6.74× | 6.39× |
| Q.2's 100 µs bodies inside one transaction | 8 | 949 | 142 | 142 | 6.68× | 6.68× | 6.66× |
| G.5's 10 µs bodies inside one transaction | 8 | 952 | 221 | 214.5 | 4.31× | 4.44× | 4.23× |
| G.5's 10 µs bodies outside a transaction | 15 | 976 | 96 | 91 | 10.17× | **10.73×** | 9.99× |
| Q.2's 100 µs bodies inside one transaction | 15 | 951 | 111 | 111 | 8.57× | **8.57×** | 8.41× |
| G.5's 10 µs bodies inside one transaction | 15 | 971 | 174 | 168.5 | 5.58× | **5.76×** | 5.31× |

The first session's runs (Holds 2 and 3), every one marked at one reading or two (4.8 to 25 %),
agree: cold 9.88–10.02× on M8.0 outside a transaction (the release tree 10.06–10.20×), 7.93–8.53×
for 100 µs bodies inside one (8.58–8.72×), 5.19–5.58× for 10 µs bodies inside one (5.18–5.78×); warm
9.59–10.38×, 8.00–8.41× and 5.31–5.54× on M8.0. One row of Hold 3 was quiet (17:01, 4.5 / 4.5 %):
10 µs bodies outside a transaction, M8.0 10.01× (951 / 95 ms), the release tree 10.14× (984 / 97).

### Explicit scheduling overhead (ADR-011's futures demo, G.5: `sched_costs`, `family_costs`)

**ADR-011's futures demo** (`sched_costs --runs 5 --only futures-demo` on M8.0, Hold 6, 04:50, its
second run, 3.6 % before, 4.3 % after; the first marked at its closing reading): K independent
futures from one producer, in batches, against the same loops inline; medians of 3, the executors
alternating run by run; P1.3's in parentheses.

| body (K, batch) | executor | inline, ms | futures, ms | speed-up | µs of overhead per future |
|---|---|---:|---:|---:|---:|
| 10 µs (100 000, 10 000) | reference | 964 | 1 345 | 0.72× (0.73×) | 3.81 (3.58) |
| | 1 worker | 965 | 1 279 | 0.75× (0.75×) | **3.14** (3.22) |
| | 2 workers | 970 | 704 | 1.38× (1.39×) | |
| | 4 workers | 967 | 387 | 2.50× (2.48×) | |
| | 8 workers | 957 | 438 | 2.18× (2.20×) | |
| | 15 workers | 969 | 466 | 2.08× (2.18×) | |
| 100 µs (10 000, 10 000) | reference | 949 | 1 014 | 0.94× (0.96×) | 6.5 (3.5) |
| | 1 worker | 941 | 1 002 | 0.94× (0.97×) | 6.1 (3.1) |
| | 4 workers | 955 | 256 | 3.73× (3.86×) | |
| | 8 workers | 958 | 138 | 6.94× (6.87×) | |
| | 15 workers | 940 | 91 | 10.33× (10.78×) | |
| 1 ms (1 000, 1 000) | reference | 971 | 952 | 1.02× (1.02×) | |
| | 1 worker | 973 | 925 | 1.05× (0.99×) | |
| | 4 workers | 952 | 246 | 3.87× (3.91×) | |
| | 8 workers | 976 | 123 | 7.93× (7.50×) | |
| | 15 workers | 922 | 80 | 11.53× (12.11×) | |

A future's explicit scheduling overhead — creation, settlement, one `value` — is **3.1 µs** on one
worker and 3.8 µs on the reference executor (P1.3 3.2 and 3.6), and 10 µs futures from one producer
peak at 2.5× on 4 workers, as before. The 100 µs rows' overhead, 6.1–6.5 µs a future against
3.1–3.5, is 30 ms over loops of one second (10 000 futures), within their noise. On 15 workers the
100 µs and 1 ms rows read 4 to 5 % under P1.3's speed-ups where their inline loops run 3 and 6 %
faster (940 against 970 ms, 922 against 981), the operations taking P1.3's milliseconds (91 and 90,
80 and 81); on 4 and 8 workers they read within 6 % either way.

**ADR-018 G.5's program outside a transaction**, M4's rows of `family_costs --runs 3 --only scaling
--warm` (Hold 5, 04:02, 4.0 / 4.5 %; medians of 3, the three operations alternating), P1.4's
`scaling` run on the release tree in parentheses (Hold 4 of its section):

| body (K) | workers | elapsed, ms | speed-up | µs per invocation on one worker |
|---|---:|---:|---:|---:|
| 1 µs (200 000) | 1 | 343 | 0.73× | 0.46 (0.45) |
| | 4 | 105 | 2.38× | |
| | 15 | 54 | 4.63× | |
| 10 µs (100 000) | 1 | 1 013 | 0.94× | 0.62 (0.73) |
| | 4 | 267 | 3.62× | |
| | 8 | 149 | 6.39× | |
| | 15 | 96 | **9.99×** (10.26×) | |
| 100 µs (10 000) | 1 | 948 | 1.01× | — |
| | 15 | 79 | 12.18× | |

An invocation costs 0.46 µs on one worker over 1 µs bodies (P1.4 0.45, P1.3 0.41); over 10 µs
bodies the figure is the difference of two one-second loops, 0.62 µs here (P1.4 0.73, P1.3 0.36).
The 15-worker row of 10 µs bodies is the first check's (above).

**The round trips one at a time** (`sched_costs --runs 5 --only futures-loops` on M8.0, Hold 6,
04:52, 3.9 / 4.5 %): µs per round trip beyond the bare block (`[ i ] value`, 0.10 µs), medians of 5,
the rows alternating; 50 000 iterations (20 000 forks of one scope); P1.3's in parentheses.

| round trip | reference | 1 worker | 15 workers |
|---|---:|---:|---:|
| an actor request, `(ref request: #yourself) value` | 3.42 (3.36) | 3.06 (3.10) | 5.58 (5.46) |
| `(Task execute: [ i ]) value` | 2.20 (2.14) | 2.16 (2.16) | 5.26 (4.90) |
| `([ i ] future) value` | 1.96 (1.90) | 1.90 (1.96) | 5.44 (5.12) |
| `TaskScope run:` with one `fork:` and its `join` | 5.04 (5.10) | 5.08 (5.06) | 8.50 (8.48) |
| a fork of one scope of 20 000, one `join` (per fork) | 2.85 (2.90) | 2.75 (2.80) | 3.60 (3.45) |

On the reference executor and one worker every round trip costs P1.3's within 0.06 µs (3 %); on 15
workers, where the creator waits for a child another worker runs, a task, a future and a scope's
forks 4 to 7 % more — across sessions. **Beside the release tree** (Holds 7 and 8, 05:25–05:28 and
06:16–06:18, the same bench with each binary and image, alternating invocation by invocation: M8.0
three times, 4.1 / 4.9, 3.9 / 3.4 and 4.6 / 3.5 %, each at a second or third try, the release tree
twice, 3.6 / 4.0 and 4.6 / 4.0 %, the second at the next hold after three marked runs), every round
trip reads the release tree's within 0.26 µs, the 15-worker ones too: a task 4.94 to 5.12 µs against
5.06 and 5.08, a future 5.30 to 5.36 against 5.30 and 5.38, a scope's fork 3.45 to 3.50 against 3.48
and 3.50, a request 5.62 to 5.74 against 5.74 and 5.88. The 15-worker hand-offs moved with the
session, not with M8.0.

### Context establishment (`sched_costs --only contexts`)

`sched_costs --runs 5 --only contexts` on M8.0 (Hold 6, 04:53, 3.6 / 4.3 %): the creator's loop of
20 000 establishments (10 000 forks) timed while the children run on the three other workers of
four, every child awaited afterwards; medians of 5, the rows alternating; P1.3's in parentheses.

| establishment | µs |
|---|---:|
| a future with no capture, `[ 7 ] future` | 1.70 (1.65) |
| the primitive alone (`childCreate`) | 1.55 (1.45) |
| an empty plan, `[ 7 ] futureUnder: #()` | 13.90 (13.55) |
| one snapshot entry, `[ a1 ] futureUnder: #(a1)` | 24.85 (24.95) |
| eight snapshot entries | 202.50 (195.70) |
| eight captured immutable bindings, `[ x1 + … + x8 ] future` | 2.90 (2.85) |
| `asSafeCallable` construction, one captured binding | 0.95 (1.00) |
| a turn's start: `ref send: #yourself` and the turn, pipelined (per message) | 2.85 (2.75) |
| a fork of one scope, `scope fork: [ i ]`, joined (per fork) | 3.30 (3.20) |
| the same under `BorrowRequest readOnly:` of a region's whole footprint (per fork) | 44.10 (44.10) |
| `TransferResult build: [ Array with: i ]` | 11.10 (10.85) |
| the plan alone, `#(a1) asCapturePlan asIndependentPlan` | 19.40 (19.75) |
| the plan alone, eight names | 193.85 (190.20) |
| a read-only borrow's plan alone, `TaskScope plan: … for: #fork` | 31.50 (31.60) |

Unchanged: every row P1.3's within 0.1 µs (two milliseconds over a loop of 20 000) or 4 %,
`childCreate` 1.55 µs of a future's 1.70; **the plan is still the establishment** — an empty plan
12 µs more than `future`, the first snapshot entry 11 µs more, a read-only borrow 41 µs a fork.
Building a literal plan once is slice WS-B8.1's (ADR-022 J row 3), merged after 9e0b819 and not in
these binaries.

### Ownership checks (C.1: `tx_costs`' `Plain` loop and the owned loops; the barrier's misses)

**C.1's `Plain` loop over three sizes of the environment** (E.2's trap: M8.0 changes the dispatch
around the loop — `run_for`'s arms and the barrier's `GUARDED` test —, so a move is believed only
over several sizes; `P11_PAD=<size> tx_costs --runs 5 --only plain` with four builds — each binary
over its own image and over the other's — and e4b4bfb, ADR-019's base, alternating run by run): ms
per million iterations, the median of 5 and its runs' range.

| build | 0 bytes (Hold 3, 17:16, 3.4 / 4.8 %) | 1 280 bytes (Hold 5, 04:00, 3.1 / 3.2 %) | 2 560 bytes (Hold 3, 17:27, 4.5 / 4.7 %) | against e4b4bfb, by size |
|---|---:|---:|---:|---:|
| M8.0 over its image | 3 040 (3 004–3 046) | 3 070 (3 058–3 098) | 3 055 (3 037–3 080) | −11.0 / −11.6 / −11.2 % |
| M8.0 over the release tree's image | 3 033 (2 991–3 043) | 3 068 (3 036–3 088) | 3 048 (3 038–3 073) | −11.2 / −11.6 / −11.4 % |
| the release tree over its image | 3 013 (3 005–3 045) | 3 024 (3 007–3 093) | 3 069 (3 013–3 286) | −11.7 / −12.9 / −10.8 % |
| the release tree over M8.0's image | 2 969 (2 940–3 082) | 3 049 (3 002–3 055) | 3 307 (3 032–3 399) | −13.0 / −12.2 / −3.8 % |
| e4b4bfb over its image | 3 414 (3 392–3 427) | 3 471 (3 452–3 478) | 3 439 (3 428–3 484) | — |

**M8.0 runs the dispatch-bound loop where the release tree runs it**: 0.9 % above it at 0 bytes,
1.5 % at 1 280, 0.5 % below at 2 560 — within the runs' own spread —, and 11.0 to 11.6 % below
e4b4bfb at every size (P1.3's candidate, the release tree's binary byte for byte, 12.8 % below it in
its session, 2 978 against 3 414 ms; the same binary reads 3 013 here). The image plays no part:
each binary over the other's image reads within 1.5 % of itself at 0 and 1 280 bytes. At 2 560 bytes
the release tree's binary splits its runs between about 3 030 and 3 300 ms, over either image (two
of five runs over its own, four over M8.0's), where M8.0's binary reads 3 037–3 080 over both: a
placement of the release tree's binary at that size — the kind E.2 names — that M8.0's does not
have. At 1 280 bytes the first session's three runs were each marked at one reading (5.3 / 13.2, 5.6
/ 4.9, 4.1 / 12.2 %) and are left out; their medians agree with Hold 5's (M8.0 3 052–3 066 ms, the
release tree 3 022–3 052, the release tree over M8.0's image 3 006–3 031, e4b4bfb 3 442–3 454).

**The owned loops** (`tx_costs`' `rollback`, outside an attempt: "Transaction tracking" below), ns a
loop iteration, the release tree's in the same runs in parentheses: `a at: i` 267 (270; P1.3 274),
`a at: i put: k` first in an attempt's loop 309 (312; P1.3 313.7) and repeated 310 (309; P1.3
308.7). The barrier's per-access cost on owned storage, `tm_costs`' heap accessors (in-process):
2.36 / 2.46 ns relaxed and 2.43 / 2.51 SeqCst for a read / write (the release tree's bench beside it
2.36 / 2.45 and 2.43 / 2.60), the loop alone 2.19.

**The miss rate of the barrier's caches** (E.4 a): M8.0's measuring build (`cargo build --release
--features barrier-stats -p manytalk` over 9e0b819's tree, in a target directory of its own), its
report (`MANYTALK_BARRIER_STATS`) over the workloads P1.3 counted — the suite under each executor,
G.5's program (10 µs bodies) outside a transaction on 15 and on one worker and inside one on 15, the
stage-6 soak's selection over seeds 1..20 (`manytalk test --parallel --seeds 1..20` with the gate's
40 filters) —, at the end of Hold 7, 06:03–06:05, under the lock and without waiting for quiet
readings (counts do not depend on the machine's load); P1.4's release tree's in parentheses where
its section counted the row:

| workload | accesses | decided by the tag | probes of the read and write sets | misses, % of the probes | first use | after a flush | **collisions** | third set: hits / refills | never cached | refused | flushes | **collision rate** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the suite, reference executor (1606 tests) | 120 707 664 (120 697 345) | 20 967 691 | 99 739 973 | 47 394 (0.048 %) | 9 004 | 5 015 | **16** (16) | 30 167 / 846 | 2 231 | 115 | 19 955 | **0.000 016 %** |
| the suite, parallel executor (15 workers) | 120 859 326 (120 843 933) | 21 127 968 | 99 731 358 | 28 564 (0.029 %) | 9 167 | 5 941 | **34** (39) | 10 225 / 850 | 2 231 | 116 | 23 019 | **0.000 034 %** |
| G.5's program, 15 workers | 200 151 | 100 031 | 100 120 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 16 | **0** |
| G.5's program, one worker | 200 191 | 100 034 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 2 | **0** |
| G.5's program inside one transaction, 15 workers | 200 179 | 100 034 | 100 145 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 487 | **0** |
| the stage-6 soak's selection, seeds 1..20 (931 tests) | 130 953 856 (131 108 505) | 26 860 412 | 104 093 444 | 443 882 (0.426 %) | 116 093 | 66 289 | **838** (865) | 197 111 / 16 891 | 44 622 | 2 038 | 411 703 | **0.000 81 %** |

No way forgot a tag (`forgotten` 0), so every collision is counted. The reference executor's count,
the deterministic one, is the release tree's within 0.01 % (10 319 more protected accesses of 120.7
million: M8.0's corpus), its 16 collisions and its misses' kinds the same; the parallel executor's
counts vary from run to run. **The highest rate is the soak's, 838 collisions in 104.1 million
probes, 0.000 81 %** (P1.4 0.000 83 %), six hundred times under E.4 (a)'s 0.5 %: the placement stays
as decided. The soak's other misses come to 0.43 % of its probes (P1.4 0.43 %). The barrier's
`GUARDED` test, which M8.0 added, is a constant of the access mode that the compiler removes from
`Plain`'s and the attempt's instantiations (M8.0's notes): it adds no probe and no miss, and on the
`Plain` loop above no time.

### Transaction tracking: rollback and conflict detection (ADR-019 D.9: `tx_costs`, `tm_costs`)

**Rollback coverage and conflict detection at the image level** (`tx_costs --runs 5 --only
rollback,detection,failures --build m80=… --build rel=… --fi-manytalk <M8.0's fault-injection
build> --fi-image <its image>`, the two builds alternating round by round; Hold 4, 18:31–18:34, its
second run: `rollback` 3.9 / 3.1, `detection` 3.6 / 3.6, `failures` 3.5 / 3.8 %; the first run
marked at one section and left out): the loops outside and inside `Transaction atomic:` in ms, and
the ns an operation adds inside, less the empty transaction's share; P1.3's candidate's added cost
in the last column.

| operation | M8.0: outside / inside, ms | added, ns | the release tree: outside / inside, ms | added, ns | P1.3: added, ns |
|---|---:|---:|---:|---:|---:|
| an empty transaction (400 000 attempts; ns per attempt) | 51 / 391 | 850.0 | 53 / 394 | 852.5 | 837.5 |
| an owned write, first in the attempt (3 000 attempts × 1 000) | 926 / 974 | 15.2 | 936 / 995 | 18.8 | 13.5 |
| an owned write, repeated (the undo filter's hit) | 929 / 951 | 6.5 | 926 / 957 | 9.5 | 8.2 |
| an owned read | 801 / 845 | 13.8 | 809 / 863 | 17.2 | 10.8 |
| a `SharedStorage` read, `s at: i` (2 000 × 1 000) | 402 / 441 | 18.7 | 409 / 448 | 18.7 | 17.7 |
| a `SharedStorage` write, its share of a commit of 1 000 | 624 / 661 | 17.7 | 633 / 673 | 19.2 | 15.2 |
| a `var` class variable read in a class method | 592 / 621 | 13.7 | 596 / 629 | 15.7 | 15.7 |
| a `var` class variable write, rewritten and committed | 638 / 652 | 6.2 | 639 / 663 | 11.2 | 10.2 |
| a class-side `var` slot read, a stripe | 607 / 634 | 12.7 | 606 / 639 | 15.7 | 14.7 |
| a class-side `var` slot write, rewritten and committed | 742 / 758 | 7.2 | 742 / 765 | 10.7 | 8.2 |

**An empty transaction costs 0.85 µs on both trees** (P1.3 0.84). The operations' loops run within
1.7 % of the release tree's outside an attempt and 0.6 to 2.1 % faster inside one, so the costs an
attempt adds read 0 to 5 ns lower on M8.0 — about the 2–3 ns these differences of one-second loops
carry (P1.3), and on M8.0's side: nothing M8.0 added around the attempt (the `GUARDED` test,
`run_for`'s arms) shows as a cost.

**Conflict detection on the real heap** (`tm_costs`, in-process: e773b04's bench over 9e0b819's
crates, Hold 5, 04:09–04:11, every section quiet: `ordinary` 3.8 / 3.9, `transactional` 4.5 / 3.8,
`readers` 4.4 / 4.3, `false-sharing` 4.7 / 4.8, `fixtures` 3.7 / 3.9 %, its two earlier runs each
marked at one section and left out; the release tree's own bench with `--only
ordinary,transactional` right after it, 04:11, 3.2 / 4.0 and 4.5 / 4.0 %): ns, the release tree's
in parentheses, then P1.3's candidate's.

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an ordinary read (`plain_read`) | 15.92 (15.90; 16.74) | 4.91 (4.95; 5.46) | 5.52 (5.66; 5.45) |
| an ordinary write (`plain_write`) | 19.30 (19.71; 19.32) | 7.38 (6.76; 7.38) | 7.75 (7.36; 7.35) |
| an attempt's begin and read-only commit | 4.25 (4.18; 4.36) | 4.31 (4.28; 4.95) | 4.36 (4.27; 4.27) |
| a read with its read-set entry (64 per attempt) | 20.31 (20.27; 20.20) | 13.21 (13.56; 13.14) | 11.71 (11.37; 11.41) |
| a re-read of a recorded location | 20.14 (20.48; 19.98) | 9.90 (10.07; 9.83) | 10.21 (10.15; 10.13) |
| a redo write (8 per attempt) | 11.55 (12.10; 11.60) | 6.41 (6.15; 6.10) | 7.28 (7.43; 7.11) |
| a redo write (64 per attempt) | 12.16 (12.31; 12.42) | 10.42 (10.21; 10.02) | 12.39 (12.57; 12.21) |
| a rewrite of a buffered location | 8.94 (9.60; 9.33) | 4.53 (4.53; 4.54) | 5.08 (5.30; 5.08) |
| a commit of one written location | 16.10 (16.70; 16.87) | 12.74 (12.80; 12.71) | 13.08 (13.06; 13.09) |
| the same without the tick | 14.75 (14.80; 14.58) | 10.99 (11.00; 11.20) | 11.59 (11.63; 11.46) |
| a commit, per further written location | 14.11 (13.77; 13.25) | 10.32 (10.47; 9.79) | 9.61 (9.06; 9.74) |
| a commit, per read location validated | 2.64 (3.36; 3.33) | 3.12 (3.84; 3.62) | 2.17 (2.08; 2.05) |
| a read-version extension at a read set of 1 / 8 / 64 | 8.25 / 23.35 / 219.07 (9.82 / 26.92 / 214.19) | 7.50 / 27.80 / 211.14 (8.41 / 28.85 / 158.67) | 4.60 / 20.59 / 108.24 (4.68 / 16.96 / 131.98) |

**Unchanged**: every row within 0.75 ns of the release tree's in the same session but the
read-version extensions, which spread as P1.3 found them (1.6 ns at a read set of 1, 3.6 at 8, up to
a third at 64), and within 0.9 ns of P1.3's but those: a transactional read with its read-set entry
13.2 ns a binding and 11.7 a stripe, an ordinary one 4.9 and 5.5 (P1.3 13.1, 11.4; 5.5, 5.5). The
heap's accessors 2.36 / 2.46 ns relaxed and 2.43 / 2.51 SeqCst (read / write), the loop alone 2.19.
**Reads at 1, 4 and 16 threads** (`readers`), ns per read per thread, P1.3's in parentheses: 1 000
bindings' `VALUE` 3.49 / 4.05 / 17.21 and 6.88 with 16 readers of one location (3.49 / 4.19 / 17.33,
6.76); `var` bindings 5.65 / 6.84 / 24.09, 10.37 (5.66 / 6.77 / 24.31, 9.93); stripes 6.18 / 6.33 /
12.24, 11.73 (6.19 / 6.33 / 12.04, 11.17); cells 16.60 / 16.79 / 30.94, 29.13 (16.52 / 16.79 /
29.74, 29.25). **The false-sharing probe**: neighbouring `var` bindings 5.2, 37.4, 41.4, 83.1 and
105.7 ns per write at 1, 2, 4, 8 and 15 writers (P1.3 5.2, 30.9, 35.0, 82.8, 106.8), on lines of
their own 5.2 to 9.2; one class's neighbouring class-side slots 5.7 to 1 549.8 (5.8 to 1 533.1),
separate objects 5.7 to 10.1; the kernel image's fixtures 5.8 → 46.6 ns for three writers of
`TransactionRegionZeroBindings` (5.6 → 45.9) and 6.2 → 108.7 for `TransactionRegionZeroClassSide`'s
slots (6.1 → 106.6).

### Speculative bookkeeping (ADR-020 Q.1: `family_costs`)

`family_costs --runs 5` on M8.0 (e773b04's bench, 9e0b819's `manytalk` over its image): `--only
layers,members` (Hold 6, 04:42, 4.1 / 4.9 and 3.9 / 4.1 %), `--only reads` (Hold 6, 04:45, its
second run, 3.9 / 3.5 %; the first marked at one reading), `--only parks --parks-members 2000,10000`
(Hold 6, 04:47, 3.4 / 3.6 %) and `--only acceptor,witness,heap` (Hold 5, 04:19, its second run: 3.5
/ 4.3, 3.6 / 3.1, 3.3 / 3.8 %; the first marked at two sections), against P1.3's candidate (P1.4
carried its rows over):

| measurement | M8.0 | P1.3's candidate |
|---|---:|---:|
| an empty `atomicNested:` layer over the block, ns | 770 | 755 |
| a flattened `atomic:` inside the attempt over the block, ns | 520 | 515 |
| a layer's undo-logged write, its merge included / the attempt's own / a discarded layer's, ns per entry | 50.5 / 48.5 / 46.0 | 51.5 / 44.0 / 47.0 |
| a member's overhead, empty body, one worker: M4 / window 0 / window 16, µs | 0.39 / 0.85 / 0.89 | 0.38 / 0.80 / 0.81 |
| the same on the reference executor, µs | 0.66 / 1.92 / 1.65 | 0.64 / 1.78 / 1.56 |
| 2 000 000 reads over eight environment sizes: ordinary / outer attempt / own redo / D / P / base, ms | 430 / 442 / 413 / 424 / 424 / 461 | 436 / 443 / 415 / 427 / 428 / 465 |
| an establishment: empty / 16 reads / 256 reads, ns | 10.6 / 181.0 / 1 626.2 | 12.3 / 164.7 / 1 611.7 |
| an establishment: 16 / 256 redo entries, ns | 67.6 / 888.6 | 67.3 / 869.9 |
| an establishment: 16 / 256 undo entries, ns | 24.6 / 631.1 | 23.7 / 577.4 |
| an establishment: 16 / 256 verdict entries, ns | 29.1 / 266.3 | 20.9 / 257.6 |
| a candidate's 16 / 256 reads with their datums, ns | 347.5 / 3 036.5 | 336.5 / 3 070.5 |
| R_est's deduplication, 1 / 16 / 2 000 members per input, ns | 163.4 / 116.0 / 111.6 | 164.5 / 116.9 / 113.4 |
| the fold of 16 / 256 / 4 096 members, µs | 2.00 / 24.54 / 251.00 | 2.04 / 24.71 / 252.38 |
| a family extension, 0+0 / 64+0 / 0+64 / 512+512 / 4 096+4 096 retained reads, ns | 9.2 / 222.7 / 201.6 / 3 195.1 / 25 985.4 | 9.1 / 223.2 / 202.6 / 3 209.7 / 25 605.5 |
| the witness: a verdict entry recorded / dropped, ns | 5.38 / 4.21 | 5.48 / 4.45 |
| the witness: a datum recorded / dropped; D.2's item 3 / item 2 per entry, ns | 3.37 / 2.24; 0.57 / 2.75 | 3.32 / 2.24; 0.54 / 2.75 |
| a relabel after 1 000 / 10 000 / 100 000 members, in order / interleaved, ns | 42.8 / 39.8 / 30.7; 41.4 / 37.4 / 37.5 | 30.9 / 28.7 / 26.4; 39.8 / 35.4 / 36.2 |
| a discard of one chunk, ns | 24.4 | 23.6 |
| a member's first chunk, words used of / unused (G.5's bodies) | 26 of 32 / 6 | 26 of 32 / 6 |

**Candidates parked at a preceding position's grant** (`parks`): ms for the four operations,
alternating run by run, and per member the parks' cost and the two denials under window 0; P1.3's
in parentheses.

| members | workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | the parks, µs per member | the predecessor's denial (window 0), µs per member | the successor's denial (window 0), µs per member |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 000 | 1 | 42 | 74 | 63 | 63 | 16.0 (15.0) | 21.0 (20.0) | 31.5 (30.0) |
| | 15 | 56 | 76 | 78 | 61 | 18.5 (17.5) | 28.0 (26.5) | 39.0 (37.5) |
| 10 000 | 1 | 588 | 1 392 | 1 143 | 1 136 | 81.1 (79.2) | 58.8 (57.0) | 114.3 (111.1) |
| | 15 | 687 | 1 351 | 1 242 | 915 | 99.1 (89.9) | 68.7 (67.6) | 124.2 (121.4) |

The in-process rows — the establishment, the fold, the extensions, the witness, the heap's share,
code M8.0 leaves alone — run in another binary than P1.3's: e773b04's `family_costs`, which carries
the warm table's code (this slice's), so their layout differs as well as their tree. Most read
P1.3's within 4 %; the rows that do not are short or known to move with the layout: an empty
establishment 10.6 ns against 12.3, 16 reads' 181.0 against 164.7, 16 verdict entries' 29.1 against
20.9, 256 undo entries' 631 against 577 (+9 %), and the in-order relabels at 1 000 and 10 000
members, 42.8 and 39.8 ns against 30.9 and 28.7 — the row P1.3 met at 40 ns over two of its sizes
and A11.5 at 31 and 43 ns in two sessions of one binary. The read path, through `manytalk run`, is
P1.3's within 1.5 %. `parks` keeps the growth P1.2 located — a park and a denial cost time
proportional to the family's size, every access walking the family's grants (slice A12.2's, ADR-022
J row 4) — and reads 1 to 6 % above P1.3's rows, the parks on 15 workers at 10 000 members 10 %.

**A member's overhead beside the release tree** (`family_costs --runs 5 --only members`, the same
bench with M8.0's binary and image and with the release tree's, alternating invocation by
invocation; Hold 7, 05:22–05:25: M8.0 4.0 / 4.8 and 3.6 / 4.6 %, the release tree 3.8 / 4.7 %, its
second invocation marked three times — 5.0 / 3.2, 4.7 / 7.2, 8.9 / 4.8 % —, run in Hold 8 after a
fourth M8.0 invocation: 06:16, M8.0 4.1 / 4.1 % at its third try, the release tree 3.8 / 3.6 %), µs
per invocation of an empty body, K = 200 000:

| executor | operation | M8.0: Hold 6 / Hold 7, twice / Hold 8 | the release tree: Hold 7 / Hold 8 |
|---|---|---:|---:|
| one parallel worker | M4's invocation, outside a transaction | 0.39 / 0.39 / 0.39 / 0.37 | 0.39 / 0.38 |
| | members inside `Transaction atomic:`, window 0 | 0.85 / 0.90 / 0.88 / 0.83 | 0.85 / 0.82 |
| | the same, window 16 | 0.89 / 0.94 / 0.89 / 0.90 | 0.85 / 0.83 |
| the reference executor | M4's invocation | 0.66 / 0.65 / 0.65 / 0.64 | 0.65 / 0.64 |
| | members, window 0 | 1.92 / 1.92 / 1.88 / 1.87 | 1.88 / 1.85 |
| | members, window 16 | 1.65 / 1.65 / 1.62 / 1.60 | 1.57 / 1.59 |

**A member inside a transaction costs about 0.05 µs more on M8.0 than on the release tree**: under
window 16 0.89 to 0.94 µs against 0.83 and 0.85 on one worker, 1.60 to 1.65 against 1.57 and 1.59 on
the reference executor; under window 0 0.83 to 0.90 against 0.82 and 0.85, 1.87 to 1.92 against 1.85
and 1.88, the ranges touching. M4's invocation — the same child outside a transaction — costs the
release tree's (0.37 to 0.39 µs against 0.38 and 0.39), so the difference is something M8.0 does
once a member inside a transaction, not once an instruction; not located further (the slice changes
no runtime code and took no profile). It is about 6 % of a member's overhead and 0.5 % of a 10 µs
body: the checks' operations inside a transaction take the release tree's milliseconds (above).

### Conflict recovery (ADR-019 B.6, D.8; ADR-020 E: `tx_costs`, `commit_clock`, `family_costs`)

**An internal retry** (`tx_costs --only retry`, in-process over 9e0b819's crates; Hold 5, 04:07,
4.2 / 4.7 %; Hold 4's three runs, each marked at one reading, read the same), µs, P1.3's in
parentheses: rollback 0.12 (0.12) with 1 undo entry, 0.38 (0.38) with 101, 2.42 (2.42) with 1 001,
22.92 (23.08) with 10 001, 0.12 (0.12) whatever was allocated (8 KiB to 1 MiB), 0.25 (0.25) with
1 000 cells read and written; re-entry 0.79–0.92 (0.79–0.92), 64 backoff yields: **a retry costs
0.12 µs plus 2.3 ns per undo entry replayed**, as in P1.3.

**D.8's workload** (`commit_clock`, the TM alone over 9e0b819's crates, e773b04's bench; Hold 5,
04:11–04:17, three runs: the cells' ages in blocks quiet in the first and the third, 4.4 / 3.1 and
4.6 / 3.3 %, the stripes' in the third, 4.2 / 4.4 %; the cells' one id per attempt marked in all
three — 5.3 % closing, 9.7 / 19.2, 5.1 % opening, macOS's Biome daemons at about three-quarters of
a core — and run alone at the head of Hold 6, `--kinds cell --ids per-attempt`, quiet at its third
try, 04:42, 3.6 / 4.0 %): M commits per second, the third run's (and Hold 6's), P1.3's in
parentheses.

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| cells, disjoint | 1 | 2.96 (3.10) | 2.97 (3.06) | 1.00 | 0 / 0.141 |
| cells, disjoint | 15 | 13.23 (13.36) | 29.85 (33.33) | **2.26** (2.49) | 0 / 0.053 |
| cells, 1 024 | 15 | 8.67 (8.67) | 10.82 (10.87) | 1.25 | 0.345 / 0.523, **+51 %** (0.359 / 0.535, +49 %) |
| cells, 64 | 15 | 1.43 (1.44) | 1.63 (1.63) | 1.14 | 4.335 / 5.398 (4.391 / 5.425) |
| cells, one id per attempt, disjoint | 15 | 12.58 (12.72) | 15.89 (16.11) | 1.26 | 0 / 0.039 |
| cells, one id per attempt, 1 024 | 15 | 8.44 (8.50) | 10.14 (10.04) | 1.20 | 0.341 / 0.485 (0.324 / 0.470) |
| stripes, disjoint | 1 | 4.86 (4.90) | 4.82 (4.83) | 0.99 | 0 / 0.141 |
| stripes, disjoint | 15 | 12.96 (12.91) | 33.52 (40.08) | 2.59 (3.10) | 0.003 / 0.060 |
| stripes, 1 024 | 15 | 7.45 (7.67) | 9.15 (9.41) | 1.23 | 0.316 / 0.492 (0.306 / 0.486) |

**D.8's rule decides as before: the tick stays** — no-tick more than doubles the disjoint commits at
15 workers (×2.26; the first run ×2.39, 13.32 against 31.86 M/s), but raises aborts plus extensions
by 51 % on the 1 024-location mix (the first run +50 %, 0.356 / 0.534), where the rule allows 20 %.
The rates with the tick are P1.3's within 3 % but one worker's over cells (2.96 M/s against 3.10,
−4.5 %; the TM's commit itself, `tm_costs` above, 16.10 ns on M8.0 against 16.70 on the release tree
in one session); the no-tick disjoint rates at 15 workers, bound by the cores' traffic alone, move
from run to run (cells 29.85 and 31.86 M/s in two runs of this hold, P1.3 33.33). The wasted work
per commit (D.9) is unchanged: on 1 024 cells at 15 workers 1.65 reads and 0.78 writes of aborted
attempts with the tick, on 64 cells 24.5 and 9.7 (P1.3 1.71 and 0.81, 24.8 and 9.8).

**Closed children** (`family_costs --runs 5 --only recovery` and `--only conflict` on M8.0, Hold 5,
04:17 and 04:16, 4.4 / 4.5 and 4.7 / 3.3 %), against P1.3's candidate: under window 16 on the
section's one worker, members of 0 and 16 redo entries never re-execute (20 000 executions for
20 000 members); 256 redo entries re-execute 19 999 of 20 000 members, **86.4 µs a re-execution**
beyond window 0 (P1.3 85.8); a doom costs the work it discards and nothing measurable beyond it, −5
to 19 ms with 0 and 64 redo entries (P1.3 −5 to 7). Under full conflict — 50 000 bodies of 10 µs
each incrementing one counter, the inline loop 473–484 ms — window 0 runs at 0.83, 0.82, 0.83, 0.82
and 0.84× on 1, 2, 4, 8 and 15 workers (P1.3 0.81, 0.83, 0.83, 0.83, 0.85×) and window 16 at 0.82,
0.66, 0.56, 0.50 and 0.48× (0.83, 0.69, 0.56, 0.50, 0.48×); an invocation on one worker 1.92 µs
under window 0 and 2.12 under window 16. Every candidate's datum of the counter is contradicted, so
the window never beats serial readiness there (ADR-020 J.2), as before.

### Fallback progress

Not applicable to this baseline: it is measured with the flag off, and restricted Level 0 is
disabled unless `--level0` asks for it (ADR-021 A.2; ADR-022 A.2) — on 9e0b819 its mechanism is a
skeleton and nothing speculates. What the flag costs when nothing is taken is the next section's
`idle` row.

### Result and failure publication (ADR-019 L.3–L.7: `tx_costs`' failures; children: `sched_costs`)

**A failure across a transaction's boundary** (`tx_costs`' `failures`, the command of "Transaction
tracking", Hold 4, 18:33, 3.5 / 3.8 %; the reserved failure with M8.0's fault-injection build): µs
per failure, 20 000 failures per loop, the two builds alternating round by round; P1.3's candidate
beside them.

| failure | M8.0: outside / inside | added beyond the empty transaction | the release tree: outside / inside | added | P1.3: added |
|---|---:|---:|---:|---:|---:|
| `Error signal: 'boundary'` (typed) | 1.60 / 16.70 | **14.25** | 1.55 / 16.50 | 14.10 | 14.11 |
| `ConformancePayloadFailure`, 0 / 64 / 1 024 elements | | 14.75 / 16.85 / 29.05 | | 14.70 / 16.75 / 29.05 | 14.71 / 16.81 / 29.06 |
| the reserved failure (L.7), against the same abort under a governor that never fires | 17.15 / 15.20 | −1.95 | — | — | −1.90 |

An exported failure costs 14.25 µs at the boundary on M8.0 and 14.10 on the release tree in the same
runs (P1.3 14.11), its size 14 ns per element of a bounded sequence, and the reserved failure
1.95 µs less than a normal export: unchanged.

**An independent child's result or failure**, observed (`sched_costs --runs 5 --only publication` on
M8.0, Hold 6, 04:54, 3.2 / 3.7 %): 20 000 round trips on one parallel worker, each creating the
child, running it, settling it and observing it; medians of 5, the rows alternating; P1.3's in
parentheses.

| publication | µs per round trip | beyond the plain future's, µs |
|---|---:|---:|
| a SmallInteger through `value`, `([ i ] future) value` | 1.90 (1.80) | — |
| the same through `awaitOutcome` (an `Outcome` as data) | 1.95 (1.85) | 0.05 (0.05) |
| a value validated for repeated sharing, `([ i -> 2 ] future) value` | 3.00 (2.85) | 1.10 (1.05) |
| a transfer result and its claim (`TransferResult build:`, the unit escrowed, `claim`) | 14.55 (13.95) | 12.65 (12.15) |
| a failed future's typed reconstruction (`Error signal:`, handled around `value`) | 8.80 (8.30) | **6.90** (6.50) |
| the same failure as data (`awaitOutcome`) | 7.40 (6.85) | 5.50 (5.05) |
| `ConformancePayloadFailure` with a bounded sequence of 64 elements, typed | 12.95 (12.15) | 11.05 (10.35) |

The shape is P1.3's — a failure's export at the child's boundary and its description about 5.5 µs,
its typed reconstruction 1.4 µs more, 64 elements of payload 4.2 µs more —, every round trip 4 to
8 % above P1.3's across sessions. **Beside the release tree in one hold** (Hold 7, 05:30–05:33, the
same bench with each binary and image, twice each, alternating invocation by invocation: M8.0 4.0 /
4.2 and 4.1 / 3.4 %, each at its second try, the release tree 3.3 / 3.3 and 3.5 / 3.1 %), every
round trip reads the release tree's within 0.3 µs — a plain future 1.85 µs on both against 1.90 and
1.85, a typed failure 8.65 and 8.65 against 8.60 and 8.70, a transfer claim 14.50 and 14.35 against
14.50 and 14.40 —: the session's, not M8.0's.

### Garbage collection (§29.1, D31: `gc_costs`)

`gc_costs --runs 5` on M8.0 (e773b04's bench, 9e0b819's `manytalk` over its image; Hold 7): `--only
heap` (05:33, 4.6 / 3.2 %), `roots` (05:35, 3.7 / 4.3 %), `rate` (05:36, its second run, 3.9 /
3.7 %; the first marked), `serial` (05:37, 3.6 / 3.8 %), `burst` (05:38, its second run, 3.4 /
4.2 %; the first marked) and `--runs 1 --only soak` (05:38, 4.3 / 3.9 %); P1.4's release tree's in
parentheses where its section re-checked the row (`heap`, `roots`, `soak`), P1.3's candidate's
elsewhere.

**Pauses over live heaps** (`heap`: a graph of 144-byte objects held by the invoker, one collection
forced to settle it, then R forced and timed; medians of 5, the worker counts alternating; ms per
forced collection):

| graph | objects | 1 worker, ms | 4 workers, ms | 15 workers, ms | live after, MB | ms per MB live | roots visited, 1 / 4 / 15 workers |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 MB | 73 000 | 6.70 (6.60) | 6.80 (6.75) | 6.90 (6.85) | 21.5 | 0.31–0.32 | 2 344 / 2 446 / 2 820 |
| 100 MB | 729 000 | 38.7 (38.4) | 39.5 (38.9) | 39.5 (39.3) | 117.0 | 0.33–0.34 | |
| 1 GB | 7 282 000 | 355.8 (351.8) | 361.6 (361.0) | 378.8 (363.4) | 1 067.5 | 0.33–0.35 | |

**0.31 to 0.35 ms of pause per MB live**, within 1.5 % of the release tree's rows in P1.4's section
but the 1 GB collection on 15 workers, +4 % across sessions; the same live heaps after the
collections and the same roots visited.

**Pauses against the root set** (`roots`, in-process on the booted image under the reference
executor, each kind grown to a burst's peak and released; pauses the mean of 5 forced collections):

| kind (records at the peak) | pause at the base / the peak / after the release, ms | ms per 10⁴ roots | the traces after the release beyond the base, µs |
|---|---:|---:|---:|
| children, futures parked on a gate (10 000) | 3.34 / 5.12 / 3.35 (3.41 / 5.24 / 3.52) | 0.08 (0.09) | 0.2 (0.2) |
| endpoints, pending `TransferReceiver`s (10 000) | 3.18 / 3.44 / 3.14 (3.28 / 3.57 / 3.28) | 0.09 (0.10) | 0.1 (0.3) |
| leases and grants, forks under a read-only borrow (10 000) | 3.21 / 5.70 / 3.17 (3.31 / 5.80 / 3.24) | 0.11 (0.11) | 0.5 (0.5) |
| actors, idle, then closed (4 000) | 3.14 / 3.36 / 3.31 (3.28 / 3.47 / 3.32) | 0.09 (0.08) | **1.5** (1.6) |
| regions, explicit `OwnedRegion`s (10 000) | 3.43 / 3.83 / 3.20 (3.31 / 3.87 / 3.26) | 0.40 (0.56) | 0.6 (0.7) |

Live records cost the pause what they cost on the release tree — 10 000 live obligations 0.2 to
2.5 ms —, and **the roots that follow a peak** at most 1.5 µs after the release (the actor table's
walk to its high-water mark), 0.05 % of a pause: E.4 (g)'s outcome stands.

**Collections against the allocation rate** (`rate`: G.5's 10 µs bodies, K = 100 000, each
allocating 16 Arrays of 16 slots, 220 MB per operation; medians of 3), P1.3's in parentheses:

| bodies | workers | elapsed, ms | collections | allocated, MB/s | the pauses' share |
|---|---:|---:|---:|---:|---:|
| allocating callbacks | 1 | 1 459 (1 449) | 8 | 151 | 2.0 % (2.0 %) |
| | 4 | 400 (406) | 8 | 549 | 7.6 % (7.4 %) |
| | 8 | 219 (222) | 5 | 1 003 | 8.7 % (8.7 %) |
| | 15 | 141 (144) | 4 | 1 558 | **10.9 %** (10.7 %) |
| allocating futures | 1 | 1 719 (1 721) | 9 | 128 | 1.8 % (1.8 %) |
| | 4 | 515 (515) | 9 | 427 | 6.1 % (6.1 %) |
| | 15 | 506 (504) | 9 | 434 | 6.3 % (6.3 %) |

**The pauses' share of G.5's run** (`serial`: G.5's program verbatim, compute-only callbacks;
medians of 3, the rows alternating): one collection during the 10 µs operation, a pause of 4.1 to
4.6 ms over a live heap of 12.5 MB — 0.40 % of the operation on one worker, 1.73 % on four, **4.65 %
on 15** (P1.3 0.43, 1.60, 4.77 %) —; 9.21 % of the 1 µs operation on 15 workers (9.41 %); none
during the 100 µs one.

**The collection after a burst of G.5's members** (`burst`; E.4 g's row): inside one transaction on
15 workers the first collection after the operation pauses 3.61 ms and the next 3.50, a residue of
0.11 ms (P1.3 0.04), 3.2 % of the first pause; outside a transaction 0.06 (−0.01); on one worker
0.09 and 0.06 ms (0.08, 0.10) — under E.4 (g)'s 5 % in every row.

**The pauses' share of the stage-6 soak's selection** (`gc_costs --runs 1 --only soak`, 05:38, 4.3 /
3.9 %): one pass composed as P1.3's and P1.4's sections composed it — the 40 filters of
`scripts/stage6-gate.sh`, 111 test classes, one `manytalk run --workers 15` per class, every
selected test once as a `Task`, `RuntimeDiagnostics collections` read around each class's tests —:
925 tests (87 not succeeding here: skips and the plain build's injection tests) in 5.86 s of tests,
193 collections, 637.5 ms of pauses, 3.30 ms each — **10.9 % of the tests' time** (the release tree
in P1.4's section 10.7 %, 192 collections of 3.29 ms in 5.89 s).

### E.4's rows on M8.0: the ASCII kind, the subdivisions' batch, class-side objects

P1.3's E.4 decided its eight items and F.4 (the table of its section stands); this pass reads again
the rows two of them built and the one F.4 recorded, M8.0 and the release tree alternating run by
run where the bench takes two builds.

**E.4 (b), constant-time indexing of long strings** (`sched_costs --runs 5 --only strings --offsets
8 --build m80=… --build rel=…`, Hold 6, 05:01, its second run, 4.1 / 3.7 %; the first marked at its
closing reading, 17.6 %, macOS's Spotlight indexing): every row the median over eight word offsets
of its String, the rows and the builds alternating run by run, one worker; ns per call, P1.3's
candidate in the last column.

| string | send | characters | M8.0 | the release tree | P1.3 |
|---|---|---:|---:|---:|---:|
| ASCII (`a`) | `at:` | 16 | 186.9 | 190.7 | 188.8 |
| ASCII | `at:` | 1 024 | 178.3 | 179.3 | 178.3 |
| ASCII | `at:` | 16 384 | **177.4** | 178.3 | 178.3 |
| non-ASCII (`ä`) | `at:` | 16 | 210.8 | 212.7 | 212.7 |
| non-ASCII | `at:` | 1 024 | 858.3 | 888.8 | 831.6 |
| non-ASCII | `at:` | 16 384 | 10 986.3 | 10 253.9 | 10 559.1 |
| ASCII | `size` | 16 | 177.4 | 179.3 | 178.3 |
| ASCII | `size` | 1 024 | 166.9 | 168.8 | 167.8 |
| ASCII | `size` | 16 384 | **160.2** | 160.2 | 160.2 |
| non-ASCII | `size` | 16 | 190.7 | 193.6 | 193.6 |
| non-ASCII | `size` | 1 024 | 824.0 | 854.5 | 854.5 |
| non-ASCII | `size` | 16 384 | 11 047.4 | 11 413.6 | 11 230.5 |
| ASCII but the last (`ä` last) | `at:` | 16 384 | 242.2 | 240.3 | 238.4 |
| ASCII but the last | `size` | 16 384 | 4 516.6 | 4 516.6 | 4 394.5 |

**The prefix check's share of the ASCII loop at 16 K: −5.4 % on M8.0** ((177.4 − 186.9) / 177.4;
the release tree −7.0 % beside it, P1.3 −5.9 %): at most 10 %, as E.4 (b) asks after its build. The
non-ASCII rows decode their prefix as before (within 8 % of the release tree's either way, the
noise of rows decoding thousands of characters a call).

**E.4 (f), fresh subdivisions without the tables' write lock** (`sched_costs --runs 5 --only
subdivisions --build m80=… --build rel=…`, Hold 6, 05:06, 4.7 / 4.8 %): G.5's program (K = 100 000
bodies of L = 50) with compute-only callbacks and with callbacks that each allocate one small object
— the callback's first allocation, which takes its default lease's subdivision record from its
worker's batch —, medians of 3, the programs and the builds alternating run by run; each program's
speed-up over its own inline loop.

| workers | M8.0: compute-only (inline / elapsed, ms), allocating | share | the release tree: compute-only, allocating | share |
|---:|---|---:|---|---:|
| 1 | 0.96× (959 / 998), 0.95× (1 074 / 1 132) | 98.7 % | 0.93× (983 / 1 059), 0.98× (1 073 / 1 090) | 106.1 % |
| 2 | 1.88× (969 / 516), 1.77× (1 066 / 601) | 94.5 % | 1.89× (994 / 525), 1.88× (1 086 / 577) | 99.4 % |
| 4 | 3.61× (953 / 264), 3.51× (1 048 / 299) | 97.1 % | 3.63× (991 / 273), 3.59× (1 073 / 299) | 98.9 % |
| 8 | 6.62× (960 / 145), 6.32× (1 061 / 168) | 95.4 % | 6.77× (1 009 / 149), 6.53× (1 091 / 167) | 96.5 % |
| 15 | 9.96× (956 / 96), 9.67× (1 054 / 109) | **97.1 %** | 10.18× (998 / 98), 9.70× (1 067 / 110) | **95.3 %** |

**Allocating callbacks reach 97.1 % of compute-only callbacks' speed-up on 15 workers on M8.0**
(the release tree 95.3 % beside it; P1.3 95.1 and 98.5 % in two sessions): E.4 (f)'s 90 % holds.
Here too M8.0's inline loops run 2.5 to 5 % faster than the release tree's (956 against 998 ms on
15 workers), while on 15 workers both programs' operations take the release tree's milliseconds
within 2 (96 and 98, 109 and 110); on one and two workers, medians of 3 of one-second operations,
the two trees part by up to 6 % either way.

**F.4, shared allocation for class-side objects** (`sched_costs --runs 5 --only classSide` on M8.0,
Hold 6, 04:54, 3.6 / 4.9 %): the SmallInteger 42 read a million times through each form, one worker,
medians of 5, the rows alternating; ns per read beyond the loop's (132 ns with a literal), P1.3's
in parentheses where its section gives them: item 4, a slot of a shared region's object, **185**
(179); a `var` class variable through its class method 169, a class-side `var` slot 173; item 1, a
process-local value 268, a dynamic binding's default 130 (128); item 2, a bound write-once cell
267; item 3, a `SharedCache` lookup 1 564; a `SharedDictionary` read 1 646. The shared region still
costs 1.4× a dynamic binding's default (0.70× its speed), gains 8× over a `SharedCache` lookup and
1.4–1.5× over a process-local or write-once read — no 2× gain over items 1–3 —, so F.4's outcome
stands: **recorded, nothing adopted**.

### The tag budget's horizon and the soak's composition (E.4 h)

**The tags** (`sched_costs --runs 5 --only horizon` on M8.0, Hold 7, 05:41, 4.0 % before, 4.1 %
after; the budget read around the operation; medians of 5, the workloads alternating run by run;
P1.4's release tree in parentheses):

| workload | workers | operation, ms | tags issued | tags per second | horizon, hours |
|---|---:|---:|---:|---:|---:|
| G.5's program, 10 µs bodies, compute-only callbacks (K = 100 000) | 1 | 1 014 (1 012) | 0 | 0 | — |
| | 15 | 96 (100) | 0 | 0 | — |
| the same, each callback allocating one small object (E.4 f) | 1 | 1 137 (1 111) | 100 000 | 87 951 (90 009) | 13.6 (13.3) |
| | 15 | 114 (112) | 100 000 | 877 193 (892 857) | **1.4** (1.3) |
| ADR-011's futures demo, 10 µs bodies (100 000 futures in batches of 10 000) | 1 | 1 301 (1 278) | 0 | 0 | — |
| | 15 | 463 (455) | 0 | 0 | — |

Allocating callbacks exhaust a lineage in 1.4 hours on 15 workers and 13.6 on one, compute-only
callbacks and futures spend none: M8.0 issues tags as the release tree does (one a child that
allocates; the reissue of retired tags is slice WS-A12.3's, round 2). The stage-6 soak's selection,
composed as P1.3's and P1.4's sections composed it (the 40 filters of `scripts/stage6-gate.sh`, 111
test classes, a `manytalk run --workers 15` per class, every test a `Task`, three passes), issues
**8 432 tags per pass**, that is per seed (P1.4 8 432), 6 404 retired by the class's last reading.
`TaskSchedulingTest` (the selection's class 99 of 111, 9 tests) again did not complete in the
composition — a later pass waits on a checkpoint an earlier one arrived at, as in every pass since
pass 1 —: on M8.0 its `manytalk run` ended answering an unhandled `MessageNotUnderstood`, where
P1.4's release tree had not reached `run`'s step budget after 120 s (a run of it by hand on M8.0 had
not ended after 150 s and was stopped by its exact pid); its tests are not counted. The soak itself
runs the class's tests seed by seed, each in a process of its own, and passes them.

**The soak's own wall time** (`manytalk test --parallel --seeds 1..100` with the gate's filters,
each run from a quiet reading of its own; 931 tests in each run, 887 passing and the plain build's
44 injection tests skipped): M8.0 (Hold 7, 05:47, from a reading of 4.1 %, 4.2 % after) 196.9 s,
**1.97 s a seed**, the release tree right after it (05:50, 4.9 / 4.7 %) 198.9 s, 1.99 s a seed (P1.4
1.95 and 1.96 in two holds). At 8 432 tags a seed, 1.97 s a seed is 4 282 tags a second: **a
horizon of 279 hours, eleven and a half days of soaking** (P1.4 276 hours). The gate's 1 000 seeds
spend 8.4 million tags, 0.2 % of the budget.

**A browser session** is pass 1's (P1.3's section says why): 2.2 tags a second, decades.

**The known limits' sentence**, this pass's on M8.0: *an image lineage issues at most 2³² − 3 region
tags and reissues none before slice WS-A12.3 (D37, question 10); every child process that allocates
spends one, so parallel callbacks that each allocate exhaust a lineage in less than an hour and a
half on 15 workers (thirteen and a half hours on one), while compute-only callbacks and futures
spend none, the stage-6 soak about 8 400 a seed (eleven and a half days of soaking) and a browser
session about 130 a minute (decades).*

### What moved against P1.4, and why where it can be told

Read against P1.4's section — the release tree's checks, counts and collector's rows, P1.3's rows
for the rest, the same binary — and against the release tree run beside M8.0 in this pass's own
holds wherever a row moved across sessions:

1. **G.5's inline loops run 2.3 to 7.3 % faster on M8.0** than on the release tree, over three
   sizes of the environment, and its operations take the release tree's milliseconds within 3; the
   futures demo's and the subdivisions' inline loops alike (2.5 to 6 %). So every speed-up over an
   inline loop reads lower on M8.0 than on the release tree beside it, for its denominator alone:
   the checks 9.99×, 8.41× and 5.76× against 10.22×, 8.71× and 5.90× (P1.4's section 10.26×, 8.81×
   and 5.72×), every one holding with its margin. The move is the binary's code, not a stack offset
   (E.2): M8.0's `run_for` keeps its `Plain` arm and adds the skeleton modes out of line
   (35 680 bytes more), and in its layout G.5's arithmetic loop runs faster; not located further.
2. **C.1's `Plain` loop does not move**: 0.9, 1.5 and −0.5 % against the release tree at 0, 1 280
   and 2 560 bytes, 11.0 to 11.6 % below e4b4bfb — M8.0's dispatch test and the barrier's `GUARDED`
   test cost the dispatch-bound loop nothing measurable, the image nothing at all (each binary over
   the other's image within 1.5 %). At 2 560 bytes the release tree's binary splits its runs
   between about 3 030 and 3 300 ms; M8.0's does not.
3. **A member inside a transaction costs about 0.05 µs more on M8.0** than on the release tree
   in the same holds — under window 16 on both executors, under window 0 by less, the ranges
   touching —, while M4's invocation, the same child outside a transaction, costs the same: once a
   member, not once an instruction; not located further. About 6 % of a member's overhead, 0.5 % of
   a 10 µs body: the checks' operations do not show it.
4. **The round trips across sessions**: Hold 6 read the 15-worker round trips 4 to 7 % and the
   publications' 4 to 8 % above P1.3's; beside the release tree in the same holds both read the
   release tree's within 0.3 µs — the session's, not M8.0's.
5. **Unchanged**, within their noise of P1.3's or of the release tree's in the same runs: the
   transaction's costs at the image level and on the real heap (`tx_costs`, `tm_costs`), the retry,
   D.8's workload and its rule, the closed children's recovery and full conflict, the establishment
   and the witness in-process (the bench binary's layout aside: the relabels and a few short rows),
   the read path, the contexts, an exported failure, the ASCII kind (E.4 b), the subdivisions' batch
   (E.4 f), the class-side forms (F.4), the collector's pauses, roots and shares (the 1 GB
   collection on 15 workers +4 % across sessions), the tag budget's rates.
6. **The parks** read 1 to 10 % above P1.3's rows across sessions, their growth with the family's
   size unchanged — what slice A12.2's range index (ADR-022 J row 4) addresses, merged after
   9e0b819 and measured by A12.2 on its own base.

## ManyTalk 0.2: restricted Level 0 behind `--level0` (pass 1, the `idle` row on 9e0b819)

ADR-022 G.1's sibling section, slice WS-P2.1: restricted Level 0's numbers, the flag on against
the flag off, from `level0_costs` (G.1's seven sections; its options and programs in its module
documentation and ADR-022's notes of slice P2.1). Its heading does not name the §34.4 baseline, so
`tools/baseline_check.py` keeps reading the section above. **On M8.0's base nothing speculates**:
the `Level0` mode is a skeleton whose steps are `Plain`'s, so the `idle` row is the one row this
pass measures — the flag on with no candidate taken, which on this base is `run_for`'s `Level0` arm
against its `Plain` arm (D.6) —, and the bench's other sections ran once each to show what they
report on this base. Slice P2.2 fills the rest on the tree that speculates (WS-L1.1's mechanism,
merged after 9e0b819).

**Commit:** 9e0b819, M8.0's `manytalk` over its image (the section above's binaries and
conditions); e773b04's bench.

### The `idle` row (G.1, D.6; G.5's rule ii)

`level0_costs --runs 5 --only idle` (Hold 3, 17:10–17:16, the section 4.7 % before, 3.7 % after; its
first run, 17:03–17:10, marked at its opening reading, 6.1 %, agrees within half a point a row):
C.1's dispatch-bound loop under the reference executor — `tx_costs`' loop — verbatim, and with one
more send an iteration (`a at: i \\ 100 + 1 put: (probe … i)`) of a method of `Level0Bench` on an
instance of it: `rejected:` (`last := n. ^ n`), which the summary rejects (a managed store), and
`pure:` (`^ n`), `MAY_SPECULATE` and admitted (`NO_RECEIVER_READ`) but under the predictor's floor
(H.2: no loop, no send); the flag on and off alternating run by run, over three sizes of the
process's environment (`MT_PAD`), medians of 5.

| row | environment, bytes | flag off, ms | flag on, ms | on − off |
|---|---:|---:|---:|---:|
| C.1's `Plain` loop, `tx_costs`' verbatim | 0 | 3 042 | 3 062 | +0.66 % |
| | 1 280 | 3 043 | 3 064 | +0.69 % |
| | 2 560 | 3 050 | 3 076 | +0.85 % |
| the same loop over a method the summary rejects (`rejected:`) | 0 | 3 233 | 3 222 | −0.34 % |
| | 1 280 | 3 218 | 3 230 | +0.37 % |
| | 2 560 | 3 227 | 3 236 | +0.28 % |
| the same loop over a `MAY_SPECULATE` method under the floor (`pure:`) | 0 | 3 173 | 3 218 | +1.42 % |
| | 1 280 | 3 202 | 3 192 | −0.31 % |
| | 2 560 | 3 215 | 3 171 | −1.37 % |

The medians of the three sizes: **+0.69 %** (0.66 to 0.85 %) on the verbatim loop, **+0.28 %**
(−0.34 to +0.37 %) over the rejected method, **−0.31 %** (−1.37 to +1.42 %) over the pure one;
every candidate and attempt count 0. The marked first run read +0.20, +0.53 and +0.73 %. **The flag
costs nothing measurable when nothing is taken**: within G.5's rule ii (at most 2 %) at every size,
the verbatim loop's 0.7 % the dispatch's own — `run_for`'s `Level0` arm, the same steps as `Plain`'s
in another instantiation —, the other two within their runs' spread either way.

### The other sections on M8.0: what they report where nothing speculates

`level0_costs --runs 5 --only attempt,handoff,thrash,collect` (Hold 7, 05:55, its second run, every
section quiet: 3.9 / 4.2, 4.3 / 3.3, 4.2 / 3.8, 4.3 / 3.6 %; the first marked at `thrash`'s closing
reading, 5.3 %) and `level0_costs --quick --only kernels,corpus` (05:57, its second run: 4.1 / 4.9,
3.4 / 3.7 %; the first marked at `corpus`'s closing reading, 8.6 %), M8.0's binary over its image.
Every candidate, attempt and suppression count is 0, and every section says so under its table:

| section | rows | the time, flag on / flag off (`kernels` and `collect`: the speed-up, off / on) |
|---|---|---:|
| `attempt` | 200 000 sends of `one:` (about 1 µs, `MAY_SPECULATE`, a candidate by H.2) observed at once, on 1 and 15 workers | 0.99×, 0.99× (283 against 287 ms, 284 against 288) |
| `handoff` | 200 000 sends of `zero:` (a loop of no iteration) observed at once, 15 workers | 1.01× (81 against 80 ms) |
| `thrash` | 20 000 sends of `guarded:` (50 µs, then a class-side `var` slot), short prefix; 2 000 with a 500 µs prefix; 20 000 of `pure50:` observed at once; 15 workers | 0.98×, 0.99×, 0.99× (the thrash factor; nothing suppressed) |
| `kernels` (`--quick`: a sixteenth of the repetitions, three runs) | the n-way kernel for n = 2, 4, 8, bodies of 10, 100 and 1 000 µs, class and instance receivers, the reference executor and 1, 4, 8, 15 workers: 90 rows | speed-ups 0.92× to 1.09× |
| `collect` | 10 × `(1 to: 1000) collect: [ :x \| bench body: x ]` (100 µs bodies), 1 and 15 workers | 1.01×, 1.01× |
| `corpus` (`--quick`: the statement's package, the fixpoint of one package, two seeds, three composed classes) | the suite under each executor, the fixpoint, the soak's selection over seeds 1..2, wall times; the counts of the selection composed under the flag | 0.94×, 1.01×, 1.00×, 1.02×; every count 0 |

The kernels' summaries say what P2.2 will measure: `kernel4` itself is rejected (a managed store),
its sends of `f1:` … `f4:` — class-side over Integers and instance-side over Floats, each with a
loop — are `MAY_SPECULATE` candidates. Under the flag the suite and the soak's selection fail
exactly `StagedConformanceTest`'s two tests that assert the flag-off record
(`testLevelZeroHasNoEntryPoint`, `testTheImageCarriesTheStatement`), as the integrator's note at
M8.0's merge expected until slice WS-D8.1; every other outcome is the flag off's.

## ManyTalk 0.2: restricted Level 0 behind `--level0` (pass 2, every row of G.1 on c28a66e)

ADR-022 G.1–G.5 and H.2, slice WS-P2.2 (M8's round 2): every row of G.1 with the flag on against
the flag off on the tree that speculates — main c4cf6df, where slices WS-L1.1, WS-L1.2, WS-E9.2
and WS-D8.2 are merged and WS-L1.3's two levers were measured and reverted —, the predictor's
defaults set by the numbers (H.2), and the go/no-go table the owner decides on in round 3 (G.5).
Its heading does not name the §34.4 baseline, so `tools/baseline_check.py` keeps reading the
flag-off section above; the flag-off rows G.4 needs on this tree are here, the full baseline is
slice P2.3's on the release candidate. P2.1's section just above holds the flag's `idle` row on
M8.0's base, where nothing speculated. The go/no-go table follows the holds; the sections after
it give every row's numbers.

**Commit:** `c28a66e` — main c4cf6df merged into this slice's branch, which changes no runtime
code: its `manytalk` is c4cf6df's runtime. The bench is this slice's `level0_costs`, rebuilt from
the commit each table names: 5194744 in Hold 1, b36407f from Hold 2 on (the two defects below).

**Machine:** the release machine of P2.1's section — `hw.model` `Mac16,6`, an Apple M4 Max with 12
performance and 4 efficiency cores, 128 GB; macOS 27.2 (build 26B123); `rustc 1.99.1`; the release
profile `Cargo.toml` writes.

**The trees.** Every binary is a release build of a `git archive` of c28a66e in a directory of its
own, its sources and its target at paths of the same length — a binary embeds its sources' paths,
and a path's length alone moves C.1's loop by 0.5–1.4 % (WS-L1.3's notes) —, over the image it
built from its own corpus: **this tree** (`manytalk` SHA-256 `47ddf151…`, 6 005 664 bytes; its
image `a55d5c9c…`) and two **scratch builds, never merged**, from the same archive with one change
each, their images byte for byte this tree's: **`nosupzo`** (`level0_learn`'s zero-overlap lesson
off — `record.zero += 1` made `record.zero = 0` —, so that a method observed at once keeps being
attempted; `4ac0414e…`), for G.3's µs per attempt and per round trip only, and **`fullfst`**
(WS-L1.3's try 2 as its notes give it: an existing table swept after the process's checks and the
send inline at once when no slot is free, the later sweep removed; `556549d6…`), data for a later
decision of WS-L's. The flag-off rows compare P2.1's builds of the release tree (9b2c121), M8.0
(9e0b819) and e4b4bfb (C.1's base).

**Method** (G.2; ADR-021 E.2). The measuring lock in the integrator's windows, held by the scratch
`hold.py`: a quiet reading — total CPU, user + sys of the second sample of `top -l 2 -n 0 -s 2`,
below 5 % — before a hold's first command (at most 25 minutes' wait) and before every command (at
most 3 minutes'), at most 60 minutes a hold. The flag on and off alternate run by run in one binary,
the first of a pair alternating round by round; one warm-up of each, then the median of 5 (the
`idle` row's of 7). **Every timed run is bracketed** by a CPU reading before and after it — the
reading after a run is the next one's before (the bench's `Bracketer`, new in this slice) —, a run
read at 5 % or more is repeated once and, when both tries were, kept and marked; each command's
runs are counted in the holds table, every run's pair of readings is in the command's output
(`level0_costs` prints them under each table), and every ratio comes with its range over the paired
runs (round k's flag-off run against its flag-on run). Every candidate send stands in a method of
its own (the kernels' `kernelN`, the `attempt` row's `oneVia:`, …): a frame keeps an accepted slot
`Resolved` until it returns (D.5), so a candidate sent from a doit's own loop makes eight attempts
and then runs inline with the table full — what P2.1's `attempt`, `handoff` and `pure50:` rows
measured, and WS-L1.2's after them. Before its timed loop every doit waits, with candidacy off,
until the image's actors are idle: the `SystemChangeNotifier`'s turns that the doit's definition of
`Level0Bench` starts consider candidate sends of their own under the flag, and ran inside P2.1's
timed loops (a stray attempt a row in this slice's first smoke run).

| hold | the lock | the first quiet reading | commands: their times, timed runs (repeated, kept marked) and readings | bench |
|---|---|---|---|---|
| 1 | 2026-10-30 19:03:38–19:43:50 (40.2 min) | 19:04:29, 2.6 % | `kernels --bodies 100` 19:04:32–19:23:50: 300 runs (35, 31), 1.1–21.3 %; `idle --idle-runs 7 --idle-rows plain,rejected,pure` 19:23:52–19:37:51: 126 runs (13, 9), 1.3–13.3 %; `thrash` 19:37:53–19:42:09: 60 runs (9, 8), 1.1–18.5 %; `attempt,handoff` 19:42:11–19:43:50: 30 runs (1, 1), 1.1–14.6 % | 5194744 |
| 2 | 20:49:18–21:36:13 (46.9 min) | 20:49:20, 2.9 % | `kernels --bodies 100 --ways 8` 20:49:23–20:55:33: 100 runs (6, 5), 1.1–18.2 %; `attempt,handoff` on this tree, `nosupzo` and `fullfst` 20:55:38–21:00:11: 90 runs (7, 7), 1.1–15.3 %; `idle` on this tree and `fullfst`, all five rows 21:00:14–21:34:38: 300 runs (28, 24), 1.3–17.8 %; `collect` 21:34:47–21:36:13: 20 runs (1, 1), 1.9–6.6 % | b36407f |
| 3 | 22:17:03–23:02:50 (45.8 min) | 22:33:56, 3.3 %, after 17 minutes of another slice's workspace test run, begun at 22:17:00 while the lock was free | `corpus` 22:33:58–23:02:50: the commands 40 runs (4, 4), 2.0–15.1 %; the workloads 20 runs (1, 1), 2.1–8.0 % | b36407f |
| 4 | 23:46:43–00:45:12 (58.5 min) | 23:46:45, 3.6 % | `kernels --bodies 100 --ways 4,8 --executors 15 --pads 0,1280,2560` 23:46:47–23:55:46: 120 runs (39, 37), 2.9–28.4 %; `kernels --bodies 10,1000` 23:55:49–00:45:12: 600 runs (248, 226), 3.1–66.0 % — from about 00:15 WS-W2.2's debug builds and test runs inside the lock, beside `mediaanalysisd` | 435385f |
| 5 | 01:06:02–01:45:06 (39.1 min) | 01:06:04, 4.2 % — macOS's `mediaanalysisd` at about 60 % of a core throughout, the likely source of the marks | `family_costs --runs 3 --only scaling --warm` 01:06:06–01:11:07 (no section marked); the checks with the release tree 01:11:09–01:16:23; `tx_costs --only plain` at 0, 1 280 and 2 560 bytes 01:16:26–01:20:49; the 10 µs kernels on `nosupzo` 01:21:39–01:27:24; the suite's and the soak's per-test durations 01:27:26–01:40:30; `family_costs --only members` on three trees, twice, 01:40:32–01:45:06 — every run's readings in the commands' outputs, 1.1–24.8 % | 435385f |
| 6 | 03:16:23–03:51:52 (35.5 min) | 03:18:00, 4.8 % | the scratch builds `floor15` and `bkoff02` beside this tree: `kernels --bodies 1,10,100 --ways 4,8 --shapes class --executors 15` 03:18:02–03:31:59: 180 runs (20, 17), 1.4–17.1 %; `thrash --executors 15` 03:32:01–03:37:56: 90 runs (7, 6), 1.8–13.4 %; `idle --idle-rows plain --pads 0` 03:37:58–03:41:16: 30 runs (1, 1), 1.3–18.0 %; the suite's per-test durations under the parallel executor 03:41:19–03:51:52: 18 runs, 2.0–8.7 % | f1997780 |
| 7 | 03:56:29–04:32:20 (35.9 min) | 03:56:58, 3.0 % | the scratch build `l14-all` (WS-L1.4's patch eeb47be5, `LEVEL0_FLOOR_NS` 15 µs and `LEVEL0_BACKOFF_MAX` 2) beside this tree: `kernels --bodies 10,100 --ways 4,8 --executors 15` 03:57:00–04:07:54: 160 runs (25, 21), 1.7–16.3 %; `thrash --executors 15` 04:07:59–04:12:05: 60 runs (6, 5), 1.3–13.8 %; `idle --idle-rows plain,full` 04:12:07–04:25:36: 120 runs (6, 5), 1.8–15.9 %; the suite's per-test durations under the parallel executor 04:25:38–04:32:20: 12 runs, 1.9–5.0 % | f1997780 |

The marked runs came in short bursts of 10 to 21 % — the desktop's own, one round of a row as a
rule —, and each row's median stands on at least four unmarked pairs, but for the 8-way kernel of
ordinary receivers on 15 workers (five of ten runs marked), which Hold 2 measures again for the
defect below.

### The go/no-go table (G.5) — the owner's decision in round 3

On the release machine, this tree (c28a66e: main c4cf6df's runtime), the flag on against the flag
off in one binary, medians of 5 (the `idle` rows' of 7 in Hold 1), every run bracketed; the
sections below give each row's numbers, holds and conditions.

| G.5 | criterion | measured | met? |
|---|---|---|---|
| (i) | the 4-way kernel of 100 µs bodies at least 2× on 15 workers | **3.15×** ordinary receivers, **3.45×** class receivers — medians of three environment sizes, 3.14–3.48× at every size (Hold 4); 3.14–3.43× in Holds 1, 6 and 7, the flag-on runs in two groups by a helper's placement, the slower still about 2.9× | **met** |
| (i) | the 8-way kernel of 100 µs bodies at least 3× on 15 workers | **5.10×** ordinary, **5.53×** class — 5.09–5.55× at every size (Hold 4); 4.92–5.53× in Holds 2, 6 and 7 | **met** |
| (ii) | the idle cost of the candidacy test at most 2 % of the `Plain` loop | over a method the summary rejects **−0.22 %**, over a `MAY_SPECULATE` method under the cost hint **−0.65 %** (Hold 1, 7 runs, medians of three sizes; Hold 2 −0.62 % and −0.16 %); C.1's loop verbatim −0.29 %, −0.62 % and −0.82 % (Holds 1, 2 and 7) | **met** |
| — | *not named by G.5:* a candidate sent from a loop's own frame, its table full after eight acceptances (D.5) | **+3.03 %** on this tree in Hold 2 and +2.13 % in Hold 7 (86 and 92 ns a send); **+1.37 %** with WS-L1.3's try 2 (Hold 2, 60 ns) and +1.97 % with WS-L1.4's three changes (Hold 7, 50 ns) — medians of three sizes, the paired runs a point or more wide | 2 to 3 % on this tree, 1.4 to 2.0 % with WS-L1.4 |
| (iii) | the thrash workload within 1.5× of its flag-off time, its long-prefix row included, the suppression visible | **1.00×** short prefix, **1.02×** long prefix, **1.00×** no overlap under the reference executor (Hold 1); 0.98–1.02× on 15 workers in Holds 1, 6 and 7; 11 drops, then 2 046 suppressed candidacies, then 17 933 sends never considered | **met** |
| (iv) | the flag-off rows hold (G.4), the suite's flag-off outcomes and traces unchanged (F.6) | the checks **10.19×, 9.10×, 5.81×** against 8×, 7×, 5× (warm 10.21×, 8.87×, 5.89×), the release tree beside them within 4 %; C.1's loop within 2 % of M8.0's and the release tree's at three sizes, 10.4–11.3 % below e4b4bfb (Hold 5); the suite 1 772 tests, 1 681 passing and 91 skipped under each executor without the flag, main's; the stage-7 gate over 100 seeds (WS-D8.2): 3 193 outcomes and 65 traces the oracle's; the pass traces against the 0.1.0 binary not compared (D8.2's departure 7: its results files carry none) | **met** (the trace comparison with 0.1.0 as WS-D8.2 left it) |

**The honest expectation G.3 asks the README and the CHANGELOG to state**: restricted Level 0 wins
on several independent pure sends of 100 µs or more inside one method — on 15 workers the 4-way
kernel runs 3.15–3.45× and the 8-way 5.10–5.53× faster, the 8-way of 1 000 µs bodies 6.4× —; with
the stream defaults 10 µs bodies gain nothing (the predictor's floor keeps them inline), and
WS-L1.4's floor of 15 µs brings the 8-way kernel of 10 µs bodies to 1.6–1.9× but not the 4-way;
loops, collections and transaction-heavy code gain nothing (`collect:` 1.00×); and code the
summary takes for pure but that reads mutable state pays: on the tests the corpus runs with the
flag and without, the flag costs about 10 to 12 % of the suite's time and about 14 % of the soak's
selection's, from guard drops and their rewinds in compiler-like code.

**G.1's rows at a glance** (this tree; the sections below give each row's conditions):

| G.1 row | the numbers |
|---|---|
| `attempt` | an attempt's own cost 0.86 µs on one worker and 1.37 µs on 15 (the scratch build `nosupzo`, every send attempted); a send of a suppressed candidate 5 to 15 ns |
| `handoff` | the round trip of a 0 µs send 2.35 µs on 15 workers (`nosupzo`); the continuation helps 99.9 % of the attempts it observes at once |
| `idle` | G.1's two rows −0.22 % and −0.65 %, the verbatim loop −0.29 %; a suppressed callee −0.49 %; the full table +3.03 % (+1.37 % with try 2) |
| `thrash` | 0.98–1.02× on both executors; 11 drops and 2 046 suppressed candidacies, then no candidate |
| `kernels` | 100 µs bodies on 15 workers: the 4-way 3.15–3.45×, the 8-way 5.10–5.53×; 1 000 µs bodies on 8 and 15 workers: the 2-way 1.86–1.96×, the 4-way 3.42–3.66×, the 8-way 6.40–6.56×; 10 µs and 1 µs bodies about 1.0× (the 8-way kernel of 10 µs bodies 0.89–0.90× under the reference executor), 10 µs bodies 1.63–2.04× when every send is attempted |
| `collect` | 0.99× on one worker, 1.00× on 15 (none expected, D.5) |
| `corpus` | the suite 1.11× and 1.14× its flag-off wall time (reference, parallel), the tests both settings pass 1.112× and 1.121× (10.0–12.0 % in Holds 6 and 7); the soak's selection 1.38× its wall time, 1.14× on its common tests; the fixpoint 1.01×; the seeded workloads 1.04× and 0.95× |

Should the flag be removed (A.4, L.6), the removal touches the `--level0` option and its help, the
`Level0` and `Speculative` modes' dispatch and their modules, `Conformance-LevelZero` with its
workloads, the stage-7 plan and gate (`scripts/stage7-gate.sh`, `tools/level0_diff.py` with their
tests, the release gate's step 1b and step 3's two flagged legs), the statement's stage-7 rows
(back to `missing`, `STATEMENT_STAGE` 7), `level0_costs` and this section (WS-D8.2's notes "For
the integrator"); the release is 0.2.0 either way (D47).

### Two defects of the bench, found in Hold 1 and fixed

- *A slot held by the doit's own frame* (fixed in b36407f, after Hold 1). Under the flag one send
  of the doit's definition of `Level0Bench` — the in-image compiler's, a class receiver with
  literal arguments — was attempted and accepted in the doit's own frame, and its slot stayed
  `Resolved` for the whole timed loop (D.5): every kernel call had seven slots of eight, and the
  8-way kernel sent its eighth send inline — 8 750 attempts for 10 000 sends in every 8-way row
  of Hold 1. A probe (one `manytalk run` a variant, not a measurement) showed 7 attempts a call
  with the definition under the flag and 8 with it inside `RuntimeDiagnostics
  withoutLevelZeroDo:`, where the bench now defines its class (and where 8408ded put its wait for
  idle actors too, whose `allSatisfy:` is a candidate as well). The rows with at most four sends —
  the 2-way and 4-way kernels, `idle`, `thrash`, `attempt`, `handoff` — never needed more than
  four of the seven free slots, and stand; the 8-way rows are Hold 2's. The same capacity is lost
  by any long-lived frame that once had an attempt accepted (ADR-022's notes of slice P2.2).
- *The `SystemChangeNotifier`'s turns inside the timed loops* (fixed in 5194744, before Hold 1):
  the first smoke run showed one stray attempt a row, the notifier's.

### The win: the kernels (G.1 `kernels`, G.5 rule i)

`level0_costs --runs 5 --only kernels --bodies 100` (Hold 1, the bench of 5194744, this tree's
`manytalk` over its image): the n-way kernel of 100 µs bodies — odd `f`s 500 iterations over
Integers, even ones 53 over Floats —, each repetition one call of `kernelN`, about a second of the
flag-off loop (n × 100 µs × the repetitions); speed-up = flag-off time / flag-on time, medians of
5, the range over the paired runs in parentheses; the counts the flag-on runs' medians.

| n | receiver | repetitions | executor | flag off, ms | flag on, ms | **speed-up** (paired runs) | attempts | accepted | helped | waited | suppressed |
|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | class | 5 000 | reference | 978 | 994 | 0.98× (0.98–1.00) | 101 | 101 | 91 | 0 | 4 092 |
| 2 | class | 5 000 | 1 worker | 976 | 990 | 0.99× (0.97–0.99) | 102 | 102 | 89 | 0 | 4 092 |
| 2 | class | 5 000 | 4 workers | 973 | 544 | 1.79× (1.71–1.82) | 10 000 | 10 000 | 3 593 | 6 189 | 0 |
| 2 | class | 5 000 | 8 workers | 970 | 557 | 1.74× (1.72–1.77) | 10 000 | 10 000 | 3 698 | 6 127 | 0 |
| 2 | class | 5 000 | 15 workers | 966 | 554 | **1.74×** (1.73–1.75) | 10 000 | 10 000 | 3 756 | 5 904 | 0 |
| 2 | ordinary | 5 000 | reference | 970 | 981 | 0.99× (0.98–1.01) | 101 | 101 | 91 | 0 | 4 092 |
| 2 | ordinary | 5 000 | 1 worker | 982 | 976 | 1.01× (0.97–1.01) | 102 | 102 | 89 | 0 | 4 092 |
| 2 | ordinary | 5 000 | 4 workers | 999 | 543 | 1.84× (1.83–1.88) | 10 000 | 10 000 | 3 920 | 5 431 | 0 |
| 2 | ordinary | 5 000 | 8 workers | 962 | 547 | 1.76× (1.74–1.79) | 10 000 | 10 000 | 4 092 | 5 502 | 0 |
| 2 | ordinary | 5 000 | 15 workers | 997 | 561 | **1.78×** (1.76–1.82) | 10 000 | 10 000 | 3 104 | 6 748 | 0 |
| 4 | class | 2 500 | reference | 997 | 994 | 1.00× (0.99–1.02) | 2 645 | 2 645 | 139 | 0 | 6 138 |
| 4 | class | 2 500 | 1 worker | 993 | 973 | 1.02× (1.01–1.03) | 363 | 363 | 244 | 0 | 8 184 |
| 4 | class | 2 500 | 4 workers | 1 055 | 285 | 3.70× (3.67–3.74) | 10 000 | 10 000 | 81 | 6 391 | 0 |
| 4 | class | 2 500 | 8 workers | 957 | 300 | 3.19× (2.45–3.26) | 10 000 | 10 000 | 55 | 5 879 | 0 |
| 4 | class | 2 500 | 15 workers | 995 | 304 | **3.27×** (3.23–3.42) | 10 000 | 10 000 | 52 | 6 481 | 0 |
| 4 | ordinary | 2 500 | reference | 975 | 993 | 0.98× (0.97–0.99) | 2 645 | 2 645 | 139 | 0 | 6 138 |
| 4 | ordinary | 2 500 | 1 worker | 966 | 962 | 1.00× (0.99–1.01) | 363 | 363 | 244 | 0 | 8 184 |
| 4 | ordinary | 2 500 | 4 workers | 977 | 284 | 3.44× (3.14–3.46) | 10 000 | 10 000 | 92 | 6 198 | 0 |
| 4 | ordinary | 2 500 | 8 workers | 955 | 299 | 3.19× (3.19–3.31) | 10 000 | 10 000 | 45 | 5 819 | 0 |
| 4 | ordinary | 2 500 | 15 workers | 958 | 305 | **3.14×** (2.93–3.21) | 10 000 | 10 000 | 57 | 6 282 | 0 |

**The 4-way kernel of 100 µs bodies runs 3.27× (class receiver) and 3.14× (ordinary receiver)
faster with the flag on 15 workers: G.5's rule (i) asks 2×.** Every one of its 10 000 sends is
attempted and accepted under the parallel executor, and the continuation helps almost none (52 and
57) — it waits for the helpers about 2.5 times a call. The 2-way kernel reaches 1.74–1.84× of its
ideal 2×. Under the reference executor and on one worker nothing overlaps, and the predictor
suppresses most sends (H.2): 0.98–1.02×. On 4 workers one flag-off median (the class receivers'
1 055 ms against the other executors' 955–997) is high in all five of its runs, so that row's 3.70×
reads high. The 8-way rows of Hold 1 sent seven of their eight sends as attempts (the defect
above) and read 3.13× and 3.12× on 15 workers; Hold 2 measured them again.

**The 8-way kernel with all eight sends attempted** (Hold 2, the bench of b36407f: `level0_costs
--runs 5 --only kernels --bodies 100 --ways 8`, both receivers, every executor):

| n | receiver | repetitions | executor | flag off, ms | flag on, ms | **speed-up** (paired runs) | attempts | accepted | helped | waited | suppressed |
|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | class | 1 250 | reference | 1 061 | 1 014 | 1.05× (1.04–1.05) | 6 054 | 6 054 | 407 | 0 | 3 946 |
| 8 | class | 1 250 | 1 worker | 1 056 | 980 | 1.08× (1.06–1.09) | 1 048 | 1 048 | 628 | 0 | 8 952 |
| 8 | class | 1 250 | 4 workers | 1 049 | 314 | 3.34× (3.33–3.39) | 10 000 | 10 000 | 429 | 4 014 | 0 |
| 8 | class | 1 250 | 8 workers | 963 | 181 | 5.32× (5.26–5.39) | 10 000 | 10 000 | 0 | 4 433 | 0 |
| 8 | class | 1 250 | 15 workers | 1 044 | 191 | **5.47×** (5.44–5.55) | 10 000 | 10 000 | 7 | 4 906 | 0 |
| 8 | ordinary | 1 250 | reference | 1 056 | 1 014 | 1.04× (1.03–1.06) | 6 054 | 6 054 | 407 | 0 | 3 946 |
| 8 | ordinary | 1 250 | 1 worker | 1 051 | 979 | 1.07× (1.07–1.09) | 1 048 | 1 048 | 628 | 0 | 8 952 |
| 8 | ordinary | 1 250 | 4 workers | 964 | 313 | 3.08× (3.00–3.14) | 10 000 | 10 000 | 433 | 3 886 | 0 |
| 8 | ordinary | 1 250 | 8 workers | 1 039 | 179 | 5.80× (5.06–5.93) | 10 000 | 10 000 | 0 | 4 278 | 0 |
| 8 | ordinary | 1 250 | 15 workers | 955 | 194 | **4.92×** (4.23–5.09) | 10 000 | 10 000 | 5 | 4 976 | 0 |

The flag-off loop's time falls in two groups by row — 955–964 ms (four rows here, nearly every row
of Hold 1) or 1 039–1 061 ms —, the runs of a row in its row's group as a rule (every run of the
two 15-worker rows quiet, 1.8–4.4 %): a layout's, not a moment's (E.2's trap: the doit's text and
arguments place the process's stack; Hold 2's doit defines its class inside a block, Hold 1's did
not). Against a flag-off loop of 955 ms the class receiver's 191 ms is 5.00×. Either way **the
8-way kernel of 100 µs bodies runs about five times faster with the flag on 15 workers: G.5's rule
(i) asks 3×** — the eighth send, inline in Hold 1, was 100 µs of every call's critical path. One
worker overlaps nothing, so the reference executor's and one worker's 1.04–1.08× here and
0.95–0.99× in Hold 1 are that layout's spread on a ratio of 1.0.

**The decisive rows over three environment sizes** (Hold 4, the bench of 435385f: `level0_costs
--runs 5 --only kernels --bodies 100 --ways 4,8 --executors 15 --pads 0,1280,2560`), the speed-up
at each size and their median:

| n | receiver | 0 bytes: off / on, ms | 1 280 bytes | 2 560 bytes | speed-ups, size by size | **median of the sizes** (range) |
|---:|---|---:|---:|---:|---|---:|
| 4 | class | 1 057 / 304 | 1 052 / 305 | 1 046 / 307 | 3.48×, 3.45×, 3.41× | **3.45×** (3.41–3.48) |
| 4 | ordinary | 965 / 306 | 967 / 308 | 966 / 307 | 3.15×, 3.14×, 3.15× | **3.15×** (3.14–3.15) |
| 8 | class | 1 043 / 188 | 1 046 / 189 | 1 049 / 190 | 5.55×, 5.53×, 5.52× | **5.53×** (5.52–5.55) |
| 8 | ordinary | 969 / 190 | 972 / 191 | 971 / 190 | 5.10×, 5.09×, 5.11× | **5.10×** (5.09–5.11) |

**On 15 workers the 4-way kernel of 100 µs bodies runs 3.15× to 3.45× faster with the flag and
the 8-way 5.10× to 5.53×, at every size of the environment: G.5's rule (i) asks 2× and 3×.** The
flag-on time is one per kernel — 304–308 ms for the 4-way, 188–191 ms for the 8-way, whatever the
receiver and the size —, and the receivers differ only by the flag-off loop's group, which here
follows the doit's text (the class receivers' doit about 1 050 ms, the ordinary receivers' about
967) and not the size; a run now and then lands in the other group (985, 965, **1 053**, 965,
964 ms), which the median of five absorbs. The first two rows ran through about four minutes at
24 % CPU (another agent's start-up, by its time) and agree with the quiet third (3.41× at 2 560
bytes, every reading 3.3–4.7 %); 37 of the section's 120 runs were kept marked, their times within
the quiet runs' range.

**The 10 µs and 1 000 µs bodies** (Hold 4, the bench of 435385f: `level0_costs --runs 5 --only
kernels --bodies 10,1000`, both receivers, every executor, 0 bytes):

| body | n | receiver | executor | flag off, ms | flag on, ms | **speed-up** (paired runs) | attempts | accepted | helped | waited | suppressed |
|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 2 | class | reference | 1 063 | 1 070 | 0.99× (0.98–1.00) | 351 | 351 | 205 | 0 | 4 092 |
| 10 µs | 2 | class | 1 worker | 1 056 | 1 075 | 0.98× (0.90–1.05) | 88 | 88 | 65 | 0 | 4 092 |
| 10 µs | 2 | class | 4 workers | 1 096 | 1 059 | 1.03× (0.98–1.07) | 136 | 136 | 111 | 26 | 4 130 |
| 10 µs | 2 | class | 8 workers | 1 046 | 1 052 | 0.99× (0.98–1.00) | 142 | 142 | 96 | 48 | 4 104 |
| 10 µs | 2 | class | 15 workers | 1 045 | 1 133 | 0.92× (0.92–1.01) | 780 | 780 | 562 | 235 | 11 814 |
| 10 µs | 2 | ordinary | reference | 1 097 | 1 108 | 0.99× (0.98–1.00) | 351 | 351 | 205 | 0 | 4 092 |
| 10 µs | 2 | ordinary | 1 worker | 1 082 | 1 086 | 1.00× (0.98–1.03) | 88 | 88 | 65 | 0 | 4 092 |
| 10 µs | 2 | ordinary | 4 workers | 1 126 | 1 084 | 1.04× (0.97–1.08) | 118 | 118 | 93 | 25 | 4 103 |
| 10 µs | 2 | ordinary | 8 workers | 1 044 | 1 064 | 0.98× (0.95–1.00) | 286 | 286 | 207 | 66 | 7 175 |
| 10 µs | 2 | ordinary | 15 workers | 1 047 | 1 052 | 1.00× (0.96–1.00) | 785 | 785 | 517 | 267 | 12 385 |
| 10 µs | 4 | class | reference | 1 045 | 1 061 | 0.98× (0.98–0.99) | 2 950 | 2 950 | 907 | 0 | 8 184 |
| 10 µs | 4 | class | 1 worker | 1 046 | 1 054 | 0.99× (0.97–1.00) | 200 | 200 | 130 | 0 | 8 184 |
| 10 µs | 4 | class | 4 workers | 1 043 | 1 036 | 1.01× (1.00–1.01) | 580 | 580 | 277 | 226 | 17 940 |
| 10 µs | 4 | class | 8 workers | 1 033 | 1 037 | 1.00× (0.97–1.02) | 1 095 | 1 095 | 564 | 458 | 25 771 |
| 10 µs | 4 | class | 15 workers | 1 043 | 1 044 | 1.00× (0.95–1.01) | 1 988 | 1 988 | 757 | 868 | 40 132 |
| 10 µs | 4 | ordinary | reference | 1 055 | 1 061 | 0.99× (0.99–1.00) | 2 950 | 2 950 | 907 | 0 | 8 184 |
| 10 µs | 4 | ordinary | 1 worker | 1 043 | 1 058 | 0.99× (0.98–1.00) | 200 | 200 | 130 | 0 | 8 184 |
| 10 µs | 4 | ordinary | 4 workers | 1 045 | 1 049 | 1.00× (0.95–1.02) | 538 | 538 | 251 | 210 | 13 282 |
| 10 µs | 4 | ordinary | 8 workers | 1 041 | 1 047 | 0.99× (0.98–1.00) | 1 127 | 1 127 | 505 | 489 | 26 639 |
| 10 µs | 4 | ordinary | 15 workers | 1 041 | 1 045 | 1.00× (0.98–1.02) | 2 095 | 2 095 | 818 | 874 | 43 878 |
| 10 µs | 8 | class | reference | 1 047 | 1 171 | 0.89× (0.89–0.90) | 68 162 | 68 162 | 5 438 | 0 | 6 158 |
| 10 µs | 8 | class | 1 worker | 1 047 | 1 053 | 0.99× (0.98–1.00) | 516 | 516 | 221 | 0 | 16 368 |
| 10 µs | 8 | class | 4 workers | 1 039 | 1 037 | 1.00× (0.99–1.01) | 1 697 | 1 697 | 449 | 880 | 30 762 |
| 10 µs | 8 | class | 8 workers | 1 036 | 1 035 | 1.00× (0.99–1.05) | 2 669 | 2 669 | 762 | 1 219 | 53 226 |
| 10 µs | 8 | class | 15 workers | 1 062 | 1 050 | 1.01× (0.77–1.02) | 5 157 | 5 157 | 1 223 | 2 561 | 64 906 |
| 10 µs | 8 | ordinary | reference | 1 046 | 1 164 | 0.90× (0.88–0.90) | 68 162 | 68 162 | 5 438 | 0 | 6 158 |
| 10 µs | 8 | ordinary | 1 worker | 1 037 | 1 056 | 0.98× (0.98–1.00) | 516 | 516 | 221 | 0 | 16 368 |
| 10 µs | 8 | ordinary | 4 workers | 1 037 | 1 033 | 1.00× (0.99–1.01) | 1 806 | 1 806 | 405 | 1 028 | 31 777 |
| 10 µs | 8 | ordinary | 8 workers | 1 040 | 1 040 | 1.00× (0.99–1.02) | 3 051 | 3 051 | 827 | 1 446 | 48 532 |
| 10 µs | 8 | ordinary | 15 workers | 1 033 | 1 047 | 0.99× (0.98–1.04) | 4 925 | 4 925 | 1 252 | 2 409 | 75 717 |
| 1 000 µs | 2 | class | reference | 1 058 | 1 059 | 1.00× (0.99–1.00) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | class | 1 worker | 1 044 | 968 | 1.08× (1.06–1.10) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | class | 4 workers | 965 | 497 | 1.94× (1.93–1.98) | 1 000 | 1 000 | 411 | 485 | 0 |
| 1 000 µs | 2 | class | 8 workers | 957 | 503 | 1.90× (1.85–1.96) | 1 000 | 1 000 | 399 | 544 | 0 |
| 1 000 µs | 2 | class | 15 workers | 958 | 506 | 1.89× (1.81–1.94) | 1 000 | 1 000 | 408 | 577 | 0 |
| 1 000 µs | 2 | ordinary | reference | 969 | 976 | 0.99× (0.98–1.00) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | ordinary | 1 worker | 962 | 971 | 0.99× (0.98–1.00) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | ordinary | 4 workers | 963 | 492 | 1.96× (1.94–1.97) | 1 000 | 1 000 | 432 | 494 | 0 |
| 1 000 µs | 2 | ordinary | 8 workers | 964 | 495 | 1.95× (1.93–1.97) | 1 000 | 1 000 | 449 | 522 | 0 |
| 1 000 µs | 2 | ordinary | 15 workers | 968 | 521 | 1.86× (1.61–1.91) | 1 000 | 1 000 | 423 | 550 | 0 |
| 1 000 µs | 4 | class | reference | 966 | 1 003 | 0.96× (0.96–0.97) | 347 | 347 | 84 | 0 | 653 |
| 1 000 µs | 4 | class | 1 worker | 960 | 977 | 0.98× (0.98–0.99) | 248 | 248 | 162 | 0 | 752 |
| 1 000 µs | 4 | class | 4 workers | 956 | 267 | 3.58× (3.55–3.64) | 1 000 | 1 000 | 168 | 473 | 0 |
| 1 000 µs | 4 | class | 8 workers | 958 | 273 | 3.51× (3.49–3.54) | 1 000 | 1 000 | 55 | 566 | 0 |
| 1 000 µs | 4 | class | 15 workers | 957 | 280 | 3.42× (3.05–3.53) | 1 000 | 1 000 | 52 | 580 | 0 |
| 1 000 µs | 4 | ordinary | reference | 973 | 999 | 0.97× (0.97–0.99) | 347 | 347 | 84 | 0 | 653 |
| 1 000 µs | 4 | ordinary | 1 worker | 969 | 996 | 0.97× (0.96–0.99) | 248 | 248 | 162 | 0 | 752 |
| 1 000 µs | 4 | ordinary | 4 workers | 984 | 269 | 3.66× (3.51–3.82) | 1 000 | 1 000 | 176 | 461 | 0 |
| 1 000 µs | 4 | ordinary | 8 workers | 969 | 273 | 3.55× (3.48–3.59) | 1 000 | 1 000 | 48 | 589 | 0 |
| 1 000 µs | 4 | ordinary | 15 workers | 973 | 283 | 3.44× (3.39–3.53) | 1 000 | 1 000 | 31 | 593 | 0 |
| 1 000 µs | 8 | class | reference | 980 | 1 021 | 0.96× (0.94–0.97) | 506 | 506 | 118 | 0 | 494 |
| 1 000 µs | 8 | class | 1 worker | 981 | 1 010 | 0.97× (0.96–0.98) | 678 | 678 | 370 | 0 | 322 |
| 1 000 µs | 8 | class | 4 workers | 974 | 293 | 3.32× (3.27–3.33) | 1 000 | 1 000 | 84 | 373 | 0 |
| 1 000 µs | 8 | class | 8 workers | 965 | 147 | 6.56× (6.43–6.75) | 1 000 | 1 000 | 0 | 389 | 0 |
| 1 000 µs | 8 | class | 15 workers | 966 | 150 | 6.44× (6.13–6.49) | 1 000 | 1 000 | 0 | 400 | 0 |
| 1 000 µs | 8 | ordinary | reference | 967 | 1 016 | 0.95× (0.90–1.04) | 506 | 506 | 118 | 0 | 494 |
| 1 000 µs | 8 | ordinary | 1 worker | 966 | 1 000 | 0.97× (0.93–0.97) | 678 | 678 | 370 | 0 | 322 |
| 1 000 µs | 8 | ordinary | 4 workers | 966 | 291 | 3.32× (3.21–3.35) | 1 000 | 1 000 | 84 | 370 | 0 |
| 1 000 µs | 8 | ordinary | 8 workers | 972 | 150 | 6.48× (6.40–6.71) | 1 000 | 1 000 | 0 | 390 | 0 |
| 1 000 µs | 8 | ordinary | 15 workers | 967 | 151 | 6.40× (6.38–6.48) | 1 000 | 1 000 | 0 | 385 | 0 |

**10 µs bodies gain nothing, as H.5 expects** — a 10 µs body cannot repay a 7–13 µs wake —: 0.98× to
1.04× on the parallel executors (one row's 0.92× has paired runs up to 1.01×), the predictor's
floor counting most of their attempts as zero overlap (30 µs from issue to completion, H.2), so
that on 15 workers the 8-way kernel's 100 000 sends give 4 925–5 157 attempts and 64 906–75 717
suppressed candidacies. **Under the reference executor the 8-way kernel of 10 µs bodies loses 10 to
11 %** (0.89× and 0.90×, paired runs 0.88–0.90×): there its attempts are never suppressed — 68 162
of 100 000 sends, about 1.8 µs each —, an attempt the seed runs as an entry before the owner looks
being no zero overlap under the reference rule (ADR-022's notes of slice P2.2, WS-L's questions).
**1 000 µs bodies come near the ideal**: the 2-way kernel 1.86–1.96×, the 4-way 3.42–3.66× and the
8-way 6.40–6.56× on 8 and 15 workers (3.32× on 4 workers, which run four at a time); one worker
and the reference executor 0.95–1.00×, but for one 1.08× of the flag-off loop's slower group. 226 of
the section's 600 runs were kept marked, most just over the line (5.2–6.7 %); from about 00:15 to
00:44 another slice (WS-W2.2) ran debug builds and filtered test runs inside this hold's lock,
beside macOS's `mediaanalysisd` (system photo analysis, about one core), so the rows of that
time — the 10 µs 8-way rows' last executors and every 1 000 µs row — carry that load, up to 66 %
from about 00:30. Their speed-ups agree with their quieter neighbours' (the 8-way 6.40–6.56×), and
they are no G.5 criterion; the decisive rows above (23:46–23:55) were not touched by it. Hold 6
measures this tree's 10 µs kernels again beside a lower floor, and the floor's discussion uses
those.

**The floor's price on 10 µs bodies** (Hold 5, the bench of f1997780: `level0_costs --runs 5
--only kernels --bodies 10 --ways 4,8 --executors 15` with `--build` this tree and the scratch
build `nosupzo`, whose predictor never suppresses for zero overlap):

| n | receiver | build | flag off, ms | flag on, ms | **speed-up** (paired runs) | attempts | waited | suppressed |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 4 | class | this tree | 1 052 | 1 056 | 1.00× (0.90–1.00) | 1 909 | 870 | 27 016 |
| 4 | class | `nosupzo` | 1 050 | 635 | **1.65×** (1.63–1.67) | 100 000 | 59 354 | 0 |
| 4 | ordinary | this tree | 1 045 | 1 050 | 1.00× (0.99–1.01) | 1 818 | 766 | 26 357 |
| 4 | ordinary | `nosupzo` | 1 052 | 644 | **1.63×** (1.56–1.67) | 100 000 | 60 601 | 0 |
| 8 | class | this tree | 1 063 | 1 050 | 1.01× (1.00–1.02) | 4 754 | 2 226 | 71 724 |
| 8 | class | `nosupzo` | 1 067 | 523 | **2.04×** (1.98–2.09) | 100 000 | 38 925 | 0 |
| 8 | ordinary | this tree | 1 041 | 1 060 | 0.98× (0.97–1.00) | 4 896 | 2 332 | 75 700 |
| 8 | ordinary | `nosupzo` | 1 042 | 517 | **2.02×** (1.90–2.02) | 100 000 | 38 920 | 0 |

**Attempted at every send, the 4-way kernel of 10 µs bodies runs 1.63–1.65× and the 8-way
2.02–2.04× faster on 15 workers**, where the stream defaults keep both at 1.0×: the predictor's
floor counts an attempt shorter than 30 µs from issue to completion as zero overlap whatever its
owner did (H.2 as slice WS-L1.2 built it), so a kernel's 10 µs attempts — about 15 to 25 µs with
the wake — are suppressed although their waits are shared. Hold 6 tries a floor of 15 µs.

### The idle cost (G.1 `idle`, G.5 rule ii)

`level0_costs --runs 5 --idle-runs 7 --idle-rows plain,rejected,pure --only idle` (Hold 1, the
bench of 5194744): C.1's dispatch-bound loop under the reference executor — `tx_costs`' loop —
verbatim, and with one more send an iteration of a method of `Level0Bench` on an instance of it,
`rejected:` (`last := n. ^ n`: a managed store, rejected by the summary) and `pure:` (`^ n`:
`MAY_SPECULATE`, under the cost hint), the flag on and off alternating run by run over three sizes
of the process's environment (`MT_PAD`), **medians of 7**.

| row | environment, bytes | flag off, ms | flag on, ms | on − off (paired runs) |
|---|---:|---:|---:|---:|
| C.1's `Plain` loop, `tx_costs`' verbatim | 0 | 3 077 | 3 068 | −0.29 % (−1.19 to 1.77 %) |
| | 1 280 | 3 066 | 3 060 | −0.20 % (−0.75 to 41.65 %) |
| | 2 560 | 3 068 | 3 039 | −0.95 % (−1.68 to 0.13 %) |
| the same loop over `rejected:` | 0 | 3 239 | 3 243 | +0.12 % (−1.88 to 1.42 %) |
| | 1 280 | 3 482 | 3 230 | −7.24 % (−8.43 to −5.74 %) |
| | 2 560 | 3 217 | 3 210 | −0.22 % (−0.75 to 0.75 %) |
| the same loop over `pure:` | 0 | 3 219 | 3 198 | −0.65 % (−1.18 to 0.71 %) |
| | 1 280 | 3 452 | 3 197 | −7.39 % (−9.06 to −5.83 %) |
| | 2 560 | 3 195 | 3 181 | −0.44 % (−1.24 to 0.94 %) |

**The idle cost, medians of the three sizes: −0.29 % on the verbatim loop (−0.95 to −0.20 %),
−0.22 % over the rejected method (−7.24 to +0.12 %), −0.65 % over the pure one (−7.39 to −0.44 %)
— within G.5's rule (ii), at most 2 %, at every size.** WS-L1.2's 2.08 % on the verbatim loop is
not reproduced: WS-L1.3 read 0.00 % and 0.26 % on main in two quiet windows, and this pass reads
none. At 1 280 bytes the flag-off loops over `rejected:` and `pure:` run 7 % slower than at the
other sizes in every one of seven pairs while the flag-on ones do not — E.2's trap on the flag-off
path, which the median over the sizes absorbs; the one pair of 41.65 % is a run kept marked (12.4
/ 12.1 %).

The verbatim loop is no longer free of candidates: on this tree its `OrderedCollection`'s
wrap-around (`makeRoomAtLast`, about every eleventh iteration) sends two, which M8.0's skeleton
never considered. `SequenceableCollection >> replaceFrom:to:with:startingAt:` to the fresh Array —
a pure loop whose `at:put:` into that Array is a guard in an attempt — is attempted, dropped and
rewound 11 times, its candidacies counted down 2 046 times between, and then suppressed until the
epoch moves (H.2); `OrderedCollection >> roomFor:` passes the cost hint (four sends) but reads its
ordinary receiver, so every one of its sends is refused at the receiver's test after the
predictor's lookup and the process's checks, for ever. Every row of the table counts them: 47 512
candidates, 11 attempts, 2 046 suppressed a run. Their cost is inside the medians above.

**Five rows, this tree against `fullfst`** (Hold 2, the bench of b36407f: `level0_costs --runs 5
--only idle` with `--build` this tree and `fullfst`, the builds in turn, the flag alternating within
each, medians of 5 at 0, 1 280 and 2 560 bytes). Beside G.1's rows, two the mechanism makes
idle: a candidate the predictor suppresses (`looped:`, a loop of one iteration observed at once,
sent from `loopedVia:` so that each send has a frame of its own — attempted four times a back-off,
then suppressed until the epoch moves: 55 attempts and 4 092 suppressed a run), and **the same
candidate sent from the loop's own frame**: its eight acceptances fill the table — an accepted slot
stays `Resolved` until its frame returns (D.5) —, and each of the loop's later million sends then
takes the whole candidacy test and runs inline (1 090 911 candidates a run).

| row | build | flag off, ms: median of the sizes (range) | flag on, ms | **the idle cost**: median of the sizes (range) |
|---|---|---:|---:|---:|
| C.1's `Plain` loop, `tx_costs`' verbatim | this tree | 3 060 (3 053–3 407) | 3 034 (3 033–3 077) | **−0.62 %** (−10.98 to 0.56 %) |
| | `fullfst` | 3 070 (3 042–3 400) | 3 031 (3 028–3 045) | −0.81 % (−10.94 to −0.36 %) |
| the same loop over `rejected:` | this tree | 3 229 (3 207–3 241) | 3 208 (3 187–3 230) | **−0.62 %** (−1.02 to 0.03 %) |
| | `fullfst` | 3 216 (3 202–3 228) | 3 212 (3 202–3 246) | 0.00 % (−0.12 to 0.56 %) |
| the same loop over `pure:` | this tree | 3 197 (3 185–3 500) | 3 194 (3 180–3 223) | **−0.16 %** (−7.91 to −0.09 %) |
| | `fullfst` | 3 192 (3 161–3 225) | 3 181 (3 160–3 188) | −0.34 % (−2.02 to 0.85 %) |
| … over a candidate the predictor suppresses (`loopedVia:`) | this tree | 3 651 (3 609–3 653) | 3 622 (3 602–3 635) | **−0.49 %** (−1.34 to 0.36 %) |
| | `fullfst` | 3 630 (3 617–3 641) | 3 601 (3 591–3 641) | −0.80 % (−1.37 to 0.66 %) |
| … over a candidate sent from the loop's own frame: the full table (`looped:`) | this tree | 3 526 (3 486–3 530) | 3 612 (3 603–3 637) | **+3.03 %** (2.18 to 3.61 %) |
| | `fullfst` | 3 506 (3 479–3 528) | 3 566 (3 554–3 572) | **+1.37 %** (1.25 to 2.50 %) |

**G.1's two rows cost nothing measurable again — −0.62 % over the rejected method, −0.16 % over
the pure one, the verbatim loop −0.62 % —, and so does a suppressed callee (−0.49 %). The full
table costs 3.03 % of the loop on this tree, about 86 ns a send, beyond the 2 % of G.5's rule
(ii)**, which names G.1's two rows, not this one; WS-L1.3's try 2 (`fullfst`) brings it to 1.37 %,
about 60 ns — the 90 and 60 ns of L1.3's `attempt` rows. Its paths of equal length show
`fullfst`'s flag-off loops within −0.6 to +0.3 % of this tree's (the full table's 3 506 against
3 526 ms, the verbatim loop's 3 070 against 3 060): the flag-off path, which never runs the change,
reads its own time, and L1.3's +16 ms between builds at different paths is not seen. At 1 280 bytes
the flag-off verbatim loop runs 11 % slower on both builds in all five pairs — where in Hold 1 the
loops over `rejected:` and `pure:` ran 7 % slower and the verbatim one did not: E.2's trap, moved by
the doit's new text (the class's definition inside a block), which the median of the sizes absorbs.

### Fallback progress: thrash (G.1 `thrash`, G.5 rule iii)

`level0_costs --runs 5 --only thrash` (Hold 1, the bench of 5194744): the bench's own methods, not
`Conformance-LevelZero`'s — `Level0Bench class >> guarded:`, a 250-iteration loop and then a read
of the class-side `var` slot `hits` (a shared cell: a guard drops every attempt), sent from the
doit's loop with a short prefix (20 000 sends) and with a long one (2 000 sends, 500 µs of pure
work between the send and its observation, all of it replayed by each rewind, C.7); and `pure50:`
(250 iterations, about 50 µs) sent from `pure50Via:`, a frame of its own each time, observed at once
(20 000 sends, no overlap); under the reference executor and on 15 workers.

| row | executor | flag off, ms | flag on, ms | **thrash factor** (paired runs) | candidates | attempts | dropped by a guard | accepted | suppressed | sends never considered |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `guarded:`, short prefix | reference | 980 | 977 | **1.00×** (1.00–1.00) | 2 067 | 11 | 11 | 0 | 2 046 | 17 933 |
| `guarded:`, long prefix | reference | 1 157 | 1 182 | **1.02×** (1.01–1.03) | 2 010 | 10 | 10 | 0 | 1 991 | — |
| `pure50:` from `pure50Via:`, no overlap | reference | 976 | 976 | **1.00×** (0.99–1.01) | 2 090 | 44 | 0 | 44 | 2 046 | 17 910 |
| `guarded:`, short prefix | 15 workers | 962 | 960 | **1.00×** (0.99–1.02) | 2 067 | 11 | 11 | 0 | 2 046 | 17 933 |
| `guarded:`, long prefix | 15 workers | 1 153 | 1 166 | **1.01×** (1.00–1.01) | 2 010 | 10 | 10 | 0 | 1 991 | — |
| `pure50:` from `pure50Via:`, no overlap | 15 workers | 967 | 952 | **0.98×** (0.98–0.99) | 2 090 | 44 | 0 | 44 | 2 046 | 17 910 |

**The thrash workload runs within 1.02× of its flag-off time, its long-prefix row included, with
the suppression visible: G.5's rule (iii) asks 1.5×.** The counts are H.2's policy to the unit, on
both executors (the continuation stays on one worker, whose predictor learns): `guarded:` is
dropped by a guard at its first attempt, suppressed for 2 candidacies, tried and dropped again, …
for 2^k candidacies, k from 1 to 10 — 11 drops and 2 046 suppressed candidacies — and then
suppressed until the epoch moves, when its 17 933 later sends count as no candidate at all; the
long prefix's 2 000 sends end inside the tenth back-off (10 drops, 1 991 suppressed; its candidates
exceed its sends by the ten rewound sends, each re-executed inline once, H.3). `pure50:` is accepted
44 times — four zero-overlap observations for each of the eleven back-offs — and then suppressed.

### Speculative bookkeeping: the predictor's defaults on a send observed at once

`level0_costs --runs 5 --only attempt,handoff` (Hold 1, the bench of 5194744): `one:` (five
iterations of G.5's body, about 1 µs) sent from `oneVia:` and `zero:` (a loop of no iteration) from
`zeroVia:`, 200 000 sends each, every one observed at once. With the stream defaults such a method
is suppressed — zero overlap, four observations a back-off, eleven back-offs (H.2) —, so these rows
give what a send of a suppressed candidate costs; an attempt's own cost and a round trip are Hold
2's, on the scratch build `nosupzo` beside this tree.

| row | executor | flag off, ms | flag on, ms | on / off (paired runs) | candidates | attempts | accepted | helped | waited | suppressed | ns a send, (on − off) / 200 000 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `one:` from `oneVia:` | 1 worker | 303 | 306 | 1.01× (1.01–1.02) | 2 090 | 44 | 44 | 44 | 0 | 2 046 | 15 |
| `one:` from `oneVia:` | 15 workers | 299 | 302 | 1.01× (0.99–1.02) | 2 400 | 86 | 86 | 86 | 0 | 2 314 | 15 |
| `zero:` from `zeroVia:` | 15 workers | 98 | 99 | 1.01× (1.00–1.01) | 3 026 | 194 | 194 | 186 | 7 | 2 832 | 5 |

A send of a candidate the predictor has suppressed until the epoch moves costs 5 to 15 ns: the
cache byte's test and nothing else, where a send in a frame whose table is full costs about 90 ns
(WS-L1.3's notes; the rows P2.1 built). On 15 workers the continuation helps 186 of `zero:`'s 194
attempts itself and waits for 7: an entry it observes at once is still `Issued` (H.1). Each
worker's predictor learns on its own, 44 attempts each before the suppression lasts: `one:`'s 86
attempts on 15 workers are two workers' lessons, `zero:`'s 194 four or five, the continuation
moving to another worker after a wait.

**What an attempt costs** (Hold 2, the bench of b36407f: `level0_costs --runs 5 --only
attempt,handoff` with `--build` this tree, `nosupzo` and `fullfst`, the builds in turn, the flag
alternating within each): on the scratch build `nosupzo` (the zero-overlap lesson off, never
merged) every send is attempted, so (on − off) / attempts is an attempt's own cost — the snapshot,
the shell, the deque push and the wake, the claim or the help, the acceptance and the relabel (G.1).

| row | executor | build | flag off, ms | flag on, ms | candidates | attempts | helped | waited | **µs per attempt** | ns a send, (on − off) / 200 000 |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `one:` from `oneVia:` | 1 worker | this tree | 302 | 303 | 2 090 | 44 | 44 | 0 | — | 5 |
| | | `nosupzo` | 298 | 470 | 200 000 | 200 000 | 200 000 | 0 | **0.86** | 860 |
| | | `fullfst` | 299 | 304 | 2 090 | 44 | 44 | 0 | — | 25 |
| `one:` from `oneVia:` | 15 workers | this tree | 299 | 295 | 2 552 | 130 | 127 | 2 | — | −20 |
| | | `nosupzo` | 298 | 572 | 200 000 | 200 000 | 199 972 | 21 | **1.37** | 1 370 |
| | | `fullfst` | 296 | 299 | 3 334 | 168 | 166 | 3 | — | 15 |
| `zero:` from `zeroVia:` | 15 workers | this tree | 98 | 99 | 3 689 | 261 | 252 | 6 | — | 5 |
| | | `nosupzo` | 99 | 570 | 200 000 | 200 000 | 199 799 | 90 | **2.35** | 2 355 |
| | | `fullfst` | 99 | 99 | 6 818 | 343 | 333 | 9 | — | 0 |

**An attempt costs 0.86 µs on one worker, where the continuation runs it itself, and 1.37 µs on 15
workers; the round trip of a 0 µs send costs 2.35 µs** — but on 15 workers the continuation, which
observes at once, finds the entry still `Issued` and helps 99.9 % of them (H.1), so a round trip
through a woken helper is nearly never taken. What the 15 workers add to an attempt is most likely
the issue's wake of an idle worker, whose token then fails its claim (H10) — a reading of the
counts, not measured apart. Both rows' flag-on time on 15 workers is about 2.85 µs a send whatever
the body (570 and 572 ms), the 1 µs body of `one:` hidden beside that wake. The stream defaults
keep these sends suppressed — 5 to 25 ns a send on this tree and on `fullfst` alike, whose change
these rows never reach (each send has a frame of its own).

### `collect:` (G.1 `collect`, D.5)

`level0_costs --runs 5 --only collect` (Hold 2, the bench of b36407f): 10 × `(1 to: 1000) collect:
[ :x | bench body: x ]`, a 100 µs body a block, on 1 and 15 workers.

| executor | flag off, ms | flag on, ms | **speed-up** (paired runs) | candidates | attempts | accepted | helped | suppressed |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 worker | 980 | 986 | **0.99×** (0.99–0.99) | 2 030 | 56 | 56 | 56 | 1 964 |
| 15 workers | 976 | 973 | **1.00×** (0.97–1.01) | 2 030 | 56 | 56 | 55 | 1 964 |

**No gain, as D.5 has it**: each block's frame issues its send and returns its deferred reference,
and a frame's return resolves its live slots first, so the continuation helps every attempt at once
and the predictor suppresses `body:` after 56 attempts (zero overlap, H.2) — measured to say so, and
as M9's baseline.

### The corpus under the flag (G.1 `corpus`)

`level0_costs --runs 5 --only corpus` (Hold 3, the bench of b36407f, this tree's `manytalk` over
its image): each command's process timed whole, the flag off and on alternating run by run, medians
of 5 — the suite under each executor, the whole-corpus fixpoint, and the stage-6 soak's selection
over parallel seeds 1..20 (`scripts/stage6-gate.sh`'s eight filters).

| command | flag off, s | flag on, s | on / off (paired runs) | the last run, flag off | the last run, flag on |
|---|---:|---:|---:|---|---|
| the suite, reference executor | 28.96 | 32.29 | **1.11×** (1.11–1.12) | 1 772 tests: 1 681 passed, 91 skipped | 1 772 tests: 1 728 passed, 44 skipped |
| the suite, parallel executor (15 workers) | 29.17 | 33.13 | **1.14×** (1.12–1.14) | 1 681 passed, 91 skipped | 1 728 passed, 44 skipped |
| the fixpoint, `verify corpus --fixpoint --parallel` | 17.44 | 17.67 | **1.01×** (0.98–1.03) | 6 847 methods, 7 668 blocks, 0 differences | the same |
| the soak's selection, parallel seeds 1..20 | 37.81 | 52.12 | **1.38×** (1.37–1.40) | 980 tests: 889 passed, 91 skipped | 980 tests: 936 passed, 44 skipped |

**The fixpoint, whose compiler mutates, neither gains nor loses beyond its spread (1.01×): what G.1
asks of it.** The suite runs 11 % and 14 % longer under the flag and the soak's selection 38 %
longer — but those ratios are not one work against itself: under the flag 47 tests run that skip
without it (`Conformance-LevelZero`'s, "needs manytalk --level0"; the soak's `Conformance-` filter
takes them in), so each flag-on time holds their own work too. Hold 5 separates them by the tests'
durations (the results files of `--coverage`). Every outcome under the flag is the flag off's or a
flagged test's pass (F.2; the differential check is WS-D8.2's gate step 4).

**How much the corpus speculates** — the soak's selection composed once under `--level0` on 15
workers (one `manytalk run` per test class, every selected test a `Task`, the counts read around
the class's tests): 118 classes, 974 tests, **2 257 287 candidacies, 31 374 attempts (1.4 %)**:
17 950 accepted, 13 163 dropped — 11 866 by a guard, 1 139 by a cancellation, 184 by a signal, 9 by
the code epoch —, 11 997 rewinds, 22 952 helped, 4 698 waited for, 107 494 candidacies suppressed,
and 100 attempts live at the pass's end. The candidacies neither attempted nor suppressed — about
2.1 million — are sends the candidacy test refused past the predictor: a full table, an
inadmissible operand, a receiver that is never admissible (the `idle` section's two paths). The
drops are the corpus's own pure-looking methods reading mutable storage; each is suppressed after
its first drop and tried again after every back-off, so a method that always drops costs a worker
eleven attempts and eleven rewinds before its suppression lasts.

**The seeded workloads** (`Conformance-LevelZero`'s `Level0Workload`, WS-D8.2's eight families:
numeric, sequences, strings, hashes, signals, the long prefix, thrash and the corpus's own pure
methods), every seed's `digest` from 1 to 100 in one doit, the flag on against off (their digests'
equality is `Level0WorkloadTest`'s and `tools/level0_diff.py`'s):

| executor | flag off, ms | flag on, ms | on / off (paired runs) | candidates | attempts | accepted | dropped: a guard, a signal, a cancellation | rewinds | helped | waited | suppressed |
|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|
| reference | 520 | 539 | 1.04× (1.02–1.04) | 68 750 | 1 479 | 1 292 | 187: 160, 19, 8 | 179 | 1 082 | 0 | 27 535 |
| 15 workers | 520 | 493 | **0.95×** (0.94–0.97) | 61 845 | 4 335 | 3 104 | 1 231: 1 009, 123, 97 | 1 132 | 2 931 | 540 | 21 560 |

The workloads, built to produce every outcome an attempt has, run 4 % slower under the reference
executor and 5 % faster on 15 workers: their multi-way numeric families gain about what their
guarded, signalling and thrashing families lose.

**The flag's cost on the tests both settings run** (Hold 5: the scratch `durations.py`, `manytalk
test --coverage` with the flag off and on alternating run by run, every run bracketed, the tests'
own `duration_ms` summed over the tests that pass under both, apart from the 47 that run under the
flag only):

| run | executor | wall, off / on, s | common tests (1 681 / 889): off, s | on, s | **on / off** | the 47 flag-only tests, s |
|---|---|---:|---:|---:|---:|---:|
| the suite, 3 rounds | reference | 28.89 / 32.42 | 28.34 | 31.51 | **1.112×** (1.111–1.115) | 0.31 |
| the suite, 3 rounds | parallel (15 workers) | 29.27 / 33.13 | 28.58 | 32.04 | **1.121×** (1.119–1.121) | 0.34 |
| the soak's selection, seeds 1..20, 2 rounds | parallel | 39.12 / 51.87 | 38.36 | 43.86 | **1.143×** (1.097, 1.194) | 7.34 |

**On the tests both settings pass the flag costs 11 to 12 % of the suite's time, and about 14 % of
the soak's selection's** (its two rounds 9.7 %, the flag-off run marked at 24.8 %, and 19.4 %
quiet); the 47 flag-only tests explain little of the suite's difference (0.3 s) and half of the
soak's (7.3 s over 20 seeds). The cost concentrates in compiler-like code: Kernel-Compiler-Tests
+1.4 s, `ClassDefinitionTest`'s header groups two to three times their flag-off time, Web-Server and
Web-Tools; `ParserTest >> testLongLiteralsParseInTimeLinearInTheirLength` alone +0.55 s (+49 %).
Probed one test at a time under the flag (a doit around `runCase`, not a measurement), it is guard
drops and their rewinds: that test makes 52 attempts but 10 rewinds, each replaying a long prefix
of the parse (C.7) — about 55 ms each —, `testOwnHeadersOfGroup8` 1 077 attempts with 183 guard
drops and as many rewinds, `RecompilerTest >> testPlantedLiteralsBlocksAndErrorsAreReported` 861
attempts with 235. The compiler's many small methods look pure to the summary and read mutable
state, and H.2 tries each again after every back-off, up to eleven drops per method and worker.
Hold 6 tries `LEVEL0_BACKOFF_MAX` 2 (three drops) against 10.

### The flag-off rows G.4 needs (Hold 5)

The three checks, cold and warm — `family_costs --runs 3 --only scaling --warm` on this tree (its
scaling table's 15-worker rows and its warm table; no section marked) and the checks' doits through
`manytalk run --workers 15 [--speculation-window 16]`, this tree and the release tree alternating
run by run, medians of 5, every run bracketed (the scratch `checks.py`):

| check | criterion | `scaling`, cold (inline / operation, ms) | warm | medians of 5, cold: this tree / the release tree | warm: this tree / the release tree |
|---|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction (ratified) | 8× | **10.19×** (978 / 96) | 10.21× | 9.95× / 10.20× | 10.63× / 11.08× |
| Q.2's 100 µs bodies inside one transaction, window 16 (ratified) | 7× | **9.10×** (956 / 105) | 8.87× | 8.90× / 8.82× | 8.93× / 8.80× |
| G.5's 10 µs bodies inside one transaction, window 16 (D38) | 5× | **5.81×** (976 / 168) | 5.89× | 5.99× / 5.84× | 5.81× / 5.96× |

C.1's `Plain` loop with the flag off — `tx_costs --runs 5 --only plain` with this tree, M8.0 and the
release tree alternating and e4b4bfb's base, the environment grown by 0, 1 280 and 2 560 bytes:

| environment, bytes | this tree, ms | M8.0 (9e0b819) | the release tree (9b2c121) | e4b4bfb | this tree against e4b4bfb |
|---:|---:|---:|---:|---:|---:|
| 0 | 3 060 | 3 035 (−0.8 %) | 3 040 (−0.7 %) | 3 414 | −10.4 % |
| 1 280 | 3 059 | 2 998 (−2.0 %) | 3 029 (−1.0 %) | 3 424 | −10.7 % |
| 2 560 | 3 074 | 3 085 (+0.4 %) | 3 034 (−1.3 %) | 3 464 | −11.3 % |

**The flag-off rows hold on the round-2 tree: the three checks 10.19×, 9.10× and 5.81× against 8×,
7× and 5× (warm 10.21×, 8.87×, 5.89×), the release tree beside them within 4 %; C.1's loop within
2 % of M8.0's and the release tree's, 10.4–11.3 % below e4b4bfb (P2.1: within 1.5 % of the release
tree, 11.0–11.6 % below e4b4bfb).** `tools/baseline_check.py` reads P2.1's section and answers
"re-measure" — 149 files changed under `*.rs`, `Cargo.*`, `corpus/` and `web/` since 9e0b819, as its
contract means it to —; given this hold's bench output (`--bench-output`) it reports the three
checks passing and the warm numbers beside them. The full baseline is slice P2.3's, on the
candidate.

P2.1's lead, a member inside a transaction 0.05 µs dearer on M8.0 than on the release tree
(`family_costs --runs 5 --only members` on the three trees, twice each, alternating invocations):
on one worker, window 16, 0.86 and 0.89 µs a member on this tree, 0.86 and 0.85 on M8.0, 0.85 and
0.82 on the release tree — 0.02 to 0.04 µs, inside the runs' own spread; not located (no profile
taken), left to slice P2.3.

### The predictor's defaults: the values tried (H.2; Hold 6)

H.2's stream defaults, as slice WS-L1.2 left them, are `LEVEL0_FLOOR_NS` 30 µs (with
`LEVEL0_CREDIT_NS` equal to it by construction), `LEVEL0_ZERO_OVERLAP` 4, `LEVEL0_BACKOFF_MAX` 10,
`LEVEL0_ELIGIBLE_SENDS` 4, `PREDICTOR_ENTRIES` 1 024 in two ways, `LEVEL0_SLOTS` 8 and
`LEVEL0_CHUNK_WORDS` 256. G.5's rows are met with them all, and none of them can move those rows:
the 100 µs kernels are attempted and accepted at every send with nothing suppressed, the thrash
workload follows H.2's pattern to the unit, and the idle rows' costs are the mechanism's. Two
numbers suggested two values, each tried in a scratch build of its own beside this tree (one
constant changed, sources and target at paths of the same length, never merged): **`floor15`**,
`LEVEL0_FLOOR_NS` 15 µs, for the 10 µs kernels the floor keeps at 1.0× though they reach 1.6–2.0×
attempted at every send (Hold 5); and **`bkoff02`**, `LEVEL0_BACKOFF_MAX` 2 — a method suppressed
for ever after its third drop rather than its eleventh —, for the corpus's guard drops and rewinds
(Hold 3, Hold 5). The other constants had no number pointing at them and were not tried.

`level0_costs --runs 5` with `--build` this tree, `floor15` and `bkoff02`, the builds in turn, the
flag alternating within each (Hold 6, the bench of f1997780), 15 workers, class receivers:

| row | this tree | `floor15` | `bkoff02` |
|---|---:|---:|---:|
| the 4-way kernel of 1 µs bodies (250 000 calls): speed-up; attempts, suppressed | 1.03× (1.02–1.05); 1 836, 31 195 | 1.00× (0.98–1.04); 1 897, 42 427 | 1.04× (0.99–1.08); 460, 212 |
| the 8-way kernel of 1 µs bodies (125 000 calls) | 1.00× (0.99–1.02); 3 766, 57 735 | 1.00× (0.98–1.02); 3 615, 52 298 | 1.00× (0.99–1.01); 954, 415 |
| the 4-way kernel of 10 µs bodies | 1.00× (0.98–1.01); 1 947, 37 234 | 1.00× (0.94–1.01); 11 383, 15 447 | 1.00× (0.99–1.02); 425, 169 |
| **the 8-way kernel of 10 µs bodies** | 1.01× (0.98–1.01); 4 686, 54 077 | **1.86×** (1.67–1.89); 96 744, 3 256 | 1.02× (1.01–1.03); 1 430, 523 |
| the 4-way kernel of 100 µs bodies | 3.33× (2.85–3.43) | 2.96× (2.86–3.41) | 2.90× (2.84–3.33) |
| the 8-way kernel of 100 µs bodies | 5.48× (5.08–5.67) | 5.49× (5.44–5.67) | 5.53× (5.49–5.79) |
| `thrash`: `guarded:` short prefix, long prefix, `pure50:` | 1.01×, 1.01×, 1.00× | 1.01×, 1.01×, 1.01× | 1.01×, 1.02×, 1.00× |
| … drops before the suppression lasts; zero-overlap attempts of `pure50:` | 11; 44 | 11; 44 | **3; 12** |
| the verbatim `Plain` loop under the flag (0 bytes, the reference executor) | +0.20 % | −0.10 % | −0.62 % |
| **the suite's tests both settings pass, the flag's cost** (parallel executor, medians of 3) | +12.0 % (10.8 to 13.1 %) | +11.0 % (10.5 to 11.2 %) | **+9.9 %** (9.3 to 11.5 %) |

**`floor15` doubles the 8-way kernel of 10 µs bodies (1.86×) and leaves the 4-way at 1.0×; `bkoff02`
takes two points off the corpus's cost under the flag (12.0 % to 9.9 %); neither moves the 1 µs
bodies (which stay inline), the 100 µs kernels, the thrash workload or the idle loop.** The floor
counts an attempt's duration from its issue to its completion, the wake included: an 8-way call's
attempts queue and pass 15 µs, a 4-way call's — taken by helpers that are spinning — finish under
it; counting the attempt's own run instead (from its start) is a change of the policy, not of a
constant, and WS-L's. The 100 µs 4-way medians differ by the flag-on runs' two groups — about 305
and about 350–364 ms, two, four and three of the five runs in the slower group, every attempt
accepted on every build —, a helper placed on an efficiency core (12 performance and 4 efficiency
cores for 15 workers; H.5's placement), not the constants.

**By the keep rule — a value is kept when it moves its target without hurting the thrash workload,
the idle loop or the 100 µs kernels — both are kept.** The integrator decided after this hold that
they ship with slice WS-L1.4, beside WS-L1.3's try 2, once this pass is done, so that every table
here stays on c28a66e: this hold and Hold 2 are their measurement, and Hold 7 measures the three
changes together.

### The three changes together: WS-L1.4's combination (Hold 7)

The integrator ruled after Hold 6 that WS-L1.3's try 2 and the two constants ship together in
slice WS-L1.4 once this pass is done, and that the reserve hold measure them together: the scratch
build `l14-all` — c28a66e with WS-L1.4's change to `level0_consider` (eeb47be5, whose base is this
tree's `level0.rs`), `LEVEL0_FLOOR_NS` 15 µs and `LEVEL0_BACKOFF_MAX` 2, its image byte for byte
this tree's — against this tree, the builds in turn (the bench of f1997780; the corpus's durations
by the scratch `durations.py`); the kernels and `thrash` on 15 workers, the `idle` rows under the
reference executor at 0, 1 280 and 2 560 bytes.

| row | this tree | `l14-all` |
|---|---:|---:|
| the 4-way kernel of 10 µs bodies, class / ordinary receivers | 0.99× / 0.98× | 1.00× / 0.99× |
| **the 8-way kernel of 10 µs bodies**, class / ordinary (paired runs) | 1.01× (1.00–1.02) / 0.99× (0.98–1.00) | **1.67×** (1.62–1.70) / **1.63×** (1.61–1.66) |
| … its attempts and its candidacies counted down, class receivers (Hold 6's `floor15`: 96 744 and 3 256) | 4 886 and 65 477 | 91 956 and 168 |
| the 4-way kernel of 100 µs bodies, class / ordinary | 3.43× / 3.20× | 3.49× / 3.13× |
| the 8-way kernel of 100 µs bodies, class / ordinary; attempts of 10 000 sends | 5.53× / 5.05×; 10 000 | 5.46× / 4.98×; 10 000 |
| `thrash`: short prefix, long prefix, no overlap | 1.01×, 1.01×, 1.01× | 1.01×, 1.02×, 1.00× |
| … drops before the suppression lasts; zero-overlap attempts of `pure50:` | 11; 44 | 3; 12 |
| the verbatim `Plain` loop under the flag, the median of the sizes | −0.82 % | −1.04 % |
| the full table, size by size; ns a send over the medians of the sizes | +1.91, +3.18, +2.13 %; 92 | +0.90, +1.97, +2.03 %; 50 |
| the suite's tests both settings pass: the flag's cost (parallel executor, 3 rounds; the runs' range) | +10.0 % (9.7 to 11.4 %) | +10.9 % (10.0 to 10.9 %) |

**Two things move beyond Holds 2 and 6.** The 100 µs kernels, the thrash workload and the idle
loop read as before, and the full table costs less with the three
changes at every size, as try 2 did alone in Hold 2 (50 against 92 ns a send here, 60 against 86
there). **The floor and the back-off cap interact on the 8-way kernel of 10 µs bodies**: 1.67×
together (class receivers) where the floor alone read 1.86× in Hold 6. The floor alone attempted
96 744 of its 100 000 sends and counted the other 3 256 down; the three changes attempt 91 956 and
count 168 down — 2 + 4 candidacies for each record that backs off twice, its third back-off lasting
with the cap at 2 —, and their other 7 876 sends count as no candidate at all, which is what a
record suppressed until the epoch moves makes of a send (WS-L1.2's byte; `thrash` shows it, 19 989
of its 20 000 sends never considered). An 8-way call's attempts that finish under 15 µs from their
issue give a worker four zero-overlap observations in a row now and then: with the cap at 10 the
back-off passes, with the cap at 2 the third one lasts. That reading is the counts'; the kernels'
table does not print the candidates that would tell such sends from sends that found the table
full, but the 8-way kernel of 100 µs bodies attempts all its 10 000 sends with the three changes,
so try 2 finds no full table in that kernel. **The cap's gain on the corpus is not confirmed**:
the flag costs 10.9 % with the three changes against this tree's 10.0 % in this hold, where Hold 6
read 9.9 % against 12.0 % — this tree's own reading moves between 10.0 and 12.1 % over Holds 5 to
7, so Hold 6's two points lie within the row's spread —, though the cap does what it should: three
drops before a suppression lasts, not eleven.

**By the keep rule the floor and try 2 are kept, and the back-off cap is not**: the floor moves its
target (the 8-way kernel of 10 µs bodies from 1.0× to 1.6–1.9×), try 2 its own (the full table),
and the cap's target, the corpus's cost, does not move beyond its spread while the cap takes part
of the floor's gain. This section's reading for slice WS-L1.4: try 2 and `LEVEL0_FLOOR_NS` 15 µs,
`LEVEL0_BACKOFF_MAX` left at 10; what WS-L1.4 ships is the integrator's decision.

## ManyTalk 0.2: the §34.4 baseline (release candidate 09ca93fc)

ADR-022 G.6 and L.6, slice WS-P2.3 (M8's round 3): the baseline re-established on 0.2.0's release
candidate — every §34.4 category of ADR-021 E.1 with the flag off, as P1.3 measured 0.1.0's
candidate and pass 1 measured M8.0's base, the three D38 checks among them (D46: the owner's target
row at least 5× cold) —, M8.0 beside the candidate wherever a row compares in the same runs, and
pass 1's and P1.3's numbers beside every category. Restricted Level 0's flag-on numbers are the
next section's. This is the section `tools/baseline_check.py` reads until the release tree's
re-check below it, which records the final tree (WS-N2.1's Windows arms and the version 0.2.0) as
P1.4's section recorded 0.1.0's.

**Commit:** `09ca93fc` (main 59d89fe3 with this slice's text rows in `level0_costs.rs`)

**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu`
`4` — the release machine as the benches read it from `sysctl`, the Apple M4 Max of P1.3's, P1.4's
and pass 1's sections (12 performance and 4 efficiency cores, 128 GB; macOS 27.2, build 26B123),
whose three checks bind (ADR-021 E.6; D39; ADR-022 J row 10).

**The tree.** 09ca93fc is main 59d89fe3 — every slice of M8's three rounds, among them WS-L1.1 to
L1.6, A12.1 to A12.3, B8.1 and B8.2, D8.1 and D8.2, E9.0 to E9.2, W1.1 and W2.1 to W2.3, C9.1 and
K10, and the Windows slices N1.1 and N1.3 (all under `cfg(windows)`) and N1.2 (the scripts' and
tools' Windows branches) — with five text rows of `level0_costs.rs` changed by this slice (three
comments and two printed texts: the `full` idle row since WS-L1.5's lever 2, a send to `self` a read
of the receiver since WS-L1.6); the runtime is 59d89fe3's. Its counts: 1 817 SUnit tests under each
executor, 1 726 passing and 91 skipped; 580 classes, 6 964 methods, runtime layout 10. Every binary
is a release build of a `git archive` of its commit in a target directory of its own, at paths of
the same length, over the image it built from its own corpus: the candidate (`cand`, 09ca93fc:
`manytalk` SHA-256 `cea117fe…`, 6 069 968 bytes, its image `2b22bdfa…`, 12 809 648 bytes), its
fault-injection build and its measuring build (`--features barrier-stats`); M8.0 (`m80`, 9e0b819,
pass 1's binaries `dadfd643…` and its image `8e5dfab0…`, byte for byte) and e4b4bfb (C.1's base).
The benches are the candidate's own, run directly with `--manytalk` and `--image`; their in-process
sections run 09ca93fc's crates; M8.0's in-process `tm_costs` is pass 1's bench over 9e0b819's
crates.

**Method** (E.2, as P1.3 and pass 1 ran it; the round's rules). Each hold in the integrator's
window: the measuring lock taken by the scratch `hold.py` (`O_EXCL`), a quiet reading (total CPU,
user + sys of the second sample of `top -l 2 -n 0 -s 2`, below 5 %) within 25 minutes, then every
command from a quiet reading of its own (at most 3 minutes' wait, then run anyway with its
readings given), at most 60 minutes a hold. A command one of whose sections was read at 5 % or more
before or after it ran again, up to three times a hold, and no table takes a row from a marked
section; the checks' doits bracket every run and repeat a marked one (P2.2's form). Medians of 5
(the scaling section's of 3, as the gate's rerun takes them); where two builds run they alternate
run by run (round by round in `tx_costs`), and where a bench takes one build its invocations
alternate. E.4 (a)'s counts ran at a hold's end under the lock without quiet waits (counts do not
depend on the load).

**The conditions** (E.6): macOS 27.2 (build 26B123, Darwin 27.2.0); `rustc 1.99.1 (58cf8f9c3
2026-10-13)` and `cargo 1.99.1 (5f94df478 2026-08-27)`; the release profile `Cargo.toml` writes
(`opt-level = 3, lto = false, codegen-units = 16, debug = false`). Measured on 2026-11-01 from
08:55 to 10:35 (this section's two holds); the owner's monitors (`powermetrics`, iStat Menus,
`macmon`) and Little Snitch ran throughout, macOS's `mediaanalysisd` came and went in the first
hold. Each hold's quiet reading and its commands; **bold** marks 5 % or more:

| hold | the lock | the first quiet reading | commands (each section's CPU before / after, %) | marked, so repeated |
|---|---|---|---|---|
| F1 | 08:55:42–09:46:34 (50.9 min) | 08:56:18, 4.6 % | the checks cold and warm, the candidate and M8.0, every run bracketed (60 runs, 2.7 to 12.0 %, 15 kept marked after two tries); the cold doits at 1 280 and 2 560 bytes (60 runs, 1.5 to 20.4 %, 18 kept marked); `Plain` at 0 bytes 4.5 / 3.6, at 1 280 3.1 / 4.9, at 2 560 4.0 / 3.3; `scaling --warm` **5.3** / 4.5, again **8.0** / **5.3** (`mediaanalysisd`); `tx_costs` rollback, detection, failures **5.4** / **5.0**, **5.8** / **5.3**, 4.9 / **5.1**, again 4.7 / 4.0, 4.2 / 4.4, 4.2 / **11.6**, again **5.0** / 2.6, 2.7 / 2.0, 4.4 / 2.8; `retry` 3.6 / 3.1; `g5` 4.5 / 3.1; `tm_costs` 3.0 / 1.8, 3.5 / 1.8, 2.1 / 2.6, 3.1 / **11.4**, **11.9** / 4.9, again 2.4 / 1.9, **5.0** / 3.5, 2.8 / 2.2, 3.5 / 2.8, 2.9 / 2.4, again 3.0 / 2.6, 3.1 / 2.6, 2.9 / 2.6, 2.5 / 2.8, 2.7 / 3.1; M8.0's `tm_costs` 2.4 / 2.1, 4.0 / 2.3; `commit_clock` 2.7 / 2.6, 3.2 / 2.7, 2.9 / 2.6; `family_costs`: `conflict` 2.6 / 3.1, `recovery` 2.5 / 2.1, `acceptor,witness,heap` 4.1 / 2.4, 3.6 / 3.2, 2.4 / 2.7, `layers,members` 2.9 / 3.1, 2.6 / 2.9, `reads` 2.9 / 4.0, `parks` 3.3 / **9.1**, again 4.1 / 1.6; `members`, the candidate and M8.0 in turn, 2.7 / **5.2**, again 2.0 / 2.8, 2.6 / 2.8, 2.4 / 3.2, 3.1 / 2.6 | `scaling --warm` (Hold F2) |
| F2 | 09:47:09–10:35:04 (47.9 min) | 09:47:11, 2.9 % | `scaling --warm` 2.4 / 4.5; `sched_costs`: `futures-demo` 2.8 / 3.2, `futures-loops` 2.5 / 2.9, `contexts` 2.3 / 2.4, `publication` **5.5** / 2.1, again 2.4 / 1.9, `classSide` **20.5** / 2.0, again 2.5 / 3.0, `strings` with both builds **5.1** / 2.4, again 2.7 / 2.5, `subdivisions` with both builds 2.8 / **15.1**, again 3.1 / 2.4; `gc_costs`: `heap` 2.3 / 2.6, `roots` 4.0 / 1.8, `rate` 3.9 / **5.6**, again 3.3 / 2.8, `serial` 2.3 / 2.1, `burst` 4.7 / 2.6, `soak` 2.0 / 1.9; the horizon 2.6 / 4.2; the soak's wall time from a reading of 3.8 % (3.0 % after); E.4 (a)'s counts, 10:32–10:35, without quiet waits | — |

### The categories at a glance

One line per category of E.1 (§34.4's nine); the parts below have the tables, their conditions and
the comparisons, M8.0 beside the candidate in the same runs where a row compares. Pass 1's column is
"ManyTalk 0.2: the §34.4 baseline, pass 1 on the M8.0 base (9e0b819)" above; P1.3's is the release
candidate's section of 0.1 (554287f, the release tree's binary byte for byte), whose rows P1.4
re-checked or carried over.

| §34.4 category | program | this pass: the candidate (09ca93fc) | pass 1 (M8.0, 9e0b819) | P1.3 (0.1.0's candidate) |
|---|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | a future 3.6 µs on one worker; 10 µs futures 2.14× on 15 workers; G.5's 10 µs bodies **10.28×** on 15, 0.45 µs an invocation on one (1 µs bodies); a request 3.1 µs, a scope of one fork 5.0 µs | 3.1 µs; 2.08×; 9.99×, 0.46 µs; 3.1, 5.1 µs | 3.2 µs; 2.18×; 10.17×, 0.41 µs; 3.1, 5.1 µs |
| context establishment | `sched_costs --only contexts` | `childCreate` 1.55 µs, a future 1.75; `futureUnder: #(a1)` **2.75 µs**, its literal plan built once (WS-B8.1); a fork under a read-only borrow 43 µs, of it the plan 31 | 1.55, 1.70; 25 µs, of it the plan 19; 44, 31.5 µs | 1.45, 1.65; 25, 20; 44, 32 µs |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | `Plain` 10.9 to 11.8 % below e4b4bfb over three environment sizes, M8.0's within 1.3 % beside it; an owned read 270 ns a loop iteration; collisions at most 0.000 81 % of the probes (the soak's), all misses at most 0.39 % | 11.0 to 11.6 % below; 267 ns; 0.000 81 %, 0.43 % | 12.8 % below; 274 ns; 0.000 70 %, 0.41 % |
| transaction tracking | `tx_costs`, `tm_costs` | an empty transaction 0.85 µs; a transactional read 13.7 ns a binding, 11.4 a stripe (an ordinary one 5.4 and 5.6); an attempt's begin and read-only commit 5.1 to 5.3 ns, 0.8 more than M8.0's beside it | 0.85 µs; 13.2, 11.7 (4.9, 5.5); 4.3 ns | 0.84 µs; 13.1, 11.4 (5.5, 5.5); 4.3–5.0 ns |
| speculative bookkeeping | `family_costs` | a layer 0.76 µs over the block; a member 0.86 µs (window 16, one worker; M8.0 0.88–0.91 beside it); an establishment 10.8 ns and 6.2 per read-set entry; a relabel 28–40 ns; **a park 1.0 µs a member at 10 000 members** (WS-A12.2) | 0.77, 0.89 µs; 10.6 and 6.3 ns; 31–43 ns; 81.1 µs | 0.76, 0.81 µs; 12.3 and 6.2 ns; 26–40 ns; 79.2 µs |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | a retry 0.08 µs + 2.0 ns per undo entry; 0.356 aborts and extensions per commit on 1 024 locations at 15 workers (D.8's rule: the tick stays); a re-execution 85.1 µs (256 redo entries) | 0.12 µs + 2.3 ns; 0.345; 86.4 µs | 0.12 µs + 2.3 ns; 0.359; 85.8 µs |
| fallback progress | — | not applicable: a flag-off baseline, restricted Level 0 off by default (D49) and enabled only by `--level0`; the flag's thrash factor is the next section's `thrash` row | not applicable | not applicable: Level 0 disabled (A.2) |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | a failure across a transaction's boundary 14.30 µs (M8.0's 14.24 beside it); a future's result 1.9 µs a round trip, its typed failure 6.95 µs more, a transfer claim 12.8 µs more | 14.25 µs; 1.9, 6.9, 12.65 µs | 14.1 µs; 1.8, 6.5, 12.2 µs |
| garbage collection | `gc_costs` | 0.32–0.35 ms of pause per MB live (1 GB: 354 ms on one worker); 10 000 live obligations 0.3–2.6 ms; peak-following roots ≤ 1.4 µs (0.04 %); 10.8 % of the soak's tests; G.5's run collects once, its pause 5.0 % of the 10 µs operation on 15 workers; allocating callbacks 11.9 % of theirs | 0.31–0.35 ms (356 ms); 0.2–2.5 ms; 1.5 µs; 10.9 %; 4.65 %; 10.9 % | 0.31–0.34 ms (349 ms); 0.2–2.5 ms; 1.6 µs; 10.5 %; 4.8 %; 10.7 % |

### The checks, cold and warm: the two ratified numbers and D38's (E.3; J.1 step 5; J row 2; D46)

ADR-018 G.5's program on 15 workers, the window 16 the default inside a transaction, as P1.3's,
P1.4's and pass 1's sections measured it, and warm beside it (J row 2: the cold doit's inline loop,
then three operations at the doit's top level, the first discarded and the median of the other two
— reported, never checked; D40, question 4). Two programs: `family_costs --runs 3 --only scaling
--warm` (Hold F2, 09:47, 2.4 / 4.5 %; its two runs in Hold F1, marked at 5.3 / 4.5 and 8.0 / 5.3 %
with `mediaanalysisd` at work, left out), whose scaling table gives the cold rows and whose table
"The checks warm" the warm ones; and the same doits through `manytalk run --workers 15
[--speculation-window 16]`, the candidate and M8.0 alternating run by run, one warm-up each,
medians of 5, every run bracketed and a marked run repeated once (Hold F1, 08:56–09:01; 60 runs, 15
of them read at 5 % or more on both tries and kept, every run's readings in the scratch rows;
leaving the marked runs out moves no row's median run by more than 0.15). The
`measured` column is the candidate's, as P1.3, P1.4 and pass 1 took it: the ratified rows'
`scaling` figure and the target row's medians of 5; the first `warm` column is the bench's.

| check | measured | criterion | warm: `scaling --warm`, operations 2 and 3 (its first operation) | `scaling`, medians of 3 | medians of 5: the candidate | M8.0 beside it | warm, medians of 5: the candidate / M8.0 | pass 1: measured / warm | P1.3: measured |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | **10.28×** | at least 8× | 10.62× (10.12×) | 10.28× (987 / 96 ms) | 9.67× (938 / 97 ms) | 9.79× (930 / 95 ms) | 10.63× / 10.56× | 9.99× / 10.73× | 10.17× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | **8.80×** | at least 7× | 8.76× (8.53×) | 8.80× (959 / 109 ms) | 8.66× (953 / 110 ms) | 8.27× (910 / 110 ms) | 8.78× / 8.54× | 8.41× / 8.57× | 8.79× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target, at least 5× cold by D46) | **5.60×** (window 16; 0.92× under window 0) | at least 5× | 5.69× (5.69×) | 5.61× (981 / 175 ms) | 5.60× (964 / 172 ms) | 5.59× (933 / 167 ms) | 5.63× / 5.68× | 5.76× / 5.76× | 5.68× |

**All three checks hold on the candidate**, cold and warm: 10.28× against 8×, 8.80× against 7×
and D38's row 5.60× against 5× (D46), M8.0 beside it in the same runs at 9.79×, 8.27× and 5.59×.
**Over two more sizes of the environment** (Hold F1, 09:01–09:06, the cold doits at `MT_PAD` of
1 280 and 2 560 bytes, the builds alternating run by run, medians of 5, every run bracketed: 60
runs, 18 kept marked), every check holds at every size:

| check | 1 280 bytes: the candidate (inline / operation, ms) | M8.0 | 2 560 bytes: the candidate | M8.0 |
|---|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction | 9.87× (977 / 99) | 9.79× (940 / 96) | 10.17× (966 / 95) | 9.91× (941 / 95) |
| Q.2's 100 µs bodies inside one transaction | 8.75× (963 / 110) | 8.41× (917 / 109) | 8.83× (963 / 109) | 8.30× (913 / 110) |
| G.5's 10 µs bodies inside one transaction | 5.60× (969 / 173) | 5.64× (936 / 166) | 5.52× (961 / 174) | 5.52× (938 / 170) |

The candidate's inline loops run 0.9 to 5.5 % slower than M8.0's at every size — pass 1 found M8.0's
arithmetic loop the fastest of the three binaries — and its operations within 4 % of M8.0's, so the
ratios over the inline loop read within 1.5 % of M8.0's or above them: the binaries' code layout,
measured, not a change of any row's work. D38's row reads 5.52× to 5.60× over the three sizes, 0.52
to 0.60 above its check. An invocation on one worker costs 0.45 µs over 1 µs bodies (pass 1 0.46,
P1.3 0.41).

**The bench's warm table at 8 and 15 workers** (the same run; ms, medians of 3; the scaling
table's cold row beside it):

| check | workers | inline loop, ms | first operation, ms | operations 2 and 3, ms | cold: the first operation's speed-up | warm: speed-up of operations 2 and 3 | cold: the scaling table's row |
|---|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction | 8 | 973 | 155 | 150 | 6.28× | 6.49× | 6.42× |
| Q.2's 100 µs bodies inside one transaction | 8 | 977 | 138 | 137 | 7.08× | 7.13× | 6.89× |
| G.5's 10 µs bodies inside one transaction | 8 | 969 | 224 | 220.5 | 4.33× | 4.39× | 4.35× |
| G.5's 10 µs bodies outside a transaction | 15 | 972 | 96 | 91.5 | 10.12× | **10.62×** | 10.28× |
| Q.2's 100 µs bodies inside one transaction | 15 | 955 | 112 | 109 | 8.53× | **8.76×** | 8.80× |
| G.5's 10 µs bodies inside one transaction | 15 | 978 | 172 | 172 | 5.69× | **5.69×** | 5.61× |

The marked runs of Hold F1 agree: `scaling` cold 10.01×, 8.74× and 5.66×, warm 10.28×, 8.62× and
5.52×.

### Explicit scheduling overhead (ADR-011's futures demo, G.5: `sched_costs`, `family_costs`)

**ADR-011's futures demo** (`sched_costs --runs 5 --only futures-demo`, Hold F2, 09:52, 2.8 %
before, 3.2 % after): K independent futures from one producer, in batches, against the same loops
inline; medians of 3, the executors alternating run by run; pass 1's in parentheses.

| body (K, batch) | executor | inline, ms | futures, ms | speed-up | µs of overhead per future |
|---|---|---:|---:|---:|---:|
| 10 µs (100 000, 10 000) | reference | 981 | 1 356 | 0.72× (0.72×) | 3.75 (3.81) |
| | 1 worker | 954 | 1 313 | 0.73× (0.75×) | **3.59** (3.14) |
| | 2 workers | 980 | 720 | 1.36× (1.38×) | |
| | 4 workers | 980 | 395 | 2.48× (2.50×) | |
| | 8 workers | 969 | 439 | 2.21× (2.18×) | |
| | 15 workers | 989 | 463 | 2.14× (2.08×) | |
| 100 µs (10 000, 10 000) | reference | 969 | 1 003 | 0.97× (0.94×) | 3.4 (6.5) |
| | 1 worker | 960 | 974 | 0.99× (0.94×) | 1.4 (6.1) |
| | 4 workers | 978 | 252 | 3.88× (3.73×) | |
| | 8 workers | 975 | 142 | 6.87× (6.94×) | |
| | 15 workers | 984 | 98 | 10.04× (10.33×) | |
| 1 ms (1 000, 1 000) | reference | 969 | 974 | 0.99× (1.02×) | |
| | 1 worker | 997 | 962 | 1.04× (1.05×) | |
| | 4 workers | 977 | 251 | 3.89× (3.87×) | |
| | 8 workers | 994 | 133 | 7.47× (7.93×) | |
| | 15 workers | 998 | 82 | 12.17× (11.53×) | |

A future's explicit scheduling overhead — creation, settlement, one `value` — reads **3.6 µs** on
one worker and 3.75 µs on the reference executor (pass 1 3.1 and 3.8, P1.3 3.2 and 3.6), and 10 µs
futures from one producer peak at 2.5× on 4 workers, as before. The one-worker figure is the
difference of two one-second loops over 100 000 futures (0.45 µs a future is 45 ms of 1.3 s); a
future's round trip timed alone on one worker (below) reads pass 1's, 1.92 µs against 1.90, so the
demo's figure moved with its loops and is not believed a cost of the future's.

**ADR-018 G.5's program outside a transaction**, M4's rows of `family_costs --runs 3 --only scaling
--warm` (Hold F2, 09:47, 2.4 / 4.5 %; medians of 3, the three operations alternating), pass 1's in
parentheses:

| body (K) | workers | elapsed, ms | speed-up | µs per invocation on one worker |
|---|---:|---:|---:|---:|
| 1 µs (200 000) | 1 | 342 | 0.74× (0.73×) | 0.45 (0.46) |
| | 4 | 108 | 2.35× (2.38×) | |
| | 15 | 54 | 4.65× (4.63×) | |
| 10 µs (100 000) | 1 | 1 030 | 0.95× (0.94×) | 0.50 (0.62) |
| | 4 | 271 | 3.63× (3.62×) | |
| | 8 | 154 | 6.42× (6.39×) | |
| | 15 | 96 | **10.28×** (9.99×) | |
| 100 µs (10 000) | 1 | 947 | 1.04× (1.01×) | — |
| | 15 | 81 | 11.86× (12.18×) | |

An invocation costs 0.45 µs on one worker over 1 µs bodies (pass 1 0.46, P1.3 0.41); over 10 µs
bodies the figure is the difference of two one-second loops, 0.50 µs here (pass 1 0.62, P1.3
0.36). `tx_costs --only g5` (Hold F1, 09:31, 4.5 / 3.1 %, the builds alternating round by round)
reads G.5's 10 µs bodies on 15 workers at 9.90× on the candidate and 9.95× on M8.0 beside it.

**The round trips one at a time** (`sched_costs --runs 5 --only futures-loops`, Hold F2, 09:54, 2.5
/ 2.9 %): µs per round trip beyond the bare block (`[ i ] value`, 0.10 µs), medians of 5, the rows
alternating; 50 000 iterations (20 000 forks of one scope); pass 1's in parentheses.

| round trip | reference | 1 worker | 15 workers |
|---|---:|---:|---:|
| an actor request, `(ref request: #yourself) value` | 3.40 (3.42) | 3.10 (3.06) | 5.54 (5.58) |
| `(Task execute: [ i ]) value` | 2.20 (2.20) | 2.16 (2.16) | 5.40 (5.26) |
| `([ i ] future) value` | 1.88 (1.96) | 1.92 (1.90) | 5.22 (5.44) |
| `TaskScope run:` with one `fork:` and its `join` | 5.02 (5.04) | 5.02 (5.08) | 8.46 (8.50) |
| a fork of one scope of 20 000, one `join` (per fork) | 2.90 (2.85) | 2.75 (2.75) | 3.45 (3.60) |

Every round trip reads pass 1's within 0.22 µs, on 15 workers too: unchanged since M8.0's base.

### Context establishment (`sched_costs --only contexts`)

`sched_costs --runs 5 --only contexts` (Hold F2, 09:54, 2.3 / 2.4 %): the creator's loop of 20 000
establishments (10 000 forks) timed while the children run on the three other workers of four,
every child awaited afterwards; medians of 5, the rows alternating; pass 1's and P1.3's in
parentheses.

| establishment | µs |
|---|---:|
| a future with no capture, `[ 7 ] future` | 1.75 (1.70; 1.65) |
| the primitive alone (`childCreate`) | 1.55 (1.55; 1.45) |
| an empty plan, `[ 7 ] futureUnder: #()` | **2.50** (13.90; 13.55) |
| one snapshot entry, `[ a1 ] futureUnder: #(a1)` | **2.75** (24.85; 24.95) |
| eight snapshot entries | **3.85** (202.50; 195.70) |
| eight captured immutable bindings, `[ x1 + … + x8 ] future` | 2.90 (2.90; 2.85) |
| `asSafeCallable` construction, one captured binding | 1.00 (0.95; 1.00) |
| a turn's start: `ref send: #yourself` and the turn, pipelined (per message) | 3.00 (2.85; 2.75) |
| a fork of one scope, `scope fork: [ i ]`, joined (per fork) | 3.30 (3.30; 3.20) |
| the same under `BorrowRequest readOnly:` of a region's whole footprint (per fork) | 43.00 (44.10; 44.10) |
| `TransferResult build: [ Array with: i ]` | 11.00 (11.10; 10.85) |
| the plan alone, `#(a1) asCapturePlan asIndependentPlan` | 18.05 (19.40; 19.75) |
| the plan alone, eight names | 192.35 (193.85; 190.20) |
| a read-only borrow's plan alone, `TaskScope plan: … for: #fork` | 30.90 (31.50; 31.60) |

**The literal plan is built once** (slice WS-B8.1, ADR-022 J row 3): `[ 7 ] futureUnder: #()` costs
2.50 µs against 13.90 on M8.0's base, one snapshot entry 2.75 against 24.85, eight 3.85 against
202.50 — an establishment under a literal plan now costs `childCreate`'s 1.55 µs and its captures,
the plan a literal of the method. A plan built at run time costs what it cost (`asCapturePlan
asIndependentPlan` 18.05 µs, eight names 192.35), and a read-only borrow's fork 43 µs, its plan
31; every other row reads pass 1's within 0.15 µs.

### Ownership checks (C.1: `tx_costs`' `Plain` loop and the owned loops; the barrier's misses)

**C.1's `Plain` loop over three sizes of the environment** (`P23_PAD=<size> tx_costs --runs 5 --only
plain --build cand=… --build m80=… --base-manytalk <e4b4bfb's> --base-image <its image>`, the three
alternating run by run): ms per million iterations, the median of 5 and its runs' range. (Runtime
layout 10 since WS-W2.1: M8.0's binary reads no image of the candidate's, so pass 1's crossed
images do not apply.)

| build | 0 bytes (Hold F1, 09:06, 4.5 / 3.6 %) | 1 280 bytes (09:08, 3.1 / 4.9 %) | 2 560 bytes (09:09, 4.0 / 3.3 %) | against e4b4bfb, by size |
|---|---:|---:|---:|---:|
| the candidate | 3 038 (2 999–3 046) | 3 008 (2 999–3 064) | 3 054 (3 016–3 065) | −11.1 / −11.8 / −10.9 % |
| M8.0 | 3 054 (3 010–4 875) | 3 048 (3 029–3 057) | 3 034 (3 008–3 053) | −10.6 / −10.6 / −11.5 % |
| e4b4bfb over its image | 3 417 (3 384–3 440) | 3 410 (3 402–3 428) | 3 428 (3 420–3 451) | — |

**The candidate runs the dispatch-bound loop where M8.0 runs it**: 0.5 % and 1.3 % below it at 0 and
1 280 bytes, 0.7 % above at 2 560 — within the runs' spread —, and 10.9 to 11.8 % below e4b4bfb at
every size (pass 1: M8.0 11.0 to 11.6 %; P1.3's candidate 12.8 % in its session): what M8's rounds
put on the path of an ordinary send with the flag off — `run_for`'s dispatch, the barrier's
`GUARDED` constant — costs the loop nothing measurable (G.4). One run of M8.0's at 0 bytes read
4 875 ms (a machine's hiccup inside a quiet section), its median the other four's.

**The owned loops** (`tx_costs`' `rollback`, outside an attempt: "Transaction tracking" below), ns a
loop iteration, M8.0's in the same runs in parentheses: `a at: i` 270 (270; pass 1 267, P1.3 274),
`a at: i put: k` first in an attempt's loop 303 (314; pass 1 309, P1.3 313.7) and repeated 302
(306; pass 1 310, P1.3 308.7). The barrier's per-access cost on owned storage, `tm_costs`' heap
accessors (in-process): 2.19 / 2.29 ns relaxed and 2.26 / 2.51 SeqCst for a read / write (M8.0's
bench beside it 2.35 / 2.39 and 2.44 / 2.47), the loop alone 2.14.

**The miss rate of the barrier's caches** (E.4 a): the candidate's measuring build (`cargo build
--release --features barrier-stats -p manytalk` over 09ca93fc's tree, in a target directory of its
own), its report (`MANYTALK_BARRIER_STATS`) over the workloads pass 1 and P1.3 counted — the suite
under each executor, G.5's program (10 µs bodies) outside a transaction on 15 and on one worker and
inside one on 15, the stage-6 soak's selection over seeds 1..20 (`manytalk test --parallel --seeds
1..20` with the gate's 40 filters) —, at the end of Hold F2, 10:32–10:35, under the lock and
without waiting for quiet readings (counts do not depend on the load); pass 1's in parentheses:

| workload | accesses | decided by the tag | probes of the read and write sets | misses, % of the probes | first use | after a flush | **collisions** | third set: hits / refills | never cached | refused | flushes | **collision rate** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the suite, reference executor (1 817 tests) | 147 346 269 (120 707 664) | 27 363 906 | 119 982 363 | 113 406 (0.095 %) | 17 827 | 61 992 | **37** (16) | 30 345 / 855 | 2 233 | 117 | 83 690 | **0.000 031 %** |
| the suite, parallel executor (15 workers) | 145 786 429 (120 859 326) | 27 341 537 | 118 444 892 | 46 556 (0.039 %) | 17 878 | 15 388 | **28** (34) | 10 052 / 859 | 2 233 | 118 | 39 227 | **0.000 024 %** |
| G.5's program, 15 workers | 200 178 | 100 033 | 100 145 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 17 | **0** |
| G.5's program, one worker | 200 191 | 100 034 | 100 157 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 3 | **0** |
| G.5's program inside one transaction, 15 workers | 200 179 | 100 034 | 100 145 | 4 (0.004 %) | 2 | 2 | **0** | 0 / 0 | 0 | 0 | 391 | **0** |
| the stage-6 soak's selection, seeds 1..20 (993 tests) | 147 105 297 (130 953 856) | 28 896 958 | 118 208 339 | 464 227 (0.393 %) | 118 390 | 82 602 | **958** (838) | 198 588 / 16 989 | 44 621 | 2 079 | 430 025 | **0.000 81 %** |

No way forgot a tag (`forgotten` 0), so every collision is counted. **The highest rate is the
soak's, 958 collisions in 118.2 million probes, 0.000 81 %** (pass 1 0.000 81 %, P1.3 0.000 70 %),
six hundred times under E.4 (a)'s 0.5 %: the placement stays as decided. The suite grew by 211 tests
since 0.1.0's and M8.0's 1 606, M8's slices' own: 22 % more accesses. Its misses after a flush and
its flushes rose most (61 992 against 5 015, 83 690 against 19 955 under the reference executor):
since slice WS-A12.3 a full collection that frees a retired tag flushes every authority cache inside
its round (the census's hook, ADR-022 J row 5), and the suite's tests collect often. They are
0.095 % of its probes; the soak's other misses come to 0.39 % of its probes (pass 1 0.43 %).

### Transaction tracking: rollback and conflict detection (ADR-019 D.9: `tx_costs`, `tm_costs`)

**Rollback coverage and conflict detection at the image level** (`tx_costs --runs 5 --only
rollback,detection,failures --build cand=… --build m80=… --fi-manytalk <the candidate's
fault-injection build> --fi-image <its image>`, the two builds alternating round by round; Hold F1,
three runs, 09:20–09:30: `rollback` from the second, 4.7 / 4.0 %, `detection` and `failures` from
the third, 2.7 / 2.0 and 4.4 / 2.8 %, every other section of the three marked at one reading or
two): the loops outside and inside `Transaction atomic:` in ms, and the ns an operation adds inside,
less the empty transaction's share; pass 1's (M8.0 in its session) in the last column.

| operation | the candidate: outside / inside, ms | added, ns | M8.0: outside / inside, ms | added, ns | pass 1: added, ns |
|---|---:|---:|---:|---:|---:|
| an empty transaction (400 000 attempts; ns per attempt) | 51 / 392 | 852.5 | 51 / 392 | 852.5 | 850.0 |
| an owned write, first in the attempt (3 000 attempts × 1 000) | 909 / 963 | 17.2 | 941 / 972 | 9.5 | 15.2 |
| an owned write, repeated (the undo filter's hit) | 905 / 931 | 7.8 | 918 / 956 | 11.8 | 6.5 |
| an owned read | 810 / 830 | 5.8 | 810 / 844 | 10.5 | 13.8 |
| a `SharedStorage` read, `s at: i` (2 000 × 1 000) | 403 / 433 | 14.2 | 401 / 439 | 18.1 | 18.7 |
| a `SharedStorage` write, its share of a commit of 1 000 | 627 / 654 | 12.7 | 618 / 662 | 21.1 | 17.7 |
| a `var` class variable read in a class method | 583 / 608 | 11.7 | 597 / 622 | 11.6 | 13.7 |
| a `var` class variable write, rewritten and committed | 629 / 640 | 4.7 | 638 / 651 | 5.6 | 6.2 |
| a class-side `var` slot read, a stripe | 597 / 621 | 11.2 | 605 / 630 | 11.6 | 12.7 |
| a class-side `var` slot write, rewritten and committed | 734 / 752 | 8.2 | 745 / 758 | 5.6 | 7.2 |

**An empty transaction costs 0.85 µs on both trees** (pass 1 0.85, P1.3 0.84). The loops run within
3.4 % of M8.0's outside an attempt and within 2.6 % inside one, and the costs an attempt adds read
within 9 ns of M8.0's either way, row by row — the noise of these differences of one-second loops:
nothing M8's rounds added around the attempt shows as a cost at the image level.

**Conflict detection on the real heap** (`tm_costs`, in-process: the candidate's bench over its
crates, Hold F1, 09:34, its third run, every section quiet: `ordinary` 3.0 / 2.6, `transactional`
3.1 / 2.6, `readers` 2.9 / 2.6, `false-sharing` 2.5 / 2.8, `fixtures` 2.7 / 3.1 %; the first two
runs each marked at one section or two and left out; M8.0's bench with `--only
ordinary,transactional` right after it, 09:35, 2.4 / 2.1 and 4.0 / 2.3 %): ns, M8.0's in
parentheses.

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an ordinary read (`plain_read`) | 15.29 (15.65) | 5.37 (5.47) | 5.56 (5.54) |
| an ordinary write (`plain_write`) | 18.65 (19.81) | 7.20 (6.60) | 7.84 (7.67) |
| **an attempt's begin and read-only commit** | **5.26** (4.51) | **5.09** (4.28) | **5.06** (4.27) |
| a read with its read-set entry (8 per attempt) | 21.07 (22.05) | 13.89 (13.45) | 11.86 (12.04) |
| a read with its read-set entry (64 per attempt) | 20.14 (20.23) | 13.74 (13.24) | 11.40 (11.50) |
| a re-read of a recorded location | 19.78 (20.03) | 9.95 (9.84) | 10.13 (10.16) |
| a redo write (8 per attempt) | 11.69 (11.26) | 6.14 (6.21) | 7.35 (7.16) |
| a redo write (64 per attempt) | 12.32 (12.44) | 10.04 (10.23) | 12.47 (12.40) |
| a rewrite of a buffered location | 9.02 (9.01) | 4.55 (4.57) | 5.07 (5.35) |
| a commit of one written location | 16.21 (16.45) | 12.70 (12.84) | 12.74 (13.15) |
| the same without the tick | 14.35 (14.71) | 11.04 (11.03) | 11.02 (11.36) |
| a commit, per further written location | 12.98 (14.08) | 9.70 (9.98) | 9.33 (8.47) |
| a commit, per read location validated | 3.16 (3.33) | 3.07 (3.05) | 2.39 (2.07) |
| a read-version extension at a read set of 1 / 8 / 64 | 9.96 / 28.54 / 125.38 (9.21 / 30.19 / 163.63) | 7.66 / 27.18 / 176.36 (7.50 / 21.41 / 204.68) | 4.93 / 17.71 / 116.70 (4.70 / 20.13 / 115.57) |

Every row within 1.2 ns of M8.0's in the same session but the read-version extensions, which spread
as P1.3 found them, and **an attempt's begin and read-only commit, 0.75 to 0.81 ns dearer on all
three kinds of location** (5.06–5.26 ns against 4.27–4.51; pass 1 4.25–4.36): a cost of the
attempt's own record that M8's later slices added — not located further, 0.8 ns of the empty
transaction's 852. **Reads at 1, 4 and 16 threads** (`readers`): pass 1's within 8 % (1 000 `var`
bindings 5.59 / 6.79 / 24.07 ns, cells 15.74 / 16.19 / 30.21). **The false-sharing probe**: the
private lines' rows within 5 % of pass 1's, the contended ones within the ±13 % they spread from run
to run (neighbouring `var` bindings 107.7 ns a write at 15 writers against 105.7, one class's
neighbouring class-side slots 1 537.0 against 1 549.8; the kernel image's fixtures 51.2 and 94.2 at
three writers against 46.6 and 108.7): neighbours still pay 8 to 260 times a private write.

### Speculative bookkeeping (ADR-020 Q.1: `family_costs`)

`family_costs --runs 5` on the candidate (its bench, its `manytalk` over its image; Hold F1):
`--only layers,members` (09:40, 2.9 / 3.1 and 2.6 / 2.9 %), `--only reads` (09:41, 2.9 / 4.0 %),
`--only parks --parks-members 2000,10000` (09:44, its second run, 4.1 / 1.6 %; the first marked at
its closing reading, 9.1 %) and `--only acceptor,witness,heap` (09:40, 4.1 / 2.4, 3.6 / 3.2, 2.4 /
2.7 %), against pass 1 and P1.3:

| measurement | the candidate | pass 1 (M8.0) | P1.3 |
|---|---:|---:|---:|
| an empty `atomicNested:` layer over the block, ns | 760 | 770 | 755 |
| a flattened `atomic:` inside the attempt over the block, ns | 520 | 520 | 515 |
| a layer's undo-logged write, its merge included / the attempt's own / a discarded layer's, ns per entry | 47.0 / 48.5 / 47.5 | 50.5 / 48.5 / 46.0 | 51.5 / 44.0 / 47.0 |
| a member's overhead, empty body, one worker: M4 / window 0 / window 16, µs | 0.39 / 0.83 / 0.85 | 0.39 / 0.85 / 0.89 | 0.38 / 0.80 / 0.81 |
| the same on the reference executor, µs | 0.66 / 1.93 / 1.61 | 0.66 / 1.92 / 1.65 | 0.64 / 1.78 / 1.56 |
| 2 000 000 reads over eight environment sizes: ordinary / outer attempt / own redo / D / P / base, ms | 430 / 433 / 404 / 418 / 416 / 454 | 430 / 442 / 413 / 424 / 424 / 461 | 436 / 443 / 415 / 427 / 428 / 465 |
| an establishment: empty / 16 reads / 256 reads, ns | 10.8 / 161.3 / 1 607.7 | 10.6 / 181.0 / 1 626.2 | 12.3 / 164.7 / 1 611.7 |
| an establishment: 16 / 256 redo entries, ns | 67.8 / 1 092.0 | 67.6 / 888.6 | 67.3 / 869.9 |
| an establishment: 16 / 256 undo entries, ns | 23.5 / 578.0 | 24.6 / 631.1 | 23.7 / 577.4 |
| an establishment: 16 / 256 verdict entries, ns | 26.6 / 257.7 | 29.1 / 266.3 | 20.9 / 257.6 |
| a candidate's 16 / 256 reads with their datums, ns | 345.6 / 3 032.0 | 347.5 / 3 036.5 | 336.5 / 3 070.5 |
| R_est's deduplication, 1 / 16 / 2 000 members per input, ns | 163.9 / 115.4 / 110.7 | 163.4 / 116.0 / 111.6 | 164.5 / 116.9 / 113.4 |
| the fold of 256 / 4 096 members, µs | 24.50 / 252.46 | 24.54 / 251.00 | 24.71 / 252.38 |
| a family extension, 0+0 / 64+0 / 0+64 / 512+512 / 4 096+4 096 retained reads, ns | 9.1 / 220.7 / 195.6 / 3 129.4 / 25 241.0 | 9.2 / 222.7 / 201.6 / 3 195.1 / 25 985.4 | 9.1 / 223.2 / 202.6 / 3 209.7 / 25 605.5 |
| the witness: a verdict entry recorded / dropped, ns | 5.38 / 4.21 | 5.38 / 4.21 | 5.48 / 4.45 |
| the witness: a datum recorded / dropped; D.2's item 3 / item 2 per entry, ns | 3.51 / 2.48; 0.57 / 2.56 | 3.37 / 2.24; 0.57 / 2.75 | 3.32 / 2.24; 0.54 / 2.75 |
| a relabel after 1 000 / 10 000 / 100 000 members, in order / interleaved, ns | 32.9 / 30.2 / 27.7; 40.0 / 37.2 / 37.0 | 42.8 / 39.8 / 30.7; 41.4 / 37.4 / 37.5 | 30.9 / 28.7 / 26.4; 39.8 / 35.4 / 36.2 |

**Candidates parked at a preceding position's grant** (`parks`): ms for the four operations,
alternating run by run, and per member the parks' cost and the two denials under window 0; pass 1's
in parentheses.

| members | workers | predecessor's slot, window 0 | window 16 | successor's slot, window 0 | window 16 | the parks, µs per member | the predecessor's denial (window 0), µs per member | the successor's denial (window 0), µs per member |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 000 | 1 | 19 | 21 | 21 | 20 | **1.5** (16.0) | 9.5 (21.0) | 10.5 (31.5) |
| | 15 | 35 | 30 | 37 | 20 | 6.0 (18.5) | 17.5 (28.0) | 18.5 (39.0) |
| 10 000 | 1 | 100 | 107 | 107 | 104 | **1.0** (81.1) | 10.0 (58.8) | 10.7 (114.3) |
| | 15 | 177 | 147 | 187 | 103 | 5.4 (99.1) | 17.7 (68.7) | 18.7 (124.2) |

**The parks no longer grow with the family's size** (slice WS-A12.2, ADR-022 J row 4: an object's
range grants indexed by slot): a park costs 1.0 to 1.5 µs a member on one worker at 2 000 and at
10 000 members, where M8.0's grew from 16.0 to 81.1, and the two denials 9.5 to 10.7 µs where they
grew to 58.8 and 114.3; on 15 workers 5.4 to 18.7 µs, flat in the family's size. The rest of the
bookkeeping reads pass 1's and P1.3's within their noise — the in-process rows in this tree's own
bench binary (an establishment's 256 redo entries, 1 092 ns against 889 and 870, the one row more
than 10 % off both, the layout's: its 16 entries and the fold, which run the same code, read alike),
the in-order relabels back at P1.3's 28–33 ns.

**A member's overhead beside M8.0** (P2.1's 0.05 µs, recorded again: `family_costs --runs 5 --only
members`, the candidate's bench with the candidate's binary and image and with M8.0's, alternating
invocation by invocation; Hold F1, 09:44–09:46, every run quiet — the first candidate run at its
second try —, beside the run of `layers,members`), µs per invocation of an empty body, K = 200 000:

| executor | operation | the candidate: three runs | M8.0: two runs |
|---|---|---:|---:|
| one parallel worker | M4's invocation, outside a transaction | 0.39 / 0.39 / 0.38 | 0.38 / 0.39 |
| | members inside `Transaction atomic:`, window 0 | 0.83 / 0.84 / 0.82 | 0.90 / 0.87 |
| | the same, window 16 | 0.85 / 0.88 / 0.86 | 0.88 / 0.91 |
| the reference executor | M4's invocation | 0.66 / 0.66 / 0.66 | 0.65 / 0.66 |
| | members, window 0 | 1.93 / 1.90 / 1.91 | 1.86 / 1.91 |
| | members, window 16 | 1.61 / 1.60 / 1.59 | 1.64 / 1.61 |

**On the candidate a member costs what it cost before M8.0 or less**: 0.82 to 0.88 µs on one
worker, against M8.0's 0.87 to 0.91 beside it and the release tree's 0.82 to 0.85 in P2.1's
session; on the reference executor within 0.07 µs of M8.0's either way. P2.1's 0.05 µs, M8.0's own,
does not survive on the candidate; a profile, which a 0.05 µs difference a member would not show
cheaply, was not taken.

### Conflict recovery (ADR-019 B.6, D.8; ADR-020 E: `tx_costs`, `commit_clock`, `family_costs`)

**An internal retry** (`tx_costs --only retry`, in-process over the candidate's crates; Hold F1,
09:30, 3.6 / 3.1 %), µs, pass 1's in parentheses: rollback 0.08 (0.12) with 1 undo entry, 0.33
(0.38) with 101, 2.17 (2.42) with 1 001, 20.33 (22.92) with 10 001, 0.08–0.12 (0.12) whatever was
allocated (8 KiB to 1 MiB), 0.25 (0.25) with 1 000 cells read and written; re-entry 0.79–0.88
(0.79–0.92), 64 backoff yields: **a retry costs 0.08 µs plus 2.0 ns per undo entry replayed**
(pass 1 and P1.3 0.12 µs plus 2.3 ns).

**D.8's workload** (`commit_clock`, the TM alone over the candidate's crates; Hold F1, 09:36, every
section quiet: 2.7 / 2.6, 3.2 / 2.7, 2.9 / 2.6 %): M commits per second, pass 1's in parentheses.

| workload | workers | tick, M/s | no-tick, M/s | no-tick / tick | aborts + extensions per commit, tick / no-tick |
|---|---:|---:|---:|---:|---:|
| cells, disjoint | 1 | 3.04 (2.96) | 3.01 (2.97) | 0.99 | 0 / 0.141 |
| cells, disjoint | 15 | 13.07 (13.23) | 32.34 (29.85) | **2.47** (2.26) | 0 / 0.053 |
| cells, 1 024 | 15 | 8.61 (8.67) | 10.54 (10.82) | 1.22 | 0.356 / 0.532, **+50 %** (0.345 / 0.523, +51 %) |
| cells, 64 | 15 | 1.44 (1.43) | 1.64 (1.63) | 1.14 | 4.385 / 5.416 (4.335 / 5.398) |
| cells, one id per attempt, disjoint | 15 | 12.45 (12.58) | 16.07 (15.89) | 1.29 | 0 / 0.039 |
| cells, one id per attempt, 1 024 | 15 | 8.41 (8.44) | 10.16 (10.14) | 1.21 | 0.344 / 0.486 (0.341 / 0.485) |
| stripes, disjoint | 1 | 4.79 (4.86) | 4.78 (4.82) | 1.00 | 0 / 0.141 |
| stripes, disjoint | 15 | 12.67 (12.96) | 36.23 (33.52) | 2.86 (2.59) | 0.002 / 0.060 |
| stripes, 1 024 | 15 | 7.33 (7.45) | 9.08 (9.15) | 1.24 | 0.319 / 0.493 (0.316 / 0.492) |

**D.8's rule decides as before: the tick stays** — no-tick more than doubles the disjoint commits at
15 workers (×2.47), but raises aborts plus extensions by 50 % on the 1 024-location mix, where the
rule allows 20 %. Every rate with the tick reads pass 1's within 3 %; the wasted work per commit
(D.9) is unchanged: on 1 024 cells at 15 workers 1.70 reads and 0.80 writes of aborted attempts
with the tick, on 64 cells 24.8 and 9.8 (pass 1 1.65 and 0.78, 24.5 and 9.7).

**Closed children** (`family_costs --runs 5 --only recovery` and `--only conflict`, Hold F1, 09:39
and 09:38, 2.5 / 2.1 and 2.6 / 3.1 %): under window 16 on the section's one worker, members of 0
and 16 redo entries never re-execute (20 000 executions for 20 000 members); 256 redo entries
re-execute 19 999 of 20 000 members, **85.1 µs a re-execution** beyond window 0 (pass 1 86.4, P1.3
85.8); a doom costs the work it discards and nothing measurable beyond it, −3 to 4 ms with 0 and 64
redo entries. Under full conflict — 50 000 bodies of 10 µs each incrementing one counter, the
inline loop 482–496 ms — window 0 runs at 0.86, 0.86, 0.88, 0.85 and 0.88× on 1, 2, 4, 8 and 15
workers (pass 1 0.83, 0.82, 0.83, 0.82, 0.84×) and window 16 at 0.86, 0.71, 0.58, 0.52 and 0.51×
(0.82, 0.66, 0.56, 0.50, 0.48×); every candidate's datum of the counter is contradicted, so the
window never beats serial readiness there (ADR-020 J.2), as before.

### Fallback progress

Not applicable to this baseline: it is measured with the flag off, and restricted Level 0 is off by
default and enabled only by `--level0` (D49; ADR-022 A.2). What the flag costs when its attempts
are dropped — the thrash factor, H.2's suppression — is the next section's `thrash` row.

### Result and failure publication (ADR-019 L.3–L.7: `tx_costs`' failures; children: `sched_costs`)

**A failure across a transaction's boundary** (`tx_costs`' `failures`, the command of "Transaction
tracking", Hold F1, its third run, 09:30, 4.4 / 2.8 %; the reserved failure with the candidate's
fault-injection build): µs per failure, 20 000 failures per loop, the two builds alternating round
by round; pass 1's and P1.3's added costs beside them.

| failure | the candidate: outside / inside | added beyond the empty transaction | M8.0: outside / inside | added | pass 1: added | P1.3: added |
|---|---:|---:|---:|---:|---:|---:|
| `Error signal: 'boundary'` (typed) | 1.55 / 16.70 | **14.30** | 1.55 / 16.65 | 14.24 | 14.25 | 14.11 |
| `ConformancePayloadFailure`, 0 / 64 / 1 024 elements | | 16.20 / 17.30 / 27.00 | | 14.85 / 16.89 / 29.25 | 14.75 / 16.85 / 29.05 | 14.71 / 16.81 / 29.06 |
| the reserved failure (L.7), against the same abort under a governor that never fires | 17.40 / 15.25 | −2.15 | — | — | −1.95 | −1.90 |

An exported failure costs 14.30 µs at the boundary on the candidate and 14.24 on M8.0 beside it
(pass 1 14.25, P1.3 14.11), and the reserved failure 2.15 µs less than a normal export. The payload
rows read within 2.3 µs of M8.0's either way (16.20 against 14.85 µs with 0 elements, 27.00 against
29.25 with 1 024), the spread of these loops of 20 000 failures in one run.

**An independent child's result or failure**, observed (`sched_costs --runs 5 --only publication`,
Hold F2, 09:55, its second run, 2.4 / 1.9 %; the first marked at one reading): 20 000 round trips on
one parallel worker, each creating the child, running it, settling it and observing it; medians of
5, the rows alternating; pass 1's in parentheses.

| publication | µs per round trip | beyond the plain future's, µs |
|---|---:|---:|
| a SmallInteger through `value`, `([ i ] future) value` | 1.90 (1.90) | — |
| the same through `awaitOutcome` (an `Outcome` as data) | 1.90 (1.95) | 0.00 (0.05) |
| a value validated for repeated sharing, `([ i -> 2 ] future) value` | 3.00 (3.00) | 1.10 (1.10) |
| a transfer result and its claim (`TransferResult build:`, the unit escrowed, `claim`) | 14.70 (14.55) | 12.80 (12.65) |
| a failed future's typed reconstruction (`Error signal:`, handled around `value`) | 8.85 (8.80) | **6.95** (6.90) |
| the same failure as data (`awaitOutcome`) | 7.20 (7.40) | 5.30 (5.50) |
| `ConformancePayloadFailure` with a bounded sequence of 64 elements, typed | 12.95 (12.95) | 11.05 (11.05) |

Every round trip reads pass 1's within 0.2 µs: a failure's export at the child's boundary and its
description about 5.3 µs, its typed reconstruction 1.65 µs more, 64 elements of payload 4.1 µs more.

### Garbage collection (§29.1, D31: `gc_costs`)

`gc_costs --runs 5` on the candidate (its bench, its `manytalk` over its image; Hold F2): `--only
heap` (10:12, 2.3 / 2.6 %), `roots` (10:14, 4.0 / 1.8 %), `rate` (10:15, its second run, 3.3 /
2.8 %; the first marked), `serial` (10:16, 2.3 / 2.1 %), `burst` (10:16, 4.7 / 2.6 %) and `--runs 1
--only soak` (10:17, 2.0 / 1.9 %); pass 1's in parentheses.

**Pauses over live heaps** (`heap`: a graph of 144-byte objects held by the invoker, one collection
forced to settle it, then R forced and timed; medians of 5, the worker counts alternating; ms per
forced collection):

| graph | objects | 1 worker, ms | 4 workers, ms | 15 workers, ms | live after, MB | ms per MB live | roots visited, 1 / 4 / 15 workers |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 MB | 73 000 | 7.30 (6.70) | 7.40 (6.80) | 7.60 (6.90) | 23.0 (21.5) | 0.32–0.33 | 2 464 / 2 581 / 3 010 (2 344 / 2 446 / 2 820) |
| 100 MB | 729 000 | 40.8 (38.7) | 41.3 (39.5) | 41.6 (39.5) | 118.0 (117.0) | 0.35 | |
| 1 GB | 7 282 000 | 354.4 (355.8) | 364.8 (361.6) | 368.2 (378.8) | 1 069.0 (1 067.5) | 0.33–0.34 | |

**0.32 to 0.35 ms of pause per MB live**, as on M8.0's base and 0.1.0's; the image's own live heap
is 1.5 MB larger (580 classes and 6 964 methods against 547 and 6 322 at 0.1.0, M8's corpus), so
every collection copies about 0.5 ms more, and a collection visits 120 to 190 roots more.

**Pauses against the root set** (`roots`, in-process on the booted image under the reference
executor, each kind grown to a burst's peak and released; pauses the mean of 5 forced collections):

| kind (records at the peak) | pause at the base / the peak / after the release, ms | ms per 10⁴ roots | the traces after the release beyond the base, µs |
|---|---:|---:|---:|
| children, futures parked on a gate (10 000) | 3.69 / 5.60 / 3.91 (3.34 / 5.12 / 3.35) | 0.09 (0.08) | 0.3 (0.2) |
| endpoints, pending `TransferReceiver`s (10 000) | 3.63 / 3.98 / 3.65 (3.18 / 3.44 / 3.14) | 0.12 (0.09) | 0.3 (0.1) |
| leases and grants, forks under a read-only borrow (10 000) | 3.63 / 6.19 / 3.65 (3.21 / 5.70 / 3.17) | 0.12 (0.11) | 0.2 (0.5) |
| actors, idle, then closed (4 000) | 3.64 / 3.93 / 3.63 (3.14 / 3.36 / 3.31) | 0.12 (0.09) | **1.4** (1.5) |
| regions, explicit `OwnedRegion`s (10 000) | 3.61 / 4.21 / 3.64 (3.43 / 3.83 / 3.20) | 0.60 (0.40) | 0.6 (0.6) |

Live records cost the pause what they cost on M8.0's base — 10 000 live obligations 0.3 to 2.6 ms
—, and **the roots that follow a peak** at most 1.4 µs after the release (the actor table's walk to
its high-water mark), 0.04 % of a pause: E.4 (g)'s outcome stands. The base pause, the booted
image's own heap, is 3.6 to 3.7 ms (pass 1 3.1 to 3.4): the image's growth.

**Collections against the allocation rate** (`rate`: G.5's 10 µs bodies, K = 100 000, each
allocating 16 Arrays of 16 slots, 220 MB per operation; medians of 3):

| bodies | workers | elapsed, ms | collections | allocated, MB/s | the pauses' share |
|---|---:|---:|---:|---:|---:|
| allocating callbacks | 1 | 1 489 (1 459) | 7 | 148 | 1.9 % (2.0 %) |
| | 4 | 410 (400) | 7 | 536 | 7.3 % (7.6 %) |
| | 8 | 231 (219) | 6 | 951 | 11.2 % (8.7 %) |
| | 15 | 149 (141) | 4 | 1 475 | **11.9 %** (10.9 %) |
| allocating futures | 1 | 1 723 (1 719) | 8 | 128 | 1.9 % (1.8 %) |
| | 4 | 528 (515) | 8 | 416 | 6.3 % (6.1 %) |
| | 15 | 515 (506) | 8 | 427 | 6.5 % (6.3 %) |

**The pauses' share of G.5's run** (`serial`: G.5's program verbatim, compute-only callbacks;
medians of 3, the rows alternating): one collection during the 10 µs operation, a pause of 4.9 to
5.1 ms over a live heap of 14.0 MB (pass 1 4.1 to 4.6 over 12.5) — 0.47 % of the operation on one
worker, 1.89 % on four, **5.00 % on 15** (pass 1 0.40, 1.73, 4.65 %) —; 9.94 % of the 1 µs
operation on 15 workers (9.21 %); none during the 100 µs one.

**The collection after a burst of G.5's members** (`burst`; E.4 g's row): inside one transaction on
15 workers the first collection after the operation pauses 4.01 ms and the next 3.92, a residue of
0.08 ms (pass 1 0.11), 2.1 % of the first pause; outside a transaction 0.08 (0.06); on one worker
0.13 and 0.17 ms (0.09, 0.06), 3.2 and 4.1 % — under E.4 (g)'s 5 % in every row.

**The pauses' share of the stage-6 soak's selection** (`gc_costs --runs 1 --only soak`, 10:17, 2.0 /
1.9 %): one pass composed as P1.3's, P1.4's and pass 1's sections composed it — the 40 filters of
`scripts/stage6-gate.sh`, now 120 test classes, one `manytalk run --workers 15` per class, every
selected test once as a `Task`, `RuntimeDiagnostics collections` read around each class's tests —:
977 tests (134 not succeeding here: skips and the plain build's injection tests) in 6.13 s of
tests, 178 collections, 659.1 ms of pauses, 3.70 ms each — **10.8 % of the tests' time** (pass 1
10.9 %, 193 collections of 3.30 ms in 5.86 s over 925 tests).

### E.4's rows: the ASCII kind, the subdivisions' batch, class-side objects

P1.3's E.4 decided its eight items and F.4 (the table of its section stands); this pass reads again
the rows two of them built and the one F.4 recorded, as pass 1 did, the candidate and M8.0
alternating run by run where the bench takes two builds.

**E.4 (b), constant-time indexing of long strings** (`sched_costs --runs 5 --only strings --offsets
8 --build cand=… --build m80=…`, Hold F2, 10:02, its second run, 2.7 / 2.5 %; the first marked at
one reading): every row the median over eight word offsets of its String, the rows and the builds
alternating run by run, one worker; ns per call, pass 1's in the last column.

| string | send | characters | the candidate | M8.0 | pass 1 (M8.0) |
|---|---|---:|---:|---:|---:|
| ASCII (`a`) | `at:` | 16 | 186.0 | 186.9 | 186.9 |
| ASCII | `at:` | 1 024 | 175.5 | 177.4 | 178.3 |
| ASCII | `at:` | 16 384 | **175.5** | 176.4 | 177.4 |
| non-ASCII (`ä`) | `at:` | 16 | 209.8 | 210.8 | 210.8 |
| non-ASCII | `at:` | 1 024 | 885.0 | 881.2 | 858.3 |
| non-ASCII | `at:` | 16 384 | 10 620.1 | 11 291.5 | 10 986.3 |
| ASCII | `size` | 16 | 175.5 | 175.5 | 177.4 |
| ASCII | `size` | 1 024 | 165.0 | 165.9 | 166.9 |
| ASCII | `size` | 16 384 | **160.2** | 160.2 | 160.2 |
| non-ASCII | `size` | 16 | 190.7 | 189.8 | 190.7 |
| non-ASCII | `size` | 1 024 | 839.2 | 869.8 | 824.0 |
| non-ASCII | `size` | 16 384 | 11 108.4 | 11 535.6 | 11 047.4 |
| ASCII but the last (`ä` last) | `at:` | 16 384 | 238.4 | 239.4 | 242.2 |
| ASCII but the last | `size` | 16 384 | 4 577.6 | 4 577.6 | 4 516.6 |

**The prefix check's share of the ASCII loop at 16 K: −6.0 % on the candidate** ((175.5 − 186.0) /
175.5; M8.0 −5.9 % beside it, pass 1 −5.4 %, P1.3 −5.9 %): at most 10 %, as E.4 (b) asks after its
build. The non-ASCII rows decode their prefix as before (within 6 % of M8.0's either way, the noise
of rows decoding thousands of characters a call).

**E.4 (f), fresh subdivisions without the tables' write lock** (`sched_costs --runs 5 --only
subdivisions --build cand=… --build m80=…`, Hold F2, 10:10, its second run, 3.1 / 2.4 %; the first
marked at its closing reading): G.5's program (K = 100 000 bodies of L = 50) with compute-only
callbacks and with callbacks that each allocate one small object — the callback's first allocation,
which takes its default lease's subdivision record from its worker's batch —, medians of 3, the
programs and the builds alternating run by run; each program's speed-up over its own inline loop.

| workers | the candidate: compute-only (inline / elapsed, ms), allocating | share | M8.0: compute-only, allocating | share |
|---:|---|---:|---|---:|
| 1 | 0.94× (960 / 1 022), 0.94× (1 064 / 1 129) | 100.3 % | 0.93× (931 / 997), 0.92× (1 038 / 1 128) | 98.5 % |
| 2 | 1.82× (965 / 530), 1.84× (1 081 / 588) | 101.0 % | 1.67× (945 / 565), 1.78× (1 049 / 588) | 106.7 % |
| 4 | 3.52× (953 / 271), 3.65× (1 092 / 299) | 103.9 % | 3.69× (957 / 259), 3.54× (1 055 / 298) | 95.8 % |
| 8 | 6.51× (989 / 152), 6.49× (1 084 / 167) | 99.8 % | 6.53× (947 / 145), 6.20× (1 047 / 169) | 94.9 % |
| 15 | 9.86× (976 / 99), 10.02× (1 082 / 108) | **101.6 %** | 9.91× (922 / 93), 9.76× (1 054 / 108) | **98.4 %** |

**Allocating callbacks reach 101.6 % of compute-only callbacks' speed-up on 15 workers on the
candidate** (M8.0 98.4 % beside it; pass 1 97.1 %, P1.3 95.1 and 98.5 %): E.4 (f)'s 90 % holds.

**F.4, shared allocation for class-side objects** (`sched_costs --runs 5 --only classSide`, Hold F2,
09:57, its second run, 2.5 / 3.0 %; the first marked at one reading): the SmallInteger 42 read a
million times through each form, one worker, medians of 5, the rows alternating; ns per read beyond
the loop's, pass 1's in parentheses: item 4, a slot of a shared region's object, **177** (185); a
`var` class variable through its class method 158 (169), a class-side `var` slot 163 (173); item 1,
a process-local value 271 (268), a dynamic binding's default 127 (130); item 2, a bound write-once
cell 267 (267); item 3, a `SharedCache` lookup 1 488 (1 564); a `SharedDictionary` read 1 621
(1 646). The shared region costs 1.4× a dynamic binding's default, gains 8× over a `SharedCache`
lookup and 1.5× over a process-local or write-once read — no 2× gain over items 1–3 —, so F.4's
outcome stands: **recorded, nothing adopted**.

### The tag budget's horizon and the soak's composition (E.4 h; ADR-022 J row 5)

**What the number means since slice WS-A12.3**: a full collection returns the retired tags no live
object carries, and they are issued again before the lineage's high-water mark grows, so 0.1.0's
horizon — a lineage spent after its 2³² − 3 tags — is now a bound on the tags held at once: the
time a workload needs to spend the budget **between two full collections** (A12.3's notes). The
bench reads it as before, `remaining` over the rate.

**The tags** (`sched_costs --runs 5 --only horizon`, Hold F2, 10:21, 2.6 % before, 4.2 % after; the
budget read around the operation; medians of 5, the workloads alternating run by run; pass 1's in
parentheses):

| workload | workers | operation, ms | tags issued | tags per second | horizon at that rate without a collection, hours |
|---|---:|---:|---:|---:|---:|
| G.5's program, 10 µs bodies, compute-only callbacks (K = 100 000) | 1 | 1 037 (1 014) | 0 | 0 | — |
| | 15 | 99 (96) | 0 | 0 | — |
| the same, each callback allocating one small object (E.4 f) | 1 | 1 132 (1 137) | 100 000 | 88 339 (87 951) | 13.5 (13.6) |
| | 15 | 108 (114) | 100 000 | 925 926 (877 193) | **1.3** (1.4) |
| ADR-011's futures demo, 10 µs bodies (100 000 futures in batches of 10 000) | 1 | 1 307 (1 301) | 0 | 0 | — |
| | 15 | 465 (463) | 0 | 0 | — |

Allocating callbacks would spend the budget in 1.3 hours on 15 workers and 13.5 on one without a
collection — such a workload collects about every half second (A12.3's sustained probe) —,
compute-only callbacks and futures spend none. The stage-6 soak's selection, composed as before (the
40 filters of `scripts/stage6-gate.sh`, now 120 test classes, a `manytalk run --workers 15` per
class, every test a `Task`, three passes), issues **8 490 tags per pass** over the 118 classes
counted, that is per seed (pass 1 8 432 over 110), 6 402 retired by the class's last reading. Two
classes are not counted. `ActorDiagnosticsTest` (the selection's second of 120, 3 tests): its
`testKnownAndUnknownEdgesAreDistinguished` fails in the composition's second and third passes ("the
awaited condition never held") on M8.0 as on the candidate (a light doit of the composition beside
the hold, data), but where M8.0's run answered, the failures counted as tests not succeeding, the
candidate's run ends at an unhandled `TestFailure` (exit 1) before it answers, so the class's tags
go uncounted — pass 1 counted it. And `TaskSchedulingTest` (the 107th, 9 tests), whose later pass
again waits on a checkpoint an earlier one arrived at until `run`'s step budget is spent, as in
every pass since pass 1. The soak itself runs every class's tests seed by seed, each in a process of
its own, and passes them.

**The soak's own wall time** (`manytalk test --parallel --seeds 1..100` with the gate's filters,
Hold F2, 10:29, from a reading of 3.8 %, 3.0 % after): 993 tests, 902 passing and 91 skipped here,
in 227.6 s, **2.28 s a seed** (pass 1 1.97 over 931 tests; P1.4 1.95). At 8 490 tags a seed, 3 730
tags a second: the budget would last 320 hours of soaking without a collection, and the soak's tests
collect many times a second (178 collections in 6.13 s of tests, `gc_costs`' composition). The
gate's 1 000 seeds spend 8.5 million tags, 0.2 % of the budget, all of them reissuable.

**The known limits' sentence**, as A12.3 wrote it for the release, with this pass's numbers:
*An image lineage holds at most 2³² − 3 region tags at once: every full collection returns the
retired tags no live object carries, and they are issued again before the lineage's high-water mark
grows. A workload exhausts the budget only by spending it between two full collections — a
parallel callback or a future that allocates spends one tag, about 1.3 hours of such callbacks on
15 workers without a collection (13.5 on one), while such a workload collects about every half
second; compute-only callbacks and futures spend none, the stage-6 soak about 8 500 tags a seed.*

### What moved since M8.0's base and 0.1.0, and why where a slice explains it

Read against pass 1 (M8.0's base) and P1.3 (0.1.0's candidate), and against M8.0 run beside the
candidate in this pass's own holds where a row compares:

1. **Context establishment under a literal plan** (slice WS-B8.1, ADR-022 J row 3): `[ 7 ]
   futureUnder: #()` 2.50 µs against 13.90, one snapshot entry 2.75 against 24.85, eight 3.85
   against 202.50 — the plan a literal of the method, built once; a plan built at run time costs
   what it cost.
2. **The parks no longer grow with the family's size** (slice WS-A12.2, J row 4: an object's range
   grants indexed by slot): a park 1.0 to 1.5 µs a member on one worker at 2 000 and at 10 000
   members, where M8.0's grew from 16.0 to 81.1; the denials 9.5 to 10.7 µs where they grew to 58.8
   and 114.3.
3. **The horizon is a bound on the tags held at once** (slice WS-A12.3, J row 5): the same 1.3
   hours of allocating callbacks on 15 workers, now the longest stretch the budget allows between
   two full collections, which such a workload makes about every half second. The census that
   proves a retired tag absent flushes every authority cache when it frees one, so the suite's
   misses after a flush rose (0.095 % of its probes under the reference executor, 0.048 % at
   M8.0's base); the collisions stay at most 0.000 81 % of the probes, six hundred times under E.4
   (a)'s 0.5 %.
4. **The image grew** (580 classes and 6 964 methods; M8's corpus, the weak references' concept
   and runtime, the stage-7 package): a collection copies about 0.5 ms more (the base pause 3.6 to
   3.7 ms against 3.1 to 3.4), its pause per MB live unchanged at 0.32 to 0.35 ms; the soak's
   tests pay 10.8 % of their time to the collector (pass 1 10.9 %), G.5's 10 µs operation on 15
   workers 5.0 % (4.65 %), the allocating callbacks 11.9 % (10.9 %).
5. **An attempt's begin and read-only commit costs 0.8 ns more** at the TM's level (`tm_costs`,
   5.06 to 5.26 ns against M8.0's 4.27 to 4.51 beside it) — not located; an empty transaction at
   the image level costs 0.85 µs on both trees. A retry costs a little less (0.08 µs plus 2.0 ns
   per undo entry, pass 1 0.12 plus 2.3).
6. **The checks read as at M8.0's base**: 10.28×, 8.80× and 5.60× against pass 1's 9.99×, 8.41× and
   5.76× (M8.0 beside them 9.79×, 8.27×, 5.59×), the candidate's inline loops 0.9 to 5.5 % slower
   than M8.0's at three sizes of the environment and its operations within 4 % — the binaries'
   layouts, the work unchanged; D38's row 0.52 to 0.60 above its check at every size.
7. **A member costs what it cost before M8.0**: 0.82 to 0.88 µs on one worker against M8.0's 0.87
   to 0.91 beside it — P2.1's 0.05 µs, M8.0's own, does not survive on the candidate.
8. **Unchanged**, within their noise of pass 1's and of M8.0's in the same runs: C.1's `Plain` loop
   (10.9 to 11.8 % below e4b4bfb), the owned loops, the transaction's costs at the image level and
   on the real heap but item 5's, D.8's workload and its rule, the closed children's recovery and
   full conflict, the establishment and the witness in-process, the read path, every round trip,
   an exported failure and the publications, the ASCII kind (E.4 b), the subdivisions' batch (E.4
   f), the class-side forms (F.4). ADR-011's futures demo reads 3.6 µs a future on one worker
   against 3.1 — the difference of two one-second loops; a future's round trip timed alone reads
   pass 1's 1.9 µs.

## ManyTalk 0.2: restricted Level 0 behind `--level0` (pass 3, the release candidate 09ca93fc)

ADR-022 G.1, G.3 and G.6, slice WS-P2.3 (M8's round 3): every row of G.1 with the flag on against
the flag off in one binary, on 0.2.0's release candidate — the tree of the section above, which
has since P2.2's c28a66e slices WS-L1.4 (a send that finds its table full runs inline at once; the
floor of 15 µs from an attempt's issue), WS-L1.5 (four levers: a refused candidate teaches the
predictor, an accepted slot freed at its acceptance, a cap of 2 on the back-off after a drop, a
floor of 5 µs on an attempt's own run), WS-C9.1 (the corpus reviewed for Level 0) and WS-L1.6 (a
send to `self` a read of the receiver) —: **the release's flag-on numbers**, the ones the README,
the CHANGELOG and getting-started's sections 11 and 12 state (G.3). Its heading does not name the
§34.4 baseline, so `tools/baseline_check.py` reads the section above. P2.2's section holds the
go/no-go table the owner decided on (D49: the flag kept, off by default); this one gives its rows
again on the candidate and what P2.2 left to this pass — the decisive kernels' layout groups, the
4-way kernel's slower group, the corpus's cost measured rather than derived.

**Commit:** `09ca93fc` — the candidate's `manytalk` over its image (the section above's binaries
and conditions) and its own `level0_costs`.

**Method** (G.2): P2.2's. The flag on and off alternate run by run in one binary, the first of a
pair alternating round by round; one warm-up of each, then the median of 5. Every timed run is
bracketed by a CPU reading before and after it (the bench's `Bracketer`), a run read at 5 % or more
is repeated once and, when both tries were, kept and marked; every run's readings are in the
command's output, and every ratio comes with its range over the paired runs (round k's flag-off run
against its flag-on run). Every candidate send stands in a method of its own, and every doit waits
with candidacy off until the image's actors are idle (P2.2's two fixes). The decisive kernel rows
and the idle rows run at three sizes of the process's environment (`--pads 0,1280,2560`: E.2's
trap). The holds, each in the integrator's window, under the lock as above:

| hold | the lock | the first quiet reading | commands: their times, timed runs (repeated, kept marked) and readings |
|---|---|---|---|
| L1 | 2026-11-01 10:35:44–10:59:14 (23.5 min) | 10:35:46, 2.6 % | `kernels --bodies 10,100 --ways 4,8 --executors 15 --pads 0,1280,2560` 10:35:48–10:51:33: 240 runs (24, 20), 1.6–31.0 %; `thrash` 10:51:35–10:55:47: 60 runs (7, 6), 1.4–16.2 %; `attempt,handoff` 10:55:49–10:57:31: 30 runs (1, 1), 2.2–5.3 %; `collect` 10:57:33–10:59:14: 20 runs (5, 5), 1.7–18.3 % |
| L2 | 11:00:15–11:44:57 (44.7 min) | 11:00:17, 3.2 % | `idle --pads 0,1280,2560`, all five rows, 11:00:19–11:21:02: 150 runs (48, 42), 1.9–21.7 %, the section marked at its closing reading (5.4 %); `kernels --bodies 100`, every row at 0 bytes, 11:21:07–11:44:57: 300 runs (120, 99), 2.0–26.1 %, marked at both readings (5.2 %) — the machine at 3 to 5 % for the whole hold |
| L3 | 11:50:54–12:02:54 (12.0 min), stopped; 12:05:17–12:57:45 (52.5 min) | none in the first: another slice's `scripts/check.sh`, begun at 11:44:58 in the gap after L2, held the machine above 5 %, and the hold was stopped before its 25-minute rule would run it anyway, nothing run; 12:05:42, 2.1 % | `suite_hold.py`, the parallel executor, 12:05:44–12:12:13: 10 runs (2, 2), 1.6–12.9 %; `corpus` 12:12:15–12:50:59: the commands 40 runs (19, 17), 1.8–33.6 %, the workloads 20 runs (19, 18), 4.0–43.1 %; `suite_hold.py`, the reference executor, 12:51:18–12:57:45: 6 runs (6, 5), 3.2–17.2 % — from about 12:45 a `com.apple.WebKit` process at about 94 % of a core and WindowServer, the desktop's own work |

### What the release states (G.3), and G.1's rows at a glance

**The honest expectation G.3 asks the README and the CHANGELOG to state, with this pass's numbers**:
restricted Level 0 wins on several independent pure sends inside one method — on 15 workers four
sends of 100 µs bodies run **3.1×** and eight **5.1×** faster, four of 10 µs bodies **1.5×** and
eight **2.0×** (eight of 1 000 µs 6.4×, P2.2's) —, sends whose own run is under the predictor's
floor of 5 µs stay inline; loops, collections and transaction-heavy code gain nothing (`collect:`
0.99–1.00×; nothing speculates inside `Transaction atomic:`); with nothing taken the flag costs
nothing measurable (the idle loop's five rows −1.30 to +0.38 %, G.5's 2 %); a workload whose every
attempt a guard drops runs at 0.98–1.00× its flag-off time, the predictor suppressing its method
after three drops; and code the summary takes for pure but that reads mutable state pays:
the corpus's own tests run **4.7 %** longer under the flag (the 1 726 tests both settings pass,
the parallel executor, 1.039–1.049× over five rounds; P2.2 measured 10 to 12 % on c28a66e), from
attempts dropped and their sends run again in compiler-like code, the soak's selection 1.25× its
wall time with its 47 flag-only tests on each seed (its common tests are the release tree's
re-check's); the fixpoint neither gains nor loses (0.99×).

| G.1 row | this pass (09ca93fc) | P2.2 (c28a66e) | what moved, and the slice that moved it |
|---|---|---|---|
| `kernels` | 100 µs bodies on 15 workers: the 4-way **3.10–3.16×**, the 8-way **4.96–5.15×**, both receivers, every size and both holds; 10 µs bodies: the 4-way **1.51×** and **1.52×**, the 8-way **1.98×** (medians of three sizes) | 3.15× and 3.45×, 5.10× and 5.53× (the class rows' flag-off loop in a slower layout group); 10 µs bodies 0.98–1.01× | the 10 µs kernels speculate: WS-L1.5's lever 4 (the floor on an attempt's own run, 5 µs); the 100 µs kernels unchanged, the receivers' 8 % gap a layout's |
| `idle` | the verbatim loop −0.26 %, over a rejected method −0.25 %, over a pure one −1.30 %, a suppressed callee +0.38 %, the loop's own frame (`full`) **+0.03 %** (medians of three sizes) | −0.29 %, −0.22 %, −0.65 %, −0.49 %, **+3.03 %** | the full table gone: WS-L1.5's lever 2 frees an accepted slot at its acceptance (WS-L1.4's fail-fast had taken it to +1.97 %) |
| `thrash` | **0.98–1.00×**; 3 drops, 6 candidacies counted down, 19 989 of 20 000 sends never considered | 1.00–1.02×; 11 drops, 2 046 counted down, 17 933 | WS-L1.5's lever 3: a cap of 2 on the back-off after a drop |
| `attempt` | 1.02× and 1.01× on 1 and 15 workers: 44 and 146 attempts of 200 000 sends, 25 and 20 ns a send of the suppressed method | an attempt 0.86 and 1.37 µs (`nosupzo`, every send attempted); a suppressed send 5–15 ns | — (the stream defaults suppress a send observed at once; an attempt's own cost: the re-check's `nosupzo`) |
| `handoff` | 1.02×: 222 attempts, 10 ns a send of the suppressed method | a round trip 2.35 µs (`nosupzo`) | — (likewise) |
| `collect` | 0.99× and 1.00× | 0.99× and 1.00× | — (D.5: no gain in M8) |
| `corpus` | the 1 726 tests both settings pass **1.047×** (1.039–1.049), the parallel executor; 1.043× under the reference executor (marked, data); the fixpoint 0.99×; the soak's selection 1.25× its wall time, the 47 flag-only tests on each seed included (its common tests: the re-check below); the seeded workloads 1.03× and 1.01×; 78 909 candidacies, 21 239 attempts and 5 658 drops in the composed soak pass | the suite's common tests +10.0 to +12.1 % (Holds 5 to 7); the soak's selection 1.14× on its common tests; 2 257 287 candidacies, 31 374 attempts, 13 163 drops | WS-C9.1 (the corpus's walks) and WS-L1.6 (a send to `self` a read of the receiver) |

### The win: the kernels (G.1 `kernels`, G.5 rule i)

**The decisive rows over three environment sizes** (`level0_costs --runs 5 --only kernels --bodies
10,100 --ways 4,8 --executors 15 --pads 0,1280,2560`, Hold L1, 10:35–10:51, 2.7 % before, 2.3 %
after): the n-way kernel — `kernelN`'s n sends of `f1:` … `fn:`, odd ones over Integers and even
ones over Floats, each about the body's time — on 15 workers, class and ordinary receivers;
speed-up = flag-off time / flag-on time, medians of 5; P2.2's Hold 4 (c28a66e) in the last column.

| body | n | receiver | 0 bytes: off / on, ms | 1 280 bytes | 2 560 bytes | speed-ups, size by size | **median of the sizes** | paired runs, every size | P2.2 (c28a66e) |
|---|---:|---|---:|---:|---:|---|---:|---:|---:|
| 10 µs | 4 | class | 1 061 / 705 | 1 065 / 703 | 1 067 / 702 | 1.50×, 1.51×, 1.52× | **1.51×** | 1.47–1.55× | 0.99× |
| 10 µs | 4 | ordinary | 1 061 / 680 | 1 062 / 700 | 1 063 / 703 | 1.56×, 1.52×, 1.51× | **1.52×** | 1.47–1.57× | 0.98× |
| 10 µs | 8 | class | 1 058 / 534 | 1 055 / 533 | 1 053 / 542 | 1.98×, 1.98×, 1.94× | **1.98×** | 1.93–2.01× | 1.01× |
| 10 µs | 8 | ordinary | 1 057 / 534 | 1 055 / 531 | 1 055 / 533 | 1.98×, 1.99×, 1.98× | **1.98×** | 1.94–2.06× | 0.99× |
| 100 µs | 4 | class | 989 / 315 | 984 / 317 | 986 / 313 | 3.14×, 3.10×, 3.15× | **3.14×** | 3.08–3.18× | 3.45× |
| 100 µs | 4 | ordinary | 984 / 312 | 980 / 311 | 981 / 315 | 3.15×, 3.15×, 3.11× | **3.15×** | 1.83–3.20× | 3.15× |
| 100 µs | 8 | class | 979 / 192 | 980 / 195 | 976 / 192 | 5.10×, 5.03×, 5.08× | **5.08×** | 4.63–5.17× | 5.53× |
| 100 µs | 8 | ordinary | 979 / 192 | 978 / 197 | 977 / 193 | 5.10×, 4.96×, 5.06× | **5.06×** | 4.91–5.12× | 5.10× |

(P2.2's 10 µs figures are its Hold 7's on c28a66e, the stream defaults of then.) **On 15 workers
the 4-way kernel of 100 µs bodies runs 3.1× and the 8-way 5.1× faster with the flag, both
receivers; G.5's rule (i) asks 2× and 3×.** Every one of the 10 000 sends of a 100 µs row is
attempted and accepted, the continuation helping 126 to 159 of them in the 4-way rows and 5 to 12
in the 8-way, nothing suppressed. **10 µs bodies gain since slice WS-L1.5's lever 4** — the floor
of 5 µs on an attempt's own run, where P2.2's floor of 30 µs from the issue kept them inline —:
the 4-way kernel 1.51–1.52× and the 8-way 1.98×, 93 355 to 99 181 of their 100 000 sends attempted
and accepted, the rest counted down (819 to 6 266 suppressed candidacies a row).

**P2.2's layout groups, read from the paired runs** (its notes: the flag-off loop of the decisive
rows "in two layout groups about 8 % apart"). In P2.2's Hold 4 the class rows' flag-off loop ran
1 046–1 057 ms and the ordinary rows' 965–967, while their flag-on loops agreed (304–308 ms in the
4-way rows, 188–191 in the 8-way): the class receivers' 3.45× and 5.53× were a flag-off loop in
the slower group, not a faster flag-on. In this pass every flag-off run of the 100 µs rows falls
in one band — 968 to 993 ms over 60 runs, both receivers, all three sizes —, and the 10 µs rows'
in another, 1 046 to 1 076 ms (one run of 1 113), so the two receivers agree within 1.6 % at every
size (their medians within 0.4 %) and the paired ranges are narrow: 3.08–3.20× and 4.91–5.17× but
for two runs (below). Both loops run a little slower than P2.2's ordinary rows — the flag-off 0.4
to 2.5 % (976–989 against 965–972 ms), the flag-on 1 to 4 % (311–317 against 304–308 ms, 192–197
against 188–191). **The release's numbers are 3.1× and 5.1×**; P2.2's upper ends belong to that
layout.

**The 4-way kernel's slower group** (P2.2's Hold 6: the flag-on runs in two groups, about 305 and
350–364 ms, two to four runs of five in the slower, "a helper placed on an efficiency core"). In
this pass 29 of the 30 flag-on runs of the 4-way 100 µs rows fall within 307–320 ms; the one
outlier, 533 ms (the ordinary receivers at 2 560 bytes, the first round, a quiet run at 2.2 /
2.8 %), is the 1.83× of that row's range, and the 8-way rows' 4.63× is a marked run (214 ms at 8.6 /
13.9 %). The slower group did not recur. Across both holds the 4-way kernel's flag-on runs take 292
to 297 ms on 4 workers, 305 to 313 on 8 and 307 to 326 on 15 (the full table below), and the slow
outliers come on 15 workers only — 533 ms in Hold L1 and 405 ms in Hold L2 (a quiet run, 4.2 /
3.8 %), two of the 40 flag-on runs on 15 workers —, where the workers outnumber the 12 performance
cores; one on 4 workers (358 ms) is a marked run. That fits P2.2's reading, a helper on an
efficiency core, but does not prove it: no CPU number was recorded (WS-A11.6's instrumentation was a
scratch build), and two runs are too few to place. The 4-way kernel reads its best on four workers
(3.36–3.38× at pad 0; P2.2's Hold 1 3.44–3.70×) and loses a little at each step to 15.

**Every row of 100 µs bodies at pad 0** (`level0_costs --runs 5 --only kernels --bodies 100`, Hold
L2, 11:21–11:45: n = 2, 4 and 8, both receivers, the reference executor and 1, 4, 8 and 15
workers; the section marked at both of its readings, 5.2 %, and 99 of its 300 runs kept marked,
readings 2.0 to 26.1 % — the machine read 4 to 5 % for the whole hour —; 19 of the 30 rows keep at
least three unmarked runs a side, five rows on 4 and 8 workers only one, so those figures are this
table's least certain): speed-ups, medians of 5; on 15 workers the paired runs' range, and P2.2's
(Holds 1 and 2 on c28a66e) in the last column.

| n | receiver | reference | 1 worker | 4 workers | 8 workers | **15 workers** (paired runs) | attempts, helped, waited on 15 workers | P2.2, 15 workers |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 2 | class | 1.01× | 1.00× | 1.75× | 1.79× | **1.74×** (1.71–1.76) | 10 000, 3 579, 5 900 | 1.74× |
| 2 | ordinary | 0.92× | 0.93× | 1.77× | 1.90× | **1.72×** (1.71–1.73) | 10 000, 3 333, 5 737 | 1.78× |
| 4 | class | 0.99× | 1.01× | 3.36× | 3.21× | **3.10×** (3.04–3.19) | 10 000, 165, 6 267 | 3.27× |
| 4 | ordinary | 1.00× | 1.00× | 3.38× | 3.25× | **3.16×** (2.44–3.20) | 10 000, 166, 6 135 | 3.14× |
| 8 | class | 0.96× | 1.00× | 3.15× | 5.38× | **5.15×** (5.09–5.21) | 10 000, 3, 4 905 | 5.47× |
| 8 | ordinary | 0.98× | 1.00× | 3.11× | 5.29× | **5.11×** (4.90–5.19) | 10 000, 11, 4 870 | 4.92× |

The 15-worker rows agree with Hold L1's quieter decisive rows within 1.3 %. Every send of every
row on 4, 8 and 15 workers is attempted and accepted; under the reference executor and on one
worker nothing overlaps and the predictor counts most sends down (102 of 10 000 attempted in the
2-way rows, 2 645 and 363 in the 4-way, 5 541 and 1 048 in the 8-way), so those rows read 1.0×
within their layouts: the 2-way kernel of ordinary receivers 0.92× and 0.93×, its flag-on loop 8 %
slower in all ten of its runs (E.2's trap: the flag-on process carries `--level0`), and the 8-way
kernel under the reference executor 0.96× and 0.98×, which attempts 5 541 of its sends beside
nothing (P2.2's item 4 for WS-L: 0.89–0.90× with the 10 µs bodies' 68 162 attempts).

### The idle cost (G.1 `idle`, D.6, G.5 rule ii)

`level0_costs --runs 5 --only idle --pads 0,1280,2560` (Hold L2, 11:00–11:21, 4.9 % before and 5.4 %
after: the section marked at its closing reading, 48 of its 150 runs repeated and 42 kept marked —
the machine read 3 to 5 % for most of the hold, half of the marks between 5.0 and 6.4 %; every row
and size keeps at least two unmarked runs a side but two, which keep one flag-off run unmarked):
C.1's dispatch-bound loop under the reference executor — `tx_costs`' loop — verbatim, and with one
more send an iteration of a method of `Level0Bench` on an instance of it; the flag on and off
alternating run by run, medians of 5; the idle cost in per cent of the flag-off loop, P2.2's on
c28a66e in the last column.

| row | 0 bytes: off / on, ms | 1 280 bytes | 2 560 bytes | on − off, size by size | **median of the sizes** | P2.2 (c28a66e) |
|---|---:|---:|---:|---|---:|---:|
| C.1's `Plain` loop, `tx_costs`' verbatim | 3 063 / 3 062 | 3 156 / 3 049 | 3 094 / 3 086 | −0.03, −3.39, −0.26 % | **−0.26 %** | −0.29 % |
| the same loop over a method the summary rejects (`rejected:`) | 3 229 / 3 236 | 3 287 / 3 245 | 3 263 / 3 255 | +0.22, −1.28, −0.25 % | **−0.25 %** | −0.22 % |
| … over a `MAY_SPECULATE` method under the cost hint (`pure:`) | 3 226 / 3 184 | 3 266 / 3 214 | 3 248 / 3 228 | −1.30, −1.59, −0.62 % | **−1.30 %** | −0.65 % |
| … over a candidate the predictor suppresses, sent from a frame of its own (`loopedVia:`) | 3 673 / 3 680 | 3 678 / 3 703 | 3 693 / 3 707 | +0.19, +0.68, +0.38 % | **+0.38 %** | −0.49 % |
| … over the same candidate sent from the loop's own frame (`looped:`, the `full` row) | 3 548 / 3 533 | 3 593 / 3 594 | 3 558 / 3 563 | −0.42, +0.03, +0.14 % | **+0.03 %** | +3.03 % |

**The flag costs nothing measurable when nothing is taken: every row within ±1.6 % at every size but
one** — the verbatim loop at 1 280 bytes, whose five flag-off runs (3 133–3 159 ms) sit about 3 %
above the other sizes' while its flag-on runs do not (the flag-off and flag-on processes differ by
the `--level0` argument, so a pad moves them differently: E.2's trap) —, and the medians of the
sizes from −1.30 to +0.38 %, inside G.5's rule (ii), at most 2 %. The counts: the verbatim, the
rejected and the pure rows consider 18 candidates a run, attempt none and count 12 down — the loop's
`OrderedCollection` wrap-around, refused at its sends and learnt from since slice WS-L1.5 (lever 1
teaches the predictor from a refusal, lever 3 caps the back-off after one at 2) —, where P2.2's loop
considered 47 512 a run (`roomFor:` refused at every send) and attempted and dropped
`replaceFrom:to:with:startingAt:` 11 times. In the suppressed row `looped:` is attempted 44 times —
four zero-overlap observations a back-off, eleven back-offs — and counted down 2 046 times between
(2 058 with the wrap-around's 12), and then never considered again; P2.2's 55 attempts and 4 092
counted down held the wrap-around's 11 and 2 046.

**The `full` row is no longer a full table.** Since slice WS-L1.5's lever 2 frees an accepted slot
at its acceptance (D.5 amended), the loop's own frame attempts `looped:` exactly as a frame of its
own does: the same 2 108 candidates, 44 attempts and 2 058 suppressed candidacies as the row above
it, and then nothing. Its cost, +3.03 % in P2.2's Hold 2 (86 ns a send: eight accepted attempts,
then every send paying the whole candidacy test against a full table) and +1.97 % with WS-L1.4's
three changes (P2.2's Hold 7, 50 ns), is now **+0.03 %**, within the row's spread. The suppressed
row's +0.38 % is the same loop through a method of its own, `loopedVia:`, never a candidate itself
(under the cost hint, and a reader of its receiver since slice WS-L1.6: C.1).

### Fallback progress: the thrash workload (G.1 `thrash`, G.5 rule iii)

`level0_costs --runs 5 --only thrash` (Hold L1, 10:51–10:55, 2.6 % before and after; 60 runs, 7
repeated, 6 kept marked, readings 1.4 to 16.2 %): sends whose every attempt a guard drops
(`guarded:`, 50 µs of pure work, then a read of a class-side `var` slot), with a short and a long
prefix (500 µs of pure work between the send and the barrier, replayed by each rewind), and a pure
50 µs send observed at once (`pure50:` from `pure50Via:`), under the reference executor and on 15
workers; medians of 5, the counts the flag-on runs' medians.

| row | executor | flag off / on, ms | **the thrash factor**, on / off (paired runs) | candidates | attempts | dropped | suppressed | sends never considered | P2.2 (c28a66e) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 20 000 sends of `guarded:`, short prefix | reference | 990 / 973 | **0.98×** (0.98–0.99) | 11 | 3 | 3 | 6 | 19 989 | 1.00× |
| 2 000 sends of `guarded:`, long prefix | reference | 1 178 / 1 178 | **1.00×** (0.99–1.02) | 11 | 3 | 3 | 6 | 1 989 | 1.02× |
| 20 000 sends of `pure50:`, observed at once | reference | 990 / 976 | **0.99×** (0.97–1.00) | 2 090 | 44 | 0 | 2 046 | 17 910 | 1.00× |
| 20 000 sends of `guarded:`, short prefix | 15 workers | 982 / 964 | **0.98×** (0.97–0.99) | 11 | 3 | 3 | 6 | 19 989 | 1.00× |
| 2 000 sends of `guarded:`, long prefix | 15 workers | 1 174 / 1 178 | **1.00×** (0.99–1.02) | 11 | 3 | 3 | 6 | 1 989 | 1.01× |
| 20 000 sends of `pure50:`, observed at once | 15 workers | 990 / 973 | **0.98×** (0.97–0.99) | 2 090 | 44 | 0 | 2 046 | 17 910 | 0.98× |

**The thrash workload runs at 0.98 to 1.00 times its flag-off time, its long prefix included: G.5's
rule (iii) asks at most 1.5×.** Since slice WS-L1.5's lever 3 a dropped method backs off twice — 2
and then 4 candidacies inline — and after its third drop is suppressed until the epoch moves, so
three attempts are dropped where P2.2 saw eleven, and 19 989 of the 20 000 sends are never
considered (P2.2: 17 933); a method observed at once keeps the longer back-off, 44 attempts and
2 046 candidacies counted down. The short-prefix rows' 0.98× — the flag-on loop the faster, three
dropped attempts and all — is the two processes' layouts (the flag-on one carries `--level0`), as
P2.2's no-overlap row read 0.98× on 15 workers.

### Speculative bookkeeping and `collect:` (G.1 `attempt`, `handoff`, `collect`)

`level0_costs --runs 5 --only attempt,handoff` (Hold L1, 10:55–10:57; `attempt` 2.2 / 2.6 %, 20
runs, one repeated and kept marked at 5.3 %; `handoff` 2.8 / 2.9 %, 10 runs, none marked) and
`--only collect` (10:57–10:59, 2.7 / 2.8 %, 20 runs, five repeated and kept marked, 1.7 to 18.3 %);
medians of 5, the counts the flag-on runs' medians.

| row | executor | flag off / on, ms | on / off (paired runs) | candidates | attempts | helped | waited | suppressed | the flag's cost |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `attempt`: 200 000 sends of `one:` (about 1 µs) from `oneVia:`, observed at once | 1 worker | 300 / 305 | 1.02× (1.00–1.03) | 2 090 | 44 | 44 | 0 | 2 046 | 25 ns a send |
| | 15 workers | 298 / 302 | 1.01× (0.99–1.03) | 3 754 | 146 | 141 | 3 | 3 462 | 20 ns a send |
| `handoff`: 200 000 sends of `zero:` (0 µs) from `zeroVia:`, observed at once | 15 workers | 98 / 100 | 1.02× (1.02–1.07) | 3 262 | 222 | 219 | 8 | 3 040 | 10 ns a send |
| `collect`: 10 × `(1 to: 1000) collect: [ :x \| bench body: x ]` (100 µs bodies) | 1 worker | 994 / 1 006 | 0.99× off / on (0.98–1.00) | 2 029 | 56 | 56 | 0 | 1 970 | — |
| | 15 workers | 995 / 993 | 1.00× off / on (0.86–1.01) | 2 030 | 56 | 55 | 1 | 1 970 | — |

**With the stream defaults these rows measure the flag's cost on a suppressed method, not an
attempt's.** A send observed at once has no overlap, so the predictor suppresses its method after
four zero-overlap observations a back-off and for good after its eleventh: 44 attempts on one
worker, 146 and 222 on 15, where each worker's predictor learns on its own, of 200 000 sends — every
other send costs a test of the method cache's byte, 10 to 25 ns here (P2.2: 5 to 15 ns), within the
rows' spread. An attempt's own cost and a round trip need the zero-overlap lesson off, a scratch
build beside the tree: P2.2's `nosupzo` measured them beside c28a66e (0.86 µs an attempt on one
worker and 1.37 µs on 15, a round trip of 2.35 µs on 15 workers), and the release tree's re-check
measures them again beside a `nosupzo` of its own. `collect:` gains nothing, as D.5 says it cannot
in M8: the block's frame returns its deferred reference at once, which resolves it, the predictor
learns zero overlap and suppresses `body:` after 56 attempts; the 15-worker row's 0.86× is one quiet
flag-on run of 1 154 ms (2.9 / 2.5 %) and one marked one, its median 1.00×.

### The corpus (G.1 `corpus`): the flag's cost on the corpus's own tests, measured

**The tests both settings pass** (the scratch `suite_hold.py`, WS-C9.1's and WS-L1.6's: `manytalk
test --parallel --coverage` with and without `--level0`, the flag off and on alternating run by run
and the first of a pair round by round, every run bracketed and a marked run repeated once; per
round each test's `duration_ms` summed over the tests both settings pass, the ratio paired by
round; Hold L3, 12:05–12:12, five rounds, the two runs of round 2 marked on both tries by the
readings between them, 12.9 and 11.2 %, and agreeing with the others): 1 817 tests, 1 726 passing
and 91 skipped without the flag, 1 773 passing and 44 skipped with it, **1 726 in common**.

| parallel executor | flag off | flag on | on / off |
|---|---:|---:|---:|
| the common tests' summed durations, ms (median of 5) | 28 273 | 29 649 | **1.047×** (paired rounds 1.039–1.049) |
| the command's wall time, ms (median of 5; under the flag 47 more tests run) | 28 985 | 30 693 | 1.059× |

**Under the flag the corpus's own tests run 4.7 % longer** on the parallel executor (3.9 to 4.9 %
over the five rounds) — the documents derived about 4 % (WS-C9.1's 1.079× times WS-L1.6's 0.966×,
1.042×), and P2.2 measured 10.0 to 12.1 % on c28a66e. Where it sits, by package and the costliest
classes (medians over the rounds, ms, flag off → on): `CorpusParseTest` 10 058 → 10 263 (+2.0 %),
`ToolSessionTest` 5 006 → 5 301 (+5.9 %), the other compiler tests 2 788 → 2 917 (+4.6 %),
`ClassDefinitionTest` 1 706 → 1 879 (+10.1 %), `PackageManagerTest` 411 → 543 (+32 %),
`RecompilerTest` 1 662 → 1 670 (+0.5 %), `MethodCompilerTest` 1 158 → 1 197 (+3.4 %); the
conformance packages a few ms each.

The same rounds under the reference executor (Hold L3, 12:51–12:57, three rounds) read **1.043×**
(1.030–1.049) on the same 1 726 tests, but five of the six runs they kept were marked: from about
12:45 a `com.apple.WebKit` process held about 94 % of a core, WindowServer beside it, the desktop's
own work. They are data, not a quiet measurement; the release tree's re-check measures them again.

**`level0_costs --runs 5 --only corpus`** (Hold L3, 12:12–12:51, 3.2 % before and 10.1 % after:
the section marked at its closing reading; the commands' 40 runs, 19 repeated and 17 kept marked,
1.8 to 33.6 %; the workloads' 20 runs, 18 kept marked, 4.0 to 43.1 %, the section's last minutes
under the desktop's load above): each command's process timed whole, the flag off and on
alternating run by run, medians of 5; P2.2's (c28a66e) in the last column.

| command | flag off, s | flag on, s | on / off (paired runs) | the last runs, off / on | P2.2 |
|---|---:|---:|---:|---|---:|
| the suite, reference executor | 28.57 | 29.70 | **1.04×** (1.03–1.04) | 1 817 tests: 1 726 passed, 91 skipped / 1 773 passed, 44 skipped | 1.11× |
| the suite, parallel executor (15 workers) | 29.02 | 30.57 | **1.05×** (1.04–1.08) | the same | 1.14× |
| the fixpoint, `verify corpus --fixpoint --parallel` | 18.26 | 18.06 | **0.99×** (0.98–1.02) | 6 964 methods, 7 861 blocks, 0 differences, both | 1.01× |
| the soak's selection, parallel seeds 1..20 | 42.01 | 52.56 | **1.25×** (1.24–1.28) | 993 tests: 902 passed, 91 skipped / 949 passed, 44 skipped | 1.38× |
| the seeded workloads, seeds 1..100, reference executor (ms) | 527 | 541 | 1.03× (1.01–1.05) | 1 244 attempts, 56 dropped | 1.04× |
| the same on 15 workers (ms) | 523 | 526 | 1.01× (0.96–1.03) | 3 541 attempts, 631 dropped | 0.95× |

**The fixpoint, whose compiler mutates, neither gains nor loses beyond its spread (0.99×)**, as G.1
asks. The commands' wall times hold the 47 tests that run under the flag only — the suite's 1.04×
and 1.05× against the common tests' 1.047× above, the soak's selection's 1.25× with 47 tests on each
of 20 seeds —, so the soak's figure on the tests both settings pass is the re-check's to measure.
The workloads, built to produce every outcome an attempt has, read 1.03× and 1.01× in the section's
loaded minutes, their multi-way numeric families gaining about what their guarded, signalling and
thrashing families lose.

**How much the corpus speculates** — the soak's selection composed once under `--level0` on 15
workers (one `manytalk run` per test class, every selected test a `Task`, the counts read around the
class's tests): 120 of 120 classes, 987 tests, **78 909 candidacies and 21 239 attempts**: 15 446
accepted, 5 658 dropped — 5 078 by a guard, 467 by a cancellation, 99 by a signal, 6 by the code
epoch —, 5 162 rewinds, 17 250 helped, 2 552 waited for, 38 499 candidacies counted down, and 82
attempts live at the pass's end. P2.2's pass on c28a66e counted 2 257 287 candidacies, 31 374
attempts, 13 163 drops and 11 997 rewinds: WS-L1.5's lever 1 learns from a refused candidate where
every send of it paid the whole test, its lever 3 stops a dropping method after three drops rather
than eleven, WS-C9.1's walks sort only the classes they keep, and WS-L1.6 refuses a send to `self`
on an ordinary receiver at candidacy — 57 % fewer drops and rewinds, the corpus's cost under the
flag from 10–12 % to 4.7 %.

## ManyTalk 0.2: the §34.4 baseline, re-checked on the release tree (d2be1fdf)

ADR-021 E.3, E.6 and J.1 step 5; ADR-022 G.6, slice WS-P2.3: the release candidate's baseline (the
section "ManyTalk 0.2: the §34.4 baseline (release candidate 09ca93fc)" above) re-checked on the
release tree of ManyTalk 0.2.0. Merged after the candidate: slice WS-N2.1 and part A of slice
WS-H2.3, the version 0.2.0 among it, so `tools/baseline_check.py` answered "re-measure" for the
section above, rightly. By the integrator's ruling this is **a targeted re-check, not a full
re-measure**, as P1.4's was for 0.1.0: the three checks cold and warm on the release tree with the
candidate beside it, C.1's `Plain` loop, `tools/baseline_check.py` with and without
`--with-benches`, and the rows of `level0_costs` whose printed text this slice's second commit
changed, which become the release's own; every other row is carried over from the candidate's
sections with the reason. This is the section the release gate's step 5 reads. **Nothing here
decides**: D46's check and the categories stand as the candidate's section records them.

**Commit:** `d2be1fdf` (the release tree of ManyTalk 0.2.0: main 47e06a6b with this slice's
sections and its bench's texts)

**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu`
`4` — the release machine as the benches read it from `sysctl`, the Apple M4 Max of the sections
above (12 performance and 4 efficiency cores, 128 GB; macOS 27.2, build 26B123), whose three checks
bind (ADR-021 E.6; D39; ADR-022 J row 10).

**The tree, and what changed since 09ca93fc.** d2be1fdf is main 47e06a6b merged into this slice's
branch: the candidate with slice WS-N2.1 (04ab05c2 and its rows 3bcdb4ae) and part A of slice
WS-H2.3 (47e06a6b), beside this slice's second text commit (bd900061) and the two sections above.
Under `*.rs`, `Cargo.*`, `corpus/` and `web/`:

- **WS-N2.1** changed a comment of `crates/mt-net/src/pool.rs` (what the owner's Windows machine
  showed of a close during a blocked write) and added an integration test,
  `crates/mt-net/tests/pool.rs`; the rest of it is documents and tools: nothing of it is in the
  macOS binary's code;
- **WS-H2.3's part A** set the version 0.2.0 (`Cargo.toml`, `Cargo.lock`), the staged-conformance
  record's version and its platforms (macOS arm64, Windows x86_64), made the refusals of a new class
  version name no release (`PackageManager`, the browser's `WebAssets` and `web/mt-browser.js`), and
  took the CLI's general help's series from the crate version — texts, versions and their tests;
- **bd900061** changed only `level0_costs.rs`' printed texts.

Every binary is a release build of a `git archive` of d2be1fdf at the candidate's path length, over
the image it built from its own corpus: **the release tree** (`fin`; `manytalk` SHA-256 `894b09b0…`,
6 070 336 bytes, `manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 10)`; its image
`469685d6…bfe8`, 12 810 920 bytes, 1 272 more than the candidate's) and a **scratch build never
merged**, `nosupzo` (the same archive with `level0_learn`'s zero-overlap lesson off — `record.zero
+= 1` made `record.zero = 0` —, so that a send observed at once keeps being attempted; `d8d61d37…`,
its image byte for byte the release tree's), for G.3's µs per attempt and per round trip only; the
candidate (`cand`) beside them where a row compares, the section above's binaries; e4b4bfb as C.1's
base. The benches are the release tree's own, `level0_costs` with bd900061's texts.

**What is measured again**:

1. **The three checks** (E.3, D38, D46): `family_costs --runs 3 --only scaling --warm` on the
   release tree, and the checks' doits with the release tree and the candidate alternating run by
   run (P2.2's form, every run bracketed).
2. **C.1's `Plain` loop**, the release tree, the candidate and e4b4bfb alternating run by run, at
   0 bytes and, since it moved on identical code (G.2), at 1 280 and 2 560 bytes.
3. **`level0_costs`' rows whose printed text bd900061 changed**, on the release tree: the decisive
   kernels at 0 bytes, `thrash`, `attempt` and `handoff` — beside `nosupzo` for G.3's µs per attempt
   and per round trip —, and the five `idle` rows over three sizes; and the corpus's two rows the
   candidate's holds left marked or measured whole: the reference executor's rounds and the soak's
   selection on the tests both settings pass.
4. **`tools/baseline_check.py`** on this section, with and without `--with-benches`.

Every other row is carried over from the candidate's sections, row by row below, with the reason.

**Method** (the candidate's section's, E.2): each hold in the integrator's window, the measuring
lock taken by the scratch `hold.py`, a quiet reading within 25 minutes, every command from a quiet
reading of its own (at most 3 minutes' wait), at most 60 minutes a hold — the second at most 30 —; a
command whose section was marked ran again within the hold where its tries allowed; the checks'
doits and `level0_costs` bracket every run and repeat a marked one. The first R1, 14:46–15:08, was
stopped by this slice when `mediaanalysisd` took about three cores from 14:58 on: its checks (33 of
their 60 runs kept marked) and its two `scaling --warm` runs (both marked) are left out of the
tables and quoted as data; the hold ran again from 15:11, after a background wait without the lock
for two quiet readings in a row. Each hold's quiet reading and its commands; **bold** marks 5 % or
more:

| hold | the lock | the first quiet reading | commands (their sections' or runs' CPU, %) | marked, so repeated |
|---|---|---|---|---|
| R1, stopped | 14:46:01–15:08:59 (23.0 min) | 14:46:17, 4.1 % | the checks (60 runs, 33 kept marked, 3.5 to 18.4 %); `scaling --warm` 5.1 / **25.2**, again 5.6 / **24.5** (`mediaanalysisd`); the kernels started at **23.8** % after the 3-minute wait, stopped | the hold, run again |
| R1 | 15:11:46–15:53:38 (41.9 min) | 15:11:48, 2.3 % | the checks 15:11–15:16 (60 runs, 10 kept marked after two tries, 2.1 to 16.6 %); `scaling --warm` 2.1 / 1.3; `Plain` at 0 bytes 3.2 / 2.5; `level0_costs`: the decisive kernels at 0 bytes 2.6 / 2.4 (80 runs, 10 kept marked, 1.6 to 18.6 %), `thrash` 3.1 / 3.0 (60 runs, 8 kept marked), `attempt,handoff` (30 runs, none marked, 1.9 to 4.7 %), the five `idle` rows over three sizes 15:34–15:53, 3.1 / 2.2 % (150 runs, 24 kept marked, 1.3 to 22.3 %) | — |
| R2 | 15:55:28–16:14:31 (19.0 min) | 15:55:31, 4.3 % | `baseline_check.py --with-benches`, its bench 3.0 / **5.2**; `suite_hold.py`, the soak's selection, 4 runs (1 repeated, quiet the second time), 3.2 to 5.9 %; `suite_hold.py`, the reference executor, 6 runs (1 repeated and kept marked at 6.6 %); `attempt,handoff` beside `nosupzo` **10.5** / 3.7 and 3.6 / 2.1 (60 runs, 9 kept marked, 1.8 to 23.1 %); `Plain` at 1 280 bytes 4.3 / **12.1**, at 2 560 2.5 / 1.6 | — |

### The categories on the release tree

One line per category of E.1 (§34.4's nine): the value re-checked on the release tree, or the
candidate's value carried over from its section above with the reason. Every row carried over runs
the candidate's code: WS-N2.1 changed a comment and added a test, WS-H2.3 changed the version, the
statement's version and platforms and texts of messages and comments — no step of any program a row
times.

| §34.4 category | program | on the release tree d2be1fdf | why it is re-checked or carried over |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | **re-checked**: G.5's 10 µs bodies **10.13×** on 15 workers; carried over from the candidate's section (09ca93fc): a future 3.6 µs on one worker, 10 µs futures 2.14× on 15 workers, a request 3.1 µs, a scope of one fork 5.0 µs | the release gate's check; the rest runs the candidate's code |
| context establishment | `sched_costs --only contexts` | carried over (09ca93fc): `childCreate` 1.55 µs, a future 1.75; `futureUnder: #(a1)` 2.75 µs, its literal plan built once (WS-B8.1); a fork under a read-only borrow 43 µs, of it the plan 31 | the candidate's code |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | carried over (09ca93fc): `Plain` 10.9 to 11.8 % below e4b4bfb over three environment sizes, M8.0's within 1.3 % beside it; an owned read 270 ns a loop iteration; collisions at most 0.000 81 % of the probes, all misses at most 0.39 % | the candidate's code; of the tests the counts ran, only the statement's changed since (WS-H2.3: the version and the platforms they compare) |
| transaction tracking | `tx_costs`, `tm_costs` | carried over (09ca93fc): an empty transaction 0.85 µs; a transactional read 13.7 ns a binding, 11.4 a stripe; an attempt's begin and read-only commit 5.1 to 5.3 ns | the candidate's code |
| speculative bookkeeping | `family_costs` | **re-checked**: Q.2's 100 µs bodies inside one transaction **9.18×** and D38's row **5.83×** on 15 workers; carried over (09ca93fc): a layer 0.76 µs over the block, a member 0.86 µs (window 16, one worker), a park 1.0 µs a member at 10 000 members | the release gate's checks; the rest runs the candidate's code |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | carried over (09ca93fc): a retry 0.08 µs + 2.0 ns per undo entry; 0.356 aborts and extensions per commit on 1 024 locations at 15 workers (D.8's rule: the tick stays); a re-execution 85.1 µs | the candidate's code |
| fallback progress | — | not applicable: a flag-off baseline, restricted Level 0 off by default (D49) and enabled only by `--level0`; the flag's thrash factor on this tree is 0.97–0.98× (below) | the statement's Level 0 field is the session's, `#disabled` without the flag |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | carried over (09ca93fc): a failure across a transaction's boundary 14.30 µs; a future's result 1.9 µs a round trip, its typed failure 6.95 µs more, a transfer claim 12.8 µs more | the candidate's code |
| garbage collection | `gc_costs` | carried over (09ca93fc): 0.32–0.35 ms of pause per MB live; 10 000 live obligations 0.3–2.6 ms; peak-following roots ≤ 1.4 µs; 10.8 % of the soak's tests; G.5's run 5.0 % of the 10 µs operation on 15 workers | the candidate's code; the image 1 272 bytes larger (the statement's version and platforms, two messages), well inside the pauses' spread |

### The checks on the release tree (E.3; J.1 step 5; J row 2; D46)

ADR-018 G.5's program on 15 workers, the window 16 the default inside a transaction, as the
candidate's section measured it, cold and warm. Two programs: `family_costs --runs 3 --only scaling
--warm` on the release tree (Hold R1, 15:16–15:21, 2.1 % before, 1.3 % after; its two runs in the
stopped first hold, 14:54 and 15:00, marked at 24.6 and 25.1 % with `mediaanalysisd` at about
three cores, are left out), whose scaling table gives the cold rows and whose table "The checks
warm" the warm ones; and the same doits through `manytalk run --workers 15 [--speculation-window
16]`, the release tree and the candidate alternating run by run, one warm-up each, medians of 5,
every run bracketed and a marked run repeated once (Hold R1, 15:11–15:16; 60 runs, 10 kept marked
after two tries, 2.1 to 16.6 %). The `measured` column is the release tree's, as the candidate's
section took it: the ratified rows' `scaling` figure and the target row's medians of 5.

| check | measured | criterion | warm: `scaling --warm`, operations 2 and 3 (its first operation) | `scaling`, medians of 3 | medians of 5: the release tree | the candidate beside it | warm, medians of 5: the release tree / the candidate | the candidate's section: measured / warm |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | **10.13×** | at least 8× | 10.82× (9.98×) | 10.13× (1 043 / 103 ms) | 10.09× (1 019 / 101 ms) | 9.95× (965 / 97 ms) | 10.80× / 10.64× | 10.28× / 10.62× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | **9.18×** | at least 7× | 9.33× (9.21×) | 9.18× (1 037 / 113 ms) | 9.15× (1 007 / 110 ms) | 8.82× (961 / 109 ms) | 9.22× / 8.82× | 8.80× / 8.76× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target, at least 5× cold by D46) | **5.83×** (window 16; 0.95× under window 0) | at least 5× | 5.88× (5.76×) | 5.84× (1 045 / 179 ms) | 5.83× (1 014 / 174 ms) | 5.59× (962 / 172 ms) | 5.90× / 5.66× | 5.60× / 5.69× |

**All three checks hold on the release tree**, cold and warm: 10.13× against 8×, 9.18× against 7×
and D38's row 5.83× against 5× (D46), the candidate beside it in the same runs at 9.95×, 8.82× and
5.59×. The release tree's inline loops run 5.3 to 5.6 % slower than the candidate's (1 007–1 019
against 961–965 ms) and its operations 1 to 4 % slower, so its ratios over the inline loop read
higher: the binary's layout — WS-H2.3's version and help strings moved the code (6 070 336 bytes
against 6 069 968), as pass 1 found M8.0's and 0.1.0's binaries 2 to 7 % apart on the same loops —,
not a change of any row's work (C.1's `Plain` loop below). The stopped first hold's readings, every
one marked, agree: the checks 9.94×, 9.04× and 5.82×, `scaling` 10.04–10.53×, 9.15–9.21× and
5.81–5.95×. An invocation on one worker costs 0.47 µs over 1 µs bodies (the candidate 0.45).

### C.1's `Plain` loop on the release tree (G.4)

`P23_PAD=<size> tx_costs --runs 5 --only plain --build fin=… --build cand=… --base-manytalk
<e4b4bfb's> --base-image <its image>`, the three builds alternating run by run: ms per million
iterations, the median of 5 and its runs' range.

| build | 0 bytes (Hold R1, 15:21, 3.2 / 2.5 %) | 1 280 bytes (Hold R2, 16:11, 4.3 / **12.1** %) | 2 560 bytes (Hold R2, 16:13, 2.5 / 1.6 %) | against e4b4bfb, by size |
|---|---:|---:|---:|---:|
| the release tree | 3 124 (3 113–3 164) | 3 104 (3 044–3 142) | 3 090 (3 064–3 091) | −8.9 / −8.9 / −9.3 % |
| the candidate | 3 055 (3 043–3 074) | 3 011 (2 999–3 017) | 3 037 (3 002–3 058) | −10.9 / −11.6 / −10.9 % |
| e4b4bfb over its image | 3 428 (3 385–3 447) | 3 407 (3 379–3 468) | 3 408 (3 394–3 415) | — |

**The release tree runs the dispatch-bound loop 1.7 to 3.1 % slower than the candidate at every
size** (+2.3, +3.1 and +1.7 %; the 1 280-byte section marked at its closing reading, its runs as the
others), 8.9 to 9.3 % below e4b4bfb where the candidate reads 10.9 to 11.6 % below it (11.1 to
11.8 % in its own section's Hold F1) and pass 1's M8.0 11.0 to 11.6 %. Its runtime code is the
candidate's — since 09ca93fc the release tree changed a comment, an integration test, the version,
the statement's texts and two messages, and the CLI's help (above) —, so the 2 % is not work the
loop does: it is where the code and the image sit, the binary 368 bytes and the image 1 272 bytes
larger, which moves every check's inline loop by 5 % in the same direction (above), as pass 1 found
M8.0's and 0.1.0's binaries 2 to 7 % apart on G.5's loop with the same operations. Not located
further — a crossed image, as pass 1 ran it, would tell the binary from the image. G.4 asks a row
beyond its recorded spread to be fixed or explained before the gate: this is the explanation — the
same code, a layout's 2 %, every check holding with its margin —, for the integrator to accept.

### Restricted Level 0's rows on the release tree (G.1, G.3; bd900061's bench)

The rows whose printed text this slice's second commit changed, measured on the commit that has it
(the integrator's ruling): the release tree's `manytalk` over its image, its own `level0_costs`, the
flag on against off in one binary, every run bracketed, medians of 5; the candidate's section's in
the last column.

| row | the release tree (d2be1fdf), Hold R1 | the candidate (09ca93fc) |
|---|---|---|
| the decisive kernels on 15 workers at 0 bytes (`--bodies 10,100 --ways 4,8 --executors 15`, 15:22–15:28, 80 runs, 10 kept marked): 100 µs bodies, 4-way and 8-way, class / ordinary receivers | **3.17× / 3.19×** (3.01–3.25) and **5.10× / 5.25×** (4.35–5.27), every send attempted and accepted | 3.14× / 3.15× and 5.10× / 5.10× at 0 bytes; 3.14–3.15× and 5.06–5.08× over three sizes |
| … 10 µs bodies, 4-way and 8-way | 1.57× / 1.59× and 1.97× / 2.03× | 1.50× / 1.56× and 1.98× / 1.98× at 0 bytes |
| `thrash` (15:28–15:32, 60 runs, 8 kept marked): short prefix, long prefix, no overlap; reference executor / 15 workers | 0.97×, 0.98×, 0.97× / 0.97×, 0.98×, 0.97×; 3 drops, 6 counted down, 19 989 of 20 000 sends never considered | 0.98×, 1.00×, 0.99× / 0.98×, 1.00×, 0.98×; the same counts |
| `attempt` (15:32–15:34, 20 runs, none marked): 200 000 sends of `one:` observed at once, 1 and 15 workers | 1.00× and 0.99×: 44 and 58 attempts, the suppressed method's cost within the runs' spread | 1.02× and 1.01×: 44 and 146 attempts, 25 and 20 ns a send |
| `handoff` (10 runs, none marked): 200 000 sends of `zero:` observed at once, 15 workers | 1.01×: 318 attempts, 5 ns a send | 1.02×: 222 attempts, 10 ns a send |
| the five `idle` rows over three sizes (15:34–15:53, 150 runs, 24 kept marked): the verbatim loop, over a rejected method, over a pure one, a suppressed callee, the loop's own frame — medians of the sizes | **−2.33 %, −1.57 %, −1.74 %, −1.04 %, −0.94 %** (every size −3.31 to +0.03 %); the counts the candidate's to the unit (18 candidates and 12 counted down; 2 108, 44 and 2 058) | −0.26 %, −0.25 %, −1.30 %, +0.38 %, +0.03 % (Hold L2, marked) |

**The release tree reads the candidate's numbers.** Its flag-off loops run 2 to 3 % slower than the
candidate's (the 100 µs kernels' 1 002–1 007 ms against 979–989, `thrash`'s 1 012–1 223 against
982–1 178), as its G.5 and `Plain` loops do (above), and its flag-on loops 0 to 3 %, so its
speed-ups read up to 5 % higher and its thrash factors 1 to 2 points lower: the binary's layout. The
release's numbers stay the candidate's medians over three sizes, 3.1× and 5.1× for the 100 µs
kernels and 1.5× and 2.0× for the 10 µs ones; the counts are the candidate's to the unit where the
predictor decides them (`thrash`'s 11 candidates, 3 drops and 6 suppressed), and a send observed at
once is attempted 44 times a worker before its suppression lasts. The idle rows read below zero at
every size because the release tree's flag-off loop runs 2 to 3 % slower than the candidate's (the
verbatim loop 3 127 ms at 0 bytes against 3 063) while its flag-on loop does not (3 069 against
3 062): the flag costs nothing measurable when nothing is taken, G.5's rule (ii) allowing 2 % above.

### Hold R2: `baseline_check.py`, the corpus's two rows, G.3's µs per attempt

1. **`tools/baseline_check.py --with-benches`** (15:55–15:59, the tool inside the hold without a
   lock of its own, its builds made before it; its bench's run marked at its closing reading,
   5.2 %): "the §34.4 baseline is present, measured on this tree, every check holds" — this section
   (d2be1fdf an ancestor of `HEAD`, nothing measured changed since), the release machine, the nine
   categories, the recorded checks 10.13×, 9.18× and 5.83× with the warm 10.82×, 9.33× and 5.88×
   beside them, and the rerun of `family_costs --runs 3 --only scaling` reading 10.32×, 9.41× and
   5.78×, each passing. Without `--with-benches` the same verdict.
2. **The soak's selection on the tests both settings pass** (`suite_hold.py --runs 2 --executor
   parallel` with `--seeds 1..20` and the gate's 40 filters, 16:00–16:04, four runs, one repeated
   and quiet at its second try): 993 tests, 902 passing and 91 skipped without the flag, 949 and 44
   with it, 902 in common; their summed durations 41 664 ms off and 45 542 on, **1.093×**
   (1.092–1.094), where P2.2 read 1.143× on c28a66e. The wall time reads 42.4 and 52.8 s, 1.244×,
   the 47 flag-only tests on each seed about 6.5 s of it. Two thirds of the flag's 3.9 s on the
   common tests lie in `PackageManagerTest` (4 468 → 7 056 ms), 0.5 s in the rest of `Kernel-Tests`
   (18 632 → 19 160), the remaining 0.8 s over the conformance packages.
3. **The corpus's tests under the reference executor again** (`suite_hold.py --runs 3 --executor
   reference`, 16:04–16:08, six runs, one repeated and kept marked at 6.6 %): the 1 726 common
   tests **1.026×** (1.019–1.030), where the candidate's marked rounds of Hold L3 read 1.043×; the
   parallel executor's 1.047× stands as the candidate's.
4. **G.3's µs per attempt and per round trip** (`level0_costs --runs 5 --only attempt,handoff
   --build fin=… --build nosupzo=…`, 16:08–16:11, 60 runs, 9 kept marked, 1.8 to 23.1 %; `attempt`
   marked at its opening reading, 10.5 %): with the zero-overlap lesson off every one of the 200 000
   sends is attempted and accepted — **an attempt costs 0.89 µs on one worker and 1.36 µs on 15**
   (P2.2's `nosupzo` on c28a66e 0.86 and 1.37), and **a round trip of a 0 µs send 2.48 µs on 15
   workers** (2.35), the continuation helping 99.9 % of what it observes at once; the release tree
   beside it with the stream defaults reads 1.00× and 1.01× (44, 57 and 305 attempts). WS-L1.5's
   lever 2, which frees the slot at its acceptance, moved neither cost beyond its spread.
5. **C.1's `Plain` loop at 1 280 and 2 560 bytes**: above.

## ManyTalk 0.2: the §34.4 baseline, re-checked after slice WS-K11 (8336b21f)

ADR-021 E.3 and J.1 step 5; ADR-022 G.6, slice WS-P2.3: the release tree's re-check (the section
above, d2be1fdf) repeated on main 8336b21f, where slice WS-K11 merged a runtime fix after it — a
transfer endpoint's producer takes its endpoint step through `Ledger::settle_endpoint`, so that a
recipient terminating between that step and the producer's settlement no longer leaves an
`Abandoned` record for good (`mt-ledger`, `mt-interp`'s executor and actors, `mt-facilities`'
endpoints; the image unchanged) —, so `tools/baseline_check.py` answered "re-measure" for the
section above, rightly. As the integrator ruled, a short re-check: the three checks cold and warm,
8336b21f and d2be1fdf alternating run by run, and the two rows the fix can move (P1.4's rule) — a
transfer result and its claim (`sched_costs --only publication`) and pending endpoints among the
collector's roots (`gc_costs --only roots`) —; every other row is carried over from the section
above. This is the section the release gate's step 5 reads.

**Commit:** `8336b21f` (main: the release tree with slice WS-K11's fix)

**Machine:** `hw.model` `Mac16,6`, `hw.perflevel0.physicalcpu` `12`, `hw.perflevel1.physicalcpu`
`4` — the release machine as the benches read it from `sysctl`, the Apple M4 Max of the sections
above (12 performance and 4 efficiency cores, 128 GB; macOS 27.2, build 26B123), whose three checks
bind (ADR-021 E.6; D39; ADR-022 J row 10).

**The tree and the hold.** 8336b21f is d2be1fdf's tree with WS-H2.3's part B (4fe50c8b, documents),
the release gate's record (36c8d8e2, two tools tests) and slice WS-K11 (31ce1933, its notes
891eadbc); under `*.rs`, `Cargo.*`, `corpus/` and `web/` only WS-K11's four files changed. Its
`manytalk`, a release build of a `git archive` of 8336b21f at the candidate's path length (SHA-256
`580d0f21…`, 6 070 560 bytes, 224 more than d2be1fdf's), builds the image byte for byte d2be1fdf's
(`469685d6…bfe8`); d2be1fdf's binaries are the section above's. One hold, the scratch `hold.py`'s
protocol (a quiet reading before every command, every run of the checks' doits bracketed and a
marked run repeated once, medians of 5):

| hold | the lock | the first quiet reading | commands (their sections' or runs' CPU, %) |
|---|---|---|---|
| K, stopped | 2026-11-02 00:05:40–00:22:04 (16.4 min) | 00:05:49, 4.4 % | the checks (60 runs, 47 kept marked, 3.9 to 33.8 %); `scaling --warm` **8.9** / **12.4**, again from **14.6** % — the owner's DEVONthink at 100–150 % of a core —, stopped |
| K, stopped | 00:50:46–00:58:38 (7.9 min) | 00:50:49, 4.4 % | the checks, the cold ones mostly quiet, the warm ones every run at about **23** % (`mediaanalysisd` at about three cores from about 00:55), stopped |
| K | 01:14:56–01:35:27 (20.5 min) | 01:15:08, 5.0 % | the checks 01:15–01:20 (60 runs, 10 kept marked after two tries, 1.6 to 16.7 %); `scaling --warm` 4.6 / 1.5; `publication`, the builds' invocations in turn, 2.1 / 1.6, 2.4 / 1.9 (its first try marked), 2.7 / 1.8, 2.1 / 2.7; `roots` 2.5 / 2.5 and 3.5 / 2.2; then, the lock held, this section written and `tools/baseline_check.py --with-benches` (green) |

Each stopped attempt was followed by a background wait without the lock for quiet readings in a
row (two, then five), the third attempt by the owner's DEVONthink quit and `mediaanalysisd` done.

### The categories after WS-K11

One line per category of E.1 (§34.4's nine): re-checked on 8336b21f where the fix can move it or a
check binds, otherwise carried over from the release tree's re-check above (d2be1fdf), whose code it
is but for WS-K11's endpoint step — a path no program a carried row times takes.

| §34.4 category | program | on 8336b21f | why it is re-checked or carried over |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | **re-checked**: G.5's 10 µs bodies **10.07×** on 15 workers; carried over (d2be1fdf, 09ca93fc): a future 3.6 µs on one worker, a request 3.1 µs, a scope of one fork 5.0 µs | the release gate's check; the rest takes no endpoint step |
| context establishment | `sched_costs --only contexts` | carried over (09ca93fc): `childCreate` 1.55 µs, a future 1.75; `futureUnder: #(a1)` 2.75 µs; a fork under a read-only borrow 43 µs | no endpoint step |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's misses | carried over (d2be1fdf, 09ca93fc): `Plain` 8.9 to 9.3 % below e4b4bfb on the release tree; an owned read 270 ns a loop iteration; collisions at most 0.000 81 % of the probes | no endpoint step |
| transaction tracking | `tx_costs`, `tm_costs` | carried over (09ca93fc): an empty transaction 0.85 µs; a transactional read 13.7 ns a binding, 11.4 a stripe | no endpoint step |
| speculative bookkeeping | `family_costs` | **re-checked**: Q.2's 100 µs bodies inside one transaction **9.20×** and D38's row **5.73×** on 15 workers; carried over (09ca93fc): a layer 0.76 µs, a member 0.86 µs, a park 1.0 µs a member at 10 000 members | the release gate's checks |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | carried over (09ca93fc): a retry 0.08 µs + 2.0 ns per undo entry; 0.356 aborts and extensions per commit on 1 024 locations at 15 workers; a re-execution 85.1 µs | no endpoint step |
| fallback progress | — | not applicable: a flag-off baseline, restricted Level 0 off by default (D49) and enabled only by `--level0` | the statement's Level 0 field is the session's, `#disabled` without the flag |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | **re-checked**: a future's result 1.90 µs a round trip, a transfer's claim 12.85–12.90 µs more (d2be1fdf beside it 1.95 and 13.10–13.15); carried over (09ca93fc): a failure across a transaction's boundary 14.30 µs | WS-K11 changed the endpoint step a transfer result takes |
| garbage collection | `gc_costs` | **re-checked**: 10 000 pending endpoints among the roots pause a collection 3.93 ms at the peak and 3.59 after the release (d2be1fdf 3.84 and 3.58); carried over (09ca93fc): 0.32–0.35 ms of pause per MB live; 10.8 % of the soak's tests; G.5's run 5.0 % of the 10 µs operation on 15 workers | WS-K11 changed what an endpoint record holds until its settlement; the image unchanged |

### The checks after WS-K11 (E.3; J.1 step 5; J row 2; D46)

ADR-018 G.5's program on 15 workers, the window 16 the default inside a transaction, as the
sections above measured it: `family_costs --runs 3 --only scaling --warm` on 8336b21f (Hold K,
01:20–01:24, 4.6 % before, 1.5 % after), and the checks' doits through `manytalk run`, 8336b21f and
d2be1fdf alternating run by run, one warm-up each, medians of 5, every run bracketed (01:15–01:20;
60 runs, 10 kept marked). The `measured` column is 8336b21f's: the ratified rows' `scaling` figure
and the target row's medians of 5.

| check | measured | criterion | warm: `scaling --warm`, operations 2 and 3 (its first operation) | `scaling`, medians of 3 | medians of 5: 8336b21f | d2be1fdf beside it | warm, medians of 5: 8336b21f / d2be1fdf | the release tree's re-check (d2be1fdf): measured / warm |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5, ratified) | **10.07×** | at least 8× | 10.83× (9.81×) | 10.07× (987 / 98 ms) | 9.86× (966 / 98 ms) | 10.18× (1 018 / 100 ms) | 11.03× / 10.72× | 10.13× / 10.82× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2, ratified) | **9.20×** | at least 7× | 8.88× (8.68×) | 9.20× (994 / 108 ms) | 8.94× (974 / 109 ms) | 9.30× (1 023 / 110 ms) | 9.04× / 9.29× | 9.18× / 9.33× |
| G.5's 10 µs bodies inside one transaction on 15 workers, window 16 (D38's check of the owner's target, at least 5× cold by D46) | **5.73×** (window 16; 0.95× under window 0) | at least 5× | 5.62× (5.71×) | 5.67× (998 / 176 ms) | 5.73× (986 / 172 ms) | 5.87× (1 022 / 174 ms) | 5.66× / 5.84× | 5.83× / 5.88× |

**All three checks hold after WS-K11**: 10.07× against 8×, 9.20× against 7× and D38's row 5.73×
against 5× (D46); warm 10.83×, 8.88× and 5.62×. **What moved is the inline loop, not the work**:
8336b21f's inline loops run 3.5 to 5.1 % faster than d2be1fdf's in the same runs (965–986 against
1 017–1 034 ms), back at the candidate's (961–965 ms in Hold R1), while its cold operations read the
same within 2 % (98–172 against 100–174 ms). So the cold ratios over the inline loop read 2.4 to
3.9 % lower beside d2be1fdf in the same runs (9.86×, 8.94× and 5.73× against 10.18×, 9.30× and
5.87×), and the recorded numbers move against d2be1fdf's section by −1.7 to +0.2 % cold and +0.1 to
−4.8 % warm (8.88× against 9.33× for Q.2's warm row: its operations 108.5 against 109.5 ms, its
inline loop 964 against 1 022). WS-K11's code, 224 bytes of it, moved the binary's layout again —
the inline loop back to the candidate's speed —, as the version bump had moved it the other way (the
release tree's re-check above). The stopped attempts' readings agree within their marks: the checks'
cold rows 9.94×, 8.76× and 5.74× and 9.58×, 8.81× and 5.54×, `scaling` 10.04×, 8.78× and 5.53×. An
invocation on one worker costs 0.44 µs over 1 µs bodies.

### The rows the fix can move

**A transfer result and its claim** (`sched_costs --runs 5 --only publication`, 8336b21f's bench
with each build's binary and image, the invocations in turn — 8336b21f, d2be1fdf, 8336b21f,
d2be1fdf —, 01:24–01:26, every section quiet, d2be1fdf's first run marked once and run again): µs
per round trip beyond the plain future's — the transfer claim **12.90 and 12.85 on 8336b21f, 13.15
and 13.10 on d2be1fdf**; a future's result 1.90 against 1.95 µs a round trip; a typed failure 6.95
against 7.00 and 6.90. WS-K11's endpoint step through `Ledger::settle_endpoint` costs a transfer
nothing measurable (0.25 µs less, within the rows' spread).

**Pending endpoints among the collector's roots** (`gc_costs --runs 5 --only roots`, each build's
own bench, in-process on the booted image, 01:26–01:27): 10 000 pending `TransferReceiver`s pause a
collection **3.66 / 3.93 / 3.59 ms** at the base, the peak and after the release on 8336b21f and
3.53 / 3.84 / 3.58 on d2be1fdf; after the release both hold the base's 20 ledger roots. **Nothing
the fix touches moved.**

**`tools/baseline_check.py` on this section**: without `--with-benches` "the §34.4 baseline is
present, measured on this tree, every check holds" (8336b21f an ancestor of `HEAD`, nothing measured
changed since, the release machine, the nine categories, the recorded checks 10.07×, 9.20× and 5.73×
with the warm 10.83×, 8.88× and 5.62× beside them); with `--with-benches` green: the same verdict,
the gate's rerun of `family_costs --runs 3 --only scaling` from a quiet machine (3.4 % before, 1.9 %
after) reading 10.31×, 8.95× and 5.72×, each passing.

## The platform study (ADR-025): the release machine

*Slice WS-P3.4 writes this section: ADR-025's sets on the release machine (ADR-025 E, F.2).*

## The platform study (ADR-025): the owner's Linux machine

*Slice WS-P3.2 writes this section: ADR-025's sets and the variants V1, V5 and V6 on the owner's
Linux machine (ADR-025 E, F.2).*

## The platform study (ADR-025): the owner's Windows machine

ADR-025's measurement set on the owner's Windows machine, slice WS-P3.3 (ADR-025 B, C.1, D, E): the
sets A (the categories), B (scaling), C (the suites) and the additions (`platform_costs` with the
owner's addition D56's `smt`, and `sched_costs --only strings`), each in two sessions, and the
variants V2 (the processor groups, with D56's equal worker counts), V3 (the measuring feature
`timer-period`) and V4 (the measuring feature `zeroed-semispaces`), each alternating with the
default run by run. **Data, not checks**: D39 binds the release machine alone and nothing here is a
check; no number here is set against another machine's, which is slice P3.5's comparison. This
heading does not name the §34.4 baseline, so `tools/baseline_check.py` keeps reading the release
tree's section. Measured on 2026-11-02 and 2026-11-03 in the holds below, every one under the driver
`tools/platform_study.py`.

**Commit:** `1d72e355` — S, slice WS-P3.1's merge on main (ADR-025 D.1) — carried to the machine as
a `git bundle` through its share and cloned there, the clone's `HEAD` checked against S.

**The machine**, as `tools/machine.py describe` names it: AMD Ryzen Threadripper PRO 9985WX 64-Cores
(Windows): 64 cores, 128 logical processors in 2 processor groups of up to 64 (available_parallelism
64); 255 GiB of memory — eight DDR5 modules of 32 GB at 7 200 MT/s (rated 4 800), one on each of the
eight channels. `tools/machine.py topology`: a core's two hardware threads numbered next to each
other, eight L3 slices of 16 logical processors, two processor groups of 64 logical processors (32
cores and four slices each). The system as `tools/platform_study.py state` read it at the start of
every hold, the same each time: Windows 11 Pro, build 10.0.26300 (German display language), the
power plan High performance (`8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c`; core parking off),
virtualization-based security running with HVCI (the kernel as Hyper-V's root partition), Defender's
real-time protection on; 4 KiB pages. A standard installation (the owner's decision D55): nothing
was changed for the study.

**Process Lasso**, installed by the owner: its ProBalance — a process's priority class lowered to
below normal for at least 4.2 s when it uses more than 2 % of the machine for 900 ms while the total
is above 7 % (normal-priority processes only; services and the foreground excluded; no affinity
restraint) — was on during slice P3.1's smoke runs and this slice's preparation, and its log shows
it restraining `manytalk.exe` and the benches then, multi-worker runs above all and once a
one-worker one. **The owner switched it off at 18:39 on 2026-11-02, before the first hold**
(`prolasso.ini`'s `OocOn=false`), and a busy application of the owner's ended (P3.1's idle floor had
read 1.6 to 2 %; the holds' floors are in their table). `OocOn` was read before every hold and
stayed off, and the log names none of the holds' processes (the table of holds).

**The toolchain:** rustc 1.99.1 (58cf8f9c3 2026-10-13) and cargo 1.99.1 (5f94df478 2026-08-27)
through rustup 1.29.2. The work directory carries the override `1.99.1`, but inside the checkout the
repository's `rust-toolchain.toml` (`stable`) is the nearer and wins: the builds use the account's
`stable`, the same compiler (commit 58cf8f9c35b3…, as the `1.99.1` toolchain). The driver checked
`rustc 1.99.1` at the start of every hold (D.1).

**The binaries**, release builds of S (the benches in the bench profile), each over the image its
own tree built from its corpus — every image 469685d6…bfe8, 12 810 920 bytes, main's byte for byte;
the driver records each run's binaries in full:

| build | tree | `manytalk.exe` SHA-256 | bytes | for |
|---|---|---|---:|---|
| the checkout | `repo` | `6a5fdf6a…96a9` | 5 486 592 | sets A, B, C, the additions; V2 |
| V3's default | `v3\b0`, a `git archive` of S | `4a804823…df9c` | 5 486 592 | V3 |
| `timer-period` | `v3\b1`, the same | `323d2f1d…c179` | 5 487 104 | V3 |
| V4's default | `v4\b0`, a `git archive` of S | `a99ec6eb…49de` | 5 486 592 | V4 |
| `zeroed-semispaces` | `v4\b1`, the same | `70f69deb…2f07` | 5 422 592 | V4 |

The default builds differ by their paths alone; a variant's two trees lie at paths of one length
(D.2). The checkout's benches, each SHA-256's first eight digits: `commit_clock` be3ed93d,
`family_costs` 11ff4f62, `gc_costs` 0a743585, `level0_costs` 8e7c8e62, `platform_costs` 3cca648a,
`sched_costs` 5ca0c104, `tm_costs` 6d5a57f8, `tx_costs` 5a7a4773. The measuring builds do what they
are for (data, before the holds): 200 sleeps of 1 ms (slice N2.1's probe) took 3 111 and 3 122 ms
under V3's default (the reference executor, one worker) and 507 and 505 ms under `timer-period`;
`run --eval '3 + 4'` peaked at 118 MB of committed memory under V4's default and 4 209 MB under
`zeroed-semispaces`, its two semispaces committed at once.

**Method** (ADR-025 D, by the driver slice P3.1 built). A hold is one `python
tools/platform_study.py run SET --runs N --out DIR --lock WORKDIR\MEASURING --limit S [--only IDS]
[--pad N] [--builds DIR]` (WORKDIR the work directory, `manytalk-p3.3` in the account's profile)
under Git Bash, the interpreter named by its own path, started detached through WMI
(`Win32_Process.Create`, as slice N2.1 found) as one process tree under the hold's limit
(`tools/proctree.py`, a Job Object stopping the whole tree), and followed by its process id
(`Wait-Process`); the holds ran back to back, one at a time, in the integrator's window. The driver
takes the lock, checks the toolchain and the binaries, builds the image, reads the hold's idle floor
— ten readings of the total CPU usage, user + sys over two seconds, `GetSystemTimes` summed over
both processor groups — and begins only when it lies below the quiet limit, 1 % (the owner's
decision D55: 1.28 of the 128 hardware threads). Each command waits for a reading below it (at most
60 s) and reads again after it; every bench gets `--mark-at 1.00`, so that its own brackets — a
reading before and after every timed run, or a section's — repeat a run read at 1 % or more once and
keep it marked when both tries read so, and mark a section read so; a suite run read so is repeated
once by the driver. The benches' medians are their own: `--runs 5` (set B `--runs 3`), and some
sections at medians of 3 whatever `--runs` says (`family_costs`' `scaling`, `sched_costs`'
`futures-demo` and `subdivisions`, `gc_costs`' `rate` and `serial`); the suites run five rounds. A
variant runs each command with `--runs 1` once per round under each of its configurations in turn,
the order reversed every other round (D.2): V3 and V4 five rounds, V2 three (as V1's on the owner's
Linux machine, the integrator's ruling). **In the tables** a row's value is t, the median of its
medians over the sessions (the additions: also over the environment sizes), followed by the range of
those medians (A.2): `t (lo–hi)`; a column that does not vary between them is printed plainly. The
holds, their limits and their readings — `OocOn` read off before each, and ProBalance's entries for
the hold's processes counted after it:

| hold | set, commands | `--runs` | `--pad` | the hold, start–end | limit / `--limit` | floor, % (ten readings) | the commands' readings, % | marked | ProBalance, entries of ours |
|---|---|---:|---:|---|---|---|---|---|---|
| H01 | C | 5 | 0 | 18:57–19:10 (13 min) | 3600 s / 3500 s | 0.43 (0.26–0.68) | 0.20–1.25 | 1 command read at the limit; 1 repeated | off, 0 |
| H02 | additions | 5 | 0 | 19:10–19:37 (27 min) | 3600 s / 3500 s | 0.54 (0.22–0.78) | 0.34–1.30 | timed runs: 22 repeated, 16 kept marked; 1 section read at the limit | off, 0 |
| H03 | A, `--only A.sched_costs,A.family_costs,A.tx_costs,A.tm_costs,A.commit_clock,A.gc_costs` | 5 | 0 | 19:37–20:01 (24 min) | 3600 s / 3500 s | 0.36 (0.15–0.92) | 0.24–0.86 | 4 sections read at the limit | off, 0 |
| H04 | A, `--only A.level0_costs` | 5 | 0 | 20:02–20:44 (42 min) | 3600 s / 3500 s | 0.39 (0.23–1.39) | 0.28–0.40 | timed runs: 39 repeated, 37 kept marked; 2 sections read at the limit | off, 0 |
| H05 | B, `--only B.family_costs,B.sched_costs,B.gc_costs` | 3 | 0 | 20:44–21:02 (18 min) | 3600 s / 3500 s | 0.30 (0.23–0.72) | 0.30–0.70 | none | off, 0 |
| H06 | B, `--only B.level0_costs` | 3 | 0 | 21:02–22:22 (79 min) | 5600 s / 5400 s | 0.34 (0.19–0.83) | 0.23–0.76 | timed runs: 64 repeated, 58 kept marked | off, 0 |
| H07 | V3 | 5 | 0 | 22:22–23:07 (44 min) | 3600 s / 3500 s | 0.34 (0.29–0.81) | 0.20–1.09 | 1 command read at the limit; 1 repeated; timed runs: 12 repeated, 10 kept marked; 4 sections read at the limit | off, 0 |
| H08 | V4 | 5 | 0 | 23:07–23:50 (43 min) | 3600 s / 3500 s | 0.39 (0.21–0.73) | 0.19–1.11 | 1 command read at the limit; timed runs: 15 repeated, 11 kept marked; 4 sections read at the limit | off, 0 |
| H09 | V2, `--only V2.family_costs-15,V2.sched_costs-15,V2.gc_costs-15` | 3 | 0 | 23:51–00:19 (28 min) | 3600 s / 3500 s | 0.60 (0.21–1.13) | 0.25–1.10 | 1 command read at the limit; 6 sections read at the limit | off, 0 |
| H10 | V2, `--only V2.family_costs-63,V2.sched_costs-63,V2.gc_costs-63,V2.family_costs-127,V2.sched_costs-127,V2.gc_costs-127` | 3 | 0 | 00:20–00:38 (19 min) | 3600 s / 3500 s | 0.47 (0.27–0.87) | 0.20–1.24 | 1 command read at the limit; 4 sections read at the limit | off, 0 |
| H11 | V2, `--only V2.family_costs-k8,V2.sched_costs-k8,V2.family_costs-k16,V2.sched_costs-k16` | 3 | 0 | 00:39–01:11 (33 min) | 3600 s / 3500 s | 0.34 (0.29–0.89) | 0.22–1.54 | 1 command read at the limit; 4 sections read at the limit | off, 0 |
| H12 | V2, `--only V2.family_costs-k32,V2.sched_costs-k32,V2.family_costs-k64,V2.sched_costs-k64` | 3 | 0 | 01:11–01:42 (31 min) | 3600 s / 3500 s | 0.55 (0.18–0.86) | 0.20–1.33 | 1 command read at the limit; 4 sections read at the limit | off, 0 |
| H13 | additions | 5 | 1280 | 01:42–02:10 (27 min) | 3600 s / 3500 s | 0.33 (0.21–1.32) | 0.28–0.74 | timed runs: 35 repeated, 30 kept marked | off, 0 |
| H14 | additions | 5 | 2560 | 02:10–02:37 (27 min) | 3600 s / 3500 s | 0.49 (0.22–0.93) | 0.32–0.50 | timed runs: 25 repeated, 19 kept marked; 2 sections read at the limit | off, 0 |
| H15 | C | 5 | 0 | 02:37–02:49 (12 min) | 3600 s / 3500 s | 0.42 (0.22–1.69) | 0.22–0.79 | none | off, 0 |
| H16 | additions | 5 | 0 | 02:50–03:17 (27 min) | 3600 s / 3500 s | 0.35 (0.23–0.68) | 0.31–1.58 | timed runs: 32 repeated, 28 kept marked; 2 sections read at the limit | off, 0 |
| H17 | A, `--only A.sched_costs,A.family_costs,A.tx_costs,A.tm_costs,A.commit_clock,A.gc_costs` | 5 | 0 | 03:17–03:41 (24 min) | 3600 s / 3500 s | 0.33 (0.23–0.71) | 0.28–0.76 | 9 sections read at the limit | off, 0 |
| H18 | A, `--only A.level0_costs` | 5 | 0 | 03:41–04:23 (42 min) | 3600 s / 3500 s | 0.29 (0.25–1.02) | 0.32–0.34 | timed runs: 36 repeated, 34 kept marked; 1 section read at the limit | off, 0 |
| H19 | B, `--only B.family_costs,B.sched_costs,B.gc_costs` | 3 | 0 | 04:24–04:41 (18 min) | 3600 s / 3500 s | 0.35 (0.24–0.93) | 0.22–0.70 | none | off, 0 |
| H20 | B, `--only B.level0_costs` | 3 | 0 | 04:42–06:01 (79 min) | 5600 s / 5400 s | 0.34 (0.18–0.86) | 0.24–0.50 | timed runs: 65 repeated, 60 kept marked | off, 0 |

Twenty holds from 2026-11-02 18:57 to 2026-11-03 06:02, 10 h 57 min in all, every command exiting 0;
the floors 0.29 to 0.60 % (single readings 0.15 to 1.69 %); of the bracketed benches' 5 170 timed
runs 345 were repeated and 303 kept marked (5.9 %), and 47 of the per-section benches' 327 sections
read 1 % or more at their start or end, none in both sessions (those benches repeat no marked
section: the tables carry the values as measured). During H20 the link to the machine was down from
about 05:00 to 09:08 (the owner's Linux machine's at the same time, the cause on the machines'
side): the hold, started detached, ran on to its end at 06:02, and the machine did not reboot (its
boot time lies before the hold's start).

### Set C, the suites (ADR-025 B.1)

`manytalk test --coverage` over the image, under the reference executor, at `--workers 15` and at
the machine's default, 63 workers (`available_parallelism` − 1, one processor group's 64 less one),
five rounds in each session (H01, H15); each round's results file is kept beside the records, every
test's `duration_ms` in it for slice P3.5's sum over the tests that pass on all three machines.
Every round passed 1 726 tests and skipped 91 (those need the `fault-injection` build).

| suite run | tests passed / skipped | wall time, s (start to exit) | the run's own `duration_ms`, s | the passed tests' `duration_ms` summed, s | the rounds' range per session, wall s |
|---|---:|---:|---:|---:|---|
| the reference executor | 1 726 / 91 | 42.1 (42.1–42.2) | 42.0 (42.0–42.0) | 41.4 (41.4–41.4) | S1 42.0–42.3 (5 rounds); S2 42.0–42.2 (5 rounds) |
| 15 workers | 1 726 / 91 | 42.4 (42.4–42.5) | 42.3 (42.3–42.4) | 41.6 (41.5–41.6) | S1 42.2–42.8 (5 rounds); S2 42.3–42.8 (5 rounds) |
| 63 workers (the default) | 1 726 / 91 | 42.9 (42.9–42.9) | 42.8 (42.8–42.8) | 41.8 (41.8–41.9) | S1 42.6–42.9 (5 rounds); S2 42.7–43.2 (5 rounds) |

### The additions: `platform_costs` and the String rows (ADR-025 B.2; D56)

`platform_costs --runs 5`, its eight sections, and `sched_costs --runs 5 --only strings` beside its
`interp` rows (the driver's set of the additions), in two sessions at the default environment (H02,
H16) and at `MT_PAD` 1 280 and 2 560 bytes (H13, H14; D.6, the integrator's ruling): each row's t
and its range over those four.

#### `platform_costs`

**one core's interpreter throughput (ADR-025 B.2 `interp`): loops through `manytalk run`, under the
reference executor and on one worker**

| row | what | executor | iterations | ms | ns per iteration | ns per operation, over `loop` |
|---|---|---|---:|---:|---:|---:|
| loop | `1 to: n do: [ :i \| x := i ]`: the loop and a store | reference | 4 000 000 | 667.5 (663.0–669.0) | 166.8 (165.8–167.2) | - |
| send | `x := i yourself`: a monomorphic send of `Object >> yourself` (`^ self`) | reference | 4 000 000 | 1 100.5 (1 093.0–1 121.0) | 275.1 (273.2–280.2) | 108.2 (107.0–113.8) |
| SmallInteger | `x := x + i`: SmallInteger addition | reference | 4 000 000 | 813.5 (806.0–816.0) | 203.4 (201.5–204.0) | 36.1 (35.0–38.2) |
| Float | `f := f + 1.5`: Float addition, a boxed Float allocated | reference | 2 000 000 | 1 285.5 (1 283.0–1 288.0) | 642.8 (641.5–644.0) | 476.0 (474.8–477.5) |
| object | `x := Message basicNew`: a small object's allocation (two slots) | reference | 2 000 000 | 583.0 (579.0–585.0) | 291.5 (289.5–292.5) | 125.2 (122.2–125.5) |
| Array | `x := Array new: 16`: an Array's allocation | reference | 2 000 000 | 1 087.0 (1 078.0–1 095.0) | 543.5 (539.0–547.5) | 377.0 (372.5–380.2) |
| garbage | `x := Array new: 1000` until it has collected many times: allocation with its collections | reference | 100 000 | 555.0 (548.0–556.0) | 5 550.0 (5 480.0–5 560.0) | 5 383.1 (5 314.2–5 392.8) |
| Plain | `tx_costs`' `Plain` loop verbatim (C.1), one million iterations | reference | 1 000 000 | 4 271.5 (4 269.0–4 287.0) | 4 271.5 (4 269.0–4 287.0) | - |
| loop | `1 to: n do: [ :i \| x := i ]`: the loop and a store | 1 worker | 4 000 000 | 658.5 (656.0–667.0) | 164.7 (164.0–166.8) | - |
| send | `x := i yourself`: a monomorphic send of `Object >> yourself` (`^ self`) | 1 worker | 4 000 000 | 1 088.5 (1 086.0–1 092.0) | 272.1 (271.5–273.0) | 107.5 (104.8–109.0) |
| SmallInteger | `x := x + i`: SmallInteger addition | 1 worker | 4 000 000 | 806.0 (798.0–816.0) | 201.5 (199.5–204.0) | 37.1 (32.8–39.5) |
| Float | `f := f + 1.5`: Float addition, a boxed Float allocated | 1 worker | 2 000 000 | 1 278.0 (1 274.0–1 283.0) | 639.0 (637.0–641.5) | 474.4 (472.2–475.5) |
| object | `x := Message basicNew`: a small object's allocation (two slots) | 1 worker | 2 000 000 | 575.5 (573.0–585.0) | 287.8 (286.5–292.5) | 122.4 (121.2–128.5) |
| Array | `x := Array new: 16`: an Array's allocation | 1 worker | 2 000 000 | 1 080.5 (1 077.0–1 095.0) | 540.2 (538.5–547.5) | 375.4 (372.2–383.5) |
| garbage | `x := Array new: 1000` until it has collected many times: allocation with its collections | 1 worker | 100 000 | 550.0 (548.0–554.0) | 5 500.0 (5 480.0–5 540.0) | 5 335.8 (5 313.2–5 375.2) |
| Plain | `tx_costs`' `Plain` loop verbatim (C.1), one million iterations | 1 worker | 1 000 000 | 4 249.5 (4 238.0–4 281.0) | 4 249.5 (4 238.0–4 281.0) | - |

_Every row: environment: 0 bytes, 1280 bytes, 2560 bytes._

| executor | their pauses, ms | ns per allocation of 1 000 slots | µs per collection, wall |
|---|---:|---:|---:|
| reference | 408.0 (402.0–409.0) | 5 550.0 (5 480.0–5 560.0) | 9 098.4 (8 983.6–9 114.8) |
| 1 worker | 405.5 (403.0–409.0) | 5 500.0 (5 480.0–5 540.0) | 9 016.4 (8 983.6–9 082.0) |

_Every row: environment: 0 bytes, 1280 bytes, 2560 bytes; collections in the garbage loop: 61.0._

**the wake (ADR-025 B.2 `wake`): a token handed between two threads and back by park/unpark and by
spinning on one cache line, by placement**

| hand | round trips a run | µs per round trip | 90th percentile | mean from the span |
|---|---:|---:|---:|---:|
| park/unpark | 20 000 | 0.700 | 0.800 (0.700–0.800) | 0.740 (0.646–0.749) |
| spin | 200 000 | 0.100 | 0.100 | 0.070 (0.068–0.077) |

_Every row: pair: where the system puts it._

| pair | the system's wake: park/unpark less spin, µs per round trip (two wakes) |
|---|---:|
| where the system puts it | 0.600 |

**the timer (ADR-025 B.2 `timer`): the overshoot of timed waits of 1, 2 and 10 ms, and 200 sleeps of
1 ms through `manytalk run`**

| wait | asked, ms | waits | overshoot µs: minimum | median | 90th percentile | 99th percentile | maximum | early returns |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `thread::sleep` | 1 | 1 000 | 11.6 (6.5–13.1) | 518.5 (516.1–520.7) | 557.7 (555.4–557.9) | 644.2 (611.3–672.9) | 1 089.8 (906.7–1 261.3) | 0 |
| `thread::sleep` | 2 | 500 | 8.2 (7.6–10.6) | 501.4 (499.7–503.7) | 518.4 (516.0–523.3) | 591.8 (581.7–617.9) | 894.0 (703.9–1 156.3) | 0 |
| `thread::sleep` | 10 | 200 | 14.5 (13.8–14.9) | 474.4 (461.7–489.8) | 517.0 (514.2–522.5) | 585.5 (577.6–594.8) | 663.0 (613.2–693.7) | 0 |
| `thread::park_timeout` | 1 | 1 000 | -614.2 (-946.9–95.7) | 14 940.1 (14 861.5–14 977.9) | 15 030.1 (15 023.2–15 032.6) | 15 125.2 (15 106.2–15 144.9) | 15 383.9 (15 165.1–15 552.5) | 1 (0–1) |
| `thread::park_timeout` | 2 | 500 | 2 060.8 (-201.6–3 625.3) | 13 971.1 (13 882.1–13 991.1) | 14 032.0 (14 024.0–14 038.6) | 14 147.5 (14 116.7–14 159.5) | 14 450.7 (14 190.0–14 582.1) | 0 (0–1) |
| `thread::park_timeout` | 10 | 200 | 929.5 (223.9–3 080.6) | 5 922.9 (5 881.9–5 951.7) | 6 031.6 (6 012.8–6 043.5) | 7 401.6 (6 060.1–8 726.3) | 14 405.1 (6 072.0–14 895.1) | 0 |
| `Condvar::wait_timeout` | 1 | 1 000 | -113.1 (-742.4–3 301.5) | 14 955.9 (14 752.0–14 975.4) | 15 030.2 (15 024.6–15 032.4) | 15 144.1 (15 134.2–15 146.1) | 15 582.8 (15 528.9–15 605.8) | 0 (0–2) |
| `Condvar::wait_timeout` | 2 | 500 | 1 422.9 (337.4–3 671.3) | 13 979.0 (13 884.7–13 982.8) | 14 037.7 (14 024.9–14 042.9) | 14 123.0 (14 113.0–14 127.4) | 14 524.5 (14 500.1–14 590.6) | 0 |
| `Condvar::wait_timeout` | 10 | 200 | 1 125.5 (-255.5–3 890.1) | 5 956.9 (5 887.8–5 989.4) | 6 042.5 (6 029.9–6 051.2) | 10 416.9 (6 506.7–11 815.2) | 13 757.6 (13 581.3–14 297.6) | 0 (0–1) |

| executor | ms | ms per sleep | overshoot per sleep, µs |
|---|---:|---:|---:|
| reference | 3 135.0 (3 121.0–3 144.0) | 15.675 (15.605–15.720) | 14 675.0 (14 605.0–14 720.0) |
| 1 worker | 3 142.5 (3 132.0–3 148.0) | 15.713 (15.660–15.740) | 14 712.5 (14 660.0–14 740.0) |

_Every row: `SystemClock sleepMillis: 1` × 200: N2.1's probe._

**thread spawn (ADR-025 B.2 `spawn`): one thread spawned and joined, and pools spawned until every
thread runs, then joined**

| one thread spawned and joined | a run | µs | 90th percentile |
|---|---:|---:|---:|
| `thread::spawn(…).join()` | 2 000 | 40.3 (40.0–41.6) | 50.2 (49.4–64.0) |

| a pool of threads | µs until every thread runs | µs until every one is joined | µs per thread |
|---:|---:|---:|---:|
| 15 | 372.1 (369.9–376.5) | 506.9 (504.1–529.7) | 33.79 (33.61–35.31) |
| 63 | 1 449.7 (1 435.3–1 465.9) | 2 189.7 (2 161.0–2 208.0) | 34.76 (34.30–35.05) |
| 127 | 2 997.6 (2 966.3–3 044.4) | 4 642.5 (4 614.0–4 697.9) | 36.56 (36.33–36.99) |

_Every row: pools a run: 20._

**process start (ADR-025 B.2 `process`): `manytalk --version`, and `manytalk run --eval '0'` with
its image's load, from start to exit**

| command | starts a run | ms per start | 90th percentile | minimum |
|---|---:|---:|---:|---:|
| `manytalk --version` | 40 | 3.92 (3.88–4.03) | 4.17 (4.16–4.31) | 3.69 (3.67–3.71) |
| `manytalk run --image … --eval '0'` | 20 | 21.30 (21.23–21.46) | 22.05 (21.50–22.46) | 20.60 (20.46–20.68) |

**commit and first touch (ADR-025 B.2 `commit`): the heap's own semispaces, the system allocator,
small allocations**

| path | µs to create | µs per MiB, first touch (first semispace) | first touch (second semispace) | written again (warm) | first touch less warm |
|---|---:|---:|---:|---:|---:|
| the heap's semispaces (objects of 1 024 words) | 19.7 (19.3–20.6) | 207.3 (206.3–210.2) | 205.7 (204.3–210.0) | 126.4 (125.9–126.4) | 80.3 (78.9–83.7) |
| the system allocator (a zeroed `Vec`, a byte every 4 KiB) | 12.8 (12.1–13.3) | 69.8 (69.6–70.2) | - | 2.4 (1.8–2.9) | 67.5 (66.6–68.3) |

_Every row: MiB: 256._

| threads | per thread | ns per allocation and free |
|---:|---:|---:|
| 1 | 20 000 000 | 20.02 (19.86–20.21) |
| 15 | 5 000 000 | 156.34 (152.01–178.10) |

_Every row: small allocations (64 bytes, allocated and freed): the system allocator._

**the memory (ADR-025 B.2 `memory`): a dependent-load chase over 16 KiB to 4 GiB, and streaming
reads and copies on 1, 8 and one thread per core**

| buffer | lines | ns per load |
|---:|---:|---:|
| 16 KiB | 256 | 1.13 (1.13–1.14) |
| 32 KiB | 512 | 1.13 (1.13–1.15) |
| 64 KiB | 1 024 | 3.02 (3.02–3.04) |
| 128 KiB | 2 048 | 3.04 (3.02–3.08) |
| 256 KiB | 4 096 | 3.04 (3.03–3.06) |
| 512 KiB | 8 192 | 3.05 (3.04–3.06) |
| 1 MiB | 16 384 | 3.93 (3.75–3.96) |
| 2 MiB | 32 768 | 7.71 (7.69–7.72) |
| 4 MiB | 65 536 | 9.64 (9.55–9.85) |
| 8 MiB | 131 072 | 10.57 (10.48–10.86) |
| 16 MiB | 262 144 | 11.65 (11.32–12.37) |
| 32 MiB | 524 288 | 41.78 (39.30–45.17) |
| 64 MiB | 1 048 576 | 78.19 (77.59–78.84) |
| 128 MiB | 2 097 152 | 91.19 (90.63–92.44) |
| 256 MiB | 4 194 304 | 97.94 (97.48–99.24) |
| 512 MiB | 8 388 608 | 103.25 (101.89–104.11) |
| 1 GiB | 16 777 216 | 105.81 (104.94–106.64) |
| 2 GiB | 33 554 432 | 108.53 (107.14–109.93) |
| 4 GiB | 67 108 864 | 114.47 (113.48–115.13) |

_Every row: loads a run: 16 777 216._

| stream | MiB | threads | GB/s |
|---|---:|---:|---:|
| read (a sum of every word) | 2 048 | 1 | 62.5 (62.1–63.1) |
| read (a sum of every word) | 2 048 | 8 | 70.1 (68.8–76.1) |
| read (a sum of every word) | 2 048 | 64 | 325.7 (323.4–327.3) |
| copy (`copy_from_slice`, read + written) | 1 024 + 1 024 | 1 | 74.2 (72.9–74.6) |
| copy (`copy_from_slice`, read + written) | 1 024 + 1 024 | 8 | 77.6 (77.0–84.1) |
| copy (`copy_from_slice`, read + written) | 1 024 + 1 024 | 64 | 358.1 (349.5–365.7) |

_Every row: passes a run: 4._

**hyper-threads against real cores (the owner's addition D56, `smt`): four workloads alone on a
core, on one core's two threads and on two cores of one L3 slice**

| workload | placement | copies | per-copy time, s | total throughput |
|---|---|---:|---:|---:|
| (i) the interpreter: `interp`'s monomorphic send loop, `manytalk run` under the reference executor | (A) one copy alone on a core, its sibling idle | 1 | 1.153 (1.145–1.160) | 3.47 M sends/s (3.45–3.49) |
| (i) the interpreter: `interp`'s monomorphic send loop, `manytalk run` under the reference executor | (B) two copies on one core's two hardware threads | 2 | 2.024 (2.007–2.057) | 3.95 M sends/s (3.89–3.99) |
| (i) the interpreter: `interp`'s monomorphic send loop, `manytalk run` under the reference executor | (C) two copies on two cores of one L3 slice | 2 | 1.137 (1.113–1.157) | 7.04 M sends/s (6.91–7.19) |
| (ii) a pure integer loop in Rust: four independent multiply–xorshift chains | (A) one copy alone on a core, its sibling idle | 1 | 1.360 (1.303–1.361) | 3.16 G iterations/s (3.16–3.30) |
| (ii) a pure integer loop in Rust: four independent multiply–xorshift chains | (B) two copies on one core's two hardware threads | 2 | 1.895 (1.803–1.896) | 4.54 G iterations/s (4.53–4.76) |
| (ii) a pure integer loop in Rust: four independent multiply–xorshift chains | (C) two copies on two cores of one L3 slice | 2 | 1.333 (1.300–1.359) | 6.45 G iterations/s (6.32–6.61) |
| (iii) the dependent-load chase over 256 MiB, past an L3 slice: latency-bound | (A) one copy alone on a core, its sibling idle | 1 | 0.829 (0.827–0.830) | 10.11 M loads/s (10.10–10.15) |
| (iii) the dependent-load chase over 256 MiB, past an L3 slice: latency-bound | (B) two copies on one core's two hardware threads | 2 | 0.877 (0.871–0.880) | 19.12 M loads/s (19.06–19.27) |
| (iii) the dependent-load chase over 256 MiB, past an L3 slice: latency-bound | (C) two copies on two cores of one L3 slice | 2 | 0.843 (0.842–0.844) | 19.89 M loads/s (19.88–19.93) |
| (iv) a streaming read, a sum of every word of 512 MiB: bandwidth-bound | (A) one copy alone on a core, its sibling idle | 1 | 0.550 (0.549–0.550) | 62.53 GB/s (62.46–62.64) |
| (iv) a streaming read, a sum of every word of 512 MiB: bandwidth-bound | (B) two copies on one core's two hardware threads | 2 | 1.068 (1.065–1.070) | 64.34 GB/s (64.24–64.51) |
| (iv) a streaming read, a sum of every word of 512 MiB: bandwidth-bound | (C) two copies on two cores of one L3 slice | 2 | 1.033 | 66.53 GB/s (66.50–66.55) |

| workload | the SMT yield: throughput (B) / (A) | the per-thread slowdown: time (B) / (A) | two cores of one slice: throughput (C) / (A) |
|---|---:|---:|---:|
| interp | 1.13× (1.13–1.15) | 1.76× (1.74–1.77) | 2.02× (1.99–2.07) |
| alu | 1.43× (1.38–1.51) | 1.39× (1.32–1.45) | 2.00× (2.00–2.08) |
| chase | 1.89× (1.88–1.91) | 1.06× (1.05–1.06) | 1.97× (1.96–1.97) |
| stream | 1.03× | 1.94× (1.94–1.95) | 1.06× (1.06–1.07) |

| the interpreter loop on one core's thread, its sibling running | the loop's time, s | slowdown against the loop alone (A) | the sibling's throughput |
|---|---:|---:|---:|
| (iii) the chase | 1.820 (1.790–1.847) | 1.57× (1.55–1.61) | 40.95 M loads/s (39.95–42.70) |
| (iv) the streaming read | 2.706 (2.675–2.735) | 2.35× (2.32–2.37) | 57.33 GB/s (56.58–58.61) |

#### `sched_costs --only strings`

**constant-time indexing of long strings (E.4 b): `String >> at:` and `size` in a character loop
over 16, 1 024 and 16 384 characters, ASCII and not, through `manytalk run` (one worker)**

| string | send | characters | calls | the ASCII kind | ms | ns per call |
|---|---|---:|---:|---|---:|---:|
| ASCII (`a`) | `at:` | 16 | 1 048 576 | yes | 280.5 (275.0–284.0) | 267.5 (262.3–270.8) |
| ASCII (`a`) | `at:` | 1 024 | 1 048 576 | yes | 261.5 (260.0–264.0) | 249.4 (248.0–251.8) |
| ASCII (`a`) | `at:` | 16 384 | 1 048 576 | yes | 263.5 (262.0–267.0) | 251.3 (249.9–254.6) |
| non-ASCII (`ä`, two bytes) | `at:` | 16 | 1 048 576 | no | 303.5 (302.0–310.0) | 289.4 (288.0–295.6) |
| non-ASCII (`ä`, two bytes) | `at:` | 1 024 | 262 144 | no | 208.0 (205.0–210.0) | 793.5 (782.0–801.1) |
| non-ASCII (`ä`, two bytes) | `at:` | 16 384 | 16 384 | no | 129.5 (128.0–130.0) | 7 904.1 (7 812.5–7 934.6) |
| ASCII (`a`) | `size` | 16 | 1 048 576 | yes | 260.5 (258.0–267.0) | 248.4 (246.0–254.6) |
| ASCII (`a`) | `size` | 1 024 | 1 048 576 | yes | 244.0 (241.0–248.0) | 232.7 (229.8–236.5) |
| ASCII (`a`) | `size` | 16 384 | 131 072 | yes | 30.0 | 228.9 |
| non-ASCII (`ä`, two bytes) | `size` | 16 | 1 048 576 | no | 275.5 (274.0–277.0) | 262.8 (261.3–264.2) |
| non-ASCII (`ä`, two bytes) | `size` | 1 024 | 65 536 | no | 49.0 | 747.7 |
| non-ASCII (`ä`, two bytes) | `size` | 16 384 | 16 384 | no | 131.5 (131.0–132.0) | 8 026.1 (7 995.6–8 056.6) |
| ASCII but the last (`ä`) | `at:` | 16 384 | 1 048 576 | no | 345.5 (344.0–348.0) | 329.5 (328.1–331.9) |
| ASCII but the last (`ä`) | `size` | 16 384 | 16 384 | no | 62.5 (62.0–63.0) | 3 814.7 (3 784.2–3 845.2) |

_Every row: build: this build._

**The sizes, hold by hold** (D.6: a row that moves on identical code is believed only over the
sizes): `interp`'s ns per iteration, each the run median of its hold.

| row | executor | S1, 0 bytes (H02) | S2, 0 bytes (H16) | 1 280 bytes (H13) | 2 560 bytes (H14) |
|---|---|---:|---:|---:|---:|
| loop | reference | 167.2 | 166.5 | 165.8 | 167.2 |
| send | reference | 276.0 | 280.2 | 273.2 | 274.2 |
| SmallInteger | reference | 202.8 | 201.5 | 204.0 | 204.0 |
| Float | reference | 642.0 | 644.0 | 641.5 | 643.5 |
| object | reference | 292.5 | 292.0 | 291.0 | 289.5 |
| Array | reference | 542.0 | 539.0 | 545.0 | 547.5 |
| garbage | reference | 5 560.0 | 5 540.0 | 5 480.0 | 5 560.0 |
| Plain | reference | 4 287.0 | 4 269.0 | 4 270.0 | 4 273.0 |
| loop | 1 worker | 164.8 | 164.0 | 166.8 | 164.5 |
| send | 1 worker | 272.2 | 273.0 | 271.5 | 272.0 |
| SmallInteger | 1 worker | 201.5 | 201.5 | 199.5 | 204.0 |
| Float | 1 worker | 637.0 | 639.5 | 641.5 | 638.5 |
| object | 1 worker | 287.5 | 292.5 | 288.0 | 286.5 |
| Array | 1 worker | 538.5 | 547.5 | 539.0 | 541.5 |
| garbage | 1 worker | 5 540.0 | 5 510.0 | 5 480.0 | 5 490.0 |
| Plain | 1 worker | 4 256.0 | 4 238.0 | 4 281.0 | 4 243.0 |

Against the mean of the two 0-byte sessions every `interp` row at 1 280 and 2 560 bytes lies within
2 %, the moves going both ways — the largest the reference send −1.8 % and the one-worker loop +1.4
% at 1 280 bytes, the reference `Array` +1.3 % and the one-worker `SmallInteger` +1.2 % at 2 560 —,
while the two 0-byte sessions themselves differ by up to 1.7 % (the one-worker `object` and `Array`
rows): no row moves beyond the spread between the sessions. The String rows stay within 3 % of their
0-byte mean (the sessions up to 1.9 % apart). Of the memory rows the 16 MiB chase reads 12.37 ns a
load at 2 560 bytes against 11.32 to 11.77 ns in the other three holds (+6 % over the 0-byte mean),
and the 32 MiB chase, at an L3 slice's edge, 39.3 to 45.2 ns over the four (its two 0-byte sessions
already 5.5 % apart); every other chase size stays within 3 % but the 1 MiB chase at 1 280 bytes
(−4.7 %).

### Set A, the categories (ADR-025 B.1)

B.1's sections of the seven benches at 1 and 15 workers (`tm_costs` and `commit_clock` as they are),
`--runs 5`, in two holds a session — `level0_costs` alone (H04, H18), the six others together (H03,
H17) —: each row's t and its range over the two sessions.

#### `sched_costs`

`sched_costs --runs 5 --only futures,contexts,publication --workers 1,15`:

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms | futures, ms | speed-up over the inline loop | µs of overhead per future, (futures − inline) / K |
|---:|---:|---|---:|---:|---:|---:|
| 10 µs | 100 000 (10 000) | reference | 1 293.5 (1 286.0–1 301.0) | 1 903.5 (1 900.0–1 907.0) | 0.68× | 6.10 (6.06–6.14) |
| 10 µs | 100 000 (10 000) | 1 worker | 1 281.5 (1 269.0–1 294.0) | 1 865.5 (1 855.0–1 876.0) | 0.69× (0.68–0.70) | 5.84 (5.61–6.07) |
| 10 µs | 100 000 (10 000) | 15 workers | 1 279.0 (1 277.0–1 281.0) | 719.5 (710.0–729.0) | 1.78× (1.76–1.80) | - |
| 100 µs | 10 000 (10 000) | reference | 1 257.5 (1 251.0–1 264.0) | 1 353.0 (1 346.0–1 360.0) | 0.93× | 9.55 (9.50–9.60) |
| 100 µs | 10 000 (10 000) | 1 worker | 1 252.0 | 1 326.5 (1 323.0–1 330.0) | 0.94× (0.94–0.95) | 7.45 (7.10–7.80) |
| 100 µs | 10 000 (10 000) | 15 workers | 1 264.0 (1 252.0–1 276.0) | 114.0 (113.0–115.0) | 11.09× (10.89–11.29) | - |
| 1 ms | 1 000 (1 000) | reference | 1 265.5 (1 256.0–1 275.0) | 1 311.0 (1 298.0–1 324.0) | 0.96× (0.96–0.97) | 45.50 (42.00–49.00) |
| 1 ms | 1 000 (1 000) | 1 worker | 1 266.5 (1 261.0–1 272.0) | 1 289.5 (1 278.0–1 301.0) | 0.98× (0.97–1.00) | 23.00 (6.00–40.00) |
| 1 ms | 1 000 (1 000) | 15 workers | 1 278.0 (1 275.0–1 281.0) | 98.5 (97.0–100.0) | 12.98× (12.75–13.21) | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms | µs per iteration | added over the bare block, µs |
|---|---|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50 000 | 8.0 | 0.16 | 0.00 |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50 000 | 305.0 (303.0–307.0) | 6.10 (6.06–6.14) | 5.94 (5.90–5.98) |
| `(Task execute: [ i ]) value` | reference | 50 000 | 219.5 (218.0–221.0) | 4.39 (4.36–4.42) | 4.23 (4.20–4.26) |
| `([ i ] future) value` | reference | 50 000 | 180.5 (180.0–181.0) | 3.61 (3.60–3.62) | 3.45 (3.44–3.46) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50 000 | 464.0 (462.0–466.0) | 9.28 (9.24–9.32) | 9.12 (9.08–9.16) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20 000 | 111.0 | 5.55 | 5.39 |
| the bare block, `[ i ] value` | 1 worker | 50 000 | 8.0 | 0.16 | 0.00 |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50 000 | 284.0 (283.0–285.0) | 5.68 (5.66–5.70) | 5.52 (5.50–5.54) |
| `(Task execute: [ i ]) value` | 1 worker | 50 000 | 219.5 (219.0–220.0) | 4.39 (4.38–4.40) | 4.23 (4.22–4.24) |
| `([ i ] future) value` | 1 worker | 50 000 | 183.5 (183.0–184.0) | 3.67 (3.66–3.68) | 3.51 (3.50–3.52) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50 000 | 459.5 (458.0–461.0) | 9.19 (9.16–9.22) | 9.03 (9.00–9.06) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20 000 | 105.0 | 5.25 | 5.09 |
| the bare block, `[ i ] value` | 15 workers | 50 000 | 8.0 | 0.16 | 0.00 |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50 000 | 397.5 (395.0–400.0) | 7.95 (7.90–8.00) | 7.79 (7.74–7.84) |
| `(Task execute: [ i ]) value` | 15 workers | 50 000 | 253.5 (252.0–255.0) | 5.07 (5.04–5.10) | 4.91 (4.88–4.94) |
| `([ i ] future) value` | 15 workers | 50 000 | 258.0 (254.0–262.0) | 5.16 (5.08–5.24) | 5.00 (4.92–5.08) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50 000 | 537.5 (535.0–540.0) | 10.75 (10.70–10.80) | 10.59 (10.54–10.64) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20 000 | 113.5 (111.0–116.0) | 5.67 (5.55–5.80) | 5.51 (5.39–5.64) |

**context establishment (§34.4): what the creator pays per child, its loop timed while the children
run on the other workers, through `manytalk run` (4 workers)**

| establishment | iterations | ms | µs per establishment |
|---|---:|---:|---:|
| a future with no capture, `[ 7 ] future` | 20 000 | 46.5 (46.0–47.0) | 2.33 (2.30–2.35) |
| the primitive alone, `privateSpawnUnder: #() transferTo: nil on: nil controlled: false` (`childCreate`) | 20 000 | 39.0 | 1.95 |
| an empty plan, `[ 7 ] futureUnder: #()` | 20 000 | 74.0 | 3.70 |
| 1 snapshot entry, `[ a1 ] futureUnder: #(a1)` | 20 000 | 83.5 (83.0–84.0) | 4.18 (4.15–4.20) |
| 8 snapshot entries, `[ a1 + … + a8 ] futureUnder: #(a1 … a8)` | 20 000 | 123.5 (123.0–124.0) | 6.18 (6.15–6.20) |
| 8 captured immutable bindings, `[ x1 + … + x8 ] future` | 20 000 | 90.0 | 4.50 |
| `asSafeCallable` construction, `[ :x \| x + i ] asSafeCallable` (one captured binding) | 20 000 | 35.0 | 1.75 |
| a turn's start: `ref send: #yourself` and the actor's turn, pipelined, the last request awaited (per message) | 20 000 | 66.5 (66.0–67.0) | 3.33 (3.30–3.35) |
| the forks of one scope, `scope fork: [ i ]`, joined (per fork) | 10 000 | 51.5 (51.0–52.0) | 5.15 (5.10–5.20) |
| the same `under: (BorrowRequest readOnly: …)`, one read-only grant per fork, established and returned (per fork) | 10 000 | 614.0 (612.0–616.0) | 61.40 (61.20–61.60) |
| `TransferResult build: [ Array with: i ]`: a region, its allocation domain, a unit | 20 000 | 417.0 (415.0–419.0) | 20.85 (20.75–20.95) |
| the plan alone, no child: `#(a1) asCapturePlan asIndependentPlan` (what `futureUnder: #(a1)` builds) | 20 000 | 543.0 (542.0–544.0) | 27.15 (27.10–27.20) |
| the plan alone, eight names: `#(a1 … a8) asCapturePlan asIndependentPlan` | 20 000 | 5 434.0 (5 430.0–5 438.0) | 271.70 (271.50–271.90) |
| a read-only borrow's plan alone, `TaskScope plan: (BorrowRequest readOnly: …) for: #fork` (what `fork:under:` builds) | 10 000 | 450.0 (448.0–452.0) | 45.00 (44.80–45.20) |

**result and failure publication (§34.4): a child's result or failure observed, round trips through
`manytalk run` (one worker)**

| publication (20000 round trips) | ms | µs per round trip | added over the plain future's, µs |
|---|---:|---:|---:|
| a SmallInteger result through `value`, `([ i ] future) value` | 70.0 | 3.50 | 0.00 |
| the same through `awaitOutcome` (an Outcome as data) | 71.0 | 3.55 | 0.05 |
| a value result validated for repeated sharing, `([ i -> 2 ] future) value` | 107.0 | 5.35 | 1.85 |
| a transfer result and its claim (`TransferResult build:`, escrow, `claim`) | 558.5 (558.0–559.0) | 27.92 (27.90–27.95) | 24.42 (24.40–24.45) |
| a failed future's typed reconstruction, `Error signal:` handled around `value` | 319.5 (319.0–320.0) | 15.97 (15.95–16.00) | 12.47 (12.45–12.50) |
| the same failure as data, `awaitOutcome` | 268.0 | 13.40 | 9.90 |
| `ConformancePayloadFailure` with a bounded sequence of 64 elements, typed | 432.0 (431.0–433.0) | 21.60 (21.55–21.65) | 18.10 (18.05–18.15) |

#### `family_costs`

`family_costs --runs 5 --only scaling,members,layers,reads,recovery,parks --workers 1,15 --warm`:

**closed-child bookkeeping (Q.1): `atomicNested:` layers inside an attempt, through `manytalk run`
(reference executor)**

| operation inside an attempt | ms | ns per operation | added over the block, ns |
|---|---:|---:|---:|
| an empty `atomicNested:` (entry, checkpoint, label, reservation, merge) | 318.5 (317.0–320.0) | 1 592.5 (1 585.0–1 600.0) | 1 400.0 (1 390.0–1 410.0) |
| a flattened `atomic:` inside the attempt | 221.0 (220.0–222.0) | 1 105.0 (1 100.0–1 110.0) | 912.5 (905.0–920.0) |
| the block alone (`[ k ] value`) | 38.5 (38.0–39.0) | 192.5 (190.0–195.0) | 0.0 |

_Every row: attempts × operations: 2 000 × 100._

| per entry (200 attempts × 100 layers or blocks × 100 slots) | writes, ms | reads, ms | ns per entry |
|---|---:|---:|---:|
| a layer's write, undo-logged (the filter cleared at its entry), its merge included | 1 098.5 (1 097.0–1 100.0) | 932.5 (932.0–933.0) | 83.00 (82.00–84.00) |
| the attempt's write without a layer (logged once per attempt, the filter's hit after) | 958.5 (951.0–966.0) | 840.5 (836.0–845.0) | 59.00 (57.50–60.50) |
| a discarded layer's write and its replay | 1 676.0 (1 675.0–1 677.0) | 1 511.0 | 82.50 (82.00–83.00) |

**closed-child bookkeeping (Q.1): a member's overhead for an empty body against M4's invocation,
through `manytalk run`**

| executor | operation (K = 200000, empty body) | elapsed, ms | µs per invocation, (elapsed − inline) / K | added over M4's, µs |
|---|---|---:|---:|---:|
| one parallel worker | M4: `parallelCollect:` outside a transaction | 184.0 | 0.76 | 0.00 |
| one parallel worker | members inside `Transaction atomic:`, window 0 | 302.0 | 1.34 | 0.59 |
| one parallel worker | members inside `Transaction atomic:`, window 16 | 305.5 (305.0–306.0) | 1.36 | 0.61 |
| the reference executor | M4: `parallelCollect:` outside a transaction | 302.0 | 1.34 | 0.00 |
| the reference executor | members inside `Transaction atomic:`, window 0 | 680.0 | 3.23 | 1.89 |
| the reference executor | members inside `Transaction atomic:`, window 16 | 577.0 (575.0–579.0) | 2.72 (2.71–2.73) | 1.38 (1.36–1.39) |

_Every row: inline loop, ms: 33.0._

**the read path inside a member (Q.1, ADR-020 C.3): reads of one `SharedStorage` cell by where they
are answered, through `manytalk run` (one parallel worker, window 0)**

| read (2000000 reads; median over 8 paddings × 3 runs) | ms | ns per read | added over the ordinary read, ns |
|---|---:|---:|---:|
| an ordinary read (no transaction) | 602.5 (602.0–603.0) | 301.25 (301.00–301.50) | 0.00 |
| an outer attempt's read (its read set; ADR-019 D.3) | 629.0 (628.0–630.0) | 314.50 (314.00–315.00) | 13.25 (12.50–14.00) |
| a member's read answered by its own redo | 586.0 (584.0–588.0) | 293.00 (292.00–294.00) | -8.25 (-9.50–-7.00) |
| a head's read answered by D (its predecessor's write, under the delta lock) | 609.0 (608.0–610.0) | 304.50 (304.00–305.00) | 3.25 (2.50–4.00) |
| a member's read answered by the frozen view P (the parent's write) | 616.0 (615.0–617.0) | 308.00 (307.50–308.50) | 6.75 (6.00–7.50) |
| a member's base read (own redo, D, P missed; the read set's filter after the first) | 667.5 (666.0–669.0) | 333.75 (333.00–334.50) | 32.50 (31.50–33.50) |

**the authority witness (Q.1, ADR-020 J.3; D35 question 10): candidates parked at a preceding
position's grant, through `manytalk run`**

| workers | predecessor's slot, window 0, ms | predecessor's slot, window 16, ms | successor's slot, window 0, ms | successor's slot, window 16, ms | the parks, µs per member | predecessor's slot, window 0, µs per member | successor's slot, window 0, µs per member |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 172.5 (172.0–173.0) | 185.0 (184.0–186.0) | 184.0 | 179.0 (178.0–180.0) | 1.75 (1.50–2.00) | 17.25 (17.20–17.30) | 18.40 |
| 15 | 269.5 (268.0–271.0) | 225.0 (223.0–227.0) | 280.0 (279.0–281.0) | 164.0 (161.0–167.0) | 7.15 (6.90–7.40) | 26.95 (26.80–27.10) | 28.00 (27.90–28.10) |

_Every row: members: 10 000._

**conflict recovery (Q.1, ADR-020 E): re-executions in-process on the booted kernel image (one
parallel worker), a doom through `manytalk run`**

| redo entries per execution | window | elapsed, ms (20000 members of about 10 µs) | member executions | re-executions | µs per re-execution beyond window 0 |
|---:|---:|---:|---:|---:|---:|
| 0 | 0 | 328.6 (324.2–333.0) | 20 000 | 0 | - |
| 0 | 16 | 321.9 (321.2–322.5) | 20 000 | 0 | - |
| 16 | 0 | 494.9 (494.8–494.9) | 20 000 | 0 | - |
| 16 | 16 | 495.4 (495.0–495.7) | 20 000 | 0 | - |
| 256 | 0 | 2 813.6 (2 811.8–2 815.4) | 20 000 | 0 | - |
| 256 | 16 | 5 621.0 (5 606.3–5 635.7) | 39 999 | 19 999 | 140.38 (139.55–141.20) |

| members' redo entries | the write, ms after the start | members established at the write | elapsed without a doom, ms | elapsed with the doom, ms | the doom's cost beyond the work it discards, ms |
|---:|---:|---:|---:|---:|---:|
| 0 | 80 (79–80) | 5 120 (5 104–5 136) | 303.0 (301.0–305.0) | 386.5 (386.0–387.0) | 4.0 (1.0–7.0) |
| 0 | 156 (155–157) | 10 216 (10 192–10 240) | 305.0 | 459.5 (459.0–460.0) | -1.5 (-2.0–-1.0) |
| 0 | 232 (230–233) | 15 272 (15 248–15 296) | 302.5 (301.0–304.0) | 536.0 (530.0–542.0) | 2.0 (-1.0–5.0) |
| 64 | 233 (230–236) | 5 002 (5 002–5 003) | 916.5 (913.0–920.0) | 1 153.0 (1 150.0–1 156.0) | 3.5 (0.0–7.0) |
| 64 | 462 (456–469) | 10 049 (9 896–10 202) | 921.5 (912.0–931.0) | 1 379.0 (1 369.0–1 389.0) | -5.0 (-11.0–1.0) |
| 64 | 693 (684–702) | 15 072 (14 908–15 237) | 916.0 (915.0–917.0) | 1 614.5 (1 608.0–1 621.0) | 5.5 (2.0–9.0) |

_Every row: retries: 1._

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | inline loop, ms | elapsed, ms | speed-up over the inline loop | µs per invocation, (elapsed − inline) / K |
|---:|---:|---|---:|---:|---:|---:|
| 1 µs | 1 | outside a transaction (M4) | 337.5 (336.0–339.0) | 534.0 | 0.63× | 0.98 (0.97–0.99) |
| 1 µs | 1 | inside, window 0 | 327.5 (325.0–330.0) | 687.5 (684.0–691.0) | 0.47× (0.47–0.48) | 1.80 (1.77–1.83) |
| 1 µs | 1 | inside, window 16 | 331.0 (330.0–332.0) | 693.5 (693.0–694.0) | 0.48× | 1.81 (1.80–1.82) |
| 1 µs | 15 | outside a transaction (M4) | 332.0 (331.0–333.0) | 68.5 (68.0–69.0) | 4.85× (4.80–4.90) | - |
| 1 µs | 15 | inside, window 0 | 336.0 (334.0–338.0) | 695.5 (695.0–696.0) | 0.48× (0.48–0.49) | - |
| 1 µs | 15 | inside, window 16 | 335.0 (333.0–337.0) | 498.0 (489.0–507.0) | 0.67× (0.66–0.68) | - |
| 10 µs | 1 | outside a transaction (M4) | 1 276.5 (1 274.0–1 279.0) | 1 404.5 (1 398.0–1 411.0) | 0.91× | 1.28 (1.24–1.32) |
| 10 µs | 1 | inside, window 0 | 1 263.5 (1 258.0–1 269.0) | 1 457.5 (1 456.0–1 459.0) | 0.86× (0.86–0.87) | 1.94 (1.87–2.01) |
| 10 µs | 1 | inside, window 16 | 1 258.5 (1 257.0–1 260.0) | 1 467.5 (1 458.0–1 477.0) | 0.85× (0.85–0.86) | 2.09 (2.01–2.17) |
| 10 µs | 15 | outside a transaction (M4) | 1 281.0 (1 273.0–1 289.0) | 122.5 (122.0–123.0) | 10.46× (10.35–10.57) | - |
| 10 µs | 15 | inside, window 0 | 1 267.0 (1 266.0–1 268.0) | 1 475.5 (1 467.0–1 484.0) | 0.85× (0.85–0.86) | - |
| 10 µs | 15 | inside, window 16 | 1 278.0 (1 268.0–1 288.0) | 307.5 (300.0–315.0) | 4.16× (4.09–4.23) | - |
| 100 µs | 1 | outside a transaction (M4) | 1 256.0 (1 254.0–1 258.0) | 1 277.0 (1 276.0–1 278.0) | 0.98× | 2.10 (2.00–2.20) |
| 100 µs | 1 | inside, window 0 | 1 248.5 (1 244.0–1 253.0) | 1 288.0 (1 279.0–1 297.0) | 0.97× (0.96–0.98) | 3.95 (2.60–5.30) |
| 100 µs | 1 | inside, window 16 | 1 242.5 (1 233.0–1 252.0) | 1 316.0 (1 312.0–1 320.0) | 0.94× (0.94–0.95) | 7.35 (6.80–7.90) |
| 100 µs | 15 | outside a transaction (M4) | 1 264.0 (1 255.0–1 273.0) | 99.5 (98.0–101.0) | 12.71× (12.60–12.81) | - |
| 100 µs | 15 | inside, window 0 | 1 256.5 (1 250.0–1 263.0) | 1 368.5 (1 341.0–1 396.0) | 0.92× (0.90–0.93) | - |
| 100 µs | 15 | inside, window 16 | 1 249.0 (1 239.0–1 259.0) | 125.0 (122.0–128.0) | 10.00× (9.68–10.32) | - |

| check | inline loop, ms | first operation, ms | operations 2 and 3, ms | cold: the first operation's speed-up | warm: speed-up of operations 2 and 3 | cold: the row above |
|---|---:|---:|---:|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction | 1 289.5 (1 280.0–1 299.0) | 122.5 (122.0–123.0) | 116.0 (115.5–116.5) | 10.53× (10.49–10.56) | 11.12× (10.99–11.25) | 10.46× (10.35–10.57) |
| Q.2's 100 µs bodies inside one transaction | 1 258.5 (1 252.0–1 265.0) | 126.0 (125.0–127.0) | 125.5 (124.5–126.5) | 9.99× (9.86–10.12) | 10.03× (9.90–10.16) | 10.00× (9.68–10.32) |
| G.5's 10 µs bodies inside one transaction | 1 270.5 (1 268.0–1 273.0) | 276.0 (275.0–277.0) | 286.5 (284.5–288.5) | 4.61× (4.58–4.63) | 4.44× (4.41–4.46) | 4.16× (4.09–4.23) |

_Every row: workers: 15._

#### `tx_costs`

`tx_costs --runs 5 --only rollback,detection,failures,retry,plain,g5`:

**rollback coverage of owner-only storage (C.2–C.4), through `manytalk run`**

| measurement | attempts × operations | outside, ms | inside, ms | outside, ns per operation | added inside, ns per operation |
|---|---:|---:|---:|---:|---:|
| an empty transaction: entry checkpoint, mode switches, read-only commit (per attempt) | 400 000 × 1 | 71.0 | 661.0 (659.0–663.0) | 177.50 | 1 475.00 (1 470.00–1 480.00) |
| owned write, first in the attempt (undo-logged; 1 000 slots of an older Array) | 3 000 × 1 000 | 1 395.0 (1 391.0–1 399.0) | 1 473.0 (1 466.0–1 480.0) | 465.00 (463.67–466.33) | 24.52 (23.52–25.53) |
| owned write, repeated (the undo filter's hit; one slot 1 000 times) | 3 000 × 1 000 | 1 406.0 (1 402.0–1 410.0) | 1 422.5 (1 420.0–1 425.0) | 468.66 (467.33–470.00) | 4.03 (3.52–4.53) |
| owned read (no instrumentation) | 3 000 × 1 000 | 1 239.5 (1 239.0–1 240.0) | 1 258.5 (1 244.0–1 273.0) | 413.16 (413.00–413.33) | 4.86 (0.20–9.52) |

_Every row: build: this build._

**conflict detection on shared storage (D.2–D.5) at the image level, through `manytalk run`**

| measurement | outside, ms | inside, ms | outside, ns per operation | added inside, ns per operation |
|---|---:|---:|---:|---:|
| `SharedStorage` read (`sharedAt`): with its read-set entry against the ordinary read | 573.5 (570.0–577.0) | 637.0 (634.0–640.0) | 286.75 (285.00–288.50) | 30.27 (30.02–30.53) |
| `SharedStorage` write (`sharedAtPut`): buffered, its share of the commit (1 000 locations), against the ordinary write | 981.5 (978.0–985.0) | 1 103.0 (1 100.0–1 106.0) | 490.75 (489.00–492.50) | 59.28 (56.03–62.52) |
| `var` class variable read (`pushGlobal` in a class method) | 826.5 (818.0–835.0) | 862.0 (861.0–863.0) | 413.25 (409.00–417.50) | 16.27 (12.52–20.03) |
| `var` class variable write (`storeGlobal`; one location rewritten, one committed) | 918.0 (915.0–921.0) | 898.5 (898.0–899.0) | 459.00 (457.50–460.50) | -11.23 (-12.48–-9.97) |
| class-side `var` slot read (a stripe) | 859.5 (858.0–861.0) | 880.5 (876.0–885.0) | 429.75 (429.00–430.50) | 9.03 (7.53–10.52) |
| class-side `var` slot write (a stripe; one location rewritten, one committed) | 1 117.0 (1 116.0–1 118.0) | 1 122.5 (1 114.0–1 131.0) | 558.50 (558.00–559.00) | 1.27 (-2.47–5.02) |

_Every row: attempts × operations: 2 000 × 1 000; build: this build._

**failure publication (L.3–L.7): an exception crossing the abort boundary, through `manytalk run`**

| failure | outside, µs per failure | inside, µs per failure | added: encoding, rollback, reconstruction, µs |
|---|---:|---:|---:|
| `Error signal: 'boundary'` (typed: `messageText`) | 2.50 | 32.02 (31.95–32.10) | 28.05 (27.98–28.12) |
| `ConformancePayloadFailure`: a value and a bounded sequence of 0 elements (typed) | 4.50 | 37.50 (37.45–37.55) | 31.52 (31.47–31.58) |
| `ConformancePayloadFailure`: a value and a bounded sequence of 64 elements (typed) | 4.50 | 39.25 (39.20–39.30) | 33.27 (33.23–33.32) |
| `ConformancePayloadFailure`: a value and a bounded sequence of 1 024 elements (typed) | 4.45 | 57.23 (57.20–57.25) | 51.30 (51.28–51.32) |

_Every row: failures: 20 000; build: this build._

**conflict recovery (B.6): an internal retry, in-process on the booted kernel image, µs**

| attempt's logs | rollback (`retry_attempt`: frames, undo replay, logs, chunks), µs | re-entry (retry point, backoff, entry), µs |
|---:|---:|---:|
| 1 undo entry | 0.20 | 1.05 (1.00–1.10) |
| 101 undo entries | 0.60 | 1.05 (1.00–1.10) |
| 1 001 undo entries | 3.75 (3.60–3.90) | 1.05 (1.00–1.10) |
| 10 001 undo entries | 92.95 (89.70–96.20) | 1.60 (1.50–1.70) |
| 1 undo entry, 8 KiB allocated | 0.15 (0.10–0.20) | 1.00 |
| 1 undo entry, 128 KiB allocated | 0.10 | 1.00 |
| 1 undo entry, 1 MiB allocated | 0.20 (0.10–0.30) | 1.20 (1.10–1.30) |
| 1 undo entry, 1 000 cells read and written | 0.30 | 1.05 (1.00–1.10) |

_Every row: backoff yields: 64._

**the `Plain` path (C.1): the dispatch-bound loop, ms per million iterations**

| build | median, ms |
|---|---:|
| this build (`target\release\manytalk.exe`) | 4 262 (4 261–4 262) |

**G.5's bodies (ADR-018 G.5's program outside a transaction, 10 µs bodies) on every build, through
`manytalk run`**

| workers | inline, ms | elapsed, ms | speed-up | µs per invocation, (elapsed − inline) / K on one worker |
|---:|---:|---:|---:|---:|
| 1 | 1 273.0 (1 272.0–1 274.0) | 1 385.5 (1 385.0–1 386.0) | 0.92× | 1.12 (1.12–1.13) |
| 15 | 1 276.5 (1 267.0–1 286.0) | 119.5 (119.0–120.0) | 10.69× (10.56–10.81) | - |

_Every row: build: this build._

#### `tm_costs`

`tm_costs --runs 5`:

**ordinary accesses (D.2), single-threaded, 1 024 L1-resident locations**

| access | read, ns | write, ns |
|---|---:|---:|
| the loop alone (index generation) | 1.12 (1.11–1.12) | 1.12 (1.11–1.12) |
| heap accessor, relaxed (`slot`, `set_slot`): an owned slot's access | 5.20 | 5.21 (5.16–5.26) |
| heap accessor, SeqCst (`slot_seqcst`, `set_slot_seqcst`): round 1's region-0 access | 5.20 (5.18–5.21) | 6.20 (6.18–6.21) |
| `var` binding (inline `OREC`) (`plain_read`, `plain_write`) | 8.55 (8.44–8.66) | 18.07 (17.71–18.42) |
| `SharedStorage` cell (inline orec) (`plain_read`, `plain_write`) | 24.94 (24.93–24.95) | 36.65 (36.29–37.01) |
| region-0 slot (stripe, 2^18) (`plain_read`, `plain_write`) | 8.67 (8.65–8.69) | 18.03 (17.73–18.33) |

**transactional accesses (D.3–D.5), single-threaded, ns**

| cost | cell | binding | stripe |
|---|---:|---:|---:|
| an attempt's begin and read-only commit | 5.00 (5.00–5.01) | 5.38 (5.00–5.75) | 5.36 (5.00–5.71) |
| read with its read-set entry (8 per attempt) | 30.64 (30.50–30.78) | 17.51 (17.05–17.96) | 16.05 (15.97–16.13) |
| read with its read-set entry (64 per attempt) | 29.98 (29.94–30.02) | 16.90 (16.85–16.95) | 15.41 (15.38–15.43) |
| re-read of a recorded location (the dedup filter) | 29.73 (29.72–29.75) | 13.15 (13.12–13.18) | 13.75 (13.57–13.92) |
| redo write (8 per attempt) | 19.73 (19.69–19.78) | 10.51 (10.42–10.60) | 10.99 |
| redo write (64 per attempt: the index beyond 8) | 21.56 (21.54–21.59) | 15.72 (15.67–15.78) | 15.88 (15.86–15.89) |
| rewrite of a buffered location | 17.17 (17.15–17.20) | 7.80 (7.74–7.86) | 8.45 (8.37–8.52) |
| commit of 1 written location (lock, tick, validate, write back, release) | 31.59 (29.67–33.50) | 26.21 (26.20–26.23) | 27.60 (27.40–27.81) |
| commit, per further written location (4 to 16) | 29.18 (28.48–29.88) | 21.80 (21.55–22.06) | 20.89 (20.76–21.01) |
| commit of 1 written location without the tick (`NoTick`, D.8) | 26.83 (25.67–27.98) | 20.66 (20.64–20.68) | 20.44 (19.62–21.26) |
| commit, per read location validated (0 to 64) | 4.92 (4.80–5.04) | 4.82 (4.64–5.00) | 1.96 (1.94–1.98) |
| read-version extension at a read set of 1 | 13.43 (12.92–13.95) | 11.55 (9.82–13.29) | 5.84 (5.43–6.25) |
| read-version extension at a read set of 8 | 46.67 (44.38–48.97) | 44.95 (41.98–47.93) | 16.91 (16.88–16.94) |
| read-version extension at a read set of 64 | 317.64 (295.50–339.78) | 335.19 (309.50–360.87) | 115.31 (112.11–118.50) |

**reads at 1, 4 and 16 threads (D.1's budget on the real layout), ns per op per thread**

| locations | 1 thread | 4 threads | 16 threads | 16 readers of one location |
|---:|---:|---:|---:|---:|
| 1 000 bindings' `VALUE`, one SeqCst load (round 1's read) | 5.99 (5.97–6.02) | 6.06 (6.01–6.11) | 8.04 (7.97–8.11) | 7.66 (7.50–7.82) |
| 1 000 `var` bindings (inline `OREC`) | 10.16 | 10.37 (10.34–10.39) | 12.25 (11.88–12.61) | 13.29 (11.90–14.69) |
| 125 region-0 objects × 8 slots (stripes: class-side state) | 10.49 | 10.46 (10.39–10.52) | 12.63 (12.42–12.84) | 12.31 (12.16–12.46) |
| 1 000 `SharedStorage` cells | 27.32 (27.24–27.41) | 28.43 (28.33–28.54) | 31.79 (31.73–31.84) | 31.97 (31.91–32.02) |

**false-sharing probe on the real layout (WS-T2.0's (6e)), ns per write per thread**

| layout (2^18 stripes) | 1 | 2 | 4 | 8 | 15 |
|---|---:|---:|---:|---:|---:|
| `var` bindings allocated consecutively (the image builder's layout; 40 bytes each) | 17.1 (17.1–17.2) | 56.5 (56.5–56.6) | 57.0 (55.7–58.2) | 96.0 (95.5–96.6) | 117.0 (116.6–117.4) |
| `var` bindings each on lines of their own | 17.1 (17.0–17.1) | 16.9 (16.9–17.0) | 17.1 | 17.5 (17.3–17.6) | 19.8 |
| one class's neighbouring class-side `var` slots (values and stripes neighbours) | 17.5 (17.4–17.7) | 66.8 (66.2–67.3) | 57.5 (57.4–57.6) | 138.7 (137.8–139.5) | 391.1 (342.8–439.4) |
| one slot of separate objects (private value lines, stripes apart) | 17.5 (17.4–17.6) | 17.4 | 17.6 (17.5–17.6) | 17.8 (17.7–17.8) | 20.4 (20.1–20.6) |

**false-sharing probe over the kernel image's fixtures (booted in-process), ns per write per
thread**

| locations | 1 writer | 3 writers, one location each |
|---|---:|---:|
| `TransactionRegionZeroBindings`'s `var` X, Y, Start | 17.4 (17.2–17.5) | 74.5 (74.5–74.6) |
| `TransactionRegionZeroClassSide`'s class-side `var` x, y, start | 17.6 (17.6–17.7) | 47.6 (47.2–48.0) |

#### `commit_clock`

`commit_clock --runs 5`:

**cells (inline orecs) — ages in blocks (the TM alone)**

| workload | workers | tick Mcommits/s | no-tick Mcommits/s | no-tick / tick | aborts per commit (tick / no-tick) | extensions per commit (tick / no-tick) | aborts + extensions per commit (tick / no-tick, change) |
|---|---:|---:|---:|---:|---:|---:|---:|
| disjoint | 1 | 1.90 | 1.87 (1.86–1.87) | 0.98 | 0.000 / 0.000 | 0.000 / 0.141 | 0.000 / 0.141 (from 0) |
| disjoint | 4 | 7.06 (7.05–7.07) | 7.21 (7.16–7.26) | 1.02 (1.02–1.03) | 0.000 / 0.000 | 0.000 / 0.080 | 0.000 / 0.080 (from 0) |
| disjoint | 8 | 12.95 (12.12–13.77) | 13.15 (13.04–13.27) | 1.02 (0.96–1.08) | 0.000 / 0.000 | 0.000 / 0.062 (0.000–0.000 / 0.062–0.063) | 0.000 / 0.062 (0.000–0.000 / 0.062–0.063) |
| disjoint | 15 | 15.10 (14.71–15.48) | 21.55 (21.50–21.59) | 1.43 (1.39–1.47) | 0.000 / 0.000 | 0.000 / 0.051 (0.000–0.000 / 0.050–0.051) | 0.000 / 0.051 (0.000–0.000 / 0.050–0.051) |
| 1M | 1 | 1.76 (1.73–1.79) | 1.73 (1.68–1.79) | 0.98 (0.94–1.03) | 0.000 / 0.000 | 0.000 / 0.004 | 0.000 / 0.004 (from 0) |
| 1M | 4 | 6.74 (6.72–6.76) | 6.82 (6.76–6.89) | 1.02 (1.01–1.02) | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1M | 8 | 12.30 (12.01–12.60) | 13.05 (13.03–13.07) | 1.06 (1.03–1.09) | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1M | 15 | 8.27 (8.18–8.35) | 11.00 (10.85–11.16) | 1.33 (1.33–1.34) | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1 024 | 1 | 1.90 (1.89–1.90) | 1.85 (1.83–1.86) | 0.97 (0.96–0.98) | 0.000 / 0.000 | 0.000 / 0.141 | 0.000 / 0.141 (from 0) |
| 1 024 | 4 | 6.06 (6.06–6.07) | 6.11 (6.09–6.12) | 1.00 (1.00–1.01) | 0.051 / 0.051 (0.051–0.052 / 0.051–0.051) | 0.026 / 0.180 | 0.077 / 0.231 (0.077–0.078 / 0.230–0.231) |
| 1 024 | 8 | 10.29 (10.22–10.36) | 10.39 (10.30–10.47) | 1.01 | 0.117 / 0.116 (0.116–0.117 / 0.115–0.116) | 0.063 / 0.229 (0.063–0.063 / 0.228–0.230) | 0.180 / 0.345 (0.180–0.180 / 0.343–0.346) |
| 1 024 | 15 | 6.41 (6.31–6.51) | 7.14 (7.04–7.25) | 1.12 (1.11–1.12) | 0.207 / 0.205 (0.207–0.207 / 0.204–0.206) | 0.131 / 0.306 (0.131–0.131 / 0.305–0.307) | 0.338 / 0.511 (0.338–0.338 / 0.509–0.513) |
| 64 | 1 | 1.85 (1.85–1.86) | 1.75 (1.73–1.76) | 0.94 (0.93–0.95) | 0.000 / 0.000 | 0.000 / 0.536 | 0.000 / 0.536 (from 0) |
| 64 | 4 | 2.98 | 2.98 (2.96–2.99) | 1.00 (0.99–1.01) | 0.841 / 0.851 (0.833–0.848 / 0.850–0.853) | 0.237 / 1.050 (0.237–0.238 / 1.049–1.050) | 1.078 / 1.901 (1.071–1.084 / 1.899–1.903) |
| 64 | 8 | 3.17 (3.15–3.20) | 3.16 (3.08–3.24) | 0.99 (0.96–1.03) | 1.800 / 1.801 (1.798–1.801 / 1.773–1.830) | 0.587 / 1.513 (0.586–0.587 / 1.497–1.529) | 2.386 / 3.314 (2.384–2.389 / 3.269–3.360) |
| 64 | 15 | 1.10 (1.07–1.12) | 1.18 | 1.08 (1.05–1.10) | 3.140 / 3.119 (3.116–3.164 / 3.097–3.140) | 0.854 / 1.987 (0.852–0.856 / 1.978–1.996) | 3.994 / 5.106 (3.968–4.020 / 5.075–5.136) |

| workload | workers | clock | read invalidated | validation failed | older holder | wasted reads | wasted writes |
|---:|---:|---|---:|---:|---:|---:|---:|
| 1M | 4 | tick | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| 1M | 4 | no-tick | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| 1M | 8 | tick | 0.000 | 0.000 | 0.000 | 0.001 | 0.000 |
| 1M | 8 | no-tick | 0.000 | 0.000 | 0.000 | 0.001 | 0.000 |
| 1M | 15 | tick | 0.000 | 0.000 | 0.000 | 0.002 | 0.001 |
| 1M | 15 | no-tick | 0.000 | 0.000 | 0.000 | 0.002 | 0.001 |
| 1 024 | 4 | tick | 0.001 | 0.044 (0.044–0.045) | 0.007 | 0.411 (0.409–0.414) | 0.205 (0.203–0.206) |
| 1 024 | 4 | no-tick | 0.002 | 0.043 | 0.006 | 0.402 (0.401–0.403) | 0.196 (0.195–0.196) |
| 1 024 | 8 | tick | 0.003 | 0.098 | 0.015 (0.015–0.016) | 0.925 (0.922–0.927) | 0.454 (0.452–0.455) |
| 1 024 | 8 | no-tick | 0.006 | 0.095 (0.094–0.095) | 0.015 | 0.909 (0.903–0.915) | 0.437 (0.434–0.440) |
| 1 024 | 15 | tick | 0.015 | 0.154 | 0.038 | 1.615 (1.613–1.618) | 0.768 (0.767–0.770) |
| 1 024 | 15 | no-tick | 0.023 | 0.147 (0.146–0.148) | 0.035 | 1.574 (1.565–1.582) | 0.727 (0.723–0.731) |
| 64 | 4 | tick | 0.062 (0.061–0.063) | 0.611 (0.605–0.616) | 0.168 (0.166–0.170) | 6.571 (6.511–6.631) | 3.114 (3.082–3.145) |
| 64 | 4 | no-tick | 0.091 | 0.595 (0.594–0.596) | 0.165 | 6.566 (6.556–6.577) | 3.042 (3.038–3.047) |
| 64 | 8 | tick | 0.326 (0.325–0.326) | 1.010 (1.010–1.011) | 0.463 (0.462–0.464) | 13.480 (13.467–13.493) | 5.896 (5.890–5.902) |
| 64 | 8 | no-tick | 0.425 (0.423–0.427) | 0.951 (0.935–0.966) | 0.426 (0.414–0.438) | 13.135 (12.911–13.359) | 5.508 (5.400–5.615) |
| 64 | 15 | tick | 0.948 (0.944–0.951) | 1.313 (1.302–1.324) | 0.880 (0.871–0.889) | 22.157 (21.975–22.340) | 8.771 (8.690–8.853) |
| 64 | 15 | no-tick | 1.272 (1.260–1.283) | 1.132 (1.127–1.137) | 0.716 (0.710–0.721) | 20.709 (20.577–20.841) | 7.389 (7.347–7.430) |

**cells (inline orecs) — one shared id per attempt (as atomicRun draws them)**

| workload | workers | tick Mcommits/s | no-tick Mcommits/s | no-tick / tick | aborts per commit (tick / no-tick) | extensions per commit (tick / no-tick) | aborts + extensions per commit (tick / no-tick, change) |
|---|---:|---:|---:|---:|---:|---:|---:|
| disjoint | 1 | 1.89 | 1.85 (1.85–1.86) | 0.98 | 0.000 / 0.000 | 0.000 / 0.141 | 0.000 / 0.141 (from 0) |
| disjoint | 4 | 7.08 (7.03–7.14) | 7.21 (7.20–7.22) | 1.02 (1.01–1.02) | 0.000 / 0.000 | 0.000 / 0.080 | 0.000 / 0.080 (from 0) |
| disjoint | 8 | 13.67 (13.53–13.81) | 13.81 (13.67–13.95) | 1.01 (0.99–1.03) | 0.000 / 0.000 | 0.000 / 0.061 | 0.000 / 0.061 (from 0) |
| disjoint | 15 | 13.41 (13.12–13.71) | 18.96 (18.89–19.03) | 1.42 (1.38–1.45) | 0.000 / 0.000 | 0.000 / 0.047 | 0.000 / 0.047 (from 0) |
| 1M | 1 | 1.70 | 1.75 (1.74–1.77) | 1.03 (1.02–1.04) | 0.000 / 0.000 | 0.000 / 0.004 | 0.000 / 0.004 (from 0) |
| 1M | 4 | 6.70 (6.68–6.72) | 6.77 (6.73–6.81) | 1.01 (1.00–1.02) | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1M | 8 | 12.41 (12.20–12.63) | 12.59 (12.31–12.86) | 1.01 (0.97–1.05) | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1M | 15 | 8.97 (8.95–9.00) | 9.59 (8.98–10.19) | 1.07 (1.00–1.14) | 0.000 / 0.000 | 0.000 / 0.005 | 0.000 / 0.005 |
| 1 024 | 1 | 1.88 (1.87–1.88) | 1.85 (1.85–1.86) | 0.99 | 0.000 / 0.000 | 0.000 / 0.141 | 0.000 / 0.141 (from 0) |
| 1 024 | 4 | 5.98 (5.96–6.00) | 6.12 | 1.02 (1.02–1.03) | 0.051 / 0.051 (0.051–0.052 / 0.051–0.051) | 0.026 / 0.179 (0.025–0.026 / 0.179–0.179) | 0.076 / 0.230 (0.076–0.077 / 0.230–0.230) |
| 1 024 | 8 | 10.45 (10.40–10.50) | 9.84 (9.38–10.30) | 0.94 (0.89–0.99) | 0.117 / 0.114 (0.116–0.117 / 0.112–0.116) | 0.063 / 0.227 (0.063–0.063 / 0.225–0.228) | 0.179 / 0.340 (0.179–0.180 / 0.337–0.343) |
| 1 024 | 15 | 6.31 (6.09–6.54) | 6.95 (6.75–7.14) | 1.10 (1.09–1.11) | 0.202 / 0.195 (0.201–0.203 / 0.194–0.196) | 0.130 / 0.292 (0.129–0.130 / 0.291–0.293) | 0.333 / 0.487 (0.331–0.334 / 0.485–0.489) |
| 64 | 1 | 1.87 (1.86–1.88) | 1.78 (1.77–1.79) | 0.95 (0.94–0.96) | 0.000 / 0.000 | 0.000 / 0.536 | 0.000 / 0.536 (from 0) |
| 64 | 4 | 2.94 (2.90–2.97) | 2.95 (2.94–2.96) | 1.00 (1.00–1.01) | 0.847 / 0.851 (0.847–0.848 / 0.851–0.851) | 0.227 / 1.046 (0.226–0.228 / 1.045–1.046) | 1.075 / 1.895 (1.073–1.076 / 1.895–1.896) |
| 64 | 8 | 3.19 (3.18–3.20) | 3.12 (3.10–3.13) | 0.97 (0.97–0.98) | 1.791 / 1.783 (1.788–1.794 / 1.743–1.823) | 0.576 / 1.484 (0.575–0.577 / 1.461–1.506) | 2.367 / 3.267 (2.363–2.371 / 3.204–3.329) |
| 64 | 15 | 1.06 (1.04–1.09) | 1.19 (1.18–1.21) | 1.12 (1.09–1.16) | 3.026 / 2.990 (3.025–3.026 / 2.939–3.041) | 0.839 / 1.945 (0.839–0.839 / 1.927–1.963) | 3.865 / 4.934 (3.864–3.865 / 4.866–5.003) |

| workload | workers | clock | read invalidated | validation failed | older holder | wasted reads | wasted writes |
|---:|---:|---|---:|---:|---:|---:|---:|
| 1M | 4 | tick | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| 1M | 4 | no-tick | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| 1M | 8 | tick | 0.000 | 0.000 | 0.000 | 0.001 | 0.000 |
| 1M | 8 | no-tick | 0.000 | 0.000 | 0.000 | 0.001 | 0.000 |
| 1M | 15 | tick | 0.000 | 0.000 | 0.000 | 0.002 | 0.001 |
| 1M | 15 | no-tick | 0.000 | 0.000 | 0.000 | 0.002 | 0.001 |
| 1 024 | 4 | tick | 0.001 | 0.040 (0.039–0.040) | 0.011 | 0.409 (0.407–0.412) | 0.204 (0.202–0.205) |
| 1 024 | 4 | no-tick | 0.002 | 0.039 | 0.010 | 0.401 (0.400–0.401) | 0.196 (0.195–0.196) |
| 1 024 | 8 | tick | 0.003 | 0.089 | 0.025 | 0.925 (0.924–0.927) | 0.454 (0.453–0.455) |
| 1 024 | 8 | no-tick | 0.007 (0.006–0.007) | 0.085 (0.084–0.087) | 0.022 (0.021–0.023) | 0.893 (0.878–0.907) | 0.429 (0.422–0.436) |
| 1 024 | 15 | tick | 0.014 (0.014–0.015) | 0.140 (0.139–0.141) | 0.048 | 1.579 (1.572–1.587) | 0.752 (0.748–0.755) |
| 1 024 | 15 | no-tick | 0.021 | 0.133 (0.132–0.133) | 0.042 (0.041–0.042) | 1.504 (1.496–1.513) | 0.698 (0.693–0.702) |
| 64 | 4 | tick | 0.058 | 0.567 (0.566–0.567) | 0.224 (0.223–0.224) | 6.641 (6.635–6.647) | 3.159 (3.157–3.162) |
| 64 | 4 | no-tick | 0.086 (0.086–0.087) | 0.550 (0.549–0.550) | 0.214 (0.214–0.215) | 6.575 | 3.056 (3.055–3.058) |
| 64 | 8 | tick | 0.320 (0.318–0.321) | 0.972 (0.972–0.973) | 0.499 (0.498–0.501) | 13.439 (13.420–13.458) | 5.888 (5.882–5.895) |
| 64 | 8 | no-tick | 0.411 (0.408–0.415) | 0.914 (0.895–0.933) | 0.457 (0.439–0.474) | 13.035 (12.726–13.344) | 5.484 (5.337–5.631) |
| 64 | 15 | tick | 0.909 (0.908–0.910) | 1.256 (1.255–1.256) | 0.861 (0.860–0.861) | 21.362 | 8.465 (8.464–8.466) |
| 64 | 15 | no-tick | 1.204 (1.191–1.218) | 1.085 (1.066–1.104) | 0.700 (0.681–0.719) | 19.910 (19.544–20.277) | 7.141 (6.991–7.292) |

**region-0 slots (stripes, 2^18) — ages in blocks (the TM alone)**

| workload | workers | tick Mcommits/s | no-tick Mcommits/s | no-tick / tick | aborts per commit (tick / no-tick) | extensions per commit (tick / no-tick) | aborts + extensions per commit (tick / no-tick, change) |
|---|---:|---:|---:|---:|---:|---:|---:|
| disjoint | 1 | 3.24 (3.23–3.24) | 3.25 (3.23–3.28) | 1.00 (1.00–1.01) | 0.000 / 0.000 | 0.000 / 0.141 | 0.000 / 0.141 (from 0) |
| disjoint | 4 | 12.39 (12.30–12.47) | 12.43 (12.27–12.59) | 1.00 (1.00–1.01) | 0.000 / 0.000 | 0.000 / 0.080 | 0.000 / 0.080 (from 0) |
| disjoint | 8 | 19.31 (16.04–22.59) | 23.83 (23.17–24.49) | 1.26 (1.08–1.44) | 0.000 / 0.000 | 0.000 / 0.061 (0.000–0.000 / 0.061–0.062) | 0.000 / 0.061 (0.000–0.000 / 0.061–0.062) |
| disjoint | 15 | 17.37 (17.29–17.45) | 25.89 (25.71–26.07) | 1.49 | 0.001 / 0.001 | 0.001 / 0.057 (0.001–0.001 / 0.056–0.057) | 0.002 / 0.058 (0.002–0.002 / 0.057–0.058) |
| 1M | 1 | 2.84 (2.81–2.87) | 2.85 (2.79–2.91) | 1.00 (0.99–1.02) | 0.000 / 0.000 | 0.000 / 0.009 | 0.000 / 0.009 (from 0) |
| 1M | 4 | 10.48 (10.45–10.52) | 10.73 (10.71–10.74) | 1.02 (1.02–1.03) | 0.000 / 0.000 | 0.000 / 0.009 | 0.000 / 0.009 |
| 1M | 8 | 18.95 (18.87–19.04) | 19.42 (18.68–20.16) | 1.02 (0.98–1.07) | 0.000 / 0.000 | 0.000 / 0.009 | 0.001 / 0.010 |
| 1M | 15 | 10.81 (10.70–10.93) | 13.48 (13.29–13.68) | 1.25 (1.22–1.28) | 0.001 / 0.001 | 0.001 / 0.010 | 0.001 / 0.010 |
| 1 024 | 1 | 3.22 (3.20–3.24) | 3.25 (3.24–3.25) | 1.00 (1.00–1.01) | 0.000 / 0.000 | 0.000 / 0.141 | 0.000 / 0.141 (from 0) |
| 1 024 | 4 | 9.09 | 9.39 (9.33–9.45) | 1.04 (1.03–1.04) | 0.046 / 0.046 (0.046–0.047 / 0.046–0.047) | 0.029 / 0.181 (0.028–0.029 / 0.181–0.181) | 0.075 / 0.228 (0.075–0.075 / 0.227–0.228) |
| 1 024 | 8 | 14.46 (14.30–14.61) | 15.24 (15.22–15.26) | 1.06 (1.04–1.07) | 0.106 / 0.105 (0.106–0.106 / 0.105–0.106) | 0.068 / 0.233 | 0.173 / 0.339 (0.173–0.174 / 0.338–0.339) |
| 1 024 | 15 | 6.97 (6.85–7.09) | 8.12 (8.11–8.13) | 1.17 (1.14–1.19) | 0.184 / 0.173 (0.183–0.185 / 0.173–0.174) | 0.117 / 0.304 (0.117–0.118 / 0.304–0.305) | 0.301 / 0.478 (0.301–0.302 / 0.478–0.478) |
| 64 | 1 | 3.21 (3.18–3.25) | 3.12 (3.07–3.17) | 0.96 (0.96–0.97) | 0.000 / 0.000 | 0.000 / 0.536 | 0.000 / 0.536 (from 0) |
| 64 | 4 | 3.68 (3.66–3.70) | 3.81 (3.81–3.82) | 1.04 (1.03–1.05) | 0.804 / 0.794 (0.803–0.806 / 0.793–0.795) | 0.263 / 0.994 (0.263–0.263 / 0.993–0.994) | 1.068 / 1.788 (1.067–1.069 / 1.787–1.788) |
| 64 | 8 | 3.35 | 3.54 (3.53–3.55) | 1.06 (1.05–1.06) | 1.770 / 1.774 (1.767–1.774 / 1.774–1.775) | 0.570 / 1.430 (0.569–0.571 / 1.429–1.432) | 2.341 / 3.205 (2.338–2.343 / 3.204–3.206) |
| 64 | 15 | 0.99 | 1.08 (1.08–1.09) | 1.10 (1.09–1.10) | 3.209 / 3.083 (3.200–3.218 / 3.052–3.114) | 0.819 / 1.870 (0.818–0.820 / 1.865–1.876) | 4.028 / 4.953 (4.018–4.039 / 4.916–4.990) |

| workload | workers | clock | read invalidated | validation failed | older holder | wasted reads | wasted writes |
|---|---:|---|---:|---:|---:|---:|---:|
| disjoint | 15 | tick | 0.000 | 0.001 | 0.000 | 0.011 (0.010–0.012) | 0.005 (0.005–0.006) |
| disjoint | 15 | no-tick | 0.000 | 0.001 | 0.000 | 0.010 | 0.005 |
| 1M | 4 | tick | 0.000 | 0.000 | 0.000 | 0.002 (0.001–0.002) | 0.001 |
| 1M | 4 | no-tick | 0.000 | 0.000 | 0.000 | 0.002 (0.001–0.002) | 0.001 |
| 1M | 8 | tick | 0.000 | 0.000 | 0.000 | 0.003 | 0.002 |
| 1M | 8 | no-tick | 0.000 | 0.000 | 0.000 | 0.003 | 0.002 |
| 1M | 15 | tick | 0.000 | 0.001 | 0.000 | 0.006 | 0.003 |
| 1M | 15 | no-tick | 0.000 | 0.001 | 0.000 | 0.006 | 0.003 |
| 1 024 | 4 | tick | 0.001 | 0.038 | 0.008 | 0.370 (0.368–0.372) | 0.183 (0.182–0.184) |
| 1 024 | 4 | no-tick | 0.002 | 0.037 | 0.007 | 0.366 (0.365–0.368) | 0.177 (0.177–0.178) |
| 1 024 | 8 | tick | 0.004 | 0.082 | 0.020 | 0.835 (0.833–0.838) | 0.407 (0.406–0.408) |
| 1 024 | 8 | no-tick | 0.008 | 0.080 (0.079–0.080) | 0.018 | 0.822 (0.819–0.825) | 0.391 (0.389–0.393) |
| 1 024 | 15 | tick | 0.017 | 0.132 (0.131–0.132) | 0.035 | 1.424 (1.417–1.431) | 0.667 (0.664–0.671) |
| 1 024 | 15 | no-tick | 0.025 | 0.116 | 0.033 (0.032–0.033) | 1.315 (1.313–1.317) | 0.592 (0.591–0.593) |
| 64 | 4 | tick | 0.081 | 0.536 (0.535–0.537) | 0.187 | 6.220 (6.213–6.228) | 2.893 (2.889–2.897) |
| 64 | 4 | no-tick | 0.125 | 0.498 (0.498–0.499) | 0.171 | 5.998 (5.991–6.006) | 2.677 (2.673–2.681) |
| 64 | 8 | tick | 0.361 (0.361–0.362) | 0.925 (0.922–0.927) | 0.484 | 13.091 (13.067–13.115) | 5.635 (5.623–5.646) |
| 64 | 8 | no-tick | 0.499 (0.499–0.500) | 0.846 | 0.429 (0.429–0.430) | 12.628 (12.625–12.631) | 5.101 (5.100–5.102) |
| 64 | 15 | tick | 0.998 (0.995–1.001) | 1.323 (1.319–1.326) | 0.888 (0.885–0.891) | 22.513 (22.449–22.577) | 8.843 (8.818–8.868) |
| 64 | 15 | no-tick | 1.306 (1.294–1.319) | 1.097 (1.088–1.106) | 0.679 (0.669–0.689) | 20.248 (20.044–20.452) | 7.104 (7.028–7.180) |

#### `gc_costs`

`gc_costs --runs 5 --only heap,roots,rate,serial --workers 1,15`:

**garbage collection (§29.1): pauses over live heaps of small objects held by the invoker, through
`manytalk run`**

| graph, MB | objects | workers | collections | wall per collection, ms | runtime's pause per collection, ms | live after, MB | ms of pause per MB live | roots visited |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10.0 | 73 000 | 1 worker | 20 | 14.88 (14.65–15.10) | 14.88 (14.65–15.11) | 23.0 | 0.65 (0.64–0.66) | 2 464 |
| 10.0 | 73 000 | 4 workers | 20 | 14.35 (14.30–14.40) | 14.37 (14.32–14.41) | 23.0 | 0.62 (0.62–0.63) | 2 581 |
| 10.0 | 73 000 | 15 workers | 20 | 15.50 | 15.50 | 23.0 | 0.67 | 3 010 |
| 100.1 | 729 000 | 1 worker | 10 | 83.85 (83.50–84.20) | 83.88 (83.50–84.27) | 118.0 | 0.71 | 2 464 |
| 100.1 | 729 000 | 4 workers | 10 | 84.30 (84.20–84.40) | 84.32 (84.24–84.40) | 118.0 | 0.71 (0.71–0.72) | 2 581 |
| 100.1 | 729 000 | 15 workers | 10 | 92.10 (91.90–92.30) | 92.12 (91.89–92.35) | 118.0 | 0.78 | 3 010 |
| 1 000.0 | 7 282 000 | 1 worker | 5 | 772.70 (770.40–775.00) | 772.75 (770.49–775.01) | 1 069.0 | 0.72 | 2 464 |
| 1 000.0 | 7 282 000 | 4 workers | 5 | 774.10 (773.60–774.60) | 774.17 (773.66–774.69) | 1 069.0 | 0.72 | 2 581 |
| 1 000.0 | 7 282 000 | 15 workers | 5 | 840.70 (836.40–845.00) | 840.73 (836.49–844.96) | 1 069.0 | 0.79 (0.78–0.79) | 3 010 |

**garbage collection (§29.1): the root set at a burst's peak and after its release, in-process on
the booted kernel image (reference executor)**

**live children: futures parked on a gate** (10000 records at the peak)

| state | roots: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | µs per trace: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | pause, ms | live after, MB |
|---|---:|---:|---:|---:|
| base | 6 / 0 / 0 / 20 | 0.1 / 0.1 / 0.6 / 0.3 | 8.07 (7.40–8.75) | 12.5 |
| peak | 8 / 2 / 190 015 / 20 022 | 0.0 / 0.1 / 946.6 / 23.4 (0.0–0.0 / 0.1–0.1 / 709.3–1 183.9 / 22.7–24.0) | 13.44 (13.17–13.71) | 16.0 |
| after the release | 10 / 5 / 15 / 20 | 0.1 / 0.1 / 0.9 / 0.2 (0.1–0.1 / 0.1–0.1 / 0.8–1.0 / 0.2–0.3) | 7.64 (7.53–7.75) | 13.0 |

**endpoints: pending `TransferReceiver`s of a holder** (10000 records at the peak)

| state | roots: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | µs per trace: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | pause, ms | live after, MB |
|---|---:|---:|---:|---:|
| base | 6 / 0 / 0 / 20 | 0.0 / 0.1 / 0.6 / 0.2 | 7.31 (7.30–7.33) | 12.5 |
| peak | 9 / 2 / 16 / 30 022 | 0.1 / 0.1 / 0.8 / 29.1 (0.1–0.1 / 0.1–0.1 / 0.7–0.8 / 29.1–29.2) | 7.64 (7.63–7.66) | 13.0 |
| after the release | 10 / 5 / 15 / 20 | 0.1 / 0.1 / 0.9 / 0.3 (0.0–0.1 / 0.1–0.1 / 0.8–0.9 / 0.3–0.3) | 7.14 (7.10–7.19) | 12.5 |

**leases and grants: a holder's scope, its forks under a read-only borrow parked on a gate** (10000
records at the peak)

| state | roots: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | µs per trace: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | pause, ms | live after, MB |
|---|---:|---:|---:|---:|
| base | 6 / 0 / 0 / 20 | 0.0 / 0.1 / 0.6 / 0.2 | 7.26 (7.21–7.31) | 12.5 |
| peak | 10 / 2 / 190 055 / 30 035 | 9.3 / 0.1 / 1 014.5 / 41.5 (9.2–9.4 / 0.1–0.1 / 961.5–1 067.5 / 40.0–42.9) | 14.27 (13.89–14.65) | 17.0 |
| after the release | 10 / 5 / 15 / 20 | 0.1 / 0.1 / 0.9 / 0.3 (0.1–0.1 / 0.1–0.1 / 0.9–1.0 / 0.3–0.4) | 7.42 (6.99–7.84) | 12.5 |

**actors: idle actors of a holder, then closed** (4000 records at the peak)

| state | roots: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | µs per trace: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | pause, ms | live after, MB |
|---|---:|---:|---:|---:|
| base | 6 / 0 / 0 / 20 | 0.1 / 0.1 / 0.6 / 0.2 (0.0–0.1 / 0.1–0.1 / 0.5–0.6 / 0.2–0.2) | 7.37 (7.21–7.52) | 12.5 |
| peak | 4 008 / 2 / 55 / 20 025 | 5.9 / 0.1 / 0.8 / 43.0 (5.9–5.9 / 0.1–0.1 / 0.8–0.8 / 42.9–43.1) | 7.71 (7.59–7.82) | 13.0 |
| after the release | 10 / 5 / 15 / 20 | 0.2 / 0.1 / 0.9 / 1.9 (0.1–0.2 / 0.1–0.1 / 0.8–1.0 / 1.8–2.0) | 7.64 (7.24–8.04) | 12.5 |

**regions: explicit `OwnedRegion`s of a holder** (10000 records at the peak)

| state | roots: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | µs per trace: authority tables / world / scheduler / ledger (children, endpoints, scopes, leases, actors) | pause, ms | live after, MB |
|---|---:|---:|---:|---:|
| base | 6 / 0 / 0 / 20 | 0.1 / 0.1 / 0.6 / 0.2 (0.1–0.1 / 0.1–0.1 / 0.5–0.7 / 0.2–0.2) | 7.24 (7.21–7.27) | 12.5 |
| peak | 10 009 / 2 / 16 / 22 | 11.9 / 0.1 / 0.8 / 0.2 (10.4–13.4 / 0.1–0.1 / 0.7–0.8 / 0.2–0.2) | 8.24 (8.19–8.29) | 14.0 |
| after the release | 10 / 5 / 15 / 20 | 0.3 / 0.1 / 0.9 / 0.2 (0.3–0.3 / 0.1–0.1 / 0.8–0.9 / 0.2–0.2) | 7.04 (7.00–7.08) | 12.5 |

**garbage collection (§29.1): collections against the aggregate allocation rate, allocating
callbacks and futures, through `manytalk run`**

| bodies (10 µs, 16 Arrays of 16 slots each) | workers | elapsed, ms | collections | collections per second | allocated, MB/s | collections per second per MB/s | pauses' share of the operation |
|---|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks (`parallelCollect:`) | 1 worker | 2 000.5 (1 976.0–2 025.0) | 7 | 3.50 (3.46–3.54) | 109.8 (108.5–111.2) | 0.032 | 2.7 % (2.6–2.7) |
| allocating futures (batches of 10 000) | 1 worker | 2 472.0 (2 465.0–2 479.0) | 8 | 3.24 (3.23–3.25) | 88.8 (88.6–89.1) | 0.036 | 2.3 % |
| allocating callbacks (`parallelCollect:`) | 15 workers | 202.0 | 4 | 19.80 | 1 087.8 | 0.018 | 19.0 % (18.8–19.2) |
| allocating futures (batches of 10 000) | 15 workers | 830.5 (813.0–848.0) | 8 | 9.63 (9.43–9.84) | 264.7 (259.1–270.3) | 0.036 | 8.0 % (7.9–8.0) |

**garbage collection (§29.1): the serial fraction the pauses make of ADR-018 G.5's run, through
`manytalk run`**

| body | workers | inline, ms | elapsed, ms | speed-up | collections | pauses, ms | serial fraction of the operation | live after the last, MB |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 1 worker | 1 284.0 (1 271.0–1 297.0) | 1 399.0 (1 396.0–1 402.0) | 0.92× (0.91–0.93) | 1 | 8.85 (8.41–9.29) | 0.63 % (0.60–0.66) | 14.0 |
| 10 µs | 4 workers | 1 269.5 (1 266.0–1 273.0) | 367.5 (366.0–369.0) | 3.46× (3.45–3.46) | 1 | 8.64 (8.52–8.76) | 2.35 % (2.31–2.39) | 14.0 |
| 10 µs | 15 workers | 1 286.0 (1 281.0–1 291.0) | 122.0 (120.0–124.0) | 10.54× (10.33–10.76) | 1 | 9.41 (9.36–9.46) | 7.71 % (7.55–7.88) | 14.0 |
| 1 µs | 15 workers | 334.0 (332.0–336.0) | 67.0 (66.0–68.0) | 4.98× (4.88–5.09) | 1 | 10.48 (10.35–10.61) | 15.64 % (15.61–15.68) | 15.6 |
| 100 µs | 15 workers | 1 248.5 (1 244.0–1 253.0) | 100.5 (100.0–101.0) | 12.43× (12.32–12.53) | 0 | 0.00 | 0.00 % | 0.0 |

#### `level0_costs`

`level0_costs --runs 5 --only attempt,handoff,kernels --workers 1,15`:

**speculative bookkeeping (ADR-022 G.1 `attempt`): a pure send of about 1 µs issued and observed at
once, the flag on against the flag off, through `manytalk run`**

| method | `NO_RECEIVER_READ` | `HAS_LOOP` | sends | the send, at first |
|---|---|---|---:|---|
| `Level0Bench class >> one:` (five iterations of G.5's body) | yes | yes | 0 | `MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends) |
| `Level0Bench class >> oneVia:` (`^ self one: x`: the send in a frame of its own) | no | no | 1 | `MAY_SPECULATE`, admitted, under the cost hint (H.2: no loop, 1 send) |

_Every row: `MAY_SPECULATE`: yes._

| executor | flag off, ms | flag on, ms | flag on / flag off | candidates | attempts | accepted | dropped (by a guard) | helped | waited | suppressed |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 worker | 402.5 (401.0–404.0) | 408.0 (405.0–411.0) | 1.02× (1.01–1.02) | 2 090 | 44 | 44 | 0 (0) | 44 | 0 | 2 046 |
| 15 workers | 402.0 | 416.0 (415.0–417.0) | 1.04× (1.03–1.04) | 4 983 (4 495–5 471) | 290 (275–305) | 290 (275–305) | 0 (0) | 271 (260–282) | 18 (14–22) | 4 703 (4 210–5 196) |

_Every row: row: 200 000 sends of `one:`, each in a frame of its own and observed at once; build:
this build; rewinds: 0._

| executor | ns per send, (on − off) / K | µs per attempt, (on − off) / attempts | attempts, of K |
|---:|---:|---:|---:|
| 1 worker | 27.5 (20.0–35.0) | 125.00 (90.91–159.09) | 0.0 % |
| 15 workers | 70.0 (65.0–75.0) | 48.23 (47.27–49.18) | 0.2 % (0.1–0.2) |

_Every row: build: this build._

**speculative bookkeeping (ADR-022 G.1 `handoff`): a send of 0 µs observed at once on 15 workers —
the round trip issue → wake → run → publish → wake back — through `manytalk run`**

| method | `NO_RECEIVER_READ` | `HAS_LOOP` | sends | the send, at first |
|---|---|---|---:|---|
| `Level0Bench class >> zero:` (a loop of no iteration) | yes | yes | 0 | `MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends) |
| `Level0Bench class >> zeroVia:` (`^ self zero: x`: the send in a frame of its own) | no | no | 1 | `MAY_SPECULATE`, admitted, under the cost hint (H.2: no loop, 1 send) |

_Every row: `MAY_SPECULATE`: yes._

| row | executor | build | flag off, ms | flag on, ms | flag on / flag off | candidates | attempts | accepted | dropped (by a guard) | helped | waited | rewinds | suppressed |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 200 000 sends of `zero:`, each in a frame of its own and observed at once | 15 workers | this build | 142.0 | 149.0 (146.0–152.0) | 1.05× (1.03–1.07) | 5 172 (3 788–6 557) | 339 (293–385) | 339 (293–385) | 0 (0) | 317 (276–358) | 14 | 0 | 4 845 (3 520–6 170) |

| executor | build | µs per round trip, (on − off) / attempts | helped, of the attempts | waited, of the attempts | ns per send, (on − off) / K |
|---:|---|---:|---:|---:|---:|
| 15 workers | this build | 19.81 (13.65–25.97) | 93.6 % (93.0–94.2) | 4.2 % (3.6–4.8) | 35.0 (20.0–50.0) |

**the win (ADR-022 G.1 `kernels`, G.5 rule i): the n-way kernel of independent pure sends, the flag
on against the flag off, through `manytalk run`**

| method | `MAY_SPECULATE` | `NO_RECEIVER_READ` | `HAS_LOOP` | sends | the send, at first |
|---|---|---|---|---:|---|
| `Level0Bench class >> f1:` (an Integer body) | yes | yes | yes | 0 | `MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends) |
| `Level0Bench >> f2:` (a Float body), on an ordinary receiver | yes | yes | yes | 1 | `MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends) |
| `Level0Bench >> kernel4` (four sends; `^ last := …`) | no | no | no | 4 | rejected by the summary (a managed store) |

| body | n | receiver | repetitions | executor | flag off, ms | flag on, ms | **speed-up**, off / on | attempts | accepted | helped | waited | suppressed |
|---:|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 2 | class | 50 000 | reference | 1 700.5 (1 699.0–1 702.0) | 1 709.5 (1 705.0–1 714.0) | 0.99×** (0.99–1.00) | 318 | 318 | 179 | 0 | 4 092 |
| 10 µs | 2 | class | 50 000 | 1 worker | 1 680.0 (1 675.0–1 685.0) | 1 702.0 (1 700.0–1 704.0) | 0.98×** (0.98–0.99) | 103 | 103 | 89 | 0 | 4 092 |
| 10 µs | 2 | class | 50 000 | 15 workers | 1 700.5 (1 695.0–1 706.0) | 1 700.0 (1 696.0–1 704.0) | 1.00×** (0.99–1.01) | 1 028 (729–1 328) | 1 028 (729–1 328) | 244 (230–257) | 798 (493–1 102) | 4 820 (4 524–5 117) |
| 10 µs | 2 | instance | 50 000 | reference | 1 696.5 (1 694.0–1 699.0) | 1 694.5 (1 692.0–1 697.0) | **1.00×** | 318 | 318 | 179 | 0 | 4 092 |
| 10 µs | 2 | instance | 50 000 | 1 worker | 1 680.0 (1 675.0–1 685.0) | 1 690.5 (1 685.0–1 696.0) | **0.99×** | 103 | 103 | 89 | 0 | 4 092 |
| 10 µs | 2 | instance | 50 000 | 15 workers | 1 674.5 (1 672.0–1 677.0) | 1 699.5 (1 697.0–1 702.0) | **0.99×** | 727 (631–823) | 727 (631–823) | 238 (217–258) | 501 (452–550) | 4 422 (4 250–4 595) |
| 10 µs | 4 | class | 25 000 | reference | 1 718.5 (1 716.0–1 721.0) | 1 685.0 (1 682.0–1 688.0) | **1.02×** | 2 481 | 2 481 | 756 | 0 | 8 184 |
| 10 µs | 4 | class | 25 000 | 1 worker | 1 703.0 (1 697.0–1 709.0) | 1 697.0 (1 694.0–1 700.0) | 1.00×** (1.00–1.01) | 298 | 298 | 179 | 0 | 8 184 |
| 10 µs | 4 | class | 25 000 | 15 workers | 1 686.0 (1 683.0–1 689.0) | 970.5 (968.0–973.0) | 1.73×** (1.73–1.74) | 100 000 | 100 000 | 24 (21–26) | 67 545 (67 431–67 659) | 0 |
| 10 µs | 4 | instance | 25 000 | reference | 1 703.5 (1 702.0–1 705.0) | 1 695.0 (1 694.0–1 696.0) | 1.00×** (1.00–1.01) | 2 481 | 2 481 | 756 | 0 | 8 184 |
| 10 µs | 4 | instance | 25 000 | 1 worker | 1 689.0 (1 687.0–1 691.0) | 1 686.0 (1 683.0–1 689.0) | **1.00×** | 298 | 298 | 179 | 0 | 8 184 |
| 10 µs | 4 | instance | 25 000 | 15 workers | 1 688.0 (1 684.0–1 692.0) | 946.0 (931.0–961.0) | 1.79×** (1.75–1.82) | 100 000 | 100 000 | 24 (23–26) | 67 883 (67 738–68 028) | 0 |
| 10 µs | 8 | class | 12 500 | reference | 1 668.5 (1 662.0–1 675.0) | 1 843.0 (1 842.0–1 844.0) | 0.91×** (0.90–0.91) | 68 177 | 68 177 | 5 445 | 0 | 6 158 |
| 10 µs | 8 | class | 12 500 | 1 worker | 1 670.5 (1 668.0–1 673.0) | 1 683.5 (1 676.0–1 691.0) | 0.99×** (0.99–1.00) | 1 034 | 1 034 | 363 | 0 | 16 368 |
| 10 µs | 8 | class | 12 500 | 15 workers | 1 663.0 (1 662.0–1 664.0) | 777.0 (775.0–779.0) | **2.14×** | 100 000 | 100 000 | 7 (6–8) | 45 766 (45 523–46 010) | 0 |
| 10 µs | 8 | instance | 12 500 | reference | 1 688.0 (1 681.0–1 695.0) | 1 843.5 (1 838.0–1 849.0) | 0.92×** (0.91–0.92) | 68 177 | 68 177 | 5 445 | 0 | 6 158 |
| 10 µs | 8 | instance | 12 500 | 1 worker | 1 667.0 (1 661.0–1 673.0) | 1 681.0 (1 679.0–1 683.0) | 0.99×** (0.99–1.00) | 1 034 | 1 034 | 363 | 0 | 16 368 |
| 10 µs | 8 | instance | 12 500 | 15 workers | 1 657.0 (1 655.0–1 659.0) | 759.0 (757.0–761.0) | 2.18×** (2.17–2.19) | 100 000 | 100 000 | 6 (5–6) | 45 580 (45 552–45 608) | 0 |
| 100 µs | 2 | class | 5 000 | reference | 1 565.0 (1 563.0–1 567.0) | 1 575.0 (1 573.0–1 577.0) | **0.99×** | 102 | 102 | 92 | 0 | 4 092 |
| 100 µs | 2 | class | 5 000 | 1 worker | 1 554.5 (1 551.0–1 558.0) | 1 569.5 (1 569.0–1 570.0) | **0.99×** | 102 | 102 | 89 | 0 | 4 092 |
| 100 µs | 2 | class | 5 000 | 15 workers | 1 550.0 (1 547.0–1 553.0) | 1 018.0 (1 010.0–1 026.0) | 1.52×** (1.51–1.54) | 10 000 | 10 000 | 250 (245–256) | 9 735 (9 725–9 745) | 0 |
| 100 µs | 2 | instance | 5 000 | reference | 1 565.0 (1 564.0–1 566.0) | 1 576.5 (1 571.0–1 582.0) | 0.99×** (0.99–1.00) | 102 | 102 | 92 | 0 | 4 092 |
| 100 µs | 2 | instance | 5 000 | 1 worker | 1 559.0 (1 558.0–1 560.0) | 1 566.5 (1 565.0–1 568.0) | 0.99×** (0.99–1.00) | 102 | 102 | 89 | 0 | 4 092 |
| 100 µs | 2 | instance | 5 000 | 15 workers | 1 554.0 (1 552.0–1 556.0) | 1 139.0 (1 022.0–1 256.0) | 1.38×** (1.24–1.52) | 10 000 | 10 000 | 310 (292–328) | 9 688 (9 672–9 703) | 0 |
| 100 µs | 4 | class | 2 500 | reference | 1 562.0 | 1 594.0 (1 589.0–1 599.0) | **0.98×** | 2 645 | 2 645 | 138 | 0 | 6 138 |
| 100 µs | 4 | class | 2 500 | 1 worker | 1 553.5 (1 552.0–1 555.0) | 1 560.0 (1 558.0–1 562.0) | 0.99×** (0.99–1.00) | 363 | 363 | 244 | 0 | 8 184 |
| 100 µs | 4 | class | 2 500 | 15 workers | 1 555.5 (1 552.0–1 559.0) | 539.0 (529.0–549.0) | 2.88×** (2.84–2.93) | 10 000 | 10 000 | 1 | 6 790 (6 768–6 813) | 0 |
| 100 µs | 4 | instance | 2 500 | reference | 1 561.0 (1 557.0–1 565.0) | 1 595.0 (1 594.0–1 596.0) | **0.98×** | 2 645 | 2 645 | 138 | 0 | 6 138 |
| 100 µs | 4 | instance | 2 500 | 1 worker | 1 557.0 (1 554.0–1 560.0) | 1 566.5 (1 564.0–1 569.0) | 0.99×** (0.99–1.00) | 363 | 363 | 244 | 0 | 8 184 |
| 100 µs | 4 | instance | 2 500 | 15 workers | 1 555.5 (1 551.0–1 560.0) | 536.5 (536.0–537.0) | 2.90×** (2.89–2.91) | 10 000 | 10 000 | 2 (2–3) | 6 841 (6 837–6 845) | 0 |
| 100 µs | 8 | class | 1 250 | reference | 1 565.5 (1 564.0–1 567.0) | 1 620.5 (1 619.0–1 622.0) | **0.97×** | 5 541 | 5 541 | 230 | 0 | 4 459 |
| 100 µs | 8 | class | 1 250 | 1 worker | 1 552.0 (1 550.0–1 554.0) | 1 580.5 (1 576.0–1 585.0) | 0.98×** (0.98–0.99) | 1 048 | 1 048 | 628 | 0 | 8 952 |
| 100 µs | 8 | class | 1 250 | 15 workers | 1 550.0 (1 549.0–1 551.0) | 349.5 (349.0–350.0) | 4.44×** (4.43–4.44) | 10 000 | 10 000 | 1 | 4 856 (4 852–4 859) | 0 |
| 100 µs | 8 | instance | 1 250 | reference | 1 564.0 (1 558.0–1 570.0) | 1 624.5 (1 620.0–1 629.0) | **0.96×** | 5 541 | 5 541 | 230 | 0 | 4 459 |
| 100 µs | 8 | instance | 1 250 | 1 worker | 1 554.0 (1 545.0–1 563.0) | 1 581.5 (1 574.0–1 589.0) | **0.98×** | 1 048 | 1 048 | 628 | 0 | 8 952 |
| 100 µs | 8 | instance | 1 250 | 15 workers | 1 551.5 (1 544.0–1 559.0) | 351.5 (350.0–353.0) | 4.41×** (4.37–4.45) | 10 000 | 10 000 | 0 (0–1) | 4 907 (4 872–4 942) | 0 |
| 1 000 µs | 2 | class | 500 | reference | 1 559.5 (1 557.0–1 562.0) | 1 566.5 (1 565.0–1 568.0) | 0.99×** (0.99–1.00) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | class | 500 | 1 worker | 1 553.0 (1 550.0–1 556.0) | 1 558.0 (1 552.0–1 564.0) | 0.99×** (0.99–1.00) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | class | 500 | 15 workers | 1 553.0 (1 548.0–1 558.0) | 966.5 (964.0–969.0) | 1.61×** (1.60–1.62) | 1 000 | 1 000 | 89 (80–98) | 907 (903–911) | 0 |
| 1 000 µs | 2 | instance | 500 | reference | 1 567.5 (1 553.0–1 582.0) | 1 568.5 (1 568.0–1 569.0) | 1.00×** (0.99–1.01) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | instance | 500 | 1 worker | 1 546.0 (1 545.0–1 547.0) | 1 575.5 (1 575.0–1 576.0) | **0.98×** | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | instance | 500 | 15 workers | 1 544.0 (1 536.0–1 552.0) | 965.0 | 1.60×** (1.59–1.61) | 1 000 | 1 000 | 88 (84–91) | 913 (911–915) | 0 |
| 1 000 µs | 4 | class | 250 | reference | 1 557.0 (1 551.0–1 563.0) | 1 591.0 (1 587.0–1 595.0) | **0.98×** | 347 | 347 | 84 | 0 | 653 |
| 1 000 µs | 4 | class | 250 | 1 worker | 1 554.5 (1 554.0–1 555.0) | 1 572.0 (1 567.0–1 577.0) | **0.99×** | 248 | 248 | 162 | 0 | 752 |
| 1 000 µs | 4 | class | 250 | 15 workers | 1 547.5 (1 547.0–1 548.0) | 519.5 (506.0–533.0) | 2.98×** (2.90–3.06) | 1 000 | 1 000 | 0 (0–1) | 612 (602–622) | 0 |
| 1 000 µs | 4 | instance | 250 | reference | 1 559.5 (1 556.0–1 563.0) | 1 588.0 (1 586.0–1 590.0) | **0.98×** | 347 | 347 | 84 | 0 | 653 |
| 1 000 µs | 4 | instance | 250 | 1 worker | 1 552.5 (1 549.0–1 556.0) | 1 574.5 (1 573.0–1 576.0) | 0.98×** (0.98–0.99) | 248 | 248 | 162 | 0 | 752 |
| 1 000 µs | 4 | instance | 250 | 15 workers | 1 548.5 (1 544.0–1 553.0) | 504.5 (503.0–506.0) | 3.07×** (3.05–3.09) | 1 000 | 1 000 | 1 | 612 (603–622) | 0 |
| 1 000 µs | 8 | class | 125 | reference | 1 553.5 (1 553.0–1 554.0) | 1 607.0 (1 605.0–1 609.0) | **0.97×** | 506 | 506 | 118 | 0 | 494 |
| 1 000 µs | 8 | class | 125 | 1 worker | 1 548.5 (1 544.0–1 553.0) | 1 603.5 (1 603.0–1 604.0) | 0.96×** (0.96–0.97) | 678 | 678 | 370 | 0 | 322 |
| 1 000 µs | 8 | class | 125 | 15 workers | 1 572.5 (1 571.0–1 574.0) | 271.0 (270.0–272.0) | 5.80×** (5.79–5.82) | 1 000 | 1 000 | 0 | 426 (425–428) | 0 |
| 1 000 µs | 8 | instance | 125 | reference | 1 553.0 (1 552.0–1 554.0) | 1 872.0 (1 870.0–1 874.0) | **0.83×** | 506 | 506 | 118 | 0 | 494 |
| 1 000 µs | 8 | instance | 125 | 1 worker | 1 548.5 (1 545.0–1 552.0) | 1 604.0 (1 598.0–1 610.0) | 0.96×** (0.96–0.97) | 678 | 678 | 370 | 0 | 322 |
| 1 000 µs | 8 | instance | 125 | 15 workers | 1 554.0 (1 548.0–1 560.0) | 288.5 (271.0–306.0) | 5.41×** (5.06–5.76) | 1 000 | 1 000 | 0 | 418 (416–420) | 0 |

_Every row: environment, bytes: 0; build: this build._

### Set B, scaling (ADR-025 B.1)

The four benches at `--workers 1,2,4,8,12,15,31,63,127`, the machine's own size (fewer workers than
logical processors), `--runs 3`, in two holds a session — `level0_costs` alone under the
integrator's 90-minute grant (H06, H20), the three others together (H05, H19) —: each row's t and
its range over the two sessions; every count where Windows places the workers (V2 below places
them).

#### `family_costs`

`family_costs --runs 3 --only scaling` at those counts:

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | inline loop, ms | elapsed, ms | speed-up over the inline loop | µs per invocation, (elapsed − inline) / K |
|---:|---:|---|---:|---:|---:|---:|
| 1 µs | 1 | outside a transaction (M4) | 335.5 (334.0–337.0) | 532.0 (528.0–536.0) | 0.63× (0.62–0.64) | 0.98 (0.95–1.01) |
| 1 µs | 1 | inside, window 0 | 330.5 (330.0–331.0) | 687.0 (685.0–689.0) | 0.48× | 1.78 (1.77–1.79) |
| 1 µs | 1 | inside, window 16 | 336.0 | 686.5 (686.0–687.0) | 0.49× | 1.75 |
| 1 µs | 2 | outside a transaction (M4) | 332.0 (330.0–334.0) | 277.0 | 1.20× (1.19–1.21) | - |
| 1 µs | 2 | inside, window 0 | 336.0 (334.0–338.0) | 691.5 (690.0–693.0) | 0.48× (0.48–0.49) | - |
| 1 µs | 2 | inside, window 16 | 330.5 (328.0–333.0) | 431.0 (428.0–434.0) | 0.77× | - |
| 1 µs | 4 | outside a transaction (M4) | 332.0 | 150.5 (149.0–152.0) | 2.21× (2.18–2.23) | - |
| 1 µs | 4 | inside, window 0 | 339.0 (338.0–340.0) | 682.5 (682.0–683.0) | 0.49× (0.49–0.50) | - |
| 1 µs | 4 | inside, window 16 | 340.0 (339.0–341.0) | 278.0 | 1.23× (1.22–1.23) | - |
| 1 µs | 8 | outside a transaction (M4) | 332.0 (331.0–333.0) | 84.5 (84.0–85.0) | 3.93× (3.92–3.94) | - |
| 1 µs | 8 | inside, window 0 | 336.0 (332.0–340.0) | 693.0 (692.0–694.0) | 0.48× (0.48–0.49) | - |
| 1 µs | 8 | inside, window 16 | 330.5 (330.0–331.0) | 237.0 (228.0–246.0) | 1.40× (1.35–1.45) | - |
| 1 µs | 12 | outside a transaction (M4) | 333.0 (332.0–334.0) | 78.5 (78.0–79.0) | 4.24× (4.20–4.28) | - |
| 1 µs | 12 | inside, window 0 | 335.0 (334.0–336.0) | 698.5 (695.0–702.0) | 0.48× | - |
| 1 µs | 12 | inside, window 16 | 330.0 (327.0–333.0) | 514.0 (494.0–534.0) | 0.64× (0.61–0.67) | - |
| 1 µs | 15 | outside a transaction (M4) | 335.0 (333.0–337.0) | 70.0 (68.0–72.0) | 4.79× (4.62–4.96) | - |
| 1 µs | 15 | inside, window 0 | 331.5 (331.0–332.0) | 699.0 | 0.47× | - |
| 1 µs | 15 | inside, window 16 | 336.0 (334.0–338.0) | 523.5 (508.0–539.0) | 0.65× (0.63–0.66) | - |
| 1 µs | 31 | outside a transaction (M4) | 332.0 (331.0–333.0) | 48.5 (48.0–49.0) | 6.85× (6.76–6.94) | - |
| 1 µs | 31 | inside, window 0 | 331.0 (330.0–332.0) | 701.0 (697.0–705.0) | 0.47× | - |
| 1 µs | 31 | inside, window 16 | 337.0 (333.0–341.0) | 541.0 (540.0–542.0) | 0.62× (0.61–0.63) | - |
| 1 µs | 63 | outside a transaction (M4) | 330.5 (328.0–333.0) | 39.5 (39.0–40.0) | 8.37× (8.32–8.41) | - |
| 1 µs | 63 | inside, window 0 | 333.0 (330.0–336.0) | 719.5 (716.0–723.0) | 0.46× | - |
| 1 µs | 63 | inside, window 16 | 334.5 (330.0–339.0) | 545.5 (536.0–555.0) | 0.61× (0.59–0.63) | - |
| 1 µs | 127 | outside a transaction (M4) | 334.5 (333.0–336.0) | 44.0 (42.0–46.0) | 7.62× (7.24–8.00) | - |
| 1 µs | 127 | inside, window 0 | 335.5 (334.0–337.0) | 727.0 (725.0–729.0) | 0.46× | - |
| 1 µs | 127 | inside, window 16 | 338.0 (333.0–343.0) | 565.5 (562.0–569.0) | 0.59× (0.59–0.60) | - |
| 10 µs | 1 | outside a transaction (M4) | 1 272.5 (1 271.0–1 274.0) | 1 387.0 (1 382.0–1 392.0) | 0.92× (0.91–0.92) | 1.15 (1.08–1.21) |
| 10 µs | 1 | inside, window 0 | 1 265.5 (1 259.0–1 272.0) | 1 452.5 (1 447.0–1 458.0) | 0.87× | 1.87 (1.86–1.88) |
| 10 µs | 1 | inside, window 16 | 1 277.5 (1 273.0–1 282.0) | 1 453.0 (1 449.0–1 457.0) | 0.88× (0.87–0.88) | 1.75 (1.67–1.84) |
| 10 µs | 2 | outside a transaction (M4) | 1 288.0 (1 272.0–1 304.0) | 712.0 (709.0–715.0) | 1.81× (1.78–1.84) | - |
| 10 µs | 2 | inside, window 0 | 1 273.5 (1 270.0–1 277.0) | 1 490.0 (1 482.0–1 498.0) | 0.85× (0.85–0.86) | - |
| 10 µs | 2 | inside, window 16 | 1 269.5 (1 265.0–1 274.0) | 770.5 (767.0–774.0) | 1.65× (1.63–1.66) | - |
| 10 µs | 4 | outside a transaction (M4) | 1 290.5 (1 284.0–1 297.0) | 367.0 (364.0–370.0) | 3.52× (3.51–3.53) | - |
| 10 µs | 4 | inside, window 0 | 1 283.0 (1 272.0–1 294.0) | 1 458.0 (1 450.0–1 466.0) | 0.88× (0.87–0.89) | - |
| 10 µs | 4 | inside, window 16 | 1 282.5 (1 282.0–1 283.0) | 416.5 (415.0–418.0) | 3.08× (3.07–3.09) | - |
| 10 µs | 8 | outside a transaction (M4) | 1 269.5 (1 267.0–1 272.0) | 194.0 (192.0–196.0) | 6.54× (6.49–6.60) | - |
| 10 µs | 8 | inside, window 0 | 1 271.5 (1 265.0–1 278.0) | 1 473.0 (1 467.0–1 479.0) | 0.86× | - |
| 10 µs | 8 | inside, window 16 | 1 271.5 (1 268.0–1 275.0) | 253.5 (253.0–254.0) | 5.01× (5.01–5.02) | - |
| 10 µs | 12 | outside a transaction (M4) | 1 273.5 (1 271.0–1 276.0) | 137.5 (137.0–138.0) | 9.26× (9.21–9.31) | - |
| 10 µs | 12 | inside, window 0 | 1 278.5 (1 278.0–1 279.0) | 1 464.5 (1 449.0–1 480.0) | 0.87× (0.86–0.88) | - |
| 10 µs | 12 | inside, window 16 | 1 301.5 (1 277.0–1 326.0) | 280.0 (279.0–281.0) | 4.64× (4.54–4.75) | - |
| 10 µs | 15 | outside a transaction (M4) | 1 272.5 (1 272.0–1 273.0) | 121.5 (120.0–123.0) | 10.47× (10.35–10.60) | - |
| 10 µs | 15 | inside, window 0 | 1 276.5 (1 262.0–1 291.0) | 1 578.0 (1 474.0–1 682.0) | 0.81× (0.75–0.88) | - |
| 10 µs | 15 | inside, window 16 | 1 281.0 (1 278.0–1 284.0) | 296.5 (288.0–305.0) | 4.33× (4.19–4.46) | - |
| 10 µs | 31 | outside a transaction (M4) | 1 267.0 | 70.5 (70.0–71.0) | 17.98× (17.85–18.10) | - |
| 10 µs | 31 | inside, window 0 | 1 264.5 (1 261.0–1 268.0) | 1 505.0 (1 476.0–1 534.0) | 0.84× (0.83–0.85) | - |
| 10 µs | 31 | inside, window 16 | 1 305.5 (1 295.0–1 316.0) | 310.5 (308.0–313.0) | 4.21× (4.14–4.27) | - |
| 10 µs | 63 | outside a transaction (M4) | 1 270.5 (1 268.0–1 273.0) | 51.0 (50.0–52.0) | 24.92× (24.48–25.36) | - |
| 10 µs | 63 | inside, window 0 | 1 282.5 (1 280.0–1 285.0) | 1 475.5 (1 471.0–1 480.0) | 0.86× (0.86–0.87) | - |
| 10 µs | 63 | inside, window 16 | 1 274.0 (1 269.0–1 279.0) | 319.0 | 4.00× (3.98–4.01) | - |
| 10 µs | 127 | outside a transaction (M4) | 1 273.0 (1 269.0–1 277.0) | 52.0 | 24.48× (24.40–24.56) | - |
| 10 µs | 127 | inside, window 0 | 1 279.0 (1 269.0–1 289.0) | 1 488.0 (1 479.0–1 497.0) | 0.86× | - |
| 10 µs | 127 | inside, window 16 | 1 286.0 (1 277.0–1 295.0) | 328.0 (324.0–332.0) | 3.92× (3.85–4.00) | - |
| 100 µs | 1 | outside a transaction (M4) | 1 247.5 (1 240.0–1 255.0) | 1 280.0 (1 276.0–1 284.0) | 0.97× (0.97–0.98) | 3.25 (2.90–3.60) |
| 100 µs | 1 | inside, window 0 | 1 245.0 (1 242.0–1 248.0) | 1 284.5 (1 283.0–1 286.0) | 0.97× | 3.95 (3.80–4.10) |
| 100 µs | 1 | inside, window 16 | 1 239.5 (1 235.0–1 244.0) | 1 312.5 (1 303.0–1 322.0) | 0.94× (0.94–0.95) | 7.30 (6.80–7.80) |
| 100 µs | 2 | outside a transaction (M4) | 1 257.5 (1 247.0–1 268.0) | 639.5 (639.0–640.0) | 1.96× (1.95–1.98) | - |
| 100 µs | 2 | inside, window 0 | 1 252.5 (1 251.0–1 254.0) | 1 328.5 (1 318.0–1 339.0) | 0.94× (0.94–0.95) | - |
| 100 µs | 2 | inside, window 16 | 1 256.0 (1 244.0–1 268.0) | 666.5 (666.0–667.0) | 1.89× (1.87–1.90) | - |
| 100 µs | 4 | outside a transaction (M4) | 1 250.5 (1 248.0–1 253.0) | 334.0 (330.0–338.0) | 3.75× (3.69–3.80) | - |
| 100 µs | 4 | inside, window 0 | 1 253.5 (1 252.0–1 255.0) | 1 336.0 (1 321.0–1 351.0) | 0.94× (0.93–0.95) | - |
| 100 µs | 4 | inside, window 16 | 1 248.5 (1 248.0–1 249.0) | 338.0 (336.0–340.0) | 3.70× (3.67–3.72) | - |
| 100 µs | 8 | outside a transaction (M4) | 1 252.5 (1 251.0–1 254.0) | 167.0 (165.0–169.0) | 7.50× (7.40–7.60) | - |
| 100 µs | 8 | inside, window 0 | 1 251.0 (1 245.0–1 257.0) | 1 353.5 (1 325.0–1 382.0) | 0.93× (0.90–0.95) | - |
| 100 µs | 8 | inside, window 16 | 1 256.5 (1 256.0–1 257.0) | 185.0 (175.0–195.0) | 6.81× (6.45–7.18) | - |
| 100 µs | 12 | outside a transaction (M4) | 1 258.5 (1 256.0–1 261.0) | 118.0 (117.0–119.0) | 10.67× (10.60–10.74) | - |
| 100 µs | 12 | inside, window 0 | 1 248.5 (1 237.0–1 260.0) | 1 323.0 (1 320.0–1 326.0) | 0.94× (0.94–0.95) | - |
| 100 µs | 12 | inside, window 16 | 1 261.0 (1 257.0–1 265.0) | 142.0 (139.0–145.0) | 8.88× (8.72–9.04) | - |
| 100 µs | 15 | outside a transaction (M4) | 1 255.5 (1 253.0–1 258.0) | 100.0 | 12.55× (12.53–12.58) | - |
| 100 µs | 15 | inside, window 0 | 1 267.5 (1 258.0–1 277.0) | 1 334.5 (1 332.0–1 337.0) | 0.95× (0.94–0.96) | - |
| 100 µs | 15 | inside, window 16 | 1 256.5 (1 253.0–1 260.0) | 123.0 (119.0–127.0) | 10.22× (9.92–10.53) | - |
| 100 µs | 31 | outside a transaction (M4) | 1 254.0 (1 253.0–1 255.0) | 54.5 (54.0–55.0) | 23.01× (22.82–23.20) | - |
| 100 µs | 31 | inside, window 0 | 1 252.0 (1 247.0–1 257.0) | 1 322.5 (1 321.0–1 324.0) | 0.94× (0.94–0.95) | - |
| 100 µs | 31 | inside, window 16 | 1 259.0 (1 253.0–1 265.0) | 120.0 (118.0–122.0) | 10.49× (10.37–10.62) | - |
| 100 µs | 63 | outside a transaction (M4) | 1 264.0 (1 244.0–1 284.0) | 41.0 (40.0–42.0) | 30.86× (29.62–32.10) | - |
| 100 µs | 63 | inside, window 0 | 1 257.5 (1 250.0–1 265.0) | 1 335.0 (1 330.0–1 340.0) | 0.94× (0.93–0.95) | - |
| 100 µs | 63 | inside, window 16 | 1 247.0 | 118.5 (118.0–119.0) | 10.53× (10.48–10.57) | - |
| 100 µs | 127 | outside a transaction (M4) | 1 289.5 (1 284.0–1 295.0) | 40.5 (40.0–41.0) | 31.85× (31.32–32.38) | - |
| 100 µs | 127 | inside, window 0 | 1 258.0 (1 255.0–1 261.0) | 1 395.5 (1 377.0–1 414.0) | 0.91× (0.89–0.92) | - |
| 100 µs | 127 | inside, window 16 | 1 266.5 (1 264.0–1 269.0) | 119.0 (118.0–120.0) | 10.64× (10.53–10.75) | - |

#### `sched_costs`

`sched_costs --runs 3 --only futures,subdivisions` at those counts:

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms | futures, ms | speed-up over the inline loop | µs of overhead per future, (futures − inline) / K |
|---:|---:|---|---:|---:|---:|---:|
| 10 µs | 100 000 (10 000) | reference | 1 298.5 (1 284.0–1 313.0) | 1 892.0 (1 887.0–1 897.0) | 0.69× (0.68–0.70) | 5.94 (5.74–6.13) |
| 10 µs | 100 000 (10 000) | 1 worker | 1 278.5 (1 278.0–1 279.0) | 1 840.5 (1 830.0–1 851.0) | 0.69× (0.69–0.70) | 5.62 (5.51–5.73) |
| 10 µs | 100 000 (10 000) | 2 workers | 1 264.0 (1 262.0–1 266.0) | 987.5 (985.0–990.0) | 1.28× (1.27–1.29) | - |
| 10 µs | 100 000 (10 000) | 4 workers | 1 274.0 | 562.0 (557.0–567.0) | 2.27× (2.25–2.29) | - |
| 10 µs | 100 000 (10 000) | 8 workers | 1 277.5 (1 272.0–1 283.0) | 589.0 (588.0–590.0) | 2.17× (2.16–2.18) | - |
| 10 µs | 100 000 (10 000) | 12 workers | 1 278.5 (1 276.0–1 281.0) | 699.5 (698.0–701.0) | 1.83× (1.82–1.84) | - |
| 10 µs | 100 000 (10 000) | 15 workers | 1 270.0 (1 266.0–1 274.0) | 713.0 (705.0–721.0) | 1.79× (1.77–1.80) | - |
| 10 µs | 100 000 (10 000) | 31 workers | 1 275.5 (1 275.0–1 276.0) | 718.5 (712.0–725.0) | 1.77× (1.76–1.79) | - |
| 10 µs | 100 000 (10 000) | 63 workers | 1 275.0 (1 265.0–1 285.0) | 725.0 (720.0–730.0) | 1.76× | - |
| 10 µs | 100 000 (10 000) | 127 workers | 1 276.5 (1 266.0–1 287.0) | 729.0 (727.0–731.0) | 1.75× (1.74–1.76) | - |
| 100 µs | 10 000 (10 000) | reference | 1 251.5 (1 245.0–1 258.0) | 1 348.0 (1 345.0–1 351.0) | 0.93× (0.92–0.94) | 9.65 (8.70–10.60) |
| 100 µs | 10 000 (10 000) | 1 worker | 1 255.0 (1 250.0–1 260.0) | 1 341.5 (1 328.0–1 355.0) | 0.94× (0.93–0.94) | 8.65 (7.80–9.50) |
| 100 µs | 10 000 (10 000) | 2 workers | 1 249.0 (1 245.0–1 253.0) | 673.0 (670.0–676.0) | 1.85× (1.85–1.86) | - |
| 100 µs | 10 000 (10 000) | 4 workers | 1 250.5 (1 248.0–1 253.0) | 342.5 (341.0–344.0) | 3.65× (3.63–3.67) | - |
| 100 µs | 10 000 (10 000) | 8 workers | 1 261.0 (1 244.0–1 278.0) | 181.5 (181.0–182.0) | 6.95× (6.84–7.06) | - |
| 100 µs | 10 000 (10 000) | 12 workers | 1 261.0 (1 258.0–1 264.0) | 130.0 (128.0–132.0) | 9.71× (9.58–9.83) | - |
| 100 µs | 10 000 (10 000) | 15 workers | 1 261.0 (1 254.0–1 268.0) | 113.0 (112.0–114.0) | 11.16× (11.12–11.20) | - |
| 100 µs | 10 000 (10 000) | 31 workers | 1 267.5 (1 266.0–1 269.0) | 84.5 (84.0–85.0) | 15.00× (14.93–15.07) | - |
| 100 µs | 10 000 (10 000) | 63 workers | 1 275.5 (1 248.0–1 303.0) | 86.5 (86.0–87.0) | 14.75× (14.34–15.15) | - |
| 100 µs | 10 000 (10 000) | 127 workers | 1 257.0 (1 255.0–1 259.0) | 86.0 | 14.62× (14.59–14.64) | - |
| 1 ms | 1 000 (1 000) | reference | 1 276.5 (1 273.0–1 280.0) | 1 328.0 (1 307.0–1 349.0) | 0.96× (0.95–0.97) | 51.50 (34.00–69.00) |
| 1 ms | 1 000 (1 000) | 1 worker | 1 274.5 (1 272.0–1 277.0) | 1 292.5 (1 282.0–1 303.0) | 0.98× (0.98–0.99) | 18.00 (10.00–26.00) |
| 1 ms | 1 000 (1 000) | 2 workers | 1 262.5 (1 262.0–1 263.0) | 645.5 (643.0–648.0) | 1.96× (1.95–1.96) | - |
| 1 ms | 1 000 (1 000) | 4 workers | 1 268.0 (1 263.0–1 273.0) | 329.0 (327.0–331.0) | 3.85× (3.85–3.86) | - |
| 1 ms | 1 000 (1 000) | 8 workers | 1 256.5 (1 256.0–1 257.0) | 169.0 | 7.44× (7.43–7.44) | - |
| 1 ms | 1 000 (1 000) | 12 workers | 1 274.0 (1 269.0–1 279.0) | 117.0 (115.0–119.0) | 10.89× (10.75–11.03) | - |
| 1 ms | 1 000 (1 000) | 15 workers | 1 261.0 | 99.5 (99.0–100.0) | 12.68× (12.61–12.74) | - |
| 1 ms | 1 000 (1 000) | 31 workers | 1 287.5 (1 278.0–1 297.0) | 51.0 | 25.24× (25.06–25.43) | - |
| 1 ms | 1 000 (1 000) | 63 workers | 1 270.0 (1 267.0–1 273.0) | 33.5 (33.0–34.0) | 37.91× (37.44–38.39) | - |
| 1 ms | 1 000 (1 000) | 127 workers | 1 269.0 (1 268.0–1 270.0) | 32.0 | 39.66× (39.62–39.69) | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms | µs per iteration | added over the bare block, µs |
|---|---|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50 000 | 8.0 | 0.16 | 0.00 |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50 000 | 302.5 (302.0–303.0) | 6.05 (6.04–6.06) | 5.89 (5.88–5.90) |
| `(Task execute: [ i ]) value` | reference | 50 000 | 219.0 | 4.38 | 4.22 |
| `([ i ] future) value` | reference | 50 000 | 180.5 (180.0–181.0) | 3.61 (3.60–3.62) | 3.45 (3.44–3.46) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50 000 | 463.0 (461.0–465.0) | 9.26 (9.22–9.30) | 9.10 (9.06–9.14) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20 000 | 111.0 | 5.55 | 5.39 |
| the bare block, `[ i ] value` | 1 worker | 50 000 | 8.0 | 0.16 | 0.00 |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50 000 | 282.5 (281.0–284.0) | 5.65 (5.62–5.68) | 5.49 (5.46–5.52) |
| `(Task execute: [ i ]) value` | 1 worker | 50 000 | 221.0 | 4.42 | 4.26 |
| `([ i ] future) value` | 1 worker | 50 000 | 183.0 | 3.66 | 3.50 |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50 000 | 459.5 (458.0–461.0) | 9.19 (9.16–9.22) | 9.03 (9.00–9.06) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20 000 | 106.0 | 5.30 | 5.14 |
| the bare block, `[ i ] value` | 15 workers | 50 000 | 8.0 | 0.16 | 0.00 |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50 000 | 405.5 (405.0–406.0) | 8.11 (8.10–8.12) | 7.95 (7.94–7.96) |
| `(Task execute: [ i ]) value` | 15 workers | 50 000 | 247.0 (244.0–250.0) | 4.94 (4.88–5.00) | 4.78 (4.72–4.84) |
| `([ i ] future) value` | 15 workers | 50 000 | 260.0 (258.0–262.0) | 5.20 (5.16–5.24) | 5.04 (5.00–5.08) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50 000 | 532.5 (527.0–538.0) | 10.65 (10.54–10.76) | 10.49 (10.38–10.60) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20 000 | 111.0 (110.0–112.0) | 5.55 (5.50–5.60) | 5.39 (5.34–5.44) |

**fresh subdivisions and the tables' write lock (E.4 f): G.5's program with compute-only and with
allocating callbacks, through `manytalk run`**

| workers | compute-only: inline, ms | elapsed, ms | speed-up | allocating: inline, ms | elapsed, ms | speed-up | allocating / compute-only speed-up |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1 278.5 (1 277.0–1 280.0) | 1 379.0 (1 376.0–1 382.0) | 0.93× (0.92–0.93) | 1 407.5 (1 405.0–1 410.0) | 1 555.0 (1 552.0–1 558.0) | 0.91× (0.90–0.91) | 97.6 % (96.9–98.3) |
| 2 | 1 283.5 (1 283.0–1 284.0) | 709.0 (706.0–712.0) | 1.81× (1.80–1.82) | 1 419.5 (1 418.0–1 421.0) | 797.0 | 1.78× | 98.3 % (97.8–98.9) |
| 4 | 1 265.0 (1 263.0–1 267.0) | 363.5 (360.0–367.0) | 3.48× (3.45–3.51) | 1 409.0 (1 400.0–1 418.0) | 405.5 (405.0–406.0) | 3.48× (3.45–3.50) | 99.8 % (98.3–101.4) |
| 8 | 1 272.0 | 196.0 (193.0–199.0) | 6.49× (6.39–6.59) | 1 408.5 (1 396.0–1 421.0) | 211.5 (210.0–213.0) | 6.66× (6.65–6.67) | 102.6 % (101.2–104.0) |
| 12 | 1 291.5 (1 291.0–1 292.0) | 139.5 (139.0–140.0) | 9.25× (9.22–9.29) | 1 414.0 (1 413.0–1 415.0) | 163.0 (159.0–167.0) | 8.68× (8.46–8.90) | 93.8 % (91.0–96.5) |
| 15 | 1 274.0 (1 266.0–1 282.0) | 121.0 (119.0–123.0) | 10.53× (10.29–10.77) | 1 408.5 (1 407.0–1 410.0) | 143.0 (141.0–145.0) | 9.85× (9.70–10.00) | 93.5 % (92.8–94.3) |
| 31 | 1 284.5 (1 265.0–1 304.0) | 69.5 (69.0–70.0) | 18.48× (18.07–18.90) | 1 412.5 (1 407.0–1 418.0) | 83.0 | 17.02× (16.95–17.08) | 92.1 % (90.4–93.8) |
| 63 | 1 274.0 (1 266.0–1 282.0) | 49.0 | 26.00× (25.84–26.16) | 1 417.0 (1 414.0–1 420.0) | 104.5 (104.0–105.0) | 13.56× (13.52–13.60) | 52.2 % (51.7–52.6) |
| 127 | 1 284.0 (1 278.0–1 290.0) | 52.0 | 24.70× (24.58–24.81) | 1 402.5 (1 398.0–1 407.0) | 118.0 (115.0–121.0) | 11.89× (11.63–12.16) | 48.2 % (46.9–49.5) |

_Every row: build: this build._

#### `gc_costs`

`gc_costs --runs 3 --only rate` at those counts:

**garbage collection (§29.1): collections against the aggregate allocation rate, allocating
callbacks and futures, through `manytalk run`**

| bodies (10 µs, 16 Arrays of 16 slots each) | workers | elapsed, ms | collections | collections per second | allocated, MB/s | collections per second per MB/s | pauses' share of the operation |
|---|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks (`parallelCollect:`) | 1 worker | 2 029.0 (1 996.0–2 062.0) | 7 | 3.45 (3.39–3.51) | 108.3 (106.6–110.1) | 0.032 | 2.7 % (2.6–2.7) |
| allocating futures (batches of 10 000) | 1 worker | 2 472.5 (2 463.0–2 482.0) | 8 | 3.24 (3.22–3.25) | 88.8 (88.5–89.2) | 0.036 | 2.3 % |
| allocating callbacks (`parallelCollect:`) | 2 workers | 1 041.5 (1 041.0–1 042.0) | 7 | 6.72 | 211.0 (210.9–211.1) | 0.032 | 5.2 % (5.2–5.3) |
| allocating futures (batches of 10 000) | 2 workers | 1 323.0 (1 313.0–1 333.0) | 8 | 6.04 (6.00–6.09) | 166.1 (164.8–167.3) | 0.036 | 4.3 % |
| allocating callbacks (`parallelCollect:`) | 4 workers | 560.5 (559.0–562.0) | 7 | 12.49 (12.46–12.52) | 392.1 (391.0–393.1) | 0.032 | 10.1 % (9.9–10.3) |
| allocating futures (batches of 10 000) | 4 workers | 750.5 (749.0–752.0) | 8 | 10.66 (10.64–10.68) | 292.8 (292.2–293.4) | 0.036 | 7.8 % (7.8–7.9) |
| allocating callbacks (`parallelCollect:`) | 8 workers | 306.5 (304.0–309.0) | 6 (5–6) | 17.96 (16.18–19.74) | 717.0 (711.1–722.8) | 0.025 (0.023–0.027) | 14.4 % (13.2–15.6) |
| allocating futures (batches of 10 000) | 8 workers | 654.5 (650.0–659.0) | 8 | 12.23 (12.14–12.31) | 335.7 (333.4–338.0) | 0.036 | 9.2 % (9.0–9.4) |
| allocating callbacks (`parallelCollect:`) | 12 workers | 225.0 (224.0–226.0) | 4 | 17.78 (17.70–17.86) | 976.5 (972.2–980.9) | 0.018 | 15.8 % |
| allocating futures (batches of 10 000) | 12 workers | 791.5 (787.0–796.0) | 8 | 10.11 (10.05–10.17) | 277.6 (276.0–279.2) | 0.036 | 8.6 % (8.4–8.7) |
| allocating callbacks (`parallelCollect:`) | 15 workers | 199.0 | 4 | 20.10 | 1 104.2 | 0.018 | 18.8 % (18.6–18.9) |
| allocating futures (batches of 10 000) | 15 workers | 812.0 (809.0–815.0) | 8 | 9.86 (9.82–9.89) | 270.6 (269.6–271.6) | 0.036 | 8.2 % (8.1–8.4) |
| allocating callbacks (`parallelCollect:`) | 31 workers | 121.0 | 3 | 24.79 | 1 815.9 | 0.014 | 25.9 % (25.4–26.4) |
| allocating futures (batches of 10 000) | 31 workers | 821.0 (820.0–822.0) | 8 | 9.75 (9.73–9.76) | 267.6 (267.3–268.0) | 0.036 | 8.1 % |
| allocating callbacks (`parallelCollect:`) | 63 workers | 133.0 (132.0–134.0) | 3 | 22.56 (22.39–22.73) | 1 652.2 (1 639.8–1 664.6) | 0.014 | 25.2 % (24.1–26.4) |
| allocating futures (batches of 10 000) | 63 workers | 832.0 (831.0–833.0) | 8 | 9.62 (9.60–9.63) | 264.1 (263.8–264.4) | 0.036 | 8.2 % (8.0–8.3) |
| allocating callbacks (`parallelCollect:`) | 127 workers | 156.0 | 3 | 19.23 | 1 408.5 | 0.014 | 30.4 % (30.3–30.4) |
| allocating futures (batches of 10 000) | 127 workers | 849.0 | 8 | 9.42 | 258.8 | 0.036 | 8.4 % (8.2–8.7) |

#### `level0_costs`

`level0_costs --runs 3 --only kernels` at those counts:

**the win (ADR-022 G.1 `kernels`, G.5 rule i): the n-way kernel of independent pure sends, the flag
on against the flag off, through `manytalk run`**

| method | `MAY_SPECULATE` | `NO_RECEIVER_READ` | `HAS_LOOP` | sends | the send, at first |
|---|---|---|---|---:|---|
| `Level0Bench class >> f1:` (an Integer body) | yes | yes | yes | 0 | `MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends) |
| `Level0Bench >> f2:` (a Float body), on an ordinary receiver | yes | yes | yes | 1 | `MAY_SPECULATE`, admitted, a candidate (H.2: a loop or four sends) |
| `Level0Bench >> kernel4` (four sends; `^ last := …`) | no | no | no | 4 | rejected by the summary (a managed store) |

| body | n | receiver | repetitions | executor | flag off, ms | flag on, ms | **speed-up**, off / on | attempts | accepted | helped | waited | suppressed |
|---:|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 2 | class | 50 000 | reference | 1 693.5 (1 693.0–1 694.0) | 1 700.0 (1 691.0–1 709.0) | 0.99×** (0.99–1.00) | 318 | 318 | 179 | 0 | 4 092 |
| 10 µs | 2 | class | 50 000 | 1 worker | 1 682.0 (1 681.0–1 683.0) | 1 709.5 (1 705.0–1 714.0) | 0.98×** (0.98–0.99) | 103 | 103 | 89 | 0 | 4 092 |
| 10 µs | 2 | class | 50 000 | 2 workers | 1 683.0 (1 682.0–1 684.0) | 1 695.0 (1 693.0–1 697.0) | **0.99×** | 506 (438–574) | 506 (438–574) | 186 (162–209) | 318 (273–363) | 2 114 (2 094–2 135) |
| 10 µs | 2 | class | 50 000 | 4 workers | 1 687.0 (1 672.0–1 702.0) | 1 693.5 (1 688.0–1 699.0) | 0.99×** (0.99–1.00) | 316 (292–339) | 316 (292–339) | 128 (109–148) | 186 (183–188) | 4 248 (4 131–4 364) |
| 10 µs | 2 | class | 50 000 | 8 workers | 1 716.5 (1 711.0–1 722.0) | 1 719.5 (1 713.0–1 726.0) | **1.00×** | 516 (481–552) | 516 (481–552) | 172 (148–197) | 312 (273–351) | 4 346 (4 181–4 512) |
| 10 µs | 2 | class | 50 000 | 12 workers | 1 689.5 (1 683.0–1 696.0) | 1 705.5 (1 704.0–1 707.0) | 0.99×** (0.99–1.00) | 766 (683–848) | 766 (683–848) | 198 (195–201) | 576 (479–674) | 4 735 (4 255–5 215) |
| 10 µs | 2 | class | 50 000 | 15 workers | 1 683.0 | 1 700.0 (1 689.0–1 711.0) | 0.99×** (0.98–1.00) | 882 (873–890) | 882 (873–890) | 192 (190–195) | 640 (608–672) | 4 229 (4 213–4 245) |
| 10 µs | 2 | class | 50 000 | 31 workers | 1 685.0 (1 683.0–1 687.0) | 1 719.5 (1 715.0–1 724.0) | **0.98×** | 1 894 (1 678–2 110) | 1 894 (1 678–2 110) | 488 (326–650) | 1 332 (1 224–1 441) | 9 340 (5 361–13 320) |
| 10 µs | 2 | class | 50 000 | 63 workers | 1 698.0 (1 685.0–1 711.0) | 1 728.5 (1 709.0–1 748.0) | 0.98×** (0.96–1.00) | 4 069 (3 737–4 401) | 4 069 (3 737–4 401) | 834 (615–1 053) | 2 969 (2 652–3 286) | 8 074 (5 652–10 497) |
| 10 µs | 2 | class | 50 000 | 127 workers | 1 696.0 (1 691.0–1 701.0) | 1 733.5 (1 726.0–1 741.0) | **0.98×** | 18 324 (16 031–20 618) | 18 324 (16 031–20 618) | 2 058 (1 827–2 289) | 15 746 (13 791–17 700) | 35 166 (30 400–39 931) |
| 10 µs | 2 | instance | 50 000 | reference | 1 687.0 (1 683.0–1 691.0) | 1 706.5 (1 705.0–1 708.0) | **0.99×** | 318 | 318 | 179 | 0 | 4 092 |
| 10 µs | 2 | instance | 50 000 | 1 worker | 1 673.5 (1 670.0–1 677.0) | 1 699.0 (1 689.0–1 709.0) | 0.98×** (0.98–0.99) | 103 | 103 | 89 | 0 | 4 092 |
| 10 µs | 2 | instance | 50 000 | 2 workers | 1 687.5 (1 684.0–1 691.0) | 1 695.0 (1 685.0–1 705.0) | 0.99×** (0.99–1.00) | 409 (364–454) | 409 (364–454) | 153 (139–167) | 250 (215–285) | 2 092 (2 090–2 093) |
| 10 µs | 2 | instance | 50 000 | 4 workers | 1 672.5 (1 669.0–1 676.0) | 1 682.0 (1 681.0–1 683.0) | 0.99×** (0.99–1.00) | 286 (247–326) | 286 (247–326) | 138 (115–160) | 148 (131–166) | 4 222 (4 142–4 302) |
| 10 µs | 2 | instance | 50 000 | 8 workers | 1 677.5 (1 677.0–1 678.0) | 1 687.5 (1 684.0–1 691.0) | 0.99×** (0.99–1.00) | 430 (344–516) | 430 (344–516) | 170 (131–209) | 259 (213–305) | 4 318 (4 148–4 487) |
| 10 µs | 2 | instance | 50 000 | 12 workers | 1 678.0 (1 676.0–1 680.0) | 1 700.0 (1 696.0–1 704.0) | **0.99×** | 478 (437–518) | 478 (437–518) | 146 (136–156) | 331 (310–352) | 4 166 (4 158–4 173) |
| 10 µs | 2 | instance | 50 000 | 15 workers | 1 691.0 (1 676.0–1 706.0) | 1 692.5 (1 688.0–1 697.0) | 1.00×** (0.99–1.01) | 821 (752–890) | 821 (752–890) | 212 (199–225) | 559 (548–570) | 4 273 (4 257–4 289) |
| 10 µs | 2 | instance | 50 000 | 31 workers | 1 697.0 (1 686.0–1 708.0) | 1 705.0 (1 696.0–1 714.0) | 0.99×** (0.98–1.01) | 2 355 (1 538–3 172) | 2 355 (1 538–3 172) | 362 (339–385) | 1 930 (1 146–2 715) | 4 934 (4 390–5 477) |
| 10 µs | 2 | instance | 50 000 | 63 workers | 1 689.5 (1 681.0–1 698.0) | 1 700.0 (1 694.0–1 706.0) | 0.99×** (0.99–1.00) | 3 976 (2 955–4 997) | 3 976 (2 955–4 997) | 871 (667–1 075) | 2 886 (2 260–3 513) | 8 092 (5 627–10 558) |
| 10 µs | 2 | instance | 50 000 | 127 workers | 1 697.5 (1 680.0–1 715.0) | 1 708.5 (1 691.0–1 726.0) | **0.99×** | 31 489 (17 558–45 420) | 31 489 (17 558–45 420) | 2 008 (1 846–2 170) | 29 613 (15 778–43 448) | 44 766 (35 830–53 701) |
| 10 µs | 4 | class | 25 000 | reference | 1 730.0 (1 723.0–1 737.0) | 1 683.0 (1 680.0–1 686.0) | **1.03×** | 2 481 | 2 481 | 756 | 0 | 8 184 |
| 10 µs | 4 | class | 25 000 | 1 worker | 1 700.0 (1 697.0–1 703.0) | 1 680.5 (1 679.0–1 682.0) | **1.01×** | 298 | 298 | 179 | 0 | 8 184 |
| 10 µs | 4 | class | 25 000 | 2 workers | 1 671.5 (1 666.0–1 677.0) | 1 683.5 (1 680.0–1 687.0) | **0.99×** | 4 778 (2 126–7 429) | 4 778 (2 126–7 429) | 355 (251–459) | 2 994 (1 182–4 806) | 5 906 (4 419–7 392) |
| 10 µs | 4 | class | 25 000 | 4 workers | 1 677.0 (1 674.0–1 680.0) | 754.5 (754.0–755.0) | 2.23×** (2.22–2.23) | 99 988 (99 986–99 990) | 99 988 (99 986–99 990) | 43 (40–46) | 71 458 (71 372–71 545) | 12 (10–14) |
| 10 µs | 4 | class | 25 000 | 8 workers | 1 694.0 (1 684.0–1 704.0) | 876.5 (872.0–881.0) | 1.93×** (1.91–1.95) | 100 000 | 100 000 | 22 | 67 388 (67 254–67 522) | 0 |
| 10 µs | 4 | class | 25 000 | 12 workers | 1 732.0 (1 723.0–1 741.0) | 976.0 (946.0–1 006.0) | 1.77×** (1.73–1.82) | 100 000 | 100 000 | 21 | 68 044 (68 018–68 071) | 0 |
| 10 µs | 4 | class | 25 000 | 15 workers | 1 681.5 (1 681.0–1 682.0) | 939.0 (937.0–941.0) | **1.79×** | 100 000 | 100 000 | 24 (22–26) | 67 570 (67 309–67 830) | 0 |
| 10 µs | 4 | class | 25 000 | 31 workers | 1 709.0 (1 700.0–1 718.0) | 970.5 (953.0–988.0) | 1.76×** (1.74–1.78) | 100 000 | 100 000 | 22 (19–24) | 68 036 (67 887–68 184) | 0 |
| 10 µs | 4 | class | 25 000 | 63 workers | 1 685.5 (1 676.0–1 695.0) | 982.0 (976.0–988.0) | 1.72×** (1.70–1.74) | 100 000 | 100 000 | 12 (10–13) | 68 314 (68 078–68 550) | 0 |
| 10 µs | 4 | class | 25 000 | 127 workers | 1 684.0 (1 681.0–1 687.0) | 986.0 (973.0–999.0) | 1.71×** (1.69–1.73) | 100 000 | 100 000 | 8 (5–10) | 68 496 (68 431–68 560) | 0 |
| 10 µs | 4 | instance | 25 000 | reference | 1 694.0 (1 687.0–1 701.0) | 1 685.0 (1 681.0–1 689.0) | 1.00×** (1.00–1.01) | 2 481 | 2 481 | 756 | 0 | 8 184 |
| 10 µs | 4 | instance | 25 000 | 1 worker | 1 684.5 (1 680.0–1 689.0) | 1 673.0 (1 670.0–1 676.0) | **1.01×** | 298 | 298 | 179 | 0 | 8 184 |
| 10 µs | 4 | instance | 25 000 | 2 workers | 1 681.0 (1 667.0–1 695.0) | 1 676.5 (1 671.0–1 682.0) | 1.00×** (0.99–1.01) | 2 359 (2 309–2 409) | 2 359 (2 309–2 409) | 304 (261–347) | 1 240 (1 143–1 336) | 9 374 (8 370–10 378) |
| 10 µs | 4 | instance | 25 000 | 4 workers | 1 667.5 (1 662.0–1 673.0) | 749.0 (746.0–752.0) | 2.23×** (2.22–2.23) | 99 995 (99 994–99 996) | 99 995 (99 994–99 996) | 39 (38–40) | 71 394 (71 002–71 787) | 5 (4–6) |
| 10 µs | 4 | instance | 25 000 | 8 workers | 1 706.5 (1 692.0–1 721.0) | 872.5 (864.0–881.0) | 1.96×** (1.95–1.96) | 100 000 | 100 000 | 26 (25–27) | 67 570 (67 477–67 662) | 0 |
| 10 µs | 4 | instance | 25 000 | 12 workers | 1 691.0 (1 684.0–1 698.0) | 937.5 (927.0–948.0) | 1.81×** (1.78–1.83) | 100 000 | 100 000 | 23 (20–26) | 67 830 (67 497–68 163) | 0 |
| 10 µs | 4 | instance | 25 000 | 15 workers | 1 664.5 (1 664.0–1 665.0) | 964.0 (941.0–987.0) | 1.73×** (1.69–1.77) | 100 000 | 100 000 | 29 (24–34) | 67 636 (67 512–67 761) | 0 |
| 10 µs | 4 | instance | 25 000 | 31 workers | 1 692.0 (1 687.0–1 697.0) | 957.0 (944.0–970.0) | 1.77×** (1.75–1.79) | 100 000 | 100 000 | 15 | 67 994 (67 938–68 051) | 0 |
| 10 µs | 4 | instance | 25 000 | 63 workers | 1 681.5 (1 677.0–1 686.0) | 989.0 (971.0–1 007.0) | 1.71×** (1.67–1.74) | 100 000 | 100 000 | 13 (10–16) | 68 648 (68 495–68 802) | 0 |
| 10 µs | 4 | instance | 25 000 | 127 workers | 1 679.0 (1 670.0–1 688.0) | 978.5 (955.0–1 002.0) | 1.72×** (1.67–1.77) | 100 000 | 100 000 | 8 (6–9) | 68 188 (68 085–68 291) | 0 |
| 10 µs | 8 | class | 12 500 | reference | 1 673.0 (1 671.0–1 675.0) | 1 850.0 (1 848.0–1 852.0) | **0.90×** | 68 177 | 68 177 | 5 445 | 0 | 6 158 |
| 10 µs | 8 | class | 12 500 | 1 worker | 1 658.5 (1 657.0–1 660.0) | 1 682.5 (1 674.0–1 691.0) | 0.98×** (0.98–0.99) | 1 034 | 1 034 | 363 | 0 | 16 368 |
| 10 µs | 8 | class | 12 500 | 2 workers | 1 673.5 (1 667.0–1 680.0) | 1 422.5 (1 370.0–1 475.0) | 1.18×** (1.14–1.22) | 59 340 (59 301–59 378) | 59 340 (59 301–59 378) | 372 (308–436) | 20 670 (20 588–20 753) | 11 444 (11 095–11 792) |
| 10 µs | 8 | class | 12 500 | 4 workers | 1 665.0 (1 663.0–1 667.0) | 816.5 (799.0–834.0) | 2.04×** (1.99–2.09) | 90 124 (89 206–91 041) | 90 124 (89 206–91 041) | 12 (4–19) | 44 336 (41 841–46 830) | 7 523 (5 808–9 238) |
| 10 µs | 8 | class | 12 500 | 8 workers | 1 657.0 (1 656.0–1 658.0) | 549.0 (524.0–574.0) | 3.03×** (2.89–3.16) | 100 000 | 100 000 | 8 (7–8) | 47 808 (47 540–48 077) | 0 |
| 10 µs | 8 | class | 12 500 | 12 workers | 1 658.5 (1 654.0–1 663.0) | 716.5 (692.0–741.0) | 2.31×** (2.23–2.40) | 100 000 | 100 000 | 8 | 46 076 (46 071–46 080) | 0 |
| 10 µs | 8 | class | 12 500 | 15 workers | 1 667.0 (1 653.0–1 681.0) | 769.0 (767.0–771.0) | 2.17×** (2.16–2.18) | 100 000 | 100 000 | 8 (5–11) | 45 568 (45 286–45 849) | 0 |
| 10 µs | 8 | class | 12 500 | 31 workers | 1 669.0 | 758.0 (748.0–768.0) | 2.20×** (2.17–2.23) | 100 000 | 100 000 | 8 (7–8) | 45 488 (45 211–45 765) | 0 |
| 10 µs | 8 | class | 12 500 | 63 workers | 1 673.5 (1 666.0–1 681.0) | 791.5 (750.0–833.0) | 2.12×** (2.00–2.24) | 100 000 | 100 000 | 4 (3–5) | 45 070 (44 859–45 281) | 0 |
| 10 µs | 8 | class | 12 500 | 127 workers | 1 689.0 (1 682.0–1 696.0) | 801.0 (774.0–828.0) | 2.11×** (2.03–2.19) | 100 000 | 100 000 | 2 (1–2) | 44 912 (44 101–45 723) | 0 |
| 10 µs | 8 | instance | 12 500 | reference | 1 683.5 (1 683.0–1 684.0) | 1 839.5 (1 838.0–1 841.0) | 0.92×** (0.91–0.92) | 68 177 | 68 177 | 5 445 | 0 | 6 158 |
| 10 µs | 8 | instance | 12 500 | 1 worker | 1 688.0 (1 684.0–1 692.0) | 1 680.0 (1 675.0–1 685.0) | 1.00×** (1.00–1.01) | 1 034 | 1 034 | 363 | 0 | 16 368 |
| 10 µs | 8 | instance | 12 500 | 2 workers | 1 659.5 (1 650.0–1 669.0) | 1 363.5 (1 361.0–1 366.0) | 1.21×** (1.21–1.22) | 59 646 (59 174–60 119) | 59 646 (59 174–60 119) | 526 (463–589) | 20 738 (19 921–21 555) | 10 638 (9 781–11 496) |
| 10 µs | 8 | instance | 12 500 | 4 workers | 1 666.5 (1 665.0–1 668.0) | 818.0 (808.0–828.0) | 2.04×** (2.01–2.06) | 89 811 (89 210–90 412) | 89 811 (89 210–90 412) | 22 (19–24) | 45 334 (44 493–46 175) | 8 017 (7 857–8 177) |
| 10 µs | 8 | instance | 12 500 | 8 workers | 1 653.0 (1 649.0–1 657.0) | 575.5 (554.0–597.0) | 2.88×** (2.78–2.98) | 100 000 | 100 000 | 8 (5–11) | 47 012 (46 672–47 353) | 0 |
| 10 µs | 8 | instance | 12 500 | 12 workers | 1 677.5 (1 671.0–1 684.0) | 728.0 (688.0–768.0) | 2.31×** (2.19–2.43) | 100 000 | 100 000 | 6 (4–7) | 46 448 (46 016–46 879) | 0 |
| 10 µs | 8 | instance | 12 500 | 15 workers | 1 664.5 (1 662.0–1 667.0) | 748.0 (738.0–758.0) | 2.22×** (2.19–2.26) | 100 000 | 100 000 | 4 (3–6) | 45 880 (45 720–46 039) | 0 |
| 10 µs | 8 | instance | 12 500 | 31 workers | 1 659.5 (1 659.0–1 660.0) | 738.5 (735.0–742.0) | 2.25×** (2.24–2.26) | 100 000 | 100 000 | 6 (4–7) | 45 356 (45 240–45 471) | 0 |
| 10 µs | 8 | instance | 12 500 | 63 workers | 1 669.0 (1 666.0–1 672.0) | 748.0 (743.0–753.0) | 2.23×** (2.22–2.24) | 100 000 | 100 000 | 3 (2–4) | 45 436 (44 694–46 179) | 0 |
| 10 µs | 8 | instance | 12 500 | 127 workers | 1 674.5 (1 664.0–1 685.0) | 773.0 (761.0–785.0) | 2.17×** (2.12–2.21) | 100 000 | 100 000 | 2 (1–2) | 44 721 (43 643–45 799) | 0 |
| 100 µs | 2 | class | 5 000 | reference | 1 564.0 (1 561.0–1 567.0) | 1 577.0 (1 576.0–1 578.0) | **0.99×** | 102 | 102 | 92 | 0 | 4 092 |
| 100 µs | 2 | class | 5 000 | 1 worker | 1 562.0 (1 550.0–1 574.0) | 1 570.5 (1 568.0–1 573.0) | 0.99×** (0.99–1.00) | 102 | 102 | 89 | 0 | 4 092 |
| 100 µs | 2 | class | 5 000 | 2 workers | 1 550.5 (1 543.0–1 558.0) | 1 009.5 (997.0–1 022.0) | 1.54×** (1.52–1.55) | 10 000 | 10 000 | 4 018 (4 011–4 024) | 5 968 (5 964–5 973) | 0 |
| 100 µs | 2 | class | 5 000 | 4 workers | 1 547.0 (1 546.0–1 548.0) | 1 006.5 (1 004.0–1 009.0) | 1.54×** (1.53–1.54) | 10 000 | 10 000 | 148 (132–163) | 9 843 (9 825–9 861) | 0 |
| 100 µs | 2 | class | 5 000 | 8 workers | 1 542.5 (1 538.0–1 547.0) | 1 016.5 (1 009.0–1 024.0) | 1.52×** (1.51–1.52) | 10 000 | 10 000 | 242 (237–246) | 9 750 (9 748–9 752) | 0 |
| 100 µs | 2 | class | 5 000 | 12 workers | 1 555.0 (1 554.0–1 556.0) | 1 013.0 (1 012.0–1 014.0) | 1.54×** (1.53–1.54) | 10 000 | 10 000 | 235 (228–242) | 9 758 (9 750–9 767) | 0 |
| 100 µs | 2 | class | 5 000 | 15 workers | 1 553.5 (1 548.0–1 559.0) | 1 008.0 (1 005.0–1 011.0) | **1.54×** | 10 000 | 10 000 | 242 | 9 742 (9 737–9 748) | 0 |
| 100 µs | 2 | class | 5 000 | 31 workers | 1 550.5 (1 547.0–1 554.0) | 1 032.5 (1 024.0–1 041.0) | 1.50×** (1.49–1.51) | 10 000 | 10 000 | 247 (226–268) | 9 723 (9 678–9 768) | 0 |
| 100 µs | 2 | class | 5 000 | 63 workers | 1 553.5 (1 548.0–1 559.0) | 1 038.0 (1 029.0–1 047.0) | 1.50×** (1.48–1.52) | 10 000 | 10 000 | 238 (236–241) | 9 738 (9 733–9 742) | 0 |
| 100 µs | 2 | class | 5 000 | 127 workers | 1 571.0 (1 568.0–1 574.0) | 1 036.0 (1 034.0–1 038.0) | 1.52×** (1.51–1.52) | 10 000 | 10 000 | 256 (241–271) | 9 722 (9 704–9 740) | 0 |
| 100 µs | 2 | instance | 5 000 | reference | 1 558.5 (1 554.0–1 563.0) | 1 563.0 (1 559.0–1 567.0) | **1.00×** | 102 | 102 | 92 | 0 | 4 092 |
| 100 µs | 2 | instance | 5 000 | 1 worker | 1 553.0 (1 552.0–1 554.0) | 1 562.5 (1 557.0–1 568.0) | 0.99×** (0.99–1.00) | 102 | 102 | 89 | 0 | 4 092 |
| 100 µs | 2 | instance | 5 000 | 2 workers | 1 548.0 (1 545.0–1 551.0) | 1 059.5 (1 006.0–1 113.0) | 1.46×** (1.39–1.54) | 10 000 | 10 000 | 4 242 (4 088–4 396) | 5 746 (5 591–5 901) | 0 |
| 100 µs | 2 | instance | 5 000 | 4 workers | 1 548.0 (1 547.0–1 549.0) | 1 108.0 (1 106.0–1 110.0) | **1.40×** | 10 000 | 10 000 | 220 (189–250) | 9 776 (9 747–9 804) | 0 |
| 100 µs | 2 | instance | 5 000 | 8 workers | 1 551.5 (1 549.0–1 554.0) | 1 114.0 (1 112.0–1 116.0) | **1.39×** | 10 000 | 10 000 | 288 (287–289) | 9 707 (9 706–9 708) | 0 |
| 100 µs | 2 | instance | 5 000 | 12 workers | 1 555.0 | 1 020.5 (1 014.0–1 027.0) | 1.52×** (1.51–1.53) | 10 000 | 10 000 | 242 (204–280) | 9 752 (9 715–9 788) | 0 |
| 100 µs | 2 | instance | 5 000 | 15 workers | 1 550.0 (1 549.0–1 551.0) | 1 091.0 (1 062.0–1 120.0) | 1.42×** (1.38–1.46) | 10 000 | 10 000 | 260 (247–272) | 9 698 (9 648–9 748) | 0 |
| 100 µs | 2 | instance | 5 000 | 31 workers | 1 551.5 (1 543.0–1 560.0) | 1 144.0 (1 033.0–1 255.0) | 1.36×** (1.24–1.49) | 10 000 | 10 000 | 315 (286–344) | 9 676 (9 656–9 695) | 0 |
| 100 µs | 2 | instance | 5 000 | 63 workers | 1 607.5 (1 607.0–1 608.0) | 1 042.5 (1 033.0–1 052.0) | 1.54×** (1.53–1.56) | 10 000 | 10 000 | 251 (235–267) | 9 726 (9 714–9 737) | 0 |
| 100 µs | 2 | instance | 5 000 | 127 workers | 1 556.5 (1 552.0–1 561.0) | 1 053.5 (1 049.0–1 058.0) | 1.48×** (1.47–1.49) | 10 000 | 10 000 | 247 (233–261) | 9 721 (9 718–9 724) | 0 |
| 100 µs | 4 | class | 2 500 | reference | 1 559.0 (1 555.0–1 563.0) | 1 590.0 (1 588.0–1 592.0) | **0.98×** | 2 645 | 2 645 | 138 | 0 | 6 138 |
| 100 µs | 4 | class | 2 500 | 1 worker | 1 558.5 (1 549.0–1 568.0) | 1 559.0 (1 553.0–1 565.0) | **1.00×** | 363 | 363 | 244 | 0 | 8 184 |
| 100 µs | 4 | class | 2 500 | 2 workers | 1 559.5 (1 547.0–1 572.0) | 907.0 (874.0–940.0) | 1.72×** (1.67–1.77) | 10 000 | 10 000 | 2 846 (2 630–3 063) | 3 768 (3 428–4 108) | 0 |
| 100 µs | 4 | class | 2 500 | 4 workers | 1 547.0 (1 546.0–1 548.0) | 526.0 (522.0–530.0) | 2.95×** (2.92–2.97) | 10 000 | 10 000 | 11 (10–12) | 6 282 (6 267–6 298) | 0 |
| 100 µs | 4 | class | 2 500 | 8 workers | 1 559.0 (1 552.0–1 566.0) | 539.5 (539.0–540.0) | 2.89×** (2.87–2.91) | 10 000 | 10 000 | 1 | 6 588 (6 557–6 620) | 0 |
| 100 µs | 4 | class | 2 500 | 12 workers | 1 553.5 (1 547.0–1 560.0) | 535.5 (534.0–537.0) | 2.90×** (2.88–2.92) | 10 000 | 10 000 | 2 (1–3) | 6 882 (6 861–6 903) | 0 |
| 100 µs | 4 | class | 2 500 | 15 workers | 1 553.0 (1 546.0–1 560.0) | 538.5 (530.0–547.0) | 2.88×** (2.83–2.94) | 10 000 | 10 000 | 2 (1–3) | 6 742 (6 680–6 805) | 0 |
| 100 µs | 4 | class | 2 500 | 31 workers | 1 551.5 (1 550.0–1 553.0) | 566.5 (555.0–578.0) | 2.74×** (2.68–2.80) | 10 000 | 10 000 | 3 (1–5) | 6 824 (6 733–6 916) | 0 |
| 100 µs | 4 | class | 2 500 | 63 workers | 1 569.5 (1 561.0–1 578.0) | 548.0 (547.0–549.0) | 2.86×** (2.84–2.88) | 10 000 | 10 000 | 1 (0–2) | 6 792 (6 706–6 877) | 0 |
| 100 µs | 4 | class | 2 500 | 127 workers | 1 565.0 (1 562.0–1 568.0) | 559.0 (557.0–561.0) | 2.80×** (2.78–2.82) | 10 000 | 10 000 | 2 (1–2) | 6 848 (6 789–6 906) | 0 |
| 100 µs | 4 | instance | 2 500 | reference | 1 556.5 (1 554.0–1 559.0) | 1 593.5 (1 592.0–1 595.0) | **0.98×** | 2 645 | 2 645 | 138 | 0 | 6 138 |
| 100 µs | 4 | instance | 2 500 | 1 worker | 1 546.5 (1 540.0–1 553.0) | 1 566.0 (1 556.0–1 576.0) | 0.99×** (0.98–1.00) | 363 | 363 | 244 | 0 | 8 184 |
| 100 µs | 4 | instance | 2 500 | 2 workers | 1 555.0 (1 554.0–1 556.0) | 885.5 (878.0–893.0) | 1.75×** (1.74–1.77) | 10 000 | 10 000 | 3 003 (2 746–3 260) | 3 081 (3 050–3 112) | 0 |
| 100 µs | 4 | instance | 2 500 | 4 workers | 1 557.5 (1 553.0–1 562.0) | 523.0 (522.0–524.0) | 2.98×** (2.96–2.99) | 10 000 | 10 000 | 10 (9–11) | 6 152 (6 087–6 217) | 0 |
| 100 µs | 4 | instance | 2 500 | 8 workers | 1 558.5 (1 550.0–1 567.0) | 539.0 (538.0–540.0) | 2.89×** (2.88–2.90) | 10 000 | 10 000 | 2 (1–3) | 6 537 (6 507–6 567) | 0 |
| 100 µs | 4 | instance | 2 500 | 12 workers | 1 553.0 (1 547.0–1 559.0) | 533.0 (531.0–535.0) | 2.92×** (2.89–2.94) | 10 000 | 10 000 | 1 (0–2) | 6 826 (6 744–6 909) | 0 |
| 100 µs | 4 | instance | 2 500 | 15 workers | 1 561.5 (1 551.0–1 572.0) | 554.0 (535.0–573.0) | 2.83×** (2.71–2.94) | 10 000 | 10 000 | 2 (2–3) | 6 906 (6 819–6 993) | 0 |
| 100 µs | 4 | instance | 2 500 | 31 workers | 1 554.5 (1 551.0–1 558.0) | 578.0 (554.0–602.0) | 2.70×** (2.58–2.81) | 10 000 | 10 000 | 3 (2–4) | 6 887 (6 789–6 985) | 0 |
| 100 µs | 4 | instance | 2 500 | 63 workers | 1 568.5 (1 563.0–1 574.0) | 546.0 (538.0–554.0) | 2.88×** (2.82–2.93) | 10 000 | 10 000 | 2 (2–3) | 6 796 (6 748–6 844) | 0 |
| 100 µs | 4 | instance | 2 500 | 127 workers | 1 566.0 (1 561.0–1 571.0) | 569.5 (567.0–572.0) | **2.75×** | 10 000 | 10 000 | 3 | 6 850 (6 776–6 925) | 0 |
| 100 µs | 8 | class | 1 250 | reference | 1 565.5 (1 564.0–1 567.0) | 1 625.0 (1 622.0–1 628.0) | 0.96×** (0.96–0.97) | 5 541 | 5 541 | 230 | 0 | 4 459 |
| 100 µs | 8 | class | 1 250 | 1 worker | 1 562.5 (1 561.0–1 564.0) | 1 582.5 (1 575.0–1 590.0) | 0.98×** (0.98–0.99) | 1 048 | 1 048 | 628 | 0 | 8 952 |
| 100 µs | 8 | class | 1 250 | 2 workers | 1 550.0 (1 549.0–1 551.0) | 863.5 (855.0–872.0) | 1.79×** (1.78–1.81) | 10 000 | 10 000 | 3 357 (3 104–3 610) | 2 980 (2 928–3 031) | 0 |
| 100 µs | 8 | class | 1 250 | 4 workers | 1 550.5 (1 546.0–1 555.0) | 465.0 (463.0–467.0) | 3.33×** (3.33–3.34) | 10 000 | 10 000 | 630 (627–632) | 5 532 (5 482–5 583) | 0 |
| 100 µs | 8 | class | 1 250 | 8 workers | 1 555.5 (1 551.0–1 560.0) | 311.5 (306.0–317.0) | 5.00×** (4.92–5.07) | 10 000 | 10 000 | 0 | 4 346 (4 324–4 369) | 0 |
| 100 µs | 8 | class | 1 250 | 12 workers | 1 553.5 (1 551.0–1 556.0) | 347.5 (346.0–349.0) | 4.47×** (4.44–4.50) | 10 000 | 10 000 | 2 (1–2) | 4 907 (4 877–4 937) | 0 |
| 100 µs | 8 | class | 1 250 | 15 workers | 1 566.5 (1 561.0–1 572.0) | 356.5 (349.0–364.0) | 4.39×** (4.29–4.50) | 10 000 | 10 000 | 0 (0–1) | 4 840 (4 815–4 866) | 0 |
| 100 µs | 8 | class | 1 250 | 31 workers | 1 547.5 (1 545.0–1 550.0) | 372.5 (371.0–374.0) | 4.15×** (4.14–4.16) | 10 000 | 10 000 | 0 (0–1) | 4 850 (4 798–4 903) | 0 |
| 100 µs | 8 | class | 1 250 | 63 workers | 1 600.5 (1 597.0–1 604.0) | 371.0 (368.0–374.0) | 4.31×** (4.29–4.34) | 10 000 | 10 000 | 2 (1–2) | 4 874 (4 854–4 895) | 0 |
| 100 µs | 8 | class | 1 250 | 127 workers | 1 558.0 (1 557.0–1 559.0) | 376.5 (374.0–379.0) | 4.13×** (4.11–4.16) | 10 000 | 10 000 | 2 (0–4) | 4 842 (4 837–4 848) | 0 |
| 100 µs | 8 | instance | 1 250 | reference | 1 564.5 (1 561.0–1 568.0) | 1 619.5 (1 617.0–1 622.0) | **0.97×** | 5 541 | 5 541 | 230 | 0 | 4 459 |
| 100 µs | 8 | instance | 1 250 | 1 worker | 1 549.0 (1 546.0–1 552.0) | 1 585.0 (1 576.0–1 594.0) | 0.97×** (0.97–0.98) | 1 048 | 1 048 | 628 | 0 | 8 952 |
| 100 µs | 8 | instance | 1 250 | 2 workers | 1 543.0 (1 542.0–1 544.0) | 857.5 (856.0–859.0) | **1.80×** | 10 000 | 10 000 | 2 988 (2 941–3 034) | 3 314 (3 262–3 365) | 0 |
| 100 µs | 8 | instance | 1 250 | 4 workers | 1 552.0 (1 551.0–1 553.0) | 466.0 (462.0–470.0) | 3.33×** (3.30–3.36) | 10 000 | 10 000 | 621 (582–660) | 5 578 (5 549–5 606) | 0 |
| 100 µs | 8 | instance | 1 250 | 8 workers | 1 548.5 (1 547.0–1 550.0) | 308.5 (308.0–309.0) | **5.02×** | 10 000 | 10 000 | 0 | 4 406 (4 355–4 456) | 0 |
| 100 µs | 8 | instance | 1 250 | 12 workers | 1 570.5 (1 554.0–1 587.0) | 334.5 (331.0–338.0) | 4.70×** (4.69–4.70) | 10 000 | 10 000 | 0 (0–1) | 4 903 (4 886–4 920) | 0 |
| 100 µs | 8 | instance | 1 250 | 15 workers | 1 563.5 (1 547.0–1 580.0) | 354.0 (352.0–356.0) | 4.42×** (4.39–4.44) | 10 000 | 10 000 | 1 | 4 786 (4 778–4 795) | 0 |
| 100 µs | 8 | instance | 1 250 | 31 workers | 1 552.0 (1 549.0–1 555.0) | 365.0 (359.0–371.0) | 4.25×** (4.18–4.33) | 10 000 | 10 000 | 2 (0–3) | 4 874 (4 840–4 907) | 0 |
| 100 µs | 8 | instance | 1 250 | 63 workers | 1 561.0 (1 546.0–1 576.0) | 366.0 (362.0–370.0) | 4.26×** (4.18–4.35) | 10 000 | 10 000 | 1 | 4 900 (4 892–4 908) | 0 |
| 100 µs | 8 | instance | 1 250 | 127 workers | 1 566.0 (1 558.0–1 574.0) | 371.5 (371.0–372.0) | 4.21×** (4.19–4.24) | 10 000 | 10 000 | 2 (0–3) | 4 912 (4 870–4 953) | 0 |
| 1 000 µs | 2 | class | 500 | reference | 1 559.5 (1 559.0–1 560.0) | 1 575.0 (1 571.0–1 579.0) | **0.99×** | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | class | 500 | 1 worker | 1 572.5 (1 569.0–1 576.0) | 1 558.0 (1 557.0–1 559.0) | **1.01×** | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | class | 500 | 2 workers | 1 541.0 (1 537.0–1 545.0) | 961.0 (957.0–965.0) | 1.60×** (1.60–1.61) | 1 000 | 1 000 | 244 (177–312) | 756 (688–823) | 0 |
| 1 000 µs | 2 | class | 500 | 4 workers | 1 546.0 (1 545.0–1 547.0) | 959.0 (958.0–960.0) | **1.61×** | 1 000 | 1 000 | 50 (44–55) | 951 (946–956) | 0 |
| 1 000 µs | 2 | class | 500 | 8 workers | 1 549.5 (1 543.0–1 556.0) | 968.5 (966.0–971.0) | 1.60×** (1.59–1.61) | 1 000 | 1 000 | 81 (79–83) | 918 (915–921) | 0 |
| 1 000 µs | 2 | class | 500 | 12 workers | 1 548.0 (1 541.0–1 555.0) | 962.5 (958.0–967.0) | **1.61×** | 1 000 | 1 000 | 87 (82–92) | 910 (904–917) | 0 |
| 1 000 µs | 2 | class | 500 | 15 workers | 1 545.5 (1 536.0–1 555.0) | 964.0 (963.0–965.0) | 1.60×** (1.59–1.61) | 1 000 | 1 000 | 88 (86–91) | 912 (909–914) | 0 |
| 1 000 µs | 2 | class | 500 | 31 workers | 1 548.5 (1 547.0–1 550.0) | 976.0 (975.0–977.0) | 1.58×** (1.58–1.59) | 1 000 | 1 000 | 104 (101–108) | 896 (892–899) | 0 |
| 1 000 µs | 2 | class | 500 | 63 workers | 1 586.0 (1 581.0–1 591.0) | 988.0 (977.0–999.0) | 1.60×** (1.58–1.63) | 1 000 | 1 000 | 84 (78–89) | 914 (909–920) | 0 |
| 1 000 µs | 2 | class | 500 | 127 workers | 1 556.5 (1 548.0–1 565.0) | 1 002.0 (998.0–1 006.0) | 1.56×** (1.54–1.57) | 1 000 | 1 000 | 100 (95–104) | 899 (893–905) | 0 |
| 1 000 µs | 2 | instance | 500 | reference | 1 561.0 | 1 569.0 (1 568.0–1 570.0) | 0.99×** (0.99–1.00) | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | instance | 500 | 1 worker | 1 550.5 (1 539.0–1 562.0) | 1 565.5 (1 556.0–1 575.0) | **0.99×** | 78 | 78 | 65 | 0 | 922 |
| 1 000 µs | 2 | instance | 500 | 2 workers | 1 548.0 | 956.5 (953.0–960.0) | 1.62×** (1.61–1.62) | 1 000 | 1 000 | 344 (337–351) | 656 (649–663) | 0 |
| 1 000 µs | 2 | instance | 500 | 4 workers | 1 575.0 (1 558.0–1 592.0) | 957.5 (954.0–961.0) | 1.65×** (1.63–1.66) | 1 000 | 1 000 | 67 (63–71) | 933 (929–937) | 0 |
| 1 000 µs | 2 | instance | 500 | 8 workers | 1 549.0 | 959.5 (958.0–961.0) | 1.62×** (1.61–1.62) | 1 000 | 1 000 | 84 (62–105) | 917 (896–938) | 0 |
| 1 000 µs | 2 | instance | 500 | 12 workers | 1 558.0 (1 556.0–1 560.0) | 966.5 (965.0–968.0) | 1.62×** (1.61–1.62) | 1 000 | 1 000 | 90 (76–103) | 907 (893–921) | 0 |
| 1 000 µs | 2 | instance | 500 | 15 workers | 1 555.0 (1 552.0–1 558.0) | 961.0 (960.0–962.0) | 1.62×** (1.61–1.62) | 1 000 | 1 000 | 95 (71–119) | 905 (881–929) | 0 |
| 1 000 µs | 2 | instance | 500 | 31 workers | 1 552.0 (1 551.0–1 553.0) | 1 114.0 (1 015.0–1 213.0) | 1.41×** (1.28–1.53) | 1 000 | 1 000 | 108 (105–111) | 892 (890–895) | 0 |
| 1 000 µs | 2 | instance | 500 | 63 workers | 1 603.0 (1 601.0–1 605.0) | 990.5 (988.0–993.0) | 1.62×** (1.61–1.62) | 1 000 | 1 000 | 92 (84–101) | 908 (899–916) | 0 |
| 1 000 µs | 2 | instance | 500 | 127 workers | 1 580.0 (1 553.0–1 607.0) | 1 008.0 (1 007.0–1 009.0) | 1.56×** (1.54–1.59) | 1 000 | 1 000 | 110 (107–114) | 888 (884–893) | 0 |
| 1 000 µs | 4 | class | 250 | reference | 1 556.0 (1 553.0–1 559.0) | 1 591.0 (1 590.0–1 592.0) | **0.98×** | 347 | 347 | 84 | 0 | 653 |
| 1 000 µs | 4 | class | 250 | 1 worker | 1 561.5 (1 554.0–1 569.0) | 1 574.5 (1 573.0–1 576.0) | 0.99×** (0.99–1.00) | 248 | 248 | 162 | 0 | 752 |
| 1 000 µs | 4 | class | 250 | 2 workers | 1 554.5 (1 553.0–1 556.0) | 869.0 (867.0–871.0) | **1.79×** | 1 000 | 1 000 | 292 (287–296) | 268 (247–288) | 0 |
| 1 000 µs | 4 | class | 250 | 4 workers | 1 543.0 (1 542.0–1 544.0) | 497.0 | 3.10×** (3.10–3.11) | 1 000 | 1 000 | 2 | 612 (608–616) | 0 |
| 1 000 µs | 4 | class | 250 | 8 workers | 1 544.0 (1 538.0–1 550.0) | 511.5 (507.0–516.0) | 3.02×** (2.98–3.06) | 1 000 | 1 000 | 0 | 633 (605–661) | 0 |
| 1 000 µs | 4 | class | 250 | 12 workers | 1 544.5 (1 541.0–1 548.0) | 516.5 (508.0–525.0) | 2.99×** (2.95–3.03) | 1 000 | 1 000 | 0 (0–1) | 624 (619–629) | 0 |
| 1 000 µs | 4 | class | 250 | 15 workers | 1 548.5 (1 546.0–1 551.0) | 536.5 (534.0–539.0) | 2.88×** (2.87–2.90) | 1 000 | 1 000 | 0 (0–1) | 612 (601–623) | 0 |
| 1 000 µs | 4 | class | 250 | 31 workers | 1 547.0 (1 541.0–1 553.0) | 534.5 (531.0–538.0) | 2.90×** (2.89–2.90) | 1 000 | 1 000 | 0 (0–1) | 638 (633–642) | 0 |
| 1 000 µs | 4 | class | 250 | 63 workers | 1 555.0 | 530.5 (519.0–542.0) | 2.94×** (2.87–3.00) | 1 000 | 1 000 | 0 (0–1) | 619 (614–624) | 0 |
| 1 000 µs | 4 | class | 250 | 127 workers | 1 561.0 (1 556.0–1 566.0) | 534.5 (534.0–535.0) | 2.92×** (2.91–2.93) | 1 000 | 1 000 | 1 | 610 (599–621) | 0 |
| 1 000 µs | 4 | instance | 250 | reference | 1 556.0 (1 552.0–1 560.0) | 1 585.0 (1 573.0–1 597.0) | 0.98×** (0.97–0.99) | 347 | 347 | 84 | 0 | 653 |
| 1 000 µs | 4 | instance | 250 | 1 worker | 1 547.0 (1 542.0–1 552.0) | 1 581.0 | **0.98×** | 248 | 248 | 162 | 0 | 752 |
| 1 000 µs | 4 | instance | 250 | 2 workers | 1 555.5 (1 554.0–1 557.0) | 868.0 (867.0–869.0) | **1.79×** | 1 000 | 1 000 | 292 (282–302) | 264 (254–273) | 0 |
| 1 000 µs | 4 | instance | 250 | 4 workers | 1 544.5 (1 543.0–1 546.0) | 496.0 (492.0–500.0) | 3.12×** (3.09–3.14) | 1 000 | 1 000 | 2 (1–2) | 602 (598–607) | 0 |
| 1 000 µs | 4 | instance | 250 | 8 workers | 1 540.0 (1 536.0–1 544.0) | 522.5 (504.0–541.0) | 2.95×** (2.85–3.05) | 1 000 | 1 000 | 0 (0–1) | 630 (624–636) | 0 |
| 1 000 µs | 4 | instance | 250 | 12 workers | 1 545.5 (1 541.0–1 550.0) | 506.5 (504.0–509.0) | 3.05×** (3.05–3.06) | 1 000 | 1 000 | 1 | 616 (595–638) | 0 |
| 1 000 µs | 4 | instance | 250 | 15 workers | 1 542.5 (1 536.0–1 549.0) | 518.5 (505.0–532.0) | 2.98×** (2.89–3.07) | 1 000 | 1 000 | 0 (0–1) | 610 (607–614) | 0 |
| 1 000 µs | 4 | instance | 250 | 31 workers | 1 541.5 (1 537.0–1 546.0) | 519.0 (518.0–520.0) | 2.97×** (2.96–2.98) | 1 000 | 1 000 | 2 (1–2) | 636 (624–648) | 0 |
| 1 000 µs | 4 | instance | 250 | 63 workers | 1 569.5 (1 567.0–1 572.0) | 552.0 (519.0–585.0) | 2.85×** (2.69–3.02) | 1 000 | 1 000 | 0 | 616 (614–619) | 0 |
| 1 000 µs | 4 | instance | 250 | 127 workers | 1 566.5 (1 562.0–1 571.0) | 528.0 (522.0–534.0) | 2.96×** (2.94–2.99) | 1 000 | 1 000 | 1 | 625 (621–629) | 0 |
| 1 000 µs | 8 | class | 125 | reference | 1 556.0 (1 555.0–1 557.0) | 1 612.5 (1 602.0–1 623.0) | 0.96×** (0.96–0.97) | 506 | 506 | 118 | 0 | 494 |
| 1 000 µs | 8 | class | 125 | 1 worker | 1 542.5 (1 542.0–1 543.0) | 1 599.5 (1 599.0–1 600.0) | **0.96×** | 678 | 678 | 370 | 0 | 322 |
| 1 000 µs | 8 | class | 125 | 2 workers | 1 549.5 (1 549.0–1 550.0) | 844.5 (844.0–845.0) | 1.83×** (1.83–1.84) | 1 000 | 1 000 | 186 (182–191) | 347 (343–351) | 0 |
| 1 000 µs | 8 | class | 125 | 4 workers | 1 586.0 (1 578.0–1 594.0) | 452.5 (451.0–454.0) | 3.50×** (3.50–3.51) | 1 000 | 1 000 | 85 (81–89) | 486 (485–487) | 0 |
| 1 000 µs | 8 | class | 125 | 8 workers | 1 556.5 (1 556.0–1 557.0) | 273.5 (266.0–281.0) | 5.70×** (5.54–5.85) | 1 000 | 1 000 | 0 | 401 (397–405) | 0 |
| 1 000 µs | 8 | class | 125 | 12 workers | 1 545.5 (1 543.0–1 548.0) | 278.0 (275.0–281.0) | 5.56×** (5.51–5.61) | 1 000 | 1 000 | 0 | 438 (433–442) | 0 |
| 1 000 µs | 8 | class | 125 | 15 workers | 1 577.0 (1 575.0–1 579.0) | 276.0 (268.0–284.0) | 5.72×** (5.56–5.88) | 1 000 | 1 000 | 0 | 417 (415–419) | 0 |
| 1 000 µs | 8 | class | 125 | 31 workers | 1 560.5 (1 557.0–1 564.0) | 284.0 (278.0–290.0) | 5.49×** (5.39–5.60) | 1 000 | 1 000 | 0 | 413 (400–426) | 0 |
| 1 000 µs | 8 | class | 125 | 63 workers | 1 569.5 (1 564.0–1 575.0) | 290.0 (289.0–291.0) | 5.41×** (5.37–5.45) | 1 000 | 1 000 | 0 | 422 (417–426) | 0 |
| 1 000 µs | 8 | class | 125 | 127 workers | 1 560.0 (1 559.0–1 561.0) | 296.0 (291.0–301.0) | 5.28×** (5.19–5.36) | 1 000 | 1 000 | 0 | 416 | 0 |
| 1 000 µs | 8 | instance | 125 | reference | 1 558.0 (1 556.0–1 560.0) | 1 862.0 (1 859.0–1 865.0) | **0.84×** | 506 | 506 | 118 | 0 | 494 |
| 1 000 µs | 8 | instance | 125 | 1 worker | 1 548.5 (1 539.0–1 558.0) | 1 607.5 (1 603.0–1 612.0) | 0.96×** (0.96–0.97) | 678 | 678 | 370 | 0 | 322 |
| 1 000 µs | 8 | instance | 125 | 2 workers | 1 557.0 (1 549.0–1 565.0) | 847.5 (847.0–848.0) | 1.84×** (1.83–1.85) | 1 000 | 1 000 | 203 (183–223) | 342 (329–354) | 0 |
| 1 000 µs | 8 | instance | 125 | 4 workers | 1 549.0 (1 541.0–1 557.0) | 453.0 (451.0–455.0) | **3.42×** | 1 000 | 1 000 | 76 (75–77) | 502 (500–505) | 0 |
| 1 000 µs | 8 | instance | 125 | 8 workers | 1 556.0 (1 547.0–1 565.0) | 279.0 (277.0–281.0) | 5.58×** (5.51–5.65) | 1 000 | 1 000 | 0 | 400 (399–401) | 0 |
| 1 000 µs | 8 | instance | 125 | 12 workers | 1 541.5 (1 541.0–1 542.0) | 273.5 (270.0–277.0) | 5.64×** (5.57–5.71) | 1 000 | 1 000 | 0 | 424 (423–425) | 0 |
| 1 000 µs | 8 | instance | 125 | 15 workers | 1 556.5 (1 556.0–1 557.0) | 276.0 (271.0–281.0) | 5.64×** (5.54–5.75) | 1 000 | 1 000 | 0 | 430 (426–434) | 0 |
| 1 000 µs | 8 | instance | 125 | 31 workers | 1 559.0 (1 556.0–1 562.0) | 277.0 (270.0–284.0) | 5.63×** (5.50–5.76) | 1 000 | 1 000 | 0 | 424 (407–441) | 0 |
| 1 000 µs | 8 | instance | 125 | 63 workers | 1 554.5 (1 553.0–1 556.0) | 283.5 (281.0–286.0) | 5.49×** (5.44–5.53) | 1 000 | 1 000 | 0 | 425 (424–426) | 0 |
| 1 000 µs | 8 | instance | 125 | 127 workers | 1 579.0 (1 578.0–1 580.0) | 284.5 (278.0–291.0) | 5.55×** (5.42–5.68) | 1 000 | 1 000 | 0 | 412 (405–419) | 0 |

_Every row: environment, bytes: 0; build: this build._

### V3, the tick: `timer-period` against the default (ADR-025 C.1 V3; Found 3)

V3's two builds (`v3\b0` the default, `v3\b1` with `timer-period`: `timeBeginPeriod(1)` for the
process's life) alternating run by run, five rounds, one session (H07): `platform_costs --only
timer`, `sched_costs --only futures --workers 15`, and the suites at 15 and at 63 workers. Each cell
the median over the rounds of its configuration, the rounds' range beside it.

**the timer (ADR-025 B.2 `timer`): the overshoot of timed waits of 1, 2 and 10 ms, and 200 sleeps of
1 ms through `manytalk run`**

| wait | asked, ms | waits | overshoot µs: minimum: default | overshoot µs: minimum: timer-period | median (range of the runs' medians): default | median (range of the runs' medians): timer-period | 90th percentile: default | 90th percentile: timer-period | 99th percentile: default | 99th percentile: timer-period | maximum: default | maximum: timer-period | early returns: default | early returns: timer-period |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `thread::sleep` | 1 | 200 | 25.0 (21.4–450.7) | 35.1 (17.2–193.7) | 518.8 (516.3–520.0) | 517.8 (514.6–519.0) | 555.7 (546.4–561.7) | 551.8 (541.3–555.7) | 647.2 (593.4–736.7) | 595.0 (586.3–602.0) | 788.0 (695.5–1 062.7) | 700.5 (631.2–968.9) | 0 (0–0) | 0 (0–0) |
| `thread::sleep` | 2 | 100 | 10.5 (8.2–40.8) | 11.0 (8.0–15.4) | 502.0 (358.4–505.9) | 502.7 (498.2–505.6) | 516.1 (512.2–536.8) | 518.6 (512.0–530.4) | 583.1 (562.7–643.1) | 566.3 (564.0–576.4) | 630.6 (578.1–702.2) | 588.5 (572.5–940.3) | 0 (0–0) | 0 (0–0) |
| `thread::sleep` | 10 | 40 | 19.8 (11.8–27.4) | 17.2 (13.2–30.3) | 494.3 (393.0–499.3) | 417.0 (350.7–493.3) | 512.2 (510.5–514.3) | 508.8 (502.4–511.7) | 525.0 (517.5–575.1) | 555.7 (528.5–662.9) | 525.0 (517.5–575.1) | 555.7 (528.5–662.9) | 0 (0–0) | 0 (0–0) |
| `thread::park_timeout` | 1 | 200 | 10 515.3 (1 846.3–12 250.5) | -302.0 (-907.1–-121.4) | 14 959.6 (14 801.0–14 989.2) | 34.5 (11.8–66.3) | 15 025.3 (15 014.6–15 035.2) | 1 003.5 (1 000.6–1 005.2) | 15 151.1 (15 063.2–15 480.1) | 1 024.5 (1 009.3–1 066.3) | 15 523.0 (15 081.0–15 557.7) | 1 211.7 (1 108.4–1 526.9) | 0 (0–0) | 42 (35–54) |
| `thread::park_timeout` | 2 | 100 | 9 453.5 (4 568.5–12 984.2) | -520.5 (-917.8–-9.0) | 13 958.3 (13 790.0–13 989.9) | 110.0 (7.6–223.5) | 14 040.2 (14 020.4–14 044.0) | 1 003.3 (1 001.8–1 006.1) | 14 121.6 (14 093.2–14 151.6) | 1 025.7 (1 010.5–1 121.7) | 14 201.7 (14 130.4–14 387.9) | 1 082.9 (1 012.3–1 504.2) | 0 (0–0) | 23 (21–26) |
| `thread::park_timeout` | 10 | 40 | 4 874.6 (3 618.4–4 993.4) | -90.9 (-352.1–-10.3) | 5 963.8 (5 858.2–5 971.4) | 258.1 (5.8–512.5) | 6 045.0 (6 025.6–6 067.3) | 997.8 (995.4–1 000.2) | 11 638.1 (6 473.9–14 535.7) | 1 006.8 (1 002.5–1 508.0) | 11 638.1 (6 473.9–14 535.7) | 1 006.8 (1 002.5–1 508.0) | 0 (0–0) | 6 (2–10) |
| `Condvar::wait_timeout` | 1 | 200 | 4 409.7 (-816.5–10 878.5) | -390.0 (-965.7–-196.0) | 14 982.1 (14 719.2–14 987.3) | 26.6 (6.4–38.3) | 15 031.1 (15 013.9–15 062.6) | 1 002.4 (1 000.9–1 006.7) | 15 135.9 (15 086.9–15 167.1) | 1 053.7 (1 013.3–1 105.2) | 15 238.7 (15 091.3–15 444.9) | 1 134.2 (1 022.2–1 541.4) | 0 (0–1) | 48 (46–51) |
| `Condvar::wait_timeout` | 2 | 100 | 12 838.3 (12 731.7–12 962.8) | -125.1 (-719.3–-70.6) | 13 973.8 (13 636.0–13 982.5) | 73.3 (13.6–485.1) | 14 030.8 (14 025.8–14 036.6) | 1 004.0 (1 000.1–1 005.3) | 14 171.1 (14 109.2–14 521.3) | 1 068.8 (1 008.1–1 145.2) | 14 709.4 (14 185.6–15 091.6) | 1 232.2 (1 008.3–1 505.8) | 0 (0–0) | 21 (18–25) |
| `Condvar::wait_timeout` | 10 | 40 | 2 832.1 (1 192.6–5 087.6) | -19.7 (-737.8–-6.8) | 5 992.0 (5 561.8–6 001.1) | 492.5 (141.6–840.9) | 6 021.4 (6 020.3–6 022.1) | 1 001.3 (997.1–1 002.1) | 6 507.7 (6 087.0–15 412.3) | 1 015.3 (1 004.6–1 121.3) | 6 507.7 (6 087.0–15 412.3) | 1 015.3 (1 004.6–1 121.3) | 0 (0–0) | 5 (3–10) |

| `SystemClock sleepMillis: 1` × 200 | executor | ms, median (range): default | ms, median (range): timer-period | ms per sleep: default | ms per sleep: timer-period | overshoot per sleep, µs: default | overshoot per sleep, µs: timer-period |
|---|---|---:|---:|---:|---:|---:|---:|
| N2.1's probe | reference | 3 150.0 (3 128.0–3 163.0) | 493.0 (484.0–497.0) | 15.750 (15.640–15.815) | 2.465 (2.420–2.485) | 14 750.0 (14 640.0–14 815.0) | 1 465.0 (1 420.0–1 485.0) |
| N2.1's probe | 1 worker | 3 153.0 (3 131.0–3 164.0) | 483.0 (481.0–500.0) | 15.765 (15.655–15.820) | 2.415 (2.405–2.500) | 14 765.0 (14 655.0–14 820.0) | 1 415.0 (1 405.0–1 500.0) |

_rounds: default 5, timer-period 5_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: default | inline loop, ms: timer-period | futures, ms: default | futures, ms: timer-period | speed-up over the inline loop: default | speed-up over the inline loop: timer-period | µs of overhead per future, (futures − inline) / K: default | µs of overhead per future, (futures − inline) / K: timer-period |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 298.0 (1 282.0–1 304.0) | 1 286.0 (1 276.0–1 292.0) | 1 890.0 (1 887.0–1 907.0) | 1 891.0 (1 883.0–1 905.0) | 0.68× (0.68–0.69) | 0.68× (0.67–0.68) | 6.02 (5.92–6.08) | 6.09 (5.97–6.29) |
| 10 µs | 100000 (10000) | 15 workers | 1 287.0 (1 271.0–1 301.0) | 1 311.0 (1 291.0–1 338.0) | 706.0 (702.0–710.0) | 718.0 (716.0–720.0) | 1.83× (1.81–1.83) | 1.83× (1.79–1.86) | - | - |
| 100 µs | 10000 (10000) | reference | 1 264.0 (1 259.0–1 296.0) | 1 260.0 (1 252.0–1 266.0) | 1 368.0 (1 342.0–1 374.0) | 1 345.0 (1 338.0–1 346.0) | 0.93× (0.92–0.94) | 0.94× (0.93–0.94) | 9.20 (7.80–10.80) | 8.20 (7.90–9.40) |
| 100 µs | 10000 (10000) | 15 workers | 1 255.0 (1 236.0–1 286.0) | 1 272.0 (1 267.0–1 302.0) | 112.0 (110.0–114.0) | 113.0 (111.0–116.0) | 11.24× (10.84–11.38) | 11.26× (11.09–11.42) | - | - |
| 1 ms | 1000 (1000) | reference | 1 273.0 (1 263.0–1 278.0) | 1 275.0 (1 254.0–1 279.0) | 1 307.0 (1 290.0–1 311.0) | 1 302.0 (1 291.0–1 328.0) | 0.97× (0.97–0.98) | 0.97× (0.96–0.98) | 34.00 (24.00–41.00) | 37.00 (21.00–49.00) |
| 1 ms | 1000 (1000) | 15 workers | 1 268.0 (1 244.0–1 296.0) | 1 293.0 (1 271.0–1 331.0) | 99.0 (98.0–100.0) | 99.0 (99.0–103.0) | 12.76× (12.69–13.09) | 12.97× (12.58–13.31) | - | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: default | ms: timer-period | µs per iteration: default | µs per iteration: timer-period | added over the bare block, µs: default | added over the bare block, µs: timer-period |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–9.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 304.0 (302.0–317.0) | 303.0 (301.0–312.0) | 6.08 (6.04–6.34) | 6.06 (6.02–6.24) | 5.92 (5.88–6.18) | 5.90 (5.86–6.08) |
| `(Task execute: [ i ]) value` | reference | 50000 | 217.0 (217.0–221.0) | 216.0 (215.0–225.0) | 4.34 (4.34–4.42) | 4.32 (4.30–4.50) | 4.18 (4.18–4.26) | 4.14 (4.14–4.34) |
| `([ i ] future) value` | reference | 50000 | 179.0 (178.0–179.0) | 179.0 (177.0–185.0) | 3.58 (3.56–3.58) | 3.58 (3.54–3.70) | 3.42 (3.40–3.42) | 3.42 (3.36–3.54) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 466.0 (457.0–470.0) | 462.0 (456.0–463.0) | 9.32 (9.14–9.40) | 9.24 (9.12–9.26) | 9.16 (8.98–9.24) | 9.08 (8.96–9.10) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 110.0 (110.0–113.0) | 112.0 (109.0–112.0) | 5.50 (5.50–5.65) | 5.60 (5.45–5.60) | 5.34 (5.34–5.49) | 5.44 (5.27–5.44) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 283.0 (280.0–285.0) | 278.0 (273.0–281.0) | 5.66 (5.60–5.70) | 5.56 (5.46–5.62) | 5.50 (5.44–5.54) | 5.40 (5.30–5.46) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 221.0 (220.0–223.0) | 220.0 (220.0–226.0) | 4.42 (4.40–4.46) | 4.40 (4.40–4.52) | 4.26 (4.24–4.30) | 4.24 (4.24–4.36) |
| `([ i ] future) value` | 1 worker | 50000 | 182.0 (181.0–183.0) | 181.0 (181.0–181.0) | 3.64 (3.62–3.66) | 3.62 (3.62–3.62) | 3.48 (3.46–3.50) | 3.46 (3.46–3.46) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 459.0 (456.0–468.0) | 459.0 (456.0–471.0) | 9.18 (9.12–9.36) | 9.18 (9.12–9.42) | 9.02 (8.96–9.20) | 9.02 (8.96–9.26) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 106.0 (105.0–111.0) | 104.0 (103.0–111.0) | 5.30 (5.25–5.55) | 5.20 (5.15–5.55) | 5.14 (5.09–5.39) | 5.04 (4.99–5.39) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (7.0–8.0) | 8.0 (8.0–8.0) | 0.16 (0.14–0.16) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 399.0 (389.0–424.0) | 395.0 (392.0–405.0) | 7.98 (7.78–8.48) | 7.90 (7.84–8.10) | 7.82 (7.62–8.32) | 7.74 (7.68–7.94) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 260.0 (240.0–264.0) | 252.0 (244.0–257.0) | 5.20 (4.80–5.28) | 5.04 (4.88–5.14) | 5.04 (4.66–5.12) | 4.88 (4.72–4.98) |
| `([ i ] future) value` | 15 workers | 50000 | 259.0 (249.0–260.0) | 251.0 (249.0–260.0) | 5.18 (4.98–5.20) | 5.02 (4.98–5.20) | 5.02 (4.82–5.04) | 4.86 (4.82–5.04) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 536.0 (507.0–640.0) | 541.0 (523.0–550.0) | 10.72 (10.14–12.80) | 10.82 (10.46–11.00) | 10.56 (9.98–12.64) | 10.66 (10.30–10.84) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 119.0 (105.0–120.0) | 109.0 (104.0–114.0) | 5.95 (5.25–6.00) | 5.45 (5.20–5.70) | 5.79 (5.11–5.84) | 5.29 (5.04–5.54) |

_rounds: default 5, timer-period 5_

| suite run | build | rounds | tests passed / skipped | wall time, s | the run's own `duration_ms`, s | the passed tests' `duration_ms` summed, s |
|---|---|---:|---:|---:|---:|---:|
| 15 workers | default | 5 | 1 726 / 91 | 42.4 (42.1–42.7) | 42.3 (42.0–42.6) | 41.5 (41.2–41.8) |
| 15 workers | timer-period | 5 | 1 726 / 91 | 42.5 (42.3–42.6) | 42.4 (42.2–42.5) | 41.7 (41.4–41.7) |
| 63 workers (the default) | default | 5 | 1 726 / 91 | 42.8 (42.5–43.2) | 42.7 (42.4–43.1) | 41.8 (41.5–42.2) |
| 63 workers (the default) | timer-period | 5 | 1 726 / 91 | 45.5 (45.3–45.9) | 45.4 (45.2–45.8) | 44.4 (44.2–44.8) |

### V4, the heap's arm: `zeroed-semispaces` against the default (ADR-025 C.1 V4; Found 1)

V4's two builds (`v4\b0` the default, `v4\b1` with `zeroed-semispaces`: the zeroed semispaces of
macOS and Linux instead of the reservation's committed prefix at each word access) alternating run
by run, five rounds, one session (H08): `platform_costs --only interp,commit`, `gc_costs --only
heap,rate --workers 1,15`, and the suite under the reference executor. Each cell the median over the
rounds of its configuration, the rounds' range beside it.

**one core's interpreter throughput (ADR-025 B.2 `interp`): loops through `manytalk run`, under the
reference executor and on one worker**

| row | what | executor | environment | iterations | ms, median (range): default | ms, median (range): zeroed-semispaces | ns per iteration: default | ns per iteration: zeroed-semispaces | ns per operation, over `loop`: default | ns per operation, over `loop`: zeroed-semispaces |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| loop | `1 to: n do: [ :i \| x := i ]`: the loop and a store | reference | 0 bytes (inherited) | 4000000 | 660.0 (657.0–676.0) | 603.0 (595.0–606.0) | 165.0 (164.2–169.0) | 150.8 (148.8–151.5) | - | - |
| send | `x := i yourself`: a monomorphic send of `Object >> yourself` (`^ self`) | reference | 0 bytes (inherited) | 4000000 | 1 113.0 (1 085.0–1 128.0) | 979.0 (966.0–1 012.0) | 278.2 (271.2–282.0) | 244.8 (241.5–253.0) | 110.5 (106.5–115.0) | 96.0 (90.0–102.2) |
| SmallInteger | `x := x + i`: SmallInteger addition | reference | 0 bytes (inherited) | 4000000 | 818.0 (804.0–916.0) | 736.0 (729.0–741.0) | 204.5 (201.0–229.0) | 184.0 (182.2–185.2) | 36.8 (35.0–64.0) | 33.8 (31.5–35.5) |
| Float | `f := f + 1.5`: Float addition, a boxed Float allocated | reference | 0 bytes (inherited) | 2000000 | 1 287.0 (1 281.0–1 302.0) | 1 174.0 (1 174.0–1 197.0) | 643.5 (640.5–651.0) | 587.0 (587.0–598.5) | 476.2 (474.0–486.0) | 438.2 (435.5–447.8) |
| object | `x := Message basicNew`: a small object's allocation (two slots) | reference | 0 bytes (inherited) | 2000000 | 592.0 (589.0–626.0) | 498.0 (494.0–513.0) | 296.0 (294.5–313.0) | 249.0 (247.0–256.5) | 131.2 (128.2–144.0) | 98.8 (96.2–107.8) |
| Array | `x := Array new: 16`: an Array's allocation | reference | 0 bytes (inherited) | 2000000 | 1 084.0 (1 080.0–1 088.0) | 838.0 (830.0–853.0) | 542.0 (540.0–544.0) | 419.0 (415.0–426.5) | 375.2 (373.0–379.0) | 270.2 (264.2–275.0) |
| garbage | `x := Array new: 1000` until it has collected many times: allocation with its collections | reference | 0 bytes (inherited) | 100000 | 554.0 (547.0–560.0) | 281.0 (280.0–289.0) | 5 540.0 (5 470.0–5 600.0) | 2 810.0 (2 800.0–2 890.0) | 5 375.2 (5 302.2–5 431.0) | 2 661.2 (2 648.5–2 739.2) |
| Plain | `tx_costs`' `Plain` loop verbatim (C.1), one million iterations | reference | 0 bytes (inherited) | 1000000 | 4 253.0 (4 230.0–4 306.0) | 3 510.0 (3 484.0–3 585.0) | 4 253.0 (4 230.0–4 306.0) | 3 510.0 (3 484.0–3 585.0) | - | - |
| loop | `1 to: n do: [ :i \| x := i ]`: the loop and a store | 1 worker | 0 bytes (inherited) | 4000000 | 662.0 (651.0–685.0) | 598.0 (591.0–604.0) | 165.5 (162.8–171.2) | 149.5 (147.8–151.0) | - | - |
| send | `x := i yourself`: a monomorphic send of `Object >> yourself` (`^ self`) | 1 worker | 0 bytes (inherited) | 4000000 | 1 095.0 (1 085.0–1 098.0) | 969.0 (963.0–997.0) | 273.8 (271.2–274.5) | 242.2 (240.8–249.2) | 106.0 (103.2–111.0) | 93.8 (91.2–98.2) |
| SmallInteger | `x := x + i`: SmallInteger addition | 1 worker | 0 bytes (inherited) | 4000000 | 811.0 (796.0–827.0) | 740.0 (725.0–747.0) | 202.8 (199.0–206.8) | 185.0 (181.2–186.8) | 36.8 (31.8–41.2) | 35.8 (31.8–37.2) |
| Float | `f := f + 1.5`: Float addition, a boxed Float allocated | 1 worker | 0 bytes (inherited) | 2000000 | 1 281.0 (1 270.0–1 298.0) | 1 162.0 (1 152.0–1 170.0) | 640.5 (635.0–649.0) | 581.0 (576.0–585.0) | 474.8 (464.8–485.0) | 431.5 (427.0–434.0) |
| object | `x := Message basicNew`: a small object's allocation (two slots) | 1 worker | 0 bytes (inherited) | 2000000 | 593.0 (583.0–613.0) | 494.0 (484.0–500.0) | 296.5 (291.5–306.5) | 247.0 (242.0–250.0) | 129.8 (127.2–141.0) | 98.5 (92.0–101.0) |
| Array | `x := Array new: 16`: an Array's allocation | 1 worker | 0 bytes (inherited) | 2000000 | 1 069.0 (1 060.0–1 100.0) | 838.0 (825.0–848.0) | 534.5 (530.0–550.0) | 419.0 (412.5–424.0) | 366.5 (363.2–386.0) | 271.2 (263.0–274.5) |
| garbage | `x := Array new: 1000` until it has collected many times: allocation with its collections | 1 worker | 0 bytes (inherited) | 100000 | 554.0 (544.0–568.0) | 281.0 (279.0–285.0) | 5 540.0 (5 440.0–5 680.0) | 2 810.0 (2 790.0–2 850.0) | 5 377.2 (5 274.2–5 514.5) | 2 659.0 (2 642.2–2 701.0) |
| Plain | `tx_costs`' `Plain` loop verbatim (C.1), one million iterations | 1 worker | 0 bytes (inherited) | 1000000 | 4 188.0 (4 142.0–4 305.0) | 3 418.0 (3 397.0–3 487.0) | 4 188.0 (4 142.0–4 305.0) | 3 418.0 (3 397.0–3 487.0) | - | - |

| executor | environment | collections in the garbage loop | their pauses, ms: default | their pauses, ms: zeroed-semispaces | ns per allocation of 1 000 slots: default | ns per allocation of 1 000 slots: zeroed-semispaces | µs per collection, wall: default | µs per collection, wall: zeroed-semispaces |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| reference | 0 bytes (inherited) | 61.0 | 408.0 (402.0–414.0) | 219.0 (217.0–226.0) | 5 540.0 (5 470.0–5 600.0) | 2 810.0 (2 800.0–2 890.0) | 9 082.0 (8 967.2–9 180.3) | 4 606.6 (4 590.2–4 737.7) |
| 1 worker | 0 bytes (inherited) | 61.0 | 407.0 (400.0–423.0) | 217.0 (217.0–223.0) | 5 540.0 (5 440.0–5 680.0) | 2 810.0 (2 790.0–2 850.0) | 9 082.0 (8 918.0–9 311.5) | 4 606.6 (4 573.8–4 672.1) |

**commit and first touch (ADR-025 B.2 `commit`): the heap's own semispaces, the system allocator,
small allocations**

| path | MiB | µs to create: default | µs to create: zeroed-semispaces | µs per MiB, first touch (first semispace): default | µs per MiB, first touch (first semispace): zeroed-semispaces | first touch (second semispace): default | first touch (second semispace): zeroed-semispaces | written again (warm): default | written again (warm): zeroed-semispaces | first touch less warm: default | first touch less warm: zeroed-semispaces |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the heap's semispaces (objects of 1024 words) | 256 | 20.5 (16.8–21.7) | 34.2 (33.2–41.8) | 210.7 (207.1–234.4) | 114.9 (114.0–119.1) | 209.4 (207.3–213.1) | 114.7 (109.7–128.9) | 125.7 (125.6–126.8) | 28.5 (27.6–30.3) | 84.2 (82.9–96.0) | 85.2 (83.6–95.4) |
| the system allocator (a zeroed `Vec`, a byte every 4 KiB) | 256 | 12.6 (11.5–13.5) | 12.6 (11.1–16.7) | 69.9 (68.4–70.5) | 70.0 (68.8–70.5) | - | - | 1.8 (1.8–2.1) | 1.9 (1.8–2.9) | 68.1 (66.6–68.7) | 67.9 (66.9–68.5) |

| small allocations (64 bytes, allocated and freed) | threads | per thread | ns per allocation and free, median (range): default | ns per allocation and free, median (range): zeroed-semispaces |
|---|---:|---:|---:|---:|
| the system allocator | 1 | 20000000 | 19.84 (19.70–20.30) | 19.90 (19.56–20.09) |
| the system allocator | 15 | 5000000 | 167.35 (146.29–184.20) | 153.96 (149.65–183.86) |

_rounds: default 5, zeroed-semispaces 5_

**garbage collection (§29.1): pauses over live heaps of small objects held by the invoker, through
`manytalk run`**

| graph, MB | objects | workers | collections | live after, MB | roots visited | wall per collection, ms: default | wall per collection, ms: zeroed-semispaces | runtime's pause per collection, ms: default | runtime's pause per collection, ms: zeroed-semispaces | ms of pause per MB live: default | ms of pause per MB live: zeroed-semispaces |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10.0 | 73000 | 1 worker | 20 | 23.0 | 2464 | 14.75 (14.40–15.00) | 7.15 (7.10–7.60) | 14.78 (14.42–15.00) | 7.16 (7.11–7.61) | 0.64 (0.63–0.65) | 0.31 (0.31–0.33) |
| 10.0 | 73000 | 4 workers | 20 | 23.0 | 2581 | 14.35 (14.25–14.80) | 7.15 (7.10–7.15) | 14.39 (14.26–14.80) | 7.16 (7.11–7.19) | 0.63 (0.62–0.64) | 0.31 (0.31–0.31) |
| 10.0 | 73000 | 15 workers | 20 | 23.0 | 3010 | 15.25 (15.20–15.90) | 7.40 (7.20–7.60) | 15.26 (15.22–15.90) | 7.40 (7.24–7.60) | 0.66 (0.66–0.69) | 0.32 (0.31–0.33) |
| 100.1 | 729000 | 1 worker | 10 | 118.0 | 2464 | 83.30 (82.50–84.50) | 37.60 (37.20–38.30) | 83.37 (82.51–84.51) | 37.65 (37.20–38.33) | 0.71 (0.70–0.72) | 0.32 (0.32–0.32) |
| 100.1 | 729000 | 4 workers | 10 | 118.0 | 2581 | 83.60 (83.30–85.90) | 38.10 (37.50–39.00) | 83.66 (83.38–85.93) | 38.10 (37.56–38.99) | 0.71 (0.71–0.73) | 0.32 (0.32–0.33) |
| 100.1 | 729000 | 15 workers | 10 | 118.0 | 3010 | 90.90 (89.70–92.00) | 40.90 (40.30–41.00) | 90.90 (89.78–92.08) | 40.91 (40.31–41.05) | 0.77 (0.76–0.78) | 0.35 (0.34–0.35) |
| 1000.0 | 7282000 | 1 worker | 5 | 1069.0 | 2464 | 776.20 (771.40–780.80) | 337.40 (335.80–338.80) | 776.21 (771.44–780.79) | 337.41 (335.80–338.76) | 0.73 (0.72–0.73) | 0.32 (0.31–0.32) |
| 1000.0 | 7282000 | 4 workers | 5 | 1069.0 | 2581 | 776.20 (772.40–777.00) | 338.80 (337.60–339.80) | 776.22 (772.45–776.98) | 338.81 (337.59–339.86) | 0.73 (0.72–0.73) | 0.32 (0.32–0.32) |
| 1000.0 | 7282000 | 15 workers | 5 | 1069.0 | 3010 | 843.00 (833.60–854.20) | 367.40 (363.40–373.00) | 843.07 (833.68–854.19) | 367.34 (363.49–373.10) | 0.79 (0.78–0.80) | 0.34 (0.34–0.35) |

**garbage collection (§29.1): collections against the aggregate allocation rate, allocating
callbacks and futures, through `manytalk run`**

| bodies (10 µs, 16 Arrays of 16 slots each) | workers | collections | collections per second per MB/s | elapsed, ms: default | elapsed, ms: zeroed-semispaces | collections per second: default | collections per second: zeroed-semispaces | allocated, MB/s: default | allocated, MB/s: zeroed-semispaces | pauses' share of the operation: default | pauses' share of the operation: zeroed-semispaces |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks (`parallelCollect:`) | 1 worker | 7 | 0.032 | 2 030.0 (1 999.0–2 049.0) | 1 688.0 (1 672.0–1 707.0) | 3.45 (3.42–3.50) | 4.15 (4.10–4.19) | 108.2 (107.2–109.9) | 130.2 (128.7–131.4) | 2.6 (2.6–2.7) | 1.7 (1.7–1.8) |
| allocating futures (batches of 10 000) | 1 worker | 8 | 0.036 | 2 477.0 (2 472.0–2 489.0) | 2 040.0 (2 028.0–2 064.0) | 3.23 (3.21–3.24) | 3.92 (3.88–3.94) | 88.7 (88.3–88.9) | 107.7 (106.5–108.3) | 2.3 (2.3–2.3) | 1.6 (1.5–1.7) |
| allocating callbacks (`parallelCollect:`) | 15 workers | 4 | 0.018 | 204.0 (201.0–206.0) | 165.0 (161.0–166.0) | 19.61 (19.42–19.90) | 24.24 (24.10–24.84) | 1 077.1 (1 066.6–1 093.2) | 1 331.7 (1 323.7–1 364.8) | 18.9 (18.5–19.7) | 13.2 (12.6–13.6) |
| allocating futures (batches of 10 000) | 15 workers | 8 | 0.036 | 810.0 (806.0–851.0) | 671.0 (663.0–676.0) | 9.88 (9.40–9.93) | 11.92 (11.83–12.07) | 271.3 (258.2–272.6) | 327.5 (325.0–331.4) | 8.0 (7.8–8.6) | 5.9 (5.7–6.2) |

_rounds: default 5, zeroed-semispaces 5_

| suite run | build | rounds | tests passed / skipped | wall time, s | the run's own `duration_ms`, s | the passed tests' `duration_ms` summed, s |
|---|---|---:|---:|---:|---:|---:|
| the reference executor | default | 5 | 1 726 / 91 | 42.1 (41.9–42.2) | 42.0 (41.8–42.1) | 41.3 (41.1–41.5) |
| the reference executor | zeroed-semispaces | 5 | 1 726 / 91 | 34.6 (34.2–34.7) | 34.5 (34.1–34.6) | 33.9 (33.5–34.0) |

### V2, the processor groups and D56's equal counts (ADR-025 C.1 V2; D56)

V2's rows under `cmd /c start /b /wait /affinity MASK` with `tools/machine.py topology`'s masks, in
the group Windows gives each process (`start /affinity` cannot choose it; P3.1's finding 2; the two
groups have one shape), alternating with Windows' own placement (`free`) run by run, three rounds,
one session (H09 to H12): at 15 workers one thread per core on two L3 slices (`w15-cores`, mask
`55555555`) and both threads of eight cores on one slice (`w15-smt`, `ffff`); at 63 and 127 workers
where Windows places them; and D56's equal counts — k workers on k cores, one thread each
(`kK-cores`), against k workers on k/2 cores, both threads (`kK-smt`), spread evenly over group 0's
four slices — at 8, 16 and 32, and at 64 group 0's 32 cores with both threads (`k64-smt`) against
the free placement. The `level0_costs` rows are left out (the integrator's ruling, as on the owner's
Linux machine). Each cell the median over the rounds of its configuration, the rounds' range beside
it.

#### 15 workers (H09)

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: free | inline loop, ms: w15-cores | inline loop, ms: w15-smt | elapsed, ms: free | elapsed, ms: w15-cores | elapsed, ms: w15-smt | speed-up over the inline loop: free | speed-up over the inline loop: w15-cores | speed-up over the inline loop: w15-smt |
|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 µs | 15 | outside a transaction (M4) | - | 334.0 (329.0–335.0) | 333.0 (329.0–335.0) | 347.0 (347.0–352.0) | 68.0 (66.0–71.0) | 65.0 (65.0–66.0) | 84.0 (83.0–85.0) | 4.84× (4.70–5.08) | 5.06× (5.05–5.15) | 4.14× (4.13–4.18) |
| 1 µs | 15 | inside, window 0 | - | 331.0 (330.0–336.0) | 333.0 (327.0–334.0) | 348.0 (346.0–351.0) | 697.0 (691.0–700.0) | 698.0 (697.0–702.0) | 748.0 (747.0–749.0) | 0.48× (0.47–0.48) | 0.48× (0.47–0.48) | 0.47× (0.46–0.47) |
| 1 µs | 15 | inside, window 16 | - | 334.0 (333.0–336.0) | 331.0 (330.0–332.0) | 352.0 (349.0–355.0) | 510.0 (505.0–540.0) | 492.0 (480.0–497.0) | 245.0 (237.0–247.0) | 0.66× (0.62–0.66) | 0.67× (0.67–0.69) | 1.44× (1.42–1.49) |
| 10 µs | 15 | outside a transaction (M4) | - | 1 278.0 (1 277.0–1 280.0) | 1 270.0 (1 268.0–1 274.0) | 1 337.0 (1 334.0–1 341.0) | 122.0 (118.0–122.0) | 120.0 (120.0–122.0) | 185.0 (184.0–185.0) | 10.49× (10.48–10.82) | 10.57× (10.44–10.58) | 7.25× (7.23–7.25) |
| 10 µs | 15 | inside, window 0 | - | 1 279.0 (1 277.0–1 284.0) | 1 284.0 (1 276.0–1 287.0) | 1 336.0 (1 335.0–1 347.0) | 1 475.0 (1 472.0–1 482.0) | 1 479.0 (1 477.0–1 496.0) | 1 552.0 (1 533.0–1 563.0) | 0.87× (0.86–0.87) | 0.87× (0.85–0.87) | 0.86× (0.85–0.88) |
| 10 µs | 15 | inside, window 16 | - | 1 277.0 (1 276.0–1 278.0) | 1 279.0 (1 276.0–1 285.0) | 1 338.0 (1 334.0–1 341.0) | 287.0 (284.0–298.0) | 282.0 (258.0–285.0) | 303.0 (302.0–304.0) | 4.45× (4.29–4.49) | 4.54× (4.51–4.95) | 4.42× (4.40–4.43) |
| 100 µs | 15 | outside a transaction (M4) | - | 1 254.0 (1 249.0–1 274.0) | 1 251.0 (1 238.0–1 266.0) | 1 313.0 (1 306.0–1 328.0) | 101.0 (101.0–103.0) | 98.0 (97.0–99.0) | 157.0 (156.0–157.0) | 12.37× (12.37–12.42) | 12.77× (12.76–12.79) | 8.36× (8.32–8.51) |
| 100 µs | 15 | inside, window 0 | - | 1 256.0 (1 250.0–1 270.0) | 1 253.0 (1 245.0–1 260.0) | 1 314.0 (1 313.0–1 318.0) | 1 329.0 (1 324.0–1 344.0) | 1 334.0 (1 328.0–1 338.0) | 1 392.0 (1 392.0–1 407.0) | 0.95× (0.93–0.96) | 0.94× (0.93–0.95) | 0.94× (0.93–0.95) |
| 100 µs | 15 | inside, window 16 | - | 1 252.0 (1 247.0–1 286.0) | 1 251.0 (1 239.0–1 259.0) | 1 317.0 (1 314.0–1 318.0) | 121.0 (117.0–127.0) | 111.0 (111.0–113.0) | 163.0 (162.0–163.0) | 10.35× (10.13–10.66) | 11.16× (11.14–11.27) | 8.09× (8.08–8.11) |

_rounds: free 3, w15-cores 3, w15-smt 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: free | inline loop, ms: w15-cores | inline loop, ms: w15-smt | futures, ms: free | futures, ms: w15-cores | futures, ms: w15-smt | speed-up over the inline loop: free | speed-up over the inline loop: w15-cores | speed-up over the inline loop: w15-smt | µs of overhead per future, (futures − inline) / K: free | µs of overhead per future, (futures − inline) / K: w15-cores | µs of overhead per future, (futures − inline) / K: w15-smt |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 287.0 (1 284.0–1 292.0) | 1 354.0 (1 334.0–1 356.0) | 1 271.0 (1 268.0–1 348.0) | 1 902.0 (1 887.0–1 905.0) | 1 995.0 (1 989.0–2 004.0) | 1 898.0 (1 896.0–1 990.0) | 0.68× (0.68–0.68) | 0.68× (0.67–0.68) | 0.67× (0.67–0.68) | 6.10 (6.03–6.18) | 6.41 (6.33–6.70) | 6.28 (6.27–6.42) |
| 10 µs | 100000 (10000) | 15 workers | 1 280.0 (1 269.0–1 286.0) | 1 338.0 (1 329.0–1 350.0) | 1 307.0 (1 263.0–1 334.0) | 709.0 (703.0–712.0) | 715.0 (715.0–717.0) | 709.0 (669.0–741.0) | 1.81× (1.78–1.82) | 1.87× (1.86–1.88) | 1.84× (1.70–1.99) | - | - | - |
| 100 µs | 10000 (10000) | reference | 1 263.0 (1 251.0–1 266.0) | 1 311.0 (1 311.0–1 312.0) | 1 246.0 (1 242.0–1 326.0) | 1 357.0 (1 354.0–1 363.0) | 1 435.0 (1 414.0–1 462.0) | 1 361.0 (1 358.0–1 440.0) | 0.93× (0.92–0.94) | 0.91× (0.90–0.93) | 0.92× (0.91–0.92) | 10.00 (8.80–10.60) | 12.30 (10.30–15.10) | 11.40 (11.20–11.90) |
| 100 µs | 10000 (10000) | 15 workers | 1 252.0 (1 248.0–1 253.0) | 1 330.0 (1 322.0–1 353.0) | 1 252.0 (1 246.0–1 317.0) | 112.0 (111.0–112.0) | 116.0 (115.0–116.0) | 165.0 (164.0–171.0) | 11.19× (11.18–11.24) | 11.47× (11.40–11.77) | 7.60× (7.59–7.70) | - | - | - |
| 1 ms | 1000 (1000) | reference | 1 270.0 (1 266.0–1 276.0) | 1 332.0 (1 332.0–1 354.0) | 1 279.0 (1 254.0–1 323.0) | 1 296.0 (1 287.0–1 297.0) | 1 378.0 (1 373.0–1 392.0) | 1 313.0 (1 298.0–1 394.0) | 0.98× (0.98–0.99) | 0.97× (0.96–0.99) | 0.97× (0.95–0.97) | 26.00 (11.00–31.00) | 46.00 (19.00–60.00) | 44.00 (34.00–71.00) |
| 1 ms | 1000 (1000) | 15 workers | 1 279.0 (1 256.0–1 285.0) | 1 338.0 (1 318.0–1 346.0) | 1 263.0 (1 261.0–1 323.0) | 101.0 (100.0–106.0) | 101.0 (100.0–101.0) | 152.0 (151.0–154.0) | 12.66× (11.85–12.85) | 13.25× (13.05–13.46) | 8.35× (8.31–8.59) | - | - | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: free | ms: w15-cores | ms: w15-smt | µs per iteration: free | µs per iteration: w15-cores | µs per iteration: w15-smt | added over the bare block, µs: free | added over the bare block, µs: w15-cores | added over the bare block, µs: w15-smt |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–9.0) | 8.0 (8.0–9.0) | 8.0 (8.0–9.0) | 0.16 (0.16–0.18) | 0.16 (0.16–0.18) | 0.16 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 303.0 (302.0–303.0) | 325.0 (322.0–326.0) | 311.0 (308.0–320.0) | 6.06 (6.04–6.06) | 6.50 (6.44–6.52) | 6.22 (6.16–6.40) | 5.90 (5.86–5.90) | 6.34 (6.26–6.36) | 6.06 (6.00–6.22) |
| `(Task execute: [ i ]) value` | reference | 50000 | 219.0 (219.0–220.0) | 233.0 (232.0–238.0) | 218.0 (218.0–237.0) | 4.38 (4.38–4.40) | 4.66 (4.64–4.76) | 4.36 (4.36–4.74) | 4.22 (4.22–4.22) | 4.48 (4.48–4.60) | 4.20 (4.20–4.56) |
| `([ i ] future) value` | reference | 50000 | 185.0 (182.0–187.0) | 192.0 (191.0–193.0) | 180.0 (179.0–190.0) | 3.70 (3.64–3.74) | 3.84 (3.82–3.86) | 3.60 (3.58–3.80) | 3.54 (3.48–3.56) | 3.66 (3.66–3.70) | 3.44 (3.42–3.62) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 466.0 (462.0–475.0) | 494.0 (493.0–495.0) | 466.0 (460.0–486.0) | 9.32 (9.24–9.50) | 9.88 (9.86–9.90) | 9.32 (9.20–9.72) | 9.16 (9.06–9.34) | 9.72 (9.70–9.72) | 9.16 (9.04–9.54) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 112.0 (112.0–117.0) | 118.0 (118.0–120.0) | 116.0 (112.0–118.0) | 5.60 (5.60–5.85) | 5.90 (5.90–6.00) | 5.80 (5.60–5.90) | 5.44 (5.42–5.69) | 5.74 (5.72–5.84) | 5.62 (5.44–5.74) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–9.0) | 8.0 (8.0–9.0) | 9.0 (8.0–9.0) | 0.16 (0.16–0.18) | 0.16 (0.16–0.18) | 0.18 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 292.0 (283.0–309.0) | 302.0 (293.0–303.0) | 283.0 (274.0–289.0) | 5.84 (5.66–6.18) | 6.04 (5.86–6.06) | 5.66 (5.48–5.78) | 5.66 (5.50–6.02) | 5.88 (5.70–5.88) | 5.48 (5.32–5.60) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 222.0 (220.0–234.0) | 237.0 (236.0–244.0) | 222.0 (219.0–232.0) | 4.44 (4.40–4.68) | 4.74 (4.72–4.88) | 4.44 (4.38–4.64) | 4.26 (4.24–4.52) | 4.58 (4.56–4.70) | 4.26 (4.22–4.46) |
| `([ i ] future) value` | 1 worker | 50000 | 183.0 (182.0–192.0) | 194.0 (193.0–194.0) | 189.0 (182.0–192.0) | 3.66 (3.64–3.84) | 3.88 (3.86–3.88) | 3.78 (3.64–3.84) | 3.48 (3.48–3.68) | 3.70 (3.70–3.72) | 3.60 (3.48–3.66) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 466.0 (462.0–475.0) | 491.0 (488.0–492.0) | 465.0 (456.0–487.0) | 9.32 (9.24–9.50) | 9.82 (9.76–9.84) | 9.30 (9.12–9.74) | 9.16 (9.06–9.34) | 9.64 (9.60–9.68) | 9.14 (8.94–9.56) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 105.0 (105.0–112.0) | 111.0 (111.0–112.0) | 106.0 (104.0–111.0) | 5.25 (5.25–5.60) | 5.55 (5.55–5.60) | 5.30 (5.20–5.55) | 5.09 (5.07–5.44) | 5.39 (5.37–5.44) | 5.12 (5.04–5.37) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–9.0) | 8.0 (8.0–9.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.18) | 0.16 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 422.0 (394.0–425.0) | 377.0 (376.0–379.0) | 348.0 (348.0–350.0) | 8.44 (7.88–8.50) | 7.54 (7.52–7.58) | 6.96 (6.96–7.00) | 8.28 (7.72–8.34) | 7.36 (7.36–7.42) | 6.80 (6.78–6.84) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 242.0 (241.0–252.0) | 241.0 (241.0–242.0) | 223.0 (215.0–226.0) | 4.84 (4.82–5.04) | 4.82 (4.82–4.84) | 4.46 (4.30–4.52) | 4.68 (4.66–4.88) | 4.66 (4.66–4.66) | 4.30 (4.14–4.34) |
| `([ i ] future) value` | 15 workers | 50000 | 256.0 (248.0–257.0) | 246.0 (241.0–246.0) | 205.0 (203.0–207.0) | 5.12 (4.96–5.14) | 4.92 (4.82–4.92) | 4.10 (4.06–4.14) | 4.96 (4.80–4.98) | 4.74 (4.66–4.76) | 3.92 (3.90–3.98) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 529.0 (523.0–546.0) | 519.0 (518.0–524.0) | 526.0 (523.0–529.0) | 10.58 (10.46–10.92) | 10.38 (10.36–10.48) | 10.52 (10.46–10.58) | 10.42 (10.30–10.76) | 10.20 (10.20–10.32) | 10.36 (10.28–10.42) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 119.0 (109.0–120.0) | 111.0 (110.0–117.0) | 107.0 (107.0–116.0) | 5.95 (5.45–6.00) | 5.55 (5.50–5.85) | 5.35 (5.35–5.80) | 5.79 (5.29–5.84) | 5.39 (5.32–5.69) | 5.19 (5.17–5.64) |

**fresh subdivisions and the tables' write lock (E.4 f): G.5's program with compute-only and with
allocating callbacks, through `manytalk run`**

| workers | build | compute-only: inline, ms: free | compute-only: inline, ms: w15-cores | compute-only: inline, ms: w15-smt | elapsed, ms: free | elapsed, ms: w15-cores | elapsed, ms: w15-smt | speed-up: free | speed-up: w15-cores | speed-up: w15-smt | allocating: inline, ms: free | allocating: inline, ms: w15-cores | allocating: inline, ms: w15-smt | elapsed, ms: free | elapsed, ms: w15-cores | elapsed, ms: w15-smt | speed-up: free | speed-up: w15-cores | speed-up: w15-smt | allocating / compute-only speed-up: free | allocating / compute-only speed-up: w15-cores | allocating / compute-only speed-up: w15-smt |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 15 | this build | 1 280.0 (1 279.0–1 286.0) | 1 346.0 (1 338.0–1 347.0) | 1 293.0 (1 280.0–1 336.0) | 121.0 (119.0–122.0) | 123.0 (121.0–123.0) | 180.0 (180.0–185.0) | 10.58× (10.48–10.81) | 10.95× (10.94–11.06) | 7.18× (7.11–7.22) | 1 402.0 (1 397.0–1 410.0) | 1 507.0 (1 496.0–1 521.0) | 1 429.0 (1 408.0–1 471.0) | 142.0 (139.0–145.0) | 140.0 (140.0–142.0) | 203.0 (202.0–206.0) | 9.84× (9.72–10.09) | 10.76× (10.54–10.86) | 7.07× (6.83–7.25) | 91.9 (91.0–96.2) | 97.3 (96.3–99.2) | 99.5 (95.2–100.3) |

_rounds: free 3, w15-cores 3, w15-smt 3_

**garbage collection (§29.1): collections against the aggregate allocation rate, allocating
callbacks and futures, through `manytalk run`**

| bodies (10 µs, 16 Arrays of 16 slots each) | workers | collections | collections per second per MB/s | elapsed, ms: free | elapsed, ms: w15-cores | elapsed, ms: w15-smt | collections per second: free | collections per second: w15-cores | collections per second: w15-smt | allocated, MB/s: free | allocated, MB/s: w15-cores | allocated, MB/s: w15-smt | pauses' share of the operation: free | pauses' share of the operation: w15-cores | pauses' share of the operation: w15-smt |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks (`parallelCollect:`) | 15 workers | 4 | 0.018 | 202.0 (196.0–205.0) | 199.0 (199.0–200.0) | 283.0 (276.0–283.0) | 19.80 (19.51–20.41) | 20.10 (20.00–20.10) | 14.13 (14.13–14.49) | 1 087.8 (1 071.8–1 121.1) | 1 104.2 (1 098.6–1 104.2) | 776.4 (776.4–796.1) | 18.5 (18.0–19.4) | 18.5 (17.7–18.7) | 14.9 (14.7–14.9) |
| allocating futures (batches of 10 000) | 15 workers | 8 | 0.036 | 816.0 (813.0–819.0) | 818.0 (817.0–844.0) | 805.0 (793.0–850.0) | 9.80 (9.77–9.84) | 9.78 (9.48–9.79) | 9.94 (9.41–10.09) | 269.3 (268.3–270.3) | 268.6 (260.3–268.9) | 273.0 (258.5–277.1) | 8.0 (8.0–8.2) | 8.1 (8.0–8.3) | 8.4 (8.2–8.9) |

_rounds: free 3, w15-cores 3, w15-smt 3_

#### 63 and 127 workers where Windows places them (H10)

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: free | elapsed, ms: free | speed-up over the inline loop: free |
|---:|---:|---|---|---:|---:|---:|
| 1 µs | 63 | outside a transaction (M4) | - | 334.0 (331.0–342.0) | 40.0 (40.0–41.0) | 8.28× (8.15–8.55) |
| 1 µs | 63 | inside, window 0 | - | 332.0 (331.0–342.0) | 720.0 (717.0–730.0) | 0.46× (0.46–0.47) |
| 1 µs | 63 | inside, window 16 | - | 333.0 (330.0–336.0) | 566.0 (551.0–566.0) | 0.59× (0.58–0.60) |
| 10 µs | 63 | outside a transaction (M4) | - | 1 271.0 (1 270.0–1 304.0) | 49.0 (48.0–50.0) | 26.46× (25.42–26.61) |
| 10 µs | 63 | inside, window 0 | - | 1 283.0 (1 278.0–1 292.0) | 1 478.0 (1 472.0–1 506.0) | 0.86× (0.86–0.87) |
| 10 µs | 63 | inside, window 16 | - | 1 272.0 (1 253.0–1 275.0) | 319.0 (311.0–322.0) | 4.00× (3.95–4.03) |
| 100 µs | 63 | outside a transaction (M4) | - | 1 256.0 (1 246.0–1 294.0) | 42.0 (41.0–44.0) | 29.67× (29.41–30.63) |
| 100 µs | 63 | inside, window 0 | - | 1 244.0 (1 236.0–1 249.0) | 1 349.0 (1 345.0–1 352.0) | 0.92× (0.91–0.93) |
| 100 µs | 63 | inside, window 16 | - | 1 255.0 (1 251.0–1 278.0) | 118.0 (114.0–119.0) | 10.83× (10.55–10.97) |

_rounds: free 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: free | futures, ms: free | speed-up over the inline loop: free | µs of overhead per future, (futures − inline) / K: free |
|---:|---:|---|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 294.0 (1 273.0–1 295.0) | 1 891.0 (1 881.0–1 917.0) | 0.68× (0.67–0.69) | 6.18 (5.86–6.23) |
| 10 µs | 100000 (10000) | 63 workers | 1 271.0 (1 260.0–1 276.0) | 730.0 (724.0–750.0) | 1.73× (1.70–1.76) | - |
| 100 µs | 10000 (10000) | reference | 1 267.0 (1 260.0–1 289.0) | 1 355.0 (1 345.0–1 368.0) | 0.94× (0.94–0.94) | 8.50 (7.90–8.80) |
| 100 µs | 10000 (10000) | 63 workers | 1 248.0 (1 244.0–1 250.0) | 86.0 (85.0–87.0) | 14.53× (14.34–14.64) | - |
| 1 ms | 1000 (1000) | reference | 1 277.0 (1 265.0–1 279.0) | 1 303.0 (1 301.0–1 314.0) | 0.98× (0.96–0.98) | 24.00 (24.00–49.00) |
| 1 ms | 1000 (1000) | 63 workers | 1 260.0 (1 244.0–1 275.0) | 33.0 (33.0–34.0) | 37.70× (37.50–38.18) | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: free | µs per iteration: free | added over the bare block, µs: free |
|---|---|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 310.0 (303.0–310.0) | 6.20 (6.06–6.20) | 6.04 (5.90–6.04) |
| `(Task execute: [ i ]) value` | reference | 50000 | 218.0 (217.0–218.0) | 4.36 (4.34–4.36) | 4.20 (4.18–4.20) |
| `([ i ] future) value` | reference | 50000 | 181.0 (180.0–188.0) | 3.62 (3.60–3.76) | 3.46 (3.44–3.60) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 462.0 (461.0–465.0) | 9.24 (9.22–9.30) | 9.08 (9.06–9.14) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 111.0 (111.0–112.0) | 5.55 (5.55–5.60) | 5.39 (5.39–5.44) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 283.0 (283.0–294.0) | 5.66 (5.66–5.88) | 5.50 (5.50–5.72) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 221.0 (220.0–222.0) | 4.42 (4.40–4.44) | 4.26 (4.24–4.28) |
| `([ i ] future) value` | 1 worker | 50000 | 183.0 (182.0–189.0) | 3.66 (3.64–3.78) | 3.50 (3.48–3.62) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 465.0 (461.0–465.0) | 9.30 (9.22–9.30) | 9.14 (9.06–9.14) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 105.0 (104.0–108.0) | 5.25 (5.20–5.40) | 5.09 (5.04–5.24) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 403.0 (399.0–409.0) | 8.06 (7.98–8.18) | 7.90 (7.82–8.02) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 251.0 (239.0–256.0) | 5.02 (4.78–5.12) | 4.86 (4.62–4.96) |
| `([ i ] future) value` | 15 workers | 50000 | 254.0 (245.0–264.0) | 5.08 (4.90–5.28) | 4.92 (4.74–5.12) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 536.0 (534.0–554.0) | 10.72 (10.68–11.08) | 10.56 (10.52–10.92) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 113.0 (104.0–113.0) | 5.65 (5.20–5.65) | 5.49 (5.04–5.49) |

**fresh subdivisions and the tables' write lock (E.4 f): G.5's program with compute-only and with
allocating callbacks, through `manytalk run`**

| workers | build | compute-only: inline, ms: free | elapsed, ms: free | speed-up: free | allocating: inline, ms: free | elapsed, ms: free | speed-up: free | allocating / compute-only speed-up: free |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 63 | this build | 1 283.0 (1 267.0–1 295.0) | 49.0 (48.0–50.0) | 26.18× (25.34–26.98) | 1 429.0 (1 414.0–1 439.0) | 104.0 (103.0–104.0) | 13.74× (13.60–13.97) | 51.9 (50.9–55.1) |

_rounds: free 3_

**garbage collection (§29.1): collections against the aggregate allocation rate, allocating
callbacks and futures, through `manytalk run`**

| bodies (10 µs, 16 Arrays of 16 slots each) | workers | collections | collections per second per MB/s | elapsed, ms: free | collections per second: free | allocated, MB/s: free | pauses' share of the operation: free |
|---|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks (`parallelCollect:`) | 63 workers | 3 | 0.014 | 130.0 (129.0–131.0) | 23.08 (22.90–23.26) | 1 690.2 (1 677.3–1 703.3) | 24.6 (24.4–24.7) |
| allocating futures (batches of 10 000) | 63 workers | 8 | 0.036 | 841.0 (835.0–851.0) | 9.51 (9.40–9.58) | 261.3 (258.2–263.1) | 8.5 (8.5–8.5) |

_rounds: free 3_

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: free | elapsed, ms: free | speed-up over the inline loop: free |
|---:|---:|---|---|---:|---:|---:|
| 1 µs | 127 | outside a transaction (M4) | - | 337.0 (330.0–339.0) | 44.0 (43.0–46.0) | 7.67× (7.33–7.70) |
| 1 µs | 127 | inside, window 0 | - | 340.0 (332.0–344.0) | 736.0 (723.0–736.0) | 0.46× (0.46–0.47) |
| 1 µs | 127 | inside, window 16 | - | 336.0 (329.0–354.0) | 571.0 (561.0–582.0) | 0.59× (0.59–0.61) |
| 10 µs | 127 | outside a transaction (M4) | - | 1 278.0 (1 263.0–1 283.0) | 52.0 (52.0–52.0) | 24.58× (24.29–24.67) |
| 10 µs | 127 | inside, window 0 | - | 1 281.0 (1 269.0–1 282.0) | 1 489.0 (1 482.0–1 493.0) | 0.86× (0.86–0.86) |
| 10 µs | 127 | inside, window 16 | - | 1 279.0 (1 265.0–1 281.0) | 322.0 (303.0–327.0) | 3.93× (3.91–4.23) |
| 100 µs | 127 | outside a transaction (M4) | - | 1 246.0 (1 235.0–1 266.0) | 42.0 (41.0–43.0) | 29.67× (28.72–30.88) |
| 100 µs | 127 | inside, window 0 | - | 1 250.0 (1 246.0–1 255.0) | 1 384.0 (1 362.0–1 388.0) | 0.90× (0.90–0.92) |
| 100 µs | 127 | inside, window 16 | - | 1 255.0 (1 247.0–1 258.0) | 117.0 (116.0–118.0) | 10.66× (10.64–10.84) |

_rounds: free 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: free | futures, ms: free | speed-up over the inline loop: free | µs of overhead per future, (futures − inline) / K: free |
|---:|---:|---|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 288.0 (1 276.0–1 288.0) | 1 892.0 (1 881.0–1 900.0) | 0.68× (0.68–0.68) | 6.05 (6.04–6.12) |
| 10 µs | 100000 (10000) | 127 workers | 1 290.0 (1 266.0–1 307.0) | 733.0 (731.0–739.0) | 1.76× (1.73–1.77) | - |
| 100 µs | 10000 (10000) | reference | 1 263.0 (1 255.0–1 265.0) | 1 354.0 (1 354.0–1 355.0) | 0.93× (0.93–0.93) | 9.10 (8.90–10.00) |
| 100 µs | 10000 (10000) | 127 workers | 1 254.0 (1 245.0–1 257.0) | 87.0 (87.0–88.0) | 14.31× (14.28–14.41) | - |
| 1 ms | 1000 (1000) | reference | 1 278.0 (1 267.0–1 292.0) | 1 295.0 (1 293.0–1 314.0) | 0.98× (0.98–0.99) | 22.00 (17.00–26.00) |
| 1 ms | 1000 (1000) | 127 workers | 1 258.0 (1 257.0–1 270.0) | 32.0 (31.0–32.0) | 39.69× (39.31–40.55) | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: free | µs per iteration: free | added over the bare block, µs: free |
|---|---|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 312.0 (301.0–313.0) | 6.24 (6.02–6.26) | 6.08 (5.86–6.10) |
| `(Task execute: [ i ]) value` | reference | 50000 | 219.0 (218.0–220.0) | 4.38 (4.36–4.40) | 4.22 (4.20–4.24) |
| `([ i ] future) value` | reference | 50000 | 179.0 (179.0–186.0) | 3.58 (3.58–3.72) | 3.42 (3.42–3.56) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 462.0 (459.0–464.0) | 9.24 (9.18–9.28) | 9.08 (9.02–9.12) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 113.0 (112.0–118.0) | 5.65 (5.60–5.90) | 5.49 (5.44–5.74) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 283.0 (280.0–283.0) | 5.66 (5.60–5.66) | 5.50 (5.44–5.50) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 220.0 (219.0–220.0) | 4.40 (4.38–4.40) | 4.24 (4.22–4.24) |
| `([ i ] future) value` | 1 worker | 50000 | 188.0 (182.0–189.0) | 3.76 (3.64–3.78) | 3.60 (3.48–3.62) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 458.0 (456.0–458.0) | 9.16 (9.12–9.16) | 9.00 (8.96–9.00) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 105.0 (105.0–106.0) | 5.25 (5.25–5.30) | 5.09 (5.09–5.14) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 404.0 (404.0–406.0) | 8.08 (8.08–8.12) | 7.92 (7.92–7.96) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 246.0 (240.0–250.0) | 4.92 (4.80–5.00) | 4.76 (4.64–4.84) |
| `([ i ] future) value` | 15 workers | 50000 | 268.0 (256.0–268.0) | 5.36 (5.12–5.36) | 5.20 (4.96–5.20) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 534.0 (522.0–543.0) | 10.68 (10.44–10.86) | 10.52 (10.28–10.70) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 111.0 (104.0–112.0) | 5.55 (5.20–5.60) | 5.39 (5.04–5.44) |

**fresh subdivisions and the tables' write lock (E.4 f): G.5's program with compute-only and with
allocating callbacks, through `manytalk run`**

| workers | build | elapsed, ms | compute-only: inline, ms: free | elapsed, ms: free | speed-up: free | allocating: inline, ms: free | speed-up: free | allocating / compute-only speed-up: free |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 127 | this build | 115.0 | 1 287.0 (1 278.0–1 296.0) | 52.0 (52.0–53.0) | 24.75× (24.11–24.92) | 1 413.0 (1 400.0–1 415.0) | 12.29× (12.17–12.30) | 49.7 (48.8–51.0) |

_rounds: free 3_

**garbage collection (§29.1): collections against the aggregate allocation rate, allocating
callbacks and futures, through `manytalk run`**

| bodies (10 µs, 16 Arrays of 16 slots each) | workers | collections | collections per second per MB/s | elapsed, ms: free | collections per second: free | allocated, MB/s: free | pauses' share of the operation: free |
|---|---:|---:|---:|---:|---:|---:|---:|
| allocating callbacks (`parallelCollect:`) | 127 workers | 3 | 0.014 | 157.0 (155.0–158.0) | 19.11 (18.99–19.35) | 1 399.5 (1 390.7–1 417.6) | 29.5 (29.1–30.3) |
| allocating futures (batches of 10 000) | 127 workers | 8 | 0.036 | 848.0 (848.0–862.0) | 9.43 (9.28–9.43) | 259.1 (254.9–259.1) | 8.4 (8.2–8.7) |

_rounds: free 3_

#### D56's equal counts: k workers on k cores against k/2 cores' both threads (H11, H12)

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: k8-cores | inline loop, ms: k8-smt | elapsed, ms: k8-cores | elapsed, ms: k8-smt | speed-up over the inline loop: k8-cores | speed-up over the inline loop: k8-smt |
|---:|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 µs | 8 | outside a transaction (M4) | - | 355.0 (352.0–355.0) | 353.0 (332.0–353.0) | 109.0 (107.0–109.0) | 167.0 (163.0–169.0) | 3.26× (3.26–3.29) | 2.09× (2.04–2.11) |
| 1 µs | 8 | inside, window 0 | - | 354.0 (351.0–355.0) | 350.0 (335.0–354.0) | 738.0 (737.0–742.0) | 756.0 (712.0–765.0) | 0.48× (0.48–0.48) | 0.47× (0.46–0.47) |
| 1 µs | 8 | inside, window 16 | - | 354.0 (351.0–355.0) | 351.0 (334.0–356.0) | 564.0 (553.0–571.0) | 638.0 (627.0–644.0) | 0.63× (0.62–0.63) | 0.55× (0.53–0.55) |
| 10 µs | 8 | outside a transaction (M4) | - | 1 346.0 (1 326.0–1 370.0) | 1 340.0 (1 282.0–1 349.0) | 208.0 (208.0–211.0) | 355.0 (355.0–356.0) | 6.47× (6.38–6.49) | 3.77× (3.60–3.80) |
| 10 µs | 8 | inside, window 0 | - | 1 346.0 (1 333.0–1 370.0) | 1 341.0 (1 293.0–1 342.0) | 1 550.0 (1 539.0–1 554.0) | 1 565.0 (1 475.0–1 575.0) | 0.87× (0.86–0.88) | 0.86× (0.85–0.88) |
| 10 µs | 8 | inside, window 16 | - | 1 351.0 (1 347.0–1 352.0) | 1 337.0 (1 280.0–1 340.0) | 387.0 (385.0–388.0) | 536.0 (525.0–539.0) | 3.49× (3.47–3.51) | 2.48× (2.44–2.50) |
| 100 µs | 8 | outside a transaction (M4) | - | 1 330.0 (1 317.0–1 349.0) | 1 331.0 (1 267.0–1 338.0) | 175.0 (174.0–175.0) | 308.0 (306.0–309.0) | 7.60× (7.57–7.71) | 4.32× (4.14–4.33) |
| 100 µs | 8 | inside, window 0 | - | 1 334.0 (1 333.0–1 339.0) | 1 313.0 (1 247.0–1 339.0) | 1 409.0 (1 407.0–1 417.0) | 1 423.0 (1 377.0–1 435.0) | 0.95× (0.94–0.95) | 0.92× (0.91–0.93) |
| 100 µs | 8 | inside, window 16 | - | 1 327.0 (1 323.0–1 327.0) | 1 324.0 (1 252.0–1 329.0) | 199.0 (198.0–202.0) | 331.0 (328.0–332.0) | 6.67× (6.55–6.70) | 3.99× (3.82–4.02) |

_rounds: k8-cores 3, k8-smt 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: k8-cores | inline loop, ms: k8-smt | futures, ms: k8-cores | futures, ms: k8-smt | speed-up over the inline loop: k8-cores | speed-up over the inline loop: k8-smt | µs of overhead per future, (futures − inline) / K: k8-cores | µs of overhead per future, (futures − inline) / K: k8-smt |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 307.0 (1 289.0–1 346.0) | 1 306.0 (1 297.0–1 361.0) | 1 924.0 (1 918.0–2 004.0) | 1 954.0 (1 909.0–1 993.0) | 0.67× (0.67–0.68) | 0.68× (0.67–0.68) | 6.29 (6.17–6.58) | 6.32 (6.12–6.48) |
| 10 µs | 100000 (10000) | 8 workers | 1 299.0 (1 298.0–1 353.0) | 1 278.0 (1 272.0–1 344.0) | 801.0 (795.0–821.0) | 1 038.0 (1 029.0–1 083.0) | 1.63× (1.62–1.65) | 1.24× (1.23–1.24) | - | - |
| 100 µs | 10000 (10000) | reference | 1 279.0 (1 268.0–1 338.0) | 1 295.0 (1 268.0–1 324.0) | 1 380.0 (1 377.0–1 446.0) | 1 380.0 (1 357.0–1 430.0) | 0.93× (0.92–0.93) | 0.93× (0.93–0.94) | 10.80 (9.80–11.20) | 8.90 (8.50–10.60) |
| 100 µs | 10000 (10000) | 8 workers | 1 270.0 (1 269.0–1 359.0) | 1 257.0 (1 249.0–1 321.0) | 196.0 (190.0–196.0) | 330.0 (326.0–330.0) | 6.68× (6.48–6.93) | 3.83× (3.81–4.00) | - | - |
| 1 ms | 1000 (1000) | reference | 1 282.0 (1 260.0–1 334.0) | 1 289.0 (1 274.0–1 372.0) | 1 320.0 (1 319.0–1 374.0) | 1 312.0 (1 308.0–1 385.0) | 0.97× (0.95–0.97) | 0.98× (0.97–0.99) | 40.00 (37.00–60.00) | 23.00 (13.00–34.00) |
| 1 ms | 1000 (1000) | 8 workers | 1 314.0 (1 273.0–1 318.0) | 1 264.0 (1 263.0–1 328.0) | 179.0 (175.0–182.0) | 303.0 (302.0–310.0) | 7.36× (6.99–7.51) | 4.19× (4.17–4.28) | - | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: k8-cores | ms: k8-smt | µs per iteration: k8-cores | µs per iteration: k8-smt | added over the bare block, µs: k8-cores | added over the bare block, µs: k8-smt |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–9.0) | 8.0 (8.0–9.0) | 0.16 (0.16–0.18) | 0.16 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 310.0 (308.0–320.0) | 303.0 (302.0–322.0) | 6.20 (6.16–6.40) | 6.06 (6.04–6.44) | 6.04 (6.00–6.22) | 5.90 (5.88–6.26) |
| `(Task execute: [ i ]) value` | reference | 50000 | 222.0 (221.0–236.0) | 226.0 (222.0–231.0) | 4.44 (4.42–4.72) | 4.52 (4.44–4.62) | 4.28 (4.26–4.54) | 4.36 (4.28–4.44) |
| `([ i ] future) value` | reference | 50000 | 189.0 (182.0–192.0) | 181.0 (180.0–193.0) | 3.78 (3.64–3.84) | 3.62 (3.60–3.86) | 3.62 (3.48–3.66) | 3.46 (3.44–3.68) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 469.0 (468.0–491.0) | 469.0 (461.0–489.0) | 9.38 (9.36–9.82) | 9.38 (9.22–9.78) | 9.22 (9.20–9.64) | 9.22 (9.06–9.60) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 113.0 (113.0–118.0) | 112.0 (112.0–118.0) | 5.65 (5.65–5.90) | 5.60 (5.60–5.90) | 5.49 (5.49–5.72) | 5.44 (5.44–5.72) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 291.0 (285.0–294.0) | 282.0 (276.0–293.0) | 5.82 (5.70–5.88) | 5.64 (5.52–5.86) | 5.66 (5.54–5.72) | 5.48 (5.36–5.70) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 228.0 (223.0–234.0) | 222.0 (221.0–233.0) | 4.56 (4.46–4.68) | 4.44 (4.42–4.66) | 4.40 (4.30–4.52) | 4.28 (4.26–4.50) |
| `([ i ] future) value` | 1 worker | 50000 | 185.0 (183.0–195.0) | 183.0 (182.0–193.0) | 3.70 (3.66–3.90) | 3.66 (3.64–3.86) | 3.54 (3.50–3.74) | 3.50 (3.48–3.70) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 474.0 (465.0–488.0) | 467.0 (459.0–486.0) | 9.48 (9.30–9.76) | 9.34 (9.18–9.72) | 9.32 (9.14–9.60) | 9.18 (9.02–9.56) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 108.0 (104.0–112.0) | 111.0 (105.0–111.0) | 5.40 (5.20–5.60) | 5.55 (5.25–5.55) | 5.24 (5.04–5.44) | 5.39 (5.09–5.39) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (8.0–9.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.18) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 685.0 (684.0–690.0) | 814.0 (810.0–833.0) | 13.70 (13.68–13.80) | 16.28 (16.20–16.66) | 13.54 (13.50–13.64) | 16.12 (16.04–16.50) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 585.0 (563.0–589.0) | 720.0 (690.0–759.0) | 11.70 (11.26–11.78) | 14.40 (13.80–15.18) | 11.54 (11.08–11.62) | 14.24 (13.64–15.02) |
| `([ i ] future) value` | 15 workers | 50000 | 621.0 (544.0–638.0) | 649.0 (636.0–699.0) | 12.42 (10.88–12.76) | 12.98 (12.72–13.98) | 12.26 (10.70–12.60) | 12.82 (12.56–13.82) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 909.0 (907.0–931.0) | 1 072.0 (1 070.0–1 110.0) | 18.18 (18.14–18.62) | 21.44 (21.40–22.20) | 18.00 (17.98–18.46) | 21.28 (21.24–22.04) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 156.0 (146.0–206.0) | 220.0 (204.0–279.0) | 7.80 (7.30–10.30) | 11.00 (10.20–13.95) | 7.64 (7.14–10.12) | 10.84 (10.04–13.79) |

_rounds: k8-cores 3, k8-smt 3_

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: k16-cores | inline loop, ms: k16-smt | elapsed, ms: k16-cores | elapsed, ms: k16-smt | speed-up over the inline loop: k16-cores | speed-up over the inline loop: k16-smt |
|---:|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 µs | 16 | outside a transaction (M4) | - | 352.0 (351.0–352.0) | 339.0 (339.0–355.0) | 69.0 (68.0–69.0) | 94.0 (94.0–96.0) | 5.10× (5.10–5.16) | 3.61× (3.61–3.70) |
| 1 µs | 16 | inside, window 0 | - | 352.0 (347.0–354.0) | 337.0 (335.0–354.0) | 736.0 (735.0–755.0) | 718.0 (712.0–761.0) | 0.47× (0.47–0.48) | 0.47× (0.47–0.47) |
| 1 µs | 16 | inside, window 16 | - | 352.0 (351.0–353.0) | 336.0 (334.0–354.0) | 577.0 (573.0–579.0) | 576.0 (575.0–604.0) | 0.61× (0.61–0.61) | 0.58× (0.58–0.59) |
| 10 µs | 16 | outside a transaction (M4) | - | 1 350.0 (1 337.0–1 354.0) | 1 290.0 (1 277.0–1 356.0) | 117.0 (117.0–117.0) | 185.0 (184.0–187.0) | 11.54× (11.43–11.57) | 6.97× (6.94–7.25) |
| 10 µs | 16 | inside, window 0 | - | 1 350.0 (1 345.0–1 362.0) | 1 287.0 (1 282.0–1 363.0) | 1 549.0 (1 546.0–1 577.0) | 1 506.0 (1 499.0–1 588.0) | 0.87× (0.86–0.87) | 0.86× (0.85–0.86) |
| 10 µs | 16 | inside, window 16 | - | 1 350.0 (1 343.0–1 354.0) | 1 301.0 (1 284.0–1 360.0) | 341.0 (334.0–344.0) | 417.0 (412.0–424.0) | 3.96× (3.94–4.02) | 3.16× (3.08–3.21) |
| 100 µs | 16 | outside a transaction (M4) | - | 1 321.0 (1 318.0–1 334.0) | 1 268.0 (1 256.0–1 335.0) | 96.0 (95.0–96.0) | 155.0 (154.0–159.0) | 13.87× (13.76–13.90) | 8.16× (7.97–8.61) |
| 100 µs | 16 | inside, window 0 | - | 1 339.0 (1 321.0–1 341.0) | 1 277.0 (1 268.0–1 326.0) | 1 408.0 (1 400.0–1 409.0) | 1 337.0 (1 336.0–1 405.0) | 0.95× (0.94–0.96) | 0.95× (0.94–0.96) |
| 100 µs | 16 | inside, window 16 | - | 1 318.0 (1 311.0–1 334.0) | 1 265.0 (1 263.0–1 323.0) | 115.0 (108.0–122.0) | 167.0 (166.0–171.0) | 11.46× (10.93–12.14) | 7.61× (7.57–7.74) |

_rounds: k16-cores 3, k16-smt 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: k16-cores | inline loop, ms: k16-smt | futures, ms: k16-cores | futures, ms: k16-smt | speed-up over the inline loop: k16-cores | speed-up over the inline loop: k16-smt | µs of overhead per future, (futures − inline) / K: k16-cores | µs of overhead per future, (futures − inline) / K: k16-smt |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 358.0 (1 266.0–1 378.0) | 1 350.0 (1 296.0–1 366.0) | 2 006.0 (1 898.0–2 015.0) | 1 981.0 (1 910.0–2 009.0) | 0.68× (0.67–0.68) | 0.68× (0.67–0.69) | 6.37 (6.32–6.48) | 6.15 (6.14–6.59) |
| 10 µs | 100000 (10000) | 16 workers | 1 352.0 (1 276.0–1 355.0) | 1 355.0 (1 285.0–1 357.0) | 822.0 (809.0–822.0) | 1 023.0 (970.0–1 028.0) | 1.64× (1.58–1.65) | 1.32× (1.32–1.33) | - | - |
| 100 µs | 10000 (10000) | reference | 1 321.0 (1 241.0–1 324.0) | 1 336.0 (1 256.0–1 355.0) | 1 413.0 (1 345.0–1 438.0) | 1 425.0 (1 386.0–1 438.0) | 0.92× (0.92–0.94) | 0.94× (0.91–0.94) | 10.40 (8.90–11.70) | 8.90 (8.30–13.00) |
| 100 µs | 10000 (10000) | 16 workers | 1 309.0 (1 272.0–1 319.0) | 1 342.0 (1 258.0–1 351.0) | 109.0 (109.0–111.0) | 171.0 (170.0–171.0) | 11.79× (11.67–12.10) | 7.89× (7.36–7.90) | - | - |
| 1 ms | 1000 (1000) | reference | 1 332.0 (1 274.0–1 346.0) | 1 334.0 (1 273.0–1 360.0) | 1 367.0 (1 294.0–1 368.0) | 1 372.0 (1 316.0–1 380.0) | 0.98× (0.97–0.98) | 0.97× (0.97–0.99) | 21.00 (20.00–36.00) | 43.00 (12.00–46.00) |
| 1 ms | 1000 (1000) | 16 workers | 1 322.0 (1 268.0–1 351.0) | 1 326.0 (1 263.0–1 336.0) | 96.0 (96.0–97.0) | 155.0 (153.0–155.0) | 13.77× (13.21–13.93) | 8.55× (8.25–8.62) | - | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: k16-cores | ms: k16-smt | µs per iteration: k16-cores | µs per iteration: k16-smt | added over the bare block, µs: k16-cores | added over the bare block, µs: k16-smt |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–8.0) | 9.0 (8.0–9.0) | 0.16 (0.16–0.16) | 0.18 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 322.0 (309.0–324.0) | 320.0 (309.0–322.0) | 6.44 (6.18–6.48) | 6.40 (6.18–6.44) | 6.28 (6.02–6.32) | 6.22 (6.02–6.26) |
| `(Task execute: [ i ]) value` | reference | 50000 | 233.0 (218.0–234.0) | 232.0 (221.0–233.0) | 4.66 (4.36–4.68) | 4.64 (4.42–4.66) | 4.50 (4.20–4.52) | 4.46 (4.26–4.48) |
| `([ i ] future) value` | reference | 50000 | 191.0 (179.0–192.0) | 191.0 (181.0–192.0) | 3.82 (3.58–3.84) | 3.82 (3.62–3.84) | 3.66 (3.42–3.68) | 3.64 (3.46–3.66) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 492.0 (468.0–493.0) | 494.0 (469.0–495.0) | 9.84 (9.36–9.86) | 9.88 (9.38–9.90) | 9.68 (9.20–9.70) | 9.70 (9.22–9.72) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 117.0 (112.0–118.0) | 118.0 (114.0–119.0) | 5.85 (5.60–5.90) | 5.90 (5.70–5.95) | 5.69 (5.44–5.74) | 5.72 (5.54–5.77) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–9.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.18) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 303.0 (275.0–305.0) | 304.0 (275.0–305.0) | 6.06 (5.50–6.10) | 6.08 (5.50–6.10) | 5.90 (5.34–5.92) | 5.92 (5.34–5.94) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 234.0 (222.0–236.0) | 234.0 (222.0–237.0) | 4.68 (4.44–4.72) | 4.68 (4.44–4.74) | 4.50 (4.28–4.56) | 4.52 (4.28–4.58) |
| `([ i ] future) value` | 1 worker | 50000 | 194.0 (185.0–194.0) | 193.0 (184.0–194.0) | 3.88 (3.70–3.88) | 3.86 (3.68–3.88) | 3.70 (3.54–3.72) | 3.70 (3.52–3.72) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 489.0 (453.0–490.0) | 489.0 (467.0–491.0) | 9.78 (9.06–9.80) | 9.78 (9.34–9.82) | 9.62 (8.90–9.62) | 9.62 (9.18–9.66) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 110.0 (104.0–112.0) | 111.0 (105.0–112.0) | 5.50 (5.20–5.60) | 5.55 (5.25–5.60) | 5.32 (5.04–5.44) | 5.39 (5.09–5.44) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–9.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 616.0 (604.0–618.0) | 698.0 (679.0–704.0) | 12.32 (12.08–12.36) | 13.96 (13.58–14.08) | 12.16 (11.92–12.20) | 13.78 (13.42–13.92) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 477.0 (466.0–492.0) | 578.0 (568.0–580.0) | 9.54 (9.32–9.84) | 11.56 (11.36–11.60) | 9.38 (9.16–9.68) | 11.40 (11.20–11.42) |
| `([ i ] future) value` | 15 workers | 50000 | 467.0 (466.0–482.0) | 559.0 (542.0–563.0) | 9.34 (9.32–9.64) | 11.18 (10.84–11.26) | 9.18 (9.16–9.48) | 11.00 (10.68–11.10) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 745.0 (730.0–748.0) | 942.0 (909.0–945.0) | 14.90 (14.60–14.96) | 18.84 (18.18–18.90) | 14.74 (14.44–14.80) | 18.66 (18.02–18.74) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 137.0 (136.0–139.0) | 168.0 (157.0–170.0) | 6.85 (6.80–6.95) | 8.40 (7.85–8.50) | 6.69 (6.64–6.79) | 8.24 (7.69–8.32) |

_rounds: k16-cores 3, k16-smt 3_

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: k32-cores | inline loop, ms: k32-smt | elapsed, ms: k32-cores | elapsed, ms: k32-smt | speed-up over the inline loop: k32-cores | speed-up over the inline loop: k32-smt |
|---:|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 µs | 32 | outside a transaction (M4) | - | 351.0 (349.0–351.0) | 352.0 (330.0–355.0) | 47.0 (47.0–48.0) | 64.0 (63.0–64.0) | 7.43× (7.31–7.47) | 5.50× (5.24–5.55) |
| 1 µs | 32 | inside, window 0 | - | 352.0 (348.0–353.0) | 352.0 (332.0–353.0) | 749.0 (740.0–760.0) | 760.0 (719.0–764.0) | 0.47× (0.46–0.48) | 0.46× (0.46–0.46) |
| 1 µs | 32 | inside, window 16 | - | 348.0 (344.0–352.0) | 351.0 (329.0–354.0) | 570.0 (569.0–570.0) | 594.0 (571.0–596.0) | 0.61× (0.60–0.62) | 0.59× (0.58–0.60) |
| 10 µs | 32 | outside a transaction (M4) | - | 1 329.0 (1 327.0–1 351.0) | 1 359.0 (1 275.0–1 364.0) | 67.0 (67.0–68.0) | 109.0 (109.0–109.0) | 19.84× (19.81–19.87) | 12.47× (11.70–12.51) |
| 10 µs | 32 | inside, window 0 | - | 1 343.0 (1 339.0–1 346.0) | 1 355.0 (1 267.0–1 357.0) | 1 567.0 (1 552.0–1 569.0) | 1 556.0 (1 485.0–1 683.0) | 0.86× (0.85–0.87) | 0.85× (0.81–0.87) |
| 10 µs | 32 | inside, window 16 | - | 1 344.0 (1 333.0–1 351.0) | 1 348.0 (1 274.0–1 365.0) | 322.0 (317.0–322.0) | 353.0 (345.0–360.0) | 4.17× (4.14–4.26) | 3.74× (3.69–3.87) |
| 100 µs | 32 | outside a transaction (M4) | - | 1 329.0 (1 315.0–1 332.0) | 1 326.0 (1 245.0–1 333.0) | 53.0 (52.0–53.0) | 86.0 (85.0–87.0) | 25.13× (25.08–25.29) | 15.24× (14.48–15.68) |
| 100 µs | 32 | inside, window 0 | - | 1 321.0 (1 318.0–1 322.0) | 1 322.0 (1 260.0–1 322.0) | 1 430.0 (1 428.0–1 434.0) | 1 428.0 (1 319.0–1 458.0) | 0.92× (0.92–0.92) | 0.93× (0.91–0.96) |
| 100 µs | 32 | inside, window 16 | - | 1 330.0 (1 318.0–1 331.0) | 1 320.0 (1 266.0–1 325.0) | 112.0 (112.0–116.0) | 157.0 (154.0–157.0) | 11.88× (11.36–11.88) | 8.41× (8.22–8.44) |

_rounds: k32-cores 3, k32-smt 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: k32-cores | inline loop, ms: k32-smt | futures, ms: k32-cores | futures, ms: k32-smt | speed-up over the inline loop: k32-cores | speed-up over the inline loop: k32-smt | µs of overhead per future, (futures − inline) / K: k32-cores | µs of overhead per future, (futures − inline) / K: k32-smt |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 279.0 (1 266.0–1 279.0) | 1 286.0 (1 271.0–1 296.0) | 1 889.0 (1 879.0–1 892.0) | 1 891.0 (1 888.0–1 894.0) | 0.68× (0.67–0.68) | 0.68× (0.67–0.69) | 6.13 (6.00–6.23) | 6.02 (5.95–6.23) |
| 10 µs | 100000 (10000) | 32 workers | 1 273.0 (1 269.0–1 278.0) | 1 273.0 (1 268.0–1 276.0) | 719.0 (715.0–720.0) | 810.0 (809.0–814.0) | 1.77× (1.76–1.79) | 1.57× (1.56–1.58) | - | - |
| 100 µs | 10000 (10000) | reference | 1 252.0 (1 242.0–1 261.0) | 1 261.0 (1 259.0–1 262.0) | 1 359.0 (1 357.0–1 361.0) | 1 345.0 (1 345.0–1 372.0) | 0.92× (0.91–0.93) | 0.94× (0.92–0.94) | 10.50 (9.80–11.90) | 8.60 (8.40–11.00) |
| 100 µs | 10000 (10000) | 32 workers | 1 259.0 (1 249.0–1 262.0) | 1 250.0 (1 244.0–1 253.0) | 84.0 (84.0–84.0) | 113.0 (112.0–113.0) | 14.99× (14.87–15.02) | 11.06× (11.01–11.19) | - | - |
| 1 ms | 1000 (1000) | reference | 1 262.0 (1 260.0–1 276.0) | 1 257.0 (1 248.0–1 258.0) | 1 315.0 (1 294.0–1 320.0) | 1 294.0 (1 291.0–1 304.0) | 0.96× (0.95–0.99) | 0.97× (0.96–0.97) | 53.00 (18.00–60.00) | 43.00 (36.00–47.00) |
| 1 ms | 1000 (1000) | 32 workers | 1 244.0 (1 244.0–1 267.0) | 1 262.0 (1 248.0–1 269.0) | 50.0 (50.0–50.0) | 83.0 (83.0–84.0) | 24.88× (24.88–25.34) | 15.04× (15.02–15.29) | - | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: k32-cores | ms: k32-smt | µs per iteration: k32-cores | µs per iteration: k32-smt | added over the bare block, µs: k32-cores | added over the bare block, µs: k32-smt |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 9.0 (8.0–9.0) | 8.0 (8.0–9.0) | 0.18 (0.16–0.18) | 0.16 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 305.0 (301.0–306.0) | 303.0 (303.0–303.0) | 6.10 (6.02–6.12) | 6.06 (6.06–6.06) | 5.92 (5.84–5.96) | 5.90 (5.88–5.90) |
| `(Task execute: [ i ]) value` | reference | 50000 | 220.0 (220.0–220.0) | 225.0 (218.0–225.0) | 4.40 (4.40–4.40) | 4.50 (4.36–4.50) | 4.22 (4.22–4.24) | 4.32 (4.20–4.34) |
| `([ i ] future) value` | reference | 50000 | 179.0 (179.0–181.0) | 181.0 (181.0–185.0) | 3.58 (3.58–3.62) | 3.62 (3.62–3.70) | 3.40 (3.40–3.46) | 3.46 (3.44–3.54) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 466.0 (464.0–470.0) | 461.0 (460.0–464.0) | 9.32 (9.28–9.40) | 9.22 (9.20–9.28) | 9.14 (9.10–9.24) | 9.06 (9.04–9.10) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 112.0 (111.0–112.0) | 111.0 (111.0–111.0) | 5.60 (5.55–5.60) | 5.55 (5.55–5.55) | 5.42 (5.37–5.44) | 5.39 (5.37–5.39) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–8.0) | 9.0 (8.0–9.0) | 0.16 (0.16–0.16) | 0.18 (0.16–0.18) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 281.0 (274.0–283.0) | 277.0 (273.0–279.0) | 5.62 (5.48–5.66) | 5.54 (5.46–5.58) | 5.46 (5.32–5.50) | 5.36 (5.30–5.40) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 219.0 (219.0–220.0) | 220.0 (219.0–221.0) | 4.38 (4.38–4.40) | 4.40 (4.38–4.42) | 4.22 (4.22–4.24) | 4.22 (4.22–4.24) |
| `([ i ] future) value` | 1 worker | 50000 | 182.0 (181.0–182.0) | 183.0 (182.0–184.0) | 3.64 (3.62–3.64) | 3.66 (3.64–3.68) | 3.48 (3.46–3.48) | 3.50 (3.46–3.50) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 463.0 (456.0–464.0) | 464.0 (463.0–471.0) | 9.26 (9.12–9.28) | 9.28 (9.26–9.42) | 9.10 (8.96–9.12) | 9.10 (9.10–9.24) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 105.0 (105.0–111.0) | 106.0 (106.0–107.0) | 5.25 (5.25–5.55) | 5.30 (5.30–5.35) | 5.09 (5.09–5.39) | 5.14 (5.12–5.17) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 9.0 (8.0–9.0) | 8.0 (8.0–8.0) | 0.18 (0.16–0.18) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 391.0 (389.0–398.0) | 625.0 (616.0–625.0) | 7.82 (7.78–7.96) | 12.50 (12.32–12.50) | 7.64 (7.60–7.80) | 12.34 (12.16–12.34) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 250.0 (241.0–260.0) | 463.0 (458.0–465.0) | 5.00 (4.82–5.20) | 9.26 (9.16–9.30) | 4.82 (4.64–5.04) | 9.10 (9.00–9.14) |
| `([ i ] future) value` | 15 workers | 50000 | 256.0 (248.0–267.0) | 464.0 (457.0–474.0) | 5.12 (4.96–5.34) | 9.28 (9.14–9.48) | 4.94 (4.80–5.16) | 9.12 (8.98–9.32) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 521.0 (517.0–522.0) | 739.0 (720.0–786.0) | 10.42 (10.34–10.44) | 14.78 (14.40–15.72) | 10.24 (10.18–10.26) | 14.62 (14.24–15.56) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 115.0 (107.0–118.0) | 136.0 (135.0–137.0) | 5.75 (5.35–5.90) | 6.80 (6.75–6.85) | 5.57 (5.17–5.74) | 6.64 (6.59–6.69) |

_rounds: k32-cores 3, k32-smt 3_

**scaling (Q.1, Q.2): G.5's program inside `Transaction atomic:`, through `manytalk run`**

| body | workers | operation | µs per invocation, (elapsed − inline) / K | inline loop, ms: free | inline loop, ms: k64-smt | elapsed, ms: free | elapsed, ms: k64-smt | speed-up over the inline loop: free | speed-up over the inline loop: k64-smt |
|---:|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 µs | 64 | outside a transaction (M4) | - | 338.0 (333.0–341.0) | 332.0 (330.0–353.0) | 40.0 (40.0–41.0) | 46.0 (45.0–47.0) | 8.32× (8.24–8.53) | 7.33× (7.22–7.51) |
| 1 µs | 64 | inside, window 0 | - | 332.0 (331.0–332.0) | 336.0 (330.0–346.0) | 719.0 (719.0–741.0) | 729.0 (724.0–767.0) | 0.46× (0.45–0.46) | 0.46× (0.45–0.46) |
| 1 µs | 64 | inside, window 16 | - | 327.0 (327.0–330.0) | 328.0 (328.0–351.0) | 561.0 (556.0–563.0) | 559.0 (553.0–575.0) | 0.59× (0.58–0.59) | 0.59× (0.59–0.61) |
| 10 µs | 64 | outside a transaction (M4) | - | 1 283.0 (1 277.0–1 288.0) | 1 269.0 (1 267.0–1 337.0) | 49.0 (49.0–49.0) | 66.0 (66.0–67.0) | 26.18× (26.06–26.29) | 19.20× (18.94–20.26) |
| 10 µs | 64 | inside, window 0 | - | 1 269.0 (1 266.0–1 297.0) | 1 280.0 (1 276.0–1 332.0) | 1 479.0 (1 473.0–1 574.0) | 1 513.0 (1 466.0–1 557.0) | 0.86× (0.80–0.88) | 0.86× (0.85–0.87) |
| 10 µs | 64 | inside, window 16 | - | 1 276.0 (1 272.0–1 279.0) | 1 268.0 (1 260.0–1 339.0) | 322.0 (320.0–322.0) | 324.0 (318.0–326.0) | 3.97× (3.96–3.98) | 3.99× (3.87–4.13) |
| 100 µs | 64 | outside a transaction (M4) | - | 1 259.0 (1 252.0–1 264.0) | 1 256.0 (1 242.0–1 312.0) | 41.0 (41.0–41.0) | 52.0 (52.0–53.0) | 30.71× (30.54–30.83) | 23.88× (23.70–25.23) |
| 100 µs | 64 | inside, window 0 | - | 1 252.0 (1 244.0–1 254.0) | 1 250.0 (1 244.0–1 316.0) | 1 357.0 (1 347.0–1 362.0) | 1 354.0 (1 339.0–1 422.0) | 0.92× (0.92–0.93) | 0.93× (0.92–0.93) |
| 100 µs | 64 | inside, window 16 | - | 1 253.0 (1 245.0–1 254.0) | 1 251.0 (1 245.0–1 321.0) | 117.0 (117.0–120.0) | 120.0 (117.0–121.0) | 10.64× (10.45–10.71) | 10.69× (10.29–11.01) |

_rounds: free 3, k64-smt 3_

**explicit scheduling overhead (§34.4): ADR-011's futures demo, K futures from one producer, through
`manytalk run`**

| body | futures (batch) | executor | inline loop, ms: free | inline loop, ms: k64-smt | futures, ms: free | futures, ms: k64-smt | speed-up over the inline loop: free | speed-up over the inline loop: k64-smt | µs of overhead per future, (futures − inline) / K: free | µs of overhead per future, (futures − inline) / K: k64-smt |
|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 µs | 100000 (10000) | reference | 1 280.0 (1 268.0–1 294.0) | 1 284.0 (1 275.0–1 361.0) | 1 901.0 (1 887.0–1 910.0) | 1 912.0 (1 877.0–1 997.0) | 0.67× (0.67–0.68) | 0.68× (0.67–0.68) | 6.19 (6.16–6.21) | 6.28 (6.02–6.36) |
| 10 µs | 100000 (10000) | 64 workers | 1 278.0 (1 269.0–1 287.0) | 1 284.0 (1 284.0–1 350.0) | 728.0 (728.0–739.0) | 725.0 (723.0–728.0) | 1.74× (1.73–1.77) | 1.78× (1.77–1.85) | - | - |
| 100 µs | 10000 (10000) | reference | 1 253.0 (1 249.0–1 256.0) | 1 272.0 (1 244.0–1 317.0) | 1 351.0 (1 340.0–1 365.0) | 1 377.0 (1 347.0–1 419.0) | 0.93× (0.92–0.93) | 0.92× (0.92–0.93) | 9.80 (9.10–10.90) | 10.30 (10.20–10.50) |
| 100 µs | 10000 (10000) | 64 workers | 1 250.0 (1 243.0–1 267.0) | 1 257.0 (1 248.0–1 343.0) | 86.0 (86.0–87.0) | 87.0 (86.0–87.0) | 14.53× (14.29–14.73) | 14.62× (14.34–15.44) | - | - |
| 1 ms | 1000 (1000) | reference | 1 300.0 (1 274.0–1 307.0) | 1 305.0 (1 273.0–1 319.0) | 1 306.0 (1 299.0–1 307.0) | 1 321.0 (1 301.0–1 376.0) | 1.00× (0.98–1.00) | 0.98× (0.96–0.99) | 0.00 (-1.00–32.00) | 28.00 (16.00–57.00) |
| 1 ms | 1000 (1000) | 64 workers | 1 265.0 (1 260.0–1 279.0) | 1 260.0 (1 247.0–1 349.0) | 33.0 (33.0–34.0) | 45.0 (45.0–46.0) | 38.18× (37.62–38.33) | 27.71× (27.39–29.98) | - | - |

**explicit scheduling overhead (§34.4): request, task, future and fork round trips one at a time,
through `manytalk run`**

| round trip | executor | iterations | ms: free | ms: k64-smt | µs per iteration: free | µs per iteration: k64-smt | added over the bare block, µs: free | added over the bare block, µs: k64-smt |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| the bare block, `[ i ] value` | reference | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | reference | 50000 | 305.0 (301.0–310.0) | 305.0 (302.0–328.0) | 6.10 (6.02–6.20) | 6.10 (6.04–6.56) | 5.94 (5.86–6.04) | 5.94 (5.88–6.40) |
| `(Task execute: [ i ]) value` | reference | 50000 | 218.0 (217.0–220.0) | 226.0 (218.0–234.0) | 4.36 (4.34–4.40) | 4.52 (4.36–4.68) | 4.20 (4.18–4.24) | 4.36 (4.20–4.52) |
| `([ i ] future) value` | reference | 50000 | 180.0 (180.0–186.0) | 186.0 (181.0–192.0) | 3.60 (3.60–3.72) | 3.72 (3.62–3.84) | 3.44 (3.44–3.56) | 3.56 (3.46–3.68) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | reference | 50000 | 461.0 (460.0–469.0) | 462.0 (460.0–491.0) | 9.22 (9.20–9.38) | 9.24 (9.20–9.82) | 9.06 (9.04–9.22) | 9.08 (9.04–9.66) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | reference | 20000 | 111.0 (109.0–113.0) | 111.0 (111.0–122.0) | 5.55 (5.45–5.65) | 5.55 (5.55–6.10) | 5.39 (5.29–5.49) | 5.39 (5.39–5.94) |
| the bare block, `[ i ] value` | 1 worker | 50000 | 8.0 (8.0–8.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.16) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 1 worker | 50000 | 289.0 (284.0–293.0) | 291.0 (275.0–292.0) | 5.78 (5.68–5.86) | 5.82 (5.50–5.84) | 5.62 (5.52–5.70) | 5.66 (5.34–5.68) |
| `(Task execute: [ i ]) value` | 1 worker | 50000 | 220.0 (220.0–222.0) | 221.0 (220.0–235.0) | 4.40 (4.40–4.44) | 4.42 (4.40–4.70) | 4.24 (4.24–4.28) | 4.26 (4.24–4.54) |
| `([ i ] future) value` | 1 worker | 50000 | 183.0 (181.0–184.0) | 183.0 (182.0–194.0) | 3.66 (3.62–3.68) | 3.66 (3.64–3.88) | 3.50 (3.46–3.52) | 3.50 (3.48–3.72) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 1 worker | 50000 | 465.0 (455.0–465.0) | 468.0 (462.0–490.0) | 9.30 (9.10–9.30) | 9.36 (9.24–9.80) | 9.14 (8.94–9.14) | 9.20 (9.08–9.64) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 1 worker | 20000 | 106.0 (104.0–107.0) | 106.0 (105.0–112.0) | 5.30 (5.20–5.35) | 5.30 (5.25–5.60) | 5.14 (5.04–5.19) | 5.14 (5.09–5.44) |
| the bare block, `[ i ] value` | 15 workers | 50000 | 8.0 (8.0–9.0) | 8.0 (8.0–8.0) | 0.16 (0.16–0.18) | 0.16 (0.16–0.16) | 0.00 (0.00–0.00) | 0.00 (0.00–0.00) |
| an actor request round trip, `(ref request: #yourself) value` | 15 workers | 50000 | 402.0 (395.0–460.0) | 403.0 (376.0–411.0) | 8.04 (7.90–9.20) | 8.06 (7.52–8.22) | 7.88 (7.74–9.02) | 7.90 (7.36–8.06) |
| `(Task execute: [ i ]) value` | 15 workers | 50000 | 260.0 (240.0–294.0) | 245.0 (241.0–249.0) | 5.20 (4.80–5.88) | 4.90 (4.82–4.98) | 5.04 (4.64–5.70) | 4.74 (4.66–4.82) |
| `([ i ] future) value` | 15 workers | 50000 | 265.0 (255.0–315.0) | 248.0 (245.0–257.0) | 5.30 (5.10–6.30) | 4.96 (4.90–5.14) | 5.14 (4.94–6.12) | 4.80 (4.74–4.98) |
| `TaskScope run:` with one `fork: [ i ]` and its `join` | 15 workers | 50000 | 532.0 (526.0–583.0) | 538.0 (517.0–553.0) | 10.64 (10.52–11.66) | 10.76 (10.34–11.06) | 10.48 (10.36–11.48) | 10.60 (10.18–10.90) |
| the forks of one scope, `scope fork: [ i ]`, and one `join` (per fork) | 15 workers | 20000 | 118.0 (105.0–119.0) | 109.0 (106.0–113.0) | 5.90 (5.25–5.95) | 5.45 (5.30–5.65) | 5.74 (5.09–5.77) | 5.29 (5.14–5.49) |

_rounds: free 3, k64-smt 3_

### Where `smt`'s interpreter pair runs (P3.1's finding 8; data, no hold)

P3.1's smoke run read the interpreter's SMT yield here at 1.12× where the in-process integer pair
read 1.44×, and its finding 8 asked where the two `manytalk` processes of the pair run: on Windows
they are placed only by the mask they inherit from `cmd /c start /b /wait /affinity`, never read
back. The bench's own child (`--smt-child interp,interp`) was started as the bench starts it and
watched from outside, on a machine reading 1.7 to 1.8 % (2026-11-02, 18:10 to 18:20): each process's
groups and mask, each thread's group affinity and ideal processor, and every logical processor's
load from the pair's start to its first exit (the raw processor counters).

- Both processes of (B) inherit the child's mask `3` in the child's one group — group 0 in 4 of the
  12 runs, group 1 in 8, as Windows chose (P3.1's finding 2) —, every thread's affinity the same,
  the ideal processors the core's two threads in turn; both logical processors of that core read
  98.4 to 100 % busy to the first exit. (C), mask `5`: the first threads of two cores busy, their
  siblings idle (at most 3 %); (A), mask `1`: one logical processor busy.
- The yield stays where P3.1 read it, and moves neither when each process is pinned to its own
  thread of the core (its mask set to `1` and `2` as soon as it appeared, one copy a logical
  processor) nor much with the zeroed semispaces of V4:

| the interpreter's loop, 4 million sends, per copy, s | (A) alone | (B) one core's two threads | (C) two cores of a slice | yield (B)/(A) |
|---|---:|---:|---:|---:|
| the checkout's build | 1.161, 1.200, 1.172 | 2.028 to 2.090 (5 runs) | 1.128 to 1.194 | 1.13× |
| the same, each process pinned to its own thread | — | 2.020 to 2.143 (3 runs) | 1.137, 1.170 | 1.12× |
| V4's default (`v4\b0`) | 1.164 | 2.078 to 2.104 (2 runs) | 1.173, 1.186 | 1.11× |
| `zeroed-semispaces` (`v4\b1`) | 1.030 | 1.718 to 1.735 (2 runs) | 1.024, 1.062 | 1.19× |

The yield is twice (A)'s median over the median of (B)'s runs, a run's time the mean of its two
copies, as the bench computes it.

Each `manytalk run` holds seven threads under the reference executor, its main thread 690 to 920 ms
of each 0.9 s and the six others 0 to 125 ms (Windows' tick-quantized accounting). Once in about 25
such processes ProBalance lowered a single-threaded `manytalk.exe` alone on one logical processor to
below normal for its last second (an (A) run, 1.200 s).

## The platform study (ADR-025): the three machines compared

*Slice WS-P3.5 writes this section once the three above are in (ADR-025 A.2, A.3, F.4).*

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
# The §34.4 baseline, pass 1 (slice WS-P1.1), one group of sections per hold of the measuring lock,
# each from a quiet reading; the repeats pass the image the bench built (--image, an absolute path):
cargo bench -p mt-conformance --bench tm_costs
cargo bench -p mt-conformance --bench commit_clock
cargo bench -p mt-conformance --bench tx_costs -- --fi-manytalk <dir>/fi-target/release/manytalk \
    --base-manytalk <dir>/e4b4bfb-target/release/manytalk --base-image <dir>/e4b4bfb.mtimage
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only layers,members,reads,parks
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only recovery,acceptor,witness,heap
cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only conflict
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only futures
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only contexts,publication
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only horizon
cargo bench -p mt-conformance --bench gc_costs -- --runs 5
# a row over eight environment sizes: the command run once per size, the environment grown by one
# variable of 0 to 3 584 bytes in steps of 512 (the bench's and every `manytalk run`'s stack moves):
for pad in 0 512 1024 1536 2048 2560 3072 3584; do
  P11_PAD=$(printf '%*s' $pad '' | tr ' ' x) cargo bench -p mt-conformance --bench tx_costs -- \
      --runs 3 --only detection,failures,plain --fi-manytalk … --base-manytalk … --base-image …
done
# the `Plain` loop's image cross-check: this binary over C8.0's corpus (270a85f) against its own image
git archive --format=tar --output=<dir>/c80.tar 270a85f corpus && tar -xf <dir>/c80.tar -C <dir>/c80
target/release/manytalk build <dir>/c80/corpus -o <dir>/c80.mtimage
cargo bench -p mt-conformance --bench tx_costs -- --only plain --image <abs>/target/release/tx-costs-kernel.mtimage \
    --base-manytalk <abs>/target/release/manytalk --base-image <dir>/c80.mtimage
# pass 2 (WS-A11.1 merged): 4ff745d's binary and image beside the merged tree's
git archive 4ff745d | tar -x -C <dir>/src-4ff745d
(cd <dir>/src-4ff745d && CARGO_TARGET_DIR=<dir>/target-4ff745d cargo build --release -p manytalk)
<dir>/target-4ff745d/release/manytalk build <dir>/src-4ff745d/corpus -o <dir>/base-4ff745d.mtimage
cargo bench -p mt-conformance --bench family_costs -- --runs 3 --only scaling --workers 15 \
    [--manytalk <dir>/target-4ff745d/release/manytalk --image <dir>/base-4ff745d.mtimage]
cargo bench -p mt-conformance --bench tx_costs -- --only plain --image <abs>/target/release/tx-costs-kernel.mtimage \
    --base-manytalk <dir>/target-4ff745d/release/manytalk --base-image <dir>/base-4ff745d.mtimage
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only parks
# the soak's own wall time (E.4 h's denominator) over the gate's soak filters
manytalk test --image <image> --parallel --seeds 1..100 <the --filter list of scripts/stage6-gate.sh's soak_filters>
# a browser session: `manytalk serve --port 8799` over a fresh image, `RuntimeDiagnostics tagBudget`
# through the WebSocket protocol (eval.evaluate) before and after ten minutes of
# `MT_DEVTOOLS_PORT=9345 python3 tools/browser_check.py [--two-tabs|--regions|--attempts|--edit] <url> <png>`
# E.4's experiments and the release profile (slice WS-P1.2), one group per hold of the measuring lock,
# each from a quiet reading; every binary a release build from a `git archive` of the commit its
# table names, in a target directory of its own (main 1d12046's: <base>), over <base>'s image unless
# a table names another; the benches' binaries run directly, their `manytalk` passed:
# (a) the counts: the measuring build (3fa4479) over each workload, each report appended to a file
cargo build --release --features barrier-stats -p manytalk
MANYTALK_BARRIER_STATS=<file> manytalk test --image <image> [--parallel]
MANYTALK_BARRIER_STATS=<file> manytalk run --image <image> --workers 15|1 [--speculation-window 16] --eval <G.5's doit>
MANYTALK_BARRIER_STATS=<file> manytalk test --image <image> --parallel --seeds 1..20 <the soak's filters>
MANYTALK_BARRIER_STATS=<file> manytalk serve --image <image> --port 8799 < <a FIFO, closed to stop it>
MT_DEVTOOLS_PORT=9345 python3 tools/browser_check.py --edit <url> <png>
# (a) the flag: each prototype's binary builds the flagged image from the same corpus, and runs both
<prototype's manytalk> build <base's corpus> -o <flag.mtimage>
cargo bench -p mt-conformance --bench tx_costs -- --runs 5 --only plain|rollback|g5 \
    --build base=<manytalk>,<image> --build bound-control=<f63ab9d's manytalk>,<image> \
    --build bound=<f63ab9d's manytalk>,<flag.mtimage> --build sound-control=… --build sound=…
# (b), (f), F.4
cargo bench -p mt-conformance --bench sched_costs -- --runs 5 --only strings|subdivisions|classSide
# (c): af5dd54, 0b4bf2d (`#[inline]`) and af5dd54 under thin LTO, each from an empty target directory
CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_BENCH_LTO=thin cargo build --release -p manytalk
<each build's tm_costs> --only ordinary,transactional --runs 3      # the three in turn, round by round
cargo bench -p mt-conformance --bench tx_costs -- --runs 5 --only rollback,detection,failures,plain \
    --build current=… --build inline=… --build thin-lto=…
# round 1's in-attempt cost: 92b886f and 31c3341, each also with 0b4bf2d's diff (`patch -p1`), over
# 92b886f's image, at environment sizes of 0, 1 024, 2 048 and 3 072 bytes
P11_PAD=… cargo bench -p mt-conformance --bench tx_costs -- --runs 3 --only rollback \
    --build x2.1=… --build a10.2=… --build x2.1+inline=… --build a10.2+inline=…
# (g) and `parks`
cargo bench -p mt-conformance --bench gc_costs -- --runs 5 --only burst|roots
cargo bench -p mt-conformance --bench gc_costs -- --runs 1 --only soak
cargo bench -p mt-conformance --bench family_costs -- --runs 5 --only parks --parks-members 2000|10000
cargo build --profile profiling -p manytalk
target/profiling/manytalk run --image <image> --workers 1 --speculation-window 0|16 --eval <parks' doit, five rounds> &
sample <its pid> 4 -file <report>
# ManyTalk 0.1's baseline on the release candidate (slice WS-P1.3): every binary a release build of a
# `git archive` of its commit (554287f, 32e8193, b2dc524, e4b4bfb) in a target directory of its own,
# over the image it builds from its own corpus; the candidate's bench binaries run directly; one
# group per hold of the measuring lock, each command from a quiet reading
git archive --format=tar --output=<dir>/src-<c>.tar <c> && tar -xf <dir>/src-<c>.tar -C <dir>/src-<c>
CARGO_TARGET_DIR=<dir>/target-<c> cargo build --release -p manytalk --manifest-path <dir>/src-<c>/Cargo.toml
<dir>/target-<c>/release/manytalk build <dir>/src-<c>/corpus -o <dir>/img-<c>.mtimage
CARGO_TARGET_DIR=<dir>/target-554287f cargo bench -p mt-conformance --no-run --manifest-path <dir>/src-554287f/Cargo.toml
CARGO_TARGET_DIR=<dir>/fi-target cargo build --release --features fault-injection -p manytalk --manifest-path <dir>/src-554287f/Cargo.toml
<tm_costs>; <commit_clock>
<tx_costs> --runs 5 --build cand=<cand>,<cand image> --build p12=<32e8193's>,<its image> \
    --fi-manytalk <dir>/fi-target/release/manytalk --fi-image <cand image> \
    --base-manytalk <e4b4bfb's> --base-image <its image>
<family_costs> --runs 3 --only scaling --manytalk <cand> --image <cand image>
<family_costs> --runs 5 --only conflict | layers,members | reads | recovery,acceptor,witness,heap ...
<family_costs> --runs 5 --only parks --parks-members 2000,10000 --manytalk <cand> --image <cand image>
<sched_costs> --runs 5 --only futures | contexts | publication | classSide --manytalk <cand> --image <cand image>
<sched_costs> --runs 5 --only strings --offsets 8 --build cand=… --build p12=…
<sched_costs> --runs 5 --only subdivisions --build cand=… --build p12=…
<sched_costs> --runs 5 --only horizon ...   # its soak class that waits forever ends at `run`'s step budget
<gc_costs> --runs 5 --only heap,roots,rate,serial,burst; <gc_costs> --runs 1 --only soak
manytalk test --image <cand image> --parallel --seeds 1..100 <the --filter list of scripts/stage6-gate.sh's soak_filters>
# the checks as slice A11.4 measured D38's number: family_costs' `scaling` doit through
# `manytalk run --workers 15 [--speculation-window 16] --eval <G.5's doit>`, the candidate, 32e8193
# and b2dc524 alternating run by run, one warm-up each, medians of 5
# a row over environment sizes: the builds alternating run by run at MT_PAD 0, 1 280 and 2 560 bytes;
# an in-process section with the bench's own environment grown (P11_PAD of N bytes)
# E.4 (a)'s counts: the measuring build of 554287f over the suite, G.5 and the soak's 20 seeds
CARGO_TARGET_DIR=<dir>/target-stats cargo build --release --features barrier-stats -p manytalk --manifest-path <dir>/src-554287f/Cargo.toml
MANYTALK_BARRIER_STATS=<file> <dir>/target-stats/release/manytalk test --image <cand image> [--parallel]
# the release gate's step 5 under the measuring lock
MT_MEASURING_LOCK=<the lock file> python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --with-benches
# the baseline re-checked on the release tree (slice WS-P1.4): the release tree's binaries a release
# build of a `git archive` of 9b2c121 in a target directory of its own (its `manytalk` and its
# measuring build byte-identical to the candidate's), the candidate's binaries and image P1.3's own;
# one group per hold, every command from a quiet reading of its own
CARGO_TARGET_DIR=<dir>/target-9b2c121 cargo build --release -p manytalk --manifest-path <dir>/src-9b2c121/Cargo.toml
CARGO_TARGET_DIR=<dir>/target-9b2c121 cargo bench -p mt-conformance --no-run --manifest-path <dir>/src-9b2c121/Cargo.toml
<dir>/target-9b2c121/release/manytalk build <dir>/src-9b2c121/corpus -o <dir>/img-9b2c121.mtimage
# the checks as P1.3 measured them, the release tree and the candidate alternating run by run
<family_costs> --runs 3 --only scaling --manytalk <rel> --image <rel image>
<sched_costs> --runs 5 --only horizon --manytalk <rel> --image <rel image>
manytalk test --image <image> --parallel --seeds 1..100 <the soak's filters>   # rel, cand, cand, rel
<gc_costs> --runs 1 --only soak | --runs 5 --only heap,roots --manytalk <m> --image <i>   # each tree's own bench binary, alternating
CARGO_TARGET_DIR=<dir>/target-stats cargo build --release --features barrier-stats -p manytalk --manifest-path <dir>/src-9b2c121/Cargo.toml
MANYTALK_BARRIER_STATS=<file> <dir>/target-stats/release/manytalk test --image <rel image> [--parallel] [--seeds 1..20 <the soak's filters>]
python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md
# ManyTalk 0.1 on a second machine (slice WS-P1.5): on studio1, an Apple M3 Ultra, in
# ~/dev/ManyTalk-release with CARGO_HOME and TMPDIR inside it; the clone from GitHub; every binary
# a release build of a `git archive` of its commit (36770fa, 32e8193, b2dc524, e4b4bfb) in a target
# directory of its own; one group per hold of studio1's measuring lock, every command from a quiet
# reading of its own
git clone git@github.com:bojingler/ManyTalk.git ~/dev/ManyTalk-release/ManyTalk
MT_DEVTOOLS_PORT=9341 MT_MEASURING_LOCK=<studio1's lock> nohup scripts/release-gate.sh --seeds 1000 --with-benches
git -C <clone> archive --format=tar <c> | tar -xf - -C <dir>/src-<c>
CARGO_TARGET_DIR=<dir>/target-<c> cargo build --release -p manytalk --manifest-path <dir>/src-<c>/Cargo.toml
<family_costs> --runs 3 --only scaling --workers 1,2,4,8,15,23,31 --manytalk <rel> --image <rel image>
<family_costs> --runs 5 --only conflict --workers 1,2,4,8,15,23,31 --manytalk <rel> --image <rel image>
<sched_costs> --runs 5 --only futures | subdivisions --workers 1,2,4,8,15,23,31 ...
<gc_costs> --runs 5 --only heap,roots,rate,serial,burst --workers 1,2,4,8,15,23,31 ...
manytalk test --image <image> --parallel [--workers 15] --seeds 1..100 <the soak's filters>
# the checks as the candidate's section measured them: on 15 workers the release tree, 32e8193 and
# b2dc524 alternating run by run, on 23 and 31 workers the release tree; at three environment sizes
manytalk run --workers 15|23|31 [--speculation-window 16] --eval <G.5's doit>
MANYTALK_BARRIER_STATS=<file> <dir>/target-stats/release/manytalk test --image <rel image> [--parallel | --workers 15] [--seeds 1..20 <the soak's filters>]
# the browser legs from the release machine's Chrome, each throw-away server on studio1 through an
# SSH tunnel: browser_legs.py's --manytalk a wrapper that picks a port P free on both ends and execs
# ssh -o ExitOnForwardFailure=yes -L P:127.0.0.1:P studio1 'manytalk serve --image <gate image> --port P'
MT_DEVTOOLS_PORT=9348 python3 tools/browser_legs.py --manytalk <the wrapper> --image <gate image> --out <dir> -- <flag>
# the workers' idle wait, an A/B experiment (slice WS-A11.6): the slice's branch (09d483f) and main
# 100b034, each a release build of a `git archive` in a target directory of its own on each machine,
# over the release image; the arms by environment, every arm's padded to one size (MT_PAD), the arms
# alternating run by run, every run bracketed by CPU readings; the stats over the operation alone
[MT_SCHED_JITTER=0.1|0.5 MT_SCHED_JITTER_SEED=<n>] [MT_SCHED_SPIN=64,4096,0|64,32768,0] \
    [MT_SCHED_QOS=interactive] [MT_SCHED_STATS=1] \
    manytalk run --workers 2..31 [--speculation-window 16] --eval <G.5's doit, or its operation x3>
pingpong <pairs> 2000 1000 '<the device tree's CPU map>'   # the scratch hand-off probe
# M8's pass 1 of the flag-off baseline on the M8.0 base (slice WS-P2.1): every binary a release
# build of a `git archive` of its commit in a target directory of its own (paths of equal length):
# 9e0b819 (M8.0's merge; `manytalk`, and with --features fault-injection and barrier-stats), e773b04
# (the slice's benches over 9e0b819's runtime: its `manytalk` byte-identical to 9e0b819's), 9b2c121
# (the release tree, P1.4's; its `manytalk` and benches) and e4b4bfb; each image built by its own
# binary from its own corpus; one group per hold of the measuring lock, every command from a quiet
# reading of its own
CARGO_TARGET_DIR=<dir>/target-<c> cargo build --release -p manytalk --manifest-path <dir>/src-<c>/Cargo.toml
CARGO_TARGET_DIR=<dir>/target-<c> cargo bench -p mt-conformance --no-run --manifest-path <dir>/src-<c>/Cargo.toml
<dir>/target-<c>/release/manytalk build <dir>/src-<c>/corpus -o <dir>/img-<c>.mtimage
<family_costs> --runs 3 --only scaling --warm --manytalk <m80> --image <m80 image>
<family_costs> --runs 5 --only conflict,recovery,acceptor,witness,heap | layers,members,reads ...
<family_costs> --runs 5 --only parks --parks-members 2000,10000 --manytalk <m80> --image <m80 image>
<tm_costs>; <commit_clock>; <the release tree's tm_costs> --only ordinary,transactional
<commit_clock> --kinds cell --ids per-attempt          # the section Hold 5 left, alone in Hold 6
<tx_costs> --runs 5 --build m80=<m80>,<m80 image> --build rel=<rel>,<rel image> \
    --fi-manytalk <m80 fault-injection> --fi-image <m80 image> --base-manytalk <e4b4bfb's> --base-image <its image>
P11_PAD=<0, 1 280 or 2 560 bytes> <tx_costs> --runs 5 --only plain --build m80=… \
    --build m80-over-rel-image=<m80>,<rel image> --build rel=… --build rel-over-m80-image=<rel>,<m80 image> \
    --base-manytalk <e4b4bfb's> --base-image <its image>
<sched_costs> --runs 5 --only futures,contexts,publication,classSide | horizon --manytalk <m80> --image <m80 image>
<sched_costs> --runs 5 --only strings --offsets 8 | subdivisions --build m80=… --build rel=…
<gc_costs> --runs 5 --only heap,roots,rate,serial,burst; <gc_costs> --runs 1 --only soak
manytalk test --image <image> --parallel --seeds 1..100 <the soak's filters>   # m80, then rel
# the checks as P1.3 and P1.4 measured them, cold and warm: the scaling section's doits through
# `manytalk run --workers 15 [--speculation-window 16]`, M8.0 and the release tree alternating run
# by run, one warm-up each, medians of 5; the cold ones again with MT_PAD of 1 280 and 2 560 bytes
MT_PAD=<size> manytalk run --image <image> --workers 15 [--speculation-window 16] --eval <the doit>
# the rows that moved across sessions, beside the release tree: the same bench with each binary
# and image, alternating invocation by invocation
<family_costs> --runs 5 --only members --manytalk <m80 | rel> --image <its image>
<sched_costs> --runs 5 --only futures-loops | publication --manytalk <m80 | rel> --image <its image>
# E.4 (a)'s counts: M8.0's measuring build over the suite, G.5 and the soak's 20 seeds, at the end
# of a hold under the lock, without waiting for quiet readings (counts do not depend on the load)
MANYTALK_BARRIER_STATS=<file> <dir>/stats-9e0b819/release/manytalk test --image <m80 image> [--parallel] [--seeds 1..20 <the soak's filters>]
# restricted Level 0's sibling section: the `idle` row measured, the other sections run
<level0_costs> --runs 5 --only idle --manytalk <m80> --image <m80 image>     # --pads 0,1280,2560 by default
<level0_costs> --runs 5 --only attempt,handoff,thrash,collect --manytalk <m80> --image <m80 image>
<level0_costs> --quick --only kernels,corpus
# restricted Level 0's sibling section, pass 2 (slice WS-P2.2): every binary a release build of a
# `git archive` of c28a66e in a directory of its own, sources and targets at paths of the same
# length (src-NAME, target-NAME), each over the image it built; the scratch builds nosupzo
# (`level0_learn`'s zero-overlap lesson off) and fullfst (WS-L1.3's try 2) from the same archive
# with their one change, never merged; one group per hold of the measuring lock, every command from
# a quiet reading of its own, every timed run bracketed by CPU readings (the bench's Bracketer)
git archive --format=tar --output=<dir>/src-c28a66e.tar c28a66e && tar -xf <dir>/src-c28a66e.tar -C <dir>/src-<NAME>
CARGO_TARGET_DIR=<dir>/target-<NAME> cargo build --release -p manytalk --manifest-path <dir>/src-<NAME>/Cargo.toml
CARGO_TARGET_DIR=<dir>/target-c28a66e cargo bench -p mt-conformance --no-run --manifest-path <dir>/src-c28a66e/Cargo.toml
<dir>/target-<NAME>/release/manytalk build <dir>/src-<NAME>/corpus -o <dir>/img-<NAME>.mtimage
<level0_costs> --runs 5 --only kernels --bodies 100 | --bodies 10,1000 --manytalk <tree> --image <its image>
<level0_costs> --runs 5 --idle-runs 7 --idle-rows plain,rejected,pure --only idle --manytalk <tree> --image <its image>
<level0_costs> --runs 5 --only thrash | attempt,handoff | collect | corpus --manytalk <tree> --image <its image>
<level0_costs> --runs 5 --only attempt,handoff --build tree=… --build nosupzo=… --build fullfst=…
<level0_costs> --runs 5 --only idle --build tree=… --build fullfst=…      # all five idle rows
<family_costs> --runs 3 --only scaling --warm --manytalk <tree> --image <its image>
python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --bench-output <family_costs' output>
P22_PAD=<0, 1 280 or 2 560 bytes> <tx_costs> --runs 5 --only plain --build l0=<tree>,<image> \
    --build m80=<9e0b819's>,<its image> --build rel=<9b2c121's>,<its image> --base-manytalk <e4b4bfb's> --base-image <its image>
<family_costs> --runs 5 --only members --manytalk <tree | m80 | rel> --image <its image>   # alternating invocations
<level0_costs> --runs 5 --only kernels --bodies 100 --ways 4,8 --executors 15 --pads 0,1280,2560
<level0_costs> --runs 5 --only kernels --bodies 10 --ways 4,8 --executors 15 --build tree=… --build nosupzo=…
# the tests' own durations (the scratch durations.py): the flag off and on alternating run by run,
# each test's `duration_ms` in the results file summed over the tests that pass under both settings
manytalk test --image <image> [--parallel] --coverage -o <results.json> [--level0] [--seeds 1..20 <the soak's filters>]
# Hold 6: the scratch builds floor15 (LEVEL0_FLOOR_NS 15 µs) and bkoff02 (LEVEL0_BACKOFF_MAX 2);
# Hold 7: l14-all (WS-L1.4's eeb47be5 with both); each beside this tree, the builds in turn
<level0_costs> --runs 5 --only kernels --bodies 1,10,100 --ways 4,8 --shapes class --executors 15 --build …
<level0_costs> --runs 5 --only kernels --bodies 10,100 --ways 4,8 --executors 15 --build tree=… --build l14all=…
<level0_costs> --runs 5 --only thrash --executors 15 --build tree=… --build <floor15 and bkoff02 | l14all>=…
<level0_costs> --runs 5 --only idle --idle-rows plain --pads 0 | --idle-rows plain,full --build …
# the §34.4 baseline of 0.2.0 on the release candidate (slice WS-P2.3): every binary a release
# build of a `git archive` of its commit in a target directory of its own (paths of equal length):
# 09ca93fc (the candidate; `manytalk`, its benches, and with --features fault-injection and
# barrier-stats), pass 1's 9e0b819 and e4b4bfb beside it; each image built by its own binary from
# its own corpus; one group per hold of the measuring lock, every command from a quiet reading of
# its own, a command whose section was marked repeated (the scratch hold.py's "tries")
<family_costs> --runs 3 --only scaling --warm --manytalk <cand> --image <cand image>
# the checks' doits, the candidate and M8.0 alternating run by run, every run bracketed and a
# marked run repeated once (P2.2's form); the cold ones again at MT_PAD of 1 280 and 2 560 bytes
[MT_PAD=<size>] manytalk run --image <image> --workers 15 [--speculation-window 16] --eval <the doit>
P23_PAD=<0, 1 280 or 2 560 bytes> <tx_costs> --runs 5 --only plain --build cand=… --build m80=… \
    --base-manytalk <e4b4bfb's> --base-image <its image>
<tx_costs> --runs 5 --only rollback,detection,failures | g5 --build cand=… --build m80=… \
    --fi-manytalk <cand fault-injection> --fi-image <cand image>; <tx_costs> --only retry
<tm_costs>; <M8.0's tm_costs> --only ordinary,transactional; <commit_clock>
<family_costs> --runs 5 --only conflict | recovery | acceptor,witness,heap | layers,members | reads
<family_costs> --runs 5 --only parks --parks-members 2000,10000
<family_costs> --runs 5 --only members --manytalk <cand | m80> --image <its image>   # alternating
<sched_costs> --runs 5 --only futures-demo | futures-loops | contexts | publication | classSide | horizon
<sched_costs> --runs 5 --only strings --offsets 8 | subdivisions --build cand=… --build m80=…
<gc_costs> --runs 5 --only heap | roots | rate | serial | burst; <gc_costs> --runs 1 --only soak
manytalk test --image <cand image> --parallel --seeds 1..100 <the soak's filters>
MANYTALK_BARRIER_STATS=<file> <dir>/stats-09ca93f/release/manytalk test --image <cand image> \
    [--parallel] [--seeds 1..20 <the soak's filters>]
# restricted Level 0's sibling section, pass 3 (slice WS-P2.3): the candidate's `manytalk` over its
# image, its own level0_costs; the corpus's tests by the scratch suite_hold.py (WS-C9.1's): the flag
# off and on alternating run by run, every run bracketed, each test's `duration_ms` summed over the
# tests both settings pass
<level0_costs> --runs 5 --only kernels --bodies 10,100 --ways 4,8 --executors 15 --pads 0,1280,2560
<level0_costs> --runs 5 --only kernels --bodies 100
<level0_costs> --runs 5 --only idle --pads 0,1280,2560     # all five rows
<level0_costs> --runs 5 --only thrash | attempt,handoff | collect | corpus
manytalk test --image <image> [--parallel] --coverage -o <results.json> [--level0]
# the release tree's re-check (d2be1fdf, slice WS-P2.3): its binaries and benches built as above,
# the scratch `nosupzo` from the same archive with `record.zero += 1` made `record.zero = 0`
<family_costs> --runs 3 --only scaling --warm --manytalk <fin> --image <fin image>
manytalk run --image <image> --workers 15 [--speculation-window 16] --eval <the doit>   # fin, cand
P23_PAD=<0, 1 280 or 2 560 bytes> <tx_costs> --runs 5 --only plain --build fin=… --build cand=… \
    --base-manytalk <e4b4bfb's> --base-image <its image>
<level0_costs> --runs 5 --only kernels --bodies 10,100 --ways 4,8 --executors 15
<level0_costs> --runs 5 --only thrash | attempt,handoff | idle --pads 0,1280,2560
<level0_costs> --runs 5 --only attempt,handoff --build fin=… --build nosupzo=…
manytalk test --image <image> --parallel --coverage -o <results.json> [--level0] \
    --seeds 1..20 <the soak's filters>
python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md [--with-benches]
```

`-- --quick` makes any of them a smoke run (workloads a sixteenth as long, three runs); `--runs N`
sets the timed runs, `--only a,b` the sections (by name), and `commit_clock` takes `--kinds
cell,stripe` and `--ids blocks,per-attempt`; `family_costs` takes `--manytalk PATH --image PATH`
(WS-F4.3 passed part 1's release binary and its image) and `--workers 1,2,4,8,15` for `scaling` and
`conflict`, whose rows are medians of 3 whatever `--runs` says (ADR-018 G.5's method), and
`--parks-members 2000,10000` for `parks` (slice WS-P1.2); `tx_costs` takes `--build
NAME=MANYTALK,IMAGE`, repeated, which runs `rollback`, `detection`, `failures`, `plain` and `g5` on
every build named — the twins round by round, `plain` and `g5` run by run (slice WS-P1.2);
`sched_costs` and `gc_costs` take `--manytalk PATH --image PATH`, and `sched_costs`'
`subdivisions` `--workers 1,2,4,8,15`. Phase 2 ran each binary under a time limit with the CPU
usage and the load recorded before and after it, and repeated the sections a reading of 5 % or
more had marked once the machine was quiet again. Since slice WS-P2.1 `family_costs` takes
`--warm` for `scaling` (the checks warm), and `level0_costs` takes `--only`, `--workers`, `--runs`,
`--pads` (`idle`'s environment sizes), `--build NAME=MANYTALK,IMAGE` (repeated), `--manytalk PATH
--image PATH` and `--quick`. Since slice WS-P2.2 `level0_costs` brackets every timed run (`--tries
N`, `--brackets off`) and takes `--executors`, `--idle-runs`, `--idle-rows`, `--bodies`, `--ways`,
`--shapes` and `--workload-seeds` (its module documentation); the corpus's per-test durations and
the checks' doits were the scratch drivers' of pass 2, whose commands the lines above give.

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
- **A bench's first section** (pass 1): its opening reading met, again and again, the system's
  bustle after `cargo bench` started the bench and after the bench wrote its image (5 to 10 % for
  two seconds) — the repeats passed the image the bench had built (`--image`), and since this
  slice every bench settles before its first section (`support::settle`: the readings polled until
  one is below 5 %, at most 60 s; `sched_costs` and `gc_costs` again after their image). A
  section's closing reading can likewise meet the kernel reclaiming what a large process held:
  `gc_costs`' heap runs its largest graph first.
- **Other agents** (pass 1): WS-A11.1 and WS-B6.3 built, tested and measured beside this slice under
  the same lock; a group waited up to 25 minutes for a quiet reading, and one debug test started
  during a held lock (19:56–20:20, the `contexts` repeat's closing reading, marked).
- **`gc_costs`' heaps** are built by the invoker alone and collected with the other workers idle:
  the rows measure the copy and the stop of idle workers, not a stop under load (ADR-011: 4.9 µs
  for 16 allocating workers); the objects are 144 bytes because `manytalk run`'s step budget (200
  million) bounds what one worker can build, and a pause per MB depends on the objects' size.
- **`gc_costs`' roots** are traced outside a collection, each source alone, with a visitor that
  counts; inside a collection the visitor copies, so the trace's share of a pause is its walk plus
  the copy of what it reaches, which the pause column holds.
- **`sched_costs`' establishments** are the creator's loop while the children run and settle on
  three other workers: the creator's cost under that contention (the ledger's, the scheduler's
  locks), not an establishment in isolation.
- **Pass 2's machine** (WS-A11.1's rows): macOS 27.2 after the owner's restart, where pass 1 ran on
  27.0, and macOS's indexing after the update (`mediaanalysisd`, `corespotlightd`) and the owner's
  own work coming and going between the readings; the lock was taken first and a quiet reading
  awaited under it (departure 10 of ADR-021's notes of slice P1.1). Where pass 2 compares with pass
  1 it holds the binary fixed — 4ff745d's rebuilt beside the merged tree's for the checks and the
  `Plain` loop —, and 4ff745d's own rows moved by at most 2 % on the new system.
- **The horizon's soak composition** runs every selected test as a `Task` of one `manytalk run` per
  class, three passes, without the checkpoint trace cleared between tests or a test's time limit,
  as `manytalk test` has: its tags per pass are used, its time is not (one class, whose second pass
  waits on a checkpoint its first arrived at, was stopped and is not counted).
- **The measuring build's counts** (slice WS-P1.2, E.4 a) classify a miss by what its context
  remembers: the last 8 distinct tags each way admitted since its last flush. A tag forgotten that
  way would be counted a first use rather than a collision; the counter of forgotten tags stayed 0
  in every workload, so the collision counts are exact. A flush has many causes — a park, a
  safepoint, a grant's acceptance or return — which the counters do not tell apart (they would
  need a hook at each of the runtime's flush sites).
- **The flag's prototype** (E.4 a) sets the flag at lowering, from the bytecodes, in bit 16 of
  `NUM_TEMPS`; the in-image compiler does not, so a method saved from the browser runs unflagged,
  and the upper bound does not honour a grant accepted during an activation that suspends the
  owner's access (the sound variant does: it skips only while its context has not been flushed). A
  built flag would live in the method header proper (ADR-005) and in both compilers, and its
  mechanism's cost — 1.2 % on `Plain` on the slice's tree, nothing on main 1d12046 — moves with the
  binary's layout as much as with its code.
- **`tm_costs` under three builds** (E.4 c) alternates the builds invocation by invocation, each
  run its own median of three, not run by run inside one process: each build is its own bench
  binary.
- **The profile written out is not byte-identical to Cargo's defaults**: an explicit
  `codegen-units = 16` — the default's value — changes the release binary's code by 0.1 % (3 136
  bytes of 3.29 MB of `__text`), most likely because Cargo then folds the setting into every crate's
  metadata hash, which seeds the codegen-unit partitioning: the same code laid out anew, whose
  placement may move a row by the layout effects E.2 names. E.4 (c)'s three builds were measured
  without the section; the slice's tree with it (f520bc9) beside them in the flag's measurement
  (`inline-base`).
- **The holds' quiet** (slice WS-P1.2): macOS's media analysis (`mediaanalysisd`, 3.3–3.6 cores)
  ran for most of the evening; every table comes from a quiet reading, but quiet came in short
  windows, and the groups that met none moved to a later hold.
- **`parks`' profile** is a statistical sample of one worker's operation (1 ms intervals, 4 s): it
  says where the time goes, not what each access costs; the costs are the table's.
- **The release candidate's pass** (slice WS-P1.3): one morning, 2026-10-28 05:10–07:00, four holds
  of the lock and the gate's own; no other agent ran, but macOS's `corespotlightd` woke at about
  three cores for minutes at a time (05:43–05:49 at least) and other bursts came and went, so nine
  sections were marked and repeated — `parks` four times before a run's two readings were both
  under 5 %, its three marked runs within 2 ms a row of the quiet one —; from Hold 3 on every
  command waited for a quiet reading of its own. The checks' script (`manytalk run` alternating
  three builds) brackets each row with readings as the benches do since Hold 1's second run; its
  first run, whose opening reading only the hold took (23.8 %), is left out.
- **Three builds on their own images** (slice WS-P1.3): the candidate (layout 9) runs beside main
  32e8193 and b2dc524 (layout 8), each over the image it built from its own corpus — a layout-8
  binary cannot read the candidate's ASCII kind —, so a difference between them is the tree's, code
  and corpus together, not the binary's alone; where a row differs on code whose path is identical
  it was measured over environment sizes.
- **The in-process rows' layout** (slice WS-P1.3): `family_costs`' `acceptor` and `heap` rows moved
  with the bench binary's environment alone — a family extension three times slower at one of three
  sizes, an in-order relabel 30 % slower in a later session —, as A11.5 found; they are read for
  their direction against pass 1, which two sizes and A11.3's session on main 32e8193 confirm.
- **The horizon's denominators** (slice WS-P1.3): the allocating callbacks' rate is G.5's program
  with one small object a callback, the fastest way a lineage spends tags that 0.1's programs
  have; the soak's is its own wall time over 100 seeds, which grows with the tests it selects (931
  here, 893 in pass 1); the browser session is pass 1's.
- **The release tree's re-check** (slice WS-P1.4): the rows it carries over were measured on the
  candidate's image; on the release tree's, what the boot places after the web assets lies 21 152
  bytes further on — the kind of placement that moves an image-level loop by a point or so (E.2;
  the corpus moves C.1's `Plain` loop) —, which the image-level rows measured again (the checks,
  `scaling`, the collector's) did not show beyond their spread. The candidate's runs beside the
  release tree's are P1.3's binary and image, the binaries byte-identical, so a difference between
  them is the image's alone. macOS's media analysis (`mediaanalysisd`, about three cores) came back
  about every 25 minutes from 11:11 on and, with other bursts, marked twelve runs; each kind of run
  was repeated until it had a quiet one but the candidate's `soak` share, for which the candidate's
  section's quiet run stands.
- **A second machine** (slice WS-P1.5): studio1, an Apple M3 Ultra under macOS 27.0, where the
  release machine runs 27.2, its commands started from an ssh session under `nohup` with an
  environment of its own; no table there compares builds across machines, only the two machines over
  one binary, so a difference between the machines' columns is the machine's and its environment's
  together, stack placement included (E.2's trap) — the checks were measured over three environment
  sizes for that reason. macOS places the workers on cores it chooses, and studio1's 24 performance
  cores sit in four clusters on two dies, so a run's placement varies more than on the release
  machine (D38's row read 4.16 to 5.04× run by run on 15 workers); there is no pinning. Other users'
  processes ran on studio1 throughout, the holds quieter than any on the release machine (0.4 to
  3.0 %, 1.6 cores of 32 the 5 % limit).
- **The idle wait's experiment** (slice WS-A11.6): the arms are switches of one binary on the
  slice's branch, `rel` main's binary beside it. Which cores, cluster and die a run gets is macOS's
  choice, run by run — studio1's D38 row on die 0 or on die 1 —, and so is the QoS class a command
  starts with: an ssh session's threads at the default class, the slice's shell's host thread at
  `QOS_CLASS_USER_INTERACTIVE`. The stats sample the CPU at each quantum's start and time the idle
  waits — samples and totals, not a trace —, over the operation alone and apart from the timing
  runs; the hand-off probe's pairs sat where macOS put them, a class counted only from the batches
  whose two threads stayed put. This machine's holds met the owner's video calls and macOS's media
  analysis between quiet readings; every table's row comes from runs whose readings were below 5 %.
- **The M8.0 base's pass** (slice WS-P2.1): two days, eight holds shared with four slices measuring
  beside it, the first day's scratch directory lost to the machine's restart and its unkept rows
  measured again on the same trees built byte for byte. M8.0's binary runs G.5's inline loop 2 to
  7 % faster than the release tree's at three environment sizes while their operations match, so a
  ratio over an inline loop moves with a binary's code layout: compare builds in the same runs and
  read a check's operation in milliseconds before believing its ratio's move. The rows compared
  across sessions — P1.3's, P1.4's — carry the session's own spread (the 15-worker round trips, the
  publications: 4 to 8 %, gone beside the release tree in the same holds). The counts ran under
  the lock without quiet readings; the warm numbers are reported, not checked (D40, question 4).
- **The release candidate's pass** (slice WS-P2.3): one day, every hold in the integrator's window,
  the machine at 3 to 5 % for much of it (macOS's `mediaanalysisd` in the first hold, the owner's
  monitors throughout), so `level0_costs`' `idle` rows and its full table of 100 µs kernels kept
  many marked runs — each row's unmarked runs and every run's readings are in the scratch outputs
  the sections cite, and the idle rows were measured again on the release tree. The candidate's
  inline loops run up to 5.5 % slower than M8.0's at three environment sizes while their operations
  match: a ratio over an inline loop moves with the binary's layout, as pass 1 found the other way.
  The decisive kernel rows' flag-off loop fell in one band on this tree where P2.2's fell in two,
  8 % apart; a layout can put either loop of a pair in a slower group (the 2-way kernel of ordinary
  receivers, 0.92× where nothing overlaps), so read a kernel's speed-up beside its two loops'
  milliseconds and over the environment sizes. The 4-way kernel's two slow runs on 15 workers are
  unexplained: no CPU number was recorded. The horizon's composition loses `ActorDiagnosticsTest`
  on this tree (a later pass's failure ends the run), so its tags per seed count 118 classes where
  pass 1 counted 110. The warm numbers are reported, not checked (D40, question 4).
