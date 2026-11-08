//! The Rust harness of restricted Level 0's rows that are not rows (ADR-022 K.3, D.1, D.7, I, H10;
//! slice WS-L1.1): the attempt table and its shells under collections — a shell in its slot
//! (issued, preempted, done) traced with its owner, a running shell traced by the worker that runs
//! it and lent at a world stop, the result a done slot keeps forwarded, every root of the table
//! dropped once the slot is freed —, the hand-back cycle under the heap's stress mode (a collection
//! at every allocation), the deferred reference's encoding and its passage through a collection
//! untouched (D.1, D.7: not an object), and a running attempt stopped by its owner's drop request
//! (H10 step 6), whose shell comes back dropped and whose chunks are discarded with nothing left
//! for the collector to clear (ADR-019 B.7's check). Since slice WS-L1.2 a held shell too (F.4):
//! its kept result forwarded in its slot through collections until the hold's token claims it.
//!
//! `MANYTALK_GC_STRESS=N` (any value) makes every test collect at every allocation where a test
//! allocates in a loop, as `manytalk test` does under the variable.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mt_authority::{AuthorityContext, RegionId, SubdivisionId};
use mt_core::{AttemptId, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{ATTN_SAFEPOINT, AllocRequest, Heap, HeapConfig, Roots, SharedHeap};
use mt_process::{DropCause, Level0Ref, Level0State, Level0Table, Process, ProcessKind};

const W0: WorkerId = WorkerId(0);

fn heap(workers: u32) -> Heap {
    Heap::new(HeapConfig {
        initial_words: 1 << 14,
        max_words: 1 << 18,
        workers,
        ..HeapConfig::default()
    })
}

fn int(v: i64) -> Oop {
    Oop::small_integer(v).expect("a SmallInteger")
}

fn process(pid: u64) -> Process {
    Process::new(
        pid,
        Oop::NULL,
        AuthorityContext::new(pid, RegionId(1), SubdivisionId(3)),
    )
}

fn shell(owner: u64, slot: u8) -> Box<Process> {
    let mut p = process(owner);
    p.kind = ProcessKind::Shell { owner, slot };
    Box::new(p)
}

/// Several root holders lent as one (the heap's own `Several` is the crate's).
struct Lent<'a, 'b>(&'a mut [&'b mut dyn Roots]);

impl Roots for Lent<'_, '_> {
    fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visitor);
        }
    }
}

/// A two-slot object whose first slot holds `marker`, allocated with `roots` lent.
fn object(heap: &mut Heap, roots: &mut [&mut dyn Roots], marker: i64) -> Oop {
    let request = AllocRequest::new(
        ClassIndex::new(1).expect("a class index"),
        Format::Pointers,
        2,
    )
    .with_tag(Tag(3));
    let worker = heap.worker();
    let oop = heap
        .alloc(worker, &mut Lent(roots), request)
        .expect("an object");
    heap.set_slot(oop, 0, int(marker));
    heap.set_slot(oop, 1, int(0));
    oop
}

fn stress() -> bool {
    std::env::var_os("MANYTALK_GC_STRESS").is_some()
}

#[test]
fn the_deferred_reference_encodes_its_slot_and_generation_and_no_collection_touches_it() {
    // D.1: `(generation << 11) | (slot << 3) | TAG_DEFERRED`, the generation's low 53 bits; not a
    // reference, no immediate. D.7: the collector passes it through as it passes a Character.
    for (slot, generation) in [(0u8, 1u64), (7, 2), (255, 1 << 40), (3, (1 << 53) - 1)] {
        let d = Oop::deferred(slot, generation);
        assert!(d.is_deferred() && !d.is_reference() && !d.is_immediate());
        assert_eq!(d.deferred_slot(), Some(slot));
        assert_eq!(d.deferred_generation(), Some(generation));
        assert_eq!(d.kind(), mt_core::OopKind::Deferred);
    }
    assert_eq!(
        Oop::deferred(1, 1 << 53).deferred_generation(),
        Some(0),
        "the low 53 bits"
    );
    let mut heap = heap(1);
    let mut owner = process(1);
    let d = Oop::deferred(2, 9);
    owner.stack.extend([d, int(5)]);
    let kept = {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        object(&mut heap, &mut roots, 11)
    };
    owner.stack.push(kept);
    let mut roots: [&mut dyn Roots; 1] = [&mut owner];
    heap.collect(&mut roots);
    assert_eq!(owner.stack[0], d, "untouched by the collection");
    assert_eq!(
        heap.slot(owner.stack[2], 0),
        int(11),
        "the object moved, intact"
    );
}

