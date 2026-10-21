//! ADR-019 D.9's measurements of the shared-memory protocol on the real runtime (slice WS-T2.3;
//! §34.4 "conflict detection", D.1's stripes, WS-T2.0's false-sharing probe): what `mt_authority`'s
//! `shared` and `tm` cost per access, over objects of the real heap and the session's stripe table.
//!
//! Sections (`--only` picks them by name):
//!
//! - `ordinary`: D.2's ordinary reads and writes, single-threaded, over 1 024 L1-resident locations
//!   of each kind — a `SharedStorage` cell (inline orec), a `var` binding (its inline `OREC`), a
//!   region-0 slot (its stripe) — against the heap's relaxed and sequentially consistent accessors
//!   (owned storage's access; round 1's single SeqCst load of region 0) and the loop alone.
//! - `transactional`: D.3–D.5 per access, single-threaded: an attempt's overhead (begin and a
//!   read-only commit), a read with its read-set entry against the ordinary read, a re-read the
//!   dedup filter answers, a redo write and a rewrite, a commit by written location and by read
//!   location validated, and a read-version extension by read-set size.
//! - `readers`: reads at 1, 4 and 16 threads in the spike's global-binding pattern (1 000
//!   locations, one write per 10 000 reads) and 16 readers of one location — D.1's budget measures
//!   (1 ns single-threaded, 2 ns per thread with 16 readers) on the real layout.
//! - `false-sharing`: WS-T2.0's probe on the real layout: T writers, each writing a location of its
//!   own — neighbouring `var` bindings as the image builder allocates them, the same bindings each
//!   on lines of its own, one class's neighbouring class-side `var` slots, and one slot of separate
//!   objects —, in ns per write per thread.
//! - `fixtures`: the probe over the kernel image's own fixtures (booted in-process): the three
//!   `var` class variables of `TransactionRegionZeroBindings` and the three class-side `var` slots
//!   of `TransactionRegionZeroClassSide`, one writer each.
//!
//! What inlining the heap's accessors across crates would gain is measured, not adopted, by the
//! same binary built with a thin-LTO profile: `CARGO_PROFILE_BENCH_LTO=thin cargo bench -p
//! mt-conformance --bench tm_costs` (`benches/RESULTS.md`).
//!
//! Run: `cargo bench -p mt-conformance --bench tm_costs` (about a minute; `-- --quick` is the
//! smoke run, `--runs N`, `--only ordinary,readers`).

mod support;
#[path = "../tests/tm_support/mod.rs"]
mod tm_support;

use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use mt_authority::SharedTables;
use mt_authority::shared::{self, GVC, Orec, plain_read, plain_write};
use mt_authority::tm::{Location, NoTick, ReadSet, RedoBuffer, Tx, read_version};
use mt_core::layout::{
    IMAGE_SHARED_TAG, class_object, global_binding, shared_storage_object as so,
};
use mt_core::{AttemptId, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{AllocRequest, Heap, HeapConfig, RootSet};
use support::{Args, Rng, Section, f1, f2, median, ns_per_op, par};

/// Locations per kind in the single-threaded sections.
const N: usize = 1024;

fn int(v: i64) -> Oop {
    Oop::small_integer(v).expect("a SmallInteger")
}

fn class1() -> ClassIndex {
    ClassIndex::new(1).expect("a class index")
}

/// The kinds of shared location (ADR-019 D.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Cell,
    Binding,
    Stripe,
}

const KINDS: [Kind; 3] = [Kind::Cell, Kind::Binding, Kind::Stripe];

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Cell => "`SharedStorage` cell (inline orec)",
            Kind::Binding => "`var` binding (inline `OREC`)",
            Kind::Stripe => "region-0 slot (stripe, 2^18)",
        }
    }

    fn short(self) -> &'static str {
        match self {
            Kind::Cell => "cell",
            Kind::Binding => "binding",
            Kind::Stripe => "stripe",
        }
    }
}

