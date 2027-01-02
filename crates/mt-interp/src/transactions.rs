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
//!   `fun_in_attempt` when it has one — the reflective and builder stores (C.5) and, since
//!   WS-T1.2, the shared cells' accesses through TL2 (below).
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
//!   a scope's exit its own. A normal return and a non-local return out of the attempt commit:
//!   `#atomicBeforeCommit`, the commit (D.5; without a shared write no lock and no tick, and since
//!   WS-T1.2 through TL2), the chunks relabelled committed, `#atomicCommitted`, then the transfer
//!   completes. The completion of a handler that entered the transaction, and the choice of a
//!   restart outside it, abandon it (§18.5, below).
//!   An `Error`
//!   that no handler inside accepts crosses (the handler search ends at the boundary; in WS-T1.1
//!   no other exception crossed, and WS-T1.3 brings L.1's rule, below):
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
//!   process and detaches it whenever the run ends — the worker keeping the label's open chunk,
//!   which the label's next attach there continues in (slice WS-J3a) —; a process that ends
//!   fatally inside an attempt is rolled back by its settlement
//!   (`Interpreter::end_attempt_at_settlement`). What must outlive the attempt is allocated
//!   outside its chunks (C.6): interned Symbols, the contexts of frames older than it, the
//!   non-resumable table, the reserved failure and the export.
//!
//! # What slice WS-T1.2 builds: TL2 inside attempts, and the internal retry
//!
//! - **`SharedStorage` cells through TL2** (D.3–D.5; §16.3, §3.4.1). [`AttemptAccess`] reads a
//!   cell with `mt_authority::tm::Tx::read` — the attempt's own redo first, a read-set entry at a
//!   version within its read version, the lazy clock's sample-first extension past it — and
//!   buffers a write with `Tx::write`, touching no orec before the commit; the facilities'
//!   `sharedAt` and `sharedAtPut` reach it through their attempt instantiations (the rows'
//!   `fun_in_attempt`). The holder of an exclusive ordinary grant reads its `Granted` cells
//!   without a read-set entry and writes them in place under the undo log, which the rollback
//!   replays (C.2: owner-only for it). An attempt's entry samples its read version with
//!   `tm::read_version`.
//! - **The commit** (B.5 step 3, D.5): `Tx::commit` in the boundary's step — no lock and no tick
//!   for an empty redo buffer, else lock with the transaction's age (older wins, B.9), tick,
//!   validate, write back, release — and only then the chunks become committed state. B.10's
//!   code-epoch comparison belongs just before `Tx::commit`, in the same step (tm's contract:
//!   the caller's); WS-T1.3 adds it there (`Interpreter::commit_code_epoch`).
//! - **The retry** (B.6, B.9; §16.5, §17.1, §8.7; [`Interpreter::retry_attempt`]): a failed
//!   commit, a read whose extension failed (`ModeFault::Conflict`, which the shared primitives
//!   hand over directly and the barrier as `AccessFault::Conflict` through `raise_fault`) and an
//!   export whose read could not be made consistent (`Export::Retry`) drop every frame above the
//!   boundary without running an `ensure:` or `ifCurtailed:` block — only native frames' bounded
//!   `RuntimeCleanup` hooks run —, roll back (the undo log replayed, the read set and redo
//!   buffer dropped with the record, the entry checkpoint restored, quota credited, the chunks
//!   discarded) and turn the boundary into its `Retry` phase: outside any attempt it arrives at
//!   `#atomicRetrying` (a hold parks with nothing tentative), delivers a pending cancellation
//!   there — the frame pops and the cancellation goes on below it, no further attempt starting
//!   —, backs off (the k-th consecutive retry yields its worker min(2ᵏ, 64) times:
//!   [`backoff_yields`]), waits when its [`RetryWait`] asks ([`RetryWaitHook`]) and begins the
//!   next attempt — a fresh id, the transaction's age, one more retry, no new reservation —
//!   from the block's start. Nothing of it is visible to the application: no exception, no
//!   cancellation, no callback (§16.5; F-34.3-090).
//!
//! # What slice WS-T1.3 builds: the gate, the boundary's rule, deferred effects, code changes
//!
//! - **The effect gate** (H.1–H.3; §16.6, §4.11.5, §28.3): `Interpreter::send_in::<InAttempt>`
//!   refuses a primitive of class `Forbidden` or `Staged` (`PrimitiveEntry::tx`, M5.0's
//!   classification) with `TransactionEffectError` before its function runs, its receiver and
//!   arguments dropped untouched, whatever it would have done — an already-terminal producer
//!   included (F-34.3-111) —; a `Staged` one names the staging (closed child transactions,
//!   stage 6). `send_in::<Plain>` reads no class. The rows whose answer would be another
//!   execution's state for another receiver — `processName`, `processPriority`,
//!   `processIsTerminated` — refuse such a receiver in their `fun_in_attempt` arms.
//! - **The boundary's rule for exceptions** (L.1; §18.1 as revised, decision D33): the handler
//!   search ends at the boundary for a `Warning` or `Notification` that `signal` signals, for the
//!   first time or again (`Interpreter::stays_inside_attempt`) — its default action runs at the
//!   signal point inside the attempt —, and every other exception, a `Warning` or `Notification`
//!   that `pass` or `outer` forwards included, crosses, arriving at `#atomicAbortIntercepted`
//!   before the in-scope unwinding (`Interpreter::abort_intercepted`).
//! - **Deferred effects** (H.4; §30.3): `Transaction afterCommit:` registers a block in the
//!   attempt's record ([`prim_after_commit_in_attempt`]); the commit moves the registrations
//!   onto the boundary frame's operand stack, and after `#atomicCommitted` the frame's
//!   `Committed` phase runs them in registration order before the transfer completes; a retry or
//!   an abort drops them with the record; outside an attempt the method body evaluates the block
//!   at once. `TranscriptStream` defers through it. [`prim_transaction_is_active`] answers whether
//!   the process runs in an attempt.
//! - **Code changes doom attempts** (B.10; §28.3, §16.3): the attempt's code epoch is compared
//!   with the session's (`Interpreter::code_changed`) before every lookup of
//!   `send_in::<InAttempt>`, at `InAttempt`'s backward-jump safepoint and its reads of sealed
//!   bindings and class-side slots (`exec`), at the commit (`Interpreter::commit_code_epoch`)
//!   and at the export (`mt_tx::export::export`); a change retries the attempt at once
//!   (`RetryWait::None`).
//! - **Diagnostics** (N; §31): [`prim_attempts_snapshot`] answers `RuntimeDiagnostics attempts`
//!   from the records and retry points of the processes the scheduler holds ([`attempt_row`]),
//!   and `RuntimeDiagnostics processes` marks a process that runs a transaction
//!   ([`in_transaction`]). Since slice WS-E7.1 (ADR-020 N.1) each record also counts the
//!   transaction-local grants its process holds and its open layers, names a family member's
//!   parent, position, mode, state, candidate outcome and re-executions — a member that has
//!   handed its record in is listed from its family's slot —, and carries in a family's
//!   parent's record the family's entry, read under the family's slot lock or from its atomics.
//! - **The fatal end** (B.7): checked against the executors' path — a step answering
//!   `Step::Error` inside an attempt reaches `Executor::settle` through `end_run`, which rolls the
//!   attempt back before anything of the outcome is assembled; `settle_from` is entered without
//!   `settle` only to resume a settlement `settle` began. No gap was found; the executor tests
//!   cover the path under both executors.
//!
//! # What slice WS-T1.4 builds: the trusted accessors under C.11
//!
//! The runtime's trusted accessors bypass the mode (ADR-019 C.11; §16.7.2, §17.2): inside an
//! attempt they write only an object the attempt allocated, or runtime bookkeeping through
//! `rt_set_bookkeeping_slot` with its reason, and debug builds panic on any other trusted store
//! while an attempt is attached (`mt_authority::write_slot_trusted`). The stores the runtime makes
//! on the program's behalf go through this module's mode (`rt_set_owned_slot`,
//! `rt_set_owned_byte`: [`AttemptAccess::write_owned`] first) — an exception's `signalContext`
//! (`begin_signal`, so an abort restores it), older contexts, the string builder's buffer —, and
//! every read of a shared location does too (`rt_shared_slot`, `read_binding_trusted`, the
//! class-side path of `exec`): [`AttemptAccess::read_shared`] sends it to `Tx::read`, which
//! answers the attempt's own redo first (§16.3).
//!
//! # What slice WS-T2.2 builds: region 0 under its orecs
//!
//! Globals and class-side state are fully transactional (ADR-019 D.7; §3.4.1, §4.9.1): inside an
//! attempt a `var` class variable (`Location::Binding`, under the binding's own `OREC`), a
//! class-side `var` slot and a region-0 object's slot or 64-bit unit (under the session's stripe
//! of `(identity hash, unit)`) are read in the attempt's view with read-set entries and written
//! into its redo buffer, which the commit publishes under their orecs with the attempt's other
//! shared writes (D.3–D.5); outside one the same locations run the ordinary versioned protocol
//! (D.2). Round 1's refusal of region-0 writes inside an attempt is gone, and so is its count of
//! untracked reads; an object the attempt allocated itself stays owner-only wherever it lives,
//! region 0 included (J.7). Sealed bindings stay plain loads (C.9); class-side reads do not tell a
//! sealed slot from a `var` one (a metaclass walk), so a sealed class-side slot read inside an
//! attempt takes a stripe's read-set entry too — conservative: the stripe changes only through a
//! write of a location that shares it, a false conflict (§16.7.1).
//!
//! # What slice WS-A9.3 adds: the ends of an attempt return its transaction-local grants
//!
//! An attempt's transaction-local grants (ADR-019 F.3; `Attempt::local_grants`, which the grant
//! API of `crate::local_grants` fills) end at every end of the attempt, each waking the processes
//! that wait for it: the commit returns them in its step 1, before `#atomicBeforeCommit` and
//! before anything is locked (B.5; §4.11.6), and the rollback of a retry, an abort, a cancellation
//! and a fatal end returns them after the entry checkpoint is restored (B.6 step 2). The retry
//! point waits for what an attempt that met another attempt's transaction-local grant asks
//! (`RetryWait::Lease`, `RetryWait::Pending`; `Interpreter::retry_wait_local`).
//!
//! # What slice WS-T3.1 builds: `atomicNested:` layers (ADR-020 B.2, G, F.5; §20.14)
//!
//! - **The entry** ([`prim_atomic_nested_run`], G.2): outside a transaction `atomicRun`'s entry;
//!   inside one the layer's reservation (`TxHooks::reserve_failure` with
//!   [`ReservationSite::NestedEntry`], reusing the spare an enclosing layer or the attempt keeps,
//!   F.5), a fresh label, the layer's entry checkpoint and marks, a `NativeKind::NestedBoundary {
//!   Body }` frame marked `Marker::AbortBoundary`, `Process.epoch` the label, the layer pushed on
//!   the record (`Attempt::push_layer`: the quota's floor, the undo filter cleared) and its label
//!   opened above the enclosing one (`Heap::begin_nested_attempt`), `#nestedEntered`, the block in
//!   the attempt's mode. Writes inside the layer: owned ones logged unless the innermost label
//!   allocated the object (`Attempt::owns_innermost`), the attempt's and the enclosing layers'
//!   objects written in place but logged (`Attempt::owns`: they bypass the TM), shared ones
//!   shadowing the enclosing entry (`tx()` builds `Tx::in_layer`).
//! - **The boundary** (`Interpreter::step_nested_boundary`): the unwinder stops at it and handler
//!   search ends at it by L.1's rule, as at the attempt's. The block's value and a non-local
//!   return merge the layer (G.3: `Heap::commit_attempt(label, Some(enclosing))`,
//!   `RedoBuffer::fold_above(mark, enclosing mark)`, the layer popped with its checkpoint dropped,
//!   `#nestedMerged`); a crossing exception is exported, the layer discarded and the
//!   reconstruction signalled at the send in the enclosing attempt (G.4, `#nestedRolledBack`); a
//!   cancellation discards the layer and goes on outward (G.5). The discard replays and truncates
//!   the layer's segment of every log but the read set, credits its quota charges back, restores
//!   its checkpoint and discards its label, allocation-free inside a `NoAllocZone`.
//! - **What drops open layers** (B.6's retry, B.7's fatal end): `Interpreter::rollback_attempt`
//!   detaches and discards their labels with the attempt's, their reservations going with the
//!   record (and, since WS-X2.1, with the chunks that hold them); `Process.reserved_failure` stays
//!   the outer boundary's. The executor attaches the
//!   attempt's label and every open layer's in order, and detaches them in reverse (B.8 as
//!   amended). A frame of an enclosing label reified inside a layer keeps its context in that
//!   label's chunks (`Interpreter::alloc_in_enclosing_label`).
//!
//! # What slice WS-X2.1 builds: failure across child boundaries (ADR-020 F.2, F.5, F.6, G.4)
//!
//! - **The layer's failure in the enclosing layer's chunks** (F.5, G.4; §19.9: "after a child
//!   abort, they belong to the parent transaction"). A layer's reservation is allocated at its
//!   entry in the worker's current allocation frame — the enclosing label's chunks, before the
//!   layer's own label opens — and kept in its `Layer`; an unspent one becomes the spare of the
//!   label enclosing it, which keeps it in its own chunks. At the layer's boundary the layer's
//!   label is detached first, so the export's allocations — the description, copies, projections
//!   — go to the enclosing label too, with the layer's label as the recipient (F.5's first
//!   correction, made by the integrator after WS-T3.1); after the discard the reconstruction is
//!   built in the enclosing label, which is the worker's current frame again. A layer dropped
//!   without its exit — a retry, a fatal end, a member's discard, re-execution or doom — takes
//!   its reservation and its spare with the chunks that hold them. WS-T3.1's interim workarounds
//!   are gone: no reservation is lent to `Process.reserved_failure`, and no label is detached
//!   around the reconstruction.
//! - **Arming at delivery** (F.5; [`Arming`]): the export answers the tag and the origin in its
//!   [`Export`]; the boundary keeps them on its frame's operand stack across a hold at
//!   `#atomicRolledBack` or `#nestedRolledBack`, and the reconstruction writes them into the
//!   reservation only when it delivers it — at the outer boundary as at the nested ones, and for
//!   F.6's outer exhaustion ([`Interpreter::retry_attempt_for`]), whose minimal failure is a
//!   `ResourceExhausted`'s. An export that retries leaves the reservation unarmed.
//! - **The witness exhaustion of an export** (F.6): a read of the export past the read set's bound
//!   answers [`Export::Exhausted`], which takes F.6's path at every boundary.
//!
//! # What slice NF1 builds: a handler that leaves a transaction (§18.5; ADR-040 F)
//!
//! `return:`, `retry`, `retryUsing:`, `resume:` and `resignalAs:` of an exception whose handler lies
//! below a transaction's or a layer's boundary, and the choice of a restart established there,
//! abandon every scope they leave, innermost first; none commits.
//!
//! - **Extraction** (`Interpreter::extract_operand`, `Interpreter::extract_arguments`,
//!   [`TxHooks::extract`]): before anything unwinds, what the transfer carries is made fit for the
//!   scope that goes on, once for all the scopes it leaves; what cannot leave them is refused at the
//!   send.
//! - **At each boundary**, once the scope's cleanups have run: a layer is discarded
//!   (`#nestedRolledBack`), its reads kept as the enclosing attempt's evidence; an attempt whose
//!   reads or code no longer hold is retried, the transfer going with it, and a valid one is rolled
//!   back (`#atomicRolledBack`). Then the unwind goes on
//!   (`Interpreter::abort_transfer`, `Interpreter::nested_transferred`).
//! - **`pass` and `outer`** cross the boundary as a failure, which carries the position of the
//!   handler that forwards (`Pending::Forward`): the reconstruction's search goes on below it
//!   (`Interpreter::signal_crossed`).
//!
//! # What slice WS-E11 adds: the session's totals (ADR-019 N as amended; §31)
//!
//! [`TxCounters`], one record per worker in the world ([`TxSessionCounters`]), counts the outer
//! transactions' ends where the boundary frame decides them — never per read, store or send: a
//! commit (`Interpreter::commit_exit`'s success), a retry at the retry point
//! ([`Interpreter::retry_attempt_for`]'s step 3, a conflict's or a wait's), an abort by a crossing
//! exception or by the completion of a handler outside, a cancellation — inside the attempt, or
//! delivered at the retry point — or a witness exhaustion. `RuntimeDiagnostics transactions` answers
//! them summed (primitive `transactionStats`), the web tools' System view shows them beside
//! `diag.attempts`' live ones.
//!
//! # Staged limitations (refusals before effect)
//!
//! - **Runtime stores into shared storage on the program's behalf** ([`REGION_ZERO_OWNED_STORE`]):
//!   a store the runtime makes in place for the program — into a `Context`, an exception's field,
//!   a buffer — cannot be buffered, so inside an attempt one that meets an object of region 0 or of
//!   a shared region of ordinary objects (WS-A9.4) is refused, but where the attempt allocated the
//!   object; the kernel image keeps no region-0 `Context` or buffer after the boot phase, the
//!   runtime allocates its `Context`s in the home region, and the string builder writes a shared
//!   buffer's units through the mode (ADR-019 J.3).
//! - **The hooks** ([`TxHooks`]) are set by `mt_tx::install`; their bodies, `mt_tx::export`, are
//!   WS-X1.1's export, reconstruction and reservation of L.3–L.7. Without hooks — an interpreter
//!   `mt_tx::install` never saw — `atomicRun` fails into its method body. The wait of a retry
//!   over grants ([`RetryWaitHook`]) is WS-A9's in-attempt form's (I.3), which
//!   `mt_facilities::install` installs since slice WS-A9.2b.
//!
//! # TESSERA's slice tessera-hood-tx-float: the write set (ADR-T01 F row H2, decision T11)
//!
//! [`prim_transaction_written_objects`] answers `Transaction writtenObjects`: the distinct objects
//! the running attempt has written, from its undo log and redo buffer as the rollback keeps them
//! (`mt_process::Attempt::written_objects`), read only while `Process.txn` is set and the record
//! is a transaction's — never broader Level 0's chain —, an empty Array otherwise. Nothing of the
//! modes, the barrier or the logs changes.
//!
//! # TESSERA's slice tessera-hood-steplimit: a step limit inside an attempt (ADR-T01 F row H3)
//!
//! [`prim_transaction_step_limit`] answers `Transaction stepLimit: aCount during: aBlock`
//! (ADR-019 B.12 as amended): it records a `mt_process::StepMeter` — the block's activation and
//! the absolute `Process.steps` value at which the attempt ends, never above the innermost live
//! limit — in the record's `meters` (B.3 as amended) and activates the block. While `Process.txn`
//! is set `Interpreter::run_for` reads the innermost live limit before each mode dispatch
//! (`Process::step_limit`, which drops the meters whose frames are gone: one load and one compare
//! without a meter), clamps the steps it gives [`InAttempt`] to the steps left under it and keeps
//! the rest of the quantum (`Interpreter::run_metered`); at the limit
//! `Interpreter::abort_step_limit` ends the attempt on F.6's path — its frames dropped without
//! their cleanups, rolled back with its open layers, no retry — and delivers the reservation as
//! `mt_ledger::Reason::StepLimit`'s minimal failure, the tag `#StepLimitExceeded`, the origin
//! `#error` (`Interpreter::abort_exhausted`'s delivery, shared); a cancellation already
//! unwinding inside the attempt wins. `Interpreter::step` makes the same test per call. While a
//! limit is live the family-starting rows' attempt functions (`crate::families`) refuse with
//! `TransactionEffectError` before effect. The interpreter's hot path inside an attempt is
//! otherwise unchanged; ordinary execution reads nothing new.
//!
//! # TESSERA's slice tessera-hood-stepcharge: a key, a pause and a charge (ADR-T01 H3; T47)
//!
//! `transactionStepLimit` also answers `Transaction stepLimit: aCount key: aKey during: aBlock`
//! (ADR-019 B.12 as amended again): the meter carries `aKey`, compared by identity, so that only
//! the key's holder reaches it; [`step_key_refused`] refuses a key anyone can name, before effect.
//! [`prim_transaction_step_pause`] and [`prim_transaction_step_resume`] bracket the block of
//! `uncounted: aBlock key: aKey` (its method body runs the end in an `ensure:` block): the live
//! meters carrying the key count none of its steps and end no attempt, and at its end they count
//! again, their limits moved by the steps it took (`mt_process::Attempt::pause_meters`,
//! `resume_pauses`). A handler search that moves below a pause's activation ends it there, that of
//! `isNested` too (`Process::end_pauses_above`, from `crate::unwind`'s search steps), so that nothing
//! outside the pause runs uncounted. [`prim_transaction_step_charge`] lowers the limits of the meters carrying
//! its key and, when one is reached, ends the attempt at the charge by
//! `Interpreter::abort_step_limit`. Each meter keeps the least limit of the counting meters at or
//! below it (`mt_process::StepMeter::floor`), so `Process::step_limit` is still one load and one
//! compare; every change that can lower it answers `Step::ModeSwitch`, so that `run_for` reads it
//! again before the next step. The family refusal asks `Process::has_live_meter`, paused or not.
//!
//! # TESSERA's slice tessera-hood-readset: the owned reads (ADR-T01 F row H14)
//!
//! [`prim_transaction_record_reads`] answers `Transaction recordReads` (ADR-019 C.12 as amended):
//! it sets the record's `owned_reads` recording (`mt_process::OwnedReads`, B.3 as amended), and
//! from then on [`AttemptAccess`]'s `read_owned` — the hook the barrier calls on every read it
//! admits as owned, and that `Plain` and [`SpeculativeAccess`] leave empty — records each object
//! out of line (`record_owned_read`), leaving out tag 1, tag 0 and the attempt's own
//! allocations; broader Level 0's chain mode never records. [`prim_transaction_read_objects`]
//! answers `Transaction readObjects`, the recorded objects in the order of their first read. A
//! recording attempt runs interpreted (`Interpreter::run_in_attempt`), since compiled `InAttempt`
//! code loads owned slots inline, and the family-starting rows refuse while it records
//! (`crate::families`). Inside an attempt that does not record, an owned read pays the record's
//! presence and one load of its flag.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use mt_authority::precedence::HOLD_AFTER;
use mt_authority::tm::{self, Conflict, Location, Tx};
use mt_authority::{Access, AccessFault, AccessMode, GrantSubject, ModeFault, Plain, SharedTables};
use mt_core::layout::{
    IMAGE_SHARED_TAG, global_binding, process_object, shared_storage_object, well_known_classes,
};
use mt_core::no_alloc::NoAllocZone;
use mt_core::{AllocationClass, AttemptId, FaultOperation, Format, InjectionPoint, Oop, Tag};
use mt_heap::Heap;
use mt_ledger::MinimalFailure;
use mt_process::attempt::{ChunkRanges, EntryCheckpoint, Labels, UndoEntry, Undone};
use mt_process::family::{MemberOutcome, SlotView, TxFamily};
use mt_process::{
    AtomicPhase, Attempt, ChildPhase, ExitTransfer, Failed, FaultCompletion, FrameKind, FrameRef,
    Layer, Marker, MemberMode, NativeKind, NestedPhase, Pending, Process, RetryWait, SearchBy,
    Termination, WaitReason,
};

use crate::placeholders::global_names;
use crate::primitives::{PrimCall, PrimResult};
use crate::runtime::{rt_set_bookkeeping_slot, rt_slot, small};
use crate::unwind::Forwarder;
use crate::{Interpreter, Step, VmError};

/// The session's transaction totals as one worker counts them (slice WS-E11; ADR-019 N as
/// amended; §31: "attempts and retries; conflict metadata"): relaxed, an implementation
/// observation, counted only where an outer transaction's attempt ends — never per read, store or
/// send. A family member's re-execution or abandonment and a speculative attempt's drop are not
/// transactions' ends and are counted elsewhere (`diag.attempts`' records, Level 0's counters).
#[derive(Debug, Default)]
pub struct TxCounters {
    /// Outer attempts committed (B.5 step 3), read-only ones included.
    pub commits: AtomicU64,
    /// The outer attempts rolled back to their retry point (B.6) that wait for nothing beyond the
    /// backoff (`RetryWait::None`): a read that could not be made consistent, a failed commit — its
    /// validation, an older holder, authority or code changed —, a doomed transaction. The record's
    /// `retries` is this and [`waits`](Self::waits) summed at the read, never a count of its own,
    /// so that a reading meets no retry counted in one and not yet in the other (RV-E11's finding).
    pub conflicts: AtomicU64,
    /// The outer attempts rolled back to their retry point that wait there: for an ordinary grant
    /// that suspends a waiting access (I.3), another attempt's transaction-local grant (F.3) or a
    /// pending state to clear.
    pub waits: AtomicU64,
    /// Outer attempts an exception ended: one that crossed (L.2–L.4), rolled back, its failure
    /// exported, or one whose handler outside was completed inside (§18.5).
    pub aborts_by_exception: AtomicU64,
    /// Outer transactions a cancellation ended: inside an attempt (B.7: rolled back, the
    /// cancellation going on below) or at the retry point (B.6 step 3's delivery, the attempt
    /// rolled back already; RV-E11's finding).
    pub aborts_by_cancellation: AtomicU64,
    /// Outer attempts a witness exhaustion ended without a retry (ADR-020 F.6).
    pub aborts_by_exhaustion: AtomicU64,
}

impl TxCounters {
    /// How many counts `RuntimeDiagnostics transactions` answers.
    pub const COUNTS: usize = 8;

    /// The fields of `RuntimeDiagnostics transactions`' record, in order (corpus names): the
    /// aborts' total, the sum of the three causes, after the waits.
    pub const FIELDS: [&'static str; Self::COUNTS] = [
        "commits",
        "retries",
        "conflicts",
        "waits",
        "aborts",
        "abortsByException",
        "abortsByCancellation",
        "abortsByExhaustion",
    ];

    /// The counts in the record's order: the retries and the aborts summed from their parts, each
    /// part loaded once, so that every reading's sums hold.
    pub fn snapshot(&self) -> [u64; Self::COUNTS] {
        let load = |c: &AtomicU64| c.load(Ordering::Relaxed);
        let (conflicts, waits) = (load(&self.conflicts), load(&self.waits));
        let (exception, cancellation, exhaustion) = (
            load(&self.aborts_by_exception),
            load(&self.aborts_by_cancellation),
            load(&self.aborts_by_exhaustion),
        );
        [
            load(&self.commits),
            conflicts.wrapping_add(waits),
            conflicts,
            waits,
            exception + cancellation + exhaustion,
            exception,
            cancellation,
            exhaustion,
        ]
    }
}

/// How many workers count apart (64; a worker beyond shares a record by its number's remainder).
const TX_COUNTER_WORKERS: usize = 64;

/// A worker's [`TxCounters`] alone on a cache line of its own (128 bytes, Apple silicon's line).
#[derive(Debug, Default)]
#[repr(align(128))]
struct PaddedTxCounters(TxCounters);

/// The session's transaction totals (slice WS-E11): one [`TxCounters`] per worker on its own cache
/// line, as Level 0's counters are kept, so that no two workers' ends contend on one line; summed
/// when `RuntimeDiagnostics transactions` reads them. The records are one allocation behind a thin
/// pointer held as an `Option`, always `Some`: a field without a niche, which the `World`'s layout
/// places after its word-aligned fields instead of before them (see `World`'s `tx_counters`).
#[derive(Debug)]
pub struct TxSessionCounters {
    workers: Option<Box<[PaddedTxCounters; TX_COUNTER_WORKERS]>>,
}

impl Default for TxSessionCounters {
    fn default() -> TxSessionCounters {
        TxSessionCounters {
            workers: Some(Box::new(std::array::from_fn(|_| {
                PaddedTxCounters::default()
            }))),
        }
    }
}

impl TxSessionCounters {
    /// The workers' records.
    #[inline]
    fn records(&self) -> &[PaddedTxCounters; TX_COUNTER_WORKERS] {
        self.workers
            .as_deref()
            .expect("the records are made with the counters")
    }

    /// The record worker `worker` counts in.
    #[inline]
    pub fn worker(&self, worker: mt_core::WorkerId) -> &TxCounters {
        &self.records()[worker.0 as usize % TX_COUNTER_WORKERS].0
    }

    /// The session's counts in the record's order ([`TxCounters::FIELDS`]): every worker's summed.
    pub fn snapshot(&self) -> [u64; TxCounters::COUNTS] {
        let mut sum = [0u64; TxCounters::COUNTS];
        for record in self.records().iter() {
            for (total, count) in sum.iter_mut().zip(record.0.snapshot()) {
                *total = total.wrapping_add(count);
            }
        }
        sum
    }
}

/// One relaxed increment of a transaction total.
#[inline]
fn bump(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

/// What the export at an abort boundary produced (ADR-019 L.3, L.7; ADR-020 F.2, F.5): the
/// `TxHooks::export` result the boundary hands to `TxHooks::reconstruct` after the rollback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Export {
    /// A `FailureDescription` for the receiving domain (`AllocationClass::Reporting`; L.3),
    /// allocated where the boundary's reconstruction lands (ADR-020 F.2, F.5): outside the
    /// attempt's chunks at the outer boundary (`AllocRequest::outside_attempt`), in the enclosing
    /// label's chunks at a layer's, under the member's report label at a member's.
    Description {
        /// The description.
        description: Oop,
        /// What the reservation is armed with should the reconstruction exhaust (F.5).
        arming: Arming,
    },
    /// The encoding could not allocate, or a fault hook fired (§27.6.10 row 3): the receiving
    /// domain gets the reserved `TransactionFailure` filled with this record and `arming`, without
    /// allocating (L.7; §27.6.4; ADR-020 F.5) — at a member's boundary its aggregate entry gets the
    /// record (F.6).
    Minimal {
        /// The packed record (§27.6.4).
        minimal: MinimalFailure,
        /// The tag and the origin the reservation is armed with at its delivery (F.5).
        arming: Arming,
    },
    /// A read of the export could not be made consistent: the attempt retries instead of
    /// exporting (L.3; §19.2: "internal conflict retries do not export application failure
    /// descriptions"), for the conflict the read met. The conflict decides a family member's
    /// recovery (ADR-020 E.1–E.3): `Conflict::Doomed`, a stale read its parent's view holds,
    /// retries the whole transaction, and the member alone would meet it again for ever.
    Retry(tm::Conflict),
    /// A read of the export could not join the read set — past its bound or a failed growth, a
    /// witness exhaustion (ADR-020 F.6; slice WS-X2.1) —: nothing is exported, and the boundary
    /// takes F.6's path, an outer attempt aborting without a retry, a member handing in an
    /// exhaustion, as for any read of their own that meets the bound (`Conflict::Exhausted`).
    Exhausted,
}

