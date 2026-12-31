# ADR-020: M6 runtime interfaces — closed child transactions: child attempts and families, ordered establishment and witnesses, recovery, failure across child boundaries, `atomicNested:`, transaction-compatible structured operations, transaction-local grants for families

Status: Accepted (the administrator's approval 2026-10-23 after the acceptance review, roadmap D36:
accepted as built, with the departures in its implementation notes and the amendments made at the
merges); its ten questions decided by the administrator (D35, 2026-10-21), question 7's scaling
target set on 2026-10-23; built by M6's streams and closed with M6 on 2026-10-23 ("Verification at
M6's close"). Written as the design
round of milestone M6 (2026-10-21), as ADR-019 was M5's, ADR-018 M4's, ADR-017 M3's and ADR-011
M2's. It completes the design that ADR-006 left Proposed under "Closed children (§20)", answers that
record's open question 2 (whole-outer-attempt retry, decided by D35), and takes up every item
ADR-019 handed to M6: its B.11 room (`Attempt.parent`, `LayerMarks`, the relabelling of a child's
chunks into its parent, `ChildRecord.derived_cancel`, `atomicNested:`), its staged refusals (ADR-019
G), the reservation per nested boundary (ADR-019 L.7), the child legs of its rows (ADR-019 L.8), and
the open items of the implementation notes of WS-A9.3, WS-A9.4, WS-X1.2 and WS-D5's round 2. The
administrator decided its ten questions on 2026-10-21 (D35), listed at the end: questions 1–6, 8 and
9 as proposed, question 7 otherwise ("Measure first"), and question 10 with their own answer, which
a third revision builds in — every authority verdict a child's evaluation depends on is recorded in
its witness, and an establishment invalidates a child whose verdicts differ from those its actual
entry state gives, which only a preceding position's grant can cause; a verdict of external
authority holds as recorded, as the administrator confirmed (D.2–D.3, J.3). Revised the same day
after an independent review: rollback coverage inside layers (B.2), the family's writes to objects
the parent owns (C.6), heap labels across workers (A.5, B.4–B.5), the slice plan (S), a cancellation
delivered once (E.5), and minor points throughout, three of them turned into questions 8–10; and
once more after the review's re-check: each layer's reservation kept in its `Layer` (F.5), a
consumed cancellation request re-armed by every rollback but its own (E.5), a re-executed member's
leases (E.1), sequential regrants under I.5's age order, and every read set growing with
`try_reserve` (F.6).
Date: 2026-10-21
Spec: §12.5 (transactional order), §16.3–16.6 (consistency, provisional candidates, retry, effects
as they apply to children), §16.7 entirely (§16.7.1–16.7.14, the witness model), §20 entirely
(§20.1–20.10, §20.11's stale-failure example, §20.12's latency, §20.13's counterexample, §20.14's
`atomicNested:`), §3.4.1 (lent storage keeps its class in closed-child families), §4.11.5–4.11.6,
§4.16.5–4.16.7, §4.21.10, §4.22.9, §4.22.11, §4.23.8 (transaction-local grants and allocation
leases), §8.7–8.10, §10.6, §11.9.6, §14.4, §17, §18.1–18.3, §19.2–19.9, §19.11.10, §27.4, §27.6
(§27.6.6, §27.6.7, §27.6.10), §29.1, §31, §33.6 examples 4, 15 and 24–26, §34.2–34.4; Companion
§2.3–2.6, §4.6–4.7 and §6; ADR-002, ADR-003, ADR-006, ADR-007, ADR-011, ADR-013, ADR-015, ADR-016,
ADR-017, ADR-018, ADR-019

## Context

Milestone M6 is spec stage 6, "closed parallel transactions: ordered child acceptance, failure
dependencies, and parent recovery" (§34). Its exit (`docs/maintain/roadmap.md`) is every stage-6 row of
`conformance/matrix.toml` green, with the 227 rows of stages 1 to 5 staying green, under both
executors and over the 1000-seed soak, plus two exit tests that are not rows, which this record adds
to the roadmap's exit (the risk register asks for the first before parallel children): a model check
of the TL2-hybrid with closed children and ordinary writers, and the opacity of a family — no
"zombie" read by a parallel child. The matrix stages 51 rows at 6: 49 `missing`, R-4.22.11-02
`passing` and R-4.22.11-01 `withdrawn` (replaced by R-4.22.11-02). The 50 live rows:

- the general §34.3 bullets F-34.3-003, 004, 025, 043, 078, 102, 103, 105, 135, 138, 139, 168, 169
  and 194, and the witness-model group F-34.3-058 to F-34.3-066;
- `atomicNested:` (D24): F-34.3-219 to F-34.3-223;
- the transaction-local-grant rows re-staged from 5 by the administrator's decision on ADR-019's
  open question 1 (D32): F-34.3-080 to F-34.3-089, F-34.3-091 and R-34.3-01;
- Companion §6's callback-identity rows C-6-005 and C-6-006;
- the §33.6 examples E-33.6-04, 15, 24, 25 and 26;
- the normative statements R-20.11-01 (§20.11), R-20.13.2-01 (§20.13.2) and R-4.22.11-02 (§4.22.11).

R-4.22.11-02 is `passing`, but its two tests (`Example12RecursiveConstruction`) build the tree under
default leases and into another region through explicit leases, with no failure and no transaction;
the row's text and §4.22.11 also ask for "ordinary partial progress after failure" and "the
corresponding transactional rollback behavior". The first leg exists unlinked —
`Example14PartialProgress >> testAFailedBuilderLeavesWhatItInstalled` (E-33.6-14) builds the same
pattern and fails a builder —, the second is example 15, which
`docs/understand/programming-model/12-recursive-construction.md` defers to M6. R.2 says what M6 adds.

F-34.3-194, "nested parallel collections inside a transaction (once §3.1 item 3 is resolved)",
carries a condition that refers to nothing the specification contains: §3.1 is "Logical storage
locations", whose third example (a global-binding cell) is unrelated. §4.22.9 ("descendant successes
merged into a subsequently aborted child are also discarded") and §4.22.11's transactional rollback
require nested transaction-compatible collections anyway, so this record treats the row as
unconditional — decided (D35, question 6), the broken reference noted for a correction of the
specification.

What already exists and is reused, verified in the code on a66cf3c:

- **`mt-tx` is thin.** `crates/mt-tx/src/lib.rs` holds `HOOKS`, `install` and the registrations of
  `atomicRun`, `transactionIsActive`, `afterCommit` and `attemptsSnapshot`; `export.rs` the bodies
  of `TxHooks` (`reserve_failure`, `export`, `reconstruct`). Its documentation says the acceptor
  loop, witnesses and closed children are M6's; its Cargo description names them as if built.
- **The attempt record's M6 fields are stubs.** `mt_process::attempt::Attempt` has `parent:
  Option<AttemptId>` and `marks: LayerMarks { undo, redo, reads: u32 }`, only ever set to `None` and
  zero by `Attempt::new`; `local_grants: Vec<LeaseIdx>` is filled only by the Rust harness's grant
  API. The record lives in `Process.attempt: Option<Box<Attempt>>`, one per process; `Process.txn`
  mirrors its id, `Process.epoch` is its id inside an attempt. One predicate, `Attempt::owns`,
  serves two purposes: `log_owned` skips the undo entry of an object it recognises, and ADR-019
  J.7's paths read and write such an object in place (`transactions.rs`); `QuotaCharges::charge`
  adds to a lease's existing entry.
- **The logs cannot layer yet.** `UndoLog::log` skips a location its 64-way filter remembers, so a
  child segment would miss the unit its parent logged; `RedoBuffer::put` (`mt_authority::tm`)
  overwrites an entry in place, so a child's write would destroy its parent's tentative value;
  `ReadEntry` records a location and a version, no datum; the three logs have `clear()` and no cut
  back to a mark. `tm::Tx` carries one `age` and one `rv` and borrows the record's `reads` and
  `redo`; nothing in `tm.rs` knows a parent, a layer or a family.
- **The heap nests already.** `Heap::begin_attempt(worker, id)` pushes an allocation frame labelled
  with the attempt on the worker's attempt stack ("Attempts nest (closed children, §20)"),
  `end_attempt` pops only the top, `commit_attempt(attempt, into: Option<AttemptId>)` relabels every
  chunk of an attempt into its parent or committed state, and `mt-heap`'s property test commits a
  child into its parent and discards both. The interpreter calls it with `None` only
  (`transactions.rs`, `commit_attempt`). Chunks follow their process per quantum (`attach_attempt`,
  `detach_attempt`, which find the record through `process.attempt`). The bookkeeping assumes one
  worker per open label (`open_attempts` maps a label to the worker that opened it, and
  `commit_attempt` and `discard_attempt` refuse a label open anywhere, `StillOpen`); a label's first
  chunk has 1 024 words (`ATTEMPT_CHUNK_WORDS`, doubling); relabelling, discarding and the range
  lookup each walk the whole chunk table under its lock; and a relabel changes no `AttemptStamp`.
- **The boundary machinery finds the innermost boundary.** `NativeKind::AtomicBoundary { phase:
  AtomicPhase }` (`Body`, `Exit`, `Committed`, `Retry`) marked `Marker::AbortBoundary`;
  `structured::innermost_boundary`, `Interpreter::unwind` and the handler search stop at the
  innermost abort boundary. Ownership by an attempt is an exact label match — `Attempt::owns` over
  `attempt_chunk_ranges(self.id)`, `Recipient::AbortBoundary` over `Heap::attempt_of` — not
  ancestry.
- **One reservation per process.** `Process.reserved_failure: Oop` is the single reserved
  `TransactionFailure` (ADR-019 L.7); `export::arm` writes its `TAG`, `MESSAGE_TEXT` and `ORIGIN`
  before the encoder runs, nothing ever disarms it, and an export that answers `Export::Retry`
  leaves it armed with the retried attempt's tag and origin (WS-X1.2's note). The descriptive
  delivery reads the origin back from it (`export.rs`); `deliver_reserved` spends it inside a
  `NoAllocZone`; `abort_crossing`'s `with_origin(pid)` is lost by `pack()`'s 24 bits.
- **Structured operations refuse inside attempts.** `send_in::<InAttempt>` refuses `TxClass::Staged`
  primitives with the message naming stage 6: `collectionRun` (which serves `parallelCollect:`,
  `parallelDo:` and `parallelCollectTransfer:` alike), `reductionRun` and
  `leaseTemporaryFootprints`; `admit_operation`, `prim_scope_run` and `prim_scope_fork` check
  `process.txn` themselves; `callbackLeaseGranted` — the sequential-lending wait at a callback's
  start — is `Forbidden`. `Kernel-Tests`' `TransactionTest >>
  testEffectsWithoutATransactionalVariantAreRefused` asserts the stage-6 message for
  `parallelCollect:`; `SharedRegionTest >> testLendingInsideATransactionIsStaged` pins two
  primitives that are in fact `Forbidden`. The corpus comments of `privateParallel:kind:plan:` and
  `privateReduce:initial:structure:plan:` say "Forbidden in a transaction".
- **A collection's members are compact** (ADR-018 F.3). `admit_positions` draws a pid block (`base +
  i`), resolves the plan, installs its grants with `plans::install_requests` (inside a quiescence
  round that advances the shared epoch for shared regions), accepts the `ScopeRecord` — per-position
  state bytes, `position_leases`, the inline `Aggregate`, the cancellation word `cancel:
  Arc<AtomicBool>`, no `ChildRecord` — and pushes the owner's `StructuredJoin` frame; drivers
  (`SlotKind::Driver`, `Executor::run_driver`, `DRIVER_CHUNK` 16) claim positions and materialise
  them (`try_materialise`) as recycled native processes (`invocations.rs`, `Process::rearm`), each
  with its `Process` object allocated at materialisation; `settle_structured_member` writes a result
  into the result Array and `settle_succeeded` settles a success without the scope's lock, by a
  compare-and-swap of its position from `Running`. A driver that finds nothing ready retires
  (`Scheduler::retire_driver`), and a later readiness requests a new one. The owner's join frame,
  `StructuredJoin { scope, accepts }`, keeps no phase, and its wait consumes an accepted request of
  the owner (`Cancellation::accept_in_join`). A child's failure enters the aggregate as its
  `FailureDescription` (`FailureEntry { minimal, description }`), and the delivered
  `StructuredFailure`'s `failures` are those descriptions (`build_failure`): children's failures are
  delivered as descriptions, not reconstructed exceptions.
- **Cancellation of members is one word.** Forks share the scope's `Arc<AtomicBool>` as their
  request word; collection members poll it as a sticky word. `ChildRecord.derived_cancel:
  DerivedCancel { epoch, cause }` ("attempt-local derived cancellation, M6") is set to its default
  by `accept_child` and never read but by a unit test; forks, the only `ChildRecord`s of structured
  work, stay forbidden in transactions.
- **Transaction-local grants exist for the harness.** `Interpreter::establish_local_grant(heap,
  holder, issuer, kind, footprint)` (`local_grants.rs`) installs a
  `GrantClass::TransactionLocal(attempt)` lease held by `Holder::Attempt`, not added to the holder's
  `AuthorityContext` (so the holder meets its own grant as a suspension), inside a world stop that
  flushes the parked processes' caches but does not advance the shared epoch (WS-A9.4's gap); an
  exclusive grant over a `SharedStorage` sets its `Granted` orecs through `cells::grant_exclusive`.
  Every verdict path passes `family = None` (`grants.rs`: `is_external_local`'s callers), so
  "family" means the holder's pid; only establishment passes an attempt. An external waiter flags a
  region's grant entry (`Grant::pending_external`), which dies with the entry at the return, while a
  storage's flag lives in its queue and outlives the grant (`access_queues.rs`). No age orders
  transaction-local grants: an attempt that meets one always retries with `RetryWait::Lease`. Every
  end of an attempt returns its grants (`return_local_grants` at the commit's step 1 and in
  `rollback_attempt`).
- **Checkpoints.** The runtime arrives at `#atomic…`, `#collectionBeforeAdmission`,
  `#collectionAdmitted`, `#scopeJoinParked`, `#leaseGranted`, `#leaseReturned` and the others
  ADR-018 I and ADR-019 P list; the corpus at `#callbackStarted` (`SafeCallable >>
  privateCallback:`). None belongs to a reduction's node or to a transaction-local grant. Roles bind
  by process name; `checkpoint:for:occurrence:` binds the n-th arrival. `#callbackStarted` comes
  before the callback's first statement, before a member could name its process.
- **Corpus.** No `atomicNested:` exists (`TransactionBoundaryError`'s comment says M6 reuses it).
  `Examples-ProgrammingModel` has no classes for examples 4, 15, 24, 25 or 26; the five stage-5 rows
  that WS-D5 left open name M6 (F-34.3-090's grant leg, F-34.3-181's child-abort leg, the children
  of F-34.3-184 and X-27.6.10-03), and `Example29MinimalFailureUnderExhaustion`'s comment calls a
  closed child's export under exhaustion stage 5's, contradicting
  `ConformanceTransactionExhaustionTest`.

Constraints that are not reopened: the accepted records (roadmap D16–D34) — std-only runtime crates
with `unsafe` confined to `mt-core` and `mt-heap` (ADR-007), one access barrier per logical location
(ADR-002), mandatory paths never allocate (§27.6.8), the reference executor is the product until
stage 7, standard Smalltalk syntax (ADR-004, D6) with immutable temporaries (ADR-012), one `under:`
plan per operation (ADR-013), sealed class-side state (ADR-014), data-race freedom through ownership
with listed hand-overs (ADR-015), the declarative failure export (ADR-016), quiescent image saves
through stage 6 (A7), and ADR-019's TM — one TM in both executors, the lazy clock with the
sample-first extension, one `GVC` ticked by writing commits (ADR-019 D.8), stripes for every shared
location but cells and `var` bindings, older wins at commit, the mode-specialised dispatch. Where
the specification leaves a choice this record takes the simplest option that keeps M7 (the §34.4
baseline, the corpus, the web tools) and M8 (Level 0, §16.7.14) open, and says why; corpus selectors
are corpus choices and are marked as such.

## Decision

Terms used below. A **closed child** is either a **layer** — the synchronous child of
`atomicNested:` (§20.14), a nested segment of the invoking process's own attempt record — or a
**member** — one callback invocation of a transaction-compatible collection, or one combining
invocation of a transaction-compatible reduction (§20.1), with an attempt record of its own in its
own process. The members of one operation and the attempt that admitted it, its **parent**, form a
**family**; the parent's **label** is the attempt id of its innermost layer when it admitted the
operation. A member runs as the **head** when every logical predecessor is established at its start,
otherwise (M6b only) as a **candidate**; the **frontier** is the number of positions established so
far; a transaction is **doomed** when it must retry from its outermost attempt.

### A. Vocabulary and slice M6.0

The shared vocabulary lands first, in one integrator slice (M6.0), as M5.0 did for ADR-019: types,
signatures, frames, flags, corpus skeletons and the plan file, and nothing that behaves differently
— every structured operation still refuses inside an attempt, and `atomicNested:` inside one fails
into its method body. M6 adds no syntax (D6; G.1) and changes no object or image layout: the runtime
layout version stays 7, so images need no rebuild for M6.0.

**A.1 Ids.** A layer and a member each take an `AttemptId` from the session counter (ADR-019 A.1) at
entry and at every re-execution; it labels their chunks. A member's `age` is its transaction's age,
the id of the outermost attempt's first attempt (ADR-019 A.1), so the age names the transaction and
every family in it: `TxLocked(age)` stays the commit's lock word, and `GrantClass::TransactionLocal`
carries the age (I.1). `FamilyIdx` is not needed: a family is reached from its parent's record and
its members' records (B.4, M).

**A.2 Processes, frames, waits** (`mt-process`):

```rust
pub struct LayerMarks {                 // ADR-019 B.3's type, extended: where a layer begins
    pub undo: u32, pub redo: u32, pub reads: u32,
    pub after_commit: u32, pub grants: u32, pub quota: u32,
}
pub struct Layer {                      // one atomicNested: in progress (B.2)
    pub marks: LayerMarks,
    pub label: AttemptId,               // its chunks' label; Process.epoch inside it (B.2)
    pub chunks: ChunkRanges,            // its label's ranges, for the innermost-label test (B.2)
    pub boundary: FrameRef,             // its NestedBoundary frame
    pub checkpoint: EntryCheckpoint,    // the per-process state at its entry (C.4 of ADR-019)
    pub reserved: Oop,                  // its own reservation, which only its boundary spends (F.5)
    pub spare: Oop,                     // an unspent reservation of a layer it enclosed, reused
}
pub struct MemberLink {                 // the record of a member (B.3)
    pub family: Arc<TxFamily>, pub position: u32, pub mode: MemberMode,  // Head | Candidate
}
// Attempt (ADR-019 B.3) gains:
//   layers: Vec<Layer>                 innermost last; `marks` stays the innermost layer's marks
//   member: Option<MemberLink>         None for an outer attempt
//   operation: Option<Arc<TxFamily>>   the transaction-compatible operation it is parked in, if any
//   root: Option<Arc<TxRoot>>          shared by the transaction's attempts once a family exists
//   witness: WitnessLog                a candidate's datums, every member's verdicts (D.3)
//   nested_spare: Oop                  an unspent reservation of an outermost layer, reused (F.5)
//   accepted_request: bool             its join consumed its owner's cancellation request (E.5)
//   replaced_by: Oop                   the failure in the place of a cancellation it accepted (E.5)
//   replaced_layers: usize             the layers open around that failure (E.5)
//   report: Option<AttemptId>          a member's report label from its export to its hand-in
//                                      (F.2; added by WS-X2.1, see its implementation notes)
// and keeps `parent` (the parent's label, Some for a member) and `local_grants`.
// Process gains `pending: Option<PendingKey>`, a waiter's registration in a pending count (I.5).
```

The module `mt_process::family` declares `TxFamily`, `TxRoot { age, doomed: AtomicBool, wait:
Mutex<Option<RetryWait>> }` — the wait a doom's detector met, first writer wins, which the outermost
attempt performs at its retry point (E.3) —, `FrozenView`, `Delta`, `Slot` and `Contribution` (C.2,
D.1). Frames: `NativeKind::NestedBoundary { phase: NestedPhase }` (`Body`, `Exit { transfer:
ExitTransfer }`) and `NativeKind::ChildBoundary { phase: ChildPhase }` (`Body`, `Exit { transfer:
ExitTransfer }`, `Awaiting`, `Reexecute`, `Settling`; `Restart`, a candidate's witness exhaustion
waiting for its turn, added by WS-F4.2), both marked `Marker::AbortBoundary` while
their body runs; `NativeKind` stays 48 bytes (M6.0 asserts it). `WaitReason::Turn(ScopeIdx)`, kind
`#turn`: a member that has handed its outcome to its family and waits for its establishment, or
(M6b) a candidate waiting for its turn before it admits a nested operation or performs an access
that a preceding position's grant decides (J.3) — parked for the access at ADR-019 F.3's `ReExecute`
frame, which gains that wait within `NativeKind`'s 48 bytes. `Process::trace` covers the new fields
(M). `Attempt::owns` comes to mean "a label of the record or of one of its open layers" and
`Attempt::owns_innermost` joins it, and `QuotaCharges::charge` coalesces only above the innermost
layer's mark (B.2).

**A.3 Authority and the TM** (`mt-authority`):

- `tm`: `RedoBuffer::mark() -> u32`, `truncate_to(mark)`, `fold_above(mark, enclosing)` (amended
  by WS-T4.1, B.2) and the layered `put_layered(heap, location, value, unit, mark)`, with
  `Tx::in_layer(mark)` buffering through it (B.2); the frozen forms `FrozenRedo` and
  `FrozenReads`, whose oops are atomic words (M); `WitnessLog` with `WitnessEntry { location, datum:
  u64 }` and `VerdictEntry { subject, op, verdict, decider }`, the decider a `Decider` (`None`,
  `Own`, `Parent`, `Position { scope, position }`, `External`), duplicates dropped by a small filter
  (D.3); `Tx::with_view(self, view: ViewRef<'a>, witness: &'a mut WitnessLog) -> Tx<'a>`, the
  family view a member's reads consult (C.3), and the member's witness log a candidate's reads
  record their datums in (amended by WS-T4.2, D.3); `tm::revalidate(entries) -> bool`, the
  extension's revalidation over several read sets (C.4); `tm::witness_holds(heap, &WitnessLog,
  &Delta) -> bool` (D.3), checked by `tm::validate_contribution` for a candidate's contribution and
  by `tm::validate_promotion` at a candidate's turn (J.3; both WS-T4.2's); `Conflict::Doomed`.
- `AuthorityContext.family: Option<AttemptId>`, the age of the transaction the context's process is
  in, set where the mode switches; every verdict path passes it (I.1) and answers its decider with
  its verdict — `verdict_at`, `shared_verdict`, `validate_grants` and the boundary checks (D.3).
  *Amended by WS-F4.2 (J.3):* `AccessMode::awaits_turn(decider)` — `Plain` answers `false`, an
  attempt's mode `true` for a candidate and a decider that is a preceding position's grant —, asked
  on the slow path before the verdict is recorded, which then answers `AccessFault::Turn`
  (`Denied::Turn` to a bytecode) instead of the verdict. *Amended by slice WS-RA:*
  `AccessMode::takes_authority` is asked after it is recorded, before owner-only storage is admitted
  (ADR-019's amendment); a member extends its view as C.4 says.
- `cells::grant_exclusive_local` and `return_exclusive_local` (I.3); the per-footprint pending count
  of `AccessQueues`, keyed by a storage or a region footprint (`PendingKey`), its registrations
  carrying the waiter's kind and a transaction's age, and `RetryWait::Pending` keyed by it (I.5).

**A.4 Ledger** (`mt-ledger`): `ScopeRecord` gains `transactional: bool`, `window: u32` (added by
WS-F4.2: J.2's window, 0 for a chained operation) and `derived:
Option<DerivedCancel>` — the type moves from `ChildRecord`, whose field is dropped (E.4); the
per-position state bytes gain `complete` (an outcome handed in, not yet established) and
`reexecuting`; its oops gain the Array of the members' `Process` objects, allocated at admission
(B.5); and a transactional operation's members never settle through `settle_succeeded`'s lock-free
path (H.3). `FaultOperation::NestedEntry` (`#nestedEntry`, `mt-core`), the fault hook of a nested
boundary's reservation (F.5).

**A.5 Heap** (`mt-heap`), none of it observable by M5: a **chunk list per label**, so that
`commit_attempt`, `discard_attempt` and `attempt_chunk_ranges` walk the label's own chunks instead
of the whole chunk table under its lock, which M6 would otherwise do once per member and once per
`atomicNested:`; a **relabel stamp** — `commit_attempt` bumps the calling worker's
`attempt_changes`, so a record whose label has received chunks reads its ranges again at its next
test (C.6); a **nested first chunk** — a layer's, a member's or a report label's (F.2) first chunk
has `NESTED_CHUNK_WORDS` (128) words, doubling as today, instead of `ATTEMPT_CHUNK_WORDS` (1 024),
so a label that allocates little keeps little; and a debug assertion that a label is open on one
worker at a time, which `open_attempts` (a label → the worker that opened it) and its `StillOpen`
guards assume. Nothing allocates on behalf of another label: the members' `Process` objects are
allocated by the owner at admission (B.5), and a member detaches its labels before it hands its
record in (B.4).

**A.6 Interpreter** (`mt-interp`): the module `families` (the acceptor and the member lifecycle,
stubs); `transactions` gains `prim_atomic_nested_run`, failing into its body;
`TxHooks::reserve_failure` answers the reservation it secured — reusing a held one whose tag is
current — instead of writing `Process.reserved_failure`, and `TxHooks::reconstruct` takes the
reservation it spends (F.5): `atomicRun`'s entry keeps its own in `Process.reserved_failure` as
today, and `mt-tx`'s bodies change with the signatures only; the `fun_in_attempt` slots of
`collectionRun` and `reductionRun` declared, still refusing; the flag `--speculation-window N` for
`run`, `test` and `serve` (J.2; parsed, default 0 until WS-F4.2).

**A.7 Corpus, tools, matrix.** `Transaction class >> atomicNested: aBlock` and
`privateAtomicNested:` (primitive `atomicNestedRun`; its body answers `self atomic: aBlock` when
`Transaction isActive` is false and fails otherwise until WS-T3.1); `corpus/PRIMITIVES.md`; `mt-tx`
registers `atomicNestedRun`; `tools/stage_plan.py` gains `STAGES[6]` (R.5) with an empty
`conformance/stage6-plan.toml`, and `tools/tests/test_stage_plan.py` pins `[2, 3, 4, 5, 6]`; the
matrix's hand-maintained fields: R-4.22.11-02 lists E-33.6-14's test and a skipping skeleton of
E-33.6-15's beside its two, is set to `planned` with a note naming this record, and keeps that
status until the skeleton passes (R.2); F-34.3-194's note records the stance of the Context.

### B. The child attempt (§20.1, §20.3–20.4, §16.2, §17; Companion §2.3–2.6)

**B.1 Two forms, one rule.** Every closed child has its own undo segment, redo layer, read-set
portion and chunks, and contributes to its parent only through an acceptance in logical order. The
two forms differ in where the record lives, because §20.14's child runs synchronously in the
invoking process while §20.1's members run in processes of their own, possibly on other workers:

| | Layer (`atomicNested:`) | Member (collection or reduction invocation) |
|---|---|---|
| Record | a `Layer` on the invoking process's `Attempt.layers` (ADR-019 B.11's marks) | an `Attempt` of its own in its process, `parent: Some(label)`, `member: Some(link)` |
| Chunks | a fresh label pushed on the worker's attempt stack above the enclosing one | a fresh label; relabelled into the parent's label at establishment |
| Undo | entries above `marks.undo` of the same log | its own log, appended to the parent's at establishment |
| Redo | entries above `marks.redo`, shadowing the enclosing layer's (B.2) | its own buffer, folded into the family's delta at establishment (D.4) |
| Reads | entries above `marks.reads` of the same read set | its own read set, appended to the family's retained reads at establishment |
| Boundary | `NestedBoundary`, an abort boundary | `ChildBoundary`, an abort boundary at the base of the invocation's stack |
| Predecessors | none but the enclosing attempt's preceding state (§20.14) | the operation's earlier positions in logical order (§20.2, §12.5) |
| On invalidation | the whole outer attempt retries (G.6) | re-executed alone while not yet established; else the transaction retries (E) |

**B.2 Layers** (`atomicNested:`; the mechanism, its semantics in G). Entry pushes a `Layer` whose
marks are the current lengths of the undo log, redo buffer, read set, `after_commit`, `local_grants`
and quota charges; takes a fresh label, sets `Process.epoch` to it (so a store into a frame or
context older than the layer is undo-logged in the layer's segment, ADR-019 C.3) and opens it on the
worker (`Heap::begin_attempt`); captures the layer's `EntryCheckpoint`; and **clears the undo log's
filter**, so a unit the enclosing layer logged is logged again and the layer's replay restores the
value it had at the layer's entry (today's filter would skip it). The redo buffer **shadows**
instead of overwriting: `put_layered` appends a new entry when the key's newest entry lies below the
innermost mark, linking the entry it shadows; reads find the newest; `truncate_to(mark)` drops the
entries above the mark and restores the index to the shadowed ones; `fold_above(mark, enclosing)`
copies each shadowing value into the entry it shadows when that entry is the enclosing layer's (at
or above `enclosing`, the enclosing layer's mark, 0 for the outermost) and drops the shadow, and
keeps a shadow of an older entry, which becomes the enclosing layer's — that layer's own discard
still needs the older value. One mark cannot tell the two apart (an empty enclosing layer has the
inner layer's mark), and folding a shadow of an older entry would let an inner layer's value survive
the discard of the layer enclosing it (WS-T4.1, amending this record). After the outermost merge
each key again holds one entry, at its first write, so the commit's write-back and lock order
(buffering order, `tm::Tx::commit_writes`) are unchanged. Merge (normal exit or a valid transfer
out): `end_attempt` and `commit_attempt(label, Some(enclosing label))`,
`fold_above(layer.marks.redo, enclosing.marks.redo)`, pop the layer (its checkpoint
dropped: §20.14 merges execution-state changes), restore `Process.epoch`, clear the filter again.
Discard (an exception crossing or a cancellation): replay the undo entries above the mark backwards,
`truncate_to`, truncate `after_commit`, return any `local_grants` above the mark (a collection
inside the layer returns its own before the layer can exit, so none is expected), refund the quota
charges above the mark, restore the layer's checkpoint, `end_attempt` and `discard_attempt(label)`,
pop — allocation-free, inside the `NoAllocZone` as ADR-019 B.7's rollback. A rollback that drops
open layers without running their exits — ADR-019 B.6's internal retry, B.7's fatal end, a member's
discard, re-execution or doom (E.1–E.3) — drops them with the record, their reservations and spares
with them (F.5). The read-set entries above the mark stay in **every** outcome: a merged layer's
reads are its parent's, a discarded one's are its failure witness (§16.7.9, §20.6), and both join
the outer commit's validation (§16.7.13). ADR-019 B.8's per-quantum attachment attaches the outer
label and every layer's in order and detaches them in reverse, so a layer's chunks follow its
process.

**Ownership inside layers** (ADR-019 C.2, J.7). One predicate cannot serve both of `owns`' uses once
labels nest: `log_owned` skips the undo entry of every object `owns` recognises, and J.7's paths
read and write such an object in place, so a layer's write to an object that the outer attempt or an
enclosing layer allocated would be neither logged nor buffered, and would survive the layer's
discard. Two predicates replace it. `owns` — the object carries a label of the record or of one of
its open layers — decides that an access bypasses the TM: read plainly, written in place, no
read-set or redo entry, the object being owner-only for the record wherever it lives.
`owns_innermost` — it carries the innermost open label — decides that a store needs no undo entry,
since the innermost discard takes the object away. A layer's store into an object of an older label
is therefore undo-logged in the layer's segment, replayed by the layer's discard and kept, after a
merge, for the enclosing layer's — unless the enclosing label holds the object (slice WS-K54,
amending this record: its amendment below). Quota charges coalesce only above the innermost layer's
mark — `QuotaCharges::charge` adds to a lease's existing entry today, which a length mark cannot
split —, so a discard refunds exactly the layer's charges. Each layer keeps its label's ranges
(`Layer.chunks`), and a merge's relabel bumps the worker's stamp (A.5), so the enclosing record
reads its ranges again before its next test.

**B.3 Members.** A member's record is created when its invocation starts (H.3) and re-created at
each re-execution: a fresh id, the family's `age`, `parent: Some(parent label)`, `rv` from the
family (C.4), the parent's code epoch at admission, the member's own `EntryCheckpoint`, and `member:
Some(MemberLink { family, position, mode })`. Its `ChildBoundary` sits below the corpus entry of the
invocation (`SafeCallable >> privateCallback:`), so `#callbackStarted` and everything after it run
inside the member's attempt, in the `InAttempt` mode. A member's `Transaction atomic:` is flattened
into its attempt (ADR-019 B.2); it can open layers (`atomicNested:`) and admit nested
transaction-compatible operations, becoming the parent of a family of its own (H.6).

**B.4 Where the record lives, its lifetime and its settlement.** The record lives in the member's
process while the member runs, and moves through its family when the member completes: the member
detaches its labels from its worker (`Heap::end_attempt`, ADR-019 B.8) — `end_run`'s detach finds
the record through `process.attempt`, empty after the hand-in, and a label left open would take the
next process's allocations on that worker and fail the owner's relabel with `StillOpen` —, hands the
record, with its candidate outcome, to its family's slot under the family's lock (D.1; hand-over H9,
ADR-015 amendment) and parks; the owner — the parent's process — takes it from there to establish or
invalidate the position (D). An established member's record is consumed by the establishment (merged
or discarded) and the member's process only settles: it publishes nothing more (D.4), hands back its
tag credit and retires. An invalid member gets its record back, attaches it and re-executes (E.1).
An abandoned one discards its own record, or the owner discards it in its slot (E.3). The ledger
keeps no attempt record, as in M5 (ADR-019 B.3): the operation's `ScopeRecord` carries the family's
ledger state (A.4, E.4), and its mandatory paths — a member's discard, the abandonment of an
operation — allocate nothing.

**B.5 Process identity across child and parent retry** (Companion §2.3–2.6; C-6-005, C-6-006). The
pid block is drawn at admission inside the parent attempt (ADR-018 F.2), so position *i*'s identity
belongs to the parent attempt's structured-invocation state and survives the member's re-executions;
pids are never reused, so the identities of a discarded admission never return (§2.6). The member's
`Process` object is allocated **in the parent attempt's chunks** — by the owner at admission, one
per position in an Array the scope record keeps (A.4, H.2), and taken by the materialisation instead
of allocated there: today's `give_process_object` puts it wherever the materialising worker
allocates, committed state when a driver runs it, and allocating it under the parent's label on a
driver's worker would open that label on a second worker (A.5) — so a member's discard never takes
it, its hash and any ID survive a re-execution (§2.6), the parent's rollback discards it with the
attempt's structured-invocation state (§2.3), and the abort-boundary recipient admits it across the
member's abort but refuses it across the parent's (§2.5; C-6-006), with no new rule. Re-execution
restores the member's entry state — its private lexical cells, dynamic bindings, process-local
storage and reflective state — from its own `EntryCheckpoint` (§2.4); attempt-local derived
cancellation follows E.4 and an external request E.5.

### C. Families and the TM (§16.3, §16.7.2–16.7.4, §16.7.13, §20.2; ADR-006 "Closed children")

**C.1 What a family shares.** §16.7.3 defines a member's entry state as E_i = S_k ⊕ P ⊕ A_0 ⊕ … ⊕
A_{i-1}: one external base view, the parent's preceding tentative state, and the accepted
contributions of earlier members. The family represents each term once, so that a member's view is a
chain of parts of which only its own redo buffer and the base change while it reads:

- **the base S_k** — the shared locations at the member's read version, under ADR-019 D's TL2
  (per-read validation, the sample-first extension);
- **the frozen parent view V_P** — the parent's redo buffer and read set, moved into the family at
  admission (`FrozenRedo`, `FrozenReads`) and given back when the operation ends (C.6). The parent
  is parked in the operation's join for its whole duration (ADR-018 E.5), so P cannot change; a
  parent that is itself a member contributes its own view chain behind V_P (H.6);
- **the delta D and the retained reads R_est** — the folded redo buffers and the read sets of the
  members established so far, under the family's delta lock, written only by the owner at an
  establishment and read only by the head (C.3);
- **the family's rv**, an `AtomicU64`, the read version a member starts from (C.4).

Owner-only storage needs no view: a member reaches its parent's owned storage only inside a
footprint its plan lends it, and a footprint lent exclusively has one member (or, under sequential
lending, one member at a time in logical order, H.5), so in-place writes under the undo log never
conflict between members and need no validation (§3.4.1: lent storage keeps its class; §20.13). A
read-only lent footprint is immutable while lent. Shared storage — `SharedStorage` cells, shared
regions' objects and region 0 — stays shared inside the family, including under a transaction-local
grant (I.3): every member write goes to the member's redo buffer and every read through the view.

**C.2 The family record** *(amended by ADR-021, slice A11.2: the slots striped over up to 32
leaf locks, the acceptor's role, the parked marks; the amendment at the end of this record)*
(`mt_process::family::TxFamily`, behind an `Arc`): the transaction's
`root`, the parent's label and process, the operation's `ScopeIdx`, the position count, the window
(J.2), the family `rv`, the frozen view, `Mutex<Delta { redo: RedoBuffer, reads: ReadSet }>` and
`Mutex<Slots>` (one `Slot` per position: `Unstarted`, `Running { mode }`,
`Complete(Box<Contribution>)`, `Reexecute(Box<Attempt>)`, `Established(MemberOutcome)`), and one
turn flag per position (J.3). The parent's record holds it in `Attempt.operation` while the
operation runs, each member's record in its `MemberLink`. Its lock is a leaf lock, never held across
a safepoint, an allocation or another lock (the scope's, the ledger's, the authority tables'), so it
cannot enter a wait cycle and a world stop never finds it held (D.6 of ADR-019, applied).

**C.3 The read order.** A member's shared read of location L answers, in this order:

1. its own redo buffer, layers included (B.2) — the read is not recorded (ADR-019 D.3 step 1), which
   is what §16.7.9 requires of a read its own preceding write explains (F-34.3-060);
2. **if it runs as the head**, the family's delta D — stable while it runs, because the owner writes
   D only when it establishes a position and the head's position is the next one;
3. the frozen parent view's redo P;
4. the parent's own chain, when the parent is a member (H.6);
5. the base at the member's rv (ADR-019 D.3), recorded in its read set `(location, version)`.

A **candidate** (M6b) skips step 2 — it runs under the implicit summary of every unestablished
predecessor "success, empty delta, all locations unchanged" (§16.7.5), fixed when it starts — and
records every read answered at steps 3–5 in its witness log as `(location, datum)` (D.3). This
replaces ADR-006's tagging of each base-sourced read with the highest established position at read
time, which would let one execution see an earlier member's delta for one read and not for the next:
two interpretations of one summary, which §16.7.5's stable interpretation forbids and which is
exactly the mixed view a zombie runs on. Here every execution sees one frontier: the frontier at its
start for a head, none for a candidate; a candidate that becomes the next position is promoted or
restarted (J.3), never switched silently.

**C.4 Read versions and extension.** Each member has its own `rv`, initialised from the family's at
its start; a base read with a version above it extends as ADR-019 D.3 does — sample `s` first, then
revalidate, then recheck, then `rv := s` — but revalidates every part of its view: its own read set,
the frozen parent read set R_P (and the chain's), and, for the head, the retained reads R_est. A
candidate's extension revalidates its own view only, so it keeps its new `rv` private; a head's
revalidates the whole family's retained reads and may raise the family's `rv` (`fetch_max`). A
failure in the member's own reads makes it re-execute (E.1); a failure in R_P, the chain or R_est
dooms the transaction (E.3): an established outcome or the parent's own execution has lost its
justification (§16.7.11).

**C.5 The family invariant and opacity.** The protocol keeps one invariant, which the model check
states and checks (C.8):

> **(I) Every retained read — R_P, the chain's and R_est — holds its recorded version at the sample
> point of the family's `rv`.**

It holds at admission (the parent's reads are valid at its `rv`, ADR-019 D.3) and is kept by three
rules: an establishment validates the member's base reads against the current orecs before appending
them (D.2, item 1); an establishment of a member whose `rv` exceeds the family's first raises the
family's `rv` by an extension over R_P ∪ R_est — sample, revalidate, recheck, the recheck being
D.2's item 1 over the member's base reads, which therefore runs after the sample — and dooms the
transaction if the revalidation fails (D.1, step 1); and only an extension that revalidated R_est
raises the family's `rv` (C.4). From (I) and ADR-019 D.3's argument follows **opacity in a family**:
a head's base reads at versions at most its `rv` hold their values at that sample point, D's entries
derive from reads that hold there too, and P from the parent's, so the head's observations are
explained by one state S_rv ⊕ P ⊕ D; a candidate's by S_rv' ⊕ P at its own `rv'`, which its
extensions keep consistent with R_P. A read that would break the explanation carries a version above
the reader's `rv` and extends, which revalidates, so no member executes on a view no serialization
explains (§16.3, §16.4, §24.4).

**C.6 Merge, fold, and joint validation at publication.** An established member's contribution joins
the family (D.4): its redo into D (newest wins, in logical order), its read set into R_est,
deduplicated by (orec, version) (F.6). When the operation ends (every position established, every
member settled), the owner **folds** the family into its record: it takes the frozen view back
(`Arc::try_unwrap`: every member's clone of the family went with its establishment or its
abandonment, so the owner's is the last), reads its chunk ranges again — the establishments'
relabels have bumped the stamp (A.5) —, and **applies D**: an entry for an object its record `owns`
(B.2: the parent's label, which every established member's chunks now carry, or an older label of
its layers) is written in place, undo-logged unless `owns_innermost` recognises the object, and
every other entry goes into its redo buffer, in logical order; R_P ∪ R_est join its read set
(growing with `try_reserve`, F.6), and its `rv` becomes the family's. The parent's later accesses to
an object its members wrote therefore take one path, ADR-019 J.7's in-place one, and read the
members' values (§16.3: "reads observe the attempt's logically preceding tentative writes"), and no
redo entry of the family can overwrite a later in-place write at the commit's write-back. D is not
applied in place at an establishment: until the fold no execution reaches those objects in place — a
member's `owns` matches its own labels only, and the parent is parked in the join —, and an in-place
write would hide the predecessor's value from a candidate's witness check, which compares against D
(D.2). A member's writes are thereby published only by the outer commit, never by an establishment
(§20.1: "cannot publish globally"; §20.3: "outcome publication is parent-local"). The outer commit
is ADR-019 D.5 unchanged: a writing commit validates every retained read — the parent's own, every
established member's, failed and cancelled members' witnesses (F.1) — at its linearization point,
which is §16.7.13's one joint witness, its "validation against the committed state immediately
preceding publication"; a read-only commit after a fold commits at its `rv` without validation,
which (I) makes sound: every retained read describes the state at that sample point. ADR-019 B.5's
step 1 is built here: the boundary settles the attempt's structured descendants before it commits —
there are none left once the join has delivered — and returns its transaction-local grants (I.6).

**C.7 Ordinary writers, other transactions, the commit clock.** Nothing a family writes is in place
in shared storage before the outer commit, so ordinary readers and other transactions see committed
values only (strong isolation, ADR-019 D.2). An ordinary write or another transaction's commit that
changes a location a family member read raises its version above every `rv` sampled before it
(ADR-019 D.3), so the family meets it at the reader's next extension, at the establishment that
validates the read (D.2), at a family extension, or at the outer commit — recovered by E.1 while the
reader is not yet established, by E.3 once it is. Another transaction's commit and the outer commit
order themselves by age at lock time (older wins, ADR-019 B.9). Members never commit, never lock an
orec and never tick: the commit clock stays one `GVC` ticked by writing commits (ADR-019 D.8,
decided by measurement), and a family extension samples it with `fetch_max` as any extension does. A
transaction meeting a family's transaction-local grant follows I.4.

**C.8 The model check** (the risk register's "model check of the family-coherent view before M6b";
D35, question 4). A model of the protocol of C and D — not of the interpreter — in `mt-conformance`,
over two or three members, two or three shared locations, the owner's acceptor, an ordinary writer
and an external transaction: member reads (own redo, D, P, base with per-read validation and the
sample-first extension), member writes, accesses to footprints that positions' grants exclude — with
their verdict entries, J.3's parking rule and D.2's item 3 —, completion, promotion (J.3),
establishment with its validation and merge, family extension, doom, the fold and the outer commit.
It checks in every reachable state: (I) above; (O) every member's observations so far are explained
by one state S_t ⊕ P ⊕ D_f for its frontier f; (E) no outcome is established unless its witness
holds against E_i (D.3) and its base reads are current; (S) every successful outer publication is
serializable at its linearization point with the ordinary writes and the other transaction; (V)
every established member's verdicts are those E_i gives at their evaluation points (D.3); and, as a
liveness property under weak fairness, (L) with finitely many external writes every operation
eventually establishes every position or dooms its transaction, the doom reaching the outermost
attempt's retry — the parent leaves the operation's join (E.3). The tool, decided (D35, question 4):
**`stateright`** (ADR-007's list of dev-dependencies, "model checking of protocols"), as
`crates/mt-conformance/tests/family_model.rs` — a bounded configuration in `cargo test` (so
`scripts/check.sh` runs it in seconds) and the full bound in the stage-6 gate's exit tests (R.6).
`loom` checks the real atomics of a small piece of code and would need the TM's locks rewritten over
`loom::sync`; a hand-written exhaustive search needs no dependency but rebuilds what `stateright`
provides (state hashing, breadth-first search, counterexample traces). The real implementation is
held to the model by `tx_families.rs` (R.4): at the tm level first, then with members, ordinary
writers and transactions on both executors, each member checking its view's invariant before it
completes.

**What the model leaves out.** The model is of the protocol over abstract locations. It has no
layers (B.2's two predicates, the shadowing redo, the quota marks), no owner-only storage and no
in-place path (ADR-019 J.7 and the fold's application of D, C.6), no heap labels (attachment, the
hand-in's detach, relabelling and its stamp; A.5, B.4), no grants beyond the family's exclusions
that (V) needs — no external grants, pending counts or age order (I.4–I.5) — and no nested families
(H.6), so it would not find a defect there. Those are held by targeted legs instead (R.4):
`NestedTransactionTest` for the layers, `TransactionalCollectionTest` for the in-place paths and
nested families, executor tests for the labels, and `tx_grants.rs` for the grants.

### D. Ordered establishment (§20.2, §12.5, §16.7.5–16.7.10)

**D.1 The acceptor loop runs in the owner.** *(Amended by ADR-021, slice A11.2: under the parallel
executor with no script a member's hand-in establishes its own and its successors' successes;
"Amendment (ADR-021: closed children at M4 parity, slice A11.2)" at the end of this record. The text
below is how the reference executor and a script run.)* "Parent-local" (ADR-006) is taken literally:
the operation's owner — the parent's process, parked in the operation's `StructuredJoin` frame
(ADR-018 E.5) — establishes its members' outcomes, one position at a time, in logical order:
enumeration order for a collection (§20.2, ADR-018 F.1's input snapshot), left-to-right postorder of
the fixed tree for a reduction (§12.5; the associative contract selects the leaf-order tree, ADR-018
F.6). The owner is the right place because establishment touches the parent's state and nobody else
may: it appends to the parent's undo log, relabels chunks into the parent's label, folds into D,
which only the owner writes, and records the aggregate entry and the derived decision in the
operation's scope record. A member completing — normally, by a crossing exception after its in-scope
unwinding and export (F.2), or by an accepted cancellation — arrives at `#childCompleted`, detaches
its labels from its worker (B.4), moves its record and its candidate outcome into its slot under the
family's lock, wakes the owner if its position is the frontier (checked under the same lock), and
parks on `WaitReason::Turn`. The owner's join step runs the loop each time it is stepped:

```text
while the frontier's slot is Complete:
    i := frontier; c := the contribution
    1. if c.rv > family.rv: family extension over R_P ∪ R_est (C.5); failure → doom (E.3)
    2. validate c (D.2): base reads current, witness against D (candidates), verdicts, code epoch
    3. valid   → establish (D.4): merge or discard; return c's grants (I.6); aggregate entry;
                 frontier += 1; derived decision (E.4); wake member i to settle;
                 request drivers for the positions now ready (K.4); #childEstablished
       invalid → discard c's contribution, keep its grants, slot := Reexecute(record);
                 wake member i to re-execute as the head (E.1); #childInvalidated
if the frontier's member is a running candidate: set its turn flag (J.3),
    and wake it if it waits for its turn at a nested admission or an access (J.3)
if every position is established and every member settled: fold (C.6), deliver (H.4)
else park on WaitReason::Scope, helping drivers of the operation first (K.3)
```

Establishment is one parent-local semantic event (§16.7.8): it does not commit the parent. Each
checkpoint is its step's last effect, so a hold leaves nothing undone and the join frame needs no
phase — `StructuredJoin { scope, accepts }` keeps none —: a released hold re-runs the join step,
whose loop reads the frontier and the slots afresh. Drivers are requested outside the family's lock
and the ledger's (`retire_driver`: the driver table's lock is never taken under a ledger lock).

**D.2 Validation.** A contribution is valid when:

1. **its base reads are current** — every entry of its read set still holds its recorded version
   (`ReadEntry::holds`); the check keeps (I) (C.5) and catches an ordinary write or a commit since
   the read, which would otherwise surface only at the outer commit;
2. **its witness holds against its actual entry state** (candidates only, D.3) — for every witness
   entry `(L, datum)`, D holds no value for L, or holds exactly `datum`;
3. **its verdict entries hold under its actual entry state** (D.3; D35, question 10) — none is
   decided by the grant of a position that precedes it, which E_i has returned, so that the verdict
   there would differ;
4. **its code epoch is the transaction's** — a code change dooms the transaction (E.3), as it dooms
   an attempt (ADR-019 B.10).

A head needs only 1 and 4, and 3 holds for it by construction: it read the actual entry state, D
included, met the authority E_i gives — its predecessors' grants had returned before it started —,
and nothing was established while it ran. A promoted candidate (J.3) is not such a head: the verdict
entries it recorded as a candidate are checked by item 3 at its establishment. They hold while J.3's
parking rule does; R.4's harness, which switches the rule off, depends on that check (found by
WS-T4.0's model, C.8).

**D.3 The witness W_i** (§16.7.6). §16.7.1 lets "a version check, dependency graph, verified
analysis, or another mechanism" establish a witness and lets an implementation "conservatively
invalidate execution when a witness might still exist"; ManyTalk's W_i is:

- **reads**: the base reads of its read set with their versions (ADR-019 D.3), and, for a candidate,
  the **datum** of every read answered by a view other than its own redo — `(location, datum)`,
  `datum` the slot's 64-bit word (an oop's bits or a byte or word object's unit), the datum ADR-019
  B.11 deferred to M6;
- **authority verdicts**: an entry per verdict its evaluation depends on (below);
- **the code epoch** at its start;
- **its outcome's material**: the validated result (F.4 of ADR-018: validated for the invoker at
  completion) or the encoded failure description (F.2).

Comparing datums by their exact word is §16.7.6's "observational agreement, not merely
application-defined `=`": identical words are observationally identical, and equal values held as
different oops compare unequal, a conservative invalidation.

**Authority verdicts** (D35, question 10, in the administrator's words: "A child's witness records
each authority verdict on which its evaluation depends. At establishment, validate those verdicts
against the authority that would apply at their corresponding evaluation points, starting from the
child's actual entry state. A differing verdict invalidates the candidate."). This replaces
ADR-006's authority-plan epoch and this record's earlier "no epoch". A **verdict entry** `(subject,
operation, verdict, decider)` records:

- the **subject**: a tag (the barrier's checks), a footprint (a plan's, an establishment's or a
  structural operation's), a `SharedStorage`, or an object's slots (the checks ADR-018 B.4 and
  ADR-019 J.6 decide per object);
- the **operation**: a read, a write, an establishment's kind, a lease or structural operation, or a
  boundary check's recipient;
- the **verdict**: admitted, or the fault the evaluation met — `OwnershipError`, `AccessSuspended`,
  `BorrowConflict`, a boundary refusal —, whether its domain handles it or not;
- the **decider**: the authority whose removal would change the verdict — *none* (a value, an
  immutable object, region 0), *own* (the member's home, leases and fresh storage, its own returns),
  the *parent's* (the parent's and the operation's storage and leases, which do not change while the
  operation runs), *position j* (a transaction-local grant held for position j of one of the
  transaction's operations, which precedes the member when j does in its family or j's family hangs
  under a position that does), or *external* (another process's ordinary grant, a registration, a
  region's state). Every verdict path decides the independent reasons first — the member's own
  authority, a read-only reference, an external grant (§4.16.6) — and a family grant only when
  nothing else refuses, so each verdict has one decider (A.3).

**Where entries are taken: at every check whose outcome the member's evaluation depends on**, where
the check is made — the barrier's slow path (`verdict_at`) on a miss, at a refill and for every
verdict it never caches (a write under a lease, a subdivision with live range grants, a shared
region a grant covers); every `SharedStorage` verdict (`shared_verdict`); a nested admission's plan
checks and establishments (`validate_borrows`, `validate_grants`); and the boundary checks — a store into lent storage (ADR-018 B.4 step 5), the result's validation (ADR-018
F.4), the export's recipient checks (F.2). A negative verdict is an entry like a positive one, and a
direct-mapped filter, as the read set's, drops a duplicate. The fast path records nothing, and that
is complete: the caches hold positive verdicts only (`AuthorityContext::admit`: "denials are never
admitted"), each recorded at its refill, and no family event between a refill and the establishment
can revoke one — an establishment only returns grants, and the one family event that newly excludes
a member, a sequential regrant, meets no cached verdict of another member: a member caches a
positive verdict only for storage it may access, and the storage a sequential plan lends is the
parent's or the operation's, which a member reaches only through a lease of its own — but shared
storage, whose verdicts are taken at each access (a `SharedStorage`) or flushed by the regrant's
round (a shared region, `flush_every_cache_in_round`; ADR-019 J.6). A member starts with empty
caches, and a re-execution empties them with the context it re-gives (E.1).

**Which entries can differ under E_i.** Only those whose decider is a position preceding the
member's: E_i has every predecessor established and its grants returned (I.6), so there the verdict
would be the one the grant's removal gives — another one, by the decider's definition. Every other
decider holds by construction: the member's own authority changes are the same from E_i; the
parent's and the operation's do not change while the operation runs; a later position's grant is
active from admission to its establishment, after the member's (§20.13.1: "the later child's grant
may already be active before the earlier child begins"); a boundary check compares the domains of
objects the member reaches, which no preceding establishment changes for it — conversion, transfer
and region creation are refused in a transaction (§16.6), and a predecessor's fresh storage is out
of a candidate's reach until its establishment —; and external authority is not part of the entry
state: it is "not ordinary snapshot data" (§16.7.2) and the authority then applicable (§20.13.3),
which no establishment of the family changes, so an external entry holds as recorded, a later
external grant or return belonging to the external history after the evaluation point. D.2's item 3
therefore needs no recomputation against the tables: an entry differs exactly when its decider
precedes the member. A head starts after its predecessors are established, so it can meet no such
grant and its entries hold by construction — every member in M6a, H.5's sequentially lent members,
H.6's nested admissions. In M6b a candidate that meets one parks for its turn before the verdict
reaches its evaluation (J.3), so it records none either: item 3 is the check that keeps that rule
honest, and the one a policy letting a candidate run on would answer to. Entries are checked once,
at the establishment, and do not join R_est: nothing after an establishment changes the authority
that applied at the established position's evaluation points. A layer of an outer attempt has no
predecessors (§20.14) and keeps none; a layer inside a member records into the member's log.

**No branch or dispatch log**, as ADR-006 argued: a member's private inputs are its own process's,
deterministic under ownership; every shared input is a recorded read; the dispatch it observes is
the code epoch's and the classes of objects it read; effects without a transactional variant are
refused (L). A read answered by its own redo is no witness entry (§16.7.9: "validation must not
incorrectly compare every read directly with the entry state").

**D.4 Candidate, established, published** (§16.7.8). A contribution in its slot is a **candidate
outcome**: success, failure or cancellation. Establishment requires §16.7.8's seven conditions, met
in this order: (1) every earlier position established — the loop's order; (2) the predecessor
assumptions discharged — D.2's witness and verdict checks, §16.7.7's relevant-execution validation
(an incorrect prediction about a location the member never read does not invalidate it); (3) the
witness valid against E_i — D.2; (4) cleanup and descendant settlement complete — the member's
in-scope unwinding ran before it completed, and a member's nested operations settle inside it (H.6);
(5) authority returned — the owner returns the member's grants (I.6) before it records the outcome;
(6) result validation or failure reconstruction complete in the correct domain — the result was
validated for the invoker at completion; a failure is delivered as its description (ADR-018 D.5's
aggregate, delivered by E.5's join through `build_failure`), a read-only identity object admissible
for repeated observation (§19.11.10) that the establishment relabels into the parent's attempt
(F.2), and the `StructuredFailure` that carries it is allocated in the parent's attempt at delivery
(H.4; §19.9); (7) the evidence retained — the member's reads join R_est in every outcome (F.1).
Establishment then:

- **success** merges: redo into D, reads into R_est (deduplicated, F.6), undo entries appended to
  the parent's undo log (replayed backwards, a parent rollback undoes the member's writes before the
  parent's earlier ones), `after_commit` blocks appended to the parent's (L.2), quota charges to the
  parent's, chunks relabelled (`commit_attempt(member label, Some(parent label))`), and the
  validated result written into its slot of the result Array, which the parent's attempt allocated
  at admission;
- **failure or cancellation** discards: the undo entries replayed, the chunks discarded, the quota
  refunded, the redo dropped, the reads kept as the failure witness; a failure's description, or its
  minimal record, enters the aggregate at the position (ADR-018 D.5), and the description's report
  label is relabelled into the parent's (F.2).

A **published outcome** is the operation's outcome delivered to the parent (H.4), and the parent's
own publication is the outer commit (C.6).

**D.5 Hypothetical summaries and their discharge** (§16.7.5, §16.7.7). The only summary is the
implicit one of C.3, for candidates: every unestablished predecessor succeeds with an empty delta.
It is fixed before any observation depends on it (prior recording: the member's mode is set at its
start), it has one interpretation for the whole execution (no read sees a later frontier), it
predicts no reference (reference safety), and it is discharged only by D.2's comparison with the
actual predecessors' contributions (no self-justification). Heads and layers need no summary
(§20.14: "its establishment therefore needs no hypothetical predecessor summary").

**D.6 Dependency closure** (§16.7.10). The parent retains, in R_P ∪ R_est and, after the fold, its
read set, every read of every established member — successful, failed or cancelled — so the closure
that justifies its surviving execution is retained: a later member's dependency on an earlier one's
contribution is a read answered by D, whose writer's reads are retained; a handler decision on a
failure depends on that failure's witness, retained; a derived cancellation depends on the failure
or cancellation that raised it, retained. Invalidating any of them is E.3's whole-transaction retry,
which discards every dependent at once, so no finer dependency graph is kept (§16.7.11: "retrying
the entire parent transaction is always a permitted conservative recovery strategy").

### E. Recovery (§16.5, §16.7.11–16.7.12, §20.6–20.8, §20.11.3)

**E.1 An invalid member that is not yet established: discard and re-execute** (§20.11.3, §16.7.11's
"re-execution from a valid checkpoint"). A candidate whose witness fails or one of whose verdict
entries differs (D.2; none does while J.3's parking rule holds), a head or candidate whose base read
went stale before its establishment, and a member whose own extension fails (C.4) are discarded —
their undo replayed, chunks discarded, quota refunded, redo, reads, witness and outcome dropped —
and re-executed **with the same `Process`** (B.5): a fresh record and label — the old record's open
layers go with it, their reservations and spares included (F.5) —, `rv` from the family, its entry
checkpoint restored, its `AuthorityContext` given the position's leases again as its materialisation
did (H.3), with empty caches — `EntryCheckpoint` does not hold the context's leases —, and its
callback re-entered from its `ChildBoundary`. Its grants are kept (I.6), so the re-execution runs under the same accepted plan. This is internal recovery, not failure followed by
recovery: no exception, no aggregate entry, no derived decision, no `ensure:` block of the discarded
execution runs (§16.5), and an invalid candidate's failure description is never delivered (§19.2). A
member re-executed after its predecessors are established runs as the head, which nothing can
invalidate but an external change; so each position is re-executed at most once for its
predecessors' sake.

**E.2 What a member does with its re-execution.** The owner hands the record back
(`Slot::Reexecute`), wakes the member and arrives at `#childInvalidated`; the member's
`ChildBoundary` (phase `Reexecute`) restores the entry state, begins the new record and re-activates
the callback; or, for a member that discovers its own invalidity (C.4, J.3), the member does the
same itself without the owner, as ADR-019 B.6's transition does for an attempt (frames above its
boundary dropped without cleanups).

**E.3 An established outcome invalidated: retry the whole outer attempt** (ADR-006 open question 2;
§16.7.11; D35, question 1). While a family lives, a failed family extension (C.4; D.1, step 1), a
stale read of the parent's own (R_P), a code change (D.2, item 4), a sequential regrant of one of
its operations that meets an older transaction's registration (I.5), and a member that would wait —
on another transaction's transaction-local grant (I.4) or, through `awaitAt:`, on an ordinary grant
(ADR-019 I.3) — all **doom** the transaction: the detector sets `TxRoot.doomed` — and, when it met a
wait, the root's `wait`, first writer wins (A.2) — and arrives at `#familyDoomed`. (After the fold
no family lives, and the outer commit's failed validation retries the attempt as in M5.) Every
member polls the flag at its safepoints — one load, `InAttempt` only, at the places that compare the
code epoch (ADR-019 B.10) — and, finding it set, drops its frames above its boundary without
cleanups, discards its own contribution, returns nothing (its grants return with the operation) and
settles abandoned; parked members are woken to do so, and a contribution already in its slot is
discarded there by the owner; unstarted positions settle without running. The owner, once every
member has settled, returns the operation's grants (I.6), releases the scope record and retries its
own attempt, performing the root's `wait` at its retry point (ADR-019 B.6, F.3's retry wait) — or,
when it is itself a member, abandons as its members did, so the outermost attempt retries and waits.
Internal invalidation is no exception and runs no `ensure:` block; settlement and authority return
still happen (§16.7.11). **Decided (D35, question 1): this is M6's only recovery of an established
outcome**, the answer to ADR-006's question 2. Partial recovery of established outcomes — keeping
the unaffected prefix after "evidence that it remains valid" (§16.7.11) — needs a dependency graph
per read and a checkpoint per position; whole-transaction retry is always permitted (§16.7.11,
§20.6) and leaves M8's finer recovery open. §20.14's permission to retry only an `atomicNested:`
child when "the retry is indistinguishable from it" is not used either (G.6).

*As built in M6a (WS-F4.1, departure 1 of its notes):* there is no poll at the places that compare
the code epoch, which cost M5's attempts 1.5 to 2 %. Only the deepest running member executes, and
it detects a doom itself; the others meet it under the family's slot lock at their hand-in, wake,
re-execution or materialisation. M6b's candidates run beside each other and need the poll
(WS-F4.2).

**E.4 Derived cancellation is ledger state** (§16.7.12, §20.7). An established failure or
cancellation of position *i* — never a candidate's (§20.5, §16.7.12's last line) — records
`ScopeRecord.derived = Some(DerivedCancel { epoch: the parent's attempt id, cause: i })` and sets
the operation's cancellation word, after the establishment's last step; the members still running
accept it at their next cancellation point and unstarted positions settle cancelled without running
(ADR-018 E.4). A member that has already **completed** is finished: its contribution is validated
and established with its own outcome — §20.7 cancels "unfinished siblings", and "already accepted
successful children are not retroactively cancelled" —, which is one of §20.12.4's
schedule-dependent memberships (F-34.3-139). The decision lives in the operation's scope record,
which belongs to the parent attempt's structured-invocation state (Companion §2.3): a retry of the
parent discards the operation, its record and its derived decision with it, and the retried
operation starts with a fresh record and a clean word (F-34.3-065). `ChildRecord.derived_cancel`
goes (A.4): forks, its only users, stay forbidden in transactions (H.7), and a derived decision is
the operation's, not one fork's.

**E.5 External requests persist, and are delivered once** (§16.7.2, §16.7.12, §8.9, §20.10's last
paragraph). A cancellation request recorded against the transaction's process is not snapshot data
and survives every retry (ADR-019 B.6). A join that accepts its owner's request as C consumes it, as
M4's does (`Cancellation::accept_in_join`; ADR-018 E.5), and notes the acceptance in the attempt
record (`Attempt.accepted_request`, tentative state of the attempt). Only a commit, or the
cancellation itself leaving the transaction through §8.7, drops the note: the delivery has then
happened — as C incorporated into F and handled, which §8.9 does not deliver "a second time merely
because the resulting failure is handled", or as the abort that is the cancellation's own outcome.
Every other rollback re-arms the request: a retry — a doom or a failed commit —, whose retry point
then delivers it (ADR-019 B.6 step 3), and an abort by an exception — another one after F with C was
handled, or the failure itself escaping —, after which the request reaches the process at its next
cancellation point outside the transaction: the discarded attempt's tentative delivery delivered
nothing, and the exported failure carries no persistent request (§16.7.12, §20.10). A member's
re-execution clears its own acceptance of the operation's sticky word (`Cancellation.accepted`), so
the re-executed callback meets the word again. A member has no request word of its own (ADR-018
E.4), so nothing external can be lost with a member's discard. `TransactionalCollectionTest` checks
three legs: F with C handled and committed, with no second cancellation; an acceptance re-armed by a
forced retry; and F with C handled, then an abort by another exception, the request delivered after
it (R.4).

*Amended 2026-12-24 (slice NF1): a step of the join that ends at a hold.* The join takes several steps,
and a script can hold the owner between them. What the join delivers is therefore read from the
process, whose transfer began with the acceptance (`Cancellation::is_under_way`), and not from the
step that accepted: once the scope had settled, that step alone knew.

*Amended 2026-12-23 (slice WS-CX): a cancellation accepted in the attempt whose place a failure
took* (§8.7; ADR-003's amendment of the slice). Its cleanup failed, and the exception reached a
layer's boundary or the attempt's own. Until then nothing in the attempt recorded the cancellation,
so a retry erased it, against §17.3 ("Retry does not erase independently delivered cancellation").
The unwinder now notes that exception in `Attempt.replaced_by` as it hands it to the boundary,
before the export, which may itself ask for a retry; a layer's crossing puts its reconstruction in
its place. While that failure leaves, it stands for the cancellation, and nothing is re-armed:
handled outside the transaction, it ends the matter (§8.9), as a commit does after it was handled
inside. Whatever else discards the attempt makes the note the acceptance above
(`Attempt::keep_replaced_request`), and the rollback re-arms it once: a retry — a conflict later in
the attempt, or in the export of that very failure —, whose retry point delivers it, and an abort by
another exception or a witness exhaustion (F.6), after which it is delivered outside the
transaction, as one that a join accepted. The note carries the number of layers open where it was
made, fewer once one has merged (`Attempt.replaced_layers`): a layer that another failure discards
ends the note only where the noted failure dies with it, so that a layer's failure handled in a
cleanup or a handler of the noted one, which is still leaving, changes nothing. Where a cleanup that
the noted failure itself runs fails (`[ a layer ] ensure: [ 1 / 0 ]`), that other exception aborts
the transaction, and the cancellation is delivered after it; without the layer the cancellation's
mark is still on the stack there, and the second failure takes its place as the first had. A
cancellation accepted outside the attempt is no part of this. `CleanupCancellationTest` has each
case. A task scope cannot stand in an attempt (§10.6), and a collection's join notes its acceptance
itself, as above.

*Amended 2026-12-24 (slice NF1): the notes are gone; `Attempt.cancelling` stands in their place*
(§8.9; ADR-003's amendment of the slice). The Foundation of 2026-12-24 says of an acceptance that no
selected outcome undoes it: a join that accepts its owner's request begins the owner's transfer, and a
failure that is selected takes the cancelled outcome's place. So nothing is consumed that would have
to be delivered later, and no handler can end the matter in the attempt. `accepted_request`,
`replaced_by`, `replaced_layers` and `Cancellation::rearm_request` are removed. The attempt notes that
the transfer began in it; a retry, whatever asks for it, then discards the attempt and goes on with
the cancellation below the boundary (§17.3), and an abort by a failure, a witness exhaustion included,
delivers that failure below it as the outcome of the same transfer. `TransactionalCollectionTest` has
two legs now: F with C ends the owner, and a conflict in the cleanup on the way discards F and not C.
The third, a request delivered after an abort, has no case any more.

**E.6 Parent recovery after mixed outcomes** (§20.8, §20.10; F-34.3-004). Every member settles
before the outcome is delivered (D.1's last line); a failure (F, with or without C) is delivered in
the parent's valid transactional execution as the operation's non-resumable aggregate (H.4), whose
handler may recover and commit the successful members' merged contributions, its recovery writes and
its later work, while failed and cancelled members' mutations stay absent (they were discarded at
their establishment). Should the failure escape the parent, the parent aborts all of it and exports
again (ADR-019 L). A parent handler's decisions depend on the failures it read, retained (D.6), so a
later invalidation of one of them retries the whole transaction (E.3; F-34.3-062).

### F. Failure (§16.7.9, §18.2, §19, §20.4–20.6, §20.11–20.12, §27.6)

**F.1 Candidate failures and their dependencies** (§20.5, §20.6). A member's exception that no
handler inside it accepts is intercepted at its `ChildBoundary` under ADR-019 L.1's rule — a
`Warning` or `Notification` stays inside unless a handler forwards it, every other exception crosses
—; the member unwinds in scope (its cleanups tentative, inside its attempt), encodes the failure in
its own view (F.2) and hands it in as a **candidate failure**: no aggregate entry, no parent
handler, no derived decision, no omitted invocation and no application-visible event until D
establishes it (§20.5; §20.11.1's six "must not"s; F-34.3-064, F-34.3-138). Established, it
contributes no state (§20.4: "no validated prefix of the failed child is retained merely because it
preceded the signal" — the whole undo segment is replayed, the whole redo layer dropped, its
allocations and the contributions its own nested operations merged discarded with its chunks) and
keeps its witness: its reads join R_est (D.6) and are validated again by every later family
extension and by the outer commit (F-34.3-061, F-34.3-066), while the writes that explained a read
of its own stay out of the comparison (§16.7.9's `scratch`; F-34.3-060).

**F.2 Encode, then discard; reconstruction in the parent's domain.** The export reads in the
member's view (ADR-019 L.3, as WS-X1.2 built it: "a closed child's export reads in the child's view
the same way, its `Process.attempt` being the child's"), so the encoder's reads of shared locations
join the member's read set and witness and are validated with them at establishment — the witness
validation ADR-019 L.3 left to M6 precedes every use of the description. The recipient is
`Recipient::AbortBoundary { attempt: member label, receiving: the invoker's domain }`: a reference
into the member's own chunks — a delegated allocation under its lease included — is refused (§19.5,
§4.21.10; F-34.3-103), an allocation of the parent attempt survives with its identity (§19.4; the
member's `Process` object among them, C-6-006), and a reference-free value is copied out (ADR-016
§2). The description is allocated under a **report label** of the member's
(`AllocationClass::Reporting`): a fresh label opened above the member's on its own worker for the
encoding and closed after it (A.5), whose chunks travel with the contribution. A
`FailureDescription` is a read-only identity object (`IdentityObject`, tag `VALUE`; §19.11.10), not
an identity-free value, and after a child abort the identity objects of its reconstruction belong to
the parent transaction (§19.9): the establishment of the failure relabels the report label into the
parent's (`commit_attempt(report, Some(parent label))`), so a parent retry discards the description
with the rest of the attempt's structured-invocation state, while an invalid candidate's or an
abandoned member's report label is discarded with its contribution. The member's own label, which
the discard takes, never holds it, and the establishment allocates nothing for it. The discard
follows the encoding (§18.2 steps 4–5), and the "reconstruction" of a member's failure is the
aggregate's delivery in the parent's attempt (D.4 condition 6). *Amended (Foundation 0.10.0,
2026-12-24): what the failed operation retained of its own children goes with it, see the last
amendment.* A layer's failure is reconstructed
as an exception, typed or a `TransactionFailure` (ADR-019 L.4), in the enclosing attempt (G.4).

**F.3 Cancellation of members** (§8.7, §20.7). A member accepting a cancellation runs its in-scope
cleanups tentatively and hands in a candidate cancellation; its contribution — the cleanups' changes
included — is discarded at its establishment, and an exception escaping one of its cleanups makes it
a candidate failure under F.1 (§20.7's last two paragraphs; ADR-019 B.7's rule at the child
boundary).

**F.4 The stale-candidate failure** (§20.11; R-20.11-01, F-34.3-003, F-34.3-064, E-33.6-24). With C0
held, C1 runs as a candidate under the implicit summary of C.3 — §20.11.1's recorded summary
"predicted outcome success, predicted delta empty, frame: all locations unchanged" —, reads
`condition` from P or the base (`false`, a witness entry), signals `ConditionFailure`, unwinds
tentatively and hands in a candidate failure. C0 then succeeds, writing `condition := true`, and is
established: D holds `true`. C1's witness entry `(condition, false)` meets D's `true` (D.2), so C1
is discarded — no aggregate entry, no handler, no derived decision, no cancellation of C2 (§20.11.2)
— and re-executed as the head; it reads `true` from D and succeeds; C2 remains required (§20.11.3).
If C0 instead succeeds without writing `condition`, the witness holds, C1's failure is established
after its discard, its reads stay retained, and a later change of `condition` before the outer
commit dooms the transaction (§20.11.4, E.3). The summary is never replaced after the fact, no old
version is selected for one read, and the signal's physical occurrence establishes nothing
(§20.11.2's "must not"s), by construction.

**F.5 Nested abort boundaries and their reservations** (ADR-019 L.7; WS-X1.2's open item). Each
layer reserves its own receiving-domain `TransactionFailure` at its entry, after the fault hook
`(BeforeCompoundAcceptance, Reporting, NestedEntry)`, with `Interpreter::runtime_tag`'s tag, **in
the enclosing layer's chunks** — the domain its reconstruction lands in (§19.9: "after a child
abort, they belong to the parent transaction"), so a deeper layer's abort cannot hand the
reservation out of a scope that is itself discarded later; an entry that cannot reserve signals
`ResourceExhausted` before any effect. Each reservation **stays in its `Layer`** (`Layer.reserved`),
and its boundary passes it to `deliver_reserved` explicitly (`TxHooks::reconstruct` takes the
reservation it spends, A.6); `Process.reserved_failure` is only ever the outer boundary's, allocated
outside any attempt (ADR-019 B.4 step 1). A rollback that drops open layers without running their
exits — ADR-019 B.6's internal retry, B.7's fatal end, a member's discard, re-execution or doom
(E.1–E.3) — therefore restores nothing: the layers go with the record, their reservations and spares
with them, all in chunks that the same rollback discards, so no root keeps one, and the outer
boundary, which takes no new reservation at a retry, still holds its own. A member has no outer
reservation (below), and a recycled member process starts with none (`Process::rearm`). A swap
through the process's slot was rejected: every path that drops layers would have to undo it, and one
missed path leaves a discarded object as a root. An unspent reservation is kept as the spare of the
layer that enclosed it (`Layer.spare`, or `Attempt.nested_spare` for an outermost layer) and reused
by that layer's next nested entry; it goes with that layer, so a reservation always lies in its
enclosing layer's chunks, and the steady state allocates nothing. The outer boundary keeps
`Process.reserved_failure` (ADR-019 L.7 unchanged). **A reservation is armed only when it is
delivered**: `export` computes the tag and the origin into its `Export` value instead of writing
them into the reservation; `reconstruct` pins them with the description across its allocations, and
`descriptive` takes the origin from the `Export` rather than reading it back from the reservation,
as `export.rs` does today; `deliver_reserved` writes `TAG`, `MESSAGE_TEXT`, `ORIGIN`, `REASON` and
`MINIMAL` together, allocation-free, so an export that retries leaves nothing stale behind it — the
fix of WS-X1.2's armed reservation, at the outer boundary as at the nested ones. A member's own
export under exhaustion yields its minimal record (ADR-018 D.4 row 3, "the transactional half" now
built) and needs no reservation of its own: the member's failure is delivered as an aggregate entry,
whose fallback is the operation's preallocated minimal failure (row 7).

**F.6 Children under exhaustion** (§27.6.6–27.6.7, §27.6.10 rows 2, 3 and 7; F-34.3-184,
X-27.6.10-03; ADR-019 L.8). A member whose encoding or whose description's allocation fails settles
with its minimal record at its establishment: rollback and settlement complete, no rejected
reference is kept, and the operation's outcome stays a failure. A position the runtime cannot start
(`(AfterChildAcceptance, Application, CollectionInvoke)`, ADR-018 D.4 row 2) is an operation-level
failure as in M4 — the unstarted positions settle cancelled without running — and is delivered in
the parent's valid transactional execution (Companion §4.6), and §27.6.7's "physical inability to
execute is not permission to publish an out-of-order candidate outcome" holds because only the
acceptor establishes, in order. A reporting limit never drops a witness: the reads of a failed
member are kept whatever the aggregate retains (§27.6.6's last paragraph); a witness lives in the
runtime's own vectors, not in the managed heap that reporting draws on, so no reporting exhaustion
can force the runtime to choose between a witness and an outcome; an aggregate that cannot be built
keeps failure over cancellation and child failures apart from operation-level ones (ADR-018 D.4 row
7; Companion §4.7). A layer's export or reconstruction under exhaustion delivers its reservation
(F.5). Conformance: the legs of R.3.

**Witness limits** (§27.6.6: "If witness resources are insufficient, the runtime must recover,
constrain execution, or establish a valid resource failure through the appropriate execution
domain"). Every read set and witness vector of an attempt grows with `try_reserve` —
`ReadSet::record` and every append, the fold's included — so no failed growth aborts the VM, and a
family's vectors are bounded too: R_est, deduplicated by (orec, version) as reads join it (C.6), and
each member's own read set — deduplicated alike since slice WS-K71, so the bound counts distinct
reads, never re-reads — hold at most `RETAINED_READS` entries (2^20), a member's witness log — a
candidate's datums and every member's verdict entries — at most `WITNESS_ENTRIES` (2^16; stream
default 16). Passing a bound or failing a growth is a **witness exhaustion**, recovered where it
happens:

- in a candidate's witness log: the candidate stops recording and waits for its turn, where it is
  discarded and re-executed as the head, which keeps no datums — constraining execution; a head past
  the bound records no more verdict entries, which hold for it by construction (D.3), so none is a
  dependency a later check could need (§27.6.6);
- in a member's read set, its layers' and its nested folds' included, or in R_est at an
  establishment: the member stops, discards its contribution and hands in an exhaustion in place of
  an outcome; at its turn the owner returns its grants, cancels the operation's unfinished positions
  and ends the operation with an operation-level `ResourceExhausted` failure, delivered in the
  parent's valid transactional execution as ADR-018 D.4 row 2's is — nothing depends on the
  discarded contribution (D.6), so the parent's execution stays justified and no unjustified failure
  or recovery effect is retained;
- in an outer attempt's read set, its layers' included, at a fold or at one of its own reads: the
  attempt aborts without retrying, since a retry would meet the same bound, and its boundary
  delivers its reservation as a minimal `ResourceExhausted` failure outside the transaction (ADR-019
  L.7, §27.6.4), so nothing it did is published.

**F.7 Response latency** (§20.12). What the runtime promises: a member's failure is detected when it
completes (provisional detection), established when every earlier position has been established and
its witness holds (outcome establishment), and responded to by the derived decision right after
(structured response) — §20.12.1's three events, which the diagnostics tell apart (N.1: a slot
`complete` with a candidate failure, then `#childEstablished`, then the cancellation). The owner
establishes as soon as the frontier's member completes; ahead execution (M6b) lets later members'
work overlap the frontier's. What it does not promise: any bound on failure-response latency
(§20.12.3); an early failure-derived cancellation of an earlier, long-running member (§20.12.2); a
deterministic set of failures — a schedule decides which later members complete before a derived
decision reaches them (§20.12.4; E.4; F-34.3-139, E-33.6-25). The corpus says so where it recommends
transaction-compatible collections (WS-C7: `Collection`'s class comment, example 24's narrative;
§20.12.3's last sentence).

### G. `atomicNested:` (D24, §18.1, §20.1, §20.14; F-34.3-219 to F-34.3-223)

**G.1 The form.** Standard Smalltalk first (D6): §20.14's `atomicNested: [ … ]` has no receiver,
which standard syntax requires, so ManyTalk sends it to the class that receives `atomic:` (a corpus
choice, decided: D35, question 2), and nothing desugars:

```smalltalk
Transaction atomic: [
    ledger debit: amount.
    [ Transaction atomicNested: [
        audit record: amount.
        audit validate ] ]
        on: AuditFailure
        do: [ :failure | ledger noteUnaudited: amount ] ].
```

`Transaction class >> atomicNested: aBlock` answers `self privateAtomicNested: aBlock` (primitive
`atomicNestedRun`). Alternatives: `[ … ] atomicNested`, a block receiver; `Transaction nested: [ …
]`, a shorter selector that hides §20.14's name. The class keeps one receiver for both transaction
entries.

**G.2 Entry.** Outside a transaction `atomicNestedRun` performs `atomicRun`'s entry (ADR-019 B.4),
so `atomicNested:` behaves as `atomic:` in every respect, retries and aborts included (§20.14;
F-34.3-223). Inside one: it reserves the layer's failure (F.5), pushes the layer (B.2) and a
`NestedBoundary { Body }` frame over its receiver and argument, arrives at `#nestedEntered` (a hold
parks before the block, nothing locked), and activates the block above the frame. The mode does not
change: the block runs in `InAttempt`, in the invoking process, with its dynamic bindings,
process-local state and handlers (§20.14's second paragraph). A flattened `atomic:` inside a layer
evaluates in place (ADR-019 B.2), and an `atomicNested:` inside a layer pushes a deeper one.

**G.3 Success.** *Since slice NF1 (2026-12-24, ADR-019's amendment) `return:`, `retry`, `retryUsing:` and
`resume:` of an exception handled below discard the layer and go on outward, as a cancellation does
(§18.5).* The block's normal return, a valid non-local return out of it, or any transfer
whose target lies below the frame — `return:`, `retry`, `retryUsing:`, `resume:` of an exception
handled below — reaches the frame through the unwinder's stop at the innermost boundary (ADR-019
B.5); the frame merges the layer (B.2), arrives at `#nestedMerged` (after the merge, so a hold
resumes after it), and completes the transfer. Nothing is published: the merged writes are the
enclosing attempt's tentative state until the outer commit, and an outer abort discards them
(F-34.3-221).

**G.4 Failure.** An exception that no handler inside the block accepts is intercepted at the frame
by ADR-019 L.1's rule (a `Warning` or `Notification` stays inside unless forwarded) and arrives at
`#atomicAbortIntercepted` (its occurrence tells boundaries apart); in-scope unwinding completes
inside the layer; the export encodes in the attempt's view with `Recipient::AbortBoundary { attempt:
layer label, receiving }` — a reference into the layer's chunks, or into a deeper layer merged into
it, is refused —; the layer is discarded (B.2), its reads kept; the frame arrives at
`#nestedRolledBack`, pops, and the hook `TxHooks::reconstruct` builds the fresh exception **in the
enclosing layer** — the worker's current allocation frame, not outside the attempt as at the outer
boundary —, where it belongs (§19.9), marked non-resumable with ADR-019 L.5's boundary kind; it is
signalled at the `atomicNested:` send, so handler selection starts in the enclosing attempt, whose
handlers may recover and commit (§20.8; F-34.3-219), and resuming it signals
`TransactionBoundaryError` (§18.3; F-34.3-222). Under exhaustion the layer's reservation is
delivered (F.5). A flattened `atomic:` in the same place keeps the exception's identity and
resumability and the handled block's earlier writes (§18.1; F-34.3-220).

**G.5 Cancellation.** Cancellation delivered within the block unwinds as ADR-019 B.7 says; at the
`NestedBoundary` the layer is discarded — its cancellation cleanups' changes included (§20.7) — and
the cancellation continues outward through the enclosing transaction (§8.7): the child boundary does
not stop it. An exception escaping a cleanup there crosses as the layer's failure (G.4).

**G.6 Invalidation and effects.** A read of the layer that cannot be made consistent, a failed outer
commit or a code change retries the whole outer attempt (ADR-019 B.6), discarding every layer with
the record — §20.14's "at least by retrying the entire outer attempt"; its optional child-only retry
is not used (E.3). The layer runs under the enclosing attempt's effect gate (§16.6; L.1) and
registers `afterCommit:` blocks into the layer's portion (L.2).

**G.7 Cost and placement.** A layer costs a checkpoint copy, a label — a frame pushed and popped, a
first chunk of `NESTED_CHUNK_WORDS` once it allocates, and a relabel or a discard over its own chunk
list (A.5) — and a reservation lookup at entry and a fold at merge, and no process switch, no family
and no acceptor: §20.14's child "does not create a logical process". Q.1 measures it.

### H. Transaction-compatible structured operations (§20.1, §20.10, §4.16.5, §4.21.10, §4.22.9, §4.23.8, §10.6, §11.9.6, §12.5; ADR-019 G lifted)

**H.1 What becomes transaction-compatible.** Inside an attempt, `parallelCollect:`, `parallelDo:`,
`parallelReduceFixed:initial:` and `parallelReduce:initial:`, each with or without one `under:` plan
(ADR-013), run as families: `collectionRun` and `reductionRun` gain their `fun_in_attempt` arm and
become `Transactional` (ADR-019 H.1's class `Staged` keeps `leaseTemporaryFootprints` until WS-A10.2
and is then unused), `admit_operation`'s own check of `process.txn` goes for these kinds, and
`callbackLeaseGranted` — a member's acceptance of its sequential grant at its start — becomes
`Transactional` for members (it stays refused anywhere else inside an attempt). Outside a
transaction nothing changes: an operation admitted by a process that is in no attempt is M4's.

**H.2 Admission inside an attempt** (`admit_positions`'s transactional branch; ADR-018 B.3, D.2,
F.2). One compound acceptance, as M4's, with these differences:

- the plan's requests become **transaction-local grants** of the transaction's age, held by their
  invocations (`Holder::Invocation(scope, i)`, ADR-018 B.2; `Holder::Attempt` stays the harness's),
  installed by `plans::install_requests` — inside a quiescence round that advances the shared epoch
  and flushes every cache for a shared region's grants, as M4's already is (I.7);
- the members' allocation leases exclude transaction-locally too: the explicit ones the plan
  requests, and the default ones (ADR-018 A9), which keep no lease record but a fresh subdivision in
  the authority tables (H.5);
- the input snapshot, the result Array, the operation's preallocated minimal failure and the
  members' `Process` objects — one per position, in an Array the scope record keeps — are allocated
  in the parent attempt's chunks by the owner before the compound acceptance (B.5), so the parent's
  rollback discards them and an allocation failure establishes nothing (ADR-018 D.4 row 1);
- the family is created (C.2) with the parent's redo and read set frozen into it and the family `rv`
  set to the parent's; the parent's record holds it in `Attempt.operation`, and creates the
  transaction's `TxRoot` if this is its first family;
- the scope record is `transactional`; the operation keeps its own cancellation point before
  admission, so empty input answers `#()`, the receiver or `initial` with no family, as M4 does;
- the ledger reserves what M4 reserves for an operation — one scope record, its lease records, no
  child record (members are compact positions, ADR-018 F.3) — after the same fault hooks, so an
  admission refused for want of capacity establishes nothing (ADR-018 D.2, D.4 row 1);
- `#collectionBeforeAdmission` and `#collectionAdmitted` stay where they are (ADR-018 I).

**H.3 Members' lifecycle.** A driver materialises a ready position (K.4) as M4's `try_materialise`
does — pid `base + i`, the position's preallocated `Process` object (B.5), the operation's context,
the position's leases in its `AuthorityContext` with `family` set to the transaction's age (I.1) —
and then pushes the `ChildBoundary`, begins the member's record (B.3) in the mode C.3 gives it, and
starts the corpus entry. The member runs its callback, completes (D.1), waits for its turn, and is
established, re-executed (E.1) or abandoned (E.3). Its settlement is ADR-018 D.3's minus what its
establishment already did: its leases are returned and its outcome recorded by the owner, so the
member's settlement hands back its tag credit, decrements the operation's unsettled count — waking
the owner at zero — and retires. It never takes `settle_succeeded`'s lock-free path (ADR-018's notes
of WS-A7.3), whose compare-and-swap from `Running` assumes that no other step changes a running
position: here the owner moves a position through `complete` and `reexecuting` to its established
state under the ledger's lock.

**H.4 Outcome delivery inside a transaction** (§20.10, §8.9, §10.6, §11.6, §12.7, §11.9.6). After
every member settled, the owner folds the family (C.6) and delivers through M4's
`deliver_structured`, in the parent's valid transactional execution: success answers the complete
result (the Array the establishments filled, the receiver, the root); failure signals the
non-resumable aggregate (`CollectionFailure`, `ReductionFailure`), allocated in the parent's
attempt, which a handler may recover from (§20.8, E.6); cancellation only delivers outcome-mediated
cancellation through §8.7, so the parent transaction's tentative contributions are discarded through
its cancellation path — never a partial result (§20.10's second paragraph); failure with
cancellation delivers the failure with the cancellation retained (§8.9). The aggregate orders
entries by position — enumeration order, or left-to-right postorder for a reduction — and keeps the
earliest K (ADR-018 D.5), so the order is stable while membership varies (§20.12.4; F-34.3-139).
Repeated delivery reuses ADR-018 D.5's rule.

**H.5 Allocation leases and temporary footprints inside transactions** (§4.21.10, §4.22.9, §4.23.8;
F-34.3-102, 103, 105, 135, 168, 169; E-33.6-04, E-33.6-15). Members allocate under their default or
explicit allocation leases into their own chunks; their fresh storage stays in the destination's
domain as M4 has it, and only the label decides survival: an established success relabels the chunks
into the parent's, so the allocations and the references a member installed in lent storage survive
with the outer commit; an established failure or cancellation discards them — its undo replay
removes the installed references, its chunks take the objects (F-34.3-102) —, and so does every
enclosing discard: "descendant successes merged into a subsequently aborted child are also
discarded" (§4.22.9; F-34.3-168), "parent retry discards the corresponding tentative allocation
graph" (F-34.3-169). The allocation lease is transaction-local: an external operation that only its
fresh storage excludes — a shared region's manager lending the whole region, say — is coordinated
(I.4; F-34.3-105); its quota charges move with the member's contribution (ADR-019 C.6).
Fresh-storage grants return before establishment (§4.21.10; I.6). `leaseTemporaryFootprints` becomes
`Transactional` inside an attempt over an allocation lease of the current transaction — a member's
explicit or default lease — and only there, as part of the collection authority setup to which
§4.23.8 confines it ("available only as part of transaction-compatible collection authority setup"):
a member creates temporary footprints over its fresh allocations, to lend them to its nested
members, as attempt-local runtime bookkeeping, invalidated at its lease's return (ADR-018 C.7, as
built) and at the discard of the attempt or layer that created them (F-34.3-135); over an ordinary
lease, held from outside the transaction, it signals `TransactionEffectError` before effect (D35,
question 8). Sequential lending in a transaction grants the footprint to position *i* + 1 only once
position *i* is established and its grant returned (§4.16.5's sixth rule): a sequentially lent
member therefore always runs as the head, and its verdicts over the lent footprint hold by
construction (D.3). The recursive pattern of §4.22.11 runs inside a transaction unchanged: each
level's callbacks are members of their invoker's family (H.6), and a failure anywhere discards that
subtree's allocation graph (E-33.6-15).

**H.6 Nested operations** (F-34.3-194; §4.22.9, §4.22.11). A member may admit a
transaction-compatible operation of its own: it becomes the parent of a nested family whose frozen
view is its own redo and read set, with its own view chain behind (C.1, C.3). A nested family's
members inherit the transaction's `root` and age; a doom anywhere stops every level (E.3); a nested
operation settles inside its member before the member completes (D.4 condition 4), and its fold puts
its members' merged state and retained reads into the member's record, from where they reach the
outer family when the member is established. A candidate (M6b) does not admit a nested operation
ahead of its turn: it parks on `WaitReason::Turn` until it is the frontier and is promoted (J.3), so
nested families always hang under heads and never need a witness of their own about the outer
family, and a nested plan's checks and establishments are a head's, holding by construction (D.3).

**H.7 What stays refused** (§16.6), with `TransactionEffectError` before effect, whatever the state:

| Operation | Why |
|---|---|
| `TaskScope run:`, `fork:`, `forkAll:`, `join`, scoped results | §10.6: no general task scopes in `atomic:`; an extension would have to define ordering, joins, cycles, rollback scopes and visibility |
| `parallelCollectTransfer:`, empty input included | §11.9.6: region construction, escrow publication and handoff are no closed-child merge; refused in `collectionRun`'s arm for kind `#collectTransfer` before its empty-input path, and the message names §11.9.6, not a stage |
| futures, tasks, `Generator`, `Task execute:` and every wait on them, completed ones included | §16.6: independent spawning and external waits (F-34.3-111) |
| task cancellation and priority, cancellation capabilities | §16.6: cancellation of external activities, process control |
| actor spawn, send, request, close | §16.6: actor publication; a one-way send only through `afterCommit:` (ADR-019 H.4) |
| transfer units, receivers, results, claims, abandonment; region creation; registration changes; shared-storage and shared-region creation; an explicit return of an ordinary lease | §16.6's forbidden classifications; ADR-019 H.3: a holder's in-place writes rely on its ordinary grant outliving the attempt |
| code modification, external I/O, clocks, entropy | §16.6, §28.3, §30.4 |

**An explicit return of a transaction-local lease** (§4.16.1) by its holder, a member, is refused
with `TransactionEffectError` before effect, as an ordinary lease's is (*amended for the Foundation's
0.10.0; "Amendment: no lease returned inside a transaction", at the end*). §4.16.1 forbids every
explicit return while the borrower has a transaction open, whatever the lease and even for one that
was returned before: a transaction-local lease "ends only through mandatory settlement (§4.16.5)", and
its explicit return "would give no execution earlier access". Until then such a return was a *deferred
return* (D35, question 9): begun at once and completed at the member's establishment.

### I. Transaction-local grants for families (§4.11.6, §4.15.6, §4.16.5–4.16.7, §14.4, §20.13; the open items of WS-A9.3 and WS-A9.4)

**I.1 Family identity in every verdict.** A transaction-local grant carries the transaction's age
(`GrantClass::TransactionLocal(age)`), and an `AuthorityContext` carries `family:
Option<AttemptId>`, the age of the transaction its process runs in, set where the mode switches
(entry, exit and rollback of an attempt, a member's start). Every verdict path passes it — today
they pass `None`, and the family is the holder's pid (`Grant::is_external_local`). Then, for an
access, a shared access, an establishment or a structural operation that only a transaction-local
grant `g` refuses:

- **the holder and its delegates** hold the lease in their context and are admitted as any borrower
  is — the lease enters the member's `AuthorityContext` at materialisation, as M4's leases do
  (WS-A9.3's "the holder's family accesses": the harness's `Holder::Attempt` lease, absent from its
  context, stays the harness's);
- **another execution of the same transaction** — a sibling, the parent, a descendant without a
  delegated grant, a member of an enclosing or nested family — gets the verdict its own authority
  gives under the grant's exclusion: `OwnershipError` (§20.13, §4.15.6; ADR-006's "intra-family
  non-principal access"). Not `AccessSuspended`: ADR-019 I.1's rule gives that class to authority
  suspended by an *ordinary* grant. A candidate (M6b) that meets the grant of a position preceding
  it does not receive this verdict but waits for its turn (J.3; D35, question 10), so the family's
  own authority is met in logical order;
- **an external execution** — outside the transaction (§4.11.6's definition) — gets
  `Coordinate(lease)` and waits (ADR-019 F.3) when it is ordinary, and dooms its transaction when it
  is another transaction's attempt or member (I.4).

**I.2 The counterexample** (§20.13.2; R-20.13.2-01, E-33.6-26). The fixture is two shared reference
slots of a read-write `SharedReference` named `storage`, registered singleton footprints for slots 1
and 2, and a complete disjoint plan granting slot 1 exclusively to C0 and slot 2 to C1, all created
outside the transaction. The body is §20.13.2's, the plan in ManyTalk's one `under:` (ADR-013), the
answers' `#denied` and `#updated` as written:

```smalltalk
answers := Transaction atomic: [
    #(1 2)
        parallelCollect: [ :position :authority |
            position = 1
                ifTrue: [
                    [ storage at: 2.
                      #unexpectedAccess ]
                        on: OwnershipError
                        do: [ :failure | #denied ] ]
                ifFalse: [
                    storage at: 2 put: 99.
                    #updated ] ]
        under: disjointPlan ].
self assert: answers = #(#denied #updated).
self assert: (storage at: 2) = 99.
```

`under: disjointPlan` is §20.13.2's `snapshotting: #(storage) borrowing: disjointPlan` as ManyTalk's
one plan (ADR-013): `storage` is an immutable binding, captured by copy without a plan entry
(ADR-012), and `manytalk lint` would report `#(storage)` as a redundant snapshot. Both grants are
accepted at admission, before either callback begins (H.2), and C1's is not returned before C1 is
established, which follows C0's: C0's read of slot 2 meets an active grant of its own transaction
and is `OwnershipError` (I.1), which it handles inside its child transaction; C1 writes 99 into its
redo buffer; the outer commit publishes it. The answer holds under any physical order, M6b's
included, because a grant never returns before its holder's establishment; the reference executor
runs C0 before C1 in enumeration order as §20.13.2 asks (serial members in M6a, a script in M6b).
The plan is never implemented by withholding C1's grant (§20.13.2's last paragraph). The corpus
provides the fixture's and the plan's selectors (WS-C7, WS-D6; §20.13.2: "concrete selectors").

D35's question 10 leaves the counterexample unchanged: C0's denial is decided by C1's grant, which
is active in E_0 — all-at-once, accepted at admission, returned only at C1's establishment —, so
C0's verdict entry holds (D.3), and C1's write is admitted by its own grant. §20.13.3's "different
permitted execution", in which a grant has already returned before an access, is now always the
logical one for the family's own grants: a candidate that meets a preceding position's grant waits
for its turn and is then checked against E_i's authority (J.3), and only external authority is the
authority then applicable (D.3).

**I.3 Grants over shared storage keep its class** (§3.4.1; ADR-019 C.2, D.3, D.6). An ordinary
exclusive grant over a `SharedStorage` marks its orecs `Granted`, and its holder writes in place
(owner-only for it, ADR-019 C.2); a transaction-local one must not, because its holder's writes are
tentative and stay in its redo buffer until the outer commit. `cells::grant_exclusive_local` marks
the storage's `STATE` as exclusively lent and leaves its orecs `Unlocked`; every access path checks
the verdict before it touches an orec (ADR-019 D.6), so an external access still coordinates and a
sibling still meets `OwnershipError`, while the holder's reads and writes go through TL2 — recorded
reads, buffered writes. `return_exclusive_local` clears the mark without a version change: nothing
was written in place. (WS-A9.3's harness used `grant_exclusive` because its holder never wrote;
`tx_grants.rs` moves to the local forms.) A grant over a shared region's subdivision keeps its
stripes, which have no `Granted` state anyway (ADR-019 J.6), and the commit's check of shared-region
writes against live grants (WS-A9.4) never meets a family's own grant: every grant has returned
before the outer commit (I.6).

**I.4 External executions and other transactions** (§4.16.6). An external ordinary access,
primitive, establishment or structural operation that only the grant refuses waits for its return,
revalidates and proceeds or fails for an independent reason (ADR-019 F.3, as built: `Denied::Wait`
and the `ReExecute` frame, `Resend` parks, the storage's FIFO). An attempt or member of **another
transaction** that meets the grant dooms its own transaction (E.3), the root's `wait` set to
`RetryWait::Lease` (A.2): its outermost attempt rolls back — returning every grant of its families —
and waits at its retry point for the grant's return (ADR-019 F.3's retry wait, now for a whole
transaction). A member that would wait on an ordinary grant through `awaitAt:` dooms its transaction
the same way, with `RetryWait::Grants`. No execution waits for one outside its transaction while the
transaction holds a transaction-local grant, but for a member at a sequential regrant (I.5), so the
coordination forms no wait cycle (§4.16.6, "Progress": no permanent obstruction through lock
ordering; the argument is in the amendment on whom a regrant waits for), and a family settles in
bounded time because a transaction never waits on application events (§16.6).

**I.5 Progress between transactions, and fairness for ordinary waiters** (§4.16.6 "Progress";
WS-A9.3's "the older winning"; D35, question 5). A transaction that meets a holder's grant never
dooms the holder: the meeting transaction retries and waits for the return (I.4), and the holder
settles in bounded time. That alone lets two transactions doom each other symmetrically, and lets a
holder that re-establishes the grant transaction after transaction starve a waiting one; and §4.11.6
counts another transaction's execution as external, so §4.16.6's "must not permanently starve an
otherwise continuously eligible external operation" covers it. **Decided (D35, question 5):
constraining reacquisition by age**, one of the policies §4.16.6 names. A doomed transaction
registers, with its age, in the pending count of the footprint whose grant it waits for. An
establishment of a conflicting transaction-local grant by a transaction younger than a registered
one, or over a footprint an ordinary waiter's registration holds, is an internal conflict of the
establishing attempt, which retries and waits for the count (`RetryWait::Pending`); an older
transaction's establishment ignores a younger one's registration, and every transaction ignores its
own. A transaction waits for a count at its retry point only, when every transaction-local grant of
its own has returned, and there for an older transaction or an ordinary waiter; no cycle closes
through it (the amendment on whom a regrant waits for has the argument). The oldest waiting
transaction is served at the grant's next return, and symmetric doom resolves in age order, as
commits are ordered by age already (ADR-019 B.9). The holder's own sequential regrants
meet the registrations too, each being an acceptance of its own (§4.16.4: "the grant to each
invocation has its own acceptance point"): a regrant over a footprint that an older transaction's
registration holds dooms the holder's transaction (E.3), and one that meets the registration of an
ordinary waiter that no live transaction-local grant keeps waiting waits until that one has
performed (the position stays unmaterialised, registered among the count's waiters, and the release
requests a driver for it, K.4). A member that waits there keeps its transaction's other grants, so
it waits only for somebody who needs nothing that a live transaction-local grant withholds. An
ordinary waiter that such a grant keeps waiting, whoever's it is, is passed by and stays registered
(as amended below; until then I.5 took it that an ordinary waiter never waits for anything the
holder's transaction holds, and the regrant waited for every one). An older transaction's retry may
need the holder's other grants, so waiting for its count could close a cycle, and the holder returns
them instead. The trade-off: a younger holder is doomed at a regrant until the older transactions
that want its footprint are served — finitely many, since its age is kept across retries —, and
ordinary writers delay a sequential operation by the waiters that can go on at a regrant, never doom
it. A transaction's registration is released when its retried
attempt's access or establishment over the footprint has its verdict, or when the transaction ends.
The alternatives were no registration, as built — starvation of a waiting transaction under repeated
re-grants is then §36's "successful transaction commit under indefinite contention", and the retry
backoff (ADR-019 B.9) breaks symmetric doom only in practice —, or older wins, the younger holder's
family stopped, settled and doomed first (§4.16.6's option 2), a cross-transaction stop that the
registration makes unnecessary.

**Fairness for ordinary waiters** is `pending_external`, and M6 fixes its gap: a region's flag lives
in its grant entry and dies with it at the return, so another family could establish a conflicting
grant between the return and the woken waiter's re-execution. M6 moves it to the per-footprint
pending count in `AccessQueues`, registered with the waiter (`Process.pending`, A.2) and released by
**the re-executed access itself** once it has its verdict — performed, or refused for an independent
reason — or when the waiter is cancelled or ends. The `ReExecute` frame pops before the instruction
re-executes (`step_re_execute`, `local_grants.rs`), so the frame's exit would release the count one
step too early. A storage's flag already outlives its grant. An establishment that meets a pending
count waits for it as above (`RetryWait::Pending`, keyed by the footprint; F-34.3-089).

**I.6 Where transaction-local grants return** (§4.11.5–4.11.6, §4.16.5, §4.21.10, §16.7.8 condition
5). Every grant of a family ends before the operation delivers its outcome, hence before the outer
transaction publishes or delivers across its boundary (§4.11.6):

- a member's grants — borrows, allocation leases, temporary footprints — at its **establishment**,
  by the owner — the member cannot return one itself (H.7) —: after the merge for a success, after the
  discard for a failure or cancellation ("child failure or cancellation returns its grants after
  discarding its contribution", §4.16.5);
- **not** at a candidate's completion and **not** at its re-execution (E.1): the re-execution runs
  under the plan accepted at admission;
- the operation's own leases (ADR-018's `NO_POSITION` leases) when the operation ends, before its
  outcome is delivered;
- every grant of an abandoned operation (E.3) after every member has stopped and discarded its
  contribution ("parent retry first stops affected children and returns their grants"; "rollback
  restores authority only after discarded executions can no longer use it");
- the commit's step 1 and the rollback (ADR-019 B.5, B.6) find none left: `return_local_grants`
  stays as a check that `local_grants` is empty, and returns what a harness grant left.

A return wakes its waiters under the lock that removes the grant (ADR-019 F.3), and arrives at
`#leaseReturned` (I.8). The waiter proceeds only once the holder and its delegates have settled
(F-34.3-083): a member's delegates are its own nested members, which settle before it completes
(H.6).

**I.7 The shared epoch's flush** (WS-A9.4's gap). Grants a plan installs over a shared region are
installed by `plans::install_requests` inside `install_in_round`, which advances the shared epoch
and flushes every cache, the parked processes' included — so M6's grants have the flush by
construction. `establish_local_grant`, which the harness keeps, gains the same
`flush_every_cache_in_round` for a footprint of a shared region.

**I.8 Observation limits** (§4.16.7; F-34.3-091). Transaction-local grants appear only as
diagnostics: `RuntimeDiagnostics leases` — whose `class` field answers `#ordinary` today — answers
`#transactionLocal` for them with their transaction, and `diag.grants` shows it; ordinary inspection
— `regionGrants`, `SharedRegion >> grants`, `lifecycle.regions` — reports the ordinary authority
state and never a transaction-local grant (ADR-019 N's second treatment). A checkpoint arrival is
diagnostics too; `#leaseReturned` passes for a returned transaction-local grant as for any.

**I.9 The required illustrative outcome** (§34.3; R-34.3-01). A starts a transaction whose
`parallelDo:` lends a `SharedStorage` read-only to its member (a transaction-local read-only grant);
B attempts an otherwise authorized ordinary write: (1) B's write does not touch the storage while
the grant lives; (2) B gets no `OwnershipError`; (3) B waits (I.4); (4) A's retry (E.3) or abort
settles the member and returns the grant before B proceeds; (5) B then writes, accepts a
cancellation (F-34.3-087) or fails for an independent reason (F-34.3-088). One test method per
order: A retries (forced by R.5's trigger), A aborts.

### J. M6a and M6b (D35, question 3)

**J.1 M6a: serial members.** M6a builds everything above with a window of zero: position *i* is
ready only when position *i* − 1 is established, so every member runs as the head, sees its actual
entry state and records no datums: its witness log holds its verdict entries only, which hold by
construction (D.3). M6a delivers `atomicNested:` (G), the layered logs (B.2), families with the
frozen view, the delta and the retained reads (C), the acceptor with validation of base reads and
code epochs (D), recovery — re-execution of a stale head, doom and whole-transaction retry, derived
cancellation (E) —, failure across child boundaries and its exhaustion legs (F),
transaction-compatible collections and reductions with nested operations (H), transaction-local
grants for families (I), the model check (C.8), and 41 of the 50 live rows (R.1). No authority
verdict can differ in M6a: every member starts after its predecessors' grants have returned (D.3).
M6a is correct but not parallel inside a transaction; serialized, it is still no ordinary loop
(§20.9): each member is a closed child with its own rollback, and the operation keeps sibling
cancellation, settlement, aggregation and parent recovery.

**J.2 M6b: ahead execution under the family's view.** M6b adds the window: position *i* is ready
when *i* < frontier + W (*as built by WS-F4.2*: *i* ≤ frontier + W, W counting the positions past
the frontier, so that 0 is serial; and its operands established, K.4) (`--speculation-window N`;
default 16, the drivers' claim chunk; 0 restores
M6a's serial readiness, a policy and a debugging aid, as §27.5 lets the runtime "limit speculative
depth" and "disable unsuccessful speculation"). A member started ahead runs as a candidate (C.3),
keeps its `rv` private (C.4), records its witness (D.3), and is validated at its turn (D.2). The
window bounds the memory of contributions that wait for their turn and the work a stale candidate
can waste.

**J.3 Promotion at a member's turn.** *(Amended by ADR-021, slice A11.2: whoever holds the
acceptor's role sets the flag — the owner, or a member establishing its predecessor; the amendment
at the end of this record.)* When the frontier reaches a position whose member is still a
candidate, the owner sets its turn flag, and wakes the member when it waits for its turn at a nested
admission (H.6) or at an access (below); the member, at its next safepoint or as it wakes, validates
its witness against D (stable now) and its base reads — raising the family's `rv` first, as D.1's
step 1 does, when its own exceeds it —, arrives at `#childPromoted`, and either continues as the
head — its later reads consult D — or, invalid, discards itself and re-executes as the head (E.2).
Promotion is what keeps M6b live: a candidate that waits on shared state its predecessor writes — `[
flag ] whileFalse: [ … ]` on a view that cannot show the write — is promoted or restarted when its
turn comes, instead of spinning until a validation that never comes. A candidate that reaches a
nested admission parks for its turn (H.6), and so does one whose access meets a grant whose decider
precedes it (D.3; D35, question 10): the access parks at ADR-019 F.3's `ReExecute` frame, waiting on
`WaitReason::Turn`, before its verdict reaches the candidate's evaluation, and after the candidate's
promotion it re-executes under the authority then applicable — E_i's, in which that grant has
returned. *Amended by slice WS-WK:* a wake that brings neither its turn nor a doom nor a
cancellation request leaves the candidate waiting there, at a nested admission too, without
executing the access again (ADR-011's fix notes "WS-WK"); before, one that came after the grant's
return and before the turn let it through ahead of its turn.
Running on would only produce work that D.2's item 3 invalidates. Which verdicts can
differ is thus settled per half: none in M6a, where every member is a head; in M6b exactly those a
candidate meets on a preceding position's grant, which it never acts on. A candidate that reaches
`atomicNested:` does not park, since a layer is part of its member's record and runs under the same
view.

**J.4 The forced schedules.** §20.11 runs with C1 forced before C0 (K.2; R-20.11-01), and the
witness-model group's scripts split between the halves: a summary recorded and then contradicted
(F-34.3-058) and a stale candidate that disappears (F-34.3-064) need a candidate; mixed-version
rejection (059), reads satisfied by a failed child's own writes (060), failure-payload dependencies
retained (061), parent recovery invalidated and later outcomes invalidated (062, 063), derived
cancellation removed on retry while an external request persists (065) and joint validation at
publication (066) are forced in M6a with heads, ordinary writes between a read and its validation,
and holds at `#atomicBeforeCommit` (R.1).

**J.5 What M6b adds to the rows.** F-34.3-003, 058, 064, 078, 138, 139, R-20.11-01, E-33.6-24 and
E-33.6-25 need a member executed before its predecessor's establishment; they are M6b's (R.1). The
TM paths of M6b are the candidate's view without D, its witness log and the datum validation, and
its authority path is the park at a preceding position's grant (J.3); the model check covers them
from round 1, (V) included (C.8).

### K. Scheduling and the reference executor (§27, §21.5, §34.2)

**K.1 Determinism under a seed.** The reference executor's one worker draws every scheduling
decision from the seed (ADR-011 A.1): the quantum, the band, the yield at an unscripted checkpoint,
the order of simultaneous wakes — and, through them, which position a driver claims next and when a
member is preempted, so M6b's out-of-order completion is a seeded decision too. The acceptor's
decisions are a function of the completion order and the data, so a failing interleaving replays
from its seed. No attempt holds an orec across a step (ADR-019 D.6), and the family's locks are leaf
locks held inside one step (C.2), so the single worker never waits for a lock a preempted process
holds.

**K.2 Forcing out-of-order execution.** A script holds C0 at a checkpoint its callback reaches after
naming its process (`Processor activeProcess name: 'C0'. Checkpoint reach: #c0Named`, both names the
test's) or after a read, until C1 has arrived at `#childCompleted`, then releases C0; the owner's
`#childEstablished` and `#childInvalidated` (role: the owner's process, occurrence: the n-th
establishment) order the rest. `#callbackStarted` comes before the callback's first statement, so a
role cannot bind it — the member's process has no name yet —, and a script binds it by occurrence
alone or not at all. Members name their processes for their roles (`Processor activeProcess name:`
is transactional process state, restored at a re-execution, so a re-executed member names itself
again), and a re-executed member arrives again at every checkpoint, so scripts bind occurrences
(ADR-018 I). Under the parallel executor the same script forces the same order (ADR-011 A.1: both
executors honour an installed script).

**K.3 Where the acceptor runs, and helping.** In the owner's `StructuredJoin` step (D.1), woken by
the frontier's completion. While it waits it is a helper of its own operation, as ADR-018 G.1 has it
(`Scheduler::helper_hint` learns `WaitReason::Scope` already): its worker runs a driver of its
operation first. A member waiting for its turn (`WaitReason::Turn`) helps nobody; `helper_hint` does
not follow `#turn`. §27.4 holds: the frontier's member is always runnable or running when the owner
waits, drivers are ordinary runnable entries, and acceptance-order bookkeeping always services the
required predecessor — the frontier.

**K.4 Drivers** (ADR-018 G.1). *(Amended by ADR-021, slice A11.2: a transactional operation's driver
claims one position at a time, and an establishment requests a driver for every ready position; the
amendment at the end of this record.)* Readiness is the window's (J.2), and
`Ledger::claim_positions` claims only ready positions; a driver still never keeps claimed, unstarted
positions while one of its invocations runs. A re-execution needs no driver: the member's process
re-executes in place. Reductions keep M4's readiness by operands — a combining node starts only when
its two operands are established results, so no member ever predicts a result (§16.7.5's "predicted
result … facts actually consumed"), and M6b's window lets a node start ahead of unrelated earlier
nodes in postorder. An establishment that makes positions ready requests drivers for them (D.1): a
driver that found nothing ready has retired, and `Scheduler::retire_driver`'s rule — "a settlement
that makes a position ready afterwards finds no driver and requests one" — becomes the
establishment's.

**K.5 Wait chains.** `RuntimeDiagnostics waitChains` follows a `#turn` edge from a waiting member to
the processes of the unestablished positions before it, which are runnable or waiting themselves, so
a cycle through `#turn` is an application cycle (a predecessor waiting on a later member), reported
as the others are.

### L. Effects inside children (§16.6, §30)

**L.1 The gate.** Members and layers run under their transaction's effect gate (ADR-019 H.1):
`send::<InAttempt>` refuses what H.7 lists before effect, whatever the state.

**L.2 `afterCommit:`.** A member's or layer's registration is tentative state of its record or layer
(`after_commit`): an established success appends its blocks to the parent's in establishment order —
logical order, so a transaction's deferred effects run at the outer commit in the order a sequential
execution would have registered them —; a failure, a cancellation, a discard and every retry drop
them (ADR-019 H.4's "in M6 a closed child's registrations join its parent's on success and are
dropped on failure"). The `Transcript` defers through it inside members as inside the outer attempt.

### M. Garbage collection and persistence (§29, §29.1; assumption A7)

- **Roots.** A member's record is traced with its process while it runs and with its family's slot
  once handed in; a family is traced with its parent's record (`Attempt.operation`), which
  `Process::trace` visits: the frozen view, the delta, the retained reads, the slots' contributions,
  the witness logs (their locations' oops, their datums when they are oops, and their verdict
  entries' subjects when they are objects), the layers' checkpoints and reservations, and the root's
  `wait`. The frozen view is shared by the members behind an `Arc` and read without its lock, so its
  oops are atomic words that the collector relocates in place during the world stop (as heap
  objects' words are, ADR-015 §5 rule 5); the delta and the slots are under their locks, which no
  stopped worker holds (C.2).
- **Address-free keys** stay (ADR-019 M): the redo buffers' and the frozen view's indexes key on
  `(identity hash, unit)` and compare their relocated oops.
- **Proportional to live obligations** (§29.1). A family lives from admission to its fold; a
  contribution from its completion to its establishment; a witness log with its candidate. The
  window bounds the contributions waiting at once (J.2). The fold and every discard truncate what
  they consume.
- **Discard.** A member's chunks — and, when it failed, its report label's — are discarded by its
  establishment or abandonment, after its process has stopped using them and detached its labels
  (B.4); a layer's by its boundary; each over its label's own chunk list (A.5). The collector clears
  no reference into them (ADR-019 B.7's debug assertion, extended to labels of members and layers).
- **Saves stay quiescent (A7).** `Heap::save` refuses while an attempt is attached or owns undecided
  chunks; a family's members are attempts, so nothing changes. Families are never saved.

### N. Diagnostics and the web tools (§31, §4.16.7; ADR-008)

**N.1 `RuntimeDiagnostics attempts`** gains, per attempt: `parent` (the parent's pid for a member),
`position` and `mode` (`#head`, `#candidate`), `layers` (the depth of open `atomicNested:` layers),
the state of a member (`#running`, `#complete` with its candidate outcome kind, `#awaitingTurn`,
`#reexecuting`) and its re-executions, and the transaction-local grants held (ADR-019 N's "from
M6"); and one entry per family: owner, positions, frontier, established successes, failures and
cancellations, invalidations and re-executions, the window. Counts and pids only — never contents,
locations or versions — bounded by a `limit`. The selector's new fields are corpus choices.

**N.2 The provisional-attempts view** (`diag.attempts`, `<mt-processes>`, ADR-019 N) shows families
as a tree under their parent's attempt, members marked head or candidate, a candidate outcome as
*provisional* until established (§20.12.1's three events), grants under the badge *diagnostics*;
`lifecycle.*` shows no member and no transaction-local grant (§4.16.7). `tools/browser_check.py
--attempts` gains a family leg: a transaction held with members waiting for their turn, listed from
a second tab (`attempts.families`).

### O. Primitives

| Name | Corpus | Semantics | Signals | Effect | `TxClass` |
|---|---|---|---|---|---|
| `atomicNestedRun` | `Transaction class >> privateAtomicNested: aBlock` | G | `ResourceExhausted` (the reservation), `InvalidArgument` (not a niladic block) | processState | Transactional |
| `collectionRun` | `privateParallel:kind:plan:` | H; kind `#collectTransfer` refused inside an attempt | as M4, `TransactionEffectError` for `#collectTransfer` | suspension | Transactional (was Staged) |
| `reductionRun` | `privateReduce:initial:structure:plan:` | H | as M4 | suspension | Transactional (was Staged) |
| `leaseTemporaryFootprints` | `AllocationLease >> temporarySlotsOf:indices:`, `temporaryDisjointRangesOf:specifications:` | H.5 | as M4; `TransactionEffectError` over an ordinary lease inside an attempt | authority | Transactional over a lease of the current transaction (was Staged) |
| `leaseReturn` | `BorrowLease >> return`, `AllocationLease >> return` | H.7 as amended: no lease is returned inside a transaction (§4.16.1) | as M4 | authority | Forbidden (ADR-019 H.3) |
| `callbackLeaseGranted` | `SafeCallable >> privateLeaseGranted` | H.1, H.5 | as M4 | suspension | Transactional for a member; Forbidden elsewhere in an attempt |
| `speculationWindow` (added by WS-F4.2) | `RuntimeDiagnostics class >> speculationWindow` | J.2: the session's window, for tests that assert what it decides | never | diagnostics | Diagnostic |

Changed: `attemptsSnapshot` reports N.1's fields; `exceptionResume` answers
`TransactionBoundaryError` for a layer's reconstruction (ADR-019 L.5's kind); every verdict passes
the context's family (I.1).

### P. Runtime-internal checkpoints

Each before or after an acceptance or an event, never inside one (ADR-011 A.1 rule 5):
`#nestedEntered` (a layer established, before its block), `#nestedMerged` (after a merge, before the
transfer continues), `#nestedRolledBack` (after a layer's discard, before the reconstruction),
`#childCompleted` (a member's candidate outcome complete — its unwinding and export done —, before
it detaches and hands in, so a hold keeps the owner from establishing it; arrived at by the member),
`#childEstablished` (a position established — merged or discarded, its grants returned, its
aggregate entry recorded, the derived decision taken, its member woken and drivers requested: the
step's last effect; arrived at by the owner), `#childInvalidated` (an invalid contribution discarded
and its member woken to re-execute; the owner), `#childPromoted` (M6b: a running candidate validated
at its turn; the member) and `#familyDoomed` (the transaction doomed — its flag and its wait set —,
before the detector stops its own execution; the members stop at their next safepoints, so under the
parallel executor some may stop before the arrival). The boundary frames' phases record what is
done, and the join frame, which has none, arrives only at the end of a step (D.1), so a released
hold steps every frame on (ADR-019 P) — but for `#childPromoted`, which a member passes at a
safepoint, no place to park, and which is recorded without a hold (`Scheduler::pass`, as ADR-018 I's
`#leaseReturned` after a mandatory return); a member's and a layer's arrivals are recorded and never
rolled back, and a re-executed member arrives again. An interception at a layer's boundary arrives
at ADR-019's `#atomicAbortIntercepted`. Reused: `#callbackStarted` (bound by occurrence, K.2),
`#collectionBeforeAdmission`, `#collectionAdmitted`, `#scopeJoinParked`, `#leaseGranted`,
`#leaseReturned` (ADR-018 I) and the `#atomic…` names (ADR-019 P).

### Q. Performance (§34.4)

**Q.1 What M6 measures** (at M6's close, in Evidence; M7's §34.4 baseline takes them over), on the
kernel image and in `mt-conformance` benches, on a quiet machine (total CPU usage below 5 %):

- **closed-child bookkeeping** (§34.4 "transaction tracking", "speculative bookkeeping"): an empty
  `atomicNested:` against a flattened `atomic:` inside an attempt — entry, checkpoint, label,
  reservation lookup, merge —; a layer's undo-logged write and its discard per entry; a member's
  overhead — materialisation, record, boundary, hand-in, establishment, settlement — for an empty
  body, against M4's ordinary invocation (ADR-018 G.5: at most 1 µs);
- **the acceptor**: the cost per establishment by contribution size (read-set, redo and undo
  entries, witness entries) and the fold by family size;
- **conflict recovery**: a re-execution (discard and restart) and a doom with its whole-transaction
  retry, by members and by logged entries;
- **the read path inside a member**: a hit in its own redo, in D under the delta lock, in the frozen
  view, a base read, and a family extension by retained reads;
- **the authority witness** (D35, question 10): a verdict entry's recording on the slow path and its
  filter, the share of a member's checks that take the slow path, the accesses M6b's candidates park
  at a preceding position's grant (how often, how long), and D.2's item 3 per establishment;
- **the heap's and the witness's share**: a relabel and a discard per member and per layer over the
  label's chunk list, the space partly used nested chunks keep until the next collection, and
  R_est's size after deduplication, by family size and by how many members read one input;
- **scaling**: G.5's program inside `Transaction atomic:` — `parallelCollect:` over K bodies of
  about 1, 10 and 100 µs that read shared input and write nothing shared — at 1, 2, 4, 8 and 15
  workers, with M6a's serial readiness and M6b's default window, and the same with every body
  incrementing one shared counter (full conflict, serial by construction).

**Q.2 No scaling target yet** (D35, question 7: "Measure first"). The administrator sets M6's
scaling target after WS-F4.3 has measured, so no gate or slice depends on a target: F4.3 measures
and reports. It reports, with M6b's default window, the speedup of Q.1's conflict-free bodies of
about 1, 10 and 100 µs on 1, 2, 4, 8 and 15 workers from one invoking transaction, the full-conflict
case, and a member's overhead on one parallel worker — elapsed minus the inline loop, over K —;
M6a's serial readiness promises no speedup. The bound to expect is the operation's owner, one
process establishing in order: at a few microseconds per establishment it caps at a few hundred
thousand members per second. Should the target the administrator then sets ask for more, the levers,
none observable, are: a head establishing itself under the family's lock without waking the
operation's owner (which keeps failures and derived decisions); a delta published as an immutable
snapshot instead of read under a lock; a larger window; members' small allocations sharing a chunk
the family holds instead of a first chunk per label.

*Decided* (2026-10-23, D35's question 7, after WS-F4.3's measurements in Evidence): the
administrator ratified the numbers as measured ("Ratify, levers to M7"). M6's scaling target is
G.5's program with 100 µs bodies inside one transaction reaching at least 7× the inline loop on 15
workers under the default window — measured 7.95× —, and finer bodies have no M6 target. The levers
above, and the bottlenecks WS-F4.3 measured without fixing them (its implementation notes), go to
M7's §34.4 baseline, with the quadratic footprint registration of M4 its measurements met
(`RegionControl >> registerRangeOf:from:length:`; "With M7's baseline").

### R. Tests and the stage-6 gate

#### R.1 The rows

All 50 live rows stay at stage 6; this record proposes no re-staging. The conformance packages'
tests are WS-D6's, the examples WS-C7's; the stream named is the one whose code makes the row pass;
an interleaving row names its orders, one test method each. "M6b" marks the nine rows that need a
member executed before its predecessor's establishment (J.5); the others run from M6a.

**Conformance-ClosedChildren** (new, 24):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-219 | nested-transactions | sunit | T3 | in a fork holding an allocation lease with a quota, inside `Transaction atomic:`, `[ Transaction atomicNested: [ … ] ] on: E do: [ … ]` whose block writes a shared cell, an owned Array and an Array the outer attempt allocated before the layer, binds a `DynamicBinding`, sets a `ProcessLocal`, selects the lease as its allocation domain and allocates, then signals E: after the outer commit the cell, both Arrays, the binding, the process-local value and the domain are at their values before the layer, the allocation is unreachable, the outer block's later allocation of the words the layer had charged stays within the quota, and the handler's recovery write and the outer block's earlier writes are committed |
| F-34.3-220 | nested-transactions | sunit | T3 | the same body with a flattened `Transaction atomic:` in the layer's place: the handled inner block's preceding writes commit with the outer transaction, and the handler received the original exception object, resumable |
| F-34.3-221 | nested-transactions | interleaving (`nestedUnpublishedUntilCommit`, `nestedDiscardedByOuterAbort`) | T3 | a merged layer's write is invisible to an ordinary reader while the outer attempt holds at `#atomicBeforeCommit` and visible after its release; an `Error` after the merged layer aborts the outer attempt and the layer's write with it |
| F-34.3-222 | nested-transactions | sunit | T3 (with X2) | the layer's failure reconstructed in the enclosing attempt has the original's class and text; `resume:` on it signals `TransactionBoundaryError` |
| F-34.3-223 | nested-transactions | sunit | T3 | outside a transaction `Transaction atomicNested:` commits, aborts with a reconstruction outside, and runs its block with `Transaction isActive` true, as `atomic:` does |
| F-34.3-004 | structured-outcomes | sunit | F4 | a transactional `parallelCollect:` over four positions: 0 succeeds writing a cell, 1 writes a cell and fails, 2 and 3 are cancelled by the derived decision; the parent's `on: CollectionFailure do:` writes a recovery cell: after the outer commit position 0's write and the recovery are committed, 1's write and anything of 2 and 3 are absent, and the failure names position 1 with the cancellation retained |
| F-34.3-194 | closed-children | sunit | F4 | inside a transaction, callbacks that run `parallelCollect:` themselves: the nested members' writes commit with the outer transaction; a grandchild's failure, handled by its member, discards that grandchild's writes only; an outer abort discards everything |
| F-34.3-043 | recovery | interleaving (`retryDiscardsImportedEnvironments`, `reexecutionRestoresPrivateCells`) | F4 | each callback increments the private copy of a `var` cell its plan imports (`under: #(count)`) and notes it: after a forced outer retry the retried members start again from the template's value; after a member's re-execution (its base read made stale between its read and its establishment) the re-executed callback starts from the template's value too |
| F-34.3-059 | witnesses | interleaving (`mixedVersionsRejected`) | T4 | C0 reads `x`; a commit publishes `x` and `y` together; C1, the head, reads `y`: its extension revalidates the retained reads, fails and dooms the transaction; no member ever observes the old `x` with the new `y` (a `ZombieObserved` would cross); the retried transaction commits consistent values. Companion `mt-conformance::tx_rows::members_never_see_mixed_versions` |
| F-34.3-060 | witnesses | sunit | T4 | a member writes `scratch := 8` into a shared cell, reads 8 back from its own redo and fails with payload 8; the parent handles it and commits: the payload is 8, the cell keeps its value from before the member, and the transaction committed in its first attempt (one `#atomicEntered`) |
| F-34.3-061 | witnesses | interleaving (`failurePayloadDependency`) | T4 | a member reads `limit` (7) and fails with a payload derived from it; the parent recovers and holds at `#atomicBeforeCommit`; an ordinary write sets `limit := 9`: the commit's validation fails on the failed member's retained read, the transaction retries, and the committed outcome follows 9 |
| F-34.3-062 | recovery | interleaving (`recoveryInvalidated`) | F4 | F-34.3-061's scenario with a handler that writes a recovery record built from the failure: after the forced retry only the second attempt's record is committed and the first is never observed |
| F-34.3-063 | recovery | interleaving (`laterOutcomeInvalidated`) | F4 | C0 reads `y` and writes `x := f(y)`; C1 reads `x` from the delta and writes `z := g(x)`; `y` changes before the outer commit: the transaction retries and the committed `x` and `z` both follow the new `y` |
| F-34.3-065 | derived-cancellation | interleaving (`derivedCancellationDiscardedOnRetry`, `externalRequestSurvivesRetry`) | F4 | C0's established failure cancels C1 and C2, and a stale read of C0's forces a retry: in the retried attempt C1 and C2 run uncancelled; a cancellation request recorded against the transaction's process while it holds at `#atomicBeforeCommit` is delivered at the retry point after the failed commit, and no further attempt starts |
| F-34.3-066 | witnesses | interleaving (`jointValidationSuccess`, `jointValidationFailure`, `jointValidationRecovery`) | T4 | a successful member reads `a`, a failed one `b`, the parent's recovery `c`; at `#atomicBeforeCommit` an ordinary write changes `a`, `b` or `c`, one per order: each fails the commit's validation and the transaction retries once |
| F-34.3-003 | ordered-establishment | interleaving (`staleCandidateFailure`) | F4 (M6b) | C1 runs ahead of a held C0, reads a flag that C0 then sets, and fails on its stale value; C0 is established, C1's candidate failure is discarded, C1 re-executes as the head and succeeds; no failure is delivered |
| F-34.3-058 | witnesses | interleaving (`summaryContradicted`) | F4 (M6b) | C1's start fixes the implicit summary of C0 (a note records its frontier); C1 reads `x`, which C0 writes afterwards; at C1's turn its witness fails and C1 re-executes; the result follows C0's `x`, and the first execution leaves nothing but its notes |
| F-34.3-064 | ordered-establishment | interleaving (`staleCandidateDisappears`) | F4 (M6b) | F-34.3-003's order with C2 running ahead: C2 is never cancelled and completes, the aggregate stays empty, no `CollectionFailure` is signalled |
| F-34.3-078 | derived-cancellation | interleaving (`candidateCancellationDeterminesNothing`) | F4 (M6b) | stance in R.2: C0 held; C1 a candidate that fails validly; C2 runs ahead under an exclusive transaction-local grant, which an external writer waits on; after C0's and C1's establishments the derived decision reaches C2 ahead of its turn — a candidate cancellation —: until C2's turn its grant is held (the writer still waits) and nothing follows from it (C3's completed success is established, not cancelled); at its turn C2's cancellation is established after its discard, and only then does its grant return |
| F-34.3-138 | ordered-establishment | interleaving (`noEarlySiblingCancellation`) | F4 (M6b) | C0 is held, C1 reaches a candidate failure at once, C2 keeps running: no cancellation reaches C0 or C2 before C0's establishment (C2 completes; checkpoint order), and C1's failure is established after C0 |
| F-34.3-139 | structured-outcomes | interleaving (`membershipWithLateFailure`, `membershipWithCancelledFailure`) | F4 (M6b) | C1 and C3 both fail validly: in one order C3 completes before C1's establishment and both failures are established (entries 1, 3); in the other the derived decision reaches C3 first and C3 is cancelled (entry 1): position order in both |
| C-6-005 | callback-identity | interleaving (`identityAcrossChildRetry`, `identityAcrossParentRetry`) | F4 | a member notes its `Process`'s identity hash and pid; re-executed after a stale read it notes the same; after a forced outer retry the new members' identities differ from, and never equal, the discarded ones |
| C-6-006 | callback-identity | sunit | X2 | a member fails with its own `Process` as a `#survivingReference` payload: the aggregate's description holds that very process; the outer transaction then aborts with an exception carrying it: the export refuses it (descriptive delivery, the field omitted) |
| R-20.11-01 | ordered-establishment | interleaving (`staleFailureExample`, `contrastingValidFailure`) | F4 (M6b) | §20.11 with C1 forced before C0: no `ConditionFailure` in any aggregate, no handler run, no cancellation of C2 attributed to it, C1 re-executed reads `true`, C2 completes; in the contrasting order C0 leaves the condition alone, C1's failure is established after validation, and C2 is cancelled only then |

**Conformance-TransactionLocal** (new, 14):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-080 | transaction-local-grants | interleaving (`readOnlyBorrowDelaysWrite`) | A10 | a member holds a read-only transaction-local grant of a `SharedStorage`; an ordinary `at:put:` waits (wait kind `#access`) without `OwnershipError`, and lands after the member's establishment |
| F-34.3-081 | transaction-local-grants | interleaving (`delayedWriteAcrossRetry`) | A10 | the same, the transaction forced to retry while the writer waits (R.5's trigger): the member is stopped, the grant returned, the write lands before the retried operation's grant |
| F-34.3-082 | transaction-local-grants | interleaving (`delayedWriteAcrossAbort`) | A10 | the same, the transaction aborting with an `Error`: the write lands after the abort settled the member |
| F-34.3-083 | transaction-local-grants | interleaving (`writeAfterDescendantsSettle`) | A10 | the member delegates its grant to its own nested members: the writer proceeds only after the nested members and the member have settled (`#childEstablished` and `#leaseReturned` before the write's `#sharedWriteBeforeAcceptance` arrival that performs) |
| F-34.3-084 | transaction-local-grants | interleaving (`externalBorrowCoordinates`) | A10 | an ordinary `TaskScope` fork under `BorrowRequest exclusive:` of the lent footprint waits, receives no `BorrowConflict`, and is accepted after the return |
| F-34.3-085 | transaction-local-grants | sunit | A10 | an ordinary read-only grant beside a transaction-local one: an ordinary write is `AccessSuspended` at once, and a conflicting ordinary borrow `BorrowConflict`: the independent reasons win over coordination |
| F-34.3-086 | transaction-local-grants | sunit | A10 | a write through a read-only `SharedReference` while a member holds a transaction-local grant of the storage: `OwnershipError` at once |
| F-34.3-087 | transaction-local-grants | interleaving (`cancelSuspendedWrite`) | A10 | the waiting writer is cancelled at its park: after the transaction commits the slot never received its value, and the transaction was unaffected |
| F-34.3-088 | transaction-local-grants | interleaving (`revalidationAfterSuspension`) | A10 | the waiting writer is held at its second arrival at `#sharedWriteBeforeAcceptance` after the grant's return; meanwhile the storage's manager, after its transaction, lends the storage exclusively to a fork through an ordinary grant: the writer's revalidated write is `AccessSuspended`, the independent reason |
| F-34.3-089 | transaction-local-grants | sunit | A10 | a loop of transactions, each lending the storage read-only to its members, against one ordinary writer: the writer performs within two of the loop's transactions (`pending_external`, I.5), under both executors |
| F-34.3-091 | transaction-local-grants | sunit | A10 | while a member holds a grant over a shared region, `RuntimeDiagnostics leases` lists it with class `#transactionLocal`, and `SharedRegion >> grants` (`regionGrants`) lists none; the browser's leg is WS-E7's |
| R-34.3-01 | transaction-local-grants | interleaving (`illustrativeOutcomeRetry`, `illustrativeOutcomeAbort`) | A10 | behaviours 1 to 5 of the required illustrative outcome (I.9), A's retry forced by R.5's trigger |
| R-20.13.2-01 | transaction-local-grants | sunit | A10 | I.2's fixture and body, verbatim but for the plan's `under:` |
| F-34.3-025 | transaction-local-grants | interleaving (`retrySettlesChildrenFirst`) | A10 | a member holding an exclusive transaction-local grant is held, an ordinary writer waits, and the transaction is forced to retry (R.5's trigger): `#familyDoomed`, the member's discard and `#leaseReturned` precede the writer's write, which precedes the retried operation's grant |

**Conformance-Allocation** (6 added):

| Row | Facility | Form | Stream | Assertion |
|---|---|---|---|---|
| F-34.3-102 | transactional-allocation | sunit | F4 | under `AllocationRequest into: region named: #growth` inside a transaction, a member allocates nodes and installs them into a lent slot of the parent's graph, then fails: the slot holds its earlier value, a walk of the graph finds none of the nodes, a sibling's installed node survives, and the parent's handler commits |
| F-34.3-103 | transactional-allocation | sunit | X2 | the failing member's exception carries one of its delegated allocations as `#survivingReference`: the aggregate's description omits it and keeps its other fields |
| F-34.3-105 | transactional-allocation | interleaving (`allocationExclusionCoordinates`) | A10 | a member holds a transaction-local allocation lease into a shared region; the region's manager, outside the transaction, establishes a whole-region exclusive borrow for a fork of its own — otherwise authorized, excluded only by the member's fresh storage —: the establishment waits without `BorrowConflict` and is accepted after the member's establishment returns the lease |
| F-34.3-135 | transactional-allocation | interleaving (`temporaryFootprintsAcrossRetry`) | A10 | a member creates temporary footprints over its fresh Array and lends them to its nested members: after its establishment returns its lease they answer invalid; after a forced retry the first attempt's descriptors answer invalid in the second |
| F-34.3-168 | transactional-allocation | sunit | F4 | `TreeBuilder` inside a transaction: a grandchild whose own children succeeded fails, and its member handles the nested failure: the failed subtree's nodes, its merged descendants' included, are absent, its siblings' subtrees present, and the transaction commits |
| F-34.3-169 | transactional-allocation | interleaving (`retryDiscardsRecursiveGraph`) | F4 | `TreeBuilder` inside a transaction held at `#atomicBeforeCommit` while a conflicting write lands: the retried transaction builds the tree again, and the committed tree's nodes are all the second attempt's (their noted hashes) |

**Examples-ProgrammingModel** (6, stream C7, each with its narrative in `docs/understand/programming-model/`):
E-33.6-04 (`sunit`: example 3's insertion inside a transaction-compatible `parallelCollect:` whose
child fails after inserting: the node is gone, the contrast with example 3 stated), E-33.6-15
(`sunit`: `TreeBuilder` inside `Transaction atomic:` with an unhandled descendant failure: the
transaction aborts and the region holds nothing new), E-33.6-24 (`interleaving`, M6b: §20.12.2's
long C0 and immediately failing C1, the failure delivered only after C0's establishment, the latency
consequence stated, §20.12.3), E-33.6-25 (`interleaving`, M6b: two schedules of one collection with
different failure sets in one position order, §20.12.4), E-33.6-26 (`sunit`: the §20.13.2
counterexample as a documented example), R-4.22.11-02 (`sunit`: its two tests, E-33.6-14's ordinary
partial progress and E-33.6-15's transactional rollback, R.2).

**Counts.** By form: 20 `sunit`, 30 `interleaving`, no `fault-injection` and no `rust-harness` row
(the fault-injection legs belong to stage-5 rows, R.3; F-34.3-059 has a Rust companion). By primary
stream: WS-F4 17, WS-A10 16, WS-C7 6, WS-T3 5, WS-T4 4, WS-X2 2. By package:
Conformance-ClosedChildren 24, Conformance-TransactionLocal 14, Conformance-Allocation 6,
Examples-ProgrammingModel 6. By half: M6a 41, M6b 9.

#### R.2 Stances on rows, and what R-4.22.11-02 needs

- **R-4.22.11-02** is `passing` on two of its four legs. Its tests exercise neither "ordinary
  partial progress after failure" nor "the corresponding transactional rollback behavior"
  (§4.22.11). M6.0 links E-33.6-14's test — the same recursive pattern with a builder that fails,
  partial progress kept — and a skipping skeleton of E-33.6-15's (`Example15TransactionalRollback`,
  a corpus choice), and sets the row `planned` with a note. The skeleton is what keeps the status:
  `tools/conformance_results.py` makes a row `passing` at the next ingest once every listed test
  passes, at any stage, and keeps its status while one is skipped. WS-C7.1 fills E-33.6-15's test,
  and the row passes again when it does. No re-staging: the row stays at 6.
- **F-34.3-194**'s condition ("once §3.1 item 3 is resolved") names nothing in the specification;
  the row is tested unconditionally (Context; D35, question 6), its broken reference noted for a
  correction of the specification.
- **F-34.3-078** is only partly testable as written. A ManyTalk callback is cancelled only through
  its operation's word (ADR-018 E.4: no handle cancels one invocation), set by the owner's accepted
  request or by a decision derived from an established outcome (E.4), so no member reaches a
  cancellation of its own on a stale view; the provisional cancellation the row can observe is a
  member's acceptance of such a decision ahead of its turn, and the test checks that it determines
  nothing — no grant return, no further cancellation, no outcome — before its establishment (§8.10's
  last paragraph, §20.10).
- **R-20.13.2-01** runs under both executors: the answer does not depend on the physical order
  (I.2), and the reference executor runs C0 first as §20.13.2 asks.
- **F-34.3-089** bounds starvation by a count of the loop's transactions, not by time.
- **F-34.3-091**'s browser leg is WS-E7's (`browser_check.py --attempts`), outside the row's test.
- **F-34.3-084 and F-34.3-105 assert errors** (the administrator's decision of 2026-10-22, recorded
  by WS-A10.2; the WS-D6.1 notes' open item). Neither row's construction is authorized. Only an
  owner, a lease holder or a shared storage's manager may issue a borrow (§4.15.2), and the owner of
  a footprint a transaction lends is the transaction's own process, so an ordinary fork outside the
  transaction cannot borrow the lent footprint (084). The construction both tests rest on — a
  member's allocation lease into a shared region, set against the manager's whole-region borrow —
  names a destination §4.21.2 makes ineligible ("Shared regions, transfer escrow, and
  runtime-protected regions are not eligible under this protocol"). The administrator decided, in
  their words: "resume with F-34.3-084 and 105 unchanged, but conduct on the assertation that they
  must result in an error." The rows stay as they are — the specification, `conformance/matrix.toml`
  and R.1's text unchanged —, and each test keeps its construction and asserts the refusal the
  specification gives at the first step it does not authorize: signalled at once and before
  effect, never a wait or a coordination, the transaction and its members unaffected, its class
  and its independent reason asserted, not a transaction-local grant. 105, and 084's first
  construction (WS-D6.1's): the member's `AllocationRequest into:` the shared region is refused
  at the operation's admission with `OwnershipError` naming §4.21.2, no member starts, nothing is
  allocated, and the manager's whole-region borrow is accepted at once while that transaction is
  still open. 084's second construction (R.1's): an ordinary `TaskScope` fork outside the
  transaction under `BorrowRequest exclusive:` of the footprint a member holds, built from a
  read-write `SharedReference` to a storage the transaction's process manages, is refused with
  `OwnershipError` for the issuer's authority (§4.15.2), the fork never running. The plan's
  entries name the decision in their ambiguity fields.

#### R.3 Rows of earlier stages that gain legs

The four rows WS-D5's round 2 left open for M6 gain legs in their existing classes, and their
`stage5-plan.toml` ambiguity entries are settled: F-34.3-090 (`ConformanceRetryTest`: a second
transaction meeting a member's transaction-local grant retries and commits, neither seeing an
exception, a cancellation or a callback; order `conflictRecoveryAcrossALocalGrant`; A10), F-34.3-181
(`ConformanceTransactionExportTest`: a payload allocated in the parent attempt survives a layer's
abort with its identity, and one allocated inside the layer is refused; X2), F-34.3-184 and
X-27.6.10-03 (`ConformanceTransactionExhaustionTest`: the encoding and the reconstruction failing at
a layer's boundary deliver the layer's reservation in the enclosing attempt; a member's encoding
failing gives its aggregate entry a minimal record while its contribution is discarded and its
grants return; the entry of a layer without its reservation is `ResourceExhausted` before effect;
X2). Kernel tests that pinned M5's staging change with their slices: `TransactionTest >>
testEffectsWithoutATransactionalVariantAreRefused` keeps `parallelCollectTransfer:` and `TaskScope`
refused with §11.9.6's and §10.6's messages and drops `parallelCollect:` (WS-F4.1);
`SharedRegionTest >> testLendingInsideATransactionIsStaged` becomes a lending through a collection's
plan inside a transaction (WS-A10.2, which needs F4.1's collections).
`Example29MinimalFailureUnderExhaustion`'s comment is corrected (WS-C7.1). Every row of stages 1 to
5 is re-run under both executors.

#### R.4 Runtime suites and the exit tests that are not rows

- `Kernel-Tests` gains `NestedTransactionTest` (entry, merge, discard, the reservation, the label
  stack across preemption and migration, the filter and the shadowed redo; the paths that drop open
  layers — B.6's retry, B.7's fatal end, a member's discard, re-execution and doom — leaving only
  the outer boundary's reservation, which a later exhausted export delivers; and the legs C.8's
  model leaves out — a layer's discard restoring an object the outer attempt allocated, owned and in
  a shared region, its quota refunded to a lease the outer attempt has charged, a unit the enclosing
  layer logged restored to its value at the layer's entry), `TransactionalCollectionTest`
  (admission, members, establishment, the delta and the fold, re-execution, doom, nested operations,
  reductions in postorder, the window; the parent reading and writing, after the operation, a
  shared-region object it allocated that a member wrote, and the commit publishing the parent's
  later write; a member writing a predecessor's relabelled allocation; a member's explicit lease
  return taking effect at its establishment; F with C handled and committed with no second
  cancellation, an acceptance re-armed by a forced retry, and F with C handled then an abort by
  another exception, the request delivered after it, E.5; a re-executed member holding its
  position's leases after a deferred return, E.1; a sequential regrant waiting out an ordinary
  waiter's count and dooming its holder at an older transaction's registration, I.5; in M6b, a
  candidate that meets a preceding position's grant waiting for its turn and then performing the
  access, and one whose denial by a later position's grant holds, each callback run once, J.3 and
  D.3) and `FamilyLitmusTest` (opacity in the image: `testNoMemberRunsOnAnInconsistentView`,
  scripted — a head reads `x`, a commit changes `x` and `y`, the head reads `y` and must restart
  before it can observe `x + y ≠ 0` — and unscripted under the soak).
- Rust: `mt-authority` (the layered redo's shadowing, truncation and fold; witness validation; the
  family extension; the deduplicated, bounded retained reads; every read set growing with
  `try_reserve`, a member's and an outer attempt's exhaustion taking F.6's paths), `mt-process`
  (layers, the two ownership predicates and the quota marks, members' records), `mt-heap` (the chunk
  list per label, the relabel stamp, a label open on one worker), `mt-interp` executor tests (a
  member preempted and migrated keeps its chunks; a member's label off its worker after the hand-in,
  the next process on that worker allocating in committed state; abandonment allocation-free under
  the guard; the acceptor's order under every completion order of three members), and
  `mt-conformance`'s `tx_families.rs` (new: a family harness at the tm level from T4.1 — views,
  deltas, establishment validation and extensions on threads, without the interpreter —, and members
  under both executors from F4.1; and D.2's item 3 failing, a harness candidate run on past a
  preceding position's grant — the parking rule switched off, which only the harness can do —
  invalidated after that position's establishment and re-executed with the access permitted, beside
  one whose verdict holds) and `tx_grants.rs`, moved to the local grant forms (I.3), with the
  pending count across a return and the age-ordered registration of waiting transactions (I.5).
- **The model check** (exit): `mt-conformance/tests/family_model.rs` (C.8), (V) included, bounded in
  `cargo test`, the full bound in the gate.
- **Family opacity** (exit): `tx_families::members_never_see_an_inconsistent_view` — members of
  concurrent families keep `x + y = 0` in their view while ordinary writers and transactions move
  the pair, each member checking before it completes, counting a violation —, with a negative
  control that reads the base without the view and must find violations; in the image
  `FamilyLitmusTest`.
- **Strong isolation with families** (exit): `tx_families::readers_never_see_a_family_in_part` —
  ordinary readers never observe a member's or a fold's write before the outer commit, or part of it
  after.

#### R.5 The stage-6 plan

`conformance/stage6-plan.toml` (one `[[row]]` per row, the fields of the stage-5 plan) and
`tools/stage_plan.py --stage 6` with `STAGES[6]`: facilities `nested-transactions`,
`closed-children`, `ordered-establishment`, `witnesses`, `recovery`, `derived-cancellation`,
`structured-outcomes`, `transaction-local-grants`, `transactional-allocation`, `callback-identity`;
packages `Conformance-ClosedChildren`, `Conformance-TransactionLocal`, `Conformance-Allocation`,
`Examples-ProgrammingModel`, `mt-conformance`; streams `WS-T3`, `WS-T4`, `WS-F4`, `WS-A10`, `WS-X2`,
`WS-C7`, `WS-D6`, `WS-E7`; checkpoints P's eight with `callbackStarted`, `collectionAdmitted`,
`leaseGranted`, `leaseReturned`, `scopeJoinParked`, `sharedWriteBeforeAcceptance`, `atomicEntered`,
`atomicBeforeCommit`, `atomicCommitted`, `atomicRetrying`, `atomicAbortIntercepted` and
`atomicRolledBack` — and, added by WS-A10.2, `awaitBeforeAccess`: a queued `SharedStorage` access
passes `#awaitParked` and `#awaitBeforeAccess`, not `#sharedWriteBeforeAcceptance` (ADR-019's notes
of WS-A9.2), so the rows of delayed writes read the writer's performing arrival there.
`tools/tests/test_stage_plan.py` pins `[2, 3, 4, 5, 6]` (A.7).
`docs/maintain/conformance.md` gains "Stage 6 plan" with the harness patterns: naming members for their
roles, and holding a member at a checkpoint it reaches after its naming or after a read
(`#callbackStarted` only by occurrence, K.2); forcing a member's re-execution (a script holds it
after its read while the test writes, so its establishment finds the read stale) and a doom while
the family lives — **the trigger**: the parent reads `trigger` before the operation, a script holds
a member after a read while the test writes `trigger`, and the released member reads `trigger`,
whose version exceeds its `rv`, so its extension finds the parent's retained read stale (E.3); an
established member's stale read alone dooms nothing before the outer commit, since an establishment
revalidates the retained reads only when the member's `rv` exceeds the family's (D.1, step 1);
reading a re-executed member's notes by occurrence; counting establishments through the owner's
`#childEstablished` occurrences.

#### R.6 The gate

`scripts/stage6-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build]`, derived from
`scripts/stage5-gate.sh`, with `tools/tests/test_stage6_gate.py` beside `test_stage5_gate.py`:

```sh
# 1. The reference runs: the plain build (fault-injection tests skip) and the fault-injection build
./target/release/manytalk test --image $OUT/kernel.mtimage --coverage -o $OUT/results.json
./target/fi/release/manytalk test --image ... --filter Conformance-Exhaustion --filter Example29 \
    --coverage -o $OUT/results-fi.json
# 2. The Rust rows and companions
MT_RESULTS=$OUT/rust.json cargo test -p mt-conformance --test ledger_rows --test lease_rows \
    --test tx_rows
# 3. The soaks: stage 5's selection plus M6's suites; the fault-injection build's over every suite
#    that injects; the Rust rows over N seeds into the soak's file
./target/release/manytalk test --image ... --parallel --seeds 1..$N <stage 5's filters> \
    --filter NestedTransactionTest --filter TransactionalCollectionTest --filter FamilyLitmusTest \
    --coverage -o $OUT/results-soak.json
./target/fi/release/manytalk test --image ... --parallel --seeds 1..$N <stage 5's fi filters> \
    --filter NestedTransactionTest --filter TransactionalCollectionTest \
    --coverage -o $OUT/results-fi-soak.json
MT_RESULTS=$OUT/results-soak.json MT_SOAK_SEEDS=$N cargo test -p mt-conformance --test ledger_rows \
    --test lease_rows --test tx_rows
# 5. The exit tests that are not rows, release build: the model check at its full bound
cargo test --release -p mt-conformance --test tx_stress --test shared_cells --test tx_grants \
    --test tx_families --test family_model
# The interleaving rows over reference seeds 1..300
./target/release/manytalk test --image ... --seeds 1..300 --filter Conformance-Transactions \
    --filter Conformance-SharedAccess --filter Conformance-SafeCallables \
    --filter Conformance-ClosedChildren --filter Conformance-TransactionLocal \
    --filter Conformance-Allocation --coverage -o $OUT/results-interleavings.json
python3 tools/stage_plan.py --stage 6 --check      # and --stage 5, 4, 3, 2
python3 tools/conformance_sync.py --check
# 4. Both executors, every row of stages 1 to 6 (277), every test over N seeds: stage 5's count
#    (227) as a dry run, then the gate, which writes the matrix only when every step before passed
python3 tools/conformance_results.py <the files> --stage 5 --require-mode reference,parallel \
    --require-soak $N --dry-run
python3 tools/conformance_results.py <the files> --stage 6 --require-mode reference,parallel \
    --require-soak $N
```

The soak selection is stage 5's (`Conformance-` already selects the two new packages) with M6's
runtime suites; `test_stage6_gate.py` fails when a row's test of stages 1 to 6, an R.4 suite or a
class with an injection test falls outside the selections. The new tests run under
`MANYTALK_GC_STRESS` in both executors before their streams merge. **M6's exit** is this gate at
`--seeds 1000`, `manytalk test --parallel --timeout 120` with the counts of `manytalk test`, the
browser checks including the family leg of `--attempts`, the model check at its full bound, and Q's
measurements recorded.

### S. Streams, rounds and slices

M6 is size L. No measurement precedes M6.0 (no layout here waits for one, unlike WS-T2.0 before
M5.0), and the model check runs in round 1, before any member executes ahead (the risk register).

**Slice M6.0, vocabulary** (integrator): A.1–A.7 and nothing that behaves differently — `mt-process`
(`Layer`, the extended `LayerMarks`, `MemberLink`, the record's and the process's new fields,
`mt_process::family`'s types, `NestedBoundary`, `ChildBoundary`, `WaitReason::Turn` and
`ReExecute`'s turn wait, the witness log's verdict entries, tracing), `mt-authority` (the signatures
of A.3, bodies left to the streams; `AuthorityContext.family`, `None` everywhere; `VerdictEntry` and
`Decider`, every verdict path answering `Own` or `External` until A10.1), `mt-ledger` (A.4, the
scope record's fields unset, `ChildRecord.derived_cancel` removed), `mt-core`
(`FaultOperation::NestedEntry`), `mt-heap` (A.5, built: the chunk list per label, the relabel stamp,
the nested first chunk and the one-worker assertion, none of it observable by M5), `mt-interp` (the
`families` and `atomicNestedRun` stubs, the declared `fun_in_attempt` slots, `--speculation-window`,
`TxHooks`' two new signatures with `mt-tx`'s bodies, A.6), `mt-tx` (the registration), the corpus
skeleton of `atomicNested:` and its comments, `corpus/PRIMITIVES.md`, `STAGES[6]` with an empty
`stage6-plan.toml` and `test_stage_plan.py` pinning `[2, 3, 4, 5, 6]`, the matrix's fields with the
skipping skeleton of E-33.6-15's test (A.7, R.2), and the amendments below. *Verifies*:
`scripts/check.sh` green; both suites' counts unchanged; `NativeKind` at 48 bytes; `manytalk
inspect` unchanged (no layout change); `mt-heap`'s property test and ADR-019's attempt tests
unchanged; the `Plain` benchmark within noise (ADR-019 C.1).

**Round 1** (M6a, J.1):

- **WS-T4, the family TM.** Owns `mt-authority` (`tm.rs`: the layered redo, the frozen views and
  their index, the read path through a view, witness logs — datums and verdict entries — and their
  validation, member and family extensions, the retained reads' deduplication and bound),
  `mt-conformance` (`tx_families.rs`, `family_model.rs`, the `tx_stress.rs` additions, the companion
  of F-34.3-059 in `tx_rows.rs`), `FamilyLitmusTest`. Slices: **T4.0** the model check (C.8), (V)
  included, against this record, independent of the code; **T4.1** the layered redo (`put_layered`,
  `truncate_to`, `fold_above`) merged first, then the frozen view, the head's read path through D,
  the members' `rv` and extensions, the family extension and invariant (I), the fold's application
  of D and the outer commit after it — verified at the tm level by `tx_families.rs`'s family
  harness, which drives views, deltas, establishment validation and extensions on threads without
  the interpreter; the harness's executor legs need members and are F4.1's. The view's construction
  in `transactions.rs`'s `tx()` merges through WS-T3.
- **WS-T3, layers.** Owns `mt-process` (`attempt.rs`'s layers, the two ownership predicates and the
  quota marks; `frame.rs`'s `NestedBoundary`), `mt-interp` (`transactions.rs`: `atomicNestedRun`,
  the nested boundary's phases, the label stack in `attach_attempt` and `detach_attempt`;
  `exec.rs`'s owned-write path with the filter per layer; `unwind.rs`'s stop at a nested boundary),
  the methods `atomicNested:` and `privateAtomicNested:` of `Transaction` with their comments, and
  `NestedTransactionTest`. Slice **T3.1**: B.2 and G over T4.1's layered redo, on ADR-019's hooks as
  built — the export's recipient the record's id, the reconstruction outside the attempt, each
  layer's reservation kept in its `Layer`, secured and spent through M6.0's hook signatures and
  allocated outside the attempt until X2.1 (F.5) —, which X2.1 then corrects to the layer's label,
  the enclosing layer's chunks and arming at delivery.
- **WS-A10, transaction-local grants for families.** Owns `mt-authority` (`grants.rs`, `tables.rs`,
  `context.rs`'s family, `barrier.rs`'s and `boundary.rs`'s verdict recording,
  `grants/access_queues.rs`, the storage marks of `cells`), `mt-interp` (`local_grants.rs`,
  `primitives/ownership.rs`'s returns, `plans.rs`, `allocation.rs`'s leases and temporary
  footprints), `mt-facilities/src/shared.rs`, `mt-ledger/src/leases.rs`, `tx_grants.rs`,
  `SharedRegionTest`'s lending case. Slices: **A10.1** from M6.0, beside T4.1 and T3.1: the family
  and the decider in every verdict and the verdict entries recorded at every check D.3 lists, the
  local grant forms over shared storage, the pending count with its release by the re-executed
  access and the age-ordered registration of waiting transactions, the shared epoch's flush, and
  `tx_grants` on them (I.1, I.3–I.5, I.7); **A10.2** after F4.1: plans' grants inside attempts,
  their returns at establishment and abandonment, a member's deferred return, allocation leases and
  temporary footprints in transactions (H.2, H.5, H.7, I.6, I.8).
- **WS-F4, transaction-compatible structured operations.** Owns `mt-interp` (`structured.rs`'s
  transactional admission, join and delivery; `families.rs`: the member lifecycle, the acceptor,
  establishment, re-execution, doom and abandonment; `executor.rs`'s member settlement and
  readiness; `invocations.rs`; `primitives/concurrency.rs`'s `give_process_object`, which takes a
  member's preallocated `Process` object; `actor_diagnostics.rs`'s `waitChains` edge for `#turn`),
  `mt-sched` (`scheduler.rs`: drivers requested at an establishment, `helper_hint` ignoring
  `#turn`), `mt-process` (`family.rs`, `frame.rs`'s `ChildBoundary`, and `lib.rs`, through which
  T3's and A10's process fields merge), `mt-ledger` (`scopes.rs`: transactional records, the derived
  decision, the new position states), the registry rows of `collectionRun`, `reductionRun` and
  `callbackLeaseGranted` (`mt-facilities/src/lib.rs`, the registry file, WS-F4's in M6; WS-A10's
  rows of `leaseTemporaryFootprints` and `leaseReturn` merge through it),
  `TransactionalCollectionTest`, `TransactionTest`'s staged assertion. Slice **F4.1**: D — D.2's
  item 3 included, which no head fails —, E, F.1 and F.3, H with serial readiness, nested operations
  and reductions, built over T4.1 and merged after T3.1 and A10.1 — it reads
  `AuthorityContext.family` at materialisation, and its `ChildBoundary` arms merge through T3's
  `transactions.rs` and `unwind.rs` —, with `tx_families`' executor legs.
- **WS-X2, failure across child boundaries.** Owns `mt-tx` (`export.rs`: reservations per layer,
  arming at delivery, the member's recipient and report label), `mt-facilities/src/failure.rs`,
  `mt-interp/src/primitives/exceptions.rs` (the layer's resumption). Slice **X2.1**, after F4.1 and
  beside A10.2: F.2, F.5's placement and arming, and F.6, correcting the layer's recipient and
  reconstruction over T3.1's boundary and adding the member's over F4.1's, with the legs of
  F-34.3-181, F-34.3-184 and X-27.6.10-03 (R.3).
- **WS-C7, corpus and examples.** Owns `Examples-ProgrammingModel`'s new examples and `Example29`'s
  comment, `docs/understand/programming-model/`, the class comments of `Transaction` (after T3.1, whose methods
  are T3's) and of `Collection`'s parallel protocol (the staging text and §20.12.3's latency
  consequence), `docs/learn/getting-started.md`'s transactions section, `docs/use/compatibility-plan.md`.
  Slice **C7.1**: examples 4, 15 and 26 — 15 filling M6.0's skeleton —, R-4.22.11-02's legs.
- **WS-D6, conformance harness.** Owns `STAGES[6]`, `conformance/stage6-plan.toml`,
  `corpus/Conformance-ClosedChildren` and `Conformance-TransactionLocal` (new), the additions to
  `Conformance-Allocation`, `-Transactions`, `-Schemas` and `-Exhaustion`, `docs/maintain/conformance.md`'s
  "Stage 6 plan". Round 1: the plan — its ambiguity entries recording D35's decisions 8 to 10 at the
  rows they touch — and every row's test written as the specification demands, skipping with `needs
  <slices> (ADR-020 S)` until those slices merge.

**Round 2** (M6b, J.2–J.5):

- **WS-T4**: **T4.2** the candidate's view without D, its witness log with datums, D.2's validation
  by datum, promotion's validation, and `tx_families` with candidates and D.2's item 3 failing.
- **WS-F4**: **F4.2** the window, candidates' completion and establishment, invalidation and
  re-execution, promotion at a safepoint, the turn wait at a nested admission and at a preceding
  position's grant (J.3), forced schedules; **F4.3** Q's measurements on M6's merged tree, on a
  quiet machine, reported to the administrator, who sets the scaling target from them (D35, question
  7: "Measure first"); no gate or slice depends on a target.
- **WS-C7**: **C7.2** examples 24 and 25 with their narratives.
- **WS-E7, web tools**: **E7.1** N.2 — families in the provisional-attempts view, `browser_check.py
  --attempts`' family leg, `web/embed.py`, `docs/use/web-tools.md`, ADR-008's note.
- **WS-D6, round 2**: every row green under both executors, under `MANYTALK_GC_STRESS` and over 300
  reference seeds; the ambiguities reviewed against the slices' notes; `scripts/stage6-gate.sh` and
  `tools/tests/test_stage6_gate.py`.

**Round 3** (integrator): the merges, the 1000-seed soaks and the gate (R.6), Evidence (Q), the
browser checks, and M6's close in README, roadmap, architecture and CHANGELOG.

**Shared files and the order of integration.**

- `tm.rs` is WS-T4's; T4.1's layered redo merges first in round 1, and T3.1 and F4.1 rebase on it.
- `transactions.rs` and `unwind.rs` are WS-T3's: T4.1's view construction in `tx()` and F4.1's
  `ChildBoundary` arms merge through T3, reviewed by T3; X2.1 changes the hooks' bodies in
  `export.rs`, not their call sites.
- `structured.rs`, `executor.rs`, `families.rs`, `invocations.rs`, `primitives/concurrency.rs`,
  `actor_diagnostics.rs` and `mt-sched` are WS-F4's; A10.2's grant installation inside attempts
  reaches `admit_positions` through `plans.rs`, A10's, and merges after F4.1.
- `grants.rs` and `context.rs` are WS-A10's: A10.1 merges before F4.1 reads
  `AuthorityContext.family` at materialisation.
- `attempt.rs` and `mt-process/src/lib.rs`: M6.0 declares every field; T3 owns the layers' code, F4
  the member link's and `lib.rs`, T4 the witness's, A10 the process's pending registration.
- `mt-heap` is M6.0's (A.5); a later change goes through the integrator.
- `Transaction.class.st`: T3.1 adds `atomicNested:` and `privateAtomicNested:` with their method
  comments; WS-C7 rewrites the class comment after T3.1 has merged.
- `Kernel-Tests`: `NestedTransactionTest` is WS-T3's, `TransactionalCollectionTest` WS-F4's,
  `FamilyLitmusTest` WS-T4's.
- **The critical path** is M6.0 → T4.1 → T3.1 → F4.1 → A10.2 → C7.1 and D6's rows. Round 1 is
  therefore mostly serial: its parallelism is T4.0 and D6's skeletons throughout, A10.1 beside T4.1
  and T3.1, and X2.1 beside A10.2.

**What each slice verifies**, beside its own unit and executor tests:

| Slice | Verifies |
|---|---|
| M6.0 | `scripts/check.sh` green, suite counts unchanged, `NativeKind` 48 bytes, no layout change, `mt-heap`'s property and attempt tests unchanged, the `Plain` benchmark within noise |
| T4.0 | the model of C.8 explores its bound with (I), (O), (E), (S) and (L) holding; a seeded defect (a candidate reading D, an establishment without base-read validation, a family `rv` raised without revalidating R_est) is found; (V) holds, and a candidate run on past a preceding position's grant with D.2's item 3 skipped is found |
| T4.1 | the layered redo's unit tests (shadow, truncate, fold, write-back order); `tx_families`' family harness at the tm level — views, deltas, establishment validation, the family extension and invariant (I), the fold's application of D |
| T3.1 | F-34.3-219 to F-34.3-223 (222's placement with X2.1); the two ownership predicates and the quota marks; a layer's chunks across preemption and migration; the filter per layer; discard allocation-free under the guard; an internal retry, an abort and a fatal end with a layer open — and, with F4.1, a member discarded, re-executed or doomed with one open — leaving no reservation root under `MANYTALK_GC_STRESS`, the outer boundary's still delivered by a later exhausted export |
| F4.1 | F-34.3-004, 043, 062, 063, 065, 102, 168, 169, 194, C-6-005, and T4's F-34.3-059, 060, 061 and 066, which need members; R-20.13.2-01 with A10.2; `tx_families` with members under both executors; `TransactionalCollectionTest`; heads' verdict entries hold (item 3); the stage-5 suites unchanged |
| A10.1 | `tx_grants` on the local forms; verdicts with the family (a sibling's `OwnershipError`, an external `Coordinate`); the pending count across a return, released after the re-executed access; the age-ordered registration (a transaction waiting on a loop of younger transactions' grants performs at the next return); the shared epoch at `establish_local_grant`; the decider of every verdict, and an entry recorded at each check D.3 lists |
| A10.2 | F-34.3-025, 080 to 089, 091, 105, 135, R-34.3-01, R-20.13.2-01; F-34.3-090's grant leg; a member's deferred return |
| X2.1 | F-34.3-103, C-6-006; F-34.3-181's, F-34.3-184's and X-27.6.10-03's child legs in the fault-injection build; arming at delivery (a retried export leaves the reservation unarmed); a member's description relabelled into the parent at its establishment; T3.1's layer-dropping paths again in the fault-injection build, with the layers' reservations in their enclosing chunks |
| C7.1 | E-33.6-04, 15, 26 with narratives; R-4.22.11-02's legs |
| D6.1 | the plan checked against the matrix; every skeleton skipping with its slices named |
| T4.2 | `tx_families` with candidates and D.2's item 3 failing; datum validation's unit tests |
| F4.2 | F-34.3-003, 058, 064, 078, 138, 139, R-20.11-01; a candidate parked at a preceding position's grant, and one whose denial by a later position's grant holds |
| F4.3 | Q.1's and Q.2's measurements in Evidence, reported to the administrator for a target (D35, question 7); none to meet |
| C7.2 | E-33.6-24, E-33.6-25 with narratives |
| E7.1 | `browser_check.py --attempts`' family leg |
| D6.2 | every row green; the gate as one command |

Every slice keeps `scripts/check.sh` green and both executors' suite counts equal, runs its new
tests under `MANYTALK_GC_STRESS` in both executors and over at least 100 parallel seeds before it
merges, and carries its documentation: rustdoc, class comments, `corpus/PRIMITIVES.md`, the
CHANGELOG line and the roadmap's progress. The administrator's session rules apply to every slice:
no fixed `sleep` waits — a long command runs in the foreground under a time limit or in the
background until its completion is notified —, and a machine is quiet for a measurement when total
CPU usage (user plus system in the second sample of `top -l 2 -n 0 -s 2`) is below 5 %, not by its
load average.

## Consequences

- Inside a transaction, `parallelCollect:`, `parallelDo:`, `parallelReduceFixed:initial:` and
  `parallelReduce:initial:` run as closed children with their plans, their transaction-local grants
  and their allocation leases; task scopes, transfer collections and every effect without a
  transactional variant stay refused. `Transaction atomicNested:` gives a synchronous closed child
  whose failure is reconstructed in the enclosing attempt.
- A member's writes and allocations become visible only with the outer commit; a failed or cancelled
  member contributes nothing but its witness, and its failure reaches the parent as the operation's
  aggregate. An established outcome that loses its justification retries the whole transaction,
  which trades throughput under contention for a witness model built from version checks, datum
  comparisons and one retry path.
- M6a's members run one after another, so a transaction gains no parallelism inside it until M6b;
  after M6b the owner's establishment rate bounds it (Q.2). A later member's failure is reported
  only after every earlier member is established (§20.12).
- A sibling's access to a footprint lent to another member is `OwnershipError`, whatever the
  physical order; an external access waits for the grant; another transaction retries and waits, an
  older waiting one keeping younger ones from re-granting the footprint (I.5). A member may return a
  transaction-local lease explicitly; the return completes at its establishment (H.7).
  Transaction-local grants over shared storage leave its orecs alone.
- A member's authority verdicts follow logical order (D35, question 10): its witness records each
  one its evaluation depends on, its establishment checks them against its actual entry state, and
  in M6b a candidate that meets a preceding position's grant waits for its turn rather than act on a
  verdict E_i would not give; external authority stays the authority then applicable.
- `ChildRecord` loses its unused `derived_cancel`; `ScopeRecord` gains the transactional flag and
  the derived decision; `NativeKind` gains two frame kinds within its 48 bytes; ADR-015 gains
  hand-over H9; `mt-heap` keeps a chunk list per label; no object or image layout changes, and
  images need no rebuild for M6.
- R-4.22.11-02 is `planned` from M6.0 until its transactional leg passes.

## Evidence

No spike precedes this record: no layout decision waits for a measurement. The costs it relies on
are ADR-019's (D.9): an empty transaction 1.0 µs, a read-set entry 2.8–3.9 ns, a redo write 9–15 ns,
an internal retry 0.12 µs plus 3.1 ns per undo entry, an export 13.6–15.8 µs — and ADR-018 G.5's per
invocation overhead of at most 1 µs. Q.1 lists what M6 records at its close, and Q.2 what F4.3
reports for the target the administrator sets after it (D35, question 7).

**Q's measurements (WS-F4.3, 2026-10-22).** Release builds of WS-F4.3's part 1 (cf05b81, the
relabel's merge), the M4 Max of ADR-011's Evidence, every section from a quiet reading (below 5 %)
under the measuring lock; the bench `mt-conformance/benches/family_costs.rs`. The method, every
table, the profiles and the threats are in `crates/mt-conformance/benches/RESULTS.md` ("ADR-020
Q"); WS-F4.3's implementation notes say what part 1 changed.

*Q.2's report: the speed-up over the inline loop of G.5's program from one invoking transaction*
(medians of 3; K = 200 000, 100 000 and 10 000 bodies; M4's operation outside a transaction for
comparison):

| body | operation | 1 worker | 2 | 4 | 8 | 15 |
|---|---|---:|---:|---:|---:|---:|
| 1 µs | window 16 (the default) | 0.39× | 0.50× | 0.58× | 0.29× | 0.28× |
| | window 0 (M6a's serial readiness) | 0.36× | 0.27× | 0.20× | 0.15× | 0.14× |
| | M4, outside a transaction | 0.69× | 1.21× | 2.30× | 3.29× | 4.49× |
| 10 µs | window 16 | 0.82× | 1.45× | 2.44× | 2.17× | 1.78× |
| | window 0 | 0.81× | 0.67× | 0.59× | 0.57× | 0.54× |
| | M4 | 0.92× | 1.84× | 3.62× | 6.73× | 10.23× |
| 100 µs | window 16 | 0.96× | 1.87× | 3.67× | 6.38× | 7.95× |
| | window 0 | 0.98× | 0.89× | 0.91× | 0.90× | 0.89× |
| | M4 | 0.98× | 1.95× | 3.92× | 7.44× | 12.00× |
| 10 µs, full conflict (50 000 bodies, each incrementing one counter) | window 16 | 0.40× | 0.65× | 0.53× | 0.46× | 0.46× |
| | window 0 | 0.78× | 0.64× | 0.60× | 0.57× | 0.54× |

A member's overhead on one parallel worker, (elapsed − the inline loop) / K, under the default
window: 2.10 µs with 1 µs bodies, 2.32 µs with 10 µs bodies, 4.1 µs with 100 µs bodies (±1 µs:
10 000 invocations timed in milliseconds), and 1.53 µs with an empty body, against 0.54 µs for
M4's invocation (window 0: 1.92 µs).

The bound is the one Q.2 named, the operation's owner establishing in order — and its rate falls as
workers are added, because its establishments take the locks every worker's members take too (the
chunk table's, the open-label map's, the ledger's, the world's family map, the scheduler's):
profiled with 1 µs bodies, the owner's acceptor holds 64 % of the sample periods on 4 workers and
81 % on 15, the workers waiting for work 6 % and 72 % of theirs: the operation advances a member
every 2.3 µs on 4 workers and every 4.9 µs on 15 — about 430 000 and 200 000 members a second —,
the owner busy for 1.5 µs and 4.0 µs of it. Under full conflict every candidate re-executes, so the
window is never faster than serial readiness.

*Q.1's measurements*, in brief (the tables in `RESULTS.md`):

| Q.1 item | measured |
|---|---|
| closed-child bookkeeping | an empty `atomicNested:` costs 0.9 µs over the bare block inside an attempt, a flattened `atomic:` 0.63 µs; a layer's write is undo-logged for 3 ns more than the filter's hit, and a discarded layer's replay is below 3 ns an entry; a member with an empty body costs 1.5 to 2.0 µs, 0.9 to 1.4 µs more than M4's invocation |
| the acceptor | an establishment's tm work: 12 ns, plus 7.5 ns per read-set entry, 4.4 ns per redo entry, 2.3 ns per undo entry, 1.0 ns per verdict entry and 9 ns per candidate datum; the fold 6 ns per retained read or redo entry (315 µs for 4 096 members); a family extension 4.1 to 4.5 ns per retained read |
| conflict recovery | a re-execution costs its wasted execution again plus about 2 µs (13.8 µs a member with 10 µs bodies, 20.2 µs with 16 redo entries, 108.6 µs with 256); a doom costs the work it discards and nothing measurable beyond it (within the milliseconds' spread), whatever the members established and their redo entries |
| the read path inside a member | against an ordinary read of a `SharedStorage` cell (240 ns a loop iteration): own redo −9.5 ns, D −2.5 ns, P −1.0 ns, the base +19.5 ns, an outer attempt's read +5 ns (medians over eight environment sizes) |
| the authority witness | a verdict entry's record 16 ns, its filter's drop as much (a SipHash per entry); a datum's record 3.3 ns; D.2's item 3 0.5 ns and item 2 3.5 ns per entry; a candidate parked at a preceding position's grant costs 15 µs (one worker) to 18 µs (15 workers) more than one the window lets run on, how often it parks given by construction, not counted; the share of checks on the slow path not measured (WS-F4.3's notes, departure 1) |
| the heap's and the witness's share | a relabel 29 to 45 ns per member whatever the parent's list holds, a discard 23 ns; a member's first chunk of 128 words keeps 102 unused (816 bytes) until the next collection; R_est holds one entry per input read, 16 for 2 000 members reading the same 16 |

## Amendments to earlier ADRs (for the integrator, with slice M6.0)

- **ADR-002.** Every verdict takes the accessing context's family (`AuthorityContext.family`, I.1):
  a transaction-local grant admits its holder and delegates, answers `OwnershipError` to the rest of
  its transaction and `Coordinate` to external executions; a transaction-local exclusive grant over
  a `SharedStorage` marks its `STATE` and leaves its orecs `Unlocked` (I.3); a member's explicit
  return of a transaction-local lease completes at its establishment (H.7); every verdict answers
  its decider, and a member's verdicts are witness entries (D.3).
- **ADR-003.** The ledger still keeps no attempt record; `ScopeRecord` gains `transactional` and the
  derived decision (E.4), its positions `complete` and `reexecuting`, its oops the members'
  `Process` objects (A.4); `ChildRecord.derived_cancel` is removed — external and derived
  cancellation stay apart, the derived one on the operation (hook 5 of ADR-006 as M6 builds it);
  `WaitReason::Turn`; the member's and the layer's boundary frames; a member's settlement after its
  establishment (H.3).
- **ADR-006.** "Closed children (§20)" is completed by this record, Proposed: a nested attempt per
  child with its own undo segment, redo layer, read set and chunks, as that section proposed, but
  with an `rv` per member instead of "sharing the family `rv`" — each member's starts from the
  family's, which only an extension that revalidated the retained reads raises (C.4–C.5); the read
  order refined — a head reads the established predecessors' delta, a candidate none, each execution
  one frontier, instead of tagging each base read with the frontier at read time (C.3); the acceptor
  in the owner's join (D.1); validation of a candidate's reads against the predecessors' writes by
  datum identity and of every member's base reads against the current versions (D.2); the minimum
  witness with an entry per authority verdict instead of the authority-plan epoch (D.3; D35,
  question 10); invalid candidates discarded and re-executed with the same `Process`, failures
  encoded before the discard and delivered as descriptions, derived cancellation only after
  establishment, as proposed. Its open question 2 is answered by E.3, decided (D35, question 1):
  whole-outer-attempt retry as the only recovery of an established outcome. "Transaction-local
  grants set `Granted(lease)`" holds no longer for shared storage (I.3), and "an external
  transaction uses its own retry (older attempt wins)" becomes, by default, a retry and wait in
  which a meeting transaction never dooms the holder and an older waiting transaction keeps younger
  ones from re-granting (I.5).
- **ADR-008.** `diag.attempts` gains the families and N.1's fields, and `diag.grants` the
  `#transactionLocal` mark (I.8); `lifecycle.*` still shows no attempt, member or transaction-local
  grant (N.2).
- **ADR-011.** A.1's runtime-internal checkpoints gain P's eight; B.1's wait reasons gain `Turn`,
  which a candidate's access also waits on (J.3); F.3's non-resumable kind `Boundary` covers a
  layer's reconstruction; the reference executor's seeded decisions order members as any processes
  (K.1).
- **ADR-013.** A plan admitted inside an attempt grants transaction-locally (H.2); one `under:` per
  operation is unchanged.
- **ADR-015.** §2's table gains **H9, closed-child families**: a member's record handed to its
  family's slot and back — its labels detached from its worker first (B.4) —, and the frozen parent
  view published to the members, through the family's lock — a release by the giving side and an
  acquire by the receiving side, once per hand-over —; the frozen view is immutable while shared and
  its oops are atomic words that only the collector writes, during the world stop (M). §4's modes
  are unchanged: a member runs in `InAttempt`.
- **ADR-016.** The export at a member's or a layer's boundary reads in that child's view, and its
  reads join the child's read set and witness; a member's description is allocated under a report
  label that its establishment relabels into the parent's (F.2).
- **ADR-017.** None in substance: a turn's transaction runs transaction-compatible operations as any
  process does (H), and §14.4's rules hold through H.2 and I.6.
- **ADR-018.** E.2's per-position states gain `complete` and `reexecuting`, and the lock-free
  success settlement of WS-A7.3's notes (`settle_succeeded`) is not used for a transactional
  operation's members (H.3); F.2–F.4 inside attempts (H.2–H.4) — F.3's lazy `Process` object
  becomes, inside an attempt, one allocated at admission in the parent attempt's chunks, the native
  process still materialising when the invocation starts (B.5) —; B.2's `Holder::Invocation` holds
  transaction-local grants (H.2); B.3's acceptance inside an attempt grants transaction-locally
  (H.2); E.4's word gains the derived decision (E.4); E.5's join inside a transaction consumes its
  owner's accepted request as M4's does and notes it in the attempt record, which a retry re-arms
  (E.5); G.1's readiness by window, and drivers requested at an establishment (K.4); G.4's re-armed
  native process stays with a member that waits for its turn, as with any parked invocation, and the
  `Process` object created only when observed stays not taken; A9's default leases and C.7's
  temporary footprints inside transactions, the latter over the transaction's own leases only (H.5);
  D.3's settlement order for members (H.3); D.4 row 3's transactional half (F.5).
- **ADR-019.** B.3: the record's new fields (A.2). B.5 step 1 is built (C.6). B.6's triggers gain
  the doom (E.3), and its retry performs the root's `wait` (A.2). B.6 and B.7: a rollback that drops
  open layers restores no reservation (F.5), and one that is not the cancellation's own re-arms a
  request a join of the attempt consumed (E.5). B.8: a process attaches its record's labels in order
  (B.2), and a member detaches them before its hand-in (B.4). B.11 is resolved by B.2–B.5, with one
  departure: a layer and a member get boundary frames of their own instead of the `AtomicBoundary`
  phases, so the outer boundary's step needs no branch on depth. C.2: ownership becomes two
  predicates over the record's labels — any label bypasses the TM, only the innermost skips the undo
  entry —, quota charges coalesce per layer, and the undo filter is cleared at every layer's entry
  and exit (B.2). C.2 and J.7: an attempt's allocations are owner-only for the record whose label
  they carry; a family's writes to an object of the parent's labels stay in the delta and are
  applied in place at the fold, and a relabel bumps the worker's stamp (C.6, A.5). D.3: the read
  path through the family's view, the candidate's datum and every member's verdict entries (C.3,
  D.3); F.3's `ReExecute` frame gains the turn's wait (J.3); D.5 is unchanged, its read-only
  shortcut sound after a fold (C.6). D.6: "from M6 a transaction-local grant" marks no orec
  `Granted`, the verdict suspending or coordinating the access before any orec is read (I.3). F.3:
  verdicts know the family (I.1); a meeting transaction never dooms the holder, an older waiting
  transaction constrains a younger one's reacquisition, a younger holder's sequential regrant
  included, and a regrant waits out an ordinary waiter's count (I.5); a region's pending count
  outlives the return and is released by the re-executed access (I.5); the shared epoch at
  `establish_local_grant` (I.7). G is superseded for collections and reductions (H.1, H.7). H.1: the
  class `Staged` is retired once `leaseTemporaryFootprints` lifts (O). H.3: an explicit return of an
  ordinary lease stays refused, a member's transaction-local lease returns deferred (H.7). H.4: a
  child's registrations join its parent's in logical order (L.2). L.2 step 3 is built (D, E.3). L.3:
  the witness validation precedes the use of a member's description (F.2). A.6 and L.7: a
  reservation per layer, kept in its `Layer` and passed to `deliver_reserved` by its boundary —
  `reserve_failure` answers the reservation, `reconstruct` takes the one it spends,
  `Process.reserved_failure` stays the outer boundary's —, armed at delivery, `descriptive` taking
  the origin from the `Export` (F.5). L.8: the child legs (R.3). M: the roots gain the families, the
  layers, the witness logs and the root's wait, and a member's chunks — its report label's included
  — are discarded at its establishment or abandonment (M). N: N.1's fields. P: P's names.

## The administrator's decisions (D35, 2026-10-21)

The administrator decided the ten questions on 2026-10-21 (D35): questions 1–6, 8 and 9 as this
record proposed them, question 7 otherwise, and question 10 with their own answer, which D.2–D.3 and
J.3 build in.

1. **Whole-outer-attempt retry** (E.3; ADR-006's open question 2) as the only recovery of an
   established outcome, with the re-execution of members not yet established (E.1) as the only
   partial recovery. *Decided*: yes, as proposed; M8 can still add partial recovery behind it.
2. **The receiver of `atomicNested:`** (a corpus choice, G.1). *Decided*: `Transaction
   atomicNested:`.
3. **The M6a/M6b split** (J). *Decided*: two rounds — serial members with 41 rows first, then ahead
   execution with the other nine.
4. **The model-check tool** (C.8). *Decided*: `stateright`, with C.8's targeted tests for what no
   model of the protocol covers.
5. **Progress between transactions over transaction-local grants** (I.5). *Decided*: (a) — a
   transaction that meets a grant never dooms its holder, an older waiting transaction keeps younger
   ones from re-granting the footprint — a younger holder's own sequential regrant included, which
   dooms that holder —, and a regrant waits out an ordinary waiter's count.
6. **Re-staging** (R.2). *Decided*: none; F-34.3-194 is tested unconditionally, and its broken
   reference ("§3.1 item 3") is noted for a correction of the specification.
7. **The scaling target** (Q.2). *Decided*: "Measure first" — no target now; the administrator
   decides one after WS-F4.3 has measured. No gate or slice depends on a target: F4.3 measures and
   reports the measurements Q.2 names. *Set* on 2026-10-23, after WS-F4.3's measurements: "Ratify,
   levers to M7" — G.5's 100 µs bodies inside one transaction at least 7× the inline loop on 15
   workers under the default window (measured 7.95×), no target for finer bodies; Q.2's levers,
   WS-F4.3's unfixed bottlenecks and M4's quadratic footprint registration ("With M7's baseline") go
   to M7's §34.4 baseline (Q.2).
8. **Temporary footprints inside transactions** (§4.23.8; H.5). *Decided*:
   `leaseTemporaryFootprints` over the transaction's own leases only; over an ordinary lease it
   signals `TransactionEffectError`.
9. **An explicit return of a transaction-local lease** (§4.11.5's last sentence, §4.16.1, §16.6;
   H.7). *Decided*: the deferred return, completing at the member's establishment. *Withdrawn for the
   Foundation's 0.10.0*, whose §4.16.1 forbids the return (H.7 as amended).
10. **Authority in the witness** (§16.7.6's "authority and boundary checks", §16.7.7, §16.7.9's
    "relevant authority and lifetime conditions"; D.3). *Decided*, in the administrator's words: "A
    child's witness records each authority verdict on which its evaluation depends. At
    establishment, validate those verdicts against the authority that would apply at their
    corresponding evaluation points, starting from the child's actual entry state. A differing
    verdict invalidates the candidate." This replaces both ADR-006's authority-plan epoch and the
    "no epoch" this record had proposed: verdict entries (D.3), D.2's item 3, and J.3's parking of a
    candidate at a preceding position's grant. Asked whether verdicts that external authority
    decides are rechecked at establishment too, the administrator answered the same day: "No,
    recording a verdict need not make it an establishment-time revalidation obligation." An external
    entry therefore holds as recorded (D.3): it is the authority then applicable (§20.13.3), not
    part of the entry state (§16.7.2).

**A later decision, F-34.3-084 and F-34.3-105** (2026-10-22, during round 1; R.2, the WS-D6.1
notes' open item). Writing WS-A10.2's brief, the integrator found that no construction the
specification authorizes reaches either row: 105's, and 084's as WS-D6.1 wrote it, rest on a
member's allocation lease into a shared region, which §4.21.2 makes ineligible, and R.1's 084, an
ordinary fork outside the transaction borrowing the footprint a member holds, is no borrow its
issuer may make (§4.15.2). Asked how to proceed, the administrator decided: "Please resume with
F-34.3-084 and 105 unchanged, but conduct on the assertation that they must result in an error." The
rows stay as they are — the specification, `conformance/matrix.toml` and R.1's text unchanged —, and
each test keeps its construction and asserts the error it meets, signalled at once and before
effect, never a wait: R.2's stance, which WS-A10.2 built (its implementation notes, departure 8).

Stream defaults, standing (D35); a stream may revisit one without the administrator when a slice's
measurement or test says so:

11. The window (J.2): 16 positions ahead of the frontier, the drivers' claim chunk; 0 serial.
12. A candidate admits a nested operation only at its turn (H.6).
13. A completed candidate keeps its own outcome under a later derived decision (E.4; §20.7: "already
    accepted successful children are not retroactively cancelled").
14. The owner establishes heads; self-establishment is a lever, should the target the administrator
    sets after F4.3 ask for it (Q.2).
15. R-4.22.11-02 stays `planned` from M6.0, with a skipping skeleton of E-33.6-15's test, until that
    test passes (R.2).
16. The witness bounds (F.6): 2^20 retained reads per family and per member's read set, 2^16 witness
    entries — datums and verdicts — per member, every read set growing with `try_reserve`; revisited
    with Q.1's measurements.

Corpus choices, marked where they appear and open to the administrator's taste without changing the
design: `RuntimeDiagnostics attempts`' new fields (N.1), the `#transactionLocal` mark (I.8), the new
packages' names (R.1); `Transaction atomicNested:` (G.1) is decided (question 2).

## Implementation notes (M6.0, integrator, 2026-10-22)

Slice M6.0 builds S's "Slice M6.0, vocabulary" on main 8e70676 (this record with D35): A.1–A.7 in
`mt-core`, `mt-heap`, `mt-authority`, `mt-ledger`, `mt-process`, `mt-interp`, `mt-facilities`,
`mt-tx` and `manytalk`, the corpus skeleton of `atomicNested:`, `corpus/PRIMITIVES.md`, `STAGES[6]`
with an empty `conformance/stage6-plan.toml`, the matrix's fields, and the amendments of the list
above in each record. Nothing behaves differently: every structured operation still refuses inside
an attempt, `Transaction atomicNested:` answers `self atomic: aBlock` outside a transaction and fails
into its method body inside one, `AuthorityContext.family` is `None` everywhere, the deciders are
computed and returned but never consulted, nothing creates a layer, a family or a witness entry, and
the runtime layout version stays 7. Only `mt-heap`'s part (A.5) is built. Where the record left a
choice or the code showed it imprecise, the smallest choice that keeps behaviour unchanged was taken:

**Processes, frames, waits (A.2).**

- `LayerMarks` gains `after_commit`, `grants` and `quota`; `Layer` has A.2's seven fields;
  `MemberLink { family, position, mode }` with `MemberMode::{Head, Candidate}` compares by the
  family's identity (`Arc::ptr_eq`), and its `Debug` prints the family's scope rather than the
  family, whose slots hold records. `Attempt` gains A.2's eight fields, empty or `None`, and
  `Attempt::trace` visits the layers' checkpoints, reservations and spares, the witness,
  `nested_spare`, the family of `operation` — through its parent's record, never through a
  member's link — and the root's wait only for an outer attempt (`member` is `None`), so each is
  traced once (M).
- **Left to WS-T3.1**: `Attempt::owns_innermost` and the coalescing of `QuotaCharges::charge` above
  the innermost layer's mark. With no layer open both are M5's `owns` and coalescing, so declaring
  them here would only add dead code; T3.1 opens the first layer.
- `mt_process::family`: `TxRoot { age, doomed, wait }` (no `doom()` yet: the first-writer rule is
  F4.1's), `FrozenView { redo: FrozenRedo, reads: FrozenReads }`, `Delta` (re-exported, below),
  `MemberOutcome`, `Contribution { record, outcome, payload, minimal, report }`, `Slot::{Unstarted,
  Running { mode }, Complete, Reexecute, Established}` and `TxFamily` — the root, the parent's label
  and process, the scope, the positions, the window, `rv`, the frozen view, the delta and the slots
  under two leaf locks, and a turn flag per position (J.3) —; `TxFamily` and `TxRoot` compare by
  identity. Nothing creates one.
- `NativeKind::NestedBoundary { phase: NestedPhase }` and `ChildBoundary { phase: ChildPhase }` with
  A.2's phases, never pushed (their step arms are layout errors in `unwind.rs`). **`ReExecute {
  wait: ReExecuteWait }`** with `ReExecuteWait::{Lease(LeaseIdx), Turn(ScopeIdx)}`: A.2 says the
  frame "gains that wait", so WS-A9.3's lease becomes one of two. `NativeKind` stays 48 bytes,
  asserted at compile time in `frame.rs`. `WaitReason::Turn(ScopeIdx)` (kind `turn`) registers
  nothing, so the drop hook and `leave_access_waits` pass it, and `waitChains` gives it no edge
  until F4.1. `Process.pending: Option<PendingKey>` is traced, emptied and re-armed.
  `RetryWait::Pending { key: PendingKey }` replaces `{ storage }`.

**Authority and the TM (A.3).**

- `tm`: `RedoBuffer::mark()` and `revalidate` are built; `truncate_to`, `fold_above`,
  `put_layered(heap, location, value, unit, mark)` and `Tx::with_view` are declared with
  `unimplemented!` bodies naming WS-T4.1, `witness_holds` naming WS-T4.2, and nothing calls them;
  `Conflict::Doomed`. `Decider::{None, Own, Parent, Position { scope, position }, External}`; a
  verdict travels with its decider as **`Decided<T> { verdict, decider }`**, which A.3 leaves
  unnamed. `VerdictEntry { subject, op, verdict, decider }` is spelled out over `VerdictSubject` (a
  tag, a footprint, a storage, a slot range), `VerdictOp` (read, write, a lease's establishment, a
  lease, a structural operation, a boundary's recipient) and `VerdictOutcome` (admitted, a fault, a
  refusal's category, a boundary violation), for WS-A10.1 to fill. **`WitnessEntry` gains
  `reference: bool`**, whether its datum is an oop the collector relocates (M). `WitnessLog` keeps
  the datums and the verdicts, deduplicating verdicts through a 64-way direct-mapped filter (a
  stale way costs a duplicate, never a lost entry); nothing records into it. **The log's entries
  and filter live in one box allocated at its first record**, so an attempt that records nothing
  — every outer attempt, whose record is built at each entry and each retry — holds one null word
  for it and zeroes no filter: the record is 2 376 bytes against M5's 2 264, where an inline log
  would add 304.
- **Where the family's view types live.** `Delta`, `FrozenRedo`, `FrozenReads` and the borrowed
  view `ViewRef<'a> { delta, frozen }` are `mt_authority::tm`'s, since `Tx::with_view` and
  `witness_holds` take them and `mt-authority` lies below `mt-process`; `mt_process::family`
  re-exports `Delta` and declares `FrozenView` from the two frozen types, so A.2's names hold
  there. The frozen types keep their oops as atomic words (M) and are declared empty, their
  representation T4.1's.
- **Signatures.** `tm::revalidate(tables, heap, sets)` — over several read sets, each a
  `&[ReadEntry]` — and `tm::witness_holds(heap, witness, delta)` take the tables and the heap that
  reading an orec or a slot needs, as `ReadEntry::holds` does.
- `AuthorityContext.family: Option<AttemptId>`, `None` everywhere until A10.1. **Every verdict path
  answers `Decided`**: `verdict_at` (the tables' and `SharedTables`'), `shared_verdict`,
  `validate_grants`, `boundary::validate`, `validate_store_into`, `validate_result` and
  `validate_structured`, and the interpreter's `validate_borrows` above `validate_grants`. Until
  A10.1 a refusal decided by another execution's grant or state is `External` — `Suspended` and
  `Coordinate`, a shared verdict's suspension or coordination, a plan's refusal other than
  `OwnershipError`, a boundary's process- or actor-owned, escrowed, discarded or indeterminate
  violation —, everything else `Own`; their callers take `.verdict`, and nothing reads the
  decider. Two paths stay bare: `AuthorityTables::verdict`, the check by tag alone that the
  tables' `check` and the tests use, and `install_grants`, which consumes `validate_grants`'s
  verdict.
- `shared::grant_exclusive_local` and `return_exclusive_local` (A.3 writes `cells::`; the cell
  protocol and `grant_exclusive` live in `mt_authority::shared`) set and clear `EXCLUSIVE_ACTIVE`
  in the storage's `STATE`, leaving the orecs `Unlocked`; nobody calls them before A10.1.
- `PendingKey::{Storage(Oop), Footprint(FootprintId)}`, `PendingWaiter::{Ordinary, Transaction {
  age }}`, `PendingRegistration { pid, waiter }` and `AccessQueues::pending_registrations` and
  `pending_count`, the counts empty (a storage's key is traced as a root of the tables); WS-A9.3's
  fairness flags stay until A10.1 retires them.
- `GrantClass::TransactionLocal` still carries the granting attempt's id: A.1's age arrives with
  A10.1, which puts the family in the verdicts.

**Ledger and core (A.4).** `DerivedCancel` moves to `mt_ledger::scopes` (re-exported at the
crate's root) and `ChildRecord.derived_cancel` is removed; `ScopeRecord` gains `transactional`,
`derived` and `processes` (the members' `Process` objects, `Oop::NULL` until F4.1, traced), all
unset — `ScopeInit` is unchanged, and F4.1 sets them at a transactional admission —;
`PositionState::Complete` (6) and `Reexecuting` (7). The rule that a transactional operation's
members never settle through `settle_succeeded`'s lock-free path is documented on it; F4.1, which
creates the first such member, enforces it. `FaultOperation::NestedEntry` (`#nestedEntry`) precedes
`Any` (`ALL` has 26).

**The heap (A.5), built.**

- `ChunkTable` keeps the chunks and, per label, the indices of its chunks (rebuilt when the
  collector or the image loader replaces the chunks). `commit_attempt`, `discard_attempt` and
  `attempt_chunk_ranges` walk the label's own list under the table's lock instead of the whole
  table. A commit into committed state and a discard allocate nothing, as ADR-019 B.7's
  `NoAllocZone` requires; **a commit into a parent label may allocate**, to grow the parent's list,
  which only T3.1's merges and F4.1's establishments do, outside any rollback.
- **The relabel stamp**: `commit_attempt` bumps the calling worker's `attempt_changes` when it moved
  at least one chunk — a relabel of nothing changes no ranges.
- **The nested first chunk**: `Heap::begin_nested_attempt(worker, label)` opens a label whose first
  chunk has `NESTED_CHUNK_WORDS` (128) words, doubling as an attempt's do up to the chunk size;
  `begin_attempt` keeps `ATTEMPT_CHUNK_WORDS`. A separate method rather than a parameter keeps
  ADR-019's callers as they are.
- **The one-worker assertion**: opening a label that `open_attempts` already holds is a debug
  assertion failure, on another worker or on the same one, since `open_attempts` maps a label to
  one worker; a label ended and opened again is fine.
- Unit tests in `alloc.rs` (the list holds exactly its chunks across collections, relabels and
  discards; the stamp; the first chunk doubling; both assertions; a reopened label), each passing
  under `MANYTALK_GC_STRESS` unset, 1 and 7; `tests/properties.rs` and ADR-019's attempt tests are
  unchanged and pass.

**The interpreter and the hooks (A.6).**

- `mt_interp::families`: `prim_collection_run_in_attempt` and `prim_reduction_run_in_attempt`, the
  declared `fun_in_attempt` slots of `collectionRun` and `reductionRun`. The rows stay `Staged`, so
  the effect gate refuses them before any slot is consulted and a structured operation inside an
  attempt meets M5's refusal word for word; reached without an attempt record a slot runs the
  ordinary primitive, and with one it refuses with `TransactionEffectError` naming WS-F4.1.
  `Interpreter::run_acceptor` and `hand_in` answer a layout error.
- `transactions::prim_atomic_nested_run` fails into its body, and `mt-tx` registers
  `atomicNestedRun` (`ProcessState`, so `Transactional`: 226 rows, 135 transactional).
- **The hooks** (F.5): `ReserveFailure` takes the site (`ReservationSite::{Entry, NestedEntry}`) and
  the held reservation and answers the one it secured (`Result<Option<Oop>, VmError>`); `atomicRun`'s
  entry passes `Process.reserved_failure` and stores the answer, so it keeps its own there as in M5.
  `Reconstruct` takes the reservation it spends; `abort_crossing` passes the field and clears it
  when the reconstruction spent it, the clearing moved from `mt-tx`'s `deliver_reserved`, which now
  reads the reservation from its pin. `mt-tx`'s bodies change with the signatures only: the fault
  operation is `#attemptEntry` at an entry and `#nestedEntry` at a nested one.
- `World.speculation_window`, an `AtomicU32` the session sets once, holds `--speculation-window
  N` (`run`, `test`, `serve`; default 0), which nothing reads before WS-F4.2.

**Corpus, tools, matrix (A.7).** `Transaction class >> atomicNested:` sends `privateAtomicNested:`
(primitive `atomicNestedRun`), whose body refuses an argument that is not a block of no argument
with `InvalidArgument`, as `atomic:` does, answers `self atomic: aBlock` when `Transaction isActive`
is false, and signals `TransactionEffectError` naming WS-T3.1 otherwise; `Transaction`'s class
comment says what M6.0 built and which slices build the rest. E-33.6-15's skeleton is
`Examples-ProgrammingModel.Example15TransactionalRollback >>
testAFailedDescendantAbortsTheTransactionAndItsGraph` (a corpus choice), skipping with `needs
WS-F4.1, WS-A10.2 and WS-C7.1 (ADR-020 S)`; E-33.6-15 is `planned`. R-4.22.11-02 lists its four
tests and is `planned` with a note naming this record; an ingest of the slice's runs keeps it, and
E-33.6-15, `planned` (the skip keeps the status). F-34.3-194's note records the Context's stance
and D35's question 6. `STAGES[6]` is R.5's vocabulary; the empty plan reports the 51 stage-6 rows
(50 live, R-4.22.11-01 withdrawn) unplanned. The suite gains that one skipping test.

**Verification.** `scripts/check.sh` is green. The suite has 1118 tests under each executor —
1081 passing and 37 skipped, the base's 1117, 1081 and 36 with the skipping skeleton added —, every
other per-test outcome identical to the base's; the fault-injection build passes 1117 and skips the
skeleton under each executor. The 268 tests of the suites the changed paths cross (transactions,
shared access and regions, safe callables, borrows and grants, structured operations, examples 10
to 19) keep their outcomes under collector stress (`MANYTALK_GC_STRESS=17`, debug build) under
each executor, and the 169 of the transaction, exhaustion and example suites pass in the
fault-injection build at `MANYTALK_GC_STRESS=7`, the reservation paths included. The interleaving
packages (`Conformance-Transactions`, `-SharedAccess`, `-SafeCallables`) pass 53 of 53 tests over
the reference seeds 1..300, as on the base. `NativeKind` is 48 bytes (a compile-time assertion);
`manytalk inspect` differs from the base image's only in the corpus hash, the sizes and the counts
(406 classes, 3898 methods, 409 globals, 226 primitives used and 224 implemented, against 405,
3895, 408, 225 and 223), layout version 7. `mt-heap`'s property tests and ADR-019's attempt tests
are unchanged and pass. Costs, on a quiet machine (user plus system below 5 %), the release builds
of 8e70676 and of the slice alternating: the `Plain` loop of M5.0 (a local bench, five runs each)
has medians of 3244 ms and 3246 ms. `tx_costs`' retry rows are unchanged in the rollback (a mean of
4.39 µs over the eight rows for both); the re-entry measured 0.04–0.06 µs (5 %) slower in one bench
binary and 1 % faster once the bench's own driver code changed (timing the backoff and the entry
apart), which moves only the binary's layout. Its empty transaction measured 978–990 ns for the base
and 1 023–1 038 ns for the slice over three alternating runs each; built with every function
aligned to 64 bytes (`-C llvm-args=-align-all-functions=6`), the two measure 1 038–1 048 ns and
1 028–1 035 ns, so the difference is code placement: the work M6.0 adds to that path is 112 more
bytes of the record to initialise and, at the commit, a hash probe of the label's list in place
of a scan of the chunk table. The barrier's cache-hit path is untouched: only its miss path and the slow paths take
the verdict out of `Decided`.

## Implementation notes (WS-T4.1, part 1: the layered redo, 2026-10-22)

The layered redo of B.2 in `tm.rs`, on main b2c5b9e. `put_layered` appends a shadowing entry when
the key's newest entry lies below the layer's mark, linking the shadowed entry by its number in the
entry's padding, so `RedoEntry` stays 64 bytes; reads answer the newest entry. `truncate_to` drops
the layer's entries and points the index back at the shadowed ones, allocation-free.

- **`fold_above(mark, enclosing)`** takes the enclosing layer's mark as well as the layer's own (B.2
  and A.3 amended above). A shadow of the enclosing layer's entry folds into it, and a shadow of an
  older entry stays, becoming the enclosing layer's. B.2's one-mark fold would have written an inner
  layer's value into an entry below the enclosing layer's mark, where the enclosing layer's discard
  cannot remove it. An empty enclosing layer shares the inner layer's mark, so no rule over one mark
  separates the cases. WS-T3.1 calls `fold_above(layer.marks.redo, enclosing.marks.redo)`, with 0
  for an outermost layer. After the outermost merge, each location holds one entry at its first
  write, and a debug assertion keeps any leftover shadow out of a commit.
- **`Tx::in_layer(mark)`** is new. `Tx::write` and `write_unit` buffer through `put_layered` inside
  a layer, so `transactions.rs`'s `tx()` builds `Tx::new(..).in_layer(attempt.marks.redo)` once a
  layer is open. This is WS-T3.1's.
- **Tests.** Seven unit tests cover:
  - shadowing, truncation and folding, both nested and into an empty enclosing layer;
  - the write-back order against the same writes without layers, across a collection and a
    commit;
  - the index;
  - 400 seeded runs against a reference model.

  Each passes under `MANYTALK_GC_STRESS` 1 and 7 and with `commit-no-tick`, and a mutated
  implementation fails them.
- **Verification.**
  - `scripts/check.sh` is green.
  - Both executors run 1118 tests (1081 passing, 37 skipped), with every outcome unchanged; the
    fault-injection build passes 1117.
  - The transaction and shared-access interleavings pass 35/35 over reference seeds 1..300.
  - The kernel image is byte-identical to the base's.
- **Costs.** `tx_costs`' empty transaction (1 007–1 025 ns against the base's 1 022 ns), shared
  write, `var` write and class-side `var` write rows are within 1.5 % of the base: medians of five
  runs, release builds alternating on a quiet machine.

## Implementation notes (WS-D6.1, round 1: the stage-6 plan, 2026-10-22)

`conformance/stage6-plan.toml` plans the 51 stage-6 rows: the 50 live rows and the withdrawn
R-4.22.11-01. Every row has the stage-5 plan's fields, and the 30 interleaving rows have their
orders and checkpoints. J.5's nine rows carry `m6b = true`, a flag that `STAGES[6]` of
`tools/stage_plan.py` declares, checks and reports.

The new tests:
- **`Conformance-ClosedChildren`** (new): 34 tests for its 24 rows, with the harness
  `ConformanceClosedChildCase`, which follows R.5's patterns.
- **`Conformance-TransactionLocal`** (new): 15 tests for its 14 rows.
- **`Conformance-Allocation`**: 6 tests.
- **R.3's legs**: F-34.3-090, 181, 184 and X-27.6.10-03 in their stage-5 classes, their stage-5
  ambiguity entries settled. F-34.3-187 stays open until M7.
- **`tx_rows.rs`**: `members_never_see_mixed_versions`, F-34.3-059's companion.

All 61 corpus tests skip with `needs <slices> (ADR-020 S)` as their first statement. The suite has
1179 tests under each executor, 1081 passing and 98 skipped; the fault-injection build passes 1117.
Forty-six live rows are `planned`, and E-33.6-04, 24, 25 and 26 stay `missing` until WS-C7 writes
them. The plan's 35 ambiguity entries record D35's questions 5, 6, 8, 9 and 10 at the rows they
touch, together with the administrator's clarification that an external verdict holds as recorded
(F-34.3-085).

Departures from R and S:

- **F-34.3-084 and F-34.3-105, open, for WS-A10.2 and the administrator.** §4.15.2 lets only an
  owner, a lease holder or a shared storage's manager issue a borrow. The owner of a footprint that
  a transaction lends is the transaction's own process, so R.1's ordinary fork borrowing "the lent
  footprint" from outside the transaction is not authorized. Its establishment would be refused
  for that reason, not "solely because of a transaction-local grant".

  WS-D6.1 wrote both tests over a member's fresh storage in a shared region, set against the
  manager's whole-region borrow, as 105's assertion is. That needs a transaction-local allocation
  lease into a shared region, which §4.21.2 makes ineligible ("Shared regions, transfer escrow,
  and runtime-protected regions are not eligible under this protocol"). Both tests skip with
  WS-F4.1 and WS-A10.2.

  WS-A10.2 looks for a construction the specification authorizes, or shows that none exists, and
  the administrator decides the rows' stance, as with F-34.3-194's reference (D35, question 6).
  *Settled* (2026-10-22): none exists; the administrator decided that both tests assert the error
  their constructions meet, the rows unchanged — R.2's stance, which WS-A10.2 built.
- **R-20.13.2-01's fixture**: a shared region's Array with registered singleton ranges. A
  `SharedStorage` lends only whole (ADR-018 B.5, question 7). *Changed* with the loans of a part
  inside a transaction (the last amendment below): it is a `SharedStorage` of two slots.
- **Skip reasons beyond S's table.** F-34.3-102 names WS-A10.2 beside WS-F4.1; T4's rows name
  WS-T4.1 with WS-F4.1; A10.2's rows also name WS-F4.1; F-34.3-222 is split into its resumption leg
  (WS-T3.1) and its placement leg (WS-T3.1, WS-X2.1).
- **`ConformanceTreeBuilder`** (R-4.22.11-02's pattern) runs each child in its own
  `parallelCollect:`.

With the skips removed, F-34.3-220 and 223 pass already. Every other test stops at M6.0's staged
`TransactionEffectError`, or waits for a checkpoint its facility will reach. None fails on a
missing selector.

## Implementation notes (WS-T4.1, part 2: the family's views and validation, 2026-10-22)

C, D.1's steps 1 and 2, D.2's items 1 and 3, D.4's merge into D, C.6's fold and F.6's bounds, in
`tm.rs`, with `tx_families.rs`'s harness (R.4), on main 5981a02.

**The frozen view and the read path.**
- `FrozenRedo` and `FrozenReads` keep their oops as atomic words. `freeze` moves the parent's logs
  out at admission, and `thaw` gives them back exactly, layer shadows included.
- `Tx::with_view(ViewRef)` reads in C.3's order: own redo, D for the head, P, the outer families'
  D and P (H.6), then the base.
- A member's extension (C.4) samples first. A stale R_P, chain or R_est answers `Conflict::Doomed`,
  and a stale read of the member's own answers `ReadInvalidated`. The head raises the family's `rv`
  with `fetch_max`; a candidate keeps its `rv` private.

**Establishment.** `tm::validate_contribution(tables, heap, family, rv, reads, witness, precedes)`
answers Valid, Invalid or Doomed. In order, it runs:
- `extend_family` (D.1, step 1);
- `base_reads_current` (D.2's item 1, the recheck after the sample, C.5);
- `verdicts_hold` (D.2's item 3: an entry differs when its decider precedes the member, and an
  external entry holds as recorded).

The code epoch (item 4) stays the caller's. `Delta::establish` puts a success's redo into D, the
newest write winning, and every outcome's reads into the retained reads. `Tx::fold` writes D in place
where the caller's predicate says the parent owns the object, and into the innermost layer named by
`in_layer` otherwise. The parent's `rv` becomes the family's.

**Bounds (F.6).** 2^20 retained reads per family and per member's read set, and 2^16 entries per
witness log. All of them grow with `try_reserve`.

Departures:
- **`ViewRef { family: &dyn FamilyTm, head }`**, not M6.0's `{ delta, frozen }`. The extensions
  need each chain level's R_P, R_est and `rv`. `mt_process::family::TxFamily` implements
  `FamilyTm`, and its `outer()` answers `None` until WS-F4.1 links a nested family (H.6).
- **`Delta.reads`** is a `RetainedReads` set, deduplicated by (orec, version), not a `ReadSet`.
- **`Conflict::Exhausted`** is new: a read set or the retained reads at their bound or out of memory.
  Until WS-F4.1 and WS-X2.1 route it, the interpreter retries on it like any conflict. Outside a
  family, only an allocation failure reaches it. F.6 wants a member's exhaustion handed in as its
  outcome's exhaustion, and an outer attempt's to abort without a retry.
- **A doom wins over a re-execution.** As in C.8's model, a stale R_P or R_est is checked before
  the member's own reads.
- **`WitnessLog::record_datum`** answers whether it recorded. `record_verdict` keeps its signature
  and is bounded.

`witness_holds` (item 2) stays `unimplemented!` for WS-T4.2. The harness invalidates every
candidate at its turn until T4.2's datum validation and promotion replace that.

**Verification.**
- `scripts/check.sh` is green.
- Both executors run 1179 tests, 1081 passing and 98 skipped, identical test by test to the base.
  The fault-injection build passes 1117.
- The interleavings pass unchanged over reference seeds 1..300.
- `tx_families` in release:
  - 100 seeds for each of two layouts;
  - threaded runs of 4 families × 250 transactions per layout, and 2 × 250 runs with 4 ordinary
    readers.

  These found no violation and no torn pair, over 2 044 candidates, 1 388 invalidations,
  1 566 dooms and 1 714 outer retries. The negative control finds 37 violations.
- The harness passes under `MANYTALK_GC_STRESS` 3 (debug) and 7 (release), and the unit tests at 1
  and 7.
- The image is byte-identical.

The slice's `tx_costs` runs were disturbed (5–37 % CPU, other agents' runs). Their indicative
medians are within 1 % of part 1, and the integrator measures on a quiet machine.

## Implementation notes (WS-A10.1: transaction-local grants that know their family, 2026-10-22)

I.1, I.3, I.5, I.7 and D.3's verdict entries, on main b2c5b9e merged with 588b3f4 (WS-T4.1's first
part) and 5981a02 (WS-D6.1). No layout version changes: the grant entry trades WS-A9.3's flag for
`held_for`, and `GrantClass::TransactionLocal` carries the age where it carried the attempt. The
stage-6 rows of transaction-local grants keep their skips: they wait for WS-F4.1 and WS-A10.2.

**I.1, the family in every verdict.**

- A grant is `GrantClass::TransactionLocal(age)`, held by `Holder::Attempt(age)`.
  `AuthorityContext::enter_transaction(age)` runs at `atomicRun`'s entry and at each next attempt,
  `leave_transaction` at the commit and at every rollback; WS-F4.1 calls `enter_transaction` at a
  member's start. A change of family flushes no cache: the family decides only which refusal a
  context meets, never an admission, and no refusal is cached.
- `Grant::locality(pid, family)` answers `Ordinary`, `Family` (the grant's age is the context's
  family, or the context's pid holds it) or `External`. Every verdict path asks in D.3's order: all
  grants; the ordinary ones alone, whose refusal is an independent reason; all but the family's,
  whose refusal by another transaction's grant is `Coordinate`; else the family's `OwnershipError`
  (`SharedVerdict::Family`, `Lent::Family`, a family `GrantRefusal` with `local` unset).
- **Departure.** The harness's holder, its lease absent from its context (I.1), is an execution of
  its own transaction: it meets its own grant as a sibling does, with `OwnershipError`, where
  WS-A9.3's holder met an ordinary suspension. The tests put the lease into the holder's context, as
  materialisation will, to show its admission.

**D.3, deciders and entries.**

- **Deciders.**
  - `None`: region 0, values and the class rules.
  - `Own`: the context's own authority (home, leases, fresh storage), and its missing authority.
  - `Parent`: a lease an operation's pid block holds (span > 1), and a family grant without a
    position.
  - `Position { scope, position }`: a family grant held for a position. The position is
    `Grant.held_for`, recorded by `AuthorityTables::set_grant_position`; WS-A10.2 calls it under
    the acceptance's write lock.
  - `External`: ordinary grants, other transactions' grants, a registration's validity, an
    escrowed or discarded region, a shared region's openness and a pending count.
  - The boundary checks answer `Own` for an admission, `External` for a violation another
    execution's state decides (process- or actor-owned, escrowed, discarded, indeterminate), and
    `None` for a structural one. A reference-free root answers `None` at the four entry points.
- **Entries**, recorded at the checks D.3 lists:
  - the barrier's slow path, through the access mode (`AccessMode::record_verdict`, an inlined
    no-op for `Plain`): a miss, a refill, an uncached verdict, and a write's `validate_store_into`
    under a lease as a `Boundary(Owner(domain))` entry;
  - a primitive's resolution, `resolve_object_in`, which the twelve `resolve_object` call sites of
    `mt-interp` and `mt-facilities` now reach through `local_grants::resolve_object_of`;
  - `shared_verdict`, recorded by `mt-facilities`;
  - `validate_borrows` at `establish_local_grant` (`validate_borrows_recorded`): one entry per
    admitted request, or the refused request's.
  - The cache-hit path records nothing and is unchanged, since the mode reaches only the cold miss
    path. Only a record with a member link records (`local_grants::record_verdict`).
- **Left to others.**
  - Result validation's boundary entries are WS-F4.1's, the export's WS-X2.1's; both call
    `record_verdict_of`.
  - Plans inside attempts (WS-A10.2) call `validate_borrows_recorded`.
  - The witness bound (`WITNESS_ENTRIES`, growth by `try_reserve`) is WS-T4's:
    `WitnessLog::record_verdict` still grows without a bound.
  - No `WitnessLog` body was missing.

**I.3.** `set_storage_marks` marks an exclusive transaction-local grant's storage with
`grant_exclusive_local`, and `return_lease` clears it with `return_exclusive_local`. The grant API,
`install_grants_stopped` and `plans::install_requests` share the marking. `write_in` writes in
place only a `Granted` cell (`cells::cell_granted`), so a transaction-local holder writes through
TL2. `tx_grants.rs` moved to the local forms.

**I.5, the pending count.**

- A count is a queue of `QueueKey::Count(PendingKey)` in `AccessQueues`' slot table. It holds its
  registrations (`PendingRegistration { pid, waiter }`), the waited grant's coverage, and the
  transactions waiting at their retry point (`RetryWait::Pending`). The key is
  `PendingKey::Storage` for a `SharedStorage` grant and `Footprint` otherwise; `PENDING_EXTERNAL`
  mirrors a storage's ordinary registrations.
- **Registration.**
  - A parked bytecode, primitive, establishment or structural operation registers `Ordinary` with
    its lease-queue wait (`register_local_wait`), and names the count in `Process.pending`.
  - A storage's local ticket registers with the ticket, since 2026-12-26 with its slot
    (`PendingRegistration::slot`; ADR-019's amendment on a turn for each slot). The count stays one
    for the storage.
  - A doomed transaction registers `Transaction { age }` at its retry point.
- **Release.**
  - An ordinary waiter's registration is released by the re-executed access: `step_re_execute`
    runs the instruction in the frame's own step (again until it has its verdict), and a re-issued
    `Resend` primitive releases it unless it is to be issued once more (`after_reissue`; the
    amendment on whom a regrant waits for, "When a registration ends").
  - It is also released by a cancellation at the frame's safepoint, and by a fatal end
    (`leave_access_waits`).
  - A ticket's registration is released when the ticket leaves. (Since ADR-019's amendment on the
    waiting accesses' turn also when it waits on for an ordinary grant, and a doomed transaction's
    when it waits at its retry point for ordinary grants: their holder may be the one the count
    holds back.)
- **Departure.** A doomed transaction's registration is released when the transaction ends, as its
  boundary frame leaves the stack. I.5 releases it when the retried attempt's access or
  establishment over the footprint has its verdict. A younger transaction may wait longer; the
  access path pays nothing, and no registration outlives its transaction.
- **The rule.** `pending_conflict(coverage, age)`: an ordinary registration holds back every
  transaction, a transaction's registration every younger one, and no registration its own
  transaction. **Departure:** a count holds back every transaction-local establishment whose
  coverage overlaps the waited grant's, whatever its kind, because the waiter's operation is not
  recorded.
- **The sequential regrant rule**, `pending_regrant`, answers `Proceed`, `Doom(key)` or
  `Wait(key)`. It is built in the tables for WS-F4.1 to call, and unit-tested.
- **The holder of the session's token** (§16.8.2; ADR-019's amendment on the bound on discards) is
  held back by an ordinary registration only when the access began to wait before the transaction's
  first attempt began. A registration notes that moment in the clock of the ages
  (`PendingRegistration::since`) and keeps it as long as the wait goes on, whatever holds the access
  back when it is issued again; a queued one that waits for an ordinary borrow in between registers
  after that with its first moment. Older
  transactions hold the holder back as they do any other. An establishment and a regrant ask this
  first (`PendingRegistration::holds_back`); a regrant asks whether a live transaction-local grant
  keeps the waiter waiting after that, for the holder too. An establishment that a count refuses is a
  discard that the runtime chose, and counts towards that bound.
- The waiting forms inside an attempt (`awaitAt:`, `awaitAt:put:`) that meet another transaction's
  grant now retry with `RetryWait::Lease` and register with their age, as `at:` and `at:put:` do
  (I.4).

**I.7.** `establish_local_grant` calls `flush_every_cache_in_round` inside its stop for a shared
region's footprint, and flushes the parked caches otherwise.

**Tests.**

- `tx_grants.rs` gains four legs under both executors, the harness standing in for the members:
  - the holder writes through TL2, a sibling meets `OwnershipError`, an external write
    coordinates, and the return changes no version;
  - age-ordered registration: an older transaction that waits on a younger one's grant performs at
    the next return, a still younger grant held back;
  - the shared epoch at `establish_local_grant`, with a writer whose cached shared verdict meets the
    grant;
  - a member record's witness, with an entry per check: an establishment admitted and one refused
    (`External`), the family's `OwnershipError` by `Parent` and by `Position`, an external
    suspension, an admission, and the barrier's refills.
- Unit tests cover the family's verdicts, every decider, the counts' age order, the sequential
  regrant rule and the barrier's hand-over to the mode.

**Verification**, on the merge with main 5981a02:

- `scripts/check.sh` is green.
- Both executors run 1179 SUnit tests, 1081 passing and 98 skipped, every outcome the base's
  (5981a02, release builds, compared test by test); the fault-injection build passes 1117 (62
  skipped) under both. The kernel image is byte-identical to the base's.
- The transaction, shared-access and borrowing packages pass over reference seeds 1..300 as the
  base does (44 passing, 1 skipping), and with `Conformance-TransactionLocal` over 100 parallel
  seeds, none failing.
- `tx_grants` (18 tests) passes under `MANYTALK_GC_STRESS=7`, its 16 grant legs under
  `MANYTALK_GC_STRESS=1`, and 100 runs in a row. `tm_support` now honours the variable, and the
  legs read the oops they check afresh after every evaluation, since the collector moves them.

**Costs**, release builds of the base (5981a02) and the slice, alternating, medians of five runs.
The machine was below 5 % before each set, though `tx_costs` marked its sections for other agents'
work between its runs (5–21 %).

- The `Plain` benchmark (`bench.st`, the barrier's cache-hit path): 3 303 ms on the base, 3 266 ms
  on the slice (an earlier set: 3 317 and 3 293).
- `tx_costs`' `SharedStorage` read: 2 000 000 reads inside transactions take 510 ms on the base and
  508 ms on the slice. The ordinary read takes 241.5 ns and 234.0 ns, so the derived added cost
  (12.5 ns, 19.0 ns) grows only because the ordinary read got faster.
- The empty transaction: 990–1 005 ns on the base, 1 020–1 037 ns on the slice. The slice's first
  commit measures 1 000–1 017 ns against its own base b2c5b9e's 1 010–1 017 ns, so the difference
  comes with the merge's code placement, not from the slice's paths.

## Implementation notes (WS-T3.1: layers and `atomicNested:`, 2026-10-22)

B.2 and G over WS-T4.1's layered redo, on ADR-019's hooks as built, on main a512a44.

- **The two ownership predicates.** `Attempt::owns` covers any label of the record or of its open
  layers, and bypasses the TM. `owns_innermost` decides whether a store needs an undo entry.
  `QuotaCharges` coalesces above the innermost layer's mark.
- **Entry inside a transaction.** `prim_atomic_nested_run` reserves (`ReservationSite::NestedEntry`,
  reusing a spare), opens the layer's label, takes the checkpoint and the marks, clears the undo
  filter, pushes `NestedBoundary` and arrives at `#nestedEntered`. Outside a transaction it is
  `atomicRun`'s entry.
- **Merge.** `commit_attempt` into the enclosing label, then `fold_above` with the enclosing mark,
  then `#nestedMerged`.
- **Discard.** Allocation-free inside the `NoAllocZone`, with the reads kept, arriving at
  `#nestedRolledBack`; the reconstruction is signalled at the send. A cancellation unwinds
  outward.
- **The attempt's plumbing.** `tx()` buffers through `in_layer`. The per-quantum attachment
  attaches the label stack and detaches it in reverse, and `rollback_attempt` and
  `detach_attempt` drop every open layer, innermost first.
- **Rows.** F-34.3-219, 220, 221 (both orders), 222's resumption leg and 223 pass under both
  executors. `NestedTransactionTest` has 27 tests.

Departures:
1. A context reified inside a layer for a frame of an enclosing label is allocated in that label's
   chunks (`alloc_in_enclosing_label`), not outside the attempt. Outside would break C.11's
   trusted-store check on later stores into its pc and temporaries.
2. The layer's reservation is lent to `Process.reserved_failure` for the export call only, so that
   ADR-019's export arms it, and swapped back before anything else runs
   (`exchange_layer_reservation`). WS-X2.1's arming at delivery removes the exchange.
3. The attempt's labels are detached around the reconstruct hook, since the reconstruction is
   still allocated outside the attempt (as built until WS-X2.1, F.5). WS-X2.1, which moves it
   into the enclosing layer's chunks, removes the detach.
4. `value_complete_in_attempt` asks `owns_innermost`.
5. `#nestedRolledBack` is also arrived at for a cancellation's discard.
6. An unspent reservation becomes the enclosing layer's spare, and a layer's own spare is dropped
   with it.
7. **Open:** `outer` and `pass` are still refused only below the attempt's boundary, not below a
   layer's (ADR-019 L.1, D33). Who decides: WS-X2.1, beside the layer's resumption.
8. Files beyond WS-T3's list:
   - `structured.rs` (`innermost_boundary`'s nested arm), `objects.rs` and `blocks.rs`;
   - the comments of `Conformance-ClosedChildren`;
   - `scripts/stage5-gate.sh`, whose fault-injection soak now selects `NestedTransactionTest`,
     as `test_stage5_gate.py` requires.

**The export's recipient** (found by WS-T3.1). A layer's export used ADR-019's recipient, the
attempt record's id. A completed value the layer allocated inside a typed payload, such as the
LargeInteger dividend of a `ZeroDivide`, was therefore neither copied nor refused, and the
reconstruction referred into the layer's discarded chunks. Debug builds panicked at the next
discard check, and release builds cleared the field to nil.

The integrator made F.5's first correction in the next commit, ahead of WS-X2.1: the recipient is
the innermost open label (`Attempt::innermost_label`). `testAValueTheLayerAllocatedCrossesItsBoundaryAsACopy`
no longer skips. The other corrections stay WS-X2.1's: the reservation and the reconstruction in
the enclosing layer's chunks, and arming at delivery.

**Verification.**
- 1206 SUnit tests under each executor, 1110 passing and 96 skipped; main had 1179, with 1081 and
  98. Only the 33 tests above changed, by a per-test diff.
- The fault-injection build passes 1149.
- Under `MANYTALK_GC_STRESS=17`, `--filter Transaction` passes in debug under both executors.
- The interleavings pass over reference seeds 1..300, and the new rows over 100 parallel seeds.
- The discard is allocation-free under the guard.
- `scripts/check.sh` is green.

**Costs**, medians in release, with some sections flagged at 5 % CPU or more by other agents' runs:
- the `Plain` loop: 3 236 ms against 3 270 ms, and the slice was ahead in two earlier rounds;
- the empty transaction, owned writes, and the retry's rollback and re-entry are unchanged;
- one layer costs 245 ns for entry and merge over a flattened `atomic:`, and 16.4 µs for entry and
  discard, the export and the reconstruction included.

## Implementation notes (WS-F4.1: transaction-compatible collections and reductions, M6a, 2026-10-22)

B.3 to B.5, C.6, D, E, F.1, F.3, H and K.3 to K.5 over WS-T4.1's family TM, WS-A10.1's grants and
WS-T3.1's layers, on main cb19739.

- **Admission.** Inside a transaction, `parallelCollect:`, `parallelDo:` and the two reductions
  admit their invocations as members of a family. The members' `Process` objects are allocated in
  the parent's chunks, P and R_P are frozen, and the root and the nested link are set
  (`families.rs`). `parallelCollectTransfer:`, its empty input included, and task scopes stay
  refused with §11.9.6's and §10.6's messages.
- **Members.** Each member runs under a `ChildBoundary` with its own record and the family's view.
  It validates its result, records its verdicts and exports its failure through ADR-019's hooks.
  Then it arrives at `#childCompleted`, hands its contribution in and parks on `#turn` until it is
  established.
- **The acceptor** (`run_acceptor`). It checks D.2's items 1, 3 and 4, then merges or discards,
  raises E.4's derived cancellation, runs the drivers and arrives at `#childEstablished` or
  `#childInvalidated`.
- **Recovery.** An invalid member is re-executed with the same `Process` and a fresh record. A
  doom (`TxRoot::doom`, first writer wins) leads to an allocation-free abandonment and a
  whole-transaction retry. F.6's exhaustion ends in `MemberOutcome::Exhausted`. The fold, M4's
  delivery and the fatal ends are built.
- **Elsewhere.**
  - mt-process: the new `TxFamily` fields, `ChildPhase::Abandoning`, `Labels`, `UndoLog::append`
    and E.5's re-arming.
  - mt-ledger: serial readiness (`make_transactional`) and the members' position lifecycle.
  - mt-facilities and mt-tx: `collectionRun`, `reductionRun` and `callbackLeaseGranted` are
    transactional.
  - `send.rs` (§10.6's message), `actor_diagnostics.rs` (the `#turn` edge) and a family map in
    `World`.
- **Rows.** F-34.3-004, 043, 059 to 063, 065, 066, 168, 169, 194 and C-6-005 pass under both
  executors. So do F-34.3-059's Rust companion (`tx_rows`, 64 seeds under each executor) and
  R-20.13.2-01's legs that need no plan grant. `TransactionalCollectionTest` has 17 tests. Still
  skipping:
  - F-34.3-102, whose plan lends slots and an allocation lease, needs WS-A10.2.
  - R-20.13.2-01's remaining legs, F-34.3-105, 135 and the local-grant rows wait for WS-A10.2.
  - C-6-006 and F-34.3-103 wait for WS-X2.1.
  - F-34.3-058 and the ordered-establishment rows wait for WS-T4.2 and WS-F4.2.
  - Example 15 waits for WS-A10.2 and WS-C7.1.

Departures:
1. **No doom poll at the code epoch's sites (E.3).** A quiet A/B measured it at 1.5 to 2 % on M5's
   in-attempt loops. In M6a only the deepest running member executes, and it detects a doom
   itself. The others meet it, checked under the family's slot lock, at their hand-in, wake,
   re-execution or materialisation. M6b's candidates need the poll (WS-F4.2). E.3 carries a note.
2. `TxFamily.arrival`: a held owner arrival is recorded only when the owner arrives again, so the
   released join arrives again first.
3. **Layout.** `TxFamily.{outer, code_epoch, frontier, arrival}`, `ChildPhase::Abandoning{detector}`
   and `MemberOutcome::Exhausted` are new. `NativeKind` stays at 48 bytes.
4. The hand-in restores the entry checkpoint into the member's process. Whoever discards the
   contribution restores the `Process` object's name. *(Since 2026-12-30 nobody does: the name is a label and stays,
   §4.9; ADR-019's amendment.)*
5. A re-execution builds a fresh record. The abandonment also empties a drained `Slot::Reexecute`,
   whose member link would otherwise leak the family.
6. The detector drops its frames before it arrives at `#familyDoomed`.
7. An owner's fatal end dooms the root and orphans the family. The world traces the family until
   D.6 frees the record.
8. A member that ends fatally hands in a `VmFault` failure. Its settlement parks on `#turn` until
   it is established or abandoned.
9. The owner is woken at every hand-in, not just the frontier's.
10. An outer attempt's F.6 exhaustion goes through `abort_exhausted`, without a retry. This settles
    WS-T4.1's note that the interpreter still retried on `Conflict::Exhausted`.
11. The acceptor-order and allocation-guard tests drive `run_acceptor` directly. R.4's "a migrated
    member keeps its chunks" and "a label off its worker" have no dedicated tests; the parallel
    legs and debug assertions cover them.
12. **A test change.** `ConformanceMixedVersionProbe`'s writer moves the pair at most 16 times the
    number of rounds. Unbounded, it starved every family round, and the test never ended: under
    the reference executor's round-robin, a writer that commits at each of its turns invalidates a
    family of four before it can establish. That is within §36 and ADR-019 B.9, which promise no
    commit under indefinite contention. It is a property of M6a's serial members and whole-outer
    retry, for WS-F4.2's and WS-F4.3's measurements.

For the slices after it:
- **WS-A10.2:**
  - `admit_positions` refuses any plan with requests inside an attempt; the refusal goes.
  - Members get no leases: `AuthorityContext::unbound` plus `enter_transaction(age)`.
  - A member's grants return in `establish_member`, before `establish_position`.
  - Default leases are ADR-018 A9's ordinary leases.
  - `pending_regrant` is never called, and there are no deferred returns yet.
- **WS-X2.1:**
  - Members export through `hooks.export` with the innermost label, and `Contribution.report`
    is always `None`.
  - Placing and arming `abort_exhausted`'s minimal failure and the `VmFault` stand-in are X2.1's.
- **WS-C7.1:** the class comment of `Collection`'s parallel protocol is untouched.
- **WS-F4.2 and WS-T4.2:**
  - Readiness is serial through `make_transactional`, and every member is a `Head`.
  - D.2's item 2 is unchecked.
  - Candidates need the doom poll.

**Verification.**
- 1223 SUnit tests under each executor, 1147 passing and 76 skipped; main had 1206, with 1111 and
  95. A per-test diff shows only the 19 unskipped and 17 new tests.
- The fault-injection build passes 1186 and skips 37 under each executor.
- Under `MANYTALK_GC_STRESS=7`, the slice's rows, `TransactionalCollectionTest` and `TransactionTest`
  (110 tests) pass 95 and skip 15 under both executors, and `tx_families`' executor leg passes.
- 100 parallel seeds pass the new rows; reference seeds 1..300 pass the four interleaving packages.
- The owner's whole abandonment step is allocation-free under the guard.
- `scripts/check.sh` is green.

**Costs**, release, medians of 5 runs, base cb19739 → the slice:
- the `Plain` loop: 3 268 ms → 3 277 ms;
- G.5 outside a transaction, 10 µs bodies: 1 138 ms → 1 141 ms on one worker, 103 ms → 104 ms
  on 15;
- `tx_costs`: the empty transaction 1 040 ns → 1 035 ns, and the failure and retry sections equal
  within noise. Other agents' runs pushed the CPU to 5 % or more during the final run's rollback
  and detection sections; a quiet A/B of the same code showed parity with the base.
- Inside a transaction, for the record: a member costs about 1.95 µs against 0.64 µs for an M4
  invocation, with empty bodies. With 10 µs bodies, 1 545 ms on one worker (the inline loop:
  1 114 ms) and 2 166 ms on 15, since readiness is serial.

**The integrator's costs** across WS-T4.1's part 2, WS-A10.1 and WS-T3.1, measured on a quiet
machine (CPU below 5 %), release builds, alternating, base 5981a02 → main cb19739:
- the `Plain` loop, 5 runs each: medians 3 258 ms → 3 254 ms;
- `tx_costs`, medians of 5 runs, two rounds each, in milliseconds inside each loop:
  - the empty transaction 451/451 → 453/452;
  - the first owned write 1 119/1 127 → 1 109/1 109, a repeated one 1 093/1 093 → 1 089/1 080;
  - an owned read 969/966 → 954/952;
  - a `SharedStorage` read 506/511 → 502/504, a write 773/778 → 762/762;
  - a `var` read 702/701 → 703/706, a write 746/752 → 740/748;
  - a class-side slot read 714/710 → 707/713, a write 846/856 → 837/839;
  - the retry's rollback and re-entry unchanged (1 001 entries: 3.25–3.29 and 0.92 µs →
    3.21–3.25 and 0.92 µs).

The three slices left M5's transaction paths as fast as they were.

## Implementation notes (WS-X2.1: failure across child boundaries, 2026-10-22)

F.2, F.5's placement and arming, and F.6, over WS-T3.1's layers and WS-F4.1's members, on main
7d7daab. The hooks' bodies are `mt-tx/src/export.rs`'s; the placement is `mt_facilities::failure`'s
new `Placement::CurrentLabel` and `encode_placed`.

**Layers (F.5, G.4).**
- **The reservation.** `reserve_failure` allocates a layer's reservation (`NestedEntry`) in the
  worker's current allocation frame — the enclosing label's chunks, the layer's own label not open
  yet — and an outer entry's outside any attempt, as before. A spare lies in the chunks of the
  layer that keeps it, so a reservation always lies in its enclosing label's chunks.
- **The export.** `nested_crossing` detaches the layer's label before the export, so the
  description, its copies and projections go to the enclosing label; the recipient stays the
  layer's label; the discard finds the label detached.
- **The reconstruction** is built after the discard in the worker's current frame, the enclosing
  label, under exhaustion the layer's reservation delivered.
- **Removed:** `exchange_layer_reservation` and the detach and re-attach around the reconstruct
  hook (T3.1's departures 2 and 3).

**Arming at delivery (F.5).** `Export::{Description, Minimal}` carry an `Arming { tag, origin }`.
`export` pins them across the encoder and writes nothing into a reservation. The boundary frame
keeps the arming on its operand stack (`keep_arming`) across a hold at `#atomicRolledBack` or
`#nestedRolledBack`. `reconstruct` pins it with the reservation and the description,
`descriptive` takes the origin from it, and `deliver_reserved` writes `TAG`, `MESSAGE_TEXT`,
`ORIGIN`, `REASON` and `MINIMAL` together, the description, signal context and cause nil,
allocation-free. F.6's outer exhaustion (`abort_exhausted`) delivers `Process.reserved_failure`,
the outer boundary's, with the tag `#ResourceExhausted`, the origin `#error` and the reason
`#applicationExhaustion`.

**Members (F.2).**
- **The report label.** `complete_member_failure` takes a fresh id, opens it above the member's
  label (`begin_nested_attempt`), records it in the member's record (`Attempt.report`), runs the
  export and closes the label. A minimal record or a retry discards it at once. The hand-in moves
  it into `Contribution.report`.
- **Establishment.** A failure's establishment relabels the report label into the family's parent
  label (`commit_attempt(report, Some(parent label))`). Every other path discards it: an
  invalidation, an abandonment (at the hand-in, in the slot, at the owner's abandonment), an
  exhaustion, a doomed hand-in, and a rollback of the record before the hand-in.
- **Recipient and witness.** The recipient is `AbortBoundary { attempt: the member's label,
  receiving: the invoker's domain }` (`Interpreter::member_receiving_domain`: the operation's owner,
  its actor's in a turn). The encoder records each boundary verdict of its admissibility checks as
  a `VerdictEntry` (the value's tag, `Boundary(recipient)`), through `record_verdict_of`, which a
  member's record keeps.
- A member has no reservation; its aggregate entry carries the minimal record (F.6).

**Exhaustion (F.6).** A read of the export that cannot join the read set (`Conflict::Exhausted`)
makes the encoder answer `Encoded::Exhausted` and the hook `Export::Exhausted`. The outer boundary
and a layer's take `retry_attempt_for(.., Some(Exhausted))`, which aborts an outer attempt without
a retry. A member's boundary takes `member_conflict(.., Some(Exhausted))`, which hands in an
exhaustion. `FailureDescription of:` inside an attempt does the same. The VmFault stand-in of a
fatal member and a member's minimal record need nothing placed: no description, no reservation;
M4's delivery materialises their entries in the parent's attempt.

**`outer` and `pass` below a layer** (T3.1's open item 7, decided). ADR-019 L.1's rule and D33 apply
at the innermost open abort boundary. §20.14 says "handlers outside it are across the child's
abort boundary", and a forwarded search from below the layer would run them on the layer's
tentative state (§18.2). So `exceptionOuter`'s attempt function refuses, before effect and inside
the layer, an exception whose active handler lies below the innermost layer's `NestedBoundary`,
with `TransactionEffectError`; a handler inside the layer may handle it, otherwise it crosses as the
layer's failure. A transfer out (`return:`, `retry`, `resume:`) still merges the layer (G.3).
*Both replaced by slice NF1 (2026-12-24, ADR-019's amendment): a forwarded exception crosses the
layer's boundary, and its search goes on below the forwarding handler; a completion discards the
layer (§18.5).*

Departures from F and S:
1. **`Attempt.report`** (a layout change of the record, A.2 amended): F.2 does not say where the
   report label lives between the export and the hand-in. The record keeps it, so a fatal end's
   rollback can discard it.
2. **A layer's description in the enclosing label.** F.2 and G.4 place only the reconstruction
   and the reservation there. The description goes there too, by detaching the layer's label for
   the export, since a descriptive reconstruction carries it (§19.9).
3. **`Export::Exhausted` and `Encoded::Exhausted`** are new: without them an export's read past a
   member's bound would re-execute the member forever.
4. **The arming across a hold** is kept on the boundary frame's operand stack, which F.5 leaves
   open.
5. **`abort_exhausted`'s tag** is `#ResourceExhausted` and its origin `#error`, F.6's "minimal
   `ResourceExhausted` failure"; F.5 names no tag for a delivery with no exception.
6. **A minimal record's or a retry's report label** is discarded at the export, not with the
   contribution: nothing refers into it.
7. **Call sites changed** (S: "X2.1 changes the hooks' bodies in export.rs, not their call
   sites"): `transactions.rs`' `abort_crossing`, `abort_exhausted`, `nested_crossing` and
   `rollback_attempt`, and `families.rs`' member failure path, as the brief asks.
8. **Left as built:** an export's `Retry` answered for a `Conflict::Doomed` read re-executes a
   member (the member meets the doom at its next read); the export's verdicts of a reference-free
   value, admitted without a check, are not recorded.

**Tests.**
- Unskipped: F-34.3-103, C-6-006, F-34.3-222's placement leg, F-34.3-181's layer leg, and the
  layer legs of F-34.3-184 and X-27.6.10-03 (encoding, reconstruction, entry). The member's
  exhaustion leg still needs WS-A10.2, unmerged.
- New: `ChildFailureExportTest` (four tests: a member's description, a layer's description and a
  layer's delivered reservation refused by the enclosing transaction's abort; the description
  committed with the parent), `NestedTransactionTest >> testOuterAndPassBelowALayerAreRefusedInsideIt`;
  in `transactions.rs` the layers' reservations in their enclosing labels (two existing tests
  extended), the layer's failure in the enclosing layer's chunks, the member's description
  relabelled into the parent, an invalidated failure's report label discarded (a mutation that
  keeps it fails the test), and the outer exhaustion's armed delivery; in `hooks.rs` an export
  that retries leaves the reservation unarmed, and the delivery arms it.
- On the base binary, F-34.3-222's placement leg, `ChildFailureExportTest`'s three refusals and
  the `outer`/`pass` leg fail. F-34.3-103, C-6-006, 181's leg and the three exhaustion legs passed
  there already, on WS-F4.1's and WS-T3.1's interim paths.

**Verification.**
- `scripts/check.sh` is green.
- Both executors: 1228 SUnit tests, 1155 passing and 73 skipped; the base had 1223, 1147 and 76.
  A per-test diff shows only the seven unskipped tests (four passing, three skipping without the
  feature) and the five new ones (four passing, one skipping without the feature).
- The fault-injection build: 1198 passing and 30 skipped under both executors (base 1186 and 37).
- Under `MANYTALK_GC_STRESS=7` in a debug fault-injection build, `NestedTransactionTest`,
  `Conformance-Exhaustion`, the transaction-export classes, `ChildFailureExportTest`,
  `ConformanceCallbackIdentityTest`, `ConformanceTransactionalAllocationTest` and
  `TransactionalCollectionTest` pass 105 and skip 4 (WS-A10.2's) under both executors.
- The interleaving packages pass over reference seeds 1..300 (148 tests, 120 passing, 28
  skipping), and the slice's classes over 100 parallel seeds of the fault-injection build.

**Costs**, release builds of the base (7d7daab) and the slice, alternating, after the machine was
quiet (below 5 %; the readings before each run 4.6–6.2 %, one at 9.9 %, and `tx_costs` marked its
own sections at 5–7 %):
- `tx_costs`' `failures` section, two rounds of medians of five, µs per failure inside a
  transaction: `Error signal:` 17.15/17.50 → 17.50/17.45; `ConformancePayloadFailure` with 0, 64
  and 1 024 elements 20.05/19.95 → 19.95/19.95, 20.90/21.05 → 20.80/20.90 and 42.30/38.80 →
  38.25/38.55; the reserved failure under fault injection 15.80/16.00 → 15.95/15.95. Equal within
  noise.
- One layer's discard, 20 000 `atomicNested:` layers failing with an `Error` handled in the
  enclosing transaction, six runs each: 380–387 ms → 314–323 ms, against 48–54 ms → 55–57 ms for a
  flattened `atomic:` in the same place, so the layer's added cost falls from about 16.7 µs to
  13.2 µs. The detach and re-attach around the reconstruction are gone, and the reconstruction is
  allocated in the frame the worker already has.

## Implementation notes (WS-A10.2: plans' grants inside transactions, 2026-10-22)

H.2, H.3, H.5, H.7, I.5, I.6 and I.8 over WS-F4.1's members and WS-A10.1's grants, on main 7d7daab
merged with 92b886f (WS-X2.1).

- **Admission (H.2).** `admit_positions` resolves a plan inside an attempt through
  `plans::resolve_requests_of`: the requests take the class `TransactionLocal(age)` from the
  issuer's family, a member's validation is recorded in its witness (`validate_borrows_recorded`,
  one entry per request), and the explicit allocation leases are of the same class
  (`AllocationGrantRequest::of_class`). `plans::install_requests` installs them as M4 does, in
  the round that advances the shared epoch for a shared region (I.7); `hold_for_positions` records
  each per-position grant's position (`set_grant_position`, D.3's `Position` decider). A request
  that meets a pending count the transaction does not outrank (`Refusal::Pending`) retries the
  admitting attempt, which waits for the count (`RetryWait::Pending`, I.5); a member's retry dooms
  its transaction.
- **Default leases (H.2, H.5).** A member's default allocation lease, created at its first
  allocation in its default domain inside its attempt, is marked transaction-local in the
  fresh-storage table (`set_default_class`: `DefaultLeaseRecord.class` and `held_for`), with no
  lease record. Fresh verdicts tell its locality as grant verdicts do (`Consulted`,
  `fresh_locality`, `fresh_family_default`); the tables count the local defaults, so
  `classify_refusal` asks nothing new while there are none (`has_local_exclusions`).
- **Members (H.3).** A member's `AuthorityContext` holds its position's leases, a sequential
  lending's lease while it holds it and the operation's own leases, from its materialisation and
  again from each re-execution (`member_leases`): `EntryCheckpoint` keeps no leases, so the
  re-execution's context is rebuilt from the ledger, which also undoes a deferred return (E.1).
- **Returns (I.6).** The owner returns a member's grants at its establishment, after the merge or
  the discard and before `establish_position` and the end of its default lease
  (`return_member_grants`, in `establish_member` and `establish_exhaustion`); the operation's own
  when it ends, before its outcome is delivered; an abandoned operation's once every member has
  stopped and discarded its contribution, before the retry (`return_operation_grants`). Each
  return goes through `return_lease`, waking its waiters under the lock that removes the grant.
  `return_local_grants` stays a check.
- **Sequential lending (H.5, I.5).** The member installs its position's grant at its start, in
  `callbackLeaseGranted`'s attempt function (`begin_sequential_grant`), after
  `pending_regrant`: an older transaction's registration dooms its transaction; an ordinary
  waiter's count parks it, registered among the count's waiters, until the count clears (since the
  amendment on whom a regrant waits for, only a waiter that no live transaction-local grant keeps
  waiting).
- **Deferred return (H.7).** *Removed for 0.10.0 ("Amendment: no lease returned inside a
  transaction").* `leaseReturn`'s attempt function (`lease_return_in_attempt`) defers
  a member's return of its own active transaction-local lease: the lease leaves its context, the
  caches are flushed, the handle's `LEASE` and `STATE` are written under the undo log, the lease
  is pushed on `Attempt.deferred_returns` and the verdict entered (`Lease`, `Own`), after
  `#leaseReturnBeforeAcceptance`. It completes when the owner returns the member's grants. A
  discarded `atomicNested:` layer undoes the returns above its mark (`LayerMarks.deferred`).
  Every other return inside an attempt is `TransactionEffectError` before effect.
- **Temporary footprints (H.5).** `leaseTemporaryFootprints`' attempt function admits only a
  lease of the current transaction (its class), records the ids in `Attempt.temporaries` and the
  verdict (`Tag`, `Lease`, `Own`); a rollback, a member's discard and a discarded layer (above
  `LayerMarks.temporaries`) invalidate them, as their lease's return does. Over an ordinary
  lease: `TransactionEffectError`.
- **Diagnostics (I.8).** `RuntimeDiagnostics leases` records gain a seventh field, the
  transaction's age (`nil` for an ordinary lease), beside `#transactionLocal`.
- `mt-tx`'s registry: `leaseReturn` and `leaseTemporaryFootprints` are `Transactional` with
  attempt functions; no row is staged any more (diagnostic 20, forbidden 66, transactional 140).

Departures from H and I:
1. **A sequential regrant that waits parks the materialised member** at its start, inside its
   attempt and before its callback, on the count's queue, and asks again when woken. I.5 leaves
   the position unmaterialised and has the last release request a driver. A driver has no frame to
   park, and serial readiness leaves nothing else to run.
2. **`#leaseReturned` for a family's returns** passes once per return step, in the owner's name and
   frame, through `Scheduler::pass`: recorded, never held, and never bound to a member's name.
3. **H.5's "fresh-storage grants return before establishment"** is built as I.6 has it: at the
   establishment, after the merge or the discard, before the outcome is recorded.
4. **`#leaseReturned`'s bookkeeping allocates** (the owner's name) in an abandonment's last step,
   as a settlement's does. The guarded discard step allocates nothing.
5. **Two fixes in WS-F4.1's code.** `run_acceptor` re-checks the doom when it finds the operation
   settled: a member that doomed the transaction and settled abandoned between the owner's check
   and its read of the scope's state, under the parallel executor, was delivered as finished, its
   cancellation reaching the parent. And the frozen view is rooted across `install_requests`'
   world stop and thawed back into the parent when the installation is refused.
6. **The stage-6 vocabulary gains `awaitBeforeAccess`** (R.5 amended). A queued `SharedStorage`
   access passes `#awaitParked` and `#awaitBeforeAccess`, never `#sharedWriteBeforeAcceptance`
   (ADR-019's notes of WS-A9.2). F-34.3-080, 081, 083, 088 and 025 read the writer's performing
   arrival there; R.1's text of 083 and 088 is unchanged.
7. **F-34.3-083's writer begins after the member's nested admission.** WS-A10.1's count holds back
   every overlapping transaction-local establishment, a delegated sub-borrow beneath the
   transaction's own grant included, so a nested plan over a footprint an ordinary waiter waits
   for dooms the transaction. An exemption for establishments beneath a grant the transaction
   holds over the footprint would remove it.
8. **F-34.3-084 and 105** assert the error their constructions meet (R.2). 105's construction and
   084's first are refused at the admission with `OwnershipError` naming §4.21.2. 084's second, an
   outside fork under `BorrowRequest exclusive:` of the member's footprint, is refused with
   `OwnershipError` for the issuer's authority (§4.15.2).
9. Test details: F-34.3-085 handles the `BorrowConflict` inside the scope body (a fork's failure
   otherwise). F-34.3-088's manager awaits `#awaitBeforeAccess` before it lends.

For the slices after it:
- **WS-F4.2:** `begin_sequential_grant` assumes serial readiness: no grant of its own operation
  exists at the regrant, so a sequentially lent member must stay a head (H.5). The returns sit
  before `establish_position`, and `member_leases` rebuilds a re-executed member's context. The
  doom re-check is in `run_acceptor`'s `Settled` branch.
- **WS-T4.2:** members' witnesses gain entries for nested plans' validations, deferred returns and
  temporary footprints.
- **WS-C7.1:** plans inside a transaction now grant, for Example 15 and E-33.6-04.
- **WS-E7:** `diag.grants` shows the new field as `field7` until `ToolSession leaseFieldNames`
  names it `transaction`.

**Tests.**
- Unskipped (20): the fifteen tests of `Conformance-TransactionLocal`, F-34.3-102, 105 and 135,
  F-34.3-090's grant leg and the member's exhaustion leg of F-34.3-184 and X-27.6.10-03 (WS-X2.1
  merged first).
- New: `TransactionLocalGrantTest` (9): the deferred return completed at the establishment,
  undone by a re-execution, dropped with a discarded layer; an ordinary lease's return refused;
  the abandonment's returns after `#familyDoomed` and the discard, before the retry; temporary
  footprints over an ordinary lease refused; a sequential lending, its regrant waiting out an
  ordinary waiter and dooming a younger holder. Changed: `TransactionalCollectionTest >>
  testAPlanThatLendsGrantsTransactionLocally`, `SharedRegionTest >>
  testLendingInsideATransactionGrantsTransactionLocally`. Unit tests in `fresh.rs`.

**Verification**, on the merge with main 92b886f:
- `scripts/check.sh` is green.
- Both executors: 1237 SUnit tests, 1183 passing and 54 skipped; main had 1228, 1155 and 73. A
  per-test diff shows only the 19 unskipped tests that need no feature, the 9 new ones and the 2
  renamed. The fault-injection build: 1227 passing and 10 skipped under both executors (main
  1198 and 30).
- The interleaving packages (the transaction, shared-access, borrowing, transaction-local,
  allocation and closed-children packages) pass over reference seeds 1..300: 139 tests, 130
  passing and 9 skipping (WS-T4.2's and WS-F4.2's). The slice's classes (82 tests with
  `ConformanceTransactionExhaustionTest`) pass over parallel seeds 1..100, in the plain build (75
  passing, 7 skipping without the feature) and the fault-injection build (82 passing).
- `tx_grants` (18) passes under `MANYTALK_GC_STRESS=7` and 100 runs in a row; the slice's classes
  (75 tests) pass under `MANYTALK_GC_STRESS=7` under both executors.

**Costs**, release builds of main 92b886f and the slice, alternating, medians of five runs, each set
started on a quiet reading (below 5 %); other agents pushed the CPU to 5–9 % during some sections,
and `tx_costs` marked them.
- The `Plain` benchmark (the barrier's cache-hit path): 3 224 → 3 281 ms in a noisy first set,
  then 3 239 → 3 250 ms and 3 242 → 3 254 ms on quiet ones.
- G.5 outside a transaction, 10 µs bodies (`parallelCollect:`): 1 134 → 1 141 ms on one worker,
  103 → 103 ms on 15.
- `tx_costs`, two rounds: the empty transaction 997.5/995.0 → 992.5/997.5 ns per attempt; 2 000 000
  `SharedStorage` reads inside transactions 511/519 → 521/519 ms.
- For the record: 2 000 `parallelDo:` of four members whose plan lends one `SharedStorage`
  read-only take 102–103 ms outside a transaction and 124–131 ms (median 125) inside one, about
  51 and 63 µs per operation.

**The integrator, at the merge** (main 92b886f): the administrator's decision on F-34.3-084 and 105
is recorded under "The administrator's decisions" ("A later decision"), in the roadmap's D35 row and
in the CHANGELOG, and the quotations in R.2, the plan and the two tests give the administrator's
words exactly. Departure 7 stays open for WS-F4.2: a nested plan beneath a grant the transaction
already holds, over a footprint an ordinary waiter waits for, dooms the transaction. The whole-outer
retry returns the grant, so the waiter performs first and progress holds (I.5), at the cost of a
retry that an exemption for establishments beneath the transaction's own grant would avoid.

## Implementation notes (WS-C7.1: examples 4, 15 and 26, 2026-10-22)

S's C7.1 over WS-F4.1's members, WS-X2.1's failures and WS-A10.2's plan grants, on main 31c3341.
Corpus and documentation only: every example ran on the runtime as merged, and no runtime gap
was met.

**The examples** (`Examples-ProgrammingModel`, R.1; each with its narrative in
`docs/understand/programming-model/` and its line in that directory's README):
- **4, `Example04TransactionDiscardsInsertedNode`** (E-33.6-04). Example 3's insertion inside
  `Transaction atomic:`: a `parallelCollect:` of three callbacks under `(BorrowRequest
  exclusiveEach: slots) , (AllocationRequest into: region named: #growth)`, each inserting a node
  into its lent slot; the third logs, fails and logs its cleanup in an `ensure:` block. Unhandled,
  the transaction aborts: no node is left, the siblings' neither, no log entry, and a
  `TransactionFailure` tagged `#CollectionFailure` reaches the handler outside (the aggregate has
  no escape schema, §19.8). Handled inside, the handler already finds slot 3 empty (D.4: the
  discard precedes the delivery), and the commit publishes the siblings' nodes only. The cleanup
  runs in both (a checkpoint note) and its writes go (§20.4). The contrast with example 3 is a
  table in the narrative and a paragraph in the class comment.
- **15, `Example15TransactionalRollback`** (E-33.6-15, R-4.22.11-02) fills M6.0's skeleton.
  `build:` and `build:allocating:` are `TreeBuilder`'s two constructions with two statements
  added: each builder notes its node (a checkpoint arrival), and `#b2`'s builder then fails. The
  plan is `#root` (`#a` (`#a1`, `#a2`), `#b` (`#b1`, `#b2` (`#b21`, `#b22`))). No level handles
  the failure, so both kinds of §4.22.9's discard occur on the way out — `#b2`'s own allocations,
  and the successes merged into `#b2` and then into `#b` — and the abort takes `#a`'s subtree.
  The first test builds under default leases in the owner's region, the result meant for a holder
  node the region held before: the holder is unchanged, also after a collection of the heap, the
  notes show the seven nodes built, and no transaction-local grant is left. The second test is the
  construction into another region through explicit leases (S: "if it runs inside a transaction
  now"; it does): a one-position `parallelCollect:` grants the root lease, the builders the
  descendant ones, and every explicit lease has returned afterwards.
- **26, `Example26TransactionOrderIsNotAuthority`** (E-33.6-26), over its own fixture
  `ExampleTwoSlotStorage` (`new`, `storage`, `slotFootprints`, `disjointPlan`, `sequentialPlan`).
  Three tests: §20.13.2's counterexample, the conformance test's body verbatim (`answers =
  #(#denied #updated)`, `(storage at: 2) = 99`, both grants accepted at the admission, none
  withheld); §20.13.3's qualification inside a transaction — C0 writes slot 1, its grant returns
  at its establishment, and C1 then reads 7 from it —; and the remedy, slot 2 lent sequentially:
  C0 reads it, C1 writes it.

**Comments and documentation.** `Transaction`'s class comment is rewritten (S): the protocol,
`atomic:` with flattened nesting, `atomicNested:` as a closed child (outer and pass below a layer
included), the transaction-compatible collections and what stays refused, effects, shared state
and what is built. `Collection`'s class comment gains the parallel protocol, its staging (M6a's
serial members, M6b's ahead execution) and §20.12.3's latency consequence (F.7), with a pointer
from `Kernel-Structured`'s package comment. `Example29MinimalFailureUnderExhaustion`'s comment and
narrative now say that the transactional halves of §27.6.10's row 3 are conformance tests: the
outer boundary's stage 5's, a closed child's stage 6's (R.3). getting-started's section 9 gains
closed children, `atomicNested:` against a flattened `atomic:`, and a collection inside a
transaction, each snippet run under both executors; section 10 names M6b. The package comments of
`Examples-ProgrammingModel` and `Kernel-Transactions`, corpus/README, docs/maintain/conformance.md's stage-6
rows, the roadmap, architecture, README and CHANGELOG follow.

**Matrix and plan.** `conformance_sync.py --sync` linked the new tests: E-33.6-04 (2), E-33.6-15
(2), E-33.6-26 (3), R-4.22.11-02 (5). The examples' runs — the package over reference seeds 1..300
and parallel seeds 1..30, `--coverage` — were ingested with `--require-mode reference,parallel`:
the four rows went to `passing`, no other row changed, and `docs/maintain/coverage.md` was rewritten. The
stage-6 plan's four entries settle their `blocked_by` on the facilities the tests rest on, and
their assertions and ambiguities describe the tests as written. R-4.22.11-02's note says how its
tests meet "ordinary partial progress; transactional rollback" (R.2).

Departures:
1. **R-4.22.11-02 lists five tests**, not four: example 15's second test is the transactional
   rollback of the row's second construction, so it claims the row too. `tools/tests/
   test_stage_plan.py` pins the row `passing` with five tests and the two unlinked example rows
   that are left (WS-C7.2's).
2. **Example 26's own fixture** (the plan's ambiguity entry records the choice). The example
   depends on no conformance package, and its fixture is part of what it documents.
   `ExampleTwoSlotStorage` is built as `ConformanceAuthorityPlanFixture` is, two slots of a shared
   region's Array, and adds `sequentialPlan`.
3. **Example 15's builders are `TreeBuilder`'s constructions with a note and a failure added**:
   `TreeBuilder` itself never fails. "The region holds nothing new" is observed as nothing
   reachable from the owner's holder, the notes, no transaction-local grant and the explicit lease
   count: the corpus has no census of a region's objects, and the chunks' discard (H.5) is checked
   by the debug builds' heap assertions under `MANYTALK_GC_STRESS`.
4. **Example 4 has three callbacks**, R.1 one failing child: the parent's recovery has siblings
   whose work commits. The failing one is the last, as the failing builders of example 15 are,
   so that no decision derived from a failure (§20.7) makes the outcome schedule-dependent.
5. **`Collection`'s parallel protocol has no class comment of its own** (its methods are
   `Kernel-Structured` extensions): the text went into `Collection`'s class comment, where F.7
   puts it.
6. **Stale text fixed beyond S's list**: `SharedRegion`'s class comment still called lending inside
   a transaction staged; example 3's comment and the narratives of examples 3, 12 and 14 now link
   examples 4 and 15.
7. **The ingest covers the examples' runs only**: rows whose tests passed in other slices, such as
   R-20.13.2-01, stay `planned` until the stage-6 gate ingests every package (R.6).

For the slices after it:
- **WS-F4.2:** `Collection`'s and `Transaction`'s class comments and getting-started say that members
  run one after another (M6a); ahead execution changes those sentences, not the latency paragraph.
  Examples 4, 15 and 26 put their failing members last so that their outcomes hold under ahead
  execution too; example 26's third test relies on J.3 (a candidate that meets a preceding
  position's grant waits for its turn) or on D.2's item 3 re-executing it.
- **WS-C7.2:** examples 24 and 25 add their narratives beside these three; the README of
  `docs/understand/programming-model/` names them as M6b's.

**Verification.**
- `scripts/check.sh` is green, `manytalk lint corpus` included (no finding).
- Both executors: 1243 SUnit tests, 1190 passing and 53 skipped; main had 1237, 1183 and 54. A
  per-test diff against main's corpus shows only the six new tests and example 15's unskipped
  one. The fault-injection build: 1234 passing and 9 skipped under both executors (main 1227 and
  10).
- `Examples-ProgrammingModel` (43 tests) passes over reference seeds 1..300 and parallel seeds
  1..30, 42 passing and example 29 skipping without the feature.
- In a debug build, the three examples' 7 tests pass under `MANYTALK_GC_STRESS=7` under both
  executors and under `MANYTALK_GC_STRESS=1` under the reference executor, and the whole package
  under `MANYTALK_GC_STRESS=7` under both.
- No runtime code changed, so no cost was measured.

## Round 1's costs (integrator, 2026-10-22)

Release builds of 7d7daab (WS-F4.1's merge) and main 89e6034 (after WS-X2.1, WS-A10.2 and
WS-C7.1), alternating, each set started on a quiet reading (below 5 %). The machine was in use
during some `tx_costs` sections, which the bench marked at 5 to 27 %.

- **Outside transactions: no regression.** The `Plain` loop's medians, two sets: 3 310 and 3 293 ms
  for the base, 3 260 and 3 266 ms for main. G.5's `parallelCollect:` with 10 µs bodies: 1 151 to
  1 169 ms against 1 131 to 1 151 ms on one worker, and 103 to 114 ms against 102 to 115 ms on 15.
- **Failure publication is faster.** In µs per failure inside a transaction, two rounds:
  `Error signal:` goes from 17.10/17.10 to 16.30/16.25. `ConformancePayloadFailure` with 0, 64 and
  1 024 elements goes from 19.85/19.85, 21.25/20.95 and 38.50/38.65 to 19.10/19.75, 20.25/19.95
  and 35.10/35.15.
- **Unchanged:** an internal retry's rollback and re-entry, and the empty transaction (about 1 µs
  per attempt).
- **An access inside an attempt is 2 to 3 % slower** (about 7 to 10 ns), and the slowdown came
  with WS-A10.2's merge. The rollback section ran three more rounds in rotating order, adding the
  X2.1 merge (92b886f). It shows ms per 3 000 000 accesses inside attempts:

  | access | base 7d7daab | X2.1 merge 92b886f | main 89e6034 |
  |---|---|---|---|
  | owned write, first in the attempt | 1 114, 1 123, 1 121 | 1 115, 1 120, 1 118 | 1 156, 1 147, 1 140 |
  | owned write, repeated | 1 075, 1 102, 1 077 | 1 084, 1 093, 1 079 | 1 107, 1 104, 1 113 |
  | owned read | 974, 962, 968 | 985, 968, 972 | 994, 987, 989 |

  A `SharedStorage` read inside a transaction went from 509 and 510 to 518 and 516 ms per
  2 000 000. WS-C7.1 changed no code, only comments in kernel classes. WS-A10.2 changed nothing on
  this path: `exec.rs`'s owned-write path, the barrier's cache hit and the undo filter are
  untouched, and its additions are slow paths and attempt fields. The likely cause is therefore
  code generation, an inlining or layout change in the crates WS-A10.2 grew, `mt-authority`'s
  `fresh.rs` and `grants.rs` most of all. This is a hypothesis; it is not verified.
- **Baseline.** The slices of round 2 measure against main 89e6034. M7's §34.4 baseline, which
  tries `#[inline]` on the hot accessors first (D34), takes the case over unless a slice before it
  finds the cause.

## Implementation notes (WS-E7.1: families in the provisional-attempts view, 2026-10-22)

N.1 and N.2 over WS-F4.1's families and WS-A10.2's grants, on main 7bb91c2; I.8's `diag.grants`
naming, and `browser_check.py --attempts`' family leg (S: E7.1's *Verifies* row).

- **N.1, the records.** `attemptsSnapshot` (`transactions.rs`) answers seventeen elements per
  record, ADR-019 N's eight first, unchanged in index: then `grants` — the live `TransactionLocal`
  leases, active or returning, whose holder is the process (`Ledger::live_leases`, once per
  snapshot) —, `layers` (the open `atomicNested:` layers), and a member's `parent` (the owner's
  pid), `position`, `mode` (`#head`, `#candidate`), `member` (its state), `outcome` (a complete
  member's candidate outcome kind: `#succeeded`, `#failed`, `#cancelled`, `#exhausted`) and
  `reexecutions`, all `nil` for an outer attempt; last `family`, the entry of the family whose
  parent the attempt is: `{ owner. positions. frontier. succeeded. failed. cancelled.
  invalidations. reexecutions. window. unstarted. doomed }`, `nil` otherwise. A member is listed
  under its transaction's age, so a family sorts after its parent; one whose record is handed in
  — complete and waiting on `#turn`, re-executing, abandoning — is listed from its family's slot
  (`TxFamily::slot_view`). `RuntimeDiagnostics processes` marks it too (`in_transaction`).
- **Reading the family.** The scheduler's slot lock is held only to clone the `Arc`s a process
  reaches: its record's member link, its parent's `operation`. Each family is then read under its
  slot lock (`census`, `slot_view`, allocation-free) and from its atomics (`frontier`, the
  doom). No `Arc` outlives the snapshot's first allocation.
- **The counts the family keeps** (the brief's "smallest read accessor"; nothing changes
  behaviour). `TxFamily` gains `invalidations: AtomicU32` and `reexecutions: OnceLock<Box<[AtomicU32]>>`,
  one count per position. `families.rs` adds one relaxed add in `invalidate` and one in
  `step_child_reexecute`. The per-position counts are allocated at a family's first re-execution,
  never at admission, and a re-execution allocates its fresh record anyway. Nothing is added to
  admission, a member's accesses or an establishment.
- **N.2, the view.** `diag.attempts` reads the records generically (`describeAttempt:`), the
  family entry under `familyFieldNames`. It answers them as a tree (`treeOf:`): each record whose
  parent is not listed, followed by its family's members in position order, depth first, each
  with its `depth`. Each family entry lists its listed members' pids (`members`), and the totals
  add `families`, `members` and `byMember`. `<mt-processes>` draws the parent's row, a row with
  the family's counts, and the members indented by depth. Each member carries a badge for its mode
  (head or candidate), and a complete member's outcome carries the badge *provisional*
  (§20.12.1: established in logical order, after which the member settles and leaves the list).
  The section's *diagnostics* badge covers the Layers and Local grants columns. `lifecycle.*` is
  unchanged, so it shows no member and no transaction-local grant: a test holds a family whose
  operation holds a transaction-local grant of a kept shared region's footprint, and
  `lifecycle.regions`, asked by the manager, lists the ordinary grant alone.
- **I.8.** `ToolSession leaseFieldNames` names WS-A10.2's seventh field `transaction`, and the
  Regions view shows it as a column of its own.

Departures from N:
1. **A fifth member state, `#abandoning`** (a member of a doomed transaction that has not
   settled; a detector held at `#familyDoomed` among them), so that such a member is not reported
   running. A member whose boundary has received its transfer but whose outcome is not complete
   yet (its result being validated, its failure exported) is `#running`; one held at
   `#childCompleted` is `#complete`. While the owner establishes a member — the slot taken, under
   the parallel executor — the member is `#complete` with no outcome.
2. **Two fields beyond N.1's family entry:** `unstarted` (the positions not started: in M6a the
   later positions waiting for their turn) and `doomed` (E.3). `owner` repeats the parent
   record's pid, so that the entry stands on its own.
3. **One entry per family, in its parent's record** rather than a list beside the records. The
   tree is what N.2 shows, and the bound covers both. A family whose parent is not listed has no
   entry, and its members are listed with their parent's pid: this happens when the owner's
   record went at a fatal end (D.6), or when another worker runs the parent at the moment of the
   snapshot (parallel executor). `diag.attempts` then puts those members at depth 0, and the page
   says whose members they are.
4. **Grants by holder.** A member's `grants` counts its per-position grants. The operation's own
   grants (a footprint lent read-only to every invocation: one grant for the whole operation,
   `structured.rs`' `accept_operation_leases`) are held by the owner's pid and counted on the
   parent's record.
5. **An established member is no longer listed:** the family's counts take it over. In the step
   between its establishment and its settlement, `RuntimeDiagnostics processes` still marks it.
6. `position` counts from 0, as ADR-020's C0. `diag.attempts`' `limit` now cuts the tree's
   order, which keeps the snapshot's oldest-first order between transactions.
7. **Names are copied** (a fix beyond N, found by the slice's test under `MANYTALK_GC_STRESS`).
   `attemptsSnapshot` and `processesSnapshot` answered a process's `NAME` oop itself. A member
   names itself inside its callback, so its name lives in its member's chunks, and a snapshot
   kept past the discard of the contribution held a reference into discarded chunks: the
   collector cleared it, and B.7's debug check failed. Both selectors now answer a `String` name
   as a completed copy of their own (`transactions::diagnostic_name_copy`). A `Symbol` is answered
   as it is, being interned outside every attempt. `processesSnapshot` is in WS-F4's
   `primitives/concurrency.rs`; the change there is that one read. *Since 2026-12-27* `Process >> name:`
   stores a completed copy that lies outside every attempt, a member's too (ADR-019 C.6), so a name
   itself no longer points into one. The snapshots copy all the same, and show U+FFFD for bytes that
   are no UTF-8, so that they answer whatever the slot holds.

**For round 3's browser checks.** Every member is the head until WS-F4.2 (M6b), so the live family
leg checks `#head` only, and the candidate's marking is left to round 3. The synthetic family
rendering checks the page's candidate badge, its provisional mark and its nested families with
stubbed answers.

**Tests.**
- `FamilyDiagnosticsTest` (new, 3):
  - a member held inside a layer under its parent's family entry while the later positions wait,
    with `attempts: 1` answering the parent;
  - the counts after an establishment, a failure and a re-execution, in two snapshots;
  - a failed member waiting on `#turn` provisionally, with its per-position transaction-local
    grant.
- `ToolSessionTest`: 2 new tests (a family as a tree, its local grant only as diagnostics and never
  under lifecycle; the tree order of synthetic records), and 2 changed (a held attempt's record has
  18 keys; a lease record's seventh element is `transaction`).
- `family.rs`: a unit test of the census, the slot view and the counts.
- `tools/tests/test_browser_check.py` (new, 5): the family leg's doit, its predicate and its
  assessment, and the synthetic tree.

**Verification**, on main 7bb91c2 (unmoved):
- `scripts/check.sh` is green.
- Both executors: 1248 SUnit tests, 1195 passing and 53 skipped; the base had 1243, 1190 and 53.
  A per-test diff shows the five new tests and nothing else. The fault-injection build passes 1239
  and skips 9 under both executors.
- Under `MANYTALK_GC_STRESS=7`, debug builds of both executors pass the slice's classes with
  `TransactionalCollectionTest` and the transaction suites: 148 tests, 145 passing, 3 skipped
  without the feature. This run found the name defect above.
- Over 100 parallel seeds, those classes and `Conformance-ClosedChildren` (94 tests) pass, 9
  skipping for WS-F4.2 or the feature. Over reference seeds 1..300, `FamilyDiagnosticsTest` and
  `ToolSessionTest` (43 tests) pass.
- `browser_check.py` ran against a throw-away server on port 8799 and every `ok` was true:
  - `--attempts`: held, rendering, access, `families_rendering` and `families`. The family leg's
    owner showed positions 3, frontier 1, 1 succeeded, 1 not started, window 0. Its member showed
    position 1, head, complete, a provisional success, waiting on `turn`, 1 local grant, depth 1.
    The doit answered `'committed 60'`, and the family was gone afterwards.
  - `--two-tabs`, the default check and `--regions` (its shared leg included).
- No hot path changed (two relaxed adds on the invalidation and re-execution paths), so no cost was
  measured; the machine was not quiet during the slice.

**The integrator, at the merge** (main 7bb91c2): the merged tree passes `scripts/check.sh`, both
executors' suites (1248 tests, 1195 passing, 53 skipped) and the fault-injection build (1239
passing, 9 skipped). The interleaving packages with `FamilyDiagnosticsTest` and `ToolSessionTest`
pass over reference seeds 1..100 (243 tests, 233 passing, 10 skipping), and the family classes over
parallel seeds 1..30 (238 tests, 224 passing, 14 skipping). All four browser checks pass, every `ok`
true: `--attempts` with its family legs, `--two-tabs`, the default check and `--regions`. Under
`MANYTALK_GC_STRESS=17` in a debug build, the transaction classes with the slice's pass under the
reference executor (376 tests, 352 passing, 24 skipping). Under the parallel executor, seven
`ToolSessionTest` tests exceeded the executor's default limit of 10 s per test. Five of them are
the older `code.*` reflection tests, and the slice changed nothing they run. With
`--timeout 120`, `ToolSessionTest` and `FamilyDiagnosticsTest` pass, 43 of 43. WS-D6.2's gate
gives its GC-stress runs under the parallel executor a longer per-test limit.

## Implementation notes (WS-T4.2: the candidate's view and its witness, M6b, 2026-10-22)

C.3's candidate, D.2's items 2 and 3 for candidates, D.3's datums, J.3's promotion and F.6's
witness bound, at the TM level, on main 7bb91c2 (code-identical to 89e6034). Members still run one
at a time: the interpreter's half — the window, materialising candidates, promotion at a
safepoint, the turn waits, the doom poll — is WS-F4.2's, so M6a behaves as before.

**The candidate's view (C.3, D.3).**
- `Tx::with_view(view, witness)` takes the member's witness log beside its family view.
  `mt_interp`'s `tx()` and the fold pass the record's `witness`, so a member linked as a
  `Candidate` records its datums with no further interpreter change.
- A candidate's read answered by P, the parent's chain or the base records `(location, word)`
  once the read is valid: for a base read after it is recorded in the read set, an extension
  included. The word is an oop's bits for a pointer-valued location (`reference`, relocated by the
  collector) or a unit's contents. `Tx::write_unit` reads its unit through the view, so it
  records the unit too.
- A read its own redo answers records nothing (§16.7.9). The head and an outer attempt record
  nothing and pay one test of the view.
- The log's datums are deduplicated by a direct-mapped filter, as its verdicts are.

**The datum validation (D.2 item 2).** `witness_holds(heap, witness, delta)`: for every datum, D
holds no entry for its location, or one whose word equals it — an oop's bits, or a unit's
contents; a pointer datum never equals a unit's entry. `validate_contribution` checks it between
items 1 and 3, the order of C.8's model, for every contribution that holds datums, under the delta
lock (none taken for a head), and refuses a candidate's exhausted log.

**Promotion's validation (J.3).** `validate_promotion(tables, heap, family, rv, reads, witness) ->
Validation`, in the model's order:
1. the family extension when `rv` exceeds the family's (a stale retained read: `Doomed`);
2. the log not exhausted, and its datums against D, which is stable at the candidate's turn;
3. its base reads.

`Valid`: the caller sets `MemberLink::mode` (and the slot's) to `Head`; since `tx()` reads the mode
per access, the member reads D from its next access on. `Invalid`: it discards itself and
re-executes as the head (E.2). Item 3 is not a promotion check: the verdicts recorded as a
candidate meet it at the establishment.

**The bound (F.6).** Datums and verdicts share `WITNESS_ENTRIES`. A datum the log cannot take
answers `Conflict::Exhausted`, and so does every later read that would record one.

**The harness (`tx_families.rs`).**
- The plan lends the cell `g` to position 0 and `h` to position 1, exclusive transaction-local
  grants held from the admission to their holder's establishment. Position 0 is denied `h` by a
  later grant, a verdict that holds. Position 2 reads both through D as the head; as a candidate
  it meets two preceding grants.
- Each family transaction draws its transfer `d`, `D` or 0. A move by 0 writes the word the base
  holds, so a candidate's datum then agrees with D and it is established without a promotion.
- The owner sets the turn flag of the frontier's running or parked candidate after an
  establishment, which then validates at its next step.
- With J.3's parking rule on, a candidate meeting a preceding grant parks; off, it is denied,
  records the verdict and runs on, and item 3 refuses it at its establishment.
- Every establishment is checked against E_i, the model's (E) and (V): the observed sum, the lent
  cells' values or denials, and the verdicts.
- Two new negative controls must find violations: candidates validated by version alone (the
  model's `ByVersion`), and the parking rule off with item 3 skipped (the model's `NoParking` with
  `NoVerdictCheck`).

Departures from C, D and J:
1. **`Tx::with_view` takes the witness** (A.3 amended). `ViewRef` stays `Copy`, shared by the
   chain, so the record's log is a borrow of its own. `tx()` (WS-T3's file) and `fold_family`
   (WS-F4's) pass it.
2. **`validate_contribution` takes `candidate`**, the mode the member completed in: only a
   candidate's exhausted log invalidates, since a head's unrecorded verdicts hold by construction
   (D.3), and `mt-authority` cannot name `MemberLink`. `accept_contribution` (WS-F4's file)
   passes it.
3. **Datums are deduplicated.** D.3 names a filter for verdicts only. A re-read answers the same
   word — a newer version would have extended and failed the first read's revalidation (ADR-019
   D.3) — so a second datum adds nothing, and a polling loop (J.3's `[ flag ] whileFalse: […]`)
   does not fill the log. The filter keys on the location's address, so a collection or a colliding
   way costs a duplicate, never a lost datum.
4. **A promoted candidate keeps its datums and verdicts.** J.3 says what it validates, not what it
   keeps. Its datums hold again at its establishment, D unchanged since its promotion, and its
   verdicts meet item 3 (D.2's last paragraph).
5. **An exhausted candidate's read answers `Conflict::Exhausted`.** F.6 says the candidate "stops
   recording and waits for its turn"; the interpreter tells this from a read-set exhaustion by
   `WitnessLog::exhausted()` and the member's mode (below).
6. **No datum for the exclusive holder's plain read of its `Granted` cell.** C.3 says steps 3–5.
   That cell is owner-only storage that one member at a time reaches (C.1).
7. **`witness_holds` is the datum comparison alone.** Its callers refuse a candidate's exhausted
   log.
8. **The harness simulates the plan's grants.** It records their verdicts with
   `Decider::Position`, as A10.1's paths do, but installs nothing in the authority tables, which
   `tx_grants.rs` holds.

For the slices after it:
- **WS-F4.2:**
  - A member linked as `Candidate` (`MemberLink::mode`, `Slot::Running { mode }`) records datums
    through `tx()` as built.
  - The acceptor's `tm::validate_contribution` already passes the mode and checks item 2. After an
    establishment, the owner sets the turn flag of the frontier's running candidate (D.1); that is
    not built.
  - At a safepoint where the member finds `TxFamily::turns[position]` set, or as it wakes from
    `ReExecuteWait::Turn` or a nested admission's park, it clears the flag and calls
    `tm::validate_promotion(tables, heap, family, record.rv, &record.reads, &record.witness)`.
    - `Valid`: set the link's and the slot's mode to `Head` and arrive at `#childPromoted`.
    - `Invalid`: E.2's self-discard and re-execution as the head.
    - `Doomed`: `TxRoot::doom(None)`.
  - A candidate's `Conflict::Exhausted` with `record.witness.exhausted()` is F.6's first bullet:
    park for the turn, then re-execute as the head. `member_conflict` must not hand it in as
    `MemberOutcome::Exhausted`, the operation-level exhaustion of F.6's second bullet, which a
    read-set exhaustion still is.
  - The turn flag's poll can share the doom poll's safepoints (E.3's note).
  - J.3's park at a preceding position's grant needs the verdict path's `Decider::Position`
    before the verdict reaches the evaluation; that is the authority side and not the TM's.
  - A sequentially lent member stays a head (A10.2's note).
- **WS-D6, round 2:** the `m6b` rows' Rust side is `tx_families.rs`.

**Tests.**
- Unit tests in `tm.rs`:
  - a candidate's datums from P, the chain and the base, a unit's included; none for its own redo;
    a re-read takes none; the head records none; a collection relocates them;
  - `witness_holds`: an equal datum held; a different word refused, an equal value under another
    oop included; a location D does not hold; across a collection;
  - the validation at the establishment and at the promotion: datums, a candidate's exhausted log
    against a head's, item 3 at the establishment only, a stale base read, the family extension
    and its doom;
  - the bound.
  Each passes under `MANYTALK_GC_STRESS` 1 and 7.
- `family_model.rs`: `the_built_datum_validation_agrees_with_the_models_on_its_states` compares
  `tm::witness_holds` with the model's on the 35 witness and D pairs of the bounded
  configuration's reachable states, and on all 6 400 pairs over two locations. The model check
  passes unchanged.
- `tx_families.rs`, in release:
  - `members_never_see_an_inconsistent_view` runs four configurations side by side: serial heads,
    windows of 2 and 3 under the parking rule, and a window of 3 without it. On threads it runs
    4 families × 250 transactions per layout; it also runs 100 seeds per layout. The 100 seeds of
    each layout ran 4 650 candidates, 581 candidates established by their datums, 975
    candidates invalidated, 566 promotions, 501 restarts at the turn, 614 parks, 1 114 denials
    with 387 refused by item 3, and 1 866 dooms. There were no violations in 22 888 checked views
    and establishments.
  - `with_the_parking_rule_off_item_3_invalidates_the_candidates_that_ran_on` (windows 2 and 3,
    threads and 100 seeds per layout): 3 086 denials, 1 651 contributions refused by item 3, no
    park and no violation.
  - `readers_never_see_a_family_in_part`: no torn pair in about 390 000 pairs read on threads.
  - The negative controls find violations: 54 reading the base without the view, 136 validating by
    version alone, and 78 skipping item 3.
  - A mutation that compares a pointer datum by nothing but its kind fails the unit tests, the
    model comparison and the harness.

**Verification.**
- `scripts/check.sh` is green.
- Both executors run 1243 SUnit tests on the base, 1190 passing and 53 skipped, test by test the
  base's (no corpus change). The kernel image is byte-identical to the base's. The
  fault-injection build passes 1234 and skips 9 under both executors.
- Merged with main 4257d20 (WS-E7.1), everything here ran again: both executors run 1248 tests,
  1195 passing and 53 skipped, test by test main's, and the image is byte-identical to main's. The
  fault-injection build passes 1239 and skips 9 under both executors.
- The interleaving packages (transactions, shared access, borrowing, transaction-local,
  allocation, closed children) pass over reference seeds 1..300: 139 tests, 130 passing and 9
  skipping (WS-F4.2's), as on the base.
- In release, `tx_families`, `tx_rows`, `tx_stress` and `family_model` pass. `tx_families` passes
  under `MANYTALK_GC_STRESS=7` in release, its executor leg included, and its tm-level legs under
  `MANYTALK_GC_STRESS=3` in debug. The `tm` unit tests pass at 1 and 7.

**Costs**, release builds of the base 7bb91c2 and the slice, alternating, each set started on a
quiet reading (below 5 %):
- `tx_costs`' `detection` section, two rounds, medians of seven, ms per loop inside attempts, base
  → slice. The base's first round started at 15 %, and its empty transaction (569 ms) is
  disturbed.

  | access | base | slice |
  |---|---|---|
  | `SharedStorage` read | 514, 517 | 517, 513 |
  | `SharedStorage` write | 778, 788 | 790, 774 |
  | `var` read | 722, 723 | 719, 715 |
  | `var` write | 749, 766 | 757, 752 |
  | class-side slot read | 721, 731 | 719, 725 |
  | class-side slot write | 854, 862 | 870, 859 |
  | owned read | 990, 994 | 988, 991 |

  The empty transaction is 985 ns per attempt against 990 ns in the second round.
- **A head's read path**, new for the record: 8 000 000 reads of a `SharedStorage` cell by
  serial members inside 20 transactions, through the family view (own redo, D, P, the base).
  Medians of six: 2 364 → 2 370 ms.
- The `Plain` loop, medians of five: 3 282 → 3 252 ms.
- G.5's `parallelCollect:` with 10 µs bodies, medians:
  - one worker: 1 136 → 1 165 ms in a first set (base first), 1 132 → 1 139 ms in a second (order
    alternating);
  - 15 workers: 103 → 105 ms and 103.5 → 104.5 ms.

  The inline loop that the same doit times, which runs no transaction and no structured
  operation, moved by as much: 1 066 → 1 092 ms and 1 055 → 1 092 ms. With every function of both
  builds aligned to 64 bytes (`-C llvm-args=-align-all-functions=6`, M6.0's control), on one
  worker, medians of six: the inline loop 1 079 → 1 077.5 ms and `parallelCollect:` 1 157.5 →
  1 138 ms. The difference is code placement, not the slice's paths, which a transaction-free
  operation does not reach.

**The integrator, at the merge** (main 4257d20): the merged tree passes `scripts/check.sh`, both
executors' suites (1248 tests, 1195 passing, 53 skipped) and the fault-injection build (1239
passing, 9 skipping: the M6b rows' tests). The interleaving packages pass over reference seeds
1..100, and the family classes over parallel seeds 1..30. Under `MANYTALK_GC_STRESS=17` in a debug
build, the transaction classes pass under both executors (376 tests, 352 passing, 24 skipping), the
parallel run with `--timeout 120` (WS-E7.1's notes). In release, `tx_families` (also under
`MANYTALK_GC_STRESS=7`), `tx_rows`, `tx_stress`, `tx_grants`, `family_model` and `tm`'s unit tests
pass. The module documentation of `families.rs` is reflowed.

## Implementation notes (WS-F4.2: the window, candidates and promotion, M6b, 2026-10-22)

J.2–J.5, C.3, D.2, E.3's note, H.6 and K over WS-T4.2's candidate view and witness, on main
3d02c7a. The interpreter's half of M6b: members inside a transaction run ahead of their turn.

**The window (J.2, K.4).** The scope record keeps the operation's window (`ScopeRecord.window`, A.4
amended): `--speculation-window`, now read at every transactional admission
(`World::speculation_window`, default `mt_interp::DEFAULT_SPECULATION_WINDOW`, 16), or 0 for an
operation a sequential lending chains. Position *q* is ready once *q* ≤ frontier + W and its
operands are established results (`Ledger::make_transactional`, `Ledger::establish_position`): an
establishment counts its success for its consumer and, chained, for its successor, as a settlement
does, and puts every position the window now holds on the ready stack, lowest first
(`ScopeRecord::insert_ready`), so the frontier's position is claimed before any later one.
`Established::ready` counts them, and the owner requests drivers for them outside every lock
(`Interpreter::request_family_drivers`: as many as the pool has workers, at most the ready
positions); the admission requests drivers for the window's first positions the same way. A
reduction's node keeps its readiness by operands and starts ahead of unrelated earlier nodes.

**Candidates (C.3, D.5).** A member's mode is decided where it starts — its materialisation and
every re-execution — under the family's slot lock and published there (`start_running`): the head
when its predecessor's slot is established, a candidate otherwise; its record's link carries it,
so `tx()` gives it WS-T4.2's view. The owner, after each establishment, reads the next position's
slot under the same lock (`signal_turn`), so no start between an establishment and that look is
missed. A candidate completes, hands in and waits on `#turn` as a head does;
`tm::validate_contribution` checks its datums (item 2) and its exhausted log; a contradicted
contribution is discarded and re-executed as the head (E.1). Nothing else of the acceptor
changed: a candidate failure derives no cancellation before its establishment (E.4), and a
completed candidate keeps its own outcome under a later derived decision (D35, stream default 13).

**Promotion (J.3).** After each establishment — and an exhaustion's, and a never-started position's
pass (below) — the owner sets the turn flag of the frontier's position when its slot is `Running {
Candidate }` and wakes its member. The member finds the flag at its next quantum's poll
(`Interpreter::poll_member`) and calls `tm::validate_promotion`: valid, its link and slot become
`Head` and it passes `#childPromoted` (`Scheduler::pass`); invalid, it discards itself and
re-executes as the head (`member_conflict`, E.2); a stale retained read dooms the transaction. A
candidate spinning on what its predecessor writes is therefore restarted at its turn
(`TransactionalCollectionTest >> testASpinningCandidateIsRestartedAtItsTurn`).

**The turn waits (J.3, H.6).** `collectionRun`'s and `reductionRun`'s attempt functions park a
candidate on `WaitReason::Turn` before any effect (`Interpreter::park_for_turn`, `PrimResult::Park`:
the send is issued again after the wake). An access whose verdict a preceding position's grant
decides never reaches the candidate: the access mode's new `awaits_turn(decider)` (A.3 amended;
`local_grants::awaits_turn`: a candidate's link and `TxFamily::precedes`) makes the barrier's slow
path answer `AccessFault::Turn` before it records the verdict — `Denied::Turn` to a bytecode, which
parks under `NativeKind::ReExecute { wait: ReExecuteWait::Turn }` (`Interpreter::wait_for_turn`);
a primitive's `fault` parks through `park_for_turn`; `sharedAt`, `sharedAtPut` and `awaitAt` ask it
in `mt_facilities::shared` before they record the storage's verdict. Woken, the member is promoted
by its poll first, and the access runs again under E_i's authority. A flag set before the park
wakes the member at once.

**The doom poll (E.3's note).** `Interpreter::run_for` polls at the start of every quantum, for a
process inside an attempt: a member (but the parent of a live nested family, whose join abandons
that family first) whose boundary is in `ChildPhase::Body` abandons when its transaction is doomed,
and a candidate is promoted when its turn flag is set. A quantum is the safepoint every running
process reaches anyway — at most `DEFAULT_QUANTUM` (1 024) steps apart, and first thing after
every wake —, so a head's and an outer attempt's sends and backward jumps run the instructions
they ran on the base, and the poll costs one load of the record's link per quantum. A doomed
member that accepts a cancellation — its owner's abandonment sets the operation's word — abandons
at that cancellation point the same way, without its cleanups.

*Under the JIT* (ADR-036 B.3 as amended by slices WS-J6 and WS-J6b, 2026-12-08): the poll stays
at most `DEFAULT_QUANTUM` (1 024) steps apart. The parallel executor's quantum is
`JIT_QUANTUM_SCALE` (8) times the scheduler's under the JIT (`Executor::quantum_scale`). Outside
an attempt it is one `run_for`; inside one (slice WS-J6b) it runs as 8 sub-quanta of 1 024 steps,
each its own `run_for`, whose entry is this poll: a sub-quantum that spent its budget goes on to
the next without the scheduler, and only the scaled quantum's end, or a `Processor yield` before
its budget's end, asks it. A doomed member so abandons within 1 024 steps of its doom, as without
the JIT, while a quantum's end — where another member is runnable a requeue, a pick and the
attempt detached and attached again — comes every 8 192 steps. (Slice WS-J6 had kept the quantum
the scheduler's inside attempts, compiled `InAttempt` code gaining 1.9 to 3.2 times only, ADR-036
D.3; its first form ran the scaled quantum there as one `run_for`, the polls 8 192 steps apart,
about three times as long before a doomed member abandons.) A member begins in its attempt at its
materialisation, so the family driver's inline quantum runs as sub-quanta too; a member outside its
attempt — after its hand-in, woken to re-execute, restart or settle — runs them too, since its new
attempt begins inside a `run_for` that goes on in it (the review of slice WS-J6b, finding 1: a
re-execution's first poll had come up to 8 192 steps late). Any yield on or after a sub-quantum's
last step counts as a spent budget, so such a yield waits at most 7 sub-quanta for the scheduler.
ADR-030A D.3
(parked) takes `run_for`'s entry as the collector's handshake boundary, 1 024 steps apart: so it
stays inside an attempt; outside one under the JIT it is 8 192 steps apart, about the same time
for code the JIT speeds up; the run-on bound of 64 quanta is unchanged in steps (it counts a
scaled quantum as 8, a sub-quantum as 1). *Test* (`mt-interp`'s `tests/jit.rs`): a member doomed
near the start of its first sub-quantum runs on until its next poll, at most 1 024 steps later; so
does one doomed in a later run, on one worker and on four, and a re-executed member doomed early
in its new attempt.

Departures from C, D, E, H, J and K:
1. **J.2's readiness is *q* ≤ frontier + W**, W counting the positions past the frontier: J.2's
   "*i* < frontier + W" would ready nothing under a window of 0, which J.2 says is serial. J.2
   carries the amendment. An operation a sequential lending chains keeps a window of 0 (H.5).
2. **The poll is per quantum, at `run_for`'s start** (E.3's note: "at a safepoint the candidate
   reaches anyway"), not at the code epoch's sites, and every member polls its doom, not only
   candidates: it costs one check per quantum. A member abandons within a quantum of the doom.
   Not polled: a member that is a family's parent (its join's abandonment stops its nested family
   first) and a member whose boundary has left `ChildPhase::Body` (it meets the doom at its
   hand-in). The owner's abandonment sets the operation's word, which a candidate running beside
   the detector can accept at a send or a backward jump before its next poll: a member that
   accepts a cancellation while its transaction is doomed abandons there instead of unwinding
   (`Interpreter::unwind` hands a cancellation's unwinding in a doomed member to
   `abandon_doomed_member`, whatever the cancellation point), so no `ensure:` or
   `ifCurtailed:` block of a doomed member runs (E.3's "runs no `ensure:` block"; the parallel
   executor met it about once in 400 runs of `testACandidatesDoomIsFoundByThePoll` before).
3. **The owner sets the turn flag after each establishment**, not once after D.1's loop, before
   the step's arrival: equivalent, the loop's next round sees the slot complete.
4. **A frontier position that settled without running is passed** (`pass_unstarted`), new in D.1:
   the derived decision or the owner's cancellation settles a ready but unclaimed position
   cancelled, while a later candidate's contribution may already wait. Passed only once a later
   member has started (never under a window of 0, so M6a's diagnostics and counts are unchanged),
   its slot `Established(Cancelled)`, without an arrival — no contribution was established —, its
   grants returning with the operation's (I.6's never-started positions).
5. **`ChildPhase::Restart`** (A.2 amended, within `NativeKind`'s 48 bytes): F.6's first bullet,
   a candidate's exhausted witness log, discards the execution and waits on `#turn` until the
   frontier reaches it, then re-executes as the head; `RuntimeDiagnostics attempts` reports it
   `#awaitingTurn`.
6. **The turn verdict's interface** (A.3 amended): `AccessMode::awaits_turn`, `AccessFault::Turn`,
   `Denied::Turn`. The verdict is not recorded: D.3's "parks for its turn before the verdict
   reaches its evaluation, so it records none either". D.2's item 3 stays the check of any path
   that would record one.
7. **`RuntimeDiagnostics speculationWindow`** (primitive `speculationWindow`, `mt-tx`'s registry,
   Diagnostic; O amended): tests read the session's window to assert what it decides.
8. **Drivers** (K.4): at the admission as many as the pool has workers for the window's first
   positions (one in reference mode), at an establishment for the positions it made ready; the
   ready stack sorted lowest first, so claims follow logical order (K.1).
9. **A10.2's departure 1 stays** (I.5's unmaterialised regrant wait): a sequentially lent operation
   is chained, its window 0, so serial readiness leaves nothing else to run and a driver still has
   no frame to park. **A10.2's departure 7 stays open**: a candidate admits a nested operation only
   as the head, so the nested admission is unchanged and nothing of this slice touched the count's
   exemption.
10. **Test changes.** WS-D6.1's M6b tests: each skips under a window too small for its order
    (`ConformanceClosedChildCase >> skipUnlessAhead:`: 1, 2 or 3); F-34.3-139's second order and
    R-20.11-01's contrasting order hold C0 until C3 or C2 has passed a new start note, so the
    member is started ahead whatever the seed; F-34.3-078's writer is ordered after the third
    `#leaseReturned` and the contrasting order's cancellation after the first `#childEstablished`,
    because the establishment's step wakes them before its last effect, the arrival, which they
    may precede under the parallel executor. `stage6-plan.toml` and `docs/maintain/conformance.md` say so.
    WS-E7.1's `FamilyDiagnosticsTest` and `ToolSessionTest`'s family leg, and WS-F4.1's
    `TransactionalCollectionTest` (serial order, reduction notes, the counterexample's notes, E.5's
    wait for C0's hold), read the window and hold what it lets run ahead where a snapshot needs it.
11. **An invalid promotion arrives nowhere**: `#childInvalidated` is the owner's, so a candidate's
    own discard at its turn counts a re-execution (N.1) and no invalidation.

**Tests.**
- Unskipped: F-34.3-003, 058, 064, 078, 138, 139 (2) and R-20.11-01 (2), in
  `ConformanceOrderedEstablishmentTest` and `ConformanceWitnessTest`.
- New: eleven `TransactionalCollectionTest` tests — members ahead of their turn, every completion
  order of three members (R.4), a candidate waiting at a preceding position's grant and
  re-executing its access after its promotion (a primitive's access, and an instance-variable
  bytecode's under its `ReExecute` frame, with the fixture `TransactionalBoxFixture`), a
  candidate whose witness log passes its bound (70 000 distinct cells) waiting for its turn and
  re-executing as the head, a candidate's denial by a later position's grant holding, a valid and
  an invalid promotion, a spinning candidate restarted, a candidate's doom found by the poll, forty
  members whose candidates wait for their turn at their nested admissions holding no worker; unit
  tests of the ledger's window (`scopes.rs`), the barrier's turn verdict (`barrier.rs`), and the
  turn flags, the pass and a doomed member's cancellation point (`families.rs`). `tx_families`'
  executor leg runs under windows 0 and 16.

**Verification.** Release builds: 1 259 tests under each executor, 1 215 passed and 44 skipped
(the base: 1 248, 1 195 and 53) — the nine rows' tests unskipped and the eleven new ones, nothing
else changed, both executors alike test by test; the fault-injection build passes all 1 259 under
each. Under `--speculation-window 0`: 1 195 pass and 64 skip (the rows and the new tests skip).
The slice's classes (148 tests) under windows 1 and 2 over 20 seeds of each executor (140 and 144
pass, the rest skip), over parallel seeds 1..100 (147 pass, `Example29` needing the
fault-injection build; that build 148) and in a soak over parallel seeds 1..500 under the default
window, 1..200 under windows 1 and 2 and reference seeds 1..300 under window 2; the interleaving
packages over reference seeds 1..300 (199 of 200 under window 16, 190 under window 0, the rest
skipping); `MANYTALK_GC_STRESS=7` on 55 tests of the slice's classes in a debug build under both
executors; `tx_families`, `tx_rows`, `tx_stress`, `tx_grants` and `family_model` in release;
`scripts/check.sh`. The doomed member's cancellation point (departure 2) was found by the window-2
parallel run of an earlier verification: `testACandidatesDoomIsFoundByThePoll` failed about once
in 400 parallel runs; with it, 8 000 parallel runs of that test under windows 1 and 16 passed, and
then the whole verification above.

**Costs.** Release builds of main 3d02c7a and of the slice on the M4 Max, each section started
with total CPU below 5 % (2.5 to 3.8 %), base and slice alternating, 5 runs each, medians:
- the `Plain` loop (C.1): −0.4 % and +0.1 % in two rounds;
- `tx_costs`' rollback rows: the empty transaction 975–985 against 980–1 003 ns per attempt
  (+1 %: the poll's call at each quantum of an attempt), the owned writes and reads within 5 ns;
- its detection rows, the in-attempt accesses: `var` and class-side reads and writes and the
  `SharedStorage` write within ±8 ns of the base. The `SharedStorage` read row depends on the
  process's environment size, which moves the stack's start: over 64 environments padded by 0 to
  4 032 bytes its 2 000 × 1 000 in-attempt reads take 498 to 1 043 ms on the base and 491 to 975
  ms on the slice, medians 515 and 504 ms; `cargo bench`'s own environment lands the slice on a
  slow offset (53 ns added per read against the base's 19–23), and a one-line wrapper script on a
  fast one (18–21 ns). Nothing on that path changed (`AttemptAccess::read_shared`'s machine code
  is identical): a single environment's row does not measure the code;
- **the doom poll**: a family's head reading a `SharedStorage` cell 2 000 000 times, 584 against
  569 ms — nothing measurable, one call per quantum;
- G.5's `parallelCollect:` outside a transaction (100 000 bodies of about 10 µs): 1 139 against
  1 097 ms on one worker, 103 against 102 ms on 15 — unchanged.

For the slices after it:
- **WS-F4.3:** the window's measurements are yours: G.5's bodies inside a transaction on 1 to 15
  workers under windows 0 and 16. For the record here (100 000 bodies of about 10 µs, medians of
  5): on 1 worker the base (M6a) 1 545 ms, window 0 1 523, window 16 2 672; on 15 workers 2 187,
  2 185 and 5 812 (5 621 to 7 540). Window 0 costs what M6a did; window 16 is slower on both, and
  a profile names the cause: each establishment relabels the member's chunks into the parent's
  label by sorting the parent's whole list (`ChunkTable::relabel`, `sort_unstable` under the chunk
  table's mutex, the list growing with every establishment), and the candidates' hand-ins
  (`Heap::end_attempt`) wait on that mutex — over 3 s on 15 workers about 1 000 samples in
  `end_attempt`'s lock wait and 700 in `relabel` under window 16, against 1 and 205 under window 0.
  A merge of the sorted lists, or an unsorted list, is the first thing to try. The drivers claim up
  to `DRIVER_CHUNK` positions each in parallel mode and run them one after another until one parks,
  the rest then stolen; the owner still establishes every member (D35, stream default 14). A
  candidate's sends and jumps cost what a head's do; its poll runs once per quantum.
- **WS-C7.2:** examples 24 and 25 can rely on candidates: a script holds C0 at a note it passes
  after naming itself until the later members have completed (K.2), and `skipUnlessAhead:`'s
  pattern keeps them honest under `--speculation-window 0`. A test that must see a member started
  ahead holds C0 until the member passes a note of its own; one that orders a woken member after
  the owner's establishment compares with an event the establishment's step takes before its
  arrival (`#leaseReturned`, an earlier `#childEstablished`).
- **WS-D6.2:** the nine M6b rows run under the default window and skip under smaller ones; the
  gate runs them under the default. The plan's entries of F-34.3-078, F-34.3-139 and R-20.11-01
  describe the orders as changed (departure 10).
- **Round 3:** the live browser check of a candidate's marking (`#candidate`, `#awaitingTurn`);
  `--speculation-window` in the soak's command lines stays the default.

**The integrator, at the merge** (main 3d02c7a and the slice): the merged tree passes
`scripts/check.sh`, both executors' suites under the default window (1259 tests, 1215 passing, 44
skipped) and under `--speculation-window 0` (1195 passing, 64 skipped), and the fault-injection
build under both (1259 of 1259). The interleaving packages pass over reference seeds 1..100 (243
tests, 242 passing, 1 skipped), the family classes over parallel seeds 1..30 (249 tests, 244
passing, 5 skipped), and the slice's classes under windows 1 and 2 over seeds 1..10 of each
executor (180 tests: 168 and 172 passing, the rest skipping by their window). Under
`MANYTALK_GC_STRESS=17` in a debug build, the transaction classes pass under both executors (387
tests, 372 passing, 15 skipped), the parallel run with `--timeout 120`. In release, `tx_families`
(also under `MANYTALK_GC_STRESS=7`), `tx_rows`, `tx_stress`, `tx_grants`, `family_model` and the
unit tests of `tm`, `barrier`, `scopes` and `families` pass. Documentation lines over 100 columns
are reflowed (this section, `docs/understand/architecture.md`, example 26's narrative, the rustdoc of
`families.rs` and `transactions.rs`, `Collection`'s class comment and `parallelCollect:`'s), and
`RuntimeDiagnostics`' class comment says beside `mode` what a candidate becomes at its turn, and
names `#awaitingTurn`'s restart after an exhausted witness log (departure 5).

## Implementation notes (WS-C7.2: examples 24 and 25, M6b, 2026-10-22)

S's C7.2 over WS-F4.2's candidates and WS-E7.1's family diagnostics, on main fe1c53c. Corpus and
documentation only: both examples ran on the runtime as merged, and no runtime gap was met.

**The examples** (`Examples-ProgrammingModel`, R.1; each with its narrative in
`docs/understand/programming-model/` and its line in that directory's README):
- **24, `Example24FailureAwaitsPredecessor`** (E-33.6-24). §20.12.2's two members inside
  `Transaction atomic:` — C0 sums 1 to 2000 in two halves, C1 rejects its input at once — and a
  third, C2, at work: a `parallelCollect:` of three invocations whose `CollectionFailure` the
  transaction handles. Order `laterFailureAwaitsPredecessor`: C0 is held halfway until a watcher
  task outside the transaction has read `RuntimeDiagnostics attempts` (N.1) — C1 a `#candidate`,
  `#complete` with the candidate outcome `#failed`, C0 `#running`, the family's frontier 0 and no
  established failure: F.7's provisional detection —, and C2 is held at work until the owner's
  second `#childEstablished`. C0 is not cancelled and finishes; C2's cancellation follows C0's
  establishment, and the delivery follows it with the cancellation retained; the handler recovers
  and the commit publishes C0's sum alone. Order `ordinaryFailureRespondsAtOnce`: the same
  invocations outside a transaction, C1 failing once C0 is halfway and C2 at work, which only the
  failure's cancellation releases (§20.12.2's first paragraph): both are cancelled before the same
  aggregate is delivered. The class comment and the narrative state §20.12.3's consequence with the
  remedies of `Collection`'s class comment (F.7's last sentence).
- **25, `Example25ScheduleDependentFailures`** (E-33.6-25). Four records checked inside
  `Transaction atomic:`, 2 and 4 invalid; the handler answers the aggregate's positions, messages
  and cancellation. Order `laterFailureFinishesFirst`: record 2's check (C1) is held until three
  `#childCompleted`, so record 4's failure is detected first, and both are established — `#(2 4)`
  in position order, no cancellation (E.4: a completed member keeps its own outcome). Order
  `laterFailureCancelledFirst`: record 2's check waits until record 4's has started, which is held
  at work until record 2's failure is established and accepts the derived cancellation before its
  failure — `#(2)`, the cancellation retained. The class comment and the narrative say why sorted
  aggregation is no deterministic set of failures (H.4, §20.12.4), and how a program that needs
  every invalid record checks them: verdicts as data, the same under every schedule.
- **`ExampleCandidateCase`**, their common protocol: `skipUnlessAhead:` — the scripted tests skip
  under a window below 2, naming the window they need and the session's, as
  `ConformanceClosedChildCase`'s guard does —, the trace and its ordering assertions.

**Comments and documentation.** `Collection`'s class comment points from its latency paragraph to
both examples and `Transaction`'s names them; getting-started's section 9 gains them and section 10
loses its "not yet" bullet; the package comment, corpus/README, the programming-model README,
docs/maintain/conformance.md's stage-6 rows and examples, the roadmap, architecture, README and CHANGELOG
follow.

**Matrix and plan.** `conformance_sync.py --sync` linked the four tests. The package's runs —
reference seeds 1..300 and parallel seeds 1..100, `--coverage` — were ingested with
`--require-mode reference,parallel`: E-33.6-24 and E-33.6-25 went to `passing`, no other row
changed, and `docs/maintain/coverage.md` was rewritten. Every stage-6 row now lists tests:
`tools/tests/test_stage_plan.py` pins the withdrawn row as the only unlinked one, and the two
examples' orders. The plan's two entries name their orders, checkpoints and assertions as written.

Departures:
1. **Example 24 has a second order**, the same invocations outside a transaction; R.1 and S name
   one. It shows the contrast §20.12.2 draws and the first remedy of `Collection`'s class comment,
   and needs no window: under windows 0 and 1 it runs while the scripted test skips.
2. **Provisional detection is read from the diagnostics**, by a watcher task: §20.12.1 asks "the
   corpus and diagnostic interfaces" to tell the three events apart, and F.7 names N.1's fields.
   The transaction runs in the test process, as the class comment's code does; the watcher looks
   once C0 and C2 are held, C1 waits on `#turn` and the owner on `#scope`, so that its snapshot
   lists them under either executor.
3. **Example 24 has a third member**, C2: "only then are later siblings cancelled" needs a sibling
   still unfinished when the failure is established.
4. **"Only after C0's establishment" is asserted against the first `#childEstablished`**, not the
   second: C1's establishment step wakes C2 before its last effect, the owner's arrival, so under
   the parallel executor C2's cancellation note may precede that arrival (WS-F4.2's departure 10).
   C2's hold is bound to the second arrival all the same: the derived decision's wake reaches it
   first, a held checkpoint being a cancellation point.
5. **Example 25 holds record 2's check**, where F-34.3-139's orders hold C0: record 4's failure is
   then detected before record 2's, so the report's order is visibly the aggregate's, not the
   detection's, and the orders need a window of 2, not 3. Its orders are renamed
   (`laterFailureFinishesFirst`, `laterFailureCancelledFirst`), as S allowed.
6. **No third schedule** for example 25: §20.12.4's other cases are named in its comment and
   narrative — an established success is record 3's whenever its check completes before the
   response, a discarded candidate failure is R-20.11-01's.
7. **A cancellation note's `ifCurtailed:` block guards only work that does not fail**: an
   exception's unwinding curtails the block too, which a first draft of example 25 met.
8. **The ingest covers the examples' runs only**, as WS-C7.1's did.

For the slices after it:
- **WS-D6.2:** E-33.6-24 and E-33.6-25 are `interleaving`, `m6b` rows. Their scripted tests skip
  under windows below 2, example 24's outside order runs under every window, and the gate runs
  them under the default window.
- **Round 3:** example 24's held state — C1 `#complete` with a provisional `#failed` while C0 runs —
  is a live scenario for the browser check of a candidate's marking (WS-F4.2's notes).

**Verification.**
- `scripts/check.sh` is green, `manytalk lint corpus` included (no finding).
- Both executors: 1263 SUnit tests, 1219 passing and 44 skipped; main fe1c53c's corpus under the
  same binary 1259, 1215 and 44. A per-test diff shows only the four new tests, passing, and the
  two executors agree test by test. The fault-injection build passes all 1263 under each executor.
- `Examples-ProgrammingModel` (47 tests) over reference seeds 1..300 and parallel seeds 1..100
  under the default window: 46 passing, example 29 skipping without the feature.
- Examples 24 and 25 over 20 seeds of each executor: under windows 0 and 1 the three scripted tests
  skip, naming the window, and example 24's outside order passes; under window 2 all four pass.
- In a debug build the four tests pass under `MANYTALK_GC_STRESS=17` under both executors, the
  parallel run with `--timeout 120`.
- No runtime code changed, so no cost was measured. WS-F4.3 measured beside the slice: every run
  that loaded the machine waited for its lock file first, and none found it held.

**The integrator, at the merge** (main fe1c53c and the slice): the merged tree passes
`scripts/check.sh`, both executors' suites (1263 tests, 1219 passing, 44 skipped) and the
fault-injection build under both (1263 of 1263). `Examples-ProgrammingModel` passes over reference
seeds 1..100 and parallel seeds 1..30 (47 tests, 46 passing, example 29 skipping without the
feature); examples 24 and 25 over seeds 1..10 of each executor skip their three scripted tests
under windows 0 and 1 and pass all four under window 2; under `MANYTALK_GC_STRESS=17` in a debug
build they pass under both executors. Every run that loaded the machine waited until WS-F4.3's
measuring lock was released.

## Implementation notes (WS-F4.3: the relabel's cost and M6's measurements, 2026-10-22)

A.5's relabel and Q (all of it), on main fe1c53c (WS-F4.2's merge). Part 1 changes `mt-heap`, with
the integrator's approval (S); part 2 measures what Q.1 and Q.2 list, and its tables are in
Evidence ("Q's measurements (WS-F4.3)").

**Part 1: the relabel (A.5, D.4).** Each establishment relabels the member's chunks into the
parent's label (`Heap::commit_attempt(member, Some(parent))`), and M6.0's chunk table did it by
appending the member's chunk positions to the parent's list and sorting the whole list, under the
chunk table's mutex.

- *What relies on the lists' order:* nothing at run time. A record's ownership test scans its
  ranges (`ChunkRanges::contains`, C.6's test included), a discard and a relabel visit each
  position once, and a collection rebuilds every list from the table (`ChunkTable::replace`).
  Only `attempt_chunk_ranges`' documented address order and M6.0's unit test read it. *Since
  slice WS-J3a the ownership test relies on it* (the amendment below): it halves a record's
  ranges, so a list out of order would make it miss an object of the attempt.
- *The change:* `ChunkTable::relabel` merges the member's sorted list into the parent's
  (`space::merge_sorted_run`). A run above the parent's last position is appended; any other is
  merged from the back of the grown list. The relabel thus costs the member's positions and the
  parent's positions above the member's lowest — chunks that predecessors running beside the
  member opened after it started, which the window bounds —, never the parent's whole list, and
  nothing is sorted under the mutex. The representation, a sorted list of positions per label, is
  unchanged, so A.5 needs no amendment, and a label's ranges keep their address order.
- *Why the sort cost so much:* the parent's list grows by at least one chunk per established member
  until the next collection compacts the label's objects into a few copy chunks. Under window 0 the
  members' chunks arrive in order and `sort_unstable` only scanned the list, one pass per
  establishment. Under the window, a candidate whose process resumes after a later member has run
  opens a fresh chunk above that member's (an attach opens a new chunk, ADR-019 B.8), so the
  appended positions land out of order and the sort ran in full. On 15 workers the members'
  hand-ins (`end_attempt`) then waited for the mutex the owner held while sorting.

G.5's 10 µs bodies (K = 100 000, L = 50) inside `Transaction atomic:`, release builds of fe1c53c and
of part 1 alternating run by run, medians of 5, ms (the inline loop: 1 019 to 1 049 ms); each worker
count a section of its own under the measuring lock, started on a quiet reading (3.6 % and 4.0 %;
2.8 % and 3.0 % after):

| workers | window | fe1c53c | part 1 | speed-up over the inline loop, part 1 |
|---|---|---:|---:|---:|
| 1 | 0 | 1 496 (1 490–1 517) | 1 290 (1 278–1 320) | 0.80× |
| 1 | 16 | 2 649 (2 629–2 660) | 1 254 (1 238–1 267) | 0.82× |
| 15 | 0 | 2 180 (2 174–2 198) | 1 950 (1 942–1 954) | 0.54× |
| 15 | 16 | 5 873 (2 928–7 481) | 590 (561–604) | 1.77× |

Window 0 gains 11 to 14 %, the scans of the list it no longer makes. The default window is no
longer slower than serial readiness: on one worker it is 3 % faster, on 15 workers 3.3 times as
fast. Its time grows linearly with K (exploratory runs on 15 workers: 288, 606, 1 137 and
2 284 ms for 50 000 to 400 000 bodies).

**Where the window's time goes** (macOS `sample` of part 1's binary, the operation alone):

- *One worker* (K = 140 000, 1.5 s sampled). Before part 1 the relabel took 1 049 of the run's
  1 506 samples (70 %), all in `sort_unstable`'s quicksort under `ChunkTable::relabel` ←
  `commit_attempt` ← `run_acceptor`: the one-worker slowdown was the sort, not a lock. After it,
  the owner's acceptor takes 20 of 758 samples under window 16 and 27 of 755 under window 0, and
  the rest is the interpreter running the bodies and the members' lifecycles. What a member still
  costs over the inline loop, (elapsed − inline) / K, is 2.3 µs under window 16 and 2.5 µs under
  window 0 — its lifecycle (Evidence, Q.1's member overhead), not the window.
- *15 workers, window 16* (K = 600 000, 3 s sampled, 862 samples per thread). The owner is the
  bound Q.2 expects: its acceptor holds 655 of the 862 sample periods (76 %), while the workers
  wait for work 60 % of theirs (`idle_wait`, 7 695 of 12 930 samples). Of the acceptor's 655
  samples, the relabel's `commit_attempt` takes 116 — its own work 17, the rest the chunk table's
  mutex (`publish_tlab` 39) and the open-label map's (`worker_with_open` 35) —, the establishment's
  ledger step 99 (56 waiting for the ledger's lock), `invocation_pid` 76 (74 waiting for it),
  waking a sleeping worker for the next member 69 (28 in the semaphore's signal), the
  `#childEstablished` arrival 49 (33 in `Scheduler::reach`, half of it the pass trace's
  `Instant::elapsed`), the drivers' request 22 and the turn flag 20 (16 waiting for the slot
  lock). Lock waits are 1 132 samples over all threads (9 % of the workers' time): the chunk
  table's mutex (the members' `end_attempt` at their hand-in 160, chunk refills 99, TLAB
  publications 37), the ledger's (the members' settlement 96 and the owner's lookups above), the
  world's family map (`World::family`, 88), the family's slot lock (the members' boundary steps
  and hand-ins, about 130) and the scheduler's queues (77).
- *15 workers, window 0* (K = 200 000): the workers wait 92 % of their samples and the acceptor
  holds 14 % of the periods: the time goes to the chain of hand-offs — an establishment requests a
  driver, an idle worker wakes, materialises the next member, runs it and hands it in, and the
  owner wakes — whose cross-worker wake-ups cost about 6.6 µs per member over one worker's
  12.9 µs.

Nothing of these was changed: Q.2's levers (a head establishing itself, a delta snapshot, a larger
window, a family chunk for members' small allocations) wait for the administrator's target, and the
rest are bottlenecks for the record, below.

**Tests (part 1).** `space.rs`: every way of dealing ten positions to a list, a run or neither
(3^10 cases) merges into the sorted union; a child's chunks below, between and above its
parent's, a grandchild relabelled into the child first. `alloc.rs`: a parent and two children
taking turns on a worker, so that their chunks interleave, relabelled into the parent, its ranges
the scan's in address order and holding every object of the children, across a collection and
the commit. `tests/properties.rs`: 32 seeds of 300 random steps over five labels — turns that
open interleaved chunks, relabels into another label or committed state, discards, collections,
every fourth seed under collector stress (every third allocation) — after each of which every
label's ranges are in address order, number its chunks, and hold exactly the objects its shadow
says it owns. The mutation that appends without merging fails the unit tests.

**Part 2: Q's measurements.** On part 1's tree, with part 1's release binary, through a new bench,
`mt-conformance/benches/family_costs.rs` (`harness = false`: compiled by `scripts/check.sh`, never
run by it). Through `manytalk run`: layers, a member's overhead, a member's read path, candidates
parked at a preceding grant, a doom, and G.5's program inside `Transaction atomic:` (`scaling`,
`conflict`). In-process, on the booted kernel image or at the tm and heap levels: re-executions
counted by attempt ids, an establishment by contribution size, R_est's deduplication, the fold, a
family extension, the witness's records and checks, relabels and discards, a member's first
chunk. Each group of sections ran under the measuring lock from a quiet reading, the bench's own
CPU readings before and after each section; medians of 5, G.5's scaling rows medians of 3, and
the read path over eight environment sizes. Q.2's and Q.1's tables are in Evidence, every table
and the method in `benches/RESULTS.md` ("ADR-020 Q").

Departures from Q:
1. **The share of a member's checks that take the slow path is not measured.** Neither the
   barrier's fast path nor its slow path counts its checks, and a counter on the fast path would
   change what it measures. Measured instead: what a slow-path check adds, the verdict entry's
   record and its filter. By D.3's construction a member starts with empty caches, so its first
   check of each subject takes the slow path and records one entry, and every later check of it
   hits the cache; G.5's bodies make no check at all.
2. **How often candidates park at a preceding grant is given by construction, not counted**:
   `parks` makes every member read its predecessor's lent slot, so under the window every member
   that starts before its predecessor's establishment parks once. What the parks cost is measured
   as what the window adds to those members beyond what it adds to members denied at once by a
   later position's grant: 15 µs a member on one worker, 18 µs on 15.
3. **A doom is timed in milliseconds.** Changing a retained read from outside a transaction takes
   an ordinary task, whose delay needs `SystemClock`, which the in-process session does not wire;
   so the doom runs through `manytalk run`, and its own cost is within the runs' spread.
4. **The acceptor is measured at the tm level** (`tm::validate_contribution`, `Delta::establish`,
   the parent's undo append); the interpreter's share of an establishment — the relabel, the
   ledger, the wake, the arrival — is in the empty member's overhead and the profiles.
5. **The full-conflict rows take 50 000 bodies**, not 100 000: every candidate re-executes, and
   with the inline loop one worker's run passes `manytalk run`'s step budget (200 million steps).

**Bottlenecks found and not fixed** (outside part 1's approval, or Q.2's levers), with their
evidence in part 1's profiles and in `RESULTS.md`:
- *The owner's establishment under contention*: past 4 workers the owner slows down (1 µs bodies:
  1.5 µs of the owner's time a member on 4 workers, 4.0 µs on 15) on locks every worker's members
  take — the chunk table's mutex (the members' `end_attempt` at their hand-in, chunk refills,
  `Heap::commit_attempt`'s `publish_tlab`, a second acquisition before the relabel's, which reads
  no chunk's top), the open-label map (`worker_with_open`, `open_label`), the ledger's lock
  (`invocation_pid`, the establishment's ledger step, the members' settlement), the world's
  family map (`World::family`), the family's slot lock and the scheduler's queues (waking a
  sleeping worker). Lock waits are 9 to 10 % of the workers' samples on 15 workers (10 µs and
  1 µs bodies). Q.2's first lever, a head establishing itself, takes the owner out of the path;
  short of it, the owner's and the hand-in's locks are where the time goes.
- *A head reads D under the delta lock at every read* its own redo does not answer
  (`Tx::view_value`): uncontended on one worker, part of a base read's 15 ns over an outer
  attempt's (the read path's table), but a lock the owner's establishments take too; Q.2's
  second lever, a delta published as an immutable snapshot, removes it.
- *The `#childEstablished` arrival's pass trace* reads the clock (`Instant::elapsed` in
  `Scheduler::pass_unscripted`) at every pass of an unscripted checkpoint in parallel mode: 16 of
  the owner's 655 samples, and members pass `#callbackStarted` and `#childCompleted` too.
- *A verdict entry's filter way is a SipHash* (`WitnessLog::way`, `DefaultHasher`): 16 ns per
  record, a duplicate's drop included, where a datum's mix costs 3.3 ns.
- *A member's first chunk*: 128 words of which G.5's bodies use 26, so 816 bytes per member stay
  unused until the next collection (80 MB for 100 000 members): Q.2's fourth lever.
- *Window 0 on many workers*: every member crosses workers twice (a driver woken for it, the owner
  woken by its hand-in), 6.6 µs a member on 15 workers over one worker's 12.9 µs.
- *Registering many footprints in one region* (M4, `RegionControl >> registerRangeOf:from:length:`)
  grows quadratically — 3.5 s for 2 000 footprints, more than 80 s for 10 000 —, which set
  `parks`' size.

For the slices after it:
- **WS-D6.2:** nothing of the gate depends on these numbers; the default window stays 16.
- **Round 3:** nothing.
- **M7's §34.4 baseline:** `family_costs` is M6's part of it, beside ADR-019's `tx_costs`,
  `tm_costs` and `commit_clock`. Q.2's levers wait for the administrator's target (D35, question 7);
  the bottlenecks above are the candidates should the target ask for more than the administrator
  gives.

**Verification.** Part 1, before its commit: `mt-heap`'s tests in release and under
`MANYTALK_GC_STRESS` 1 and 7, `tx_families` in release and under `MANYTALK_GC_STRESS=7`, the
transaction classes (`--filter Transaction --filter Conformance-ClosedChildren --filter
Conformance-TransactionLocal`, 268 tests: 254 passing, 14 skipped) under `MANYTALK_GC_STRESS=17` in
a debug build under both executors, and `scripts/check.sh`. Merged with main 480145b (WS-C7.2,
corpus and documentation only), everything ran again on the merged tree: `scripts/check.sh` is
green; both executors run 1 263 tests, 1 219 passing and 44 skipped, main's counts; the
fault-injection build passes all 1 263 under each; `tx_families`, `tx_rows`, `tx_stress`,
`tx_grants` and `family_model` pass in release, and `tx_families` under `MANYTALK_GC_STRESS=7`;
the transaction classes (269 tests, 255 passing, 14 skipped) pass over parallel seeds 1..100 and
under `MANYTALK_GC_STRESS=17` in a debug build under both executors, the parallel run with
`--timeout 120`.

**The integrator, at the merge** (main 480145b and the slice): part 1's change to `mt-heap` was
reviewed on its own (the merge from the back, its debug checks and its tests), as S asks of a change
to M6.0's heap. The merged tree passes `scripts/check.sh`, both executors' suites under the default
window (1263 tests, 1219 passing, 44 skipped) and under `--speculation-window 0` (1196 passing, 67
skipped), and the fault-injection build under both (1263 of 1263). The interleaving packages pass
over reference seeds 1..100 (247 tests, 246 passing, 1 skipped), the family classes over parallel
seeds 1..30 (253 tests, 248 passing, 5 skipped), and the slice's classes under window 2 over seeds
1..10 of each executor (184 tests, 176 passing, 8 skipped). Under `MANYTALK_GC_STRESS=17` in a
debug build, the transaction classes pass under both executors (391 tests, 376 passing, 15
skipped), the parallel run with `--timeout 120`. In release, `tx_families` (also under
`MANYTALK_GC_STRESS=7`), `tx_rows`, `tx_stress`, `tx_grants`, `family_model`, the unit tests of
`tm`, `barrier`, `scopes` and `families`, and `mt-heap`'s tests (also under `MANYTALK_GC_STRESS=7`)
pass.

## Implementation notes (WS-D6.2: every stage-6 row green, the gate as one command, 2026-10-23)

WS-D6's round 2 (S, "Round 2") makes sure every stage-6 row is green under both executors, under
`MANYTALK_GC_STRESS` and over many seeds, ahead of round 3's 1000-seed gate, on main f62c655, where
every slice of rounds 1 and 2 has merged and every row's tests run. It changes no runtime file: it
writes R.6 as one command, `scripts/stage6-gate.sh`, with `tools/tests/test_stage6_gate.py` checking
its selections; reviews the plan against what the slices built and their departures; writes R.4's
`FamilyLitmusTest`, which no slice had; makes F-34.3-065's test assert what its row claims under
every window; fixes four races in tests that 1000 parallel seeds found or showed by their pattern;
and records the rows' statuses from the gate's run over 100 seeds. The machine was quiet (below 5 %
CPU) before the gate's runs, and nothing else ran beside the slice.

**The rows.** Both executors run 1266 SUnit tests, 1222 passing and 44 skipped (`needs feature
fault-injection`), test by test alike — main's 1263 with `FamilyLitmusTest`'s three —, and under
`--speculation-window 0` 1198 passing and 68 skipped (main's 1196 and 67 with the candidate leg of
`FamilyLitmusTest` skipping and its two other tests passing); the fault-injection build passes all
1266 under each executor. A per-test diff against main shows the three new tests and nothing else.

**The gate over 100 seeds** passed every step and wrote the matrix, in six minutes with the
binaries built: the reference runs (1266 tests, 3 s; the fault-injection rows' 27), the Rust rows
(48 s, 16.8 GB peak), the soak (878 tests over 100 parallel seeds, 834 passing and the 44 injection
tests skipped, 137 s, 167 MB), the fault-injection soak (234 tests, 23 s), the Rust rows' soak (77
s), the exit tests (70 tests, 24 s, a 64.4 GB peak), the model check at its full bound (18 s, 2.4
GB), the interleavings (152 tests over reference seeds 1..300, 46 s), the plans and the matrix
(docs/maintain/conformance.md "The stage-6 gate" has the table). It answered
`stage gate 6 passed: all 277 row(s) passing` and `soak gate passed` at `--require-mode
reference,parallel --require-soak 100`, and the stage-5 count all 227 rows; the 44 stage-6 rows
still `planned` became `passing`, and no other row changed. The rehearsal over 5 seeds as a dry run
passed every step too.

**Stress and seeds.** Under `MANYTALK_GC_STRESS=17` in debug builds the stage-6 tests and M6's
runtime suites — `Conformance-ClosedChildren`, `Conformance-TransactionLocal`,
`ConformanceTransactionalAllocationTest`, F-34.3-090's and F-34.3-181's legs,
`ConformanceTransactionExhaustionTest`, the examples 4, 12, 14, 15, 24, 25 and 26,
`NestedTransactionTest`, `TransactionalCollectionTest`, `FamilyLitmusTest`,
`ChildFailureExportTest`, `FamilyDiagnosticsTest` and `TransactionLocalGrantTest`, 153 tests — pass
under both executors (142 passing, the 11 injection tests skipped; 187 s and 203 s, the parallel run
with `--timeout 120`), and the 55 tests of the suites that inject
(`ConformanceTransactionExhaustionTest`, the two `NestedTransactionTest` classes,
`ChildFailureExportTest`, `TransactionLocalGrantTest`) all pass in a debug fault-injection build
under both executors (18 s each). The interleaving rows of stages 5
and 6 — their six packages and examples 24 and 25 — pass over reference seeds 1..300 (the gate's
step), and with `FamilyLitmusTest` (155 tests in 49 s) before it. Beyond the brief, to find what
round 3's 1000-seed gate would meet first, the same selection in release — without
`ConformanceTransactionExhaustionTest`, whose tests only inject, and with `ToolSessionTest`'s two
family legs: 148 tests — ran over 1000 parallel seeds: two failed once each, races in tests
(below). With the races fixed they pass
over 2000 parallel seeds (709 s, the 4 injection tests skipped) and over reference seeds 1..1000
(323 s), and the 55 tests of the injecting suites pass over 1000 parallel seeds of the
fault-injection build (51 s). The classes of the race fixes pass over 300 seeds of each executor
under the default window and over 50 seeds under windows 0 to 3 (0 and 2 parallel, 1 and 3
reference), skipping where an order needs a wider window.

**`FamilyLitmusTest`** (departure: R.4 and S give it to WS-T4; T4.1 and T4.2 verified the family's
opacity at the tm level in `tx_families.rs` and left the image's suite unwritten, so the soak R.6
names would have selected nothing). Three tests in `Kernel-Tests`: a family's one member, the head,
reads `x` and is held while a commit moves `x` and `y`; released, it reads `y`, whose version
exceeds its read version, and its extension finds its own read stale, so it re-executes before
it could observe `x + y ≠ 0` (`testNoMemberRunsOnAnInconsistentView`, R.4's name; two arrivals at
the read's note, one at the sum's, the transaction in its first attempt); the same for a candidate
run ahead of a held C0 (`testNoCandidateRunsOnAnInconsistentView`, skipped under a window of 0;
since slice WS-J6b C0 starts only once C1 re-executes, at its second start: a C0 established
before C1 resumed past the read's note had C1's turn invalidate it there, one arrival fewer —
under the JIT alone 0 of 10 000 seeds before WS-J6b's sub-quanta and 14 of 10 000 with them,
under load 9 of 20 000 and 90 of 20 000, never an inconsistent view);
and, unscripted for the soak, two writers moving the pair 20 times each by transactions while two
readers run five transactions of four members that check the sum between reads a yield apart
(`testMembersNeverSeeAnInconsistentView`). A member that sees another sum notes `#familyZombie`, an
arrival recorded even when its execution is discarded later — a candidate's view is never
otherwise observable after its discard — and signals an Error that would cross as the operation's
failure; the run passes about 550 checkpoints, and a note passed first proves the trace (its last
4 096 passes) holds the whole run.

**F-34.3-065, a test fixed** (its order `derivedCancellationDiscardedOnRetry` was vacuous in some
schedules). Under the default window C1 and C2 ran ahead of C0 and could complete before C0's
failure was established, keeping their own outcomes (D35, stream default 13); the decision derived
from C0's failure then cancelled nothing, and the retried attempt's uncancelled members showed
nothing of a derived cancellation's discard. Under the reference executor's seed 2 both ran first,
and the first attempt's aggregate retained no cancellation (a `manytalk run` of the same
operation). C1 and C2 now read the gate and, while it is closed, wait for the derived cancellation,
noting it as they accept it, and the parent's handler notes whether the aggregate retained the
cancellation; both orders assert that it did, in the first attempt only. The test passes over
reference and parallel seeds 1..300 under the default window, and over 100 seeds of each executor
under windows 0, 1 and 2 (under 0 the members never start and are settled cancelled, which retains
it too).

**Races in tests, fixed** (found running the stage-6 tests and M6's suites over 1000 parallel
seeds, beyond the brief; in each the runtime did what ADR-020 says, and the test assumed an order
the parallel executor does not promise):
- **R-20.11-01's contrasting order** failed at one seed of 1000 ("schedule incomplete:
  #(#c2Named2011)"). C0 was released once C2 had passed its start note, and C2 was then to hold at
  a second checkpoint until the owner's second `#childEstablished`; but C0's establishment and C1's
  follow C0's release at once, and the derived decision reached C2 between its two checkpoints, so
  it was cancelled without arriving at the second (the trace: `#c2Started2011`, C0's and C1's
  `#childEstablished`, C2's `#childCompleted`, no `#c2Named2011`). C2 now works on until the
  cancellation reaches it, its `ifCurtailed:` block covering its start note; the script binds no
  second checkpoint. **F-34.3-139's second order** had the same pattern (C3 held at `#c3Named139`
  after `#c3Started139`) and is changed the same way; its scripts no longer bind
  `#childEstablished`, which the plan's checkpoints follow.
- **E-33.6-25's second order** (WS-C7.2's) had it too, with a longer window — record 2's check
  had to fail and be established after its release —: it now releases record 2's check only once
  record 4's is held at `#example25Record4Checking`, which a watcher task sees through
  `RuntimeDiagnostics processes` (as example 24's watcher does); the narrative's sentence on the
  schedules says so. The example's callback is unchanged.
- **`TransactionalCollectionTest`'s promotion legs** (WS-F4.2's
  `testAValidCandidateIsPromotedAndContinuesAsTheHead`, failed at one seed of 1000 with "Expected 1
  but was 2", and `testAnInvalidCandidateReexecutesAsTheHeadAtItsTurn`, which shares its callback):
  C1 reached its hold only after C0's establishment, passed it without holding — no wake, so no
  quantum's poll — and read and completed as a candidate in the same quantum, and the owner
  invalidated and re-executed it (the trace: `#c1HeldTCP` after the first `#childEstablished`, then
  C1's `#childCompleted` and `#childInvalidated`, a second `started C1`). C1 now yields after the
  hold, so its next quantum's poll promotes it, or discards it at its turn, before it reads.
  WS-F4.2's departure 2 holds: a candidate meets its turn at a quantum's start.

**The plan** (S: "the ambiguities reviewed against the slices' notes"). Every entry with an
`ambiguity`, a `blocked_by` or an assertion that named a slice was checked against what the slices
built and their departures:
- **`blocked_by`** names the facilities a row's tests rest on and no slice any more (departure from
  the brief's "emptied": `stage_plan.py --check` requires a non-empty list, and stages 2 to 5 keep
  their facility lists after their rows pass; the slices that built them are in `streams` and the
  ambiguities' notes). F-34.3-220's entry naming only its verifying slice is gone.
- **The orders and checkpoints** are the tests' — every interleaving row's script names and the
  runtime checkpoints its scripts bind or its assertions read from the trace (a scan of the tests
  found no difference) —; the plan's comment says so.
- **Each `ambiguity` (43, six added) begins "Settled"**, with the notes that say so, **or "Open"**:
  F-34.3-083's exemption of establishments beneath a grant the transaction already holds, which
  WS-A10.2's departure 7 left and WS-F4.2's departure 9 kept, stays open for the integrator and the
  administrator; A10.2's departure 1 touches no row. D35's decisions 6 and 8 to 10 and the
  administrator's decision on F-34.3-084 and 105 stand where they apply (F-34.3-194, 135, 080 and
  083, R-20.13.2-01, 085, 078; 084, 105).
- **Where a test asserts less than R.1, the entry says what and why.** An establishment's step
  wakes the processes it releases — a returned grant's waiters, a member a derived decision cancels
  — before its last effect, the owner's arrival at `#childEstablished`, which they may precede
  under the parallel executor (WS-F4.2's departure 10): F-34.3-078 orders the write after the third
  `#leaseReturned` instead of the third `#childEstablished`, R-20.11-01's contrasting order C2's
  cancellation after the first `#childEstablished` instead of the second, F-34.3-083 the member's
  `#leaseReturned`, not its own `#childEstablished`, before the write (E-33.6-24's entry, WS-C7.2's,
  said so already). F-34.3-058's 'note of its frontier' stays the notes' order of C1's start and
  read before C0's write: N.1's frontier field exists since WS-E7.1, and while C0 is held
  unestablished it is 0 by construction. F-34.3-088 holds the writer at its first
  `#awaitBeforeAccess` where R.1 names the second `#sharedWriteBeforeAcceptance` (WS-A10.2's
  departure 6).
- **R-20.13.2-01**'s "the reference executor runs C0 first" no longer holds under the default
  window: the reference executor claims C0 first, and a seed's preemption may run C1's write first
  (the answer is the same, R.2). The M6b rows' entries name the window their orders need.
- The four stage-5 entries of the M6 legs (F-34.3-090, 181, 184, X-27.6.10-03) and the class and
  package comments of the stage-6 packages say the tests run; `tools/tests/test_stage_plan.py` pins
  the "Settled"/"Open" form, the one open entry, the slice-free `blocked_by` and the entries that
  say a test asserts less.

**The gate** (R.6, departures marked). Stage 5's script with `--stage 6` after the stage-5 count as
a dry run, F-34.3-059's companion in `tx_rows`, and every stage's plan checked:
- **The soak selection** is stage 5's with R.4's suites and the others M6 added:
  `NestedTransactionTest`, `TransactionalCollectionTest`, `FamilyLitmusTest`,
  `ChildFailureExportTest`, `TransactionLocalGrantTest` (departure: R.6 does not name it; WS-A10.2's
  runtime suite),
  `FamilyDiagnosticsTest` and `ToolSessionTest`'s two family legs (departure: WS-E7.1 added them to
  the web tools' suite; the class's other 38 tests, which stage 5's soak did not select either, cost
  34 s over 100 parallel seeds alone, the two legs 2.8 s; `test_stage6_gate.py` checks that every
  leg whose selector names a family is selected).
- **The fault-injection soak** is stage 5's — `NestedTransactionTest` and `ChildFailureExportTest`
  were already in it — with `TransactionalCollectionTest`, which injects nothing (R.6 names it: its
  members run with the build's hooks).
- **Step 5 is two steps** (departure): the exit tests (`tx_stress`, `shared_cells`, `tx_grants`,
  `tx_families`) and the model check at its full bound (`family_model -- --include-ignored`), so
  that the summary gives the full bound's time and size apart; no other binary has an ignored test.
- **The interleavings step** selects R.6's six packages and examples 24 and 25 (departure: the M6b
  examples' rows are interleavings outside those packages).
- **The limits**: the soak 1800 s + 12 s a seed, the fault-injection soak 1800 s + 3 s, the Rust
  rows' soak 1800 s + 6 s, every other step stage 5's.
- `test_stage6_gate.py` also checks that every filter selects a test the corpus defines (a missing
  suite would pass the soak unrun, as `FamilyLitmusTest` would have) and that the fault-injection
  reference run selects every row test of a class with an injection test.

For round 3:
- **The 1000-seed gate**: `scripts/stage6-gate.sh --seeds 1000`, under an hour by the 100-seed
  run's numbers — about 25 minutes of soak (more for the shared regions it accumulates), 4 of
  fault-injection soak, 13 of Rust rows' soak, the rest fixed; the steps' limits leave five to
  twenty times that.
- The exit tests' peak resident size is 64.4 GB: the machine must have it free; the Rust rows'
  steps peak at about 17 GB.
- **Open**: F-34.3-083's exemption (above) and WS-A10.2's departure 1 (a sequential regrant that
  waits parks the materialised member) — neither blocks a row.
- **`FamilyLitmusTest`** is WS-D6.2's in WS-T4's place: a reviewer of WS-T4's may want it, and its
  unscripted shape is the one the soak runs at 1000 seeds.
- The browser checks: `--attempts`' family leg and a candidate's marking (WS-F4.2's and WS-C7.2's
  notes: example 24's held state is a live candidate).
- M6's close in README, roadmap, architecture and CHANGELOG; ADR-020's Evidence.

**The integrator, at the merge** (main f62c655 and the slice): `FamilyLitmusTest`, which S gives
to WS-T4 and this slice wrote (departure 1), was reviewed as WS-T4's by the integrator: its three
tests hold R.4's exit test in the image. The merged tree passes `scripts/check.sh`; the stage-6
gate at `--seeds 100 --dry-run` passes every step (277 rows of stages 1 to 6, the soak 138 s, the
exit tests 64 GB peak); both executors' suites under the default window (1266 tests, 1222
passing, 44 skipped) and under `--speculation-window 0` (1198 passing, 68 skipped) agree; and under
`MANYTALK_GC_STRESS=17` in a debug build the classes this slice changed or added pass under both
executors (92 tests, 85 passing, 7 skipped). With this merge the administrator's decision of
2026-10-23 on M6's scaling target is recorded in Q.2 and in the administrator's decisions (question
7).

## Verification at M6's close (integrator, 2026-10-23)

Main 653e49e on the 16-core Apple Silicon machine, no agent running (total CPU usage 11.1 % at the
gate's start). It holds the merges of:
- slice M6.0 and WS-T4.0's model check;
- round 1 (M6a): WS-T4.1's two parts, WS-A10.1, WS-D6.1, WS-T3.1, WS-F4.1, WS-X2.1, WS-A10.2 and
  WS-C7.1, with the serve-test race fix and the export-recipient fix;
- round 2 (M6b): WS-E7.1, WS-T4.2, WS-F4.2, WS-C7.2, WS-F4.3 and WS-D6.2;
- round 3: the browser check's family leg under the speculation window (d354e33), and
  `FamilyDiagnosticsTest`'s snapshots waiting for the rows they assert on (653e49e).

M6's exit (R.6) is met:
- **The gate.** `scripts/stage6-gate.sh --seeds 1000` passed every step in 53 minutes: the reference
  runs (1266 tests, 1222 passing, 44 skipped; the fault-injection rows' 27), the Rust rows, the soak
  (878 tests over 1000 parallel seeds in 2017 s, 371 MB peak), the fault-injection soak (234 tests
  over 1000 seeds in 244 s), the Rust rows' soak (754 s), the exit tests (60 GB peak), the model
  check at its full bound (16 354 478 states), the interleavings (152 tests over reference seeds
  1..300), the plans of stages 6 to 2 and the matrix. All 277 rows of stages 1 to 6 passed, every
  test over 1000 seeds, with stage 5's 227 checked first; the ingest changed no row, WS-D6.2's run
  over 100 seeds having recorded them all. The first run over 1000 seeds failed its soak once,
  `FamilyDiagnosticsTest >> testCountsAnEstablishmentAFailureAndAReexecution` at parallel seed 680,
  a race in the test: an operation's last member settles after its owner's last establishment and
  wakes the owner, held at its checkpoint, for a moment in which a snapshot does not list it (§31,
  N.1). The test's snapshots now wait, within a bound, for the rows they assert on (653e49e), and
  the second run is the one recorded here.
- **The suite under the parallel executor.** `manytalk test --parallel --timeout 120` gives the
  counts of `manytalk test`: 1266 tests, 1222 passing, 44 skipped (under `--speculation-window 0`
  1198 passing and 68 skipped, both executors alike); the fault-injection build passes all 1266
  under each executor, and `scripts/check.sh` is green.
- **The browser checks**, against a server of their own on a throw-away port: single, `--two-tabs`,
  `--actor-cycle`, `--regions` and `--attempts`. The family leg of `--attempts` follows the server's
  speculation window since round 3 and shows a live candidate's marking: under the default window
  the held family's second member is a *candidate*, complete with a provisional success, and the
  third a *candidate* awaiting its turn at its nested admission; under `--speculation-window 0` the
  leg finds the head and a position not started, as M6a. Every `ok` was true and nothing reached
  standard error.
- **Q's measurements** are in Evidence (WS-F4.3), and the administrator set M6's scaling target from
  them (D35, question 7, 2026-10-23; Q.2): G.5's 100 µs bodies inside one transaction at least 7× on
  15 workers under the default window, met at 7.95×.

The administrator's questions at the close (2026-10-23, D36):

1. **This record's acceptance**: as built, with the departures in its implementation notes and the
   amendments made at the merges (default), as for ADR-017, ADR-018 and ADR-019. *Decided
   2026-10-23: accepted as built (D36).*
2. **WS-A10.2's two open departures** (its notes; F-34.3-083's plan entry, "Open"). Departure 1: a
   sequential regrant that waits parks the materialised member at its start, where I.5 leaves the
   position unmaterialised — equivalent under the serial readiness a chained operation keeps (H.5).
   Departure 7: I.5's count holds back every overlapping transaction-local establishment, a
   delegated sub-borrow beneath the transaction's own grant included, so a nested plan over a
   footprint an ordinary waiter waits for dooms the transaction, which retries; an exemption for
   establishments beneath a grant the transaction holds would spare that retry. Default: both stay
   as built and recorded, taken up when a measurement or a row asks. *Decided 2026-10-23: the
   default, both kept as built (D36).*
3. **F-34.3-194's broken reference** (question 6): the row's "§3.1 item 3" is noted for a correction
   of the specification, which is the administrator's. Default: the note stays until the next
   revision of the Foundation. *Decided 2026-10-23: the default (D36).*
4. **The streams' worktrees**: removed at the close (default), as at M5's. *Decided 2026-10-23:
   removed (D36).*

Follow-ups recorded in the notes, none needed for stage 6:
- M7's §34.4 baseline (D35, 2026-10-23): Q.2's levers and the bottlenecks WS-F4.3 measured, M4's
  quadratic footprint registration, round 1's in-attempt access cost ("Round 1's costs"), and the
  `SharedStorage` read row's sensitivity to the environment's size (WS-F4.2's notes,
  `benches/RESULTS.md`).
- The default window stays 16: WS-F4.3 measured it at least as fast as serial readiness for every
  body but under full conflict, where every candidate re-executes.

## Amendment (ADR-021: Q.2's levers, `family_costs` in the baseline, A10.2's departures, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: Q.2's structural levers and WS-F4.3's bottlenecks are disposed
of by ADR-021 E.4 (d) — three local, unobservable bottlenecks fixed in slice A11.2 (the pass trace's
clock read at every unscripted checkpoint in parallel mode, the verdict filter's SipHash, the
member's first chunk size), each kept when `family_costs` shows no row slower — and, since the
administrator set a target of M4 parity for 10 µs bodies inside one transaction (D37, question 3: at
least 8× on 15 workers, against the 1.78× Q.2 measured), the structural levers come into 0.1 in
A11.2 after P1.2's measurements, and P1.3's baseline carries the target as a regression check;
`family_costs` is M6's part of the §34.4 baseline (E.5), its G.5 program the "explicit scheduling
overhead" rows outside a transaction and the "speculative bookkeeping" and "conflict recovery" rows
inside; WS-A10.2's departures 1 and 7 are kept (I; D36), a measurement recorded if `family_costs`
shows departure 1.

*Declared in slice M7.0 (2026-10-23):* nothing changed here.

## Amendment (ADR-021: closed children at M4 parity, slice A11.2, 2026-10-27)

The administrator set a target of M4 parity for 10 µs bodies inside one transaction (ADR-021, D37
question 3: G.5's program at least 8× the inline loop on 15 workers under the default window, Q.2
having measured 1.77×). Slice WS-A11.2 built Q.2's first lever and the contention fixes its
profile asked for; this section records them as built. D.1, C.2, J.3 and K.4 above describe the
owner as the only establisher, one slot lock and a driver claiming its chunk; each is amended
here — a note at each says so —, and the text above stays as M6 built it, which is still how the
reference executor and a scripted schedule run.

**D.1 as built: who establishes.** Under the **reference executor**, or the parallel executor with
a **script installed**, nothing changed: the owner establishes everything, a member's hand-in
wakes it, and every schedule, trace and arrival is M6's. Under the **parallel executor with no
script**, the family has an **acceptor's role** (`TxFamily::acceptor`, one `AtomicBool`, taken by a
compare-and-swap and left with a release store), held by one process at a time, and the
establishments are made by whoever holds it, one at a time and in logical order:

- the **owner** takes it for each pass of its join step (`run_acceptor`) and leaves it before it
  returns or parks;
- a **member** that hands in marks its position complete in the operation's shared states
  (`MemberStates::mark_complete`, no ledger lock) and tries the role (`accept_as_member`). Holding
  it, it takes the frontier's contribution out of its slot (the slot lock is a leaf lock, so the
  checks below run outside it), and establishes it itself when it is a **success that touches
  neither the parent's record nor a grant** — no report label, no undo entry, `afterCommit:`
  block, quota charge, deferred return, temporary footprint, transaction-local grant or open
  layer, no lease its member holds (`member_may_establish`) — and is **valid** (its code epoch the
  session's, then `tm::validate_contribution`, D.2 items 1–3); it goes on with the next position.
  Everything else is the **owner's**: an invalid contribution (E.1), a failure, a cancellation, an
  exhaustion (F.6), a doom (E.3), a frontier that settled without starting (`pass_unstarted`), the
  end of the positions — the member puts the contribution back, leaves the role and wakes the
  owner (`Ledger::wake_scope_waiters`). When the frontier's member has not completed it leaves the
  role and looks at the frontier once more (the **last look**): a contribution there and the role
  free, it takes the role again — a hand-in that found the role taken relies on that look, never
  on a wake.

A member's establishment (`establish_by_member`) makes D.4's steps for a success without touching
the parent's record: the reads into R_est and the redo into D under the delta lock (an exhaustion
there is the owner's: nothing is established), its chunks relabelled into the parent's label (the
parent's record reads its ranges again at the fold — `chunks.invalidate()` in `fold_family` —,
since the relabels' stamps are other workers'), its result into the result Array, its member's
default allocation lease ended, the position's state in the scope record with the window it opens
(`Ledger::establish_position`), the slot established, the frontier moved, the next running
candidate's turn signalled (J.3), drivers requested for every position ready (K.4 below), and
`#childEstablished` passed in the owner's name — no script is installed, so the pass holds nothing
(P). **The owner keeps** the fold and the delivery (C.6, H.4), every failure and its derived
decision (E.4), invalidation and re-execution (E.1–E.2), the doom and the abandonment (E.3),
exhaustion (F.6), the operation's grants and the returns of what its members hold (I.6), and the
passing of an unstarted frontier. **The owner sleeps** in its join — registered as the scope's
waiter, then its last look: a doom, a contribution at the frontier while nobody holds the role, or
an unstarted frontier to pass — and is woken by a member that leaves it something, by the last
settlement (`Ledger::settle_established_member`, the count dropped without the slab's lock), or by
a claimed frontier position that settled without starting behind a started member
(`unstarted_settled`).

**A member's wait for its establishment** (D.1, J.3 as built). A member whose hand-in found the
role taken — and whose contribution a member may establish, on a pool of at least half the window's
workers and more than one (the
owner, which establishes the others, needs a worker), after a short body of at most 2 048
interpreter steps (a long body's park and wake cost it little, and its wait would keep a worker
from a ready position) — watches the frontier for at most 30 µs while
it is at most 8 establishments away (`await_establishment`): established, it settles at once and
nobody wakes it; the role left with a contribution at the frontier, it takes the role up; a doom,
the distance or the time sends it to the awaiting step, which parks it on `#turn` with its slot
**marked parked** (`TxFamily::parked`,
set under the slot's lock while the slot is not established). A member's establishment takes the
mark when it sets the slot established, under the same lock, and wakes the member only then — a
member that marked first is woken, one that looks later finds its slot established; the owner's
establishments wake their members always, as D.1 had them, and a member's start clears the mark.

**C.2 as built: the slots** are striped (`mt_process::family::Slots`): position *p*'s slot lies in
stripe *p* mod *n*, *n* = min(positions, 32), each stripe under its own leaf lock on a 128-byte
line, every stripe's mutex locked once at the admission (macOS's `std` mutex is boxed lazily at its
first lock, never inside a `NoAllocZone`). A step holds one slot's stripe at a time: a member's
start decides its mode from the **frontier**, read under its own slot's lock (C.3, J.2) — the
frontier is stored after the predecessor's slot is set established and before the successor's turn
is signalled under the successor's lock, so the start sees either the old frontier (and the signal
finds the candidate) or the new one (the head) —, and `pass_unstarted` reads the window's later
slots one at a time (a later member, once started, stays so until an abandonment empties its
slot).

**K.4 as built: drivers.** A transactional operation's driver claims one position at a time and
runs it (`Executor::run_family_driver`) instead of claiming its chunk of 16 and materialising them
in turn — a driver holding claimed positions behind a member's hand-in serialised the window — and
retires only when nothing is ready; an establishment requests a driver for every position ready
(`Established::ready_total`, the scope record's count of ready positions), up to the pool's
workers, not only for those it made ready.

**A latent lost wake of WS-F4.2's pass, fixed.** Under the parallel executor a member's hand-in
behind a claimed but unmaterialised frontier position could wake the owner before that position
settled without starting; the settlement woke nobody unless it settled the operation, and the
later member waited for its turn for ever. `settle_unstarted` now wakes the owner when the settled
position is the frontier and a later member started, and the owner's last look sees such a
frontier. The reference executor's one driver materialises its claims in order, so no later member
has started there: its schedules are unchanged.

**Q.2's levers as built** (the numbers in ADR-021's notes of slice A11.2, each with its commit,
binary, command and conditions):

1. **A head establishing itself** — built as the acceptor's role above: a member establishes the
   frontier's successes, its own and its successors', without waking the owner. G.5's 10 µs
   bodies inside one transaction: 1.91× → 2.63× (1cd080b), and 6.02× with the fixes below.
2. **A delta published as an immutable snapshot** — not built: G.5's bodies read and write nothing
   shared, so D stays empty and its lock is taken only by establishments, one at a time, and by the
   fold; even skipping the empty delta's lock moved nothing measurable (191–200 against 190–203
   ms).
3. **A larger window** — measured, not adopted: on the slice's head 16 gives 5.98×, 32 4.76×,
   64 5.09× (members waiting ahead of the frontier park beyond `await_establishment`'s
   distance). The default stays 16 (`mt_interp::DEFAULT_SPECULATION_WINDOW`).
4. **A family chunk for members' small allocations** — not built: the member's first chunk is 32
   words (ADR-021 E.4 d), and moving the member's relabel off the establishments' one-at-a-time path
   into the member's own last step moved nothing measurable (179–183 against 178–184 ms), so a
   family chunk, which would change A.5's one label per chunk, has nothing to gain on the target.

Beside them, the **contention fixes** the profile asked for: the slots striped (above), a
member's family taken from the worker's operation cache instead of the world's map
(`Interpreter::operation_family`), the unscripted passes of `#childCompleted` and `#childPromoted`
made without the member's name and frame (ADR-018 G.4's `pass_if_unscripted`), and the hot shared
locks — the scope slab's, the chunk table's, the open labels' and the slots' stripes — tried a few
times before they block (`mt_core::sync::lock`): under fifteen workers macOS's mutex convoys,
handing a sub-microsecond section over through a kernel wake.

**The model** (C.8, `family_model.rs`, extended first in slice WS-A11.2): a member's hand-in wakes
the owner or tries the role; the role is held by the owner or by one member; a holder samples and
establishes the frontier's successes, sets the frontier's turn flag, leaves a contribution or the
end to the owner and wakes it, stops and makes its last look; the owner parks in its join and is
woken. Three seeded defects are caught, their counterexamples printed in this record's terms —
`NoRecheck` and `NoOwnerWake` break (L), "neither the owner nor a member can take a step", on the
scenario mixed-versions; `MemberValidatesAsHead` breaks (E), "C1 observed x = 0, E_1 holds 1", on
the new scenario stale-success —, and the full bound holds: 179 193 347 states, 639 079 803
transitions, 359 s, 17 GB at its peak (16 354 478 states before). The model abstracts a member's
sleep — a member waiting for its establishment is enabled once its slot is established —, so the
parked mark (above) rests on its lock argument and on the parallel soaks.

**As built by slice A11.4** (ADR-021, "The administrator's decision D38": one more lever, then the
number decides). The lever was built in two forms and **neither is kept**, so everything above
stands as slice A11.2 built it; nothing above is amended. In the first, as D38 names it, a member
holding the acceptor's role collects up to *b* of the frontier's complete successes — each taken,
validated against D after its predecessor's merge, merged into D and R_est — and then records
them with each shared lock taken once for the run: the open labels' and the chunk table's for the
members' relabels into the parent's label, the authority tables' read lock for the default leases'
ends, the scope slab's for the positions' states and the window, the driver table's for one
request; the frontier then moves past each position in turn. In the second, each position is
established and published at once — its ledger state with the window, its slot, the frontier —
and only the relabels, the driver request, the passes and the drops wait for the run's end.
Measured on G.5's 10 µs bodies inside one transaction on 15 workers (ADR-021's notes of slice
A11.4), neither moves the row: the runs average 1.7 to 2.7 positions, since the holder catches up
with the frontier's member, still running as a candidate, at the end of nearly every tenure, and
the first form loses at *b* 8 and 16, its members spinning and the window shut until the run is
recorded. The model was not extended: both forms are sequences of its establishment steps, the
frontier moving one position at a time, the turn flags and the owner's wakes those the
establishments one by one give. The bound the slice found instead is the operation's supply of
drivers (K.4 as built): about 11 live drivers for 15 workers while about 8 ready positions wait
some 15 µs to be claimed — K.4's request adds drivers only until the live ones, mostly busy,
reach the ready count —, and adding drivers or widening the window costs more in members waiting
for their turn than it gains.

## Amendment (ADR-022: finer recovery to M9, the driver supply, the vocabularies, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: E.3's "leaves M8's finer recovery open"
and D35 question 1's "M8 can still add partial recovery" are **deferred to M9**: the restricted form
has no transaction attempt to recover, and whole-outer-attempt retry stays the only recovery of an
established outcome; K.4's driver supply as amended by slice A12.1; the vocabulary rule (A.5) keeps
"candidate", "window" and "promotion" the family's.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* nothing changed here;
every name M8.0 adds says `level0` (`--level0`, `World::level0`, `Level0Table`,
`WaitReason::Level0`, the checkpoints `#level0…`), and `--speculation-window` keeps its name.

*Measured in slice WS-A12.1 (2026-10-30; ADR-022 "Implementation notes of slice A12.1"):* nothing
above is amended: K.4's driver supply and D.1's members' wait stay as slice A11.2 built them. The
slice built D38's three levers — drivers waiting on their operation for its next ready position
with the supply an establishment requests raised to the admission's, a member parked for its
establishment settled by its establisher without running again (after the acceptor's tenure, or
in the owner's step), and claims by a compare-and-swap of a claim word — and none moved G.5's 10 µs
bodies inside one transaction on 15 workers beyond the runs' spread (5.74× on main e5922af, its
check at least 5×, D40). The forms that start every position as it becomes ready made the row
slower, to 3.65×: a member's start and the acceptor's establishments then contend on the family's
shared structures — the chunk table's lock, which a member's hand-in, its allocations and the
acceptor's relabel all take, the slot stripes, the scope record, the wakes of the members that run
ahead and park —, the acceptor's work rising from 0.41 to 1.45 µs a position and a member's
materialisation from 0.33 to 1.62; on K.4's supply a position waits about 11 µs for a busy driver,
and that lag keeps the starts and the establishments apart. The members settled by their
establisher cost the row 13 % on 15 workers, where the serial establishment binds, and gained
4.6 % on 8, where the workers do. The model was not extended: no step's protocol changed, only
which worker runs a parked member's settlement, which the model abstracts.

## Amendment (ADR-028: finer recovery moves on, the layers reused for segments, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: the amendment above's
"finer recovery … deferred to M9" moves on, deferred with D35 question 1's partial recovery to the
round that designs Level 0 inside transactions (ADR-028 M row 2, I.4; D74, item 6): stage 6 passes
with whole-outer-attempt retry, which §16.7.11 always permits. B.2's layers are reused for a chain's
segments (ADR-028 B.2), their vocabulary staying the records' — "layer", and a layer's range of the
undo log, which ADR-028 calls its log range —, and "candidate", "window" and "promotion" the
family's.

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here; every name
the slice adds says `level0` (`Level0Form`, `AttemptKind::Level0Chain`, `Level0Issue.layer`,
`Level0Table::frontier`, `Mode::CHAIN`, `#level0Validated`, `#level0Published`, `#level0Recovered`,
`level0ResetPredictor`).

## Note (ADR-034 slice WS-RC1: labelled objects slide within their chunks, 2026-11-18)

A sliding compaction (ADR-034 A.7; `--gc-compact always`) slides labelled objects like any other,
within their chunk: a slide keeps address order and a chunk's objects lie back to back, so each
chunk's survivors stay one run with its label; the chunk table is rebuilt from the old one, each
chunk's live words becoming [new(start), new(top)), empty and discarded chunks dropped and
neighbours of one label merged, so a label's ranges are at most as many as before and its tails are
gone. A.5's chunk list per label needs nothing more: `Attempt::owns` reads its ranges again when the
attempt stamp changes, a collection among the causes. A discarded chunk's objects are never marked
and a reference to one is cleared, as the copy clears it.

## Implementation notes of slice WS-K23 (a sequentially lent member is the head, 2026-11-19)

**What failed.** `TransactionLocalGrantTest>>testASequentialLendingInsideATransaction` (slice
WS-A10.2; H.5, I.6) failed "Expected 4 but was 5", five `#leaseGranted` where four members run,
about one seed in 5 000 to 10 000 under the parallel executor at 15 workers, in every release since
0.1.0. Of the 20 000-seed chunks on main 970df1ce, each stopping at its first failing seed: with
the flag off 5 of 5 failed, under `--level0` 12 of 17, under `--level0=broad` 1 of 5, under
`--level0` at 4 workers 1 of 5 and at 2 workers none of 5; the reference executor passed 20 000
seeds. A failing seed passes when it runs alone: the workers' interleaving decides, not the seed.

**The interleaving**, from a copy of the test that prints the checkpoint trace when a count is
off: member *i*'s `#leaseReturned`, member *i* + 1's `#callbackStarted`, the owner's
`#childEstablished` for *i*, then member *i* + 1's `#leaseGranted`, `#childCompleted` and
`#childInvalidated`, and member *i* + 1 once more from `#callbackStarted`; the commit published
1234. `establish_member` merges the contribution into D and returns the member's grants, then
`Ledger::establish_position` opens the window — under a window of 0 the next position alone —, and
only then sets the slot established and stores the frontier; `establish_by_member` keeps the same
order. A driver that claimed position *i* + 1 in that gap materialised it, and `start_running` read
the old frontier: the member started as a candidate (C.3), read past D (its own redo, P, the base),
missed position *i*'s write, and its datum failed D.2's item 2 at its turn, so E.1 re-executed it as
the head, which passes `#leaseGranted` again. §4.16.4 and §4.16.5's sixth rule held — position *i*'s
grant was returned and its outcome established before *i* + 1's regrant —, and so did the result,
but H.5's "a sequentially lent member therefore always runs as the head" did not.

**The runtime, not the test.** H.5 with E.1 promises what the test counts: a head is invalidated
only by an external change, and nothing external touches the storage, so no member of the lending
runs twice and `#leaseGranted` passes four times. The test is unchanged. Level 0 plays no part: no
Level 0 issue happens inside the transaction — the trace's `#level0…` passes are the test's own
sends before `#atomicEntered` and after `#atomicCommitted` —, and the flag changes only the
timing; the `level0-trace` recorder (ADR-028 K.2) records under the reference executor only, where
the test never failed, and under the parallel executor records nothing.

**The fix.** `is_head` answers the head under a window of 0 — M6a's serial readiness and every
operation a sequential lending chains (J.2) —: there a position becomes ready only at its
predecessor's successful establishment, after the merge into D and the return of its grants (an
established failure or cancellation derives the operation's cancellation instead, E.4), so a member
that starts is the head whatever the frontier says yet, and a re-execution there is the frontier's
too. The frontier's store was not moved ahead of the ledger's establishment: a member waiting for
its own establishment (`await_establishment`) settles once the frontier passes it, and its
settlement reads the ledger's state of its position. Under a wider window a member that starts in
the same gap still starts as a candidate, which J.2 permits: its turn is signalled after the
frontier's store, and its validation decides; it may cost a re-execution, never a wrong result.
The same holds for a reduction's combining node under a window, made ready when its operands are
established (K.4): the gap remains there, a matter of speed only, never of correctness. The unit
test `under_a_window_of_0_a_member_made_ready_starts_as_the_head_before_the_frontier_moves` builds
the gap — position 0 established in the ledger, the frontier not yet stored — and failed before the
fix (`Candidate`); under a window of 1 it checks that the same gap still starts a candidate.

**After the fix**, on the release machine, the chunks that had failed on main passed: seeds 100 001
to 300 000 under `--level0` at 15 workers (8 of 10 chunks had failed), and 400 001 to 500 000 with
the flag off (5 of 5), under `--level0=broad` (1 of 5) and under `--level0` at 4 workers (1 of 5);
seeds 100 001 to 300 000 passed too with the flag off and under `--level0=broad`, 900 000 seeds in
all. The class's nine tests passed 20 000 seeds under `--level0`, and the image suite passed under
both executors (1859 tests, 1729 passed, 130 skipped: the fault-injection build's and the Level 0
flag's).

## Amendment (slice WS-K54: a layer's merge drops its enclosing label's entries, 2026-12-01)

B.2's merge kept the whole undo segment of the merged layer "for the enclosing layer's" discard,
the entries for objects the enclosing label itself allocated among them. Those entries restore
nothing anyone can see — the enclosing label's discard takes the objects away, and its own stores
into them are never logged (`log_owned`, "Ownership inside layers") —, but they made a rollback
write into such an object after it changed: an attempt that allocates a String, has a layer write
its bytes, completes it after the merge and then fails restored the bytes of a completed value,
which debug builds refuse (`SharedHeap::set_byte`; since slice WS-K54 for every completed value,
before for one of the ASCII kind), the panic's message allocating inside the rollback's
`NoAllocZone` and so aborting the process. Release builds were unaffected: the String lay in the
discarded chunks. Since slice WS-K54 the merge, after the relabel, keeps from the layer's mark on
only the entries whose object the new innermost label does not hold (`UndoLog::retain_from` with
`Labels::owns_innermost`), in their order, and clears the filter, as a discard's truncation does.
The segment is then what the enclosing label's own stores would have logged, and by induction no
segment holds an entry for its own label's objects. The entries for older objects stay, for the
enclosing label's discard; nothing else moves (ADR-021's notes of slice WS-K54).

## Amendment (slice WS-J3a: a label's open chunk kept across its detach, 2026-12-05)

ADR-019 B.8 as slice WS-J3a amends it reaches every label A.5 names: a layer's, a member's, a report
label's and a Level 0 attempt's label, detached at a run's end, continues in the chunk it left when
the same worker attaches it again before a collection. A worker keeps the frames of the four live
labels it detached last — an attempt and up to three open layers, or four attempts taking turns —
and a label committed or discarded gives its frame up: at the commit or the discard on the worker
that kept it, or at that worker's next detach when it finished on another. Short attempts committed
or discarded between two runs of a long one thus take no frame from it; a fifth live label detached
on the worker between them does, pushing out the oldest, whose label then opens a fresh chunk at its
next attach as every attach did before the slice. A label opens a fresh first chunk —
`NESTED_CHUNK_WORDS`, `MEMBER_CHUNK_WORDS`, `LEVEL0_CHUNK_WORDS` — on another worker, after a
collection or once its frame fell out; the doubling goes on across the runs. A.5's other parts stand:
the chunk lists, the relabel stamp, the first sizes and the one-worker assertion, on which the kept
frame's soundness rests — a label open on one worker at a time, the frame kept only by the worker
that detached it, the chunk read again under the table's lock before it is resumed, so that a
relabel or a discard in between, which takes the label's chunks away, is never resumed into. A
relabel into a label leaves the label's own chunk where it was. WS-F4.3's note above, "an attach
opens a new chunk", holds since slice WS-J3a only where the label's frame was not kept; a candidate
resumed on the worker that ran it last continues its chunk, and its positions arrive in order more
often, which the merge (`merge_sorted_run`) handles as before. The ownership test's hint (ADR-019
C.2 as amended) reads the record's ranges and each layer's alike, so B.2's two predicates and C.6's
fold keep their answers; `Labels` asks them as before.

**The lists' order is load-bearing since slice WS-J3a.** The test halves a record's ranges, which
`Heap::attempt_chunk_ranges` answers in the label's list's order: every list must stay sorted by
position, which is address order (the table sorted by start), or the test misses an object of the
attempt. A push appends the highest position, a relabel merges the child's run into the parent's
list (`merge_sorted_run`, WS-F4.3), and a collection or an image's load rebuilds the lists in
position order from a table sorted by start (`ChunkTable::replace`). Debug builds check the order
where a relabel merges, where `replace` takes a table, where the heap answers a label's ranges and
where a record reads them (`ChunkRanges::refresh`); a later change to the relabel, the rebuild or
the table that breaks it fails `cargo test`. WS-F4.3's note above, that nothing at run time relies
on the order, held until this slice.

## Implementation notes of slice WS-J5b (Q.2's bodies sized by duration, 2026-12-06)

The administrator's decision D171: Q.2's "100 µs" bodies inside one transaction (window 16, 15
workers, at least 7×) were L = 500 iterations, which the first hold on 0.8's candidate read at 50.2
µs without the JIT and 5.0 µs with it (0.7.0: 87.8 µs), so that Q.2 read 7.28× and 2.00× against
0.7.0's 9.05× with nothing regressed. `family_costs` now sizes the bodies by duration in the arm
being read (L near 1 000 without the JIT, 10 000 with it, on the release machine; ADR-018's notes
of the slice), the `conflict` section's 10 µs bodies with them, and `tools/baseline_check.py` fails
a recorded Q.2 from 0.8 on whose body lies outside 100 µs ± 10 %. Q.2's number, 7×, is unchanged.

## Amendment (slice WS-K71: a member's read set bounds distinct reads, 2026-12-08)

F.6 bounds a member's read set at `RETAINED_READS` (2^20) entries, meant as distinct reads — the
witness R_est and the fold must carry. ADR-019 D.3's read set deduplicated through a 64-way
direct-mapped filter alone, so two locations of one way re-read in turn took an entry at every read
(WS-K70's finding F1): `#(1) parallelCollect: [ :x | 1 to: 600000 do: [ :k | s := s + (ref at: 1)
+ (ref at: 65) ] ]` inside `Transaction atomic:` over a 65-cell `SharedStorage` ended with a
`CollectionFailure` of `#applicationExhaustion`, cells 1 and 2 answering `#(0)`. Since slice WS-K71
the member's read set holds each `(orec, version)` once, as R_est does (ADR-019's amendment of the
slice): the bound counts distinct reads, a member re-reading two cells of one way 2^20 + 10 times
keeps two entries, and its extensions (C.4) validate O(locations). The fold (C.6) records R_est
after the thawed R_P through the same exact deduplication, so a location the parent and a member
both read keeps one entry in the parent's set; the thaw marks the set's index stale, rebuilt at its
next miss. A witness log's datum and verdict filters (D.3) stay direct-mapped: a duplicate there
counts against `WITNESS_ENTRIES` (2^16), and a candidate whose log fills early stops and re-executes
as the head at its turn (F.6's first bullet) — speculation lost, never a failure —, a head's
unrecorded verdicts holding by construction; that is listed for later (`docs/maintain/roadmap.md`'s
smaller items), not changed.

## Implementation notes (0.8.1's release gate: the invalidation's checkpoint before the wake, 2026-12-09)

E.1's invalidation (`families.rs`, `invalidate`) handed the drained record back to the member's
slot, woke the member to re-execute as the head and then let the owner reach `#childInvalidated`.
Under the parallel executor the woken member could re-execute on another worker and pass its own
checkpoints and notes before the owner's checkpoint: F-34.3-058's witness
(`ConformanceWitnessTest >> testAContradictedSummaryReexecutesTheCandidate`, which asserts
`#childInvalidated` before the member's re-read) failed in 1 of 15 soaks over seeds 1..1000 on
0.8.0's tree, and in 14 of 20 on the 0.8.1 candidate's, where WS-L1c's library had widened the
window (the release gate's stage-6 soak at seed 205). The owner now reaches the checkpoint first
and the member is woken after it; a checkpoint a script holds parks the owner as before, with the
member woken all the same. 0 of 20 soaks failed with the change; the suite under both executors,
both Level 0 forms and the JIT off, and the family tests' soak over seeds 1..1000, pass. The
establishments' wakes (`establish_exhaustion`, the turn's) keep their order: no test asserts an
order between a member's continuation and `#childEstablished`.

## Amendment: no lease returned inside a transaction (Foundation 0.10.0; slice leases, 2026-12-24)

§4.16.1 now reads: "An explicit return executed while the borrower has an open transaction scope
signals `TransactionEffectError` before effect. ... The rule holds for every lease, ordinary or
transaction-local, borrow or allocation (§4.21.9). It holds whether or not the transaction has accessed
the footprint, and for a lease that has already been returned." That withdraws D35's answer to
question 9, the deferred return.

**H.7, O.** `leaseReturn` has its category's class again, `Forbidden`, and no attempt function: the
effect gate refuses it at the send (ADR-019 H.1), before the primitive looks at the handle. So the
refusal precedes every other one — another process's lease, a lease in use (ADR-018 B.6 as amended) and
a returned one, whose return outside a transaction stays a no-op. `refuse_effect` names in its message
what does return the lease: the holder outside the transaction, or its child's settlement. The
registry's counts are 98 forbidden and 165 transactional rows of 313 (`mt-tx`).

**A.2, B.2, D.4, E.1, I.6.** Removed with it: `Attempt.deferred_returns` and `LayerMarks.deferred`,
their undoing at a layer's discard, their condition for a member's own establishment, the undo-logged
write of the handle and the verdict entered in the witness. A member's leases stay in its context from
its materialisation to its establishment, where the owner returns them, and a re-execution is given the
same ones again; nothing a member does changes them.

**Tests.** F-34.3-237 to F-34.3-239, `ConformanceLeaseReturnTest`: the refusal of an ordinary lease, a
returned one and a member's. The last takes over the test of the deferred return's completion, turned
round; the two of its undoing are turned round in `TransactionLocalGrantTest`, for a re-execution and
for a nested layer. The first replaces two tests that asserted one thing
(`TransactionTest >> testALeaseIsNotReturnedInsideATransaction`, `TransactionLocalGrantTest >>
testAnOrdinaryLeaseIsNotReturnedInsideATransaction`).

## Amendment: a closed child's failure keeps the failures below it (Foundation 0.10.0; slice values, 2026-12-24)

F-34.3-383 asks that the outer aggregate's entry for a child be "the reconstruction of the nested
aggregate, with the grandchild's failure among its entries within the declared limits" (§19.11.9,
§27.6.6). The entry was the description of a `CollectionFailure` with no causes, and nothing in it
said that a failure was missing. The same was true of the description at a layer's boundary and at the
transaction's own.

**F.2, ADR-019 L.3.** An abort boundary's export sets `Limits::children`, as a settlement's does: the
descriptions that a structured failure retains follow its own causes in `CAUSES`
(`mt_facilities`' module `children`). They cannot be referred to as they are. They lie in the member's
label, into which the grandchildren's report labels were relabelled, and the discard takes them.
So one that the recipient may not have with all that it holds is **made again** with the export's
placement: its fields go through the encoder by the kinds its schema declares, its values are copied
out of the label, its references are judged for the new recipient, and its causes follow in the same
way. A description that the discard does not take, and which holds nothing the recipient may not have,
is referred to.

- **The limits** (§19.8, §27.6.6). All descriptions an export makes again are one payload:
  `payload_nodes` and `payload_bytes` count each distinct value once in all of them, and
  `Limits::child_failures` (1024) bounds their number. They are made level by level in the aggregate's
  order, so that the earliest entries of the nearest levels remain. The description whose causes were
  cut is truncated; a field that does not fit is left out of its description, which is then truncated,
  omitted and descriptive.
- **An aggregate that is itself incomplete** — more failures than it retains, or one of which only a
  minimal record is left — makes its description truncated, in a process's outcome too (§27.6.6: it
  "must not claim that retained entries are the complete failure set").
- **An outcome judges what it takes over.** A closed child's description may keep a reference to an
  object of the process that runs the transaction (§19.4). The outcome of that process is read by
  others, so the description is made again there without it (§9.4).

No layout changes, and a member's establishment allocates nothing more: the work is the failing
member's, under its report label. A chain of failures through *n* levels is made again at each of
them.

**Tests.** F-34.3-383, `ConformanceNestedChildrenTest >>
testAnEscapingGrandchildFailureDiscardsItsMember`; `ChildFailureExportTest`'s nested failures: three
levels at a member's, a layer's and the outer boundary, the one payload, the incomplete aggregate,
the reference in an outcome.

## Amendment (whom a regrant waits for, 2026-12-24)

I.5 let a sequential regrant wait for every ordinary waiter registered over the footprint, and called
that safe because "an ordinary waiter waits for nothing the holder's transaction holds". That was
wrong. The footprint may be lent within a grant of the same transaction: a member that was lent a
storage lends it on in input order. An execution outside the transaction that waits for the storage
then waits for the enclosing grant too, which returns only when the last member has ended. The second
member waited for the stranger, and the stranger for the second member's operation. I.5's other
sentence, that the waits therefore "form no cycle", fell with it.

**The rule.** A regrant waits for an ordinary waiter only if no live transaction-local grant keeps
that one waiting, whoever's grant it is (`AuthorityTables::pending_regrant`, `is_held_up`). A queued
access to a storage is judged by every grant over the storage, for what its own process holds
(ADR-019's amendment on the waiting accesses' turn). Every other waiter waits for the return of one
grant, and that one decides. Its registration for that return goes with the wait, however the wait
ends (`release_pending_of`): one that a cancelled wait left behind would speak for the next wait of
the same process, in a cleanup block. It goes before the unwinding begins
(`Interpreter::withdraw_wait`), and so does everything else that a cancelled wait leaves behind: an
`ensure:` argument that is no block is sent `value` in the step that delivers the cancellation, and a
primitive behind that may wait anew. Taken back after that, the new registration would go with the
old one, and nothing would wake the process again. A transaction that is cancelled at a wait inside
its attempt so gives its place up a little before its rollback returns its grants. That costs it its
precedence over younger transactions and nothing else, for it ends without a commit. A waiter that was
woken and has not looked again yet counts as able to go on.

The rule rests on one invariant: *a member that waits at a regrant waits only for somebody who needs
nothing that a live transaction-local grant withholds, so no circle can pass through a regrant.*

**Why the own family's grants are not enough.** Judged by them alone, the regrant would still wait for
a stranger that another transaction keeps waiting. Two transactions each lend one object for a whole
operation and a second one in input order, and two strangers each need, in one operation, the second
object of one transaction and the first of the other: two builders, each writing the buffer of the
other's transaction. Both strangers wait for the first members' grants. These return, and each
stranger looks again, finds its builder free and waits for the other transaction's buffer. Then the
first transaction's second member would wait for its stranger, that one for the second transaction,
whose second member would wait for the other stranger, and that one for the first transaction. With one
stranger there is no such circle: the second transaction does not wait for the one that it keeps
waiting itself. A program that does this never ends in 0.9.2.

**What is given up.** A waiter that is kept waiting elsewhere is passed by for the rest of this one
lending. It is not "continuously eligible" then (§4.16.6, "Progress"). Its registration stays:

- the next regrant of the same lending waits for it as soon as the last grant that kept it waiting has
  returned;
- it holds back every new establishment over the footprint as before (`pending_conflict`), also one of
  the transaction that passed it by, whether or not a grant keeps it waiting. Whoever is held back
  waits at its retry point, with all its transaction-local grants returned.

So a transaction that lends the footprint again and again passes it by during the lending in which it
is kept waiting, and in no later one.

**The two kinds of registration differ,** because the answers do. For an ordinary waiter the member
waits and its transaction keeps its grants, so it matters what the waiter still needs. For an older
transaction at its retry point the regrant dooms the holder's transaction, which returns every
transaction-local grant before it waits, the enclosing ones too. Whatever the older one still waits
for, the doomed one holds none of it back. Passing an older transaction by because a grant keeps it
waiting would let younger ones go on over it, against the age order that ends symmetric doom. A
younger transaction's registration is ignored, as before.

**Why no circle closes** (§4.16.6, "Progress"), by what each execution holds and waits for:

- *A member at a regrant* keeps its transaction's grants. It waits for ordinary waiters that no
  transaction-local grant keeps waiting. Such a one needs its turn at most, behind accesses in the
  same state. It performs, or fails for an independent reason, and its registration goes. It cannot
  come under another grant over the footprint meanwhile: its registration refuses every
  establishment, and a regrant waits for it too. If its access needs a second object and meets a grant
  over that one, it wakes the member as it registers for that grant's return, and the member asks
  again.
- *Every other member or owner of an attempt that runs* waits for its own transaction alone, for
  members and joins. One that would wait for somebody else dooms the transaction (E.3, I.4).
- *A transaction that is being discarded* still holds its grants. Its owner waits for its own members,
  which stop: a member that waits, at a regrant as elsewhere, is woken for it, and none of them runs a
  cleanup or waits for anybody outside. Then the grants return.
- *A transaction at its retry point* holds no transaction-local grant. It may keep a registration with
  its age, which holds back younger transactions alone. It waits for a grant's return, whose holder is
  one of the attempts above; or for a count, that is for ordinary waiters and for older transactions;
  or for ordinary grants, and then it is registered nowhere (ADR-019's amendment on the waiting
  accesses' turn).
- *An ordinary waiter* holds no transaction-local grant and waits for the return of some. When it waits
  on for an ordinary one it is registered no longer.

So a chain of waits goes from transactions at their retry points, each to an older one, to an attempt
that runs, directly or through an ordinary waiter; and from there, at a regrant, to a waiter that waits
for no transaction. It ends there.

**The moments.** The verdict that no live grant keeps a waiter waiting is read under the tables' write
lock twice, and what follows from it happens under the same hold of the lock:

- *The wait* (`register_regrant_wait`): the rule is asked, and if the answer is to wait, the member is
  entered among the count's waiters. A release, and a waiter that waits on, take the same lock and
  take the count's waiters out to wake them (`release_count`, `take_waiters_behind`). A wake that
  reaches the member on its way to its park is remembered by the scheduler.
- *The grant* (`install_regrant`): the plan is validated with the same rule in place of
  `pending_conflict`, and the grant is entered. Before, the installation asked `pending_conflict`,
  which every ordinary registration refuses.

An earlier look under the read lock only decides whether the world has to be stopped for the
installation. If in between a waiter has registered that can go on, or the last grant that kept one
waiting has returned, the installation is refused and the member asks from the start. If the waiter
has gone, the member is granted the footprint without waiting for it.

What happens after the installation changes nothing for it. A waiter that becomes able to go on then
is suspended by the new grant, or waits for its return, and the next regrant or establishment meets
its registration.

*Tests.* `SequentialRegrantTest` in `Kernel-Tests`: a stranger under an enclosing grant, exclusive or
read-only, with `at:put:`, `awaitAt:put:`, an access to a shared region's object and one that needs two
objects, in a nested transaction, cancelled; one that can go on, cancelled too, with the transaction
cancelled or run again, or waiting again in the cleanup of a cancelled wait; members that write
beside a stranger that writes; an older and a younger transaction at the retry point; the two transactions
above with none, one and two strangers; a stranger that was passed by and goes before the next member,
the next transaction and the next lending of the transaction, which runs again if it meets the
registration. In `mt-authority`,
`a_regrant_waits_only_for_a_waiter_that_no_local_grant_keeps_waiting`,
`a_wait_that_has_ended_keeps_nobody_waiting` and
`a_regrant_judges_a_queued_access_by_every_grant_over_its_storage`. `CleanupCancellationTest` has
the cleanups that are no block and wait for the grant that the cancelled wait was for.

**When a registration ends.** The rule above is worth as much as the registrations it reads. An
ordinary waiter's ends with the verdict of its access, performed or refused for an independent reason,
or with the process or its wait: a cancellation that is delivered, a fatal end. *A grant that returned
meanwhile is no verdict.*

That moment exists because a waiter may be woken while the grant it waits for still stands, by a
further request to cancel it, say, or by a wake that the scheduler remembered for its next park. It
issues its access again, meets the grant, and then registers for the return under the tables' write
lock. If the grant returned in between, there is nothing to register for, and the access is issued
once more. `after_reissue` took that for a verdict and released the registration, in 0.9.2 too. The
next regrant saw no waiter and passed one by that could go on; it waited for another member, or for
the next lending. Nothing was lost but its place.

- A primitive parks without a queue and wakes itself (`park_on_local_grant`). It now says that its
  operation is to be issued again (`pending_renewed`), as one that registers anew does.
- An instruction leaves its `pc` where it is. `step_re_execute` reads that as "no verdict", whatever
  the reason, a refill of the authority cache among them, and puts the `ReExecute` frame back. So the
  next step takes the safepoint and executes the instruction again, as often as it takes. Before, it
  was executed at most twice. The instruction's own frame has to be on top: one that was refused has
  the signal's frames above it, and that is a verdict, whatever the handler answers. Each time
  took a refill, which the next one hits, or a grant that returned in that same moment. A new grant is
  given over the footprint only while another one keeps the process waiting (the rule above), so their
  number has no fixed bound while such lendings go on. The process parks as soon as a grant still
  stands when it registers.

In between the process waits for nothing and is registered. A regrant that meets the registration
waits for it as for any waiter that was woken and has not looked again. A cancellation at the frame's
safepoint releases it before a cleanup block runs, and a fatal end releases it, too
(`leave_access_waits`). Debug builds assert after every
step that a process which goes on keeps no registration without such a frame or a transaction.

*Tests.* In `mt-interp`, a hook lets the grant return between the look and the registration:
`a_primitives_registration_outlasts_grants_that_returned_too_early`, the same for an instruction,
`a_refused_access_leaves_no_registration_whatever_its_handler_answers`, and
`a_process_that_ends_between_two_issues_of_its_access_leaves_no_registration`. `SequentialRegrantTest`
has a cancelled task that writes in its cleanup block, once and while it is woken again and again.

## Amendment (a candidate's export that meets an earlier position's grant, 2026-12-26)

J.3 lets a candidate wait for its turn before the verdict of a grant that precedes it reaches its evaluation.
The failure export asks for authority too (ADR-011's amendment of this day) and cannot wait: it runs inside a
primitive or at the member's boundary, with a description half made. It gives the candidate's speculation up
instead (`WitnessLog::give_up`, which marks the log as F.6's exhaustion does, and `Encoded::Exhausted`): the
candidate is discarded, waits for its turn (`ChildPhase::Restart`) and runs again as the head, for which no
grant precedes. Before, the encoder took the refusal for its own and described the object as unreadable.

## Amendment (I.3, I.5: a transaction lends a part of a shared storage, 2026-12-26)

A plan admitted inside a transaction lends registered ranges of a shared storage, and unions of them,
as it lends the whole (§4.14.1, §4.16.5, §20.13.2). The marks are those of ADR-018's amendment on the
loans of a part: the cells `Lent(v)`, for an exclusive loan too, whose holder reads and writes through
TL2 as I.3 has it for the whole. They keep their versions, and the return frees them. A verdict is a
cell's, so I.1 holds for each slot: the family's `OwnershipError`, the coordination of an external
execution, and D.3's entry, which names the slot.

**Who holds back whom** (I.5). A registration in a pending count says where its process waits, and it holds
back the transaction-local loans that cover that place, and no others.

- A queued access registers in the count of its storage with its slot. `pending_conflict` and
  `pending_regrant` ask whether the wanted coverage has that slot (`waits_over`), no longer whether the
  storages are the same.
- Whoever waits for the return of one loan registers in the count of that loan's footprint: the storage's
  for a loan of the whole, the range's or the union's otherwise (`Grant::pending_key`), as for a region's.
- A transaction that a count holds back names the footprint it wanted, beside the key
  (`LocalConflict::Pending`, `RetryWait::Pending`). At its retry point it waits only as long as somebody in
  the count waits for one of its slots (`register_pending_wait`, which reads the slots from the
  footprint's record).

With the storage alone as the measure, a transaction that lends slot 1 would wait for an access to slot
2, and for the next one to slot 2 after it, as long as others lend slot 2. That is no deadlock, since it
holds nothing while it waits, but nothing would bound the wait: only a discard brings a transaction nearer to
the token of §16.8.2. The argument against cycles is unchanged. It is about who waits for whom, and
there are fewer such edges now.

A transaction that lends many slots by many requests may meet a waiter of one request after the other, as
with many footprints of a region. Each costs it an attempt, which counts towards the token.

`PENDING_EXTERNAL` still mirrors the count of the storage: its queued accesses, and whoever waits for a loan
of the whole. No access reads it.

*Layout.* `RetryWait::Pending` gains the footprint; no image and no runtime layout changes.

*Tests.* In mt-authority `an_access_holds_back_the_transactions_that_would_lend_its_slot_and_no_others`, and
the random runs of `waiting_order`, which ask after every step for every range whether it is held back. In
`Kernel-Tests`, `SharedStorageLocalLoanTest`: what each member reaches, unions and sequential parts, an
abort and a retry, a part lent on from an ordinary loan, a stranger who waits for its own slot alone, and
what the transaction of a doomed member waits for. F-34.3-428 lends a range besides the whole.
