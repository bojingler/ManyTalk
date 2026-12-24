//! The strong-isolation stress, the opacity test and D.3's exclusive-borrow case of ADR-019 Q.4
//! over `SharedStorage` cells (slice WS-T2.1; D.2–D.6, B.9; §3.3–3.4, §16.3, §16.5, §16.7.2): two
//! of M5's exit tests that are not matrix rows, in their Rust form.
//!
//! Every test drives `mt_authority::tm` over cells of a booted kernel session (`tm_support`), with
//! the attempt records `InAttempt` will hold, under both executors' disciplines:
//!
//! - **the parallel executor's case**: worker threads of the session's heap, each polling its
//!   safepoint between accesses with its roots and its attempt record lent, with a collector
//!   thread moving every storage under the live attempts in the opacity test;
//! - **the reference executor's case**: seeded step-interleaved runs on the session's one worker —
//!   one access or one commit per step, the next process drawn from the seed —, after every step
//!   checking that no orec is held (D.6), which the cell protocol also asserts in debug builds,
//!   and collecting between steps with every attempt record lent.
//!
//! The tests:
//!
//! - `readers_never_see_a_partial_commit` (§3.4): transactional writers keep `x + y = 0` over two
//!   cells while ordinary readers read `x`, then `y`, and count the pair only when `x`'s orec is
//!   unchanged after `y`'s read — the spike's method (`spikes/versioned-cell`, `RESULTS.md` (5)):
//!   a commit between two separate ordinary reads is a legal interleaving, not a torn state. The
//!   negative control, a writer that stores both values without the orecs, must find torn pairs,
//!   so the harness can see partial publication. The final `x` also counts every committed
//!   transfer: no update is lost.
//! - `live_attempts_never_see_an_inconsistent_snapshot` (§16.3, opacity, B.9): readers inside
//!   attempts check `x + y = 0` while the attempt is live, before it commits, and count a
//!   violation; the writers check their own views the same way.
//! - D.3's `SharedStorage` grant case: read-only attempts read both cells across exclusive borrows
//!   whose holder writes both in place, while other commits carry the clock far past the cells'
//!   versions; an exclusive grant suspends the readers' accesses (`AccessSuspended` inside an
//!   attempt aborts it, I.3). The deterministic negative control returns the grant as M4 did,
//!   `Unlocked(saved + 1)`, and must find an attempt accepting `y` after the borrow beside `x`
//!   before it — the case `return_exclusive`'s `max(GVC, saved) + 1` closes.
//!
//! What needs `Transaction atomic:` came with WS-T1.2: the in-image legs
//! (`TransactionLitmusTest >> testOrdinaryReadersNeverSeeAPartialCommit`, `testZombieNeverRuns`
//! scripted and unscripted, run by `manytalk test` under both executors and the soak) and, here,
//! the executor-level legs (`executor_*`): Smalltalk workloads of `Transaction atomic:` in
//! processes the executor runs ([`tm_support::ExecSession`]) — preempted by the executor itself,
//! on several workers under the parallel one, conflicting through the shared primitives
//! (`sharedAt`, `sharedAtPut` in an attempt) and retrying with the backoff — over the isolation
//! and opacity invariants, counting the attempts the session's id counter issued to show the
//! retries happened.
//!
//! **Region 0** (slice WS-T2.2; ADR-019 D.1, D.2, D.7): the isolation and opacity cases run again
//! with `x` and `y` region-0 locations and mixes of the three kinds of orec
//! ([`tm_support::REGION_ZERO_PAIRS`]: two `var` bindings under their own orecs, two region-0
//! slots under their stripes, a binding beside a stripe, a cell beside a binding, a stripe beside
//! a cell) — from threads, step-interleaved and through the executor over the corpus's
//! `TransactionRegionZero*` fixtures in a booted session —, and the negative control bypasses a
//! binding's orec and a stripe.
//!
//! **Shared regions of ordinary objects** (slice WS-A9.4; §4.14.5, ADR-019 D.3, J.3, J.6): the
//! isolation and opacity cases run again with `x` and `y` slots of objects of `SharedRegion`s and
//! mixes with a region-0 slot and a cell ([`tm_support::SHARED_REGION_PAIRS`]) — from threads,
//! step-interleaved, and through the executor —, and D.3's grant case runs over a shared region:
//! read-only attempts read two slots of its object through the barrier across exclusive region
//! borrows installed inside a quiescence round (J.6), whose holder writes both in place, and a
//! process whose shared verdict is cached meets a grant at its next write.
//!
//! The matrix has no row for these (they are exit tests, not §34.3 bullets), so they carry no
//! `// conforms:` comment.

mod tm_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use mt_authority::shared::{self as cells, Orec};
use mt_authority::tm::Location;
use mt_authority::{ModeFault, SharedTables};
use mt_conformance::Xorshift64Star;
use mt_core::Oop;
use mt_core::layout::shared_storage_object as so;
use mt_heap::{Heap, RootSet, Roots};
use mt_interp::World;
use mt_process::attempt::Attempt;
use tm_support::{
    AttemptRoots, Body, ExecSession, Executors, Kind, REGION_ZERO_PAIRS, SHARED_REGION_PAIRS,
    Session, any_held, attempt, cell, int, orec_of, poll, retry, run_threads, scaled, small,
    store_bypassing_the_orec, tx,
};

/// The two cells that keep `x + y = 0`.
const X: usize = 0;
const Y: usize = 1;

/// The lease slot an exclusive grant writes into the orecs (any value: these grants have no
/// lease record).
const LEASE: u32 = 1;

/// Where a run's `x` and `y` live, read from a worker's roots: cells `X` and `Y` of one storage
/// in `roots[0]` — the cells' cases, and the grant case's, whose borrows lend that storage —, or
/// `x` of one kind in `roots[0]` and `y` of another in `roots[1]` (ADR-019 D.1: cells, bindings,
/// stripes and their mixes; WS-T2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    /// Cells `X` and `Y` of the storage in `roots[0]`.
    OneStorage,
    /// `x` of the first kind in `roots[0]`, `y` of the second in `roots[1]`.
    Kinds(Kind, Kind),
}

impl Layout {
    fn x(self, roots: &[Oop]) -> Location {
        match self {
            Layout::OneStorage => cell(roots[0], X),
            Layout::Kinds(k, _) => k.at(roots[0]),
        }
    }

    fn y(self, roots: &[Oop]) -> Location {
        match self {
            Layout::OneStorage => cell(roots[0], Y),
            Layout::Kinds(_, k) => k.at(roots[1]),
        }
    }

    /// Whether an exclusive grant suspends the readers now (the grant case's storage).
    fn granted(self, heap: &Heap, roots: &[Oop]) -> bool {
        self == Layout::OneStorage && cells::has_grants(heap, roots[0])
    }
}

/// The pins of a run's locations in its session: `x`'s object, `y`'s (the same storage for
/// [`Layout::OneStorage`]), and the ticker's storage `z`.
#[derive(Clone, Copy, Debug)]
struct Pins {
    layout: Layout,
    x: usize,
    y: usize,
    z: usize,
}

impl Pins {
    /// The locations of `layout` in a fresh session, and a ticker's storage.
    fn new(session: &mut Session, layout: Layout) -> Pins {
        let (x, y) = match layout {
            Layout::OneStorage => {
                let xy = session.storage(2);
                (xy, xy)
            }
            Layout::Kinds(kx, ky) => (session.location(kx), session.location(ky)),
        };
        Pins {
            layout,
            x,
            y,
            z: session.storage(1),
        }
    }

    /// The roots a worker starts with: `x`'s object, `y`'s, then `z`.
    fn rooted(self, session: &Session) -> Vec<Oop> {
        match self.layout {
            Layout::OneStorage => vec![session.pinned(self.x), session.pinned(self.z)],
            Layout::Kinds(..) => vec![
                session.pinned(self.x),
                session.pinned(self.y),
                session.pinned(self.z),
            ],
        }
    }
}

/// What the processes of a run counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    /// Committed transactions.
    commits: u64,
    /// Attempts that met a conflict and retried (B.6).
    retries: u64,
    /// Ordinary pairs read while `x`'s orec stayed unchanged.
    pairs: u64,
    /// Such pairs with `x + y ≠ 0`.
    torn: u64,
    /// Live attempts that had read both cells.
    views: u64,
    /// Such views with `x + y ≠ 0`.
    violations: u64,
    /// Accesses an exclusive grant suspended (the attempt aborted).
    suspended: u64,
    /// Exclusive borrows completed.
    borrows: u64,
    /// Collections.
    collections: u64,
}

impl Tally {
    fn sum(all: &[Tally]) -> Tally {
        all.iter().fold(Tally::default(), |a, b| Tally {
            commits: a.commits + b.commits,
            retries: a.retries + b.retries,
            pairs: a.pairs + b.pairs,
            torn: a.torn + b.torn,
            views: a.views + b.views,
            violations: a.violations + b.violations,
            suspended: a.suspended + b.suspended,
            borrows: a.borrows + b.borrows,
            collections: a.collections + b.collections,
        })
    }
}

// ───────────────────────── the parallel executor's case: worker threads ─────────────────────────

/// One attempt of the transfer `x += d, y -= d`, each access a step after a safepoint poll; the
/// attempt also checks its own view, live, before it writes.
fn transfer_attempt(
    heap: &mut Heap,
    roots: &mut RootSet,
    a: &mut Attempt,
    (tables, layout): (&SharedTables, Layout),
    d: i64,
    tally: &mut Tally,
) -> Result<(), ModeFault> {
    poll(heap, roots, a);
    let x = small(tx(a).read(tables, heap, layout.x(roots))?);
    poll(heap, roots, a);
    let y = small(tx(a).read(tables, heap, layout.y(roots))?);
    tally.views += 1;
    if x + y != 0 {
        tally.violations += 1;
    }
    poll(heap, roots, a);
    tx(a).write(heap, layout.x(roots), int(x + d))?;
    poll(heap, roots, a);
    tx(a).write(heap, layout.y(roots), int(y - d))?;
    poll(heap, roots, a);
    tx(a).commit(tables, heap).map(drop)
}

