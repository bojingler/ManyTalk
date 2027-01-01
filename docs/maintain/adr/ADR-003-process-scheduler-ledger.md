# ADR-003: Logical process, continuation, scheduler and admission ledger

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended";
evidence from spike `spikes/flat-loop` recorded below)
Date: 2026-10-17
Spec: §5 (logical processes and workers), §6 (child creation), §8 (cancellation), §8.11
(handles), §13.1 (turn exclusion), §27 (scheduling), §27.6 (admission resources), §28.1
(logical reflection), Companion §2 (callback identity), §4 (structured admission)

## Context

A `Process` is a managed schedulable continuation, not an OS thread (§5.2). Processes migrate
between workers and workers may help, without changing identity, context, handlers or authority
(§5.3). Cancellation is staged and cooperative, with runtime masking during mandatory settlement
(§8). Acceptance creates obligations that must be settleable even when allocation fails
(§27.6); settlement must never allocate (§27.6.8).

## Decision

**Process record** (runtime-protected identity object): `state`, `continuation`, `dyn_bindings`
(snapshot), `proc_local`, `cancel { requested: AtomicBool, reason, mask_depth }` for external
requests — kept apart from attempt-local derived cancellation, which lives in the ledger
(§16.7.12) — `pool`, `base_priority`, `trace`, `authority: AuthorityContext`, `child: LedgerIdx`,
`txn: Option<AttemptId>`, `wait_edge` (§31.1).

*Amended 2026-10-17 (ADR-011 B.1):* `wait_edge: Option<WaitReason>` with `mt_process::WaitReason =
Future | Claim | Lease | Mailbox | Checkpoint | Service | Sleep` (ids only), set by the scheduler
at park and cleared at wake into `last_wait`, which the re-executed primitive consumes.*

**Continuation**: a heap-allocated segmented logical stack (linked 8 KB segments) of frames
`{ method, pc, receiver, temps, operands, home: FrameId, epoch: AttemptEpoch, marker: None |
Unwind | Handler | RuntimeCleanup | AbortBoundary }`. The interpreter is a flat loop; no native
frame lives across a logical suspension point; primitives that re-enter Smalltalk push frames and
return to the loop. Migration hands the `Process` to another worker; helping runs another
process's continuation with *that* process's `AuthorityContext`, so identity, context, handlers
and authority are preserved by construction. `thisContext` is a lazy `ContextRef { pid,
frame_id, generation }` (§28.1); a boundary home descriptor is `{ pid, frame_id }` and
`CannotReturn` fires iff `pid ≠ active` (§5.4, §6.8.8). Handler search is interceptable at an
`AbortBoundary` frame before any outside predicate runs (§18.2). Checkpoints (§17.1) are
`{ entry frame, pc, log marks, rv }`, never a stack copy.

**Cancellation**: capability holders set `requested`; delivery happens only at `park()` (every
managed wait), explicit checks, and the safepoint poll when `mask_depth == 0`. Only the runtime
raises `mask_depth`, during continuation establishment, atomic publication, authority return and
mandatory settlement (§8.4). Delivery runs `Unwind` frames (`ensure:`), skips `Handler` frames
(§8.3), then settles. The terminal outcome is a write-once slot in the ledger child record with
failure-over-cancellation arbitration (§8.5, §8.9).

*Amended 2026-10-17 (ADR-011 B.2, B.4):* a request that arrives while the process waits is delivered at
the safepoint of the reissued send when it wakes (the `Resend` frame the park left behind), which
is equivalent to delivery at `park()`; the wait is left unperformed.*

**Scheduler**: N workers per pool (default N = cores), Chase–Lev deques plus a global injection
queue, stealing filtered by pool eligibility (§6.6), three priority bands under weighted
round-robin so base priority affects latency but never starves (§27.2). `park(p, reason)`
releases the worker (§13.1). A wait on a runnable, not-running, pool-eligible process may be
satisfied by running it (helping, §27.3); the scheduler — not the helper — checks actor
`active_turn` so helping can never start a second turn. One per-worker `attention` word, polled
at sends and backward branches, carries GC, quiescence and cancellation. A schedule-injection
hook (`Checkpoint reach: #name`) lets tests force orders. `--reference` replaces all of this with
one deterministic seedable worker.

*Amended 2026-10-17 (ADR-011 A.1–A.2):* `Step` gains `Parked(WaitReason)` and `Interpreter::park/unpark/
parked` move to `mt_sched::ProcessSlot`; band weights default `[1, 4, 16]`; the scheduler starts
with a mutex `WorkDeque` behind `push/pop/steal` and adopts Chase–Lev only with an ADR-007
amendment; the quantum and the seeded choices (band, quantum, unscripted checkpoints, wake order)
define reference mode. The multi-worker spike (`spikes/multi-worker-heap/RESULTS.md`) sets the
default pool size to cores − 1 rather than N = cores and has workers spin at safepoints instead of
parking for the handshake: at 15–16 busy threads the handshake p99 is OS preemption (45–66 µs,
ms tail) while at 12 it equals the median, and parking costs 98–136 µs median with a ms p99.*

*Accepted 2026-10-18 as built:* the default pool has cores − 1 workers; the deques are mutex
deques with batch stealing (ADR-011, "Implementation notes (M2 exit)"), and Chase–Lev deques are
not adopted.*

**Admission ledger** (§27.6): fixed-capacity slabs reserved at VM start, grown only outside
acceptance, intrusive links, registered as GC roots.

```
ChildRecord     { position, state, outcome_slot, external_cancel, derived_cancel { epoch, cause },
                  parent, scope, settle_next, hash, id, minimal_failure }
LeaseRecord     { principal, footprint, kind, grant_class, return_state, parent, first_child, next_sibling }
EndpointRecord  { state, recipient, unit, disposition_next }
AggregateRecord { failure_present, cancel_info, entries: [FailureEntry; K], omitted: u32 (saturating), truncated }
FailureEntry    { category, reason, origin, cancel_incorporated, detail_omitted, more_failures }   // 16 bytes, no references
```

`ledger.reserve(plan) -> Result<Reservation, AdmissionExhausted>` precedes every compound
acceptance (§27.6.2–27.6.3); acceptance flips the reserved records under the structured-op lock;
pre-acceptance failure releases them (Companion §4.1–4.3). Logical process identity (hash, id)
lives in `ChildRecord` from acceptance; the `Process` object and stack materialise lazily
(Companion §2.2); failure to materialise becomes a resource failure through the record
(§27.6.7). Settlement is native code walking ledger links, descendant-first for lease trees
(§27.6.8), under `mask_depth > 0`. Every allocation carries an `AllocationClass { Application,
Admission, Settlement, Reporting }`.

*Amended 2026-10-17 (ADR-011 C.1, C.3, G):* `ChildRecord` and `EndpointRecord` carry the fields of
ADR-011 C.3 (write-once `OutcomeSlot`, the shared `requested` word, `MinimalFailure`, `WaitList`,
the handle oop, result mode, control principal; endpoint recipient, producer, unit, root,
failure); a record lives from acceptance to settlement, which copies the terminal outcome into
the handle object and frees the record, so a settled handle needs no record. `Process` objects of
children are created eagerly at acceptance in both modes (the open question below is closed).
`AllocationClass` is `mt_core::AllocationClass`; the fault hook is `mt_ledger::check(point,
class, operation)`.*

**Published capacities (defaults, VM flags)**: 65 536 child records, 16 384 lease records,
16 384 endpoint records, 4 096 aggregate records, aggregate retention `K = 16` keeping the
earliest entries in the facility's declared aggregation order (§27.6.6). Exceeding a capacity at
admission is `AdmissionExhausted`, reported through the facility's pre-acceptance failure path.
*Lease and aggregate records arrive with M4; their capacities and `K` here are its targets
(accepted 2026-10-18).*

## Consequences

- Deep recursion costs segment allocation, not native stack; stack overflow is an ordinary
  resource failure. *True since the amendment "the bound of a process's stacks" (2026-12-28): until
  then nothing bounded the stacks, and Rust's allocator ended the program.*
- Every blocking primitive must be written as park/unpark; a primitive that blocks a worker is a
  bug.
- Slab sizes bound the number of simultaneously accepted obligations; the corpus documents the
  flags.
- A debug `#[global_allocator]` wrapper asserts that no allocation happens inside settlement
  paths.

## Implementation notes (M1c slice 1, 2026-10-17)

`mt-process` and `mt-interp` implement the single-worker core:

- `Process { pid, object, state, frames: Vec<Frame>, stack: Vec<Oop>, authority, cancel
  { requested: Arc<AtomicBool>, mask_depth }, dyn_bindings, proc_local, handlers, txn, epoch }`
  implements `Roots`. `Frame { kind: Method | Block | Native(NativeKind), marker: None | Unwind
  { done } | Handler { active } | RuntimeCleanup | AbortBoundary, code, pc, base, receiver,
  closure, outer, home, context, generation, epoch }`; `FrameRef { index, generation }` is the
  `ContextRef`. Native continuation kinds: `HandlerSearch`, `HandlerRun`, `UnwindContinue
  (Pending)`, `AfterFault`, `AllocateDuring`, `BuildDictionary`.
- Contexts materialise lazily into heap `Context` objects (tag `RUNTIME`) exactly when a block is
  created in the frame, `thisContext` is pushed, `exceptionSignal` records the signal context, or
  a `Context` primitive asks for a sender; arguments and temporaries then live in the context's
  indexed part for the rest of the frame's life. Closures copy nothing; `pushOuterTemporary`
  walks `OUTER`; `HOME` is the method context; `CannotReturn` fires for a stale `(FRAME_ID,
  GENERATION)` or a foreign `PROCESS`.
