//! ADR-019 D.8's measurement of the commit clock (slice WS-T2.3; ADR-006 open question 4; §16.3,
//! §34.4 "conflict detection", "conflict recovery"), over the real `mt_authority::tm`: writing
//! commits with the tick (`tm::Tick`, D.8's default: `wv := GVC.fetch_add(1) + 1`) and without it
//! (`tm::NoTick`: release `Unlocked(max(GVC, v) + 1)` as an ordinary write does, relying on D.3's
//! lazy clock), side by side in one binary through `Tx::commit_with`.
//!
//! **The workload is the spike's table (3) and WS-T2.0's (6d)** (`spikes/versioned-cell`): a
//! transaction reads 8 random locations, writes each of the first 4 back incremented
//! (read-modify-write) and commits; an attempt that meets a conflict is retried at once with fresh
//! locations (the spike's convention, no backoff), keeping its age (A.1). Every worker commits the
//! same number of transactions; the phase is the workers' span (`support::par`). Workloads:
//!
//! - `disjoint`: every worker its own 1 024 locations — no data conflict at all, so what limits
//!   the aggregate rate is the protocol and the clock;
//! - `1M`: 1 000 000 locations shared by all workers, memory-resident, nearly conflict-free (the
//!   spike's and WS-T2.0's row, for continuity);
//! - `1024` and `64`: D.8's contended mixes over 1 024 and 64 shared locations.
//!
//! Each at 1, 4, 8 and 15 workers (the machine has 16 cores; the 16th is the main thread's), each
//! with and without the tick, the variants' timed runs interleaved. Reported: commits per second
//! (the median run), aborts per commit with their reasons, read-version extensions per commit
//! (counted where a read raised the attempt's `rv`), and the wasted work per commit — the reads
//! and writes of attempts that then aborted (D.9's "wasted work per committed attempt").
//!
//! **Locations** (`--kinds`, default `cell,stripe`): `cell`, the cells of `SharedStorage` objects
//! under their inline orecs; `stripe`, the slots of region-0 objects under the session's stripes
//! (D.1; D.9's "the stripes and the commit clock").
//!
//! **Ages** (`--ids`, default `blocks,per-attempt`): `blocks`, every worker draws its ages in
//! blocks of 4 096 from a shared counter — the TM alone, as WS-T2.0 measured it (its ages came from
//! the clock, "without the VM's session counter, whose RMW per transaction would distort the commit
//! rates"); `per-attempt`, one `fetch_add` of a shared counter per attempt, as `atomicRun` draws an
//! attempt id from `World::next_attempt_id` — the runtime's own shared read-modify-write beside the
//! clock's. D.8's rule is evaluated on `blocks`, the TM's measurement, for cells; `per-attempt` is
//! reported beside it.
//!
//! Between runs the clock is reset to 0 and every location to `0` at `Unlocked(0)` (a fresh stripe
//! table), so each run starts from the same state; no attempt spans a reset.
//!
//! Run: `cargo bench -p mt-conformance --bench commit_clock` (about two minutes; `-- --quick` is the
//! smoke run, `--runs N`, `--only disjoint,1024`, `--kinds cell`, `--ids blocks`).

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_authority::shared::{self, GVC};
use mt_authority::tm::{
    CommitClock, Conflict, Location, NoTick, ReadSet, RedoBuffer, Tick, Tx, read_version,
};
use mt_authority::{ModeFault, SharedTables};
use mt_core::layout::{IMAGE_SHARED_TAG, shared_storage_object as so};
use mt_core::{AttemptId, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};
use support::{Args, Rng, Section, f2, f3, median, par};

/// Reads per transaction.
const READS: usize = 8;
/// Writes per transaction: the first [`WRITES`] locations read, each incremented.
const WRITES: usize = 4;
/// The worker counts.
const WORKERS: [usize; 4] = [1, 4, 8, 15];
/// The block of ages a worker draws at once under [`Ids::Blocks`].
const AGE_BLOCK: u64 = 4096;

fn int(v: i64) -> Oop {
    Oop::small_integer(v).expect("a SmallInteger")
}

/// Where a workload's locations live (ADR-019 D.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Cells of `SharedStorage` objects, under their inline orecs.
    Cell,
    /// Slots of region-0 objects, under the session's stripes.
    Stripe,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Cell => "cells (inline orecs)",
            Kind::Stripe => "region-0 slots (stripes, 2^18)",
        }
    }
}