/// What a delivery of the reserved `TransactionFailure` writes besides its reason and its minimal
/// record (ADR-020 F.5; ADR-019 L.6–L.7; slice WS-X2.1): the tag Symbol — the schema's tag name,
/// else the class name; also the `messageText` — and the origin Symbol, `#error` or `#nonError`
/// by `Interpreter::is_error`'s class test. The export computes them while the crossing exception
/// still exists and answers them in its [`Export`]; the boundary keeps them on its frame's operand
/// stack across a hold, and `TxHooks::reconstruct` writes them into the reservation only when it
/// delivers it. **A reservation is armed only when it is delivered**, so an export that retries
/// leaves nothing behind in it — the fix of WS-X1.2's armed reservation, at the outer boundary as
/// at the nested ones. Either Symbol may be `nil` (an image without it, interned on the fly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arming {
    /// The tag Symbol, which is also the delivered failure's `messageText`.
    pub tag: Oop,
    /// The origin Symbol (ADR-019 L.6).
    pub origin: Oop,
}

/// Which abort boundary's reporting reservation `TxHooks::reserve_failure` secures (ADR-020 F.5,
/// A.6; ADR-019 L.7): the fault operation its hook passes, `(BeforeCompoundAcceptance, Reporting,
/// AttemptEntry)` or `(…, NestedEntry)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReservationSite {
    /// An outer attempt's entry (`atomicRun`, ADR-019 B.4 step 1): the reservation it secures is
    /// kept in `Process.reserved_failure`, the outer boundary's.
    Entry,
    /// An `atomicNested:` layer's entry (ADR-020 F.5, G.2): the reservation it secures is kept in
    /// the layer (`mt_process::attempt::Layer.reserved`). Declared by slice M6.0; WS-T3.1's
    /// entry passes it ([`prim_atomic_nested_run`]).
    NestedEntry,
}

/// `TxHooks::reserve_failure` (ADR-019 B.4 step 1, L.7; ADR-020 F.5, A.6): secures the reporting
/// reservation of the boundary `site` names and **answers it** — `held` itself when it is a
/// reservation allocated with the tag `Interpreter::runtime_tag` answers now (the steady state
/// allocates nothing), else a `TransactionFailure` allocated with that tag
/// (`AllocationClass::Reporting`, after the fault hook `(BeforeCompoundAcceptance, Reporting,
/// AttemptEntry)` for an outer entry, `NestedEntry` for a layer's): outside any attempt for an
/// outer entry, and for a layer's in the worker's current allocation frame — the chunks of the
/// enclosing label, the domain the layer's reconstruction lands in (§19.9; slice WS-X2.1) — or
/// `None` when it cannot: the entry then signals `ResourceExhausted` before any effect. The hook
/// writes no slot of the process and arms nothing: the caller keeps what it answers where its
/// boundary keeps it — `atomicRun`'s entry in `Process.reserved_failure`, as before, a layer's
/// entry in its `Layer` (WS-T3.1). `held` is `Oop::NULL` when nothing is held, and is read before
/// any allocation.
pub type ReserveFailure = fn(
    &mut Interpreter,
    &mut Heap,
    &mut Process,
    ReservationSite,
    Oop,
) -> Result<Option<Oop>, VmError>;

/// `TxHooks::export` (ADR-019 L.3; §18.2 step 4, §19.3–19.6, §19.11.5; ADR-020 F.2, F.5):
/// encodes the exception crossing the boundary for the receiving domain before the rollback,
/// through the trusted encoder with `Recipient::AbortBoundary` for the innermost open label,
/// reading the attempt's view, and answers the tag and the origin in its [`Export`] instead of
/// arming any reservation. Its allocations go outside the attempt at the outer boundary and to the
/// worker's current allocation frame at a closed child's — the enclosing label once a layer's
/// boundary has detached the layer's own, the report label a member's boundary opened. The
/// exception is the argument, with what the scope offered at its signal, whose description becomes
/// the lapsed offer of the failure's (§19.12.11); the implementation roots both across its
/// allocations. The boundary frame on top of the stack holds them meanwhile.
pub type ExportFailure =
    fn(&mut Interpreter, &mut Heap, &mut Process, Failed) -> Result<Export, VmError>;

/// `TxHooks::reconstruct` (ADR-019 L.4; §18.2 steps 5–8, §19.9; ADR-020 F.5, A.6, G.4): after the
/// rollback, the fresh exception the `atomic:` send signals — a typed reconstruction, or a
/// `TransactionFailure` (descriptive delivery, or the reserved one under exhaustion, L.6–L.7) —
/// built with the tag `Interpreter::runtime_tag` answers, after the fault hook
/// `(DuringFailureEncoding, Reporting, FailureReconstruct)`, in the worker's current allocation
/// frame: outside any attempt after the outer rollback, the enclosing label's chunks after a
/// layer's discard (G.4). **It takes the reservation it spends** (the last argument, `Oop::NULL`
/// for none): the boundary passes its own — the outer boundary `Process.reserved_failure`, a
/// layer's boundary the reservation its discard left as the spare of the label enclosing it — and
/// the hook roots it across its allocations; when the hook delivers it (exhaustion) it arms it
/// then, with the [`Arming`] the export answered, and the answer is that very object, and the
/// boundary forgets its slot: the reservation is spent. The boundary frame has popped: an oop the
/// export holds is rooted by the implementation across its allocations.
pub type Reconstruct =
    fn(&mut Interpreter, &mut Heap, &mut Process, Export, Oop) -> Result<Oop, VmError>;

/// The scopes that the completion of a handler or the choice of a restart leaves, one or more, as
/// its operands' extraction needs them (§18.5; ADR-040 F.1). Attempts and layers draw their labels from one counter, so in
/// one process an inner scope's is larger than that of every scope around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abandoned {
    /// The label of the outermost of them: the transfer discards an object exactly when
    /// `Heap::attempt_of` answers a label not below it.
    pub outermost: AttemptId,
    /// The label of the scope that goes on, whose chunks take the copies; `None` when the
    /// transaction itself is left, and they go outside any attempt.
    pub receiving: Option<AttemptId>,
}

impl Abandoned {
    /// Whether `oop` is discarded with the scopes.
    pub fn discards(self, heap: &Heap, oop: Oop) -> bool {
        oop.is_reference()
            && heap
                .attempt_of(oop)
                .is_some_and(|label| label >= self.outermost)
    }
}

/// `TxHooks::value_lost` (§18.2, §19.8): the `TransactionFailure` that the expression of a transaction
/// signals when the default action of the exception that crossed its boundary has returned, with that
/// exception, the first argument, as its cause. The second is the reservation that the frame of the
/// delivery held, which it takes under a shortage (§27.6.4), as [`Reconstruct`] does. The implementation
/// roots both across its allocations.
pub type ValueLost =
    fn(&mut Interpreter, &mut Heap, &mut Process, Oop, Oop) -> Result<Oop, VmError>;

/// `TxHooks::extract` (§18.5, §§19.3–19.5; ADR-040 F.1, F.2, F.7): before anything unwinds, replaces
/// the operands of a transfer that abandons the scopes given by what may leave them — an operand that
/// is not discarded by itself, a discarded completed value by a copy, a discarded block by a new one
/// over what may leave of what it uses. `false` when one of them cannot leave:
/// the send refuses the transfer, and nothing has happened. The operands are the argument, which the
/// implementation roots across its allocations; a shortage is an ordinary allocation failure.
pub type Extract =
    fn(&mut Interpreter, &mut Heap, &mut Process, &mut [Oop], Abandoned) -> Result<bool, VmError>;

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
    /// The failure where the default action of what has crossed returns ([`ValueLost`]).
    pub value_lost: ValueLost,
    /// The extraction before a handler completion leaves a transaction ([`Extract`]).
    pub extract: Extract,
}

/// `RetryWait::Grants`'s wait at the retry point (ADR-019 I.3, B.6 step 3; §4.14.2: "Inside a
/// transaction, a waiting access follows the transaction's coordination and recovery rules"):
/// the hook of WS-A9's in-attempt form of `awaitAt:` and `awaitAt:put:`, installed with
/// `Interpreter::set_retry_wait` (as `mt_facilities::install` sets the failure encoder).
///
/// **How it is used.** The in-attempt form decides first, as I.3 says: `AccessSuspended` at
/// once when the waiter or a structured ancestor holds a suspending grant, otherwise
/// `Interpreter::retry_attempt(heap, process, RetryWait::Grants { storage, slot, op })`, whose
/// `Step` its primitive answers as `PrimResult::Control`. The attempt is rolled back there, the
/// boundary frame enters its `Retry` phase, and once the frame has arrived at `#atomicRetrying` and
/// backed off it calls this hook with the storage and what the access is to it, its slot and its
/// operation (a read-only grant suspends a write and no read) — outside any attempt, in the
/// boundary's step, every time the frame is stepped in that phase until the hook answers `None`.
/// The hook checks the live grants over the storage under the lock a grant's return takes to wake
/// its waiters and, while one still suspends the access, registers the process among the storage's
/// retry waiters (`mt_authority::RetryWaiters`, with no ticket; WS-A9.2b) and answers
/// `Some(reason)`: the process parks on it, a managed wait, and the next wake — a return, or a
/// cancellation request, which the retry point delivers before it asks again, the frame's drop hook
/// leaving the registration — steps the frame on. `None` — nothing suspends the access any more, or
/// the at-once rule now holds — leaves any registration and begins the next attempt, which
/// re-executes the block from its start and so its waiting access too, if it repeats it. The
/// attempt holds no place in the order of the slot meanwhile (I.3). Without a hook installed,
/// `Grants` waits for nothing beyond the backoff, like `RetryWait::None`.
pub type RetryWaitHook = fn(
    &mut Interpreter,
    &mut Heap,
    &mut Process,
    Oop,
    u32,
    mt_authority::Access,
) -> Result<Option<WaitReason>, VmError>;

/// The text of the refusal of a runtime store on the program's behalf into a shared location —
/// an object of region 0 or of a shared region of ordinary objects — the attempt did not allocate
/// (ADR-019 D.4, D.7, J.3): `TransactionEffectError` before effect. Shared storage is written
/// through an attempt's redo buffer (since WS-T2.2 for region 0, WS-A9.4 for shared regions;
/// round 1 refused every region-0 write inside an attempt, R); a store the runtime makes for the
/// program in place cannot be buffered. The kernel image keeps no region-0 object of either kind
/// after the boot phase, and the string builder writes a shared buffer's units through the mode,
/// so the refusal guards paths that should never meet a shared location.
pub const REGION_ZERO_OWNED_STORE: &str = "a runtime store on the program's behalf into shared storage (region 0, or a shared region's object) inside a transaction: shared storage is written through the transaction's redo buffer, which such a store cannot use";

/// The yields of the k-th consecutive retry's backoff (ADR-019 B.9): min(2ᵏ, 64), each a yield of
/// the worker — a seeded scheduling decision under the reference executor, a requeue under the
/// parallel one when other work waits for the worker —, with no timer and no sleep. `retries` is
/// the next attempt's count of the attempts before it, 1 for the first retry.
pub const fn backoff_yields(retries: u32) -> u8 {
    if retries >= 6 { 64 } else { 1 << retries }
}

/// The TM state of `attempt` for one access or one commit (ADR-019 D.3–D.5; `mt_authority::tm`'s
/// contract): the record's age, read version, read set and redo buffer, disjoint borrows — in the
/// innermost open `atomicNested:` layer (`Tx::in_layer` at the record's `marks.redo`, ADR-020
/// B.2; WS-T3.1), so a layer's shared write shadows the enclosing layers' entry for its location
/// instead of overwriting it; outside layers the mark is 0 and a write replaces in place, as
/// before layers existed.
///
/// A family member's record reads through its family's view (ADR-020 C.3; slice WS-F4.1, through
/// WS-T3's file): `Tx::with_view` over the link's family and mode — the head's reads consult the
/// established predecessors' delta, a candidate's (M6b) do not and record their datums in the
/// record's witness log (D.3; slice WS-T4.2) —, so its own redo answers first, then the family's
/// parts, then the base, and its extensions revalidate the retained reads. The mode is read at
/// every access, so a candidate promoted at its turn (J.3) reads D from its next access on.
pub(crate) fn tx(attempt: &mut Attempt) -> Tx<'_> {
    let Attempt {
        age,
        rv,
        reads,
        redo,
        marks,
        member,
        witness,
        ..
    } = attempt;
    let tx = Tx::new(*age, rv, reads, redo).in_layer(marks.redo);
    match member {
        None => tx,
        Some(link) => tx.with_view(
            mt_authority::tm::ViewRef {
                family: &*link.family,
                head: link.mode == mt_process::MemberMode::Head,
            },
            witness,
        ),
    }
}

// ---------------------------------------------------------------------------------------------
// The modes (C.1)
// ---------------------------------------------------------------------------------------------

/// The access mode a step runs in (ADR-019 C.1; ADR-015 §4): what `exec::step::<M>`,
/// `Interpreter::send_in::<M>` and `Interpreter::step_native::<M>` are generic over. Two
/// instances: `mt_authority::Plain`, ordinary execution, whose access is the barrier's `Plain`
/// itself — a unit struct, so passing it costs nothing — and [`InAttempt`], whose access
/// [`AttemptAccess`] wraps the attempt's record. The mode is chosen per dispatch
/// (`Interpreter::run_for`), never tested per access. Since slice M8.0 (ADR-022 C.4) two more,
/// restricted Level 0's, as skeletons whose access is `Plain`'s: [`Level0`], a continuation's
/// under `--level0`, and [`Speculative`], a speculative attempt's shell's. Slice M9.0 (ADR-028
/// B.5) declared the constant [`Mode::CHAIN`] of a fifth, broader Level 0's [`Level0Chain`] mode,
/// which slice WS-L2.1 instantiates, the one mode that answers `true`. Since slice WS-Y2 (ADR-037
/// F.3; the administrator's decision D195 (3)) a sixth, [`PlainLowLatency`], `Plain`'s twin with
/// `--low-latency` on, the one mode whose [`Mode::LOW_LATENCY`] answers `true`.
pub trait Mode: Copy + 'static {
    /// Whether this is an attempt's mode: a constant, so the arms that only an attempt needs
    /// (the logging of older contexts' stores, the staged refusals, `fun_in_attempt`) compile
    /// away in `Plain`.
    const IN_ATTEMPT: bool;
    /// Whether this is restricted Level 0's continuation mode (ADR-022 C.1, D.3, E; slice
    /// WS-L1.1): the candidacy of a `Send` or `SuperSend`, the deferred references' resolution
    /// points and the barriers of E.1 run in it alone — constants, so that `Plain`, `InAttempt`
    /// and `Speculative` carry none of it. `false` by default.
    const LEVEL0: bool = false;
    /// Whether this is a speculative attempt's mode (ADR-022 B.2, C.4; slice WS-L1.1): the effect
    /// gate runs a primitive only through its `fun_speculative`, every signal, guard, moved
    /// epoch and drop request ends the attempt as dropped (`Interpreter::level0_drop`) instead of
    /// signalling or retrying, and the safepoints poll the owner's drop request. `false` by
    /// default.
    const SPECULATIVE: bool = false;
    /// Whether this is broader Level 0's chain mode (ADR-028 B.5, C, I.1; declared by slice
    /// M9.0): the arms that log a segment's owned stores, record its shared reads and buffer its
    /// shared writes run in it alone — a constant, so that the four modes carry none of it.
    /// `false` by default and on all four (`Plain`, [`InAttempt`], [`Level0`], [`Speculative`]);
    /// [`Level0Chain`], slice WS-L2.1's, sets it.
    const CHAIN: bool = false;
    /// Whether this is the mode of a write-once rule outside a transaction (§4.9.5;
    /// [`crate::rules::InRule`]): its send refuses what an attempt's gate refuses — a constant, so
    /// that ordinary execution carries nothing of it. `false` by default.
    const IN_RULE: bool = false;
    /// The mode compiled code runs in for it (ADR-036 D.1, D.3; slice WS-J3b1): `Plain`'s and
    /// [`InAttempt`]'s are compiled, `run_jit::<M>` running each in its own code; Level 0's
    /// modes run interpreted (D.4 (b)). `None` by default.
    const JIT: Option<mt_jit::CodeMode> = None;
    /// The form of the store site's post-write half in this mode's own stores (ADR-037 C.3, F.3;
    /// the administrator's decision D195 (3); slice WS-Y2) — the bytecodes' stores into heap
    /// slots and the interpreter's own on their behalf (a materialised frame's temporaries, a new
    /// closure's slots, a `Context` materialised): `mt_heap::Unengaged` in every mode but
    /// [`PlainLowLatency`], whose `mt_heap::Engaged` tests C.3's predicate at each. A primitive's
    /// stores and the runtime's are `mt_heap::ByFlag`'s, whatever the mode.
    ///
    /// Which modes have an on twin (F.3, as built): `Plain`'s alone. With the switch on an
    /// attempt's entry freezes its domain and an attempt allocates in its labelled chunks of the
    /// global heap (ADR-037 H, D.3, B.1), so no plain local object exists while [`InAttempt`]
    /// runs — a family's members are attempts too —, and `--low-latency` is refused with either
    /// Level 0 form (J.6: Level 0 with the local space is the build's later amendment), so
    /// [`Level0`], [`Speculative`] and [`Level0Chain`] never run with it.
    type Store: mt_heap::StoreForm;
    /// Whether this is a twin of `--low-latency` (ADR-037 F.3; D195 (3)): the constant on `Mode`
    /// that the switch's twins differ by, derived from [`Mode::Store`] — `true` for
    /// [`PlainLowLatency`] alone.
    const LOW_LATENCY: bool = matches!(
        <Self::Store as mt_heap::StoreForm>::LOCAL,
        mt_heap::LocalForm::On
    );
    /// The barrier's mode for one access.
    type Access<'a>: AccessMode;
    /// The access over the process's record (`Process.attempt`), borrowed for one access.
    fn access(attempt: &mut Option<Box<Attempt>>) -> Self::Access<'_>;
}

impl Mode for Plain {
    const IN_ATTEMPT: bool = false;
    const JIT: Option<mt_jit::CodeMode> = Some(mt_jit::CodeMode::Plain);
    type Store = mt_heap::Unengaged;
    type Access<'a> = Plain;

    #[inline(always)]
    fn access(_: &mut Option<Box<Attempt>>) -> Plain {
        Plain
    }
}

/// `Plain`'s twin with `--low-latency` on (ADR-037 F.3; the administrator's decision D195 (3);
/// slice WS-Y2): ordinary execution, its access the barrier's `Plain`, every constant `Plain`'s
/// but [`Mode::Store`], `mt_heap::Engaged` — its own stores test C.3's predicate, with no test of
/// the switch. `Interpreter::run_for` chooses it once per dispatch where the heap engaged the
/// local space (`SharedHeap::low_latency`), interpreted and compiled alike: its compiled code is
/// `Plain`'s mode's, emitted with the predicate in the session's code region. `Plain` itself, the
/// off twin, keeps its instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PlainLowLatency;

impl Mode for PlainLowLatency {
    const IN_ATTEMPT: bool = false;
    const JIT: Option<mt_jit::CodeMode> = Some(mt_jit::CodeMode::Plain);
    type Store = mt_heap::Engaged;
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
    const JIT: Option<mt_jit::CodeMode> = Some(mt_jit::CodeMode::InAttempt);
    type Store = mt_heap::Unengaged;
    type Access<'a> = AttemptAccess<'a>;

    #[inline]
    fn access(attempt: &mut Option<Box<Attempt>>) -> AttemptAccess<'_> {
        AttemptAccess {
            attempt: attempt.as_deref_mut(),
        }
    }
}

/// The mode of a continuation that may issue speculative attempts of restricted Level 0
/// (ADR-022 C.1, C.3, D.3, E; slices M8.0 and WS-L1.1): `Interpreter::run_for` runs a logical
/// process outside a transaction in it while the session runs with `--level0`
/// (`World::level0`). Its access is `Plain`'s — the continuation's own accesses are ordinary
/// execution's — and its steps are `Plain`'s but for what [`Mode::LEVEL0`] adds in code this mode
/// alone instantiates (`crate::level0`): the candidacy of a `Send` or `SuperSend` and the issue
/// of an attempt (C.1, C.3), the resolution of a deferred operand at every observation (D.3),
/// the barriers of E.1 (resolve first, then proceed), the drop and the rewind (C.7, C.8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Level0;

impl Mode for Level0 {
    const IN_ATTEMPT: bool = false;
    const LEVEL0: bool = true;
    type Store = mt_heap::Unengaged;
    type Access<'a> = Plain;

    #[inline(always)]
    fn access(_: &mut Option<Box<Attempt>>) -> Plain {
        Plain
    }
}

/// The mode of a speculative attempt's shell on a helper worker (ADR-022 C.4, B.2; slices M8.0
/// and WS-L1.1): `Interpreter::run_for` runs a process of kind `ProcessKind::Shell` in it,
/// first of its tests. `IN_ATTEMPT` is true for the code epoch's poll at its safepoints (I, as
/// [`InAttempt`] polls it), which drops the attempt instead of retrying it. Its access is
/// [`SpeculativeAccess`] — `GUARDED` true: the barrier admits tag-1 reads and the attempt's own
/// chunks and answers `ModeFault::Guard` for everything else, and every hook of the mode answers
/// `Guard` itself — and its effect gate runs a primitive only through
/// `PrimitiveEntry::fun_speculative` (`L0Class::of_entry`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Speculative;

impl Mode for Speculative {
    const IN_ATTEMPT: bool = true;
    const SPECULATIVE: bool = true;
    type Store = mt_heap::Unengaged;
    type Access<'a> = SpeculativeAccess<'a>;

    #[inline]
    fn access(attempt: &mut Option<Box<Attempt>>) -> SpeculativeAccess<'_> {
        SpeculativeAccess {
            attempt: attempt.as_deref_mut(),
        }
    }
}

/// The mode of a continuation's chain of segments under broader Level 0 (ADR-028 B.5, C, I.1;
/// slice WS-L2.1): `Interpreter::run_for` runs a process in it while the session's form is
/// `--level0=broad` and the process has an open chain (`Process::level0_chain_open`: an
/// `AttemptKind::Level0Chain` record in `Process.attempt`, `Process.txn` `None`), inside the
/// out-of-line `run_level0`. Its constants: [`Mode::LEVEL0`] — candidacy, the deferred
/// references' resolution points and the barriers run in it —, [`Mode::CHAIN`] — the arms that
/// log, record and buffer —, neither `IN_ATTEMPT` — it is no transaction: no
/// `TransactionEffectError`, no retry, no doom poll; the code epoch is compared at a resolution
/// and at a backward jump — nor `SPECULATIVE`. Its access is [`AttemptAccess`] over the chain's
/// record with `CHAIN` set — owned writes undo-logged in the innermost segment's range, owned reads
/// plain, shared reads through `Tx::read`, shared writes through `Tx::write`, J.7's shortcut for
/// the innermost layer's label only (C.2) —, the code `InAttempt` runs, so ADR-002's barrier is
/// unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Level0Chain;

impl Mode for Level0Chain {
    const IN_ATTEMPT: bool = false;
    const LEVEL0: bool = true;
    const CHAIN: bool = true;
    type Store = mt_heap::Unengaged;
    type Access<'a> = AttemptAccess<'a, true>;

    #[inline]
    fn access(attempt: &mut Option<Box<Attempt>>) -> AttemptAccess<'_, true> {
        AttemptAccess {
            attempt: attempt.as_deref_mut(),
        }
    }
}

/// The text of a refusal of broader Level 0's chain mode (ADR-028 B.4, B.5, C.2; slice WS-L2.1),
/// carried as `AccessFault::TransactionEffect` from the access to the interpreter, which never
/// signals it: the chain is resolved first — its segments released or recovered — and the access
/// runs again in the `Level0` mode, as ordinary execution. Answered for a read that the redo
/// buffer would answer from an earlier, unreleased segment's write (C.2), for logs that reached
/// [`crate::level0::LEVEL0_CHAIN_ENTRIES`] or an entry that could not be reserved (B.4), and for
/// a runtime store into shared storage the innermost segment did not allocate.
pub const LEVEL0_CHAIN_BARRIER: &str =
    "broader Level 0's chain resolves before this access: never signalled";

/// The barrier's mode inside a speculative attempt (ADR-022 B.2, C.4; ADR-015 §1's plain-load row
/// as amended; slice WS-L1.1): the one guarded mode. The barrier's dispatch admits a tag-1 read
/// and, by the range test over the attempt's chunks ([`AccessMode::guarded_owns`]:
/// `Attempt::owns`, the ranges read again after a collection or a new chunk), a read or write of
/// the attempt's own allocations, in place; every other access answers `ModeFault::Guard`. The
/// hooks around the dispatch — `read_shared` and `write_shared`, which `read_binding` and
/// `write_binding` call for a `var` binding without the dispatch, the unit hooks — answer `Guard`
/// themselves (B.2: `var` bindings and every shared cell are out), and `write_owned` admits a
/// store into the attempt's own allocation alone (the trusted owned stores reach it without the
/// dispatch: `StoreOuterTemporary` into an older `Context`, `begin_signal`'s field). No verdict
/// is ever recorded, no cache filled.
pub struct SpeculativeAccess<'a> {
    attempt: Option<&'a mut Attempt>,
}

impl SpeculativeAccess<'_> {
    fn owns(&mut self, heap: &Heap, oop: Oop) -> bool {
        self.attempt
            .as_deref_mut()
            .is_some_and(|attempt| attempt.owns(heap, oop))
    }
}

impl AccessMode for SpeculativeAccess<'_> {
    const GUARDED: bool = true;

    #[inline]
    fn guarded_owns(&mut self, heap: &Heap, oop: Oop) -> bool {
        self.owns(heap, oop)
    }

    fn write_owned(
        &mut self,
        _tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<(), ModeFault> {
        if self.owns(heap, location.object()) {
            Ok(())
        } else {
            Err(ModeFault::Guard)
        }
    }

    fn read_shared(
        &mut self,
        _tables: &SharedTables,
        _heap: &Heap,
        _location: Location,
    ) -> Result<Oop, ModeFault> {
        Err(ModeFault::Guard)
    }

    fn write_shared(
        &mut self,
        _tables: &SharedTables,
        _heap: &Heap,
        _location: Location,
        _value: Oop,
    ) -> Result<(), ModeFault> {
        Err(ModeFault::Guard)
    }

    fn read_shared_unit(
        &mut self,
        _tables: &SharedTables,
        _heap: &Heap,
        _location: Location,
    ) -> Result<u64, ModeFault> {
        Err(ModeFault::Guard)
    }

    fn write_shared_unit(
        &mut self,
        _tables: &SharedTables,
        _heap: &Heap,
        _location: Location,
        _mask: u64,
        _bits: u64,
    ) -> Result<(), ModeFault> {
        Err(ModeFault::Guard)
    }
}

/// The barrier's mode inside an attempt (ADR-019 C.1, C.2, D.3, D.4, D.7;
/// `mt_authority::AccessMode`): wraps the running attempt's record for one access. Owned writes
/// are undo-logged before the store, unless the attempt allocated the object (a range check over
/// its chunks); owned reads are the barrier's plain loads. Every shared location is TL2's: a
/// `SharedStorage` cell (WS-T1.2) and, since WS-T2.2, a `var` binding's `VALUE`, a region-0
/// object's slot, a class-side `var` slot and the 64-bit unit of a region-0 byte or word object
/// are read in the attempt's view through `Tx::read` (`Tx::read_unit`) — its own redo first, a
/// read-set entry, the extension —, whose `ModeFault::Conflict` its caller turns into the
/// attempt's retry, and written into the redo buffer through `Tx::write` (`Tx::write_unit`),
/// which the commit publishes under the locations' orecs; the holder of an exclusive grant
/// reaches its `Granted` cells through `write_owned` and `Tx::read` (C.2). An object the attempt
/// allocated itself is owner-only wherever it lives, region 0 included (§3.4.1; J.7): read
/// plainly and written in place, with no entry. Without a record — a step whose `Process.txn` a
/// test set by hand, or the rest of the step that ended the attempt — every access is `Plain`'s.
///
/// **`CHAIN`** (ADR-028 B.5, C.1–C.2; slice WS-L2.1): the access of the `Level0Chain` mode over a
/// chain record, a const parameter, so that `InAttempt`'s instantiation carries none of it. J.7's
/// owner-only shortcut covers the innermost layer's label only (`Attempt::owns_innermost`): a
/// shared-tag object of an older segment's label goes through the TM, since the segments are
/// released one at a time; a shared read that the redo buffer would answer from an earlier,
/// unreleased segment's write, a log at [`crate::level0::LEVEL0_CHAIN_ENTRIES`] and a runtime store
/// into shared storage answer [`LEVEL0_CHAIN_BARRIER`]; the chain's first buffered shared write
/// sets the record's `first_write` and clears the read set's filter (C.2, D.3 step 2).
pub struct AttemptAccess<'a, const CHAIN: bool = false> {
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

