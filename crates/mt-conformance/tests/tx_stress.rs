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
//! retries happened. The legs over stripes and `var` bindings are WS-T2.2's, the shared-region
//! grant cases WS-A9.4's.
//!
//! The matrix has no row for these (they are exit tests, not §34.3 bullets), so they carry no
//! `// conforms:` comment.

mod tm_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use mt_authority::shared::{self as cells, Orec};
use mt_authority::{ModeFault, SharedTables};
use mt_conformance::Xorshift64Star;
use mt_core::Oop;
use mt_core::layout::shared_storage_object as so;
use mt_heap::{Heap, RootSet, Roots};
use mt_interp::World;
use mt_process::attempt::Attempt;
use tm_support::{
    AttemptRoots, Body, ExecSession, Executors, Session, any_held, attempt, cell, int, orec, poll,
    retry, run_threads, scaled, small, tx,
};

/// The two cells that keep `x + y = 0`.
const X: usize = 0;
const Y: usize = 1;

/// The lease slot an exclusive grant writes into the orecs (any value: these grants have no
/// lease record).
const LEASE: u32 = 1;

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
    tables: &SharedTables,
    d: i64,
    tally: &mut Tally,
) -> Result<(), ModeFault> {
    poll(heap, roots, a);
    let x = small(tx(a).read(tables, heap, cell(roots[0], X))?);
    poll(heap, roots, a);
    let y = small(tx(a).read(tables, heap, cell(roots[0], Y))?);
    tally.views += 1;
    if x + y != 0 {
        tally.violations += 1;
    }
    poll(heap, roots, a);
    tx(a).write(heap, cell(roots[0], X), int(x + d))?;
    poll(heap, roots, a);
    tx(a).write(heap, cell(roots[0], Y), int(y - d))?;
    poll(heap, roots, a);
    tx(a).commit(tables, heap).map(drop)
}

/// A transactional writer: `rounds` committed transfers of `d`, each retried until it commits.
fn transfers(
    mut heap: Heap,
    mut roots: RootSet,
    world: &World,
    tables: &SharedTables,
    rounds: u64,
    d: i64,
) -> Tally {
    let mut tally = Tally::default();
    for _ in 0..rounds {
        let mut a = attempt(world);
        loop {
            match transfer_attempt(&mut heap, &mut roots, &mut a, tables, d, &mut tally) {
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

/// An ordinary reader of pairs until `finished`: reads `x` and then `y` with the cell protocol and
/// counts the pair when `x`'s orec is the same `Unlocked` word after `y`'s read — then `x` held its
/// value throughout, and the pair is a state the cells were in.
fn ordinary_pairs(
    mut heap: Heap,
    mut roots: RootSet,
    finished: impl Fn(&Tally) -> bool,
    found: Option<&AtomicBool>,
) -> Tally {
    let mut tally = Tally::default();
    while !finished(&tally) {
        heap.safepoint(&mut [&mut roots]);
        let s = roots[0];
        let before = orec(&heap, s, X);
        if !matches!(before, Orec::Unlocked(_)) {
            continue;
        }
        let x = small(cells::read_cell(&heap, s, X).expect("x reads"));
        let y = small(cells::read_cell(&heap, s, Y).expect("y reads"));
        if orec(&heap, s, X) == before {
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
    tables: &SharedTables,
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
                if cells::has_grants(&heap, roots[0]) {
                    return Ok(false);
                }
                let x = small(tx(&mut a).read(tables, &heap, cell(roots[0], X))?);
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
                if cells::has_grants(&heap, roots[0]) {
                    return Ok(false);
                }
                let y = small(tx(&mut a).read(tables, &heap, cell(roots[0], Y))?);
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
fn final_pair(session: &mut Session, storage: usize) -> (i64, i64) {
    let s = session.pinned(storage);
    let x = small(cells::read_cell(&session.heap, s, X).unwrap());
    let y = small(cells::read_cell(&session.heap, s, Y).unwrap());
    (x, y)
}

const WRITERS: u32 = 8;
const READERS: u32 = 8;
const TRANSFERS: u64 = scaled(4_000);

/// The sum of the transfers `WRITERS` writers of `d = w + 1` commit `TRANSFERS` times each.
fn transferred() -> i64 {
    (1..=i64::from(WRITERS)).sum::<i64>() * TRANSFERS as i64
}

#[test]
fn readers_never_see_a_partial_commit() {
    // §3.4 (ADR-019 D.2, D.5, Q.4): a commit holds every orec it writes before it stores a value
    // and releases them after, and an ordinary reader waits while an orec is held.
    let mut session = Session::open();
    let xy = session.storage(2);
    let (world, tables) = (session.world(), session.tables());
    let done = Arc::new(AtomicU32::new(0));
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    for w in 0..WRITERS {
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |heap, roots| {
            let tally = transfers(heap, roots, &world, &tables, TRANSFERS, i64::from(w) + 1);
            done.fetch_add(1, Ordering::SeqCst);
            tally
        }));
    }
    for _ in 0..READERS {
        let done = Arc::clone(&done);
        bodies.push(Box::new(move |heap, roots| {
            ordinary_pairs(
                heap,
                roots,
                |t| done.load(Ordering::SeqCst) == WRITERS && t.pairs > 0,
                None,
            )
        }));
    }
    let oop = session.pinned(xy);
    let total = Tally::sum(&run_threads(&mut session, &[oop], bodies));
    assert_eq!(total.torn, 0, "torn pairs: {total:?}");
    assert!(total.pairs > 0, "{total:?}");
    assert_eq!(
        total.violations, 0,
        "a writer saw an inconsistent view: {total:?}"
    );
    assert_eq!(total.commits, u64::from(WRITERS) * TRANSFERS);
    assert_eq!(
        final_pair(&mut session, xy),
        (transferred(), -transferred())
    );
}

#[test]
fn the_isolation_harness_finds_torn_pairs_when_a_writer_bypasses_the_orecs() {
    // The negative control (the spike's): one writer stores x := n and y := -n without taking
    // the orecs, so readers between its two stores see a torn pair at an unchanged version.
    let mut session = Session::open();
    let xy = session.storage(2);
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
                heap.set_slot_seqcst(roots[0], so::value_slot(X), int(n));
                heap.set_slot_seqcst(roots[0], so::value_slot(Y), int(-n));
            }
            stopped.store(true, Ordering::SeqCst);
            Tally::default()
        }));
    }
    for _ in 0..READERS {
        let (found, stopped) = (Arc::clone(&found), Arc::clone(&stopped));
        bodies.push(Box::new(move |heap, roots| {
            ordinary_pairs(
                heap,
                roots,
                |_| stopped.load(Ordering::SeqCst),
                Some(&found),
            )
        }));
    }
    let oop = session.pinned(xy);
    let total = Tally::sum(&run_threads(&mut session, &[oop], bodies));
    assert!(
        total.torn > 0,
        "the harness must see a write that bypasses the orecs: {total:?}"
    );
}

