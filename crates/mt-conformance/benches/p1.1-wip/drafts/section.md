## The §34.4 baseline, pass 1 (M7.0 base 4ff745d)

ADR-021 E.1 to E.5, slice WS-P1.1 (K's first slice of WS-P1): every §34.4 category of E.1 measured
once on the M7.0 base, before the release candidate's pass (P1.3, round 3) that `tools/baseline_check.py`
will read. The four benches of M5 and M6 are rerun as the sections above have them and compared with
their last recorded numbers (ADR-019 D.9 on 78b3f1b, 2026-10-21; ADR-020 Q on cf05b81, 2026-10-22);
the two benches M7 adds, `sched_costs` and `gc_costs`, are measured for the first time; E.4 (h)'s
horizon is the section's end. **Nothing here decides**: E.4's experiments and rules are slice
P1.2's (round 2), their fixes A11.2's; §34.4 asks for a baseline, not targets (E.3), and the two
ratified numbers and the owner's new target (D37, question 3) are reported as they stand.

**The tree.** The slice's branch, whose runtime and corpus are main 4ff745d's — round 1 merged but
WS-A11.1 (M7.0, C8.0, D7.1, H1.1, B6.1, E8.1 with the frame decoder's fix, B7.1, B6.2, C8.1) —: the
slice changes benches and documents only, so `target/release/manytalk` built from it is 4ff745d's
binary, and every bench builds its image from `corpus/` beside the binary (`tx-costs-kernel.mtimage`,
`family-costs-kernel.mtimage`, `sched-costs-kernel.mtimage`, `gc-costs-kernel.mtimage`: the same
corpus, so the same image). `tx_costs`' other builds are those of "Commands": the feature
`fault-injection` in a target directory of its own, and e4b4bfb's release build with its image. The
rows that read WS-A11.1's counters (`RuntimeDiagnostics collections`, `tagBudget`) and `parks`, whose
registration A11.1 fixes, are measured after main moved (below, "After WS-A11.1").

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

### Conflict recovery (ADR-019 B.6, D.8; ADR-020 E: `tx_costs`' retry, `commit_clock`, `family_costs`)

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

### Explicit scheduling overhead (ADR-011's futures demo, ADR-018 G.5's program; `sched_costs`, `family_costs`)

**ADR-018 G.5's program outside a transaction**, M4's rows of `family_costs --runs 3 --only scaling`
(18:38, CPU 4.2 / 4.2; medians of 3, the three operations alternating), against WS-F4.3's set (cf05b81):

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

### Result and failure publication (ADR-019 L.3–L.7: `tx_costs`' failures, rerun; independent children: `sched_costs`)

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

### Transaction tracking: rollback coverage and conflict detection (ADR-019 D.9: `tx_costs`, `tm_costs`, rerun)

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

**Conflict detection at the image level** (`tx_costs`' `detection`): the first run (18:20) was marked
(8.9 % after) and put the `SharedStorage` read at **91 ns** added (645 ms inside against 461 outside)
— the environment trap WS-F4.2 found on this very row —; over eight environment sizes, every section
quiet (19:04–19:22):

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

### Garbage collection (§29.1, D31: `gc_costs`, new)

**Pauses over live heaps** (`gc_costs --runs 5 --only heap`, 22:02 on 1c7dbcf — B6.3 merged —,
CPU 3.2 / 3.7; the three runs on the M7.0 base, 19:37, 19:49 and 20:47, each marked at one bracket,
agree within 1 %): a graph of small objects held by the invoking process — pages of 1 000 Arrays of
16 slots (144 bytes) — built, one collection forced to settle it, then R collections forced and
timed by the doit's clock; the workers other than the invoker's idle, their roots lent; medians of
5, the worker counts alternating. The live heap is the graph and the image's own (about 10 MB, the
`roots` section's base). HEAP-COUNTERS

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
peak — 10 000 records (4 000 actors: the in-process ledger's actor table holds 4 096) — and released;
each shared root source traced alone with a counting visitor (median of 5, outside a collection),
and the collection's pause (`Heap::stats`, the copy with the world stopped; the mean of 5 forced
collections).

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
(ADR-011's note) are measured apart in the released rows: after 4 000 actors the ledger's trace (the actor table's walk to its high-water mark)
takes 1.2 µs against 0.1–0.2 at the base, after 10 000 regions the authority tables' (the `regions`
map's buckets) 0.6 µs against 0.0, after 10 000 children the scheduler's 0.4 against 0.2 µs, after
10 000 grants 0.4 against 0.1 — microseconds against pauses of 3 ms, below 0.05 % each and below
the pause's own spread (the released rows' pauses, 2.96 to 3.24 ms). The ledger's slabs, live
bitmaps since A15–A16, follow their live records: 0.2 µs after every burst. E.4 (g)'s rule weighs
them (P1.2).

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
callbacks reach 8.8× on 15.

### The two ratified numbers and the owner's target (E.3; D37, question 3)

From `family_costs --runs 3 --only scaling` (18:38, CPU 4.2 / 4.2), medians of 3:

| check | measured | criterion | WS-F4.3 (cf05b81) |
|---|---:|---:|---:|
| G.5's 10 µs bodies outside a transaction on 15 workers (ADR-018 G.5) | **10.17×** | at least 8× | 10.23× |
| G.5's 100 µs bodies inside one transaction on 15 workers, window 16 (ADR-020 Q.2) | **7.86×** | at least 7× | 7.95× |
| **the owner's target**: G.5's 10 µs bodies inside one transaction on 15 workers, M4 parity | **1.79×** (window 16; 0.54× under window 0) | at least 8× | 1.78× |

Both regression checks hold. **The gap A11.2 closes**: the target asks for 128 ms or less where the
operation takes 573 — 4.5 times faster on 15 workers, 1.79× to 8× —, and the family's speed-up
falls from 2.47× on 4 workers to 2.15× on 8 and 1.79× on 15 where M4's rises to 10.17×. The bound
is the one ADR-020 Q.2 and WS-F4.3's profiles named: the owner, one process establishing every
member in order, its establishment slowed past 4 workers by the locks every worker's members take
too. The levers E.4 (d) names: the structural ones — a head establishing itself, a delta published
as an immutable snapshot, a family chunk for the members' small allocations, a larger window — and
the three local bottlenecks — the pass trace's clock read at every unscripted checkpoint in
parallel mode (`Scheduler::pass_unscripted`), the verdict filter's SipHash (`WitnessLog::way`), the
member's first chunk of 128 words (102 unused per member, measured again above). This pass changes
nothing of them (E.4, P1.2's experiments, A11.2's fixes).
