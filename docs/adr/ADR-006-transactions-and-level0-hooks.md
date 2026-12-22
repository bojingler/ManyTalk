# ADR-006: Transaction design and day-one hooks for transactions and Level 0

Status: Accepted in part (the administrator's approval 2026-10-18 after the acceptance review:
"ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays
Proposed until M5; open questions as recommended"). "Instrumentation follows authority" and "Day-one
hooks" are Accepted and bind stages 1–4; "TL2-hybrid transactional memory", "Closed children",
"Failure export" and "Level 0 staging" stay Proposed until M5's design round (defaults apply).
Evidence from spike `spikes/versioned-cell` recorded below. Since 2026-10-28 (D39) the transaction
design is accepted as ADR-019 (2026-10-21) and ADR-020 (2026-10-23) built it; since 2026-11-02
(D49, D53) "Level 0 staging" is accepted as ADR-022 built it: restricted Level 0 behind
`--level0`, off by default, broader Level 0 M9's; and since 2026-11-09 (D77) as ADR-028 built
broader Level 0 behind `--level0=broad`, off by default, the measured-win sentence read for
stage 8 as ADR-028 L.5's rule (D74, item 2).
Date: 2026-10-17
Spec: §3.3–3.4 (memory model), §4.11.5–4.11.6 (classification, grant classes), §4.16.5–4.16.7
(transaction-local grants), §16–20 (transactions, witnesses, closed children), §21–26 (Level 0),
§27.6 (resources), §29 (GC), §30 (effects), Companion §2, §4.6

## Context

Stages 5–6 (transactions, closed parallel transactions) are part of the first outcome; Level 0
(stages 7–8) is deferred (decision D3). Both must be implementable without rewriting stages 1–4.
Strong isolation requires ordinary accesses to participate (§3.4); the witness model (§16.7) is
the hardest part of the specification, and the spec permits conservative strategies ("retrying
the entire parent transaction is always a permitted conservative recovery strategy", §16.7.11).

## Decision

### Instrumentation follows authority

Conflict detection is needed only where two executions can hold authority at once: shared
regions (`SharedStorage` slots), globals and class-side state (§4.9), and live-shared lexical
cells (§6.8.5). Process-owned storage (its owner, or one exclusive borrower while the owner is
suspended), actor-owned storage (one turn; a transaction cannot outlive its turn), plan-disjoint
borrowed footprints, and tentative or delegated allocations are single-writer for the whole
attempt. Values are immutable, and region kind cannot change mid-attempt because conversion,
transfer and region creation are forbidden inside transactions (§16.6). Runtime state — grants,
cancellation, IDs, ledger — is protocol state, never snapshot data (§16.7.2).

### TL2-hybrid transactional memory

- Shared-domain locations are `VersionedCell { value, orec }`, `orec ∈ { Unlocked(v) |
  TxLocked(attempt) | Granted(lease) }` (SeqCst), with a global clock `GVC`. Entry records
  `rv := GVC`, the base cut of §16.7.2. A shared read requires `Unlocked(v)` with `v ≤ rv`, reads,
  rechecks, and records `(cell, v, datum)`; on `v > rv` it revalidates the read-set and extends
  `rv`, otherwise the attempt retries internally (§16.5). A shared write goes to a redo buffer
  keyed by `(object, index)` hashed on the identity hash (address-free). Commit try-locks the redo
  cells, takes `wv := GVC + 1`, validates the read-set, writes back and releases `Unlocked(wv)`.
- Private writes are in place with an eager undo log `(location, old)` recorded once per
  attempt. Frames and captured cells carry an attempt epoch; a store into anything older than the
  current attempt logs the old value and restamps — which is exactly §17.2's rule for outer
  variables. Dynamic bindings, process-local state and the allocation-domain binding use the same
  `bind` barrier. Allocation uses per-attempt chunks, so "allocated in the aborting scope" is a
  chunk → attempt lookup and discard drops chunks once affected execution has parked (§29).
- Strong isolation and sequential consistency: ordinary shared accesses use the same orec — a
  write CASes the orec to `TxLocked(me)`, stores, and releases with `Unlocked(max(GVC, old) + 1)`
  **without advancing the global clock**; a read loads the orec (SeqCst on arm64 — an Acquire
  load compiles to RCpc `ldapr`, which may pass an earlier `stlr` and breaks the store-buffering
  litmus), waits while `TxLocked`, reads the value, and rechecks the orec. Partial publication is
  never observed (§3.4); every shared access is one linearizable event (§3.3). Because ordinary
  writes do not tick the clock, two TL2 adjustments are mandatory: (i) a transactional read or
  revalidation that meets a version above `GVC` first raises `GVC` to that version by CAS (lazy
  clock, GV5-style) and then extends `rv`; (ii) the classic `wv == rv + 1` "skip read-set
  validation" shortcut is dropped, since untracked ordinary writes make it unsound. The spike
  below shows why: a per-write `fetch_add` on one global clock serialises every shared write
  machine-wide.
- Transaction-local grants set `Granted(lease)` on covered cells. An intra-family non-principal
  access gets `OwnershipError` in its valid transactional execution (§4.15.6; the §20.13 case).
  An external ordinary conflicting access performs a managed wait on the lease's return event (a
  cancellation point; nothing performed), then revalidates fully (§4.16.6); a waiter sets
  `pending_external` on the footprint so re-grant cannot starve it. An external transaction uses
  its own retry (older attempt wins). Transactions never wait on application events (§16.6), so
  the runtime creates no wait cycles.
- Reference mode (`--reference`): one global mutex on every shared-domain access, eager undo
  everywhere, same tests.
  *Amended 2026-10-17 (ADR-011 E.2):* the global mutex is M5a's reference transaction manager; M2's
  reference executor runs the production versioned-cell protocol (one uncontended CAS per shared
  write), so reference mode tests the real protocol from the first `SharedStorage`.*

### Closed children (§20)

Each child is a nested attempt — own undo segment, redo layer, read-set, chunks — sharing the
family `rv`. Read order: own redo → established predecessors' redo → parent redo → base at `rv`.
A child running ahead of unestablished predecessors implicitly executes under the summary
"success, empty delta" (§16.7.5); each base-sourced read is tagged with the highest established
position at read time. A parent-local acceptor loop establishes outcomes in logical order (§12.5
for reductions): validate each base/parent-sourced read of a cell written by an accepted
predecessor against the identical datum (reference identity, not `=`); reads served by the
child's own redo are not compared (§16.7.9). Invalid → discard and re-execute with the same
`Process` (Companion §2.3; §20.11.3) — recovery, not failure. Valid → settle, return grants of
failed/cancelled children; on success splice undo and merge redo; on failure encode before
discarding and reconstruct in the parent domain; mark Established; only then raise derived
sibling cancellation (§16.7.12). The minimum witness is `W_i = { reads (layer, cell, version,
datum) over shared and predecessor layers; code-modification epoch; authority-plan epoch;
exported record or validated result }`; private inputs are deterministic under ownership and
effects are forbidden, so no branch or dispatch log is needed. Invalidation of an established
outcome by an external write retries the whole outer attempt (§16.7.11).

### Failure export (§18–19, §27.6)

Intercept handler search at the `AbortBoundary` frame → tentative in-scope unwinding → settle
children and stop candidates → encode through the immutable schema descriptor with raw slot reads,
admitting an identity reference only if it lies outside the discarded chunks and is valid for the
receiving boundary → rollback → receiving continuation → reconstruct fresh with completion
validation → outside handler selection. Resumption → `TransactionBoundaryError`. Each process
reserves one receiving-domain `TransactionFailure` per outstanding boundary at entry (entry fails
before effect otherwise); `MinimalFailure` lives in every checkpoint and ledger record.

*Amended 2026-10-18 (ADR-016):* a field declared `#projection` is encoded at the encode step into
a fresh `ProjectedDescription` by raw slot reads, and those reads belong to the failing attempt's
witness; a reference-free completed value allocated in the aborted attempt is copied out without
reference validation. An enabled describer (ADR-016 §4, off by default) runs inside the aborting
attempt at the interception, before tentative unwinding: its writes are discarded by rollback,
its reads join the witness, and only its result leaves, copied out by the encoder.

### Level 0 staging

Restricted Level 0 (stage 7) is speculative pure prefetch: a send whose checked effect summary is
pure or immutable-read (§30.1) with resolved operands may run on a helper; its result is a
deferred reference (§25); the continuation waits at first observation (§22.4); failed speculation
is dropped and re-executed inline, which is legal because pure re-execution adds no observations
(§23.7.3). Broader Level 0 (stage 8) adds tracking of private storage, continuation checkpoints
with the irrevocable prefix (§23.7), conditional views (§24) and non-displaceable fallback (§26).
Both ship only with a measured §34.4 win.

### Day-one hooks (stages 1–4 must ship these)

1. One access barrier per logical location dispatching on region kind; shared locations are
   `VersionedCell`s from the first `SharedStorage` (M2); ordinary writes lock the orec and
   release with `Unlocked(max(GVC, old) + 1)` without ticking the clock, exactly as they will
   once transactions exist; reflection uses the same barrier; no raw fast paths. Frequently
   written class-side state is padded onto its own 128-byte line.
   *Amended 2026-10-17 (ADR-011 E.1–E.3):* shared-storage cells are reached through the `shared*`
   primitives alone (`mt_authority::shared::read_cell`/`write_cell` over the
   `shared_storage_object` layout); region-0 ordinary slots are single-word atomic with
   boundary-validated writes; `GVC` is a `static AtomicU64` in `mt_authority::shared` from M2,
   never advanced before M5.*
2. Header reserves: address-independent identity hash at allocation; lazy numeric ID behind a
   reservation primitive (§2.5); subdivision tag; reserved attempt/barrier bits; one oop tag for
   deferred references.
3. Explicit logical frames with epoch stamps, markable `AbortBoundary` frames, truncation, a
   non-resumable control transfer distinct from exceptions, handler search interceptable before
   predicates, safepoints at sends and backward branches.
4. Store hooks for captured cells, outer temporaries, dynamic bindings, process-local state and
   the allocation-domain binding (no-ops until M5a).
5. Admission ledger with pre-reserved records; external and derived cancellation kept apart;
   `Process.txn` and `ChildRecord` fields real from M1.
6. Grant table with `grant_class ∈ { Ordinary, TransactionLocal(attempt) }`, `Granted` orecs,
   lease wait queues as managed waits.
7. Trusted encoder, schema descriptors and `MinimalFailure` built for futures and actors in M2.
   *Amended 2026-10-17 (ADR-011 F.1–F.2):* the encoder lives in `mt-facilities::failure` (`encode`/
   `reconstruct`; movable to an `mt-failure` crate between `mt-authority` and `mt-facilities` if
   M5 prefers), `MinimalFailure` in `mt-ledger`, and the description is the `failure_description`
   layout of `mt_core::layout`.*
8. Code-modification epoch (§28.3) recorded by method caches and attempts.
9. Effect category on every primitive (§30.1); `TransactionEffectError` before effect; clocks and
   entropy classified as external effects (§30.4).
10. No primitive exposes addresses or worker identity.
11. Per-attempt allocation chunks in `mt-heap`; logs, witnesses and checkpoints registered as GC
    roots.
12. Scheduler schedule-injection hook (`Checkpoint reach:`) so tests can force orders such as
    §20.11's C1-before-C0.
    *Amended 2026-10-17 (ADR-011 A.1):* the semantics of `Checkpoint reach:` are arrive-and-hold: the
    arrival is recorded at once, the process holds (a managed wait and cancellation point) while
    a declared predecessor is pending, an undeclared name is unconstrained, and `Checkpoint
    await:` waits for a name without arriving.*

## Amendment (ADR-014, 2026-10-17)

Sealed class-side and global bindings (ADR-014) are immutable after the boot phase or their class's
definition: they need no versioned cell and no read-set tracking. Decision 8 (globals and
class-side state fully transactional, no carve-outs) applies to `var` class variables; rebinding a
sealed binding is code modification, which §28.3 forbids inside transactions.

## Amendment (ADR-015, 2026-10-17)

Instrumentation follows authority (§1 of this record) is the memory-model rule of ADR-015: owned
and immutable data are accessed plainly, shared cells sequentially consistently. Attempts (M5,
M8–M9) switch a process's store and read handlers on entry and exit, so the day-one epoch hook
never becomes a per-access test of ordinary execution.

## Amendment (ADR-018, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) delivers hook 6 and reuses hook 3. **Hook 6**: grant
classes with `TransactionLocal(attempt)` declared and unused before M5 (`mt_ledger::GrantClass`,
built in slice M4.0), the `Granted` orec used by exclusive shared-storage grants, which restore
`Unlocked(saved_version + 1)` at return so versions only grow and TL2 validation sees the change,
and lease wait queues as managed waits (`WaitReason::Lease`, declared in M4.0; B.2, B.5, B.6).
**Hook 3**: handler search stops at a task scope's boundary (`Marker::ScopeBoundary`, declared in
M4.0; E.6) as it will at an abort boundary; M5's abort boundary reuses the mechanism.