#[test]
fn live_attempts_never_see_an_inconsistent_snapshot() {
    // Opacity (§16.3; ADR-019 B.9, D.3): every shared read is validated against rv when it is
    // made and rv is extended only after the whole read set revalidates, so a live attempt never
    // runs on a view no serialization explains. A collector moves the storage under the live
    // attempts, whose logs hold it (ADR-019 M).
    let mut session = Session::open();
    let xy = session.storage(2);
    let (world, tables) = (session.world(), session.tables());
    let done = Arc::new(AtomicU32::new(0));
    let mut bodies: Vec<Body<Tally>> = Vec::new();
    for w in 0..WRITERS {
        let (world, tables, done) = (Arc::clone(&world), Arc::clone(&tables), Arc::clone(&done));
        bodies.push(Box::new(move |heap, roots| {
            let tally = transfers(heap, roots, &world, &tables, TRANSFERS, i64::from(w) + 1);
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
                &tables,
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
    let oop = session.pinned(xy);
    let total = Tally::sum(&run_threads(&mut session, &[oop], bodies));
    assert_eq!(
        total.violations, 0,
        "a live attempt saw x + y ≠ 0: {total:?}"
    );
    assert!(total.views > u64::from(WRITERS) * TRANSFERS, "{total:?}");
    assert!(
        total.commits > u64::from(WRITERS) * TRANSFERS,
        "readers committed: {total:?}"
    );
    assert!(total.collections > 0, "{total:?}");
    assert_eq!(
        final_pair(&mut session, xy),
        (transferred(), -transferred())
    );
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
    let xy = session.storage(2);
    let z = session.storage(1);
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
                &tables,
                || done.load(Ordering::SeqCst),
                Some(&pacing),
            )
        }));
    }
    let (xy_oop, z_oop) = (session.pinned(xy), session.pinned(z));
    let total = Tally::sum(&run_threads(&mut session, &[xy_oop, z_oop], bodies));
    (total, final_pair(&mut session, xy))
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