/// A heap with objects of every kind, rooted.
struct World {
    heap: Heap,
    roots: RootSet,
    tables: Arc<SharedTables>,
}

impl World {
    fn new() -> World {
        let heap = Heap::new(HeapConfig {
            initial_words: 1 << 22,
            max_words: 1 << 25,
            workers: 17,
            ..HeapConfig::default()
        });
        let tables = Arc::new(SharedTables::new());
        let _ = tables.stripes();
        World {
            heap,
            roots: RootSet::new(),
            tables,
        }
    }

    fn alloc(&mut self, request: AllocRequest) -> usize {
        let object = self
            .heap
            .alloc(WorkerId(0), &mut self.roots, request)
            .expect("the bench's objects fit");
        self.roots.push(object);
        self.roots.oops.len() - 1
    }

    /// A storage of `n` cells holding 0.
    fn storage(&mut self, n: usize) -> usize {
        let k = self.alloc(
            AllocRequest::new(class1(), Format::Pointers, so::slot_count(n)).with_tag(Tag::RUNTIME),
        );
        shared::initialise(&self.heap, self.roots.oops[k], n, int(0), Oop::NULL);
        k
    }

    /// A `var` binding of layout version 7 holding 0, in region 0 (as the image builder makes one).
    fn binding(&mut self) -> usize {
        let k = self.alloc(
            AllocRequest::pointers(class1(), global_binding::SLOT_COUNT)
                .with_tag(Tag(IMAGE_SHARED_TAG)),
        );
        let b = self.roots.oops[k];
        self.heap.set_slot(b, global_binding::KEY, int(0));
        self.heap.set_slot(b, global_binding::VALUE, int(0));
        self.heap
            .set_slot(b, global_binding::OREC, Orec::Unlocked(0).to_oop());
        k
    }

    /// A region-0 object of `n` slots holding 0.
    fn object(&mut self, n: usize) -> usize {
        let k = self.alloc(AllocRequest::pointers(class1(), n).with_tag(Tag(IMAGE_SHARED_TAG)));
        let o = self.roots.oops[k];
        (0..n).for_each(|i| self.heap.set_slot(o, i, int(0)));
        k
    }

    /// `n` locations of `kind`: cells of one storage, consecutive bindings, or the slots of
    /// region-0 objects of 8 slots each (class-side state, the spike's layout).
    fn locations(&mut self, kind: Kind, n: usize) -> Vec<(usize, usize)> {
        match kind {
            Kind::Cell => {
                let k = self.storage(n);
                (0..n).map(|i| (k, i)).collect()
            }
            Kind::Binding => (0..n).map(|_| (self.binding(), 0)).collect(),
            Kind::Stripe => {
                let mut out = Vec::new();
                while out.len() < n {
                    let k = self.object(8);
                    out.extend((0..8).map(|i| (k, i)));
                }
                out.truncate(n);
                out
            }
        }
    }

    /// The locations as the TM names them, read through the roots (a collection moves objects).
    fn at(&self, kind: Kind, places: &[(usize, usize)]) -> Vec<Location> {
        places
            .iter()
            .map(|&(k, i)| {
                let object = self.roots.oops[k];
                match kind {
                    Kind::Cell => Location::Cell {
                        storage: object,
                        index: i,
                    },
                    Kind::Binding => Location::Binding { binding: object },
                    Kind::Stripe => Location::Slot { object, slot: i },
                }
            })
            .collect()
    }

    /// The (object, slot) a heap accessor reads for a location: the value's slot.
    fn raw_slot(location: Location) -> (Oop, usize) {
        match location {
            Location::Cell { storage, index } => (storage, so::value_slot(index)),
            Location::Binding { binding } => (binding, global_binding::VALUE),
            Location::Slot { object, slot } => (object, slot),
        }
    }
}