#[test]
fn shells_in_their_slots_are_traced_with_their_owner_and_a_running_one_with_its_worker() {
    // D.7, I: an issued, a preempted and a done slot's shell are the owner's roots (through
    // `Process.level0`); a running shell is its worker's, lent with its process; the done slot's
    // result and every snapshot are forwarded; a freed slot keeps no oop.
    let mut heap = heap(1);
    let mut owner = process(1);
    let table = Arc::new(Level0Table::new(1));
    owner.level0 = Some(Arc::clone(&table));
    let alloc = |heap: &mut Heap, owner: &mut Process, marker| {
        let mut roots: [&mut dyn Roots; 1] = [owner];
        object(heap, &mut roots, marker)
    };
    // Slot 0: issued, its shell's stack holding an object, its snapshot another.
    let a = alloc(&mut heap, &mut owner, 100);
    let t = alloc(&mut heap, &mut owner, 101);
    let mut s0 = shell(1, 0);
    s0.stack.push(a);
    let r0 = table.issue(0, s0, |issue| issue.temps.push(t));
    // Slot 1: claimed and preempted with an object on its stack.
    let b = alloc(&mut heap, &mut owner, 200);
    let r1 = table.issue(1, shell(1, 1), |_| {});
    let mut running = table.claim(r1, false).expect("claimed");
    running.stack.push(b);
    table.hand_back(r1, running, Level0State::Preempted);
    // Slot 2: done with an object as its result.
    let c = alloc(&mut heap, &mut owner, 300);
    let r2 = table.issue(2, shell(1, 2), |_| {});
    let claimed = table.claim(r2, false).expect("claimed");
    assert!(!table.complete(r2, claimed, c));
    // Slot 3: running, its shell out of the slot and lent by its worker.
    let d = alloc(&mut heap, &mut owner, 400);
    let r3 = table.issue(3, shell(1, 3), |_| {});
    let mut out = table.claim(r3, false).expect("claimed");
    out.stack.push(d);
    owner.stack.clear();
    for _ in 0..3 {
        let mut roots: [&mut dyn Roots; 2] = [&mut owner, &mut *out];
        heap.collect(&mut roots);
    }
    assert_eq!(
        heap.slot(out.stack[0], 0),
        int(400),
        "the running shell, its worker's"
    );
    table.hand_back(r3, out, Level0State::Preempted);
    // Only the owner now: every shell is in its slot.
    {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        heap.collect(&mut roots);
    }
    let s0 = table.claim(r0, false).expect("issued: claimable");
    assert_eq!(heap.slot(s0.stack[0], 0), int(100));
    table.with_issue(0, |issue| {
        assert_eq!(heap.slot(issue.temps[0], 0), int(101))
    });
    let s1 = table.claim(r1, false).expect("preempted: claimable");
    assert_eq!(heap.slot(s1.stack[0], 0), int(200));
    let result = table.resolve(2).expect("done");
    assert_eq!(heap.slot(result, 0), int(300), "the result forwarded");
    let s3 = table.claim(r3, false).expect("preempted again");
    assert_eq!(heap.slot(s3.stack[0], 0), int(400));
    // Done and dropped; every slot freed: the table keeps no oop.
    assert!(!table.complete(r0, s0, int(1)));
    assert!(!table.drop_attempt(r1, s1, DropCause::Guard));
    assert!(!table.complete(r3, s3, int(3)));
    table.resolve(0);
    table.resolve(3);
    for slot in 0..4 {
        assert!(table.free(slot), "slot {slot}");
    }
    let mut oops = 0;
    table.trace(&mut |oop: &mut Oop| {
        if oop.is_reference() {
            oops += 1;
        }
    });
    assert_eq!(oops, 0, "a free slot keeps no oop");
}