## Consequences

- Shared-storage and global accesses pay an orec check even outside transactions; the budget is
  set by the `versioned-cell` spike.
- Stage 5 can ship in two halves (reference TM, then production TM) against one test suite.
- Whole-outer-attempt retry trades throughput under contention for a witness model that is
  implementable in the first outcome.

## Evidence

`spikes/versioned-cell` (2026-10-17, Apple M4 Max 12P+4E, rustc 1.99.1, release, median of 7,
three full runs; `RESULTS.md` there has all tables, the objdump of the hot paths and the threats
to validity). Single-threaded, L1-resident, 1 024 cells:

| Access | plain `u64` | relaxed atomic | versioned cell |
|---|---|---|---|
| read (ns/op) | 0.35 | 0.34 | 0.76 (+0.42 ns ≈ 2 cycles; the recheck is free) |
| dependent-read latency (ns) | 0.89 | 0.99 | 1.34 (equal to merely making the slot 16 bytes) |
| write (ns/op) | 0.33 | 0.33 | 1.74 with clock tick, 1.38 without |

Multi-threaded: versioned reads scale linearly (1 M cells: 468 → 3 033 Mops/s from 1 to 16
threads, 2.5× a same-footprint 16-byte baseline because acquire loads throttle memory-level
parallelism; 64 hot cells: 1 313 → 17 931 Mops/s). Versioned **writes with a clock tick collapse
with zero data conflicts**: 1 M distinct cells go from 2.8 ns at 1 thread to 20 ns at 2, 62 ns at
4, 325 ns at 8 and 961 ns at 16 — the only shared line is the clock. Without the tick: 3.2 ns and
perfect scaling to 4 threads, ≈ 60 ns at 8–16 when the line last lived in another core cluster.
Transactions (8 reads, read-modify-write of 4, commit): 26 ns per commit single-threaded with 0 %
aborts, but the clock increment caps the machine at ≈ 14–28 M commits/s in aggregate. Global
binding pattern (16 readers of 1 000 cells, one write per 10 000 reads): 1.7 ns per read per
thread, stable. Lease wake-up after `Granted` release: median 84–125 ns, p99 0.2–2.9 µs.

