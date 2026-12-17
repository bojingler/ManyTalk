# ADR-015: Memory model — data-race freedom through ownership

Status: Accepted (the administrator's approval 2026-10-17: "Yes, please go ahead with ADR-015",
after the administrator's observation that process-owned and actor-owned accesses need neither
fences nor logging because cross-domain access is forbidden without an explicit protocol)
Date: 2026-10-17
Spec: §3.2–3.4 (single-word atomicity, strong isolation, sequential consistency of shared
accesses), §4.1–4.2 (authority is checked before protected contents are touched; cross-domain
access needs an explicit protocol), §4.10 (static analysis may remove checks), §4.15.6
(suspension of retained aliases), §5.2–5.3 (logical processes and workers), §13–14 (actor turns),
§16 (transactions), §21–26 (Level 0), §27.3 (helping), §28.3 (code modification), §29 (collection)
Related: ADR-002 (the access barrier), ADR-006 (instrumentation follows authority), ADR-011 A.2
(the shared heap of slice 2), ADR-012 and ADR-014 (immutable bindings, sealed class-side state),
`spikes/multi-worker-heap`

## Context

Ownership makes every access to owned storage free of data races: a process that does not hold
authority over an object is refused before it touches the contents (§4.2, ADR-002). For accesses
that cannot race, the language memory models give sequential consistency for free (the
data-race-free guarantee of C++ and Rust), so the strong-isolation and sequential-consistency
machinery that §3.3–3.4 requires is needed only where two executions can hold authority at the
same time. ADR-006 already states this as "instrumentation follows authority", ADR-002 gives
private regions a process-local authority cache instead of any shared metadata, and the heap of
slice 2 implements object words as single-word atomics accessed with relaxed ordering, which
compile to plain loads and stores. The rule existed only in pieces; this record states it whole,
together with the invariant that makes it sound, so that every later facility, optimisation and
review can be checked against it.

The invariant needs one refinement of the intuition that "private data is invisible to other
threads": the unit of privacy is the logical process, not the thread. A process migrates between
workers (§5.2–5.3), a waiting worker may run another process's continuation (§27.3), and an
actor's turns run on whichever worker picks them up (§14). Owned memory is therefore touched by
several threads over time — never at the same time, and never without a synchronizing hand-over
in between.

## Decision

### 1. Access classes

| Storage | Accessed by | Memory operation |
|---|---|---|
| Process-owned region, no live range grant | the owning process, or its borrower while a borrow is active | plain access: a relaxed single-word atomic load or store, no fence, no log |
| Actor-owned region | the actor's active turn process | plain access |
| Completed values, read-only identity objects (tag 1), sealed bindings (ADR-014) | any process | plain loads; immutable after publication |
| Shared storage cells, `var` class variables, live-shared cells | any process holding the reference or the class | the versioned-cell protocol: sequentially consistent operations on the orec and the value (§3.3–3.4; ADR-006; ADR-011 E.2) |
| Runtime-protected metadata (class table, method dictionaries, scheduler, ledger, region and grant tables) | the runtime | its own locks and atomics; changed only behind a handshake round or the code-modification boundary |
| Object headers | the allocating worker; afterwards the runtime | written at allocation and at value completion; changed afterwards only inside a handshake round (registration, sealing, transfer retagging, collection) |

The authority check stays on the plain path: a probe of the process's own per-operation tag cache
(two loads and a compare, ADR-002; measured at about 2 % in dispatch-bound code by the M0 spike).
It touches only process-local memory and is no fence. The per-worker attention word is polled at
sends and backward branches with a relaxed load. §4.10 lets static ownership analysis remove the
authority check later; ADR-012's immutable bindings make such proofs easier.

### 2. The hand-over invariant

Every movement of a logical process, of authority over storage, of an actor turn, or of a
reference to data another thread will read plainly, passes through a **synchronizing hand-over**:
a release by the giving side and an acquire by the receiving side, once per hand-over, never per
access. The hand-overs are exhaustive:

| # | Hand-over | Synchronization |
|---|---|---|
| H1 | Scheduler: a process parks, is woken and is picked up by another worker; helping; migration | the run queue or deque and the process slot (a mutex in slice 2; release/acquire if Chase–Lev deques replace it) |
| H2 | Collection and quiescence rounds | every worker acknowledges at a safepoint before the leader proceeds, and resumes only after the leader releases the round |
| H3 | Authority: borrow and allocation-lease acceptance; return and settlement | the ledger's locks plus the quiescence round of the affected principals at acceptance; settlement and the parent's wake at return |
| H4 | Ownership: transfer publication into escrow and the claim | the endpoint transition under the ledger lock and the quiescence round |
| H5 | Actor turns (M3) | the mailbox enqueue and dequeue, and the turn end |
| H6 | Value publication | through H1–H5, or by a shared-cell write, whose sequentially consistent store publishes every earlier plain write of the writer |
| H7 | Code modification (§28.3) | the code-modification boundary: epoch advance and a handshake round before other workers run the new code |
| H8 | Service completions (I/O) | the host's completion queue, handed to the scheduler as part of H1's wake |

Any path that moves a process, authority, a turn or a reference to plainly accessed mutable data
between threads without one of these is a defect, whatever its tests show.

### 3. Borrows, grants and the slow path

- During an **exclusive borrow**, the lender's retained aliases take the slow path and fault
  (§4.15.6); the borrower keeps the plain path, since exclusivity holds.
- During a **read-only borrow**, every party reads plainly and every write faults.
- Objects with **live range grants** are not cached; each access is checked per object and index.
- Leaving or entering one of these states is itself an H3 hand-over (cache flush at the next
  safepoint of every affected principal).

### 4. Attempt modes

Transactions (M5) and Level 0 (M8–M9) add logging and validation only inside an attempt. A process
switches its store and read handlers when it enters or leaves an attempt (mode-specialised
dispatch), so ordinary execution carries no per-access attempt test; the day-one epoch hook of
ADR-006 stays a no-op outside attempts. Restricted Level 0 (stage 7) runs only sends whose checked
summaries are pure or immutable-read, so it reads only data covered by the plain-load row of §1;
broader Level 0 (stage 8) tracks private storage inside the speculative attempt only.

### 5. Forbidden patterns

1. **Reader-side writes** into an object, such as caching a hash, an ID or a lookup result on first
   use by another process. Hashes are fixed at allocation or completion; IDs live in a locked side
   table.
2. **Header or region-domain changes outside a handshake round.**
3. **Mutation of shared code objects** (compiled methods, method dictionaries, future inline caches
   or JIT code) by executing threads; caches are per worker or published atomically under H7.