/// A transactional writer: `rounds` committed transfers of `d`, each retried until it commits.
fn transfers(
    mut heap: Heap,
    mut roots: RootSet,
    world: &World,
    (tables, layout): (&SharedTables, Layout),
    rounds: u64,
    d: i64,
) -> Tally {
    let mut tally = Tally::default();
    for _ in 0..rounds {
        let mut a = attempt(world);
        loop {
            match transfer_attempt(
                &mut heap,
                &mut roots,
                &mut a,
                (tables, layout),
                d,
                &mut tally,
            ) {
                Ok(()) => break,
                Err(ModeFault::Conflict(_)) => {
                    tally.retries += 1;
                    retry(world, &mut a);
                }
                Err(fault) => panic!("a writer's attempt: {fault:?}"),
            }
        }
        tally.commits += 1;
    }
    tally
}

/// An ordinary reader of pairs until `finished`: reads `x` and then `y` with the ordinary protocol
/// of their orecs (D.2) and counts the pair when `x`'s orec is the same `Unlocked` word after
/// `y`'s read — then `x` held its value throughout, and the pair is a state the locations were
/// in.
fn ordinary_pairs(
    mut heap: Heap,
    mut roots: RootSet,
    (tables, layout): (&SharedTables, Layout),
    finished: impl Fn(&Tally) -> bool,
    found: Option<&AtomicBool>,
) -> Tally {
    let mut tally = Tally::default();
    while !finished(&tally) {
        heap.safepoint(&mut [&mut roots]);
        let (x_at, y_at) = (layout.x(&roots), layout.y(&roots));
        let before = orec_of(tables, &heap, x_at);
        if !matches!(before, Orec::Unlocked(_)) {
            continue;
        }
        let x = small(cells::plain_read(tables, &heap, x_at).expect("x reads"));
        let y = small(cells::plain_read(tables, &heap, y_at).expect("y reads"));
        if orec_of(tables, &heap, x_at) == before {
            tally.pairs += 1;
            if x + y != 0 {
                tally.torn += 1;
                if let Some(found) = found {
                    found.store(true, Ordering::SeqCst);
                }
            }
        }
    }
    tally
}

/// The grant case's pacing, by progress, never by time: the holder's completed borrows, which
/// every fourth attempt of a reader waits for between its two reads — so that it straddles a
/// borrow —, and the readers' commits and retries, which the holder waits for after each return.
#[derive(Default)]
struct Pacing {
    borrows: AtomicU64,
    progress: AtomicU64,
}

/// How many polls a paced wait makes at most before it goes on anyway.
const PACING_POLLS: u32 = 100_000;

/// A read-only attempt over `x` and `y` at a time until `finished`, retried on a conflict; the
/// view is checked while the attempt is live, before its commit. An access an exclusive grant
/// suspends aborts the attempt (`AccessSuspended` inside it, ADR-019 I.3) and the reader starts
/// over: the check and the access are one step, so no grant is installed between them. With
/// `pacing`, every fourth attempt waits between its reads, polling its safepoint, until the
/// holder has completed one more borrow.
fn snapshots(
    mut heap: Heap,
    mut roots: RootSet,
    world: &World,
    (tables, layout): (&SharedTables, Layout),
    finished: impl Fn() -> bool,
    pacing: Option<&Pacing>,
) -> Tally {
    let mut tally = Tally::default();
    let mut attempts = 0u64;
    while !finished() || tally.commits == 0 {
        let mut a = attempt(world);
        loop {
            attempts += 1;
            let outcome = (|| -> Result<bool, ModeFault> {
                poll(&mut heap, &mut roots, &mut a);
                if layout.granted(&heap, &roots) {
                    return Ok(false);
                }
                let x = small(tx(&mut a).read(tables, &heap, layout.x(&roots))?);
                if let Some(pacing) = pacing.filter(|_| attempts.is_multiple_of(4)) {
                    let seen = pacing.borrows.load(Ordering::SeqCst);
                    for _ in 0..PACING_POLLS {
                        if pacing.borrows.load(Ordering::SeqCst) != seen || finished() {
                            break;
                        }
                        poll(&mut heap, &mut roots, &mut a);
                        std::thread::yield_now();
                    }
                }
                poll(&mut heap, &mut roots, &mut a);
                if layout.granted(&heap, &roots) {
                    return Ok(false);
                }
                let y = small(tx(&mut a).read(tables, &heap, layout.y(&roots))?);
                tally.views += 1;
                if x + y != 0 {
                    tally.violations += 1;
                }
                poll(&mut heap, &mut roots, &mut a);
                tx(&mut a).commit(tables, &heap)?;
                Ok(true)
            })();
            match outcome {
                Ok(true) => {
                    tally.commits += 1;
                    if let Some(p) = pacing {
                        p.progress.fetch_add(1, Ordering::SeqCst);
                    }
                    break;
                }
                Ok(false) => {
                    tally.suspended += 1;
                    tx(&mut a).discard();
                    break;
                }
                Err(ModeFault::Conflict(_)) => {
                    tally.retries += 1;
                    if let Some(p) = pacing {
                        p.progress.fetch_add(1, Ordering::SeqCst);
                    }
                    retry(world, &mut a);
                }
                Err(fault) => panic!("a reader's attempt: {fault:?}"),
            }
        }
    }
    tally
}

/// The session's `x` and `y` after a run: they keep `x + y = 0`, and `x` counts every transfer.
fn final_pair(session: &mut Session, pins: Pins) -> (i64, i64) {
    let tables = session.tables();
    let roots = pins.rooted(session);
    let x = small(cells::plain_read(&tables, &session.heap, pins.layout.x(&roots)).unwrap());
    let y = small(cells::plain_read(&tables, &session.heap, pins.layout.y(&roots)).unwrap());
    (x, y)
}

const WRITERS: u32 = 8;
const READERS: u32 = 8;
const TRANSFERS: u64 = scaled(4_000);

/// The transfers each writer commits in each region-0 layout's run (five layouts).
const REGION_ZERO_TRANSFERS: u64 = scaled(1_000);

/// The sum of the transfers `WRITERS` writers of `d = w + 1` commit `rounds` times each.
fn transferred_by(rounds: u64) -> i64 {
    (1..=i64::from(WRITERS)).sum::<i64>() * rounds as i64
}

/// The isolation stress over `layout` (§3.4; ADR-019 D.2, D.5, Q.4): `WRITERS` transactional
/// writers commit `transfers` transfers each while `READERS` ordinary readers read `x` and then
/// `y`. Answers the tally, the final pair checked.
fn isolation(layout: Layout, transfers_each: u64) -> Tally {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    let (world, tables) = (session.world(), session.tables());
    let done = Arc::new(AtomicU32::new(0));
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    for w in 0..WRITERS {
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |heap, roots| {
            let tally = transfers(
                heap,
                roots,
                &world,
                (&tables, layout),
                transfers_each,
                i64::from(w) + 1,
            );
            done.fetch_add(1, Ordering::SeqCst);
            tally
        }));
    }
    for _ in 0..READERS {
        let (tables, done) = (Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |heap, roots| {
            ordinary_pairs(
                heap,
                roots,
                (&tables, layout),
                |t| done.load(Ordering::SeqCst) == WRITERS && t.pairs > 0,
                None,
            )
        }));
    }
    let rooted = pins.rooted(&session);
    let total = Tally::sum(&run_threads(&mut session, &rooted, bodies));
    assert_eq!(total.torn, 0, "{layout:?}: torn pairs: {total:?}");
    assert!(total.pairs > 0, "{layout:?}: {total:?}");
    assert_eq!(
        total.violations, 0,
        "{layout:?}: a writer saw an inconsistent view: {total:?}"
    );
    assert_eq!(total.commits, u64::from(WRITERS) * transfers_each);
    let moved = transferred_by(transfers_each);
    assert_eq!(
        final_pair(&mut session, pins),
        (moved, -moved),
        "{layout:?}"
    );
    total
}

#[test]
fn readers_never_see_a_partial_commit() {
    // §3.4 (ADR-019 D.2, D.5, Q.4): a commit holds every orec it writes before it stores a value
    // and releases them after, and an ordinary reader waits while an orec is held.
    isolation(Layout::OneStorage, TRANSFERS);
}

#[test]
fn readers_never_see_a_partial_commit_of_region_zero() {
    // §3.4, §3.4.1, §4.9.1 (ADR-019 D.1, D.2, D.5, D.7; WS-T2.2): the isolation stress with `x`
    // and `y` `var` bindings under their own orecs, region-0 slots under their stripes, and mixes
    // of bindings, stripes and cells — a commit holds every orec it writes, of whatever kind,
    // before it stores, and an ordinary reader of a binding or a slot waits while its orec is held.
    for (x, y) in REGION_ZERO_PAIRS {
        isolation(Layout::Kinds(x, y), REGION_ZERO_TRANSFERS);
    }
}

/// The negative control over `layout` (the spike's): one writer stores `x := n` and `y := -n`
/// without taking the orecs, so readers between its two stores see a torn pair at an unchanged
/// version. Answers the tally.
fn bypassing(layout: Layout) -> Tally {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    let tables = session.tables();
    let found = Arc::new(AtomicBool::new(false));
    let stopped = Arc::new(AtomicBool::new(false));
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    {
        let (found, stopped) = (Arc::clone(&found), Arc::clone(&stopped));
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut n = 0i64;
            while !found.load(Ordering::SeqCst) && n < 100_000_000 {
                heap.safepoint(&mut [&mut roots]);
                n += 1;
                store_bypassing_the_orec(&heap, layout.x(&roots), int(n));
                store_bypassing_the_orec(&heap, layout.y(&roots), int(-n));
            }
            stopped.store(true, Ordering::SeqCst);
            Tally::default()
        }));
    }
    for _ in 0..READERS {
        let (tables, found, stopped) = (
            Arc::clone(&tables),
            Arc::clone(&found),
            Arc::clone(&stopped),
        );
        bodies.push(Box::new(move |heap, roots| {
            ordinary_pairs(
                heap,
                roots,
                (&tables, layout),
                |_| stopped.load(Ordering::SeqCst),
                Some(&found),
            )
        }));
    }
    let rooted = pins.rooted(&session);
    Tally::sum(&run_threads(&mut session, &rooted, bodies))
}