/// An attempt record's fields, as `Tx` borrows them.
struct Rec {
    age: AttemptId,
    rv: u64,
    reads: ReadSet,
    redo: RedoBuffer,
}

impl Rec {
    fn new() -> Rec {
        Rec {
            age: AttemptId::FIRST,
            rv: read_version(),
            reads: ReadSet::new(),
            redo: RedoBuffer::new(),
        }
    }

    fn tx(&mut self) -> Tx<'_> {
        Tx::new(self.age, &mut self.rv, &mut self.reads, &mut self.redo)
    }
}

// ───────────────────────────── ordinary accesses, single-threaded ─────────────────────────────

fn ordinary(world: &mut World, args: &Args) {
    let s = Section::start("ordinary accesses (D.2), single-threaded, 1 024 L1-resident locations");
    let ops = args.scaled(1 << 22);
    let runs = args.runs;
    let mut rows: Vec<(String, f64, f64)> = Vec::new();
    // The loop alone: the index and the black box.
    let floor = {
        let mut rng = Rng::of(1);
        ns_per_op(runs, ops, || {
            for _ in 0..ops {
                black_box(rng.below(N));
            }
        })
    };
    rows.push(("the loop alone (index generation)".into(), floor, floor));
    // The bindings first: their `VALUE` slots also give the heap accessors' baselines.
    let places: Vec<_> = [Kind::Binding, Kind::Cell, Kind::Stripe]
        .iter()
        .map(|&k| (k, world.locations(k, N)))
        .collect();
    let (tables, heap) = (Arc::clone(&world.tables), &world.heap);
    for (kind, place) in &places {
        let at = world.at(*kind, place);
        if *kind == Kind::Binding {
            // The heap's own accessors over the bindings' VALUE slots, the baselines.
            let raw: Vec<(Oop, usize)> = at.iter().map(|&l| World::raw_slot(l)).collect();
            let mut rng = Rng::of(2);
            let read = ns_per_op(runs, ops, || {
                for _ in 0..ops {
                    let (o, i) = raw[rng.below(N)];
                    black_box(heap.slot(black_box(o), i));
                }
            });
            let write = ns_per_op(runs, ops, || {
                for k in 0..ops {
                    let (o, i) = raw[rng.below(N)];
                    heap.set_slot(black_box(o), i, int(k as i64 & 0xFFFF));
                }
            });
            rows.push((
                "heap accessor, relaxed (`slot`, `set_slot`): an owned slot's access".into(),
                read,
                write,
            ));
            let read = ns_per_op(runs, ops, || {
                for _ in 0..ops {
                    let (o, i) = raw[rng.below(N)];
                    black_box(heap.slot_seqcst(black_box(o), i));
                }
            });
            let write = ns_per_op(runs, ops, || {
                for k in 0..ops {
                    let (o, i) = raw[rng.below(N)];
                    heap.set_slot_seqcst(black_box(o), i, int(k as i64 & 0xFFFF));
                }
            });
            rows.push((
                "heap accessor, SeqCst (`slot_seqcst`, `set_slot_seqcst`): round 1's region-0 access"
                    .into(),
                read,
                write,
            ));
        }
        let mut rng = Rng::of(3);
        let read = ns_per_op(runs, ops, || {
            for _ in 0..ops {
                let l = at[rng.below(N)];
                black_box(plain_read(&tables, heap, black_box(l)).expect("a read"));
            }
        });
        let write = ns_per_op(runs, ops, || {
            for k in 0..ops {
                let l = at[rng.below(N)];
                plain_write(&tables, heap, black_box(l), int(k as i64 & 0xFFFF)).expect("a write");
            }
        });
        rows.push((
            format!("{} (`plain_read`, `plain_write`)", kind.name()),
            read,
            write,
        ));
    }
    println!("| access | read, ns | write, ns |");
    println!("|---|---:|---:|");
    for (name, read, write) in rows {
        println!("| {name} | {} | {} |", f2(read), f2(write));
    }
    s.end();
}

