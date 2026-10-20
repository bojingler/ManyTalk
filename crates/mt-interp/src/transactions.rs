//! Transactions (§16–19; ADR-019 B, C, H, L, O): `Transaction atomic:` and its abort boundary, the
//! access mode of an attempt, deferred effects and failure export, implemented beside the
//! interpreter loop they switch — as `structured` is for ADR-018 — and registered by `mt-tx`
//! (`mt_tx::PRIMITIVES`, as `mt_facilities::structured` registers `structured`'s rows).
//!
//! # What slice WS-T1.1 builds: attempts over owner-only state
//!
//! - **The modes** (C.1; ADR-015 §4). [`Mode`] is what a step is generic over: `Plain`, ordinary
//!   execution, and [`InAttempt`], whose barrier access [`AttemptAccess`] wraps the running
//!   attempt's record. `exec::step::<M>`, `exec::exec::<M>`, `Interpreter::send_in::<M>` and
//!   `Interpreter::step_native::<M>` are instantiated once per mode; `Interpreter::run_for` reads
//!   `Process.txn` once and loops the steps of that mode, re-dispatching on
//!   [`Step::ModeSwitch`], which entry, commit and rollback answer. `send_in::<Plain>` calls a
//!   primitive's `fun` with no transaction test; `send_in::<InAttempt>` calls its
//!   `fun_in_attempt` when it has one — the reflective and builder stores (C.5) and the staged
//!   refusal of shared cells below.
//! - **Entry** (B.4) by `atomicRun` ([`prim_atomic_run`]): the reporting reservation
//!   ([`TxHooks::reserve_failure`]), the record (`mt_process::Attempt`: a fresh id, its age,
//!   `rv := GVC`, the code epoch, the entry checkpoint, a fresh `Process.epoch`), the boundary
//!   frame (`NativeKind::AtomicBoundary { Body }` marked `Marker::AbortBoundary`), the attach
//!   of the attempt to the worker, `#atomicEntered`, and the block activated above the frame.
//!   Inside an attempt `atomicRun` evaluates its block in place (flattened nesting, B.2).
//! - **The undo log** (C.2, C.3). [`AttemptAccess::write_owned`] logs a unit's old contents
//!   before the barrier stores — once while the 64-entry filter remembers it — unless the attempt
//!   allocated the object, which a range check over its chunks tells
//!   (`mt_process::Attempt::owns`). Stores into an older `Context` (`StoreOuterTemporary`,
//!   `contextTempAt:put:`) and the reflective and builder stores go through it too, and so does
//!   the `signalContext` store into an exception older than the attempt.
//! - **The boundary frame** (B.5, B.7, L.2–L.4; `Interpreter::step_atomic_boundary`). The
//!   unwinder hands it every transfer that leaves the attempt (`Interpreter::unwind`), as it hands
//!   a scope's exit its own. A normal return and every valid transfer out of the attempt commit:
//!   `#atomicBeforeCommit`, the commit — with an empty redo buffer, no lock and no tick (D.5) —,
//!   the chunks relabelled committed, `#atomicCommitted`, then the transfer completes. An `Error`
//!   that no handler inside accepts crosses (the handler search ends at the boundary, L.1's rule
//!   for round 1: any other exception ends its search there and runs its default action inside):
//!   its in-scope cleanups run, the hook [`TxHooks::export`] reads it before the rollback, the
//!   rollback restores, `#atomicRolledBack`, the frame pops and [`TxHooks::reconstruct`]'s fresh
//!   exception is signalled at the `atomic:` send. A cancellation delivered inside rolls back and
//!   goes on below.
//! - **Rollback allocates nothing** (B.7; `Interpreter::rollback_attempt`): the undo log replayed
//!   backwards with trusted stores, the entry checkpoint swapped back in, the quota charges
//!   credited back (C.6), the chunks detached and discarded — inside a `NoAllocZone`. In debug
//!   builds every rollback and every end of a run asserts that no collection has cleared a
//!   reference into a discarded chunk (`Interpreter::check_discards`,
//!   `GcStats::discarded_refs_cleared`).
//! - **The chunks follow the process** (B.8): the executor attaches the attempt when it takes the
//!   process and detaches it whenever the run ends; a process that ends fatally inside an
//!   attempt is rolled back by its settlement (`Interpreter::end_attempt_at_settlement`). What
//!   must outlive the attempt is allocated outside its chunks (C.6): interned Symbols, the
//!   contexts of frames older than it, the non-resumable table, the reserved failure and the
//!   export.
//!
//! # Staged limitations of round 1 (refusals before effect)
//!
//! - **Region 0** (ADR-019 R): a write inside an attempt to a `var` class variable, a class-side
//!   `var` slot or a region-0 object's slot is refused with `TransactionEffectError`
//!   ([`REGION_ZERO_STAGED`]); reads are single sequentially consistent loads, untracked. WS-T2.2
//!   lifts it.
//! - **`SharedStorage` cells**: a cell write inside an attempt — `at:put:` on a
//!   `SharedReference`, a holder's `Granted` cell included — is refused with
//!   `TransactionEffectError` ([`CELL_WRITE_STAGED`], [`prim_shared_write_staged`]); a cell read is
//!   `Plain`'s versioned read, untracked. WS-T1.2 brings TL2 inside attempts.
//! - **Exceptions at the boundary**: only an `Error` crosses; L.1's full rule, the effect gate
//!   (H.1), `isActive`, `afterCommit:`, `#atomicAbortIntercepted` and code changes dooming
//!   attempts (B.10) are WS-T1.3's. The retry (B.6, [`Interpreter::retry_attempt`]) is WS-T1.2's.
//! - **The hooks** ([`TxHooks`]) are set by `mt_tx::install`; their bodies there are interim
//!   (WS-T1.1) until WS-X1.1 writes the export, the reconstruction and the reservation of
//!   L.3–L.7. Without hooks — an interpreter `mt_tx::install` never saw — `atomicRun` fails into
//!   its method body.

