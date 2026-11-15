# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on.

## [Unreleased]

### Added

- The next round (the owner's decision D78): the Level 0 levers, the first of the rounds ADR-028
  places after 0.3.0 — deferred references in heap slots of fresh owned storage, borrowed read-only
  storage and owned reads under validation, cluster-aware helpers, adaptive precision: what would
  open the corpus's loops and collections to Level 0. Its design first.
- ADR-029 (Proposed, 2026-11-10), the design of the Level 0 levers' round by the owner's decision
  D78 ([ADR-029](docs/adr/ADR-029-level0-levers.md)): a measurement before a mechanism, a census of
  what each lever could give at best and an eager prototype only for the levers it leaves open,
  whose rules can say "do not build"; the levers built only on a confirm. Documentation only.
- ADR-029's five questions decided (the owner's decision D79): the study's thresholds fixed before
  any number exists; a lever that pays only on its own kernels deferred and re-measured later with
  a larger corpus; the idle limits of 2 % standing; 0.4.0 if a lever is kept, in place under
  `--level0=broad`, and no release otherwise.
- The census of the Level 0 levers' study (slice WS-P7.1, ADR-029 A.2 to A.4, A.7, K row 6): the
  never-shipped build `level0-bound` and `tools/level0_bound.py`, which read per activation its
  steps, its effect bits and the next bytecode's class over the suite, the soak's selection, the
  fixpoint, the controls and two target kernels, and A.3's rule: ceilings in steps, never elapsed
  time. No lever is closed, so the eager prototype (WS-P7.4) decides every lever. K row 6's
  no-record candidacies are reported as two cases, a method classified without a predictor record
  (0.32 % of the suite's candidacies) and a record replaced later (2.79 % of the suite's, 18.6 % of
  the fixpoint's); nothing is fixed here.
- Stage 2 of the Level 0 levers' study (slice WS-P7.4, ADR-029 A.5, A.6; D79, D80): the eager
  prototype on a branch of its own, never merged, and its numbers in `RESULTS.md`. A.5's calibration
  reads outcome (1) on the clock D80 weighted, so every ratio and verdict is computed on an
  instrument A.5 calls defective, and the verdicts differ with the denominator.
- The Level 0 levers' study closed (the owner's decision D81; ADR-029 accepted with the study and
  "not built"): no lever is built and nothing ships. In its model the levers read 2.6× to 4.6×
  over `--level0=broad` on the kernels made for them and about 1× on the suite and the soak; the
  model's calibration failed, so these are information, not verdicts. The levers stay deferred to
  a re-measurement on a larger corpus, which begins by fixing the calibration.
- The execution engine's next steps planned (the owner's decision D82; `docs/engine-plan.md`): the
  project's references to a JIT gathered, what a JIT and a concurrent collector must honour, what
  waits for them, new work streams R and J, and the order: the concurrent collector first, its
  design round next on the owner's word, then the JIT. The Level 0 idle costs are read again in the
  tuning steps after both and are no longer a condition of the next release. Documentation only.
- The next round (the owner's decision D83): the concurrent collector, its design first.
- ADR-030 (Proposed, 2026-11-10), the concurrent collector's design by the owner's shape
  ([ADR-030](docs/adr/ADR-030-concurrent-collector.md)): collection decoupled from execution as far as
  it can be, in two levels that change nothing the world can see and recycle garbage in place, the
  forced collection as the only stop, and the existing collector kept, the concurrent one engaged by
  a rule. An evidence round first, whose numbers can stop it. Documentation only. Parked by the
  owner's decision D84 beside an alternative to compare with it.
- ADR-030A (Proposed, 2026-11-10), that alternative ([ADR-030A](docs/adr/ADR-030A-concurrent-marking.md)):
  tri-colour marking with a snapshot at the beginning, no context interrupted, one coordinator for
  allocation and sweeping, and a compactor with forwarding and a load barrier, built only on
  evidence. Documentation only.
- ADR-031 (Proposed, 2026-11-10), the synthesis of the two collector designs by the owner's decision
  D85 ([ADR-031](docs/adr/ADR-031-collector-evidence.md)): what they share, what decides each
  difference, and one shared evidence round, simple code samples first, read per sample. Documentation
  only.
- The runtime option `--heap-limit SIZE` (ADR-031 J.2, slice WS-K15; `run`, `test`, `serve`, `verify
  --fixpoint`): the heap held at `64M`, `2G`, its collection threshold there from the start and
  allocation bounded by it, off by default. A limit below what the image needs is a usage error
  naming the image's size. A limit reached is what heap exhaustion is today: under a lease
  `ResourceExhausted`, in plain code the existing fatal error, never a panic.
- The spike `spikes/gc-barrier` (slice WS-P8.3, ADR-031 K row 4): a first reading, on the release
  machine alone, of what the collector's barrier forms cost as compiled code pays them, and of the
  slow paths' latency as distributions ([its results](spikes/gc-barrier/RESULTS.md)). Numbers only:
  no verdict and no recommended limit.
- The first reading of the collector study's ladder (slice WS-P8.0, ADR-031 G, I.1, K row 1):
  `gc_costs --only ladder` and the never-shipped build `gc-log` (one record per collection), over the
  owner's buffer loop at chosen buffer sizes, iterations, heap limits and worker counts and, by the
  owner's widening, a star of single properties around one base cell (survivors, a retained live
  heap, an escape). Readings in `RESULTS.md`, one table per grid; no aggregate, nothing decided.
- Rung 2 of the collector study's ladder and the census's first part (slice WS-P8.1a, ADR-031 H row
  2, I.2, J.3, E step 3): the never-shipped build `gc-census` (interpreter steps, the stores and
  loads of an oop slot a barrier would see by the holder's and the value's kind, objects and words
  allocated), checked against counts known by hand on rungs 1 and 2; rung 2, one reference store
  per iteration into an aged holder, timed beside rung 1; the per-sample store and load rates and
  E step 3's derived barrier time, labelled so. Numbers only: no verdict and no limit.
- Rung 3 of the collector study's ladder (slice WS-P8.0b, ADR-031 H row 3, I.1, J.3, E step 3):
  rung 2's store going into a sliding window of buffers, at windows holding 1, 8 and 32 MiB, timed
  beside rung 2 under today's threshold rule and at held heaps; each collection's pause against the
  words it copied, which match a count made by hand in every cell, and the census's count of rung 3
  in J.3's test. Numbers only: no verdict and no limit.
- Rung 4 of the collector study's ladder (slice WS-P8.0c, ADR-031 H row 4, I.1, I.2, J.3, E step
  3): real blocks, a block created each iteration that captures the doit's binding, in the doit's
  own frame (4a) and in a frame entered each iteration (4b), timed beside rung 1; the census of the
  measuring build `gc-census` tells a `Context` and a `BlockClosure` from other objects, so that
  the stores a barrier sees into a `Context` are read apart, and J.3's test counts both forms.
  Numbers only: no verdict and no limit.
- Rung 11's first part of the collector study's ladder, real code (slice WS-P8.0d, ADR-031 H row
  11, I.1, I.2, K row 2, E step 3): the image's test suite, its five heaviest test classes and the
  in-image compiler's bootstrap fixpoint, whole and of one package, timed beside the base start-up,
  each read per program, never aggregated: pauses and collections by cause, the stores a barrier
  sees by the holder's class, allocation by class, and E step 3's derived figure. The measuring
  build `gc-census` names every class, and `gc-log` tells the test runner's collections apart.
  Numbers only: no verdict and no limit.
- Rung 10 of the collector study's ladder (slice WS-P8.0e, ADR-031 H row 10, I.1, I.2, J.3, E step
  3): churn over a retained heap of 128 MiB, 512 MiB and 1 GiB, one of its 16-slot Arrays replaced
  each iteration, timed beside rung 1 and the same heap left unchanged under today's threshold rule
  and at held heaps of about 1.8 and 3.6 times each live set, forked into a `Task` because the
  doit's own steps exceed `run`'s budget; the pause against what survives, the copy against a
  count made by hand, the stores a barrier sees and what a whole-heap marker would face, as counts.
  Numbers only: no verdict and no limit.
- The collector study's counted reading (slice WS-P8.2, ADR-031 E step 1, K row 3; D92): rung 11's
  eight programs and rung 10's three heaps read again as counted, by the same commands and grids,
  against the owner's 50 ms and 5 %, sample by sample, beside their earlier readings, which stay
  not counted. Rung 11's eight pass both numbers as the runtime stands; the 128 MiB and 512 MiB
  churn fail the pause number at every heap read; the 1 GiB churn passes only at a held 4 GiB, by
  the run's length (no collection falls in its loop; a collection of its heap pauses about 409 ms).
  No code change.
- Parallel copying, measured on a branch, not shipped (slice WS-P8.5, ADR-031 E step 2, K row 6):
  today's stop-the-world copy run in parallel by the stopped workers, a prototype on branch
  `ws-p8.5` that never merges, read on the counted samples of D92 — rung 10's churn over 128 MiB,
  512 MiB and 1 GiB under today's threshold rule and held, rung 11's suite, five test classes and
  the compiler's fixpoint — at 1, 4, 8 and 15 workers beside main's serial copy in the same rounds,
  each against 50 ms and 5 %, with each collection's serial steps and the copied words checked
  against the serial collector's. Numbers only: no verdict and no limit.
- The collector's build read on the release machine (slice WS-P9.1, ADR-032 G.1 to G.3, D.5,
  question 5; `benches/RESULTS.md`): `gc_costs`' grids G10 and G11 read D92's counted samples under
  the build's default, at 15 workers with the count-up and at 1, 4, 8 and 15 copy threads, under the
  reference executor at 15 and 1 and held, beside the base's binary; G.2's new rows `prelude`,
  `rule`, `shapes`, `idle` and `oversubscribed`; G.3's guard rows at L0 and L1. Every counted sample
  passes 50 ms and 5 % at 15 copy threads; at the build's default the 1 GiB churn fails the pause
  number (74.52 ms), where the count-up chose a knee of 8, outside 10 % of the grid's best (15
  threads) on every heap of rung 10. One attempt's large graph collected inside its attempt pauses
  longer the more threads copy it (65 ms at one, 381 at 15), A.4's shared label chunk suspected. The
  observer's factor is set to 2.5 times, the release machine's reading
  (`count_up::OBSERVER_FACTOR`), and its blind spot stated: a count chosen too low reads as on time.
  No floor, cap or tolerance is proposed; those are the owner's.
- The count-up's scratch graph can carry salt (the owner's decision D105; ADR-032 D.4's amendment;
  slice WS-R1P.7): very small objects of 0 to 3 slots scattered among its trees and pages, a share
  of its words `count_up::SALT_PERMILLE`, 0 as committed, the graph as built, until the readings
  decide. The measuring build `count-up-salt` (never shipped) sets the share at run time with
  `MANYTALK_COUNT_UP_SALT`, and `gc_costs --salts` reads each counting condition and the `prelude`
  row at each share. On the release machine (`benches/RESULTS.md`) no share of 100, 250 or 500 per
  mille makes 15 threads the count-up's usual choice (a knee of 15 in 1, 6 and 32 of 100 starts
  against 11 as built), rung 10's 1 GiB churn fails 50 ms at every share, rung 11 reads as at share
  0, and the count-up takes 13.4 to 18.6 ms against 11.5.
