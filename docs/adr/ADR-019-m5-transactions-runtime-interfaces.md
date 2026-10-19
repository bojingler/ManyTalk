# ADR-019: M5 runtime interfaces — transactions: attempts and rollback coverage, the shared-memory protocol, failure export, suspended and waiting access, shared regions of ordinary objects

Status: Proposed (defaults apply until the owner decides). Written as the design round of
milestone M5 (2026-10-20), as ADR-011 was M2's, ADR-017 M3's and ADR-018 M4's. It completes the
transaction design that ADR-006 left Proposed ("TL2-hybrid transactional memory", "Failure
export") and answers what the acceptance review assigned to this round: ADR-006's four open
questions, the reserved failure pool and the causal depth (ADR-011, decision queue item 5), the
orecs of region 0 and the abort boundary's handler interception (ADR-006 hooks 1 and 3), D19's
two transactional questions and ADR-014's open question on services. Closed children and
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
ADR-006, ADR-011, ADR-014 (and its amendment for §4.9.1–4.9.2), ADR-015, ADR-016, ADR-018

## Context

Milestone M5 is spec stage 5: "strong isolation, tentative consistency, execution-state rollback,
and failure export" (§34). Its exit (`docs/roadmap.md`) is every stage-5 row of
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
  layer map of `docs/architecture.md` names a `TxPolicy` trait through which "the interpreter and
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
  `return_exclusive` (orecs `Granted` during an exclusive borrow, `Unlocked(saved + 1)` after it),
  `write_granted_cell`. The cells are reached only by the `shared*` primitives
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
  `mt-interp/src/primitives/mod.rs`, `mt-facilities`, the `Web-*` host table) has 218 entries:
  Pure 22, ImmutableRead 36, ManagedReadWrite 37, ProcessState 41, Authority 20, Suspension 16,
  IndependentCreation 3, External 12, ReflectiveModification 6, Diagnostics 17, Unclassified 8.
  Twenty-three `process.txn.is_some()` checks in eleven files refuse region creation, child,
  actor, scope and collection creation, endpoints, transfer units, shared-storage creation,
  `transcriptWrite`, `globalAtPut`, `bindingsSeal`, `compilerEvaluate`, `valueClassDeclare`,
  task cancellation and priority, and `futureAwaitOutcome`; `futureValue`, `futureException`,
  `behaviorInstallMethod`, `behaviorRemoveSelector`, the clocks, entropy, files and sockets have
  none, so F-34.3-111 is not met by the code as it stands.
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
  (ADR-018 I). Runtime checkpoints go through `Interpreter::runtime_checkpoint` (twelve names
  today); a primitive parks by answering `PrimResult::Park` under a `Resend` frame that re-executes
  it on wake (ADR-011 B.2), and no bytecode parks. `mt-conformance/tests/shared_cells.rs` runs SB,
  MP, IRIW and "readers never see a partially published pair" over `SharedStorage` cells, and
  `Kernel-Tests` has `SharedCellLitmusTest`.
- **Corpus.** `Kernel-Shared` (`SharedStorage`, `SharedReference`, `SharedStorageControl`,
  `SharedDictionary`, `SharedQueue`), `Kernel-Exceptions` (`TransactionEffectError` with a typed
  escape schema; `Warning >> defaultAction` writes to the `Transcript`), `Kernel-Processes`
  (`DynamicBinding >> value:during:` through `ensure:`, `ProcessLocal`), `Conformance-Schemas`
  (typed, descriptive, counting and resumable failure fixtures).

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
stream compiles against it. M5 adds no syntax (D6): every protocol below is ordinary unary,
binary and keyword messages.

**A.1 Ids.** An `AttemptId` names one attempt — a retry takes a fresh one — drawn from a
session counter in `World` that starts at 1, because `TxLocked(0)` stays the ordinary writer's
pseudo-attempt (ADR-011 E.2); ids stay below 2⁶⁰, the orec payload. A transaction's *age* is the
id of its first attempt, kept across retries (B.9). `AccessWaitIdx { slot, gen }` (`mt_core::ids`,
packed like `LeaseIdx`) names an access queue (I.2).

**A.2 Layouts** (`mt_core::layout`; `RUNTIME_LAYOUT_VERSION` 6 → 7):

```text
transaction_failure  the exception_object prefix (MESSAGE_TEXT, SIGNAL_CONTEXT, CAUSE), then
                     DESCRIPTION (the FailureDescription, or nil), TAG (Symbol or nil), REASON
                     (#descriptive #unsupported #encodingExhaustion #reconstructionExhaustion),
                     MINIMAL (the packed MinimalFailure, or nil)
shared_region        REGION (SmallInteger RegionId), DESCRIPTOR (RegionDescriptor), MANAGER
                     (SmallInteger pid), CONTROL (the RegionControl)       -- runtime-protected
```

The well-known classes after `ScopeStateError` (72): `TransactionFailure` (73), `AccessSuspended`
(74), `SharedRegion` (75). `Transaction` and `TransactionBoundaryError` are reached by name
(`placeholders::global_names`), as `TransactionEffectError` is. `BoundaryKinds`: `SharedRegion` is
a protocol object, boundary-shareable (§4.14.5: "a boundary-shareable capability to allocate into
it"); the `RegionControl` it holds is owner-bound and answered to the manager only (J.1).

**A.3 Fault operations** (`FaultOperation`): `AttemptEntry` (`#attemptEntry`, the reservation at
entry, L.7), `FailureReconstruct` (`#failureReconstruct`, the reconstruction after rollback; the
encoder keeps `FailureEncode`), `SharedRegionCreate` (`#sharedRegionCreate`).

**A.4 Processes and frames** (`mt-process`): `Process.attempt: Option<Box<Attempt>>` (B.3) beside
`txn`, which stays the one-load test and equals the record's id; `Process.reserved_failure: Oop`
(L.7); `NativeKind::AtomicBoundary { phase: AtomicPhase }` with `AtomicPhase::{ Body, Exit {
transfer: ExitTransfer }, Retry { wait: RetryWait } }`, marked `Marker::AbortBoundary` while the
body runs (B.4); `NativeKind::ReExecute` (A.6); `WaitReason::Access(AccessWaitIdx)`, kind
`#access` (I.2, F.3); the module
`mt_process::attempt` with the record's types and `Attempt::census` (C.10); `Process::trace`
covering the record.

**A.5 Access modes and verdicts** (`mt-authority`): the trait `mode::AccessMode` and its `Plain`
implementation (C.1) — `write_owned`, `read_shared`, `write_shared` over `tm::Location { Cell {
storage, index }, Slot { object, slot } }` — with the barrier's slot, byte and word functions
generic over it and `Plain` keeping today's behaviour; the modules `tm` (types `ReadSet`,
`RedoBuffer`, `Conflict`; bodies by WS-T2) and `orecs` (`StripeTable`, D.1);
`AccessFault::Suspended` (I.1); `Denied::Wait(WaitReason)`, the verdict that parks an access
(F.3); `Resolution::Shared` and `AuthorityContext.cache_sh` (J.3); `Recipient::AbortBoundary {
attempt, receiving }` — the receiving domain's verdicts plus "no reference into the attempt's
chunks" through `Heap::attempt_of`, complete in M5.0 (L.3).

**A.6 The interpreter** (`mt-interp`): the module `transactions` with the primitives of O as stubs
that fail into their bodies; `Interpreter::run_for` dispatching on the mode, `Plain` only (C.1);
`PrimitiveEntry.tx: TxClass` with the gate in `Interpreter::send` and the classification table
filled (H.1); `TxHooks { reserve_failure, export, reconstruct }`, function pointers that
`mt_tx::install` sets as `mt_facilities::install` sets the `FailureEncoder` (L), with interim
bodies in `mt-interp` — reserve a `TransactionFailure`, deliver it with the minimal record — until
WS-X1 installs the encoder's, as M4.0's interim verdicts did (ADR-018 A.7); the signatures
`Interpreter::retry_attempt(heap, process, RetryWait)` and `Interpreter::access_mode(process)`;
and the bytecode park of F.3: every access arm of `exec.rs` turns `Denied::Wait(reason)` into a
`NativeKind::ReExecute` frame — the bytecode's `Resend`, whose step runs the safepoint, pops itself
and lets the instruction execute again — and `Step::Parked(reason)`, so a bytecode can park
without a per-step test.

**A.7 Corpus, tools and flags.** The package `Kernel-Transactions` (`#requires : [
#'Kernel-Exceptions', #'Kernel-Concurrency', #'Kernel-Shared' ]`) with `Transaction`,
`TransactionFailure` and `TransactionBoundaryError`; `AccessSuspended` in `Kernel-Exceptions`;
`SharedRegion` and `SharedReference >> awaitAt:`, `awaitAt:put:` in `Kernel-Shared`; every new
primitive registered failing into its method body, `corpus/PRIMITIVES.md`; `mt-tx` gains the
registration table of O's primitives — implemented in `mt_interp::transactions`, as
`mt_facilities::structured` registers `mt_interp::structured`'s — and `install`;
`tools/stage_plan.py` gains `STAGES[5]` with an empty `conformance/stage5-plan.toml` (Q.5); `run`,
`test` and `serve` take `--orec-stripes N` (a power of two, default 2¹⁸, D.1); and, if the owner
chooses F's option (a), the matrix's hand-maintained `stage` and `notes` of the re-staged rows.

