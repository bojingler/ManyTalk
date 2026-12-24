//! The bytecode park on a transaction-local grant (ADR-019 F.3, A.4, A.5; §4.16.6; slice
//! WS-A9.3) under the reference executor, over the kernel image built from `corpus/`: the owner of
//! a region whose footprint another attempt holds exclusively, transaction-locally, is otherwise
//! authorized, so the barrier answers its bytecode access with `Denied::Wait(lease)`; the
//! instruction is not executed, its `pc` is left at it, and the process parks under a
//! `NativeKind::ReExecute` frame on the grant's lease queue (`WaitReason::Access`). The grant's
//! return — the holder's commit — wakes it; the frame runs the safepoint, leaves, and the
//! instruction executes again from its start. A cancellation requested while it waits is
//! delivered at the frame's safepoint and leaves the access unperformed and nothing registered.
//! Inside an attempt the same access retries the attempt, which waits at its retry point for the
//! grant's return (`RetryWait::Lease`) and commits in its next attempt.
//!
//! The grants are given through the grant API (`Interpreter::establish_local_grant`) to the
//! holder's attempt while the holder waits inside it at `Checkpoint await:`, taken out of its slot
//! and parked again, as `mt-conformance/tests/tx_grants.rs` does. Debug builds arm the settlement
//! guard of `mt_heap::guard`: the rollback and the commit return the grant inside a
//! `NoAllocZone`.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use mt_authority::shared as cells;
#[cfg(debug_assertions)]
use mt_authority::{Domain, Principal, RegionId};
use mt_authority::{PendingKey, PendingRegistration, PendingWaiter};
use mt_boot::{
    BootOptions, ValuesCompleter, build_image_bytes, compile_doit_into_image, open_image_bytes,
    plan_corpus,
};
use mt_bytecode::Instruction;
use mt_core::layout::shared_reference as sr;
use mt_core::{LeaseIdx, Oop, Pid, WorkerId};
use mt_heap::{Heap, HeapConfig};
#[cfg(debug_assertions)]
use mt_interp::LeaseReturn;
#[cfg(debug_assertions)]
use mt_interp::local_grants::before_local_waits;
use mt_interp::{
    CompletionFailure, Executor, Interpreter, PrimitiveRegistry, Run, Step, ValueSemantics,
};
use mt_ledger::LeaseKind;
use mt_process::{
    AtomicPhase, Cancellation, FrameKind, NativeKind, Process, ReExecuteWait, RetryWait,
    Termination, WaitReason,
};
use mt_sched::{Mode, Scheduler};
use mt_values::Values;

static IMAGE: OnceLock<Vec<u8>> = OnceLock::new();

/// The registry `manytalk` assembles: the kernel table, the facilities, the transactions'.
fn registry() -> PrimitiveRegistry {
    PrimitiveRegistry::with(&[
        mt_interp::primitives::PRIMITIVES,
        mt_facilities::PRIMITIVES,
        mt_tx::PRIMITIVES,
    ])
}

fn image_bytes() -> &'static [u8] {
    IMAGE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
        let options = BootOptions {
            primitive_effects: registry()
                .table()
                .into_iter()
                .map(|(name, effect)| (name.to_string(), effect))
                .collect(),
            ..BootOptions::default()
        };
        let plan = plan_corpus(&root, &options).expect("the corpus plans");
        let (bytes, _) = build_image_bytes(&plan, &options, Box::new(ValuesCompleter::new()))
            .expect("the corpus lowers into an image");
        bytes
    })
}

struct Semantics(Arc<Values>);

impl ValueSemantics for Semantics {
    fn semantic_equal(
        &self,
        heap: &Heap,
        a: Oop,
        b: Oop,
    ) -> Result<bool, mt_values::ComparisonExhausted> {
        self.0.semantic_equal(heap, a, b)
    }

    fn semantic_hash(&self, heap: &Heap, value: Oop) -> u32 {
        self.0.semantic_hash(heap, value)
    }

