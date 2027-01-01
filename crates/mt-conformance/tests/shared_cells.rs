//! The two-thread (and more) tests of shared-storage cells over one shared heap (ADR-011 A.2
//! step 2, E.2; deferred by WS-F until the heap could be written through `&self`): the orec round
//! trip under contention, version monotonicity, `GVC` never ticked by ordinary writes, the
//! publication of fresh objects through a cell (§3.4: partial publication is never observed —
//! readers of an `x + y` pair always see the invariant), and the sequential-consistency litmus
//! shapes SB, MP and IRIW on cells (§3.3: observable managed-memory operations admit one total
//! order consistent with every process's program order).
//!
//! Every thread is a worker of the heap with its own handle; a thread that allocates may lead a
//! collection, so every thread polls its safepoint with its roots (the storage oop) between
//! accesses, and the main thread waits for the others in a managed wait (`Heap::idle`). The
//! matrix has no row for §3.3/§3.4 (they are not §34.3 bullets), so these tests carry no
//! `// conforms:` comment; they are the Rust-side evidence ADR-011 asks for.
//!
//! **With a transactional writer** (ADR-019 D.2, D.5, Q.4; slice WS-T2.1): SB, MP and IRIW again,
//! a writer being a commit of `mt_authority::tm` — MP's data and flag published by one commit —
//! over the cells of a booted kernel session (`tm_support`), each read both ordinarily and inside
//! read-only attempts. Every orec operation is sequentially consistent, so the shapes hold for
//! ordinary and transactional accesses alike (the spike's argument: `spikes/versioned-cell`,
//! `RESULTS.md` "What was built").
//!
//! **Over region 0** (slice WS-T2.2; ADR-019 D.1, D.2, D.7): SB, MP and IRIW with a transactional
//! writer again, `x` and `y` region-0 locations and mixes of the three kinds of orec
//! (`tm_support::REGION_ZERO_PAIRS`: `var` bindings under their own orecs, region-0 slots under
//! their stripes, and mixes with cells), and through the executor over the corpus's
//! `TransactionRegionZero*` fixtures in a booted session.
//!
//! **Over shared regions of ordinary objects** (slice WS-A9.4; §4.14.5, ADR-019 J.3): SB, MP and
//! IRIW once more with `x` and `y` slots of objects the corpus allocated in `SharedRegion`s and
//! mixes with a region-0 slot and a cell (`tm_support::SHARED_REGION_PAIRS`) — a shared region's
//! slot is a shared location under its stripe —, and through the executor over storages a doit
//! allocates in a fresh `SharedRegion` (an `Array` of it, and `TransactionSharedRegionCells`, slot
//! 1 of three of its objects), which the barrier admits through its third cache set.
//!
//! **Through the executor** (slice WS-T1.2): `executor_litmus_with_transactional_writers` runs MP
//! and SB with commits of `Transaction atomic:` — and SB as two transactions, which
//! serializability forbids to read both initial values — in processes the executor runs, under
//! both executors; the in-image `TransactionLitmusTest` (`corpus/Kernel-Tests`) runs them with
//! IRIW under `manytalk test` and the soak.

mod tm_support;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Barrier, Mutex, MutexGuard, PoisonError};
use std::thread;

use mt_authority::shared::{GVC, Orec, initialise, plain_read, plain_write, read_cell, write_cell};
use mt_authority::tm::Location;
use mt_authority::{ModeFault, SharedTables};
use mt_core::layout::shared_storage_object as so;
use mt_core::{Branch, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{AllocRequest, ClassRecord, Heap, HeapConfig, RootSet, SharedHeap};
use mt_interp::World;
use tm_support::{Kind, REGION_ZERO_PAIRS, SHARED_REGION_PAIRS};

/// Serialises the tests that move the global clock (commits tick it) with the one that asserts
/// that ordinary writes leave it alone: the clock is one per OS process, and the harness runs the
/// tests of this binary on several threads.
fn clock_lock() -> MutexGuard<'static, ()> {
    static CLOCK: Mutex<()> = Mutex::new(());
    CLOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn int(v: i64) -> Oop {
    Oop::small_integer(v).expect("a SmallInteger")
}

fn record() -> ClassRecord {
    ClassRecord {
        name_symbol: Oop::NULL,
        class_object: Oop::NULL,
        format: Format::Pointers,
        branch: Branch::Identity,
        instance_size: 0,
        superclass: None,
        descriptor: None,
    }
}

/// A heap with `workers` slots (worker 0 attached to the caller), a nil object, a storage
/// object of `cells` cells (all `Unlocked(0)` holding `0`) rooted in the answered set, and the
/// class index used for fresh pair objects.
fn world(workers: u32, cells: usize, initial_words: usize) -> (Heap, RootSet, ClassIndex) {
    let mut heap = Heap::new(HeapConfig {
        initial_words,
        max_words: 1 << 22,
        workers,
        ..HeapConfig::default()
    });
    let class = heap.classes_mut().define(record()).expect("a class");
    let mut roots = RootSet::new();
    let nil = heap
        .alloc(
            WorkerId(0),
            &mut roots,
            AllocRequest::pointers(class, 0).with_tag(Tag::VALUE),
        )
        .expect("nil");
    heap.set_nil(nil);
    let storage = heap
        .alloc(
            WorkerId(0),
            &mut roots,
            AllocRequest::pointers(class, so::slot_count(cells)).with_tag(Tag::RUNTIME),
        )
        .expect("the storage object");
    initialise(&heap, storage, cells, int(0), Oop::NULL);
    roots.push(storage);
    (heap, roots, class)
}

/// Runs `bodies` on threads attached as workers `1..=bodies.len()` of `shared`; the caller
/// waits in a managed wait with `roots` lent (it may be asked to park for a collection).
/// The body of one worker thread: it receives the worker's heap handle.
type Body<T> = Box<dyn FnOnce(Heap) -> T + Send>;

fn run_workers<T: Send + 'static>(
    heap: &mut Heap,
    roots: &mut RootSet,
    bodies: Vec<Body<T>>,
) -> Vec<T> {
    let shared: Arc<SharedHeap> = Arc::clone(heap.shared());
    // Every worker is attached before any of them runs (as the executor's pool does), so every
    // round of the handshake knows all of them.
    let workers: Vec<Heap> = (0..bodies.len())
        .map(|i| shared.attach(WorkerId(i as u32 + 1)))
        .collect();
    let handles: Vec<thread::JoinHandle<T>> = bodies
        .into_iter()
        .zip(workers)
        .map(|(body, worker)| thread::spawn(move || body(worker)))
        .collect();
    heap.idle(&mut [roots], || {
        handles
            .into_iter()
            .map(|h| h.join().expect("a worker thread"))
            .collect()
    })
}

