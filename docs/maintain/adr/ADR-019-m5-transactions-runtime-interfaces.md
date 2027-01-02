# ADR-019: M5 runtime interfaces — transactions: attempts and rollback coverage, the shared-memory protocol, failure export, suspended and waiting access, shared regions of ordinary objects

Status: Accepted (the administrator's approval 2026-10-21 after the acceptance review, roadmap D34:
accepted as built, with the departures in its implementation notes and the amendments made at the
merges). The administrator decided all nine open questions on 2026-10-20 ("The administrator's
decisions"), the ninth through a revision of the Foundation's §18.1 (roadmap D33); slice M5.0
built A's vocabulary the same day ("Implementation notes (M5.0, integrator, 2026-10-20)"). M5's
streams built the rest, with the departures in their implementation notes, and M5 closed on
2026-10-21 ("Verification at M5's close"). Written as the design round of
milestone M5 (2026-10-20), as ADR-011 was M2's, ADR-017 M3's and ADR-018 M4's, and revised the
same day after an independent review (see "Review and revision (2026-10-20)"). It completes the
transaction design that ADR-006 left Proposed ("TL2-hybrid transactional memory", "Failure
export") and proposes answers — none decided — to what the acceptance review assigned to this
round: ADR-006's four open questions, the reserved failure pool and the causal depth (ADR-011,
decision queue item 5), the orecs of region 0 and the abort boundary's handler interception
(ADR-006 hooks 1 and 3), D19's two transactional questions and ADR-014's open question on
services. Closed children and
`atomicNested:` stay M6's (ADR-006 "Closed children", D24); Level 0 stays M8's.
Date: 2026-10-20
Spec: §2.5 (identity reservations), §3.3–3.4 including §3.4.1 (sequential consistency, strong
isolation, instrumentation follows authority), §4.5 and §4.9 including §4.9.1–4.9.2 (shared
regions, global and class-side bindings), §4.11.3–4.11.6 (acceptance, error categories,
transaction classification, grant classes), §4.14 including §4.14.2 and §4.14.5 (shared access,
waiting access, shared regions of ordinary objects), §4.15.6, §4.16.5–4.16.7 (transaction-local
grants), §4.21.10, §6.8.10, §6.9.10, §8.7, §10.6, §11.9.6, §16 (§16.7.1–16.7.2 and §16.7.13 for
outer attempts), §17, §18, §19 including §19.11, §20.1 and §20.14 (what M6 adds), §27.6 (row 3
of §27.6.10), §28.3, §28.6, §29 including §29.1, §30, §31, §33.6 examples 16–19, §34.2–34.4;
Companion §2 (what of callback identity across retries is M6's); ADR-002, ADR-003, ADR-005,
ADR-006, ADR-011, ADR-014 (and its amendment for §4.9.1–4.9.2), ADR-015, ADR-016, ADR-017, ADR-018

## Context

Milestone M5 is spec stage 5: "strong isolation, tentative consistency, execution-state rollback,
and failure export" (§34). Its exit (`docs/maintain/roadmap.md`) is every stage-5 row of
`conformance/matrix.toml` green with the 188 live rows of stages 1 to 4 staying green, under both
executors and over the 1000-seed soak, plus three exit tests that are not rows: a strong-isolation
stress, SC litmus tests (SB, MP, IRIW) on shared locations and an opacity ("zombie") test; from M5
on "reference mode and the production VM must agree on every row". The matrix stages 49 rows at 5:

- the transactional-state bullets of §34.3: F-34.3-002, F-34.3-008 to F-34.3-010, F-34.3-014,
  F-34.3-055 to F-34.3-057, F-34.3-195, F-34.3-196, F-34.3-198;
- the transaction-local-grant group F-34.3-080 to F-34.3-091 and the "Required illustrative
  outcome" R-34.3-01 (§34.3);
- D23's waiting access, F-34.3-215 to F-34.3-218, and D25's shared regions, F-34.3-224 to
  F-34.3-228;
- F-34.3-111 (outcome observation), F-34.3-124 (value evolution), F-34.3-154 to F-34.3-156 (safe
  callables);
- the escape-schema rows F-34.3-180, F-34.3-181, F-34.3-184, F-34.3-187 and §27.6.10 row 3,
  X-27.6.10-03;
- the §33.6 examples 16–19 (E-33.6-16 to E-33.6-19);
- the normative statements R-17.2-01 (§17.2's example) and R-3.4.1-01 (instrumentation follows
  authority, in the Rust harness).

One group cannot pass as staged: a transaction-local grant arises only through the
transaction-compatible parallel collections of §4.16.5 and §4.11.5, whose callbacks are closed
child transactions (§20.1), which are stage 6. F proposes how to stage it.

What already exists and is reused, verified in the code on e4b4bfb:

- **`mt-tx` is the M0 skeleton.** `crates/mt-tx/src/lib.rs` is a doc comment; the crate depends
  on every runtime crate up to `mt-interp` and `mt-facilities` and nothing calls into it. The
  layer map of `docs/understand/architecture.md` names a `TxPolicy` trait through which "the interpreter and
  authority ask the transaction layer how to treat a store or conflict"; no such trait exists.
- **The process carries an attempt slot and an epoch, both unused.** `Process.txn:
  Option<AttemptId>` (`mt-process/src/lib.rs`) is set only by a test (`mt-interp/tests/image.rs`,
  to see `Smalltalk at:put:` refused). `Process.epoch` is stamped on every frame that
  `Process::push_frame` pushes (`Frame.epoch`, ADR-006 hook 3) and never advanced, so every frame
  carries 0. `mt_core::AttemptId(u64)` exists.
- **The abort-boundary marker exists and nothing pushes it.** `Marker::AbortBoundary`
  (`mt-process/src/frame.rs`) stops `Interpreter::step_handler_search` (`mt-interp/src/unwind.rs`),
  which then fails into the method body, so the exception's `defaultAction` would run. The task
  scope's boundary (ADR-018 E.6) is the working model of an interceptable boundary:
  `Marker::ScopeBoundary` on a `NativeKind::ScopeExit` frame; `structured::innermost_boundary`,
  which `Interpreter::unwind` consults so that the unwinder hands a pending transfer to the
  boundary frame instead of passing it; `Interpreter::scope_body_failure`, which turns an `Error`
  no handler inside the body accepted into `Pending::Terminate(Unhandled(e))` under the boundary.
- **The store hook is a no-op after the store.** `Interpreter::epoch_store_hook(frame_epoch)`
  (`mt-interp/src/exec.rs`) is an empty inline function, called after the store by
  `StoreReceiverVariable`, `StoreTemporary`, `StoreOuterTemporary`, `StoreGlobal` and the
  class-side store, and with `0` by `contextTempAtPut`, `dynamicBindingBind`, `processLocalSet`
  (`primitives/processes.rs`), `allocationDomainSelect` (`primitives/ownership.rs`,
  `allocation.rs`), `instVarAtPut`, `basicAtPut` (`primitives/objects.rs`), the string builder
  (`primitives/text.rs`) and `globalAtPut` (`primitives/system.rs`); `dynamicBindingUnbind` does
  not call it. It receives neither the location nor the old value, so no undo log can grow out of
  it in place.
- **Per-attempt chunks exist and are per worker.** `mt-heap/src/alloc.rs`:
  `Heap::begin_attempt(worker, id)` pushes an allocation frame labelled with the attempt on the
  *worker's* frame stack (`WorkerState.frames`) and records the attempt in
  `SharedHeap.open_attempts`; `end_attempt` pops it and publishes its chunk's top;
  `commit_attempt(id, into)` relabels the attempt's chunks (to the parent attempt or committed
  state) and `discard_attempt(id)` marks them discarded, both refusing with
  `AttemptError::StillOpen` while any worker still has the attempt open; `attempt_of(oop)` is a
  locked binary search of the shared chunk table; `open_attempt()` sees attached attempts and
  attempts that still own undecided chunks, and `Heap::save` refuses with
  `ImageError::AttemptOpen` while there is one (assumption A7). The collector keeps chunk labels,
  drops discarded chunks' objects and clears references into them to `nil`
  (`GcStats::discarded_refs_cleared`, "zero when undo logs did their job"). The property tests
  (`mt-heap/tests/properties.rs`) cover discard, nested commit into a parent and "IDs of discarded
  objects are never re-issued". Nothing outside `mt-heap` calls them. As built, an attempt is
  bound to the worker that opened it: a process preempted or parked inside it would leave its
  frame on the worker, and the next process scheduled there would allocate into its chunks (B.8).
- **Two runtime paths allocate through the current allocation frame.**
  `Interpreter::materialise` (`blocks.rs`) moves a frame's temporaries into a fresh `Context`, and
  `Interpreter::intern` (`runtime.rs`) allocates a Symbol before entering it in the symbol table.
  Inside an attempt both would land in its chunks, and a discard would take a pre-attempt frame's
  temporaries or a table entry with it (C.6).
- **Shared storage is versioned cells.** `mt_authority::shared`: `Orec { Unlocked(v),
  TxLocked(a), Granted(l) }` encoded in a SmallInteger (two state bits, 60-bit payload); `GVC`, a
  `static AtomicU64` never advanced; `read_cell` (orec SeqCst, value, recheck); `write_cell` (CAS
  `Unlocked(v)` to `TxLocked(0)`, store, release `Unlocked(max(GVC, v) + 1)` without a tick);
  `wait_for_hold`, which spins and then yields its thread for an ordinary writer's hold
  (`TxLocked(0)`) but answers `CellError::Locked` after spinning for any other; the storage's
  `STATE` word (`readonly_count`, `EXCLUSIVE_ACTIVE`, `PENDING_EXTERNAL`); `grant_exclusive` and
  `return_exclusive` (orecs `Granted` during an exclusive borrow, `Unlocked(saved + 1)` after it,
  `saved` being the highest version the grant replaced — a version that can lie at or below a
  read version sampled during the borrow, D.3), `write_granted_cell`. The ordinary writer's
  pseudo-attempt `TxLocked(0)` comes from `write_cell` and ADR-011's slice-2 notes (E.2 writes
  `TxLocked(me)`). The cells are reached only by the `shared*` primitives
  (`mt-facilities/src/shared.rs`: `at`, `at_put`), whose `suspended` check signals
  `OwnershipError` while a grant suspends the access; `at_put` arrives at
  `#sharedWriteBeforeAcceptance`.
- **Region 0 has no orecs.** `mt_authority::barrier::dispatch` admits tag
  `IMAGE_SHARED_TAG` (2) before the caches; `read_slot` loads it with `slot_seqcst`, `write_slot`
  runs `shared_store_check` and stores with `set_slot_seqcst`. A `var` class variable is a
  `global_binding { KEY, VALUE }` tagged 2 (a sealed one is tagged 1, read-only); a class-side
  instance variable is a slot of a runtime-protected class object, which `exec.rs` reaches through
  `Interpreter::is_class_side_slot` and `is_sealed_class_side_slot` with sequentially consistent
  accessors. ADR-011 E.3's planned `global_binding { KEY, VALUE, OREC }` was never built.
- **Every primitive has an effect category; refusal inside a transaction is ad hoc.**
  `mt_bytecode::EffectCategory` has eleven categories; the registry (kernel table in
  `mt-interp/src/primitives/mod.rs`, `mt-facilities`, the `Web-*` host table) has 217 entries
  (the test table's `extraPrimitive` aside): Pure 21, ImmutableRead 36, ManagedReadWrite 37,
  ProcessState 41, Authority 20, Suspension 16, IndependentCreation 3, External 12,
  ReflectiveModification 6, Diagnostics 17, Unclassified 8. Twenty-three `process.txn.is_some()`
  checks in eleven files refuse region creation, child creation, actor spawns, sends and closing,
  scope and collection creation, endpoints, transfer units, shared-storage creation,
  `transcriptWrite`, `globalAtPut`, `bindingsSeal`, `compilerEvaluate`, `valueClassDeclare`,
  `taskCancellation`, `cancellationCancel`, `taskSetPriority` and `futureAwaitOutcome`; the
  kernel's `taskCancel`, `futureValue`, `futureException`, `behaviorInstallMethod`,
  `behaviorRemoveSelector`, the clocks, entropy, files and sockets have none, so F-34.3-111 is not
  met by the code as it stands. `Interpreter::send` (`send.rs`) calls a primitive's function with
  no transaction test.
- **Trusted accessors bypass the barrier.** `rt_slot` and `rt_set_slot` (`mt-interp/src/
  runtime.rs`) read and write any slot without authority or mode: about 370 and 350 call sites in
  29 files. Two of them touch application state an attempt must cover: `Interpreter::begin_signal`
  (`unwind.rs`) records `signalContext` into the exception with `rt_set_slot`, and `globalAt`
  (`primitives/system.rs`) reads a binding's `VALUE` with `rt_slot` (C.11).
- **A world stop is not a quiescence.** `Interpreter::stop_world` parks every other worker and
  flushes no authority cache; `Interpreter::quiesce` flushes the caller's caches, runs a round
  (`Heap::quiesce` with an empty closure) in which every other worker flushes its running
  process's, and then, after the round has released the world, has the scheduler flush the parked
  ones (`Quiescer::quiesce`, `Scheduler::flush_parked_caches`) (J.6).
- **The trusted encoder and reconstructor.** `mt_facilities::failure::{encode, reconstruct,
  encode_for_publication, Limits, Encoded, Reconstructed}` (causal depth 16 by default);
  `boundary::Recipient` (`mt-authority/src/boundary.rs`) has no abort-boundary recipient;
  `Interpreter::mark_non_resumable` records reconstructions in a weak table and `exceptionResume`
  (`primitives/exceptions.rs`) answers `ProtectedSemanticsError` for them, while the corpus's
  `Exception >> resume:` tests `isResumable` before reaching the primitive. `MinimalFailure`,
  `Reason` and `WaitList` live in `mt-ledger`. No `TransactionFailure`,
  `TransactionBoundaryError`, `AccessSuspended`, `SharedRegion`, `awaitAt:` or `atomic:` exists in
  the code or the corpus; `Kernel-Shared`'s class comments say "until atomic: (M5)".
- **The code-modification epoch.** `World.code_epoch` (`mt-interp/src/lib.rs`),
  `Interpreter::code_epoch` and `bump_code_epoch`; method-cache entries carry the epoch they were
  filled under (`send.rs`, `lookup_cached`); code modification runs behind a world stop (ADR-015
  H7).
- **Grants.** `mt_ledger::leases::GrantClass { Ordinary, TransactionLocal(AttemptId) }` (the
  second built only by a unit test), `LeaseRecord { class, waiters: WaitList, saved_version, … }`;
  `mt_authority::grants` (verdicts, coverages, `AuthorityTables::shared_access`); acceptance under
  the tables' lock with a world stop for shared storage, allocation-free returns (ADR-018 B.3,
  B.6). `WaitList` is a vector of pids with `remove_first` (a FIFO hand-off) whose wake order the
  reference executor shuffles by seed. `ChildRecord.derived_cancel` waits for M6.
- **Scheduling and the harness.** The executor (`mt-interp/src/executor.rs`) takes a process
  (`Executor::run_one`, `run_claimed`), runs it for quanta (`run_quanta`, `Interpreter::run_for`,
  one bytecode per `exec::step`) and ends the run in `end_run` (requeue, park or settle); the
  scheduler (`mt-sched`) draws every decision of the reference executor's one worker from the seed
  and keeps the schedule scripts (`mt_sched::schedule`), whose bindings name occurrences of a role
  (ADR-018 I). The Rust runtime arrives at nineteen checkpoint names, through
  `Interpreter::runtime_checkpoint` from primitives, `frame_checkpoint` (`structured.rs`) from
  native frames and `settlement_checkpoint` (`executor.rs`) at settlement. A primitive parks by
  answering `PrimResult::Park` under a `Resend` frame that re-executes it on wake (ADR-011 B.2); a
  native frame — a join, a scope's exit, a frame checkpoint's hold — parks itself and is stepped
  again on wake; no bytecode parks. A send ends its step through `Exec::Control`, which skips the
  per-step `yield_requested` check at the end of `exec::step` (`exec.rs`), as a native frame's step
  does. `mt-conformance/tests/shared_cells.rs` runs SB, MP, IRIW and "readers never see a partially
  published pair" over `SharedStorage` cells, and `Kernel-Tests` has `SharedCellLitmusTest`.
- **Corpus.** `Kernel-Shared` (`SharedStorage`, `SharedReference`, `SharedStorageControl`,
  `SharedDictionary`, `SharedQueue`), `Kernel-Exceptions` (`TransactionEffectError` with a typed
  escape schema; `Warning >> defaultAction` writes to the `Transcript`), `Kernel-Processes`
  (`DynamicBinding >> value:during:` through `ensure:`, `ProcessLocal`), `Conformance-Schemas`
  (typed, descriptive, counting and resumable failure fixtures). SUnit's `TestFailure` and
  `TestSkipped` are non-resumable `Exception`s that are not `Error`s, whose default action is
  `unhandledException`. The stage-4 conformance tests report a fault as its class name
  (`ConformanceBorrowCase class >> faultOf:` answers `e class name asSymbol`) and compare it with
  `#OwnershipError` (I.1, Q.3).

Constraints that are not reopened: the accepted records (roadmap D16–D18, D20–D31) — std-only
Rust with `unsafe` confined to `mt-core` and `mt-heap` (ADR-007), one access barrier per logical
location (ADR-002), settlement and mandatory paths never allocate (§27.6.8), the reference
executor is the product until stage 7, standard Smalltalk syntax (ADR-004, D6) with immutable
temporaries (ADR-012), one `under:` plan per operation (ADR-013), sealed class-side state
(ADR-014), data-race freedom through ownership with listed hand-overs (ADR-015), the declarative
failure export (ADR-016), quiescent image saves through stage 6 (A7). Where the specification
leaves a choice this record takes the simplest option that keeps M6 (closed children,
`atomicNested:`, witnesses, whole-outer-attempt retry) and M8 (Level 0) open and says why; corpus
selectors are corpus choices and are marked as such.

## Decision

### A. Vocabulary and slice M5.0

The shared vocabulary lands first, in one integrator slice (M5.0), as M4.0 did for ADR-018; every
stream compiles against it. M5.0 carries types, signatures, layouts, classes and flags, and the
behaviour-preserving routing that lets the streams work apart (the barrier generic over `Plain`,
`sharedAt` and `sharedAtPut` through the mode); every new behaviour belongs to a stream's slice
(R). One measurement precedes it: D.1's stripe spike (WS-T2.0), because
its fallback would change `global_binding`'s layout, which M5.0 fixes at version 7. M5 adds no
syntax (D6): every protocol below is ordinary unary, binary and keyword messages.

**A.1 Ids.** An `AttemptId` names one attempt — a retry takes a fresh one — drawn from a
session counter in `World` that starts at 1, because `TxLocked(0)` stays the ordinary writer's
pseudo-attempt (`mt_authority::shared::write_cell`; ADR-011's slice-2 notes); ids stay below
2⁶⁰, the orec payload. A transaction's *age* is the id of its first attempt, kept across retries;
it is unique among live transactions, and it is what a commit writes into the orecs it locks,
`TxLocked(age)`, so that a competing commit can read the holder's age (B.9).
`AccessWaitIdx { slot, gen }` (`mt_core::ids`, packed like `LeaseIdx`) names an access queue
(I.2).

**A.2 Layouts** (`mt_core::layout`; `RUNTIME_LAYOUT_VERSION` 6 → 7):

```text
transaction_failure  the exception_object prefix (MESSAGE_TEXT, SIGNAL_CONTEXT, CAUSE), then
                     DESCRIPTION (the FailureDescription, or nil), TAG (Symbol or nil), REASON
                     (#descriptive #unsupported #defaultActionReturned #encodingExhaustion
                     #reconstructionExhaustion),
                     MINIMAL (the packed MinimalFailure, or nil), ORIGIN (#error or #nonError,
                     L.6)
shared_region        REGION (SmallInteger RegionId), DESCRIPTOR (RegionDescriptor), MANAGER
                     (SmallInteger pid), CONTROL (the RegionControl)       -- runtime-protected
global_binding       KEY, VALUE, then OREC (SmallInteger-encoded orec, D.1's fallback, which
                     WS-T2.0 took): every binding gains the slot; a sealed binding's stays
                     Unlocked(0) and is never read
```

The well-known classes after `ScopeStateError` (72): `TransactionFailure` (73), `AccessSuspended`
(74), `SharedRegion` (75). `Transaction` and `TransactionBoundaryError` are reached by name
(`placeholders::global_names`), as `TransactionEffectError` is. `BoundaryKinds`: `SharedRegion` is
a protocol object, boundary-shareable (§4.14.5: "a boundary-shareable capability to allocate into
it"); the `RegionControl` it holds is owner-bound and answered to the manager only (J.1).

*Amended by WS-A9.4 (authority structures; no heap or image layout change).* The region record
(`mt_authority::tables`' `RegionEntry`) gains `manager: Option<Principal>` — the creating process,
or its actor during a turn, for a shared region of ordinary objects; `None` for every other region,
region 0 included — which `AuthorityTables::manages` asks wherever an owned region's operations ask
for the owner (J.1, J.6). The tables gain a lock-free filter of the shared regions' tags
(`SharedTagFilter`, 16384 bits, shared with `SharedTables`; J.3 as built). `AuthorityContext`
gains `sh_epoch: u64` and `SharedTables` the session's shared epoch, an `AtomicU64` beside the
count of live shared regions (J.6 as built). No image records any of them: a save refuses while a
shared region lives (J.8).

**A.3 Fault operations** (`FaultOperation`): `AttemptEntry` (`#attemptEntry`, the reservation at
entry, L.7), `FailureReconstruct` (`#failureReconstruct`, the reconstruction after rollback; the
encoder keeps `FailureEncode`), `SharedRegionCreate` (`#sharedRegionCreate`).

**A.4 Processes and frames** (`mt-process`): `Process.attempt: Option<Box<Attempt>>` (B.3) beside
`txn`, which stays the one-load test and equals the record's id; `Process.reserved_failure: Oop`
(L.7); `NativeKind::AtomicBoundary { phase: AtomicPhase }` with `AtomicPhase::{ Body, Exit {
transfer: ExitTransfer }, Retry { wait: RetryWait } }`, marked `Marker::AbortBoundary` while the
body runs (B.4), and `RetryWait::{ None, Grants { storage, op } }` — the storage a root while the
frame waits, `op` the waiting access's `mt_authority::Access`, since the grants that suspend a
read and a write differ (I.3; amended by WS-A9.2b, which also gives the frame waiting in
`Retry { wait: Grants { .. } }` a drop hook that leaves its registration,
`AccessExit::leave_retry`; `NativeKind` stays 48 bytes) — amended by WS-T1.3 with `Committed {
transfer: ExitTransfer, deferred: u32 }`, the phase after the commit and the arrival at
`#atomicCommitted` in which the frame, unmarked, runs the `afterCommit:` blocks that wait on its
operand stack above the block's value, `deferred` of them still to run, and then completes the
transfer (B.5 steps 5–6, H.4; `NativeKind` stays 48 bytes; no heap or image layout changes);
`NativeKind::AccessWait { queue, ticket }`, marked `RuntimeCleanup`, which a queued waiting
access holds below its `Resend` (I.2); `WaitReason::Access(AccessWaitIdx)`, kind `#access` (I.2,
I.3, F.3); the module `mt_process::attempt` with the record's types and `Attempt::census`
(C.10); `Process::trace` covering the record. Amended by WS-A9.3 (F.3), which builds the frame
M5.0 left to it: `NativeKind::ReExecute { lease: LeaseIdx }`, marked `RuntimeCleanup` and pushed
over a fresh `nil` receiver slot above the frame of a bytecode the barrier answered
`Denied::Wait(lease)` — that frame's `pc` left at the instruction —, whose step runs the safepoint,
pops it and lets the instruction execute again, and whose drop hook leaves the process's
registration in the grant's lease queue (`AccessExit::leave_lease`, a third method of the trait);
and two retry waits, `RetryWait::Lease { lease }` (an attempt that met another attempt's
transaction-local grant, or a flagged one, waits at its retry point for its return) and
`RetryWait::Pending { storage }` (an attempt whose transaction-local grant a pending external
storage refused waits for the flag to clear), whose drop hooks leave their registrations
(`leave_lease`, `leave_retry`). `NativeKind` stays 48 bytes; no heap or image layout changes.

**A.5 Access modes and verdicts** (`mt-authority`): the trait `mode::AccessMode` and its `Plain`
implementation (C.1) — `write_owned`, `read_shared`, `write_shared` over `tm::Location { Cell {
storage, index }, Slot { object, slot } }` — with the barrier's slot, byte and word functions
generic over it and `Plain` keeping today's behaviour; the modules `tm` (types `ReadSet`,
`RedoBuffer`, `Conflict`; bodies by WS-T2) and `orecs` (`StripeTable`, D.1);
`AccessFault::Suspended` (I.1); `Resolution::Shared` and `AuthorityContext.cache_sh`, which
`AuthorityContext::flush` clears with the other two (J.3); the signature of
`Recipient::AbortBoundary { attempt, receiving }`, whose body — the receiving domain's verdicts
plus "no reference into the attempt's chunks" — is WS-X1's (L.3). The bytecode park of F.3
(`Denied::Wait` and a `ReExecute` frame) is WS-A9.3's, the only slice that needs it. Amended by
WS-A9.3, which builds them: the verdict `Coordinate(lease)` is `AccessFault::Coordinate(LeaseIdx)`,
which the slow path answers (`AuthorityTables::verdict_at`, before it classifies a refusal) for an
access that only transaction-local grants of other attempts refuse, naming one that excludes it;
the dispatch hands it a bytecode as `Denied::Wait(LeaseIdx)`, a third variant of `Denied`, and the
primitives' accessors (`read_slot_resolving`, `write_slot_resolving`, `resolve`, `resolve_object`)
as the fault, on which `mt_interp::primitives::fault` parks the send instead of signalling. Beside
them: `SharedVerdict { Admitted, Suspended, Coordinate(lease) }` for a storage
(`AuthorityTables::shared_verdict`; `shared_access` keeps answering a suspension for every
refusal), `GrantRefusal::local: Option<LocalConflict>` with `LocalConflict { Grant(lease),
Pending(lease), PendingStorage(storage) }` for an establishment, `Lent { No, Ordinary, Local(lease)
}` for a structural operation (`storage_lent_by`, `footprint_lent_by`), the fairness flag
`Grant::pending_external`, and lease queues beside the storages' in `AccessQueues`.

**A.6 The interpreter** (`mt-interp`): the module `transactions` with the primitives of O as stubs
that fail into their bodies; the `Step::ModeSwitch` variant, internal to `run_for` (C.1);
`PrimitiveEntry.tx: TxClass` and the second function slot of a mode-sensitive primitive
(`fun_in_attempt`, C.1), with the classification table filled (H.1); the type `TxHooks {
reserve_failure, export, reconstruct }`, function pointers that `mt_tx::install` sets as
`mt_facilities::install` sets the `FailureEncoder` (L) — WS-T1.1 writes the interim bodies its
tests need, WS-X1 the encoder's —; the signature `Interpreter::retry_attempt(heap, process,
RetryWait)`.

**A.7 Corpus, tools and flags.** The package `Kernel-Transactions` (`#requires : [
#'Kernel-Exceptions', #'Kernel-Concurrency', #'Kernel-Shared' ]`) with `Transaction`,
`TransactionFailure` and `TransactionBoundaryError`; `AccessSuspended` in `Kernel-Exceptions`;
`SharedRegion` and `SharedReference >> awaitAt:`, `awaitAt:put:` in `Kernel-Shared`; every new
primitive registered failing into its method body, `corpus/PRIMITIVES.md`; `mt-tx` gains the
registration table of O's primitives — implemented in `mt_interp::transactions`, as
`mt_facilities::structured` registers `mt_interp::structured`'s — and `install`;
`tools/stage_plan.py` gains `STAGES[5]` with an empty `conformance/stage5-plan.toml`, and
`tools/tests/test_stage_plan.py`, which pins the stages as `[2, 3, 4]`, pins `[2, 3, 4, 5]`
(Q.5); `run`, `test` and `serve` take `--orec-stripes N` (a power of two, default 2¹⁸, D.1); and,
once the administrator has decided F's question, the matrix's hand-maintained `stage` and `notes` of
the rows that move.

### B. Attempts and control (§16.1, §16.5, §17.1, §17.5, §18.1, §18.4, §8.7)

**B.1 The corpus entry point.** Standard Smalltalk first (D6): the specification's `atomic: [ …
]` has no receiver, which standard syntax requires, so ManyTalk sends it to a class (a corpus
choice, open question 2):

```smalltalk
Transaction atomic: [                                  "§16.1; answers the block's value"
    sharedCounter increment.
    sharedCollection add: item ].
Transaction isActive.                                  "whether the active process is in one"
Transaction afterCommit: [ Transcript show: 'done' ].  "H.4: deferred to the outer commit"
```

No syntax is added and nothing desugars: these are ordinary class-side messages, and
`atomicNested:` joins them in M6 as §20.14 writes it. `Transaction` is never instantiated; the
block takes no argument, because an attempt handle would let the application observe retries,
which §16.5 keeps internal. Alternatives: `[ … ] atomic`, a block receiver like `fork`, and `self
atomic: [ … ]`, a method of `Object`; a class names the concept and leaves `BlockClosure` and
`Object` unchanged. `Transaction class >> atomic: aBlock` sends `privateAtomic:` (primitive
`atomicRun`). `isActive` and `afterCommit:` are corpus choices too: the specification names
neither.

**B.2 Flattened nesting (§18.1).** Inside an attempt `atomicRun` evaluates its block in place, as
`value` does: no attempt, no boundary, no checkpoint, no reservation. An exception escaping the
inner block keeps its identity and resumability; an in-scope handler of the outer block may handle
it, and the inner block's earlier writes are kept and commit with the outer attempt.

**B.3 The attempt record** (`mt_process::attempt::Attempt`, boxed in `Process.attempt`):

```rust
pub struct Attempt {
    pub id: AttemptId,                 // fresh per attempt, retries included (A.1)
    pub age: AttemptId,                // the first attempt's id: older-wins (B.9)
    pub retries: u32,
    pub epoch: u64,                    // Process.epoch while it runs: the frames above the boundary
    pub boundary: FrameRef,            // the AtomicBoundary frame
    pub rv: u64,                       // the read version (D.3)
    pub code_epoch: u64,               // B.10
    pub undo: UndoLog,                 // owner-only storage and contexts (C.2, C.3)
    pub reads: tm::ReadSet,            // shared reads (D.3)
    pub redo: tm::RedoBuffer,          // shared writes (D.4)
    pub checkpoint: EntryCheckpoint,   // per-process state at entry (C.4)
    pub chunks: ChunkRanges,           // its chunks' address ranges, kept current by the GC (C.2)
    pub quota: QuotaCharges,           // what its allocations charged to lease quotas (C.6)
    pub after_commit: Vec<Oop>,        // deferred blocks (H.4)
    pub local_grants: Vec<LeaseIdx>,   // transaction-local grants it holds (F.3; M6 fills it)
    pub parent: Option<AttemptId>,     // M6: a closed child's enclosing attempt; None in M5
    pub marks: LayerMarks,             // M6: a nested layer's undo, redo and read-set marks; zero
}
```

It lives in its process, so it moves with it between workers through H1 (ADR-015) and is traced
with the process's roots (M). The ledger keeps no record of an attempt: its mandatory paths —
rollback, the end of its process — allocate nothing (B.7), and its one reporting reservation is
the process's (L.7). Amended by WS-T1.4: the record also counts `untracked_reads: usize`, the
shared reads its mode makes that round 1's TM does not record (region-0 slots, C.11), which C.10's
census reports beside the logs until WS-T2.2 turns them into read-set entries; no heap or image
layout changes.

*Amended 2026-12-03 (ADR-T01 H3, TESSERA):* the record also keeps `meters: Vec<StepMeter>`, the
attempt's live step limits (B.12), innermost last, each `StepMeter { frame: FrameRef, limit: u64 }`
— the activation of the limited block and the absolute `Process.steps` value at which the attempt
ends. Flattened `atomic:` blocks and `atomicNested:` layers share the attempt's meters; a retry's
new record starts with none, so every attempt gets a fresh limit. No oop, nothing to trace; no heap
or image layout changes.

*Amended 2026-12-03 (ADR-T01 H3, T47, TESSERA):* a meter may carry a key, and the record keeps the
pauses over its meters (B.12's second amendment). `StepMeter` becomes `{ frame, limit, key, paused,
paused_at, floor }`: `key` is an oop compared by identity, `Oop::NULL` for a meter
`stepLimit:during:` opened; `limit` is the meter's own end, `steps + aCount` saturating — no longer
the minimum with the meters below it —, lowered by charges and moved by pauses; `paused` counts the
pauses in force over the meter and `paused_at` is `Process.steps` when the first of them began;
`floor` is the least `limit` among the meters at or below it that are not paused (`None` when all
are), kept by the record's methods. The record also keeps `pauses: Vec<StepPause>`, innermost last,
each `StepPause { frame, key, meters }`: the activation of `uncounted:key:`, the key, and how many
meters were live when the pause began — it pauses those of them that carry its key. Both lists go
with the record, so a retry's record starts with neither. The keys are the record's only new oops:
`Attempt::trace` visits them, and `Process`'s tracing first drops the meters and pauses whose frames
are gone, so that no key of a meter opened inside a discarded `atomicNested:` layer is traced into
the layer's discarded chunks. No heap or image layout changes.

*Amended 2026-12-06 (ADR-T01 H14, TESSERA):* the record also keeps `owned_reads: OwnedReads`, the
owned reads of C.12: whether the attempt's code asked to record them (`recording`, set once by
`Transaction recordReads`, never cleared), the distinct objects of owner-only storage it read
since, in the order of their first read (`objects: Vec<Oop>`), and their index — a map from an
object's identity hash to its first entry and a chain through the entries of the same hash — with
the last object asked about (`last`). A retry's new record starts neither recording nor holding an
object; an `atomicNested:` layer's merge or discard keeps it. The objects are the record's only
new oops: `Attempt::trace` visits them and forgets `last`, which holds an address; the index holds
none. No heap or image layout changes.

**B.4 Entry.** `atomicRun` outside an attempt:

1. secures the reporting reservation: `Process.reserved_failure` when it was allocated with the
   tag `Interpreter::runtime_tag` answers now, else a `TransactionFailure` allocated with that tag
   outside any attempt (`AllocationClass::Reporting`, after the fault hook
   `(BeforeCompoundAcceptance, Reporting, AttemptEntry)`); a failure signals `ResourceExhausted`
   before any effect (L.7);
2. creates the record: a fresh id (its age), `rv := GVC` (SeqCst), the code epoch, the entry
   checkpoint (C.4), and a fresh `Process.epoch`;
3. pushes the boundary frame (`AtomicBoundary { Body }`, `Marker::AbortBoundary`) over its
   receiver and argument and sets `Process.txn`;
4. attaches the attempt to the worker (`Heap::begin_attempt`, B.8);
5. arrives at `#atomicEntered` (P; a hold parks before the body, nothing locked);
6. activates the block above the boundary frame and ends the step with `Step::ModeSwitch`, so the
   block's first instruction already runs in the attempt's mode (C.1).

The checkpoint of §17.1 is thus `{ boundary frame, operand height, log marks (zero for an outer
attempt), rv, per-process snapshot }`, ADR-003's "never a stack copy".

**B.5 Exit and commit (§16.1, §18.4).** *Of the transfers named here only the non-local return still
commits; the amendment of slice NF1 below has the others.* An attempt commits when its block returns to the boundary
frame (`Body` becomes `Exit { Normal }`) and when the unwinder hands the boundary a control
transfer whose target lies below it — a non-local return to a home below, or the `return:`,
`retry`, `retryUsing:` or `resume:` of an exception whose handler is below (an attempt entered in
a handler block): every transfer out of the attempt that is neither an exception crossing nor a
cancellation (B.7). An operation that would start a handler search below the boundary — `outer`
or `pass` of such an exception — is no transfer; L.1 treats it. `Interpreter::unwind` stops at
the innermost abort boundary above the transfer's floor as it stops at a scope boundary
(`structured::innermost_boundary` learns both kinds), after the in-scope `ensure:` blocks have run.
The boundary then

1. settles the attempt's structured descendants and returns its transaction-local grants (both
   M6's), so that every such grant has ended before the outer transaction publishes (§4.11.6);
2. arrives at `#atomicBeforeCommit` (a hold parks before any orec is locked);
3. commits (D.5); on success the attempt is detached and its chunks become committed state
   (`end_attempt`, then `commit_attempt(id, None)`), the record is dropped, `Process.txn` cleared,
   and the step ends with `Step::ModeSwitch` (C.1);
4. arrives at `#atomicCommitted` through `frame_checkpoint` on the boundary frame, whose phase
   records that the commit is done, so a hold there resumes after it instead of re-executing it
   (P);
5. runs the `afterCommit:` blocks in registration order below the boundary (H.4);
6. completes the transfer: answers the block's value, or continues the unwind below.

A failed commit retries (B.6). An invalid return inside the attempt — a dead home, another
process's home — signals `CannotReturn` at the return, as `Interpreter::cannot_return` does today:
an ordinary exception inside the attempt, which neither commits nor aborts by itself (§18.4).

**B.6 Internal retry (§16.5).** Triggers: a failed commit (D.5); a read whose read-version
extension fails (D.3); a changed code epoch (B.10); a waiting access inside the attempt (I.3); a
transaction-local conflict with an older attempt (F.3, M6). The transition,
`Interpreter::retry_attempt(heap, process, wait)`:

1. drops every frame above the boundary without running `ensure:` or `ifCurtailed:` blocks
   (`Process::drop_frames_above`: only the bounded `RuntimeCleanup` hooks of native frames run —
   the allocation-domain depth, a mask, a fault scope — runtime bookkeeping, not application
   cleanup);
2. rolls back (C): replays the undo log, drops the redo buffer and the read set, restores the entry
   checkpoint, returns transaction-local grants (M6), credits back the lease quotas its
   allocations charged (C.6), and detaches and discards the chunks (`end_attempt`,
   `discard_attempt`);
3. enters `Retry { wait }`: the boundary arrives at `#atomicRetrying`, which is a cancellation
   point — a pending request is delivered there, the boundary pops and `Pending::Terminate(
   Cancelled)` continues below it, so the discarded attempt's cleanups never run (§16.5) — then
   backs off (B.9), waits when `wait` asks (I.3, F.3), and begins a new attempt with steps 2 and
   4–6 of B.4: a fresh id, the same age, `retries + 1`, no new reservation. *From the 16th discard
   on it asks for the session's token before that; see the amendment "A bound on the discards of a
   transaction" below.*

External cancellation requests are not snapshot data (§16.7.2, §17.3): the request word is never
part of the checkpoint, so a request recorded before or during a retry is delivered at the next
cancellation point (F-34.3-009, F-34.3-195).

**B.7 Final abort and cancellation (§17.5, §8.7).**

- An exception crossing the boundary: L.
- Cancellation delivered inside the attempt — a safepoint finds a request and no mask — unwinds
  `Pending::Terminate(Cancelled)`: the in-scope cleanups run tentatively, the unwinder hands the
  transfer to the boundary, which settles descendants (none in M5), rolls back (B.6 step 2), leaves
  the attempt and continues the cancellation below it, where outer cleanups and handlers meet the
  restored state. An exception escaping an in-scope cleanup reaches the boundary and crosses as the
  attempt's failure (L.1), replacing the transfer, as at the scope boundary (ADR-018 E.6; §8.7's
  last paragraph; F-34.3-196).
- A process that ends fatally inside an attempt (`Step::Error`) is rolled back by its settlement
  (`Executor::settle_from`) before its outcome is published, so no attempt outlives its process and
  no chunk stays undecided.
- Rollback never allocates: trusted stores of old values, chunk marks, quota credits, truncated
  vectors; debug builds run it inside an `mt_core::no_alloc::NoAllocZone`, the guard the ledger arms
  for settlement (§27.6.8), and assert that the next collection clears no reference into the
  discarded chunks (`GcStats::discarded_refs_cleared`).

**B.8 Scheduling points inside an attempt, and the chunks.**

- Allowed: preemption at safepoints, `Processor yield`, and the harness's `Checkpoint reach:` and
  `Checkpoint await:` — an arrival is recorded and never rolled back; a retried attempt arrives
  again, and scripts bind occurrences (ADR-018 I). Every other wait is refused before effect (H).
- The chunks follow the process. The executor attaches the attempt (`Heap::begin_attempt(worker,
  id)`) when it takes the process (`Executor::run_one` after `Scheduler::take`; `run_claimed`) and
  detaches it (`Heap::end_attempt`) in `end_run` whatever the step — a yield, a park, a
  settlement — and before the boundary commits or discards. Another process on the worker
  therefore never allocates into the attempt's chunks; the resumed attempt opens a fresh chunk
  with its label on whichever worker runs it; commit and discard reach every chunk of the label
  through the shared table; `SharedHeap.open_attempts` lists attached attempts only, while
  `Heap::open_attempt` still finds a parked one through its undecided chunks, so a save refuses
  (A7). A collection's handshake within a quantum leaves the attempt attached (`publish_tlab`
  publishes its chunk's top). The cost — the chunk table's and the open-attempts map's locks once
  per quantum — falls on processes in attempts only; a resumption may leave a partly used chunk of
  `ATTEMPT_CHUNK_WORDS` (1024 words) behind until the next collection. Carrying the open chunk in
  the record across resumptions is an optimisation the measurement may ask for (D.9). *Since slice
  WS-J3a* (its amendment below) the worker that detaches a label keeps its open chunk, and the
  label's next attach there, before a collection, continues in it.

**B.9 Contention management and opacity (§16.3).**

- **Opacity.** Every shared read is validated against `rv` when it is made, and `rv` is extended
  only after the whole read set revalidates (D.3), so a live attempt never executes a bytecode on
  an inconsistent view; a read that cannot be made consistent retries at once. Owner-only storage
  is private to the attempt (§3.4.1) and needs nothing while the attempt keeps the authority; what
  another execution's event gives it during the attempt it takes only under a view that contains
  the event (amended by slice WS-RA, below).
- **Older wins.** A commit that meets an orec another commit holds reads the holder's age from it
  (`TxLocked(age)`, A.1) and compares: the older spins (a commit is one allocation-free step,
  D.6), the younger releases what it locked and retries. *Amended below ("Who gives way waits for the
  end of that hold"):* before it retries, it waits until the hold it met has ended. The older one waits
  for a younger one's hold with its own locks in its hands, the younger one for an older one's with no
  location in its hands. So no cycle forms.
- **Backoff.** The k-th consecutive retry yields its worker min(2ᵏ, 64) times before the new
  attempt — seeded decisions under the reference executor, requeues under the parallel one; no
  timer, no sleep.
- No progress promise under indefinite contention (§36); `RuntimeDiagnostics attempts` reports
  retries (N). ~~No serial mode after repeated retries (open question 11).~~ *Replaced by the
  amendment "A bound on the discards of a transaction" below: §16.8.2 promises progress to a
  transaction that no event of §16.8.1 disturbs.*

**B.10 Code modification (§28.3).** Code modification is refused inside attempts (H). Another
process may modify code while an attempt runs, behind H7's world stop, and the method caches
re-resolve at once by epoch; an attempt that went on would run old code and new together, an
inconsistent view a live attempt must not act on (§16.3). So the change dooms every open attempt
before any of them runs a new method: `send::<InAttempt>` (C.1) — every send, `perform:` and every
send a native frame makes — compares the record's code epoch with `Interpreter::code_epoch` before
it looks the method up, and a change retries the attempt at once, which then runs from its start
under the new code. Code metadata is also read without a send: code modification may rebind a
constant global or a sealed class-side slot (§4.9.1, §28.3), which `PushGlobal` and
`PushReceiverVariable` read as plain loads, and a loop of inlined special selectors never sends.
So `InAttempt`'s backward-jump safepoint and its reads of sealed bindings and sealed class-side
slots compare the epoch as well, one load each. A world stop releases a worker only at a
safepoint before an instruction, and an activation already running keeps the code it began with,
as outside attempts, so no new code and no rebound constant reaches a doomed attempt before it
retries. Commit and export compare the epoch once more (D.5, L.3). Code metadata — method
dictionaries, the globals table, sealed bindings, layouts — is validated this way, never through
orecs.

**B.11 Room for M6.** The record keeps `parent` (None) and its layer marks (zero); the boundary
frame's phases serve a nested boundary unchanged; `commit_attempt(child, Some(parent))` already
relabels a child's chunks into its parent; `ChildRecord.derived_cancel` stays M6's. `atomicNested:`
is not defined in M5: F-34.3-219 to F-34.3-223 are stage 6.

**B.12 A step limit inside an attempt** (*added 2026-12-03 for ADR-T01 H3, TESSERA*).
`Transaction stepLimit: aCount during: aBlock` (row `transactionStepLimit`, effect `processState`,
transactional) evaluates `aBlock` with at most `aCount` further steps of this process and answers
its value: it records `StepMeter { frame, limit }` with `limit = min(steps + aCount, the innermost
live limit)` — `steps + aCount` saturating —, so an inner limit only lowers an outer one, activates
the block and answers through `Step::ModeSwitch`, so that the dispatch below reads the new limit at
once. `frame` is the block's activation: a limit applies while that frame is live (`live_index`), so
a return, a non-local return and an unwinding end it, with no frame kind of its own; a meter whose
frame is gone is dropped where the limit is read (`Process::step_limit`).

- **Steps** are `Process.steps`, the count the quantum spends: a primitive is one step, a barrier
  refill counts again, and the step that an attention yield or a chain switch gives back
  (`exec::step`) is not counted, so the limit counts executed steps exactly as the quantum does. A
  wait or a hold costs none. With the session's JIT on, an attempt's compiled `InAttempt` code
  (ADR-036 D.3) is given the same clamped budget and ends at its first poll past it (ADR-036 B.3):
  there the limit is at most one straight-line run late, and the attempt ends at the next dispatch.
- **Misuse.** A count that is not a positive SmallInteger, or a block with arguments, fails into
  the method body, which signals `InvalidArgument`. Outside a transaction's attempt — no attempt,
  broader Level 0's chain record (ADR-028 B.2), the `afterCommit:` blocks — the primitive fails
  into the body too, which signals `TransactionEffectError` (§4.11.4: the operation is unavailable
  in the current transaction, of which there is none); the block never runs unlimited. No
  transaction-only row refused outside an attempt before (`isActive` answers false,
  `writtenObjects` an empty Array, `afterCommit:` runs its block at once); `TransactionEffectError`
  is the transaction rows' class for misuse (`callbackLeaseGranted` anywhere but a member's start,
  `exceptionOuter` below the boundary), and `InvalidArgument` stays the argument shape's. Inside a
  family member (ADR-020 B.3) the primitive signals `TransactionEffectError` before effect: a
  member has no `atomic:` send to deliver at, and counting members' steps is the gap below.
- **The check.** While `Process.txn` is set, `Interpreter::run_for` reads the innermost live limit
  before each mode dispatch — one load and one compare when no meter is live — and clamps the
  steps it hands the attempt's mode to the steps left under it, keeping the rest of the quantum;
  at zero the attempt ends by `abort_step_limit`, and the rest of the quantum then runs, so a limit
  not reached never moves a quantum boundary. `Interpreter::step`, the one-step API, makes the same
  test per call. Contract: the abort comes at the limit under the interpreter, and under compiled
  code at the first poll past it (ADR-036 D.3; J3's compiled attempt mode takes the clamped budget,
  one of zero or less at entry included). As built, an attempt runs compiled code (ADR-036 D.3),
  save one that records its owned reads, which runs interpreted (C.12).
- **The abort** is F.6's `abort_exhausted` path (ADR-020): every frame above the boundary is
  dropped without running its cleanups — `ensure:` and `ifCurtailed:` blocks inside do not run: a
  cleanup could pass the limit, and all it could do is rolled back; native frames' bounded
  `RuntimeCleanup` hooks run —, the attempt is rolled back, its open layers included, the boundary
  popped, and the reserved failure delivered at the `atomic:` send: the outer boundary's existing
  reservation (L.7), armed at its delivery with the tag `#StepLimitExceeded` and the origin
  `#error`, the reason `#stepLimit` and `MinimalFailure::new(Reason::StepLimit, pid)`, no detail
  omitted, no description. Handlers inside — `on: Error do:`, `on: TransactionFailure do:` — never
  see it, and the attempt's `afterCommit:` registrations go with the record. Exceeding a limit
  inside an `atomicNested:` layer ends the whole attempt. `#StepLimitExceeded` is a Symbol only and
  names no class (unlike `#ResourceExhausted`): no typed reconstruction is expected for it, and no
  class should be added for one; `TransactionFailure class >> stepLimitTag` names it so that the
  runtime finds it interned.
- **A cancellation already unwinding wins**, as in `retry_attempt_for` (B.6): when the limit is
  reached while a cancellation delivered inside the attempt unwinds its in-scope cleanups (an
  `UnwindContinue` frame carrying it, or a layer's boundary carrying it outward, above the
  boundary), the attempt is rolled back as B.7 rolls a cancelled attempt back and the cancellation
  goes on below the boundary; no failure is delivered.
  *Amended 2026-12-23 (TESSERA, with main's D211 and D212; ADR-003's notes of slices WS-EN and
  WS-CX, ADR-020 E.5):* a failure that escaped one of the cancellation's cleanups and runs the next
  counts as that cancellation (`Process::cancellation_cleanup_above`). Where a layer's failure took
  the cancellation's place, the limit discards that failure with the attempt, and the rollback
  re-arms the request, as at a retry (`Attempt::keep_replaced_request`): `atomic:` delivers the
  limit's failure, and the next cancellation point after it the request. A request that waits for a
  cleanup masking it — which may never end — is not accepted, so the limit's failure comes first and
  the request after it too: the mask goes with the cleanup's frames.
- **Family members.** While a limit is live, the rows that start family members refuse before
  effect with `TransactionEffectError`, as `scopeRun` and `scopeFork` refuse a task scope inside a
  transaction: `collectionRun` (`parallelCollect:`, `parallelDo:` and their `under:` forms; its
  `#collectTransfer` kind is refused in every transaction, H.7 of ADR-020) and `reductionRun`
  (`parallelReduceFixed:initial:`, `parallelReduce:initial:` and their `under:` forms) — the two
  rows whose attempt functions admit a family (ADR-020 H.1). Members started earlier in the
  attempt, outside the region, ran uncounted; their operation's structured join returned before
  the region's send could run, so none of them runs inside it. Counting members' steps through a
  shared counter polled like the doom flag is a recorded gap (ADR-T01, TM4).
- **Differences of the port's profile, not of this record**: a primitive is one step whatever its
  length (charging long primitives by length would move the step clock of every rule that reads
  it, ADR-032 E.7's included; callers bound inputs instead), and the activation depth limit stays
  the global 4,096.
- **The frame reference after ADR-036 J1a.** A `FrameRef` is `(index, generation)`, and
  `live_index` compares both. Since J1a the generation counter is a `u64` beside the frame stack's
  `#[repr(C)]` header (`FrameStack`), incremented by every push — `Process::push_frame`, and from
  ADR-036 J1b a compiled activation, which B.10 has stamp it alike — and never reset
  (`Process::rearm` goes on counting), so a reused slot carries a fresh stamp and a meter never
  matches it. The one re-push of a frame record (`mt_facilities::shared`'s `arrive`, a queued
  access's native frame set aside across a checkpoint) restores the same activation with its
  stamp, never a block's. No further key is needed.

*Amended 2026-12-03 (ADR-T01 H3, T47, TESSERA): a key, a pause and a charge.* TESSERA's edition 16
(R5.4's table, R5.5 "Work") counts each bytecode of the application as one and charges a primitive
of TESSERA §1.1.3 by its row's extra work — objects frozen, objects copied, encoded bytes / 64 —;
TESSERA's home implements those primitives in Smalltalk, whose steps a meter would count (about
3,500 per object frozen). By the administrator's decision T47 the kernel runs a block with a meter
paused and charges a count, so that the meter's owner counts its own work by such a column.

- **The key is a capability.** `Transaction stepLimit: aCount key: aKey during: aBlock` (the row
  `transactionStepLimit`, which dispatches on its arity) opens a meter carrying `aKey`;
  `stepLimit:during:` opens one without a key, which nothing pauses or charges. Only code holding
  the key a meter was opened with can pause or charge it: the code inside the limited block, the
  application's turn, cannot lift its own limit without a reference to the key (see the known limit
  below). The key is compared by identity and must be an object nobody else can name, so every row
  that takes one refuses before effect, signalling `InvalidArgument` at the send: an immediate (a
  SmallInteger, a Character, an immediate Float); `nil`, `true`, `false`; an object of the value
  branch (a value, completed or not: a Symbol, a literal String, a number — equal values are
  interchangeable, so a value has no identity to hold); an identity object of immutable or
  runtime-protected contents (tag 1: a literal Array, a stand-in; tag 0: a capability the runtime
  made); and a behavior the class table records (a class or a metaclass, named by anyone). The
  intended key is a fresh `IdentityObject new` that its owner never hands out; past these refusals,
  keeping it is the owner's discipline. A pause or a charge with a key that no live meter carries
  has no effect and signals nothing: the code lacking the key cannot name it, and a key it could
  name was refused when the meter opened; so the owner needs no test outside a metered region, as
  `afterCommit:` needs none outside a transaction.
- **The pause.** `Transaction uncounted: aBlock key: aKey` evaluates `aBlock` and answers its value;
  while it runs, the live meters carrying `aKey` do not count and none of them ends the attempt. Its
  method body brackets the block with two rows and `ensure:`. `transactionStepPause`
  (`privatePauseSteps: aKey`) records `StepPause { frame: the method's activation, key, meters: the
  live meters' count }`, raises `paused` of each of those meters carrying the key — setting
  `paused_at` to `Process.steps` for the first pause over it — and answers a token, the activation's
  generation; it answers `nil` outside a transaction's attempt, in a family member and when no live
  meter carries the key, and the body then just evaluates the block. `aBlock ensure: [ self
  privateResumeSteps: token ]`, the row `transactionStepResume`, ends the pause: each meter whose
  `paused` falls to zero moves its `limit` by the steps the pause took — `Process.steps` now, less
  `paused_at` — and so counts again from where it stood. A token that names no pause in force —
  forged, stale, or one a handler search ended — does nothing, and nor does `nil`: the end can only
  make a meter count again, never stop one. The pause is exact: it takes off the steps after its
  beginning's step up to its end's, those of the block and a constant few of the bracket's own (the
  `ensure:` activation, the cleanup block's), the same on every exit; the pause's beginning is
  counted. It ends by a return, a non-local return or an unwinding through it, each of which runs
  the `ensure:` block; a step-limit abort and a retry drop the frames without it, but the record and
  its pauses go with them. A meter without the key — a limit the application opened inside the
  pause, an outer meter of another key — counts as before, so an inner limit stays honest. Pauses
  nest: two `privatePauseSteps:` of one key without an end between raise a meter's `paused` to two,
  the inner end lowers it to one, and the outer end — which also ends a pause inside it still in
  force — lets it count again, moved once by the outer pause's whole span. A meter opened inside a
  pause is not paused by it. A pause outside an attempt has nothing to pause.
- **The known limit: reflection reaches the key.** The refusals stop a key anyone can name, not code
  that reads its owner's reference to it. The turn runs in its owner's process, under the same
  authority, and the kernel's reflection works there: `thisContext` and its `sender`, `receiver`,
  `home` and `tempAt:` walk to the owner's activations below and around the limited block and read
  their temporaries, `Exception >> signalContext` hands a handler the signalling activation, and
  `instVarAt:` and `basicAt:` read the slots of any object the turn reaches (the access barrier lets
  an owner's process read its own region; `Actor current` answers a runtime-protected reference,
  which reveals nothing). Code inside a keyed limit that finds the key so can pause or charge its
  own meter. Closing it needs a rule of reflection — the context primitives refusing an activation
  outside the limited block to code inside it, and the owner keeping the key in no object the turn
  can reach —, which changes §28.1's reflection and is no part of this amendment: a recorded gap of
  TESSERA's profile (ADR-T01 G item 3, H's security layer), to be closed with the security layer or
  by a decision of the administrator.
- **The owner's obligation: nothing overridable inside the pause.** Inside `uncounted:key:` the
  owner runs only code it controls: it sends nothing that may dispatch to an application method —
  `class`, `isKindOf:`, `=`, `hash`, `size`, `do:`, `instVarAt:` and every other message to an
  object the application made or chose —, since an application class overriding it with a long loop
  would run uncounted, bounded only as "What bounds an uncounted region" says; anything that might
  dispatch so it runs counted, outside the pause. The kernel's send-free reads serve such a walk
  where they exist (`SystemChange class >> classOf:`, row `objectClassOf`; `Behavior class >>
  superclassOf:`, row `behaviorReadOf`). TESSERA's home meets the obligation on its side (ADR-T01).
- **A handler outside the pause.** A handler search that moves below a pause's activation — to ask
  an `on:do:` frame below it, or to end at an abort boundary, a scope boundary or the bottom of the
  stack — ends the pause at that step, as an unwinding through it would (`Process::end_pauses_above`
  from the `HandlerSearch` frame's step). So no application handler, `handles:` predicate or default
  action runs uncounted while the pause's frames are still on the stack; a resumption back into the
  block finds its meters counting, and the bracket's end then finds no pause and does nothing. An
  exception signalled inside the block that no handler inside it handles therefore ends the pause, a
  Warning or Notification included: the owner handles inside the block what its block signals. Code
  the owner's block itself calls — a send to an application object — runs inside the pause: the
  owner calls none.
- **The charge.** `Transaction chargeSteps: aCount key: aKey` (row `transactionStepCharge`) counts
  `aCount`, a non-negative SmallInteger, as further steps of every live meter carrying `aKey`,
  paused or not: its `limit` falls by `aCount`, saturating at zero. When that reaches a meter's
  limit — `limit` at or below `Process.steps`, or at or below `paused_at` for a paused meter — the
  attempt ends at the charge by B.12's abort (`abort_step_limit`: reason `#stepLimit`, no handler,
  `ensure:` or `ifCurtailed:` block inside run, a cancellation already unwinding wins); otherwise it
  answers `nil`. Inside a pause of the same key a charge counts all the same and may end the
  attempt: the pause takes the block's steps off the meter, while a charge is the owner's explicit
  count (the home charges after its walk, outside the pause, but the order is defined). Outside a
  transaction's attempt, or with no live meter carrying the key, it does nothing and answers `nil`.
- **The clamp.** With pauses and charges the innermost live meter's limit is no longer the least, so
  each meter keeps `floor`, the least limit of the meters at or below it that count, recomputed over
  the record's few meters when a meter opens, a pause begins or ends, or a charge lands.
  `Process::step_limit` stays one load and one compare — the innermost live meter's frame, then its
  `floor` — and drops the dead meters above it as before; the live meters are still a prefix, since
  a meter opens above every live one after the dead ones above them are dropped. With every live
  meter paused it answers none and the attempt's mode runs unclamped. The refusal of family-starting
  rows asks for a live meter, paused or not (`Process::has_live_meter`): it stays as it was.
- **Re-reading the clamp.** Every change that can lower the least limit answers `Step::ModeSwitch` —
  `transactionStepLimit` (as before), `transactionStepPause`, `transactionStepResume`,
  `transactionStepCharge`, and the handler search's step that ended a pause —, so that `run_for`
  reads the least limit again before the next step, as after `stepLimit:during:`'s entry. A meter
  whose frame ends only raises it; the dispatch then comes back at the old limit and reads it again
  (H3's path). J3's compiled attempt mode thus inherits one rule: the budget it takes is clamped at
  each dispatch, and a `ModeSwitch` ends the dispatch (ADR-036 D.3). The compiled attempt mode, as
  built, keeps it, and nothing on main changes.
- **What outlives the limit** (*amended 2026-12-28 for ADR-T01 B.4 and C.8, TESSERA*). A discarded
  attempt contributes nothing but "the explicitly specified reporting and irreversible
  identity-reservation effects" (§16.1). TESSERA's home needs one of each: the number up to which a turn
  took OIDs, which are never given out again, and the record of the rejection with which the home ends
  the turn. An exception's escape schema could carry both, as it does where a turn ends by itself, but
  an exception passes the handlers and cleanup blocks of the turn's code, and at a limit there is none.
  So the reporting of the abort at a limit may carry one value.
  - *Who.* `Transaction class >> privateKeep: aValue key: aKey` (row `transactionKeep`) and
    `privateKeptKey: aKey` (row `transactionKept`), private messages for TESSERA's home, no part of a
    transaction's protocol. Whoever sends them all the same needs the key of a live step limit
    (`stepLimit:key:during:`), so it learns nothing about an attempt that it did not limit itself.
  - *What.* A SmallInteger, or the bytes of a completed `ByteArray`, at most 2 MiB, copied out of the
    heap when they are kept: never an object, so nothing that the attempt allocated is in anybody's
    hands afterwards, and reading makes a new `ByteArray`. No memory for the copy ends the attempt as
    its logs' exhaustion does.
  - *What it tells.* What the code inside chose to write, no more than an escape schema's field of kind
    `#immutableBytes` tells of an attempt that an exception ends. Like that field it is computed from a
    view that no serialization has validated: at a limit nothing validates the reads. The home's are of
    storage that its actor owns, so they need none; that is its obligation, as with `uncounted:key:`.
  - *How many.* One a record (`Attempt.kept`), replaced by the next, but not by one under the key of a
    limit further inside: code inside a turn that opens a limit of its own takes nothing from the home.
    The key, an oop, is traced with it.
    `abort_step_limit` moves it to `Process.kept`, one a process, which holds it until the key's holder
    reads it, once, or a later limit replaces it, or the process ends. Inside the attempt it is read as
    often as it is asked. A key that the attempt itself allocated goes with it, and the value too; so
    does one that a child layer allocated, where that layer is discarded (`discard_layer`).
  - *A retry* starts with an empty record: a retried attempt has kept nothing, and it hands nothing to
    the next one. *A commit, an exception's crossing and a cancellation* drop it with the record.
  - *A child layer* (`atomicNested:`) is of the same attempt. The undo log knows nothing of the value,
    so the discard of a layer leaves it. That is its purpose: an OID that a discarded child took stays
    taken.
  - *A family's member* never has a meter, and a family does not start under a live one: nothing is kept
    there, nor in a rule, in Level 0 (a guard) or outside a transaction.
  - `TransactionFailure` keeps its fields, and the layout its version. Misuse is `InvalidArgument`: in
    the body another value, one not completed or too large a one, at the send a refused key.
- **What bounds an uncounted region.** No separate cap: a meter that does not carry the key keeps
  counting, so an owner that wants its own work bounded opens one around it — keyless, or under a
  second key it never pauses — whose limit ends the attempt as any limit does. Without one a pause
  is as bounded as the owner's code: the quantum still preempts it, so the scheduler stays fair, and
  a pause that runs forever runs until the attempt's process is cancelled (`Task cancel`, a
  session's stop), which rolls the attempt back as B.7 does. TESSERA's home pauses only its own
  walks over objects that the application's counted steps made, and charges each by R5.5's column
  after the walk.
- **Misuse**, in B.12's classes: `InvalidArgument` for the argument shape — in the body a count that
  is not a positive SmallInteger (a limit) or not a non-negative one (a charge), a block with
  arguments; at the send a refused key —, and `TransactionEffectError` for `stepLimit:key:during:`
  outside a transaction's attempt (in the body) and inside a family member (at the send), as for
  `stepLimit:during:`. `uncounted:key:` and `chargeSteps:key:` outside an attempt evaluate their
  block or do nothing, since a pause and a charge have nothing to end there.

*Amended 2027-01-01, **a limit on what a run allocates** (for TESSERA's T88):* a primitive is one step whatever its
length, so a limit on steps says nothing about memory: 1,000,000 steps can copy an Array of 100 slots 909,085 times, and
one `Array new: 10 ** 9` ended the whole process (D199). `Transaction allocationLimit: aByteCount during: aBlock`, and
with `key: aKey`, is a second bound beside the one on steps, with no default. The two nest in either order.

- **What counts.** The words that the process allocates while the block runs, header included, alive or not: what
  `Heap::alloc_stats` counts for the worker at each allocation anyway. So the runtime's objects for the process count too
  (contexts, an interned Symbol), and so do those of an `atomicNested:` layer that is discarded. What the session's tables take
  when one of them grows just then, those of the Symbols and of compiled code, is nobody's
  (`Heap::outside_run_limit`). The limit is a number of bytes, as `--heap-limit` is, of which whole words of eight count. Memory
  outside the heap does not, but for the stacks: the logs, the working memory of large Integers, what `privateKeep:key:` keeps.
- **The process's two stacks** count by their greatest height (`Attempt::charge_stacks`). An endless recursion allocates
  nothing, and nothing but a limit on steps or the stacks' own bound (1 GiB; ADR-003) ended it: after 1,000,000 steps they held 66
  MiB, and 620 where each activation had 250 arguments, out of an Array in one step. A meter of words keeps the most bytes in
  use that it has seen, and what they grow above that lowers its limit. So a recursion that ends is paid for once, however
  often it is made, and each limit, one inside another too, pays from its own beginning. What the stacks give back is not
  given back.
  - *When.* After each dispatch of a limited attempt, one compare for a meter; a push asks nothing, and where the storage
    lies, how large it is and who runs, the interpreter or compiled code, makes no difference. Without a limit nobody looks.
  - *How late.* `run_within_allocation` makes a dispatch of at most 1,024 steps (`LIMITED_STEPS`, the executors' longest quantum),
    whatever the quantum is. An activation takes two steps at least and has 160 bytes and its slots, so it is 512 activations
    late at most: 1.1 MB with 250 slots, and TESSERA's code has 256 at most. The compiler allows 65,535, half a megabyte each,
    and a recursion of 60,000 took 512 MiB under a limit of 192. The stacks' own growth, to four times their length at
    most, ends a dispatch as well, and bounds that.
  - *What is free.* The first MiB above the height at the beginning (`STACKS_FREE`). A look between steps falls where the quanta
    end, so without that the end of an ordinary run near its limit would depend on them.
  - *A pause.* What the stacks grow in `uncounted:key:` does not count, but what still stands when the limit counts again does.
  - *TESSERA's largest turn.* With 10,000 closures in contexts of 250 slots, 309,000 Integers of 4,096 bits and 4,096 activations of
    250 slots at once it needs 185.8 MiB, 7.4 of them for the stacks, of the 256 that its homes allow.
  - *The storage* goes back to the system when a run ends at either limit, as after the signal for the stacks' bound.
- **Where it is compared.** Never at an allocation that finds room in its chunk, in the runtime or from compiled code, whose
  sequences are as they were. `Interpreter::run_within_allocation` gives the heap the words left before a dispatch
  (`Heap::limit_allocation`) and takes the count back after it. In between the heap compares where `reserve` has to open a
  chunk, which is where every large object goes, before a chunk is taken and before a collection is led. Without a limit
  that is one compare for a chunk, and a dispatch of an attempt without meters is as before.
- **A large request is refused before it is served**: by `reserve`; for a length beyond any object's by `alloc_with`; for the
  product of two large Integers by `Heap::could_hold_bytes`, which is asked before anything is computed; for a shift by the
  allocation that precedes it. A primitive that builds many objects is refused at the chunk that it may not open.
- **How far a run can be past it** when it ends: the next dispatch begins with a compare of the exact count, and within one
  dispatch there is only what was left of the attempt's chunk and of the committed one below it, each at most
  `CHUNK_WORDS`: 131,072 words, 1 MiB (`RUN_LIMIT_OVERSHOOT_WORDS`). A block that has passed its limit never answers, for
  its end is compared too. So *whether* a run ends at its limit depends on what it allocates alone, and not on chunks,
  quanta, workers or collections; only *when* does. Of a run whose stacks grow by more than a MiB that holds to within what
  they grow in a dispatch.
- **The refusal** is `AllocError::RunLimit`, and in the interpreter an error of its own, `VmError::AllocationLimit`: the places
  that answer a want of room themselves (a failure's export, the delivery of a minimal failure, a lease's
  `ResourceExhausted`) match `VmError::Allocation` and pass this one on. The dispatch turns it into the end, cuts the scratch
  holder back to its length before the steps, and nothing of the step is signalled. As a guard the heap notes that it refused,
  and an attempt whose refusal was answered by something else ends where its next dispatch would begin.
- **The end** is the step limit's, through the same function (`abort_at_limit`): frames dropped without their cleanups, the
  attempt rolled back with its layers, no retry, the reserved failure at the `atomic:` send, the kept value moved to the
  process, a cancellation already unwinding wins. Its reason is `#allocationLimit`, its tag `#AllocationLimitExceeded`,
  and `TransactionFailure` answers `isAllocationLimit`. New is that it can come within a step. What the step had begun lies in
  the frames and the attempt. That a process goes on after it as before was tried with a refusal in every allocating step of
  some thirty kinds of run (`tests/transactions.rs`).
- **The heap's limit ends with the attempt**, in `rollback_attempt`, through which every attempt goes that does not commit:
  at either limit, for an exhaustion, an exception, a cancellation, a transfer out of it and a retry. An attempt may end in the
  middle of the steps that the heap was limited for, in a primitive (`transactionStepCharge`, `transactionLimitsRead`), and
  what follows in the same steps, the failure's delivery or the next attempt, is no part of the run. At a commit no limit
  is left, since each has ended with its block. The dispatch takes a refusal for the attempt's end only while there is an
  attempt with a limit; any other ends the process, as an error of a step does. So a transaction's expression never answers
  the failure that it should have signalled.
- **The meter** is a `StepMeter` with a limit in words, on a clock of its own (`Attempt.words`), which moves while a
  meter of words counts. It shares the key, `uncounted:key:`, `privateKeep:key:` and the floors. What the key's holder
  allocates in a pause does not count, and there is no charge for it. Unlike a meter of steps it does not end
  with its block's activation: the heap does not see that, and would refuse what follows the block in the same dispatch. So
  the message sends `privateLimitsRead` (row `transactionLimitsRead`) in an `ensure:` block, on every way out; that drops the meters
  whose blocks have ended and answers `Step::ModeSwitch`. It is no way out of a limit whose block still runs, so it takes no
  token and everybody may send it.
- **A write-once rule** (§4.9.5) that the block's code is the first to need runs in this process and attempt, so both limits
  hold in it. Until this amendment the one on steps was not read while a rule ran (`run_unusual`), and an endless rule
  went past it. At the end the rule's frame takes the evaluation back, and the next read evaluates it anew.
- **Children.** None is started inside the limit: a family's members are refused as under a step limit, with
  `TransactionEffectError`, and futures, tasks and task scopes as in every transaction. Inside a member the message is refused.
- **Misuse** is that of `stepLimit:during:` and `stepLimit:key:during:`.
- **Left out.** A limit in the chunk in hand (its end moved down to the limit) would make the refusal exact at every allocation.
  It would have cost a second end in every allocation frame, for its resumption to compare, and the run's end is exact without it.

### C. Rollback coverage (§16.2, §17, §3.4.1)

§3.4.1 sorts storage by who can hold access authority: immutable storage is untracked, owner-only
storage gets rollback coverage only, shared storage gets rollback coverage, conflict detection
and validation. The class of an access follows from the authority it is made under and is fixed
for the attempt: region creation, conversion and transfer are refused inside it (H).

**C.1 How handlers switch (ADR-015 §4).**

- Two modes, `Plain` and `InAttempt`, implement `mt_authority::mode::AccessMode`. Everything a
  step reaches is generic over the mode and instantiated twice: `exec::step::<M>` and
  `exec::exec::<M>`, `Interpreter::send::<M>` (every send, `perform:`, and every send a native
  frame makes, `step_native::<M>`), the unwinder's handler search, and the call of a primitive.
  `Interpreter::run_for` reads `process.txn` once and loops `step::<Plain>` or
  `step::<InAttempt>`.
- The mode changes only where an attempt begins or ends — `atomicRun` (B.4), the boundary's commit
  (B.5), its rollback after an abort or a cancellation (B.7, L.4), a cancellation delivered at a
  retry point (B.6) —, and each of these ends its step with `Step::ModeSwitch`, a step result
  internal to `run_for`, which re-dispatches before the next instruction without ending the
  quantum. The next
  instruction therefore always runs in the new mode — not one instruction late, as a switch riding
  on the `yield_requested` check would be, since a send's step returns through `Exec::Control`
  and skips that check (Context). `Step::ModeSwitch` never leaves the interpreter: besides
  `run_for`, `Interpreter::run` (which loops `step` until a step ends the run, `lib.rs`) absorbs
  it and goes on, and the public `Interpreter::step` reads `process.txn` on each call, dispatches
  to `step::<Plain>` or `step::<InAttempt>` and answers `Step::Continue` for a switch. That
  one-step API is what `mt-interp/tests/image.rs` and the boot loop drive directly, and C.10's
  harness is modelled on it; neither sees the new variant.
- A primitive whose behaviour depends on the mode has two instantiations in the registry
  (`PrimitiveEntry.fun` and `fun_in_attempt`); a mode-independent one has one. `send::<Plain>`
  calls `fun` with no transaction test at all; `send::<InAttempt>` applies H.1's gate and calls
  `fun_in_attempt`, or `fun` where there is no second. `at:put:` and every other primitive access
  thus pays no attempt test in ordinary execution (ADR-015 §4, D14), and a bulk primitive knows
  its mode statically.
- In `Plain` every barrier function is today's code: owned accesses keep ADR-002's fast path (two
  loads and a compare, then a relaxed access), shared ones their versioned protocol. `Plain` holds
  no reference to the attempt record, so no ordinary access can test it.
- `InAttempt` wraps `&mut Attempt`: `write_owned` appends to the undo log before the store (C.2);
  `read_shared` and `write_shared` run TL2 (D.3, D.4); owned reads are the same plain loads; its
  safepoints are `Plain`'s.

  *Amended 2026-12-06 (ADR-T01 H14, TESSERA):* an owned read stays a plain load in both modes, but
  the barrier first tells the mode of it, `AccessMode::read_owned(heap, tag, oop)` (C.12):
  `Plain`'s is empty and inlined away, so ordinary execution's code is today's; `InAttempt`'s tests
  the record's flag and records out of line only while the attempt records.
- What `epoch_store_hook` stood for is done by the `InAttempt` arms (C.2, C.3) and the entry
  checkpoint (C.4); the hook and its call sites go. The trusted accessors are C.11's.
- Verification: D.9's dispatch-bound benchmark of `Plain` against e4b4bfb, within noise, over a
  loop of `at:put:` primitive accesses as well as bytecode accesses.

**C.2 Owner-only storage: the undo log.**

- Covered: writes to storage one execution alone can access (§3.4.1's second row) — process-owned
  storage, the actor-owned storage of the running turn, process- or actor-owned storage the
  process holds an exclusive *ordinary* borrow of, the `Granted` cells of a `SharedStorage` it
  borrows exclusively under an *ordinary* grant (ADR-018 B.5), the fresh storage of its allocation
  leases, and the attempt's own allocations wherever they live, a shared region included (J.7).
  Storage lent under a transaction-local grant keeps its class (§3.4.1: "stays in its class";
  M6), and objects of a shared region are shared storage for every access but the allocating
  attempt's, a borrower's included (D.3, J.6).
- The attempt's own allocations are recognised by address: the record keeps its chunks' address
  ranges (`Attempt.chunks`, refreshed after a collection, which moves them), so the `InAttempt`
  paths test "allocated by this attempt" with a range check (since slice WS-J3a the range of the
  last hit, then a binary search over the ranges, which the heap answers in address order; its
  amendment below). Such an object is written in place
  and read plainly, and needs no undo entry, since a discard takes it away.
- An undo entry is `(target, unit, old)`: the object, the physical unit — a pointer slot, or the
  64-bit word of a byte or word object that a byte or word write changes — and its old contents,
  read just before the store under the authority the store was checked under. The log is a
  vector; replay walks it backwards with trusted stores.
- A direct-mapped filter of 64 entries keyed by `(identity hash, unit)` skips re-logging a unit;
  a miss logs again, which is harmless because a backward replay restores the oldest value last.
  The filter holds oops and is cleared at every collection. (Harmless for the values, not for the
  log's size: slice WS-K71's amendment backs the filter with an exact index, so a unit is logged
  once per segment.)
- No read-set entry, no orec, no validation, no conflict detection (§3.4.1: "should not").
  Authority that comes back during the attempt is compared once, when the attempt takes it, and
  may extend `rv` (amended by slice WS-RA, below).

  *Amended 2026-12-06 (ADR-T01 H14, TESSERA):* still none: owned storage takes no read-set entry
  and no validation. An attempt whose code asked may list the owned objects it read (C.12), a
  record of what it observed, never validated and never a cause of a retry.
- Structural mutations of owned storage are refused rather than logged: `basicResize:` (H.2).

**C.3 Lexical variables and captured cells (§17.2).**

- Temporaries of frames created inside the attempt (their epoch is the attempt's) need nothing: a
  retry drops those frames, an abort unwinds them.
- A store into a temporary of a materialised `Context` whose frame is older than the attempt (a
  smaller epoch), or dead (its `GENERATION` stale; conservatively), is undo-logged like an object
  slot: `StoreOuterTemporary` into the defining contexts of the `atomic:` block and of blocks
  created earlier, and `contextTempAt:put:` (C.5). §17.2's example follows: each retry starts from
  0, success leaves 1, final abort 0 (R-17.2-01).
- `Interpreter::materialise` allocates the `Context` of a frame older than the attempt outside the
  attempt's chunks, because the frame's temporaries move into it and must survive a discard;
  contexts of the attempt's own frames are tentative.
- The no-physical-snapshot rule: in ManyTalk a lexical cell is never shared by two processes —
  captures are snapshots, and neither live shared nor borrowed bindings exist (D28, ADR-018 B.9) —
  so replaying a context slot overwrites nobody's write. A mutable cell shared across processes is
  a `SharedStorage` cell or a shared-region slot, which an attempt never writes in place (D.4):
  an abort writes nothing there, and another process's write between the attempt's read and its
  abort stands (F-34.3-198).

**C.4 Dynamic bindings, process-local state, the allocation domain (§17.3; F-34.3-014).**

- The entry checkpoint copies `Process.dyn_bindings`, `proc_local`, `authority.alloc_stack` with
  `alloc_authorities`,
  `reserved_exhaustion`, `cancel.mask_depth` and the length of `handlers`; a retry and an abort
  restore them wholesale after dropping frames. These are per-process vectors that only their
  process writes, so the restore overwrites nobody's change. The process's name (the `Process` object's
  `NAME` slot) is not among them since the amendment of 2026-12-30.
- A commit keeps the current values ("only to the extent permitted by their ordinary lifetime
  protocols", §17.3); a `value:during:` inside the attempt has restored its binding through its
  `ensure:` already. A retry runs no `ensure:` blocks, so a binding or an `allocateDuring:`
  selection established inside the attempt is undone by the restore (the `AllocateDuring` frame's
  hook restores the depth on the way).
- The cancellation request word is not snapshot data (§16.7.2; B.6).

**C.5 Reflection (§17.4; F-34.3-010).**

- `instVarAt:put:`, `basicAt:put:` and `contextTempAt:put:` go through the mode: owned targets are
  undo-logged, shared ones join the redo buffer; reflective reads see the attempt's view, its own
  redo first.
- Activations a retry or an abort discarded have stale generations: their contexts can be neither
  returned through (`CannotReturn`) nor resumed. A context reified inside the attempt and stored
  into older storage is undone with that store and never crosses the boundary (L.3).
- The corpus has no continuation-changing reflection (no `jump:`, `resume:` or `pc:` on a
  context), so nothing more needs refusing; `thisContext` reads are process state.

**C.6 Allocations (§29).**

- A program's allocations inside the attempt are tentative: committed by relabelling, discarded
  by marking (B.5, B.6). Allocation into an existing region selected with `allocateDuring:` — an
  `OwnedRegion`, a lease's fresh storage, a `SharedRegion` (J.7) — is tentative alike (§16.6).
- The runtime allocates outside the attempt's chunks what must outlive it: interned Symbols
  (`Interpreter::intern`: an interned Symbol is runtime metadata and survives an abort
  harmlessly), the contexts of older frames (C.3), the reserved `TransactionFailure` (L.7), the
  export's description and the reconstruction (L). `AllocRequest` gains `outside_attempt`, which
  allocates in the worker's committed frame. So does the copy that a process keeps of the name it
  gives itself (amendment of 2026-12-27): another process may read the name before the commit and keep
  it. An abort leaves the name (amendment of 2026-12-30).
- Allocation-lease quota charges are refunded at a discard: the record keeps what its allocations
  charged, per lease (`Attempt.quota`), and a retry or an abort credits it back without
  allocating. A quota's exhaustion is application-visible (`ResourceExhausted`), and a discarded
  attempt contributes no application-state change (§16.1), so internal retries (§16.5) must not
  wear a lease down.

**C.7 Hashes and identity reservations (§2.5; F-34.3-008).** Identity hashes are assigned at
allocation from the worker's address-free stream and never change (ADR-001); a value's hash is its
completion hash. A hash observed inside an attempt is therefore definitive: the object keeps it
after commit, and a discarded object takes it away. No corpus primitive exposes numeric IDs in
M5; one reserved inside an attempt would be consumed and never re-issued — `IdTable` drops it with
its object and the counter never moves back (`mt-heap`'s property tests) —, which §2.5 permits.

**C.8 Value evolution and safe callables.** Replacing values in an owned container or a
`SharedDictionary` inside `atomic:` is ordinary transactional state (F-34.3-124); establishing a
descriptor or declaring a class is refused (H; §28.6.4). Safe callables (§6.9.10): construction
allocates the handle and its template tentatively (a retry or an abort discards them,
F-34.3-155); snapshot reads of shared locations are transactional reads; invocation runs in the
caller's attempt without a boundary; an operation forbidden in a transaction stays forbidden
through a callable, because the gate is per primitive (F-34.3-154); a handle allocated in the
aborted attempt never crosses its boundary (L.3, F-34.3-156).

**C.9 Shared and immutable storage.** Shared storage: D. Immutable storage — completed values,
read-only identity objects (tag 1), sealed bindings and class-side slots — is untracked: plain
loads, no orec, no log (§3.4.1's first row); a write fails with `ImmutableError` as outside.

**C.10 R-3.4.1-01 in the Rust harness.** `mt-conformance/tests/tx_rows.rs`,
`owner_only_access_records_rollback_state_only` (`RowTest::run_seeds(64, …)` under both
executors), boots the kernel image as `mt-interp/tests/image.rs` does and runs, in one process,
an attempt that writes an owned Array's slot twice and reads it, writes an object it allocated
itself, writes a cell of a `SharedStorage` it holds an ordinary exclusive borrow of (a `Granted`
cell), reads and writes another storage's cell, a shared-region object's slot and a `var` class
variable, and holds at `#atomicBeforeCommit` under a script. `Attempt::census()` — counts per log
and per storage class, available in every build — must show undo entries for the owned slot
(logged once) and the `Granted` cell only, none for the attempt's own object, read-set entries
for the shared reads only and redo entries for the shared writes only. After the release the
commit leaves no record, and the same code outside `atomic:` creates none.

**C.11 Trusted accessors inside an attempt.** The runtime's trusted accessors (`rt_slot`,
`rt_set_slot`, the barrier's `*_trusted` functions) bypass the mode. Inside an attempt they may
touch only objects the attempt allocated and runtime bookkeeping that §16.7.2 keeps out of snapshot
data (scheduler, ledger and table state, the symbol table under its lock, a handle's outcome slots,
which only settlement writes); every write of storage older than the attempt goes through the mode
(undo or redo), and so does every read of a shared location. WS-T1.4 audits the call sites (about
370 `rt_slot` and 350 `rt_set_slot` in 29 files): each becomes a mode call, or the explicit
`rt_set_bookkeeping_slot` with its reason, and in debug builds `rt_set_slot` refuses, inside an
attempt, a store into an object outside the attempt's chunks. Two sites the audit changes:
`begin_signal`'s `signalContext` store into an exception older than the attempt is logged through
the mode, so an abort restores it instead of leaving a discarded `Context` in it (§17.4, §19.5);
`globalAt` reads a `var` binding through `read_shared`, so the attempt sees its own redo and
records the read (§16.3). The audit holds `Plain` to the same rule for reads: outside an attempt a
trusted read of a shared location — a region-0 object's slot, a `var` binding, a shared region's
object — goes through `Plain`'s versioned read (D.2), so that it never observes a commit in part
(§3.4); `globalAt`'s read is one. J.3's audit of `resolve_object`'s callers covers region 0's
objects as well as shared regions'.

**C.12 Owned reads** (*added 2026-12-06 for ADR-T01 H14, TESSERA*). TESSERA v1.6 §1.3 makes a
turn's dependency set each published object of the turn's own home that it read, tested or stored
into, once; the home's objects are its actor's owned storage, which C.2 tracks for rollback only,
and the administrator decided (2026-12-05) to keep a read set of the own home's objects only.
`Transaction recordReads` (row `transactionRecordReads`, effect `processState`, transactional)
makes the running transaction's attempt record, from then until it ends, the distinct objects
whose contents its code reads as owned storage; `Transaction readObjects` (row
`transactionReadObjects`, the same classes) answers them as a fresh Array, each once, in the order
of their first read — a snapshot, allocated as `writtenObjects`' Array is (the attempt's own).
Outside a transaction's attempt — no record, broader Level 0's chain record, the `afterCommit:`
blocks — the one answers nil and the other an empty Array. Both selectors are corpus choices.

- **What is recorded.** The barrier calls the mode's `read_owned` wherever its dispatch admits a
  read as owned (`Admit::Owned`): `read_slot`, `read_byte`, `read_word` and `read_bytes` — every
  bytecode slot read and every primitive's element read (`at:`, `instVarAt:`, `basicAt:` over
  pointers, bytes and words, a byte object's contents for `=`, `hash`, printing and copies) — and
  `resolve_object_in` for a whole-object read (the owner's verdict, a lease's, a range's, on the
  fast path and the slow one: `shallowCopy`, a graph a primitive authorizes). A primitive that
  reads an object with trusted loads after authorizing a write of it says so
  (`read_owned_trusted`: `byteBufferReplaceFrom` copying a buffer within itself). The attempt's
  mode records the object unless it is the last one asked about, of tag 1 (a completed value or
  read-only identity object: immutable storage, untracked, C.9 — TESSERA's staged objects of
  other homes are such values), of tag 0 (runtime-protected), or the attempt's own (C.2's range
  check over its and its open layers' chunks). Shared storage never reaches the hook: its reads
  are D.3's, in the read set and validated.
- **What the barrier does not see, and why it need not.** (1) An object's shape — its class,
  size, format, identity hash and read-only bit, read from the header (`class`, `basicSize`,
  `isReadOnly`): no `become:` exists, `basicResize:` is refused inside an attempt (H.2), and code
  modification is refused there (B.10), so a home's object keeps its shape across the turns that
  run in transactions; a test of an object's class reads no contents. (2) Identity: `==` and
  `identityHash` read none. (3) The interpreter's own reads of activations and code — Contexts
  and outer temporaries (tag 0), closures, methods, literals, bytecodes (`rt_slot`) — are no
  object contents of the program's. (4) Sealed bindings and globals (`read_binding`; code
  metadata, C.9) and `var` bindings (shared, D.1). (5) A primitive's trusted reads of an object
  it authorized a write of: `byteBufferReplaceFrom`'s self-copy is told; `StringBuilder`'s
  append reads the builder's slots after their write authorization and writes them, so
  `writtenObjects` lists it. (6) Compiled code's inline loads and family members' reads: none
  while recording, below.
- **The JIT.** Compiled `InAttempt` code (ADR-036 D.3) loads owned slots inline, past the hook,
  in both backends. A recording attempt runs interpreted instead of compiled code getting the
  hook: the row answers `Step::ModeSwitch`, which ends the compiled run that sent it (the
  helper's `EXIT_RESULT`; compiled callers left on the stack resume interpreted), and
  `Interpreter::run_in_attempt` enters no compiled code while the record is on — one load of the
  flag per dispatch with the JIT on. Only recording attempts pay, never `Plain` or another
  attempt; TESSERA's turns are short and bounded by B.12's limits. Giving compiled code the hook
  would change both backends' code generation of main's JIT for one branch's use.
- **Families.** While the attempt records, `collectionRun` and `reductionRun` are refused with
  `TransactionEffectError` before effect, as under a step limit (B.12), and `recordReads` inside a
  family member is refused too: a member runs in its own process under its own record, handed in
  to the family (ADR-020), whose reads of the parent's objects would never reach the parent's
  owned reads; handing them in would order the members' first reads by their interleaving. A turn
  that evaluates under a step limit refuses families already.
- **Level 0.** Restricted Level 0 speculates outside transactions only, and the rows, process
  state, are guards in a speculative attempt (ADR-022 C.4). Broader Level 0's chain mode never
  records (a constant of the mode), and its record is no transaction's (`Process.txn` none):
  there the rows do nothing. Inside a transaction under either flag the attempt records as
  without it.
- **Cost.** `Plain` is unchanged: its hook is the trait's empty default, inlined away, and so is
  the speculative mode's. Inside an attempt that does not record, an owned read adds the record's
  presence and one load of its flag, two predictable branches; the rest is out of line
  (`record_owned_read`, cold): the last-object compare, the tag and range tests, then one lookup
  in the index by identity hash. No address keys anything but `last`, so a moving collection
  rehashes nothing (M), and a recorded object's hash never changes — only a value's completion
  changes one, which inside an attempt meets only its own construction storage (J.7), never
  recorded. About 20 to 40 bytes per recorded object (the vectors' growth slack included);
  TESSERA bounds a turn's dependencies at 10,000 (Appendix A), and the tests answer 20,000.
- **Growth.** Each of the record's vectors and its index grows with `try_reserve`; a growth that
  fails records nothing and answers `Conflict::Exhausted`, the witness exhaustion of ADR-020 F.6:
  the attempt ends without a retry, delivered as F.6's outer exhaustion is.
- **Lifetime.** The record's: a retry or an abort drops it, so a retried block records only if
  it asks again, and nothing the code under it runs turns it off. An `atomicNested:` layer's merge
  or discard keeps the reads made inside it — what the layer read decided what it did, as a
  discarded layer's shared reads stay its failure witness (ADR-020 B.2) — and keeps recording on
  when the layer asked: the recording flag is the attempt's, not the layer's, so discarding an
  `atomicNested:` layer that sent `recordReads` does not stop recording. The layer's end forgets
  `last`, which may lie in a discarded chunk.

### D. The shared-memory protocol (§3.3–3.4, §16.3; ADR-006 "TL2-hybrid")

**D.1 Locations and orecs.**

- A `SharedStorage` cell keeps its inline orec (ADR-011 E.2, measured by the spike).
- Every other shared location — a slot of an object of a shared region (J), of an object of
  region 0 (`#globals` instances, objects the boot process allocated), the `VALUE` of a `var` class
  variable's binding, the slot of a class-side `var` instance variable in its class object — takes
  its orec from a striped table outside the heap: `orecs::StripeTable`, one per session beside the
  authority tables (a static table would let two sessions of one OS process, as the Rust tests
  run them, mistake each other's attempt ids for their own), 2ᵏ 64-bit orecs (`--orec-stripes`,
  default 2¹⁸, 2 MiB), the orec of `(object, slot)` at `mix(identity hash, slot) mod 2ᵏ`.
- **Why neither an orec per slot nor one per object** (ADR-006's open layout question): both change
  the layout of exactly the objects that live in shared regions — a word per slot doubles such an
  object and remaps every slot index; a word per object needs a third header word for some objects
  or a hidden slot that every size computation subtracts — and every primitive, the compiler's
  slot indices, the collector, image I/O and region 0's class objects would have to know which
  layout an object has. A stripe needs nothing of the object: the identity hash is
  address-independent (ADR-001), so a stripe survives collections and saves, a read-set entry for
  it holds no oop and the table is never traced; byte and word objects stripe by their 64-bit
  units. The granularity is per slot up to collisions, and a collision is a false conflict — a
  validation failure or a brief wait — which §16.7.1 permits ("may conservatively invalidate") and
  the table's size bounds.
- **Cost, argued from the spike** (`spikes/versioned-cell`): the protocol is the versioned-cell
  protocol with the orec on another line. An L1-resident read executes the same loads (0.76 ns
  single-threaded); a cache-missing read may pay a second miss, where the 16-byte cell paid 2.5×
  the same-footprint baseline.
- **The measurement that decides it**, WS-T2.0, run before M5.0 because its fallback changes
  `global_binding`, whose layout M5.0 fixes at version 7: a striped variant in
  `spikes/versioned-cell` over its workloads — single-thread L1 reads and writes, 1 M-location
  memory-resident reads at 1 to 16 threads, the global-binding pattern, and the 8-read/4-write
  transaction's abort rate over 1 024 and 1 M locations with 2¹⁶, 2¹⁸ and 2²⁰ stripes. It passes
  when reads stay within ADR-006's adopted budget (≤ 1 ns single-threaded L1, ≤ 2 ns per thread
  with 16 readers in the global pattern) and within the spike's recommended memory-resident budget
  (≤ 3× the same-footprint relaxed load; `RESULTS.md`, "Recommended budget"), and false aborts
  stay below 1 % over 1 M locations at the default size. Otherwise the default grows; only if no
  size passes do `var` bindings take the inline orec ADR-011 E.3 planned (`global_binding { KEY,
  VALUE, OREC }`), shared regions keeping stripes — a layout M5.0 then fixes at version 7 instead.
  Evidence records the result before M5.0 lands.
- **The result** (WS-T2.0, 2026-10-20; Evidence): no size passes — an L1-resident striped read
  costs 1.24–1.26 ns and 16 readers pay 2.4–2.7 ns per thread at every size — while false aborts
  stay far below 1 %. So `var` bindings take the inline orec at layout version 7 (A.2), and every
  other shared location but a `SharedStorage` cell keeps its orec in the striped table at the
  default 2¹⁸: slots of region-0 objects, of shared regions' objects, and class-side `var` slots,
  which the fallback does not cover and which measure like striped bindings (2.47 ns with 16
  readers). The administrator confirmed the same day that class-side `var` slots stay striped ("The
  administrator's decisions", item 7).
- Hook 1's padding of hot class-side state onto a line of its own follows only if the measurement
  shows false sharing. WS-T2.0's probe shows it for writers whose locations share a line — 12 ns
  to 1.4 µs per write instead of 2.4 ns, for neighbouring inline cells and for an object's
  neighbouring slots alike, since `mix` gives consecutive slots consecutive orecs — but no kernel
  class declares `var` class-side state (only test fixtures do), so M5.0 pads nothing. D.9 repeats
  the probe on the real layout, and padding follows, at a later layout version, if a corpus
  workload writes neighbouring class-side state from several processes; images are rebuilt from
  sources, so the version change costs a rebuild.

**D.2 Ordinary accesses: strong isolation and sequential consistency (§3.3–3.4).** Every shared
access uses its orec, and every ordinary one is one linearizable event: a read loads the orec
(SeqCst), waits while it is `TxLocked`, loads the value, rechecks the orec and retries on a
change; a write — value validated and authority checked first — CASes `Unlocked(v)` to
`TxLocked(0)`, stores the value (SeqCst) and releases `Unlocked(max(GVC, v) + 1)` without ticking
the clock: ADR-011 E.2's cell protocol as slice 2 built it (`write_cell`; the `TxLocked(0)`
holder id is the slice-2 notes', A.1), now for stripes too. Region 0's single sequentially
consistent loads and stores become this protocol (D.7). Partial publication is never observed
(§3.4): a commit holds every orec it writes before it stores any value and releases them after
(D.5), and an ordinary reader waits while an orec is held. Every orec operation is SeqCst (the
spike's argument: the first orec load compiles to `ldar`, RCsc, not `ldapr`), so SB, MP and IRIW
hold for ordinary and transactional accesses alike (Q.4).

**D.3 Transactional reads.** `tm::read(attempt, location)`:

1. the attempt's own redo entry for the location answers, if there is one;
2. otherwise load the orec: `TxLocked` waits (D.6); `Granted` is reached only by a holder of the
   exclusive grant, because the authority verdict comes first, and under an ordinary grant the
   cell is owner-only for it (C.2; under a transaction-local grant it keeps its class, M6);
   `Unlocked(v)` loads the value and rechecks the orec, repeating on a change;
3. `v ≤ rv`: record `(location, v)` in the read set and answer the value — once: the set holds
   each `(orec, version)` at most once however often it is read (the amendment of slice WS-K71);
4. `v > rv`, the extension, in this order: **sample** first, `s := max(GVC.fetch_max(v), v)` (a
   SeqCst read-modify-write; the lazy clock, ADR-006's adjustment (i)); then **revalidate** the
   whole read set against the current orecs — each entry still `Unlocked` at its recorded version;
   a held, `Granted` or newer orec fails it — and **recheck** that this location still carries
   `v`; only then set `rv := s` and record the location. A failed revalidation or recheck retries
   the attempt (B.6). Sampling after the revalidation, as the first draft had it, lets a commit
   lock, tick and write back between the two: the attempt would then accept that commit's values
   at versions `≤ rv` beside older values it read before (review finding 1).

Why this is sound although ordinary writes never tick. Let P be the sample, the attempt's view
point. A store into a shared location after P is made by one of:

- an ordinary write, which reads the clock after its store (`write_cell`), so after P, and
  releases a version above `s`;
- a commit whose tick follows P, which releases `max(wv, v + 1) > s`;
- a commit whose tick precedes P, which locked every orec it writes before its tick (D.5 step 1)
  and holds them until it releases: a revalidation after P fails on any entry it writes, and a
  later read of a location it writes waits for the release and finds the value final, so the
  commit is serialized before P for every location this attempt reads;
- the holder of an exclusive grant over a `SharedStorage`, in place on `Granted` orecs. An entry
  recorded before the grant fails every later revalidation (its orec is `Granted`, then newer),
  and the return releases `Unlocked(max(GVC, saved) + 1)` — reading the clock after the holder's
  last store, amending ADR-018 B.5's `saved + 1` (`return_exclusive`), which can lie at or below
  an `rv` sampled during the borrow — so a cell first read after the return carries a version
  above every `rv` sampled before the return read the clock, and extends; a sample taken after
  that read follows the holder's stores already;
- a borrower of a shared region's objects, whose stripes have no `Granted` state (a stripe is
  shared by unrelated objects): its writes are never in place — ordinary versioned writes outside
  an attempt, redo entries inside its own (C.2) — so they are one of the first three cases. No
  process writes under a `Verdict::Shared` cached before a grant that suspends it, because grants
  and registrations over a shared region are installed inside a quiescence round that flushes
  every process's `cache_sh` in the same round, the parked and queued ones' included (J.6).

A location read at a version `≤ rv` therefore held that value at P, and the read set describes
one state, the state at P (§16.3; §16.7.2's "one consistent serialization view"); a holder's lock
spans its store and readers wait on it, so no reader sees a value whose write it cannot place.
The classic `wv == rv + 1` validation shortcut is not used (ADR-006's adjustment (ii)).

The window between sample and revalidation lies inside one step, so only the parallel executor
can meet it, and a scripted Smalltalk test cannot reach it: WS-T2.1's unit test
`extension_samples_before_revalidating` drives `tm::read` through a test-only hook that runs a
two-location commit after the sample, after the revalidation and before `rv := s`, and asserts the
attempt retries in each window. `tx_stress` (Q.4) covers the three grant cases: read-only attempts
reading two cells of a `SharedStorage` across an exclusive borrow that writes both; the same over
a shared region's subregion lent exclusively, the borrower writing inside and outside its own
attempts; and a process parked with a cached `Verdict::Shared` across the grant's acceptance,
whose next write must be suspended.

**D.4 Transactional writes.** `tm::write(attempt, location, value)`: the value is validated for
repeated sharing (`BoundaryViolation` inside the attempt) and the authority checked
(`AccessSuspended`, `OwnershipError` inside the attempt) before anything else; then the redo
buffer maps the location — keyed by `(identity hash, unit)`, the entry holding the target oop and
the value — to the value. No orec is touched before commit, and later reads in the attempt answer
the redo value (D.3 step 1). `SharedReference >> at:put:` and slot stores into shared-region and
region-0 objects take the same path.

**D.5 Commit.** An attempt whose redo buffer is empty commits at its last `rv` sample: no lock, no
tick, no validation (its reads describe one state, D.3), only B.10's code-epoch check. Otherwise,
inside one step that neither allocates nor reaches a safepoint:

1. **lock**: CAS each distinct orec of the redo buffer from `Unlocked(v)` to `TxLocked(age)`
   (A.1), remembering `v` — a stripe's in a scratch of the stripes held, which is not searched
   before step 3, when it is sorted (the amendment "A commit does not search its stripes for
   each write") —; an orec another commit holds is settled by age (B.9); a `Granted` orec,
   or a storage or region whose live grants now suspend the write (the storage's `STATE`, a shared
   region's grant count, J.6), fails the commit: authority changed under the attempt (§4.15.6);
2. **clock**: `wv := GVC.fetch_add(1) + 1` (D.8);
3. **validate**: every read-set entry's orec is still `Unlocked(v)`, or `TxLocked` by this commit
   with the remembered `v`; the code epoch is the attempt's;
4. **write back** the values (SeqCst stores);
5. **release** each orec as `Unlocked(max(wv, v + 1))`, a version above its previous one even
   where ordinary writes carried it past the clock (ADR-006's text releases `Unlocked(wv)`, which
   no longer suffices once ordinary writes do not tick).

A failure in steps 1–3 releases what it locked as `Unlocked(v)` — nothing was written — and
retries the attempt. The commit's linearization point is the end of step 3: every orec it writes is
held and every read is current.

**D.6 No orec is held across a step.** An orec is `TxLocked` only inside one ordinary access or
one commit step, and neither allocates, parks nor reaches a safepoint (debug builds assert it with
`NoAllocZone`). Therefore:

- under the reference executor — one worker, preemption only between steps — no process ever meets
  a held orec, and `wait_for_hold` asserts so in debug builds: the single worker never spins on a
  lock a preempted process holds;
- under the parallel executor a waiter spins and then yields its thread for a transactional hold
  as for an ordinary one — the holder is a commit running on another worker, which no ManyTalk
  preemption can stop —, without a bound: a hold grows with the commit's writes, and every hold
  ends (amended 2026-12-24, "A hold is waited for without a bound");
- a `Granted` orec (an exclusive borrow; from M6 a transaction-local grant) is never spun on: the
  authority verdict suspends the access before the orec is read — `AccessSuspended`, a waiting
  access's managed wait (I.2), or §4.16.6's transparent wait (F.3).

**D.7 The orecs of region 0** (ADR-011 E.3; ADR-006 hook 1 and open question 3). Region-0 objects'
slots, `var` class variables (`global_binding`'s `VALUE`, under the binding's own `OREC`, D.1) and
class-side `var` instance variables (`exec.rs`'s class-side path) are shared locations, the first
and the last under stripes, ordinary and transactional alike:
globals and class-side state are fully transactional, with no carve-outs, as §3.4.1 (mutable
global and class-side bindings are shared storage with conflict detection and validation) and
§4.9.1 require — ADR-006's open question 3 is the specification's answer, not a choice. Until
WS-T2.2 brings these locations under their orecs, a write to one inside an attempt is refused as a
staged limitation and a read stays a plain load (R, round 1). Sealed bindings (tag 1) and sealed
class-side slots are immutable (ADR-014): plain loads, untracked, with B.10's epoch compare inside
an attempt. Rebinding a sealed binding is code modification, refused in attempts (B.10, H). `once`
bindings: K.1.

**D.8 The commit clock (ADR-006 open question 4).** Default: one `GVC`; a writing commit takes
`wv := GVC.fetch_add(1) + 1` — an `ldaddal`, which cannot fail, so GV4's pass-on-failure has
nothing to pass —; read-only commits and ordinary writes never tick. The alternative M5 measures:
no tick at commit either (release `Unlocked(max(GVC, v) + 1)` as an ordinary write does), relying on
the lazy clock D.3 needs anyway. The measurement (WS-T2.3; the 16-core machine, release build, an
`mt-conformance` bench over the real `tm` module): disjoint 8-read/4-write commits at 1, 4, 8 and
15 workers and the 1 024- and 64-location contended mixes, each with and without the tick,
reporting commits per second, aborts and read-version extensions per commit. Rule: adopt no-tick
when it at least doubles the disjoint aggregate commit rate at 15 workers while raising aborts plus
extensions per commit by at most 20 % on the 1 024-location mix; consider per-cluster or
per-region clocks only if neither variant reaches 10 M commits per second machine-wide. Evidence
and ADR-006 record the outcome.

**D.9 The §34.4 measurements** (in Evidence at M5's close; M7's baseline takes them over), on the
kernel image (`manytalk run` over a benchmark class) and in `mt-conformance` benches:

- rollback coverage of owner-only storage: ns per undo-logged write (first, and repeated with a
  filter hit), ns per replayed entry, the entry checkpoint and the mode switch, against the same
  code outside an attempt;
- conflict detection on shared storage: ns per transactional read with its read-set entry against
  an ordinary shared read, per redo write, per commit by written and read location, per
  read-version extension;
- conflict recovery: the cost of an internal retry — the discard of the attempt's chunks, the undo
  replay, the reset of the logs and the re-entry — by logged entry and by discarded byte, and the
  wasted work per committed attempt in the contended mixes of D.8;
- failure publication: ns per exported failure at the boundary — the encoding, the discard and
  the reconstruction (L.3–L.4) — by encoded size, against the same failure outside an attempt,
  and the reserved-failure path (L.7);
- the stripes (D.1) and the commit clock (D.8), and WS-T2.0's false-sharing probe on the real
  layout: writers of neighbouring `var` bindings and of one class's neighbouring `var` slots;
- the `Plain` path: a dispatch-bound benchmark within noise of e4b4bfb (C.1).

**D.10 Hand-overs (ADR-015).** None new. A commit's write-back is H6 — a shared write's SeqCst
store publishes the writer's earlier plain writes, including the objects the attempt allocated,
whose chunks become committed state in the same step —; the attempt record moves with its process
(H1); chunk labels change under the chunk table's lock. ADR-015 §4's mode switch is C.1.

### E. Reference and production

**E.1 One TM, run by both executors.** The plan's M5a ("reference TM: one global mutex on shared
access, eager undo everywhere") predates ADR-011 E.2, which already runs the production
versioned-cell protocol in the reference executor so that reference mode tests the real protocol.
M5 builds one TM — D's TL2-hybrid with C's eager undo — and both executors run it unchanged. The
reference executor runs it deterministically: one worker, preemption only between steps, every
scheduling decision drawn from the seed, every commit inside one step (D.6). Conflicts arise from
seeded preemption inside attempts and from scripts, so retries happen, and a failing interleaving
replays from its seed.

- **No "serialized transactions" switch** (§34.2: "transaction serialization where useful"). A
  global token at entry would test executions the product never runs, and its one use — telling a
  semantic defect from a conflict-handling one — is served by replaying the seed and by scripts
  that force or forbid the interleaving. A stream that needs it may add `--serialize-transactions`
  (one attempt at a time, the others parked at entry) as a debugging switch outside the gate (open
  question 3).
- **"Reference and production agree"** therefore means: every stage-5 row passes under both
  executors, the parallel one over the 1000-seed soak (Q.6).
- **The M5a/M5b split, restated by facility rather than by TM, one round each (R).** D.1's stripe
  measurement precedes both (WS-T2.0). *M5a*, round 1: attempts and their control (B), rollback
  coverage (C) with the trusted-accessor audit (C.11), TL2 over `SharedStorage` cells outside and
  inside attempts (D.3–D.6 for cells), the effect gate with L.1's interception and `afterCommit:`
  (H), failure export (L) and D23 (I). *M5b*, round 2: the striped orecs — region 0 fully
  transactional (D.1, D.7) —, D25's shared regions (J), §4.16.6's coordination mechanism with the
  bytecode park (F.3), projections in the attempt's view, the measurements (D.8, D.9) and the
  attempts pane (N). Each half passes, under both executors, the rows it owns (Q.1, R).

### F. Transaction-local grants: the staging (the administrator's question) and the mechanism

**F.1 Why the group cannot pass as staged.** §4.11.5 and §4.16.5 establish a transaction-local
grant only through the structured transaction-compatible machinery — parallel collections and
reductions inside a transaction, through their authority plans —, and §20.1 makes their callbacks
closed child transactions, which are stage 6 (M6a). No transaction-local grant can exist at stage
5, yet the group is staged 5. Row by row:

| Row | Text (abridged) | Needs a transaction-local grant |
|---|---|---|
| F-34.3-080 | a TL read-only borrow delaying an ordinary shared write without `OwnershipError` | yes |
| F-34.3-081 | the same, followed by transaction retry | yes |
| F-34.3-082 | the same, followed by final abort | yes |
| F-34.3-083 | a delayed write proceeding only after borrowers and descendants can no longer use the grant | yes; its borrowers are closed children |
| F-34.3-084 | an external borrow establishment coordinating instead of `BorrowConflict` | yes |
| F-34.3-085 | an independent ordinary grant still producing its error | yes: "still" is against a concurrent TL grant; alone it is F-34.3-021 |
| F-34.3-086 | a write through a read-only reference still failing despite TL borrowing | yes, for the same reason |
| F-34.3-087 | cancellation of an operation a TL grant suspends leaving it unperformed | yes |
| F-34.3-088 | revalidation detecting an independent authority change after suspension | yes |
| F-34.3-089 | repeated TL reacquisition not starving an eligible external access | yes |
| F-34.3-090 | internal conflict recovery producing no exception, cancellation or callback elsewhere | no: the row names no grant and states a property of internal recovery itself — §16.5, "not an application exception", and §4.16.6's "must not … convert internal conflict recovery into an application cancellation or exception", whose option 3 is "ordinary internal conflict handling" — which two transactions conflicting on a shared cell exercise at stage 5 (Q.1); M6 adds a leg over a TL grant |
| F-34.3-091 | diagnostic grant observations distinct from ordinary inspection | yes: without a TL grant there is nothing to observe |
| R-34.3-01 | the required illustrative outcome, behaviours 1–5 | yes; behaviour 4 settles A's borrowers |

**F.2 Options.**

- **(a) Re-stage twelve rows to stage 6** — F-34.3-080 to F-34.3-089, F-34.3-091 and R-34.3-01
  —, keeping F-34.3-090 at 5. M5 builds the whole external-coordination mechanism (F.3) and checks
  it in the Rust harness against grants of class `TransactionLocal` installed through the grant
  API for a live attempt; M6a, which first establishes such grants, links the in-image tests.
  Stage 5 keeps 37 rows; stage 6's 38 live rows become 50.
- **(b) Pull serial closed children into M5**: a transaction-compatible collection whose
  callbacks run one after another, each a closed child attempt in its own process, ordered and
  never speculative. Most of M6a comes with it — nested undo segments and redo layers, the child's
  failure exported into its parent, aggregation and parent recovery (§20.8), callback identity
  owned by the parent attempt (Companion §2.3), derived cancellation, whole-outer-attempt retry —,
  leaving parallelism and speculation to M6b and `atomicNested:` to M6a. M5 grows from L to XL;
  the rows stay at 5.
- **(c) Keep the rows at 5 in Rust-harness form**, over a test-only installation of a
  transaction-local grant for a live attempt, M6 adding in-image legs. The roadmap's exit stays,
  but the rows would pass on a path the product never takes — no collection establishes the
  grant, and R-34.3-01's behaviour 4 and F-34.3-083's "borrowers and authorized descendants" have
  no borrower to settle —, so M6 would have to earn them again.

**Recommendation: (a).** A row should pass on the product's own path; M6a is where
transaction-local grants first exist; M5 retires the mechanism's risk all the same, and F.3's
harness is M6's starting point. (b) moves M6a into M5 and doubles it; (c) claims conformance that
M6 must re-earn. The administrator decides (open question 1); everything else in this record holds
under each option.

**F.3 What M5 builds anyway** (WS-A9.3), with a proposed answer to ADR-006's open question 1:

- **§4.16.6's default: wait on the grant.** An external operation that is otherwise authorized
  (§4.16.6: authorized "with the transaction-local exclusions removed") and meets only another
  attempt's transaction-local grant waits for the grant's return; invalidating the granting
  attempt (§4.16.6's option 2) is not used. Transactions never wait on application events (§16.6),
  so a granting attempt settles in bounded time unless a test holds it at a checkpoint, and
  fairness bounds reacquisition. ADR-006 open question 1: wait, as that record recommended (open
  question 4 here, the administrator's).
- **Verdicts.** A conflict caused solely by a transaction-local grant gives the external execution
  the verdict `Coordinate(lease)` — never `OwnershipError`, `AccessSuspended` or `BorrowConflict`
  (§4.16.6) —, while an independent reason refuses first: a write through a read-only capability,
  a stale footprint, an incompatible ordinary grant, a forbidden effect. Within the granting
  attempt's family the accepted plan rules, and a prohibited access is `OwnershipError` there
  (§4.15.6; M6).
- **The wait.** The external operation waits on the lease (`WaitReason::Access`; the lease's
  `waiters`, or the storage's queue of I.2 for a `SharedStorage` cell, whose baton rule applies),
  a managed wait and a cancellation point. Bytecode accesses park too — the barrier answers
  `Denied::Wait`, and the instruction parks under a `ReExecute` frame that runs the safepoint and
  executes it again on wake; WS-A9.3 adds both (A.5) —, as do primitives (ADR-011 B.2's `Resend`)
  and establishments (ADR-018 B.3 step 1 parks before acceptance).
- **Revalidation.** A woken operation re-executes from its start — the instruction, the
  primitive, the establishment's validation —, so nothing validated before the suspension is
  reused (§4.16.6, "Revalidation after suspension").
- **Fairness.** A waiter sets `pending_external` on the footprint (the storage's
  `PENDING_EXTERNAL` bit; a flag of the grant entry for regions). While it is set, establishing a
  conflicting transaction-local grant fails inside the establishing attempt as an internal
  conflict: the attempt retries, returning every grant it holds, and its retry waits at the retry
  point until the flag clears. No attempt waits while it holds a grant, so the coordination forms
  no wait cycle (§4.16.6, "Progress": no "permanent obstruction … through lock ordering").
- **The end of an attempt.** Every transaction-local grant ends "before the enclosing outer
  transaction publishes successfully or delivers an outcome across its abort boundary" (§4.11.6):
  a commit returns the attempt's grants before it locks anything (B.5 step 1); a retry, an abort
  and its process's settlement return them in the rollback (B.6 step 2), before a reconstruction
  is signalled (L.4). Each return follows the settlement of the executions that use the grant
  (M6's children; §4.16.5: "rollback restores authority only after discarded executions can no
  longer use it") and wakes its waiters.
- **Another attempt** that meets a transaction-local grant retries through its own conflict
  handling, the older winning (B.9; §4.16.6's option 3).
- **The Rust harness** (`mt-conformance/tests/tx_grants.rs`): a running attempt receives
  `TransactionLocal` read-only and exclusive grants through the grant API; an ordinary shared
  write, a bytecode read and write of a shared region's object, a borrow establishment and a
  registration then wait without an error; a cancellation leaves the operation unperformed; an
  independent authority change is caught at revalidation; `pending_external` stops a re-grant; the
  attempt's retry and abort return the grant before the waiter proceeds — under both executors.
  Under option (a) these tests link no row; M6 links its in-image legs beside them.
- **As built** (WS-A9.3, 2026-10-21), what WS-A9.4 and M6 inherit:
  - the harness's region objects live in an owned region whose owner is the external execution
    and the issuer of the grant (shared regions are WS-A9.4's); its storages are managed
    `SharedStorage`s, their manager the issuer;
  - the grant API, `Interpreter::establish_local_grant`, takes the issuer's context explicitly
    (the harness's attempt is not the footprint's owner; M6's children pass `None`, the
    attempt's own); the lease is held by `Holder::Attempt` with the attempt's process as
    `holder_pid` and is not added to that process's `AuthorityContext`, so the family's own
    accesses under it are M6's — in M5 the holder meets its own grant as an ordinary suspension;
  - the waits register under the authority tables' lock: `SharedStorage` accesses as local
    tickets of the storage's FIFO (I.2), everything else — parked bytecodes, primitives,
    establishments, structural operations, attempts at their retry point — in a queue per lease
    in `AccessQueues`, not the ledger's lease `waiters`, so the return takes them under the lock
    that removes the grant;
  - a storage's pending state is its queue's (a local ticket outstanding), decided under that
    lock; `PENDING_EXTERNAL` mirrors it, set and cleared under the same lock
    (`mark_pending_external` lives in `grants/access_queues.rs` until WS-T2.2 settles
    `shared.rs`). A region's flag lives in the grant entry and ends with it: between the return
    and the woken waiter's re-execution another attempt may establish a conflicting grant first;
  - the older does not win: an attempt that meets another's grant always retries
    (`RetryWait::Lease`) and sets no flag, and the holder is never doomed — M6 orders families;
  - a process its host steps outside the scheduler cannot wait for a cell (`AccessSuspended`),
    and its bytecodes and primitives park with no slot to be woken in (no such process meets a
    transaction-local grant in M5); a primitive's park cancelled at its `Resend` frame leaves its
    lease-queue registration as the bytecode's does, before the unwinding begins (ADR-020's
    amendment on whom a regrant waits for); `unregister:` checks the transaction-local grants under
    the read lock before it unregisters, so a grant established in between surfaces as
    `BorrowConflict`; the failure encoder and the projections read a coordinated field as unreadable
    rather than waiting.

### G. Structured and independent operations inside an attempt before M6

§16.6 forbids what has no transactional variant; what M6 makes transaction-compatible is refused
at stage 5 as a documented staged limitation, rejected before effect like the rest (H.1):

| Operation | Specification | Stage 5 inside an attempt | Later |
|---|---|---|---|
| `TaskScope run:`, `fork:`, `forkAll:`, `join` | §10.6: no general task scopes in `atomic:` | `TransactionEffectError` (refused since M4) | never (an extension) |
| `parallelCollect:`, `parallelDo:`, the reductions, with or without plans | §20.1, §4.16.5, §4.21.10, §12.5: closed children | `TransactionEffectError` naming the staging ("closed child transactions arrive with stage 6"); listed in M7's staged-conformance statement | M6a |
| `parallelCollectTransfer:` | §11.9.6: forbidden, empty input included | `TransactionEffectError` | never |
| futures, tasks, `Generator` (a task), `Task execute:` | §16.6: independent spawning | `TransactionEffectError` | never |
| `value`, `join`, `exception`, `awaitOutcome`, a claim | §16.6: waits on independent futures, even completed (F-34.3-111) | `TransactionEffectError` | never |
| cancellation and priority of tasks, capabilities | §16.6: cancellation of external activities, process control | `TransactionEffectError` | never |
| actor spawn, send, request, close | §16.6: actor publication | `TransactionEffectError`; one-way sends only through `afterCommit:` (H.4) | — |
| transfer units, receivers, results, claim, abandonment | §16.6 | `TransactionEffectError` | never |
| `atomicNested:` | §20.14 | not defined | M6a |

### H. Effects (§16.6, §30, §28.3)

**H.1 One gate, before effect.** `PrimitiveEntry` gains `tx: TxClass`:

- `Transactional`: runs inside an attempt, its accesses through the mode (C.1);
- `Forbidden`: refused inside an attempt (§16.6; §4.11.5's third classification);
- `Staged`: structured transaction-compatible operations that M6 provides (§4.11.5's second
  classification), refused at stage 5 with a message naming the staging;
- `Diagnostic`: runs and is not rolled back — implementation diagnostics and the test harness,
  outside the refinement guarantee (§31).

The gate is applied by `send::<InAttempt>` alone (C.1): `send::<Plain>` calls a primitive with no
test, so ordinary execution pays nothing for it. Inside an attempt a `Forbidden` or `Staged`
primitive signals `TransactionEffectError` with its receiver and arguments untouched, whatever it
would have done: an already-terminal producer (F-34.3-111), an empty collection, a closed actor, a
no-op registration. Refusal therefore never depends on state (§4.11.5: "including when the
operation would otherwise complete immediately"). A `Transactional` primitive whose answer would
be another execution's state when its receiver is not the active process — `processName`,
`processPriority`, `processIsTerminated` — refuses such a receiver in its `fun_in_attempt` arm, by
the receiver's identity, before effect. The Context's ad hoc checks stay as assertions.

**H.2 The classification by category** (the 217 entries, and M5's own):

| Category (entries) | Inside an attempt | Exceptions |
|---|---|---|
| Pure (21), ImmutableRead (36) | Transactional | `processName` of another process refused (H.1; open question 10): a process renames itself, so the answer is another execution's state |
| ManagedReadWrite (37) | Transactional, through the mode | Forbidden: `sharedStorageCreate`, `transferResultCreate`, `basicResize` (a structural change that invalidates registrations), `footprintUnion` (a registration record) |
| ProcessState (41) | Transactional: the process's own state, which C.4 restores | Forbidden: `taskCancel`, `taskSetPriority`, `cancellationCancel` (cancellation of external activities, process control), and lifecycle observations of other executions and of grants — `futureState`, `transferState`, `actorState`, `scopeState`, `scopedResultState`, `leaseState`, `regionGrants`, `taskPriority`, `cancellationIsActive`, `cancellationIsRequested` —, whose answers no validation covers (open question 10); `processPriority` and `processIsTerminated` of another process refused (H.1) |
| Authority (20) | Forbidden (§16.6) | Transactional: `allocationDomainSelect` of an existing region, lease or shared region (C.4, C.6), `actorCurrentControl` (the turn's own); Staged: `leaseTemporaryFootprints` (§4.23.8) |
| Suspension (16) | Forbidden: futures, claims, joins, scoped results, sleep, sockets ("even when the target has already completed", §16.6) | Transactional: `processYield`; Diagnostic: `checkpointReach`, `checkpointAwait`; Staged: `collectionRun`, `reductionRun` |
| IndependentCreation (3) | Forbidden: `childCreate`, `actorSpawn`, `actorSend` | one-way sends deferred through `afterCommit:` (H.4) |
| External (12) | Forbidden (§16.6; clocks and entropy, §30.4) | no default action reaches `unhandledException` inside an attempt: an `Error`, `TestFailure` or `TestSkipped` unhandled in scope crosses (L.1) |
| ReflectiveModification (6) | Forbidden (§28.3; schema establishment, §19.11.12, F-34.3-187) | — |
| Diagnostics (17) | Diagnostic | — |
| Unclassified (8) | Transactional: their effect is the code they run, which the gate sees | Forbidden: `actorMessageRun`, the entry send of a turn (ADR-017 C.5): a turn never begins inside an attempt. (`exceptionOuter` refused an exception handled below the boundary, L.1, until slice NF1) |
| M5's own (O) | `atomicRun`, `transactionIsActive`, `afterCommit`, `sharedAwaitAt`, `sharedAwaitAtPut`: Transactional; `sharedRegionCreate`: Forbidden; `attemptsSnapshot`: Diagnostic | — |

**H.3 The other facilities.** §16.6's classifications of the minimum ownership protocol hold
verbatim: allocation into an existing authorized unsealed region and access through shared storage
are transactional (`allocateDuring:` of an `OwnedRegion`, a lease or a `SharedRegion`; `at:`,
`at:put:`; shared regions' slots); borrow establishment and return, allocation delegation and
temporary footprints are structured transaction-compatible, through collections only, and `Staged`
until M6 (§4.16.5, §4.21.10, §4.22.9, §4.23.8); region creation, permanent registration changes,
transfer-unit definition and dissolution, shared-storage creation, transfer publication, claiming,
abandonment and an explicit lease return are forbidden. The rest:

| Facility | Inside an attempt |
|---|---|
| `SharedReference >> at:`, `at:put:`, `SharedDictionary`, `SharedQueue` | transactional; compound operations are atomic (the roadmap's corpus row "M5–M6"); a polling `SharedQueue >> next` re-reads inside the attempt and retries when its read set is invalidated |
| `awaitAt:`, `awaitAt:put:` | I.3 |
| shared regions: `allocateDuring:`, slot accesses | transactional (J.7); `SharedRegion create` Forbidden |
| `OwnedRegion create`, registrations, `SharedStorage` creation | Forbidden (§16.6) |
| safe callables | construction transactional, invocation inside the attempt (C.8) |
| `DynamicBinding`, `ProcessLocal`, `AllocationDomain` | transactional (C.4) |
| `Transcript` | deferred to the commit (H.4); an unhandled `Warning` prints at the commit, and a forwarded one crosses and, when no outside handler takes it, prints outside after the rollback (L.1) |
| `SystemChangeNotifier`, `Smalltalk at:put:`, the compiler, class and value-class definition | Forbidden (§28.3) |
| `RuntimeDiagnostics`, `Checkpoint`, `ScheduleScript`, `RuntimeFaultInjection` | Diagnostic |

*Note (M6; ADR-020 H.1, H.5, H.7, O; slices WS-F4.1 and WS-A10.2).* What M6 changes here: borrow
establishment and return, allocation delegation and temporary footprints through collections are
no longer `Staged` — a plan admitted inside an attempt installs transaction-local grants of the
transaction, held by the invocations (ADR-020 H.2, I) —, and no row of `mt-tx`'s registry is
staged any more. `leaseReturn` stays `Forbidden`: an explicit return of any lease inside a
transaction is refused with `TransactionEffectError` before effect (§4.16.1) — of an ordinary one for
the reason above (a holder's in-place writes rely on its ordinary grant outliving the attempt), of a
member's transaction-local one since the Foundation's 0.10.0 (ADR-020 H.7 as amended; a deferred return
until then).
`leaseTemporaryFootprints` is `Transactional` over an allocation lease of the current transaction
only, and `TransactionEffectError` over an ordinary one (ADR-020 H.5; D35, question 8).

**H.4 Services and deferred effects (ADR-014's open question).** Every service protocol stays
refused inside a transaction except through one deferred-effect protocol, `Transaction
afterCommit: aBlock` (a corpus choice):

- the registration is tentative state of the attempt (`Attempt.after_commit`): a retry or an
  abort drops it;
- at the outer commit the blocks run in registration order in the committing process, as ordinary
  code after the commit point, below the boundary, before `atomic:` answers (B.5 step 4); outside
  an attempt `afterCommit:` evaluates its block at once, so library code needs no test;
- §30.3's contract: visible at the commit; no answer inside the attempt; a failure is an ordinary
  exception after the commit, propagating from the `atomic:` send with the transaction committed;
  no repetition, because a retry discards the registrations; a cancellation delivered while the
  blocks run cancels the rest like any code; replay is M10's;
- in M6 a closed child's registrations join its parent's on success and are dropped on failure.

`TranscriptStream` defers through it inside an attempt (`Transaction isActive ifTrue: [ ^
Transaction afterCommit: [ Service write: aString ] ]`), so `Transcript` output appears exactly when
and if the transaction commits — and so does the text of a `Warning` that no handler inside the
attempt accepts, whose default action runs inside it (L.1). Every other service request stays
refused. The alternative,
refusing the `Transcript` too, makes every `Transcript` write inside a transaction abort it with
`TransactionEffectError` (open question 8). H.4 lands with L.1 and the gate (WS-T1.3).

### I. D23: suspended and waiting shared-storage access (§4.11.3–4.11.4, §4.14.2, §4.15.6, §31)

**I.1 `AccessSuspended`.** A subclass of `OwnershipError` in `Kernel-Exceptions` with a typed
escape schema (well-known 74). The authority tables tell two verdicts apart:
`AccessFault::Ownership` for missing or revoked authority — a stranger's access, a retained alias
into a transferred or discarded unit, a write through a read-only `SharedReference` — and
`AccessFault::Suspended` for authority present but suspended by a live ordinary grant: the owner's
or a holder's alias into a footprint lent exclusively to another holder, a write under a
read-only grant, an access to a `SharedStorage` that a grant suspends (`mt_facilities::shared`'s
`suspended`, which signals `OwnershipError` today). `Interpreter::raise_fault` maps `Suspended`
to `AccessSuspended`, which every `OwnershipError` handler still receives (F-34.3-215).

The rule that decides the class (§4.15.6: "an ordinary grant suspends conflicting authority"): a
fault is `AccessSuspended` exactly when the access would be admitted with every live ordinary
grant removed — borrows and allocation leases, a default lease (ADR-018 A9.1) included —, and
`OwnershipError` otherwise. Stage-4 tests compare a fault's class name with `#OwnershipError`
(`faultOf:` in `ConformanceBorrowCase`, `ConformanceAllocationCase` and
`ConformanceStructuredCase` answers `e class name asSymbol`), so the rule changes some of them.
By it the comparisons that observe a suspended access move to `#AccessSuspended`: F-34.3-018 and
F-34.3-020 (`ConformanceBorrowTest`: writers during a read-only borrow), F-34.3-098, F-34.3-104
and F-34.3-204 (the owner's probes of a node under a live lease), F-34.3-136 (the builder's
aliases into ranges it lent), F-34.3-165 and F-34.3-170 (the owner while the lease tree holds).
The others keep `#OwnershipError`: accesses without authority — a sibling's or a descendant's
(F-34.3-099, F-34.3-162, F-34.3-163), a slot not lent (F-34.3-092), a child's activation
(F-34.3-207), a stranger's use of a scope (`ConformanceScopeTest`), a transferred unit's alias —
and refused establishments (F-34.3-097, F-34.3-134, F-34.3-161, F-34.3-208), as do the examples.
WS-A9.1 applies the rule to each comparison, edits the tests and the matching `assertion` texts of
`conformance/stage4-plan.toml`, and re-runs the stage-4 gate, whose counts stay unchanged (Q.3).

**I.2 `awaitAt:` and `awaitAt:put:`** (`SharedReference`, the specification's selectors;
primitives `sharedAwaitAt`, `sharedAwaitAtPut`):

- validation as for `at:` and `at:put:` — a read-only reference's write is `OwnershipError`, then
  the bounds, then the stored value's admissibility —, then the grants;
- no grant suspends the access: it is performed as `at:` and `at:put:` perform it;
- a suspending ordinary grant is held by the waiting execution or one of its structured ancestors:
  `AccessSuspended` at once, because that grant cannot return before the waiter settles. The
  ledger compares each suspending lease's `holder_pid` with the waiter and its ancestors — a
  fork's `ChildRecord.parent`, an invocation's scope owner, recursively (F-34.3-217);
- otherwise the access queues. A storage with waiters has a FIFO access queue
  (`mt_authority::grants::AccessQueues`, keyed by the storage, whose oop is a root of the tables;
  tickets in arrival order; `AccessWaitIdx`). The process pushes an `AccessWait { queue, ticket }`
  frame (A.4) below the `Resend` frame of ADR-011 B.2 and parks on `WaitReason::Access` — a
  managed wait and a cancellation point — after arriving at `#awaitParked`; the check of the
  grants and the enqueueing happen under the lock a return takes to wake, so no wake is lost;
- (whom a return wakes, and who waits behind whom: as amended below, the waiting accesses' turn and a
  turn for each slot)
  the return of a grant over the storage wakes the queue's head only, allocation-free (the entry
  was secured when it queued). The head re-executes its send and revalidates capability, bounds,
  the value's admissibility and the live grants (§4.16.6's list); still suspended, it stays head
  and parks again; otherwise it arrives at `#awaitBeforeAccess` and performs the access — its
  linearization point (F-34.3-216);
- **the baton passes on every exit.** Whatever ends a queued access pops its `AccessWait` frame,
  which removes the ticket and, if it was the head, wakes the next head: the access performed; its
  revalidation failed for an independent reason (the primitive pops the frame before it signals);
  a cancellation delivered at the `Resend` frame's safepoint, after a wake (the frame's
  `RuntimeCleanup` hook runs as the unwind passes it); the process's fatal end (the settlement
  drops the frames and runs the hook). No exit leaves a head that will never perform, and the
  hook allocates nothing;
- waiting accesses to one storage proceed in the order in which they began waiting; an access no
  grant suspends never queues, so the order is among waiters only;
- cancellation accepted while waiting leaves the access unperformed and the grant unaffected
  (F-34.3-218); its ticket leaves the queue with the frame, and the waker skips a ticket whose
  process no longer waits on the queue;
- no progress promise against ordinary grants (§4.14.2): the wait ends when the suspending grants
  have returned, which an ordinary grant does only when its holder settles.

**I.3 Inside an attempt.** `at:` and `at:put:` under a suspending ordinary grant signal
`AccessSuspended` inside the attempt. `awaitAt:` and `awaitAt:put:` cannot wait there — an
attempt never waits holding tentative state, and an ordinary grant ends only when its holder
settles, an application event (§16.6) —: under the at-once rule they signal `AccessSuspended`;
otherwise the attempt retries (B.6) with `RetryWait::Grants { storage, op }` (A.4): rolled back,
it waits at the retry point on the suspending leases themselves (their `waiters`, which ADR-018
B.6's return wakes), outside the storage's FIFO, and re-executes from its start when woken. It
checks the grants and registers on the leases' `waiters` under the lock a return takes to wake
them, as I.2 enqueues, so no wake is lost. An attempt never holds a ticket, so a retried
attempt — which may not repeat its `awaitAt:` at all — can strand no queue; it follows the
transaction's rules instead of the FIFO (§4.14.2: "Inside a transaction, a waiting access follows
the transaction's coordination and recovery rules").

**I.4 Diagnostics (§31).** `RuntimeDiagnostics processes` reports the wait kind `#access`;
`waitChains` (`mt_interp::actor_diagnostics::wait_chains`, which follows `#future`, `#claim`,
`#mailbox` and `#scope` edges today) follows an `#access` edge as a known edge to the holders of
the ordinary grants that suspend the access, and names a cycle through it. A transparent wait on a
transaction-local grant (F.3) is an `#access` edge to the granting attempt's process, reported
only as diagnostics (§4.16.7).

**I.5 One mechanism with §4.16.6.** The queue, the wait reason, the wake-up and the revalidation
serve both: an ordinary grant gives `AccessSuspended`, or with the waiting forms the FIFO wait; a
transaction-local grant gives every external access form the transparent wait (F.3).

### J. D25: shared regions of ordinary objects (§4.5, §4.14.5, §4.9.2)

**J.1 Creation.**

```smalltalk
| shared counter |
shared := SharedRegion create.                         "§4.14.5; refused inside a transaction"
counter := shared allocateDuring: [ Counter new ].     "allocation by selection: no conversion"
shared control registerSubregionContaining: { counter }.   "the manager only"
```

`SharedRegion class >> create` (primitive `sharedRegionCreate`; the fault hook
`(BeforeCompoundAcceptance, Admission, SharedRegionCreate)`, then
`#sharedRegionCreateBeforeAcceptance` and the acceptance) creates a region of `Domain::Shared` with
a fresh tag in the authority tables
and answers a `SharedRegion` (A.2): runtime-protected and boundary-shareable — any holder may
allocate into the region —, holding its `RegionControl`, which `control` answers to the managing
principal only (the creating process, or its actor; `sharedRegionControl`, `OwnershipError`
otherwise). The selectors are the specification's; `control` is a corpus choice.

**J.2 Allocation by selection** (F-34.3-228). `aSharedRegion allocateDuring: aBlock` selects the
region for the block's extent through `AllocationDomain select:during:`, which accepts a
`SharedRegion`: every allocation of the selecting execution, a constructor's included, belongs to
the region from allocation onward (§4.12.2), whoever selects it — holding the `SharedRegion` is
the authority. Existing objects are never converted (§4.5): no primitive retags an object into a
shared region. Objects the runtime creates for the execution go to the home region under any
selection (ADR-018 C.2).

**J.3 Access and the barrier's dispatch.** A shared region's tag never enters a process's
`cache_rd` or `cache_wr`. The slow path answers `Verdict::Shared` for it, cached in a third
direct-mapped set, `AuthorityContext.cache_sh`, which the barrier probes only after the other two
missed; a hit sends the access to the mode's `read_shared` or `write_shared` with `Slot { object,
slot }` (D.2–D.4). Owned accesses, which hit the first two sets, pay nothing more; a shared-region
access pays two failed probes, one hit and the versioned protocol; region 0 keeps its constant test
before the caches (J.8). `mt_authority::resolve_object` answers `Resolution::Shared` for a shared
region's object, and a primitive that resolves an object for a bulk access reads and writes such an
object per slot through the mode; WS-A9 audits `resolve_object`'s callers (`shallowCopy`, the
string builder, the byte buffer, value construction, the host's graph reads, the encoder's
projections) as WS-A8 audited fills under leases (ADR-018 C.3). Every read and every write of a
slot — by a method, by reflection, by a primitive — is one shared access (§4.14.5; F-34.3-224).
The region is open: whoever holds a reference to one of its objects may read and write its slots
unless a grant suspends the access, and the objects' classes mediate that access through their
methods (§4.14.5); there is no read-only attenuation of an individual object, while a
`SharedStorage`'s read-only references stay available for indexed cells.

**J.4 Stores validated for repeated sharing** (F-34.3-225). A store into a shared region's object
validates the value with `Recipient::Shared` before the slot changes: deeply shareable values,
shared and read-only references, actor references, protocol objects and objects of shared regions
pass — `boundary::validate` admits identity objects of a `Domain::Shared` region as it admits
region 0's —; anything else is `BoundaryViolation` before effect, inside a transaction as outside
(D.4).

**J.5 Compound updates under `atomic:`** (F-34.3-227). Each slot access is one linearizable event
(§3.3); a compound update is atomic only inside a transaction, whose commit publishes it as one
event that ordinary readers never observe in part (D.2, D.5).

**J.6 Lending through the management capability** (F-34.3-226). The `RegionControl` registers
subregions and ranges of the region and lends them, or the whole region, through a structured
operation's one `under:` plan, as for owned regions (ADR-018 B). Because any process may be
accessing the region's objects, a registration (a retag) and a grant's acceptance over a shared
region are installed inside one quiescence round, with every authority cache flushed in that same
round: `Interpreter::quiesce` gains an install step that `Heap::quiesce` runs as its closure,
while every other worker is parked at its safepoint — each having flushed the caches of the
process it runs —; the step installs the grants or the retag under the tables' write lock and
flushes the caches of every process the scheduler holds, parked and queued
(`Scheduler::flush_parked_caches`), before the round releases the world; the caller flushes its
own. As built, `Interpreter::quiesce` runs the round with an empty closure and flushes the parked
processes only after the release (`lib.rs`), and a world stop (`Interpreter::stop_world`, ADR-018
B.3's rule for `SharedStorage`) flushes nothing (Context). Neither order works for a stripe, which
has no `Granted` state to stop a write: installed before the round, a grant meets a running
process writing under its cached `Verdict::Shared`; installed after it, it meets a verdict cached
again since the flush, or a parked process dispatched between the release and the late flush.
Inside the round no process runs, so the first access after it takes the slow path and finds the
grant (D.3). Owned regions' grants keep today's order, which ADR-018 B.3 argues is harmless there:
the issuer is the one affected principal. While a grant lives the covered subdivisions are
decided per access and never cached: an exclusive grant admits its holder and its delegates and
suspends everyone else, a read-only grant admits every read and suspends every write
(`AccessSuspended`, I.1). A borrower's writes stay versioned —
ordinary versioned writes outside an attempt, redo entries inside its own (C.2) — so every write
during the grant advances a stripe, and a return needs neither a stop nor a version change. The
region and its objects never become a transfer unit or owned storage (§4.14.5):
`transferUnitDefine` refuses them. *As built (WS-A9.4):* the round is a world stop the installing
process leads (`Interpreter::install_in_round`), with the install and the flush inside it; the
round also advances a shared epoch that every context compares before it probes `cache_sh`,
because a worker that parks through the round inside an allocation's collection request flushes
no cache; and a commit checks its shared-region writes against the grants (implementation notes,
WS-A9.4).

**J.7 Transactions.** Creating a shared region is refused inside an attempt (H.2); allocating into
one is tentative (C.6): the attempt's chunks carry the region's tag and a discard takes the objects
away. The attempt's own allocations are owner-only wherever they live (§3.4.1's second row,
"allocations of the attempt"; C.2): the `InAttempt` paths recognise them by `Attempt.chunks`,
write them in place and read them plainly, with no read-set or redo entry, so value construction
in a region (§4.14.5) completes in place — its completion re-hashes and retags the object
(ADR-001) with every write already stored. No other process can reach such an object before the
commit, because every reference to it stored into older shared storage waits in the redo buffer
until then; from the commit on its slots are shared locations like the region's others (D.3–D.5).
Grants over a shared region inside an attempt are transaction-compatible borrowing, `Staged` until
M6.

**J.8 Region 0 and persistence.** Region 0 — `#globals` instances, objects the boot process
allocated, `var` bindings and class-side cells — is the boot shared region: the same orecs (stripes,
and `var` bindings' own) and validation, but no management capability, never lent, never selected
for allocation after the boot phase. Images keep region 0 only: a save that finds an object of
another shared region refuses ("a shared region is live"), until a boot-time use of §4.9.2's
class-side shared allocation, which ADR-014's amendment considers after M5, needs the image to
record shared regions (open question 12).

**J.9 The inspector.** `lifecycle.regions` lists the shared regions the session's task manages,
with their registrations and ordinary grants (ADR-018 K's ordinary treatment); `diag.grants` lists
grants over shared regions among the rest (N).

### K. D19: `once` bindings and `SharedCache` inside transactions

ADR-014's amendment (items 2 and 3) builds both with M7's corpus work; the rules are proposed here
(open question 5).

**K.1 `once` bindings** (§4.9.1's write-once form). While unbound, a `once` binding is a region-0
shared location — its `VALUE` holds an unbound marker, its orec the binding's `OREC` —; once bound
it is a constant: a read that finds a value is an acquire load, untracked — not the plain load of
ADR-014's amendment, item 2, since the acquire is what makes the winner's earlier writes visible to
a reader on another worker —, and a store fails with `ImmutableError` before effect.

- Outside a transaction the first store wins in one step under that orec (lock, check the marker,
  store, release): the amendment's compare-and-swap.
- Inside an attempt a read that finds the binding unbound is a transactional read (D.3); the
  reading process evaluates the declared rule inside the attempt — the rule's effects are the
  attempt's, and its failure leaves the binding unbound and is an exception inside the attempt
  (§6.4) —; the result is a transactional first store (D.4), which later reads in the attempt
  answer. At commit the store publishes only if the binding is still unbound: another first store
  meanwhile changed the version the attempt read, its validation fails, and the attempt retries
  and reads the winner's value. A store into a binding the attempt read as bound is
  `ImmutableError` inside the attempt. "A first store inside a transaction is published with the
  transaction" (§4.9.1).

**K.2 `SharedCache`.** A lookup inside an attempt is a transactional read of its bucket, so an
attempt never acts on an entry its view did not contain. A fill computed inside an attempt is
deferred: the cache records it in a pending map it keeps for the attempt, which its later lookups
in the attempt consult, and publishes it after the outer commit as an ordinary fill through
`afterCommit:` (H.4); a retry or an abort drops it. A fill computed from tentative state therefore
never publishes early, and two transactions filling one bucket never conflict over it; a fill lost
to a concurrent writer costs a recomputation, which the cache's contract allows.

### L. Failure export (§18–19, §19.11; ADR-006 as amended by ADR-016)

**L.1 Interception (§18.1–18.2 as revised on 2026-10-20; hook 3's remainder).** Inside an attempt
`step_handler_search` ends the in-scope search at the abort boundary (its break at
`Marker::AbortBoundary`, `unwind.rs`). What happens there is §18.1's rule, which the administrator's
decision on open question 9 added to the Foundation (roadmap D33) and their decision of 2026-12-25 on
`signal` amended:

- **A `Warning` or `Notification` stays inside unless forwarded.** The search reaches the marker
  for an instance of `Warning`, `Notification` or a subclass — a class test like
  `Interpreter::is_error`'s, since the boundary runs no application method, `isResumable`
  included —, and `signal` began it. Then the search ends there unhandled, as at the bottom of any search (`native_fail_into_body`): `defaultAction` runs
  at the signal point, inside the attempt and in the `InAttempt` mode. A `Warning` prints through
  the `Transcript`, which defers to the commit (H.4), and `signal` answers nil; a `Notification`
  answers nil; the transaction goes on, and no outside handler, predicate or `ensure:` block runs.
- **Forwarded, it crosses.** A handler inside the attempt forwards the exception it handles by
  sending it `pass` or `outer`. The search then continues from the handler's `on:do:` frame, and when
  it reaches the marker with no further inside handler accepting, the boundary begins the final abort
  as for an `Error` below. A new exception signalled inside a handler block is not forwarded: it is
  treated like any other exception signalled inside the attempt, so a handler that reports a warning
  and carries on does not abort its transaction.
- **`signal` forwards nothing** (*amended for 0.10.0*, §18.1 as revised on 2026-12-25). A handler that
  sends `signal` to the exception it handles begins a new signal of the transaction. When no other
  handler inside takes a `Warning` or `Notification` signalled so, its default action runs at that
  expression, the handler goes on with the value, and the transaction can commit. It was a third way to
  forward, for a handler established inside the attempt alone; for one established beyond the boundary
  that had entered the transaction it was none. Every other exception crosses, signalled again or not.

  So the test is how the search was begun, and not whether a handler of the exception is running above
  the marker: `NativeKind::HandlerSearch` records it (`SearchBy`: `Signal`, `Outer`, `Pass`), and
  `Interpreter::stays_inside_attempt` reads it. Where in the handler the signal is sent makes no
  difference: twice in a row, in a cleanup block, or by the predicate of another handler that the
  search asks. The test also decides at a flattened block with an answer plan, which is asked for what
  `pass` or `outer` forwards and not for what stays inside (ADR-041, question 4).
- **What crosses a layer goes on crossing** (*amended after 0.9.2*). A handler in an `atomicNested:`
  block is within the enclosing transaction too (§18.1), so what it forwards out of the block crosses the
  transaction's boundary as well when no handler between takes it. The layer's abort delivers the
  reconstruction with a `signal` of its own, which no program sent. `Interpreter::delivers_a_crossing`
  tells that one: it is the first search for the reconstruction above the continuation that the delivery
  pushed, `Forwarded`, or `AfterFault` with the boundary's record (L.5). A handler of the transaction that
  receives the reconstruction and signals it again begins another search, which stays inside.
- **Every other exception crosses.** An `Error`, SUnit's `TestFailure` and `TestSkipped`, a plain
  `Exception` — any exception but a `Warning` or `Notification` — that no in-scope handler accepted
  is intercepted before any handler-selection predicate of the receiving domain runs (§18.2: "when
  propagation would cross an abort boundary, the runtime must intercept it … This includes
  handler-selection predicates"), and the boundary begins the final abort
  (`unwind(Pending::Terminate(Unhandled(e)))`, which stops at the boundary, L.2).
- **After a crossing.** The reconstruction is signalled at the `atomic:` send (L.4), and resuming
  it signals `TransactionBoundaryError` (§18.3). When no outside handler accepts it, its
  `defaultAction` runs there, after the rollback: an `Error` ends the process as it would outside, and
  a forwarded `Warning` prints. *Amended for 0.11.0* (§18.2, the administrator, 2026-12-26): **an action
  that returns does not let the program go on as if nothing had been lost.** Its value is discarded, and
  the `atomic:` send signals a `TransactionFailure` (L.6) with the exception as its cause. Up to 0.10.0
  the send answered the value, nil for a forwarded `Warning` or `Notification`, and after a `pass` of a
  handler that had entered the transaction the value went to the signal that was passed.

  In `atomicNested:` in a transaction the action does not run at all: the boundary around stops the
  search, so the exception crosses that one too, and only the outermost send runs the action and fails.
  The frame below the reconstruction's signal says what has happened: `NativeKind::Crossed`, or
  `Forwarded` where a handler has entered the scope. When the action of the delivering signal has
  returned, that is noted there (`Process::lose_crossed`), and what comes back to such a frame is lost.
  A `pass` of that signal is the same signal, also while its handler's second one lasts or after an exit has
  ended that (`Process::goes_on_with`; ADR-040 B, C). Counted by their frames the two were one too many: the
  lost transaction answered the value of the action (*corrected on 2026-12-27, before 0.11.0*).
  Without the note the value is that of a handler in the exception's own method `signal`, which has
  accepted it, and it stays the value of the send. *Rejected:* to note it as the action begins. A
  completion or a restart can leave the action for such a handler, and the note would have to be taken
  back on each of these ways. So a frame below the activation that runs the action notes it when the
  value comes (`FaultCompletion::LoseCrossed`), and after a `pass` in that handler `Exception >>
  primAnswer:` does. `TxHooks::value_lost` makes the failure. It is a new
  signal at the send, so its search asks every handler there, one that a forwarding handler has set up
  around the transaction among them, and it has an offer point of its own; the exception itself reaches
  none, since its action returned.

  `Warning`,
  `Notification` and SUnit's `TestFailure` and `TestSkipped` declare typed schemas, so each crosses
  as itself: an outside `on: Warning do:` receives a forwarded warning, and a failed assertion
  inside `atomic:` is still a test failure. Schemas are not inherited, though (§19.11.2: "a
  concrete subclass requires its own complete schema"), and the corpus has no subclass of
  `Notification` or `Warning`. A forwarded application subclass without a schema of its own
  crosses descriptively, as a `TransactionFailure` tagged with its class name (L.3, L.6), which no
  handler of the original class receives (§19.11.7: descriptive delivery "does not masquerade").
  Such a failure records that its original was not an `Error`; unhandled it ends the process all the
  same (L.6). A subclass meant to reach outside handlers of its own class declares its schema.
- **The scope boundary differs.** It lets non-`Error` exceptions pass (ADR-018 E.6): it guards no
  tentative state, and an abort boundary does, so there an outer handler can see an exception only
  after the rollback.
- **`outer` and `pass` from below the boundary** (question 9's second half, its default kept until the
  amendment of slice NF1 below, which takes the alternative named here). An
  attempt entered in a handler block can send `outer` or `pass` to the exception being handled.
  Its search continues from the handler's `on:do:` frame, below the boundary, never meets the
  marker, and would run outside handlers' predicates and blocks in the `InAttempt` mode on the
  attempt's tentative state (§18.2: "an outside handler must never execute against the aborting
  scope's tentative state"). `exceptionOuter` (which `pass` reaches through `outer`) therefore
  refuses, inside an attempt and before effect, an exception whose active handler frame lies below
  the attempt's boundary frame, with `TransactionEffectError` inside the attempt. Code that means
  to forward such an exception does so after `atomic:` returns. The alternative the question
  offered, a crossing that aborts the attempt and continues the search below, was not taken. Such
  an exception's `return:`, `retry`, `retryUsing:` and `resume:` are transfers out of the attempt
  and commit (B.5).
- The interception arrives at `#atomicAbortIntercepted`; an enabled describer (ADR-016 §4: off by
  default, not built in M5) would run here.
- L.1 lands in one slice with H.4 and the gate (WS-T1.3), so no build lets a `Warning`'s default
  action meet a refused `Transcript` inside an attempt. Before it (T1.1, T1.2) only an `Error`
  crosses, any other exception ends its search at the boundary, and the tests that signal one
  inside an attempt skip, naming T1.3.

**L.2 Tentative in-scope unwinding (§17.5; §18.2 step 2).** The unwinder runs the cleanups of the
frames above the boundary — inside the attempt, so their writes are tentative — and hands the
transfer to the boundary frame (`Exit { Pending(Terminate(Unhandled(e))) }`); an exception escaping
a cleanup reaches the boundary again and replaces the transfer (B.7). Step 3, settling children and
stopping speculative descendants, has nothing to settle in M5 (G) and is M6's.

**L.3 Encoding (§18.2 step 4; §19.3–19.6, §19.11.5).** The boundary calls the hook
`TxHooks::export` (`mt-tx`), which runs `mt_facilities::failure::encode` with the recipient
`Recipient::AbortBoundary { attempt, receiving }`, the receiving domain being the process's own
(its actor's in a turn):

- reads see the attempt's view: the exception's fields and owned payloads plainly — tentative
  values, which §19.2 lets a description report —, shared locations through `tm::read`, own redo
  first; a projection's reads join the read set (ADR-016 §3), and a read whose extension fails
  makes the attempt retry instead of exporting (§19.2: "internal conflict retries do not export
  application failure descriptions");
- allocations — the description, projections, copies — go outside the attempt's chunks
  (`AllocationClass::Reporting`, `outside_attempt`), after the fault hook `(DuringFailureEncoding,
  Reporting, FailureEncode)`;
- reference validation against the discarded chunks: an identity reference passes only when
  `Heap::attempt_of` places it outside the attempt's chunks and the receiving domain may hold it
  (its own pre-attempt storage, shared and protocol objects). A surviving reference keeps its
  identity, not its contents, which the rollback restores (§19.4). A reference into the chunks
  fails whatever its class — a safe callable, a block, a `Context`, any handle; not "merely because
  its template would otherwise be shareable" (§6.9.10; F-34.3-156) — and so does one embedded in a
  value (F-34.3-056, F-34.3-180);
- a completed value allocated inside the attempt is copied out, the copy bounded by the reporting
  limits (ADR-016's Context: the copy "stays necessary and bounded"); a reference-free one needs
  no reference validation (ADR-016 §2), any other has its embedded references validated as above;
  a value has no identity to lose (§1.1), so the copy is the value (F-34.3-055 keeps its non-key
  fields);
- a field that violates its kind makes the delivery descriptive, never a silent omission
  (§19.11.6): the receiving domain gets a `TransactionFailure` (L.6);
- validity (§16.7.13): the attempt's reads were valid at its `rv` (D.3, whose extension samples
  the clock before it revalidates), so its execution, which publishes nothing, is serializable at
  `rv` and the exported failure needs no further validation in M5; a changed code epoch retries
  instead (B.10). M6's children add witness validation before export.

**L.4 Rollback, the receiving continuation, reconstruction (§18.2 steps 5–8; §19.9).** The
boundary rolls back (B.6 step 2) and arrives at `#atomicRolledBack`. The boundary frame is the
receiving continuation: it pops, the record is dropped and the mode switches. The hook
`TxHooks::reconstruct` (`mt_facilities::failure::reconstruct`) then builds, with the tag
`Interpreter::runtime_tag` answers — the process's default allocation domain whatever domain is
selected, as for every exception the runtime creates (ADR-018 C.2 as amended by A9.1), never an
explicit lease's destination or a shared region — and after the fault hook
`(DuringFailureEncoding, Reporting, FailureReconstruct)`:

- typed delivery: a fresh instance of the schema's class, payload installed by position with the
  omission defaults, no constructor and no `initialize` (F-34.3-057), marked non-resumable with the
  boundary kind (L.5);
- descriptive delivery, or a description that cannot be typed: a `TransactionFailure` (L.6).

The fresh exception is signalled at the `atomic:` send: handler selection starts below the boundary
(§18.2 step 8), so no outside handler and no outside `ensure:` block ran before the receiving
domain's state was restored (§17.5). If no handler accepts it, its `defaultAction` runs there, and
where that returns the `atomic:` send signals a `TransactionFailure` (L.1, as amended).

**L.5 `TransactionBoundaryError` on resumption (§18.3).** `Interpreter::mark_non_resumable` records
a kind with each exception — `Reconstructed` for M2's futures, `Boundary` for an abort boundary —;
`exceptionResume` answers `TransactionBoundaryError` (`Kernel-Transactions`, an `Error` with a
typed schema) for the boundary kind and `ProtectedSemanticsError` for the other, as today
(F-34.3-185); and `Exception >> resume:` consults the primitive before `isResumable`, so resuming
an `Error` reconstructed at a boundary reports the boundary. M6's `atomicNested:` reuses it
(F-34.3-222). *Since 0.10.0* every signal asks for the record as it begins (ADR-040 B), so the
question takes no lock, and its cost does not grow with the records (`mt_interp::non_resumable`):
each kind has a weak table hashed by the identity hash, of whose places at most half have ever held
an entry, cleared ones counted. A reader needs no lock because an entry keeps its place, a full
table is replaced by a new one, and only a collection moves or clears anything, with the world
stopped, or takes the replaced table's storage. A writer's release fence after the entry, before
the exception leaves its hands, and the reader's acquire fence after it got the exception make the
entry visible to whoever has the exception. *Rejected:* a mark in the exception's header. H0 has no
free bit (ADR-001: the last one is reserved), so it would be a new format kind, and with it a
runtime layout version, a rule for the image and one for every copy.

**L.6 `TransactionFailure` (§19.8, §19.11.11).** `Kernel-Transactions`, a non-resumable `Error`
(layout A.2): the standardized failure of a transaction abort whose information is not
reconstructed typed. It carries the description (the tag, the explicitly converted payloads,
`isOmitted`, `isTruncated`, the bounded causes), its `tag`, a `reason` (`#descriptive`,
`#unsupported`, `#defaultActionReturned`, `#encodingExhaustion`, `#reconstructionExhaustion`) and, under exhaustion, the
minimal record; it answers `isDescriptive`, and its `messageText` is the tag's name. It never
masquerades as the original class (§19.11.7), retains no hidden reference (§19.8), and its own
typed schema lets it cross later boundaries. The specification names the class and what it
carries, not its protocol: the accessors `description`, `tag`, `reason`, `minimal`, `origin` and
`isDescriptive` are corpus choices.

*Amended 2026-12-03 (ADR-T01 H3, TESSERA):* `reason` may also be `#stepLimit` — an attempt's step
limit was reached (B.12); such a failure carries the packed minimal record, no description, the
tag `#StepLimitExceeded` and the origin `#error`. `TransactionFailure` answers `isStepLimit`, and
`TransactionFailure class >> reasons` lists `#stepLimit`; `isExhaustion` stays false for it. *Since 2027-01-01* the
same holds of `#allocationLimit`, with the tag `#AllocationLimitExceeded` and `isAllocationLimit` (B.12).

*Amended 2026-12-27:* at a further boundary the new `TransactionFailure` has the tag and the origin of the one
that crosses, each as the interned Symbol of the same characters (`Interpreter::interned_symbol`), whoever made
the Symbol. Where one of them is no completed Symbol, both are said as for any other exception.

Its `origin` is `#error` when the exception that crossed was an `Error` and `#nonError`
otherwise, decided by the class test the scope boundary uses (`Interpreter::is_error`), since
extraction may run no application method (§19.11.5), `isResumable` included. Unhandled it ends the
process, whatever the origin (*amended for 0.11.0*: §18.2, "The default action of `TransactionFailure`
does not return"). Up to 0.10.0 its `defaultAction` answered nil for `#nonError`, so that a forwarded
application `Notification` or `Warning` subclass without a schema of its own did not end a process
that the original, unhandled outside a transaction, would have left running. But the transaction was
lost, and the program was not told. The choice keeps the delivery what §19.8 requires — "a
standardized non-resumable `TransactionFailure`" with a safe type name, nothing hidden —; it does not
masquerade (§19.11.7): it is no instance of the original class, whose handlers do not run, and it is an
`Error`, so `on: Error do:` around `atomic:` sees the abort, which a failure of the transaction is. A
`Warning` subclass's own default action, application code of a discarded exception, never runs, so its
text is not printed.

One with the reason `#defaultActionReturned` (L.1) is no delivery of an export. Its `cause` is the
reconstruction that nobody took, its `tag` and its `origin` are that one's, and it has no description,
since the cause is there. It is allocated after the rollback, as a descriptive delivery is, behind the
same fault hook. When that fails, the transaction's reservation is armed for it, with the cause: a typed
delivery has not spent it (L.7). From the delivery on the frame below the signal holds it
(`NativeKind::Crossed`, `Forwarded`) and no longer the process, for the promise belongs to this crossing: a
handler or the default action can run a transaction of its own meanwhile and lose it in the same shortage. That
one's entry finds no reservation held and allocates its own. The frame gives it back to the process as it
leaves the stack, whatever ends it, unless the process has another by then; so an exception that a handler
takes costs the next entry no allocation, as before.

What has crossed can be the reservation itself, delivered in a shortage. "The default action of `TransactionFailure`
does not return" (§18.2), so no second failure is due, unless a program has changed that method (§28.3). If memory is
short again when it returns, the same object is signalled once more at the expression, as it was armed: the reason
is that of the first delivery, and no cause is there, which its minimal record says (detail omitted; §27.6.4).
Nobody has taken it, so the two deliveries are not concurrent (§27.6.5). The second signal is the last, however
long memory stays short: it is an ordinary one, as that of a fresh failure is, so where the changed action returns
again, the expression answers its value.

**L.7 Exhaustion and the reserved failure pool** (ADR-011's open item; decision queue 5;
X-27.6.10-03, F-34.3-184).

- Each process reserves one receiving-domain `TransactionFailure` per outstanding abort boundary
  at entry (B.4 step 1): outside any attempt and of class `Reporting`, so an entry that cannot
  reserve fails before effect with `ResourceExhausted`. Flattened nesting gives at most one
  boundary per process in M5; M6's `atomicNested:` reserves one per nested boundary at its entry.
  The reservation is allocated with `Interpreter::runtime_tag`'s tag, the domain a reconstruction
  lands in (L.4). An unused reservation stays with the process (`Process.reserved_failure`) and is
  reused only by an entry whose `runtime_tag` answers the same tag — the same receiving domain:
  a structured child's default lease, or the home region (B.4 step 1); another entry reserves
  anew. The steady state allocates nothing at entry.
- When encoding or reconstruction cannot allocate, or a fault hook fires, the rollback and the
  boundary complete regardless — they allocate nothing (B.7) — and the receiving domain receives
  the reserved instance filled without allocation: the reason, the tag Symbol when the schema names
  one, the origin (L.6), the packed minimal record; no rejected reference is kept (§27.6.4,
  §19.11.11). The
  reservation is spent, and the next entry takes a new one.

  *Amended 2026-12-03 (ADR-T01 H3, TESSERA):* the reserved failure is also delivered by B.12's
  abort, armed at its delivery as F.6's outer exhaustion is (ADR-020 F.5, the WS-X2.1 note), with
  the reason `#stepLimit` — the outer boundary's existing reservation, no new one, spent as under
  exhaustion. `mt_ledger::Reason` gains `StepLimit = 7` (`stepLimit`), and `Reason::ALL` holds
  eight: §27.6.4 lists its reason codes as a minimum, `VmFault = 6` being the precedent, so the
  Foundation does not change. Every match over `Reason` and every enumeration of `Reason::ALL` was
  checked: the one match is `Reason::symbol`; `from_u8` reads `ALL`; `mt-ledger`'s tests iterate
  `ALL` and `mt-facilities`' failure test lists every reason (`StepLimit` added); `mt-interp`'s
  `actors.rs` and `mt-ledger`'s `scopes.rs` construct reasons and match over none, and `leases.rs`
  and `mt-ledger`'s `actors.rs` name none. *Amended 2027-01-01:* `AllocationLimit = 8` (`allocationLimit`) joins it
  in the same way, for the other limit of B.12; `Reason::ALL` holds nine.
- Causal depth: the schema's `causalLimit`, by default `Limits::causal_depth` (16), as built; the
  boundary encodes the escaping exception's `cause` chain as the futures' encoder does, cut by
  identity and marked truncated (F-34.3-183's mechanism).

**L.8 The escape-schema rows at stage 5.** F-34.3-180 (an embedded discarded identity makes the
export a safe descriptive failure — a `TransactionFailure` with the tag and `isOmitted`, no
reference into the discarded chunks, the next collection clearing none), F-34.3-181 (one payload
object as `#survivingReference`: allocated before the transaction it survives with its identity and
rolled-back contents; allocated inside, it is rejected; the child-abort leg is M6's) and F-34.3-187
(establishing a schema inside a transaction — an exception or value class declared through the
compiler or `ValueClass named:…` — refused before effect, the class table, the schema and the code
epoch unchanged) are `sunit`; F-34.3-184 (reporting exhaustion preserving rollback and settlement)
and X-27.6.10-03 (exhaustion during encoding and during reconstruction) are `fault-injection`
(Q.1). The non-transactional schema rows stay stage 2's and run unchanged.

### M. Garbage collection and persistence (§29, §29.1; assumption A7)

- **Roots.** The record is traced with its process (`Process::trace`): undo entries (targets and
  old values), redo entries (targets and values), read-set entries of `SharedStorage` cells (the
  storage), the `afterCommit:` blocks, the checkpoint's copies, `reserved_failure`. Read-set
  entries of stripes hold no oop; the dedup filter is cleared at every collection.
- **Address-free keys.** The redo buffer's index and the dedup filter key on `(identity hash,
  unit)`, never on an address, and an entry compares its relocated oop, so a move rehashes nothing.

  *Amended 2026-12-06 (ADR-T01 H14, TESSERA):* the owned reads' objects are roots of the record
  (C.12); their index keys on identity hashes, and `Attempt::trace` forgets the one address the
  record keeps (`last`).
- **Proportional to live obligations (§29.1).** A record exists only while its attempt lives;
  commit and rollback truncate every log at once, so a discarded attempt's log is never traced
  again; a process keeps a log's capacity up to 4 096 entries and frees the rest.
- **Discard.** Chunks are marked at rollback and reclaimed by the next collection, after the
  process has dropped every frame above the boundary and its record (§29: "Abort permits
  reclamation only after affected execution has stopped accessing discarded state").
- **Saves stay quiescent (A7).** `Heap::save` refuses while an attempt is attached or owns
  undecided chunks (`ImageError::AttemptOpen`, built), and a live shared region other than region
  0 refuses the save (J.8). Neither the stripe table nor `GVC` is saved: a restored session's table
  starts unlocked at version zero, and the versions saved in `SharedStorage` orecs may lie above
  the clock, which D.3's lazy clock absorbs.

### N. Diagnostics and the web tool (§31, §4.16.7; ADR-008)

- `RuntimeDiagnostics attempts` (primitive `attemptsSnapshot`): the live attempts — pid, process
  name, retries, state (`#running`, `#parked`, `#committing`, `#retrying`), wait kind, the sizes of
  the read set, redo buffer and undo log, and, from M6, the transaction-local grants held —; counts
  and pids, never contents, locations or versions; bounded by a `limit`, oldest first. The
  selector, its fields and their names are corpus choices: §31 asks for diagnostics, not this
  protocol. `RuntimeDiagnostics processes` marks a process inside an attempt; `ledgerCounts` is
  unchanged.
- The read-only "provisional attempts" view of the roadmap: `diag.attempts`, in ADR-008's
  diagnostics namespace, answers `RuntimeDiagnostics attempts`, and `<mt-processes>` gains a section
  *Provisional attempts* under the badge *diagnostics*, rendered generically like `diag.grants`
  (ADR-018 K). `lifecycle.*` shows no attempt and, from M6, no transaction-local grant — §4.16.7's
  second treatment, as ADR-018 K states for regions. `tools/browser_check.py --attempts` (a
  throw-away server): one tab evaluates an attempt held at a checkpoint, a second finds it listed.
- `diag.waitChains` shows `#access` edges (I.4), `lifecycle.regions` shared regions (J.9).

### O. Primitives

Implemented beside the machinery they share — `mt_interp::transactions`, `mt_facilities::shared`,
`mt_interp::primitives::ownership` — and registered by `mt-tx` and `mt-facilities`. "Signals" means
before any effect.

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `atomicRun` | `Transaction class >> privateAtomic: aBlock` | B.1–B.7, L | `ResourceExhausted` (the reservation) | processState | Transactional; flattened inside (B.2) |
| `transactionIsActive` | `Transaction class >> isActive` | B.1 | never | processState | Transactional |
| `afterCommit` | `Transaction class >> afterCommit: aBlock` | H.4 | `InvalidArgument` (not a niladic block) | processState | Transactional |
| `sharedAwaitAt` | `SharedReference >> awaitAt:` | I.2, I.3 | `SubscriptOutOfBounds`, `AccessSuspended` | suspension | Transactional (I.3) |
| `sharedAwaitAtPut` | `SharedReference >> awaitAt:put:` | I.2, I.3 | `OwnershipError`, `SubscriptOutOfBounds`, `BoundaryViolation`, `AccessSuspended` | suspension | Transactional (I.3) |
| `sharedRegionCreate` | `SharedRegion class >> create` | J.1 | `TransactionEffectError`, `ResourceExhausted` | authority | Forbidden |
| `sharedRegionControl` | `SharedRegion >> control` | J.1, J.6 | `OwnershipError` | processState | Transactional |
| `attemptsSnapshot` | `RuntimeDiagnostics class >> attempts` | N | never | diagnostics | Diagnostic |

*Amended 2026-12-03 (ADR-T01 H3, TESSERA):* a row after `transactionWrittenObjects` (ADR-T01 H2),
in `corpus/PRIMITIVES.md` and `mt-tx`'s `PRIMITIVES`:

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `transactionStepLimit` | `Transaction class >> stepLimit: aCount during: aBlock` | B.12 | `InvalidArgument` (in the body: not a positive SmallInteger, not a niladic block), `TransactionEffectError` (in the body outside a transaction's attempt — the misuse class of the transaction rows, §4.11.4, not the argument shape's —; at the send inside a family member) | processState | Transactional |

And to "Changed:" below: `collectionRun` and `reductionRun` refuse with `TransactionEffectError`
before effect inside an attempt while a step limit is live (B.12).

*Amended 2026-12-03 (ADR-T01 H3, T47, TESSERA):* `transactionStepLimit` also serves `Transaction
class >> stepLimit: aCount key: aKey during: aBlock` (its arity says which), and three rows follow
it, in `corpus/PRIMITIVES.md` and `mt-tx`'s `PRIMITIVES`:

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `transactionStepPause` | `Transaction class >> privatePauseSteps: aKey` (the beginning of `uncounted: aBlock key: aKey`) | B.12 | `InvalidArgument` (at the send: a refused key); nothing else — `nil` outside a transaction's attempt, in a family member and with no live meter carrying the key | processState | Transactional |
| `transactionStepResume` | `Transaction class >> privateResumeSteps: aToken` (its end, in an `ensure:` block) | B.12 | never (a token naming no pause in force, or `nil`, does nothing) | processState | Transactional |
| `transactionStepCharge` | `Transaction class >> chargeSteps: aCount key: aKey` | B.12 | `InvalidArgument` (in the body: not a non-negative SmallInteger; at the send: a refused key) | processState | Transactional |

`transactionStepLimit` also signals `InvalidArgument` at the send for a refused key. And to
"Changed:": `exceptionSignal`'s and `exceptionOuter`'s handler search ends the pauses whose
activations it moves below (B.12).

*Amended 2026-12-06 (ADR-T01 H14, TESSERA):* two rows after `transactionStepCharge`, in
`corpus/PRIMITIVES.md` and `mt-tx`'s `PRIMITIVES`:

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `transactionRecordReads` | `Transaction class >> recordReads` | C.12 | `TransactionEffectError` (at the send inside a family member); nothing else — `nil` outside a transaction's attempt | processState | Transactional |
| `transactionReadObjects` | `Transaction class >> readObjects` | C.12 | never (an empty Array outside a transaction's attempt) | processState | Transactional |

*Amended 2026-12-28 (ADR-T01 B.4 and C.8, TESSERA):* two more rows after them:

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `transactionKeep` | `Transaction class >> privateKeep: aValue key: aKey` | B.12 | `InvalidArgument` (in the body: neither a SmallInteger nor a `ByteArray`; at the send: a refused key) | processState | Transactional |
| `transactionKept` | `Transaction class >> privateKeptKey: aKey` | B.12 | `InvalidArgument` (at the send: a refused key) | processState | Transactional |

*Amended 2027-01-01 (B.12, a limit on what a run allocates):* two rows after `transactionStepCharge`:

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `transactionAllocationLimit` | `Transaction class >> privateAllocationLimit: aByteCount key: aKey during: aBlock` (the inner half of `allocationLimit:during:` and `allocationLimit:key:during:`) | B.12 | as `transactionStepLimit` | processState | Transactional |
| `transactionLimitsRead` | `Transaction class >> privateLimitsRead` (their end, in an `ensure:` block) | B.12 | never | processState | Transactional |

And to "Changed:": `collectionRun` and `reductionRun` refuse with `TransactionEffectError` before
effect inside an attempt that records its owned reads (C.12); `byteBufferReplaceFrom` tells the
mode of its receiver's read when it copies the receiver within itself.

Changed: `allocationDomainSelect` accepts a `SharedRegion` (J.2); `sharedAt` and `sharedAtPut` go
through the mode (D.3, D.4) and signal `AccessSuspended` where they signalled `OwnershipError` for
a suspension (I.1); `exceptionResume` answers `TransactionBoundaryError` for the boundary kind
(L.5); `exceptionOuter` refuses inside an attempt an exception handled below its boundary (L.1);
`processName`, `processPriority` and `processIsTerminated` refuse another process's receiver
inside an attempt (H.1); `globalAt` reads through the mode (C.11); `transferUnitDefine` refuses a
shared region (J.6); `processesSnapshot` reports `#access` and marks attempts; every entry gains
its `TxClass` (H.1).

### P. Runtime-internal checkpoints

Each before or after an acceptance, never inside one (ADR-011 A.1 rule 5), and never inside a
commit step (D.6): `#atomicEntered` (the attempt established, before the body),
`#atomicBeforeCommit` (before any orec is locked), `#atomicCommitted` (after the release, before
the `afterCommit:` blocks and the transfer), `#atomicRetrying` (rolled back, before the backoff and
the next attempt; a cancellation point), `#atomicAbortIntercepted` (an exception crossing, before
the in-scope unwinding), `#atomicRolledBack` (after the rollback, before the reconstruction),
`#awaitParked` (a waiting access queued, before it parks), `#awaitBeforeAccess` (a waiting access
revalidated, before its linearization), `#sharedRegionCreateBeforeAcceptance`.

The six `#atomic…` checkpoints follow an effect — the entry, a rollback, a commit — so a hold
there cannot resume by re-sending (ADR-011 B.2), which would repeat it. The boundary frame
arrives at them through `frame_checkpoint` (`structured.rs`), as a scope's exit does: the frame's
phase records what is done, and a released hold steps the frame on from there. The other three
precede their effect, arrive through `Interpreter::runtime_checkpoint` and resume by re-send,
passing the arrival (ADR-011 A.1). An attempt's arrivals are recorded and never rolled back; a
retried attempt arrives again, and a script binds the *n*-th arrival with
`checkpoint:for:occurrence:` (ADR-018 I). A hold parks its process with nothing locked.

### Q. Tests and the stage-5 gate

#### Q.1 The rows

Under F's option (a), the administrator's choice, 37 rows stayed at stage 5, and the Foundation's
revision of 2026-10-20 added two (F-34.3-229, F-34.3-230): 39. The conformance packages' tests are
WS-D5's, the examples WS-C6's; the stream named is the one whose code makes the row pass; an
interleaving row names its orders, one test method each.

**Conformance-Transactions** (new, 13):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-002 | rollback-coverage | sunit | T1 | an outer `var` cell and an owned Array written inside `Transaction atomic:`, then an `Error`: the outside handler gets the reconstructed exception and reads both at their entry values |
| F-34.3-008 | rollback-coverage | sunit | T1 | hashes of objects allocated inside the attempt are those they keep after the commit — an `IdentitySet` filled inside the attempt with its fresh objects still answers `includes:` for each after the commit, a placement computed from the hashes observed before publication —; a pre-attempt object's hash survives an abort and a retry; two attempts' fresh objects are distinct (companion: `mt-heap`'s never re-issued IDs) |
| F-34.3-009 | cancellation | interleaving `cancelDuringRetry` | T1 | held at `#atomicRetrying` after a forced conflict, the attempt's process is cancelled: no further attempt starts, the state is the entry state, the process ends cancelled; a request recorded before the conflict survives the retry the same way |
| F-34.3-010 | rollback-coverage | sunit | T1 | `instVarAt:put:` on an owned object, `contextTempAt:put:` on the method's context and `thisContext` stored into an outer cell, in an aborted attempt: all restored. A return through an activation the abort discarded (`CannotReturn`) cannot be built in the image, where no reference into the discarded chunks survives (L.3): it is an `mt-interp` executor test |
| F-34.3-014 | rollback-coverage | interleaving `allocationDomainAcrossRetry` | T1 | under `region1 allocateDuring:`, an attempt selects `region2` and is forced to retry: its next attempt starts with `region1` selected; the exception and cancellation legs end with `region1` selected outside |
| F-34.3-090 | shared-memory | interleaving `conflictRecoveryIsSilent` | T2 | two attempts read and write one cell, the first held at `#atomicBeforeCommit` while the second commits: the first retries and commits; neither process sees an exception, a cancellation or a callback; both increments land; the first body ran twice (`#atomicEntered` occurrences) |
| F-34.3-111 | effects | sunit | T1 | inside an attempt `value`, `join`, `exception`, `awaitOutcome` on succeeded and failed futures, `cancel` of a finished task and a claim on a ready receiver: `TransactionEffectError` before effect; outside, each behaves as at stage 2 (a failed future's `value` signals its failure) |
| F-34.3-195 | cancellation | interleaving `cancelAtRetryPoint`, `cancelInRetriedBody` | T1 | attempt 1's in-scope `ensure:` never runs (it retried). A cancellation delivered at `#atomicRetrying` ends the process there, at the entry state, with no further attempt and only the outer `ensure:` run; one delivered in attempt 2's body runs attempt 2's `ensure:` once, restores the entry state, and the outer `ensure:` runs after the restore |
| F-34.3-196 | attempts | sunit | T1 (with X1) | the body signals E1 and an in-scope `ensure:` signals E2 while unwinding: the outside handler receives E2 reconstructed, the writes are discarded, the outer `ensure:` sees the restored state |
| F-34.3-198 | shared-memory | interleaving `otherWriterBeforeAbort` | T2 | an attempt reads and writes a cell and holds; another process writes the cell; the attempt aborts: the other value stands. Lexical leg: a child's snapshot of a `var` cell, written by the child, is untouched by the parent's abort |
| R-17.2-01 | rollback-coverage | interleaving `retryRestartsFromZero` | T1 | §17.2's example: every forced retry starts from 0, success leaves 1, a final abort 0 |
| F-34.3-229 | attempts | sunit | T1 | inside `Transaction atomic:` a `Warning` and a `Notification` that no inner handler accepts: the transaction continues and commits, `signal` answers nil, the warning's text appears on the `Transcript` at the commit and not at all after a forced abort, and the outer `on: Warning do:` and `on: Notification do:` never run; a new `Warning` signalled inside an inner `on: ZeroDivide do:` block also stays inside |
| F-34.3-230 | attempts | sunit | T1 (with X1) | an inner `on: Warning do:` forwards with `pass` and `outer` in turn (until 0.10.0 with `signal` too, L.1): each aborts the transaction (owned and shared writes back at their entry values), the outer `on: Warning do:` receives a fresh `Warning` with the message text, resuming it signals `TransactionBoundaryError`, and `retry` in the outer handler runs a new transaction that commits |

**Conformance-SharedAccess** (new, 9):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-215 | suspended-access | sunit | A9 | the owner's alias into a subregion lent exclusively, and a write under a read-only borrow of a storage: `AccessSuspended`, caught by an `OwnershipError` handler; a stranger's access is `OwnershipError`, not `AccessSuspended` |
| F-34.3-216 | suspended-access | interleaving `waitingWritersInOrder`, `waiterRevalidates` | A9 | W1 then W2 wait under a read-only borrow; at its return W1 writes, then W2 (`#awaitBeforeAccess` order, the final value W2's); a second borrow accepted before W1 runs sends W1 back to wait |
| F-34.3-217 | suspended-access | sunit | A9 | the borrowing child and its own fork `awaitAt:put:`: `AccessSuspended` at once, nothing queued |
| F-34.3-218 | suspended-access | interleaving `cancelWaitingWrite` | A9 | a waiting write cancelled at `#awaitParked`: the cell unchanged after the return, the holder unaffected, the next waiter proceeds |
| F-34.3-224 | shared-regions | sunit | A9 | futures read and write an object of a shared region through its methods: every value read was written, per slot in one total order; both executors, the soak |
| F-34.3-225 | shared-regions | sunit | A9 | storing a process-owned Array into a shared region's object: `BoundaryViolation`, slot unchanged; a value, a `SharedReference` and another region object store |
| F-34.3-226 | shared-regions | interleaving `writesDuringReadOnlyRegionBorrow` | A9 | the manager lends the region read-only; while the child holds, writes through the manager's, a future's and the child's aliases are `AccessSuspended` and reads proceed; after `#leaseReturned` writes work |
| F-34.3-227 | shared-regions | sunit | T2 (with A9) | writers set two region objects' slots to one increasing value inside `atomic:`; ordinary readers reading one then the other never see the second below the first; the soak |
| F-34.3-228 | shared-regions | sunit | A9 | a future holding only the `SharedRegion` allocates into it, and the creator reaches and writes the object; an object allocated before stays where it was (its store into the region is `BoundaryViolation`) |

**Conformance-Schemas** (6, stream X1, `sunit`): F-34.3-055 (a value with non-key fields
reconstructs across an abort boundary with every field, its class and `=`), F-34.3-056 (a value
equal by key to an admissible one but embedding an identity allocated in the aborted attempt: a
descriptive `TransactionFailure`, no reference), F-34.3-057 (typed reconstruction runs no `new`,
`initialize`, accessor or printer: `ConformanceCountingFailure`'s counters unchanged, and a value
payload of `ConformanceCountingValue`, whose class-side constructor counts its calls, copied out
with that counter unchanged), F-34.3-180, F-34.3-181, F-34.3-187 (L.8).

**Conformance-Exhaustion** (2, stream X1, `fault-injection`, skipped without the cargo feature):
F-34.3-184 and X-27.6.10-03 — `(DuringFailureEncoding, Reporting, FailureEncode)` and
`(DuringFailureEncoding, Reporting, FailureReconstruct)` at the first allocation: owned and shared
state back at entry values, the process continues with the reserved `TransactionFailure`
(`#encodingExhaustion`, `#reconstructionExhaustion`), no reference into the discarded chunks; and
`(BeforeCompoundAcceptance, Reporting, AttemptEntry)`: `ResourceExhausted` before effect, no
attempt. At stage 5 the settlement these rows preserve is the process's own — it continues with
the reserved failure and later settles normally —; the legs that settle children of the attempt
under exhaustion need children inside an attempt, which M5 has none of (G), and M6 adds them to
the same tests, as it adds F-34.3-181's child-abort leg (L.8).

**Conformance-SafeCallables** (3): F-34.3-154 (`sunit`, T1: a shareable callable whose body reads
the clock is refused inside an attempt, works outside), F-34.3-155 (`interleaving`
`callableAcrossRetry`, T1: a callable built in attempt 1 snapshots a shared cell that a conflicting
commit then changes; the callable the transaction commits carries attempt 2's snapshot; after an
abort no handle remains), F-34.3-156 (`sunit`, X1: a failure carrying a callable allocated in the
aborted attempt as `#survivingReference`: a descriptive `TransactionFailure`; one built before the
transaction survives).

**Conformance-ValueEvolution** (1): F-34.3-124 (`sunit`, T1): a new value version established
outside; inside `atomic:` a migration replaces values in an owned `Dictionary` and a
`SharedDictionary` and then fails: every replacement is undone and the old values keep their
classes; the same migration committing replaces them all.

**Examples-ProgrammingModel** (4, stream C6, `sunit`, each with its narrative in
`docs/understand/programming-model/`): E-33.6-16 (a domain exception keeping its class and payload through
typed reconstruction across `Transaction atomic:`), E-33.6-17 (explicit omission of a working
object, no hidden reference), E-33.6-18 (a discarded identity embedded in a value rejected),
E-33.6-19 (descriptive conversion keeping a domain tag, a `TransactionFailure` that is not the
original class).

**mt-conformance** (1, `rust-harness`, linked by hand): R-3.4.1-01,
`mt-conformance::tx_rows::owner_only_access_records_rollback_state_only` (C.10; T1 with T2).

**Counts.** By form: 26 `sunit` (4 of them examples), 10 `interleaving`, 2 `fault-injection`, 1
`rust-harness`. By primary stream: WS-T1 15, WS-X1 9, WS-A9 8, WS-C6 4, WS-T2 3. By package:
Conformance-Transactions 13, Conformance-SharedAccess 9, Conformance-Schemas 6,
Examples-ProgrammingModel 4, Conformance-SafeCallables 3, Conformance-Exhaustion 2,
Conformance-ValueEvolution 1, mt-conformance 1. Under F's option (b) the twelve rows of F join as
interleavings of a `Conformance-TransactionLocal` package; under option (c) as `rust-harness` rows
in `tx_grants.rs`.

#### Q.2 Re-staged rows

Under option (a), F-34.3-080 to F-34.3-089, F-34.3-091 and R-34.3-01 move to stage 6 through the
matrix's hand-maintained `stage` and `notes` fields (never by editing generated text), each note
naming this record; their tests are M6a's. The gate then covers 227 rows: the 188 of stages 1 to 4
and the 39 of stage 5, two of which the Foundation's revision of 2026-10-20 added (D33).

#### Q.3 Rows of earlier stages that gain legs

The stage-4 tests that compare a fault's class name with `#OwnershipError` where I.1's rule now
gives `AccessSuspended` — F-34.3-018, F-34.3-020, F-34.3-098, F-34.3-104, F-34.3-136, F-34.3-165,
F-34.3-170 and F-34.3-204 by the rule as I.1 applies it — compare with `#AccessSuspended`
(WS-A9.1), and `conformance/stage4-plan.toml`'s `assertion` texts say so; the comparisons the rule
leaves alone stay, and handlers of `OwnershipError` keep receiving both. F-34.3-017 (stage 2,
shared writes rejecting owned references) gains a shared-region and a region-0 leg (J.4, D.7).
The stage-2 escape-schema rows run unchanged; F-34.3-185's `ProtectedSemanticsError` stays the
futures' answer (L.5). Every row of stages 1 to 4 is re-run under both executors.

#### Q.4 Runtime suites and the exit tests that are not rows

- `Kernel-Tests` gains `TransactionTest` (entry, flattening, commit and abort paths, retries forced
  by scripts and by a code change, `afterCommit:` and `isActive`, the gate per category, a fatal end
  inside an attempt), `TransactionLitmusTest`, `SharedRegionTest` and `AwaitAccessTest`;
  `HandOverTest` gains an attempt preempted on one worker and resumed on another, which keeps
  allocating into its own chunks and commits (H1 with chunks); `SharedCellLitmusTest` gains
  shared-region slots and `var` bindings.
- Rust: `mt-authority` (TL2's extension and lazy clock with D.3's hooked
  `extension_samples_before_revalidating`, validation, commit and its failure paths, older wins,
  release versions, a grant's return above the clock; the stripes; the access queue's baton on
  every exit), `mt-process` (the record, the checkpoint's copy and restore), `mt-heap` (attach and
  detach, `outside_attempt`), `mt-interp` executor tests (chunks across migration and preemption,
  a retry dropping frames without cleanups, rollback allocation-free under the guard, the reference
  executor never meeting a held orec, a fatal end rolling back, F-34.3-010's `CannotReturn` leg,
  C.11's debug assertion), and `mt-conformance`'s `tx_rows.rs`, `tx_stress.rs` (with D.3's three
  grant cases), `tx_grants.rs` and the extended `shared_cells.rs`.
- **Strong-isolation stress** (exit): `tx_stress::readers_never_see_a_partial_commit` — eight
  transactional writers keep `x + y = 0` over two cells, two stripe locations and two `var` bindings
  while eight ordinary readers count a pair as torn only when `x`'s version is unchanged after `y`'s
  read (the spike's method), with a negative control that bypasses the orec and must find torn
  pairs —; in the image, `TransactionLitmusTest >> testOrdinaryReadersNeverSeeAPartialCommit`
  (F-34.3-227's shape over cells and `var` bindings), under both executors and the soak.
- **SC litmus** (exit): SB, MP and IRIW over shared-region slots and `var` bindings beside the
  cells, each also with a transactional writer (MP's data and flag published by one commit), in
  `shared_cells.rs` and `TransactionLitmusTest`.
- **Opacity** (exit): `tx_stress::live_attempts_never_see_an_inconsistent_snapshot` (readers inside
  attempts check `x + y = 0` before they commit and count a violation); in the image,
  `testZombieNeverRuns`, scripted — T reads `x` and holds, W commits `x + 1`, `y − 1`, T resumes and
  reads `y`, which must retry T before it can observe `x + y ≠ 0` (a `ZombieObserved` error would
  cross the boundary) — and unscripted under the soak. The scripted test cannot reach the window
  inside an extension's step; D.3's hooked unit test does.

#### Q.5 The stage-5 plan

`conformance/stage5-plan.toml` (one `[[row]]` per row, the fields of the stage-4 plan) and
`tools/stage_plan.py --stage 5` with `STAGES[5]`: facilities `attempts`, `rollback-coverage`,
`cancellation`, `effects`, `shared-memory`, `failure-export`, `exhaustion`, `suspended-access`,
`shared-regions`, `safe-callables`, `value-evolution`, `instrumentation`; packages
`Conformance-Transactions`, `Conformance-SharedAccess`, `Conformance-Schemas`,
`Conformance-Exhaustion`, `Conformance-SafeCallables`, `Conformance-ValueEvolution`,
`Examples-ProgrammingModel`, `mt-conformance`; streams `WS-T1`, `WS-T2`, `WS-X1`, `WS-A9`, `WS-C6`,
`WS-D5`, `WS-E6`; checkpoints P's nine with `sharedWriteBeforeAcceptance`, `leaseReturned` and
`scopeForkAccepted` (I's and J's interleavings bind a borrow's return). `tools/tests/
test_stage_plan.py` pins the stages as `[2, 3, 4, 5]` (A.7). `docs/maintain/conformance.md` gains
"Stage 5 plan" with the harness patterns: forcing a retry (hold an attempt at
`#atomicBeforeCommit` and commit a conflicting write, or change code under it); observing what a
rollback discards through checkpoint arrivals, which survive it; occurrence-qualified bindings for
retried attempts; logs written outside attempts.

#### Q.6 The gate

```sh
# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build
./target/release/manytalk test --coverage -o build/results.json
./target/fi/release/manytalk test --filter Conformance-Exhaustion --filter Example29 \
    --coverage -o build/results-fi.json
# 2. The Rust rows and companions
MT_RESULTS=build/rust.json cargo test -p mt-conformance --test ledger_rows --test lease_rows \
    --test tx_rows
# 3. The soak (parallel executor): stage 4's selection plus M5's suites
./target/release/manytalk test --parallel --seeds 1..1000 --filter Conformance- \
    --filter Examples-ProgrammingModel --filter SchedulerTest --filter ConcurrencyFacilitiesTest \
    --filter HandOverTest --filter SharedCellLitmusTest --filter TaskSchedulingTest \
    --filter RuntimeTablesTest --filter ReferenceFreeValueTest --filter ExportProjectionTest \
    --filter ActorTest --filter PrimitiveBarrierTest --filter TranscriptServiceTest \
    --filter SystemChangeNotifierTest --filter BorrowTest --filter AllocationLeaseTest \
    --filter TaskScopeTest --filter ParallelCollectionTest --filter ReductionTest \
    --filter StructuredPlanTest --filter StructuredTurnTest --filter CapturePlanTest \
    --filter TransactionTest --filter TransactionLitmusTest --filter SharedRegionTest \
    --filter AwaitAccessTest --filter TransactionFailureTest --filter SharedDictionaryTest \
    --filter SharedQueueTest --coverage -o build/results-soak.json
./target/fi/release/manytalk test --parallel --seeds 1..1000 --filter Conformance-Exhaustion \
    --filter ExportProjectionTest --filter ActorTest --filter Example29 \
    --filter TransactionFailureTest --filter TaskScopeTest --filter ParallelCollectionTest \
    --filter StructuredPlanTest --coverage -o build/results-fi-soak.json
MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000 cargo test -p mt-conformance \
    --test ledger_rows --test lease_rows --test tx_rows
# 4. Both executors, every row of stages 1 to 5 (227 with D33), every test over 1000 seeds
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 5 --require-mode reference,parallel \
    --require-soak 1000
python3 tools/stage_plan.py --stage 5 --check   # and --stage 4, 3, 2
python3 tools/conformance_sync.py --check
# 5. The exit tests that are not rows, release build
cargo test --release -p mt-conformance --test tx_stress --test shared_cells --test tx_grants
```

The interleaving rows also run over reference seeds 1..300 (`--filter Conformance-Transactions
--filter Conformance-SharedAccess --filter Conformance-SafeCallables`, the last for F-34.3-155's
interleaving); the new tests run under `MANYTALK_GC_STRESS` in both executors
before their stream merges. **M5's exit** is this gate, `manytalk test --parallel --timeout 120`
with the counts of `manytalk test`, the browser checks including `--attempts`, and D.1's, D.8's and
D.9's measurements recorded.

*Amended at the merge of WS-D5's round 2 (2026-10-21):* step 3's soak adds
`TransactionFailureTest`, `SharedDictionaryTest` and `SharedQueueTest`, and the fault-injection
soak `TransactionFailureTest` with M4's `TaskScopeTest`, `ParallelCollectionTest` and
`StructuredPlanTest`, whose injection tests no earlier soak ran in that build. The gate is one
command, `scripts/stage5-gate.sh --seeds 1000` (docs/maintain/conformance.md "The stage-5 gate"): it builds
the release binaries and a fresh image, runs the steps above with the exit tests, the interleaving
rows and the checks before step 4, each under a wall-clock limit, and ingests last, writing the
matrix only when every step before it passed; `tools/tests/test_stage5_gate.py` keeps its
selections covering every row's test.

### R. Streams, rounds and slices

**WS-T2.0, the stripe measurement** (before M5.0): D.1's striped variant in
`spikes/versioned-cell` and its decision in Evidence. It comes first because its fallback, an
inline orec in `var` bindings, would change `global_binding`, whose layout M5.0 fixes. Done
2026-10-20: the fallback (D.1).

**Slice M5.0, vocabulary** (integrator): A.1–A.7 and nothing that behaves differently — `mt-core`
(ids, layouts, well-known classes, fault operations, layout version 7, with D.1's fallback layout,
which WS-T2.0 called for), `mt-process` (the `attempt` types, `Process.attempt` and
`reserved_failure`, `AtomicBoundary`, `AccessWait`, `WaitReason::Access`, tracing), `mt-authority`
(`mode` with `Plain`, the barrier generic over it, the `tm` and `orecs` types,
`AccessFault::Suspended`, `Resolution::Shared`, `cache_sh` and its flush, the signature of
`Recipient::AbortBoundary`), `mt-heap` (`outside_attempt`), `mt-interp` (`run_for` over `Plain` with
`Step::ModeSwitch`, `PrimitiveEntry.tx` with the classification table and the empty `fun_in_attempt`
slot, the `TxHooks` type, the `transactions` stubs, the signature of `retry_attempt`; `sharedAt` and
`sharedAtPut` routed through the mode, behaviour unchanged), `mt-tx` (the registration table,
`install`), the corpus skeletons with class comments, `corpus/PRIMITIVES.md`, `STAGES[5]` with an
empty `stage5-plan.toml` and `test_stage_plan.py` pinning `[2, 3, 4, 5]`, `--orec-stripes` and the
amendments below. The matrix's re-staging, which F's question decided, landed before M5.0 ("The
administrator's decisions"). What M5.0 leaves out belongs to the slice that first needs it: the
interim `TxHooks` bodies and the `InAttempt` mode to WS-T1.1, the recipient's body to WS-X1.1, the
bytecode park (`Denied::Wait`, `ReExecute`) to WS-A9.3. *Verifies*: `scripts/check.sh` green; both
suites with unchanged counts; the image rebuilt at layout version 7 and `manytalk inspect` otherwise
unchanged; the `Plain` benchmark within noise (C.1).

**Round 1** (M5a, E.1) — four streams branching from M5.0, and the harness:

- **WS-T1, transactions core.** Owns `mt-process` (`attempt.rs`, `frame.rs`, `lib.rs`),
  `mt-interp` (`exec.rs`, `transactions.rs`, `unwind.rs`, `executor.rs` — `run_one`,
  `run_claimed`, `end_run`, and `settle_from` for B.7's fatal end —, `send.rs`, `lib.rs`'s
  `run_for`, `blocks.rs`'s `materialise`, `runtime.rs`'s `intern` and trusted accessors,
  `primitives/mod.rs`, `primitives/processes.rs`, `primitives/system.rs`), `mt-heap` (`alloc.rs`),
  the class `Transaction`, `TranscriptStream`'s deferral (H.4), `TransactionTest` and
  `HandOverTest`'s attempt case. Slices: **T1.1** attempts over owner-only state — entry and the
  boundary frame, the `InAttempt` mode with the undo log and the attempt's own allocations
  recognised by range, contexts and the checkpoint copies, commit and abort through interim
  `TxHooks` bodies, normal exit and transfers, cancellation through the boundary, chunks attached
  per quantum, quota credits, runtime metadata outside the attempt; **T1.2** TL2 inside attempts,
  paired with WS-T2.1 — `SharedStorage` cells through `tm::read` and `tm::write`, the retry
  transition (frames dropped without cleanups, backoff, the retry point as a cancellation point),
  retries from reads and commits, C.10's cell legs; **T1.3** the effect gate in force with L.1's
  interception and H.4 — `afterCommit:` and the `Transcript`'s deferral — in one slice,
  `isActive`, code changes dooming attempts (B.10), the fatal end, `attemptsSnapshot` with
  `RuntimeDiagnostics attempts` (N); **T1.4** C.11's trusted-accessor audit with its debug
  assertion. Delivers to WS-X1 the boundary's calls of `TxHooks`, to WS-A9 `retry_attempt` with
  `RetryWait`.
- **WS-T2, shared-memory TM.** Owns `mt-authority` (`tm.rs`, `orecs.rs`, `shared.rs`, the bodies of
  `Plain`'s shared accessors), `mt-conformance` (`tx_stress.rs`, `shared_cells.rs`),
  `spikes/versioned-cell`, `TransactionLitmusTest` and `SharedCellLitmusTest`'s additions. Slice
  **T2.1**, TL2 over cells: reads with the lazy clock and D.3's sample-first extension with its
  hooked unit test, the redo buffer, the commit with older wins and `max(wv, v + 1)`,
  `return_exclusive` releasing `max(GVC, saved) + 1`, `wait_for_hold` waiting for commits and
  asserting the reference executor never meets a hold, and the Rust stress, litmus and opacity
  tests over cells with D.3's `SharedStorage` grant case. The round's critical path is M5.0 →
  T2.1 → T1.2 → T1.3.
- **WS-X1, failure export.** Owns `mt-tx` (`export.rs`, the bodies of `TxHooks`), `mt-facilities`
  (`failure.rs`: the boundary recipient's body, values copied out, descriptive delivery as
  `TransactionFailure`, `outside_attempt` allocations; `projection.rs`: reads through the
  attempt's view), `mt-interp/src/primitives/exceptions.rs` (L.5; T1.3's `exceptionOuter` arm
  merges through it), the classes `TransactionFailure` and `TransactionBoundaryError`, `Exception >>
  resume:`. Slice **X1.1**: export, reconstruction, the reservation and exhaustion (L.3–L.7)
  over T1.1's boundary, replacing the interim hook bodies.
- **WS-A9, suspended and shared access.** Owns `mt-authority` (`grants.rs`, `tables.rs`,
  `barrier.rs`'s dispatch, `boundary.rs`, `context.rs`), `mt-ledger` (`leases.rs`: the wake at a
  return, the ancestry query), `mt-facilities/src/shared.rs` and the registry
  `mt-facilities/src/lib.rs`, `mt-interp` (`primitives/ownership.rs`, the `Resolution::Shared`
  arms of bulk primitives, `actor_diagnostics.rs`, `processes_snapshot`'s wait kind), the classes
  `AccessSuspended` and `SharedRegion` and `SharedReference`'s waiting forms, `AwaitAccessTest`,
  `SharedRegionTest`, `mt-conformance/tests/tx_grants.rs`, and the stage-4 tests I.1 changes.
  Slices **A9.1**, `AccessSuspended` and the stage-4 comparisons (I.1); **A9.2**, the waiting
  forms, the queues with their baton rule, the at-once rule and the diagnostics (I.2, I.4), the
  in-attempt form after T1.2 (I.3).
- **WS-D5, conformance harness.** Owns `STAGES[5]`, `conformance/stage5-plan.toml`,
  `corpus/Conformance-Transactions` and `Conformance-SharedAccess` (new), the additions to
  `Conformance-Schemas`, `-Exhaustion`, `-SafeCallables` and `-ValueEvolution`,
  `mt-conformance/tests/tx_rows.rs`, and `docs/maintain/conformance.md`'s "Stage 5 plan". Round 1: the plan,
  and every row's test written as the specification demands, skipping with `needs <slices>
  (ADR-019 R)` until those slices merge.

**Region 0 until T2.2.** A write inside an attempt to a region-0 location — a `var` class
variable, a class-side `var` slot, a region-0 object's slot — is refused before effect with
`TransactionEffectError` naming the staging ("region 0 inside transactions arrives with WS-T2.2"),
a staged limitation in H.1's sense; T1.1 builds the refusal into `InAttempt`'s `write_shared` for
region 0 and T2.2 removes it. Writing in place under the undo log would show tentative values to
other processes and let an abort's replay overwrite their later writes (§3.4; §17.2: rollback
"must not overwrite another process's valid changes by restoring an old physical snapshot").
Reads of region-0 locations inside an attempt stay today's single sequentially consistent loads,
untracked: until T2.2 an attempt may see two `var` bindings as of different moments, a documented
gap of round 1's builds only. What depends on region-0 writes inside attempts is verified at T2.2
or later — R-3.4.1-01's `var` leg (complete at A9.4), and the isolation stress and litmus tests
over `var` bindings —; F-34.3-002's "outer `var` cell" is a lexical cell, owner-only (C.3), and
unaffected. A kernel method that writes a `var` class variable meets the same refusal inside an
attempt, and round 1's tests that would run one skip, naming T2.2.

**Round 2** (M5b, E.1):

- **WS-T2**: **T2.2** region 0's orecs for ordinary and transactional accesses — `var` bindings
  under their inline orec, class-side `var` slots through `exec.rs`'s class-side path and region-0
  objects under stripes, merged through WS-T1 — and the litmus and stress tests over stripes;
  **T2.3** the commit clock (D.8) and the §34.4 measurements (D.9).
- **WS-A9**: **A9.3** §4.16.6's mechanism for `TransactionLocal` grants, with the bytecode park and
  its Rust harness (F.3); **A9.4** shared regions after T2.2 (J), with D.3's shared-region grant
  cases in `tx_stress`.
- **WS-X1**: **X1.2** projections and surviving references in the attempt's view, and the examples'
  support.
- **WS-C6, corpus and examples**: E-33.6-16 to E-33.6-19 with their narratives; the kernel's
  adoption of `SharedDictionary`'s and `SharedQueue`'s compound operations under `Transaction
  atomic:` (the roadmap's "M5–M6" corpus row); `docs/learn/getting-started.md`'s transactions section;
  class comments; `docs/use/compatibility-plan.md`.
- **WS-E6, web tools**: `diag.attempts` and the *Provisional attempts* section, shared regions under
  `lifecycle.regions`, `#access` edges in `diag.waitChains`, `tools/browser_check.py --attempts`,
  `web/embed.py`, `docs/use/web-tools.md`, ADR-008's note.
- **WS-D5, round 2**: every row green under both executors, `MANYTALK_GC_STRESS` and 300 reference
  seeds.

**Round 3** (integrator): the merges, the 1000-seed soaks and the gate (Q.6), Evidence (D.1, D.8,
D.9), the browser checks, and M5's close in README, roadmap, architecture and CHANGELOG.

**Shared files and the order of integration.**

- `barrier.rs` is M5.0's generic skeleton and then WS-A9's dispatch; WS-T2's bodies live in
  `mt-authority/src/shared.rs` and `orecs.rs` behind `mode`, so T2 does not edit it.
- `exec.rs` is WS-T1's: WS-T2.2's class-side change reaches it through the mode and merges through
  T1; WS-A9.3 adds the `Denied::Wait` arms, reviewed by T1.
- `mt-authority/src/shared.rs` is WS-T2's: A9.3's `pending_external` helpers land in it after
  T2.2 has merged, reviewed by T2. `mt-facilities/src/shared.rs` is WS-A9's once M5.0 has routed
  `at` and `at_put` through the mode.
- `mt-facilities/src/lib.rs`, the registry, is WS-A9's after M5.0; another stream's registration
  merges through it.
- `processes_snapshot`: A9.2's `#access` wait kind merges before T1.3's attempt mark.
- `resolve_object`'s audit (A9.4) reaches the encoder's projections in `projection.rs`, WS-X1's:
  A9.4 merges before X1.2, which rebases on it.
- T1.4's audit touches every stream's files: it merges last in round 1, after X1.1, A9.1 and
  A9.2, and from then on its debug assertion holds round 2's slices to C.11's rule.
- `Kernel-Tests`: `TransactionTest` and `HandOverTest`'s case are WS-T1's, `TransactionLitmusTest`
  and `SharedCellLitmusTest`'s additions WS-T2's, `SharedRegionTest` and `AwaitAccessTest`
  WS-A9's.
- `executor.rs`'s `settle_from`, WS-F3's in M4, is WS-T1's in M5.

**What each slice verifies**, beside its own unit and executor tests:

| Slice | Verifies |
|---|---|
| T2.0 | D.1's measurement and decision in Evidence, before M5.0 |
| M5.0 | `scripts/check.sh` green, suite counts unchanged, the image at layout version 7, the `Plain` benchmark within noise |
| T1.1 | F-34.3-002 (through the interim hooks; again at X1.1), F-34.3-008, F-34.3-010 (its `CannotReturn` leg an `mt-interp` executor test) and R-17.2-01's success and abort legs; chunks follow a migrated and a preempted attempt; the attempt's own objects take no undo entry; a region-0 write inside an attempt refused before effect; rollback allocation-free under the guard; no reference cleared into discarded chunks over the suite |
| T2.1 | TL2's unit tests with `extension_samples_before_revalidating`; `tx_stress` and `shared_cells` over cells — isolation, SB, MP, IRIW, opacity, an exclusive borrow across read-only attempts — under both executors |
| T1.2 | F-34.3-009, F-34.3-014, F-34.3-090, F-34.3-124, F-34.3-155, F-34.3-195, F-34.3-198, R-17.2-01's retry leg, R-3.4.1-01's cell legs, `testZombieNeverRuns` |
| T1.3 | F-34.3-111, F-34.3-154, F-34.3-229, F-34.3-230; L.1's tests — a warning and a notification unhandled inside `atomic:` and forwarded by an inner handler, a `TestFailure` inside `atomic:`, a forwarded schema-less `Notification` subclass crossing as a `TransactionFailure` that answers nil unhandled (with X1.1), `outer` and `pass` from below the boundary — with `afterCommit:` and the `Transcript`; the class comments of `Warning` and `Notification` stating their behaviour inside a transaction; retries forced by code changes, at a send, at a backward jump of an inlined loop and at a rebound constant; `ModeSwitch` absorbed by `run` and `step`; `TransactionTest` complete |
| T1.4 | every trusted-accessor call site classified, `Plain`'s trusted reads of shared locations included; the debug assertion silent over both suites; `begin_signal`'s and `globalAt`'s tests |
| X1.1 | F-34.3-196 (over T1.1), F-34.3-055 to F-34.3-057, F-34.3-156, F-34.3-180, F-34.3-181, F-34.3-187, and in the fault-injection build F-34.3-184 and X-27.6.10-03; `TransactionFailure`'s `origin` and its default action (L.6) |
| A9.1 | F-34.3-215; I.1's stage-4 comparisons re-derived, `stage4-plan.toml` updated, the stage-4 gate's counts unchanged |
| A9.2 | F-34.3-216 to F-34.3-218; the baton on every exit — a cancelled head, a failed revalidation, a fatal end; `#access` edges in `waitChains`; the in-attempt form |
| T2.2 | round 1's refusal of region-0 writes inside attempts lifted; the harness over stripes and `var` bindings; F-34.3-017's region-0 leg (Q.3) |
| A9.3 | `tx_grants.rs` under both executors |
| A9.4 | F-34.3-224 to F-34.3-228 (F-34.3-227 with T1.2 and T2.2); R-3.4.1-01 complete; F-34.3-017's shared-region leg; D.3's shared-region grant cases, a grant installed inside the quiescence round with every cache flushed there (J.6) |
| T2.3 | D.8's decision and D.9's numbers in Evidence |
| X1.2 | projections in the attempt's view; E-33.6-16 to E-33.6-19 with WS-C6 |
| D5 | the plan checked against the matrix; every skeleton skipping with its slices named, then every row green |
| C6, E6 | the examples' narratives; `browser_check.py --attempts` |

Every slice keeps `scripts/check.sh` green and both executors' suite counts equal, runs its new
tests under `MANYTALK_GC_STRESS` in both executors and over at least 100 parallel seeds before it
merges, and carries its documentation: rustdoc, class comments, `corpus/PRIMITIVES.md`, the
CHANGELOG line and the roadmap's progress.

## Consequences

- Ordinary execution pays nothing for transactions on owned and immutable data: the mode is chosen
  per quantum and switched only where an attempt begins or ends, never tested per access or per
  primitive call (`send::<Plain>` has no test); a process inside an attempt pays an attach and a
  detach of its chunks per quantum and a code-epoch compare per send, backward jump and
  sealed-binding read.
- `var` bindings pay the versioned protocol over their own orec, one slot more per binding: about
  0.45 ns more than today's single sequentially consistent load per L1-resident read. Class-side
  `var` slots, region-0 objects and shared regions pay it over a striped orec: about 0.75 ns more
  per L1-resident read, and 2.4–2.7 ns per read with 16 concurrent readers (WS-T2.0). Every write
  costs one CAS and one release more. Sealed bindings stay plain loads; a bound `once` binding is
  an acquire load.
- Inside an attempt an owned write adds an undo entry (once per unit while the filter holds it), a
  shared read a read-set entry, a shared write a redo entry, and the attempt's own objects none; a
  transaction with no shared write commits without a lock or a clock tick.
- Under §18.1 as revised (L.1), an `Error`, or any exception but a `Warning` or `Notification`,
  unhandled inside `Transaction atomic:` aborts the transaction and reaches outer handlers as a
  fresh reconstruction, a typed instance or a `TransactionFailure`, never as the original object,
  and cannot be resumed; code that caught the original class outside keeps working for typed
  schemas. A `Warning` or `Notification` unhandled inside leaves the transaction running — its
  default action runs there, a warning's text printed at the commit — and outer handlers see it
  only when a handler inside forwards it with `pass` or `outer` (until 0.9.3 also with `signal`,
  which raises it anew inside since 0.10.0, §18.1), which aborts the transaction. A forwarded subclass without its own schema arrives as a `TransactionFailure`,
  which answers nil unhandled. `outer` and `pass` of an exception handled below the attempt are
  refused inside it.
- Inside a transaction every effect without a transactional variant is refused before effect, the
  observation of futures, tasks and other executions' lifecycles included; `Transcript` output
  appears at the commit.
- A suspended access is `AccessSuspended`, still an `OwnershipError`, and eight stage-4 tests
  compare the new class name; `awaitAt:` waits in arrival order, passes the turn on every exit and
  promises no progress against ordinary grants.
- Grants and registrations over shared regions are installed inside a quiescence round that
  flushes every process's caches, parked ones included, before it releases the world; an
  exclusive `SharedStorage` borrow returns its cells at a version above the clock.
- Until slice T2.2, round 1's builds refuse writes to region-0 locations inside attempts.
- Shared regions let class-side and cross-process mutable objects exist without a service, at the
  shared-access cost, with compound updates under `atomic:`.
- The runtime layout version advances to 7 and images are rebuilt; an image keeps region 0 as its
  only shared region.
- Under F's option (a), the administrator's choice, M5's exit gives twelve rows to M6, whose 38 live
  rows become 50.

## Evidence

`spikes/versioned-cell` (ADR-006 Evidence) bounds the protocol: an L1-resident shared read costs
0.76 ns, an ordinary write without a tick 1.38 ns, an 8-read/4-write transaction 26 ns, and one
ticking clock caps the machine at 14–28 M commits per second. M5 records here D.1's stripe
measurement before M5.0, and at its close D.8's commit clock and D.9's §34.4 costs.

**D.1's stripes** (WS-T2.0, 2026-10-20; `spikes/versioned-cell/RESULTS.md` (6)). At the default
2¹⁸ an L1-resident striped read costs 1.24–1.26 ns (budget 1 ns; 1.11 ns without `mix`'s multiply),
16 readers in the global pattern pay 2.5 ns per thread (budget 2 ns; inline-orec bindings 1.56–1.64
ns), memory-resident reads cost 4.1–5.7× the same-footprint relaxed load (budget 3×; the inline
cell 4.3–6.1×), and false aborts over 1 M locations are 0.07–0.08 % (budget 1 %). Rules 1 and 2
fail at 2¹⁶, 2¹⁸ and 2²⁰, so no size passes and the fallback applies: `var` bindings take
`global_binding { KEY, VALUE, OREC }` at layout version 7; every other shared location keeps
stripes at 2¹⁸. Writes show false sharing (12 ns–1.4 µs per write on a shared line); M5.0 pads
nothing, since no kernel class declares `var` class-side state, and D.9 repeats the probe (D.1). Two
further findings:
- **D.3–D.5's TM costs 1.7–2.0× M0's single-threaded**, with or without stripes. It validates every
  read, without the `wv == rv + 1` shortcut, and loads orecs SeqCst while locking. An
  8-read/4-write transaction costs 38–52 ns where M0's cost 21–31 ns. At 16 threads, where the
  clock bounds both, they are within 2–4 % (12.7 M commits per second over 1 M locations).
- **M0's harness measured too short.** It started its clock after the main thread's
  `Barrier::wait`, which cut short 16-thread phases. The fixed harness reproduces M0's tables
  within noise, but for table (4)'s relaxed baseline.

**D.8's commit clock** (WS-T2.3, 2026-10-21; `crates/mt-conformance/benches/RESULTS.md`; a release
build of M5's merged tree, total CPU usage under 5 % around each section). Over the real `tm`,
8-read/4-write commits on `SharedStorage` cells, disjoint at 15 workers, run at 13.2 M commits per
second with the tick and 27.7 M without (×2.09; ×2.08 and ×2.06 in two more runs; ×0.97, ×1.06
and ×1.34 at 1, 4 and 8 workers). On the 1 024-location mix aborts per commit stay at 0.22, but
read-version extensions rise from 0.13 to 0.32, since without the tick a new attempt's `rv` lags
the orecs of recent commits: aborts plus extensions per commit rise from 0.355 to 0.536, by 51 %
(89 % at 8 workers, 173 % at 4), where the rule allows 20 %. So **one `GVC` ticked by writing
commits stays** (ADR-006 open question 4). Both variants exceed 10 M commits per second, so
per-cluster and per-region clocks are not considered. Stripes agree (×2.77 on disjoint commits,
+47 % on the mix), and with a fresh attempt id per attempt, as `atomicRun` draws them, no-tick
would gain only ×1.27. `tm::NoTick` stays behind `mt-authority`'s feature `commit-no-tick`: the
clock is a type parameter of `Tx::commit_with`, so the default pays nothing for it.

**D.9's §34.4 measurements** (WS-T2.3, 2026-10-21; the same file and conditions; M7's baseline
takes them over):

- **Rollback coverage of owner-only storage.** An empty transaction, the entry checkpoint and the
  mode switch measured together, costs 1.0 µs over the same code outside one. Each loop iteration
  inside an attempt adds 8.7 ns: the backward jump's code-epoch compare and the per-quantum chunk
  attach. An undo-logged first write adds 1–2 ns more, a filter hit nothing measurable, and a
  replayed entry costs 3.1 ns.
- **Conflict detection on shared storage.**
  - Ordinary reads cost 19.2 ns for a cell, 9.8 ns for a `var` binding and 8.9 ns for a stripe,
    against 3.8 ns for a plain SeqCst heap load. A read-set entry adds 2.8–3.9 ns.
  - A redo write costs 15, 9.9 and 8.8 ns (cell, binding, stripe). A one-location commit costs
    20, 17 and 14 ns, plus 17, 13 and 10 ns per further written location and 4.7, 4.6 and 1.8 ns
    per validated read.
  - A read-version extension costs 34–38 ns at a read set of 8 (16 ns for stripes).
- **Conflict recovery.** An internal retry costs 0.12 µs plus 3.1 ns per undo entry, and nothing
  per discarded byte. The re-entry costs 0.8–1.0 µs, including 64 backoff yields. At 15 workers
  each committed attempt wastes 1.7 reads and 0.8 writes on the 1 024-location mix, and about 25
  reads and 10 writes on the 64-location one.
- **Failure publication.** An export across the boundary costs 13.6–15.8 µs, against 1.9–3.4 µs
  for the same failure outside an attempt, plus 16 ns per element of a bounded sequence. The
  reserved failure costs 2.0 µs less than an ordinary export.
- **Stripes, clock and false sharing.**
  - With 16 readers of one location the protocol adds 2.4 ns per thread for a binding and 4.2 ns
    for a stripe; D.1's budget is 2 ns.
  - Neighbouring writers show false sharing on the real layout: 55–159 ns per write for
    neighbouring `var` bindings and 98–1 537 ns for one class's neighbouring `var` slots. The
    image's fixtures cost 69 and 130 ns with 3 writers, against 7.5 ns alone.
  - No kernel class declares `var` class-side state, so nothing is padded (D.1).
- **The `Plain` path.** +0.8 % and +1.1 % against e4b4bfb, within the runs' ±1 % spread: a cost
  of at most 1 % (C.1).
- **Inlining**, measured and not adopted. A thin-LTO release build cuts:
  - a heap accessor read from 3.8 to 2.4 ns;
  - a `var` binding read from 9.75 to 5.03 ns, and a stripe read from 8.91 to 5.48 ns;
  - a one-location commit by 4.5–4.6 ns.

  It raises single-threaded commits by 10–22 % (cells 2.60 → 3.17 M/s, stripes 4.61 → 5.08 M/s)
  and leaves the tick-bound 15-worker rate where it was (13.2 → 13.4 M/s). Even so the protocol
  adds 2.6–3.1 ns per read, above D.1's 1 ns budget. Adopting it is a decision for M5's close.

  *Decided in M7 (ADR-021 E.4 c's rule, slice WS-P1.2, 2026-10-27):* `#[inline]` on the heap
  accessors a shared read crosses crates for — `SharedHeap`'s header and field reads (`header0`,
  `header1`, `format`, `len`, `tag`, `ident_hash` and their kin), `Space::shape_at` behind every
  inlined slot accessor, `mt-core`'s header helpers — recovers 109 % of a thin-LTO build's gain on
  the shared-read rows (`tm_costs`: a `var` binding's read 9.62 → 5.26 ns against thin LTO's 5.16,
  a stripe's 9.37 → 5.57 against 5.50, a cell's 19.35 → 16.21 against 16.70, the transactional
  reads 14.8 / 24.7 / 14.8 → 13.8 / 20.8 / 11.9 ns), so **`#[inline]` is adopted and the release
  profile keeps `lto = false`**, written out in `Cargo.toml`. The image-level loops gain with it:
  C.1's `Plain` loop runs 13 % faster (thin LTO 17 %). The numbers are in
  `crates/mt-conformance/benches/RESULTS.md`, "E.4's experiments and the release profile".

## Amendments to earlier ADRs (for the integrator, with slice M5.0)

- **ADR-001.** No header change: H0 bits 6–7 stay reserved, and the stripes key on `IDENT_HASH`
  (D.1).
- **ADR-002.** Rule 3 restated (D.1, D.2, J.3): region 0 and shared regions follow the versioned
  protocol over striped orecs, `var` bindings over their own, their tags never enter `cache_rd` or
  `cache_wr` and are recognised through `cache_sh`; the barrier generic over the access mode (C.1);
  `AccessFault::Suspended` (I.1) and `Denied::Wait` (F.3); `Resolution::Shared` (J.3); the
  implementation note's three quiescence steps (M2 slice 2) gain an install step inside the round,
  where a registration or grant over a shared region is installed and the parked and queued
  processes' caches are flushed before the world is released (J.6); the note on D25 answered.
- **ADR-003.** The process's attempt record and reserved failure; the boundary frame and its
  phases, the `AccessWait` frame of a queued waiting access (I.2) and the `ReExecute` frame of a
  parked bytecode (A.5, F.3); `WaitReason::Access`; `Step::ModeSwitch` (C.1); the checkpoint as
  built (B.4); post-effect checkpoints through `frame_checkpoint` (P); a fatal end inside an
  attempt rolls back before settlement (B.7); attempts attached and detached per quantum (B.8).
- **ADR-005.** Runtime layout version 7 (A.2), `global_binding`'s `OREC` among its changes; images
  keep only region 0 among shared regions (J.8); the stripe table and `GVC` are not saved (M).
- **ADR-006.** Hook 3's remainder, the abort boundary's interception, is §18.1's rule as revised
  (L.1). This record proposes the completion of its transaction design: D (the TL2-hybrid,
  with a sample-first extension, released at `max(wv, v + 1)`, with stripes for every shared
  location but `SharedStorage` cells and a lock-free read-only commit) and L (failure export).
  Open question 1 is proposed by F.3 (wait on the grant, `pending_external` fairness) and 4 by D.8
  (the default and the measurement); 2 is M6's, since M5 has no closed children and whole-attempt
  retry is its only recovery (B.6); 3 is decided by the specification — §3.4.1 lists mutable global
  and class-side bindings as shared storage with conflict detection and validation, and §4.9.1
  publishes a write-once binding's first store with the transaction —, which D.7 builds. "Reference
  mode: one global mutex" would be superseded (E); hook 4 replaced by C.1's modes; hook 1's
  padding of class-side state only if D.1's measurement shows false sharing; "`MinimalFailure`
  lives in every checkpoint" replaced by the reserved failure, filled with the packed minimal
  record when export cannot allocate (L.7); a read-set entry records `(location, v)`, and the
  datum M6's witnesses need joins it in M6 (B.11); hook 11's chunks attached per quantum (B.8).
  Closed children stay M6's, Level 0 M8's.
- **ADR-008.** `diag.attempts` and the *Provisional attempts* view (N).
- **ADR-011.** A.1 and B.2: a hold at a checkpoint that follows an effect resumes the frame that
  arrived (`frame_checkpoint`) instead of re-sending (P). B.2 and B.3: a FIFO access queue's entry
  leaves with its `AccessWait` frame on every exit, so "wakers never need to remove entries" holds
  for `WaitList`s only, and a grant's return wakes the queue's head and the attempts that wait on
  the grant (I.2, I.3). The "Quiescence (ADR-002)" paragraph: for a registration or grant over
  a shared region, the installation and the parked processes' flush run inside the round, before
  its release, instead of the flush after it (J.6). E.2's `wait_for_hold` waits for commits
  (D.6); E.3's `global_binding {
  KEY, VALUE, OREC }` built at layout version 7, WS-T2.0's measurement having taken D.1's
  fallback, while the other region-0 locations take stripes instead of E.3's plan; F.2's
  encoder gains the abort-boundary recipient and copies values out of an aborted attempt (L.3);
  the reserved failure pool proposed (L.7, open question 6); F.3's non-resumable record gains a
  kind (L.5).
- **ADR-014.** A proposed answer to the open question on services (H.4, open question 8); the
  amendment's items 2 and 3 given their transactional rules (K, open question 5), item 2's plain
  load of a bound binding becoming an acquire load (K.1); `var` bindings fully transactional
  (D.7).
- **ADR-015.** §1's table: region-0 objects and shared regions' objects join the versioned row over
  stripes, `var` bindings over their own orec (D.1, D.2), and a bound `once` binding is read with an
  acquire load (K.1); §4 built by C.1, and the day-one epoch hook it mentions removed (C.1); §5 rule
  5's sequentially consistent operations also appear in the stripe table's accessors and a commit's
  write-back; no new hand-over (D.10).
- **ADR-016.** The describers' hook point is the interception, still not built (L.1); projections
  read in the attempt's view and join its read set, values allocated in an aborted attempt are
  copied out within the reporting limits (L.3).
- **ADR-017.** `waitChains` follows `#access` edges (I.4).
- **ADR-018.** E.6: the scope boundary keeps passing non-`Error` exceptions on, while the abort
  boundary keeps an unforwarded `Warning` or `Notification` inside (L.1). B.3: an establishment
  that meets only a transaction-local grant parks before
  acceptance (F.3), and a grant over a shared region is accepted inside `Interpreter::quiesce`
  (J.6); B.4 and B.5: suspension verdicts are `AccessSuspended` (I.1); B.5's `Granted` cells are
  owner-only for their holder inside its attempts (C.2), and an exclusive return — B.5 and the
  implementation note "Return without a stop (B.6)" — releases `Unlocked(max(GVC, saved_version)
  + 1)`, the version at which "M5's TL2 validation sees the change" (D.3); B.6: a return wakes the
  storage's access queue (I.2); C.2: the reserved failure and the reconstruction take
  `runtime_tag`'s tag (L.4, L.7); E.6's boundary mechanism serves the abort boundary (B.5, L.1);
  K's inspector lists shared regions (J.9).

## Open questions (defaults apply)

The administrator's:

1. **Staging of the transaction-local-grant group** (F): (a) re-stage F-34.3-080 to F-34.3-089,
   F-34.3-091 and R-34.3-01 to stage 6 and build the mechanism in M5 (recommended, the default);
   (b) serial closed children for collections in M5; (c) the rows at 5 in Rust-harness form.
   *Decided 2026-10-20: (a).*
2. **The receiver of `atomic:`** (a corpus choice, B.1): `Transaction atomic:` (default); `[ … ]
   atomic`; `self atomic:`. *Decided 2026-10-20: `Transaction atomic:`.*
3. **Reference and production** (E): one TM in both executors, no serialized switch (default),
   and the plan's M5a/M5b restated by facility, one round each. *Decided 2026-10-20: the default.*
4. **ADR-006's open questions 1 and 4** (F.3, D.8): wait on the grant with `pending_external`
   fairness (default) or invalidate the granting attempt; one clock ticking at writing commits
   until D.8's measurement decides (default) or no tick. Its question 2 is M6's and its question 3
   is decided by §3.4.1 and §4.9.1 (Amendments, ADR-006). *Decided 2026-10-20: the defaults.*
5. **D19's two questions** (K): a `once` binding's first store publishes with the transaction
   through a transactional read of the unbound binding; `SharedCache` lookups are tracked and its
   fills deferred to the commit. *Decided 2026-10-20: as proposed.*
6. **The reserved failure pool** (L.7): one `TransactionFailure` per boundary, reserved at entry,
   kept by the process for entries in the same receiving domain. *Decided 2026-10-20: as
   proposed.*
7. **The orec layout** (D.1): a striped table outside the heap for every shared location but
   `SharedStorage` cells (default, subject to WS-T2.0's measurement), with an inline orec for
   `var` bindings as the fallback. *Decided 2026-10-20: the default.*
8. **Services inside transactions** (H.4, ADR-014's question): `afterCommit:` with the `Transcript`
   deferring through it (default), or every service refused. *Decided 2026-10-20: the default.*
9. **Exceptions at the abort boundary** (L.1): (a) every exception that no in-scope handler
   accepted crosses, aborting the transaction — §18.2 read literally (default); (b) a resumable
   exception ends its search at the boundary and runs its default action inside the attempt.
   Under (a) an application's `Notification` or `Warning` subclass without a schema of its own —
   schemas are not inherited, §19.11.2 — crosses as a `TransactionFailure`: handlers of the
   original class never fire, `on: Error do:` handlers do, and unhandled it answers nil instead of
   ending the process, its `origin` being `#nonError` (L.6); under (b) a resumable exception never
   crosses. And `outer` or `pass` of an exception handled below the boundary: refused inside the
   attempt with `TransactionEffectError` (default), or a crossing. *Decided 2026-10-20: a
   combination of (a) and (b), stated by a revision of §18.1 ("The administrator's decisions", item
   9); the second half's default.*

Questions with defaults that need no decision unless a stream raises them:

10. Lifecycle observations of other executions — `futureState`, `actorState`, `regionGrants`,
    another process's name or priority and their kin — are refused inside attempts (H.1, H.2):
    their answers would join a transaction unvalidated.
11. No serial mode after repeated retries; backoff by yields (B.9).
12. Images keep region 0 as their only shared region (J.8) until a boot-time use of §4.9.2 needs
    more.
13. A resumed attempt opens a fresh chunk (B.8), and the undo filter has 64 entries (C.2): both
    stay simple until D.9 measures them. *The first answered by slice WS-J3a* (its amendment
    below): a resumed attempt continues in its chunk on the worker that detached it.

Corpus choices, marked where they appear and open to the administrator's taste without changing the
design: `Transaction` as the receiver and its `isActive` and `afterCommit:` (B.1), `SharedRegion >>
control` (J.1), `RuntimeDiagnostics attempts` and its fields (N), `TransactionFailure`'s
accessors (L.6).

## The administrator's decisions (2026-10-20)

1. **Staging** (open question 1): option (a). F-34.3-080 to F-34.3-089, F-34.3-091 and R-34.3-01
   are re-staged to stage 6 in `conformance/matrix.toml`, each with a note naming this decision,
   ahead of slice M5.0, which R gave the re-staging to. Stage 5 keeps 37 rows, F-34.3-090 among
   them; stage 6 has 50 live rows. M5 still builds F.3's coordination mechanism and tests it in
   the Rust harness; M6a links the in-image tests.
2. **The receiver of `atomic:`** (open question 2): `Transaction atomic:`, as B.1 proposes.
3. **One TM in both executors** (open question 3), after the administrator asked how the choice
   affects machines with few and with many cores. The integrator's answer: the parallel executor
   runs D's TL2-hybrid under either option — the plan's global mutex was only ever meant for the
   one-worker reference executor —, so the choice changes no production cost on any machine; it
   decides whether reference mode produces conflicts, retries and extensions under seeded
   preemption, which a mutex there never would. The core-count profile of the TL2-hybrid itself
   — a constant few nanoseconds per shared access in an attempt on any machine; on many cores
   the commit clock, hot-spot aborts and cross-cluster line transfers — is what WS-T2.0, D.8 and
   D.9 measure, with the rules they state; a serial mode after repeated retries stays open
   question 11's, a mode of the same TM if D.9 calls for it.
4. **ADR-006's open questions 1 and 4** (open question 4): wait on the grant with
   `pending_external` fairness (F.3); one clock ticking at writing commits until D.8's
   measurement decides.
5. **D19's two questions** (open question 5): K as proposed.
6. **The reserved failure pool** (open question 6): L.7 as proposed.
7. **The orec layout** (open question 7): the striped table, subject to WS-T2.0's measurement,
   with the inline orec for `var` bindings as the fallback (D.1). The measurement took the
   fallback the same day (Evidence). Asked whether class-side `var` slots, which the fallback does
   not cover, should take an inline orec too, the administrator kept them in the striped table, the
   integrator's recommendation: only test fixtures declare such state.
8. **Services inside transactions** (open question 8): `afterCommit:`, the `Transcript`
   deferring through it (H.4).
9. **Exceptions at the abort boundary** (open question 9). The administrator proposed a combination
   of (a) and (b): handlers for a `Warning` inside and outside the transaction both have a meaning,
   and the outer one fires only for a warning that an inner handler sends on. The administrator
   approved the integrator's assessment and the revision of the Foundation that states it (roadmap
   D33).
   - §18.1 now says that a `Warning` or `Notification` that no handler within the transaction
     accepts does not cross: its default action runs at the signal point within the
     transaction. A handler within the transaction may forward the exception it handles with
     `pass`, `outer` or `signal`, and a forwarded exception crosses under §18.2. Every other
     exception crosses. (0.10.0 takes `signal` out: it is a new signal inside the transaction.)
   - §34.3 gains F-34.3-229 and F-34.3-230, both at stage 5, which now has 39 rows.
   - The assessment's refinement holds: a new exception signalled inside a handler block is not
     forwarded.
   - The question's second half keeps its default: `outer` and `pass` of an exception handled
     below the boundary are refused inside the attempt.
   - L.1, H.2–H.4, L.6, Q.1, the T1.3 slice and Consequences follow.

## Review and revision (2026-10-20)

An independent review of the first draft (commit eb0d2a7) found two blocking, ten major and twelve
minor issues; the integrator confirmed both blocking ones. Each is listed with the change made.
Nothing in this record is decided by the administrator; every open question above stays open.

**Blocking**

1. *The extension sampled `rv` after revalidating.* D.3 step 4 now samples first, `s :=
   max(GVC.fetch_max(v), v)`, then revalidates and rechecks, then sets `rv := s`; the soundness
   argument names the sample as the view point, and WS-T2.1 adds the hooked unit test
   `extension_samples_before_revalidating`, since the scripted `testZombieNeverRuns` cannot reach
   the window (Q.4). L.3's validity bullet cites the order.
2. *Grants broke D.3's invariant and J.6's exclusion.* `return_exclusive` releases
   `Unlocked(max(GVC, saved) + 1)` (D.3, amending ADR-018 B.5); a borrower's writes
   to a shared region's objects stay versioned — ordinary versioned writes outside an attempt, redo
   inside its own (C.2, J.6) —; grants and registrations over shared regions are installed inside
   a quiescence round that flushes every cache, the parked ones' included, before the world is
   released (J.6, as the re-check below corrected; Context: a world stop flushes none). D.3's
   argument covers all three, and `tx_stress` gains a case for each (D.3, Q.4, R: T2.1 and A9.4).

**Major**

3. *C.1 was not mode-specialised.* `send`, `step`, `exec`, `step_native`, the handler search and the
   primitive call are generic over the mode; `send::<Plain>` calls a primitive with no test and
   `send::<InAttempt>` applies the gate (C.1, H.1); entry, commit, rollback and a cancellation at
   the retry point end their step with `Step::ModeSwitch`, so the next instruction runs in the new
   mode although a send's step skips the `yield_requested` check (Context, B.4, B.5, C.1); the
   benchmark covers an `at:put:` loop.
4. *Trusted accessors bypassed the mode.* C.11 states the rule, WS-T1.4 audits the call sites
   (about 370 `rt_slot` and 350 `rt_set_slot` in 29 files) with a debug assertion, `begin_signal`'s
   `signalContext` store and `globalAt`'s read go through the mode, and J.3's `resolve_object` audit
   covers region 0.
5. *`outer` and `pass` ran outside handlers on tentative state.* L.1: `exceptionOuter` refuses,
   before effect, an exception whose handler frame lies below the boundary, with
   `TransactionEffectError` inside the attempt; the alternative, a crossing, is part of open
   question 9. B.5 names `retryUsing:` among the committing transfers and points to L.1.
6. *Code changes left a zombie window.* B.10: a code change dooms every open attempt before it runs
   new code — `send::<InAttempt>` compares the attempt's code epoch before every lookup, `perform:`
   and native frames' sends included, and retries at once —; commit and export compare it again.
   This realises the review's fix at the attempt's next send rather than inside the world stop,
   which does not know which processes run attempts and would need a walk over parked ones.
7. *The access FIFO stranded waiters.* I.2: a queued access holds an `AccessWait` frame whose exit —
   performed, a failed revalidation, a cancellation at the `Resend` safepoint, a fatal end —
   removes its ticket and wakes the next head; I.3's attempts wait on the leases outside the FIFO
   (`RetryWait::Grants`). ADR-011 B.2/B.3 and ADR-018 B.6 are amended.
8. *J.7 put the attempt's own shared-region allocations through redo.* They are owner-only wherever
   they live (§3.4.1's second row; C.2, J.7), recognised by `Attempt.chunks`, written in place, so
   value construction in a region completes in place.
9. *I.1 broke stage-4 exact-class assertions.* I.1 states the rule — `AccessSuspended` exactly when
   the access would be admitted with every live ordinary grant removed — and applies it to the
   25 comparisons with `#OwnershipError` in `Conformance-Borrowing` and `Conformance-Allocation`
   (and those of `Conformance-Structured`, `Conformance-Transfer` and the examples); WS-A9.1 edits
   the tests and `stage4-plan.toml` (Q.3, R). One difference from the review's list: F-34.3-163
   stays `OwnershipError`, because its second descendant holds no authority over the first one's
   fresh allocations (§4.22.5: redelegation "does not grant the descendant access to … another
   descendant's fresh allocations"), and §4.15.6 makes `AccessSuspended` the case of authority
   "suspended by an ordinary grant", not of authority absent. F-34.3-104 and F-34.3-204, the
   owner's probes of a node under a live lease, are added.
10. *Non-`Error` exceptions at the boundary are a language decision.* L.1's default is now §18.2's
    literal reading — every exception unhandled in scope crosses —, the first draft's rule its
    alternative, and the choice is the administrator's (open question 9). L.1, H.4 and the gate land
    in one slice, WS-T1.3 (R).
11. *Schedule.* WS-T2.0's stripe measurement runs before M5.0, so its fallback can still shape
    `global_binding` (A, D.1, R); TL2 inside attempts is T1.2, paired with T2.1 in round 1, which
    owns F-34.3-090 and F-34.3-198; the critical path M5.0 → T2.1 → T1.2 → T1.3 is stated; E's
    M5a and M5b are round 1 and round 2 exactly (E.1, R), and the roadmap's pointer follows.
12. *The amendments list was incomplete.* Added: ADR-006 (hook 1's padding, the checkpoint's
    `MinimalFailure`, the read-set datum for M6), ADR-011 (A.1/B.2 holds, B.2/B.3 wakers), ADR-014
    (item 2's acquire load), ADR-015 (§1, §4's epoch hook, §5 rule 5), ADR-017 (`waitChains`),
    ADR-018 (B.3, B.5's return version, B.6, C.2). `README.md`'s M5 status now names the design
    round.

**Minor**

13. B.4 and L.7 reserve with `runtime_tag`'s tag and reuse a reservation only for the same tag, the
    same receiving domain; L.4 reconstructs with that tag (ADR-018 C.2 as amended by A9.1).
14. `TxLocked` carries the transaction's age, unique among live transactions (A.1, B.9, D.5).
15. A discarded attempt's quota charges are credited back (B.3's `quota`, B.6, C.6).
16. Transaction-local grants end before the commit locks anything and before a reconstruction is
    signalled (§4.11.6; B.5, F.3); C.2's `Granted` rule covers ordinary grants only (§3.4.1).
17. The six `#atomic…` checkpoints arrive through `frame_checkpoint` on the boundary frame and
    resume after their effect (P, B.5).
18. Context corrected: 217 primitives with Pure 21; the transaction checks of actor spawns, sends
    and closing and the kernel `taskCancel`'s absence; nineteen checkpoint names; native frames
    park themselves; `NoAllocZone` is `mt_core::no_alloc`'s; C.4 counts `handlers` by length.
    Citations corrected: `TxLocked(0)` comes from `write_cell` and ADR-011's slice-2 notes (A.1,
    D.2); "≤ 3× memory-resident" is the spike's recommended budget (D.1); ADR-016 bounds the copy
    out and spares reference-free values the validation (L.3).
19. H.1/H.2: `regionGrants` is a forbidden lifecycle observation; `processName`, `processPriority`
    and `processIsTerminated` refuse another process's receiver; `actorMessageRun` is forbidden.
20. Tests: C.10 runs `run_seeds(64, …)` and counts a `Granted` cell and a `var` binding; Q.1's
    F-34.3-008 adds an `IdentitySet`, F-34.3-010's `CannotReturn` leg is an executor test,
    F-34.3-057 counts a value constructor, F-34.3-195 orders a cancellation at `#atomicRetrying`,
    F-34.3-111 says "as at stage 2"; the settlement legs of F-34.3-181, F-34.3-184 and X-27.6.10-03
    are M6's (L.8, Q.1); the 300-seed run adds `Conformance-SafeCallables`; `test_stage_plan.py`
    pins `[2, 3, 4, 5]` (A.7, Q.5); Q.1's streams for F-34.3-002, F-34.3-196 and F-34.3-227 match
    R; F.1 justifies F-34.3-090's reading by §16.5 and §4.16.6.
21. M5.0 keeps types, signatures, layouts, classes, flags and behaviour-preserving routing; the
    bytecode park goes to WS-A9.3, the recipient's body to WS-X1.1, the interim hook bodies to
    WS-T1.1 (A, R). The routing of `sharedAt` and `sharedAtPut` through the mode stays in M5.0: it
    changes no behaviour and keeps WS-T2 and WS-A9 apart in `mt-facilities/src/shared.rs`.
22. Open question 4 now asks only ADR-006's questions 1 and 4; its question 2 is M6's and its
    question 3 the specification's (Amendments). The roadmap's item 8, ADR-006's note and
    `architecture.md` present open questions 3 and 7 as proposals. `isActive`,
    `RuntimeDiagnostics attempts` and `TransactionFailure`'s accessors are marked corpus choices
    (B.1, N, L.6, Open questions).
23. D.9 measures conflict recovery and failure publication as well (§34.4).
24. R states an order of integration for A9.4 and X1.2 (`projection.rs`), A9.2 and T1.3
    (`processes_snapshot`), A9.3 and WS-T2 (`pending_external` in `mt-authority/src/shared.rs`),
    T1.4 and the other streams, and owners for the `Kernel-Tests` additions and
    `mt-facilities/src/lib.rs`.

What the review asked to keep is kept: staging option (a) and F.1's row analysis; one TM in both
executors with no serialized switch; no orec held across a step; lock-free read-only commits,
`max(wv, v + 1)` and no `rv + 1` shortcut; chunks attached per quantum; a gate that refuses before
effect regardless of state; `afterCommit:` with §30.3's contract; L following §18.2's steps; the
at-once rule; measurement-gated stripes; standard syntax (D6), ADR-012 and ADR-013 in the samples.

### Re-check (2026-10-20)

The reviewer's re-check of f62dadf found nine of the twelve blocking and major findings resolved
and agreed on F-34.3-163 and on keeping `sharedAt`/`sharedAtPut`'s routing in M5.0. The rest:

- *2(c), the installation against the flush.* `Interpreter::quiesce` as built releases the world
  before it flushes the parked processes (`lib.rs`), so a shared region's grant installed before
  or after the round can meet a stale `Verdict::Shared`. J.6 now installs the grant or retag and
  flushes every cache, parked and queued processes' included, inside the stopped round; the
  Context, D.3 and the amendments of ADR-002 and ADR-011 say so.
- *3.* `Interpreter::run` and the public `Interpreter::step` absorb `Step::ModeSwitch`; `step`
  dispatches on `process.txn` per call, so `mt-interp/tests/image.rs` and C.10's harness see no
  new variant (C.1).
- *4.* T1.4's audit holds `Plain`'s trusted reads of shared locations to the versioned read
  (§3.4; C.11).
- *6.* `InAttempt`'s backward-jump safepoint and its sealed-binding and sealed class-side reads
  compare the code epoch too, one load each, for constants rebound under the world stop and
  inlined loops that never send (B.10).
- *7.* I.3 registers on the leases' `waiters` under the lock a return takes.
- *N1, schema-less non-`Error` exceptions.* Schemas are not inherited (§19.11.2), so under L.1's
  default a `Notification` or `Warning` subclass without its own schema crosses as a
  `TransactionFailure`. It records `origin: #nonError` and its `defaultAction` answers nil, so it
  no longer ends the process; it stays §19.8's one standardized class and an `Error`, and does
  not masquerade (§19.11.7) (L.1, L.6, A.2, open question 9).
- *N2, region 0 in round 1.* Until T2.2, writes to region-0 locations inside attempts are refused
  with `TransactionEffectError` as a staged limitation instead of being written in place, reads
  stay plain and documented, and the dependent rows and slices are listed (R, D.7).

## Implementation notes (M5.0, integrator, 2026-10-20)

Slice M5.0 builds the vocabulary of R's paragraph "Slice M5.0, vocabulary" on top of the WS-T2.0
merge (d82943a): A.1–A.7 in `mt-core`, `mt-heap`, `mt-authority`, `mt-process`, `mt-interp`,
`mt-facilities` and `mt-tx`, the corpus skeletons, `corpus/PRIMITIVES.md`, `STAGES[5]` with an
empty `conformance/stage5-plan.toml`, `--orec-stripes`, and the amendments of the list above in
each record. Nothing of B–Q's machinery runs: no attempt exists, `Process.txn` and
`Process.attempt` stay `None`, the run loop dispatches to `Plain` alone, and every new primitive
fails into its method body, which says which slice builds it. Where the record left a choice or
the code showed it imprecise, the smallest choice that keeps behaviour unchanged was taken:

**Ids and layouts (A.1–A.3).**

- `AttemptId` gains `FIRST` (1), `LIMIT` (2⁶⁰) and `is_valid`; the session counter is
  `World::next_attempt_id`, which answers `None` from the limit on. `AccessWaitIdx` names its
  halves `slot` and `generation`, as `LeaseIdx` does (A.1 writes `gen`).
- `global_binding::OREC` is slot 2 (`SLOT_COUNT` 3), and every binding is created with it
  `Unlocked(0)` — the SmallInteger 0, `global_binding::OREC_UNLOCKED_ZERO` — by the image builder
  (`lower.rs`), by `Smalltalk at:put:` (`globalAtPut`) and by the interpreter tests' hand-built
  images; nothing reads it before WS-T2.2. `transaction_failure` and `shared_region` are A.2's;
  the well-known classes 73–75 are appended. Layout version 7; ADR-005's notes record the image.
- The three fault operations precede `Any` (`FaultOperation::ALL` has 25).

**The heap (C.6).** `AllocRequest::outside_attempt` is built, not only declared: the allocator
draws such a request from the worker's committed frame, frame 0 of its attempt stack, whatever
attempt is open (`Heap::frame_for`); without an open attempt both are frame 0, so no allocation of
M5.0 changes. `mt-heap`'s property test `outside_attempt_allocations_survive_the_attempts_discard`
interleaves both kinds inside a nested attempt and discards it.

**Modes and the barrier (A.5, C.1).**

- `mode::AccessMode` has the three methods of A.5 over `tm::Location`:
  `write_owned(heap, location) -> Result<(), ModeFault>` — the hook the barrier calls after the
  dispatch admitted an owned write and before it stores, which may refuse (an attempt's staged
  refusal of region 0, R) —, `read_shared(tables, heap, location) -> Result<Oop, ModeFault>` and
  `write_shared(tables, heap, location, value) -> Result<(), ModeFault>`. `ModeFault` is
  `Cell(CellError)` (the cell protocol's refusals, as before), `Access(AccessFault)`
  (`AccessSuspended` inside an attempt, I.3) or `Conflict(tm::Conflict)` (a retry, B.6). The
  tables are passed so that the stripes are reachable (below); the record named no signature.
- `Plain`'s bodies are `shared::plain_read` and `plain_write` — `read_cell` and `write_cell` for a
  cell, one sequentially consistent load or store for a slot —, so WS-T2 changes them in
  `shared.rs` alone (R, "Shared files"). `Plain` is a unit struct; every barrier call passes
  `&mut Plain` as its first argument (`exec.rs`, the reflection and text primitives, the
  barrier's tests).
- The barrier sends a region-0 slot to `read_shared` and `write_shared` (the store validated
  first) and every other admitted pointer, byte and word write through `write_owned`. **Byte and
  word objects stay plain in every region**, as before: their reads are plain loads and their
  writes — a region-0 one included — go through `write_owned` with the byte's 64-bit unit
  (`Location::byte_unit`). D.1 stripes byte and word objects by their units; the record does not
  say how their shared writes reach a mode, so WS-T2.2 (region 0) and WS-A9.4 (shared regions)
  extend the mode for them.
- A `ModeFault` reaches the barrier's caller as `Denied`: `Access(f)` as `Fault(f)`, `Cell` as
  `NoSuchSlot` (a cell is never a barrier location), and `Conflict` as `Retry`. The last is
  provisional: no mode answers a conflict for a slot before WS-T2.2 (R: region-0 reads inside an
  attempt stay plain loads in round 1), and T2.2 with WS-T1 decide how a step meets the attempt's
  retry; A.5 leaves `Denied`'s new variants (`Wait`, the conflict) to the slices that need them.
- `tm::Location` keeps A.5's two variants. A `var` binding's `VALUE` is `Slot { object: binding,
  slot: VALUE }`, whose orec is the binding's own (D.1's fallback); the callers that know they
  hold a binding (`PushGlobal`, `StoreGlobal`, `globalAt`) are where WS-T2.2 tells it from a
  striped slot. `tm::ReadEntry` has three kinds, `Cell` and `Binding` (both rooted) and `Stripe`
  (no oop); `tm::RedoEntry` is `(location, value)`. The containers keep their entries private.
- `orecs::StripeTable`: 2ᵏ orecs in 128-byte lines of 16 (`#[repr(align(128))]`, std only), `k`
  from 4 to 28, each the word of an `Orec` (`Orec::to_word`, `from_word`), `Unlocked(0)` at
  creation; `mix(hash, unit)` is the spike's Knuth mix. **One per session in `SharedTables`**,
  beside the lock, so every path holding the tables reaches it without a new argument:
  `SharedTables::set_stripes` installs the session's table once (the CLI, when it wires a session,
  with `--orec-stripes`), and `stripes` answers it, or the default allocated at the first call.
  Nothing calls `stripes` in M5.0.
- `AccessFault::Suspended` (`raise_fault` signals `AccessSuspended`, well-known 74);
  `Resolution::Shared` (`validate_store` validates it with `Recipient::Shared`, J.4;
  `begin_signal` refuses to record a `Context` into it); `AuthorityContext.cache_sh` with
  `admit_shared`, `permits_shared` and `flush` emptying it with the other two. Nothing answers the
  fault, the resolution or the shared verdict before WS-A9.1 and WS-A9.4.
- `Recipient::AbortBoundary { attempt, receiving }` gives `Recipient::Repeated`'s verdicts until
  WS-X1.1, which never admit what the final ones refuse; `SharedRegion` is a protocol object of
  the boundary engine's class table (A.2).

**Processes and frames (A.4).** `mt_process::attempt` holds B.3's record — `Attempt` with
`UndoLog` (entries `(location, old)`, `Undone::{Oop, Word}`, and C.2's 64-entry filter, which
`trace` clears as the method cache is cleared), `EntryCheckpoint` (C.4's copies and B.4's operand
height), `ChunkRanges` (virtual address ranges), `QuotaCharges`, `LayerMarks`, `Census` (C.10, N)
and `RetryWait::{None, Grants(storage)}`. `Process.attempt` and `reserved_failure` are traced,
emptied and re-armed. `NativeKind::AtomicBoundary { phase }` with `AtomicPhase::{Body, Exit {
transfer }, Retry { wait }}` and `NativeKind::AccessWait { queue, ticket }` fit the largest
existing kind (`NativeKind` stays 48 bytes); stepping either is a broken stack until WS-T1.1 and
WS-A9.2, and `AccessWait`'s drop hook is A9.2's, which needs the queues. `WaitReason::Access`
has the kind `access`; `waitChains` treats it as an unknown edge until A9.2.

**The interpreter (A.6).**

- `Step::ModeSwitch` is a variant of the public `Step`, because it must travel the paths a step
  result takes — a primitive's `Control`, a native frame's step, a send. `run_for` loops the steps
  of `Plain` (`run_plain`) and re-dispatches within its budget on a switch; `run` and the public
  `step` absorb it (`step` answers `Continue`), and `start_send` treats it as `Continue`. The
  exhaustive matches outside — the executor's `end_run` and result assembly, the CLI's run, test
  and session loops, `mt-interp/tests/image.rs` — group it with `Continue` and `Yield`; no caller
  of `run_for`, `run` or `step` receives it. `exec::step` and `send` stay non-generic: making them
  generic over the mode belongs with the mode they would serve (WS-T1.1).
- `PrimitiveEntry` gains `tx: TxClass` and `fun_in_attempt: Option<PrimFn>` (`None` everywhere),
  with the constructors `PrimitiveEntry::new` (the category's class, `TxClass::of`) and
  `classified` (an exception). H.2's table gives 28 exceptions among the 217 rows of M4; M5's own
  eight rows take their category's class but `sharedAwaitAt` and `sharedAwaitAtPut`
  (transactional suspensions, I.3). Over the 225 rows: 134 transactional, 68 forbidden, 3
  staged, 20 diagnostic (`mt-tx`'s test `the_registry_carries_the_classification_of_h2` lists
  every exception). Nothing reads the class before WS-T1.3's gate.
- `transactions::TxHooks { reserve_failure, export, reconstruct }` are function pointers of the
  types `ReserveFailure`, `ExportFailure` and `Reconstruct`, around `transactions::Export
  { Description(oop), Minimal(MinimalFailure), Retry }`; `Interpreter::set_tx_hooks` installs
  them, and every sibling copies them. `retry_attempt(heap, process, RetryWait) -> Step` answers a
  fatal layout error until WS-T1.2 builds it.
- The registration follows O: `atomicRun`, `transactionIsActive`, `afterCommit` and
  `attemptsSnapshot` are implemented in `mt_interp::transactions` and registered by `mt-tx`
  (`mt_tx::PRIMITIVES`, joined after the facilities' table); `sharedAwaitAt` and
  `sharedAwaitAtPut` in `mt_facilities::shared`, `sharedRegionCreate` and `sharedRegionControl` in
  `mt_interp::primitives`' ownership module, both registered by `mt-facilities`. Each stub is a
  function of its own, so `manytalk inspect` counts it implemented, as M4.0's were.
  `mt_tx::install` sets placeholder hooks (`mt_tx::hooks`) that answer a fatal error naming the
  slice that writes them; nothing calls them. `mt-tx` depends on `mt-bytecode` for the effect
  categories, and `mt-interp`'s tests on `mt-tx` (the primitive-contract test checks the registry
  `manytalk` assembles), the permitted cycle `mt-facilities` already makes.
- `sharedAt` and `sharedAtPut` are the `Plain` instantiations of `at_in` and `at_put_in` in
  `mt_facilities::shared`: the mode reads and writes the cell, and the holder of an exclusive
  grant writes its `Granted` cell in place after the mode's `write_owned` (C.2). The stage-2
  shared-storage rows and `SharedCellLitmusTest` pass unchanged.

**Corpus (A.7).** `Kernel-Transactions` (`#requires` A.7's three packages): `Transaction` (an
`IdentityObject` subclass used by its class side: `atomic:` → `privateAtomic:`, `isActive`,
`afterCommit:`), `TransactionFailure` (an `Error` with L.6's five instance variables and their
accessors; its escape schema, its default action and its instantiation are WS-X1.1's, since its
fields' kinds are the export's decision) and `TransactionBoundaryError` (an `Error` with a typed
schema of `messageText`, as `TransactionEffectError` has). `AccessSuspended` in
`Kernel-Exceptions` is an `OwnershipError` with the same typed schema as its superclass (schemas
are not inherited, §19.11.2). `SharedRegion` (`create`, `control`, `allocateDuring:` through
`AllocationDomain select:during:`) and `SharedReference >> awaitAt:` and `awaitAt:put:` in
`Kernel-Shared`; `RuntimeDiagnostics class >> attempts` in `System`. The image has 357 classes;
the suite's counts do not change (915 tests, 885 passing, 30 skipped, under each executor). The
two schemas raise the image's escape schemas from 48 to 50, which only the build's summary shows.

**Tools and flags.** `STAGES[5]` is Q.5's vocabulary, with P's nine checkpoints and the three
earlier ones its interleavings bind; the empty plan reports the 39 stage-5 rows unplanned.
`--orec-stripes N` (run, test, serve; checked by `StripeTable::check`) sets
`RuntimeOptions::orec_stripes`, and the session installs the table.

**Verification.** `scripts/check.sh` is green; the suite keeps its base counts under both executors
with identical per-test outcomes, and all 915 tests pass in the fault-injection build under each
executor; the 91 tests of the suites the changed paths cross — shared cells, global bindings,
class-side state, borrows, the facilities, the runtime tables — pass under collector stress
(`MANYTALK_GC_STRESS=17`, debug build) under each executor; the image is rebuilt at layout version
7, and `manytalk inspect` differs from the base image's only in the layout version (and the flags'
layout byte), the corpus hash, the sizes and counts the five classes and eighteen methods add, the
76 well-known classes and the 225 primitives the image uses (223 implemented: `handlerMarker` and
`unwindMarker` stay markers). The `Plain` path (D.9's last bullet): a dispatch-bound loop of one
million iterations — `at:put:` and `at:` primitives, `max:` and `OrderedCollection` sends with their
instance-variable bytecodes — through `manytalk run --eval`, five alternating runs of the release
builds of d82943a and of the slice: medians of 3200 ms and 3177 ms, within noise.

## Implementation notes (WS-T2.1, 2026-10-20)

Slice WS-T2.1 builds `tm`'s bodies over `SharedStorage` cells (D.2–D.6, B.9, A.1) on M5.0's
vocabulary; no attempt calls them before WS-T1.2, and the suite's counts are unchanged. The API
`InAttempt` calls: `tm::Tx::new(age, &mut rv, &mut reads, &mut redo)` borrows an attempt record's
fields for one access or one commit; `read(tables, heap, location)` and `write(heap, location,
value)` (after the caller's value validation and authority check) answer `ModeFault`s;
`commit(tables, heap)` answers `Committed::ReadOnly { rv }` or `Committed::Written { wv }`;
`begin` (entry and retry: both logs dropped, `rv` resampled through `tm::read_version`) and
`discard` (rollback, allocation-free) close the set. `Conflict` names the retry's reasons:
`ReadInvalidated`, `OlderHolder`, `ValidationFailed`, `AuthorityChanged`, `CodeChanged`.

Where D left room:

- `GVC` stays ADR-011 E.2's process-wide static: a clock shared by two sessions of one OS process
  only advances faster, which no rule relies on; the clock-sensitive Rust tests take a lock.
- `wait_for_hold` waits for an ordinary writer's hold and a commit's alike — 2¹² spins, then up to
  2²⁰ yields of the thread —, so `CellError::Locked` now means a hold that outlasted that budget,
  which only a corrupt image produces (a commit of many writes did, too: no bound since the
  amendment "A hold is waited for without a bound"). Its debug assertion that the reference executor
  never meets a hold keys on `heap.worker_count() <= 1`, since `mt-authority` cannot see the
  executor.
- B.10's code-epoch comparison is the caller's, in the commit's step before `Tx::commit`.
- `commit` empties both logs whatever it answers; a retry starts from empty logs.
- A log longer than 4 096 entries is freed whole when it is cleared, since shrinking it would
  reallocate inside a rollback.
- The read set skips re-recording a location through a 64-way filter keyed by `(identity hash,
  unit)`, as C.2's undo filter does. (Not exactly: two locations of one way, re-read in turn, took
  an entry at every read; slice WS-K71's amendment backs the filter with an exact index.)
- The `Binding` and `Stripe` read entries M5.0 declared already revalidate against their orecs,
  for WS-T2.2.

For WS-T1.2: a `ModeFault::Conflict` retries the attempt (`retry_attempt` with
`RetryWait::None`), never through the barrier's `Denied::Retry`, the authority refill;
`mt-facilities`' `mode_failed` turns every mode fault into a primitive failure and needs a conflict
arm in the attempt's instantiation (the file is WS-A9's, so the arm merges through it); `Tx::write`
of a slot answers `Cell(Bounds)`, so `InAttempt` refuses a region-0 write before it, and a slot
read is a plain load (round 1); the holder of an exclusive ordinary grant reads its `Granted`
cells through `Tx::read` without a read-set entry and writes them in place under the undo log
(C.2). The legs that need `Transaction atomic:` — the in-image `TransactionLitmusTest`,
`testZombieNeverRuns`, attempts preempted by the executor, the backoff, conflicts through
`sharedAt` and `sharedAtPut` — are T1.2's.

For WS-T2.2: the commit locks and releases `Location::Cell` only; stripes need one lock per
distinct orec, since two locations may share one, and `Location` must tell a binding from a
striped slot; the stripe table must be installed before any commit, because its lazy allocation
inside the commit's `NoAllocZone` panics in debug builds. WS-A9: `return_exclusive` now reads the
clock.

**Verification.** `scripts/check.sh` green; 915 SUnit tests, 885 passing, 30 skipped, under each
executor with identical per-test outcomes; `tx_stress` and `shared_cells` 30 times in a row in a
release build and 5 times in a debug build, the isolation stress reading 4.4 M consistent pairs
over 320 k commits, both negative controls firing; `tm`'s unit tests 20 times in a row; the 103
tests that cross the cell protocol over 100 parallel seeds and under `MANYTALK_GC_STRESS=17` with
the reference executor. Under that stress the parallel executor times out three allocation-heavy
tests at the default 10 s, two of them already at 37405c2; they pass with `--timeout 300`.
At the merge: `scripts/check.sh` green and the suite's counts unchanged under both executors on the
merged tree, `tx_stress` and `shared_cells` passing five times more in a release build.

## Implementation notes (WS-D5 round 1, 2026-10-20)

WS-D5's round 1 plans the 39 stage-5 rows in `conformance/stage5-plan.toml` — 26 `sunit`, 10
`interleaving`, 2 `fault-injection`, 1 `rust-harness`; primary streams WS-T1 15, WS-X1 9, WS-A9 8,
WS-C6 4, WS-T2 3; 25 rows with an `ambiguity` entry — and writes 51 SUnit tests in
`Conformance-Transactions` and `Conformance-SharedAccess` (new) and in five existing packages,
with the Rust row R-3.4.1-01 in `mt-conformance/tests/tx_rows.rs`, a driver of C.10's scenario over
`ConformanceInstrumentationProbe`. Each test skips with the slices it waits for, `self skip:
'needs <slices> (ADR-019 R)'` as its first statement (the Rust row's `NEEDS`), so a stream deletes
one line to run it. The 35 linked rows are `planned`; the four examples wait for WS-C6.

Departures from Q:

- F-34.3-009 gains a second order, `cancelBeforeConflict`, for its leg "a request recorded before
  the conflict survives the retry".
- A row whose legs need different slices has one test per leg: F-34.3-008, F-34.3-014, F-34.3-155,
  F-34.3-198 and R-17.2-01. F-34.3-008's retry leg needs T1.2, although R's slice table lists the
  row under T1.1.
- R-3.4.1-01 waits for WS-T2.1 and WS-A9.4 as well as T1.2 and T2.2, since C.10's scenario writes a
  shared-region object.
- `ConformanceCountingValue` counts its constructor's calls through checkpoint arrivals, which
  survive a rollback; a counter in shared storage would roll back with the attempt.
- F-34.3-184 carries the entry reservation's leg, X-27.6.10-03 the encoding's and the
  reconstruction's.

Ambiguities the plan records, among them: P does not say whether a hold at `#atomicBeforeCommit`
is a cancellation point, so F-34.3-009's second order asserts only what holds either way;
F-34.3-187 covers the run-time routes of class declaration that exist before M7; F-34.3-180's "the
next collection clears none" is the runtime's debug assertion, which the image cannot read;
F-34.3-010's `CannotReturn` leg is an `mt-interp` executor test, and the child legs are M6's.

For the streams that unskip: a held checkpoint arrival enters the trace only once it passes, and
`Checkpoint await:` returns at a name's first arrival, so the tests wait for later held occurrences
through the process's `#checkpoint` or `#access` wait kind. T1.2's retries are forced by holding
an attempt at `#atomicBeforeCommit` while a conflicting write lands, or by re-reading a cell inside
the body after the test wrote it; a retried attempt must arrive again at every checkpoint, and an
attempt's arrivals survive its rollback. No test asserts inside an attempt (T1.3). X1.1's tests use
`TransactionFailure`'s `tag`, `reason`, `description`, `minimal` and `origin` and expect an
omitted field to be absent (`fieldAt:ifAbsent:`). WS-A9's expect `#AccessSuspended` from `faultOf:`
and the wait kind `#access`. The Rust row expects the census undo 1 + 1, reads { cells 1, bindings
1, stripes 1 }, redo { cells 1, slots 2 }.

**Verification.** `scripts/check.sh` green; 966 SUnit tests, 885 passing and 81 skipped, under
each executor (915, 885 and 30 before), 915 passing and 51 skipped in the fault-injection build;
no earlier test's outcome changed and no new test errors. At the merge (integrator): the same
counts on the merged tree, with WS-T2.1 merged before it.

## Implementation notes (WS-T1.1, 2026-10-20)

Slice WS-T1.1 builds attempts over owner-only state (B.1–B.5, B.7–B.8, C.1–C.7) on M5.0's
vocabulary. `transactions::Mode` has `Plain` and `InAttempt`, whose `AttemptAccess` implements
`AccessMode` over the record; `exec::step` and `exec::exec`, `send_in`, `step_native` and the
handler search are generic over the mode, and `run_for` dispatches on `Process.txn`, switching
with `Step::ModeSwitch`. `atomicRun` enters with flattened nesting; the boundary frame commits an
attempt with an empty redo buffer (no lock, no tick), aborts it on a crossing `Error` (export
before the rollback, `#atomicRolledBack`, the reconstruction signalled at the `atomic:` send) and
on a cancellation, and a fatal end is rolled back at settlement. The rollback runs inside a
`NoAllocZone`; the executor attaches the attempt in `run_one` and `run_claimed` and detaches it in
`end_run`; a debug assertion keeps `discarded_refs_cleared` at zero. `instVarAt:put:`,
`basicAt:put:`, `contextTempAt:put:` and the string builder's appends have `fun_in_attempt` arms;
`epoch_store_hook` is gone. `mt-heap` gains `AttemptStamp` and `attempt_chunk_ranges`, so that
`Attempt::owns` re-reads its chunks' ranges after a collection moved them. The interim `TxHooks`
bodies are in `mt_tx::hooks`.

Where the record left room, or round 1 stages:

- Inside an attempt a region-0 write and every `SharedStorage` cell write — a holder's `Granted`
  cell included — are refused before effect with `TransactionEffectError`
  (`AccessFault::TransactionEffect`), reads staying `Plain`'s, untracked: R's region-0 rule, and
  for cells, which R does not stage, the same conservative choice until WS-T1.2.
- Only an `Error` crosses before T1.3 (L.1's last bullet): any other exception ends its search at
  the boundary and runs its default action inside. One whose default action ends the process —
  SUnit's `TestFailure` — then reaches the boundary through the unwind and is exported and
  reconstructed as a crossing.
- `Process.epoch` is the attempt's id inside an attempt and 0 outside, so the entry checkpoint
  carries no epoch of its own.
- The boundary frame keeps `Marker::AbortBoundary` through its `Exit` phase, until the commit or
  the rollback, so an exception signalled before either still crosses it.
- `#atomicEntered` is reached inside `atomicRun`; a released hold re-arrives when the frame is
  stepped, told apart from a returned block by the operand height. `#atomicRolledBack` also follows
  a cancellation's rollback.
- A fatal end is rolled back in `Executor::settle`, before the mask is raised, rather than in
  `settle_from`.
- B.7's discard assertion is session-wide: nothing but a rollback discards chunks.
- Ahead of T1.4 (C.11): `begin_signal`'s `signalContext` store into an exception older than the
  attempt is undo-logged, and the non-resumable table grows outside the attempt.
- `send` keeps one dynamic entry, one load of `Process.txn`, for callers that do not know their
  mode.

For WS-T1.2: `retry_attempt` is still M5.0's stub, a fatal error, which `Export::Retry` already
calls; `commit_attempt` debug-asserts an empty redo buffer and read set, which D.5's commit
replaces; `mt_facilities::shared::at_put_in` takes the mode and the `Process` separately while
`AttemptAccess` borrows `process.attempt`, so the call takes the record out first or the
signature changes; the rollback already replays cell undo entries (C.2's `Granted` cells). For
WS-T1.3: the gate belongs in `send_in::<InAttempt>`, L.1 at the handler search's arm
`Marker::AbortBoundary if is_error`, `afterCommit:` at `commit_exit`'s step 5 and B.10's compare in
`commit_attempt`; `#atomicAbortIntercepted` is not built. For WS-X1.1: `export` runs before the
rollback, the exception rooted by the boundary's transfer; its result is held in the `Exit`
transfer across `#atomicRolledBack` — a description oop, or a minimal record as a packed
SmallInteger whose origin is reset to the pid —; `reconstruct` runs after the frame's pop and
roots its own oops.

**Verification.** `scripts/check.sh` green; 993 SUnit tests, 918 passing and 75 skipped, under
each executor (main before: 966, 885, 81), and no test that passed before fails; WS-D5's nine
tests of the slice pass with their assertions unchanged, 23 of `TransactionTest`'s 26 (the others
skip, naming T1.2 or T1.3), `HandOverTest`'s attempt case and 13 Rust tests; the 36 new or
unskipped tests over 100 parallel and 100 reference seeds, and under `MANYTALK_GC_STRESS=1` in a
debug build with the reference executor — the parallel one timed out `HandOverTest`'s attempt case
once at the default 10 s, at load 10 to 13 (about 10.6 s under stress in either executor; M4's
`testOwnedWordsSurviveMigration` takes 11.4 s there), passing with `--timeout 600`; the whole suite
in a debug build with the rollback guard and the discard assertion silent; the `Plain` benchmark
within noise (medians 3252 ms on main and 3252 ms on the slice; 3282 ms on 37405c2 and 3261 ms).

**At the merge.** Under the parallel executor in a release build,
`attempts_migrate_between_workers_under_collector_stress` hung in about one run in two. Two
workers opening chunks at once could append them to the chunk table out of address order — the
space's bump and the append under the table's lock were two steps —, and the collector, which
looks up an object's chunk by halves once attempts exist, met an object "in no chunk"; the test
thread, leading that round, panicked, and the pool's drop then joined workers parked in the round
for ever. `Heap::open_chunk` now bumps and appends under the lock, with a debug assertion on the
order; `mt-heap`'s `workers_opening_chunks_at_once_keep_the_chunk_table_sorted` failed six runs
in six before the change and passes since, and the test passed 40 release runs in 40. The race
dates from M2 and was harmless until attempts ran on several workers. The three test pools
(`executor.rs`, `transactions.rs`, `tx_rows.rs`) skip the join while their thread panics, so such
a test fails instead of hanging.


## Implementation notes (WS-A9.1 and WS-A9.2, 2026-10-20)

Slice A9.1 classifies the grant table's refusals (I.1): a refusal is `AccessFault::Suspended`
when the context's authority is present — ownership or the active turn, a lease of its context, a
fresh-storage lease it holds — and `AccessFault::Ownership` otherwise; every refusal by
`shared_access` is a suspension, and `sharedAt` and `sharedAtPut` signal `AccessSuspended`. The
stage-4 comparisons that observe a suspension moved to `#AccessSuspended`, with their
`stage4-plan.toml` assertions, and the stage-4 gate kept all 188 rows. Slice A9.2 builds the
waiting forms (I.2, I.4): `AccessQueues` in the authority tables, one FIFO per storage behind the
tables' lock, keyed by the storage's oop and traced as a root; `Ledger::structured_ancestry` for
the at-once rule; `sharedAwaitAt` and `sharedAwaitAtPut` (`mt_facilities::shared::await_in`)
validate, then decide under the tables' write lock to perform the access, to signal
`AccessSuspended` at once, or to queue it — an `AccessWait` frame below the `Resend` frame,
`#awaitParked`, a park on `WaitReason::Access` —; `Interpreter::return_lease` wakes the queue's
head under the lock; the frame's allocation-free drop hook (`mt_process::AccessExit`) passes the
turn on every exit, and `Executor::settle` calls `leave_access_waits` at a fatal end; `waitChains`
follows the `#access` edge to the suspending grants' holders. F-34.3-215 to F-34.3-218 pass.

Where the record left room:

- **I.1's rule** is read as removing the grants that exclude the context while keeping its own
  leases: removing those too would make a holder's access through a part it lent on, and
  F-34.3-136's builder, look like missing authority.
- By that rule F-34.3-019, which I.1's list does not name, compares with `#AccessSuspended`, and
  F-34.3-020 moves only in part: the borrower's own write under its read-only lease stays
  `OwnershipError`, since its authority there is read-only.
- Two suspensions the list does not name: a read-only sub-lease holder writing through a
  read-write reference, and the owner under the tag-only check of a subdivision with range
  grants.
- Transaction-local grants are not told apart yet (WS-A9.3).
- A return wakes the queue's head unconditionally rather than skipping a ticket whose process no
  longer waits: the head revalidates, and the scheduler's `wake_pending` covers a head that is
  running. A hold at `#awaitParked` is flagged per ticket, so a spurious wake arrives there again.
- A queued access writes after `#awaitBeforeAccess` without arriving at
  `#sharedWriteBeforeAcceptance`; an access that never queued behaves exactly as `at:put:`.
- Inside an attempt both waiting forms signal `TransactionEffectError` until the in-attempt form
  (I.3) follows WS-T1.2; a process its host steps outside the scheduler gets `AccessSuspended` at
  once.
- The ancestry query lives in `mt-ledger`'s `scopes.rs`, the comparison in the tables, the wake in
  `Interpreter::return_lease`. `Process` gains `access_exit` (cleared by `rearm`) and the
  `AccessExit` trait; `describe_actor_waits` and `wait_chains` take the tables; no `step_native`
  arm was needed.
- A failed revalidation cannot be produced from Smalltalk at stage 5, so its exit is tested in Rust
  by editing the waiter's stack, as is the fatal end's; both tests fail when their exit stops
  passing the turn.

For WS-T1.2: the in-attempt form replaces `await_in`'s `process.txn.is_some()` branch —
`AccessSuspended` at once through `suspended_by_ancestry`, otherwise a retry with
`RetryWait::Grants` over `suspending_grants` —, and `mode_failed` still needs its conflict arm.
For WS-A9.3: reuse `WaitReason::Access`, the `AccessWait` frame and `access_dependency` for
external waits on transaction-local grants, which still need their own classification.

**Verification.** `scripts/check.sh` green on each slice and on the final tree; the suite 916, 886
and 30 after A9.1 and 922, 892 and 30 after A9.2 (base 915, 885, 30), and after merging main and
unskipping WS-D5's six tests 973, 898 and 75, under each executor with identical per-test outcomes;
the new tests under `MANYTALK_GC_STRESS` 17 and 3 in both executors, in debug builds at 17 over 10
to 20 seeds, and over 100 to 200 seeds of each executor, `Conformance-SharedAccess` over seeds
1..300 of each; the stage-4 gate on the A9.1 tree and on the final tree with all 188 rows, every
test over 200 seeds. At the merge (integrator), after WS-T1.1: 1000 SUnit tests, 931 passing and 69
skipped, under each executor; the stage-4 gate's 188 rows passing; `Conformance-SharedAccess`,
`AwaitAccessTest`, `BorrowTest`, `PrimitiveBarrierTest`, `TransactionTest`, `HandOverTest` and
`Conformance-Transactions` over 100 parallel seeds; F-34.3-002 and F-34.3-010 (WS-T1.1's) and
F-34.3-215 to F-34.3-218 recorded as passing.


## Implementation notes (WS-T1.2, 2026-10-20)

Slice WS-T1.2 joins WS-T1.1's attempts and WS-T2.1's TL2 (B.5 step 3, B.6, B.9, C.8, C.10,
D.3–D.5). `AttemptAccess` reads a `SharedStorage` cell through `tm::Tx::read` and buffers a write
through `Tx::write` over the record's age, read version, read set and redo buffer; the holder of an
exclusive ordinary grant reads its `Granted` cells without a read-set entry and writes them in
place under the undo log (C.2). The rows `sharedAt` and `sharedAtPut` carry their `InAttempt`
instantiations as `fun_in_attempt`, and T1.1's refusal of cell writes is gone; region 0 keeps
round 1's rule until WS-T2.2. `atomicRun` samples `rv` with `tm::read_version`. The boundary
commits through `Tx::commit`, with B.10's call site just before it
(`Interpreter::commit_code_epoch`, answering `true` until WS-T1.3). `Interpreter::retry_attempt`
drops the frames above the boundary without their `ensure:` and `ifCurtailed:` blocks, rolls back
and turns the frame into its `Retry` phase, outside any attempt; the frame then arrives at
`#atomicRetrying`, delivers a pending cancellation at every later step, backs off
(`backoff_yields`: min(2^k, 64) `Step::Yield`s for the k-th consecutive retry), waits through the
`RetryWaitHook` for `RetryWait::Grants` and begins the next attempt — a fresh id and
`Process.epoch`, the same age, `retries + 1`, `rv` and the entry checkpoint taken again, no new
reservation. A retry comes from a failed commit (D.5), a read whose extension failed (D.3) and
`Export::Retry` (L.3).

Where the record left room:

- **A.4.** `AtomicPhase::Retry` carries `age`, `retries` and `yields` (`Option<u8>`, `None` until
  the arrival at `#atomicRetrying` has passed) beside `wait`: the rollback drops the record, so the
  phase carries what the transaction keeps across its attempts. `NativeKind` stays 48 bytes; no
  heap or image layout changes.
- **A.5.** A conflict reaches the barrier's callers as the new `AccessFault::Conflict(Conflict)`,
  which `raise_fault` turns into the retry, rather than as a new `Denied` variant; M5.0's
  provisional mapping to `Denied::Retry` is gone. `mt-facilities`' `mode_failed` gains the
  conflict arm (WS-A9's file).
- **B.6, the retry point.** The arrival at `#atomicRetrying` comes before the cancellation check,
  and a hold of the boundary frame is no cancellation point (the request wakes the held process,
  which holds again): a request recorded at `#atomicBeforeCommit` is delivered at
  `#atomicRetrying`, which answers WS-D5's open question on F-34.3-009.
- **B.6, a cancelled attempt.** A conflict met while a cancellation delivered inside the attempt
  unwinds its in-scope cleanups does not retry, since a retry would erase the delivered request
  (§17.3): the attempt is rolled back and the cancellation goes on below the boundary, as B.7 ends a
  cancelled attempt.
- **The shared primitives.** `mt_facilities::shared::at_in`, `at_put_in` and `await_in` are generic
  over `transactions::Mode` and build the mode's access over `process.attempt` at the access
  itself: taking the record out across the whole primitive would lose its quota charges,
  `materialise`'s choice of `outside_attempt` and `begin_signal`'s logging while the primitive
  signals or arrives at a checkpoint.
- **WS-D5's tests.** The tasks of F-34.3-009 and F-34.3-155 write back the cell they read: a
  read-only attempt commits at its read version without validation (D.5) and is serialized before
  the conflicting write, so it never retried. `docs/maintain/conformance.md`'s harness pattern says so.
- `tm.rs` (WS-T2's file) changed in its documentation only.

For WS-T1.3: fill in `commit_code_epoch`, and add the send, backward-jump and sealed-read
comparisons of B.10, each calling `retry_attempt(heap, process, RetryWait::None)`; a process at
its retry point has no attempt record, so `attemptsSnapshot` reads the boundary's `Retry` phase to
report it; the gate must refuse `leaseReturn` inside an attempt, since the in-place writes of a
holder's `Granted` cells rely on the grant outliving the attempt. For WS-T2.2: `Location::Slot`
in `read_shared` and `write_shared` moves to `Tx` calls; a barrier caller that swallows its faults
(`Err(_) => fail()`) must pass `AccessFault::Conflict` on to `raise_fault`; the stripe table is
installed before the first commit. For WS-A9's in-attempt form (I.3): replace `await_in`'s `txn`
branch — `AccessSuspended` at once, otherwise
`Ok(PrimResult::Control(interp.retry_attempt(heap, process, RetryWait::Grants(storage))))` —,
register `await_in::<InAttempt>` as the waiting forms' `fun_in_attempt`, and install a
`RetryWaitHook` with `Interpreter::set_retry_wait`: it is called at the retry point after the
backoff, outside any attempt, each time the frame is stepped until it answers `None`, and checks
the grants and registers on the suspending leases' `waiters` under the tables' lock, answering
`Some(reason)` to park. `RetryWait::Grants` carries no read or write flag; the form may need one.

**Verification.** `scripts/check.sh` green; 1011 SUnit tests, 954 passing and 57 skipped, under
each executor with identical per-test outcomes (base 1000, 931, 69): twelve tests unskipped, twelve
new, and `TransactionTest >> testSharedCellWritesAreRefusedBeforeEffectInRoundOne` replaced by a
commit-and-abort test of cell writes. The new and unskipped tests under `MANYTALK_GC_STRESS` 17 in
both executors, 1 under the reference executor and 3 under the parallel one with four workers;
over 100 parallel seeds, and the interleaving rows over reference seeds 1..300 of
`Conformance-Transactions`, `Conformance-SafeCallables` and `Conformance-ValueEvolution`;
`tx_stress`, `shared_cells` and `tx_rows` in a release build 20 runs in 20, `mt-interp`'s
`transactions` and `executor` 10 in 10; the `Plain` benchmark within noise (medians 3305 ms on the
base and 3283 ms on the slice, at load 4 to 5).
At the merge (integrator), with `main` unmoved since the slice's base: the same counts under each
executor; the stage-4 gate's 188 rows passing; `Conformance-SharedAccess`, `AwaitAccessTest`,
`TransactionTest`, `TransactionLitmusTest`, `HandOverTest`, `Conformance-Transactions`,
`Conformance-SafeCallables` and `Conformance-ValueEvolution` over 100 parallel seeds and the
interleaving packages over 100 reference seeds, no seed failing; the release runs of `tx_stress`,
`shared_cells`, `tx_rows`, `transactions` and `executor` green; F-34.3-008, F-34.3-009,
F-34.3-014, F-34.3-090, F-34.3-124, F-34.3-155, F-34.3-195, F-34.3-198 and R-17.2-01 recorded as
passing.


## Implementation notes (WS-X1.1, 2026-10-20)

Slice WS-X1.1 replaces WS-T1.1's interim `TxHooks` bodies with L.3–L.7. `mt_tx::export` holds the
three hooks: `reserve_failure` with the reuse rule (a held reservation whose tag is the one
`Interpreter::runtime_tag` answers now) after the fault hook `(BeforeCompoundAcceptance,
Reporting, AttemptEntry)`; `export`, which arms the reservation — its tag Symbol and its `origin`,
decided by `Interpreter::is_error`'s class test — and then runs the trusted encoder with
`Recipient::AbortBoundary`; and `reconstruct`, a typed delivery as a fresh instance of the
schema's class recorded `NonResumable::Boundary`, every other one as a `TransactionFailure`, and
under exhaustion the armed reservation finished without allocating. `mt-authority`'s `boundary.rs`
gives `Recipient::AbortBoundary` its body: an object the attempt allocated (`Heap::attempt_of`)
fails with the new `Violation::DiscardedAllocation`, a completed value from the attempt is walked
into, and outside the chunks the receiving domain's own storage passes as for `Recipient::Owner`,
without the walk descending and without marking an escape. `mt-facilities`' encoder places every
allocation of an export outside the attempt's chunks (`Placement`), copies values the attempt
built out of them (bounded by `payload_nodes` and `MAX_DEPTH`, descriptive past the bound; since
2026-12-24 each once, whatever its nesting, under the limits of every export: ADR-016), reads
the fields of an exception in region 0 through the attempt's mode (`Encoded::Retry` on a
conflict), and `reconstruct_in` tells descriptive, unsupported and exhausted deliveries apart.
`TransactionFailure` gains its escape schema, `messageText`, `isExhaustion` and `defaultAction`
(L.6), and `Exception >> resume:` asks the runtime before `isResumable` (L.5).

Where the record left room:

- **L.3's verdicts** sit in `boundary.rs`'s `classify` (WS-A9's file): they must hold for every
  node the walk visits, an embedded reference included.
- **Conservatively**, an ordinary block, a `Context` and an owner-bound handle are refused at the
  abort boundary even when the receiving domain owns them, as for every recipient, and storage the
  process reaches through a borrow or a default allocation lease is not the receiving domain's own:
  such a payload is delivered descriptively.
- **L.5.** A `TransactionFailure` (exactly that class) is of the boundary kind by its class, without
  a record in the weak table: the runtime creates one only at an abort boundary, so delivering the
  reservation allocates nothing. Only typed reconstructions take a record, in a second weak table
  (`World::boundary_non_resumable`; L.5 says how the tables are read).
- **O.** The registry keeps its 225 rows: `Exception >> primRefuseIfReconstructed` is a second
  method on the primitive `exceptionResume`, told apart by its arity. Resuming an `Error`
  reconstructed from a future's failure therefore signals `ProtectedSemanticsError` (F-34.3-185)
  where it signalled "not resumable" before, since the runtime is asked before `isResumable`.
- **L.3, L.7.** The boundary carries one oop across the rollback, so the export arms the reservation
  before the rollback; the boundary's calls are unchanged.
- **L.6.** `messageText` is the tag Symbol itself; the reason `#unsupported` marks a typed
  description whose schema names no class a reconstruction could establish.
- WS-D5's `ConformanceTransactionExhaustionTest >> abortUnderInjectionAt:` read the owned cell after
  the follow-up transaction had written `#later` into it; it reads both cells right after the abort
  now, its assertions unchanged.
- **The retry leg** (L.3's failed extension): an export answering `Export::Retry` retries the
  attempt through WS-T1.2's transition and the next attempt's export delivers. A read failing
  inside the export cannot occur yet: the export reads no `SharedStorage` cell, and the region-0
  fields it reads are plain loads until WS-T2.2.

For WS-T1.3: B.10's code-epoch comparison at the export is one line in `mt_tx::export::export`
answering `Export::Retry`; an exception that is not an `Error` crosses with the `origin`
`#nonError` without a change here; `Compiler evaluate:` inside an attempt — possible until the gate
refuses it — interns Symbols into the attempt's chunks through `mt-boot`'s live heap, so an abort
leaves the symbol table referring into discarded chunks. For WS-T1.4: the export's trusted stores
into objects outside the chunks while the attempt is attached are bookkeeping stores. For WS-X1.2
and WS-A9.4: projections already allocate outside the chunks and copy values out, but read plainly;
the fields of shared-region objects belong in `Encoder::field`.

**Verification.** `scripts/check.sh` green on the slice and on its merge with `main` (8232aec,
WS-T1.2); 1020 SUnit tests, 967 passing and 53 skipped, under each executor with identical
per-test outcomes (base 1011, 954, 57), and in the fault-injection build 1020, 1003 and 17 (base
1011, 984, 27) — `--filter Conformance-Exhaustion --filter Example29` 23 of 23 (base 20, 3
skipped), `--filter Conformance-Schemas` 17 of 18 (base 12, 6 skipped); the new tests, the rows and
the touched suites under `MANYTALK_GC_STRESS` 1 and 7 in debug builds of both executors; 100
reference and 100 parallel seeds in both builds; the parallel export tests 20 release runs in 20.
At the merge (integrator), with `main` unmoved since the slice merged it: the same counts under each
executor and in the fault-injection build; the stage-4 gate's 188 rows passing; the transaction,
schema and safe-callable packages, `TransactionFailureTest`, `TransactionTest`,
`TransactionLitmusTest`, `ExportProjectionTest`, `ReferenceFreeValueTest`, `HandOverTest` and
`FailureDescriptionTest` over 100 parallel seeds, `Conformance-Exhaustion`, `Example29` and
`Conformance-Schemas` over 100 parallel seeds of the fault-injection build, and the transaction
packages over 100 reference seeds, no seed failing; the release runs of `hooks`, `abort_export`,
`transaction_export`, `transactions`, `executor`, `tx_stress`, `shared_cells` and `tx_rows` green.
Rows recorded as passing: F-34.3-055, F-34.3-056, F-34.3-057, F-34.3-156, F-34.3-180, F-34.3-181,
F-34.3-184, F-34.3-196 and X-27.6.10-03.


## Implementation notes (WS-A9.2b, 2026-10-20)

Slice WS-A9.2b builds I.3. The rows `sharedAwaitAt` and `sharedAwaitAtPut` carry their in-attempt
functions (`await_at_in` and `await_at_put_in` over `InAttempt`). Inside `Transaction atomic:` the
waiting forms validate as `at:` and `at:put:` do; an access no grant suspends is performed as the
attempt's `at:` and `at:put:` perform it; under the at-once rule, or for a process its host steps
outside the scheduler, they signal `AccessSuspended` inside the attempt; otherwise the attempt
retries with `RetryWait::Grants { storage, op }`. `mt_facilities::install` installs
`shared::retry_wait` as the `RetryWaitHook`, and `access_dependency` points a waiting attempt at
the suspending grants' holders, never at the FIFO's head; the wait kind is `#access`.

Where the record left room:

- **I.3's registration** is in the authority tables, not on the leases' `waiters`: the storage's
  `AccessQueues` entry holds `RetryWaiters` (reads and writes) beside the FIFO, without tickets. A
  return wakes a lease's `waiters` later, under the ledger's lock, which the code never nests with
  the tables', so a check under one and a registration under the other would leave a gap. The hook
  checks the grants and registers under the tables' write lock and parks on
  `WaitReason::Access(queue)`; `return_lease` takes the retry waiters under the same lock and wakes
  them after it, and a wake before the park is kept by the scheduler's `wake_pending`. A return of
  any grant over the storage wakes all its waiting attempts, each of which revalidates. I.3's
  text, which names the leases' `waiters`, is read as "the waiters a return wakes under the lock
  that removes the grant".
- **A.4** (amended in the slice): `RetryWait::Grants` carries `op`, since a read and a write are
  suspended by different grants; `RetryWaitHook` takes it as a fifth argument, the only change in
  `transactions.rs`; `mt_process::AccessExit` gains `leave_retry`, which the boundary frame's drop
  hook (`run_drop_hook`, `leave_access_waits`) calls on a cancellation or a fatal end, so no
  registration stays behind. `NativeKind` stays 48 bytes.
- The in-attempt form arrives at neither `#awaitParked` nor `#awaitBeforeAccess`, which belong to
  the FIFO.
- The at-once rule is checked again at the retry point: when a structured ancestor's grant
  suspends the access by then, the next attempt signals `AccessSuspended` instead of waiting.
- `mt-tx`'s registry test lists the two waiting forms among the rows with a second function.

**The return window** (found by the slice, fixed in it, 4407c16). `Interpreter::return_lease`
removed a `SharedStorage` grant under the tables' write lock but restored the storage's marks
(`return_exclusive`, `return_read_only`) only after releasing it. An access admitted in between —
`shared_access` decides under that lock — still saw the grant's `STATE`, so `sharedAtPut` took the
holder's path and wrote in place, without an orec lock or a version: inside an attempt a
tentative value visible to other processes, which an abort's undo could store over later commits
(§17.2), and an untracked read of a still-`Granted` cell, a lost update (§16.3); after a read-only
return a version-less store that TL2's validation misses, in ordinary execution too. The marks are
now restored inside the same locked block, right after `remove_grant`, as ADR-018 B.6's decision
already said; the documentation of the three functions states the invariant. The deterministic
test `a_return_restores_the_marks_in_the_step_that_removes_the_grant` (a test-only hook,
`return_lease_with`, at the first moment another accessor can be admitted) fails at once on the
old order, and `tx_grants`' `increments_lose_nothing_across_returns` lost increments in 30 release
runs of 30 before the fix and in none of 30 after. The split dates from M4, harmless until
transactions read and validate cells.

For WS-T1.3: an attempt waiting for grants is parked on `#access` with its boundary frame in
`Retry { wait: Grants { .. } }` and no attempt record, which `attemptsSnapshot` reads; the gate
keeps the waiting forms `Transactional`. For WS-A9.3: `WaitReason::Access(queue)` covers queued
tickets and waiting attempts alike, a queue is freed only when it holds neither, and only
`return_lease` over `SharedCells` takes the waiting attempts — a transaction-local grant's return
needs its own call.

**Verification.** `scripts/check.sh` green on the slice, on its merges with `main` (de2257a,
30846b0) and with the fix; 1028 SUnit tests, 975 passing and 53 skipped, under each executor with
identical per-test outcomes (base 1020, 967, 53): eight new `AwaitAccessTest` tests, the fix
changing no outcome; `AwaitAccessTest` and `Conformance-SharedAccess` under `MANYTALK_GC_STRESS` 17
in release builds over 100 seeds of each executor and in debug builds over 10, over reference seeds
1..300 and parallel seeds 1..200; the transaction, borrowing and structured packages over 100 seeds
of each executor; the release runs of `tx_stress`, `shared_cells`, `tx_rows` and `tx_grants` 20 in
20 and of `mt-interp`'s `transactions` and `executor` green.
At the merge (integrator), with `main` unmoved since the slice merged it: the same counts under each
executor; the stage-4 gate's 188 rows passing; `Conformance-SharedAccess`, `AwaitAccessTest`,
`BorrowTest`, `PrimitiveBarrierTest`, the transaction packages, `HandOverTest` and
`Conformance-Structured` over 100 parallel seeds, the shared-access and transaction tests over 100
reference seeds, no seed failing; the release runs of `tx_stress`, `shared_cells`, `tx_rows`,
`tx_grants`, `transactions`, `executor`, `transaction_export` and the return-window test green. No
row changes status: I.3 has no row of its own.


## Implementation notes (WS-T1.3, 2026-10-20)

Slice WS-T1.3 completes round 1's transaction core. **The gate** (H.1–H.3): `send_in::<InAttempt>`
refuses a `Forbidden` or `Staged` primitive with `TransactionEffectError` before it runs, its
receiver and arguments dropped untouched (`Interpreter::refuse_effect`; a `Staged` refusal names
stage 6), and `send_in::<Plain>` keeps no test; `fun_in_attempt` arms refuse another process's
`processName`, `processPriority` and `processIsTerminated`; `exceptionOuter` refuses an exception
whose handler lies below the boundary; `Compiler evaluate:` is refused, which closes WS-X1.1's
symbol-table bug (tested), and `compilerWarnings` only reads the heap. **L.1**: a `Warning` or
`Notification` nothing inside handles stays inside; a forwarded one and every other exception
cross after `#atomicAbortIntercepted`, a schema-less `Notification` subclass as a
`TransactionFailure` whose `origin` is `#nonError`. **H.4**: `Transaction afterCommit:` and
`isActive`; the blocks run in registration order after the commit, in the boundary's new phase
`AtomicPhase::Committed`, and a retry or an abort drops them; `TranscriptStream` defers
`nextPutAll:` and `flush` to the commit. **B.10**: the code epoch is compared at every send of the
attempt's mode, at its backward jumps, at reads of sealed globals and of class-side slots, at the
commit (`commit_code_epoch`) and at the export, a change retrying the attempt
(`RetryWait::None`). **N**: `RuntimeDiagnostics attempts` and `attempts:` (`attemptsSnapshot`);
the processes' rows gain an eighth field, `inTransaction`. **The fatal end** (B.7) was checked
against `Executor::settle`: no gap, with tests under both executors.

Where the record left room:

- **A.4** (amended in the slice): `AtomicPhase::Committed { transfer, deferred }`; `NativeKind`
  stays 48 bytes, no heap or image layout change.
- **B.10.** Every class-side slot read inside an attempt compares the epoch, a `var` slot's too,
  because telling sealed from `var` there costs a metaclass walk; a `var` binding's read compares
  nothing (it is shared state no code change rebinds).
- **N.** The bound is 1024, or the `attempts:` argument; a process another worker is running at the
  snapshot is not listed (its record cannot be read safely); each record is `{ pid. name. retries.
  state. waitKind. reads. redo. undo }`, oldest first by (age, pid), counts only; the processes'
  mark is a Boolean. A WS-A9.2b grant wait at the retry point is `#retrying` with the wait kind
  `#access`.
- **H.4.** `afterCommit:` answers nil inside and outside an attempt; the `Transcript`'s `flush` is
  deferred as well as its writes.
- **P.** `#atomicAbortIntercepted` is reached from the handler-search frame; a script's error there
  is dropped.
- **H.1.** The gate and the arms act only while an attempt record exists: a process whose
  `Process.txn` a test set by hand, without a boundary, runs as outside — refusing an `Error`'s
  `unhandledException` there would signal for ever (an `mt-interp` image test hung on it).
- **H.2 against M5.0's classification**: no row of the table disagrees with `PrimitiveEntry::tx`.
  H.3's prose is broader than the table — it calls temporary footprints and borrow establishment,
  return and delegation `Staged`, while the table stages only `leaseTemporaryFootprints` and
  `footprintRelease`, `regionWholeFootprint`, `sharedStorageFootprint` and `scopeFork` are
  `Forbidden` by their category —; both refuse before effect and only the message differs, so the
  classification is kept. `callbackLeaseGranted` is `Forbidden` and cannot be reached inside an
  attempt. `leaseReturn` is refused inside attempts (tested), as WS-T1.2 asked.

For WS-T1.4: the gate is one test at the top of `send_in::<InAttempt>`; the Context's older ad hoc
transaction checks remain, unreachable through the attempt's send, and are candidates for the
audit; `afterCommit:` blocks run once the record is gone, as `Plain` code. For WS-T2.2: `var`
binding reads compare no epoch; the class-side compare sits in `exec.rs` beside the class-side
path; `TransactionTest`'s backward-jump test spins on the `var` class variable `Released` inside an
attempt and asserts at least one retry, so tracking those reads will not break it. For WS-A9.3:
`attempt_row` takes the wait kind from `process.wait_edge`, so a bytecode park with a record shows
as `#parked` with its kind. For WS-X1.2: the crossing order is `stays_inside_attempt`,
`abort_intercepted`, `abort_boundary_crossing`, then the export, which compares the code epoch
first and answers `Export::Retry`. For WS-E6: the record shape and the processes' eighth field
above.

**Verification.** `scripts/check.sh` green on the merged tree (with `main` at 8526fc9); 1045 SUnit
tests, 1002 passing and 43 skipped, under each executor with identical per-test outcomes (main
1028, 975, 53; base de2257a 1020, 967, 53), 1045, 1038 and 7 in the fault-injection build (its
`Conformance-Exhaustion` and `Example29` 23 of 23, `Conformance-Schemas` 18 of 18): seventeen new
`TransactionTest` tests and ten unskipped; the 56 new and unskipped tests over 100 parallel and 100
reference seeds, the interleaving filter's 89 tests over reference seeds 1..300, under
`MANYTALK_GC_STRESS` 7 and 1 in debug builds of both executors; the release runs of `mt-interp`'s
`transactions` and `executor` and of `tx_stress`, `shared_cells` and `tx_rows` green; the `Plain`
benchmark within noise (medians 3342 ms on the base and 3256 ms on the slice, at load 2.2 to 2.6).
At the merge (integrator), with `main` unmoved since the slice merged it: the same counts under each
executor and in the fault-injection build; the stage-4 gate's 188 rows passing; the transaction,
schema, safe-callable and shared-access packages, `TransactionFailureTest`, `TransactionTest`,
`TransactionLitmusTest`, `AwaitAccessTest` and `HandOverTest` over 100 parallel seeds, the
fault-injection rows over 100 parallel seeds of that build, and the interleaving packages over 100
reference seeds, no seed failing; the release runs of `transactions`, `executor`,
`transaction_export`, `tx_stress`, `shared_cells`, `tx_rows`, `tx_grants` and `mt-tx` green. Rows
recorded as passing: F-34.3-111, F-34.3-154, F-34.3-187, F-34.3-229 and F-34.3-230.


## Implementation notes (WS-E6.1, 2026-10-21)

Slice WS-E6.1 builds N's view over T1.3's `RuntimeDiagnostics attempts` and processes' mark and
A9.2/A9.2b's access edges, in `corpus/Web-Tools`, `web/` and `tools/browser_check.py`; it adds no
primitive and changes no runtime file. The protocol's details are ADR-008's notes "M5, the
provisional attempts view": `diag.attempts { limit }` answers `{ total, byState, retries,
attempts }`, the records `{ pid, name, retries, state, waitKind, reads, redo, undo }` read
generically like `diag.grants`', at most `limit` of them (default 50) in the snapshot's order;
`diag.processes` passes `inTransaction` on; `<mt-processes>` shows *Provisional attempts* under
*diagnostics* and marks the process rows; the wait chains name an access edge's processes and
highlight a cycle through one with its processes and attempts; nothing under `lifecycle.*` shows an
attempt.

Where the record left room:

- **N's bound.** The session reads the whole snapshot once (`RuntimeDiagnostics attempts`, its
  bound of 1024) and renders at most its `limit`, rather than asking `attempts:` for its limit, so
  that the totals and the records come from one moment; the totals stop at 1024.
- **I.4's edge** names one process: a holder of a suspending grant (one that waits itself first)
  or, while the access only waits for its turn, the FIFO's head (`AccessDependency::Behind`; since
  the amendment on the waiting accesses' turn the first access that no grant suspends); the
  edge does not say which, so the page's sentence names both possibilities, and a transaction at
  its retry point — which `diag.attempts` lists `retrying` — is always waiting for a holder (I.3).
  A field telling the two apart, or listing every holder, would be WS-A9's (the edge's `request`
  element is unused for access edges); the view needs neither to identify a cycle.
- **The browser check** holds the attempt with a `ScheduleScript` and releases it from the second
  tab (`Checkpoint reach:`), and adds the access leg N leaves optional: a transaction waiting at
  its retry point under a read-only borrow whose holder waits for it, a cycle through the access
  edge, which the doit breaks by cancelling the waiter once released.

**Verification.** `scripts/check.sh` green; 1050 SUnit tests, 1007 passing and 43 skipped, under
each executor with identical per-test outcomes (base ca70bde: 1045, 1002, 43): five new
`ToolSessionTest` tests and `testListsProcessesAsDiagnostics` reading eight keys; the six over
300 parallel and 300 reference seeds and under `MANYTALK_GC_STRESS` 7 in both executors (20
seeds); `cargo test -p manytalk --test serve` with the new held-attempt round trip;
`tools/browser_check.py` single, `--two-tabs`, `--actor-cycle`, `--regions` and `--attempts`
against a throw-away server, every `ok` true.
At the merge (integrator), with `main` unmoved since the slice's base: `scripts/check.sh` green, the
same counts under each executor, `ToolSessionTest` and the `Web-` packages over 100 parallel seeds,
`ToolSessionTest` over 100 reference seeds and `serve.rs` in a release build green; the browser
checks were not repeated, the merged tree being the one the slice checked. No row changes status.


## Implementation notes (WS-C6.1, 2026-10-21)

Slice WS-C6.1 is the corpus's first round-2 slice; it changes no Rust. **The examples**
E-33.6-16 to E-33.6-19, each a class of `Examples-ProgrammingModel` whose comment is the
documentation, with its tests and a narrative in `docs/understand/programming-model/`: 16,
`Example16DomainExceptionKeepsItsClass` (a withdrawal's `ExampleInsufficientFunds` reaches the
outside handler of its class as a typed reconstruction with its message text, money values and the
surviving account, the deposit undone, `resume:` signalling `TransactionBoundaryError`, a handler
retrying from the payload); 17, `Example17OmittedWorkingObject` (`#omitting : { #workingRows : nil
}`: the field nil across the abort, no slot referring to a caller's working collection, the rows
visible to a handler inside); 18, `Example18DiscardedIdentityInValue` (a value whose non-key field
holds the attempt's collection, or a read-only copy, crosses as a descriptive `TransactionFailure`
with the field omitted; described as a String first, it crosses typed); 19,
`Example19DescriptiveDomainTag` (a descriptive schema under `#PaymentDeclined` arrives as a
`TransactionFailure` that is no instance of the original class, its tag told apart from another
class's by the schema's identity, its detail cut at 4096 bytes and marked truncated). **The
kernel's compound updates** (H.3; the roadmap's corpus row "M5–M6"): `SharedDictionary`'s
`at:put:`, `removeKey:ifAbsent:` and the store of `at:ifAbsentPut:` each run as one
`Transaction atomic:`, so a bucket's chain and the count commit together and any number of writers
is safe; its enumerations copy every bucket in one read-only transaction and run their callbacks
after it. `SharedQueue new:producers:consumers:` (`#one` or `#many` per side) answers the existing
class for one producer and one consumer, its code unchanged, and otherwise the new
`AtomicSharedQueue`, whose many-sided operations run inside `atomic:` — a polling `next` re-reads
inside the attempt and retries when an element arrives —, the mode recorded in a storage cell so
that `on:` builds the right facade in every process.

Where the record left room:

- **R's slice table** pairs the examples with WS-X1.2; they run on WS-X1.1 and WS-T1.3, reading no
  projection, so none waits for X1.2. E-33.6-16's `blocked_by` no longer names X1.2, and
  `tools/tests/test_stage_plan.py` expects every stage-5 row linked.
- **H.3's `SharedQueue` row** is met with per-side modes recorded in the storage and a subclass;
  the names and the mode cell are corpus choices. Outside a transaction the one-producer,
  one-consumer queue stays non-transactional. Since slice WS-SQ (2027-01-01) `SharedQueue new: n` is for
  many on both sides: with the gap between the counter and the element held open, a second producer of
  the other kind took the first one's cell, and one element was gone. `producers: #one consumers: #one`
  asks for the quick form: 109 steps and about 27,000 instructions for a `nextPut:` and a `next`, against
  158 and 67,000. A consumer of many leaves its transaction with a return from `next` itself: where a send
  lay between the commit and the answer, a cancellation accepted there took the element with it (up to
  84 in 2,000 rounds with two cancelled consumers each; now none). Outside a caller's transaction a side of many no longer polls inside its attempt: an
  attempt that finds nothing ends, and the process sleeps (ADR-011's amendment "A queue's wait").
- `SharedDictionary`'s enumerations are consistent snapshots, beyond H.3's compound updates.
- `at:ifAbsentPut:` evaluates its block outside the transaction, at most once; when another writer
  bound the key meanwhile, that writer's value stays.
- An exception raised by an update — `BoundaryViolation`, `OwnershipError`, `AccessSuspended` —
  reaches the caller as a typed reconstruction after the rollback rather than as the original
  object (L.4): a handler of its class still receives it.
- Data globals are not adopted: the corpus declares no `var` class variable outside tests and
  fixtures, and region-0 writes inside attempts wait for WS-T2.2; the roadmap's row says so.

Measured (release build, medians of five runs, the old and new images back to back): one producer
and one consumer, `nextPut:` and `next`, 3.12 µs before and 3.16 µs after (the methods unchanged);
`AtomicSharedQueue` 4.5 µs per pair with one side many and 5.4 µs with both (about 1.1 µs per
transaction), four producers and four consumers moving 20 000 elements in 146 ms;
`SharedDictionary at:put:` 4.25 µs before and 8.1 µs after, `at:` 2.83 and 2.85 µs, `keys` over 64
entries 256 and 276 µs. Without the slice, eight parallel writers kept 387 to 432 of 1 600 keys
and transactional readers saw the count and the chains disagree once or twice in 12 000 checks;
with it, 1 600 of 1 600 and none.

**Verification.** `scripts/check.sh` green on the slice and on its merge with `main` (be869f7),
the lint without warnings; 1070 SUnit tests, 1027 passing and 43 skipped, under each executor with
identical per-test outcomes (main 1050, 1007, 43): ten example tests, four `SharedDictionaryTest`
and six `SharedQueueTest` tests; the new tests with their class suites under
`MANYTALK_GC_STRESS` 7 in debug builds of both executors on the merged tree (1 before the merge),
over 100 parallel and 300 reference seeds.
At the merge (integrator), with `main` unmoved since the slice merged it: the same counts under each
executor; the stage-4 gate's 188 rows passing; `Examples-ProgrammingModel`, `SharedDictionaryTest`,
`SharedQueueTest`, `Conformance-Transactions`, `TransactionTest` and `ToolSessionTest` over 100
parallel seeds and the examples and both shared-collection tests over 100 reference seeds, no seed
failing; `tools/tests` green. Rows recorded as passing: E-33.6-16 to E-33.6-19 (33 of the 39
stage-5 rows now).


## Implementation notes (WS-T1.4, 2026-10-21)

Slice WS-T1.4 builds C.11's audit and closes round 1. **The rule's enforcement**: in debug builds
mt-authority's trusted writes (`write_slot_trusted`, its byte and word variants,
`publish_slot_once_trusted`, which both crates' `rt_set_slot` reach) panic on a store, inside an
attempt attached to the worker (`Heap::current_attempt`), into an object outside the attempt's
chunks (`Heap::attempt_of`). **The accessors**: `rt_set_bookkeeping_slot` (exempt, with its reason
at every call), `rt_set_owned_slot` and `rt_set_owned_byte` (the mode's `write_owned` before the
store), `rt_shared_slot` (a region-0 slot read through the mode in every mode). **C.11's two
sites**: `exceptionSignal` is instantiated per mode and undo-logs its store into an exception older
than the attempt, so an abort restores its `signalContext` (T1.1's `log_runtime_store` is gone);
`globalAt` is instantiated per mode and reads the binding's `VALUE` through it, `AttemptAccess`'s
`read_shared` sending slots to `Tx::read` so the attempt's own redo answers first. **`Plain`'s
trusted reads** of shared locations — `Interpreter::global`, `Encoder::field`, `exec`'s class-side
path — go through the mode; `instVarAt` and `basicAt` are instantiated per mode (C.5), and the
argument Arrays, the text primitives' byte reads and `string_arg` use the process's mode.

The call sites by class (trusted reads and writes and direct heap accessors, definitions and tests
excluded): `mt-interp` 733 — 88 on objects the attempt allocated, 254 bookkeeping, 8 mode calls
(and 8 of the mode's own undo capture and replay), 13 owner-only reads, 358 outside attempts only,
4 left for later slices; `mt-facilities` 178 (6, 92, 1, 0, 68, 11); `mt-tx` 8 (0, 1, 0, 0, 7, 0);
`manytalk` 13, all outside attempts. Of the 347 bookkeeping sites 300 read runtime metadata and
immutable data and 47 store.

Where the record left room:

- **B.3** (amended in the slice): the record counts `untracked_reads`, the region-0 reads round 1's
  TM does not record, which C.10's census reports until WS-T2.2 turns them into read-set entries
  (`tx_rows` expects 0).
- A region-0 exception the attempt did not allocate now has its signal refused with
  `TransactionEffectError`, staged until WS-T2.2, where T1.1 logged and wrote in place.
- After the boot every binding of the globals table is sealed, so `globalAt`'s `var` case arises
  only in hand-built images; the Rust test unseals a binding to exercise it.
- C.11 named only the bookkeeping accessor; the owned-store and shared-read accessors are the
  slice's.
- The cold primitive helpers build the mode at run time from `Process.attempt`, one load in
  `Plain`.
- In `exec`'s class-side path a class object the attempt allocated is written in place (J.7)
  rather than refused.
- **Bugs the audit found and fixed:** the string builder appended into an older buffer without
  logging it (now undo-logged per unit, and a refused count store raises a fault instead of a fatal
  error); `fromFields:` re-read its fields through trusted loads (now through the barrier);
  `valueComplete` inside an attempt now refuses construction storage older than the attempt, whose
  header rewrite no undo entry restores.
- The Context's ad hoc `process.txn.is_some()` checks stay, as H.1's assertions.
- ADR-002 gaps noticed and left: `capture.rs`'s `names_of` and `ownership.rs`'s `footprint_union`
  read Arrays without the barrier, and `mt-facilities`' `symbol_is` reads argument bytes plainly.

Left for later slices: WS-A9.4 (J.3) — the bulk reads behind `resolve_object` of region-0 and
shared-region objects: `shallowCopy` (three sites), `arrayAsReadOnlyCopy`, the string builder's
slot reads; WS-A9.4 and WS-X1.2 — the eleven projection reads in `projection.rs`; WS-T2.2 and
WS-A9.4 — the byte and word units of shared objects.

**Verification.** `scripts/check.sh` green on the slice and on its merge with `main` (be869f7);
1054 SUnit tests, 1011 passing and 43 skipped, under each executor with identical per-test outcomes
(base 1050, 1007, 43), 1047 passing and 7 skipped in the fault-injection build: four new
`TransactionTest` tests; debug builds of both executors, plain and fault-injection, with the same
counts and the assertion silent; the transaction packages under `MANYTALK_GC_STRESS` 7 in debug
builds of both executors; the new tests over 100 seeds of each executor and under
`MANYTALK_GC_STRESS` 1; the Rust release tests 10 runs in 10 before the merge and 5 in 5 after; the
`Plain` benchmark within noise (medians 3313 ms base and 3268 ms slice at load 7.6 to 10.2, 3380
and 3246 ms at load 2.8 to 3.3).
At the merge (integrator), after WS-C6.1 (main 4ba1605; conflicts in `CHANGELOG.md`,
`docs/understand/architecture.md` and `docs/maintain/roadmap.md`, both sides kept): `scripts/check.sh` green; 1074 SUnit
tests, 1031 passing and 43 skipped, under each executor in release and in debug builds — the
assertion silent over WS-C6.1's transactional `SharedDictionary`, `AtomicSharedQueue` and
examples too —, 1067 passing and 7 skipped in the fault-injection build; the stage-4 gate's 188
rows passing; the transaction, schema, safe-callable, shared-access, example and shared-collection
tests over 100 parallel seeds and the transaction tests over 100 reference seeds, no seed failing;
the release runs of `transactions`, `executor`, `transaction_export`, `tx_stress`,
`shared_cells`, `tx_rows` and `tx_grants` green. No row changes status. Round 1 is complete.


## Implementation notes (WS-T2.2, 2026-10-21)

Slice WS-T2.2 brings region 0 under its orecs (D.1, D.2, D.7), for ordinary and transactional
accesses alike. A `var` binding's `VALUE` is read and written under the binding's own `OREC` as
`tm::Location::Binding { binding }`, which the barrier's new binding accessors (`read_binding`,
`write_binding`, `read_binding_trusted`) name to the mode for `pushGlobal`, `storeGlobal` and
`Smalltalk at:`; a region-0 object's slot and a class-side `var` slot go under the stripe at
`mix(identity hash, slot)`, and byte and word objects of region 0 under the stripe of their 64-bit
unit (`AccessMode::read_shared_unit`, `write_shared_unit`; `mt-heap`'s `pointer_body`, `units`,
`unit_seqcst`, `update_unit_seqcst`). `Plain` runs D.2's protocol over them; `tm::Tx` reads them in
the attempt's view with read-set entries (a stripe's entry holds no oop), buffers their writes and
commits them under their orecs, locking an orec several redo entries share once and validating
against a sorted scratch of the stripes it holds, which `prepare_commit` reserves before the
allocation-free zone. Round 1's refusal `REGION_ZERO_STAGED` is gone: inside an attempt a region-0
write joins the redo buffer — a region-0 exception's `signalContext` store too —, an object the
attempt allocated is written in place (J.7), and every caller that maps a mode fault to a
primitive failure passes `AccessFault::Conflict` on to the retry. The census's `untracked_reads`
is gone (B.3 as amended by WS-T1.4).

Where the record left room:

- **A.5's `Location`** gains a third variant, `Binding`: a binding cannot be told from an Array by
  inspection, so the callers that hold one name it. No layout changes.
- **D.7's sealed class-side slots** are not told apart from `var` ones, which would take a walk to
  the metaclass: outside attempts they take the versioned read, inside one a stripe read-set entry,
  where D.7 has them plain and untracked — conservative and correct, slower.
- **A unit write** reads its unit first, so two attempts writing different bytes of one 64-bit unit
  conflict.
- **Bulk reads** of region-0 objects — `resolve_object`'s and the bulk byte reads — stay plain
  until WS-A9.4's audit (J.3).
- **A runtime `write_owned` store into region 0** that the attempt did not allocate — the string
  builder's buffer, a boot `Context` — is refused before effect (`REGION_ZERO_OWNED_STORE`), a
  staged limitation in H.1's sense.
- **K** has no code to adapt: no `once` form and no `SharedCache` exist. K.1 needs an unbound marker
  in `VALUE` under the binding's `OREC` (`Location::Binding`, `Tx`'s reads and validation serve as
  they are), bound reads as untracked acquire loads, a conditional first store beside
  `shared::write_versioned`, and a way for the barrier to recognise the form (`is_var_binding` tests
  tag 2); K.2 builds on the transactional reads and `afterCommit:`.
- **D.1's budget.** On a throw-away Rust harness over the runtime's accessors, a single-thread `var`
  binding read costs 5.1 ns and a striped slot 5.6 ns against 3.3 ns for round 1's single SeqCst
  load, and 7.9 and 8.5 ns per thread with 16 readers of one location against 4.25 ns: the protocol
  adds 1.8 and 3.6 ns, above D.1's budget (1 ns L1-resident, 2 ns per thread at 16 readers), and the
  plain load itself costs 3.3 ns because the heap's accessors are not inlined across crates. In the
  image a `var` class-variable read costs 4.0 ns more (1.8 % on a loop doing nothing else), and
  sealed global reads are unchanged (16 M reads, 1304 against 1313 ms); the slice's first
  `read_binding` had added a call level and a second tag load to every sealed `pushGlobal` (+3.5
  ns), fixed before its commit. D.9 measures it again (WS-T2.3).
- `Class`'s `var` comment and the data-globals clause of the roadmap's M5–M6 row, which WS-C6.1 left
  to the slice, are updated.

For WS-A9.4: route the shared regions' tags to the same mode methods — `read_shared_slot_trusted`
and the byte and word routing test only `IMAGE_SHARED_TAG` today —; `Tx::lock` checks no grant for
`Location::Slot`, where a cell's lock checks its `STATE`, so §4.15.6's grants over shared regions
need that check (a `Granted` stripe reads as corrupt today); audit the plain bulk reads and extend
the `write_owned` refusal to shared regions. For WS-T2.3: the commit locks in redo order and
settles holds by age; it finds a stripe's self-collisions by a linear search and sorts them for
validation; the clock ticks (`fetch_add`) after locking and orecs release at `max(wv, v + 1)`,
every access SeqCst; a read's cost is dominated by the out-of-line heap accessors (`pointer_body`,
`tag`). For WS-X1.2: the encoder's region-0 field reads are transactional inside an attempt, so its
`Export::Retry` path is live; the projections still read plainly.

**Verification.** `scripts/check.sh` green on the slice and on its merge with `main` (84f46a6,
README only); 1082 SUnit tests, 1040 passing and 42 skipped, under each executor (base d28e043:
1074, 1031, 43) — nine new tests, round 1's refusal test removed, F-34.3-017's region-0 leg
(`ConformanceTransferTest >> testRegionZeroWritesRejectOwnedReferencesBeforeMutation`) unskipped,
and in Rust `global_at_sees_the_attempts_own_write_of_a_var_binding` and `tx_rows`' binding legs —;
1082, 1076 and 6 in the fault-injection build (base 1074, 1067, 7); the new and unskipped tests
under `MANYTALK_GC_STRESS` 7 (seeds 1..3) and 1 in debug builds of both executors, over parallel
seeds 1..200 and reference seeds 1..300; the release runs of `tx_stress`, `shared_cells`,
`tx_rows` and `tx_grants` 20 in a row, and of `transactions`, `executor` and `transaction_export`,
green; the `Plain` benchmark within noise (medians 3254 ms base and 3223 ms slice at load 3 to 8).
Still waiting for WS-A9.4: `ConformanceSharedRegionTest`'s five rows (F-34.3-224 to F-34.3-228),
F-34.3-017's shared-region leg and `tx_rows`' R-3.4.1-01.
At the merge (integrator), with `main` unmoved since the slice merged it: the merged tree is the
slice's verified `a3926b5`, verified again together with WS-A9.3's merge, which follows. No row
changes status.


## Implementation notes (WS-A9.3, 2026-10-21)

Slice WS-A9.3 builds F.3's mechanism for `TransactionLocal` grants. The grant API,
`Interpreter::establish_local_grant`, validates, reserves and accepts inside a world stop that
flushes every authority cache in the same round; the lease is held by the attempt
(`mt_ledger::Holder::Attempt`), recorded in `Attempt::local_grants` and returned at every end of
the attempt — the commit's step 1, before anything is locked (B.5), and the rollback of a retry, an
abort, a cancellation and a fatal end (B.6 step 2) —, each return waking its waiters under the lock
that removes the grant. The authority tables classify before they refuse: an access, a shared
access, an establishment or a structural operation that only other attempts' transaction-local
grants refuse answers `AccessFault::Coordinate(lease)` (`SharedVerdict::Coordinate`,
`GrantRefusal::local`, `Lent::Local`), an independent reason refusing first. A bytecode gets
`Denied::Wait(lease)` and parks under a `NativeKind::ReExecute` frame, which runs the safepoint and
executes the instruction again; a primitive, a borrow establishment, a registration and an
unregistration park through their `Resend` frame before any effect; `SharedStorage`'s `at:` and
`at:put:` queue in the storage's FIFO as local tickets under the baton rule; another attempt
retries and waits at its retry point (`RetryWait::Lease`). An external waiter flags the grant's
entry (`Grant::pending_external`) or makes the storage pending external (its queue's state,
mirrored in `PENDING_EXTERNAL`), and a conflicting transaction-local grant is then an internal
conflict of the establishing attempt, whose retry waits for the flag (`RetryWait::Pending`,
`RetryWait::Lease`). The diagnostics show such a wait as an `#access` edge to the granting
attempt's process. The slice amends A.4 and A.5 for the frame, the retry waits and the verdicts,
and F.3's "As built" list records what WS-A9.4 and M6 inherit.

Where the record left room (F.3's "As built" has the details):

- **The holder's own accesses** under its grant are not admitted — the lease is not added to its
  `AuthorityContext` —, so in M5 the holder meets its own grant as an ordinary suspension; the
  family's accesses are M6's. The grant API takes the issuer's context explicitly for the harness
  (M6's children pass `None`).
- **The older does not win** (F.3, B.9): an attempt meeting another's grant always retries, sets
  no flag, and the holder is never doomed; M6 orders families.
- **A region's flag ends with its grant entry**: between the return and the woken waiter's
  re-execution another attempt may establish a conflicting grant first, and the flag is not
  cleared when the last waiter cancels (conservative).
- **The waits** other than a storage's register in a queue per lease in `AccessQueues`, not the
  ledger's lease `waiters`; `mark_pending_external` lives in `grants/access_queues.rs`, not in
  WS-T2's `shared.rs`, which WS-T2.2 has since settled (R).
- A process its host steps outside the scheduler cannot wait for a cell (`AccessSuspended`) and
  parks its bytecodes and primitives with no slot to be woken in; a primitive's park cancelled at
  its `Resend` frame keeps its lease-queue entry until the return (a spurious wake); `unregister:`
  checks the transaction-local grants under the read lock before it unregisters, so a grant
  established in between surfaces as `BorrowConflict`; the failure encoder and the projections read
  a coordinated field as unreadable rather than waiting.
- New types: `Holder::Attempt` (ADR-018 B.2), `RetryWait::Lease` and `Pending`,
  `AccessExit::leave_lease`, `NativeKind::ReExecute` (`NativeKind` stays 48 bytes); notes in
  ADR-002, ADR-003 and ADR-018.

For WS-A9.4: the park serves bytecode accesses to shared regions' objects as they are
(`Denied::Wait`); the harness's region objects live in an owned region, so a transaction-local grant
over a shared region's objects is yours to add to `tx_grants` if J needs it; and `Tx::lock` checks
no grant for `Location::Slot` (WS-T2.2's notes). For M6: the holder's family accesses, the older
winning, and a region's flag that outlives the return until the woken waiter has re-executed.

**Verification.** `scripts/check.sh` green on the slice and on its merge with `main` (84f46a6,
README only); 1074 SUnit tests, 1031 passing and 43 skipped, under each executor, unchanged (the
slice's tests are Rust); the release runs of `tx_grants` (14 tests, 25 runs in a row), `tx_stress`
(11), `shared_cells` (9), `tx_rows` (2) and of `mt-interp`'s `transactions` (17, one ignored as
before), `executor` (35) and the new `local_grants` (4) green; each test checked against a source
edit removing its mechanism (the grant's record and the commit's return, the verdict, the local
tickets and the edge, the local exclusion and the return's wake, the cache flush at acceptance, the
three parks of a borrow, a registration and an unregistration, the `ReExecute` exit and the
ticket's leave, the revalidation, both fairness refusals and the waiting retry point, the
rollback's return, and in `local_grants` the `pc` reset); the holders stay alive after their
transaction, since a settlement's `return_all_of(pid)` would hide a missing commit or abort return;
the `Plain` benchmark within noise (medians 3299 ms base and 3323 ms slice, +0.7 %, at load 1.7 to
4.3, after the wait paths were marked cold).
At the merge (integrator), after WS-T2.2 (62cb82e; conflicts in `barrier.rs` — T2.2's `fault_of`
gains the `Denied::Wait` arm, answering `Coordinate` as the slice's closure did —, in the module
documentation of `mt-authority`, `exec.rs` and `transactions.rs`, and in `CHANGELOG.md`,
`docs/understand/architecture.md` and `docs/maintain/roadmap.md`, both sides kept): `scripts/check.sh` green; 1082 SUnit
tests, 1040 passing and 42 skipped, under each executor in release and in debug builds, and 1082,
1076 and 6 in the fault-injection build — WS-T2.2's counts, the slice adding only Rust tests —; the
stage-4 gate's 188 rows passing; the transaction, schema, safe-callable, shared-access, transfer,
example and shared-collection tests with `TransactionTest`, `TransactionLitmusTest`,
`TransactionFailureTest`, `SharedCellLitmusTest`, `AwaitAccessTest` and `HandOverTest` over 100
parallel seeds (259 tests, none failing) and the transaction, shared-access and transfer packages
with `TransactionTest` and `TransactionLitmusTest` over 100 reference seeds (132 tests, none
failing); the release runs of `transactions`, `executor`, `transaction_export`, `local_grants`,
`tx_stress`, `shared_cells`, `tx_rows` and `tx_grants` green. No row changes status; 33 of the 39
stage-5 rows pass, the six left waiting for WS-A9.4.

## Implementation notes (WS-A9.4, 2026-10-21)

Slice WS-A9.4 builds J, shared regions of ordinary objects. `SharedRegion create`
(`sharedRegionCreate`) passes the fault hook and `#sharedRegionCreateBeforeAcceptance`, creates a
region of `Domain::Shared` whose record names its manager (A.2 as amended) and answers A.2's
`SharedRegion`, made in the process's default domain; the gate refuses it inside a transaction.
`control` answers the manager its `RegionControl`, whose operations — and the whole-region
footprint, the grants and their inspection, `SharedRegion >> grants` reusing `regionGrants` — ask
`AuthorityTables::manages` where an owned region's ask for the owner. `allocateDuring:` selects the
region through `AllocationDomain select:during:` for any holder (J.2). The grant table answers
`Verdict::Shared { cached }`: cached while no grant covers the subdivision, decided per access
while one does — an exclusive grant admits its holder and delegates, a read-only one every read,
and every other access is `AccessSuspended`, a shared region's authority being present for everyone
(I.1). The barrier's dispatch answers `Admit::{Owned, Shared}`, probing `cache_sh` in its cold miss
path; the slot, byte and word accessors route a shared admission to the mode as region 0's
(`read_bytes` answers a `Cow`, a copy read unit by unit for shared storage), and a store is
validated with `Recipient::Shared` before the mode writes (J.4). Inside an attempt an allocation in
a selected shared region is the attempt's own (J.7), and a runtime store on the program's behalf
into another shared region's object is refused like a region-0 one (`REGION_ZERO_OWNED_STORE`,
reworded for all shared storage). A save refuses while a shared region lives (J.8).

Where the record left room:

- **J.6's round** is `Interpreter::install_in_round`: the installing process flushes, leads a world
  stop, installs under the tables' write lock — a retag rewrites headers through the stopped heap —,
  advances the shared epoch and flushes every process the scheduler holds
  (`flush_every_cache_in_round`), releases, flushes again. `install_borrows`, a plan's
  `install_requests` and the sequential regrant keep that order inline for shared regions; owned
  regions keep ADR-018 B.3's. A unit test fails for the install before the round, after it, the
  flush after the release and a round without the epoch's advance.
- **The shared epoch** (added): a worker that parks through a round inside an allocation's
  collection request (`Heap::lead`) or inside its own `stop_world` flushes no authority cache — only
  the executor's safepoint does — and its running process is not one the scheduler holds, so no
  flush of the round reaches it. The round advances `SharedTables::shared_epoch`, and the barrier's
  miss path and `resolve_object` empty a context's `cache_sh` when its `sh_epoch` is older
  (`AuthorityContext::sync_shared`): one atomic load and a compare, on the shared path only. The
  same gap is open for WS-A9.3's transaction-local grants (`establish_local_grant` flushes the
  parked processes inside its stop, with no epoch) and harmless for owned regions (ADR-018 B.3).
- **The commit's check** (D.5 step 1 for J.6): a stripe has no `Granted` state for `Tx::lock` to
  meet, so `commit_attempt` asks `shared_writes_admitted` for every buffered write of a shared
  region's object before the commit's allocation-free step, answering `Conflict::AuthorityChanged`;
  the retry meets the grant at the access (I.3). Kept outside `tm.rs`; no round falls between the
  check and the write-back, since no step contains one.
- **Allocation under a shared selection**: an exception and a value's construction storage go to
  the process's own domain (`Interpreter::instance_tag`, `instance_target` since slice WS-RG), and
  so do the children of a structured operation started while the region is selected
  (`children_default` ignores the selection).
- **`resolve_object`'s callers** (J.3's audit): `shallowCopy` copies a shared object slot by slot
  through the process's mode; the string builder reads a shared builder's slots through the mode,
  copies a shared buffer unit by unit and appends through `write_shared_byte_trusted`, a grown
  buffer allocated in the current selection (`BoundaryViolation` when the shared builder could not
  hold it); the text primitives' byte reads copy shared bytes unit by unit; value completion of
  construction storage in a shared region runs inside a world stop outside attempts (defensive:
  the kernel's protocols allocate construction storage in the home region under a shared
  selection, and `ValueObject >> shallowCopy` answers the receiver); the host's
  graph reads refuse a shared region's object (the primitive fails) and its byte arguments are
  copied through `Plain`; `arrayAsReadOnlyCopy` reads per slot; the failure encoder and the
  projections read every projected slot and byte through `Encoder::field`, `bytes_of` and
  `occupied`; `basicResize:` refuses a shared region's object and `transferUnitDefine` the region.
- `AccessMode::write_owned`, `write_owned_slot_trusted` and `write_owned_byte_trusted` take the
  tables, to tell a shared region's tag. That test (`SharedTables::is_shared_tag`), which the
  trusted accessors, the bulk primitives and an attempt's owned writes make without a context,
  consults a lock-free filter of the shared regions' tags (`tag mod 16384`, set under the write lock
  before any object carries the tag, never cleared) and takes the tables' read lock only for a tag
  the filter may hold, so a session's paths stay one load per check once shared regions live.
- **J.8** refuses when a shared region's record lives (`SharedTables::has_shared_regions`), in
  `manytalk build`, whether or not an object of it survives: regions never retire in M5.
- The park serves bytecode accesses to shared regions' objects unchanged; `mark_pending_external`
  stays where WS-A9.3 put it; no transaction-local grant over a shared region enters `tx_grants`
  (J.7 stages grants in attempts until M6).

For WS-X1.2: every projected slot and byte goes through `Encoder::field` and `bytes_of`, which
read shared locations in the process's mode already; owner-only storage stays a plain load there,
the one place to make it a read in the attempt's view. For WS-E6.2: `AuthorityTables::is_shared_region`
and `manager_of` tell the shared regions and their managers in the region table (no iterator was
added), `SharedRegion >> descriptor` names one, and `regionGrants` lists its ordinary grants. For
M6: a transaction-local grant over a shared region must be installed in a round with the epoch's
advance, and the commit's check answers a write it coordinates with as `AuthorityChanged`.

At the merge (integrator), with `main` unmoved since the slice's base (3fa0e4f; no conflicts):
`scripts/check.sh` green; 1106 SUnit tests, 1070 passing and 36 skipped, under each executor in
release and in debug builds, and 1106, all passing, in the fault-injection build under each
executor; `SharedRegionTest`, `ConformanceSharedRegionTest` and the litmus suites under
`MANYTALK_GC_STRESS=7` in debug builds of both executors (45 tests each, none failing); the
transaction, schema, safe-callable, shared-access, transfer, example and shared-collection tests
with `TransactionTest`, `TransactionLitmusTest`, `TransactionFailureTest`, `SharedCellLitmusTest`,
`AwaitAccessTest`, `HandOverTest` and `SharedRegionTest` over 100 parallel seeds (283 tests, none
failing) and the transaction, shared-access and transfer packages with the transaction and
shared-region suites over 100 reference seeds (159 tests, none failing); the release runs of
`transactions`, `executor`, `transaction_export`, `local_grants`, `tx_stress`, `shared_cells`,
`tx_rows` and `tx_grants` green; the stage-4 gate's 188 rows passing. Six rows become passing —
F-34.3-224 to F-34.3-228 and R-3.4.1-01 —, so **all 39 stage-5 rows pass** under both executors
(the stage-5 dry gate: 227 rows of stages 1 to 5); the 1000-seed gate (Q.6) waits for round 2's
last slices. Recorded for WS-D5's round 2: shared regions never retire in M5, so a long soak's
region table grows with every seed and the filter of shared tags fills.

## Implementation notes (WS-X1.2, 2026-10-21)

Slice WS-X1.2 proves and finishes L.3's reads in the attempt's view, which WS-A9.4's audit of
`resolve_object`'s callers had routed: every read of a shared location the failure export makes —
a field of a region-0 or shared region's exception or cause, a slot, 64-bit unit or table entry of
an object a projection describes — goes through `Encoder::field` or `Encoder::bytes_of`, which ask
`mt_authority::shares` and read through the process's mode built over `Process.attempt`
(`rt_shared_slot`, and `rt_shared_bytes`, both now answering the mode's `ModeFault` as the mode gave
it); owner-only storage is read plainly. **The mode at the export points**: the abort boundary
exports before the rollback with the record in place (`abort_crossing`), and a `FailureDescription
of:` inside an attempt runs in it — the attempt's view, its own redo first, every other read a
read-set entry, an extension revalidating the rest —; a settlement exports after
`end_attempt_at_settlement` (B.7) and ordinary execution has no record — `Plain`, the committed
values. **The retry**: a read that cannot be made consistent marks the export a retry
(`failure::refused`), after which the encoder reads and builds nothing (`Encoder::field` answers
`None`, `encode_one` stops before its next field and builds no description); `encode` answers
`Encoded::Retry`, `mt_tx::export` `Export::Retry`, the boundary retries through WS-T1.2's
transition, and the first attempt delivers nothing — no description, no minimal record — while the
next attempt's export delivers. The code-epoch comparison stays first (B.10). **References** read
out of a shared location, possibly out of the redo buffer, meet `Recipient::AbortBoundary`'s
verdicts like every other: one into the chunks violates a `#survivingReference` field — the delivery
descriptive, the field omitted (F-34.3-180's shape) — and is described by a projection; one from
before the attempt keeps its identity, and the shared slot it was read from shows its pre-attempt
value after the rollback, which drops the redo entry.

The projection sites (T1.4's eleven, resolved; `projection.rs`'s module documentation lists them):
through the mode for a region-0 or shared region's object and plainly for owner-only storage —
`declared_fields`, `encoded_elements`, `occupied`, the kernel layouts' `slot_of` (an
`OrderedCollection`'s `array`, `firstIndex` and `lastIndex`, a `Set`'s and a `Dictionary`'s `array`,
a `StringBuilder`'s `buffer`, `byteCount` and `characterCount`, a stream's `collection`, `position`
and `readLimit`), a dictionary's entries and its associations' `key` and `value`, a builder's and a
`ByteBuffer`'s bytes (`bytes_of`) —; untracked (C.9) — a class's `EXPORT_PROJECTION` and
`SUPERCLASS`, a projection's fields, limits and kernel kind, instance-variable names, headers and
completed values. The producer's authority check (`readable`) reads no location.

Where the record left room:

- **A hold that outlasted the wait budget** (D.6's `CellError::Locked`: only a holder whose thread
  the operating system starved for the whole budget, or a corrupt image; there is none since the
  amendment "A hold is waited for without a bound") retries the attempt inside
  one, like a failed extension, the retry point backing off before the next attempt reads again;
  outside an attempt, where nothing can retry, the field reads as unreadable — a violation that
  makes the delivery descriptive, or a projection's `#unreadable` —, where both were the fatal
  `VmError::Layout("slot read")` before. `Bounds` and `Corrupt` stay layout errors. The barrier's
  bytecode and primitive reads still answer `NoSuchSlot` for such a hold (WS-T2's and WS-A9's
  files).
- **The export stops at its first unkeepable read** — no further shared read, which would act on a
  view the attempt cannot keep (B.9), and no description built —, a refinement L.3 does not state.
- **`FailureDescription of:` inside an attempt** reads in the attempt's view too and its reads join
  the read set; L.3 speaks of the abort boundary, but the primitive is part of the attempt's
  execution, and WS-X1.1's `prim_encode` already retries the attempt on `Encoded::Retry`.
- **The producer's authority check** joins no read set (§16.7.2: authority is not snapshot data),
  and an object a grant coordinates or suspends is described `#unreadable` rather than waited for,
  as WS-A9.3 left it.
- **Region-0 and shared-region exceptions.** A region-0 exception exists only when the boot process
  allocates one (a class-side `initialize`: the fixture `TransactionRegionZeroFailure`). A shared
  region's exception object cannot be made by the corpus (J.2 as built: an exception allocated under
  a shared selection goes to the process's own domain) nor signalled (`begin_signal` refuses to
  store a `Context` into a shared region's object), so it reaches the encoder only through
  `FailureDescription of:` or as a cause; `transaction_export.rs` retags one into a region to cover
  `Encoder::field` over it.
- **Examples 16–19** read no projection and no shared location; they run unchanged, and their
  narratives need no sentence about projections.

For M6: a closed child's export reads in the child's view the same way, its `Process.attempt` being
the child's, and the witness validation L.3's validity bullet adds before the export finds the
export's reads in the read set already. The reservation armed by an export that then retries keeps
the retried attempt's tag and origin until the next export arms it again.

**Verification.** `scripts/check.sh` green; 1112 SUnit tests, 1076 passing and 36 skipped, under
each executor with identical per-test outcomes (base 7231293: 1106, 1070, 36), the six new tests the
only change, and 1112, all passing, in the fault-injection build under each executor (base 1106);
the new tests under `MANYTALK_GC_STRESS` 7 (seeds 1..3) and 1 in debug builds of both executors;
the new tests with `ExportProjectionTest`, `TransactionFailureTest`,
`ConformanceTransactionExportTest` (F-34.3-055 to F-34.3-057, F-34.3-180, F-34.3-181, F-34.3-187),
`ConformanceTransactionalCallableTest` (F-34.3-156) and the examples 16 to 19 over 100 parallel and
100 reference seeds, the scripted ones over reference seeds 1..300, and `Conformance-Exhaustion`,
`Example29` and `Conformance-Schemas` over 100 parallel seeds of the fault-injection build, no seed
failing; the release runs of `tx_stress`, `shared_cells`, `tx_rows`, `tx_grants`, `transactions`,
`executor`, `transaction_export` and `mt-facilities`' tests green. Each new test was checked against
a source edit removing its mechanism: the shared reads made plainly, or in `Plain`'s view inside an
attempt (every new test fails); a failed extension read as unreadable (the retry tests, SUnit and
Rust, and `refused`'s unit test); the boundary delivering instead of retrying (the scripted SUnit
retries and the executor-level ones); the early stop removed
(`the_export_reads_nothing_after_a_read_it_cannot_keep`); a hold beyond the wait budget unreadable
inside an attempt (`refused`'s unit test). No row changes status.

At the merge (integrator), with `main` unmoved since the slice's base (7231293; no conflicts), on
a machine loaded by WS-D5's stress runs (load average 12 to 23): `scripts/check.sh` green; 1112
SUnit tests, 1076 passing and 36 skipped, under each executor in release and in debug builds, and
1112, all passing, in the fault-injection build under each executor; `ExportProjectionTest`,
`TransactionFailureTest` and `ConformanceTransactionExportTest` under `MANYTALK_GC_STRESS=7` in
debug builds of both executors (34 tests, 4 skipped, none failing); the transaction, schema,
safe-callable, shared-access, transfer, example and shared-collection tests with the transaction,
litmus, shared-region and projection suites over 100 parallel seeds (302 tests, none failing) and
over 100 reference seeds (187 tests, none failing); the release runs of `transactions`,
`executor`, `transaction_export`, `local_grants`, `mt-facilities`' tests, `tx_stress`,
`shared_cells`, `tx_rows` and `tx_grants` green; the stage-4 gate's 188 rows and all 39 stage-5
rows passing. No row changes status. The reservation that a retried export leaves armed with the
retried attempt's tag and origin is harmless in M5 — every later export arms it again before a
delivery reads it — and is recorded for M6's nested boundaries.

## Implementation notes (WS-E6.2, 2026-10-21)

Slice WS-E6.2 builds J.9 and the rest of N's web-tool part in `corpus/Web-Tools`, `web/` and
`tools/browser_check.py`; it adds no primitive and changes no runtime file. The protocol's details
are ADR-008's notes "M5, shared regions in the region inspector": `lifecycle.regions` keeps a
`SharedRegion` an evaluation answers in the bound it shares with the owned regions, every region
gains `kind`, and a shared region answers `managed` — whether `control` answers the session's task
— with, for a managed region, its id, registrations and ordinary grants read through the
management capability (`control descriptor`, `control registeredFootprints`, `SharedRegion >>
grants`), and for a region the task only holds nothing beyond what any holder may know; no record
carries an attempt, a tentative allocation or a transaction-local grant, and region 0, having no
`SharedRegion`, is never kept (J.8). `diag.grants` reads a lease over a shared region as any other;
the Regions view groups owned and shared regions and says who may allocate, read and write.

What WS-A9.4 left sufficed: the session asks `control` itself, so neither `is_shared_region` nor
`manager_of` was needed. Left open for WS-A9, the view working without either: a lease record
(`leasesSnapshot`) names neither the region it covers nor whether it is shared, so `diag.grants`
cannot mark a shared region's lease; and a holder that does not manage a shared region cannot read
its id (`SharedRegion >> descriptor` goes through `control`), although a descriptor grants nothing
(§4.11.2). A shared region's live grant shows under `lifecycle.regions` only in principle, as an
owned region's does (ADR-008's M4 notes): only the manager lends, in its own tab's evaluation, during
which that session answers nothing, so `ToolSessionTest` reads the description from the lending
process and the browser check from inside the lending doit.

**Verification.** `scripts/check.sh` green; 1111 SUnit tests, 1075 passing and 36 skipped, under
each executor with identical per-test outcomes (base 7231293: 1106, 1070, 36): five new
`ToolSessionTest` tests and an owned region's `kind` asserted in one more; `ToolSessionTest` over
300 reference and 300 parallel seeds; the five under `MANYTALK_GC_STRESS=7` in debug builds of both
executors (20 seeds); `cargo test --release -p manytalk --test serve` with the shared regions on
two sockets; `tools/browser_check.py` single, `--two-tabs`, `--actor-cycle`, `--regions` (with its
shared leg) and `--attempts` against a throw-away server, every `ok` true. No row changes status.

At the merge (integrator), after WS-X1.2 (b8a7a33; conflicts in `CHANGELOG.md`, `docs/maintain/roadmap.md`
and these notes, both sides kept): `scripts/check.sh` green; 1117 SUnit tests, 1081 passing and
36 skipped, under each executor in release and in debug builds, and 1117, all passing, in the
fault-injection build under each executor; `ToolSessionTest` and the `Web-` packages over 100
parallel and 100 reference seeds (119 tests, none failing); `ToolSessionTest` under
`MANYTALK_GC_STRESS=7` in debug builds, 38 passing under the reference executor and, with
`--timeout 120`, under the parallel one — at its default of 10 s a test there timed out at load
16 to 26, and a timed-out test's process still running slowed the ones after it (10 timeouts and
one assertion over the processes listing); the transaction and shared-access soak over 20
parallel seeds (302 tests, none failing); `cargo test --release -p manytalk --test serve` green;
the stage-4 gate's 188 rows and all 39 stage-5 rows passing. No row changes status. The browser
checks were the slice's, against its base, and are run again at the gate. The server's exit with
a deadlock report that the slice observed once after `--actor-cycle` goes to fix slice WS-K4.

## Implementation notes (WS-D5 round 2, 2026-10-21)

WS-D5's round 2 (R, "Round 2") makes sure every stage-5 row is green under both executors, under
`MANYTALK_GC_STRESS` and over many seeds, ahead of the integrator's 1000-seed gate, on `main` at
7231293, where all 39 rows pass since WS-A9.4. It changes no runtime file and no test's
assertion: it reviews the plan's ambiguities against what the slices built, brings
docs/maintain/conformance.md's "Stage 5 plan" to its final form, and writes Q.6 as one command,
`scripts/stage5-gate.sh`, with `tools/tests/test_stage5_gate.py` checking its selections. Every
run below was made on the 16-core machine while two other streams built and tested on it (load 3
to 22).

**The rows.** The whole suite is 1106 tests, 1070 passing and 36 skipped (`needs feature
fault-injection`), under each executor with identical per-test outcomes, and all 1106 pass in the
fault-injection build under each executor. Q.6's steps 1, 2 and 4 as written, with step 3's soaks
over 100 seeds — the soak selection, 723 tests with the three suites added below, in 105 s under
15 workers with a peak resident size of 123 MB; the fault-injection build's 157 tests in 11 s;
the Rust rows with `MT_SOAK_SEEDS=100` — answer `stage gate 5 passed: all 227 row(s) passing` and
`soak gate passed` at `--require-mode reference,parallel --require-soak 100`, and `--stage 4` all
188 rows; nothing was ingested (the integrator records the statuses at the gate). The script ran
end to end at two seeds as a dry run.

**Stress.** The 208 tests of the stage-5 rows and of M5's runtime suites — the conformance
packages' stage-5 tests and F-34.3-017's two legs, the examples 16 to 19, `TransactionTest`,
`TransactionLitmusTest`, `SharedRegionTest`, `AwaitAccessTest`, `HandOverTest`'s attempt case,
`SharedCellLitmusTest`, and `TransactionFailureTest`, `SharedDictionaryTest` and `SharedQueueTest` —
pass under `MANYTALK_GC_STRESS=7` in debug builds of both executors (202 passing, the 6 injection
tests skipped; 264 s and 293 s) and under `MANYTALK_GC_STRESS=1` (the reference executor 1691 s;
the parallel one with 15 workers through `SharedDictionaryTest`'s first seven tests and with four
for the remaining Kernel suites, 118 tests in 1211 s with `--timeout 1200`: at stress 1 a world stop
at every allocation of 15 workers spent 10 732 s of system time in 1095 s); the fault-injection rows and
`TransactionFailureTest`'s injection tests (12) pass under both stresses in a debug
fault-injection build of each executor. Over reference seeds 1..300 the interleaving packages' 53
tests pass, and the 208 tests too; the fault-injection soak's 157 tests over 100 parallel seeds;
the exit tests `tx_stress` (26), `shared_cells` (17) and `tx_grants` (14) 20 release runs in 20;
the Rust rows in release over 100 soak seeds. Beyond the brief, to find what a 1000-seed gate would
meet first: the 208 tests over 1000 parallel seeds (489 s) and the stage-5 injection tests with
`TransactionFailureTest`'s over 1000 parallel seeds of the fault-injection build (12 tests, 11 s).

**Failures and flakes.** No stage-5 test and no test of M5's suites failed or timed out at any seed,
in either executor or build, so the round has no harness fix and no runtime report. One test
outside them failed once, only under load: in `scripts/check.sh` on the merged tree (below), at a
load of 30 to 57, `mt-interp`'s executor test
`invocations_run_on_their_drivers_worker_and_leave_nothing_behind` (WS-A7's slice A7.3) asserted
"every driver retired" with one driver left. A driver retires on its next step that finds nothing
ready (ADR-018 G.1, `Scheduler::retire_driver`); the owner of the last collection can have its
result before a worker steps the operation's last driver once more, and the test asserts
`driver_count() == 0` at once — a worker the system deschedules in between leaves the count at 1.
It passed 20 runs alone, 10 runs of the whole `executor` binary and 20 copies run four at a time
(load 36), and `scripts/check.sh` passed when run again. Reported for its stream, not weakened:
waiting for the count with the test's deadline, as `int_until` waits for the result, makes the
assertion exact.

**The selection.** Q.6 step 3's filters select every package that holds a stage-5 test
(`Conformance-`, `Examples-ProgrammingModel`) and every Q.4 suite. Three M5 suites were missing
and are added to the soak: `TransactionFailureTest` (X1's runtime suite, which WS-X1.2 extends with
retries from a projection's read and surviving references), `SharedDictionaryTest` and
`SharedQueueTest` (WS-C6.1's compound updates as transactions, with writers in parallel). The
fault-injection soak adds `TransactionFailureTest` and M4's `TaskScopeTest`,
`ParallelCollectionTest` and `StructuredPlanTest`, whose injection tests (3, 3, 3 and 2) no stage's
soak ran in the fault-injection build. Q.6 step 3 should read so; the script carries it, and
`tools/tests/test_stage5_gate.py` fails when a row's test of stages 1 to 5, a Q.4 suite or a class
with an injection test falls outside the selections.

**The soak's growth** (WS-A9.4's note). Every `SharedRegion create` keeps a region record, its
root tag and its `RegionControl` for the session: the shared-region tests create 32 regions per
seed (17 in `SharedRegionTest`, 5 in `ConformanceSharedRegionTest`, 9 litmus legs and
F-34.3-017's leg), so a 1000-seed soak holds about 32 000, and the lock-free filter of shared tags
(16 384 bits) is then mostly set. Measured with the release build, 15 workers: the shared-region
tests (30) take 2.5 s over 100 seeds (peak 70 MB), 7.8 s over 300 (74 MB) and 25.7 s over 1000
(80 MB) — linear in the seeds, about 330 bytes resident per region. What the filter costs falls on
the tests that run after them (the soak runs test by test in name order, so the Kernel suites
from `SharedRegionTest` on run with it mostly set): `TransactionTest` over 1000 seeds took 254 s and
258 s alone and 270 s and 273 s after the shared-region tests' 1000 seeds (their own 26 s taken
off; two pairs, in both orders) — 5 to 7 % more wall time and 30 to 50 s more system time, the
tables' read lock that `is_shared_tag` takes for a tag the filter may hold. Only the Kernel suites
after `SharedRegionTest` pay it, so the soak pays a few per cent, and its memory grows by the
regions' few megabytes over the 123 MB it peaks at over 100 seeds. The gate needs nothing for
it — no batches of seeds. For WS-A9: a
long-lived session (a server whose application creates a shared region per request) keeps every
region and loses the filter's fast path for good; retiring a shared region once nothing refers to
its control or its objects, or a filter that is rebuilt as regions retire, would bound both.

**The ambiguities.** Each of the plan's 25 entries now says "Settled" or "Open". Twenty are
settled, each stating the stance the code takes and the slices' notes that say so — among them
F-34.3-009's delivery point (WS-T1.2: a hold of the boundary frame is no cancellation point, the
request delivered at `#atomicRetrying`), the tasks that write back the cell they read (D.5),
F-34.3-010's `CannotReturn` leg (`mt-interp`'s
`a_return_through_an_activation_the_abort_discarded_is_cannot_return`), F-34.3-180's collection
assertion (B.7's session-wide debug assertion), F-34.3-198's export without revalidation
(WS-X1.1), I.1's rule as WS-A9.1 reads it and R-3.4.1-01 completed by WS-A9.4. Five stay open:
F-34.3-090's leg over a transaction-local grant, F-34.3-181's child-abort leg and the settlement of
children under exhaustion (F-34.3-184, X-27.6.10-03) wait for M6's closed children; F-34.3-187's
declaration route for an exception class waits for M7's code-modification protocol. No test skips
with a slice's name (`grep -rn "needs WS-" corpus crates` finds nothing); the only skips are the
injection tests' `needs feature fault-injection` in a build without the feature.

**The gate script.** `scripts/stage5-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build]`
(default 1000 seeds, `build/stage5-gate`): the release binaries, a fresh image passed to every run
with `--image`, Q.6's steps with the selections above, each under a wall-clock limit in a process
group of its own that is stopped whole when the limit passes (exit 124), each step's log, wall time
and peak resident size; the exit tests, the interleaving rows over reference seeds 1..300 and the
plan and matrix checks run before step 4, and the stage-5 ingestion — after stage 4's count as a
dry run — writes the matrix only when every step before it passed. The Rust test binaries keep
about 4 GB resident per test running, whatever the seeds (the rows 12.6 GB, the exit tests 61 GB at
their peak), which the machine must have free.

**After merging `main` at b8a7a33 (WS-X1.2).** The whole suite is 1112 tests, 1076 passing and 36
skipped, under each executor with identical per-test outcomes, and all 1112 pass in the
fault-injection build under each executor; `scripts/stage5-gate.sh --seeds 100 --dry-run` passed
every step — the soak 729 tests in 111 s (peak 139 MB), the fault-injection soak 163 in 11 s, the
Rust rows, the exit tests, the interleavings — with `stage gate 5 passed: all 227 row(s) passing`,
the soak gate and stage 4's 188 rows; `scripts/check.sh` is green; the 227 stage-5 and M5-suite
tests with `ExportProjectionTest` pass under `MANYTALK_GC_STRESS=7` with the reference executor
(220 passing, 7 injection tests skipped), `ExportProjectionTest` and `TransactionFailureTest` with
their injection tests under it with the parallel one in the fault-injection build (28), the 57
export, abort-boundary, safe-callable, exhaustion and example tests under `MANYTALK_GC_STRESS=1`
with the reference one in that build and over 1000 parallel seeds of it; the exit tests 20 release
runs in 20. `ExportProjectionTest` is in both soaks' selections, as Q.6 had it.

**For the integrator.** Q.6 step 3 as amended above; the gate is `scripts/stage5-gate.sh --seeds
1000`, about 35 minutes on a quiet machine by these runs' rates — the soak about 18 (105 to 111 s
per 100 seeds), the Rust rows' soak in the debug build about 11, the fault-injection soak 2.

At the merge (integrator), after WS-E6.2 (deee47c; conflicts in `CHANGELOG.md`,
`docs/maintain/roadmap.md` and these notes, both sides kept): Q.6 amended as the round asks (step 3's
selections and the gate as one command); `scripts/check.sh` green, with `test_stage5_gate.py`;
1117 SUnit tests, 1081 passing and 36 skipped, under each executor; `scripts/stage5-gate.sh
--seeds 10 --dry-run` passing every step on the merged tree in under two minutes — the soak's
729 tests and the fault-injection soak's 163 over 10 parallel seeds, the interleaving packages'
53 over reference seeds 1..300, the exit tests, the plans, and the stage-4 (188) and stage-5 (227)
gates. No row changes status. The load-only failure of the executor test that the round reported
goes to fix slice WS-K4 with the server's deadlock exit; the shared regions' growth over a
1000-seed soak needs no batching, and retiring unreachable shared regions (or a filter that can
be rebuilt) is left for WS-A9 after M5.

## Implementation notes (WS-T2.3, 2026-10-21)

The slice ran in two phases: the code beside round 2's other streams (phase 1, acef0e3 on
3fa0e4f), then the measurements on a quiet machine after every other stream had merged (phase 2,
9594616, after merging `main` at 78b3f1b first, 3cdf944).

- **The switch** (D.8). A writing commit's clock is a type parameter of `tm::Tx::commit_with`:
  `tm::Tick`, D.8's default (`wv := GVC.fetch_add(1) + 1`), or `tm::NoTick` (no tick: the orecs are
  released above the clock read after the write-back, as an ordinary write releases its cell).
  `Tx::commit` commits under `tm::DefaultClock`, which is `NoTick` only with `mt-authority`'s
  feature `commit-no-tick` (`mt-conformance` forwards it). Monomorphised, the default path is the
  code before the slice. The rule kept `Tick`, so nothing changes in behaviour.
- **The benches**, std only, `harness = false`, never run by `cargo test` or `scripts/check.sh`
  (which compile them): `commit_clock` (D.8), `tm_costs` (D.9's per-access costs, the readers and
  the false-sharing probe), `tx_costs` (the image's loops through `manytalk run --eval`, against
  a release build of e4b4bfb). `crates/mt-conformance/benches/RESULTS.md` has the tables, the
  machine, the CPU usage around each run and the commands; docs/maintain/development.md the commands.

**Departures from D.8 and D.9**, all in the measurement, none in the protocol:

1. The bench follows the spike's workload: retries use fresh locations with no backoff, and the
   logs are reused across transactions. The rule is evaluated on cells with ages drawn in blocks,
   so that the clock is measured alone. Stripes, a per-attempt id draw and a 1 M-location mix were
   added.
2. Quiet means total CPU usage under 5 %, the administrator's definition, given during phase 2. The
   first three `commit_clock` runs were bracketed by the load average and `ps` instead. macOS's
   `mediaanalysisd` held about 3.3 cores from 12:50 to 13:18, and the sections it overlapped were
   repeated. Two measurements stayed marked through four runs each and are reported as marked:
   the image-level detection loops and thin LTO's transactional costs. Their runs agree with each
   other.
3. The entry checkpoint and the mode switch are measured together, as one empty transaction; the
   replay cost per entry comes from a retry's rollback.
4. Recovery is measured in-process through `Interpreter::retry_attempt` rather than by a scripted
   conflict (`ExecSession::spawn` added to `tm_support`).
5. A failure's size is its bounded sequence's element count; the discard is folded into the
   abort; the reserved path is measured with a governor armed that never fires.
6. The false-sharing probe uses Rust threads doing `plain_write`, not Smalltalk processes.
7. The `Plain` loop is reconstructed from M5.0's description and committed in `tx_costs.rs`.

**Verification** (the slice, on the merged tree): `scripts/check.sh` green; 1117 SUnit tests,
1081 passing and 36 skipped, under each executor in the release and the debug build, with
identical per-test outcomes; all 1117 in the fault-injection build under each; under `Tick` 20
runs in a row of `tx_stress` (26 tests), `shared_cells` (18), `tx_rows` (3), `tx_grants` (14) and
`mt-authority` (127); under `NoTick` one run of the same and of `mt-interp`'s transaction tests.

At the merge (integrator, 2026-10-21): merged onto `main` 78b3f1b, which the slice had merged
before measuring, without conflicts. The integrator recorded D.8's and D.9's Evidence above and
open question 4 in ADR-006. The merged tree: `scripts/check.sh` green; 1117 SUnit tests, 1081
passing and 36 skipped, under each executor in the release and the debug build, and all 1117 in
the fault-injection build under each; in release, `tx_stress` (26 tests), `shared_cells` (18),
`tx_rows` (3), `tx_grants` (14) and `mt-authority` (127) green; the stage-5 plan and the matrix
agree with the corpus. No row changes status. Thin LTO stays an administrator's decision for M5's
close.

## Verification at M5's close (integrator, 2026-10-21)

Main cd3eea2, on a quiet 16-core Apple Silicon machine (total CPU usage under 5 % before each
run). It holds the merges of:
- slice M5.0;
- round 1: WS-T1.1, WS-T2.1, WS-A9.1 and WS-A9.2, WS-D5's round 1, WS-T1.2, WS-X1.1, WS-A9.2b,
  WS-T1.3, WS-E6.1, WS-C6.1 and WS-T1.4;
- round 2: WS-T2.2, WS-A9.3, WS-A9.4, WS-X1.2, WS-E6.2 and WS-D5's round 2;
- fix slice WS-K4 (ADR-011 "Fix notes (WS-K4, M5)") and WS-T2.3.

M5's exit (Q.6) is met:
- **The gate.** `scripts/stage5-gate.sh --seeds 1000` passed every step in 38 minutes:
  - the reference runs, 1117 tests (1081 passing, the 36 fault-injection tests skipped) and the
    fault-injection rows' 23;
  - the Rust rows;
  - the soak, 729 tests over 1000 parallel seeds in 1459 s (302 MB peak), with the 5 Rust rows'
    soak in 645 s;
  - the fault-injection soak, 163 tests over 1000 seeds in 101 s;
  - the exit tests in release (58 GB peak);
  - the interleaving packages, 53 tests over reference seeds 1..300.

  All 227 rows of stages 1 to 5 passed, every test over 1000 seeds, with stage 4's 188 checked
  first and the stage plans and the matrix agreeing with the corpus. The ingest changed no row:
  every row has passed since WS-A9.4's merge.
- **The suite under the parallel executor.** `manytalk test --parallel --timeout 120` gives the
  counts of `manytalk test`: 1117 tests, 1081 passing, 36 skipped. All 1117 pass in the
  fault-injection build under each executor, and `scripts/check.sh` is green.
- **The browser checks**, against a server of their own on a throw-away port: single,
  `--two-tabs` (the second tab answered in 5 ms while the first evaluated for 3.6 s),
  `--actor-cycle` (the server answering requests after it, nothing on standard error),
  `--regions` and `--attempts`. Every `ok` was true and no browser problems occurred.
- **D.1's, D.8's and D.9's measurements** are in Evidence: the inline orec of `var` bindings and
  stripes for the rest (D.1), one `GVC` ticked by writing commits (D.8), and §34.4's costs of
  transactions (D.9), which M7's baseline takes over.

The administrator's questions at the close; defaults apply until they are decided:

1. **This record's acceptance**: as built, with the departures in its implementation notes and
   the amendments made at the merges (default), as for ADR-017 and ADR-018. *Decided 2026-10-21:
   accepted as built (D34).*
2. **Thin LTO** (Evidence, D.9 "Inlining"). Adopt a thin-LTO release profile now, or keep the
   profile and let M7's §34.4 baseline first try `#[inline]` on the few heap accessors the reads
   cross crates for (default). Thin LTO lengthens every release build, and most of its read gain
   is those accessors. *Decided 2026-10-21: the default; M7 measures both (D34).* *Measured by
   slice WS-P1.2 (2026-10-27; ADR-021 E.4 c): `#[inline]` recovers 109 % of thin LTO's gain on
   the shared-read rows — adopted; thin LTO not (Evidence, "Inlining").*
3. **The reference executor's clear of a moot wake** (ADR-011 "Fix notes (WS-K4, M5)",
   question 1 for the administrator). Leave `wake_pending` set for a wake from the blocking-service
   pool, as parallel mode does (recommended; a small slice), or keep the clear (the default until
   decided). *Decided 2026-10-21: the recommendation, built as fix slice WS-K5 before M6 (D34).*
4. **The five ambiguities WS-D5's round 2 left open** for M6 and M7 (docs/maintain/conformance.md, stage 5's
   "Rows ambiguous or only partly testable as written"): M6 and M7 take them up (D34).

Follow-ups recorded in the notes, none needed for stage 5:
- Shared regions never retire (WS-A9.4); WS-A9 takes it up after M5, retiring unreachable shared
  regions or rebuilding the filter (WS-D5's round 2).
- Lease records name neither their region nor whether it is shared, and a holder that does not
  manage a shared region cannot read its id (WS-E6.2).
- A retried export leaves the reservation armed with a stale tag and origin until the next export
  re-arms it (WS-X1.2; M6).
- The shared epoch's flush is still missing at `establish_local_grant` (WS-A9.4; M6).

## Amendment (ADR-020: closed children over the attempt record, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record:

- **B.3**: the record's new fields (ADR-020 A.2). **B.5** step 1 is built (C.6). **B.6**'s triggers
  gain the doom (E.3), and its retry performs the root's `wait` (A.2). **B.6 and B.7**: a rollback
  that drops open layers restores no reservation (F.5), and one that is not the cancellation's own
  re-arms a request a join of the attempt consumed (E.5). **B.8**: a process attaches its record's
  labels in order (B.2), and a member detaches them before its hand-in (B.4). **B.11** is resolved
  by B.2–B.5, with one departure: a layer and a member get boundary frames of their own instead of
  the `AtomicBoundary` phases.
- **C.2**: ownership becomes two predicates over the record's labels — any label bypasses the TM,
  only the innermost skips the undo entry —, quota charges coalesce per layer, and the undo filter
  is cleared at every layer's entry and exit (B.2). **C.2 and J.7**: an attempt's allocations are
  owner-only for the record whose label they carry; a family's writes to an object of the parent's
  labels stay in the delta and are applied in place at the fold, and a relabel bumps the worker's
  stamp (C.6, A.5).
- **D.3**: the read path through the family's view, the candidate's datum and every member's
  verdict entries (C.3, D.3); **F.3**'s `ReExecute` frame gains the turn's wait (J.3); **D.5** is
  unchanged, its read-only shortcut sound after a fold (C.6). **D.6**: from M6 a transaction-local
  grant marks no orec `Granted` (I.3).
- **F.3**: verdicts know the family (I.1); a meeting transaction never dooms the holder, an older
  waiting transaction constrains a younger one's reacquisition, and a regrant waits out an ordinary
  waiter's count; a region's pending count outlives the return and is released by the re-executed
  access (I.5); the shared epoch at `establish_local_grant` (I.7). **G** is superseded for
  collections and reductions (H.1, H.7). **H.1**: the class `Staged` is retired once
  `leaseTemporaryFootprints` lifts (O). **H.3**: a member's transaction-local lease returns
  deferred (H.7). **H.4**: a child's registrations join its parent's in logical order (L.2).
- **L.2** step 3 is built (D, E.3). **L.3**: the witness validation precedes the use of a member's
  description (F.2). **A.6 and L.7**: a reservation per layer, kept in its `Layer` and passed to
  `deliver_reserved` by its boundary — `reserve_failure` answers the reservation, `reconstruct`
  takes the one it spends, `Process.reserved_failure` stays the outer boundary's —, armed at
  delivery, `descriptive` taking the origin from the `Export` (F.5). **L.8**: the child legs (R.3).
  **M**: the roots gain the families, the layers, the witness logs and the root's wait. **N**:
  N.1's fields. **P**: P's names.

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* the record's fields of A.2 (`layers`, `member`, `operation`, `root`, `witness`,
`nested_spare`, `accepted_request`, `deferred_returns`; `LayerMarks` with `after_commit`, `grants`
and `quota`), traced as M asks; `ReExecute { wait: ReExecuteWait }`; `RetryWait::Pending { key }`
over `PendingKey`; `tm`'s `RedoBuffer::mark` and `revalidate` built, `truncate_to`, `fold_above`,
`put_layered`, `Tx::with_view` and `witness_holds` declared for WS-T4, `Conflict::Doomed`; the
hooks' A.6 signatures — `reserve_failure` answers its reservation, which `atomicRun`'s entry keeps
in `Process.reserved_failure` as before, and `reconstruct` takes the one it spends, its caller
clearing the field when it was spent —; and, built, the chunk list per label, the relabel stamp and
the nested first chunk (A.5). C.2's two predicates and the quota coalescing are WS-T3.1's, which
opens the first layer.

*Built in slice WS-A10.1 (2026-10-22; ADR-020 "Implementation notes (WS-A10.1)"):* **F.3**'s "as
built" changes in four places. First, a grant's class carries its transaction's age and a context
its transaction's family, so the harness's holder, its lease absent from its context, meets its
own grant with the family's `OwnershipError` instead of an ordinary suspension. **I.1**'s rule is
unchanged: `AccessSuspended` stays the class of authority an ordinary grant suspends. Second, the
region flag and the storage's queue state are replaced as the fairness by the pending count per
footprint, which outlives the return and is released by the re-executed access; `PENDING_EXTERNAL`
mirrors a storage's ordinary registrations. Third, an attempt that meets another transaction's
grant still retries and never dooms the holder, but registers with its age and so holds back
younger transactions' establishments; it is released when its transaction ends. Fourth,
`establish_local_grant` advances the shared epoch over a shared region's footprint. **D.6**: a
transaction-local exclusive grant over a storage marks no orec `Granted`. **D.3**: a closed child's
record records its verdict entries, which only the harness's member records exercise until
WS-F4.1.

*Built in slice WS-X2.1 (2026-10-22; ADR-020 "Implementation notes (WS-X2.1)"):* **L.7**'s
reservation is **armed at its delivery**, not at the export. `TxHooks::export` answers the tag and
the origin in its `Export` (`mt_interp::Arming`) and writes nothing into `Process.reserved_failure`;
the boundary frame keeps them on its operand stack across a hold at `#atomicRolledBack`, and
`deliver_reserved` writes `TAG`, `MESSAGE_TEXT`, `ORIGIN`, `REASON` and `MINIMAL` together, with
`DESCRIPTION`, `SIGNAL_CONTEXT` and `CAUSE` nil, allocation-free. The record the outer boundary
delivers has the same fields and values as before for every export; what changes is that an export
that retries leaves the reservation as the entry allocated it — WS-X1.2's notes recorded that it
kept the retried attempt's tag and origin until the next export armed it again —, and that ADR-020
F.6's outer exhaustion, which exports nothing, delivers it with the tag and message text
`#ResourceExhausted`, the origin `#error`, the reason `#applicationExhaustion` and its packed record,
where it carried whatever an earlier export had armed. `descriptive` takes the origin from the
`Export`. **L.3**: an export's read that cannot join the read set (`Conflict::Exhausted`) answers
`Export::Exhausted`, F.6's path, instead of a retry. **L.1**'s refusal of `outer` and `pass` below
the boundary applies at the innermost open abort boundary, an `atomicNested:` layer's included
(ADR-020 G.4; §20.14).

## Amendment (ADR-021: D.9 in the baseline, K.1 as the `WriteOnce` facility, K.2, inlining, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: D.9's measurements are taken over by the §34.4 baseline
(ADR-021 E.1: `tx_costs`, `tm_costs` and `commit_clock` rerun as M5's part beside `family_costs`,
`sched_costs` and `gc_costs`, under E.2's method; D34); K.1's rules for `once` bindings are realised
by the **`WriteOnce` facility** (ADR-021 F.1; D37 question 4) rather than by the binding itself —
the unbound marker a private region-0 object, the rule evaluated in the reading process inside the
attempt when there is one, one compare-and-swap, a first store inside a transaction published with
the transaction — while K.1's untracked acquire load of a bound binding is deferred as an
optimisation (`writeOnceValue`), a bound read costing one shared read; K.2's `SharedCache` is built
as F.2 (WS-C8.1) with the deferred fill; the inlining question of the Evidence ("Inlining", D34) is
decided by E.4 (c)'s rule — `#[inline]` on the heap accessors against thin LTO, the release profile
written out in `Cargo.toml` (P1.2; D37 question 5).

*Declared in slice M7.0 (2026-10-23):* nothing of the protocol changed; `collectionStats` and
`tagBudget` are always-failing placeholders (`corpus/PRIMITIVES.md`), built by WS-A11.1.

*Built in slice WS-C8.1 (2026-10-24; ADR-021 "Implementation notes of slice C8.1"):* K.1's rules
in the `WriteOnce` facility (`corpus/Kernel-Shared/WriteOnce.class.st`) — the unbound cell read
transactionally inside an attempt, the rule evaluated in the reading process inside the attempt
(its effects the attempt's: a discarded attempt's rule effects are rolled back, which
`WriteOnceTest` shows), the first store one `Transaction atomic:` of read-check-store, a store into
a cell read as bound `ImmutableError` inside the attempt, a transaction whose first store lost
retrying and re-reading the winner (`testATransactionWhoseFirstStoreLostRetriesAndReadsTheWinner`);
the untracked acquire load of a bound cell deferred, a bound read being one shared read (a read-set
entry inside an attempt). K.2 in `SharedCache` (`SharedCache.class.st`): a lookup inside an attempt
a transactional read of its bucket, a fill deferred in the facade's `pending` map — owned state,
rolled back by a retry or an abort — consulted by the attempt's later lookups and published after
the outer commit through `Transaction afterCommit:` as an ordinary fill, only if the attempt still
holds it (a `removeKey:` or `flush` in the attempt drops it); the admissibility of a deferred key
and value assessed inside the attempt (`boundaryAssessmentFor:mode:`), so no commit is followed by
a failed fill. A read-only attempt commits at its read version without validating (D.5), so only a
writing attempt is retried by a conflicting write — `SharedCacheTest`'s retried-fill test writes a
cell for that reason.

*Decided by slice WS-P1.2 (2026-10-27; ADR-021 "Implementation notes of slice P1.2"):* the
inlining question by E.4 (c)'s rule — `#[inline]` on the heap accessors a shared read crosses
crates for recovers 109 % of a thin-LTO build's gain on `tm_costs`' shared-read rows, so it is
built (`mt-heap`'s `SharedHeap` field reads and `Space::shape_at`, `mt-core`'s header helpers) and
the release profile, written out in `Cargo.toml`, keeps `lto = false` (Evidence, "Inlining").

## Amendment (ADR-022: `AttemptKind`, two more modes, `L0Class`, N.2's checkpoints, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: `Attempt` gains `kind: AttemptKind {
Transaction, Level0 }`; the `Mode` trait gains two implementations; `TxClass` is unchanged, with
`L0Class::of` beside it; no Level 0 attempt exists inside a transaction (C.9); the checkpoints of P
gain N.2's seven.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* `AttemptKind` (every
constructor `Transaction`); `transactions::Level0` and `transactions::Speculative`, skeletons with
`Plain`'s access, `IN_ATTEMPT` false and true; `L0Class` with `PrimitiveEntry::fun_speculative`
(`None` on every row); N.2's seven names in `mt_interp::level0::CHECKPOINTS` and in
`tools/stage_plan.py`'s stage-7 vocabulary, arrived at by nothing.

## Amendment (ADR-023: weak slots in attempts, the policy's attempt rule, 2026-10-30)

ADR-023 (weak references in M8, Proposed; the administrator's decisions D47), built for weak slots
by slice WS-W2.1, amends C.2 and adds a rule to M's roots. **A weak slot is an owned slot** for C.2:
written inside an attempt into an object older than the attempt, it is undo-logged as any owned
slot, the log — a root — holding the old referent, so an abort or a retry restores it; written into
the attempt's own allocation it is written in place; a weak object of region 0 or a shared region is
read and written through the mode as every shared location is, and is never cleared (ADR-023 C.2).
**The policy's attempt rule** (C.3 a): owner-only reads are not validated, so a clear between two
reads of one weak slot within an attempt would show it a state no serialization explains (§16.3);
a collection therefore holds strongly every weak object of the regions whose owning domain is
inside a transaction attempt at its stop — a process's own regions, and its actor's when it runs a
turn —, the owners reported by the processes themselves as the collection traces them (a process
whose attempt id is set; a closed-child family's members and the parent waiting in its join are
such processes). An attempt's own allocations are therefore never cleared under it, and a weak
slot never exposes a discarded allocation: the undo log restores the slot, and a reference into a
discarded chunk is cleared, weak or strong (rows `R-28.4-01` and `R-28.4-02`,
`Conformance-Execution.WeakReferencesTest`). Between two attempts, at the retry point, the
transaction has no attempt and its regions are private again: the next attempt reads afresh.

## Amendment (ADR-028: `Level0Chain`, a fifth mode, the release, R.2's checkpoints, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: `AttemptKind` gains
`Level0Chain`, the record of a process's chain of segments under `--level0=broad`, held in
`Process.attempt` with `txn` `None` (ADR-028 B.2); the `Mode` trait gains a fifth implementation,
the `Level0Chain` mode, and the constant `CHAIN` (B.5); C.3's "the running frame is the attempt's
own" does not hold for a chain, whose issuing frame is older, so a store into a materialised frame's
temporary stays a barrier (C.1); J.7's owner-only shortcut for the record's own allocations applies
in a chain to the innermost layer's label only (C.2); `mt-authority::tm` gains `Tx::release_level0`
beside `commit_with` (D.3: no tick, always validating the reads made after the chain's first
buffered write, ordinary versions); the undo log and the layers serve a nontransactional chain, one
layer per segment; the checkpoints of P gain R.2's three. `TxClass` is unchanged.

*Declared in slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):*
`AttemptKind::Level0Chain`, of which no record is made; `Mode::CHAIN`, false on `Plain`,
`InAttempt`, `Level0` and `Speculative`; the three checkpoint names `#level0Validated`,
`#level0Published` and `#level0Recovered`. The mode and `Tx::release_level0` are slice WS-L2.1's.

## Note (ADR-034 slice WS-RC1: labelled objects slide within their chunks, 2026-11-18)

A sliding compaction (ADR-034 A.7; `--gc-compact always`) slides labelled objects like any other,
within their chunk: a slide keeps address order and a chunk's objects lie back to back, so each
chunk's survivors stay one run with its label; the chunk table is rebuilt from the old one, each
chunk's live words becoming [new(start), new(top)), empty and discarded chunks dropped and
neighbours of one label merged, so a label's ranges are at most as many as before and its tails are
gone. B.3's attempt record, whose `chunks` the collector keeps current (C.2), needs nothing more:
`Attempt::owns` reads its ranges again when the attempt stamp changes, a collection among the
causes. A discarded chunk's objects are never marked and a reference to one is cleared, as the copy
clears it.

## Note (ADR-T01 H2, slice tessera-hood-tx-float: the write set read from the logs, 2026-11-24)

`Transaction class >> writtenObjects` (primitive `transactionWrittenObjects`, process state,
transactional; ADR-T01 F row H2, TESSERA's decision T11) reads B.3's record and changes
nothing of this design: the distinct targets of the undo log (C.2, C.3) in logging order, then
those of the redo buffer (D.4) in buffering order, each object once (`Attempt::written_objects`).
It leaves out every object of tag 0 — an older frame's `Context` (C.3: a store into an outer
temporary is no object write), a `SharedStorage`'s storage object (§4.14.1: no application-visible
backing reference; a `Granted` cell's undo entry or a cell's redo entry is therefore never
listed), a class object of a class-side `var` slot (D.7) —, every `var` binding (D.1) and every
object the attempt allocated (`Attempt::owns`; C.2's range check, which covers the open layers'
labels, so a layer's logged store into the attempt's own object stays out). It is read only while
`Process.txn` is set and the record's kind is a transaction's, so broader Level 0's chain
(ADR-028 B.2) is never read as a transaction. No barrier, mode or hot path changes; the logs keep
what they kept for rollback.

## Amendment (slice WS-J3a: the open chunk kept across a detach, the test's hint, 2026-12-05)

B.8 left "carrying the open chunk in the record across resumptions" to the measurement (D.9; open
question 13). ADR-036's WS-J0A put 19.7 of the 20.7 points of an attempt's own cost on `Plain` in
`Attempt::owns`, and slice WS-J3a's counts found why (ADR-036's notes of slice WS-J3a): under the
reference executor a run is one quantum, every run's end detached the attempt and the next run
attached it again without its open chunk, so nearly every allocation of the attempt opened a fresh
chunk of `ATTEMPT_CHUNK_WORDS` — 4 546 chunks for 4 551 allocations of 155 000 words in 100 000
iterations of the row, 97 % of the label's chunk words unused — and the record scanned about 1 030
ranges at every test and rebuilt as many at every refresh. Since slice WS-J3a:

- **B.8**: `Heap::end_attempt` keeps the detached label's allocation frame — its chunk, top, end and
  next chunk size — in the worker's state, the four detached last, a fixed array, so that the
  detach stays allocation-free inside a rollback's `NoAllocZone` (B.7); the label's next attach on
  that worker, before a collection, continues in that chunk, its next chunk's size doubling on,
  once the chunk table, read under its lock, shows the chunk still the label's, not discarded, with
  the top and end the detach left. A committed or discarded label gives its kept frame up — at the
  commit or the discard on the worker that kept it, else at that worker's next detach, which drops
  every kept frame whose chunk the table no longer shows as its label's —, so the four frames are
  live labels' and short attempts finished between two runs of a long one take none of them. On
  another worker, after a collection, or once four other live labels were detached there since, the
  attach opens a fresh chunk as before, the rest of the chunk it left unused. No allocator can have used
  the chunk's rest meanwhile: a chunk is one frame's TLAB, a label is open on one worker at a time
  (ADR-020 A.5), and only the worker that detached the label keeps its frame. The frame is kept by
  the worker rather than by the record: the record would carry a heap frame for its label and each
  layer's through every attach and detach site, where kept in the worker the heap's interface and
  the record are unchanged and a label's first attach looks at four entries and takes no lock. The
  attach and the detach advance the worker's stamp as before.
- **C.2**: the range check tries the range of the record's last hit, then searches the ranges by
  halving: the heap answers a label's ranges in address order and disjoint (ADR-020 A.5's sorted
  lists), which debug builds check at every refresh; nothing is sorted or merged, and the record's
  equality ignores the hint. The answer is the linear scan's, exactly.
- **Open question 13's first half** is answered: a resumed attempt continues in its chunk on the
  worker that detached it.

## Amendment (slice WS-J3b1: touching ranges joined, 2026-12-05)

ADR-036's slice WS-J3b1 compiles the `InAttempt` mode with C.2's test inline: compiled code tests an
owned store's object against one window, the innermost label's range of its last hit, and asks the
interpreter's test out of line on a miss (ADR-036's notes of slice WS-J3b1). With a range per chunk
the hint moved at every store that alternated between two of the label's chunks — an
`OrderedCollection`'s `addLast:` storing into the collection and into its array in the next chunk —,
and nearly every store went out of line. Since slice WS-J3b1:

- **C.2**: `ChunkRanges::refresh` joins ranges that touch — chunks back to back, as a label's
  doubling chunks mostly lie — into one range after the heap answers them (in address order and
  disjoint, as before, which debug builds check first). The addresses are the same, so the test's
  answer stays the linear scan's, exactly; there are fewer ranges to search, and the range of the
  last hit holds a label's adjoining chunks together. The record's equality compares the joined
  ranges, as two records read under one stamp join them alike.

## Amendment (slice WS-K71: the read set holds each `(orec, version)` once, 2026-12-08)

WS-K70's finding F1 (confirmed 2026-12-08 14:09): D.3's read set deduplicated its entries through
the 64-way direct-mapped filter alone, its way `orecs::mix(identity hash, unit) % 64`. `mix` adds
the unit after the hash's product, so units 64 apart of one object always shared a way, and two
objects' locations shared one by identity hash, about 1 in 64 a pair; two locations of one way,
re-read in turn, took an entry at every read. A family member then ended at ADR-020 F.6's
`RETAINED_READS` after 2^20 *reads* of two cells — `#applicationExhaustion` for a correct program,
deterministically for cells 1 and 65 of one `SharedStorage`, by hash luck for one-cell storages —,
and an outer attempt's set, memory and validation grew by every read (a scan of 100 cells 1 000
times kept 72 028 entries; an extension and the commit validated each). Since slice WS-K71
(`tm::ReadSet`):

- **D.3 step 3 records each `(orec, version)` once** — the orec an entry names (a cell, a binding,
  a stripe) with its version, the whole entry compared, as ADR-020's retained reads already
  deduplicate —, so each location at most once, however often it is read: a family member's
  `RETAINED_READS` bounds distinct reads (ADR-020 F.6 as the slice amends it), and an extension's
  revalidation and the commit's validation (D.3 step 4, D.5 step 3) cost O(locations), not
  O(reads). **One version per location holds for an attempt that stays valid**: a re-read whose
  orec carries a version past `rv` extends, and the extension's revalidation fails on the older
  entry (its orec no longer `Unlocked` at the recorded version) before the newer one could be
  recorded, so the attempt retries with empty logs instead of holding both; keeping the version in
  the entry's identity only means that such a doomed attempt never loses a read.
- **The key** (`tm::read_key`) mixes the unit in **before** the product, as C.2's undo filter does:
  `((identity hash << 20) ^ unit) · φ2⁶⁴`, a stripe's entry keyed by its index without a header
  load; the way is the product's top six bits, an index's home slot the bits below them (the
  review of the slice: the top bits gave every key of a way one home). Neighbouring units and
  units 64 apart never share a way. `orecs::mix` is unchanged — it keys the stripes (D.1), the
  redo buffer's index and the retained reads (these two up to 8 192 slots, since the amendment
  "the indexes of a large attempt spread their entries") —, so which locations share an orec, and
  the false conflicts that follow from it, do not move.
- **The filter stays in front, an exact index behind it.** A re-read whose way names its entry
  costs one compare, as before. While no entry since the floor has lost its way to another, a miss
  proves the entry new, so a small set without a collision takes nothing more — no index is
  allocated — beyond refilling the filter with "empty" at a commit or rollback of a set that held
  entries (64 words; the filter was never cleared before, and its proof needs it). The first entry
  whose way another entry holds builds an open-addressing index of entry numbers (linear probing,
  a power of two at least twice the entries, at least 32 slots) over the entries since the floor,
  their keys computed again from the fixed identity hashes; from then on a miss probes it and
  points the way at what it found. Every growth is `try_reserve` (ADR-020 F.6), made before `rv :=
  s` in an extension, so the record after it allocates nothing; the index's capacity is kept
  across a clear up to 2 · 4 096 slots, as M keeps a log's.
- **The floor** (ADR-028 C.2, D.4): `ReadSet::clear_filter` and `truncate` forget the entries
  recorded so far for deduplication — the filter emptied and the index left for the entries from
  the floor on —, exactly the segment boundary the cleared filter drew before.
- **ADR-020's freeze and thaw**: the freeze leaves the set empty with an empty filter; the thaw
  marks the index stale, rebuilt at the next miss, so the fold's R_est (C.6) joins through the same
  key without duplicating a location R_P holds.
- M is unchanged: the filter and the index name entries by number and key on identity hashes, so a
  collection changes neither. The JIT inlines neither: ADR-036 D.3 sends compiled code's shared
  accesses out of line through the mode's access, `tm::Tx::read`.
- **C.2's undo log likewise** (WS-K70's finding F2; `mt_process::UndoLog`, the slice's second
  commit): its filter already mixed the unit in before the product, but two units of one way,
  written in turn, logged an entry at every write — an outer attempt's log and its rollback grew by
  every write, and broader Level 0's chain filled `LEVEL0_CHAIN_ENTRIES` early. The filter stays in
  front, holding its locations and cleared at every collection; while no entry since the floor has
  lost its way a miss proves the unit unlogged, and the first displaced way — or a miss after a
  collection cleared an exact filter, or after `append` added an established member's entries
  (ADR-020 D.4) — builds the same kind of exact index over the entries since the floor, keyed by
  identity hash and unit, which a collection leaves valid; an index already built enters only the
  appended entries at the next miss, so a transaction's establishments cost what they append, not
  the whole log again. `UndoLog::log` takes a function from an object to its identity hash instead
  of the location's hash, for that build. The floor is ADR-020 B.2's segment: `clear_filter` at a
  layer's entry and exit, `truncate` and `retain_from` forget what was logged, as the cleared filter
  did. A Level 0 chain logs with `UndoLog::try_log` (the review of the slice), which reserves the
  entry with `try_reserve` before it records, and the index's room only when that log builds or
  grows it, so a failed reservation records nothing and makes the store a barrier (ADR-028 B.4) and
  a segment without a collision reserves no index. A stale or lagging index is built for one entry
  more, so that the entry the log may add does not build it again at a power of two; debug builds
  check a chain log's build against the room reserved and hold the build, and the entry's push, to
  it with a `NoAllocZone`. `UndoLog::try_reserve`, whose one caller was the chain's store, is gone.
  Tests (`attempt.rs`): two units of one way written in turn 100 000 times keeping two entries, a
  collection and an append leaving each unit logged once, a chain log reserving the index only when
  it needs it, also after a collection and an append — leaving out any one reservation fails them
  —, and the home's spread over one way's keys.
- Tests (`tm.rs`): WS-K70's forcing tests of a colliding pair for a member past 2^20 reads and for
  an outer attempt — passing now, their pairs searched under the new key —, a scan of N cells P
  times keeping N entries for N = 64, 65, 100 and 1 000 in an outer attempt and a member, the key's
  spread of neighbours and units 64 apart, a small set allocating no index, the floor, the fold
  over a thawed R_P, a version moved between two reads failing the extension and retrying with one
  entry, and the validation's orec loads counted after many re-reads (101 for 101 locations, an
  extension's and a commit's).
- **Costs, untimed** (instructions of one call, stepped in release builds through `manytalk run`,
  before the slice → after it): `Tx::read` of a cell re-read within the filter 681 → 676 (`read_key`
  always inlined; a call of its own made it 693); a first read 690 → 677, one that grows the entries
  1 686 → 1 794; a re-read in a scan of 100 cells, whose ways collide, took an entry at 690 (3 113
  at a doubling) and now finds it in the index at 732, or in the filter at 676 — the set holds 100
  entries where it held 72 028 after 1 000 scans, and a validation loads one orec per location.
  `ReadSet::clear` 11 → 18, and 27 for a set that held entries: the filter fill is new (one `movi`,
  eight `stp q`); the old clear left the filter as it was. G.5 inside a transaction (`family_costs`'
  program, 16 bodies): each member's record (`Attempt::new`) 153 → 160, `start_running` 180 both,
  the outer `Tx::discard` 26 → 33, `FrozenReads::freeze` 64 → 56 and `thaw` 24 → 23; G.5's members
  read no shared location, so they pay no fill. A broader Level 0 chain's owned store
  (`AttemptAccess<true>::write_owned`, the chain kinds of `tools/level0_diff.py`, `--reference
  --level0=broad`): 350, 664 and 637 for the common stores before the slice, 376, 676 and 649 with
  the index reserved at every store (`UndoLog::try_reserve`, since gone), 334, 648 and 621 with
  `try_log` (the review) — the entry's reservation and the log inlined, the index's reserved only
  when a log needs it; the `InAttempt` column's store over the chain's record likewise, 353 → 379 →
  338.
- **Costs, timed** (the hold of 2026-12-08, `RESULTS.md` "WS-K71: one read-set entry per location",
  6d34f605 against a2b53ed7 at L0 and L1): for sets without a collision in the filter — neighbouring
  cells, which the key keeps in distinct ways — 200 000 small transactions reading 8 cells twice and
  one transaction re-reading 16 cells unchanged (NEW / OLD 1.004 and 0.993, 1.000 and 0.996). A set
  whose locations collide (by chance about 37 % of 8 unrelated locations, 87 % of 16) pays the
  index's first build in the attempt, about 800 instructions, and 50 to 100 more at each later
  access: untimed (the review of the section), a transaction reading 8 colliding locations twice,
  13 876 against 12 366 instructions in its read path (+12 %), 16 locations 27 006 against 24 458
  (+10 %). `tx_costs`' rows over 1 000 distinct cells or owned slots pay it at every first access,
  about 6 to 8 ns (above 1.02 at both layouts, flagged to the integrator), and re-reading 100 cells
  costs about 12 to 13 ns a read (1.082 and 1.075) against OLD's set that grew by every read. The
  rule flagged two `var` rows besides, read as artefacts: the class variable write lies below the
  millisecond clock's resolution (one tick 0.5 ns a write, the row's limit a third of it), and the
  class-side slot read's inside time fell in NEW (its filter hit counts 676 against 681
  instructions), its added cost raised by a faster outside twin, which runs no transaction code. G.5
  inside a transaction (R1) was not timed: one command took 518 s; the untimed counts above bound it
  at about 2 ns a member.

## Amendment (slice WS-K74: a spill of displaced entries before the index, 2026-12-09)

WS-K71's index cost a set whose locations collide in a filter way by chance — about 37 % of sets of
8 unrelated locations, 87 % of 16 — its first build (about 800 instructions) and 50 to 100
instructions at every later access, +12 % in the read path at 8 locations, with nothing gained back
on such sets (the review of K71's records). Since slice WS-K74 (`tm::ReadSet`, `tm::SPILL`):

- **A spill of up to 8 displaced entries keeps the filter exact.** An entry recorded into a way
  another entry holds is listed by number beside the filter, its way in a byte of one word and a
  bit of a 64-bit mask of the ways listed; the way keeps its first entry. Every entry since the
  floor is then named by its own way or listed, so a miss of the way and of the listed entries of
  that way proves the entry new. A re-read of a listed entry, only when the mask has its way,
  compares the word's eight bytes with the way at once — a byte-wise compare that may also flag
  the position just above a match, never a free one (`0xFF`) — and the entries it flags whole.
  Only the entry the full spill cannot take builds the index, over every entry since the floor —
  WS-K71's index from then on. Drawn at random, sets of 16 locations over 64 ways need more than
  8 such entries in 0.0 % of 200 000 sets, of 24 in 0.2 %, of 32 in 16 % (a second slot per way
  instead: 11 %, 34 %, 62 %). The count lives in `Dedup::Filter`; the mask and the bytes are reset
  by the first listing, so the clear writes nothing more; the spill is 48 bytes of the record.
- **Exact wherever the set shrinks or the floor moves** (the integrator's condition): `clear`,
  `clear_filter`, `truncate` and the freeze set the count to 0 with the filter — a mask bit or a
  byte left from before is consulted only while the count is above 0, after the first listing
  rewrote both —; the thaw leaves both for the stale index (`Dedup::Stale`, rebuilt at the next
  miss). So a listed number is always an entry since the floor, and the compare goes through
  `get`, so that a number at or past the end could never answer a hit. The read set's paths: a
  commit or a rollback (`clear`), ADR-020's freeze and thaw, and broader Level 0's — a chain's
  issue and first buffered write (ADR-028 C.2, `clear_filter`), the recovery of a segment (D.4,
  `truncate`, its only caller, which truncates the undo log too) and the chain's end (`clear`); a
  nested layer's discard and an `atomicNested:` rollback truncate the undo log and the redo buffer
  and leave the read set as it is. The undo log's paths are Level 0's, that discard and rollback,
  and B.2's segment boundaries and merges (below).
- **The common paths make no call**: the filter's hit, a free way, a hit of the spill and a
  listing run in `ReadSet::record` without a call while the entries have room; a growth goes
  through `record_missed`, which makes the room and records as `record` would, so that the common
  path saves no register for it.
- **One probe per first access in the index**: `find` answers the free slot its probe ended on,
  and a new entry takes it while the index has room — no second probe, no reservation of the
  index's room, which it has; a full index is rebuilt as before.
- The extension's reservation (`ReadSet::reserve`, before `rv := s`) reserves the index only when
  the record would build it — the way held with the spill full, or the index answering —, so a
  listed entry's extension allocates only the entry; the record stays in the debug build's
  `NoAllocZone`. A family member's bound is read through `member_bound`, which this crate's tests
  lower (`tests::MEMBER_BOUND`), `RETAINED_READS` outside them.
- **C.2's undo log likewise** (`mt_process::UndoLog`, `UNDO_SPILL`): up to 8 entries logged for a
  unit whose way another unit holds are listed by entry number — not by location, whose oops the
  filter's clearing at a collection would leave stale — and scanned in order, the way keeping its
  first unit; a collection or an append leaves the spill for the stale index, `clear_filter` (B.2's
  segment boundary), `truncate`, `retain_from` and `clear` empty it; `try_log` reserves the entry
  before it lists it; one probe per first write in the index.
- The JIT inlines neither (ADR-036 D.3: shared reads through `Tx::read`, owned stores through the
  store helper's `log_owned`); M is unchanged — the spill names entries by number.
- Tests (`tm.rs`, `attempt.rs`): a small colliding set and log keeping one entry per location with
  the spill full and no index; the scan comparing a flagged neighbour without answering it; the
  switch at the spill's overflow, exact on both sides, in an outer attempt and a member; a full
  spill truncated below some of its listed entries, a floor moved above it, a truncate to 0, a thaw
  over a listed set, and for the undo log a layer's discard and merge, a segment boundary, a
  collection, an append and a commit, each followed by the same locations again, one entry each; a
  member at its bound under `MEMBER_BOUND` answering `Conflict::Exhausted` with nothing recorded,
  the spill's listing and the index's build refused alike. K71's tests that asserted the index
  after one displacement assert the spill there and the index at the overflow. After the
  slice's review, whose mutations of the scans gave a false hit that a later pass repaired: each
  first access after a shrink or a floor adds exactly one entry, a free position's stale number
  is read again above the floor, and the review's model-based fuzz of both structures checks
  every step against a model and the invariants above (2 000 seeds a test, about a second;
  `MT_SPILL_FUZZ_SEEDS` raises the count).
- **Costs, untimed** (K71's method: the instructions of the `Tx::read` calls of the third of three
  transactions, stepped with lldb in L0 release builds through `manytalk run`, and for the undo
  log those of the owned store, `AttemptAccess::write_owned`; OLD a2b53ed7, main ca5df01c, NEW the
  slice; 3 runs of each, the median and in brackets the spread, max − min). A call that allocates
  or doubles a log spends 100 to 350 instructions more or fewer inside `libsystem_malloc` from one
  build to another — the first read of the third transaction 213 of them in the slice's first
  build, 332 in its last, by a tally of every step by module and function —, so each cell gives
  the total and, after the dot, the program's own instructions, without the system libraries',
  the measure of the code; the own counts did not vary between runs.

  | Calls of the third transaction | OLD | main | NEW |
  |---|---|---|---|
  | `Tx::read`, 8 colliding cells read twice (`i`, `i + 987`, `i` ≤ 4) | 12 373 (122) · 11 075 | 14 242 (0) · 12 332 | 12 735 (76) · 11 181 |
  | `Tx::read`, 16 colliding cells read twice (`i` ≤ 8) | 24 432 (122) · 22 101 | 27 620 (0) · 24 525 | 24 935 (76) · 22 272 |
  | `Tx::read`, 8 neighbouring cells read twice | 12 340 (122) · 11 075 | 12 620 (0) · 10 944 | 12 442 (33) · 10 888 |
  | `Tx::read`, 16 neighbouring cells read twice | 24 437 (122) · 22 101 | 24 688 (0) · 21 827 | 24 346 (81) · 21 683 |
  | `Tx::read`, 1 000 distinct cells, calls 1–100 and 601–700 | 144 414 (19) · 138 339 | 166 566 (28) · 158 383 | 155 600 (33) · 147 706 |
  | `Tx::read`, a scan of 100 cells, its third pass | 68 748 (0) · 68 748 | 71 546 (0) · 71 546 | 70 296 (0) · 70 296 |
  | `write_owned`, 8 colliding slots written twice | 8 346 (8) · 5 648 | 8 935 (48) · 7 159 | 7 091 (0) · 5 586 |
  | `write_owned`, 16 colliding slots written twice | 14 667 (13) · 10 980 | 16 353 (43) · 13 729 | 13 301 (80) · 10 917 |
  | `write_owned`, 8 neighbouring slots written twice | 7 098 (30) · 5 420 | 6 722 (16) · 5 316 | 6 821 (0) · 5 316 |
  | `write_owned`, 16 neighbouring slots written twice | 13 288 (10) · 10 596 | 12 661 (16) · 10 392 | 12 702 (0) · 10 392 |

  The colliding sets, NEW / OLD: 1.029 and 1.021 in total, **1.010 and 1.008 in the program's own
  instructions**; NEW / main 0.89 and 0.90 (own 0.91 and 0.91). The neighbours, the 1 000
  distinct cells (one probe, 0.93 of main) and the scan below main in both measures; the undo
  log's colliding stores below OLD's, its neighbouring ones at main's own instructions exactly,
  their totals' difference in the allocator. The allocator's path varies from build to build and
  from run to run: the slice's first build read the 8 colliding cells in 12 396 instructions (1.002
  of OLD), its last in 12 735; main with 48 bytes of padding in `ReadSet`, as much as the spill
  adds, and nothing else changed (one run) read them in 14 078 against 14 242 and stored the 8
  neighbouring slots in 6 821 against 6 722, its own instructions equal to main's in both. **The
  acceptance is judged on the program's own instructions**, as the integrator decided (D75). Per
  call: a re-read the filter answers 667 instructions (main 676, OLD 681), a first read into a
  free way 671, a listing 702 to 705, a re-read of a listed entry 707; WS-K71's build at the first
  collision (1 205) is gone.

## Amendment (slice WS-K72: copies of shared objects read in one transaction, 2026-12-08)

The administrator's decision D178. J.5 makes a compound update atomic only inside a transaction,
and a copy is a compound read: `shallowCopy` reads a region-0 or shared region's object slot by
slot through the mode (J.3, D.2), and `postCopy` then reads the collection's array, so outside a
transaction a commit between two of the reads could give the copy a count or indices from one
state and an array from another. Since slice WS-K72:

- **J.5**: `IdentityObject >> copy` asks the new kernel primitive `objectIsShared` (`Object >>
  basicIsShared`, a basic method not to be overridden; an immutable read, transactional under H.2:
  `mt_authority::shares`, region 0's constant tag test, then the shared tags' filter, whose bits
  alias tags modulo 16384, and the tables' lock only on a filter hit) and makes such a receiver's
  copy inside `Transaction atomic:` (`IdentityObject >> atomicCopy`): one view, a conflict retrying
  the copy (B.6), inside the caller's transaction the copy flattened into it (B.2). The copy is the
  attempt's allocation and outlives the commit in the caller's allocation domain, a selected shared
  region included (J.2, J.7). (The deep copy below is superseded by the WS-K75 amendment, D180: one
  transaction for the whole graph.) `IdentityObject >> deepCopy` is a deep copy's one test: a shared
  receiver's deep copy is made from its `atomicCopy`, `postCopy` included, outside the transaction,
  `deepCopyIn:` reached for every referent. When the class runs one of the kernel's copying
  `deepCopyInto:` methods, the snapshot is the deep copy, recorded for the receiver and for itself —
  a back-pointer a `postCopy` set to the copy finds it — and deep-copied in place
  (`deepCopySnapshotIn:`; an inner object the caller does not own is copied first); when the class
  defines its own, that method runs over the snapshot and answers the deep copy, the snapshot's copy
  recorded for the receiver too (`SnapshotCopies`). Only a class whose instances are their own deep
  copies opts out, explicitly: the protocol objects and the `Kernel-Shared` facilities define
  `deepCopiesBySnapshot` to answer false.
- **For a shared receiver, a copy behaves as a transaction does:**
  - B.9: a copy of a collection other executions keep committing to retries with no bound — no
    serial mode after repeated retries (open question 11);
  - L.1–L.6: an exception `shallowCopy` or `postCopy` lets escape crosses as its reconstruction
    after the rollback, or as a `TransactionFailure` when its class declares no escape schema, and
    is not resumable (L.5); a `Notification` or `Warning` with no handler inside stays inside, its
    default action run there, and no handler of the caller's outside the copy receives it;
  - without the transaction hooks `Transaction atomic:` fails, and with it the copy of a region-0
    object (a runtime built without `mt_tx`).
- **H.1**: no gate changes. The block holds `shallowCopy` and `postCopy` alone; a `postCopy` that
  reached a forbidden effect for a shared receiver is now refused with `TransactionEffectError`,
  which no kernel `postCopy` does. A speculative Level 0 attempt, which admits no region-0 or shared
  argument (ADR-022 C.1 item 2) and so reaches such an object only through one it reads, meets
  `objectIsShared` as a guard, as it met `shallowCopy` (no `Speculative` column), and the copy runs
  inline after the attempt (`Level0SharedCopyTest`); `atomicRun` is a barrier there and closes the
  chain, resolving first (ADR-022 E.1 row 6, ADR-028 I.4).
- **J.8**: the boot process allocates in region 0, so a boot-phase copy would take the clause too,
  under the session's hooks; the boot makes none (the interp-stats build counts no `shallowCopy`,
  `atomicRun` or `objectIsShared` while `manytalk build` boots the image).

## Amendment (slice WS-K75: a deep copy reads its graph in one moment, 2026-12-09)

The administrator's decision D180 (2026-12-09), amending D174 (3): "deepCopy should in fact copy a
snapshot into its own region (where the result goes). Copying means read access." It replaces the
deep-copy part of the WS-K72 amendment above and the test of ADR-018's implementation notes of
slice WS-K73 (`objectIsOwned`, `mt_authority::holds_as_own`, both removed, never released). `copy`
is unchanged (J.5 as WS-K72 has it).

*Since 2027-01-02 a protected runtime object that is itself the receiver of `deepCopy` is refused (§28.2; ADR-002's amendment on protected
classes). As a referent it is kept as written here. `Processor` is such an object; the `deepCopiesBySnapshot` of those classes is gone, and
the default asks `basicIsProtected`.*

- **What is copied.** Every identity object of a region the walk reaches, once each, sharing and
  cycles kept: the caller's own, a lent region's (a write or a read-only lease), region 0's and the
  shared regions'. Answered as themselves, never read: values, the read-only and runtime-protected
  objects (tags 1 and 0: classes, methods, contexts, processes, futures, task scopes), and the
  instances of a class answering false to `deepCopiesBySnapshot` — the protocol objects, the
  `Kernel-Shared` facilities, the system's facilities `Smalltalk`, `Transcript` and `Processor`, and
  the variables whose identity is their meaning, `DynamicBinding` (region 0 holds the change
  journal's and the schedule installer's) and `ProcessLocal` (the cell of every class-side `local`
  variable).
  The referent decides in its own `IdentityObject >> deepCopyIn:` by the new row `objectIsInRegion`
  (`Object >> basicIsInRegion`, in `objectIsOwned`'s row: an identity object whose tag names a
  subdivision; a header read, an immutable read under H.2, a guard under Level 0) and its class's
  opt-out. No authority is asked: an object the caller may not read fails at the barrier as any read
  does (I.1: `OwnershipError`; `AccessSuspended` for the caller's own object while lent, ADR-018
  B.8), where WS-K73's test answered it as itself.
- **Where the copies go.** The caller's allocation domain (J.2, §4.12.2), `allocateDuring:`
  included; inside the walk's transaction they are the attempt's allocations and outlive its commit
  there (J.7).
- **One moment (J.5).** `DeepCopies deepCopyOf:` walks outside any transaction while the walk reads
  only what no other execution writes. When `deepCopyIn:` is about to read an object for which
  `objectIsShared` answers true, it sends `ensureTransaction`, which abandons the outside walk by a
  non-local return (its copies are garbage; nothing else was written) and the deep copy walks again
  from the receiver inside one `Transaction atomic:`, a new map per attempt (B.6: a retry discards
  the attempt's copies with its other tentative allocations, J.7, and walks again). The read set
  holds every slot the walk read, each once (the WS-K71 amendment), so a large shared graph's commit
  validates them all and conflicts with any commit to one of them. Inside the caller's transaction
  the walk runs in it from the start (B.2's flattening), and while `allocateDuring:` selects a
  shared region it runs inside one transaction from the start: the map, allocated in the selected
  region too (its `basicIsShared` is the test), may not hold the escape block (J.4's
  `BoundaryViolation`). Under an owned region's `allocateDuring:` an owned graph is walked without a
  transaction. So every read of a graph that reaches a shared object belongs to one transaction.
  Consequences, as for any transaction: B.9's unbounded retry; L.1–L.6's reconstructed,
  non-resumable exception — a `TransactionFailure` when its class declares no escape schema, so an
  application's `Error` a `deepCopyInto:` signals, caught around the deep copy of an owned graph,
  changes class once the graph reaches a shared object —, and a `Notification` or `Warning` with no
  handler inside staying inside; H.1's gate for a class's own `deepCopyInto:` running inside the
  attempt — I/O, actor requests and futures are refused with `TransactionEffectError`; Level 0 meets
  `objectIsInRegion` and `objectIsShared` as guards and runs the deep copy inline.
- **A limit, documented:** `aSharedRegion allocateDuring: [ anOwnedGraph deepCopy ]` raises
  `BoundaryViolation`. A graph holding the caller's own objects cannot be deep-copied into a shared
  region: the walk's map, allocated there, and a shallow copy until its slots are replaced would
  hold the caller's objects (J.4), as `copy` of such an object fails there. A graph of shared
  objects is deep-copied into another shared region.
- **The walk's parts.** `DeepCopies` is an `IdentityDictionary` (any key, any value). It reaches a
  referent only by sending it `deepCopyIn:`, after its own `defersCopyOf:` (false here), asked for
  every place a copy holds a referent: a slot (`copyOf:inSlot:of:`), a member of a rebuilt `Set`,
  `IdentitySet`, `WeakIdentitySet` or `Bag` (`copyOfMember:of:`, `copyOfMember:occurrences:of:`), an
  entry of a rebuilt `Dictionary`, `IdentityDictionary` or `WeakIdentityKeyDictionary`
  (`copyOfKey:value:into:`). A deferred referent stays itself in its place — a deferred key or
  member hashed as itself — and is recorded in `deferred` as `{ copy. role. referent. extra }`:
  `#slot` with the slot's number (from 1 over the named variables, then the indexed ones), `#member`
  with its count (1 but in a `Bag`), `#key` with the value stored under it, `#value` with the key it
  is stored under, both as stored; no record holds a block, the map being the selected region's
  under `allocateDuring:`. A rebuilt collection's subclass has its own named slots copied as slots
  (`deepCopyNamedSlotsAfter:in:`), and `Bag` is rebuilt from its elements and counts in a dictionary
  of its counts' class. `walk:` is the body (inside the transaction when there is one), `afterWalk`
  runs once with the answering walk's map when its `atomic:` block returns (empty here). A walk
  starts with `DeepCopies new`. The walk writes only its copies and its map, and runs no parallel
  collection.
- **Removed.** `IdentityObject >> deepCopyOfSnapshot`, `deepCopiesSnapshotInPlace`,
  `deepCopySnapshotIn:` (and its overrides), `deepCopyAdoptedIn:`, `keepsMembersInDeepCopy:`,
  `keepsEntriesInDeepCopy:`, `SnapshotCopies`, `Object >> isOwnedByCaller`, `objectIsOwned`,
  `mt_authority::holds_as_own`.

## Note (slice WS-K89: one choke point for a cell's publication, 2026-12-15)

ADR-011's amendment of the slice lets a process watch a cell and be signalled at every publication
of a value into it. **Every store of a cell's value goes through `mt_authority::shared::
store_value`**, and is announced by **`mt_authority::watch::published`** once a reader sees it —
the two calls are one choke point split by the release that sits between them:

- an ordinary write (`shared::write_cell`, the `Plain` mode's): stored under its `TxLocked(0)`,
  announced after the release;
- a grant holder's write in place (`write_granted_cell`): its orec stays `Granted`, announced once
  stored;
- a commit (`Tx::commit`, D.5) and Level 0's release of a segment (`Tx::release_level0`): every
  entry written back, every orec released, then every cell announced (`tm::announce`), so that a
  watcher woken by the signal reads the committed value — had the signal come before a release,
  the woken reader would meet the hold or the old value, look again at nothing new and wait, the
  wake lost (the integrator's condition 4);
- a fold's entry in place (`tm::write_in_place`, ADR-020 C.6) and a rollback's undo
  (`shared::restore_value`, which `mt-interp`'s `replay_undo` calls): stored and announced at once,
  no orec being held.

`shared::initialise` stores a fresh storage's cells, which nobody can have registered, and announces
nothing. In debug builds every store counts as unannounced on its thread until its announcement,
and the executor asserts at every pick that none is left (`watch::unannounced`), so that a store
path added without its announcement fails the tests rather than losing a wake; `tm::tests::
every_store_path_of_a_cell_reaches_the_choke_point_once_the_value_is_visible` enumerates the six
paths and checks, at each signal, that the reader sees the new value and no held orec. One choke
point in a single function was not possible without restructuring the commit's write-back: the
value is stored under the orec and announced after the release, a commit's after every release.
**The `WATCHED` bit** (the review of the slice): a storage some process watches carries bit 32 of
its `STATE` word (`shared_storage_object::WATCHED`, above `readonly_count`'s 30 bits,
`EXCLUSIVE_ACTIVE` and `PENDING_EXTERNAL`; the word is a SmallInteger of 62 bits, so the bit was
free). The registry sets it under its lock at a registration and clears it at the storage's last
withdrawal, or at the first announcement that finds no registration left — a watcher that ended
without withdrawing, whose registrations its scheduler removed by pid —, each with a
compare-exchange loop that keeps the other bits, as every change of `STATE` is made. An
announcement loads the word once, sequentially consistent, after the value's own sequentially
consistent store or release (Dekker's pairing with the registration's set bit and the waiter's
later look), and with the bit clear answers at once: a store into a storage nobody watches costs
that one load, exact and lock-free, however many storages the operating-system process watches.
The in-place write of a fold stores without sequential consistency; no registration can race with
it, the object being the attempt's own until the commit. What else reads `STATE`: the writers'
grant check (`state_permits_write`), the shared primitives' fast path (`has_grants`), the grants'
acceptances and returns (`update_state`) and the access queues' `PENDING_EXTERNAL`
(`grants::mark_pending_external`) — each masks or keeps its own bits, none compares the whole word
—, and the image writer, which copies the word: a snapshot taken while a storage was watched keeps
the bit, which the storage's next announcement clears. The slice's holds measured the cost
(2026-12-15; `crates/mt-conformance/benches/RESULTS.md`, "WS-K89"): within noise at both layouts —
family_costs' scaling rows inside `Transaction atomic:` at 15 workers, without a watcher and with
twenty watched storages registered in the measured process, and at one worker, K89/BASE between
0.98 and 1.016 but for one row at one layout (1.031 at L0, 1.000 at L1), and seven of the eight
interpreter rows, none above 1.02 at both layouts (`Plain` not measured: the Mac slept during the
second hold).

## Amendment (slice WS-E11: N's session totals, 2026-12-17)

N listed the live attempts only. Beside them `RuntimeDiagnostics transactions` (primitive
`transactionStats`, a diagnostic; §31: "attempts and retries; conflict metadata"; the System view's
group D) answers the session's totals `{ commits. retries. conflicts. waits. aborts.
abortsByException. abortsByCancellation. abortsByExhaustion }`:

- *Where they are counted*: where the boundary frame ends an outer attempt — B.5 step 3's commit
  (`commit_exit`'s success), B.6's retry point reached (`retry_attempt_for`'s step 3, after the
  member, Level 0, exhaustion and cancellation branches), B.7's cancellation (`abort_cancelled`'s
  rollback) and B.6 step 3's delivery of a cancellation at the retry point (`step_retry_point`'s
  step 2, the attempt rolled back already: the transaction ends there; RV-E11's finding), L.2–L.4's
  crossing (`abort_crossing`'s) and ADR-020 F.6's exhaustion (`abort_exhausted`'s) — once each, a
  hold's re-arrival finding the record gone. Never per read, store or send: one relaxed increment in
  the worker's own `TxCounters`, on a cache line of its own (`TxSessionCounters` in the world, as
  Level 0's counters are kept), summed at the read. `retries` and `aborts` are no counts of their
  own but their parts' sums at the read, each part loaded once, so that every reading's sums hold (a
  retry counted twice, then and in its kind, tore under concurrent readers: RV-E11's finding). The
  world holds them last, behind a pointer without a niche, so that its fields the step, the send and
  the method cache read keep their offsets: `step::<Plain>`, `send_at::<Plain>` and the hot
  primitives list as main's, and so do their direct callees but `step_atomic_boundary`, into which
  the retry point's step is inlined: its one difference is the count on the branch that delivers a
  cancellation there (WS-Y2's tool at depth 1, 94 functions).
- *A conflict* is a retry that waits for nothing beyond the backoff (`RetryWait::None`): a read that
  could not be made consistent, a failed commit (D.5), code changed (B.10), a doom; a *wait* one
  that waits at the retry point (I.3's grants, F.3's transaction-local grant, a pending state). The
  conflict's kind is not counted: most retries reach `retry_attempt` without it, and threading it
  through would touch the access paths' callers, the steps' among them.
- *Not counted*: a family member's re-execution or abandonment and a layer's merge or discard (no
  transaction ends there; `attempts` lists the members), a speculative attempt's drop (Level 0's
  counters), a fatal end inside an attempt (the settlement's rollback, D.6), and a transaction
  whose next attempt finds the session's attempt ids spent (`begin_next_attempt`'s
  `ResourceExhausted` at the retry point, A.1).

Tests: `TransactionTest >> testRuntimeDiagnosticsCountsTheSessionsRetriesCommitsAndAborts` (a forced
conflict's retry and conflict, the retried commit, a cancellation's abort), `AwaitAccessTest` (a
retry that waits; a cancellation delivered at the retry point, an abort), `InspectorPrimitivesTest` (a commit, a crossing exception, the sums), and
`mt-interp`'s `an_outer_witness_exhaustion_delivers_the_reservation_armed_at_its_delivery` (one
abort by exhaustion, no retry).

## Amendment (slice WS-RA: authority that comes back during an attempt, 2026-12-24)

B.9 said that owner-only storage needs nothing. That holds for storage the attempt could reach when
it began. An event of another execution can give an attempt such storage later. This amendment
treats three: the return of an ordinary grant (§4.16.1), which gives the issuer back its right to
read and write, or after a read-only grant its right to write; the return of an allocation lease,
explicit or a child's default one (§4.21.9); and the acceptance of a message whose unit becomes the
property of the actor whose turn runs the attempt (§15.2). They are not all there are: "Not covered"
below names those known. The storage then holds what the other execution wrote until the event. An
attempt that had read shared storage before the event combined the two into a state that never
existed, and committed it (§16.3), as 0.9.1 does.

**The rule.** An attempt takes authority over owner-only storage only under a view that contains the
last of these events that gave it back.

- *The position.* The event records `GVC + 1`, a SeqCst load without a tick, in the record of every
  subdivision it gives back (`ReturnPositions` in `Subdivision`): a grant's subtree, each range's
  subdivision, each part of a union, a lease's fresh subdivision, an accepted unit's root. It does
  so after the last access under the authority that ends and before the new authority is usable:
  before the grant is removed, the default lease's `live` cleared or the region's domain changed.
  There are two positions, for reads and for writes; a read-only grant's return raises the second
  alone. The plus one is an ordinary write's (D.3): the event's shared writes and its position may
  carry the clock value the attempt sampled.
- *Where they live.* Two 64-bit words in a record that exists anyway, a worker's batch slot
  included; a promotion takes them along. Nothing is listed or freed: they go with the subdivision's
  record. They do not wrap, and the image does not hold them, since no attempt spans a save.
- *The comparison.* The barrier's two slow paths, `barrier_miss` and `resolve_object_in`, ask the
  access mode (`AccessMode::takes_authority`) once the verdict admits owner-only storage and before
  it is cached. `Plain` inlines the question away. An attempt's access takes the newest position on
  the way from the subdivision to its root (`returned_since`). At or below `rv` it goes on; above,
  `Tx::extend_past` makes D.3's extension without a location: sample, revalidate, `rv := s`. A
  member revalidates its family's retained reads first, whose failure dooms the transaction, and a
  head raises the family's `rv` (ADR-020 C.4). A failed revalidation is the conflict that retries
  the attempt (B.6). The storage enters no read set.
- *The fast path is unchanged.* The authority caches cannot hold a tag from before the event: every
  acceptance of a grant flushes its issuer, nothing is cached while a grant suspends it, a lease's
  fresh tag was admitted for nobody else, and a transfer flushes every context. A tag cached in the
  attempt has passed the comparison; one cached before the attempt was given back before its first
  sample.

*Why `position ≤ rv` suffices.* The event read the clock at `position − 1 < rv`. The clock only
grows, so that read precedes the sample that set `rv`, or the step that had raised the clock before
it. Every shared write made before the event precedes the event's read, so D.3's argument holds with
that read in the place of a write's own. The storage's words are ordered by the tables' lock, or by
the default lease's `live`, as before.

*Bulk and trusted reads.* Copies, `replaceFrom:to:with:startingAt:`, spread argument Arrays and the
builders pass `resolve_object_in`. The failure export reads an exception's and a cause's fields by
trusted access, so it asks first (`Encoder::readable`); there and in the projections a conflict
marks the export a retry (L.3), never an unreadable object, and `FailureDescription of:` retries the
attempt. A check by tag alone (`resolve_in`), which no primitive of an attempt makes today, has no
heap to revalidate in: it raises the clock to the position and begins the transaction again.

*The export's conflict travels.* `Encoded::Retry` and `Export::Retry` carry the conflict the export
met, and each boundary — the outer one, a layer's, a member's — and `FailureDescription of:` retry
for it. Before, a conflict other than an exhaustion became a retry without a kind. A family member
whose export met a read its parent's view holds and that had gone stale (`Conflict::Doomed`) then
ran again alone, met the same read and never ended; the transaction must begin again instead
(ADR-020 E.1–E.3). 0.9.1 has this defect where a projection reads a shared object.

*Specifications of temporary footprints* (`allocation::temporary_footprints`, ADR-018 C.7). Reading
them answered every fault as a refused specification, so a conflict reached the program as an
`OwnershipError` or `InvalidFootprint` it could handle. Now a conflict goes to the attempt's
recovery with its kind; another attempt's transaction-local grant and a candidate's turn are waited
for (F.3, ADR-020 J.3), and an ordinary grant's suspension signals `AccessSuspended` (I.1). A
missing authority and a malformed specification are refused as before.

*What records nothing.* A transaction-local grant and default lease, whose return the family's order
places (ADR-020 I); a grant over a `SharedStorage`. An exclusive one's return releases the cells
above the clock (D.3), so an attempt of anyone who reads them by version meets it; the case where
they carry no version is named below. A shared region's subdivision records its position, but
nothing compares it, since its slots carry versions.
Broader Level 0's chain is ordinary execution, not one view, and takes authority as `Plain` does.

*Not covered.*

- An attempt that handles `AccessSuspended` and then repeats the access in the same attempt can see
  the refusal beside the storage given back: the refusal enters no view. (Covered since the amendment
  "Refusals and grants in an attempt's view".)
- The return of a read-only sub-lease of a `SharedStorage` whose cells the issuer itself holds under
  an ordinary exclusive grant (C.2). The holder's cells are `Granted`, a state without a version, so
  the return leaves nothing for the holder's attempt to compare: having read other shared storage
  before the return, it can write the cells after it and commit a write skew. (Covered since
  ADR-018's amendment on sub-leases of a shared storage: the return records its position in the
  holder's grant.)
- A value another execution completes in place while the attempt holds a reference to it. The
  completion turns owner-only storage into immutable storage, which every execution may read, and
  records no position: the attempt can combine an older shared read with the completed contents.

An extension may be needless, as after an ordinary write under the lazy clock; it fails only when a
shared read is stale.

Tests: `AuthorityReturnTest`, schedules ordered by checkpoints for each event, each way to the
storage and several ways it comes back (20 of its 21 fail in 0.9.1; the other one holds that an
attempt whose reads still hold goes on without a retry). Two of them hold that the export of a
closed child, or of a layer in one, ends; without the conflict it does not. Two hold that stale
specifications retry the transaction; `TransactionLocalGrantTest` and `AllocationLeaseTest` hold
that lent ones are waited for or signal `AccessSuspended`. In `mt-interp`
`a_check_by_tag_begins_the_transaction_again_past_the_event`; in `mt-authority`
`a_view_extends_past_an_events_position_or_the_attempt_retries`,
`the_slow_path_takes_owner_only_authority_through_the_mode_before_it_caches`,
`a_returned_ordinary_grant_records_the_clock_position_of_what_it_gives_back`,
`an_ended_allocation_lease_records_the_clock_position_of_its_fresh_storage` and
`a_slot_keeps_the_clock_position_of_its_leases_end_through_its_promotion`.

## Amendment (0.10.0: the mode of a write-once rule, 2026-12-24)

- **A seventh mode, `InRule<M>`** (C.1, H.1; `mt_interp::rules`). The rule of a write-once binding may
  do what a transaction may do, outside a transaction too (§4.9.5). The process is of kind
  `ProcessKind::Rule` for the evaluation; `run_for`, whose first test was for a shell and is now for
  any kind but `Logical`, runs it in `InRule` over `Plain` or `PlainLowLatency`. The mode's access,
  store form and compiled code are `M`'s. `Mode::IN_RULE` is a constant, tested in one place: the
  gate of `send_found`, which asks `Interpreter::rule_refuses`, that is `TxClass::Forbidden` and
  `Staged` of the row and `Process::rule_restricts`. Compiled code sends to a primitive through the
  mode's own send, so it meets the gate. Every other mode compiles without the test.
- **Rows an attempt refuses in part**: `leaseTemporaryFootprints`, `processName`, `processPriority`
  and `processIsTerminated` run their `fun_in_attempt` in a rule and ask there whether the process is
  in an attempt or `rule_restricts`. `collectTransfer` asks the same (§11.9.6). `leaseReturn` is
  `Forbidden`, so the gate refuses it.
- **`Transaction restrictsEffects`** (`effectsRestricted`, `E::ProcessState`, safe) answers what the
  gate would: inside a transaction, or in a rule. Library code that refuses for the runtime, as
  `MethodCompiler compile:in:classified:` does, asks it instead of `isActive`.
- **`afterCommit:`** (H.4) during a rule outside a transaction evaluates its block at once and free of
  the restriction.
- **K.1** for an unbound cell without a rule: the read is `UnboundBinding`, and what it saw is an
  entry of the read set like any other, so that a transaction that wrote what it concluded from the
  signal is validated against a later first store (F-34.3-490).

## Amendment (a handler that has entered a transaction; slice NF1, 2026-12-24)

B.5 let every transfer out of an attempt commit, and L.1 refused `outer` and `pass` of an exception
handled below the boundary. The Foundation of 2026-12-24 decides both otherwise (§18.5): "A handler
completes outside the transactions that it has entered. A handler-completion operation that leaves a
transaction scope abandons that scope." ADR-040 F has the design, which the transfers of restarts share;
this slice builds it for completions and for forwarding (its stage R3a). A layer behaves as an attempt
does (ADR-020 G.3, G.4).

| What reaches the boundary | An attempt | A layer |
|---|---|---|
| The block's value, a non-local return | commits | merges |
| `return:`, `retry`, `retryUsing:`, `resume:`, `resignalAs:` of an exception handled below | validated, then rolled back; an invalid one retries, and the transfer goes with its frames | discarded; its reads stay in the record's read set |
| An exception that crosses, forwarded ones included | as L.2 to L.4 | as ADR-020 G.4 |
| A cancellation | as B.7 | as ADR-020 G.5 |

- **Extraction.** `Interpreter::extract_operand` finds the outermost scope the transfer leaves, by the
  boundary frames above its target, and the label of the scope that goes on. The hook `TxHooks::extract`
  (`mt_tx::transfer`) answers what may leave: an object that no abandoned scope allocated as itself, a
  completed value that one allocated as a copy, each component once. It looks at everything before it
  allocates, so a refusal, `TransactionBoundaryError` at the send, has done nothing. A transfer that
  leaves no scope costs a look at one field of the process record.
- **Validation without a commit.** `Interpreter::abort_transfer` compares the code epoch and the read
  set (`tm::revalidate`) as a commit does, with no lock and no tick, before the rollback. §16.7.13 asks
  for it: the completion is the visible consequence of what the attempt read. An exception's crossing
  has it from its export (L.3).
- **Forwarding.** The crossing carries the `on:do:` frame of the forwarding handler
  (`Pending::Forward`). The reconstruction is signalled at the scope's entry above a native frame that
  names it (`NativeKind::Forwarded`), and when the search of that signal comes to the frame it goes on
  below the handler. A search that whoever received the reconstruction begins later, with `signal`,
  passes over the frame and asks the handlers above it: its signal point lies there (§5.5.5).
  `Interpreter::step_handler_search` looks for an open boundary between itself and
  the frame below which it searches before it asks anybody, so an exception forwarded through several
  scopes crosses them one after another.
- **In a cleanup of an abortive exit** (ADR-003's amendment of the slice) such an operation takes the
  exit's place: its target lies beyond the boundary, and the frames of the pending exit go with those
  above it. The cleanups that a completion's unwinding runs in a scope it abandons are cleanups of an
  abortive exit themselves (`Marker::AbortCleanup`): a `^` out of one is not performed.
- **Counters.** `TransactionStats` counts an attempt that a completion abandons with the aborts by an
  exception.

**Blocks.** A block made inside a scope that the transfer abandons is rebuilt (ADR-040 F.2): new
contexts for the activations of the scope that it closes over, with the slots its manifest names. What
those hold must be able to leave as an operand must. So `retryUsing:` takes a literal, and
`resignalAs:`, whose block holds the replacement, a replacement made before the transaction.

**What it means for a program.** A handler that enters a transaction and sends `return:` inside its block
loses what the block wrote, and nothing says so. The transaction completes first, and the handler returns
after it: `[ … ] on: LedgerBusy do: [ :e | e return: (Transaction atomic: [ … ]) ]`.

**Tests.** `ConformanceHandlerTransferTest`; `ConformanceAbortiveExitTest` for a completion that is
pending. They take the place of `TransactionTest`'s and `NestedTransactionTest`'s tests of the old rule.

## Amendment (a `TransactionFailure` at a later boundary; slice restarts, 2026-12-24)

L.6 says that the schema of `TransactionFailure` lets it cross later boundaries. It did not: its
`description`, a `#survivingReference`, lies in the chunks of the scope that received the first
crossing, and the next boundary discards that scope. The encoder left the field out and made the
delivery descriptive, so a second `TransactionFailure` described the first. The tag and the origin of
the exception that had failed were lost, and a further boundary lost its name.

**The description is made again.** `mt_facilities`' module `children` does so already for the
descriptions that an aggregate retains (ADR-020's amendment of slice values); `carried_description`
applies it to a field. It is for the two classes whose instances the runtime delivers in the place of
another failure, `TransactionFailure` and `IndependentFailure`, by the class that the schema names, and
for a read-only `FailureDescription` that the recipient may not have as it is. The copy belongs to the
exporting description's payload, limits included; its references are judged for the new recipient, and
its causes and its lapsed offer come along. A schema of the program has no such field: §19.5 refuses the
reference to a discarded description there as to any other object (`ChildFailureExportTest`).
The runtime nests no such description in another. A program can, and the encoder follows
`Limits::causal_depth` of them; the last one is then truncated and omitted.

**The arming.** `Export`'s `Arming` has the tag and the origin of a crossing `TransactionFailure` from
its own fields, so that a delivery under exhaustion at a later boundary (L.7) names the exception that
crossed first, too, and so does a descriptive one.

**The offer** (§19.12.11). `lapsedOffer` of the failure is the one made at the boundary it crossed last,
or nil. The offer made at the first crossing is in `description lapsedOffer`.

No layout changes, and an exception that crosses one boundary takes no other path than before.

**Tests.** `ChildFailureExportTest`'s tests of several boundaries: an `Error` and a forwarded
`Notification` through up to three children, the failures below an aggregate, references, a future and a
parallel callback between two boundaries, `IndependentFailure`, the limit, and every allocation for
reporting made to fail in turn; `ConformanceRestartOfferTest >>
testTheOfferOfADescribedFailureAtALaterBoundary`.

## Amendment (the waiting accesses' turn, 2026-12-24)

I.2 let only the head of a storage's queue proceed: a return woke the head, and every other access
parked behind it, whether a grant suspended it or not. §4.14.2, "Waiting order", has it otherwise:
"An access waits for grants, never for another access." An access that no grant suspends does not
wait although an earlier one is still waiting, and an access does not proceed while an earlier one
"is able to proceed and has not proceeded". A storage that is lent on has nested grants (ADR-018's
amendment on sub-leases of a shared storage), and each suspends other accesses: the inner one
everybody's but its holder's, the outer one not its own holder's. A holder that waits to write until
the storage it lent on comes back waits for the inner grant. A stranger waits for the outer one too,
which returns only when that holder has ended. With the stranger ahead in the queue the head could
not proceed, the holder parked behind it although nothing suspended its write any more, and neither
ever went on. The same happened to two holders of one chain when the outer one began to wait first.

**The rule.** An access is woken when what it waits for is gone, and then looks again. The turn is
the first access's in the queue whose wait has ended (`AuthorityTables::next_access_to_wake`), each
judged by the grants its own process holds, not by those of whoever asks. Among the accesses that the
live grants admit the order is kept: one of them parks only behind an earlier one that they admit too
(`waits_its_turn`). A later access may pass an earlier one that a grant still suspends. The queue, its
tickets and their order stay, one queue for each storage. The text orders the accesses to
one slot and leaves those to different slots unordered. The queue still orders them all: two accesses
to different slots that no grant suspends any more proceed one after the other. Neither waits for a
grant of the other's, so this delays the second and holds up nobody. (*Amended 2026-12-26:* a turn for
each slot, at the end.)

**What a ticket waits for.** One of two kinds of grant, recorded at each look (`AccessTicket::local`):

- *Ordinary grants.* Only `awaitAt:` and `awaitAt:put:` wait for them. The wait has ended when no
  ordinary grant suspends the access any more. If nothing else does, it is performed. If a
  transaction-local grant of another transaction still does, it waits on for that one, and its ticket
  becomes a local one.
- *Transaction-local grants of other transactions* (F.3): a local ticket. `at:` and `at:put:` wait for
  nothing else. The wait has ended when none of them suspends the access any more, whatever else does:
  "After coordination, the operation is checked against the authority and storage state then
  applicable. It may succeed, or fail for an independently valid reason" (§4.16.6). An ordinary grant
  accepted meanwhile is such a reason: `at:` and `at:put:` signal `AccessSuspended` under it, and
  `awaitAt:` and `awaitAt:put:` wait on for it, their tickets no longer local.

So a wait may end although the live grants do not admit the access. Were only an admitted one woken, a
plain access under a new borrow would sleep until that borrow returned, and a borrower that waits for
the access would wait for ever.

**The pending count** (ADR-020 I.5) holds a ticket's registration only while the ticket is local. When
the access waits on for an ordinary grant, the registration is released in the step in which it looks,
the storage's `PENDING_EXTERNAL` bit follows, and the transactions waiting for the count are woken. An
ordinary grant returns only when its holder settles. The holder may first need a transaction-local
grant over the same storage, which the count would hold back: the holder would wait for the access,
and the access for the holder.

**A transaction at its retry point** can close the same circle without a ticket, and did in 0.9.2:

- *Who registers.* A transaction whose attempt met another transaction's transaction-local grant, by
  any access, waits at its retry point for the grant's return and is registered with its age in the
  pending count of the grant's footprint (`RetryWait::Lease`; ADR-020 I.5). It stayed registered until
  it ended. Its next attempt may meet an ordinary grant in `awaitAt:` or `awaitAt:put:` and wait at the
  retry point for that one (`RetryWait::Grants`, I.3). If the holder of that grant then began a
  transaction that needed a transaction-local grant over a footprint in whose count the older
  transaction was registered, the younger one waited for the older, and the older for the holder.
- *When the registration leaves.* When the transaction ends, as before, and now also when it waits at
  its retry point for ordinary grants: all its registrations, whatever their footprints, after it has
  registered among the storage's retry waiters and before it parks. A return that comes in between
  finds it there and wakes it. An attempt that meets a transaction-local grant again registers again,
  with the same age.
- *Who is woken.* Every transaction that waits for one of these counts. Each asks the count again and
  goes on unless another registration holds it back.
- *What it waits for there.* Ordinary grants only. A transaction-local grant that outlives them no
  longer keeps it at this wait, where it would hold nobody back; the next attempt meets that grant and
  waits for its return registered.

**What can end a wait, and who wakes.** Each of these finds the access whose turn it is under the
tables' write lock, under which an access also judges itself and queues, and wakes it after the lock
is released:

- *The return of an ordinary grant*, by its holder's settlement, an explicit `return` or an
  operation's end: the waits for ordinary grants may end, also where a transaction-local one is left.
- *The return of a transaction-local grant*, at a commit, an abort, a retry, the establishment of a
  closed child or the end of an operation: the waits of local tickets may end. An attempt returns
  its grants one by one, each lent on before the one it came from, and each return asks; the last one
  that suspends an access ends its wait. A closed child's grants return when its result has gone to
  its parent or was discarded. No grant passes from one transaction to another.
- *A ticket that leaves*: the access performed, was refused, or its process was cancelled or ended
  fatally, before or after it was woken. No wait ends by it, but the turn goes to the next access.
- *An access that was woken and waits on*, for a grant accepted meanwhile: it records what it waits
  for now and gives the turn on before it parks. A read may be waiting behind a write, and a read-only
  grant suspends the write alone.

These change what an access would be told, and end no wait:

- *The acceptance of a grant.* It can only suspend an access more. A local ticket under a new ordinary
  grant would now be refused, but not before the transaction-local grant has returned.
- *An ordinary grant of the waiting execution or of a structured ancestor*, for which the waiting
  forms signal `AccessSuspended` at once. It cannot come up during a wait: a holder has its borrow
  from its start, so an ancestor had it before the waiting execution existed, and the access was
  refused when it was made. A waiting execution neither receives nor returns a borrow.

So at any time the access whose turn it is has been woken since it last looked, or one before it in
the queue has, which will give the turn on. A return wakes the first; one that leaves or waits on wakes
the next; an acceptance makes the first one later or leaves it. A wake that reaches a process on its
way to its park is remembered by the scheduler (`wake_pending`), so none is lost between the judgement
and the park. An access whose turn was decided goes on to its checkpoint and its access even if a
return admits an earlier one in between; the two are concurrent. A wake too many is harmless: the
woken access judges itself again.

**Cost.** Nothing of it allocates, and an access to a storage that is not lent pays nothing. A return
over a storage asks for each queued access up to the first whose wait has ended, and for each of them
goes through the shared-storage grants of the whole session, not only those of the storage; so does
each access that leaves or waits on. Nothing is kept per storage to shorten it. It is not measured.

*Unchanged.* An access that nothing suspends when it is made never queues. The at-once rule. An
attempt waits at its retry point outside the queue (I.3), where every return over the storage wakes
it. `waitChains` names, for an access that only waits for its turn, the earlier access it waits for.

*Layout.* None changes.

Tests: `AwaitAccessTest`. A holder and a stranger, the storage lent on exclusively and read-only, and
two holders of a chain, each in both orders; two accesses that nothing suspends keep their order, and
the later one goes on when the earlier is cancelled after its wake; two reads pass a write that a
second borrow suspends again, also when the first of them is cancelled after its wake. Of these the
three in which the one suspended longer began to wait first deadlock without the change, and the two
in which reads pass a write wait for a borrower that waits for them.

For accesses that waited for a transaction-local grant and meet a borrow accepted meanwhile: plain
writes are all refused, also with a read between them that the borrow admits, and when the first is
cancelled while it has the turn; waiting writes, one, two, and mixed with plain ones, let the borrower
lend on inside a transaction, and so does one inside a transaction. The five in which the borrower
lends on deadlock without the change; the plain ones hold that an access that would now be refused is
woken for it. `testFreeOrdinaryStrangers` forces no schedule. In `mt-authority`
`a_wait_ends_with_the_grants_that_suspend_it_and_the_order_binds_the_admitted`,
`a_wait_ends_when_the_grants_of_the_kind_it_waits_for_are_gone` and
`a_ticket_is_in_the_pending_count_while_it_waits_for_a_transaction_local_grant`; in `mt-facilities`
`a_waiting_access_that_ends_fatally_passes_the_turn_on`, whose access now ends after it was woken; in
`mt-conformance` `an_independent_authority_change_is_caught_at_revalidation` and
`a_waiting_write_goes_on_to_wait_for_the_transaction_local_grant_that_is_left`.

## Amendment (what a transaction offered leaves with its failure, 2026-12-24)

Foundation 0.10.0, §19.12.3, §19.12.11; [ADR-041](ADR-041-restart-offers.md) A, H.

- **Before the unwinding.** Where the handler search meets the abort boundary, the offer point records the
  restarts on offer (`mt_interp::offers`), since their frames go with the unwinding. The record travels
  with the exception (`mt_process::Failed`) in `Termination::Unhandled` and `Pending::Forward`, and
  `TxHooks::export` receives both.
- **L.3, L.4.** The export describes the offer beside the exception, outside the attempt's chunks, and the
  description holds it (`LAPSED_OFFER`). The reconstruction, or the `TransactionFailure`, gets it from
  there. The boundary verdicts of the summary join the witness entries as the others do.
- **L.7.** A delivery under exhaustion has no description. The minimal record's flag `OFFER_OMITTED` says
  that an offer is missing, and the reservation's slot `lapsedOffer` becomes `true`, with no allocation.
- **The record is the runtime's.** It is charged to no lease and may lie in the chunks that the rollback
  discards; the encoder copies what it holds.

## Amendment (refusals and grants in an attempt's view, 2026-12-24)

Slice WS-RA placed the storage an attempt is given back; it left a refusal without a place. An
attempt that met `AccessSuspended`, handled it and tried again succeeded once the borrow had
returned, and committed both: an access refused and the same access made, at one point of the history
(§3.4.1, §4.14.2, §16.3). For storage that carries versions there was a second gap. The slots of a
shared region's object do not know who has borrowed them, so a transaction that read one before an
exclusive borrow could be established while the borrow was live.

**The rule.** An established transaction stands at one point P of the committed history, and every
decision of an ordinary grant about its accesses holds at P: where an access proceeded, no such grant
suspends it at P; where it was refused, the refusal stands at P. The establishment and the return of
an ordinary grant, the end of an allocation lease and the acceptance of a unit are events of that
history, as shared writes are.

**The state of the grants is a versioned location** (`mt_authority::grant_versions`). Each *subject*
of a grant, a `SharedStorage` or a subdivision, has two: its read location changes with everything
that suspends or restores reads, its write location with everything that suspends or restores writes.
Both are stripes of the session's orec table (D.1), at units of their own under the storage's
identity hash or the tag. Whether default allocation leases live with a region as their destination is
a subject too, with one location under the tag of the root (`GrantSubject::Growth`), since a borrow of
the whole region is refused while one does (§4.21.6). Nothing is allocated or freed for them, no
object, image or bytecode changes its layout, and they start at version 0 with the session, as all
stripes do.

- *An event* is a versioned write without contents (D.2): it holds its stripes, reads the clock and
  releases above the clock and the old version, without a tick. An establishment makes it inside its
  world stop, a return under the tables' write lock before the grant leaves the tables and before a
  storage's marks go. The end of a default allocation lease has the tables' read lock alone, and the
  lease ends while the event holds both stripes (`change_with`); under the write lock and in a world
  stop, where nobody takes a verdict meanwhile, one stripe changes after the other (`change`). An
  event may wait for a commit that holds a stripe for a neighbour. That order, lock and then orec, is
  safe: a commit takes no lock of the tables while it holds an orec, and reaches no safepoint (D.6).
- *An event waits with no stripe in its hands.* A commit takes its stripes in the order of its writes
  and waits for an ordinary hold while it has some of them (D.5), so an event that did the same could
  wait for the commit and the commit for it, for ever. If an event finds its second stripe held, it
  gives the first one its old version back, which is right
  because nothing has changed yet, waits until the hold has ended and begins again. So a commit finds
  an event's hold for one step only, as D.6 has it, and the other holds end without the event: a
  commit's by B.9 and D.6, another event's because each begins with its lower stripe, so that the one
  with the highest goes on. Each new beginning means that somebody else got on; no budget is set.
- *An access* records the version as a read-set entry through D.3's acceptance, the extension
  included. Nothing else validates it, retains it, folds it or compares it in an export than what
  does so for every shared read (D.5; ADR-020 C, D, F).

| Access of an attempt | Entry |
|---|---|
| a cell, read | none: an exclusive grant marks the cell's own orec, and the return gives it a new version |
| a cell, written | the storage's write location |
| an object of a shared region | the read or write location of its subdivision |
| owner-only storage, admitted | none: WS-RA's comparison |
| an allocation into a selected shared region, admitted | the write location of its root |
| a plan of `under:` or of a borrow, admitted or refused | the locations of its footprints: of all requests, or of the refused one; for a whole region also that of its default allocation leases |
| an `AllocationRequest` of a plan, admitted or refused | the write locations of its destination region |
| any of them, refused by an ordinary grant or for want of authority | the location of the storage; or of the object's subdivision and each one above it |

`RuntimeDiagnostics attempts` counts them under `reads`: a transaction that has read a cell and
written it shows two. The second changes with a lending or a return alone, never with a write to
another cell, so two transactions on different cells of one storage do not meet in it.

*Which entries an event reaches.* A grant over a shared region changes the locations of every
subdivision it covers, because an admitted access names only its own. The registration of a
subregion there changes its parent's two, since its members were the parent's. A refusal names the
way to the root, so an event over owner-only storage changes only the subdivision it is about.

*Owner-only storage has no event when it is lent*: its issuer has no transaction open, and nobody
else was admitted. An allocation into a selected owned region, a structural operation and a value's
completion inside an attempt take authority as an access does, so they extend the view past the
position that WS-RA records. Without that a refused allocation and the same allocation after the
return were one attempt.

**A refusal and its versions are one observation.** `verdict_with_ground` takes an access's verdict,
`validate_grants_on` a plan's, both with the versions and under one read lock of the tables. Most
events happen under the write lock or in a world stop and so never between the two. A child that
settles ends its default allocation lease under the read lock, though, and it may do so between a
verdict and its versions. The refusal would then rest on the versions of after the end, stand for
ever, and the same access would succeed beside it. Therefore a refusal is decided again after its
versions were taken, and kept only if it is refused again. An event whose version was taken has
changed the state already, since the two are one step; one that comes later makes the entry fail. An
admission needs no second verdict, because an event under the read lock only gives back. So the entry
says what the verdict rests on: as long as the version stands, the same access is refused again. The
attempt accepts the versions before the program learns of the refusal. If no view keeps them together
with its earlier reads, it runs again.

*The count of a region's default allocation leases* refuses a borrow of the whole region and nothing
else. Its last end, from 1 to 0, is an event. Its beginning is none: only the region's owner accepts
such leases, or an execution whose own lease into the region refuses the borrow already. The leases
of a transaction's own operations are counted apart and make no event, or their end would discard the
transaction itself (ADR-020 D.3).

**A transaction that wrote nothing** commits at its last read version without a validation (D.5).
That stays right. Every entry was accepted at or below `rv`, or the view was extended to a sample at
which all entries were found unchanged. So each refusal stood at `rv`, and `rv` is where the
transaction is established. The same holds for one that ends with an exception (L).

**Two subjects on one stripe**, or a subject and a slot, cost a retry and nothing else (§16.7.1). A
neighbour's write raises the version; the entry fails; the attempt runs again and accepts the new
version. An entry never holds when its own subject changed, because every event raises its stripe.
The same holds for two objects of one subdivision: each return of a borrow of the one discards an
attempt that was refused the other, though nothing about its refusal has changed. In a program with five
such returns a block ran six times in place of once. §16.8.2's bound limits these retries too.

**What takes no entry.** An ordinary access outside a transaction, of any storage; a read or a write
of unshared storage inside one; a cell's read. Decisions of transaction-local grants, which the
family's logical order places (ADR-020 D.3): their establishment and return change no location. A
waiting access that cannot proceed gives its attempt up (I.3), and the entry goes with it. Broader
Level 0's chain is ordinary execution.

*Cost.* Inside an attempt:

- the write of a cell and an access to a shared region's object load one orec more and look once more
  in the read set, which keeps each version once (WS-K71);
- an allocation under a selection does the same for a shared region, and for an owned one reads the
  position of its last return under the tables' read lock;
- a refusal takes a load and an entry for each subdivision up to the root and a second verdict, a plan
  those of its footprints and of the regions that its allocation requests grow.

Every return of an ordinary grant and every end of a default lease writes one or two stripes, over a
shared region as many for each subdivision beneath the footprint; an establishment does so for a
storage and in a shared region only. The end of a region's last default allocation lease writes one
more, once for each time the count returns to 0. Outside a transaction nothing else costs anything: no access to
storage, shared or not, does more than before. `RuntimeDiagnostics attempts` counts the entries with
the read set, so it shows one read more for each storage written.

*Layouts.* A live grant over a `SharedStorage` keeps the storage's identity hash
(`Grant::storage_hash`), since its return allocates nothing and must name the subject. The authority
tables hold the session's stripe table by reference. A region's entry in them has a second count, for
the default allocation leases of a transaction's operations. None of them is saved.

*What a program sees.* A transaction that handles `AccessSuspended` and tries the access again no
longer succeeds in the handler after the return: it runs again from its start and does not meet the
refusal. To wait, use `awaitAt:` and `awaitAt:put:`, or handle the exception outside `atomic:`.

**A known deviation from §1.3.** "Construction references must not escape into application state",
and a value's builder under construction is such a reference. The runtime accepts its store into
another object. Another execution that holds the object can then read the builder's contents once
they are completed in place, beside an older shared read: WS-RA's third case under "Not covered".
Without the escape nobody else holds a reference before the completion, and §3.4.1's table is right
that an immutable object needs no tracking. Refusing the store would test the stored value at every
store of a reference.

*Tests.* `ConformanceAuthorityViewTest` orders each event by checkpoints between two steps of an
attempt, over owned regions, ranges, shared regions and cells: what proceeded (F-34.3-245, -246, -249,
-253), what was refused and then repeated (F-34.3-250 to -252), allocations and plans, a borrow of a
region that a default allocation lease grows, what a program does after a refusal (F-34.3-453) and a
closed child's refusal (F-34.3-454).
`ConformanceWaitingAttemptTest` has the waits that give an attempt up and keep what it met
(F-34.3-448 to -452, -455, -457). In `mt-authority`: `grants::tests` for the locations that each event
moves and leaves, `fresh::tests` for the end of a lease, `tm::tests` for what an access and a refusal
record, and for the end of a default allocation lease between a verdict and its versions, and in the
middle of its event.

## Amendment (a hold is waited for without a bound, 2026-12-24)

D.6 said that a hold lasts one step, and `wait_for_hold` took a hold that outlasted 2¹² spins and
2²⁰ yields for the sign of a corrupt image. A commit's step grows with its writes. A transaction
that wrote 400 000 slots of one Array held them longer than that, and whoever met the hold got the
answer `CellError::Locked`, which each made an error of its own:

- an ordinary read or write, and an attempt's read, `NoSuchSlot`: a correct `at:put:` failed with
  `Improper store into indexable object`;
- a commit that waited for it, being the older transaction (B.9), `VmError::Layout`, which is fatal
  to its process;
- the failure encoder, a retry inside an attempt, and outside one a field reported as unreadable;
- Level 0's release (ADR-028 D.3), a recovery.

**The wait has no bound.** A program that meets a hold did nothing wrong and could only try again,
so an error of its own would tell it nothing. Every hold ends without the waiter's help:

- A holder waits for nobody but a younger commit, an ordinary writer and an event of the grants.
  The younger commit gives way to it (B.9), and the other two wait with nothing held.
- It neither allocates, parks nor reaches a safepoint, as before.
- An ordinary access holds its orec for two stores. Under `--low-latency` that is longer, since the
  store may first walk the objects still local to the process that the value refers to (ADR-037
  C.2). A commit has no such walk: the process's domain froze when the attempt began (ADR-037 H).
- It takes no lock of the authority tables, which a waiter may have in its hands. Debug builds check
  that where the tables are locked (`shared::holders::no_commit_here`). So such a wait ends, but it
  can take as long as the commit locks, validates and writes back, and everything that needs the
  tables stands meanwhile. The versions of the grants are where it happens: a stripe that a commit
  holds for a neighbour is waited for under the tables' lock (`grant_versions::current`, `change`).
- It may panic, which is a defect. The release build unwinds, and until now such a worker ended
  alone: what it held stayed held, and the others met the used-up bound. Now the process aborts
  with a line on standard error (`shared::holding`), as for a panic inside a stop of the world
  (ADR-032 A.3, slice WS-K88). Nothing else would be right. The commit may have written back a part
  of its values: with the orecs released, others would read half a transaction (§3.4); with the
  orecs kept, they would wait for ever. A heap with one worker unwinds as before, since no other
  thread waits there. What that worker runs afterwards meets the orecs held: an access reports it,
  but an event of the grants would wait for ever, since it asks only whether its stripes are free
  (`until_free`). No path is known that runs one after such a panic. An event that makes its change
  with its stripes held (`change_with`) ends the process likewise, with one worker too, since it
  does not know the heap.

*What the waiter still answers.* A stop of the world and a cancellation, at its next safepoint,
which comes after the hold. The holder reaches none before its release either, so a stop does not
come later for the waiter's sake; a cancellation comes later by the rest of the hold at most.

**A corrupt word is told by whose the hold is, not by how long it lasts.** A commit's hold names
its transaction's age. Every thread that commits has a note (`shared::holders`) with the age it
commits with, 0 outside a commit, and the number of commits it has begun. A waiter looks every 2¹⁶
waits. It answers `CellError::Corrupt`, in a release build too, when nobody can hold the word it
waits for:

1. the word is held with the age *a*;
2. a first look over all notes finds nobody with *a*, and sums the counts;
3. the word is held with *a*, read again;
4. a second look finds nobody with *a* and the same sum.

A transaction keeps its age over its attempts (A.1), so the two readings of the word alone would
not do: its commit may have given way after the first, and its next attempt may have locked the
same word before the second. The count shows that a commit began in between. The sum never falls,
since a thread that ends leaves its count behind.

The orderings:

- The holder stores the age, then the count, then locks (`compare_exchange`, SeqCst). It takes the
  age back after its last release of an orec. All of its stores are releases, so who reads what the
  thread stored after a commit sees that commit's orecs released.
- A look reads each count before the age beside it (both acquire). Who reads a raised count sees
  the age that was stored before it.
- Suppose a commit with *a* held the word when it was read in step 3. Its lock has been seen, so
  step 4 sees its count. If the first look had seen that count already, it saw the age as well, or
  what the thread stored after the commit's last release, and then the word would not have been
  held by it in step 3. If it had not, the sums differ. Either way the answer is not `Corrupt`.

The cost is three release stores for a writing commit; an ordinary access pays nothing. A hold
without an age, `TxLocked(0)`, an ordinary writer's or an event's, names nobody and is never called
corrupt.

*What else is checked.* A single worker that meets a hold panics in a debug build and answers
`Corrupt` in a release build, at once: nobody could release it. A hold without an age has no such
sign, so with several workers a debug build panics after 2²⁶ waits in which every look found one.
It counts yields and not time, so that a loaded machine trips nothing. The loader refuses an image
in which a cell of a shared storage is held. A binding's orec, the other one that an image carries,
it does not look at: a binding is an Array like any other, and to find them all would be a pass of
its own. So in a damaged image whose `var` binding is held without an age, `TxLocked(0)`, a reader
of it waits for ever, with several workers and in a release build, where it got an error before. A
stripe is never in an image.

`CellError::Locked` now means only a writer that met a `Granted` orec, and the encoder no longer
retries for it.

**Whom a large commit holds up.** Not only those who want what it writes. The slots of all shared
objects share the stripes (D.1), and 2¹⁸ consecutive slots of one Array lie under every one of them.
While such a commit holds, each access to a slot of a shared object waits, whichever object it is.
The cells of a `SharedStorage` and the `var` bindings have orecs of their own.

**What the wait leaves open.** The waiting worker is in its step. The processes in its queue run
only when another worker has run empty and steals them, so with a hold that is long and met by many
the session may stand for the rest of it. An access could leave its step and come back instead: an
attempt's read and a commit easily, the commit after it has given back what it holds; an ordinary
access only where the primitive has written nothing yet.

An event that makes its change with its stripes held (`change_with`) needs both at once, and gives
the first back when it finds the second held. Others who keep one of the two busy can make it begin
again each time. `change` takes them one after the other, and can lose each of them to others again
and again. No bound covers either.

The same is true of every access that waits for a hold, and of a read that finds its orec changed:
somebody else may have the location again each time. If that happens to a transaction that holds
others back by its marks (the amendment on the bound on discards), it stands inside a step. No steps
are counted, the marks stand as long, and it comes to no discard that would let it run alone. Each
release leaves a gap in which it can go on. So this is a limit that is practically impossible to meet,
and not an error.

*Layout.* None changes.

Tests: in `mt-authority`, `every_access_waits_for_a_commits_hold_however_long_it_lasts` (eight
kinds of access wait for a commit that stops with everything locked until each has waited more
often than the former bound), `a_hold_is_waited_for_as_long_as_a_commit_has_its_age`,
`a_transaction_that_commits_again_during_a_look_is_not_taken_for_nobody`,
`a_commit_that_asks_for_the_tables_is_reported`,
`a_panic_in_a_commit_others_may_wait_for_ends_the_process` and
`a_debug_build_reports_a_hold_that_never_ends`; in `mt-boot`,
`an_image_carrying_a_held_cell_is_refused`; in the corpus,
`testOthersWaitForTheCommitOfALargeTransaction` and
`testACancelledProcessThatWaitsForALargeCommitEnds` of `ConformanceRetryTest`.

## Amendment (a commit does not search its stripes for each write, 2026-12-24)

D.5's step 1 locks each distinct orec once. Slots of ordinary objects lie under stripes, of which
the session has 2¹⁸ unless told otherwise (D.1), so in a large transaction many writes meet a
stripe that the commit holds already. For each of them the commit searched the list of its stripes
from the start, to copy the version that the stripe had carried into the redo entry. The list grows
with the writes until it has every stripe, so the search made step 1 quadratic, with everything
locked: the slots of one Array lie under consecutive stripes, so its first 2¹⁸ writes met none
twice, but 400 000 writes took 9.5 · 10⁹ steps of the search and 1 000 000 writes 9.2 · 10¹⁰. The
slots of many objects meet earlier: 400 000 writes to 40 000 objects of ten slots, 1.5 · 10¹⁰.
(Counted from D.1's mapping of slots to stripes, not measured.)

Nobody read those copies. Step 3 and the releases look a stripe's version up in the list itself,
sorted by then. So step 1 no longer searches: the first entry of a stripe puts it on the list, and
a later one that finds the orec held with the commit's own age goes on. `RedoEntry::locked` is an
inline orec's version alone. Level 0's release (ADR-028 D.3) shares step 1. Its own validation
still searches the segment's writes for each read of a cell or a binding that the segment wrote; a
chain has 4 096 log entries at most.

*What stayed*, until the amendment "the indexes of a large attempt spread their entries". Step 3
looks up the redo entry of each cell and binding that the transaction read and also wrote, with
everything locked. The redo log's index places a location at `mix(hash, unit)` and probes linearly
from there, so the entries of one large storage form one run. When the runs of two storages meet,
which depends on their identity hashes, a look for an entry of the one can walk over the entries of
the other. For two storages of n cells each, all of them read and written, that is up to about n²
steps. The slots of ordinary objects are not looked up there while they are locked, only by the
transaction's own reads and writes before the commit.

The search also found a stripe that carried the commit's age without its lock, which would be a
corrupt word. Debug builds check that after the sort, for every entry
(`RedoBuffer::holds_the_stripes_of`).

*Layout.* None changes.

Tests: `locations_that_share_a_stripe_are_locked_once_and_a_colliding_write_is_a_false_conflict`
and `many_writes_over_few_stripes_lock_each_once_and_validate_their_reads` in `mt-authority`.

## Amendment (the indexes of a large attempt spread their entries, 2026-12-25)

The index of an attempt's redo log (D.4, M) is open addressing with linear probing. An entry's home
was `mix(hash, unit)`, which adds the unit after the product, so the entries of one large object
took consecutive slots, one run. That is no harm while the object is alone. When the home of a
second large object fell into the run, each of its entries walked to the end: at every search, at
its insertion, and again for all of them when the index grew. Two objects of n written slots or
cells each, whose homes lie g slots apart, took about n · (n − g) steps for one round of searches.
Whether they meet is up to their identity hashes; of eight objects with 65 536 written cells each,
two always do.

Where it was paid:

- in the body, at each read and write of a shared location: a search, and for a new entry the
  insertion;
- when the index grows: all entries again, inside the one access that made it grow, so that no
  cancellation and no stop of the world came through until it was done;
- in a commit's validation, for each cell and binding that was read and written, with everything
  locked (the amendment before): others used up the wait of D.6 and got an error;
- in a family's retained reads (ADR-020 D.4), whose index has the same homes but for the version,
  when a member that read two such objects joins them, under the family's delta lock.

**In an index of more than 8 192 slots the home is the read set's** (`tm::read_key`,
`tm::index_home`): the key is `((hash << 20) ^ unit) · φ2⁶⁴`, and the home is taken from its bits
below the top six. The entries of consecutive units lie all over the index, and two objects have no
long runs that could meet. A few strides between the units still make runs, as in the read set: of
5 000 units of one object, every 207th or every 1 449th one, a search walked over some 240 to 440
entries in a model.

**Up to 8 192 slots, that is 4 096 entries, it is `mix` as before.** Neighbouring slots of an
object have neighbouring entries there, which a small transaction may profit from; what it would
lose has not been measured. Two objects that meet there completely cost some 4 million steps in a
round at most. The bound is also the longest index that an attempt leaves to the next
(`RedoBuffer::clear`, `KEPT_ENTRIES`), so a small attempt never finds a longer one. An attempt that
has been large keeps the longer index until it ends, also after a layer's discard.

*Where the length changes.* The rule depends on the index's length alone (`tm::redo_home`,
`tm::retained_home`), and an index gets another length in four places: `reindex`, at growth and at
a thaw, `try_reserve`, which calls it, `clear`, which drops the index of an empty log, and the
growth of the retained reads. The first two and the last enter all entries anew. A layer's discard
and merge and a frozen form leave the length as it is.

The version is no part of the long home of a retained read, as it is none of a read set's. Two
versions of one orec never stand among the retained reads together: a contribution joins only after
`validate_contribution`, which finds the older of the two stale. And each probe compares the whole
entry.

*Layout.* None changes: these indexes are no part of an image, and they hold entry numbers as
before.

Tests: `the_entries_of_two_large_objects_do_not_meet_in_the_index` and
`an_index_changes_its_homes_with_its_length_and_loses_no_entry` in `mt-authority`.

## Amendment (a bound on the discards of a transaction, 2026-12-24)

§16.8.2 asks more than B.9 gave: "A quiescent transaction completes. After finitely many further
attempts, one attempt is established". ManyTalk discards attempts for causes that are its own. The
versions of a byte or word object cover 64 bits, so a neighbouring byte's write fails a validation,
for as long as somebody goes on writing it. Two locations may share a stripe. Every change of any
code moves the one code epoch. A commit or a release of Level 0 may hold an orec at the wrong moment,
and a grant over another part of a region changes the locations of the way up. B.9's backoff bounds
none of these.

**The bound.** For a transaction in which nothing of §16.8.1 occurs, ManyTalk discards

- at most 32 attempts,
- one more for each doubling from 2^16 steps up to the length of its body, its closed children
  included,
- one more for each time it waited for another process while the others were paused for it, or a child
  of its own ended fatally then. If that happens in every attempt, for want of memory say, this has no
  end: the resources that the body needs do not remain available then, which §16.8.2 presupposes,
- one more for each process that ended fatally beside it while it ran alone, out of memory say. That
  is at most one for every other worker until the others go on.

`docs/understand/architecture/transactions.md` publishes it.

**Two stages.** A transaction counts the attempts that conflicts discarded, from its first one on,
and those discarded in favour of an access that waits for a footprint (below). A wait for another
execution's grant neither counts nor resets the count. There is one *token* in a session, and it
gives its holder a *pause* of the others (`mt_authority::precedence`):

| Discards | From the next attempt on |
|---|---|
| 16 | **Holding back.** The transaction takes the token. Each further discard leaves a *mark*, what caused it. Whoever is about to change what a mark names waits; everybody else goes on |
| 32, or a ninth cause, or a cause without a mark | **Alone.** Workers run only this transaction's processes |

Holding back comes first because it touches nobody else: one long transaction that ran alone would
stop every core, those of processes that never touch its data too. It asks for the token at its retry
point: rolled back, in no attempt, with no orec and no grant of its own. Whoever finds the token
taken waits there and can be cancelled; the oldest that asked has it next. So this wait adds no
discard, and two transactions never hold each other back.

*Nobody waits behind one that waits for something else.* A transaction woken at its retry point
first looks again at what its attempt waited for. That may have been lent once more, and then it
waits for the borrow, while a younger transaction may run under that very borrow. So whoever parks
for anything but the token gives up its place among those that asked, and the next one is woken
(`Executor::park`, the one way to every wait); it asks again when it comes that far. The other ways
out of the retry point are the token, a cancellation and a fatal end, and the last two give the
place up as well. A hold at `#atomicRetrying` cannot come with a place: the arrival there is before
the transaction asks. A cancelled wait leaves nothing in the process either: `last_wait` is cleared,
so no commit of a cleanup passes as one that was held back.

**A lending behind which an access waits** (ADR-020 I.5). A transaction that lends a storage to a
child keeps the accesses of others to it waiting. One that waits when the child's grant returns goes
before the next lending of the storage, a policy of ManyTalk's for the progress that §4.16.6 asks for.
The next lending of the same transaction is refused then, under an enclosing grant too, and its
attempt discarded. A transaction that lends a storage on twice, beside processes that keep writing
it, lost every attempt that way, for as long as they went on. It accesses none of the cells itself
and waits for nobody's grant, so nothing of §16.8.1's table has happened to it, and §16.8.2 holds.

- Such a discard counts. It leaves no mark and does not lead to stage 2 by itself: an access that the
  transaction does not pass goes once, and running alone would not spare it that.
- *The holder of the token passes the ordinary accesses that began to wait after the transaction
  began*, in the plan of a lending and at a regrant in input order
  (`PendingRegistration::holds_back`). It lets one go first that waited before. So does a transaction
  that asks for the token next, at its retry point after 16 discards: otherwise it would wait there
  for accesses that others' lendings bring again and again.
- *One clock.* The transaction began when its first attempt drew its id, which is its age (ADR-020
  A.1); a retry changes nothing. An access began to wait when its process registered for the
  footprint, and the registration notes the id that the next attempt would get
  (`PendingRegistration::since`). It lasts as long as the wait, whatever holds the access back when it
  is issued again: another lending, a mark, or one after the other. A queued access that meets an
  ordinary borrow is not registered during that, since the borrower must not wait for it, and registers
  after it with its first moment (`AccessTicket::since`). A wait after a cancellation, and the next
  access of the same process, are new ones. An access that meets a mark before any lending waits for
  the end of one pause and passes the marks then; it is registered from its first lending on.
- *It passes no older transaction*, not alone either. A lending that an older one holds back is
  discarded, and the transaction waits for it at its retry point as before.

*The access gets its turn.* Only transactions that had begun when it began to wait may pass it, and
each has one outermost transaction to end: at most as many as there were processes with one open.
Whoever begins later goes behind it, with the token or without, however often the token changes hands.
A policy that passed every waiting access in a pause could not say that: two transactions that take
the token by turns would keep a third process's write waiting for as long as they go on (§4.16.6).

*The transaction gets its turn too.* A process waits in one place at a time. So at most one access
of each process waited before the transaction began, and each of them goes once. What such an access
needs is granted without the holder: a discarded attempt has returned its grants before the
transaction waits for anyone, and with them the token goes back, so whoever it waits for runs. At a
regrant, inside the attempt, the holder waits as everybody does, only for an access that no live
transaction-local grant keeps waiting (ADR-020 I.5, "The rule"); one that waits behind a second grant,
the holder's or another's, is passed.

So no circle closes. Passing somebody adds no wait, and the holder waits only where the rules without
a token let it wait. An older transaction that needs one of the holder's grants dooms the holder's
next lending or waits for its end; it never waits for a holder that waits for it, since the holder
gave its grants back first.

**A mark** is a stripe, a cell or a binding by its place, or the code epoch. The failing validation
finds the entry again in the logs, on its failure path, and only for the token's holder; nothing is
recorded in an access. A mark is advice, not a lock. Who passed the test before the mark stood makes
its one change, which costs one discard more, and D's protocol alone decides what an attempt saw.

| Who is held back | Where |
|---|---|
| an ordinary write to shared storage | `shared::plain_write` and `plain_write_unit`, the only two ways of the plain mode, before the orec is claimed |
| a primitive that writes several slots of shared objects | before its first write, for all of them (`Interpreter::pass_for`) |
| the commit of another transaction | after `#atomicBeforeCommit`, before the first lock |
| a release of broader Level 0 | before the first lock; it answers a conflict, and the segment's writes run as ordinary code |
| a change of code | the first line of the primitive, before the world stop |
| the establishment of an ordinary grant | where its plan is decided |

Each waits before any effect, on `WaitReason::Precedence` (kind `#precedence`), a cancellation point,
and is then issued again from its start. **Who was held back once passes the next time without a
test.** One pause at most delays each write.

*A mark never holds a primitive back between two of its writes.* Marks are set without a stop of the
world, so one may be set after a primitive has looked for those that stand. It enters its pass all the
same, whether a pause stands or not. Without that an append to a shared `StringBuilder` waited before
its last count and then appended a second time. It is the only primitive that writes more than one
shared location in ordinary code. Grants cannot come between: they are installed in a stop.

*What could go round the test.* Compiled code stores in place only for a tag in the process's write
set, which a shared region's tag never enters; every other store is the interpreter's or a primitive's.
Level 0 writes shared storage through its release alone. The holder of an exclusive borrow stores in
place and changes no version, so it discards nobody. The return of a grant, the end of a default lease
and an actor's acceptance are not held back: they run in settlements and cleanups, which do not wait,
and the transaction may be waiting for them. Each happens once for a grant, and new grants wait.

**Alone** the pick sets aside every process, driver and helper entry that is not of the
transaction's family, and a foreign run ends with its quantum. The attempt begins only when no
foreign run is left, so nobody disturbs it from its start on.

*The wait for that* is part of the pause for the others and not for the family. One instruction of
another worker bounds it from below, a primitive over a large object say, and nothing bounds that.
So the attempt has all the steps of its pause, however long the wait was, and both are owed. The wait
has a limit of its own, as many steps as the pause. If it ends there, the others go on, and the next
pause, wait and attempt, is twice as long, as after a discard; but no attempt was made, so the bound
above does not count it. An instruction that ends is outlasted in the end.

A commit of many writes is such an instruction, and so is the step of whoever waits for what it holds
(the amendment "A hold is waited for without a bound"). The wait can last as long as all the commits
together that the foreign runs still come to. Each of these runs ends with its quantum, and no new one
begins. The price: a look at the workers counts as one step and yields the thread, and the others are
owed as many ordinary steps, which pass much faster. So they nearly stand still for the rest of such a
commit, pause upon pause. That is accepted, because it is rare: a hold costs a transaction one attempt
(the amendment "Who gives way waits for the end of that hold"), so the large commit itself brings
nobody there. The transaction must have lost 32 attempts to other causes and ask at that moment.

A worker in a call of the host may wait for as long as the operating system likes: for the reader of
the command's output, or for a free thread of the service pool. Such a run counts as none
(`Scheduler::go_away`, `progress::Away`). At the call's return the worker sets its word and then
reads the state; the token's holder changes the state and then reads the words, all in one order, so
one of the two sees the other. If a pause stands, the worker counts as away on and the process is set
aside before its next instruction: the primitive's send ends the step with its answer in place
(`Interpreter::answer_after_a_call`), and the unwinding of an exception that nobody handles begins with
the next step after its report (`Process::unwind_next`). It does not wait inside the call: the executor
alone can tell whether the caller is of the transaction's family. No code of an attempt calls the host.
The guard lets go when the call panics. A stop of the world does not wait for output
(`Interpreter::in_host`). *Not cured:* it still waits for a worker in one of the host's synchronous
services, transaction or not.

*A fatal end beside it.* The report of a fatal end is such a call too, and the process has nothing
left to run. It is not set aside: its creator and its siblings learn of its end at once (§10.5). Its
settlement returns grants, which changes versions, and can discard an attempt. That is

- one discard at most: the worker counts as running from there on (`Scheduler::run_on`), and the next
  attempt waits for the end of that run. It has a pause of its own, as long as this one
  (`Precedence::excuses`), not what this one left of it: the body may fit into a whole pause only.
  Only such an end does that. After any other discard the next attempt has what the pause has left, so
  that a cause nobody knows of cannot hold the others back for good.
  This rests on a premise. A second report inside a settlement, of a turn's end say, makes the worker
  away again, and no version changes after it. A change that returns a grant there breaks the bound;
- one process at most for each worker: its next pick sets aside what it finds, and a driver looks
  before it starts another position (`Executor::starts_another`).

*A fatal end of its own.* A process of the family that ends fatally ends the pause before the report:
the report waits for its reader, who may be held back. Whom the pause had set aside is queued on that
very worker, and the others take it over during the call (`Scheduler::mark_stalled`; ADR-011's amendment
"A host call and the queue behind its caller").

**When a pause ends:**

1. *The transaction is established or ends otherwise*, by a cancellation too.
2. *Its steps are used up.* A pause lasts 2^16 steps of the family at first, looked at after each
   quantum, and twice as many with each further discard. So a body that never ends stops nobody for
   good (§27.2), and one that is only long gets its time. The attempt runs on beside the others, and
   the count stays.
3. *A process of the family waits* for anything but its own family. `Scheduler::park` is the one way
   to every wait, and `WaitReason::is_for_own_family` classifies each reason in a `match` without a
   wildcard, so a new reason does not compile until somebody has decided. The token goes back before
   the process counts as waiting: it may be waiting for a borrow of a process that is held back
   (§§4.14.2, 16.9). The family's own waits, `#scope` and `#turn`, keep it. Behind them stands a
   member that runs, or one whose own wait has given the token back.

The token and the marks go back with every end. Then as many steps are owed as the pause took, before
the next pause begins, whoever asks for it. Steps are counted at the end of each quantum. One in which
the transaction ends the pause itself pays, so a pause of less than a quantum may leave nothing. Every
process's steps count, and the scheduler serves all of them by turns, as without a pause (§27.2). The
former holder's count too: beside a body of its that never ends, and with nobody else to run, a debt of
the others alone would never be paid, and the next transaction would wait for the token for ever.
Nothing is owed any more when nothing can run.

*Whether anything can run* an idle worker asks before it ends a pause or cancels a debt
(`Scheduler::nothing_can_run`). The queues and what the workers publish are not one observation: a
worker takes a process out of a queue before it publishes the run, and queues it again before it
publishes the end. The suspicion of a deadlock asks the same and looks a second time in a stopped
world. That does not fit here, since the stop would wait for a worker in a call of the host, which
counts as at rest. So each worker's word also counts its runs, and the look reads the words twice,
the queues and the slots in between: when no word says that its worker runs and none has changed,
nothing that could run at the first reading has parked since, and what is on its way out of a queue
shows in its slot. The pause or the debt that ends is the one that stood before the look; a second
idle worker, late with its answer, ends nothing.

*What lies between two pauses.* The debt, whoever has the second one. The only pauses without it are
those that follow a discard by a fatal end (above), at once and in the same length. Each such end leaves
its worker with nothing to run, so others are held back in one go for at most as many pauses as there
are workers.

*How long a pause may become.* Each discard that counts doubles it, from 16 on in the first stage and
from 32 on in the second; one by a fatal end beside it does not count. Nothing caps it: a finite body
that is longer than a cap would never have a whole pause, and §16.8.2 promises its completion. Steps
are those of all processes of the family together, on whichever worker they run.

**The family is never held back.** Members write into redo buffers and establish only
transaction-local grants, so they reach none of the points above, and the commit of the token's holder
passes. While it runs alone, the pick asks a process for its family and a driver for its operation's.

**Members.** A member that runs again because a base read of its own went stale counts as a discard of
the transaction. Where the count reaches 16 or 32 that way, the outermost attempt is discarded, so
that the transaction comes to its retry point. A member that runs again because of what its own
transaction did before it does not count. That happens once to each: n members take at most 2n runs.

**Alone, no cause is left** but the fatal end of a process of others (above), which the bound counts.
Every site that discards an attempt:

| Site | Why not while the transaction runs alone |
|---|---|
| `ReadInvalidated`: an extension, a refusal's ground | needs a version changed after the attempt began. Writers are ordinary writes, commits, releases and events of grants, all of others. The family's own make no version: its writes stay in redo buffers, and transaction-local grants and members' default leases are no events |
| a hold of a location that it reads | none: it is waited for without a bound (the amendment above), and the read then sees the new version or extends |
| `ValidationFailed` | as the first. A stripe that the transaction both read and locked is told apart by `locked_version` |
| `OlderHolder` | no other commit runs |
| `AuthorityChanged` | needs a grant established since the write. The transaction's own returns and registrations are refused inside an attempt |
| `CodeChanged` | every site that moves the epoch is refused inside an attempt |
| `Doomed` by a retained read gone stale | as the first |
| `Doomed` by another execution's grant (I.4) | possible: an ordinary grant, or one of a paused transaction. The transaction then waits at its retry point and gives the token back. §16.8.1 attributes it: a process "holds a grant behind which an access of the attempt must wait" |
| `Doomed` in favour of whoever waits for a footprint (I.5) | possible, for an access that waited before the transaction began, or for an older transaction. It then waits at its retry point and gives the token back: one of the times that the bound counts apart |
| `Doomed` at a fatal end | the transaction ends |
| `Exhausted` | no retry: an abort with `ResourceExhausted` |
| a collection between or during attempts | stripes are found by identity hash and other orecs lie in the object, so no version changes |
| Level 0 of the transaction itself | an attempt issues nothing, and an open chain is resolved before `atomic:` |

A transaction that uses up the session's attempt identifiers ends with `ResourceExhausted`, as before.

**Cost.** One word holds the state. While no pause stands, one relaxed load of it and a branch at
each ordinary write to shared storage, each commit that writes, each quantum's end, each park and
each pick of an idle worker. Each pick publishes its run with a sequentially consistent store in
place of none, loads the state in that order and stores once more at its end; what it stores counts
on from its own word. Each call of the host adds two such stores and a load. Nothing for unshared
storage, reads, sends or allocation. The look above costs a pass over the slots, by a worker with
nothing to do while a pause or a debt stands.

*Layouts.* `AtomicPhase::Retry` and `Attempt` carry the count, `TxRoot` its family's; the phase keeps
it in one byte, 255 for more, so `NativeKind` stays at 48 bytes. Neither the image nor the bytecode
changes.

*What a program sees.* A transaction beside a busy writer of a neighbouring byte completes. Now and
then an ordinary write to shared storage, a method's installation or a borrow waits a moment for a
transaction. `RuntimeDiagnostics processes` shows such a process waiting on `#precedence`, and
`waitChains` names the transaction it waits for.

*Rejected.* Running alone at once is the simplest and stops every core for each such transaction.
Finer versions, one for each byte, cure one cause of five. A lock on what the transaction read would
need the locations before the attempt, and a lock order across user code.

*Tests.* `ConformanceProgressTest` (F-34.3-429, F-34.3-431): each stage seen, an endless body in
each, a borrow held by a process that is held back, closed children in each, a body longer than the
first pause, a cancellation of the one held back, two transactions that both ask.
`Level0ProgressTest` for speculative accesses (F-34.3-432). `TransactionPrecedenceWaitTest`: a
storage lent once more while its transaction waits for the token, and a cancellation of that wait;
who goes first where the token's holder lends a storage behind which somebody waits, an access that
waited before, one beside two transactions that take the token by turns, an older transaction, and a
write that a mark holds back behind a lending. In `mt-interp` `tests/transactions.rs` the wait for
another worker's long step, a call of the host and what follows it, and a mark set in the middle of an
append; in `mt-sched` the look at whether anything can run, in `mt-authority` `precedence::tests`, in
`mt-process` the classification of the waits.

## Amendment (who gives way waits for the end of that hold, 2026-12-25)

B.9 lets a commit that meets an older one's hold give everything back and try again. It tried again at
once, after 64 yields at most, and a large commit lasts longer (the amendment "A hold is waited for
without a bound"). A small transaction that writes one slot under a stripe of the large one, without
having read it, lost 32 attempts to one hold that way. Then it ran alone, and all other processes stood
still until the large commit was over, those too that needed nothing it held.

**Now it waits** (`Tx::outwait`): after it has given back what it locked and has named the cause to the
token, before it answers the conflict. One hold costs a transaction one attempt, however long it lasts.

- *For one hold.* It is the first location in the order of the writes that an older commit holds. The
  wait is over as soon as the word names somebody else or nobody. Otherwise short commits, one after the
  other, could keep it there. A transaction keeps its age over its attempts, so its next commit may be
  taken for the same hold; it has few of them.
- *With no location held*, like an ordinary access (D.6). The attempt still has its transaction-local
  grants, which go back when it is rolled back, so whoever waits for one of them waits for the length
  of the hold too. No cycle forms: a commit in its step waits for no grant, it answers
  `AuthorityChanged`. A cancellation is delivered at the retry point after the hold, as it is after an
  access that waited.
- *One worker* waits for nobody: no hold outlasts a step there.
- *A word that no commit stands behind* is corrupt, which the wait finds (D.6). Such a commit was tried
  again for ever before.

**Who else meets a hold:**

| Who | What happens |
|---|---|
| an ordinary read or write, an attempt's read | it waits |
| the validation of a read, at an extension or a commit | the attempt is lost, once: the next one waits at that read |
| the events of the grants | they wait, with no stripe in their hands |
| a release of broader Level 0 | no attempt is lost: the segment's writes run as ordinary code and wait there |
| an older commit | it waits with its locks, for a younger one that gives way or finishes |

**Beside a transaction that has the token** nobody waits for a holder that the token holds back. A mark
holds a commit back before its first lock (`#atomicBeforeCommit`), and a commit inside its step is
neither held back nor set aside. So whoever holds a location comes to its release. The transaction that
runs alone begins when no other worker is inside a step, so no hold is left to meet; one that holds
others back by marks waits here as it does at a read.

*Cost.* Nothing where a commit does not give way. One that does looks at the orecs of its writes once
more, up to the first that is held.

*Layout.* None changes.

Tests: `one_hold_costs_a_transaction_one_attempt_however_long_it_lasts` and
`a_commit_that_gives_way_waits_with_nothing_held_until_that_hold_has_ended` in `mt-authority`;
`testASmallTransactionLosesFewAttemptsToALargeCommit` in the corpus's `LargeCommitTest`, and
`testACancelledProcessThatWaitsForALargeCommitEnds` there for the cancellation. The release gate's runs over
many seeds leave that class out for its many allocations.

## Amendment (a turn for each slot, 2026-12-26)

I.2 kept one order for all waiting accesses to a storage, and the amendment on the waiting accesses'
turn left it so. §4.14.2, "Waiting order", keeps the order "for each slot, not for the storage", and
"accesses to different slots are not ordered against each other". The difference shows where an access
has its turn and does not proceed yet: a script holds it at `#awaitBeforeAccess`, or its write waits
until the pause of a transaction ends that conflicts keep discarding (§16.8.2). It then kept the
accesses to every other slot waiting, although nothing suspended them.

**The rule.** Each slot has a turn of its own. It is the first access's to that slot whose wait has
ended (`AuthorityTables::next_access_to_wake`), and an access that the grants admit waits behind an
earlier admitted one to the same slot only (`waits_its_turn`). What "its wait has ended" means is
unchanged, and so is everything else of that amendment, read for one slot.

**The queue.** One for each object that accesses wait for, a storage today. A ticket names its slot
(`AccessTicket::slot`), and the tickets are kept by slot and, for one slot, in the order in which they
came: the order of a slot is the run of its tickets. A queue, a transaction-local grant's lease queue
and a pending count are found by what they serve in a hash map, no longer by a search over all of them.
A storage's key is its oop. A collection that moves it rewrites the key, and the map is entered again in
place at the end of that visit; its order shows nowhere. An access's `AccessWait` frame is what it was:
the ticket's number is unique in its queue.

**A return** finds, under the lock that removes the grant, one access for each slot that has a waiter
whose wait it ended, and wakes each once after the lock (`AuthorityTables::turns`,
`Scheduler::wake_each`). It may not allocate, so `Turns` has room for 32 in itself. The slots beyond
them it asks for under a new lock, 32 at a time (`further_turns`), by the queue and the next slot. No
wake is lost in between. Whoever waited for such a slot at the return is still queued, or has left and
passed the turn on; whoever began to wait after it has judged itself without the grant; and a queue that
was freed meanwhile is not found again, since its entry's generation has moved on. An access that was
woken by somebody else in between is woken once more, which is harmless.

**An access that leaves, or was woken and waits on,** gives the turn to the next one of its own slot
and does nothing for another: no wait for another slot ends by it, and whoever has the turn there has
been woken since it last looked, or one before it to that slot has.

**A transaction at its retry point** names its slot too (`RetryWait::Grants { storage, slot, op }`),
and so does its registration (`RetryWaiter`), one list with the operation in place of two. It is in no
slot's order. A return over the storage wakes them all, whatever their slots, and each judges itself
again.

**The pending count** (ADR-020 I.5) stays one for each storage. A ticket's registration names its slot
(`PendingRegistration::slot`). As long as a storage is lent as a whole, a transaction-local grant covers
the slot of every waiter, and the count holds back what it held back before. (Since a transaction lends
parts, a registration holds back the loans of its own slot: ADR-020's amendment on the loans of a part.)

**A denied allocation.** The room for a ticket, for its queue, and for its registration in the pending
count is secured before anything is entered (§27.6.2). When it is denied the access signals
`ResourceExhausted`: nothing is queued or registered, the slot is unchanged, and no other access is
affected. Until now such a denial ended the runtime. One registration is made without room secured for
it, as before: that of an access which is queued already and begins to wait for a transaction-local
grant (`AccessQueues::set_local`). Whoever secures it as well must let the refused access leave its
queue (`Decision::NoRoom` in mt-facilities' `shared.rs` does not, since nobody who meets it today is
queued), or the turn of its slot stays with it.

**What it does not do.** A grant covers a whole storage still, so the verdict on an access does not
depend on its slot. The row F-34.3-434 needs a part that is lent while another has come back. It waits
for the lending of a part, and passes through this order then. *Changed* with the loans of a part (ADR-018's
amendment): the verdict is the slot's, and the row has its test in `ConformanceSharedStorageLoansTest`.

**Cost.** Counted in accesses that are judged, each of which goes through the shared-storage grants of
the session: a return judges each waiting access at most once, for each slot those up to the first whose
wait has ended. For one slot that is what it was. For several it is more where the one order found an
access early, and never more than all of them, which it was before when no wait had ended. An access
that leaves or waits on judges the ones to its slot up to the next that may go on, no longer those to
the others. Finding a queue does not look at the others any more. Finding a ticket in its queue by its
number reads the ones before it, and removing it moves at most half of them all, as before; so does
entering one now, where for one slot nothing is moved. An access to a storage that is not lent pays
nothing. Not measured.

**Many waiters at many slots** (*counted 2026-12-27*). So n accesses that wait for n slots of one storage take n²
steps under the tables' write lock beside other workers, although none of them concerns another. A balanced
tree of the tickets, by slot and number, was built and counted, and the list stayed. Tickets or nodes looked at for all n
together, from the first that waits to the last that leaves, and, after the plus sign, the tickets that the list moved:

| Four workers, the borrow returns | 4 | 16 | 100 | 1,000 | 3,000 |
|---|---|---|---|---|---|
| list | 65 + 2 | 379 + 22 | 7,086 + 776 | 286,553 + 56,536 | 3,617,512 + 593,093 |
| tree | 96 | 606 | 8,361 | 126,109 | 497,481 |

The tree costs more up to some hundred waiters, and it pays from about a thousand on. A storage has a handful as a
rule. A list for few and a tree for many would be two implementations of one rule of fairness.

> **Known cost: large loans in two transactions** (*counted 2026-12-28*; §4.16.6, ADR-020 I.5). A plan of a
> transaction asks each pending count whether what is waited for overlaps it (`pending_conflict`), once in the
> validation and once in the acceptance, under the lock of the tables. The parts of the plan are compared with those of the loan
> that somebody waits for, each with each, although the two may be loans of storages that have nothing to do with
> each other. A union of 1,000 beside a loan of 1,000 takes 1,001,001 comparisons each time, one of 3,000 beside
> 3,000 takes 9,003,001.
>
> It takes two transactions that lend that many parts to their members at the same time, and somebody who waits for
> one of the loans from a transaction or at an object of a region. An access outside a transaction that waits
> for a cell of a storage costs one look for each part of the plan, and the same union is found at its first part. The
> sorted list of a request (`SortedParts`, ADR-018) would do here what it does beside a live loan. It is not built,
> since no program is known that needs it.

*Layout.* `RetryWait::Grants` gains the slot; `NativeKind` stays 48 bytes.

Tests: in `mt-authority`, `grants::waiting_order`: a return over 100 slots, a queue that is freed
between two batches, every allocation of a queueing access denied in turn, the judgements counted, and
random runs against a model, with accesses that are cancelled, wait on or are slow to proceed at any
point. In `mt-facilities`,
`a_write_that_a_mark_holds_back_keeps_the_turn_of_its_own_slot_and_of_no_other` and
`an_access_whose_wait_cannot_be_recorded_is_resource_exhausted_and_leaves_nothing`. In the corpus's
`AwaitAccessTest`, `testAnAccessToAnotherSlotDoesNotWaitForOneWhoseTurnHasCome`, which ends in a
deadlock without the change, and `testOneReturnEndsTheWaitsForManySlots`.

## Amendment (a process's name is a label, 2026-12-30)

§4.9 says since 2026-12-30: "The name of a process is a label for diagnosis. Notwithstanding §16.6, a process may set
its own name inside a transaction too. The change takes effect at once, is no part of the transactional state, and stays
when the attempt is discarded." Up to 0.11 the entry checkpoint held the name (C.4), so that a retry, an abort
and the discard of a member's contribution (ADR-020 D.4, F.1) gave the process its old one. Others had seen the
new one in between, which no rule allowed.

- `EntryCheckpoint` has no `name` any more, and neither the rollback of an attempt or of a layer nor
  `discard_contribution` writes the `NAME` slot. That one needs no `Process` object of the member then.
- Nothing dangles: the name is a completed copy that lies outside every attempt (C.6, amendment of 2026-12-27).
- Only a completed `String` is a name, so no object of an unfinished transaction gets out by it.
- Refusing the name inside a transaction was the other way. 89 of the image's 4,074 tests give one there, above all
  members of transactional collections, which a diagnosis tells apart by it.

Tests: `ConformanceRollbackTest>>testTheNameThatAProcessGivesItselfOutlivesTheAbort` (F-34.3-906), `ProcessNameTest`'s
`testANameGivenInANestedTransactionThatAbortsStays`, `testANameGivenInADiscardedAttemptStays`, and
`ConformanceCallbackIdentityTest>>testTheNameThatACallbackGivesItselfSurvivesItsAbort` (F-34.3-906).

## Amendment (B.3, B.10: a changed class layout discards an attempt at once, 2027-01-01)

§28.3: a layout modification discards an attempt that has written a named field of an instance. B.10 meets a changed epoch at the next
send, at a read of code metadata and at the commit. Between two sends code goes on, and reads what it has written itself by
slot numbers. After a changed layout these may be others.

- **Every open attempt is discarded, before its next instruction.** §28.3 allows that for any attempt; to find out which have written
  such a field would save a retry in a rare event. The comparison is at the beginning of a quantum (`poll_layout`), since the change comes
  while every worker is between two. A process that waits in the host is asked when it comes back. A Level 0 shell and a chain are asked as well.
- **The undo log is translated, not replayed.** The change visits all roots with its plan open, and each entry takes the number that its slot has
  afterwards. So the event needs no process to roll back, and doesn't wait for one. An entry of a removed variable becomes
  `Undone::Nothing`. The log's index by location is built anew when it is asked next.
- **The redo log and the read set stay as they are**: nobody reads them after this.
- **A bound holds** (§16.8.2): such a discard is counted as one by a change of code, and a transaction that conflicts
  keep discarding holds the next change back.

## Amendment (I: the waiting-access selection, 2027-01-01)

§4.14.5 "Waiting accesses to the objects of a shared region": inside `SharedRegion awaitAccessDuring:` a slot access that an ordinary grant suspends waits
for the grant. F-34.3-436 to F-34.3-441. The allocation that a grant excludes, and the copies, are the next amendment.

**The wait is the one of F.3.** Every place that reads or writes a slot can already wait for another transaction's grant and make its access again from
its start: a bytecode, a primitive that reports its faults through `primitives::fault`, an attempt at its retry point. So nothing of the kind is built a
second time. The slow path of the barrier (`barrier::decide`) answers `Coordinate(lease)` where it would answer `Suspended`, if

- the process has the selection (`AuthorityContext::awaits`),
- the object lies in a shared region of ordinary objects, and
- neither the process nor a structured ancestor holds a grant that suspends the access (`AuthorityTables::awaited`). The selection holds the ancestry, which
  never changes, so that the barrier needn't ask the ledger.

While a grant covers a shared region's object no verdict on it is cached (J.6), so every access comes there. Without a selection a refusal pays one test of a
pointer, and an admitted access nothing. Of several grants that suspend it the access waits for the outermost, which returns last. The holder of an exclusive
grant waits for what it has lent on, and not for the grants around its own.

**The order of each slot** (§4.14.2). A transaction-local grant is waited for in no order; here the order is kept for each slot. The access takes a ticket in the
queue of its object, as one to a `SharedStorage` does (I.2), which names the one grant it waits for (`AwaitedGrant`), and registers in the queue of that
grant. So its wait has ended exactly when that grant is gone, which a return and a leaving ticket can judge without the contexts and without an
allocation. A return wakes everybody who waits for the grant; each looks again. It lets another go first whose ticket for the same slot is older and whose grant
is gone as well. If a grant accepted meanwhile suspends it, it waits on for that one and passes the turn on. The ticket stays until the access has its
verdict (`Process::access_ticket`, released beside the pending counts of ADR-020 I.5), so nobody passes between the wake and the access.

A ticket keeps a slot's number beside an object, as a grant over a named variable does. So in the one visit of a change of a class's layout (§28.3) it takes the
number that its variable has after it, and the tickets are put in order anew (`AccessQueues::trace`, `SuspendedAccess::trace`). One that waits for a removed
variable gets the number of none; its access is made again and refused.

A return wakes more processes than can go on where many wait for one slot: each is woken once more by the one before it. The alternative, a return that
finds the first of each slot, would have to search the queues of all objects beneath its footprint while it may allocate nothing.

**In a transaction** the attempt retries and waits at its retry point for the grant (`RetryWait::Lease`), holding nothing (I.3). An ordinary grant has no pending
count there, and the transaction leaves those it is registered in: whoever holds the grant may need a transaction-local one before it returns it.

**The selection** is a field of the context and no frame. `awaitAccessDuring:` restores it through `ensure:`, and a retry and an abort through the entry
checkpoint (C.4). A fork takes it from its owner as it is accepted, and the positions of a collection from their operation's record.

**What doesn't wait.** A description of a failure: it judges access at the moment at which it is made (§19.11.5; §4.14.5 "Limits"; F-34.3-914), and takes
what it may not read for unreadable, here as under a transaction-local grant. So does the summary of an offer. The runtime asks for it with the selection
put aside (`local_grants::resolve_at_once`), so that a loan refuses there as it does outside an extent: an attempt records what the refusal rests on, and
doesn't join it to what it reads once the loan is back (§4.14.2). A handler is code of the program, and its reads wait.

**What makes an access again must not have stored before.** Builds with debug assertions judge it: `mt_heap::issued_again` notes the first store of a primitive
into an object that was there before it, and a primitive that then parks stops the program. `MANYTALK_ACCESS_ASKS=N` has about one access in `N` begin
again, at any place at which a wait for a grant may begin. The whole suite passes so with one in two and one in five, under the reference executor, and with one in
four on three workers, and no primitive stores before it asks.

**Rejected:** a list of waiting accesses for each grant, in the order of their slots, which a return would walk: an access that waits on for another grant would
lose its place. And a frame beneath the re-executed instruction, as I.2's for a `SharedStorage`: the frames of a bytecode's own activation would have to lie
above it.

## Amendment (J.2: an allocation waits in the selection, and a copy takes four steps, 2027-01-02)

§4.14.5 "Waiting allocation" and §28.2 "The destination at the acceptance". F-34.3-442 to F-34.3-445 and F-34.3-610 to F-34.3-614.

**The allocation.** Inside `SharedRegion awaitAccessDuring:` an allocation into a shared region that an ordinary grant over the whole region excludes waits for
that grant. `growth_admitted` answers `Coordinate(lease)` where it would answer `Suspended`, for the outermost such grant
(`AuthorityTables::growth_awaited`), unless the process or a structured ancestor holds one. The rest was there for another transaction's grant:
`allocation_waits` parks the primitive, which begins again from its start, or has the attempt retry. It waits in the grant's queue alone, without a
ticket: no allocation conflicts with another. An exception, a block and a value under construction go to the working domain as before, which is asked
for nothing. And `AllocationDomain admitsAllocation`, a question, waits for no ordinary grant: it answers false, so that a report on a failure goes
elsewhere at once.

**The copy** (`shallowCopy`) asked for its receiver first and for its destination once. It now asks for the destination before it reads, so that a sealed
region refuses a copy that would otherwise wait to read, and a second time when every field is read and validated. What it allocates in between
is storage of the copy. It becomes an object of the region when the second question admits it, with no safepoint between that and the answer, or is
garbage that nobody has seen. Until now a loan that began while the allocation stopped was overlooked: the copy read after the loan had begun, and
joined the region all the same. For `new` that was and is no fault, since a fresh object says nothing about when it was made.

**What a wait leaves behind it.** A primitive that waits begins again from its start, and for a copy that would be wrong twice. One whose read waits would
ask for its destination again: if that is lent meanwhile, the copy waits for it, and a writer that began to wait for the same variable later goes first
(§4.14.2). And one that waits at its acceptance would read again, which §28.2 rules out. So the process remembers how far the copy has come
(`Process::copying`, `CopyBegun`): that the destination has admitted it, or the filled storage itself, which a collection then finds there. It is set as
the copy parks, taken as the send is issued again, and gone with the wait, as the ticket is: after a cancellation, and where the send finds another method.
At the acceptance the ticket of the variable leaves, since the reads are made. In a transaction nothing is remembered: the attempt begins again as a whole.

**Accesses made to begin again** (`MANYTALK_ACCESS_ASKS`, above) include these allocations. The whole suite passes so with one in two under the reference
executor and one in four on three workers.

**Rejected:** a buffer for what has been read, from which the object is made at the acceptance. Every copy would be made twice, or the one into a shared region
in a way of its own; and the buffer would need what the filled storage has already, a root.

## Amendment (J.2: children allocate in a selected shared region, 2027-01-02)

§4.21.2 "Direct shared allocation", §4.14.5 "Structured children". F-34.3-524, F-34.3-538, F-34.3-544, F-34.3-545, F-34.3-548 to F-34.3-550 and E-33.6-43.
J.2 had left the children in their invoker's own domain.

**The region is the ground of the child's selections.** `children_default` answers `ChildDefault::Shared` where the invoker has such a region selected and the plan
doesn't ask for private allocation. The child starts with the region in `AuthorityContext::shared_default` and beneath its `alloc_stack`. Every allocation asks
for the innermost selection already, and so do a copy, the wait inside `awaitAccessDuring:`, the refusal while the region is lent, the operations that the
child starts itself, and compiled code, which leaves its short path under a selection. So none of them knows of the new case. A selection that ends
uncovers the region again (`set_selection`). The positions of a collection take it from their operation's record (`ScopeRecord::shared_allocation`), as they
take the waiting-access selection.

There is no lease: nothing is counted with the region, nothing is validated at the acceptance, and nothing returns. A lent region refuses the child's allocations
one by one, and not the operation.

**The working domain** is the child's home region, made when it is first needed, since it has no default lease (`runtime_tag`). So far the default domain and the
working domain were the same for every process, and `select: nil` named both. Now they differ for such a child:

- `AllocationDomain current` answers nil where nothing is selected, and `select: nil during:` leads to the default domain, which is the region. The child gets no
  capability for it that way.
- `workingDuring:` leads to the working domain, and `isWorkingDomain` tells whether the process is there. Every place of the kernel and the tools that said
  `select: nil` meant that one: what is made for a plan and its requests, which may refer to what a shared object can't hold, the counts of an answer plan,
  the parts of a footprint, what a `Warning` prints, and `reporting:`, whose report would otherwise end in the refusal that it reports. None of them
  says `select: nil` any more, and no new one may. `testWhatTheKernelMakesForTheChildLiesInItsWorkingDomain` lends the region and has them all made in a child.

**What a program notices.** An Array that such a child writes as `{ part }` is an object of the region as well, and refuses what is the child's own. That follows from
the text and isn't softened: with `collect:` under the same selection it has always been so.

**Rejected:** a wrapper around the child's block that selects the region. It would show in `AllocationDomain current`, an exception of the child would pass
through it, and a collection would pay for it at every position. And a fourth kind of default domain beside the selections: each of the places above
would have had to ask for it.