use std::sync::atomic::Ordering;

use mt_authority::tm::Location;
use mt_authority::{AccessFault, AccessMode, ModeFault, Plain, SharedTables};
use mt_core::layout::{
    IMAGE_SHARED_TAG, process_object, shared_storage_object, well_known_classes,
};
use mt_core::no_alloc::NoAllocZone;
use mt_core::{Format, Oop};
use mt_heap::Heap;
use mt_ledger::MinimalFailure;
use mt_process::attempt::{EntryCheckpoint, Undone};
use mt_process::{
    AtomicPhase, Attempt, ExitTransfer, FaultCompletion, FrameKind, Marker, NativeKind, Pending,
    Process, RetryWait, Termination,
};

use crate::placeholders::global_names;
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{rt_slot, small};
use crate::{Interpreter, Step, VmError};

/// What the export at an abort boundary produced (ADR-019 L.3, L.7): the `TxHooks::export`
/// result the boundary hands to `TxHooks::reconstruct` after the rollback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    /// A `FailureDescription` for the receiving domain, allocated outside the attempt's chunks
    /// (`AllocationClass::Reporting`, `AllocRequest::outside_attempt`; L.3).
    Description(Oop),
    /// The encoding could not allocate, or a fault hook fired (§27.6.10 row 3): the receiving
    /// domain gets the reserved `TransactionFailure` filled with this record, without allocating
    /// (L.7; §27.6.4).
    Minimal(MinimalFailure),
    /// A read of the export could not be made consistent: the attempt retries instead of
    /// exporting (L.3; §19.2: "internal conflict retries do not export application failure
    /// descriptions").
    Retry,
}

/// `TxHooks::reserve_failure` (ADR-019 B.4 step 1, L.7): secures the reporting reservation of an
/// attempt's entry in `Process.reserved_failure` — the one held when it was allocated with the
/// tag `Interpreter::runtime_tag` answers now, else a `TransactionFailure` allocated with that
/// tag outside any attempt (`AllocationClass::Reporting`, after the fault hook
/// `(BeforeCompoundAcceptance, Reporting, AttemptEntry)`). `Ok(false)` when it cannot: the entry
/// signals `ResourceExhausted` before any effect.
pub type ReserveFailure = fn(&mut Interpreter, &mut Heap, &mut Process) -> Result<bool, VmError>;

/// `TxHooks::export` (ADR-019 L.3; §18.2 step 4, §19.3–19.6, §19.11.5): encodes the exception
/// crossing the boundary for the receiving domain before the rollback, through the trusted
/// encoder with `Recipient::AbortBoundary`, reading the attempt's view. The exception is the
/// argument; the implementation roots it across its allocations. The boundary frame on top of
/// the stack holds it meanwhile.
pub type ExportFailure =
    fn(&mut Interpreter, &mut Heap, &mut Process, Oop) -> Result<Export, VmError>;

/// `TxHooks::reconstruct` (ADR-019 L.4; §18.2 steps 5–8, §19.9): after the rollback, the fresh
/// exception the `atomic:` send signals — a typed reconstruction, or a `TransactionFailure`
/// (descriptive delivery, or the reserved one under exhaustion, L.6–L.7) — built with the tag
/// `Interpreter::runtime_tag` answers, after the fault hook `(DuringFailureEncoding, Reporting,
/// FailureReconstruct)`. The boundary frame has popped: an oop the export holds is rooted by the
/// implementation across its allocations.
pub type Reconstruct =
    fn(&mut Interpreter, &mut Heap, &mut Process, Export) -> Result<Oop, VmError>;

/// The transaction hooks (ADR-019 A.6, L): function pointers that `mt_tx::install` sets, as
/// `mt_facilities::install` sets the `FailureEncoder`, because their bodies need the facilities'
/// encoder and reconstructor, which live above this crate. Copied into every sibling interpreter.
#[derive(Clone, Copy, Debug)]
pub struct TxHooks {
    /// The reporting reservation of an entry ([`ReserveFailure`]).
    pub reserve_failure: ReserveFailure,
    /// The export at the boundary ([`ExportFailure`]).
    pub export: ExportFailure,
    /// The reconstruction after the rollback ([`Reconstruct`]).
    pub reconstruct: Reconstruct,
}