### B. Attempts and control (§16.1, §16.5, §17.1, §17.5, §18.1, §18.4, §8.7)

**B.1 The corpus entry point.** Standard Smalltalk first (D6): the specification's `atomic: [ …
]` has no receiver, which standard syntax requires, so ManyTalk sends it to a class (a corpus
choice, open question 2):

```smalltalk
Transaction atomic: [                                  "§16.1; answers the block's value"
    sharedCounter increment.
    sharedCollection add: item ].
Transaction isActive.                                  "whether the active process runs in an attempt"
Transaction afterCommit: [ Transcript show: 'done' ].  "H.4: deferred to the outer commit"
```

No syntax is added and nothing desugars: these are ordinary class-side messages, and
`atomicNested:` joins them in M6 as §20.14 writes it. `Transaction` is never instantiated; the
block takes no argument, because an attempt handle would let the application observe retries,
which §16.5 keeps internal. Alternatives: `[ … ] atomic`, a block receiver like `fork`, and `self
atomic: [ … ]`, a method of `Object`; a class names the concept and leaves `BlockClosure` and
`Object` unchanged. `Transaction class >> atomic: aBlock` sends `privateAtomic:` (primitive
`atomicRun`).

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
    pub after_commit: Vec<Oop>,        // deferred blocks (H.4)
    pub local_grants: Vec<LeaseIdx>,   // transaction-local grants it holds (F.3; M6 fills it)
    pub parent: Option<AttemptId>,     // M6: a closed child's enclosing attempt; None in M5
    pub marks: LayerMarks,             // M6: a nested layer's undo, redo and read-set marks; zero
}
```

It lives in its process, so it moves with it between workers through H1 (ADR-015) and is traced
with the process's roots (M). The ledger keeps no record of an attempt: its mandatory paths —
rollback, the end of its process — allocate nothing (B.7), and its one reporting reservation is
the process's (L.7).

**B.4 Entry.** `atomicRun` outside an attempt:

1. secures the reporting reservation: `Process.reserved_failure` when present, else a
   `TransactionFailure` allocated outside any attempt (`AllocationClass::Reporting`, after the
   fault hook `(BeforeCompoundAcceptance, Reporting, AttemptEntry)`); a failure signals
   `ResourceExhausted` before any effect (L.7);
2. creates the record: a fresh id (its age), `rv := GVC` (SeqCst), the code epoch, the entry
   checkpoint (C.4), and a fresh `Process.epoch`;
3. pushes the boundary frame (`AtomicBoundary { Body }`, `Marker::AbortBoundary`) over its
   receiver and argument and sets `Process.txn`;
4. attaches the attempt to the worker (`Heap::begin_attempt`, B.8) and switches the mode (C.1);
5. arrives at `#atomicEntered` (P; a hold parks before the body, nothing locked);
6. activates the block above the boundary frame.

The checkpoint of §17.1 is thus `{ boundary frame, operand height, log marks (zero for an outer
attempt), rv, per-process snapshot }`, ADR-003's "never a stack copy".

**B.5 Exit and commit (§16.1, §18.4).** An attempt commits when its block returns to the boundary
frame (`Body` becomes `Exit { Normal }`) and when the unwinder hands the boundary a control
transfer whose target lies below it — a non-local return to a home below, or the `return:`,
`retry` or `resume:` of an exception whose handler is below (an attempt entered in a handler
block): every transfer out of the attempt that is neither an exception crossing nor a
cancellation (B.7). `Interpreter::unwind` stops at the innermost abort boundary above the
transfer's floor as it stops at a scope boundary (`structured::innermost_boundary` learns both
kinds), after the in-scope `ensure:` blocks have run. The boundary then

1. settles the attempt's structured descendants (none in M5; M6's children);
2. arrives at `#atomicBeforeCommit` (a hold parks before any orec is locked);
3. commits (D.5); on success the attempt is detached and its chunks become committed state
   (`end_attempt`, then `commit_attempt(id, None)`), its transaction-local grants return (M6), the
   record is dropped, `Process.txn` cleared and the mode switched; it arrives at
   `#atomicCommitted`;
4. runs the `afterCommit:` blocks in registration order below the boundary (H.4);
5. completes the transfer: answers the block's value, or continues the unwind below.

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
   checkpoint, returns transaction-local grants (M6), and detaches and discards the chunks
   (`end_attempt`, `discard_attempt`);
3. enters `Retry { wait }`: the boundary arrives at `#atomicRetrying`, which is a cancellation
   point — a pending request is delivered there, the boundary pops and `Pending::Terminate(
   Cancelled)` continues below it, so the discarded attempt's cleanups never run (§16.5) — then
   backs off (B.9), waits when `wait` asks (I.3, F.3), and begins a new attempt with steps 2 and
   4–6 of B.4: a fresh id, the same age, `retries + 1`, no new reservation.

External cancellation requests are not snapshot data (§16.7.2, §17.3): the request word is never
part of the checkpoint, so a request recorded before or during a retry is delivered at the next
cancellation point (F-34.3-009, F-34.3-195).

**B.7 Final abort and cancellation (§17.5, §8.7).**

- An exception crossing the boundary: L.
- Cancellation delivered inside the attempt — a safepoint finds a request and no mask — unwinds
  `Pending::Terminate(Cancelled)`: the in-scope cleanups run tentatively, the unwinder hands the
  transfer to the boundary, which settles descendants (none in M5), rolls back (B.6 step 2), leaves
  the attempt and continues the cancellation below it, where outer cleanups and handlers meet the
  restored state. An exception escaping an in-scope cleanup reaches the boundary as an `Error` and
  crosses as the attempt's failure, replacing the transfer, as at the scope boundary (ADR-018 E.6;
  §8.7's last paragraph; F-34.3-196).
- A process that ends fatally inside an attempt (`Step::Error`) is rolled back by its settlement
  (`Executor::settle_from`) before its outcome is published, so no attempt outlives its process and
  no chunk stays undecided.
- Rollback never allocates: trusted stores of old values, chunk marks, truncated vectors; debug
  builds run it inside the ledger's `NoAllocZone` (§27.6.8) and assert that the next collection
  clears no reference into the discarded chunks (`GcStats::discarded_refs_cleared`).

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
  the record across resumptions is an optimisation the measurement may ask for (D.9).

**B.9 Contention management and opacity (§16.3).**

- **Opacity.** Every shared read is validated against `rv` when it is made, and `rv` is extended
  only after the whole read set revalidates (D.3), so a live attempt never executes a bytecode on
  an inconsistent view; a read that cannot be made consistent retries at once. Owner-only storage
  is private to the attempt (§3.4.1) and needs nothing.
- **Older wins.** A commit that meets an orec another commit holds compares ages: the older spins
  (a commit is one allocation-free step, D.6), the younger releases what it locked and retries.
  No commit waits for a younger one, so no cycle forms.
- **Backoff.** The k-th consecutive retry yields its worker min(2ᵏ, 64) times before the new
  attempt — seeded decisions under the reference executor, requeues under the parallel one; no
  timer, no sleep.
- No progress promise under indefinite contention (§36); `RuntimeDiagnostics attempts` reports
  retries (N). No serial mode after repeated retries (open question 11).

**B.10 Code modification (§28.3).** Code modification is refused inside attempts (H). Another
process may modify code while an attempt runs — behind H7's world stop —, so the attempt may have
run old code and new: commit, export and every read-version extension compare the record's code
epoch with `Interpreter::code_epoch`, and a change retries the attempt, which then runs from its
start under the new code (the method cache re-resolves by epoch). Code metadata — method
dictionaries, the globals table, layouts — is validated this way, never through orecs.

**B.11 Room for M6.** The record keeps `parent` (None) and its layer marks (zero); the boundary
frame's phases serve a nested boundary unchanged; `commit_attempt(child, Some(parent))` already
relabels a child's chunks into its parent; `ChildRecord.derived_cancel` stays M6's. `atomicNested:`
is not defined in M5: F-34.3-219 to F-34.3-223 are stage 6.

### C. Rollback coverage (§16.2, §17, §3.4.1)

§3.4.1 sorts storage by who can hold access authority: immutable storage is untracked, owner-only
storage gets rollback coverage only, shared storage gets rollback coverage, conflict detection
and validation. The class of an access follows from the authority it is made under and is fixed
for the attempt: region creation, conversion and transfer are refused inside it (H).

**C.1 How handlers switch (ADR-015 §4).**

- Two modes, `Plain` and `InAttempt`, implement `mt_authority::mode::AccessMode`. `exec::step`
  and `exec::exec` become generic over the mode and are instantiated twice. `Interpreter::run_for`
  reads `process.txn` once and runs `step::<Plain>` or `step::<InAttempt>` for its budget;
  `atomicRun` (entering) and the boundary (leaving) set `Interpreter.mode_changed`, which the
  per-step check that already ends a step on `yield_requested` turns into a restart of `run_for`'s
  loop in the other mode, without ending the quantum.