Sanity: strong isolation **passes** (8 transactional writers keeping `x + y = 0`, 8 ordinary
readers, 0 torn pairs in 189 M consistent pairs over 570 k commits; a negative control bypassing
the orec produced millions of torn pairs). Store-buffering litmus **passes** for versioned cells
with and without the clock tick (the relaxed baseline shows 39–50 % reordered rounds). The
128-bit single-load variant (`ldaxp`) is 2–2.6× slower and `AtomicU128` is unstable: rejected.

Budget adopted: shared read ≤ 1 ns single-threaded and ≤ 2 ns per thread with 16 readers;
shared write without tick ≤ 2 ns in-cluster; 8r/4w transaction ≤ 50 ns single-threaded;
10–30 M commits/s machine-wide until the commit clock changes; lease wake-up < 1 µs median.

## Acceptance in part (2026-10-18)

Accepted and binding for stages 1–4: "Instrumentation follows authority", which is also ADR-015's
memory-model rule, and the twelve day-one hooks. The TL2-hybrid transactional memory, closed
children, the transactional failure export and Level 0 staging stay Proposed until M5's design
round (closed children are M6, Level 0 is M8), because none of it has run yet.

The hooks as built on 2026-10-18:

- **In the code:** the barrier and the orecs of shared-storage cells (1), the header reserves (2),
  frames with epoch stamps and the `AbortBoundary` marker (3), the store hook as a no-op (4), the
  admission ledger with pre-reserved records (5), the trusted encoder and `MinimalFailure` (7),
  the code-modification epoch (8), effect categories on every primitive (9), no primitive that
  exposes an address or a worker identity (10), per-attempt allocation chunks (11) and
  `Checkpoint reach:` (12).