/// The text of round 1's refusal of a region-0 write inside an attempt (ADR-019 R, "Region 0
/// until T2.2"; D.7): `TransactionEffectError` before effect.
pub const REGION_ZERO_STAGED: &str = "a write to region 0 (a var class variable, a class-side var slot, a region-0 object's slot) inside a transaction: region 0 inside transactions arrives with WS-T2.2";

/// The text of round 1's refusal of a `SharedStorage` cell write inside an attempt (slice
/// WS-T1.1's staged limitation; TL2 inside attempts is WS-T1.2's).
pub const CELL_WRITE_STAGED: &str = "a SharedStorage cell write inside a transaction: shared cells inside transactions arrive with WS-T1.2";

// ---------------------------------------------------------------------------------------------
// The modes (C.1)
// ---------------------------------------------------------------------------------------------

/// The access mode a step runs in (ADR-019 C.1; ADR-015 §4): what `exec::step::<M>`,
/// `Interpreter::send_in::<M>` and `Interpreter::step_native::<M>` are generic over. Two
/// instances: `mt_authority::Plain`, ordinary execution, whose access is the barrier's `Plain`
/// itself — a unit struct, so passing it costs nothing — and [`InAttempt`], whose access
/// [`AttemptAccess`] wraps the attempt's record. The mode is chosen per dispatch
/// (`Interpreter::run_for`), never tested per access.
pub trait Mode: Copy + 'static {
    /// Whether this is an attempt's mode: a constant, so the arms that only an attempt needs
    /// (the logging of older contexts' stores, the staged refusals, `fun_in_attempt`) compile
    /// away in `Plain`.
    const IN_ATTEMPT: bool;
    /// The barrier's mode for one access.
    type Access<'a>: AccessMode;
    /// The access over the process's record (`Process.attempt`), borrowed for one access.
    fn access(attempt: &mut Option<Box<Attempt>>) -> Self::Access<'_>;
}

impl Mode for Plain {
    const IN_ATTEMPT: bool = false;
    type Access<'a> = Plain;

    #[inline(always)]
    fn access(_: &mut Option<Box<Attempt>>) -> Plain {
        Plain
    }
}

/// The mode of a step inside a transaction's attempt (ADR-019 C.1): the instance of [`Mode`]
/// whose access is [`AttemptAccess`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InAttempt;

impl Mode for InAttempt {
    const IN_ATTEMPT: bool = true;
    type Access<'a> = AttemptAccess<'a>;

    #[inline]
    fn access(attempt: &mut Option<Box<Attempt>>) -> AttemptAccess<'_> {
        AttemptAccess {
            attempt: attempt.as_deref_mut(),
        }
    }
}

/// The barrier's mode inside an attempt (ADR-019 C.1, C.2; `mt_authority::AccessMode`): wraps
/// the running attempt's record for one access. Owned writes are undo-logged before the store,
/// unless the attempt allocated the object (a range check over its chunks); owned reads are the
/// barrier's plain loads. Shared accesses are round 1's: a read is `Plain`'s versioned read,
/// untracked; a write is refused before effect (region 0 until WS-T2.2, cells until WS-T1.2), but
/// for an object the attempt allocated itself, which it writes in place (J.7). Without a record —
/// a step whose `Process.txn` a test set by hand, or the rest of the step that ended the attempt
/// — every access is `Plain`'s.
pub struct AttemptAccess<'a> {
    attempt: Option<&'a mut Attempt>,
}