/// Whether the access runs over broader Level 0's chain record (ADR-028 B.5, C.2): the
/// `Level0Chain` mode's own access (`CHAIN`), or a primitive's `InAttempt` instantiation that the
/// chain mode calls through its `fun_in_attempt` column (B.5), whose access is `InAttempt`'s over
/// the same record — so the chain's rules follow the record, one compare of its kind on the
/// transactions' shared and owned-write paths (slice WS-L2.1's finding: the shared cells' writes
/// set no `first_write` without it, and a later segment's read went unvalidated).
#[inline(always)]
fn chain_record<const CHAIN: bool>(attempt: &Attempt) -> bool {
    CHAIN || attempt.kind == mt_process::AttemptKind::Level0Chain
}

/// Records that no ordinary grant suspends `op` at `location` where the attempt is placed (§3.4.1,
/// §4.14.2, §16.3; ADR-019's amendment "Refusals and grants in an attempt's view"), after the
/// access was admitted: for an object of a shared region the state of the grants over its
/// subdivision, for the write of a `SharedStorage` cell that over the storage. A cell's read needs
/// nothing: an exclusive grant is marked in the cell's own orec, and its return gives the cell a
/// new version. Region 0 is lent to nobody.
#[inline]
fn admitted_under(
    attempt: &mut Attempt,
    tables: &SharedTables,
    heap: &Heap,
    location: Location,
    op: Access,
) -> Result<(), ModeFault> {
    let subject = match location {
        Location::Cell { storage, .. } if op == Access::Write => {
            GrantSubject::Storage(heap.ident_hash(storage))
        }
        Location::Slot { object, .. } if heap.tag(object).0 != IMAGE_SHARED_TAG => {
            GrantSubject::Subdivision(heap.tag(object))
        }
        _ => return Ok(()),
    };
    tx(attempt).admitted_under(tables, heap, subject, op)
}

/// [`admitted_under`] for an allocation into the shared region whose root carries `root`, a write
/// of the region as a whole (§4.12.2). Nothing in broader Level 0's chain, which is ordinary
/// execution.
pub(crate) fn admitted_growth(
    attempt: &mut Attempt,
    tables: &SharedTables,
    heap: &Heap,
    root: Tag,
) -> Result<(), Conflict> {
    if attempt.kind == mt_process::AttemptKind::Level0Chain {
        return Ok(());
    }
    let subject = GrantSubject::Subdivision(root);
    match tx(attempt).admitted_under(tables, heap, subject, Access::Write) {
        Ok(()) => Ok(()),
        Err(ModeFault::Conflict(conflict)) => Err(conflict),
        Err(_) => Err(Conflict::ReadInvalidated),
    }
}

/// The attempt's view extended past `position`, at which another execution gave authority back that
/// admitted what the attempt does now (§3.4.1; `Tx::extend_past`). Nothing in broader Level 0's
/// chain, which is ordinary execution.
pub(crate) fn extended_past(
    attempt: &mut Attempt,
    tables: &SharedTables,
    heap: &Heap,
    position: u64,
) -> Result<(), Conflict> {
    if attempt.kind == mt_process::AttemptKind::Level0Chain {
        return Ok(());
    }
    tx(attempt).extend_past(tables, heap, position)
}

/// J.7's owner-only test of `object` for `attempt`'s access (ADR-019 J.7; ADR-028 C.2): any label
/// of a transaction's record, the innermost layer's alone for broader Level 0's chain (`chain`).
#[inline]
fn owner_only(chain: bool, attempt: &mut Attempt, heap: &Heap, object: Oop) -> bool {
    if chain {
        attempt.owns_innermost(heap, object)
    } else {
        attempt.owns(heap, object)
    }
}

/// The chain's refusal of [`LEVEL0_CHAIN_BARRIER`] as a mode fault (ADR-028 B.4, B.5, C.2), the
/// record's barrier flag set (`ChainMarks::barrier`): whatever the caller makes of the fault — a
/// primitive's function may answer a failure or signal —, the chain mode's send finds the flag
/// after the function and resolves the chain instead (the review of slice WS-L2.1, finding 1).
#[inline]
fn chain_refuse(attempt: &mut Attempt) -> ModeFault {
    attempt.chain.barrier = true;
    ModeFault::Access(AccessFault::TransactionEffect(LEVEL0_CHAIN_BARRIER))
}

/// A chain access's answer `result` (`chain`): a conflict — a read that could not be made
/// consistent — sets the record's barrier flag as a refusal does (finding 1).
#[inline]
fn chain_answer<T>(
    chain: bool,
    attempt: &mut Attempt,
    result: Result<T, ModeFault>,
) -> Result<T, ModeFault> {
    if chain && matches!(result, Err(ModeFault::Conflict(_))) {
        attempt.chain.barrier = true;
    }
    result
}

/// One store of the chain, owned or shared (`ChainMarks::stores`; the review's finding 3).
#[inline]
fn chain_stored(attempt: &mut Attempt) {
    attempt.chain.stores = attempt.chain.stores.wrapping_add(1);
}

/// Whether the chain record's three logs hold [`crate::level0::LEVEL0_CHAIN_ENTRIES`] entries
/// together (ADR-028 B.4): the next access that would log is a barrier.
#[inline]
fn chain_full(attempt: &Attempt) -> bool {
    attempt.undo.len() + attempt.reads.len() + attempt.redo.len()
        >= crate::level0::LEVEL0_CHAIN_ENTRIES
}

/// Whether the chain's undo log took the entry of the owned store about to be made, or needs none
/// (ADR-028 B.4, F.1; slice WS-L2.4): the three logs below [`crate::level0::LEVEL0_CHAIN_ENTRIES`],
/// and the entry logged by `UndoLog::try_log`, which reserves it with `try_reserve` before it
/// records — with the exact index the log builds or grows, only when it does (the review of
/// slice WS-K71) —, so that an entry that cannot be had makes the store a barrier — the chain
/// resolved, the store made in the `Level0` mode as ordinary execution —, never an allocator
/// failure inside the access and never a store without its entry. A store into the innermost
/// segment's own allocation takes no entry.
#[inline]
fn chain_log_owned(attempt: &mut Attempt, heap: &Heap, location: Location) -> bool {
    if chain_full(attempt) {
        return false;
    }
    match owned_old(attempt, heap, location) {
        None => true,
        Some(old) => attempt
            .undo
            .try_log(location, old, |object| heap.ident_hash(object))
            .is_ok(),
    }
}

/// Whether the chain's redo buffer can take the entry of the shared write about to be buffered
/// (ADR-028 B.4, F.1; slice WS-L2.4): as [`chain_log_owned`] for the undo log, the entry and the
/// index it needs reserved before [`Tx::write`] or [`Tx::write_unit`] buffers it
/// (`RedoBuffer::try_reserve`).
#[inline]
fn chain_room_redo(attempt: &mut Attempt) -> bool {
    !chain_full(attempt) && attempt.redo.try_reserve(1).is_ok()
}

/// Whether a shared read of `location` in the chain's innermost segment is a barrier (ADR-028
/// C.2): the redo buffer would answer it from an earlier, unreleased segment's write — an entry
/// below the innermost layer's mark —, which at the later release may hold another process's
/// write that nothing in the later segment's range would show; or the logs are full (B.4). A
/// read of the segment's own buffered write needs no entry.
#[inline]
fn chain_read_barrier(attempt: &Attempt, heap: &Heap, location: Location) -> bool {
    chain_full(attempt)
        || attempt
            .redo
            .newest(heap, location)
            .is_some_and(|k| k < attempt.marks.redo as usize)
}

/// The chain's first buffered shared write (ADR-028 B.2, C.2, D.3 step 2): the record's
/// `first_write` takes the read set's length — every later read's entry lies above it, where the
/// releases validate it —, the read set's filter is cleared, so that a location read before the
/// write and read again after it is recorded again above the mark (the re-check's finding 15),
/// and B.7's bound starts at the quantum's step count.
#[inline]
fn chain_note_write(attempt: &mut Attempt) {
    if attempt.chain.first_write.is_none() {
        attempt.chain.first_write = Some(u32::try_from(attempt.reads.len()).unwrap_or(u32::MAX));
        attempt.reads.clear_filter();
    }
    // B.7: the bound counts from the first buffered write no release has published yet.
    if attempt.chain.written == 0 {
        attempt.chain.written = attempt.chain.quantum.max(1);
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

/// Replays `entries` backwards with trusted stores (ADR-019 C.2, C.3, B.7): the whole undo log at
/// an attempt's rollback, a layer's segment at its discard (ADR-020 B.2), and since slice WS-L2.1
/// a recovered segment's log range (ADR-028 D.4 step 2; public for `mt-conformance`'s
/// `level0_rows`), so the oldest contents of a unit logged twice come back last. Allocation-free.
pub fn replay_undo(heap: &Heap, entries: &[UndoEntry]) {
    for entry in entries.iter().rev() {
        match (entry.location, entry.old) {
            (Location::Slot { object, slot }, Undone::Oop(old)) => heap.set_slot(object, slot, old),
            (Location::Slot { object, slot }, Undone::Word(word)) => {
                if heap.format(object) == Format::Bytes {
                    restore_byte_unit(heap, object, slot, word);
                } else {
                    heap.set_word(object, slot, word);
                }
            }
            // Slice WS-K89: through the choke point, announced (a watcher may have seen the
            // undone value).
            (Location::Cell { storage, index }, Undone::Oop(old)) => {
                mt_authority::shared::restore_value(heap, storage, index, old)
            }
            // A binding is shared storage, which the attempt buffers and never logs (D.4).
            (Location::Binding { binding }, Undone::Oop(old)) => {
                heap.set_slot(binding, global_binding::VALUE, old)
            }
            (Location::Cell { .. } | Location::Binding { .. }, Undone::Word(_)) => {}
            // §28.3: the variable is removed, and its old contents with it.
            (_, Undone::Nothing) => {}
        }
    }
}

/// The contents of `location` a rollback restores (C.2): a pointer slot's reference, the 64-bit
/// unit of a byte or word object, a cell's value.
pub(crate) fn old_contents(heap: &Heap, location: Location) -> Undone {
    match location {
        Location::Slot { object, slot } => match heap.format(object) {
            Format::Bytes => Undone::Word(byte_unit(heap, object, slot)),
            Format::Words => Undone::Word(heap.word(object, slot)),
            _ => Undone::Oop(heap.slot(object, slot)),
        },
        Location::Cell { storage, index } => {
            Undone::Oop(heap.slot_seqcst(storage, shared_storage_object::value_slot(index)))
        }
        Location::Binding { binding } => Undone::Oop(heap.slot(binding, global_binding::VALUE)),
    }
}

/// Logs the old contents of `location`, about to be written, into `attempt`'s undo log, unless
/// the innermost open label allocated its object (ADR-019 C.2, C.3; ADR-020 B.2): the one place
/// every owned write inside an attempt is recorded. Inside an `atomicNested:` layer a store into an
/// object the attempt or an enclosing layer allocated is logged in the layer's segment
/// (`Attempt::owns_innermost`), whose filter its entry cleared, so the layer's discard restores
/// the value the unit had at its entry. The caller checked the location's bounds.
pub(crate) fn log_owned(attempt: &mut Attempt, heap: &Heap, location: Location) {
    if let Some(old) = owned_old(attempt, heap, location) {
        attempt
            .undo
            .log(location, old, |object| heap.ident_hash(object));
    }
}

/// The old contents of `location` the undo log takes ([`log_owned`]), or `None` when the innermost
/// open label allocated its object, whose store takes no entry.
#[inline]
fn owned_old(attempt: &mut Attempt, heap: &Heap, location: Location) -> Option<Undone> {
    let object = location.object();
    // Without a layer the attempt's own label is the innermost one: M5's predicate, as before.
    let innermost = if attempt.layers.is_empty() {
        attempt.owns(heap, object)
    } else {
        attempt.owns_innermost(heap, object)
    };
    (!innermost).then(|| old_contents(heap, location))
}

/// Records the owned read of `oop`, tagged `tag`, into `attempt`'s owned reads, which its code
/// asked for (ADR-019 C.12 as amended for ADR-T01 H14, TESSERA; slice tessera-hood-readset): the
/// out-of-line half of [`AttemptAccess::read_owned`]. The last object asked about passes at once;
/// a completed value or read-only identity object (tag 1: immutable storage, untracked, C.9), a
/// runtime-protected object (tag 0) and an object the attempt or an open layer allocated
/// (`Attempt::owns`: no read of it can depend on anything older than the attempt, and a discarded
/// layer's object must never be traced) pass without an entry; any other object is recorded once
/// (`mt_process::OwnedReads::record`). A record that cannot grow answers `Conflict::Exhausted`,
/// the witness exhaustion of ADR-020 F.6, with which the attempt ends without a retry.
#[cold]
#[inline(never)]
fn record_owned_read(
    attempt: &mut Attempt,
    heap: &Heap,
    tag: mt_core::Tag,
    oop: Oop,
) -> Result<(), ModeFault> {
    if attempt.owned_reads.is_last(oop) {
        return Ok(());
    }
    if tag == mt_core::Tag::VALUE || tag == mt_core::Tag::RUNTIME || attempt.owns(heap, oop) {
        attempt.owned_reads.pass(oop);
        return Ok(());
    }
    attempt
        .owned_reads
        .record(oop, heap.ident_hash(oop))
        .map_err(|_| ModeFault::Conflict(tm::Conflict::Exhausted))
}

impl<const CHAIN: bool> AccessMode for AttemptAccess<'_, CHAIN> {
    /// A transaction's attempt is not guarded (ADR-022 C.4): its accesses are TL2's, and the
    /// barrier's dispatch is the release's for it; nor is broader Level 0's chain (ADR-028 B.5).
    const GUARDED: bool = false;

    /// ADR-019 C.12 as amended for ADR-T01 H14 (TESSERA; slice tessera-hood-readset): an owned
    /// read is recorded while the attempt's code asked for its owned reads (`Transaction
    /// recordReads`) — the record's presence and one load of its flag on this path, the rest out
    /// of line (`record_owned_read`). Broader Level 0's chain mode never records (`CHAIN`, a
    /// constant): its record is no transaction's, and `recordReads` begins nothing there.
    #[inline(always)]
    fn read_owned(&mut self, heap: &Heap, tag: mt_core::Tag, oop: Oop) -> Result<(), ModeFault> {
        if CHAIN {
            return Ok(());
        }
        match self.attempt.as_deref_mut() {
            Some(attempt) if attempt.owned_reads.recording() => {
                record_owned_read(attempt, heap, tag, oop)
            }
            _ => Ok(()),
        }
    }

    fn write_owned(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<(), ModeFault> {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return Ok(());
        };
        let chain = chain_record::<CHAIN>(attempt);
        let object = location.object();
        // Region 0 and the shared regions of ordinary objects are shared storage, which the
        // attempt writes into its redo buffer: the barrier sends their objects' slots, bytes and
        // words to `write_shared` and `write_shared_unit`, `begin_signal` a region-0 exception's
        // field, the string builder a shared buffer's units (ADR-019 D.4, D.7, J.3). A runtime
        // store on the program's behalf that meets one here — a buffer or a `Context` the boot
        // process allocated, anything else in a shared region — cannot be buffered, so it is
        // refused before effect, but where the attempt allocated the object itself (J.7).
        if tables.is_shared_tag(heap.tag(object)) && !owner_only(chain, attempt, heap, object) {
            // ADR-028 B.5: in the chain a refusal meant for a transaction is a barrier.
            if chain {
                return Err(chain_refuse(attempt));
            }
            return Err(ModeFault::Access(AccessFault::TransactionEffect(
                REGION_ZERO_OWNED_STORE,
            )));
        }
        // ADR-028 B.4, F.1: a chain whose logs are full, or whose entry cannot be reserved, makes
        // the store a barrier, nothing logged.
        if chain {
            if !chain_log_owned(attempt, heap, location) {
                return Err(chain_refuse(attempt));
            }
            chain_stored(attempt);
            return Ok(());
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
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return mt_authority::shared::plain_read(tables, heap, location);
        };
        let chain = chain_record::<CHAIN>(attempt);
        // J.7: the attempt's own allocation, owner-only wherever it lives: a plain load, no entry
        // (a discard takes it away).
        if let Location::Slot { object, slot } = location
            && owner_only(chain, attempt, heap, object)
        {
            return Ok(heap.slot(object, slot));
        }
        if chain && chain_read_barrier(attempt, heap, location) {
            return Err(chain_refuse(attempt));
        }
        // D.3: the location in the attempt's view — its own redo first, a read-set entry at a
        // version within `rv` (a cell's or a binding's orec, a slot's stripe), the sample-first
        // extension past it; a `Granted` cell of the holder's exclusive borrow plainly, with no
        // entry (C.2). A read that cannot be made consistent answers `Conflict`: the caller
        // retries the attempt (B.6).
        let read = tx(attempt).read(tables, heap, location);
        if !chain && read.is_ok() {
            admitted_under(attempt, tables, heap, location, Access::Read)?;
        }
        chain_answer(chain, attempt, read)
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
        let chain = chain_record::<CHAIN>(attempt);
        match location {
            // The attempt's own allocation is owner-only wherever it lives (§3.4.1; J.7): in
            // place, no log (a discard takes it away) — but for an object of an older label of the
            // record, written inside an `atomicNested:` layer, which is logged in the layer's
            // segment, so the layer's discard restores it (ADR-020 B.2). Without a layer every
            // label of the record is the innermost one: nothing to ask.
            Location::Slot { object, slot } if owner_only(chain, attempt, heap, object) => {
                if chain {
                    chain_stored(attempt);
                } else if !attempt.layers.is_empty() {
                    log_owned(attempt, heap, location);
                }
                heap.set_slot(object, slot, value);
                Ok(())
            }
            // ADR-028 B.4, C.2, F.1: the chain's buffered write, a barrier on full logs or an entry
            // that cannot be reserved; its first sets `first_write` and clears the read set's
            // filter.
            _ if chain => {
                if !chain_room_redo(attempt) {
                    return Err(chain_refuse(attempt));
                }
                chain_note_write(attempt);
                let written = tx(attempt).write(heap, location, value);
                if written.is_ok() {
                    chain_stored(attempt);
                }
                chain_answer(chain, attempt, written)
            }
            // D.4: buffered for the commit, which publishes it atomically with the attempt's other
            // shared writes under their orecs — cells (WS-T1.2), `var` bindings, region-0 slots
            // and class-side `var` slots (WS-T2.2) —; no orec is touched before then, so an abort
            // or a retry writes nothing here and another process's write meanwhile stands (C.3,
            // F-34.3-198). The caller validated the value and checked the authority first.
            // The state of the grants that admitted it is read with it (§4.14.2).
            _ => {
                tx(attempt).write(heap, location, value)?;
                admitted_under(attempt, tables, heap, location, Access::Write)
            }
        }
    }

    fn read_shared_unit(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
    ) -> Result<u64, ModeFault> {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return mt_authority::shared::plain_read_unit(tables, heap, location);
        };
        let chain = chain_record::<CHAIN>(attempt);
        if let Location::Slot { object, slot } = location
            && owner_only(chain, attempt, heap, object)
        {
            return Ok(heap.unit_seqcst(object, slot));
        }
        if chain && chain_read_barrier(attempt, heap, location) {
            return Err(chain_refuse(attempt));
        }
        // D.1, D.3: the unit in the attempt's view, under its stripe.
        let read = tx(attempt).read_unit(tables, heap, location);
        if !chain && read.is_ok() {
            admitted_under(attempt, tables, heap, location, Access::Read)?;
        }
        chain_answer(chain, attempt, read)
    }

    fn write_shared_unit(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        location: Location,
        mask: u64,
        bits: u64,
    ) -> Result<(), ModeFault> {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return mt_authority::shared::plain_write_unit(tables, heap, location, mask, bits);
        };
        let chain = chain_record::<CHAIN>(attempt);
        match location {
            // As `write_shared`: in place, logged only inside a layer for an older label's object.
            Location::Slot { object, slot } if owner_only(chain, attempt, heap, object) => {
                if chain {
                    chain_stored(attempt);
                } else if !attempt.layers.is_empty() {
                    log_owned(attempt, heap, location);
                }
                heap.update_unit_seqcst(object, slot, mask, bits);
                Ok(())
            }
            // ADR-028 B.4, C.2, F.1: as `write_shared`. The unit is read in the chain's view first
            // — an earlier segment's buffered unit a barrier, as a read of it is —, its read-set
            // entry reserved by the read itself (`ReadSet::record`, ADR-020 F.6), its redo entry
            // here.
            _ if chain => {
                if chain_read_barrier(attempt, heap, location) || !chain_room_redo(attempt) {
                    return Err(chain_refuse(attempt));
                }
                chain_note_write(attempt);
                let written = tx(attempt).write_unit(tables, heap, location, mask, bits);
                if written.is_ok() {
                    chain_stored(attempt);
                }
                chain_answer(chain, attempt, written)
            }
            // D.1, D.4: the unit read in the attempt's view and buffered whole for the commit.
            _ => {
                tx(attempt).write_unit(tables, heap, location, mask, bits)?;
                admitted_under(attempt, tables, heap, location, Access::Write)
            }
        }
    }

    /// ADR-020 D.3 (slice WS-A10.1): a verdict of the barrier's slow path goes into the witness
    /// of a record that carries one — a closed child's (`local_grants::record_verdict`).
    fn record_verdict(&mut self, entry: mt_authority::tm::VerdictEntry) {
        if let Some(attempt) = self.attempt.as_deref_mut() {
            crate::local_grants::record_verdict(attempt, entry);
        }
    }

    /// ADR-020 J.3 (slice WS-F4.2): a candidate's verdict decided by a preceding position's
    /// grant never reaches its evaluation (`local_grants::awaits_turn`).
    fn awaits_turn(&self, decider: mt_authority::tm::Decider) -> bool {
        self.attempt
            .as_deref()
            .is_some_and(|attempt| crate::local_grants::awaits_turn(attempt, decider))
    }

    /// §4.14.2, §16.3: a transaction's refusals hold at the point where it is placed. Broader Level
    /// 0's chain is ordinary execution, whose refusals stand by themselves.
    fn places_refusals(&self) -> bool {
        self.attempt
            .as_deref()
            .is_some_and(|attempt| !chain_record::<CHAIN>(attempt))
    }

    fn refused_on(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        ground: &mt_authority::Ground,
    ) -> Result<(), Conflict> {
        match self.attempt.as_deref_mut() {
            Some(attempt) if !chain_record::<CHAIN>(attempt) => {
                tx(attempt).refused_on(tables, heap, ground)
            }
            _ => Ok(()),
        }
    }

    /// §3.4.1, ADR-019 C.2, D.3: authority over owner-only storage that an event of another
    /// execution gave back past the attempt's read version — a grant's or a lease's return, a
    /// unit's acceptance by the actor whose turn runs the attempt — is taken only under a view
    /// extended past the event, else the attempt retries. Broader Level 0's chain is ordinary
    /// execution, not one view (ADR-028 C.2): it takes the authority as `Plain` does.
    fn takes_authority(
        &mut self,
        tables: &SharedTables,
        heap: Option<&Heap>,
        tag: Tag,
        op: Access,
    ) -> Result<(), Conflict> {
        let Some(attempt) = self.attempt.as_deref_mut() else {
            return Ok(());
        };
        if chain_record::<CHAIN>(attempt) {
            return Ok(());
        }
        let position = tables.returned_since(tag, op);
        if position <= attempt.rv {
            return Ok(());
        }
        match heap {
            Some(heap) => tx(attempt).extend_past(tables, heap, position),
            // A check by tag alone (`mt_authority::resolve_in`) holds no heap to revalidate the
            // reads in, so the transaction begins again, from its outermost attempt: a member that
            // ran again alone would start at its family's `rv`, before the event. Nothing ticks
            // the clock at the event, whose position is the clock plus one, so the clock is raised
            // to it first; the next attempt's first sample then contains the event. No primitive
            // of an attempt makes such a check today.
            None => {
                tm::raise_clock(position);
                Err(Conflict::Doomed)
            }
        }
    }

    /// §3.4.1, ADR-018's amendment on sub-leases of a storage: the same for an access under a grant
    /// over a shared storage, whose cells carry no version — the holder's, or a closed child's.
    fn takes_cells_back(
        &mut self,
        tables: &SharedTables,
        heap: &Heap,
        position: u64,
    ) -> Result<(), Conflict> {
        match self.attempt.as_deref_mut() {
            Some(attempt) if position > attempt.rv && !chain_record::<CHAIN>(attempt) => {
                tx(attempt).extend_past(tables, heap, position)
            }
            _ => Ok(()),
        }
    }
}

/// The step that began or ended an attempt answers [`Step::ModeSwitch`] where it would have
/// answered `Continue`, so `run_for` re-dispatches before the next instruction (C.1); every other
/// end of the step leaves `run_for`, whose next call reads `Process.txn` again.
pub(crate) fn switched(step: Step) -> Step {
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

/// Where the `afterCommit:` blocks of a committed attempt begin on the operand stack of its
/// boundary frame at `index` (H.4): above the block's value for a normal exit, at the operand
/// base for a transfer the unwinder handed over, which leaves no operand.
fn after_commit_base(process: &Process, index: usize, transfer: ExitTransfer) -> usize {
    let operand_base = process.frames[index].operand_base();
    match transfer {
        ExitTransfer::Normal => operand_base + 1,
        ExitTransfer::Pending(_) => operand_base,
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
    // B.4 step 1: the reporting reservation, outside any attempt, before any effect (L.7): the
    // one held is reused when its tag is current, and the answer is kept in
    // `Process.reserved_failure`, the outer boundary's (ADR-020 F.5).
    let held = process.reserved_failure;
    let Some(reservation) =
        (hooks.reserve_failure)(interp, heap, process, ReservationSite::Entry, held)?
    else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            // ADR-019 L.7.
            "the transaction cannot begin: no memory is left for the failure it would report",
        );
    };
    process.reserved_failure = reservation;
    let Some(id) = interp.world.next_attempt_id() else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            // ADR-019 A.1.
            "the session has used up its numbers for transactions: start the program again",
        );
    };
    // Step 2: the record. Nothing below allocates on the heap: the oops read here stay valid.
    // The read version is the attempt's first view point (D.3: `rv := GVC`, sequentially
    // consistent).
    let rv = tm::read_version();
    let code_epoch = interp.code_epoch();
    let checkpoint = EntryCheckpoint::capture(process, call.base - 1);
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
    // ADR-020 I.1 (WS-A10.1): the context joins its transaction's family, aged by its first id.
    process.authority.enter_transaction(id);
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

/// `Transaction class >> privateAtomicNested: aBlock` (`atomicNestedRun`; ADR-020 G, B.2, F.5, O;
/// §20.14, §18.1; D24; slice WS-T3.1): a synchronous closed child of the enclosing attempt — a
/// layer of the invoking process's attempt record above a `NestedBoundary` frame, merged on
/// success, discarded and its failure reconstructed in the enclosing attempt on an escaping
/// exception, discarded on a cancellation, which goes on outward — and, outside a transaction,
/// `atomicRun`'s entry ([`prim_atomic_run`]), so that `atomicNested:` behaves as `atomic:` there in
/// every respect, retries and aborts included (G.2; F-34.3-223).
///
/// Inside a transaction (G.2), in this order, every step before the frame's push effect-free:
///
/// 1. **the layer's reservation** (F.5): `TxHooks::reserve_failure` with
///    [`ReservationSite::NestedEntry`] — after the fault hook `(BeforeCompoundAcceptance,
///    Reporting, NestedEntry)` — reusing the spare the enclosing layer keeps (the attempt's for an
///    outermost layer) when its tag is current; one that cannot be had signals `ResourceExhausted`
///    before any effect. The hook allocates it in the worker's current allocation frame — the
///    enclosing label's chunks, the layer's own label not open yet — where the layer's
///    reconstruction will land (since WS-X2.1; T3.1 allocated it outside any attempt);
/// 2. a fresh label from the session's attempt ids (ADR-020 A.1);
/// 3. the layer's entry checkpoint (ADR-019 C.4) and its marks (`Attempt::entry_marks`);
/// 4. the `NestedBoundary { Body }` frame over the receiver and the block, marked
///    `Marker::AbortBoundary`, `Process.epoch` set to the label — so a store into a frame or
///    context older than the layer is logged in its segment —, the layer pushed on the record
///    (`Attempt::push_layer`: the marks, the quota's floor, the undo filter cleared) and its label
///    opened on the worker above the enclosing one (`Heap::begin_nested_attempt`, A.5);
/// 5. the arrival at `#nestedEntered` — a hold parks before the block, nothing locked —;
/// 6. the block, activated above the frame in the attempt's mode: no mode switch, no process
///    switch (§20.14's child "does not create a logical process").
///
/// Fails into the method body for anything but a block of no argument (`InvalidArgument` there),
/// and without the transaction hooks. A step whose `Process.txn` a test set without a record
/// evaluates the block in place, as `atomicRun` does there.
pub fn prim_atomic_nested_run(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 1 || interp.block_arity(heap, call.arg(process, 0)) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    // G.2: outside a transaction, `atomicRun`'s entry (B.4), its retries and its abort.
    if process.txn.is_none() {
        return prim_atomic_run(interp, heap, process, call);
    }
    let Some(hooks) = interp.tx_hooks else {
        return Ok(PrimResult::Fail);
    };
    if process.attempt.is_none() {
        let block = call.arg(process, 0);
        process.stack.truncate(call.base - 1);
        return Ok(PrimResult::Control(interp.invoke_block(
            heap,
            process,
            block,
            &[],
        )));
    }
    // 1. F.5: the reservation, before any effect. The hook reads the spare it is handed before it
    // allocates anything (a GC point), and the spare stays in its slot, rooted, until the hook has
    // answered: kept when nothing could be reserved, consumed otherwise — moved into the layer
    // when reused, dropped when its tag is another receiving domain's.
    let held = process
        .attempt
        .as_deref_mut()
        .map_or(Oop::NULL, |attempt| *attempt.spare_slot());
    let Some(reserved) =
        (hooks.reserve_failure)(interp, heap, process, ReservationSite::NestedEntry, held)?
    else {
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            // ADR-020 F.5.
            "the nested transaction cannot begin: no memory is left for the failure it would report",
        );
    };
    if let Some(attempt) = process.attempt.as_deref_mut() {
        *attempt.spare_slot() = Oop::NULL;
    }
    // 2. A fresh label (A.1); a spent counter leaves the reservation as the spare it was.
    let Some(label) = interp.world.next_attempt_id() else {
        if let Some(attempt) = process.attempt.as_deref_mut() {
            *attempt.spare_slot() = reserved;
        }
        return interp.signal_well_known_from_primitive(
            heap,
            process,
            call,
            well_known_classes::RESOURCE_EXHAUSTED,
            // ADR-019 A.1.
            "the session has used up its numbers for transactions: start the program again",
        );
    };
    // 3. Nothing below allocates on the heap: the oops read here stay valid.
    let checkpoint = EntryCheckpoint::capture(process, call.base - 1);
    // 4. The frame carries the layer's epoch, as an attempt's boundary carries the attempt's.
    process.epoch = label.0;
    let boundary = process.push_native(
        NativeKind::NestedBoundary {
            phase: NestedPhase::Body,
        },
        Marker::AbortBoundary,
        call.arity,
    );
    process.frames.last_mut().expect("just pushed").code = call.method(interp);
    let Some(attempt) = process.attempt.as_deref_mut() else {
        return Err(VmError::Layout(
            "an atomicNested: layer without its attempt record",
        ));
    };
    let marks = attempt.entry_marks();
    attempt.push_layer(Layer {
        marks,
        label,
        chunks: ChunkRanges::new(),
        boundary,
        checkpoint,
        reserved,
        spare: Oop::NULL,
    });
    heap.begin_nested_attempt(heap.worker(), label);
    // 5. A hold parks before the block; the frame, in `Body`, re-arrives when it is stepped.
    if let Some(step) = interp.frame_checkpoint(heap, process, "nestedEntered") {
        return Ok(PrimResult::Control(step));
    }
    // 6.
    let block = process.stack[call.base];
    Ok(PrimResult::Control(interp.invoke_block(
        heap,
        process,
        block,
        &[],
    )))
}