- **To come:** grant classes, `Granted` orecs and lease wait queues (6) with M4's grants; the
  orecs of region 0 and the padding of frequently written class-side state (part of 1), and
  handler interception at the abort boundary (part of 3), with M5.

## Note (2026-10-19): the rule is now the specification's

"Instrumentation follows authority" (above) is the Foundation's own design since the revision of
2026-10-19 (§3.4.1, roadmap D29): the classes of storage and the protocol each requires, the class
fixed per attempt, lent storage keeping its class within closed-child families, "should not"
instrument owner-only storage beyond rollback coverage, Level 0 excluded. M5's design round builds
against it; the matrix row R-3.4.1-01 (stage 5) is checked in the Rust harness: an owner-only
access inside an attempt records rollback state and no read-set or conflict entry, a shared access
both.

## Note (2026-10-19): specification revisions for M5's and M6's design rounds

The Foundation revisions of 2026-10-19 add baseline facilities whose design rounds are M5's
and M6's; this record's transaction design takes them up when it is completed:

- **Suspended and waiting shared-storage access** (§4.11.3, §4.11.4, §4.14.2, §4.15.6, §31;
  roadmap D23, F-34.3-215 to F-34.3-218, stage 5): `AccessSuspended` for an access an ordinary
  grant suspends, and `awaitAt:` / `awaitAt:put:`, which wait on the suspending grants with the
  wait queue, wake-up and revalidation that §4.16.6's transparent suspension of external
  operations needs — one mechanism for both.