4. **Access to another process's owned objects by tools** (inspectors, debuggers) without first
   stopping that process (M7's debug authority).
5. **Plain non-atomic Rust accesses to object words.** Object words stay `AtomicU64` accessed with
   relaxed ordering (plain instructions on arm64 and x86-64), so a defect that lets two threads
   touch a word is a semantic error, not undefined behaviour; sequentially consistent operations
   appear only in the shared-cell accessors.

### 6. Verification

- **Cross-worker visibility per hand-over kind**: a process writes owned data plainly, is handed
  over (H1 migration, H2 a collection round, H3 a borrow and its return, H4 a transfer and claim;
  H5 in M3), and the receiving side checks every word; run under the multi-seed soak of the
  parallel executor.
- **Model checks** of the hand-over primitives (the run queue, the handshake, the escrow and claim
  transitions) with a loom-style checker as a dev-dependency (ADR-007).
- **Litmus tests** for shared cells (store buffering, message passing, IRIW) on real workers.
- **Measurement**: the §34.4 category "ownership checks" on the parallel executor, against the
  risk register's budget of 10 %.

## Consequences

- Ownership pays for the memory model: owned and immutable data run at plain-memory speed on any
  number of cores, and the sequentially consistent machinery of §3.3–3.4 is spent only on shared
  storage, which the corpus keeps rare (ADR-014 seals class-side state).
- The cost of ordinary execution is the authority probe and the safepoint poll, both process- or
  worker-local; neither is a fence.
- Every facility, optimisation and tool is reviewed against §2 and §5; a new way to move a
  process, authority or a turn between threads needs a row in the hand-over table first.
- ADR-002, ADR-006 and ADR-011 carry amendment notes pointing here.

## Implementation

- Slice 2 of M2 (the parallel executor, ADR-011 A.2; merged 2026-10-18, M2 closed the same day)
  implements §1's heap rule and H1, H2, H7 and H8, and records in its implementation notes the
  concrete code and ordering of each hand-over; the visibility tests of §6 for H1–H4 and the
  shared-cell litmus tests run in its soak.
- H3 and H4 exist since round 2 of the facilities (the ledger locks, the quiescence round,
  settlement wakes); their visibility tests come with slice 2.
- H5 arrives with actors in M3 (built by WS-A4, see the notes below); the attempt-mode switch of
  §4 with transactions in M5.

## Implementation notes (M2 exit, WS-A3, 2026-10-18)

ADR-011's notes "M2 exit" have the detail; what they change in the terms of this record:

- **H1 gains three movements, all through the same locks.**
  - A spawn may put the child straight into another worker's deque — a polling idle worker
    claimed by clearing its idle bit — under that deque's lock.
  - A batch steal moves up to half of a victim's deque into the thief's under the two locks in
    turn. The processes in transit are in no queue, and their slots stay `Runnable`.
  - A process whose quantum ended may run on without passing through a queue: it never left its
    worker.

  The idle protocol adds no hand-over. A worker that sleeps holds no process, and the push that
  wakes it published the process under a queue lock before it claimed the worker.
- **H7 covers two more changes.** A value class declared at run time is published with the world
  stopped (its superclass's and metaclass's `SUBCLASSES`, the `CLASS_TABLE`), with the
  code-modification epoch advanced. The sealing of bindings (`bindingsSeal`), which retags
  headers (§5.2), also runs inside a world stop, although only the single-worker boot phase calls
  it.
- **Runtime-protected metadata (§1)** gains one more lock: the symbol table is read and changed
  under `SharedHeap::symbols_lock`, which both interning paths (the interpreter's and the live
  compiler's) share and which is never held across an allocation. The class table, method
  dictionaries and globals were already covered by H7 and the class table's definition mutex.
- **Checkpoint bookkeeping** (not storage the application can reach) moved, in parallel mode,
  from one locked trace to per-worker logs: a pass is recorded under the passing worker's own
  lock, and `Checkpoint await:` and a pass meet through a pair of sequentially consistent
  operations (the arrival epoch and the awaiter count).

## Implementation notes (M3 WS-A4: H5, 2026-10-18)

H5 is built (ADR-017 B–E; the slices A4.1–A4.6). In the terms of this record:

- **The actor's mutex is H5's synchronization.** Every actor record (`mt_ledger::ActorRecord`)
  sits behind its own lock, and the three movements of the table all take it:
  - *enqueue* — `Ledger::accept_message` appends the message (its record, the pid fixed at
    acceptance, the runtime-protected message object the sender wrote before) under the lock;
  - *dequeue* — the message whose turn starts is taken under the same lock, either by the
    accepting sender when the actor was idle (`Accepted::Start`) or by the ending turn
    (`turn_ended` answering `TurnEnd::Next`);
  - *turn end* — `finish_turn` runs `turn_ended` after the turn's settlement and before its slot
    is forgotten; the init turn's result becomes the behaviour there.

  Everything a turn wrote to actor-owned storage — the behaviour and what it reaches, plainly
  — precedes the release at its turn end, and the next turn's process is materialised only after
  the acquire at its dequeue, then admitted to the scheduler (H1). `ActorRecord.active` is set
  and cleared only under the lock, so no two turns of one actor ever run at once: no two threads
  touch actor-owned words concurrently, whichever workers run the turns.
- **Arguments and replies** cross by the boundary rules (values, shareable and protocol objects;
  ADR-011 D), so a message carries no plainly accessed mutable data of the sender. A transfer
  envelope moves its region inside a world stop (H2's round) with the sender's and the parked
  processes' caches flushed afterwards, as H4 does at escrow; a transfer reply is H4 itself
  (escrow publication by the turn's principal, then the requester's claim).
- **Waiting admission and closing** add no hand-over: the slot handed to a waiting sender and the
  `Closing` transition are made under the actor's lock, the woken senders resume through H1, and
  the drained messages settle in the ledger's `NoAllocZone`.
- **Diagnostics** (`RuntimeDiagnostics waitChains`, the deadlock report) read the scheduler and
  the actor table inside a world stop, so a chain is one consistent snapshot.
- **Verification**: `HandOverTest >> testActorTurnsHandOverTheBehaviour` — forty turns, each
  checking every word and byte its predecessor wrote into the behaviour's Array and refilling it
  — joins the H1–H4 tests in the parallel soak, beside `ActorTest` under both executors and
  `MANYTALK_GC_STRESS`.
- **Freeing actor records** (ADR-017 amendment "M4 slice 0") adds no hand-over: a record is
  reclaimed after its last turn's process is gone, decided under the actor's lock and freed under
  the table's write lock; the actor that reuses the slot has a new record, a new home region and a
  new generation in every id, so nothing it can reach was written by the reclaimed actor, whose
  regions keep their own domain.

## Amendment (ADR-018 B.3, B.6, M.3: H3, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) builds H3 for grants (WS-A6): a grant is accepted
under the authority tables' write lock with the affected principal's — the issuer's — caches
flushed and the child handed over through H1; a grant over shared storage is accepted inside a
world stop; a return runs under the ledger's and the tables' locks with the owner's wake ordering
the borrower's writes before the owner's next access. `HandOverTest` gains the legs of §6 (a borrow
and its return checked word by word on both sides, a fresh graph read after consolidation). Slice
M4.0 (2026-10-18) declares the lease record and the lease wait (`WaitReason::Lease`); nothing is
lent before WS-A6.

## Implementation notes (M4 WS-A6: H3, 2026-10-18)

H3 for borrows is built (ADR-018 "Implementation notes (WS-A6)"):

- **Acceptance.** The compound acceptance installs the grants under the authority tables' write
  lock (the acceptance point) and the issuer flushes its caches; the holder materialises after
  that and reaches the storage through H1, its context carrying the lease. Under ownership no
  other principal holds a verdict the grant suspends, so no handshake round is needed. A grant
  over shared storage is accepted inside a world stop (H2), which orders every earlier cell
  access before the marks.
- **Use.** A holder's reads are cached like an owner's; its writes are never cached — each takes
  the slow path, under the tables' read lock, and is validated for the target's domain — and an
  object with lent ranges is decided per access. The owner's retained aliases fault through the
  slow path.
- **Return.** A return removes the grant under the tables' write lock and frees the ledger record
  under the lease lock; a holder's mandatory return runs in its settlement. The borrower's writes
  are therefore ordered before the owner's next access by the tables' lock (the owner's slow
  path takes it before its first access after the return) and by the owner's wake, which H1
  hands over.
- **The visibility test** (§6's H3 leg): `mt-interp`'s executor test
  `borrows_hand_storage_over_between_workers_word_by_word` lends eight subregions in one
  acceptance to eight holders running in a pool of four workers, each rewriting its Array word
  by word, and checks every word from the owner after the returns — also under collector
  stress. The corpus leg in `HandOverTest` follows once `TaskScope fork:under:` accepts plans
  (ADR-018 N, round 2).

## Amendment (ADR-019: transactional storage and the mode switch, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) amends this record:

- **§1's table**: region-0 objects and shared regions' objects join the versioned row over striped
  orecs, `var` bindings over their own inline orec (ADR-019 D.1, D.2); a bound `once` binding is
  read with an acquire load (K.1).
- **§4** is built by ADR-019 C.1: two access modes, `Plain` and `InAttempt`, with every function a
  step reaches instantiated once per mode and the mode switched only where an attempt begins or
  ends; the day-one epoch hook §4 mentions goes, its work done by the attempt's mode and the entry
  checkpoint.
- **§5 rule 5**: its sequentially consistent operations also appear in the stripe table's accessors
  and a commit's write-back.
- **No new hand-over** (ADR-019 D.10): a commit's write-back is H6 — a shared write's SeqCst store
  publishes the writer's earlier plain writes, the objects the attempt allocated included, whose
  chunks become committed state in the same step —, the attempt record moves with its process
  (H1), and chunk labels change under the chunk table's lock.

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* §4's skeleton — the
trait `mt_authority::mode::AccessMode` with `Plain`, the barrier's slot, byte and word functions
generic over it, and `Interpreter::run_for` dispatching on the mode with `Step::ModeSwitch`; with
one mode, `Plain`, every access is what it was (the dispatch-bound benchmark within noise). The
striped orec table exists, sized and unused. The epoch hook stays a no-op until WS-T1.1's mode
replaces it.

## Amendment (ADR-020: H9, closed-child families, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record: §2's table gains **H9, closed-child families**: a member's record handed
to its family's slot and back — its labels detached from its worker first (ADR-020 B.4) —, and the
frozen parent view published to the members, through the family's lock — a release by the giving
side and an acquire by the receiving side, once per hand-over —; the frozen view is immutable while
shared and its oops are atomic words that only the collector writes, during the world stop (M).
§4's modes are unchanged: a member runs in `InAttempt`.

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* the types H9 hands over — `TxFamily`, its delta and slots under two leaf locks, and
`FrozenRedo` and `FrozenReads`, which hold their oops as `AtomicU64` words that `trace` relocates in
place through `&self` — and `mt-heap`'s debug assertion that a label is open on one worker at a time
(ADR-020 A.5), which the detachment before a hand-over keeps true. No hand-over happens before
WS-F4.1.

## Amendment (ADR-021: no debug authority in 0.1, the ASCII mark at completion, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: §5's debug authority (item 4, "M7's debug authority (stopping
a process)") is **not shipped in 0.1**: no tool reads another process's objects after stopping it
— the inspector of ADR-021 D.3 reads under the session's own task's authority through §28.1's
logical reflection and answers `OwnershipError` for another process's objects, shown as "not
readable from this session" —, and `server.cancelConnection` (D.5) is a control operation of the
server over the listener's own cancellation capabilities, not that authority; a minimal debugger
with `DebugAuthority` is M10's (the administrator's decision D37, question 2: the error-report
viewer). §5.1 holds for the ASCII mark E.4 (b) may adopt: set at completion only, never on a
reader's first use.

*Declared in slice M7.0 (2026-10-23):* nothing changed here.

*Built in slice WS-A11.3 (2026-10-27; ADR-001's amendment):* the mark is the format kind
`variableByteAscii`, which `SharedHeap::complete_value` writes with COMPLETED on construction
storage no other worker reaches yet, after one pass over the bytes its creator wrote; nothing
writes it afterwards — `String >> at:` and `size` only read it, and a value's bytes never change
(debug builds check every byte write into the heap) —, so §5's first forbidden pattern, a
reader-side write, has no instance here.

## Amendment (ADR-022: §1's Level 0 row, H10, two more modes, the model check, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: §1's table gains a row — a Level 0
attempt's shell reads completed values, read-only identity objects and sealed bindings plainly and
its own chunks plainly and writes only the latter, every other tag a guard; the barrier's `dispatch`
tests the mode's `GUARDED` constant before the probe —; §2's table gains **H10**, the Level 0
hand-off (C.3: the token through the deque's mutex, the shell under the slot's compare-and-swap at
claim, preemption, hold and completion, the result by release and acquire, the drop request as a
sequentially consistent pair, the chunks under the chunk table's lock, each once per movement and
never per access); §4 gains the `Level0` and `Speculative` modes beside `Plain` and `InAttempt`, the
restricted form reading only §1's plain-load row and tracking nothing, as §4 wrote; §6 gains the
slot protocol's model check (K.3).

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* H10's primitives as
code called by nothing, `mt_process::level0`: a slot's state and generation are one word, so that
every transition — claim, preemption, hold, completion, drop, abandonment, acceptance, freeing — is
one compare-and-swap of both and a stale token fails its claim whatever the slot did meanwhile; the
shell moves in and out of the slot under that compare-and-swap; the result is released and acquired,
the drop request and the park's `waiting` word sequentially consistent, the park's Dekker pair
tested between two threads. The `Level0` and `Speculative` modes are declared as skeletons with
`Plain`'s access. The model check is WS-L1.1's (`level0_model.rs`).

*As built in slice WS-L1.1 (2026-10-29; ADR-022 "Implementation notes of slice L1.1"):* §1's Level 0
row is the `Speculative` mode's guarded access: a tag-1 read and the attempt's own chunks plainly,
every other access a guard, no read set and no tracking (§4's restricted form). H10 runs as §2
describes it, and its model check is `mt-conformance/tests/level0_model.rs` (§6): a `stateright`
model of one owner, its two-slot table, two helpers and the token queue, checking that no wake is
lost, that a stale wake completes no other wait, that no stale token claims, that only a released
hold's token claims from `Held`, that every shell is rooted by exactly one party, that every
attempt's chunks are decided exactly once and never while open, and that nothing leaks at the end —
2 347 460 states in the bounded configuration that `cargo test` runs, 7 577 753 at the full bound —,
with nine seeded defects each found. Written before the code's last step, the model found one: the
owner's abandonment must store the drop request **before** its compare-and-swap (C.8's "first marks
every live slot dropped"); in M8.0's order — the compare-and-swap first, the request when it found
the attempt running — a helper could publish `Done` and make its second look between the owner's
read and its store, and an owner that ended left the attempt's chunks undecided for ever. With the
request first, the owner's store and compare-and-swap and the helper's compare-and-swap and second
look form a Dekker pair, all four sequentially consistent, and one of the two drops the attempt;
`Interpreter::level0_abandon` is built so.

*Measured in slice WS-A12.1 (2026-10-30; ADR-022 "Implementation notes of slice A12.1"):* §2's
table gains no row. J row 1's lock-free claims were built as a claim word of each transactional
collection — the next position to claim and the window's end on a cache line of their own, a claim
a compare-and-swap of the first below the second and then of the position's state from `Ready` to
`Running`, which a cancellation's own compare-and-swap to `Cancelled` either precedes or follows,
the window's end raised after the states it makes ready — and would have been a hand-over of its
own; it moved D38's row by less than the runs' spread and is not kept, so a position is claimed
under the scope slab's lock, the ledger's, as before.

## Amendment (ADR-023: a weak slot is a plain access, a clear a write of the round, 2026-10-30)

ADR-023 (weak references in M8, Proposed; the administrator's decisions D47), built for weak slots
by slice WS-W2.1, amends §1 and §2: **a weak slot is an ordinary slot of its region**, read and
written through the one barrier by the tag, never the format — a plain access of owner-only storage,
a versioned access in region 0 or a shared region —, and **a clear is a write inside the
collection's round (H2)**: the leader stores `nil` with the world stopped, and every worker acquires
the round's release before its next step, as for every word the collector moves. The policy keeps a
clear away from every access that could see one unexplained: a weak object of region 0 or a shared
region is never cleared (C.2: its readers validate against orecs no clear bumps), nor one of a
region a borrow or a grant lends (C.3 b: a read-only lend stays immutable while it lasts), nor one
whose owning domain is inside a transaction attempt at the stop (C.3 a: owner-only reads inside an
attempt are not validated, §16.3). §2's table gains no row: the round's release is H2's, and the
policy's inputs — the tables' grants and the traced processes' attempt ids — are read with the world
stopped.

## Amendment (ADR-028: §1's chain row, a fifth mode, the chain's model check, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: §1's table gains the
`Level0Chain` row — a segment's owned writes made in place and undo-logged, its owned reads plain,
its shared reads through the TM's read set under the chain's read version, its shared writes
buffered and released under segment-wide coordination as ordinary writes, at ordinary versions and
without a tick of the clock (ADR-028 C, D.3) —; §4 gains the `Level0Chain` mode beside the four,
its access `AttemptAccess` over the chain's record (B.5); §6 gains `level0_chain_model` (N.3), the
model of a chain's issue, segment stores, release and recovery against an interfering writer, a
cancellation and a transactional reader. §2 gains no hand-over: the chain is its owner's alone.

*Declared in slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* the constant
`Mode::CHAIN`, false on the four modes, and the record kind `AttemptKind::Level0Chain`, made by
nothing; the mode and the model are slice WS-L2.1's.

## Amendment (ADR-036: H11 compiled code, §5 item 3 as built, 2026-12-02)

ADR-036 (the JIT's baseline tier; its questions decided by the administrator on 2026-12-01, D164,
and J0's go on 2026-12-02, D167) amends this record in slice WS-J1b, where compiled code first
crosses workers. §2's table gains:

| # | Hand-over | Synchronization |
|---|---|---|
| H11 | Compiled code (ADR-036 A.3's P2, B.6): one worker compiles a method into the session's region and publishes it, another runs it | the compiling worker writes the code with its thread's write protection off, makes the instructions coherent (`sys_icache_invalidate`) and publishes the code table's entry under the table's lock, whose release the reading worker's acquire of the same lock pairs with when it mirrors the entry; the publication advances the table's generation count, and a worker executes an `isb` before its first jump into code of a generation newer than the one it last synchronised at — compared at every quantum's start against the global count (which covers the lower frames' code of a process that moved, H1) and at every mirroring of an entry |

The flush (A.4) is a round of H2's kind: requested by a worker outside compiled code, in a world
stop; it advances the flush count (a sequentially consistent store) before it reads every worker's
flag "executing compiled code" (sequentially consistent loads) and takes the code's space back only
when none is set, while a worker sets its flag before it reads the count, so that no worker enters
or returns into code of an older count.

§5 item 3's "future inline caches or JIT code" as built: machine code is written once and never
patched (a flush takes the whole region back, never a piece of code another worker may run), and
inline caches are each worker's own data, holding no oop, filled and read by that worker alone; an
inline cache's entry is stamped with the code-modification epoch it was filled under and compared
at every hit, so H7's round orders the epoch's advance before another worker's next compiled send
runs the old resolution.

## Amendment (ADR-037: the process-local young space's rows, H12, 2026-12-16)

ADR-037 (the process-local young space; D193, D195) amends this record in slice WS-Y3, where
space 3's objects and tables are first written. §1's table gains:

| Storage | Accessed by | Memory operation |
|---|---|---|
| A plain local object (space 3, ADR-037 A.4; I1: no other domain's holder names it) | its domain's process, on the worker its quantum runs on | plain access; nothing else reaches it |
| An escaped object (global in place, C.2), or a frozen chunk's (F) | as the storage it is (the rows above: its owner, its tag) | as that row's |
| Space 3's tables: a granule's owner entry, the escaped, mark and pinned-line bitmaps | the domain's running worker (carve, escape, local collection); a global stop's leader and copy threads | relaxed atomics; the owner entry written at the carve, before any object of the chunk exists; the escaped bits and the LX entry before the store that publishes the reference (C.3's half runs before the physical store); a stop zeroes them inside its round (H2) |

§2's table gains:

| # | Hand-over | Synchronization |
|---|---|---|
| H12 | An allocation domain moves with its process (ADR-037 A.1): one worker detaches it at a quantum's end, another attaches it at the next | the domain's record moves through the registry's shard under its mutex (detach stores the bump frame, attach loads it), inside H1's own hand-over of the process; an escape walk of a parked domain takes the same mutex, so it never overlaps the domain's quantum |

A local collection is the domain's own worker's alone: it reads the domain's objects and the
escaped bits, enters no escaped, foreign or global object, and writes holes only into lines no
escaped object or pin touches; what another process could reach is escaped (I1), so no other
worker reads what it recycles. A global stop (H2) takes space 3 whole: its copy treats the space
as one more from-space, and the leader empties the space and its tables before it releases the
round.

## Open questions

- Whether the authority probe can be hoisted out of loops over one owned object before static
  analysis exists (a per-activation cache hit), and what §34.4 shows it is worth.
