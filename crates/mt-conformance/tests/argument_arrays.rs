//! A primitive that is handed an Array reads it once (§4.13.1 to §4.13.3; ADR-018's amendments on the
//! arguments of a registration and on the parts of a descriptor): what it has checked is what it
//! registers, though another process writes the Array meanwhile.
//!
//! The Arrays lie in a shared region, whose objects any process may write. The other process is a
//! worker of the heap on a thread of its own, which writes at one exact moment: when the first
//! collection or quiescence round stops it after the program has said that it is about to call the
//! primitive. Every allocation collects (`set_gc_stress_every(1)`), so that moment lies inside the
//! primitive, after its checks and before it registers.
//!
//! What the worker writes is none of the things that the program has named ([`THINGS`]): a
//! registration that takes it would give the region's owner a completed value, a class or a shared
//! storage for storage of its own, or, for a SmallInteger, retag an object that is none.
//!
//! So does an operation that takes a plan (§4.15.3; the amendment of 2026-12-27): the children start
//! under the requests that were judged, though the Array of the requests, or that of the footprints of
//! an `exclusiveEach:`, holds something else by then.
//!
//! An Array that a running child has borrowed is refused before anything is read
//! (`ConformanceBorrowTest >> testTheArgumentsOfARegistrationAreReadWithTheOwnersAuthority`).

mod tm_support;

use std::sync::Arc;
use std::thread;

use mt_authority::shared::read_cell;
use mt_core::layout::shared_reference as sr;
use mt_core::{Oop, Tag, WorkerId};
use mt_heap::{Heap, RootSet};

use tm_support::{ExecSession, Executors, small};

/// The cells of the storage the program and the worker share: whether the worker writes at its
/// next stop, the Array it writes into, what it writes into slot 0 of it.
const ARMED: usize = 0;
const ARRAY: usize = 1;
const WRITTEN: usize = 2;

/// The worker: parks at every stop, and at the first one it meets armed writes before it parks.
/// Ends when asked to and answers the tag of what it has written, as it was then (`None` for a
/// SmallInteger); not at all when it has not written.
fn write_at_the_first_armed_stop(mut heap: Heap, reference: Oop) -> Option<Option<Tag>> {
    let mut roots = RootSet::new();
    roots.push(reference);
    let mut written = None;
    while !heap.worker_slot().stop_requested() {
        if heap.attention() == 0 {
            std::hint::spin_loop();
            continue;
        }
        let storage = heap.slot(roots[0], sr::STORAGE);
        let cell = |i| read_cell(&heap, storage, i).expect("a cell");
        if written.is_none() && small(cell(ARMED)) == 1 {
            let thing = cell(WRITTEN);
            written = Some(thing.is_reference().then(|| heap.tag(thing)));
            heap.set_slot(cell(ARRAY), 0, thing);
        }
        heap.safepoint(&mut [&mut roots]);
    }
    written
}

/// What the worker writes, as the program makes it: a SmallInteger, a member of the region that
/// the program does not name, a completed value, a class, a storage's reference and an object of
/// another shared region.
const THINGS: [&str; 6] = [
    "7",
    "shared allocateDuring: [ Array with: 3 with: 4 ]",
    "1 / 3",
    "Object",
    "SharedStorage size: 2 initial: 5",
    "SharedRegion create allocateDuring: [ Array with: 5 with: 6 ]",
];

/// What the program names: a member of the region, or a footprint of one.
const MEMBER: &str = "shared allocateDuring: [ Array with: 1 with: 2 ]";
const FOOTPRINT: &str =
    "control registerRangeOf: (shared allocateDuring: [ Array new: 1 ]) from: 1 length: 1";