// ─────────────────────────── transactional accesses, single-threaded ───────────────────────────

/// ns per attempt of `body`, over `attempts` attempts per timed run.
fn per_attempt(args: &Args, attempts: u64, mut body: impl FnMut(u64)) -> f64 {
    ns_per_op(args.runs, attempts, || {
        for j in 0..attempts {
            body(j);
        }
    })
}

fn transactional(world: &mut World, args: &Args) {
    let s = Section::start("transactional accesses (D.3–D.5), single-threaded, ns");
    let attempts = args.scaled(1 << 16);
    let tables = Arc::clone(&world.tables);
    let mut cols: Vec<(Kind, Vec<(String, f64)>)> = Vec::new();
    for kind in KINDS {
        let place = world.locations(kind, N);
        let extra = world.locations(kind, 2);
        let at = world.at(kind, &place);
        let (x, y) = {
            let e = world.at(kind, &extra);
            (e[0], e[1])
        };
        let heap = &world.heap;
        let mut rec = Rec::new();
        let mut rows = Vec::new();
        // R distinct reads per attempt, then a read-only commit.
        let reads = |rec: &mut Rec, r: usize, j: u64| {
            let mut tx = rec.tx();
            tx.begin();
            for i in 0..r {
                black_box(
                    tx.read(&tables, heap, at[(j as usize * r + i) % N])
                        .expect("a read"),
                );
            }
            black_box(tx.commit(&tables, heap).expect("a read-only commit"));
        };
        let t0 = per_attempt(args, attempts, |j| reads(&mut rec, 0, j));
        let t8 = per_attempt(args, attempts, |j| reads(&mut rec, 8, j));
        let t64 = per_attempt(args, attempts, |j| reads(&mut rec, 64, j));
        rows.push(("an attempt's begin and read-only commit".into(), t0));
        rows.push((
            "read with its read-set entry (8 per attempt)".into(),
            (t8 - t0) / 8.0,
        ));
        rows.push((
            "read with its read-set entry (64 per attempt)".into(),
            (t64 - t0) / 64.0,
        ));
        // One location read 64 times: the first read records, the others hit the filter.
        let t_reread = per_attempt(args, attempts, |j| {
            let mut tx = rec.tx();
            tx.begin();
            let l = at[j as usize % N];
            for _ in 0..64 {
                black_box(tx.read(&tables, heap, l).expect("a read"));
            }
            black_box(tx.commit(&tables, heap).expect("a read-only commit"));
        });
        rows.push((
            "re-read of a recorded location (the dedup filter)".into(),
            (t_reread - t0 - (t8 - t0) / 8.0) / 63.0,
        ));
        // W distinct buffered writes, then a discard (no commit).
        let writes = |rec: &mut Rec, w: usize, same: bool, commit: bool, j: u64| {
            let mut tx = rec.tx();
            tx.begin();
            for i in 0..w {
                let l = if same {
                    at[j as usize % N]
                } else {
                    at[(j as usize * w + i) % N]
                };
                tx.write(heap, l, int(i as i64)).expect("a buffered write");
            }
            if commit {
                black_box(tx.commit(&tables, heap).expect("a commit"));
            } else {
                tx.discard();
            }
        };
        let d0 = per_attempt(args, attempts, |j| writes(&mut rec, 0, false, false, j));
        let w8 = per_attempt(args, attempts, |j| writes(&mut rec, 8, false, false, j));
        let w64 = per_attempt(args, attempts, |j| writes(&mut rec, 64, false, false, j));
        rows.push(("redo write (8 per attempt)".into(), (w8 - d0) / 8.0));
        rows.push((
            "redo write (64 per attempt: the index beyond 8)".into(),
            (w64 - d0) / 64.0,
        ));
        let same64 = per_attempt(args, attempts, |j| writes(&mut rec, 64, true, false, j));
        rows.push((
            "rewrite of a buffered location".into(),
            (same64 - d0 - (w8 - d0) / 8.0) / 63.0,
        ));
        // Commits by written location: W writes + commit, less W writes + discard.
        let mut commit_w = Vec::new();
        for w in [1usize, 4, 16] {
            let with = per_attempt(args, attempts, |j| writes(&mut rec, w, false, true, j));
            let without = per_attempt(args, attempts, |j| writes(&mut rec, w, false, false, j));
            commit_w.push((w, with - without));
        }
        rows.push((
            "commit of 1 written location (lock, tick, validate, write back, release)".into(),
            commit_w[0].1,
        ));
        rows.push((
            "commit, per further written location (4 to 16)".into(),
            (commit_w[2].1 - commit_w[1].1) / 12.0,
        ));
        // The same single-location commit without the tick (D.8's alternative), uncontended.
        let no_tick = per_attempt(args, attempts, |j| {
            let mut tx = rec.tx();
            tx.begin();
            tx.write(heap, at[j as usize % N], int(1))
                .expect("a buffered write");
            black_box(tx.commit_with::<NoTick>(&tables, heap).expect("a commit"));
        });
        let without = per_attempt(args, attempts, |j| writes(&mut rec, 1, false, false, j));
        rows.push((
            "commit of 1 written location without the tick (`NoTick`, D.8)".into(),
            no_tick - without,
        ));
        // Commits by read location: R reads, 1 write, commit, less the same with a discard.
        let read_commit = |rec: &mut Rec, r: usize, commit: bool, j: u64| {
            let mut tx = rec.tx();
            tx.begin();
            for i in 0..r {
                black_box(
                    tx.read(&tables, heap, at[(j as usize * r + i) % N])
                        .expect("a read"),
                );
            }
            tx.write(heap, x, int(j as i64 & 0xFFFF)).expect("a write");
            if commit {
                black_box(tx.commit(&tables, heap).expect("a commit"));
            } else {
                tx.discard();
            }
        };
        let mut commit_r = Vec::new();
        for r in [0usize, 8, 64] {
            let with = per_attempt(args, attempts, |j| read_commit(&mut rec, r, true, j));
            let without = per_attempt(args, attempts, |j| read_commit(&mut rec, r, false, j));
            commit_r.push((r, with - without));
        }
        rows.push((
            "commit, per read location validated (0 to 64)".into(),
            (commit_r[2].1 - commit_r[0].1) / 64.0,
        ));
        // Extensions: an ordinary write carries `x` past the clock before each attempt; the
        // attempt reads R locations and then `x` (an extension that revalidates R entries) or `y`
        // (a read within rv).
        for r in [1usize, 8, 64] {
            let ext = |rec: &mut Rec, extend: bool, j: u64| {
                plain_write(&tables, heap, x, int(j as i64 & 0xFFFF)).expect("a write");
                let mut tx = rec.tx();
                tx.begin();
                for i in 0..r {
                    black_box(
                        tx.read(&tables, heap, at[(j as usize * r + i) % N])
                            .expect("a read"),
                    );
                }
                let last = if extend { x } else { y };
                let before = *tx.rv;
                black_box(tx.read(&tables, heap, last).expect("the last read"));
                debug_assert_eq!(*tx.rv != before, extend);
                tx.discard();
            };
            let with = per_attempt(args, attempts, |j| ext(&mut rec, true, j));
            let without = per_attempt(args, attempts, |j| ext(&mut rec, false, j));
            rows.push((
                format!("read-version extension at a read set of {r}"),
                with - without,
            ));
        }
        cols.push((kind, rows));
    }
    print!("| cost |");
    for (kind, _) in &cols {
        print!(" {} |", kind.short());
    }
    println!();
    print!("|---|");
    for _ in &cols {
        print!("---:|");
    }
    println!();
    for i in 0..cols[0].1.len() {
        print!("| {} |", cols[0].1[i].0);
        for (_, rows) in &cols {
            print!(" {} |", f2(rows[i].1));
        }
        println!();
    }
    s.end();
}