    fn complete(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .complete(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }

    fn complete_bytes(&self, heap: &mut Heap, value: Oop) -> Result<(), CompletionFailure> {
        self.0
            .complete_bytes(heap, value)
            .map_err(|_| CompletionFailure::Invalid)
    }
}

/// A kernel session under the reference executor, wired as `manytalk` wires one.
struct Session {
    heap: Heap,
    interp: Interpreter,
    values: Arc<Values>,
    sched: Arc<Scheduler>,
}

impl Session {
    fn open() -> Session {
        let opened =
            open_image_bytes(image_bytes(), HeapConfig::default().base).expect("the image opens");
        let persisted = opened.roots.clone();
        let heap = opened.heap;
        let values = Arc::new(opened.values);
        let sched = Arc::new(Scheduler::new(Mode::Reference { seed: 1 }).with_quantum(64));
        let mut interp = Interpreter::new(&heap);
        interp.set_registry(registry());
        mt_facilities::install(&mut interp);
        mt_tx::install(&mut interp);
        interp.set_scheduler(Arc::clone(&sched));
        interp.set_value_semantics(Box::new(Semantics(Arc::clone(&values))));
        interp
            .restore_actors(&heap, &persisted)
            .expect("the image's actors restore");
        Session {
            heap,
            interp,
            values,
            sched,
        }
    }

    /// Compiles `source` as a doit whose `self` is the pinned root `pin` (`nil` without one) and
    /// admits a process running it, without running it.
    fn admit_on(&mut self, pin: Option<usize>, source: &str) -> Pid {
        let receiver = pin.map_or(self.interp.nil(), |k| self.interp.pinned_roots()[k]);
        let effects = registry()
            .table()
            .into_iter()
            .map(|(name, effect)| (name.to_string(), effect))
            .collect();
        let method = compile_doit_into_image(
            &mut self.heap,
            &mut self.interp,
            &self.values,
            source,
            receiver,
            None,
            &effects,
            true,
        )
        .unwrap_or_else(|e| panic!("{source}: {e}"));
        let receiver = pin.map_or(self.interp.nil(), |k| self.interp.pinned_roots()[k]);
        let process = self
            .interp
            .spawn(&mut self.heap, receiver, method, &[])
            .expect("spawn");
        Executor::new(&mut self.interp, &mut self.heap)
            .admit(process)
            .expect("admitted")
    }

    /// Runs the executor until `pid` settles, the budget is spent or nothing can run.
    fn run(&mut self, pid: Pid) -> Run {
        Executor::new(&mut self.interp, &mut self.heap).run_until(pid, Some(50_000_000), None)
    }

    /// Runs `source` on `nil` to its end and answers its value.
    fn value(&mut self, source: &str) -> Oop {
        let pid = self.admit_on(None, source);
        match self.run(pid) {
            Run::Done(value) => value,
            other => panic!("{source}: {other:?}"),
        }
    }

    /// Cell `k` (0-based) of the cells behind the `SharedReference` pinned at `pin`.
    fn cell(&self, pin: usize, k: usize) -> Oop {
        let reference = self.interp.pinned_roots()[pin];
        let storage = self.heap.slot(reference, sr::STORAGE);
        cells::read_cell(&self.heap, storage, k).expect("a cell")
    }

    /// Gives the attempt of `holder`, parked inside it, a transaction-local grant of `kind` over
    /// the footprint in cell 1 of the cells `pin`, issued by `issuer`, through the grant API.
    fn grant(&mut self, holder: Pid, issuer: Pid, pin: usize, kind: LeaseKind) -> LeaseIdx {
        let issuer = self
            .sched
            .with_process(issuer, |p| p.authority.clone())
            .expect("the issuer waits in its slot");
        let footprint = self.cell(pin, 0);
        let mut process = self
            .sched
            .take(holder)
            .expect("the holder waits in its slot");
        let reason = process.wait_edge.expect("parked");
        let lease = self
            .interp
            .establish_local_grant(&mut self.heap, &mut process, Some(&issuer), kind, footprint)
            .expect("the grant is accepted");
        self.sched.park(holder, process, reason);
        lease
    }