impl<'a> AttemptAccess<'a> {
    /// The access over `attempt`.
    pub fn of(attempt: &'a mut Attempt) -> AttemptAccess<'a> {
        AttemptAccess {
            attempt: Some(attempt),
        }
    }
}

/// The 64-bit unit `unit` of the byte object `object` (bytes `8·unit ..`, little-endian, the
/// bytes past the object's end as zero): what a byte write into the unit changes (D.1, C.2).
fn byte_unit(heap: &Heap, object: Oop, unit: usize) -> u64 {
    let len = heap.len(object);
    let mut word = [0u8; 8];
    for (k, b) in word.iter_mut().enumerate() {
        let i = unit * 8 + k;
        if i < len {
            *b = heap.byte(object, i);
        }
    }
    u64::from_le_bytes(word)
}

/// Writes the 64-bit unit `word` back into the byte object `object` (bytes past its end
/// skipped). Allocation-free.
fn restore_byte_unit(heap: &Heap, object: Oop, unit: usize, word: u64) {
    let len = heap.len(object);
    for (k, b) in word.to_le_bytes().into_iter().enumerate() {
        let i = unit * 8 + k;
        if i < len {
            heap.set_byte(object, i, b);
        }
    }
}

/// The contents of `location` a rollback restores (C.2): a pointer slot's reference, the 64-bit
/// unit of a byte or word object, a cell's value.
fn old_contents(heap: &Heap, location: Location) -> Undone {
    match location {
        Location::Slot { object, slot } => match heap.format(object) {
            Format::Bytes => Undone::Word(byte_unit(heap, object, slot)),
            Format::Words => Undone::Word(heap.word(object, slot)),
            _ => Undone::Oop(heap.slot(object, slot)),
        },
        Location::Cell { storage, index } => {
            Undone::Oop(heap.slot_seqcst(storage, shared_storage_object::value_slot(index)))
        }
    }
}

/// Logs the old contents of `location`, about to be written, into `attempt`'s undo log, unless
/// the attempt allocated its object (ADR-019 C.2, C.3): the one place every owned write inside an
/// attempt is recorded. The caller checked the location's bounds.
fn log_owned(attempt: &mut Attempt, heap: &Heap, location: Location) {
    let object = location.object();
    if attempt.owns(heap, object) {
        return;
    }
    let old = old_contents(heap, location);
    attempt.undo.log(location, old, heap.ident_hash(object));
}

impl AccessMode for AttemptAccess<'_> {
    fn write_owned(&mut self, heap: &Heap, location: Location) -> Result<(), ModeFault> {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return Ok(());
        };
        let object = location.object();
        // A byte or word unit of a region-0 object reaches the owned hook too (the barrier's
        // byte and word writes, ADR-019 A.5's notes): refused like its pointer slots, but where
        // the attempt allocated the object itself (J.7).
        if heap.tag(object).0 == IMAGE_SHARED_TAG && !attempt.owns(heap, object) {
            return Err(ModeFault::Access(AccessFault::TransactionEffect(
                REGION_ZERO_STAGED,
            )));
        }
        log_owned(attempt, heap, location);
        Ok(())
    }

    fn read_shared(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<Oop, ModeFault> {
        // Round 1 (ADR-019 R): a single sequentially consistent load of a region-0 slot, or the
        // versioned read of a cell, untracked — WS-T1.2 and WS-T2.2 make them transactional.
        mt_authority::shared::plain_read(tables, heap, location)
    }

    fn write_shared(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
        value: Oop,
    ) -> Result<(), ModeFault> {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return mt_authority::shared::plain_write(tables, heap, location, value);
        };
        match location {
            // The attempt's own allocation is owner-only wherever it lives (§3.4.1; J.7): in
            // place, no log (a discard takes it away).
            Location::Slot { object, slot } if attempt.owns(heap, object) => {
                heap.set_slot(object, slot, value);
                Ok(())
            }
            Location::Slot { .. } => Err(ModeFault::Access(AccessFault::TransactionEffect(
                REGION_ZERO_STAGED,
            ))),
            Location::Cell { .. } => Err(ModeFault::Access(AccessFault::TransactionEffect(
                CELL_WRITE_STAGED,
            ))),
        }
    }
}

/// The step that began or ended an attempt answers [`Step::ModeSwitch`] where it would have
/// answered `Continue`, so `run_for` re-dispatches before the next instruction (C.1); every other
/// end of the step leaves `run_for`, whose next call reads `Process.txn` again.
fn switched(step: Step) -> Step {
    match step {
        Step::Continue => Step::ModeSwitch,
        other => other,
    }
}

/// Pops the native frame on top and drops its receiver and arguments (its drop hook runs).
fn pop_frame(process: &mut Process) {
    if let Some(frame) = process.pop_frame() {
        process.stack.truncate(frame.receiver_slot());
    }
}

// ---------------------------------------------------------------------------------------------
// The primitives (O)
// ---------------------------------------------------------------------------------------------