- Handler blocks run above the signal context under a `HandlerRun` continuation (so `ensure:`
  cleanups run when the `on:do:` frame unwinds, after the handler); active handler frames are
  skipped by searches; `Unwind` frames are marked done when armed or when the protected block
  returns normally (`MaskedCleanup` since slice WS-EN's amendment below), so a cleanup never runs
  twice; runtime-raised exceptions (`CannotReturn`,
  `OwnershipError`, `ImmutableError`, `SubscriptOutOfBounds`, `ProtectedSemanticsError`,
  `TransactionEffectError`, `mustBeBoolean`) are signalled mid-bytecode through an `AfterFault`
  frame whose resumption value completes the bytecode.
- `Interpreter::step` / `run` with `Step = Continue | Yield | Done | Terminated | Error`; a
  1 024-entry direct-mapped method cache keyed `(ClassIndex, selector)` stamped with the
  code-modification epoch and emptied on every collection; cancellation delivered at sends and
  backward jumps when `mask_depth == 0`, masked while a cleanup runs; `park`/`unpark` keep every
  non-running process traced. 130 primitive entries (105 implemented, 2 markers, 23 failing
  stubs) with a `primitive_table()` export of name → effect category.
- Measured (debug build, GC at every allocation): 100 000 nested sends = 1 200 010 steps in
  0.51 s on a 256 KB native stack; 42 tests.
- Slice 2 added `new_shared_process` (privileged boot machinery: a process whose allocation
  selection is the image-shared region, used by hosts to initialise the `#globals` instances),
  `spawn_send`, `start_send` and `continue_with` (re-arming a finished process), and the hosts
  rule: a process's objects are inspected only from inside that process or through a shared
  region — the CLI therefore evaluates `printString` inside the expression's process. 127 of 130
  primitives are implemented; the corpus ownership and safe-callable conformance suites pass from
  the kernel image.

## Implementation notes (M2 slice 1, 2026-10-17)

`mt-sched` and `mt-ledger` implement the reference executor and the ledger of ADR-011 A.1 and
C.3; `mt_interp::executor::Executor` is the loop. What this record described is now code, with
these adjustments: the scheduler holds every `Process` that is not being stepped
(`ProcessSlot`, indexed by pid, `Runnable | Running | Waiting | Terminal`, `wake_pending`);
`park` is a `Resend` native frame and cancellation is delivered at the safepoint of the reissued
send; the three bands are `VecDeque`s under weighted round-robin `[1, 4, 16]` with the band, the
quantum (only while another process is runnable), the wake order and the yield at an unscripted
checkpoint drawn from the seed; deadlock is structural (`deadlock: parked at #x waiting for
#y`); sleeps run on a virtual clock. The ledger's `Slab` has generations and an intrusive free
list, grows only at `reserve`, and `settle_child` runs inside a `NoAllocZone` (the debug
`#[global_allocator]` of `mt_heap::guard` asserts the "settlement never allocates" consequence
above, together with `Interpreter::alloc`). Every scheduled process, the CLI's root processes
included, has a `ChildRecord` and a `Future` handle; the record dies at settlement and the handle
carries the outcome. Lease and aggregate records, the Chase–Lev deque and the attention word
arrive with M4 and slice 2.

## Implementation notes (M2 slice 2, WS-A2, 2026-10-17)

The parallel executor of ADR-011 A.2 implements the scheduler paragraph above, with these
adjustments:

- **Workers.** `--parallel`/`--workers N` start N workers (default cores − 1); the CLI's thread
  is worker 0. Each worker has its own `Interpreter` (method cache, scratch, special oops) and
  its own heap handle. They share the scheduler, the ledger, the authority tables and the
  interpreter `World`.
- **Deques.** Each worker's deque is three band queues under one mutex (`WorkDeque`). The owner
  pops the front and requeues at the back (FIFO within a band, the service guarantee of §27.2
  per worker). Thieves take the back, high band first, pool-checked. The global injection queue
  takes wakes and spawns from threads that are not workers. Chase–Lev stays behind ADR-007.
- **Bands and pools.** The band is chosen by a deterministic weighted round-robin. One default
  pool is served by every worker; the second pool and `Task priority:` are not built.
- **Helping and parking.** Helping is `Scheduler::prefer` (B.5): the waiting worker takes the
  producer to the front of its own deque. `park()` releases the worker, and an idle worker
  waits on the scheduler's condition variable with its roots lent to the handshake.
- **The attention word.** It is `WorkerSlot.attention` in `mt-heap` and carries `SAFEPOINT`
  (collection or quiescence) and `STOP`. A request to cancel a waiting process wakes it instead:
  the request word is per process, and delivery stays at the reissued send's safepoint
  (ADR-011 B.4).
- **Parallel-mode differences.** Parallel mode uses the real clock and draws nothing from the
  seed. It confirms a suspected deadlock with the world stopped, and the per-test timeout
  defaults to 10 s.

*Amended 2026-10-18 (ADR-011, "Implementation notes (M2 exit)"):*

- *Deques.* They stay mutex-protected. A thief steals the front half of a victim's deque in one
  batch, and a spawn goes straight into the deque of a polling idle worker or into the pool's
  injection queue. An idle worker polls briefly, then sleeps on its own thread until a push
  claims it, and is never woken by every push. The measurements did not call for Chase–Lev: once
  the herd and the one-task steals were gone, the queue locks took about 1 % of the samples.
- *Bands.* `Task priority:` changes a child's band through `Scheduler::set_band`, wherever the
  child is. Children inherit their creator's band.
- *Pools.* `--secondary-pool N` adds a second pool with N workers and an injection queue of its
  own, so pool eligibility is structural. The reference executor's one worker serves every pool.
- *Ledger.* Child records are kept in 16 shards behind their own locks, and admission is counted
  in atomics.

The two open questions below are answered:

- *Collection inside allocation.* The discipline was kept and extended: allocation sites,
  quiescence sites and parks are GC points, and no oop lives in a Rust local across one.
  `MANYTALK_GC_STRESS=N` checks it in either mode.
- *Safepoint handshake.* It lives in `mt_heap::handshake`. A collection is led by the allocating
  worker; quiescence is led through `Interpreter::quiesce`, which runs `Heap::quiesce` and then
  the scheduler's `Quiescer::quiesce`, which flushes the parked processes' caches.

## Implementation notes (M3 WS-A4, 2026-10-18; ADR-017 A.2)

- **`ChildRecord.actor`** (and `ChildInit.actor`): every accepted message of an actor — the init
  message, a one-way send, a request — is a child record naming its actor, so admission,
  cancellation, waiters and settlement are the M2 machinery; `Ledger::actor_of(idx)` answers the
  actor (wait chains).
- **The actor table** (`mt_ledger::actors`): one `ActorRecord` per actor behind its own mutex,
  reached through a read-locked table of `Arc`s; the FIFO mailbox of `Queued { idx, pid, message,
  kind }`, the one `active` turn, the `pending` senders and the `handed` hand-offs of a waiting
  mailbox, counters for diagnostics. Records are never freed in M3, so an `ActorId` is the dense
  table index; the published capacity is `Capacities::actors` (default 4096, `--ledger-actors`).
  *Since M4 slice 0 (ADR-017 amendment "freeing actor records"):* a terminated actor's record is
  reclaimed once nothing holds it (`ActorRecord.holds`: its unfinished messages and the endpoints
  naming it), its slot reused under the next generation, so an `ActorId` is a slot and a
  generation like a `ChildIdx`, and the capacity bounds the actors that exist at once.
  Lock order: actor → child shard → endpoints. The operations are those of ADR-017 A.2
  (`reserve_actor`, `accept_actor`, `with_actor`, `accept_message`, `turn_ended`, `withdraw`,
  `close_actor`, `actor_of`) plus `register_pending` and `release_sender` for waiting admission.
- **`Process.turn`** (`mt_process::Turn { actor, kind }`): the actor and the message kind of a
  turn process, read by settlement; the authority is the context's `actor`, not this record.

## Amendment (ADR-018: structured obligations, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) amends this record. Decided there: **lease records**
and **scope records** with the operation's aggregate inline (B.2, E.2, D.1, D.5; K = 16 retained
failures by position), the published capacities `--ledger-leases` (16384) and
`--ledger-aggregates` (4096), and the lock order actor → scope → child shard → lease → endpoint;
**collection invocations are compact positions with lazy processes** (F.3), which revisits for
callbacks only the closed question of eager `Process` objects (forks and independent children keep
them), started by **drivers**, scheduler entries that are not processes (G.1); an owner waits on
`WaitReason::Scope`; **no process with structured obligations settles abruptly**: one that ends in
a fatal error cancels and settles its structured children first, then frees its scope records,
returns its leases and settles `Failed` (D.6); region records are freed with forgotten processes
and reclaimed actors (G.3, WS-A5's finding), and admission reserves tag credits (D.2).

*Built in slice M4.0 (2026-10-18; ADR-018 A.1, A.4, A.5, "Implementation notes (M4.0)"):*

- **`Pid` is 48 bits** (`mt_core::Pid(u64)` below 2⁴⁸), never reused and never wrapping:
  `Scheduler::next_pid` answers `None` once the space is spent, which every admission turns into a
  resource failure before acceptance. The scheduler's slot table and the world's pid-keyed tables
  follow.
- **The ledger's types and capacities**: `LeaseRecord` with `LeaseKind`, `GrantClass`,
  `LeaseState`, `Holder` and `Issuer`; `ScopeRecord` with `ScopeState`, `ScopeKind`,
  `PositionState`, `RecordedOutcome` and its inline `Aggregate`; `Capacities { leases,
  aggregates }`; `Plan { children: u32, endpoints: u32, leases: u32, scopes: u16 }`, whose lease and
  scope counts `reserve` commits against their capacities, all or none. No slab accepts a lease or
  a scope record before WS-A6 and WS-F3.
- **The minimal failure record keeps its origin unpacked** (ADR-011 C.3 as amended): 24 bytes,
  the packed SmallInteger 24 bits (category, reason, flags), the origin written by settlement into
  the handle's `ORIGIN` slot; `settle_child` hands the publisher the record's pid. `OutcomeSlot`
  keeps the origin beside the packed bits.
- **Processes**: `WaitReason::Scope(ScopeIdx)` (kind `#scope`) and `WaitReason::Lease(LeaseIdx)`;
  `Process.invocation`; the sticky cancellation word of a structured child
  (`Cancellation::sticky`); `Marker::ScopeBoundary`, `NativeKind::ScopeExit` and
  `NativeKind::StructuredJoin`, declared and not yet pushed.

*Built by WS-A7, slice A7.1 (2026-10-18; ADR-018 G.2–G.3, "Implementation notes (WS-A7, slice
A7.1)"):* a child's `Process` object is still created eagerly at acceptance, but runtime-protected
and without a region: the child's region is created at its first allocation from the tag credit
`childCreate` reserves with the ledger record (`Process::tag_credit`). `Scheduler::forget_settled`
records each pid it forgets for the next retirement batch (`take_forgotten`), which
`Executor::run_one` asks for at every scheduling decision and `Executor::forget` forces; region
records are freed there, never in settlement proper.

*Built by WS-A7, slice A7.2 (2026-10-18; ADR-018 G.1, "Implementation notes (WS-A7, slice
A7.2)"):* a collection's or reduction's invocations are started by **drivers**, slots of kind
`SlotKind::Driver(scope)` without a process and with ids beyond the pid space, runnable entries of
the bands like processes: as many as the pool has workers at admission (one in reference mode),
one more when a settlement makes a position ready and none is live. A driver step
(`Executor::run_driver`) claims up to 16 ready positions (one in reference mode), materialises
them at once and requeues itself behind them; one that finds nothing ready retires. An owner that
joins its operation helps a runnable driver of it (`helper_hint` for `WaitReason::Scope`).

*Built by WS-A7, slice A7.3 (2026-10-18; ADR-018 G.4–G.5, "Implementation notes (WS-A7, slice
A7.3)"):* the per-invocation path. A scope record shares what never changes while its positions
run — operands, consumers, endpoints, plan leases as `Arc` slices — and its member states
(`MemberStates`: a collection's or reduction's per-position states and every scope's unsettled
count) with the `OperationView` each worker caches, so a collection's successful invocation
settles by a compare-and-swap and a decrement (`Ledger::settle_succeeded`) and only the last one
takes the slab's lock. An invocation's native `Process` is re-armed from a settled one
(`Process::rearm`, `Cancellation::rearm_sticky`). Under the parallel executor a driver runs the
positions it claims on its own worker (`Executor::run_claimed`): each process gets a slot that is
`Running` from the start (`Scheduler::install_running`) and is not one of the live count until it
yields or parks (`ProcessSlot::counted`, set by `requeue` and `park`), when the rest of the claim is
spawned on the driver's worker (`Scheduler::spawn_local`). A forgotten slot is re-used by its
thread; the forgotten count is published per worker in steps of 32; the lease table counts its
holders per bucket of pids (`HolderFilter`) for lock-free negative answers.

## Amendment (ADR-018 A9: default allocation leases, 2026-10-19)

ADR-018's amendment A9 (M4's follow-up slice, after the Foundation revision of 2026-10-19) changes
two ledger records and no capacity:

- **`LeaseRecord`** loses its redelegation depth: `delegable: bool` replaces the depth byte
  (§4.22.2 as revised), and `default_children: AtomicU32` counts the live default allocation
  leases beneath an explicit lease (`Ledger::add_default_children`, `end_default_child`).
  `begin_lease_return`, `push_lease_waiter` and `finish_lease_return` treat a non-zero count like
  a live sub-lease, so an explicit return waits for the structured children forked under the
  lease (§4.22.6), its waiters woken when the count reaches zero.
- **`ScopeRecord` and `OperationView`** carry the operation's `DefaultAllocation { region,
  parent, lease, quota }` — the destination its positions allocate into — so a collection's
  invocations need no record of their own (ADR-018 F.3, G.4 unchanged). A fork's child receives
  its default in its `AuthorityContext` at materialisation. Settlement ends the default lease
  inside settlement proper, allocation-free, beside the child's other leases (§27.6.8), and the
  operation's end gives back its group's counts.

Admission is unchanged: no record, no write lock and one tag credit per allocating child.

## Amendment (ADR-019: attempts, their frames and the mode switch, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) amends the process and frame model for transactions. A process inside a transaction
carries its **attempt record** (`Process.attempt`, B.3: ids, read version, undo log, read set, redo
buffer, entry checkpoint, chunks, quota charges, deferred blocks) beside `Process.txn`, the one-load
test, and the receiving domain's **reserved `TransactionFailure`** (`Process.reserved_failure`,
L.7); both move with the process and are traced with it. New native frames: the transaction's
**boundary frame** (`NativeKind::AtomicBoundary`, marked `Marker::AbortBoundary` while the body
runs; phases `Body`, `Exit { transfer }` and `Retry { wait }`, B.4–B.6), the **`AccessWait` frame**
of a queued waiting access, below its `Resend` frame and marked `RuntimeCleanup` (I.2), and the
**`ReExecute` frame** of a bytecode parked on a transaction-local grant (A.5, F.3). A new wait,
**`WaitReason::Access`** (kind `#access`). A step that begins or ends an attempt answers
**`Step::ModeSwitch`**, which the run loop absorbs by re-dispatching before the next instruction
(C.1). The checkpoint of §17.1 is `{ boundary frame, operand height, log marks, rv, per-process
snapshot }`, never a stack copy (B.4); the checkpoints that follow an effect are arrived at through
`frame_checkpoint` on the boundary frame, whose phase records what is done (P); a fatal end inside
an attempt rolls back before settlement publishes the outcome (B.7); attempts are attached to the
worker that runs them and detached in `end_run`, per quantum (B.8).

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* `mt_process::attempt`
(`Attempt`, `UndoLog`, `EntryCheckpoint`, `ChunkRanges`, `QuotaCharges`, `LayerMarks`, `Census`,
`RetryWait`); `Process.attempt` and `Process.reserved_failure`, traced, emptied and re-armed;
`NativeKind::AtomicBoundary` with `AtomicPhase` and `NativeKind::AccessWait { queue, ticket }`
(the frame record's size unchanged), neither pushed nor stepped yet; `WaitReason::Access`;
`Step::ModeSwitch`, which `run_for`, `run` and the public `step` absorb, so no caller sees it.
The rest is the streams': entry, commit, retry and abort (WS-T1), the access queue and its hook
(WS-A9.2), the `ReExecute` frame (WS-A9.3).

*Built in slice WS-A9.3 (2026-10-21; ADR-019 A.4 as amended, F.3):* `NativeKind::ReExecute {
lease }`, marked `RuntimeCleanup` over a fresh receiver slot, above the frame of a bytecode parked
on a transaction-local grant (the frame's `pc` left at the instruction): stepped, it runs the
safepoint — a cancellation delivered there leaves the instruction unperformed — and leaves, and
the instruction executes again; its drop hook leaves the lease queue's registration
(`AccessExit::leave_lease`, the trait's third method, which `leave_access_waits` calls too at a
fatal end). The retry point gains `RetryWait::Lease { lease }` and `RetryWait::Pending { storage
}`. The ledger's `Holder` gains `Attempt(AttemptId)`, the holder of a transaction-local grant the
grant API gives a live attempt, which its record lists and returns at every end of the attempt.
The frame record's size is unchanged.

## Amendment (ADR-020: closed children in the ledger, the frames and the waits, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends the process and ledger model for closed child transactions. The ledger still keeps
no attempt record. `ScopeRecord` gains `transactional` and the derived decision (ADR-020 E.4), its
per-position states `complete` (an outcome handed in, not yet established) and `reexecuting`, its
oops the Array of the members' `Process` objects, allocated at admission (A.4, B.5);
`ChildRecord.derived_cancel` is removed — external and derived cancellation stay apart, the derived
one on the operation (hook 5 of ADR-006 as M6 builds it). A new wait, **`WaitReason::Turn`** (kind
`#turn`): a member that has handed its outcome to its family and waits for its establishment, or
(M6b) a candidate waiting for its turn (J.3). New native frames: a layer's **`NestedBoundary`** and
a member's **`ChildBoundary`**, both marked `Marker::AbortBoundary` while their body runs (A.2); the
`ReExecute` frame gains the turn's wait. A member settles after its establishment (H.3).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* `DerivedCancel` lives in `mt_ledger::scopes` and `ChildRecord`'s field is gone;
`ScopeRecord.transactional`, `derived` and `processes` (traced), unset — `ScopeInit` is unchanged —;
`PositionState::Complete` (6) and `Reexecuting` (7). `NativeKind::NestedBoundary { phase }` and
`ChildBoundary { phase }` with their phases, never pushed; `ReExecute { wait: ReExecuteWait }`,
whose `Lease` is WS-A9.3's frame and whose `Turn(ScopeIdx)` is declared; `WaitReason::Turn(ScopeIdx)`,
which registers nothing; `Process.pending`, a waiter's registration in a pending count (ADR-020
I.5); the attempt record's new fields and `mt_process::family`'s types, traced. The frame record's
size is unchanged: `NativeKind` stays 48 bytes, asserted at compile time. The rest is the streams':
layers (WS-T3.1), families, members and the turn (WS-F4.1, WS-F4.2), the pending registration
(WS-A10.1).

## Amendment (ADR-022: helper entries, the slot protocol, `#level0`, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: a Level 0 attempt is a schedulable entry
(`SlotKind::Helper(Level0Ref)`, a token with ids beside the drivers'), offered to the issuing
worker's deque and taken by a thief or by the continuation itself (helping as a `prefer`-like claim,
H.1); its slot protocol — `Issued`, `Running`, `Preempted`, `Held`, `Done`, `Dropped` with
generations, the shell always rooted by one party — is a new hand-over primitive with a model check
(H10, K.3); `WaitReason::Level0(slot)`, kind `#level0`, is a managed wait and a cancellation point
whose park re-checks the slot; `run_for`'s dispatch gains the shell's and the flag's branches; the
reference executor's seeded decisions interleave the entry (F.4); `Process` gains `level0` and
`kind`.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):*
`SlotKind::Helper(Level0Ref)`, with ids from `mt_sched::HELPER_IDS` (2⁶²) up, beyond the drivers';
`Scheduler::offer_level0`, `claim_level0` (answering a `Level0Claim`), `requeue_level0`,
`retire_level0`, `helper_of`, `is_helper`, the `Helper` arm of `pick` — a stale token retired before
the executor sees it —, `park_level0` and `wake_level0`; `mt_process::level0` (`Level0Table`,
`Level0Slot`, `Level0State`, `Level0Ref`, `Level0Issue`, `DropCause`, `LEVEL0_SLOTS`), a slot's
state and generation one word, so that every transition is one compare-and-swap of both;
`WaitReason::Level0` (kind `level0`); `Process.kind` (`ProcessKind::Logical` for every process) and
`Process.level0` (`None` for every process; an `Arc`, traced with the process); `run_for`'s dispatch
in C.4's order. Everything is called by nothing and tested in isolation.

*As built in slice WS-L1.1 (2026-10-29; ADR-022 "Implementation notes of slice L1.1"):* under
`--level0` a candidate send's issue offers the helper entry (`offer_level0`), a worker that picks it
claims the shell and runs it in the `Speculative` mode for its quanta (`Executor::run_helper`,
`run_level0_attempt`), handing it back preempted, done or dropped; the continuation that observes
an unclaimed attempt helps — the owner's claim, the shell run on its own worker with the owner lent
to the handshake — and one that observes a running or held attempt parks on `WaitReason::Level0`
(`park_level0`), woken by the helper's publication (`wake_level0`). The executor's arm tests
`is_helper` before `is_driver`. A shell is a `Process` of kind `ProcessKind::Shell { owner, slot }`
whose object slot is the owner's `Process` object (a departure from C.2's `Oop::NULL`: the contexts
the attempt materialises name it) and whose pid is the owner's; it is never admitted as a process,
holds no ledger record and is traced by the owner's table or the worker that runs it. A terminating
process drops its live attempts (`Executor::settle` calls `Interpreter::level0_end`); a cancellation
drops them before its delivery (C.8, the `unwind` hook). Without the flag nothing of it runs.