#[test]
fn the_isolation_harness_finds_torn_pairs_when_a_writer_bypasses_the_orecs() {
    // The negative control over cells, a binding beside a stripe, and two stripes: the harness
    // sees partial publication over every kind of orec.
    for layout in [
        Layout::OneStorage,
        Layout::Kinds(Kind::Binding, Kind::Stripe),
        Layout::Kinds(Kind::Stripe, Kind::Stripe),
    ] {
        let total = bypassing(layout);
        assert!(
            total.torn > 0,
            "{layout:?}: the harness must see a write that bypasses the orecs: {total:?}"
        );
    }
}

/// The opacity stress over `layout` (§16.3; ADR-019 B.9, D.3): `WRITERS` writers transfer while
/// `READERS` readers check `x + y = 0` inside live attempts, and a collector moves the locations'
/// objects under them. Answers the tally, the final pair checked.
fn opacity(layout: Layout, transfers_each: u64) -> Tally {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    let (world, tables) = (session.world(), session.tables());
    let done = Arc::new(AtomicU32::new(0));
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    for w in 0..WRITERS {
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |heap, roots| {
            let tally = transfers(
                heap,
                roots,
                &world,
                (&tables, layout),
                transfers_each,
                i64::from(w) + 1,
            );
            done.fetch_add(1, Ordering::SeqCst);
            tally
        }));
    }
    for _ in 0..READERS {
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |heap, roots| {
            snapshots(
                heap,
                roots,
                &world,
                (&tables, layout),
                || done.load(Ordering::SeqCst) == WRITERS,
                None,
            )
        }));
    }
    {
        let done = Arc::clone(&done);
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            while tally.collections == 0
                || (done.load(Ordering::SeqCst) < WRITERS && tally.collections < 16)
            {
                heap.collect(&mut [&mut roots]);
                tally.collections += 1;
                for _ in 0..2_000 {
                    std::thread::yield_now();
                }
            }
            tally
        }));
    }
    let rooted = pins.rooted(&session);
    let total = Tally::sum(&run_threads(&mut session, &rooted, bodies));
    assert_eq!(
        total.violations, 0,
        "{layout:?}: a live attempt saw x + y ≠ 0: {total:?}"
    );
    assert!(
        total.views > u64::from(WRITERS) * transfers_each,
        "{layout:?}: {total:?}"
    );
    assert!(
        total.commits > u64::from(WRITERS) * transfers_each,
        "{layout:?}: readers committed: {total:?}"
    );
    assert!(total.collections > 0, "{layout:?}: {total:?}");
    let moved = transferred_by(transfers_each);
    assert_eq!(
        final_pair(&mut session, pins),
        (moved, -moved),
        "{layout:?}"
    );
    total
}

#[test]
fn live_attempts_never_see_an_inconsistent_snapshot() {
    // Opacity (§16.3; ADR-019 B.9, D.3): every shared read is validated against rv when it is
    // made and rv is extended only after the whole read set revalidates, so a live attempt never
    // runs on a view no serialization explains. A collector moves the storage under the live
    // attempts, whose logs hold it (ADR-019 M).
    opacity(Layout::OneStorage, TRANSFERS);
}

#[test]
fn live_attempts_never_see_an_inconsistent_snapshot_of_region_zero() {
    // Opacity over region 0 (§16.3, §3.4.1; ADR-019 B.9, D.3, D.7; WS-T2.2): read-set entries of
    // bindings and stripes are validated and revalidated as a cell's, and a stripe's entry holds no
    // oop, so the collector moving the bindings and region-0 objects under the live attempts
    // invalidates nothing (ADR-019 M).
    for (x, y) in REGION_ZERO_PAIRS {
        opacity(Layout::Kinds(x, y), REGION_ZERO_TRANSFERS);
    }
}

const BORROWS: u64 = scaled(200);

/// ADR-019 D.3's `SharedStorage` grant case from threads: six readers' read-only attempts read
/// both cells across `BORROWS` exclusive borrows — granted inside a world stop, both cells
/// written in place, returned without one, as amended (`max(GVC, saved) + 1`) or as M4 returned
/// them (`saved + 1`) — while a ticker's commits keep the clock far past the cells' versions.
/// Every fourth attempt of a reader reads `x`, waits for a borrow to complete and then reads `y`.
/// Answers the tally and the final pair.
fn exclusive_borrows(amended: bool) -> (Tally, (i64, i64)) {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, Layout::OneStorage);
    let (world, tables) = (session.world(), session.tables());
    let done = Arc::new(AtomicBool::new(false));
    let pacing = Arc::new(Pacing::default());
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    {
        let (done, pacing) = (Arc::clone(&done), Arc::clone(&pacing));
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            for n in 1..=BORROWS as i64 {
                heap.safepoint(&mut [&mut roots]);
                let saved = {
                    let stop = heap.stop_world(&mut [&mut roots]);
                    cells::grant_exclusive(&stop, roots[0], LEASE)
                };
                heap.safepoint(&mut [&mut roots]);
                cells::write_granted_cell(&heap, roots[0], X, int(n)).unwrap();
                heap.safepoint(&mut [&mut roots]);
                cells::write_granted_cell(&heap, roots[0], Y, int(-n)).unwrap();
                heap.safepoint(&mut [&mut roots]);
                if amended {
                    cells::return_exclusive(&heap, roots[0], saved);
                } else {
                    m4_return(&heap, roots[0], saved);
                }
                tally.borrows += 1;
                // Let the readers that waited for this borrow read on before the next one.
                let progress = pacing.progress.load(Ordering::SeqCst);
                pacing.borrows.fetch_add(1, Ordering::SeqCst);
                for _ in 0..PACING_POLLS {
                    if pacing.progress.load(Ordering::SeqCst) >= progress + 2 {
                        break;
                    }
                    heap.safepoint(&mut [&mut roots]);
                    std::thread::yield_now();
                }
            }
            done.store(true, Ordering::SeqCst);
            tally
        }));
    }
    {
        // The ticker: transactions z += 1 on a storage of its own (roots[1]).
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            while !done.load(Ordering::SeqCst) {
                let mut a = attempt(&world);
                loop {
                    poll(&mut heap, &mut roots, &mut a);
                    let outcome = (|| -> Result<(), ModeFault> {
                        let z = small(tx(&mut a).read(&tables, &heap, cell(roots[1], 0))?);
                        tx(&mut a).write(&heap, cell(roots[1], 0), int(z + 1))?;
                        tx(&mut a).commit(&tables, &heap).map(drop)
                    })();
                    match outcome {
                        Ok(()) => break,
                        Err(ModeFault::Conflict(_)) => retry(&world, &mut a),
                        Err(fault) => panic!("the ticker: {fault:?}"),
                    }
                }
                tally.commits += 1;
            }
            tally
        }));
    }
    for _ in 0..6 {
        let (world, tables, done, pacing) = (
            Arc::clone(&world),
            Arc::clone(&tables),
            Arc::clone(&done),
            Arc::clone(&pacing),
        );
        bodies.push(Box::new(move |heap, roots| {
            snapshots(
                heap,
                roots,
                &world,
                (&tables, Layout::OneStorage),
                || done.load(Ordering::SeqCst),
                Some(&pacing),
            )
        }));
    }
    let rooted = pins.rooted(&session);
    let total = Tally::sum(&run_threads(&mut session, &rooted, bodies));
    (total, final_pair(&mut session, pins))
}

#[test]
fn read_only_attempts_see_an_exclusive_borrow_that_writes_both_cells_whole() {
    // The attempts that straddle a borrow must retry: its return released y above the read
    // version they sampled before it, so the read extends and the revalidation finds x changed.
    let (total, pair) = exclusive_borrows(true);
    assert_eq!(
        total.violations, 0,
        "an attempt saw a borrow in part: {total:?}"
    );
    assert_eq!(total.borrows, BORROWS);
    assert!(total.views > 0 && total.commits > 0, "{total:?}");
    assert!(
        total.retries > 0,
        "attempts that straddled a borrow were doomed by its return: {total:?}"
    );
    let n = BORROWS as i64;
    assert_eq!(pair, (n, -n));
}

#[test]
fn the_grant_harness_finds_a_borrow_seen_in_part_with_m4s_return() {
    // The negative control: with Unlocked(saved + 1) — at or below the read versions the ticker
    // carried past the cells — an attempt that read x before a borrow accepts y after it without
    // extending, so it sees a borrow in part.
    let (total, _) = exclusive_borrows(false);
    assert!(
        total.violations > 0,
        "the harness must see the M4 return's gap: {total:?}"
    );
}

// ─────────────── the reference executor's case: seeded step-interleaved sequences ───────────────

/// The return of an exclusive grant as M4 built it (ADR-018 B.5): every orec `Unlocked(saved + 1)`,
/// then `EXCLUSIVE_ACTIVE` cleared — the negative control of the grant case.
fn m4_return(heap: &Heap, storage: Oop, saved: u64) {
    for i in 0..2 {
        heap.set_slot_seqcst(
            storage,
            so::orec_slot(i),
            Orec::Unlocked(saved + 1).to_oop(),
        );
    }
    let state = small(heap.slot_seqcst(storage, so::STATE));
    heap.set_slot_seqcst(storage, so::STATE, int(state & !so::EXCLUSIVE_ACTIVE));
}

/// One logical process of a step-interleaved run: each `step` is one access or one commit.
enum Proc {
    /// Commits `left` more transfers `x += d, y -= d`: read x, read y (the view checked), write
    /// x, write y, commit.
    Writer {
        a: Attempt,
        phase: u8,
        x: i64,
        y: i64,
        d: i64,
        left: u64,
    },
    /// Commits `left` more read-only attempts: read x, read y (the view checked), commit. An
    /// access an exclusive grant suspends aborts the attempt.
    Reader {
        a: Attempt,
        phase: u8,
        x: i64,
        left: u64,
    },
    /// Reads `left` more ordinary pairs: x's orec and x, then y, then x's orec again.
    Ordinary {
        phase: u8,
        before: Orec,
        x: i64,
        y: i64,
        left: u64,
    },
    /// Completes `left` more exclusive borrows: grant (between steps, as inside a world stop),
    /// write x := n, write y := -n in place, return — amended (ADR-019 D.3) or as M4 did.
    Holder {
        phase: u8,
        saved: u64,
        n: i64,
        left: u64,
        amended: bool,
    },
    /// Commits `left` more transactions z += 1 on its own storage: read, write, commit.
    Ticker {
        a: Attempt,
        phase: u8,
        z: i64,
        left: u64,
    },
    /// The negative control: stores `left` more pairs x := n, y := -n without the orecs, one
    /// store per step.
    Bypass { phase: u8, n: i64, left: u64 },
}