/// How workers draw ages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ids {
    /// Blocks of [`AGE_BLOCK`] from a shared counter: the TM alone.
    Blocks,
    /// One shared `fetch_add` per attempt, as `atomicRun` draws attempt ids.
    PerAttempt,
}

impl Ids {
    fn name(self) -> &'static str {
        match self {
            Ids::Blocks => "ages in blocks (the TM alone)",
            Ids::PerAttempt => "one shared id per attempt (as atomicRun draws them)",
        }
    }
}

/// A workload: its locations and its transactions per worker.
#[derive(Clone, Copy, Debug)]
struct Workload {
    name: &'static str,
    /// Locations shared by every worker, or `None`: each worker its own [`PRIVATE`] locations.
    shared: Option<usize>,
    /// Transactions each worker commits.
    txns: u64,
}

/// A worker's own locations in the disjoint workload.
const PRIVATE: usize = 1024;

const WORKLOADS: [Workload; 4] = [
    Workload {
        name: "disjoint",
        shared: None,
        txns: 1 << 17,
    },
    Workload {
        name: "1M",
        shared: Some(1_000_000),
        txns: 1 << 17,
    },
    Workload {
        name: "1024",
        shared: Some(1024),
        txns: 1 << 17,
    },
    Workload {
        name: "64",
        shared: Some(64),
        txns: 1 << 15,
    },
];

/// One object holding `n` locations of a kind.
#[derive(Clone, Copy, Debug)]
struct Target {
    kind: Kind,
    object: Oop,
    n: usize,
}

impl Target {
    #[inline(always)]
    fn at(self, i: usize) -> Location {
        match self.kind {
            Kind::Cell => Location::Cell {
                storage: self.object,
                index: i,
            },
            Kind::Stripe => Location::Slot {
                object: self.object,
                slot: i,
            },
        }
    }
}

/// What a worker counted.
#[derive(Clone, Copy, Debug, Default)]
struct Stats {
    commits: u64,
    read_invalidated: u64,
    validation_failed: u64,
    older_holder: u64,
    other_conflicts: u64,
    extensions: u64,
    wasted_reads: u64,
    wasted_writes: u64,
}

impl Stats {
    fn add(&mut self, o: &Stats) {
        self.commits += o.commits;
        self.read_invalidated += o.read_invalidated;
        self.validation_failed += o.validation_failed;
        self.older_holder += o.older_holder;
        self.other_conflicts += o.other_conflicts;
        self.extensions += o.extensions;
        self.wasted_reads += o.wasted_reads;
        self.wasted_writes += o.wasted_writes;
    }

    fn aborts(&self) -> u64 {
        self.read_invalidated + self.validation_failed + self.older_holder + self.other_conflicts
    }

    fn per_commit(&self, n: u64) -> f64 {
        n as f64 / self.commits.max(1) as f64
    }
}

/// The shared counter ages and attempt ids come from.
struct Counter(AtomicU64);

/// A worker: its heap handle, its stream, its ages and the record fields `Tx` borrows.
struct Worker<'c> {
    heap: Heap,
    rng: Rng,
    ids: Ids,
    counter: &'c Counter,
    next_age: u64,
    end_age: u64,
    age: AttemptId,
    rv: u64,
    reads: ReadSet,
    redo: RedoBuffer,
    target: Target,
    stats: Stats,
}

impl Worker<'_> {
    /// The age of a new transaction (A.1).
    #[inline(always)]
    fn new_age(&mut self) -> AttemptId {
        match self.ids {
            Ids::PerAttempt => AttemptId(self.counter.0.fetch_add(1, Ordering::Relaxed)),
            Ids::Blocks => {
                if self.next_age == self.end_age {
                    self.next_age = self.counter.0.fetch_add(AGE_BLOCK, Ordering::Relaxed);
                    self.end_age = self.next_age + AGE_BLOCK;
                }
                self.next_age += 1;
                AttemptId(self.next_age - 1)
            }
        }
    }

    /// A retry's fresh attempt id (A.1): drawn, and unused by the TM, under
    /// [`Ids::PerAttempt`]; nothing under [`Ids::Blocks`].
    #[inline(always)]
    fn retry_id(&mut self) {
        if self.ids == Ids::PerAttempt {
            std::hint::black_box(self.counter.0.fetch_add(1, Ordering::Relaxed));
        }
    }
}