## Amendment (ADR-036 B.10: the frame record and the stacks' type; slice WS-J1a, 2026-12-02)

ADR-036 B.10 as built (the administrator's decision D164 (1); slice WS-J1a), for every build, the
JIT off included:

- **The two stacks are `mt_core::Stack`s**: `Process.stack` a `Stack<Oop>`, `Process.frames` a
  `FrameStack` — the records' `Stack<Frame>` with the generation counter `push_frame` stamps beside
  its header, one `#[repr(C)]` record. A `Stack`'s header is `#[repr(C)]` — the first element's
  address, the length, the capacity — over storage it owns (a `Vec`'s, taken apart and put together
  again when it grows or drops), with the safe operations the interpreter used on `Vec` and the
  slice's through `Deref`, so that the continuation stays plain data and every caller reads as
  before. Its raw parts are lent to compiled code, which writes elements within the capacity and the
  value stack's length at every exit and before every helper call, and reads them again after;
  Rust and compiled code never touch the stacks at once.
- **`Frame` is `#[repr(C)]`**, its fields in a fixed order (the larger first), **`FrameKind` and
  `Marker` `#[repr(C, u8)]`** (`Method` 0, `Block` 1, `Native` 2; `Marker::None` 0): 160 bytes where
  Rust's layout packed 136 — the C layouts give up `FrameKind`'s niche (8 bytes), and the code field
  adds 24. Compiled code reads the record at fixed offsets and tests the tag bytes directly.
- **The code field**: `jit_index` and `jit_flush` — the compiled code's index in the code table and
  the table's flush count under which it was written, 0 for none; a flush (slice J1b) advances the
  count, and in slice J1a, whose code is per worker, every worker's table counts from a number no
  other table holds, so that a frame another worker ran last is looked up afresh —; `jit_cont` and
  `jit_cont_pc`, a compiled send's native continuation and the `pc` it belongs to, written from
  slice J1b on. `Frame::new` zeroes it; the interpreter never reads or clears it.

What the larger record and the stack type cost the interpreter is read by the flag-off guard rows
(ADR-036 B.9; `crates/mt-conformance/benches/RESULTS.md`, "J1a: the flag-off guard rows (WS-J1a)").

## Amendment (ADR-036 B.10: the code field as compiled sends use it; slice WS-J1b, 2026-12-02)

The record's layout is unchanged; what its code field holds is J1b's (ADR-036 B.10 as built):

- **`jit_index` and `jit_flush`** name an entry of the session's one code table (A.3's P2: code is
  shared by the workers since slice J1b) under the region's flush count, which every flush
  advances to a number no earlier table or flush used: a frame another worker ran last finds its
  code where it left it, a frame from before a flush finds it gone.
- **`jit_cont` is not an address**: it holds the send site's ordinal in its method plus one, 0 for
  none, beside `jit_cont_pc`, the `pc` after that send. A compiled return looks the continuation up
  in the returning worker's own table of the caller's code by that ordinal and jumps there only
  when its `pc` is the caller's `pc` and `jit_cont_pc`, the caller's code field current: a frame
  record is the runtime's to write, so compiled code jumps only to addresses of its own tables
  (memory safety does not rest on the runtime, ADR-036 B.10). B.10's "the native continuation"
  is this ordinal; the lookup costs a bounds check and two loads over the address's one.