/// `Transaction class >> isActive` (ADR-019 B.1; WS-T1.3): whether the active process runs in a
/// transaction's attempt — `false` at a retry point between two attempts, where no code of the
/// transaction runs, and in the `afterCommit:` blocks, which run after the commit. One load of
/// `Process.txn`, the mode's own test. A corpus choice: the specification names no such message.
pub fn prim_transaction_is_active(
    interp: &mut Interpreter,
    _: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Return(interp.boolean(process.txn.is_some())))
}

/// `Transaction class >> writtenObjects` (ADR-T01 F row H2, C.1, C.5; TESSERA's decision T11;
/// slice tessera-hood-tx-float): a fresh `Array` of the distinct objects the running attempt has
/// written, read from the logs its rollback keeps (`mt_process::Attempt::written_objects`: the
/// undo log's targets, then the redo buffer's, each once; no runtime-protected object, no `var`
/// binding, nothing the attempt allocated). The record is read only while the process runs a
/// transaction's attempt — `Process.txn` set and the record of kind `AttemptKind::Transaction`
/// —, so a broader Level 0 chain (`--level0=broad`, ADR-028 B.2: `Process.attempt` with
/// `Process.txn` `None`) and every process outside a transaction answer an empty Array; a retry
/// drops the record, so only the live attempt's writes are listed. The Array is allocated in the
/// process's home region whatever allocation domain is selected — an `allocateDuring:` shared
/// region must not receive references to owned objects — and tentatively, with the attempt.
/// Process state (§30.1), transactional, a guard inside a speculative attempt. A corpus choice
/// for TESSERA's turns: the specification names no such message.
pub fn prim_transaction_written_objects(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    let mark = interp.scratch.len();
    if process.txn.is_some()
        && let Some(attempt) = process.attempt.as_deref_mut()
        && attempt.kind == mt_process::AttemptKind::Transaction
    {
        // Rooted in the scratch holder across the Array's allocation, a collection point.
        attempt.written_objects(heap, &mut interp.scratch);
    }
    let count = interp.scratch.len() - mark;
    let built = (|| -> Result<Oop, VmError> {
        let array = interp.new_runtime_array(heap, process, count)?;
        for i in 0..count {
            crate::runtime::rt_set_slot(heap, array, i, interp.scratch[mark + i])?;
        }
        Ok(array)
    })();
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(built?))
}

/// `Transaction class >> recordReads` (`transactionRecordReads`; ADR-T01 F row H14; ADR-019 B.3
/// and C.12 as amended; slice tessera-hood-readset): from now until the attempt ends, the running
/// transaction's attempt records the distinct objects of owner-only storage whose contents its
/// code reads — slots, bytes and words, by bytecode and by primitive — in its owned reads
/// (`mt_process::OwnedReads`), which [`prim_transaction_read_objects`] answers. Idempotent, and
/// nothing turns it off but the attempt's end: a retry or an abort drops it with the record, so a
/// retried block records only if it asks again; an `atomicNested:` layer's merge or discard
/// leaves it on. Answers `nil`, the first time through `Step::ModeSwitch`, so that compiled
/// `InAttempt` code that sent it is left and `Interpreter::run_in_attempt` runs the rest of the
/// attempt interpreted, the one mode whose reads all pass the hook (C.12's JIT paragraph).
/// Outside a transaction's attempt — no record, broader Level 0's chain record, the `afterCommit:`
/// blocks — it does nothing and answers `nil`; inside a family member (ADR-020 B.3) it signals
/// `TransactionEffectError` before effect: a member's record is handed in to its family, whose
/// parent's owned reads would not see it. Process state (§30.1), transactional, a guard inside a
/// speculative attempt. A corpus choice for TESSERA's turns: the specification names no such
/// message.
pub fn prim_transaction_record_reads(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 0 {
        return Ok(PrimResult::Fail);
    }
    let nil = interp.nil;
    if !in_transaction_attempt(process) {
        return Ok(PrimResult::Return(nil));
    }
    let Some(attempt) = process.attempt.as_deref_mut() else {
        return Ok(PrimResult::Return(nil));
    };
    if attempt.member.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            // ADR-019 C.12, ADR-T01 H14.
            "Transaction recordReads inside a member of a transaction-compatible operation: a member's reads would not reach its parent's record",
        );
    }
    if attempt.owned_reads.recording() {
        return Ok(PrimResult::Return(nil));
    }
    attempt.owned_reads.begin();
    Ok(answer_switched(process, call, nil))
}

/// `Transaction class >> readObjects` (`transactionReadObjects`; ADR-T01 F row H14; ADR-019 B.3
/// and C.12 as amended; slice tessera-hood-readset): a fresh `Array` of the objects the running
/// attempt's owned reads hold, each once, in the order of their first read since `recordReads`
/// — a snapshot: reads after it are not in it. An empty Array when nothing is recorded, and
/// outside a transaction's attempt (no record, broader Level 0's chain record, the `afterCommit:`
/// blocks). The Array is allocated as [`prim_transaction_written_objects`]' is — in the process's
/// home region, tentatively with the attempt, the objects rooted in the scratch holder across the
/// allocation —, so it is the attempt's own and reading it records nothing. Process state
/// (§30.1), transactional, a guard inside a speculative attempt. A corpus choice for TESSERA's
/// turns: the specification names no such message.
pub fn prim_transaction_read_objects(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Result<PrimResult, VmError> {
    let mark = interp.scratch.len();
    if in_transaction_attempt(process)
        && let Some(attempt) = process.attempt.as_deref()
    {
        // Rooted in the scratch holder across the Array's allocation, a collection point.
        interp
            .scratch
            .extend_from_slice(attempt.owned_reads.objects());
    }
    let count = interp.scratch.len() - mark;
    let built = (|| -> Result<Oop, VmError> {
        let array = interp.new_runtime_array(heap, process, count)?;
        for i in 0..count {
            crate::runtime::rt_set_slot(heap, array, i, interp.scratch[mark + i])?;
        }
        Ok(array)
    })();
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(built?))
}

/// `Transaction class >> stepLimit: aCount during: aBlock` (`transactionStepLimit`; ADR-019 B.12
/// as amended for ADR-T01 H3, TESSERA; slice tessera-hood-steplimit): evaluates `aBlock` with at
/// most `aCount` further steps of this process and answers its value. Records a
/// `mt_process::StepMeter` in the attempt's record — the block's activation, the first frame its
/// evaluation pushes, and `steps + aCount`, saturating, the meter's own limit; the least limit of
/// the live meters that count is what applies (`Process::step_limit`), so an inner limit only
/// lowers an outer one — and answers through `Step::ModeSwitch`, so that `Interpreter::run_for`'s
/// dispatch clamps the attempt's steps at once; at the limit `Interpreter::abort_step_limit` ends
/// the attempt. The limit applies while the block's frame is live: a return, a non-local return
/// and an unwinding end it.
///
/// Since slice tessera-hood-stepcharge (B.12 as amended again, the decision T47) the row also
/// serves `Transaction class >> stepLimit: aCount key: aKey during: aBlock`, its arity telling
/// which: the meter carries `aKey`, so that [`prim_transaction_step_pause`] and
/// [`prim_transaction_step_charge`] reach it for the key's holder alone; `stepLimit:during:`'s
/// meter carries none. A key anyone can name ([`step_key_refused`]) signals `InvalidArgument`
/// before effect.
///
/// Fails into the method body for a count that is not a positive SmallInteger or a block with
/// arguments (`InvalidArgument` there), and outside a transaction's attempt — no record, broader
/// Level 0's chain record, the `afterCommit:` blocks — where the body signals
/// `TransactionEffectError`: the block never runs unlimited. Inside a family member (ADR-020
/// B.3) signals `TransactionEffectError` before effect: a member has no `atomic:` send to
/// deliver at, and its steps are the recorded gap (ADR-T01 G item 3). Process state (§30.1),
/// transactional, a guard inside a speculative attempt. A corpus choice for TESSERA's turns: the
/// specification names no such message.
pub fn prim_transaction_step_limit(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let (key, block) = match call.arity {
        2 => (Oop::NULL, call.arg(process, 1)),
        3 => (call.arg(process, 1), call.arg(process, 2)),
        _ => return Ok(PrimResult::Fail),
    };
    let Some(count) = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|count| u64::try_from(count).ok())
        .filter(|&count| count > 0)
    else {
        return Ok(PrimResult::Fail);
    };
    if interp.block_arity(heap, block) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    if call.arity == 3 && step_key_refused(interp, heap, key) {
        return refuse_step_key(interp, heap, process, call, "stepLimit:key:during:");
    }
    let member = match process.attempt.as_deref() {
        Some(attempt)
            if process.txn.is_some() && attempt.kind == mt_process::AttemptKind::Transaction =>
        {
            attempt.member.is_some()
        }
        _ => return Ok(PrimResult::Fail),
    };
    if member {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            // ADR-019 B.12, ADR-T01 G.
            "Transaction stepLimit:during: inside a member of a transaction-compatible operation: a member's steps are not counted",
        );
    }
    // The dead meters go first, so that the live ones stay a prefix (B.12 as amended again).
    process.prune_step_records();
    let limit = process.steps.saturating_add(count);
    let (step, frame, key) = limited_block(interp, heap, process, call, block, key);
    if let (Some(frame), Some(attempt)) = (frame, process.attempt.as_deref_mut()) {
        attempt.push_meter(mt_process::StepMeter::new(frame, limit, key));
    }
    Ok(PrimResult::Control(switched(step)))
}

/// `Transaction class >> privateAllocationLimit: aByteCount key: aKey during: aBlock`
/// (`transactionAllocationLimit`; ADR-019 B.12's amendment "a limit on what a run allocates"), the inner half of
/// `allocationLimit:during:` and `allocationLimit:key:during:`: evaluates `aBlock` with a meter of words over its
/// activation (`mt_process::StepMeter::of_words`), which carries `aKey` unless it is nil, and answers its value. As
/// [`prim_transaction_step_limit`] does for steps, and through the same door: the least limit in force applies, the
/// answer comes through `Step::ModeSwitch`, and past the limit `Interpreter::abort_allocation_limit` ends the attempt.
///
/// The limit is a number of bytes, of which whole words of eight count. The heap compares
/// (`mt_heap::Heap::limit_allocation`) where a chunk has no room left, so a large request is refused before it is
/// served, and the attempt may be up to `mt_heap::RUN_LIMIT_OVERSHOOT_WORDS` words past its limit when it ends. What the
/// process's two stacks grow above their height here is charged as well, after each stretch of steps
/// (`mt_process::Attempt::charge_stacks`). Since
/// it does not ask at each allocation, whose block has ended has to be seen in time: the sender's `ensure:` block asks
/// for that ([`prim_transaction_limits_read`]), and until then the meter stands.
///
/// Fails into the method body for a count that is not a positive SmallInteger, a block with arguments, and outside
/// a transaction's attempt, which the body signals. `InvalidArgument` before effect for a refused key
/// ([`step_key_refused`]), `TransactionEffectError` inside a family member. Process state, transactional.
pub fn prim_transaction_allocation_limit(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 3 {
        return Ok(PrimResult::Fail);
    }
    let (key, block) = (call.arg(process, 1), call.arg(process, 2));
    let Some(bytes) = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|count| u64::try_from(count).ok())
        .filter(|&count| count > 0)
    else {
        return Ok(PrimResult::Fail);
    };
    if interp.block_arity(heap, block) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    let key = if key == interp.nil { Oop::NULL } else { key };
    if !key.is_null() && step_key_refused(interp, heap, key) {
        return refuse_step_key(interp, heap, process, call, "allocationLimit:key:during:");
    }
    if !in_transaction_attempt(process) {
        return Ok(PrimResult::Fail);
    }
    if in_family_member(process) {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "Transaction allocationLimit:during: inside a member of a transaction-compatible operation: what a member allocates is not counted",
        );
    }
    process.prune_step_records();
    process.count_allocated(heap);
    let taken = process
        .attempt
        .as_deref()
        .map_or(0, |attempt| attempt.words);
    let words = taken.saturating_add(bytes / 8);
    let (step, frame, key) = limited_block(interp, heap, process, call, block, key);
    let stacks = process.stack_bytes();
    if let (Some(frame), Some(attempt)) = (frame, process.attempt.as_deref_mut()) {
        attempt.push_meter(mt_process::StepMeter::of_words(frame, words, key, stacks));
    }
    Ok(PrimResult::Control(switched(step)))
}

/// `Transaction class >> privateLimitsRead` (`transactionLimitsRead`; ADR-019 B.12's amendment "a limit on what a run
/// allocates"): drops the limits of words whose blocks have ended (`Process::end_word_meters`) and answers `nil`
/// through `Step::ModeSwitch`, so that the limits in force are read again. An attempt that has passed one of those it
/// drops ends here. The `ensure:` block of `allocationLimit:key:during:` sends it on every way out. It lifts
/// nothing from a block that still runs, so whoever sends it gains nothing. Process state, transactional.
pub fn prim_transaction_limits_read(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 0 {
        return Ok(PrimResult::Fail);
    }
    let nil = interp.nil;
    if !in_transaction_attempt(process) {
        return Ok(PrimResult::Return(nil));
    }
    process.count_allocated(heap);
    if process.end_word_meters() {
        return Ok(PrimResult::Control(
            interp.abort_allocation_limit(heap, process),
        ));
    }
    Ok(answer_switched(process, call, nil))
}

/// Evaluates `block` in place of the send `call`, as a flattened `atomic:` does (B.2): the block's activation
/// replaces the send's receiver slot, and its value answers the send. `key` is rooted across the activation, which may
/// allocate. Answers the step, the activation, unless there is none, and `key`.
fn limited_block(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    block: Oop,
    key: Oop,
) -> (Step, Option<FrameRef>, Oop) {
    let mark = interp.scratch.len();
    interp.scratch.push(key);
    process.stack.truncate(call.base - 1);
    let depth = process.frames.len();
    let step = interp.invoke_block(heap, process, block, &[]);
    let key = interp.scratch[mark];
    interp.scratch.truncate(mark);
    let frame = (process.frames.len() > depth).then(|| process.frame_ref(depth));
    (step, frame, key)
}

/// Whether the attempt of `process` is a family member's.
fn in_family_member(process: &Process) -> bool {
    process
        .attempt
        .as_deref()
        .is_some_and(|attempt| attempt.member.is_some())
}

/// Whether `key` cannot carry a step limit (ADR-019 B.12 as amended again for ADR-T01 H3, T47,
/// TESSERA): a key is a capability, compared by identity, so it must be an object nobody else can
/// name. Refused: an immediate (a SmallInteger, a Character, an immediate Float); `nil`, `true`,
/// `false`; an object of the value branch (a value, completed or not — a Symbol, a String, a
/// number —, which equal values replace); an identity object of runtime-protected or immutable
/// contents (tag 0, a capability the runtime made; tag 1, a literal Array, a stand-in); and a
/// behavior the class table records (a class or a metaclass, named by anyone). The intended key is
/// a fresh `IdentityObject new` its owner never hands out.
pub fn step_key_refused(interp: &Interpreter, heap: &Heap, key: Oop) -> bool {
    !key.is_reference()
        || key == interp.nil
        || key == interp.true_object
        || key == interp.false_object
        || heap.branch(key) == mt_core::Branch::Value
        || heap.tag(key).subdivision_index().is_none()
        || interp.is_recorded_behavior(heap, key)
}

/// Signals `InvalidArgument` before effect for a key [`step_key_refused`] refuses.
fn refuse_step_key(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    selector: &str,
) -> Result<PrimResult, VmError> {
    let message = format!(
        // ADR-019 B.12.
        "Transaction {selector} takes a key nobody else can name: a fresh identity object, never nil, a Boolean, an immediate, a value, a read-only or runtime-protected object or a class"
    );
    interp.signal_from_primitive(
        heap,
        process,
        call,
        global_names::INVALID_ARGUMENT,
        &message,
    )
}

/// Whether `process` runs a transaction's attempt: `Process.txn` set and the record of kind
/// `AttemptKind::Transaction` (never broader Level 0's chain record).
fn in_transaction_attempt(process: &Process) -> bool {
    process.txn.is_some()
        && process
            .attempt
            .as_deref()
            .is_some_and(|attempt| attempt.kind == mt_process::AttemptKind::Transaction)
}

/// Answers `value` and ends the dispatch (`Step::ModeSwitch`), so that `Interpreter::run_for`
/// reads the least limit in force again before the next step (B.12 as amended again for ADR-T01
/// H3, T47: every change of the meters that can lower it does so).
fn answer_switched(process: &mut Process, call: &PrimCall, value: Oop) -> PrimResult {
    process.stack.truncate(call.base - 1);
    process.stack.push(value);
    PrimResult::Control(Step::ModeSwitch)
}

/// `Transaction class >> privatePauseSteps: aKey` (`transactionStepPause`; ADR-019 B.12 as
/// amended again for ADR-T01 H3, T47, TESSERA; slice tessera-hood-stepcharge), the beginning of
/// `Transaction uncounted: aBlock key: aKey`: pauses the live meters carrying `aKey`
/// (`mt_process::Attempt::pause_meters`; the first pause over a meter notes the step count),
/// records the pause with the activation of `uncounted:key:` — the frame on top — and answers a
/// token, that activation's generation, through `Step::ModeSwitch`, so that the clamp is read
/// again. The
/// method's `ensure:` block hands the token to [`prim_transaction_step_resume`]. Answers `nil` and
/// changes nothing outside a transaction's attempt, in a family member (whose record has no
/// meter) and when no live meter carries the key: the body then evaluates the block as it is.
/// Signals `InvalidArgument` before effect for a refused key ([`step_key_refused`]). Process state,
/// transactional.
pub fn prim_transaction_step_pause(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 1 {
        return Ok(PrimResult::Fail);
    }
    let key = call.arg(process, 0);
    if step_key_refused(interp, heap, key) {
        return refuse_step_key(interp, heap, process, call, "uncounted:key:");
    }
    let nil = interp.nil;
    if !in_transaction_attempt(process) {
        return Ok(PrimResult::Return(nil));
    }
    let Some(top) = process.top_index() else {
        return Ok(PrimResult::Return(nil));
    };
    let frame = process.frame_ref(top);
    let Some(token) = i64::try_from(frame.generation)
        .ok()
        .and_then(Oop::small_integer)
    else {
        return Ok(PrimResult::Return(nil));
    };
    process.prune_step_records();
    process.count_allocated(heap);
    let steps = process.steps;
    let paused = process
        .attempt
        .as_deref_mut()
        .is_some_and(|attempt| attempt.pause_meters(key, frame, steps));
    if !paused {
        return Ok(PrimResult::Return(nil));
    }
    Ok(answer_switched(process, call, token))
}

/// `Transaction class >> privateResumeSteps: aToken` (`transactionStepResume`; ADR-019 B.12 as
/// amended again for ADR-T01 H3, T47, TESSERA; slice tessera-hood-stepcharge), the end of
/// `uncounted:key:`, run by its `ensure:` block on every exit: ends the pause whose token is
/// `aToken`, and every pause still in force inside it (`Process::resume_pause`): each meter whose
/// last pause ends counts again from where it stood, its limit moved by the steps the pause took,
/// and the answer `nil` comes through `Step::ModeSwitch`, so that the clamp is read again. A token
/// that names no pause in force — forged, stale, one a handler search ended
/// (`Process::end_pauses_above`) — and `nil` do nothing: the end can only make a meter count
/// again. Never fails for its argument. Process state, transactional.
pub fn prim_transaction_step_resume(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 1 {
        return Ok(PrimResult::Fail);
    }
    let nil = interp.nil;
    process.count_allocated(heap);
    let ended = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|token| u64::try_from(token).ok())
        .is_some_and(|token| process.resume_pause(token));
    if !ended {
        return Ok(PrimResult::Return(nil));
    }
    Ok(answer_switched(process, call, nil))
}

/// `Transaction class >> chargeSteps: aCount key: aKey` (`transactionStepCharge`; ADR-019 B.12 as
/// amended again for ADR-T01 H3, T47, TESSERA; slice tessera-hood-stepcharge): counts `aCount`, a
/// non-negative SmallInteger, as further steps of every live meter carrying `aKey`, paused or
/// not (`mt_process::Attempt::charge_meters`: the limit falls, saturating). When that reaches a
/// meter's limit — the steps taken, or for a paused meter the count it stopped at — the attempt
/// ends at the charge by `Interpreter::abort_step_limit`, as at the limit (reason `#stepLimit`, no
/// handler or cleanup inside run); otherwise it answers `nil` through `Step::ModeSwitch`, so that
/// the lowered limit clamps the next dispatch. Outside a transaction's attempt, or with no live
/// meter carrying the key, it answers `nil` and changes nothing. Fails into the method body for a
/// count that is not a non-negative SmallInteger (`InvalidArgument` there); signals
/// `InvalidArgument` before effect for a refused key ([`step_key_refused`]). Process state,
/// transactional. The way TESSERA's home counts a primitive of TESSERA §1.1.3 by R5.5's column.
pub fn prim_transaction_step_charge(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 2 {
        return Ok(PrimResult::Fail);
    }
    let Some(count) = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|count| u64::try_from(count).ok())
    else {
        return Ok(PrimResult::Fail);
    };
    let key = call.arg(process, 1);
    if step_key_refused(interp, heap, key) {
        return refuse_step_key(interp, heap, process, call, "chargeSteps:key:");
    }
    let nil = interp.nil;
    if !in_transaction_attempt(process) {
        return Ok(PrimResult::Return(nil));
    }
    process.prune_step_records();
    let steps = process.steps;
    let Some(attempt) = process.attempt.as_deref_mut() else {
        return Ok(PrimResult::Return(nil));
    };
    if !attempt.meters.iter().any(|meter| meter.key == key) {
        return Ok(PrimResult::Return(nil));
    }
    if attempt.charge_meters(key, count, steps) {
        return Ok(PrimResult::Control(interp.abort_step_limit(heap, process)));
    }
    Ok(answer_switched(process, call, nil))
}

/// The most bytes that an attempt keeps past its end ([`prim_transaction_keep`]): twice a TESSERA
/// entry's bound. They lie outside the heap, whose limit does not count them.
const KEPT_BYTES: usize = 2 << 20;

/// `Transaction class >> privateKeep: aValue key: aKey` (`transactionKeep`; ADR-019 B.12 as amended for
/// ADR-T01 B.4 and C.8, TESSERA): has the running attempt keep `aValue`, a SmallInteger or a
/// `ByteArray`, in place of what it kept before, past its own end at a step limit
/// (`mt_process::Kept`), and answers `nil`. The value is copied out of the heap: neither the
/// rollback of an `atomicNested:` layer nor the attempt's touches it. Outside a transaction's
/// attempt, with no live meter carrying the key, or while a value is kept under the key of a meter
/// outside that one, nothing is kept. Fails into the method body for
/// another value, or more than `KEPT_BYTES` (`InvalidArgument` there); no memory for the copy ends
/// the attempt as its logs' exhaustion does; signals `InvalidArgument` before effect for a refused
/// key ([`step_key_refused`]). Process state, transactional.
pub fn prim_transaction_keep(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 2 {
        return Ok(PrimResult::Fail);
    }
    let (value, key) = (call.arg(process, 0), call.arg(process, 1));
    let value = if let Some(integer) = value.small_integer_value() {
        mt_process::KeptValue::Integer(integer)
    } else if interp.is_instance_of_well_known(heap, value, well_known_classes::BYTE_ARRAY)
        && heap.is_completed(value)
        && heap.format(value) == mt_core::Format::Bytes
    {
        let bytes = heap.bytes(value);
        if bytes.len() > KEPT_BYTES {
            return Ok(PrimResult::Fail);
        }
        let Ok(copy) = mt_process::KeptValue::of_bytes(bytes) else {
            return Ok(if in_transaction_attempt(process) {
                PrimResult::Control(interp.abort_exhausted(heap, process))
            } else {
                PrimResult::Return(interp.nil)
            });
        };
        copy
    } else {
        return Ok(PrimResult::Fail);
    };
    if step_key_refused(interp, heap, key) {
        return refuse_step_key(interp, heap, process, call, "privateKeep:key:");
    }
    let nil = interp.nil;
    if in_transaction_attempt(process) {
        process.prune_step_records();
        if let Some(attempt) = process.attempt.as_deref_mut() {
            // The key of the outermost live meter wins: code inside a limit that opens one of its
            // own takes nothing from the holder of the outer key.
            let place = |key: Oop| attempt.meters.iter().position(|meter| meter.key == key);
            let held = attempt.kept.as_ref().and_then(|kept| place(kept.key));
            if place(key).is_some_and(|new| held.is_none_or(|old| new <= old)) {
                attempt.kept = Some(mt_process::Kept { key, value });
            }
        }
    }
    Ok(PrimResult::Return(nil))
}

/// `Transaction class >> privateKeptKey: aKey` (`transactionKept`; ADR-019 B.12 as amended for
/// ADR-T01 B.4 and C.8, TESSERA): what `privateKeep:key:` kept under this key — in the running
/// attempt, as often as it is asked; outside one, by the last attempt of the process that a step
/// limit ended, once, and for a key made outside it —, a SmallInteger or a new `ByteArray`, or
/// `nil`. A read with another key answers `nil` and leaves the value. No memory for the copy that
/// a read inside the attempt takes ends the attempt, as in [`prim_transaction_keep`]. Signals
/// `InvalidArgument` for a refused key. Process state, transactional.
pub fn prim_transaction_kept(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    if call.arity != 1 {
        return Ok(PrimResult::Fail);
    }
    let key = call.arg(process, 0);
    if step_key_refused(interp, heap, key) {
        return refuse_step_key(interp, heap, process, call, "privateKeptKey:");
    }
    let value = if in_transaction_attempt(process) {
        let kept = process
            .attempt
            .as_deref()
            .and_then(|attempt| attempt.kept.as_ref())
            .filter(|kept| kept.key == key);
        match kept.map(|kept| kept.value.try_copy()).transpose() {
            Ok(value) => value,
            Err(_) => return Ok(PrimResult::Control(interp.abort_exhausted(heap, process))),
        }
    } else if process.kept.as_deref().is_some_and(|kept| kept.key == key) {
        process.kept.take().map(|kept| kept.value)
    } else {
        None
    };
    let answer = match value {
        None => interp.nil,
        Some(mt_process::KeptValue::Integer(integer)) => {
            Oop::small_integer(integer).unwrap_or(interp.nil)
        }
        Some(mt_process::KeptValue::Bytes(bytes)) => {
            interp.new_byte_value(heap, process, well_known_classes::BYTE_ARRAY, &bytes)?
        }
    };
    Ok(PrimResult::Return(answer))
}

/// `Transaction class >> afterCommit: aBlock` outside an attempt (ADR-019 H.4; §30.3; WS-T1.3):
/// fails into the method body, which checks that `aBlock` is a block of no argument
/// (`InvalidArgument` otherwise) and evaluates it at once, so that library code needs no test.
/// The registration inside an attempt is [`prim_after_commit_in_attempt`], the row's
/// `fun_in_attempt` (C.1). During a write-once rule outside a transaction it evaluates the block
/// itself, free of the rule's restriction (`Interpreter::defer_in_rule`; §4.9.5).
pub fn prim_after_commit(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    interp
        .defer_in_rule(heap, process, call)
        .unwrap_or(Ok(PrimResult::Fail))
}