- The count-up's measuring build reads the knee copy's length, its pages' references and a `nil`
  of its own (ADR-032 D.4, after D105; slice WS-R1P.8; nothing shipped changes): the feature
  `count-up-salt` is renamed `count-up-knobs` and gains `MANYTALK_COUNT_UP_KNEE_TIMES` (the knee
  counted on n times its copy as built, cut at 256 MiB and the ceiling),
  `MANYTALK_COUNT_UP_REF_STRIDE` (the scratch's pages linked every k-th slot) and
  `MANYTALK_COUNT_UP_NIL` (its empty slots referring to a `nil` of its own); `gc_costs --knobs`
  reads them, a start's peak memory and the knee from the marginal rate. On the release machine
  (`benches/RESULTS.md`) no length, stride or `nil` makes 15 threads the usual choice, the step of
  15 is no faster than eight at every variant, with the fixed cost cancelled too, and rung 10's
  1 GiB churn fails 50 ms at every variant; at eight times the copy the count-up takes 86 ms and a
  start's peak memory 350 MiB.
- More copy threads tried on real collections, as a last check (the owner's decision D108; ADR-032
  D.5's paragraph "measuring build only, D108"; slice WS-R1P.9; nothing shipped changes, the
  shipped build's machine code identical): under `MANYTALK_GC_PROBE=1` the measuring build
  `count-up-knobs` has the full collections over 64 MiB live try the count-up's next step, one
  collection against the last at the knee, kept at 5 % faster per live word, else back for the
  session; never in an open attempt's collection. On the release machine (`benches/RESULTS.md`)
  rung 10's 1 GiB churn passes 50 ms with it, 42.61 ms under the reference executor (in six of
  eight starts) and 37.34 ms at 15 workers, against 64.05 and 57.14 ms without. The one-collection
  rule is confounded both ways: under the reference executor the keep at 1 GiB is flattered by the
  growth's size, 15 threads no faster on the probe's own collection, a coin toss whose winning side
  is right, and the probe at 128 MiB goes back in every start though 15 threads are 1.35 times
  faster there, deflated by its place in the loop; at 15 workers every keep is real. Rung 11 makes
  no probe. The owner's decision D109: the probe is not shipped; it stays in the measuring build,
  and the release's documents refer to `--gc-threads` for large heaps.
- `gc_costs`' grids and G.2's rows run on any machine (slice WS-P9.2, Part A; ADR-032 G.1, B.3,
  B.4, D.6; ADR-033 E.5; bench code only): `--g1-workers N` (by default `manytalk`'s own workers,
  the processors less one) and `--gc-grid a,b,…` (the copy threads' grid, by default the release
  machine's 1, 4, 8 and 15; `cap` the count-up's cap) make the default conditions and the counts of
  `shapes` and `oversubscribed`; `--conds` names any condition by its key (`par-16`, `ref-cap`,
  `parw32-32` at 32 workers) and fails on one it does not know; grid G10 reads any retained size,
  E.5's ladder of the largest live heap copied under 50 ms; the `idle` row adds a server at the
  grid's largest count, its copy threads made with the heap and parked (B.4), and reads its
  processes through `/proc` on Linux and `Get-Process` on Windows.
- The collector's build read on the owner's Windows machine (slice WS-P9.2, Part B; ADR-032 G.1,
  B.3, B.4, D.3 to D.5, question 5; ADR-033 E.5; `benches/RESULTS.md`): at the build's default every
  counted sample passes 50 ms and 5 % but rung 10's 1 GiB churn (96.43 ms; at 63 workers with the
  count-up 80.21 ms), and at 63 copy threads every counted sample passes. The count-up's choice lies
  outside 10 % of the grid's best on every rung 10 heap (1.66 to 4.36 times at 63 workers; the best
  32 and 63 threads, the knee 8 or 16). At the knee the largest live heap copied under 50 ms is 553
  MiB, R about 20 MiB/ms; at 63 threads 2 175 MiB. Salts 250 and 500 and the knee copy at two and
  four times make 16 the usual knee and the 1 GiB churn passes in the starts that choose 16; the
  probe (not shipped, D109) goes back at 1 GiB in every start, deflated by the growth's slow copies.
  The count-up takes 25 ms of D97's 100 (27 ms a start); one attempt's graph pauses twice as long at
  4 and 8 threads as at one. No floor, cap or default is proposed.
- The collector's build read on the owner's Linux machine (slice WS-P9.2, Part B; ADR-032 G.1, B.3,
  B.4, D.3 to D.5, question 5; ADR-033 E.5; `benches/RESULTS.md`): at the build's default every
  counted sample passes 50 ms and 5 % but rung 10's 1 GiB churn (84.29 ms; at 127 workers with the
  count-up 135.75 ms), and at 63 copy threads every counted sample passes; 16 threads fail the 1 GiB
  churn here. The count-up's choice lies outside 10 % of the grid's best on every rung 10 heap at
  127 workers (1.56 to 3.36 times; the best 32 and 63 threads), the knee 32 or 8 start by start, and
  the starts that chose 32 pass the 1 GiB churn. At a knee of 8 the largest live heap copied under
  50 ms is 553 MiB, at 32 2 175 MiB, at 63 threads 2 175 MiB. No salt or knee copy makes 32 or 63
  the usual knee, and H13 did not run by its rule; every knee copy at four or eight times ends by
  D97's budget. With 127 − k workers waiting a collection pauses 11 to 46 % longer than with none.
  The probe (not shipped, D109) goes back at 1 GiB under the default in every start. The count-up
  takes 31 to 33 ms of D97's 100 (34 ms a start). No floor, cap or default is proposed.
- The release gate's step 1d runs ADR-032 G.4's correctness checks of the collector at the
  machine's copy-thread counts — 1, 4, 8, the cores less one and the logical processors less one
  where that is more: 1, 4, 8, 15 on the release machine, 1, 4, 8, 63, 127 on the owner's Windows
  machine — through `tools/gc_checks.py`: `cargo test -p mt-heap` at them, the image suite under
  both executors at each, GC stress at the cores less one, the aligned comparison of the oracle's
  `Copier` against every count over the suite and the fixpoint, C.3's determinism test under the
  heap rule and a fixed heap, and an oversubscription soak at twice the logical processors' copy
  threads; step 0 builds the oracle (`copier-oracle`, `gc-log`) and step 8 expects 0.4.0 (ADR-032
  H, D94; slice WS-H6.2).

### Changed

- `RuntimeDiagnostics levelZero` counts ADR-028 B.7's two cases apart (ADR-029 K row 10):
  `resolvedByStepBound` and `resolvedAtPickEnd` replace `resolvedByBound`, so a large reading tells
  whether a chain reached its step bound or its owner gave its worker up. The record has 30 fields,
  every count still 0 without the flag.
- `scripts/check.sh` runs the whole image suite under both executors, on the release binary since the
  suite's per-test limits are too short for the debug one (slice WS-K14). It ran `Conformance-LevelZero`
  alone before, which let a stale test pin through.
- The release gate's procedure: the integrator runs step 4's browser legs on the release candidate
  before the gates start (ADR-029 K row 8), so that a tool's finding costs no gate.