- In `Plain` every barrier function is today's code: owned accesses keep ADR-002's fast path (two
  loads and a compare, then a relaxed access), shared ones their versioned protocol. `Plain` holds
  no reference to the attempt record, so no ordinary access can test it: ordinary execution
  carries no attempt test by construction.
- `InAttempt` wraps `&mut Attempt`: `write_owned` appends to the undo log before the store (C.2);
  `read_shared` and `write_shared` run TL2 (D.3, D.4); owned reads are the same plain loads.
- Primitives are not the bytecode fast path: a primitive takes the mode once per call
  (`Interpreter::access_mode(process)`, an enum over the two) and passes it to the barrier's
  resolving accessors; a bulk primitive decides once per call, not per element.
- What `epoch_store_hook` stood for is done by the `InAttempt` arms (C.2, C.3) and the entry
  checkpoint (C.4); the hook and its call sites go.
- Verification: D.9's dispatch-bound benchmark of `Plain` against e4b4bfb, within noise.

**C.2 Owner-only storage: the undo log.**

- Covered: writes to storage one execution alone can access (§3.4.1's second row) — process-owned
  storage, the actor-owned storage of the running turn, storage the process holds an exclusive
  borrow of (including the `Granted` cells of a `SharedStorage` it borrows exclusively, ADR-018
  B.5), the fresh storage of its allocation leases, the attempt's own allocations.
- An undo entry is `(target, unit, old)`: the object, the physical unit — a pointer slot, or the
  64-bit word of a byte or word object that a byte or word write changes — and its old contents,
  read just before the store under the authority the store was checked under. The log is a
  vector; replay walks it backwards with trusted stores.
- A direct-mapped filter of 64 entries keyed by `(identity hash, unit)` skips re-logging a unit;
  a miss logs again, which is harmless because a backward replay restores the oldest value last.
  The filter holds oops and is cleared at every collection.
- No read-set entry, no orec, no validation, no conflict detection (§3.4.1: "should not").
- The attempt's fresh objects are logged like any other (their discard makes the restores moot);
  skipping them by an address test against the worker's current attempt chunk is an optimisation
  for the measurement (D.9).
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
  `alloc_authorities`, the process's name (the `Process` object's `NAME` slot),
  `reserved_exhaustion`, `cancel.mask_depth` and the handler count; a retry and an abort restore
  them wholesale after dropping frames. These are per-process vectors that only their process
  writes, so the restore overwrites nobody's change.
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
  allocates in the worker's committed frame.
- Allocation-lease quota charges are not refunded at a discard: runtime bookkeeping (§16.7.2).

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
`owner_only_access_records_rollback_state_only` (a `RowTest` over 64 seeds under both executors),
boots the kernel image as `mt-interp/tests/image.rs` does and runs, in one process, an attempt
that writes an owned Array's slot twice and reads it, reads and writes a `SharedStorage` cell, a
shared-region object's slot and a `var` class variable, and holds at `#atomicBeforeCommit` under
a script. `Attempt::census()` — counts per log and per storage class, available in every build —
must show one undo entry (the owned slot, logged once), read-set entries for the shared reads only
and redo entries for the shared writes only. After the release the commit leaves no record, and
the same code outside `atomic:` creates none.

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
- **The measurement that decides it**, before region 0 switches (WS-T2.2): a striped variant in
  `spikes/versioned-cell` over its workloads — single-thread L1 reads and writes, 1 M-location
  memory-resident reads at 1 to 16 threads, the global-binding pattern, and the 8-read/4-write
  transaction's abort rate over 1 024 and 1 M locations with 2¹⁶, 2¹⁸ and 2²⁰ stripes. It passes
  when reads stay within ADR-006's budget (≤ 1 ns single-threaded L1, ≤ 2 ns per thread with 16
  readers in the global pattern, ≤ 3× the same-footprint relaxed load memory-resident) and false
  aborts stay below 1 % over 1 M locations at the default size. Otherwise the default grows; only
  if no size passes do `var` bindings take the inline orec ADR-011 E.3 planned (`global_binding {
  KEY, VALUE, OREC }`), shared regions keeping stripes. Evidence records it.
- Hook 1's padding of hot class-side state onto a line of its own follows only if the measurement
  shows false sharing.