/// The storage oop of a thread's own roots, after polling its safepoint.
fn storage_after_poll(heap: &mut Heap, roots: &mut RootSet) -> Oop {
    heap.safepoint(&mut [roots]);
    roots[0]
}

#[test]
fn contended_writers_get_unique_increasing_versions_and_never_tick_the_clock() {
    const WRITERS: u32 = 4;
    const CELLS: usize = 3;
    const WRITES: i64 = 2_000;
    let _clock = clock_lock();
    let (mut heap, mut roots, _) = world(WRITERS + 2, CELLS, 1 << 16);
    let storage = roots[0];
    let clock = GVC.load(Ordering::SeqCst);
    let mut bodies: Vec<Body<Vec<(usize, u64)>>> = Vec::new();
    for w in 0..WRITERS {
        bodies.push(Box::new(move |mut heap: Heap| {
            let mut roots = RootSet::new();
            roots.push(storage);
            let mut versions = Vec::new();
            for k in 0..WRITES {
                let storage = storage_after_poll(&mut heap, &mut roots);
                let cell = (k as usize + w as usize) % CELLS;
                // The value encodes the writer and its sequence number.
                let value = int(i64::from(w) * 1_000_000 + k);
                let version = write_cell(&heap, storage, cell, value).expect("a free cell");
                versions.push((cell, version));
            }
            versions
        }));
    }
    // A reader checks that every writer's values appear in its program order in each cell.
    bodies.push(Box::new(move |mut heap: Heap| {
        let mut roots = RootSet::new();
        roots.push(storage);
        let mut last = [[-1i64; WRITERS as usize]; CELLS];
        for _ in 0..WRITES * 2 {
            let storage = storage_after_poll(&mut heap, &mut roots);
            for (cell, seen) in last.iter_mut().enumerate() {
                let v = read_cell(&heap, storage, cell)
                    .expect("a cell reads")
                    .small_integer_value()
                    .expect("a SmallInteger");
                if v == 0 {
                    continue;
                }
                let (writer, seq) = ((v / 1_000_000) as usize, v % 1_000_000);
                assert!(
                    seq >= seen[writer],
                    "writer {writer} went back in cell {cell}"
                );
                seen[writer] = seq;
            }
        }
        Vec::new()
    }));
    let results = run_workers(&mut heap, &mut roots, bodies);
    let storage = roots[0];
    for cell in 0..CELLS {
        let mut versions: Vec<u64> = results
            .iter()
            .flatten()
            .filter(|(c, _)| *c == cell)
            .map(|(_, v)| *v)
            .collect();
        let writes = versions.len() as u64;
        versions.sort_unstable();
        versions.dedup();
        assert_eq!(
            versions.len() as u64,
            writes,
            "no two writes share a version"
        );
        assert_eq!(
            versions,
            (clock + 1..=clock + writes).collect::<Vec<_>>(),
            "every write of cell {cell} raised its version by one"
        );
        // The orec round trip: unlocked again, at the last version.
        let orec = Orec::from_oop(heap.slot_seqcst(storage, so::orec_slot(cell)));
        assert_eq!(orec, Some(Orec::Unlocked(clock + writes)));
    }
    assert_eq!(
        GVC.load(Ordering::SeqCst),
        clock,
        "ordinary writes never advance the global clock (ADR-006, ADR-011 E.2)"
    );
}