// ─────────────────────────────── readers at 1, 4 and 16 threads ───────────────────────────────

/// Threads of the world's heap: `n` attached handles (workers 1..=n).
fn handles(world: &World, n: usize) -> Vec<Heap> {
    let shared = Arc::clone(world.heap.shared());
    shared.ensure_workers(n as u32 + 1);
    (1..=n).map(|w| shared.attach(WorkerId(w as u32))).collect()
}

/// One read pattern at `threads` threads: ns per op per thread (the workers' span over the ops
/// of one thread), median of the runs.
fn read_pattern(
    world: &mut World,
    args: &Args,
    threads: usize,
    ops: u64,
    write_every: u64,
    locations: &[Location],
    op: Op,
) -> f64 {
    let tables = Arc::clone(&world.tables);
    let mut samples = Vec::new();
    for run in 0..=args.runs {
        let mut states: Vec<(Heap, Rng)> = handles(world, threads)
            .into_iter()
            .enumerate()
            .map(|(i, h)| (h, Rng::of(i)))
            .collect();
        let World { heap, roots, .. } = world;
        let span = heap.idle(&mut [roots], || {
            par(&mut states, |_, (h, rng)| {
                let mut k = write_every;
                for i in 0..ops {
                    let l = locations[rng.below(locations.len())];
                    let write = write_every != 0 && {
                        k -= 1;
                        k == 0
                    };
                    if write {
                        k = write_every;
                    }
                    op(&tables, h, l, write, i);
                }
            })
        });
        if run > 0 {
            samples.push(span.as_secs_f64() * 1e9 / ops as f64);
        }
    }
    median(&mut samples)
}

