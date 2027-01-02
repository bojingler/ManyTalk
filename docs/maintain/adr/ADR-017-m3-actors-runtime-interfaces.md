# ADR-017: M3 runtime interfaces — actors: identity and regions, acceptance, turns, mailboxes, requests, lifecycle, wait-chain diagnostics, system services

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-017 accepted as built, with the departures in its implementation notes; open questions as recommended; freeing actor records is M4's first slice; no priority band reserved for system services").
Written as the design round of milestone M3 (2026-10-18), implemented by its streams (see the
implementation notes, whose departures are part of the accepted record) and closed with M3 on
2026-10-18 (see "Verification at M3's close"); amended by M4's first slice, freeing actor records
(D17; see "Amendment (M4 slice 0, D17)"); "Fix notes (WS-K2, M4)" record why the stage-3 soak grew
quadratically with its seeds (a search through the `Transcript` service's buffer) and the fix
Date: 2026-10-18
Spec: §13 (actor identity and turns), §14 (actor authority and structured work), §15 (mailboxes,
requests and termination), §15.9 (request composition and turn boundaries), §31.1 (actor
wait-chain diagnostics), §34.1 (restricted actor stages), §34.3 ("actor waits with active-turn
exclusion" and "Actors"), §33.6 example 6, Companion §3 (mailbox capacity and admission waiting)
and §6; ADR-002, ADR-003, ADR-011, ADR-014 §5, ADR-015 (H5), ADR-016

## Context

Milestone M3 is spec stage 3: "protected actor regions, acceptance, ordering, requests, and
lifecycle" (§34). Its exit is the eleven stage-3 rows of `conformance/matrix.toml` — F-34.3-007
(actor waits with active-turn exclusion), F-34.3-113 to F-34.3-118 (the six "Actors" bullets of
§34.3), C-6-007 to C-6-009 (the mailbox bullets of Companion §6) and E-33.6-06 (an actor wait
cycle and a non-reentrant asynchronous composition avoiding it) — with every stage-1 and stage-2
row staying green, under both executors and over the 1000-seed soak. The roadmap adds the system
services of ADR-014 §5 as actors (`Transcript`, `SystemChangeNotifier`), the web listener as an
actor, an actor inspector, and the two questions the ADR acceptance review assigned to M3: a clean
stop of the web server from the terminal (ADR-008) and `SharedDictionary`'s single-writer
discipline (ADR-011). ADR-016 §2–3 (reference-free values, declarative export projections) runs as
a separate stream beside M3; this record only fixes where it meets actors (K).

What already exists and is reused, verified in the code on 2026-10-18 (main at 39bd2f5):

- **The actor domain, unused.** `mt_authority::Domain::Actor(u32)` (`tables.rs`), denied by
  `AuthorityTables::check` for every process (`tables.rs`, the `Domain::Process(_) |
  Domain::Actor(_) | Domain::Runtime` arm); the boundary engine's verdict
  `Some(Domain::Actor(_)) => Err(Violation::ActorOwned)` (`boundary.rs`, `classify`); the id
  placeholder `mt_core::ActorId(pub u32)` (`ids.rs`, "Declared now so that `WaitReason::Mailbox`
  has a type"); `mt_process::WaitReason::Mailbox(ActorId)` with the kind symbol `#mailbox`
  (`mt-process/src/lib.rs`); the endpoint recipient `mt_ledger::Recipient::Actor(ActorId)`
  (`lib.rs`), which the executor maps to `Domain::Actor` (`executor.rs`, `EndpointRecipient::Actor(a)
  => Domain::Actor(a.0)`).
- **Independent children** (ADR-011 C): `child_create` (`mt-interp/src/primitives/concurrency.rs`)
  validates the capture plan and template (`capture::resolve_plan`, `capture::build_template` with
  `boundary::Recipient::Child(pid)`), allocates the one-shot environment, asks the fault hook,
  reserves (`Ledger::reserve(Plan::ONE_CHILD)`), allocates the `Future` and optionally the `Task`
  (`Interpreter::new_future_handle`, `new_task_handle`), accepts (`Ledger::accept_child` with a
  `ChildInit`), binds the handles (`bind_handle_child`), then materialises the `Process`
  (`Interpreter::new_child_process`, which creates a `Domain::Process(pid)` region per child) and
  spawns it. Settlement (`Executor::settle_from`, `executor.rs`) assembles the result (`assemble`:
  `Recipient::Repeated` validation, the trusted encoder, transfer-mode escrow), then settles inside
  the ledger's `NoAllocZone` (`Ledger::settle_child` writes the write-once `OutcomeSlot`,
  `publish_outcome` writes the handle, `wake_all` drains the `WaitList`, the record is freed) and
  finally keeps a host's process (`hosted`) or forgets a child's (`Scheduler::forget_settled`).
- **The ledger** (`mt-ledger/src/lib.rs`): `ChildRecord` with `state` (`ChildState::Reserved |
  Accepted | Running | Settling | Terminal`), `outcome`, the shared `requested` word,
  `cancel_recorded`, `waiters: WaitList`, `handle`, `pid`, `pool`, `base_priority`,
  `control_principal`, `origin` (since slice WS-K77: an actor message starts an origin of its own,
  ADR-011's implementation notes of WS-K77), `result_mode`; 16 child shards behind their own
  locks, admission counted in atomics (`committed_children`); `request_cancel` answers
  `CancelOutcome::Requested(pid)` or `NoOpTerminal`; `producer_of(idx)` feeds helping.
- **Helping** (ADR-011 B.5): the executor asks `Scheduler::helper_hint(reason, |idx|
  ledger.producer_of(idx))`, which answers a pid only when that pid has a slot in state
  `Runnable` (`scheduler.rs`), and `Scheduler::prefer` moves it to the front of the helper's deque.
- **Transfer units and escrow** (ADR-011 C.4–C.6): `unit_define` seals an owned region
  (`AuthorityTables::seal`, `mt-facilities/src/transfer.rs`); `publish_escrow`, `claim_escrow` and
  `discard` move a region's domain under a quiescence round (`tables.rs`); a `TransferResult` is a
  read-only `{ unit. root }` descriptor (`mt_core::layout::transfer_result`).
- **World stops** (ADR-015 H2, H7): `Interpreter::stop_world` and `Interpreter::quiesce`
  (`mt-interp/src/lib.rs`).
- **The image** (ADR-005): `Heap::save` writes the protected metadata, the heap and the persisted
  roots that the saver's `Roots` yield (`mt-heap/src/image.rs`, `write_image`); root 0 is the
  value-domain state that `mt_boot::open_image` restores. The authority tables are not saved:
  `AuthorityTables::new` recreates the shared region (tag 2) at start and every other tag is handed
  out at run time (`create_region`, `new_subdivision`: a subdivision's tag is its index plus
  `Tag::FIRST_SUBDIVISION`). `manytalk build` runs `Smalltalk bootstrap` under the executor
  (`Session::boot`: `admit`, `run_bounded`).
- **Diagnostics**: `RuntimeDiagnostics processes` (`processes_snapshot`, rows `{ pid. name. band.
  state. waitKind. steps. pool }`), the reference executor's structural deadlock report
  (`Scheduler::deadlock_report`).
- **The web server** (ADR-008, ADR-011 H.5): the acceptor process `web server` loops
  `HttpServer >> run` → `serveOnce` (`acceptOne`, `distributeTranscript` over `transcriptTake`,
  `pruneFinished`), one `ConnectionTask` per connection; `stop` and `shutDown` exist but nothing
  reaches them from the terminal.
- **Services** (ADR-014 §5): from M3 a service is an actor; an idle actor is quiescent and can be
  saved; subscriptions are actor references or `SharedQueue`s, never blocks.

Constraints that are not reopened here: the accepted records (roadmap D16) — std-only Rust with
`unsafe` confined to `mt-core` and `mt-heap` (ADR-007), one access barrier per logical location
(ADR-002), settlement never allocates (§27.6.8), the reference executor is the product until stage
7, standard Smalltalk syntax (ADR-004, D6) with immutable temporaries (ADR-012), one `under:` plan
per operation (ADR-013), sealed class-side state (ADR-014), data-race freedom through ownership
with listed hand-overs (ADR-015). Where the specification leaves a choice, this record picks the
simplest option that keeps M4–M6 open and says why; corpus selectors are marked as corpus choices.

## Decision

### A. Actors in the runtime

#### A.1 Objects (runtime layout version 3, `mt_core::layout`)

An actor is a ledger record plus two heap objects. Actor identity is the identity of one
`ActorReference` object created at spawn: every holder holds that same object, so `==` is actor
identity, and it stays stable after termination (§15.8).

```text
actor_reference   { ACTOR: SmallInteger ActorId,                       -- runtime-protected (tag 0)
                    NAME: String or nil,
                    STATE: Symbol #accepting | #closing | #terminated }   -- cache written at transitions
actor_control     { ACTOR: SmallInteger ActorId,                       -- runtime-protected, owner-bound
                    PRINCIPAL: SmallInteger pid,
                    REFERENCE: the actor_reference }
actor_message     { SELECTOR: Symbol,                                  -- runtime-protected; the queued
                    ARGUMENTS: runtime-protected Array (validated),     -- message between acceptance
                    KIND: Symbol #init | #send | #request,              -- and turn start
                    SENDER: SmallInteger pid (trace, §13.3) }
actor_failure_report { ACTOR: the actor_reference, SELECTOR: Symbol,   -- read-only identity object
                    KIND: Symbol #failed | #discarded,                  -- (tag 1), what a reporter
                    DESCRIPTION: FailureDescription or nil }            -- receives (C.6, E.2)
```

`ActorReference` is a protocol object (ADR-011 C.5, `BoundaryKinds::pass`): it crosses every
boundary and stops the walk, like `Future`. `ActorControl` is owner-bound
(`BoundaryKinds::owner_bound`), like `Task`. `actor_message` never leaves the runtime: the sender
cannot read or change it after acceptance, which is why its arguments are copied into a
runtime-protected Array at acceptance. Well-known classes 50 to 57 (layout version 3):
`ActorReference`, `ActorControl`, `ActorMessage`, `ActorFailureReport`, `MailboxFull`,
`ActorUnavailable`, `ActorTerminated`, `ActorSpec`. *Integrator note (merge of WS-V, 2026-10-18):*
ADR-016's slice landed first and took well-known classes 50 (`ExportProjection`) and 51
(`ProjectedDescription`) and the class-object slot 15 (`EXPORT_PROJECTION`, so class objects
have 16 runtime slots); the actor classes are therefore 52 to 59, and layout version 3 is shared.

#### A.2 The actor record (`mt-ledger`, `ActorTable`)

```rust
/// Lifecycle (§15.7).
#[repr(u8)] pub enum ActorState { Accepting = 0, Closing = 1, Terminated = 2 }
/// What a full mailbox does to a send (Companion §3.1–3.2).
pub enum Admission { Reject, Wait }

pub struct ActorInit {
    pub reference: Oop, pub name: Oop, pub region: u32,       // the home region (A.3)
    pub capacity: Option<u32>, pub admission: Admission,      // None: unbounded (Companion §3.1)
    pub pool: PoolId, pub band: u8,                            // turn pool and base priority (§13.3)
    pub reporter: Oop, pub environment: Oop,                   // C.6; C.3 (nil in M3)
    pub spawner: Pid,
}

/// A message accepted and not yet started: its record and its runtime-protected message object.
pub struct Queued { pub idx: ChildIdx, pub pid: Pid, pub message: Oop }

pub struct ActorRecord {
    pub state: ActorState,
    pub reference: Oop, pub name: Oop, pub behaviour: Oop,     // GC roots of the ledger
    pub regions: Vec<u32>,                                     // home first (A.3)
    pub capacity: Option<u32>, pub admission: Admission,
    pub pool: PoolId, pub band: u8, pub reporter: Oop, pub environment: Oop, pub spawner: Pid,
    pub queue: VecDeque<Queued>,                               // FIFO in acceptance order (§15.3)
    pub active: Option<(ChildIdx, Pid)>,                       // the one active turn (§13.1)
    pub pending: WaitList,                                     // senders waiting for capacity
    pub handed_off: u32,                                       // capacity held for woken senders (B.5)
    pub turns: u64, pub failures: u64, pub discarded: u64, pub reports_dropped: u64,
}

pub enum Accepted { Start(Queued), Queued }                    // Start: the actor was idle
pub enum Refused { Full, Unavailable }
pub enum TurnEnd { Next(Queued), Idle, Terminated }

impl Ledger {
    pub fn reserve_actor(&self) -> Result<ActorReservation<'_>, AdmissionExhausted>;
    pub fn accept_actor(&self, r: ActorReservation<'_>, init: ActorInit) -> ActorId;
    pub fn with_actor<R>(&self, aid: ActorId, f: impl FnOnce(&mut ActorRecord) -> R) -> Option<R>;
    /// §15.2 in one critical section under the actor's lock: state and capacity checked, the
    /// child record accepted (`accept_child` inside), the message queued; `Start` when the actor
    /// had no active turn and an empty queue (`active` is set before the lock is released).
    pub fn accept_message(&self, aid: ActorId, reservation: &mut Reservation<'_>, init: ChildInit,
                          message: Oop, waited: bool) -> Result<(ChildIdx, Accepted), Refused>;
    /// After a turn's settlement: clears `active`, pops the next queued message and makes it active.
    pub fn turn_ended(&self, aid: ActorId, idx: ChildIdx) -> TurnEnd;
    /// Cancellation before turn start (§15.6): removes a queued message; frees or hands off capacity.
    pub fn withdraw(&self, aid: ActorId, idx: ChildIdx) -> Option<Queued>;
    /// Linearizes `Closing` (§15.7): drains the queue into `drained`, answers the active turn's pid
    /// and the pending senders to wake.
    pub fn close_actor(&self, aid: ActorId, drained: &mut Vec<Queued>) -> Close;
    pub fn actor_of(&self, idx: ChildIdx) -> Option<ActorId>;  // wait chains (F.2)
}
```

- `ChildRecord` and `ChildInit` gain `actor: Option<ActorId>`: every accepted message — init, send
  or request — is a child record, so its outcome, cancellation word, waiters, admission and fault
  injection are the M2 machinery unchanged. A message record counts against the child capacity;
  the mailbox capacity is a second, per-actor bound.
- `ActorId` keeps its type and becomes the dense index of the actor table. Actor records are never
  freed in M3 (terminated actors keep theirs, a few hundred bytes), so the id needs no generation
  (open question 4). The table has a published capacity, `Capacities::actors`, default 4096, VM
  flag `--ledger-actors` (§27.6.6). *Amended in M4 slice 0 (below, "freeing actor records"): an
  `ActorId` is a slot and its generation; a terminated actor's record is reclaimed once nothing
  holds it and its slot reused under the next generation; the capacity bounds the actors that
  exist at once.*
- Locks: one mutex per actor record, looked up through a read-locked table of `Arc`s (as the
  scheduler's sharded slot table). Order: actor lock → child shard lock → endpoint lock; the
  authority tables' lock is never taken while an actor lock is held, except inside a world stop
  (B.4), where no other worker runs.

#### A.3 Regions and turn authority (`mt-authority`)

- Spawning creates the actor's **home region**, `create_region(Domain::Actor(aid))`. A turn's
  allocations go there by default: the turn's `AuthorityContext` has the home region as its home
  selection, so behaviour state and everything a turn builds is actor-owned (§13, §14.1).
  `OwnedRegion create` inside a turn creates another `Domain::Actor(aid)` region; a transfer
  envelope accepted by the actor turns the unit's region into one (B.4). `ActorRecord.regions`
  lists them for persistence (H).
- **Turn authority** (§14.1): `AuthorityContext` gains `actor: Option<u32>`, set by
  `AuthorityContext::for_turn(pid, home_region, home_subdivision, aid)` and never by any other
  constructor. `AuthorityTables::check` admits `Domain::Actor(a) if ctx.actor == Some(a)`;
  everything else stays denied. The structural checks (`owns`, `structural_check`, used by `seal`,
  registration and `unit_define`) take the context, so a turn may seal an actor-owned region for a
  transfer out (§14.3, "Transfer out of the actor revokes its incompatible authority").
- Authority is per turn by construction: each turn is a fresh process with a fresh context and
  empty caches (§13.2), so no verdict survives a turn. Turn authority is "not granted by possession
  of an actor reference" (§14.1): a reference reaches the actor only through `actorSend`.
- **Independent work** (§14.3): `new_child_process` is unchanged — a future or task created inside
  a turn gets its own `Domain::Process` region and a context with `actor: None`. Its captures go
  through the boundary engine, which rejects actor-owned references (`Violation::ActorOwned`), and a
  retained alias it might reach otherwise fails `check` with `OwnershipError`. F-34.3-116.

### B. Messages and acceptance

#### B.1 The send forms (corpus, `Kernel-Actors`; selectors are corpus choices)

```smalltalk
anActorReference send: #deposit: with: 100.            "one-way; answers the reference"
anActorReference send: #reset.
anActorReference send: #move:to: with: a with: b.
anActorReference send: #process: withArguments: anArray.
task := anActorReference request: #balance.             "answers a Task (D.1)"
task := anActorReference request: #withdraw: with: 30.
task := anActorReference request: #snapshot withArguments: #().
```

Every form funnels into `ActorReference >> privateSend: aSymbol arguments: anArray kind: aSymbol`,
the `actorSend` primitive. A send names a selector and arguments, never a block: a block cannot
cross a boundary (F-34.3-143), and the receiving turn runs the actor's own method. No `under:`
form exists, because a message carries values, not captures (ADR-013 applies to operations that
capture lexical bindings).

#### B.2 The admission sequence (`actorSend`, Companion §3, §15.1–15.2)

Nothing below runs recipient application code (§15.1). Steps 1 to 6 have no effect; step 7 is the
acceptance; a failure before it leaves the sender's authority unchanged and creates no record
(§15.2, Companion §3.5).

0. **Receiver and transaction.** The receiver must be an `ActorReference` of a live table entry;
   inside a transaction the primitive signals `TransactionEffectError` (§16.6, §30: a send is an
   effect).
1. **Eligibility.** The actor must be `Accepting`; otherwise `ActorUnavailable` (Companion §3.7,
   §15.8: "Later sends fail before acceptance").
2. **Arguments** (§15.1, §34.1). The selector is a completed Symbol, and the message has the interned one of
   its characters (amended 2026-12-27); a send with anything else is `InvalidArgument`. Each argument is
   validated with the new
   `boundary::Recipient::Actor(ActorId)` in `Mode::RepeatedSharing`, whose verdicts are those of
   `Recipient::Child`: deeply shareable values, actor references and the protocol objects pass;
   process-owned and actor-owned identity objects, ordinary blocks, contexts and owner-bound
   handles fail. An argument that is a `TransferResult` is a **transfer envelope**: its unit must be
   sealed over a region the sender owns (`TransferStateError`, `OwnershipError` otherwise); its
   outgoing references are validated inside the acceptance stop (B.4). *Amended 2027-01-01:* no
   part of the region may be lent (`BorrowConflict`, §15.11.3). The unit's definition asks that
   too, but a loan can begin after it.
3. **Capacity.** Capacity counts accepted messages whose turns have not started (Companion §3.1);
   the active turn is not counted. With `queue.len() + handed_off >= capacity`: a `Reject`
   mailbox signals `MailboxFull` (no transfer, nothing accepted; C-6-007), a `Wait` mailbox parks
   the sender (B.5).
4. **Fault hook and reservation.** `ledger.check(BeforeCompoundAcceptance, Admission,
   FaultOperation::ActorSend)`, then `ledger.reserve(Plan::ONE_CHILD)`; exhaustion signals
   `ResourceExhausted` before acceptance (Companion §3.7).
5. **Allocation.** The `actor_message` with its runtime-protected argument Array, and for a
   request the `Future` and the `Task` (D.1), all of class `Admission`, before acceptance.
6. **Checkpoint** `#actorSendBeforeAcceptance` (a runtime-internal checkpoint like
   `#childAccepted`, ADR-011 A.1): scripts force the races of C-6-008 and C-6-009 here.
7. **Acceptance** (B.4): `Ledger::accept_message`, revalidating eligibility and capacity under the
   actor's lock. A refusal now (the actor closed or the capacity was taken since step 3) releases
   the reservation and signals as in steps 1 and 3; nothing is accepted.
8. **After acceptance.** The handles are bound (`bind_handle_child`); `#actorAccepted` is passed;
   if the answer was `Start`, the sender starts the turn (C.1). The primitive answers the reference
   (send) or the `Task` (request).

#### B.3 Restricted stage first (§34.1)

M3 admits in messages exactly what step 2 admits: deeply shareable values, actor references,
protocol objects and transfer envelopes. A message never carries an actor-owned reference, not
even to its own actor (open question 2). §34.1's isolation requirement — "through retained
aliases, captures, reflection, and native interfaces" — holds by construction: aliases fail
`check` outside the actor's turns (A.3), captures fail `ActorOwned` at the boundary, reflection
(`instVarAt:`, `Context` access) goes through the same barrier, and no primitive answers actor
contents (F.1 answers counts and pids only).

#### B.4 Acceptance linearization (§15.2)

Without envelopes, the acceptance is the critical section of `accept_message` under the actor's
lock: the record is accepted, the message enters the FIFO, and the request's handles point at the
record — one indivisible point (§15.2 items 1, 4, 5).

With envelopes it runs inside `Interpreter::stop_world` (ADR-015 H4: the stop is the quiescence
round that flushes the sender's caches, so its retained aliases fault afterwards): inside the stop
the envelopes are revalidated (the sender still owns every region, every unit still seals it, no
part of it is lent; since 2027-01-01 the units are judged before the stop, by all their members,
ADR-011's amendment "a transfer is judged by its whole unit"; before, here: the outgoing references of each unit's graph pass `Recipient::Transfer { unit, recipient:
Domain::Actor(aid) }`, Companion §3.5), then `accept_message`, then every unit's region moves with
the new `AuthorityTables::transfer_to(region, unit, Domain::Actor(aid))` — all or none: any failed
check before the first move refuses the whole send (§15.2 "Multiple transfers are all-or-none").
The units stay sealed until the actor unseals them, as after a claim (§4.17.3). Nothing is
allocated inside the stop.

#### B.5 Waiting admission (Companion §3.3–3.7)

- A sender to a full `Wait` mailbox registers its pid in `ActorRecord.pending` and parks with
  `WaitReason::Mailbox(aid)`. The wait releases the worker (B.2 of ADR-011: a `Resend` frame), and
  no record, reservation or transfer exists while it waits (Companion §3.3).
- When a queued message leaves the queue (its turn starts, or it is withdrawn), the slot is
  **handed off** to the oldest pending sender: `handed_off += 1` and that sender is woken. The
  woken sender re-executes the send from step 0 and consumes the hand-off at acceptance; a sender
  that is cancelled, refused or no longer eligible returns its hand-off to the next pending sender.
  Senders that did not wait see `capacity - handed_off`, so they cannot overtake a woken sender
  indefinitely (Companion §3.6, stronger than required: FIFO among waiters).
- **Cancellation while waiting** (Companion §3.4, C-6-008) needs no new mechanism: the reissued
  send's safepoint delivers a pending cancellation before the primitive runs again, so the send
  stays unaccepted, nothing transfers, and the hand-off goes to the next sender. If the woken
  sender's primitive runs first, acceptance completes inside it and the primitive returns the
  handle before the next safepoint delivers the cancellation — "the runtime establishes the
  accepted send's continuation and any request result handle before delivering pending
  cancellation" (Companion §3.4).
- **Closing** wakes every pending sender; their re-executed sends fail `ActorUnavailable` at step 1
  (Companion §3.7, C-6-009).

### C. Turns

#### C.1 Turn start

A turn starts in exactly three places, each after the actor's lock made the message `active`:
the sender of a message to an idle actor (B.2 step 8), the worker that settled the previous turn
(C.4), and the spawner for the init message (E.1). `Interpreter::start_turn(heap, roots, aid,
queued)`:

1. materialises the turn's `Process` with the pid fixed at acceptance (Companion §2.2: identity
   from acceptance, the process lazily): `AuthorityContext::for_turn` over the actor's home region,
   the record's `requested` word as its cancellation word, fresh handlers, empty process-local
   state, the actor's declared environment (C.3), the actor's pool and band;
2. arrives at `#actorTurnStarted`, sets up the entry send `message runOn: behaviour` (C.5) with
   `Interpreter::start_send`, marks the record running and spawns the process
   (`Scheduler::spawn(process, band, pool)`).

A failure to materialise (an allocation denied, `FaultOperation::ActorTurn` at
`AfterChildAcceptance`) settles the message's record `Failed` with a minimal failure
(`ApplicationExhaustion`, as X-27.6.10-02), then proceeds as at a turn end (C.4). Turn start runs
outside every `NoAllocZone`.

#### C.2 Exclusion (§13.1; F-34.3-007, F-34.3-113, F-34.3-114)

- `ActorRecord.active` is `Some` exactly while one turn process of the actor exists; it is set and
  cleared only under the actor's lock (ADR-015 H5: the enqueue, the dequeue and the turn end
  synchronize through that lock, and the turn process itself is handed to a worker through H1).
- **Waiting keeps exclusion.** A turn that parks — on a future, a request to another actor, a
  checkpoint, a service, a sleep — keeps `active`; only its worker is released.
- **Helping and inlining cannot start a turn.** A queued message has a record and a pid but no
  `Process` and no scheduler slot until C.1. `Scheduler::helper_hint` answers only pids whose slot
  is `Runnable`, so a process waiting on a queued request finds no producer to help, and no path
  runs a queued message on a waiting turn's process (§15.9.1). Helping a request whose turn is
  *active* runs that same turn, which is permitted (§27.3).
- A self-request from a turn, or a cycle of requests between actors, is a logical deadlock that
  the runtime does not resolve (§13.1, §15.9.1); diagnostics name it (F).

#### C.3 Turn initialization (§13.3, §15.9.4; F-34.3-115)

Every turn has a fresh process, fresh handlers, facility-default process-local state, the
dynamic bindings of the actor's declared initialization environment (`ActorRecord.environment`:
none in M3, open question 5), the actor's pool and base priority, a trace linked to the message
(`SENDER`), cancellation from the actor protocol (the record's word) and turn authority (A.3). It
inherits nothing of the sender: no handlers, bindings, ownership or cancellation domain. A
later-message continuation is just a message (§15.9.4).

#### C.4 Turn end

`Executor::settle_from` settles a turn exactly as a child: result assembly, then settlement proper
inside the `NoAllocZone` (the request's `Future` is published; a send's record has no handle, and
`publish_outcome` ignores a null handle). After settlement proper, outside the zone:

1. a failed one-way turn is reported (C.6);
2. `Ledger::turn_ended(aid, idx)` clears `active` and makes the next queued message active
   (`Next`), leaves the actor `Idle`, or — when the actor is `Closing` and nothing remains —
   establishes `Terminated` (§15.7 step 7);
3. `Next` → `start_turn` on this worker; the freed queue slot is handed to a pending sender
   (B.5);
4. `#actorTurnEnded` is passed.

A turn process is never `hosted`, so `forget_settled` drops its slot as for any child.

#### C.5 The entry send

`ActorMessage >> runOn: aBehaviour` (corpus) performs `aBehaviour perform: selector
withArguments: arguments` and answers the result, except that a result identical to the behaviour
is answered as the actor's reference (`Actor current`). A method without an explicit return answers
`self` in Smalltalk; without this rule every such request would fail with `BoundaryViolation`
(`ActorOwned`) — with it, it answers the actor, which is shareable. The rule is a corpus choice.

#### C.6 Turn failure and reporting (§15.4)

An unhandled failure ends the turn after its cleanups; ordinary effects survive. A request's
`Future` fails with the safe failure description of the trusted encoder (ADR-011 F; with ADR-016,
projections apply). A one-way failure goes to the actor's **reporter** (§15.4: "the declared
reporting facility, not the sender's handler stack"): an actor reference or a `SharedQueue`
reference given at spawn, defaulting to the `Transcript` service. The report is a one-way
`send: #actorFailure: with: anActorFailureReport` (or a queue `nextPut:`), sent after settlement
proper; if it cannot be delivered (full, closed, no reporter, or the reporter is the failing actor
itself) it is dropped and counted (`reports_dropped`, F.1). The actor stays `Accepting` after a
turn failure (no supervision in M3, open question 3).

### D. Requests and cancellation

#### D.1 Requests (§15.5)

A request's record has a `Future` handle and a `Task` whose principal is the requester and whose
`PERMISSIONS` is 0 (`priority:` is refused with `OwnershipError`: the actor selects pool and
priority, §13.3, §8.11.6). `request:` answers that `Task`: `value`, `awaitOutcome`, `cancel`,
`cancellation` and `observation` work as for any task. Its outcome is a boundary-valid reply
(`Recipient::Repeated`), a safe failure, a cancellation, or `ActorTerminated` when termination
prevented the turn (E.2). Ordinary replies use the repeated-observation protocol. An ownership
transfer in a reply uses the transfer-result protocol: `request: aSymbol withArguments: anArray
transferTo: aTransferReceiver` sets the record's `ResultMode::Transfer`, and the turn's
`TransferResult` is published into escrow for the requester exactly as a transfer-mode child's
(`Executor::assemble_transfer`), slice A4.4.

#### D.2 Cancellation (§15.6)

`Task >> cancel` (and a `CancellationCapability` for the request) calls `request_cancel` as today
and then, for a record with `actor: Some(aid)`:

- **queued** (`Ledger::withdraw` finds it): the message is withdrawn — removed from the FIFO, its
  record settled `Cancelled` (the `CancellationDescription` allocated before the zone), its queue
  slot handed off (B.5). A withdrawn message never starts, and turns keep acceptance order among
  the rest (§15.3);
- **active**: delivery is cooperative, as for any child (the request word plus a wake);
- **terminal**: a no-op for the principal (§8.11.8).

Cancellation never undoes accepted transfers, published turn effects or other turns (§15.6):
transferred inputs stay actor-owned (§15.8).

### E. Lifecycle

#### E.1 Spawning

`Actor spawn: aBehaviourClass` and `Actor spawn: aBehaviourClass with: anActorSpec` (corpus
choices) call `actorSpawn`: validate the spec (an `ActorSpec` value: `name`, `capacity` (nil:
unbounded), `admission` (`#reject` or `#wait`), `pool`, `priority`, `reporter`, `arguments`
(deeply shareable)), reserve an actor and one child record, create the home region, allocate the
reference and the control, accept the actor and its **init message** (`KIND #init`: the init turn
performs `aBehaviourClass newActorBehaviour: arguments`, default `^ self new`, and the result
becomes `ActorRecord.behaviour`), start the init turn, answer the `ActorControl`. Messages accepted
before the init turn ends queue behind it (§15.3). An init failure closes the actor (E.2) and is
reported. `actorSpawn` is independent creation: refused in a transaction.

#### E.2 Closing and termination (§15.7, §15.8)

`ActorControl >> close` — by its principal, or by a turn of the actor itself through `Actor
currentControl` — calls `actorClose`, which linearizes `Closing` under the actor's lock (sends
racing with it are ordered against that point, §15.7) and then performs the steps of §15.7:

1. new sends fail `ActorUnavailable` (B.2 step 1), and the pending senders are woken to learn it;
2. queued messages never start: they are drained from the FIFO;
3. the active turn's cancellation is requested (the closing turn's own, for a self-close);
4. drained requests settle `Failed` with one shared `ActorTerminated` description (allocated
   before the zone);
5. drained one-way messages are reported to the reporter as `#discarded` reports (selector only,
   no arguments);
6. the active turn settles as usual (descendants and borrows are M4's);
7. the turn end of C.4 establishes `Terminated` (immediately when no turn was active).

A noncooperating turn delays step 7 (§15.7). After termination the actor's identity stays valid,
sends fail before acceptance, its regions stay `Domain::Actor(aid)` with nobody holding turn
authority (collected when unreachable), and a supervisor gains nothing (§15.8). *Amended in M4
slice 0: the record itself is reclaimed once nothing in the runtime refers to it, and all of this
holds after that as before.*

### F. Diagnostics (§31.1; F-34.3-117)

#### F.1 `RuntimeDiagnostics actors`

An Array of read-only records `{ name. state. activeTurn. queued. capacity. pendingSenders.
turns. failures. referenceHash }`: `activeTurn` is the active turn's pid or nil; `referenceHash`
the identity hash of the actor's reference (§31: no table index is exposed). Counts only — never
contents (§31.1). *Amended in M4 slice 0: one record per actor whose record exists, in spawn
order; the reclaimed ones are counted by `RuntimeDiagnostics actorCounts`, not listed.*

#### F.2 `RuntimeDiagnostics waitChains`

An Array of chains, each `{ edges. cycle }` with `edges` an Array of `{ pid. actor. waitKind.
request. target. targetPid. known }`:

- `pid` the waiting process, `actor` the name of the actor whose turn it is (or nil);
- `waitKind` the `WaitReason` kind;
- for `WaitReason::Future(idx)` with `Ledger::actor_of(idx) = Some(b)`: `target` b's name,
  `request` `#queued` or `#active`, `targetPid` b's active turn (`known: true`); for a future of an
  ordinary child: its producer pid (`known: true`);
- for `WaitReason::Mailbox(b)`: `target` b's name, `request` `#pending` (`known: true`);
- for `Service`, `Sleep`, `Checkpoint` and lease waits: `known: false` with the kind only
  (§31.1: "must distinguish known edges from inferred or unknown dependencies").

A chain follows each waiting process through known edges; `cycle` is true when it returns to a
process or actor already on it — e.g. A's turn waits for a request to B whose active turn waits for
a request queued behind A's turn. Under the parallel executor the snapshot is taken inside a world
stop; in reference mode directly. The reference executor's deadlock report names actor cycles in
the same terms ("deadlock: actor 'A' (turn 12) waits for #ping to 'B' (active, turn 15); 'B'
waits for #pong to 'A' (queued behind turn 12)"). Wait-chain inspection is diagnostics: it grants
no access to actor contents, exposes no resumable turn context and resolves nothing (§31.1).

### G. Primitives (`mt-facilities::actors`, joined to the registry after the kernel table)

"Signals" means the primitive raises the named exception before any effect (ADR-011 C.4).

| Name | Corpus | Semantics | Signals | Effect |
|---|---|---|---|---|
| `actorSpawn` | `Actor class >> privateSpawn: aClass spec: anActorSpecOrNil` | E.1 | `TransactionEffectError`, `InvalidArgument` (spec), `ResourceExhausted` | independent creation |
| `actorSend` | `ActorReference >> privateSend: aSymbol arguments: anArray kind: aSymbol` (and `privateRequest:arguments:transferTo:`) | B.2–B.5 | `TransactionEffectError`, `ActorUnavailable`, `MailboxFull`, `BoundaryViolation`, `TransferStateError`, `OwnershipError`, `ResourceExhausted` | independent creation (parks in `Wait` admission) |
| `actorClose` | `ActorControl >> close` | E.2; terminal actor: no-op | `OwnershipError` (not the principal or the actor's own turn), `TransactionEffectError` | authority |
| `actorState` | `ActorReference >> state` | `#accepting`, `#closing`, `#terminated` | never | process state |
| `actorName` | `ActorReference >> name` | the spawn name or nil | never | immutable read |
| `actorControlReference` | `ActorControl >> reference` | the reference; principal only | `OwnershipError` | process state |
| `actorCurrent` | `Actor class >> current` | the running turn's actor reference, or nil outside a turn | never | process state |
| `actorCurrentControl` | `Actor class >> currentControl` | a fresh `ActorControl` owned by the running turn's process; inside a turn only | `OwnershipError` | authority |
| `actorsSnapshot` | `RuntimeDiagnostics class >> actors` | F.1 | never | diagnostics |
| `waitChainsSnapshot` | `RuntimeDiagnostics class >> waitChains` | F.2 | never | diagnostics |

`taskCancel`, `cancellationCancel` and `processesSnapshot` change as D.2 and F describe;
`regionCreate` and `unit_define` as A.3. New `FaultOperation`s: `ActorSpawn`, `ActorSend`,
`ActorTurn`. New runtime-internal checkpoints: `#actorSendBeforeAcceptance`, `#actorAccepted`,
`#actorTurnStarted`, `#actorTurnEnded`, `#actorClosing`.

### H. Persistence: idle actors in the image (ADR-014 §5, assumption A7)

- **Quiescence.** An image is saved only when every actor is idle — no active turn, an empty
  queue, no pending sender — and no other process remains (A7). `manytalk build` runs the executor
  to quiescence after `Smalltalk bootstrap` (`Executor::run_all`), so the init turns of boot-spawned
  services have run, and refuses to save otherwise ("actor 'X' is not idle").
- **The actor table is persisted root 1** (root 0 stays the value-domain state): a
  runtime-protected Array with one entry per actor `{ reference. behaviour. regionTags. state.
  capacity. admission. pool. band. name. reporter. environment }`. The saver builds it from the
  ledger; `open_image` rebuilds the actor table from it.
- **Tags survive the save.** Objects carry their region's subdivision tag in H1, so the actor
  regions are recreated with the same tags: `AuthorityTables::restore_region(Domain::Actor(aid),
  root_tag)` grows the subdivision table to the tag, filling gaps with retired subdivisions that
  belong to no region. M3 persists root subdivisions only; a save refuses an actor region with
  registered subregions or ranges.
- **Layout version 3** (`RUNTIME_LAYOUT_VERSION`): the well-known classes 50–57, the layouts of A.1
  and persisted root 1. ADR-016's FORMAT bit 14 is a header change of its own; if the two land in
  one integration they share the bump, otherwise the later one takes the next number (ADR-005).
  `manytalk inspect` prints the actors of an image.
- *Amended in M4 slice 0 (layout version 4): root 1 carries the idle accepting actors only, each
  named by its reference's id; root 2 adds the actor table's slot marks, so ids a saved object
  keeps never name a later actor; terminated actors do not travel.*

### I. The `Kernel-Actors` package (corpus; WS-A4)

- `ActorReference` (protocol object): `send:`, `send:with:`, `send:with:with:`,
  `send:withArguments:`, `request:`, `request:with:`, `request:with:with:`,
  `request:withArguments:`, `request:withArguments:transferTo:`, `name`, `state`, `isAccepting`,
  `printOn:`. `ActorControl` (owner-bound): `reference`, `close`, `state`. `Actor` (class side):
  `spawn:`, `spawn:with:`, `current`, `currentControl`. `ActorSpec` (value class): `name:`,
  `capacity:`, `admission:`, `pool:`, `priority:`, `reporter:`, `arguments:` composed by a
  cascade (`ActorSpec build: [:s | s name: 'ledger'; capacity: 16; admission: #wait]`), like
  `CapturePlan build:`. `ActorMessage` (`runOn:`), `ActorFailureReport`, the exceptions
  `MailboxFull`, `ActorUnavailable`, `ActorTerminated`. `Object class >> newActorBehaviour:`.
- Class comments document §15.9's two safe compositions — the correlation-identifier pattern
  (§15.9.2) and the independent coordinator (§15.9.3) — and the distinction of §15.9.5
  (acknowledgment, the initiating turn's result, a later completion notification).
- `Kernel-Tests` gains `ActorTest` (protocol, both executors, in the soak).

### J. System services as actors (ADR-014 §5; WS-E4)

- **`Transcript`.** The service is an actor whose behaviour (`TranscriptService`) owns the buffer
  and the subscribers (actor references and `SharedQueue` references) and writes the host device
  (`transcriptWrite`). The `Transcript` global stays a `TranscriptStream` bound by the image
  builder and sealed (ADR-014); its `show:`, `cr`, `tab`, `nextPutAll:` forward as one-way sends
  to the service reference, kept in a sealed class-side variable set by `bootstrap`. Output is
  asynchronous and ordered per sender (§15.3); the CLI drains the service before reading the
  device (`run`, `test`, `serve`), and `Transcript flush` becomes a request that answers when
  everything before it has been written. The web fan-out subscribes each session's `SharedQueue`
  with the service, replacing the acceptor's `transcriptTake` loop; whether `transcriptTake`
  stays for host-side output is WS-E4's decision, recorded in ADR-008.
- **`SystemChangeNotifier`.** An actor publishing immutable change records (class, selector,
  kind, code-modification epoch) to subscribed actors and queues; the corpus code-modification
  methods send it one-way `#changed:` after the primitive succeeded.
- **The web listener.** `HttpServer` becomes the behaviour of a listener actor: one turn runs
  `serveOnce` and ends by sending itself `#serveNext` (a later-message continuation, §15.9.4), so a
  `#stop` message is served between two slices. **Clean stop** (ADR-008, assigned to M3):
  `manytalk serve` sends `#stop` when standard input reaches end of file or reads a `stop` line
  (a host-side send, `Executor::send_to_actor`), and the tool operation `server.stop` does the
  same from the page; `stop` runs `shutDown` (cancels the connection tasks, closes the listener)
  and then closes its own actor through `Actor currentControl`.
- **Actor inspector.** Tool operations `diag.actors` and `diag.waitChains`, labelled diagnostics,
  shown in a new Actors section of the processes tool, with cycles highlighted.
- **`SharedDictionary`** (ADR-011, assigned to M3): the single-writer discipline stays a
  convention; `Kernel-Actors` documents the actor-owned dictionary as the multi-writer pattern
  (requests to an actor that owns an ordinary `Dictionary`) — open question 10.

### K. ADR-016 beside M3

- `Recipient::Actor` runs the same engine, so ADR-016's reference-free mark (FORMAT bit 14) lets
  reference-free arguments pass without the walk; no actor code depends on it.
- A turn's failure is encoded by the trusted encoder like a child's, so `#projection` fields reach
  the requester and the reporter as `ProjectedDescription` values, which cross every boundary.
- The two layout changes share or chain their version bump (H).

### L. Tests and the stage-3 gate

| Row | Form | Package | Assertion |
|---|---|---|---|
| F-34.3-007 | SUnit, both executors | `Conformance-Actors` | a turn waiting on a future keeps exclusion: a message accepted meanwhile starts only after `#actorTurnEnded` of the first turn (checkpoint log in a `SharedStorage`) |
| F-34.3-113 | SUnit, script | `Conformance-Actors` | a turn parked on a request to another actor keeps exclusion: `RuntimeDiagnostics actors` shows it active with the later message queued until it ends |
| F-34.3-114 | SUnit, both executors | `Conformance-Actors` | a requester waiting on a queued request is never helped into it; a cycle A→B→A neither starts a second turn of A nor runs B's request on A's process; cancellation of one request breaks the cycle through its protocol (§15.9.1) |
| F-34.3-115 | SUnit | `Conformance-Actors` | a later-message continuation runs in a fresh process: other pid and `Process` identity, no handler of the earlier turn catches its signal, default process-local value, no dynamic binding of the earlier turn |
| F-34.3-116 | SUnit | `Conformance-Actors` | a future created in a turn cannot capture actor-owned state (`BoundaryViolation`/`InvalidCapture`) and fails with `OwnershipError` on a retained alias; a coordinator given the reference and shareable data completes the §15.9.3 pattern |
| F-34.3-117 | SUnit, both executors | `Conformance-Actors` | the A↔B cycle appears in `RuntimeDiagnostics waitChains` with `cycle` true, both actors, the request states and retained exclusion; unknown edges are marked |
| F-34.3-118 | SUnit | `Conformance-Actors` | the §15.9.2 completion handler revalidates the correlation identifier and a version changed by an intervening turn |
| C-6-007 | SUnit | `Conformance-Actors` | a `Reject` mailbox of capacity 1, full: a send carrying a `TransferResult` signals `MailboxFull`; the sender still owns the region and can unseal the unit; `ledgerCounts` unchanged |
| C-6-008 | SUnit, script (one method per order) | `Conformance-Actors` | a waiting send: cancellation first → unaccepted, no transfer, reservations released; acceptance first → the `Task` is established, then cancellation is delivered to the sender and the message still runs |
| C-6-009 | SUnit, script | `Conformance-Actors` | two senders waiting for capacity; `close`: both get `ActorUnavailable`, nothing transfers, queued requests fail `ActorTerminated`, a queued one-way message is reported `#discarded` |
| E-33.6-06 | example + narrative | `Examples-ProgrammingModel`, `docs/understand/programming-model/` | the cycle shown by diagnostics and broken by cancellation, then the correlation-identifier composition that avoids it |

M2 rows with an actor leg run again: F-34.3-146 (an actor-owned reference rejected at a boundary,
`ActorOwned`) and, optionally, F-34.3-030's in-image claim/abandon race across actor turns (ADR-011
I). The Rust side adds `mt-ledger` tests for the actor table (acceptance order, hand-off,
withdrawal, closing, allocation-free termination settlement under the `NoAllocZone` guard) and an
`mt-authority` test for turn authority.

The stage-3 gate is the stage-2 gate of `docs/maintain/conformance.md` with `--stage 3`:

```sh
python3 tools/conformance_results.py build/results.json build/results-fi.json build/rust.json \
    build/results-soak.json build/results-fi-soak.json --stage 3 --require-mode reference,parallel \
    --require-soak 1000
```

The soak selection adds `--filter Conformance-Actors --filter ActorTest`
(`Examples-ProgrammingModel` is already in it). `conformance/stage3-plan.toml` and a
`tools/stage_plan.py --stage 3` (generalising `stage2_plan.py`) keep the plan and the matrix in
step.

### M. Streams, rounds and slices

**Round 1.**

- **WS-A4, actor core** (main tree): `mt-core` (layouts, well-known classes, layout version 3,
  `FaultOperation`s), `mt-ledger` (actor table, `ChildRecord.actor`, capacities), `mt-authority`
  (`AuthorityContext.actor`, `check`, structural checks, `Recipient::Actor`, `transfer_to`,
  `restore_region`), `mt-interp` (`start_turn`, executor turn end, wait chains, deadlock report,
  `taskCancel`), `mt-facilities::actors` (G), `mt-boot` and `manytalk` (persisted root 1, build
  drain, `inspect`, `--ledger-actors`, `Executor::send_to_actor`), `corpus/Kernel-Actors`,
  `Kernel-Tests/ActorTest`, `corpus/PRIMITIVES.md`, rustdoc, ADR-002/003/005/015 notes. Slices,
  each landing green (`scripts/check.sh`, both suites):
  - **A4.0 vocabulary**: layouts, ids, the actor table, `AuthorityContext.actor`, the corpus
    skeleton with failing primitives, unit tests.
  - **A4.1 spawn, one-way sends and turns** (reference executor): `actorSpawn`, `actorSend`
    without capacity or envelopes, `start_turn`, turn end, exclusion, `Actor current`, reporting →
    F-34.3-007, F-34.3-113, F-34.3-115 green in reference mode.
  - **A4.2 requests and cancellation**: the `request:` family, `Task` reuse, withdrawal versus
    cooperative cancellation → F-34.3-114, F-34.3-116.
  - **A4.3 mailboxes and lifecycle**: capacity, `Reject`/`Wait`, hand-off, closing and
    termination → C-6-007 to C-6-009 without envelopes.
  - **A4.4 transfers**: envelopes accepted inside a stop, `request:…transferTo:` → the transfer
    legs of C-6-007 to C-6-009.
  - **A4.5 diagnostics**: `actorsSnapshot`, `waitChainsSnapshot`, the deadlock report → F-34.3-117.
  - **A4.6 persistence**: persisted root 1, `restore_region`, build drain, save refusal, `inspect`.
  - **A4.7 parallel**: the new tests under `--parallel`, `MANYTALK_GC_STRESS`, the soak; the H5
    notes of ADR-015.
- **WS-V, ADR-016 §2–3** (worktree): unchanged from ADR-016; coordinates the layout bump (H).

**Round 2** (from A4.3 on):

- **WS-D3, stage-3 conformance**: `corpus/Conformance-Actors` (the ten rows), E-33.6-06 with its
  narrative (`Examples-ProgrammingModel`, `docs/understand/programming-model/`), `conformance/stage3-plan.toml`,
  `tools/stage_plan.py`, the soak selection and the gate in `docs/maintain/conformance.md`.
- **WS-E4, services and tools**: `corpus/System` (`TranscriptStream`, `TranscriptService`,
  `SystemChangeNotifier`), `corpus/Web-Server` (`HttpServer` as listener behaviour, stop),
  `corpus/Web-Tools` (`diag.actors`, `diag.waitChains`, `server.stop`), `web/` (Actors section),
  `manytalk serve` (standard-input stop), `docs/use/web-tools.md`, ADR-008 and ADR-014 notes,
  `SECURITY.md` if the protocol changes.

**Round 3** (integrator): merge, the 1000-seed soak with the extended selection, the stage-3 gate
over both executors, the browser checks, and M3's close in README, roadmap and CHANGELOG.

## Consequences

- An actor costs a table record, a home region and two objects; a message costs a child record, a
  message object and — when its turn starts — a process, about what a future costs today (ADR-011
  Evidence, M2 exit: about 3.9 µs per future on one worker). Fine-grained work belongs in M4's
  parallel collections, not in per-message actors.
- Exclusion is structural, not a scheduler rule: a queued message has no process, so no scheduling
  decision can start it early. The price is that a self-request or a request cycle deadlocks, which
  diagnostics name but nothing resolves (§13.1, §15.9.1).
- Turn authority reuses the barrier: `check` gains one arm, the fast path is unchanged, and a
  turn's caches are fresh by construction.
- Service output becomes asynchronous; the CLI drains the `Transcript` service at exit and around
  tests, and code that relied on immediate device output uses `Transcript flush`.
- Images may now carry idle actors; the save path checks quiescence and the loader recreates the
  actor regions under their original tags.

## Implementation notes (WS-A4, round 1, 2026-10-18)

The actor core lands slice by slice on the WS-A4 branch. Each slice records what it built and
every departure from the sections above, with its reason.

### A4.0 vocabulary

- **`mt-core`**: `RUNTIME_LAYOUT_VERSION` 3; the well-known classes 52–59 (50–57 until the merge
  of main before A4.3 brought ADR-016's 50–51; the integrator note in A.1); the layouts
  `actor_reference`, `actor_control`, `actor_message`, `actor_failure_report`, `actor_spec` and
  `actor_table_entry` (persisted root 1, H); the `FaultOperation`s `ActorSpawn`, `ActorSend`,
  `ActorTurn` (the corpus symbols `#actorSpawn`, `#actorSend`, `#actorTurn`).
- **`mt-ledger`** (`actors` module): the actor table of A.2 with its unit tests — acceptance
  order behind one active turn, rejecting capacity, the FIFO hand-off, withdrawal, closing, the
  allocation-free settlement of drained records, tracing. `ChildRecord.actor`,
  `Capacities::actors` (default 4096, `--ledger-actors`).
- **`mt-authority`**: `AuthorityContext.actor` and `for_turn`, the `check` arm, `Principal` for
  the structural checks (ADR-002 amendment), `Recipient::Actor`, the boundary kinds of the actor
  classes. The interpreter's region primitives, `transferUnitDefine`, `transferResultCreate` and
  the claim use the principal, so a turn's regions and claims are its actor's.
- **`mt-process`**: `Process.turn`.
- **Corpus**: the package `Kernel-Actors` with the classes of I (`ActorReference`,
  `ActorControl`, `Actor`, `ActorSpec` with `ActorSpecBuilder`, `ActorMessage`,
  `ActorFailureReport`, `MailboxFull`, `ActorUnavailable`, `ActorTerminated`, `Object class >>
  newActorBehaviour:`) and `RuntimeDiagnostics class >> actors`, `waitChains`; every primitive of
  G registered in `mt_facilities::PRIMITIVES` (38 entries) as a primitive that fails into its
  method body, documented in `corpus/PRIMITIVES.md`.

Departures:

- **`ActorInit` has no `region`.** The home region's domain names the actor id, which exists only
  once the actor is accepted; `accept_actor` answers the id and the spawner creates the region and
  records it (`Ledger::add_actor_region`) before the reference leaves the primitive, so nobody can
  observe the actor without its region.
- **`accept_message` takes the message kind and the sender** instead of `waited: bool`: a sender
  holds a hand-off when the record lists its pid (`ActorRecord.handed`), which also covers a woken
  sender that holds at `#actorSendBeforeAcceptance` before it re-executes; `Queued` carries the
  kind so that closing tells drained requests from one-way messages without a record lookup.
  `register_pending` and `release_sender` complete B.5: a sender that gives up — refused,
  cancelled while it waited, or settled — returns its hand-off, which passes to the next pending
  sender (a small pid → actor index makes the check one atomic load when nobody waits).
- **`ActorRecord.active` holds the whole `Queued` message**, not `(ChildIdx, Pid)`: the message
  object stays a ledger root from acceptance until the turn ends, so turn start needs no extra
  rooting.
- **One more primitive, `actorMessageRun`** (`ActorMessage >> privateRunOn:`): the entry method
  `runOn:` of C.5 performs the message, whose selector and arguments are runtime-protected; the
  primitive is the flat re-dispatch of `performWithArguments` over them.
- **`#actorTurnStarted` and `#actorTurnEnded` are arrived at by the turn process itself**, in
  `ActorMessage >> runOn:` (the latter in an `ensure:` block after the method and its cleanups),
  rather than inside `start_turn` and after the turn end: a hold there must park the turn's
  process, which `start_turn` is still creating and which no longer exists after its settlement
  — the same reason `#childAccepted` is reached from the façade (ADR-011 A.1 rule 5). The pass
  order shows exclusion all the same: a later turn's `#actorTurnStarted` follows the earlier
  turn's `#actorTurnEnded`.

### A4.1 spawn, one-way sends and turns

- **`mt_interp::actors`** holds the machinery the executor and the primitives share: the
  `ActorSymbols` (resolved from the image, interned before an acceptance when missing), the
  message objects, `start_turn` (C.1), `finish_turn` (C.4), `close_actor` (E.2, completed in
  A4.3), `report` (C.6) and `deliver_actor_message`, the runtime-side one-way send that reports
  and host-side sends use. `Executor::settle` applies the turn rules at result assembly (the init
  turn's result becomes the behaviour, a one-way turn's result is not validated) and calls
  `finish_turn` after settlement proper.
- **Primitives**: `actorSpawn`, `actorSend` (one-way and request), `actorState`, `actorName`,
  `actorControlReference`, `actorCurrent`, `actorCurrentControl`, `actorMessageRun`.
- **`Executor::send_to_actor`** (J's host-side send) is in: cheap on top of
  `deliver_actor_message`, so WS-E4's clean stop of `manytalk serve` has its entry point.
- **Tests**: `Kernel-Tests.ActorTest` (11 tests: spawn and reference identity, acceptance order,
  F-34.3-007's waiting turn, F-34.3-113's turn parked on another actor (without the diagnostics
  leg, A4.5), F-34.3-115's later-message continuation, `Actor current`, argument admissibility,
  spec validation, reporting, request replies, init failure), green over 200 reference seeds and
  100 parallel seeds and under `MANYTALK_GC_STRESS` in both executors; `mt-interp`'s executor
  tests for turn order and `send_to_actor`; `mt-authority`'s turn-authority test.

Departures:

- **The primitives are implemented in `mt_interp::actors`** and only registered by
  `mt-facilities::actors` (G placed them there): turn start and turn end are the executor's,
  which is below the facilities crate, and the primitives share the message construction and the
  interpreter's rooting helpers with them.
- **Requests already work in A4.1** (the reply `Future` and its `Task`, whose `PERMISSIONS` is 0
  so `priority:` is refused): the request path differs from a one-way send only in its handles.
  Cancellation and withdrawal are A4.2's.
- **A turn's process is named after its actor**, and its `Process` object is allocated in the
  actor's home region: `RuntimeDiagnostics processes` shows the turns of an actor under its name,
  and a script may bind a checkpoint to an actor's turns as a role (ADR-011 A.1).
- **The default reporter is the transcript device.** The `Transcript` service actor is WS-E4's;
  until it exists, a report of an actor without a reporter is one line written to the host's
  transcript device (`actor 'name': #selector failed: Tag: text`), which is where that service
  writes. A reporter that is the failing actor itself drops the report and counts it.
- **The turn end runs before the settled turn's slot is forgotten.** Materialising the next turn
  allocates, which may park the worker at a world stop; a deadlock check confirmed in that stop
  (parallel mode) found only the waiting requester — the finished turn's slot already forgotten,
  the next one not yet spawned — and reported a false deadlock, which `MANYTALK_GC_STRESS=3`
  under `--parallel` reproduced within forty seeds. With the slot still `Running` the check sees
  progress.
- **A turn that cannot be materialised because of a broken layout** settles its message with a
  minimal `VmFault` failure and the actor goes on with the next message, as for a denied
  allocation (X-27.6.10-02); an actor never keeps an active turn that exists nowhere.
- **`actorSpawn` validates the name and the arguments** with `Recipient::Actor` of a placeholder
  id: the id exists only at acceptance, and the verdicts do not depend on it.

### A4.2 requests and cancellation

- **Requests** (built in A4.1) answer a `Task` whose principal is the requester and whose
  `PERMISSIONS` is 0, so `priority:` signals `OwnershipError` (§13.3); the reply is validated for
  repeated sharing like a future's result, so an actor-owned reply fails the request with a typed
  `BoundaryViolation` and the actor stays available.
- **Cancellation** (D.2) is `Interpreter::cancel_record`, which `taskCancel` and
  `cancellationCancel` share: a request whose turn has not started is withdrawn — the
  `CancellationDescription` is allocated first, outside every zone, then `Ledger::withdraw`
  removes the message under the actor's lock and hands its slot to a waiting sender, and the
  record settles `Cancelled` — so it never starts and the others keep acceptance order; a request
  whose turn is active is cancelled cooperatively as a child is (the record's word, a wake); a
  terminal one is a no-op. A message whose turn starts between the check and the withdrawal falls
  through to the cooperative path.
- **Tests**: `ActorTest` gains eight: no scheduling permission, inadmissible replies, withdrawal
  of a queued request, cooperative cancellation of an active one, F-34.3-114's requester never
  helped into a queued request and its A→B→A cycle broken only by cancelling the request that
  keeps A's turn waiting, F-34.3-116's captures refused in a turn (`BoundaryViolation` for the
  behaviour and an actor-owned binding, `InvalidCapture` for an unnamed cell) and the independent
  coordinator of §15.9.3 completing through a later message. F-34.3-116's retained-alias leg
  needs a transfer into the actor and lands with A4.4. 19 tests, green over 300 reference and
  200 parallel seeds and under `MANYTALK_GC_STRESS` in both executors.

Departures and findings:

- **The origin of a withdrawn request's `CancellationDescription`** is the message's pid (the
  logical process identity fixed at acceptance), not the canceller's: the description describes
  the cancelled obligation. A `CancellationCapability` issued for a queued request records the
  target hash 0 — no `Process` exists before the turn starts (Companion §2.2 makes the pid the
  identity until then).
- **Actor records and long runs (open question 4).** Records are never freed, so the table's
  default capacity of 4096 is the number of actors a session can ever spawn: `ActorTest` over
  300 seeds spawns about 23 actors per seed, 6 900 in all, and exhausts it (`ResourceExhausted`
  from `Actor spawn:`).
  The default is kept; a soak passes `--ledger-actors` (100 000 for the runs above, about 300
  bytes of record each plus the behaviours they keep reachable). Question for the administrator:
  reclaim idle actors whose reference is unreachable — the weak reference of open question 4 —
  before the services of WS-E4 make `manytalk serve` spawn actors per connection.

### A4.3 mailboxes and lifecycle

- **Capacity** (B.2 step 3) before the reservation: a full rejecting mailbox signals
  `MailboxFull` (`Ledger::has_room`); a full waiting mailbox registers the sender under the
  actor's lock (`register_pending`) and parks it on `WaitReason::Mailbox` with no record,
  reservation or transfer. Acceptance (step 7) revalidates and, refused for capacity, refuses or
  parks the same way, or retries at once when a slot freed meanwhile.
- **The hand-off** (B.5): a queued message leaving the queue (turn start, withdrawal) hands its
  slot to the oldest waiting sender, who is woken and admitted past senders that did not wait. A
  sender gives a slot back when it is refused (`refuse_send`, every pre-acceptance refusal of
  `actorSend`), when a cancellation is delivered at the `Resend` of its wait, before the unwinding
  begins (`Interpreter::withdraw_wait`; a cleanup may send and wait anew), and when its process
  settles (`Executor::settle`) — each `Ledger::release_sender`, one atomic load while no sender
  waits anywhere.
- **Closing** (E.2): `actorClose` checks the principal or the actor's own turn, refuses a
  transaction, arrives at `#actorClosing`, then `Interpreter::close_actor` linearizes `Closing`,
  wakes the waiting senders (their reissued sends fail `ActorUnavailable`), settles drained
  requests `Failed` with one `ActorTerminated` description (a fresh exception encoded by the
  trusted encoder in the closer's context, before the zone), settles drained one-way messages
  and reports them `#discarded`, and requests the active turn's cancellation; the turn's end
  establishes `Terminated`. A failed init turn closes through the same path with the settled
  turn's process as the allocation context.
- **Tests**: `ActorTest` gains seven — C-6-007 (rejecting mailbox, ledger unchanged), FIFO
  admission of waiting senders, C-6-008's two orders (cancellation first: nothing accepted and
  no record left; acceptance first, forced with a script holding the sender at `#actorAccepted`:
  the message runs), C-6-009 (two waiting senders, a queued request and a queued one-way
  message, the active turn), a turn closing its own actor, an idle actor terminating at once —
  26 tests, green over 300 reference and 400 parallel seeds and under `MANYTALK_GC_STRESS` in
  both executors; a ledger test for the hand-off below.

Departures and findings:

- **A started message hands its slot on.** B.5 hands a slot off when a queued message leaves
  the queue. A woken sender whose message finds the actor idle starts it at once and takes no
  queue slot, so the slot handed to it is free again; without passing it on, the next waiting
  sender waited beside an empty mailbox forever (`--parallel`, seed 22 of 200). `accept_message`
  now hands such a slot to the next waiting sender (`Accepted::Start(queued, wake)`), and a
  sender still registered as pending that is accepted leaves the pending list.
- **One-way messages drained by closing settle `Cancelled`**: their records have no handle, so
  the outcome is unobservable; the report to the reporter is what §15.7 step 5 asks for.
- **A self-close cancels the closing turn** (E.2 step 3 as written): the transition requests the
  active turn's cancellation, the closing turn's own, which its next send delivers — code after
  `Actor currentControl close` in the same method does not run past its next cancellation
  point. A service that stops itself closes last (J).

### A4.4 transfer envelopes and transfer replies

- **Envelopes** (B.2 step 2, B.4): an argument that is a `TransferResult` is checked at step 2
  (`check_envelope`: the sender's principal owns the region, the unit seals it outside escrow)
  and exempt from the argument validation; at step 7 `accept_with_envelopes` stops the world,
  revalidates every envelope from the accepted message's own argument copies, validates each
  unit's root graph with `Recipient::Transfer { unit, recipient: Domain::Actor(aid) }`, accepts
  the message and moves every region with the new `AuthorityTables::transfer_to` (still sealed,
  recorded in the actor's regions) — all or none, nothing allocated in the stop. After the stop
  the sender's caches and the parked processes' are flushed, so a retained alias faults.
- **Transfer replies** (D.1): `privateRequest:arguments:transferTo:` binds the requester's own
  pending receiver to the request's record (`ResultMode::Transfer`, `bind_producer` after
  acceptance); the turn's process carries the endpoint, and `Executor::assemble_transfer`
  publishes its `TransferResult` into escrow exactly as for a transfer-mode child, with the
  ownership and escrow checks taken by the turn's principal. A request settled without a turn
  (withdrawn, drained by closing, denied at turn start) fails or cancels its endpoint
  (`Interpreter::end_endpoint`), so the claimer learns it.
- **Tests**: `ActorTest` gains seven — an envelope moving into the actor (the turn reads,
  changes and unseals it; the sender's alias faults), all-or-none with a dissolved second
  envelope, C-6-007's transfer leg (MailboxFull, the sender keeps and unseals its unit, the
  ledger unchanged), C-6-008's (a cancelled waiting sender transfers nothing), C-6-009's (senders
  waiting with envelopes keep their units when the actor closes), the transfer reply claimed by
  the requester, and F-34.3-116's retained alias (a coordinator created in a turn keeps no
  authority over the unit it sent). 33 tests, green over 300 reference and 400 parallel seeds
  and under `MANYTALK_GC_STRESS` in both executors; `mt-authority` tests for `transfer_to`.

Departures:

- **The boundary engine descends into an actor-owned unit in transfer mode**, as it does for a
  process-owned one (D.2 of ADR-011): a turn publishing a transfer reply validates its unit's
  internal references with `Recipient::Transfer`, which rejected every reference into the
  actor's region as `ActorOwned` before.
- **`transfer_to` takes the principal** and checks ownership itself, beside the seal, so the
  acceptance's last check and the move are one table operation.
- **One envelope per unit and message**: a message naming the same unit twice is refused with
  `TransferStateError`.
- **A transfer reply answers the `Task`**, whose observation completes with `nil` — the
  convention of `Task execute:transferTo:` (ADR-011 notes, WS-D) — and the result moves through
  the receiver's one-shot claim.

### A4.5 diagnostics

- **`mt_interp::actor_diagnostics`** holds the diagnostics of F: `Scheduler::wait_edges` answers
  every parked process's `WaitReason` and turn actor (pid order); `wait_chains(ledger, sched,
  heap)` turns each into a `WaitEdge` — a `Future` or a `Claim` whose producer is an actor's
  message (`Ledger::actor_of`) is a request edge (`#active` when it is the actor's active turn,
  `#queued` when it waits in the queue, `targetPid` the active turn either way), a `Future` or a
  `Claim` of an ordinary child points at its producer, `Mailbox(b)` is `#pending` on b's active
  turn, every other wait is unknown — and walks the chains from every process nobody waits on,
  then through every remaining cycle, each process on one chain. Allocation-free, so it runs
  inside a world stop (`waitChainsSnapshot`) or the executor's quiescence.
- **`actorsSnapshot`** reads each record under its own lock after its row is allocated;
  `waitChainsSnapshot` interns the kind and request Symbols first and builds afterwards, the
  names re-read from the records after every allocation.
- **The deadlock report** (both executors) appends `; wait chains: ` and the F.2 phrases of every
  chain that involves an actor to the scheduler's report, e.g. "process 1 waits for #relayTo: to
  'A' (active, turn 4); actor 'A' (turn 4) waits for #ask: to 'B' (active, turn 5); actor 'B'
  (turn 5) waits for #yourself to 'A' (queued behind turn 4) (cycle)".
- **Tests**: `ActorTest` gains three — the actors snapshot (counts, capacity, the reference's
  identity hash, read-only rows), F-34.3-117's request cycle (one chain, a cycle, `#active` and
  `#queued` edges, the waiting actor keeping its active turn; cancelling the request breaks it),
  and an unknown edge (a turn waiting on a task held at a checkpoint) — and the exclusion and
  waiting-senders tests check the snapshot and their `#queued` and `#pending` edges; an executor
  test checks the deadlock text. 36 tests, green over 100 reference and 100 parallel seeds and
  under `MANYTALK_GC_STRESS` in both executors.

Departures:

- **A claim is a known edge**: F.2 lists futures and mailboxes; a `TransferReceiver` claim waits
  for its endpoint's producer — a child, or an actor's request turn for a transfer reply — and is
  followed the same way.
- **`targetPid` of a queued request or a waiting sender is the target's active turn** (the turn
  the wait is behind), nil when the actor has none.
- **The deadlock report keeps the scheduler's part** and appends the actor terms after `wait
  chains:`, so a report without actors is unchanged (the stage-2 traces and their checks).
- **Unnamed actors**: `actor` and `target` are nil for an actor spawned without a name (F names
  only names, and no table index is exposed); the deadlock text says "an unnamed actor (identity
  hash N)".
- **Terminated actors stay in `actors`**: the records live for the session (open question 4), so
  the snapshot lists them with state `#terminated`.

### A4.6 persistence

- **The build drains** (`Session::drain`): after `Smalltalk bootstrap`, `Executor::run_all` runs
  every remaining process — the init turns and messages of boot-spawned actors — to quiescence;
  work that cannot finish fails the build with the deadlock report.
- **`Interpreter::persist_actors`** (`mt_interp::actor_persistence`) refuses, before allocating, an
  actor that is not idle ("actor 'X' is not idle") or holds a region the image cannot carry, and
  builds root 1 — one `actor_table_entry` per actor in id order — and root 2, the authority marks
  `{ regionCount. nextTag }`; `mt_boot::save_heap` persists them after root 0. An image without
  actors is byte-for-byte what it was.
- **`Interpreter::restore_actors`**, called by `Session::open_with` before anything allocates,
  retires the saved region ids (`AuthorityTables::retire_regions`: `Domain::Discarded` regions; since
  2026-12-27 the mark alone, ADR-018 G.3),
  restores every actor region with its root tag in ascending order (`restore_region`, gaps filled
  with retired tags), retires the remaining saved tags (`retire_tags`) and rebuilds the records
  (`Ledger::restore_actor`). A retired tag belongs to no region (`NO_REGION`); `check` denies it.
- **`manytalk inspect`** prints `actors: N` and one line per actor ("'persisted' accepting, mailbox
  unbounded, 1 region").
- **Tests**: `Kernel-Tests` spawns one actor at boot (`ActorTestRecorder persisted`), so the
  kernel image carries an actor and every build and session drains, persists and restores it;
  `ActorTest >> testBootSpawnedActorTravelsInTheImage` uses it (37 tests); executor tests round-trip
  an idle and a terminated actor through `save_heap` and check both refusals; `mt-authority` and
  `mt-ledger` tests for the restore; the CLI test checks `inspect`. `Session::boot` re-reads its
  oops after creating the boot process (a GC point that `MANYTALK_GC_STRESS` builds exposed).

Departures:

- **Persisted root 2** (the authority marks) is new: every region id and tag the saving session
  issued is retired at the restore, so an id or tag a saved object carries (a stale descriptor,
  a retained alias into a region moved out) is never issued again. Restored regions therefore
  take fresh ids; only their tags are kept, as H says.
- **More regions are refused** than H names: besides registered subregions or ranges, a sealed or
  escrowed region and one made by `OwnedRegion create` (its descriptor and control name it by an
  id the restore does not keep) — so a turn's `TransferResult build:` region or a received
  envelope still sealed refuses the save. Question for the administrator: persist region ids and
  units instead?
- **A terminated actor travels without behaviour, reporter or regions**: its reference keeps it
  identifiable and every send fails `ActorUnavailable` as before the save.
- **A restored actor has no spawner** (`Pid(0)`): `actorClose` and `actorControlReference` now
  also require the control's principal to be the record's spawner, so a control saved in the
  image (it names its spawner's pid, which a later process may reuse) authorizes nothing; the
  actor's own turns may still close it.

### A4.7 parallel and the round's verification

- **Every new test runs under both executors**: `ActorTest` (45 tests, eight of them the
  review's regressions below) and `HandOverTest >> testActorTurnsHandOverTheBehaviour` under
  `manytalk test` and `manytalk test --parallel` (15 workers); the fault-injection build runs
  all 45 (`testDeniedInitTurnClosesTheActor` skips elsewhere).
- **H5** is described in ADR-015's notes; its visibility test is the one above: forty turns of an
  actor, each a fresh process on any worker, each checking every word and byte its predecessor
  wrote into the behaviour's Array before refilling it.
- **`MANYTALK_GC_STRESS`** in a debug build: `ActorTest` and the H5 test at every allocation
  (reference executor) and at every third (parallel executor, seeds 1–3); in the release build
  the envelope tests (`testRequestsWithEnvelopesWhileOthersAllocate`,
  `testTransferReplyMovesThroughTheReceiver`, `testEnvelopeMovesItsUnitIntoTheActor`) at every
  third and every seventh allocation over 36 parallel seeds each; the image builds under stress
  too.
- **Soaks**: the stage-2 selection plus `ActorTest` — 247 tests — over 200 seeds under the
  parallel executor (238 passed, the 9 fault-injection tests skipped; 107 s), the
  fault-injection build's 20 tests and the Rust rows over 200 seeds, and the stage-2 gate with
  `--require-mode reference,parallel --require-soak 200`: 87 of 87 rows. `ActorTest` and
  `HandOverTest` also ran over 300 seeds of the reference executor (49 passed, 1 skipped).

Finding: **a long session needs `--ledger-actors`** (open question 4). Actor records are never
freed and one `ActorTest` run spawns about forty actors, so a session running many seeds
exhausts the default 4096 records; the soaks pass `--ledger-actors 100000`, and the stage-3 soak
will need the same until terminated actors are reclaimed.

### Review fixes (A4.7; an independent review of A4.0–A4.5 at 981d9ec)

Four defects the reviewer confirmed with throwaway tests, three plausible ones, and three more
primitives with the pattern of finding 4 (the integrator's audit). Each fix carries a regression
test; the confirmed ones fail on the binary before the fix.

1. **A request's handle went stale across the envelope stop** (parallel only): `ChildInit` was
   built with the reply handle before `accept_with_envelopes` stopped the world, and leading the
   stop may park through another worker's collection. The handle is now read where the
   acceptance holds (`accept_bound`, inside the stop). Regression: `ActorTest >>
   testRequestsWithEnvelopesWhileOthersAllocate` under `--workers 6` and `MANYTALK_GC_STRESS=1`
   (it panicked in `mt-heap` and hung before the fix), and under `--parallel` with
   `MANYTALK_GC_STRESS` 3 and 7 over 36 seeds each (WS-D3 met the same panic independently).
2. **`close_actor` held the `#discarded` Symbol across allocations**: every report to a reporter
   actor allocates. The Symbol is looked up for each drained message. Regression: `ActorTest >>
   testClosingReportsEveryDiscardedMessage` under `MANYTALK_GC_STRESS=1` (a deterministic panic
   before).
3. **A denied init turn left the actor `#accepting` with its class as the behaviour**: the
   denial branch of `start_turn` settled the init message and went on. `prim_spawn` now starts
   the init turn through `start_init_turn`, which treats a denied start as an init failure
   (E.1): the message settles with a minimal failure, the failure is reported `#failed` and the
   actor closes and terminates. `materialise_turn` also refuses any non-init turn of an actor
   whose behaviour does not exist yet. Regression: `ActorTest >>
   testDeniedInitTurnClosesTheActor` (fault-injection build).
4. **Arguments Arrays were read without the barrier**: `actorSend` (step 2 and the copy at step
   5), `perform:withArguments:`, `BlockClosure >> valueWithArguments:`, `SafeCallable >>
   valueWithArguments:` and `ValueObject class >> fromFields:` read a caller-supplied Array with
   trusted reads, so a retained alias into a unit an envelope had moved into an actor still
   delivered the actor-owned contents (§4.2, §14.1). One helper, `primitives::read_arguments`,
   reads the elements through the barrier with the process's authority and the primitive
   signals `OwnershipError` before any effect. Regressions, one per selector: `ActorTest >>
   testSendArgumentsAreReadWithTheSendersAuthority`, `testPerformArgumentsAreReadWithTheCallersAuthority`,
   `testBlockArgumentsAreReadWithTheCallersAuthority`,
   `testSafeCallableArgumentsAreReadWithTheCallersAuthority`,
   `testValueFieldsAreReadWithTheCallersAuthority`.
5. **A transfer reply's producer was bound after the actor's lock was released** (plausible):
   a request queued behind a busy turn could start, fail and settle its endpoint on another
   worker first. `Ledger::accept_message_with` runs a `bind` closure inside the acceptance's
   critical section; the reply handles and the endpoint's producer are bound there.
   Regression: `mt-ledger`'s `bind_runs_inside_the_acceptance`.
6. **The reference's state cache could end wrong** (plausible): written after the actor's lock
   was released, `#closing` could overwrite `#terminated`. Nothing read it (`actorState` reads
   the record), so the cache is dropped: `actor_reference::STATE` stays `nil` (a departure from
   A.1's layout description). Regression: the executor's `idle_actors_travel_in_the_image`
   checks the slot after closing and restoring.
7. **The senders' index changed outside the actor's lock** (plausible): a late `note_sender`
   could overwrite a newer entry, and a cancelled sender then stayed in another actor's pending
   list for good. The index now changes only under the lock of the actor it names
   (`release_sender` peeks, locks that actor and confirms). Regression: `mt-ledger`'s
   `the_senders_index_follows_the_actor_a_sender_waits_at` (the property, made sequential).

The reviewer found sound: exclusion, FIFO acceptance and hand-off, wake-ups, envelope
all-or-none in one stop, exactly-once settlement, lifecycle linearization, turn authority, the
H5 hand-overs, the diagnostics' allocation-free stop and the tracing of the records.

## Implementation notes (WS-D3, round 2, 2026-10-18)

The stage-3 conformance stream branched from A4.5 (981d9ec). It wrote L's rows against the
protocol of sections B to G as landed and changed no runtime code. Every row passes as the
specification demands; under `MANYTALK_GC_STRESS` the parallel executor shows one defect of
A4.4 (the stale reply handle below, reported to WS-A4, not fixed here).

- **Tests.** `corpus/Conformance-Actors` proves each of the ten rows once: `ActorExclusionTest`
  (F-34.3-007, F-34.3-113, F-34.3-114), `ActorCompositionTest` (F-34.3-115, F-34.3-118),
  `ActorIsolationTest` (F-34.3-116 and the actor-exclusive leg of F-34.3-146),
  `ActorDiagnosticsTest` (F-34.3-117) and `ActorMailboxTest` (C-6-007 to C-6-009), 21 tests on the
  harness `ConformanceActorCase` and the behaviours `ConformanceActorProbe`,
  `ConformanceCorrelatingActor` and `ConformanceCorrelationWorker`; E-33.6-06 is
  `Example06ActorWaitCycle` (three tests) with `docs/understand/programming-model/06-actor-wait-cycle.md`.
  The scripts bind all five checkpoints of G. `conformance/stage3-plan.toml` and
  `tools/stage_plan.py --stage 3` keep the plan in step with the matrix; `docs/maintain/conformance.md`
  "Stage 3 plan" has the rows, the harness and the gate. `ActorTest` carried no `<conforms:>`
  pragma at A4.5, so its first versions of the rows stay runtime tests, untouched.
- **Results.** Every row passes under both executors: the whole suite (624 tests, 616 passing,
  the 8 fault-injection tests skipped) under `manytalk test` and `manytalk test --parallel
  --timeout 120`; the 24 new tests over 300 reference seeds and seed 7; a 200-seed parallel soak
  of the extended selection (261 tests, 143 s); the stage-3 gate at `--require-soak 200` (98
  rows) and the stage-2 gate (87 rows) over the same files.

Departures from L:

- **F-34.3-007 and F-34.3-118 are scripted** (L: SUnit). F-34.3-007's script holds the waiting
  turn at `#actorTurnEnded`, in its cleanup, while the test checks that it is still the active
  turn and the later message has not started (§13.1: "the turn remains active while running
  cleanup"); F-34.3-118's holds B's completion send at `#actorSendBeforeAcceptance` while A runs
  the intervening turn, which makes the order deterministic under both executors; an unscripted
  companion covers the identifier checks.
- **The checkpoint log is the behaviours' log.** L's "checkpoint log in a `SharedStorage`" is the
  log a behaviour writes into a shared cell. `RuntimeDiagnostics checkpointTrace` records names
  only, every turn's `#actorTurnStarted`/`#actorTurnEnded` and every shared write's
  `#sharedWriteBeforeAcceptance` among them, so the tests read order from the log and from the
  checkpoints the scripts hold, not from the trace.
- **C-6-009 releases the woken sender after `close` returned**, through a checkpoint `#closed`
  the test reaches, not at `#actorClosing`: G places `#actorClosing` before the transition, and a
  held sender released at its arrival races the transition under the parallel executor —
  acceptance first, the message then drained, is a legal outcome of §15.7 that this order does
  not assert. A checkpoint after the transition (`#actorClosed`) would let a script order a send
  after the closing without a checkpoint of the test's own.
- **C-6-008's "the `Task` is established"** is observed through acceptance's other effects: the
  sender is cancelled at `#actorAccepted`, inside the façade, so the `Task` never reaches it; the
  envelope's unit has moved (the sender's alias faults), the message runs, no record is left.
- **F-34.3-116's retained aliases** are the transfers: captures are refused at creation, so the
  legs where an alias legitimately exists and must fault are storage transferred out of the actor
  to a coordinator (§14.3; the actor's alias faults) and a coordinator's own unit transferred into
  an actor (the coordinator's alias faults).
- **M2 legs.** F-34.3-146 gains its actor-exclusive leg; F-34.3-030's optional race is not
  written: two turns of one actor never overlap, so their claim and abandonment are the two
  sequential orders `Conformance-Transfer` has.

Findings for the runtime:

- **A request carrying a transfer envelope can leave a stale reply handle in the ledger
  (parallel executor; a defect of A4.4).** `prim_send` builds the `ChildInit` with the request's
  `Future` (`handle: interp.scratch[slot]`) before it calls `accept_with_envelopes`, whose
  `Interpreter::stop_world` may park the worker for another worker's collection
  (`Heap::stop_world` → `park_if_requested` lends the process and the interpreter, not the
  `ChildInit`). The record accepted inside the stop then keeps the handle's address from before
  that collection, and the next collection that traces the ledger panics in `Ledger::trace_roots`
  (`mt-heap/src/space.rs`: "Oop(ref …) lies above the allocated part of the space", or "is not a
  reference into the space"); without the assertion the reply would be published to a dead
  address. Evidence: with `MANYTALK_GC_STRESS=3` (and 7) under `--parallel`,
  `ActorMailboxTest>>testAcceptanceBeforeCancellationKeepsTheAcceptedMessage` — C-6-008's
  acceptance-first order, the only test that accepts a request with an envelope — panics within
  two seconds; one-way envelope acceptances (`ActorTest>>testEnvelopeMovesItsUnitIntoTheActor`
  over 200 seeds, `ActorIsolationTest>>testCoordinatorKeepsNoAuthorityOverWhatItSent` over 40)
  and the reference executor (one worker, so no collection can intervene; 20 seeds) do not, and
  without stress the test passes under both executors. The fix belongs in `prim_send`: read the
  handle from the scratch holder inside the stop, as `accept_with_envelopes` already does for the
  message. The test stays as the specification demands.
  *Integrator (merge of round 2):* fixed in A4.7 (review fix 1 above, `accept_bound` reads the
  handle inside the stop); after the merge, `ActorMailboxTest >>
  testAcceptanceBeforeCancellationKeepsTheAcceptedMessage` passes 40 parallel seeds under
  `MANYTALK_GC_STRESS` 3 and 7 each.
- **`RuntimeDiagnostics actors` grows with the session.** Records are never freed (open question
  4), so the snapshot is O(actors spawned so far) and a soak that inspects actors is quadratic in
  its seeds: the 60 actor tests (`ActorTest`, `Conformance-Actors`, example 6) took 21 s for
  100 parallel seeds and 121 s for 300, while the actor tests that take no snapshot scale
  linearly; extrapolated, the actor suites take about 18 of the about 28 minutes of the 1000-seed
  soak. The soak also needs the table's capacity raised (about 90 actors per seed in the stage-3
  selection: `--ledger-actors 200000` for 1000 seeds). Reclaiming terminated or unreachable
  actors, or a per-reference diagnostic (`RuntimeDiagnostics actorRecordOf:`), would make it
  linear.
- **One role per actor.** A script consumes a declared name once per role, and every turn of an
  actor passes `#actorTurnStarted` under the actor's name: a script binds that checkpoint to one
  turn per actor, installed after the actor's earlier turns passed it, and binds a turn's later
  checkpoints only after the turn relabelled itself (`Process >> name:`). The tests do both; a
  per-turn role chosen by the sender would make actor scripts simpler.
- **A collection a turn builds cannot be a reply** (§15.5; C.5's rule covers only the behaviour
  itself): the request fails with `BoundaryViolation`. The probes log their observations into
  shared storage instead.

### Integrator notes (merge of rounds 1 and 2, 2026-10-18)

- **A reply can precede its turn's end.** §15.5 settles a request after the turn's cleanup and
  structured settlement, and the executor ends the turn (`finish_turn`) after that settlement,
  possibly on another worker; a requester woken by the reply may therefore still find the turn
  active for a moment. `ActorTest >> testClosingAnIdleActorTerminatesAtOnce` closed the actor
  right after a reply and failed 2 of 200 seeds of the merged soak under the parallel executor
  (`#closing` instead of `#terminated`); it now waits until the actor's record shows no active
  turn, as `testActorsSnapshot` already did (400 parallel seeds of `ActorTest` pass). The runtime
  is unchanged: the specification orders the reply after cleanup, not after the turn's end.

## Implementation notes (WS-E4, round 2, 2026-10-18)

Section J landed on the WS-E4 branch, built on A4.6 (8633a06) and replayed on main after the
merge of rounds 1 and 2 and WS-K1's barrier fixes (c53a3d5): the system services as actors, the
listener actor with its clean stop, the actor inspector, and the `SharedDictionary`
documentation. The suite grows to 665 tests, 656 passed and 9 skipped under each executor.

### What was built

- **`Transcript` service** (`corpus/System`): `TranscriptService` is the behaviour — a bounded
  buffer of recent output (`contents`), the subscribers (`ServiceSubscribers`: actor references
  receive `transcriptOutput:`, `SharedQueue` references receive the pieces while they have room;
  a service never waits for a subscriber) and the device (`transcriptWrite`). `TranscriptStream
  class >> initialize` spawns it in the boot phase — mailbox 1024, `#wait` admission — and binds
  its reference to the sealed class variable `Service`; every `nextPutAll:` of the global is a
  one-way `write:`, `flush` a request, `subscribe:`/`unsubscribe:` one-way messages. Output before
  the service exists and from its own turns goes straight to the device. The build drains its init
  turn, so the image carries it idle.
- **CLI draining**: `Session::drain_transcript` runs `Transcript flush` in a fresh process (quiet,
  bounded by the test's timeout); `run` drains before it prints the result, `test` after every
  test — once the test's checkpoint trace has been read, so the drain's own passes never reach a
  results entry — and before the transcript section, `serve` after a clean stop.
- **Default reporter** (open question 9): `Actor class >> spawn:`/`spawn:with:` give a spec
  without a reporter `Actor defaultReporter`, the `Transcript` service (`withDefaultReporter:`,
  `ActorSpec >> withReporter:`); `TranscriptService >> actorFailure:` writes the runtime's line
  format (`actor 'name': #selector failed: Tag: text`).
- **`SystemChangeNotifier`** (`corpus/System`): the class side is the façade and holds the sealed
  reference, the instance side the behaviour; `SystemChange` is the immutable record (`kind`,
  `className`, `side`, `selector`, `epoch`), a reference-free value. `SystemDictionary >> at:put:`
  and System's extensions `Behavior >> addSelector:withMethod:`, `removeSelector:`, `ValueClass
  class >> named:fields:…` announce after their primitive (the kernel keeps the primitives as
  `primAddSelector:withMethod:`, `primRemoveSelector:`, `primNamed:…`, `primAt:put:`).
- **The listener actor** (`corpus/Web-Server`, `Web-Tools`, `manytalk serve`): `HttpServer` is the
  behaviour; ADR-008's M3 notes have the details — the spawning process binds and hands the handle
  over (`HttpListenerSpec`), `serveNext` slices of 250 ms, `#stop` between slices, the table of
  observations and cancellation capabilities, the standard-input policy, `server.stop`.
- **Actor inspector**: `diag.actors`, `diag.waitChains` (`ToolSession`), the Actors section of
  `<mt-processes>` with cycles highlighted, `tools/browser_check.py` (the section in the single-tab
  check; `--actor-cycle` creates the F-34.3-114 cycle from the workspace). Both answers are
  bounded (at most 50 records by default, the live actors and the cycles first, with the totals):
  the records of a session's actors are never freed (open question 4), and converting every one
  to JSON in the session's task made 40 seeds of a test cost 26 s once a few hundred actors
  existed. Tests wait for an actor's state through a shared cell and take a snapshot a bounded
  number of times, never in a polling loop.
- **`SharedDictionary`** (open question 10): the class comment keeps the single-writer convention,
  unenforced, and shows the actor-owned `Dictionary` as the multi-writer pattern; `Kernel-Actors`'
  package comment points to it.
- **Tests**: `Kernel-Tests` `TranscriptServiceTest` (9) and `SystemChangeNotifierTest` (8) with the
  fixtures `ServiceSubscriberFixture` and `SystemChangeFixture`; `HttpServerTest` (the listener
  actor on a free loopback port, waiting for `isTerminated` by the clock: a reply can reach the
  requester before the turn's end is recorded), `ToolSessionTest` (the subscription, the
  inspector and its bound, `server.stop`);
  `crates/manytalk/tests/serve.rs` (three clean stops, `/dev/null`, `diag.actors`), `run.rs` (3000
  pieces through the bounded mailbox, complete and in order), `cli.rs` (`actors: 3`),
  `mt-interp/tests/executor.rs` (`run_all_until`).

### Runtime changes (kept minimal; no actor semantics changed)

- **`Executor::run_all_until(budget, deadline)`**: `run_all` with a wall-clock deadline
  (`Run::Timeout`), so `manytalk serve` drives the executor in slices and looks at its standard
  input and the listener's ledger record in between; `run_all` delegates to it.
- **`transcriptTake` retired** (a kernel primitive of M2, not actor runtime): the primitive,
  `Host::transcript_take`, `NullHost`'s take and the CLI's take buffer are removed (ADR-008 M3
  notes give the reason); the kernel table has 129 entries.
- **Test harness**: `mt-interp/tests/image.rs` steps a process without a scheduler; its `send`
  helper now steps through `Step::Yield` as its boot loop already did, because a code modification
  now sends to the notifier and passes `#actorAccepted`, a seeded yield point.

### Departures from J and findings

- **`stop` closes in the continuation.** J has `stop` run `shutDown` and then close its own actor.
  The `serveNext` the running slice queued would then be drained by the close and reported
  `#discarded` (§15.7 step 5) on every clean stop; `stop` marks the server stopped and shuts it
  down, and the queued `serveNext` turn closes the actor, so nothing is discarded. The actor still
  stops itself and closes last (open question 7).
- **The connection table holds observations and capabilities, not `Task`s**: a `Task` answers its
  principal only and each slice is a fresh process (ADR-008 M3 notes).
- **The default reporter is filled in at spawn by the corpus**, not resolved by the runtime at
  report time: the policy stays visible in `Actor` and the runtime unchanged. Two kinds of actors
  have no reporter at all and keep the runtime's fallback line on the device: actors spawned in the
  boot phase before `TranscriptStream class >> initialize` ran (none in the corpus: the service is
  spawned first, before `ActorTestRecorder`'s 'persisted' and `SystemChangeNotifier`), and the
  service itself — open question 9's "reports nowhere" read as "never to itself"; its methods
  guard against failing (`textOf:`, `ServiceSubscribers` catching delivery errors).
- **Bounded mailboxes.** Both services admit by waiting at 1024 queued messages, so a writer that
  outpaces the service — a loop of `Transcript show:` on a busy machine, many workers writing at
  once — waits for room instead of piling up accepted messages, each a child record of the
  ledger's 65 536 (in the reference executor the seeded yield at `#actorAccepted` lets the turns
  keep up anyway: 100 000 one-way sends in a loop never filled an unbounded mailbox there). A
  runtime-side report to a full service is refused (a host send never waits) and counted in
  `reports_dropped`.
- **Checkpoints.** A `Transcript` write passes `#actorAccepted` (an unscripted, seeded decision
  point) and the service's turns `#actorTurnStarted`/`#actorTurnEnded`, as every actor's do: a
  script that names an actor checkpoint should bind it to the actor's turns as a role (`checkpoint:
  for: 'name'`), and a test that writes to the Transcript inside a role-less window sees these
  passes in `checkpointTrace`. The per-test drain keeps one test's transcript turns out of the
  next.
- **Pre-existing, not changed:** under `--parallel` with the default 10 s per test,
  `HttpServerTest >> testServesScriptsAndStylesWithoutAToken` and `WebSocketFrameTest >>
  testSixtyFourBitLength` time out on this machine — with the A4.6 image and main's (a45f190)
  as well, each takes about 40 s of interpretation — and the processes they leave running make
  `ToolSessionTest >> testListsProcessesAsDiagnostics` see a foreign running row; the parallel
  figure above is from `--timeout 120`, under which all 665 pass or skip.

### Questions for the administrator

1. Should `manytalk serve` offer a flag that ignores a terminal on standard input (for a
   background job of an interactive shell), instead of the documented `< /dev/null`?
2. The listener spends one actor turn — a process, a message, a child record — per 250 ms slice
   while idle (four a second); acceptable, or should an idle listener wait longer and let `#stop`
   wait accordingly?
3. Should the default reporter also cover actors spawned before the `Transcript` service, which
   needs a runtime-side default (a registered reporter, resolved at report time)?

## Verification at M3's close (integrator, 2026-10-18)

Main after the merges of WS-A4 (a4ed8c1), WS-D3 (c8124a0), WS-K1 (d09646b) and WS-E4 (3cd688f):
`scripts/check.sh` green; the whole suite 665 tests, 656 passing, 9 skipped, under `manytalk test`
and `manytalk test --parallel --timeout 120`; the seed-7 scheduler trace unchanged; `cargo test -p
manytalk --test serve` 7 of 7; the fault-injection build's `ConformanceExhaustionTest` 7 of 7 and
`ActorTest` 45 of 45; the Rust rows; `tools/browser_check.py` single, `--two-tabs` (the second tab
answered in 47 ms while the first evaluated for 3.5 s) and `--actor-cycle` (both actors and the
cycle highlighted) against a server of its own; the soak selection of `docs/maintain/conformance.md` (297
tests) over 1000 parallel seeds in 3056 s with a 1.25 GB peak, the fault-injection build's 65
tests over 1000 seeds, and the stage-3 gate at `--require-soak 1000`: 98 of 98 rows (stage 2: 87
of 87). The image carries three idle actors (`Transcript`, `SystemChangeNotifier` and
`Kernel-Tests`' `'persisted'`).

The questions the streams raised for the administrator, beside the open questions below (defaults
apply):

- **Actor records** (open question 4; WS-A4, WS-D3, WS-E4): records are never freed, so a session
  spawns at most `--ledger-actors` actors (4096 by default), `RuntimeDiagnostics actors` grows
  with the session — the stage-3 soak is quadratic in its seeds and needs `--ledger-actors
  200000` — and a long-running server keeps every actor spawned from its workspace.
- **Persisting more regions** (WS-A4): sealed, escrowed and `OwnedRegion create` regions refuse the
  save; keeping region ids and units in the image would admit them.
- **Closing a restored actor** (WS-A4): only its own turns may; a restore grants nothing else.
- **The deadlock report's wording** (WS-A4): the scheduler's text followed by `; wait chains: …`.
- **The `'persisted'` test actor in the kernel image** (WS-A4).
- **The unused `actor_reference::STATE` slot** (WS-A4): remove at the next layout bump.
- **An `#actorClosed` checkpoint** after the transition, and per-turn roles for scripts (WS-D3).
- **A flag for a terminal standard input** instead of `< /dev/null`, **the listener's 250 ms
  slices** (four turns a second when idle), and **a runtime default reporter** for actors spawned
  before the `Transcript` service (WS-E4).

*Decided at the acceptance review (2026-10-18; roadmap D17), with the record as built:* freeing
actor records is M4's first slice (open question 4); region ids and units are not persisted, saves
stay quiescent through stage 6 (A7); a restored actor is closed only by its own turns; the
deadlock report keeps its wording; the `'persisted'` fixture stays in the kernel image; the
`STATE` slot goes at the next runtime layout bump; `#actorClosed` and per-turn roles go to M4's
design round; `manytalk serve` gets no terminal-input flag (`< /dev/null`, as documented); the
listener keeps its 250 ms slices; no runtime default reporter. ADR-011's question deferred to M3
("The administrator's decisions at M2's close", item 3) is closed: no priority band is reserved for
system services, which run in the default band (§27.2: base priority affects latency only).

## Amendment (M4 slice 0, D17): freeing actor records (2026-10-18)

The acceptance review made freeing actor records M4's first slice (open question 4; roadmap D17):
"a terminated actor's record slot is reused, references check a generation number (no weak
references needed), and `RuntimeDiagnostics actors` lists live actors; unreachable idle actors wait
for weak references". This amendment records the slice as built. It changes A.2, F and H as
below; the protocol of sections B to E and G is unchanged, and one diagnostic primitive is added.

### A.2 as amended: slots, generations and holds

- **`ActorId { slot, generation }`** (`mt_core`): the table's slot and the slot's generation when
  the actor was accepted, packed like a `ChildIdx` (31 bits each, one SmallInteger) into the `ACTOR`
  slots of `actor_reference` and `actor_control`. The table is a vector of slots, each with its
  generation and, while an actor holds it, the actor's record. Every lookup (`Ledger::with_actor`
  and every operation built on it) compares the generation, so the id of a reclaimed actor answers
  `None` and never the record of the actor that reuses the slot: no ABA.
- **What refers to a record** is counted in `ActorRecord.holds`: every accepted message from its
  acceptance until it is done with — its child record has settled and, when its turn ran, the
  turn's process is gone — and every endpoint whose recipient is the actor (M3 creates none: a
  `TransferReceiver` names its creating process; the hold keeps the rule exact for the first one, and
  §4.20.4's abandonment by actor termination comes with it). A record is reclaimed when the actor is
  `Terminated` and nothing holds it. `Terminated` already implies no active turn, an empty queue and
  no waiting or handed sender: closing drained them and nothing is accepted afterwards. The only
  process whose `turn` names an actor is its turn's process, released last; and the only wait edge
  that names an actor rather than a record, `WaitReason::Mailbox`, is gone once closing has woken
  the waiting senders (a wake takes the edge), which happens before the record can go. So
  the conditions of D17 — no active turn, empty queue, no pending or handed sender, every message's
  record settled, no live turn process, no wait edge or endpoint naming it — are exactly
  `Terminated` with `holds == 0`.
- **The reclamation point** is the release of the last hold (`Ledger::release_actor`), never a
  transition: `close_actor` and `turn_ended` establish `Terminated` but leave the record to the code
  that drives them, which still reads it (reports, counters, the reporter). The releases are the
  executor's after a turn's settlement, once the process is dropped and its slot forgotten
  (`Executor::settle`); `start_turn` and `start_init_turn` after a denied start; `cancel_record`
  after a withdrawal; `Interpreter::close_actor` for the messages it drained — an actor that
  terminated at once is reclaimed there by its closer —; and `free_endpoint` for an endpoint naming
  the actor. The decision is taken under the actor's lock and the slot freed afterwards under the
  table's write lock, if the slot still holds that record (lock order table → actor: no actor lock
  is held while the write lock is taken). A reclamation allocates nothing; the free list's capacity
  grows with the slots.
- **Reuse.** The freed slot takes the next generation and goes to the end of the free list; a spawn
  takes the most recently freed slot, so the actor spawned right after a reclamation reuses it. A
  slot whose generations are spent (2³¹ − 1) retires and is never reused: no id wraps around.
- **Capacity.** `Capacities::actors` (`--ledger-actors`, default 4096) bounds the records that exist
  at once — accepting, closing, terminated and not yet reclaimed — and the reservations; it is
  clamped to 2³¹ − 1, the largest slot an id carries.

### The domain rule

- `Domain::Actor` carries the whole `ActorId`, and so do `AuthorityContext.actor` and
  `Principal.actor` (ADR-002 note). A reclaimed actor's regions keep its id: nobody holds turn
  authority over them any more — §15.8, "regions remain in the actor's ownership domain until
  reclaimed or handled by a declared recovery, disposal, or transfer protocol" — and the actor that
  reuses the slot is a new id, so `check`, `owns` and the structural checks deny it there as they
  deny any other principal. The collector reclaims what of those regions nothing reaches, as
  before.
- Rejected: retiring the regions to `Domain::Discarded` at reclamation and reusing bare ids. The
  boundary engine classifies an object of a discarded region as `Discarded` but one of an actor
  region as `ActorOwned`, so a retained alias would change its verdict at a moment that depends on
  when the last hold went — reclamation would become observable —, and the domain of a region
  claimed into the actor would have to be found and rewritten at every reclamation.

### References, controls, reporters

- A reference of a reclaimed actor keeps its identity (it is the same object) and its name (the
  reference holds `NAME`); `actorState` answers `#terminated`; `actorSend` refuses at step 1 with
  `ActorUnavailable` as for any terminated actor, and also when the record goes between the steps
  (steps 3 and 7 then refuse `ActorUnavailable`, not `MailboxFull`); `deliver_actor_message` and
  `Executor::send_to_actor` answer `Unavailable`; a report to a reclaimed reporter is dropped and
  counted, as to a terminated one, never written to the device instead.
- A control of a reclaimed actor answers `#terminated`, `close` does nothing, and `reference` answers
  the reference to its principal. The spawner is no longer recorded, so `spawner_holds` accepts a
  control's principal when the actor was spawned in this session — the spawn control names its
  spawner, and a turn's control names a turn that has ended for good — and nobody when the actor
  came from an image, as before its record went (`Ledger::actor_spawned_in_session`: each slot
  keeps the first generation this session issued for it).
- The runtime's device line for an unnamed actor without a reporter says `actor (unnamed)`, as the
  `Transcript` service writes it: a slot index names nobody in particular any more.

### The test runner (departure)

*Ended by slice WS-W2.3 (ADR-023 D.4; the administrator's decision D47, question 6): the runner no
longer closes a test's idle actors; collections reclaim those nothing reaches ("Amendment (ADR-023,
slice WS-W2.3)" below).* As built in M4 slice 0:

Idle actors that nobody can reach are not reclaimed (that needs weak references, D17), and the
suites leave their actors idle: the stage-3 selection spawns about 90 actors per seed and closes few.
`manytalk test` therefore closes, after each test and its transcript drain, the actors the test
spawned that are still accepting and idle (`Ledger::close_idle_actors_since`, by spawn serial). For
an idle actor the closing of §15.7 has nothing to drain, wake, report or cancel: termination is
established at once and the record reclaimed. No checkpoint is passed and no scheduling decision is
drawn; busy actors are left as they are. The image's actors were spawned before the run and are
never touched. This keeps a long run linear in its seeds at the default capacity.

### F as amended

- `RuntimeDiagnostics actors` lists the actors whose records exist — accepting, closing, and
  terminated ones not yet reclaimed — in spawn order (each slot keeps its actor's spawn serial); a
  record reclaimed while the rows are built is left out.
- `RuntimeDiagnostics actorCounts` (new primitive `actorCounts`, diagnostics): a read-only
  `{ existing. reclaimed. capacity }`. `diag.actors` answers `{ total, terminated, reclaimed,
  capacity, actors }`; the processes tool's totals line reads "N actors, T terminated, R reclaimed
  (at most C at once)", and `tools/browser_check.py` checks it.
- Wait chains are unchanged: a request edge names an actor through a live message record, which
  holds it; a `Mailbox` edge exists only while the sender waits.

### H as amended (runtime layout version 4)

- **Root 1** holds the idle accepting actors only, in spawn order; each entry's actor is the id its
  reference carries, not its position; `STATE` is always 0 (any other value is malformed).
  Terminated actors do not travel.
- **Root 2**, the session marks (`mt_core::layout::session_marks`), is `{ regionCount. nextTag.
  actorSlots }`: `actorSlots` holds one entry per slot of the saving table, the generation the
  slot's next actor takes — every id the session issued for it is smaller — or `nil` for a retired
  slot. `Ledger::restore_actors` recreates the slots at those generations and every travelling actor
  at its saved id, so a reference or a control the image keeps names exactly what it named: a
  restored actor, or nobody, which reads as a terminated actor. Roots 1 and 2 exist whenever the
  session ever had an actor (a session whose actors were all reclaimed still saves the marks); an
  image of a session without one is unchanged. Since runtime layout 16 the marks have a fourth slot,
  the number of footprints issued, and a session without actors that has issued one saves both roots
  too: a saved `FootprintDescriptor` is invalid, since no registration travels, and the restored
  session never issues its id again (ADR-018's amendment on the ranges of a shared storage).
- **`actor_reference` loses its unused `STATE` slot** (two slots), as D17 asked for the next runtime
  layout bump: `RUNTIME_LAYOUT_VERSION` is 4 (ADR-005 note), because root 1 changed its meaning, root
  2 grew and references carry packed ids; images of version 3 are refused by `verify` and rebuilt.
- The kernel image keeps the reference of an actor the boot phase spawned and closed
  (`ActorTestRecorder retired`); the build reclaims its record, and `ActorReclamationTest` checks
  that every session finds it terminated, named and refusing sends.

### Tests

- **Rust.** `mt-ledger`: reclamation at the last hold and never in a transition; slot reuse under
  the next generation with every operation refusing the stale id; the capacity counting the records
  that exist over 1000 spawn-and-close rounds; an endpoint's hold; the runner's close; the restore
  with slot marks and stale ids; retirement. `mt-authority`: the actor that reuses a slot gains
  nothing of the reclaimed actor's region. `mt-core`: packing. `mt-interp`'s executor tests: the
  image round trip with a reclaimed actor's reference kept in a travelling behaviour (also after a
  fresh actor reused its slot), and a unit moved into a reclaimed actor out of reach of the slot's
  next actor's turn.
- **SUnit.** `Kernel-Tests` `ActorReclamationTest` (5): twice the capacity of actors spawned and
  closed in one session; a reclaimed reference's identity, name, state and refused sends (an
  envelope stays with its sender) and its control; a retained alias into a reclaimed actor's unit
  faulting and unreachable for the actor spawned next; the snapshot and `actorCounts`; the image
  round trip. `HttpServerTest`, `ToolSessionTest` and `crates/manytalk/tests/serve.rs` accept or
  check the new totals. The stage-3 conformance rows are unchanged.

### Verification

On the slice's final code (2026-10-18, 16-core Apple Silicon, other agents building meanwhile):
`scripts/check.sh` green; the whole suite 670 tests — 661 passing, the 9 fault-injection tests
skipped — under `manytalk test` and under `manytalk test --parallel --timeout 120`; the seed-7
`--filter Scheduler` output, its checkpoint trace included, identical to fef329d's; the stage-3
soak selection of `docs/maintain/conformance.md` (297 tests) over 200 parallel seeds **without**
`--ledger-actors` (288 passing, 9 skipped), the fault-injection build's 65 tests over 200 seeds,
the Rust rows, and the gate `--stage 3 --require-mode reference,parallel --require-soak 200`: 98
of 98 rows (stage 2: 87 of 87); `cargo test -p manytalk --test serve` 7 of 7;
`tools/browser_check.py` single, `--two-tabs` and `--actor-cycle` against a server of its own (with
the cycle, the totals line read "6 actors, 0 terminated, 0 reclaimed (at most 4096 at once)"); `manytalk build`
and `verify`, `lint corpus` (no finding) and `convert corpus` (nothing to change);
`MANYTALK_GC_STRESS` in a debug build: `ActorReclamationTest` at every allocation (reference
executor, `--ledger-actors 32`, so that its first test spawns 64 actors) and at every third
(parallel executor, seeds 1–3), and `ActorTest`, `HandOverTest`, `Conformance-Actors` and
`Example06ActorWaitCycle` — 74 tests, 73 passing, the fault-injection one skipped — at every
allocation (reference) and at every third (parallel, seeds 1–3).

Linearity (the actor suites, `--filter ActorTest --filter Conformance-Actors --filter Example06`,
69 tests, `--parallel`, 15 workers; before on fef329d with `--ledger-actors 200000`, after at the
default capacity):

| | 100 seeds | 300 seeds | 300 / 100 | peak RSS at 300 |
|---|---|---|---|---|
| before | 22.9 s | 136.1 s | 5.9 | 171 MB |
| after | 11.9 s | 35.9 s | 3.0 | 57 MB |

The 200-seed soak of the stage-3 selection took 586.6 s with a peak of 321 MB before and 534.7 s
with 183 MB after; its other suites dominate its time, and its peak no longer grows with the
actors spawned.

### Questions for the administrator

1. **The test runner's cleanup.** `manytalk test` closes the idle actors a test leaves behind, so
   the suites need no change and a soak stays linear. Keep it, or make every harness close its
   actors in `tearDown` and let the runner only report leftovers — until weak references reclaim
   unreachable idle actors?
2. **Region records.** A reclaimed actor's regions keep their entries in the authority tables, as
   every child process's region does: a long-running server still grows the region and
   subdivision tables by a few dozen bytes per spawned actor or process. Reclaiming region
   records whose objects nothing reaches needs a collector-side census; M4's region inspector, or
   later?
3. **Endpoint holds.** An endpoint whose recipient is an actor holds its record, although M3 creates
   none (a `TransferReceiver` names its creating process). Keep the hold, or add it with the first
   actor-recipient endpoint and §4.20.4's abandonment on actor termination?
4. **`actorCounts` beside `ledgerCounts`.** The reclaimed count is a separate diagnostic rather than
   two more elements of `ledgerCounts`, whose equality before and after an operation is a footprint
   check that a reclamation on another worker would disturb. Acceptable?

*Decided at ADR-018's acceptance review (2026-10-19; roadmap D18):* the runner keeps closing the
idle actors a test leaves; ADR-018 G.3 retires the region records; endpoints keep their hold on
actor records; `actorCounts` stays beside `ledgerCounts`.

*Note (2026-10-29): ADR-023 (Proposed) designs the weak references this amendment waits for*, by
the administrator's decision D44. Its slice WS-W2.3 traces an accepting, idle record that nothing
holds as an ephemeron root — its `ActorReference` the key, its behaviour, name, reporter and
environment the value part —, so that an actor whose reference only its own state reaches is
reclaimed at the collection that finds it so: a reclamation (Companion §1.4, §15.8), not a
termination request, the record passing to `Terminated` with nothing to drain and reclaimed as
above. A spawn that finds the table full collects once before `ResourceExhausted` when idle, unheld
records exist; and the runner's close stays unless the administrator decides otherwise (ADR-023 D.4,
open question 6). *The administrator decided otherwise on 2026-10-30 (D47, question 6): the runner
relies on weak references, and slice WS-W2.3 ends the close (the amendment below).*

## Fix notes (WS-K2, M4): the soak's quadratic growth (2026-10-18)

The integrator measured on fd163e2 (release build, 16-core Apple Silicon) that the stage-3 soak
selection grew faster than its seeds — 8.2 s for 10 parallel seeds, 80 s for 40, 556 s for 200 —
and that `manytalk test --seeds 1..N --filter TranscriptServiceTest` took 0.16 s for 10 seeds and
2.2 s for 40 under either executor, while each of its nine methods alone stayed linear. J's
protocol is unchanged; the cause was a test's search through the service's buffer, made
quadratic by two O(n) costs in the kernel's strings, and the fix is in the runtime's string
primitives, the kernel and the test.

### Evidence

- **Bisection** (40 seeds, the class's alphabetical order). Every prefix up to
  `testAnExplicitReporterIsKept` took at most 0.04 s; adding `testContentsKeepsTheRecentOutput`
  made it 2.2 s. Of the 36 ordered pairs two were slow, both ending in that test: after
  `testAFullQueueMissesPiecesInsteadOfBlockingTheService` (1.0 s) and after
  `testActorSubscribersReceiveTranscriptOutput` (1.1 s), the two earlier tests that write to the
  `Transcript`. The first pair took 0.06, 0.24, 1.0 and 4.3 s for 10, 20, 40 and 80 seeds; the
  contents test alone 0.012 s for 80.
- **The soak** (per-test times taken from the runner's lines as they appear): the contents test
  took 2.0 s of 7.3 s for 10 seeds, 54.7 s of 76.2 s for 40 and 421 s of 540 s for 200 — 1.4 s
  and then 2.1 s per run. Every other test scaled with the seeds, but for the three under "Not
  changed".
- **Counted and found bounded**: the service's subscribers (none left after rounds of subscribe,
  write and unsubscribe), the actor table (the runner closes a test's idle actors), the ledger's
  children, the buffer of recent output (`TranscriptService bufferLimit`, 16384 characters).
- **Profiled**: an `includesSubstring:` through 861 characters cost 51 ms, `copyFrom: 1 to: 21`
  60 µs whatever the string, and `String >> at:` 0.2 µs on a 21-character string but 4.6 µs on a
  16384-character one, at any index.

### Cause

The test asserted `Transcript contents includesSubstring: 'a marker for contents'`. `contents`
answers everything the session wrote, up to 16384 characters, so the search passed whatever the
earlier tests had written before it reached the first marker — a prefix that grew with every seed
until the buffer was full. Each position cost about 100 µs:

- `String >> indexOfSubstring:` copied the candidate at every position (`copyFrom:to:`: an
  `OrderedCollection` of its characters, then a `StringBuilder`);
- `String >> at:` and `size` (`stringAt`, `stringSize`) copied the whole string out of the heap and
  decoded it as UTF-8 at every call, so every character loop over a string was quadratic in its
  length.

### Fix

- **`stringAt`, `stringSize`** (`mt-interp`, `primitives/text.rs`): the bytes are read in place —
  `read_bytes` lends them, nothing is copied. `at:` answers the byte itself when the bytes up to
  the index are ASCII, which is checked a word at a time; otherwise it decodes the characters up to
  the index (`lossy_chars`: lazily, the characters `String::from_utf8_lossy` produces, an invalid
  sequence one U+FFFD). `size` is the byte count of an ASCII string. What both answer is
  unchanged; `at:` on a 16 KB string costs 0.2 µs.
- **`String >> indexOfSubstring:`** compares in place, the first character first, and allocates
  nothing. It compares characters, so a Symbol argument now finds its characters; with the copy, a
  String never equalled a Symbol and the answer was 0.
- **The test** writes a fresh marker at every run (an identity hash), so an earlier run's output
  cannot satisfy it. Its search through a full buffer takes about 6 ms.
- **`OrderedCollection`** (found while counting what grows). `makeRoomAtLast` and
  `makeRoomAtFirst` doubled the Array whenever an end was reached, even when most of it was free,
  so a collection used as a queue grew with every element that ever passed through it. The
  service's buffer of recent output is such a queue (`addLast:`, `removeFirst`): after 100 000
  one-character writes its Array had 131 072 slots for 16 384 live pieces, and it kept doubling —
  without bound in a long-running `manytalk serve`. Room is now made in an Array of the same size
  while the elements fill at most half of it, and of twice the size otherwise (`roomFor:`), so a
  queue's Array stays within four times its largest size (32 slots for a queue of 10 over 100 000
  elements). `OrderedCollection >> capacity` answers the Array's size.
- **`ActorMailboxTest >> testClosingWhileSendersAwaitCapacity`** (C-6-009) failed at seed 170 of the
  first 200-seed run: closing cancelled the second holding turn at its first send, before it logged
  `#holdStarted`, because under the parallel executor that turn's process had not run yet. The race
  predates this fix (5 of 8000 parallel seeds on fd163e2). The test now waits until the turn runs
  before it closes the actor, as its scenario says; 8000 parallel and 300 reference seeds pass.

### `manytalk serve`

Two consequences reached beyond the tests. The `Transcript` service's buffer grew without bound
(above). And every character loop over a long string was quadratic: the web tools render and parse
every message with `Json`, which indexes a string per character (and its parser asks `text size`
per character). Rendering and parsing a 50 KB string took 0.79 s and 1.50 s; now 0.15 s and 0.18 s.
The same cost made `WebSocketFrameTest >> testSixtyFourBitLength` (62 s, now 5.0 s) and
`HttpServerTest >> testServesScriptsAndStylesWithoutAToken` (21 s, now 4.4 s) the tests that the
WS-E4 notes found timing out under `--parallel`: the whole suite takes 12.5 s instead of 88 s and
passes under `--parallel` at the default 10 s per test.

### Not changed

- **Run-time value classes accumulate.** The selection declares about 17 value classes per seed
  (`Conformance-Values`, `-ValueEvolution`, `ExportProjectionTest`, `RuntimeTablesTest`,
  `SystemChangeNotifierTest`, …), and no class is ever removed. `RuntimeTablesTest`'s two
  definition tests look their classes up in `ValueObject subclasses` (0.20 s and 0.33 s for 40
  seeds, 3.7 s and 3.4 s for 200), and `HandOverTest >> testOwnedWordsSurviveCollectionsLedElsewhere`
  copies them in each of its five collections (0.43 s, 5.6 s; alone it takes 0.28 s and 1.34 s, and
  its live heap stays at 3.5 MB, against 12 MB at the 200th seed of the soak). With the contents
  test filling its buffer up to the bound (0.21 s, 1.7 s), these four tests are 14.4 s of the
  200-seed soak's 112.7 s; the other 293 scale by 5.0 from 40 to 200 seeds. `RuntimeTablesTest`
  inserts fresh names on purpose.
- **Region records** grow by about 1440 per seed of the soak (question 2 for the administrator of
  the M4 slice 0 amendment), without a measurable cost here.
- **`stringAt` is O(index)**: the ASCII check up to the index, a decode for a non-ASCII prefix.
  Under 0.3 µs for 16 KB, 8 µs at the end of 1 MB.
- **`ConformanceExhaustionTest >> testResourceFailureBeforeEscrowPublicationFailsSafely`** timed
  out once (10 s, a running process; seed 16 of the first 200-seed run of the fault-injection
  build's selection); it did not recur in 6800 further parallel runs of the test (nor in 1000 on
  fd163e2).

### Regression checks

- `crates/manytalk/tests/test_cmd.rs`,
  `a_seed_of_the_transcript_service_tests_costs_the_same_however_many_ran_before`: the cost per seed
  of `TranscriptServiceTest` over 64 seeds stays within four times its cost over 4 seeds — 1.4 times
  in the debug build `cargo test` uses, 9.3 times with fd163e2's corpus (10.5 times in release with
  fd163e2's binary as well).
- `Kernel-Tests` `StringTest` (3: first occurrences, characters rather than bytes, a marker after
  16 384 characters) and `OrderedCollectionTest` (3: a queue and a reversed queue keep their
  capacity within 40 over 10 000 elements; growing at both ends keeps the order, and filling and
  draining again does not ratchet the capacity up).
- `mt-interp` `primitives::text::tests`: `char_at`, `char_count` and `lossy_chars` agree with
  `String::from_utf8_lossy` on ASCII, multi-byte and invalid input, and an ASCII index ignores
  invalid bytes after it.

### Verification

On the final code (2026-10-18, release build): `scripts/check.sh` green; the whole suite 676
tests — 667 passing, the 9 fault-injection tests skipped — under `manytalk test` (12.5 s) and
under `manytalk test --parallel` at the default timeout (12.4 s); the stage-3 soak selection (297
tests) over 10, 40 and 200 parallel seeds in 5.1 s, 20.6 s and 112.7 s (183 MB peak), against 7.3
s, 76.2 s and 540.0 s on fd163e2 — 0.51, 0.52 and 0.56 s per seed; the fault-injection build's 65
tests over 200 seeds (16.4 s) and 1000 (84.4 s); the Rust rows with `MT_SOAK_SEEDS=200`; the gate
`--stage 3 --require-mode reference,parallel --require-soak 200` on those files: 98 of 98 rows
(stage 2: 87 of 87); `manytalk test --filter Scheduler --seed 7` prints fd163e2's output, its
checkpoint trace included; `manytalk verify`, `lint corpus` (no finding) and `convert corpus`
(nothing to change).

### Questions for the administrator

1. **Constant-time string indexing.** `at:` is O(index) with a small constant. A constant-time
   `at:` and `size` for ASCII strings of any length needs the fact recorded once: an ASCII mark set
   at completion, like ADR-016's `REFERENCE_FREE` (a header bit, ADR-001), or a small per-worker
   cache keyed by address and collection count (completed values do not change, and objects move
   only when the heap collects). Now, or when the tools meet strings of megabytes?
2. **Eager failure texts.** `TestCase >> assert:equals:` builds `'Expected ', expected printString,
   ' but was ', actual printString` whether the assertion holds or not; with a 64 KB ByteArray that
   is most of `testSixtyFourBitLength`'s remaining 5 s. Build it only on failure?
   *Done (WS-D4, M4, 2026-10-18):* the description is built only when the assertion fails, and a
   failure's text is unchanged (`TestRunnerTest >> testAssertEqualsDescribesOnlyAFailure`). It was
   most of the whole suite's time: 1.6 s instead of 12.6 s under each executor
   (`WebSocketFrameTest` 0.4 s).
3. **Class growth in the soak** (above): accept the remainder — about 200 s of a 1000-seed soak,
   extrapolated — or let the run-time value-class tests share their classes across seeds?

*Decided at ADR-018's acceptance review (2026-10-19; roadmap D18):* constant-time string indexing
goes to M7's §34.4 performance baseline; the class growth is accepted.

## Amendment (ADR-018, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) amends this record: the **`#actorClosed` checkpoint**
right after `Closing` is linearized, the queue drained and the waiting senders woken, and
**occurrence-qualified roles** for scripts (`ScheduleScript >> checkpoint:for:occurrence:`) —
WS-D3's notes, built by WS-D4 (ADR-018 I); **structured work in turns** (H): a turn owns scopes and
collections like any process, its structured descendants settle before the turn does — a fatal end
of the turn's process included, which keeps the turn active until ADR-018 D.6's structured
settlement ends — so E.2's step 6 holds by construction; **WS-A5's question 2 for the
administrator** is answered: a reclaimed actor's unsealed regions are retired without changing a
verdict, one kind bit per tag (ADR-018 G.3); and **a spawn reserves its home region's tag** with its
record (G.3, WS-A7). Slice M4.0 (2026-10-18) built the tables' storage for that retirement — regions
held by id, retired tags with their kind bits — and the 48-bit pids a turn's process takes; nothing
retires before WS-A7. WS-A7's slice A7.1 (2026-10-18) built both: `actorSpawn` reserves a tag credit
with the actor and child records and creates the home region from it, and a retirement batch retires
every unsealed region of `Domain::Actor(id)` once the actor's record is gone — units claimed into
the actor included — each tag keeping the actor kind bit (ADR-018 "Implementation notes (WS-A7,
slice A7.1)"). A turn's `Process` object is runtime-protected (G.2).

## Fix note (WS-K3, M4): sleeps beside the listener actor (2026-10-18)

J's listener actor waits for connections in 250 ms `netAccept` slices, and each connection task
polls `netRead`, so a served image almost always has a service operation pending. The reference
executor's virtual clock advances only while none is pending (ADR-011 A.1). A sleep in a served
image — evaluated from the workspace, or in a child it forked — therefore waited until the server
stopped.

`manytalk serve` and `manytalk run` now measure sleeps on the monotonic clock. `manytalk test`
keeps the virtual one: ADR-011 "Fix notes (WS-K3, M4)" has the rule per command, the evidence and
the tests. Nothing in J changes: the listener's slices, `#stop` and the clean stop are as built.
After a stop, a task an evaluation left sleeping is abandoned when the grace period (5 s) ends
instead of finishing at once.

## Note (2026-10-19): cancelled requests observed

An actor-request future whose request was cancelled is observed like any cancelled future since
the Foundation revision of 2026-10-19 (§9.3): `value` signals `ProducerCancelled`, an ordinary
failure of the requester, instead of cancelling it (ADR-011, "Amendment (2026-10-19): observing a
cancelled producer"). Withdrawal before the turn starts and cooperative delivery after it
(§15.6) are unchanged.

## Amendment: default-bounded mailboxes (slice A14, 2026-10-19) — Accepted

Status: Accepted as built (the administrator's approval 2026-10-20: "ADR-013-A13 and ADR-017-A14 approved"), its implementation notes part of
the record. Built as the integrator's slice A14 after the administrator's review of mailbox
admission (2026-10-19: option (a), "I follow your recommendation for (a)") against the Foundation
and Companion revision D30 (§15.10, §27.6.2, §27.6.10; Companion §3.1, §3.6, §3.7, §6), which the
administrator approved the same day.

**Context.** Companion §3 specified bounded mailboxes, rejecting and waiting, but a mailbox spawned
without a declaration was unbounded, and every accepted message is a child record of the one
admission ledger (A.2: 65 536 by default) that futures, tasks, forks and collections share. One
flooded actor could make unrelated work fail with `ResourceExhausted`. The send path already
signalled `ResourceExhausted` before acceptance and never waited for the ledger (B.2–B.5: the
capacity step precedes the reservation, and `refuse_send` returns a slot handed to a woken waiter),
but nothing required it.

**Decision.**

- `Capacities::mailbox_default` (default 1024; VM flag `--mailbox-capacity N`, positive) is the
  published default capacity. `actorSpawn` gives a spec whose capacity is `nil` — and a `nil`
  spec — that capacity with rejecting admission; `#unbounded` declares a mailbox bounded by the
  ledger alone (`Option::None`, as `nil` meant before); a positive Integer is a declared bound.
- `Actor class >> defaultMailboxCapacity` (primitive `actorDefaultMailboxCapacity`, facilities
  table 61 rows) answers the default; `ActorSpecBuilder >> unbounded` declares `#unbounded`.
- Unchanged: the send path (B.2–B.5), `MailboxFull` for a full rejecting mailbox, the waiting
  protocol; the services keep their declared `capacity: 1024; admission: #wait`.

**Consequences.** An actor spawned without a spec — the web listener, a test's helper — has a bound
of 1024 queued messages; a program that floods one gets `MailboxFull` where it used to grow the
mailbox until the ledger ran out. The actor inspector shows the default where it showed
`unbounded`. B.4's footnote on the services ("100 000 one-way sends never filled an unbounded
mailbox") now concerns actors declared `#unbounded`.

### Implementation notes (slice A14, integrator, 2026-10-19)

- **`mt-ledger`**: `Capacities::mailbox_default`. **`mt-interp`**: `actor_spec_fields` (nil →
  the default, `#unbounded` → none), `prim_default_mailbox_capacity`. **`mt-facilities`**: the
  table row. **`manytalk`**: `--mailbox-capacity`.
- **Corpus**: `Actor class >> defaultMailboxCapacity`, `ActorSpecBuilder >> unbounded`, the
  comments of `Actor`, `ActorSpec`, `ActorSpecBuilder` and `Kernel-Actors`.
- **Tests**: `ActorMailboxTest >> testAMailboxWithoutADeclarationIsBoundedByTheDefault` (the
  default bound reached is `MailboxFull`; `#unbounded` accepts beyond it);
  `ConformanceExhaustionTest >> testASendAtExhaustionIsAResourceFailureBeforeAcceptance` and
  `testAWaitingSendDoesNotWaitForRuntimeResources` (fault-injection build; the operation
  `#actorSend`); `HttpServerTest >> testListenerActorServesUntilStopped` expects the default
  capacity in the listener's row.

## Amendment (ADR-019 I.4: `#access` edges, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) adds a wait kind: a waiting shared-storage access queued under a suspending ordinary
grant, or an external access waiting on a transaction-local grant, parks on `WaitReason::Access`
(kind `#access`). `waitChains` follows an `#access` edge as a known edge to the holders of the
ordinary grants that suspend the access and names a cycle through it; a transparent wait on a
transaction-local grant is an `#access` edge to the granting attempt's process, reported only as
diagnostics (§4.16.7; ADR-019 I.4).

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):*
`WaitReason::Access(AccessWaitIdx)` with its kind; `waitChains` treats the edge as one it cannot
follow until WS-A9.2 builds the queues and the edge.

## Note (2026-10-22): ADR-020 and actor turns

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) lists this record among those it amends, with none in substance: a turn's transaction runs
transaction-compatible operations as any process does (ADR-020 H), and §14.4's rules hold through
H.2 and I.6. Slice M6.0 changes nothing here.

## Amendment (ADR-021: `SystemChange`'s kinds, the third service actor, string indexing, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: `SystemChange` (J, the notifier's value) gains the kinds
`#classDefined`, `#classChanged`, `#classVersioned`, `#classRemoved`, `#packageDefined` and
`#packageRemoved` (ADR-021 C.7), each a reference-free value as today, published by the slices
that build the changes (WS-C8.1 the package operations, WS-C8.2 class definition, the classifier
and new versions); the browser subscribes through `code.subscribe` with a second `SharedQueue`
drained into `code.changed` events (WS-E8.1), every subscriber receiving the five existing kinds
unchanged; `PackageManager` is the third service actor beside `Transcript` and
`SystemChangeNotifier` — spawned at boot, bound to a sealed class variable, idle in the saved image
(H), its turn the structured-op lock of the tools (C.1; WS-C8.1) —; and the string-indexing item
this record sent to M7 (D18) is decided by E.4 (b)'s rule (an ASCII format kind set at completion,
`at:` and `size` O(1) for ASCII strings).

*Built in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* the six kinds in
`SystemChange`'s class comment and `SystemChange class >> kinds`, with the constructor
`kind:named:` for the changes that are not method changes; nothing publishes them yet.

*Built in slice WS-C8.1 (2026-10-24; ADR-021 "Implementation notes of slice C8.1"):* the third
service actor, `PackageManager` (`corpus/System/PackageManager.class.st`), spawned in the boot
phase by its class-side `initialize` as `SystemChangeNotifier` is (a named actor, a mailbox of
1024 admitting by waiting), bound to the sealed class variable `Service`, idle in the saved image
(H; `manytalk inspect` lists 4 actors), its turn the structured-op lock of the tools (C.1); its
init turn builds the package registry. `#packageDefined` and `#packageRemoved` are published by it
through `SystemChange kind:named:` and `SystemChangeNotifier notify:`; the method kinds stay the
direct path's (`Behavior >> addSelector:withMethod:`, `removeSelector:`), which the manager calls.
The class kinds wait for WS-C8.2. `SystemChangeNotifier` (J) also remembers, in its behaviour, the
epoch of each method's last published change and answers it as a request,
`lastChangeEpochOf:side:selector:` — answered after every change notified before it, so it covers
every announced writer — which is the manager's staleness check (ADR-021 C.2); the manager's turn
asks the notifier, a request between two actors that never forms a cycle (the notifier asks
nothing).

## Amendment (ADR-022: attempts inside turns, the `#level0` wait in `waitChains`, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: an attempt inside an actor turn belongs to
the turn's process and reads no actor-owned storage; a helper never starts a turn, the turn's end
resolves the turn's live attempts (H.4, E row 14), and the turn's `#level0` wait is a wait of the
turn in `waitChains`; turn authority (§14.1) is untouched.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* `WaitReason::Level0`
in the wait chains (`mt_interp::actor_diagnostics`): a known edge to the owner's own attempt that
ends its chain, never a cycle — the attempt is a scheduler entry, not a process. Nothing parks on it
before WS-L1.1.

## Amendment (ADR-023, slice WS-W2.3): idle actors nothing reaches are reclaimed (2026-10-31)

D17's wait ends: "unreachable idle actors wait for weak references" (this record's open question 4
and the amendment of M4 slice 0). ADR-023 D.4 as built by slice WS-W2.3:

- **The trace's split** (`crates/mt-ledger/src/actors.rs`). A record whose actor is accepting, past
  its init turn, idle and held by nothing (`ActorRecord::is_collectable`: `Accepting`,
  `initialized`, `is_idle`, `holds == 0`) is traced as an ephemeron root when a collection takes
  them (`Ledger::trace_roots_with` over the trait `ActorEphemerons`, which `mt-interp` implements
  over the heap's ephemeron roots of ADR-023 D.1; the ledger still depends on `mt-core` alone): its
  `ActorReference` the key, which the collection does not trace, its `behaviour`, `name`,
  `reporter` and `environment` the value part, traced only once the key is reached from elsewhere.
  Every other record is traced as before, and so is every record when no collection takes
  ephemeron roots (an image save's enumeration of its persisted roots).
- **The reclamation** (`Ledger::settle_actor_ephemerons`). After the collection's fixpoint, the
  world still stopped, a reached record takes its relocated key and value part; an unreached one —
  no `ActorReference` of the actor, and so no `ActorControl`, reachable but from the actor's own
  state: no message can ever arrive — passes to `Terminated` with nothing to drain, wake, report or
  cancel, as the runner's close did, its uncopied oops dropped unread, and its slot is freed under
  the next generation as section A.2 as amended frees a terminated record. The runtime's authority
  is reclamation (Companion §1.4; §15.8: the regions stay in the actor's domain "until
  reclaimed"), not a termination request: no principal asked for §15.7's termination, and nothing
  observes it but the diagnostics — `RuntimeDiagnostics actors` stops listing the actor,
  `actorCounts` counts it among the reclaimed and `weakReferences` among `actorsCollected` —, a
  weak structure that held the reference being cleared in the same collection. The domain rule
  above is unchanged: the actor's regions keep its id and deny every later principal; the
  retirement batches retire them as they retire a closed actor's (ADR-018 G.3).
- **What stays.** A busy actor (an active turn, a queued message, a waiting or handed sender), one
  in its init turn, one a message or an endpoint still holds, and one something reaches; two actors
  deadlocked in a request cycle are busy and stay, as `SECURITY.md`'s known limits say. Two idle
  actors that hold only each other's references go together.
- **A full table.** `actorSpawn` that finds the table full asks `Ledger::collectable_actors` — a
  pass over the table, counted when asked — and, when it counts an idle unheld record, collects
  once and asks the ledger again before it signals `ResourceExhausted`; a table full of busy, held
  or initialising actors refuses at once.
- **The test runner's departure ends** (the section above): `manytalk test` no longer calls
  `Ledger::close_idle_actors_since`, which is gone. Once the tests since its last collection have
  left sixteen idle, unheld actors (`retirement::ACTOR_BATCH`, by spawn serial,
  `Ledger::collectable_actors_since`) it collects between two tests and forces the retirement
  batch, so that fewer leftovers than can start a retirement batch inside a later test remain and
  no later test's footprint check sees an earlier test's actors' regions go; an actor something
  reaches lives on. What it keeps about a test's actors —
  that mark and the leftover-turn report of ADR-022 J row 8 — it keeps by serial, pid and text.
  D18's decision to keep the clean-up is superseded by the administrator's D47. Measured in the
  slice's hold (ADR-023's notes of slice W2.3): the stage-3 soak selection over 200 parallel seeds
  takes 273 s against 259 s with the close — 10 s of it the slice's two new `RuntimeTablesTest`
  legs, 4 s the collections between tests —, with at most 22 actor records at once against 7, no
  test near its budget.

## Amendment (ADR-035 slice WS-MV3b: the declared initialization environment, 2026-11-24)

Open question 5 below closed §13.3's declared initialization environment as empty "when a use
appears". The use appeared: an actor an MCP workspace's evaluation spawns must change code for that
evaluation in every turn, and in the children those turns create, so that its installs are checked
as the evaluation's are (ADR-035 K.4 item 6; WS-MV3b's review, m2 and m3). Built:

- `actorDeclareEnvironment` (`Actor class >> declareEnvironment:` over `privateDeclareEnvironment:`;
  `mt_interp::actors::prim_declare_environment`, registered by `mt-facilities`, authority,
  forbidden inside a transaction): the running actor's **init turn** declares, once, a flat Array of
  `DynamicBinding`, value pairs, kept in `ActorRecord.environment` — the field C.3 reserved, traced
  with the record's other value parts (the ephemeron of the amendment above). It fails outside an
  init turn and on a second declaration, so that neither a later turn nor another process relabels
  the actor.
- C.3's turn start (`Interpreter::materialise_turn`) binds the declared pairs into every later
  turn's process before its entry send, so that every child the turn creates inherits them as any
  child inherits its creator's bindings (§6.2). The init turn itself starts without them.
- The one declarer so far is `System`'s `ChangeJournalCarrier`, which `Actor class >> spawn:with:`
  spawns for an evaluation's actor (ADR-035's WS-MV3b notes). No layout changed: `ActorSpec` keeps
  its fields, and an actor that declares nothing runs as before.
- *Since the slice's second review* an init turn declares only **bindings its spawner had, with the
  spawner's values** at the spawn, compared by identity: `prim_spawn` keeps the spawner's dynamic
  bindings in the same field as an *offer* — an Array of `binding, value` pairs and a last nil, its
  odd length telling it from a declaration —, `prim_declare_environment` fails on a pair the offer
  does not hold, and `materialise_turn` binds only an even Array and drops an offer at the first
  later turn. So an actor an evaluation starts — through `Actor class >> privateSpawn:spec:` too,
  or a `ChangeJournalCarrier` given another writer — cannot name another writer than the
  evaluation's (ADR-035's WS-MV3b notes, the second review). The cost: one Array per spawn whose
  spawner has bindings. `ChangeJournal class >> environmentOf:origin:` leaves a nil value out.
- *Since 2026-12-28* the record keeps **a copy** of the pairs. It had kept the caller's Array, so whoever stored
  something else into that after the comparison gave the later turns what the spawner never had.
  `prim_declare_environment` reads the Array once, through the barrier (an Array that is lent exclusively
  declares nothing: `AccessSuspended`), and compares and keeps what it has read, in an Array of the runtime's
  that is a value. The caller's stays the caller's.

## Amendment (ADR-035 slice WS-MV6: an actor's protocol, the spawn's caller, 2026-11-25)

The audit of ADR-035's WS-MV3b second review found that C.5's flat re-dispatch performs any
selector on the behaviour: whoever holds a service's reference — the change notifier's,
`PackageManager`'s and the Transcript's are class variables, which reflection reads — could send
it a private method of its class, `instVarAt:put:` or `perform:with:`, or an argument whose method
an `Object` method calls (`ifNotNil:` with a value of a program's own class), and so run any code
in the service's turn. And `Actor class >> privateSpawn:spec:` spawned an evaluation's actor past
`ChangeJournalCarrier`, writerless (WS-MV3b's stated residue). Built (ADR-035's WS-MV6 notes):

- **An actor's protocol.** `ActorMessage >> runOn:` asks the target `acceptsActorMessage:` with the
  turn's selector — read through the new primitive `actorMessageSelector` (`ActorMessage >>
  selector`; `mt_interp::actors::prim_message_selector`, registered last in `mt-facilities`'
  table, an immutable read; a turn never begins inside an attempt) — between `#actorTurnStarted`
  and the re-dispatch, and a target that answers false fails the turn with `InvalidArgument`
  before any of its methods runs (`ActorMessage >> refuseOn:`); `#actorTurnEnded` is reached as
  before. `Object >> acceptsActorMessage:` (Kernel-Actors) answers true, so that every actor runs
  as before; the services a program can reach override it with their protocol: the change
  notifier, `PackageManager`, `TranscriptService`, the change journal's recorder (`McpJournal`),
  the listener (`HttpServer`) and the sources writer. No layout changed: the message's selector
  slot was there. The cost (the review of slice WS-MV6, m2): about two sends more per turn — the
  primitive and `acceptsActorMessage:` —, some 1 % of an application actor's short turn; a
  service's turn adds a linear scan of its protocol list, up to 28 selectors.
- **The spawn's caller.** `actorSpawn` spawns only when the method sending `privateSpawn:spec:` is
  one of `Actor`'s own, either side — the sender's frame, a block's home method's class, compared
  by identity with the global `Actor` (`mt_interp::primitives::caller_instance_class`, now shared
  with `code_change_permitted`) — or inside the build's load step; elsewhere it fails before any
  effect and the method's body spawns through `spawn:with:`, which starts an evaluation's actor
  through the carrier, so that it carries the evaluation's writer. `spawn:with:` tells the class
  with `Behavior isClass:`: a class side that answered false to `isClass` took its actor past the
  carrier. What stays, as for the code-modifying classes: a method an evaluation adds to `Actor
  class`.

## Amendment (E.1: the specification of an actor is read once, 2026-12-26)

`actorSpawn` read the fields of its `ActorSpec` with `rt_slot`, the runtime's own read, which asks for no
authority. It judged the name, the reporter and the arguments, and it read each of the three again after
the allocations. E.1 calls the spec a value, but nothing makes a program complete it: `ActorSpec basicNew
setName: … arguments: …` spawned an actor as well. Such a spec is ordinary storage of its creator, which can
lend one slot of it (§4.23.3). A child that held `arguments` exclusively could put an Array of its creator
there between the check and the second read, and the actor held a reference that §15.1 refuses it. The
barrier refused every access to what it referred to. A name could become any object in the same way, after
which the reference could not be printed. And the creator read a slot at all that it had lent exclusively
(§4.15.6).

**Rule.** The primitive reads the seven fields once, through the barrier with the caller's authority
(`primitives::read_arguments`), before it judges anything. The copy is what it judges and what the actor
gets. It lies in `Interpreter::scratch` across the collection for a full actor table and every allocation.
A field that is lent exclusively is `AccessSuspended`, and one that the caller may not read
`OwnershipError`, before any effect. An envelope of a send needs none of this, since only the runtime makes
one and it is read-only.

A spec need not be completed: §15.12.1 says what a creation request fixes, not by which object, and
refusing one would stop programs that work. For the same reason the primitive doesn't complete it on the
creator's behalf.

**Tests.** `ActorCreationTest >> testALentFieldOfASpecificationIsNotRead`, on both executors and without a
race, and `testASpecificationThatIsNotCompletedCreatesAnActor`; `mt-facilities`'s
`an_actor_gets_what_was_judged_of_its_specification`, where another worker writes the name, the reporter or
the arguments at each stop from before the primitive to after its last allocation.

## Note (A.1, B.2, C.5: who sent a message, 2027-01-01)

Since WS-MV6 a service takes its protocol alone, whoever holds its reference. Within the protocol it believed the arguments. `PackageManager`'s
class side judged in the caller's process what an evaluation of a workspace may do, and then sent a message that said for whom the change is. An
evaluation that sent the message itself, with `PackageManager request: … withArguments:` or through `PackageManager service`, met no
check and named whom it liked. A check in the caller's process can always be passed by. The turn is where nobody passes by, and it knew
nothing of the sender but a pid, whose process may have ended.

**Rule.** A message carries, behind its four slots, `binding, value` pairs: the sender's `ChangeJournalBinding`s, who it changes code for and for which
workspace, as its process had them bound when the message was made, those whose value is admissible for the actor. An evaluation can't rebind
them (ADR-035, K.3), a child and an actor that it starts inherit them. The turn reads one with the primitive `actorSenderBinding`
(`ChangeJournalBinding >> valueOfSender`), and Smalltalk asks `ChangeJournal writerOfSender`, `originOfSender` and `isSentByWorkspaceEvaluation`. A message
of a process that has none bound, which is nearly every one, has four slots as before, and costs one test. What the runtime itself sends, a
spawn's init message and a report, carries none.

Not done: every dynamic binding of the sender. A turn starts with its actor's own environment (C.3), and a program's bindings don't reach it. Nor the
sender's process: it may have ended, and who it is would still have to be asked there.

No version of the layout changes. `SLOT_COUNT` is what every message has, the readers ask for at least that many, and an image with a message
from before says that nobody was named. ADR-035 has what the services do with it.

Tests: `MessageSenderTest`; the services' in ADR-035's note.

## Open questions (answered at the acceptance review, 2026-10-18)

1. **Admission behaviour per send?** Default: declared per mailbox (`ActorSpec admission:`,
   Companion §3.1), no per-send override; a later `send:…ifFull:` form could add one.
   *Closed at the acceptance review (2026-10-18):* as built, per mailbox; a per-send form when a use
   appears.
2. **Actor-owned data in a message to the same actor?** Default: refused, as for any recipient
   (restricted stage, §34.1); a later relaxation would let continuations carry actor-owned state.
   *Closed:* refused, as built; a relaxation would be an amendment.
   *Since 2027-01-01* (amendment "a reference that the sender has kept"): refused if the actor or a child of its turn sends it.
   §15.11.4 lets everybody else send it.
3. **Supervision** (§15.4)? Default: none; an actor stays available after any turn failure, an init
   failure closes it.
   *Closed:* none in the baseline; a supervision policy would be a later `ActorSpec` element.
4. **Reclaiming terminated actors' records?** Default: not in M3 (records live for the session,
   4096 by default); reclamation needs weak references to the reference object.
   *Assigned to M4's first slice (acceptance review, 2026-10-18; roadmap D17):* a terminated actor's
   record slot is reused, references check a generation number (no weak references needed), and
   `RuntimeDiagnostics actors` lists live actors; unreachable idle actors wait for weak references.
   *Done in M4 slice 0 (amendment "freeing actor records" above).*
5. **Declared initialization environment** (§13.3)? Default: empty in M3; `ActorSpec bindings:`
   (an Array of `DynamicBinding` → value associations, boundary-validated) when a use appears.
   *Closed:* empty; `ActorSpec bindings:` when a use appears. *Built differently* by ADR-035's
   slice WS-MV3b (2026-11-24): the init turn declares it (the amendment above).
6. **Asynchronous `Transcript`?** Default: yes, with draining at CLI boundaries and `Transcript
   flush` as a request.
   *Closed:* yes, as built by WS-E4.
7. **Who may close an actor?** Default: the spawner's process and the actor's own turns; services
   stop themselves on a `#stop` message.
   *Closed:* as built; an actor restored from an image is closed only by its own turns (A4.6).
8. **Waiting-admission fairness?** Default: FIFO hand-off among waiting senders (B.5), stronger
   than Companion §3.6 requires.
   *Closed:* FIFO hand-off, as built.
9. **Default reporter?** Default: the `Transcript` service; the service itself reports nowhere.
   *Closed:* as built, filled in by the corpus at spawn (WS-E4); no runtime default for actors
   spawned before the service.
10. **`SharedDictionary`?** Default: single writer by convention, the actor-owned dictionary
    documented as the multi-writer pattern; no enforcement.
    *Closed:* as built, documented in the class comments (WS-E4).
11. **`request:` answering a `Task`?** Default: yes (cancellation needs the owner-bound handle);
    `(anActor request: #x) value` reads as a future.
    *Closed:* yes, as built.
12. **Answering `self` from a request** (C.5)? Default: the actor's reference.
    *Closed:* the actor's reference, as built.

## Amendment (a unit goes with a transfer argument, 2027-01-01)

§15.11.2 to §15.11.5; replaces the "transfer envelope" of B.2 and B.4. There a `TransferResult` among the arguments moved its unit, which
§7.5 and §15.11.1 don't allow. It is refused now with `BoundaryViolation`, whose text names `TransferArgument root:unit:` (the
administrator, 2027-01-01).

**The object.** A `TransferArgument` is runtime-protected and has the unit's descriptor, the root and its state
(`mt_core::layout::transfer_argument`). The message takes along the object itself. So everybody who holds it sees `Accepted`, which
§15.11.2 asks for, and "the same argument reached more than once" is one object. The class is found by its name and is no well-known class.

**The boundary finds the arguments.** §15.11.2 lets one lie in a value. So the walk that judges a message's arguments
(`boundary::validate_message`) notes each one that it comes to (`MessageWalk`), and refuses it at every other boundary. It notes as well into which
sealed regions of the sender something refers. Whether these go along is known once every argument has been looked at, since a reference may
come before the argument that names its unit. What is left over is refused as the reference it is.

**What is asked, in which order** (`Interpreter::check_unit`, before the message is built and again inside the stop): the argument's state, which
everybody may know; who owns the unit, and whoever does not learns nothing else; the actor owns it already; the unit is
dissolved; something is lent. Then the unit's members (`judge_units`), outside the stop. `TransferUnit >> unseal` follows the same
order now: it told a previous owner whether the unit had been dissolved.

**The acceptance** is B.4's: inside the stop the message is accepted, each argument becomes `Accepted`, and the regions move, all or
none. What refuses a message has written nothing, so every argument is what it was.

## Amendment (a reference that the sender has kept, 2027-01-01)

§15.11.4: "The sender may pass a retained alias to the actor in a later message. It is then a reference into the actor's own storage
(§7.5)." Up to now such a message was refused like any with an actor-owned object (B.2, open question 2).

**Who may send one.** Whoever is neither the actor nor a structured child of its turn (`Interpreter::sends_from_outside`). Such a process can have
a reference into the actor's storage only from the time before the actor owned it, since no boundary lets one out. So nothing else has to be
asked: not which region it is, and not whether an earlier owner is noted for it. The actor's own references, and what it lends to
a child, stay refused as open question 2 has it.

**What it costs.** Nothing where nothing is an actor's: the walk refuses first, and only then is the sender looked at and the argument judged again.

**In a unit** it is an outgoing reference that is admissible for this recipient (§15.11.3; `Receiving::kept`). It passes and is not
looked into, as it is not the sender's to hand over. But the actor's object may hold a member of the unit, from the time when the unit was the
actor's, and the actor gets at that member then. `Member::Theirs` tells it from a shared object: where everybody is asked, the walk
goes on behind it. Where the owner alone is asked, nobody else holds anything of the unit, so nothing behind it can lead back.

**Who else gets at my regions** is asked now and then (ADR-011, "asked everybody"). The sender's own references into the storage of others
count there (`kept_by_the_owner`): the actor may have dropped such an object, and it gets at the sender's member by it as soon as the object comes
back to it. And so do the messages that wait for the asking actor, which can hold a member of its own units.

**Every holder has a name.** What others hold and what the asker holds are two lists, and the walks begin with them. What an actor holds is written down
once for both (`held_by_actor`), with every field of its record, so that a new field does not compile before it has a place. And the
build that compares every decision goes through the collector's own roots at each question: one that leads to anybody's storage and is in
neither list stops the program. Weak tables of the runtime are left aside, since nobody gets a reference out of them.

`MANYTALK_TRANSFER_ASKS=always` and `=never` order the question in the build that compares every decision; the same program
has to come to the same decisions with both.

**Between the look and the acceptance** the actor may hand the object on. Then the message holds a reference into somebody else's
storage, as it would if the actor had done so after the acceptance, and using it is `OwnershipError`. The sender has held the object all the
while, so a transfer by the actor has counted it as a member.

**A result by transfer** (§4.18) has no such rule in the specification, and is judged as before.

## Amendment (units of one message that refer to each other, 2027-01-02)

§15.11.3, §7.5, in the administrator's words of this day: an outgoing reference of one unit into another one that the same message transfers
is admissible, and so is one in a root that is a value; the arguments of one creation of an actor likewise. Until now each unit was
judged by itself, and such a message was refused, in whichever order the arguments came.

**All of them are judged together** (`Interpreter::judge_units`, `boundary::Units`): one walk from all the roots, in which an object of any of
the units is a member. So the program knows every unit before it looks at a reference of any, and the order of the arguments can't
change the decision. Nor can a unit leave something behind that another one leads to: what only the other unit holds is a member, goes along,
and refuses all of them if it may not.

*Not chosen*: a walk for each unit that lets references into the others pass. It would be as good where a whole region may go. But a member of one
unit that only another one holds is reached by no walk of its own unit. It would stay behind, unjudged, and the actor would get a reference to it.

The look at a whole region (ADR-011, "what lies in the region first") asks each region in turn and lets a reference into another unit pass, since
its object is judged where it lies. Only if everything in all of them may go, nothing else is asked. Otherwise the walk goes over all. A message
with many units goes through what its sender holds once now, and not once for each.

`held_outside` is still told for each region by itself: an alias of one unit says nothing about the others.

**Two sends** stay refused: whichever unit goes first refers to what the sender keeps. A unit that refers to one which the actor has already is
a kept reference, as above.

## Amendment (`Actor spawn:` is a short form, 2027-01-02)

The administrator's decision of 2027-01-01 and -02. §15.12.1 leaves the selectors to the implementation, and the specification doesn't name this one.
It stays, as the short form of `createWith:arguments:`, and has no rules of its own.

**What it takes**: a class, as before, whose `newActorBehaviour: nil` makes the receiver, by default `new`, or a safe callable without arguments. That is the class `ActorCreation` with the callable for its argument, as
in `createWith:arguments:`, but created by `actorSpawn`, without a handle. Going by way of the long form and dropping its handle was the first
version, and a mistake: the default reporter isn't told there of an exception that has been reported already, since somebody may ask the handle. It
answers the `ActorControl`, from which its creator gets the reference.

**What it refuses, before there is an actor**: an ordinary block and a `TransferResult` with `BoundaryViolation`, since neither may cross at all; a
`TransferArgument` with `InvalidArgument`, since it may, but not here; a safe callable with arguments and anything else with `InvalidArgument`. In a
transaction the refusal of the primitive, `TransactionEffectError`, comes before all of these (`spawn:with:` asks for the transaction first).

**What makes the receiver** is judged now whoever asks: `validate_receiver` held only where the creator had a handle. An ordinary block, a context or an
exception out of `newActorBehaviour:` fails the start, which is reported as the table above says, always as `#initialization`.

## Amendment (the creation of an actor with a handle for its start, 2027-01-01)

§15.12. `Actor spawn:` (E.1) stays as it is (and see the amendment of 2027-01-02). Beside it come `createWith:arguments:` and `createFrom:`, which answer an `ActorCreation`.

**One way through the runtime.** `prim_spawn`, `prim_create_with` and `prim_create_from` judge what they were given and reserve everything first, as E.1 has it.
Then everything is allocated, and `accept_creation` does the rest in one step, which allocates nothing: the actor with its home region,
its units, its receiver or its init message, and its handles. With units this step runs inside a world stop, like the acceptance of a message
with units, and by the same checks. A recipient that doesn't exist yet stands there as `NOBODY_YET`, an id that no actor has.

**By construction** the init turn runs `ActorCreation class >> newActorBehaviour:`, which evaluates the initializer with its
arguments. So an evaluation's actor is carried by `ChangeJournalCarrier` as before. The handle is the `Future` of the init message's child record, and its
settlement is that of any other: no new kind was needed.

**What is a receiver** (`validate_receiver`): the actor's own storage, data for repeated sharing, or a value of both.

**The turn starts with the acceptance,** as it always has. So the first row of §15.12.3's table on orders, a termination before the start, doesn't
occur here, which the text allows: nobody can tell it from a turn that was cancelled before its first step. An init turn that
ends without a receiver closes the actor, also if it was cancelled and not failed.

**Who hears of a failed start** (§15.4), whether or not anybody asks the handle:

| The start fails | Reported as the exception ends the process | The default reporter, the Transcript | A reporter that the creator has named |
|---|---|---|---|
| by an exception that nobody handles | once, with its place | not again | told |
| by a receiver that is none, or by a turn that can't be started | nothing: no exception has been on its way | told | told |
| for want of memory | the runtime's line on the process that ran out | told | told |
| of `Actor spawn:`, in any of these ways | as above | told | told |

So no failed start is silent, and a cancelled one is none. The report calls it `#initialization`, since `newActorBehaviour:` is nothing that the creator has
written. `Actor class` says whether the reporter is the default one, as it is `Actor class` that fills it in.

**By transfer** there is no init message, and the `Future` is published with the reference in the same step. What the bindings of an
evaluation are for its turns, no init turn can declare. So the creator hands them over, and they are compared with its own.

**What it answers** is allocated before the acceptance, in the creator's home region, whichever domain it has selected.