- **Synchronous closed child transactions** (§18.1, §20.1, §20.14; roadmap D24, F-34.3-219 to
  F-34.3-223, stage 6): `atomicNested:`, a closed child of the enclosing attempt in the invoking
  process, built with M6a's serial children — a nested undo segment and redo layer merged on
  success and discarded on an escaping exception, whose failure crosses the child's abort
  boundary as §18.2 exports it. Flattened `atomic:` (§18.1) is unchanged.
- **Shared regions of ordinary objects** (§4.5, §4.9.2, §4.14.5; roadmap D25, F-34.3-224 to
  F-34.3-228, stage 5): every slot of an object allocated in a shared region is a shared
  location — the versioned-cell protocol of hook 1, now for ordinary pointer objects as well as
  `SharedStorage` cells —, a store is boundary-validated before it changes the slot, creating a
  shared region is forbidden in a transaction and allocating into one is tentative (§17, §29).
  The orec layout for such objects (a word per slot or per object) is M5's design question.

## Note (2026-10-20): ADR-019 proposes how to complete the transaction design

M5's design round, ADR-019 (Proposed, revised the same day after an independent review; nothing
in it is decided by the administrator yet, and its defaults apply until the administrator decides),
proposes how to complete this record's Proposed sections "TL2-hybrid transactional memory" and
"Failure export". It proposes answers to open questions 1 and 4 below — wait on the grant, with
`pending_external` blocking re-grants (ADR-019 F.3), and one clock ticking at writing commits
until M5's measurement decides (D.8) —; it notes that question 2 is M6's, M5 having no closed
children and so no recovery but the whole attempt's retry (B.6), and that question 3 is answered by
the specification, whose §3.4.1 and §4.9.1 make mutable global and class-side bindings shared
storage with conflict detection and validation (D.7). It proposes changes in four places, each
open to the administrator: every shared location but a `SharedStorage` cell takes its orec from a
striped table keyed by identity hash instead of a word of its own, subject to a measurement before
M5's first slice (ADR-019 D.1, its open question 7); a read-version extension samples the clock
before it revalidates (D.3); a commit releases `Unlocked(max(wv, v + 1))` (D.5); and one TM runs in
both executors instead of a global-mutex reference TM (E, its open question 3). Hook 4 would become
the mode-specialised dispatch of ADR-015 §4 (ADR-019 C.1); hook 1's padding of class-side state
follows only if the measurement shows false sharing; the reserved failure replaces a
`MinimalFailure` in every checkpoint (L.7); the read-set datum waits for M6's witnesses. "Closed
children" stays M6's and "Level 0 staging" M8's.

## Amendment (ADR-019: the completion of this design, 2026-10-20)

The administrator decided ADR-019's questions on 2026-10-20 (roadmap D32, D33), so its proposals for
this record stand as amendments, to be built by M5's streams:

- **Hook 3's remainder**, the abort boundary's interception, is §18.1's rule as revised: an
  exception that no handler inside the transaction accepts crosses the boundary, but a `Warning`
  or `Notification` stays inside unless a handler there forwards it (ADR-019 L.1).
- **"TL2-hybrid transactional memory"** is completed by ADR-019 D: a read-version extension that
  samples the clock before it revalidates (D.3), a commit releasing `Unlocked(max(wv, v + 1))`
  (D.5), stripes for every shared location but `SharedStorage` cells and `var` bindings — whose
  inline orec WS-T2.0's measurement chose (D.1) —, and a lock-free read-only commit. **"Failure
  export"** is completed by L.
- **Open question 1**: wait on the grant, with `pending_external` blocking re-grants (F.3).
  **Question 4**: one clock ticking at writing commits until D.8's measurement decides. **Question
  2** is M6's: M5 has no closed children, and whole-attempt retry is its only recovery (B.6).
  **Question 3** is decided by the specification: §3.4.1 lists mutable global and class-side
  bindings as shared storage with conflict detection and validation, and §4.9.1 publishes a
  write-once binding's first store with the transaction (D.7).
