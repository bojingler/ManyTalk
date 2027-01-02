//! The actor machinery the executor and the actor primitives share (ADR-017 B, C, E): message
//! objects, turn start, turn end, failure reports and runtime-side sends.
//!
//! Specification: §13.1–13.3 (one active turn, a fresh process per turn, turn initialization),
//! §14.1 (turn authority), §15.1–15.4 (acceptance, ordering, turn failure), Companion §2.2
//! (identity from acceptance, the process materialised lazily). The primitives live in
//! `mt-facilities::actors`; turn start and turn end belong here because the executor runs them.
//!
//! # A turn's life
//!
//! 1. **Acceptance** (`Ledger::accept_message`, under the actor's lock) gives the message a child
//!    record and the pid of its turn; an idle actor makes it active at once (`Accepted::Start`).
//! 2. **Turn start** ([`Interpreter::start_turn`], C.1) — by the sender of a message to an idle
//!    actor, by the worker that settled the previous turn, or by the spawner for the init
//!    message — materialises the turn's `Process` with that pid: turn authority over the actor's
//!    regions (`AuthorityContext::for_turn`), the record's cancellation word, fresh handlers and
//!    process-local state, the actor's pool and band, the actor's name as the process name. Its
//!    entry activation is `message runOn: target` (the behaviour; the behaviour class for the
//!    init message), and the process is spawned. A denied materialisation
//!    (`FaultOperation::ActorTurn` at `AfterChildAcceptance`) settles the record with a minimal
//!    `ApplicationExhaustion` failure (X-27.6.10-02) and ends the turn at once.
//! 3. **Settlement** is a child's (`Executor::settle`), with two turn rules at result assembly:
//!    the init turn's result becomes the behaviour, a one-way turn's result is dropped unvalidated.
//! 4. **Turn end** (`Interpreter::finish_turn`, C.4), after settlement proper and outside
//!    every `NoAllocZone`: a failed one-way turn is reported (C.6), a failed init turn closes the
//!    actor (E.1), then `Ledger::turn_ended` clears the active turn and starts the next queued
//!    message on this worker, waking the sender a freed slot was handed to.
//! 5. **Release** (ADR-017 amendment "M4 slice 0"): every accepted message holds its actor's
//!    record until it is done with — the executor releases a turn's hold once the turn's process
//!    is gone (`Executor::settle`), and the paths that settle a message without a turn (a denied
//!    start, a withdrawal, closing's drain) release it after the settlement. The last hold of a
//!    terminated actor reclaims the record (`Ledger::release_actor`); the slot is reused under
//!    the next generation, so the actor's reference, controls and regions keep an id that names
//!    nobody: sends fail `ActorUnavailable` before acceptance, `state` answers `#terminated`,
//!    and no later actor's turn has authority over the regions (§15.8).
//! 6. **Collection** (ADR-023 D.4; slice WS-W2.3): an idle, unheld actor past its init turn whose
//!    reference nothing reaches but its own state is reclaimed by the collection that finds it
//!    so. The ledger names such a record to the collection as an ephemeron root — its reference
//!    the key, its behaviour, name, reporter and environment the value part — through
//!    `trace_ledger`, the bridge between `mt-ledger`, which depends on `mt-core` alone, and
//!    `mt-heap`'s ephemeron roots, and after the fixpoint the holder `ActorRoots` hands the
//!    outcome to `Ledger::settle_actor_ephemerons`, which passes an unreached record to
//!    `Terminated` with nothing to drain and reclaims it as in step 5. A spawn that finds the
//!    table full collects once when the ledger counts such a record ([`prim_spawn`]).
//!
//! The hand-over H5 of ADR-015: the actor's lock orders a turn's end (`turn_ended` clears
//! `active`) before the next turn's start (`turn_ended` or `accept_message` sets it), and the
//! turn's process reaches its worker through the scheduler (H1), so everything one turn wrote
//! into the actor's regions is visible to the next turn on any worker.
//!
//! # Trusted stores and transactions (ADR-019 C.11)
//!
//! The actor machinery runs outside every transaction's attempt, so its trusted stores keep the
//! checked `rt_set_slot`, whose debug check holds them to that (§16.7.2, §17.2): turn start and
//! turn end run in the executor, after the settled turn's attempt was rolled back and detached;
//! spawning, sending, closing, the lifecycle state, a turn's entry send and the withdrawal of a
//! queued message run in primitives the effect gate refuses inside an attempt (`actorSpawn`,
//! `actorSend`, `actorClose`, `actorState`, `actorMessageRun`, `taskCancel`, `cancellationCancel`;
//! H.1–H.2, §16.6) — a turn never begins inside an attempt —; the reports and the host's sends run
//! from those paths. An attempt begun inside a turn reaches four primitives here: `actorName`,
//! `actorControlReference` and `actorCurrent` read runtime-protected handles whose fields are
//! fixed when they are made, and `actorCurrentControl` fills a control it allocates, in the
//! attempt's chunks.

use std::sync::Arc;

use mt_authority::boundary::{Mode, Receiving, Recipient, Violation, validate};
use mt_authority::{
    AuthorityContext, Carried, Domain, MessageWalk, Principal, RegionId, SubdivisionId, UnitId,
    validate_message,
};
use mt_core::layout::{
    actor_control, actor_failure_report, actor_message, actor_reference, actor_spec,
    cancellation_description, process_object, task_object, transfer_argument, transfer_receiver,
    transfer_result, transfer_unit, well_known_classes,
};
use mt_core::{
    ActorId, AllocationClass, ChildIdx, FaultOperation, InjectionPoint, Oop, Pid, PoolId, Tag,
};
use mt_heap::{
    AllocRequest, EphemeronRootHolder, EphemeronRoots, Heap, Held, Reached, Roots,
    SettledEphemeronRoot, Visit,
};
use mt_ledger::{
    ACTOR_VALUE_PART, Accepted, ActorEphemeron, ActorEphemerons, ActorInit, ActorState, Admission,
    ChildInit, Ledger, MessageKind, MinimalFailure, PendingAdmission, Plan, Queued, Reason,
    Refused, ResultMode, Settled, TurnEnd, flags as failure_flags,
};
use mt_process::{Cancellation, Process, Turn, WaitReason};

use crate::placeholders::global_names;
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{find_symbol, rt_bytes, rt_int, rt_set_slot, rt_slot, small, symbol_is};
use crate::unit_members::Afterwards;
use crate::{Interpreter, VmError};

/// The Symbols and selectors the actor machinery writes or sends without a process to allocate
/// in (turn start and end run in the executor): resolved from the image's symbol table when the
/// interpreter is created and interned by [`Interpreter::ensure_actor_symbols`] before an
/// acceptance when the image lacks one. `Oop::NULL` when unresolved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorSymbols {
    /// `runOn:`, the entry send of every turn (C.5).
    pub run_on: Oop,
    /// `newActorBehaviour:`, the selector of the init message (E.1).
    pub new_actor_behaviour: Oop,
    /// `actorFailure:`, the message a reporter receives (C.6).
    pub actor_failure: Oop,
    /// `#init`, `#send`, `#request` (`actor_message.KIND`).
    pub init: Oop,
    /// `#send`
    pub send: Oop,
    /// `#request`
    pub request: Oop,
    /// `#accepting`, `#closing`, `#terminated` (`actor_reference.STATE`).
    pub accepting: Oop,
    /// `#closing`
    pub closing: Oop,
    /// `#terminated`
    pub terminated: Oop,
    /// `#failed`, `#discarded` (`actor_failure_report.KIND`).
    pub failed: Oop,
    /// `#discarded`
    pub discarded: Oop,
    /// `#initialization`, what a report calls the start of an actor whose creator has a handle for it.
    pub initialization: Oop,
}

impl ActorSymbols {
    const NAMES: [&'static str; 12] = [
        "runOn:",
        "newActorBehaviour:",
        "actorFailure:",
        "init",
        "send",
        "request",
        "accepting",
        "closing",
        "terminated",
        "failed",
        "discarded",
        "initialization",
    ];

    fn slots(&mut self) -> [&mut Oop; 12] {
        [
            &mut self.run_on,
            &mut self.new_actor_behaviour,
            &mut self.actor_failure,
            &mut self.init,
            &mut self.send,
            &mut self.request,
            &mut self.accepting,
            &mut self.closing,
            &mut self.terminated,
            &mut self.failed,
            &mut self.discarded,
            &mut self.initialization,
        ]
    }

    /// Looks every Symbol up in the image's symbol table (no allocation).
    pub(crate) fn resolve(&mut self, heap: &Heap, interp: &Interpreter) {
        for (slot, name) in self.slots().into_iter().zip(Self::NAMES) {
            if slot.is_null() {
                *slot = find_symbol(heap, interp, name).unwrap_or(Oop::NULL);
            }
        }
    }

    /// Whether every Symbol is resolved.
    pub fn is_complete(&mut self) -> bool {
        self.slots().iter().all(|s| !s.is_null())
    }

    /// Visits every Symbol (the interpreter's roots).
    pub(crate) fn trace(&mut self, visitor: &mut dyn FnMut(&mut Oop)) {
        for slot in self.slots() {
            visitor(slot);
        }
    }

    /// The `KIND` Symbol of a message.
    pub fn kind(&self, kind: MessageKind) -> Oop {
        match kind {
            MessageKind::Init => self.init,
            MessageKind::Send => self.send,
            MessageKind::Request => self.request,
        }
    }

    /// The `STATE` Symbol of an actor.
    pub fn state(&self, state: ActorState) -> Oop {
        match state {
            ActorState::Accepting => self.accepting,
            ActorState::Closing => self.closing,
            ActorState::Terminated => self.terminated,
        }
    }
}

/// Why a runtime-side send ([`Interpreter::deliver_actor_message`]) accepted nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undelivered {
    /// The actor no longer accepts messages, or the id names none.
    Unavailable,
    /// Its mailbox is full (a runtime send never waits).
    Full,
    /// The ledger or the fault hook refused the record.
    Exhausted,
    /// An argument is not admissible for the actor.
    Inadmissible,
}

impl Interpreter {
    /// The actor symbols of this interpreter.
    pub fn actor_symbols(&self) -> ActorSymbols {
        self.actor_symbols
    }