/// `Transaction class >> privateAtomic: aBlock` (`atomicRun`; ADR-019 B.1–B.7, L; §16.1, §18.1):
/// one attempt of the transaction, flattened inside an attempt (B.2): there the block is
/// evaluated in place, as `value` evaluates it. Outside, the entry of B.4, then the block in the
/// attempt's mode. Fails into the method body for anything but a block of no argument, and
/// when no transaction hooks are installed (`mt_tx::install`); signals `ResourceExhausted`
/// before any effect when the reservation or an attempt id cannot be had.
pub fn prim_atomic_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 1 || interp.block_arity(heap, call.arg(process, 0)) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        // B.2: no attempt, no boundary, no checkpoint, no reservation: the block runs where the
        // send's receiver was, and its value answers the send.
        let block = call.arg(process, 0);
        process.stack.truncate(call.base - 1);
        return Ok(PrimResult::Control(interp.invoke_block(
            heap,
            process,
            block,
            &[],
        )));
    }
    let Some(hooks) = interp.tx_hooks else {
        return Ok(PrimResult::Fail);
    };
    // B.4 step 1: the reporting reservation, outside any attempt, before any effect (L.7).
    if !(hooks.reserve_failure)(interp, heap, process)? {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the reserved TransactionFailure of a transaction's entry could not be allocated (ADR-019 L.7)",
        );
    }
    let Some(id) = interp.world.next_attempt_id() else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            "the session's attempt ids are spent (ADR-019 A.1)",
        );
    };
    // Step 2: the record. Nothing below allocates on the heap: the oops read here stay valid.
    let rv = mt_authority::shared::GVC.load(Ordering::SeqCst);
    let code_epoch = interp.code_epoch();
    let name = if process.object.is_reference() {
        rt_slot(heap, process.object, process_object::NAME)?
    } else {
        Oop::NULL
    };
    let checkpoint = EntryCheckpoint::capture(process, call.base - 1, name);
    // A fresh epoch, the attempt's id: the frames above the boundary carry it, every older frame
    // a smaller one (0 outside transactions; C.3).
    process.epoch = id.0;
    // Step 3: the boundary frame over the receiver and the block, and the one-load test.
    let boundary = process.push_native(
        NativeKind::AtomicBoundary {
            phase: AtomicPhase::Body,
        },
        Marker::AbortBoundary,
        call.arity,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    process.attempt = Some(Box::new(Attempt::new(
        id, boundary, id.0, rv, code_epoch, checkpoint,
    )));
    process.txn = Some(id);
    // Step 4: the attempt's allocations go to its chunks from here on (B.8).
    heap.begin_attempt(heap.worker(), id);
    // Step 5: a hold parks before the body, nothing locked; the frame arrives again when it is
    // stepped (`step_atomic_boundary`).
    if let Some(step) = interp.frame_checkpoint(heap, process, "atomicEntered") {
        return Ok(PrimResult::Control(switched(step)));
    }
    // Step 6: the block's first instruction runs in the attempt's mode.
    let block = process.stack[call.base];
    Ok(PrimResult::Control(switched(interp.invoke_block(
        heap,
        process,
        block,
        &[],
    ))))
}