    /// The processes waiting for transaction-local grants' returns, over every lease queue.
    fn lease_waiting(&self) -> usize {
        self.interp.authority.read().access_queues().lease_waiting()
    }

    /// The pending count a wait for the live grant of `lease` registers in (ADR-020 I.5).
    fn key_of(&self, lease: LeaseIdx) -> PendingKey {
        self.interp
            .authority
            .read()
            .grant(lease)
            .map(|g| g.pending_key())
            .expect("the grant lives")
    }

    /// The registrations of the pending count of `key` (ADR-020 I.5).
    fn registrations(&self, key: PendingKey) -> Vec<PendingRegistration> {
        self.interp
            .authority
            .read()
            .access_queues()
            .pending_registrations(key)
            .to_vec()
    }

    /// The pending registration `Process.pending` names for `pid`, which waits in its slot.
    fn pending_of(&self, pid: Pid) -> Option<PendingKey> {
        self.sched.with_process(pid, |p| p.pending).flatten()
    }
}

/// The owner's doit, `self` the cells: it creates a region holding an `OrderedCollection`,
/// publishes the region's whole footprint in cell 1, waits at `#ownerGo` and then runs `then`
/// over the collection `oc`.
fn owner_doit(then: &str) -> String {
    owner_doit_of("OrderedCollection new", then)
}

/// [`owner_doit`] over the object that `new` answers.
fn owner_doit_of(new: &str, then: &str) -> String {
    format!(
        "| region oc | region := OwnedRegion create. \
         oc := region allocateDuring: [ {new} ]. \
         self at: 1 put: region control wholeRegionFootprint. \
         Checkpoint await: #ownerGo. \
         {then}"
    )
}

/// The holder's doit: its attempt waits at `#holderGo`, then commits.
const HOLDER: &str = "Transaction atomic: [ Checkpoint await: #holderGo. 42 ]";

/// A session with the cells pinned, the owner and the holder admitted and parked at their
/// checkpoints, and the holder's attempt holding a transaction-local grant of `kind` over the
/// owner's region: answers the session, the cells' pin, the owner, the holder and the lease.
fn granted_as(kind: LeaseKind, then: &str) -> (Session, usize, Pid, Pid, LeaseIdx) {
    let mut s = Session::open();
    let cells = s.value("SharedStorage size: 2 initial: 0");
    s.interp.pinned().push(cells);
    let pin = s.interp.pinned_roots().len() - 1;
    let owner = s.admit_on(Some(pin), &owner_doit(then));
    let holder = s.admit_on(None, HOLDER);
    assert!(
        matches!(s.run(owner), Run::Deadlock(_)),
        "both wait at their checkpoints"
    );
    let lease = s.grant(holder, owner, pin, kind);
    (s, pin, owner, holder, lease)
}

/// [`granted_as`] with an exclusive grant.
fn granted(then: &str) -> (Session, usize, Pid, Pid, LeaseIdx) {
    granted_as(LeaseKind::Exclusive, then)
}

#[test]
fn a_bytecode_store_under_a_read_only_grant_parks_and_executes_again() {
    // ADR-019 F.3, A.5 (§4.15.5, §4.16.6): under another attempt's read-only transaction-local
    // grant the owner's reads proceed — `addLast:` reads `lastIndex` and `array` — and its first
    // store, `lastIndex := lastIndex + 1`, is answered `Denied::Wait`: the process parks under a
    // `ReExecute` frame with the method's `pc` at the store and the value it stores on the
    // operand stack, unconsumed. After the return the store executes again and the method
    // completes.
    let (mut s, _pin, owner, holder, lease) =
        granted_as(LeaseKind::ReadOnly, "oc addLast: 7. oc size");
    let go = s.admit_on(None, "Checkpoint reach: #ownerGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert!(matches!(s.run(owner), Run::Deadlock(_)), "the owner waits");
    let (top, instruction, operand) = s
        .sched
        .with_process(owner, |p| {
            let n = p.frames.len();
            let below = p.frames[n - 2];
            let code = s.heap.bytes(below.bytecodes);
            let instruction = Instruction::decode(code, below.pc as usize).map(|(i, _)| i);
            // The top operand of the method's frame, below the ReExecute frame's receiver slot.
            let operand = p.stack[p.frames[n - 1].receiver_slot() - 1];
            (p.frames[n - 1].kind, instruction, operand)
        })
        .expect("the owner waits in its slot");
    assert_eq!(
        top,
        FrameKind::Native(NativeKind::ReExecute {
            wait: ReExecuteWait::Lease(lease)
        })
    );
    assert!(
        matches!(
            instruction,
            Ok(Instruction::StoreReceiverVariable(_) | Instruction::PopStoreReceiverVariable(_))
        ),
        "parked at the store: {instruction:?}"
    );
    assert_eq!(
        operand,
        Oop::small_integer(3).unwrap(),
        "the value to store, `lastIndex + 1`, waits on the operand stack"
    );
    let go = s.admit_on(None, "Checkpoint reach: #holderGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert_eq!(s.run(holder), Run::Done(Oop::small_integer(42).unwrap()));
    assert_eq!(s.run(owner), Run::Done(Oop::small_integer(1).unwrap()));
    assert_eq!(s.lease_waiting(), 0);
}

#[test]
fn a_bytecode_access_parks_under_a_reexecute_frame_and_executes_again_on_wake() {
    // ADR-019 F.3, A.5: `oc addLast: 7` reads `lastIndex` with `PushReceiverVariable`, which the
    // barrier answers with `Denied::Wait(lease)`: the process parks on the grant's lease queue
    // (`#access`) with a `ReExecute { lease }` frame on top, above the method's frame, whose `pc`
    // is left at that very instruction — nothing of the method ran past it, no error was
    // signalled. The grant's entry carries the fairness flag of the external waiter. The holder's
    // commit returns the grant and wakes the owner; the frame leaves and the instruction executes
    // again, now admitted: the method completes and the owner answers the collection's size.
    let (mut s, _pin, owner, holder, lease) = granted("oc addLast: 7. oc size");
    let go = s.admit_on(None, "Checkpoint reach: #ownerGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert!(matches!(s.run(owner), Run::Deadlock(_)), "the owner waits");
    let (wait, top, instruction) = s
        .sched
        .with_process(owner, |p| {
            let n = p.frames.len();
            let below = p.frames[n - 2];
            let instruction = (below.kind == FrameKind::Method).then(|| {
                let code = s.heap.bytes(below.bytecodes);
                Instruction::decode(code, below.pc as usize).map(|(i, _)| i)
            });
            (p.wait_edge, p.frames[n - 1].kind, instruction)
        })
        .expect("the owner waits in its slot");
    assert!(matches!(wait, Some(WaitReason::Access(_))), "{wait:?}");
    assert_eq!(
        top,
        FrameKind::Native(NativeKind::ReExecute {
            wait: ReExecuteWait::Lease(lease)
        })
    );
    // `lastIndex`, the third instance variable (`array firstIndex lastIndex`): the instruction
    // after it pushes `array`, so the index tells the parked instruction from its successor.
    assert!(
        matches!(instruction, Some(Ok(Instruction::PushReceiverVariable(2)))),
        "the pc is left at the parked instruction: {instruction:?}"
    );
    assert_eq!(s.lease_waiting(), 1);
    // ADR-020 I.5: the external waiter registers as an ordinary waiter in the grant's pending
    // count, which outlives the grant until the re-executed access has its verdict.
    let key = s.key_of(lease);
    assert_eq!(
        s.registrations(key),
        [PendingRegistration {
            pid: owner,
            waiter: PendingWaiter::Ordinary
        }],
        "an external waiter registers in the grant's pending count"
    );
    assert_eq!(s.pending_of(owner), Some(key), "Process.pending names it");
    let go = s.admit_on(None, "Checkpoint reach: #holderGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert_eq!(s.run(holder), Run::Done(Oop::small_integer(42).unwrap()));
    assert_eq!(
        s.interp.ledger.lease(lease),
        None,
        "the commit returned the grant"
    );
    assert_eq!(s.lease_waiting(), 0, "the return took the waiter");
    assert_eq!(
        s.registrations(key).len(),
        1,
        "the count outlives the grant until the access has its verdict"
    );
    assert_eq!(
        s.run(owner),
        Run::Done(Oop::small_integer(1).unwrap()),
        "executed again from its start"
    );
    assert!(
        s.registrations(key).is_empty(),
        "the re-executed access released it"
    );
}

#[test]
fn a_cancellation_is_delivered_at_the_reexecute_frames_safepoint() {
    // ADR-019 F.3 (§4.16.6 "Waiting and cancellation"): a cancellation requested while the access
    // waits wakes the owner; the `ReExecute` frame's safepoint delivers it, the unwind takes the
    // frame — whose hook leaves the lease queue's registration — and the owner ends cancelled
    // with the access unperformed; the grant lives on until its holder commits.
    let (mut s, _pin, owner, holder, lease) = granted("oc addLast: 7. oc size");
    let go = s.admit_on(None, "Checkpoint reach: #ownerGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert!(matches!(s.run(owner), Run::Deadlock(_)));
    assert_eq!(s.lease_waiting(), 1);
    s.sched.with_process(owner, |p| p.cancel.request());
    s.sched.wake(owner);
    assert_eq!(s.run(owner), Run::Terminated(Termination::Cancelled));
    assert_eq!(
        s.lease_waiting(),
        0,
        "the frame's hook left the registration"
    );
    assert!(
        s.interp.ledger.lease(lease).is_some(),
        "the grant is unaffected"
    );
    let go = s.admit_on(None, "Checkpoint reach: #holderGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert_eq!(s.run(holder), Run::Done(Oop::small_integer(42).unwrap()));
    assert_eq!(s.interp.ledger.lease(lease), None);
}

#[test]
fn inside_an_attempt_the_access_retries_and_waits_at_the_retry_point() {
    // ADR-019 F.3, B.6 (§4.16.6 option 3): the owner's access inside its own transaction meets the
    // other attempt's grant: the attempt neither parks inside nor signals — it retries, and its
    // boundary frame waits at the retry point (`RetryWait::Lease`) in the grant's lease queue,
    // outside any attempt, setting no fairness flag. The holder's commit returns the grant; the
    // next attempt executes the block from its start and commits.
    let (mut s, _pin, owner, holder, lease) =
        granted("Transaction atomic: [ oc addLast: 7. oc size ]");
    let go = s.admit_on(None, "Checkpoint reach: #ownerGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert!(matches!(s.run(owner), Run::Deadlock(_)), "the owner waits");
    let (wait, top, in_attempt) = s
        .sched
        .with_process(owner, |p| {
            (
                p.wait_edge,
                p.frames.last().map(|f| f.kind),
                p.attempt.is_some(),
            )
        })
        .expect("the owner waits in its slot");
    assert!(matches!(wait, Some(WaitReason::Access(_))), "{wait:?}");
    assert!(
        matches!(
            top,
            Some(FrameKind::Native(NativeKind::AtomicBoundary {
                phase: AtomicPhase::Retry {
                    wait: RetryWait::Lease { lease: waited },
                    ..
                }
            })) if waited == lease
        ),
        "at the retry point: {top:?}"
    );
    assert!(!in_attempt, "rolled back, outside any attempt");
    assert_eq!(s.lease_waiting(), 1);
    // ADR-020 I.5: the doomed transaction registers with its age in the grant's pending count,
    // until the transaction ends.
    let key = s.key_of(lease);
    let registered = s.registrations(key);
    assert!(
        matches!(
            registered.as_slice(),
            [PendingRegistration {
                pid,
                waiter: PendingWaiter::Transaction { .. }
            }] if *pid == owner
        ),
        "a doomed transaction registers with its age: {registered:?}"
    );
    let go = s.admit_on(None, "Checkpoint reach: #holderGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert_eq!(s.run(holder), Run::Done(Oop::small_integer(42).unwrap()));
    assert_eq!(
        s.run(owner),
        Run::Done(Oop::small_integer(1).unwrap()),
        "the next attempt committed"
    );
    assert_eq!(s.lease_waiting(), 0);
    assert!(
        s.registrations(key).is_empty(),
        "the transaction's end released it"
    );
}

/// One of the two forms in which an ordinary execution waits for a transaction's grant: the object,
/// what the owner evaluates over it, and its answer.
#[cfg(debug_assertions)]
type Form = (&'static str, &'static str, i64);

/// `at:put:`, a primitive under a `Resend` frame.
#[cfg(debug_assertions)]
const PRIMITIVE: Form = ("Array new: 1", "oc at: 1 put: 7. oc at: 1", 7);

/// The store of an instance variable, an instruction under a `ReExecute` frame.
#[cfg(debug_assertions)]
const INSTRUCTION: Form = ("OrderedCollection new", "oc addLast: 7. oc size", 1);

/// An owner that waits, with its access `then` to the object `new`, for the first of two read-only
/// transaction-local grants over it, both held by attempts that wait at `#holderGo`: the session,
/// the owner, the pending count it is registered in and the object's region.
#[cfg(debug_assertions)]
fn waiting_behind_two(new: &str, then: &str) -> (Session, Pid, PendingKey, RegionId) {
    let mut s = Session::open();
    let cells = s.value("SharedStorage size: 2 initial: 0");
    s.interp.pinned().push(cells);
    let pin = s.interp.pinned_roots().len() - 1;
    let owner = s.admit_on(Some(pin), &owner_doit_of(new, then));
    let holders = [s.admit_on(None, HOLDER), s.admit_on(None, HOLDER)];
    assert!(matches!(s.run(owner), Run::Deadlock(_)), "all three wait");
    let leases = holders.map(|holder| s.grant(holder, owner, pin, LeaseKind::ReadOnly));
    let key = s.key_of(leases[0]);
    assert_eq!(s.key_of(leases[1]), key, "over the same footprint");
    let region = (s.interp.authority.read().grant(leases[0]))
        .and_then(|g| g.region)
        .expect("the footprint's region");
    let go = s.admit_on(None, "Checkpoint reach: #ownerGo. 0");
    assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
    assert!(matches!(s.run(owner), Run::Deadlock(_)), "the owner waits");
    assert_eq!(s.waiting_ordinarily(key), [owner]);
    (s, owner, key, region)
}

#[cfg(debug_assertions)]
impl Session {
    /// The processes registered as ordinary waiters in the pending count of `key`.
    fn waiting_ordinarily(&self, key: PendingKey) -> Vec<Pid> {
        let registered = self.registrations(key);
        assert!(
            registered
                .iter()
                .all(|r| r.waiter == PendingWaiter::Ordinary)
        );
        registered.iter().map(|r| r.pid).collect()
    }

    /// Wakes `pid`, which waits, though what it waits for still stands — as a repeated
    /// cancellation request does — and takes it out of its slot, picked.
    fn wake_and_take(&mut self, pid: Pid) -> Box<Process> {
        assert!(self.sched.wake(pid), "it waits");
        assert_eq!(self.sched.pick(WorkerId(0)), Some(pid));
        self.sched.take(pid).expect("the picked process")
    }

    /// Steps `process` `times` times while every grant it meets returns after its look and before
    /// its registration, in place of another worker's step; answers how many it met.
    fn step_while_grants_return(&mut self, process: &mut Process, times: usize) -> usize {
        let met = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = std::rc::Rc::clone(&met);
        before_local_waits(Some(Box::new(move |interp, lease| {
            count.set(count.get() + 1);
            assert_eq!(interp.return_lease(lease), LeaseReturn::Returned);
        })));
        for _ in 0..times {
            let step = self.interp.step(&mut self.heap, process);
            assert!(
                matches!(step, Step::Continue | Step::Parked(WaitReason::Access(_))),
                "{step:?}"
            );
        }
        before_local_waits(None);
        met.get()
    }

    /// Steps `process`, which no grant holds back any more, until its access has its verdict. Its
    /// registration in the count of `key` stays until then and goes with it, and so does the frame
    /// that issues the access again.
    fn step_to_the_verdict(&mut self, pid: Pid, process: &mut Process, key: PendingKey) {
        let mut steps = 0;
        while process.pending.is_some() {
            assert_eq!(self.waiting_ordinarily(key), [pid], "no verdict yet");
            assert_eq!(self.step_while_grants_return(process, 1), 0, "none left");
            steps += 1;
            assert!(steps < 4, "the access has its verdict");
        }
        assert!(self.registrations(key).is_empty(), "gone with the verdict");
        assert!(
            !matches!(
                process.frames.last().map(|f| f.kind),
                Some(FrameKind::Native(
                    NativeKind::ReExecute { .. } | NativeKind::Resend { .. }
                ))
            ),
            "issued no more"
        );
    }

    /// Puts `process` back, to run on.
    fn put_back(&mut self, pid: Pid, process: Box<Process>) {
        self.sched.requeue(pid, process);
    }
}

/// ADR-020 I.5, its amendment on the end of a registration (§4.16.6): a waiter is woken while a grant
/// still stands, issues its access again, meets the grant, and the grant returns before it can
/// register for the return. The access has no verdict. Nor has it one when the same happens once more
/// with a second grant. The registration stays through both, so that no regrant passes the waiter by,
/// and goes with the access that is performed.
#[cfg(debug_assertions)]
fn a_registration_outlasts_grants_that_returned_too_early((new, then, answer): Form) {
    let (mut s, owner, key, _) = waiting_behind_two(new, then);
    let mut process = s.wake_and_take(owner);
    let mut met = 0;
    while met < 2 {
        let more = s.step_while_grants_return(&mut process, 1);
        assert!(more > 0, "each step meets a grant");
        met += more;
        assert_eq!(s.waiting_ordinarily(key), [owner], "{met} returned");
        assert_eq!(process.pending, Some(key), "{met} returned");
    }
    s.step_to_the_verdict(owner, &mut process, key);
    s.put_back(owner, process);
    assert_eq!(s.run(owner), Run::Done(Oop::small_integer(answer).unwrap()));
    assert!(s.registrations(key).is_empty(), "none comes back");
    assert_eq!(s.lease_waiting(), 0);
}

#[cfg(debug_assertions)]
#[test]
fn a_primitives_registration_outlasts_grants_that_returned_too_early() {
    a_registration_outlasts_grants_that_returned_too_early(PRIMITIVE);
}

#[cfg(debug_assertions)]
#[test]
fn an_instructions_registration_outlasts_grants_that_returned_too_early() {
    a_registration_outlasts_grants_that_returned_too_early(INSTRUCTION);
}

#[cfg(debug_assertions)]
#[test]
fn a_refused_access_leaves_no_registration_whatever_its_handler_answers() {
    // ADR-020 I.5, the same amendment: a refusal for an independent reason is a verdict. The region
    // is handed to another process after both grants have returned too early, so the access that is
    // issued again signals `OwnershipError` (§4.4). The signal's frames are on top then, not the
    // instruction's own, and the frame of the wait does not come back, whether the handler returns,
    // evaluates the block again, which is refused again, or tries to resume an exception that is
    // not resumable.
    for (new, access, _) in [PRIMITIVE, INSTRUCTION] {
        for (handler, answer) in [
            ("e return: 5", 5),
            (
                "n := n + 1. n < 3 ifTrue: [ e retry ] ifFalse: [ e return: n ]",
                3,
            ),
            ("e resume: 5", 9),
        ] {
            let then = format!(
                "[ | var n | n := 0. \
                 [ [ {access} ] on: OwnershipError do: [ :e | {handler} ] ] \
                 on: Error do: [ :x | 9 ] ] value"
            );
            let (mut s, owner, key, region) = waiting_behind_two(new, &then);
            let mut process = s.wake_and_take(owner);
            let mut met = 0;
            while met < 2 {
                met += s.step_while_grants_return(&mut process, 1);
            }
            assert_eq!(s.waiting_ordinarily(key), [owner], "{access}, {handler}");
            let tables = &s.interp.authority;
            let principal = Principal::of(&process.authority);
            let unit = tables.seal(principal, region).expect("sealed");
            tables
                .transfer_to(region, unit, principal, Domain::Process(owner.0 + 1000))
                .expect("handed over");
            process.authority.flush();
            s.step_to_the_verdict(owner, &mut process, key);
            s.put_back(owner, process);
            assert_eq!(
                s.run(owner),
                Run::Done(Oop::small_integer(answer).unwrap()),
                "{access}, {handler}"
            );
            assert!(s.registrations(key).is_empty(), "{access}, {handler}");
        }
    }
}

#[cfg(debug_assertions)]
#[test]
fn a_process_that_ends_between_two_issues_of_its_access_leaves_no_registration() {
    // ADR-020 I.5, the same amendment: between the grant that returned too early and the next issue
    // of its access the process is registered and waits for nothing. A cancellation that is
    // delivered there, its own or its scope's, and a fatal end each release the registration;
    // otherwise every later regrant and establishment would wait for a process that is gone. The
    // cancellation does so where it is delivered, not only with the process's end: its cleanup
    // block still waits when the count is looked at.
    #[derive(Clone, Copy, Debug)]
    enum End {
        Cancelled,
        CancelledByScope,
        Fatal,
    }
    for (new, then, _) in [PRIMITIVE, INSTRUCTION] {
        for end in [End::Cancelled, End::CancelledByScope, End::Fatal] {
            let then = format!("[ {then} ] ensure: [ Checkpoint await: #cleanup ]");
            let (mut s, owner, key, _) = waiting_behind_two(new, &then);
            let mut process = s.wake_and_take(owner);
            assert!(s.step_while_grants_return(&mut process, 1) > 0);
            assert_eq!(s.waiting_ordinarily(key), [owner], "{then}, {end:?}");
            match end {
                End::Cancelled => process.cancel.request(),
                End::CancelledByScope => {
                    process.cancel = Cancellation::sticky(process.cancel.handle());
                    process.cancel.request();
                }
                // A broken stack: an error of the interpreter, which nothing unwinds.
                End::Fatal => process.frames.clear(),
            }
            s.put_back(owner, process);
            if !matches!(end, End::Fatal) {
                assert!(matches!(s.run(owner), Run::Deadlock(_)), "in its cleanup");
                assert!(
                    s.registrations(key).is_empty(),
                    "{then}, {end:?}: released at the delivery"
                );
                let go = s.admit_on(None, "Checkpoint reach: #cleanup. 0");
                assert_eq!(s.run(go), Run::Done(Oop::small_integer(0).unwrap()));
            }
            let ended = s.run(owner);
            assert!(
                match end {
                    End::Fatal => matches!(ended, Run::Error(_)),
                    _ => ended == Run::Terminated(Termination::Cancelled),
                },
                "{then}, {end:?}: {ended:?}"
            );
            assert!(s.registrations(key).is_empty(), "{then}, {end:?}");
            assert_eq!(s.lease_waiting(), 0, "{then}, {end:?}");
        }
    }
}