    /// Interns the actor Symbols the image lacks (allocates in `process`'s context; called
    /// before an acceptance so that turn start and turn end find them).
    pub fn ensure_actor_symbols(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<(), VmError> {
        let mut symbols = self.actor_symbols;
        if symbols.is_complete() || self.well_known_class(well_known_classes::SYMBOL).is_none() {
            return Ok(());
        }
        symbols.resolve(heap, self);
        self.actor_symbols = symbols;
        for (i, name) in ActorSymbols::NAMES.iter().enumerate() {
            if self.actor_symbols.slots()[i].is_null() {
                let symbol = self.intern(heap, process, name.as_bytes())?;
                *self.actor_symbols.slots()[i] = symbol;
            }
        }
        Ok(())
    }

    /// A resolved actor Symbol, looked up afresh when this interpreter has not resolved it (a
    /// sibling created before another worker interned it); `nil` when the image lacks it.
    pub(crate) fn actor_symbol(&mut self, heap: &Heap, pick: impl Fn(&ActorSymbols) -> Oop) -> Oop {
        if pick(&self.actor_symbols).is_null() {
            let mut symbols = self.actor_symbols;
            symbols.resolve(heap, self);
            self.actor_symbols = symbols;
        }
        let symbol = pick(&self.actor_symbols);
        if symbol.is_null() { self.nil } else { symbol }
    }

    /// The actor an `ActorReference` names, if `oop` is one — whether or not the actor's record
    /// still exists: the id of a reclaimed actor names nobody, so `Ledger::with_actor` answers
    /// `None` for it and the caller treats the actor as terminated (§15.8; ADR-017 amendment
    /// "M4 slice 0").
    pub fn actor_of_reference(&self, heap: &Heap, oop: Oop) -> Option<ActorId> {
        // Slice WS-K34: the runtime's own reference (runtime-protected), never a look-alike.
        if !self.is_instance_of_well_known(heap, oop, well_known_classes::ACTOR_REFERENCE)
            || heap.len(oop) < actor_reference::SLOT_COUNT
            || heap.tag(oop) != Tag::RUNTIME
        {
            return None;
        }
        read_actor_id(heap, oop, actor_reference::ACTOR)
    }

    /// The actor whose turn `process` runs (§14.1), if any.
    pub fn turn_actor(&self, process: &Process) -> Option<ActorId> {
        process.authority.actor
    }

    /// Allocates an `actor_message` (Tag::RUNTIME, `AllocationClass::Admission`; ADR-017 B.2
    /// step 5) with a runtime-protected Array of the `count` arguments the caller keeps at
    /// `self.scratch[arguments_slot..]` (read afresh after the allocation, which is a GC point);
    /// `selector` stays rooted the same way at `self.scratch[selector_slot]`. Behind the arguments the
    /// caller keeps `told` words, what the message tells of its sender (`push_sender`).
    #[allow(clippy::too_many_arguments)]
    pub fn new_actor_message(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        selector_slot: usize,
        arguments_slot: usize,
        count: usize,
        told: usize,
        kind: MessageKind,
        sender: Pid,
    ) -> Result<Oop, VmError> {
        let array_class = self.require_class(well_known_classes::ARRAY)?;
        let message_class = self.require_class(well_known_classes::ACTOR_MESSAGE)?;
        let mut request = AllocRequest::pointers(array_class, count).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let copy = self.alloc_rooted(heap, roots, request)?;
        for i in 0..count {
            rt_set_slot(heap, copy, i, self.scratch[arguments_slot + i])?;
        }
        let mark = self.scratch.len();
        self.scratch.push(copy);
        let slots = actor_message::SLOT_COUNT + told;
        let mut request = AllocRequest::pointers(message_class, slots).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let message = self.alloc_rooted(heap, roots, request);
        let copy = self.scratch[mark];
        self.scratch.truncate(mark);
        let message = message?;
        let kind = self.actor_symbol(heap, |s| s.kind(kind));
        rt_set_slot(
            heap,
            message,
            actor_message::SELECTOR,
            self.scratch[selector_slot],
        )?;
        rt_set_slot(heap, message, actor_message::ARGUMENTS, copy)?;
        rt_set_slot(heap, message, actor_message::KIND, kind)?;
        rt_set_slot(
            heap,
            message,
            actor_message::SENDER,
            small(sender.as_small()),
        )?;
        for i in 0..told {
            let word = self.scratch[arguments_slot + count + i];
            rt_set_slot(heap, message, actor_message::SLOT_COUNT + i, word)?;
        }
        Ok(message)
    }

    /// Pushes what a message to `aid` tells of its sender onto the scratch stack, `binding, value` pairs,
    /// and answers how many words: the process's `ChangeJournalBinding`s, who it changes code for and for
    /// which workspace. The receiver's turn reads them ([`prim_sender_binding`]), so that it needn't
    /// believe an argument. A value that may not cross to the actor is left out.
    fn push_sender(&mut self, heap: &Heap, process: &Process, aid: ActorId) -> usize {
        if process.dyn_bindings.is_empty() {
            return 0;
        }
        let Some(class) = self.global_class_object(heap, "ChangeJournalBinding") else {
            return 0;
        };
        let before = self.scratch.len();
        for &(key, value) in &process.dyn_bindings {
            let recipient = Recipient::Actor(aid);
            let crosses = || {
                let mode = Mode::RepeatedSharing;
                validate(heap, &self.authority, value, recipient, mode)
                    .verdict
                    .is_ok()
            };
            if self.class_of(heap, key).ok() == Some(class) && crosses() {
                self.scratch.extend([key, value]);
            }
        }
        self.scratch.len() - before
    }

    /// Starts the turn of `queued`, the message the actor's lock just made active (ADR-017
    /// C.1). `roots` are the caller's live processes (the sender, the spawner), kept alive
    /// across the allocation of the turn's `Process` object. A materialisation the runtime
    /// denies settles the message with a minimal failure and ends the turn, starting the next
    /// one, until a turn starts or none is queued.
    pub fn start_turn(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        aid: ActorId,
        queued: Queued,
    ) -> Result<(), VmError> {
        let mut queued = queued;
        let mut fault = None;
        loop {
            // A broken layout is a fault of this message only: the actor must not stay with an
            // active turn that exists nowhere, so the message settles like a denied one.
            let reason = match self.materialise_turn(heap, roots, aid, queued) {
                Ok(true) => break,
                Ok(false) => Reason::ApplicationExhaustion,
                Err(error) => {
                    fault.get_or_insert(error);
                    Reason::VmFault
                }
            };
            // X-27.6.10-02: the accepted message settles with a minimal failure and its turn
            // never runs application code; the actor goes on with the next message.
            let failed = Settled::Failed(
                Oop::NULL,
                MinimalFailure::new(reason, queued.pid.0).with_flag(failure_flags::DETAIL_OMITTED),
            );
            self.settle_record(heap, queued.idx, failed);
            self.ledger.with_actor(aid, |r| r.failures += 1);
            let ended = self.ledger.turn_ended(aid, queued.idx);
            // The denied message is done with: its hold goes (the last of a terminated actor
            // reclaims the record; ADR-017 amendment "M4 slice 0").
            self.ledger.release_actor(aid, 1);
            match ended {
                TurnEnd::Next { next, wake } => {
                    if let Some(pid) = wake {
                        self.sched.wake(pid);
                    }
                    queued = next;
                }
                TurnEnd::Idle | TurnEnd::Terminated | TurnEnd::Stale => break,
            }
        }
        fault.map_or(Ok(()), Err)
    }

    /// Starts the init turn of a fresh actor in its spawner's primitive (E.1). A start the
    /// runtime denies is an init failure (the A4.7 review): the init message settles with a
    /// minimal failure, the failure is reported `#failed` and the actor closes, its turn end
    /// establishing `Terminated` — exactly as when `newActorBehaviour:` fails — so a spawn never
    /// leaves an actor accepting with its class as the behaviour. `process` (the spawner) is the
    /// allocation context of the report and of the closing.
    fn start_init_turn(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        aid: ActorId,
        queued: Queued,
    ) -> Result<(), VmError> {
        let started = {
            let mut roots: [&mut dyn Roots; 1] = [&mut *process];
            self.materialise_turn(heap, &mut roots, aid, queued)
        };
        let (reason, fault) = match started {
            Ok(true) => return Ok(()),
            Ok(false) => (Reason::ApplicationExhaustion, Ok(())),
            Err(error) => (Reason::VmFault, Err(error)),
        };
        let failed = Settled::Failed(
            Oop::NULL,
            MinimalFailure::new(reason, queued.pid.0).with_flag(failure_flags::DETAIL_OMITTED),
        );
        let handle = self.ledger.with_child(queued.idx, |r| r.handle);
        let observed = handle.is_some_and(|handle| !handle.is_null());
        self.settle_record(heap, queued.idx, failed);
        self.ledger.with_actor(aid, |r| r.failures += 1);
        // The message is still the active turn: its selector is read from the record (the
        // materialisation allocated, a GC point). No exception has told of this failure.
        let selector = self.what_failed(heap, aid, observed);
        let kind = self.actor_symbol(heap, |s| s.failed);
        let reported = {
            let mut roots: [&mut dyn Roots; 1] = [&mut *process];
            self.report(heap, &mut roots, aid, queued.pid, selector, kind, Oop::NULL)
        };
        let closed = self.close_actor(heap, process, aid);
        let ended = self.ledger.turn_ended(aid, queued.idx);
        debug_assert!(
            matches!(ended, TurnEnd::Terminated),
            "a closing actor with nothing queued terminates at its turn end"
        );
        // The init message is done with: its hold was the last, so the record goes.
        self.ledger.release_actor(aid, 1);
        fault.and(reported).and(closed)
    }

    /// Settles a message's record without a process (a denied turn start, a withdrawn or
    /// drained message): the outcome is published into the handle and the waiters are woken,
    /// inside the ledger's `NoAllocZone`. A request in transfer mode (D.1) fails or cancels its
    /// endpoint first, so its claimer learns the outcome too. Answers whether the record was
    /// live.
    pub fn settle_record(&mut self, heap: &mut Heap, idx: ChildIdx, outcome: Settled) -> bool {
        if let Some((mt_ledger::ResultMode::Transfer(ep), pid)) =
            self.ledger.with_child(idx, |r| (r.result_mode, r.pid))
        {
            self.end_endpoint(heap, ep, &outcome, pid);
        }
        let ledger = Arc::clone(&self.ledger);
        let sched = Arc::clone(&self.sched);
        let interp: &Interpreter = self;
        ledger.settle_child(
            idx,
            outcome,
            |handle, outcome, origin| interp.publish_outcome(heap, handle, outcome, origin),
            |waiters| sched.wake_all(waiters),
        )
    }

    /// The endpoint side of a transfer-mode request settled without publishing (ADR-017 D.1;
    /// allocation-free): takes the producer's endpoint step (`take_endpoint_step`) and wakes the
    /// claimers (§4.19.3, §4.20.3). The executor's `settle_endpoint` does the same for a turn that
    /// ran.
    pub fn end_endpoint(
        &mut self,
        heap: &mut Heap,
        ep: mt_core::EndpointIdx,
        settled: &Settled,
        producer: Pid,
    ) {
        if let Some(mut waiters) = self.take_endpoint_step(heap, ep, settled, producer) {
            self.sched.wake_all(&mut waiters);
        }
    }

    /// The region, unit and root a `TransferResult` names (a transfer-mode result, C.3), or `None` for
    /// anything else.
    pub fn transfer_result_parts(
        &self,
        heap: &Heap,
        result: Oop,
    ) -> Option<(RegionId, UnitId, Oop)> {
        // Slice WS-RG: the runtime's own descriptor (read-only, as `transferResultCreate` leaves
        // it), never a `basicNew` look-alike.
        if !self.is_instance_of_well_known(heap, result, well_known_classes::TRANSFER_RESULT)
            || heap.len(result) < transfer_result::SLOT_COUNT
            || heap.tag(result) != Tag::VALUE
        {
            return None;
        }
        let unit = rt_slot(heap, result, transfer_result::UNIT).ok()?;
        let root = rt_slot(heap, result, transfer_result::ROOT).ok()?;
        let (region, unit) = self.transfer_unit_parts(heap, unit)?;
        Some((region, unit, root))
    }

    /// The region and the unit id a `TransferUnit` the runtime made names, or `None` for anything
    /// else. `transferUnitDefine` leaves its descriptor read-only (`Tag::VALUE`), which no program
    /// can give an instance of the class, so a `TransferUnit basicNew` over slots of its maker's
    /// choice is none (slice WS-RG; §4.17.1, §28.2).
    pub fn transfer_unit_parts(&self, heap: &Heap, unit: Oop) -> Option<(RegionId, UnitId)> {
        if !self.is_instance_of_well_known(heap, unit, well_known_classes::TRANSFER_UNIT)
            || heap.len(unit) < transfer_unit::SLOT_COUNT
            || heap.tag(unit) != Tag::VALUE
        {
            return None;
        }
        let descriptor = rt_slot(heap, unit, transfer_unit::REGION).ok()?;
        let region = self.region_of_descriptor(heap, descriptor)?;
        let unit_id = rt_int(heap, unit, transfer_unit::UNIT).ok()?;
        Some((region, UnitId(u64::try_from(unit_id).ok()?)))
    }

    /// A read-only `CancellationDescription` (`AllocationClass::Reporting`) for a cancellation
    /// of the logical process `origin`, allocated by `process`; the minimal record with
    /// `CANCEL_INCORPORATED` packed into a SmallInteger when it cannot be allocated (§27.6.4).
    pub fn new_cancellation_description(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        origin: Pid,
    ) -> Result<Oop, VmError> {
        let fallback = Oop::small_integer(
            MinimalFailure::new(Reason::EncodingExhaustion, origin.0)
                .with_flag(failure_flags::DETAIL_OMITTED)
                .with_flag(failure_flags::CANCEL_INCORPORATED)
                .pack(),
        )
        .unwrap_or(self.nil);
        let Some(class) = self.well_known_class(well_known_classes::CANCELLATION_DESCRIPTION)
        else {
            return Ok(fallback);
        };
        let Ok(tag) = self.runtime_tag(process) else {
            return Ok(fallback);
        };
        let request = AllocRequest::pointers(class, cancellation_description::SLOT_COUNT)
            .with_tag(tag)
            .for_runtime()
            .in_class(AllocationClass::Reporting);
        let description = match self.alloc(heap, process, request) {
            Ok(description) => description,
            Err(VmError::Allocation(_)) => return Ok(fallback),
            Err(e) => return Err(e),
        };
        rt_set_slot(
            heap,
            description,
            cancellation_description::REASON,
            self.nil,
        )?;
        rt_set_slot(
            heap,
            description,
            cancellation_description::ORIGIN,
            small(origin.as_small()),
        )?;
        heap.set_tag(description, Tag::VALUE);
        Ok(description)
    }

    /// `Task >> cancel` and `CancellationCapability >> cancel` on the record `idx` (§15.6;
    /// ADR-017 D.2, ADR-011 B.4): a message whose turn has not started is withdrawn — removed
    /// from its actor's FIFO, its record settled `Cancelled` with a fresh
    /// `CancellationDescription` (allocated before the withdrawal, outside the zone), its queue
    /// slot handed to a waiting sender — so it never starts; any other live record — a child,
    /// an active turn — has its cancellation requested and its process woken, which delivers it
    /// cooperatively at the next cancellation point; a terminal record is a no-op. Answers
    /// whether the record was still live.
    pub fn cancel_record(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        idx: ChildIdx,
    ) -> Result<bool, VmError> {
        if let Some(aid) = self.ledger.actor_of(idx)
            && self
                .ledger
                .with_actor(aid, |r| r.queue.iter().any(|q| q.idx == idx))
                .unwrap_or(false)
        {
            let origin = self.ledger.producer_of(idx).unwrap_or(Pid(0));
            let mark = self.scratch.len();
            let description = self.new_cancellation_description(heap, process, origin)?;
            self.scratch.push(description);
            if let Some((_, wake)) = self.ledger.withdraw(aid, idx) {
                self.ledger.with_child(idx, |r| {
                    r.cancel_recorded
                        .store(true, std::sync::atomic::Ordering::Release);
                });
                let description = self.scratch[mark];
                self.scratch.truncate(mark);
                self.settle_record(heap, idx, Settled::Cancelled(description));
                // The withdrawn message is done with (ADR-017 amendment "M4 slice 0").
                self.ledger.release_actor(aid, 1);
                if let Some(sender) = wake {
                    self.sched.wake(sender);
                }
                return Ok(true);
            }
            // The turn started meanwhile: cooperative cancellation below.
            self.scratch.truncate(mark);
        }
        match self.ledger.request_cancel(idx) {
            mt_ledger::CancelOutcome::Requested(pid) => {
                self.sched.wake(pid);
                Ok(true)
            }
            mt_ledger::CancelOutcome::NoOpTerminal => Ok(false),
        }
    }

    /// Materialises and spawns the turn process of `queued` (C.1); `false` when the runtime
    /// denies the materialisation (the caller settles the record).
    fn materialise_turn(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        aid: ActorId,
        queued: Queued,
    ) -> Result<bool, VmError> {
        let Some((home, pool, band, initialized)) = self.ledger.with_actor(aid, |r| {
            (r.regions.first().copied(), r.pool, r.band, r.initialized)
        }) else {
            return Ok(false);
        };
        // Only the init turn runs before the behaviour exists: no other turn ever runs on the
        // behaviour's class (the A4.7 review; unreachable while a failed init closes the actor).
        if !initialized && queued.kind != MessageKind::Init {
            return Ok(false);
        }
        let Some(home) = home.map(RegionId) else {
            return Ok(false);
        };
        let Some((requested, result_mode, handle)) = self.ledger.with_child(queued.idx, |r| {
            (Arc::clone(&r.requested), r.result_mode, r.handle)
        }) else {
            // The record settled already (nothing can, while it is active): nothing to run.
            return Ok(true);
        };
        if self
            .ledger
            .check(
                InjectionPoint::AfterChildAcceptance,
                AllocationClass::Application,
                FaultOperation::ActorTurn,
            )
            .is_err()
        {
            return Ok(false);
        }
        let tag = self.authority.root_tag(home);
        let pid = queued.pid;
        let ctx = AuthorityContext::for_turn(pid.0, home, SubdivisionId(tag.0), aid);
        let mut process = Process::new(pid.0, Oop::NULL, ctx);
        process.cancel = Cancellation::with_handle(requested);
        process.child = Some(queued.idx);
        // A request in transfer mode publishes the turn's TransferResult into escrow for the
        // requester's receiver, exactly as a transfer-mode child (ADR-017 D.1).
        if let mt_ledger::ResultMode::Transfer(ep) = result_mode {
            process.transfer_endpoint = Some(ep);
        }
        process.priority = band;
        process.turn = Some(Turn {
            actor: aid,
            kind: queued.kind,
            observed: queued.kind == MessageKind::Request || !handle.is_null(),
        });
        if let Some(class) = self.well_known_class(well_known_classes::PROCESS) {
            // Runtime-protected, as every `Process` object (ADR-018 G.2, Companion §2.1): the
            // turn's process allocates in its actor's home region, its `Process` object does not.
            let request =
                AllocRequest::pointers(class, process_object::SLOT_COUNT).with_tag(Tag::RUNTIME);
            let object = {
                struct Both<'a, 'b>(&'a mut [&'b mut dyn Roots], &'a mut Process);
                impl Roots for Both<'_, '_> {
                    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
                        for r in self.0.iter_mut() {
                            r.trace(visit, visitor);
                        }
                        self.1.trace(visit, visitor);
                    }

                    fn held(&mut self, see: &mut dyn FnMut(Held)) {
                        self.0.iter_mut().for_each(|r| r.held(see));
                        self.1.held(see);
                    }

                    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(Reached) -> bool) {
                        self.0.iter_mut().for_each(|r| r.recall(nil, reaches));
                        self.1.recall(nil, reaches);
                    }
                }
                let mut both = Both(roots, &mut process);
                let mut all: [&mut dyn Roots; 1] = [&mut both];
                match self.alloc_rooted(heap, &mut all, request) {
                    Ok(object) => object,
                    Err(VmError::Allocation(_)) => return Ok(false),
                    Err(e) => return Err(e),
                }
            };
            let name = self.ledger.with_actor(aid, |r| r.name).unwrap_or(Oop::NULL);
            rt_set_slot(heap, object, process_object::PID, small(pid.as_small()))?;
            if name.is_reference() {
                rt_set_slot(heap, object, process_object::NAME, name)?;
            }
            rt_set_slot(heap, object, process_object::BAND, small(i64::from(band)))?;
            process.object = object;
        }
        // §13.3: a turn receives the dynamic bindings of its actor's declared initialization
        // environment (ADR-017 C.3, open question 5's "when a use appears"; slice WS-MV3b): the
        // pairs `{ binding. value }` the init turn declared (`prim_declare_environment`), read
        // afresh after the allocation above, so that a child the turn creates inherits them too.
        let environment = self
            .ledger
            .with_actor(aid, |r| r.environment)
            .unwrap_or(Oop::NULL);
        // An Array of an odd length is what the spawner offered the init turn to declare, not
        // a declaration (`prim_spawn`): nothing of it is bound, and a later turn drops it, so
        // that the record holds none of the spawner's values longer than its init turn.
        if environment.is_reference() && environment != self.nil {
            let len = heap.len(environment);
            if len.is_multiple_of(2) {
                for i in 0..len / 2 {
                    let key = rt_slot(heap, environment, 2 * i)?;
                    let value = rt_slot(heap, environment, 2 * i + 1)?;
                    process.bind(key, value);
                }
            } else if queued.kind != MessageKind::Init {
                let nil = self.nil;
                self.ledger.with_actor(aid, |r| r.environment = nil);
            }
        }
        // The entry activation `message runOn: target` (C.5): read afresh from the record —
        // the allocation above is a GC point — and activated without a send that could
        // allocate, so the caller's roots need no further protection.
        let Some((message, target)) = self
            .ledger
            .with_actor(aid, |r| (r.active.map(|a| a.message), r.behaviour))
        else {
            return Ok(false);
        };
        let Some(message) = message else {
            return Ok(false);
        };
        let run_on = self.actor_symbol(heap, |s| s.run_on);
        let class = self.class_of(heap, message)?;
        let Some(method) = self.lookup_method(heap, class, run_on)? else {
            return Err(VmError::MissingSelector("runOn:"));
        };
        process.stack.push(message);
        process.stack.push(target);
        crate::send::activate_method(
            self,
            heap,
            &mut process,
            method,
            1,
            mt_process::Marker::None,
        )?;
        self.sched.spawn(Box::new(process), band, pool);
        Ok(true)
    }

    /// What a report says has failed, while the turn is the active one: the selector of its message, or `#initialization` for
    /// a start of which the creator has a handle (§15.12.1). `newActorBehaviour:` is nothing that it has written.
    fn what_failed(&mut self, heap: &Heap, aid: ActorId, start_observed: bool) -> Oop {
        if start_observed {
            return self.actor_symbol(heap, |s| s.initialization);
        }
        (self.ledger)
            .with_actor(aid, |r| r.active.map(|a| a.message))
            .flatten()
            .and_then(|m| rt_slot(heap, m, actor_message::SELECTOR).ok())
            .unwrap_or(self.nil)
    }

    /// Whether the failure of the start `turn` has been told where the default reporter would tell it again: an exception that
    /// nobody has handled is reported as it ends the process, with its place. A reporter that the creator has named is told of
    /// every failure (§15.4), and every other failure is told by the reporter alone: a receiver that is none, for
    /// example. So no failed start is silent, whether or not anybody asks the handle.
    fn has_told_of_the_start(&self, process: &Process, turn: Turn) -> bool {
        let told = matches!(
            process.state,
            mt_process::ProcessState::Terminated(mt_process::Termination::Unhandled(_))
        );
        let named = self.ledger.with_actor(turn.actor, |r| r.reporter_named);
        turn.observed && told && named == Some(false)
    }

    /// The turn end of ADR-017 C.4, after settlement proper (no zone is armed): `failure` is
    /// the safe `FailureDescription` of a turn that settled `Failed` (`Oop::NULL` for a minimal
    /// one), `None` when the turn did not fail. A failed one-way turn is reported (C.6), a
    /// failed init turn closes the actor and is reported (E.1); then the next queued message
    /// becomes the active turn and starts on this worker. `process` is the settled turn's
    /// process, the allocation context of the reports and of a closing; it stays rooted across
    /// every allocation here.
    pub(crate) fn finish_turn(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        turn: Turn,
        idx: ChildIdx,
        failure: Option<Oop>,
    ) -> Result<(), VmError> {
        let aid = turn.actor;
        let pid = Pid(process.pid);
        // The turn ends whatever reporting meets: an error is answered after the next turn
        // started, never instead of it.
        let mut fault = Ok(());
        if let Some(description) = failure {
            self.ledger.with_actor(aid, |r| r.failures += 1);
            if turn.kind != MessageKind::Request && !self.has_told_of_the_start(process, turn) {
                let selector = self.what_failed(heap, aid, turn.observed);
                let failed = self.actor_symbol(heap, |s| s.failed);
                let mut roots: [&mut dyn Roots; 1] = [&mut *process];
                fault = self.report(heap, &mut roots, aid, pid, selector, failed, description);
            }
        }
        // An actor without a receiver can run no turn (§15.12.3): its initialization failed, or was cancelled.
        if turn.kind == MessageKind::Init
            && self.ledger.with_actor(aid, |r| r.initialized) != Some(true)
        {
            let closed = self.close_actor(heap, process, aid);
            fault = fault.and(closed);
        }
        match self.ledger.turn_ended(aid, idx) {
            TurnEnd::Next { next, wake } => {
                if let Some(sender) = wake {
                    self.sched.wake(sender);
                }
                let mut roots: [&mut dyn Roots; 1] = [process];
                let started = self.start_turn(heap, &mut roots, aid, next);
                fault.and(started)
            }
            TurnEnd::Idle | TurnEnd::Stale | TurnEnd::Terminated => fault,
        }
    }

    /// The `ActorTerminated` failure that drained requests settle with (§15.5, §15.7 step 4;
    /// ADR-017 E.2): a fresh `ActorTerminated` exception encoded by the trusted encoder in
    /// `process`'s context, outside every zone; the minimal record when nothing can be
    /// allocated (§27.6.4).
    fn actor_terminated_failure(&mut self, heap: &mut Heap, process: &mut Process) -> Settled {
        let minimal = MinimalFailure::new(Reason::EncodingExhaustion, process.pid)
            .with_flag(failure_flags::DETAIL_OMITTED);
        let Some(class) = self.well_known_class(well_known_classes::ACTOR_TERMINATED) else {
            return Settled::Failed(Oop::NULL, minimal);
        };
        let Ok(exception) = self.new_exception(
            heap,
            process,
            class,
            "the actor terminated before the request's turn started",
        ) else {
            return Settled::Failed(Oop::NULL, minimal);
        };
        match self.failure_encoder {
            Some(encode) => match encode(self, heap, process, exception.into(), None, false) {
                Ok(Some(description)) => Settled::Failed(description, minimal),
                Ok(None) | Err(_) => Settled::Failed(Oop::NULL, minimal),
            },
            None => Settled::Failed(Oop::NULL, minimal),
        }
    }

    /// Linearizes `Closing` (§15.7; ADR-017 E.2) and performs its steps: the pending senders
    /// are woken to learn `ActorUnavailable` (step 1); the queued messages never start (step
    /// 2): drained requests settle `Failed` with one shared `ActorTerminated` description (step
    /// 4, allocated in `process`'s context before the zone), drained one-way messages settle and
    /// are reported `#discarded` (step 5); the active turn's cancellation is requested (step 3)
    /// and its end establishes `Terminated` (step 7, at once without one). An actor that is
    /// already closing or terminated is left as it is.
    pub fn close_actor(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        aid: ActorId,
    ) -> Result<(), VmError> {
        let mut drained = Vec::new();
        let close = self.ledger.close_actor(aid, &mut drained);
        if !close.transitioned {
            return Ok(());
        }
        // The drained messages left the ledger's roots: they are rooted here before anything
        // is allocated.
        let mark = self.scratch.len();
        self.scratch.extend(drained.iter().map(|q| q.message));
        for sender in &close.wake {
            self.sched.wake(*sender);
        }
        let mut fault = Ok(());
        if drained.iter().any(|q| q.kind == MessageKind::Request) {
            let failed = self.actor_terminated_failure(heap, process);
            self.scratch.push(failed.payload());
            for queued in drained.iter().filter(|q| q.kind == MessageKind::Request) {
                let description = self.scratch[mark + drained.len()];
                let outcome = match failed {
                    Settled::Failed(_, minimal) => Settled::Failed(description, minimal),
                    other => other,
                };
                self.settle_record(heap, queued.idx, outcome);
            }
        }
        for (i, queued) in drained.iter().enumerate() {
            if queued.kind == MessageKind::Request {
                continue;
            }
            // Looked up afresh: the report before allocated, a GC point (the A4.7 review).
            let discarded = self.actor_symbol(heap, |s| s.discarded);
            // A one-way message settled without execution (§15.3): nobody observes its
            // record, whose outcome is a cancellation.
            self.settle_record(heap, queued.idx, Settled::Cancelled(Oop::NULL));
            self.ledger.with_actor(aid, |r| r.discarded += 1);
            let selector =
                rt_slot(heap, self.scratch[mark + i], actor_message::SELECTOR).unwrap_or(self.nil);
            let mut roots: [&mut dyn Roots; 1] = [&mut *process];
            let reported = self.report(
                heap,
                &mut roots,
                aid,
                queued.pid,
                selector,
                discarded,
                Oop::NULL,
            );
            fault = fault.and(reported);
        }
        self.scratch.truncate(mark);
        if let Some((idx, _)) = close.active
            && let mt_ledger::CancelOutcome::Requested(pid) = self.ledger.request_cancel(idx)
        {
            self.sched.wake(pid);
        }
        // The drained messages are done with; an actor that terminated at once (no active
        // turn) is reclaimed here once nothing else holds it (ADR-017 amendment "M4 slice 0").
        let drained = u32::try_from(drained.len()).unwrap_or(u32::MAX);
        self.ledger.release_actor(aid, drained);
        fault
    }

    /// Reports a failed (`kind` `#failed`) or discarded (`#discarded`) one-way message of actor
    /// `aid` to its reporter (§15.4; ADR-017 C.6): an `actorFailure:` send of a fresh read-only
    /// `ActorFailureReport` to the reporter actor; without a reporter, one line on the host's
    /// transcript device. Since WS-E4 the corpus gives every actor spawned without a reporter
    /// the `Transcript` service as its reporter (`Actor class >> withDefaultReporter:`, ADR-017
    /// open question 9), so the line is the fallback of the actors spawned before the service
    /// (the early boot phase) and of the service itself. A report that cannot be delivered —
    /// the reporter is the failing actor itself, closed, full, or the ledger is exhausted — is
    /// dropped and counted.
    #[allow(clippy::too_many_arguments)]
    pub fn report(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        aid: ActorId,
        sender: Pid,
        selector: Oop,
        kind: Oop,
        description: Oop,
    ) -> Result<(), VmError> {
        let reporter = self
            .ledger
            .with_actor(aid, |r| r.reporter)
            .unwrap_or(Oop::NULL);
        // A reporter that terminated — its record reclaimed or not — refuses the report, which
        // is dropped and counted below; only an actor without a reporter writes the device.
        let reporter_aid = if reporter.is_reference() && reporter != self.nil {
            self.actor_of_reference(heap, reporter)
        } else {
            None
        };
        let Some(reporter_aid) = reporter_aid else {
            let line = self.report_line(heap, aid, selector, kind, description);
            self.in_host_rooted(heap, roots, |host| host.transcript_write(line.as_bytes()));
            return Ok(());
        };
        if reporter_aid == aid {
            self.ledger.with_actor(aid, |r| r.reports_dropped += 1);
            return Ok(());
        }
        let Some(class) = self.well_known_class(well_known_classes::ACTOR_FAILURE_REPORT) else {
            self.ledger.with_actor(aid, |r| r.reports_dropped += 1);
            return Ok(());
        };
        let mark = self.scratch.len();
        self.scratch.push(selector);
        self.scratch.push(kind);
        self.scratch.push(description);
        let request = AllocRequest::pointers(class, actor_failure_report::SLOT_COUNT)
            .with_tag(Tag::RUNTIME)
            .in_class(AllocationClass::Reporting);
        let report = match self.alloc_rooted(heap, roots, request) {
            Ok(report) => report,
            Err(VmError::Allocation(_)) => {
                self.scratch.truncate(mark);
                self.ledger.with_actor(aid, |r| r.reports_dropped += 1);
                return Ok(());
            }
            Err(e) => {
                self.scratch.truncate(mark);
                return Err(e);
            }
        };
        let nil = self.nil;
        let or_nil = |oop: Oop| if oop.is_null() { nil } else { oop };
        let reference = self.ledger.with_actor(aid, |r| r.reference).unwrap_or(nil);
        rt_set_slot(heap, report, actor_failure_report::ACTOR, reference)?;
        rt_set_slot(
            heap,
            report,
            actor_failure_report::SELECTOR,
            or_nil(self.scratch[mark]),
        )?;
        rt_set_slot(
            heap,
            report,
            actor_failure_report::KIND,
            or_nil(self.scratch[mark + 1]),
        )?;
        rt_set_slot(
            heap,
            report,
            actor_failure_report::DESCRIPTION,
            or_nil(self.scratch[mark + 2]),
        )?;
        heap.set_tag(report, Tag::VALUE);
        self.scratch.truncate(mark);
        let selector = self.actor_symbol(heap, |s| s.actor_failure);
        match self.deliver_actor_message(heap, roots, reporter_aid, selector, &[report], sender)? {
            Ok(()) => {}
            Err(_) => {
                self.ledger.with_actor(aid, |r| r.reports_dropped += 1);
            }
        }
        Ok(())
    }

    /// The transcript line of a report without a reporter.
    fn report_line(
        &self,
        heap: &Heap,
        aid: ActorId,
        selector: Oop,
        kind: Oop,
        description: Oop,
    ) -> String {
        let text = |oop: Oop| -> Option<String> {
            (oop.is_reference() && heap.format(oop) == mt_core::Format::Bytes)
                .then(|| String::from_utf8_lossy(heap.bytes(oop)).into_owned())
        };
        let name = self
            .ledger
            .with_actor(aid, |r| r.name)
            .and_then(text)
            // The `Transcript` service's format (`TranscriptService >> lineFor:`): a table slot
            // is reused once its actor is reclaimed, so it names nobody in particular.
            .map_or_else(|| "actor (unnamed)".to_owned(), |n| format!("actor '{n}'"));
        let selector = text(selector).unwrap_or_else(|| "?".to_owned());
        let kind = text(kind).unwrap_or_else(|| "failed".to_owned());
        let mut line = format!("{name}: #{selector} {kind}");
        if description.is_reference()
            && heap.format(description).holds_oops()
            && heap.len(description) > mt_core::layout::failure_description::MESSAGE_TEXT
        {
            let tag = rt_slot(heap, description, mt_core::layout::failure_description::TAG)
                .ok()
                .and_then(text);
            let message = rt_slot(
                heap,
                description,
                mt_core::layout::failure_description::MESSAGE_TEXT,
            )
            .ok()
            .and_then(|m| {
                rt_bytes(heap, m)
                    .ok()
                    .map(|b| String::from_utf8_lossy(b).into_owned())
            });
            if let Some(tag) = tag {
                line.push_str(": ");
                line.push_str(&tag);
            }
            if let Some(message) = message {
                line.push_str(": ");
                line.push_str(&message);
            }
        }
        line.push('\n');
        line
    }

    /// A one-way send made by the runtime (a report, a host-side send; ADR-017 C.6, J): the
    /// admission sequence of B.2 without a sender process — `args` must already be admissible
    /// for the actor; a full mailbox refuses (a runtime send never waits). `Err` inside is the
    /// reason nothing was accepted.
    pub fn deliver_actor_message(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        aid: ActorId,
        selector: Oop,
        args: &[Oop],
        sender: Pid,
    ) -> Result<Result<(), Undelivered>, VmError> {
        match self.ledger.with_actor(aid, |r| r.state) {
            Some(ActorState::Accepting) => {}
            _ => return Ok(Err(Undelivered::Unavailable)),
        }
        for arg in args {
            if mt_authority::boundary::validate(
                heap,
                &self.authority,
                *arg,
                mt_authority::Recipient::Actor(aid),
                mt_authority::Mode::RepeatedSharing,
            )
            .verdict
            .is_err()
            {
                return Ok(Err(Undelivered::Inadmissible));
            }
        }
        let ledger = Arc::clone(&self.ledger);
        if ledger
            .check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Admission,
                FaultOperation::ActorSend,
            )
            .is_err()
        {
            return Ok(Err(Undelivered::Exhausted));
        }
        let Ok(mut reservation) = ledger.reserve(Plan::ONE_CHILD) else {
            return Ok(Err(Undelivered::Exhausted));
        };
        let mark = self.scratch.len();
        self.scratch.push(selector);
        self.scratch.extend_from_slice(args);
        let message = self.new_actor_message(
            heap,
            roots,
            mark,
            mark + 1,
            args.len(),
            0,
            MessageKind::Send,
            sender,
        );
        self.scratch.truncate(mark);
        let message = match message {
            Ok(message) => message,
            Err(VmError::Allocation(_)) => return Ok(Err(Undelivered::Exhausted)),
            Err(e) => return Err(e),
        };
        let Some((pool, band)) = ledger.with_actor(aid, |r| (r.pool, r.band)) else {
            return Ok(Err(Undelivered::Unavailable));
        };
        // The pid space spent (48 bits, ADR-018 A.1) refuses the delivery like exhaustion.
        let Some(pid) = self.sched.next_pid().map(Pid) else {
            return Ok(Err(Undelivered::Exhausted));
        };
        let init = ChildInit {
            pid,
            handle: Oop::NULL,
            requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            hash: 0,
            id: None,
            pool,
            base_priority: band,
            control_principal: sender,
            // An actor message starts an origin of its own (slice WS-K77; `accept_message`).
            origin: pid,
            result_mode: ResultMode::Repeated,
            parent: None,
            actor: None,
        };
        // ADR-037 C.4, G (slice WS-Y3): the message enters the ledger, Rust memory.
        heap.local_escape(message);
        match ledger.accept_message(
            aid,
            &mut reservation,
            init,
            message,
            MessageKind::Send,
            sender,
        ) {
            Ok((_, Accepted::Start(queued, woken))) => {
                drop(reservation);
                if let Some(sender) = woken {
                    self.sched.wake(sender);
                }
                self.start_turn(heap, roots, aid, queued)?;
                Ok(Ok(()))
            }
            Ok((_, Accepted::Queued)) => Ok(Ok(())),
            Err(mt_ledger::Refused::Full) => Ok(Err(Undelivered::Full)),
            Err(mt_ledger::Refused::Unavailable) => Ok(Err(Undelivered::Unavailable)),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Primitives (ADR-017 G; registered by `mt-facilities::actors`)
// ---------------------------------------------------------------------------------------------

type Out = Result<PrimResult, VmError>;

/// The mailbox and scheduling fields of an `ActorSpec`, checked (E.1). The oop fields (name, reporter,
/// arguments) stay in the copy they were checked in, rooted in [`Interpreter::scratch`].
struct SpecFields {
    capacity: Option<u32>,
    admission: Admission,
    pool: PoolId,
    band: u8,
}

impl Interpreter {
    /// Checks the fields read from an `ActorSpec` for `actorSpawn` (E.1): `Err(message)` names the
    /// field that makes it `InvalidArgument`; boundary admissibility of the name, the reporter and
    /// the arguments is the caller's.
    fn actor_spec_fields(
        &self,
        heap: &Heap,
        process: &Process,
        spec: &[Oop],
    ) -> Result<SpecFields, &'static str> {
        let nil = self.nil;
        let field = |i: usize| spec[i];
        let name = field(actor_spec::NAME);
        if name != nil
            && !(self.is_instance_of_well_known(heap, name, well_known_classes::STRING)
                || self.is_instance_of_well_known(heap, name, well_known_classes::SYMBOL))
        {
            return Err("an actor's name is a String");
        }
        // No declaration is the published default bound (Foundation §15.10, Companion §3.1;
        // slice A14); #unbounded is the declaration of a mailbox bounded by the ledger alone.
        let capacity = match field(actor_spec::CAPACITY) {
            c if c == nil => Some(self.ledger.capacities().mailbox_default),
            c if symbol_is(heap, c, b"unbounded") => None,
            c => match c.small_integer_value().and_then(|n| u32::try_from(n).ok()) {
                Some(n) if n >= 1 => Some(n),
                _ => {
                    return Err(
                        "a mailbox capacity is a positive Integer, #unbounded, or nil for the default",
                    );
                }
            },
        };
        let admission = match field(actor_spec::ADMISSION) {
            a if a == nil || symbol_is(heap, a, b"reject") => Admission::Reject,
            a if symbol_is(heap, a, b"wait") => Admission::Wait,
            _ => return Err("a mailbox admits by #reject or #wait"),
        };
        let pool = match field(actor_spec::POOL) {
            p if p == nil => self.pool_of(process),
            p if symbol_is(heap, p, b"default") => PoolId::DEFAULT,
            p if symbol_is(heap, p, b"secondary") => {
                if !self.sched.has_pool(PoolId::SECONDARY) {
                    return Err("no secondary pool is configured (manytalk --secondary-pool N)");
                }
                PoolId::SECONDARY
            }
            _ => return Err("an actor's pool is #default or #secondary"),
        };
        let band = match field(actor_spec::PRIORITY) {
            b if b == nil => self.base_priority(process),
            b => match b.small_integer_value() {
                Some(n) if (0..=2).contains(&n) => n as u8,
                _ => return Err("an actor's priority is a band: 0, 1 or 2"),
            },
        };
        let reporter = field(actor_spec::REPORTER);
        if reporter != nil && self.actor_of_reference(heap, reporter).is_none() {
            return Err("an actor's reporter is an ActorReference, or nil");
        }
        Ok(SpecFields {
            capacity,
            admission,
            pool,
            band,
        })
    }

    /// Allocates a runtime-protected object of well-known class `position` with `slots` slots
    /// (`AllocationClass::Admission`), `roots` and the interpreter rooted.
    fn alloc_runtime(
        &mut self,
        heap: &mut Heap,
        roots: &mut [&mut dyn Roots],
        position: usize,
        slots: usize,
    ) -> Result<Oop, VmError> {
        let class = self.require_class(position)?;
        let mut request = AllocRequest::pointers(class, slots).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        self.alloc_rooted(heap, roots, request)
    }

    /// Signals `ResourceExhausted` from an actor primitive (§27.6.3), the scratch holder
    /// truncated to `mark`.
    fn actor_exhausted(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        mark: usize,
        message: &str,
    ) -> Out {
        self.scratch.truncate(mark);
        self.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            message,
        )
    }
}