/// One access of a read pattern: a read, or every `write_every`-th op a write.
type Op = fn(&SharedTables, &Heap, Location, bool, u64);

fn protocol_op(tables: &SharedTables, heap: &Heap, l: Location, write: bool, i: u64) {
    if write {
        plain_write(tables, heap, l, int(i as i64 & 0xFFFF)).expect("a write");
    } else {
        black_box(plain_read(tables, heap, black_box(l)).expect("a read"));
    }
}

fn seqcst_op(_: &SharedTables, heap: &Heap, l: Location, write: bool, i: u64) {
    let (o, s) = World::raw_slot(l);
    if write {
        heap.set_slot_seqcst(o, s, int(i as i64 & 0xFFFF));
    } else {
        black_box(heap.slot_seqcst(black_box(o), s));
    }
}

fn readers(world: &mut World, args: &Args) {
    let s = Section::start(
        "reads at 1, 4 and 16 threads (D.1's budget on the real layout), ns per op per thread",
    );
    let ops = args.scaled(1 << 22);
    println!("| locations | 1 thread | 4 threads | 16 threads | 16 readers of one location |");
    println!("|---|---:|---:|---:|---:|");
    let bindings = world.locations(Kind::Binding, 1000);
    let rows = [
        (
            "1 000 bindings' `VALUE`, one SeqCst load (round 1's read)",
            Kind::Binding,
            bindings.clone(),
            seqcst_op as Op,
        ),
        (
            "1 000 `var` bindings (inline `OREC`)",
            Kind::Binding,
            bindings,
            protocol_op,
        ),
        (
            "125 region-0 objects × 8 slots (stripes: class-side state)",
            Kind::Stripe,
            world.locations(Kind::Stripe, 1000),
            protocol_op,
        ),
        (
            "1 000 `SharedStorage` cells",
            Kind::Cell,
            world.locations(Kind::Cell, 1000),
            protocol_op,
        ),
    ];
    for (name, kind, place, op) in rows {
        let at = world.at(kind, &place);
        let mut cells = Vec::new();
        for threads in [1usize, 4, 16] {
            cells.push(read_pattern(world, args, threads, ops, 10_000, &at, op));
        }
        let one = [at[0]];
        cells.push(read_pattern(world, args, 16, ops, 0, &one, op));
        println!(
            "| {name} | {} | {} | {} | {} |",
            f2(cells[0]),
            f2(cells[1]),
            f2(cells[2]),
            f2(cells[3])
        );
    }
    s.end();
}