/// Runs `program`, whose `self` is the storage it shares with the worker, beside the worker, and answers
/// the Integers it answers. What the worker has written keeps its tag, by which every access to it is
/// decided.
fn beside_the_writer(program: &str) -> Vec<i64> {
    let mut s = ExecSession::open(Executors::Reference(1));
    let reference = s.eval("^ SharedStorage size: 3 initial: 0");
    s.interp.pinned().push(reference);
    let pin = s.interp.pinned_roots().len() - 1;
    let shared = Arc::clone(s.heap.shared());
    shared.ensure_workers(2);
    let heap = shared.attach(WorkerId(1));
    let reference = s.interp.pinned_roots()[pin];
    let worker = thread::spawn(move || write_at_the_first_armed_stop(heap, reference));
    s.heap.set_gc_stress_every(1);
    let answer = s.eval_on(pin, program);
    let answer: Vec<i64> = (0..s.heap.len(answer))
        .map(|i| small(s.heap.slot(answer, i)))
        .collect();
    let slot = shared.worker_slot_of(WorkerId(1)).expect("the worker");
    slot.request_stop();
    let before = worker
        .join()
        .expect("the worker ends")
        .expect("it has written");
    let storage = s.heap.slot(s.interp.pinned_roots()[pin], sr::STORAGE);
    let written = read_cell(&s.heap, storage, WRITTEN).expect("a cell");
    let after = written.is_reference().then(|| s.heap.tag(written));
    assert_eq!(after, before, "the tag of what was written: {program}");
    answer
}

/// Runs a program whose region has `named` and whose Array `array` — or, for an `outer`, the Array
/// around it — is the argument of `call`, beside the worker, which writes `thing` into slot 1 of
/// `array`. What was registered, or formed, is that of `named`, as `registered` answers it, and there is
/// one registration in the region.
fn registers_what_it_has_checked(
    named: &str,
    thing: &str,
    array: &str,
    outer: &str,
    call: &str,
    registered: &str,
) {
    let answer = beside_the_writer(&format!(
        "| shared control named thing array argument footprint |
        shared := SharedRegion create.
        control := shared control.
        named := {named}.
        thing := {thing}.
        array := shared allocateDuring: [ {array} ].
        argument := shared allocateDuring: [ {outer} ].
        self at: 2 put: array.
        self at: 3 put: thing.
        self at: 1 put: 1.
        footprint := {call}.
        self at: 1 put: 0.
        ^ {{ (array at: 1) == thing. {registered} == named.
            control registeredFootprints size = 1 }}
            collect: [ :each | each ifTrue: [ 1 ] ifFalse: [ 0 ] ]"
    ));
    assert_eq!(answer, [1, 1, 1], "{thing}: written, registered, alone");
}

#[test]
fn a_subregion_takes_the_members_that_were_checked() {
    for thing in THINGS {
        registers_what_it_has_checked(
            MEMBER,
            thing,
            "Array with: named",
            "nil",
            "control registerSubregionContaining: array",
            "(footprint parts at: 1)",
        );
    }
}

#[test]
fn ranges_are_registered_of_the_specifications_that_were_checked() {
    for thing in THINGS {
        registers_what_it_has_checked(
            MEMBER,
            thing,
            "Array with: (Array with: named with: 1 with: 1)",
            "nil",
            "(control registerDisjointRanges: array) at: 1",
            "footprint target",
        );
    }
}

#[test]
fn ranges_are_registered_of_the_targets_that_were_checked() {
    for thing in THINGS {
        registers_what_it_has_checked(
            MEMBER,
            thing,
            "Array with: named with: 1 with: 1",
            "Array with: array",
            "(control registerDisjointRanges: argument) at: 1",
            "footprint target",
        );
    }
}

#[test]
fn a_union_is_formed_of_the_footprints_that_were_checked() {
    for thing in THINGS {
        registers_what_it_has_checked(
            FOOTPRINT,
            thing,
            "Array with: named",
            "nil",
            "FootprintDescriptor unionOf: array",
            "(footprint parts at: 1)",
        );
    }
}