/// `Actor class >> privateSpawn: aBehaviourClass spec: anActorSpecOrNil` (ADR-017 E.1): see
/// `corpus/PRIMITIVES.md`.
///
/// The spec is read once, by the caller's authority, before anything is judged
/// (`primitives::read_arguments`: `AccessSuspended` where a field is lent exclusively). One
/// that is not completed may change while this runs: the borrower of a slot writes it (§4.23.3).
/// What was read is what is judged and what the actor gets.
pub fn prim_spawn(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    create(interp, heap, process, call, Creating::Spawned)
}

/// `Actor class >> privateCreate: aBehaviourClass spec: anActorSpec reporterIsDefault: aBoolean` (§15.12.1, by construction): as
/// [`prim_spawn`], but a unit may go along with the behaviour's arguments, the behaviour is judged
/// ([`mt_authority::validate_receiver`]), and it answers an `Array` of the reference, the control and the
/// handle for the initialization.
pub fn prim_create_with(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    create(interp, heap, process, call, Creating::Constructed)
}

/// `Actor class >> privateCreateFrom: aTransferArgument spec: anActorSpec environment: anArrayOrNil` (§15.12.1,
/// by transfer): the root of the unit is the receiver of the actor's turns, and no initialization turn
/// runs. The Array holds `binding, value` pairs of the creator's for every turn (§13.3). Answers what
/// [`prim_create_with`] answers, with a handle that is complete.
pub fn prim_create_from(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    create(interp, heap, process, call, Creating::Transferred)
}