/// What a step reaches.
struct Ctx<'a> {
    heap: &'a Heap,
    tables: &'a SharedTables,
    world: &'a World,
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
                    0 => tx(a).read(tables, heap, cell(xy, X)).map(|v| *x = small(v)),
                    1 => tx(a).read(tables, heap, cell(xy, Y)).map(|v| *y = small(v)),
                    2 => tx(a).write(heap, cell(xy, X), int(*x + *d)),
                    3 => tx(a).write(heap, cell(xy, Y), int(*y - *d)),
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
                if *phase < 2 && cells::has_grants(heap, xy) {
                    // AccessSuspended inside the attempt: it aborts, and the reader starts over.
                    c.tally.suspended += 1;
                    tx(a).discard();
                    *a = attempt(world);
                    *phase = 0;
                    return;
                }
                let outcome = match *phase {
                    0 => tx(a).read(tables, heap, cell(xy, X)).map(|v| *x = small(v)),
                    1 => tx(a).read(tables, heap, cell(xy, Y)).map(|v| {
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
                    *before = orec(heap, xy, X);
                    *x = small(cells::read_cell(heap, xy, X).unwrap());
                    *phase = 1;
                }
                1 => {
                    *y = small(cells::read_cell(heap, xy, Y).unwrap());
                    *phase = 2;
                }
                _ => {
                    if matches!(*before, Orec::Unlocked(_)) && orec(heap, xy, X) == *before {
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
                    heap.set_slot_seqcst(xy, so::value_slot(X), int(*n));
                    *phase = 1;
                } else {
                    heap.set_slot_seqcst(xy, so::value_slot(Y), int(-*n));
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
/// lent, as the reference executor collects between steps. `xy` and `z` are pinned storages.
fn interleave(
    session: &mut Session,
    seed: u64,
    procs: &mut [Proc],
    (xy, z): (usize, usize),
    collect_every: Option<u64>,
) -> Tally {
    let (tables, world) = (session.tables(), session.world());
    // Each run starts from x = y = 0, by ordinary writes.
    for i in [X, Y] {
        cells::write_cell(&session.heap, session.pinned(xy), i, int(0)).unwrap();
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
        let (xy_oop, z_oop) = (session.pinned(xy), session.pinned(z));
        procs[next].step(&mut Ctx {
            heap: &session.heap,
            tables: &tables,
            world: &world,
            xy: xy_oop,
            z: z_oop,
            tally: &mut tally,
        });
        for storage in [xy_oop, z_oop] {
            assert!(
                !any_held(&session.heap, storage),
                "seed {seed}, step {steps}: an orec is held between steps"
            );
        }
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

#[test]
fn step_interleaved_readers_never_see_a_partial_commit() {
    // The reference executor's discipline: a commit is one step, so an ordinary reader's every
    // read lies before or after it; with a writer that bypasses the orecs a reader between its two
    // stores sees a torn pair (the negative control), which the harness must find.
    let mut session = Session::open();
    let (xy, z) = (session.storage(2), session.storage(1));
    let world = session.world();
    let (mut total, mut control) = (Tally::default(), Tally::default());
    for seed in SEEDS {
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
            interleave(&mut session, seed, &mut procs, (xy, z), None),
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
            interleave(&mut session, seed, &mut procs, (xy, z), None),
        ]);
    }
    assert_eq!(total.torn, 0, "{total:?}");
    assert_eq!(total.violations, 0, "{total:?}");
    assert!(
        total.pairs > 0 && total.retries > 0,
        "conflicts arose: {total:?}"
    );
    assert!(
        control.torn > 0,
        "the control must find torn pairs: {control:?}"
    );
}

#[test]
fn step_interleaved_live_attempts_never_see_an_inconsistent_snapshot() {
    // Opacity under the reference executor's discipline, conflicts arising from the seeded
    // interleaving (ADR-019 E.1), with collections between steps moving the storage under the
    // live attempts.
    let mut session = Session::open();
    let (xy, z) = (session.storage(2), session.storage(1));
    let world = session.world();
    let mut total = Tally::default();
    for seed in SEEDS {
        let mut procs = vec![
            Proc::writer(&world, 1, 15),
            Proc::writer(&world, 2, 15),
            Proc::writer(&world, 3, 15),
            Proc::reader(&world, 15),
            Proc::reader(&world, 15),
            Proc::reader(&world, 15),
        ];
        let collect = seed.is_multiple_of(8).then_some(97);
        let tally = interleave(&mut session, seed, &mut procs, (xy, z), collect);
        total = Tally::sum(&[total, tally]);
        let s = session.pinned(xy);
        let (x, y) = (
            small(cells::read_cell(&session.heap, s, X).unwrap()),
            small(cells::read_cell(&session.heap, s, Y).unwrap()),
        );
        assert_eq!((x, y), (90, -90), "seed {seed}: every transfer landed once");
    }
    assert_eq!(total.violations, 0, "{total:?}");
    assert!(
        total.views > 0 && total.retries > 0,
        "conflicts arose: {total:?}"
    );
    assert!(total.collections > 0, "{total:?}");
}

#[test]
fn step_interleaved_read_only_attempts_see_an_exclusive_borrow_whole() {
    // ADR-019 D.3's grant case under the reference executor's discipline: with the amended
    // return no read-only attempt accepts a borrow in part; with M4's Unlocked(saved + 1) —
    // at or below a read version the ticker's commits carried past the cells — one does: it read
    // x before the borrow and y after it, both at versions within rv, and never revalidated.
    let mut session = Session::open();
    let (xy, z) = (session.storage(2), session.storage(1));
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
            let tally = interleave(&mut session, seed, &mut procs, (xy, z), None);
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
    format!(
        "| cells writers readers torn | \
         cells := SharedStorage size: 3 initial: 0. \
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
    format!(
        "| cells writers readers var violations | \
         cells := SharedStorage size: 3 initial: 0. \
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