#[test]
fn a_running_shell_is_lent_by_its_worker_at_a_world_stop() {
    // I, D.7 (H10): a helper worker running a shell acknowledges a world stop at its safepoint and
    // lends the shell as its running process; the leader collects; the shell's objects moved and
    // whole, the helper hands it back.
    let shared = SharedHeap::new(HeapConfig {
        initial_words: 1 << 14,
        max_words: 1 << 18,
        workers: 2,
        ..HeapConfig::default()
    });
    let mut leader = shared.attach(W0);
    let mut owner = process(1);
    let table = Arc::new(Level0Table::new(1));
    owner.level0 = Some(Arc::clone(&table));
    let marker = {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        object(&mut leader, &mut roots, 77)
    };
    let mut s = shell(1, 0);
    s.stack.push(marker);
    let reference = table.issue(0, s, |_| {});
    let done = Arc::new(AtomicBool::new(false));
    let helper = {
        let shared = Arc::clone(&shared);
        let table = Arc::clone(&table);
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut heap = shared.attach(WorkerId(1));
            let mut running = table.claim(reference, false).expect("the helper's claim");
            let mut stops = 0;
            while !done.load(Ordering::SeqCst) {
                if heap.attention() & ATTN_SAFEPOINT != 0 {
                    let mut roots: [&mut dyn Roots; 1] = [&mut *running];
                    heap.safepoint(&mut roots);
                    stops += 1;
                }
                std::hint::spin_loop();
            }
            let value = heap.slot(running.stack[0], 0);
            table.hand_back(reference, running, Level0State::Preempted);
            (stops, value)
        })
    };
    // The helper holds the shell before the stop.
    while table.state(0) != Level0State::Running {
        std::hint::spin_loop();
    }
    owner.stack.clear();
    {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        leader.collect(&mut roots);
    }
    done.store(true, Ordering::SeqCst);
    let (stops, value) = helper.join().expect("the helper ends");
    assert!(stops >= 1, "the helper acknowledged the stop");
    assert_eq!(value, int(77), "the shell's object moved with it");
    assert_eq!(table.state(0), Level0State::Preempted);
}

#[test]
fn the_hand_back_cycle_holds_through_a_collection_at_every_allocation() {
    // H10 steps 1–4 and the owner's resolution under the heap's stress mode: every allocation
    // collects, with the owner's roots and the running shell's lent.
    let mut heap = heap(1);
    heap.set_gc_stress(true);
    let mut owner = process(1);
    let table = Arc::new(Level0Table::new(1));
    owner.level0 = Some(Arc::clone(&table));
    let rounds = if stress() { 200 } else { 60 };
    for round in 0..rounds {
        let slot = (round % 3) as u8;
        let reference = table.issue(slot, shell(1, slot), |issue| {
            issue.temps.push(int(round));
        });
        let mut running = table.claim(reference, false).expect("claimed");
        // The attempt allocates: a collection with the shell lent.
        let made = {
            let mut roots: [&mut dyn Roots; 2] = [&mut owner, &mut *running];
            object(&mut heap, &mut roots, round)
        };
        running.stack.push(made);
        if round % 2 == 0 {
            // Preempted, collected in its slot, resumed.
            table.hand_back(reference, running, Level0State::Preempted);
            let _ = {
                let mut roots: [&mut dyn Roots; 1] = [&mut owner];
                object(&mut heap, &mut roots, -1)
            };
            running = table.claim(reference, false).expect("resumed");
        }
        let result = running.stack.pop().expect("the object");
        running.stack.clear();
        assert!(!table.complete(reference, running, result));
        let _ = {
            let mut roots: [&mut dyn Roots; 1] = [&mut owner];
            object(&mut heap, &mut roots, -2)
        };
        let accepted = table.resolve(slot).expect("done");
        assert_eq!(heap.slot(accepted, 0), int(round), "round {round}");
        assert!(table.free(slot));
    }
    assert_eq!(table.live(), 0);
    heap.set_gc_stress(false);
}