- "Reference mode: one global mutex" is superseded: one TM runs in both executors (E). Hook 4 is
  replaced by C.1's modes. Hook 1's padding of class-side state follows only if a corpus workload
  shows the false sharing WS-T2.0 measured (D.1). "`MinimalFailure` lives in every checkpoint" is
  replaced by the reserved failure, filled with the packed minimal record when export cannot
  allocate (L.7). A read-set entry records `(location, v)`; the datum M6's witnesses need joins it
  in M6 (B.11). Hook 11's chunks are attached per quantum, so they follow the process (B.8).
- Closed children stay M6's, Level 0 M8's.

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* the vocabulary the
streams build on — `AttemptId` as one attempt's id with the session counter from 1 (`TxLocked(0)`
stays the ordinary writer's), the attempt record and the boundary frame (hook 3's epoch is
`Attempt.epoch`), the modes (`Plain`, the barrier generic over it), `mt_authority::tm`'s types,
the striped orec table, `AllocRequest::outside_attempt` (hook 11's committed frame), the
primitives' transaction classes (hook 9's effect gate, H), `TxHooks` and the corpus skeletons.
The day-one store hook of hook 4 (`Interpreter::epoch_store_hook`) stays a no-op until WS-T1.1's
mode replaces it; `GVC` is never advanced before WS-T2.1's commit.

*Open question 4 decided by measurement (WS-T2.3, 2026-10-21; ADR-019 D.8 and Evidence):* the
commit clock stays one `GVC` ticked by writing commits (`wv := GVC.fetch_add(1) + 1`); read-only
commits and ordinary writes never tick it. Without the tick, disjoint 8-read/4-write commits at
15 workers run 2.09 times as fast (27.7 against 13.2 M per second), but aborts plus read-version
extensions per commit rise by 51 % on the 1 024-location mix, where D.8's rule allows 20 %. Both
variants exceed 10 M commits per second, so per-cluster or per-region clocks are not needed. The
alternative, `tm::NoTick`, stays measurable behind `mt-authority`'s feature `commit-no-tick`.

## Note (2026-10-21): ADR-020 proposes how to complete "Closed children"

M6's design round, ADR-020 (Proposed; its questions decided by the administrator, D35, 2026-10-21),
completes the section "Closed children (§20)" above, which stays Proposed until then. It keeps the
nested attempt per child — its own undo segment, redo layer, read set and chunks — and adds a second
form for `atomicNested:`, a layer of the invoking process's record (D24). Instead of "sharing the
family `rv`", each member has its own, which starts from the family's; only an extension that
revalidated the retained reads raises the family's (ADR-020 C.4–C.5). It refines the read order: a
member that starts after its predecessors are established reads their delta, one started ahead reads
none, and each execution sees one frontier instead of tagging each base read with the frontier at
read time (ADR-020 C.3). The acceptor runs in the owner's join (D.1); a candidate's reads are
validated against its predecessors' writes by datum identity and every member's base reads against
the current versions (D.2); the minimum witness keeps the code-modification epoch and replaces the
authority-plan epoch with an entry per authority verdict, validated against the child's actual entry
state at its establishment — the administrator's answer to ADR-020's question 10 (D35), which also
replaces ADR-020's earlier "no epoch" (D.3). Invalid candidates are re-executed with the same
`Process`, failures are encoded before the discard, and derived cancellation follows establishment,
as proposed above. Open question 2 below is answered yes (ADR-020 E.3; decided by D35, its question
1). "Transaction-local grants set `Granted(lease)`" no longer holds for shared storage, whose cells
keep their class (ADR-020 I.3), and "an external transaction uses its own retry (older attempt
wins)" becomes a retry and wait in which a transaction that meets a grant never dooms its holder and
an older waiting transaction keeps younger ones from re-granting the footprint (I.5; decided by D35,
its question 5).

## Amendment (ADR-020: the completion of "Closed children", 2026-10-22)