- The Level 0 idle costs' bounded look (slice WS-P7.2, ADR-029 G.2, G.3, K row 12): `restricted`'s
  idle cost against the flag off reads +3.65 % on the base (five placements; the limit of 2 % stays
  the owner's to weigh should a release come), and `broad` against `restricted` is over 2 % on 2 of
  12 kernel rows. `level0_costs`' `idle-broad` rows report µs, read by a vernier on the image's
  millisecond clock, which `--clock-twins` checks. The one fix attempt, two calls of the `Level0`
  mode made inline, improved the idle median by 1.43 points but left ADR-026 A.1's flag-off guard
  rows above their spread, so by G.3's rule it is not kept and is reverted.
- One collector, its copy parallel (ADR-032 A, B, C; the owner's decision D94; slice WS-R1P.1):
  every collection's copy is run by the stopped workers and the heap's own copy threads in the same
  stop — k threads, `--gc-threads N` or `MANYTALK_GC_THREADS`, by default the processors less one
  within 1 and 16 (15 on the release machine); the copy threads are parked between collections and
  created after the first collection past 32 MiB live —, under either executor; an image's save
  and its load copy at one thread. The threshold, the TLAB size and `RuntimeDiagnostics
  collections`' `lastLiveWords` read the words the copy copied, not the to-space's top with its
  chunk tails, so a collection falls at the same word of a program at any thread count. Allocation,
  stores and the safepoint poll are unchanged. The serial copy stays in the tests as the oracle,
  and is still the copy on Windows' reservation arm (slice WS-R1P.2); the measuring build
  `gc-census` counts the method lookups that fill the cache apart from execution's loads. A panic
  inside a copy with helpers aborts the process with a message naming it, where it would have
  hung the collection.
- The heap rule and its ceiling (ADR-032 E, F item 3; the owner's decisions D92 and D94; slice
  WS-R1P.3): each collection places the next as a budget above the copy's top that keeps pauses
  near 2.5 % of the time, at least twice the live words, shrinking after four quiet intervals by
  at most half; requested collections never grow it; under the reference executor it reads
  interpreter steps instead of time, so a seed's collection points repeat. `--heap-limit SIZE` is
  now the heap's ceiling over both semispaces, by default a quarter of physical memory, any size
  below 4096G; the old hold is `--heap-fixed SIZE`, counted from the copy's top; both together are
  a usage error, and under Windows' `--zeroed-semispaces` the ceiling is at most 2 GiB. A ceiling
  the system refuses to reserve is a usage error (a refused default is halved), never an abort.
  Between collections one copy thread touches the idle semispace ahead of the next copy and gives
  its pages back after a shrink. The semispaces lie 4 TiB apart (`SPACE_STRIDE` 2⁴²); the image
  format and the runtime layout are unchanged.
- The copy threads counted up at every start (ADR-032 D.3 to D.8; the owner's decisions D94 to D97;
  slice WS-R1P.4): without `--gc-threads`, `run`, `test`, `serve` and `verify --fixpoint` copy a
  scratch heap of their own before the image loads, first at one and two threads over sizes from
  64 KiB to find the smallest copy two threads do faster, then a copy beyond the machine's largest
  cache at 2, 4, 8 threads and on to the cores less one, within a budget of 100 ms (about 10 ms on
  the release machine and 32 ms on a 64-core Threadripper under Linux, where the scratch heap alone
  takes huge pages; the scratch heap under the session's own ceiling, else D.6's fixed count), and
  keep the threads of the count past which more stop paying; each collection then copies with one
  thread below that volume and with one thread per that volume of its last live words above it, up
  to the count. Nothing is kept between starts.
  `--gc-placement compact|spread|none` (and `MANYTALK_GC_PLACEMENT`) places the copy threads: pinned
  by L3 slice on Linux (no copy thread on the core of the thread that leads the count-up) and over
  both processor groups on Windows, at the performance cores' QoS class on macOS.
  `RuntimeDiagnostics copyThreads` reports the count, the volume, the placement, the count-up's
  steps and how the collections compare with it (an observation only). `mt-platform` holds macOS's
  and Linux's foreign functions for the first time — the machine's memory, its cores, the placement
  and pages given back —, each with its `std`-only fallback.
- Windows' collections copy in parallel too (ADR-032 A.2, F item 4; the owner's decision D94; slice
  WS-R1P.2): the Windows build, which reads each semispace through a view of the words it has
  carved, runs the same copy as macOS — the stopped workers and the heap's copy threads in one stop
  —, each copying thread with a view of its own, taken again whenever words another thread carved
  reach it, and commits its to-space ahead by a chunk's tail for each thread and each attempt label;
  its starts count the copy threads up and place them as the other platforms' do. The serial copy is
  shipped on no platform any more; it stays in the tests as the oracle, and with it its older limit,
  a to-space that could run out with about 300 attempt labels open at a collection and no heap
  limit. `mt-heap`'s copy tests take the test knob `MT_COPY_COUNTS` for other thread counts than 1,
  4, 8 and 15.
- The CLI help of `--gc-threads` and `docs/architecture.md` name it for a start on a busy machine,
  which counts up as it finds the machine, nothing counting again (the owner's decision D107;
  slice WS-R1P.7).

### Fixed

- The tests of the committed conformance plans read a row's status from the matrix and accept
  `planned` or `passing`, where a pin of the status their own 1000-seed gate rewrites failed the
  gates of 0.2.0 and 0.3.0 (ADR-029 K row 7).
- A frame's stack slots no longer keep its temporaries' old values alive once the frame is
  materialised into a `Context`: materialising sets them to `nil`, where the collector still
  traced them for the frame's life, so that a loop creating a block in a doit kept its first
  iteration's buffer through every collection (ADR-032 F item 1; slice WS-R1P.5).
- `ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles` failed about once in 3 000 runs
  under `--parallel`: it took the first active turn after its `waitOn:` for that message's, while
  `Actor spawn:` answers once the init turn has started and a message queues behind it (ADR-017
  E.1, §15.3). The test now holds the init turn at its end until the message is queued and waits
  for a turn with nothing queued; the runtime and the tools were right (slice WS-K16).
- On Windows the copy threads are placed around the thread that leads the count-up's copies, as on
  Linux (ADR-032 D.3, D.8; the owner's decision D98, 2026-11-13: "Ok for
  GetCurrentProcessorNumberEx on Windows."; slice WS-R1P.6): `mt-platform` reads that thread's
  processor with `GetCurrentProcessorNumberEx`, and no copy thread is pinned to its core. Before,
  a leader on copy thread 0's processor, or on its SMT sibling, shared its core with that copy
  thread: held there, it found no break-even in 28 and 16 starts of 30 on the owner's Windows
  machine.

## [0.3.0] - 2026-11-10

ManyTalk 0.3 (milestone M9): the reference language as in 0.2, restricted Level 0 behind `--level0`
as in 0.2, and broader Level 0 (specification stage 8) behind `--level0=broad`, off by default; for
macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime layout
10 as in 0.2. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.3.0-macos-arm64.tar.gz` and `manytalk-0.3.0-windows-x86_64.zip`, which replace 0.2.2's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it. The release gate over
1000 seeds ran on the release machine and, from a `git clone`, on the owner's x86_64 Windows
machine: on 00e6d5a7 every step passed but two, which failed in test tools alone, and both
passed on the fix, 700b76a8, which changes no product code (ADR-028, "Verification at the
release").

### Added

- **Broader Level 0 behind `--level0=broad`** (ADR-028; specification stage 8; the owner kept it,
  off by default, D74 and D76; bare `--level0` stays restricted). `run`, `test`, `serve` and `verify
  --fixpoint` take the value under either executor; under the default reference executor it is a
  deterministic form for tests. While the pure sends of a method run ahead on helper workers, the
  method runs on past its stores as a chain of at most eight segments: stores to its own objects in
  place under the undo log, shared reads recorded, shared writes held back. An observation or a
  barrier validates the whole chain and then releases each segment in issue order, its writes
  published as ordinary writes under segment-wide coordination, or recovers the first segment that
  can no longer be justified, which runs again inline; a released write is never retracted or
  repeated (§23.7), and a chain holding a buffered write is resolved within a bound of its owner's
  steps (§26). Every entry the chain records is reserved before its access, so bookkeeping that
  cannot be had makes the access a barrier or the send inline, never a failure (§23.7.7); §24's view
  in its conservative form (G). Programs are standard Smalltalk with nothing to change.
  `RuntimeDiagnostics levelZeroMode` answers `#broad` and `levelZero` goes on with the chain's
  fourteen counts, diagnostics all (§21.6). It gains where restricted Level 0 stopped, several
  independent pure sends of 100 µs or more inside one method, separated by stores: on 15 workers
  3.05× for four and 4.84× for eight (3.09× and 4.83× at a second code layout), where `--level0`
  gains about 1.0×. A win is published, not required (L.5; D74, item 2), and the limits are below
  (`crates/mt-conformance/benches/RESULTS.md`, "ManyTalk 0.3: the go/no-go rows on the release
  candidate").
- **The stage-8 gate**, `scripts/stage8-gate.sh` (ADR-028 N.4): the stage-7 gate inside, then the
  whole suite and the stage-6 soak's selection under `--level0=broad` on both executors, the
  fault-injection runs, one worker and the collector's stress, the differential check against the
  reference executor without the flag, the workloads, a trace check over the log of a never-shipped
  recorder (`--features level0-trace`), the exit tests, the model check of the chain's protocol
  (`level0_chain_model`) and every row of stages 1 to 8. The release gate runs it as step 1c. The
  eight stage-8 rows are built, §23.7.5's transition example and Example 20 of §33.6 (a ledger's
  closing run whose suffix is recovered after its published balance) among them, with §27.6.10's row
  6 at its stage.
- A predictor for segments (ADR-028 J.4): a segment recovered because another process wrote what it
  read, the code changed or authority changed teaches the send that opened it, by its site, so that
  after its third such lesson the site runs inline while the method's other sites still speculate
  (§26.3); `RuntimeDiagnostics resetLevelZeroPredictor` starts the predictor afresh.
- `level0_costs` gains six sections for the chain, `segment`, `shared`, `release`, `recover`,
  `thrash-broad` and `idle-broad`, and runs the corpus under the three forms.
- The §34.4 baseline of 0.3.0 (ADR-028 L.3; slice WS-P6.3), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.3: the §34.4 baseline (release
  candidate 9cf29e97)", the one `tools/baseline_check.py` reads: every category with the flag off on
  the release candidate over two code layouts, written L0 (L1), the criteria binding L0. The release
  gate's three checks hold cold at L0: 9.40× for 10 µs bodies on 15 workers, 8.43× for 100 µs bodies
  inside one transaction and 5.35× for 10 µs bodies inside one transaction, against 8×, 7× and 5×
  (9.62×, 8.48× and 5.41× at L1; 10.90×, 8.77× and 5.21× warm).
- ADR-028, the design of M9 (the owner's decisions D73 to D76), and its implementation notes: thirty
  follow-ups of the earlier rounds placed, each in a slice of M9 or deferred with its reason.
- ADR-028 accepted as built (the owner's decision D77): `--level0=broad` kept, off by default, the
  departures in its slices' notes, the release verified by both release gates, their two steps
  that failed in test tools alone rerun on the fix (ADR-028 "Verification at the release"); the
  idle-cost readings over their limits accepted for this release alone; 0.3.0 tagged `v0.3.0`
  with both archives.

### Changed

- The staged-conformance statement is ManyTalk 0.3's: every execution without `--level0` a reference
  execution, restricted Level 0 behind `--level0`, broader Level 0 behind `--level0=broad`;
  `StagedConformance current` answers the version `'0.3.0'`, and `levelZero` `#broad` under the new
  value (A.4).
- `RuntimeDiagnostics levelZero`'s record has 29 fields, the chain's fourteen counts after
  restricted Level 0's fifteen, each 0 without `--level0=broad`.
- Under both forms of the flag a predictor's lesson lasts until its method changes, no longer until
  any code changes, and the workers share their lessons (ADR-028 J.4; D51's row 3).
- The release gate also runs the stage-8 gate (step 1c) and the statement under `--level0=broad`,
  reruns its scaling unbracketed (step 5) and checks the version 0.3.0.
- The interpreter's `step` has one outcome fewer in every mode's dispatch: the chain's switch of
  mode runs inside the arm of `Exec::Control`, behind the mode's constant (the owner's decision
  D76): the `Plain` loop 1.48 % faster with the flag off, over five code placements.
- ADR-006's "only with a measured §34.4 win" is read for stage 8 as ADR-028 L.5's rule: broader
  Level 0 is kept on the stage-8 gate and no harm, its win measured and published, not required
  (D74, item 2).
- `Attempt::owns` in constant time (D51's row 2) was built and measured over two code layouts and is
  not kept: 1 µs bodies inside a transaction ran about 3 % slower at both.

### Removed

- Support for 0.2.x: only the current series, 0.3.x, is supported (the owner's decision D45; ADR-028
  P.4).

### Fixed

- A process's termination read the producers of the transfer endpoints it receives with the endpoint
  table locked, against ADR-018 D.1's lock order; it reads them with the table unlocked, and the
  ledger's counts read the leases before the endpoints.
- `manytalk run`'s step budget counted every process's steps: it counts the evaluating process's
  own, so a long parallel doit answers instead of "step budget exhausted" (an endless loop in a
  process it waits for is no longer ended by it).
- A transfer-mode child refused by fault injection at its start fails its endpoint at once, its
  claim answering the failure.
- The processes page shows its Level 0 line under `serve --level0=broad` too, and the browser check
  names a resource that failed to load by its path, the session token redacted.
- `ActorDiagnosticsTest`, `TaskSchedulingTest`, `ActorTest`'s unknown-edge test and three
  transaction tests pass when run twice in one image: a test names the checkpoint it waits at fresh
  per run and counts checkpoints from its own start. The checkpoint trace keeps Level 0's passes and
  the program's in separate budgets, so heavy Level 0 work no longer evicts a test's own passes.

### Specification

- None consumed in M9. §23.7.5's example is realised as two segments with a candidate send between
  `x := r` and `s := read anotherInput`, the row testing the transition sequence and its outcome
  (the owner's decision D74, item 8). Pending: F-34.3-194's reference to "§3.1 item 3", which does
  not exist, waits for the owner's next revision of the Foundation (D35, D36); the row is tested
  unconditionally.

### Known limits

- **What 0.3 leaves out** (the staged-conformance statement, `docs/conformance.md`), each refused
  before effect with its test: replay, public `become:`, unrestricted native integration,
  describers, persisted non-quiescent images, parcels, a debugger, platforms other than macOS on
  Apple Silicon and Windows on x86_64, and remote access. Stage 9's row stays `missing`.
- **What broader Level 0 does not gain:** loops and collections, since a block the compilers do not
  inline ends the chain where it is created and a speculative result lives only on the stack of the
  method that sent it (deferred references in heap slots wait for the Level 0 levers' round after
  0.3.0, the owner's decision D74, item 4); work inside a transaction, where nothing speculates
  (item 6); a send whose method reads storage the continuation may write, or borrowed storage (G.4;
  item 5). Its gain is on several independent pure sends separated by stores inside one method,
  3.05× for four and 4.84× for eight of 100 µs on 15 workers; the corpus's own tests run 8 to 9 %
  longer under the flag (7 to 9 % under `--level0`) and the soak's selection 44 % longer (32 %), as
  measured on round 2's tree. Level 0 needs workers: under the reference executor it gains nothing.
  Owned reads and borrowed storage under validation, speculation inside transactions, adaptive
  precision and finer recovery are deferred past 0.3 (ADR-028 M rows 1a, 1c, 1d, 1h, 2).
- **What Level 0 costs with nothing to speculate.** `--level0`'s idle cost on the dispatch-bound
  `Plain` loop is about 3 % against ADR-022 G.5's limit of 2 %, accepted for this release alone (the
  owner's decision D76, item 3): +2.72 % as the median of five code placements (+2.57 to +3.67 % by
  placement), and +2.90 to +4.72 % in a second reading beside `--level0=broad` at two placements and
  three sizes of the environment. `--level0=broad`'s against `--level0`: within 2 % on ten of the
  twelve rows of G.1's kernels and +2.03 % and +2.72 % on the other two, at the bench's millisecond
  resolution, and −1.23 to +0.42 % on the `Plain` loop. The readings over their limits are
  accepted for this release alone (the owner's decision D77).
- **The flag-off rows against 0.2.2's.** 184 of the 537 values the §34.4 baseline sets beside
  0.2.2's lie beyond 0.2.2's range, 37 of them by 3 % or more (29 slower, 8 faster, the largest in
  rows of a few nanoseconds over `tx_costs`' empty loop): each is named in
  `crates/mt-conformance/benches/RESULTS.md`, and they are not fixed and, the `Plain` loop's cost
  apart, not explained (the owner's decision D76, item 4). The `Plain` loop reads 0.978 to 1.002 of
  0.2.2's at L0 and 1.003 to 1.014 at L1.
- The chain's bounds: at most eight segments, 4 096 entries of its logs and 65 536 of its owner's
  steps while it holds a buffered write. No workload measured reached the entries; the bounds are
  constants of the runtime, not options.
- On Windows the workers' spread over the processor groups and the default worker count from one
  group wait for a later Windows round (ADR-028 M row 3b); a write blocked on a peer that stopped
  reading ends at its send timeout, at most 30 s, not at a close; the x86_64 archive under ARM64
  Windows' emulation is not supported.
- The tag budget: about 1.3 hours of allocating parallel callbacks on 15 workers without a full
  collection exhausts it, where such a workload collects about every half second.
- Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and while their owner is inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` writes them back; a new
  version of a class with subclasses is refused (D37, question 12); an actor an earlier evaluation
  of a browser session spawned is listed but can be closed only by that evaluation or by itself
  (ADR-017 E.2; D50).
- The archives are unsigned, the macOS one not notarised (Gatekeeper; D37, question 15) and the
  Windows one subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an authenticated
  user can spawn tasks and actors until the ledger and the actor table are full; an actor something
  still reaches, a busy actor and two actors in a request cycle stay; no TLS.
- The regression check of 10 µs bodies inside one transaction holds at at least 5× on the release
  machine, 5.35× cold on the release candidate; the owner's 8× target is closed (D46).

## [0.2.2] - 2026-11-07

ManyTalk 0.2.2, a patch release of ManyTalk 0.2 at the end of the round "the levers' follow-ups"
(ADR-027 E (a); the owner's decision D69): the language and the tools as in 0.2.1, with image format
1, bytecode 2 and runtime layout 10 unchanged. One lever is kept, on Windows alone: the heap's
access path, where a semispace's reservation lends the words below its bump pointer, so that a word
access no longer calls into the platform crate — on the owner's Windows machine the interpreter's
loops at 0.726 and 0.723 of 0.2.1's code at its two code layouts and the reference suite at 0.794
and 0.793 —, with the Windows build's run-time option `--zeroed-semispaces`, off by default. The
release machine compiles 0.2.1's code, its layout moved by the version's bump alone. Thin and fat
LTO were measured on both machines and are not kept. The §34.4 baseline is re-taken on the release
candidate over two code layouts: D39's three checks at 10.02×, 8.75× and 5.51× cold. Built with
rustc 1.99.1 (58cf8f9c3 2026-10-13) on both platforms; the archives
`manytalk-0.2.2-macos-arm64.tar.gz` and `manytalk-0.2.2-windows-x86_64.zip`, which replace 0.2.1's
as the supported series' (D45), hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it. The release gate over
1000 seeds passes every step on the release machine and, from a `git clone`, on the owner's x86_64
Windows machine (ADR-027, "Verification at the release").

### Added

- The next round (the owner's decision D68): the follow-ups of the platform levers' release
  (ADR-026, "Verification at the release") — D62's run-time switch and a form of the heap's access
  path for Windows alone, from WS-N3.1's branches (D65, D66); thin LTO for the release build,
  execution time deciding (D64, item 3); the measuring kit's findings of WS-P4.3 and WS-P4.5 fixed
  or answered. Its design first.
- ADR-027 (Proposed, 2026-11-06), the design of the levers' follow-ups by the owner's decision D68
  ([ADR-027](docs/adr/ADR-027-levers-follow-ups.md)): the heap's access path for Windows alone (B.1
  (d) behind a view that is today's `&Space` off the reservation's arm, the release machine's code
  shown unchanged by a new kit command, `same-code`), D62's switch `--zeroed-semispaces` for Windows
  alone and off by default, thin LTO for the release build kept by execution time (D64), both
  Windows levers read over one session of four build pairs; the kit's findings fixed or answered
  (the step budget of `gc_costs`' soak a property of its composition, not a regression); ManyTalk
  0.2.2 proposed should a lever be kept; the slices of streams `WS-P5`, `WS-N4` and `WS-H4` and five
  questions for the owner. Documentation only.
- ADR-027's five questions decided as recommended (the owner's decision D69): ManyTalk 0.2.2 should
  a lever be kept; the owner's Windows machine needed again; D62's switch for Windows alone and off
  by default, shipping alone should the heap's form not be kept; 2 % at both layouts for each lever
  and the commit charge within 10 %; fat LTO named, not measured.
- Fat LTO measured beside thin (the owner's decision D70, replacing D69's item 5), on the smoke
  runs' data: of the two the better is kept by ADR-027 A.2's LTO row, the build's time recorded.
- The measuring kit's follow-ups and the thin-LTO lever's branches (ADR-027 C.1 to C.8, B.3; slice
  WS-P5.1; measuring only, the release build main's byte for byte): `tools/platform_study.py
  same-code`, which shows a change confined to Windows leaves the release machine's code as it was
  (the code sections, the symbols, the hot functions' offsets and the image compared); the sets
  `lever-p5` (the owner's Windows machine: the heap's form, thin LTO and both over one factorial
  session, zeroed-semispaces and D62's switch as data) and `lever-lto` (the release machine, with
  `diag.inline-gap`); `plan` projecting a split command by its own records first; B.2's layout
  check at every one-unit build; `keep` reading a candidate under each lever it names (`--build
  candidate:heap+lto=COMMIT`), the factorial's pairs, and the heap and thin LTO against the base;
  `family_costs`' scaling bracketed; `gc_costs`' soak counting every test, a class whose run spends
  the step budget followed by its tests one run each; every doit's `- doit:` line naming its
  command line's length and its environment's size; the branches `lever-lto-thin` and
  `lever-lto-fat`.
- The holds' plan of the levers' follow-ups (the owner's decision D71): 15 holds on the owner's
  Windows machine and 5 on the release machine, the guard rows at three rounds, the heap's own rows
  read with thin LTO alone, the data configurations at one layout.
- The levers' follow-ups measured (ADR-027 D; slices WS-P5.2 and WS-P5.3; measuring only): on
  the release machine five holds, thin and fat LTO over today's main at both layouts, and C.6's
  gap (the scaling bench's inline loop over its doit 1.032 on 0.2.0's tree, 0.925 on today's); on
  the owner's Windows machine sixteen holds, the heap's form for Windows alone, thin and fat LTO
  and both together in one factorial session, zeroed-semispaces and D62's switch as data, the
  sixteenth re-measuring two of D59's rows at five rounds as pre-registered. Both sections are in
  `crates/mt-conformance/benches/RESULTS.md`; the verdicts follow.
- The levers' follow-ups' verdicts (ADR-027 A.1, A.2, E; slice WS-P5.4; documentation): the
  heap's access path for Windows alone kept — on the owner's Windows machine `interp`'s mean 0.726
  and 0.723 of the base's time at the two layouts, the reference suite 0.794 and 0.793, no row
  slower, the commit charge unchanged, the release machine's code unchanged —, D62's switch
  shipping with it; thin and fat LTO not kept: both gain on both machines, but on the release
  machine both put rows inside a transaction above 1 + σ, so `lto` stays `false` (ADR-021 E.4 (c)'s
  note). C.6's gap is 0.2.0's code. ManyTalk 0.2.2 follows (D69 item 1).
- The runtime option `--zeroed-semispaces` of the Windows build (ADR-027 B.2; the owner's
  decisions D62 and D69; slice WS-N4.1): a process's two semispaces as zeroed allocations committed
  at once — about 4 GiB of commit per process from its start, where by default the heap commits as
  it fills — for `run`, `test`, `serve` and `verify --fixpoint`; off by default, and unknown to the
  macOS build, whose code stays as it was.
- The §34.4 baseline of 0.2.2 (ADR-027 E (a); the owner's decision D69; slice WS-P5.5), measuring
  only, in `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.2.2: the §34.4 baseline
  (release candidate 1fdd6443)", the one `tools/baseline_check.py` reads: every category measured
  with the flag off on the release candidate over two code layouts, every number written L0 (L1),
  the criteria binding L0 and the reshuffle reported, never checked. The release gate's three checks
  hold cold at L0: 10.02× for 10 µs bodies on 15 workers, 8.75× for 100 µs bodies inside one
  transaction and 5.51× for 10 µs bodies inside one transaction, against 8×, 7× and 5× (9.75×, 8.74×
  and 5.47× at L1); 10.83×, 8.84× and 5.58× warm (0.2.1's 9.76×, 8.72× and 5.52× cold). The
  version's bump alone re-lays out the release machine's one-unit build, so 0.2.2's two layouts are
  a third and a fourth of 0.2.1's code: the interpreter's rows at L0 read 0.979 to 1.016 of 0.2.1's,
  none moved by the stack band's size, and the rows beyond 0.2.1's range are named in the section.
- ADR-027 accepted as built (the owner's decision D72): its kept lever in 0.2.2, the heap's access
  path for Windows alone with D62's switch, the departures in its slices' notes, the release
  verified by both release gates (ADR-027 "Verification at the release"); 0.2.2 tagged `v0.2.2` with
  both archives; fat LTO for the Windows build alone recorded for a later round.

### Changed

- On Windows the heap's access path (ADR-027 B.1 (ii); the owner's decision D69; slice WS-N4.1): a
  semispace's reservation carves its chunks off a bump pointer of its own and lends the words below
  it, which every heap operation borrows once through a view, so that a word access is no longer a
  call into the platform crate (the Windows build's assembly: 1 327 such calls in three crates, none
  left; the allocator's fill and the collector's copy now plain stores and load/store pairs);
  `mt-heap` gains no `unsafe`, `mt-platform` one lent slice. On macOS the heap's code is unchanged,
  shown by the measuring kit's `same-code`.

## [0.2.1] - 2026-11-06

ManyTalk 0.2.1, a patch release of ManyTalk 0.2 at the end of the round "the platform levers"
(ADR-026 D (a); the owner's decision D62): the language and the tools as in 0.2.0, with image
format 1, bytecode 2 and runtime layout 10 unchanged. Two of the round's levers are kept: the
release build in one codegen unit, which takes the interpreter's loops to 0.956 and 0.927 of
0.2.0's time at the release machine's two code layouts, and on Windows a timer thread for the
monotonic clock's sleeps, so that `SystemClock sleepMillis: 1` lasts about 2 ms in place of the
system's 15.6 ms tick. The §34.4 baseline is re-taken on the release candidate over two code
layouts: D39's three checks at 9.76×, 8.72× and 5.52× cold. Built with rustc 1.99.1 (58cf8f9c3
2026-10-13) on both platforms; the archives `manytalk-0.2.1-macos-arm64.tar.gz` and
`manytalk-0.2.1-windows-x86_64.zip`, which replace 0.2.0's as the supported series' (D45), hold
`manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`, `corpus/`, `spec/` and the documents,
each with its SHA-256 beside it. The release gate over 1000 seeds passes every step on the release
machine and, from a `git clone`, on the owner's x86_64 Windows machine, and so does ADR-024 D.4's
run without the ARMv8.1 atomics on the Mac (ADR-026, "Verification at the release").

### Added

- ADR-025 (Proposed, 2026-11-02), the design of the platform performance study by the owner's
  decision D54 ([ADR-025](docs/adr/ADR-025-platform-performance-study.md)): one measurement set run
  identically on the release machine, the owner's Linux machine and the owner's Windows machine, the
  same processor under Linux splitting each difference between the Windows and the Mac build into
  the processor's share and the operating system's, the two Threadrippers' memories apart; the §34.4
  benches reused, a measuring-only bench of the interpreter, the system's primitives and the memory,
  six variants never shipped and three optional configuration experiments for the owner, the slices
  of stream `WS-P3` and two questions for the owner, decided the same day (D55): standard
  installations, quiet below 1 % on the two x86 machines. Measuring only; documentation only.
- The platform study's measuring kit (ADR-025 B.2, C.1, D; slice WS-P3.1), measuring only: the
  bench `platform_costs` — one core's interpreter throughput through `manytalk run`, the wake by
  park/unpark and by spinning on one cache line on named placements, the timed waits' overshoot,
  thread spawn, process start, commit and first touch, the memory's latency and bandwidth, and,
  the owner's addition D56, hyper-threads against real cores (`smt`: the SMT yield and the
  per-thread slowdown of the interpreter, an integer loop, the chase and a streaming read) —;
  `tools/platform_study.py`, which runs a named set (A, B, C, the additions, the variants V1 to
  V6, V1 and V2 with D56's equal worker counts on cores against hyper-threads) identically on
  each machine — the lock, the hold's idle floor, the quiet limit of the owner's decision D55 (1 %
  on the two x86 machines, 5 % on the Mac) for a hold and every run, every reading also in busy
  threads, a fixed order and alternation, one JSON line per run —; `tools/machine.py topology`
  (the cores, the L3 slices, the processor groups and the study's placements, read on each
  system); the benches' CPU readings on Linux through `tools/machine.py`
  (ADR-025 Found 4: every reading there was NaN); and two measuring features compiled into no
  default build, `timer-period` (`timeBeginPeriod(1)` for our own process on Windows; ADR-007's
  note) and `zeroed-semispaces` (the Mac's and Linux's semispaces on Windows). Nothing ships: the
  image and the suites' counts are main's.
- The platform study's measurements on the release machine (ADR-025 D, E; slice WS-P3.4),
  measuring only: sets A, B and C and the additions in two sessions, the additions also at
  1 280 and 2 560 bytes of environment, and the variant V5 (`-C target-cpu=native` against the
  default `apple-m1`: no change beyond the rounds' spread), fifteen holds under the measuring
  lock, in `crates/mt-conformance/benches/RESULTS.md`'s section "The platform study (ADR-025):
  the release machine". Data, not checks: D39's checks are untouched.
- The platform study's measurements on the owner's Windows machine (ADR-025 D, E; slice
  WS-P3.3), measuring only: sets A, B and C and the additions in two sessions, the additions also
  at 1 280 and 2 560 bytes of environment, and the variants V2 (the processor groups, with D56's
  equal worker counts: packing onto a core's two hardware threads costs 1.4 to 1.7×), V3 (the
  1 ms timer: the timed waits end on time, the suites at 15 workers do not move) and V4 (zeroed
  semispaces: the reference suite 18 % faster), twenty holds with ProBalance off (D57), in
  `crates/mt-conformance/benches/RESULTS.md`'s section "The platform study (ADR-025): the owner's
  Windows machine". Data, not checks: D39's checks are untouched.
- The platform study's measurements on the owner's Linux machine (ADR-025 D, E; slice WS-P3.2),
  measuring only: sets A, B and C and the additions in two sessions, the additions also at 1 280
  and 2 560 bytes of environment, and the variants V1 (placements, with D56's equal worker counts:
  k workers on k/2 cores' both threads cost up to 1.8× the time of k cores'), V5 (`target-cpu`
  builds: the interpreter's loops at 0.87 to 1.00× of the default's time, the suite at 0.89 to
  0.94×) and V6 (glibc's huge pages: first touch at 0.27 to 0.42×, the chase past 4 MiB 7 to 15 %
  faster), twenty-one holds, in `crates/mt-conformance/benches/RESULTS.md`'s section "The
  platform study (ADR-025): the owner's Linux machine". Data, not checks: D39's checks are
  untouched.
- The platform study's analysis (ADR-025 A.2, A.3, F.4; slice WS-P3.5), documents only: the
  section "The platform study (ADR-025): the three machines compared" of
  `crates/mt-conformance/benches/RESULTS.md` splits each row's ratio of the Windows machine to the
  release machine into the processor's share (the Linux machine over the release machine: 1.3 to
  1.9 on the image-level rows) and the system's (Windows over Linux, the memories apart: 0.6 to
  1.3, the collector 1.6 to 2.6; the two x86 machines' clocks differ, by their systems or their
  firmware, not separated), with the parts the variants and probes price and the remainders left
  open, and ADR-025's notes answer S1 to S6 and give each lever's measured effect for the
  owner's decision on builds (the heap's Windows arm: the reference suite 0.82; the timer request;
  the workers over both groups; `x86-64-v3`: the Linux suite 0.885; huge pages) and the first
  hints on the hypervisor's influence. The round is complete; ADR-025 stays Proposed.
- ADR-025's amendment "placement" (Proposed; slice WS-P3.6) and the owner's decision D58: a
  follow-up of the platform study measuring code, data and stack placement and the cores' clock on
  the three machines, after a method finding — the benches' idle reading before each timed run lets
  a core's clock fall, and on the owner's Linux machine under the default EPP a busy core then runs
  at about 4.15 GHz for about 2.1 s before 5.42 GHz, so that the study's short Linux rows ran mostly
  in that ramp; the Linux machine at EPP `performance` and `kernel.perf_event_paranoid` 2 for the
  follow-up, the owner's settings.
- The placement follow-up's measuring kit (ADR-025's amendment, H.2 to H.10; slice WS-P3.7),
  measuring only: the measuring build `manytalk --features placement` — `MT_PLACEMENT`'s virtual
  shift of the image, real offset of the semispaces and stack pad at every executor's entry, and a
  report of each run (the method cache's hits, misses, evictions and clears per worker, the
  addresses the run found) —; `platform_costs`' section `clock` (a core's clock under a
  single-threaded load after an idle wait, by placement) and `interp`'s configurations alternating
  run by run, the warm test and the warm rule; `perf stat` counts of every doit's process on the
  owner's Linux machine (`--perf`), `tx_costs`' and `family_costs`' doits among them;
  `tools/platform_study.py`'s sets of the follow-up — the clock, the code set's builds and their
  second session, the pinned variants (V4 also over the rows it did not run, P3.5's items 3 and
  4 at three rounds: the owner's decision D59), the stack's two stages, the data and
  randomization —, Windows' `RUSTFLAGS` with
  `.cargo/config.toml`'s flags first and every `manytalk.exe` checked, `setarch -R`, the Windows
  clock sampler; `tools/machine.py describe`'s caches and the probe's placements. Nothing ships:
  the default `manytalk` is the study's byte for byte, the image and the suites' counts main's.
- The placement follow-up on the release machine (ADR-025's amendment, H.1 to H.7; slice
  WS-P3.10), measuring only, in seven holds under the measuring lock: the clock and the warm test,
  the code set's ten builds in two sessions, the stack's two stages of pads, the method cache's
  counts, the data's shifts and offsets, and randomization — a reshuffle of identical code moves
  the image-level rows by 3 to 6 %, one codegen unit runs the interpreter 2.4 to 8.0 % faster, and
  a stack pad of 2 304 bytes makes one row 1.90 times slower in every run —, in RESULTS.md's
  subsection "The release machine" under "The platform study (ADR-025): placement". Data, not
  checks: the default `manytalk` is the study's byte for byte.
- The placement follow-up on the owner's Linux machine (ADR-025's amendment, H.1 to H.7; slice
  WS-P3.8), measuring only, at EPP `performance` with `perf stat`'s counts (D58), in nine holds:
  the clock on every L3 slice, the code set in two sessions, V5 pinned, the stack, the data and
  randomization, and set A at boost (D59) — the cores' clock differs by L3 slice (5.44 GHz on the
  first, 5.05 to 5.16 on the others), builds differing only in layout run the `interp` rows at
  0.905 to 1.06 of the default's time, one codegen unit at 0.72 to 0.82, a stack pad of 2 304 bytes
  makes every `interp` row 1.22 to 1.52 times slower in every run without more store-to-load
  conflicts, and set A's benches at boost run at 0.77 to 0.92 of the study's times (each bench's
  median) —, in RESULTS.md's subsection "The owner's Linux machine". Data, not checks: the default
  `manytalk` is the study's byte for byte.
- The placement follow-up on the owner's Windows machine (ADR-025's amendment, H.1 to H.7; slice
  WS-P3.9), measuring only, in ten holds with ProBalance off (D57): the clock with the Windows
  sampler, the code set in two sessions, V4 and V3 pinned with D59's arm rows (question 6), the
  stack, the data and randomization — the default build's layout the slowest of the ten on `Plain`
  (the others 1 to 6 % faster), the functions aligned on 32 to 128 bytes 5 to 9 % slower on
  `garbage`, runs entering the interpreter's loop 2 352 or 2 368 bytes into a page 1.11 to 1.57
  times slower, V4 at both layouts 0.50 to 0.92 of the default on `interp` and 0.83 to 0.84 on the
  suite —, in RESULTS.md's subsection "The owner's Windows machine". Data, not checks: the default
  build's code is the study's.
- The placement follow-up's analysis (ADR-025's amendment, H.1, H.8, H.10; slice WS-P3.11),
  documents only: RESULTS.md's "The three machines compared" under the placement section sets each
  row's code, data and stack ranges on the three machines side by side (a few per cent each, about
  as far as the sessions), compares the cores' clocks (6.0 cycles a load in L1 everywhere; the Linux
  L3 slices and the Windows ranks 6 to 8 % apart), shows the stack band on all three machines (the
  interpreter's loop entered at certain stack offsets 1.04 to 1.90 times slower) and reads the
  cross-machine factors and the variants against placement; the comparison section's update re-reads
  P3.5's decomposition at boost (the Linux ramp 1.16 to 1.32 on the one-core rows) and finds none of
  its remainders to be placement. ADR-025's notes answer Q1 to Q3, give question 3's data for the
  owner (by its own rule (d)) and collect the follow-up's open findings. ADR-025 stays Proposed.
- ADR-025 accepted as built with its amendment "placement" (the owner's decision D60): the next
  round carries forward the heap's zeroed semispaces on Windows (V4: the interpreter's loops at 0.50
  to 0.92 of the time, the reference suite 0.82; its price, 4 GiB of commit per process at once,
  ADR-024 B.6, for that round's design) and the interpreter compiled in one codegen unit (the
  interpreter's rows but `garbage` at 0.72 to 0.82 on the Linux machine, 0.92 to 0.98 on the release
  machine); the stack band is left out for now, and these optimizations are revisited when a JIT
  compiler arrives. The amendment's question 3 goes to that round's design.
- The next round's scope (the owner's decision D61): beside D60's two levers, the segment heap on
  Windows, a high-resolution timer for the runtime's own timed waits there and a larger or two-way
  method cache, measured, and the measuring kit's three findings fixed; `x86-64-v3` left to specific
  builds, not the released baseline; ADR-025's question 3 decided (d): every baseline row with a
  reshuffle's range beside it, each change measured over two code layouts.
- ADR-026 (Proposed, 2026-11-04), the design of the platform levers by the owner's decisions D60
  and D61 ([ADR-026](docs/adr/ADR-026-platform-levers.md)): the heap's access path on Windows
  without the arm's cost per word (the committed words borrowed once per operation, the commit
  ahead of the carves kept), the interpreter in one codegen unit (the whole build or the
  interpreter's crate), the segment heap on Windows through the application manifest, a
  high-resolution timer thread for the runtime's sleeps on Windows, a larger or two-way method cache
  chosen by its counts, and the measuring kit's three findings fixed; each lever kept by its rule
  over two code layouts; ManyTalk 0.2.1 proposed; the slices of streams `WS-P4`, `WS-N3` and
  `WS-A13` and five questions for the owner. Documentation only.
- ADR-026's five questions decided (the owner's decision D62): as recommended — ManyTalk 0.2.1 at
  the round's end, the owner's Windows machine for the round, A.2's keep rules, D39's checks with
  their reshuffle reported and never checked, the timer's six foreign functions —; D61's fallback
  in the release build dropped for a run-time switch of `manytalk` that gives a process the zeroed
  semispaces on Windows, at their 4 GiB of commit (built with the heap's access path and not kept
  with it: D65, D66).