**D.2 Ordinary accesses: strong isolation and sequential consistency (§3.3–3.4).** Every shared
access uses its orec, and every ordinary one is one linearizable event: a read loads the orec
(SeqCst), waits while it is `TxLocked`, loads the value, rechecks the orec and retries on a
change; a write — value validated and authority checked first — CASes `Unlocked(v)` to
`TxLocked(0)`, stores the value (SeqCst) and releases `Unlocked(max(GVC, v) + 1)` without ticking
the clock: ADR-011 E.2's cell protocol, now for stripes too. Region 0's single sequentially
consistent loads and stores become this protocol (D.7). Partial publication is never observed
(§3.4): a commit holds every orec it writes before it stores any value and releases them after
(D.5), and an ordinary reader waits while an orec is held. Every orec operation is SeqCst (the
spike's argument: the first orec load compiles to `ldar`, RCsc, not `ldapr`), so SB, MP and IRIW
hold for ordinary and transactional accesses alike (Q.4).

**D.3 Transactional reads.** `tm::read(attempt, location)`:

1. the attempt's own redo entry for the location answers, if there is one;
2. otherwise load the orec: `TxLocked` waits (D.6); `Granted` is reached only by a holder of the
   exclusive grant, because the authority verdict comes first, and the cell is owner-only for it
   (C.2); `Unlocked(v)` loads the value and rechecks the orec, repeating on a change;
3. `v ≤ rv`: record `(location, v)` in the read set and answer the value;
4. `v > rv`: raise `GVC` to at least `v` (a `fetch_max`: the lazy clock, ADR-006's adjustment
   (i)), revalidate the whole read set against the current orecs, recheck that this location still
   carries `v`, then set `rv := GVC` and record it; a failed revalidation retries the attempt
   (B.6).

Why this is sound although ordinary writes never tick: an ordinary write reads the clock after
its store, as `write_cell` does, and a commit after it has locked; each releases a version above
the clock it read, and the clock only grows, so every write that takes effect after `rv` was
sampled carries a version above `rv`. A location read at a version `≤ rv` therefore held that
value from before the sample until the read, and the read set describes one state, the state at
the last sample (§16.3; §16.7.2's "one consistent serialization view"); a holder's lock spans its
store, and readers wait on it, so no reader sees a value whose write it cannot place. The classic
`wv == rv + 1` validation shortcut is not used (ADR-006's adjustment (ii)).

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

1. **lock**: CAS each distinct orec of the redo buffer from `Unlocked(v)` to `TxLocked(id)`,
   remembering `v`; an orec another commit holds is settled by age (B.9); a `Granted` orec, or a
   storage or region whose live grants now suspend the write (the storage's `STATE`, a shared
   region's grant count, J.6), fails the commit: authority changed under the attempt (§4.15.6);
2. **clock**: `wv := GVC.fetch_add(1) + 1` (D.8);
3. **validate**: every read-set entry's orec is still `Unlocked(v)`, or `TxLocked(id)` with the
   remembered `v`; the code epoch is the attempt's;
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
  preemption can stop — instead of answering `CellError::Locked` after spinning, as
  `wait_for_hold` does today;
- a `Granted` orec (an exclusive borrow; from M6 a transaction-local grant) is never spun on: the
  authority verdict suspends the access before the orec is read — `AccessSuspended`, a waiting
  access's managed wait (I.2), or §4.16.6's transparent wait (F.3).

**D.7 The orecs of region 0** (ADR-011 E.3; ADR-006 hook 1 and open question 3). Region-0 objects'
slots, `var` class variables (`global_binding`'s `VALUE`) and class-side `var` instance variables
(`exec.rs`'s class-side path) are shared locations under stripes, ordinary and transactional alike:
globals and class-side state are fully transactional, with no carve-outs (ADR-006 open question 3:
yes). Sealed bindings (tag 1) and sealed class-side slots are immutable (ADR-014): plain loads,
untracked. Rebinding a sealed binding is code modification, refused in attempts (B.10, H). `once`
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
- the stripes (D.1) and the commit clock (D.8);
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
- **The M5a/M5b split, restated by facility rather than by TM.** *M5a*: attempts and their
  control (B), rollback coverage (C), the effect gate (H), failure export (L), TL2 over
  `SharedStorage` cells (D.3–D.6 for cells) and D23 (I). *M5b*: the striped orecs — region 0 fully
  transactional, shared regions strongly isolated (D.1, D.7) —, D25 (J), §4.16.6's coordination
  mechanism (F.3), the measurements (D.8, D.9) and the attempts pane (N). Each half passes, under
  both executors, the rows it owns (Q.1); round 1 is roughly M5a, round 2 M5b (R).

### F. Transaction-local grants: the staging (the owner's question) and the mechanism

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
| F-34.3-090 | internal conflict recovery producing no exception, cancellation or callback elsewhere | no: two transactions conflicting on a shared cell (Q.1) |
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
M6 must re-earn. The owner decides (open question 1); everything else in this record holds under
each option.

**F.3 What M5 builds anyway** (WS-A9.3), answering ADR-006's open question 1:

- **§4.16.6's default: wait on the grant.** An external operation that is otherwise authorized
  (§4.16.6: authorized "with the transaction-local exclusions removed") and meets only another
  attempt's transaction-local grant waits for the grant's return; invalidating the granting
  attempt (§4.16.6's option 2) is not used. Transactions never wait on application events (§16.6),
  so a granting attempt settles in bounded time unless a test holds it at a checkpoint, and
  fairness bounds reacquisition. ADR-006 open question 1: wait, as recommended.
- **Verdicts.** A conflict caused solely by a transaction-local grant gives the external execution
  the verdict `Coordinate(lease)` — never `OwnershipError`, `AccessSuspended` or `BorrowConflict`
  (§4.16.6) —, while an independent reason refuses first: a write through a read-only capability,
  a stale footprint, an incompatible ordinary grant, a forbidden effect. Within the granting
  attempt's family the accepted plan rules, and a prohibited access is `OwnershipError` there
  (§4.15.6; M6).
- **The wait.** The external operation waits on the lease (`WaitReason::Access`; the lease's
  `waiters`, or the storage's queue of I.2 for a `SharedStorage` cell), a managed wait and a
  cancellation point. Bytecode accesses park too — the barrier answers `Denied::Wait`, and the
  instruction parks under a `ReExecute` frame that runs the safepoint and executes it again on wake
  (A.6) —, as do primitives (ADR-011 B.2's `Resend`) and establishments (ADR-018 B.3 step 1 parks
  before acceptance).
- **Revalidation.** A woken operation re-executes from its start — the instruction, the
  primitive, the establishment's validation —, so nothing validated before the suspension is
  reused (§4.16.6, "Revalidation after suspension").
- **Fairness.** A waiter sets `pending_external` on the footprint (the storage's
  `PENDING_EXTERNAL` bit; a flag of the grant entry for regions). While it is set, establishing a
  conflicting transaction-local grant fails inside the establishing attempt as an internal
  conflict: the attempt retries, returning every grant it holds, and its retry waits at the retry
  point until the flag clears. No attempt waits while it holds a grant, so the coordination forms
  no wait cycle (§4.16.6, "Progress": no "permanent obstruction … through lock ordering").
- **The end of an attempt** — commit, retry, abort, its process's settlement — returns its
  transaction-local grants after settling the executions that use them (M6's children) and wakes
  their waiters (§4.16.5: "rollback restores authority only after discarded executions can no
  longer use it").
- **Another attempt** that meets a transaction-local grant retries through its own conflict
  handling, the older winning (B.9; §4.16.6's option 3).
- **The Rust harness** (`mt-conformance/tests/tx_grants.rs`): a running attempt receives
  `TransactionLocal` read-only and exclusive grants through the grant API; an ordinary shared
  write, a bytecode read and write of a shared region's object, a borrow establishment and a
  registration then wait without an error; a cancellation leaves the operation unperformed; an
  independent authority change is caught at revalidation; `pending_external` stops a re-grant; the
  attempt's retry and abort return the grant before the waiter proceeds — under both executors.
  Under option (a) these tests link no row; M6 links its in-image legs beside them.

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

`Interpreter::send` tests `process.txn` before it calls a primitive — one branch on a field in
cache per primitive call, never per access —, and a `Forbidden` or `Staged` primitive signals
`TransactionEffectError` with its receiver and arguments untouched, whatever it would have done: an
already-terminal producer (F-34.3-111), an empty collection, a closed actor, a no-op
registration. Refusal therefore never depends on state (§4.11.5: "including when the operation
would otherwise complete immediately"). The Context's ad hoc checks stay as assertions.

**H.2 The classification by category** (the 218 entries, and M5's own):

| Category (entries) | Inside an attempt | Exceptions |
|---|---|---|
| Pure (22), ImmutableRead (36) | Transactional | — |
| ManagedReadWrite (37) | Transactional, through the mode | Forbidden: `sharedStorageCreate`, `transferResultCreate`, `basicResize` (a structural change that invalidates registrations), `footprintUnion` (a registration record) |
| ProcessState (41) | Transactional: the process's own state, which C.4 restores | Forbidden: `taskCancel`, `taskSetPriority`, `cancellationCancel` (cancellation of external activities, process control), and lifecycle observations of other executions and of grants — `futureState`, `transferState`, `actorState`, `scopeState`, `scopedResultState`, `leaseState`, `taskPriority`, `cancellationIsActive`, `cancellationIsRequested`, `processIsTerminated` —, whose answers no validation covers (open question 9) |
| Authority (20) | Forbidden (§16.6) | Transactional: `allocationDomainSelect` of an existing region, lease or shared region (C.4, C.6), `actorCurrentControl` (the turn's own); Staged: `leaseTemporaryFootprints` (§4.23.8) |
| Suspension (16) | Forbidden: futures, claims, joins, scoped results, sleep, sockets ("even when the target has already completed", §16.6) | Transactional: `processYield`; Diagnostic: `checkpointReach`, `checkpointAwait`; Staged: `collectionRun`, `reductionRun` |
| IndependentCreation (3) | Forbidden: `childCreate`, `actorSpawn`, `actorSend` | one-way sends deferred through `afterCommit:` (H.4) |
| External (12) | Forbidden (§16.6; clocks and entropy, §30.4) | an `Error` inside an attempt never reaches `unhandledException` (L.1) |
| ReflectiveModification (6) | Forbidden (§28.3; schema establishment, §19.11.12, F-34.3-187) | — |
| Diagnostics (17) | Diagnostic | — |
| Unclassified (8) | Transactional: their effect is the code they run, which the gate sees | — |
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
| `Transcript`, `Warning >> defaultAction` | deferred to the commit (H.4) |
| `SystemChangeNotifier`, `Smalltalk at:put:`, the compiler, class and value-class definition | Forbidden (§28.3) |
| `RuntimeDiagnostics`, `Checkpoint`, `ScheduleScript`, `RuntimeFaultInjection` | Diagnostic |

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
Transaction afterCommit: [ Service write: aString ] ]`), so `Transcript` output — and with it
`Warning`'s default action — appears exactly when and if the transaction commits. Every other
service request stays refused. The alternative, refusing the `Transcript` too, makes an unhandled
`Warning` inside a transaction abort it with `TransactionEffectError` (open question 8).

### I. D23: suspended and waiting shared-storage access (§4.11.3–4.11.4, §4.14.2, §4.15.6, §31)

**I.1 `AccessSuspended`.** A subclass of `OwnershipError` in `Kernel-Exceptions` with a typed
escape schema (well-known 74). The authority tables tell two verdicts apart:
`AccessFault::Ownership` for missing or revoked authority — a stranger's access, a retained alias
into a transferred or discarded unit, a write through a read-only `SharedReference` — and
`AccessFault::Suspended` for authority present but suspended by a live ordinary grant: the owner's
or a holder's alias into a footprint lent exclusively to another holder, a write under a
read-only grant, an access to a `SharedStorage` that a grant suspends (`mt_facilities::shared`'s
`suspended`, which signals `OwnershipError` today). `Interpreter::raise_fault` maps `Suspended`
to `AccessSuspended`, which every `OwnershipError` handler still receives (F-34.3-215). The
stage-4 tests that assert such a fault's exact class move to `AccessSuspended` (Q.3).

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
  tickets in arrival order; `AccessWaitIdx`), and the process parks on `WaitReason::Access` — a
  managed wait and a cancellation point — after arriving at `#awaitParked`; the check of the grants
  and the enqueueing happen under the lock a return takes to wake, so no wake is lost;
- the return of a grant over the storage wakes the queue's head only, allocation-free (the entry
  was secured when it queued). The head re-executes its send (the `Resend` frame of ADR-011 B.2)
  and revalidates capability, bounds, the value's admissibility and the live grants (§4.16.6's
  list); still suspended, it stays head and parks again; otherwise it arrives at
  `#awaitBeforeAccess`, performs the access — its linearization point —, leaves the queue and
  wakes the next head (F-34.3-216);
- waiting accesses to one storage proceed in the order in which they began waiting; an access no
  grant suspends never queues, so the order is among waiters only;
- cancellation accepted while waiting leaves the access unperformed, the grant unaffected and the
  queue entry stale; the waker skips a head that no longer waits on the queue (F-34.3-218);
- no progress promise against ordinary grants (§4.14.2): the wait ends when the suspending grants
  have returned, which an ordinary grant does only when its holder settles.

**I.3 Inside an attempt.** `at:` and `at:put:` under a suspending ordinary grant signal
`AccessSuspended` inside the attempt. `awaitAt:` and `awaitAt:put:` cannot wait there — an
attempt never waits holding tentative state, and an ordinary grant ends only when its holder
settles, an application event (§16.6) —: under the at-once rule they signal `AccessSuspended`;
otherwise the attempt retries (B.6) with `RetryWait::Access(queue)`: rolled back, it queues at the
retry point and re-executes when woken. The queue's order binds the wake-ups; the re-executed
attempt's accesses then follow the transaction's rules (§4.14.2: "Inside a transaction, a waiting
access follows the transaction's coordination and recovery rules").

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
region run inside a world stop (`Interpreter::stop_world`) that flushes every process's `cache_sh`
— ADR-018 B.3's rule for shared storage. While a grant lives the covered subdivisions are decided
per access and never cached: an exclusive grant admits its holder and its delegates and suspends
everyone else, a read-only grant admits every read and suspends every write (`AccessSuspended`,
I.1). A return needs no stop. The region and its objects never become a transfer unit or owned
storage (§4.14.5): `transferUnitDefine` refuses them.

**J.7 Transactions.** Creating a shared region is refused inside an attempt (H.2); allocating into
one is tentative (C.6): the attempt's chunks carry the region's tag and a discard takes the objects
away. Their slots are transactional shared locations (D.3–D.5), and no other process can reach a
tentative object before the commit, because every reference stored into shared storage waits in
the redo buffer until then. Grants over a shared region inside an attempt are transaction-compatible
borrowing, `Staged` until M6.

**J.8 Region 0 and persistence.** Region 0 — `#globals` instances, objects the boot process
allocated, `var` bindings and class-side cells — is the boot shared region: the same stripes and
validation, but no management capability, never lent, never selected for allocation after the boot
phase. Images keep region 0 only: a save that finds an object of another shared region refuses ("a
shared region is live"), until a boot-time use of §4.9.2's class-side shared allocation, which
ADR-014's amendment considers after M5, needs the image to record shared regions (open question
12).

**J.9 The inspector.** `lifecycle.regions` lists the shared regions the session's task manages,
with their registrations and ordinary grants (ADR-018 K's ordinary treatment); `diag.grants` lists
grants over shared regions among the rest (N).

### K. D19: `once` bindings and `SharedCache` inside transactions

ADR-014's amendment (items 2 and 3) builds both with M7's corpus work; the rules are fixed here.

**K.1 `once` bindings** (§4.9.1's write-once form). While unbound, a `once` binding is a region-0
shared location — its `VALUE` holds an unbound marker, its orec is a stripe —; once bound it is a
constant: a read that finds a value is an acquire load, untracked, and a store fails with
`ImmutableError` before effect.

- Outside a transaction the first store wins in one step under the stripe (lock, check the marker,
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

**L.1 Interception (§18.2; hook 3's remainder).** Inside an attempt `step_handler_search` treats
the abort boundary as the end of the in-scope search:

- an `Error` that no in-scope handler accepted crosses: the search stops before any
  handler-selection predicate of the receiving domain runs, and the boundary begins the final abort
  (`unwind(Pending::Terminate(Unhandled(e)))`, which stops at the boundary, L.2); the test is the
  scope boundary's (`Interpreter::is_error`, ADR-018 E.6);
- any other exception — `Notification`, `Warning`, a direct `Exception` subclass — ends its search
  unhandled at the boundary and its `defaultAction` runs inside the attempt: an outside handler
  would run against the attempt's tentative state (§18.2), and a resumable exception cannot resume
  across the boundary anyway (§18.3). The scope boundary lets such exceptions pass (E.6); an abort
  boundary cannot (open question 10);
- the interception arrives at `#atomicAbortIntercepted`; an enabled describer (ADR-016 §4: off by
  default, not built in M5) would run here.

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
- a completed value allocated inside the attempt is copied out, a reference-free one without a
  walk (ADR-016 §2) and any other with its embedded references validated as above; a value has no
  identity to lose (§1.1), so the copy is the value (F-34.3-055 keeps its non-key fields);
- a field that violates its kind makes the delivery descriptive, never a silent omission
  (§19.11.6): the receiving domain gets a `TransactionFailure` (L.6);
- validity (§16.7.13): the attempt's reads were valid at its `rv` (D.3), so its execution, which
  publishes nothing, is serializable at `rv` and the exported failure needs no further validation
  in M5; a changed code epoch retries instead (B.10). M6's children add witness validation before
  export.

**L.4 Rollback, the receiving continuation, reconstruction (§18.2 steps 5–8; §19.9).** The
boundary rolls back (B.6 step 2) and arrives at `#atomicRolledBack`. The boundary frame is the
receiving continuation: it pops, the record is dropped and the mode switches. The hook
`TxHooks::reconstruct` (`mt_facilities::failure::reconstruct`) then builds, in the process's
current allocation domain and after the fault hook `(DuringFailureEncoding, Reporting,
FailureReconstruct)`:

- typed delivery: a fresh instance of the schema's class, payload installed by position with the
  omission defaults, no constructor and no `initialize` (F-34.3-057), marked non-resumable with the
  boundary kind (L.5);
- descriptive delivery, or a description that cannot be typed: a `TransactionFailure` (L.6).

The fresh exception is signalled at the `atomic:` send: handler selection starts below the boundary
(§18.2 step 8), so no outside handler and no outside `ensure:` block ran before the receiving
domain's state was restored (§17.5).

**L.5 `TransactionBoundaryError` on resumption (§18.3).** `Interpreter::mark_non_resumable`
records a kind with each exception — `Reconstructed` for M2's futures, `Boundary` for an abort
boundary —; `exceptionResume` answers `TransactionBoundaryError` (`Kernel-Transactions`, an `Error`
with a typed schema) for the boundary kind and `ProtectedSemanticsError` for the other, as today
(F-34.3-185); and `Exception >> resume:` consults the primitive before `isResumable`, so resuming
an `Error` reconstructed at a boundary reports the boundary. M6's `atomicNested:` reuses it
(F-34.3-222).

**L.6 `TransactionFailure` (§19.8, §19.11.11).** `Kernel-Transactions`, a non-resumable `Error`
(layout A.2): the standardized failure of a transaction abort whose information is not
reconstructed typed. It carries the description (the tag, the explicitly converted payloads,
`isOmitted`, `isTruncated`, the bounded causes), its `tag`, a `reason` (`#descriptive`,
`#unsupported`, `#encodingExhaustion`, `#reconstructionExhaustion`) and, under exhaustion, the
minimal record; it answers `isDescriptive`, and its `messageText` is the tag's name. It never
masquerades as the original class (§19.11.7), retains no hidden reference (§19.8), and its own
typed schema lets it cross later boundaries.

**L.7 Exhaustion and the reserved failure pool** (ADR-011's open item; decision queue 5;
X-27.6.10-03, F-34.3-184).

- Each process reserves one receiving-domain `TransactionFailure` per outstanding abort boundary
  at entry (B.4 step 1): outside any attempt and of class `Reporting`, so an entry that cannot
  reserve fails before effect with `ResourceExhausted`. Flattened nesting gives at most one
  boundary per process in M5; M6's `atomicNested:` reserves one per nested boundary at its entry.
  An unused reservation stays with the process (`Process.reserved_failure`) for its next
  transaction, so the steady state allocates nothing at entry.
- When encoding or reconstruction cannot allocate, or a fault hook fires, the rollback and the
  boundary complete regardless — they allocate nothing (B.7) — and the receiving domain receives
  the reserved instance filled without allocation: the reason, the tag Symbol when the schema names
  one, the packed minimal record; no rejected reference is kept (§27.6.4, §19.11.11). The
  reservation is spent, and the next entry takes a new one.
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
  and pids, never contents, locations or versions; bounded by a `limit`, oldest first.
  `RuntimeDiagnostics processes` marks a process inside an attempt; `ledgerCounts` is unchanged.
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

Changed: `allocationDomainSelect` accepts a `SharedRegion` (J.2); `sharedAt` and `sharedAtPut` go
through the mode (D.3, D.4) and signal `AccessSuspended` where they signalled `OwnershipError` for
a suspension (I.1); `exceptionResume` answers `TransactionBoundaryError` for the boundary kind
(L.5); `transferUnitDefine` refuses a shared region (J.6); `processesSnapshot` reports `#access`
and marks attempts; every entry gains its `TxClass` (H.1).

### P. Runtime-internal checkpoints

Each before or after an acceptance, never inside one (ADR-011 A.1 rule 5), and never inside a
commit step (D.6): `#atomicEntered` (the attempt established, before the body),
`#atomicBeforeCommit` (before any orec is locked), `#atomicCommitted` (after the release, before
the `afterCommit:` blocks and the transfer), `#atomicRetrying` (rolled back, before the backoff and
the next attempt; a cancellation point), `#atomicAbortIntercepted` (an `Error` crossing, before the
in-scope unwinding), `#atomicRolledBack` (after the rollback, before the reconstruction),
`#awaitParked` (a waiting access queued, before it parks), `#awaitBeforeAccess` (a waiting access
revalidated, before its linearization), `#sharedRegionCreateBeforeAcceptance`. An attempt's
arrivals are recorded and never rolled back; a retried attempt arrives again, and a script binds the
*n*-th arrival with `checkpoint:for:occurrence:` (ADR-018 I). A hold parks its process with nothing
locked.

### Q. Tests and the stage-5 gate

#### Q.1 The rows

Under F's recommendation 37 rows stay at stage 5. The conformance packages' tests are WS-D5's, the
examples WS-C6's; the stream named is the one whose code makes the row pass; an interleaving row
names its orders, one test method each.

**Conformance-Transactions** (new, 11):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-002 | rollback-coverage | sunit | T1 | an outer `var` cell and an owned Array written inside `Transaction atomic:`, then an `Error`: the outside handler gets the reconstructed exception and reads both at their entry values |
| F-34.3-008 | rollback-coverage | sunit | T1 | hashes of objects allocated inside the attempt are those they keep after the commit; a pre-attempt object's hash survives an abort and a retry; two attempts' fresh objects are distinct (companion: `mt-heap`'s never re-issued IDs) |
| F-34.3-009 | cancellation | interleaving `cancelDuringRetry` | T1 | held at `#atomicRetrying` after a forced conflict, the attempt's process is cancelled: no further attempt starts, the state is the entry state, the process ends cancelled; a request recorded before the conflict survives the retry the same way |
| F-34.3-010 | rollback-coverage | sunit | T1 | `instVarAt:put:` on an owned object, `contextTempAt:put:` on the method's context and `thisContext` stored into an outer cell, in an aborted attempt: all restored; a discarded activation's context refuses a return through it (`CannotReturn`) |
| F-34.3-014 | rollback-coverage | interleaving `allocationDomainAcrossRetry` | T1 | under `region1 allocateDuring:`, an attempt selects `region2` and is forced to retry: its next attempt starts with `region1` selected; the exception and cancellation legs end with `region1` selected outside |
| F-34.3-090 | shared-memory | interleaving `conflictRecoveryIsSilent` | T2 | two attempts read and write one cell, the first held at `#atomicBeforeCommit` while the second commits: the first retries and commits; neither process sees an exception, a cancellation or a callback; both increments land; the first body ran twice (`#atomicEntered` occurrences) |
| F-34.3-111 | effects | sunit | T1 | inside an attempt `value`, `join`, `exception`, `awaitOutcome` on succeeded and failed futures, `cancel` of a finished task and a claim on a ready receiver: `TransactionEffectError` before effect; outside, each succeeds |
| F-34.3-195 | cancellation | interleaving `cancelDuringRetryRunsCleanupOnce` | T1 | attempt 1's in-scope `ensure:` never runs (it retried); attempt 2, cancelled in its body, runs its `ensure:` once, the state is the entry state, and the outer `ensure:` runs after the restore |
| F-34.3-196 | attempts | sunit | T1 | the body signals E1 and an in-scope `ensure:` signals E2 while unwinding: the outside handler receives E2 reconstructed, the writes are discarded, the outer `ensure:` sees the restored state |
| F-34.3-198 | shared-memory | interleaving `otherWriterBeforeAbort` | T2 | an attempt reads and writes a cell and holds; another process writes the cell; the attempt aborts: the other value stands. Lexical leg: a child's snapshot of a `var` cell, written by the child, is untouched by the parent's abort |
| R-17.2-01 | rollback-coverage | interleaving `retryRestartsFromZero` | T1 | §17.2's example: every forced retry starts from 0, success leaves 1, a final abort 0 |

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
| F-34.3-227 | shared-regions | sunit | T2 | writers set two region objects' slots to one increasing value inside `atomic:`; ordinary readers reading one then the other never see the second below the first; the soak |
| F-34.3-228 | shared-regions | sunit | A9 | a future holding only the `SharedRegion` allocates into it, and the creator reaches and writes the object; an object allocated before stays where it was (its store into the region is `BoundaryViolation`) |

**Conformance-Schemas** (6, stream X1, `sunit`): F-34.3-055 (a value with non-key fields
reconstructs across an abort boundary with every field, its class and `=`), F-34.3-056 (a value
equal by key to an admissible one but embedding an identity allocated in the aborted attempt: a
descriptive `TransactionFailure`, no reference), F-34.3-057 (typed reconstruction runs no `new`,
`initialize`, accessor or printer: `ConformanceCountingFailure`'s counters unchanged), F-34.3-180,
F-34.3-181, F-34.3-187 (L.8).

**Conformance-Exhaustion** (2, stream X1, `fault-injection`, skipped without the cargo feature):
F-34.3-184 and X-27.6.10-03 — `(DuringFailureEncoding, Reporting, FailureEncode)` and
`(DuringFailureEncoding, Reporting, FailureReconstruct)` at the first allocation: owned and shared
state back at entry values, the process continues with the reserved `TransactionFailure`
(`#encodingExhaustion`, `#reconstructionExhaustion`), no reference into the discarded chunks; and
`(BeforeCompoundAcceptance, Reporting, AttemptEntry)`: `ResourceExhausted` before effect, no
attempt.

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
`docs/programming-model/`): E-33.6-16 (a domain exception keeping its class and payload through
typed reconstruction across `Transaction atomic:`), E-33.6-17 (explicit omission of a working
object, no hidden reference), E-33.6-18 (a discarded identity embedded in a value rejected),
E-33.6-19 (descriptive conversion keeping a domain tag, a `TransactionFailure` that is not the
original class).

**mt-conformance** (1, `rust-harness`, linked by hand): R-3.4.1-01,
`mt-conformance::tx_rows::owner_only_access_records_rollback_state_only` (C.10; T1 with T2).

**Counts.** By form: 24 `sunit` (4 of them examples), 10 `interleaving`, 2 `fault-injection`, 1
`rust-harness`. By primary stream: WS-T1 13, WS-X1 9, WS-A9 8, WS-C6 4, WS-T2 3. By package:
Conformance-Transactions 11, Conformance-SharedAccess 9, Conformance-Schemas 6,
Examples-ProgrammingModel 4, Conformance-SafeCallables 3, Conformance-Exhaustion 2,
Conformance-ValueEvolution 1, mt-conformance 1. Under F's option (b) the twelve rows of F join as
interleavings of a `Conformance-TransactionLocal` package; under option (c) as `rust-harness` rows
in `tx_grants.rs`.

#### Q.2 Re-staged rows

Under option (a), F-34.3-080 to F-34.3-089, F-34.3-091 and R-34.3-01 move to stage 6 through the
matrix's hand-maintained `stage` and `notes` fields (never by editing generated text), each note
naming this record; their tests are M6a's. The gate then covers 225 rows (188 + 37).

#### Q.3 Rows of earlier stages that gain legs

F-34.3-018 to F-34.3-020 (stage 4) assert `AccessSuspended` for their suspensions; they kept
passing as `OwnershipError` handlers. F-34.3-017 (stage 2, shared writes rejecting owned
references) gains a shared-region and a region-0 leg (J.4, D.7). The stage-2 escape-schema rows run
unchanged; F-34.3-185's `ProtectedSemanticsError` stays the futures' answer (L.5). Every row of
stages 1 to 4 is re-run under both executors.

#### Q.4 Runtime suites and the exit tests that are not rows

- `Kernel-Tests` gains `TransactionTest` (entry, flattening, commit and abort paths, retries forced
  by scripts and by a code change, `afterCommit:` and `isActive`, the gate per category, a fatal end
  inside an attempt), `TransactionLitmusTest`, `SharedRegionTest` and `AwaitAccessTest`;
  `HandOverTest` gains an attempt preempted on one worker and resumed on another, which keeps
  allocating into its own chunks and commits (H1 with chunks); `SharedCellLitmusTest` gains
  shared-region slots and `var` bindings.
- Rust: `mt-authority` (TL2's extension and lazy clock, validation, commit and its failure paths,
  older wins, release versions; the stripes), `mt-process` (the record, the checkpoint's copy and
  restore), `mt-heap` (attach and detach, `outside_attempt`), `mt-interp` executor tests (chunks
  across migration and preemption, a retry dropping frames without cleanups, rollback
  allocation-free under the guard, the reference executor never meeting a held orec, a fatal end
  rolling back), and `mt-conformance`'s `tx_rows.rs`, `tx_stress.rs`, `tx_grants.rs` and the
  extended `shared_cells.rs`.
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
  cross the boundary) — and unscripted under the soak.

#### Q.5 The stage-5 plan

`conformance/stage5-plan.toml` (one `[[row]]` per row, the fields of the stage-4 plan) and
`tools/stage_plan.py --stage 5` with `STAGES[5]`: facilities `attempts`, `rollback-coverage`,
`cancellation`, `effects`, `shared-memory`, `failure-export`, `exhaustion`, `suspended-access`,
`shared-regions`, `safe-callables`, `value-evolution`, `instrumentation`; packages
`Conformance-Transactions`, `Conformance-SharedAccess`, `Conformance-Schemas`,
`Conformance-Exhaustion`, `Conformance-SafeCallables`, `Conformance-ValueEvolution`,
`Examples-ProgrammingModel`, `mt-conformance`; streams `WS-T1`, `WS-T2`, `WS-X1`, `WS-A9`, `WS-C6`,
`WS-D5`, `WS-E6`; checkpoints P's nine with `sharedWriteBeforeAcceptance`, `leaseReturned` and
`scopeForkAccepted` (I's and J's interleavings bind a borrow's return). `docs/conformance.md` gains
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
    --filter AwaitAccessTest --coverage -o build/results-soak.json
./target/fi/release/manytalk test --parallel --seeds 1..1000 --filter Conformance-Exhaustion \
    --filter ExportProjectionTest --filter ActorTest --filter Example29 \
    --coverage -o build/results-fi-soak.json
MT_RESULTS=build/results-soak.json MT_SOAK_SEEDS=1000 cargo test -p mt-conformance \
    --test ledger_rows --test lease_rows --test tx_rows
# 4. Both executors, every row of stages 1 to 5 (225 under F's option (a)), every test over 1000 seeds
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 5 --require-mode reference,parallel \
    --require-soak 1000
python3 tools/stage_plan.py --stage 5 --check   # and --stage 4, 3, 2
python3 tools/conformance_sync.py --check
# 5. The exit tests that are not rows, release build
cargo test --release -p mt-conformance --test tx_stress --test shared_cells --test tx_grants
```

The interleaving rows also run over reference seeds 1..300 (`--filter Conformance-Transactions
--filter Conformance-SharedAccess`); the new tests run under `MANYTALK_GC_STRESS` in both executors
before their stream merges. **M5's exit** is this gate, `manytalk test --parallel --timeout 120`
with the counts of `manytalk test`, the browser checks including `--attempts`, and D.1's, D.8's and
D.9's measurements recorded.

### R. Streams, rounds and slices

**Slice M5.0, vocabulary** (integrator): A.1–A.7 in `mt-core` (ids, layouts, well-known classes,
fault operations, layout version 7), `mt-process` (the `attempt` types, `Process.attempt` and
`reserved_failure`, `AtomicBoundary`, `WaitReason::Access`, tracing), `mt-authority` (`mode` with
`Plain`, the barrier generic over it, the `tm` and `orecs` types, `AccessFault::Suspended`,
`Resolution::Shared`, `cache_sh`, `Recipient::AbortBoundary` complete), `mt-heap`
(`outside_attempt`), `mt-interp` (`run_for` over `Plain`, `TxClass` with its table and the gate,
`TxHooks`, the `transactions` stubs, the signatures of `retry_attempt` and `access_mode`; `sharedAt`
and `sharedAtPut` routed through the mode), `mt-tx` (the registration table, `install`), the corpus
skeletons with class comments, `corpus/PRIMITIVES.md`, `STAGES[5]` with an empty
`stage5-plan.toml`, `--orec-stripes`, the amendments below, and the matrix's re-staging as the owner
decides. *Verifies*: `scripts/check.sh` green; both suites with unchanged counts (no attempt exists
yet, so the gate refuses nothing); the image rebuilt at layout version 7 and `manytalk inspect`
otherwise unchanged; the `Plain` benchmark within noise.

**Round 1** (M5a) — five streams branching from M5.0:

- **WS-T1, transactions core.** Owns `mt-process` (`attempt.rs`, `frame.rs`, `lib.rs`),
  `mt-interp` (`exec.rs`, `transactions.rs`, `unwind.rs`, `executor.rs` — `run_one`,
  `run_claimed`, `end_run`, and `settle_from` for B.7's fatal end —, `send.rs`, `lib.rs`'s
  `run_for`, `blocks.rs`'s `materialise`, `runtime.rs`'s `intern`, `primitives/mod.rs`,
  `primitives/processes.rs`), `mt-heap` (`alloc.rs`), the class `Transaction`, `TransactionTest`.
  Slices: **T1.1** attempts over owner-only state — entry and the boundary frame, the `InAttempt`
  mode with the undo log, contexts and the checkpoint copies, commit and abort, normal exit and
  transfers, cancellation through the boundary, chunks attached per quantum, runtime metadata
  outside the attempt; **T1.2** retry (frames dropped without cleanups, backoff, the cancellation
  point; retries forced by a code change, B.10), the effect gate in force, `isActive`,
  `afterCommit:`, the fatal end, `attemptsSnapshot` with `RuntimeDiagnostics attempts` (N);
  **T1.3** (round 2) TL2 under `InAttempt` with WS-T2.1 — `SharedStorage` cells in attempts,
  retries from reads and commits, C.10's census. Delivers to WS-X1 the boundary's calls of
  `TxHooks`, to WS-A9 `retry_attempt` with `RetryWait`.
- **WS-T2, shared-memory TM.** Owns `mt-authority` (`tm.rs`, `orecs.rs`, `shared.rs`, the bodies of
  `Plain`'s shared accessors), `mt-conformance` (`tx_stress.rs`, `shared_cells.rs`),
  `spikes/versioned-cell` (the striped variant). Slices: **T2.1** TL2 over cells — reads with the
  lazy clock and extension, the redo buffer, the commit with older wins and `max(wv, v + 1)`,
  `wait_for_hold` waiting for commits and asserting the reference executor never meets a hold, the
  Rust stress, litmus and opacity tests over cells; **T2.2** stripes — the spike's measurement first
  (D.1's decision), then region 0 under stripes for ordinary and transactional accesses (`var`
  bindings, class-side `var` slots through `exec.rs`'s class-side path, merged with WS-T1, region-0
  objects) and the litmus and stress tests over stripes; **T2.3** (round 2) the commit clock (D.8)
  and the §34.4 measurements (D.9).
- **WS-X1, failure export.** Owns `mt-tx` (`export.rs`, the bodies of `TxHooks`), `mt-facilities`
  (`failure.rs`: the boundary recipient, values copied out, descriptive delivery as
  `TransactionFailure`, `outside_attempt` allocations; `projection.rs`: reads through the attempt's
  view), `mt-interp/src/primitives/exceptions.rs` (L.5), the classes `TransactionFailure` and
  `TransactionBoundaryError`, `Exception >> resume:`. Slices: **X1.1** export, reconstruction, the
  reservation and exhaustion (L.3–L.7) over T1.1's boundary; **X1.2** (round 2) projections and
  surviving references in the attempt's view after T1.3, and the examples' support.
- **WS-A9, suspended and shared access.** Owns `mt-authority` (`grants.rs`, `tables.rs`,
  `barrier.rs`'s dispatch, `boundary.rs`, `context.rs`), `mt-ledger` (`leases.rs`: the wake at a
  return, the ancestry query), `mt-facilities/src/shared.rs`, `mt-interp`
  (`primitives/ownership.rs`, the `Resolution::Shared` arms of bulk primitives,
  `actor_diagnostics.rs`, `processes_snapshot`'s wait kind), the classes `AccessSuspended` and
  `SharedRegion` and `SharedReference`'s waiting forms, `AwaitAccessTest`, `SharedRegionTest`,
  `mt-conformance/tests/tx_grants.rs`. Slices: **A9.1** `AccessSuspended` and the stage-4
  assertions (I.1); **A9.2** the waiting forms, the queues, the at-once rule and the diagnostics
  (I.2, I.4), the in-attempt form after T1.2 (I.3); **A9.3** §4.16.6's mechanism for
  `TransactionLocal` grants and its Rust harness, after T1.2 (F.3); **A9.4** (round 2) shared
  regions after T2.2 (J).
- **WS-D5, conformance harness.** Owns `STAGES[5]`, `conformance/stage5-plan.toml`,
  `corpus/Conformance-Transactions` and `Conformance-SharedAccess` (new), the additions to
  `Conformance-Schemas`, `-Exhaustion`, `-SafeCallables` and `-ValueEvolution`,
  `mt-conformance/tests/tx_rows.rs`, the in-image tests of `TransactionLitmusTest`, and
  `docs/conformance.md`'s "Stage 5 plan". Round 1: the plan, and every row's test written as the
  specification demands, skipping with `needs <slices> (ADR-019 R)` until those slices merge.

**Round 2** (M5b and the rest): T1.3, T2.3, X1.2 and A9.4, and

- **WS-C6, corpus and examples**: E-33.6-16 to E-33.6-19 with their narratives; the kernel's
  adoption — `SharedDictionary`'s and `SharedQueue`'s compound operations under `Transaction
  atomic:` (the roadmap's "M5–M6" corpus row), the `Transcript` façade's deferral (H.4) —;
  `docs/getting-started.md`'s transactions section; class comments; `docs/compatibility-plan.md`.
- **WS-E6, web tools**: `diag.attempts` and the *Provisional attempts* section, shared regions under
  `lifecycle.regions`, `#access` edges in `diag.waitChains`, `tools/browser_check.py --attempts`,
  `web/embed.py`, `docs/web-tools.md`, ADR-008's note.
- **WS-D5, round 2**: every row green under both executors, `MANYTALK_GC_STRESS` and 300 reference
  seeds.

**Round 3** (integrator): the merges, the 1000-seed soaks and the gate (Q.6), Evidence (D.1, D.8,
D.9), the browser checks, and M5's close in README, roadmap, architecture and CHANGELOG.

**Shared files and integration points.** `barrier.rs` is M5.0's generic skeleton and then WS-A9's
dispatch; WS-T2's bodies live in `shared.rs` and `orecs.rs` behind `mode`, so T2 does not edit it.
`exec.rs` is WS-T1's; WS-T2.2's class-side change reaches it through the mode and merges through
T1, and WS-A9.3's park reaches it through M5.0's `Denied::Wait` arms. `mt-facilities/src/shared.rs`
is WS-A9's after M5.0 routed `at` and `at_put` through the mode. `executor.rs`'s `settle_from`,
WS-F3's in M4, is WS-T1's in M5.

**What each slice verifies**, beside its own unit and executor tests:

| Slice | Verifies |
|---|---|
| M5.0 | `scripts/check.sh` green, suite counts unchanged, the image at layout version 7, the `Plain` benchmark within noise |
| T1.1 | F-34.3-008, F-34.3-010 and R-17.2-01's success and abort legs (an abort delivered through M5.0's interim hooks); chunks follow a migrated and a preempted attempt; rollback allocation-free under the guard; no reference cleared into discarded chunks over the suite |
| T1.2 | F-34.3-009, F-34.3-014, F-34.3-111, F-34.3-154, F-34.3-195, R-17.2-01's retry leg (retries forced by code changes) |
| T1.3 | F-34.3-124, F-34.3-155, R-3.4.1-01 (with T2.1), `TransactionTest` complete |
| T2.1 | TL2's unit tests; `tx_stress` and `shared_cells` over cells: isolation, SB, MP, IRIW, opacity, under both executors |
| T2.2 | D.1's measurement recorded and its decision; F-34.3-090 and F-34.3-198 (with T1.3); the same harness over stripes and `var` bindings |
| T2.3 | D.8's decision and D.9's numbers in Evidence |
| X1.1 | F-34.3-002 and F-34.3-196 (over T1.1–T1.2), F-34.3-055 to F-34.3-057, F-34.3-156, F-34.3-180, F-34.3-181, F-34.3-187, and in the fault-injection build F-34.3-184 and X-27.6.10-03 |
| X1.2 | projections in the attempt's view; E-33.6-16 to E-33.6-19 with WS-C6 |
| A9.1 | F-34.3-215; the stage-4 rows unchanged in outcome |
| A9.2 | F-34.3-216 to F-34.3-218; `#access` edges in `waitChains`; the in-attempt form |
| A9.3 | `tx_grants.rs` under both executors |
| A9.4 | F-34.3-224 to F-34.3-228 (F-34.3-227 with T1.3 and T2.2) |
| D5 | the plan checked against the matrix; every skeleton skipping with its slices named, then every row green |
| C6, E6 | the examples' narratives; `browser_check.py --attempts` |

Every slice keeps `scripts/check.sh` green and both executors' suite counts equal, runs its new
tests under `MANYTALK_GC_STRESS` in both executors and over at least 100 parallel seeds before it
merges, and carries its documentation: rustdoc, class comments, `corpus/PRIMITIVES.md`, the
CHANGELOG line and the roadmap's progress.

## Consequences

- Ordinary execution pays nothing for transactions on owned and immutable data: the mode is chosen
  per quantum, never per access; a primitive call pays one branch on `process.txn`; a process inside
  an attempt pays an attach and a detach of its chunks per quantum.
- Shared locations outside `SharedStorage` — `var` bindings, class-side `var` slots, region-0
  objects, shared regions — pay the versioned protocol over a striped orec: about 0.4 ns more than
  today's single sequentially consistent load per L1-resident read, one CAS and one release more per
  write. Sealed bindings stay plain loads.
- Inside an attempt an owned write adds an undo entry (once per unit while the filter holds it), a
  shared read a read-set entry, a shared write a redo entry; a transaction with no shared write
  commits without a lock or a clock tick.
- An `Error` escaping `Transaction atomic:` reaches outer handlers as a fresh reconstruction — a
  typed instance or a `TransactionFailure` —, never as the original object, and cannot be resumed;
  code that caught the original class outside keeps working for typed schemas. Other exceptions
  inside an attempt never reach outer handlers.
- Inside a transaction every effect without a transactional variant is refused before effect, the
  observation of futures, tasks and other executions' lifecycles included; `Transcript` output
  appears at the commit.
- A suspended access is `AccessSuspended`, still an `OwnershipError`; `awaitAt:` waits in arrival
  order and promises no progress against ordinary grants.
- Shared regions let class-side and cross-process mutable objects exist without a service, at the
  shared-access cost, with compound updates under `atomic:`.
- The runtime layout version advances to 7 and images are rebuilt; an image keeps region 0 as its
  only shared region.
- Under F's recommendation M5's exit gives twelve rows to M6, whose 38 live rows become 50.

## Evidence

`spikes/versioned-cell` (ADR-006 Evidence) bounds the protocol: an L1-resident shared read costs
0.76 ns, an ordinary write without a tick 1.38 ns, an 8-read/4-write transaction 26 ns, and one
ticking clock caps the machine at 14–28 M commits per second. M5 records here, at its close, D.1's
stripe measurement, D.8's commit clock and D.9's §34.4 costs.

## Amendments to earlier ADRs (for the integrator, with slice M5.0)

- **ADR-001.** No header change: H0 bits 6–7 stay reserved, and the stripes key on `IDENT_HASH`
  (D.1).
- **ADR-002.** Rule 3 restated (D.1, D.2, J.3): region 0 and shared regions follow the versioned
  protocol over striped orecs, their tags never enter `cache_rd` or `cache_wr` and are recognised
  through `cache_sh`; the barrier generic over the access mode (C.1); `AccessFault::Suspended`
  (I.1) and `Denied::Wait` (F.3); `Resolution::Shared` (J.3); registrations and grants over shared
  regions in a world stop (J.6); the note on D25 answered.
- **ADR-003.** The process's attempt record and reserved failure; the boundary frame and its
  phases, and the `ReExecute` frame of a parked bytecode (A.6); `WaitReason::Access`; the checkpoint
  as built (B.4); a fatal end inside an attempt rolls back before settlement (B.7); attempts
  attached and detached per quantum (B.8).
- **ADR-005.** Runtime layout version 7 (A.2); images keep only region 0 among shared regions
  (J.8); the stripe table and `GVC` are not saved (M).
- **ADR-006.** Its transaction design is completed by this record: D (the TL2-hybrid, released at
  `max(wv, v + 1)`, with stripes for every shared location but `SharedStorage` cells and a
  lock-free read-only commit) and L (failure export); open question 1 answered by F.3 (wait on the
  grant, `pending_external` fairness), 2 by B.6 (whole-outer-attempt retry, the only recovery in
  M5), 3 by D.7 (yes), 4 by D.8 (the default and the measurement); "Reference mode: one global
  mutex" superseded (E); hook 4 replaced by C.1's modes; hook 11's chunks attached per quantum
  (B.8). Closed children stay M6's, Level 0 M8's.
- **ADR-008.** `diag.attempts` and the *Provisional attempts* view (N).
- **ADR-011.** E.3's `global_binding { KEY, VALUE, OREC }` superseded by stripes unless D.1's
  measurement falls back to it; E.2's `wait_for_hold` waits for commits (D.6); F.2's encoder gains
  the abort-boundary recipient and copies values out of an aborted attempt (L.3); the reserved
  failure pool decided (L.7); F.3's non-resumable record gains a kind (L.5).
- **ADR-014.** The open question on services answered (H.4); the amendment's items 2 and 3 given
  their transactional rules (K); `var` bindings fully transactional (D.7).
- **ADR-015.** §4 built (C.1); no new hand-over (D.10).
- **ADR-016.** The describers' hook point is the interception, still not built (L.1); projections
  read in the attempt's view and join its read set, values allocated in an aborted attempt are
  copied out (L.3).
- **ADR-018.** Suspension verdicts are `AccessSuspended` (B.4, B.5; I.1); E.6's boundary mechanism
  serves the abort boundary (B.5, L.1); K's inspector lists shared regions (J.9); B.5's `Granted`
  cells are owner-only for their holder inside its attempts (C.2).

## Open questions (defaults apply)

The owner's:

1. **Staging of the transaction-local-grant group** (F): (a) re-stage F-34.3-080 to F-34.3-089,
   F-34.3-091 and R-34.3-01 to stage 6 and build the mechanism in M5 (recommended, the default);
   (b) serial closed children for collections in M5; (c) the rows at 5 in Rust-harness form.
2. **The receiver of `atomic:`** (a corpus choice, B.1): `Transaction atomic:` (default); `[ … ]
   atomic`; `self atomic:`.
3. **Reference and production** (E): one TM in both executors, no serialized switch (default), and
   the plan's M5a/M5b restated by facility.
4. **ADR-006's four questions**, answered as that record recommended: wait on the grant (F.3),
   whole-outer-attempt retry (B.6), class-side state fully transactional (D.7), one ticking clock
   until D.8's measurement decides.
5. **D19's two questions** (K): a `once` binding's first store publishes with the transaction
   through a transactional read of the unbound binding; `SharedCache` lookups are tracked and its
   fills deferred to the commit.
6. **The reserved failure pool** (L.7): one `TransactionFailure` per boundary, reserved at entry,
   kept by the process when unused.
7. **The orec layout** (D.1): a striped table outside the heap for every shared location but
   `SharedStorage` cells, confirmed by the measurement, with an inline orec for `var` bindings as
   the fallback.
8. **Services inside transactions** (H.4, ADR-014's question): `afterCommit:` with the `Transcript`
   deferring through it (default), or every service refused.

Questions with defaults that need no decision unless a stream raises them:

9. Lifecycle observations of other executions — `futureState`, `actorState` and their kin — are
   refused inside attempts (H.2): their answers would join a transaction unvalidated.
10. Non-`Error` exceptions end handler search at the abort boundary and run their default action
    inside the attempt (L.1).
11. No serial mode after repeated retries; backoff by yields (B.9).
12. Images keep region 0 as their only shared region (J.8) until a boot-time use of §4.9.2 needs
    more.
13. The attempt's fresh objects are undo-logged like others (C.2), and a resumed attempt opens a
    fresh chunk (B.8): both stay simple until D.9 measures them.