/// `Transaction class >> afterCommit: aBlock` inside an attempt (ADR-019 H.4; §30.3; WS-T1.3):
/// registers `aBlock`, a block of no argument, as tentative state of the attempt
/// (`Attempt.after_commit`, traced with the record) and answers `nil` — no answer inside the
/// attempt, §30.3's "return values". The commit runs the registrations in registration order in
/// the committing process, after the commit point and before `atomic:` answers
/// (`AtomicPhase::Committed`); a retry or an abort drops them with the record, so a block runs
/// once, for the attempt that committed. Anything but a block of no argument fails into the body
/// (`InvalidArgument`).
pub fn prim_after_commit_in_attempt(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let block = call.arg(process, 0);
    if call.arity != 1 || interp.block_arity(heap, block) != Some(0) {
        return Ok(PrimResult::Fail);
    }
    let Some(attempt) = process.attempt.as_deref_mut() else {
        // A step whose `Process.txn` a test set without a record: no attempt to defer to, so
        // the body evaluates the block at once, as outside.
        return Ok(PrimResult::Fail);
    };
    attempt.after_commit.push(block);
    Ok(PrimResult::Return(interp.nil))
}

/// How many records `RuntimeDiagnostics attempts` answers at most (ADR-019 N): the oldest ones.
/// `RuntimeDiagnostics attempts: aLimit` asks for another bound, at most this one.
pub const ATTEMPTS_LIMIT: usize = 1024;

/// The elements of one `RuntimeDiagnostics attempts` record of a transaction (ADR-019 N, ADR-020
/// N.1): ADR-019's eight, then the transaction-local grants, the layers and the six of a family
/// member, then the family the attempt is the parent of.
pub const ATTEMPT_FIELDS: usize = 17;

/// The elements of a Level 0 attempt's `RuntimeDiagnostics attempts` record (ADR-022 N.1; slice
/// WS-L1.2): a transaction's seventeen, with a transaction's meaning, then the attempt's kind
/// (`#level0`), its method's class name, its selector and its slot — appended, so that every
/// reader of the seventeen reads a Level 0 record as well (the web tools' generic rendering shows
/// the four as `field18` to `field21` until slice WS-E9.2 names them).
pub const LEVEL0_ATTEMPT_FIELDS: usize = ATTEMPT_FIELDS + 4;

/// One live speculative attempt of restricted Level 0 as `attemptsSnapshot` lists it (ADR-022
/// N.1, N.3; slice WS-L1.2): read from its owner's `Process.level0` — the table taken under the
/// process's slot lock (or the calling process's own), its slots read from their words and issue
/// records afterwards —, never from a shell's stack. Counts, names and pids only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level0Row {
    /// The owner's pid: a shell runs under it (C.2).
    pub pid: u64,
    /// The attempt's id, from the world's counter the transactions' ages come from: what orders
    /// it among the transactions' records.
    pub age: u64,
    /// `issued` (a preempted or held attempt too), `running`, `done` or `dropped`
    /// (`Level0State::name`).
    pub state: &'static str,
    /// The method the candidate send resolved to (its class and selector are listed).
    pub method: Oop,
    /// The slot of the owner's table.
    pub slot: u8,
}

/// The live speculative attempts of the table `table` of process `pid`, oldest last (ADR-022
/// N.1): every slot neither `Free` nor `Resolved`.
fn level0_rows(pid: u64, table: &mt_process::Level0Table, out: &mut Vec<Level0Row>) {
    for slot in 0..mt_process::LEVEL0_SLOTS as u8 {
        let state = table.state(slot);
        if !state.is_live() {
            continue;
        }
        let (age, method) = table.with_issue(slot, |issue| (issue.attempt, issue.method));
        out.push(Level0Row {
            pid,
            age,
            state: state.name(),
            method,
            slot,
        });
    }
}

/// A record `attemptsSnapshot` lists: a transaction's or a Level 0 attempt's.
enum Listed {
    Transaction(AttemptRow),
    Level0(Level0Row),
}

impl Listed {
    fn key(&self) -> (u64, u64) {
        match self {
            Listed::Transaction(row) => (row.age, row.pid),
            Listed::Level0(row) => (row.age, row.pid),
        }
    }

    fn pid(&self) -> u64 {
        self.key().1
    }
}

/// The elements of a family entry (ADR-020 N.1): N.1's nine, then the positions not started and
/// whether the transaction is doomed.
pub const FAMILY_FIELDS: usize = 11;

/// The state of a family member as `attemptsSnapshot` reports it (ADR-020 N.1; slice WS-E7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberState {
    /// Its callback runs — or waits on anything but its turn —, its outcome not complete yet.
    Running,
    /// Its candidate outcome is complete: held at `#childCompleted`, or handed in and waiting on
    /// `#turn` for its establishment — provisional until established (§20.12.1, F.7).
    Complete,
    /// A running candidate waiting for its turn before a nested admission or an access that a
    /// preceding position's grant decides (M6b, J.3; `WaitReason::Turn` before its outcome), or
    /// to re-execute as the head after its witness log passed its bound (F.6; slice WS-F4.2).
    AwaitingTurn,
    /// Its contribution was discarded at its establishment, or its own read went stale: it
    /// re-executes from its entry state (E.1–E.2).
    Reexecuting,
    /// Its transaction is doomed: it discards what it still holds and settles abandoned (E.3).
    /// Beyond N.1's four states (slice WS-E7.1).
    Abandoning,
}

impl MemberState {
    /// The Symbol's name: `running`, `complete`, `awaitingTurn`, `reexecuting`, `abandoning`.
    pub fn name(self) -> &'static str {
        match self {
            MemberState::Running => "running",
            MemberState::Complete => "complete",
            MemberState::AwaitingTurn => "awaitingTurn",
            MemberState::Reexecuting => "reexecuting",
            MemberState::Abandoning => "abandoning",
        }
    }
}

/// The name of a candidate outcome's kind (ADR-020 N.1, D.4).
fn outcome_name(outcome: MemberOutcome) -> &'static str {
    match outcome {
        MemberOutcome::Succeeded => "succeeded",
        MemberOutcome::Failed => "failed",
        MemberOutcome::Cancelled => "cancelled",
        MemberOutcome::Exhausted => "exhausted",
    }
}

/// The name of a member's mode (ADR-020 N.1, C.3).
fn mode_name(mode: MemberMode) -> &'static str {
    match mode {
        MemberMode::Head => "head",
        MemberMode::Candidate => "candidate",
    }
}

/// A family member's part of its `attemptsSnapshot` record (ADR-020 N.1): counts and pids only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemberRow {
    /// The parent's pid: the process whose attempt admitted the operation, its owner.
    pub parent: u64,
    /// The member's position in the operation's logical order, 0 for the first (ADR-020's C0).
    pub position: u32,
    /// Head or candidate.
    pub mode: MemberMode,
    /// Its state.
    pub state: MemberState,
    /// A complete member's candidate outcome kind; `None` otherwise, and while the owner
    /// establishes it.
    pub outcome: Option<MemberOutcome>,
    /// Its re-executions so far.
    pub reexecutions: u32,
}

/// One family as the record of its parent's attempt carries it (ADR-020 N.1): counts and pids
/// only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyRow {
    /// The owner's pid: the parent's.
    pub owner: u64,
    /// The operation's positions.
    pub positions: u32,
    /// The frontier: the positions established so far.
    pub frontier: u32,
    /// Established successes.
    pub succeeded: u32,
    /// Established failures.
    pub failed: u32,
    /// Established cancellations.
    pub cancelled: u32,
    /// Invalid contributions the owner discarded.
    pub invalidations: u32,
    /// Re-executions of its members.
    pub reexecutions: u32,
    /// The window (J.2): how many positions past the frontier may run; 0 in M6a.
    pub window: u32,
    /// Positions not started.
    pub unstarted: u32,
    /// Whether the transaction is doomed (E.3).
    pub doomed: bool,
}

/// One live transaction of a process as `attemptsSnapshot` reports it (ADR-019 N, ADR-020 N.1;
/// §31): counts and pids, never contents, locations or versions — the age orders the rows and is
/// not answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttemptRow {
    /// The process's pid.
    pub pid: u64,
    /// The `Process` object's `NAME` slot, or `nil`.
    pub name: Oop,
    /// The transaction's age (A.1): the first attempt's id; smaller is older. A member's is its
    /// transaction's.
    pub age: u64,
    /// The attempts before the running one, or, at a retry point, before the next one.
    pub retries: u32,
    /// `running`, `parked`, `committing` or `retrying`.
    pub state: &'static str,
    /// The logical kind of the process's wait while it is parked (`WaitReason::kind`).
    pub wait: Option<&'static str>,
    /// Read-set entries (D.3).
    pub reads: usize,
    /// Redo entries (D.4).
    pub redo: usize,
    /// Undo entries (C.2, C.3).
    pub undo: usize,
    /// The transaction-local grants the process holds (ADR-019 N's "from M6", ADR-020 N.1, I.8):
    /// the live leases of class `TransactionLocal`, active or returning, whose holder it is — a
    /// member's per-position grants; for a family's parent, the operation's own.
    pub grants: usize,
    /// The depth of the open `atomicNested:` layers (ADR-020 N.1, B.2).
    pub layers: usize,
    /// A family member's part (N.1); `None` for an outer attempt.
    pub member: Option<MemberRow>,
    /// The family the attempt is the parent of (N.1), whose members' records name this pid as
    /// their parent: the tree of the provisional-attempts view (N.2); `None` outside one.
    pub family: Option<FamilyRow>,
}

impl AttemptRow {
    /// A row of `pid` with nothing counted yet.
    fn of(pid: u64, age: u64, retries: u32, state: &'static str) -> AttemptRow {
        AttemptRow {
            pid,
            name: Oop::NULL,
            age,
            retries,
            state,
            wait: None,
            reads: 0,
            redo: 0,
            undo: 0,
            grants: 0,
            layers: 0,
            member: None,
            family: None,
        }
    }
}

/// The transaction `process` runs, if any (ADR-019 N), for a process in its slot whose scheduling
/// state is `waiting` or not: inside an attempt — `committing` while its boundary frame exits
/// with a transfer that commits (a hold at `#atomicBeforeCommit`), `parked` while it waits, else
/// `running` — or at its retry point between two attempts (`retrying`: the boundary frame on top
/// in its `Retry` phase, which carries the transaction's age and its retries; no record, so no
/// log). `None` outside a transaction, the `afterCommit:` blocks and the holds after a commit or
/// a rollback included — and for a family member whose record is handed in, which only the
/// snapshot lists (from its family's slot, ADR-020 N.1). The row's member and family parts are the
/// snapshot's to fill.
pub fn attempt_row(process: &Process, waiting: bool) -> Option<AttemptRow> {
    let wait = if waiting {
        process.wait_edge.map(WaitReason::kind)
    } else {
        None
    };
    // ADR-028 B.6 (slice WS-L2.1): broader Level 0's chain record is no transaction's attempt —
    // its slots are listed as Level 0 attempts.
    if let Some(attempt) = process.attempt.as_deref()
        && attempt.kind != mt_process::AttemptKind::Level0Chain
    {
        let committing = process.live_index(attempt.boundary).is_some_and(|index| {
            match process.frames[index].kind {
                FrameKind::Native(NativeKind::AtomicBoundary {
                    phase: AtomicPhase::Exit { transfer },
                }) => !matches!(transfer, ExitTransfer::Pending(pending) if pending.abandons()),
                _ => false,
            }
        });
        let state = if committing {
            "committing"
        } else if waiting {
            "parked"
        } else {
            "running"
        };
        return Some(AttemptRow {
            wait,
            reads: attempt.reads.len(),
            redo: attempt.redo.len(),
            undo: attempt.undo.len(),
            layers: attempt.layers.len(),
            ..AttemptRow::of(process.pid, attempt.age.0, attempt.retries, state)
        });
    }
    match process.frames.last().map(|frame| frame.kind) {
        Some(FrameKind::Native(NativeKind::AtomicBoundary {
            phase: AtomicPhase::Retry { age, retries, .. },
        })) => Some(AttemptRow {
            wait,
            ..AttemptRow::of(process.pid, age.0, retries, "retrying")
        }),
        _ => None,
    }
}

/// A family member's `ChildBoundary` frame (ADR-020 B.3, N.1): its phase, and whether the frame
/// is still the member's abort boundary — its outcome not complete yet. The record's boundary
/// while the member has its record; once it is handed in, the frame itself, on top. `None` for
/// every other process.
fn member_phase(process: &Process) -> Option<(ChildPhase, bool)> {
    let index = match process.attempt.as_deref() {
        Some(attempt) => {
            attempt.member.as_ref()?;
            process.live_index(attempt.boundary)?
        }
        None => {
            process.invocation?;
            process.frames.len().checked_sub(1)?
        }
    };
    match process.frames[index].kind {
        FrameKind::Native(NativeKind::ChildBoundary { phase }) => {
            Some((phase, process.frames[index].marker == Marker::AbortBoundary))
        }
        _ => None,
    }
}

/// The phase of a family member that keeps its place among the attempts without a record (ADR-020
/// N.1): handed in and waiting for its establishment, re-executing, waiting for its turn to restart
/// as the head after its witness log passed its bound (F.6; slice WS-F4.2), or abandoning its
/// doomed transaction — not settling. `None` for a process with a record and every other one.
fn member_without_record(process: &Process) -> Option<ChildPhase> {
    if process.attempt.is_some() {
        return None;
    }
    match member_phase(process)? {
        (
            phase @ (ChildPhase::Awaiting
            | ChildPhase::Reexecute
            | ChildPhase::Restart
            | ChildPhase::Abandoning { .. }),
            _,
        ) => Some(phase),
        _ => None,
    }
}

/// Whether `process` runs a transaction — inside an attempt or at its retry point, or as a family
/// member whose candidate outcome waits for its establishment, which re-executes or which
/// abandons — as `RuntimeDiagnostics processes` marks it (ADR-019 N) and `attempts` lists it
/// (ADR-020 N.1). A member whose outcome has just been established is marked until it settles,
/// a step later, and no longer listed.
pub fn in_transaction(process: &Process) -> bool {
    attempt_row(process, false).is_some() || member_without_record(process).is_some()
}

/// What the snapshot reads of a family member in its slot (ADR-020 N.1).
struct MemberProbe {
    /// Its family through its record's link; `None` once the record is handed in, when the
    /// world's family map answers it by `scope`.
    family: Option<Arc<TxFamily>>,
    /// The operation it is an invocation of.
    scope: Option<mt_core::ScopeIdx>,
    /// Its position.
    position: u32,
    /// Its record's mode, if it has its record.
    mode: Option<MemberMode>,
    /// Its boundary's phase.
    phase: ChildPhase,
    /// Whether its boundary is still its abort boundary (its outcome not complete).
    open: bool,
    /// Whether it has its record.
    record: bool,
    /// Whether it waits for its turn (`#turn`).
    turn: bool,
}

/// What the snapshot reads of one process in its slot (ADR-019 N, ADR-020 N.1): its row, and the
/// families it reaches — its own as a member, the one whose parent it is — as `Arc`s, read under
/// their own locks afterwards, never under the scheduler's slot lock. Allocation-free.
struct Probe {
    row: AttemptRow,
    member: Option<MemberProbe>,
    operation: Option<Arc<TxFamily>>,
}

/// The probe of `process` (see [`Probe`]); `None` when it runs no transaction.
fn probe(process: &Process, waiting: bool) -> Option<Probe> {
    let turn = waiting && matches!(process.wait_edge, Some(WaitReason::Turn(_)));
    if let Some(row) = attempt_row(process, waiting) {
        let attempt = process.attempt.as_deref();
        let member = attempt
            .and_then(|attempt| attempt.member.as_ref())
            .map(|link| {
                let (phase, open) = member_phase(process).unwrap_or((ChildPhase::Body, true));
                MemberProbe {
                    family: Some(Arc::clone(&link.family)),
                    scope: None,
                    position: link.position,
                    mode: Some(link.mode),
                    phase,
                    open,
                    record: true,
                    turn,
                }
            });
        return Some(Probe {
            row,
            member,
            operation: attempt.and_then(|attempt| attempt.operation.clone()),
        });
    }
    let phase = member_without_record(process)?;
    let (scope, position) = process.invocation?;
    let wait = if waiting {
        process.wait_edge.map(WaitReason::kind)
    } else {
        None
    };
    Some(Probe {
        row: AttemptRow {
            wait,
            ..AttemptRow::of(
                process.pid,
                0,
                0,
                if waiting { "parked" } else { "running" },
            )
        },
        member: Some(MemberProbe {
            family: None,
            scope: Some(scope),
            position,
            mode: None,
            phase,
            open: false,
            record: false,
            turn,
        }),
        operation: None,
    })
}

/// The bytes of a process's name that a diagnostic record answers as a copy of its own
/// (ADR-019 N, ADR-020 N.1; slice WS-E7.1): a `String`, copied wherever it lies and whatever it
/// holds, so that no answer reaches into the state of another execution. `Process >> name:` stores
/// a completed copy outside every attempt, but a diagnosis does not rest on that: where the bytes
/// are no UTF-8, which no completed String holds (§1.8), the copy has U+FFFD in their place. `None`
/// for anything else — an actor's `Symbol`, `nil` —, answered as it is. `RuntimeDiagnostics
/// processes` reads its names through it too.
pub(crate) fn diagnostic_name_copy(
    interp: &Interpreter,
    heap: &Heap,
    name: Oop,
) -> Option<Vec<u8>> {
    (name.is_reference()
        && interp.is_instance_of_well_known(heap, name, well_known_classes::STRING))
    .then(|| {
        String::from_utf8_lossy(heap.bytes(name))
            .into_owned()
            .into_bytes()
    })
}

/// The candidate outcome a member's exit transfer completes with (ADR-020 D.1, F.1, F.3).
fn outcome_of(transfer: ExitTransfer) -> Option<MemberOutcome> {
    match transfer {
        ExitTransfer::Normal => Some(MemberOutcome::Succeeded),
        ExitTransfer::Pending(Pending::Terminate(Termination::Unhandled(_))) => {
            Some(MemberOutcome::Failed)
        }
        ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled)) => {
            Some(MemberOutcome::Cancelled)
        }
        ExitTransfer::Pending(_) => None,
    }
}

/// The entry of `family` in its parent's record (ADR-020 N.1): its slots counted under the slot
/// lock, the rest read from atomics.
fn family_row(family: &TxFamily) -> FamilyRow {
    let census = family.census();
    FamilyRow {
        owner: family.parent.0,
        positions: family.positions,
        frontier: family.frontier.load(Ordering::Acquire),
        succeeded: census.succeeded,
        failed: census.failed,
        cancelled: census.cancelled,
        invalidations: family.invalidations.load(Ordering::Relaxed),
        reexecutions: family.total_reexecutions(),
        window: family.window,
        unstarted: census.unstarted,
        doomed: family.root.is_doomed(),
    }
}

impl Interpreter {
    /// The row of a probe (ADR-020 N.1): a member's part from its record and its family's slot —
    /// read under the slot lock —, its parent's family entry; `None` for a member whose outcome
    /// is established (it settles) or whose family is gone.
    fn resolve_probe(&self, probe: Probe) -> Option<AttemptRow> {
        let Probe {
            mut row,
            member,
            operation,
        } = probe;
        if let Some(member) = member {
            let family = member
                .family
                .or_else(|| member.scope.and_then(|scope| self.world.family(scope)))?;
            let (state, outcome, mode) = if member.record {
                let mode = member.mode.unwrap_or(MemberMode::Head);
                match member.phase {
                    ChildPhase::Exit { transfer } if !member.open => {
                        (MemberState::Complete, outcome_of(transfer), mode)
                    }
                    ChildPhase::Reexecute => (MemberState::Reexecuting, None, mode),
                    ChildPhase::Abandoning { .. } => (MemberState::Abandoning, None, mode),
                    _ if member.turn => (MemberState::AwaitingTurn, None, mode),
                    _ => (MemberState::Running, None, mode),
                }
            } else {
                row.age = family.root.age.0;
                match (member.phase, family.slot_view(member.position)) {
                    (
                        ChildPhase::Abandoning { .. },
                        Some(
                            SlotView::Running { mode }
                            | SlotView::Complete { mode, .. }
                            | SlotView::Reexecute { mode },
                        ),
                    ) => (MemberState::Abandoning, None, mode),
                    (ChildPhase::Abandoning { .. }, _) => {
                        (MemberState::Abandoning, None, MemberMode::Head)
                    }
                    (
                        ChildPhase::Awaiting,
                        Some(SlotView::Complete {
                            mode,
                            outcome,
                            reads,
                            redo,
                            undo,
                            layers,
                        }),
                    ) => {
                        row.reads = reads;
                        row.redo = redo;
                        row.undo = undo;
                        row.layers = layers;
                        (MemberState::Complete, Some(outcome), mode)
                    }
                    // The owner has taken the contribution and establishes it right now (the
                    // parallel executor): complete, its kind no longer in the slot.
                    (ChildPhase::Awaiting, Some(SlotView::Running { mode })) => {
                        (MemberState::Complete, None, mode)
                    }
                    (
                        ChildPhase::Awaiting | ChildPhase::Reexecute,
                        Some(SlotView::Reexecute { mode } | SlotView::Running { mode }),
                    ) => (MemberState::Reexecuting, None, mode),
                    // F.6, J.3 (slice WS-F4.2): a candidate discarded for its exhausted witness
                    // log, waiting for its turn to re-execute as the head.
                    (ChildPhase::Restart, Some(SlotView::Running { mode })) => {
                        (MemberState::AwaitingTurn, None, mode)
                    }
                    _ => return None,
                }
            };
            row.member = Some(MemberRow {
                parent: family.parent.0,
                position: member.position,
                mode,
                state,
                outcome,
                reexecutions: family.reexecutions_of(member.position),
            });
        }
        if let Some(family) = operation {
            row.family = Some(family_row(&family));
        }
        Some(row)
    }

    /// The holders' pids of the live transaction-local leases, active or returning, sorted
    /// (ADR-020 N.1, I.8): what each row's `grants` counts.
    fn local_grant_holders(&self) -> Vec<u64> {
        let mut holders: Vec<u64> = self
            .ledger
            .live_leases()
            .into_iter()
            .filter(|(_, info)| {
                matches!(info.class, mt_ledger::GrantClass::TransactionLocal(_))
                    && matches!(
                        info.state,
                        mt_ledger::LeaseState::Active | mt_ledger::LeaseState::Returning
                    )
            })
            .map(|(_, info)| info.holder_pid.0)
            .collect();
        holders.sort_unstable();
        holders
    }
}

/// `RuntimeDiagnostics class >> speculationWindow` (ADR-020 J.2, N.1; slice WS-F4.2): the
/// session's speculation window as an Integer — how many positions past a closed-child family's
/// frontier may run ahead as candidates (`--speculation-window`, default
/// [`crate::DEFAULT_SPECULATION_WINDOW`]; 0 is M6a's serial readiness) —, which a family's entry
/// in `attempts` repeats (0 for an operation whose positions a sequential lending chains). An
/// implementation observation (§31), for a test that asserts what a window decides. Diagnostic.
pub fn prim_speculation_window(
    interp: &mut Interpreter,
    _heap: &mut Heap,
    _process: &mut Process,
    _call: &PrimCall,
) -> Result<PrimResult, VmError> {
    Ok(PrimResult::Return(small(i64::from(
        interp.world.speculation_window(),
    ))))
}

/// `RuntimeDiagnostics class >> attempts` and `attempts: aLimit` (`attemptsSnapshot`; ADR-019 N,
/// ADR-020 N.1, ADR-022 N.1, §31; WS-T1.3, WS-E7.1, WS-L1.2): a read-only Array of read-only
/// records `{ pid. name. retries. state. waitKind. reads. redo. undo. grants. layers. parent.
/// position. mode. member. outcome. reexecutions. family }`, one per live transaction of a process
/// the scheduler holds ([`attempt_row`]) — the calling process's own included —, one per family
/// member that has handed its record in and waits for its establishment, re-executes or
/// abandons, and since slice WS-L1.2 one per live speculative attempt of restricted Level 0
/// ([`Level0Row`]) that goes on `{ … family. kind. class. selector. slot }`
/// ([`LEVEL0_ATTEMPT_FIELDS`]), oldest first by the transaction's age or the attempt's id, then by
/// pid — at most [`ATTEMPTS_LIMIT`] records, or `aLimit` (a positive SmallInteger up to that bound;
/// anything else fails into the body). `state` is `#running`,
/// `#parked`, `#committing` or `#retrying`, `waitKind` the kind of a parked process's wait or
/// `nil`, then the sizes of the read set, the redo buffer and the undo log, the transaction-local
/// grants the process holds and the depth of its open `atomicNested:` layers. A family member's
/// record names its `parent`'s pid, its `position` (0 for the first), its `mode` (`#head`,
/// `#candidate`), its state as a `member` (`#running`, `#complete`, `#awaitingTurn`,
/// `#reexecuting`, `#abandoning`), a complete member's candidate `outcome` (`#succeeded`,
/// `#failed`, `#cancelled`, `#exhausted`) — provisional until established, when the member settles
/// and leaves the list — and its `reexecutions`; all six `nil` for an outer attempt. The parent of
/// a family carries its entry, a read-only `{ owner. positions. frontier. succeeded. failed.
/// cancelled. invalidations. reexecutions. window. unstarted. doomed }`, `nil` otherwise: the
/// established successes, failures and cancellations so far, the invalid contributions
/// discarded, the members' re-executions, the window, the positions not started and whether the
/// transaction is doomed.
///
/// A Level 0 attempt's record (ADR-022 N.1, N.3; slice WS-L1.2): `pid` and `name` its owner's (a
/// shell runs under its owner's pid, C.2), `retries` 0, `state` `#issued` (a preempted or held
/// attempt too: it waits for a worker or a hold's release), `#running`, `#done` or `#dropped`,
/// `waitKind` `nil`, the counts 0 and the family's six and the family `nil`, then `kind`
/// `#level0`, `class` the name of the method's class as a String (`Foo` or `Foo class`),
/// `selector` the method's selector and `slot` the slot of the owner's table — read from the
/// owner's `Process.level0` under the owner's slot lock (the calling process's own table
/// directly), never from a shell's stack. The calling process's own attempts are resolved before
/// the snapshot runs (a diagnostics barrier, E.1 row 12), so it lists another process's.
///
/// A process another worker runs at the moment of the snapshot (the parallel executor) is out of
/// its slot and not listed: its record is that worker's until the run ends. Counts and pids,
/// never contents, locations or versions; each family is read under its own slot lock or from
/// its atomics, after the scheduler's lock, and nothing is added to a family's hot path.
/// Diagnostic: it runs inside an attempt and is not rolled back (H.2).
pub fn prim_attempts_snapshot(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<PrimResult, VmError> {
    let limit = match call.arity {
        0 => ATTEMPTS_LIMIT,
        1 => match call.arg(process, 0).small_integer_value() {
            Some(n) if n >= 1 && n as usize <= ATTEMPTS_LIMIT => n as usize,
            _ => return Ok(PrimResult::Fail),
        },
        _ => return Ok(PrimResult::Fail),
    };
    let mut probes: Vec<Probe> = probe(process, false).into_iter().collect();
    let mut tables: Vec<(u64, Arc<mt_process::Level0Table>)> = process
        .level0
        .as_ref()
        .map(|table| (process.pid, Arc::clone(table)))
        .into_iter()
        .collect();
    for info in interp.sched.snapshot() {
        if info.pid.0 == process.pid {
            continue;
        }
        let waiting = info.state == mt_sched::SlotState::Waiting;
        if let Some((found, table)) = interp
            .sched
            .with_process(info.pid, |p| (probe(p, waiting), p.level0.clone()))
        {
            probes.extend(found);
            tables.extend(table.map(|table| (info.pid.0, table)));
        }
    }
    // The families under their own locks, the scheduler's released; no `Arc` outlives this.
    let mut rows: Vec<Listed> = probes
        .into_iter()
        .filter_map(|probe| interp.resolve_probe(probe))
        .map(Listed::Transaction)
        .collect();
    // ADR-022 N.1 (slice WS-L1.2): the Level 0 attempts, read from the tables taken above.
    let mut level0 = Vec::new();
    for (pid, table) in &tables {
        level0_rows(*pid, table, &mut level0);
    }
    drop(tables);
    rows.extend(level0.into_iter().map(Listed::Level0));
    rows.sort_by_key(Listed::key);
    rows.truncate(limit);
    if !rows.is_empty() {
        let holders = interp.local_grant_holders();
        for row in &mut rows {
            if let Listed::Transaction(row) = row {
                let first = holders.partition_point(|pid| *pid < row.pid);
                let after = holders.partition_point(|pid| *pid <= row.pid);
                row.grants = after - first;
            }
        }
    }
    // The names, read before anything is allocated: a String's bytes are kept for a copy
    // ([`diagnostic_name_copy`]), anything else is rooted in the scratch holder as it is. A Level
    // 0 attempt's method class name is a copy too, its selector rooted as it is (a Symbol
    // interned outside every attempt).
    let nil = interp.nil;
    let mark = interp.scratch.len();
    let mut copies: Vec<(usize, Vec<u8>)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let pid = row.pid();
        let object = if pid == process.pid {
            process.object
        } else {
            interp
                .sched
                .with_process(mt_core::Pid(pid), |p| p.object)
                .unwrap_or(Oop::NULL)
        };
        let name = if object.is_reference() {
            rt_slot(heap, object, process_object::NAME).unwrap_or(nil)
        } else {
            nil
        };
        match diagnostic_name_copy(interp, heap, name) {
            Some(bytes) => {
                copies.push((i, bytes));
                interp.scratch.push(nil);
            }
            None => interp.scratch.push(name),
        }
    }
    let methods = mark + rows.len();
    let mut classes: Vec<(usize, Vec<u8>)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let selector = match row {
            Listed::Level0(row) if row.method.is_reference() => {
                if let Ok(class) = rt_slot(heap, row.method, mt_bytecode::layout::method::CLASS)
                    && let Ok(name) = crate::compiled_code::behavior_name(interp, heap, class)
                {
                    classes.push((i, name.into_bytes()));
                }
                rt_slot(heap, row.method, mt_bytecode::layout::method::SELECTOR).unwrap_or(nil)
            }
            _ => nil,
        };
        interp.scratch.push(selector);
    }
    let class_names = methods + rows.len();
    interp.scratch.extend(std::iter::repeat_n(nil, rows.len()));
    let built = (|| -> Result<Oop, VmError> {
        for (i, bytes) in &copies {
            let copy = interp.new_byte_value(heap, process, well_known_classes::STRING, bytes)?;
            interp.scratch[mark + i] = copy;
        }
        for (i, bytes) in &classes {
            let copy = interp.new_byte_value(heap, process, well_known_classes::STRING, bytes)?;
            interp.scratch[class_names + i] = copy;
        }
        let outer = interp.new_array(heap, process, rows.len())?;
        interp.scratch.push(outer);
        let outer_slot = class_names + rows.len();
        for (i, listed) in rows.iter().enumerate() {
            let base = interp.scratch.len();
            let record = match listed {
                Listed::Transaction(row) => {
                    transaction_record(interp, heap, process, row, mark + i)?
                }
                Listed::Level0(row) => level0_record(
                    interp,
                    heap,
                    process,
                    row,
                    [mark + i, methods + i, class_names + i],
                )?,
            };
            crate::runtime::rt_set_slot(heap, interp.scratch[outer_slot], i, record)?;
            interp.scratch.truncate(base);
        }
        let outer = interp.scratch[outer_slot];
        heap.set_tag(outer, mt_core::Tag::VALUE);
        Ok(outer)
    })();
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(built?))
}