- The platform levers' measuring kit (ADR-026 B.6, B.2, B.5's counts, C.1, C.3, C.4; slice
  WS-P4.1), measuring only: `tools/platform_study.py`'s lever sets — `lever-cgu`, `lever-heap`,
  `lever-timer-segment`, `lever-cache` and `lever-candidate`, each its levers' target rows and A.1's
  guard rows over the base pair and each lever's own pair at two code layouts, L0 as Cargo builds
  the commit and L1 reseeded with `-C metadata=placement-N` (N the machine's seed, 1 on the release
  machine and on the owner's Windows machine, `platform_study.py seed`; a one-unit build's `fn-32`
  where the seed leaves its dispatch loop in place), builds from named commits (`--build
  ROLE=COMMIT`, `--extra NAME=COMMIT`), each Windows build checked by its own commit's
  `tools/pe_imports.py` —, `plan` (every hold projected from an earlier run's records and split at
  48 minutes) and `keep` (A.1's ρ₀, ρ₁ and σ for every row and each lever's verdict); the floor
  after the images (an image written only when its binary changed, three quiet readings after any
  build, a part refused as not quiet retried once with `--no-build`); the benches' runs' clock
  judged over a doit's busy threads, `--doit-flags` and `--settle-limit`; the measuring build
  `placement`'s simulations of B.5's candidate caches (`MT_CACHE_SIMS=on`) and their counts on the
  release machine — B.5's rule answers 1 024 sets × 2 ways, the selector's identity hash, the least
  recently used way, the reference suite's misses 4.9 times fewer —; `tools/baseline_check.py`'s
  `reshuffle` column, reported beside each check and never checked (D62, question 3); ADR-021 E.2's
  and E.3's notes; the tools' tests passing on the owner's Windows machine (two of the platform
  study's tests had failed there since ADR-025's kit); and the lever branches `lever-cgu-all` and
  `lever-cgu-interp` (one codegen unit, the whole build and the interpreter's crate). Nothing
  ships: the default `manytalk` is main's byte for byte, the image and the suites' counts are
  main's.
- The platform levers' budget decided (the owner's decision D63): on the owner's Windows machine
  each lever measured on its own target rows at five rounds and the guard rows once, at three
  rounds, in the combined candidate's session (about 20 holds in 13 hours, the sets as built needing
  37 in 22.2); on the release machine every lever with the guard rows at three rounds (about 8 holds
  in 5.5 hours).