The administrator decided ADR-020's questions on 2026-10-21 (D35), so its proposals for this record,
which the note above summarises, stand as amendments, to be built by M6's streams. "Closed children
(§20)" is completed by ADR-020: a nested attempt per child with its own undo segment, redo layer,
read set and chunks, as that section proposed, but with an `rv` per member instead of "sharing the
family `rv`" — each member's starts from the family's, which only an extension that revalidated the
retained reads raises (ADR-020 C.4–C.5); the read order refined — a head reads the established
predecessors' delta, a candidate none, each execution one frontier (C.3); the acceptor in the
owner's join (D.1); validation of a candidate's reads against the predecessors' writes by datum
identity and of every member's base reads against the current versions (D.2); the minimum witness
with an entry per authority verdict instead of the authority-plan epoch (D.3; D35, question 10);
invalid candidates discarded and re-executed with the same `Process`, failures encoded before the
discard and delivered as descriptions, derived cancellation only after establishment, as proposed.
**Open question 2** is answered by ADR-020 E.3 (D35, question 1): whole-outer-attempt retry is the
only recovery of an established outcome. "Transaction-local grants set `Granted(lease)`" holds no
longer for shared storage (I.3), and "an external transaction uses its own retry (older attempt
wins)" becomes, by default, a retry and wait in which a meeting transaction never dooms the holder
and an older waiting transaction keeps younger ones from re-granting (I.5).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* the vocabulary the streams build on — the attempt record's layers and member link, the
family's types (`TxFamily`, `TxRoot`, `FrozenView`, `Delta`, `Slot`, `Contribution`), the witness
log with its datums and verdict entries, `tm::Conflict::Doomed`, the layers' and members' boundary
frames, the `atomicNestedRun` stub under `Transaction atomicNested:`, and, built, the heap's chunk
list per label with the relabel stamp and the nested first chunk (ADR-020 A.5). Hook 5's derived
cancellation moves to the scope record (`ScopeRecord.derived`). Nothing of it runs before WS-T4.1,
WS-T3.1 and WS-F4.1.

## Note (2026-10-23): ADR-021 and the Level 0 hooks

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) lists this record among those it amends, with none in substance: 0.1 changes no
Level 0 hook — Level 0 (stages 7–8, §21–26) stays deferred past the first outcome (D3) — and the
staged-conformance statement of ADR-021 A.2 names it as disabled, hook 9's effect categories being
the native surface the statement lists. Slice M7.0 (2026-10-23) changed nothing here.

## Note (2026-10-28): ADR-022 proposes how to complete "Level 0 staging"