- **Who writes it**: compiled code, at every send (the frame's `pc`, `jit_cont_pc` and `jit_cont`)
  and in every frame record it pushes (the callee's index and the flush count, no continuation);
  `run_jit`'s look, when it stamps a frame with its code found afresh (the continuation cleared
  then, since it belonged to the code the field named before). The interpreter still never reads or
  writes it.

## Amendment (ADR-036 B.10: the code field's mode bit; slice WS-J3b1, 2026-12-05)

The record's layout is unchanged. **Bit 31 of `jit_flush` marks the compiled code's mode**: set
for code of the `InAttempt` mode (code run inside a transaction's attempt, ADR-036 D.3), clear for
`Plain` code. Flush counts leave the bit free (`mt-jit`'s process-wide counter is masked to its
low 31 bits and skips 0, wrapping through the bit), so the field reads as "index `jit_index` of
flush count `jit_flush & 0x7FFF_FFFF`, in the mode of bit 31". A run of compiled code is one mode:
its sends stamp the frames they push with its mode's bit, its returns go on in a caller's code
only where the caller's field carries the same stamp, bit included, and `run_jit`'s look of the
other mode finds the field stale and looks the frame's code up again. The interpreter still never
reads or writes it.

## Amendment (the cleanup after a normal end is masked too; slice WS-EN, 2026-12-22)

The rule above, "masked while a cleanup runs", held on the unwinder's path alone: `arm_cleanup`
raises the mask and its `UnwindContinue` frame releases it. When a protected block returned
normally, `return_from_top` marked the `ensure:` activation done, and its body then sent `value` to
the cleanup unmasked. A cancellation accepted at that send, or in the cleanup, found the frame done:
the cleanup never ran, or was cut off, although §8.3 says "Required `ensure:` cleanup executes" and
§8.5 lets a terminal outcome be established "only after required cleanup and settlement". It needed
no unusual timing: a request made by the protected block's last send always hit it. The defect is as
old as the interpreter (0.1.0).

A cleanup may not run twice, so the request has to wait:

- `Marker` has one more case, **`MaskedCleanup`**, after the others, so that no tag byte moves. The
  payload of `Unwind` keeps its meaning, `done` now set by the unwinder alone.
- `return_from_top` calls `Process::protected_block_returned` on the frame it returns into: an
  `Unwind { done: false }` frame becomes `MaskedCleanup` and `mask_depth` goes up by one, in the
  same step as the return, so that no safepoint lies between.
- `Process::run_drop_hook` lowers `mask_depth` when a `MaskedCleanup` frame leaves the stack. Every
  way off passes it: the return, a non-local return out of the cleanup, an exception's return or
  retry, an attempt's or a Level 0 segment's discarded frames, the process's end. A request recorded
  meanwhile is delivered at the next safepoint after that, or finds none and the process completes
  (§8.5's first rule).
- The unwinder's path is unchanged and holds one mask, its continuation frame's:
  `next_cleanup_above` passes over a `MaskedCleanup` frame as over a done one.
- `ifCurtailed:` shares the marker. It sends nothing after its receiver returned, so its mask covers
  its own return alone, and what it does is unchanged.
- Compiled code needs no change: it exits for a marker method's send and for a return from or into a
  frame with a marker (ADR-036), and its polls read `mask_depth` ahead of the request.
- Level 0 issues no attempt from a masked process (ADR-022 C.1 item 3), so none from a cleanup. A
  chain's recovery compares the mask with its checkpoint's after the segment's frames are dropped,
  no longer before (ADR-028 I.1).

**What it means for a program.** A wait in a cleanup is no cancellation point, however the receiver
ended; a cleanup that never ends cannot be cancelled. Both held already for every cleanup the
unwinder runs. The cost is one test of the marker byte for each method or block activation the
interpreter pops, three instructions on AArch64, and an addition and a subtraction for each
`ensure:` whose receiver completes; a return compiled code links does not reach the test.

## Amendment (no handler ends an accepted cancellation; slice WS-CX, 2026-12-23)

*Replaced in part by the amendment of slice NF1 below: a handler outside the cleanup is no longer
asked. The test names in this amendment are those of 0.9.2.*

The unwinder keeps the transfer it runs a cleanup for in that cleanup's `UnwindContinue` frame. An
error in the cleanup that a handler outside it handled made a second transfer, the handler's, whose
target lies below that frame: the frame was dropped, and with it the transfer it held. For a
non-local return or another handler's return that is right, the later transfer replaces the earlier.
For an accepted cancellation it is not: "Ordinary exception handlers cannot resume or suppress this
transfer" (§8.3). The process went on as if not cancelled, in every release since 0.1.0. The
administrator decided that it is cancelled anyway (D212).

**The rule.** A cleanup that an accepted cancellation runs is as far as any other transfer goes. The
handler is found and runs as always; where its transfer would leave the cleanup, the cleanup ends
there and the cancellation goes on. The transfer's value is dropped, nothing is evaluated again, and
the cleanups below run once each.

- `Marker` has one more case, **`CancellationCleanup`**, after the others, so that no tag byte
  moves. `Process::arm_cleanup` gives it to the `UnwindContinue` frame when the pending transfer is
  `Terminate(Cancelled)`, or a `Terminate(Unhandled)` that finds a frame so marked above the
  cleanup it arms. So the mark goes on from one cleanup to the next as long as the failure that took
  the cancellation's place unwinds, however each of them ends — by its error, normally, or because a
  transfer out of it was stopped: `end_cleanup` leaves the marked frame on the stack, and `unwind`
  drops it at the next cleanup or boundary, its mask with it.
- `Interpreter::unwind` looks, for every transfer but a `Terminate`, for the innermost marked frame
  above the transfer's floor. If no cleanup and no boundary lies above it, it drops the frames above
  it and ends the cleanup as its own return does (`end_cleanup`).
- The look costs nothing without a mask, which every marked frame holds; under one it reads the
  markers of the frames above the floor, as the look for the next cleanup does.

**Which transfers.** The test names are `CleanupCancellationTest`'s.

| What happens in the cancellation's cleanup | Then | Decided by |
|---|---|---|
| A handler outside it returns, falls off its end, `retry`, `retryUsing:` (`testNoHandlerOutsideTheCleanupEndsTheCancellation`) | cancelled | §8.3, "cannot resume or suppress" |
| `^` out of it (`testANonLocalReturnOutOfACancellationsCleanup`) | cancelled | §8.5, "ordinary successful return does not override it" |
| A handler outside resumes the cleanup's exception (`testAResumptionInsideTheCleanup`) | the cleanup goes on, then cancelled | nothing leaves it |
| The cleanup of a handler sends that handler's exception `return:`, `retry`, `retryUsing:` or `resume:` (`testTheCleanupOfAHandlerLeavesWithItsException`) | cancelled | §8.3 |
| The handler sends `pass`, `outer` or `signal` (`testTheHandlerForwards`) | the handler found next decides, by this table | §8.3 |
| The handler fails (`testAnErrorInTheHandlerHandledFurtherOut`, `testAnUnhandledErrorInTheHandler`) | handled further out: cancelled; unhandled: failed | §8.3; §8.5, "escaping cancellation cleanup produces failure" |
| A later cleanup fails too (`testEveryCleanupRunsOnceAndTheHandlerForEachError`, `testAnUnhandledErrorInALaterCleanup`) | the same, for each | the same |
| The cleanup's error is unhandled, and a handler handles a later cleanup's, the next one's or another's after it (`testAFailureOfTheCleanupIsNotEndedByALaterCleanupsError`, `testAFailureOfTheCleanupOutlivesEveryLaterCleanup`) | failed, with the first error | §8.5 |
| `ensure:` and `ifCurtailed:` inside the cleanup (`testCleanupsInsideACancellationsCleanup`) | the transfer runs them first, then cancelled | §8.3, "Required `ensure:` cleanup executes" |

**Unchanged.** A handler the cleanup establishes itself (§8.3's last sentence): its transfer's
target lies inside. An error nothing handles: failed (§8.5). A cleanup after a normal end while a
request waits, the amendment above: nothing is accepted yet, so an error's transfer goes its way and
the request is delivered at the next point after the cleanup. An unhandled error's own unwinding,
without a cancellation: a handler that handles an error of one of its cleanups still ends it, as
before; neither §8.3 nor D212 speaks of it.

**Scopes, collections and transactions.** Their boundaries keep what they did, because the
specification gives them an arbitration of their own:

- *The error reaches a scope's boundary between the cleanup and the handler*: §8.9's table, "F, with
  or without C: Failure", an exception escaping required cleanup being a reportable failure. The
  scope signals `ScopeFailure` below its boundary. What handles it goes on: the cancellation "is not
  delivered a second time merely because the resulting failure is handled", and §8.9 says itself
  that this is no suppression by an ordinary handler. The failure "retains applicable cancellation
  information", which it did only where a child had been cancelled; a failure that reaches the
  boundary from a marked frame records the body's acceptance now
  (`testAScopesFailureReplacesTheCancellationItsBodyAccepted`,
  `testAScopesFailureFromAnExceptionThatIsNoErrorRetainsTheCancellation`). A parallel collection's
  or reduction's callback fails in the same way, as a child.
- *The error reaches a transaction's or a layer's boundary*: §8.7, "An exception escaping
  cancellation cleanup follows the transaction failure-export protocol". The transaction is rolled
  back, its failure signalled below, and what handles that goes on
  (`testATransactionsFailureReplacesTheCancellation`, `testALayersFailureReplacesTheCancellation`).
- *On the way to such a boundary* the failure is marked like one on its way out of the process: a
  handler inside the facility that handles a later cleanup's error does not end it
  (`testAFailureOfTheCleanupOutlivesLaterCleanupsInAScope`,
  `testAFailureOfTheCleanupOutlivesLaterCleanupsInATransaction`).
- *Below the boundary* the mark is the pending transfer's again. A boundary that hands the
  cancellation on hands on a `Terminate(Cancelled)`, whose cleanups are marked
  (`testACancellationGoesOnBelowABoundary`). One that signals its failure has put it in the
  cancellation's place, §8.9 delivers the cancellation no second time, and the failure is an
  ordinary one: unhandled, it unwinds without the mark
  (`testAFacilitysFailureIsAnOrdinaryOneBelowItsBoundary`).
- *A conflict in a cleanup that runs after another had failed*: "Retry does not erase independently
  delivered cancellation" (§17.3). `retry_attempt_for` cancelled the transaction only while the
  transfer pending was the cancellation itself, and else retried it, the cancellation lost; it looks
  for the mark now. The failure is the discarded attempt's
  (`testAConflictAfterAFailedCleanupErasesNoCancellation`). A retry after that failure had reached a
  layer's boundary or the transaction's, where no marked frame is left, re-arms the request
  (ADR-020 E.5 as amended).
- *A `Warning` or `Notification` passes a scope's boundary to its handler, or a `^` leaves through
  it*: no failure is established, so §8.9's "No F, but C: Cancellation" holds, and the rule with it
  (`testAScopeEstablishesNoFailureFromAWarningOfItsCancelledBody`,
  `testAScopeEstablishesNoFailureFromAReturnOfItsCancelledBody`).
- *The handler, or the target of the `^`, inside the transaction*: the rule holds, and the
  cancellation, going on, rolls the transaction back (§8.7, "discards tentative contributions").
  Before, the handler's return let the block go on to its commit, and a `^` out of the cleanup
  committed (`testAHandlerInACancelledTransaction`, `testAHandlerInACancelledLayer`,
  `testANonLocalReturnOutOfACancelledTransaction`).
- *A scope or a transaction that the cleanup itself opened*: it lies above the marked frame and acts
  first, as for every transfer; a transaction commits what a `^` leaves it with (ADR-019 B.5). Its
  failure is an error of the cleanup, and the rule holds for it: the cancellation was accepted
  outside the facility, so its arbitration incorporates none (`testAScopeOfTheCleanupFails`,
  `testATransactionOfTheCleanupCommitsWhatLeavesIt`).
- *A cancellation a join delivers* (§8.8) "initiates the same non-resumable cancellation control
  transfer specified in §8.3": the same rule (`testACancellationAJoinDeliversOutlivesAHandler`).

**Every kind of execution** has this one unwinder: a task, a future, a scope's fork, a collection's
callback inside and outside a transaction, an actor's turn (each a test of the class), and a process
no task owns (`mt-interp`'s `tests/jit.rs`, with compiled code off, on and under stress). A fork or
a callback that wrongly went on was never cancelled again, since a member keeps the acceptance of
its scope's request (ADR-018 E.4).

**What it means for a program.** A handler that catches a cleanup's error runs above the cleanup and
under its mask: a wait in it is no cancellation point, and one that never ends cannot be cancelled,
as holds for the cleanup (`testAWaitInTheHandlerIsNoCancellationPoint`). A second request is of use
only to a process that handled a facility's failure and goes on (§8.9: "A distinct pending
cancellation request remains subject to the ordinary cancellation protocol").

## Amendment (0.10.0: the extent of an initialization rule, 2026-12-24)

`NativeKind::RuleExtent { facility, scope, outer }`, marked `RuntimeCleanup`, is the frame of an
initialization rule's evaluation (§4.9.4, §4.9.5, §6.4; ADR-021 F.1's amendment). `scope` is
`RuleScope::WriteOnce`, `Local` for a process-local binding's rule, which restricts nothing and is not
handed to a child, or, for the block of an `afterCommit:` that a write-once rule runs at once,
`Deferred`; `outer` is what the process's kind was, which the frame's drop hook restores on every
exit. `ProcessKind` gains `Rule`: a logical process that evaluates a write-once rule, or a
structured child of one. `Process.rules`, traced, emptied and re-armed with the record, holds the
evaluations the process was created in. `NativeKind` stays 48 bytes.

## Amendment (an exit's cleanup is a floor for handlers; slice NF1, 2026-12-24)

This replaces the rule of the amendment above (D212), which the Foundation of 2026-12-24 no longer
allows. That amendment let the handler outside a cancellation's cleanup run and then went on with the
cancellation. §8.3 says now that a handler "established by the invoker outside the cleanup in which
the exception is signaled is not asked", and §18.4 says the same of the handlers of a transaction's
scope while the scope's failure unwinds it. What is written above about where the cancellation goes
on holds; what it says a handler decides, does not.

**Two marks on the stack.** The frame that goes on with a transfer once a cleanup has ended,
`UnwindContinue`, carries

- `Marker::CancellationCleanup` for a cleanup of the process's cancellation, as before, and for one
  that a failure runs inside such a cleanup on its way out of it;
- **`Marker::AbortCleanup`**, new and after the others, so that no tag byte moves, for a cleanup of a
  transaction's or a closed child's abortive exit: `arm_cleanup` gives it where a failure is pending,
  or the completion of a handler beyond the boundary (§18.5; ADR-019's amendment of the slice), and the
  nearest boundary below is an open `AbortBoundary`, with no task scope's boundary and no cleanup of a
  cancellation between. A cleanup of the scope's own exit between them changes nothing.

**One walk.** `Process::live_frames_below(from)` answers the indices of the frames below `from`,
innermost first, without those that have ended with such an exit. At a cancellation's mark it ends.
At an abortive exit's it goes on at the boundary of the scope that is left, the innermost
`AbortBoundary` below: what lies beyond is live, and a signal that reaches the boundary crosses it.
`Process::frame_ended(index)` answers for one frame, and `Process::frames_below` tells the ended
frames with the others, for what outlives an exit. Four readers, one rule: handler search, the search
`outer` and `pass` begin, that of `isNested`, and the lookup of the handler
an exception is active in (`Process::find_handler`). The restarts of ADR-040 are to read the same walk
(its section C).

| In a cleanup of | What is not asked | Then |
|---|---|---|
| the process's cancellation | every handler outside the cleanup | the exception has its default action; a failure takes the *outcome's* place, not the transfer's: the cleanups that remain run once each, and the process ends as failed with the cancellation retained (§8.3, §8.5) |
| a scope's abortive exit | the scope's handlers outside the cleanup | the exception crosses the boundary in the first failure's place (§18.4) |

**A completion that finds no active handler.** `return:`, `retry`, `retryUsing:`, `resume:`, `pass`
and `outer` of an exception whose handler has ended, or never ran, signal `CannotReturn` at the point
of call (§8.3, §18.4; before, an `Error` with a text). It is an ordinary exception of the cleanup,
which a handler in the cleanup can handle. *Corrected on 2026-12-25:* `find_handler` looked at the innermost
activation of the exception alone, and found none where that one had ended. An exception that its handler
signals again in a transaction may have a second handler there, which ends with the transaction's exit, while
the first one, beyond the boundary, stays active (§18.4, the table). It answers the innermost activation
whose handler has not ended.

**A non-local return out of the cleanup is not performed**, wherever its home lies, and nothing is
signalled for it (§8.3, §18.4). `Interpreter::unwind` ends the cleanup at the innermost mark above
the target's frame, as the cleanup's own return does. The completion of a handler beyond the
scope's boundary is performed, since it abandons the scope in the exit's place (§18.4). A block whose home has returned is told by the
home's frame generation (`blocks::home_generation`), kept where the home object still names it: a
home entered while the cleanup ran signals `CannotReturn` as everywhere, one entered before makes a
return that leaves the cleanup and is not performed. The text does not speak of a home that was
entered in an earlier cleanup block of the same exit and has returned: here it counts as one entered
before.

**A transfer that leaves the cleanup** takes the exit's place: a failure, and in a scope's abortive
exit the completion of a handler, or the choice of a restart, beyond the boundary. The cleanups that it
runs on its way are cleanups of the exit too, those inside the cleanup that it leaves included, and
carry the mark (`Process::exit_mark`). So the handlers and restarts that the left cleanup block had
established have ended with it: "A cleanup block runs with those that it establishes itself" (§8.3,
§18.4). A return executed in such a cleanup ends that one, and the transfer goes on; the return does
not bring back what the transfer replaced. A cancellation that an operation delivers there ends that
cleanup alone (§8.4), and a failure that has escaped is still the outcome (§8.5).

*Corrected on 2026-12-24.* `arm_cleanup` had looked no further than the nearest marked cleanup and gave
the inner one no mark. A handler of the left cleanup block was asked, and by completing it ended the
transfer that had replaced the exit: the first failure crossed instead of the second, and a cancelled
process whose cleanup had failed ended as cancelled.

**The transfer lasts as long as the process** (§8.1, §8.3, §8.9). `Cancellation.under_way` is set
where the transfer begins (`Process::begin_cancellation`): at the acceptance at a cancellation point,
in a join, and where an operation delivers cancellation as its outcome (§8.8). It is a field of the
process record, of no image and no compiled code. It says three things:

- *A failure that a scope, an operation or a transaction delivers replaces the outcome, not the
  transfer* (§8.9: "It does not undo the acceptance of cancellation"). `Interpreter::signal_failure`
  signals it above a marked frame that holds it as the pending transfer
  (`Process::continue_cancellation`), so that no handler is asked and the cleanups run. Where the
  owner's own cancellation was not accepted it is signalled as before, and its handlers run.
- *A request recorded meanwhile asks for what takes place already*: no join accepts it, and it is
  delivered nowhere a second time (§8.4).
- *The outcome retains the cancellation.* The encoder of a process's failure description gets the
  answer as an argument and appends to `causes` the failures a structured failure contains of its
  children and, last, a cause that stands for the cancellation; `FailureDescription >>
  retainsCancellation` reads it. The layout is unchanged.

**A joined outcome inside a cleanup.** A cancelled outcome that a join delivers inside a cleanup of
the transfer ends that cleanup, whose own cleanups run, and the transfer goes on: nobody is cancelled
twice (§8.4, `testAJoinOfACancelledScopeEndsItsCleanup`).

**Inside a transaction.** `Attempt.cancelling` notes that the transfer began in the attempt, in the
place of the three notes of ADR-020 E.5: whatever fails later, a conflict discards the attempt and
the cancellation goes on below it (§17.3). It never comes to a request that is recorded again.

**Transactions that a cleanup opens** are the cleanup's. One that `^` leaves commits, and then the
cleanup ends there (`testATransactionOfTheCleanupCommitsWhatLeavesIt`); one that fails crosses its own
boundary, and its failure is an error of the cleanup.

**What it costs.** Nothing without a mask: `find_handler` looks at the frames only under one, which
every marked frame holds. Handler search reads one marker for each frame it passes, as before.

**What it means for a program.** A cleanup handles its own failures, or its process ends with them:
`[ … ] ensure: [ [ self close ] on: Error do: [ :e | e return: nil ] ]`. A handler around the whole
no longer sees an error of a cancellation's cleanup. Whoever waits for the process sees the failure
as data (`awaitOutcome`), and `retainsCancellation` tells it from one that nobody asked for.

**Tests.** `CleanupCancellationTest` has each case; `ConformanceAbortiveExitTest`,
`ConformanceScopeTest` and `ConformanceCollectionTest` the rows of §34.3; `mt-process` the marks and
the walk.

## Amendment (a failure that ends a process or a scope's body is an exit like the others, 2026-12-25)

The administrator's decision: once a process is ending, nothing in its cleanup brings it back (§5.4), and
the same holds for the body of a task scope as far as the scope (§10.8). A process ends by a failure that
nobody has handled, and a cleanup block that it runs on its way fails too, or completes a handler from
before, or returns. The handlers and restarts around the block were still live, and the `^` was performed,
so the process came back to life and its first error was lost. They now end as the exit begins, as in a
cancellation (§8.3) and in an abortive exit (§18.4).

- **When the exit begins:** with the unwinding, `Interpreter::unwind` for `Termination::Unhandled`. The
  default action has run then, and an offer has been declined or has lapsed. Until then a restart or an
  answer still saves the process.
- **`Marker::FailureCleanup`**, the last marker, so that no tag byte moves, is what `arm_cleanup` gives a
  cleanup when a failure is pending and what lies nearest below is a task scope's `ScopeBoundary`, or no
  boundary and no cleanup of a cancellation at all (`Process::exit_mark`). Then the failure ends the body of
  that scope, or the process.
- **The walk** ends at it, or goes on at the `ScopeBoundary`: the owner is not ending, and what it has set up
  around the scope stays in force. The completions and the restarts follow, because they read the walk:
  `CannotReturn` for `return:` and its kin, no restart from before in `restarts`, in an offer or for a plan.
  A plan itself ends with no exit (§19.12.7).
- **A `^` out of the cleanup** is not performed: `Process::return_stops_at` is the one place that says as
  far as what a return goes. The block ends, its value is discarded, and the exit goes on with the cleanup
  blocks that remain. That is so for a home that an earlier cleanup block of the exit had entered, and for
  `ifCurtailed:` as for `ensure:`. A `^` to a method that the cleanup block itself has called is performed.
- **A `^` that a handler outside a failing scope performs** is none of the cleanup block's (§10.8). The handler
  has taken a signal of that block, and its `^` replaces the failure as its `return:` does: the cleanups that
  remain run, the children settle, and a child's failure or a cancellation of the owner takes its place. Who
  performs it is read off the frames (`Process::return_stops_at`): the innermost handler that runs above the
  frame of the cleanup, `NativeKind::HandlerRun`, has its `on:do:` below the scope's `ScopeBoundary`. Where that
  `on:do:` lies above the cleanup's frame, the handler belongs to what established it, and the question is
  asked again from there. A block counts with the handler that evaluates it. One failing scope around another
  decides for itself, so a handler that a cleanup of the outer one has set up leaves the inner scope only. A
  process that ends, a cancellation and an abortive exit have no such handler: theirs have ended.
  This is decided once, where the `^` begins (`Interpreter::begin_return`), because the handler's frames go on
  the way, and `Interpreter::unwind` asks no more. The transfer needs no flag for it, and no record changes.
  A cleanup block of the handler's own, which its transfer runs above the signal, is not the body's: it gets no
  mark, and the handlers in it are as anywhere. So was the `^` up to 0.10.0.
  *Since 2026-12-30* the exception selector of such a handler counts as its block does (§10.8, the administrator;
  F-34.3-909). While a search asks it, a `^` that it performs is that handler's. `NativeKind::HandlerSearch` says
  where its `on:do:` is and whether it is asking (below), so `Process::runs_for_a_handler_outside` reads both
  frames alike. Up to 0.11.0 it was a `^` of the code that signals: the cleanup block ended, and the scope failed.
  A process that ends, a cancellation and an abortive exit are as before, since a handler from before is not asked there.
- **A `^` that would replace such a transfer** is not performed (0.11.0; §10.8, the administrator, 2026-12-26).
  A handler or a restart has decided how the body is left, by `^`, a completion or a restart. A cleanup block
  that this transfer unwinds within the scope ends with its `^`, and the transfer goes on: in the body, where
  the mark above has always said so, in a further task scope that a cleanup of the body has opened and that is
  not failing, and in the handler's own block. The block of a handler that has passed the exception on, with `pass`
  or `outer`, lies between the signal and that of the one that takes it, so the transfer unwinds it like the
  handler's own, and the same holds for its cleanup blocks. `Process::return_stops_at` sees it at the frame that continues the
  cleanup: its transfer goes to a frame below a `ScopeBoundary` which has the frame of a failure's cleanup above
  it. Who performs the `^` is asked as above: a handler that was set up within the cleanup block belongs to it;
  one that lies around it, or outside the scope, and has taken a signal of it leaves as it will. If its `^` is
  held further out all the same, by the cleanup in which it was set up, the transfer stays as well, since a
  return that is not performed changes nothing (F-34.3-870): the cleanup block that raised the signal ends. Where the
  `^` leaves a cleanup block of the handler whose transfer it is, that block ends as a whole (F-34.3-885). Once the scope has been left the question does not arise.
- **A transfer that has been replaced does not come back** (*since 2026-12-30*; §10.8, the administrator; F-34.3-910).
  A cleanup block may put something in the place of the transfer that runs it: an `Error`, with which the body of its
  scope fails, or the transfer of a handler or a restart further down that stays within the cleanup block of the
  failing body. While that one runs cleanup blocks in turn, the frame of the first transfer stays on the stack below
  them, and up to 0.11.0 `Process::return_stops_at` took it for one still under way: a `^` held further out went on
  with it, and one that meets no other was not performed. Now the walk notes how far down the last transfer under way
  goes, a failure as far as the boundary of its scope or transaction. A frame above that has been left. It no longer
  says where the exit goes on, so the cleanup block that holds the `^` ends as a whole, and its body goes on failing. It
  still holds a `^` where what has replaced it leaves a failing body too, since that transfer unwinds the block as well.
- **What leaves a cleanup block** takes the failure's place, as before. A failure begins the exit anew and ends
  what that block had set up: the cleanups on its way carry the mark too. The host has reported the first failure
  of a process (`Host::report_unhandled`). A cleanup block of a scope's body can choose a restart outside the scope,
  or complete a handler there, which leaves the scope; a failed child still makes the scope fail. Such a transfer
  takes the failure's place and does not undo the exit, since the children have been cancelled: for the cleanup
  blocks that remain, what the body had set up stays ended, and a `^` out of them is not performed.
  `Process::exit_mark` tells it from a transfer out of a body that has not failed by the frame of the failure's
  cleanup, which lies above the next cleanup of the body. So `Interpreter::end_cleanup` leaves that frame on the
  stack until the next cleanup is armed, as it does with a cancellation's.
- **Such a transfer ends nothing by itself** (*since 2026-12-30*; §10.8, the administrator; F-34.3-904, F-34.3-905).
  Before it comes to the next cleanup of the body it may run others: inside the cleanup block that it leaves, in a
  further scope there, or in the block of the handler whose transfer it is. These get no mark, so a handler or a
  restart that was set up around them applies, where the exit of the body had begun by then. If it completes within
  that block, it has replaced the transfer, and the exit goes on with the body's failure when the block ends. What is
  older stays ended, because the search meets the frame of the failure's cleanup further down. Up to 0.11.0 it was
  enough that this frame lay anywhere above the `ScopeBoundary`. So these handlers were not asked, but for those in
  a handler's own block and for those with a further scope between. An exit frame of an operation goes by the same
  mark (below): a failure that it delivers in the place of such a transfer asks the handlers of the cleanup block in
  which the operation runs.
- **An operation on the way** hands the mark on. A body can fail, or its process be cancelled, in the handler of
  the offer of a collection or a reduction (ADR-041 J.3). The operation's exit settles its other children in the
  middle of the end of that body, and drops the frames above it, those of the cleanups among them. So
  `Interpreter::unwind` takes the mark before (`Process::cleanup_mark`), and the exit frame keeps it. When the
  exit is over the frame becomes that of a cleanup which has ended (`Interpreter::go_on_ending`): the transfer
  goes on from it, and a failure of the operation, which takes the transfer's place, is signalled above it. The
  handlers and restarts of the body are found neither by that failure nor by the cleanups that remain. A
  failure that was leaving stands where the process is cancelled during the operation's exit (§8.9). At every
  other boundary the end of the body is over or has not begun: a task scope contains the failure of its body,
  and an exception that crosses a transaction's boundary is signalled anew outside, where it may be handled.

*A scope's body.* An `Error` that no handler in the body takes is offered to no handler outside: the search ends
at the boundary. The signal has its offer point there, and an answer lets the body go on (ADR-041 A). Without
one the children of the scope that the unwinding meets first are cancelled (ADR-018 E.6), and once
they have settled the `ScopeFailure` that contains it is
signalled at `TaskScope run:`, where the owner's handlers are asked. Any other exception is offered outside as
it was signalled. If a handler there takes it, the body is left by a transfer, which is no failure. If nobody
does and its default action ends the process, the failure reaches the scope on its way and becomes a
`ScopeFailure` like an `Error`: the exit is that of the body, and the process's own begins when nobody takes
the `ScopeFailure`.

While a *handler* takes the failure nothing of this applies. The unwinding to its `on:do:` is no exit of the
process: a handler in between is asked, and a `^` in a cleanup on the way is performed.

*Cost.* None outside a cleanup. In one, a comparison more for each frame that the walk passes.

*Tests.* `ConformanceFailureExitTest`; `mt-process`, the marks and the walk.

## Amendment (the frame that negates an answer of `=`, 2026-12-24)

`FaultCompletion`, what an `AfterFault` frame does with the value that reaches it, has a fourth
variant: `Negate`. It completes a send of `~=` between two identity objects, which is the negation of
the receiver's own `=` (§1.7.4; ADR-004's amendment of the same date). It is the one use of the frame
without a fault: `Interpreter::negated_equality` pushes it before it sends `=`, the operands of `~=`
moved above it. Its step pushes `false` for `true` and `true` for `false`; for any other value it
signals an `Error` through an `AfterFault(Negate)` frame of its own, at the place of the `~=`.

The variant holds nothing, so `NativeKind` keeps its 48 bytes and no frame record changes. The frame
is no unwind boundary, no handler and no cleanup. It is copied into an attempt's checkpoint, discarded
and restored as every `AfterFault` frame is, and holds no oop but its `nil` receiver.

## Amendment (0.10.0: an exception of which no handler is running, 2026-12-24)

The amendment of slice NF1 above lets the completions of an exception whose handler ended with an exit
signal `CannotReturn`. The rule is that of every exception of which `Process::find_handler` finds no
handler running (§5.5.6, §5.4): it was never signalled, its signal has ended, another process signalled
it, or its `defaultAction` runs, which it does because no handler took it. `resignalAs:` and `isNested`
follow the rule as `return:` and the others do. `resume:` of a non-resumable exception told of its
resumability first; it now asks for the running handler before (`Exception >> resume:`). The primitives
fail and the bodies in the corpus signal (`Exception >> signalNotActive:`); `exceptionOuter` signals
itself, because its body is the default action.

## Amendment (restarts and the frame of a signal; ADR-040, 2026-12-24)

§5.5 adds restarts. ADR-040 decides them; this is what changes in the records of this one.

- **`Marker`** gains `Restart`, the establishment of a restart, and `DefaultAction { pass }`, the
  activation of `signal`, `outer` or `pass` whose search found no handler and which runs the default
  action. Both come after the others, so no tag byte moves. The marker stays 2 bytes.
- **`NativeKind::HandlerSearch` and `HandlerRun`** gain the flag `pass`: the search was begun by
  `pass`, which signals nothing (§5.5.5). `NativeKind` stays 48 bytes. *Since 2026-12-25* the search
  names what began it, `begun_by: SearchBy` (`Signal`, `Outer`, `Pass`), in the place of its flag: at an
  abort boundary `outer` forwards and `signal` does not (§18.1; ADR-019 L.1). The size stays. *Since
  2026-12-30* `HandlerSearch` also says whether the `handles:` of the handler at its cursor runs above it, `asking`,
  set with the send and cleared with its answer: what that signals passes over the handlers down to the cursor
  (§5.5.5; ADR-040 C). It lies in the variant's padding, so `NativeKind` and the frame keep their 48 and 160 bytes,
  and compiled code reads none of it. *Since 2026-12-31* `SearchBy` has a fourth value, `IsNested`: a search that asks and
  signals nothing, whose frame stands for no signal (ADR-040 C). The byte stays one.
- **Whether a signal can be resumed** (*since 2026-12-25*; ADR-040 B) is in its frame: `HandlerSearch` has
  `resumable: Option<bool>`, and `HandlerRun` and `DefaultAction` have `RunsFor` in the place of the flag
  `pass`, which is `PassedSignal` or `OwnSignal { resumable }`. It takes the one byte that the flag took, so
  `Marker` stays 2 bytes and `NativeKind` 48.
- **`Pending::Resume`** names the frame of the signal (`signal`), a handler's or a default action's,
  where it named the handler's (`run`). **`Pending::Restart { frame, arguments }`** is new: the
  transfer to an establishing activation. `Pending` stays 32 bytes.
- **`Process::signal_of`** and **`Process::restarts_below`** read the walk of live frames above, so
  what an exit has ended is no signal and no restart either.
- **`resume:`** asks for the signal and not for its handler, so it works while the `defaultAction`
  runs, which the amendment before this one excludes. The other messages that it names need a handler
  and signal `CannotReturn` there. `resignalAs:` is one of them, though it unwinds to the signal's
  frame as `resume:` does: §5.5.5 defines re-signaling relative to the handler that performs it, so
  `exceptionResumeEvaluating` asks `find_handler` before `signal_of`.

## Amendment (the bound of a process's stacks, 2026-12-28)

**Context.** A process has two stacks, the frames and the values (ADR-036 B.10), both in Rust's memory and
beside the heap. They grew by doubling, without a bound, and by an allocation that ends the program where the
system refuses it. A recursion without an end is the commonest mistake there is. In a process that no step
budget ends, a future for example, it ended the whole program.

**The bound.** Both stacks together, in bytes in use: the smaller of the heap's ceiling (`--heap-limit`,
ADR-032 E.8) and 1 GiB, for each process (`World::stack_bound`). There is no option of its own. By a run, a
block that calls itself gets this deep:

| Ceiling | Nested calls |
|---|---|
| 64 MB | 364 752 |
| 256 MB | 1 458 896 |
| 1 GiB and above | 5 835 574 |

A bound on the sum of all processes' stacks was left out. It would end a process for what the others hold,
and would need a count that every growth on every worker writes.

**Where it is asked.** Once for each quantum, before it (`Interpreter::run_for`, `stack_bound.rs`), and only
of a process with a *large* stack, whose storage has passed 1 MiB: two loads and two compares a quantum. A
push asks nothing, and a send costs what it did. At the same place a large stack gets its room for the
quantum ahead, by `try_reserve`: doubled, but not past the bound and its room. So the doubling happens where a
refusal by the system can still be told.

*Amended 2027-01-01:* the room is for 8,192 steps at the most, the longest quantum that an executor gives (1,024
steps, times 8 for compiled code). A longer one, which only a host in Rust can ask for, ends after them with a yield.
Before, the room was for the whole quantum. For one of 2^32 steps that is 640 GiB: macOS reserved it, Windows
counted it as memory in use, and where the system refused it, a recursion of 1 MB was signalled as if there were
no memory left.

A quantum pushes a frame a step at the most, but an activation may have 65,535 temporaries. A push that finds
no room grows a large stack by an eighth and sets a bit in the worker's attention word (`ATTN_STACK`). The
interpreter and compiled code load that word at every send and backward jump anyway, so the quantum ends there
and the question is asked again. Only if the system refuses even the exact size at that push does the program
still end.

**What happens over the bound.** The runtime signals `ResourceExhausted` in the process, with the number of
open calls and the bound. Handlers and `ensure:` blocks run as for any exception. For them there is room above
the bound, an eighth of it and at least 4 MiB.

**Where the signal comes.** Where a cancellation could be accepted (§8.2, §8.3), by the same conditions: an
activation is on top, the next instruction is a send or a backward jump, before its effect, and no
cancellation is masked. So a cleanup block runs whole, and what is written against a cancellation holds here
too, as `DynamicBinding >> value:during:` and `AllocationDomain class >> select:during:` are, whose `ensure:`
blocks restore the former binding or domain.

A process that is elsewhere goes on in the room above the bound: between two such instructions, in a wait, a
commit, an unwinding or a cleanup. It takes its quantum step by step and is asked after each, so the signal
comes at the first such place, as a recorded cancellation does. Each of these steps goes the way of a quantum,
with all that the mode does around one, such as the attached local space of `--low-latency` (ADR-037 H). A
question for each quantum alone can meet the same cleanup every time, in a recursion whose levels have as many
steps as a quantum. Nothing is recorded: once the stacks are within the bound again there is no signal, and
nothing of it is left in the process or at the worker. Only a process above the bound pays for the questions.

A recursion within a cleanup must end as well. Where it has used up the room above the bound, the signal comes
in spite of the mask, and cuts that cleanup short. The same happens where the system refuses most of the
storage that a quantum needs. A cleanup block has always begun by then: the signal does not come between the
end of the protected block and it. Handlers and the unwinding have as much room once more.

A process that uses up that room too ends as a full heap ends one: `VmError::StackExhausted`, with the record
of D199, so that whoever observes it gets a `ResourceExhausted` (`STACK_USED_UP` says that it was the stack).
A handler that recurses in turn comes there. (Up to 0.11.0 so did a handler for an object that does not
understand `handles:`, whose search signalled again and again; that error goes to the handlers further out now,
ADR-040 C.) The signal comes once, until the stacks are within the bound again. So a handler that has finished
above the bound has used it up too:
a recursion with a handler for `ResourceExhausted` of its own at each level, which goes on recursing after it,
ends its process there, without a second signal and without the `ensure:` blocks further out.

This is more than a full heap does. Outside an allocation lease that ends the process at once, without its
`ensure:` blocks.

Under Level 0 a live attempt takes the process back to its send first, and an open chain is resolved, as for
an accepted cancellation (ADR-022 C.8; ADR-028 B.7).

**The storage goes back** after the signal, whenever the unwinding has left less than a quarter of it in use,
until the stacks are small, or with the end of the process. As long as that lasts, a stack gets no room ahead
of its need. A process that was not signalled keeps its storage, as before: a deep recursion is often
repeated, and storage that goes back would be taken anew each time. The same holds for a process that is kept
for another life (ADR-018 G.4). Where the storage comes from, and goes back to, is in the next amendment.

**What it takes.** At 1 GiB the error comes about a second after the recursion has begun, the search of all
frames for a handler takes about 30 ms, the unwinding about 80 ms (a run on each executor, no measurement). A
cancellation gets in between two signals.

**The report** of an unhandled exception has a line for each activation. Of more than a thousand it shows the
innermost hundred, the outermost twenty, and how many lie between.

**The record.** `Process::stack_end` is new: the bytes at which the process ends, once it has been signalled.
So is `Process::gives_storage_back`, from the signal until the storage has gone back.

## Amendment (the storage of large stacks comes from the system, 2026-12-28)

**Context.** The storage of both stacks was the global allocator's. macOS's allocator keeps a freed large
block for the next request that fits it, and a deep recursion leaves one of every size that its stack has
passed through. Each handled recursion without an end at the bound of 1 GiB left about 0.95 GB behind, in one
process or in processes of their own, 22 GB after 24. A server that meets such a fault with every request
would have run out of memory all the same. A finite deep recursion in a new process left its storage in the
same way, in 0.10.1 too.

**The storage.** A stack whose storage has 1 MiB or more takes it from the system itself, as an anonymous
private mapping, on macOS and Linux (`mt_core::stack::MAPPED_BYTES`; `mt_platform::Mapping`, the type of the
heap's semispaces). When it grows, the elements are copied to a new mapping, and the old one goes back at
once. Below that size the storage stays the allocator's. Windows' allocator gives large blocks back, by a run
in a job with a limit of 16 GB, so there and elsewhere everything stays as it was.

**Why 1 MiB.** It is the size from which on a stack is large and its room is secured before a quantum. macOS's
allocator keeps the storage of the sizes below for every process that goes through them. With 16 MiB it held
some 600 MB after 40 or 160 deep recursions in processes of their own, with 4 MiB 16 MB, and with 1 MiB 7.
1,500 processes of 20,000 levels at the same time, whose stacks have 5.3 GB, took 8.2 GB with 4 MiB and 5.7
with 1 MiB. All of this is from runs on a machine with 512 GB. How the allocator of a Mac with little memory
treats blocks below 1 MiB is not known.

**A copy holds both storages at once.** With storage twice as large each time, a recursion without an end took
1.9 GB at its peak, where its stacks have 1.1. The pages of a mapping take memory only once they are written.
So a mapped stack gets four times what it uses, and as soon as that is a quarter of all that the process may
still use, it gets all of that. Its last copy lies below a quarter of the bound then, and the peak at the
bound is 1.1 GB for any shape of activation. A recursion that ends soon after a copy takes more at its peak
than before, 624 MB for 514 in the worst of eight runs. Pages that are not written still count against a limit
on the address space, and on Linux against what the system allows one program to ask for. Where it refuses
that much, the stack gets twice what it uses, and then what the quantum needs.

**What macOS showed before was too little.** The pages of a stack that the allocator had moved weren't counted
until something read them. 1,500 processes that were 40,000 levels deep at the same time had 10.3 GB in their
stacks, and the system showed 4 to 6. After a collection, which only reads the stacks, it showed 11 to 12.
With mappings it shows 11 before and after.

**A mapping that the system refuses,** as Linux does at its limit on their number (65,530 for a process as it
is shipped), leaves the storage to the allocator, as before. At that limit Linux may also refuse to take one
back, by reading, since it joins neighbouring mappings and would have to split them again: its pages stay with
the program then. Only where that refuses it too, the quantum gets fewer steps, or the process its
`ResourceExhausted`. A push that needs more than the secured room and gets it from neither ends the program,
as before.

**Which of the two it is** a stack notes behind its header of three words, and behind a word that it keeps for
its owner: the frames' generation counter, which lay beside the header before and is at the same place
(ADR-036 B.10). Compiled code is the same, byte for byte. One function makes a mapping, and the drop of the
stack gives it back.

**How it is shown.** The unit tests of the type take a page as the size, so that all of them go both ways. One
test asks the system for the memory of its process before and after 40 recursions at a bound of 64 MB. Others
refuse the stacks every mapping, or all storage above a size, and the program goes on.

## Amendment (an unwinding walks the stack once, 2026-12-28)

**Context.** The unwinder runs one cleanup for each call and looks for the next. For each it also walked from
there to the bottom of the stack, up to three times: for the innermost boundary, although only one above the
next cleanup acts; for what decides the cleanup's mark (`Process::exit_mark`); and, in a cancellation, for a
cleanup of the cancellation that runs further out. So leaving a recursion with an `ensure:`, an `ifCurtailed:`
or a `value:during:` at each level took time with the square of its depth: 43 seconds at 80,000 levels, and by
calculation hours at the depth that the bound of the stacks allows. No cancellation ends that, because a
cleanup runs nearly all the time. And nobody looked at the attention word between two cleanups, so a
collection on another worker waited for it.

**One walk to the next stop.** `structured::next_stop` goes from the top to the first cleanup or boundary,
whichever that is. It answers what the two walks did, of which the upper answer acted (`innermost_boundary` in
ADR-018 E.6, ADR-019 B.5 and ADR-020 B.2).

**What is below is noted.** The other two walks look for the nearest frame with one of a few marks below a
cleanup. Their answers, and the rules that read them, are what they were. But how far down there is none of these
marks is noted with the frame whose cleanup begins (`Process::nearest_marked`, `note_clear`), and the next
cleanup takes it over. This holds as long as that frame lives: nothing below a frame leaves the stack before
it, and a frame gets one of these marks only when it is pushed or while it is on top. A note names its frame
by index and generation. There is one for each cleanup that runs within another, usually one.

**A stop gets in** before each step that ends a cleanup, or leaves a task scope or a nested layer. It is a
stop only: no cancellation is accepted there, and no signal for a full stack comes.

**How it is shown.** A build with assertions makes the plain walks as well and compares, at every call on a
stack of up to 16,384 frames; the corpus and the tests run so. Tests count the frames that are looked at: at
most five times as many as the stack has, where every cleanup looked at all below it. The same recursion of
80,000 levels takes 0.06 seconds (one run each on one machine, no measurement).

**What still grows with the square of the depth** is a recursion in which each level begins a failure of its
own: a cleanup that fails at each level, and a `TaskScope run:` at each. So does an exception that leaves an
`atomicNested:` at each level, which crosses each layer anew. Each failure searches the whole stack below it
for a handler.

## Evidence

`spikes/flat-loop` (2026-10-17; `RESULTS.md` there has the details). A throwaway flat interpreter
over heap-allocated frames confirmed the rule and the mechanism:

- **One mechanism covers all three hard cases.** A primitive that needs interpreted code pushes a
  *native continuation frame* holding its remaining work (as `Value`s in ordinary slots, so frames
  stay uniform and the GC sees them), pushes the callee, and returns to the loop; the callee's
  result lands in the native frame's operand area by the ordinary receiver-slot convention and
  the loop resumes the native frame. Unwinding is the same mechanism in reverse. Nothing recurses
  on the Rust stack; migrating a process is a `move` of a plain `Send` struct.
- `collect:` keeps its partial results *in its operand slots*; abandoning it on a non-local return
  is just popping the frame (no result array ever materialises). `ensure:` is a native frame with
  the `Unwind` marker and phases `Start | Body | After | Unwinding(pending)`; `unwind` runs one
  cleanup per call, re-validating the home each time. Cancellation runs `Unwind` frames and
  `RuntimeCleanup` hooks, walks through `Handler` frames, and is masked while a cleanup runs.
  `perform:` is a flat re-dispatch. `CannotReturn` fires for a dead home (slot reused, generation
  differs) and for a foreign process. Suspending after every step, round-robin of two processes
  and moving a process to another thread mid-primitive-callback all produce the single-threaded
  results.
- Numbers (release, Apple M4 Max): ≈ 235 M interpreter steps/s on a send-heavy loop with a cancel
  poll per step (static dispatch, so lookup cost excluded); 1 M-deep recursion in ≈ 70 ms with
  on-demand stack growth (≈ 7 ns per frame for growth, the order the 8 KB-segment slow path will
  cost); 100 000 nested sends on a 128 KB native stack.

Gotchas carried into the design: native primitive state lives in the frame, never in Rust locals;
segment boundaries break argument-in-place aliasing and need a copy slow path; stack-truncation
invariants get a debug assertion after every step; schedule-injection checkpoints must name the
expected frame kind and method, because "park inside primitive X" is ambiguous once cleanups run.

## Open questions

All four are answered (the first two in the slice-2 notes above, the last two on 2026-10-17):

- ~~**Collection inside allocation (raised by M1a).**~~ *Answered (M2 slice 2):* the discipline
  was kept. Allocation sites, quiescence sites and parks are GC points, no oop lives in a Rust
  local across one, and `MANYTALK_GC_STRESS=N` checks it in either executor.
- ~~**Safepoint handshake.**~~ *Answered (M2 slice 2):* `mt_heap::handshake`. A collection is led
  by the allocating worker, quiescence through `Interpreter::quiesce`.
- ~~Priority band weights and the default pool configuration.~~ *Closed 2026-10-17 (ADR-011 A.1,
  Evidence):* weights `[1, 4, 16]`; one default pool of cores − 1 workers plus a flag-configured
  second pool (`--secondary-pool N` since M2's exit, with workers of its own).
- ~~Whether `Process` objects for parallel-collection callbacks are materialised eagerly in
  reference mode for simpler debugging.~~ *Closed 2026-10-17 (ADR-011 C.3):* eagerly at
  acceptance in both modes.