/// What a step reaches: `x` and `y` of the run's layout, the grant case's storage `xy` (when the
/// layout has one), the ticker's storage `z`.
struct Ctx<'a> {
    heap: &'a Heap,
    tables: &'a SharedTables,
    world: &'a World,
    x: Location,
    y: Location,
    xy: Oop,
    z: Oop,
    tally: &'a mut Tally,
}

impl Proc {
    fn writer(world: &World, d: i64, left: u64) -> Proc {
        Proc::Writer {
            a: attempt(world),
            phase: 0,
            x: 0,
            y: 0,
            d,
            left,
        }
    }

    fn reader(world: &World, left: u64) -> Proc {
        Proc::Reader {
            a: attempt(world),
            phase: 0,
            x: 0,
            left,
        }
    }

    fn ordinary(left: u64) -> Proc {
        Proc::Ordinary {
            phase: 0,
            before: Orec::Unlocked(0),
            x: 0,
            y: 0,
            left,
        }
    }

    fn holder(left: u64, amended: bool) -> Proc {
        Proc::Holder {
            phase: 0,
            saved: 0,
            n: 0,
            left,
            amended,
        }
    }

    fn ticker(world: &World, left: u64) -> Proc {
        Proc::Ticker {
            a: attempt(world),
            phase: 0,
            z: 0,
            left,
        }
    }

    fn done(&self) -> bool {
        match self {
            Proc::Writer { left, .. }
            | Proc::Reader { left, .. }
            | Proc::Ordinary { left, .. }
            | Proc::Holder { left, .. }
            | Proc::Ticker { left, .. }
            | Proc::Bypass { left, .. } => *left == 0,
        }
    }

    fn attempt_mut(&mut self) -> Option<&mut Attempt> {
        match self {
            Proc::Writer { a, .. } | Proc::Reader { a, .. } | Proc::Ticker { a, .. } => Some(a),
            _ => None,
        }
    }

    fn step(&mut self, c: &mut Ctx<'_>) {
        let (heap, tables, world, xy) = (c.heap, c.tables, c.world, c.xy);
        let (x_at, y_at) = (c.x, c.y);
        match self {
            Proc::Writer {
                a,
                phase,
                x,
                y,
                d,
                left,
            } => {
                let outcome = match *phase {
                    0 => tx(a).read(tables, heap, x_at).map(|v| *x = small(v)),
                    1 => tx(a).read(tables, heap, y_at).map(|v| *y = small(v)),
                    2 => tx(a).write(heap, x_at, int(*x + *d)),
                    3 => tx(a).write(heap, y_at, int(*y - *d)),
                    _ => tx(a).commit(tables, heap).map(drop),
                };
                match outcome {
                    Ok(()) if *phase == 4 => {
                        c.tally.commits += 1;
                        *left -= 1;
                        *phase = 0;
                        *a = attempt(world);
                    }
                    Ok(()) => {
                        if *phase == 1 {
                            c.tally.views += 1;
                            if *x + *y != 0 {
                                c.tally.violations += 1;
                            }
                        }
                        *phase += 1;
                    }
                    Err(ModeFault::Conflict(_)) => {
                        c.tally.retries += 1;
                        retry(world, a);
                        *phase = 0;
                    }
                    Err(fault) => panic!("a writer: {fault:?}"),
                }
            }
            Proc::Reader { a, phase, x, left } => {
                if *phase < 2 && !xy.is_null() && cells::has_grants(heap, xy) {
                    // AccessSuspended inside the attempt: it aborts, and the reader starts over.
                    c.tally.suspended += 1;
                    tx(a).discard();
                    *a = attempt(world);
                    *phase = 0;
                    return;
                }
                let outcome = match *phase {
                    0 => tx(a).read(tables, heap, x_at).map(|v| *x = small(v)),
                    1 => tx(a).read(tables, heap, y_at).map(|v| {
                        c.tally.views += 1;
                        if *x + small(v) != 0 {
                            c.tally.violations += 1;
                        }
                    }),
                    _ => tx(a).commit(tables, heap).map(drop),
                };
                match outcome {
                    Ok(()) if *phase == 2 => {
                        c.tally.commits += 1;
                        *left -= 1;
                        *phase = 0;
                        *a = attempt(world);
                    }
                    Ok(()) => *phase += 1,
                    Err(ModeFault::Conflict(_)) => {
                        c.tally.retries += 1;
                        retry(world, a);
                        *phase = 0;
                    }
                    Err(fault) => panic!("a reader: {fault:?}"),
                }
            }
            Proc::Ordinary {
                phase,
                before,
                x,
                y,
                left,
            } => match *phase {
                0 => {
                    *before = orec_of(tables, heap, x_at);
                    *x = small(cells::plain_read(tables, heap, x_at).unwrap());
                    *phase = 1;
                }
                1 => {
                    *y = small(cells::plain_read(tables, heap, y_at).unwrap());
                    *phase = 2;
                }
                _ => {
                    if matches!(*before, Orec::Unlocked(_))
                        && orec_of(tables, heap, x_at) == *before
                    {
                        c.tally.pairs += 1;
                        if *x + *y != 0 {
                            c.tally.torn += 1;
                        }
                    }
                    *left -= 1;
                    *phase = 0;
                }
            },
            Proc::Holder {
                phase,
                saved,
                n,
                left,
                amended,
            } => match *phase {
                0 => {
                    *saved = cells::grant_exclusive(heap, xy, LEASE);
                    *n += 1;
                    *phase = 1;
                }
                1 => {
                    cells::write_granted_cell(heap, xy, X, int(*n)).unwrap();
                    *phase = 2;
                }
                2 => {
                    cells::write_granted_cell(heap, xy, Y, int(-*n)).unwrap();
                    *phase = 3;
                }
                _ => {
                    if *amended {
                        cells::return_exclusive(heap, xy, *saved);
                    } else {
                        m4_return(heap, xy, *saved);
                    }
                    c.tally.borrows += 1;
                    *left -= 1;
                    *phase = 0;
                }
            },
            Proc::Ticker { a, phase, z, left } => {
                let outcome = match *phase {
                    0 => tx(a)
                        .read(tables, heap, cell(c.z, 0))
                        .map(|v| *z = small(v)),
                    1 => tx(a).write(heap, cell(c.z, 0), int(*z + 1)),
                    _ => tx(a).commit(tables, heap).map(drop),
                };
                match outcome {
                    Ok(()) if *phase == 2 => {
                        c.tally.commits += 1;
                        *left -= 1;
                        *phase = 0;
                        *a = attempt(world);
                    }
                    Ok(()) => *phase += 1,
                    Err(ModeFault::Conflict(_)) => {
                        retry(world, a);
                        *phase = 0;
                    }
                    Err(fault) => panic!("the ticker: {fault:?}"),
                }
            }
            Proc::Bypass { phase, n, left } => {
                if *phase == 0 {
                    *n += 1;
                    store_bypassing_the_orec(heap, x_at, int(*n));
                    *phase = 1;
                } else {
                    store_bypassing_the_orec(heap, y_at, int(-*n));
                    *left -= 1;
                    *phase = 0;
                }
            }
        }
    }
}

/// A step-interleaved run under `seed`: the next process is drawn from the seed among those not
/// done, steps one access or one commit, and leaves no orec held (D.6: the reference executor
/// never meets a hold); every `collect_every` steps a collection runs with every attempt record
/// lent, as the reference executor collects between steps. `pins` names the run's locations.
fn interleave(
    session: &mut Session,
    seed: u64,
    procs: &mut [Proc],
    pins: Pins,
    collect_every: Option<u64>,
) -> Tally {
    let (tables, world) = (session.tables(), session.world());
    // Each run starts from x = y = 0, by ordinary writes.
    let rooted = pins.rooted(session);
    for at in [pins.layout.x(&rooted), pins.layout.y(&rooted)] {
        cells::plain_write(&tables, &session.heap, at, int(0)).unwrap();
    }
    let mut rng = Xorshift64Star::new(seed);
    let mut tally = Tally::default();
    for steps in 1u64.. {
        let live: Vec<usize> = (0..procs.len()).filter(|&i| !procs[i].done()).collect();
        if live.is_empty() {
            break;
        }
        assert!(
            steps < 1_000_000,
            "seed {seed}: no progress after {steps} steps"
        );
        let next = live[rng.next_below(live.len() as u64) as usize];
        let rooted = pins.rooted(session);
        let (x_at, y_at) = (pins.layout.x(&rooted), pins.layout.y(&rooted));
        let xy_oop = match pins.layout {
            Layout::OneStorage => session.pinned(pins.x),
            Layout::Kinds(..) => Oop::NULL,
        };
        let z_oop = session.pinned(pins.z);
        procs[next].step(&mut Ctx {
            heap: &session.heap,
            tables: &tables,
            world: &world,
            x: x_at,
            y: y_at,
            xy: xy_oop,
            z: z_oop,
            tally: &mut tally,
        });
        assert!(
            !any_held(&session.heap, z_oop)
                && [x_at, y_at]
                    .iter()
                    .all(|&at| !matches!(orec_of(&tables, &session.heap, at), Orec::TxLocked(_))),
            "seed {seed}, step {steps}: an orec is held between steps"
        );
        if collect_every.is_some_and(|every| steps.is_multiple_of(every)) {
            let mut lent: Vec<AttemptRoots<'_>> = procs
                .iter_mut()
                .filter_map(Proc::attempt_mut)
                .map(AttemptRoots)
                .collect();
            let Session { heap, interp, .. } = session;
            let mut roots: Vec<&mut dyn Roots> = vec![interp];
            roots.extend(lent.iter_mut().map(|r| r as &mut dyn Roots));
            heap.collect(&mut roots);
            tally.collections += 1;
        }
    }
    tally
}

/// The seeds of the step-interleaved runs.
const SEEDS: std::ops::RangeInclusive<u64> = 1..=scaled(64);