/// `Transaction class >> isActive` (ADR-019 B.1): whether the active process runs in an attempt.
/// Fails into the method body until WS-T1.3 (R).
pub fn prim_transaction_is_active(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// `Transaction class >> afterCommit: aBlock` (ADR-019 H.4; §30.3): registers a deferred effect
/// with the attempt, or evaluates the block at once outside one. Fails into the method body until
/// WS-T1.3 (R).
pub fn prim_after_commit(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// `RuntimeDiagnostics class >> attempts` (ADR-019 N; §31): the live attempts, counts and pids
/// only. Fails into the method body until WS-T1.3 (R).
pub fn prim_attempts_snapshot(
    _: &mut Interpreter,
    _: &mut Heap,
    _: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Fail)
}

/// `sharedAtPut`'s function inside an attempt in round 1 (`PrimitiveEntry::fun_in_attempt`;
/// slice WS-T1.1's staged limitation): every `SharedReference >> at:put:` inside a transaction is
/// refused before effect with `TransactionEffectError` ([`CELL_WRITE_STAGED`]), the cell
/// untouched — a write in place would publish tentative state, and an abort could not undo it
/// without overwriting another process's write. WS-T1.2 registers the attempt's instantiation of
/// `mt_facilities::shared::at_put_in` instead, with WS-T2.1's TL2. Reads keep `Plain`'s versioned
/// read, untracked.
pub fn prim_shared_write_staged(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    interp.signal_from_primitive(
        heap,
        process,
        call,
        global_names::TRANSACTION_EFFECT_ERROR,
        CELL_WRITE_STAGED,
    )
}

// ---------------------------------------------------------------------------------------------
// The boundary frame (B.5, B.7, L.2–L.4)
// ---------------------------------------------------------------------------------------------

impl Interpreter {
    /// Records the transfer that reached the boundary frame at `index` (B.5, B.7): its phase
    /// becomes `Exit { transfer }`, replacing an earlier transfer — an exception escaping a
    /// cleanup replaces the transfer, as at a scope's boundary (§8.7's last paragraph,
    /// F-34.3-196). The frame stays the attempt's boundary (`Marker::AbortBoundary`) until the
    /// commit or the rollback, so an exception signalled before either crosses it.
    pub(crate) fn begin_atomic_exit(
        &mut self,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) {
        process.frames[index].kind = FrameKind::Native(NativeKind::AtomicBoundary {
            phase: AtomicPhase::Exit { transfer },
        });
    }

    /// Steps a transaction's boundary frame (B.4–B.7), which is on top: in `Body`, the block
    /// returned its value — the exit begins — or a hold at `#atomicEntered` was released and the
    /// block is activated; in `Exit`, the commit or the abort. The phase and the record together
    /// say what is done, so a hold at a post-effect checkpoint resumes the frame from there (P).
    pub(crate) fn step_atomic_boundary(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        phase: AtomicPhase,
    ) -> Step {
        match phase {
            AtomicPhase::Body => {
                let frame = process.frames[index];
                if process.stack.len() > frame.operand_base() {
                    // The block returned: its value is on the frame's operand stack (B.5).
                    self.begin_atomic_exit(process, index, ExitTransfer::Normal);
                    return self.step_atomic_exit(heap, process, index, ExitTransfer::Normal);
                }
                // The block was never activated: a hold at `#atomicEntered` released (B.4 step
                // 5). The holder's re-arrival passes; then step 6.
                if let Some(step) = self.frame_checkpoint(heap, process, "atomicEntered") {
                    return step;
                }
                let block = process.stack[frame.base as usize];
                self.invoke_block(heap, process, block, &[])
            }
            AtomicPhase::Exit { transfer } => self.step_atomic_exit(heap, process, index, transfer),
            AtomicPhase::Retry { .. } => Step::Error(VmError::Layout(
                "a retrying AtomicBoundary frame (ADR-019 B.6: the retry is WS-T1.2's)",
            )),
        }
    }

    /// The exit of the attempt (B.5, B.7): an exception's crossing and a cancellation abort, every
    /// other transfer commits.
    fn step_atomic_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) -> Step {
        match transfer {
            ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled)) => {
                self.abort_cancelled(heap, process, index)
            }
            ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(exception))) => {
                self.abort_crossing(heap, process, index, exception)
            }
            _ => self.commit_exit(heap, process, index, transfer),
        }
    }

    /// B.5: the block's return, or a transfer whose target lies below the boundary — a non-local
    /// return to a home below, `return:`, `retry`, `retryUsing:` or `resume:` of an exception
    /// whose handler is below — commits before the transfer becomes visible (§18.4).
    fn commit_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) -> Step {
        if process.attempt.is_some() {
            // Step 1: the attempt's structured descendants and transaction-local grants are M6's;
            // there are none in M5 (ADR-019 G).
            // Step 2: a hold parks before any orec is locked; the re-arrival passes.
            if let Some(step) = self.frame_checkpoint(heap, process, "atomicBeforeCommit") {
                return step;
            }
            // Step 3.
            self.commit_attempt(heap, process);
        }
        // Step 4: after the commit, which the record's absence records, so a hold here resumes
        // after it instead of committing again (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicCommitted") {
            return switched(step);
        }
        // Step 5: the `afterCommit:` blocks are WS-T1.3's (H.4). Step 6: the transfer completes.
        let step = match transfer {
            ExitTransfer::Normal => {
                let value = process
                    .stack
                    .last()
                    .copied()
                    .filter(|_| process.stack.len() > process.frames[index].operand_base())
                    .unwrap_or(self.nil);
                self.return_from_top(heap, process, value)
            }
            ExitTransfer::Pending(pending) => {
                pop_frame(process);
                self.unwind(heap, process, pending)
            }
        };
        switched(step)
    }

    /// B.7: a cancellation delivered inside the attempt reached the boundary after its in-scope
    /// cleanups ran tentatively: the attempt rolls back and the cancellation goes on below it,
    /// where the outer cleanups and handlers meet the restored state.
    fn abort_cancelled(&mut self, heap: &mut Heap, process: &mut Process, _index: usize) -> Step {
        if process.attempt.is_some() {
            self.rollback_attempt(heap, process);
        }
        // After the rollback, which the record's absence records (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicRolledBack") {
            return switched(step);
        }
        pop_frame(process);
        switched(self.unwind(heap, process, Pending::Terminate(Termination::Cancelled)))
    }

    /// L.2–L.4, as round 1 builds them: an exception crossed — its in-scope cleanups have run —;
    /// the export reads it before the rollback, the rollback restores, the boundary frame pops
    /// and the reconstruction is signalled at the `atomic:` send, so handler selection starts
    /// below the boundary (§18.2 steps 4–8) and no outside handler or `ensure:` block ran before
    /// the receiving domain's state was restored (§17.5). Across a hold at `#atomicRolledBack`
    /// the frame's transfer holds the export — the description, or a minimal record as a
    /// SmallInteger — in place of the crossing exception, which the attempt's discard takes away.
    fn abort_crossing(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        exception: Oop,
    ) -> Step {
        let Some(hooks) = self.tx_hooks else {
            return Step::Error(VmError::Layout(
                "an abort boundary without transaction hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        if process.attempt.is_some() {
            // Step 4: before the rollback, outside the attempt's chunks (L.3, WS-X1.1's body).
            let export = match (hooks.export)(self, heap, process, exception) {
                Ok(export) => export,
                Err(e) => return Step::Error(e),
            };
            let held = match export {
                Export::Description(description) => description,
                Export::Minimal(minimal) => small(minimal.pack()),
                Export::Retry => return self.retry_attempt(heap, process, RetryWait::None),
            };
            self.begin_atomic_exit(
                process,
                index,
                ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(held))),
            );
            // Step 5.
            self.rollback_attempt(heap, process);
        }
        // After the rollback, which the record's absence records (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicRolledBack") {
            return switched(step);
        }
        // The export, read afresh: a collection during a hold moved it.
        let held = match process.frames[index].kind {
            FrameKind::Native(NativeKind::AtomicBoundary {
                phase:
                    AtomicPhase::Exit {
                        transfer:
                            ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(held))),
                    },
            }) => held,
            _ => return Step::Error(VmError::Layout("an aborting AtomicBoundary frame")),
        };
        let export = match held.small_integer_value() {
            Some(packed) => Export::Minimal(
                MinimalFailure::unpack(packed)
                    .unwrap_or_else(|| {
                        MinimalFailure::new(mt_ledger::Reason::EncodingExhaustion, 0)
                    })
                    .with_origin(process.pid),
            ),
            None => Export::Description(held),
        };
        // Step 6: the receiving continuation; the mode switched with the rollback.
        pop_frame(process);
        // Steps 7–8.
        let failure = match (hooks.reconstruct)(self, heap, process, export) {
            Ok(failure) => failure,
            Err(e) => return Step::Error(e),
        };
        switched(self.signal_existing(heap, process, failure, FaultCompletion::PushValue))
    }

    /// B.5 step 3 with an empty redo buffer (D.5): the attempt commits at its last `rv` sample —
    /// no lock, no tick, no validation (B.10's code-epoch compare is WS-T1.3's) —; it is detached
    /// and its chunks become committed state, the record is dropped and `Process.txn` cleared.
    /// The quota charges stay: the allocations they paid for are committed. Allocation-free.
    fn commit_attempt(&mut self, heap: &mut Heap, process: &mut Process) {
        let _zone = NoAllocZone::enter();
        let Some(attempt) = process.attempt.take() else {
            return;
        };
        debug_assert!(
            attempt.redo.is_empty() && attempt.reads.is_empty(),
            "round 1's attempts record no shared access (ADR-019 R)"
        );
        let worker = heap.worker();
        if heap.current_attempt(worker) == Some(attempt.id) {
            let _ = heap.end_attempt(worker, attempt.id);
        }
        let committed = heap.commit_attempt(attempt.id, None);
        debug_assert!(committed.is_ok(), "the attempt is open on no worker");
        if let Some(i) = process.live_index(attempt.boundary) {
            process.frames[i].marker = Marker::None;
        }
        process.txn = None;
        process.epoch = 0;
        drop(attempt);
    }

    /// The rollback of an abort and of a fatal end (B.6 step 2, B.7; C.2–C.6), after every frame
    /// above the boundary is gone: the undo log replayed backwards with trusted stores, the entry
    /// checkpoint swapped back in (the `Process` object's name included), the lease quotas the
    /// attempt's allocations charged credited back, the attempt detached and its chunks
    /// discarded, the record dropped and `Process.txn` cleared. Inside a `NoAllocZone`: it
    /// allocates nothing (§27.6.8), and in debug builds an allocation panics. The boundary frame
    /// stays, no longer a boundary, for the caller to complete the transfer.
    pub(crate) fn rollback_attempt(&mut self, heap: &mut Heap, process: &mut Process) {
        self.check_discards(heap);
        let Some(mut attempt) = process.attempt.take() else {
            return;
        };
        let _zone = NoAllocZone::enter();
        // C.2, C.3: backwards, so the oldest contents of a unit logged twice come back last.
        for entry in attempt.undo.entries().iter().rev() {
            match (entry.location, entry.old) {
                (Location::Slot { object, slot }, Undone::Oop(old)) => {
                    heap.set_slot(object, slot, old)
                }
                (Location::Slot { object, slot }, Undone::Word(word)) => {
                    if heap.format(object) == Format::Bytes {
                        restore_byte_unit(heap, object, slot, word);
                    } else {
                        heap.set_word(object, slot, word);
                    }
                }
                (Location::Cell { storage, index }, Undone::Oop(old)) => {
                    heap.set_slot_seqcst(storage, shared_storage_object::value_slot(index), old)
                }
                (Location::Cell { .. }, Undone::Word(_)) => {}
            }
        }
        // C.4.
        attempt.checkpoint.restore_into(process);
        let name = attempt.checkpoint.name;
        if process.object.is_reference() && !name.is_null() {
            heap.set_slot(process.object, process_object::NAME, name);
        }
        // C.6: internal retries and aborts never wear a lease down.
        for (lease, words) in attempt.quota.charges() {
            self.ledger.refund_quota(lease, words);
        }
        // B.8: detached, then discarded: the next collection drops the chunks' objects.
        let worker = heap.worker();
        if heap.current_attempt(worker) == Some(attempt.id) {
            let _ = heap.end_attempt(worker, attempt.id);
        }
        let discarded = heap.discard_attempt(attempt.id);
        debug_assert!(discarded.is_ok(), "the attempt is open on no worker");
        if let Some(i) = process.live_index(attempt.boundary) {
            process.frames[i].marker = Marker::None;
        }
        process.txn = None;
        process.epoch = 0;
        drop(attempt);
    }

    /// B.7's fatal end: a process that ends in `Step::Error` inside an attempt is rolled back by
    /// its settlement (`Executor::settle`) before its outcome is published, so no attempt
    /// outlives its process and no chunk stays undecided. The frames at and above the boundary go
    /// first — their bounded hooks run —, so nothing of the process refers into the discarded
    /// chunks any more; then [`rollback_attempt`](Self::rollback_attempt). A no-op outside an
    /// attempt.
    pub(crate) fn end_attempt_at_settlement(&mut self, heap: &mut Heap, process: &mut Process) {
        let Some(boundary) = process.attempt.as_ref().map(|a| a.boundary) else {
            return;
        };
        if let Some(i) = process.live_index(boundary) {
            process.drop_frames_above(i);
            pop_frame(process);
        }
        self.rollback_attempt(heap, process);
    }

    /// Attaches `process`'s attempt, if it runs in one, to this worker (B.8): the executor calls it
    /// when it takes the process, so the attempt's allocations go to its own chunks on whichever
    /// worker runs it.
    pub(crate) fn attach_attempt(&self, heap: &mut Heap, process: &Process) {
        if let Some(attempt) = &process.attempt {
            let worker = heap.worker();
            if heap.current_attempt(worker) != Some(attempt.id) {
                heap.begin_attempt(worker, attempt.id);
            }
        }
    }

    /// Detaches `process`'s attempt, if attached to this worker (B.8): the executor calls it
    /// whenever a run ends — a yield, a park, a settlement — so another process on the worker
    /// never allocates into the attempt's chunks.
    pub(crate) fn detach_attempt(&self, heap: &mut Heap, process: &Process) {
        if let Some(attempt) = &process.attempt {
            let worker = heap.worker();
            if heap.current_attempt(worker) == Some(attempt.id) {
                let _ = heap.end_attempt(worker, attempt.id);
            }
        }
    }

    /// The debug assertion of B.7: no collection has cleared a reference into the chunks of a
    /// discarded attempt (`GcStats::discarded_refs_cleared`, "zero when undo logs did their
    /// job"). Nothing but a rollback discards chunks, so the count stays zero over a session; a
    /// cleared reference means a store into older storage escaped the undo log. Checked at every
    /// rollback and at the end of every run (`Executor::end_run`); one lock of the heap's
    /// statistics, in debug builds only.
    #[inline]
    pub(crate) fn check_discards(&self, heap: &Heap) {
        if cfg!(debug_assertions) {
            let cleared = heap.stats().discarded_refs_cleared;
            assert_eq!(
                cleared, 0,
                "a collection cleared {cleared} reference(s) into the chunks of a discarded attempt: a store into older storage escaped the undo log (ADR-019 B.7, C.2)"
            );
        }
    }

    /// The internal retry of an attempt (ADR-019 B.6; §16.5, §17.1): drops every frame above
    /// the boundary without running `ensure:` or `ifCurtailed:` blocks — only the bounded
    /// `RuntimeCleanup` hooks of native frames run —, rolls back (C: the undo log replayed, the
    /// redo buffer and the read set dropped, the entry checkpoint restored, the transaction-local
    /// grants returned, the quota charges credited back, the chunks discarded), and enters the
    /// boundary's `Retry { wait }` phase, whose `#atomicRetrying` is a cancellation point and
    /// whose next attempt takes a fresh id with the same age. Answers the step's end,
    /// `Step::ModeSwitch` (C.1). The triggers: a failed commit (D.5), a read whose extension
    /// failed (D.3), a changed code epoch (B.10), a waiting access inside the attempt (I.3,
    /// `RetryWait::Grants`), a transaction-local conflict with an older attempt (F.3, M6).
    ///
    /// Slice M5.0 fixed the signature; WS-T1.2 builds the transition and hands it to WS-A9 with
    /// [`RetryWait`]. Round 1's attempts never conflict (they record no shared access), so until
    /// then the call is a fatal error of the process.
    pub fn retry_attempt(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        wait: RetryWait,
    ) -> Step {
        let _ = (heap, process, wait);
        Step::Error(VmError::Layout(
            "an attempt to retry (ADR-019 B.6: the retry is WS-T1.2's)",
        ))
    }
}

/// Logs a trusted runtime store of `slot` of `object` — a runtime-handled field, such as an
/// exception's `signalContext` — into the attempt's undo log when the object is older than the
/// attempt (ADR-019 C.11's rule, ahead of WS-T1.4's audit): an abort restores it instead of
/// leaving a reference into the discarded chunks. Unlike [`AttemptAccess::write_owned`] it refuses
/// nothing: the field is the runtime's.
pub(crate) fn log_runtime_store(attempt: &mut Attempt, heap: &Heap, object: Oop, slot: usize) {
    if object.is_reference() && heap.format(object).holds_oops() && slot < heap.len(object) {
        log_owned(attempt, heap, Location::Slot { object, slot });
    }
}