/// The record of a transaction's row (ADR-019 N, ADR-020 N.1; see [`prim_attempts_snapshot`]),
/// its name rooted at `scratch[name]`: allocated last, after the family entry and the Symbols,
/// each rooted in the scratch holder at a GC point.
fn transaction_record(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    row: &AttemptRow,
    name: usize,
) -> Result<Oop, VmError> {
    let base = interp.scratch.len();
    // The family entry first, numbers and a Boolean stored right after its allocation.
    match &row.family {
        Some(family) => {
            let entry = interp.new_array(heap, process, FAMILY_FIELDS)?;
            let values = [
                small(family.owner as i64),
                small(i64::from(family.positions)),
                small(i64::from(family.frontier)),
                small(i64::from(family.succeeded)),
                small(i64::from(family.failed)),
                small(i64::from(family.cancelled)),
                small(i64::from(family.invalidations)),
                small(i64::from(family.reexecutions)),
                small(i64::from(family.window)),
                small(i64::from(family.unstarted)),
                interp.boolean(family.doomed),
            ];
            for (slot, value) in values.into_iter().enumerate() {
                crate::runtime::rt_set_slot(heap, entry, slot, value)?;
            }
            heap.set_tag(entry, mt_core::Tag::VALUE);
            interp.scratch.push(entry);
        }
        None => interp.scratch.push(interp.nil),
    }
    // The Symbols, each interned at a GC point and rooted in the scratch holder.
    let member = row.member;
    for text in [
        Some(row.state),
        row.wait,
        member.map(|m| mode_name(m.mode)),
        member.map(|m| m.state.name()),
        member.and_then(|m| m.outcome).map(outcome_name),
    ] {
        let symbol = match text {
            Some(text) => interp.intern(heap, process, text.as_bytes())?,
            None => interp.nil,
        };
        interp.scratch.push(symbol);
    }
    let record = interp.new_array(heap, process, ATTEMPT_FIELDS)?;
    // Read afresh: the allocations above are GC points and `nil` moves with the heap.
    let nil = interp.nil;
    let held = |k: usize| interp.scratch[base + k];
    let values = [
        small(row.pid as i64),
        interp.scratch[name],
        small(i64::from(row.retries)),
        held(1),
        held(2),
        small(row.reads as i64),
        small(row.redo as i64),
        small(row.undo as i64),
        small(row.grants as i64),
        small(row.layers as i64),
        member.map_or(nil, |m| small(m.parent as i64)),
        member.map_or(nil, |m| small(i64::from(m.position))),
        held(3),
        held(4),
        held(5),
        member.map_or(nil, |m| small(i64::from(m.reexecutions))),
        held(0),
    ];
    for (slot, value) in values.into_iter().enumerate() {
        crate::runtime::rt_set_slot(heap, record, slot, value)?;
    }
    heap.set_tag(record, mt_core::Tag::VALUE);
    Ok(record)
}

/// The record of a Level 0 attempt's row (ADR-022 N.1; slice WS-L1.2; see
/// [`prim_attempts_snapshot`]): its owner's name, its method's selector and class name rooted at
/// `scratch[roots[0]]`, `[1]` and `[2]`, its two Symbols interned at GC points before it.
fn level0_record(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    row: &Level0Row,
    roots: [usize; 3],
) -> Result<Oop, VmError> {
    let base = interp.scratch.len();
    for text in [row.state, "level0"] {
        let symbol = interp.intern(heap, process, text.as_bytes())?;
        interp.scratch.push(symbol);
    }
    let record = interp.new_array(heap, process, LEVEL0_ATTEMPT_FIELDS)?;
    let nil = interp.nil;
    let zero = small(0);
    let held = |k: usize| interp.scratch[base + k];
    let values = [
        small(row.pid as i64),
        interp.scratch[roots[0]],
        zero,
        held(0),
        nil,
        zero,
        zero,
        zero,
        zero,
        zero,
        nil,
        nil,
        nil,
        nil,
        nil,
        nil,
        nil,
        held(1),
        interp.scratch[roots[2]],
        interp.scratch[roots[1]],
        small(i64::from(row.slot)),
    ];
    for (slot, value) in values.into_iter().enumerate() {
        crate::runtime::rt_set_slot(heap, record, slot, value)?;
    }
    heap.set_tag(record, mt_core::Tag::VALUE);
    Ok(record)
}

// ---------------------------------------------------------------------------------------------
// The boundary frame (B.5–B.7, L.2–L.4)
// ---------------------------------------------------------------------------------------------

impl Interpreter {
    /// Whether `oop` is an instance of the global class `name` or of one of its subclasses: a
    /// class test over the superclass chain, which runs no application method — `isKindOf:` and
    /// `isResumable` included —, as `Interpreter::is_error` tests for `Error`. `false` when the
    /// image has no such class.
    pub(crate) fn is_kind_of_global(&self, heap: &Heap, oop: Oop, name: &str) -> bool {
        self.class_of(heap, oop)
            .is_ok_and(|class| self.inherits_from(heap, class, name))
    }

    /// L.1's rule at the abort boundary (§18.1): whether `exception`, whose handler search at the
    /// frame `search` reached the boundary frame at `boundary` with no handler inside accepting it,
    /// stays inside the attempt. It does when it is a `Warning` or a `Notification` — an instance
    /// of either or of a subclass, by the class test, since the boundary runs no application
    /// method — and `signal` began the search: its default action then runs at the signal point,
    /// inside the attempt, in the attempt's mode, the transaction going on.
    ///
    /// How the search was begun decides, and not which handlers are running. `signal` forwards
    /// nothing, whoever sends it: a handler of the attempt to the exception that it handles, one
    /// established beyond the boundary, a selection predicate, a cleanup block. `pass` and `outer`
    /// forward: with them a handler inside takes the exception out, as every other exception goes
    /// out. (A handler beyond the boundary that forwards from inside does not come here,
    /// `Interpreter::step_handler_search`; §18.5.)
    ///
    /// One `signal` is no signal of the program: the one by which the abort of an `atomicNested:`
    /// block delivers the reconstruction of what a handler had forwarded out of the block. That
    /// handler is a handler of the attempt around it as well, so its exception crosses this
    /// boundary too ([`delivers_a_crossing`](Self::delivers_a_crossing)).
    ///
    /// The same test decides at the answer plan of a flattened block, whose activation is then
    /// `boundary`: what stays inside is not asked for (§19.12.4).
    pub(crate) fn stays_inside_attempt(
        &self,
        heap: &Heap,
        process: &Process,
        exception: Oop,
        search: usize,
        boundary: usize,
    ) -> bool {
        let signalled = matches!(
            process.frames[search].kind,
            FrameKind::Native(NativeKind::HandlerSearch {
                begun_by: SearchBy::Signal,
                ..
            })
        );
        signalled
            && self.has_quiet_default(heap, exception)
            && !self.delivers_a_crossing(process, exception, search, boundary)
    }

    /// Whether the search at the frame `search` is that of the `signal` which delivers `exception`,
    /// a reconstruction, at the `atomicNested:` send above the boundary frame at `boundary` whose
    /// block it left: the first search for it above the continuation that the delivery pushed. That
    /// is [`NativeKind::Forwarded`] where a handler of the attempt had entered the block and
    /// forwarded the exception out of it, and [`signal_existing`](Self::signal_existing)'s
    /// `AfterFault` where the handler lay in the block; the abort's record of the reconstruction
    /// tells the latter from every other exception that is signalled so.
    ///
    /// Who receives the reconstruction and signals it again begins another search, while the first
    /// is still on the stack or after it: a signal of the attempt.
    fn delivers_a_crossing(
        &self,
        process: &Process,
        exception: Oop,
        search: usize,
        boundary: usize,
    ) -> bool {
        (boundary + 1..search).any(|below| {
            let delivery = match process.frames[below].kind {
                FrameKind::Native(
                    NativeKind::Crossed { exception: of, .. }
                    | NativeKind::Forwarded { exception: of, .. },
                ) => of == exception,
                _ => false,
            };
            delivery && process.goes_on_with(below, search, exception)
        })
    }