/// The seeds of each region-0 layout's step-interleaved runs (five layouts).
const REGION_ZERO_SEEDS: std::ops::RangeInclusive<u64> = 1..=scaled(16);

/// The step-interleaved isolation runs over `layout` and `seeds`, with the negative control:
/// answers `(tally, control's tally)`.
fn step_interleaved_isolation(
    layout: Layout,
    seeds: std::ops::RangeInclusive<u64>,
) -> (Tally, Tally) {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    let world = session.world();
    let (mut total, mut control) = (Tally::default(), Tally::default());
    for seed in seeds {
        let mut procs = vec![
            Proc::writer(&world, 1, 20),
            Proc::writer(&world, 2, 20),
            Proc::writer(&world, 3, 20),
            Proc::ordinary(40),
            Proc::ordinary(40),
            Proc::ordinary(40),
        ];
        total = Tally::sum(&[
            total,
            interleave(&mut session, seed, &mut procs, pins, None),
        ]);
        let mut procs = vec![
            Proc::Bypass {
                phase: 0,
                n: 0,
                left: 20,
            },
            Proc::ordinary(40),
            Proc::ordinary(40),
        ];
        control = Tally::sum(&[
            control,
            interleave(&mut session, seed, &mut procs, pins, None),
        ]);
    }
    assert_eq!(total.torn, 0, "{layout:?}: {total:?}");
    assert_eq!(total.violations, 0, "{layout:?}: {total:?}");
    assert!(
        total.pairs > 0 && total.retries > 0,
        "{layout:?}: conflicts arose: {total:?}"
    );
    assert!(
        control.torn > 0,
        "{layout:?}: the control must find torn pairs: {control:?}"
    );
    (total, control)
}

#[test]
fn step_interleaved_readers_never_see_a_partial_commit() {
    // The reference executor's discipline: a commit is one step, so an ordinary reader's every
    // read lies before or after it; with a writer that bypasses the orecs a reader between its two
    // stores sees a torn pair (the negative control), which the harness must find.
    step_interleaved_isolation(Layout::OneStorage, SEEDS);
}

#[test]
fn step_interleaved_readers_never_see_a_partial_commit_of_region_zero() {
    // The same over region 0 and the mixes (ADR-019 D.7; WS-T2.2): no orec of any kind is held
    // between steps, and the control bypassing a binding's orec or a stripe finds torn pairs.
    for (x, y) in REGION_ZERO_PAIRS {
        step_interleaved_isolation(Layout::Kinds(x, y), REGION_ZERO_SEEDS);
    }
}

/// The step-interleaved opacity runs over `layout` and `seeds`: answers the tally.
fn step_interleaved_opacity(layout: Layout, seeds: std::ops::RangeInclusive<u64>) -> Tally {
    let mut session = Session::open();
    let pins = Pins::new(&mut session, layout);
    let world = session.world();
    let mut total = Tally::default();
    for seed in seeds {
        let mut procs = vec![
            Proc::writer(&world, 1, 15),
            Proc::writer(&world, 2, 15),
            Proc::writer(&world, 3, 15),
            Proc::reader(&world, 15),
            Proc::reader(&world, 15),
            Proc::reader(&world, 15),
        ];
        let collect = seed.is_multiple_of(8).then_some(97);
        let tally = interleave(&mut session, seed, &mut procs, pins, collect);
        total = Tally::sum(&[total, tally]);
        assert_eq!(
            final_pair(&mut session, pins),
            (90, -90),
            "{layout:?}, seed {seed}: every transfer landed once"
        );
    }
    assert_eq!(total.violations, 0, "{layout:?}: {total:?}");
    assert!(
        total.views > 0 && total.retries > 0,
        "{layout:?}: conflicts arose: {total:?}"
    );
    assert!(total.collections > 0, "{layout:?}: {total:?}");
    total
}

#[test]
fn step_interleaved_live_attempts_never_see_an_inconsistent_snapshot() {
    // Opacity under the reference executor's discipline, conflicts arising from the seeded
    // interleaving (ADR-019 E.1), with collections between steps moving the storage under the
    // live attempts.
    step_interleaved_opacity(Layout::OneStorage, SEEDS);
}

#[test]
fn step_interleaved_live_attempts_never_see_an_inconsistent_snapshot_of_region_zero() {
    // The same over region 0 and the mixes (ADR-019 D.3, D.7; WS-T2.2), the collections moving
    // the bindings and region-0 objects under the live attempts.
    for (x, y) in REGION_ZERO_PAIRS {
        step_interleaved_opacity(Layout::Kinds(x, y), REGION_ZERO_SEEDS);
    }
}

#[test]
fn step_interleaved_read_only_attempts_see_an_exclusive_borrow_whole() {
    // ADR-019 D.3's grant case under the reference executor's discipline: with the amended
    // return no read-only attempt accepts a borrow in part; with M4's Unlocked(saved + 1) —
    // at or below a read version the ticker's commits carried past the cells — one does: it read
    // x before the borrow and y after it, both at versions within rv, and never revalidated.
    let mut session = Session::open();
    let pins = Pins::new(&mut session, Layout::OneStorage);
    let world = session.world();
    let (mut amended, mut m4) = (Tally::default(), Tally::default());
    for seed in SEEDS {
        for (fixed, total) in [(true, &mut amended), (false, &mut m4)] {
            let mut procs = vec![
                Proc::holder(10, fixed),
                Proc::ticker(&world, 30),
                Proc::reader(&world, 20),
                Proc::reader(&world, 20),
                Proc::reader(&world, 20),
            ];
            let tally = interleave(&mut session, seed, &mut procs, pins, None);
            *total = Tally::sum(&[*total, tally]);
        }
    }
    assert_eq!(amended.violations, 0, "{amended:?}");
    assert!(
        amended.views > 0 && amended.suspended > 0 && amended.retries > 0,
        "the borrows suspended readers and doomed others: {amended:?}"
    );
    assert!(
        m4.violations > 0,
        "the negative control must find a borrow seen in part: {m4:?}"
    );
}

/// The executors the executor-level legs run under (slice WS-T1.2): three seeds of the
/// reference executor and the parallel executor with four workers.
const EXECUTORS: [Executors; 4] = [
    Executors::Reference(1),
    Executors::Reference(2),
    Executors::Reference(3),
    Executors::Parallel(4),
];

/// The isolation workload of the executor-level legs (§3.4): `writers` processes commit
/// `commits` increasing values each into cells 1 and 2 by one `Transaction atomic:` — a
/// read-modify-write, so that they conflict —, while `readers` processes read cell 1 and then
/// cell 2 ordinarily `reads` times and count a pair whose second value is below the first: a
/// commit seen in part. Answers `{ torn pairs. cell 1. cell 2 }`.
fn isolation_workload(writers: u64, readers: u64, commits: u64, reads: u64) -> String {
    isolation_workload_over(FRESH_CELLS, writers, readers, commits, reads)
}

/// The storage of the cells' executor-level legs: a fresh `SharedStorage` of three cells.
const FRESH_CELLS: &str = "SharedStorage size: 3 initial: 0";

/// The storages of the region-0 executor-level legs (ADR-019 D.1, D.7; WS-T2.2), expressions over
/// the `Kernel-Tests` fixtures of a booted session, each reset to 0 first: `var` class variables
/// under their bindings' own orecs, the slots of an Array the boot process allocated and
/// class-side `var` slots under their stripes, and a mix of a binding, a stripe and a cell.
const REGION_ZERO_STORAGES: [&str; 4] = [
    "TransactionRegionZeroBindings",
    "TransactionRegionZeroMixed slots",
    "TransactionRegionZeroClassSide",
    "TransactionRegionZeroMixed",
];

/// The statements that put every location of the region-0 fixtures back to 0.
const REGION_ZERO_RESET: &str = "TransactionRegionZeroBindings reset. \
     TransactionRegionZeroClassSide reset. TransactionRegionZeroMixed reset.";

/// [`isolation_workload`] over the storage `cells` answers, which `at:` and `at:put:` reach.
fn isolation_workload_over(
    cells: &str,
    writers: u64,
    readers: u64,
    commits: u64,
    reads: u64,
) -> String {
    let reset = if cells == FRESH_CELLS {
        ""
    } else {
        REGION_ZERO_RESET
    };
    format!(
        "| cells writers readers torn | {reset} \
         cells := {cells}. \
         writers := (1 to: {writers}) collect: [ :w | \
             [ [ (cells at: 3) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {commits} do: [ :k | Transaction atomic: [ | next | \
                   next := (cells at: 1) + 1. cells at: 1 put: next. cells at: 2 put: next ] ]. \
               0 ] future ]. \
         readers := (1 to: {readers}) collect: [ :r | \
             [ | var count | count := 0. \
               [ (cells at: 3) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {reads} do: [ :k | | first second | \
                   first := cells at: 1. second := cells at: 2. \
                   second < first ifTrue: [ count := count + 1 ] ]. \
               count ] future ]. \
         cells at: 3 put: 1. \
         writers do: [ :each | each value ]. \
         torn := readers inject: 0 into: [ :sum :each | sum + each value ]. \
         Array with: torn with: (cells at: 1) with: (cells at: 2)"
    )
}

/// The opacity workload of the executor-level legs (§16.3, B.9): `writers` processes move one
/// unit from cell 2 to cell 1 `attempts` times each by `Transaction atomic:`, keeping
/// `x + y = 0`; `readers` processes run `attempts` read-only transactions each that read `x`,
/// yield and read `y` and signal an Error from a live attempt that sees another sum — which would
/// cross the boundary and be counted. Answers `{ violations. x + y. x }`.
fn opacity_workload(writers: u64, readers: u64, attempts: u64) -> String {
    opacity_workload_over(FRESH_CELLS, writers, readers, attempts)
}