/// How an actor comes by the receiver of its turns, and what its creator gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Creating {
    /// `Actor spawn:`: an initialization turn makes the behaviour. Answers the control.
    Spawned,
    /// By construction (§15.12.1): likewise, with a handle for the initialization.
    Constructed,
    /// By transfer: the receiver is the root of a unit.
    Transferred,
}

fn create(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    creating: Creating,
) -> Out {
    // Slice WS-MV6 (ADR-035 K.4 item 6, D143; ADR-017's amendment): only `Actor class`'s own
    // methods spawn through the primitive — `spawn:with:`, which starts an evaluation's actor
    // through System's `ChangeJournalCarrier`, so that it carries the evaluation's writer —, the
    // build's load step aside; sent from anywhere else it fails before any effect, and
    // `privateSpawn:spec:`'s body spawns through `spawn:with:`. A method an evaluation added to
    // `Actor class` passes, as one added to a code-modifying class passes `code_change_permitted`.
    if !interp.load_step() && !spawn_permitted(interp, heap, process) {
        return Ok(PrimResult::Fail);
    }
    let first = call.arg(process, 0);
    if creating != Creating::Transferred && !interp.is_class_object(heap, first) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "creating an actor is independent creation, refused inside a transaction",
        );
    }
    let spec = call.arg(process, 1);
    let spec = if spec == interp.nil {
        vec![interp.nil; actor_spec::SLOT_COUNT]
    } else if interp.is_instance_of_well_known(heap, spec, well_known_classes::ACTOR_SPEC)
        && heap.len(spec) >= actor_spec::SLOT_COUNT
    {
        match crate::primitives::read_arguments(interp, heap, process, spec, actor_spec::SLOT_COUNT)
        {
            Ok(spec) => spec,
            Err(f) => return Ok(crate::primitives::fault(interp, heap, process, call, f)),
        }
    } else {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "an actor is described by an ActorSpec",
        );
    };
    let fields = match interp.actor_spec_fields(heap, process, &spec) {
        Ok(fields) => fields,
        Err(message) => {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_ARGUMENT,
                message,
            );
        }
    };
    // What every turn of an actor without an initialization turn starts with. It is read once, like the spec.
    let environment = if creating == Creating::Transferred {
        match interp.environment_of_the_creator(heap, process, call.arg(process, 2)) {
            Ok(Some(pairs)) => pairs,
            Ok(None) => return Ok(PrimResult::Fail),
            Err(f) => return Ok(crate::primitives::fault(interp, heap, process, call, f)),
        }
    } else {
        Vec::new()
    };
    // The name and the behaviour's arguments become actor state: deeply shareable only (§15.1;
    // `NOBODY_YET` is who gets them), and so does the environment. An actor that answers a handle can get
    // units as well (§15.12.1), by an argument or by what it starts from.
    let walk = MessageWalk::new(&process.authority);
    let from = (creating == Creating::Transferred).then_some(first);
    let given = [spec[actor_spec::NAME], spec[actor_spec::ARGUMENTS]];
    for each in from
        .into_iter()
        .chain(given)
        .chain(environment.iter().copied())
    {
        let verdict = validate_message(heap, &interp.authority, each, NOBODY_YET, &walk).verdict;
        if let Err(violation) = verdict {
            return interp.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::BOUNDARY_VIOLATION,
                violation.describe_argument(),
            );
        }
    }
    let carried = walk.carried();
    let mark = interp.scratch.len();
    if creating == Creating::Spawned && !carried.arguments.is_empty() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "Actor spawn: takes no TransferArgument: Actor createFrom: aTransferArgument starts an actor with a unit",
        );
    }
    if from.is_some_and(|from| interp.transfer_argument_parts(heap, from).is_none()) {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            "Actor createFrom: takes a TransferArgument",
        );
    }
    let units = match interp.check_units(heap, process, NOBODY_YET, &carried) {
        Ok(units) => units,
        Err(refusal) => return interp.refuse_send(heap, process, call, mark, refusal),
    };
    interp.scratch.extend_from_slice(&spec);
    interp.scratch.extend_from_slice(&carried.arguments);
    interp.scratch.extend_from_slice(&environment);
    let request = Request {
        creating,
        fields,
        units,
        spec: mark,
        environment: environment.len(),
        // `Actor class` fills in the default one, and says so where it makes a difference.
        reporter_named: creating != Creating::Constructed
            || call.arg(process, 2) != interp.boolean(true),
    };
    let out = create_judged(interp, heap, process, call, &request);
    interp.scratch.truncate(mark);
    out
}

/// The id that stands for an actor which doesn't exist yet, and owns nothing, where a boundary asks who receives.
const NOBODY_YET: ActorId = ActorId::new(u32::MAX, u32::MAX);

/// A creation that has been judged. What it consists of is rooted on the scratch holder, from `spec` on: the
/// fields of the spec, the transfer arguments of `units`, and the words of the environment.
struct Request {
    creating: Creating,
    fields: SpecFields,
    units: Vec<Unit>,
    spec: usize,
    environment: usize,
    /// Whether the creator has named the reporter.
    reporter_named: bool,
}

impl Request {
    /// Where the transfer arguments are on the scratch holder.
    fn arguments(&self) -> std::ops::Range<usize> {
        let first = self.spec + actor_spec::SLOT_COUNT;
        first..first + self.units.len()
    }

    /// Where the environment is.
    fn environment(&self) -> std::ops::Range<usize> {
        let first = self.arguments().end;
        first..first + self.environment
    }
}