    /// The arrival at `#atomicAbortIntercepted` (ADR-019 P, L.1; WS-T1.3): an exception crossing
    /// the abort boundary was intercepted — before any handler, predicate or `ensure:` block of
    /// the receiving domain and before the in-scope unwinding — by the handler search frame on
    /// top, which arrives again when a released hold steps it (the holder's re-arrival passes)
    /// and decides the same, nothing having changed meanwhile. `Some(Step::Parked)` for a hold of
    /// a scheduled process, `None` to go on. A script error is dropped, as a settlement checkpoint
    /// drops one: the exception is crossing already, and an `InvalidSchedule` signalled here
    /// would itself cross and arrive again.
    pub(crate) fn abort_intercepted(&mut self, heap: &Heap, process: &Process) -> Option<Step> {
        let role = self.process_name(heap, process);
        let context = self.frame_context(heap, process);
        match self.sched.reach(
            mt_core::Pid(process.pid),
            "atomicAbortIntercepted",
            role.as_deref(),
            &context,
        ) {
            mt_sched::Reach::Hold(id) if self.sched.slot(mt_core::Pid(process.pid)).is_some() => {
                Some(Step::Parked(WaitReason::Checkpoint(id)))
            }
            _ => None,
        }
    }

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
    /// block is activated; in `Exit`, the commit or the abort; in `Retry`, the retry point and the
    /// next attempt (B.6). The phase and the record together say what is done, so a hold at a
    /// post-effect checkpoint resumes the frame from there (P).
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
            AtomicPhase::Committed { transfer, deferred } => {
                self.step_after_commit(heap, process, index, transfer, deferred)
            }
            AtomicPhase::Retry { .. } => self.step_retry_point(heap, process, index, phase),
        }
    }

    /// The exit of the attempt (B.5, B.7; §18.4, §18.5): the block's value and a non-local return
    /// commit; an exception's crossing, a cancellation, the completion of a handler below and the
    /// choice of a restart below abort.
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
            ExitTransfer::Pending(
                pending @ (Pending::Terminate(Termination::Unhandled(_)) | Pending::Forward { .. }),
            ) => self.abort_crossing(heap, process, index, pending),
            ExitTransfer::Pending(pending) if pending.abandons() => {
                self.abort_transfer(heap, process, index)
            }
            _ => self.commit_exit(heap, process, index, transfer),
        }
    }

    /// B.5: the block's return, or a non-local return to a home below the boundary, commits before
    /// the transfer becomes visible (§18.4).
    fn commit_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) -> Step {
        if let Some(attempt) = process.attempt.as_deref_mut() {
            // Step 1: the attempt's structured descendants are M6's, none in M5 (ADR-019 G); its
            // transaction-local grants return before anything is locked, so every such grant has
            // ended before the transaction publishes (§4.11.6; F.3, slice WS-A9.3), and the
            // processes waiting for them are woken. A re-arrival after a hold finds none left.
            let age = attempt.age;
            self.return_local_grants(attempt);
            // Step 2: a hold parks before any orec is locked; the re-arrival passes. So does, at the
            // same place, a commit that another transaction's marks hold back (§16.8.2;
            // `crate::progress`): once, and woken it goes on from here.
            let held_back = process.last_wait == Some(WaitReason::Precedence);
            if held_back {
                process.last_wait = None;
            } else {
                if let Some(step) = self.frame_checkpoint(heap, process, "atomicBeforeCommit") {
                    return step;
                }
                if let Some(step) = self.commit_waits(heap, process) {
                    return step;
                }
            }
            // Step 3 (D.5, B.10): a failed commit — a conflict, or code changed since the attempt
            // began — released what it locked and wrote nothing; the attempt retries from the
            // block's start (B.6), the transfer that reached the frame forgotten with it.
            let deferred = match self.commit_attempt(heap, process) {
                Ok(deferred) => {
                    // Slice WS-E11: the session's commits.
                    bump(&self.world.tx_counters().worker(self.worker).commits);
                    self.end_precedence(age);
                    deferred
                }
                Err(ModeFault::Conflict(conflict)) => {
                    return self.retry_attempt_for(heap, process, RetryWait::None, Some(conflict));
                }
                Err(_) => {
                    return Step::Error(VmError::Layout(
                        "a commit met an orec that is no state word or is held by nobody (ADR-019 D.6)",
                    ));
                }
            };
            // H.4: the committed attempt's `afterCommit:` blocks wait on the frame's operand
            // stack — rooted across a hold at `#atomicCommitted` —, above the block's value, the
            // first registered on top.
            process.stack.extend(deferred.iter().rev());
        }
        // Step 4: after the commit, which the record's absence records, so a hold here resumes
        // after it instead of committing again (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicCommitted") {
            return switched(step);
        }
        // Step 5 (H.4): the frame enters its `Committed` phase with the blocks the operand
        // stack holds above the transfer's value, and runs the first; step 6 follows the last.
        let deferred = process
            .stack
            .len()
            .saturating_sub(after_commit_base(process, index, transfer));
        switched(self.step_after_commit(heap, process, index, transfer, deferred as u32))
    }

    /// B.5 steps 5–6 (H.4; §30.3; WS-T1.3): the boundary frame of a committed attempt in its
    /// `Committed` phase, `deferred` of the attempt's `afterCommit:` blocks still waiting on its
    /// operand stack. The value of the block that ran last is dropped; the next block runs, in
    /// registration order, as ordinary code after the commit point — no attempt, the frame no
    /// abort boundary, so an exception it signals is searched below and a failure propagates from
    /// the `atomic:` send with the transaction committed, and a cancellation, an exception or a
    /// non-local return out of it leaves the remaining blocks unrun with the frame —; once none
    /// is left the transfer completes: the block's value answers `atomic:`, or the unwind goes on
    /// below.
    fn step_after_commit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
        deferred: u32,
    ) -> Step {
        let waiting = after_commit_base(process, index, transfer) + deferred as usize;
        process.stack.truncate(waiting);
        if deferred == 0 {
            // Step 6.
            return match transfer {
                ExitTransfer::Normal => {
                    let operand_base = process.frames[index].operand_base();
                    let value = process.stack.get(operand_base).copied().unwrap_or(self.nil);
                    self.return_from_top(heap, process, value)
                }
                ExitTransfer::Pending(pending) => {
                    pop_frame(process);
                    self.unwind(heap, process, pending)
                }
            };
        }
        let Some(block) = process.stack.pop() else {
            return Step::Error(VmError::Layout(
                "a committed AtomicBoundary frame without its afterCommit: blocks (ADR-019 H.4)",
            ));
        };
        process.frames[index].kind = FrameKind::Native(NativeKind::AtomicBoundary {
            phase: AtomicPhase::Committed {
                transfer,
                deferred: deferred - 1,
            },
        });
        self.invoke_block(heap, process, block, &[])
    }

    /// B.7: a cancellation delivered inside the attempt reached the boundary after its in-scope
    /// cleanups ran tentatively: the attempt rolls back and the cancellation goes on below it,
    /// where the outer cleanups and handlers meet the restored state.
    fn abort_cancelled(&mut self, heap: &mut Heap, process: &mut Process, _index: usize) -> Step {
        if let Some(age) = process.attempt.as_deref().map(|attempt| attempt.age) {
            self.rollback_attempt(heap, process);
            self.end_precedence(age);
            // Slice WS-E11: the session's aborts by a cancellation.
            bump(
                &self
                    .world
                    .tx_counters()
                    .worker(self.worker)
                    .aborts_by_cancellation,
            );
        }
        // After the rollback, which the record's absence records (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicRolledBack") {
            return switched(step);
        }
        pop_frame(process);
        switched(self.unwind(heap, process, Pending::Terminate(Termination::Cancelled)))
    }

    /// §18.5 (ADR-040 F.4; slice NF1): the completion of a handler below the boundary, or the choice
    /// of a restart below it, reached it after the in-scope cleanups ran. The attempt it abandons
    /// must have been valid, or the transfer had no justification (§16.7.13): its reads and its code are compared as a commit
    /// compares them, and one that does not hold is retried, the transfer going with it (§16.5). A
    /// valid one rolls back and the transfer goes on below; what it carries was extracted at the
    /// send.
    fn abort_transfer(&mut self, heap: &mut Heap, process: &mut Process, index: usize) -> Step {
        if let Some(attempt) = process.attempt.as_deref() {
            let conflict = if !self.commit_code_epoch(attempt) {
                Some(tm::Conflict::CodeChanged)
            } else if !tm::revalidate(&self.authority, heap, [attempt.reads.entries()]) {
                Some(tm::Conflict::ValidationFailed)
            } else {
                None
            };
            if conflict.is_some() {
                return self.retry_attempt_for(heap, process, RetryWait::None, conflict);
            }
            let age = attempt.age;
            self.rollback_attempt(heap, process);
            self.end_precedence(age);
            // For the fault-injection build alone, as in `nested_transferred` (ADR-040 F.3).
            mt_ledger::set_transferring(process.pid, true);
            bump(
                &self
                    .world
                    .tx_counters()
                    .worker(self.worker)
                    .aborts_by_exception,
            );
        }
        // After the rollback, which the record's absence records (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicRolledBack") {
            return switched(step);
        }
        switched(self.leave_boundary(heap, process, index))
    }

    /// The aborted boundary frame at `index` pops, and the transfer it holds — read afresh: a
    /// collection during a hold moved what it carries — goes on below.
    fn leave_boundary(&mut self, heap: &mut Heap, process: &mut Process, index: usize) -> Step {
        let Some(pending) = boundary_transfer(process, index) else {
            return Step::Error(VmError::Layout("an aborting boundary frame"));
        };
        pop_frame(process);
        self.unwind(heap, process, pending)
    }

    /// L.2–L.4, as round 1 builds them: an exception crossed — its in-scope cleanups have run —;
    /// the export reads it before the rollback, the rollback restores, the boundary frame pops
    /// and the reconstruction is signalled at the `atomic:` send, so handler selection starts
    /// below the boundary (§18.2 steps 4–8) and no outside handler or `ensure:` block ran before
    /// the receiving domain's state was restored (§17.5). Across a hold at `#atomicRolledBack`
    /// the frame's transfer holds the export — the description, or a minimal record as a
    /// SmallInteger — in place of the crossing exception, which the attempt's discard takes away,
    /// and the frame's operand stack the [`Arming`] the export answered (ADR-020 F.5: the
    /// reservation is armed only when it is delivered). A witness exhaustion of the export
    /// (`Export::Exhausted`, F.6) aborts without a retry ([`Interpreter::retry_attempt_for`]).
    /// `crossing` is the transfer that holds the exception: a `Pending::Forward` names the handler
    /// below that forwards it, where the reconstruction's search goes on (§18.5).
    fn abort_crossing(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        crossing: Pending,
    ) -> Step {
        let Some(hooks) = self.tx_hooks else {
            return Step::Error(VmError::Layout(
                "an abort boundary without transaction hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        if let Some(age) = process.attempt.as_deref().map(|attempt| attempt.age) {
            // Step 4: before the rollback, outside the attempt's chunks (L.3, WS-X1.1's body).
            let Some(failed) = crossing.failure() else {
                return Step::Error(VmError::Layout("a crossing without its exception"));
            };
            let export = match (hooks.export)(self, heap, process, failed) {
                Ok(export) => export,
                Err(e) => return Step::Error(e),
            };
            let (held, arming) = match export {
                Export::Description {
                    description,
                    arming,
                } => (description, arming),
                Export::Minimal { minimal, arming } => (small(minimal.pack()), arming),
                Export::Retry(conflict) => {
                    return self.retry_attempt_for(heap, process, RetryWait::None, Some(conflict));
                }
                Export::Exhausted => {
                    return self.retry_attempt_for(
                        heap,
                        process,
                        RetryWait::None,
                        Some(tm::Conflict::Exhausted),
                    );
                }
            };
            let exported = ExitTransfer::Pending(crossing.exported(held));
            self.begin_atomic_exit(process, index, exported);
            keep_arming(process, index, arming);
            // Step 5.
            self.rollback_attempt(heap, process);
            self.end_precedence(age);
            // Slice WS-E11: the session's aborts by a crossing exception.
            bump(
                &self
                    .world
                    .tx_counters()
                    .worker(self.worker)
                    .aborts_by_exception,
            );
        }
        // After the rollback, which the record's absence records (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicRolledBack") {
            return switched(step);
        }
        // The export, read afresh: a collection during a hold moved it.
        let Some((held, forwarder)) = held_crossing(process, index) else {
            return Step::Error(VmError::Layout("an aborting AtomicBoundary frame"));
        };
        let export = self.kept_export(process, index, held);
        // Step 6: the receiving continuation; the mode switched with the rollback.
        pop_frame(process);
        // Steps 7–8, the outer boundary's reservation passed to the hook, which spends it under
        // exhaustion: delivered, it is forgotten here — the next entry takes a new one (ADR-020
        // F.5, ADR-019 L.7).
        let reserved = process.reserved_failure;
        let failure = match (hooks.reconstruct)(self, heap, process, export, reserved) {
            Ok(failure) => failure,
            Err(e) => return Step::Error(e),
        };
        if failure == process.reserved_failure {
            process.reserved_failure = Oop::NULL;
        }
        switched(self.signal_crossed(heap, process, failure, forwarder))
    }

    /// ADR-020 F.6's outer attempt under a witness exhaustion (slice WS-F4.1, with WS-X2.1): its
    /// read set — its layers' included — could not grow at one of its own reads or at a fold, so
    /// it aborts **without retrying**, a retry meeting the same bound: every frame above its
    /// boundary goes without its cleanups, as an internal retry drops them (§16.5), the attempt
    /// rolls back — nothing it did is published —, and its boundary delivers the reservation as a
    /// minimal failure (`#applicationExhaustion`, detail omitted) outside the transaction, signalled
    /// at the `atomic:` send (ADR-019 L.7, §27.6.4). The reservation is `Process.reserved_failure`,
    /// the outer boundary's, allocated outside any attempt at the transaction's entry — the one
    /// F.5 places there; a layer open at the exhaustion goes with the record —, and it is armed at
    /// its delivery as at every boundary (F.5, slice WS-X2.1): no exception crossed, so its tag
    /// and `messageText` are `#ResourceExhausted` and its origin `#error`, F.6's "minimal
    /// `ResourceExhausted` failure". A call outside an attempt is a fatal layout error.
    fn abort_exhausted(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        let Some(hooks) = self.tx_hooks else {
            return Step::Error(VmError::Layout(
                "an abort boundary without transaction hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        let Some((index, age)) = process
            .attempt
            .as_ref()
            .and_then(|attempt| Some((process.live_index(attempt.boundary)?, attempt.age)))
        else {
            return Step::Error(VmError::Layout(
                "a witness exhaustion outside an attempt (ADR-020 F.6)",
            ));
        };
        process.drop_frames_above(index);
        let operand_base = process.frames[index].operand_base();
        process.stack.truncate(operand_base);
        self.rollback_attempt(heap, process);
        self.end_precedence(age);
        // Slice WS-E11: the session's aborts by a witness exhaustion.
        bump(
            &self
                .world
                .tx_counters()
                .worker(self.worker)
                .aborts_by_exhaustion,
        );
        pop_frame(process);
        let minimal = MinimalFailure::new(mt_ledger::Reason::ApplicationExhaustion, process.pid)
            .with_flag(mt_ledger::flags::DETAIL_OMITTED);
        self.deliver_reserved_minimal(heap, process, hooks, minimal, "ResourceExhausted")
    }

    /// The end of an outer attempt whose boundary F.6's abort or B.12's has popped: the
    /// reservation, `Process.reserved_failure`, delivered as `minimal` — armed now, with the tag
    /// Symbol `tag` and the origin `#error` (ADR-020 F.5) — and signalled at the `atomic:` send,
    /// outside the transaction; delivered, it is forgotten, and the next entry takes a new one
    /// (ADR-019 L.7). The Symbols are found, never interned, so the delivery allocates nothing
    /// (`tag` is a class name or a Symbol the corpus names; nil when the image lacks it).
    fn deliver_reserved_minimal(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        hooks: TxHooks,
        minimal: MinimalFailure,
        tag: &str,
    ) -> Step {
        let symbol = |interp: &Interpreter, name: &str| {
            crate::runtime::find_symbol(heap, interp, name).unwrap_or(interp.nil)
        };
        let arming = Arming {
            tag: symbol(self, tag),
            origin: symbol(self, "error"),
        };
        let reserved = process.reserved_failure;
        let export = Export::Minimal { minimal, arming };
        let failure = match (hooks.reconstruct)(self, heap, process, export, reserved) {
            Ok(failure) => failure,
            Err(e) => return Step::Error(e),
        };
        if failure == process.reserved_failure {
            process.reserved_failure = Oop::NULL;
        }
        switched(self.signal_failure(heap, process, failure))
    }

    /// B.12 as amended for ADR-T01 H3 (TESSERA; slice tessera-hood-steplimit): the attempt reached
    /// the step limit in force (`Transaction stepLimit:during:`; `Interpreter::run_for`'s
    /// dispatch, or `Interpreter::step`, found no step left under the innermost live meter). It
    /// ends by F.6's path ([`abort_exhausted`](Self::abort_exhausted)), without a retry, which
    /// would meet the same limit: every frame above its boundary goes without its cleanups —
    /// `ensure:` and `ifCurtailed:` blocks inside do not run, since a cleanup could pass the limit
    /// and all it could do is rolled back; native frames' bounded hooks run —, the attempt rolls
    /// back with its open layers, the boundary pops, and the reservation is delivered at the
    /// `atomic:` send as `MinimalFailure::new(Reason::StepLimit, pid)`, armed with the tag
    /// `#StepLimitExceeded` — a Symbol only, which names no class — and the origin `#error`, so
    /// its reason is `#stepLimit`. Handlers inside never see it. A cancellation that began
    /// inside the attempt wins, as in [`retry_attempt_for`](Self::retry_attempt_for), also where a
    /// failure took its place: the attempt is rolled back and the cancellation goes on below the
    /// boundary. A call outside an outer attempt is a fatal layout error: a member never records a
    /// meter (the primitive refuses).
    pub(crate) fn abort_step_limit(&mut self, heap: &mut Heap, process: &mut Process) -> Step {
        self.abort_at_limit(
            heap,
            process,
            mt_ledger::Reason::StepLimit,
            "StepLimitExceeded",
        )
    }

    /// The end of an attempt that would allocate more than its limit (`Transaction
    /// allocationLimit:during:`; B.12's amendment "a limit on what a run allocates"): that of
    /// [`abort_step_limit`](Self::abort_step_limit) in everything but its reason, `#allocationLimit`, and
    /// its tag, `#AllocationLimitExceeded`. It may come in the middle of a step, whose request the heap
    /// has refused; what the step had begun goes with the frames and the attempt.
    #[cold]
    pub(crate) fn abort_allocation_limit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Step {
        let reason = mt_ledger::Reason::AllocationLimit;
        self.abort_at_limit(heap, process, reason, "AllocationLimitExceeded")
    }

    /// The door of both limits: the attempt ends for `reason`, its failure tagged `tag`.
    fn abort_at_limit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        reason: mt_ledger::Reason,
        tag: &str,
    ) -> Step {
        let Some(hooks) = self.tx_hooks else {
            return Step::Error(VmError::Layout(
                "an abort boundary without transaction hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        let Some((index, age, cancelling)) = process
            .attempt
            .as_ref()
            .filter(|attempt| attempt.member.is_none())
            .and_then(|attempt| {
                let index = process.live_index(attempt.boundary)?;
                Some((index, attempt.age, attempt.cancelling))
            })
        else {
            return Step::Error(VmError::Layout(
                "a limit outside an outer attempt (ADR-019 B.12)",
            ));
        };
        // A run that is ended for what it takes does not leave its process the storage of a deep recursion.
        process.gives_storage_back |= process.has_large_stacks();
        process.drop_frames_above(index);
        let operand_base = process.frames[index].operand_base();
        process.stack.truncate(operand_base);
        if cancelling {
            let cancelled = ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled));
            self.begin_atomic_exit(process, index, cancelled);
            return self.abort_cancelled(heap, process, index);
        }
        // B.12 as amended for ADR-T01 B.4 and C.8: what the key's holder had it keep outlives it.
        // A key made inside the attempt goes with it, and nobody outside could name it.
        let kept = process.attempt.as_mut().and_then(|attempt| {
            let kept = attempt.kept.take()?;
            (!attempt.owns(heap, kept.key)).then_some(kept)
        });
        self.rollback_attempt(heap, process);
        process.kept = kept.map(Box::new);
        self.end_precedence(age);
        pop_frame(process);
        let minimal = MinimalFailure::new(reason, process.pid);
        self.deliver_reserved_minimal(heap, process, hooks, minimal, tag)
    }

    /// B.10's comparison at the commit (§28.3; WS-T1.3): whether the code-modification epoch is
    /// still the one the attempt began under, so that it publishes nothing it computed with code a
    /// change replaced. The site is the commit's own step, just before `Tx::commit` (WS-T1.2) —
    /// `mt_authority::tm`'s contract leaves the comparison to the caller there, where no world
    /// stop, and so no code change, can fall between the comparison and the commit's validation
    /// —, and a `false` answers `Conflict::CodeChanged`, which retries the attempt under the new
    /// code. A commit with an empty redo buffer compares too (D.5: "only B.10's code-epoch
    /// check").
    #[inline]
    pub(crate) fn commit_code_epoch(&self, attempt: &Attempt) -> bool {
        attempt.code_epoch == self.code_epoch()
    }

    /// B.10 (§28.3, §16.3; WS-T1.3): whether code changed since the attempt `process` runs began
    /// — the record's code epoch against the session's, a load of each —, which dooms the
    /// attempt before it runs a new method or reads a rebound constant: `send_in::<InAttempt>`
    /// asks before every lookup (every send, `perform:`, and every send a native frame makes),
    /// `InAttempt`'s backward-jump safepoint before the jump, and its reads of sealed bindings and
    /// of class-side slots before the load (`exec`), and each retries the attempt at once
    /// (`retry_attempt` with `RetryWait::None`) when it answers `true`. A world stop releases a
    /// worker only at a safepoint before an instruction, and an activation already running keeps
    /// the code it began with, so no new code and no rebound constant reaches a doomed attempt
    /// before it retries. `false` without a record.
    ///
    /// **A doomed transaction** (ADR-020 E.3) is not polled here (slice WS-F4.1, a departure from
    /// E.3's "at the places that compare the code epoch"): the load of the root at every send and
    /// backward jump cost M5's attempts 1.5–2 % in `tx_costs`' loops. A member polls the doom — and
    /// a candidate its turn flag — once per quantum instead, at the start of
    /// `Interpreter::run_for`, a safepoint every running process reaches anyway
    /// (`Interpreter::poll_member`; slice WS-F4.2), so that M6b's candidates, which run beside
    /// their heads, stop within a quantum of a doom another process detected.
    #[inline]
    pub(crate) fn code_changed(&self, process: &Process) -> bool {
        process
            .attempt
            .as_deref()
            .is_some_and(|attempt| attempt.code_epoch != self.code_epoch())
    }

    /// §28.3: "The modification discards such an attempt". Where a class's layout has changed since the
    /// attempt of `process` began, the attempt runs no further instruction: asked at the start of
    /// each quantum, for a change comes between two (`Heap::safepoint_between`), or while the process
    /// waits in the host ([`in_host`](Interpreter::in_host), after which the quantum ends). The comparison
    /// at the next send (B.10) would come too late: until there straight-line code reads its own
    /// buffered writes by slot numbers that have moved.
    ///
    /// Only where the body runs, a member's callback the same. A parent whose operation is open meets
    /// the doom of its members in the join; an attempt that exits compares the epoch before it
    /// commits or exports. What is left to do then is the rollback, for which the undo log was
    /// translated (`mt_process::UndoEntry`).
    #[cold]
    fn discard_old_layout(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        let attempt = process.attempt.as_deref()?;
        if attempt.operation.is_some() {
            return None;
        }
        let runs = if attempt.member.is_some() {
            Self::running_boundary(process).is_some()
        } else {
            process.live_index(attempt.boundary).is_some_and(|index| {
                matches!(
                    process.frames[index].kind,
                    FrameKind::Native(NativeKind::AtomicBoundary {
                        phase: AtomicPhase::Body
                    })
                )
            })
        };
        runs.then(|| self.retry_attempt(heap, process, RetryWait::None))
    }

    /// [`discard_old_layout`](Self::discard_old_layout) where it is due.
    #[inline]
    pub(crate) fn poll_layout(&mut self, heap: &mut Heap, process: &mut Process) -> Option<Step> {
        if !self.layout_moved(process) {
            return None;
        }
        self.discard_old_layout(heap, process)
    }

    /// B.5 step 3 (D.5): the attempt commits through TL2 — an empty redo buffer at its last `rv`
    /// sample, with no lock, no tick and no validation; otherwise in this one step, which neither
    /// allocates nor reaches a safepoint, its orecs locked with the transaction's age (older
    /// wins, B.9), the clock ticked, the read set validated, the values written back and the
    /// orecs released at `max(wv, v + 1)` (`Tx::commit`) — B.10's code-epoch comparison first.
    /// Then it is detached and its chunks become committed state, the record is dropped and
    /// `Process.txn` cleared; the quota charges stay, since the allocations they paid for are
    /// committed. Answers the `afterCommit:` blocks the attempt registered, in registration order
    /// (H.4), moved out of the record before it is dropped. A failed commit — a conflict, a code
    /// change, or an orec that is no state word — published nothing and answers the fault with
    /// the record in place, its logs emptied: the caller retries the attempt (B.6) or fails.
    /// Allocation-free.
    fn commit_attempt(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
    ) -> Result<Vec<Oop>, ModeFault> {
        // D.6: the stripe table reached and the commit's scratch reserved before the zone
        // (`Tx::prepare_commit`), so that the commit allocates nothing inside it.
        if let Some(record) = process.attempt.as_deref_mut() {
            tx(record).prepare_commit(&self.authority);
        }
        // D.5 step 1 for shared regions (J.6; §4.15.6: "It must not publish a write using
        // authority that ceased to be valid"): a grant over a shared region accepted since the
        // attempt buffered a write of one of its objects — an exclusive grant to another holder,
        // any read-only grant — suspends that write, and a stripe has no `Granted` state for the
        // lock to meet, so the commit asks the barrier's slow path for each such write first:
        // authority changed under the attempt, which retries and meets the grant at the access
        // (`AccessSuspended`, I.3). Asked in this step, before anything is locked: a grant over a
        // shared region is installed only inside a quiescence round, which no step contains, so
        // the answer holds through the write-back. One atomic load while no shared region lives.
        if let Some(record) = process.attempt.as_deref()
            && !record.redo.is_empty()
            && !mt_authority::shared_writes_admitted(
                &self.authority,
                &process.authority,
                heap,
                record
                    .redo
                    .entries()
                    .iter()
                    .map(|entry| (entry.location, entry.unit().is_some())),
            )
        {
            return Err(ModeFault::Conflict(tm::Conflict::AuthorityChanged));
        }
        let _zone = NoAllocZone::enter();
        let Some(record) = process.attempt.as_deref_mut() else {
            return Ok(Vec::new());
        };
        if !self.commit_code_epoch(record) {
            return Err(ModeFault::Conflict(tm::Conflict::CodeChanged));
        }
        // ADR-020 B.2: every `atomicNested:` layer was merged or discarded at its own boundary,
        // which lies above this one, before the commit.
        debug_assert!(
            record.layers.is_empty(),
            "an outer commit with an open atomicNested: layer"
        );
        tx(record).commit(&self.authority, heap)?;
        let Some(mut attempt) = process.attempt.take() else {
            return Ok(Vec::new());
        };
        // B.12: its limits have ended with their blocks, the heap's with them (`transactionLimitsRead`).
        debug_assert!(!heap.allocation_is_limited(), "a limit beyond its block");
        let deferred = std::mem::take(&mut attempt.after_commit);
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
        process.authority.leave_transaction();
        process.epoch = 0;
        drop(attempt);
        Ok(deferred)
    }

    /// The rollback of a retry, an abort and a fatal end (B.6 step 2, B.7; C.2–C.6), after every
    /// frame above the boundary is gone: the undo log replayed backwards with trusted stores, the
    /// entry checkpoint swapped back in (the `Process` object's name included), the lease quotas
    /// the attempt's allocations charged credited back, the attempt detached and its chunks
    /// discarded, the record dropped with its read set and redo buffer — nothing of them was
    /// published, so no shared location is written — and `Process.txn` cleared. Inside a
    /// `NoAllocZone`: it allocates nothing (§27.6.8), and in debug builds an allocation panics.
    /// The boundary frame stays, no longer a boundary, for the caller to complete the transfer or
    /// the retry.
    pub(crate) fn rollback_attempt(&mut self, heap: &mut Heap, process: &mut Process) {
        self.check_discards(heap);
        let Some(mut attempt) = process.attempt.take() else {
            return;
        };
        // B.12: a limit on what the attempt allocates goes with it. What follows in the same steps is
        // nobody's run — a failure's delivery at the `atomic:` send, a retry's next attempt —, and a
        // refusal there would have no attempt left to end.
        heap.end_allocation_limit();
        let _zone = NoAllocZone::enter();
        // C.2, C.3: backwards, so the oldest contents of a unit logged twice come back last —
        // the open layers' segments included (ADR-020 B.2): the whole log is the attempt's.
        replay_undo(heap, attempt.undo.entries());
        // C.4: the attempt's entry checkpoint; an open layer's, taken later, goes with it.
        attempt.checkpoint.restore_into(process);
        // B.6 step 2 (ADR-019 F.3, slice WS-A9.3): the transaction-local grants return — the
        // executions that used them, the attempt's frames, are gone — waking their waiters,
        // before a reconstruction is signalled or the next attempt begins (§4.11.6, §4.16.5:
        // "rollback restores authority only after discarded executions can no longer use it").
        self.return_local_grants(&mut attempt);
        // ADR-020 H.5 (F-34.3-135; slice WS-A10.2): a member's temporary footprints die with the
        // execution that established them — its re-execution or abandonment.
        self.invalidate_temporaries(&attempt.temporaries);
        // C.6: internal retries and aborts never wear a lease down.
        for (lease, words) in attempt.quota.charges() {
            self.ledger.refund_quota(lease, words);
        }
        // B.8: detached, then discarded: the next collection drops the chunks' objects. A
        // rollback that drops open `atomicNested:` layers without their exits — an internal retry
        // (B.6) or a fatal end (B.7) inside one (ADR-020 B.2, F.5) — detaches their labels,
        // innermost first, before the attempt's, and discards them too; their reservations and
        // spares go with the record, so no root keeps one, while the outer boundary's own
        // (`Process.reserved_failure`) stays.
        let worker = heap.worker();
        for label in attempt
            .layers
            .iter()
            .rev()
            .map(|layer| layer.label)
            .chain(std::iter::once(attempt.id))
        {
            if heap.current_attempt(worker) == Some(label) {
                let _ = heap.end_attempt(worker, label);
            }
        }
        for label in attempt
            .layers
            .iter()
            .rev()
            .map(|layer| layer.label)
            .chain(std::iter::once(attempt.id))
        {
            let discarded = heap.discard_attempt(label);
            debug_assert!(discarded.is_ok(), "the attempt is open on no worker");
        }
        // ADR-020 F.2 (slice WS-X2.1): a member that exported its failure and is rolled back
        // before its hand-in — a fatal end — discards its report label too, closed since the
        // encoding.
        if let Some(report) = attempt.report.take() {
            let discarded = heap.discard_attempt(report);
            debug_assert!(discarded.is_ok(), "the report label is open on no worker");
        }
        if let Some(i) = process.live_index(attempt.boundary) {
            process.frames[i].marker = Marker::None;
        }
        process.txn = None;
        process.authority.leave_transaction();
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
        // ADR-028 B.6 (slice WS-L2.1): broader Level 0's chain record is no transaction's attempt;
        // the settlement's `level0_end` undoes and discards its unreleased segments.
        if process.level0_chain_open() {
            return;
        }
        let Some(boundary) = process.attempt.as_ref().map(|a| a.boundary) else {
            return;
        };
        // ADR-020 E.3, M (slice WS-F4.1): an owner that ends fatally while its family lives dooms
        // the transaction, so that the members stop, discards the contributions handed in, and
        // leaves the family to the world's tracing until the operation's record is freed (D.6).
        self.orphan_family_at_fatal_end(heap, process);
        if let Some(i) = process.live_index(boundary) {
            process.drop_frames_above(i);
            pop_frame(process);
        }
        self.rollback_attempt(heap, process);
    }

    /// Attaches `process`'s attempt, if it runs in one, to this worker (B.8): the executor calls it
    /// when it takes the process, so the attempt's allocations go to its own chunks on whichever
    /// worker runs it. Inside `atomicNested:` layers the attempt's label and then every open
    /// layer's, in order, so the innermost layer's allocations go to its chunks and each label
    /// lies above the one it encloses on the worker's attempt stack (ADR-020 B.2, ADR-019 B.8 as
    /// amended; WS-T3.1); a layer's label reopens with a nested first chunk (A.5). Nothing to do
    /// when the innermost label is the worker's current one already.
    pub(crate) fn attach_attempt(&self, heap: &mut Heap, process: &Process) {
        if let Some(attempt) = &process.attempt {
            let worker = heap.worker();
            // ADR-028 B.2 (slice WS-L2.1): broader Level 0's chain allocates into its innermost
            // segment's label alone — the record's own label holds nothing and an older segment's
            // allocations are done —, so that label alone is open on the worker: its release or
            // recovery then decides one label that no worker has open.
            if attempt.kind == mt_process::AttemptKind::Level0Chain {
                if let Some(layer) = attempt.layers.last()
                    && usize::from(attempt.chain.released) < attempt.layers.len()
                    && heap.current_attempt(worker) != Some(layer.label)
                {
                    heap.begin_nested_attempt(worker, layer.label);
                }
                return;
            }
            let current = heap.current_attempt(worker);
            if current == Some(attempt.innermost_label()) {
                return;
            }
            let labels =
                || std::iter::once(attempt.id).chain(attempt.layers.iter().map(|l| l.label));
            // A label below the innermost one already current (never left so by the executor):
            // only the labels above it are attached.
            let attached = current
                .and_then(|current| labels().position(|label| label == current))
                .map_or(0, |k| k + 1);
            // ADR-020 A.5: a family member's label opens with a member's first chunk (slice
            // WS-F4.1; 32 words since slice WS-A11.2, ADR-021 E.4 d), a layer's with a nested one.
            let member = attempt.member.is_some();
            for (k, label) in labels().enumerate().skip(attached) {
                match (k, member) {
                    (0, false) => heap.begin_attempt(worker, label),
                    (0, true) => heap.begin_member_attempt(worker, label),
                    _ => heap.begin_nested_attempt(worker, label),
                }
            }
        }
    }

    /// Detaches `process`'s attempt, if attached to this worker (B.8): the executor calls it
    /// whenever a run ends — a yield, a park, a settlement — so another process on the worker
    /// never allocates into the attempt's chunks. Inside layers every open layer's label is
    /// detached first, innermost first, then the attempt's (ADR-020 B.2). Allocation-free.
    pub(crate) fn detach_attempt(&self, heap: &mut Heap, process: &Process) {
        if let Some(attempt) = &process.attempt {
            let worker = heap.worker();
            // ADR-028 B.2: the chain's innermost segment's label, the one it attaches.
            if attempt.kind == mt_process::AttemptKind::Level0Chain {
                if let Some(layer) = attempt.layers.last()
                    && heap.current_attempt(worker) == Some(layer.label)
                {
                    let _ = heap.end_attempt(worker, layer.label);
                }
                return;
            }
            for label in attempt
                .layers
                .iter()
                .rev()
                .map(|layer| layer.label)
                .chain(std::iter::once(attempt.id))
            {
                if heap.current_attempt(worker) == Some(label) {
                    let _ = heap.end_attempt(worker, label);
                }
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

    /// The internal retry of an attempt (ADR-019 B.6 steps 1–2; §16.5, §17.1, §17.3): drops every
    /// frame above the boundary without running `ensure:` or `ifCurtailed:` blocks — only the
    /// bounded `RuntimeCleanup` hooks of native frames run: the allocation-domain depth, a mask,
    /// a fault scope — and whatever the boundary's own operand stack holds (a failed commit's
    /// block value), rolls back (`rollback_attempt`: the undo log
    /// replayed, the redo buffer and the read set dropped with the record, the entry checkpoint
    /// restored, the transaction-local grants returned with their waiters woken (F.3, WS-A9.3),
    /// the quota charges credited back, the chunks discarded), and turns the boundary into its
    /// `Retry` phase, which carries the transaction's
    /// age and its count of retries across the retry point. Answers `Step::ModeSwitch` (C.1): the
    /// process runs in no attempt now, and the frame's next steps are the retry point —
    /// `#atomicRetrying`, a cancellation point, the backoff, the `wait` — and the next attempt
    /// (`step_retry_point`).
    ///
    /// The triggers: a failed commit (D.5) and a read whose extension failed (D.3) —
    /// `ModeFault::Conflict`, which the shared primitives hand over directly and the barrier as
    /// `AccessFault::Conflict` through `raise_fault` —, an export whose read could not be made
    /// consistent (`Export::Retry`, L.3); from WS-T1.3 a changed code epoch (B.10), from WS-A9's
    /// in-attempt form a waiting access inside the attempt (I.3, `RetryWait::Grants`: see
    /// [`RetryWaitHook`]), from WS-A9.3 an access or an establishment of the attempt that meets
    /// another attempt's transaction-local grant, or F.3's fairness flag (`RetryWait::Lease`,
    /// `RetryWait::Pending`: `Interpreter::retry_wait_local`). It is
    /// internal conflict recovery, never an application exception, a cancellation or a callback
    /// (§16.5, §4.16.6; F-34.3-090). One conflict does not retry: one met once the process's
    /// cancellation has begun inside the attempt (`Attempt::cancelling`), which a retry would erase
    /// (§17.3), whatever failure has taken its outcome's place — the attempt is rolled back and the
    /// cancellation goes on below the boundary, as B.7 ends a cancelled attempt. A call outside an
    /// attempt is a fatal layout error.
    pub fn retry_attempt(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        wait: RetryWait,
    ) -> Step {
        self.retry_attempt_for(heap, process, wait, None)
    }

    /// [`retry_attempt`](Self::retry_attempt) for the conflict `conflict` the caller met, when it
    /// knows it (ADR-020 E.1–E.3, F.6; slice WS-F4.1):
    ///
    /// - a **family member's** attempt never retries: `Interpreter::member_conflict` re-executes
    ///   it after a read of its own went stale (E.1–E.2), abandons it when its transaction is
    ///   doomed — a stale retained read (`Conflict::Doomed`), a code change, a wait on another
    ///   transaction's or an ordinary grant (I.4) —, and hands an exhaustion in for
    ///   `Conflict::Exhausted` (F.6);
    /// - an outer attempt that meets a **witness exhaustion** (`Conflict::Exhausted`, F.6) aborts
    ///   without retrying — a retry would meet the same bound — and its boundary delivers the
    ///   reservation as a minimal failure outside the transaction (with WS-X2.1, which places it);
    /// - every other conflict retries the attempt as B.6 says.
    pub fn retry_attempt_for(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        wait: RetryWait,
        conflict: Option<tm::Conflict>,
    ) -> Step {
        // ADR-022 C.4, I (slice WS-L1.1): a speculative attempt is never retried — whatever asks
        // for a retry inside one (a moved code epoch) drops it.
        if process.kind.is_shell() {
            let _ = (wait, conflict);
            return self.level0_drop(heap, process, mt_process::DropCause::Epoch);
        }
        // ADR-028 B.5 (slice WS-L2.1): outside a transaction, inside broader Level 0's chain, what
        // asks for a retry — a conflict, a transaction-local grant, a moved epoch met by a
        // primitive's `InAttempt` instantiation — is a barrier: the chain mode's send resolves the
        // chain and issues the send again in the `Level0` mode.
        if process.txn.is_none() && process.level0_chain_open() {
            return self.level0_chain_barrier_in_primitive(heap, process);
        }
        if process
            .attempt
            .as_deref()
            .is_some_and(|attempt| attempt.member.is_some())
        {
            return self.member_conflict(heap, process, wait, conflict);
        }
        if conflict == Some(tm::Conflict::Exhausted) {
            return self.abort_exhausted(heap, process);
        }
        let Some((boundary, age, retries, discards, cancelling)) =
            process.attempt.as_ref().map(|attempt| {
                (
                    attempt.boundary,
                    attempt.age,
                    attempt.retries,
                    Self::discards_so_far(attempt),
                    attempt.cancelling,
                )
            })
        else {
            return Step::Error(VmError::Layout("a retry outside an attempt (ADR-019 B.6)"));
        };
        let Some(index) = process.live_index(boundary) else {
            return Step::Error(VmError::Layout(
                "an attempt whose boundary frame is gone (ADR-019 B.6)",
            ));
        };
        // The process's cancellation began inside the attempt (ADR-020 E.5; slice NF1): a cleanup
        // of it met the conflict, the export of a failure that escaped one, a join that accepted
        // it, or a boundary that carries it outward. The delivered request is no snapshot data, and
        // a retry would erase it (§16.7.2, §17.3: "Retry does not erase independently delivered
        // cancellation"). The attempt is rolled back as B.7 rolls a cancelled attempt back and
        // the cancellation goes on below the boundary; the cleanups it has not run yet were
        // tentative and would run on a view no serialization explains (§16.3), and a failure in
        // the cancellation's place is the discarded attempt's.
        if cancelling {
            process.drop_frames_above(index);
            let operand_base = process.frames[index].operand_base();
            process.stack.truncate(operand_base);
            let cancelled = ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled));
            self.begin_atomic_exit(process, index, cancelled);
            return self.abort_cancelled(heap, process, index);
        }
        // §16.8.2: a conflict's discard counts towards the bound, and its cause is read from the
        // logs before they go (`crate::progress`). So does one in favour of an access that waits
        // for a footprint to be lent (ADR-020 I.5): the order is the runtime's own, and nothing of
        // §16.8.1's table has happened. It has no mark; the token's holder passes such accesses. A
        // discard behind another execution's grant does not count: that is in the table.
        let discards = match wait {
            RetryWait::None if self.authority.precedence().excuses(age) => discards,
            RetryWait::None => {
                self.blame_conflict(heap, process, conflict);
                discards.saturating_add(1)
            }
            RetryWait::Pending { .. } => discards.saturating_add(1),
            RetryWait::Lease { .. } | RetryWait::Grants { .. } => discards,
        };
        // Step 1: no cleanup of the discarded attempt runs (§16.5).
        process.drop_frames_above(index);
        let operand_base = process.frames[index].operand_base();
        process.stack.truncate(operand_base);
        // Step 2.
        self.rollback_attempt(heap, process);
        // Slice WS-E11: the session's retries, a conflict's or a wait's (one count: the retries
        // are their sum).
        let counters = self.world.tx_counters().worker(self.worker);
        bump(if matches!(wait, RetryWait::None) {
            &counters.conflicts
        } else {
            &counters.waits
        });
        // Step 3 begins: the retry point, outside any attempt.
        process.frames[index].kind = FrameKind::Native(NativeKind::AtomicBoundary {
            phase: AtomicPhase::Retry {
                wait,
                age,
                retries: retries.saturating_add(1),
                discards: u8::try_from(discards).unwrap_or(u8::MAX),
                yields: None,
            },
        });
        Step::ModeSwitch
    }

    /// The boundary frame at `index` in its `Retry` `phase` (ADR-019 B.6 step 3, B.9, I.3, P;
    /// §16.5, §8.7, §16.7.2, §17.3), stepped outside any attempt until the next one begins:
    ///
    /// 1. it arrives at `#atomicRetrying` — rolled back, before the backoff and the next attempt
    ///    — once: a hold parks with nothing tentative and nothing locked, and the re-arrival of
    ///    the holder passes;
    /// 2. a pending cancellation is delivered — the retry point is a cancellation point at every
    ///    step, the backoff's and the wait's included —: the frame pops and the cancellation goes
    ///    on below it, at the entry state, so no further attempt starts and none of the
    ///    discarded attempt's cleanups ever runs. External cancellation requests are not snapshot
    ///    data (§16.7.2, §17.3): one recorded before or during the retry is delivered here, unless
    ///    the entry was masked;
    /// 3. it backs off: [`backoff_yields`] yields of the worker, one per step;
    /// 4. it waits when the retry asks (`RetryWait::Grants`, through the [`RetryWaitHook`]
    ///    WS-A9's in-attempt form installs; `RetryWait::Lease` and `RetryWait::Pending`, a
    ///    transaction-local grant's return or a storage's pending external state to clear, through
    ///    `Interpreter::retry_wait_local`, WS-A9.3; `RetryWait::None` waits for nothing);
    /// 5. it asks for the session's token once conflicts have discarded the transaction often
    ///    enough (§16.8.2; [`ask_for_precedence`](Self::ask_for_precedence)), and waits until it has
    ///    it;
    /// 6. it begins the next attempt ([`begin_next_attempt`](Self::begin_next_attempt)).
    fn step_retry_point(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        phase: AtomicPhase,
    ) -> Step {
        let AtomicPhase::Retry {
            wait,
            age,
            retries,
            discards,
            yields,
        } = phase
        else {
            return Step::Error(VmError::Layout("a retrying AtomicBoundary frame"));
        };
        let set = |process: &mut Process, yields: u8| {
            process.frames[index].kind = FrameKind::Native(NativeKind::AtomicBoundary {
                phase: AtomicPhase::Retry {
                    wait,
                    age,
                    retries,
                    discards,
                    yields: Some(yields),
                },
            });
        };
        // 1.
        let yields = match yields {
            Some(left) => left,
            None => {
                if let Some(step) = self.frame_checkpoint(heap, process, "atomicRetrying") {
                    return step;
                }
                let left = backoff_yields(retries);
                set(process, left);
                left
            }
        };
        // 2.
        if process.accept_cancellation() {
            // Slice WS-E11 (RV-E11's finding): the transaction ends here, cancelled.
            bump(
                &self
                    .world
                    .tx_counters()
                    .worker(self.worker)
                    .aborts_by_cancellation,
            );
            self.end_precedence(age);
            // A wait for the token ends here without an attempt: nothing of what the cleanups do
            // was held back before.
            process.last_wait = None;
            pop_frame(process);
            return self.unwind(heap, process, Pending::Terminate(Termination::Cancelled));
        }
        // 3.
        if yields > 0 {
            set(process, yields - 1);
            return Step::Yield;
        }
        // 4.
        match wait {
            RetryWait::Grants { storage, slot, op } => {
                if let Some(hook) = self.retry_wait {
                    match hook(self, heap, process, storage, slot, op) {
                        // Registered among the storage's retry waiters, it keeps nobody waiting:
                        // the holder of the ordinary grant may need a transaction-local grant
                        // before it settles, over a footprint this transaction waited for before
                        // (ADR-020 I.5).
                        Ok(Some(reason)) => {
                            self.release_pending(process);
                            return Step::Parked(reason);
                        }
                        Ok(None) => {}
                        Err(e) => return Step::Error(e),
                    }
                }
            }
            // ADR-019 F.3 (WS-A9.3): a transaction-local grant's return — the transaction
            // registered with its age in the grant's pending count meanwhile —, or a pending count
            // to stop holding the transaction back (ADR-020 I.5, WS-A10.1).
            RetryWait::Lease { .. } | RetryWait::Pending { .. } => {
                let urgent = u32::from(discards) >= HOLD_AFTER;
                if let Some(reason) = self.retry_wait_local(heap, process, wait, age, urgent) {
                    return Step::Parked(reason);
                }
            }
            RetryWait::None => {}
        }
        // 5.
        let discards = u32::from(discards);
        if let Some(step) = self.ask_for_precedence(process, age, discards) {
            return step;
        }
        // 6.
        self.begin_next_attempt(heap, process, index, age, retries, discards)
    }

    /// The next attempt of the transaction aged `age` (ADR-019 B.6 step 3 with B.4's steps 2 and
    /// 4–6): a fresh id and `Process.epoch`, the read version sampled afresh, the code epoch and
    /// the entry checkpoint — the state the rollback restored — taken again, the age kept and
    /// `retries` the attempts before it, `discards` those of them that a conflict discarded; no new
    /// reservation (the process keeps the one its entry
    /// secured, L.7). The frame becomes the attempt's boundary again (`Body`, marked
    /// `Marker::AbortBoundary`), the attempt is attached to this worker (B.8), `#atomicEntered`
    /// is arrived at — a hold parks before the body, as at the entry — and the block is
    /// activated from its start in the attempt's mode (`Step::ModeSwitch`). Should the session's
    /// attempt ids be spent (A.1), the `atomic:` send signals `ResourceExhausted` instead, outside
    /// any attempt.
    fn begin_next_attempt(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        age: AttemptId,
        retries: u32,
        discards: u32,
    ) -> Step {
        let Some(id) = self.world.next_attempt_id() else {
            self.end_precedence(age);
            pop_frame(process);
            return self.signal_well_known(
                heap,
                process,
                well_known_classes::RESOURCE_EXHAUSTED,
                // ADR-019 A.1.
                "the session has used up its numbers for transactions: start the program again",
                FaultCompletion::PushValue,
            );
        };
        // B.4 step 2. Nothing below allocates on the heap: the oops read here stay valid.
        let rv = tm::read_version();
        let code_epoch = self.code_epoch();
        let frame = process.frames[index];
        process.stack.truncate(frame.operand_base());
        let checkpoint = EntryCheckpoint::capture(process, frame.receiver_slot());
        process.epoch = id.0;
        // B.4 step 3: the frame is the attempt's boundary again, the record and the one-load test.
        process.frames[index].kind = FrameKind::Native(NativeKind::AtomicBoundary {
            phase: AtomicPhase::Body,
        });
        process.frames[index].marker = Marker::AbortBoundary;
        let boundary = process.frame_ref(index);
        process.attempt = Some(Box::new(
            Attempt::new(id, boundary, id.0, rv, code_epoch, checkpoint)
                .retrying(age, retries)
                .discarded(discards),
        ));
        process.txn = Some(id);
        // ADR-020 I.1: the retried attempt's context is in the family of the transaction's age.
        process.authority.enter_transaction(age);
        // Step 4.
        heap.begin_attempt(heap.worker(), id);
        // Step 5: a hold parks before the body; the frame, in `Body` again, re-arrives when it is
        // stepped and activates the block then.
        if let Some(step) = self.frame_checkpoint(heap, process, "atomicEntered") {
            return switched(step);
        }
        // Step 6: the block runs again from its start, in the attempt's mode.
        let block = process.stack[frame.base as usize];
        switched(self.invoke_block(heap, process, block, &[]))
    }
}

// ---------------------------------------------------------------------------------------------
// The nested boundary (ADR-020 B.2, G; §20.14; slice WS-T3.1)
// ---------------------------------------------------------------------------------------------

/// Whether the innermost open layer of `process`'s attempt is the one whose `NestedBoundary` frame
/// lies at `index`, its merge or discard still to come: the layer's presence on the record
/// records what the frame's exit has done, as the record's presence records an attempt's commit
/// or rollback (ADR-019 P), so a hold at `#nestedMerged` or `#nestedRolledBack` resumes the frame
/// after it. The layers above a boundary frame closed before its own exit began: the unwinder
/// stops at the innermost boundary first.
fn layer_open_at(process: &Process, index: usize) -> bool {
    process
        .attempt
        .as_deref()
        .and_then(|attempt| attempt.layers.last())
        .is_some_and(|layer| process.live_index(layer.boundary) == Some(index))
}

/// Whether an open abort boundary of `process` — the innermost layer's, else the attempt's — lies
/// above the frame `index`.
pub(crate) fn boundary_above(process: &Process, index: usize) -> bool {
    process.txn.is_some()
        && process
            .attempt
            .as_deref()
            .map(|attempt| {
                attempt
                    .layers
                    .last()
                    .map_or(attempt.boundary, |layer| layer.boundary)
            })
            .and_then(|frame| process.live_index(frame))
            .is_some_and(|boundary| boundary > index)
}

/// The scopes that a transfer to the frame `target` leaves (§18.5; ADR-040 F.1): the attempt when
/// its boundary lies above it, else the layers whose boundaries do. `None` when it leaves none.
fn abandoned_beyond(process: &Process, target: usize) -> Option<Abandoned> {
    if !boundary_above(process, target) {
        return None;
    }
    let attempt = process.attempt.as_deref()?;
    let mut receiving = None;
    std::iter::once((attempt.boundary, attempt.id))
        .chain(
            attempt
                .layers
                .iter()
                .map(|layer| (layer.boundary, layer.label)),
        )
        .find_map(|(boundary, label)| {
            if process
                .live_index(boundary)
                .is_some_and(|index| index > target)
            {
                return Some(Abandoned {
                    outermost: label,
                    receiving,
                });
            }
            receiving = Some(label);
            None
        })
}

/// The transfer that reached the attempt's or the layer's boundary frame at `index`, in its exit.
fn boundary_transfer(process: &Process, index: usize) -> Option<Pending> {
    match process.frames[index].kind {
        FrameKind::Native(
            NativeKind::AtomicBoundary {
                phase:
                    AtomicPhase::Exit {
                        transfer: ExitTransfer::Pending(pending),
                    },
            }
            | NativeKind::NestedBoundary {
                phase:
                    NestedPhase::Exit {
                        transfer: ExitTransfer::Pending(pending),
                    },
            },
        ) => Some(pending),
        _ => None,
    }
}

/// What the export left in the aborting boundary frame at `index` in the crossing exception's
/// place, and the handler below the boundary that forwards the exception (§18.5).
fn held_crossing(process: &Process, index: usize) -> Option<(Oop, Option<Forwarder>)> {
    let pending = boundary_transfer(process, index)?;
    let forwarder = match pending {
        Pending::Forward {
            index,
            generation,
            pass,
            ..
        } => Some(Forwarder {
            handler: FrameRef { index, generation },
            pass,
        }),
        _ => None,
    };
    (pending.failure()).map(|failed| (failed.exception, forwarder))
}

/// Keeps `arming` on the operand stack of the aborting boundary frame at `index` — an attempt's or
/// a layer's, whose transfer holds the export — from the export to the reconstruction, across a
/// hold at `#atomicRolledBack` or `#nestedRolledBack` (ADR-020 F.5; slice WS-X2.1): the tag at the
/// frame's operand base, the origin above it, roots of the process that a collection forwards.
/// The unwinder left the frame without operands; the frame's pop takes them.
fn keep_arming(process: &mut Process, index: usize, arming: Arming) {
    let operand_base = process.frames[index].operand_base();
    process.stack.truncate(operand_base);
    process.stack.push(arming.tag);
    process.stack.push(arming.origin);
}

impl Interpreter {
    /// `pending`, the completion of a handler, as it may leave the transactions and layers that the
    /// handler has entered (§18.5; ADR-040 F.1): with what it carries extracted. `None` when that
    /// cannot leave them. As it is when it leaves none, or carries nothing.
    pub(crate) fn extract_operand(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        mut pending: Pending,
    ) -> Result<Option<Pending>, VmError> {
        let abandoned = pending
            .target()
            .and_then(|target| process.live_index(target))
            .and_then(|target| abandoned_beyond(process, target));
        if let Some(abandoned) = abandoned
            && let Some(operand) = pending.operand()
            && !self.extract(heap, process, std::slice::from_mut(operand), abandoned)?
        {
            return Ok(None);
        }
        Ok(Some(pending))
    }

    /// Allocates a part of what a transfer carries out of the scopes `abandoned`, before anything
    /// unwinds: in the chunks of the scope that goes on, or outside the attempt. A shortage, or one
    /// that the fault hook injects ([`FaultOperation`]'s `TransferExtract`), is the ordinary failure
    /// of the send (§18.5; ADR-040 F.3).
    pub fn alloc_extracted(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        abandoned: Abandoned,
        request: mt_heap::AllocRequest,
    ) -> Result<Oop, VmError> {
        self.ledger
            .check(
                InjectionPoint::BeforeCompoundAcceptance,
                AllocationClass::Application,
                FaultOperation::TransferExtract,
            )
            .map_err(|_| crate::runtime::AllocFault::HeapExhausted)?;
        match abandoned.receiving {
            Some(label) => self.alloc_in_enclosing_label(heap, process, request, label),
            None => self.alloc(heap, process, request.outside_attempt()),
        }
    }

    /// The runtime's Array of `arguments`, which the transfer to the restart that the frame `target`
    /// establishes carries there (§18.5; ADR-040 E, F.1). Where it leaves transactions or layers the
    /// arguments are extracted together, so that what two of them hold is copied once, and the
    /// Array too is made for the scope that goes on: an attempt that the transfer abandons would
    /// take it along. `None` when one of them cannot leave.
    pub(crate) fn extract_arguments(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        target: usize,
        mut arguments: Vec<Oop>,
    ) -> Result<Option<Oop>, VmError> {
        let abandoned = abandoned_beyond(process, target);
        if let Some(abandoned) = abandoned
            && !self.extract(heap, process, &mut arguments, abandoned)?
        {
            return Ok(None);
        }
        let class = self.require_class(well_known_classes::ARRAY)?;
        let request = mt_heap::AllocRequest::pointers(class, arguments.len())
            .with_tag(self.runtime_tag(process)?)
            .for_runtime();
        let mark = self.scratch.len();
        self.scratch.extend_from_slice(&arguments);
        let held = match abandoned {
            None => self.alloc(heap, process, request),
            Some(abandoned) => self.alloc_extracted(heap, process, abandoned, request),
        };
        let arguments = self.scratch.split_off(mark);
        let held = held?;
        for (i, argument) in arguments.into_iter().enumerate() {
            // C.11 bookkeeping: the Array may outlive the attempt, and only the transfer names it.
            rt_set_bookkeeping_slot(heap, held, i, argument)?;
        }
        Ok(Some(held))
    }

    /// `TxHooks::extract` for `operands`, which a transfer carries out of the scopes `abandoned`:
    /// relative to all of them at once and before anything unwinds, so that no cleanup on the way
    /// changes them.
    fn extract(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        operands: &mut [Oop],
        abandoned: Abandoned,
    ) -> Result<bool, VmError> {
        let Some(hooks) = self.tx_hooks else {
            return Err(VmError::Layout(
                "a transaction without its hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        (hooks.extract)(self, heap, process, operands, abandoned)
    }

    /// The export the aborting boundary frame at `index` keeps for its reconstruction (ADR-019
    /// L.4; ADR-020 F.5): `held`, its transfer's — the description, or a minimal record packed in
    /// a SmallInteger, whose origin is the process — and the [`Arming`] [`keep_arming`] left on
    /// its operand stack, read afresh after a hold, `nil` where none was kept.
    fn kept_export(&self, process: &Process, index: usize, held: Oop) -> Export {
        let operand_base = process.frames[index].operand_base();
        let kept = |k: usize| process.stack.get(operand_base + k).copied();
        let arming = Arming {
            tag: kept(0).unwrap_or(self.nil),
            origin: kept(1).unwrap_or(self.nil),
        };
        match held.small_integer_value() {
            Some(packed) => Export::Minimal {
                minimal: MinimalFailure::unpack(packed)
                    .unwrap_or_else(|| {
                        MinimalFailure::new(mt_ledger::Reason::EncodingExhaustion, 0)
                    })
                    .with_origin(process.pid),
                arming,
            },
            None => Export::Description {
                description: held,
                arming,
            },
        }
    }

    /// Allocates `request` in the chunks of `label`, a label of `process`'s attempt below its
    /// innermost one — the attempt's own, or an enclosing `atomicNested:` layer's (ADR-020 B.2;
    /// WS-T3.1): the open layers above `label` are detached from the worker for the allocation, so
    /// the worker allocates for `label`, and attached again in order after it, each continuing in
    /// the chunk it left (`Heap::end_attempt`, slice WS-J3a), or opening a fresh nested chunk when
    /// it next allocates should the allocation have led a collection. `Interpreter::materialise`
    /// places there the context of a frame pushed under `label` and reified inside a deeper layer
    /// — a walk of the senders —, which then lives and dies with its frame's label rather than
    /// with the layer's discard. A label the record does not have, or a record not attached to
    /// this worker, allocates where the worker allocates now. A GC point, as any allocation.
    /// `TxHooks::extract` places there what a handler completion carries out of a layer (§18.5).
    pub fn alloc_in_enclosing_label(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        request: mt_heap::AllocRequest,
        label: AttemptId,
    ) -> Result<Oop, VmError> {
        let worker = heap.worker();
        // `depth`: how many open layers lie at or below `label` — 0 for the attempt's own label —,
        // so the layers above it are `layers[depth..]`.
        let depth = process.attempt.as_deref().and_then(|attempt| {
            let attached = heap.current_attempt(worker) == Some(attempt.innermost_label());
            let depth = if label == attempt.id {
                Some(0)
            } else {
                attempt
                    .layers
                    .iter()
                    .position(|layer| layer.label == label)
                    .map(|k| k + 1)
            };
            depth.filter(|_| attached)
        });
        let Some(depth) = depth else {
            return self.alloc(heap, process, request);
        };
        if let Some(attempt) = process.attempt.as_deref() {
            for layer in attempt.layers[depth..].iter().rev() {
                let _ = heap.end_attempt(worker, layer.label);
            }
        }
        let allocated = self.alloc(heap, process, request);
        if let Some(attempt) = process.attempt.as_deref() {
            for layer in &attempt.layers[depth..] {
                heap.begin_nested_attempt(worker, layer.label);
            }
        }
        allocated
    }

    /// Records the transfer that reached the `NestedBoundary` frame at `index` (ADR-020 G.3–G.5):
    /// its phase becomes `Exit { transfer }`, replacing an earlier transfer — an exception escaping
    /// a cleanup replaces a cancellation, as at the attempt's boundary (§8.7's last paragraph;
    /// G.5's "an exception escaping a cleanup there crosses as the layer's failure"). The frame
    /// stays the layer's abort boundary (`Marker::AbortBoundary`) until the merge or the discard.
    pub(crate) fn begin_nested_exit(
        &mut self,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) {
        process.frames[index].kind = FrameKind::Native(NativeKind::NestedBoundary {
            phase: NestedPhase::Exit { transfer },
        });
    }

    /// Steps an `atomicNested:` layer's boundary frame, which is on top (ADR-020 G.2–G.5): in
    /// `Body`, the block returned its value — the layer merges — or a hold at `#nestedEntered` was
    /// released and the block is activated; in `Exit`, the merge or the discard of the layer and
    /// the completion of what reached the frame. The phase and the layer's presence on the record
    /// together say what is done ([`layer_open_at`]).
    pub(crate) fn step_nested_boundary(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        phase: NestedPhase,
    ) -> Step {
        match phase {
            NestedPhase::Body => {
                let frame = process.frames[index];
                if process.stack.len() > frame.operand_base() {
                    // G.3: the block returned; its value is on the frame's operand stack.
                    self.begin_nested_exit(process, index, ExitTransfer::Normal);
                    return self.step_nested_exit(heap, process, index, ExitTransfer::Normal);
                }
                // The block was never activated: a hold at `#nestedEntered` released (G.2). The
                // holder's re-arrival passes; then the block.
                if let Some(step) = self.frame_checkpoint(heap, process, "nestedEntered") {
                    return step;
                }
                let block = process.stack[frame.base as usize];
                self.invoke_block(heap, process, block, &[])
            }
            NestedPhase::Exit { transfer } => self.step_nested_exit(heap, process, index, transfer),
        }
    }

    /// The layer's exit (ADR-020 G.3–G.5; §18.4, §18.5): the block's value and a non-local return
    /// merge it; a cancellation, an exception's crossing, the completion of a handler below and the
    /// choice of a restart below discard it.
    fn step_nested_exit(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) -> Step {
        match transfer {
            ExitTransfer::Pending(Pending::Terminate(Termination::Cancelled)) => {
                self.nested_transferred(heap, process, index)
            }
            ExitTransfer::Pending(
                pending @ (Pending::Terminate(Termination::Unhandled(_)) | Pending::Forward { .. }),
            ) => self.nested_crossing(heap, process, index, pending),
            ExitTransfer::Pending(pending) if pending.abandons() => {
                self.nested_transferred(heap, process, index)
            }
            _ => self.nested_merged(heap, process, index, transfer),
        }
    }

    /// G.3: the block's return, or a valid non-local return out of it, merges the layer into the
    /// enclosing attempt ([`merge_layer`]), arrives at `#nestedMerged` — after the merge, so a hold
    /// resumes after it — and completes the transfer:
    /// the block's value answers `atomicNested:`, or the unwind goes on below, where the next
    /// boundary — an enclosing layer's, the attempt's — acts on it in turn. Nothing is published:
    /// the merged writes are the enclosing attempt's tentative state until its commit, and its
    /// abort discards them (F-34.3-221).
    ///
    /// [`merge_layer`]: Interpreter::merge_layer
    fn nested_merged(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        transfer: ExitTransfer,
    ) -> Step {
        if layer_open_at(process, index) {
            self.merge_layer(heap, process, index);
        }
        if let Some(step) = self.frame_checkpoint(heap, process, "nestedMerged") {
            return step;
        }
        match transfer {
            ExitTransfer::Normal => {
                let operand_base = process.frames[index].operand_base();
                let value = process.stack.get(operand_base).copied().unwrap_or(self.nil);
                self.return_from_top(heap, process, value)
            }
            ExitTransfer::Pending(pending) => {
                pop_frame(process);
                self.unwind(heap, process, pending)
            }
        }
    }

    /// G.5: a cancellation delivered within the block, the completion of a handler that has entered
    /// the layer or the choice of a restart outside it (§18.5; ADR-040 F.4) reached the frame after the layer's in-scope
    /// cleanups ran inside it: the layer is discarded — the cleanups' changes included (§20.7), its
    /// reads kept as the enclosing attempt's evidence (§16.7.15) —, the frame arrives at
    /// `#nestedRolledBack`, pops, and the transfer goes on outward through the enclosing attempt
    /// (§8.7): the layer's boundary does not stop it.
    fn nested_transferred(&mut self, heap: &mut Heap, process: &mut Process, index: usize) -> Step {
        if layer_open_at(process, index) {
            self.discard_layer(heap, process, index);
            mt_ledger::set_transferring(process.pid, true);
        }
        if let Some(step) = self.frame_checkpoint(heap, process, "nestedRolledBack") {
            return step;
        }
        self.leave_boundary(heap, process, index)
    }

    /// G.4: an exception that no handler inside the block accepted crossed the layer's boundary —
    /// intercepted by ADR-019 L.1's rule at `#atomicAbortIntercepted`, its in-scope cleanups run
    /// inside the layer —: the export encodes it in the attempt's view, the layer is discarded
    /// with its reads kept ([`discard_layer`]), the frame arrives at `#nestedRolledBack`, pops,
    /// and `TxHooks::reconstruct` builds the fresh exception — typed, non-resumable of the boundary
    /// kind, or a `TransactionFailure` (ADR-019 L.4–L.6) —, which is signalled at the
    /// `atomicNested:` send: handler selection starts in the enclosing attempt, whose handlers may
    /// recover and commit (§20.8; F-34.3-219), and resuming it signals `TransactionBoundaryError`
    /// (§18.3; F-34.3-222). Across a hold at `#nestedRolledBack` the frame's transfer holds the
    /// export — the description, or a minimal record as a SmallInteger — in place of the crossing
    /// exception, and the frame's operand stack the export's [`Arming`]. An export whose read
    /// could not be made consistent retries the whole outer attempt (G.6), and one whose read
    /// could not join the read set takes F.6's path (`Export::Exhausted`).
    ///
    /// **Where it lands** (F.2, F.5, G.4; §19.9; slice WS-X2.1): the layer's label is detached
    /// before the export, so its allocations — the description, the values it copies out, its
    /// projections — go to the enclosing label, the worker's current allocation frame, with the
    /// layer's label as the recipient (`Recipient::AbortBoundary { attempt: the layer's label }`:
    /// a reference into the layer's chunks, or into a deeper layer merged into it, is refused);
    /// the discard finds the label detached already. After the discard the reconstruction is
    /// built in the enclosing label too, and under exhaustion the hook delivers the layer's
    /// reservation, which the layer's entry allocated in the enclosing label's chunks and its
    /// discard left as that label's spare, armed only then. A reconstruction is therefore the
    /// enclosing attempt's: an outer abort refuses it as a surviving reference (F-34.3-222's
    /// placement leg), and a parent's retry discards it. `crossing` holds the exception, and the
    /// handler below that forwards it where one does (§18.5), as at the attempt's boundary.
    ///
    /// [`discard_layer`]: Interpreter::discard_layer
    fn nested_crossing(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        index: usize,
        crossing: Pending,
    ) -> Step {
        let Some(hooks) = self.tx_hooks else {
            return Step::Error(VmError::Layout(
                "an atomicNested: layer's boundary without transaction hooks (ADR-019 A.6: mt_tx::install)",
            ));
        };
        if layer_open_at(process, index) {
            // F.5, G.4: the export's allocations go to the enclosing label's chunks — the
            // worker's allocation frame once the layer's own label is detached; the discard below
            // finds it detached. Before the discard, in the layer's view (ADR-019 L.3).
            let worker = heap.worker();
            if let Some(label) = process
                .attempt
                .as_deref()
                .and_then(|attempt| attempt.layers.last())
                .map(|layer| layer.label)
                && heap.current_attempt(worker) == Some(label)
            {
                let _ = heap.end_attempt(worker, label);
            }
            let Some(failed) = crossing.failure() else {
                return Step::Error(VmError::Layout("a crossing without its exception"));
            };
            let (held, arming) = match (hooks.export)(self, heap, process, failed) {
                Ok(Export::Description {
                    description,
                    arming,
                }) => (description, arming),
                Ok(Export::Minimal { minimal, arming }) => (small(minimal.pack()), arming),
                Ok(Export::Retry(conflict)) => {
                    return self.retry_attempt_for(heap, process, RetryWait::None, Some(conflict));
                }
                Ok(Export::Exhausted) => {
                    return self.retry_attempt_for(
                        heap,
                        process,
                        RetryWait::None,
                        Some(tm::Conflict::Exhausted),
                    );
                }
                Err(e) => return Step::Error(e),
            };
            let exported = ExitTransfer::Pending(crossing.exported(held));
            self.begin_nested_exit(process, index, exported);
            keep_arming(process, index, arming);
            self.discard_layer(heap, process, index);
        }
        // After the discard, which the layer's absence records (P).
        if let Some(step) = self.frame_checkpoint(heap, process, "nestedRolledBack") {
            return step;
        }
        // The export, read afresh: a collection during a hold moved it.
        let Some((held, forwarder)) = held_crossing(process, index) else {
            return Step::Error(VmError::Layout("an aborting NestedBoundary frame"));
        };
        let export = self.kept_export(process, index, held);
        pop_frame(process);
        // The layer's reservation, which its discard left as the spare of the label enclosing it
        // (F.5), in that label's chunks: passed to the hook, which spends it under exhaustion —
        // then it is forgotten there, and the next nested entry reserves anew. The hook builds
        // the reconstruction in the worker's current allocation frame, the enclosing label (G.4).
        let reserved = process
            .attempt
            .as_deref_mut()
            .map_or(Oop::NULL, |attempt| *attempt.spare_slot());
        let failure = match (hooks.reconstruct)(self, heap, process, export, reserved) {
            Ok(failure) => failure,
            Err(e) => return Step::Error(e),
        };
        if let Some(attempt) = process.attempt.as_deref_mut()
            && *attempt.spare_slot() == failure
        {
            *attempt.spare_slot() = Oop::NULL;
        }
        // At the send, in the enclosing attempt: no mode switch.
        self.signal_crossed(heap, process, failure, forwarder)
    }

    /// ADR-020 B.2's merge of the innermost layer, whose `NestedBoundary` frame lies at `index`:
    /// its label detached (`Heap::end_attempt`) and its chunks relabelled into the enclosing label
    /// — an enclosing layer's, or the attempt's — (`Heap::commit_attempt(label, Some(enclosing))`,
    /// which bumps the worker's relabel stamp, so the enclosing record reads its ranges again, and
    /// may allocate to grow the enclosing label's chunk list: a merge is no rollback), the redo
    /// layer folded into the enclosing one (`RedoBuffer::fold_above(layer's mark, enclosing
    /// layer's mark)`, 0 for an outermost layer: WS-T4.1's amendment), the layer popped — its
    /// undo segment, read-set portion, `afterCommit:` registrations and quota charges become the
    /// enclosing layer's, its checkpoint is dropped (§20.14 merges execution-state changes), the
    /// undo filter cleared —, its unspent reservation kept as the enclosing layer's spare (F.5),
    /// `Process.epoch` the enclosing label again and the frame no abort boundary any more.
    fn merge_layer(&mut self, heap: &mut Heap, process: &mut Process, index: usize) {
        let Some(attempt) = process.attempt.as_deref_mut() else {
            return;
        };
        let Some(layer) = attempt.pop_layer() else {
            return;
        };
        let enclosing = attempt.innermost_label();
        let worker = heap.worker();
        if heap.current_attempt(worker) == Some(layer.label) {
            let _ = heap.end_attempt(worker, layer.label);
        }
        let merged = heap.commit_attempt(layer.label, Some(enclosing));
        debug_assert!(merged.is_ok(), "the layer's label is open on no worker");
        // ADR-020 B.2 as slice WS-K54 amends it: the segment's entries for objects the enclosing
        // label holds go — its discard takes them away, and its own stores into them are never
        // logged (`log_owned`) —, so that no rollback restores a unit of an object the attempt
        // completed after the layer wrote it (a completed value's bytes never change; debug
        // builds refuse the write). The entries for older objects stay, for the enclosing
        // label's discard. The relabel bumped the worker's stamp: the ranges are read again.
        let Attempt {
            id,
            chunks,
            layers,
            undo,
            ..
        } = &mut *attempt;
        let mut labels = Labels::new(*id, chunks, layers);
        undo.retain_from(layer.marks.undo as usize, |entry| {
            !labels.owns_innermost(heap, entry.location.object())
        });
        // `pop_layer` made the enclosing layer's marks the record's: 0 for the attempt's own.
        attempt
            .redo
            .fold_above(layer.marks.redo, attempt.marks.redo);
        *attempt.spare_slot() = layer.reserved;
        let epoch = attempt.layers.last().map_or(attempt.epoch, |l| l.label.0);
        process.epoch = epoch;
        process.frames[index].marker = Marker::None;
    }

    /// ADR-020 B.2's discard of the innermost layer, whose `NestedBoundary` frame lies at `index`,
    /// after every frame above it is gone: its undo segment replayed backwards and truncated (the
    /// filter cleared), its redo layer dropped (`RedoBuffer::truncate_to`, the enclosing layers'
    /// entries the newest again), its `afterCommit:` registrations dropped, its transaction-local
    /// grants returned (none is expected: a collection inside the layer returns its own before the
    /// layer can exit), its quota charges credited back (C.6: a discard never wears a lease down),
    /// its entry checkpoint restored (ADR-019 C.4, the process's name included), its label detached
    /// and its chunks discarded — the next collection drops their objects —, and the layer popped,
    /// its unspent reservation kept as the enclosing layer's spare (F.5), `Process.epoch` the
    /// enclosing label again and the frame no abort boundary any more. The read-set entries above
    /// the mark stay: they are the discarded layer's failure witness (§16.7.9, §20.6), which the
    /// outer commit validates (§16.7.13). Allocation-free, inside a `NoAllocZone` (§27.6.8, as
    /// ADR-019 B.7's rollback); debug builds check first that no collection has cleared a
    /// reference into a discarded chunk.
    fn discard_layer(&mut self, heap: &mut Heap, process: &mut Process, index: usize) {
        self.check_discards(heap);
        // ADR-019 B.12, "What outlives the limit": what the attempt keeps stays, unless this layer
        // made its key, which goes with the layer's chunks. Asked before the zone: the layer's ranges
        // may be read again.
        if let Some(attempt) = process.attempt.as_deref_mut()
            && let Some(key) = attempt.kept.as_ref().map(|kept| kept.key)
            && attempt.owns_innermost(heap, key)
        {
            attempt.kept = None;
        }
        let _zone = NoAllocZone::enter();
        let Some(attempt) = process.attempt.as_deref_mut() else {
            return;
        };
        let Some(marks) = attempt.layers.last().map(|layer| layer.marks) else {
            return;
        };
        let undo = marks.undo as usize;
        replay_undo(
            heap,
            &attempt.undo.entries()[undo.min(attempt.undo.len())..],
        );
        attempt.undo.truncate(undo);
        attempt.redo.truncate_to(marks.redo);
        attempt.after_commit.truncate(marks.after_commit as usize);
        let grants = marks.grants as usize;
        if attempt.local_grants.len() > grants {
            for &lease in &attempt.local_grants[grants..] {
                self.return_lease_tree(lease);
            }
            attempt.local_grants.truncate(grants);
        }
        let quota = marks.quota as usize;
        for (lease, words) in attempt.quota.charges_above(quota) {
            self.ledger.refund_quota(lease, words);
        }
        attempt.quota.truncate(quota);
        // ADR-020 H.5 (slice WS-A10.2): the temporary footprints the layer established die with it.
        let temporaries = (marks.temporaries as usize).min(attempt.temporaries.len());
        self.invalidate_temporaries(&attempt.temporaries[temporaries..]);
        attempt.temporaries.truncate(temporaries);
        let Some(mut layer) = attempt.pop_layer() else {
            return;
        };
        *attempt.spare_slot() = layer.reserved;
        let epoch = attempt.layers.last().map_or(attempt.epoch, |l| l.label.0);
        // ADR-019 C.4 at the layer's entry: the frames above the boundary are gone.
        layer.checkpoint.restore_into(process);
        process.epoch = epoch;
        process.authority.forget_suspended();
        let worker = heap.worker();
        if heap.current_attempt(worker) == Some(layer.label) {
            let _ = heap.end_attempt(worker, layer.label);
        }
        let discarded = heap.discard_attempt(layer.label);
        debug_assert!(discarded.is_ok(), "the layer's label is open on no worker");
        process.frames[index].marker = Marker::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_authority::{AuthorityContext, Domain};
    use mt_core::Pid;
    use mt_process::FrameRef;

    #[test]
    fn a_check_by_tag_begins_the_transaction_again_past_the_event() {
        // §3.4.1, ADR-019 C.2, D.3: a check by tag alone cannot extend the attempt's view past an
        // event that gave authority back. The event did not tick the clock, so the check raises it
        // to the event's position before the transaction begins again: the next attempt's first
        // sample contains the event, and the same check admits.
        let tables = SharedTables::new();
        let region = tables.create_region(Domain::Process(1));
        let root = mt_authority::SubdivisionId(tables.root_tag(region).0);
        tables.reserve_tag_credits(1).unwrap();
        let sub = tables
            .write()
            .create_default_from_credit(Pid(7), region, root);
        let mut owner = AuthorityContext::new(1, region, root);
        let attempt = |rv| {
            Attempt::new(
                AttemptId(3),
                FrameRef::default(),
                0,
                rv,
                0,
                EntryCheckpoint::default(),
            )
        };
        let mut check = |attempt: &mut Attempt| {
            mt_authority::resolve_in(
                &mut AttemptAccess::of(attempt),
                &tables,
                &mut owner,
                sub.tag(),
                Access::Read,
            )
        };
        let mut first = attempt(tm::read_version());
        assert!(tables.write().end_default(Pid(7)));
        assert_eq!(
            check(&mut first),
            Err(AccessFault::Conflict(Conflict::Doomed)),
            "the whole transaction: a member's record starts at its family's rv"
        );
        let mut next = attempt(tm::read_version());
        assert!(next.rv > first.rv, "the clock was raised");
        assert_eq!(check(&mut next), Ok(()));
    }
}