#[test]
fn a_held_shell_keeps_its_result_through_collections_until_its_hold_is_released() {
    // F.4, D.7, I (slice WS-L1.2): an attempt held at `#level0Completed` keeps its result as its
    // shell's operand, the shell handed back `Held` into its slot — the owner's root —, so a
    // collection at every allocation forwards the result there; only the hold's token claims the
    // held attempt (`claim(reference, true)`), an ordinary one never, and the result it then
    // publishes is the moved object.
    let mut heap = heap(1);
    heap.set_gc_stress(true);
    let mut owner = process(1);
    let table = Arc::new(Level0Table::new(1));
    owner.level0 = Some(Arc::clone(&table));
    let rounds = if stress() { 100 } else { 30 };
    for round in 0..rounds {
        let slot = (round % 2) as u8;
        let reference = table.issue(slot, shell(1, slot), |_| {});
        let mut running = table.claim(reference, false).expect("claimed");
        let made = {
            let mut roots: [&mut dyn Roots; 2] = [&mut owner, &mut *running];
            object(&mut heap, &mut roots, round)
        };
        // Held at `#level0Completed`: the result kept on the shell's stack, the shell back.
        running.stack.push(made);
        table.hand_back(reference, running, Level0State::Held);
        assert!(
            table.claim(reference, false).is_none(),
            "an ordinary token never claims Held"
        );
        for k in 0..3 {
            let mut roots: [&mut dyn Roots; 1] = [&mut owner];
            let _ = object(&mut heap, &mut roots, -1 - k);
        }
        // The release: the hold's token claims, the runner publishes the kept result.
        let mut running = table.claim(reference, true).expect("the hold's token");
        let result = running.stack.pop().expect("the kept result");
        running.stack.clear();
        assert!(!table.complete(reference, running, result));
        let accepted = table.resolve(slot).expect("done");
        assert_eq!(heap.slot(accepted, 0), int(round), "round {round}");
        assert!(table.free(slot));
    }
    assert_eq!(table.live(), 0);
    heap.set_gc_stress(false);
}

#[test]
fn a_running_attempt_stops_at_its_owners_drop_request() {
    // H10 step 6, C.8: the owner asks the helper to stop (`request_drop`, sequentially consistent
    // with the helper's poll at its safepoints); the helper empties the shell, discards the chunks
    // and hands the shell back dropped; the collection after it clears no reference into them.
    let shared = SharedHeap::new(HeapConfig {
        initial_words: 1 << 14,
        max_words: 1 << 18,
        workers: 2,
        ..HeapConfig::default()
    });
    let mut owner_heap = shared.attach(W0);
    let mut owner = process(1);
    let table = Arc::new(Level0Table::new(1));
    owner.level0 = Some(Arc::clone(&table));
    let reference = table.issue(0, shell(1, 0), |_| {});
    let attempt = AttemptId(4242);
    let helper = {
        let shared = Arc::clone(&shared);
        let table = Arc::clone(&table);
        std::thread::spawn(move || {
            let mut heap = shared.attach(WorkerId(1));
            let mut running = table.claim(reference, false).expect("claimed");
            heap.begin_level0_attempt(WorkerId(1), attempt);
            // The attempt's own allocations, in its chunks, until the owner asks it to stop.
            let mut made = 0u32;
            let cause = loop {
                if let Some(cause) = table.drop_requested(0) {
                    break cause;
                }
                if heap.attention() & ATTN_SAFEPOINT != 0 {
                    let mut roots: [&mut dyn Roots; 1] = [&mut *running];
                    heap.safepoint(&mut roots);
                }
                if made < 64 {
                    let request = AllocRequest::new(
                        ClassIndex::new(1).expect("a class index"),
                        Format::Pointers,
                        2,
                    )
                    .with_tag(Tag(3));
                    let oop = heap
                        .alloc(WorkerId(1), &mut *running, request)
                        .expect("an object");
                    heap.set_slot(oop, 0, int(1));
                    heap.set_slot(oop, 1, int(2));
                    running.stack.push(oop);
                    made += 1;
                }
                std::hint::spin_loop();
            };
            heap.end_attempt(WorkerId(1), attempt)
                .expect("the label was open");
            running.frames.clear();
            running.stack.clear();
            let discarded = heap.discard_attempt(attempt).expect("closed");
            let waiting = table.drop_attempt(reference, running, cause);
            (cause, discarded, waiting, made)
        })
    };
    while table.state(0) != Level0State::Running {
        std::hint::spin_loop();
    }
    table.request_drop(0, DropCause::Cancelled);
    let (cause, discarded, waiting, made) = helper.join().expect("the helper ends");
    assert_eq!(cause, DropCause::Cancelled);
    assert!(
        made >= 1 || discarded == 0,
        "made {made}, discarded {discarded}"
    );
    assert!(!waiting, "the owner did not park");
    assert_eq!(
        (table.state(0), table.cause(0)),
        (Level0State::Dropped, DropCause::Cancelled)
    );
    let mut roots: [&mut dyn Roots; 1] = [&mut owner];
    owner_heap.collect(&mut roots);
    assert_eq!(
        owner_heap.stats().discarded_refs_cleared,
        0,
        "nothing referred into the discarded chunks"
    );
    assert!(table.free(0));
    let _ = Level0Ref {
        pid: 1,
        slot: 0,
        generation: 1,
    };
}