/// The creation of an actor from what has been judged. The caller takes that off the scratch holder, and what an
/// allocation that fails leaves above it.
fn create_judged(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    request: &Request,
) -> Out {
    let (creating, spec) = (request.creating, request.spec);
    let ledger = Arc::clone(&interp.ledger);
    let mark = interp.scratch.len();
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ActorSpawn,
        )
        .is_err()
    {
        return interp.actor_exhausted(
            heap,
            process,
            call,
            mark,
            "actor bookkeeping could not be allocated",
        );
    }
    // ADR-023 D.4 (slice WS-W2.3): a full table that holds idle unheld records is collected once
    // and asked again — the collection reclaims those whose reference nothing reaches —; one full
    // of busy, held or initialising actors refuses at once, as before. The collection is a GC
    // point: every oop below is read afresh, and nothing is held across it.
    let reserved = match ledger.reserve_actor() {
        Err(_) if ledger.collectable_actors() > 0 => {
            {
                let mut roots: [&mut dyn Roots; 2] = [process, interp];
                heap.collect(&mut roots);
            }
            ledger.reserve_actor()
        }
        reserved => reserved,
    };
    let Ok(actor_reservation) = reserved else {
        return interp.actor_exhausted(
            heap,
            process,
            call,
            mark,
            "the admission ledger has no actor record left",
        );
    };
    let Ok(reservation) = ledger.reserve(Plan::ONE_CHILD) else {
        return interp.actor_exhausted(
            heap,
            process,
            call,
            mark,
            "the admission ledger has no child record left",
        );
    };
    // The home region's tag, reserved with the record (ADR-018 G.3, D.2): the region is created
    // right after acceptance from this credit, so a spent tag budget refuses the spawn here,
    // before any effect, and never later. A refusal below hands the credit back.
    let Ok(home_credit) = mt_authority::TagCredit::reserve(&interp.authority) else {
        return interp.actor_exhausted(
            heap,
            process,
            call,
            mark,
            "too many regions and loans at once: let some end first",
        );
    };
    // The init message's pid, drawn before acceptance: the 48-bit space spent (ADR-018 A.1) is a
    // resource failure, never a wrap.
    let Some(pid) = interp.sched.next_pid().map(Pid) else {
        return interp.actor_exhausted(heap, process, call, mark, "the pid space is exhausted");
    };
    interp.ensure_outcome_symbols(heap, process)?;
    interp.ensure_actor_symbols(heap, process)?;
    // Slice WS-MV3b (its second review): what the spawner offers its actor's init turn to
    // declare as the actor's initialization environment (§13.3) — its own dynamic bindings, as
    // `binding, value` pairs, and a last nil that marks the Array, by its odd length, as offered
    // rather than declared (`prim_declare_environment`, `Interpreter::materialise_turn`) —, so
    // that an init turn declares only bindings its spawner had, with the spawner's values: an
    // actor an evaluation starts, through `Actor class >> privateSpawn:spec:` too, names no other
    // writer than the evaluation's. Before the objects below, at the scratch mark.
    let pairs = process.snapshot_bindings().len();
    let environment = if creating == Creating::Transferred {
        interp.declared_environment(heap, process, request.environment())?
    } else if pairs == 0 {
        interp.nil
    } else {
        let array_class = interp.require_class(well_known_classes::ARRAY)?;
        let mut request = AllocRequest::pointers(array_class, 2 * pairs + 1).with_tag(Tag::RUNTIME);
        request.alloc_class = AllocationClass::Admission;
        let array = {
            let mut roots: [&mut dyn Roots; 1] = [process];
            interp.alloc_rooted(heap, &mut roots, request)?
        };
        // Read afresh: the allocation is a GC point.
        for (i, (key, value)) in process.snapshot_bindings().into_iter().enumerate() {
            rt_set_slot(heap, array, 2 * i, key)?;
            rt_set_slot(heap, array, 2 * i + 1, value)?;
        }
        rt_set_slot(heap, array, 2 * pairs, interp.nil)?;
        array
    };
    // The objects, before acceptance (a failure here leaves nothing behind), each rooted at its place from `mark`
    // on ([`made`]).
    interp.scratch.push(environment);
    let reference = {
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.alloc_runtime(
            heap,
            &mut roots,
            well_known_classes::ACTOR_REFERENCE,
            actor_reference::SLOT_COUNT,
        )?
    };
    interp.scratch.push(reference);
    let control = {
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.alloc_runtime(
            heap,
            &mut roots,
            well_known_classes::ACTOR_CONTROL,
            actor_control::SLOT_COUNT,
        )?
    };
    interp.scratch.push(control);
    let handle = if creating == Creating::Spawned {
        Oop::NULL
    } else {
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.new_future_handle(heap, &mut roots, false)?
    };
    interp.scratch.push(handle);
    let spawner = Pid(process.pid);
    let message = if creating == Creating::Transferred {
        Oop::NULL
    } else {
        let at = interp.scratch.len();
        let selector = interp.actor_symbol(heap, |s| s.new_actor_behaviour);
        interp.scratch.push(selector);
        let arguments = interp.scratch[spec + actor_spec::ARGUMENTS];
        interp.scratch.push(arguments);
        let mut roots: [&mut dyn Roots; 1] = [process];
        let kind = MessageKind::Init;
        let message =
            interp.new_actor_message(heap, &mut roots, at, at + 1, 1, 0, kind, spawner)?;
        interp.scratch.truncate(at);
        message
    };
    interp.scratch.push(message);
    // What the creator gets, in its own storage, whichever domain it has selected.
    let answer = if creating == Creating::Spawned {
        interp.scratch[mark + made::CONTROL]
    } else {
        interp.new_runtime_object(heap, process, well_known_classes::ARRAY, 3)?
    };
    interp.scratch.push(answer);
    // Read afresh: the allocations above are GC points.
    let first = call.arg(process, 0);
    interp.scratch.push(first);
    debug_assert_eq!(interp.scratch.len(), mark + made::COUNT);
    // The units are judged before the stop, since that takes as long as they are large ([`Interpreter::judge_units`]).
    if !request.units.is_empty() {
        for at in request.arguments() {
            let parts = interp.transfer_argument_parts(heap, interp.scratch[at]);
            (interp.scratch).push(parts.map_or(Oop::NULL, |parts| parts.root));
        }
        let regions: Vec<_> = request.units.iter().map(|unit| unit.region).collect();
        let roots = mark + made::COUNT;
        // Nobody can have kept a reference to what this actor owns.
        let to = Receiving::from(Domain::Actor(NOBODY_YET));
        let judged = interp.judge_units(heap, process, roots, &regions, to, Afterwards::GoesOn);
        interp.scratch.truncate(roots);
        if let Err(why) = judged {
            return interp.refuse_send(heap, process, call, mark, Refusal::Boundary(why));
        }
    }
    let sender = Principal::of(&process.authority);
    let records = Records {
        actor: actor_reservation,
        home: home_credit,
        message: reservation,
        pid,
    };
    let accepted = if request.units.is_empty() {
        Ok(interp.accept_creation(heap, sender, request, mark, records)?)
    } else {
        // §15.12.2: the actor, its units and its handles in one event, like a message with units (B.4).
        let mut stop = interp.stop_world(heap, process);
        let heap: &mut Heap = &mut stop;
        let checked = request.arguments().try_for_each(|at| {
            (interp.check_unit(heap, sender, NOBODY_YET, interp.scratch[at])).map(drop)
        });
        match checked {
            Ok(()) => Ok(interp.accept_creation(heap, sender, request, mark, records)?),
            Err(refusal) => Err(refusal),
        }
    };
    let (aid, queued) = match accepted {
        Ok(accepted) => accepted,
        Err(refusal) => return interp.refuse_send(heap, process, call, mark, refusal),
    };
    if !request.units.is_empty() {
        // The creator's retained aliases fault from now on, as a sender's do.
        process.authority.flush();
        mt_authority::Quiescer::quiesce(&*interp.sched, &[Domain::Actor(aid)]);
    }
    if let Some(queued) = queued {
        interp.start_init_turn(heap, process, aid, queued)?;
    }
    let answer = interp.scratch[mark + made::ANSWER];
    // A turn that could not start was reported through the host.
    Ok(interp.answer_after_a_call(process, call, answer))
}

/// The places of what a creation has made, on the scratch holder behind what it was asked for.
mod made {
    /// What the turns start with, or what the initialization turn may declare; or `nil`.
    pub const ENVIRONMENT: usize = 0;
    /// The `ActorReference`.
    pub const REFERENCE: usize = 1;
    /// The `ActorControl`.
    pub const CONTROL: usize = 2;
    /// The handle for the initialization, or `NULL`.
    pub const HANDLE: usize = 3;
    /// The initialization message, or `NULL`.
    pub const MESSAGE: usize = 4;
    /// What the creator gets.
    pub const ANSWER: usize = 5;
    /// The behaviour's class, or the transfer argument that the actor starts from.
    pub const FIRST: usize = 6;
    /// How many there are.
    pub const COUNT: usize = 7;
}

/// What a creation has reserved for its acceptance, which can't fail for want of it.
struct Records<'a> {
    actor: mt_ledger::ActorReservation<'a>,
    home: mt_authority::TagCredit,
    message: mt_ledger::Reservation<'a>,
    /// Of the initialization turn.
    pid: Pid,
}

impl Interpreter {
    /// The acceptance of a creation (§15.12.2), by the creator `sender`: the actor with its home region, its units, the
    /// receiver of its turns or the message that makes one, and its handles. It allocates nothing in the heap, and runs
    /// inside a world stop if there are units. What has been made is on the scratch holder from `mark` on. Answers the
    /// initialization message, whose turn starts now.
    fn accept_creation(
        &mut self,
        heap: &mut Heap,
        sender: Principal,
        request: &Request,
        mark: usize,
        records: Records<'_>,
    ) -> Result<(ActorId, Option<Queued>), VmError> {
        let ledger = Arc::clone(&self.ledger);
        let (fields, spawner) = (&request.fields, Pid(sender.pid));
        let made = |place: usize| mark + place;
        let reference = self.scratch[made(made::REFERENCE)];
        let control = self.scratch[made(made::CONTROL)];
        let handle = self.scratch[made(made::HANDLE)];
        let message = self.scratch[made(made::MESSAGE)];
        let environment = self.scratch[made(made::ENVIRONMENT)];
        let name = self.scratch[request.spec + actor_spec::NAME];
        let reporter = self.scratch[request.spec + actor_spec::REPORTER];
        let transferred = request.creating == Creating::Transferred;
        let first = self.scratch[made(made::FIRST)];
        let behaviour = match self.transfer_argument_parts(heap, first) {
            Some(parts) if transferred => parts.root,
            _ => first,
        };
        // ADR-037 C.4, G (slice WS-Y3): the record's oops enter the ledger.
        for o in [reference, name, behaviour, reporter, environment] {
            heap.local_escape(o);
        }
        let aid = ledger.accept_actor(
            records.actor,
            ActorInit {
                reference,
                name,
                behaviour,
                capacity: fields.capacity,
                admission: fields.admission,
                pool: fields.pool,
                band: fields.band,
                reporter,
                reporter_named: request.reporter_named,
                environment,
                spawner,
            },
        );
        rt_set_slot(heap, reference, actor_reference::ACTOR, actor_id_oop(aid)?)?;
        rt_set_slot(heap, reference, actor_reference::NAME, name)?;
        rt_set_slot(heap, control, actor_control::ACTOR, actor_id_oop(aid)?)?;
        let principal = small(spawner.as_small());
        rt_set_slot(heap, control, actor_control::PRINCIPAL, principal)?;
        rt_set_slot(heap, control, actor_control::REFERENCE, reference)?;
        let (home, _) = records.home.create_region(Domain::Actor(aid));
        ledger.add_actor_region(aid, home.0);
        for (at, unit) in request.arguments().zip(&request.units) {
            let moved =
                (self.authority).transfer_to(unit.region, unit.unit, sender, Domain::Actor(aid));
            debug_assert!(moved.is_ok(), "checked inside the same stop");
            let accepted = small(transfer_argument::ACCEPTED);
            rt_set_slot(heap, self.scratch[at], transfer_argument::STATE, accepted)?;
            ledger.add_actor_region(aid, unit.region.0);
        }
        if !request.units.is_empty() {
            self.leave_out(heap);
        }
        if request.creating != Creating::Spawned {
            let answer = self.scratch[made(made::ANSWER)];
            for (i, part) in [reference, control, handle].into_iter().enumerate() {
                rt_set_slot(heap, answer, i, part)?;
            }
        }
        if transferred {
            // No initialization turn runs, and a later termination doesn't change the handle (§15.12.3).
            ledger.with_actor(aid, |r| r.initialized = true);
            self.publish_outcome(heap, handle, &Settled::Succeeded(reference), spawner);
            return Ok((aid, None));
        }
        let init = ChildInit {
            pid: records.pid,
            handle,
            requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            hash: 0,
            id: None,
            pool: fields.pool,
            base_priority: fields.band,
            control_principal: spawner,
            // An actor message starts an origin of its own (slice WS-K77; `accept_message`).
            origin: records.pid,
            result_mode: ResultMode::Repeated,
            parent: None,
            actor: None,
        };
        // ADR-037 C.4, G (slice WS-Y3): the init message enters the ledger.
        heap.local_escape(message);
        let mut reservation = records.message;
        let kind = MessageKind::Init;
        let accepted = ledger.accept_message_with(
            aid,
            &mut reservation,
            init,
            message,
            kind,
            spawner,
            |idx| {
                let _ = self.bind_handle_child(heap, handle, idx);
            },
        );
        match accepted {
            Ok((_, Accepted::Start(queued, _))) => Ok((aid, Some(queued))),
            // A fresh actor is idle and accepting: nothing else can happen.
            Ok((_, Accepted::Queued)) | Err(_) => {
                Err(VmError::Layout("a fresh actor refused its init message"))
            }
        }
    }

    /// The `binding, value` pairs in `given`, an Array or `nil`, that the creator of an actor has bound itself, with these
    /// values (§13.3; as the initialization turn declares them, [`prim_declare_environment`]). `None` if it is anything else.
    fn environment_of_the_creator(
        &self,
        heap: &mut Heap,
        process: &mut Process,
        given: Oop,
    ) -> Result<Option<Vec<Oop>>, mt_authority::AccessFault> {
        if given == self.nil {
            return Ok(Some(Vec::new()));
        }
        if !self.is_array(heap, given) || !self.logical_len(heap, given).is_multiple_of(2) {
            return Ok(None);
        }
        let len = self.logical_len(heap, given);
        let pairs = crate::primitives::read_arguments(self, heap, process, given, len)?;
        let bound = process.snapshot_bindings();
        let has = |pair: &[Oop; 2]| bound.iter().any(|&(key, value)| [key, value] == *pair);
        Ok(pairs.as_chunks().0.iter().all(has).then_some(pairs))
    }