/// Runs `operation` under a plan that was never completed, whose `facet` is the Array `requests`,
/// beside the worker, which writes `thing` into slot 1 of `array` at the first stop inside the operation.
/// `block`, the child's, answers whether the child holds what the plan gave it as it was handed in. The
/// primitive's own method is sent: nothing allocates between `self at: 1 put: 1` and its reading.
fn starts_under_the_plan_it_has_judged(
    thing: &str,
    requests: &str,
    array: &str,
    facet: &str,
    block: &str,
    operation: &str,
) {
    let answer = beside_the_writer(&format!(
        "| shared destination storage footprint footprints thing requests plan block blocks answer |
        shared := SharedRegion create.
        destination := OwnedRegion create descriptor.
        storage := SharedStorage managedSize: 1 initial: 0.
        footprint := storage footprint.
        footprints := shared allocateDuring: [ Array with: footprint ].
        thing := {thing}.
        requests := {requests}.
        plan := CapturePlan basicNew.
        plan setSnapshotting: #() borrowing: #() allocating: #() answering: nil supervised: false
            key: '' requestKey: nil.
        plan instVarNamed: '{facet}' put: requests.
        block := [ :mine | {block} ].
        blocks := Array with: block.
        self at: 2 put: {array}.
        self at: 3 put: thing.
        answer := TaskScope run: [ :scope | | child |
            self at: 1 put: 1.
            child := {operation}.
            self at: 1 put: 0.
            scope join.
            child value ].
        ^ {{ ({array} at: 1) == thing. answer }}
            collect: [ :each | each ifTrue: [ 1 ] ifFalse: [ 0 ] ]"
    ));
    assert_eq!(answer, [1, 1], "{thing}: written, held by the child");
}

#[test]
fn a_child_starts_under_the_requests_that_were_judged() {
    for thing in THINGS {
        starts_under_the_plan_it_has_judged(
            thing,
            "shared allocateDuring: [ Array with: (BorrowRequest readOnly: footprint) ]",
            "requests",
            "borrowing",
            "mine leases size = 1 and: [ mine leases first footprint == footprint ]",
            "scope privateFork: block plan: plan",
        );
        starts_under_the_plan_it_has_judged(
            thing,
            "shared allocateDuring: [ Array with: (AllocationRequest into: destination named: #g) ]",
            "requests",
            "allocating",
            "(mine allocationNamed: #g) destination == destination",
            "scope privateFork: block plan: plan",
        );
    }
}

#[test]
fn children_start_with_the_footprints_that_were_judged() {
    for thing in THINGS {
        starts_under_the_plan_it_has_judged(
            thing,
            "Array with: (BorrowRequest basicNew setMode: #exclusive footprint: footprints \
             delegation: #none assignment: #each key: nil; yourself)",
            "footprints",
            "borrowing",
            "mine leases first footprint == footprint",
            "(scope privateForkAll: blocks plan: plan) at: 1",
        );
    }
}

#[test]
fn a_plan_is_made_the_runtimes_own_inside_an_attempt() {
    // The copies are the attempt's own allocations; a debug build refuses any other store there. A plan
    // that was never completed, and one from its constructor, whose footprints lie in an Array of the
    // request's own.
    for plan in [
        "CapturePlan basicNew setSnapshotting: #() borrowing: (Array with: request) allocating: #() \
         answering: nil supervised: false key: '' requestKey: nil; yourself",
        "request asCapturePlan",
    ] {
        for executors in [Executors::Reference(1), Executors::Parallel(4)] {
            let mut s = ExecSession::open(executors);
            s.heap.set_gc_stress_every(3);
            let answer = s.eval(&format!(
                "| controls cells footprints sum |
                controls := (1 to: 2) collect: [ :i | SharedStorage managedSize: 1 initial: i ].
                cells := (controls collect: [ :each | each readWrite ]) asArray asReadOnlyCopy.
                footprints := controls collect: [ :each | each footprint ].
                sum := Transaction atomic: [ | request |
                    request := BorrowRequest exclusiveEach: footprints.
                    #(1 2) parallelDo: [ :i :mine | (cells at: i) at: 1 put: i * 10 + mine leases size ]
                        under: ({plan}).
                    ((cells at: 1) at: 1) + ((cells at: 2) at: 1) ].
                ^ sum"
            ));
            assert_eq!(small(answer), 11 + 21, "{plan}");
        }
    }
}