// Broader Level 0's chain legs (ADR-028 N.3, C.2; slice WS-D9.1 wrote them as skeletons): each test
// is ignored, naming the slice whose code it needs, and records what it asserts; the slice writes
// the body against its API (`AttemptKind::Level0Chain`'s record and its layers, `Tx::read`,
// `Tx::write`, `Tx::release_level0`, the recovery's `replay_undo` and truncation) and removes the
// `ignore`, as the corpus skeletons' skip lines are removed (N.2).

/// N.3: a `Level0Chain` record in `Process.attempt` with three layers open — owned undo entries,
/// shared read entries and redo entries in each, the layers' labels holding fresh objects — is
/// traced with its process (`Process::trace`, ADR-028 I.5) through a full collection: every old
/// value the undo log keeps and every buffered value stays reachable and is forwarded, the labels'
/// objects survive while their layers are open, and once the chain closes and the logs are
/// cleared nothing of it is a root.
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): the chain's record over the layers (B.2, B.3)"]
fn a_chain_record_is_traced_and_collected_with_segments_open() {
    todo!("WS-L2.1: the chain's record traced through a collection with three segments open")
}

/// N.3: a segment's release (`Tx::release_level0` over its range of the record's logs, D.3) under
/// `MANYTALK_GC_STRESS` — a collection at every allocation around it — locks each distinct orec
/// once, validates the reads above `first_write`, writes back in program order and releases every
/// orec at an ordinary version without a tick of the clock; it allocates nothing and reaches no
/// safepoint (the collector never runs inside it), and the released values are the buffered ones.
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): Tx::release_level0 (D.3)"]
fn a_release_holds_under_a_collection_at_every_allocation() {
    todo!("WS-L2.1: a release under the heap's stress mode")
}

/// N.3, C.3: a segment's store into one byte of a byte object logs the byte's 64-bit unit; the
/// recovery's backwards replay (`replay_undo`, allocation-free) restores the whole unit — the
/// stored byte and its seven neighbours as they were before the segment —, and `UndoLog::truncate`
/// leaves the earlier segments' entries, below the layer's mark, untouched.
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): the recovery's replay of a layer's log range (D.4)"]
fn a_recovery_replays_a_byte_objects_unit() {
    todo!("WS-L2.1: a recovery restoring a byte object's unit whole")
}

/// C.2's record-level leg (the review's finding 2), which the corpus cannot reach today: an object
/// of a shared tag in an older layer's label, written from a later layer, goes through `Tx::write`
/// into the redo buffer — `owns_innermost` refuses J.7's in-place shortcut for it —; another
/// process reading it between the two releases sees the older layer's contents, and the later
/// layer's recovery leaves it so.
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): the Level0Chain mode's access over the layers (B.5, C.2)"]
fn a_shared_tag_object_of_an_older_layer_is_written_through_the_redo_buffer() {
    todo!("WS-L2.1: an older layer's shared-tag object written from a later layer")
}

/// The re-check's finding 15 (C.2, D.3 step 2): `r1 := L value. x value: 1. r2 := L value. y value:
/// r2` in one segment — the read set's filter cleared at the chain's first buffered write, so `r2`
/// takes an entry of its own above `first_write` —; another process writes `L` after `r2`'s load
/// and before the release; the release fails at its step 2, the segment is recovered, and `y` is
/// never published from the stale read, as `level0_model` has it.
#[test]
#[ignore = "needs WS-L2.1 (ADR-028 O): first_write and the filter cleared at it (C.2, D.3)"]
fn a_stale_read_after_the_first_buffered_write_fails_the_release() {
    todo!("WS-L2.1: a read after the chain's first buffered write validated at the release")
}