// ─────────────────────────────────── the false-sharing probe ───────────────────────────────────

/// T writers, writer t writing `locations[t]` `ops` times: ns per write per thread.
fn writers(world: &mut World, args: &Args, locations: &[Location], ops: u64) -> f64 {
    let tables = Arc::clone(&world.tables);
    let threads = locations.len();
    let mut samples = Vec::new();
    for run in 0..=args.runs {
        let mut states: Vec<Heap> = handles(world, threads);
        let World { heap, roots, .. } = world;
        let span = heap.idle(&mut [roots], || {
            par(&mut states, |t, h| {
                let l = locations[t];
                for i in 0..ops {
                    plain_write(&tables, h, l, int(i as i64 & 0xFFFF)).expect("a write");
                }
            })
        });
        if run > 0 {
            samples.push(span.as_secs_f64() * 1e9 / ops as f64);
        }
    }
    median(&mut samples)
}

const WRITERS: [usize; 5] = [1, 2, 4, 8, 15];

fn false_sharing(world: &mut World, args: &Args) {
    let s = Section::start(
        "false-sharing probe on the real layout (WS-T2.0's (6e)), ns per write per thread",
    );
    let ops = args.scaled(1 << 20);
    let max = *WRITERS.last().expect("writers");
    // Consecutive bindings, as the image builder allocates a class's class variables.
    let consecutive: Vec<_> = (0..max).map(|_| (world.binding(), 0)).collect();
    // Bindings each followed by a filler of 32 words: values and orecs on lines of their own.
    let spaced: Vec<_> = (0..max)
        .map(|_| {
            let b = world.binding();
            let _ = world.object(32);
            (b, 0)
        })
        .collect();
    // One class-like object: 16 slots of the class layout, then one class-side `var` slot per
    // writer — consecutive values and, by `mix`, consecutive stripes.
    let class = world.object(class_object::SLOT_COUNT + max);
    let class_side: Vec<_> = (0..max)
        .map(|t| (class, class_object::SLOT_COUNT + t))
        .collect();
    // One slot of separate objects, each padded: private value lines, stripes far apart.
    let separate: Vec<_> = (0..max)
        .map(|_| {
            (
                world.object(class_object::SLOT_COUNT + 16),
                class_object::SLOT_COUNT,
            )
        })
        .collect();
    let layouts = [
        (
            "`var` bindings allocated consecutively (the image builder's layout; 40 bytes each)",
            Kind::Binding,
            consecutive,
        ),
        (
            "`var` bindings each on lines of their own",
            Kind::Binding,
            spaced,
        ),
        (
            "one class's neighbouring class-side `var` slots (values and stripes neighbours)",
            Kind::Stripe,
            class_side,
        ),
        (
            "one slot of separate objects (private value lines, stripes apart)",
            Kind::Stripe,
            separate,
        ),
    ];
    print!("| layout (2^18 stripes) |");
    for t in WRITERS {
        print!(" {t} |");
    }
    println!();
    print!("|---|");
    for _ in WRITERS {
        print!("---:|");
    }
    println!();
    for (name, kind, place) in layouts {
        let at = world.at(kind, &place);
        print!("| {name} |");
        for t in WRITERS {
            print!(" {} |", f1(writers(world, args, &at[..t], ops)));
        }
        println!();
    }
    s.end();
}