/// One attempt: 8 reads, 4 read-modify-writes, the commit under `C`. On a fault answers it with
/// the reads and writes the attempt had completed.
#[inline(always)]
fn attempt<C: CommitClock>(
    w: &mut Worker<'_>,
    tables: &SharedTables,
) -> Result<(), (ModeFault, u64, u64)> {
    let Worker {
        heap,
        rng,
        age,
        rv,
        reads,
        redo,
        target,
        stats,
        ..
    } = w;
    let mut tx = Tx::new(*age, rv, reads, redo);
    tx.begin();
    let mut at = [target.at(0); READS];
    let mut values = [0i64; READS];
    for k in 0..READS {
        let location = target.at(rng.below(target.n));
        let before = *tx.rv;
        let value = tx
            .read(tables, heap, location)
            .map_err(|f| (f, k as u64, 0))?;
        if *tx.rv != before {
            stats.extensions += 1;
        }
        at[k] = location;
        values[k] = value.small_integer_value().unwrap_or(0);
    }
    for k in 0..WRITES {
        tx.write(heap, at[k], int(values[k] + 1))
            .map_err(|f| (f, READS as u64, k as u64))?;
    }
    tx.commit_with::<C>(tables, heap)
        .map_err(|f| (f, READS as u64, WRITES as u64))?;
    Ok(())
}

/// A worker's run: `txns` committed transactions, each retried until it commits.
fn run<C: CommitClock>(w: &mut Worker<'_>, tables: &SharedTables, txns: u64) {
    for _ in 0..txns {
        w.age = w.new_age();
        loop {
            match attempt::<C>(w, tables) {
                Ok(()) => {
                    w.stats.commits += 1;
                    break;
                }
                Err((ModeFault::Conflict(conflict), reads, writes)) => {
                    match conflict {
                        Conflict::ReadInvalidated => w.stats.read_invalidated += 1,
                        Conflict::ValidationFailed => w.stats.validation_failed += 1,
                        Conflict::OlderHolder => w.stats.older_holder += 1,
                        _ => w.stats.other_conflicts += 1,
                    }
                    w.stats.wasted_reads += reads;
                    w.stats.wasted_writes += writes;
                    w.retry_id();
                }
                Err((fault, ..)) => panic!("a transaction's attempt: {fault:?}"),
            }
        }
    }
}

/// The heap and the objects of every workload and kind, allocated once.
struct Fixture {
    heap: Heap,
    roots: RootSet,
    /// Per kind: the shared objects by size, and each worker's private object.
    objects: Vec<(Kind, Option<usize>, usize, usize)>,
}

impl Fixture {
    fn new(kinds: &[Kind]) -> Fixture {
        let mut heap = Heap::new(HeapConfig {
            initial_words: 1 << 24,
            max_words: 1 << 26,
            workers: 16,
            ..HeapConfig::default()
        });
        let mut roots = RootSet::new();
        let mut objects = Vec::new();
        for &kind in kinds {
            for size in [1_000_000usize, 1024, 64] {
                let k = alloc(&mut heap, &mut roots, kind, size);
                objects.push((kind, Some(size), 0, k));
            }
            for worker in 0..15 {
                let k = alloc(&mut heap, &mut roots, kind, PRIVATE);
                objects.push((kind, None, worker, k));
            }
        }
        Fixture {
            heap,
            roots,
            objects,
        }
    }

    /// The object of `kind` for `workload`'s worker `worker`.
    fn target(&self, kind: Kind, workload: Workload, worker: usize) -> Target {
        let (n, wanted) = match workload.shared {
            Some(n) => (n, (kind, Some(n), 0)),
            None => (PRIVATE, (kind, None, worker)),
        };
        let &(_, _, _, k) = self
            .objects
            .iter()
            .find(|&&(kd, s, w, _)| (kd, s, w) == wanted)
            .expect("allocated");
        Target {
            kind,
            object: self.roots.oops[k],
            n,
        }
    }

    /// Every location back at `0` and `Unlocked(0)`, and the clock at 0 (between runs: nothing
    /// runs, so no attempt spans the reset).
    fn reset(&mut self, tables: &SharedTables) {
        GVC.store(0, Ordering::SeqCst);
        for &(kind, shared, _, k) in &self.objects {
            let object = self.roots.oops[k];
            let n = shared.unwrap_or(PRIVATE);
            match kind {
                Kind::Cell => shared::initialise(&self.heap, object, n, int(0), Oop::NULL),
                Kind::Stripe => (0..n).for_each(|i| self.heap.set_slot(object, i, int(0))),
            }
        }
        // A fresh table per run is the caller's (`SharedTables::new`); reached before the phase.
        let _ = tables.stripes();
    }
}