    /// The words at `pairs` on the scratch holder as the environment of an actor, or `nil` if there are none.
    fn declared_environment(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        pairs: std::ops::Range<usize>,
    ) -> Result<Oop, VmError> {
        if pairs.is_empty() {
            return Ok(self.nil);
        }
        let environment = self.new_runtime_array(heap, process, pairs.len())?;
        for (i, at) in pairs.enumerate() {
            rt_set_slot(heap, environment, i, self.scratch[at])?;
        }
        heap.set_tag(environment, Tag::VALUE);
        Ok(environment)
    }
}

/// `ActorReference >> privateSend: aSymbol arguments: anArray kind: aKind` and
/// `privateRequest: aSymbol arguments: anArray transferTo: aTransferReceiver` (ADR-017 B.2–B.5):
/// see `corpus/PRIMITIVES.md`.
pub fn prim_send(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // The message keeps the selector. Interning is a GC point, so everything is read after it.
    let Some(selector) = crate::primitives::symbol_arg(interp, heap, process, call, 0)? else {
        return Ok(PrimResult::Fail);
    };
    let receiver = call.receiver(process);
    let Some(aid) = interp.actor_of_reference(heap, receiver) else {
        return Ok(PrimResult::Fail);
    };
    let (arguments, third) = (call.arg(process, 1), call.arg(process, 2));
    // `#send`, `#request`, or the TransferReceiver of a request in transfer mode (D.1).
    let (kind, transfer) = if symbol_is(heap, third, b"send") {
        (MessageKind::Send, false)
    } else if symbol_is(heap, third, b"request") {
        (MessageKind::Request, false)
    } else if interp.is_instance_of_well_known(heap, third, well_known_classes::TRANSFER_RECEIVER)
        && heap.len(third) >= transfer_receiver::SLOT_COUNT
        // Slice WS-RG: the runtime's own receiver (runtime-protected), as `childCreate` takes it,
        // never a look-alike naming the sender's pid as its recipient and another's endpoint.
        && heap.tag(third) == Tag::RUNTIME
    {
        (MessageKind::Request, true)
    } else {
        return Ok(PrimResult::Fail);
    };
    if !interp.is_array(heap, arguments) {
        return Ok(PrimResult::Fail);
    }
    let count = interp.logical_len(heap, arguments);
    if interp.selector_arity(heap, selector)? != count {
        return Ok(PrimResult::Fail);
    }
    let sender = Pid(process.pid);
    let mark = interp.scratch.len();
    // 0. A send is an effect (§16.6, §30).
    if process.txn.is_some() {
        return interp.refuse_send(
            heap,
            process,
            call,
            mark,
            Refusal::Named(
                global_names::TRANSACTION_EFFECT_ERROR,
                "sending to an actor is an effect, refused inside a transaction",
            ),
        );
    }
    // The receiver of a transfer reply (D.1, ADR-011 C.6): the sender's own, pending and
    // bound to no producer yet.
    let endpoint = if transfer {
        match interp.transfer_reply_endpoint(heap, process, third) {
            Ok(endpoint) => Some(endpoint),
            Err(refusal) => return interp.refuse_send(heap, process, call, mark, refusal),
        }
    } else {
        None
    };
    // 1. Eligibility (Companion §3.7, §15.8): an actor whose record was reclaimed is terminated.
    let (state, admission) = interp
        .ledger
        .with_actor(aid, |r| (r.state, r.admission))
        .unwrap_or((ActorState::Terminated, Admission::Reject));
    if state != ActorState::Accepting {
        return interp.refuse_send(heap, process, call, mark, Refusal::Unavailable);
    }
    // 2. The arguments (§15.1, §34.1): admissible for the actor, with the transfer arguments among them or
    //    within them, whose units the sender owns sealed (§15.11.3; B.2). What refers into such a unit goes
    //    along. The units' members are judged at the acceptance.
    //    The Array is read through the barrier with the sender's authority (the A4.7 review):
    //    one the sender may not read faults with OwnershipError before any effect.
    let values = match crate::primitives::read_arguments(interp, heap, process, arguments, count) {
        Ok(values) => values,
        Err(fault) => return interp.refuse_send(heap, process, call, mark, Refusal::Fault(fault)),
    };
    // From here on they are the message's arguments, kept as roots: the Array may lie in a shared region,
    // where another process can put something else into it that nobody has looked at.
    interp.scratch.push(call.arg(process, 0));
    interp.scratch.extend_from_slice(&values);
    let mut walk = MessageWalk::new(&process.authority);
    for argument in values {
        let mut verdict = validate_message(heap, &interp.authority, argument, aid, &walk).verdict;
        // Who the sender is matters only where something is an actor's. That is rare, and costs more to tell.
        if verdict == Err(Violation::ActorOwned) && interp.sends_from_outside(process, aid) {
            walk.admit_kept(aid);
            verdict = validate_message(heap, &interp.authority, argument, aid, &walk).verdict;
        }
        if let Err(violation) = verdict {
            return interp.refuse_send(
                heap,
                process,
                call,
                mark,
                Refusal::WellKnown(
                    well_known_classes::BOUNDARY_VIOLATION,
                    violation.describe_argument(),
                ),
            );
        }
    }
    let carried = walk.carried();
    let units = match interp.check_units(heap, process, aid, &carried) {
        Ok(units) => units,
        Err(refusal) => return interp.refuse_send(heap, process, call, mark, refusal),
    };
    // The transfer arguments behind the message's own, to find them again after an allocation.
    interp.scratch.extend_from_slice(&carried.arguments);
    // 3. Capacity (Companion §3.1–3.3): a rejecting mailbox refuses, a waiting one parks the
    //    sender — no record, no reservation, no transfer while it waits.
    if let Some(out) = interp.admit_or_wait(heap, process, call, mark, aid, admission) {
        return out;
    }
    // 4. The fault hook and the reservation (Companion §3.7: exhaustion before acceptance).
    let ledger = Arc::clone(&interp.ledger);
    if ledger
        .check(
            InjectionPoint::BeforeCompoundAcceptance,
            AllocationClass::Admission,
            FaultOperation::ActorSend,
        )
        .is_err()
    {
        return interp.refuse_send(
            heap,
            process,
            call,
            mark,
            Refusal::Exhausted("message bookkeeping could not be allocated"),
        );
    }
    let Ok(mut reservation) = ledger.reserve(Plan::ONE_CHILD) else {
        return interp.refuse_send(
            heap,
            process,
            call,
            mark,
            Refusal::Exhausted("the admission ledger has no child record left"),
        );
    };
    interp.ensure_outcome_symbols(heap, process)?;
    interp.ensure_actor_symbols(heap, process)?;
    #[cfg(debug_assertions)]
    interp.held_at(heap, process, crate::held::Point::Message);
    // 5. The message and, for a request, its handles (Admission allocations). Its arguments are
    //    those that step 2 has read and validated, the selector's roots before them.
    //    Then what it tells of the sender.
    let told = interp.push_sender(heap, process, aid);
    let message = {
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.new_actor_message(heap, &mut roots, mark, mark + 1, count, told, kind, sender)?
    };
    let first = mark + 1 + count;
    let carried = interp.scratch[first..first + units.len()].to_vec();
    interp.scratch.truncate(mark);
    interp.scratch.push(message);
    interp.scratch.extend_from_slice(&carried);
    let (handle, task) = if kind == MessageKind::Request {
        let future = {
            let mut roots: [&mut dyn Roots; 1] = [process];
            interp.new_future_handle(heap, &mut roots, true)?
        };
        interp.scratch.push(future);
        let band = ledger.with_actor(aid, |r| r.band).unwrap_or(1);
        let task = {
            let mut roots: [&mut dyn Roots; 1] = [process];
            interp.new_task_handle(heap, &mut roots, future, sender, band)?
        };
        // The actor selects pool and priority (§13.3, §8.11.6): the requester's Task carries
        // no scheduling permission, so priority: is refused with OwnershipError.
        rt_set_slot(heap, task, task_object::PERMISSIONS, small(0))?;
        interp.scratch.push(task);
        let slots = interp.scratch.len();
        (Some(slots - 2), Some(slots - 1))
    } else {
        (None, None)
    };
    // 6. The runtime-internal checkpoint before acceptance (ADR-011 A.1): a hold accepts
    //    nothing — a slot handed to this sender stays held for it, its units stay its own —
    //    and the reissued send revalidates from step 0.
    if let Some(out) =
        interp.runtime_checkpoint(heap, process, call, "actorSendBeforeAcceptance", true)
    {
        interp.scratch.truncate(mark);
        return out;
    }
    // 7. Acceptance (§15.2), revalidating eligibility and capacity under the actor's lock; a
    //    slot handed to this sender is consumed. With units it runs inside a world stop (B.4): the
    //    transfer arguments are looked at again, the message is accepted, and every unit's region moves
    //    into the actor — all or none.
    let (_, accepted) = loop {
        // Closed and reclaimed since step 1: refused like any terminated actor.
        let Some((pool, band)) = ledger.with_actor(aid, |r| (r.pool, r.band)) else {
            return interp.refuse_send(heap, process, call, mark, Refusal::Unavailable);
        };
        // The handle is filled in where the acceptance holds (inside the stop with units,
        // whose start may wait for another worker's collection; the A4.7 review).
        let Some(pid) = interp.sched.next_pid().map(Pid) else {
            return interp.refuse_send(
                heap,
                process,
                call,
                mark,
                Refusal::Exhausted("the pid space is exhausted"),
            );
        };
        let init = ChildInit {
            pid,
            handle: Oop::NULL,
            requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            hash: 0,
            id: None,
            pool,
            base_priority: band,
            control_principal: sender,
            // An actor message starts an origin of its own (slice WS-K77; `accept_message`).
            origin: pid,
            result_mode: endpoint.map_or(ResultMode::Repeated, ResultMode::Transfer),
            parent: None,
            actor: None,
        };
        let binding = Binding {
            message: mark,
            handle,
            task,
            endpoint,
        };
        let outcome = if units.is_empty() {
            interp
                .accept_bound(heap, aid, &mut reservation, init, kind, sender, binding)
                .map_err(UnitRefusal::Refused)
        } else {
            interp.accept_with_units(
                heap,
                process,
                aid,
                &units,
                &mut reservation,
                init,
                kind,
                binding,
            )
        };
        match outcome {
            Ok(accepted) => break accepted,
            Err(UnitRefusal::Refused(Refused::Unavailable)) => {
                return interp.refuse_send(heap, process, call, mark, Refusal::Unavailable);
            }
            // The capacity was taken since step 3: refused or parked as there, nothing
            // accepted; with room again (a waiting mailbox freed a slot meanwhile) the
            // acceptance is retried at once.
            Err(UnitRefusal::Refused(Refused::Full)) => {
                if let Some(out) = interp.admit_or_wait(heap, process, call, mark, aid, admission) {
                    return out;
                }
            }
            Err(UnitRefusal::Unit(refusal)) => {
                return interp.refuse_send(heap, process, call, mark, refusal);
            }
        }
    };
    drop(reservation);
    // 8. The handles and a transfer reply's endpoint were bound inside the acceptance
    //    (`accept_bound`); an idle actor's turn starts.
    if let Accepted::Start(queued, woken) = accepted {
        if let Some(next) = woken {
            interp.sched.wake(next);
        }
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.start_turn(heap, &mut roots, aid, queued)?;
    }
    let answer = match task {
        Some(slot) => interp.scratch[slot],
        None => call.receiver(process),
    };
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(answer))
}

/// What a request binds inside its acceptance (ADR-017 B.2 step 8): the scratch slots of the
/// message, behind which its transfer arguments stand, of its reply handle and `Task`, and a transfer
/// reply's endpoint.
#[derive(Clone, Copy, Debug)]
struct Binding {
    message: usize,
    handle: Option<usize>,
    task: Option<usize>,
    endpoint: Option<mt_core::EndpointIdx>,
}

/// The unit of one transfer argument of a message (§15.11.2; ADR-017 B.2, B.4).
#[derive(Clone, Copy, Debug)]
struct Unit {
    region: RegionId,
    unit: UnitId,
}

/// Why an acceptance with units accepted nothing.
enum UnitRefusal {
    /// The mailbox or the actor refused (B.2 steps 1 and 3, revalidated).
    Refused(Refused),
    /// A unit cannot go (§15.11.3: looked at again inside the stop).
    Unit(Refusal),
}

/// What a `TransferArgument` holds ([`Interpreter::transfer_argument_parts`]).
#[derive(Clone, Copy, Debug)]
pub struct TransferArgumentParts {
    /// The region of its unit.
    pub region: RegionId,
    /// The unit that sealed the region when the argument was made.
    pub unit: UnitId,
    /// The root.
    pub root: Oop,
    /// Whether a message has been accepted with it.
    pub accepted: bool,
}

impl Interpreter {
    /// What `argument` holds, or `None` for anything but a `TransferArgument` that the runtime made
    /// (`transferArgumentCreate`): runtime-protected, which no instance of a program's making is.
    pub fn transfer_argument_parts(
        &self,
        heap: &Heap,
        argument: Oop,
    ) -> Option<TransferArgumentParts> {
        if !argument.is_reference()
            || heap.tag(argument) != Tag::RUNTIME
            || heap.len(argument) < transfer_argument::SLOT_COUNT
            || self.global_class(heap, global_names::TRANSFER_ARGUMENT)
                != heap.class_index_of(argument)
        {
            return None;
        }
        let unit = rt_slot(heap, argument, transfer_argument::UNIT).ok()?;
        let (region, unit) = self.transfer_unit_parts(heap, unit)?;
        Some(TransferArgumentParts {
            region,
            unit,
            root: rt_slot(heap, argument, transfer_argument::ROOT).ok()?,
            accepted: rt_int(heap, argument, transfer_argument::STATE).ok()?
                != transfer_argument::PREPARED,
        })
    }

    /// Whether `process` is neither a turn of `aid` nor a structured child of one. What such a process has of the actor's
    /// storage it has kept from the time before the actor owned it, and may send it there (§15.11.4). The
    /// actor's own references stay where they are (ADR-017, open question 2).
    fn sends_from_outside(&self, process: &Process, aid: ActorId) -> bool {
        if process.authority.actor == Some(aid) {
            return false;
        }
        let turn = (self.ledger).with_actor(aid, |r| r.active.as_ref().map(|turn| turn.pid));
        turn.flatten().is_none_or(|turn| {
            let ancestry = self.ledger.structured_ancestry(Pid(process.pid));
            !ancestry.contains(&turn)
        })
    }

    /// The units that go along with a message to `aid`: those of the transfer arguments in `carried`, each
    /// fit to go by itself ([`check_unit`](Self::check_unit)), none named twice, and all of them that the
    /// other arguments refer into.
    fn check_units(
        &self,
        heap: &Heap,
        process: &Process,
        aid: ActorId,
        carried: &Carried,
    ) -> Result<Vec<Unit>, Refusal> {
        let sender = Principal::of(&process.authority);
        let mut units: Vec<Unit> = Vec::with_capacity(carried.arguments.len());
        for &argument in &carried.arguments {
            let unit = self.check_unit(heap, sender, aid, argument)?;
            if units.iter().any(|other| other.region == unit.region) {
                return Err(Refusal::WellKnown(
                    well_known_classes::TRANSFER_STATE_ERROR,
                    "two transfer arguments of one message name the same unit",
                ));
            }
            units.push(unit);
        }
        let stays = (carried.into.iter())
            .find(|(region, _)| units.iter().all(|unit| unit.region != *region));
        match stays {
            Some((_, violation)) => Err(Refusal::WellKnown(
                well_known_classes::BOUNDARY_VIOLATION,
                violation.describe_argument(),
            )),
            None => Ok(units),
        }
    }