/// The probe over the booted kernel image's fixtures: three `var` class variables of one class and
/// three class-side `var` slots of another, one writer each.
fn fixtures(args: &Args) {
    let s = Section::start(
        "false-sharing probe over the kernel image's fixtures (booted in-process), ns per write per thread",
    );
    let mut session = tm_support::ExecSession::booted(tm_support::Executors::Reference(1));
    let tm_support::ExecSession { heap, interp, .. } = &mut session;
    let tables = Arc::clone(&interp.authority);
    let bindings_class = interp
        .global(heap, "TransactionRegionZeroBindings")
        .expect("the fixture TransactionRegionZeroBindings");
    let pool = heap.slot(bindings_class, class_object::CLASS_VARIABLES);
    let bindings: Vec<Location> = (0..heap.len(pool))
        .map(|i| Location::Binding {
            binding: heap.slot(pool, i),
        })
        .collect();
    let side_class = interp
        .global(heap, "TransactionRegionZeroClassSide")
        .expect("the fixture TransactionRegionZeroClassSide");
    let len = heap.len(side_class);
    let side: Vec<Location> = (len - 3..len)
        .map(|slot| Location::Slot {
            object: side_class,
            slot,
        })
        .collect();
    let distance = |a: Oop, b: Oop| (b.raw() as i64 - a.raw() as i64).unsigned_abs();
    let addresses: Vec<String> = bindings
        .iter()
        .map(|l| format!("{:#x}", l.object().raw()))
        .collect();
    println!(
        "The three bindings of `TransactionRegionZeroBindings` lie at {} ({} and {} bytes apart); the three class-side slots of `TransactionRegionZeroClassSide` are its slots {} to {}.\n",
        addresses.join(", "),
        distance(bindings[0].object(), bindings[1].object()),
        distance(bindings[1].object(), bindings[2].object()),
        len - 3,
        len - 1
    );
    let ops = args.scaled(1 << 20);
    let shared = Arc::clone(heap.shared());
    shared.ensure_workers(4);
    let (bindings, side) = (bindings.clone(), side.clone());
    println!("| locations | 1 writer | 3 writers, one location each |");
    println!("|---|---:|---:|");
    for (name, locations) in [
        (
            "`TransactionRegionZeroBindings`'s `var` X, Y, Start",
            bindings.clone(),
        ),
        (
            "`TransactionRegionZeroClassSide`'s class-side `var` x, y, start",
            side.clone(),
        ),
    ] {
        let mut cells = Vec::new();
        for t in [1usize, 3] {
            let mut samples = Vec::new();
            for run in 0..=args.runs {
                let mut states: Vec<Heap> = (1..=t)
                    .map(|w| Arc::clone(&shared).attach(WorkerId(w as u32)))
                    .collect();
                let span = heap.idle(&mut [&mut *interp], || {
                    par(&mut states, |i, h| {
                        for k in 0..ops {
                            plain_write(&tables, h, locations[i], int(k as i64 & 0xFFFF))
                                .expect("a write");
                        }
                    })
                });
                if run > 0 {
                    samples.push(span.as_secs_f64() * 1e9 / ops as f64);
                }
            }
            cells.push(median(&mut samples));
        }
        println!("| {name} | {} | {} |", f1(cells[0]), f1(cells[1]));
    }
    // Leave the fixtures as the image had them.
    for l in bindings.iter().chain(&side) {
        plain_write(&tables, heap, *l, int(0)).expect("a write");
    }
    drop(session);
    s.end();
}

fn main() {
    let args = Args::parse();
    support::header(
        "ADR-019 D.9: the shared-memory protocol per access (mt-conformance bench `tm_costs`)",
        &args,
    );
    let mut world = World::new();
    GVC.fetch_max(1, Ordering::SeqCst);
    if args.wants("ordinary") {
        ordinary(&mut world, &args);
    }
    if args.wants("transactional") {
        transactional(&mut world, &args);
    }
    if args.wants("readers") {
        readers(&mut world, &args);
    }
    if args.wants("false-sharing") {
        false_sharing(&mut world, &args);
    }
    if args.wants("fixtures") {
        fixtures(&args);
    }
}