M8's design round, ADR-022 (Proposed; its open questions the administrator's, defaults applying
until then), proposes how to complete this record's last Proposed section, "Level 0 staging":
restricted Level 0 (stage 7) as a flagged experiment — `--level0`, a session switch off by default —
built as the section sketches it. A send whose checked effect summary is pure or immutable-read,
with resolved operands, runs on a helper worker as a speculative attempt; its result is a deferred
reference carried only on the issuing frame's operand stack and temporaries; the continuation
observes it at the first use or barrier, where an accepted attempt's chunks join the committed
state and a dropped one is rewound to the send and re-executed inline there; the
summary is checked by runtime guards in the helper's mode, a static candidacy summary computed from
the bytecode deciding only what is worth trying; and all of it is kept only with a measured §34.4
win (ADR-022 G.5), the reference executor without the flag staying the oracle (§34.2). It spends
hooks 2 (the deferred tag gains its payload), 3 (the attempt's frames, epochs and safepoints), 8
(the code epoch validated at acceptance), 9 (the effect categories as the helper's gate) and 11
(per-attempt chunks relabelled at acceptance); hook 10 holds. Broader Level 0 (stage 8) stays M9's.
The section's status follows ADR-022's.

## Amendment (ADR-022: the completion of "Level 0 staging", 2026-10-29)

The administrator decided ADR-022's twelve questions on 2026-10-29 (D40), every one as the record
proposed, so its proposals for this record, which the note above summarises, stand as amendments, to
be built by M8's streams. "Level 0 staging" is completed by ADR-022 (A–I): restricted Level 0
(stage 7) behind the session flag `--level0`, off by default, kept only with a measured §34.4 win
(G.5; D40, question 1). The hooks spent: 2 — the deferred tag gains its payload, a slot of the
issuing process's attempt table and the generation it had (D.1) —; 3 — the attempt's frames carry
the epoch and its safepoints are the drop points —; 8 — the code epoch recorded at issue, polled by
the helper, validated at acceptance (I) —; 9 — the effect categories as the helper's gate,
`L0Class::of` beside `TxClass::of` (C.4) —; 11 — per-attempt chunks under a Level 0 label,
relabelled into committed state at acceptance and discarded at a drop (C.4, C.5). Hook 10 holds: no
primitive exposes a worker or an address, a payload being a slot and a generation. H0's bits 6–7
stay reserved and unused. The section's status follows ADR-022's.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* hook 2's constructor
and accessors (`Oop::deferred`, `deferred_slot`, `deferred_generation`; produced by nothing), hook
9's `L0Class` with the primitive table's third column (`PrimitiveEntry::fun_speculative`, `None` on
every row, so every row is a guard), hook 11's `LEVEL0_CHUNK_WORDS` (2⁸) and
`Heap::begin_level0_attempt` (called by nothing) and the attempt record's `kind`
(`AttemptKind::Transaction` for every record). Nothing of it speculates: under `--level0` every send
runs inline as without it.

## Note (2026-11-07): ADR-028 continues "Level 0 staging" for stage 8

M9's design round, [ADR-028](ADR-028-m9-broader-level0.md) (Proposed; its open questions the
administrator's, defaults applying until then), continues "Level 0 staging" for stage 8, broader
Level 0, behind `--level0=broad` beside restricted Level 0's `--level0`, off by default: the
continuation of a process with live speculative attempts runs as a chain of segments whose owned
stores are undo-logged in place and whose shared accesses are recorded and buffered, released at
resolution segment by segment under coordination or recovered, the irrevocable prefix preserved
(§23.7). For stage 8 the section's "Both ship only with a measured §34.4 win" would read as ADR-028
L.5's rule decides it (proposed: conformance and no harm binding, the win published). It uses hooks
4 (the store hooks log a segment's stores), 8 (the code epoch as the chain's metadata dependency)
and 11 (a label per segment); hook 10 holds. The section stays accepted as ADR-022 built it; this
note's part follows ADR-028's status.

## Amendment (ADR-028: "Level 0 staging" for stage 8, the measured-win rule amended, 2026-11-08)

The administrator decided ADR-028's ten questions as recommended on 2026-11-08 (D74), so the note
above stands as an amendment, to be built by M9's streams: "Level 0 staging" is continued for stage
8 by ADR-028 (A–K), broader Level 0 behind `--level0=broad` beside restricted Level 0's `--level0`,
off by default. **For stage 8 the section's sentence "Both ship only with a measured §34.4 win"
reads as ADR-028 L.5's rule** (D74, item 2): `--level0=broad` is kept, off by default, when the
stage-8 gate passes and L.5's no-harm criteria hold, the win measured and published but not
required, so that M9 can close on conformance alone; for stage 7 the sentence stands as ADR-022 G.5
and D49 applied it. The hooks used: 3 — frames with epochs; in a segment the running frame is *not*
the record's own: its stack temporaries are restored by the rewind point, and a store into a
materialised frame's temporary and every block creation stay barriers (ADR-028 C.1) —; 4 — the
store hooks, captured cells and outer temporaries, log a segment's stores (C.1) —; 8 — the code
epoch as the chain's metadata dependency (C.3) —; 11 — a label per segment, relabelled at its
release and discarded at its recovery (B.2, D.3, D.4). Hook 10 holds. The section's part for stage
8 follows ADR-028's status.

*Declared in slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* the flag's value
(`mt_interp::Level0Form`, `World::level0_form`), the chain's record kind
`AttemptKind::Level0Chain`, an issue's `Level0Issue.layer`, the table's frontier
(`Level0Table::frontier`) and the mode constant `Mode::CHAIN`, false on every mode. No hook is
used yet: under `--level0=broad` every send runs as under `--level0`.

## Open questions (decision queue items 6–8, plus the commit clock)

*Assigned to M5's design round (acceptance review, 2026-10-18); the defaults below apply until
then.*

- §4.16.6 default: wait on the grant (default) vs invalidate the granting attempt.
- Whole-outer-attempt retry as the sole v1 recovery (default yes). *M6's: decided yes (D35,
  2026-10-21; ADR-020 E.3, its question 1) — the only recovery of an established outcome, with the
  re-execution of members not yet established as the only partial recovery.*
- Globals and class-side state fully transactional with no carve-outs (default yes).
- Commit clock before M5b: the single `GVC` increment bounds aggregate commits at ≈ 14–28 M/s.
  Candidates: GV4 pass-on-failure (a failed CAS adopts the other thread's value), per-cluster or
  thread-local clocks, or one clock per `SharedStorage` region. Decide with M5b measurements. *Decided
  2026-10-21: one clock ticked by writing commits (see the amendment above; ADR-019 D.8).*

## Note (slice WS-PF6, 2026-12-18: hook 2's bit 7 taken; the administrator's decision D205)

Of hook 2's two reserved barrier bits in H0, bit 7 is now RESIZED: an object `basicResize:` shrank,
whose logical length lives in its dropped tail (ADR-001's amendment of slice WS-PF6; round PF's C2;
runtime layout version 11). Neither the transactions (stages 5 and 6) nor Level 0 (stages 7 and 8)
used the bits — an attempt's allocations are told apart by its chunk ranges (ADR-022 M.2) — so bit 6
alone stayed reserved for a later barrier. On the TESSERA branch bit 6 marks a remote object's
stand-in (`REMOTE`, ADR-T01 D.1): with both, since the branch's merge of main's 0.9.0, no reserved
bit is left in H0, and a later barrier needs another place.