/// [`opacity_workload`] over the storage `cells` answers.
fn opacity_workload_over(cells: &str, writers: u64, readers: u64, attempts: u64) -> String {
    let reset = if cells == FRESH_CELLS {
        ""
    } else {
        REGION_ZERO_RESET
    };
    format!(
        "| cells writers readers var violations | {reset} \
         cells := {cells}. \
         writers := (1 to: {writers}) collect: [ :w | \
             [ [ (cells at: 3) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {attempts} do: [ :k | Transaction atomic: [ \
                   cells at: 1 put: (cells at: 1) + 1. cells at: 2 put: (cells at: 2) - 1 ] ]. \
               0 ] future ]. \
         readers := (1 to: {readers}) collect: [ :r | \
             [ | var count | count := 0. \
               [ (cells at: 3) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {attempts} do: [ :k | \
                   [ Transaction atomic: [ | x y | \
                       x := cells at: 1. Processor yield. y := cells at: 2. \
                       x + y = 0 ifFalse: [ Error signal: 'zombie' ] ] ] \
                       on: Error do: [ :e | count := count + 1. e return: nil ] ]. \
               count ] future ]. \
         cells at: 3 put: 1. \
         writers do: [ :each | each value ]. \
         violations := 0. \
         readers do: [ :each | violations := violations + each value ]. \
         Array with: violations with: (cells at: 1) + (cells at: 2) with: (cells at: 1)"
    )
}

#[test]
fn executor_readers_never_see_a_partial_commit() {
    // §3.4, ADR-019 D.2, D.5, Q.4 through the executor (slice WS-T1.2): four writer processes
    // commit increasing values into two cells by `Transaction atomic:` while four ordinary readers
    // read them in turn, under three seeds of the reference executor — which preempts the attempts
    // between steps — and under the parallel executor: no pair is seen in part, every commit lands
    // once, and the writers' conflicts through `sharedAt` and `sharedAtPut` retried (the session's
    // counter issued more attempts than there were transactions).
    let (writers, commits) = (4, scaled(20));
    let mut retries = 0;
    for executors in EXECUTORS {
        let mut s = ExecSession::open(executors);
        let mark = s.attempt_mark();
        let seen = s.ints(&isolation_workload(writers, 4, commits, scaled(200)));
        let attempts = s.attempts_since(mark);
        assert_eq!(seen[0], 0, "{executors:?}: a reader saw a commit in part");
        let total = (writers * commits) as i64;
        assert_eq!(
            (seen[1], seen[2]),
            (total, total),
            "{executors:?}: every commit landed once"
        );
        assert!(attempts >= writers * commits, "{executors:?}");
        retries += attempts - writers * commits;
    }
    assert!(retries > 0, "the writers conflicted and retried");
}

#[test]
fn executor_live_attempts_never_see_an_inconsistent_snapshot() {
    // §16.3, ADR-019 B.9, D.3, Q.4 through the executor (WS-T1.2; testZombieNeverRuns unscripted):
    // four writers keep x + y = 0 by transactions while four readers check it inside attempts that
    // yield between their reads, under both executors: no live attempt sees another sum, the sum
    // stays 0, every writer's commit lands, and reads that could not be made consistent retried.
    let (writers, readers, attempts) = (4, 4, scaled(20));
    let mut retries = 0;
    for executors in EXECUTORS {
        let mut s = ExecSession::open(executors);
        let mark = s.attempt_mark();
        let seen = s.ints(&opacity_workload(writers, readers, attempts));
        let made = s.attempts_since(mark);
        assert_eq!(seen[0], 0, "{executors:?}: a live attempt saw x + y ~= 0");
        assert_eq!(seen[1], 0, "{executors:?}: the sum");
        assert_eq!(seen[2], (writers * attempts) as i64, "{executors:?}");
        let transactions = (writers + readers) * attempts;
        assert!(made >= transactions, "{executors:?}");
        retries += made - transactions;
    }
    assert!(retries > 0, "attempts retried");
}

#[test]
fn executor_attempts_keep_isolation_and_opacity_under_collector_stress() {
    // The two workloads, smaller, with the collector moving everything under the live attempts —
    // their records, read sets and redo buffers are roots, the chunks of retried attempts are
    // discarded (ADR-019 M, B.7) —: at every allocation under the reference executor, at every
    // seventh of each worker under the parallel one.
    for executors in [Executors::Reference(4), Executors::Parallel(4)] {
        let mut s = ExecSession::open(executors);
        match executors {
            Executors::Reference(_) => s.heap.set_gc_stress(true),
            Executors::Parallel(_) => s.heap.set_gc_stress_every(7),
        }
        let isolation = s.ints(&isolation_workload(3, 2, 5, 20));
        assert_eq!(isolation, [0, 15, 15], "{executors:?}");
        let opacity = s.ints(&opacity_workload(2, 2, 5));
        assert_eq!(opacity, [0, 0, 10], "{executors:?}");
        s.heap.set_gc_stress(false);
        s.heap.set_gc_stress_every(0);
    }
}

#[test]
fn executor_readers_never_see_a_partial_commit_of_region_zero() {
    // §3.4, §3.4.1, §4.9.1, ADR-019 D.2, D.5, D.7 through the executor (WS-T2.2): the isolation
    // workload over the region-0 fixtures of a booted session — `var` class variables, a region-0
    // object's slots, class-side `var` slots, a mix of a binding, a stripe and a cell — under
    // three seeds of the reference executor and the parallel executor: writers commit through
    // `storeGlobal`, the class-side store and `at:put:` of region 0, ordinary readers read through
    // `pushGlobal`, the class-side read and `at:`, no pair is seen in part, every commit lands, and
    // the writers' conflicts retried.
    let (writers, commits) = (3, scaled(10));
    let mut retries = 0;
    for executors in EXECUTORS {
        let mut s = ExecSession::booted(executors);
        for cells in REGION_ZERO_STORAGES {
            let mark = s.attempt_mark();
            let seen = s.ints(&isolation_workload_over(
                cells,
                writers,
                3,
                commits,
                scaled(100),
            ));
            let attempts = s.attempts_since(mark);
            assert_eq!(
                seen[0], 0,
                "{executors:?}, {cells}: a reader saw a commit in part"
            );
            let total = (writers * commits) as i64;
            assert_eq!(
                (seen[1], seen[2]),
                (total, total),
                "{executors:?}, {cells}: every commit landed once"
            );
            assert!(attempts >= writers * commits, "{executors:?}, {cells}");
            retries += attempts - writers * commits;
        }
    }
    assert!(retries > 0, "the writers conflicted and retried");
}

#[test]
fn executor_live_attempts_never_see_an_inconsistent_snapshot_of_region_zero() {
    // §16.3, ADR-019 B.9, D.3, D.7 through the executor (WS-T2.2): the opacity workload over the
    // region-0 fixtures of a booted session, under both executors: transactions over `var` class
    // variables, region-0 slots, class-side `var` slots and the mix keep x + y = 0, readers inside
    // attempts that yield between their reads never see another sum, and every commit lands.
    let (writers, readers, attempts) = (3, 3, scaled(10));
    let mut retries = 0;
    for executors in EXECUTORS {
        let mut s = ExecSession::booted(executors);
        for cells in REGION_ZERO_STORAGES {
            let mark = s.attempt_mark();
            let seen = s.ints(&opacity_workload_over(cells, writers, readers, attempts));
            let made = s.attempts_since(mark);
            assert_eq!(
                seen[0], 0,
                "{executors:?}, {cells}: a live attempt saw x + y ~= 0"
            );
            assert_eq!(seen[1], 0, "{executors:?}, {cells}: the sum");
            assert_eq!(
                seen[2],
                (writers * attempts) as i64,
                "{executors:?}, {cells}"
            );
            let transactions = (writers + readers) * attempts;
            assert!(made >= transactions, "{executors:?}, {cells}");
            retries += made - transactions;
        }
    }
    assert!(retries > 0, "attempts retried");
}

#[test]
fn executor_region_zero_attempts_keep_isolation_and_opacity_under_collector_stress() {
    // The two region-0 workloads, smaller, over the mix of a binding, a stripe and a cell, with
    // the collector moving everything under the live attempts — read-set entries of bindings hold
    // the binding, a stripe's no oop (ADR-019 D.1, M) —: at every allocation under the reference
    // executor, at every seventh of each worker under the parallel one.
    for executors in [Executors::Reference(4), Executors::Parallel(4)] {
        let mut s = ExecSession::booted(executors);
        match executors {
            Executors::Reference(_) => s.heap.set_gc_stress(true),
            Executors::Parallel(_) => s.heap.set_gc_stress_every(7),
        }
        let isolation = s.ints(&isolation_workload_over(
            "TransactionRegionZeroMixed",
            3,
            2,
            5,
            20,
        ));
        assert_eq!(isolation, [0, 15, 15], "{executors:?}");
        let opacity = s.ints(&opacity_workload_over(
            "TransactionRegionZeroMixed",
            2,
            2,
            5,
        ));
        assert_eq!(opacity, [0, 0, 10], "{executors:?}");
        s.heap.set_gc_stress(false);
        s.heap.set_gc_stress_every(0);
    }
}

// ─────────────── the shared-region grant cases (slice WS-A9.4; ADR-019 D.3, J.3, J.6) ───────────────

/// The holder of the exclusive region borrows of [`region_borrows`], process 7.
const REGION_HOLDER: u64 = 7;

/// The lease of every exclusive region borrow of [`region_borrows`]: one at a time, each removed
/// before the next is installed.
const REGION_LEASE: mt_core::LeaseIdx = mt_core::LeaseIdx::new(1, 0);

/// An access of a shared region's object through the barrier, re-executed after a refill as the
/// interpreter re-executes a bytecode (ADR-002): the value read, or what refused it.
fn region_read(
    a: &mut Attempt,
    tables: &SharedTables,
    ctx: &mut mt_authority::AuthorityContext,
    heap: &Heap,
    object: Oop,
    slot: usize,
) -> Result<Oop, mt_authority::AccessFault> {
    loop {
        let read = mt_authority::read_slot(
            &mut mt_interp::transactions::AttemptAccess::of(a),
            tables,
            ctx,
            heap,
            object,
            slot,
        );
        match read {
            Ok(value) => return Ok(value),
            Err(mt_authority::Denied::Retry) => continue,
            Err(mt_authority::Denied::Fault(fault)) => return Err(fault),
            Err(mt_authority::Denied::Wait(lease)) => {
                return Err(mt_authority::AccessFault::Coordinate(lease));
            }
            // ADR-020 J.3: only a family's candidate waits for its turn; no attempt here is one.
            Err(mt_authority::Denied::Turn) => return Err(mt_authority::AccessFault::Turn),
            // §16.8.2: a transaction's pause holds back ordinary writes, and this is a read.
            Err(mt_authority::Denied::HeldBack(mark)) => {
                return Err(mt_authority::AccessFault::HeldBack(mark));
            }
        }
    }
}