    /// Whether the unit of the transfer argument `argument` may go from `sender` to `aid`, as far as its
    /// members don't decide (§15.11.3): the argument's state first, which everybody may know, then who
    /// owns the unit, and only its owner learns more.
    fn check_unit(
        &self,
        heap: &Heap,
        sender: Principal,
        aid: ActorId,
        argument: Oop,
    ) -> Result<Unit, Refusal> {
        let refused = |class, why| Err(Refusal::WellKnown(class, why));
        let Some(parts) = self.transfer_argument_parts(heap, argument) else {
            return refused(
                well_known_classes::TRANSFER_STATE_ERROR,
                "the transfer argument names no unit",
            );
        };
        let TransferArgumentParts { region, unit, .. } = parts;
        if parts.accepted {
            return refused(
                well_known_classes::TRANSFER_STATE_ERROR,
                "the transfer argument has been accepted with another message: it goes once",
            );
        }
        // A retired region's owner is gone (ADR-018 G.3): the sender is not it.
        let record = self.authority.region(region);
        let Some(record) = record.filter(|record| sender.holds(record.domain)) else {
            return refused(
                well_known_classes::OWNERSHIP_ERROR,
                "only the owner of a unit may hand it over",
            );
        };
        if record.domain == Domain::Actor(aid) {
            return refused(
                well_known_classes::TRANSFER_STATE_ERROR,
                "the actor owns the unit already",
            );
        }
        if record.sealed != Some(unit) || record.escrow.is_some() {
            return refused(
                well_known_classes::TRANSFER_STATE_ERROR,
                "the unit of the transfer argument has been dissolved",
            );
        }
        if self.authority.read().region_has_grants(region) {
            return Err(UNIT_IS_LENT);
        }
        Ok(Unit { region, unit })
    }

    /// The endpoint of a request in transfer mode (D.1; ADR-011 C.6): the receiver must be the
    /// sender's (`OwnershipError` otherwise), pending and bound to no producer
    /// (`TransferStateError`).
    fn transfer_reply_endpoint(
        &self,
        heap: &Heap,
        process: &Process,
        receiver: Oop,
    ) -> Result<mt_core::EndpointIdx, Refusal> {
        if rt_int(heap, receiver, transfer_receiver::RECIPIENT).ok()
            != Some(Pid(process.pid).as_small())
        {
            return Err(Refusal::WellKnown(
                well_known_classes::OWNERSHIP_ERROR,
                "only the recipient of a transfer receiver may bind a producer to it",
            ));
        }
        rt_int(heap, receiver, transfer_receiver::ENDPOINT)
            .ok()
            .and_then(mt_core::EndpointIdx::unpack)
            .filter(|idx| {
                self.ledger
                    .with_endpoint(*idx, |r| {
                        r.state() == mt_ledger::EndpointState::Pending && r.producer.is_none()
                    })
                    .unwrap_or(false)
            })
            .ok_or(Refusal::WellKnown(
                well_known_classes::TRANSFER_STATE_ERROR,
                "the transfer receiver is already bound to a producer or no longer pending",
            ))
    }

    /// Step 7 with units (B.4). First every unit is judged by all of its members
    /// ([`judge_units`](Self::judge_units); §4.17.4, Companion §3.5), which the sender alone could change
    /// meanwhile, and it is in here. Then, inside a world stop — the quiescence round of ADR-015 H4,
    /// after which the sender's retained aliases fault — every transfer argument is looked at again
    /// ([`check_unit`](Self::check_unit)), the message is accepted, the arguments are `Accepted`, and every
    /// unit's region moves into the actor's domain, staying sealed (§4.17.3): all or none, nothing allocated
    /// inside the stop. The message, its transfer arguments, the reply handle and the `Task` are read from
    /// the scratch holder inside the stop (`binding`, `accept_bound`), since leading it may wait through
    /// another worker's collection.
    #[allow(clippy::too_many_arguments)]
    fn accept_with_units(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        aid: ActorId,
        units: &[Unit],
        reservation: &mut mt_ledger::Reservation<'_>,
        init: ChildInit,
        kind: MessageKind,
        binding: Binding,
    ) -> Result<(ChildIdx, Accepted), UnitRefusal> {
        let principal = Principal::of(&process.authority);
        let sender = Pid(process.pid);
        let ledger = Arc::clone(&self.ledger);
        let authority = Arc::clone(&self.authority);
        let arguments = binding.message + 1..binding.message + 1 + units.len();
        // Before the stop, since the walk takes as long as the unit is large, and what the sender holds.
        let mark = self.scratch.len();
        for at in arguments.clone() {
            let parts = self.transfer_argument_parts(heap, self.scratch[at]);
            self.scratch
                .push(parts.map_or(Oop::NULL, |parts| parts.root));
        }
        let regions: Vec<_> = units.iter().map(|unit| unit.region).collect();
        let to = Receiving {
            domain: Domain::Actor(aid),
            kept: self.sends_from_outside(process, aid),
        };
        let judged = self.judge_units(heap, process, mark, &regions, to, Afterwards::GoesOn);
        self.scratch.truncate(mark);
        judged.map_err(|why| UnitRefusal::Unit(Refusal::Boundary(why)))?;
        let outcome = {
            let mut stop = self.stop_world(heap, process);
            let heap: &mut Heap = &mut stop;
            let checked = (arguments.clone())
                .try_for_each(|at| {
                    self.check_unit(heap, principal, aid, self.scratch[at])
                        .map(drop)
                })
                .map_err(UnitRefusal::Unit);
            checked.and_then(|()| {
                let accepted = self
                    .accept_bound(heap, aid, reservation, init, kind, sender, binding)
                    .map_err(UnitRefusal::Refused)?;
                for (at, unit) in arguments.zip(units) {
                    let moved = authority.transfer_to(
                        unit.region,
                        unit.unit,
                        principal,
                        Domain::Actor(aid),
                    );
                    debug_assert!(moved.is_ok(), "checked inside the same stop");
                    let accepted = small(transfer_argument::ACCEPTED);
                    let _ = rt_set_slot(heap, self.scratch[at], transfer_argument::STATE, accepted);
                    ledger.add_actor_region(aid, unit.region.0);
                }
                self.leave_out(heap);
                Ok(accepted)
            })
        };
        // The sender's retained aliases into the moved regions reach the slow path from now on
        // (ADR-015 H4): its own caches are flushed here, every other worker flushed the process
        // it ran when it parked for the stop, and the parked processes are flushed too.
        process.authority.flush();
        mt_authority::Quiescer::quiesce(&*self.sched, &[Domain::Actor(aid)]);
        outcome
    }

    /// The acceptance of step 7 with step 8's bindings in its critical section (the A4.7
    /// review): the reply handle is filled into `init` and read with the message and the `Task`
    /// from the scratch holder here, where nothing moves until the acceptance answers (no
    /// allocation follows; with units the world is stopped); inside the actor's lock the
    /// handles name the record and a transfer reply's endpoint its producer, before any worker
    /// can start, withdraw, drain or settle the message.
    #[allow(clippy::too_many_arguments)]
    fn accept_bound(
        &self,
        heap: &mut Heap,
        aid: ActorId,
        reservation: &mut mt_ledger::Reservation<'_>,
        mut init: ChildInit,
        kind: MessageKind,
        sender: Pid,
        binding: Binding,
    ) -> Result<(ChildIdx, Accepted), Refused> {
        let message = self.scratch[binding.message];
        let handle = binding.handle.map_or(Oop::NULL, |slot| self.scratch[slot]);
        let task = binding.task.map_or(Oop::NULL, |slot| self.scratch[slot]);
        init.handle = handle;
        let ledger = Arc::clone(&self.ledger);
        // ADR-037 C.4, G (slice WS-Y3): the message enters the ledger.
        heap.local_escape(message);
        ledger.accept_message_with(aid, reservation, init, message, kind, sender, |idx| {
            // Layouts were checked when the handles were made: a failure here is a broken
            // image, and the record still settles through `init.handle`.
            let _ = self.bind_handle_child(heap, handle, idx);
            let _ = self.bind_handle_child(heap, task, idx);
            if let Some(ep) = binding.endpoint {
                // Checked bindable at step 0; only the recipient — this process — binds one.
                let bound = ledger.bind_producer(ep, idx, None);
                debug_assert!(bound, "the endpoint was pending and unbound a moment ago");
            }
        })
    }
}

/// The refusal of a unit over part of which a grant is live (§15.11.3): the holder would go on with what
/// belongs to the actor. A unit's definition asks the same, and a loan can begin after it.
const UNIT_IS_LENT: Refusal = Refusal::Named(
    global_names::BORROW_CONFLICT,
    "a part of the unit is lent: it can be sent once the loan has returned",
);

/// Why `actorSend` refuses a message before acceptance (ADR-017 B.2).
enum Refusal {
    /// `ActorUnavailable` (step 1, or at acceptance).
    Unavailable,
    /// `MailboxFull` (step 3, or at acceptance).
    Full,
    /// `ResourceExhausted` (step 4).
    Exhausted(&'static str),
    /// A well-known exception class with a message.
    WellKnown(usize, &'static str),
    /// `BoundaryViolation`, for a unit that cannot go to the actor ([`Interpreter::judge_units`]).
    Boundary(String),
    /// A global exception class by name with a message.
    Named(&'static str, &'static str),
    /// A barrier fault reading the arguments (step 2): `OwnershipError`.
    Fault(mt_authority::AccessFault),
}

impl Interpreter {
    /// Refuses a send before acceptance: the scratch holder goes back to `mark`, a slot handed
    /// to the sender passes to the next waiting sender (ADR-017 B.5: a refused sender returns
    /// its hand-off), and the exception is signalled before any effect.
    fn refuse_send(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        mark: usize,
        refusal: Refusal,
    ) -> Out {
        self.scratch.truncate(mark);
        if let Some(next) = self.ledger.release_sender(Pid(process.pid)) {
            self.sched.wake(next);
        }
        match refusal {
            Refusal::Unavailable => self.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::ACTOR_UNAVAILABLE,
                "the actor is not accepting messages",
            ),
            Refusal::Full => self.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::MAILBOX_FULL,
                "the actor's mailbox is full",
            ),
            Refusal::Exhausted(message) => self.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::RESOURCE_EXHAUSTED,
                message,
            ),
            Refusal::WellKnown(position, message) => {
                self.signal_well_known_from_primitive(heap, process, call, position, message)
            }
            Refusal::Boundary(why) => self.signal_well_known_from_primitive(
                heap,
                process,
                call,
                well_known_classes::BOUNDARY_VIOLATION,
                &why,
            ),
            Refusal::Named(name, message) => {
                self.signal_from_primitive(heap, process, call, name, message)
            }
            Refusal::Fault(fault) => Ok(crate::primitives::fault(self, heap, process, call, fault)),
        }
    }

    /// Step 3 of ADR-017 B.2 (Companion §3.1–3.3): `None` when the mailbox has room for the
    /// sender (a slot handed to it counts); otherwise a rejecting mailbox refuses with
    /// `MailboxFull` and a waiting one registers the sender under the actor's lock and parks it
    /// on `WaitReason::Mailbox` — the wait releases the worker, holds no record, reservation or
    /// transfer, and the reissued send revalidates from step 0 when a hand-off or closing wakes
    /// it. A process outside the scheduler cannot wait and is refused.
    fn admit_or_wait(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        call: &PrimCall,
        mark: usize,
        aid: ActorId,
        admission: Admission,
    ) -> Option<Out> {
        let sender = Pid(process.pid);
        match admission {
            Admission::Reject => match self.ledger.has_room(aid, sender) {
                Some(true) => None,
                Some(false) => Some(self.refuse_send(heap, process, call, mark, Refusal::Full)),
                // Closed and reclaimed since step 1.
                None => Some(self.refuse_send(heap, process, call, mark, Refusal::Unavailable)),
            },
            Admission::Wait => match self.ledger.register_pending(aid, sender) {
                PendingAdmission::Room => None,
                PendingAdmission::Unavailable => {
                    Some(self.refuse_send(heap, process, call, mark, Refusal::Unavailable))
                }
                PendingAdmission::Registered if self.sched.slot(sender).is_none() => {
                    Some(self.refuse_send(heap, process, call, mark, Refusal::Full))
                }
                PendingAdmission::Registered => {
                    self.scratch.truncate(mark);
                    Some(Ok(PrimResult::Park(WaitReason::Mailbox(aid))))
                }
            },
        }
    }
}

/// `ActorControl >> close` (§15.7; ADR-017 E.2): the authorized termination request — by the
/// control's principal or by a turn of the actor itself (ADR-017 open question 7), otherwise
/// the body signals `OwnershipError`. The runtime-internal checkpoint `#actorClosing` precedes
/// the transition (a hold closes nothing; the reissued send repeats the checks), then
/// [`Interpreter::close_actor`] linearizes `Closing` and performs its steps, and
/// `#actorClosed` follows them (ADR-018 I, D17): `Closing` is linearized, the queue drained and
/// the waiting senders woken, so a script orders a send after the transition by ordering it
/// after `#actorClosed` (C-6-009's release point). A hold there re-executes the primitive,
/// which finds the actor closing or terminated and answers the control without arriving again;
/// a closing turn's arrival is recorded even when its own cancellation, which the close
/// requested, is delivered at the hold. A closing or terminated actor is left as it is. Answers
/// the control.
pub fn prim_close(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    let Some((aid, principal)) = interp.actor_of_control(heap, control) else {
        return Ok(PrimResult::Fail);
    };
    if !interp.spawner_holds(process, aid, principal) && interp.turn_actor(process) != Some(aid) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "closing an actor is an authority effect, refused inside a transaction",
        );
    }
    // A closing or terminated actor — its record reclaimed or not — is left as it is.
    if interp.ledger.with_actor(aid, |r| r.state) != Some(ActorState::Accepting) {
        return Ok(PrimResult::Return(call.receiver(process)));
    }
    if let Some(out) = interp.runtime_checkpoint(heap, process, call, "actorClosing", true) {
        return out;
    }
    interp.close_actor(heap, process, aid)?;
    if let Some(out) = interp.runtime_checkpoint(heap, process, call, "actorClosed", true) {
        return out;
    }
    // A discarded message may have been reported through the host.
    let answer = call.receiver(process);
    Ok(interp.answer_after_a_call(process, call, answer))
}

/// `ActorReference >> state`, `ActorControl >> state`: the lifecycle Symbol.
pub fn prim_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    let aid = interp
        .actor_of_reference(heap, receiver)
        .or_else(|| interp.actor_of_control(heap, receiver).map(|(aid, _)| aid));
    let Some(aid) = aid else {
        return Ok(PrimResult::Fail);
    };
    // A reclaimed actor's id names nobody: the actor terminated (§15.8).
    let state = interp
        .ledger
        .with_actor(aid, |r| r.state)
        .unwrap_or(ActorState::Terminated);
    let symbol = interp.actor_symbol(heap, |s| s.state(state));
    Ok(PrimResult::Return(symbol))
}