#[test]
fn readers_never_see_a_partially_published_pair() {
    // Writers publish fresh pairs {x. 100 - x} through one cell while allocating enough to
    // collect many times; readers always find x + y = 100 (§3.4, ADR-011 E.2). Readers go on until
    // the last writer has ended and look once more: on a busy machine a number of rounds alone was
    // over before any writer had published.
    const WRITERS: u32 = 3;
    const READERS: u32 = 3;
    const ROUNDS: i64 = 3_000;
    /// One writer fewer, also when it panics.
    struct Ended(Arc<AtomicU32>);
    impl Drop for Ended {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let (mut heap, mut roots, class) = world(WRITERS + READERS + 1, 1, 1 << 13);
    let storage = roots[0];
    let writing = Arc::new(AtomicU32::new(WRITERS));
    let mut bodies: Vec<Body<u64>> = Vec::new();
    for w in 0..WRITERS {
        let ended = Ended(Arc::clone(&writing));
        bodies.push(Box::new(move |mut heap: Heap| {
            let _ended = ended;
            let mut roots = RootSet::new();
            roots.push(storage);
            for k in 0..ROUNDS {
                let x = (k * 7 + i64::from(w)) % 101;
                // Garbage first, so that the space fills and the workers collect; nothing below
                // is a GC point until the pair is published.
                for _ in 0..4 {
                    heap.alloc(heap.worker(), &mut roots, AllocRequest::pointers(class, 6))
                        .expect("garbage");
                }
                let pair = heap
                    .alloc(heap.worker(), &mut roots, AllocRequest::pointers(class, 2))
                    .expect("a pair");
                heap.set_slot(pair, 0, int(x));
                heap.set_slot(pair, 1, int(100 - x));
                heap.set_tag(pair, Tag::VALUE);
                let storage = roots[0];
                write_cell(&heap, storage, 0, pair).expect("a free cell");
                heap.safepoint(&mut [&mut roots]);
            }
            0
        }));
    }
    for _ in 0..READERS {
        let writing = Arc::clone(&writing);
        bodies.push(Box::new(move |mut heap: Heap| {
            let mut roots = RootSet::new();
            roots.push(storage);
            let (mut seen, mut round) = (0u64, 0);
            let mut last = false;
            while !last {
                round += 1;
                last = round >= ROUNDS * 2 && writing.load(Ordering::SeqCst) == 0;
                let storage = storage_after_poll(&mut heap, &mut roots);
                let pair = read_cell(&heap, storage, 0).expect("a cell reads");
                if pair.is_reference() {
                    let x = heap.slot(pair, 0).small_integer_value();
                    let y = heap.slot(pair, 1).small_integer_value();
                    assert_eq!(x.zip(y).map(|(x, y)| x + y), Some(100), "a torn pair");
                    seen += 1;
                }
            }
            seen
        }));
    }
    let seen: u64 = run_workers(&mut heap, &mut roots, bodies).into_iter().sum();
    assert!(seen > 0, "the readers saw published pairs");
    assert!(
        heap.collections() > 0,
        "the run collected while pairs were published"
    );
}

/// One litmus iteration per round: `threads` bodies run after a barrier, each answering its
/// observation; the cells are reset to 0 before every round by the first thread.
fn litmus(
    threads: usize,
    rounds: usize,
    cells: usize,
    body: fn(usize, &Heap, Oop) -> (i64, i64),
) -> Vec<Vec<(i64, i64)>> {
    let (mut heap, mut roots, _) = world(threads as u32 + 1, cells, 1 << 12);
    let storage = roots[0];
    let start = Arc::new(Barrier::new(threads));
    let end = Arc::new(Barrier::new(threads));
    let bodies: Vec<Body<Vec<(i64, i64)>>> = (0..threads)
        .map(|t| {
            let (start, end) = (Arc::clone(&start), Arc::clone(&end));
            Box::new(move |heap: Heap| {
                let mut seen = Vec::with_capacity(rounds);
                for _ in 0..rounds {
                    if t == 0 {
                        for cell in 0..cells {
                            write_cell(&heap, storage, cell, int(0)).expect("reset");
                        }
                    }
                    start.wait();
                    seen.push(body(t, &heap, storage));
                    end.wait();
                }
                seen
            }) as Body<Vec<(i64, i64)>>
        })
        .collect();
    // Nothing allocates in a litmus round, so no collection runs and no thread needs to poll.
    run_workers(&mut heap, &mut roots, bodies)
}

fn read(heap: &Heap, storage: Oop, cell: usize) -> i64 {
    read_cell(heap, storage, cell)
        .expect("a cell reads")
        .small_integer_value()
        .expect("a SmallInteger")
}

fn write(heap: &Heap, storage: Oop, cell: usize, v: i64) {
    write_cell(heap, storage, cell, int(v)).expect("a free cell");
}

#[test]
fn store_buffering_never_shows_both_old_values() {
    // SB: T0 writes x then reads y; T1 writes y then reads x. Under SC at least one sees 1.
    let seen = litmus(2, 4_000, 2, |t, heap, s| match t {
        0 => {
            write(heap, s, 0, 1);
            (read(heap, s, 1), 0)
        }
        _ => {
            write(heap, s, 1, 1);
            (read(heap, s, 0), 0)
        }
    });
    for (a, b) in seen[0].iter().zip(&seen[1]) {
        assert!(a.0 == 1 || b.0 == 1, "SB: both threads read the old value");
    }
}

#[test]
fn message_passing_never_shows_the_flag_without_the_data() {
    // MP: T0 writes data then flag; T1 reads flag then data. flag = 1 implies data = 1.
    let seen = litmus(2, 4_000, 2, |t, heap, s| match t {
        0 => {
            write(heap, s, 0, 1);
            write(heap, s, 1, 1);
            (0, 0)
        }
        _ => {
            let flag = read(heap, s, 1);
            let data = read(heap, s, 0);
            (flag, data)
        }
    });
    for (flag, data) in &seen[1] {
        assert!(*flag == 0 || *data == 1, "MP: the flag without the data");
    }
}

#[test]
fn independent_reads_of_independent_writes_agree_on_one_order() {
    // IRIW: T0 writes x, T1 writes y; T2 reads x then y, T3 reads y then x. T2 seeing x without
    // y and T3 seeing y without x would need two orders of the writes.
    let seen = litmus(4, 3_000, 2, |t, heap, s| match t {
        0 => {
            write(heap, s, 0, 1);
            (0, 0)
        }
        1 => {
            write(heap, s, 1, 1);
            (0, 0)
        }
        2 => (read(heap, s, 0), read(heap, s, 1)),
        _ => (read(heap, s, 1), read(heap, s, 0)),
    });
    for (r2, r3) in seen[2].iter().zip(&seen[3]) {
        assert!(
            !(r2.0 == 1 && r2.1 == 0 && r3.0 == 1 && r3.1 == 0),
            "IRIW: the readers disagree on the order of the writes"
        );
    }
}

// ───────────────────── with a transactional writer (ADR-019 Q.4, WS-T2.1) ─────────────────────

/// Commits `writes` — `(location, value)` pairs — in one transaction, retried until it commits.
fn commit(heap: &Heap, tables: &SharedTables, world: &World, writes: &[(Location, i64)]) {
    let mut a = tm_support::attempt(world);
    loop {
        let outcome = (|| {
            let mut tx = tm_support::tx(&mut a);
            for &(at, v) in writes {
                tx.write(heap, at, int(v))?;
            }
            tx.commit(tables, heap)
        })();
        match outcome {
            Ok(_) => return,
            Err(ModeFault::Conflict(_)) => tm_support::retry(world, &mut a),
            Err(fault) => panic!("a transactional writer: {fault:?}"),
        }
    }
}

#[test]
fn transactional_tests_run_under_the_commit_clock_this_build_selects() {
    // ADR-019 D.8 (slice WS-T2.3): `Tx::commit` commits under `tm::DefaultClock` — `Tick`, D.8's
    // default, or `NoTick` in a build with this crate's feature `commit-no-tick` — and every
    // transactional test of this binary, the executor's included, runs under it.
    use mt_authority::tm::{CommitClock, DefaultClock};
    assert_eq!(
        <DefaultClock as CommitClock>::TICKS,
        !cfg!(feature = "commit-no-tick"),
        "the feature commit-no-tick selects tm::NoTick"
    );
}

/// Reads `locations` in order inside one read-only attempt, retried until it commits.
fn snapshot<const N: usize>(
    heap: &Heap,
    tables: &SharedTables,
    world: &World,
    locations: [Location; N],
) -> [i64; N] {
    let mut a = tm_support::attempt(world);
    loop {
        let outcome = (|| {
            let mut tx = tm_support::tx(&mut a);
            let mut seen = [0; N];
            for (v, &at) in seen.iter_mut().zip(&locations) {
                *v = tx
                    .read(tables, heap, at)?
                    .small_integer_value()
                    .expect("a SmallInteger");
            }
            tx.commit(tables, heap).map(|_| seen)
        })();
        match outcome {
            Ok(seen) => return seen,
            Err(ModeFault::Conflict(_)) => tm_support::retry(world, &mut a),
            Err(fault) => panic!("a transactional reader: {fault:?}"),
        }
    }
}

/// What a litmus thread reaches: its heap handle, the session's tables and world, the locations
/// `x` (0) and `y` (1) — two cells of one storage, or two region-0 locations and mixes (WS-T2.2).
struct Litmus<'a> {
    heap: &'a Heap,
    tables: &'a SharedTables,
    world: &'a World,
    locations: [Location; 2],
}

