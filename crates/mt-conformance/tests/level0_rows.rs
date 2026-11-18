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

use std::ops::Range;

use mt_authority::tm::{self, Conflict, Location, Tx};
use mt_authority::{
    AccessMode, AuthorityContext, ModeFault, RegionId, SharedTables, SubdivisionId,
};
use mt_core::layout::IMAGE_SHARED_TAG;
use mt_core::{AttemptId, ClassIndex, Format, Oop, Tag, WorkerId};
use mt_heap::{ATTN_SAFEPOINT, AllocRequest, Heap, HeapConfig, Roots, SharedHeap, Visit};
use mt_interp::transactions::{AttemptAccess, Level0Chain, Mode, replay_undo};
use mt_process::attempt::{ChunkRanges, EntryCheckpoint, Undone};
use mt_process::{Attempt, AttemptKind, FrameRef, Layer};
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
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visit, visitor);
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
    table.trace(Visit::Read, &mut |oop: &mut Oop| {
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

// Broader Level 0's chain legs (ADR-028 N.3, C.2; slice WS-D9.1 wrote them as skeletons, slice
// WS-L2.1 wrote the bodies against its API and removed the `ignore`s): `AttemptKind::Level0Chain`'s
// record and its layers, the `Level0Chain` mode's access (`mt_interp::transactions::Level0Chain`),
// `Tx::release_level0`, the recovery's `replay_undo` and truncation.

/// A chain record of kind `Level0Chain` with no layer yet, its read version sampled (B.3).
fn chain_record(id: u64) -> Box<Attempt> {
    let mut chain = Attempt::new(
        AttemptId(id),
        FrameRef::default(),
        0,
        tm::read_version(),
        0,
        EntryCheckpoint::default(),
    );
    chain.kind = AttemptKind::Level0Chain;
    Box::new(chain)
}

/// Pushes a segment's layer with `label` onto the chain of `process` (B.2: its marks the logs'
/// lengths, the undo log's filter cleared by the push, the read set's by the caller as the issue
/// clears it, C.2).
fn push_segment(process: &mut Process, label: u64) {
    let chain = process.attempt.as_deref_mut().expect("a chain record");
    let marks = chain.entry_marks();
    chain.push_layer(Layer {
        marks,
        label: AttemptId(label),
        chunks: ChunkRanges::new(),
        boundary: FrameRef::default(),
        checkpoint: EntryCheckpoint::default(),
        reserved: Oop::NULL,
        spare: Oop::NULL,
    });
    chain.reads.clear_filter();
}

/// The `Level0Chain` mode's access over `process`'s record (B.5).
fn chain_access(process: &mut Process) -> AttemptAccess<'_, true> {
    <Level0Chain as Mode>::access(&mut process.attempt)
}

/// A region-0 object of `slots` slots — shared storage under the stripes (ADR-019 D.7) —, each
/// slot `int(0)`, allocated with `roots` lent.
fn region0_object(heap: &mut Heap, roots: &mut [&mut dyn Roots], slots: usize) -> Oop {
    let request = AllocRequest::new(
        ClassIndex::new(1).expect("a class index"),
        Format::Pointers,
        slots,
    )
    .with_tag(Tag(IMAGE_SHARED_TAG));
    let worker = heap.worker();
    let oop = heap
        .alloc(worker, &mut Lent(roots), request)
        .expect("an object");
    for slot in 0..slots {
        heap.set_slot(oop, slot, int(0));
    }
    oop
}

/// The redo and read ranges of layer `layer` of `chain` that its release covers (D.3): its redo
/// entries, and its read entries from the chain's first buffered write on.
fn release_ranges(chain: &Attempt, layer: usize) -> (Range<usize>, Range<usize>) {
    let marks = chain.layers[layer].marks;
    let next = chain.layers.get(layer + 1).map(|l| l.marks);
    let redo = marks.redo as usize..next.map_or(chain.redo.len(), |m| m.redo as usize);
    let reads = match chain.chain.first_write {
        Some(first) => {
            (marks.reads as usize).max(first as usize)
                ..next.map_or(chain.reads.len(), |m| m.reads as usize)
        }
        None => 0..0,
    };
    (redo, reads)
}

/// Layer `layer`'s release (D.3) over the record's logs.
fn release(
    tables: &SharedTables,
    heap: &Heap,
    chain: &mut Attempt,
    layer: usize,
) -> Result<usize, ModeFault> {
    let (redo, reads) = release_ranges(chain, layer);
    let Attempt {
        age,
        rv,
        reads: r,
        redo: w,
        ..
    } = chain;
    Tx::new(*age, rv, r, w).release_level0(tables, heap, redo, reads)
}

/// N.3: a `Level0Chain` record in `Process.attempt` with three layers open — owned undo entries,
/// shared read entries and redo entries in each, the layers' labels holding fresh objects — is
/// traced with its process (`Process::trace`, ADR-028 I.5) through a full collection: every old
/// value the undo log keeps and every buffered value stays reachable and is forwarded, the labels'
/// objects survive while their layers are open, and once the chain closes and the logs are
/// cleared nothing of it is a root.
#[test]
fn a_chain_record_is_traced_and_collected_with_segments_open() {
    let mut heap = heap(1);
    let tables = SharedTables::new();
    let worker = heap.worker();
    let mut owner = process(1);
    owner.attempt = Some(chain_record(100));
    let shared = {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        region0_object(&mut heap, &mut roots, 3)
    };
    owner.stack.push(shared);
    for k in 0..3u64 {
        push_segment(&mut owner, 200 + k);
        // An owned store: the object's old contents, a fresh object only the undo log keeps.
        let (target, old) = {
            let mut roots: [&mut dyn Roots; 1] = [&mut owner];
            let target = object(&mut heap, &mut roots, 10 + k as i64);
            let mut roots: [&mut dyn Roots; 2] = [&mut owner, &mut Kept(target)];
            (target, object(&mut heap, &mut roots, 20 + k as i64))
        };
        heap.set_slot(target, 1, old);
        owner.stack.push(target);
        let location = Location::Slot {
            object: target,
            slot: 1,
        };
        chain_access(&mut owner)
            .write_owned(&tables, &heap, location)
            .expect("an owned write logs");
        heap.set_slot(target, 1, int(0));
        // A shared read and a buffered write whose value only the redo buffer keeps.
        let read = Location::Slot {
            object: shared,
            slot: 0,
        };
        assert_eq!(
            chain_access(&mut owner).read_shared(&tables, &heap, read),
            Ok(int(0))
        );
        let value = {
            let mut roots: [&mut dyn Roots; 1] = [&mut owner];
            object(&mut heap, &mut roots, 30 + k as i64)
        };
        let write = Location::Slot {
            object: shared,
            slot: 1 + (k as usize % 2),
        };
        chain_access(&mut owner)
            .write_shared(&tables, &heap, write, value)
            .expect("a buffered write");
        // The layer's label holds a fresh object, open on the worker while the segment runs.
        heap.begin_nested_attempt(worker, AttemptId(200 + k));
        let fresh = {
            let mut roots: [&mut dyn Roots; 1] = [&mut owner];
            object(&mut heap, &mut roots, 40 + k as i64)
        };
        heap.end_attempt(worker, AttemptId(200 + k))
            .expect("closed");
        owner.stack.push(fresh);
    }
    {
        let chain = owner.attempt.as_deref().expect("the chain");
        assert_eq!(chain.layers.len(), 3);
        assert_eq!((chain.undo.len(), chain.redo.len()), (3, 3));
        assert!(
            chain.chain.first_write.is_some(),
            "the first buffered write marked (B.2)"
        );
    }
    let mut roots: [&mut dyn Roots; 1] = [&mut owner];
    heap.collect(&mut roots);
    let chain = owner.attempt.as_deref().expect("the chain");
    for (k, entry) in chain.undo.entries().iter().enumerate() {
        let Undone::Oop(old) = entry.old else {
            panic!("a pointer slot's entry");
        };
        assert_eq!(
            heap.slot(old, 0),
            int(20 + k as i64),
            "the undo log's old value forwarded"
        );
    }
    let mut buffered: Vec<i64> = chain
        .redo
        .entries()
        .iter()
        .map(|entry| heap.slot(entry.value, 0).small_integer_value().unwrap())
        .collect();
    buffered.sort_unstable();
    assert_eq!(buffered, [30, 31, 32], "the buffered values forwarded");
    for k in 0..3 {
        let fresh = owner.stack[2 + 2 * k];
        assert_eq!(
            heap.slot(fresh, 0),
            int(40 + k as i64),
            "a label's object survives"
        );
    }
    // The close (B.3): logs cleared, layers gone; the record holds no oop any more.
    let chain = owner.attempt.as_deref_mut().expect("the chain");
    chain.undo.clear();
    chain.reads.clear();
    chain.redo.clear();
    chain.layers.clear();
    let mut seen = 0;
    chain.trace(&mut |_| seen += 1);
    assert_eq!(seen, 0, "a closed chain's record is no root");
    assert_eq!(heap.stats().discarded_refs_cleared, 0);
}

/// N.3: a segment's release (`Tx::release_level0` over its range of the record's logs, D.3) under
/// `MANYTALK_GC_STRESS` — a collection at every allocation around it — locks each distinct orec
/// once, validates the reads above `first_write`, writes back in program order and releases every
/// orec at an ordinary version without a tick of the clock; it allocates nothing and reaches no
/// safepoint (the collector never runs inside it), and the released values are the buffered ones.
#[test]
fn a_release_holds_under_a_collection_at_every_allocation() {
    let _clock = tm_clock();
    let mut heap = heap(1);
    let tables = SharedTables::new();
    let mut owner = process(1);
    owner.attempt = Some(chain_record(101));
    let shared = {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        region0_object(&mut heap, &mut roots, 4)
    };
    owner.stack.push(shared);
    push_segment(&mut owner, 210);
    let read = Location::Slot {
        object: owner.stack[0],
        slot: 0,
    };
    assert_eq!(
        chain_access(&mut owner).read_shared(&tables, &heap, read),
        Ok(int(0))
    );
    for (slot, value) in [(1, 11), (2, 12), (1, 13)] {
        let location = Location::Slot {
            object: owner.stack[0],
            slot,
        };
        chain_access(&mut owner)
            .write_shared(&tables, &heap, location, int(value))
            .expect("buffered");
    }
    let read_again = Location::Slot {
        object: owner.stack[0],
        slot: 3,
    };
    assert_eq!(
        chain_access(&mut owner).read_shared(&tables, &heap, read_again),
        Ok(int(0))
    );
    // Collections around the release: every allocation of the fillers collects under the stress
    // mode, once otherwise.
    for i in 0..if stress() { 64 } else { 4 } {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        let _ = object(&mut heap, &mut roots, i);
        if stress() || i == 0 {
            let mut roots: [&mut dyn Roots; 1] = [&mut owner];
            heap.collect(&mut roots);
        }
    }
    let shared = owner.stack[0];
    let clock = tm::read_version();
    let chain = owner.attempt.as_deref_mut().expect("the chain");
    assert_eq!(chain.redo.len(), 2, "one entry per location in a segment");
    let released = release(&tables, &heap, chain, 0);
    assert_eq!(released, Ok(2));
    assert_eq!(
        tm::read_version(),
        clock,
        "a release never ticks the clock (D.3 step 4)"
    );
    assert_eq!(
        (heap.slot(shared, 1), heap.slot(shared, 2)),
        (int(13), int(12)),
        "the buffered values written back"
    );
    // Every orec released: an ordinary write of each location goes through at once.
    for slot in 0..4 {
        let location = Location::Slot {
            object: shared,
            slot,
        };
        mt_authority::shared::plain_write(&tables, &heap, location, int(99)).expect("released");
    }
    assert_eq!(heap.stats().discarded_refs_cleared, 0);
}

/// N.3, C.3: a segment's store into one byte of a byte object logs the byte's 64-bit unit; the
/// recovery's backwards replay (`replay_undo`, allocation-free) restores the whole unit — the
/// stored byte and its seven neighbours as they were before the segment —, and `UndoLog::truncate`
/// leaves the earlier segments' entries, below the layer's mark, untouched.
#[test]
fn a_recovery_replays_a_byte_objects_unit() {
    let mut heap = heap(1);
    let tables = SharedTables::new();
    let mut owner = process(1);
    owner.attempt = Some(chain_record(102));
    let bytes = {
        let request = AllocRequest::new(
            ClassIndex::new(1).expect("a class index"),
            Format::Bytes,
            16,
        )
        .with_tag(Tag(3));
        let worker = heap.worker();
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        heap.alloc(worker, &mut Lent(&mut roots), request)
            .expect("a byte object")
    };
    for i in 0..16 {
        heap.set_byte(bytes, i, i as u8);
    }
    let store = |owner: &mut Process, heap: &Heap, index: usize, byte: u8| {
        chain_access(owner)
            .write_owned(&tables, heap, Location::byte_unit(bytes, index))
            .expect("logged");
        heap.set_byte(bytes, index, byte);
    };
    // Segment 1 stores byte 3; segment 2 stores byte 5 of the same unit and byte 12 of the next.
    push_segment(&mut owner, 220);
    store(&mut owner, &heap, 3, 103);
    push_segment(&mut owner, 221);
    store(&mut owner, &heap, 5, 105);
    store(&mut owner, &heap, 12, 112);
    let chain = owner.attempt.as_deref_mut().expect("the chain");
    let mark = chain.layers[1].marks.undo as usize;
    assert_eq!(
        (mark, chain.undo.len()),
        (1, 3),
        "unit 0 logged again in segment 2's range"
    );
    // Segment 2's recovery (D.4 step 2).
    replay_undo(&heap, &chain.undo.entries()[mark..]);
    chain.undo.truncate(mark);
    let after: Vec<u8> = (0..16).map(|i| heap.byte(bytes, i)).collect();
    let mut expected: Vec<u8> = (0..16).collect();
    expected[3] = 103;
    assert_eq!(
        after, expected,
        "both units as segment 2 found them, byte 3 segment 1's store"
    );
    assert_eq!(
        chain.undo.len(),
        1,
        "segment 1's entry below the mark untouched"
    );
    // Segment 1's recovery restores the original unit.
    replay_undo(&heap, chain.undo.entries());
    let original: Vec<u8> = (0..16).map(|i| heap.byte(bytes, i)).collect();
    assert_eq!(original, (0..16).collect::<Vec<u8>>());
}

/// C.2's record-level leg (the review's finding 2), which the corpus cannot reach today: an object
/// of a shared tag in an older layer's label, written from a later layer, goes through `Tx::write`
/// into the redo buffer — `owns_innermost` refuses J.7's in-place shortcut for it —; another
/// process reading it between the two releases sees the older layer's contents, and the later
/// layer's recovery leaves it so.
#[test]
fn a_shared_tag_object_of_an_older_layer_is_written_through_the_redo_buffer() {
    let mut heap = heap(1);
    let tables = SharedTables::new();
    let worker = heap.worker();
    let mut owner = process(1);
    owner.attempt = Some(chain_record(103));
    push_segment(&mut owner, 230);
    // Segment 1 allocates a shared-tag object in its label and stores 7 into it in place (J.7:
    // the innermost layer's own allocation).
    heap.begin_nested_attempt(worker, AttemptId(230));
    let older = {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        region0_object(&mut heap, &mut roots, 2)
    };
    owner.stack.push(older);
    let slot0 = Location::Slot {
        object: older,
        slot: 0,
    };
    chain_access(&mut owner)
        .write_shared(&tables, &heap, slot0, int(7))
        .expect("in place");
    heap.end_attempt(worker, AttemptId(230)).expect("closed");
    assert_eq!(
        heap.slot(older, 0),
        int(7),
        "J.7: the innermost label's object in place"
    );
    assert!(owner.attempt.as_deref().expect("the chain").redo.is_empty());
    // Segment 2 writes it: an older layer's object goes through the TM, buffered.
    push_segment(&mut owner, 231);
    heap.begin_nested_attempt(worker, AttemptId(231));
    chain_access(&mut owner)
        .write_shared(&tables, &heap, slot0, int(42))
        .expect("buffered");
    heap.end_attempt(worker, AttemptId(231)).expect("closed");
    assert_eq!(heap.slot(older, 0), int(7), "not in place");
    let chain = owner.attempt.as_deref_mut().expect("the chain");
    assert_eq!(
        chain.redo.len(),
        1,
        "the write buffered in segment 2's layer"
    );
    // Segment 1's release: nothing of its own to write; its label relabelled committed.
    assert_eq!(release(&tables, &heap, chain, 0), Ok(0));
    heap.commit_attempt(AttemptId(230), None)
        .expect("closed on every worker");
    // Another process reads the object between the two releases: segment 1's contents.
    assert_eq!(
        mt_authority::shared::plain_read(&tables, &heap, slot0),
        Ok(int(7))
    );
    // Segment 2 recovered (D.4 step 2): its entries truncated, its label discarded.
    let chain = owner.attempt.as_deref_mut().expect("the chain");
    let marks = chain.layers[1].marks;
    replay_undo(&heap, &chain.undo.entries()[marks.undo as usize..]);
    chain.undo.truncate(marks.undo as usize);
    chain.redo.truncate_to(marks.redo);
    chain.reads.truncate(marks.reads as usize);
    chain.layers.truncate(1);
    heap.discard_attempt(AttemptId(231))
        .expect("closed on every worker");
    assert_eq!(
        heap.slot(older, 0),
        int(7),
        "the recovery leaves it as segment 1 left it"
    );
    let mut roots: [&mut dyn Roots; 1] = [&mut owner];
    heap.collect(&mut roots);
    assert_eq!(heap.stats().discarded_refs_cleared, 0);
}

/// The re-check's finding 15 (C.2, D.3 step 2): `r1 := L value. x value: 1. r2 := L value. y value:
/// r2` in one segment — the read set's filter cleared at the chain's first buffered write, so `r2`
/// takes an entry of its own above `first_write` —; another process writes `L` after `r2`'s load
/// and before the release; the release fails at its step 2, the segment is recovered, and `y` is
/// never published from the stale read, as `level0_model` has it.
#[test]
fn a_stale_read_after_the_first_buffered_write_fails_the_release() {
    let _clock = tm_clock();
    let mut heap = heap(1);
    let tables = SharedTables::new();
    let mut owner = process(1);
    owner.attempt = Some(chain_record(104));
    let shared = {
        let mut roots: [&mut dyn Roots; 1] = [&mut owner];
        region0_object(&mut heap, &mut roots, 3)
    };
    let (l, x, y) = (
        Location::Slot {
            object: shared,
            slot: 0,
        },
        Location::Slot {
            object: shared,
            slot: 1,
        },
        Location::Slot {
            object: shared,
            slot: 2,
        },
    );
    push_segment(&mut owner, 240);
    let r1 = chain_access(&mut owner)
        .read_shared(&tables, &heap, l)
        .expect("r1");
    chain_access(&mut owner)
        .write_shared(&tables, &heap, x, int(1))
        .expect("x buffered");
    let r2 = chain_access(&mut owner)
        .read_shared(&tables, &heap, l)
        .expect("r2");
    assert_eq!((r1, r2), (int(0), int(0)));
    {
        let chain = owner.attempt.as_deref().expect("the chain");
        let first = chain.chain.first_write.expect("the first buffered write") as usize;
        assert_eq!(
            (first, chain.reads.len()),
            (1, 2),
            "r2 recorded again above first_write"
        );
    }
    // Another process writes L after r2's load, before the release.
    mt_authority::shared::plain_write(&tables, &heap, l, int(5)).expect("an ordinary write");
    chain_access(&mut owner)
        .write_shared(&tables, &heap, y, r2)
        .expect("y buffered");
    let chain = owner.attempt.as_deref_mut().expect("the chain");
    assert_eq!(
        release(&tables, &heap, chain, 0),
        Err(ModeFault::Conflict(Conflict::ValidationFailed)),
        "the release fails at step 2"
    );
    // The recovery: the segment's entries dropped, nothing published.
    chain.redo.truncate_to(0);
    chain.reads.truncate(0);
    assert_eq!(
        (heap.slot(shared, 1), heap.slot(shared, 2)),
        (int(0), int(0))
    );
    // Without the clear at the first buffered write the read set would have kept r1's entry alone,
    // below the mark: the release would have published y from r2's stale read.
}

/// A root holder for one oop (an object kept across an allocation).
struct Kept(Oop);

impl Roots for Kept {
    fn trace(&mut self, _visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        visitor(&mut self.0);
    }
}

/// The TM's tests share the global clock: a lock so that this file's release tests, which read it,
/// run one at a time.
fn tm_clock() -> std::sync::MutexGuard<'static, ()> {
    static CLOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    CLOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