/// Allocates and roots one object of `n` locations of `kind`; answers its root index.
fn alloc(heap: &mut Heap, roots: &mut RootSet, kind: Kind, n: usize) -> usize {
    let request = match kind {
        Kind::Cell => AllocRequest::new(
            ClassIndex::new(1).expect("a class index"),
            Format::Pointers,
            so::slot_count(n),
        )
        .with_tag(Tag::RUNTIME),
        Kind::Stripe => AllocRequest::pointers(ClassIndex::new(1).expect("a class index"), n)
            .with_tag(Tag(IMAGE_SHARED_TAG)),
    };
    let object = heap
        .alloc(WorkerId(0), roots, request)
        .expect("the bench's objects fit");
    match kind {
        Kind::Cell => shared::initialise(heap, object, n, int(0), Oop::NULL),
        Kind::Stripe => (0..n).for_each(|i| heap.set_slot(object, i, int(0))),
    }
    roots.push(object);
    roots.oops.len() - 1
}

/// One timed run of `workload` at `workers` under `C`: the span in seconds and the stats.
fn timed_run<C: CommitClock>(
    fixture: &mut Fixture,
    kind: Kind,
    ids: Ids,
    workload: Workload,
    workers: usize,
    txns: u64,
) -> (f64, Stats) {
    let tables = Arc::new(SharedTables::new());
    fixture.reset(&tables);
    let counter = Counter(AtomicU64::new(AttemptId::FIRST.0));
    let shared_heap = Arc::clone(fixture.heap.shared());
    let mut states: Vec<Worker<'_>> = (0..workers)
        .map(|i| Worker {
            heap: Arc::clone(&shared_heap).attach(WorkerId(i as u32 + 1)),
            rng: Rng::of(i),
            ids,
            counter: &counter,
            next_age: 0,
            end_age: 0,
            age: AttemptId::FIRST,
            rv: read_version(),
            reads: ReadSet::new(),
            redo: RedoBuffer::new(),
            target: fixture.target(kind, workload, i),
            stats: Stats::default(),
        })
        .collect();
    let Fixture { heap, roots, .. } = fixture;
    let span = heap.idle(&mut [roots], || {
        par(&mut states, |_, w| run::<C>(w, &tables, txns))
    });
    let mut total = Stats::default();
    for w in &states {
        total.add(&w.stats);
    }
    (span.as_secs_f64(), total)
}

/// The medians and totals of one cell of the table: both variants.
struct Cell2 {
    rate: [f64; 2],
    stats: [Stats; 2],
}

fn measure(
    fixture: &mut Fixture,
    args: &Args,
    kind: Kind,
    ids: Ids,
    workload: Workload,
    workers: usize,
) -> Cell2 {
    let txns = args.scaled(workload.txns);
    // The warm-up, both variants.
    let _ = timed_run::<Tick>(fixture, kind, ids, workload, workers, txns);
    let _ = timed_run::<NoTick>(fixture, kind, ids, workload, workers, txns);
    let mut rates = [Vec::new(), Vec::new()];
    let mut stats = [Stats::default(), Stats::default()];
    for _ in 0..args.runs {
        let (span, s) = timed_run::<Tick>(fixture, kind, ids, workload, workers, txns);
        rates[0].push(s.commits as f64 / span / 1e6);
        stats[0].add(&s);
        let (span, s) = timed_run::<NoTick>(fixture, kind, ids, workload, workers, txns);
        rates[1].push(s.commits as f64 / span / 1e6);
        stats[1].add(&s);
    }
    Cell2 {
        rate: [median(&mut rates[0]), median(&mut rates[1])],
        stats,
    }
}

/// The figures the decision uses.
#[derive(Default)]
struct Rule {
    disjoint_15: Option<(f64, f64)>,
    mix_1024: Vec<(usize, f64, f64)>,
    best: [f64; 2],
}