impl Litmus<'_> {
    fn commit(&self, writes: &[(usize, i64)]) {
        let writes: Vec<(Location, i64)> = writes
            .iter()
            .map(|&(i, v)| (self.locations[i], v))
            .collect();
        commit(self.heap, self.tables, self.world, &writes);
    }

    fn snapshot<const N: usize>(&self, cells: [usize; N]) -> [i64; N] {
        snapshot(
            self.heap,
            self.tables,
            self.world,
            cells.map(|i| self.locations[i]),
        )
    }

    fn read(&self, cell: usize) -> i64 {
        plain_read(self.tables, self.heap, self.locations[cell])
            .expect("a shared location reads")
            .small_integer_value()
            .expect("a SmallInteger")
    }

    fn write(&self, cell: usize, v: i64) {
        plain_write(self.tables, self.heap, self.locations[cell], int(v))
            .expect("a shared location writes");
    }
}

/// Where a transactional litmus test's `x` and `y` live.
#[derive(Clone, Copy, Debug)]
enum Places {
    /// Cells 0 and 1 of one storage.
    Cells,
    /// `x` of the first kind, `y` of the second (`tm_support::Kind`).
    Kinds(Kind, Kind),
}

/// [`litmus`] over the cells of a booted kernel session (`tm_support`): `threads` workers run
/// `body` after a barrier, round after round, thread 0 resetting the cells to 0 with ordinary
/// writes before each; `transactional` tells the body whether its readers read inside attempts.
fn tx_litmus(
    threads: usize,
    rounds: usize,
    cells: usize,
    transactional: bool,
    body: fn(usize, &Litmus<'_>, bool) -> (i64, i64),
) -> Vec<Vec<(i64, i64)>> {
    assert_eq!(cells, 2, "x and y");
    tx_litmus_over(Places::Cells, threads, rounds, transactional, body)
}

/// [`tx_litmus`] over the locations `places` names.
fn tx_litmus_over(
    places: Places,
    threads: usize,
    rounds: usize,
    transactional: bool,
    body: fn(usize, &Litmus<'_>, bool) -> (i64, i64),
) -> Vec<Vec<(i64, i64)>> {
    let mut session = tm_support::Session::open();
    // Both objects exist before either is read, so an allocation's collection moves neither
    // under the threads: nothing allocates in a round.
    let (objects, locations) = match places {
        Places::Cells => {
            let k = session.storage(2);
            let storage = session.pinned(k);
            (vec![storage], [location(storage, 0), location(storage, 1)])
        }
        Places::Kinds(kx, ky) => {
            let (px, py) = (session.location(kx), session.location(ky));
            let (ox, oy) = (session.pinned(px), session.pinned(py));
            (vec![ox, oy], [kx.at(ox), ky.at(oy)])
        }
    };
    let cells = 2;
    let (tables, world) = (session.tables(), session.world());
    let start = Arc::new(Barrier::new(threads));
    let end = Arc::new(Barrier::new(threads));
    let bodies: Vec<tm_support::Body<Vec<(i64, i64)>>> = (0..threads)
        .map(|t| {
            let (start, end) = (Arc::clone(&start), Arc::clone(&end));
            let (tables, world) = (Arc::clone(&tables), Arc::clone(&world));
            Box::new(move |heap: Heap, _roots: RootSet| {
                let litmus = Litmus {
                    heap: &heap,
                    tables: &tables,
                    world: &world,
                    locations,
                };
                let mut seen = Vec::with_capacity(rounds);
                for _ in 0..rounds {
                    if t == 0 {
                        for cell in 0..cells {
                            litmus.write(cell, 0);
                        }
                    }
                    start.wait();
                    seen.push(body(t, &litmus, transactional));
                    end.wait();
                }
                seen
            }) as tm_support::Body<Vec<(i64, i64)>>
        })
        .collect();
    // Nothing allocates in a round, so no collection runs and no thread needs to poll.
    tm_support::run_threads(&mut session, &objects, bodies)
}

fn location(storage: Oop, index: usize) -> Location {
    Location::Cell { storage, index }
}

#[test]
fn store_buffering_with_a_transactional_writer_never_shows_both_old_values() {
    // SB: T0 commits x := 1 and then reads y; T1 writes y := 1 and then reads x. Under SC at
    // least one sees 1 — with ordinary reads and with reads inside read-only attempts.
    let _clock = clock_lock();
    for transactional in [false, true] {
        let seen = tx_litmus(
            2,
            tm_support::scaled(2_000) as usize,
            2,
            transactional,
            |t, l, transactional| match t {
                0 => {
                    l.commit(&[(0, 1)]);
                    let y = if transactional {
                        l.snapshot([1])[0]
                    } else {
                        l.read(1)
                    };
                    (y, 0)
                }
                _ => {
                    l.write(1, 1);
                    let x = if transactional {
                        l.snapshot([0])[0]
                    } else {
                        l.read(0)
                    };
                    (x, 0)
                }
            },
        );
        for (a, b) in seen[0].iter().zip(&seen[1]) {
            assert!(
                a.0 == 1 || b.0 == 1,
                "SB (transactional reads: {transactional}): both threads read the old value"
            );
        }
    }
}

#[test]
fn message_passing_published_by_one_commit_never_shows_the_flag_without_the_data() {
    // MP: T0 publishes data and flag in one commit; T1 reads flag then data, ordinarily or inside
    // a read-only attempt. flag = 1 implies data = 1: the commit holds both orecs before it
    // writes either value (ADR-019 D.5).
    let _clock = clock_lock();
    for transactional in [false, true] {
        let seen = tx_litmus(
            2,
            tm_support::scaled(2_000) as usize,
            2,
            transactional,
            |t, l, transactional| match t {
                0 => {
                    l.commit(&[(0, 1), (1, 1)]);
                    (0, 0)
                }
                _ if transactional => {
                    let [flag, data] = l.snapshot([1, 0]);
                    (flag, data)
                }
                _ => {
                    let flag = l.read(1);
                    (flag, l.read(0))
                }
            },
        );
        for (flag, data) in &seen[1] {
            assert!(
                *flag == 0 || *data == 1,
                "MP (transactional reads: {transactional}): the flag without the data"
            );
        }
    }
}

#[test]
fn independent_reads_of_transactional_writes_agree_on_one_order() {
    // IRIW: T0 commits x := 1, T1 writes y := 1 ordinarily; T2 reads x then y, T3 reads y then x,
    // ordinarily or inside read-only attempts. T2 seeing x without y and T3 seeing y without x
    // would need two orders of the writes.
    let _clock = clock_lock();
    for transactional in [false, true] {
        let seen = tx_litmus(
            4,
            tm_support::scaled(1_500) as usize,
            2,
            transactional,
            |t, l, transactional| match t {
                0 => {
                    l.commit(&[(0, 1)]);
                    (0, 0)
                }
                1 => {
                    l.write(1, 1);
                    (0, 0)
                }
                2 if transactional => {
                    let [x, y] = l.snapshot([0, 1]);
                    (x, y)
                }
                2 => {
                    let x = l.read(0);
                    (x, l.read(1))
                }
                _ if transactional => {
                    let [y, x] = l.snapshot([1, 0]);
                    (y, x)
                }
                _ => {
                    let y = l.read(1);
                    (y, l.read(0))
                }
            },
        );
        for (r2, r3) in seen[2].iter().zip(&seen[3]) {
            assert!(
                !(r2.0 == 1 && r2.1 == 0 && r3.0 == 1 && r3.1 == 0),
                "IRIW (transactional reads: {transactional}): the readers disagree on the order"
            );
        }
    }
}

/// The litmus rounds of [`executor_litmus_with_transactional_writers`] as one doit: `rounds` of
/// message passing — data and flag published by one commit, read ordinarily and inside a
/// read-only attempt —, of store buffering with each write a commit, and of store buffering
/// with each side's write and read one transaction. Answers the forbidden outcomes counted:
/// `{ MP flag without data. SB both initial (commits). SB both initial (transactions) }`.
fn litmus_workload(rounds: u64) -> String {
    format!(
        "| var mp var sb var serial | mp := 0. sb := 0. serial := 0. \
         1 to: {rounds} do: [ :round | \
             | cells writer ordinary transactional left right sides inside first second | \
             cells := SharedStorage size: 3 initial: 0. \
             writer := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ cells at: 1 put: 42. cells at: 2 put: 1 ]. 0 ] future. \
             ordinary := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 (cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] future. \
             transactional := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ (cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] ] future. \
             cells at: 3 put: 1. writer value. \
             (ordinary value = 0 or: [ transactional value = 0 ]) ifTrue: [ mp := mp + 1 ]. \
             sides := SharedStorage size: 3 initial: 0. \
             left := [ [ (sides at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ sides at: 1 put: 1 ]. sides at: 2 ] future. \
             right := [ [ (sides at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ sides at: 2 put: 1 ]. sides at: 1 ] future. \
             sides at: 3 put: 1. \
             left value * 2 + right value = 0 ifTrue: [ sb := sb + 1 ]. \
             inside := SharedStorage size: 3 initial: 0. \
             first := [ [ (inside at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ inside at: 1 put: 1. inside at: 2 ] ] future. \
             second := [ [ (inside at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ inside at: 2 put: 1. inside at: 1 ] ] future. \
             inside at: 3 put: 1. \
             first value * 2 + second value = 0 ifTrue: [ serial := serial + 1 ] ]. \
         Array with: mp with: sb with: serial"
    )
}

#[test]
fn executor_litmus_with_transactional_writers() {
    // §3.3, §16.3, ADR-019 D.2, D.5, Q.4 through the executor (slice WS-T1.2; the in-image
    // `TransactionLitmusTest` runs the same shapes and IRIW under `manytalk test`): processes the
    // executor runs publish by `Transaction atomic:` and read ordinarily and in read-only
    // attempts, under two seeds of the reference executor and the parallel executor with four
    // workers. MP never shows the flag without the data, SB with transactional writes never reads
    // both initial values, and SB as two transactions never does either: TL2 retries the second
    // committer, whose read the first overwrote, so the two serialize.
    let _clock = clock_lock();
    for executors in [
        tm_support::Executors::Reference(1),
        tm_support::Executors::Reference(2),
        tm_support::Executors::Parallel(4),
    ] {
        let mut s = tm_support::ExecSession::open(executors);
        let forbidden = s.ints(&litmus_workload(tm_support::scaled(10)));
        assert_eq!(forbidden, [0, 0, 0], "{executors:?}: MP, SB, SB inside");
    }
}

// ─────────────── over region 0: bindings, stripes and their mixes (ADR-019 D.7, WS-T2.2) ───────────────

/// The rounds of each region-0 pair's litmus run (five pairs).
const REGION_ZERO_ROUNDS: u64 = 400;

/// SB with a transactional writer, `x` and `y` of each pair of `pairs` (WS-T2.2), `rounds` (scaled)
/// rounds per pair and per kind of read.
fn store_buffering_over(pairs: &[(Kind, Kind)], rounds: u64) {
    for &(kx, ky) in pairs {
        for transactional in [false, true] {
            let seen = tx_litmus_over(
                Places::Kinds(kx, ky),
                2,
                tm_support::scaled(rounds) as usize,
                transactional,
                |t, l, transactional| match t {
                    0 => {
                        l.commit(&[(0, 1)]);
                        let y = if transactional {
                            l.snapshot([1])[0]
                        } else {
                            l.read(1)
                        };
                        (y, 0)
                    }
                    _ => {
                        l.write(1, 1);
                        let x = if transactional {
                            l.snapshot([0])[0]
                        } else {
                            l.read(0)
                        };
                        (x, 0)
                    }
                },
            );
            for (a, b) in seen[0].iter().zip(&seen[1]) {
                assert!(
                    a.0 == 1 || b.0 == 1,
                    "SB over {kx:?}, {ky:?} (transactional reads: {transactional}): both old"
                );
            }
        }
    }
}

#[test]
fn store_buffering_over_region_zero_never_shows_both_old_values() {
    // SB as above with `x` and `y` region-0 locations and mixes (`var` bindings under their own
    // orecs, region-0 slots under their stripes, cells): every orec operation of every kind is
    // SeqCst, so a commit and an ordinary write are ordered with the reads after them (D.2).
    let _clock = clock_lock();
    store_buffering_over(&REGION_ZERO_PAIRS, REGION_ZERO_ROUNDS);
}

/// MP published by one commit, data and flag of each pair of `pairs` (WS-T2.2), `rounds` (scaled)
/// rounds per pair and per kind of read.
fn message_passing_over(pairs: &[(Kind, Kind)], rounds: u64) {
    for &(kx, ky) in pairs {
        for transactional in [false, true] {
            let seen = tx_litmus_over(
                Places::Kinds(kx, ky),
                2,
                tm_support::scaled(rounds) as usize,
                transactional,
                |t, l, transactional| match t {
                    0 => {
                        l.commit(&[(0, 1), (1, 1)]);
                        (0, 0)
                    }
                    _ if transactional => {
                        let [flag, data] = l.snapshot([1, 0]);
                        (flag, data)
                    }
                    _ => {
                        let flag = l.read(1);
                        (flag, l.read(0))
                    }
                },
            );
            for (flag, data) in &seen[1] {
                assert!(
                    *flag == 0 || *data == 1,
                    "MP over {kx:?}, {ky:?} (transactional reads: {transactional}): the flag \
                     without the data"
                );
            }
        }
    }
}

#[test]
fn message_passing_over_region_zero_never_shows_the_flag_without_the_data() {
    // MP with data and flag region-0 locations and mixes, published by one commit that holds
    // both orecs — a binding's own, a stripe, a cell's — before it writes either (D.5).
    let _clock = clock_lock();
    message_passing_over(&REGION_ZERO_PAIRS, REGION_ZERO_ROUNDS);
}

/// IRIW with a transactional writer, `x` and `y` of each pair of `pairs` (WS-T2.2), `rounds`
/// (scaled) rounds per pair and per kind of read.
fn independent_reads_over(pairs: &[(Kind, Kind)], rounds: u64) {
    for &(kx, ky) in pairs {
        for transactional in [false, true] {
            let seen = tx_litmus_over(
                Places::Kinds(kx, ky),
                4,
                tm_support::scaled(rounds) as usize,
                transactional,
                |t, l, transactional| match t {
                    0 => {
                        l.commit(&[(0, 1)]);
                        (0, 0)
                    }
                    1 => {
                        l.write(1, 1);
                        (0, 0)
                    }
                    2 if transactional => {
                        let [x, y] = l.snapshot([0, 1]);
                        (x, y)
                    }
                    2 => {
                        let x = l.read(0);
                        (x, l.read(1))
                    }
                    _ if transactional => {
                        let [y, x] = l.snapshot([1, 0]);
                        (y, x)
                    }
                    _ => {
                        let y = l.read(1);
                        (y, l.read(0))
                    }
                },
            );
            for (r2, r3) in seen[2].iter().zip(&seen[3]) {
                assert!(
                    !(r2.0 == 1 && r2.1 == 0 && r3.0 == 1 && r3.1 == 0),
                    "IRIW over {kx:?}, {ky:?} (transactional reads: {transactional}): the \
                     readers disagree on the order"
                );
            }
        }
    }
}

#[test]
fn independent_reads_over_region_zero_agree_on_one_order() {
    // IRIW with `x` and `y` region-0 locations and mixes: a commit writes x, an ordinary write y,
    // and readers in opposite orders, ordinarily or inside read-only attempts, never disagree.
    let _clock = clock_lock();
    independent_reads_over(&REGION_ZERO_PAIRS, REGION_ZERO_ROUNDS);
}

/// [`litmus_workload`] over the region-0 storage `cells` answers — a `Kernel-Tests` fixture of a
/// booted session (`TransactionRegionZero*`; WS-T2.2) —, every location reset before each shape:
/// MP published by one commit and read ordinarily and in a read-only attempt, SB with each write
/// a commit, and SB as two transactions. Answers the forbidden outcomes counted.
fn region_zero_litmus_workload(cells: &str, rounds: u64) -> String {
    litmus_workload_over(
        cells,
        "TransactionRegionZeroBindings reset. TransactionRegionZeroClassSide reset. \
         TransactionRegionZeroMixed reset.",
        rounds,
    )
}

/// [`region_zero_litmus_workload`]'s shapes over the storage `cells` answers, evaluated once,
/// `reset` run before each shape and at the end.
fn litmus_workload_over(cells: &str, reset: &str, rounds: u64) -> String {
    format!(
        "| var mp var sb var serial cells | mp := 0. sb := 0. serial := 0. cells := {cells}. \
         1 to: {rounds} do: [ :round | \
             | writer ordinary transactional left right first second | \
             {reset} \
             writer := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ cells at: 1 put: 42. cells at: 2 put: 1 ]. 0 ] future. \
             ordinary := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 (cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] future. \
             transactional := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ (cells at: 2) = 1 ifTrue: [ cells at: 1 ] ifFalse: [ -1 ] ] ] future. \
             cells at: 3 put: 1. writer value. \
             (ordinary value = 0 or: [ transactional value = 0 ]) ifTrue: [ mp := mp + 1 ]. \
             {reset} \
             left := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ cells at: 1 put: 1 ]. cells at: 2 ] future. \
             right := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ cells at: 2 put: 1 ]. cells at: 1 ] future. \
             cells at: 3 put: 1. \
             left value * 2 + right value = 0 ifTrue: [ sb := sb + 1 ]. \
             {reset} \
             first := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ cells at: 1 put: 1. cells at: 2 ] ] future. \
             second := [ [ (cells at: 3) = 0 ] whileTrue: [ ]. \
                 Transaction atomic: [ cells at: 2 put: 1. cells at: 1 ] ] future. \
             cells at: 3 put: 1. \
             first value * 2 + second value = 0 ifTrue: [ serial := serial + 1 ] ]. \
         {reset} \
         Array with: mp with: sb with: serial"
    )
}

#[test]
fn executor_litmus_with_transactional_writers_over_region_zero() {
    // §3.3, §16.3, ADR-019 D.2, D.5, D.7 through the executor (WS-T2.2): MP and the two SB shapes
    // over the region-0 fixtures of a booted session — `var` class variables, a region-0 object's
    // slots, class-side `var` slots, a mix of a binding, a stripe and a cell —, written by
    // `Transaction atomic:` and read ordinarily and in read-only attempts, under two seeds of the
    // reference executor and the parallel executor with four workers: no forbidden outcome.
    let _clock = clock_lock();
    for executors in [
        tm_support::Executors::Reference(1),
        tm_support::Executors::Reference(2),
        tm_support::Executors::Parallel(4),
    ] {
        let mut s = tm_support::ExecSession::booted(executors);
        for cells in [
            "TransactionRegionZeroBindings",
            "TransactionRegionZeroMixed slots",
            "TransactionRegionZeroClassSide",
            "TransactionRegionZeroMixed",
        ] {
            let forbidden = s.ints(&region_zero_litmus_workload(cells, tm_support::scaled(5)));
            assert_eq!(
                forbidden,
                [0, 0, 0],
                "{executors:?}, {cells}: MP, SB, SB inside"
            );
        }
    }
}

// ─────────── over shared regions of ordinary objects (§4.14.5; ADR-019 J.3, WS-A9.4) ───────────

/// The rounds of each shared-region pair's litmus run (three pairs).
const SHARED_REGION_ROUNDS: u64 = 400;

#[test]
fn store_buffering_over_a_shared_region_never_shows_both_old_values() {
    // SB with `x` and `y` slots of shared regions' objects and mixes with a region-0 slot and a
    // cell: a shared region's slot is a shared location under its stripe (§4.14.5; J.3), whatever
    // region tag its object carries, written by a commit or ordinarily, read ordinarily or inside
    // read-only attempts.
    let _clock = clock_lock();
    store_buffering_over(&SHARED_REGION_PAIRS, SHARED_REGION_ROUNDS);
}

#[test]
fn message_passing_over_a_shared_region_never_shows_the_flag_without_the_data() {
    // MP with data and flag slots of shared regions' objects and mixes, published by one commit
    // that holds both orecs before it writes either (D.5).
    let _clock = clock_lock();
    message_passing_over(&SHARED_REGION_PAIRS, SHARED_REGION_ROUNDS);
}

#[test]
fn independent_reads_over_a_shared_region_agree_on_one_order() {
    // IRIW with `x` and `y` slots of shared regions' objects and mixes: a commit writes x, an
    // ordinary write y, and readers in opposite orders never disagree.
    let _clock = clock_lock();
    independent_reads_over(&SHARED_REGION_PAIRS, SHARED_REGION_ROUNDS);
}

/// The storages of a shared region the executor-level leg runs over, each a fresh `SharedRegion`
/// a doit creates: the slots of one of its `Array`s, and slot 1 of three of its objects
/// (`TransactionSharedRegionCells`, `Kernel-Tests`).
const SHARED_REGION_STORAGES: [&str; 2] = [
    "SharedRegion create allocateDuring: [ Array with: 0 with: 0 with: 0 ]",
    "TransactionSharedRegionCells in: SharedRegion create",
];

#[test]
fn executor_litmus_with_transactional_writers_over_a_shared_region() {
    // §3.3, §16.3, §4.14.5, ADR-019 D.2, D.5, J.3 through the executor (WS-A9.4): MP and the two SB
    // shapes over storages of a fresh shared region of ordinary objects, which every process
    // reads and writes through the barrier's third cache set and its mode's shared path — the
    // versioned protocol ordinarily, TL2 inside attempts —, under two seeds of the reference
    // executor and the parallel executor with four workers: no forbidden outcome.
    let _clock = clock_lock();
    for executors in [
        tm_support::Executors::Reference(1),
        tm_support::Executors::Reference(2),
        tm_support::Executors::Parallel(4),
    ] {
        let mut s = tm_support::ExecSession::booted(executors);
        for cells in SHARED_REGION_STORAGES {
            let forbidden = s.ints(&litmus_workload_over(
                cells,
                "cells at: 1 put: 0. cells at: 2 put: 0. cells at: 3 put: 0.",
                tm_support::scaled(5),
            ));
            assert_eq!(
                forbidden,
                [0, 0, 0],
                "{executors:?}, {cells}: MP, SB, SB inside"
            );
        }
    }
}