/// `ActorReference >> name`.
pub fn prim_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if interp.actor_of_reference(heap, receiver).is_none() {
        return Ok(PrimResult::Fail);
    }
    Ok(PrimResult::Return(rt_slot(
        heap,
        receiver,
        actor_reference::NAME,
    )?))
}

/// `ActorControl >> reference`: the control's principal only — the spawning process, or a turn
/// of the actor holding `Actor currentControl`.
pub fn prim_control_reference(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let control = call.receiver(process);
    match interp.actor_of_control(heap, control) {
        Some((aid, principal))
            if principal.0 == process.pid
                && (interp.spawner_holds(process, aid, principal)
                    || interp.turn_actor(process) == Some(aid)) =>
        {
            Ok(PrimResult::Return(rt_slot(
                heap,
                control,
                actor_control::REFERENCE,
            )?))
        }
        _ => Ok(PrimResult::Fail),
    }
}

/// `Actor class >> current`: the running turn's actor reference, or `nil`.
pub fn prim_current(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let reference = interp
        .turn_actor(process)
        .and_then(|aid| interp.ledger.with_actor(aid, |r| r.reference))
        .unwrap_or(interp.nil);
    Ok(PrimResult::Return(reference))
}

/// `Actor class >> privateDeclareEnvironment: anArray` (§13.3; ADR-017 C.3 and its open question
/// 5; slice WS-MV3b, its review's m2 and m3): the actor's declared initialization environment,
/// declared once, by its own init turn — the spawn path's last step —, a flat Array of
/// `DynamicBinding`, value pairs that every later turn receives as its dynamic bindings
/// (`Interpreter::materialise_turn`), and so the children those turns create. Fails outside an
/// init turn, when the actor declared one already, for anything but an Array of pairs, and —
/// since the slice's second review — for a pair that is not one of the spawner's own bindings
/// with its value at the spawn (`prim_spawn`'s offer), so that the init turn of an actor an
/// evaluation started names no other writer than the evaluation's.
/// The record keeps a copy of the pairs, the runtime's own, and the Array stays the caller's.
pub fn prim_declare_environment(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(turn) = process.turn else {
        return Ok(PrimResult::Fail);
    };
    if turn.kind != MessageKind::Init || interp.turn_actor(process) != Some(turn.actor) {
        return Ok(PrimResult::Fail);
    }
    let given = call.arg(process, 0);
    if !given.is_reference() || heap.format(given) != mt_core::Format::Pointers {
        return Ok(PrimResult::Fail);
    }
    let len = interp.logical_len(heap, given);
    if !len.is_multiple_of(2) {
        return Ok(PrimResult::Fail);
    }
    // The Array is the caller's, who can store something else into it at any time, and others can where it
    // lies in a shared region. So it is read once, and what was read is compared and kept.
    let pairs = match crate::primitives::read_arguments(interp, heap, process, given, len) {
        Ok(pairs) => pairs,
        Err(refused) => {
            return Ok(crate::primitives::fault(
                interp, heap, process, call, refused,
            ));
        }
    };
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(&pairs);
    let environment = interp.new_runtime_array(heap, process, len);
    let pairs = interp.scratch.split_off(mark);
    let environment = environment?;
    for (i, &each) in pairs.iter().enumerate() {
        rt_set_slot(heap, environment, i, each)?;
    }
    heap.set_tag(environment, Tag::VALUE);
    // ADR-037 C.4, G (slice WS-Y3): the declared environment goes into the actor's record.
    heap.local_escape(environment);
    // Only what the spawner offered (`prim_spawn`; slice WS-MV3b, its second review): every
    // pair a binding the spawner had, with the spawner's value, compared by identity; nothing
    // when it had none. An even Array is a declaration made already.
    let nil = interp.nil;
    let offered = interp
        .ledger
        .with_actor(turn.actor, |r| r.environment)
        .unwrap_or(Oop::NULL);
    let offered_len = if offered.is_null() || offered == nil {
        0
    } else if heap.len(offered).is_multiple_of(2) {
        return Ok(PrimResult::Fail);
    } else {
        heap.len(offered) - 1
    };
    for [key, value] in pairs.as_chunks().0 {
        let mut had = false;
        for j in 0..offered_len / 2 {
            if rt_slot(heap, offered, 2 * j)? == *key
                && rt_slot(heap, offered, 2 * j + 1)? == *value
            {
                had = true;
                break;
            }
        }
        if !had {
            return Ok(PrimResult::Fail);
        }
    }
    let declared = interp
        .ledger
        .with_actor(turn.actor, |r| {
            if r.environment == offered {
                r.environment = environment;
                true
            } else {
                false
            }
        })
        .unwrap_or(false);
    Ok(if declared {
        PrimResult::Return(call.arg(process, 0))
    } else {
        PrimResult::Fail
    })
}

/// `Actor class >> currentControl`: a fresh control of the running turn's actor whose principal
/// is the turn (ADR-017 E.2); fails outside a turn.
pub fn prim_current_control(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let Some(aid) = interp.turn_actor(process) else {
        return Ok(PrimResult::Fail);
    };
    let control = {
        let mut roots: [&mut dyn Roots; 1] = [process];
        interp.alloc_runtime(
            heap,
            &mut roots,
            well_known_classes::ACTOR_CONTROL,
            actor_control::SLOT_COUNT,
        )?
    };
    let reference = interp
        .ledger
        .with_actor(aid, |r| r.reference)
        .unwrap_or(interp.nil);
    rt_set_slot(heap, control, actor_control::ACTOR, actor_id_oop(aid)?)?;
    rt_set_slot(
        heap,
        control,
        actor_control::PRINCIPAL,
        small(Pid(process.pid).as_small()),
    )?;
    rt_set_slot(heap, control, actor_control::REFERENCE, reference)?;
    Ok(PrimResult::Return(control))
}

/// Whether the method sending `Actor class >> privateSpawn:spec:` is one of `Actor`'s own, either
/// side, the class compared by identity with the kernel's `Actor` (slice WS-MV6, [`prim_spawn`]).
fn spawn_permitted(interp: &Interpreter, heap: &Heap, process: &Process) -> bool {
    match (
        crate::primitives::caller_instance_class(interp, heap, process),
        interp.global_class_object(heap, "Actor"),
    ) {
        (Some(caller), Some(actor)) => caller == actor,
        _ => false,
    }
}

/// Whether `oop` is an `ActorMessage` the runtime made (slice WS-RG): runtime-protected, as
/// `Interpreter::new_actor_message` allocates it with its argument Array. A look-alike's
/// `ARGUMENTS` slot names what its maker chose, and `privateRunOn:` pushes that object's slots —
/// a real control's protected ones too — in the number it finds, whatever the selector takes.
fn is_actor_message(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::ACTOR_MESSAGE)
        && heap.len(oop) >= actor_message::SLOT_COUNT
        && heap.tag(oop) == Tag::RUNTIME
}

/// `ActorMessage >> selector` (slice WS-MV6; ADR-017's amendment "an actor's protocol"): the
/// selector the turn performs, a Symbol, read from the message's runtime-protected slot, so that
/// `ActorMessage >> runOn:` asks the behaviour whether it takes a turn of it before any of its
/// methods runs (`Object >> acceptsActorMessage:`). Fails for any receiver that is no message.
pub fn prim_message_selector(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let message = call.receiver(process);
    if !is_actor_message(interp, heap, message) {
        return Ok(PrimResult::Fail);
    }
    Ok(PrimResult::Return(rt_slot(
        heap,
        message,
        actor_message::SELECTOR,
    )?))
}

/// `ChangeJournalBinding >> valueOfSender`: what the process that sent the running turn's message had the
/// receiver bound to when it sent it (`push_sender`). Fails outside a turn, in a child that
/// a turn creates, and where the sender had it unbound.
pub fn prim_sender_binding(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let binding = call.receiver(process);
    let turn = process
        .turn
        .filter(|turn| interp.turn_actor(process) == Some(turn.actor));
    let message = turn.and_then(|turn| {
        let active = interp.ledger.with_actor(turn.actor, |r| r.active);
        active.flatten().map(|queued| queued.message)
    });
    let Some(message) = message else {
        return Ok(PrimResult::Fail);
    };
    for i in (actor_message::SLOT_COUNT..heap.len(message)).step_by(2) {
        if rt_slot(heap, message, i)? == binding {
            return Ok(PrimResult::Return(rt_slot(heap, message, i + 1)?));
        }
    }
    Ok(PrimResult::Fail)
}

/// `ActorMessage >> privateRunOn: aTarget` (C.5): the message's selector with its
/// runtime-protected arguments, sent to `aTarget` by a flat re-dispatch.
pub fn prim_message_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let message = call.receiver(process);
    if !is_actor_message(interp, heap, message) {
        return Ok(PrimResult::Fail);
    }
    let target = call.arg(process, 0);
    let selector = rt_slot(heap, message, actor_message::SELECTOR)?;
    let arguments = rt_slot(heap, message, actor_message::ARGUMENTS)?;
    let arity = heap.len(arguments);
    process.stack.truncate(call.base - 1);
    process.stack.push(target);
    for i in 0..arity {
        let argument = rt_slot(heap, arguments, i)?;
        process.stack.push(argument);
    }
    Ok(PrimResult::Control(
        interp.send(heap, process, selector, arity, None),
    ))
}

impl Interpreter {
    /// The actor and the principal an `ActorControl` names — whether or not the actor's record
    /// still exists (see [`Interpreter::actor_of_reference`]).
    pub fn actor_of_control(&self, heap: &Heap, oop: Oop) -> Option<(ActorId, Pid)> {
        // Slice WS-RG: the runtime's own control (runtime-protected), never a look-alike.
        if !self.is_instance_of_well_known(heap, oop, well_known_classes::ACTOR_CONTROL)
            || heap.len(oop) < actor_control::SLOT_COUNT
            || heap.tag(oop) != Tag::RUNTIME
        {
            return None;
        }
        let aid = read_actor_id(heap, oop, actor_control::ACTOR)?;
        let principal = Pid::from_small(rt_int(heap, oop, actor_control::PRINCIPAL).ok()?)?;
        Some((aid, principal))
    }

    /// Whether `process` is the spawner a control naming `principal` speaks for (ADR-017 E.2,
    /// open question 7): the control's principal is the running process and the process that
    /// spawned actor `aid`. A restored actor has no spawner (`Pid(0)`, ADR-017 H), so a control
    /// saved in an image authorizes nothing, whichever process later receives its old pid. Once
    /// the actor's record is reclaimed (ADR-017 amendment "M4 slice 0") the spawner is no longer
    /// recorded: a control then speaks for its principal when the actor was spawned in this
    /// session — the spawn control's principal is the spawner, and a turn's control names a
    /// turn that ended for good — and for nobody when the actor came from an image, so the
    /// answer does not change when the record goes.
    pub fn spawner_holds(&self, process: &Process, aid: ActorId, principal: Pid) -> bool {
        principal.0 == process.pid
            && match self.ledger.actor_spawner(aid) {
                Some(spawner) => spawner == principal,
                None => self.ledger.actor_spawned_in_session(aid),
            }
    }
}

/// The SmallInteger an `ACTOR` slot holds for `aid` ([`ActorId::pack`]): the actor table keeps
/// every slot and generation within an id's halves (it retires a slot whose generations are
/// spent), so the packing never fails for an id it issued.
pub(crate) fn actor_id_oop(aid: ActorId) -> Result<Oop, VmError> {
    aid.pack()
        .map(small)
        .ok_or(VmError::Layout("an actor id beyond a SmallInteger"))
}

/// The actor id a runtime-protected object keeps at `index` (an `ACTOR` slot), if it holds a
/// packed one.
pub(crate) fn read_actor_id(heap: &Heap, oop: Oop, index: usize) -> Option<ActorId> {
    rt_int(heap, oop, index).ok().and_then(ActorId::unpack)
}

/// Traces the ledger, a GC root (ADR-003), for the interpreter that traces the shared state
/// (`Interpreter`'s `Roots::trace`): when a collection's leader is tracing its roots on this
/// thread, every actor record that `ActorRecord::is_collectable` answers for — accepting, past its
/// init turn, idle, unheld — is named to the collection as an ephemeron root (ADR-023 D.4; slice
/// WS-W2.3; `mt_heap::EphemeronRoots`), its reference the key and its behaviour, name, reporter and
/// environment the value part, and every other oop the ledger holds is visited; at any other time
/// — an image save's enumeration of its persisted roots, a test's trace — every record is visited
/// strongly. The naming is dropped, handing the pairs to the collection, before this returns. The
/// holder ([`ActorRoots`]) is made afresh over the ledger the interpreter holds now, which
/// `Interpreter::set_ledger` may have replaced.
pub(crate) fn trace_ledger(ledger: &Arc<Ledger>, visitor: &mut dyn FnMut(&mut Oop)) {
    let holder: Arc<dyn EphemeronRootHolder> = Arc::new(ActorRoots(Arc::clone(ledger)));
    match EphemeronRoots::open(&holder) {
        Some(mut roots) => ledger.trace_roots_with(visitor, &mut NamedActors(&mut roots)),
        None => ledger.trace_roots(visitor),
    }
}

/// The holder of the actor table's ephemeron roots (ADR-023 D.4; `mt_heap::EphemeronRootHolder`):
/// after the fixpoint of a collection that took them, the world still stopped and the new space
/// installed, it hands each named record's fate to its ledger
/// (`Ledger::settle_actor_ephemerons`): a reached record takes its relocated reference and value
/// part, an unreached one is passed to `Terminated` and reclaimed, its oops dropped unread. Neither
/// allocates in the heap.
pub(crate) struct ActorRoots(Arc<Ledger>);

impl EphemeronRootHolder for ActorRoots {
    fn settle(&self, pairs: &[SettledEphemeronRoot<'_>]) {
        self.0.settle_actor_ephemerons(pairs.iter().map(|pair| {
            let aid = ActorId::new((pair.tag >> 32) as u32, pair.tag as u32);
            let fate = match pair.key {
                Some(key) => ActorEphemeron::Reached {
                    key,
                    value_part: <[Oop; ACTOR_VALUE_PART]>::try_from(pair.value_part)
                        .expect("a record's value part is named whole (ADR-023 D.4)"),
                },
                None => ActorEphemeron::Unreached,
            };
            (aid, fate)
        }));
    }
}

/// The ledger's naming of its collectable records into one collection's ephemeron roots (ADR-023
/// D.4): the tag is the record's [`ActorId`], its slot in the high and its generation in the low
/// half, which [`ActorRoots`] reads back.
struct NamedActors<'a>(&'a mut EphemeronRoots);

impl ActorEphemerons for NamedActors<'_> {
    fn name(&mut self, aid: ActorId, key: Oop, value_part: [Oop; ACTOR_VALUE_PART]) -> bool {
        let tag = (u64::from(aid.slot) << 32) | u64::from(aid.generation);
        self.0.name(tag, key, &value_part);
        true
    }
}