- Execution time over build time for the release build (the owner's decision D64): the release
  build and the final checks (the release gates, D39's checks, the baseline and the measuring
  kit's builds) are decided on execution time, so one codegen unit's clean build against the
  base's is recorded, not checked (ADR-026 A.2 as amended), and its whole build's form is kept
  unless the crate alone gains as much at both layouts; intermediate tests build for build time,
  and should a codegen form be kept, the optimised commands of development take a profile with
  Cargo's default codegen units; thin LTO is a later round's question.
- The heap's access path not kept (the owner's decision D65): B.1 (d)'s rule (ii) read false on
  the release machine in five rounds, so neither B.1 path ships in 0.2.1, and a Windows-only form
  is a later round's question (ADR-026 "Owner decisions (D65, 2026-11-05)"). D62's run-time switch
  was built on the same branch and does not ship either (the owner's decision D66, correcting
  D65's record): on Windows the semispaces stay reservations committed as the allocator advances,
  and the switch goes to that later round.
- `tools/platform_study.py keep` reads the benches' tables by their rows' parameters (ADR-026 B.6
  item 4; slice WS-P4.1, after the holds' first records): a row is named by the cells its
  command's runs share and paired across every configuration of its part, or named as unpaired,
  never dropped. `interp`'s `loop` row is read (one codegen unit's mean had stood on seven loops of
  eight), `gc_costs`' rows pair, the timer's waits stand apart, the process starts and spawns are
  named by their commands, and `commit`'s second semispace and warm writes and `level0_costs`'
  idle tables are read; a bracketed run repeated at the quiet limit counts once. Tests on fixtures
  cut from the round's records. Measuring only: nothing ships.
- The platform levers' measurements on the release machine (ADR-026 C.3, D63; slice WS-P4.2),
  measuring only: the guard rows at three rounds and the target rows at five, ten holds at two
  code layouts, in `crates/mt-conformance/benches/RESULTS.md`'s section "The platform levers
  (ADR-026): the release machine". One codegen unit takes the interpreter's loops to 0.956 and
  0.927 of the base's time (the interpreter's crate alone recovering 0.84 and 0.63 of that gain)
  and the suites to about 0.95, its clean build 2.11 times the base's; the heap's access path
  (B.1 (d)) leaves two guard rows above their spread at five rounds (the reference suite, an empty
  transaction inside), and B.1 (c) costs the guard rows 20 to 38 %; the method cache leaves the
  reference suite at 0.985 and 0.984, so its other holds were skipped. Data, not checks: D39's
  checks are untouched, and the verdicts are WS-P4.4's.
- The platform levers' measurements on the owner's Windows machine (ADR-026 C.3, D63; slice
  WS-P4.3), measuring only: each lever on its own target rows at five rounds, seventeen holds at
  two code layouts with ProBalance off (D57), in `crates/mt-conformance/benches/RESULTS.md`'s
  section "The platform levers (ADR-026): the owner's Windows machine". One codegen unit leaves
  the interpreter's loops at 0.99 of the base's time; the heap's access path (B.1 (d)) takes them
  to 0.80 to 0.95 and the reference suite to 0.91 and 0.90, still up to 16 % above the zeroed
  semispaces'; the timer's probe sleeps 1.995 ms; the segment heap's small allocations take 0.63
  to 0.78 of the base's time; the method cache leaves the reference suite at 0.96 and 0.99. The
  guard rows wait for the candidate's session (D63). Data, not checks: D39's checks are
  untouched, and the verdicts are WS-P4.4's.
- The platform levers' candidate on the owner's Windows machine (ADR-026 C.3, A.1 (ii), D63;
  slice WS-P4.3, its second window), measuring only: the kept levers together, one codegen unit
  and the timer, against the round's base on A.1's seven guard rows and the timer's two, four
  holds at two code layouts with ProBalance off (D57), in the subsection "The candidate's
  session" of `crates/mt-conformance/benches/RESULTS.md`'s section for that machine. None of its
  140 rows lies above its spread: the interpreter's loops at 0.990 and 0.991 of the base's time,
  the reference suite at 0.965 and 0.995, the suites at 15 and 63 workers at 0.97 to 0.99, and the
  probe's sleep 1.995 to 2.000 ms against the base's 15.8. Data, not checks: D39's checks are
  untouched, and the verdicts are WS-P4.4's.
- The platform levers' verdicts (ADR-026 A.1, A.2, D63; slice WS-P4.4), documents only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "The platform levers (ADR-026): the
  verdicts". One codegen unit in the whole build's form and the timer are kept: the candidate's
  session on the owner's Windows machine leaves none of its 140 rows, A.1's guard rows and the
  timer's, above their spread (D63), and no lever was measured apart. The heap's access path is
  not kept (D65), nor the segment heap, whose process start is slower on its own target rows, nor
  the method cache, which misses its 2 % on both machines. B.7's recipe for an x86-64-v3 build of
  one's own on Windows is in `docs/getting-started.md`.
- The §34.4 baseline of 0.2.1 (ADR-026 C.2, D (a); slice WS-P4.5), measuring only, in
  `crates/mt-conformance/benches/RESULTS.md`'s section "ManyTalk 0.2.1: the §34.4 baseline
  (release candidate 997a25b1)", the one `tools/baseline_check.py` reads: every category measured
  with the flag off on the release candidate, for the first time over two code layouts, every
  number written L0 (L1), the criteria binding L0 and the reshuffle reported, never checked. The
  release gate's three checks hold cold at L0: 9.76× for 10 µs bodies on 15 workers, 8.72× for
  100 µs bodies inside one transaction and 5.52× for 10 µs bodies inside one transaction, against
  8×, 7× and 5× (9.42×, 8.94× and 5.50× at L1); 10.85×, 8.85× and 5.77× warm. The first reads below
  0.2.0's candidate's 10.28× by its bench's inline loop, which ran 5 % slower than the same doit's
  in 0.2.0's session and alike in this one (the doit itself 9.89× against 9.67×). C.1's
  dispatch-bound `Plain` loop takes 0.936 to 0.955 of 0.2.0's candidate's time at L0, one codegen
  unit's gain; a few of the transaction manager's in-process rows moved by nanoseconds either way,
  no image-level row with them.
- ADR-026 accepted as built (the owner's decision D67): its two kept levers in 0.2.1, the
  departures in its slices' notes, the release verified by both release gates and D.4's run
  (ADR-026 "Verification at the release"); 0.2.1 tagged `v0.2.1` with both archives.

### Changed

- The release build in one codegen unit (ADR-026 B.2 (a); WS-P4.4's verdicts, the owner's
  decision D64): `[profile.release]`'s `codegen-units = 1` in place of 16, every crate, for the
  shipped binary, the gates and the benches. On the release machine the interpreter's loops take
  0.956 and 0.927 of the round's base at its two code layouts and the suites about 0.95, on the
  owner's Windows machine 0.99. A clean release build takes about 2.1 times as long on both, which
  D64 accepts for the release build and the final checks; development's optimised commands build
  with `--profile optimised`, the release profile with Cargo's 16 units.
- On Windows a sleep on the monotonic clock ends through a timer thread (ADR-026 B.4, the owner's
  decision D62; slice WS-N3.2; kept by WS-P4.4's verdicts): one thread per session, started at the
  first sleep under `run`, `serve` or the parallel executor, waits on a high-resolution waitable
  timer (`mt_platform::HighResolutionTimer`, whose six `kernel32` functions join D52's list) for
  the earliest deadline and fires it. `SystemClock sleepMillis: 1` lasts about 2 ms there (1.995
  measured) in place of the system's 15.6 ms tick, without `timeBeginPeriod` and without waking
  the idle workers more often; the suites at 15 and 63 workers stay within their spread. macOS
  changes nothing.

## [0.2.0] - 2026-11-02

ManyTalk 0.2 (milestone M8): the reference language as in 0.1, and restricted Level 0
(specification stage 7) behind `--level0`, off by default; for macOS on Apple Silicon and, new,
Windows 11 on x86_64. Beside it weak references, durable browser sessions and the work 0.1 handed
over; runtime layout version 10, so an image of 0.1 is rebuilt. Built with rustc 1.99.1 (58cf8f9c3
2026-10-13) on both platforms; the archives `manytalk-0.2.0-macos-arm64.tar.gz` and
`manytalk-0.2.0-windows-x86_64.zip` hold `manytalk` (`manytalk.exe` on Windows), `kernel.mtimage`,
`corpus/`, `spec/` and the documents, each with its SHA-256 beside it.

### Added

- **Restricted Level 0 behind `--level0`** (ADR-022; the owner kept the flag, off by default,
  D49). `run`, `test`, `serve` and `verify --fixpoint` take the session flag under either
  executor; under the default reference executor it is a deterministic form for tests. A send of a
  method whose bytecode stores into no object, its receiver and arguments immutable or never read
  by it, may run ahead as a speculative attempt on another worker while the method that sent it
  goes on, and its result is waited for where it is first used. An attempt reads only immutable
  data and what it allocated itself; anything else drops it before it has any effect, and the send
  runs again in its place, so the answers are the reference language's with the flag or without
  (§21.4). Programs are standard Smalltalk with nothing to change: Level 0 adds no syntax, and a
  predictor stops trying what does not pay. `RuntimeDiagnostics levelZeroMode`, `levelZero` and
  `withoutLevelZeroDo:` and the attempts listed by `RuntimeDiagnostics attempts` are diagnostics
  (§21.6). A stage-7 gate, `scripts/stage7-gate.sh`, checks it with a differential oracle — every
  test's outcome under the flag against the reference executor's without it, the pass traces of 65
  scripted tests and the digests of seeded workloads — and the two stage-7 rows (F-34.3-191,
  F-34.3-192) pass behind the flag. Measured on 15 workers (slice WS-P2.3;
  `crates/mt-conformance/benches/RESULTS.md`): several independent pure sends of 100 µs bodies
  inside one method run 3.1× faster for four and 5.1× for eight, of 10 µs bodies 1.5× and 2.0×,
  and a send whose own run is under 5 µs stays inline; an attempt costs 0.89 µs on one worker and
  1.36 µs on 15, the round trip of a send with an empty body 2.48 µs; with the flag on and nothing
  to speculate, a dispatch-bound loop runs within 2.3 % of its time without the flag, either way
  (−2.3 to +0.4 %); and a workload whose every attempt is dropped runs at 0.97–1.00× its time
  without the flag.
- **Restricted Level 0's own costs lowered** after the measurement the go/no-go was taken on
  (slices WS-L1.4 to WS-L1.6 and WS-C9.1; the owner's decisions D48 and D51): a send refused for
  its receiver or an argument teaches the predictor as a dropped attempt does; an accepted attempt
  frees its slot at once, so a long loop in a doit or a server keeps speculating; a method dropped
  or refused three times is not tried again until the code changes; the predictor's floor counts
  an attempt's own run, 5 µs; a method that sends to `self` or passes it on speculates only on a
  receiver that is an immediate, a value, a read-only object or a class; and three walks of the
  corpus sort only the classes they keep. On the tests both settings pass, the corpus's own tests
  now run 4.7 % longer under the flag, where they ran 10–12 % longer when it was first measured,
  and the soak's selection 9.3 %. Neither a hint pragma nor a compiler analysis was added (D51):
  ADR-022's rule that Level 0 adds no syntax stands.
- **Weak references** (ADR-023; the owner's decisions D44 and D47): `WeakArray`,
  `WeakIdentitySet`, `WeakIdentityKeyDictionary` and `Ephemeron` hold identity objects without
  keeping them alive. An entry nothing else reaches vanishes at a collection without a message,
  nothing finalized; an ephemeron's value lives as long as its key is reached from elsewhere; a
  value is refused at the store, having no lifetime to end. Every entry is held strongly in
  class-side state and globals, in shared regions, in lent storage and while its owner is inside a
  transaction. The runtime's own structures are weak too: the symbol table drops the Symbols
  nothing uses, and an idle actor nothing reaches is reclaimed by the next collection. With them
  `#type : #weak` and `#type : #ephemeron` in class definitions, `RuntimeDiagnostics
  weakReferences`, the rows R-28.4-01 to R-28.4-04 of §28.4, and the corpus idiom
  `ExampleForgettingRegistry`.
- **The Windows version** (ADR-024; the owner's decisions D48 and D52): `manytalk.exe` for Windows
  11 on x86_64, its archive a zip with its SHA-256, its image the same bytes as macOS's; the
  README's quickstart runs as written in PowerShell and in Git Bash, and the scripts and tools of
  the gates under Git Bash; Windows' system calls sit behind safe wrappers in a crate of their own,
  `mt-platform`. ARM64 Windows keeps compiling, from source and untested. The release gate over 1000
  seeds passes on the owner's x86_64 machine, its browser step when rerun alone after one console
  error (D53).
- **Durable browser sessions** (the owner's decision D42): a tab's session outlives a reload — an
  evaluation running across it answers afterwards, and the workspace's text, the browser's
  selection and the inspector's objects come back —; the other tools keep answering while an
  evaluation runs, and the Processes view cancels it; a duplicated tab takes the session over.
- **More in the browser tools:** Implementors and Senders of a method's selector; the Processes
  view's Workers column — per process the workers running it, its speculative attempts and the
  members of its parallel operations, with the busy workers of the total (the owner's decision
  D43) —; the session's actors, with Close… where the session may close one; the inspector's
  indexed elements a page at a time; restricted Level 0's attempts and counts under *Provisional
  attempts*. The tools 0.1 left out (D37, question 6) are all built.
- **What 0.1 handed over:** a literal `under:` plan built once in both compilers (a future under
  an empty plan 2.50 µs where it took 13.50); a member of a 10 000-member structured operation
  costing what one of 2 000 does (the whole operation 107 ms where it took 1 379); retired region
  tags issued again once a collection proves that no live object carries them; `manytalk
  inspect`'s census of the methods Level 0 may speculate; the test runner's soak line, per-test
  budget and report of actor turns that outlive their test; the baseline's checks bound to the
  release machine and measured warm beside cold.
- **The §34.4 baseline of 0.2** (slice WS-P2.3; `crates/mt-conformance/benches/RESULTS.md`,
  ADR-022's notes of slice P2.3): every category measured with the flag off on the release
  candidate, pass 1's and 0.1.0's numbers beside each and restricted Level 0's with the flag on
  beside them, every run bracketed by CPU readings, then re-checked on the release tree, the
  section `tools/baseline_check.py` reads. The release gate's three checks hold on the release
  tree: 10.07× for 10 µs bodies on 15 workers, 9.20× for 100 µs bodies inside one transaction and
  5.73× for 10 µs bodies inside one transaction, cold, against 8×, 7× and 5×; 10.83×, 8.88× and
  5.62× warm. The bench of restricted Level 0's costs, `level0_costs`, describes round 3's
  predictor in its printed notes.
- 1817 SUnit tests, 1726 passing and 91 skipped under each executor, 1773 passing and 44 skipped
  with `--level0`; the fault-injection build 1770 passing and 47 skipped, all 1817 passing with the
  flag; every row of stages 1 to 6 passing under both executors and the two of stage 7 behind the
  flag; the release gate over 1000 seeds passing on both platforms, on Windows its browser step when
  rerun alone after one console error.

### Changed

- The staged-conformance statement is ManyTalk 0.2's: every execution without `--level0` a
  reference execution, restricted Level 0 behind it, broader Level 0 left out;
  `StagedConformance current` answers the version `'0.2.0'`, the session's Level 0 mode and the
  platforms `#(#'macos-arm64' #'windows-x86_64')`.
- **Runtime layout version 10** (the collector's weak policy, then ephemerons): `manytalk verify`
  refuses an image of 0.1, and `run`, `test` and `serve` do not check the layout, so an older
  image is rebuilt with `manytalk build` before a 0.2 binary runs it.
- A reload reattaches to its browser session instead of starting a new one, and an evaluation runs
  in the session's own evaluator actor, which owns what it allocates.
- The tag budget bounds the region tags held at once, no longer those ever issued: a workload
  exhausts it only by spending it between two full collections.
- The release gate also runs the stage-7 gate, the statement with and without `--level0`, the
  durable sessions' browser legs, `--cancel` and `--workers`, and checks the version 0.2.0 in
  three places; its three regression checks bind the release machine, a rerun elsewhere being data
  (D39), and are reported warm beside cold.
- The owner's 8× target for 10 µs bodies inside one transaction is closed for 0.2 (D46): three
  further levers were built and measured and none is kept; the row's check stays at least 5×
  cold.
- `manytalk inspect` takes about 0.3 s in a debug build where it took 12 s.
- `SECURITY.md` names a security contact, `incident@hyper-go.com` (D41).

### Removed

- `manytalk test`'s close of the idle actors each test leaves (the owner's decision D47): a
  collection reclaims those nothing reaches, as outside the runner.
- Support for 0.1.x: only the current series, 0.2.x, is supported (the owner's decision D45).
- The in-image parser's `unquote:` and `symbolBodyOf:`, replaced by the scanner's unquoting of a
  literal's bytes.

### Fixed

- The in-image compiler took time quadratic in the length of a literal holding a non-ASCII
  character (since M7): a 64 KB literal beginning with é parses in 53 ms where it took 2.3 s.
- The boot planner refused a third root of `Object` but not a second class without a superclass,
  which planned beside `Object`, unseen by every walk from it (since M7): it is refused as the
  third root is (Foundation §1).
- A re-armed process — `manytalk test`'s `runCase` — kept the cancellation mask of its last
  settlement.
- A transfer endpoint's record could outlive its recipient and its producer (since M2): a
  recipient that terminated just after its producer had published, between the producer's endpoint
  step and its own settlement, left the record `Abandoned` for good, which the release gate's soaks
  met at 63 workers on Windows and 10,000 seeds of four tests meet on the Mac. The producer now
  marks a record it keeps under the lock it decides in, and whichever side comes last frees it
  (§4.20.4).
- On Windows, found by the release gate's rehearsal there: the browser check timed out on a
  screenshot of a tab another tab covered, and a relative program missing under a command's
  directory was looked for beside the parent instead.
- Races in two tests: a helper read the processes' snapshot twice, and a test harness let the
  `SystemChangeNotifier`'s turns speculate inside a test's region.

### Specification

- None consumed in M8. Pending: F-34.3-194's reference to "§3.1 item 3", which does not exist,
  waits for the owner's next revision of the Foundation (D35, D36); the row is tested
  unconditionally.

### Known limits

- **What 0.2 leaves out** (the staged-conformance statement, `docs/conformance.md`), each refused
  before effect with its test: broader Level 0 (stage 8), replay, public `become:`, unrestricted
  native integration, describers, persisted non-quiescent images, parcels, a debugger, platforms
  other than macOS on Apple Silicon and Windows on x86_64, and remote access. The nine rows of
  stages 8 and 9 stay `missing`.
- **What restricted Level 0 does not gain:** loops and collections, whose block answers each
  result at once; work inside a transaction, where nothing speculates; a send touching borrowed
  storage; a result stored into an object, since a speculative result lives only on the stack of
  the method that sent it — each a lever for M9's broader Level 0. Code that looks pure but reads
  mutable state pays: the corpus's own tests run 4.7 % longer under the flag and the soak's
  selection 9.3 %. Level 0 needs workers: under the reference executor it gains nothing.
- The tag budget: about 1.3 hours of allocating parallel callbacks on 15 workers without a full
  collection exhausts it, where such a workload collects about every half second.
- Weak structures hold every entry strongly in class-side state and globals, shared regions, lent
  storage and while their owner is inside a transaction; nothing is finalized.
- The browser's edits live in the running image unless `serve --sources-dir` writes them back; a
  new version of a class with subclasses is refused (D37, question 12); an actor an earlier
  evaluation of a browser session spawned is listed but can be closed only by that evaluation or
  by itself (ADR-017 E.2; D50).
- On Windows a short sleep lasts the system's timer tick, about 15.6 ms; a write blocked on a peer
  that stopped reading ends at its send timeout, at most 30 s, not at a close; the x86_64 archive
  under ARM64 Windows' emulation is not supported.
- The archives are unsigned, the macOS one not notarised (Gatekeeper; D37, question 15) and the
  Windows one subject to SmartScreen and Smart App Control (D52): the README says what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an
  authenticated user can spawn tasks and actors until the ledger and the actor table are full; an
  actor something still reaches, a busy actor and two actors in a request cycle stay; no TLS.
- The regression check of 10 µs bodies inside one transaction holds at at least 5× on the release
  machine, 5.73× cold on the release tree; the owner's 8× target is closed for 0.2 (D46).

## [0.1.0] - 2026-10-28

ManyTalk 0.1, the first outcome of the mission statement — a Smalltalk image corpus and a VM for
macOS on Apple Silicon: the reference language of the Foundation Specification, stages 1 to 6 under
both executors, Level 0 disabled. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13); the archive
`manytalk-0.1.0-macos-arm64.tar.gz` holds `manytalk`, `kernel.mtimage`, `corpus/`, `spec/` and the
documents, its SHA-256 beside it.

### Added

- **M0 Foundation (2026-10-17).** The repository: the specification under `spec/`, the documentation
  set, a Cargo workspace of 17 crates (Rust 1.99, edition 2024), the conformance matrix generated
  from the specification, `scripts/check.sh`, the MIT license; ADR-001 to ADR-008 with the evidence
  of four spikes — lazy side-table object IDs, the access barrier's per-operation cache, native
  continuation frames, a commit clock that ordinary shared writes do not tick —; `mt-syntax` parsing
  all 138 076 methods of the Pharo 12 sources with no false rejection.
- **M1 Executable reference core (2026-10-17), stage 1.** `manytalk build`, `inspect`, `verify`,
  `run --eval`, `test` and `serve`: the Tonel corpus compiled by the Rust compiler, lowered and
  booted by `Smalltalk bootstrap` in the image (ADR-009's first two phases), two builds of the same
  sources byte-identical; the object header, object IDs and identity hashes; values with
  descriptors and equality domains; process-owned regions behind the access barrier; the
  interpreter with closures, capture manifests and safe callables; the kernel corpus, every class
  commented; the in-image web server with a token-gated page, the workspace, the transcript and
  the view-only system browser (bytecode version 2); every stage-1 row passing.
- **M2 Scheduler and independent concurrency (2026-10-18), stage 2.** A seeded reference executor
  with checkpoints and schedule scripts, and a parallel executor running N workers over one shared
  heap (ADR-011, ADR-015); futures, tasks with cancellation and priority, pools, shared storage,
  transfer endpoints and failure publication; immutable temporaries (`| var x |` for a cell), one
  `under:` plan per operation and sealed class-side state (ADR-012 to ADR-014), with `manytalk
  convert` and `manytalk lint`; one task per web connection and the processes tool; every stage-1
  and stage-2 row passing under both executors, with a 1000-seed soak.
- **M3 Actors (2026-10-18), stage 3.** Actors with a home region and turn authority (ADR-017):
  one-way messages and requests run as turns in acceptance order, with non-reentrant exclusion
  across waits; bounded mailboxes with rejecting or waiting admission; transfer envelopes accepted
  all or none; the lifecycle of §15.7; wait-chain diagnostics with cycles; idle actors saved in the
  image; the `Transcript`, `SystemChangeNotifier` and the web listener as actors, with a clean
  server stop and an actor inspector; reference-free values and declarative export projections
  (ADR-016 §2–3); runtime layout version 3; every stage-1 to stage-3 row passing under both
  executors, with a 1000-seed soak.
- **M4 Structured execution (2026-10-19), stage 4.** Grants and borrows (§4.15–4.16), allocation
  leases with redelegation, one quota per lease tree and temporary footprints (§4.21–4.23); task
  scopes, parallel collections, reductions and transfer collections, each taking its plan with one
  `under:` keyword and accepted all or none over the full admission ledger, with bounded aggregates
  and the fault-injection rows of §27.6.10 (ADR-018); after the Foundation's revisions of
  2026-10-19, default allocation leases, scoped results observed per fork, the cancelled-producer
  condition, compile-time boundary-capture warnings and default-bounded mailboxes; terminated
  actors' records reclaimed; cheaper children (10 µs callbacks of one `parallelCollect:` 10.2× on
  15 workers); structured work inside actor turns; the region and lease inspector; the §33.6
  examples of stage 4; runtime layout versions 4 to 6; every stage-1 to stage-4 row passing under
  both executors, with a 1000-seed soak.
- **M5 Transactions (2026-10-21), stage 5.** `Transaction atomic:` with its abort boundary —
  owner-only state rolled back through an undo log, execution state restored, internal retry with
  backoff, `afterCommit:`, code changes dooming attempts —; TL2 over every shared location with
  strong isolation and one commit clock ticked by writing commits; failure export across the
  boundary (typed reconstruction, `TransactionFailure`, a reserved failure under exhaustion) and
  §18.1's rule for warnings and notifications; the effect gate; `AccessSuspended`, `awaitAt:` and
  waits on transaction-local grants; shared regions of ordinary objects; the provisional-attempts
  view; the §33.6 examples 16–19 (ADR-019, runtime layout version 7); every stage-1 to stage-5 row
  passing under both executors, with a 1000-seed soak.
- **M6 Closed parallel transactions (2026-10-23), stage 6.** `Transaction atomicNested:`;
  `parallelCollect:`, `parallelDo:` and the reductions inside a transaction, their invocations
  closed child transactions — members of a family established in logical order, each with a
  witness of the reads and authority verdicts its evaluation depends on —, later members running
  ahead of their turn as candidates within the speculation window (`--speculation-window`, 16 by
  default); whole-outer-attempt retry; failures across child boundaries; plans' borrows and
  allocation leases inside transactions as transaction-local grants; families in the
  provisional-attempts view; the §33.6 examples 4, 15 and 24–26; a `stateright` model check of
  the family protocol (ADR-020); 100 µs bodies inside one transaction 7.95× on 15 workers, the
  owner's target; every stage-1 to stage-6 row passing under both executors, with a 1000-seed
  soak.
- **M7 First outcome: ManyTalk 0.1 for macOS (2026-10-28).** Designed in ADR-021 and
  decided by the owner (D37), built in three rounds:
  - *The vocabulary* (slice M7.0): version `0.1.0`; `manytalk --version` naming the image format,
    bytecode and runtime layout versions; runtime layout version 8, the class-side declarations
    record holding `{ name. form }` pairs.
  - *The in-image compiler* (WS-B6): `Kernel-Compiler`, the Rust compiler's front end, back end
    and verifier mirrored in ManyTalk — `Scanner`, `Parser`, `ClassDefinitionReader`,
    `ScopeAnalyser`, `BindingRules`, `CodeGenerator`, `BytecodeVerifier`, `MethodCompiler` —, its
    models assembled by `compiledMethodAssemble` under the Rust verifier; the bootstrap fixpoint,
    `manytalk verify --fixpoint`: every method of the corpus recompiled in the image to the
    bytecode `build` installed, 0 differences, each package's methods compiled by one
    `parallelCollect:`; the browser's saves compiled in the image.
  - *The class-side forms and the package records* (WS-B7): `local`, `dynamic` and `once` before
    a class-side variable's name, shortcuts compiled to the bytecode of their standard form — a
    constant holding a `ProcessLocal`, a `DynamicBinding` or a `WriteOnce` —; `Smalltalk
    packages`; the boot planner refusing a third root of `Object`.
  - *The runtime* (WS-A11): the class-definition primitives — a class of any kind defined at run
    time, sealed and bound last, its forms' facilities built into region 0 —; methods and subclasses
    read in one published version; `objectId`, `ownerOf:`, the collection and tag-budget counters;
    closed children toward M4 parity (WS-A11.2) — a family member's hand-in establishes its own and
    its successors' successes under the family's acceptor's role, the hot shared locks tried before
    they block —, so G.5's 10 µs bodies inside one transaction reach 6.02× on 15 workers (1.90×
    before); the format kind `variableByteAscii`, written when an all-ASCII byte value is completed,
    so that `String >> at:` and `size` take constant time on it (WS-A11.3; runtime layout version
    9); a worker-local batch of reserved subdivision records, so that a structured child's first
    allocation takes no global lock and allocating callbacks scale as compute-only ones do
    (WS-A11.5).
  - *Code modification and the corpus* (WS-C8): the two roots of `Object`, 42 classes re-parented
    under `IdentityObject` or `ValueObject`; `PackageManager`, the one writer of code modification:
    method saves and removals, packages, classes of any kind defined at run time, the §28.6.1
    classifier, new versions with the old class retired and its values kept, class removal;
    `WriteOnce` and `SharedCache`; `manytalk lint`'s checks of class and package comments and of
    where the code-modification primitives are declared.
  - *The web tools* (WS-E8): the editing browser — methods, packages and classes, a header
    classified before it is saved, Create new version, retired classes listed read-only, the Tonel
    export — with change events across tabs and a textarea editor; `manytalk serve --open`, and
    `--sources-dir`, under which every change is written back to the Tonel files through
    `fileWrite`; the object inspector; the collection diagnostics and the leases' regions;
    `server.cancelConnection`; where a debugger would be, a failed evaluation's logical stack and
    callbacks' unhandled errors in the Transcript.
  - *Conformance and the release gate* (WS-D7): the staged-conformance statement in
    `docs/conformance.md` and in the image (`StagedConformance current`), rows `R-21.1-01` to
    `-08` proving its refusals; row `R-1-01`, the two roots; the M7 legs of F-34.3-186 and
    F-34.3-187; `docs_check.py` and `web/embed.py --check` among the gates;
    `scripts/release-gate.sh` — the stage-6 gate, the fixpoint, the statement, the browser checks,
    the baseline, the clean-machine quickstart, `check.sh`, the version and the archive —,
    `scripts/quickstart-check.sh` and `tools/baseline_check.py`.
  - *The baseline* (WS-P1): the §34.4 baseline of every category, `sched_costs` and `gc_costs`
    beside M5's and M6's benches, in `crates/mt-conformance/benches/RESULTS.md`; ADR-021 E.4's
    experiments decided by their rules (WS-P1.2): `#[inline]` on the heap accessors a shared read
    crosses crates for, not thin LTO, the release profile written out in `Cargo.toml`, the barrier's
    caches kept as they are; the two ratified numbers and D38's check of the owner's target row as
    the release gate's regression checks; every category measured again on the release candidate
    (WS-P1.3): G.5's 10 µs bodies 10.17× on 15 workers (at least 8×), 100 µs bodies inside one
    transaction 8.79× (at least 7×), 10 µs bodies inside one transaction 5.68× (at least 5×); and
    re-checked on the release tree (WS-P1.4), the candidate's binaries over an image with WS-K8's
    test and WS-K9's assets, every other category carried over: 10.26×, 8.81× and 5.72×. On a
    second machine, an Apple M3 Ultra (WS-P1.5), a clean installation from GitHub passes the
    quickstart and every step of the release gate but step 5's rerun of D38's row, which reads 4.50×
    on 15 workers there (the ratified rows 11.10× and 11.35×).
  - *Documentation and the release* (WS-H1): `scripts/package.sh` with the archive's smoke test;
    the image found next to the executable and through `$MANYTALK_IMAGE`; the README's quickstart
    as the clean-machine check's input; the release documentation.
  - 1606 SUnit tests, 1562 passing and 44 skipped under each executor, all 1606 passing in the
    fault-injection build; every row of stages 1 to 6 passing under both executors; the release
    gate passing every step over 1000 seeds on the release machine, and on a clean installation
    from GitHub on an Apple M3 Ultra every step but the bench rerun of D38's row, whose check
    binds the release machine (D39).

### Changed

- The Foundation revisions consumed as the owner approved them (see Specification): `==` on a
  value is representation identity and numbers have one total order, NaN above every number;
  structured children allocate under default allocation leases, private allocation is a request
  and redelegation has no depth (D20); a scoped result is observed once its fork has settled
  (D21); observing a cancelled producer signals `ProducerCancelled` instead of cancelling the
  observer (D22); a block sent to a boundary operation that captures a `var` cell without a
  snapshot or `self` of an identity class draws a compile-time warning, and capture refusals name
  the capture and the fix (D27); a mailbox spawned without a capacity holds 1024 messages and
  rejects beyond them (D30); the admission ledger's walks take one step per live record (D31);
  a `Warning` or `Notification` that no handler inside a transaction accepts stays inside it
  (D33).
- The two roots of `Object` (slice WS-C8.0): every class is a subclass of `IdentityObject` or
  `ValueObject`; a class defined at run time under `Object` is refused before effect, and the
  boot planner refuses a third root.
- `Transcript` output is asynchronous, through the `Transcript` service (M3); `manytalk run`
  drains it before the result and `manytalk test` after every test.
- The runtime layout versions 3 to 9 and bytecode version 2: an image is rebuilt from its sources
  by the binary that runs it, and `manytalk --version` names the versions that binary expects.
- The image lookup (slice WS-H1.1): `--image`, `$MANYTALK_IMAGE`, `build/kernel.mtimage` in the
  working directory, then `kernel.mtimage` next to the executable, before an image is built from
  `corpus/`.
- The default speculation window is 16 (M6): members inside a transaction run ahead of their
  turn.

### Removed

- The parallel sequential fold `parallelFold:initial:` and its `under:` form (D26): a fold whose
  every step depends on its predecessor's result is `inject:into:`.
- The redelegation depth with its protocol (D20), and the programming-model examples 13, 27 and
  28; their matrix rows keep the status `withdrawn`.
- The keyword-per-facet plan selectors of the specification's illustrative forms
  (`futureSnapshotting:`, `fork:borrowing:` and their kin): one `under:` plan per operation
  (ADR-013), into which `manytalk lint --fix` rewrites them.
- `transcriptTake` (M3) and `mt-net`'s unused `allow_remote` parameter: no switch can bind the
  server beyond loopback.
- Not shipped, by the owner's decision (D37, question 6): `diag.workers`, `lifecycle.actors` and
  `lifecycle.closeActor`, for a 0.1.x release.

### Fixed

- `WebSocketFrame` read a client frame of 127 payload bytes as carrying a 64-bit length, ending
  the connection (present since M1; RFC 6455 §5.2).
- M4's quadratic footprint registration: §4.13.4's disjointness test over a sorted index per
  region, 10 000 registrations in about 82 ms where they took 101.6 s (ADR-021 E.4 e).
- A layer's failure export named the attempt instead of the layer as the aborted scope, so a
  value the layer allocated inside a typed payload referred into discarded storage (M6).
- `Json renderString:on:` walked a String with `at:`, O(index) on non-ASCII text, so a package's
  export ran past its step budget (M7).
- `String >> at:` and `size` copied and decoded the whole string at every call, so every
  character loop was quadratic (WS-K2, M4).
- Primitives that read or wrote the application storage they received without the access barrier
  (WS-K1, M3; A4.7); mixed numeric comparisons converted to a Float; `SystemClock sleepMillis:`
  under `manytalk serve` lasting until the server stopped (WS-K3); blocking-service wakes and
  completions that could be lost or kept (WS-K4 to WS-K6); a borrow's return restoring its marks
  outside the tables' lock; allocation chunks appended out of address order; rooting bugs found by
  the collector's stress mode; reconstructed exceptions kept alive for the whole session; races in
  tests of the serve command, actors, mailboxes and scopes.
- `manytalk` panicked when the reader of its output went away (`manytalk inspect … | head`); it now
  exits with status 141, as a shell expects after a broken pipe (WS-K7).
- A method change named by a class that had been removed installed into the retired class; it is
  refused, and a package's classes are read from the global table instead of a walk over every
  subclass of `Object` (WS-K7).
- The archive's README linked `spec/` and `CONTRIBUTING.md`, which the archive lacked: it ships
  both, and the release gate checks the archive's links (WS-K7; ADR-021 G.1).
- The release gate's 1000-seed soak spent about four seconds a seed, over an hour in all, in
  `PackageManagerTest>>testTwoProcessesClassDefinitionsNeverInterleaveInTheManager`: its check
  that one class bears the name sorted every linked class by name (`Smalltalk allClasses`), some
  29 000 after the earlier tests' seeds, since a removed or replaced class stays linked; it counts
  the name among `IdentityObject`'s subclasses, 40 ms a seed there (WS-K8).
- The browser's text panes had grips that resized nothing, the class definition's and the comment's
  among them: a pane that grows with the window takes its share of the space, whatever height a
  grip sets. The class pane's definition and comment now share its height through a divider, the
  *Comment* row between them, which the pointer drags and the arrow keys move (the WAI-ARIA window
  splitter), the tool bar under them staying where it is; the method editor, the export's text and
  the workspace's text, each the one pane at its tool bar, fill their space without a grip (WS-K9).

### Specification

- 2026-10-17: the Foundation Specification, the Companion and the mission statement moved into
  `spec/` unchanged.
- 2026-10-19: an editorial revision and thirteen revisions drafted with the owner and approved by
  them — value identity and the numeric domain (§1.1, §1.2, §1.5, §1.8.4), the forms of global
  and class-side bindings (§4.9.1–4.9.2, D19), default allocation leases and redelegation without
  a depth (§4.3, §4.21–4.22, D20), scoped results observed per child (§10.3, D21), observing a
  cancelled producer (§9.3, §8.8, §4.19.3, D22), suspended and waiting shared-storage access
  (§4.11.4, §4.14.2, D23), synchronous closed child transactions (§18.1, §20.14, D24), no
  parallel sequential fold (§12.2, D26), shared regions of ordinary objects (§4.14.5, D25),
  live-cell policies as extensions (§6.8.5, D28), instrumentation following authority (§3.4.1,
  D29), mailbox capacity and admission outcomes (§15.10 and Companion §3, D30), collection cost
  under parallel execution (§29.1, D31). §34.3 gained F-34.3-189 to F-34.3-228, C-6-017 to
  C-6-019, X-27.6.10-08, R-3.4.1-01 and R-4.22.11-02, and ten rows were withdrawn with the
  redelegation depth.
- 2026-10-20: §18.1 states which exceptions cross an abort boundary (D33); F-34.3-229 and
  F-34.3-230.
- Pending: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the owner's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **What 0.1 leaves out** (the staged-conformance statement, `docs/conformance.md`), each refused
  before effect with its test: Level 0, restricted and broader (no entry point; `--level0` is a
  usage error; `R-21.1-01`); replay (`--replay` and `--record` are usage errors; `R-21.1-02`);
  public `become:` (it refuses; `R-21.1-03`); unrestricted native integration (the primitive table
  alone, `fileRead` under `--assets-dir` and `fileWrite` under `--sources-dir`; `R-21.1-04`);
  describers (kept as data, never run; `R-21.1-05`); persisted non-quiescent images (only `build`
  saves; `R-21.1-06`); parcels (`manytalk pack` refuses; `R-21.1-07`); a debugger (the
  error-report viewer instead; `R-21.1-08`); platforms other than macOS on Apple Silicon, and
  remote access (loopback only). The eleven rows of stages 7 to 9 stay `missing`.
- The tag budget: an image lineage issues at most 2³² − 3 region tags and reissues none in 0.1.
  Every child process that allocates spends one, so parallel callbacks that each allocate exhaust
  a lineage in about an hour and a quarter on 15 workers (thirteen hours on one), while
  compute-only callbacks and futures spend none, the stage-6 soak about 8 400 a seed (eleven and a
  half days of soaking) and a browser session about 130 a minute (decades); a lineage whose tags
  are spent refuses its next region creation with `ResourceExhausted` before any effect; the census
  and the reissue are M8's (D37, question 10; measured on the release candidate, WS-P1.3, the
  soak's figure on the release tree, WS-P1.4).
- The browser's edits live in the running image unless `manytalk serve --sources-dir` writes them
  to the sources (D37, question 9); a method installed by evaluating code in the workspace is never
  written, and a removal deletes no file.
- Cut to a 0.1.x release (D37, question 6): `diag.workers`, `lifecycle.actors` with
  `lifecycle.closeActor`, the inspector's paging of indexed elements (`inspect.elements`), and
  the browser check's `--cancel` leg.
- A new version of a class with subclasses is refused (D37, question 12); a class defined at run
  time holds only shareable data in its class-side bindings beyond its forms' facilities (ADR-021
  C.8; D37, question 16).
- `manytalk build` builds the image with the Rust compiler; the in-image compiler compiles the
  browser's changes and the fixpoint proves the two agree (D37, question 14), and doits compile on
  the Rust path (question 13).
- The archive is unsigned and not notarised (D37, question 15): the README's Gatekeeper note says
  what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an
  authenticated user can spawn tasks and actors until the ledger and the actor table are full;
  an actor spawned from the workspace and never closed stays for the server's lifetime; no TLS.
- The owner's target of M4 parity for closed children (D37, question 3) is not met: G.5's 10 µs
  bodies inside one transaction reach 6.04× on 15 workers against 8× (WS-A11.2, WS-A11.4), 5.68× on
  the release candidate, whose inline loop `#[inline]` made faster (WS-P1.3). By D38 the release
  gate checks that row at at least 5× on the release machine (D39; an Apple M3 Ultra reads it at 4.3
  to 4.9×, the family's serial establishment binding, WS-P1.5, WS-A11.6), and the remaining levers —
  the operation's supply of drivers, the members' wait for their turn, lock-free claims — are M8's.
- An `under:` plan is built in Smalltalk at every establishment, 14 to 263 µs against
  `childCreate`'s 1.7 µs (WS-P1.1); building a literal plan once is M8's.
- A park in a large family costs more as the family grows, 81 to 96 µs at 10 000 members against
  14.5 to 16 µs at 2 000: every access to a lent object walks all its region's grants and the
  object's range grants (WS-P1.2); indexing the range grants by slot is M8's.
