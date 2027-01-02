//! The §34.4 baseline's "garbage collection" category (slice WS-P1.1; ADR-021 E.1, E.4 g; §29.1,
//! D31): the stop-the-world collector's pause against the live heap, the root set and the worker
//! count, and its frequency against the aggregate allocation rate. The numbers are in
//! `benches/RESULTS.md`, "The §34.4 baseline, pass 1"; E.4 (g)'s rule is P1.2's.
//!
//! Sections (`--only` picks them by name):
//!
//! - `heap` (`manytalk run`, 1, 4 and 15 workers): pauses over live heaps of 10 MB to 1 GB
//!   (`--sizes 10,100,1000`, MB) — a synthetic graph of small objects (Arrays of 16 slots, 144 bytes,
//!   in pages of 1 000) built and held by the invoking process —, R collections forced with
//!   `RuntimeDiagnostics collectGarbage` and timed by the doit's clock (the stop, the copy and the
//!   restart a mutator sees), and the runtime's own pause, the live words after the last and the
//!   roots it visited from `RuntimeDiagnostics collections` (A11.1's counters, `{ count.
//!   totalMillis. maxMillis. lastLiveWords. lastRootsVisited }`) where the image has them; ms of
//!   pause per MB live. The other workers are idle meanwhile, their roots lent (ADR-011's stop of
//!   16 allocating workers took 4.9 µs); the largest graph runs first, so that the section's
//!   closing reading does not meet the kernel reclaiming a gigabyte.
//! - `roots` (in-process, the kernel image booted as `tm_support::ExecSession` boots it, the
//!   reference executor, so that nothing runs between two evaluations): the root set grown to a
//!   burst's peak and released, one kind at a time in a fresh session — live children (futures
//!   parked on a gate), endpoints (pending `TransferReceiver`s), leases and their grants (the forks
//!   of a scope under a read-only borrow, parked), actors (idle, then closed) and explicit regions
//!   —: at the base, at the peak and after the release, the roots each of the four shared sources
//!   visits (`SharedTables::trace_roots`, `World::trace`, `Scheduler::trace_roots`,
//!   `Ledger::trace_roots`) and the µs each trace takes, timed apart with a counting visitor, and
//!   the collection's pause (`Heap::stats`); ms of pause per 10⁴ roots, and what the roots that
//!   follow a peak (ADR-011's note: the actor table's high-water mark, the regions map, the grant
//!   table's `by_lease`, the scheduler's slot shards) cost after the release.
//! - `rate` (`manytalk run`, 1 to 15 workers): collections per second against allocating callbacks
//!   (G.5's 10 µs bodies, each allocating 16 Arrays of 16 slots) and allocating futures (the futures
//!   demo's 10 µs bodies, the same allocation): collections counted around the operation, MB/s
//!   allocated by the bodies, collections per second per MB/s (that is, per MB), and the pauses'
//!   share of the operation where `RuntimeDiagnostics collections` is in the image.
//! - `serial` (`manytalk run`): the serial fraction the pauses make of ADR-018 G.5's run — its
//!   program unchanged, 10 µs bodies on 1, 4 and 15 workers and 1 and 100 µs bodies on 15 — from
//!   `RuntimeDiagnostics collections` (gated: slice WS-A11.1).
//! - `burst` (`manytalk run`; slice WS-P1.2, E.4 g): the first collection after G.5's operation
//!   inside one transaction — whose 100 000 members leave as many first chunks in the chunk table
//!   and positions in the parent's label list until the next collection (slice WS-A11.2's notes)
//!   — and outside, on 1 and 15 workers: its pause against the next collection's, the residue the
//!   burst left and its share of the first pause.
//! - `soak` (`manytalk run`; slice WS-P1.2, E.4 g): the pauses' share of the stage-6 soak's
//!   selection — `scripts/stage6-gate.sh`'s soak filters, one `manytalk run --workers 15` per test
//!   class, every selected test once as a `Task` of its own (as `sched_costs`' horizon composes
//!   it), `RuntimeDiagnostics collections` read around each class's tests. Since slice WS-P5.1
//!   (ADR-027 C.5) a class's run that spends the step budget — 200 million steps, which a class's
//!   tests share, where `manytalk test` gives each test its own — is followed by its tests, each in
//!   a run of its own, so that the pass counts every selected test; the table names how many ran
//!   apart. Since slice WS-K12 (ADR-028 O.4 item 3) `run`'s budget counts the doit's own steps,
//!   not every step its worker runs, so the tests' `Task`s spend none of it and a class's run ends
//!   at it only where the doit's own steps do; before it, the worker's count ended such runs.
//!
//! - `ladder` (`manytalk run`; ADR-031 G, I.1, K row 1; slice WS-P8.0): rung 1 of the collector
//!   study's ladder, the owner's simple buffer loop in its runnable form (`var` cells and
//!   `ByteBuffer`, G.1), over G.3's grids (`--grid a`, `b` or `ab`): grid A varies the buffer size
//!   and the iteration count under the heap rule, grid B holds the heap with
//!   `--heap-fixed`, each cell under the reference executor and the parallel executor at 1, 2, 4,
//!   8 and 15 workers. Elapsed times, collections and pauses come from the shipped binary (the
//!   doit's own clock and `RuntimeDiagnostics collections`), the distribution of pauses, the
//!   threshold and the words each collection found and kept from separate runs of the measuring
//!   build `gc-log` (`--manytalk-log PATH`), medians over `--runs`, with `--log-runs` log runs;
//!   each run's readings are printed as `raw:` lines, every collection's as `log:` lines. The
//!   control is the same loop allocating one buffer before it. The section begins
//!   with G.2's disassembly check of the doit's bytecode (the loop inlined, no block, no frame
//!   materialised, every store a stack slot). ADR-031 L: it reads, it compares nothing and proposes
//!   no threshold. `--b32-iterations N` raises grid B's 32-byte cell (see [`ladder_cells`]). The
//!   owner's widening of 2026-11-10 adds `--grid t`, the heap axis's full range past `run`'s step
//!   budget, and `--grid c`, a star of single properties around one base cell (what survives, a
//!   retained live heap, an escape), [`LadderForm`]. Since slice WS-P8.1a (ADR-031 H row 2, I.2,
//!   J.1, E step 3) rung 2, one reference store per iteration into an aged holder
//!   (`LadderForm::Holder`), beside rung 1's same cell in the same round: `--grid a2` (today's
//!   threshold rule; the reference executor, 1 and 15 workers) and `--grid b2` (`--heap-fixed 64M`
//!   and `512M`; the reference executor and 15 workers), its own disassembly check; and the
//!   census (`--manytalk-census PATH`, the measuring build `gc-census`; `--census-only on` skips
//!   the timed and `gc-log` runs): each cell and executor run at its iterations and at none (the
//!   escape into a shared cell at one), the loop's own counts per iteration and per step, the stores by kind and the loads by holder;
//!   with `--timed FILE[,FILE]` (earlier outputs of this section, their `raw:` lines) E step 3's
//!   derived figure, labelled so: the census's rates per second of the mutator's own time times
//!   WS-P8.3's tight-loop cost per operation, form by form and state by state. `--grid` takes the
//!   letters (`ab`) or a list (`a2,b2,c`). Since slice WS-P8.0b (ADR-031 H row 3, I.1, J.3) rung 3,
//!   rung 2's store going into a sliding window of W buffers aged as rung 2's holder
//!   (`LadderForm::Survivors`), at windows holding 1, 8 and 32 MiB of buffers, each cell beside
//!   rung 2's same cell in the same round: `--grid a3` (the heap rule) and `--grid b3`
//!   (`--heap-fixed 64M` and `512M`), both at the reference executor and 15 workers (`--buffers`
//!   and `--limits` narrow them), its own disassembly check, and its tables: rung 3 against rung
//!   2, the pause against what survived collection by collection (the words exactly copied
//!   against the brief's hand count), and how often a buffer is copied. Since slice WS-P8.0c
//!   (ADR-031 H row 4, I.1, I.2, J.3) rung 4, real blocks: rung 1's loop plus a block created each
//!   iteration that captures the doit's binding, in two forms — 4a the block in the doit's own
//!   frame (`LadderForm::BlockInDoit`), 4b a frame entered each iteration that creates it
//!   (`LadderForm::BlockInCallee`) —, each block named in a temporary (their runnable form: the
//!   compiler inlines `[ … ] value`); `--grid a4` (the heap rule) and `--grid b4`
//!   (`--heap-fixed 64M` and `512M`), rung 1, 4a and 4b of a cell side by side in every round, at
//!   the reference executor and 15 workers; its disassembly check; its tables (4a and 4b against
//!   rung 1, with the derived differences of the mutator's own time; the copy against rung 1's),
//!   and with the census (whose kinds since this slice carry the class axis) the stores a barrier
//!   sees into a `Context` apart, old or young, and in E step 3's derived table one pair of
//!   columns more, ADR-030 D.1's routing (a store into a `Context` the L1 holder's path). Since
//!   slice WS-P8.0d (ADR-031 H row 11, I.1, I.2, K row 2, E step 3) rung 11's first part, real
//!   code: no doit, but `manytalk` commands over the image — S the suite (`test --seed 1`), T1 to
//!   T5 its five heaviest test classes alone (`--classes A,B,C,D,E`, each `--filter .CLASS>>`;
//!   `--choose11 on` applies the rule that chose them, the most total `duration_ms` in one
//!   `--coverage` run of S under the reference executor), F the in-image compiler's bootstrap
//!   fixpoint (`verify CORPUS IMG --fixpoint`, `--corpus DIR`) and F1 the same over the package
//!   `Kernel-Objects` —, beside the base `run --eval nil` (start-up and image load) in every round:
//!   `--grid a11` every program at the reference executor and 15 workers under the heap rule,
//!   `--grid b11` S and F at the reference executor held at `--heap-fixed 64M` and `512M`
//!   (`--programs` and `--limits` narrow them). Each run is the command's wall time, bracketed
//!   (`raw11:` lines, the tests' or the fixpoint's counts and every failing test's name in
//!   `fail11:` lines); `--runs`, and `--runs-long` for the cells `--long` names by a prefix of
//!   their key (`F/reference`); the `gc-log` runs (`--log-runs`, `--log-runs-long` for the cells
//!   `--log-long` names) give the collections by cause —
//!   `full`, the test runner's `runner`, `requested` — and every pause (`log11:` lines); the
//!   tables add the mutator's own time, derived (elapsed − base − pauses). The census
//!   (`--manytalk-census`, `--census-only on`) runs every cell and its base once, untimed, `test`
//!   with a generous per-test limit, and reads the command's counts less the base's: the rates,
//!   the stores into a `Context` apart, the top holder classes by stores and the top classes by
//!   words allocated from the census's named lines, and with `--timed FILE,…` (the timed outputs)
//!   the rates per second of the mutator's own time, E step 3's derived figure per program and
//!   the failing tests per build. Since slice WS-P8.0e (ADR-031 H row 10, I.1, I.2, J.3, E step
//!   3) rung 10, churn over a large retained heap: grid C's `retained` heap of 128 MiB, 512 MiB
//!   and 1 GiB (933, 3 729 and 7 457 pages of 1 000 16-slot Arrays), one of whose Arrays the loop
//!   replaces each iteration (`LadderForm::Rung10`), beside rung 1 and the same heap left
//!   unchanged in every round: `--grid a10` (the heap rule; the reference executor and
//!   15 workers) and `--grid b10` (`--heap-fixed` at about 1.8 and 3.6 times each live set; the
//!   reference executor), `--mibs` and `--limits` narrowing them. Every sample runs forked, the
//!   whole sample in a `Task` whose steps `run`'s budget does not count (the doit's own steps
//!   exceed it at 512 MiB and 1 GiB), its clock and collections read around the loop inside it;
//!   one overlap pair runs in the doit's own frame at 128 MiB. Its disassembly check reads the
//!   block's bytecode; its tables read rung 10 against both controls, the pause against what
//!   survives over the loop's collections alone, and the copy against the controls'; the census
//!   adds the named lines per sample and, with `--timed`, the stores a barrier sees per second and
//!   what a whole-heap marker would face, as counts. Since slice WS-P9.1 (ADR-032 G.1, question 5)
//!   grids G10 and G11 read the collector's build on the counted samples, rung 10's churn
//!   (`--grid g10`, `--samples churn,unchanged`, `--mibs`) and rung 11's eight programs (`--grid
//!   g11`, `--programs`, `--classes`), under G.1's conditions (`--conds`: the build's default, the
//!   count-up's choice; the parallel executor at 15 workers with the count-up and at 1, 4, 8 and
//!   15 copy threads; the reference executor at 15 and at one; WS-P8.5's held heaps under
//!   `--heap-fixed`) beside its base's binary in every round (`--control`, `--control-log`,
//!   `--control-image`, `--control-corpus`), each binary over its own image and corpus; a counting
//!   build's rung 10 adds `RuntimeDiagnostics copyThreads`' record after its readings. Every run
//!   and collection is printed (`rawg10:`, `ctg10:`, `logg10:`, `rawg11:`, `logrung11:`,
//!   `logg11:`); the slice's tools make the tables. Since slice WS-P9.2 (ADR-032 G.1's second
//!   bullet, B.3, B.4, D.6; ADR-033 E.5) the grids run on any machine: the parallel executor's
//!   workers are `--g1-workers N` (by default `manytalk`'s own, the processors less one: 15, 127
//!   and 63 on the release, Linux and Windows machines), the copy threads' grid `--gc-grid a,b,…`
//!   (by default the release machine's 1, 4, 8 and 15; `cap` the count-up's cap, the cores less
//!   one), and the default conditions follow both; `--conds` names any condition by its key —
//!   `default`, `ref-<n>`, `par`, `par-<n>`, `held`, `held-<n>`, `parw<w>` and `parw<w>-<n>` at w
//!   workers, `base-ref`, `base-par`, `base-held`, a count `<n>` or `cap` —; and `--mibs` takes any
//!   retained size, E.5's ladder of the largest live heap copied under 50 ms. Since slice WS-P10.1
//!   (ADR-034 E.1, E.2's `counted` and `tight` rows) a key takes `+always` or `+never` (`+budget`
//!   until slice WS-RC2d retired the setting: B.3, D116), run under `--gc-compact`; `@F`, run under
//!   `--heap-limit` at F times the sample's peak live words (`--peaks S=W,…,R10-128=W,…`, rounded
//!   up to a KiB; such a run may end out of memory or refused, which its lines record, a rung 11
//!   run stopped at `--tight-timeout S`, 900 by default); `base-KEY` any key of the build on the
//!   base (`base-ref-1`); and `refheld`/`refheld-<n>` the reference executor held at WS-P8.5's heap.
//!   `--footprint on` runs every command under `/usr/bin/time -l` (macOS) and prints its peak
//!   memory footprint and maximum resident set (`footprint_b`, `rss_b`; E.1's memory); `--timed
//!   off` reads the cells from their `gc-log` runs alone (no warm-up, no timed round). Since slice
//!   WS-P10.2 (ADR-034 E.3) `--footprint on` reads Linux's maximum resident set too (GNU time's
//!   `/usr/bin/time -v`, for both numbers), and `--footprint-wrapper "PROGRAM ARGS…"` (its words
//!   separated by `|` where a path holds a space) runs every such command under a wrapper of the
//!   caller's whose standard error reports the peak in `/usr/bin/time -l`'s two lines — on Windows
//!   the process's peak private commit as its footprint and its peak working set as its resident
//!   set, read with `GetProcessMemoryInfo` after it exits; the `m6` and `switch` rows read it as
//!   well. Since slice WS-Z5r (ADR-033 stage C, D133) the base takes `+always` (the
//!   re-form's upper bound, `base-ref+always`), and G10's sample reads the collection it requests
//!   after its loop from `RuntimeDiagnostics collections` (`req_collections`, `req_pause_us` on its
//!   `rawg10:` lines: D.1's pause number from the timed binary, as WS-Z3r's). Since slice WS-P12.2
//!   (ADR-033 stage C, H.3) a key of the build takes `:on` or `:off` last (`par:off`,
//!   `par-16+never:on`), run under `--gc-frozen-code` whatever the build's default (the base, 0.5.0,
//!   has no such option).
//! - `prelude` (slice WS-P9.1; ADR-032 G.2, D.4, D96, D97, question 5): over `--starts N` starts,
//!   the session's count-up as `RuntimeDiagnostics copyThreads` reports it (its time, knee, V₀,
//!   why it ended, its steps and a collection's threads), `run --eval nil` with the count-up and
//!   with `--gc-threads 15`, the base's (`--control`), and the bench's own count-up in a child of
//!   the bench (`--prelude-child`: `mt_heap::count_up` placed as the session places it, the sweep's
//!   medians beside; not the session's start). A measuring build `count-up-knobs` of `manytalk`
//!   and of this bench reads grids G10 and G11's counting conditions and this row at each variant
//!   of its knobs: `--salts a,b,…` the salt's shares (slice WS-R1P.7, D105), `--knees a,b,…` the
//!   knee copy's multiples (slice WS-R1P.8), or `--knobs a,b,…` variants listed one by one (`4x`,
//!   `1x+s8`, `1x+nil`: the pages' reference stride and the scratch's own `nil` too), beside them the peak memory of a start
//!   (`/usr/bin/time`) and, for each pair of multiples, the knee taken from the marginal rate
//!   (remedy (b)).
//! - `rule` (ADR-032 G.2, E.2 to E.5): the threshold and the share interval by interval over a
//!   live set grown to 512 MiB, held and dropped, under `gc-log` at both executors, the resident
//!   set sampled; and rung 1's large-buffer cells, where the floor does not bind, beside the base.
//! - `shapes` (ADR-032 G.2, A.4, A.5): a long chain and its control, weak objects and ephemerons,
//!   IDs and their control, a thousand open attempts and the same objects committed, one attempt's
//!   large graph inside it and committed, each at the count-up's choice and the grid's copy
//!   threads, 1, 4, 8 and 15 by default (`--shapes` narrows them; `--gc-grid`).
//! - `idle` (ADR-032 G.2, B.4): idle `serve`s side by side on `--port 0` for `--idle-s` seconds,
//!   the build counting up, at `--gc-threads 1` and (since slice WS-P9.2) at the grid's largest
//!   count with its copy threads made with the heap, and the base: processor time and threads
//!   (`ps` on macOS, `/proc` on Linux, PowerShell's `Get-Process` on Windows).
//! - `oversubscribed` (ADR-032 G.2, B.3, B.4): the `heap` doit's five collections over 256 MB at
//!   the grid's largest count (15 by default), 8 and the count-up's copy threads, with and without
//!   as many busy threads of the bench.
//! - `compact` (ADR-034 E.2's `compact` row, A.1 to A.4; slice WS-P10.1): the sliding compaction's
//!   pause per live MiB over graphs of `--compact-mibs` (10, 100, 1 024 MiB) at live fractions
//!   `--fractions` of the graph's words (0.5, 0.9, 0.99, 0.999), the garbage at the top or scattered
//!   (`--placements`), at the grid's copy threads, under `--gc-compact always` and the measuring
//!   build `gc-log` (`--manytalk-log`), whose records give the phases, the dense prefix, the words
//!   moved and the longest chain of waits; `--compact-reps` (`--compact-reps-large` from 512 MiB)
//!   measured compactions a process; with `--region-logs NAME=PATH,…` the measuring builds
//!   `gc-log,compact-regions` at other region sizes (`--region-mibs`, `--region-threads`). Since
//!   slice WS-P10.2 (ADR-034 E.3): `--compact-threads a,b,…` names the thread settings — a count,
//!   `cap` or `up` (the count-up's choice), each optionally `:compact`, `:spread` or `:none`
//!   (`--gc-placement`) — in place of the grid's counts; `--compact-copy on` sets the copy beside
//!   each cell, the same doit, binary, threads and placement under `--gc-compact never`
//!   (`rawcopy:` lines, the table's copy columns and the compaction's pause per live MiB over the
//!   copy's: whether the slide meets the copy's bandwidth, ADR-032 D.2).
//! - `switch` (ADR-034 E.2's `switch` row, B.2, B.4, C.5; slice WS-P10.1): `auto`'s switch and return
//!   over the `rule` row's sample under `--switch-limits` (768M; `--switch-grow`, `--switch-drop`
//!   size the sample), and the first copy after a requested compaction over rung 10's retained heaps
//!   of `--switch-mibs`, every record from `gc-log`.
//! - `m6` (WS-RC2's m6, the administrator's decision D118; ADR-034 B.2, E.3; slice WS-P10.2): the
//!   `shapes` row's thousand attempts open at a collection against the same objects committed,
//!   under `--heap-limit` at `--m6-limits` (64M, 256M, 1G), the parallel executor at `--m6-workers`
//!   (15, 127) with as many copy threads, under `--m6-settings` (`auto`; `never`, `always`),
//!   `--m6-runs` `gc-log` runs (3) a cell: the switches, the compactions against the control's,
//!   the pauses, the outcome and, under `--footprint on`, the peak memory against the ceiling.
//!
//! Run: `cargo build --release -p manytalk && cargo bench -p mt-conformance --bench gc_costs --
//! --runs 5` (`--quick` is the smoke run; `--only heap,roots,rate,serial,burst,soak,ladder`; `--sizes 10,100,1000`;
//! `--workers 1,2,4,8,15` for `rate`; `--manytalk PATH`, `--image PATH`). The scaling rows of
//! `rate` are medians of 3 whatever `--runs` says (ADR-018 G.5's method).
//!
//! The JIT's arm (since 0.8; ADR-036 F; slice WS-J5a's review): the doits run through `manytalk
//! run` under the parallel executor run with the JIT, the default there, unless `MANYTALK_JIT`
//! says otherwise, and those under the reference executor interpreted; the header names the
//! setting (`support::jit_setting`). The §34.4 baseline reads both arms, `MANYTALK_JIT=on` and
//! `MANYTALK_JIT=off`; the sections before 0.8 ran interpreted.

mod support;
#[path = "../tests/tm_support/mod.rs"]
mod tm_support;

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

use mt_core::Oop;
use mt_heap::Visit;
use support::image::{
    Cli, Doit, FRESH_TRACE, SOAK_CLASS_LIMIT, SoakRun, executor, flags, integers, rounds,
    selection_statements, soak_filters, soak_pass, worker_counts,
};
use support::{Args, Bracket, Bracketer, Section, f1, f2, f3, median, print_brackets};
use tm_support::{ExecSession, Executors};

/// The slots of one small object of the synthetic graphs and of the allocating bodies: an Array of
/// 16 slots. Smaller ones would put 1 GB of them — 13 million of 8 slots — beyond `manytalk run`'s
/// step budget, the doit's own 200 million steps (about 16 steps per object built, all of them the
/// doit's: ADR-028 O.4 item 3's count changes nothing here).
const LEAF_SLOTS: u64 = 16;

/// Bytes of one small object of the synthetic graphs: an Array of [`LEAF_SLOTS`] slots and two
/// header words (`mt_heap::HEADER_WORDS`), 144 bytes.
const OBJECT_BYTES: u64 = (mt_heap::HEADER_WORDS as u64 + LEAF_SLOTS) * 8;

/// The temporaries and expressions that read `RuntimeDiagnostics collections` into `c0` / `c1`
/// around a measurement, and the Array elements they answer — `{ collections. pause µs.
/// lastLiveWords. lastRootsVisited }` — or −1 for each where the image lacks the counters (no
/// temporaries then: a plain temporary never assigned is a compile error, ADR-012 §2).
fn counters(has: bool) -> (&'static str, &'static str, &'static str, &'static str) {
    if has {
        (
            "c0 c1",
            "c0 := RuntimeDiagnostics collections.",
            "c1 := RuntimeDiagnostics collections.",
            "(c1 at: 1) - (c0 at: 1). (((c1 at: 2) - (c0 at: 2)) * 1000) rounded. c1 at: 4. c1 at: 5",
        )
    } else {
        ("", "", "", "-1. -1. -1. -1")
    }
}

// ------------------------------------------------------------------------------------------
// heap: pauses over live heaps
// ------------------------------------------------------------------------------------------

/// A doit that builds `pages` pages of 1 000 small objects held by the invoking process, forces
/// one collection to settle them, then `r` collections timed; answers `{ wall ms. objects.
/// collections. pause µs. lastLiveWords. lastRootsVisited }`. The page's loop is unrolled eight
/// times and allocates with `basicNew:` (a primitive send, no method of its own), so that 1 GB of
/// objects — 7.3 million of [`LEAF_SLOTS`] slots, about 16 steps each — stays within `manytalk
/// run`'s step budget (200 million of the doit's own steps).
fn heap_doit(pages: u64, r: u64, has: bool) -> String {
    let (temps, before, after, answer) = counters(has);
    let leaves: String = (1..=8)
        .map(|k| format!("page at: b + {k} put: (Array basicNew: {LEAF_SLOTS})."))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "| pages t0 wall {temps} | pages := Array new: {pages}. \
         1 to: {pages} do: [ :p | | page | page := Array new: 1000. \
             0 to: 124 do: [ :j | | b | b := j * 8. {leaves} ]. pages at: p put: page ]. \
         RuntimeDiagnostics collectGarbage. {before} \
         t0 := SystemClock monotonicMillis. \
         1 to: {r} do: [ :k | RuntimeDiagnostics collectGarbage ]. \
         wall := SystemClock monotonicMillis - t0. {after} \
         ((pages at: {pages}) at: 1000) size = {LEAF_SLOTS} ifFalse: [ Error signal: 'heap check' ]. \
         {{ wall. {pages} * 1000. {answer} }}"
    )
}

fn heap(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1): pauses over live heaps of small objects held by the invoker, through `manytalk run`",
    );
    let mut sizes: Vec<u64> = args
        .option("sizes")
        .map(|list| list.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| vec![10, 100, 1_000]);
    // The largest graph first: the exit of a process that held a gigabyte keeps the kernel busy
    // for a moment, which the section's closing reading would otherwise take for interference.
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let mut lines: Vec<(u64, String)> = Vec::new();
    for &mb in &sizes {
        let objects = mb * (1 << 20) / OBJECT_BYTES;
        let pages = args.scaled(objects.div_ceil(1_000)).max(1);
        let r = match mb {
            0..=30 => 20,
            31..=300 => 10,
            _ => 5,
        };
        let doits: Vec<_> = [1u32, 4, 15]
            .iter()
            .map(|&w| (flags(Some(w), &[]), heap_doit(pages, r, has)))
            .collect();
        let t = rounds(cli, args.runs, &doits);
        for (w, v) in [1u32, 4, 15].iter().zip(&t) {
            let wall = v[0] / r as f64;
            let (count, pause, live, roots) = (v[2], v[3] / 1e3 / r as f64, v[4], v[5]);
            let live_mb = if live >= 0.0 {
                live * 8.0 / f64::from(1 << 20)
            } else {
                f64::NAN
            };
            let per_mb = if pause >= 0.0 && live_mb > 0.0 {
                pause / live_mb
            } else {
                wall / (v[1] * OBJECT_BYTES as f64 / f64::from(1 << 20))
            };
            lines.push((
                mb,
                format!(
                    "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                    f1(v[1] * OBJECT_BYTES as f64 / f64::from(1 << 20)),
                    v[1],
                    executor(Some(*w)),
                    if count >= 0.0 {
                        count.to_string()
                    } else {
                        r.to_string()
                    },
                    f2(wall),
                    if pause >= 0.0 { f2(pause) } else { "-".into() },
                    f1(live_mb),
                    f2(per_mb),
                    if roots >= 0.0 {
                        roots.to_string()
                    } else {
                        "-".into()
                    }
                ),
            ));
        }
    }
    println!(
        "| graph, MB | objects | workers | collections | wall per collection, ms | runtime's pause per collection, ms | live after, MB | ms of pause per MB live | roots visited |"
    );
    println!("|---:|---:|---|---:|---:|---:|---:|---:|---:|");
    lines.sort_by_key(|(mb, _)| *mb);
    for (_, line) in &lines {
        println!("{line}");
    }
    println!(
        "\nMedians of {}, the worker counts alternating run by run; R = 20, 10 and 5 collections forced per run for graphs up to 30 MB, 300 MB and beyond. The wall time is the doit's clock around each `collectGarbage` (the stop, the copy and the restart); the runtime's pause the copy alone, {}.",
        args.runs,
        if has {
            "from `RuntimeDiagnostics collections` (`totalMillis`), the live words after the last collection and its roots too; ms of pause per MB live is the runtime's pause over the live heap it copied"
        } else {
            "not in this image (`RuntimeDiagnostics collections` is slice WS-A11.1's): ms of pause per MB live is the wall time over the graph alone"
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// roots: the root set at a burst's peak and after it, in-process
// ------------------------------------------------------------------------------------------

/// The four shared root sources an interpreter traces once per collection.
const SOURCES: [&str; 4] = [
    "authority tables",
    "world",
    "scheduler",
    "ledger (children, endpoints, scopes, leases, actors)",
];

/// One state of the root set: per source the oops visited and the µs of a trace, the
/// collection's pause and the live words after it.
#[derive(Clone, Copy, Debug)]
struct RootState {
    roots: [u64; 4],
    trace_us: [f64; 4],
    pause_ms: f64,
    live_words: f64,
}

/// Measures the session's root set as it is: each source traced `runs` times with a counting
/// visitor (the median), then `collections` collections forced from Smalltalk (the mean pause and
/// the live words after the last, from `Heap::stats`).
fn root_state(session: &mut ExecSession, runs: usize, collections: u32) -> RootState {
    let mut roots = [0u64; 4];
    let mut trace_us = [0f64; 4];
    for (k, (count, us)) in roots.iter_mut().zip(trace_us.iter_mut()).enumerate() {
        let mut samples = Vec::new();
        for _ in 0..runs.max(3) {
            let mut n = 0u64;
            let mut visit = |o: &mut Oop| {
                n += 1;
                black_box(o);
            };
            let interp = &session.interp;
            let started = Instant::now();
            // As a copy visits them (ADR-034 A.5: `World` rebuilds its keyed table there).
            match k {
                0 => interp.authority.trace_roots(Visit::Copy, &mut visit),
                1 => interp.world.trace(Visit::Copy, &mut visit),
                2 => interp.sched.trace_roots(Visit::Copy, &mut visit),
                _ => interp.ledger.trace_roots(&mut visit),
            }
            samples.push(started.elapsed().as_secs_f64() * 1e6);
            *count = n;
        }
        *us = median(&mut samples);
    }
    let before = session.heap.stats();
    let _ = session.eval(&format!(
        "1 to: {collections} do: [ :k | RuntimeDiagnostics collectGarbage ]. 0"
    ));
    let after = session.heap.stats();
    let n = (after.collections - before.collections).max(1);
    RootState {
        roots,
        trace_us,
        pause_ms: (after.total_pause - before.total_pause).as_secs_f64() * 1e3 / n as f64,
        live_words: (after.words_copied - before.words_copied) as f64 / n as f64,
    }
}

/// A kind of root grown to a burst's peak: its name, the records at the peak, and the doit that
/// grows it, which answers a `SharedStorage` the release's doit receives as `self` — cell 1 the
/// release flag, the rest whatever the release needs.
struct Burst {
    name: &'static str,
    records: u64,
    grow: String,
    release: String,
}

/// The holder's pattern: a future that establishes the records, sets cell 2 of the box, keeps
/// them until cell 1 is set, then lets them go (`cleanup`) and ends; the doit waits for cell 2.
fn held(temps: &str, establish: &str, cleanup: &str) -> String {
    format!(
        "| box holder | box := SharedStorage size: 3 initial: false. \
         holder := [ | {temps} | {establish} box at: 2 put: true. \
             [ box at: 1 ] whileFalse: [ Processor yield ]. {cleanup} 0 ] future. \
         box at: 3 put: holder. \
         [ box at: 2 ] whileFalse: [ Processor yield ]. box"
    )
}

/// The release of [`held`]: the flag set, the holder awaited.
const HELD_RELEASE: &str = "self at: 1 put: true. (self at: 3) value. 0";

fn bursts(n: u64, actors: u64) -> Vec<Burst> {
    vec![
        Burst {
            name: "live children: futures parked on a gate",
            records: n,
            grow: format!(
                "| box gate | box := SharedStorage size: {} initial: false. \
                 gate := [ [ box at: 1 ] whileFalse: [ Processor yield ]. 0 ] future. \
                 2 to: {} do: [ :i | box at: i put: [ gate value ] future ]. box",
                n + 1,
                n + 1
            ),
            release: format!(
                "self at: 1 put: true. 2 to: {} do: [ :i | (self at: i) value ]. 0",
                n + 1
            ),
        },
        Burst {
            name: "endpoints: pending `TransferReceiver`s of a holder",
            records: n,
            grow: held(
                "receivers",
                &format!("receivers := (1 to: {n}) collect: [ :i | TransferReceiver new ]."),
                "",
            ),
            release: HELD_RELEASE.into(),
        },
        Burst {
            name: "leases and grants: a holder's scope, its forks under a read-only borrow parked on a gate",
            records: n,
            grow: held(
                "region plan gate",
                &format!(
                    "region := OwnedRegion create. \
                     plan := BorrowRequest readOnly: region control wholeRegionFootprint. \
                     gate := [ [ box at: 1 ] whileFalse: [ Processor yield ]. 0 ] future. \
                     TaskScope run: [ :scope | 1 to: {n} do: [ :i | scope fork: [ gate value ] under: plan ]. \
                         box at: 2 put: true. scope join ]."
                ),
                "",
            ),
            release: HELD_RELEASE.into(),
        },
        Burst {
            name: "actors: idle actors of a holder, then closed",
            records: actors,
            grow: held(
                "controls",
                &format!(
                    "controls := (1 to: {actors}) collect: [ :i | Actor spawn: ActorTestRecorder ]."
                ),
                "controls do: [ :c | c close ].",
            ),
            release: HELD_RELEASE.into(),
        },
        Burst {
            name: "regions: explicit `OwnedRegion`s of a holder",
            records: n,
            grow: held(
                "regions",
                &format!("regions := (1 to: {n}) collect: [ :i | OwnedRegion create ]."),
                "",
            ),
            release: HELD_RELEASE.into(),
        },
    ]
}

/// Forgotten processes retire their regions in batches (ADR-018 G.3): 300 short futures settled,
/// so that a batch runs after a release.
const FLUSH: &str = "((1 to: 300) collect: [ :i | [ i ] future ]) do: [ :f | f value ]. 0";

fn roots(args: &Args) {
    let s = Section::start(
        "garbage collection (§29.1): the root set at a burst's peak and after its release, in-process on the booted kernel image (reference executor)",
    );
    let n = args.scaled(10_000);
    let actors = args.scaled(4_000).min(4_000);
    let collections = if args.quick { 2 } else { 5 };
    for burst in bursts(n, actors) {
        let mut session = ExecSession::booted(Executors::Reference(1));
        let base = root_state(&mut session, args.runs, collections);
        let handle = session.eval(&burst.grow);
        session.interp.pinned().push(handle);
        let pin = session.interp.pinned_roots().len() - 1;
        let peak = root_state(&mut session, args.runs, collections);
        let _ = session.eval_on(pin, &burst.release);
        let _ = session.eval(FLUSH);
        let after = root_state(&mut session, args.runs, collections);
        println!(
            "\n**{}** ({} records at the peak)\n",
            burst.name, burst.records
        );
        println!(
            "| state | roots: {} | µs per trace: {} | pause, ms | live after, MB |",
            SOURCES.join(" / "),
            SOURCES.join(" / ")
        );
        println!("|---|---|---|---:|---:|");
        for (state, r) in [
            ("base", &base),
            ("peak", &peak),
            ("after the release", &after),
        ] {
            println!(
                "| {state} | {} | {} | {} | {} |",
                r.roots.map(|x| x.to_string()).join(" / "),
                r.trace_us.map(f1).join(" / "),
                f2(r.pause_ms),
                f1(r.live_words * 8.0 / f64::from(1 << 20))
            );
        }
        let added = peak
            .roots
            .iter()
            .sum::<u64>()
            .saturating_sub(base.roots.iter().sum());
        let per_10k = if added > 0 {
            (peak.pause_ms - base.pause_ms) / added as f64 * 1e4
        } else {
            f64::NAN
        };
        let follow: f64 = after
            .trace_us
            .iter()
            .zip(&base.trace_us)
            .map(|(a, b)| a - b)
            .sum();
        println!(
            "\n{added} roots added at the peak; ms of pause per 10⁴ roots {}; after the release the traces take {} µs more than at the base (the roots that follow the peak) and the pause {} ms.",
            f2(per_10k),
            f1(follow),
            f2(after.pause_ms - base.pause_ms)
        );
        drop(session);
    }
    println!(
        "\nEach kind in a fresh session; traces are medians of {} with a counting visitor, outside a collection (nothing runs between two evaluations under the reference executor); pauses are the means of {collections} collections forced from Smalltalk, `Heap::stats`' `total_pause` (the copy, the world already stopped).",
        args.runs.max(3)
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// rate: collections against the allocation rate
// ------------------------------------------------------------------------------------------

/// A doit declaring `temps` that counts collections around an operation: forced collections
/// bracket it (`collectGarbage` answers the count so far), and A11.1's counters add the pauses
/// where the image has them. Answers `{ elapsed. collections. pause µs }`.
fn counted(temps: &str, setup: &str, op: &str, has: bool) -> String {
    let (counter_temps, before, after, pause) = if has {
        (
            "c0 c1",
            "c0 := RuntimeDiagnostics collections.",
            "c1 := RuntimeDiagnostics collections.",
            "(((c1 at: 2) - (c0 at: 2)) * 1000) rounded",
        )
    } else {
        ("", "", "", "-1")
    };
    format!(
        "| t1 elapsed n0 n1 {temps} {counter_temps} | {setup} \
         n0 := RuntimeDiagnostics collectGarbage. {before} t1 := SystemClock monotonicMillis. \
         {op} \
         elapsed := SystemClock monotonicMillis - t1. {after} n1 := RuntimeDiagnostics collectGarbage. \
         {{ elapsed. n1 - n0 - 1. {pause} }}"
    )
}

/// Small objects each body allocates in `rate`, and their bytes per body.
const ALLOCATIONS: u64 = 16;

fn rate(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1): collections against the aggregate allocation rate, allocating callbacks and futures, through `manytalk run`",
    );
    let runs = if args.quick { 1 } else { 3 };
    let k = args.scaled(100_000);
    let b = args.scaled(10_000).min(k);
    let allocate = format!("1 to: {ALLOCATIONS} do: [ :x | Array basicNew: {LEAF_SLOTS} ].");
    let callbacks = counted(
        "k l results",
        &format!("k := {k}. l := 50."),
        &format!(
            "results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. {allocate} acc ]. \
             results size = k ifFalse: [ Error signal: 'lost results' ]."
        ),
        has,
    );
    let futures = counted(
        "k b l var fsum",
        &format!("k := {k}. b := {b}. l := 50. fsum := 0."),
        &format!(
            "1 to: k by: b do: [ :start | | batch | \
                 batch := (1 to: b) collect: [ :j | [ | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. {allocate} acc ] future ]. \
                 batch do: [ :f | fsum := fsum + f value ] ]. \
             fsum = 0 ifTrue: [ Error signal: 'no futures' ]."
        ),
        has,
    );
    let mb = (k * ALLOCATIONS * OBJECT_BYTES) as f64 / f64::from(1 << 20);
    println!(
        "| bodies (10 µs, {ALLOCATIONS} Arrays of {LEAF_SLOTS} slots each) | workers | elapsed, ms | collections | collections per second | allocated, MB/s | collections per second per MB/s | pauses' share of the operation |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|");
    for w in worker_counts(args, &[1, 2, 4, 8, 15]) {
        let doits = vec![
            (flags(Some(w), &[]), callbacks.clone()),
            (flags(Some(w), &[]), futures.clone()),
        ];
        let t = rounds(cli, runs, &doits);
        for (name, v) in [
            ("allocating callbacks (`parallelCollect:`)", &t[0]),
            ("allocating futures (batches of 10 000)", &t[1]),
        ] {
            let seconds = v[0] / 1e3;
            let per_second = v[1] / seconds;
            let rate = mb / seconds;
            let share = if v[2] >= 0.0 {
                format!("{} %", f1(v[2] / 1e3 / v[0] * 100.0))
            } else {
                "-".into()
            };
            println!(
                "| {name} | {} | {} | {} | {} | {} | {} | {share} |",
                executor(Some(w)),
                f1(v[0]),
                v[1],
                f2(per_second),
                f1(rate),
                f3(per_second / rate),
            );
        }
    }
    println!(
        "\nMedians of {runs}, the two operations alternating run by run; K = {k} bodies of L = 50 iterations, each allocating {ALLOCATIONS} Arrays of {LEAF_SLOTS} slots ({} bytes; {} MB per operation, what the bodies allocate, not the runtime's own records); collections counted by a forced collection on either side (`collectGarbage` answers the count so far){}.",
        ALLOCATIONS * OBJECT_BYTES,
        f1(mb),
        if has {
            ", the pauses' share from `RuntimeDiagnostics collections`"
        } else {
            "; the pauses' share needs `RuntimeDiagnostics collections` (slice WS-A11.1)"
        }
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// serial: the pauses' share of G.5's run
// ------------------------------------------------------------------------------------------

fn serial(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1): the serial fraction the pauses make of ADR-018 G.5's run, through `manytalk run`",
    );
    if !has {
        println!(
            "_`RuntimeDiagnostics collections` is not in this image (slice WS-A11.1 builds it): nothing measured._"
        );
        s.end();
        return;
    }
    let runs = if args.quick { 1 } else { 3 };
    let g5 = |l: u64, k: u64| {
        format!(
            "| k l t0 inline t1 results elapsed var total c0 c1 | k := {k}. l := {l}. \
             t0 := SystemClock monotonicMillis. total := 0. \
             1 to: k do: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. total := total + acc ]. \
             inline := SystemClock monotonicMillis - t0. \
             c0 := RuntimeDiagnostics collections. t1 := SystemClock monotonicMillis. \
             results := (1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: l do: [ :i | acc := acc + (i * 2) ]. acc ]. \
             elapsed := SystemClock monotonicMillis - t1. c1 := RuntimeDiagnostics collections. \
             total = (results inject: 0 into: [ :a :b | a + b ]) ifFalse: [ Error signal: 'G.5 check' ]. \
             {{ inline. elapsed. (c1 at: 1) - (c0 at: 1). (((c1 at: 2) - (c0 at: 2)) * 1000) rounded. c1 at: 4 }}"
        )
    };
    let rows: [(&str, u64, u64, u32); 5] = [
        ("10 µs", 50, 100_000, 1),
        ("10 µs", 50, 100_000, 4),
        ("10 µs", 50, 100_000, 15),
        ("1 µs", 5, 200_000, 15),
        ("100 µs", 500, 10_000, 15),
    ];
    let doits: Vec<_> = rows
        .iter()
        .map(|&(_, l, k, w)| (flags(Some(w), &[]), g5(l, args.scaled(k))))
        .collect();
    let t = rounds(cli, runs, &doits);
    println!(
        "| body | workers | inline, ms | elapsed, ms | speed-up | collections | pauses, ms | serial fraction of the operation | live after the last, MB |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|");
    for (&(name, _, _, w), v) in rows.iter().zip(&t) {
        println!(
            "| {name} | {} | {} | {} | {}× | {} | {} | {} % | {} |",
            executor(Some(w)),
            f1(v[0]),
            f1(v[1]),
            f2(v[0] / v[1]),
            v[2],
            f2(v[3] / 1e3),
            f2(v[3] / 1e3 / v[1] * 100.0),
            f1(v[4] * 8.0 / f64::from(1 << 20))
        );
    }
    println!(
        "\nMedians of {runs}, the rows alternating run by run; G.5's program verbatim (`parallelCollect:`, compute-only callbacks), its operation bracketed by `RuntimeDiagnostics collections`: the collections during it, their pauses (`totalMillis`), and the pauses over the elapsed time."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// burst: the first collection after a burst of G.5's members (E.4 g; slice WS-P1.2)
// ------------------------------------------------------------------------------------------

fn burst(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1; E.4 g): the first collection after a burst of G.5's callbacks, inside one transaction (a member's first chunk each) and outside, through `manytalk run`",
    );
    if !has {
        println!(
            "_`RuntimeDiagnostics collections` is not in this image (slice WS-A11.1 builds it): nothing measured._"
        );
        s.end();
        return;
    }
    let runs = if args.quick { 1 } else { 3 };
    // G.5's operation, then two forced collections, each bracketed by the counters: the first
    // collects what the burst left — a closed-child family's 100 000 members leave as many first
    // chunks in the chunk table and positions in the parent's label list until the next
    // collection (slice WS-A11.2's notes) —, the second nothing new.
    let doit = |inside: bool, k: u64| {
        let op = "(1 to: k) parallelCollect: [ :j | | var acc | acc := 0. 1 to: 50 do: [ :i | acc := acc + (i * 2) ]. acc ]";
        let op = if inside {
            format!("Transaction atomic: [ {op} ]")
        } else {
            op.to_string()
        };
        // Two collections first, so that both semispaces have been touched before the operation:
        // the first collections of a process copy into pages it never used, which costs them the
        // pages' first touch whatever the heap holds (the smoke run's 0.45 ms, inside a
        // transaction and outside alike).
        format!(
            "| k t1 results elapsed c0 c1 c2 c3 | k := {k}. \
             RuntimeDiagnostics collectGarbage. RuntimeDiagnostics collectGarbage. \
             c0 := RuntimeDiagnostics collections. t1 := SystemClock monotonicMillis. \
             results := {op}. elapsed := SystemClock monotonicMillis - t1. \
             c1 := RuntimeDiagnostics collections. RuntimeDiagnostics collectGarbage. \
             c2 := RuntimeDiagnostics collections. RuntimeDiagnostics collectGarbage. \
             c3 := RuntimeDiagnostics collections. \
             results size = k ifFalse: [ Error signal: 'burst check' ]. \
             {{ elapsed. (c1 at: 1) - (c0 at: 1). \
                (((c2 at: 2) - (c1 at: 2)) * 1000) rounded. (((c3 at: 2) - (c2 at: 2)) * 1000) rounded. \
                c2 at: 4. c2 at: 5. c3 at: 4. c3 at: 5 }}"
        )
    };
    let k = args.scaled(100_000);
    let rows: [(&str, bool, u32); 4] = [
        ("inside one transaction (window 16)", true, 15),
        ("outside a transaction (M4)", false, 15),
        ("inside one transaction (window 16)", true, 1),
        ("outside a transaction (M4)", false, 1),
    ];
    let doits: Vec<_> = rows
        .iter()
        .map(|&(_, inside, w)| (flags(Some(w), &[]), doit(inside, k)))
        .collect();
    let t = rounds(cli, runs, &doits);
    println!(
        "| G.5's operation, K = {k} | workers | operation, ms | collections during it | first collection after it, ms | the next, ms | the burst's residue, ms | its share of the first pause | roots visited, first / next | live after, MB |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (&(name, _, w), v) in rows.iter().zip(&t) {
        let (first, next) = (v[2] / 1e3, v[3] / 1e3);
        println!(
            "| {name} | {w} | {} | {} | {} | {} | {} | {} % | {} / {} | {} |",
            f1(v[0]),
            v[1],
            f2(first),
            f2(next),
            f2(first - next),
            f1((first - next) / first * 100.0),
            v[5],
            v[7],
            f1(v[4] * 8.0 / f64::from(1 << 20))
        );
    }
    println!(
        "\nMedians of {runs}, the rows alternating run by run; pauses from `RuntimeDiagnostics collections` (`totalMillis`), the residue the first forced collection's pause less the second's — what the burst left that the next collection walks (the chunk table's entries and the label list of a family's members, the scheduler's and the ledger's records) beside the live heap both copy."
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// soak: the pauses' share of the stage-6 soak's selection (E.4 g; slice WS-P1.2)
// ------------------------------------------------------------------------------------------

/// One `manytalk run` per test class of the selection (`index` among them): every selected test
/// once, each as a `Task` of its own whose outcome is awaited as data (as `manytalk test` runs a
/// test in a process of its own), the collections' counters read around them; answers `{ tests.
/// not succeeded. ms. collections. pause µs }`.
fn soak_class_doit(filters: &[String], index: usize) -> String {
    soak_doit(filters, index, "(pair at: 2)")
}

/// The class doit's composition over one of its tests in a run of its own (ADR-027 C.5): its
/// `test`-th selected selector alone, as `manytalk test` would run it.
fn soak_test_doit(filters: &[String], index: usize, test: usize) -> String {
    soak_doit(filters, index, &format!("{{ (pair at: 2) at: {test} }}"))
}

/// How many tests the selection selects of its `index`-th class: `{ count }`.
fn soak_count_doit(filters: &[String], index: usize) -> String {
    format!(
        "| filters selection | {} {{ ((selection at: {index}) at: 2) size }}",
        selection_statements(filters)
    )
}

/// The soak's doit over `selectors`, an expression of the class's selectors (`pair at: 2`, or one
/// of them).
fn soak_doit(filters: &[String], index: usize, selectors: &str) -> String {
    format!(
        "| filters selection pair cls c0 c1 t0 var runs var bad | {} \
         pair := selection at: {index}. cls := pair at: 1. runs := 0. bad := 0. \
         c0 := RuntimeDiagnostics collections. t0 := SystemClock monotonicMillis. \
         {selectors} do: [ :s | \
             {FRESH_TRACE}\
             ((Task execute: [ (cls selector: s) runCase. true ]) awaitOutcome) isSucceeded \
                 ifFalse: [ bad := bad + 1 ]. \
             runs := runs + 1 ]. \
         c1 := RuntimeDiagnostics collections. \
         {{ runs. bad. SystemClock monotonicMillis - t0. (c1 at: 1) - (c0 at: 1). \
             (((c1 at: 2) - (c0 at: 2)) * 1000) rounded }}",
        selection_statements(filters)
    )
}

fn soak(cli: &Cli, args: &Args, has: bool) {
    let s = Section::start(
        "garbage collection (§29.1; E.4 g): the pauses' share of the stage-6 soak's selection, one pass composed in `manytalk run --workers 15`",
    );
    let filters = soak_filters();
    if !has || filters.is_empty() {
        println!(
            "_`RuntimeDiagnostics collections` (slice WS-A11.1) or the soak's filters in scripts/stage6-gate.sh are missing: nothing measured._"
        );
        s.end();
        return;
    }
    let fl = flags(Some(15), &[]);
    let classes = cli.run(
        &fl,
        &format!(
            "| filters selection | {} {{ selection size }}",
            selection_statements(&filters)
        ),
    )[0] as usize;
    let passes = if args.quick { 1 } else { args.runs.min(3) };
    let mut per_pass = Vec::new();
    for _ in 0..passes {
        // ADR-027 C.5: a class's run that spends the step budget is followed by its tests, each in
        // a run of its own (support::image::soak_pass).
        per_pass.push(soak_pass(classes, |run| {
            let doit = match run {
                SoakRun::Class(index) => soak_class_doit(&filters, index),
                SoakRun::Count(index) => soak_count_doit(&filters, index),
                SoakRun::Test(index, test) => soak_test_doit(&filters, index, test),
            };
            cli.try_run_within(&fl, &doit, SOAK_CLASS_LIMIT)
        }));
    }
    println!(
        "| pass | test classes | tests | not succeeding here | the tests' time, s | collections | pauses, ms | pause per collection, ms | pauses' share of the tests' time | tests run apart |"
    );
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (p, pass) in per_pass.iter().enumerate() {
        println!(
            "| {} | {classes} | {} | {} | {} | {} | {} | {} | {} % | {} |",
            p + 1,
            pass.tests,
            pass.bad,
            f2(pass.ms / 1e3),
            pass.collections,
            f1(pass.pause_us / 1e3),
            f2(pass.pause_us / 1e3 / pass.collections.max(1.0)),
            f2(pass.pause_us / 1e3 / pass.ms * 100.0),
            pass.apart
        );
    }
    for (p, pass) in per_pass.iter().enumerate() {
        if !pass.apart_classes.is_empty() {
            println!(
                "- _pass {}: the run of class {} spent the step budget (200 million of the doit's own steps since slice WS-K12, ADR-028 O.4 item 3; before it every step its worker ran); its {} tests each ran in a run of their own, as `manytalk test` gives them (ADR-027 C.5)_",
                p + 1,
                pass.apart_classes
                    .iter()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(", class "),
                pass.apart
            );
        }
        for line in &pass.failed {
            println!("- _pass {}, not counted: {line}_", p + 1);
        }
    }
    println!(
        "\nThe {} filters of scripts/stage6-gate.sh's soak, one `manytalk run --workers 15` per test class, every selected test once as a `Task` of its own, one after the other; `RuntimeDiagnostics collections` read around the class's tests. The soak itself (`manytalk test --parallel --seeds 1..N`) runs the same tests in one process per seed with its own clock and time limits; the share is of the tests' own time.",
        filters.len()
    );
    s.end();
}

// ------------------------------------------------------------------------------------------
// ladder: rung 1 of the collector study's ladder (ADR-031 G, I.1, K row 1; slice WS-P8.0)
// ------------------------------------------------------------------------------------------

/// Grid A's buffer sizes (ADR-031 G.3).
const LADDER_BUFFERS: [u64; 6] = [32, 256, 1024, 8192, 65_536, 1_048_576];
/// Grid A's iteration counts (G.3).
const LADDER_ITERATIONS: [u64; 3] = [20_000, 200_000, 2_000_000];
/// Grid B's heap limits, MiB (G.3).
const LADDER_LIMITS: [u64; 5] = [32, 64, 128, 512, 2048];
/// A cell allocating more than this is left out of grid A (G.3).
const LADDER_MAX_ALLOCATED: u64 = 32 << 30;
/// Grid B's 32-byte cell at the iterations G.3 names; raised by the brief's first point
/// (`--b32-iterations`, the slice's notes).
const LADDER_B32_ITERATIONS: u64 = 2_000_000;

/// Bytes of one `ByteBuffer` of `bytes` bytes: its header and its bytes rounded up to words.
fn ladder_object_bytes(bytes: u64) -> u64 {
    (mt_heap::HEADER_WORDS as u64 + bytes.div_ceil(8)) * 8
}

/// How a cell's sample is written. Grids A and B are G.1's doit; the owner's widening of the sample
/// (2026-11-10 15:40, "you may change it to cover the full spectrum"; the integrator's reading)
/// adds a forked form for the heap axis's full range and grid C's star around one base cell,
/// each one property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LadderForm {
    /// G.1's sample, the loop in the doit's own frame.
    Doit,
    /// The same loop in a forked `Task`, whose steps `run`'s budget of 200 million does not count
    /// (the doit's own steps alone count, ADR-028 O.4 item 3): the 512 and 2048 MiB rows.
    Task,
    /// What survives: each iteration's buffer stored into an `Array` of `slots` slots, a sliding
    /// window that holds `percent` % of what is allocated between two collections. Stores a
    /// reference into a heap object.
    Window { slots: u64, percent: u64 },
    /// A live heap of `mib` MiB of small objects built before the loop.
    Retained { mib: u64 },
    /// An escape: each iteration stores a value made from its buffer into a `SharedStorage` cell
    /// that another process reads. Stores a reference into a shared object.
    SharedCell,
    /// An escape: each iteration a `future` allocates the buffer and answers a value made from it.
    FutureResult,
    /// Rung 2 (ADR-031 H row 2; slice WS-P8.1a): G.1's loop plus one reference store per
    /// iteration, `holder at: 1 put: buffer`, into an `Array` allocated before the loop and aged by
    /// one collection (`RuntimeDiagnostics collectGarbage`), its text as the brief fixes it.
    Holder,
    /// Rung 3 (ADR-031 H row 3; slice WS-P8.0b): rung 2's loop with its store going into a sliding
    /// window, `window at: (i \\ W) + 1 put: buffer`, an `Array` of `slots` slots allocated before
    /// the loop and aged by one collection, so that each buffer lives `slots` iterations instead of
    /// one: the window holds `mib` MiB of buffers ([`LADDER_RUNG3_WINDOWS`]). The brief's text with
    /// one change, its runnable form: `window` is declared `var`, because the text assigns it twice
    /// (`window := nil` after the loop) and a plain temporary is an assign-once binding (ADR-012
    /// §2), as G.1's `buffer` and `checksum` are `var` for the same reason.
    Survivors { slots: u64, mib: u64 },
    /// Rung 4, form 4a (ADR-031 H row 4; slice WS-P8.0c): rung 1's loop plus a block created each
    /// iteration in the doit's own frame, capturing the doit's bindings `checksum` and `buffer`, its
    /// value the sum's statement: the frame is materialised at the first iteration and lives the
    /// whole loop (its temporaries slots of one heap `Context`), and each iteration makes one
    /// closure that dies at once. The brief's text with one change, its runnable form: the block is
    /// named in a temporary of the loop's body (`| step | step := [ … ]. step value`), because
    /// the compiler inlines `[ … ] value` (a literal block sent `value`, ADR-004's binding
    /// block), so that no block would be created.
    BlockInDoit,
    /// Rung 4, form 4b: `add := [ :b | … ]` created before the loop, and `add value: buffer` in
    /// it, whose activation creates the inner block capturing `b` and the doit's `checksum`: one
    /// `Context` (`add`'s frame, materialised) and one closure an iteration, dying at its return;
    /// the doit's frame is materialised as in 4a (it creates `add`). The same runnable change as
    /// 4a's, inside `add`'s block.
    BlockInCallee,
    /// Rung 10 (ADR-031 H row 10; slice WS-P8.0e) and its two controls, [`Rung10`]: rung 1's loop
    /// at 1 024 bytes, the same loop over a retained heap of `mib` MiB left unchanged, and the
    /// churn, one of that heap's 16-slot Arrays replaced each iteration. `forked`: the whole
    /// sample, its setup included, runs in a forked `Task`, the clock and the collections read
    /// around the loop inside it ([`ladder_doit`]); the runnable form, because the doit's own
    /// steps exceed `run`'s budget at 512 MiB and 1 GiB (the slice's notes); unforked, the brief's
    /// text in the doit's own frame, the overlap pair at 128 MiB.
    Rung10 {
        sample: Rung10,
        mib: u64,
        forked: bool,
    },
}

/// Rung 10's three samples (ADR-031 H row 10; the brief of slice WS-P8.0e): its two controls and
/// the churn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rung10 {
    /// Rung 1's loop, no retained heap (`mib` 0).
    Base,
    /// Grid C's `retained` heap with the setup's collection, left unchanged by the loop.
    Unchanged,
    /// The same heap, one of its Arrays replaced each iteration:
    /// `(pages at: k // 1000 + 1) at: k \\ 1000 + 1 put: (Array basicNew: 16)`, `k := i \\ n`.
    Churn,
}

/// A cell of the grids (ADR-031 G.3): the buffer's size, the iterations, the heap limit of grid
/// B, and how the sample is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LadderCell {
    bytes: u64,
    iterations: u64,
    limit_mib: Option<u64>,
    form: LadderForm,
}

impl LadderCell {
    /// The bytes the loop's own allocations come to; the two escape forms allocate the buffer and
    /// a value made from it, and a future's process records are not counted. Rung 4 (slice
    /// WS-P8.0c) adds its closure (5 words) an iteration, and 4b `add`'s `Context` (2 + 10 + 2
    /// words), as the census counts them.
    fn allocated(&self) -> u64 {
        let objects = match self.form {
            LadderForm::SharedCell | LadderForm::FutureResult => 2,
            _ => 1,
        };
        let blocks = match self.form {
            LadderForm::BlockInDoit => 5 * 8,
            LadderForm::BlockInCallee => (5 + 14) * 8,
            // Rung 10's churn: the new 16-slot Array an iteration (slice WS-P8.0e).
            LadderForm::Rung10 {
                sample: Rung10::Churn,
                ..
            } => OBJECT_BYTES,
            _ => 0,
        };
        self.iterations * (objects * ladder_object_bytes(self.bytes) + blocks)
    }

    fn checksum(&self) -> u64 {
        let n = self.iterations;
        match self.form {
            LadderForm::FutureResult => n * 7,
            // The sum of i & 255 for i in 1..=n: 32640 per full block of 256.
            _ => n / 256 * 32_640 + (0..=n % 256).sum::<u64>(),
        }
    }

    fn flags(&self, workers: Option<u32>) -> Vec<String> {
        let mut extra = Vec::new();
        if let Some(limit) = self.limit_mib {
            // ADR-032 E.8 (slice WS-R1P.3): the study's hold is `--heap-fixed` since `--heap-limit`
            // became the ceiling; its records read `--heap-limit X` as `--heap-fixed X`.
            extra.extend(["--heap-fixed".to_string(), format!("{limit}M")]);
        }
        let mut flags = flags(workers, &[]);
        flags.extend(extra);
        flags
    }

    /// The table's name of the cell's sample.
    fn sample(&self) -> String {
        match self.form {
            LadderForm::Doit => "as written".to_string(),
            LadderForm::Task => "forked `Task`".to_string(),
            LadderForm::Window { slots, percent } => format!("window {percent} % ({slots} slots)"),
            LadderForm::Retained { mib } => format!("retained {mib} MiB"),
            LadderForm::SharedCell => "escape: shared cell".to_string(),
            LadderForm::FutureResult => "escape: a future's result".to_string(),
            LadderForm::Holder => "rung 2: a store into an aged holder".to_string(),
            LadderForm::Survivors { slots, mib } => {
                format!("rung 3: a window of {mib} MiB ({slots} slots)")
            }
            LadderForm::BlockInDoit => "rung 4a: a block in the doit's frame".to_string(),
            LadderForm::BlockInCallee => "rung 4b: a block in a frame entered".to_string(),
            LadderForm::Rung10 {
                sample,
                mib,
                forked,
            } => {
                let frame = if forked { "forked" } else { "in the doit" };
                match sample {
                    Rung10::Base => format!("rung 10's control: rung 1, {frame}"),
                    Rung10::Unchanged => format!("rung 10's control: {mib} MiB unchanged, {frame}"),
                    Rung10::Churn => format!("rung 10: churn over {mib} MiB, {frame}"),
                }
            }
        }
    }

    fn label(&self) -> String {
        match self.limit_mib {
            Some(l) => format!(
                "{} B × {} at {l} MiB, {}",
                self.bytes,
                self.iterations,
                self.sample()
            ),
            None => format!("{} B × {}, {}", self.bytes, self.iterations, self.sample()),
        }
    }
}

/// The grids as the command line selects them (`--grid`, default `ab`; any of the letters).
struct LadderGrids {
    /// G.3's grid A.
    a: Vec<LadderCell>,
    /// G.3's grid B.
    b: Vec<LadderCell>,
    /// The heap axis's full range: the rows grid B's doit cannot reach, and one overlap cell.
    t: Vec<LadderCell>,
    /// Grid C: the star around one base cell.
    c: Vec<LadderCell>,
    /// Grid A2 (slice WS-P8.1a): rung 2 beside rung 1, cell by cell, under the heap rule.
    a2: Vec<LadderCell>,
    /// Grid B2: the same pairs held at two heap limits.
    b2: Vec<LadderCell>,
    /// Grid A3 (slice WS-P8.0b): rung 3 at its three windows beside rung 2's same cell, under
    /// the heap rule.
    a3: Vec<LadderCell>,
    /// Grid B3: the same cells held at two heap limits.
    b3: Vec<LadderCell>,
    /// Grid A4 (slice WS-P8.0c): rung 1, 4a and 4b side by side, cell by cell, under today's
    /// threshold rule.
    a4: Vec<LadderCell>,
    /// Grid B4: the same cells held at two heap limits.
    b4: Vec<LadderCell>,
    /// Grid A10 (slice WS-P8.0e): rung 1, then per retained heap the unchanged form and rung 10,
    /// forked, under the heap rule, and the overlap pair at 128 MiB in the doit's frame.
    a10: Vec<LadderCell>,
    /// Grid B10: per heap limit rung 1, then the unchanged form and rung 10 at that limit's heap.
    b10: Vec<LadderCell>,
}

/// Rung 10's retained heaps, MiB, and their pages as [`ladder_retained_pages`] computes them (the
/// brief of slice WS-P8.0e, fixed before any reading; [`ladder_cells`] checks the pages).
const LADDER_RUNG10_HEAPS: [(u64, u64); 3] = [(128, 933), (512, 3_729), (1024, 7_457)];
/// Rung 10's buffer and iterations (rung 1's 1 024-byte cell).
const LADDER_RUNG10_BYTES: u64 = 1024;
const LADDER_RUNG10_ITERATIONS: u64 = 2_000_000;
/// Grid B10's heap limits per retained heap, MiB: about 1.8 and 3.6 times each live set.
const LADDER_RUNG10_LIMITS: [(u64, [u64; 2]); 3] =
    [(128, [256, 512]), (512, [1024, 2048]), (1024, [2048, 4096])];

/// Rung 3's windows (the brief of slice WS-P8.0b, fixed before any reading), by the volume of
/// buffers they hold: 1, 8 and 32 MiB.
const LADDER_RUNG3_MIB: [u64; 3] = [1, 8, 32];
/// Rung 3's slots per buffer size, as the brief fixes them: each volume divided by the buffer
/// object's bytes (the census's words per object × 8: 6, 130 and 8 194 words), to the nearest
/// slot. [`ladder_cells`] checks each against that division.
const LADDER_RUNG3_WINDOWS: [(u64, [u64; 3]); 3] = [
    (32, [21_845, 174_763, 699_051]),
    (1024, [1_008, 8_066, 32_264]),
    (65_536, [16, 128, 512]),
];

/// Grids A2 and B2's cells (the brief of slice WS-P8.1a, fixed before any reading): buffer bytes
/// and iterations.
const LADDER_RUNG2_CELLS: [(u64, u64); 3] = [(32, 2_000_000), (1024, 2_000_000), (65_536, 200_000)];
/// Grid B2's heap limits, MiB.
const LADDER_RUNG2_LIMITS: [u64; 2] = [64, 512];

/// Grid C's base cell (the integrator's message of 2026-11-10 15:40): 1 024 bytes, 3 000 000
/// iterations, held at 1 024 MiB, so that the 500 MiB retained heap fits and the threshold rule
/// stays out of it.
const LADDER_C_BYTES: u64 = 1024;
const LADDER_C_ITERATIONS: u64 = 3_000_000;
const LADDER_C_LIMIT: u64 = 1024;
/// Iterations of the future-per-iteration escape, whose iteration costs a process's creation.
const LADDER_C_FUTURE_ITERATIONS: u64 = 1_000_000;

/// The grids of ADR-031 G.3 as the command line selects them: `--grid a|b|t|c` or any combination,
/// `--buffers`, `--iterations` and `--limits` narrowing grid A's and B's axes, `--b32-iterations
/// N`, grid B's raised 32-byte cell (the brief's point 1: at G.3's 2 000 000 iterations it
/// allocates 96 MB and collects only at the 32 and 64 MiB limits).
fn ladder_cells(args: &Args, b32_iterations: u64) -> LadderGrids {
    let list = |key: &str, default: &[u64]| -> Vec<u64> {
        args.option(key)
            .map(|l| l.split(',').filter_map(|w| w.parse().ok()).collect())
            .unwrap_or_else(|| default.to_vec())
    };
    // `--grid ab` (letters, the original form) or a list `--grid a2,b2,c` (any name with a digit
    // is a list's: `--grid a3`).
    let grid = args.option("grid").unwrap_or("ab");
    let names: Vec<String> = if grid.contains(',') || grid.chars().any(|c| c.is_ascii_digit()) {
        grid.split(',').map(str::to_string).collect()
    } else {
        grid.chars().map(String::from).collect()
    };
    let wants = |g: &str| names.iter().any(|n| n == g);
    let buffers = list("buffers", &LADDER_BUFFERS);
    let iterations = list("iterations", &LADDER_ITERATIONS);
    let limits = list("limits", &LADDER_LIMITS);
    let doit = |bytes, iterations, limit_mib| LadderCell {
        bytes,
        iterations,
        limit_mib,
        form: LadderForm::Doit,
    };
    let mut a = Vec::new();
    if wants("a") {
        for &bytes in &buffers {
            for &n in &iterations {
                let cell = doit(bytes, n, None);
                if cell.allocated() <= LADDER_MAX_ALLOCATED {
                    a.push(cell);
                }
            }
        }
    }
    let mut b = Vec::new();
    if wants("b") {
        for &limit in &limits {
            for &(bytes, n) in &[(32, b32_iterations), (1024, 2_000_000), (65_536, 200_000)] {
                if buffers.contains(&bytes) {
                    b.push(doit(bytes, n, Some(limit)));
                }
            }
        }
    }
    let mut t = Vec::new();
    if wants("t") {
        let forked = |iterations: u64, limit| LadderCell {
            bytes: 32,
            iterations: args.scaled(iterations),
            limit_mib: Some(limit),
            form: LadderForm::Task,
        };
        // The overlap with grid B's doit, then the two rows the doit's budget cannot reach: one
        // collection at 2 048 MiB takes about 44.5 million iterations.
        t.push(forked(5_000_000, 128));
        t.push(forked(24_000_000, 512));
        t.push(forked(46_000_000, 2048));
        // G.3's 1 024-byte cell allocates 1 984 MiB and does not collect at 2 048 MiB; raised by a
        // tenth it does, inside the budget, so it stays in the doit's form.
        t.push(doit(1024, args.scaled(2_200_000), Some(2048)));
    }
    let mut c = Vec::new();
    if wants("c") {
        let star = |iterations, form| LadderCell {
            bytes: LADDER_C_BYTES,
            iterations,
            limit_mib: Some(LADDER_C_LIMIT),
            form,
        };
        let n = LADDER_C_ITERATIONS;
        c.push(star(n, LadderForm::Doit));
        for (percent, slots) in [(1, 10_000), (10, 92_000), (50, 340_000)] {
            c.push(star(n, LadderForm::Window { slots, percent }));
        }
        for mib in [100, 500] {
            c.push(star(n, LadderForm::Retained { mib }));
        }
        c.push(star(n, LadderForm::SharedCell));
        c.push(star(LADDER_C_FUTURE_ITERATIONS, LadderForm::FutureResult));
    }
    // Rung 2 beside rung 1's same cell, in the same round (the brief's control).
    let pair = |bytes, iterations, limit_mib| {
        [LadderForm::Doit, LadderForm::Holder].map(|form| LadderCell {
            bytes,
            iterations: args.scaled(iterations),
            limit_mib,
            form,
        })
    };
    let mut a2 = Vec::new();
    if wants("a2") {
        for (bytes, n) in LADDER_RUNG2_CELLS {
            a2.extend(pair(bytes, n, None));
        }
    }
    let mut b2 = Vec::new();
    if wants("b2") {
        for limit in LADDER_RUNG2_LIMITS {
            for (bytes, n) in LADDER_RUNG2_CELLS {
                b2.extend(pair(bytes, n, Some(limit)));
            }
        }
    }
    // Rung 3 at its three windows beside rung 2's same cell, in the same round (the brief of slice
    // WS-P8.0b: rung 2 is the control). `--buffers` and `--limits` narrow the fixed axes (a smoke
    // run, or a hold split by limit); they never add a value.
    let rung3 = |bytes: u64, iterations: u64, limit_mib| {
        let slots = LADDER_RUNG3_WINDOWS
            .iter()
            .find(|(b, _)| *b == bytes)
            .map(|(_, w)| *w)
            .expect("rung 3's cells are rung 2's");
        let mut cells = vec![LadderCell {
            bytes,
            iterations: args.scaled(iterations),
            limit_mib,
            form: LadderForm::Holder,
        }];
        for (k, mib) in LADDER_RUNG3_MIB.into_iter().enumerate() {
            let object = ladder_object_bytes(bytes);
            // To the nearest slot.
            let wanted = ((mib << 20) + object / 2) / object;
            assert_eq!(
                slots[k], wanted,
                "rung 3's window of {mib} MiB at {bytes} B: the brief's slots against the division"
            );
            cells.push(LadderCell {
                bytes,
                iterations: args.scaled(iterations),
                limit_mib,
                form: LadderForm::Survivors {
                    slots: slots[k],
                    mib,
                },
            });
        }
        cells
    };
    let mut a3 = Vec::new();
    if wants("a3") {
        for (bytes, n) in LADDER_RUNG2_CELLS {
            if buffers.contains(&bytes) {
                a3.extend(rung3(bytes, n, None));
            }
        }
    }
    let mut b3 = Vec::new();
    if wants("b3") {
        for limit in LADDER_RUNG2_LIMITS {
            if !limits.contains(&limit) {
                continue;
            }
            for (bytes, n) in LADDER_RUNG2_CELLS {
                if buffers.contains(&bytes) {
                    b3.extend(rung3(bytes, n, Some(limit)));
                }
            }
        }
    }
    // Rung 4's two forms beside rung 1's same cell, in the same round (the brief of slice
    // WS-P8.0c: rung 1 is the control); `--buffers` and `--limits` narrow the fixed axes.
    let rung4 = |bytes: u64, iterations: u64, limit_mib| {
        [
            LadderForm::Doit,
            LadderForm::BlockInDoit,
            LadderForm::BlockInCallee,
        ]
        .map(|form| LadderCell {
            bytes,
            iterations: args.scaled(iterations),
            limit_mib,
            form,
        })
    };
    let mut a4 = Vec::new();
    if wants("a4") {
        for (bytes, n) in LADDER_RUNG2_CELLS {
            if buffers.contains(&bytes) {
                a4.extend(rung4(bytes, n, None));
            }
        }
    }
    let mut b4 = Vec::new();
    if wants("b4") {
        for limit in LADDER_RUNG2_LIMITS {
            if !limits.contains(&limit) {
                continue;
            }
            for (bytes, n) in LADDER_RUNG2_CELLS {
                if buffers.contains(&bytes) {
                    b4.extend(rung4(bytes, n, Some(limit)));
                }
            }
        }
    }
    // Rung 10 (the brief of slice WS-P8.0e): rung 1, the unchanged form and rung 10, forked (the
    // runnable form, the integrator's ruling), in every round; `--mibs` and `--limits` narrow the
    // fixed axes, never adding a value.
    let mibs = list("mibs", &LADDER_RUNG10_HEAPS.map(|(mib, _)| mib));
    let rung10 = |sample, mib, forked, limit_mib| LadderCell {
        bytes: LADDER_RUNG10_BYTES,
        iterations: args.scaled(LADDER_RUNG10_ITERATIONS),
        limit_mib,
        form: LadderForm::Rung10 {
            sample,
            mib,
            forked,
        },
    };
    for (mib, pages) in LADDER_RUNG10_HEAPS {
        assert_eq!(
            ladder_retained_pages(mib),
            pages,
            "rung 10's {mib} MiB: the brief's pages against grid C's computation"
        );
    }
    let mut a10 = Vec::new();
    if wants("a10") {
        a10.push(rung10(Rung10::Base, 0, true, None));
        for (mib, _) in LADDER_RUNG10_HEAPS {
            if !mibs.contains(&mib) {
                continue;
            }
            a10.push(rung10(Rung10::Unchanged, mib, true, None));
            a10.push(rung10(Rung10::Churn, mib, true, None));
            // The overlap pair (the integrator's ruling): the brief's text in the doit's frame at
            // 128 MiB, which runs inside the budget, timed in the same rounds as its forked twins
            // under the reference executor ([`ladder_measure`] runs it there alone).
            if mib == 128 {
                a10.push(rung10(Rung10::Unchanged, mib, false, None));
                a10.push(rung10(Rung10::Churn, mib, false, None));
            }
        }
    }
    let mut b10 = Vec::new();
    if wants("b10") {
        let mut held: Vec<u64> = LADDER_RUNG10_LIMITS
            .iter()
            .filter(|(mib, _)| mibs.contains(mib))
            .flat_map(|(_, l)| *l)
            .filter(|l| args.option("limits").is_none() || limits.contains(l))
            .collect();
        held.sort_unstable();
        held.dedup();
        for limit in held {
            b10.push(rung10(Rung10::Base, 0, true, Some(limit)));
            for (mib, l) in LADDER_RUNG10_LIMITS {
                if mibs.contains(&mib) && l.contains(&limit) {
                    b10.push(rung10(Rung10::Unchanged, mib, true, Some(limit)));
                    b10.push(rung10(Rung10::Churn, mib, true, Some(limit)));
                }
            }
        }
    }
    LadderGrids {
        a,
        b,
        t,
        c,
        a2,
        b2,
        a3,
        b3,
        a4,
        b4,
        a10,
        b10,
    }
}

/// The executors of G.3: the reference executor and the parallel executor at `workers`.
fn ladder_executors(args: &Args) -> Vec<Option<u32>> {
    let mut e = vec![None];
    e.extend(worker_counts(args, &[1, 2, 4, 8, 15]).into_iter().map(Some));
    e
}

/// The pages of 1 000 small objects that [`ladder_retained_setup`] builds for `mib` MiB: the MiB
/// over [`OBJECT_BYTES`], rounded up to whole pages.
fn ladder_retained_pages(mib: u64) -> u64 {
    (mib * (1 << 20) / OBJECT_BYTES).div_ceil(1_000)
}

/// The statements that build a live heap of about `mib` MiB of small objects held in `pages`, as
/// `heap_doit` builds its graph ([`LEAF_SLOTS`]-slot Arrays in pages of 1 000).
fn ladder_retained_setup(mib: u64) -> String {
    let pages = ladder_retained_pages(mib);
    let leaves: String = (1..=8)
        .map(|k| format!("page at: b + {k} put: (Array basicNew: {LEAF_SLOTS})."))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "pages := Array new: {pages}. \
         1 to: {pages} do: [ :p | | page | page := Array new: 1000. \
             0 to: 124 do: [ :j | | b | b := j * 8. {leaves} ]. pages at: p put: page ]."
    )
}

/// The sample of ADR-031 G.1 in its runnable form, the forms of [`LadderForm`], or, for `control`,
/// the same loop allocating one buffer before it (G.3: the control separates the loop's own time
/// from allocation), around which the doit reads the clock and `RuntimeDiagnostics collections`.
/// Answers `{ elapsed ms. collections. pause µs. maxMillis µs. lastLiveWords. lastRootsVisited }`.
///
/// A `run` doit's `checksum` is the sample's own check of its own arithmetic, signalling an `Error`
/// (which fails the run and the bench) when it is wrong, as every doit of these benches checks its
/// own result.
fn ladder_doit(cell: LadderCell, control: bool) -> String {
    let LadderCell {
        bytes,
        iterations,
        form,
        ..
    } = cell;
    let expected = cell.checksum();
    let answer = "{ elapsed. (c1 at: 1) - (c0 at: 1). (((c1 at: 2) - (c0 at: 2)) * 1000) rounded. \
                  ((c1 at: 3) * 1000) rounded. c1 at: 4. c1 at: 5 }";
    let check = format!("checksum = {expected} ifFalse: [ Error signal: 'ladder checksum' ].");
    let allocate = format!("buffer := ByteBuffer new: {bytes}.");
    let touch = "buffer at: 1 put: (i bitAnd: 255).";
    let sum = "checksum := checksum + (buffer at: 1)";
    if form == LadderForm::Task {
        return format!(
            "| c0 c1 t0 elapsed answer | \
             c0 := RuntimeDiagnostics collections. t0 := SystemClock monotonicMillis. \
             answer := (Task execute: [ | iterations var buffer var checksum | \
                 iterations := {iterations}. checksum := 0. \
                 1 to: iterations do: [ :i | {allocate} {touch} {sum} ]. \
                 buffer := nil. checksum ]) value. \
             elapsed := SystemClock monotonicMillis - t0. c1 := RuntimeDiagnostics collections. \
             answer = {expected} ifFalse: [ Error signal: 'ladder checksum' ]. {answer}"
        );
    }
    let last = iterations & 255;
    let (temps, setup, body, teardown) = match form {
        LadderForm::Doit | LadderForm::Task if control => (
            "iterations var buffer var checksum".to_string(),
            allocate.clone(),
            format!("{touch} {sum}"),
            "buffer := nil.".to_string(),
        ),
        LadderForm::Doit | LadderForm::Task => (
            "iterations var buffer var checksum".to_string(),
            String::new(),
            format!("{allocate} {touch} {sum}"),
            "buffer := nil.".to_string(),
        ),
        LadderForm::Window { slots, .. } => (
            "iterations var buffer var checksum window".to_string(),
            format!("window := Array new: {slots}."),
            format!("{allocate} window at: (i \\\\ {slots}) + 1 put: buffer. {touch} {sum}"),
            "buffer := nil.".to_string(),
        ),
        LadderForm::Retained { mib } => (
            "iterations var buffer var checksum pages".to_string(),
            ladder_retained_setup(mib),
            format!("{allocate} {touch} {sum}"),
            "buffer := nil. pages size > 0 ifFalse: [ Error signal: 'ladder retained' ]."
                .to_string(),
        ),
        LadderForm::SharedCell => (
            "iterations var buffer var checksum box reader".to_string(),
            "box := SharedStorage size: 2 initial: 0. \
             reader := [ [ (box at: 2) = 0 ] whileTrue: [ SystemClock sleepMillis: 100 ]. \
                 box at: 1 ] future."
                .to_string(),
            format!("{allocate} {touch} box at: 1 put: buffer asByteArray. {sum}"),
            format!(
                "box at: 2 put: 1. (reader value at: 1) = {last} \
                 ifFalse: [ Error signal: 'ladder escape' ]. buffer := nil."
            ),
        ),
        LadderForm::Holder => (
            "iterations var buffer var checksum holder".to_string(),
            "holder := Array new: 1. RuntimeDiagnostics collectGarbage.".to_string(),
            format!("{allocate} holder at: 1 put: buffer. {touch} {sum}"),
            "buffer := nil. holder at: 1 put: nil.".to_string(),
        ),
        // The brief's text of rung 3, `window` declared `var` (its runnable form, [`LadderForm`]).
        LadderForm::Survivors { slots, .. } => (
            "iterations var buffer var checksum var window".to_string(),
            format!("window := Array new: {slots}. RuntimeDiagnostics collectGarbage."),
            format!("{allocate} window at: (i \\\\ {slots}) + 1 put: buffer. {touch} {sum}"),
            "buffer := nil. window := nil.".to_string(),
        ),
        // Rung 4's runnable forms (the brief of slice WS-P8.0c; [`LadderForm`]): each block named in
        // a temporary, so that `value` is a real send and the block a real closure.
        LadderForm::BlockInDoit => (
            "iterations var buffer var checksum".to_string(),
            String::new(),
            format!(
                "| step | {allocate} {touch} \
                 step := [ checksum := checksum + (buffer at: 1) ]. step value"
            ),
            "buffer := nil.".to_string(),
        ),
        LadderForm::BlockInCallee => (
            "iterations var buffer var checksum add".to_string(),
            "add := [ :b | | step | step := [ checksum := checksum + (b at: 1) ]. step value ]."
                .to_string(),
            format!("{allocate} {touch} add value: buffer"),
            "buffer := nil.".to_string(),
        ),
        LadderForm::FutureResult => (
            "iterations var checksum".to_string(),
            String::new(),
            format!(
                "| f | f := [ | b | b := ByteBuffer new: {bytes}. b at: 1 put: 7. b asByteArray ] future. \
                 checksum := checksum + (f value at: 1)"
            ),
            String::new(),
        ),
        // Rung 10 and its controls (the brief of slice WS-P8.0e): the retained heap as grid C
        // builds it, then the setup's collection; the churn replaces the Array at `k`, `n` being
        // the heap's pages × 1 000.
        LadderForm::Rung10 { sample, mib, .. } => match sample {
            Rung10::Base => (
                "iterations var buffer var checksum".to_string(),
                String::new(),
                format!("{allocate} {touch} {sum}"),
                "buffer := nil.".to_string(),
            ),
            Rung10::Unchanged => (
                "iterations var buffer var checksum pages".to_string(),
                format!(
                    "{} RuntimeDiagnostics collectGarbage.",
                    ladder_retained_setup(mib)
                ),
                format!("{allocate} {touch} {sum}"),
                "buffer := nil. pages size > 0 ifFalse: [ Error signal: 'ladder retained' ]."
                    .to_string(),
            ),
            Rung10::Churn => (
                "iterations var buffer var checksum pages".to_string(),
                format!(
                    "{} RuntimeDiagnostics collectGarbage.",
                    ladder_retained_setup(mib)
                ),
                format!(
                    "| k | {allocate} k := i \\\\ {}. \
                     (pages at: k // 1000 + 1) at: k \\\\ 1000 + 1 put: (Array basicNew: {LEAF_SLOTS}). \
                     {touch} {sum}",
                    ladder_retained_pages(mib) * 1_000
                ),
                "buffer := nil. pages size > 0 ifFalse: [ Error signal: 'ladder churn' ]."
                    .to_string(),
            ),
        },
    };
    let sample = format!(
        "| {temps} c0 c1 t0 elapsed | \
         iterations := {iterations}. checksum := 0. {setup} \
         c0 := RuntimeDiagnostics collections. t0 := SystemClock monotonicMillis. \
         1 to: iterations do: [ :i | {body} ]. \
         elapsed := SystemClock monotonicMillis - t0. c1 := RuntimeDiagnostics collections. \
         {teardown} {check} {answer}"
    );
    // Rung 10's runnable form (slice WS-P8.0e, the integrator's ruling): the whole sample in a
    // forked `Task`, whose steps `run`'s budget does not count (ADR-028 O.4 item 3); its readings
    // cross back as a String, a process-owned Array being refused at the boundary.
    if let LadderForm::Rung10 { forked: true, .. } = form {
        return format!("(Task execute: [ {sample} printString ]) value");
    }
    sample
}

/// One timed run of the shipped binary.
#[derive(Clone, Copy, Debug, Default)]
struct LadderRun {
    elapsed_ms: f64,
    collections: f64,
    pause_us: f64,
    max_pause_us: f64,
    live_words: f64,
    roots: f64,
}

impl LadderRun {
    fn from_values(v: &[f64]) -> LadderRun {
        LadderRun {
            elapsed_ms: v[0],
            collections: v[1],
            pause_us: v[2],
            max_pause_us: v[3],
            live_words: v[4],
            roots: v[5],
        }
    }
}

/// One collection as `gc-log` wrote it (ADR-031 I.1).
#[derive(Clone, Copy, Debug)]
struct LogRecord {
    /// `cause=full`: an allocation found the space above the threshold; not a requested one
    /// (rungs 2 and 3 request one before their loop).
    full: bool,
    /// The cause as `gc-log` wrote it: `full`, `requested` or, since slice WS-P8.0d, `runner`
    /// (the test runner's collection between two tests); `other` for any other text.
    cause: &'static str,
    pause_ns: f64,
    used_words: f64,
    copied_words: f64,
    to_top_words: f64,
    threshold_words: f64,
}

/// The records of one `gc-log` run, parsed from `manytalk`'s `MANYTALK_GC_LOG` file.
fn parse_gc_log(text: &str) -> Vec<LogRecord> {
    let field = |line: &str, key: &str| -> Option<f64> {
        line.split_whitespace()
            .find_map(|w| w.strip_prefix(key).map(str::to_string))
            .and_then(|v| v.parse().ok())
    };
    text.lines()
        .filter(|l| l.starts_with("gc-log: n="))
        .filter_map(|l| {
            Some(LogRecord {
                full: l.split_whitespace().any(|w| w == "cause=full"),
                cause: match l.split_whitespace().find_map(|w| w.strip_prefix("cause=")) {
                    Some("full") => "full",
                    Some("requested") => "requested",
                    Some("runner") => "runner",
                    _ => "other",
                },
                pause_ns: field(l, "pause_ns=")?,
                used_words: field(l, "used_words=")?,
                copied_words: field(l, "copied_words=")?,
                to_top_words: field(l, "to_top_words=")?,
                threshold_words: field(l, "threshold_after_words=")?,
            })
        })
        .collect()
}

/// What the `gc-log` runs of a cell and executor say (ADR-031 I.1): the distribution over their
/// collections of the pause, the threshold's first and last value, what each collection found.
#[derive(Clone, Copy, Debug, Default)]
struct LogSummary {
    collections: usize,
    pause_median_us: f64,
    pause_p95_us: f64,
    pause_max_us: f64,
    pause_min_us: f64,
    threshold_first_mib: f64,
    threshold_last_mib: f64,
    allocated_between_mib: f64,
    copied_mib: f64,
    to_top_mib: f64,
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let i = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

fn summarize_log(runs: &[Vec<LogRecord>]) -> LogSummary {
    const WORD: f64 = 8.0 / (1024.0 * 1024.0);
    let mut pauses: Vec<f64> = runs
        .iter()
        .flat_map(|r| r.iter().map(|x| x.pause_ns / 1e3))
        .collect();
    pauses.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut between: Vec<f64> = runs
        .iter()
        .flat_map(|r| {
            r.windows(2)
                .map(|w| (w[1].used_words - w[0].to_top_words) * WORD)
        })
        .collect();
    between.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median_of = |f: &dyn Fn(&Vec<LogRecord>) -> Option<f64>| {
        let mut values: Vec<f64> = runs.iter().filter_map(f).collect();
        median(&mut values)
    };
    LogSummary {
        collections: runs.iter().map(Vec::len).max().unwrap_or(0),
        pause_median_us: quantile(&pauses, 0.5),
        pause_p95_us: quantile(&pauses, 0.95),
        pause_max_us: pauses.last().copied().unwrap_or(f64::NAN),
        pause_min_us: pauses.first().copied().unwrap_or(f64::NAN),
        threshold_first_mib: median_of(&|r| r.first().map(|x| x.threshold_words * WORD)),
        threshold_last_mib: median_of(&|r| r.last().map(|x| x.threshold_words * WORD)),
        allocated_between_mib: quantile(&between, 0.5),
        copied_mib: median_of(&|r| r.last().map(|x| x.copied_words * WORD)),
        to_top_mib: median_of(&|r| r.last().map(|x| x.to_top_words * WORD)),
    }
}

/// A cell's result: per executor, its timed runs, its control runs and its log runs' summary.
struct LadderResult {
    cell: LadderCell,
    executor: Option<u32>,
    runs: Vec<LadderRun>,
    control: Vec<LadderRun>,
    log: LogSummary,
    /// The `gc-log` runs' records, collection by collection (rung 3's pause against what
    /// survived, slice WS-P8.0b).
    log_runs: Vec<Vec<LogRecord>>,
}

/// The brackets of a grid's rounds, per cell ([`print_brackets`]).
type LadderBrackets = Vec<(String, Vec<Bracket>)>;

/// Times every cell over the executors in `runs` rounds (one warm-up pass first), brackets each
/// cell's round with CPU readings ([`Bracketer`]), and then, under the measuring build, reads the
/// collections of `log_runs` runs of each cell and executor. `controls`: grid A's G.3 control.
#[allow(clippy::too_many_arguments)]
fn ladder_measure(
    cli: &Cli,
    log_binary: Option<&Path>,
    cells: &[LadderCell],
    executors: &[Option<u32>],
    args: &Args,
    log_runs: usize,
    scratch: &Path,
    controls: bool,
) -> (Vec<LadderResult>, LadderBrackets, Bracketer) {
    let mut br = Bracketer::from_args(args);
    let runs = args.runs;
    let run_cell = |cell: LadderCell, executor: Option<u32>, control: bool| -> LadderRun {
        LadderRun::from_values(&cli.run(&cell.flags(executor), &ladder_doit(cell, control)))
    };
    // G.3: the control belongs to grid A (it separates the loop's own time from allocation; the
    // loop's own time does not depend on the heap limit). Grids A2 and B2 have rung 1 for theirs.
    let has_control =
        |cell: LadderCell| controls && cell.limit_mib.is_none() && cell.form == LadderForm::Doit;
    // The warm-up pass over every doit, then the rounds.
    for &cell in cells {
        for &e in executors.iter().filter(|e| ladder_runs_under(cell, **e)) {
            let _ = run_cell(cell, e, false);
            if has_control(cell) {
                let _ = run_cell(cell, e, true);
            }
        }
    }
    br.forget();
    let mut results: Vec<LadderResult> = cells
        .iter()
        .flat_map(|&cell| {
            executors.iter().map(move |&executor| LadderResult {
                cell,
                executor,
                runs: Vec::new(),
                control: Vec::new(),
                log: LogSummary::default(),
                log_runs: Vec::new(),
            })
        })
        .collect();
    let mut brackets: LadderBrackets = cells
        .iter()
        .map(|cell| (cell.label(), Vec::new()))
        .collect();
    for round in 0..runs {
        for (c, &cell) in cells.iter().enumerate() {
            let (values, bracket) = br.run(|| {
                executors
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| ladder_runs_under(cell, **e))
                    .map(|(k, &e)| {
                        let timed = run_cell(cell, e, false);
                        let control = has_control(cell).then(|| run_cell(cell, e, true));
                        (k, timed, control)
                    })
                    .collect::<Vec<_>>()
            });
            brackets[c].1.push(bracket);
            for &(k, run, control) in &values {
                let result = &mut results[c * executors.len() + k];
                println!(
                    "raw: {} | {} | round {round} | elapsed_ms {} collections {} pause_us {} max_pause_us {} live_words {} roots {} | control_ms {}",
                    cell.label(),
                    executor(result.executor),
                    run.elapsed_ms,
                    run.collections,
                    run.pause_us,
                    run.max_pause_us,
                    run.live_words,
                    run.roots,
                    control.map_or("-".to_string(), |x| x.elapsed_ms.to_string()),
                );
                result.runs.push(run);
                if let Some(control) = control {
                    result.control.push(control);
                }
            }
        }
    }
    if let Some(log_binary) = log_binary {
        let log_cli = Cli {
            manytalk: log_binary.to_path_buf(),
            image: cli.image.clone(),
        };
        std::fs::create_dir_all(scratch).expect("the log scratch directory");
        for (c, &cell) in cells.iter().enumerate() {
            for (k, &e) in executors.iter().enumerate() {
                if !ladder_runs_under(cell, e) {
                    continue;
                }
                let mut per_run = Vec::new();
                for r in 0..log_runs {
                    let file = scratch.join(format!("ladder-{c}-{k}-{r}.gclog"));
                    let _ = std::fs::remove_file(&file);
                    let doit = ladder_doit(cell, false);
                    let mut run = Doit::new(&log_cli.manytalk, &doit).0;
                    run.command()
                        .arg("run")
                        .arg("--reference")
                        .arg("--image")
                        .arg(&log_cli.image)
                        .args(cell.flags(e))
                        .arg("--eval")
                        .arg(&doit)
                        .env("MANYTALK_GC_LOG", &file);
                    let out = run.output().expect("gc-log manytalk");
                    assert!(
                        out.status.success(),
                        "the gc-log run failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                    let text = std::fs::read_to_string(&file).unwrap_or_default();
                    let _ = std::fs::remove_file(&file);
                    let records = parse_gc_log(&text);
                    for (n, x) in records.iter().enumerate() {
                        println!(
                            "log: {} | {} | run {r} | n {n} | pause_us {:.1} used_words {} copied_words {} to_top_words {} threshold_words {} cause {}",
                            cell.label(),
                            executor(e),
                            x.pause_ns / 1e3,
                            x.used_words,
                            x.copied_words,
                            x.to_top_words,
                            x.threshold_words,
                            x.cause
                        );
                    }
                    per_run.push(records);
                }
                let result = &mut results[c * executors.len() + k];
                result.log = summarize_log(
                    &per_run
                        .iter()
                        .map(|run| ladder_loop_records(cell, run).to_vec())
                        .collect::<Vec<_>>(),
                );
                result.log_runs = per_run;
            }
        }
    }
    // Rung 10's overlap pair runs under the reference executor alone.
    results.retain(|r| !r.runs.is_empty());
    (results, brackets, br)
}

/// Whether `cell` runs under `executor`: every cell does, but rung 10's overlap pair in the
/// doit's own frame, which runs under the reference executor alone (the integrator's ruling of
/// slice WS-P8.0e).
fn ladder_runs_under(cell: LadderCell, executor: Option<u32>) -> bool {
    !matches!(cell.form, LadderForm::Rung10 { forked: false, .. }) || executor.is_none()
}

/// The records of a `gc-log` run that the loop caused: for rung 10's retained heaps (slice
/// WS-P8.0e) those after the setup's requested collection, the heap's build and its collection
/// left out; for every other form the run's records as they are.
fn ladder_loop_records(cell: LadderCell, run: &[LogRecord]) -> &[LogRecord] {
    match cell.form {
        LadderForm::Rung10 { .. } => {
            let start = run
                .iter()
                .rposition(|x| x.cause == "requested")
                .map_or(0, |k| k + 1);
            &run[start..]
        }
        _ => run,
    }
}

fn median_of(runs: &[LadderRun], f: impl Fn(&LadderRun) -> f64) -> f64 {
    median(&mut runs.iter().map(f).collect::<Vec<_>>())
}

fn range_of(runs: &[LadderRun], f: impl Fn(&LadderRun) -> f64) -> (f64, f64) {
    let lo = runs.iter().map(&f).fold(f64::INFINITY, f64::min);
    let hi = runs.iter().map(&f).fold(f64::NEG_INFINITY, f64::max);
    (lo, hi)
}

/// Prints one grid's table: per cell and executor the medians over the runs and the spread.
fn ladder_table(grid: &str, results: &[LadderResult]) {
    println!(
        "\n**Grid {grid}: per cell and executor.** Elapsed, collections and time in pauses are \
         medians over the timed runs of the shipped binary (`RuntimeDiagnostics collections` around \
         the loop); pause per collection (min / median / p95 / max), threshold, words per \
         collection and live are from the separate runs of the measuring build `gc-log` (I.1). The \
         mutator's own time is derived: elapsed less pauses. Control (grid A only): the same loop \
         allocating one buffer before it, its elapsed.\n"
    );
    println!(
        "| sample | buffer, B | iterations | {} | allocated, MiB | executor | elapsed, ms (median, range) | control, ms | mutator's own, ms (derived) | collections | time in pauses, ms | pauses' share | mean pause, ms | pause, ms: min / median / p95 / max (gc-log; n, the most collections of its runs) | threshold after: first → last, MiB | carved between collections, MiB | live after: exact / to-space top, MiB |",
        if grid == "A" || grid == "A2" || grid == "A3" || grid == "A4" || grid == "A10" {
            "heap"
        } else {
            "fixed heap, MiB"
        }
    );
    println!("|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---|---|---:|---|");
    for r in results {
        let elapsed = median_of(&r.runs, |x| x.elapsed_ms);
        let (lo, hi) = range_of(&r.runs, |x| x.elapsed_ms);
        let collections = median_of(&r.runs, |x| x.collections);
        let pauses_ms = median_of(&r.runs, |x| x.pause_us) / 1e3;
        let control = median_of(&r.control, |x| x.elapsed_ms);
        let share = if elapsed > 0.0 {
            pauses_ms / elapsed * 100.0
        } else {
            f64::NAN
        };
        let mean = if collections > 0.0 {
            pauses_ms / collections
        } else {
            f64::NAN
        };
        let log = &r.log;
        println!(
            "| {} | {} | {} | {} | {} | {} | {} ({}–{}) | {} | {} | {} | {} | {} % | {} | {} / {} / {} / {} (n {}) | {} → {} | {} | {} / {} |",
            r.cell.sample(),
            r.cell.bytes,
            r.cell.iterations,
            r.cell
                .limit_mib
                .map_or("the heap rule".to_string(), |l| l.to_string()),
            f1(r.cell.allocated() as f64 / (1024.0 * 1024.0)),
            executor(r.executor),
            f1(elapsed),
            f1(lo),
            f1(hi),
            f1(control),
            f1(elapsed - pauses_ms),
            collections,
            f2(pauses_ms),
            f1(share),
            f2(mean),
            f2(log.pause_min_us / 1e3),
            f2(log.pause_median_us / 1e3),
            f2(log.pause_p95_us / 1e3),
            f2(log.pause_max_us / 1e3),
            log.collections,
            f1(log.threshold_first_mib),
            f1(log.threshold_last_mib),
            f1(log.allocated_between_mib),
            f2(log.copied_mib),
            f2(log.to_top_mib),
        );
    }
}

/// One `gc-log` collection of a loop, with the words carved since the collection before it.
struct LoopCollection {
    pause_ms: f64,
    copied_words: f64,
    carved_words: Option<f64>,
}

/// The collections the loop caused (`cause=full`) in every `gc-log` run of a result; the setup's
/// requested collection is left out, but read as the first one's predecessor for its carved words.
fn loop_collections(r: &LadderResult) -> Vec<LoopCollection> {
    let mut out = Vec::new();
    for run in &r.log_runs {
        for (k, x) in run.iter().enumerate() {
            if !x.full {
                continue;
            }
            out.push(LoopCollection {
                pause_ms: x.pause_ns / 1e6,
                copied_words: x.copied_words,
                carved_words: k.checked_sub(1).map(|p| x.used_words - run[p].to_top_words),
            });
        }
    }
    out
}

/// The value most collections copied (the lowest of equals): rung 2's survivors per collection.
fn mode_copied(collections: &[LoopCollection]) -> f64 {
    let mut counts: std::collections::BTreeMap<u64, usize> = Default::default();
    for c in collections {
        *counts.entry(c.copied_words as u64).or_default() += 1;
    }
    counts
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
        .map_or(f64::NAN, |(w, _)| *w as f64)
}

/// Rung 3's readings (ADR-031 H row 3, I.1; the brief of slice WS-P8.0b), per cell beside rung 2's
/// same cell and executor, from the shipped binary's timed runs and the `gc-log` runs: rung 3
/// against rung 2 (the mutator's own time's difference, derived); the pause against what survived,
/// collection by collection — the words exactly copied at a full window against rung 2's, the
/// brief's hand count (rung 2's words, the W − 1 further buffers and the W − 1 further slots) and
/// what remains, the pause per MiB survived and the window's own share of it per MiB and per
/// thousand buffers —; how often a buffer is copied (the window's volume against the volume carved
/// between collections, and the window's iterations times the collections per iteration).
fn rung3_tables(grid: &str, results: &[LadderResult]) {
    const MIB: f64 = 1024.0 * 1024.0;
    let heap = |c: &LadderCell| {
        c.limit_mib
            .map_or("the heap rule".to_string(), |l| format!("{l} MiB"))
    };
    let control = |r: &LadderResult| {
        results.iter().find(|x| {
            x.cell.form == LadderForm::Holder
                && x.cell.bytes == r.cell.bytes
                && x.cell.iterations == r.cell.iterations
                && x.cell.limit_mib == r.cell.limit_mib
                && x.executor == r.executor
        })
    };
    let rung3: Vec<(&LadderResult, &LadderResult, u64, u64)> = results
        .iter()
        .filter_map(|r| match r.cell.form {
            LadderForm::Survivors { slots, mib } => control(r).map(|c| (r, c, slots, mib)),
            _ => None,
        })
        .collect();
    if rung3.is_empty() {
        return;
    }
    println!(
        "\n**Grid {grid}: rung 3 against rung 2, cell by cell.** Medians of the timed runs of the \
         shipped binary; the difference of the mutator's own time (elapsed less pauses) is a derived \
         reading: the window's index arithmetic and the store spread over W slots, and whatever the \
         survivors cost the mutator after a collection.\n"
    );
    println!(
        "| buffer, B | iterations | heap | executor | window, MiB (slots) | collections: rung 2 / rung 3 | time in pauses, ms: rung 2 / rung 3 | mean pause, ms: rung 2 / rung 3 | mutator's own, ms: rung 2 / rung 3 | difference, ms (derived) | per iteration, µs (derived) |"
    );
    println!("|---:|---:|---|---|---|---|---|---|---|---:|---:|");
    let timed = |r: &LadderResult| {
        let elapsed = median_of(&r.runs, |x| x.elapsed_ms);
        let collections = median_of(&r.runs, |x| x.collections);
        let pauses = median_of(&r.runs, |x| x.pause_us) / 1e3;
        let mean = if collections > 0.0 {
            pauses / collections
        } else {
            f64::NAN
        };
        (collections, pauses, mean, elapsed - pauses)
    };
    for &(r, c, slots, mib) in &rung3 {
        let (c2, p2, m2, u2) = timed(c);
        let (c3, p3, m3, u3) = timed(r);
        println!(
            "| {} | {} | {} | {} | {mib} ({slots}) | {c2} / {c3} | {} / {} | {} / {} | {} / {} | {} | {} |",
            r.cell.bytes,
            r.cell.iterations,
            heap(&r.cell),
            executor(r.executor),
            f2(p2),
            f2(p3),
            f2(m2),
            f2(m3),
            f1(u2),
            f1(u3),
            format_args!("{:+.1}", u3 - u2),
            format_args!("{:+.3}", (u3 - u2) * 1e3 / r.cell.iterations as f64),
        );
    }
    println!(
        "\n**Grid {grid}: the pause against what survived** (`gc-log`, the loop's collections of \
         every log run, each apart). A collection at a full window copies the most words of its run \
         (W buffers live); `copied` is that count, exactly, and `rung 2` rung 2's same cell's count \
         (the value most of its collections copied). The brief's hand count adds the W − 1 further \
         buffers and the window's W − 1 further slots, `(W − 1) × (b + 1)` words for a buffer of b \
         words; `rest` is what remains (the doit's own objects, by the slice's hand count). A \
         collection below the full count copies `(W − k) × b` words fewer, k buffers live (before \
         the window filled). Pauses in ms over the full-window collections; per MiB survived the \
         median pause over the words copied; the window's share is rung 3's median pause less rung \
         2's, per MiB of the window's further words and per thousand of its further buffers.\n"
    );
    println!(
        "| buffer, B | heap | executor | window, MiB (slots) | loop collections (full window / before) | copied, words | rung 2, words | (W − 1) × (b + 1) | rest | below full, all ≡ (mod b) | pause at a full window, ms: min / median / max | rung 2's pause, ms (median) | ms per MiB survived | window's share, ms | its ms per MiB of window | its ms per 1 000 buffers |"
    );
    println!("|---:|---|---|---|---|---:|---:|---:|---:|---|---|---:|---:|---:|---:|---:|");
    for &(r, c, slots, mib) in &rung3 {
        let b = (ladder_object_bytes(r.cell.bytes) / 8) as f64;
        let all = loop_collections(r);
        let full_words = all.iter().map(|x| x.copied_words).fold(f64::NAN, f64::max);
        let full: Vec<&LoopCollection> = all
            .iter()
            .filter(|x| x.copied_words == full_words)
            .collect();
        let below = all.len() - full.len();
        let congruent = all
            .iter()
            .filter(|x| x.copied_words != full_words)
            .all(|x| ((full_words - x.copied_words) % b).abs() < 0.5);
        let control = loop_collections(c);
        let r2_words = mode_copied(&control);
        let formula = (slots - 1) as f64 * (b + 1.0);
        let mut pauses: Vec<f64> = full.iter().map(|x| x.pause_ms).collect();
        let pause = median(&mut pauses);
        let lo = pauses.first().copied().unwrap_or(f64::NAN);
        let hi = pauses.last().copied().unwrap_or(f64::NAN);
        let r2_pause = median(&mut control.iter().map(|x| x.pause_ms).collect::<Vec<_>>());
        let share = pause - r2_pause;
        let window_mib = formula * 8.0 / MIB;
        println!(
            "| {} | {} | {} | {mib} ({slots}) | {} ({} / {below}) | {} | {} | {} | {} | {} | {} / {} / {} | {} | {} | {} | {} | {} |",
            r.cell.bytes,
            heap(&r.cell),
            executor(r.executor),
            all.len(),
            full.len(),
            if full.is_empty() {
                "-".to_string()
            } else {
                format!("{full_words}")
            },
            r2_words,
            formula,
            if full.is_empty() {
                "-".to_string()
            } else {
                format!("{:+}", full_words - r2_words - formula)
            },
            if below == 0 {
                "-"
            } else if congruent {
                "yes"
            } else {
                "NO"
            },
            f2(lo),
            f2(pause),
            f2(hi),
            f2(r2_pause),
            f3(pause / (full_words * 8.0 / MIB)),
            f2(share),
            f3(share / window_mib),
            f3(share / ((slots - 1) as f64 / 1e3)),
        );
    }
    println!(
        "\n**Grid {grid}: how often a buffer is copied.** A buffer lives W iterations and is copied \
         by every collection inside them. By volume: the window's buffers (W × the buffer object's \
         bytes) over the words carved between two full-window collections (the median; chunk tails \
         included, so a slight underestimate); by count: W × the loop's collections (the timed runs' \
         median) per iteration. The threshold, first to last, is in the grid's table above.\n"
    );
    println!(
        "| buffer, B | heap | executor | window, MiB (slots) | window's buffers, MiB | carved between collections, MiB (median) | copies per buffer, by volume | collections (timed) | copies per buffer, by count |"
    );
    println!("|---:|---|---|---|---:|---:|---:|---:|---:|");
    for &(r, _, slots, mib) in &rung3 {
        let object = ladder_object_bytes(r.cell.bytes) as f64;
        let all = loop_collections(r);
        let full_words = all.iter().map(|x| x.copied_words).fold(f64::NAN, f64::max);
        let mut carved: Vec<f64> = all
            .iter()
            .filter(|x| x.copied_words == full_words)
            .filter_map(|x| x.carved_words)
            .map(|w| w * 8.0 / MIB)
            .collect();
        let carved = median(&mut carved);
        let window = slots as f64 * object / MIB;
        let collections = median_of(&r.runs, |x| x.collections);
        println!(
            "| {} | {} | {} | {mib} ({slots}) | {} | {} | {} | {collections} | {} |",
            r.cell.bytes,
            heap(&r.cell),
            executor(r.executor),
            f2(window),
            f2(carved),
            f2(window / carved),
            f2(slots as f64 * collections / r.cell.iterations as f64),
        );
    }
}

/// Rung 4's readings (ADR-031 H row 4, I.1; the brief of slice WS-P8.0c), per cell beside rung 1's
/// same cell and executor in the same round, from the shipped binary's timed runs and the `gc-log`
/// runs: collections, time in pauses, the mean pause and the mutator's own time of rung 1, 4a and
/// 4b; the derived differences, labelled so — 4a less rung 1 (the closure and the frame's
/// temporaries in the heap) and 4b less 4a (the per-iteration `Context`) —, in ms and µs per
/// iteration; and the copy: every loop collection's words exactly copied (`gc-log`), each
/// distinct count with how many collections copied it, against rung 1's (the value most of its
/// collections copied), the difference to set beside the slice's hand count.
fn rung4_tables(grid: &str, results: &[LadderResult]) {
    let same = |r: &LadderResult, form: LadderForm| {
        results.iter().find(|x| {
            x.cell.form == form
                && x.cell.bytes == r.cell.bytes
                && x.cell.iterations == r.cell.iterations
                && x.cell.limit_mib == r.cell.limit_mib
                && x.executor == r.executor
        })
    };
    let triples: Vec<(&LadderResult, &LadderResult, &LadderResult)> = results
        .iter()
        .filter(|r| r.cell.form == LadderForm::Doit)
        .filter_map(|r| {
            Some((
                r,
                same(r, LadderForm::BlockInDoit)?,
                same(r, LadderForm::BlockInCallee)?,
            ))
        })
        .collect();
    if triples.is_empty() {
        return;
    }
    let heap = |c: &LadderCell| {
        c.limit_mib
            .map_or("the heap rule".to_string(), |l| format!("{l} MiB"))
    };
    let timed = |r: &LadderResult| {
        let elapsed = median_of(&r.runs, |x| x.elapsed_ms);
        let collections = median_of(&r.runs, |x| x.collections);
        let pauses = median_of(&r.runs, |x| x.pause_us) / 1e3;
        let mean = if collections > 0.0 {
            pauses / collections
        } else {
            f64::NAN
        };
        (collections, pauses, mean, elapsed - pauses)
    };
    println!(
        "\n**Grid {grid}: rung 4 against rung 1, cell by cell.** Medians of the timed runs of the \
         shipped binary, rung 1, 4a and 4b of a cell side by side in every round. The differences \
         of the mutator's own time (elapsed less pauses) are derived readings, labelled so: 4a less \
         rung 1 is the closure and the frame's temporaries in the heap, 4b less 4a the \
         per-iteration `Context`.\n"
    );
    println!(
        "| buffer, B | iterations | heap | executor | collections: 1 / 4a / 4b | time in pauses, ms: 1 / 4a / 4b | mean pause, ms: 1 / 4a / 4b | mutator's own, ms: 1 / 4a / 4b | 4a − 1, ms (µs/it), derived | 4b − 4a, ms (µs/it), derived |"
    );
    println!("|---:|---:|---|---|---|---|---|---|---:|---:|");
    for &(r1, a, b) in &triples {
        let (c1, p1, m1, u1) = timed(r1);
        let (ca, pa, ma, ua) = timed(a);
        let (cb, pb, mb, ub) = timed(b);
        let n = r1.cell.iterations as f64;
        println!(
            "| {} | {} | {} | {} | {c1} / {ca} / {cb} | {} / {} / {} | {} / {} / {} | {} / {} / {} | {:+.1} ({:+.3}) | {:+.1} ({:+.3}) |",
            r1.cell.bytes,
            r1.cell.iterations,
            heap(&r1.cell),
            executor(r1.executor),
            f2(p1),
            f2(pa),
            f2(pb),
            f2(m1),
            f2(ma),
            f2(mb),
            f1(u1),
            f1(ua),
            f1(ub),
            ua - u1,
            (ua - u1) * 1e3 / n,
            ub - ua,
            (ub - ua) * 1e3 / n,
        );
    }
    println!(
        "\n**Grid {grid}: the copy against rung 1's** (`gc-log`, the loop's collections of every \
         log run). Each distinct count of words exactly copied, with the number of collections \
         that copied it, and its difference from rung 1's same cell (the value most of rung 1's \
         collections copied); the slice's hand count says what the difference must be (the \
         doit's `Context`, `add`'s closure in 4b, what an iteration leaves alive at the \
         collection's point, the doit's own objects). The pause per collection beside it \
         (median, `gc-log`).\n"
    );
    println!(
        "| buffer, B | heap | executor | sample | loop collections | copied, words (collections) | rung 1, words | difference(s), words | pause, ms (median): sample / rung 1 |"
    );
    println!("|---:|---|---|---|---:|---|---:|---|---|");
    for &(r1, a, b) in &triples {
        let base = loop_collections(r1);
        let r1_words = mode_copied(&base);
        let r1_pause = median(&mut base.iter().map(|x| x.pause_ms).collect::<Vec<_>>());
        for r in [r1, a, b] {
            let all = loop_collections(r);
            let mut counts: std::collections::BTreeMap<u64, usize> = Default::default();
            for c in &all {
                *counts.entry(c.copied_words as u64).or_default() += 1;
            }
            let copied: Vec<String> = counts.iter().map(|(w, k)| format!("{w} ({k})")).collect();
            let differences: Vec<String> = counts
                .keys()
                .map(|w| format!("{:+}", *w as f64 - r1_words))
                .collect();
            let pause = median(&mut all.iter().map(|x| x.pause_ms).collect::<Vec<_>>());
            println!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} / {} |",
                r.cell.bytes,
                heap(&r.cell),
                executor(r.executor),
                r.cell.sample(),
                all.len(),
                if copied.is_empty() {
                    "-".to_string()
                } else {
                    copied.join(", ")
                },
                r1_words,
                if differences.is_empty() {
                    "-".to_string()
                } else {
                    differences.join(", ")
                },
                f2(pause),
                f2(r1_pause),
            );
        }
    }
}

/// The rung-10 sample of a result (slice WS-P8.0e): `(sample, mib, forked)`, or `None`.
fn rung10_of(cell: &LadderCell) -> Option<(Rung10, u64, bool)> {
    match cell.form {
        LadderForm::Rung10 {
            sample,
            mib,
            forked,
        } => Some((sample, mib, forked)),
        _ => None,
    }
}

/// One `gc-log` collection of rung 10's loop, as [`ladder_loop_records`] keeps it, with the
/// words carved since the record before it (the setup's requested collection for the first).
struct Rung10Collection {
    pause_ms: f64,
    copied_words: f64,
    carved_words: Option<f64>,
    threshold_words: f64,
}

/// The loop's collections of every `gc-log` run of a rung-10 result, run by run.
fn rung10_collections(r: &LadderResult) -> Vec<Vec<Rung10Collection>> {
    r.log_runs
        .iter()
        .map(|run| {
            let kept = ladder_loop_records(r.cell, run);
            let first = run.len() - kept.len();
            kept.iter()
                .enumerate()
                .map(|(k, x)| Rung10Collection {
                    pause_ms: x.pause_ns / 1e6,
                    copied_words: x.copied_words,
                    carved_words: (first + k)
                        .checked_sub(1)
                        .map(|p| x.used_words - run[p].to_top_words),
                    threshold_words: x.threshold_words,
                })
                .collect()
        })
        .collect()
}

/// Rung 10's readings (ADR-031 H row 10, I.1; the brief of slice WS-P8.0e), from the shipped
/// binary's timed runs and the `gc-log` runs, each churn cell beside its two controls of the same
/// round, heap and executor — rung 1, and the same retained heap left unchanged —: collections,
/// time in pauses, the mean and longest pause and the mutator's own time of the three, the
/// churn's cost to the mutator (rung 10 less the unchanged form) and the retained heap's (the
/// unchanged form less rung 1), derived and labelled so; the overlap pair against its forked
/// twins; the pause against what survives, collection by collection (the loop's collections
/// only, the heap's build and the setup's collection left out); and the copy, every loop
/// collection's words exactly copied against the unchanged form's and rung 1's, for the slice's
/// hand count.
fn rung10_tables(grid: &str, results: &[LadderResult]) {
    const MIB: f64 = 1024.0 * 1024.0;
    let churns: Vec<&LadderResult> = results
        .iter()
        .filter(|r| matches!(rung10_of(&r.cell), Some((Rung10::Churn, _, true))))
        .collect();
    if churns.is_empty() {
        return;
    }
    let find = |r: &LadderResult, sample: Rung10, mib: u64, forked: bool| {
        results.iter().find(|x| {
            rung10_of(&x.cell) == Some((sample, mib, forked))
                && x.cell.limit_mib == r.cell.limit_mib
                && x.executor == r.executor
        })
    };
    let heap = |c: &LadderCell| {
        c.limit_mib
            .map_or("the heap rule".to_string(), |l| format!("{l} MiB"))
    };
    let timed = |r: &LadderResult| {
        let elapsed = median_of(&r.runs, |x| x.elapsed_ms);
        let collections = median_of(&r.runs, |x| x.collections);
        let pauses = median_of(&r.runs, |x| x.pause_us) / 1e3;
        let max = median_of(&r.runs, |x| x.max_pause_us) / 1e3;
        let mean = if collections > 0.0 {
            pauses / collections
        } else {
            f64::NAN
        };
        (elapsed, collections, pauses, mean, max, elapsed - pauses)
    };
    println!(
        "\n**Grid {grid}: rung 10 against both controls, cell by cell.** Medians of the timed runs \
         of the shipped binary, rung 1 (b), the retained heap left unchanged (u) and rung 10 (c) \
         side by side in every round, all forked. The longest pause is the median over the runs of \
         each run's longest. Derived, labelled so: the churn's cost to the mutator, c − u, and the \
         retained heap's, u − b (the mutator's own time, elapsed less pauses). Replaced: the share \
         of the retained heap's Arrays the churn replaces over the run (iterations ÷ pages × 1 000).\n"
    );
    println!(
        "| heap | executor | retained, MiB (pages) | replaced | collections: b / u / c | time in pauses, ms: b / u / c | pauses' share: b / u / c | mean pause, ms: b / u / c | longest pause, ms: b / u / c | mutator's own, ms: b / u / c | c − u, ms (µs/it), derived | u − b, ms (µs/it), derived |"
    );
    println!("|---|---|---|---:|---|---|---|---|---|---|---:|---:|");
    for &c in &churns {
        let Some((_, mib, _)) = rung10_of(&c.cell) else {
            continue;
        };
        let (Some(b), Some(u)) = (
            find(c, Rung10::Base, 0, true),
            find(c, Rung10::Unchanged, mib, true),
        ) else {
            continue;
        };
        let pages = ladder_retained_pages(mib);
        let n = c.cell.iterations as f64;
        let (eb, cb, pb, mb, xb, ub) = timed(b);
        let (eu, cu, pu, mu, xu, uu) = timed(u);
        let (ec, cc, pc, mc, xc, uc) = timed(c);
        println!(
            "| {} | {} | {mib} ({pages}) | {} | {cb} / {cu} / {cc} | {} / {} / {} | {} / {} / {} % | {} / {} / {} | {} / {} / {} | {} / {} / {} | {:+.1} ({:+.3}) | {:+.1} ({:+.3}) |",
            heap(&c.cell),
            executor(c.executor),
            f2(n / (pages * 1_000) as f64),
            f2(pb),
            f2(pu),
            f2(pc),
            f1(pb / eb * 100.0),
            f1(pu / eu * 100.0),
            f1(pc / ec * 100.0),
            f2(mb),
            f2(mu),
            f2(mc),
            f2(xb),
            f2(xu),
            f2(xc),
            f1(ub),
            f1(uu),
            f1(uc),
            uc - uu,
            (uc - uu) * 1e3 / n,
            uu - ub,
            (uu - ub) * 1e3 / n,
        );
    }
    // The overlap pair (the integrator's ruling): in the doit's frame against its forked twins.
    let overlap: Vec<&LadderResult> = results
        .iter()
        .filter(|r| matches!(rung10_of(&r.cell), Some((_, _, false))))
        .collect();
    if !overlap.is_empty() {
        println!(
            "\n**Grid {grid}: the overlap pair, in the doit's frame against forked**, the same rounds \
             (medians of the timed runs; the brief's text as written runs inside `run`'s budget at \
             128 MiB).\n"
        );
        println!(
            "| sample | heap | executor | elapsed, ms: doit / forked | collections: doit / forked | time in pauses, ms: doit / forked | mutator's own, ms: doit / forked | doit − forked, ms (derived) |"
        );
        println!("|---|---|---|---|---|---|---|---:|");
        for &o in &overlap {
            let Some((sample, mib, _)) = rung10_of(&o.cell) else {
                continue;
            };
            let Some(f) = find(o, sample, mib, true) else {
                continue;
            };
            let (eo, co, po, _, _, uo) = timed(o);
            let (ef, cf, pf, _, _, uf) = timed(f);
            println!(
                "| {} | {} | {} | {} / {} | {co} / {cf} | {} / {} | {} / {} | {:+.1} |",
                o.cell.sample(),
                heap(&o.cell),
                executor(o.executor),
                f1(eo),
                f1(ef),
                f2(po),
                f2(pf),
                f1(uo),
                f1(uf),
                uo - uf,
            );
        }
    }
    println!(
        "\n**Grid {grid}: the pause against what survives** (`gc-log`, the loop's collections of \
         every log run: those after the setup's requested collection; rung 1 has none). Per \
         collection the words exactly copied are what survived it; live, MiB, is that count. The \
         pause per MiB live is each collection's pause over its live MiB (the median); above rung \
         1, the median pause less rung 1's over the live words less rung 1's, as grid C read it. \
         Time in pauses and its share are the timed runs' medians; the threshold after the loop's \
         first and last collection, and the words carved between two loop collections (the \
         median; the first counted from the setup's collection), from the log runs.\n"
    );
    println!(
        "| sample | heap | executor | loop collections (log runs) | copied, words: min / max | live, MiB | pause, ms: min / median / max | ms per MiB live | above rung 1: ms per MiB | time in pauses, ms (share) | threshold after: first → last, MiB | carved between, MiB |"
    );
    println!("|---|---|---|---:|---|---:|---|---:|---:|---|---|---:|");
    let rows: Vec<&LadderResult> = results
        .iter()
        .filter(|r| rung10_of(&r.cell).is_some())
        .collect();
    for &r in &rows {
        let Some((_, _, forked)) = rung10_of(&r.cell) else {
            continue;
        };
        let runs = rung10_collections(r);
        let all: Vec<&Rung10Collection> = runs.iter().flatten().collect();
        let lo = all.iter().map(|x| x.copied_words).fold(f64::NAN, f64::min);
        let hi = all.iter().map(|x| x.copied_words).fold(f64::NAN, f64::max);
        let mut pauses: Vec<f64> = all.iter().map(|x| x.pause_ms).collect();
        let pause = median(&mut pauses);
        let mut per_mib: Vec<f64> = all
            .iter()
            .map(|x| x.pause_ms / (x.copied_words * 8.0 / MIB))
            .collect();
        let per_mib = median(&mut per_mib);
        let base = if forked {
            find(r, Rung10::Base, 0, true)
        } else {
            None
        };
        let above = base.map_or(f64::NAN, |b| {
            let bc: Vec<Rung10Collection> = rung10_collections(b).into_iter().flatten().collect();
            let bp = median(&mut bc.iter().map(|x| x.pause_ms).collect::<Vec<_>>());
            let bw = median(&mut bc.iter().map(|x| x.copied_words).collect::<Vec<_>>());
            let w = median(&mut all.iter().map(|x| x.copied_words).collect::<Vec<_>>());
            (pause - bp) / ((w - bw) * 8.0 / MIB)
        });
        let (elapsed, _, pauses_ms, _, _, _) = timed(r);
        let first = median(
            &mut runs
                .iter()
                .filter_map(|x| x.first().map(|c| c.threshold_words * 8.0 / MIB))
                .collect::<Vec<_>>(),
        );
        let last = median(
            &mut runs
                .iter()
                .filter_map(|x| x.last().map(|c| c.threshold_words * 8.0 / MIB))
                .collect::<Vec<_>>(),
        );
        let mut carved: Vec<f64> = all
            .iter()
            .filter_map(|x| x.carved_words)
            .map(|w| w * 8.0 / MIB)
            .collect();
        println!(
            "| {} | {} | {} | {} | {} / {} | {} | {} / {} / {} | {} | {} | {} ({} %) | {} → {} | {} |",
            r.cell.sample(),
            heap(&r.cell),
            executor(r.executor),
            all.len(),
            // A cell without a loop collection (a held heap larger than the run): `-`.
            if all.is_empty() {
                "-".to_string()
            } else {
                lo.to_string()
            },
            if all.is_empty() {
                "-".to_string()
            } else {
                hi.to_string()
            },
            f1(hi * 8.0 / MIB),
            f2(pauses.first().copied().unwrap_or(f64::NAN)),
            f2(pause),
            f2(pauses.last().copied().unwrap_or(f64::NAN)),
            f3(per_mib),
            f3(above),
            f2(pauses_ms),
            f1(pauses_ms / elapsed * 100.0),
            f1(first),
            f1(last),
            f1(median(&mut carved)),
        );
    }
    println!(
        "\n**Grid {grid}: the copy against the controls'** (`gc-log`, the loop's collections of every \
         log run). Each distinct count of words exactly copied, with the number of collections \
         that copied it; its difference from the unchanged form's same cell (the value most of its \
         loop collections copied) and, for the unchanged form, from rung 1's; the retained heap's \
         own words, P pages of 1 000 Arrays of 16 slots and the `pages` Array, P × (1 002 + 18 \
         000) + P + 2, beside it. The slice's hand count says what each difference must be.\n"
    );
    println!(
        "| sample | heap | executor | copied, words (collections) | against | its words | difference(s), words | retained heap's words |"
    );
    println!("|---|---|---|---|---|---:|---|---:|");
    let mode = |r: &LadderResult| {
        let mut counts: std::collections::BTreeMap<u64, usize> = Default::default();
        for x in rung10_collections(r).iter().flatten() {
            *counts.entry(x.copied_words as u64).or_default() += 1;
        }
        let m = counts
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
            .map_or(f64::NAN, |(w, _)| *w as f64);
        (counts, m)
    };
    for &r in &rows {
        let Some((sample, mib, forked)) = rung10_of(&r.cell) else {
            continue;
        };
        let against = match sample {
            Rung10::Churn => find(r, Rung10::Unchanged, mib, forked),
            Rung10::Unchanged if forked => find(r, Rung10::Base, 0, true),
            _ => None,
        };
        let (counts, _) = mode(r);
        let copied: Vec<String> = counts.iter().map(|(w, k)| format!("{w} ({k})")).collect();
        let (name, words) = against.map_or(("-".to_string(), f64::NAN), |a| {
            (a.cell.sample(), mode(a).1)
        });
        let differences: Vec<String> = counts
            .keys()
            .map(|w| format!("{:+}", *w as f64 - words))
            .collect();
        let pages = ladder_retained_pages(mib);
        // A control with no loop collection (rung 1 at a held 2 GiB or 4 GiB) has no count to
        // compare with: `-`.
        println!(
            "| {} | {} | {} | {} | {name} | {} | {} | {} |",
            r.cell.sample(),
            heap(&r.cell),
            executor(r.executor),
            if copied.is_empty() {
                "-".to_string()
            } else {
                copied.join(", ")
            },
            if words.is_nan() {
                "-".to_string()
            } else {
                words.to_string()
            },
            if words.is_nan() || differences.is_empty() {
                "-".to_string()
            } else {
                differences.join(", ")
            },
            if mib == 0 {
                "-".to_string()
            } else {
                (pages * (1_002 + 18_000) + pages + 2).to_string()
            },
        );
    }
}

/// Rung 10's disassembly check (ADR-031 H row 10, G.2's check as rung 10 needs it; the brief of
/// slice WS-P8.0e), on the doit `manytalk run` compiles. Forked (the runnable form): the doit
/// creates one block and sends it to `Task execute:`, and the checks below read that block's
/// bytecode; in the doit's frame (the overlap pair) the method's. In the code read: no
/// `createBlock` (every loop inlined), no `pushThisContext` and no outer-temporary access (no frame
/// materialised: its temporaries are stack slots), no store to a receiver variable or a global;
/// the sample's loop — the last backward jump, after the setup's two loops — sends `#at:put:`
/// once (the buffer's byte) or, in rung 10, twice: first the churn's into a page, whose primitive
/// (`basicAtPut` on an `Array`) is the one heap reference store of the iteration, then the
/// buffer's; `\\` and `//` are special sends. Prints the code read and panics when any of it does
/// not hold.
fn rung10_disassembly_check(sample: Rung10, forked: bool) {
    use mt_bytecode::{Instruction, Literal, disassemble_code};
    use mt_compiler::{ClassContext, PermissiveGlobals, compile_doit_source};
    let cell = LadderCell {
        bytes: LADDER_RUNG10_BYTES,
        iterations: 20_000,
        limit_mib: None,
        form: LadderForm::Rung10 {
            sample,
            mib: if sample == Rung10::Base { 0 } else { 128 },
            forked,
        },
    };
    let source = ladder_doit(cell, false);
    let method = compile_doit_source(
        &source,
        &ClassContext::new("Object", &[], &[], false),
        &PermissiveGlobals,
    )
    .expect("rung 10's doit compiles");
    let whole = mt_compiler::disassemble_method(&method);
    let (bytecodes, literals, temps) = if forked {
        let doit = Instruction::decode_all(&method.bytecodes).expect("the doit's bytecode decodes");
        let creates = doit
            .iter()
            .filter(|(_, i)| matches!(i, Instruction::CreateBlock { .. }))
            .count();
        assert!(
            creates == 1 && method.blocks().len() == 1 && whole.contains("; #execute:"),
            "rung 10, forked: the doit creates one block and sends `execute:`:\n{whole}"
        );
        let block = method.blocks()[0];
        (&block.bytecodes, &block.literals, &block.temps)
    } else {
        assert!(
            method.blocks().is_empty(),
            "rung 10 in the doit's frame: no block:\n{whole}"
        );
        (&method.bytecodes, &method.literals, &method.temps)
    };
    let text = disassemble_code(bytecodes, literals, temps);
    let code = Instruction::decode_all(bytecodes).expect("the code decodes");
    for (pc, i) in &code {
        match i {
            Instruction::CreateBlock { .. } => panic!("rung 10: a block closure at {pc}:\n{text}"),
            Instruction::PushThisContext => panic!("rung 10: thisContext at {pc}:\n{text}"),
            Instruction::PushOuterTemporary { .. }
            | Instruction::StoreOuterTemporary { .. }
            | Instruction::PopStoreOuterTemporary { .. } => {
                panic!("rung 10: an outer temporary at {pc}:\n{text}")
            }
            Instruction::StoreReceiverVariable(_)
            | Instruction::PopStoreReceiverVariable(_)
            | Instruction::StoreGlobal(_)
            | Instruction::PopStoreGlobal(_) => {
                panic!("rung 10: a reference store into the heap by a bytecode at {pc}:\n{text}")
            }
            _ => {}
        }
    }
    assert!(
        !text.contains("#to:do:"),
        "rung 10: a real send of to:do:\n{text}"
    );
    // The sample's loop: the last backward jump's range.
    let (start, end) = code
        .iter()
        .enumerate()
        .rev()
        .find_map(|(k, (pc, i))| match i {
            Instruction::JumpBackward(d) => {
                let next = code.get(k + 1).map_or(bytecodes.len(), |n| n.0);
                Some((next - usize::from(*d), *pc))
            }
            _ => None,
        })
        .expect("rung 10: a loop");
    let selector = |i: &Instruction| -> Option<String> {
        match i {
            Instruction::Send { selector, .. } => match literals.get(usize::from(*selector)) {
                Some(Literal::Symbol(s)) => Some(s.clone()),
                _ => None,
            },
            Instruction::SendSpecial(s) => Some(format!("special {}", s.selector())),
            _ => None,
        }
    };
    let sends: Vec<String> = code
        .iter()
        .filter(|(pc, _)| (start..end).contains(pc))
        .filter_map(|(_, i)| selector(i))
        .collect();
    let wanted: &[&str] = match sample {
        Rung10::Churn => &[
            "new:",
            "special \\\\",
            "special //",
            "special +",
            "at:",
            "special \\\\",
            "special +",
            "basicNew:",
            "at:put:",
            "bitAnd:",
            "at:put:",
            "at:",
            "special +",
            "special +",
        ],
        _ => &[
            "new:",
            "bitAnd:",
            "at:put:",
            "at:",
            "special +",
            "special +",
        ],
    };
    let sends_loop: Vec<&str> = sends
        .iter()
        .map(String::as_str)
        .filter(|s| *s != "special <=")
        .collect();
    assert_eq!(
        sends_loop, wanted,
        "rung 10's loop ({start}..{end}): its sends in order:\n{text}"
    );
    println!(
        "Rung 10's disassembly check ({}; {} × {} iterations at {} MiB; `run --eval` compiles it the same way): the code read is {}; no `createBlock`, no `pushThisContext`, no outer-temporary access, no store to a receiver variable or a global; the loop (pcs {start} to {end}, the last backward jump) sends {:?}.",
        cell.sample(),
        cell.bytes,
        cell.iterations,
        if sample == Rung10::Base { 0 } else { 128 },
        if forked {
            "the forked `Task`'s block"
        } else {
            "the doit's method"
        },
        sends_loop
    );
    println!("\n```text\n{text}```");
}

/// G.2's disassembly check (ADR-031), for rung 1's doit (`LadderForm::Doit`) or rung 2's
/// (`LadderForm::Holder`, H row 2): the sample's doit compiled as `manytalk run` compiles it — the
/// loop inlined (no `createBlock` and no `to:do:` send), no context ever materialised
/// (`pushThisContext` absent and no outer-temporary access, so the frame's temporaries stay on the
/// stack, `Process::temp_location`), no reference store into the heap by a bytecode (none of the
/// receiver-variable, outer-temporary or global stores): rung 1's `at:put:` is a send to
/// `ByteBuffer`'s primitive writing a byte, and rung 2's one heap reference store is the `at:put:`
/// send to its holder, whose primitive (`basicAtPut`) stores the buffer — the doit's `at:put:`
/// sends are counted (rung 1: one; rung 2: two in the loop and the teardown's). Prints the
/// disassembly and panics when any of it does not hold.
fn ladder_disassembly_check(form: LadderForm) {
    use mt_bytecode::Instruction;
    use mt_compiler::{ClassContext, PermissiveGlobals, compile_doit_source, disassemble_method};
    let cell = LadderCell {
        bytes: 32,
        iterations: 20_000,
        limit_mib: None,
        form,
    };
    let source = ladder_doit(cell, false);
    let method = compile_doit_source(
        &source,
        &ClassContext::new("Object", &[], &[], false),
        &PermissiveGlobals,
    )
    .expect("the sample's doit compiles");
    let text = disassemble_method(&method);
    let code = Instruction::decode_all(&method.bytecodes).expect("the doit's bytecode decodes");
    let mut stores_temps = 0usize;
    for (pc, i) in &code {
        match i {
            Instruction::CreateBlock { .. } => panic!("G.2: a block closure at {pc}:\n{text}"),
            Instruction::PushThisContext => panic!("G.2: thisContext at {pc}:\n{text}"),
            Instruction::PushOuterTemporary { .. }
            | Instruction::StoreOuterTemporary { .. }
            | Instruction::PopStoreOuterTemporary { .. } => {
                panic!("G.2: an outer temporary (a captured cell) at {pc}:\n{text}")
            }
            Instruction::StoreReceiverVariable(_)
            | Instruction::PopStoreReceiverVariable(_)
            | Instruction::StoreGlobal(_)
            | Instruction::PopStoreGlobal(_) => {
                panic!("G.2: a reference store into the heap at {pc}:\n{text}")
            }
            Instruction::PopStoreTemporary(_) | Instruction::PopBindTemporary(_) => {
                stores_temps += 1;
            }
            _ => {}
        }
    }
    assert!(
        method.blocks().is_empty(),
        "G.2: the method carries a block:\n{text}"
    );
    assert!(
        !text.contains("#to:do:"),
        "G.2: a real send of to:do: (the loop not inlined):\n{text}"
    );
    let at_puts = text
        .lines()
        .filter(|l| l.contains(" send ") && l.trim_end().ends_with("; #at:put:"))
        .count();
    let wanted = match form {
        LadderForm::Holder => 3,
        // Rung 3: the window's in the loop and the buffer's; its teardown stores `nil` into the
        // temporary `window`, no send.
        LadderForm::Survivors { .. } => 2,
        _ => 1,
    };
    assert_eq!(
        at_puts, wanted,
        "the doit's `at:put:` sends (rung 2: the holder's in the loop and the teardown's, and the \
         buffer's; rung 3: the window's and the buffer's):\n{text}"
    );
    // Rung 3's index arithmetic, `(i \\ W) + 1`, is two special sends on SmallIntegers, which the
    // interpreter answers without a frame (`special_fast_path`), never a real send of `\\`.
    if let LadderForm::Survivors { .. } = form {
        let modulo: Vec<&str> = text
            .lines()
            .filter(|l| l.trim_end().ends_with("; #\\\\"))
            .collect();
        assert!(
            modulo.len() == 1 && modulo[0].contains(" sendSpecial "),
            "rung 3: `\\\\` is one special send:\n{text}"
        );
    }
    println!(
        "G.2's disassembly check of the doit ({}; the sample of {} bytes × {} iterations; `run --eval` compiles it the same way): no `createBlock`, no `pushThisContext`, no outer-temporary access, no store to a receiver variable or a global; every store ({stores_temps}) a stack temporary (`popStoreTemporary` or `popBindTemporary`); no `to:do:` send: the loop is inlined and its frame's temporaries are stack slots (`Process::temp_location`); {at_puts} `at:put:` send(s).",
        cell.sample(),
        cell.bytes,
        cell.iterations
    );
    println!("\n```text\n{text}```");
}

/// Rung 4's disassembly check (ADR-031 H row 4; the brief of slice WS-P8.0c, as G.2's but for what
/// rung 4 must have), on the doit `manytalk run` compiles: the loop inlined (no `to:do:` send, one
/// backward jump); form 4a — one `createBlock` in the doit's code, inside the loop, its block
/// reading `checksum` and `buffer` one scope out and storing `checksum` there
/// (`storeOuterTemporary 1`), and a real `value` send in the loop —; form 4b — one `createBlock`
/// before the loop (`add`) and a real `value:` send in it, `add`'s block creating the inner block
/// (one `createBlock`) and sending it `value`, the inner block reading `b` one scope out and
/// `checksum` two, storing `checksum` two scopes out. That the frames are materialised as the
/// brief says is the census's to show: the `Context`s it counts, one for the loop in 4a, one for
/// the loop and one an iteration in 4b (`blocks.rs`, "Materialisation rules": a frame is
/// materialised when a block is created in it). Prints the disassembly and panics when any of it
/// does not hold.
fn rung4_disassembly_check(form: LadderForm) {
    use mt_bytecode::Instruction;
    use mt_compiler::{ClassContext, PermissiveGlobals, compile_doit_source, disassemble_method};
    let cell = LadderCell {
        bytes: 32,
        iterations: 20_000,
        limit_mib: None,
        form,
    };
    let source = ladder_doit(cell, false);
    let method = compile_doit_source(
        &source,
        &ClassContext::new("Object", &[], &[], false),
        &PermissiveGlobals,
    )
    .expect("rung 4's doit compiles");
    let text = disassemble_method(&method);
    assert!(
        !text.contains("#to:do:"),
        "rung 4: a real send of to:do: (the loop not inlined):\n{text}"
    );
    let code = Instruction::decode_all(&method.bytecodes).expect("the doit's bytecode decodes");
    // The loop: from its backward jump's target to the jump.
    let backward: Vec<(usize, usize)> = code
        .iter()
        .enumerate()
        .filter_map(|(k, (pc, i))| match i {
            Instruction::JumpBackward(d) => {
                let next = code.get(k + 1).map_or(method.bytecodes.len(), |n| n.0);
                Some((next - usize::from(*d), *pc))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        backward.len(),
        1,
        "rung 4: one loop, one backward jump:\n{text}"
    );
    let (start, end) = backward[0];
    let creates: Vec<usize> = code
        .iter()
        .filter(|(_, i)| matches!(i, Instruction::CreateBlock { .. }))
        .map(|(pc, _)| *pc)
        .collect();
    let blocks = method.blocks();
    let decode = |b: &mt_bytecode::CompiledBlock| {
        Instruction::decode_all(&b.bytecodes)
            .expect("a block's bytecode decodes")
            .into_iter()
            .map(|(_, i)| i)
            .collect::<Vec<_>>()
    };
    let in_loop = |selector: &str| {
        text.lines().any(|l| {
            l.trim_end().ends_with(&format!("; #{selector}"))
                && l.contains(" send ")
                && l.split_whitespace()
                    .next()
                    .and_then(|pc| pc.parse::<usize>().ok())
                    .is_some_and(|pc| (start..end).contains(&pc))
        })
    };
    match form {
        LadderForm::BlockInDoit => {
            assert!(
                creates.len() == 1 && (start..end).contains(&creates[0]),
                "rung 4a: one createBlock, inside the loop ({start}..{end}):\n{text}"
            );
            assert!(
                in_loop("value"),
                "rung 4a: a real `value` send in the loop:\n{text}"
            );
            assert_eq!(blocks.len(), 1, "rung 4a: one block:\n{text}");
            let b = decode(blocks[0]);
            let reads = b
                .iter()
                .filter(|i| matches!(i, Instruction::PushOuterTemporary { level: 1, .. }))
                .count();
            let stores = b
                .iter()
                .filter(|i| matches!(i, Instruction::StoreOuterTemporary { level: 1, .. }))
                .count();
            assert!(
                reads == 2 && stores == 1,
                "rung 4a: the block reads `checksum` and `buffer` one scope out and stores \
                 `checksum` there:\n{text}"
            );
        }
        LadderForm::BlockInCallee => {
            assert!(
                creates.len() == 1 && creates[0] < start,
                "rung 4b: one createBlock in the doit, before the loop (`add`):\n{text}"
            );
            assert!(
                in_loop("value:"),
                "rung 4b: a real `value:` send in the loop:\n{text}"
            );
            assert_eq!(
                blocks.len(),
                2,
                "rung 4b: `add`'s block and the inner one:\n{text}"
            );
            let add = decode(blocks[0]);
            assert!(
                add.iter()
                    .filter(|i| matches!(i, Instruction::CreateBlock { .. }))
                    .count()
                    == 1
                    && add
                        .iter()
                        .any(|i| matches!(i, Instruction::Send { arity: 0, .. })),
                "rung 4b: `add`'s block creates the inner block and sends it `value`:\n{text}"
            );
            let inner = decode(blocks[1]);
            let reads: Vec<u16> = inner
                .iter()
                .filter_map(|i| match i {
                    Instruction::PushOuterTemporary { level, .. } => Some(*level),
                    _ => None,
                })
                .collect();
            assert!(
                reads.contains(&1)
                    && reads.contains(&2)
                    && inner
                        .iter()
                        .any(|i| matches!(i, Instruction::StoreOuterTemporary { level: 2, .. })),
                "rung 4b: the inner block reads `b` one scope out and `checksum` two, and \
                 stores `checksum` two out:\n{text}"
            );
        }
        _ => panic!("rung 4's check takes 4a or 4b"),
    }
    println!(
        "Rung 4's disassembly check of the doit ({}; the sample of {} bytes × {} iterations; `run --eval` compiles it the same way): no `to:do:` send, one backward jump (the loop, pcs {start} to {end}); createBlock at {:?}; the block(s) and their outer accesses as the brief's form has them. The frames' materialisation is the census's to show (its `Context`s).",
        cell.sample(),
        cell.bytes,
        cell.iterations,
        creates
    );
    println!("\n```text\n{text}```");
}

// ------------------------------------------------------------------------------------------
// The census over the ladder's samples (ADR-031 I.2, J.1, E step 3; slice WS-P8.1a)
// ------------------------------------------------------------------------------------------

/// One census report's counters ([`mt_heap`]'s `gc_census` format): the `totals` fields under
/// their names, every `load`, `store`, `unit` and (since slice WS-P8.0c) `alloc` line's count under
/// its text without the count, and since slice WS-P8.0e the named `cstore` and `calloc` lines.
fn parse_census(text: &str) -> std::collections::BTreeMap<String, f64> {
    let mut counts = std::collections::BTreeMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.get(1) {
            Some(&"totals") => {
                for f in &fields[2..] {
                    if let Some((k, v)) = f.split_once('=') {
                        counts.insert(k.to_string(), v.parse().unwrap_or(f64::NAN));
                    }
                }
            }
            // Since slice WS-P8.0e also the named lines (`cstore`, `calloc`; slice WS-P8.0d), whose
            // keys begin with their own word, for rung 10's table.
            Some(&("load" | "store" | "unit" | "alloc" | "cstore" | "calloc")) => {
                if let Some((n, rest)) = fields.split_last()
                    && let Some(n) = n.strip_prefix("n=").and_then(|v| v.parse::<f64>().ok())
                {
                    *counts.entry(rest[1..].join(" ")).or_insert(0.0) += n;
                }
            }
            _ => {}
        }
    }
    counts
}

/// A sample's census: the loop's own counts, the run at the cell's iterations less the same run at
/// none, which removes the session's start, the doit's compilation and the sample's setup (a
/// retained heap, a holder), every count an exact difference. The escape into a shared cell cannot
/// run at none (its reader answers the cell's initial `0`, which its check sends `at:` to), so its
/// difference is against one iteration and covers one iteration fewer ([`CensusRow::span`]); so is
/// rung 4's (slice WS-P8.0c), whose form 4a materialises the doit's frame at its first iteration.
struct CensusRow {
    cell: LadderCell,
    executor: Option<u32>,
    loop_counts: std::collections::BTreeMap<String, f64>,
    /// The iterations the difference covers.
    span: u64,
}

impl CensusRow {
    fn get(&self, key: &str) -> f64 {
        self.loop_counts.get(key).copied().unwrap_or(0.0)
    }

    fn per_iteration(&self, key: &str) -> f64 {
        self.get(key) / self.span as f64
    }

    /// The counts of the cell's whole loop: per iteration times its iterations.
    fn whole_loop(&self, count: f64) -> f64 {
        count / self.span as f64 * self.cell.iterations as f64
    }

    /// The counts of the lines whose text begins with `prefix`, summed.
    fn sum(&self, prefix: &str, filter: impl Fn(&str) -> bool) -> f64 {
        self.loop_counts
            .iter()
            .filter(|(k, _)| k.starts_with(prefix) && filter(k))
            .map(|(_, v)| v)
            .sum()
    }
}

/// Runs the census binary on `cell` under `executor` at `iterations`: its report's counters.
fn census_run(
    census: &Path,
    image: &Path,
    cell: LadderCell,
    executor: Option<u32>,
    iterations: u64,
    file: &Path,
) -> std::collections::BTreeMap<String, f64> {
    let cell = LadderCell { iterations, ..cell };
    let doit = ladder_doit(cell, false);
    let _ = std::fs::remove_file(file);
    let mut run = Doit::new(census, &doit).0;
    run.command()
        .arg("run")
        .arg("--reference")
        .arg("--image")
        .arg(image)
        .args(cell.flags(executor))
        .arg("--eval")
        .arg(&doit)
        .env("MANYTALK_GC_CENSUS", file);
    let out = run.output().expect("gc-census manytalk");
    assert!(
        out.status.success(),
        "the gc-census run failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    parse_census(&text)
}

/// The census of every cell and executor (untimed: no quiet machine needed, never inside a hold).
fn census_measure(
    census: &Path,
    image: &Path,
    cells: &[LadderCell],
    executors: &[Option<u32>],
    scratch: &Path,
) -> Vec<CensusRow> {
    std::fs::create_dir_all(scratch).expect("the census scratch directory");
    let file = scratch.join("census.txt");
    let mut rows = Vec::new();
    for &cell in cells {
        for &e in executors.iter().filter(|e| ladder_runs_under(cell, **e)) {
            // The escape into a shared cell cannot run at none; rung 4's forms run their base at
            // one iteration, so that 4a's frame is materialised (at its first iteration) in both
            // runs and the difference is the steady loop's alone (slice WS-P8.0c).
            let base = u64::from(matches!(
                cell.form,
                LadderForm::SharedCell | LadderForm::BlockInDoit | LadderForm::BlockInCallee
            ));
            let full = census_run(census, image, cell, e, cell.iterations, &file);
            let none = census_run(census, image, cell, e, base, &file);
            let mut loop_counts = std::collections::BTreeMap::new();
            for k in full.keys().chain(none.keys()) {
                let d = full.get(k).copied().unwrap_or(0.0) - none.get(k).copied().unwrap_or(0.0);
                if d != 0.0 {
                    loop_counts.insert(k.clone(), d);
                }
            }
            for (k, v) in &loop_counts {
                println!("census: {} | {} | {k} | {v}", cell.label(), executor(e));
            }
            println!(
                "census: {} | {} | span | {}",
                cell.label(),
                executor(e),
                cell.iterations - base
            );
            rows.push(CensusRow {
                cell,
                executor: e,
                loop_counts,
                span: cell.iterations - base,
            });
        }
    }
    rows
}

/// The census tables of one grid: per sample the rates, the stores by kind and the loads by
/// holder, every count the loop's own per iteration and the rates per step.
fn census_tables(grid: &str, rows: &[CensusRow]) {
    println!(
        "\n**Grid {grid}: the census per sample (counts only, the loop's own: the run less the same \
         run at 0 iterations), per iteration and per step.** Stores: of an oop slot, those a \
         barrier sees (initialising ones apart); loads: of an oop slot, references (`nil` \
         included) among them; units: byte and word accesses.\n"
    );
    println!(
        "| sample | buffer, B | iterations | heap | executor | steps/it | stores/it (ref) | initialising/it | loads/it (ref) | units/it | objects/it | words/it | stores/step | loads/step | objects/step |"
    );
    println!("|---|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for r in rows {
        let steps = r.get("steps");
        let per_step = |k: &str| {
            if steps > 0.0 {
                r.get(k) / steps
            } else {
                f64::NAN
            }
        };
        println!(
            "| {} | {} | {} | {} | {} | {} | {} ({}) | {} | {} ({}) | {} | {} | {} | {} | {} | {} |",
            r.cell.sample(),
            r.cell.bytes,
            r.cell.iterations,
            r.cell
                .limit_mib
                .map_or("the heap rule".to_string(), |l| format!("{l} MiB")),
            executor(r.executor),
            f3(r.per_iteration("steps")),
            f3(r.per_iteration("stores")),
            f3(r.per_iteration("refstores")),
            f3(r.per_iteration("initstores")),
            f3(r.per_iteration("loads")),
            f3(r.per_iteration("refloads")),
            f3(r.per_iteration("units")),
            f3(r.per_iteration("objects")),
            f3(r.per_iteration("words")),
            format_args!("{:.5}", per_step("stores")),
            format_args!("{:.4}", per_step("loads")),
            format_args!("{:.5}", per_step("objects")),
        );
    }
    println!(
        "\n**Grid {grid}: stores by kind, per iteration** (holder and value: region/age/allocator; \
         `init=1` initialising; `old` the word overwritten). A kind below 0.001 per iteration — the \
         constant part's remainder where the two runs' collections age it differently — is summed \
         into the row `other`.\n"
    );
    println!("| sample | buffer, B | heap | executor | store | per iteration |");
    println!("|---|---:|---|---|---|---:|");
    let heap = |r: &CensusRow| {
        r.cell
            .limit_mib
            .map_or("the heap rule".to_string(), |l| format!("{l} MiB"))
    };
    for r in rows {
        let n = r.span as f64;
        let mut other = 0.0;
        for (k, v) in r
            .loop_counts
            .iter()
            .filter(|(k, _)| k.starts_with("store "))
        {
            if (v / n).abs() < 0.001 {
                other += v;
                continue;
            }
            println!(
                "| {} | {} | {} | {} | `{}` | {} |",
                r.cell.sample(),
                r.cell.bytes,
                heap(r),
                executor(r.executor),
                k.trim_start_matches("store "),
                f3(v / n)
            );
        }
        if other != 0.0 {
            println!(
                "| {} | {} | {} | {} | other | {} (count {other}) |",
                r.cell.sample(),
                r.cell.bytes,
                heap(r),
                executor(r.executor),
                format_args!("{:.4}", other / n)
            );
        }
    }
    println!(
        "\n**Grid {grid}: loads by holder, per iteration** (immediates, references with `nil`).\n"
    );
    println!(
        "| sample | buffer, B | heap | executor | path and holder | immediates | references |"
    );
    println!("|---|---:|---|---|---|---:|---:|");
    for r in rows {
        let mut holders: std::collections::BTreeMap<String, (f64, f64)> = Default::default();
        for (k, v) in r.loop_counts.iter().filter(|(k, _)| k.starts_with("load ")) {
            let head = k
                .trim_start_matches("load ")
                .split(" value=")
                .next()
                .unwrap_or("")
                .to_string();
            let e = holders.entry(head).or_default();
            if k.ends_with("value=imm") {
                e.0 += v;
            } else {
                e.1 += v;
            }
        }
        let n = r.span as f64;
        let mut other = (0.0, 0.0);
        for (h, (imm, refs)) in holders {
            if (imm / n).abs() < 0.001 && (refs / n).abs() < 0.001 {
                other.0 += imm;
                other.1 += refs;
                continue;
            }
            println!(
                "| {} | {} | {} | {} | `{h}` | {} | {} |",
                r.cell.sample(),
                r.cell.bytes,
                heap(r),
                executor(r.executor),
                f3(imm / n),
                f3(refs / n)
            );
        }
        if other != (0.0, 0.0) {
            println!(
                "| {} | {} | {} | {} | other (each below 0.001) | {} | {} |",
                r.cell.sample(),
                r.cell.bytes,
                heap(r),
                executor(r.executor),
                format_args!("{:.4}", other.0 / n),
                format_args!("{:.4}", other.1 / n)
            );
        }
    }
}

/// WS-P8.3's tight-loop cost per operation, ns, at layout L0 on performance cores
/// (`spikes/gc-barrier/RESULTS.md`, sections 1, 5.1 and 5.2): the forms and states the brief of
/// slice WS-P8.1a names, `(name, per store, per load)`; a store-only form has no load cost.
const SPIKE_FORMS: [(&str, f64, f64); 10] = [
    ("F clear (`f-off`)", 0.037, 0.0),
    ("F set, no record (`f-imm`)", 0.874, 0.0),
    ("F set, record (`f-rec`)", 3.165, 0.0),
    ("FI clear (`fi-off`)", 0.027, 0.0),
    ("FI set, old immediate (`fi-imm`)", 0.304, 0.0),
    ("FI set, record (`fi-rec`)", 3.225, 0.0),
    ("K, holder L1 (`k-l1`)", 0.155, 0.0),
    ("K, holder global (`k-global`)", 0.863, 0.0),
    ("C clear (`c-off`)", 0.147, 0.069),
    ("C set, not selected (`c-on`)", 0.155, 0.139),
];

/// The timed rows' medians per sample and executor, read from benches' outputs (`raw:` lines):
/// `(label, executor) → (mutator's own ms, time in pauses ms)`.
fn timed_medians(files: &str) -> std::collections::HashMap<(String, String), (f64, f64)> {
    let mut runs: std::collections::HashMap<(String, String), Vec<(f64, f64)>> = Default::default();
    for file in files.split(',') {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("--timed {file}: {e}"));
        for line in text.lines().filter(|l| l.starts_with("raw: ")) {
            let parts: Vec<&str> = line.trim_start_matches("raw: ").split(" | ").collect();
            if parts.len() < 4 {
                continue;
            }
            let field = |key: &str| -> Option<f64> {
                let w: Vec<&str> = parts[3].split_whitespace().collect();
                w.iter()
                    .position(|x| *x == key)
                    .and_then(|i| w.get(i + 1))
                    .and_then(|v| v.parse().ok())
            };
            if let (Some(elapsed), Some(pause_us)) = (field("elapsed_ms"), field("pause_us")) {
                runs.entry((parts[0].to_string(), parts[1].to_string()))
                    .or_default()
                    .push((elapsed - pause_us / 1e3, pause_us / 1e3));
            }
        }
    }
    runs.into_iter()
        .map(|(k, v)| {
            let mut m: Vec<f64> = v.iter().map(|x| x.0).collect();
            let mut p: Vec<f64> = v.iter().map(|x| x.1).collect();
            (k, (median(&mut m), median(&mut p)))
        })
        .collect()
}

/// E step 3's derived figure, labelled so (ADR-031 E step 3; the brief of slice WS-P8.1a): per
/// sample, the census's stores and loads per second of the mutator's own time (the timed rows'
/// median elapsed less pauses) times WS-P8.3's tight-loop cost per operation, form by form and
/// state by state — never blended —, in µs of barrier time per second of the mutator's own time,
/// beside the sample's time in pauses per second of it.
fn derived_tables(
    grid: &str,
    rows: &[CensusRow],
    timed: &std::collections::HashMap<(String, String), (f64, f64)>,
) {
    println!(
        "\n**Grid {grid}: derived: the census's rate × the spike's tight-loop cost per operation; \
         the spike's cheap forms are not resolved in an interpreter (WS-P8.3, section 9).** µs of \
         barrier time per second of the mutator's own time, each state as if every store (or \
         access) were in it; the stores are those a barrier sees (initialising ones apart); C counts \
         every load and store of an oop slot and the byte and word accesses (headers not counted). \
         Beside it the sample's time in pauses per second of the mutator's own time, and the rates.\n"
    );
    let header: Vec<&str> = SPIKE_FORMS.iter().map(|f| f.0).collect();
    println!(
        "| sample | buffer, B | heap | executor | mutator's own, ms | pauses, ms per s | stores/s | loads/s | units/s | {} | F set, by the census's old words (imm/nil `f-imm`, ref `f-rec`) | K, by the census's holders (own `k-l1`, else `k-global`; escape not tracked) | stores into a `Context`/s | K, ADR-030 D.1's routing (a store into a `Context` `k-l1`, every other `k-global`) |",
        header.join(" | ")
    );
    println!(
        "|---|---:|---|---|---:|---:|---:|---:|---:|{}---:|---:|---:|---:|",
        "---:|".repeat(SPIKE_FORMS.len())
    );
    for r in rows {
        let key = (r.cell.label(), executor(r.executor));
        let Some(&(mutator_ms, pause_ms)) = timed.get(&key) else {
            println!(
                "| {} | {} | {} | {} | (no timed row) |",
                r.cell.sample(),
                r.cell.bytes,
                r.cell
                    .limit_mib
                    .map_or("the heap rule".to_string(), |l| format!("{l} MiB")),
                executor(r.executor)
            );
            continue;
        };
        let secs = mutator_ms / 1e3;
        let stores = r.whole_loop(r.get("stores")) / secs;
        let loads = r.whole_loop(r.get("loads")) / secs;
        let unit_loads = r.whole_loop(r.sum("unit access=load", |_| true)) / secs;
        let unit_stores = r.whole_loop(r.sum("unit access=store", |_| true)) / secs;
        let cells: Vec<String> = SPIKE_FORMS
            .iter()
            .map(|&(name, per_store, per_load)| {
                let ns = if name.starts_with('C') {
                    (stores + unit_stores) * per_store + (loads + unit_loads) * per_load
                } else {
                    stores * per_store
                };
                f1(ns / 1e3)
            })
            .collect();
        // The census's own split of the stores a barrier sees (never of the time in a cycle): by
        // the word a store overwrites, and by its holder's region.
        let seen = |k: &str| k.contains(" init=0 ");
        let old_ref = r.whole_loop(r.sum("store ", |k| seen(k) && k.ends_with(" old=ref"))) / secs;
        let own = r.whole_loop(r.sum("store ", |k| seen(k) && k.contains(" holder=own/"))) / secs;
        let by_old = old_ref * 3.165 + (stores - old_ref) * 0.874;
        let by_holder = own * 0.155 + (stores - own) * 0.863;
        // Slice WS-P8.0c: ADR-030 D.1 routes a `Context` to level one, its one exception to the
        // global route; every other store takes the global holder's path.
        let into_context = r.whole_loop(r.sum("store ", |k| {
            seen(k) && holder_class(k) == "VariableEnvironment"
        })) / secs;
        let by_routing = into_context * 0.155 + (stores - into_context) * 0.863;
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.cell.sample(),
            r.cell.bytes,
            r.cell
                .limit_mib
                .map_or("the heap rule".to_string(), |l| format!("{l} MiB")),
            executor(r.executor),
            f1(mutator_ms),
            f1(pause_ms / secs),
            format_args!("{:.3e}", stores),
            format_args!("{:.3e}", loads),
            format_args!("{:.3e}", unit_loads + unit_stores),
            cells.join(" | "),
            f1(by_old / 1e3),
            f1(by_holder / 1e3),
            format_args!("{:.3e}", into_context),
            f1(by_routing / 1e3)
        );
    }
}

/// The class of a census line's holder (`holder=region/age/allocator/class`, slice WS-P8.0c), or
/// `""` when the line has none.
fn holder_class(key: &str) -> &str {
    key.split_whitespace()
        .find_map(|f| f.strip_prefix("holder="))
        .and_then(|k| k.split('/').nth(3))
        .unwrap_or("")
}

/// The age of a census line's holder (`young` or `old`), or `""`.
fn holder_age(key: &str) -> &str {
    key.split_whitespace()
        .find_map(|f| f.strip_prefix("holder="))
        .and_then(|k| k.split('/').nth(1))
        .unwrap_or("")
}

/// Rung 4's census table (ADR-031 I.2, H row 4; the brief of slice WS-P8.0c), per sample: the
/// stores a barrier sees per iteration, into a `Context` apart from every other holder, each by
/// the holder's age at the store and the word it overwrites; the initialising stores apart (a new
/// closure's and a new `Context`'s own fill); the objects and words allocated per iteration by
/// the class axis.
fn census_context_table(grid: &str, rows: &[CensusRow]) {
    println!(
        "\n**Grid {grid}: the stores a barrier sees, into a `Context` and elsewhere, per iteration** \
         (the census's class axis; a holder's age at the store; `old` the word overwritten: \
         immediate, `nil`, reference). Initialising stores apart, by the holder's class; the \
         allocations per iteration by class (objects, words).\n"
    );
    println!(
        "| sample | buffer, B | heap | executor | stores/it | into a `Context`: old / young | its old word: imm / nil / ref | into `BlockClosure` | into other holders: old / young | initialising: `Context` / `BlockClosure` / other | allocated `Context`: objects (words) | `BlockClosure` | other |"
    );
    println!("|---|---:|---|---|---:|---|---|---:|---|---|---|---|---|");
    for r in rows {
        let n = r.span as f64;
        let seen = |k: &str| k.starts_with("store ") && k.contains(" init=0 ");
        let init = |k: &str| k.starts_with("store ") && k.contains(" init=1 ");
        let count = |f: &dyn Fn(&str) -> bool| r.sum("store ", |k| f(k)) / n;
        let ctx = |k: &str| holder_class(k) == "VariableEnvironment";
        let alloc =
            |class: &str, what: &str| r.get(&format!("alloc class={class} what={what}")) / n;
        println!(
            "| {} | {} | {} | {} | {} | {} / {} | {} / {} / {} | {} | {} / {} | {} / {} / {} | {} ({}) | {} ({}) | {} ({}) |",
            r.cell.sample(),
            r.cell.bytes,
            r.cell
                .limit_mib
                .map_or("the heap rule".to_string(), |l| format!("{l} MiB")),
            executor(r.executor),
            f3(r.per_iteration("stores")),
            f3(count(&|k| seen(k) && ctx(k) && holder_age(k) == "old")),
            f3(count(&|k| seen(k) && ctx(k) && holder_age(k) == "young")),
            f3(count(&|k| seen(k) && ctx(k) && k.ends_with(" old=imm"))),
            f3(count(&|k| seen(k) && ctx(k) && k.ends_with(" old=nil"))),
            f3(count(&|k| seen(k) && ctx(k) && k.ends_with(" old=ref"))),
            f3(count(&|k| seen(k) && holder_class(k) == "BlockClosure")),
            f3(count(&|k| seen(k)
                && holder_class(k) == "other"
                && holder_age(k) == "old")),
            f3(count(&|k| seen(k)
                && holder_class(k) == "other"
                && holder_age(k) == "young")),
            f3(count(&|k| init(k) && ctx(k))),
            f3(count(&|k| init(k) && holder_class(k) == "BlockClosure")),
            f3(count(&|k| init(k) && holder_class(k) == "other")),
            f3(alloc("VariableEnvironment", "objects")),
            f3(alloc("VariableEnvironment", "words")),
            f3(alloc("BlockClosure", "objects")),
            f3(alloc("BlockClosure", "words")),
            f3(alloc("other", "objects")),
            f3(alloc("other", "words")),
        );
    }
}

/// The timed rows' medians per sample and executor ([`timed_medians`]): `(label, executor) →
/// (mutator's own ms, time in pauses ms)`.
type TimedMedians = std::collections::HashMap<(String, String), (f64, f64)>;

/// The timed outputs' loop collections per sample and executor: each one's words exactly copied
/// ([`timed_loop_copies`]).
type LoopCopies = std::collections::HashMap<(String, String), Vec<f64>>;

/// The loop's collections of the timed outputs' `gc-log` runs (`log:` lines with their `cause`,
/// rung 10's since slice WS-P8.0e), per sample and executor: each collection's words exactly
/// copied, those after a run's last requested collection (the loop's).
fn timed_loop_copies(files: &str) -> LoopCopies {
    let mut runs: std::collections::BTreeMap<(String, String, String), Vec<(String, f64)>> =
        Default::default();
    for file in files.split(',') {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("--timed {file}: {e}"));
        for line in text.lines().filter(|l| l.starts_with("log: ")) {
            let parts: Vec<&str> = line.trim_start_matches("log: ").split(" | ").collect();
            if parts.len() < 5 {
                continue;
            }
            let w: Vec<&str> = parts[4].split_whitespace().collect();
            let field = |key: &str| {
                w.iter()
                    .position(|x| *x == key)
                    .and_then(|i| w.get(i + 1))
                    .map(|v| v.to_string())
            };
            let (Some(copied), Some(cause)) = (field("copied_words"), field("cause")) else {
                continue;
            };
            runs.entry((
                parts[0].to_string(),
                parts[1].to_string(),
                format!("{file} {}", parts[2]),
            ))
            .or_default()
            .push((cause, copied.parse().unwrap_or(f64::NAN)));
        }
    }
    let mut out: LoopCopies = Default::default();
    for ((label, exec, _), records) in runs {
        let start = records
            .iter()
            .rposition(|(c, _)| c == "requested")
            .map_or(0, |k| k + 1);
        out.entry((label, exec))
            .or_default()
            .extend(records[start..].iter().map(|(_, w)| *w));
    }
    out
}

/// Rung 10's census table (ADR-031 I.2, H row 10; the brief of slice WS-P8.0e), per sample from
/// the census's named lines: the stores a barrier sees per iteration by the holder's class and
/// age, the value's class and the word overwritten; the initialising stores apart; the loads; the
/// objects and words allocated by class. With the timed outputs (`--timed`): the same per second
/// of the mutator's own time, and the counts a whole-heap marker would face, as counts only — the
/// live words it would trace (each loop collection's words exactly copied, from the timed outputs'
/// `gc-log` runs) and the stores over a reference per second, which ADR-030A records during a
/// cycle. No marking time is estimated: no marker exists (ADR-031 K row 7).
fn rung10_census_table(
    grid: &str,
    rows: &[CensusRow],
    timed: Option<&TimedMedians>,
    copies: Option<&LoopCopies>,
) {
    let rows: Vec<&CensusRow> = rows
        .iter()
        .filter(|r| rung10_of(&r.cell).is_some())
        .collect();
    if rows.is_empty() {
        return;
    }
    let heap = |r: &CensusRow| {
        r.cell
            .limit_mib
            .map_or("the heap rule".to_string(), |l| format!("{l} MiB"))
    };
    println!(
        "\n**Grid {grid}: the census's named lines per iteration** (the loop's own: the run less the \
         same run at none). Each store a barrier sees (`init=0`) or initialising (`init=1`) by \
         holder class and age at the store, value class (`imm`, `nil` or a class) and the word it \
         overwrites; the allocations by class. A line below 0.001 per iteration is summed into \
         `other`.\n"
    );
    println!("| sample | heap | executor | line | per iteration |");
    println!("|---|---|---|---|---:|");
    for r in &rows {
        let n = r.span as f64;
        let mut other = 0.0;
        for (k, v) in r
            .loop_counts
            .iter()
            .filter(|(k, _)| k.starts_with("cstore ") || k.starts_with("calloc "))
        {
            if (v / n).abs() < 0.001 {
                other += v;
                continue;
            }
            println!(
                "| {} | {} | {} | `{k}` | {} |",
                r.cell.sample(),
                heap(r),
                executor(r.executor),
                f3(v / n)
            );
        }
        if other != 0.0 {
            println!(
                "| {} | {} | {} | other | {} (count {other}) |",
                r.cell.sample(),
                heap(r),
                executor(r.executor),
                format_args!("{:.4}", other / n)
            );
        }
    }
    println!(
        "\n**Grid {grid}: the stores a barrier sees, and what a whole-heap marker would face** \
         (counts only). Per iteration: the stores a barrier sees, those over a reference, the \
         initialising stores, the loads (references), the objects and words allocated. Per second \
         of the mutator's own time (the timed runs' median elapsed less pauses, `--timed`): the \
         stores a barrier sees and those over a reference (what ADR-030A records during a cycle). \
         The live words a whole-heap mark would trace: each loop collection's words exactly copied \
         (the timed outputs' `gc-log` runs; min / max, and in MiB). No marking time is estimated: \
         no marker exists (ADR-031 K row 7, WS-R0.3).\n"
    );
    println!(
        "| sample | heap | executor | stores/it | over a ref/it | initialising/it | loads/it (ref) | objects/it | words/it | mutator's own, ms | stores/s | over a ref/s | loop collections | live words a mark would trace: min / max | MiB |"
    );
    println!("|---|---|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---|---:|");
    for r in &rows {
        let n = r.span as f64;
        let seen = |k: &str| k.starts_with("cstore init=0 ");
        let over_ref = r.sum("cstore ", |k| seen(k) && k.ends_with(" old=ref"));
        let key = (r.cell.label(), executor(r.executor));
        let own = timed.and_then(|t| t.get(&key)).map(|x| x.0);
        let per_s = |count: f64| {
            own.map_or("-".to_string(), |ms| {
                format!("{:.3e}", r.whole_loop(count) / (ms / 1e3))
            })
        };
        let words = copies.and_then(|c| c.get(&key));
        let (lo, hi) = words.map_or((f64::NAN, f64::NAN), |w| {
            (
                w.iter().copied().fold(f64::NAN, f64::min),
                w.iter().copied().fold(f64::NAN, f64::max),
            )
        });
        println!(
            "| {} | {} | {} | {} | {} | {} | {} ({}) | {} | {} | {} | {} | {} | {} | {} / {} | {} |",
            r.cell.sample(),
            heap(r),
            executor(r.executor),
            f3(r.per_iteration("stores")),
            f3(over_ref / n),
            f3(r.per_iteration("initstores")),
            f3(r.per_iteration("loads")),
            f3(r.per_iteration("refloads")),
            f3(r.per_iteration("objects")),
            f3(r.per_iteration("words")),
            own.map_or("-".to_string(), f1),
            per_s(r.get("stores")),
            per_s(over_ref),
            words.map_or("-".to_string(), |w| w.len().to_string()),
            if lo.is_nan() {
                "-".to_string()
            } else {
                lo.to_string()
            },
            if hi.is_nan() {
                "-".to_string()
            } else {
                hi.to_string()
            },
            f1(hi * 8.0 / (1024.0 * 1024.0)),
        );
    }
}

fn ladder(cli: &Cli, args: &Args) {
    // Rung 11's first part (slice WS-P8.0d): its own grids and programs, no doit.
    let grid = args.option("grid").unwrap_or("");
    // Slice WS-P9.1 (ADR-032 G.1, question 5): grids G10 and G11, the build's conditions and its
    // base's in every round.
    if grid.split(',').any(|g| g == "g10" || g == "g11") {
        let section = Section::start(
            "the collector's build on the counted samples (ADR-032 G.1, question 5): rung 10's three heaps and rung 11's eight programs under the build's conditions, its base's binary the control",
        );
        let scratch = PathBuf::from(args.option("scratch").map_or_else(
            || {
                std::env::temp_dir()
                    .join(format!("mt-ladder-{}", std::process::id()))
                    .display()
                    .to_string()
            },
            str::to_string,
        ));
        g1_grids(cli, args, &scratch);
        let _ = std::fs::remove_dir_all(&scratch);
        section.end();
        return;
    }
    if args.option("choose11").is_some_and(|v| v != "off")
        || grid.split(',').any(|g| g == "a11" || g == "b11")
    {
        let section = Section::start(
            "the collector study's ladder, rung 11's first part: real code (ADR-031 H row 11), the suite, its five heaviest test classes and the in-image compiler's fixpoint through `manytalk test` and `manytalk verify --fixpoint`",
        );
        let scratch = PathBuf::from(args.option("scratch").map_or_else(
            || {
                std::env::temp_dir()
                    .join(format!("mt-ladder-{}", std::process::id()))
                    .display()
                    .to_string()
            },
            str::to_string,
        ));
        rung11(cli, args, &scratch);
        let _ = std::fs::remove_dir_all(&scratch);
        section.end();
        return;
    }
    let section = Section::start(
        "the collector study's ladder, rungs 1 to 4 and 10: the owner's buffer loop (ADR-031 G), a store into an aged holder (H row 2), survivors over a sliding window (H row 3), real blocks (H row 4) and churn over a large retained heap (H row 10), through `manytalk run`",
    );
    let log_binary = args.option("manytalk-log").map(Path::new);
    let census_binary = args.option("manytalk-census").map(Path::new);
    let census_only = args.option("census-only").is_some_and(|v| v != "off");
    let log_runs: usize = args
        .option("log-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 1 } else { 3 });
    let b32_iterations = args
        .option("b32-iterations")
        .and_then(|v| v.parse().ok())
        .unwrap_or(LADDER_B32_ITERATIONS);
    let grids = ladder_cells(args, b32_iterations);
    ladder_disassembly_check(LadderForm::Doit);
    let rung3 = !grids.a3.is_empty() || !grids.b3.is_empty();
    if !grids.a2.is_empty() || !grids.b2.is_empty() || rung3 {
        ladder_disassembly_check(LadderForm::Holder);
    }
    if rung3 {
        // Rung 3 at 32 bytes and its window of 1 MiB (the check's own cell, 20 000 iterations).
        ladder_disassembly_check(LadderForm::Survivors {
            slots: LADDER_RUNG3_WINDOWS[0].1[0],
            mib: LADDER_RUNG3_MIB[0],
        });
    }
    if !grids.a4.is_empty() || !grids.b4.is_empty() {
        rung4_disassembly_check(LadderForm::BlockInDoit);
        rung4_disassembly_check(LadderForm::BlockInCallee);
    }
    if !grids.a10.is_empty() || !grids.b10.is_empty() {
        // Rung 10 (slice WS-P8.0e): its three samples forked, and the churn in the doit's frame
        // (the overlap pair's); every cell's doit printed once, as `run --eval` receives it.
        for sample in [Rung10::Base, Rung10::Unchanged, Rung10::Churn] {
            rung10_disassembly_check(sample, true);
        }
        rung10_disassembly_check(Rung10::Churn, false);
        let mut seen = std::collections::HashSet::new();
        for cell in grids.a10.iter().chain(&grids.b10) {
            let text = ladder_doit(*cell, false);
            if seen.insert(text.clone()) {
                println!("doit: {} | {text}", cell.sample());
            }
        }
    }
    let executors = ladder_executors(args);
    // The rows past the budget are 18 to 36 s each: the reference executor and 15 workers alone;
    // the worker axis at those heaps is read on grid B's 65 536-byte cell. Grid C at 1, 8 and 15
    // workers (the integrator's message of 2026-11-10 15:40).
    let forked_executors = vec![None, Some(15)];
    let star_executors = vec![Some(1), Some(8), Some(15)];
    // Grid A2 (the brief of slice WS-P8.1a): the reference executor, 1 and 15 workers; grid B2:
    // the reference executor and 15 workers.
    let a2_executors = vec![None, Some(1), Some(15)];
    let b2_executors = vec![None, Some(15)];
    // Grids A3 and B3 (the brief of slice WS-P8.0b): the reference executor and 15 workers; rung 2
    // read 1 worker as the reference executor in every cell.
    let rung3_executors = vec![None, Some(15)];
    // Grids A4 and B4 (the brief of slice WS-P8.0c): the reference executor and 15 workers.
    let rung4_executors = vec![None, Some(15)];
    // Grid A10 (the brief of slice WS-P8.0e): the reference executor and 15 workers, the overlap
    // pair the reference executor alone ([`ladder_runs_under`]); grid B10 the reference executor.
    let a10_executors = vec![None, Some(15)];
    let b10_executors = vec![None];
    let scratch = PathBuf::from(
        args.option("scratch")
            .map(str::to_string)
            .unwrap_or_else(|| {
                std::env::temp_dir()
                    .join(format!("mt-ladder-{}", std::process::id()))
                    .display()
                    .to_string()
            }),
    );
    if log_binary.is_none() && !census_only {
        println!(
            "\n_no `--manytalk-log PATH`: the `gc-log` columns (pause distribution, threshold, words per collection, live) stay empty; the rest is the shipped binary's._\n"
        );
    }
    let timed = args.option("timed").map(timed_medians);
    let copies = args.option("timed").map(timed_loop_copies);
    for (name, cells, executors) in [
        ("A", &grids.a, &executors),
        ("B", &grids.b, &executors),
        ("T", &grids.t, &forked_executors),
        ("C", &grids.c, &star_executors),
        ("A2", &grids.a2, &a2_executors),
        ("B2", &grids.b2, &b2_executors),
        ("A3", &grids.a3, &rung3_executors),
        ("B3", &grids.b3, &rung3_executors),
        ("A4", &grids.a4, &rung4_executors),
        ("B4", &grids.b4, &rung4_executors),
        ("A10", &grids.a10, &a10_executors),
        ("B10", &grids.b10, &b10_executors),
    ] {
        if cells.is_empty() {
            continue;
        }
        if !census_only {
            let (results, brackets, br) = ladder_measure(
                cli,
                log_binary,
                cells,
                executors,
                args,
                log_runs,
                &scratch,
                name == "A",
            );
            ladder_table(name, &results);
            rung3_tables(name, &results);
            rung4_tables(name, &results);
            rung10_tables(name, &results);
            print_brackets(&brackets, &br);
        }
        if let Some(census) = census_binary {
            let rows = census_measure(census, &cli.image, cells, executors, &scratch);
            census_tables(name, &rows);
            if name == "A4" || name == "B4" {
                census_context_table(name, &rows);
            }
            if name == "A10" || name == "B10" {
                rung10_census_table(name, &rows, timed.as_ref(), copies.as_ref());
            }
            if let Some(timed) = &timed {
                derived_tables(name, &rows, timed);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!(
        "\nGrids A and B: the reference executor and the parallel executor at {:?}; the rows past the budget (T): the reference executor and 15 workers; grid C: 1, 8 and 15 workers; grid A2: the reference executor, 1 and 15 workers; grids B2, A3, B3, A4, B4 and A10: the reference executor and 15 workers (A10's overlap pair the reference executor alone); grid B10: the reference executor. Medians of {} timed runs, every cell's executors and its controls one run each in a round, one bracket per cell and round; {log_runs} `gc-log` run(s) per cell and executor (pooled for the pause's distribution); the census (`--manytalk-census`), where given, one run per cell and executor at its iterations and one at none, untimed.",
        worker_counts(args, &[1, 2, 4, 8, 15]),
        args.runs
    );
    section.end();
}

fn main() {
    let args = Args::parse();
    // G.2's `prelude` row runs the bench's own count-up in a child process of the bench.
    if args.option("prelude-child").is_some() {
        prelude_child();
        return;
    }
    support::header(
        "ADR-021 E.1: garbage collection against live heap, roots, workers and allocation (mt-conformance bench `gc_costs`)",
        &args,
    );
    // Slice WS-P10.2: `--footprint on` for every row that reads it, and its wrapper.
    let _ = FOOTPRINT.set(args.option("footprint") == Some("on"));
    if let Some(w) = args.option("footprint-wrapper") {
        // `|` separates the words where a path holds a space; spaces otherwise.
        let words: Vec<String> = if w.contains('|') {
            w.split('|').map(str::to_string).collect()
        } else {
            w.split_whitespace().map(str::to_string).collect()
        };
        let _ = FOOTPRINT_WRAPPER.set(words);
    }
    let image = [
        "heap",
        "rate",
        "serial",
        "burst",
        "soak",
        "ladder",
        "prelude",
        "rule",
        "shapes",
        "idle",
        "oversubscribed",
        "compact",
        "switch",
        "m6",
    ]
    .iter()
    .any(|s| args.wants(s));
    let cli = if image {
        Cli::locate(&args, "gc-costs-kernel.mtimage")
    } else {
        None
    };
    let has = cli.as_ref().is_some_and(|cli| cli.responds("collections"));
    if let Some(cli) = &cli {
        println!(
            "- binary {}; image {}; `RuntimeDiagnostics collections` {}",
            cli.manytalk.display(),
            cli.image.display(),
            if has {
                "present"
            } else {
                "absent (slice WS-A11.1)"
            }
        );
        if !args.quick {
            // The image, if the bench has just built it, is a fresh file the system looks at.
            let (cpu, waited) = support::settle(60);
            println!("- settled after the image: CPU usage {cpu:.1} % after {waited} s");
        }
        println!();
        if args.wants("heap") {
            heap(cli, &args, has);
        }
    }
    if args.wants("roots") {
        roots(&args);
    }
    if let Some(cli) = &cli {
        if args.wants("rate") {
            rate(cli, &args, has);
        }
        if args.wants("serial") {
            serial(cli, &args, has);
        }
        if args.wants("burst") {
            burst(cli, &args, has);
        }
        if args.wants("soak") {
            soak(cli, &args, has);
        }
        if args.wants("ladder") {
            ladder(cli, &args);
        }
        // ADR-032 G.2's new rows (slice WS-P9.1).
        if args.wants("prelude") {
            prelude(cli, &args);
        }
        if args.wants("rule") {
            rule(cli, &args);
        }
        if args.wants("shapes") {
            shapes(cli, &args);
        }
        if args.wants("idle") {
            idle(cli, &args);
        }
        if args.wants("oversubscribed") {
            oversubscribed(cli, &args);
        }
        // ADR-034 E.2's rows (slice WS-P10.1).
        if args.wants("compact") {
            compact_row(cli, &args);
        }
        if args.wants("switch") {
            switch_row(cli, &args);
        }
        // WS-RC2's m6 (slice WS-P10.2, D118).
        if args.wants("m6") {
            m6_row(cli, &args);
        }
    }
}

// ------------------------------------------------------------------------------------------
// Rung 11's first part: real code (ADR-031 H row 11, I.1, I.2, K row 2, E step 3; slice WS-P8.0d)
// ------------------------------------------------------------------------------------------

/// The package of F1, the fixpoint of one package: the one `scripts/check.sh`'s fixpoint test
/// uses (the brief of slice WS-P8.0d).
const RUNG11_PACKAGE: &str = "Kernel-Objects";

/// A census run's per-test limit for `test` (s): the census build takes locks at every slot access,
/// and a generous limit keeps its slowness from failing tests (the brief of slice WS-P8.0d).
const RUNG11_CENSUS_TIMEOUT: &str = "3600";

/// A program of rung 11's first part (ADR-031 H row 11; the brief of slice WS-P8.0d, fixed before
/// any reading): the suite, its five heaviest test classes, the in-image compiler's bootstrap
/// fixpoint whole and of one package, and the base, each a `manytalk` command over one image built
/// by the measured binary.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Program {
    /// S: `manytalk test`, every test of the image, seed 1.
    Suite,
    /// T1 to T5: one test class alone, `--filter .Class>>`, by its rank in the choice
    /// ([`rung11_choose`]).
    Class(usize, String),
    /// F: `verify CORPUS IMG --fixpoint`, every package.
    Fixpoint,
    /// F1: `--fixpoint --package Kernel-Objects`.
    FixpointPackage,
    /// The base: `run --eval nil`, the start-up's and the image load's time.
    Base,
}

impl Program {
    fn label(&self) -> String {
        match self {
            Program::Suite => "S".to_string(),
            Program::Class(rank, _) => format!("T{rank}"),
            Program::Fixpoint => "F".to_string(),
            Program::FixpointPackage => "F1".to_string(),
            Program::Base => "base".to_string(),
        }
    }

    /// The table's name of the program.
    fn shown(&self) -> String {
        match self {
            Program::Suite => "S, the suite".to_string(),
            Program::Class(rank, name) => format!("T{rank}, `{name}`"),
            Program::Fixpoint => "F, the fixpoint, whole".to_string(),
            Program::FixpointPackage => format!("F1, the fixpoint of `{RUNG11_PACKAGE}`"),
            Program::Base => "base, `run --eval nil`".to_string(),
        }
    }

    fn is_test(&self) -> bool {
        matches!(self, Program::Suite | Program::Class(..))
    }

    /// The command after the binary, without the executor's and the heap's options.
    fn argv(&self, image: &Path, corpus: &Path) -> Vec<String> {
        let image = image.display().to_string();
        let corpus = corpus.display().to_string();
        let test = |filter: Option<&str>| {
            let mut v = vec!["test".into(), "--image".into(), image.clone()];
            v.extend(["--seed".to_string(), "1".to_string()]);
            if let Some(f) = filter {
                v.extend(["--filter".to_string(), f.to_string()]);
            }
            v
        };
        match self {
            Program::Suite => test(None),
            Program::Class(_, name) => test(Some(&format!(".{name}>>"))),
            Program::Fixpoint => vec!["verify".into(), corpus, image, "--fixpoint".into()],
            Program::FixpointPackage => vec![
                "verify".into(),
                corpus,
                image,
                "--fixpoint".into(),
                "--package".into(),
                RUNG11_PACKAGE.into(),
            ],
            Program::Base => vec![
                "run".into(),
                "--reference".into(),
                "--image".into(),
                image,
                "--eval".into(),
                "nil".into(),
            ],
        }
    }
}

/// One cell of grids A11 and B11: a program under an executor and a heap.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Cell11 {
    program: Program,
    /// `None`: the reference executor; `Some(n)`: the parallel executor at n workers.
    workers: Option<u32>,
    /// `--heap-fixed` in MiB (`--heap-limit` until slice WS-R1P.3); `None`: the heap rule
    /// (ADR-032 E; until then the threshold rule it replaced).
    limit_mib: Option<u64>,
}

impl Cell11 {
    /// The executor's and the heap's options.
    fn flags(&self) -> Vec<String> {
        let mut f = Vec::new();
        if let Some(n) = self.workers {
            f.extend([
                "--parallel".to_string(),
                "--workers".to_string(),
                n.to_string(),
            ]);
        }
        if let Some(l) = self.limit_mib {
            // ADR-032 E.8: the hold, `--heap-limit` until slice WS-R1P.3.
            f.extend(["--heap-fixed".to_string(), format!("{l}M")]);
        }
        f
    }

    fn heap(&self) -> String {
        self.limit_mib
            .map_or("the heap rule".to_string(), |l| format!("{l} MiB"))
    }

    /// The cell's key in the `raw11:` lines: `S/reference/today's rule`.
    fn key(&self) -> String {
        format!(
            "{}/{}/{}",
            self.program.label(),
            executor(self.workers),
            self.heap()
        )
    }

    /// The base under this cell's executor and heap.
    fn base(&self) -> Cell11 {
        Cell11 {
            program: Program::Base,
            ..self.clone()
        }
    }
}

/// What one run of a program printed: the exit status, the tests' counts (`test`) or the
/// fixpoint's (`verify`), the runner's or the fixpoint's own reported time, the failing tests.
#[derive(Clone, Debug, Default)]
struct Outcome11 {
    status: i32,
    /// `test`: passed, failed, errors, skipped; `verify`: methods, blocks, differences, 0.
    counts: [u64; 4],
    /// The command's own time as it reports it, s (`(27.599 s, seed 1)`, `fixpoint over …: 69.0
    /// s`); NaN where none.
    own_s: f64,
    /// The tests reported `FAIL` or `ERROR`, by name.
    failing: Vec<String>,
}

/// Reads a program's output (standard output and error together).
fn outcome11(status: i32, text: &str) -> Outcome11 {
    let mut o = Outcome11 {
        status,
        own_s: f64::NAN,
        ..Outcome11::default()
    };
    let numbers = |s: &str| -> Vec<f64> {
        s.split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter_map(|w| w.parse().ok())
            .collect()
    };
    for line in text.lines() {
        if let Some((name, rest)) = line.split_once(" ... ")
            && (rest.starts_with("FAIL") || rest.starts_with("ERROR"))
            && !name.contains(' ')
        {
            o.failing.push(name.to_string());
        }
        if line.contains(" tests: ") && line.contains(" passed, ") && line.contains(" skipped (") {
            let n = numbers(line);
            if n.len() >= 6 {
                o.counts = [n[1] as u64, n[2] as u64, n[3] as u64, n[4] as u64];
                o.own_s = n[5];
            }
        }
        if let Some(rest) = line.strip_prefix("fixpoint: ") {
            let n = numbers(rest);
            if n.len() >= 3 {
                o.counts = [n[0] as u64, n[1] as u64, n[2] as u64, 0];
            }
        }
        if line.starts_with("fixpoint over ")
            && let Some(at) = line.rfind(": ")
        {
            o.own_s = numbers(&line[at..]).first().copied().unwrap_or(f64::NAN);
        }
    }
    o
}

/// Runs `cell`'s program on `manytalk` with `env` (a measuring build's report variable and file),
/// and `extra` options after the cell's: its elapsed wall time in ms (process start to exit) and
/// its outcome.
fn run11(
    manytalk: &Path,
    image: &Path,
    corpus: &Path,
    cell: &Cell11,
    extra: &[&str],
    env: Option<(&str, &Path)>,
) -> (f64, Outcome11) {
    let mut c = std::process::Command::new(manytalk);
    c.args(cell.program.argv(image, corpus))
        .args(cell.flags())
        .args(extra);
    if let Some((k, v)) = env {
        c.env(k, v);
    }
    let started = Instant::now();
    let out = c.output().expect("manytalk runs");
    let elapsed = started.elapsed().as_secs_f64() * 1e3;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (elapsed, outcome11(out.status.code().unwrap_or(-1), &text))
}

/// The grids' cells: A11 every program at the reference executor and 15 workers under today's
/// threshold rule, B11 S and F at the reference executor held at 64 and 512 MiB; `--programs
/// S,F,…` and `--limits 64,…` narrow them.
fn rung11_cells(args: &Args, classes: &[String]) -> (Vec<Cell11>, Vec<Cell11>) {
    let grid = args.option("grid").unwrap_or("");
    let wants = |g: &str| grid.split(',').any(|n| n == g);
    let only: Option<Vec<String>> = args
        .option("programs")
        .map(|l| l.split(',').map(str::to_string).collect());
    let keep = |p: &Program| only.as_ref().is_none_or(|o| o.contains(&p.label()));
    let mut programs = vec![Program::Suite];
    programs.extend(
        classes
            .iter()
            .enumerate()
            .map(|(i, c)| Program::Class(i + 1, c.clone())),
    );
    programs.extend([Program::Fixpoint, Program::FixpointPackage]);
    let mut a = Vec::new();
    if wants("a11") {
        for p in programs.iter().filter(|p| keep(p)) {
            for workers in [None, Some(15)] {
                a.push(Cell11 {
                    program: p.clone(),
                    workers,
                    limit_mib: None,
                });
            }
        }
    }
    let limits: Vec<u64> = args
        .option("limits")
        .map(|l| l.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| vec![64, 512]);
    let mut b = Vec::new();
    if wants("b11") {
        for p in [Program::Suite, Program::Fixpoint]
            .into_iter()
            .filter(|p| keep(p))
        {
            for &l in &limits {
                b.push(Cell11 {
                    program: p.clone(),
                    workers: None,
                    limit_mib: Some(l),
                });
            }
        }
    }
    (a, b)
}

/// T1 to T5's rule (the brief of slice WS-P8.0d, applied before any timed reading): the five test
/// classes with the most total `duration_ms` in one untimed `--coverage` run of S under the
/// reference executor, seed 1. Prints the ranking (the first fifteen) and the five.
fn rung11_choose(cli: &Cli, scratch: &Path) {
    std::fs::create_dir_all(scratch).expect("the scratch directory");
    let file = scratch.join("coverage.json");
    let _ = std::fs::remove_file(&file);
    let started = Instant::now();
    let out = std::process::Command::new(&cli.manytalk)
        .args(["test", "--image"])
        .arg(&cli.image)
        .args(["--seed", "1", "--coverage", "-o"])
        .arg(&file)
        .output()
        .expect("manytalk test --coverage");
    let elapsed = started.elapsed().as_secs_f64();
    let text = std::fs::read_to_string(&file).expect("the results file");
    // Each entry `{"test": "P.C>>sel", "status": …, "duration_ms": N}`, read without a JSON
    // library: the name, then the entry's `duration_ms`.
    let mut by_class: std::collections::BTreeMap<String, (u64, u64)> = Default::default();
    for entry in text.split("{\"test\": \"").skip(1) {
        let Some((name, rest)) = entry.split_once('"') else {
            continue;
        };
        let Some(class) = name.split(">>").next() else {
            continue;
        };
        let ms = rest
            .split_once("\"duration_ms\": ")
            .and_then(|(_, r)| {
                r.split(|c: char| !c.is_ascii_digit())
                    .next()
                    .and_then(|d| d.parse::<u64>().ok())
            })
            .unwrap_or(0);
        let e = by_class.entry(class.to_string()).or_default();
        e.0 += ms;
        e.1 += 1;
    }
    let mut ranked: Vec<(String, (u64, u64))> = by_class.into_iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
    let summary = String::from_utf8_lossy(&out.stdout)
        .lines()
        .rev()
        .find(|l| l.contains(" tests: "))
        .unwrap_or("")
        .to_string();
    println!(
        "\n**T1 to T5's choice** (`test --coverage`, the reference executor, seed 1; untimed, {elapsed:.1} s; {summary}): the test classes by their tests' total `duration_ms`, the first fifteen.\n"
    );
    println!("| rank | test class (Package.Class) | tests | total `duration_ms` |");
    println!("|---:|---|---:|---:|");
    for (i, (class, (ms, n))) in ranked.iter().take(15).enumerate() {
        println!("| {} | `{class}` | {n} | {ms} |", i + 1);
    }
    let five: Vec<&str> = ranked
        .iter()
        .take(5)
        .map(|(c, _)| c.rsplit('.').next().unwrap_or(c))
        .collect();
    println!("\nchoose11: {}", five.join(","));
}

/// One cell's results: its timed runs (elapsed ms and outcome) and its `gc-log` runs' records.
struct Result11 {
    cell: Cell11,
    runs: Vec<(f64, Outcome11)>,
    log_runs: Vec<(f64, Outcome11, Vec<LogRecord>)>,
}

/// Times every cell in `runs` rounds — the bases of the grid's executors and heaps once each round,
/// then each cell once, its own number of runs ([`Args`]: `--runs`, and `--runs-long` for the
/// cells `--long` names by a prefix of their key, `F/reference`) —, each run bracketed with CPU
/// readings and a marked one repeated; then under the measuring build `gc-log` its runs per cell
/// (`--log-runs`, `--log-runs-long` for the cells `--log-long` names). Prints every run as a `raw11:` line, every collection as a
/// `log11:` line, every failing test as a `fail11:` line.
fn rung11_measure(
    cli: &Cli,
    corpus: &Path,
    log_binary: Option<&Path>,
    cells: &[Cell11],
    args: &Args,
    scratch: &Path,
) -> (Vec<Result11>, Vec<Result11>, LadderBrackets, Bracketer) {
    let list = |key: &str| -> Vec<String> {
        args.option(key)
            .map(|l| l.split(',').map(str::to_string).collect())
            .unwrap_or_default()
    };
    let (long, log_long) = (list("long"), list("log-long"));
    let runs_long: usize = args
        .option("runs-long")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let log_runs: usize = args
        .option("log-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let log_runs_long: usize = args
        .option("log-runs-long")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    // `--long` and `--log-long` name cells by a prefix of their key (`F/reference`): the brief's
    // runs are per cell, five under 60 s and three above, `gc-log`'s three and two above 5 minutes.
    let named = |list: &[String], c: &Cell11| list.iter().any(|l| c.key().starts_with(l.as_str()));
    let runs_of = |c: &Cell11| {
        if named(&long, c) {
            runs_long
        } else {
            args.runs
        }
    };
    let mut bases: Vec<Cell11> = Vec::new();
    for c in cells {
        if !bases.contains(&c.base()) {
            bases.push(c.base());
        }
    }
    let mut br = Bracketer::from_args(args);
    let fail_lines = |key: &str, build: &str, r: usize, o: &Outcome11| {
        for name in &o.failing {
            println!("fail11: {key} | {build} | run {r} | {name}");
        }
    };
    // The warm-up: each base once, unbracketed (the image file read once).
    for b in &bases {
        let _ = run11(&cli.manytalk, &cli.image, corpus, b, &[], None);
    }
    br.forget();
    let mut results: Vec<Result11> = cells
        .iter()
        .map(|c| Result11 {
            cell: c.clone(),
            runs: Vec::new(),
            log_runs: Vec::new(),
        })
        .collect();
    let mut base_results: Vec<Result11> = bases
        .iter()
        .map(|c| Result11 {
            cell: c.clone(),
            runs: Vec::new(),
            log_runs: Vec::new(),
        })
        .collect();
    let mut brackets: LadderBrackets = std::iter::once("bases".to_string())
        .chain(cells.iter().map(Cell11::key))
        .map(|k| (k, Vec::new()))
        .collect();
    let rounds = cells.iter().map(runs_of).max().unwrap_or(0);
    for round in 0..rounds {
        let (values, bracket) = br.run(|| {
            bases
                .iter()
                .map(|b| run11(&cli.manytalk, &cli.image, corpus, b, &[], None))
                .collect::<Vec<_>>()
        });
        brackets[0].1.push(bracket);
        for (k, (ms, o)) in values.into_iter().enumerate() {
            println!(
                "raw11: {} | round {round} | elapsed_ms {ms:.3} status {}",
                bases[k].key(),
                o.status
            );
            base_results[k].runs.push((ms, o));
        }
        for (c, cell) in cells.iter().enumerate() {
            if round >= runs_of(cell) {
                continue;
            }
            let ((ms, o), bracket) =
                br.run(|| run11(&cli.manytalk, &cli.image, corpus, cell, &[], None));
            brackets[c + 1].1.push(bracket);
            println!(
                "raw11: {} | round {round} | elapsed_ms {ms:.3} status {} counts {} {} {} {} own_s {} | bracket {}",
                cell.key(),
                o.status,
                o.counts[0],
                o.counts[1],
                o.counts[2],
                o.counts[3],
                o.own_s,
                bracket.shown()
            );
            fail_lines(&cell.key(), "shipped", round, &o);
            results[c].runs.push((ms, o));
        }
    }
    if let Some(log_binary) = log_binary {
        std::fs::create_dir_all(scratch).expect("the log scratch directory");
        let file = scratch.join("rung11.gclog");
        let mut log_cells: Vec<(usize, bool)> = (0..bases.len()).map(|k| (k, true)).collect();
        log_cells.extend((0..cells.len()).map(|c| (c, false)));
        for (i, is_base) in log_cells {
            let cell = if is_base { &bases[i] } else { &cells[i] };
            let n = if is_base {
                1
            } else if named(&log_long, cell) {
                log_runs_long
            } else {
                log_runs
            };
            for r in 0..n {
                let _ = std::fs::remove_file(&file);
                let (ms, o) = run11(
                    log_binary,
                    &cli.image,
                    corpus,
                    cell,
                    &[],
                    Some(("MANYTALK_GC_LOG", &file)),
                );
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let records = parse_gc_log(&text);
                // `+ 0.0`: an empty sum of floats is −0.0.
                let total: f64 = records.iter().map(|x| x.pause_ns).sum::<f64>() / 1e3 + 0.0;
                println!(
                    "logrun11: {} | run {r} | elapsed_ms {ms:.3} status {} collections {} pause_us {total:.1} counts {} {} {} {}",
                    cell.key(),
                    o.status,
                    records.len(),
                    o.counts[0],
                    o.counts[1],
                    o.counts[2],
                    o.counts[3]
                );
                for (k, x) in records.iter().enumerate() {
                    println!(
                        "log11: {} | run {r} | n {k} | cause {} pause_us {:.1} used_words {} copied_words {} to_top_words {} threshold_words {}",
                        cell.key(),
                        x.cause,
                        x.pause_ns / 1e3,
                        x.used_words,
                        x.copied_words,
                        x.to_top_words,
                        x.threshold_words
                    );
                }
                fail_lines(&cell.key(), "gc-log", r, &o);
                let target = if is_base {
                    &mut base_results[i]
                } else {
                    &mut results[i]
                };
                target.log_runs.push((ms, o, records));
            }
        }
        let _ = std::fs::remove_file(&file);
    }
    (results, base_results, brackets, br)
}

/// The median of `f` over a cell's timed runs.
fn median11(r: &Result11, f: impl Fn(&(f64, Outcome11)) -> f64) -> f64 {
    median(&mut r.runs.iter().map(f).collect::<Vec<_>>())
}

/// The base's median elapsed ms under `cell`'s executor and heap.
fn base_ms(bases: &[Result11], cell: &Cell11) -> f64 {
    bases
        .iter()
        .find(|b| b.cell == cell.base())
        .map_or(f64::NAN, |b| median11(b, |x| x.0))
}

/// The time in pauses of a cell's `gc-log` runs, ms: the median over the runs of each run's sum.
fn pauses11(r: &Result11) -> f64 {
    median(
        &mut r
            .log_runs
            .iter()
            .map(|(_, _, recs)| recs.iter().map(|x| x.pause_ns).sum::<f64>() / 1e6 + 0.0)
            .collect::<Vec<_>>(),
    )
}

/// Rung 11's tables of one grid: the timed runs, the collections from `gc-log`, the derived
/// mutator's own time.
fn rung11_tables(grid: &str, results: &[Result11], bases: &[Result11]) {
    const WORD_MIB: f64 = 8.0 / (1024.0 * 1024.0);
    println!(
        "\n**Grid {grid}: the timed runs** (the shipped binary; elapsed is the command's wall time, process start to exit, median and range over the runs; the base `run --eval nil` beside it under the same executor and heap; the tests' counts — passed, failed, errors, skipped — or the fixpoint's — methods, blocks, differences —; the command's own reported time, median).\n"
    );
    println!(
        "| program | executor | heap | runs | elapsed, ms (min – max) | base, ms | counts | own reported, s | status ≠ 0 |"
    );
    println!("|---|---|---|---:|---:|---:|---|---:|---:|");
    for r in results {
        let lo = r.runs.iter().map(|x| x.0).fold(f64::INFINITY, f64::min);
        let hi = r.runs.iter().map(|x| x.0).fold(f64::NEG_INFINITY, f64::max);
        let counts: Vec<String> = {
            let mut c: Vec<[u64; 4]> = r.runs.iter().map(|x| x.1.counts).collect();
            c.dedup();
            c.iter()
                .map(|c| {
                    if r.cell.program.is_test() {
                        format!("{} / {} / {} / {}", c[0], c[1], c[2], c[3])
                    } else {
                        format!("{} / {} / {}", c[0], c[1], c[2])
                    }
                })
                .collect()
        };
        println!(
            "| {} | {} | {} | {} | {} ({} – {}) | {} | {} | {} | {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            r.runs.len(),
            f1(median11(r, |x| x.0)),
            f1(lo),
            f1(hi),
            f1(base_ms(bases, &r.cell)),
            counts.join("; "),
            f2(median11(r, |x| x.1.own_s)),
            r.runs.iter().filter(|x| x.1.status != 0).count()
        );
    }
    println!(
        "\n**Grid {grid}: the collections** (`gc-log`, its runs per cell; per run the collections by cause — `full` the threshold's, `runner` the test runner's between two tests, `requested` a program's own `RuntimeDiagnostics collectGarbage` or a full actor table — and the time in pauses, medians over the runs; the pause per collection pooled over the runs, min / median / p95 / max; the words copied per collection, live after it, min / median / max; the threshold first and last, medians; the words carved between two collections, median and max, pooled).\n"
    );
    println!(
        "| program | executor | heap | log runs | collections: full / runner / requested | pause, ms: min / median / p95 / max | time in pauses, ms | live after (copied), MiB: min / median / max | threshold first → last, MiB | carved between, MiB: median / max |"
    );
    println!("|---|---|---|---:|---|---|---:|---|---|---|");
    let pooled = |r: &Result11| -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let mut pauses = Vec::new();
        let mut copied = Vec::new();
        let mut between = Vec::new();
        for (_, _, recs) in &r.log_runs {
            for x in recs {
                pauses.push(x.pause_ns / 1e6);
                copied.push(x.copied_words * WORD_MIB);
            }
            for w in recs.windows(2) {
                between.push((w[1].used_words - w[0].to_top_words) * WORD_MIB);
            }
        }
        for v in [&mut pauses, &mut copied, &mut between] {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        }
        (pauses, copied, between)
    };
    for r in results.iter().chain(bases.iter()) {
        if r.log_runs.is_empty() {
            continue;
        }
        let (pauses, copied, between) = pooled(r);
        let by = |cause: &str| {
            median(
                &mut r
                    .log_runs
                    .iter()
                    .map(|(_, _, recs)| recs.iter().filter(|x| x.cause == cause).count() as f64)
                    .collect::<Vec<_>>(),
            )
        };
        let first_last = |first: bool| {
            median(
                &mut r
                    .log_runs
                    .iter()
                    .filter_map(|(_, _, recs)| {
                        if first { recs.first() } else { recs.last() }
                            .map(|x| x.threshold_words * WORD_MIB)
                    })
                    .collect::<Vec<_>>(),
            )
        };
        println!(
            "| {} | {} | {} | {} | {} / {} / {} | {} / {} / {} / {} | {} | {} / {} / {} | {} → {} | {} / {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            r.log_runs.len(),
            by("full"),
            by("runner"),
            by("requested"),
            f2(pauses.first().copied().unwrap_or(f64::NAN)),
            f2(quantile(&pauses, 0.5)),
            f2(quantile(&pauses, 0.95)),
            f2(pauses.last().copied().unwrap_or(f64::NAN)),
            f1(pauses11(r)),
            f1(copied.first().copied().unwrap_or(f64::NAN)),
            f1(quantile(&copied, 0.5)),
            f1(copied.last().copied().unwrap_or(f64::NAN)),
            f1(first_last(true)),
            f1(first_last(false)),
            f1(quantile(&between, 0.5)),
            f1(between.last().copied().unwrap_or(f64::NAN)),
        );
    }
    println!(
        "\n**Grid {grid}: derived: the mutator's own time** = the timed runs' median elapsed − the base's median elapsed (start-up and image load) − the `gc-log` runs' median time in pauses, two builds' medians combined; the pauses' share of elapsed less the base. `test`'s and `verify`'s own start-up beyond `run`'s (the runner's enumeration, the corpus's recompilation and comparison before the fixpoint) stays inside.\n"
    );
    println!(
        "| program | executor | heap | elapsed − base, ms | time in pauses, ms | mutator's own, ms (derived) | pauses' share of elapsed − base |"
    );
    println!("|---|---|---|---:|---:|---:|---:|");
    for r in results {
        let net = median11(r, |x| x.0) - base_ms(bases, &r.cell);
        let p = pauses11(r);
        println!(
            "| {} | {} | {} | {} | {} | {} | {} % |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            f1(net),
            f1(p),
            f1(net - p),
            f1(p / net * 100.0)
        );
    }
}

/// A census report's counters for rung 11: [`parse_census`]'s, and also the named lines (`cstore`,
/// `calloc`, slice WS-P8.0d), the steps by mode (`steps mode=…`) and the `outside` row's counters
/// (`op name=outside`: the accesses outside any interpreter step), each under its text.
fn parse_census11(text: &str) -> std::collections::BTreeMap<String, f64> {
    let mut counts = parse_census(text);
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.get(1) {
            Some(&("cstore" | "calloc" | "steps")) => {
                if let Some((n, rest)) = fields.split_last()
                    && let Some(n) = n.strip_prefix("n=").and_then(|v| v.parse::<f64>().ok())
                {
                    *counts.entry(rest[1..].join(" ")).or_insert(0.0) += n;
                }
            }
            Some(&"op") if fields.get(2) == Some(&"name=outside") => {
                for f in &fields[3..] {
                    if let Some((k, v)) = f.split_once('=')
                        && let Ok(v) = v.parse::<f64>()
                    {
                        counts.insert(format!("outside {k}"), v);
                    }
                }
            }
            _ => {}
        }
    }
    counts
}

/// One cell's census: the command's counters less the base's under the same executor and heap
/// (labelled so), and the failing tests of the census run.
struct Census11 {
    cell: Cell11,
    counts: std::collections::BTreeMap<String, f64>,
    base: std::collections::BTreeMap<String, f64>,
    elapsed_s: f64,
    outcome: Outcome11,
}

impl Census11 {
    fn get(&self, key: &str) -> f64 {
        self.counts.get(key).copied().unwrap_or(0.0)
    }

    fn sum(&self, prefix: &str, filter: impl Fn(&str) -> bool) -> f64 {
        self.counts
            .iter()
            .filter(|(k, _)| k.starts_with(prefix) && filter(k))
            .map(|(_, v)| v)
            .sum()
    }

    /// The command's own count outside any step (`outside loads`, …), not less the base's: the
    /// base's are other work (`run` compiles its doit outside a step).
    fn outside(&self, what: &str) -> f64 {
        let key = format!("outside {what}");
        self.get(&key) + self.base.get(&key).copied().unwrap_or(0.0)
    }
}

/// Runs the census binary over every cell and over each cell's base (untimed: no quiet machine
/// needed, never inside a hold); `test` with a per-test limit of [`RUNG11_CENSUS_TIMEOUT`] s.
fn rung11_census(
    census: &Path,
    cli: &Cli,
    corpus: &Path,
    cells: &[Cell11],
    scratch: &Path,
) -> Vec<Census11> {
    std::fs::create_dir_all(scratch).expect("the census scratch directory");
    let file = scratch.join("rung11.census");
    let run = |cell: &Cell11| {
        let _ = std::fs::remove_file(&file);
        let extra: &[&str] = if cell.program.is_test() {
            &["--timeout", RUNG11_CENSUS_TIMEOUT]
        } else {
            &[]
        };
        let (ms, o) = run11(
            census,
            &cli.image,
            corpus,
            cell,
            extra,
            Some(("MANYTALK_GC_CENSUS", &file)),
        );
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        (ms, o, parse_census11(&text))
    };
    let mut bases: Vec<(Cell11, std::collections::BTreeMap<String, f64>)> = Vec::new();
    let mut rows = Vec::new();
    for cell in cells {
        if !bases.iter().any(|(b, _)| *b == cell.base()) {
            let (_, _, counts) = run(&cell.base());
            for (k, v) in &counts {
                println!("census11: {} | {k} | {v}", cell.base().key());
            }
            bases.push((cell.base(), counts));
        }
        let base = bases
            .iter()
            .find(|(b, _)| *b == cell.base())
            .map(|(_, c)| c.clone())
            .unwrap_or_default();
        let (ms, o, full) = run(cell);
        let mut counts = std::collections::BTreeMap::new();
        for k in full.keys().chain(base.keys()) {
            let d = full.get(k).copied().unwrap_or(0.0) - base.get(k).copied().unwrap_or(0.0);
            if d != 0.0 {
                counts.insert(k.clone(), d);
            }
        }
        println!(
            "census11run: {} | elapsed_ms {ms:.0} status {} counts {} {} {} {}",
            cell.key(),
            o.status,
            o.counts[0],
            o.counts[1],
            o.counts[2],
            o.counts[3]
        );
        for name in &o.failing {
            println!("fail11: {} | gc-census | run 0 | {name}", cell.key());
        }
        for (k, v) in &counts {
            println!("census11: {} | {k} | {v}", cell.key());
        }
        rows.push(Census11 {
            cell: cell.clone(),
            counts,
            base,
            elapsed_s: ms / 1e3,
            outcome: o,
        });
    }
    let _ = std::fs::remove_file(&file);
    rows
}

/// The timed outputs' medians per cell key (`raw11:` and `logrun11:` lines of earlier runs of this
/// section): `key → (elapsed ms, time in pauses ms)`, and the failing tests per key and build.
type Timed11 = (
    std::collections::HashMap<String, (f64, f64)>,
    std::collections::BTreeMap<(String, String), std::collections::BTreeSet<String>>,
);

fn timed11(files: &str) -> Timed11 {
    let mut elapsed: std::collections::HashMap<String, Vec<f64>> = Default::default();
    let mut pauses: std::collections::HashMap<String, Vec<f64>> = Default::default();
    let mut failing: std::collections::BTreeMap<
        (String, String),
        std::collections::BTreeSet<String>,
    > = Default::default();
    let field = |s: &str, key: &str| -> Option<f64> {
        let w: Vec<&str> = s.split_whitespace().collect();
        w.iter()
            .position(|x| *x == key)
            .and_then(|i| w.get(i + 1))
            .and_then(|v| v.parse().ok())
    };
    for file in files.split(',') {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("--timed {file}: {e}"));
        for line in text.lines() {
            let parts: Vec<&str> = line.splitn(2, ": ").collect();
            if parts.len() < 2 {
                continue;
            }
            let fields: Vec<&str> = parts[1].split(" | ").collect();
            match parts[0] {
                "raw11" if fields.len() >= 3 => {
                    if let Some(ms) = field(fields[2], "elapsed_ms") {
                        elapsed.entry(fields[0].to_string()).or_default().push(ms);
                    }
                }
                "logrun11" if fields.len() >= 3 => {
                    if let Some(us) = field(fields[2], "pause_us") {
                        pauses
                            .entry(fields[0].to_string())
                            .or_default()
                            .push(us / 1e3);
                    }
                }
                "fail11" if fields.len() >= 4 => {
                    failing
                        .entry((fields[0].to_string(), fields[1].to_string()))
                        .or_default()
                        .insert(fields[3].to_string());
                }
                _ => {}
            }
        }
    }
    let keys: std::collections::BTreeSet<String> =
        elapsed.keys().chain(pauses.keys()).cloned().collect();
    let medians = keys
        .into_iter()
        .map(|k| {
            let e = elapsed.get_mut(&k).map_or(f64::NAN, |v| median(v));
            let p = pauses.get_mut(&k).map_or(f64::NAN, |v| median(v));
            (k, (e, p))
        })
        .collect();
    (medians, failing)
}

/// The mutator's own time of `cell` in s, derived from the timed outputs (elapsed − base −
/// pauses), and its time in pauses in ms.
fn own11(timed: &Timed11, cell: &Cell11) -> Option<(f64, f64)> {
    let &(elapsed, pauses) = timed.0.get(&cell.key())?;
    let &(base, _) = timed.0.get(&cell.base().key())?;
    let own = (elapsed - base - pauses) / 1e3;
    (own > 0.0).then_some((own, pauses))
}

/// The class of a named store line (`cstore init=… holder=NAME …`), or `""`.
fn named_holder(key: &str) -> &str {
    key.split_whitespace()
        .find_map(|f| f.strip_prefix("holder="))
        .unwrap_or("")
}

/// Rung 11's census tables, per program and never aggregated (ADR-031 I.2; the brief of slice
/// WS-P8.0d): the counts and rates; the stores a barrier sees, into a `Context` apart; the top
/// holder classes by stores and the top classes by words allocated, the rest summed; with the
/// timed outputs, E step 3's derived figure.
fn rung11_census_tables(grid: &str, rows: &[Census11], timed: Option<&Timed11>) {
    let top: usize = 10;
    println!(
        "\n**Grid {grid}: the census per program** (counts of the command less the base's, `run --eval nil` under the same executor and heap, labelled so; per step; and per second of the mutator's own time where the timed outputs give it, derived). Stores: of an oop slot, those a barrier sees; initialising ones apart; loads: of an oop slot, references (`nil` included) among them; units: byte and word accesses. `outside`: the accesses outside any interpreter step (the runner's, the fixpoint's report's and the session's own, in Rust), part of the counts, shown as the command's own (not less the base's, whose are other work: `run` compiles its doit).\n"
    );
    println!(
        "| program | executor | heap | census run, s | steps (by mode) | stores (ref) | initialising | loads (ref) | units | objects | words | stores/step | loads/step | objects/step | words/step | mutator's own, s (derived) | stores/s | objects/s | words/s | outside: loads / stores / objects |"
    );
    println!(
        "|---|---|---|---:|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|"
    );
    for r in rows {
        let steps = r.get("steps");
        let modes: Vec<String> = r
            .counts
            .iter()
            .filter(|(k, _)| k.starts_with("steps mode="))
            .map(|(k, v)| format!("{} {}", k.trim_start_matches("steps mode="), *v as i64))
            .collect();
        let own = timed.and_then(|t| own11(t, &r.cell)).map(|x| x.0);
        let per_s = |x: f64| own.map_or("-".to_string(), |s| format!("{:.3e}", x / s));
        println!(
            "| {} | {} | {} | {} | {} ({}) | {} ({}) | {} | {} ({}) | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} / {} / {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            f1(r.elapsed_s),
            steps as i64,
            modes.join(", "),
            r.get("stores") as i64,
            r.get("refstores") as i64,
            r.get("initstores") as i64,
            r.get("loads") as i64,
            r.get("refloads") as i64,
            r.get("units") as i64,
            r.get("objects") as i64,
            r.get("words") as i64,
            format_args!("{:.5}", r.get("stores") / steps),
            format_args!("{:.4}", r.get("loads") / steps),
            format_args!("{:.5}", r.get("objects") / steps),
            format_args!("{:.4}", r.get("words") / steps),
            own.map_or("-".to_string(), f3),
            per_s(r.get("stores")),
            per_s(r.get("objects")),
            per_s(r.get("words")),
            r.outside("loads") as i64,
            r.outside("stores") as i64,
            r.outside("objects") as i64,
        );
    }
    println!(
        "\nThe base's census (`run --eval nil` under the row's executor and heap), subtracted from each row above:\n"
    );
    println!(
        "| program | executor | heap | base: steps | stores | initialising | loads | objects | words |"
    );
    println!("|---|---|---|---:|---:|---:|---:|---:|---:|");
    for r in rows {
        let b = |k: &str| r.base.get(k).copied().unwrap_or(0.0) as i64;
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            b("steps"),
            b("stores"),
            b("initstores"),
            b("loads"),
            b("objects"),
            b("words")
        );
    }
    println!(
        "\n**Grid {grid}: the stores a barrier sees into a `Context` and elsewhere** (the kind lines' class axis; the holder's age at the store; the word overwritten: immediate / `nil` / reference; counts, and the share of every store a barrier sees). Initialising stores apart, by the holder's class axis.\n"
    );
    println!(
        "| program | executor | heap | stores | into a `Context`: old / young (share) | its old word: imm / nil / ref | into a `BlockClosure` | elsewhere: old / young | elsewhere, old word: imm / nil / null / ref | initialising: `Context` / `BlockClosure` / other |"
    );
    println!("|---|---|---|---:|---|---|---:|---|---|---|");
    for r in rows {
        let seen = |k: &str| k.contains(" init=0 ");
        let init = |k: &str| k.contains(" init=1 ");
        let count = |f: &dyn Fn(&str) -> bool| r.sum("store ", |k| f(k)) as i64;
        let ctx = |k: &str| holder_class(k) == "VariableEnvironment";
        let other = |k: &str| holder_class(k) == "other";
        let stores = r.get("stores");
        let into = count(&|k| seen(k) && ctx(k));
        println!(
            "| {} | {} | {} | {} | {} / {} ({} %) | {} / {} / {} | {} | {} / {} | {} / {} / {} / {} | {} / {} / {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            stores as i64,
            count(&|k| seen(k) && ctx(k) && holder_age(k) == "old"),
            count(&|k| seen(k) && ctx(k) && holder_age(k) == "young"),
            f1(into as f64 / stores * 100.0),
            count(&|k| seen(k) && ctx(k) && k.ends_with(" old=imm")),
            count(&|k| seen(k) && ctx(k) && k.ends_with(" old=nil")),
            count(&|k| seen(k) && ctx(k) && k.ends_with(" old=ref")),
            count(&|k| seen(k) && holder_class(k) == "BlockClosure"),
            count(&|k| seen(k) && other(k) && holder_age(k) == "old"),
            count(&|k| seen(k) && other(k) && holder_age(k) == "young"),
            count(&|k| seen(k) && other(k) && k.ends_with(" old=imm")),
            count(&|k| seen(k) && other(k) && k.ends_with(" old=nil")),
            count(&|k| seen(k) && other(k) && k.ends_with(" old=null")),
            count(&|k| seen(k) && other(k) && k.ends_with(" old=ref")),
            count(&|k| init(k) && ctx(k)),
            count(&|k| init(k) && holder_class(k) == "BlockClosure"),
            count(&|k| init(k) && other(k)),
        );
    }
    for r in rows {
        // The top holder classes by the stores a barrier sees (the named lines).
        let mut by_holder: std::collections::BTreeMap<String, [f64; 4]> = Default::default();
        for (k, v) in r.counts.iter().filter(|(k, _)| k.starts_with("cstore ")) {
            let e = by_holder.entry(named_holder(k).to_string()).or_default();
            if k.contains(" init=1 ") {
                e[3] += v;
                continue;
            }
            e[0] += v;
            if k.contains(" age=young ") {
                e[1] += v;
            }
            if k.ends_with(" old=ref") {
                e[2] += v;
            }
        }
        let mut ranked: Vec<(String, [f64; 4])> = by_holder.into_iter().collect();
        ranked.sort_by(|a, b| {
            b.1[0]
                .partial_cmp(&a.1[0])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let total: f64 = ranked.iter().map(|x| x.1[0]).sum();
        let own = timed.and_then(|t| own11(t, &r.cell)).map(|x| x.0);
        println!(
            "\n**Grid {grid}, {} ({}, {}): the holder classes by the stores a barrier sees** (the named lines; the first {top}, the rest summed; young: the holder allocated since the last collection; over a reference: the word overwritten; initialising stores beside, not in the stores).\n",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap()
        );
        println!(
            "| holder class | stores | share | per step | per s of the mutator's own (derived) | young | over a reference | initialising |"
        );
        println!("|---|---:|---:|---:|---:|---:|---:|---:|");
        let steps = r.get("steps");
        let line = |name: &str, v: [f64; 4]| {
            println!(
                "| {name} | {} | {} % | {} | {} | {} | {} | {} |",
                v[0] as i64,
                f1(v[0] / total * 100.0),
                format_args!("{:.6}", v[0] / steps),
                own.map_or("-".to_string(), |s| format!("{:.3e}", v[0] / s)),
                v[1] as i64,
                v[2] as i64,
                v[3] as i64
            );
        };
        let mut rest = [0.0; 4];
        for (i, (name, v)) in ranked.iter().enumerate() {
            if i < top {
                line(&format!("`{name}`"), *v);
            } else {
                for j in 0..4 {
                    rest[j] += v[j];
                }
            }
        }
        if ranked.len() > top {
            line(&format!("the other {} classes", ranked.len() - top), rest);
        }
        // The top classes by words allocated.
        let mut by_class: std::collections::BTreeMap<String, [f64; 2]> = Default::default();
        for (k, v) in r.counts.iter().filter(|(k, _)| k.starts_with("calloc ")) {
            let class = k
                .split_whitespace()
                .find_map(|f| f.strip_prefix("class="))
                .unwrap_or("");
            let e = by_class.entry(class.to_string()).or_default();
            if k.ends_with("what=words") {
                e[1] += v;
            } else {
                e[0] += v;
            }
        }
        let mut ranked: Vec<(String, [f64; 2])> = by_class.into_iter().collect();
        ranked.sort_by(|a, b| {
            b.1[1]
                .partial_cmp(&a.1[1])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let words: f64 = ranked.iter().map(|x| x.1[1]).sum();
        println!(
            "\n**Grid {grid}, {} ({}, {}): the classes by words allocated** (the named lines; the first {top}, the rest summed; headers included).\n",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap()
        );
        println!(
            "| class | objects | words | share of words | words per step | words per s of the mutator's own (derived) |"
        );
        println!("|---|---:|---:|---:|---:|---:|");
        let line = |name: &str, v: [f64; 2]| {
            println!(
                "| {name} | {} | {} | {} % | {} | {} |",
                v[0] as i64,
                v[1] as i64,
                f1(v[1] / words * 100.0),
                format_args!("{:.5}", v[1] / steps),
                own.map_or("-".to_string(), |s| format!("{:.3e}", v[1] / s))
            );
        };
        let mut rest = [0.0; 2];
        for (i, (name, v)) in ranked.iter().enumerate() {
            if i < top {
                line(&format!("`{name}`"), *v);
            } else {
                rest[0] += v[0];
                rest[1] += v[1];
            }
        }
        if ranked.len() > top {
            line(&format!("the other {} classes", ranked.len() - top), rest);
        }
    }
    let Some(timed) = timed else {
        println!(
            "\n_no `--timed FILE[,FILE]`: E step 3's derived figure and the per-second rates need the timed outputs._"
        );
        return;
    };
    println!(
        "\n**Grid {grid}: derived: the census's rate × the spike's tight-loop cost per operation; the spike's cheap forms are not resolved in an interpreter (WS-P8.3, section 9).** µs of barrier time per second of the mutator's own time (derived: the timed runs' median elapsed − the base's − the `gc-log` runs' time in pauses), each state as if every store (or access) were in it; the stores are those a barrier sees (initialising ones apart); C counts every load and store of an oop slot and the byte and word accesses (headers not counted). Beside it the program's time in pauses per second of the mutator's own time. Per program, never blended.\n"
    );
    let header: Vec<&str> = SPIKE_FORMS.iter().map(|f| f.0).collect();
    println!(
        "| program | executor | heap | mutator's own, s | pauses, ms per s | stores/s | loads/s | units/s | {} | F set, by the census's old words (imm/nil `f-imm`, ref `f-rec`) | K, by the census's holders (own `k-l1`, else `k-global`; escape not tracked) | stores into a `Context`/s | K, ADR-030 D.1's routing (a store into a `Context` `k-l1`, every other `k-global`) |",
        header.join(" | ")
    );
    println!(
        "|---|---|---|---:|---:|---:|---:|---:|{}---:|---:|---:|---:|",
        "---:|".repeat(SPIKE_FORMS.len())
    );
    for r in rows {
        let Some((secs, pause_ms)) = own11(timed, &r.cell) else {
            println!(
                "| {} | {} | {} | (no timed row) |",
                r.cell.program.shown(),
                executor(r.cell.workers),
                r.cell.heap()
            );
            continue;
        };
        let stores = r.get("stores") / secs;
        let loads = r.get("loads") / secs;
        let unit_loads = r.sum("unit access=load", |_| true) / secs;
        let unit_stores = r.sum("unit access=store", |_| true) / secs;
        let cells: Vec<String> = SPIKE_FORMS
            .iter()
            .map(|&(name, per_store, per_load)| {
                let ns = if name.starts_with('C') {
                    (stores + unit_stores) * per_store + (loads + unit_loads) * per_load
                } else {
                    stores * per_store
                };
                f1(ns / 1e3)
            })
            .collect();
        let seen = |k: &str| k.contains(" init=0 ");
        let old_ref = r.sum("store ", |k| seen(k) && k.ends_with(" old=ref")) / secs;
        let own = r.sum("store ", |k| seen(k) && k.contains(" holder=own/")) / secs;
        let by_old = old_ref * 3.165 + (stores - old_ref) * 0.874;
        let by_holder = own * 0.155 + (stores - own) * 0.863;
        let into_context = r.sum("store ", |k| {
            seen(k) && holder_class(k) == "VariableEnvironment"
        }) / secs;
        let by_routing = into_context * 0.155 + (stores - into_context) * 0.863;
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            f3(secs),
            f1(pause_ms / secs),
            format_args!("{:.3e}", stores),
            format_args!("{:.3e}", loads),
            format_args!("{:.3e}", unit_loads + unit_stores),
            cells.join(" | "),
            f1(by_old / 1e3),
            f1(by_holder / 1e3),
            format_args!("{:.3e}", into_context),
            f1(by_routing / 1e3)
        );
    }
    // The failing tests per build: the shipped and `gc-log` runs (from the timed outputs) and
    // the census run, where they differ the census and the timing do not read the same program.
    println!(
        "\n**Grid {grid}: the failing tests per build** (`FAIL` or `ERROR` in any run; the shipped and `gc-log` runs from the timed outputs, the census run here).\n"
    );
    println!("| program | executor | heap | shipped | gc-log | gc-census |");
    println!("|---|---|---|---|---|---|");
    for r in rows.iter().filter(|r| r.cell.program.is_test()) {
        let names = |build: &str| -> String {
            let set: Vec<String> = if build == "gc-census" {
                r.outcome.failing.clone()
            } else {
                timed
                    .1
                    .get(&(r.cell.key(), build.to_string()))
                    .map(|s| s.iter().cloned().collect())
                    .unwrap_or_default()
            };
            if set.is_empty() {
                "none".to_string()
            } else {
                set.iter()
                    .map(|n| format!("`{n}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        println!(
            "| {} | {} | {} | {} | {} | {} |",
            r.cell.program.shown(),
            executor(r.cell.workers),
            r.cell.heap(),
            names("shipped"),
            names("gc-log"),
            names("gc-census")
        );
    }
}

/// Rung 11's first part, real code (ADR-031 H row 11; slice WS-P8.0d): `--grid a11,b11` with
/// `--classes A,B,C,D,E` (T1 to T5) and `--corpus DIR` (the image's corpus, for `verify`);
/// `--choose11 on` applies T1 to T5's rule and prints the five.
fn rung11(cli: &Cli, args: &Args, scratch: &Path) {
    if args.option("choose11").is_some_and(|v| v != "off") {
        rung11_choose(cli, scratch);
        return;
    }
    let classes: Vec<String> = args
        .option("classes")
        .map(|l| l.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let (a, b) = rung11_cells(args, &classes);
    if a.is_empty() && b.is_empty() {
        return;
    }
    let corpus = PathBuf::from(args.option("corpus").unwrap_or("corpus"));
    let log_binary = args.option("manytalk-log").map(Path::new);
    let census_binary = args.option("manytalk-census").map(Path::new);
    let census_only = args.option("census-only").is_some_and(|v| v != "off");
    let timed = args.option("timed").map(timed11);
    println!(
        "\nRung 11's programs: S `test --seed 1`; T1 to T5 `test --seed 1 --filter .CLASS>>` for {}; F `verify CORPUS IMG --fixpoint`; F1 the same with `--package {RUNG11_PACKAGE}`; the base `run --eval nil`. Corpus {}.",
        if classes.is_empty() {
            "(no `--classes`: none)".to_string()
        } else {
            classes.join(", ")
        },
        corpus.display()
    );
    for (name, cells) in [("A11", &a), ("B11", &b)] {
        if cells.is_empty() {
            continue;
        }
        if !census_only {
            let (results, bases, brackets, br) =
                rung11_measure(cli, &corpus, log_binary, cells, args, scratch);
            rung11_tables(name, &results, &bases);
            print_brackets(&brackets, &br);
        }
        if let Some(census) = census_binary {
            let rows = rung11_census(census, cli, &corpus, cells, scratch);
            rung11_census_tables(name, &rows, timed.as_ref());
        }
    }
}

// ------------------------------------------------------------------------------------------
// The collector's build on the release machine (ADR-032 G.1, question 5; slice WS-P9.1): grids
// G10 and G11 on the counted samples
// ------------------------------------------------------------------------------------------

/// A binary of grids G10 and G11 (ADR-032 G.1; slice WS-P9.1): the build — `--manytalk`,
/// `--manytalk-log`, `--image`, `--corpus` — or its base, the control — `--control`,
/// `--control-log`, `--control-image`, `--control-corpus` —, each over an image and a corpus of
/// its own (the build's corpus has `RuntimeDiagnostics copyThreads`, whose primitive the base's
/// binary lacks).
struct G1Build {
    name: &'static str,
    manytalk: PathBuf,
    log: Option<PathBuf>,
    image: PathBuf,
    corpus: PathBuf,
}

/// The builds of grids G10 and G11: the build and, with `--control`, its base.
fn g1_builds(cli: &Cli, args: &Args) -> Vec<G1Build> {
    let corpus = PathBuf::from(args.option("corpus").unwrap_or("corpus"));
    let mut builds = vec![G1Build {
        name: "build",
        manytalk: cli.manytalk.clone(),
        log: args.option("manytalk-log").map(PathBuf::from),
        image: cli.image.clone(),
        corpus: corpus.clone(),
    }];
    if let Some(control) = args.option("control") {
        builds.push(G1Build {
            name: "base",
            manytalk: PathBuf::from(control),
            log: args.option("control-log").map(PathBuf::from),
            image: args
                .option("control-image")
                .map_or_else(|| cli.image.clone(), PathBuf::from),
            corpus: args.option("control-corpus").map_or(corpus, PathBuf::from),
        });
    }
    builds
}

/// The parallel executor's workers in grids G10 and G11 and the `rule` row (ADR-032 G.1; slice
/// WS-P9.2): `--g1-workers N`, else `manytalk`'s own default, the processors the process may use
/// less one (`session::default_workers`) — 15 on the release machine, the workers WS-P9.1 read
/// there; 127 on the owner's Linux machine and 63 on the owner's Windows machine, where
/// `available_parallelism` answers one processor group's 64.
fn g1_workers(args: &Args) -> u32 {
    match args.option("g1-workers") {
        Some(v) => v
            .parse::<u32>()
            .ok()
            .filter(|&n| n >= 1)
            .unwrap_or_else(|| panic!("--g1-workers takes a worker count of 1 or more, not {v:?}")),
        None => {
            let processors = std::thread::available_parallelism().map_or(2, |n| n.get());
            u32::try_from(processors.saturating_sub(1).max(1)).unwrap_or(1)
        }
    }
}

/// The count-up's cap on this machine (ADR-032 D.4's amendment, D.6; slice WS-P9.2): the cores,
/// at most the processors the process may use, less one, as `RuntimeOptions::copy_setting`
/// computes it — 15 on the release machine, 63 on the owner's Linux and Windows machines. The
/// grid's and a condition's `cap` ([`g1_count`]).
fn g1_cap() -> u32 {
    let topology = mt_platform::topology();
    let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
    u32::try_from(topology.cores().min(processors).saturating_sub(1).max(1)).unwrap_or(1)
}

/// A copy-thread count of `--gc-grid` or of a condition's key: a number from 1 to
/// [`mt_heap::MAX_COPY_THREADS`], or `cap`, the count-up's cap ([`g1_cap`]).
fn g1_count(token: &str, cap: u32) -> u32 {
    if token == "cap" {
        return cap;
    }
    token
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=mt_heap::MAX_COPY_THREADS).contains(n))
        .unwrap_or_else(|| {
            panic!(
                "a copy-thread count is 1 to {} or `cap`, not {token:?}",
                mt_heap::MAX_COPY_THREADS
            )
        })
}

/// The copy-thread grid at the default workers (ADR-032 G.1, D.6, question 5; slice WS-P9.2):
/// `--gc-grid a,b,…`, each a count or `cap` ([`g1_count`]), ascending and each once; by default
/// the release machine's 1, 4, 8 and 15, WS-P9.1's grid. On the owner's x86-64 machines the brief
/// of slice WS-P9.2 reads 1, 4, 8, 16, 32 and the cap. It makes the default conditions of grids
/// G10 and G11 ([`g1_conditions`]) and the counts of the `shapes` and `oversubscribed` rows.
fn g1_grid(args: &Args) -> Vec<u32> {
    let cap = g1_cap();
    let mut grid: Vec<u32> = args
        .option("gc-grid")
        .unwrap_or("1,4,8,15")
        .split(',')
        .map(|t| g1_count(t.trim(), cap))
        .collect();
    grid.sort_unstable();
    grid.dedup();
    grid
}

/// A condition of grids G10 and G11 (ADR-032 G.1's first bullet, fixed before any reading): a
/// build and its `run` options.
#[derive(Clone, Debug)]
struct G1Cond {
    /// The condition's name in the lines (`default`, `par-8`, `base-ref`, …).
    key: &'static str,
    /// Index into the builds: 0 the build, 1 its base.
    build: usize,
    /// The parallel executor at [`workers`](Self::workers) workers; the reference executor
    /// otherwise.
    parallel: bool,
    /// The parallel executor's workers (`--workers N`): [`g1_workers`], or a `parw<w>`
    /// condition's own (slice WS-P9.2, B.3's and B.4's reading).
    workers: u32,
    /// `--gc-threads N`; `None` the build's default, the count-up (the base has no such option).
    gc_threads: Option<u32>,
    /// `MANYTALK_GC_EAGER=1` (the session's knob): the copy threads made with the heap, so that
    /// the reference executor copies with them below the 32 MiB mark too (D.6's 15: the leader
    /// and 14 copy threads; B.4 makes them after the first collection past the mark otherwise).
    eager: bool,
    /// Held at WS-P8.5's heap (rung 10, about 1.8 times the live set): `--heap-fixed` on the
    /// build, `--heap-limit` (its hold) on the base.
    held: bool,
    /// The measuring build `count-up-knobs`' knobs on a condition that counts up (slices WS-R1P.7
    /// and WS-R1P.8: the salt's share, the knee copy's multiple, the pages' reference stride);
    /// `None` the build's own. `--salts`, `--knees` and `--knobs` set them.
    knobs: Option<KnobSetting>,
    /// `--gc-compact WHEN` (ADR-034 B.1; slice WS-P10.1, E.1 (b) to (d)): a key's `+always` or
    /// `+never` (slice WS-RC2d retired `+budget`, B.3); `None` the build's default, `auto`. The
    /// base, 0.4.0, has no such option.
    compact: Option<&'static str>,
    /// E.1 (d)'s tight grid (slice WS-P10.1): a key's `@F`, `--heap-limit` at F times the sample's
    /// peak live words (`--peaks`), rounded up to a KiB; `None` the default ceiling. A run under it
    /// may end out of memory or refused, which the lines record instead of failing the bench.
    factor: Option<f64>,
    /// `--gc-frozen-code on` or `off` (ADR-033 stage C, H.3; slice WS-P12.2): a key's `:on` or
    /// `:off`, passed explicitly so that a build whose default is either setting reads both; `None`
    /// the build's default. The base, 0.5.0, has no such option.
    frozen: Option<&'static str>,
}

impl G1Cond {
    /// The options after the command's own: `held_mib` the sample's held heap (WS-P8.5's, rung 10),
    /// `peak_words` its peak live words for a tight condition's ceiling (`None` leaves the ceiling
    /// at its default: the base `run --eval nil`).
    fn flags(&self, held_mib: Option<u64>, peak_words: Option<u64>) -> Vec<String> {
        let mut f = Vec::new();
        if self.parallel {
            f.extend([
                "--parallel".to_string(),
                "--workers".to_string(),
                self.workers.to_string(),
            ]);
        }
        if let Some(n) = self.gc_threads {
            f.extend(["--gc-threads".to_string(), n.to_string()]);
        }
        if let (true, Some(l)) = (self.held, held_mib) {
            let hold = if self.build == 0 {
                "--heap-fixed"
            } else {
                "--heap-limit"
            };
            f.extend([hold.to_string(), format!("{l}M")]);
        }
        if let Some(c) = self.compact {
            f.extend(["--gc-compact".to_string(), c.to_string()]);
        }
        if let Some(z) = self.frozen {
            f.extend(["--gc-frozen-code".to_string(), z.to_string()]);
        }
        if let (Some(factor), Some(peak)) = (self.factor, peak_words) {
            f.extend([
                "--heap-limit".to_string(),
                format!("{}K", tight_limit_kib(factor, peak)),
            ]);
        }
        f
    }

    /// The environment the condition adds.
    fn env(&self) -> Vec<(&'static str, &'static str)> {
        let mut env = Vec::new();
        if self.eager {
            env.push(("MANYTALK_GC_EAGER", "1"));
        }
        if let Some(knobs) = &self.knobs {
            env.extend(knobs.env());
        }
        env
    }

    /// Whether the session counts up at its start (the build without `--gc-threads`).
    fn counts_up(&self) -> bool {
        self.build == 0 && self.gc_threads.is_none()
    }
}

/// One condition by its key (slice WS-P9.2; the keys WS-P9.1 fixed, made parametric): `default`
/// (the reference executor, the count-up); `ref-<n>` (the reference executor at `--gc-threads n`,
/// the copy threads made with the heap where n > 1, as WS-P9.1's `ref-15`); `par` and `par-<n>`
/// (the parallel executor at `workers`, the count-up or n copy threads); `parw<w>` and
/// `parw<w>-<n>` (the same at w workers: B.3's and B.4's reading, where w = n seats every stopped
/// worker and leaves none waiting beside the copy); `held` and `held-<n>` (`par` and `par-<n>`
/// held at WS-P8.5's heap); `base-ref`, `base-par` and `base-held` (the base's binary). A count
/// may be `cap` ([`g1_count`]), the key naming the number. Since slice WS-P12.2 any key of the build
/// takes `:on` or `:off` last, `--gc-frozen-code`'s setting. `None` for a key it does not know.
fn g1_condition(key: &str, workers: u32, cap: u32) -> Option<G1Cond> {
    // Slice WS-P12.2 (ADR-033 stage C, H.3): `KEY:on` and `KEY:off` run KEY under
    // `--gc-frozen-code on` and `off`, on the build alone (the base, 0.5.0, has no such option).
    if let Some((inner, z)) = key.rsplit_once(':') {
        let frozen = match z {
            "on" => "on",
            "off" => "off",
            _ => panic!("--conds: {key:?}: `:` takes on or off"),
        };
        let mut cond = g1_condition(inner, workers, cap)?;
        assert!(
            cond.build == 0,
            "--conds: {key:?}: the base has no `--gc-frozen-code`"
        );
        cond.key = leak(key.to_string());
        cond.frozen = Some(frozen);
        return Some(cond);
    }
    // Slice WS-P10.1 (ADR-034 E.1): `KEY+SETTING` runs under `--gc-compact SETTING`, `KEY@F` under
    // a ceiling of F times the sample's peak live words, and `base-KEY` reads any key of the build
    // on the base (`base-ref-1`, `base-par-1`; the base's `--gc-threads`, 0.4.0's), the three
    // forms WS-P9.1 fixed keeping their meanings.
    let (rest, factor) = match key.split_once('@') {
        Some((k, f)) => (
            k,
            Some(
                f.parse::<f64>()
                    .ok()
                    .filter(|f| f.is_finite() && *f > 0.0)
                    .unwrap_or_else(|| panic!("--conds: {key:?}: `@F` takes a positive factor")),
            ),
        ),
        None => (key, None),
    };
    let (rest, compact) = match rest.split_once('+') {
        Some((k, c)) => (
            k,
            Some(match c {
                "always" => "always",
                "never" => "never",
                "auto" => "auto",
                _ => panic!("--conds: {key:?}: `+` takes always, never or auto"),
            }),
        ),
        None => (rest, None),
    };
    if compact.is_some()
        || factor.is_some()
        || !["base-ref", "base-par", "base-held"].contains(&rest)
    {
        let mut cond = match rest.strip_prefix("base-") {
            Some(inner) if !["ref", "par", "held"].contains(&inner) => {
                let mut c = g1_condition_plain(inner, workers, cap)?;
                c.build = 1;
                c
            }
            _ => g1_condition_plain(rest, workers, cap)?,
        };
        // Slice WS-Z5r: the base has `--gc-compact` since 0.5.0 (the re-form's upper bound,
        // ADR-033 stage C, G.7).
        cond.key = leak(key.to_string());
        cond.compact = compact;
        cond.factor = factor;
        return Some(cond);
    }
    g1_condition_plain(key, workers, cap)
}

/// A key of [`g1_condition`] without its `+`, `@` and generalized `base-` forms: WS-P9.1's and
/// WS-P9.2's keys, and since slice WS-P10.1 `refheld` and `refheld-<n>`, the reference executor held
/// at WS-P8.5's heap (E.1 (c): the copy against `always` at the same collection points).
fn g1_condition_plain(key: &str, workers: u32, cap: u32) -> Option<G1Cond> {
    let c = |key: String,
             build: usize,
             parallel: bool,
             workers: u32,
             gc_threads: Option<u32>,
             held: bool| G1Cond {
        key: leak(key),
        build,
        parallel,
        workers,
        gc_threads,
        // As WS-P9.1's `ref-15`: the reference executor's copy threads made with the heap; `ref-1`
        // copies alone and makes none.
        eager: !parallel && gc_threads.is_some_and(|n| n > 1),
        held,
        knobs: None,
        compact: None,
        factor: None,
        frozen: None,
    };
    // `<head>` or `<head>-<n>`: the head and the copy threads, `None` the count-up.
    let (head, threads) = match key.split_once('-') {
        Some((h, n)) if !h.starts_with("base") => (h, Some(g1_count(n, cap))),
        _ => (key, None),
    };
    let named = |head: &str| match threads {
        Some(n) => format!("{head}-{n}"),
        None => head.to_string(),
    };
    Some(match head {
        "default" if threads.is_none() => c(named(head), 0, false, workers, None, false),
        "ref" if threads.is_some() => c(named(head), 0, false, workers, threads, false),
        "par" => c(named(head), 0, true, workers, threads, false),
        "held" => c(named(head), 0, true, workers, threads, true),
        "refheld" => c(named(head), 0, false, workers, threads, true),
        "base-ref" => c(named(head), 1, false, workers, None, false),
        "base-par" => c(named(head), 1, true, workers, None, false),
        "base-held" => c(named(head), 1, true, workers, None, true),
        _ => {
            let w = g1_count(head.strip_prefix("parw")?, cap);
            c(named(&format!("parw{w}")), 0, true, w, threads, false)
        }
    })
}

/// G.1's conditions (ADR-032 G.1, the briefs of slices WS-P9.1 and WS-P9.2): the build's default
/// (the reference executor, the count-up's choice and the rule); the parallel executor at its
/// default workers ([`g1_workers`]) with the count-up and at each count of the grid
/// ([`g1_grid`]); the reference executor at the grid's largest count (made with the heap) and at
/// one (`--gc-threads 1`, the serial setting); WS-P8.5's held heaps under `--heap-fixed` at the
/// count-up's choice and the grid's two largest counts; the base's binary at both executors and
/// held, the control. With the release machine's defaults (15 workers; 1, 4, 8, 15) these are
/// WS-P9.1's fourteen conditions in WS-P9.1's order. `--conds a,b,…` names conditions instead,
/// in its order, any key [`g1_condition`] reads (`par-16`, `ref-cap`, `parw32-32`, …).
fn g1_conditions(args: &Args) -> Vec<G1Cond> {
    let (workers, cap, grid) = (g1_workers(args), g1_cap(), g1_grid(args));
    let keys: Vec<String> = match args.option("conds") {
        Some(list) => list.split(',').map(|k| k.trim().to_string()).collect(),
        None => {
            let largest = grid.last().copied().unwrap_or(1);
            let mut keys = vec![
                "default".to_string(),
                format!("ref-{largest}"),
                "ref-1".to_string(),
                "par".to_string(),
            ];
            keys.extend(grid.iter().map(|n| format!("par-{n}")));
            keys.push("held".to_string());
            let held = grid.len().saturating_sub(2);
            keys.extend(grid[held..].iter().map(|n| format!("held-{n}")));
            keys.extend(["base-ref", "base-par", "base-held"].map(str::to_string));
            keys
        }
    };
    let mut conds: Vec<G1Cond> = Vec::new();
    for key in &keys {
        let cond = g1_condition(key, workers, cap)
            .unwrap_or_else(|| panic!("--conds: no condition {key:?} (see `g1_condition`)"));
        if !conds.iter().any(|c| c.key == cond.key) {
            conds.push(cond);
        }
    }
    match knob_settings(args) {
        Some(settings) => conds
            .into_iter()
            .flat_map(|c| {
                if c.counts_up() {
                    settings
                        .iter()
                        .map(|k| G1Cond {
                            key: leak(format!("{}{}", c.key, k.suffix)),
                            knobs: Some(k.clone()),
                            ..c.clone()
                        })
                        .collect::<Vec<_>>()
                } else {
                    vec![c]
                }
            })
            .collect(),
        None => conds,
    }
}

/// The measuring knob's variable (ADR-032 D.4's amendment, slice WS-R1P.7, the owner's decision
/// D105): the count-up's salt in per mille of its scratch graph's words, read by the measuring
/// builds `count-up-knobs` of `manytalk` and of this bench (`mt_heap::count_up::SALT_KNOB`).
const SALT_KNOB: &str = "MANYTALK_COUNT_UP_SALT";

/// The second knob's variable (slice WS-R1P.8): the knee copy's whole multiple of its size as
/// built, read by the same measuring builds (`mt_heap::count_up::KNEE_TIMES_KNOB`).
const KNEE_TIMES_KNOB: &str = "MANYTALK_COUNT_UP_KNEE_TIMES";

/// The third knob's variable (slice WS-R1P.8, the integrator's second hypothesis): the scratch
/// pages' reference stride, a divisor of 64, read by the same measuring builds
/// (`mt_heap::count_up::REF_STRIDE_KNOB`).
const REF_STRIDE_KNOB: &str = "MANYTALK_COUNT_UP_REF_STRIDE";

/// The fourth knob's variable (slice WS-R1P.8, the integrator's third hypothesis): the scratch
/// heap's own `nil`, which its empty slots refer to (`mt_heap::count_up::NIL_KNOB`).
const NIL_KNOB: &str = "MANYTALK_COUNT_UP_NIL";

/// The probe's variable (the owner's decision D108; slice WS-R1P.9): the session's full
/// collections over 64 MiB live try the count-up's next step and keep it where it copies at least
/// 5 % faster per live word (`mt_heap::count_up::PROBE_KNOB`, `GcProbe`).
const PROBE_KNOB: &str = "MANYTALK_GC_PROBE";

/// `--knees a,b,…` (slice WS-R1P.8): the knee copy's whole multiples each counting condition of
/// grids G10 and G11 and the `prelude` row is read at — the condition `default` becomes
/// `default@1x`, `default@2x`, … with `MANYTALK_COUNT_UP_KNEE_TIMES` set —; `None` without the
/// option. Each is checked to be from 1 to 16, the knob's bound (`count_up::MAX_KNEE_TIMES`).
fn knees(args: &Args) -> Option<Vec<&'static str>> {
    let list = args.option("knees")?;
    Some(
        list.split(',')
            .map(|s| {
                assert!(
                    s.parse::<u32>()
                        .is_ok_and(|n| (1..=mt_heap::count_up::MAX_KNEE_TIMES).contains(&n)),
                    "--knees takes whole multiples from 1 to 16, not {s:?}"
                );
                leak(s.to_string())
            })
            .collect(),
    )
}

/// One variant of the measuring build's knobs (slices WS-R1P.7, WS-R1P.8 and WS-R1P.9): the
/// suffix its names read under — `@250` a salt share, `@4x` a knee multiple, `@s8` a reference
/// stride, `@nil` the scratch's own `nil`, `@probe` the probe of more threads (D108), `@off` none
/// of them, `@250+4x`, `@4x+s8`, `@1x+nil` together — and the knobs it sets.
#[derive(Clone, Debug)]
struct KnobSetting {
    suffix: &'static str,
    salt: Option<&'static str>,
    knee: Option<&'static str>,
    stride: Option<&'static str>,
    nil: bool,
    probe: bool,
}

impl KnobSetting {
    /// The variables it sets.
    fn env(&self) -> Vec<(&'static str, &'static str)> {
        let mut env = Vec::new();
        if let Some(s) = self.salt {
            env.push((SALT_KNOB, s));
        }
        if let Some(k) = self.knee {
            env.push((KNEE_TIMES_KNOB, k));
        }
        if let Some(k) = self.stride {
            env.push((REF_STRIDE_KNOB, k));
        }
        if self.nil {
            env.push((NIL_KNOB, "1"));
        }
        if self.probe {
            env.push((PROBE_KNOB, "1"));
        }
        env
    }

    /// Its words in the tables' headings.
    fn shown(&self) -> String {
        let mut parts = Vec::new();
        if let Some(s) = self.salt {
            parts.push(format!("the salt at {s} per mille"));
        }
        if let Some(k) = self.knee {
            parts.push(format!("the knee copy {k} times its size as built"));
        }
        if let Some(k) = self.stride {
            parts.push(format!("the pages' references every {k} slots"));
        }
        if self.nil {
            parts.push("the empty slots referring to the scratch's own nil".to_string());
        }
        if self.probe {
            parts.push("the probe of more threads on the observed collections".to_string());
        }
        if parts.is_empty() {
            parts.push("the build's own knobs".to_string());
        }
        parts.join(", ")
    }
}

/// `--knobs a,b,…` (slice WS-R1P.8): the variants listed one by one, each its tokens joined by
/// `+` — a per mille the salt's share (`250`), `<n>x` the knee copy's multiple (`4x`), `s<k>` the
/// pages' reference stride (`s8`), `nil` the scratch's own `nil`, `probe` the probe of more
/// threads (slice WS-R1P.9, D108; `MANYTALK_GC_PROBE=1`), `off` no knob at all —, its suffix `@`
/// and the item as given (`default@4x+s8`, `default@off`, `par@probe`); a
/// knob a variant leaves out is the build's own. Not combined with `--salts` or `--knees`.
fn listed_knobs(args: &Args) -> Option<Vec<KnobSetting>> {
    let list = args.option("knobs")?;
    assert!(
        args.option("salts").is_none() && args.option("knees").is_none(),
        "--knobs lists the variants itself: not with --salts or --knees"
    );
    Some(
        list.split(',')
            .map(|item| {
                let mut k = KnobSetting {
                    suffix: leak(format!("@{item}")),
                    salt: None,
                    knee: None,
                    stride: None,
                    nil: false,
                    probe: false,
                };
                for token in item.split('+') {
                    if token == "nil" {
                        k.nil = true;
                    } else if token == "probe" {
                        k.probe = true;
                    } else if token == "off" {
                        // No knob: the build's own count-up and no probe.
                    } else if let Some(n) = token.strip_suffix('x') {
                        assert!(
                            n.parse::<u32>()
                                .is_ok_and(|n| (1..=mt_heap::count_up::MAX_KNEE_TIMES).contains(&n)),
                            "--knobs: a knee multiple from 1 to 16, not {token:?}"
                        );
                        k.knee = Some(leak(n.to_string()));
                    } else if let Some(n) = token.strip_prefix('s') {
                        assert!(
                            n.parse::<usize>().is_ok_and(|n| n >= 1
                                && mt_heap::count_up::PAGE_REF_STRIDE.is_multiple_of(n)),
                            "--knobs: a reference stride dividing 64, not {token:?}"
                        );
                        k.stride = Some(leak(n.to_string()));
                    } else {
                        assert!(
                            token.parse::<u32>().is_ok_and(|p| p <= 700),
                            "--knobs: a salt per mille from 0 to 700, not {token:?}"
                        );
                        k.salt = Some(leak(token.to_string()));
                    }
                }
                k
            })
            .collect(),
    )
}

/// The variants `--salts` and `--knees` ask (every salt share at every knee multiple), in the
/// order given; `None` with neither.
fn knob_settings(args: &Args) -> Option<Vec<KnobSetting>> {
    if let Some(listed) = listed_knobs(args) {
        return Some(listed);
    }
    let (salts, knees) = (salts(args), knees(args));
    if salts.is_none() && knees.is_none() {
        return None;
    }
    let salts: Vec<Option<&'static str>> =
        salts.map_or(vec![None], |v| v.into_iter().map(Some).collect());
    let knees: Vec<Option<&'static str>> =
        knees.map_or(vec![None], |v| v.into_iter().map(Some).collect());
    let mut settings = Vec::new();
    for &salt in &salts {
        for &knee in &knees {
            let suffix = match (salt, knee) {
                (Some(s), None) => format!("@{s}"),
                (None, Some(k)) => format!("@{k}x"),
                (Some(s), Some(k)) => format!("@{s}+{k}x"),
                (None, None) => String::new(),
            };
            settings.push(KnobSetting {
                suffix: leak(suffix),
                salt,
                knee,
                stride: None,
                nil: false,
                probe: false,
            });
        }
    }
    Some(settings)
}

/// That `binary` reads every knob `args` asks for (`assert_knob`).
fn assert_knobs(args: &Args, binary: &Path) {
    for k in knob_settings(args).unwrap_or_default() {
        for (name, _) in k.env() {
            assert_knob(binary, name);
        }
    }
}

/// `--salts a,b,…` (slice WS-R1P.7): the salt shares in per mille each counting condition of grids
/// G10 and G11 and the `prelude` row is read at — the condition `default` becomes `default@a`,
/// `default@b`, … with `MANYTALK_COUNT_UP_SALT` set —; `None` without the option. Each share is
/// checked to be a per mille of at most 700, the knob's bound.
fn salts(args: &Args) -> Option<Vec<&'static str>> {
    let list = args.option("salts")?;
    Some(
        list.split(',')
            .map(|s| {
                assert!(
                    s.parse::<u32>().is_ok_and(|p| p <= 700),
                    "--salts takes per mille from 0 to 700, not {s:?}"
                );
                leak(s.to_string())
            })
            .collect(),
    )
}

/// A string kept for the bench's life (the conditions' generated names and values).
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// With `--salts` or `--knees`, that `binary` is a measuring build `count-up-knobs` — that it
/// names the knob's variable `knob`, which no other build does —, so that no variant is read on a
/// build that ignores it (slices WS-R1P.7 and WS-R1P.8); the bench's own count-up must be built
/// so too.
fn assert_knob(binary: &Path, knob: &str) {
    let bytes = std::fs::read(binary).expect("the binary reads");
    assert!(
        bytes.windows(knob.len()).any(|w| w == knob.as_bytes()),
        "--salts and --knees need a `count-up-knobs` build: {} does not read {knob}",
        binary.display()
    );
}

/// The record a counting-up build's doit adds to its answer (ADR-032 D.4, D.5; question 5):
/// `RuntimeDiagnostics copyThreads`' knee, V₀ in words, the count-up's µs (−1 without one), why
/// it ended (its index in `#(#knee #cores #budget #noBreakEven #oneCore #refused #memory)`, 0
/// without one), the last collection's threads and offered threads, the observed collections,
/// the last slowdown in per mille (−1 before one) and the mismatch (1 or 0). Since slice
/// WS-R1P.9 (D108), the probe's field after them (the thirteenth since slice WS-LS2) — the count
/// in use, the step armed (0 none), whether it ended (1 or 0), the probes and those kept, the observed collections passed
/// over for an open attempt's chunk, and the first three probes each
/// as its collection, threads, live words, pause in ns, the comparison's collection, threads,
/// live words and pause, the gain in per mille and the outcome's index in `#(#kept #back
/// #void)` —, every one −1 where the record has no probe field (the probe off, the shipped
/// build) or the probe is missing.
const G1_COPY_THREADS: &str = "([ :ct | { ct at: 1. ct at: 2. (ct at: 4) ifNil: [ -1 ]. \
     #(#knee #cores #budget #noBreakEven #oneCore #refused #memory) indexOf: (ct at: 5). \
     ct at: 7. ct at: 8. ct at: 9. (ct at: 10) ifNil: [ -1 ]. (ct at: 11) ifTrue: [ 1 ] ifFalse: [ 0 ]. \
     ([ :rec | ct size < 13 \
         ifTrue: [ { -1. -1. -1. -1. -1. -1. rec value: nil. rec value: nil. rec value: nil } ] \
         ifFalse: [ | p ps | p := ct at: 13. ps := p at: 4. \
             { p at: 1. p at: 2. (p at: 3) ifTrue: [ 1 ] ifFalse: [ 0 ]. ps size. \
               (ps select: [ :r | (r at: 11) = #kept ]) size. p at: 5. \
               rec value: (ps size >= 1 ifTrue: [ ps at: 1 ] ifFalse: [ nil ]). \
               rec value: (ps size >= 2 ifTrue: [ ps at: 2 ] ifFalse: [ nil ]). \
               rec value: (ps size >= 3 ifTrue: [ ps at: 3 ] ifFalse: [ nil ]) } ] ] \
       value: [ :r | r isNil \
         ifTrue: [ { -1. -1. -1. -1. -1. -1. -1. -1. -1. -1 } ] \
         ifFalse: [ { r at: 1. r at: 2. r at: 4. r at: 5. r at: 6. r at: 7. r at: 8. r at: 9. \
             r at: 10. #(#kept #back #void) indexOf: (r at: 11) } ] ]) } ] \
     value: RuntimeDiagnostics copyThreads)";

/// The names of [`G1_COPY_THREADS`]' fields in the lines.
const G1_COPY_THREADS_FIELDS: [&str; 45] = [
    "knee",
    "v0_words",
    "countup_us",
    "ended",
    "last_threads",
    "last_planned",
    "observed",
    "slowdown_permille",
    "mismatch",
    "probe_in_use",
    "probe_armed",
    "probe_ended",
    "probes",
    "probes_kept",
    "probes_passed",
    "p1_n",
    "p1_threads",
    "p1_live_words",
    "p1_pause_ns",
    "p1_base_n",
    "p1_base_threads",
    "p1_base_live_words",
    "p1_base_pause_ns",
    "p1_gain_permille",
    "p1_outcome",
    "p2_n",
    "p2_threads",
    "p2_live_words",
    "p2_pause_ns",
    "p2_base_n",
    "p2_base_threads",
    "p2_base_live_words",
    "p2_base_pause_ns",
    "p2_gain_permille",
    "p2_outcome",
    "p3_n",
    "p3_threads",
    "p3_live_words",
    "p3_pause_ns",
    "p3_base_n",
    "p3_base_threads",
    "p3_base_live_words",
    "p3_base_pause_ns",
    "p3_gain_permille",
    "p3_outcome",
];

/// Rung 10's sample as WS-P8.0e wrote it ([`ladder_doit`], forked), with G.1's addition, fixed
/// before any reading (ADR-032 G.1, question 14): one collection requested after the loop's
/// readings, the retained heap still live, so that a cell without a loop collection reads its
/// pause number from a steady-state collection of the same heap; and for a build that counts up
/// the copy threads' record after its readings ([`G1_COPY_THREADS`]).
fn g10_doit(cell: LadderCell, copy_threads: bool) -> String {
    let after = "c1 := RuntimeDiagnostics collections.";
    let doit = ladder_doit(cell, false);
    let at = doit.rfind(after).expect("rung 10's readings") + after.len();
    let doit = format!(
        "{} RuntimeDiagnostics collectGarbage.{}",
        &doit[..at],
        &doit[at..]
    );
    // Slice WS-Z5r (as WS-Z3r's, ADR-033 D.1's pause number): the collections and the pause, in
    // µs, the request after the loop took, the answer's seventh and eighth values.
    let end = "c1 at: 5 }";
    let at = doit.rfind(end).expect("rung 10's answer");
    let request = "(RuntimeDiagnostics collections at: 1) - (c1 at: 1). \
         (((RuntimeDiagnostics collections at: 2) - (c1 at: 2)) * 1000) rounded";
    let threads = if copy_threads {
        format!(". {G1_COPY_THREADS}")
    } else {
        String::new()
    };
    format!(
        "{}c1 at: 5. {request}{threads} }}{}",
        &doit[..at],
        &doit[at + end.len()..]
    )
}

/// Runs `doit` on `manytalk` with `flags` and `env` (and `MANYTALK_GC_LOG` naming `log`), and
/// answers the integers it printed; a failed run fails the bench.
fn g1_doit_run(
    manytalk: &Path,
    image: &Path,
    flags: &[String],
    env: &[(&str, &str)],
    doit: &str,
    log: Option<&Path>,
) -> Vec<f64> {
    let (values, exit) = g1_doit_status(manytalk, image, flags, env, doit, log);
    assert!(
        exit.status == 0 && !values.is_empty(),
        "{flags:?} {env:?} {doit}\nanswered: {}",
        exit.text
    );
    values
}

/// What a run of grids G10 and G11 left besides its answer (slice WS-P10.1; ADR-034 E.1, E.5
/// (iii)): its exit status, the peak memory footprint and the maximum resident set that
/// `/usr/bin/time -l` reported (bytes; NaN where not read, without `--footprint on` or where no
/// wrapper runs: [`footprint_prefix`], slice WS-P10.2), and its standard output's last line and
/// standard error's last lines (a refusal's or an out of memory's report).
#[derive(Clone, Debug)]
struct G1Exit {
    status: i32,
    footprint: f64,
    rss: f64,
    text: String,
}

impl G1Exit {
    /// `status S footprint_b F rss_b R`, and the last line of standard error when it failed.
    fn shown(&self) -> String {
        let mut s = format!(
            "status {} footprint_b {} rss_b {}",
            self.status, self.footprint, self.rss
        );
        if self.status != 0 {
            let tail = self
                .text
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty() && !l.starts_with(char::is_whitespace))
                .unwrap_or("")
                .chars()
                .take(160)
                .collect::<String>();
            s.push_str(&format!(" tail {tail:?}"));
        }
        s
    }
}

/// Whether `--footprint on` asked every run of grids G10 and G11 for its peak memory footprint
/// (macOS's `/usr/bin/time -l`; slice WS-P10.1, E.1's memory). Since slice WS-P10.2 also the
/// `m6` and `switch` rows' runs, and on Linux and Windows ([`footprint_prefix`]).
static FOOTPRINT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// `--footprint-wrapper "PROGRAM ARGS…"` (slice WS-P10.2): its words separated by `|` where it has
/// one (a path with a space), else by spaces.
static FOOTPRINT_WRAPPER: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// The command that runs a binary under `--footprint on`, its program and the arguments before the
/// binary (slice WS-P10.2; ADR-034 E.1's memory on x86-64): `--footprint-wrapper`'s where given —
/// on Windows the slice's `peakmem.py`, whose standard error reports the process's peak private
/// commit as `/usr/bin/time -l`'s peak memory footprint and its peak working set as its maximum
/// resident set (`GetProcessMemoryInfo` after it exits) —, else `/usr/bin/time -l` on macOS (its
/// peak memory footprint and maximum resident set) and `/usr/bin/time -v` on Linux (GNU time's
/// maximum resident set, for both); `None` elsewhere or without the program.
fn footprint_prefix() -> Option<(PathBuf, Vec<String>)> {
    if let Some((program, rest)) = FOOTPRINT_WRAPPER.get().and_then(|w| w.split_first()) {
        return Some((PathBuf::from(program), rest.to_vec()));
    }
    let flag = if cfg!(target_os = "macos") {
        "-l"
    } else if cfg!(target_os = "linux") {
        "-v"
    } else {
        return None;
    };
    let time = PathBuf::from("/usr/bin/time");
    time.exists().then(|| (time, vec![flag.to_string()]))
}

/// Whether runs read their peak memory: `--footprint on` and a wrapper for this system.
fn footprint_on() -> bool {
    FOOTPRINT.get().copied().unwrap_or(false) && footprint_prefix().is_some()
}

/// A command for `binary`, under [`footprint_prefix`]'s wrapper when [`footprint_on`] (slice
/// WS-P10.2): the caller adds the binary's own arguments.
fn footprint_command(binary: &Path) -> std::process::Command {
    match footprint_prefix().filter(|_| footprint_on()) {
        Some((program, args)) => {
            let mut c = std::process::Command::new(program);
            c.args(args).arg(binary);
            c
        }
        None => std::process::Command::new(binary),
    }
}

/// The peak memory footprint and maximum resident set size (bytes) the wrapper reported in `text`
/// ([`time_memory`]: macOS's `-l` lines, the Windows wrapper's in their form, Linux's `-v` maximum
/// resident set for both); NaN for either not there.
fn time_l(text: &str) -> (f64, f64) {
    time_memory(text)
}

/// [`g1_doit_run`] without its assertion (slice WS-P10.1): the integers of the answer's last line
/// and the run's [`G1Exit`], under [`footprint_prefix`]'s wrapper with `--footprint on`. A tight
/// condition's run may end out of memory or refused (E.1 (d)).
fn g1_doit_status(
    manytalk: &Path,
    image: &Path,
    flags: &[String],
    env: &[(&str, &str)],
    doit: &str,
    log: Option<&Path>,
) -> (Vec<f64>, G1Exit) {
    let timed = footprint_on();
    let (mut run, warmed) = match footprint_prefix().filter(|_| timed) {
        Some((program, args)) => {
            let (mut r, w) = Doit::new(&program, doit);
            r.command().args(args).arg(manytalk);
            (r, w)
        }
        None => Doit::new(manytalk, doit),
    };
    run.command()
        .arg("run")
        .arg("--reference")
        .arg("--image")
        .arg(image)
        .args(flags)
        .arg("--eval")
        .arg(&warmed)
        .env("MT_PAD", "x".repeat(support::inherited_pad()));
    for (k, v) in env {
        run.command().env(k, v);
    }
    if let Some(file) = log {
        run.command().env("MANYTALK_GC_LOG", file);
    }
    let out = run.output().expect("manytalk runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let values = integers(text.lines().last().unwrap_or(""));
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    let (footprint, rss) = if timed {
        time_l(&err)
    } else {
        (f64::NAN, f64::NAN)
    };
    let exit = G1Exit {
        status: out.status.code().unwrap_or(-1),
        footprint,
        rss,
        text: format!("{}\n{err}", text.lines().last().unwrap_or("")),
    };
    (values, exit)
}

/// `--tight-timeout S` (slice WS-P10.1): the longest a tight condition's rung 11 run may take, 900 s
/// by default.
static TIGHT_TIMEOUT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

fn tight_timeout() -> std::time::Duration {
    std::time::Duration::from_secs(TIGHT_TIMEOUT.get().copied().unwrap_or(900))
}

/// Runs `c` with its output captured, stopping its process group when it passes `limit`: the output
/// and whether it was stopped. The group is the command's own (on Unix a new group, so that
/// `/usr/bin/time`'s child goes with it).
fn output_within(
    c: &mut std::process::Command,
    limit: std::time::Duration,
) -> (std::process::Output, bool) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    c.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let child = c.spawn().expect("manytalk starts");
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let (out, stopped) = match rx.recv_timeout(limit) {
        Ok(out) => (out, false),
        Err(_) => {
            // Our own child's group, by the pid we hold.
            #[cfg(unix)]
            let _ = std::process::Command::new("kill")
                .args(["-KILL", &format!("-{pid}")])
                .status();
            #[cfg(not(unix))]
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .status();
            (rx.recv().expect("the run's output"), true)
        }
    };
    let _ = handle.join();
    (out.expect("the run's output"), stopped)
}

/// The timed rounds of grids G10 and G11: `--runs`, or none with `--timed off` (slice WS-P10.1:
/// a cell read from its `gc-log` runs alone).
fn g1_timed_rounds(args: &Args) -> usize {
    if args.option("timed") == Some("off") {
        0
    } else {
        args.runs
    }
}

/// E.1 (d)'s ceiling in KiB (slice WS-P10.1): `factor` times `peak_words` words of 8 bytes,
/// rounded up to a KiB, the unit `--heap-limit` takes.
fn tight_limit_kib(factor: f64, peak_words: u64) -> u64 {
    (factor * peak_words as f64 * 8.0 / 1024.0).ceil() as u64
}

/// `--peaks S=W,T1=W,…,F=W,F1=W,R10-128=W,…` (slice WS-P10.1, E.1 (d)): each counted sample's peak
/// live words, by rung 11's program label and rung 10's `R10-<MiB>`, read before any timed reading
/// from untimed `gc-log` runs at the default (the largest `copied_words` of either executor).
fn g1_peak(args: &Args, label: &str) -> Option<u64> {
    args.option("peaks")?.split(',').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k.trim() == label).then(|| v.trim().parse().ok()).flatten()
    })
}

/// `name value` pairs of a doit's answer for the lines.
fn g1_values(names: &[&str], values: &[f64]) -> String {
    names
        .iter()
        .zip(values)
        .map(|(n, v)| format!("{n} {v}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Grids G10 and G11 (ADR-032 G.1 and question 5; the brief of slice WS-P9.1, fixed before any
/// reading). The section prints every run and every collection; the slice's tools make the
/// tables from these lines (`rawg10:`, `logg10:`, `ctg10:`, `rawg11:`, `logrung11:`, `logg11:`).
fn g1_grids(cli: &Cli, args: &Args, scratch: &Path) {
    let grid = args.option("grid").unwrap_or("");
    let wants = |g: &str| grid.split(',').any(|n| n == g);
    let builds = g1_builds(cli, args);
    let conds: Vec<G1Cond> = g1_conditions(args)
        .into_iter()
        .filter(|c| c.build < builds.len())
        .collect();
    let log_runs: usize = args
        .option("log-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    assert_knobs(args, &builds[0].manytalk);
    if let Some(log) = &builds[0].log {
        assert_knobs(args, log);
    }
    let mut br = Bracketer::from_args(args);
    std::fs::create_dir_all(scratch).expect("the scratch directory");
    // Slice WS-P10.1: every run's peak memory footprint (E.1's memory) with `--footprint on`.
    let _ = FOOTPRINT.set(args.option("footprint") == Some("on"));
    if let Some(t) = args.option("tight-timeout").and_then(|v| v.parse().ok()) {
        let _ = TIGHT_TIMEOUT.set(t);
    }
    if let Some(peaks) = args.option("peaks") {
        println!("\nPeaks (live words, E.1 (d)'s ceilings' unit): {peaks}.");
    }
    println!(
        "\nBuilds: {}. Conditions: {}. {} timed runs (`--runs-long` for the cells `--long` names), {log_runs} `gc-log` runs a cell and condition; the conditions' order reversed every other round.",
        builds
            .iter()
            .map(|b| format!(
                "{} {} (gc-log {}; image {}; corpus {})",
                b.name,
                b.manytalk.display(),
                b.log
                    .as_ref()
                    .map_or("-".to_string(), |l| l.display().to_string()),
                b.image.display(),
                b.corpus.display()
            ))
            .collect::<Vec<_>>()
            .join("; "),
        conds
            .iter()
            .map(|c| format!(
                "{} = {} {:?}{}",
                c.key,
                builds[c.build].name,
                c.flags(Some(0), None),
                c.env()
                    .iter()
                    .map(|(k, v)| format!(" {k}={v}"))
                    .collect::<String>()
            ))
            .collect::<Vec<_>>()
            .join("; "),
        args.runs
    );
    let mut brackets: LadderBrackets = Vec::new();
    if wants("g10") {
        g10(
            &builds,
            &conds,
            args,
            log_runs,
            scratch,
            &mut br,
            &mut brackets,
        );
    }
    if wants("g11") {
        let conds: Vec<G1Cond> = conds.iter().filter(|c| !c.held).cloned().collect();
        g11(
            &builds,
            &conds,
            args,
            log_runs,
            scratch,
            &mut br,
            &mut brackets,
        );
    }
    print_brackets(&brackets, &br);
}

/// Grid G10: rung 10's churn (and, with `--samples churn,unchanged`, its unchanged control) over
/// 128 MiB, 512 MiB and 1 GiB, forked, under every condition; one warm-up run of each, the timed
/// rounds (each cell's round over its conditions bracketed as one), then the `gc-log` runs.
/// `--mibs a,b,…` takes any retained sizes (since slice WS-P9.2 ADR-033 E.5's ladder, for example
/// 128, 256, 512, 1 024, 2 048 and 4 096 MiB: the largest live heap whose full copy stays under 50
/// ms); a held condition reads only the sizes WS-P8.5 held, and a pair without a held heap is left
/// out, the grid's line naming it.
#[allow(clippy::too_many_arguments)]
fn g10(
    builds: &[G1Build],
    conds: &[G1Cond],
    args: &Args,
    log_runs: usize,
    scratch: &Path,
    br: &mut Bracketer,
    brackets: &mut LadderBrackets,
) {
    let mibs: Vec<u64> = args
        .option("mibs")
        .map(|l| l.split(',').filter_map(|w| w.parse().ok()).collect())
        .unwrap_or_else(|| LADDER_RUNG10_HEAPS.iter().map(|(m, _)| *m).collect());
    let samples: Vec<Rung10> = args
        .option("samples")
        .unwrap_or("churn")
        .split(',')
        .filter_map(|s| match s {
            "churn" => Some(Rung10::Churn),
            "unchanged" => Some(Rung10::Unchanged),
            _ => None,
        })
        .collect();
    let mut cells = Vec::new();
    for &mib in &mibs {
        for &sample in &samples {
            cells.push(LadderCell {
                bytes: LADDER_RUNG10_BYTES,
                iterations: args.scaled(LADDER_RUNG10_ITERATIONS),
                limit_mib: None,
                form: LadderForm::Rung10 {
                    sample,
                    mib,
                    forked: true,
                },
            });
        }
    }
    let held_at = |cell: &LadderCell| -> Option<u64> {
        let LadderForm::Rung10 { mib, .. } = cell.form else {
            return None;
        };
        LADDER_RUNG10_LIMITS
            .iter()
            .find(|(m, _)| *m == mib)
            .map(|(_, l)| l[0])
    };
    // A held condition reads only the heaps WS-P8.5 held: another size (E.5's ladder) has none.
    let applies = |cell: &LadderCell, cond: &G1Cond| !cond.held || held_at(cell).is_some();
    let left_out: Vec<String> = cells
        .iter()
        .flat_map(|cell| {
            conds
                .iter()
                .filter(|c| !applies(cell, c))
                .map(|c| format!("{} at {}", c.key, cell.label()))
        })
        .collect();
    println!(
        "\nGrid G10: {} cells: {}; held at {}.{}",
        cells.len(),
        cells
            .iter()
            .map(LadderCell::label)
            .collect::<Vec<_>>()
            .join("; "),
        cells
            .iter()
            .map(|c| format!("{} MiB", held_at(c).unwrap_or(0)))
            .collect::<Vec<_>>()
            .join(", "),
        if left_out.is_empty() {
            String::new()
        } else {
            format!(" Left out, no held heap: {}.", left_out.join("; "))
        }
    );
    // Slice WS-P10.1: a tight condition's sample by its peak (`--peaks`, `R10-<MiB>`).
    let peak_of = |cell: &LadderCell| -> Option<u64> {
        let LadderForm::Rung10 { mib, .. } = cell.form else {
            return None;
        };
        g1_peak(args, &format!("R10-{mib}"))
    };
    for cell in &cells {
        for cond in conds.iter().filter(|c| c.factor.is_some()) {
            assert!(
                peak_of(cell).is_some(),
                "{}: `--peaks` names no R10 peak for {}",
                cond.key,
                cell.label()
            );
        }
    }
    let run = |cell: LadderCell, cond: &G1Cond, log: Option<&Path>| -> (Vec<f64>, G1Exit) {
        let b = &builds[cond.build];
        let binary = match log {
            Some(_) => b.log.as_ref().expect("a gc-log binary"),
            None => &b.manytalk,
        };
        let flags = cond.flags(held_at(&cell), peak_of(&cell));
        let doit = g10_doit(cell, cond.counts_up());
        let (v, exit) = g1_doit_status(binary, &b.image, &flags, &cond.env(), &doit, log);
        // A tight condition may end out of memory or refused (E.1 (d)); any other must answer.
        assert!(
            cond.factor.is_some() || (exit.status == 0 && v.len() >= 6),
            "{flags:?} {doit}\nanswered: {}",
            exit.text
        );
        (v, exit)
    };
    // Slice WS-P10.1: `--timed off` reads the cells from their `gc-log` runs alone (no warm-up,
    // no timed round).
    let rounds = g1_timed_rounds(args);
    for &cell in &cells {
        for cond in conds.iter().filter(|c| applies(&cell, c) && rounds > 0) {
            let _ = run(cell, cond, None);
        }
    }
    br.forget();
    let first = brackets.len();
    for cell in &cells {
        brackets.push((format!("{} | G10", cell.label()), Vec::new()));
    }
    for round in 0..rounds {
        for (c, &cell) in cells.iter().enumerate() {
            let mut order: Vec<usize> = (0..conds.len())
                .filter(|&i| applies(&cell, &conds[i]))
                .collect();
            if round % 2 == 1 {
                order.reverse();
            }
            let (values, bracket) = br.run(|| {
                order
                    .iter()
                    .map(|&i| {
                        let started = Instant::now();
                        let v = run(cell, &conds[i], None);
                        (i, v, started.elapsed().as_secs_f64() * 1e3)
                    })
                    .collect::<Vec<_>>()
            });
            brackets[first + c].1.push(bracket);
            for (i, (v, exit), wall) in values {
                let cond = &conds[i];
                if exit.status != 0 || v.len() < 6 {
                    println!(
                        "rawg10: {} | {} | {} | round {round} | failed {} wall_ms {wall:.0} | bracket {}",
                        cell.label(),
                        cond.key,
                        builds[cond.build].name,
                        exit.shown(),
                        bracket.shown()
                    );
                    continue;
                }
                let run = LadderRun::from_values(&v);
                println!(
                    "rawg10: {} | {} | {} | round {round} | elapsed_ms {} collections {} pause_us {} max_pause_us {} live_words {} roots {} req_collections {} req_pause_us {} {} wall_ms {wall:.0} {} | bracket {}",
                    cell.label(),
                    cond.key,
                    builds[cond.build].name,
                    run.elapsed_ms,
                    run.collections,
                    run.pause_us,
                    run.max_pause_us,
                    run.live_words,
                    run.roots,
                    v.get(6).copied().unwrap_or(f64::NAN),
                    v.get(7).copied().unwrap_or(f64::NAN),
                    g1_values(&G1_COPY_THREADS_FIELDS, v.get(8..).unwrap_or(&[])),
                    exit.shown(),
                    bracket.shown()
                );
            }
        }
    }
    let file = scratch.join("g10.gclog");
    for &cell in &cells {
        for cond in conds.iter().filter(|c| applies(&cell, c)) {
            if builds[cond.build].log.is_none() {
                continue;
            }
            for r in 0..log_runs {
                let _ = std::fs::remove_file(&file);
                let started = Instant::now();
                let (v, exit) = run(cell, cond, Some(&file));
                let wall = started.elapsed().as_secs_f64() * 1e3;
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let _ = std::fs::remove_file(&file);
                println!(
                    "ctg10: {} | {} | {} | run {r} | {}",
                    cell.label(),
                    cond.key,
                    builds[cond.build].name,
                    g1_values(&G1_COPY_THREADS_FIELDS, v.get(8..).unwrap_or(&[]))
                );
                // Slice WS-P10.1: the log run's own answer and exit (a tight cell's outcome).
                println!(
                    "exitg10: {} | {} | {} | run {r} | values {} wall_ms {wall:.0} {}",
                    cell.label(),
                    cond.key,
                    builds[cond.build].name,
                    v.iter()
                        .take(6)
                        .map(|x| format!("{x}"))
                        .collect::<Vec<_>>()
                        .join(","),
                    exit.shown()
                );
                for line in par_log_lines(&text) {
                    println!(
                        "logg10: {} | {} | {} | run {r} | {line}",
                        cell.label(),
                        cond.key,
                        builds[cond.build].name
                    );
                }
            }
        }
    }
}

/// The `gc-log` lines of `text` without their prefix, every field as the build wrote it.
fn par_log_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|l| l.strip_prefix("gc-log: "))
        .filter(|l| l.starts_with("n="))
        .collect()
}

/// Runs rung 11's `program` on `binary` (the build's shipped or `gc-log` binary, over its image
/// and corpus) under `cond`, with `MANYTALK_GC_LOG` naming `log`: its wall time in ms and its
/// outcome.
fn g11_run(
    b: &G1Build,
    binary: &Path,
    program: &Program,
    cond: &G1Cond,
    log: Option<&Path>,
    peak: Option<u64>,
) -> (f64, Outcome11, G1Exit) {
    // Slice WS-P10.1: under `/usr/bin/time -l` with `--footprint on` (E.1's memory), and a tight
    // condition's ceiling from the program's peak (`peak`; none for the base `run --eval nil`).
    let timed = footprint_on();
    let mut c = footprint_command(binary);
    c.args(program.argv(&b.image, &b.corpus))
        .args(cond.flags(None, peak));
    for (k, v) in cond.env() {
        c.env(k, v);
    }
    if let Some(file) = log {
        c.env("MANYTALK_GC_LOG", file);
    }
    let started = Instant::now();
    // A tight condition's run is stopped at `--tight-timeout` (slice WS-P10.1): the base's out of
    // memory inside a lease fails test after test and may collect for many minutes.
    let (out, stopped) = if cond.factor.is_some() {
        output_within(&mut c, tight_timeout())
    } else {
        (c.output().expect("manytalk runs"), false)
    };
    let elapsed = started.elapsed().as_secs_f64() * 1e3;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut err = String::from_utf8_lossy(&out.stderr).into_owned();
    if stopped {
        err.push_str(&format!(
            "\nstopped at the tight timeout, {} s\n",
            tight_timeout().as_secs()
        ));
    }
    text.push_str(&err);
    let status = out.status.code().unwrap_or(-1);
    let (footprint, rss) = if timed {
        time_l(&err)
    } else {
        (f64::NAN, f64::NAN)
    };
    let exit = G1Exit {
        status,
        footprint,
        rss,
        text: err,
    };
    (elapsed, outcome11(status, &text), exit)
}

/// Grid G11: rung 11's eight programs (S, T1 to T5 by `--classes`, F, F1; `--programs` narrows
/// them) under every condition but the held ones: in every round each condition's base `run
/// --eval nil` (bracketed together), then each program under each condition, each run bracketed;
/// then the `gc-log` runs. `--long F/default,…` names the cells of `--runs-long` rounds.
#[allow(clippy::too_many_arguments)]
fn g11(
    builds: &[G1Build],
    conds: &[G1Cond],
    args: &Args,
    log_runs: usize,
    scratch: &Path,
    br: &mut Bracketer,
    brackets: &mut LadderBrackets,
) {
    let classes: Vec<String> = args
        .option("classes")
        .map(|l| l.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let only: Option<Vec<String>> = args
        .option("programs")
        .map(|l| l.split(',').map(str::to_string).collect());
    let mut programs = vec![Program::Suite];
    programs.extend(
        classes
            .iter()
            .enumerate()
            .map(|(i, c)| Program::Class(i + 1, c.clone())),
    );
    programs.extend([Program::Fixpoint, Program::FixpointPackage]);
    programs.retain(|p| only.as_ref().is_none_or(|o| o.contains(&p.label())));
    let long: Vec<String> = args
        .option("long")
        .map(|l| l.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let runs_long: usize = args
        .option("runs-long")
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let key = |p: &Program, c: &G1Cond| format!("{}/{}", p.label(), c.key);
    let timed = g1_timed_rounds(args);
    let runs_of = |p: &Program, c: &G1Cond| {
        if timed == 0 {
            0
        } else if long.iter().any(|l| key(p, c).starts_with(l.as_str())) {
            runs_long
        } else {
            timed
        }
    };
    println!(
        "\nGrid G11: programs {}; conditions {}.",
        programs
            .iter()
            .map(Program::shown)
            .collect::<Vec<_>>()
            .join("; "),
        conds.iter().map(|c| c.key).collect::<Vec<_>>().join(", ")
    );
    // Slice WS-P10.1: a tight condition's ceiling from the program's peak (`--peaks`).
    let peak = |p: &Program, c: &G1Cond| -> Option<u64> {
        if *p == Program::Base || c.factor.is_none() {
            return None;
        }
        let v = g1_peak(args, &p.label());
        assert!(
            v.is_some(),
            "{}: `--peaks` names no peak for {}",
            c.key,
            p.label()
        );
        v
    };
    for cond in conds {
        let b = &builds[cond.build];
        let _ = g11_run(b, &b.manytalk, &Program::Base, cond, None, None);
    }
    br.forget();
    let first = brackets.len();
    brackets.push(("G11 bases".to_string(), Vec::new()));
    let mut cells: Vec<(Program, usize)> = Vec::new();
    for p in &programs {
        for (i, cond) in conds.iter().enumerate() {
            cells.push((p.clone(), i));
            brackets.push((key(p, cond), Vec::new()));
        }
    }
    let rounds = cells
        .iter()
        .map(|(p, i)| runs_of(p, &conds[*i]))
        .max()
        .unwrap_or(0);
    for round in 0..rounds {
        let mut order: Vec<usize> = (0..conds.len()).collect();
        if round % 2 == 1 {
            order.reverse();
        }
        let (values, bracket) = br.run(|| {
            order
                .iter()
                .map(|&i| {
                    let b = &builds[conds[i].build];
                    (
                        i,
                        g11_run(b, &b.manytalk, &Program::Base, &conds[i], None, None),
                    )
                })
                .collect::<Vec<_>>()
        });
        brackets[first].1.push(bracket);
        for (i, (ms, o, exit)) in values {
            println!(
                "rawg11: base | {} | {} | round {round} | elapsed_ms {ms:.3} status {} footprint_b {} | bracket {}",
                conds[i].key,
                builds[conds[i].build].name,
                o.status,
                exit.footprint,
                bracket.shown()
            );
        }
        for p in &programs {
            for &i in &order {
                let cond = &conds[i];
                if round >= runs_of(p, cond) {
                    continue;
                }
                let b = &builds[cond.build];
                let ((ms, o, exit), bracket) =
                    br.run(|| g11_run(b, &b.manytalk, p, cond, None, peak(p, cond)));
                let at = cells
                    .iter()
                    .position(|(q, j)| q == p && *j == i)
                    .expect("the cell");
                brackets[first + 1 + at].1.push(bracket);
                println!(
                    "rawg11: {} | {} | {} | round {round} | elapsed_ms {ms:.3} status {} counts {} {} {} {} own_s {} {} | bracket {}",
                    p.label(),
                    cond.key,
                    b.name,
                    o.status,
                    o.counts[0],
                    o.counts[1],
                    o.counts[2],
                    o.counts[3],
                    o.own_s,
                    exit.shown(),
                    bracket.shown()
                );
                for name in &o.failing {
                    println!(
                        "failg11: {} | {} | {} | round {round} | {name}",
                        p.label(),
                        cond.key,
                        b.name
                    );
                }
            }
        }
    }
    let file = scratch.join("g11.gclog");
    for p in &programs {
        for cond in conds {
            let b = &builds[cond.build];
            let Some(log) = &b.log else { continue };
            for r in 0..log_runs {
                let _ = std::fs::remove_file(&file);
                let (ms, o, exit) = g11_run(b, log, p, cond, Some(&file), peak(p, cond));
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let lines = par_log_lines(&text);
                println!(
                    "logrung11: {} | {} | {} | run {r} | elapsed_ms {ms:.3} status {} collections {} counts {} {} {} {} {}",
                    p.label(),
                    cond.key,
                    b.name,
                    o.status,
                    lines.len(),
                    o.counts[0],
                    o.counts[1],
                    o.counts[2],
                    o.counts[3],
                    exit.shown()
                );
                for line in lines {
                    println!(
                        "logg11: {} | {} | {} | run {r} | {line}",
                        p.label(),
                        cond.key,
                        b.name
                    );
                }
            }
        }
    }
    let _ = std::fs::remove_file(&file);
}

// ------------------------------------------------------------------------------------------
// G.2's new rows (ADR-032 G.2; slice WS-P9.1): prelude, rule, shapes, idle and oversubscribed
// ------------------------------------------------------------------------------------------

/// Runs `binary` with `argv` and `env`: its wall time in ms, its standard output and error, and
/// whether it exited 0.
fn g2_command(binary: &Path, argv: &[String], env: &[(&str, &str)]) -> (f64, String, bool) {
    let mut c = std::process::Command::new(binary);
    c.args(argv);
    for (k, v) in env {
        c.env(k, v);
    }
    let started = Instant::now();
    let out = c.output().expect("the command runs");
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (ms, text, out.status.success())
}

/// [`g2_command`] under `--footprint on`'s wrapper ([`footprint_command`]; slice WS-P10.2, the
/// `switch` row's peak memory on x86-64, the Windows arm's peak commit): also the peak memory
/// footprint and maximum resident set the wrapper reported (bytes; NaN without it).
fn g2_command_footprint(
    binary: &Path,
    argv: &[String],
    env: &[(&str, &str)],
) -> (f64, String, bool, (f64, f64)) {
    let mut c = footprint_command(binary);
    c.args(argv);
    for (k, v) in env {
        c.env(k, v);
    }
    let started = Instant::now();
    let out = c.output().expect("the command runs");
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr);
    text.push_str(&err);
    let memory = if footprint_on() {
        time_l(&err)
    } else {
        (f64::NAN, f64::NAN)
    };
    (ms, text, out.status.success(), memory)
}

/// The prelude's doit (G.2's `prelude` row): one requested collection of the image's heap after
/// the count-up, then `RuntimeDiagnostics copyThreads`' knee, V₀ in words, the count-up's µs, why
/// it ended (index into [`PRELUDE_ENDED`] less one), the collection's threads and offered threads,
/// the steps' count and each step's threads, words and ns.
const PRELUDE_DOIT: &str = "| ct | RuntimeDiagnostics collectGarbage. ct := RuntimeDiagnostics copyThreads. \
     { ct at: 1. ct at: 2. (ct at: 4) ifNil: [ -1 ]. \
       #(#knee #cores #budget #noBreakEven #oneCore #refused #memory) indexOf: (ct at: 5). \
       ct at: 7. ct at: 8. (ct at: 6) size. ct at: 6 }";

/// Why a count-up ended, by [`PRELUDE_DOIT`]'s index (0: no count-up).
const PRELUDE_ENDED: [&str; 8] = [
    "none",
    "knee",
    "cores",
    "budget",
    "noBreakEven",
    "oneCore",
    "refused",
    "memory",
];

/// `--prelude-child 1` (G.2's `prelude` row; the integrator's ruling of 2026-11-13): **the bench's
/// own count-up, run as the session runs it**, not the session's start — `mt_heap::count_up` once
/// in this fresh process, on a pool placed as `RuntimeOptions::copy_setting` places it (the
/// topology, `compact`: the QoS class on macOS), the cap the cores and the processors less one,
/// D.6's count the fallback and the session's default ceiling, a quarter of the memory —; prints
/// its time, knee, V₀, why it ended, the sweep's medians at one and two threads per size and the
/// steps, which `RuntimeDiagnostics copyThreads` does not report whole.
fn prelude_child() {
    use mt_heap::count_up::{self, CountUpPlan};
    let topology = mt_platform::topology();
    let placement = mt_platform::ThreadPlacement::new(&topology, mt_platform::Placement::Compact);
    let pool = mt_heap::CopyPool::new(Some(placement));
    let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
    let cap = topology.cores().min(processors).saturating_sub(1).max(1);
    let ceiling = mt_platform::physical_memory()
        .map_or(4u64 << 30, |b| b / 4)
        .clamp(1 << 20, mt_heap::SPACE_STRIDE / 2);
    let plan = CountUpPlan {
        fallback: processors.saturating_sub(1).clamp(1, 16),
        ceiling_bytes: ceiling,
        ..CountUpPlan::for_machine(cap, topology.cache_bytes)
    };
    let r = count_up::count_up(&pool, &plan);
    let sweep: Vec<String> = r
        .sweep
        .iter()
        .map(|(one, two)| format!("{}:{}:{}", one.words, one.nanos, two.nanos))
        .collect();
    let steps: Vec<String> = r
        .steps
        .iter()
        .map(|s| format!("{}:{}:{}", s.threads, s.words, s.nanos))
        .collect();
    // Derived: the sweep's copies, each size's median at one and at two threads times its runs.
    let sweep_ns: u64 = r
        .sweep
        .iter()
        .map(|(a, b)| (a.nanos + b.nanos) * count_up::V0_RUNS as u64)
        .sum();
    let steps_ns: u64 = r.steps.iter().map(|s| s.nanos).sum();
    // Slice WS-R1P.7 (D105): the plan's salt share and the graph as built — its words, objects,
    // the salt's, and its building time. Slice WS-R1P.8: the plan's knee multiple and the knee's
    // copy it makes, cut at the cap and the ceiling.
    let g = r.graph;
    println!(
        "prelude-child: elapsed_us {} knee {} v0_words {} ended {} sweep_ns {sweep_ns} steps_ns {steps_ns} knee_times {} knee_words {} ref_stride {} refs {} slots {} nil {} salt_permille {} graph_words {} salt_words {} objects {} salt_objects {} built_us {} | sweep {} | steps {}",
        r.elapsed.as_micros(),
        r.knee,
        r.break_even_words,
        r.ended.name(),
        plan.knee_times,
        plan.knee_words(),
        plan.ref_stride,
        g.refs,
        g.slots,
        u8::from(g.nil),
        plan.salt_permille,
        g.words,
        g.salt_words,
        g.objects,
        g.salt_objects,
        g.built.as_micros(),
        sweep.join(","),
        steps.join(",")
    );
}

/// The median and the range of `v`, `-` when empty.
fn g2_spread(v: &[f64], digits: usize) -> String {
    if v.is_empty() {
        return "-".to_string();
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q = |p: f64| quantile(&s, p);
    format!(
        "{:.d$} ({:.d$} to {:.d$}; 5 % and 95 % {:.d$}, {:.d$})",
        median(&mut s.clone()),
        s[0],
        s[s.len() - 1],
        q(0.05),
        q(0.95),
        d = digits
    )
}

/// How often each value occurs, most first: `8 in 36, 15 in 4`.
fn g2_counts<T: Ord + std::fmt::Display + Clone>(v: &[T]) -> String {
    let mut m: std::collections::BTreeMap<T, usize> = std::collections::BTreeMap::new();
    for x in v {
        *m.entry(x.clone()).or_default() += 1;
    }
    let mut pairs: Vec<(T, usize)> = m.into_iter().collect();
    pairs.sort_by_key(|p| std::cmp::Reverse(p.1));
    pairs
        .iter()
        .map(|(x, n)| format!("{x} in {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// G.2's `prelude` row (ADR-032 D.4, D96, D97; question 5): over `--starts N` starts (default 40),
/// interleaved start by start in a rotating order, **the session's count-up** as
/// `RuntimeDiagnostics copyThreads` reports it after one requested collection (its time, knee, V₀, why it ended, its
/// steps, and the collection's threads), `run --eval nil` with the count-up and with
/// `--gc-threads 15`, the base's `run --eval nil` (`--control`, `--control-image`), and **the
/// bench's own count-up** in a child process of the bench ([`prelude_child`]: the sweep's medians,
/// which the session does not report). Bracketed ten starts at a time. With `--salts a,b,…`
/// (slice WS-R1P.7, D105) the count-up's three variants at each salt share, the measuring knob
/// `MANYTALK_COUNT_UP_SALT` set, the graph's building time and the salt as built beside; with
/// `--knees a,b,…` (slice WS-R1P.8) at each knee multiple, `MANYTALK_COUNT_UP_KNEE_TIMES` set,
/// the knee's copy as copied and the scratch's footprint beside, and remedy (b)'s tables for each
/// pair of multiples ([`marginal_tables`]). Since slice WS-R1P.8, a start's peak memory too
/// (`/usr/bin/time` around `run --eval nil`, `--mem off` leaves it out) at each variant and at
/// `--gc-threads 15`.
fn prelude(cli: &Cli, args: &Args) {
    let section = Section::start(
        "the count-up prelude (ADR-032 G.2 `prelude`, D.4, D96, D97, question 5): the session's count-up and the bench's own over many starts, and start-up with and without it",
    );
    let starts: usize = args
        .option("starts")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 4 } else { 40 });
    let me = std::env::current_exe().expect("the bench's own path");
    let image = cli.image.display().to_string();
    let control = args.option("control").map(PathBuf::from);
    let control_image = args
        .option("control-image")
        .map_or_else(|| image.clone(), str::to_string);
    let eval = |extra: &[&str], doit: &str, image: &str| -> Vec<String> {
        let mut v = ["run", "--reference", "--image", image]
            .map(str::to_string)
            .to_vec();
        v.extend(extra.iter().map(|s| s.to_string()));
        v.extend(["--eval".to_string(), doit.to_string()]);
        v
    };
    // Slices WS-R1P.7 (D105) and WS-R1P.8: with `--salts` or `--knees`, the session's count-up,
    // its start-up, its peak memory and the bench's own count-up at each variant of the knobs,
    // their variables set, interleaved start by start; both builds must read the knobs.
    let child_on = args.option("child").is_none_or(|v| v != "off");
    let settings: Vec<Option<KnobSetting>> = match knob_settings(args) {
        Some(list) => {
            assert_knobs(args, &cli.manytalk);
            assert!(
                !child_on || cfg!(feature = "count-up-knobs"),
                "--salts and --knees need the bench built with `count-up-knobs` for its own count-up"
            );
            list.into_iter().map(Some).collect()
        }
        None => vec![None],
    };
    let suffix_of = |setting: &Option<KnobSetting>| setting.as_ref().map_or("", |k| k.suffix);
    let tagged = |name: &str, setting: &Option<KnobSetting>| -> &'static str {
        leak(format!("{name}{}", suffix_of(setting)))
    };
    // Slice WS-R1P.8: a start's peak memory, `/usr/bin/time` around `run --eval nil` (macOS's `-l`:
    // its peak memory footprint and its maximum resident set; Linux's `-v`: its maximum resident
    // set), where the system has it and `--mem off` is not given.
    let time_flag = if cfg!(target_os = "macos") {
        Some("-l")
    } else if cfg!(target_os = "linux") {
        Some("-v")
    } else {
        None
    };
    let time_binary = PathBuf::from("/usr/bin/time");
    let mem_on = args.option("mem").is_none_or(|v| v != "off")
        && time_flag.is_some()
        && time_binary.exists();
    let timed = |extra: &[&str]| -> Vec<String> {
        let mut v = vec![
            time_flag.unwrap_or("-l").to_string(),
            cli.manytalk.display().to_string(),
        ];
        v.extend(eval(extra, "nil", &image));
        v
    };
    type Variant = (
        &'static str,
        PathBuf,
        Vec<String>,
        Vec<(&'static str, &'static str)>,
    );
    let mut variants: Vec<Variant> = Vec::new();
    for setting in &settings {
        let env: Vec<(&'static str, &'static str)> =
            setting.as_ref().map(KnobSetting::env).unwrap_or_default();
        variants.push((
            tagged("copyThreads", setting),
            cli.manytalk.clone(),
            eval(&[], PRELUDE_DOIT, &image),
            env.clone(),
        ));
        variants.push((
            tagged("nil", setting),
            cli.manytalk.clone(),
            eval(&[], "nil", &image),
            env.clone(),
        ));
        if mem_on {
            variants.push((
                tagged("mem", setting),
                time_binary.clone(),
                timed(&[]),
                env.clone(),
            ));
        }
        if child_on {
            variants.push((
                tagged("child", setting),
                me.clone(),
                vec!["--prelude-child".to_string(), "1".to_string()],
                env,
            ));
        }
    }
    variants.push((
        "nil-gc15",
        cli.manytalk.clone(),
        eval(&["--gc-threads", "15"], "nil", &image),
        Vec::new(),
    ));
    if mem_on {
        variants.push((
            "mem-gc15",
            time_binary.clone(),
            timed(&["--gc-threads", "15"]),
            Vec::new(),
        ));
    }
    if let Some(c) = &control {
        variants.push((
            "base-nil",
            c.clone(),
            eval(&[], "nil", &control_image),
            Vec::new(),
        ));
    }
    println!(
        "\n{starts} starts, each running {} in a rotating order; the session's runs over {} and its image.",
        variants
            .iter()
            .map(|(n, _, _, env)| if env.is_empty() {
                n.to_string()
            } else {
                format!(
                    "{n} ({})",
                    env.iter()
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
        cli.manytalk.display()
    );
    let mut br = Bracketer::from_args(args);
    let mut lines: Vec<(usize, &str, f64, String)> = Vec::new();
    let mut brackets: Vec<Bracket> = Vec::new();
    let chunk = 10;
    for block in 0..starts.div_ceil(chunk) {
        let (got, bracket) = br.run(|| {
            let mut got = Vec::new();
            for s in block * chunk..((block + 1) * chunk).min(starts) {
                for k in 0..variants.len() {
                    let (name, binary, argv, env) = &variants[(s + k) % variants.len()];
                    let (ms, text, ok) = g2_command(binary, argv, env);
                    assert!(ok, "{name}: {text}");
                    got.push((s, *name, ms, text));
                }
            }
            got
        });
        for (s, name, ms, text) in &got {
            let shown = if name.starts_with("copyThreads") {
                format!("values {:?}", integers(text.lines().last().unwrap_or("")))
            } else if name.starts_with("child") {
                text.lines()
                    .find(|l| l.starts_with("prelude-child: "))
                    .unwrap_or("")
                    .to_string()
            } else if name.starts_with("mem") {
                let (peak, rss) = time_memory(text);
                format!("peak_footprint_bytes {peak} max_rss_bytes {rss}")
            } else {
                String::new()
            };
            println!(
                "rawprelude: start {s} | {name} | wall_ms {ms:.3} | {shown} | bracket {}",
                bracket.shown()
            );
        }
        brackets.push(bracket);
        lines.extend(got);
    }
    let wall =
        |name: &str| -> Vec<f64> { lines.iter().filter(|l| l.1 == name).map(|l| l.2).collect() };
    let mib = |bytes: f64| bytes / f64::from(1u32 << 20);
    for setting in &settings {
        let suffix = suffix_of(setting);
        let share = setting
            .as_ref()
            .map_or(String::new(), |k| format!(", {}", k.shown()));
        // The session's count-up.
        let ct_name = format!("copyThreads{suffix}");
        let ct: Vec<Vec<f64>> = lines
            .iter()
            .filter(|l| l.1 == ct_name)
            .map(|l| integers(l.3.lines().last().unwrap_or("")))
            .collect();
        let knees: Vec<u64> = ct.iter().map(|v| v[0] as u64).collect();
        let v0: Vec<u64> = ct.iter().map(|v| v[1] as u64).collect();
        let cu_ms: Vec<f64> = ct.iter().map(|v| v[2] / 1e3).collect();
        let ended: Vec<String> = ct
            .iter()
            .map(|v| PRELUDE_ENDED[(v[3] as usize).min(7)].to_string())
            .collect();
        let threads: Vec<String> = ct.iter().map(|v| format!("{}/{}", v[4], v[5])).collect();
        let mut step_ms: std::collections::BTreeMap<u64, Vec<f64>> =
            std::collections::BTreeMap::new();
        for v in &ct {
            let n = v[6] as usize;
            for s in 0..n {
                if let Some(t) = v.get(7 + 3 * s..10 + 3 * s) {
                    step_ms.entry(t[0] as u64).or_default().push(t[2] / 1e6);
                }
            }
        }
        println!(
            "\n**The session's count-up{share}** (`RuntimeDiagnostics copyThreads` after one requested collection of the image's heap; {} starts):\n",
            ct.len()
        );
        println!("| what | reading |");
        println!("|---|---|");
        println!(
            "| the count-up's time, ms: median (range; 5 % and 95 %) | {} |",
            g2_spread(&cu_ms, 2)
        );
        println!("| why it ended | {} |", g2_counts(&ended));
        println!("| the knee | {} |", g2_counts(&knees));
        println!("| V₀, words | {} |", g2_counts(&v0));
        for (t, ms) in &step_ms {
            println!(
                "| the step of {t}, ms (copies read) | {} ({}) |",
                g2_spread(ms, 2),
                ms.len()
            );
        }
        println!(
            "| the requested collection's threads / offered | {} |",
            g2_counts(&threads)
        );
        // Slice WS-R1P.8: the knee's copy as the steps copied it, the scratch's footprint for it
        // (derived: both semispaces at the copy and its tails, `count_up::footprint_bytes`) and a
        // start's peak memory beside `--gc-threads 15`'s.
        let copied: Vec<f64> = ct
            .iter()
            .filter_map(|v| prelude_steps(v).first().map(|s| s.1))
            .collect();
        println!(
            "| the knee's copy, MiB (the steps' words) | {} |",
            g2_spread(&copied.iter().map(|w| mib(w * 8.0)).collect::<Vec<_>>(), 2)
        );
        println!(
            "| the scratch's footprint for it, MiB (derived: both semispaces, the copy and its tails) | {} |",
            g2_spread(
                &copied
                    .iter()
                    .map(|&w| mib(mt_heap::count_up::footprint_bytes(w as usize) as f64))
                    .collect::<Vec<_>>(),
                1
            )
        );
        let mem: Vec<(f64, f64)> = lines
            .iter()
            .filter(|l| l.1 == format!("mem{suffix}"))
            .map(|l| time_memory(&l.3))
            .collect();
        if !mem.is_empty() {
            println!(
                "| a start's peak memory footprint, MiB (`/usr/bin/time`, `run --eval nil`) | {} |",
                g2_spread(&mem.iter().map(|m| mib(m.0)).collect::<Vec<_>>(), 1)
            );
            println!(
                "| a start's maximum resident set, MiB (the same runs) | {} |",
                g2_spread(&mem.iter().map(|m| mib(m.1)).collect::<Vec<_>>(), 1)
            );
        }
        // The bench's own count-up.
        let child_name = format!("child{suffix}");
        let child: Vec<&str> = lines
            .iter()
            .filter(|l| l.1 == child_name)
            .filter_map(|l| l.3.lines().find(|x| x.starts_with("prelude-child: ")))
            .collect();
        if child.is_empty() {
            continue;
        }
        let field = |l: &str, key: &str| -> f64 {
            let w: Vec<&str> = l.split_whitespace().collect();
            w.iter()
                .position(|x| *x == key)
                .and_then(|i| w.get(i + 1))
                .and_then(|x| x.parse().ok())
                .unwrap_or(f64::NAN)
        };
        let ms = |key: &str, scale: f64| -> Vec<f64> {
            child.iter().map(|l| field(l, key) / scale).collect()
        };
        if let Some(k) = setting.as_ref().and_then(|k| k.knee) {
            // Slice WS-R1P.8: the knob reached the bench's own count-up: its plan's multiple is
            // the one asked.
            let asked: f64 = k.parse().expect("a multiple");
            for l in &child {
                assert_eq!(field(l, "knee_times"), asked, "{l}");
            }
        }
        if let Some(k) = setting.as_ref().and_then(|k| k.stride) {
            let asked: f64 = k.parse().expect("a stride");
            for l in &child {
                assert_eq!(field(l, "ref_stride"), asked, "{l}");
            }
        }
        if setting.as_ref().is_some_and(|k| k.nil) {
            for l in &child {
                assert_eq!(field(l, "nil"), 1.0, "{l}");
            }
        }
        if let Some(s) = setting.as_ref().and_then(|k| k.salt) {
            // The knob reached the bench's own count-up: its plan's share is the one asked.
            let asked: f64 = s.parse().expect("a per mille");
            for l in &child {
                assert_eq!(field(l, "salt_permille"), asked, "{l}");
            }
        }
        let knees: Vec<u64> = child.iter().map(|l| field(l, "knee") as u64).collect();
        let v0: Vec<u64> = child.iter().map(|l| field(l, "v0_words") as u64).collect();
        let built: Vec<f64> = child
            .iter()
            .map(|l| field(l, "salt_words") * 1000.0 / field(l, "graph_words"))
            .collect();
        let per_word: Vec<f64> = child
            .iter()
            .map(|l| field(l, "objects") / field(l, "graph_words"))
            .collect();
        let ended: Vec<String> = child
            .iter()
            .map(|l| {
                l.split_whitespace()
                    .skip_while(|w| *w != "ended")
                    .nth(1)
                    .unwrap_or("?")
                    .to_string()
            })
            .collect();
        let mut sizes: std::collections::BTreeMap<u64, Vec<(f64, f64)>> =
            std::collections::BTreeMap::new();
        for l in &child {
            if let Some(s) = l
                .split(" | sweep ")
                .nth(1)
                .and_then(|r| r.split(" | ").next())
            {
                for item in s.split(',').filter(|x| !x.is_empty()) {
                    let p: Vec<f64> = item.split(':').filter_map(|x| x.parse().ok()).collect();
                    if p.len() == 3 {
                        sizes.entry(p[0] as u64).or_default().push((p[1], p[2]));
                    }
                }
            }
        }
        println!(
            "\n**The bench's own count-up, run as the session runs it{share}** (not the session's start: `mt_heap::count_up` in a fresh child process of the bench, placed `compact`; {} starts):\n",
            child.len()
        );
        println!("| what | reading |");
        println!("|---|---|");
        println!(
            "| its time, ms | {} |",
            g2_spread(&ms("elapsed_us", 1e3), 2)
        );
        println!(
            "| its plan's knee copy, MiB (`CountUpPlan::knee_words`: the multiple {}, cut at 256 MiB and the ceiling) | {} |",
            g2_counts(
                &child
                    .iter()
                    .map(|l| field(l, "knee_times") as u64)
                    .collect::<Vec<_>>()
            ),
            g2_spread(
                &child
                    .iter()
                    .map(|l| mib(field(l, "knee_words") * 8.0))
                    .collect::<Vec<_>>(),
                2
            )
        );
        println!(
            "| the graph's building, ms (its trees, pages and salt allocated and linked) | {} |",
            g2_spread(&ms("built_us", 1e3), 2)
        );
        println!(
            "| the salt as built, per mille of the graph's words | {} |",
            g2_spread(&built, 1)
        );
        println!(
            "| the graph's objects per word | {} |",
            g2_spread(&per_word, 4)
        );
        // Slice WS-R1P.8: the references the graph holds, counted as built (its other slots are
        // null words, not references to `nil`).
        println!(
            "| the graph's references per word (its slots linked as built; the pages' stride {}) | {} |",
            g2_counts(
                &child
                    .iter()
                    .map(|l| field(l, "ref_stride") as u64)
                    .collect::<Vec<_>>()
            ),
            g2_spread(
                &child
                    .iter()
                    .map(|l| field(l, "refs") / field(l, "graph_words"))
                    .collect::<Vec<_>>(),
                4
            )
        );
        // Its reference slots, the scratch's own `nil` included where it has one (its empty
        // slots null words otherwise), beside rung 10's 0.84 to 0.89.
        println!(
            "| the graph's reference slots per word (its own nil included where it has one: {}) | {} |",
            g2_counts(
                &child
                    .iter()
                    .map(|l| field(l, "nil") as u64)
                    .collect::<Vec<_>>()
            ),
            g2_spread(
                &child
                    .iter()
                    .map(|l| {
                        let linked = if field(l, "nil") == 1.0 {
                            field(l, "slots")
                        } else {
                            field(l, "refs")
                        };
                        linked / field(l, "graph_words")
                    })
                    .collect::<Vec<_>>(),
                4
            )
        );
        println!(
            "| the sweep's copies, ms (derived: each size's medians × {} runs) | {} |",
            mt_heap::count_up::V0_RUNS,
            g2_spread(&ms("sweep_ns", 1e6), 2)
        );
        println!(
            "| the steps' copies, ms | {} |",
            g2_spread(&ms("steps_ns", 1e6), 2)
        );
        println!("| why it ended | {} |", g2_counts(&ended));
        println!("| the knee | {} |", g2_counts(&knees));
        println!("| V₀, words | {} |", g2_counts(&v0));
        for (words, pairs) in &sizes {
            let one: Vec<f64> = pairs.iter().map(|p| p.0 / 1e3).collect();
            let two: Vec<f64> = pairs.iter().map(|p| p.1 / 1e3).collect();
            let ratio: Vec<f64> = pairs.iter().map(|p| p.1 / p.0).collect();
            println!(
                "| the sweep at {words} words ({} KiB): one thread µs / two threads µs / two over one (sizes read) | {} / {} / {} ({}) |",
                words * 8 / 1024,
                g2_spread(&one, 1),
                g2_spread(&two, 1),
                g2_spread(&ratio, 3),
                pairs.len()
            );
        }
    }
    println!(
        "\n**Start-up** (`run --eval nil`, wall time from the process's start to its exit, ms):\n"
    );
    println!("| run | ms |");
    println!("|---|---|");
    let nils: Vec<String> = settings
        .iter()
        .map(|setting| format!("nil{}", suffix_of(setting)))
        .collect();
    for name in nils
        .iter()
        .map(String::as_str)
        .chain(["nil-gc15", "base-nil"])
    {
        let w = wall(name);
        if !w.is_empty() {
            println!("| {name} | {} |", g2_spread(&w, 2));
        }
    }
    for name in &nils {
        let (mut a, mut b) = (wall(name), wall("nil-gc15"));
        println!(
            "| the count-up's cost to a start (median of `{name}` less median of `nil-gc15`) | {:.2} |",
            median(&mut a) - median(&mut b)
        );
    }
    if mem_on {
        // Slice WS-R1P.8: a start's peak memory with the count-up at each variant against
        // `--gc-threads 15`, which counts nothing up.
        println!(
            "\n**A start's peak memory** (`/usr/bin/time {}` around `run --eval nil`, MiB; macOS's peak memory footprint and maximum resident set, Linux's maximum resident set):\n",
            time_flag.unwrap_or("")
        );
        println!(
            "| run | peak memory footprint | maximum resident set | the footprint over `mem-gc15`'s (medians) |"
        );
        println!("|---|---|---|---|");
        let of = |name: &str| -> Vec<(f64, f64)> {
            lines
                .iter()
                .filter(|l| l.1 == name)
                .map(|l| time_memory(&l.3))
                .collect()
        };
        let mut base: Vec<f64> = of("mem-gc15").iter().map(|m| mib(m.0)).collect();
        let base = median(&mut base);
        let names: Vec<String> = settings
            .iter()
            .map(|setting| format!("mem{}", suffix_of(setting)))
            .chain(["mem-gc15".to_string()])
            .collect();
        for name in &names {
            let m = of(name);
            let mut peak: Vec<f64> = m.iter().map(|m| mib(m.0)).collect();
            let rss: Vec<f64> = m.iter().map(|m| mib(m.1)).collect();
            println!(
                "| {name} | {} | {} | {:.1} |",
                g2_spread(&peak, 1),
                g2_spread(&rss, 1),
                median(&mut peak) - base
            );
        }
    }
    marginal_tables(&lines, &settings);
    println!(
        "\nThe section's brackets (ten starts each): {}.",
        support::brackets_summary(&brackets)
    );
    section.end();
}

/// A session's count-up steps from [`PRELUDE_DOIT`]'s values: each step's threads, words and
/// nanoseconds, as `RuntimeDiagnostics copyThreads` reports them.
fn prelude_steps(v: &[f64]) -> Vec<(u64, f64, f64)> {
    let n = v.get(6).map_or(0, |&n| n as usize);
    (0..n)
        .filter_map(|s| v.get(7 + 3 * s..10 + 3 * s))
        .map(|t| (t[0] as u64, t[1], t[2]))
        .collect()
}

/// A start's peak memory as `/usr/bin/time` reports it (slice WS-R1P.8): macOS's `-l` its peak
/// memory footprint and its maximum resident set, in bytes; Linux's `-v` its maximum resident set
/// (in KiB, answered in bytes) for both; `NaN` where a line is missing.
fn time_memory(text: &str) -> (f64, f64) {
    let number = |s: &str| s.trim().parse::<f64>().unwrap_or(f64::NAN);
    let (mut peak, mut rss) = (f64::NAN, f64::NAN);
    for line in text.lines().map(str::trim) {
        if let Some(n) = line.strip_suffix("peak memory footprint") {
            peak = number(n);
        } else if let Some(n) = line.strip_suffix("maximum resident set size") {
            rss = number(n);
        } else if let Some(n) = line.strip_prefix("Maximum resident set size (kbytes):") {
            rss = number(n) * 1024.0;
        }
    }
    if peak.is_nan() {
        peak = rss;
    }
    (peak, rss)
}

/// How remedy (b)'s rule ended on one pair of readings (slice WS-R1P.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarginalEnd {
    /// A step's marginal rate passed the best before it by less than `KNEE_GAIN`.
    Knee,
    /// Every step gained, up to the cap.
    Cores,
    /// The steps read at one of the two copies ended before the rule did: the knee is at least
    /// the last step that gained.
    Open,
    /// A step's larger copy took no longer than its smaller one: no marginal rate.
    Undefined,
}

impl MarginalEnd {
    fn name(self) -> &'static str {
        match self {
            MarginalEnd::Knee => "knee",
            MarginalEnd::Cores => "cores",
            MarginalEnd::Open => "open",
            MarginalEnd::Undefined => "undefined",
        }
    }
}

/// Remedy (b) on one pair of readings (slice WS-R1P.8): the knee, the last step that gained (0
/// where none did), why the rule ended, the steps it read and their marginal rates in words per
/// ms.
struct Marginal {
    knee: u64,
    ended: MarginalEnd,
    read: Vec<u64>,
    rates: Vec<(u64, f64)>,
}

/// **Remedy (b)'s rule** (slice WS-R1P.8) over one pair of a count-up's steps, `small` at the
/// smaller knee copy and `large` at the larger, each (threads, words, ns): each step's marginal
/// rate, the words the larger copy adds over the time it adds — a cost fixed per copy and thread
/// count cancels —, read as `count_up` reads its steps: from two threads up, a step gains where
/// its rate passes the best so far by at least `count_up::KNEE_GAIN` (5 %), the knee the last
/// step that gained, the rule ended at the first step that does not.
fn marginal_knee(small: &[(u64, f64, f64)], large: &[(u64, f64, f64)], cap: u64) -> Marginal {
    let gain = mt_heap::count_up::KNEE_GAIN;
    let mut m = Marginal {
        knee: 0,
        ended: MarginalEnd::Open,
        read: Vec::new(),
        rates: Vec::new(),
    };
    let mut best = 0.0;
    for &(k, ws, ts) in small {
        let Some(&(_, wl, tl)) = large.iter().find(|l| l.0 == k) else {
            return m;
        };
        m.read.push(k);
        let (dw, dt) = (wl - ws, tl - ts);
        if dw <= 0.0 || dt <= 0.0 {
            m.ended = MarginalEnd::Undefined;
            return m;
        }
        let rate = dw / (dt / 1e6);
        m.rates.push((k, rate));
        if rate >= best * (1.0 + gain) {
            m.knee = k;
            best = rate;
        } else {
            m.ended = MarginalEnd::Knee;
            return m;
        }
    }
    if m.knee == cap {
        m.ended = MarginalEnd::Cores;
    }
    m
}

/// Remedy (b)'s count-up time on one pair, in ms, derived (slice WS-R1P.8): the session's
/// count-up at the larger copy (`elapsed_us`), its steps past those (b) reads taken out, and the
/// smaller copy's steps (b) reads added — one more copy a step. The threads, the graph's growth
/// to the larger copy and its touch as the larger copy's start read them.
fn marginal_cost_ms(
    elapsed_us: f64,
    small: &[(u64, f64, f64)],
    large: &[(u64, f64, f64)],
    read: &[u64],
) -> f64 {
    let past: f64 = large
        .iter()
        .filter(|s| !read.contains(&s.0))
        .map(|s| s.2)
        .sum();
    let added: f64 = small
        .iter()
        .filter(|s| read.contains(&s.0))
        .map(|s| s.2)
        .sum();
    (elapsed_us * 1e3 - past + added) / 1e6
}

/// **Remedy (b)'s tables** (slice WS-R1P.8; `--knees` with two multiples or more), derived from
/// the session's steps: for each pair of multiples at each salt share, the session's count-ups
/// at both copies paired start by start (the same start's rotation, adjacent in time; two
/// processes, not one), each pair's knee by [`marginal_knee`], its time by
/// [`marginal_cost_ms`], (a)'s knees and rates in the same starts beside, and the same rule over
/// the steps' medians. Its lines `rawmarginal:` give every pair.
fn marginal_tables(lines: &[(usize, &str, f64, String)], settings: &[Option<KnobSetting>]) {
    type Steps = Vec<(u64, f64, f64)>;
    // A start's count-up: its µs, its knee and its steps.
    type Start = (f64, u64, Steps);
    let multiple = |k: &KnobSetting| k.knee.and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    type Group<'s> = (
        (Option<&'s str>, Option<&'s str>, bool),
        Vec<&'s KnobSetting>,
    );
    let mut groups: Vec<Group> = Vec::new();
    for k in settings.iter().flatten().filter(|k| k.knee.is_some()) {
        match groups.iter_mut().find(|g| g.0 == (k.salt, k.stride, k.nil)) {
            Some(g) => g.1.push(k),
            None => groups.push(((k.salt, k.stride, k.nil), vec![k])),
        }
    }
    let by_start = |k: &KnobSetting| -> std::collections::BTreeMap<usize, Start> {
        let name = format!("copyThreads{}", k.suffix);
        lines
            .iter()
            .filter(|l| l.1 == name)
            .map(|l| {
                let v = integers(l.3.lines().last().unwrap_or(""));
                (l.0, (v[2], v[0] as u64, prelude_steps(&v)))
            })
            .collect()
    };
    let mib_per_ms = |words_per_ms: f64| words_per_ms * 8.0 / f64::from(1u32 << 20);
    for ((salt, stride, nil), group) in &mut groups {
        group.sort_by_key(|k| multiple(k));
        if group.len() < 2 {
            continue;
        }
        let read: Vec<_> = group.iter().map(|k| by_start(k)).collect();
        let cap = read
            .iter()
            .flat_map(|m| m.values().flat_map(|v| v.2.iter().map(|s| s.0)))
            .max()
            .unwrap_or(0);
        let salt_text = salt.map_or(String::new(), |s| format!(", the salt at {s} per mille"))
            + &stride.map_or(String::new(), |k| {
                format!(", the pages' references every {k} slots")
            })
            + if *nil {
                ", the scratch's own nil in its empty slots"
            } else {
                ""
            };
        for i in 0..group.len() {
            for j in i + 1..group.len() {
                let (a, b) = (multiple(group[i]), multiple(group[j]));
                let pairs: Vec<(&Start, &Start)> = read[i]
                    .iter()
                    .filter_map(|(s, small)| read[j].get(s).map(|large| (small, large)))
                    .collect();
                if pairs.is_empty() {
                    continue;
                }
                let results: Vec<Marginal> = pairs
                    .iter()
                    .map(|(small, large)| marginal_knee(&small.2, &large.2, cap))
                    .collect();
                for (n, ((small, large), m)) in pairs.iter().zip(&results).enumerate() {
                    println!(
                        "rawmarginal: {a}x-{b}x{}{} | pair {n} | knee {} | ended {} | rates {} | cost_ms {:.3} | a_knees {} {}",
                        salt.map_or(String::new(), |s| format!(" salt {s}")),
                        stride.map_or(String::new(), |k| format!(" stride {k}"))
                            + if *nil { " nil" } else { "" },
                        m.knee,
                        m.ended.name(),
                        m.rates
                            .iter()
                            .map(|(k, r)| format!("{k}:{r:.0}"))
                            .collect::<Vec<_>>()
                            .join(","),
                        marginal_cost_ms(large.0, &small.2, &large.2, &m.read),
                        small.1,
                        large.1
                    );
                }
                let shown: Vec<String> = results
                    .iter()
                    .map(|m| match m.ended {
                        MarginalEnd::Open => format!("at least {} (open)", m.knee),
                        MarginalEnd::Undefined => "undefined".to_string(),
                        _ => m.knee.to_string(),
                    })
                    .collect();
                let ended: Vec<&str> = results.iter().map(|m| m.ended.name()).collect();
                let knees_a: Vec<u64> = pairs.iter().map(|p| p.0.1).collect();
                let knees_b: Vec<u64> = pairs.iter().map(|p| p.1.1).collect();
                let cost: Vec<f64> = pairs
                    .iter()
                    .zip(&results)
                    .map(|((small, large), m)| {
                        marginal_cost_ms(large.0, &small.2, &large.2, &m.read)
                    })
                    .collect();
                let elapsed_b: Vec<f64> = pairs.iter().map(|p| p.1.0 / 1e3).collect();
                println!(
                    "\n**Remedy (b) from the knee copies {a} and {b} times the size as built{salt_text}** (derived from the session's steps at both copies, paired start by start: {} pairs; the rule `KNEE_GAIN`'s on each step's marginal rate, the words the larger copy adds over the time it adds; rates in MiB per ms):\n",
                    pairs.len()
                );
                println!("| what | reading |");
                println!("|---|---|");
                println!("| (b)'s knee | {} |", g2_counts(&shown));
                println!("| why its rule ended | {} |", g2_counts(&ended));
                println!(
                    "| (a)'s knee in the same starts, at {a} / at {b} times | {} / {} |",
                    g2_counts(&knees_a),
                    g2_counts(&knees_b)
                );
                let threads: std::collections::BTreeSet<u64> = pairs
                    .iter()
                    .flat_map(|p| p.0.2.iter().map(|s| s.0))
                    .collect();
                let rate_of = |steps: &Steps, k: u64| {
                    steps.iter().find(|s| s.0 == k).map(|s| s.1 / (s.2 / 1e6))
                };
                let mut medians: Vec<(u64, f64)> = Vec::new();
                let mut previous: Option<u64> = None;
                for &k in &threads {
                    let ra: Vec<f64> = pairs
                        .iter()
                        .filter_map(|p| rate_of(&p.0.2, k))
                        .map(mib_per_ms)
                        .collect();
                    let rb: Vec<f64> = pairs
                        .iter()
                        .filter_map(|p| rate_of(&p.1.2, k))
                        .map(mib_per_ms)
                        .collect();
                    let rm: Vec<f64> = results
                        .iter()
                        .filter_map(|m| m.rates.iter().find(|r| r.0 == k).map(|r| mib_per_ms(r.1)))
                        .collect();
                    println!(
                        "| the step of {k}: (a)'s rate at {a} / at {b} times (medians); (b)'s marginal rate (pairs read) | {:.2} / {:.2}; {} ({}) |",
                        median(&mut ra.clone()),
                        median(&mut rb.clone()),
                        g2_spread(&rm, 2),
                        rm.len()
                    );
                    // The step's rate over the step before it, start by start.
                    if let Some(p) = previous {
                        let over = |steps: &Steps| -> Option<f64> {
                            Some(rate_of(steps, k)? / rate_of(steps, p)?)
                        };
                        let oa: Vec<f64> = pairs.iter().filter_map(|q| over(&q.0.2)).collect();
                        let ob: Vec<f64> = pairs.iter().filter_map(|q| over(&q.1.2)).collect();
                        let om: Vec<f64> = results
                            .iter()
                            .filter_map(|m| {
                                let r = |t: u64| m.rates.iter().find(|r| r.0 == t).map(|r| r.1);
                                Some(r(k)? / r(p)?)
                            })
                            .collect();
                        println!(
                            "| the step of {k}'s rate over the step of {p}'s: (a) at {a} / at {b} times; (b) (medians; the rule gains at {:.2}) | {:.3} / {:.3}; {:.3} |",
                            1.0 + mt_heap::count_up::KNEE_GAIN,
                            median(&mut oa.clone()),
                            median(&mut ob.clone()),
                            median(&mut om.clone())
                        );
                    }
                    previous = Some(k);
                    // The steps' medians at both copies, for the rule over medians.
                    let col = |side: usize, f: fn(&(u64, f64, f64)) -> f64| -> Vec<f64> {
                        pairs
                            .iter()
                            .filter_map(|p| {
                                let steps = if side == 0 { &p.0.2 } else { &p.1.2 };
                                steps.iter().find(|s| s.0 == k).map(f)
                            })
                            .collect()
                    };
                    let (wa, ta) = (median(&mut col(0, |s| s.1)), median(&mut col(0, |s| s.2)));
                    let (wb, tb) = (median(&mut col(1, |s| s.1)), median(&mut col(1, |s| s.2)));
                    if !wa.is_nan() && !wb.is_nan() {
                        medians.push((k, (wb - wa) / ((tb - ta) / 1e6)));
                    }
                }
                let small: Steps = medians.iter().map(|&(k, _)| (k, 0.0, 0.0)).collect();
                let large: Steps = medians.iter().map(|&(k, r)| (k, r, 1e6)).collect();
                let over_medians = marginal_knee(&small, &large, cap);
                println!(
                    "| (b) over the steps' medians: each step's marginal rate, and the knee | {}; the knee {} ({}) |",
                    medians
                        .iter()
                        .map(|(k, r)| format!("{k}: {:.2}", mib_per_ms(*r)))
                        .collect::<Vec<_>>()
                        .join(", "),
                    over_medians.knee,
                    over_medians.ended.name()
                );
                println!(
                    "| (b)'s count-up time, ms (derived: the session's count-up at {b} times, its steps past those (b) reads out, the steps (b) reads at {a} times added) | {} |",
                    g2_spread(&cost, 2)
                );
                println!(
                    "| (a)'s count-up time at {b} times in the same starts, ms | {} |",
                    g2_spread(&elapsed_b, 2)
                );
            }
        }
    }
}

/// The `rule` row's sample (ADR-032 G.2 `rule`, E.2 to E.5): rung 1's loop of 1 024-byte buffers
/// over `n` iterations, a live set grown by a page of 1 000 16-slot Arrays every `every`
/// iterations up to iteration `grow` (to about 512 MiB), held to iteration `drop`, then dropped;
/// every 256 iterations the collections are read, and each new one noted with its iteration, the
/// count, the pauses so far (µs) and the ms since the loop began. Forked, as rung 10 is, so that
/// `run`'s budget does not count its steps. Answers the pages left, the notes' count and the notes.
fn rule_doit(n: u64, grow: u64, every: u64, drop: u64) -> String {
    format!(
        "(Task execute: [ | var pages log var last t0 var c | \
         pages := OrderedCollection new. log := OrderedCollection new. \
         last := (RuntimeDiagnostics collections) at: 1. t0 := SystemClock monotonicMillis. \
         1 to: {n} do: [ :i | | b | \
             b := ByteBuffer new: 1024. b at: 1 put: (i bitAnd: 255). \
             (i <= {grow} and: [ i \\\\ {every} = 0 ]) ifTrue: [ | page | page := Array new: 1000. \
                 1 to: 1000 do: [ :j | page at: j put: (Array basicNew: {LEAF_SLOTS}) ]. pages add: page ]. \
             i = {drop} ifTrue: [ pages := OrderedCollection new ]. \
             i \\\\ 256 = 0 ifTrue: [ c := RuntimeDiagnostics collections. \
                 (c at: 1) = last ifFalse: [ last := c at: 1. \
                     log add: {{ i. last. ((c at: 2) * 1000) rounded. SystemClock monotonicMillis - t0 }} ] ] ]. \
         {{ pages size. log size. log asArray }} printString ]) value"
    )
}

/// Runs `argv` on `binary` with `env`, sampling its resident set (`ps -o rss=`, KiB) every
/// `every_ms` until it exits: its output, whether it exited 0, and the samples (ms since its
/// start, KiB).
fn g2_sampled(
    binary: &Path,
    argv: &[String],
    env: &[(&str, &str)],
    every_ms: u64,
) -> (String, bool, Vec<(f64, f64)>) {
    let mut c = std::process::Command::new(binary);
    c.args(argv)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    for (k, v) in env {
        c.env(k, v);
    }
    let started = Instant::now();
    let child = c.spawn().expect("the command starts");
    let pid = child.id().to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let mut samples = Vec::new();
    let out = loop {
        if let Ok(out) = rx.recv_timeout(std::time::Duration::from_millis(every_ms)) {
            break out.expect("the command's output");
        }
        if let Ok(ps) = std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &pid])
            .output()
            && let Ok(kib) = String::from_utf8_lossy(&ps.stdout).trim().parse::<f64>()
        {
            samples.push((started.elapsed().as_secs_f64() * 1e3, kib));
        }
    };
    let _ = handle.join();
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (text, out.status.success(), samples)
}

/// G.2's `rule` row (ADR-032 E.2 to E.5, G.2): (1) the threshold and the share interval by
/// interval over [`rule_doit`]'s sample (30 000 000 iterations at the reference executor and
/// 12 000 000 at the default workers, `--rule-ref-iterations` and `--rule-par-iterations`), under the measuring build `gc-log` (`--manytalk-log`; the
/// base's `--control-log` beside, today's rule) at the reference executor (the rule on counts,
/// E.7) and at the default workers ([`g1_workers`], 15 on the release machine; on wall time), `--rule-runs` runs each (default 3), the resident set
/// sampled every 100 ms; (2) rung 1's large-buffer cells, 65 536 B × 200 000 and 1 MiB × 20 000
/// (grid A's, where the floor does not bind), at both executors, three timed runs and one `gc-log`
/// run per build. Prints `rawrule:`, `logrule:`, `rssrule:`, `rawrule1:` and `logrule1:` lines.
fn rule(cli: &Cli, args: &Args) {
    let section = Section::start(
        "the heap rule (ADR-032 G.2 `rule`, E.2 to E.5): the threshold and the share interval by interval over a live set grown, held and dropped, and rung 1's large-buffer cells",
    );
    let runs: usize = args
        .option("rule-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 1 } else { 3 });
    let scale = |x: u64| args.scaled(x);
    // The dropped phase long enough for four quiet intervals and the shrinks after them (E.3):
    // the reference executor's rule on counts leaves a larger budget after the hold than the
    // parallel executor's on wall time, so its loop runs longer (the smoke's reading; a judgement).
    let iterations = |key: &str, default: u64| -> u64 {
        scale(
            args.option(key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(default),
        )
    };
    let doits = [
        rule_doit(
            iterations("rule-ref-iterations", 30_000_000),
            scale(2_000_000),
            536,
            scale(4_000_000),
        ),
        rule_doit(
            iterations("rule-par-iterations", 12_000_000),
            scale(2_000_000),
            536,
            scale(4_000_000),
        ),
    ];
    let scratch = std::env::temp_dir().join(format!("mt-rule-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let file = scratch.join("rule.gclog");
    let mut builds: Vec<(&str, PathBuf, PathBuf, Option<PathBuf>)> = vec![(
        "build",
        args.option("manytalk-log")
            .map_or_else(|| cli.manytalk.clone(), PathBuf::from),
        cli.image.clone(),
        args.option("manytalk-log").map(PathBuf::from),
    )];
    if let Some(c) = args.option("control-log") {
        builds.push((
            "base",
            PathBuf::from(c),
            args.option("control-image")
                .map_or_else(|| cli.image.clone(), PathBuf::from),
            Some(PathBuf::from(c)),
        ));
    }
    // The parallel executor at the default workers ([`g1_workers`]: 15 on the release machine).
    let workers = g1_workers(args);
    let executors: [(&str, Vec<String>); 2] = [
        ("reference", Vec::new()),
        (
            leak(format!("{workers} workers")),
            vec![
                "--parallel".to_string(),
                "--workers".to_string(),
                workers.to_string(),
            ],
        ),
    ];
    println!(
        "\n(1) The sample grown, held and dropped: {runs} runs per build and executor, every collection from `gc-log`, the notes from the sample itself."
    );
    let mut br = Bracketer::from_args(args);
    let mut brackets: LadderBrackets = Vec::new();
    for (name, binary, image, log) in &builds {
        for ((exe, flags), doit) in executors.iter().zip(&doits) {
            let mut row = Vec::new();
            for r in 0..runs {
                let mut argv = vec![
                    "run".to_string(),
                    "--reference".to_string(),
                    "--image".to_string(),
                    image.display().to_string(),
                ];
                argv.extend(flags.iter().cloned());
                argv.extend(["--eval".to_string(), doit.clone()]);
                let _ = std::fs::remove_file(&file);
                let env: Vec<(&str, &str)> = match log {
                    Some(_) => vec![("MANYTALK_GC_LOG", file.to_str().expect("a path"))],
                    None => Vec::new(),
                };
                let ((text, ok, samples), bracket) =
                    br.run(|| g2_sampled(binary, &argv, &env, 100));
                row.push(bracket);
                assert!(ok, "the rule's sample: {text}");
                let values = integers(text.lines().last().unwrap_or(""));
                println!(
                    "rawrule: {name} | {exe} | run {r} | values {values:?} | bracket {}",
                    bracket.shown()
                );
                let log_text = std::fs::read_to_string(&file).unwrap_or_default();
                for line in par_log_lines(&log_text) {
                    println!("logrule: {name} | {exe} | run {r} | {line}");
                }
                let shown: Vec<String> = samples
                    .iter()
                    .map(|(t, k)| format!("{t:.0}:{k:.0}"))
                    .collect();
                println!("rssrule: {name} | {exe} | run {r} | {}", shown.join(","));
            }
            brackets.push((format!("rule's sample | {name} | {exe}"), row));
        }
    }
    println!(
        "\n(2) Rung 1's large-buffer cells (grid A's), the build's default against the base's today's rule."
    );
    let cells = [(65_536u64, 200_000u64), (1_048_576, 20_000)];
    let shipped: Vec<(&str, PathBuf, PathBuf, Option<PathBuf>)> = {
        let mut v = vec![(
            "build",
            cli.manytalk.clone(),
            cli.image.clone(),
            args.option("manytalk-log").map(PathBuf::from),
        )];
        if let Some(c) = args.option("control") {
            v.push((
                "base",
                PathBuf::from(c),
                args.option("control-image")
                    .map_or_else(|| cli.image.clone(), PathBuf::from),
                args.option("control-log").map(PathBuf::from),
            ));
        }
        v
    };
    for (bytes, iterations) in cells {
        let cell = LadderCell {
            bytes,
            iterations: args.scaled(iterations),
            limit_mib: None,
            form: LadderForm::Doit,
        };
        let text = ladder_doit(cell, false);
        for (exe, flags) in &executors {
            let mut row = Vec::new();
            for r in 0..3 {
                for (name, binary, image, _) in &shipped {
                    let (v, bracket) =
                        br.run(|| g1_doit_run(binary, image, flags, &[], &text, None));
                    row.push(bracket);
                    let run = LadderRun::from_values(&v);
                    println!(
                        "rawrule1: {} | {exe} | {name} | round {r} | elapsed_ms {} collections {} pause_us {} max_pause_us {} live_words {} | bracket {}",
                        cell.label(),
                        run.elapsed_ms,
                        run.collections,
                        run.pause_us,
                        run.max_pause_us,
                        run.live_words,
                        bracket.shown()
                    );
                }
            }
            brackets.push((format!("{} | {exe}", cell.label()), row));
            for (name, _, image, log) in &shipped {
                let Some(log) = log else { continue };
                let _ = std::fs::remove_file(&file);
                let _ = g1_doit_run(log, image, flags, &[], &text, Some(&file));
                let log_text = std::fs::read_to_string(&file).unwrap_or_default();
                for line in par_log_lines(&log_text) {
                    println!(
                        "logrule1: {} | {exe} | {name} | run 0 | {line}",
                        cell.label()
                    );
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    print_brackets(&brackets, &br);
    section.end();
}

/// A shape of G.2's `shapes` row (ADR-032 A.5, A.4, G.2): its name, its temporaries, what builds
/// it, what the timed collections are wrapped in, and what checks it after.
struct Shape {
    name: &'static str,
    temps: String,
    build: String,
    check: String,
    /// The build answers by itself: its timed collections run inside its own attempt (`TIMES`
    /// in its text is their number).
    own: bool,
}

/// The `shapes` row's heaps (the brief of slice WS-P9.1, fixed before any reading; the sizes a
/// judgement): a chain of 4 000 000 two-slot Arrays (128 MiB, the copy's worst shape) and the same
/// Arrays held by pages (its control); 200 000 `WeakArray`s of four slots, two referents alive,
/// and 200 000 `Ephemeron`s, half their keys alive; 2 000 000 small objects each given an ID
/// (`identityHash`) and the same objects without (its control); a thousand attempts open at the
/// collections, each holding a hundred 16-slot Arrays at a gate, and the same Arrays after the
/// attempts committed, held in their processes' frames at a second gate (its control); one
/// attempt's graph of 128 MiB collected inside the attempt, and the same graph committed.
fn shapes_list(scaled: impl Fn(u64) -> u64) -> Vec<Shape> {
    let chain = scaled(4_000_000);
    let pages = scaled(4_000);
    let weak = scaled(200_000);
    let ids = scaled(2_000);
    let attempts = scaled(1_000).max(2);
    let big = scaled(933);
    let collect = "RuntimeDiagnostics collectGarbage.";
    // A thousand attempts, each holding a hundred 16-slot Arrays at a gate inside its attempt,
    // then, once the gate opens and it commits, the same Arrays in its frame at a second gate
    // outside it (a process-owned object is not admissible in a `SharedStorage`).
    let futures = format!(
        "gate := SharedStorage size: 1 initial: false. gate2 := SharedStorage size: 1 initial: false. \
         ready := SharedStorage size: {attempts} initial: false. done := SharedStorage size: {attempts} initial: false. \
         fs := (1 to: {attempts}) collect: [ :i | [ | objs | ready at: i put: true. \
             objs := Transaction atomic: [ | o | o := Array new: 100. \
                 1 to: 100 do: [ :j | o at: j put: (Array new: {LEAF_SLOTS}) ]. \
                 [ gate at: 1 ] whileFalse: [ Processor yield ]. o ]. \
             done at: i put: true. [ gate2 at: 1 ] whileFalse: [ Processor yield ]. objs size ] future ]."
    );
    vec![
        Shape {
            name: "chain",
            temps: "var head".to_string(),
            build: format!(
                "head := nil. 1 to: {chain} do: [ :i | | n | n := Array new: 2. n at: 1 put: head. head := n ]."
            ),
            check: "head size = 2 ifFalse: [ Error signal: 'chain' ].".to_string(),
            own: false,
        },
        Shape {
            name: "chain's control: pages",
            temps: "pages".to_string(),
            build: format!(
                "pages := Array new: {pages}. 1 to: {pages} do: [ :p | | page | page := Array new: 1000. \
                 1 to: 1000 do: [ :j | page at: j put: (Array new: 2) ]. pages at: p put: page ]."
            ),
            check: "pages size > 0 ifFalse: [ Error signal: 'pages' ].".to_string(),
            own: false,
        },
        Shape {
            name: "weak and ephemerons",
            temps: "strong weaks ephs".to_string(),
            build: format!(
                "strong := Array new: {weak}. weaks := Array new: {weak}. ephs := Array new: {weak}. \
                 1 to: {weak} do: [ :i | | w | strong at: i put: (Array new: 2). \
                     w := WeakArray new: 4. w at: 1 put: (strong at: i). w at: 2 put: strong. \
                     w at: 3 put: (Array new: 2). w at: 4 put: (Array new: 2). weaks at: i put: w. \
                     ephs at: i put: (Ephemeron key: (i odd ifTrue: [ strong at: i ] ifFalse: [ Array new: 2 ]) \
                         value: (Array new: 2)) ]."
            ),
            check: "(weaks at: 1) size = 4 ifFalse: [ Error signal: 'weak' ].".to_string(),
            own: false,
        },
        Shape {
            name: "IDs",
            temps: "pages".to_string(),
            build: format!(
                "pages := Array new: {ids}. 1 to: {ids} do: [ :p | | page | page := Array new: 1000. \
                 1 to: 1000 do: [ :j | page at: j put: (Array new: 2). (page at: j) identityHash ]. \
                 pages at: p put: page ]."
            ),
            check: "pages size > 0 ifFalse: [ Error signal: 'ids' ].".to_string(),
            own: false,
        },
        Shape {
            name: "IDs' control: no ID",
            temps: "pages".to_string(),
            build: format!(
                "pages := Array new: {ids}. 1 to: {ids} do: [ :p | | page | page := Array new: 1000. \
                 1 to: 1000 do: [ :j | page at: j put: (Array new: 2) ]. pages at: p put: page ]."
            ),
            check: "pages size > 0 ifFalse: [ Error signal: 'ids' ].".to_string(),
            own: false,
        },
        Shape {
            name: "attempts open",
            temps: "gate gate2 ready done fs".to_string(),
            build: format!(
                "{futures} \
                 [ (1 to: {attempts}) allSatisfy: [ :i | ready at: i ] ] whileFalse: [ Processor yield ]. \
                 1 to: 1000 do: [ :k | Processor yield ]."
            ),
            check: "gate at: 1 put: true. gate2 at: 1 put: true. fs do: [ :f | f value ]."
                .to_string(),
            own: false,
        },
        Shape {
            name: "attempts' control: committed",
            temps: "gate gate2 ready done fs".to_string(),
            build: format!(
                "{futures} \
                 [ (1 to: {attempts}) allSatisfy: [ :i | ready at: i ] ] whileFalse: [ Processor yield ]. \
                 gate at: 1 put: true. \
                 [ (1 to: {attempts}) allSatisfy: [ :i | done at: i ] ] whileFalse: [ Processor yield ]. \
                 1 to: 1000 do: [ :k | Processor yield ]."
            ),
            check: "gate2 at: 1 put: true. fs do: [ :f | f value ].".to_string(),
            own: false,
        },
        Shape {
            name: "one attempt's graph, inside",
            temps: String::new(),
            build: format!(
                "Transaction atomic: [ | pages times | pages := Array new: {big}. \
                     1 to: {big} do: [ :p | | page | page := Array new: 1000. \
                         1 to: 1000 do: [ :j | page at: j put: (Array basicNew: {LEAF_SLOTS}) ]. pages at: p put: page ]. \
                     times := OrderedCollection new. {collect} \
                     1 to: TIMES do: [ :k | | c0 c1 | c0 := RuntimeDiagnostics collections. {collect} \
                         c1 := RuntimeDiagnostics collections. \
                         times add: (((c1 at: 2) - (c0 at: 2)) * 1000) rounded ]. \
                     pages size > 0 ifFalse: [ Error signal: 'graph' ]. \
                     {{ (RuntimeDiagnostics collections) at: 4. times asArray }} printString ]"
            ),
            check: String::new(),
            own: true,
        },
        Shape {
            name: "one attempt's graph, committed",
            temps: "pages".to_string(),
            build: format!(
                "pages := Transaction atomic: [ | p | p := Array new: {big}. \
                     1 to: {big} do: [ :q | | page | page := Array new: 1000. \
                         1 to: 1000 do: [ :j | page at: j put: (Array basicNew: {LEAF_SLOTS}) ]. p at: q put: page ]. \
                     p ]."
            ),
            check: "pages size > 0 ifFalse: [ Error signal: 'graph' ].".to_string(),
            own: false,
        },
    ]
}

/// The doit of a shape: built, one settling collection, then `times` requested collections, each
/// timed by `RuntimeDiagnostics collections` (µs); forked, so that `run`'s budget does not count
/// the build's steps. Answers the last live words and each pause. A shape whose build answers by
/// itself (`^`, the collections inside its attempt) is that answer.
fn shape_doit(s: &Shape, times: u64) -> String {
    if s.own {
        return format!(
            "(Task execute: [ {} ]) value",
            s.build.replace("TIMES", &times.to_string())
        );
    }
    format!(
        "(Task execute: [ | {} var c0 var c1 times | {} RuntimeDiagnostics collectGarbage. \
         times := OrderedCollection new. \
         1 to: {times} do: [ :k | c0 := RuntimeDiagnostics collections. RuntimeDiagnostics collectGarbage. \
             c1 := RuntimeDiagnostics collections. times add: (((c1 at: 2) - (c0 at: 2)) * 1000) rounded ]. \
         {} {{ c1 at: 4. times asArray }} printString ]) value",
        s.temps, s.build, s.check
    )
}

/// G.2's `shapes` row (ADR-032 A.5, A.4, G.2): each shape of [`shapes_list`] (`--shapes` narrows
/// them by a prefix of their names) under the reference executor with the count-up's choice and
/// at each `--gc-threads` of the grid ([`g1_grid`]: 1, 4, 8 and 15 by default; slice WS-P9.2 reads
/// one attempt's graph at the x86-64 machines' grid), the copy threads made with the heap
/// (`MANYTALK_GC_EAGER=1`, so that a heap below the 32 MiB mark copies with them too): three timed
/// runs of five collections each, and one `gc-log` run for the serial steps. Prints `rawshape:`
/// and `logshape:` lines and a table of the pauses.
fn shapes(cli: &Cli, args: &Args) {
    let grid = g1_grid(args);
    let section = Section::start(&format!(
        "the copy's shapes (ADR-032 G.2 `shapes`, A.4, A.5): a long chain, weak objects and ephemerons, IDs, a thousand open attempts and one attempt's large graph, against their controls, at {} copy threads",
        grid.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    ));
    let times = 5;
    let only: Option<Vec<String>> = args
        .option("shapes")
        .map(|l| l.split(',').map(str::to_string).collect());
    let list: Vec<Shape> = shapes_list(|x| args.scaled(x))
        .into_iter()
        .filter(|s| {
            only.as_ref()
                .is_none_or(|o| o.iter().any(|p| s.name.starts_with(p.as_str())))
        })
        .collect();
    let counts: Vec<Option<u32>> = std::iter::once(None)
        .chain(grid.iter().copied().map(Some))
        .collect();
    let log = args.option("manytalk-log").map(PathBuf::from);
    let scratch = std::env::temp_dir().join(format!("mt-shapes-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let file = scratch.join("shape.gclog");
    let mut br = Bracketer::from_args(args);
    let mut brackets: LadderBrackets = Vec::new();
    let mut table: Vec<(String, String, Vec<f64>)> = Vec::new();
    for s in &list {
        let doit = shape_doit(s, times);
        for &k in &counts {
            let mut flags = Vec::new();
            let mut env: Vec<(&str, &str)> = Vec::new();
            let shown = match k {
                Some(n) => {
                    flags.extend(["--gc-threads".to_string(), n.to_string()]);
                    env.push(("MANYTALK_GC_EAGER", "1"));
                    format!("{n} threads")
                }
                None => "the count-up's choice".to_string(),
            };
            let _ = g1_doit_run(&cli.manytalk, &cli.image, &flags, &env, &doit, None);
            br.forget();
            let mut row = Vec::new();
            let mut pauses = Vec::new();
            for r in 0..3 {
                let (v, bracket) =
                    br.run(|| g1_doit_run(&cli.manytalk, &cli.image, &flags, &env, &doit, None));
                row.push(bracket);
                println!(
                    "rawshape: {} | {shown} | run {r} | live_words {} pauses_us {:?} | bracket {}",
                    s.name,
                    v[0],
                    &v[1..],
                    bracket.shown()
                );
                pauses.extend(v[1..].iter().map(|us| us / 1e3));
            }
            brackets.push((format!("{} | {shown}", s.name), row));
            table.push((s.name.to_string(), shown.clone(), pauses));
            if let Some(log) = &log {
                let _ = std::fs::remove_file(&file);
                let _ = g1_doit_run(log, &cli.image, &flags, &env, &doit, Some(&file));
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                for line in par_log_lines(&text) {
                    println!("logshape: {} | {shown} | run 0 | {line}", s.name);
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!(
        "\n**The shapes' pauses** (the timed runs' requested collections, ms: median (range)):\n"
    );
    println!("| shape | copy threads | pause, ms |");
    println!("|---|---|---|");
    for (name, shown, pauses) in &table {
        println!("| {name} | {shown} | {} |", g2_spread(pauses, 2));
    }
    print_brackets(&brackets, &br);
    section.end();
}

/// Windows' processor time (s) and threads of `pid`, PowerShell's `Get-Process` (its
/// `TotalProcessorTime` written in the invariant culture, the display language's decimal comma
/// aside; slice WS-P9.2): `None` where it does not answer.
fn g2_windows_process(pid: u32) -> Option<(f64, f64)> {
    let script = format!(
        "$p = Get-Process -Id {pid}; \
         $p.TotalProcessorTime.TotalSeconds.ToString([cultureinfo]::InvariantCulture) + ' ' + $p.Threads.Count"
    );
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut words = text.split_whitespace();
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

/// The processor time `ps` reports for `pid`, s (`[[dd-]hh:]mm:ss.cc`); NaN where none. On Linux
/// (slice WS-P9.2) `/proc/<pid>/stat`'s user and system time, in the clock ticks of 100 a second
/// that `/proc` counts in, since `ps` shows whole seconds there; on Windows `Get-Process`'s
/// ([`g2_windows_process`]).
fn g2_cpu_seconds(pid: u32) -> f64 {
    if cfg!(target_os = "linux") {
        let Ok(text) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            return f64::NAN;
        };
        // After the command's name in parentheses: the state is field 3, utime 14, stime 15.
        let fields: Vec<&str> = text
            .rsplit_once(')')
            .map_or("", |(_, rest)| rest)
            .split_whitespace()
            .collect();
        let tick = |i: usize| fields.get(i).and_then(|f| f.parse::<f64>().ok());
        return match (tick(11), tick(12)) {
            (Some(user), Some(system)) => (user + system) / 100.0,
            _ => f64::NAN,
        };
    }
    if cfg!(windows) {
        return g2_windows_process(pid).map_or(f64::NAN, |(seconds, _)| seconds);
    }
    if !cfg!(target_os = "macos") {
        return f64::NAN;
    }
    let Ok(out) = std::process::Command::new("ps")
        .args(["-o", "time=", "-p", &pid.to_string()])
        .output()
    else {
        return f64::NAN;
    };
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let (days, rest) = match text.split_once('-') {
        Some((d, r)) => (d.parse::<f64>().unwrap_or(0.0), r.to_string()),
        None => (0.0, text),
    };
    let parts: Vec<f64> = rest.split(':').filter_map(|p| p.parse().ok()).collect();
    let secs = parts.iter().fold(0.0, |acc, p| acc * 60.0 + p);
    if parts.is_empty() {
        f64::NAN
    } else {
        days * 86_400.0 + secs
    }
}

/// The threads of `pid` (`ps -M`'s lines less its header); NaN where none. On Linux (slice
/// WS-P9.2) the entries of `/proc/<pid>/task`; on Windows `Get-Process`'s ([`g2_windows_process`]).
fn g2_threads(pid: u32) -> f64 {
    if cfg!(target_os = "linux") {
        return std::fs::read_dir(format!("/proc/{pid}/task"))
            .map_or(f64::NAN, |d| d.count() as f64);
    }
    if cfg!(windows) {
        return g2_windows_process(pid).map_or(f64::NAN, |(_, threads)| threads);
    }
    if !cfg!(target_os = "macos") {
        return f64::NAN;
    }
    std::process::Command::new("ps")
        .args(["-M", "-p", &pid.to_string()])
        .output()
        .map_or(f64::NAN, |o| {
            String::from_utf8_lossy(&o.stdout).lines().count() as f64 - 1.0
        })
}

/// G.2's `idle` row (ADR-032 B.4, G.2; WS-R1P.1's review m7): idle `serve`s on `--port 0`, side by
/// side — the build with its count-up (its copy threads parked), the build at `--gc-threads 1`,
/// since slice WS-P9.2 the build at the grid's largest count ([`g1_grid`]: 15 by default, 63 on the
/// x86-64 machines' grid) with its copy threads made with the heap (`MANYTALK_GC_EAGER=1`), all of
/// them parked (B.4's claim at the largest pool, the integrator's ruling of 2026-11-14), and the
/// base (`--control`, `--control-image`) —, each started, its ready line awaited (never
/// printed: it carries the session's token), then its processor time and threads read, `--idle-s`
/// seconds left idle (default 60), read again, and stopped by a `stop` line on its standard input
/// (its exact pid killed if it does not end within 10 s); `--idle-runs` rounds (default 2).
fn idle(cli: &Cli, args: &Args) {
    use std::io::{BufRead, Write};
    let section = Section::start(
        "an idle server (ADR-032 G.2 `idle`, B.4): its processor time over a minute with the copy threads parked",
    );
    let seconds: u64 = args
        .option("idle-s")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 5 } else { 60 });
    let rounds: usize = args
        .option("idle-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    let largest = g1_grid(args).last().copied().unwrap_or(15);
    type Server = (
        &'static str,
        PathBuf,
        Vec<String>,
        Vec<(&'static str, &'static str)>,
    );
    let mut servers: Vec<Server> = vec![
        (
            "build, the count-up",
            cli.manytalk.clone(),
            vec![
                "serve".into(),
                "--reference".into(),
                "--image".into(),
                cli.image.display().to_string(),
                "--port".into(),
                "0".into(),
            ],
            Vec::new(),
        ),
        (
            "build, --gc-threads 1",
            cli.manytalk.clone(),
            vec![
                "serve".into(),
                "--reference".into(),
                "--image".into(),
                cli.image.display().to_string(),
                "--port".into(),
                "0".into(),
                "--gc-threads".into(),
                "1".into(),
            ],
            Vec::new(),
        ),
        (
            leak(format!(
                "build, --gc-threads {largest}, the copy threads made with the heap"
            )),
            cli.manytalk.clone(),
            vec![
                "serve".into(),
                "--reference".into(),
                "--image".into(),
                cli.image.display().to_string(),
                "--port".into(),
                "0".into(),
                "--gc-threads".into(),
                largest.to_string(),
            ],
            vec![("MANYTALK_GC_EAGER", "1")],
        ),
    ];
    if let Some(c) = args.option("control") {
        let image = args
            .option("control-image")
            .map_or_else(|| cli.image.display().to_string(), str::to_string);
        servers.push((
            "base",
            PathBuf::from(c),
            vec![
                "serve".into(),
                "--reference".into(),
                "--image".into(),
                image,
                "--port".into(),
                "0".into(),
            ],
            Vec::new(),
        ));
    }
    let mut rows: Vec<(String, Vec<f64>, Vec<f64>)> = servers
        .iter()
        .map(|(n, _, _, _)| (n.to_string(), Vec::new(), Vec::new()))
        .collect();
    for round in 0..rounds {
        let mut running = Vec::new();
        for (name, binary, argv, env) in &servers {
            let mut child = std::process::Command::new(binary)
                .args(argv)
                .envs(env.iter().copied())
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("serve starts");
            let stdout = child.stdout.take().expect("its output");
            let mut reader = std::io::BufReader::new(stdout);
            let mut line = String::new();
            let mut ready = false;
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                if line.starts_with("serving ") {
                    ready = true;
                    break;
                }
                line.clear();
            }
            assert!(ready, "{name}: serve printed no ready line");
            running.push((name, child, reader));
        }
        let before: Vec<(f64, f64)> = running
            .iter()
            .map(|(_, c, _)| (g2_cpu_seconds(c.id()), g2_threads(c.id())))
            .collect();
        std::thread::sleep(std::time::Duration::from_secs(seconds));
        let after: Vec<(f64, f64)> = running
            .iter()
            .map(|(_, c, _)| (g2_cpu_seconds(c.id()), g2_threads(c.id())))
            .collect();
        for (k, (name, mut child, _reader)) in running.into_iter().enumerate() {
            if let Some(stdin) = child.stdin.as_mut() {
                let _ = stdin.write_all(b"stop\n");
            }
            let started = Instant::now();
            let mut stopped = false;
            while started.elapsed().as_secs() < 10 {
                if child.try_wait().ok().flatten().is_some() {
                    stopped = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            if !stopped {
                let _ = child.kill();
                let _ = child.wait();
            }
            let cpu = after[k].0 - before[k].0;
            rows[k].1.push(cpu * 1e3);
            rows[k].2.push(after[k].1);
            println!(
                "rawidle: {name} | round {round} | cpu_s before {} after {} | threads before {} after {} | idle_s {seconds} | stopped {}",
                before[k].0,
                after[k].0,
                before[k].1,
                after[k].1,
                if stopped {
                    "by its stop line"
                } else {
                    "killed by pid"
                }
            );
        }
    }
    println!("\n**Idle servers** ({rounds} rounds of {seconds} s, side by side):\n");
    println!("| server | processor time over the idle period, ms: median (range) | threads |");
    println!("|---|---|---|");
    for (name, cpu, threads) in &rows {
        println!(
            "| {name} | {} | {} |",
            g2_spread(cpu, 0),
            g2_spread(threads, 0)
        );
    }
    section.end();
}

/// G.2's `oversubscribed` row (ADR-032 B.3, B.4, G.2): the `heap` section's doit over 256 MB of
/// small objects, five requested collections, under the reference executor at `--gc-threads` the
/// grid's largest count ([`g1_grid`]: 15 by default) and 8 (the copy threads made with the heap)
/// and at the count-up's choice, each with no busy thread and with as many busy threads of this
/// bench as the count (the grid's largest at the count-up's choice), spinning at the system's
/// default priority for the run's length: three timed runs and one `gc-log` run (each
/// collection's threads and the busiest and idlest thread's words).
fn oversubscribed(cli: &Cli, args: &Args) {
    let largest = g1_grid(args).last().copied().unwrap_or(15);
    let mut counts = vec![Some(largest), Some(8), None];
    counts.dedup();
    let section = Section::start(
        "copy threads oversubscribed (ADR-032 G.2 `oversubscribed`, B.3, B.4): k copy threads while k busy threads run",
    );
    let pages = args.scaled(1_780);
    let doit = heap_doit(pages, 5, true);
    let log = args.option("manytalk-log").map(PathBuf::from);
    let scratch = std::env::temp_dir().join(format!("mt-over-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let file = scratch.join("over.gclog");
    let mut br = Bracketer::from_args(args);
    let mut brackets: LadderBrackets = Vec::new();
    let mut table = Vec::new();
    for k in counts {
        let (flags, env, shown): (Vec<String>, Vec<(&str, &str)>, String) = match k {
            Some(n) => (
                vec!["--gc-threads".to_string(), n.to_string()],
                vec![("MANYTALK_GC_EAGER", "1")],
                format!("{n} threads"),
            ),
            None => (Vec::new(), Vec::new(), "the count-up's choice".to_string()),
        };
        for busy in [0usize, k.unwrap_or(largest) as usize] {
            let run_with_busy = |binary: &Path, log_file: Option<&Path>| -> Vec<f64> {
                let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                let spinners: Vec<_> = (0..busy)
                    .map(|_| {
                        let stop = stop.clone();
                        std::thread::spawn(move || {
                            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                                std::hint::spin_loop();
                            }
                        })
                    })
                    .collect();
                let v = g1_doit_run(binary, &cli.image, &flags, &env, &doit, log_file);
                stop.store(true, std::sync::atomic::Ordering::Relaxed);
                for s in spinners {
                    let _ = s.join();
                }
                v
            };
            let _ = run_with_busy(&cli.manytalk, None);
            br.forget();
            let mut row = Vec::new();
            let mut means = Vec::new();
            for r in 0..3 {
                let (v, bracket) = br.run(|| run_with_busy(&cli.manytalk, None));
                row.push(bracket);
                // `heap_doit`'s answer: wall, objects, collections, pause µs, live words, roots.
                let mean = v[3] / v[2].max(1.0) / 1e3;
                means.push(mean);
                println!(
                    "rawover: {shown} | busy {busy} | run {r} | values {v:?} mean_pause_ms {mean:.3} | bracket {}",
                    bracket.shown()
                );
            }
            brackets.push((format!("{shown} | busy {busy}"), row));
            table.push((shown.clone(), busy, means));
            if let Some(log) = &log {
                let _ = std::fs::remove_file(&file);
                let _ = run_with_busy(log, Some(&file));
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                for line in par_log_lines(&text) {
                    println!("logover: {shown} | busy {busy} | run 0 | {line}");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!(
        "\n**Oversubscribed** (the mean pause of five requested collections over 256 MB, ms: median (range) of three runs):\n"
    );
    println!("| copy threads | busy threads | mean pause, ms |");
    println!("|---|---:|---|");
    for (shown, busy, means) in &table {
        println!("| {shown} | {busy} | {} |", g2_spread(means, 2));
    }
    print_brackets(&brackets, &br);
    section.end();
}

// ------------------------------------------------------------------------------------------
// ADR-034 E.2's `compact` and `switch` rows (slice WS-P10.1): the sliding compaction's pause per
// live MiB, its phases, dense prefix and chains; `auto`'s switch and return, and the first copy
// after a requested compaction
// ------------------------------------------------------------------------------------------

/// The words of one page of the `compact` row's graph: an `Array` of 1 000 slots and its 1 000
/// 16-slot `Array`s, each with its two header words.
const COMPACT_PAGE_WORDS: u64 = 1_000 + 2 + 1_000 * (LEAF_SLOTS + 2);

/// The `compact` row's sample (ADR-034 E.2; slice WS-P10.1, fixed before any reading): `reps`
/// times, a graph of `pages` pages of 1 000 16-slot `Array`s (WS-P1.1's `heap` graph) built over
/// the image and compacted once whole (every word live, the layout in allocation order, no chunk
/// tails), then words dropped so that `permille` of the graph's words stay live — `top`: the last
/// pages, the garbage at the top of the heap above a dense prefix; scattered: every k-th leaf over
/// all pages by an error accumulator, the garbage spread evenly above the image —, then the
/// measured compaction, requested; then the graph dropped whole and the heap compacted back to the
/// image, so that each repetition lays the graph out alike. Run under `--gc-compact always`, so
/// that every collection, the rule's during the build too, keeps allocation order. Forked, as rung
/// 10 is, so that `run`'s budget does not count its steps. Answers, per repetition, the live words
/// before the graph and with it, the words dropped, the collection count before the measured
/// compaction (its `gc-log` record's `n`) and `RuntimeDiagnostics compactions`' count, last pause
/// (µs), live words, moved words, dense prefix and threads after it.
fn compact_doit(pages: u64, permille: u64, top: bool, reps: u64) -> String {
    let leaves: String = (1..=8)
        .map(|k| format!("page at: b + {k} put: (Array basicNew: {LEAF_SLOTS})."))
        .collect::<Vec<_>>()
        .join(" ");
    // Plain temporaries are assign-once (ADR-012 §2): the accumulator is a `var` cell.
    let (acc, drop) = if top {
        (
            "",
            format!(
                "n := (dead + {half}) // {COMPACT_PAGE_WORDS} min: {pages}. \
                 dropped := n * {COMPACT_PAGE_WORDS}. \
                 {pages} - n + 1 to: {pages} do: [ :p | pages at: p put: nil ].",
                half = COMPACT_PAGE_WORDS / 2
            ),
        )
    } else {
        (
            "var acc",
            format!(
                "n := dead // {w} min: {pages} * 1000. dropped := n * {w}. acc := 0. \
             1 to: {pages} do: [ :p | | page | page := pages at: p. \
                 1 to: 1000 do: [ :j | acc := acc + n. \
                     acc >= ({pages} * 1000) ifTrue: [ acc := acc - ({pages} * 1000). page at: j put: nil ] ] ].",
                w = LEAF_SLOTS + 2
            ),
        )
    };
    format!(
        "(Task execute: [ | out | out := OrderedCollection new. \
         1 to: {reps} do: [ :rep | | var pages live0 live1 dead n dropped {acc} c0 c | \
             RuntimeDiagnostics collectGarbage. live0 := (RuntimeDiagnostics collections) at: 4. \
             pages := Array new: {pages}. \
             1 to: {pages} do: [ :p | | page | page := Array new: 1000. \
                 0 to: 124 do: [ :j | | b | b := j * 8. {leaves} ]. pages at: p put: page ]. \
             RuntimeDiagnostics collectGarbage. live1 := (RuntimeDiagnostics collections) at: 4. \
             dead := (live1 - live0) * (1000 - {permille}) // 1000. \
             {drop} \
             c0 := (RuntimeDiagnostics collections) at: 1. \
             RuntimeDiagnostics collectGarbage. \
             c := RuntimeDiagnostics compactions. \
             out add: {{ live0. live1. dropped. c0. c at: 1. ((c at: 2) * 1000) rounded. c at: 4. c at: 5. c at: 6. c at: 7 }}. \
             pages := nil. RuntimeDiagnostics collectGarbage ]. \
         out asArray printString ]) value"
    )
}

/// The fields of one `gc-log` record line (`n=… cause=… pause_ns=…`) as `(name, value)` pairs.
fn log_fields(line: &str) -> Vec<(&str, &str)> {
    line.split_whitespace()
        .filter_map(|p| p.split_once('='))
        .collect()
}

/// A `gc-log` record's field `name` as a number (NaN when absent).
fn log_number(fields: &[(&str, &str)], name: &str) -> f64 {
    fields
        .iter()
        .find(|(k, _)| *k == name)
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(f64::NAN)
}

/// A thread setting of the `compact` row (slice WS-P10.2; ADR-034 E.3, fixed before any reading):
/// a copy-thread count, `--gc-threads N`, or the count-up's choice, no `--gc-threads`; and the copy
/// threads' placement, `--gc-placement NAME` (ADR-032 D.3), `None` the session's own for that
/// setting (`spread` under `--gc-threads`, `compact` with the count-up).
#[derive(Clone, Debug, PartialEq, Eq)]
struct CompactThreads {
    /// `Some(n)`: `--gc-threads n`; `None`: the count-up's choice.
    count: Option<u32>,
    /// `--gc-placement`'s name, or the session's default.
    placement: Option<&'static str>,
}

impl CompactThreads {
    /// The setting as the lines and the table name it: `15`, `up`, `63 spread`, `up compact`.
    fn label(&self) -> String {
        let count = self
            .count
            .map_or_else(|| "up".to_string(), |n| n.to_string());
        match self.placement {
            Some(p) => format!("{count} {p}"),
            None => count,
        }
    }

    /// The `run` options of the setting.
    fn flags(&self) -> Vec<String> {
        let mut f = Vec::new();
        if let Some(n) = self.count {
            f.extend(["--gc-threads".to_string(), n.to_string()]);
        }
        if let Some(p) = self.placement {
            f.extend(["--gc-placement".to_string(), p.to_string()]);
        }
        f
    }
}

/// The `compact` row's thread settings (slice WS-P10.2): `--compact-threads a,b,…`, each a count
/// of 1 to [`mt_heap::MAX_COPY_THREADS`], `cap` ([`g1_count`]) or `up` (the count-up's choice),
/// optionally followed by `:compact`, `:spread` or `:none`, the copy threads' placement
/// (`63:spread`, `up:compact`); without it WS-P10.1's form, the counts of `--gc-grid` at the
/// session's placement.
fn compact_threads(args: &Args) -> Vec<CompactThreads> {
    let Some(list) = args.option("compact-threads") else {
        return g1_grid(args)
            .into_iter()
            .map(|n| CompactThreads {
                count: Some(n),
                placement: None,
            })
            .collect();
    };
    let cap = g1_cap();
    list.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|token| {
            let (count, placement) = match token.split_once(':') {
                Some((c, p)) => (c, Some(p)),
                None => (token, None),
            };
            CompactThreads {
                count: (count != "up").then(|| g1_count(count, cap)),
                placement: placement.map(|p| match p {
                    "compact" => "compact",
                    "spread" => "spread",
                    "none" => "none",
                    _ => panic!(
                        "--compact-threads: {token:?}: a placement is compact, spread or none"
                    ),
                }),
            }
        })
        .collect()
}

/// ADR-034 E.2's `compact` row (slice WS-P10.1, fixed before any reading): the sliding compaction's
/// pause per live MiB over heaps of `--compact-mibs` (10, 100 and 1 024 MiB of graph; the largest
/// first) at live fractions `--fractions` (0.5, 0.9, 0.99, 0.999 of the graph's words) with the
/// garbage at the top and scattered ([`compact_doit`]), at the copy threads of `--gc-grid` (1, 4,
/// 8 and 15; `--gc-threads N`, the copy threads made with the heap, `MANYTALK_GC_EAGER=1`) under
/// the reference executor and `--gc-compact always`, each process `--compact-reps` repetitions (5)
/// of the measured compaction, bracketed as one. The binary is the measuring build `gc-log`
/// (`--manytalk-log`), whose records give each phase (mark, summary, slide, clear, install), the
/// dense prefix, the words moved, the longest chain of waits and the threads; regions of 2 048
/// words. With `--region-logs 512=PATH,8192=PATH` — the measuring builds `gc-log,compact-regions`
/// built with `MANYTALK_COMPACT_REGION_WORDS` (the region size is no knob in the shipped build) —
/// the same at `--region-mibs` (100 and 1 024) and `--region-threads` (1 and 15). Prints
/// `rawcompact:` lines, one per measured compaction, and a table of medians.
///
/// Slice WS-P10.2 (ADR-034 E.3, fixed before any reading): `--compact-threads` names the thread
/// settings instead of `--gc-grid`'s counts — any count, the count-up's choice and a placement
/// each ([`compact_threads`]) —; and `--compact-copy on` sets **the copy beside each cell**: the
/// same doit, binary, threads and placement under `--gc-compact never`, run right after the
/// compaction's process, its measured collection a copy of the same live words (`rawcopy:`
/// lines; the table's copy columns and the compaction's pause per live MiB over the copy's), E.3's
/// question whether the slide meets the bandwidth the copy meets (ADR-032 D.2).
fn compact_row(cli: &Cli, args: &Args) {
    let section = Section::start(
        "the sliding compaction's pause per live MiB (ADR-034 E.2 `compact`, E.3, A.1 to A.4): heaps of 10 MiB to 1 GiB at live fractions 0.5 to 0.999, the garbage at the top and scattered, at the thread settings and regions of 512, 2 048 and 8 192 words, the copy beside",
    );
    let list = |key: &str, default: &str| -> Vec<String> {
        args.option(key)
            .unwrap_or(default)
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let numbers = |key: &str, default: &str| -> Vec<u64> {
        list(key, default)
            .iter()
            .map(|s| s.parse().unwrap_or_else(|_| panic!("--{key}: {s:?}")))
            .collect()
    };
    let mut mibs = numbers("compact-mibs", "10,100,1024");
    mibs.sort_unstable_by(|a, b| b.cmp(a));
    let fractions: Vec<u64> = list("fractions", "0.5,0.9,0.99,0.999")
        .iter()
        .map(|f| {
            let v: f64 = f.parse().unwrap_or_else(|_| panic!("--fractions: {f:?}"));
            assert!(v > 0.0 && v < 1.0, "--fractions: {f:?}");
            (v * 1000.0).round() as u64
        })
        .collect();
    let placements: Vec<bool> = list("placements", "top,scattered")
        .iter()
        .map(|p| match p.as_str() {
            "top" => true,
            "scattered" => false,
            _ => panic!("--placements takes top and scattered, not {p:?}"),
        })
        .collect();
    let reps: u64 = args
        .option("compact-reps")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 1 } else { 5 });
    // Graphs of 512 MiB and more: `--compact-reps-large` repetitions (as `--compact-reps` by
    // default), each rebuilding the graph (about 7 s at 1 GiB).
    let reps_large: u64 = args
        .option("compact-reps-large")
        .and_then(|v| v.parse().ok())
        .unwrap_or(reps);
    // Slice WS-P10.2: the copy beside each cell of the main build (not the region builds').
    let copy_beside = args.option("compact-copy") == Some("on");
    let settings = compact_threads(args);
    let main_log = PathBuf::from(
        args.option("manytalk-log")
            .expect("the `compact` row runs the measuring build `gc-log` (--manytalk-log)"),
    );
    // (the regions' label, its words, the binary, the sizes, the thread settings): `2048` the
    // measuring build `gc-log` itself; `--region-logs` names each region build by its words, a
    // suffix telling a second build of the same size apart (`2048r`, the region builds' own
    // 2 048).
    type RegionBuild = (String, u64, PathBuf, Vec<u64>, Vec<CompactThreads>);
    let mut binaries: Vec<RegionBuild> = vec![(
        "2048".to_string(),
        2048,
        main_log,
        mibs.clone(),
        settings.clone(),
    )];
    let region_mibs = {
        let mut v = numbers("region-mibs", "100,1024");
        v.sort_unstable_by(|a, b| b.cmp(a));
        v
    };
    let region_threads: Vec<CompactThreads> = numbers("region-threads", "1,15")
        .iter()
        .map(|&n| CompactThreads {
            count: Some(u32::try_from(n).expect("a thread count")),
            placement: None,
        })
        .collect();
    for (name, words, path) in list("region-logs", "").iter().filter_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        let digits: String = k.chars().take_while(char::is_ascii_digit).collect();
        Some((k.to_string(), digits.parse::<u64>().ok()?, PathBuf::from(v)))
    }) {
        binaries.push((
            name,
            words,
            path,
            region_mibs.clone(),
            region_threads.clone(),
        ));
    }
    let shown = |s: &[CompactThreads]| {
        s.iter()
            .map(CompactThreads::label)
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!(
        "\nThe sample: per process {reps} repetitions ({reps_large} from 512 MiB); graphs {mibs:?} MiB; live fractions {} of the graph's words; placements {}; `--gc-compact always`, the reference executor, `--gc-threads N` (or the count-up's choice, `up`) with the copy threads made with the heap, `--gc-placement` where named; regions {}; the copy beside each cell of the 2 048-word build: {}.",
        fractions
            .iter()
            .map(|f| format!("{:.3}", *f as f64 / 1000.0))
            .collect::<Vec<_>>()
            .join(", "),
        list("placements", "top,scattered").join(", "),
        binaries
            .iter()
            .map(|(name, w, p, m, t)| format!(
                "{name}: {w} words ({}; {m:?} MiB at the thread settings {})",
                p.display(),
                shown(t)
            ))
            .collect::<Vec<_>>()
            .join("; "),
        if copy_beside {
            "the same doit, binary, threads and placement under `--gc-compact never`, right after"
        } else {
            "off"
        }
    );
    let scratch = std::env::temp_dir().join(format!("mt-compact-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let file = scratch.join("compact.gclog");
    let mut br = Bracketer::from_args(args);
    let mut brackets: LadderBrackets = Vec::new();
    // (regions, MiB, permille, top, thread setting) -> per repetition (pause ms, ms per live MiB,
    // mark, summary, slide, clear, install ms, dense prefix share, chain, threads, live fraction),
    // and the copy's per repetition (pause ms, ms per live MiB, threads).
    type Key = (String, u64, u64, bool, String);
    type Cells = (Vec<[f64; 11]>, Vec<[f64; 3]>);
    let mut table: Vec<(Key, Cells)> = Vec::new();
    for (words, _, binary, sizes, threads) in &binaries {
        for &mib in sizes {
            let pages = args
                .scaled((mib * (1 << 20) / OBJECT_BYTES).div_ceil(1_000))
                .max(1);
            for &permille in &fractions {
                for &top in &placements {
                    let doit = compact_doit(
                        pages,
                        permille,
                        top,
                        if mib >= 512 { reps_large } else { reps },
                    );
                    let place = if top { "top" } else { "scattered" };
                    let mut row = Vec::new();
                    for setting in threads {
                        let label = setting.label();
                        let run = |method: &str, br: &mut Bracketer| {
                            let mut flags = vec!["--gc-compact".to_string(), method.to_string()];
                            flags.extend(setting.flags());
                            let env = [("MANYTALK_GC_EAGER", "1")];
                            let ((values, text), bracket) = br.run(|| {
                                let _ = std::fs::remove_file(&file);
                                let v = g1_doit_run(
                                    binary,
                                    &cli.image,
                                    &flags,
                                    &env,
                                    &doit,
                                    Some(&file),
                                );
                                (v, std::fs::read_to_string(&file).unwrap_or_default())
                            });
                            (values, text, bracket)
                        };
                        let (values, text, bracket) = run("always", &mut br);
                        row.push(bracket);
                        let records: Vec<Vec<(&str, &str)>> =
                            par_log_lines(&text).into_iter().map(log_fields).collect();
                        let mut cells = Vec::new();
                        for (r, v) in values.chunks(10).enumerate() {
                            if v.len() < 10 {
                                break;
                            }
                            let (live0, live1, dropped, c0) = (v[0], v[1], v[2], v[3]);
                            let rec = records
                                .iter()
                                .find(|f| log_number(f, "n") == c0)
                                .unwrap_or_else(|| panic!("no gc-log record n={c0}"));
                            let get = |k: &str| log_number(rec, k);
                            assert_eq!(
                                rec.iter().find(|(k, _)| *k == "method").map(|(_, v)| *v),
                                Some("compact"),
                                "the measured collection compacts"
                            );
                            let live = get("copied_words");
                            let carved = get("used_words");
                            let pause_ms = get("pause_ns") / 1e6;
                            let per_mib = pause_ms / (live * 8.0 / f64::from(1u32 << 20));
                            let ms = |k: &str| get(k) / 1e6;
                            let cell = [
                                pause_ms,
                                per_mib,
                                ms("mark_ns"),
                                ms("summary_ns"),
                                ms("slide_ns"),
                                ms("clear_ns"),
                                ms("install_ns"),
                                get("dense_prefix_words") / live,
                                get("chain"),
                                get("threads"),
                                live / carved,
                            ];
                            println!(
                                "rawcompact: regions {words} | {mib} MiB | f {:.3} | {place} | {label} threads | rep {r} | live0 {live0} live1 {live1} dropped {dropped} carved_words {carved} live_words {live} f_heap {:.4} pause_ns {} per_live_mib_ms {per_mib:.4} mark_ns {} summary_ns {} slide_ns {} clear_ns {} install_ns {} dense_prefix_words {} moved_words {} chain {} chain_uncut {} shadows {} shadows_buffered {} shadows_in_place {} rescans {} threads {} planned {} doit_pause_us {} | bracket {}",
                                permille as f64 / 1000.0,
                                live / carved,
                                get("pause_ns"),
                                get("mark_ns"),
                                get("summary_ns"),
                                get("slide_ns"),
                                get("clear_ns"),
                                get("install_ns"),
                                get("dense_prefix_words"),
                                get("moved_words"),
                                get("chain"),
                                // D132 (slice WS-RC6): A.4's chain without the shadows' cut, and
                                // the shadows.
                                get("chain_uncut"),
                                get("shadows"),
                                get("shadows_buffered"),
                                get("shadows_in_place"),
                                get("rescans"),
                                get("threads"),
                                get("planned"),
                                v[5],
                                bracket.shown()
                            );
                            cells.push(cell);
                        }
                        // The copy beside (slice WS-P10.2): the same process under `never`, its
                        // measured collection a copy of the same live words.
                        let mut copies = Vec::new();
                        if copy_beside && words == "2048" {
                            let (values, text, bracket) = run("never", &mut br);
                            row.push(bracket);
                            let records: Vec<Vec<(&str, &str)>> =
                                par_log_lines(&text).into_iter().map(log_fields).collect();
                            for (r, v) in values.chunks(10).enumerate() {
                                if v.len() < 10 {
                                    break;
                                }
                                let (live1, c0) = (v[1], v[3]);
                                let rec = records
                                    .iter()
                                    .find(|f| log_number(f, "n") == c0)
                                    .unwrap_or_else(|| panic!("no gc-log record n={c0}"));
                                let get = |k: &str| log_number(rec, k);
                                assert_eq!(
                                    rec.iter().find(|(k, _)| *k == "method").map(|(_, v)| *v),
                                    Some("copy"),
                                    "the copy beside copies"
                                );
                                let live = get("copied_words");
                                let pause_ms = get("pause_ns") / 1e6;
                                let per_mib = pause_ms / (live * 8.0 / f64::from(1u32 << 20));
                                println!(
                                    "rawcopy: regions {words} | {mib} MiB | f {:.3} | {place} | {label} threads | rep {r} | live1 {live1} carved_words {} live_words {live} pause_ns {} per_live_mib_ms {per_mib:.4} threads {} planned {} roots_ns {} scan_ns {} weak_ns {} join_ns {} install_ns {} lane_words_min {} lane_words_max {} | bracket {}",
                                    permille as f64 / 1000.0,
                                    get("used_words"),
                                    get("pause_ns"),
                                    get("threads"),
                                    get("planned"),
                                    get("roots_ns"),
                                    get("scan_ns"),
                                    get("weak_ns"),
                                    get("join_ns"),
                                    get("install_ns"),
                                    get("lane_words_min"),
                                    get("lane_words_max"),
                                    bracket.shown()
                                );
                                copies.push([pause_ms, per_mib, get("threads")]);
                            }
                        }
                        table.push(((words.clone(), mib, permille, top, label), (cells, copies)));
                    }
                    brackets.push((
                        format!(
                            "regions {words} | {mib} MiB | f {:.3} | {place}",
                            permille as f64 / 1000.0
                        ),
                        row,
                    ));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!(
        "\n**The compactions** (medians over the repetitions; ms; the dense prefix a share of the live words; f_heap the live words over the carved words, the image's included{}):\n",
        if copy_beside {
            "; the copy beside: the same cell under `--gc-compact never`, and the compaction's pause per live MiB over the copy's"
        } else {
            ""
        }
    );
    let copy_head = if copy_beside {
        " copy pause | copy ms per live MiB | copy threads | compaction ÷ copy |"
    } else {
        ""
    };
    let copy_rule = if copy_beside {
        "---:|---:|---:|---:|"
    } else {
        ""
    };
    println!(
        "| regions | graph MiB | f | garbage | threads | pause | ms per live MiB | mark | summary | slide | clear | install | dense prefix | longest chain | threads that worked | f_heap |{copy_head}"
    );
    println!(
        "|---:|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|{copy_rule}"
    );
    for ((words, mib, permille, top, label), (cells, copies)) in &table {
        let med = |i: usize| -> f64 {
            let mut v: Vec<f64> = cells.iter().map(|c| c[i]).collect();
            if v.is_empty() {
                f64::NAN
            } else {
                median(&mut v)
            }
        };
        let cmed = |i: usize| -> f64 {
            let mut v: Vec<f64> = copies.iter().map(|c| c[i]).collect();
            if v.is_empty() {
                f64::NAN
            } else {
                median(&mut v)
            }
        };
        let copy_cols = if copy_beside {
            format!(
                " {} | {} | {:.0} | {} |",
                f2(cmed(0)),
                f3(cmed(1)),
                cmed(2),
                f2(med(1) / cmed(1))
            )
        } else {
            String::new()
        };
        println!(
            "| {words} | {mib} | {:.3} | {} | {label} | {} | {} | {} | {} | {} | {} | {} | {} | {:.0} | {:.0} | {} |{copy_cols}",
            *permille as f64 / 1000.0,
            if *top { "top" } else { "scattered" },
            f2(med(0)),
            f3(med(1)),
            f2(med(2)),
            f2(med(3)),
            f2(med(4)),
            f2(med(5)),
            f2(med(6)),
            f3(med(7)),
            med(8),
            med(9),
            f3(med(10))
        );
    }
    print_brackets(&brackets, &br);
    section.end();
}

/// The `switch` row's second sample (ADR-034 B.4, E.2 `switch`; slice WS-P10.1, fixed before any
/// reading): rung 10's retained heap of `pages` pages built and held, three requested
/// collections (both semispaces touched), `RuntimeDiagnostics collectGarbageCompacting` (the idle
/// semispace's pages and the side tables given back, nothing touched ahead), then three requested
/// collections again: the first of them copies into pages none has touched. Forked. Answers the
/// collection count before the requested compaction (its `gc-log` record's `n`).
fn requested_compaction_doit(pages: u64) -> String {
    let leaves: String = (1..=8)
        .map(|k| format!("page at: b + {k} put: (Array basicNew: {LEAF_SLOTS})."))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "(Task execute: [ | pages c0 | pages := Array new: {pages}. \
         1 to: {pages} do: [ :p | | page | page := Array new: 1000. \
             0 to: 124 do: [ :j | | b | b := j * 8. {leaves} ]. pages at: p put: page ]. \
         1 to: 3 do: [ :k | RuntimeDiagnostics collectGarbage ]. \
         c0 := (RuntimeDiagnostics collections) at: 1. \
         RuntimeDiagnostics collectGarbageCompacting. \
         1 to: 3 do: [ :k | RuntimeDiagnostics collectGarbage ]. \
         ((pages at: {pages}) at: 1000) size = {LEAF_SLOTS} ifFalse: [ Error signal: 'switch check' ]. \
         {{ c0 }} printString ]) value"
    )
}

/// ADR-034 E.2's `switch` row (B.2, B.4, C.5; slice WS-P10.1, fixed before any reading), under the
/// measuring build `gc-log` (`--manytalk-log`), `--switch-runs` runs each (3):
///
/// 1. `auto`'s switch and return: the `rule` row's sample ([`rule_doit`]: a live set grown to
///    about 512 MiB, held, dropped) under `--heap-limit` at `--switch-limits` (768M: half of it
///    below the live set, so that the heap switches, and above about 256 MiB, the smallest ceiling
///    whose give-back after a shrink can bring the return, WS-RC2's finding), at the reference
///    executor and at the default workers: every collection's record, the switch's pause and the
///    pages it gave back with their time, the return's pause (its first copy writes the live set
///    into the semispace given back at the switch: first touch) and the copies after it;
/// 2. the first copy after a requested compaction ([`requested_compaction_doit`]) over rung 10's
///    retained heaps of `--switch-mibs` (128, 512 and 1 024 MiB) at the default, the reference
///    executor with the count-up and at `--gc-threads 15` (made with the heap): the requested
///    compaction's pause and give-back, the next copy's pause (first touch) and the steady copies
///    around them.
///
/// Prints `rawswitch:` and `logswitch:` lines (every record) and `rawfirst:` and `logfirst:` lines.
fn switch_row(cli: &Cli, args: &Args) {
    let section = Section::start(
        "auto's switch and return, and the first copy after a requested compaction (ADR-034 E.2 `switch`, B.2, B.4, C.5)",
    );
    let log = PathBuf::from(
        args.option("manytalk-log")
            .expect("the `switch` row runs the measuring build `gc-log` (--manytalk-log)"),
    );
    let runs: usize = args
        .option("switch-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 1 } else { 3 });
    let limits: Vec<String> = args
        .option("switch-limits")
        .unwrap_or("768M")
        .split(',')
        .filter(|l| !l.trim().is_empty())
        .map(str::to_string)
        .collect();
    let scale = |x: u64| args.scaled(x);
    let iterations = |key: &str, default: u64| -> u64 {
        scale(
            args.option(key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(default),
        )
    };
    let workers = g1_workers(args);
    // The live set grows to iteration `--switch-grow` (2 000 000: about 512 MiB) and is dropped at
    // `--switch-drop` (4 000 000), the `rule` row's; a larger ceiling's switch needs a larger set.
    let grow = iterations("switch-grow", 2_000_000);
    let drop = iterations("switch-drop", 4_000_000);
    let executors: [(String, Vec<String>, String); 2] = [
        (
            "reference".to_string(),
            Vec::new(),
            rule_doit(
                iterations("rule-ref-iterations", 30_000_000),
                grow,
                536,
                drop,
            ),
        ),
        (
            format!("{workers} workers"),
            vec![
                "--parallel".to_string(),
                "--workers".to_string(),
                workers.to_string(),
            ],
            rule_doit(
                iterations("rule-par-iterations", 12_000_000),
                grow,
                536,
                drop,
            ),
        ),
    ];
    let scratch = std::env::temp_dir().join(format!("mt-switch-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let file = scratch.join("switch.gclog");
    let mut br = Bracketer::from_args(args);
    let mut brackets: LadderBrackets = Vec::new();
    println!(
        "\n(1) `auto`'s switch and return: the `rule` row's sample under `--heap-limit` {}, {runs} runs per executor.",
        limits.join(", ")
    );
    for limit in &limits {
        for (exe, flags, doit) in &executors {
            let mut row = Vec::new();
            for r in 0..runs {
                let mut f = flags.clone();
                f.extend(["--heap-limit".to_string(), limit.clone()]);
                let mut argv = vec![
                    "run".to_string(),
                    "--reference".to_string(),
                    "--image".to_string(),
                    cli.image.display().to_string(),
                ];
                argv.extend(f);
                argv.extend(["--eval".to_string(), doit.clone()]);
                let _ = std::fs::remove_file(&file);
                let env = [("MANYTALK_GC_LOG", file.to_str().expect("a path"))];
                let ((ms, text, ok, (footprint, rss)), bracket) =
                    br.run(|| g2_command_footprint(&log, &argv, &env));
                row.push(bracket);
                let values = integers(text.lines().next().unwrap_or(""));
                let log_text = std::fs::read_to_string(&file).unwrap_or_default();
                let lines = par_log_lines(&log_text);
                let count = |k: &str| lines.iter().filter(|l| l.contains(k)).count();
                println!(
                    "rawswitch: {limit} | {exe} | run {r} | ok {ok} wall_ms {ms:.0} collections {} compactions {} switches {} returns {} values {:?} footprint_b {footprint} rss_b {rss} | bracket {}",
                    lines.len(),
                    count("method=compact"),
                    count(" switched=1"),
                    count(" returned=1"),
                    values.get(..2).unwrap_or(&[]),
                    bracket.shown()
                );
                for line in lines {
                    println!("logswitch: {limit} | {exe} | run {r} | {line}");
                }
            }
            brackets.push((format!("switch | {limit} | {exe}"), row));
        }
    }
    let mibs: Vec<u64> = args
        .option("switch-mibs")
        .unwrap_or("128,512,1024")
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    println!(
        "\n(2) The first copy after a requested compaction over rung 10's retained heaps of {mibs:?} MiB, {runs} runs each, the reference executor with the count-up and at `--gc-threads 15`."
    );
    type Count<'a> = (String, Vec<String>, Vec<(&'a str, &'a str)>);
    let counts: [Count; 2] = [
        ("the count-up".to_string(), Vec::new(), Vec::new()),
        (
            "15 threads".to_string(),
            vec!["--gc-threads".to_string(), "15".to_string()],
            vec![("MANYTALK_GC_EAGER", "1")],
        ),
    ];
    for &mib in &mibs {
        let pages = scale(
            LADDER_RUNG10_HEAPS
                .iter()
                .find(|(m, _)| *m == mib)
                .map_or_else(
                    || (mib * (1 << 20) / OBJECT_BYTES).div_ceil(1_000),
                    |(_, p)| *p,
                ),
        )
        .max(1);
        let doit = requested_compaction_doit(pages);
        for (shown, flags, env) in &counts {
            let mut row = Vec::new();
            for r in 0..runs {
                let _ = std::fs::remove_file(&file);
                let (v, bracket) =
                    br.run(|| g1_doit_run(&log, &cli.image, flags, env, &doit, Some(&file)));
                row.push(bracket);
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                let c0 = v.first().copied().unwrap_or(f64::NAN);
                println!(
                    "rawfirst: {mib} MiB | {shown} | run {r} | compaction_n {c0} | bracket {}",
                    bracket.shown()
                );
                for line in par_log_lines(&text) {
                    println!("logfirst: {mib} MiB | {shown} | run {r} | {line}");
                }
            }
            brackets.push((format!("first copy | {mib} MiB | {shown}"), row));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    print_brackets(&brackets, &br);
    section.end();
}

// ------------------------------------------------------------------------------------------
// WS-RC2's m6 (D118; ADR-034 B.2's copying bound, E.3; slice WS-P10.2): many open attempts and
// the copying bound
// ------------------------------------------------------------------------------------------

/// The ceiling `limit` (`64M`, `1G`, `512K`, a number of bytes) in words, as `--heap-limit` reads
/// it; NaN for another form.
fn limit_words(limit: &str) -> f64 {
    let (digits, unit) = limit.split_at(
        limit
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(limit.len()),
    );
    let scale = match unit {
        "" => 1.0,
        "K" | "k" => 1024.0,
        "M" | "m" => 1024.0 * 1024.0,
        "G" | "g" => 1024.0 * 1024.0 * 1024.0,
        _ => f64::NAN,
    };
    digits.parse::<f64>().map_or(f64::NAN, |n| n * scale / 8.0)
}

/// WS-RC2's m6 (the re-check's finding; the administrator's decision D118 gives it to slice
/// WS-P10.2, fixed before any reading): the copying bound reserves half a copy chunk for each
/// attempt label open at a collection (B.2's test counting a chunk's tail for each, though a
/// label's tail is untouched address space), so many open attempts may lower it until the heap
/// switches where the copy would fit. Under the new `auto` (D116) the copying bound decides the
/// switch alone, the threshold's bound C′ from the start.
///
/// The sample is the `shapes` row's ([`shapes_list`]): `attempts open`, a thousand attempts open
/// at five requested collections, each holding a hundred 16-slot Arrays, and its control, the same
/// Arrays committed (no label open), each under `--heap-limit` at every ceiling of `--m6-limits`
/// (64M, 256M and 1G), the parallel executor at every count of `--m6-workers` (15 and 127) with as
/// many copy threads (`--gc-threads`, made with the heap: the copying bound reserves a lane chunk
/// for each), under every setting of `--m6-settings` (`auto`, the default; `never` and `always`
/// read as `--gc-compact`), `--m6-runs` runs (3) each of the measuring build `gc-log`
/// (`--manytalk-log`), under `--footprint on`'s wrapper where given. A run may end out of memory,
/// which its line records. Prints `rawm6:` lines (one a run: its status, the collections,
/// compactions, switches and returns, the longest and summed pauses, the largest carved and live
/// words against half the ceiling, the peak memory) and `logm6:` lines (every record), and a
/// table of medians: whether the heap switches, how many collections compact where the control at
/// the same ceiling copies, the pauses, the outcome and the memory against the ceiling.
fn m6_row(cli: &Cli, args: &Args) {
    let section = Section::start(
        "many open attempts and the copying bound (WS-RC2's m6, D118; ADR-034 B.2, E.3): a thousand attempts open at a collection against the same objects committed, under --heap-limit, at the parallel executor's workers",
    );
    let list = |key: &str, default: &str| -> Vec<String> {
        args.option(key)
            .unwrap_or(default)
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let limits = list("m6-limits", "64M,256M,1G");
    let cap = g1_cap();
    let workers: Vec<u32> = list("m6-workers", "15,127")
        .iter()
        .map(|w| g1_count(w, cap))
        .collect();
    let settings = list("m6-settings", "auto");
    for s in &settings {
        assert!(
            ["auto", "never", "always"].contains(&s.as_str()),
            "--m6-settings takes auto, never and always, not {s:?}"
        );
    }
    let runs: usize = args
        .option("m6-runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(if args.quick { 1 } else { 3 });
    let log = PathBuf::from(
        args.option("manytalk-log")
            .expect("the `m6` row runs the measuring build `gc-log` (--manytalk-log)"),
    );
    let times = 5;
    let shapes: Vec<Shape> = shapes_list(|x| args.scaled(x))
        .into_iter()
        .filter(|s| s.name.starts_with("attempts"))
        .collect();
    println!(
        "\nThe sample: the `shapes` row's {} (built, one settling collection, {times} requested collections), under `--heap-limit` {}, `--parallel --workers W --gc-threads W` at W = {:?} (the copy threads made with the heap), `--gc-compact` {}, {runs} `gc-log` run(s) a cell{}.",
        shapes
            .iter()
            .map(|s| format!("`{}`", s.name))
            .collect::<Vec<_>>()
            .join(" and "),
        limits.join(", "),
        workers,
        settings.join(", "),
        if footprint_on() {
            ", the peak memory from `--footprint on`'s wrapper"
        } else {
            ""
        }
    );
    let scratch = std::env::temp_dir().join(format!("mt-m6-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("the scratch directory");
    let file = scratch.join("m6.gclog");
    let mut br = Bracketer::from_args(args);
    let mut brackets: LadderBrackets = Vec::new();
    // (ceiling, workers, setting, shape) -> per run (status, collections, compactions, switches,
    // returns, longest pause ms, summed pauses ms, largest carved words over half the ceiling,
    // footprint MiB, resident MiB).
    type Key = (String, u32, String, String);
    let mut table: Vec<(Key, Vec<[f64; 10]>)> = Vec::new();
    for limit in &limits {
        let half = limit_words(limit) / 2.0;
        for &w in &workers {
            for setting in &settings {
                for s in &shapes {
                    let doit = shape_doit(s, times);
                    let mut flags = vec![
                        "--parallel".to_string(),
                        "--workers".to_string(),
                        w.to_string(),
                        "--gc-threads".to_string(),
                        w.to_string(),
                        "--heap-limit".to_string(),
                        limit.clone(),
                    ];
                    if setting != "auto" {
                        flags.extend(["--gc-compact".to_string(), setting.clone()]);
                    }
                    let env = [("MANYTALK_GC_EAGER", "1")];
                    let mut row = Vec::new();
                    let mut cells = Vec::new();
                    for r in 0..runs {
                        let ((values, exit, text), bracket) = br.run(|| {
                            let _ = std::fs::remove_file(&file);
                            let (v, e) =
                                g1_doit_status(&log, &cli.image, &flags, &env, &doit, Some(&file));
                            (v, e, std::fs::read_to_string(&file).unwrap_or_default())
                        });
                        row.push(bracket);
                        let lines = par_log_lines(&text);
                        let records: Vec<Vec<(&str, &str)>> =
                            lines.iter().copied().map(log_fields).collect();
                        let has = |rec: &[(&str, &str)], k: &str, v: &str| {
                            rec.iter().any(|(a, b)| *a == k && *b == v)
                        };
                        let count = |k: &str, v: &str| {
                            records.iter().filter(|rec| has(rec, k, v)).count() as f64
                        };
                        let pauses: Vec<f64> = records
                            .iter()
                            .map(|rec| log_number(rec, "pause_ns") / 1e6)
                            .collect();
                        let longest = pauses.iter().copied().fold(0.0, f64::max);
                        let summed: f64 = pauses.iter().sum();
                        let carved = records
                            .iter()
                            .map(|rec| log_number(rec, "used_words"))
                            .fold(0.0, f64::max);
                        let live = records
                            .iter()
                            .map(|rec| log_number(rec, "copied_words"))
                            .fold(0.0, f64::max);
                        // The compactions whose carved words lie within half the ceiling: there
                        // the copy's own words would fit but for the tails the bound reserves.
                        let within_half = records
                            .iter()
                            .filter(|rec| {
                                has(rec, "method", "compact")
                                    && log_number(rec, "used_words") <= half
                            })
                            .count();
                        let cell = [
                            f64::from(exit.status),
                            records.len() as f64,
                            count("method", "compact"),
                            count("switched", "1"),
                            count("returned", "1"),
                            longest,
                            summed,
                            carved / half,
                            exit.footprint / f64::from(1u32 << 20),
                            exit.rss / f64::from(1u32 << 20),
                        ];
                        println!(
                            "rawm6: {limit} | {w} workers | {setting} | {} | run {r} | {} collections {} compactions {} compactions_within_half {within_half} switches {} returns {} longest_pause_ms {longest:.3} pauses_ms {summed:.3} carved_max_words {carved} live_max_words {live} half_ceiling_words {half} values {:?} | bracket {}",
                            s.name,
                            exit.shown(),
                            cell[1],
                            cell[2],
                            cell[3],
                            cell[4],
                            values.get(..1).unwrap_or(&[]),
                            bracket.shown()
                        );
                        for line in &lines {
                            println!(
                                "logm6: {limit} | {w} workers | {setting} | {} | run {r} | {line}",
                                s.name
                            );
                        }
                        cells.push(cell);
                    }
                    brackets.push((
                        format!("{limit} | {w} workers | {setting} | {}", s.name),
                        row,
                    ));
                    table.push((
                        (limit.clone(), w, setting.clone(), s.name.to_string()),
                        cells,
                    ));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    println!(
        "\n**Open attempts and the copying bound** (medians over the runs; `ok` the runs that exited 0; the largest carved words a share of half the ceiling; memory the wrapper's peak, MiB):\n"
    );
    println!(
        "| ceiling | workers | setting | shape | ok | collections | compactions | switches | returns | longest pause, ms | pauses, ms | carved ÷ C/2 | footprint | resident |"
    );
    println!("|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for ((limit, w, setting, shape), cells) in &table {
        let med = |i: usize| -> f64 {
            let mut v: Vec<f64> = cells.iter().map(|c| c[i]).collect();
            if v.is_empty() {
                f64::NAN
            } else {
                median(&mut v)
            }
        };
        let ok = cells.iter().filter(|c| c[0] == 0.0).count();
        println!(
            "| {limit} | {w} | {setting} | {shape} | {ok}/{} | {:.0} | {:.0} | {:.0} | {:.0} | {} | {} | {} | {} | {} |",
            cells.len(),
            med(1),
            med(2),
            med(3),
            med(4),
            f2(med(5)),
            f2(med(6)),
            f3(med(7)),
            f2(med(8)),
            f2(med(9))
        );
    }
    print_brackets(&brackets, &br);
    section.end();
}