/// [`region_read`]'s write, ordinary (`Plain`) or into `a`'s redo buffer.
fn region_write(
    a: Option<&mut Attempt>,
    tables: &SharedTables,
    ctx: &mut mt_authority::AuthorityContext,
    heap: &Heap,
    object: Oop,
    slot: usize,
    value: Oop,
) {
    let mut a = a;
    loop {
        let written = match a.as_deref_mut() {
            Some(a) => mt_authority::write_slot(
                &mut mt_interp::transactions::AttemptAccess::of(a),
                tables,
                ctx,
                heap,
                object,
                slot,
                value,
            ),
            None => mt_authority::write_slot(
                &mut mt_authority::Plain,
                tables,
                ctx,
                heap,
                object,
                slot,
                value,
            ),
        };
        match written {
            Ok(()) => return,
            Err(mt_authority::Denied::Retry) => continue,
            Err(other) => panic!("the holder's write of its borrowed object: {other:?}"),
        }
    }
}

/// A worker's poll of its safepoint as the parallel executor makes it (ADR-011 A.2; ADR-019
/// J.6): only when the attention word asks for a round, the caches of the process it runs flushed
/// first (`Executor::run_quanta`), its roots and its attempt record lent.
fn region_poll(
    heap: &mut Heap,
    roots: &mut RootSet,
    a: &mut Attempt,
    ctx: &mut mt_authority::AuthorityContext,
) {
    if heap.attention() & mt_heap::ATTN_SAFEPOINT != 0 {
        ctx.flush();
        poll(heap, roots, a);
    }
}

/// ADR-019 D.3's shared-region grant case from threads (J.3, J.6): six readers' read-only attempts
/// read `x` and `y`, the two slots of an object in a shared region's registered subregion, through
/// the barrier — the region's verdict cached in their third set, the attempt's mode reading in its
/// view — across `BORROWS` exclusive borrows of the subregion, each accepted inside a world stop
/// (the round of J.6: every reader flushes its caches when it parks for it, as the executor does)
/// and returned without one; the holder writes `x := n` and `y := -n` during each borrow, by
/// ordinary versioned writes for an odd `n` and inside an attempt of its own, which commits under
/// its lease, for an even one. A ticker's commits keep the clock moving. Every fourth attempt of a
/// reader reads `x`, waits for a borrow to complete and then reads `y`. A reader's access the
/// borrow suspends aborts its attempt (`AccessSuspended`, I.3). Answers the tally and the final
/// pair.
fn region_borrows() -> (Tally, (i64, i64)) {
    use mt_authority::{AccessFault, AuthorityContext, Principal, SubdivisionId};
    let mut session = Session::open();
    let tables = session.tables();
    let (region, root) = tables
        .try_create_shared_region(Principal::process(1))
        .expect("a shared region");
    let (sub, footprint) = tables
        .register_subregion(1, SubdivisionId(root.0))
        .expect("a subregion");
    let object = {
        let array = session
            .interp
            .well_known_class(mt_core::layout::well_known_classes::ARRAY)
            .expect("Array");
        let request = mt_heap::AllocRequest::pointers(array, 2).with_tag(sub.tag());
        let Session { heap, interp, .. } = &mut session;
        let object = heap
            .alloc(mt_core::WorkerId(0), interp, request)
            .expect("the region's object");
        heap.set_slot(object, 0, int(0));
        heap.set_slot(object, 1, int(0));
        object
    };
    session.interp.pinned().push(object);
    let x_pin = session.interp.pinned_roots().len() - 1;
    let z_pin = session.storage(1);
    let world = session.world();
    let done = Arc::new(AtomicBool::new(false));
    let pacing = Arc::new(Pacing::default());
    let request = mt_authority::GrantRequest {
        kind: mt_ledger::LeaseKind::Exclusive,
        class: mt_ledger::GrantClass::Ordinary,
        delegation: mt_authority::Delegation::None,
        footprint,
        region: Some(region),
        coverage: mt_authority::Coverage::Subtree(sub),
        holder: mt_core::Pid(REGION_HOLDER),
        parent: None,
        manager: false,
    };
    let manager = AuthorityContext::unbound(1);
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    {
        let (world, tables, done, pacing) = (
            Arc::clone(&world),
            Arc::clone(&tables),
            Arc::clone(&done),
            Arc::clone(&pacing),
        );
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            let mut ctx = AuthorityContext::unbound(REGION_HOLDER);
            for n in 1..=BORROWS as i64 {
                heap.safepoint(&mut [&mut roots]);
                {
                    // J.6: the acceptance inside the round, with the world stopped.
                    let _stop = heap.stop_world(&mut [&mut roots]);
                    let mut requests = vec![request.clone()];
                    let mut t = tables.write();
                    t.reserve_grants(&requests);
                    t.install_grants(&manager, &mut requests, &[REGION_LEASE])
                        .expect("the borrow is accepted");
                }
                ctx.flush();
                ctx.leases = vec![REGION_LEASE];
                if n % 2 == 1 {
                    // A borrower's writes stay versioned outside its attempts (J.6).
                    heap.safepoint(&mut [&mut roots]);
                    region_write(None, &tables, &mut ctx, &heap, roots[0], 0, int(n));
                    heap.safepoint(&mut [&mut roots]);
                    region_write(None, &tables, &mut ctx, &heap, roots[0], 1, int(-n));
                } else {
                    // ... and inside its own: redo entries its commit publishes under its lease.
                    let mut a = attempt(&world);
                    loop {
                        poll(&mut heap, &mut roots, &mut a);
                        region_write(Some(&mut a), &tables, &mut ctx, &heap, roots[0], 0, int(n));
                        poll(&mut heap, &mut roots, &mut a);
                        region_write(Some(&mut a), &tables, &mut ctx, &heap, roots[0], 1, int(-n));
                        let entries: Vec<(Location, bool)> = a
                            .redo
                            .entries()
                            .iter()
                            .map(|e| (e.location, e.unit().is_some()))
                            .collect();
                        assert!(
                            mt_authority::shared_writes_admitted(&tables, &ctx, &heap, entries),
                            "the holder's writes stay admitted under its lease (D.5 step 1)"
                        );
                        match tx(&mut a).commit(&tables, &heap) {
                            Ok(_) => break,
                            Err(ModeFault::Conflict(_)) => retry(&world, &mut a),
                            Err(fault) => panic!("the holder's commit: {fault:?}"),
                        }
                    }
                    tally.commits += 1;
                }
                heap.safepoint(&mut [&mut roots]);
                // The return: no stop and no version change (J.6).
                assert!(tables.write().remove_grant(REGION_LEASE).is_some());
                ctx.leases.clear();
                ctx.flush();
                tally.borrows += 1;
                let progress = pacing.progress.load(Ordering::SeqCst);
                pacing.borrows.fetch_add(1, Ordering::SeqCst);
                for _ in 0..PACING_POLLS {
                    if pacing.progress.load(Ordering::SeqCst) >= progress + 2 {
                        break;
                    }
                    heap.safepoint(&mut [&mut roots]);
                    std::thread::yield_now();
                }
            }
            done.store(true, Ordering::SeqCst);
            tally
        }));
    }
    {
        // The ticker: transactions z += 1 on a storage of its own (roots[1]).
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            while !done.load(Ordering::SeqCst) {
                let mut a = attempt(&world);
                loop {
                    poll(&mut heap, &mut roots, &mut a);
                    let outcome = (|| -> Result<(), ModeFault> {
                        let z = small(tx(&mut a).read(&tables, &heap, cell(roots[1], 0))?);
                        tx(&mut a).write(&heap, cell(roots[1], 0), int(z + 1))?;
                        tx(&mut a).commit(&tables, &heap).map(drop)
                    })();
                    match outcome {
                        Ok(()) => break,
                        Err(ModeFault::Conflict(_)) => retry(&world, &mut a),
                        Err(fault) => panic!("the ticker: {fault:?}"),
                    }
                }
            }
            tally.commits = 0;
            tally
        }));
    }
    for reader in 0..6u64 {
        let (world, tables, done, pacing) = (
            Arc::clone(&world),
            Arc::clone(&tables),
            Arc::clone(&done),
            Arc::clone(&pacing),
        );
        bodies.push(Box::new(move |mut heap: Heap, mut roots: RootSet| {
            let mut tally = Tally::default();
            let mut ctx = AuthorityContext::unbound(10 + reader);
            let mut attempts = 0u64;
            while !done.load(Ordering::SeqCst) || tally.views == 0 {
                let mut a = attempt(&world);
                loop {
                    attempts += 1;
                    let outcome = (|| -> Result<bool, AccessFault> {
                        region_poll(&mut heap, &mut roots, &mut a, &mut ctx);
                        let x = small(region_read(&mut a, &tables, &mut ctx, &heap, roots[0], 0)?);
                        if attempts.is_multiple_of(4) {
                            let seen = pacing.borrows.load(Ordering::SeqCst);
                            for _ in 0..PACING_POLLS {
                                if pacing.borrows.load(Ordering::SeqCst) != seen
                                    || done.load(Ordering::SeqCst)
                                {
                                    break;
                                }
                                region_poll(&mut heap, &mut roots, &mut a, &mut ctx);
                                std::thread::yield_now();
                            }
                        }
                        region_poll(&mut heap, &mut roots, &mut a, &mut ctx);
                        let y = small(region_read(&mut a, &tables, &mut ctx, &heap, roots[0], 1)?);
                        tally.views += 1;
                        if x + y != 0 {
                            tally.violations += 1;
                        }
                        region_poll(&mut heap, &mut roots, &mut a, &mut ctx);
                        tx(&mut a)
                            .commit(&tables, &heap)
                            .map_err(|fault| match fault {
                                ModeFault::Conflict(c) => AccessFault::Conflict(c),
                                other => panic!("a reader's commit: {other:?}"),
                            })?;
                        Ok(true)
                    })();
                    match outcome {
                        Ok(_) => {
                            tally.commits += 1;
                            pacing.progress.fetch_add(1, Ordering::SeqCst);
                            break;
                        }
                        Err(AccessFault::Suspended) => {
                            tally.suspended += 1;
                            tx(&mut a).discard();
                            break;
                        }
                        Err(AccessFault::Conflict(_)) => {
                            tally.retries += 1;
                            pacing.progress.fetch_add(1, Ordering::SeqCst);
                            retry(&world, &mut a);
                        }
                        Err(fault) => panic!("a reader's access: {fault:?}"),
                    }
                }
            }
            tally
        }));
    }
    let rooted = [session.pinned(x_pin), session.pinned(z_pin)];
    let total = Tally::sum(&run_threads(&mut session, &rooted, bodies));
    let object = session.pinned(x_pin);
    let pair = (
        small(
            cells::plain_read(&tables, &session.heap, Location::Slot { object, slot: 0 }).unwrap(),
        ),
        small(
            cells::plain_read(&tables, &session.heap, Location::Slot { object, slot: 1 }).unwrap(),
        ),
    );
    (total, pair)
}