fn section(fixture: &mut Fixture, args: &Args, kind: Kind, ids: Ids, rule: &mut Rule) {
    let s = Section::start(&format!("{} — {}", kind.name(), ids.name()));
    println!(
        "| workload | workers | tick Mcommits/s | no-tick Mcommits/s | no-tick / tick | aborts per commit (tick / no-tick) | extensions per commit (tick / no-tick) | aborts + extensions per commit (tick / no-tick, change) |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|");
    let mut details = Vec::new();
    for workload in WORKLOADS {
        if !args.wants(workload.name) {
            continue;
        }
        for workers in WORKERS {
            let cell = measure(fixture, args, kind, ids, workload, workers);
            let [t, n] = &cell.stats;
            let (ta, na) = (t.per_commit(t.aborts()), n.per_commit(n.aborts()));
            let (te, ne) = (t.per_commit(t.extensions), n.per_commit(n.extensions));
            let (tsum, nsum) = (ta + te, na + ne);
            let change = if tsum > 0.0 {
                format!("{:+.0} %", (nsum / tsum - 1.0) * 100.0)
            } else if nsum > 0.0 {
                "from 0".into()
            } else {
                "0".into()
            };
            println!(
                "| {} | {workers} | {} | {} | {} | {} / {} | {} / {} | {} / {} ({change}) |",
                workload.name,
                f2(cell.rate[0]),
                f2(cell.rate[1]),
                f2(cell.rate[1] / cell.rate[0]),
                f3(ta),
                f3(na),
                f3(te),
                f3(ne),
                f3(tsum),
                f3(nsum),
            );
            details.push((workload.name, workers, *t, *n));
            if kind == Kind::Cell && ids == Ids::Blocks {
                if workload.name == "disjoint" && workers == 15 {
                    rule.disjoint_15 = Some((cell.rate[0], cell.rate[1]));
                }
                if workload.name == "1024" {
                    rule.mix_1024.push((workers, tsum, nsum));
                }
                rule.best[0] = rule.best[0].max(cell.rate[0]);
                rule.best[1] = rule.best[1].max(cell.rate[1]);
            }
        }
    }
    println!(
        "\nAborts by reason and the wasted work per commit (D.9, conflict recovery): the reads and writes of attempts that then aborted.\n"
    );
    println!(
        "| workload | workers | clock | read invalidated | validation failed | older holder | wasted reads | wasted writes |"
    );
    println!("|---|---:|---|---:|---:|---:|---:|---:|");
    for (name, workers, t, n) in details {
        for (clock, s) in [(Tick::NAME, t), (NoTick::NAME, n)] {
            if s.aborts() == 0 {
                continue;
            }
            println!(
                "| {name} | {workers} | {clock} | {} | {} | {} | {} | {} |",
                f3(s.per_commit(s.read_invalidated)),
                f3(s.per_commit(s.validation_failed)),
                f3(s.per_commit(s.older_holder + s.other_conflicts)),
                f3(s.per_commit(s.wasted_reads)),
                f3(s.per_commit(s.wasted_writes)),
            );
        }
    }
    s.end();
}

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-019 D.8: the commit clock, with and without the tick (mt-conformance bench `commit_clock`)",
        &args,
    );
    let kinds: Vec<Kind> = args
        .option("kinds")
        .unwrap_or("cell,stripe")
        .split(',')
        .filter_map(|k| match k {
            "cell" => Some(Kind::Cell),
            "stripe" => Some(Kind::Stripe),
            _ => None,
        })
        .collect();
    let ids: Vec<Ids> = args
        .option("ids")
        .unwrap_or("blocks,per-attempt")
        .split(',')
        .filter_map(|k| match k {
            "blocks" => Some(Ids::Blocks),
            "per-attempt" => Some(Ids::PerAttempt),
            _ => None,
        })
        .collect();
    let mut fixture = Fixture::new(&kinds);
    let mut rule = Rule::default();
    for &kind in &kinds {
        for &id in &ids {
            // The per-attempt ids matter where the clock does: the cells' rows.
            if id == Ids::PerAttempt && kind != Kind::Cell {
                continue;
            }
            section(&mut fixture, &args, kind, id, &mut rule);
        }
    }
    println!("\n## D.8's rule (cells, ages in blocks)\n");
    if let Some((tick, no_tick)) = rule.disjoint_15 {
        println!(
            "- disjoint aggregate commit rate at 15 workers: tick {} M/s, no-tick {} M/s, ratio {} (adopting no-tick needs at least 2.00)",
            f2(tick),
            f2(no_tick),
            f2(no_tick / tick)
        );
    }
    for (workers, tick, no_tick) in &rule.mix_1024 {
        println!(
            "- 1 024-location mix at {workers} workers: aborts + extensions per commit tick {}, no-tick {}, change {} (adopting no-tick needs at most +20 %)",
            f3(*tick),
            f3(*no_tick),
            if *tick > 0.0 {
                format!("{:+.1} %", (no_tick / tick - 1.0) * 100.0)
            } else {
                "-".into()
            }
        );
    }
    println!(
        "- best aggregate rate over every workload: tick {} M/s, no-tick {} M/s (per-cluster or per-region clocks are considered only if neither reaches 10 M commits per second)",
        f2(rule.best[0]),
        f2(rule.best[1])
    );
}