#[test]
fn read_only_attempts_see_an_exclusive_region_borrow_that_writes_both_slots_whole() {
    // ADR-019 D.3's second grant case (J.3, J.6): no live attempt sees a borrow of a shared
    // region's subregion in part. A stripe has no `Granted` state; instead the borrow suspends
    // every reader's access while it lives — accepted inside the round that flushed the readers'
    // cached verdicts — and the borrower's writes, ordinary or committed, are versioned, so an
    // attempt that read `x` before a borrow and reads `y` after it finds `y` past its read
    // version, extends and fails its revalidation of `x`.
    let (total, pair) = region_borrows();
    assert_eq!(
        total.violations, 0,
        "an attempt saw a region borrow in part: {total:?}"
    );
    assert_eq!(total.borrows, BORROWS);
    assert!(total.views > 0, "{total:?}");
    assert!(
        total.suspended > 0,
        "the borrows suspended the readers' accesses while they lived: {total:?}"
    );
    assert!(
        total.retries > 0,
        "attempts that straddled a borrow were doomed by the borrower's writes: {total:?}"
    );
    let n = BORROWS as i64;
    assert_eq!(pair, (n, -n));
}

/// The executor-level workload of D.3's third grant case (ADR-019 J.6): a future writes an object
/// of a shared region — its `Verdict::Shared` cached — and waits in a polling loop, queued or
/// running, with the verdict still cached; the manager then lends the whole region exclusively to
/// a structured child, whose acceptance is the round that flushes every cache; released, the
/// future writes again, and that write must be suspended (`AccessSuspended`) while the child
/// holds. Answers `{ the future's result (1 suspended, 0 written). the object's slot }`.
const PARKED_ACROSS_THE_GRANT: &str = "| shared object flags waiter | \
     shared := SharedRegion create. \
     object := shared allocateDuring: [ Array with: 0 ]. \
     flags := SharedStorage size: 3 initial: 0. \
     waiter := [ | answer | object at: 1 put: 1. flags at: 1 put: 1. \
         [ (flags at: 2) = 0 ] whileTrue: [ Processor yield ]. \
         answer := [ object at: 1 put: 2. 0 ] on: AccessSuspended do: [ :e | e return: 1 ]. \
         flags at: 3 put: 1. answer ] future. \
     [ (flags at: 1) = 0 ] whileTrue: [ Processor yield ]. \
     TaskScope run: [ :scope | \
         scope \
             fork: [ flags at: 2 put: 1. \
                 [ (flags at: 3) = 0 ] whileTrue: [ Processor yield ]. #held ] \
             under: (BorrowRequest exclusive: shared control wholeRegionFootprint). \
         scope join ]. \
     Array with: waiter value with: (object at: 1)";

#[test]
fn executor_a_process_with_a_cached_shared_verdict_meets_the_grant_at_its_next_write() {
    // ADR-019 D.3's third grant case (J.6) through the executor: a process that cached a shared
    // region's verdict before an exclusive borrow of the region was accepted — queued under the
    // reference executor, queued or running on another worker under the parallel one — writes
    // after the acceptance: suspended, the object unchanged; under three seeds of the reference
    // executor and the parallel executor.
    for executors in EXECUTORS {
        let mut s = ExecSession::open(executors);
        let seen = s.ints(PARKED_ACROSS_THE_GRANT);
        assert_eq!(
            seen,
            [1, 1],
            "{executors:?}: the write under the cached verdict was suspended"
        );
    }
}

/// The executor-level isolation workload over two objects of a shared region (ADR-019 J.5, D.2,
/// D.5; F-34.3-227's shape): `writers` processes commit increasing values into the first slot of
/// two region objects by one `Transaction atomic:`, `readers` read them ordinarily; answers `{ torn
/// pairs. first. second }`.
fn region_isolation_workload(writers: u64, readers: u64, commits: u64, reads: u64) -> String {
    format!(
        "| shared first second go writers readers torn | \
         shared := SharedRegion create. \
         first := shared allocateDuring: [ Array with: 0 ]. \
         second := shared allocateDuring: [ Array with: 0 ]. \
         go := SharedStorage size: 1 initial: 0. \
         writers := (1 to: {writers}) collect: [ :w | \
             [ [ (go at: 1) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {commits} do: [ :k | Transaction atomic: [ | next | \
                   next := (first at: 1) + 1. first at: 1 put: next. second at: 1 put: next ] ]. \
               0 ] future ]. \
         readers := (1 to: {readers}) collect: [ :r | \
             [ | var count | count := 0. \
               [ (go at: 1) = 0 ] whileTrue: [ Processor yield ]. \
               1 to: {reads} do: [ :k | | a b | \
                   a := first at: 1. b := second at: 1. \
                   b < a ifTrue: [ count := count + 1 ] ]. \
               count ] future ]. \
         go at: 1 put: 1. \
         writers do: [ :each | each value ]. \
         torn := readers inject: 0 into: [ :sum :each | sum + each value ]. \
         Array with: torn with: (first at: 1) with: (second at: 1)"
    )
}

#[test]
fn executor_readers_never_see_a_partial_commit_of_a_shared_region() {
    // §3.4, ADR-019 J.3, J.5, D.2, D.5 through the executor (WS-A9.4): the isolation workload over
    // two objects of a shared region — the barrier sends their slots to the mode through the third
    // cache set, the writers' attempts to `Tx` — under three seeds of the reference executor and
    // the parallel executor: no pair is seen in part, every commit lands once, and the writers
    // conflicted and retried.
    let (writers, commits) = (4, scaled(20));
    let mut retries = 0;
    for executors in EXECUTORS {
        let mut s = ExecSession::open(executors);
        let mark = s.attempt_mark();
        let seen = s.ints(&region_isolation_workload(writers, 4, commits, scaled(200)));
        let attempts = s.attempts_since(mark);
        assert_eq!(seen[0], 0, "{executors:?}: a reader saw a commit in part");
        let total = (writers * commits) as i64;
        assert_eq!((seen[1], seen[2]), (total, total), "{executors:?}");
        assert!(attempts >= writers * commits, "{executors:?}");
        retries += attempts - writers * commits;
    }
    assert!(retries > 0, "the writers conflicted and retried");
}

#[test]
fn executor_shared_region_attempts_keep_isolation_under_collector_stress() {
    // The shared region's isolation workload and the grant case, smaller, with the collector
    // moving everything under the live attempts: at every allocation under the reference executor,
    // at every seventh of each worker under the parallel one. A stripe's read-set entry holds no
    // oop; the region's objects move and keep their identity hashes, so their stripes (ADR-019
    // D.1, M).
    for executors in [Executors::Reference(4), Executors::Parallel(4)] {
        let mut s = ExecSession::open(executors);
        match executors {
            Executors::Reference(_) => s.heap.set_gc_stress(true),
            Executors::Parallel(_) => s.heap.set_gc_stress_every(7),
        }
        let isolation = s.ints(&region_isolation_workload(3, 2, 5, 20));
        assert_eq!(isolation, [0, 15, 15], "{executors:?}");
        assert_eq!(s.ints(PARKED_ACROSS_THE_GRANT), [1, 1], "{executors:?}");
        s.heap.set_gc_stress(false);
        s.heap.set_gc_stress_every(0);
    }
}

/// The transfers each writer commits in each shared-region layout's run (three layouts).
const SHARED_REGION_TRANSFERS: u64 = scaled(1_000);

/// The seeds of each shared-region layout's step-interleaved runs (three layouts).
const SHARED_REGION_SEEDS: std::ops::RangeInclusive<u64> = 1..=scaled(16);

#[test]
fn readers_never_see_a_partial_commit_of_a_shared_region() {
    // §3.4, §4.14.5 (ADR-019 D.2, D.5, J.3; WS-A9.4): the isolation stress with `x` and `y` slots
    // of shared regions' objects, and mixes with a region-0 slot and a cell — a shared region's
    // slot is a shared location under its stripe, whatever region tag its object carries.
    for (x, y) in SHARED_REGION_PAIRS {
        isolation(Layout::Kinds(x, y), SHARED_REGION_TRANSFERS);
    }
}

#[test]
fn live_attempts_never_see_an_inconsistent_snapshot_of_a_shared_region() {
    // §16.3, §4.14.5 (ADR-019 B.9, D.3, J.3; WS-A9.4): the opacity stress over shared regions'
    // slots and mixes, a collector moving their objects under the live attempts.
    for (x, y) in SHARED_REGION_PAIRS {
        opacity(Layout::Kinds(x, y), SHARED_REGION_TRANSFERS);
    }
}

#[test]
fn step_interleaved_readers_never_see_a_partial_commit_of_a_shared_region() {
    // The reference executor's discipline over shared regions' slots and mixes (WS-A9.4).
    for (x, y) in SHARED_REGION_PAIRS {
        step_interleaved_isolation(Layout::Kinds(x, y), SHARED_REGION_SEEDS);
    }
}

#[test]
fn step_interleaved_live_attempts_never_see_an_inconsistent_snapshot_of_a_shared_region() {
    // The reference executor's discipline over shared regions' slots and mixes (WS-A9.4).
    for (x, y) in SHARED_REGION_PAIRS {
        step_interleaved_opacity(Layout::Kinds(x, y), SHARED_REGION_SEEDS);
    }
}
