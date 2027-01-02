# ADR-011: M2 runtime interfaces — reference executor, wait protocol, facilities, shared storage, boundary validation, failure publication, ledger

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended").
Written as the design round of milestone M2 (2026-10-17), implemented by its streams (see the
implementation notes) and closed with M2 on 2026-10-18 (see "The administrator's decisions at M2's
close") Date: 2026-10-17
Spec: §4.9 (globals are shared managed storage), §4.14 (minimum shared-storage protocol),
§4.17–4.20 (transfer units, endpoints, claim, abandonment), §5.3 (physical workers), §6.1–6.2
(creation is a semantic boundary, inheritance), §6.8 (closures and execution boundaries), §6.9
(safe callables), §7 (boundary validation), §8 (cancellation, terminal outcomes, §8.11 handles),
§9 (futures, tasks, outcome observation), §19.2–19.11 (failure export, escape schemas), §27.1–27.6
(scheduling, admission ledger), §28.2 (protected runtime objects), §30.1 (effect categories), §31
(diagnostics), §33.5 (`TransferResult build:`), §34.3 stage 2; Companion §1 (termination and
owned storage), §2.2 (nontransactional callback identity), §3 (the waiting model, shared with M3),
§5 (preliminary shareability queries)

## Context

Milestone M1 delivered one logical process at a time: the CLI `Session` owns the `Heap`, the
`Interpreter` steps one `Process`, every other process is parked inside the interpreter, and a
primitive that would block the worker (`netRead`) blocks the only thread. Stage 2 adds the
second process and everything that follows from it: a scheduler, waits that release the worker,
independent children with validated captures, repeatedly observable results, exclusive results
in transfer escrow, shared storage, the handle table of §8.11, safe failure publication and the
admission ledger that makes settlement possible without allocation.

Four streams implement M2 in parallel (`docs/maintain/development.md`): WS-A (scheduler, ledger, wait
protocol, interpreter changes), WS-F (facilities, shared storage, endpoints, boundary validation,
encoder), WS-C (corpus), WS-D (conformance), WS-E (processes tool and the task-per-connection
server), with WS-A2 (the parallel executor) following the reference executor. Each of them
consumes interfaces another one provides. This record fixes those interfaces — layouts, Rust
signatures, primitive contracts, corpus class and selector names — so that the streams can run
without re-negotiating, in the order given in "Implementation sequence".

Constraints that are not up for discussion here: standard Smalltalk-80 syntax only (ADR-004);
std-only Rust with `unsafe` confined to `mt-core` and `mt-heap` (ADR-007); no primitive exposes an
address or a worker identity (ADR-006 hook 10); one access barrier per logical location (hook 1);
ordinary shared writes do not tick the global clock (ADR-006 Evidence); every allocation carries
an `AllocationClass`; settlement never allocates (§27.6.8); the reference executor — one seedable
worker with named checkpoints — is the product until stage 7; build-time initialisation lives in
the corpus (ADR-009); the corpus stays Level 0-friendly and uses the specification's illustrative
selectors. Where the specification leaves a choice, this record picks the simplest option that
keeps M3–M6 open and says why.

What already exists and is reused unchanged: the flat interpreter loop with native continuation
frames (ADR-003), `Cancellation { requested, mask_depth }` delivered at sends and backward jumps,
`AuthorityContext` with the per-operation tag caches and the `Shared` domain of region 0
(`IMAGE_SHARED_TAG`), capture manifests in every `CompiledBlock`, `SafeCallable` construction and
invocation, escape schemas lowered into class objects, `ScheduleScript`/`ScheduleProgress` and
the `Governor` shapes in `mt-conformance`, the `Safepoint` handshake primitive, `mt-net`'s
`ServicePool` with its `CompletionQueue`, and `AllocationClass` on every `AllocRequest`.

## Decision

### A. Execution model in two slices

#### A.1 Slice 1 — the reference executor (`mt-sched`, one OS thread)

The heap stays single-threaded. `mt-sched` owns every `Process`; the interpreter steps the one
the scheduler hands it. The CLI's `Session` becomes a thin driver over `Executor::run`.

```rust
// mt-core (new id newtypes beside ObjectId, AttemptId, WorkerId)
pub struct Pid(pub u32);
pub struct ChildIdx { pub slot: u32, pub gen: u32 }      // packs into one SmallInteger (62 bits)
pub struct EndpointIdx { pub slot: u32, pub gen: u32 }
pub struct PoolId(pub u8);
pub struct CheckpointId(pub u16);
pub struct ServiceId(pub u64);                           // mt-net OperationId as the interpreter sees it

// mt-sched
pub enum Mode { Reference { seed: u64 }, Parallel { workers: u32 } }

pub struct Scheduler {                 // shared scheduling state; every method takes &self
    mode: Mode,
    bands: [RunQueue; 3],              // priority bands 0 low, 1 normal (default), 2 high
    weights: [u32; 3],                 // weighted round-robin, default [1, 4, 16]; flag --band-weights
    rng: Mutex<Xorshift64Star>,        // every choice the seed decides goes through here
    quantum: u32,                      // steps before a forced yield; reference mode draws it from rng
    slots: Vec<ProcessSlot>,           // indexed by Pid; grows outside acceptance
    checkpoints: Mutex<Option<CheckpointState>>,
    services: Mutex<HashMap<ServiceId, Pid>>,
    timers: Mutex<BinaryHeap<(Deadline, Pid)>>,
    pools: Vec<Pool>,                  // PoolId → eligible workers; one default pool in M2
    world: WorldRoots,                 // see slice 2; in slice 1 the Executor's tables
}

pub struct ProcessSlot {
    process: Mutex<Option<Box<Process>>>, // None while a worker runs it
    state: AtomicU8,                      // Runnable | Running | Waiting | Terminal
    wake_pending: AtomicBool,             // a wake that arrived before the park was recorded
    band: AtomicU8,
    pool: PoolId,
}

pub struct Executor<'vm> { sched: &'vm Scheduler, interp: &'vm mut Interpreter, heap: &'vm mut Heap }

impl Scheduler {
    pub fn spawn(&self, process: Box<Process>, band: u8, pool: PoolId) -> Pid;
    pub fn pick(&self, worker: WorkerId) -> Option<Pid>;          // weighted RR, seeded ties
    pub fn requeue(&self, pid: Pid);                                // after Step::Yield
    pub fn park(&self, pid: Pid, process: Box<Process>, reason: WaitReason) -> Parked; // Parked::Waiting | Parked::WokenMeanwhile
    pub fn wake(&self, pid: Pid) -> bool;                           // idempotent; false if not Waiting
    pub fn wake_all(&self, waiters: &mut WaitList);                 // drains, allocates nothing
    pub fn reach(&self, pid: Pid, name: &[u8], frame: FrameContext) -> Reach; // Reach::Proceed | Hold | Mismatch
    pub fn helper_hint(&self, reason: &WaitReason) -> Option<Pid>;  // §27.3, see B
    pub fn terminal(&self, pid: Pid);
}
impl Quiescer for Scheduler { fn quiesce(&mut self, affected: &[Domain]) { /* slice 1: flush the running process's caches; slice 2: the handshake */ } }
```

The executor loop, which is the whole of reference-mode scheduling:

```text
loop
  pid := sched.pick(worker) or (service/timer completions; if none and no process is Waiting → exit)
  process := slots[pid].take()
  step := interp.run_for(heap, process, quantum)          -- a budget of steps, then Step::Yield
  match step
    Yield                → sched.requeue(pid); slots[pid].put(process)
    Parked(reason)       → if sched.park(pid, process, reason) == WokenMeanwhile then requeue
    Done(v)              → settle(pid, process, Succeeded(v))        -- see C.3
    Terminated(t)        → settle(pid, process, t)
    Error(e)             → settle(pid, process, VmFault(e)); report
```

*Amended 2026-12-17 (slice WS-K96; "Fix notes (WS-K96, after 0.8.1)" below):* the report of
`Error(e)` comes first, through the session's reporter, for every process a host did not admit; a
host's own process is reported by the host from the raw outcome it reads. Until then no process
but the host's was reported.

`run_for` is `Session::run_bounded` moved into `Interpreter` with the budget as an argument;
`Step::Yield` is answered when the budget is spent or `processYield` ran. The quantum is the
reference mode's preemption model: with the same seed the same preemption points, the same
tie-breaks and the same wake order recur, so a failing interleaving replays from its seed.

**Checkpoints** (the schedule-injection hook of ADR-003 and ADR-006 hook 12; harness
requirements 1, 2, 5, 7 of `docs/maintain/conformance.md` "Stage 2 plan"). A checkpoint is a named point
with *arrive-and-hold* semantics:

- `Checkpoint class >> reach: aSymbol` (primitive `checkpointReach`, effect *suspension*):
  the process **arrives** — the arrival is recorded at once — and then **holds** while any
  declared predecessor of the name has not yet been arrived at. Holding is a managed wait
  (`WaitReason::Checkpoint(id)`) and therefore a cancellation point when unmasked (B.4). Every
  arrival re-checks the held processes in declaration order and wakes those whose predecessors
  are complete. A process re-arriving at a name it already arrived at passes through (this is
  what makes re-executed primitives, B.2, work); a *second process* arriving at an arrived name
  is the script error `AlreadyReached` and fails the run. `ScheduleProgress` gains
  `arrive(name) -> Arrival { proceed: bool }` beside `reach`; `is_complete` means every declared
  checkpoint has been arrived at, so a process cancelled while holding still completes the script.
- `Checkpoint class >> await: aSymbol` (primitive `checkpointAwait`, *suspension*): parks until
  the name has been arrived at by anyone; records nothing. This is how a test waits for a
  runtime-internal checkpoint before acting.
- **Runtime-internal checkpoints** are arrived at by the facilities, with the frame context
  ADR-003 asks for (`FrameContext { kind, selector }` of the top non-native frame; a script may
  pin it with `checkpoint:in:`, a mismatch fails the run): `#regionCreateBeforeAcceptance`
  (`regionCreate`), `#childAccepted` (`childCreate`, in the creator after acceptance),
  `#claimBeforeAcceptance` and `#claimAccepted` (`transferClaim`), `#abandonBeforeAcceptance`
  (`transferAbandon`), `#awaitOutcomeParked` (`futureValue`/`futureAwaitOutcome`, right before
  parking on the future), `#sharedWriteBeforeAcceptance` (`sharedAtPut`),
  `#escrowPublishBeforeAcceptance` and `#escrowPublished` (inside masked settlement, C.3; a hold
  there keeps the mask, so cancellation is not delivered and F-34.3-032's late publication can be
  built). Holding before acceptance leaves the operation unperformed; the operation re-executes
  from its send when released (B.2).
- **Scripts.** `ScheduleScript` is a corpus class (package `System`; `named:`, `checkpoint:`,
  `checkpoint:in:`, `checkpoint:for:` (binds a name to a process role, see the rules below),
  `order:before:`, `sequence:`, `thread:` (a per-role sequence)) whose `install` primitive (`scheduleInstall`,
  *diagnostics*) hands the names, contexts and orders to `mt_conformance::ScheduleScript::validate`
  — unknown, duplicate, self-ordered and cyclic names fail before anything runs — and installs the
  resulting `ScheduleProgress` runtime-wide; `scheduleUninstall` removes it, `scheduleStatus`
  answers `{ isComplete. remaining }`. `TestCase >> runSchedule: aScript during: aBlock` (SUnit)
  validates, installs, evaluates, fails unless the script is complete, and uninstalls on every
  exit. One test method per scripted order. **Both executors honour an installed script**: the
  parallel scheduler parks on the same `ScheduleProgress` behind a mutex.
- **Unscripted checkpoints** — no script installed, or a name the script does not declare — are
  a no-op in parallel mode and a **seeded decision point** in reference mode: the RNG decides
  whether the process yields there, so multi-process `sunit` tests are explored across seeds
  without scripts. Production code may therefore carry checkpoints that only tests constrain.
- **Deadlock.** When nothing is runnable, no service or timer wait is pending and a process is
  parked, the executor reports `deadlock: parked at #x waiting for #y` from the wait edges and
  `ScheduleProgress::remaining`; `manytalk test` records the test as `error` with that message.
  In parallel mode a per-test wall-clock timeout (`--timeout`, default 10 s) yields `error:
  timeout`.
- **Rules from the spike** (`spikes/multi-worker-heap/RESULTS.md` §5.3; added 2026-10-17 when
  slice 0 landed):
  1. A checkpoint name is consumed by one arrival. Real scenarios run the same code in several
     processes, so a script binds a name to a *process role* (`checkpoint: #beforeClaim for:
     #recipient`); the hook receives the current process, the scheduler matches `(role, name)`,
     and an unbound name matches the first arrival only (a second one is `AlreadyReached`).
  2. Program order must be visible to validation: a script declares per-role sequences
     (`thread: #recipient sequence: #(beforeClaim afterClaim)`, or `sequence:` per role) that
     `validate` adds as edges, so `order: #afterClaim before: #beforeClaim` — a valid DAG and a
     certain deadlock — is rejected before the run.
  3. Unknown names are unconstrained, never errors: the corpus is full of `Checkpoint reach:`
     and a script names three of them (`ScheduleProgress::arrive` answers `proceed` and records
     nothing for an undeclared name; the trace may log it).
  4. Randomness is consumed only on real choices, so a fully constrained script is
     seed-independent and a trace diff between two seeds points at the first unconstrained
     choice.
  5. A checkpoint sits before or after an acceptance, never inside it: every effectful
     operation exposes a `before*`/`after*` pair (the runtime-internal names above), and the
     frame-context check catches a hook reached from a cleanup instead of the body.

**Seeds.** `manytalk [--reference] test --seed N` (default 1) fixes every scheduling decision:
the quantum, the band when several have runnable work (weighted by `weights`), the yield at an
unscripted checkpoint and the order of simultaneous wakes; `--seeds A..B` runs each selected
test once per seed and aggregates; every failure message names the seed. The results schema
(version 1, optional keys, `docs/maintain/conformance.md`) gains `run.mode` (required for stage gating),
`run.seed`, `run.seeds`, `run.schedules`, and per result `seed`, `seeds_run`, `failed_seeds`,
`orders` (scripts completed by the test, recorded by the host from `scheduleInstall`/
`scheduleUninstall`) and `checkpoints` (names arrived at, for a failing entry). `--reference` is
the default executor of M2 until slice 2 lands; afterwards the default is `--workers <cores − 1>`
(the spike's number, Evidence) and `--reference` selects slice 1. *(As built `--reference` stayed the
default of every command; since D269 the sentence holds for `run` and `serve`: the amendment "`run`
and `serve` on all cores" at the end.)*

*Amended 2026-11-19 (the command line's grammar; slice WS-K25, `docs/use/cli.md`; the administrator's
go-ahead of 13:37):* the runtime options — these flags, the capacities and the later sessions'
options — go before the command or after it and configure the session of `run`, `test`, `serve`
and `verify --fixpoint` alone. A command that opens none refuses them as a usage error, exit
status 2, naming the option as given and where it applies: before `build`, `inspect`, `convert`
or `lint`, and given to `verify` without `--fixpoint`, before the command or after it. `--seeds`
and `--timeout` are `test`'s alone, a usage error given to `run`, `serve` or `verify --fixpoint`;
`test -o <file>` needs `--coverage`. Until then each of these was accepted and changed nothing.
The help forms are unchanged, and `--parallel` keeps the count of an earlier `--workers N`.

**Yield, park, unpark, cancellation points, masking, safepoint poll.** `processYield` stays
`Step::Yield`. Parking and waking are B below. Cancellation points (§8.2) are the sends and
backward jumps that already poll `Cancellation`, every park (B.4), and the explicit check
`Processor checkCancellation` (primitive `processCheckCancellation`, effect *process state*).
Masking stays `mask_depth`, raised by the runtime only (unwinding cleanups, settlement). The
safepoint poll of slice 1 is the existing `safepoint()` in `exec.rs`.

#### A.2 Slice 2 — the parallel executor (WS-A2, after slice 1 is green)

N worker OS threads (default: cores − 1, leaving a core to the OS and `mt-net`'s blocking-service
pool — the spike's number, Evidence; `--workers N`), each with its own `Interpreter`
(method cache, scratch, special oops are per worker), one `Allocator` (TLAB) over the shared
`Heap`, and one `WorkDeque`. `Scheduler` keeps the signature above; its fields become
thread-safe: run queues are per-worker `WorkDeque`s (owner push/pop LIFO at one end, stealers
FIFO at the other) plus one global injection queue for wakes and spawns from other workers;
stealing is filtered by pool eligibility (§6.6); the `attention: AtomicU32` word per worker
carries `GC | QUIESCE | STOP`, polled where `safepoint()` already polls (one extra load);
helping (§27.3) is the `helper_hint` the parking worker follows; migration is the move of a
`Box<Process>` through a deque.

`WorkDeque` starts as `Mutex<VecDeque<Pid>>` behind the API `push/pop/steal`. ADR-003 named a
Chase–Lev deque, but a lock-free deque needs `unsafe` outside `mt-heap` (ADR-007). The mutex deque
is contended only by stealers of one worker; the Chase–Lev deque replaces it behind the same API
if the 16-core soak shows the lock, with an ADR-007 amendment for the one `unsafe` module.

**Quiescence handshake** (`Quiescer for Scheduler`, ADR-002): set `QUIESCE` on every worker's
attention word, request a `Safepoint` epoch, wait until every slot is `PARKED` or `HELD` (step 6);
each worker, at its next safepoint, flushes the authority caches of the process it runs
(`AuthorityContext::flush`) and parks — spinning for the handshake (Evidence; after 256 looks the
waits yield their thread, amendment at M4's close; a stopped worker's wait for the release sleeps
after 64 yields more, woken by the release and by every seat offer, amendment of slice WS-PF7);
parked processes have their caches flushed at `park` (cheap, and it removes a case). Filtering by
affected principal is an optimisation the soak may add.

**Stop-the-world GC across workers.** An allocation that finds the space above the GC threshold
returns `AllocError::CollectFirst`; the interpreter's `alloc` then runs the handshake with `GC`
set, becomes the collector, traces `WorldRoots` (every `ProcessSlot`, run queues hold pids only,
the `Ledger`, `AuthorityTables`, each worker's `Interpreter` roots and the CLI's pinned oops),
releases, and retries the allocation once. Collection never happens outside the handshake.
*Amended 2026-11-18 (ADR-034 A.5; slice WS-RC0):* the collector traces the roots once in a copy
and twice in one stop in a sliding compaction (ADR-034, WS-RC1): first to mark, its visitor
writing nothing back, then to rewrite, its visitor mapping each oop once; the test builds trace
them a third time, read-only, after the rewrite. `mt_heap::Roots::trace` is told its visit
(`mt_heap::Visit`): every holder hands the same oops in the same order in each visit of one stop,
rebuilds a structure keyed by oops only in a visit that rewrites (a copy's, a compaction's
second), keeping the order it hands the keys in, and may empty caches and report to the weak
policy and the ephemeron roots' naming in every visit. Each visit's record of the oops it was
handed — a count and an order-sensitive digest, the whole list in the test builds — is compared,
and a difference aborts the compaction (ADR-034 A.9).

**What `Heap` must become.** The list WS-A2 executes, in order (each step keeps M1 behaviour
with one worker):

1. `Space.words: Vec<u64>` → `Box<[AtomicU64]>` of `max_words` reserved at creation (virtual;
   the OS commits lazily) so no reallocation ever moves the words; `capacity` becomes the GC
   threshold. `Relaxed` loads and stores compile to plain `ldr`/`str`; this makes every slot
   access single-word atomic (§3.2) in safe code and removes the aliasing question entirely.
   Default `max_words` drops to `1 << 30` per semispace (8 GB virtual); flag `--heap-max`.
   *Note 2026-11-01 (ADR-024 B.6; slice WS-N1.3):* "the OS commits lazily" holds on macOS. On
   Windows the process heap commits a large allocation when it makes it — a heap's two zeroed
   semispaces charged 4 GiB against the system's commit limit at once —, so there a semispace's
   words are address space reserved with `VirtualAlloc` through `mt-platform`'s `Reservation`
   and committed ahead of use: `Space::acquire` commits up to a carve's end and 16 MiB beyond
   before its compare-and-swap (a refused commit answers `None`, as a carve beyond the
   reservation does), and a copy — a collection's or the image load's — commits its to-space up
   to the from-space's carved words and a copy chunk per label before anything moves (a refusal
   is the process's out-of-memory report). The words are reached through the same `[AtomicU64]`
   slice, the reservation's committed prefix, so no access path changes; macOS keeps the zeroed
   allocation.
   *Note 2026-11-06 (ADR-027 B.1 (ii); slice WS-N4.1):* on Windows the access path has changed
   since: the reservation carves the chunks and lends the words below its bump pointer, which
   every operation borrows once — ADR-024 B.6's note of this date. On macOS nothing changed.
   *Amended 2026-11-12 (ADR-032 E.8, E.9; slice WS-R1P.3):* the flag is wired as the heap's
   ceiling, `--heap-limit SIZE` — a quarter of physical memory by default —, and a session's
   heap reserves the ceiling per semispace (`HeapConfig::with_ceiling`: 32 GiB on the release
   machine), the threshold's bound half of it; the library's default stays 2 GiB, since a
   `cargo test` binary holds many heaps. The reservation is fallible (`SharedHeap::try_new`:
   `std::alloc::alloc_zeroed`, which answers null where `vec![0; n]` aborted), a refused
   `--heap-limit` a usage error and a refused default halved down to 2 GiB.
2. Every reader and plain writer takes `&self`: `slot`, `set_slot` (Relaxed; process-owned
   storage has one writer by authority), `set_slot_seqcst` and `compare_exchange_slot`
   (SeqCst; shared cells, see E), `set_tag`, `complete_value`, `object_id` (over
   `Mutex<IdTable>`), `set_byte`/`set_bytes` (atomic word read-modify-write; byte storage is
   either a value under construction by its allocator or process-owned). `bytes()` keeps its
   one `unsafe` view; `bytes_mut` is removed in favour of `set_bytes`.
3. `WorkerState` (hash stream, ID block, attempt frames, TLAB) leaves `Heap.workers` and becomes
   the worker thread's `WorkerHeap { heap: Arc<Heap>, slot: Arc<WorkerSlot>, state: WorkerState,
   tlab }` (`Send`, not `Sync`), which replaces both `&mut Heap` and `Allocator<'h>` in the
   interpreter and primitive signatures: `WorkerHeap::alloc(&mut self, req)`; reads and writes go
   through `Arc<Heap>`'s `&self` physical accessors. The fast path bumps the owned TLAB chunk with
   no atomic beyond the header stores; the slow path acquires a chunk with `space.bump.fetch_add`
   and pushes it onto `Mutex<Vec<Chunk>>`. (Amended 2026-10-17 with the spike: `Allocator<'h>` was
   the M1 borrow trick; roots are published at the safepoint, not passed to `alloc`.)
4. `Heap::collect(&self, roots: &mut dyn Roots)` runs only under the handshake; the Cheney
   copier works on the atomic words with Relaxed accesses. `gc_stress` is a reference-mode
   feature (one worker).
5. `ClassTable` behind `RwLock` (class definition is a reflective modification under the
   structured-op lock); `nil` and `image_root` are immutable after boot; `GcStats`/`AllocStats`
   atomics.
6. `Safepoint` is driven by the scheduler, not by `collect`, and its four counters become the
   per-slot state protocol of the spike: `WorkerSlot { attention: AtomicU32, state: AtomicU32
   (RUNNING | PARKED | IDLE | HELD), mailbox }` on its own cache line plus `Heap { leader, epoch,
   released }`. A parked worker's state *is* its acknowledgement; the leader takes an idle worker
   by CAS `IDLE → HELD` and traces its mailbox; every requester (collector, authority quiescence,
   image save) takes the `leader` CAS and a loser parks like a worker. `Heap::collect` asserts in
   debug builds that no slot is `RUNNING`, and code running under quiescence must not allocate
   (`NoAllocZone` armed while leading). (Amended 2026-10-17 with the spike.)
7. Per-attempt chunks stay per worker (`begin_attempt`/`end_attempt` on the worker's
   `Allocator`); `discard_attempt` is a handshake operation.
8. Image save requires quiescence (the boot process only, until M10).

The spike `spikes/multi-worker-heap` runs in parallel with this record and measures exactly
these steps; its `RESULTS.md` goes into the Evidence section when it lands.

### B. The wait protocol

#### B.1 Wait reasons and wait edges

```rust
// mt-process (ids from mt-core; usable by mt-sched, mt-facilities, diagnostics)
pub enum WaitReason {
    Future(ChildIdx),          // value / join / exception / awaitOutcome on a pending child
    Claim(EndpointIdx),        // TransferReceiver claim on a Pending endpoint
    Lease(LeaseId),            // M4: lease return
    Mailbox(ActorId),          // M3: waiting admission (Companion §3)
    Checkpoint(CheckpointId),
    Service(ServiceId),        // a blocking-service completion (mt-net)
    Sleep(Deadline),           // clockSleepMillis; reference mode advances a virtual clock when idle
}
pub struct Process { ..., pub wait_edge: Option<WaitReason>, pub last_wait: Option<WaitReason>, ... }
pub struct WaitList(Vec<Pid>);  // embedded in ledger records; push at park, drained at wake
```

`wait_edge` is the §31.1 wait edge: set by the scheduler at park, cleared at wake, reported by
`diag.processes` as the logical kind of the wait ("waiting on a future") without exposing
record indices or worker identity. `last_wait` is the reason just woken from; the resumed
primitive consumes it (`Process::take_last_wait`) — the service primitives need it (B.3).

#### B.2 How a primitive parks, and how it resumes

A primitive that finds its condition unsatisfied answers `PrimResult::Park(reason)` after
registering the waiter where completion will find it (the record's `WaitList`, the service
table, the timer heap, the checkpoint hold list). It leaves receiver and arguments on the stack
untouched. `Interpreter::send` turns `Park` into:

1. push `NativeKind::Resend { selector, arity, lookup_class }` over the receiver and arguments
   (receiver-slot convention, `push_native(kind, Marker::None, arity)`);
2. set `process.wait_edge`, answer `Step::Parked(reason)`.

When the process runs again, stepping the `Resend` frame (a) runs `safepoint()` — this is where
cancellation requested while waiting is delivered (§8.3, B.4) —, (b) pops the frame without
truncating the stack, and (c) reissues the send. The primitive therefore **re-executes** and
re-validates its condition (Companion §3.5 revalidation before acceptance); if the condition is
still unsatisfied — a spurious wake — it parks again. A runtime-internal checkpoint (A.1) that
holds is the same thing: the primitive arrives before acceptance, answers
`Park(WaitReason::Checkpoint(id))`, and on release re-executes from its send, passing through
the already-arrived checkpoint and reaching acceptance only then. The pattern is uniform for sends issued by
bytecodes, by `perform:` and by native frames, and it is the existing `continue_with`/`start_send`
shape (the stack is rebuilt, the send reissued). No Rust frame lives across the suspension
(ADR-003): the `Resend` frame is a logical frame like `UnwindContinue`.

Spurious wakes are tolerated by construction: `wake(pid)` of a process that is not `Waiting` is a
no-op; a stale pid left in a `WaitList` (the process was cancelled or woke for another reason) wakes
a process that re-parks on whatever it is now waiting for. Wakers therefore never need to remove
entries. *Amended by slice WS-WK:* two waits do not leave it to the re-executed step, which need not
come back to where the process waited — a hold at a checkpoint and a candidate's wait for its turn
(ADR-020 J.3): the executor looks first and parks the process there again (the fix notes "WS-WK").

```rust
// mt-interp
pub enum Step { Continue, Yield, Parked(WaitReason), Done(Oop), Terminated(Termination), Error(VmError) }
pub enum PrimResult { Return(Oop), Fail, Pushed, Control(Step), Park(WaitReason) }
pub enum NativeKind { ..., Resend { selector: Oop, arity: u16, lookup_class: Oop } }
impl Interpreter { pub fn run_for(&mut self, heap: &mut Heap, process: &mut Process, budget: u32) -> Step; }
```

Slice 2 adds `Step::Attention` (the worker's attention word is set; the worker handles the
handshake and steps the same process on).

#### B.3 Completion wakes the waiter

- A facility that establishes a terminal outcome (C.3) calls `sched.wake_all(&mut
  record.waiters)` after the write-once outcome is visible. Draining allocates nothing.
- A blocking-service operation (`netAccept`, `netRead`, `netWrite` with a timeout,
  `clockSleepMillis`, `fileRead`) is submitted, not performed: the `Host` trait splits
  `net_operation` into `submit(op, args) -> ServiceId` and `completion(id) -> Option<Result<Oop,
  HostError>>`; the primitive submits on first execution, records `(id → pid)` in
  `Scheduler.services` and parks with `WaitReason::Service(id)`; on re-execution it finds
  `last_wait == Some(Service(id))`, takes the completion and answers. The `CompletionQueue` of
  `mt-net` gets `set_waker(Box<dyn Fn(OperationId) + Send + Sync>)`, which the scheduler installs
  to call `wake(pid)`; in slice 1 the executor additionally drains the queue when nothing is
  runnable (`pop_timeout`). Interpreter workers never block in the operating system (§27.1).
- `clockWallMillis`, `clockMonotonicMillis`, `entropyBytes`, `netListen`, `netLocalPort`,
  `netClose`, `netShutdown` stay synchronous external effects. (Since WS-K6 their completions
  bypass the waker: the worker that runs one collects its completion itself, and no process
  registers for it; notes "WS-K6".)
- Timers: `Sleep(deadline)`; the executor wakes expired timers before `pick`. In reference mode
  the clock is virtual: when nothing is runnable and no service is pending, it jumps to the
  earliest deadline, so sleeps are deterministic and instantaneous in tests.

#### B.4 Cancellation delivered at park

`Ledger::request_cancel(child)` sets the child's `requested` word (shared with its
`Process.cancel`) and calls `sched.wake(pid)`. A waiting process thus runs its `Resend` frame,
whose first act is `safepoint()`; with `mask_depth == 0` the request is accepted and
`unwind(Pending::Terminate(Cancelled))` runs the `ensure:` cleanups — the wait is left
unperformed (§4.14.2, §4.19.1, §9.8.3, Companion §3.4). A cancellation requested while the
process runs is delivered at its next send or backward jump as today.

#### B.5 Helping

`Scheduler::park` consults `helper_hint(reason)`: for `Future(child)` whose producer is
`Runnable` and pool-eligible for this worker, the worker dequeues and runs the producer next
("run the awaited process now", §27.3). The scheduler decides — never the facility —, so M3 can
add the actor `active_turn` check in one place and helping can never start a second turn. In
reference mode the hint is followed deterministically.

### C. Facilities as heap objects plus ledger records

#### C.1 Division of state

A facility object the application can hold is a runtime-protected heap object (`Tag::RUNTIME`,
no corpus instance variables, slots reached only by primitives; `mt_core::layout` is the single
source of truth, replacing the `placeholders.rs` interface requests). The obligation it stands
for while pending is a **ledger record**, keyed by `ChildIdx`/`EndpointIdx` (slot plus
generation, packed into one SmallInteger in the heap object). **A record lives from acceptance
to settlement**; settlement copies the terminal outcome into the heap object and frees the
record — so settlement writes existing slots and allocates nothing (§27.6.8), and after
settlement a handle needs no record. A stale index (generation mismatch) means "terminal, read
the handle". Endpoint records live until the endpoint is terminal *and* the producer child has
settled (§4.20.4: a late offer must still find `Abandoned`).

Well-known classes added to `mt_core::layout::well_known_classes` (and therefore an image layout
change: `RUNTIME_LAYOUT_VERSION` 2, ADR-005 amendment): `FUTURE`, `TASK`,
`CANCELLATION_CAPABILITY`, `OUTCOME`, `FAILURE_DESCRIPTION`, `CANCELLATION_DESCRIPTION`,
`SHARED_STORAGE`, `SHARED_REFERENCE`, `SHARED_STORAGE_CONTROL`, `TRANSFER_UNIT`,
`TRANSFER_RESULT`, `TRANSFER_RECEIVER`, `BOUNDARY_VIOLATION`, `INDEPENDENT_FAILURE`,
`RESOURCE_EXHAUSTED`, `TRANSFER_STATE_ERROR`, `ALREADY_CLAIMED`, `INVALID_CAPTURE`.

#### C.2 Layouts (`mt_core::layout`, all `Tag::RUNTIME` unless stated)

```text
future_object            CHILD (SmallInteger ChildIdx or nil once terminal), STATE (#pending #completed
                         #failed #cancelled), OUTCOME (result oop | FailureDescription | CancellationDescription
                         | SmallInteger-encoded MinimalFailure), KIND (#future | #task)
task_object              CHILD, PRINCIPAL (SmallInteger pid), OBSERVATION (the future_object), PERMISSIONS
                         (SmallInteger bits: PRIORITY = 1), PRIORITY_RANGE (Array of two SmallIntegers)
cancellation_capability  CHILD (nil once terminal), TARGET_HASH (SmallInteger identity hash of the target
                         Process object: identity only), STATUS (#active | #ended)
outcome_object           VARIANT (#succeeded #failed #cancelled), PAYLOAD        -- tag VALUE (read-only identity)
failure_description      TAG (Symbol), SCHEMA (ExceptionEscapeSchema or nil), CLASS_NAME (Symbol), DELIVERY
                         (#typed #descriptive #minimal), MESSAGE_TEXT (String or nil), FIELDS (Array of
                         (Symbol, value) pairs or nil), CAUSES (Array of FailureDescription), OMITTED (Boolean),
                         TRUNCATED (Boolean), REASON (Symbol), ORIGIN (SmallInteger)   -- tag VALUE
cancellation_description REASON (value or nil), ORIGIN (SmallInteger)                       -- tag VALUE
shared_storage_object    STATE (SmallInteger: readonly_count 30 bits, exclusive_active bit, pending_external bit),
                         MANAGER (SmallInteger pid or nil), SIZE (SmallInteger),
                         indexed: 2·SIZE words, cell i = (value at 2i, orec at 2i+1)   -- never application-visible
shared_reference         STORAGE (shared_storage_object), MODE (#readWrite | #readOnly)
shared_storage_control   STORAGE, PRINCIPAL (SmallInteger pid)                  -- owner-bound
transfer_unit            REGION (RegionDescriptor), UNIT (SmallInteger UnitId)     -- tag VALUE, descriptor
transfer_result          UNIT (transfer_unit), ROOT                                 -- tag VALUE, descriptor
transfer_receiver        ENDPOINT (SmallInteger EndpointIdx or nil once terminal), RECIPIENT (SmallInteger pid),
                         STATE (#pending #ready #claimed #abandoned #failed #cancelled), RESULT (root oop after
                         claim, FailureDescription, CancellationDescription or nil), ORIGIN (ADR-018 A.1),
                         SUPERVISOR (0.10.0, ADR-041 K: SmallInteger pid of the process that supervises the
                         producer, or nil; written once, when the producer is accepted)
process_object           PID, NAME (unchanged); M2 adds BAND (SmallInteger) for the own-process accessors
```

The orec word is a SmallInteger whose low two bits are the state (`00 Unlocked(v)`, `01
TxLocked(attempt)`, `10 Granted(lease)`) and whose upper 61 bits are the version, attempt or
lease id; being an immediate it is invisible to the collector and never a reference.

#### C.3 Ledger records (`mt-ledger`)

```rust
pub struct ChildRecord {
    pub state: AtomicU8,                 // Reserved | Accepted | Running | Settling | Terminal
    pub outcome: OutcomeSlot,            // write-once: kind: AtomicU8 { Pending, Succeeded, Failed, Cancelled }, payload: Oop,
                                         //             minimal: MinimalFailure  (payload written before kind, Release/Acquire)
    pub requested: Arc<AtomicBool>,      // the external cancellation word shared with Process.cancel
    pub derived_cancel: DerivedCancel,   // M6; { epoch: u64, cause: u32 }
    pub minimal_failure: MinimalFailure, // 16 bytes, no references
    pub waiters: WaitList,
    pub handle: Oop,                     // the future_object (a ledger root); settlement writes STATE/OUTCOME there
    pub pid: Pid, pub hash: u32, pub id: Option<ObjectId>,   // logical identity from acceptance (Companion §2.2)
    pub pool: PoolId, pub base_priority: u8, pub control_principal: Pid,
    pub origin: Pid,                     // WS-K77: the creator's origin; its own pid for a
                                         // host-admitted process and an actor message; an
                                         // invocation's: its operation's (notes of WS-K77)
    pub result_mode: ResultMode,         // Repeated | Transfer(EndpointIdx)
    pub parent: Option<ChildIdx>, pub scope: Option<ScopeIdx>, pub settle_next: Option<ChildIdx>,  // M4
}
pub struct EndpointRecord {
    pub state: AtomicU8,                 // Pending | Ready | Claimed | Abandoned | Failed | Cancelled
    pub recipient: Domain,               // Process(pid) in M2; Actor(aid) in M3
    pub producer: Option<ChildIdx>,
    pub producer_settled: bool,          // WS-K11 (M8): its endpoint step taken, the record kept
    pub unit: Option<UnitId>, pub region: Option<RegionId>,
    pub root: Oop,                       // ledger root while Ready
    pub failure: Oop,                    // FailureDescription or SmallInteger MinimalFailure
    pub waiters: WaitList,
    pub handle: Oop,                     // the transfer_receiver
    pub disposition_next: Option<EndpointIdx>,
}
pub struct MinimalFailure { pub category: u8, pub reason: u8, pub flags: u8, pub _pad: u8, pub origin: u32, pub position: u64 }
pub enum Reason { ApplicationExhaustion, AdmissionExhaustion, EncodingExhaustion, ReconstructionExhaustion,
                  ResultAssemblyExhaustion, CleanupFailureNoDetail, VmFault }           // §27.6.4
// flags: CANCEL_INCORPORATED | DETAIL_OMITTED | MORE_FAILURES

pub struct Ledger { children: Slab<ChildRecord>, endpoints: Slab<EndpointRecord>, capacities: Capacities, governor: Option<Arc<dyn FaultGovernor>> }
impl Ledger {
    pub fn reserve(&self, plan: Plan) -> Result<Reservation, AdmissionExhausted>;   // Plan { children: u16, endpoints: u16 }
    pub fn release(&self, r: Reservation);                                           // pre-acceptance failure; also on Drop
    pub fn accept_child(&self, r: &mut Reservation, init: ChildInit) -> ChildIdx;    // flips Reserved → Accepted
    pub fn accept_endpoint(&self, r: &mut Reservation, init: EndpointInit) -> EndpointIdx;
    pub fn child(&self, idx: ChildIdx) -> Option<&ChildRecord>;                      // None for a stale index
    pub fn request_cancel(&self, idx: ChildIdx, sched: &Scheduler) -> CancelOutcome; // NoOpTerminal | Requested
    pub fn settle_child(&self, idx: ChildIdx, outcome: Settled, heap: &Heap, sched: &Scheduler);  // writes handle slots, drains waiters, frees the record
    pub fn abandon_endpoints_of(&self, pid: Pid, tables: &mut AuthorityTables);      // Companion §1.5, allocation-free
}
```

`Slab` is a fixed-capacity vector with an intrusive free list and a generation per slot;
`reserve` takes the slab mutex (admission is never on the hot path), settlement touches atomics
only. *Amended on 2026-12-27:* an index carries 31 bits of the generation, and the free list hands out
the slot that was freed last. So a program that makes one task scope after another uses one slot for all
of them, and one slot in each shard for children. After 2³¹ uses the index no longer packed, and the
process ended with a fatal error after the record was in the ledger. A slot retires now after 2³⁰ uses:
it leaves the capacity with its last record, so a reservation keeps its slots, and the next reservation
makes a new one. The other half of the range is for a sequential lending, whose one record advances the
generation with each grant (ADR-018 B.7); a grant beyond it is refused as one for which there is no
memory. That costs the memory of one empty slot in about a thousand million uses.

Capacities are VM flags with ADR-003's defaults (`--ledger-children 65536`,
`--ledger-endpoints 16384`; leases and aggregates arrive in M4). `AdmissionExhausted` is
reported through the facility's pre-acceptance path: the creating primitive fails and the body
signals `ResourceExhausted`; no child, endpoint or authority change exists (X-27.6.10-01).

A `MinimalFailure` packs into 56 bits, so the `OUTCOME` slot of a handle can carry it as a
SmallInteger when the `FailureDescription` could not be allocated (reason
`EncodingExhaustion`) — the no-allocation reporting path of §27.6.4 and X-27.6.10-02.

**Settlement of a child** (`Executor::settle`, native, `mask_depth > 0`, allocation-free
except the Reporting-class description that may fail into the minimal record):

```text
Done(v), Repeated      → boundary::validate(v, Recipient::Repeated)  ok → Succeeded(v)
                                                                      err → Failed(description of BoundaryViolation)   (§9.4, F-34.3-006)
Done(v), Transfer(ep)  → v is a transfer_result whose unit the producer owns → escrow publication (§4.18.3):
                         validate outgoing references and root; region.domain := Escrow; quiesce; endpoint Ready
                         (or Abandoned-then-discard if the receiver abandoned first, §4.20.2); Succeeded(nil) on the
                         child record; else Failed(description)
Terminated(Unhandled e)→ Failed(encode(e))                          (F)
Terminated(Cancelled)  → Cancelled(description of the request)      -- an exception escaping cancellation cleanup already
                                                                       arrives as Unhandled: failure over cancellation (§8.5)
Error(e)               → Failed(minimal VmFault)                   -- reported first (A.1; slice WS-K96)
Error(OutOfMemory)     → Failed(minimal ApplicationExhaustion, OUT_OF_MEMORY)  -- a typed ResourceExhausted at
                                                                       its first observation (D199; slice WS-K96)
then: write STATE/OUTCOME of the handle; drain waiters; abandon_endpoints_of(pid); the process's region stays
      Domain::Process(pid) and becomes inaccessible (Companion §1.2); free the record; slot Terminal.
```

*Amended 2026-12-17 (the administrator's decision of 2026-12-17, D199; slice WS-K96):* a process
that runs out of memory outside a lease (`Error(Allocation(OutOfMemory))`) and is not a host's
settles a minimal record of reason `ApplicationExhaustion` marked with the flag `OUT_OF_MEMORY`
(the flags byte's value 8: bit 3 of the flags, bit 19 of the packed word) — allocating nothing
while its live set is still rooted —,
and its first observation makes it a typed `ResourceExhausted` description in the observer's
context (`Interpreter::exhaustion_description`): a `Future`'s or a `Task`'s `value` signals
`ResourceExhausted`, `exception` answers it, a structured aggregate holds the typed entry, an
actor's reporter is told it; where that cannot be allocated, the `#minimal` description of reason
`applicationExhaustion` stands in. A host's process keeps its raw outcome, the command's fatal
error. Every other `Error(e)` stays `Failed(minimal VmFault)`; since 2026-12-28 a request for an
object longer than any may be (`LengthTooLarge`) settles as out of memory does. "Fix notes (WS-K96, after
0.8.1)" below.

Exactly one terminal outcome is published (§8.5) because the outcome slot is write-once and
written by the settling worker alone.

Settlement is a resumable native state machine, not a straight-line function: `Settle { phase:
Validate | Publish | Record | Done }` lives in the `ProcessSlot` of the terminated process
(state `Settling`, `mask_depth` conceptually raised: cancellation requests are recorded, never
delivered). Escrow publication arrives at `#escrowPublishBeforeAcceptance` before revoking the
producer's authority and at `#escrowPublished` after; a hold parks the slot with
`WaitReason::Checkpoint` and `settle` resumes at the same phase on wake, re-validating the
endpoint state — a receiver that abandoned meanwhile sends the unit to managed discard and the
producer's outcome stays `Succeeded(nil)`, never `Failed` (F-34.3-011, F-34.3-031, F-34.3-032).

#### C.4 Primitive contracts (`mt-facilities::PRIMITIVES`, registered into the interpreter's `PrimitiveRegistry`)

`mt-interp` exposes `PrimitiveRegistry::with(&[&PRIMITIVES, &mt_facilities::PRIMITIVES])`;
`manytalk` assembles the registry for the interpreter and for `BootOptions::primitive_effects`
(the compiler resolves `<primitive: #name>` by name, the interpreter by registry index).
Effect categories are those of §30.1 as `mt_bytecode::EffectCategory`. "Fails" means fall-through
to the method body, which signals the named exception; "signals" means the primitive raises it
before any effect. Every creation primitive fails with `TransactionEffectError` inside a
transaction (`process.txn.is_some()`), as `regionCreate` does today.

| Name | Receiver / arguments | Semantics | Failure (body signals) | Effect |
|---|---|---|---|---|
| `childCreate` | `BlockClosure >> privateSpawnSnapshotting: names transferTo: receiverOrNil on: poolOrNil controlled: aBoolean` | Independent creation (§6.1): resolve the manifest and plan (D), snapshot, validate (`Recipient::Child`), `ledger.reserve`, create the child region and `Process`, build the one-shot environment template, accept; answers a `Future` (observation handle, §8.11.3) or, with `controlled`, a `Task` (owner-bound control handle whose `observation` is the Future). With a `TransferReceiver` the result mode is transfer and the receiver's endpoint is bound to this child (one producer per endpoint). | boundary → `BoundaryViolation`; plan → `InvalidCapture`; admission → `ResourceExhausted`; bound receiver → `TransferStateError` | independent creation |
| `futureState` | `Future >> state` | `#pending`, `#completed`, `#failed` or `#cancelled` (a Level 0 observation barrier). | never | process state |
| `futureValue` | `Future >> value`, `Future >> join`, `Future >> result` | Parks while pending (`WaitReason::Future`); then: completed → the result; failed → signals the typed reconstruction (F) or `IndependentFailure` carrying the description; cancelled → outcome-mediated cancellation (`Pending::Terminate(Cancelled)`, §8.8; *amended 2026-10-19*: `ProducerCancelled`, see "Amendment (2026-10-19): observing a cancelled producer"). Repeated observation re-delivers (§9.3). | — | suspension |
| `futureException` | `Future >> exception` | Parks while pending; `nil` when completed; a fresh typed reconstruction or the `FailureDescription` when failed; delivers cancellation when cancelled. | — | suspension |
| `futureAwaitOutcome` | `Future >> awaitOutcome` | Parks while pending; answers an `Outcome` (fresh read-only wrapper, same payload identity, §9.8.4); never signals the producer's failure or delivers its cancellation. Forbidden in a transaction even for a terminal producer. | transaction → `TransactionEffectError` | suspension |
| `taskObservation` | `Task >> observation` | The attenuated `Future` (§8.11.5). Principal only. | not the principal → `OwnershipError` | process state |
| `taskCancel` | `Task >> cancel` | Records the request and wakes the target (B.4); terminal target → no-op. Principal only. | `OwnershipError` | process state |
| `taskCancellation` | `Task >> cancellation` | Issues a bearer `CancellationCapability` for the task (§8.11.5). Principal only; forbidden in a transaction. | `OwnershipError` | authority |
| `taskPriority`, `taskSetPriority` | `Task >> priority`, `priority:` | Base band within `PRIORITY_RANGE` (§8.11.6); the record and the scheduler slot are updated. Principal only. | out of range → `InvalidPriority`; `OwnershipError` | process state |
| `cancellationCancel` | `CancellationCapability >> cancel` | As `taskCancel`, by possession (bearer). | never | process state |
| `cancellationIsActive` | `CancellationCapability >> isActive` | Whether the target is not yet terminal (its own status only, §8.11.2). | never | process state |
| `outcomeVariant`, `outcomePayload` | `Outcome >> variant`, `payload` | Plain reads of the read-only wrapper; the corpus derives `isSucceeded isFailed isCancelled result failureDescription cancellationDescription`. | never | immutable read |
| `sharedStorageCreate` | `SharedStorage class >> managedSize: count initial: initialValue` | Validates `initialValue` for repeated sharing, allocates the storage with every cell `Unlocked(0)`, answers the owner-bound `SharedStorageControl` (`readWrite`, `readOnly` derive the references). `SharedStorage class >> size:initial:` answers `(self managedSize: … initial: …) readWrite`. | boundary → `BoundaryViolation`; exhaustion → `ResourceExhausted` | managed write |
| `sharedAt` | `SharedReference >> at: index` | Versioned-cell read (E). | bounds → `SubscriptOutOfBounds` | managed read |
| `sharedAtPut` | `SharedReference >> at: index put: value` | Read-only reference → `OwnershipError` before contents; validate `value` for repeated sharing before touching the cell (F-34.3-017); versioned-cell write. | `OwnershipError`, `BoundaryViolation`, `SubscriptOutOfBounds` | managed write |
| `sharedReadOnly` | `SharedReference >> readOnly` | A read-only reference to the same storage (not reversible, §4.14.3). | never | managed write |
| `sharedSize` | `SharedReference >> size` | The slot count. | never | immutable read |
| `sharedControlReference` | `SharedStorageControl >> readWrite`, `readOnly` | The references; principal only. | `OwnershipError` | managed write |
| `transferUnitDefine` | `TransferUnit class >> define: anOwnedRegion` | Owner, unsealed, no incompatible borrow, no shared or runtime storage → `tables.seal`; answers the descriptor. | `OwnershipError`, `RegionSealed`, `TransactionEffectError` | authority |
| `transferUnitUnseal` | `TransferUnit >> unseal` | §4.17.3: not in escrow, no acceptance in progress → `tables.unseal`. | `TransferStateError`, `OwnershipError` | authority |
| `transferReceiverCreate` | `TransferReceiver class >> new` | An endpoint record `Pending` bound to the current process domain; answers the receiver (§4.18.1: the minimum receiver is bound to one domain). | admission → `ResourceExhausted` | authority |
| `transferState` | `TransferReceiver >> state` | The endpoint state Symbol (§4.18.4); an ordinary lifecycle observation open to **any holder** (harness requirement 3). | never | process state |
| `transferClaim` | `TransferReceiver >> claim` | Recipient domain only (`RECIPIENT == pid`, else `OwnershipError` before inspection). Pending → park (`WaitReason::Claim`); Ready → `#claimBeforeAcceptance`, claim acceptance (§4.19.2: `region.domain := Process(recipient)`, quiesce, Claimed, root written into `RESULT`), `#claimAccepted`, answers the root; Claimed → `AlreadyClaimed`; Abandoned → `TransferAbandoned`; Failed → the safe failure (F.3); Cancelled → cancellation (*amended 2026-10-19*: `ProducerCancelled`). | as listed; `OwnershipError`; `TransactionEffectError` | suspension |
| `transferAbandon` | `TransferReceiver >> abandon` | Recipient domain only. `#abandonBeforeAcceptance`; Ready → Abandoned and managed discard (`region.domain := Discarded`, quiesce); Pending → Abandoned and `request_cancel(producer)`; Abandoned → no-op; Claimed → `TransferStateError`; Failed/Cancelled → no-op (§4.20.2–4.20.3). | `TransferStateError`, `OwnershipError`, `TransactionEffectError` | authority |
| `boundaryAssess` | `Object >> boundaryAssessmentFor: recipient mode: mode` | Companion §5: `#admissible`, `#inadmissible` or `#requiresValidation`, running the engine of D in assessment mode (no grant, no reservation; indeterminate when it would need another process's authority). `recipient` is `#child`, `#shared` or a `Future`/`Task`; `mode` is `#repeatedSharing` or `#transfer`. | unknown mode → `InvalidArgument` | process state |
| `checkpointReach`, `checkpointAwait` | `Checkpoint class >> reach: aSymbol`, `await: aSymbol` | A.1. | never | suspension |
| `scheduleInstall`, `scheduleUninstall`, `scheduleStatus` | `ScheduleScript >> install`, `uninstall`, `status` | A.1; `install` fails on an invalid script. | invalid → `InvalidSchedule` | diagnostics |
| `processCheckCancellation` | `ProcessorScheduler >> checkCancellation` | An explicit cancellation point (§8.2). | never | process state |
| `processesSnapshot` | `RuntimeDiagnostics class >> processes` | Array of read-only records `{ pid, name, band, state, waitKind, steps }` for every live process; a §31 diagnostic (no worker ids, no record indices). | never | diagnostics |
| `ledgerCounts` | `RuntimeDiagnostics class >> ledgerCounts` | Read-only record `{ children, childrenCapacity, endpoints, endpointsCapacity, pendingEndpoints, readyEndpoints, abandonedEndpoints, discardedUnits, regions, sharedStorages }` (harness requirement 10; X-27.6.10-01/02, C-6-004). | never | diagnostics |
| `faultInject` | `RuntimeFaultInjection class >> failAt: point class: class operation: op nth: n during: aBlock` (and the form without `operation:`, meaning any) | Installs a `CountingGovernor` runtime-wide for the dynamic extent of the block under a `RuntimeCleanup` native frame (uninstalled on every exit), evaluates the block and answers whether the governor fired (G); development images with the `fault-injection` feature only, `#notAvailable` otherwise so the test can skip. | unknown symbol → `InvalidArgument` | diagnostics |
| `transcriptTake` | `TranscriptStream >> privateTake` (host) | Answers the text accumulated in the host's transcript device since the last take, or `nil`; the server task fans it out (H). | never | external |

Primitives that re-enter Smalltalk (`futureValue` signalling a reconstructed exception) push
frames and answer `Pushed` exactly as `exceptionSignal` does.

#### C.5 Handles and their boundary classification (§8.11.2, §7.5)

| Object | Observe | Result | Cancel | Scheduling | Passage (boundary engine verdict) |
|---|---|---|---|---|---|
| `Future` | state | `value`/`join`/`exception`/`awaitOutcome` | no | no | **Pass** (protocol object, repeatedly shareable) |
| `Task` | via `observation` | via `observation` | `cancel` | `priority:` within range | **Reject** (owner-bound; principal checked at every use, `OwnershipError`, F-34.3-132) |
| `CancellationCapability` | `isActive` | no | `cancel` | no | **Pass** (bearer; explicit passage delegates, E-33.6-22) |
| `Process` | identity, `name` | no | no | no | **Pass** (non-authorizing; `priority`/`isTerminated` only for the active process, F-34.3-133) |
| `TransferReceiver` | `state`, by any holder | one-shot `claim`, recipient domain only | `abandon`, recipient domain only | no | **Pass** as a non-authorizing reference (like a `Process` reference): §8.11.2's "bound to its receiving ownership domain" binds the *authority* (`claim`, `abandon` check `RECIPIENT` and fail with `OwnershipError` before inspection, §8.11.8); state observation is the ordinary lifecycle observation of §4.18.4 (harness requirement 3) |
| `SharedReference` | — | `at:` (`at:put:` if read-write) | — | — | **Pass** (bearer, keeps its mode) |
| `SharedStorageControl`, `RegionControl`, `OwnedRegion` | — | — | — | — | **Reject** (owner-bound) |
| `Outcome`, `FailureDescription`, `CancellationDescription`, descriptors (`RegionDescriptor`, `FootprintDescriptor`, `TransferUnit`), `ExceptionEscapeSchema`, `ValueDescriptor`, `CaptureManifest`, classes, compiled code, `SafeCallable` | — | — | — | — | **Pass** (read-only or protocol objects; descriptors grant nothing) |
| `OfferDescription`, `AnswerPlan` (0.10.0; ADR-041 F, H.1) | — | — | — | — | **Pass** (read-only, judged with what they hold): the runtime puts into a description only what everyone may have; each argument of a plan must be admissible for the recipient (§19.12.6) |
| `LiveOffer` (0.10.0; ADR-041 J.5) | — | — | — | — | **Reject** (owner-bound to the supervising process, §19.12.9) |
| `TransferResult` | — | — | — | — | **Reject** except as the result of a transfer-mode child (§7.5) |
| `BlockClosure`, `Context` | — | — | — | — | **Reject** (ordinary closure, unrestricted activation; F-34.3-143) |

Observation handles cannot be upgraded (§8.11.5): there is no primitive from a `Future` to a
`Task` or a `CancellationCapability`; reflection sees only the slots above (F-34.3-131).

#### C.6 Who creates the endpoint (harness requirement 4)

The recipient creates its receiver (`TransferReceiver new`, bound to the creating process) and
spawns the producer with `futureTransferTo:`/`futureSnapshotting:transferTo:`, which binds the
receiver's endpoint to the new child (one producer per endpoint; a second binding fails with
`TransferStateError`). A `Task` body can therefore be the receiving domain, and the recipient's
termination abandons every endpoint bound to its pid (Companion §1.5, `abandon_endpoints_of`).
Designating another process's domain, and transferring an endpoint, are not provided in M2
(§4.18.1).

### D. Boundary invocation and validation

#### D.1 Capture plans in M2

`snapshotting:` is the only policy; `borrowing:` and `allocating:` (M4) fail with
`InvalidCapture` ("not available before stage 4"). The engine that `childCreate` and
`safeCallableCreate` share moves from `primitives/blocks.rs` into `mt_interp::capture`:

```rust
pub struct ResolvedPlan { pub entries: Vec<(Oop /*name*/, u16 /*level*/, u16 /*index*/, Policy)>, pub references_self: bool, pub has_nlr: bool }
pub fn resolve_plan(interp, heap, closure: Oop, plan: Oop) -> Result<ResolvedPlan, PlanError>; // PlanError: MutableWithoutPolicy(name) | UnknownName(name) | Conflicting(name) | Borrowing | Allocating
pub fn build_template(interp, heap, process, closure, &ResolvedPlan, recipient: Recipient, reject_nlr: bool) -> Result<Oop /*template array, tag VALUE*/, Violation>;
```

`resolve_plan` is today's manifest walk: every mutable cell of the manifest (including nested
dependencies, §6.8.3) must be named by the plan (`MutableWithoutPolicy` otherwise, F-34.3-036),
every plan name must resolve to exactly one binding (`UnknownName`, `Conflicting`), unused source
receivers and locals are not imported (F-34.3-035). `build_template` reads each capture under the
creator's authority (snapshot reads, §6.8.6), validates it with the boundary engine and records
`(level, index, value)` in a read-only template — the same template `SafeCallable` uses, so the
child's entry activation **is** `activate_safe_callable` on a one-shot template: a fresh
environment per invocation (§6.8.2), invocation-private cells (F-34.3-037), no copying of
referents (F-34.3-038), reflection sees only the imported bindings (F-34.3-041).

The one difference between the two constructions is `reject_nlr`: safe-callable construction
rejects a lexical non-local return (§6.9.6); boundary invocation does not. A `^` executed in the
child finds a frame whose `home` is `nil` and therefore `HomeStatus::Dead` → `CannotReturn` in the
child (§6.8.8; F-34.3-042 "after successful capture import"). `self` is an immutable binding
like any other: a process-owned receiver fails validation (F-34.3-034, E-33.6-09).

#### D.2 The validation engine (`mt-authority::boundary`)

```rust
pub enum Recipient { Child(Pid) /*independent child*/, Shared /*a shared-storage cell or a globally accessible slot*/,
                     Repeated /*a future result: every observer*/, Transfer { unit: RegionId, recipient: Domain }, Assessment }
pub enum Mode { RepeatedSharing, Transfer }
pub enum Violation { ProcessOwned { tag: Tag }, ActorOwned, OwnerBound(ClassIndex), OrdinaryClosure, Context,
                     TransferDescriptorOutsidePublication, Escrowed, Discarded, TooDeep, Indeterminate }
pub fn validate(heap: &Heap, tables: &AuthorityTables, kinds: &BoundaryKinds, root: Oop, recipient: Recipient, mode: Mode) -> Result<(), Violation>;
pub struct BoundaryKinds { pass: Vec<ClassIndex>, owner_bound: Vec<ClassIndex>, reject: Vec<ClassIndex> }  // from well_known_classes at start-up
```

The walk is an explicit-stack DFS (no Rust recursion) bounded by a depth and node limit
(`TooDeep` is a boundary failure, never a stack overflow). *Amended 2026-12-24 (§1.4; ADR-016's
amendment of that date): it looks at each object once, values have no limit of depth or number, and
`MAX_OBJECTS` bounds the identity objects it descends into (`TooLarge`).*

- an immediate: pass;
- `Tag::VALUE` (completed values, read-only identity objects): pass the object, push every
  pointer field — a value may embed restricted identity references (§1.6, §6.8.4), a read-only
  literal array only literals;
- *Amended 2026-12-24 (§28.2, §8.11.1).* The class alone passes nothing. Until 0.9.2 the engine
  asked for the class before the tag, against the two rules around this note, so that what a program
  makes itself with a protocol class, by `basicNew`, crossed with whatever it held, and so did a
  read-only `Outcome` or `FailureDescription` that holds an object of its reader's. C.5's
  **Pass** means: a runtime-protected object of the class passes and stops the walk, a read-only one
  is judged with what it holds, and an instance of a program's own is its owner's storage. The
  refusals of C.5 hold for the class, whatever the tag;
- `Tag::RUNTIME`: decide by class through `BoundaryKinds` (table C.5); `Pass` stops the walk
  (a protocol object is a boundary, §7.2 — the engine never traverses *through* a `Future` or a
  `SharedReference`), `OwnerBound`/`Reject` fail;
- `IMAGE_SHARED_TAG` (region 0, shared domain): pass (globals and their instances are shared
  managed storage, §4.9) — the walk does not descend, their slots are the shared domain's own
  responsibility (E.3);
- any other tag: the region's domain decides — `Process(_)` fails with `ProcessOwned` unless
  `mode == Transfer` and the tag's region is `unit` (an internal reference moves with the unit,
  §7.5); `Actor(_)` fails (`ActorOwned`, F-34.3-146); `Escrow`/`Discarded` fail; `Runtime` is
  unreachable here.
- *Amended 2026-12-24 (§4.17.4, "Members that cannot change owner").* An exception in the unit fails
  with `Violation::Exception`, as a block and a `Context` do by their class: a settled child leaves
  them there under its default allocation lease. `Exception` and what inherits from it is told by the
  class table (`ClassRecord::superclass`), asked for the unit's own objects only: no other recipient
  admits an exception for its class, and the one it belongs to keeps it. The walk meets what the root
  reaches. A member that an alias alone reaches (F-34.3-267) asks for the validation of the whole
  unit: see the amendment "a transfer is judged by its whole unit" at the end.

A process-owned reference is rejected even when the recipient process owns it: a future result
must be admissible for *repeated* sharing (§9.4), and a child's capture of an object owned by
the child does not arise (the child does not exist yet). The engine does not inspect contents
behind a protocol object, so it never needs another process's authority; in M2 the captured
objects are the creator's and the stored values the writer's, so there is no intervening
mutation to synchronise against — the acceptance lock covers the table mutations only. M4's
borrowed footprints add `Recipient::Borrow` and run under the handshake (ADR-002).

Where it runs: in `childCreate` before `ledger.reserve`; in `sharedAtPut` and in the shared
branch of the barrier (E.3) before the store; in settlement on a child's result (C.3); in escrow
publication on every outgoing reference of the unit (§4.17.2 — the unit's objects are enumerated
by tag through the chunk table, which is why units are whole regions); in the encoder (F) for
every `survivingReference` and every identity reference embedded in a `completedValue`; in
`boundaryAssess` with `Recipient::Assessment`, where a verdict that would require inspecting
protected contents the caller lacks authority for is `Indeterminate` →
`#requiresValidation` (C-6-010, C-6-015, C-6-016: the assessment is never authority).

Safe callables keep their own construction rules on top of the engine: their captured
`SharedReference`s retain their mode (F-34.3-147) and their invocation results undergo their own
later validation (F-34.3-157: a result that reaches a future boundary is validated there).

### E. Shared storage as versioned cells

#### E.1 The storage object

`SharedStorage` storage is a runtime-protected heap object (C.2) with `2·SIZE` indexed words,
never application-visible (§4.14.1 "no unrestricted application-visible backing reference",
§28.2). Its cells are reached only through the `shared*` primitives, which are therefore the
one access barrier of those locations (ADR-006 hook 1): there is no second path, reflection
included (`basicAt:` on a `SharedReference` reaches the reference's own two slots and fails with
`OwnershipError`). ADR-002 described `SharedRef { region, mode }` and a per-region state word;
with the storage object carrying `STATE` and the reference carrying `STORAGE`, no region record
and no persisted region table is needed for a shared storage created at boot (the `#globals`
initialisation of ADR-009 creates the first ones), which is the reason for the change
("Amendments", ADR-002).

#### E.2 The cell protocol (`mt-authority::shared`, used by both executors)

```rust
pub static GVC: AtomicU64;                       // the global clock of ADR-006; never advanced before M5
pub enum Orec { Unlocked(u64), TxLocked(u64), Granted(u32) }   // ⇄ SmallInteger, low 2 bits the state
pub fn read_cell(heap: &Heap, storage: Oop, i: usize) -> Oop;
pub fn write_cell(heap: &Heap, storage: Oop, i: usize, value: Oop);   // after validation and the STATE check
```

`read_cell`: load the orec (SeqCst), spin-yield while `TxLocked` (never in M2), load the value,
reload the orec; equal → return the value, else retry. `write_cell`: CAS the orec from
`Unlocked(v)` to `TxLocked(me)`, store the value, store `Unlocked(max(GVC, v) + 1)` — **without
advancing `GVC`** (ADR-006 Evidence: a per-write tick serialises every shared write
machine-wide). Every access is one linearizable event (§3.3) and partial publication is never
observed (§3.4). `STATE` is read before the CAS: a non-zero `readonly_count` or
`exclusive_active` (M4 borrows) sends the writer to the grant wait of §4.16.6; `pending_external`
is the anti-starvation bit of ADR-006. In slice 1 the CAS is uncontended and costs a few
nanoseconds; the same code runs in both executors, so reference mode tests the production
protocol (ADR-006's "one global mutex" reference TM is M5a's transaction manager, not needed
here).

Bounds: `index` is 1-based in the corpus and checked before any cell access
(`SubscriptOutOfBounds`); a read-only reference fails before any cell access
(`OwnershipError`); the value of a write is validated before any cell access
(`BoundaryViolation`, F-34.3-017). Failure leaves the slot unchanged (§4.14.2).

#### E.3 The shared branch of the barrier (region 0) completed

`mt_authority::barrier::dispatch` step 3 (`IMAGE_SHARED_TAG`) becomes: reads proceed
(single-word atomic in slice 2, plain in slice 1); **writes validate the stored value** with
`boundary::validate(value, Recipient::Shared, RepeatedSharing)` and fail with the new
`AccessFault::Boundary` → `BoundaryViolation` before the store. This implements §4.9 ("a globally
accessible binding must not expose an exclusively owned reference") for global bindings
(`storeGlobal`, `globalAtPut`), class-side state (the `is_class_side_slot` path) and the slots of
the `#globals` instances. Consequence for the corpus: a class-side cache or a global can hold
values, read-only objects, protocol objects and objects allocated by the boot process — never a
process-owned object; lazily built class-side caches must be built in `bootstrapClasses` or live
in `SharedStorage` (ADR-009 P1). M1's `Transcript addListener:` storing a process-owned block into
a shared `OrderedCollection` is exactly what this rejects (H.4 replaces it).

Compound operations on region-0 objects stay unsynchronised (§4.14.2 last sentence); the
corpus moves concurrently written state to `SharedStorage` (P1). How globals and class-side
state become transactional is decision-queue item 8, with `global_binding { KEY, VALUE, OREC }`
as the planned route (M5).

`tables.check` keeps `Domain::Shared => Ok(())` for reads and writes (the validation is in the
barrier, not in the authority verdict), and `region_of_tag` gains `Domain::Escrow` and
`Domain::Discarded` verdicts: an alias into an escrowed or discarded unit fails with
`OwnershipError` before touching contents (F-34.3-033: managed discard without authority
revival; the quiescence handshake at escrow and discard flushes the producer's caches so the
retained alias reaches the slow path).

### F. Failure publication

#### F.1 Where

`mt-facilities::failure` — it needs `mt-values` (descriptors), `mt-heap`, `mt-authority::boundary`
and `mt-ledger::MinimalFailure`, all below it; `mt-tx` (M5) sits above `mt-facilities` in the
layer list and reuses it. If M5 prefers not to depend on the facilities crate, the module moves
to a crate `mt-failure` between `mt-authority` and `mt-facilities` without changing its API.

#### F.2 The trusted encoder

```rust
pub struct Limits { pub causal_depth: u8 /*from the schema, default 16*/, pub text_bytes: usize, pub sequence_len: usize, pub payload_nodes: usize }
pub enum Encoded { Description(Oop /*failure_description, tag VALUE*/), Minimal(MinimalFailure) }
pub fn encode(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process /*the producer, at settlement*/,
              exception: Oop, recipient: Recipient, limits: &Limits) -> Encoded;
pub fn reconstruct(interp: &mut Interpreter, heap: &mut Heap, process: &mut Process /*the observer*/,
                   description: Oop) -> Reconstructed;   // Typed(Oop /*fresh exception*/) | Descriptive(Oop /*the description*/)
```

`encode` reads the exception's class object's `DESCRIPTOR` slot: an `ExceptionEscapeSchema` of
exactly that class (not inherited, §19.11.2; F-34.3-174) or `nil`. For each declared field it
reads the instance variable by position through `rt_slot` — no accessor, printer, serializer,
equality or hash method runs (§19.11.5; F-34.3-175) — and checks the declared kind:

| Kind (corpus Symbol) | Accepted representation | Encoded as |
|---|---|---|
| `#scalar` | immediate; `Float`, `LargeInteger` value | the value itself |
| `#immutableText`, `#immutableBytes` | completed `String`/`Symbol`; `ByteArray` | the value (text bounded by `text_bytes`, `TRUNCATED` set) |
| `#completedValue` | a completed value whose embedded identity references each pass `boundary::validate(recipient)` | the value itself (complete representation, non-key fields included, §19.3; F-34.3-179) |
| `#survivingReference` | an identity reference passing `boundary::validate(recipient)` | the reference |
| `#optional` | `nil` or the inner kind | as such |
| `#boundedSequence` | an array literal or a read-only `Array` (`asReadOnlyCopy`) of at most `sequence_len` elements under the element kind; any other object is a violation, whatever its slots hold (ADR-016's last amendment) | a fresh read-only Array of encoded elements |

An omitted field is not read (`OMITTED := true`; F-34.3-178). A field violating its kind makes
the export fall back to **descriptive delivery** of the same tag with the offending field
omitted and `OMITTED` set — never silently treated as faithful (§19.8, §19.11.6). A class without
a schema is delivered descriptively with `TAG := class name`, no payload (§33.3). Causes: the
corpus `Exception` has no `cause` in M1; the encoder reserves `CAUSES` (bounded by
`causal_depth`, cycles cut by identity and marked `TRUNCATED`; F-34.3-183) for the M5 export,
where abort boundaries produce chains. (*A cause that is itself a structured operation's failure
keeps the failures of its children: amendment of 2026-12-31.*) The description is allocated in the producer's context
with `AllocationClass::Reporting` and tag `VALUE` (read-only: every observer may read it); if
allocation fails, `Encoded::Minimal` with reason `EncodingExhaustion` goes into the handle's
`OUTCOME` as a SmallInteger — no allocation, no rejected reference retained (§27.6.4; X-27.6.10-03
is M5's row, its mechanism exists from here).

Tag identity: `TAG` is the schema's `tagName` Symbol **and** `SCHEMA` is the schema object,
which *is* the fresh nominal tag identity of §19.11.2; `ExceptionEscapeSchema >> tagIdentity`
answers the receiver (the accessor exists so that tests and tools name the concept, harness
requirement 11) and `FailureDescription >> schema` answers it, so two schemas with the same
`tagName` compare unequal with `==` (F-34.3-173), and class-based handling recognises a typed
reconstruction by the class the schema names (F-34.3-177).

**Cause protocol** (harness requirement 11, F-34.3-183). `Exception` gains the instance
variable `cause` (`mt_core::layout::exception_object::CAUSE = 2`; `Exception >> cause`,
`cause:`, `Exception class >> signal:cause:`). Like `signalContext`, `cause` is a
**runtime-handled exception-control field** (§19.11.1): schemas do not declare it, the lowering
validator exempts it, and the encoder encodes the chain into `CAUSES` under the schema's
`causalLimit` (depth; each cause through its own schema or descriptively), cutting cycles by
identity and setting `TRUNCATED`. M5's abort boundaries produce the same chains.

*Amended for restart offers (ADR-041 H and M, 2026-12-24):* `Exception` has a third such field,
`lapsedOffer`, set by reconstruction alone (`exception_object::RUNTIME_HANDLED` names all three); a
`FailureDescription` has the slots `LAPSED_OFFER`, `EXCEPTION_CLASS` and `WITHHELD`, and an escape
schema `RESUMPTION` and `SUMMARY`.

**Schema-changing edits** (F-34.3-186). M2 has no redefinition protocol for identity classes
(M7's §28.3 code-modification and §28.6.1 classification); the testable legs now are: the
descriptor is frozen (`instVarAt:put:` → `ImmutableError`), `behaviorInstallMethod` and
`compilerEvaluate` leave schema, tag and version untouched, rebinding a class name through
`Smalltalk at:put:` leaves existing descriptions and tags unchanged, and a value class declared
at run time under an existing name gets a fresh tag. The layout-change leg is appended in M7.

#### F.3 Delivery

- `awaitOutcome` answers the description as data: `Outcome { #failed, FailureDescription }`
  (§9.8.2, §19.11.10; F-34.3-107, F-34.3-188). Repeated observations answer wrappers over the
  same description object (F-34.3-110).
- `value`/`join` on a failed producer with `DELIVERY == #typed` reconstructs: allocate the
  declared class with `basicNew`-equivalent raw allocation in the observer's region, install the
  decoded fields and the omission defaults by position, `signalContext := nil`, no constructor
  or `initialize` (§19.11.8; F-34.3-176), record the oop in `Interpreter.non_resumable` (a traced
  `Vec<Oop>` like `resized`; a weak table since M4, see "Long runs" below) so that
  `exceptionResume` on it fails with
  `ProtectedSemanticsError` (fresh identity, no resumption authority; F-34.3-185), then signal it
  by pushing the `signal` send. `#descriptive` or `#minimal` → signal `IndependentFailure`
  carrying the description (`description`, `tag`, `isDescriptive` — never an instance of the
  original class, F-34.3-182).
- `TransferReceiver claim` on a `Failed` endpoint delivers the same way.
- *Amended 2026-10-19:* a cancelled producer is not delivered as cancellation of the observer
  any more; `value`, `join`, `result` and `claim` signal `ProducerCancelled` (see "Amendment
  (2026-10-19): observing a cancelled producer" at the end of this record).
- Schema-changing class edits are rejected or routed to a new class (§19.11.12; F-34.3-186): the
  `ExceptionEscapeSchema` object is frozen, `behaviorInstallMethod` does not touch it, and
  class-header edits are M7's classification — the M2 test shows that rebinding a class name
  leaves existing descriptions and tags unchanged.

### G. Ledger skeleton, capacities, fault injection

Records, `reserve`/accept/release and settlement are C.3. In M2 every spawned process has a
`ChildRecord` (independent children; the root process the CLI creates has one too, so
termination bookkeeping is uniform) and every `TransferReceiver` an `EndpointRecord`. Lease and
aggregate records arrive in M4 with the same slab.

Every allocation the runtime makes on behalf of an obligation is tagged: records are Rust slab
slots (no heap allocation), the `Process` object and the first stack segment of an accepted
child are `AllocationClass::Application` in the child's context (their failure is
X-27.6.10-02: the accepted record settles with `Minimal(ApplicationExhaustion)`, the child
never runs application code, waiters are woken, the region is dropped), the `FailureDescription`
is `Reporting`, the handle objects are `Admission` (allocated before acceptance; their failure
is a pre-acceptance failure, X-27.6.10-01).

The fault hook: `InjectionPoint` moves from `mt-conformance` to `mt-core::categories` beside
`AllocationClass` (plain data; `mt-conformance` re-exports it and drops its duplicate
`AllocationClass` in favour of `mt_core::AllocationClass`); `mt-ledger` defines

```rust
// mt-core
pub enum FaultOperation { ChildCreate, EndpointCreate, EscrowPublish, Claim, Abandon, RegionCreate, SharedStorageCreate,
                          SafeCallableCreate, FailureEncode, Any }
// mt-ledger
pub trait FaultGovernor: Send + Sync {
    fn should_fail(&self, point: InjectionPoint, class: AllocationClass, operation: FaultOperation) -> bool;
    fn fired(&self) -> bool;
}
#[cfg(feature = "fault-injection")] pub fn set_governor(governor: Option<Arc<dyn FaultGovernor>>);
pub fn check(point: InjectionPoint, class: AllocationClass, operation: FaultOperation) -> Result<(), InjectedFailure>;   // a no-op without the feature
```

The **operation discriminator** (harness requirement 9) lets F-34.3-027 target the publication's
compound acceptance rather than the creation's. `mt-conformance`'s `Governor`/`CountingGovernor`
implement the trait with an `operation` filter (`Any` matches every operation); `childCreate`
calls `check(BeforeCompoundAcceptance, Admission, ChildCreate)` before `reserve` and
`check(BeforeCompoundAcceptance, Application, ChildCreate)` before allocating the handle, the
child's materialisation calls `check(AfterChildAcceptance, Application, ChildCreate)`, escrow
publication calls `check(BeforeCompoundAcceptance, Admission | Application, EscrowPublish)`
before revoking the producer's authority (reason `AdmissionExhaustion` or
`ApplicationExhaustion` in the minimal failure, state `Failed`, no escrow), and so on for every
operation of the enum; the `Heap`'s existing `inject_allocation_failure` stays as the
allocator-level injection. The corpus-facing form is `RuntimeFaultInjection failAt:
#beforeCompoundAcceptance class: #admission operation: #escrowPublish nth: 1 during: [ … ]`
(primitive `faultInject`, C.4): the governor is installed runtime-wide for the block's dynamic
extent under a mandatory cleanup frame, reference mode runs nothing else, and the answer says
whether it fired, so an injection test can never pass vacuously. Without the `fault-injection`
feature the primitive answers `#notAvailable` and the test records `skipped` with the message
`needs feature fault-injection`.

**Requirements on WS-A from the spike** (`spikes/multi-worker-heap/RESULTS.md` §5.4, §2.3; added
2026-10-17 when slice 0 landed): (1) the injection point and the class are explicit arguments at
every allocation site (`check(point, class, operation)` precedes the heap allocation whose
`AllocRequest` carries the class) — never a scoped "current phase", which would leak across nested
operations such as a child spawn inside the encoder; (2) counting is per `(point, class)` pair
(and operation) with `seen`/`fired`, so an unrelated `Reporting` allocation never advances a
count and no row test passes vacuously; (3) no shared per-allocation counter exists on the
production path — statistics, ID blocks and fault counting are per worker, and governor counting
is test-only (a single contended line costs 1 µs per allocation at 16 workers); (4) the ledger
keeps an attempt log `(point, class, granted)` (or per-class `AllocStats`) so a row can assert what
was *not* attempted after the injected failure (X-27.6.10-01: one denied admission attempt and
nothing else; -02: nothing after the denied application attempt); (5) settlement capacity is
reserved at admission and a `settling` guard (`NoAllocZone`) turns any allocation during
settlement into a debug panic — a `Settlement`-class allocation is a bug to assert on, not an
event to inject; (6) a ledger footprint snapshot (children, endpoints, authority, reserved
capacity) is comparable before and after an operation, so X-27.6.10-01 is one equality (the
`ledgerCounts` record of C.4 is its in-image form).

### H. Corpus and tools adoption (interface requirements for WS-C and WS-E)

The corpus stream designs the methods; this section fixes the classes, their packages, the
primitives they call and the rules they must follow. Standard Smalltalk-80 syntax throughout;
the selectors are the specification's illustrative ones.

1. **Package `Kernel-Concurrency`** (`#requires : [ #'Kernel-Closures', #'Kernel-Exceptions' ]`):
   `Future` (observation handle: `state isPending isCompleted isFailed isCancelled value join
   result exception awaitOutcome`), `Task` (control handle: `Task class >> execute:`,
   `execute:on:`, `execute:snapshotting:`, `execute:snapshotting:on:`; `observation cancel
   cancellation priority priority:` and the conveniences `join value awaitOutcome` forwarding
   to `observation`), `CancellationCapability` (`cancel isActive`), `Outcome` (`isSucceeded
   isFailed isCancelled result failureDescription cancellationDescription`),
   `FailureDescription`, `CancellationDescription`, `IndependentFailure` (an `Error` carrying a
   description, with its own escape schema); `Task execute:on:` takes a pool designator,
   `#default` or `#secondary` (the latter only when the VM flag configures a second pool); a
   `Pool` class waits for M4's task scopes (Open questions); and the `BlockClosure` extension
   `future`, `futureSnapshotting:`, `futureTransferTo:`,
   `futureSnapshotting:transferTo:` over `childCreate`. `Processor fork:` and `Process
   terminate` are **not** provided (ADR-009 P9: concurrency only through the spec's facilities;
   compatibility-plan rows); `Processor yield`, `activeProcess`, `checkCancellation` are the
   scheduler protocol.
2. **Package `Kernel-Shared`**: `SharedStorage` (class side: `size:initial:`,
   `managedSize:initial:`), `SharedReference` (`at: at:put: readOnly size isReadOnly`),
   `SharedStorageControl` (`readWrite readOnly`), `SharedDictionary` (over a `SharedStorage` of
   value keys: `at: at:ifAbsent: at:put: removeKey: keys`), `SharedQueue` (a bounded
   single-producer single-consumer queue over a `SharedStorage`: `nextPut:` by the producer,
   `next`/`nextOrNil`/`isEmpty` by the consumer, indices in two cells each written by one side).
   Class comments state the discipline: in M2 `SharedDictionary` has **one writer** (the
   creating principal by convention) and any number of readers, because compound updates are not
   atomic until `atomic:` (M5); `SharedQueue` is correct for one producer and one consumer by
   construction (publication order through the versioned cells). Every stored value is boundary
   validated by the primitive: identity objects of a process are rejected, values and protocol
   objects pass.
3. **Package `Kernel-Transfer`**: `TransferUnit` (`define:`, `unseal`, `region`),
   `TransferResult` (`root:unit:`, `build:` per §33.5: `OwnedRegion create`,
   `allocateDuring:`, `define:`, `root:unit:`; forbidden in a transaction), `TransferReceiver`
   (`new state isPending isReady claim abandon`), `TransferAbandoned` (`Error`).
4. **`TestRunner` and `TestResult`**: the in-image runner runs each test in its own `Task`:
   `Task execute: [ (testClass selector: selector) runCase ] snapshotting: #(testClass
   selector)` — the class is a shared object and the selector a value, so the task constructs
   the case itself (a `TestCase` instance would be process-owned and rejected); `awaitOutcome`
   records `testName -> outcome failureDescription` (safe descriptions, never exceptions; P6).
   `manytalk test` may keep its host-side driver (one process per test under the scheduler) or
   send `TestRunner runAll`; both produce the results schema.
5. **Web server** (WS-E, ADR-008): `HttpServer run` becomes accept-and-spawn: `netAccept` parks
   (B.3); for each connection the server creates a `SharedQueue` for transcript fan-out, records
   `handle -> (task, queue)` in a `SharedDictionary` it alone writes, and spawns `Task execute: [
   (ToolSession onHandle: h token: t queue: q) run ] snapshotting: #(h t q)` — the socket handle
   is a SmallInteger, the token a `String`, the queue a `SharedReference`; the task performs the
   HTTP read, token check and WebSocket upgrade itself, then `ToolSession run`. The server polls
   each task's `state` to drop finished sessions. Transcript output from any task reaches the
   host device through `transcriptWrite` as today; the server task reads it back with
   `transcriptTake` and puts it on every subscribed session's queue, whose session task writes
   it to its own socket. The in-image Transcript listener registry of the roadmap's M2 row is
   therefore not needed: a multi-writer registry cannot be built safely from M2's facilities
   alone (no compare-and-swap, no actor), and M3's Transcript actor replaces the device round
   trip ("Amendments", ADR-008/ADR-009).
6. **Sort blocks and predicates** (ADR-009 P3): `Collection >> sorted:` and the enumeration
   protocol accept any object answering `value:value:`/`value:`; kernel methods that hand a
   block to another process (none before M4's `parallelSort:`) take a `SafeCallable`. Every
   higher-order kernel method states its executable-input kind in its comment (§6.9.11).
7. **`Generator`** (ADR-010's open question): `Generator on: [ :yielder | … yielder yield: x
   … ]` runs the block in a `Task` created with `futureSnapshotting:` rules; elements cross
   through a `SharedQueue` (producer: the task; consumer: the enumerating process), so a
   generator supplies **values** — a process-owned element fails at `yield:` with
   `BoundaryViolation`; `do:` consumes (tier "stream"); `close` cancels the task through its
   control handle. The class comment states the tier and the restriction.
8. **`Checkpoint`** (`System`): `reach:` and `await:` over `checkpointReach`/`checkpointAwait`;
   **`ScheduleScript`** (`System`): `named:`, `checkpoint:`, `checkpoint:in:`, `order:before:`,
   `sequence:`, `install`, `uninstall`, `isComplete`, `remaining`; **`TestCase >> runSchedule:
   during:`** (SUnit) as A.1. **`RuntimeDiagnostics class >> processes`** and `ledgerCounts` over
   `processesSnapshot`/`ledgerCounts`. **`RuntimeFaultInjection`** (`System`) over `faultInject`
   (`failAt:class:nth:during:` and `failAt:class:operation:nth:during:`). **`Exception >> cause`,
   `cause:`, `Exception class >> signal:cause:`**; **`ExceptionEscapeSchema >> tagIdentity`**;
   **`FailureDescription >> schema`** (F). The conformance packages of the stage-2 plan are
   adopted as named there: `Conformance-Concurrency`, `Conformance-Transfer` (shared storage
   included), `Conformance-Closures`, `Conformance-SafeCallables`, `Conformance-Schemas`,
   `Conformance-Exhaustion`, `Examples-ProgrammingModel`, and `mt-conformance` for the Rust forms.
9. **Programming-model examples** (`Examples-ProgrammingModel`, WS-C): `Example05AwaitOutcome`
   (E-33.6-05), `Example09CapturedBlockRejected` (E-33.6-09), `Example11SharedCallableState`
   (E-33.6-11, a `SafeCallable` capturing a `SharedReference`), `Example21ObservationHandle`
   (E-33.6-21), `Example22CancellationDelegation` (E-33.6-22), with narratives in
   `docs/understand/programming-model/`.
10. **The `<mt-processes>` tool** (WS-E): the operation `diag.processes` returns
    `RuntimeDiagnostics processes` (pid, name, band, state, wait kind, steps) and is labelled
    *diagnostics* in the UI (§31); `lifecycle.self` returns the session task's own `Future
    state` and name — the only lifecycle facts the session holds authority for (§8.11.7). No
    operation exposes worker identity, record indices or another process's priority.

### I. Implementation sequence and ownership

| Slice | Stream | Touches | Consumes | Delivers (interfaces of this record) |
|---|---|---|---|---|
| 0 | integrator | `mt-core` (ids, `InjectionPoint`, layouts of C.2, well-known classes), `mt-process` (`WaitReason`, `wait_edge`, `last_wait`, `take_last_wait`), `mt-bytecode` (none), ADR amendments below | — | the shared vocabulary; `RUNTIME_LAYOUT_VERSION` 2 |
| 1 | **WS-A** | `mt-sched` (A.1, incl. checkpoints and scripts), `mt-ledger` (C.3, G), `mt-interp` (B.2: `Step::Parked`, `PrimResult::Park`, `Resend`, `run_for`, `PrimitiveRegistry`, `non_resumable`, barrier `AccessFault::Boundary`; the `checkpoint*`, `schedule*`, `ledgerCounts`, `processesSnapshot`, `faultInject` primitives), `mt-authority` (`Quiescer for Scheduler`, `Domain::Escrow/Discarded` verdicts), `mt-net` (`set_waker`), `manytalk` (`Session` → `Executor`; `--reference`, `--seed`, `--seeds`, `--timeout`; host `submit`/`completion`; results-schema additions) | slice 0 | a scheduled image: `Processor yield` across two processes, `Checkpoint reach:`/`await:` under an installed script in reference mode, deadlock reporting, service waits park, cancellation at park, ledger reserve/settle, the `childCreate` skeleton (template from `capture`, settlement into a `Future`) |
| 1 | **WS-F** | `mt-authority::boundary` (D.2), `mt-authority::shared` (E.2), `mt-interp::capture` (D.1, refactored out of `blocks.rs`), `mt-facilities` (C.4 primitives, `failure` F) | slice 0; WS-A's `Scheduler` and `Ledger` APIs (signatures above; a stub executor until slice 1 lands) | the facility primitives, shared storage, endpoints, the encoder |
| 2 | **WS-C** | `corpus/Kernel-Concurrency`, `Kernel-Shared`, `Kernel-Transfer`, `Kernel-Exceptions` (`cause`, `tagIdentity`), `SUnit` (`TestRunner` over tasks), `Kernel-Collections` (`Generator`), `Examples-ProgrammingModel`, `System` (`RuntimeDiagnostics`), class comments, `corpus/PRIMITIVES.md`, `docs/use/compatibility-plan.md` | slices 0–1 | the classes of H with their comments; the five examples |
| 2 | **WS-D** | the harness classes `System` (`Checkpoint`, `ScheduleScript`, `RuntimeFaultInjection`) and `SUnit` (`TestCase >> runSchedule:during:`); `corpus/Conformance-Concurrency`, `Conformance-Transfer`, `Conformance-Closures`, `Conformance-SafeCallables` (4 new rows), `Conformance-Schemas`, `Conformance-Exhaustion`; `mt-conformance` (`FaultGovernor` adapter with the operation filter, `ScheduleProgress::arrive`, the Rust-harness rows, the `ResultsFile` adapter); `tools/` (`conformance_results.py --require-mode`, `--require-soak`; `stage2_plan.py` kept in step with I) | slices 0–1, the corpus classes of WS-C as they land | every stage-2 row planned, then passing in reference mode; the stage-2 gate of `docs/maintain/conformance.md` |
| 2 | **WS-E** | `corpus/Web-Server`, `Web-Tools`, `web/` (`<mt-processes>`), `mt-net`, `manytalk serve`, `docs/use/web-tools.md`, SECURITY notes | slices 0–1, `SharedQueue` and `SharedDictionary` from WS-C | one task per connection, `diag.processes`, `transcriptTake` |
| 3 | **WS-A2** | `mt-heap` (A.2 list), `mt-sched` (workers, deques, attention word, handshake), `mt-interp` (`Step::Attention`, per-worker interpreter), `manytalk` (`--workers`) | slices 1–2 green in reference mode | the parallel executor; the 1000-seed soak; the 16-core future scaling measurement |

Order: slice 0 is a day of mechanical additions and lands first (it is what makes the streams
independent). WS-A and WS-F run in parallel against the signatures above; WS-F compiles against
a stub `Scheduler`/`Ledger` until WS-A's land. WS-C, WS-D and WS-E start as soon as slice 0
exists (class comments, test skeletons with `<conforms:>` pragmas, the server's accept-and-spawn
restructuring behind `HttpServer` flags) and finish against the real primitives. WS-A2 starts
after `manytalk test --reference` is green on every stage-2 row. Documentation is part of every
slice (`README.md` status, `CHANGELOG.md`, `docs/maintain/roadmap.md`, `docs/understand/architecture.md`, rustdoc,
class comments); the integrator applies the ADR amendments of this record when slice 0 lands.

**Order inside the slices** (harness requirement 8): WS-F's first deliverable is
`SharedStorage` (`sharedStorageCreate`, `sharedAt`, `sharedAtPut`, `sharedReadOnly`), because
it is the observation channel of every multi-process test and the fixture of eight rows; then
`childCreate`/`Future`/`awaitOutcome`, then endpoints, then the encoder. WS-A's first
deliverable is the executor with `Checkpoint reach:`/`await:` and the script primitives, so
that WS-D can write interleaving tests against two `Processor yield`ing processes before any
facility exists.

**Stage-2 rows per stream.** This list is authoritative and supersedes the provisional lists of
`docs/maintain/conformance.md` "Stage 2 plan" (which predate this record). The test of a row is written
by WS-D (or WS-C for the E rows and R-33.5-01); the stream named first is the one whose code
makes it pass, the others are consumed interfaces. Where this record differs from the plan: the
plan made WS-A primary for shared storage, boundary validation, the barrier verdicts of
discarded units and the encoder's boundary-relative validation; here those live in
`mt-authority::shared`, `mt-authority::boundary` and `mt-facilities::failure`, which are WS-F's
(F-34.3-017, F-34.3-033, F-34.3-041, F-34.3-147, F-34.3-186, C-6-003 move to WS-F; the encoder
is WS-F's, not WS-G's, until M5 reuses it). F-34.3-013 stays WS-A's with WS-F adding the
`#regionCreateBeforeAcceptance` checkpoint to the existing `regionCreate`.

- WS-A (10): F-34.3-013, F-34.3-106, F-34.3-108, F-34.3-109 (cancellation at managed waits,
  observer independence), C-6-001, C-6-002 (termination), C-6-004 (automatic abandonment, a
  ledger assertion), X-27.6.10-01, X-27.6.10-02 (ledger admission and post-acceptance failure),
  F-34.3-027 (fault hook in publication, with WS-F).
- WS-F (38): F-34.3-006, F-34.3-011, F-34.3-017, F-34.3-026, F-34.3-028 to F-34.3-033
  (transfer, escrow, claim, abandonment, races, discard), F-34.3-034 to F-34.3-038, F-34.3-041,
  F-34.3-042 (boundary invocation and validation), F-34.3-107, F-34.3-110, F-34.3-112 (outcome
  observation), F-34.3-131 to F-34.3-133 (handles), F-34.3-143, F-34.3-146, F-34.3-147,
  F-34.3-157 (safe callables at boundaries), F-34.3-173 to F-34.3-179, F-34.3-182, F-34.3-183,
  F-34.3-185, F-34.3-186, F-34.3-188 (encoder), C-6-003, C-6-010, C-6-015, C-6-016.
- WS-C (6 primary, plus the corpus side of every row above): E-33.6-05, E-33.6-09, E-33.6-11,
  E-33.6-21, E-33.6-22, R-33.5-01; the fixture exception classes of `Conformance-Schemas`, the
  `Exception cause` protocol, `boundaryAssessmentFor:mode:`, `TransferResult build:`.
- WS-D: every row has a `<conforms:>` test or a `// conforms:` Rust test; the 11 interleaving
  rows (F-34.3-011, -013, -028, -031, -032, -106, -108, -109, C-6-002, C-6-015, C-6-016) use
  `runSchedule:during:` with one method per order; the 3 fault-injection rows run under
  `--features fault-injection`; the 3 `rust-harness` rows (F-34.3-030, F-34.3-033, C-6-004) are
  `mt-conformance` tests reported through the **`cargo test` adapter** (harness requirement 13):
  the tests write the version-1 results schema themselves through a `ResultsFile` guard
  (`MT_RESULTS=<path>`; one entry `mt-conformance::<module>::<test>` per `// conforms:` test),
  and the matrix lists those names by hand, so `conformance_results.py` ingests Rust and corpus
  results alike.
- WS-E: no matrix row; the exit criterion is `tools/browser_check.py` with two tabs evaluating
  concurrently and the processes tool showing both tasks.

**Rows the plan found ambiguous — decisions:** F-34.3-030 (claim racing with abandonment): the
race is not constructible inside one process domain in M2 and this record does **not** add
endpoint transfer (§4.18.1 "not required"; it would need principal replacement, retained aliases
and termination races the spec reserves for an extension) — the Rust harness races `claim` and
`abandon` through the ledger API from two workers over seeds, the SUnit companion asserts the
two sequential orders, and the in-image race arrives with actor turns in M3. F-34.3-033 and
C-6-004: Rust-level assertions as the plan says, with `ledgerCounts` giving C-6-004 an in-image
companion. C-6-001: a global may **not** hold a process-owned reference (E.3), so the alias leg
waits for borrows (M4). C-6-015/016: abandonment and unit dissolution are the revocations a
holder can observe in M2 — accepted. F-34.3-146: owned and owner-bound legs now, borrowed (M4)
and actor (M3) legs later. F-34.3-183 and F-34.3-186: F.2. R-33.5-01: the transaction leg in M5.

## Consequences

- One wait mechanism (`Park` → `Resend` → re-execute) serves futures, claims, services, timers,
  checkpoints and, in M3/M4, mailboxes and leases; cancellation at park falls out of the
  existing safepoint. Every blocking primitive is rewritten as submit/park/take; a primitive
  that blocks the worker is a bug (ADR-003).
- Interleaving tests are ordinary SUnit methods over `ScheduleScript`s that both executors
  honour; the reference executor explores unscripted multi-process tests across seeds and turns
  a hang into a `deadlock:` report; every failure replays from its seed.
- Facility records die at settlement; handles carry their outcome. Settlement writes slots,
  drains vectors and never allocates; the no-allocation reporting path is a SmallInteger.
- Shared storage is runtime-protected and region-less; the versioned-cell layout and the
  `GVC` word exist from the first `SharedStorage`, so M5 changes the protocol's transactional
  branches, not the layout. Region-0 writes are boundary validated: the corpus must initialise
  class-side state at boot or in shared storage, which is ADR-009's rule made enforceable.
- The reference executor is deterministic per seed and is M2's product; the parallel executor
  reuses every API with `&self` signatures that were thread-safe on paper from slice 1.
- The image layout version becomes 2 (new well-known classes and runtime layouts); images are
  rebuilt by `manytalk build` as part of the slice-0 landing.
- `SharedDictionary` is single-writer and `Generator` carries values only until M5 and M3 lift
  the restrictions; both are stated in class comments and compatibility-plan rows.
- Costs accepted: a `Resend` frame per wait (one frame push/pop), a boundary walk per shared
  write and per child creation (bounded DFS; results are not cached in M2), two words per shared
  cell, one SeqCst CAS and two SeqCst stores per shared write.

## Evidence

`spikes/multi-worker-heap/RESULTS.md` (2026-10-17; Apple Silicon, 12 P + 4 E cores), headline
numbers:

- **Quiescence handshake** across 16 spinning workers: request → all parked 1.4 µs median, → all
  resumed 4.0 µs median (0.2 / 0.5 µs at 4 workers, 1.0 / 2.8 µs at 8–12); p99 equals the median
  up to 12 workers and is 45 / 66 µs at 16 (max 8.8 / 9.3 ms) — the tail is the OS preempting one
  of 16 busy threads, not the protocol. Parking instead of spinning for the handshake costs 98–136
  µs median and 3.5–6.3 ms p99 at 15–16 workers.
- **Attention poll** at sends and backward branches: unmeasurable (−0.03…+0.08 ns per poll in a
  loop running 1.19 G steps/s).
- **Allocation**: TLAB bump 6.7 ns per allocation, flat from 1 to 16 workers (1.70 G objects/s
  aggregate); a shared `fetch_add` bump pointer 1 137 ns at 16 workers (170× slower), a mutex 322
  ns.
- **Stop-the-world collection** under 16 allocating workers: 80 MB / 2.0 M live objects copied in
  65 ms median (1.23 GB/s, 32 ns per object), request → all parked 4.9 µs median; 304 full graph
  verifications over 36 M objects with zero mismatches.
- **Work stealing**, 100 k tasks spawned from one worker: 12.2–13.5× on 16 threads for 10 µs tasks
  (85–95 % of the ≈ 14× this SoC allows); 4.1× at 16 for 1 µs tasks (peak 5.8–6.4× at 8), a
  single hot deque with one-task steals saturating.

Adjustments to A.2 these numbers imply (applied above where they change a sentence):

- default pool size **cores − 1**, keeping the OS and `mt-net`'s blocking-service pool off the
  worker cores (ADR-003 amendment);
- workers **spin at safepoints** and never park for the handshake; a leader that predicts a long
  pause may announce it and let workers park;
- the per-slot **`RUNNING | PARKED | IDLE | HELD` state is the acknowledgement** instead of a
  counter (the leader CASes `IDLE → HELD`); step 6 above;
- **primitives bound the work between polls** to about 10 µs or are flat continuations that return
  to the loop (ADR-003): a non-polling stretch stretches everyone's handshake (measured: 322 µs
  and 3.8 ms medians); bulk copies and hashing poll in chunks;
- **no per-allocation shared counter anywhere**, statistics and fault counting included
  (governor counting is test-only; G);
- **parallel copying by the parked workers** is the next lever after slice 2 (the pause is the
  copy, not the handshake; 15 workers idle during 65 ms);
- **batch stealing** (half the victim's queue) and **bulk spawn** into the stealers' deques or the
  injector before promising scaling for ~1 µs futures; the M2 exit criterion states the task
  granularity (≥ 10 µs, or ≥ 1 µs with batch stealing; restated at M2's close, see "The
  administrator's decisions at M2's close");
- the A.2 step list stays; step 3 becomes `WorkerHeap { Arc<Heap>, slot, state, tlab }` replacing
  `&mut Heap`/`Allocator<'h>`, and step 6 adopts the per-slot state protocol.

**Slice 2 measurements (WS-A2, 2026-10-17).** Apple M4 Max (12 performance and 4 efficiency
cores, the spike's machine), `manytalk` release build; each figure gives its load average.

- **The soak.** `manytalk test --parallel --seeds 1..1000` over the selection of
  `docs/maintain/conformance.md`: 168 test methods, 168 000 runs on 15 workers, in 524 s of wall clock;
  351 MB peak resident. Load average was 2.9 at the start and 7.7 at the end, while two other
  agents built on the machine.
- **Fault injection.** The 7 fault-injection tests over 1000 seeds took 12.7 s.
- **The whole suite.** It runs in 76.4 s under the parallel executor and 74.1 s under the
  reference executor, with the same counts (504 tests, 497 passing, 7 skipped).
- **The futures demo** (§34.4 "explicit scheduling overhead"), run on a quiet machine (load
  average 1.9 at the start, 2.2 at the end):

      manytalk run --parallel --workers N --eval '...'

  The evaluated program spawns K independent futures, each a CPU-bound loop of L iterations,
  in batches of B, and sums their values. It compares that with the same K loops run inline,
  timed inside the image with `SystemClock monotonicMillis`. One loop iteration costs about
  0.2 µs, so L = 50, 500 and 5000 give bodies of about 10 µs, 100 µs and 1 ms. Medians of
  three runs; the speed-up is inline time over futures time:

  | Body | Futures | Executor | Inline ms | Futures ms | Speed-up |
  |---|---|---|---|---|---|
  | 10 µs | 100 000 (batches of 10 000) | reference | 1048 | 1422 | 0.74× |
  | 10 µs | | parallel, 1 worker | 1070 | 1391 | 0.77× |
  | 10 µs | | 2 workers | 1053 | 770 | 1.37× |
  | 10 µs | | 4 workers | 1056 | 446 | 2.37× |
  | 10 µs | | 8 workers | 1064 | 1862 | 0.57× |
  | 10 µs | | 15 workers | 1063 | 4013 | 0.26× |
  | 100 µs | 10 000 | reference | 1028 | 1077 | 0.95× |
  | 100 µs | | parallel, 1 worker | 1031 | 1068 | 0.97× |
  | 100 µs | | 2 workers | 1043 | 546 | 1.91× |
  | 100 µs | | 4 workers | 1033 | 281 | 3.68× |
  | 100 µs | | 8 workers | 1034 | 174 | 5.94× |
  | 100 µs | | 15 workers | 1027 | 143 | 7.18× |
  | 1 ms | 1000 | reference | 1020 | 1050 | 0.97× |
  | 1 ms | | parallel, 1 worker | 1028 | 1041 | 0.99× |
  | 1 ms | | 2 workers | 1033 | 527 | 1.96× |
  | 1 ms | | 4 workers | 1028 | 265 | 3.88× |
  | 1 ms | | 8 workers | 1029 | 147 | 7.00× |
  | 1 ms | | 15 workers | 1036 | 97 | 10.68× |

  - *Overhead.* The explicit scheduling overhead of an independent future — creation,
    settlement and one `value` — is 3.2 µs on one parallel worker and 3.7 µs in reference
    mode. The 10 µs row gives that figure: (1391 − 1070) ms over 100 000 futures.
  - *Long and medium bodies.* Futures of 1 ms scale to 7.0× on 8 workers and 10.7× on 15.
    Futures of 100 µs reach 7.2× on 15 workers.
  - *Short bodies.* Futures of 10 µs peak at 2.4× on 4 workers and then collapse: 0.57× on 8
    and 0.26× on 15. One producer creates a future every 3.2 µs, and up to 14 thieves take one
    task at a time from its single mutex deque.
  - *What follows.* The batch stealing and bulk spawn that this Evidence named for short tasks
    are therefore what the exit criterion needs below about 100 µs. The criterion's "≥ 10 µs"
    granularity is not met by this slice.

**M2 exit measurements (WS-A3, 2026-10-18).** The same machine and the same futures demo as
slice 2 — `manytalk run [--parallel --workers N] --eval '...'`, medians of three runs, the
speed-up being the inline time over the futures time. *Before* is the slice-2 binary as merged
(c6fc730), *after* this change; both were measured in one session, one after the other. Each
figure gives the one-minute load average at its start and its end. macOS counts runnable
threads, the benchmark's own included: the slice-2 binary's 1 µs row on 15 workers drove it to
38 with wake storms. The evaluated program, with K, B and L set per row:

    | k := 100000  b := 10000  l := 50  t0  inline  t1  futures  var total  var fsum |
    t0 := SystemClock monotonicMillis.
    total := 0.
    1 to: k do: [:j | | var acc | acc := 0. 1 to: l do: [:i | acc := acc + (i * 2)].
        total := total + acc].
    inline := SystemClock monotonicMillis - t0.
    t1 := SystemClock monotonicMillis.
    fsum := 0.
    1 to: k by: b do: [:start | | batch |
        batch := (1 to: b) collect: [:j |
            [ | var acc | acc := 0. 1 to: l do: [:i | acc := acc + (i * 2)]. acc ] future ].
        batch do: [:f | fsum := fsum + f value]].
    futures := SystemClock monotonicMillis - t1.
    { inline. futures. total = fsum }

The rows are slice 2's: L = 50, 500 and 5000 give bodies of about 10 µs, 100 µs and 1 ms, with
K = 100 000, 10 000 and 1000 and B = 10 000, 10 000 and 1000. A 1 µs row is added: L = 5,
K = 200 000, B = 10 000 (a million futures exceed `run`'s step budget in reference mode).

| Body | Executor | Inline ms | Before: futures ms | speed-up | After: futures ms | speed-up | Load before | Load after |
|---|---|---|---|---|---|---|---|---|
| 10 µs | reference | 1041 | 1477 | 0.70× | 1460 | 0.71× | 4.1–3.9 | 4.5–4.0 |
|  | parallel, 1 worker | 1038 | 1426 | 0.74× | 1431 | 0.73× | 3.9–3.7 | 4.0–3.8 |
|  | 2 workers | 1045 | 792 | 1.31× | 769 | 1.36× | 3.7–3.7 | 3.8–3.6 |
|  | 4 workers | 1048 | 495 | 2.09× | 434 | 2.41× | 3.7–3.6 | 3.6–3.4 |
|  | 8 workers | 1044 | 1871 | 0.56× | 522 | 2.00× | 3.6–3.5 | 3.4–3.5 |
|  | 15 workers | 1037 | 4044 | 0.26× | 531 | 1.95× | 3.5–5.0 | 3.5–3.4 |
| 100 µs | reference | 1027 | 1078 | 0.95× | 1088 | 0.94× | 5.0–4.8 | 3.4–4.0 |
|  | parallel, 1 worker | 1022 | 1077 | 0.94× | 1082 | 0.94× | 4.8–4.8 | 4.0–6.0 |
|  | 2 workers | 1021 | 543 | 1.90× | 548 | 1.86× | 4.8–4.6 | 6.0–5.9 |
|  | 4 workers | 1030 | 281 | 3.66× | 279 | 3.69× | 4.6–4.8 | 5.9–5.9 |
|  | 8 workers | 1033 | 168 | 6.08× | 156 | 6.62× | 4.8–4.6 | 5.9–5.7 |
|  | 15 workers | 1035 | 177 | 5.85× | 101 | 10.25× | 4.6–4.6 | 5.7–5.4 |
| 1 ms | reference | 1046 | 1050 | 0.98× | 1040 | 1.01× | 4.6–4.4 | 5.4–5.0 |
|  | parallel, 1 worker | 1039 | 1051 | 1.00× | 1039 | 1.00× | 4.4–4.1 | 5.0–4.7 |
|  | 2 workers | 1046 | 527 | 1.99× | 526 | 1.99× | 4.1–4.2 | 4.7–4.5 |
|  | 4 workers | 1063 | 267 | 3.86× | 269 | 3.95× | 4.2–4.2 | 4.5–4.7 |
|  | 8 workers | 1046 | 144 | 7.39× | 138 | 7.58× | 4.2–4.3 | 4.7–4.9 |
|  | 15 workers | 1043 | 96 | 11.07× | 87 | 11.99× | 4.3–4.4 | 4.9–4.9 |
| 1 µs | reference | 273 | 1057 | 0.26× | 1044 | 0.26× | 4.4–4.4 | 4.9–4.6 |
|  | parallel, 1 worker | 269 | 1031 | 0.27× | 1021 | 0.26× | 4.4–4.3 | 4.6–4.3 |
|  | 2 workers | 268 | 2341 | 0.12× | 805 | 0.33× | 4.3–4.3 | 4.3–4.1 |
|  | 4 workers | 269 | 3500 | 0.08× | 825 | 0.33× | 4.3–4.6 | 4.1–4.1 |
|  | 8 workers | 273 | 4775 | 0.06× | 894 | 0.31× | 4.6–5.9 | 4.1–4.4 |
|  | 15 workers | 272 | 8955 | 0.03× | 879 | 0.31× | 5.9–38.4 | 4.4–4.1 |

*Parallel creation.* The same bodies, created by 20 producer futures instead of by the
top-level process: each producer makes K / 20 children in batches of 500 and sums them, and the
top-level process sums the producers (K = 100 000; the inline loop as above):

    producers := (1 to: p) collect: [:q | [ | var sum | sum := 0.
        1 to: k // p by: 500 do: [:start | | batch |
            batch := (1 to: 500) collect: [:j |
                [ | var acc | acc := 0. 1 to: l do: [:i | acc := acc + (i * 2)]. acc ] future ].
            batch do: [:f | sum := sum + f value]].
        sum ] future ].
    fsum := 0.
    producers do: [:f | fsum := fsum + f value].

| Body | Executor | Inline ms | Before: futures ms | speed-up | After: futures ms | speed-up | Load before | Load after |
|---|---|---|---|---|---|---|---|---|
| 10 µs | reference | 1054 | 1505 | 0.69× | 1494 | 0.71× | 4.9–4.5 | 5.0–4.8 |
|  | parallel, 1 worker | 1040 | 1473 | 0.71× | 1472 | 0.71× | 4.5–4.3 | 4.8–5.0 |
|  | 2 workers | 1046 | 768 | 1.36× | 762 | 1.37× | 4.3–4.7 | 5.0–5.0 |
|  | 4 workers | 1051 | 422 | 2.49× | 401 | 2.62× | 4.7–4.5 | 5.0–5.3 |
|  | 8 workers | 1051 | 419 | 2.49× | 240 | 4.38× | 4.5–4.6 | 5.3–5.2 |
|  | 15 workers | 1047 | 634 | 1.63× | 172 | 6.09× | 4.6–4.3 | 5.2–5.1 |
| 1 µs | reference | 136 | 552 | 0.24× | 547 | 0.25× | 4.3–4.1 | 5.1–5.1 |
|  | parallel, 1 worker | 135 | 532 | 0.25× | 533 | 0.25× | 4.1–4.1 | 5.1–5.1 |
|  | 2 workers | 136 | 320 | 0.42× | 300 | 0.45× | 4.1–4.1 | 5.1–5.1 |
|  | 4 workers | 135 | 255 | 0.53× | 168 | 0.80× | 4.1–4.1 | 5.1–5.1 |
|  | 8 workers | 137 | 434 | 0.31× | 124 | 1.10× | 4.1–3.9 | 5.1–5.1 |
|  | 15 workers | 136 | 655 | 0.21× | 119 | 1.14× | 3.9–3.9 | 5.1–5.1 |

- *Long and medium bodies.* Futures of 1 ms reach 12.0× on 15 workers (11.1× before), close to
  the roughly 14× this machine allows (the spike's measure, four of its 16 cores being
  efficiency cores). Futures of 100 µs reach 10.3× on 15 workers (5.9× before, where 8 workers
  were faster than 15).
- *Short bodies from one producer.* Futures of 10 µs no longer collapse: 2.4× on 4 workers and
  2.0× on 8 and on 15 (before: 2.1×, 0.56× and 0.26×). Futures of 1 µs stay at 0.31–0.33× from 2
  to 15 workers (before: 0.12× falling to 0.03×). **The goal — 10 µs futures scaling with the
  worker count, 1 µs futures scaling with batch stealing — is not met for this program.** The
  limit is its one producer, which creates, awaits and sums every future itself. On 15 workers
  its loop takes 5.3 µs per future (531 ms for 100 000). Creating a trivial future alone costs
  it 3.1–3.3 µs on one worker and 3.5–3.9 µs on 15 (100 000 `[ j ] future` in batches of 10 000,
  the creation loop timed alone). A 10 µs body therefore keeps about two other workers busy
  whatever their number, and a 1 µs body less than one.
- *Short bodies from 20 producers.* With creation spread over the workers the executor scales:
  10 µs futures reach 6.1× on 15 workers (1.6× before) and 1 µs futures 1.1× (0.21× before).
  What bounds them is the cost of a future itself, not the scheduler. On one worker a future
  costs 3.9 µs of overhead beside its body — creation, the child's start and settlement, `value`
  — as before this change, since the changes removed contention, not single-thread cost. Beside
  a 1 µs body that leaves at most about a quarter of the workers' time for bodies. On 15 workers
  the same work also takes more CPU time: the parallel-creation futures of 10 µs take 1.46 s of
  CPU time on one worker and 2.3–2.4 s on 15 (`/usr/bin/time`, the futures part alone), a factor
  of 1.6, which the profile below locates.
- *Where the time goes on 15 workers* (macOS `sample`, the parallel-creation program with a
  million bodies of 10 µs): of 8130 samples over the 15 workers, the dispatch loop takes 78 %
  (child creation 13 %, settlement 6 %); workers parked at the safepoints of collections 7 %;
  the ledger's child-shard locks 3 %; the authority tables' lock — written by every child's
  region creation, read by boundary validation — 2 %; the deque and injection-queue locks about
  1 %; sleeping idle workers 2 %.
- *The soak and the suite.* The 1000-seed soak of `docs/maintain/conformance.md` — 182 test methods over
  1000 seeds on 15 workers — passes in 533 s with a peak resident size of 333 MB (load average
  3.9 at the start, 5.5 at the end; slice 2: 351 MB). A first version of the threshold rule let
  the same soak reach 4.1 GB (notes, "Heap"). The whole suite takes 83 s under the reference
  executor and 82 s under the parallel executor on 15 workers, with the same counts: 545 tests,
  538 passing, 7 skipped.

From M0: the versioned-cell budget of ADR-006 (shared read ≤ 1 ns, write without tick ≤ 2 ns
in-cluster) and the barrier budget of ADR-002 (2.2–2.4 % in dispatch-bound code) are the
numbers E.2 and E.3 must stay within.

## Amendments to earlier ADRs (for the integrator, same change as slice 0)

- **ADR-002.** Replace `SharedRef { region, mode }` by the heap `shared_reference { STORAGE,
  MODE }` and make shared storage a runtime-protected object without a region (E.1); restate
  dispatch rule 3 as E.3 (reads proceed; writes boundary validated; the `shared*` primitives are
  the barrier of shared-storage cells); answer the open question "layout of the shared-region
  state word" with `shared_storage_object.STATE`; note that `Endpoint`/`TransferUnit` typed
  stubs become ledger records and `transfer_unit` descriptors; add `Domain::Escrow` and
  `Domain::Discarded` verdicts in `check`; `Quiescer::quiesce` is implemented by `mt_sched::Scheduler`.
- **ADR-003.** `Step` gains `Parked`; `Interpreter::park/unpark/parked` move to
  `mt_sched::ProcessSlot`; `wait_edge: Option<WaitReason>` as B.1; cancellation "delivered at
  `park()`" is delivered at the safepoint of the reissued send on wake (equivalent, B.4);
  `ChildRecord` and `EndpointRecord` fields as C.3, records freed at settlement, outcomes
  copied into the handles; band weights default `[1, 4, 16]`; `Process` objects of children are
  created eagerly at acceptance in both modes (open question closed); the scheduler starts with
  a mutex `WorkDeque` and adopts Chase–Lev only with an ADR-007 amendment; the quantum and the
  seeded choices define reference mode.
- **ADR-005.** `RUNTIME_LAYOUT_VERSION` 2: the well-known classes and runtime layouts of C.1–C.2,
  `process_object.BAND` and `exception_object.CAUSE` (F.2; the lowering validator treats `cause`
  as a runtime-handled field that schemas do not declare).
- **ADR-006.** Hook 1: shared-storage cells are reached through their primitives (E.1–E.2),
  region-0 ordinary slots are single-word atomic with validated writes (E.3), `GVC` is a static
  from M2; hook 7: the encoder lives in `mt-facilities::failure` (F.1); hook 12: the semantics of
  `Checkpoint reach:` are A.1; the reference TM's "global mutex" is an M5a device, not used by M2.
- **ADR-007.** No change in M2 (the deque is a mutex); the Chase–Lev deque, if adopted, needs the
  `unsafe` amendment for `mt-sched::deque`.
- **ADR-008.** M2 process model as H.5: accept-and-spawn, the socket handle crosses as a
  SmallInteger, the session is built inside its task, transcript fan-out through
  `transcriptTake` and per-session `SharedQueue`s; `diag.processes` and `lifecycle.self`; the
  Transcript actor of M3 replaces the device round trip.
- **ADR-009.** M2 row: "`SharedStorage`-backed `SharedDictionary` for the web session table
  (single writer) and `SharedQueue` for transcript fan-out" instead of a listener registry in
  shared storage; P1 gains the enforcement note of E.3.
- **ADR-010.** Open question closed: `Generator` as H.7.
- **`mt-conformance`.** `AllocationClass` is `mt_core::AllocationClass`; `InjectionPoint` moves
  to `mt-core` beside the new `FaultOperation`; `Governor` implements `mt_ledger::FaultGovernor`
  with the operation filter; `ScheduleProgress` gains `arrive` (arrival recorded, hold decided
  separately) beside `reach`, and `is_complete`/`remaining` count arrivals (A.1).
- **`docs/maintain/conformance.md` "Stage 2 plan".** Its 13 harness requirements are answered in A.1
  (1, 2, 5, 6, 7), C.4/C.5 (3), C.2/C.4 `transferReceiverCreate`/`childCreate` (4), I (8, 13), G
  (9, 10), F.2 (11), E.3 (12); its per-stream lists are superseded by I; its example `recipient
  control cancel` reads `recipient cancel` because `Task execute:` answers the control handle
  (§8.11.3).

## Implementation notes (slice 1, WS-A, 2026-10-17)

Slice 1 landed the reference executor, the ledger records, the wait protocol and the harness
primitives against the signatures above. Where the code departs from the record, the departure
and its reason:

**Layering.**

- `Executor` lives in `mt_interp::executor`, not in `mt-sched`: it steps the `Interpreter`,
  which is above the scheduler in the layer list. `Scheduler`, `ProcessSlot`, the checkpoint
  state and the deadlock report are `mt-sched`'s as written; `Executor::run_until(pid, budget,
  deadline)` is the loop of A.1 plus the host's view (`Run::Done | Terminated | Error | Deadlock |
  Looped | Timeout | Missing`).
- `ScheduleScript`, `ValidatedScript` and `ScheduleProgress` moved from `mt-conformance` to
  `mt_sched::schedule` (the scheduler installs them runtime-wide; `mt-conformance` depends on
  `mt-sched`, not the reverse) and are re-exported under the old path. `ScheduleProgress<'a>`
  holds its script in a `Cow`, so an installed progress owns it (`ValidatedScript::into_progress`).
  `Xorshift64Star` moved to `mt_core::rng` (re-exported by `mt-conformance`), `CountingGovernor`
  to `mt-ledger` (re-exported by `mt-conformance`, which keeps its allocator-level `Governor`
  impl), both because the scheduler and the `faultInject` primitive need them below the
  conformance crate.
- `Quiescer::quiesce` takes `&self`: the scheduler is shared behind an `Arc`.
- `mt-ledger` depends on `mt-core` alone. `settle_child(idx, outcome, publish, wake)` therefore
  takes two closures (the executor writes the handle's slots and calls `Scheduler::wake_all`)
  instead of `&Heap` and `&Scheduler`; `request_cancel(idx)` answers `Requested(pid)` for the
  caller to wake; `abandon_endpoints_of(pid)` takes no `AuthorityTables` (the managed discard of a
  `Ready` unit is WS-F2's, the state flip is here); `EndpointRecord.recipient` is a local
  `Recipient { Process(Pid), Actor(ActorId) }` and `unit`/`region` are raw `u32` ids.
- The slabs sit behind a `Mutex` each (`child(idx)` answers a plain copy, `ChildInfo`;
  `with_child`/`with_child_mut` run a closure under the lock). Settlement therefore takes a lock
  rather than "atomics only"; a lock allocates nothing and slice 2 may refine the record fields
  into atomics behind the same API. `OutcomeSlot` keeps the write-once `kind` atomic.
- The `NoAllocZone` flag is `mt_core::no_alloc` (safe, thread-local); the debug
  `#[global_allocator]` that panics on an allocation inside a zone is `mt_heap::guard`, because
  `GlobalAlloc` needs `unsafe` and ADR-007 confines it to `mt-heap`. `Interpreter::alloc` and
  `Allocator::alloc` assert the same in debug builds. The run queues reserve one slot per live
  process at `spawn`, so the wakes inside settlement never grow a queue.

**Scheduler semantics.**

- A role (rule 1) is the arriving process's name (`Process name:`); a checkpoint bound to a role
  is *unconstrained* for every other process (it passes without consuming the name), so the same
  code in several processes needs no renaming. `thread:sequence:` declares a role's program order
  as edges (rule 2). The role of a runtime-internal checkpoint reached from inside a primitive is
  the same process name.
- The quantum is drawn from the seed only while another process is runnable; with one runnable
  process the largest quantum (`DEFAULT_QUANTUM`, 1024 steps) is used without touching the RNG
  (rule 4). The band is drawn only when several bands have work. Simultaneous wakes are shuffled
  in place (`WaitList::as_mut_slice`). The checkpoint trace records *passes* (the order processes
  proceed past names), which is the oracle a test compares; `ScheduleProgress` records arrivals.
- `requeue(pid, process)` takes the process back (the `ProcessSlot::put` of the loop is folded
  in); `terminal(pid, Some(process))` keeps the settled process in its slot for the host that
  created it (`take_terminal`, then `Interpreter::start_send` and `Executor::readmit` under the
  same pid: this is how `manytalk run` prints a result inside its process).
- A service completion that arrives between the primitive's `submit` and its
  `register_service` is remembered by the scheduler (`ServiceTable.early`) and wakes the process
  when the registration comes, so no completion is lost; a wake of a `Running` process sets
  `wake_pending` as written.
- The virtual clock of reference mode starts at 0 and advances only when nothing is runnable and
  no service is pending (since WS-K3 the clock of `manytalk test` and the boot phase only:
  `manytalk run` and `manytalk serve` sleep on the monotonic clock, "Fix notes (WS-K3, M4)");
  `clockSleepMillis` is `WaitReason::Sleep` in the interpreter
  (`primitives::system::clock_sleep`), not a host service; `netAccept`, `netRead`, `netWrite` and
  `fileRead` are submitted; a host without `submit` and a process outside the scheduler fall back
  to the synchronous `net_operation`. `Mode::Parallel` is accepted and treated as reference mode
  with the real clock until slice 2.
- In reference mode `--timeout` is opt-in: a parked test is a structural deadlock and a runaway
  test exhausts the step budget (`WebSocketFrameTest>>testSixtyFourBitLength` alone needs a
  minute); the parallel executor defaults to 10 s as written.
- `scheduleStatus` answers `{ isComplete. remaining. trace }` (the third element is the pass
  trace; `RuntimeDiagnostics checkpointTrace` exposes it). `scheduleInstall` clears the trace;
  `manytalk test` clears it before every test and uninstalls a script a test left behind.

**Interpreter and primitives.**

- `childCreate` is the skeleton of C.4 with three stand-ins, each isolated for WS-F: the
  boundary engine is `primitives::concurrency::boundary_stand_in` (immediates, values, read-only
  and shared-region objects, protocol objects and classes pass; everything else is rejected); the
  plan and the one-shot template come from the existing `blocks::safe_callable_create` (called,
  not moved), so a block containing a lexical `^` cannot be spawned yet (`InvalidCapture`;
  `capture::build_template(reject_nlr = false)` lifts this); a failed child's `OUTCOME` is the
  failing exception's class object (no allocation at settlement) or a SmallInteger
  `MinimalFailure` for a fatal error, and `futureValue` signals `IndependentFailure` whose
  `failureDescription` is that stand-in (the encoder replaces it). The primitive signals
  `BoundaryViolation`, `InvalidCapture`, `ResourceExhausted` and `TransactionEffectError`
  itself (with messages) rather than failing into the body.
- The after-acceptance checkpoint `#childAccepted` is reached from the corpus façade
  (`BlockClosure >> futureSnapshotting:`, `Task class >> execute:snapshotting:`), one send after
  the primitive, so a hold there can never re-execute the acceptance (rule 5). `futureValue`
  reaches `#awaitOutcomeParked` before parking, as written.
- `taskObservation` and `taskCancel` are implemented here (the minimum that makes cancellation at
  a park testable end to end); if WS-F's table defines them too, the registry keeps the first
  definition and the integrator drops one. `IndependentFailure >> failureDescription` was added
  as the one accessor the stand-in needs.
- Every scheduled process has a `ChildRecord` and a `Future` handle, the CLI's root processes
  included (G); root admission does not consult the fault hook (a host process is not an
  application obligation). A child's `hash` is 0 at acceptance (its `Process` object is
  allocated after acceptance, Companion §2.2's identity-at-acceptance is the pid).
- `faultInject` installs the governor under a `NativeKind::FaultScope` frame whose
  `RuntimeCleanup` hook calls `mt_ledger::clear_governor`; `mt-interp` (and `manytalk`) gained
  the cargo feature `fault-injection` forwarding to `mt-ledger`'s.
- `exceptionResume` on a member of `Interpreter::non_resumable` signals
  `ProtectedSemanticsError` from the primitive; nothing populates the list before WS-F's
  reconstruction.
- `Interpreter::park/unpark/parked` stay as the rooting facility for a process a host steps
  itself outside the scheduler (the hand-built interpreter tests); scheduled processes live in
  the scheduler's slots as written.
- `PrimitiveRegistry::with(&[...])` resolves `<primitive:>` names at method-cache fill; the
  interpreter's table is the first registry and `manytalk::session::primitive_registry()`
  assembles it (and `BootOptions::primitive_effects` reads it).
- The results schema: single-seed runs record `run.seed` and `seed` on every entry; `--seeds`
  runs record `run.seeds` and `seeds_run`/`failed_seeds` (at most ten); `orders` is present on
  every entry (empty for unscripted tests); `checkpoints` on failing entries. `run.schedules` is
  `true`. `conformance_results.py --require-mode` is in; `--require-soak` waits for slice 2.
## Implementation notes (round 1, WS-F, 2026-10-17)

The scheduler-independent half of row "1 | WS-F" of section I landed as `mt_authority::boundary`
(D.2), `mt_authority::shared` (E.2), `mt_interp::capture` (D.1), the shared branch of the barrier
(E.3) and the `mt-facilities` crate with `PRIMITIVES` (`sharedStorageCreate`, `sharedAt`,
`sharedAtPut`, `sharedReadOnly`, `sharedSize`, `sharedMode`, `sharedControlReference`,
`transferUnitDefine`, `transferUnitUnseal`, `boundaryAssess`, `failureEncode`,
`failureReconstruct`) and `mt_facilities::failure::{Limits, Encoded, MinimalFailure, encode,
reconstruct}` (F). The corpus gained the `Kernel-Shared` protocol, `TransferUnit define:`/`unseal`,
`FailureDescription` accessors with `of:` and `reconstruct`, `IndependentFailure on:`,
`Object >> boundaryAssessmentFor:mode:`, and the packages `Conformance-Transfer`,
`Conformance-Closures` and `Conformance-Schemas`. Deviations and decisions:

- **Stand-in dispatch instead of `PrimitiveRegistry`** (C.4). `mt-facilities` sits above
  `mt-interp`, so its implementations cannot appear in the static table; every facility
  primitive has a row in `mt_interp::primitives::PRIMITIVES` whose implementation is
  `primitives::facilities::forward`, which dispatches by name to the table `mt_facilities::install`
  hands over at start-up (`manytalk`'s `main`, the kernel-image tests). The registry of B.2
  replaces this: delete the `forward` rows and `primitives/facilities.rs`, register
  `mt_facilities::PRIMITIVES` directly. Row names, effects and the `PrimCall` contract are
  unchanged. The `mt-interp` kernel-image tests therefore dev-depend on `mt-facilities` (a
  dev-dependency cycle cargo permits).
- **`Recipient::Assessment { by: Pid }`** carries the assessing process, so the engine can answer
  `ProcessOwned` for the caller's own objects (`#inadmissible`) and `Indeterminate`
  (`#requiresValidation`) only for another process's; in `Mode::Transfer` an owned object of the
  caller is also `Indeterminate`, because whether it moves with the unit is decided at
  publication. `Violation` gained `Runtime(ClassIndex)` for runtime-protected objects whose class
  the table does not list (method dictionaries, the storage object of a `SharedStorage`): they
  never cross. Class objects are recognised structurally (an instance of a metaclass) and pass;
  `Process` objects pass whatever their tag; `BlockClosure`, `Context`, `TransferResult`,
  `OwnedRegion` and the owner-bound capabilities are judged by class before the tag rules.
  `BoundaryKinds` lives in `AuthorityTables` (`set_boundary_kinds`/`boundary_kinds`), built by
  `Interpreter::with_services` from the well-known classes plus the global `RegionControl`.
- **`AccessFault::Boundary(Violation)`** carries the violation so `raise_fault` can give
  `BoundaryViolation` a specific message text. The shared branch runs in `write_slot` (after
  `dispatch`), in the class-side-slot override of `storeReceiverVariable` and in `globalAtPut`
  (`mt_authority::shared_store_check`); `tables.check` is unchanged (`Domain::Shared => Ok`).
  Corpus fallout fixed to ADR-009 P1: `ConformanceDynamicContext` builds its `DynamicBinding` in a
  class-side `initialize` (boot), `TranscriptStream >> addListener:` signals `BoundaryViolation`
  for anything not admissible for repeated sharing (a `SafeCallable` is), and
  `ToolSession >> subscribeTranscript` tolerates the rejection until WS-E's `transcriptTake`
  fan-out (its test asserts no pushed output meanwhile). The hand-built interpreter tests
  allocate script receivers in the running process's region (they were shared) and assert the
  new rule where they used to pass a block or a `RegionControl` through a global.
- **`shared::write_cell` takes `&mut Heap`** in slice 1 (`Heap::set_slot` needs it); the CAS is a
  load-compare-store of one word until A.2 step 2 gives the heap `compare_exchange_slot`. The
  two-thread stress test waits for that step: a `Heap` cannot be written through `Arc` today.
  `TxLocked` and `Granted` cells refuse writers with `CellError::Locked`; a reader spins a bounded
  number of times on `TxLocked` (never observed in M2). `sharedMode` is an extra primitive (not in
  C.4) so the corpus can answer `isReadOnly` without a second runtime slot. The
  `#sharedWriteBeforeAcceptance` checkpoint of A.1 is added by WS-A with the checkpoint primitive.
- **`capture::build_template`** answers `Result<Result<BuiltTemplate, TemplateError>, VmError>`:
  `TemplateError::NonLocalReturn` (with `reject_nlr`) or `TemplateError::Boundary(Violation)`,
  and `BuiltTemplate { template, names, receiver }` rather than the template alone — the names
  array is what `captureNames` and F-34.3-041 need. `resolve_plan` accepts `nil`, an Array of
  Symbols or a `CapturePlan` value (`borrowing:`/`allocating:` → `PlanError::Borrowing` /
  `Allocating` → `InvalidCapture`). Safe-callable construction validates with
  `Recipient::Repeated`; the engine is stricter than M1's tag check for a value embedding an
  owned identity reference (§6.8.4) and more permissive for protocol objects (a
  `SharedReference`, F-34.3-147); the nine M1 rows and the kernel tests stayed green.
- **Encoder.** `MinimalFailure` is defined in `mt_facilities::failure` until the ledger records
  land (`pub use mt_ledger::MinimalFailure` then); it packs into 56 bits. `nil` is admissible
  under every kind (an unset `messageText`). `#optional` and `#boundedSequence` take no inner
  kind in the header syntax, so an element is admissible when it satisfies any kind. A sequence
  longer than `sequence_len` is cut and marked `TRUNCATED` rather than rejected. Causes are
  encoded flat: `CAUSES` of the root holds one description per link up to the limit, each with
  an empty `CAUSES` (*but for the children's failures of such a link: amendment of 2026-12-31*); a cycle or
  an over-long chain sets `TRUNCATED` on the root. A truncated text
  is a fresh `String` of `AllocationClass::Application` (the only non-Reporting allocation; the
  value completer is crate-private). `reconstruct` answers `Reconstructed` and never signals;
  `futureValue` (round 2) pushes the `signal` send. `Interpreter::mark_non_resumable` /
  `is_non_resumable` over a traced `non_resumable: Vec<Oop>` stand in for WS-A's field, and
  `exceptionResume` checks it before the handler search. `failureEncode` requires read
  authority over the exception (the encoder reads by trusted access); `ORIGIN` is the encoding
  process's pid.
- **Declared omissions set `OMITTED`** (F-34.3-178: the description says it is incomplete); the
  runtime-handled `signalContext` and `cause` never count.
- **`transferUnitDefine`** checks owner and seal only; "no incompatible borrow, no shared or
  runtime storage" is M4's lease table and the region's chunk enumeration of escrow
  publication (round 2). The `TransactionEffectError` leg is a primitive failure the body cannot
  tell from `OwnershipError` until M5 (no transaction exists in M2).
- **Forward-written tests.** The `future` legs of F-34.3-034 to 038, 041, 042 and 157 are
  written against H.1 in `Conformance-Closures` (`ConformanceClosuresTest`) and fail with
  `MessageNotUnderstood` until `childCreate` lands; every other package stays green, which the
  CLI's `test_cmd` test over `SafeCallableTest` relies on.

## Implementation notes (merge of round 1, integrator, 2026-10-17)

The two round-1 streams were merged with the hand-over points the briefs fixed; what the merge
decided beyond them:

- **Registry.** `manytalk::session::primitive_registry()` is
  `PrimitiveRegistry::with(&[mt_interp::primitives::PRIMITIVES, mt_facilities::PRIMITIVES])`;
  the image builder's effect categories come from the same registry, and the kernel-image tests
  of `mt-interp` assemble it the same way (dev-dependency on `mt-facilities`). The forwarding
  stand-in (`primitives::facilities`) and `mt_facilities::install` are gone. `taskObservation`
  and `taskCancel` stay in the kernel table; `mt-facilities` defines neither.
- **`childCreate` over the capture engine (D.1, D.2).** `capture::resolve_plan`, then
  `capture::build_template(.., Recipient::Child(pid), reject_nlr = false)`, then the shared
  `blocks::allocate_safe_callable` for the one-shot template. The child's pid is drawn before
  validation (the recipient names it), so a rejected spawn consumes a pid; nothing else is
  allocated before every validation has passed. Plan errors map to `InvalidCapture`
  (`Borrowing`/`Allocating` with their own message), `TemplateError::Boundary` to
  `BoundaryViolation` with `Violation::describe()`. Consequence of D.1 as implemented: a plan
  name must be a binding the block references (`PlanError::UnknownName`); naming an unused
  binding to make it visible to reflection is not a way to import it, so F-34.3-041's test needs
  a block that references the binding and the child's reflection protocol (WS-C).
- **Result validation precedes settlement (C.3).** `Executor::settle` classifies
  `Step::Done(v)` with `boundary::validate(.., Recipient::Repeated, Mode::RepeatedSharing)`
  before `settling` is set and before the ledger's `NoAllocZone`: the engine's traversal may
  allocate Rust memory for its stack and visited set on a pointer-holding value, which is result
  assembly, not settlement; settlement itself stays allocation-free as G requires.
- **One `MinimalFailure`.** `mt_facilities::failure` re-exports `mt_ledger::{MinimalFailure,
  Reason}`; the encoder's fallback is `failure::minimal_failure(reason, origin)` (`new` plus
  `DETAIL_OMITTED`). The record's `category` is the `ErrorCategory` index (`ResourceFailure` for
  the fallback), not the "1 failed / 2 cancelled" code the WS-F stand-in used; `pack`/`unpack`
  are the ledger's.
- **Non-resumable exceptions.** The storage is WS-A's traced `Interpreter::non_resumable`
  (`pub(crate)`), the API WS-F's `mark_non_resumable`/`is_non_resumable`; `exceptionResume`
  uses the latter.
- **Tests.** `SchedulerTest >> testCapturedProcessOwnedObjectIsRejected` and
  `testTaskHandleDoesNotCrossABoundary` import through a binding block: under D.1 an unnamed
  mutable cell is `InvalidCapture` before the boundary check (F-34.3-036), so the boundary rule
  is tested on an immutable binding. Of WS-F's eight forward-written `Conformance-Closures`
  tests four pass now (035, 036, 037, 041-child); 038, 042 and 157 wait for `awaitOutcome`
  (WS-F2), 041 for the reflection protocol. The suite is 379 tests, 375 passing.

## Implementation notes (round 2, WS-F2, 2026-10-17)

Round 2 landed the ledger-dependent facility primitives of C.4 — `futureState`, `futureValue`,
`futureException`, `futureAwaitOutcome`, `taskCancellation`, `cancellationCancel`,
`cancellationIsActive`, `cancellationIsRequested`, `transferReceiverCreate`, `transferState`,
`transferClaim`, `transferAbandon`, `transferResultCreate` (25 facility primitives) —, failure
publication through the encoder at settlement (F.2–F.3), the `CancellationDescription` of a
cancelled outcome, escrow publication with managed discard (C.3), the transfer-result mode of
`childCreate`, and the `#sharedWriteBeforeAcceptance`, `#claimBeforeAcceptance`,
`#claimAccepted`, `#abandonBeforeAcceptance`, `#escrowPublishBeforeAcceptance` and
`#escrowPublished` checkpoints. Deviations and decisions:

- **Publication reaches the encoder through a hook, and the observation primitives moved up.**
  `Executor::settle` lives in `mt-interp`, below `mt-facilities::failure`, so the executor cannot
  call `encode` (F.1 placed the encoder above the interpreter because it needs it). Settlement
  therefore calls `Interpreter::failure_encoder`, a `fn` pointer (`executor::FailureEncoder`)
  that `mt_facilities::install(&mut interp)` sets to `failure::encode_for_publication`; the CLI
  `Session` and the kernel-image tests install it next to the registry. Without it settlement
  falls back to the slice-1 stand-in (the exception's class object). For the same reason
  `futureState` and `futureValue` left the kernel table for `mt_facilities::futures` (they need
  `reconstruct` for typed delivery); `taskObservation` and `taskCancel` stay in the kernel table.
  `Interpreter::runtime_checkpoint` (now with a `honour_yield` flag), `signal_well_known`,
  `signal_named` and the new `signal_existing` (signal an already built exception from a
  primitive) became `pub` for the facilities.
- **Result assembly allocates, settlement proper does not** (G). `settle` first assembles the
  outcome — boundary validation, the encoder, the `CancellationDescription`
  (`AllocationClass::Reporting`, `Tag::VALUE`), escrow publication — with the raw outcome rooted
  in the interpreter's scratch holder, then raises `settling` and enters the ledger's
  `NoAllocZone`. A rejected repeated result (§9.4) and a bad transfer descriptor are *synthesised*
  `BoundaryViolation`/`TransferStateError` exceptions encoded like an unhandled one, so `value`
  delivers them typed (`[ Array new: 2 ] future value` signals `BoundaryViolation`, no longer
  `IndependentFailure`; `SchedulerTest` and the executor tests were updated). When the encoder or
  the description allocation fails, the handle carries the SmallInteger `MinimalFailure` (reason
  `EncodingExhaustion`, `CANCEL_INCORPORATED` for a cancellation) and the **first observation
  materialises** the `#minimal` `FailureDescription` or the `CancellationDescription` in the
  observer's context and writes it back, so repeated observations share one identity
  (§9.8.4, F-34.3-110).
- **Settlement is resumable** as C.3 asked, with the stash in the interpreter rather than the
  slot: a hold at `#escrowPublishBeforeAcceptance` or `#escrowPublished` parks the terminated
  process with `WaitReason::Checkpoint` and records `PendingSettlement { raw, phase }` in
  `Interpreter::pending_settlements` (a traced root); `run_one` resumes it when the process is
  picked, re-running the assembly before acceptance (so a receiver that abandoned meanwhile
  sends the unit to managed discard and the producer stays `Succeeded(nil)`, F-34.3-031/032) or
  continuing after it. The mask stays raised while parked. The frame context of a settlement
  checkpoint is `FrameContext::none()` (no frames); a `checkpoint:in:` pin cannot match it.
- **Escrow validation walks the graph reachable from the root**, not the chunk table (D.2):
  `mt-heap` exposes no object enumeration in M2, and the recipient reaches only what the root
  reaches. In `Mode::Transfer` the engine now *descends* into unit-region objects (it stopped at
  them in round 1), so every outgoing reference of the unit reachable from the root is validated
  (§4.17.2); the walk stays bounded by `MAX_DEPTH`/`MAX_NODES` (a huge unit fails with
  `TooDeep`). `transferResultCreate` checks only that the root is in the unit or a value, shared
  or protocol object; the full validation is publication's (§4.17.2 "unit definition alone does
  not certify future outgoing references").
- **Authority tables.** The stubs `escrow`/`claim` became `publish_escrow(region, unit,
  producer, endpoint)` (owner and seal checked; `Domain::Escrow`, `escrow := Some`),
  `claim_escrow(region, unit, recipient)` (from `Escrow` to the recipient's domain; the region
  **stays sealed** so that only the new owner may `unseal`, §4.17.3) and `discard(region, unit)`
  (`Domain::Discarded`, idempotent; from escrow or from a producer whose receiver had abandoned,
  §4.20.2). `Region.escrow` holds the endpoint's slab slot as `EndpointId`. The typed `Endpoint`
  stub stays unused.
- **Endpoint record lifetime** (C.1 "until terminal *and* the producer settled"): the side that
  makes both true frees the record — `claim`/`abandon` when the producer has settled (the ledger
  gained `child_lives`, `push_endpoint_waiter`, `bind_producer`), the producer's settlement when
  the endpoint is already terminal (`Executor::settle_endpoint`), and recipient termination
  through `Slab::sweep`. `abandon_endpoints_of(pid, producer_settled, on_abandoned)` takes two
  closures: the executor writes the handle's `STATE`, clears the root and sends a `Ready` unit to
  `AuthorityTables::discard` (counted by `note_discarded_unit`). Every transition writes the
  handle's `STATE` (and `RESULT`), so `transferState` is a plain read and a terminal handle needs
  no record; a stale `ENDPOINT` means "read the handle". Lock order where both slabs are needed is
  endpoints then children, and never inside `settle_child`'s publish closure.
- **Recipient termination cancels the producer** as the explicit `abandon` of a pending endpoint does
  (§4.20.4, §4.20.2); until 0.10.0 it did not (the amendment on the end of a receiving process, at
  the end of this record). A producer whose receiver abandoned or died, and which publishes all the
  same, discards its unit at publication and settles `Succeeded(nil)`.
- **`Future >> cancel` and `cancellation` exist and refuse** with `OwnershipError` before
  inspecting anything (§8.11.8; F-34.3-131 asked for a failure, not `MessageNotUnderstood`).
  `transferResultCreate` fails into the body for a non-owner, a dissolved unit and a
  non-`TransferUnit` (the body signals `OwnershipError`, `TransferStateError`,
  `InvalidArgument`), and signals `BoundaryViolation` itself for a root outside the unit.
- **Transfer-mode creation answers the receiver** (`futureTransferTo:`,
  `futureSnapshotting:transferTo:`; §8.11.3 "transfer-result creation returns the designated
  transfer receiver") and `Task class >> execute:transferTo:` / `execute:snapshotting:transferTo:`
  answer the `Task`; the child's `Future` completes with `nil`. Only the recipient binds a producer
  (`OwnershipError`), once (`TransferStateError`), to a pending endpoint — C.6 as written.
- **`futureException`** follows C.4 (a fresh typed reconstruction, or the description for a
  descriptive or minimal one; cancellation delivered when cancelled), not the brief's shorter
  "the description or nil". **`CancellationCapability`** offers `cancel` and `isActive` (C.4) plus
  the synonyms `request` and the observation `isRequested` (whether a request is recorded against
  the still-live target; `false` once terminal). Its `TARGET_HASH` is the child `Process` object's
  identity hash found through the record and the scheduler slot; `STATUS` is written `#ended`
  lazily by `cancel`/`isActive` once the record is gone (settlement does not know the
  capabilities). `taskPriority`/`taskSetPriority` and `execute:on:` are not provided (no second
  pool, no band-change protocol in the scheduler); the class comment says so.
- **`Outcome` reads its two slots as instance variables**, like `FailureDescription` and
  `CancellationDescription` (the corpus declares them, the object is tag `VALUE`); the C.4
  primitives `outcomeVariant`/`outcomePayload` are not needed. The corpus offers `isSucceeded
  isFailed isCancelled result failureDescription cancellationDescription` (C.4) and the synonyms
  `isCompleted value cancellation`.
- **`OutcomeSymbols`** gained `succeeded`, `ready`, `claimed`, `abandoned` (`endpoint_state`
  maps an `EndpointState` to its Symbol), resolved by `ensure_outcome_symbols` before every
  acceptance so that settlement writes endpoint states without allocating.
- **Fault hook rows.** `transferReceiverCreate` checks `(BeforeCompoundAcceptance, Admission |
  Application, EndpointCreate)` before the handle; escrow publication checks
  `(BeforeCompoundAcceptance, Admission | Application, EscrowPublish)` before revoking the
  producer's authority (state `Failed` with the exhaustion reason, no escrow); the encoder's
  `DuringFailureEncoding` row falls back to the minimal record (X-27.6.10 row 3's mechanism).
- **Two-thread shared-cell stress test**: still waiting for A.2 step 2 (`Heap` behind `Arc`);
  the `#sharedWriteBeforeAcceptance` checkpoint is in `sharedAtPut` after validation.
- **Tests.** `ConcurrencyFacilitiesTest` (`Kernel-Tests`, 17 methods) covers the shapes of
  F-34.3-028/029/031/032/033/107/109/110/131/133/188, C-6-004 and E-33.6-22 without `<conforms:>`
  pragmas (WS-D owns the rows); `crates/mt-facilities/tests/facilities.rs` checks the region
  domains and the ledger counts over the same scenarios under the debug allocation guards. The
  forward-written F-34.3-038, -042 and -157 of `Conformance-Closures` pass.

## Implementation notes (round 2, WS-C, 2026-10-17)

The corpus protocol of H as built, where it departs from the record:

- **`Generator on:`** converts the producer block to a `SafeCallable` at construction instead
  of spawning the block itself (the spawned block cannot take the yielder as an argument); the
  snapshot plan is `on:snapshotting:`'s, so a lexical `^` is rejected at construction
  (`InvalidCapture`) rather than meeting `CannotReturn` in the child. The first pull spawns
  `Task execute: [ producer value: (GeneratorYielder on: reference) ]`, importing the callable
  and the queue reference only; the consumer's poll loop checks the producer's `Future` between
  yields, so it never spins on a dead producer. Tier "stream" (consuming); `collect:`/`select:`
  stay lazy and kind-preserving.
- **`SharedDictionary`** chains immutable `SharedDictionaryEntry` values per bucket instead of
  probing, so readers need no tombstones and every lookup is one cell read; the single-writer
  discipline stays convention (H.5's open question is left as it is).
- **`SharedQueue`** is bounded single-producer/single-consumer over one storage: cells
  `1..capacity` hold elements, `capacity + 1` the read counter (consumer-only writer),
  `capacity + 2` the write counter (producer-only writer). Its waits and the generator's are
  `Processor yield` polling until a shared-cell wait primitive exists (a `sharedAwaitChange`
  parking until a cell's version changes would replace the loops).
- **`Context >> tempNames`** is derived from the capture manifest (no primitive), because D.1
  imports exactly the manifest's bindings; the manifest entries are `{name. level. index}`
  triples, which `CaptureManifest` now exposes (`immutableBindingNames`, `mutableCellNames`,
  `allBindingNames`). A method activation answers `#()`; naming an activation's own arguments
  and temporaries needs compiled code to record temp names (ADR-005; compatibility row 28).
- **`TransferResult build:`** is the corpus's (§33.5): a fresh owned region, `allocateDuring:`,
  then `TransferUnit define:` and `root:unit:` — the latter WS-F2's, over `transferResultCreate`.
- **`TestRunner isolated`** is the corpus-side API; `manytalk test` keeps its host driver, which
  already runs one process per test. The isolated task answers `true`, never the case: a
  `TestCase` is process-owned and may not cross back as the result (§9.4).
- **`AllocationDomain privateSelect:`** derives `RegionSealed` in its fallback because the
  primitive falls through for a sealed destination.
- **Merging with WS-F2's typed delivery:** a child's failure that has a typed schema reaches
  `should:raise:` as the exception's own class (`BoundaryViolation`, `OwnershipError`), not as
  `IndependentFailure`; the three tests that assumed descriptive delivery were adjusted.

## Implementation notes (round 2, WS-D and the merge, 2026-10-17)

WS-D's round 2 wrote every stage-2 row's test in the form the plan assigned (`docs/maintain/conformance.md`
"Stage 2 plan": 11 interleaving rows with one method per order, 3 `rust-harness` rows through the
`cargo test` adapter, 3 fault-injection rows, the rest `sunit`), before the round-2 facilities
existed; the merge onto WS-F2 and WS-C then brought the tests to the landed semantics and closed
the gaps the suite exposed. The result: every stage-2 row passes in reference mode under seeds 1,
7 and 1..20; the fault-injection rows pass in the fault-injection build and *skip* elsewhere.

**Runtime changes of the merge (integrator, WS-A code).**

- `regionCreate` consults the fault hook `(BeforeCompoundAcceptance, Admission, RegionCreate)`
  and then reaches the runtime-internal checkpoint `#regionCreateBeforeAcceptance`, both *before*
  any effect (`create_region`, the descriptor, the control): a denied allocation signals
  `ResourceExhausted` with nothing established (X-27.6.10-01), and a hold or a cancellation at
  the checkpoint establishes nothing either (F-34.3-013 order 1; the re-executed send repeats the
  checks, rule 5 of A.1).
- A `RegionDescriptor` is a read-only identity object (tag 1, `Tag::VALUE`), as C.5 lists it:
  it passes every boundary, `isReadOnly` answers true and `boundaryAssessmentFor:mode:` answers
  `#admissible`; it grants nothing (§4.11.2), so a terminated owner's descriptor is identity only
  (C-6-001, F-34.3-013 order 2).
- `childCreate`'s second pre-acceptance hook is the *application* class (the handle allocation,
  after the admission step reserved the record and before acceptance; the reservation is released
  on denial) — G's "`Application` before allocating the handle". The first is admission, before
  `reserve`; the materialisation hook after acceptance is unchanged.
- `Executor::settle` validates and assembles the outcome (boundary verdict, encoder, cancellation
  description, escrow publication) *before* raising `settling` and entering the ledger's
  `NoAllocZone`; the settlement proper stays allocation-free (G requirement 5; the debug guards
  of `cargo test -p mt-interp --test executor` and `-p mt-facilities` prove it).
- The `faultInject` primitive no longer refuses a second installation after a `during:` block
  ended with its process (an unhandled exception, a cancellation): the frame's drop hook had
  already removed the ledger's governor and only the interpreter's `fault_scope` record was
  stale (`mt_ledger::has_governor`, feature-independent). `manytalk test` also calls
  `Interpreter::clear_fault_scope` between tests, as it uninstalls a leftover script, so one
  failing injection test cannot poison the next with "a fault governor is already installed".
- `AuthorityTables::discard(region, unit)` is the facility's managed discard (WS-F2); the
  F-34.3-033 Rust row now drives both discard paths through the tables' own transitions
  (`publish_escrow` → `discard`, and `discard` of a still-owned unit offered to an abandoned
  endpoint) instead of a hand-built `Discarded` region.

**The `cargo test` adapter** (`mt_conformance::results`, harness requirement 13). A Rust row test
names its matrix row in a `// conforms: ID` comment and runs its body through
`RowTest::new(module, test).over_seeds(n).run(|| ..)`: with `MT_RESULTS=<file>` the run writes
one version-1 entry `mt-conformance::<module>::<test>` — `passed`, or `failed` with the panic
message, re-raising the panic — with `seeds_run`/`seed` and an empty `orders`, merging into the
file's existing entries (a `manytalk test --coverage` file keeps its `run` metadata; a new file
gets `run.tool`, `run.mode` from `MT_RESULTS_MODE`, default `reference`, and `run.started`). A
relative `MT_RESULTS` is taken from the repository root, because `cargo test` runs the binary
from the crate directory. The three rows (F-34.3-030, F-34.3-033, C-6-004) live in
`crates/mt-conformance/tests/ledger_rows.rs`; the matrix lists their names by hand,
`conformance_sync.py` keeps names of that shape, `stage2_plan.py --check` requires one per
`rust-harness` row, and `conformance_results.py` ingests them like corpus results.

**The `skipped` status.** `corpus/SUnit` gains `TestSkipped` (an `Exception` with a typed escape
schema carrying `messageText`, like `TestFailure`) and `TestCase >> skip: reason`; `TestResult`
records skips apart from passes, failures and errors (`skipped`, `skippedCount`, `runCount`
counts them, `hasPassed` ignores them, `printOn:` appends them, `recordOutcome:for:` reads the
`#TestSkipped` tag of an isolated case's description) and `TestRunner` lists them;
`crates/manytalk/src/test.rs` maps an unhandled `TestSkipped` to the results status `skipped`
with the reason as `message` (no seed prefix, no checkpoints; the lowest severity in the
worst-outcome aggregate; counted in the summary line, never an exit failure);
`tools/conformance_results.py` lists every skipped test with its reason and never counts it as
passing — a row whose only tests are skipped keeps its status — while the same test `passed` in
another file on the command line outranks the skip. `ConformanceExhaustionTest`'s helper calls
`self skip: 'needs feature fault-injection'` when the primitive answers `#notAvailable`, so the
plain build's results file carries the seven tests as skipped and the matrix records
X-27.6.10-01, X-27.6.10-02 and F-34.3-027 as passing only with the fault-injection build's file
(`build/results-fi.json`) beside it.

**Test adjustments of the merge, each with its reason** (the runtime was right; the spec section
decides):

- *Typed delivery (F.3, §19.11.8).* A child's failure whose class has a typed escape schema
  reaches `value` as a fresh, non-resumable instance of that class, and the synthesised
  `BoundaryViolation` of an inadmissible repeated result (§9.4, §9.7) is encoded like an
  unhandled one. F-34.3-006 (`[ OrderedCollection new ] future value`), F-34.3-132 (a `Task` as
  a future's result), F-34.3-143 (a block as a future's result) and C-6-003 (a
  `SharedStorageControl` as a task's result) expect `BoundaryViolation`; F-34.3-146's receiver
  leg expects `OwnershipError` from a non-recipient's `claim`/`abandon` through a safe-callable
  capture; none of them `IndependentFailure`, which is the descriptive and minimal delivery.
- *F-34.3-131.* `Future >> cancel` and `cancellation` exist and refuse with `OwnershipError`
  before inspecting anything (§8.11.8: unauthorized control operations fail with
  `OwnershipError`); the test asserts exactly that instead of denying `respondsTo: #cancel`, and
  `priority:` stays `MessageNotUnderstood` (no scheduling protocol on a `Future`).
- *What `futureTransferTo:` answers (§8.11.3 "transfer-result creation returns the designated
  transfer receiver rather than an ordinary result-observation handle"; §4.18.1 "the receiver is
  not an ordinary repeatedly observable future result").* The tests had assumed the producer's
  `Future` (the `MessageNotUnderstood`s of `isCompleted`, `value`, `awaitOutcome` on a
  `TransferReceiver`). Where a test asserts the producer's own outcome it now spawns the producer
  with `Task execute:transferTo:` inside the recipient and logs `task observation` (a `Future`
  crosses as a protocol object): F-34.3-011, -026, -027, -031, -032, -033, -112, C-6-010, C-6-015,
  C-6-016. F-34.3-112 additionally asserts that `futureTransferTo:` answers the receiver and that
  the receiver understands neither `value`, `join` nor `awaitOutcome` (§9.8.5: the minimum
  protocol does not apply `awaitOutcome` to endpoints).
- *C-6-015 order 1.* A producer parked at an application checkpoint is cancelled by the
  abandonment of its pending endpoint (§4.20.2 requests the cancellation; the hold is a managed
  wait and therefore a cancellation point, B.4) and never publishes — that is F-34.3-032 order 2.
  The "assessed, then abandoned, before publication" order therefore holds the producer inside
  masked publication at `#escrowPublishBeforeAcceptance` after it logged its positive assessment
  and marked `#assessed`; the resumed publication re-validates the endpoint, discards the unit
  without ever passing `#escrowPublished` (asserted on the checkpoint trace) and settles
  `Succeeded(nil)`.
- *F-34.3-188.* `value` signals the typed reconstruction by pushing the `signal` send in the
  observer, so its `signalContext` is an activation of the observer (the test's own send of
  `value`), not `nil` — `nil` is the state right after `reconstruct`, which F-34.3-185 asserts.
  §19.11.8 asks for "no continuation back to the original signal": the test asserts the
  observer-side context and non-resumability.
- *X-27.6.10-01, endpoint leg.* The whole-record comparison of `ledgerCounts` tripped on the
  `regions` element: a recipient *task* spawned inside the scenario leaves its process region
  counted for the rest of the image's life (M2 frees no region), and a task spawned inside a
  `childCreate` governor's scope is itself the first `childCreate` the governor counts. The test
  process is now the recipient (§4.18.1 binds the receiver to the creating process), the first
  leg compares the whole record and the second the children and endpoint counts. The element
  order is `{ children. childrenCapacity. endpoints. endpointsCapacity. pendingEndpoints.
  readyEndpoints. abandonedEndpoints. discardedUnits. regions. sharedStorages }`.
- *F-34.3-027.* The producer's outcome and the minimal failure's reason (`#admissionExhaustion`)
  are read through `Task execute:transferTo:`'s observation (the receiver answers no outcome).

**Specification ambiguities WS-D's report raised (recorded, not decided here).**

- §8.11.3 says transfer-result creation returns the receiver; C.4's `childCreate` row says the
  primitive answers a `Future` or `Task`. Both hold as built: the primitive answers the handle,
  the corpus façade `futureTransferTo:` the receiver, `Task execute:transferTo:` the `Task` (whose
  `observation` is the only way to observe a transfer-mode producer). Whether a transfer-mode
  *task* creation should also answer the receiver is open; the §8.11.3 bullet reads as written
  for futures.
- F-34.3-146 "owned, borrowed, and actor-exclusive captures being rejected" lists the transfer
  receiver under §8.11.2's "bound to its receiving ownership domain"; C.5 decided the receiver
  crosses as a non-authorizing reference (state observation for any holder, harness requirement
  3) and that the *authority* is bound (`OwnershipError` from `claim`/`abandon` elsewhere). The
  receiver leg therefore asserts observation-only passage, not `InvalidCapture`.
- §27.6.10 row 1 for shared-storage creation: a `SharedStorage` has no ledger record (E.1), so
  the only allocation the row can deny is the storage object itself — an *application*
  allocation of the creating process; the test injects that class and records the reading.
- §27.6.10 row 2 asks for "a safe failure"; the test accepts the minimal failure delivered as
  control either as `IndependentFailure` carrying the `#minimal` description with reason
  `#applicationExhaustion` (the built behaviour) or as `ResourceExhausted`; the spec does not
  name the class.
- Companion §6 "stale shareability assessment through revocation" presumes a revocation of
  shared references that M2 does not have; abandonment of the endpoint and dissolution of the
  unit are the revocations a holder can observe (section I's decision), and C-6-015's first order
  needs the masked publication hold described above.
- Section I's "WS-F (38)" lists 43 rows; the count is a typo, the list is authoritative.

**Numbers.** The plain release build: 497 SUnit tests, 490 passing, 7 skipped (the exhaustion
tests), 0 failing, under seed 1; the Conformance packages pass under `--seed 7` and `--seeds
1..20`; the fault-injection build passes all 7 exhaustion tests; the 3 Rust rows pass; every
stage-2 row is `passing` once `build/results.json`, `build/results-fi.json` and `build/rust.json`
are ingested together (`conformance_results.py --stage 2 --require-mode reference`).
## Implementation notes (round 2, WS-E, 2026-10-17)

Row "2 | WS-E" of I landed: one task per connection, `transcriptTake` and `diag.processes`,
with `tools/browser_check.py --two-tabs` as the exit criterion (two tabs evaluating at once,
the processes tool listing both connection tasks; ADR-008's implementation notes have the
observed numbers). Where the code departs from H.5 and H.10:

- **`transcriptTake`** is a kernel primitive in `mt-interp` (`primitives::system`, effect
  external) over a new `Host::transcript_take` (default `None`): C.4 placed it in
  `mt-facilities`, but it is a host-device operation like `transcriptWrite`, not a facility.
  The CLI device (`manytalk::host`) keeps a bounded take buffer (1 MiB, oldest half dropped
  beyond it) next to its other sinks, so `run` and `test` accumulate nothing unbounded without
  a taker; `NullHost` drains its recorded transcript. The corpus wrapper is `TranscriptStream >>
  privateTake` as C.4 named it, documented in `corpus/PRIMITIVES.md`.
- **The task body is `ConnectionTask`** (`Web-Server`), not `ToolSession onHandle:token:queue:`:
  the HTTP phase belongs to the server and the session class is a parameter (`HttpServer
  sessionClass:`), so `EchoSession` and `ToolSession` share one task. The spawned block imports
  six method arguments (handle, token text, assets directory, the queue's and the control
  cells' `SharedReference`s, the session class) — the immutable-binding pattern of D.1 — and the
  task names its process `connection <handle>`.
- **Two shared objects per connection, not one.** Besides the `SharedQueue` of H.5 there is a
  two-cell `SharedStorage` the task writes and the acceptor reads (state, subscription), so the
  acceptor offers text to subscribed sessions only and `sessionCount` is observable; a full
  queue drops the piece (the acceptor never waits on a session).
- **The connection table is process-owned**, not a `SharedDictionary`: a `Task` is owner-bound
  (C.5) and only the acceptor reads the table. The single-writer `SharedDictionary` of H.5
  therefore has no use in the server; WS-C's class stays available.
- **Waits are short polls** (`netRead` of one 20 ms slice per connection task, `netAccept` of
  20 ms while connections are open): a parked read with no timeout would hold a pool thread
  per idle connection, and nothing could wake it for transcript text. `POOL_THREADS` is 4.
- **`lifecycle.self`** answers `{ name, priority }` (the process's own intrinsic observations,
  §8.11.7) rather than "the session task's own `Future state`": the task does not hold its own
  handle (the acceptor holds the `Task`), and its state while answering is by definition
  running.
- **Open for WS-A:** the scheduler keeps a settled child in its slot (`Executor::settle` →
  `Scheduler::terminal(pid, Some(process))`), so every served request leaves a `terminal` row
  in `processesSnapshot` and a `Process` object in memory; the processes tool hides those rows
  by default. Releasing a child's slot after settlement (the `Future` carries the outcome) or a
  `release` the acceptor could call from `pruneFinished` would close this.

## Amendment (ADR-013, 2026-10-17)

The façades of H.1–H.3 and H.7 are renamed to one `under:` keyword per operation
(`futureUnder:`, `futureTransferTo:under:`, `asSafeCallableUnder:`, `Task execute:under:`,
`execute:transferTo:under:`, `Generator on:under:` with `capacity:`); the primitive façade becomes
`privateSpawnUnder:transferTo:on:controlled:`. `childCreate` and `capture::resolve_plan` are
unchanged: they already take a `CapturePlan` value or a Symbol Array. Independent children reject
borrow and allocation requests in a plan with `InvalidCapture` before acceptance.
Implemented by WS-C4 (ADR-013, "Implementation notes (WS-C4)"): D.1's `resolve_plan` now reads a
request facet that is `nil` or an empty Array as no request (`allocating` became an Array, empty
when absent), the façades reject requests themselves before calling the primitive
(`CapturePlan >> asIndependentPlan`), and the primitive of `asSafeCallableUnder:` is the private
`privateSafeCallableUnder:` (`safeCallableCreate` unchanged).

## Amendment (ADR-014, 2026-10-17)

E.3 stands for every store that remains possible: after the boot phase, class-side bindings and
global bindings are sealed (ADR-014), so the boundary-validated stores of E.3 are those into
`var` class variables, the stores of the code-modification path (`Smalltalk at:put:`, class
redefinition), and the stores during the boot phase itself.

## Amendment (ADR-015, 2026-10-17)

The shared heap of A.2 follows ADR-015: object words are relaxed single-word atomics, sequentially
consistent operations appear only in the shared-cell accessors, and every movement of a process,
authority or turn between workers is one of ADR-015's hand-overs (H1 scheduler, H2 handshake
rounds, H3 borrows and leases, H4 transfers, H7 code modification, H8 service completions). Slice
2 records the code and ordering of each in its implementation notes and adds the cross-worker
visibility tests and shared-cell litmus tests of ADR-015 §6 to its soak.

## Amendment (ADR-016, 2026-10-18)

F keeps its vocabulary and its rule that the encoder runs no application code; ADR-016 adds to it
in a slice after M2. D: the boundary engine admits a completed value marked reference-free
(ADR-001 FORMAT bit 14) without walking it, so `MAX_DEPTH`/`MAX_NODES` bound only values that
embed identity references. F.2: `#completedValue` export becomes O(1) for such values; the field
kinds `#projection` and `#described` encode an object through its class's declared export
projection into a fresh `ProjectedDescription` (raw slot reads, the failing execution's read
authority, explicit truncation, cycle and unreadable marks, `Reporting` allocations ending in the
minimal failure on exhaustion). F.3: typed reconstruction installs that description in the
field. An optional describer (ADR-016 §4, off by default and outside conformance) runs in the
failing child before publication, never inside the encoder.

*Implemented 2026-10-18 (WS-V; ADR-016 implementation notes):* D — `boundary::validate` admits a
marked root before it takes the tables' read lock and `validate_in` before classifying it; the
walk skips marked parts without pushing or counting them, so `MAX_DEPTH`/`MAX_NODES` bound only
identity-bearing values. F.2 — `Encoder::admissible` and `#completedValue` answer a marked value
at once; `Kind::Projection` (`#projection`, `#described`) is encoded by `mt-facilities`'
projection module into a fresh `ProjectedDescription` value, read with the producer's authority,
bounded by the new `Limits::projection_depth`, `projection_nodes`, `projection_bytes` and
`sequence_len`, every allocation Reporting and preceded by the fault hook; it never violates,
so a typed schema stays typed. F.3 — reconstruction installs the description unchanged.

## Amendment (ADR-017 J, M3 WS-E4, 2026-10-18)

H.5's transcript fan-out is replaced as H.5 itself announced ("M3's Transcript actor replaces the
device round trip"): `Transcript show:` is a one-way message to the `Transcript` service actor,
which writes the host device and offers each piece to its subscribers, and every web session
subscribes its own `SharedQueue`. The `transcriptTake` primitive of C.4 (`TranscriptStream >>
privateTake`, `Host::transcript_take`, the CLI's take buffer) is retired with the acceptor that
took from it; the kernel table has 129 entries. H.5's acceptor process became the listener actor
(ADR-008, M3 notes), whose connection table keeps each task's observation and cancellation
capability, since a `Task` answers only the process that created it and each turn is a fresh
process.

## Implementation notes (slice 2, WS-A2, 2026-10-17)

Slice 2 landed the parallel executor of A.2 on a shared heap: `manytalk run|test --parallel`
(`--workers N`, default cores − 1) runs N worker threads over one `SharedHeap` with per-worker
TLABs, a stop-the-world collector under the safepoint handshake, per-worker deques with stealing
and the parallel mode of every scheduling primitive. `--reference` stays the default and is
unchanged: `manytalk test --filter Scheduler --seed 7` prints the same checkpoint trace, and the
reference suite gives the same counts as before. Where the code departs from A.2, the departure
and its reason:

**The shared heap (A.2 steps 1–8).**

- *Step 1.* `Space { words: Box<[AtomicU64]>, bump: AtomicUsize }`, reserved zeroed at
  `max_words` (pages are committed as they are touched); words never move, a reference stays
  `base + 8·index`, and `capacity` is the GC threshold. The default `max_words` is `1 << 28`
  words per semispace (2 GiB virtual), not `1 << 30`: a parallel `cargo test` run holds dozens of
  heaps at once, and 16 GiB of reservation each is more address space than a test binary should
  ask for. `HeapConfig.max_words` is the knob; the `--heap-max` flag is not wired yet (since
  ADR-032 E.8, slice WS-R1P.3: `--heap-limit`, the ceiling, sets the session's reservation).
- *Step 2.* Every reader and plain writer takes `&self` with `Relaxed` single-word accesses;
  shared cells use `slot_seqcst`, `set_slot_seqcst` and `compare_exchange_slot` (SeqCst).
  `set_byte` is an atomic read-modify-write of its word, `set_bytes` stores whole words, and
  `bytes()` keeps its one view (byte storage has one writer while it is viewed). In
  debug builds `set_slot` asserts that a stored reference lies in the active space — the
  assertion that found the stale roots listed below.
- *Step 3.* The per-worker handle kept the name `mt_heap::Heap` (it is the ADR's `WorkerHeap`;
  renaming every `&mut Heap` of the interpreter and primitive signatures bought nothing) and
  dereferences to `Arc<SharedHeap>`. It owns the TLAB, the attempt frames, the identity-hash
  stream, the ID block, the allocation statistics and its `WorkerSlot`.
  `SharedHeap::attach(WorkerId)` hands out handles; it waits while a round is open (a handle
  attached mid-round would join a world stop it never acknowledged) and resumes a slot's published
  hash stream, and image save writes every slot's stream. Allocation is `Heap::alloc_with(roots,
  request)`: roots are lent at the safepoint as the amendment says, and the allocation receives
  them because its slow path is where a worker leads a collection or parks for another's. The
  M1 `Allocator<'h>` stays as a shim for existing call sites.
- *TLABs.* A chunk is `min(max_words / 64, capacity / 16 / workers)` words, clamped to
  `[64, CHUNK_WORDS]`, so the chunks of all workers together stay within a sixteenth of the GC
  threshold; with a fixed `CHUNK_WORDS` per worker, 15 workers overshoot a small heap's threshold.
- *Step 4.* Collection runs only inside a round. The copier works on the atomic words, and the M1
  copier's tolerance of a root visited twice is gone: a twice-reported root now panics, which is
  how roots traced both by a worker's interpreter and by the shared state were found. The shared
  state — authority tables, `World`, scheduler slots, ledger — is traced once per collection
  through the interpreter that has `traces_shared` set (the host's). Every worker's interpreter
  traces its own roots: scratch, pinned, outcome symbols and special objects.
  `MANYTALK_GC_STRESS=N` collects at every N-th allocation of each worker in either mode, a full
  world stop each time; the record had made `gc_stress` reference-only.
- *Step 5.* The `ClassTable` is append-only with atomic slots instead of an `RwLock`. Reads never
  lock; definitions serialise on a mutex and publish the length with `Release`. `get` answers a
  copy (`ClassRecord` is `Copy`). `GcStats` sits behind a mutex (written once per collection) and
  `AllocStats` lives per handle.
- *Step 6* (`mt_heap::handshake`). The per-slot protocol is as amended (orderings under "The
  hand-overs of ADR-015" below):
  - `WorkerSlot { attention, state: RUNNING | PARKED | IDLE | HELD | DETACHED }`, each on its own
    cache line, plus `Handshake { leader, epoch, released }`.
  - A requester takes `leader` by CAS and a loser parks; the leader CASes idle slots `IDLE →
    HELD`, and workers spin until `released` reaches their epoch.
  - Roots are *lent*: a parked or idle worker stores a raw `*mut dyn Roots` in its slot under the
    slot's mutex, and stays inside the lending call (`Heap::safepoint`, `Heap::idle`) until the
    round is over. The leader therefore rewrites another worker's interpreter and process in
    place. This is the one new kind of `unsafe` (`handshake::Lent`) and it stays in `mt-heap`
    (ADR-007 note).
  - `wait_parked` is the guarantee that no slot is `RUNNING`.
  - No `NoAllocZone` is armed while leading. The leader is the collector, and a quiescence round
    runs no code of its own.
- *Steps 7–8.* Per-attempt chunks stay per worker, and image save runs inside a collection round
  led by the saver.
- *Identity.* Identity hashes come from each worker's xorshift stream, seeded from the image key,
  the hash salt and the worker index. IDs come from per-worker blocks of the one counter, behind
  a mutex because first assignment is rare (ADR-001 note).

**Quiescence (ADR-002).** `Interpreter::quiesce(heap, process, affected)` does three things:

1. It flushes the caller's caches.
2. It runs `Heap::quiesce`, a round of kind `Quiesce`: every other worker reaches its safepoint,
   where the executor flushes the caches of the process it runs before it parks.
3. It calls the scheduler's `Quiescer::quiesce`, which flushes the caches of parked processes
   once more.

`Quiescer` keeps its `&self` signature. The handshake therefore runs through the interpreter,
which holds the worker's heap handle and roots, rather than inside the trait. A quiescence site
is a GC point (the caller may park through another worker's collection), so the facility sites —
claim, abandonment, escrow publication and discard, result assembly — re-read their oops after
it. Filtering by affected principal is not done.

**Workers and scheduling.**

- *Pool.* `Session::over_with` spawns workers 1..N−1 (`mt-worker-i`). Each gets
  `Interpreter::sibling`: its own interpreter and heap handle over the same `World`, authority
  tables, scheduler and ledger. The host thread is worker 0 and runs `Executor::run_until` as
  before. Pool workers run `Executor::run_worker` until they are stopped (stop bit in the
  attention word, then join). `run` and `test` stop them through `Session::stop_workers` while
  worker 0 waits idle with its roots lent, so a worker that collects meanwhile neither waits for
  worker 0 nor misses the shared roots its interpreter traces. Dropping the `WorkerPool` stops
  any that are left.
- *Deques.* Each worker has a `WorkDeque`: the three band queues under one mutex. The slice-1
  queues serve as the injection queue. The owner pops the front and requeues at the back, so a
  yielding process goes behind the others of its band; that is §27.2's service guarantee per
  worker, which an owner-LIFO end would break for a process that yields while its band has work.
  Thieves take from the back, high band first, pool-checked. The band comes from a deterministic
  weighted round-robin over `[1, 4, 16]`; nothing is drawn at random in parallel mode.
  Requeues and wakes made by a worker go to its own deque (`CURRENT_WORKER`), those from other
  threads to the injector. A wake made inside settlement (a `NoAllocZone`, §27.6.8) also goes to
  the injector, whose bands `spawn` reserves for every live process: a worker's own deque is not
  reserved and could grow there. The debug allocator guard caught that case under GC stress. The
  deferred claimer wakes of publication run in such a zone too. Chase–Lev stays deferred
  (ADR-007).
- *Helping (B.5)* is `Scheduler::prefer`: the parking worker moves the producer to the front of
  its own deque, from wherever it waits (the injector or another worker's deque).
- *A host call that waits* (after 0.9.2). Output to a pipe nobody reads waits in the operating
  system with a process in hand. `transcriptWrite`, `transcriptFlush`, the report of an unhandled
  exception, of a process's fatal error and of an actor's failed message without a reporter run
  through one function, `Interpreter::in_host`: a managed wait (`Heap::idle`) with the process's and
  the interpreter's roots lent, the host alone in the call's hands. Before, a stop waited for the
  reader, its leader spinning. A panic in the call goes on after the worker took its roots back
  (`Heap::idle`). The Processes view lists such a process without its name and steps: its object is
  not published, since a collection may move it before a later round reads it. Still on the worker,
  and waited for by a stop: `fileAppend`, the `sources…` and `journal…` calls, which wait for the
  disk, and the synchronous net calls, which may wait for a thread of the service pool — they
  allocate through the heap in the same call —, and the executor's four reports of an internal
  error (an invocation, a reduction step or a turn's end that could not run).
  What is queued behind the calling process runs on other workers meanwhile, in both groups (0.10.0;
  the amendment "A host call and the queue behind its caller"), and a transaction that runs alone does
  not wait for either (`Interpreter::in_operating_system`, which all of them go through).
- *Migration and parking.* Migration is the `Box<Process>` move through the slot; any worker may
  run any process of its pool. `park()` releases the worker. A worker without work idles in
  `Heap::idle` (roots lent, slot `IDLE`) on the scheduler's condition variable, in 2 ms slices
  so that timers fire and work no wake announced is found. A push notifies only while some
  worker idles, and then wakes *one* idle worker. A requeue — a process whose quantum ended —
  wakes one only when the worker's deque holds other work too: woken for a process that yields
  alone, an idle worker would steal it, and the process would bounce between workers at every
  quantum (a single-threaded loop ran 22 % slower with idle workers around until this change). Waking all of them made 15 workers contend for the queue locks: the profile of the
  second soak attempt showed mutex waits in `wait_for_runnable` and `pick`. One test that spawns
  and awaits a future took 6.8 ms per seed with 15 workers and 1.3 ms with one wake per push, and
  1.0 ms in reference mode. Both were measured beside a running soak, at a load average of about
  4.
- *The attention word.* `Heap::attention()` is polled first in sends, super sends, special sends
  and backward jumps. When it is set, the instruction is not executed (the pc is unchanged) and
  `step` answers `Step::Yield`. The executor then flushes the process's caches, parks at the
  safepoint and continues the same process with the rest of its quantum; a stop request ends the
  quantum instead. There is no `Step::Attention` variant: `Step` is matched exhaustively in code
  outside this stream (`serve.rs`), and to every caller a yield that leaves the pc unchanged is
  the same thing. Cancellation does not travel in the attention word. The request word is per
  process, and the target is woken and receives the request at the safepoint of its reissued send
  (B.4).
- *Pools and services.* One default pool, served by every worker (A.1); bands as in A.1. Parallel
  mode uses the real clock (`Scheduler::now` is monotonic milliseconds). Service completions from
  the blocking-service pool wake their process through the injector.

**Parallel-mode semantics (reference mode unchanged).**

- *Seeds are repetitions.* No decision is drawn from the seed, unscripted checkpoints proceed,
  and installed scripts are honoured: holds park on the same `ScheduleProgress`.
- *Deadlock.* A suspected deadlock is confirmed with the world stopped (`Heap::quiesce`), because
  a process that has published `Waiting` and not yet seen a wake that arrived meanwhile looks
  parked for good. The scheduler's report also answers `None` while any slot is `Running` or
  `Runnable` in parallel mode. `run_until` checks its target once more before it reports: a
  target that settled on another worker since the loop last looked is answered, not reported.
  The third soak attempt found that case: a process a failed test left parked turned every later
  test into a false deadlock. Otherwise the 10 s per-test wall-clock timeout of A.1 applies
  (`--timeout`).
- *Settled children are forgotten.* Slice 1 kept every settled process in its slot, and its
  raw outcome in the world, for a host to read; a child is never re-armed, and its handle carries
  its outcome. `Scheduler::forget_settled` now drops a settled child's `Box<Process>` and its
  slot, and no raw outcome is kept for it. Only the processes a host admitted (`World::hosted`,
  through `Executor::admit`/`readmit`) stay with their outcome, and `manytalk test` forgets each
  test's own process once it has settled (`Session::forget`). The third soak attempt had grown
  to 1.5 GB resident after 150 000 test runs. The same change closes WS-E's note on `terminal`
  rows in `processesSnapshot`. What still grows per process is the region table: M2 frees no
  region (WS-D's note), so a long soak keeps one small record per child.
- *Long runs.* Two world tables were searched linearly, which a 1000-seed soak made the cost of
  every indexed-size read: the logical sizes of objects shrunk by `basicResize:` (M1c), and the
  exceptions reconstructed without resumption authority (WS-F2). Both are now hashed by raw oop
  and rebuilt at every collection. They still hold their objects strongly, one per resize or
  reconstruction; weak tables are left for later. *Amended in M4 (WS-F3.6, ADR-018 "Implementation
  notes (WS-F3, round 2)")*: the reconstructions are recorded in a weak table — a runtime object of
  format `Weak` the world traces, not its entries, compacted before it grows —, so a record lasts
  as long as its exception; held strongly, every reconstruction of a session stayed alive with its
  signal context and what that reached, the M4 soak's growth. `resized` still holds its objects.
- *Publication order of transfer results.* With one worker a claimer cannot run between a
  producer's escrow publication and the producer's own settlement; with several it can. Three
  orders are enforced in parallel mode only, each the order reference mode produces anyway:
  1. The producer reaches `#escrowPublished` under the endpoint record's lock, so no claim
     accepts before the trace shows the publication.
  2. Claimers parked on the endpoint are woken, once it is `Ready`, only after the producer's
     own outcome is published (`Executor::deferred_wake`), so a claimer that then observes the
     producer finds it settled.
     A claimer that was not parked — one that arrives after the endpoint's step and before that
     outcome — is not ordered: it finds the endpoint `Ready` or `Failed` and may still read the
     producer as `#pending` for a moment. Code that needs the producer settled awaits its outcome
     (`Future >> awaitOutcome`).
  3. A terminating recipient's endpoints are abandoned before its outcome is published.

  In both modes, a late publication that finds the endpoint no longer `Pending` routes the unit
  to managed discard (§4.20.2) instead of overwriting `Abandoned` with `Ready`. A waiter
  registers only on a `Pending` endpoint (`push_endpoint_waiter`); a claimer that loses that race
  re-reads the state, so no wake is lost.
- *Handle publication.* Settlement writes a `Future` handle's `OUTCOME` and `CHILD`, then `STATE`
  behind a release fence. The observers in `mt_facilities::futures` read `STATE` with an acquire
  fence, so a terminal state comes with its outcome on any worker. An observer that finds `CHILD`
  already cleared while `STATE` still reads pending waits for the settlement through the ledger
  lock (`Ledger::settlement_barrier`) and reads again; the first soak attempt failed four tests
  once in several hundred seeds on exactly this (`futureValue` failing with "A primitive failed").
  Lazily materialised descriptions are published once (`publish_slot_once_trusted`, a CAS), so
  two observers on different workers agree on one identity (§9.8.4).
  A `TransferReceiver` handle follows the same rule since the change that added the offers of its
  producers (ADR-041 K). A settlement writes `RESULT` and `ORIGIN`, then `STATE`, then `nil` into
  `ENDPOINT`, the last two each behind a release fence (`publish_receiver_slot`). `state` reads
  `STATE`, and the recipient's `claim`, `abandon` and offer wait read `ENDPOINT`, with an acquire fence.
  So whoever finds the endpoint's record gone, and therefore takes no lock, finds the terminal state with
  its result. Before, the recipient could have read an old `STATE` there on another worker, and `claim`
  then answered `OwnershipError` to it. A test with two threads over the handle alone
  (`whoever_finds_the_endpoint_cleared_finds_the_settled_state`) finds old states as soon as either fence
  is missing. No program has been seen to meet one: 900,000 claims in 0.9.2, each about the time its
  producer failed, met none. Who finds an index reads the record under the endpoints' lock,
  which orders everything else. The recipient's own stores, a claim's and an abandonment's, and those of
  its termination use the same function for the sake of the other holders of the handle.
- *Lost wakes.* A wake that found its target neither waiting nor running cleared the target's
  `wake_pending` flag after the check. Under several workers the clear could land after the
  target was picked and erase the wake of its next park. Parallel mode leaves the flag, so the
  next park consumes it, at worst as a spurious wake that the re-executed primitive tolerates
  (B.2). Reference mode is unchanged. The third soak attempt lost the cancellation of
  `Example05AwaitOutcome`'s producer at seed 155, consistent with this race. With the fix and the
  test adjustment below, 3000 seeds of that test pass.
- *Test adjustments.* Two tests yielded five times before cancelling a task, then asserted that
  the task's `ensure:` cleanup ran: `Example05AwaitOutcome` (E-33.6-05) and `SchedulerTest >>
  testCancellationRunsTheCleanups`. Five yields do not make another worker run the task as far
  as its wait. Each test now names the task's process and waits until `RuntimeDiagnostics
  processes` shows it waiting (on a future, at a checkpoint). The other five-yield tests assert
  only the cancelled outcome, which holds either way.
  `ConcurrencyFacilitiesTest >> testCancellationCapabilityIsABearer` is in the next bullet.
- *`CancellationCapability >> isRequested`.* Delivery consumes the request word, so an observer
  on another worker saw the request vanish while the target unwound. `ChildRecord.cancel_recorded`
  is a sticky copy, true from the request until the record dies. `ConcurrencyFacilitiesTest >>
  testCancellationCapabilityIsABearer` asserts `isRequested or: [ isActive not ]` in the delegate:
  the target may finish before the delegate looks again, and the capability's authority ends with
  the target's lifecycle (§8.11.4).

**The `World`.** Every worker must see some state that slice 1 kept in the one interpreter. It
moved into `mt_interp::World`, one per session behind an `Arc`:

- the code epoch (method-cache invalidation);
- the settled outcomes and the pending settlements, by pid;
- the non-resumable exceptions;
- resized objects;
- the fault scope;
- the symbol-table lock.

Interning takes that lock, grows the table outside it (an allocation is a GC point) and installs
the grown table only if nobody else did meanwhile. The authority tables are `SharedTables`
(`RwLock<AuthorityTables>`; slow-path reads take the read lock). That answers the open question
below for M2; no measurement has pointed at the lock yet.

**The code-modification boundary (§28.3; ADR-015 H7).** `Behavior >> addSelector:withMethod:`,
`removeSelector:` and `SystemDictionary >> at:put:` change their method dictionary or the
globals table with the world stopped. `Heap::stop_world` leads a quiescence round and answers a
`WorldStop` guard; while the guard lives every other worker is parked at a safepoint or held
idle. A primitive using it works in three phases:

1. It allocates what the change needs first: a dictionary for a class that has none, larger
   arrays for a full table, the new global binding.
2. It stops the world through `Interpreter::stop_world` and re-reads the dictionary or table.
   It applies the change without allocating, bumps the code epoch and drops the guard.
3. If another worker's change made the preparation stale meanwhile, it prepares again.

No lookup therefore sees a dictionary half rewritten (lookups do not allocate, so no worker is
parked inside one), and every worker acquires the round's release before its next step. A
debug build asserts that nothing allocates under the guard. What is not atomic is a change made
of several primitives, such as a class definition: the structured-op lock of the editing tools
(M7) groups those.

**The hand-overs of ADR-015.** Every movement of a process, of authority or of a reference
between workers goes through one of these synchronizing hand-overs. Each has one release by the
giving side and one acquire by the receiving side; none is per access. Object words themselves
are `Relaxed` single-word atomics, so a missing hand-over is a semantic error, never undefined
behaviour.

- **H1, scheduler** (`mt_sched::scheduler`). Every step below is ordered by the slot mutex and
  the deque mutexes; the slot-state stores are `Release` and their loads `Acquire`.
  - *Park.* `park` moves the `Box<Process>` into its `ProcessSlot` under the slot mutex, then
    stores `Waiting`.
  - *Wake.* `wake`/`wake_all` set the slot's `wake_pending`, then CAS `Waiting → Runnable`; a
    failed CAS leaves the flag for the next `park`, which clears it only after its own CAS
    succeeded (both pairs sequentially consistent since WS-MW, "Fix notes (WS-MW)"; before, a
    swap at `park` took the flag first). The waker then pushes the pid onto
    its own deque or the injection queue under that queue's mutex, and notifies one idle worker
    under the injector mutex.
  - *Pick-up.* `pick` pops under a deque mutex (its own deque, the injector, or the back of a
    victim's deque) and stores `Running`; `take` moves the process out under the slot mutex.
  - *Migration.* Migration is exactly this park-or-requeue and take, with `requeue` putting the
    process back under the slot mutex before the push.
  - *Helping.* `prefer` moves a pid between deques under their mutexes.
  - *Settlement.* The ledger's slab mutexes order a producer's publication — handle slots
    written inside `settle_child`, endpoint records in `with_endpoint_mut` — before the wakes
    they cause. A `Future` handle read without parking is ordered by its release fence before
    `STATE` and the observer's acquire fence after reading it.
- **H2, handshake rounds** (`mt_heap::handshake`). The requester takes `leader` by CAS (AcqRel)
  and bumps `epoch` (AcqRel). It sets each other slot's `attention` (`fetch_or`, Release); the
  dispatch loop's poll of that word is `Relaxed` and is only a hint.
  - A worker lends its roots under its slot mutex and stores `PARKED` (Release). The leader
    loads it (Acquire), or takes an idle slot by CAS `IDLE → HELD` (AcqRel), and from then on
    sees everything the worker wrote.
  - The leader copies, or runs the quiescence or world stop. It then clears the attention bits,
    CASes `HELD → IDLE` and stores `released = epoch` (Release).
  - A parked worker spins on `released` (Acquire). An idle one leaves by CAS `IDLE → RUNNING`.
    Either way it sees the relocated heap and every write of the leader.
  - TLAB tops are published into the chunk table (mutex) at every safepoint, refill and
    detach.
- **H7, code modification.** The world stop above, with the change made inside it. The epoch is
  bumped with `fetch_add` (AcqRel) and loaded at every method-cache probe (Acquire). The class
  table is append-only: definitions take a mutex and publish the length with `Release`, and
  readers load it with `Acquire`.
- **H8, service completions** (`manytalk::host::NetPool`, `mt_sched` services). A pool thread's
  completion runs the waker installed on the `SyncNet` completion queue (the queue's own lock).
  That waker calls `Scheduler::service_completed`, which takes the services mutex and wakes the
  pid through the injection queue: H1's wake from a thread that is not a worker.
- **H3** (borrows, leases) arrives with stage 4. **H4** (transfer publication and claim) is the
  endpoint transition under the endpoints slab mutex — `EndpointRecord.state` CAS, AcqRel —
  plus the quiescence round around escrow publication and claim. **H6** (value publication)
  goes through H1 or H4, or through a shared-cell write.
- **Shared cells** are not a hand-over but the one place with SeqCst: the orec CAS, the value
  and orec stores and `read_cell`'s loads.

ADR-015's visibility tests run in the soak. `Kernel-Tests.HandOverTest` covers four hand-overs:

- H1: owned words checked after parking on a future another worker settles and after a yield.
- H2: an owner checks its words while another process leads five collections through the new
  diagnostic `RuntimeDiagnostics collectGarbage`.
- H4: a claimed transfer unit is checked word by word and byte by byte.
- H6: a `LargePositiveInteger` and a 4096-byte `ByteArray` completed by a child arrive whole.

`Kernel-Tests.SharedCellLitmusTest` runs store buffering, message passing and IRIW on executor
workers: futures spin on a start cell so that they run at once. These join the Rust litmus tests
of `shared_cells.rs`, which run on raw worker threads. `mt-heap` has unit tests for the world
stop and for byte writes of two workers into one word.

**Shared storage (E.2).** `write_cell` is a real CAS:

1. `compare_exchange_slot` turns `Unlocked(v)` into `TxLocked(0)`.
2. The value is stored (SeqCst).
3. The orec becomes `Unlocked(max(GVC, v) + 1)` (SeqCst).

An ordinary writer holds a cell for two stores (`TxLocked(0)`), but under several workers the
operating system may preempt it between them. A waiter therefore spins 4096 times and then yields
its thread, up to 2²⁰ more times, before it answers `Locked`. The contended-writer test met that
case under load, while the earlier bounded spin alone failed the write. A transactional hold (M5)
gets the spin budget only. Ordinary writes never advance `GVC`.

`crates/mt-conformance/tests/shared_cells.rs` runs real threads over one shared heap, with
collections in between, and checks:

- contended writers get unique, per-cell increasing versions, and `GVC` stays unchanged;
- readers never see half of a two-cell update (the `x + y` invariant through the orec round
  trip);
- the SB, MP and IRIW litmus shapes never show a non-SC outcome.

The tests carry no `// conforms:`: no stage-1 or stage-2 row covers §3.3–3.4.

**Rooting bugs the shared heap exposed.** All three predate slice 2: a debug build of HEAD with GC
stress reproduces them.

- `processes_snapshot` answered a `nil` read before an allocation.
- `childCreate`'s safe-callable activation did not root the creator across its allocation.
- `transferReceiverCreate` read the outcome symbols before allocating.

Two more were found the same way once the parallel executor ran under GC stress. In both, a debug
assertion fired; release builds behaved correctly.

- The live compiler (`mt_boot::live`, behind `Compiler evaluate:` and runtime class definitions)
  named worker 0 to the heap handle of whichever worker ran it. It now names the handle's own
  worker.
- Wakes inside settlement grew a worker's deque. They now go to the injection queue, as
  described under the deques above.

After the fixes, with a collection at every allocation (`MANYTALK_GC_STRESS=1`, debug build), the
Conformance packages and Examples-ProgrammingModel pass. At every fifth allocation every package
passes except Web-Server, Web-Assets, SUnit and System, which were not run because they take too
long. On the final code, every class of the soak selection also passes under the parallel
executor with a collection at every fifth allocation of each worker (debug build, 15 workers,
`ConformanceSchemasTest` three times). So does `manytalk build` at every seventh allocation, and
its image verifies.

**Tools and gates.**

- `manytalk test --filter` is repeatable: a test runs when it matches any filter.
- `MT_SOAK_SEEDS=N` makes the Rust rows run N seeds (`RowTest::run_seeds`; a deterministic body
  is repeated).
- `conformance_results.py --require-mode` takes a comma list. `reference,parallel` admits files of
  either mode and requires both modes to be present, so the worst-outcome rule makes the stage
  gate "both executors pass every row" — what "both modes must agree" asks.
- The stage-2 gate of `docs/maintain/conformance.md` is one command over the reference files and the soak
  files.

**The soak.** The soak passed on the ninth attempt. `manytalk test --parallel --seeds 1..1000` over the
selection of `docs/maintain/conformance.md` gave 168 tests: 161 passed, 0 failed, 0 errors and 7 skipped
(the fault-injection tests, which ran in the fault-injection build's soak). That is 168 000 runs
in 524 s on 15 workers, at load averages of 2.9 and 7.7 with other agents building. The eight
earlier attempts, and what each found or why it was stopped (the fixes are described above):

1. The half-published `Future` handle.
2. Every idle worker woken per push.
3. The lost wake of `Example05AwaitOutcome`, the false deadlocks after it, and 1.5 GB of retained
   processes.
4. Stopped to forget each test's own process.
5. The linear world tables.
6. Stopped when GC stress found the settlement wakes and the live compiler's worker.
7. Green; it was run again after the requeue wake and the idle slice changed scheduling.
8. `SchedulerTest >> testCancellationRunsTheCleanups` failed at seed 41: a test that cancelled
   before its task reached `ensure:`.

The gate `conformance_results.py build/results.json build/results-fi.json build/rust.json
build/results-soak.json build/results-fi-soak.json --stage 2 --require-mode reference,parallel
--require-soak 1000` passes. Every one of the 87 rows of stages 1–2 passes under both executors,
and every one of their 111 tests passed over 1000 seeds: the 3 Rust rows through `MT_SOAK_SEEDS`,
the 7 injection tests in the fault-injection build's soak.

**Left for M2's exit and after.**

- `Task priority:` / `taskPriority` and `execute:on:` (no band-change protocol, no second pool;
  the WS-F2 note stands).
- Parallel copying by the parked workers. Collection is single-threaded: the leader copies while
  the others spin.
- Batch stealing and bulk spawn.
- The Chase–Lev deque.
- Primitives bounded to about 10 µs between polls. Long primitives (large copies, big-integer
  arithmetic) still run unpolled and stretch a round.
- The `--heap-max` flag.
- Atomicity of code changes made of several primitives (a class definition): the
  structured-op lock of M7. Reflective snapshot primitives that read a method dictionary and
  then allocate may combine two versions of it.
- Model checks of the hand-over primitives (ADR-015 §6, a loom-style checker as a
  dev-dependency), and the §34.4 "ownership checks" measurement on the parallel executor.
- Filtering quiescence by affected principal.
- ADR-015's H3 visibility test (borrows arrive with stage 4) and H5 (actor turns, M3).
- Weak world tables. The logical sizes and the non-resumable exceptions still hold their objects,
  and M2 frees no region, so a long run keeps one small record per resize, reconstruction and
  child.
- A seed-dependent quantum in parallel mode, so that seeds vary the preemption points instead of
  only repeating.
- Timer precision in parallel mode (the 2 ms idle slice).
- Region-0 byte objects. Any process may write them (E.3), and `set_byte` keeps such writes
  atomic per word. The `bytes()` view of the primitives, however, assumes no concurrent writer
  while it is borrowed: a region-0 byte object written by one process while another reads it
  through the view is a data race until those reads copy word by word (or M5's shared-domain
  policy forbids the case).

## Implementation notes (merge of slice 2 with ADR-012 to ADR-015, integrator, 2026-10-18)

The parallel executor of slice 2 and the integration branch (WS-E's processes tool, ADR-012 to
ADR-015 and their implementations) met in one merge. Decisions beyond the textual resolution:

- **`Smalltalk at:put:`** keeps slice 2's shape and takes ADR-014 §3's meaning. The shape:
  prepare the binding and the larger tables, then re-read and change the table inside the
  code-modification world stop (ADR-015 H7). The meaning:
  - inside a transaction the call fails with `TransactionEffectError`;
  - a new binding is retagged 1 (sealed) before it is published;
  - an existing binding is rebound by the physical store `rebind`, which leaves it sealed;
  - both paths bump the code-modification epoch inside the stop.
- **Region 0 is accessed with sequentially consistent operations.** ADR-015 §1 classes
  `var` class variables with the shared cells, but slice 2 read and wrote region 0 with relaxed
  single-word atomics. Now these paths use `slot_seqcst` and `set_slot_seqcst`:
  - `read_slot` and `write_slot` on an `IMAGE_SHARED_TAG` object;
  - the interpreter's class-side-slot override.

  Sealed bindings (tag 1) keep plain loads. Orecs for these cells arrive with M5 (ADR-002 note).
- **Primitive count** 127 + 12 + 12: `transcriptTake`, `bindingsSeal`, `codeModificationState`
  and `collectGarbage` join the kernel table.
- **Two parallel-safety gaps found in review.** Neither comes from the merge, and no test runs
  either path concurrently. Both are open for the next slice:
  - **Symbol interning in the live compiler.** `mt_boot::live::LiveHeap::intern_symbol` inserts
    into the symbol table without the world's symbol lock, which the runtime's
    `Interpreter::intern` takes. A compilation on one worker, concurrent with interning on
    another, can lose or misplace a Symbol and so break symbol identity.
  - **Run-time value-class definition** (`valueClassDeclare`, which calls
    `mt_boot::define_value_class`).
    - *The race:* it appends to the superclass's and the metaclass's `SUBCLASSES` and grows the
      `CLASS_TABLE` special array with plain stores, outside a world stop and without a
      definition lock. Two concurrent definitions can lose a subclass entry, and a reflective
      reader on another worker relies on address dependency to see the grown arrays.
    - *The fix:* it joins the code-modification world stop as `addSelector:withMethod:` did:
      allocate first, then publish inside the stop.
  - Both are closed by M2's exit (WS-A3; "Implementation notes (M2 exit)" below), with tests
    that run the two paths concurrently in the soak.
- **Verification of the merged tree:** `scripts/check.sh` green; the whole suite 533 tests, 526
  passing, 7 skipped under each executor (76 s reference, 78 s parallel on 15 workers); the
  fault-injection build 7 of 7; the Rust rows 3 of 3; the soak 170 tests over seeds 1..1000 with 163
  passed and the 7 injection tests skipped (519 s, peak resident 351 MB), its fault-injection half 7
  of 7 and the Rust rows over 1000 seeds; the one-command gate (`--stage 2 --require-mode
  reference,parallel --require-soak 1000`) passes all 87 rows; `stage2_plan.py --check`,
  `conformance_sync.py --check`, `manytalk verify`, `manytalk lint` and `manytalk convert` (nothing
  to change) agree; the browser checks pass on one tab and on two (the second answered in 15 ms
  while the first evaluated for 3.4 s). The boot phase seals 236 of 236 class sides, 4 of 6 class
  variables and 239 of 239 globals.

## Implementation notes (M2 exit, WS-A3, 2026-10-18)

M2's exit needed three things: short futures that scale, `Task priority:` with pools, and the
parallel safety of the code paths that change runtime tables. The measurements are in Evidence
("M2 exit measurements"). Reference mode is unchanged: `manytalk test --filter Scheduler --seed
7` prints the same checkpoint trace as before, and the suite's counts changed only by the new
tests. Where the code departs from the record, the departure and its reason:

**Short futures: what the profile showed.** The slice-2 program on 15 workers spent 97 % of its
samples waiting for locks or for work, and less than 3 % interpreting. In order of cost:

- *The idle protocol.* Idle workers slept on one condition variable under the injection queue's
  mutex. Every woken worker took that mutex again and locked every deque to test for work.
- *Steals.* A thief locked every victim's deque in turn and took one task. It checked the
  task's pool through the global slot table while it held the victim's lock.
- *Wakes.* Every child's settlement woke every idle worker (`notify_all`), and every spawn took
  the injection queue's lock to reserve capacity.
- *The host.* Worker 0 ran the deadlock report, which locks every queue, before every idle wait.

Once those were gone, global locks that every child creation and settlement took became the
limit: the ledger's three slab mutexes, the checkpoint lock of `#childAccepted`, and — slice 2's
one per-allocation shared lock — the heap's worker-slot `RwLock`, read inside the TLAB size
computation at every allocation. The chunk table's lock at every idle wait came last.

**Short futures: what changed** (parallel mode; the reference paths are untouched).

- *Slot table.* 64 shards of hash maps instead of one `RwLock<Vec>`. A lookup read-locks one
  shard, and a forgotten slot leaves no entry, so a long run keeps only its live processes.
- *Run queues.* Each deque and each injection queue mirrors its length in an atomic that the
  lock guard rewrites on release (sequentially consistent). Thieves and idle workers read
  emptiness without locking.
- *Batch stealing* (Evidence: "half the victim's queue"). A thief `try_lock`s the first
  non-empty deque of its pool from a rotating start and takes its front half — the oldest work,
  highest band first. It runs the first process and keeps the rest, in order, in its own deque.
  The owner keeps popping its front, so each deque stays FIFO per band (§27.2).
- *Spawning into idle workers* (Evidence: "bulk spawn into the stealers' deques or the
  injector"). Smalltalk creates futures one at a time, so there is no batch to hand over; the
  departure is that each child is placed on its own. It goes straight into the deque of a
  **spinning** idle worker of its pool, claimed by clearing that worker's idle bit, so nobody
  has to steal it and nobody has to be woken. Without a spinner it goes to the pool's injection
  queue, or to the creator's own deque when the injection queue's lock is contended. The
  creator's own deque therefore stays empty and its quantum can run on.
- *Injection queues.* One per pool. A worker takes one process and a share of the rest (length
  over the pool's workers), and every eighth pick looks at the injection queue before its own
  deque, so a worker whose deque never empties still serves it (§27.2 across queues).
  Since 0.10.0 the same pick looks at the deques of the workers that wait in a host call (the
  amendment "A host call and the queue behind its caller").
- *Idle protocol.* An idle worker sets its bit and polls for up to 512 rounds, yielding every
  64. At most four workers of a pool poll at once. Then it parks on its own thread for the 2 ms
  slice in which timers fire. A push claims one idle worker and unparks it if it sleeps — one
  wake per push, and none while a worker of the pool polls, since a polling worker finds the
  process itself. The last poller to find work wakes a successor, so the next push meets a
  poller instead of paying a wake. A worker that slept a whole slice unclaimed sleeps at once
  next time. *Lost wakes:* the announcement and the queue lengths are sequentially consistent
  (a Dekker pair), as are the claim and the sleeping flag. Either the worker's last look sees
  the pushed process, or the pusher sees the worker and claims it, and an unpark before the park
  makes the park return at once. The slice-2 protections (`wake_pending` left set in parallel
  mode, endpoint waiters registered only on `Pending`, deferred claimer wakes) are kept.
- *Run on.* A process whose quantum ended runs on, up to 64 quanta, while its worker's deque is
  empty and the injection queue is empty or has an idle taker
  (`Scheduler::may_run_on`). Requeueing it would only expose it to a thief.
- *Fewer wakes and checks.* A child's settlement wakes nobody; only a host process's settlement
  or quiescence (no live process left) rouses the idle workers. Timers and parked settlements
  are counted in atomics, so the executor's every pick takes no lock when there are none. The
  host suspects a deadlock only after an idle slice brought no work.
- *Checkpoints.* Without an installed script, a checkpoint pass in parallel mode records its
  arrival — an epoch per name — and its trace entry, timestamped, in the passing worker's own
  log. It takes no shared lock. `Checkpoint await:` counts itself before it looks for the
  arrival, and a pass looks for awaiters after it records, so either the awaiter sees the
  arrival or the pass takes the lock and wakes it. `checkpointTrace` merges the logs by time.
  Reference mode keeps the one locked trace.
- *Ledger.* Child records live in 16 shards, each behind its own lock. A `ChildIdx` slot is
  `local · 16 + shard`, and a thread reserves round the shards from an offset of its own.
  Admission is a compare-exchange on atomic "live plus reserved" counts against the capacities,
  so `live + reserved <= capacity` holds without a lock. The attempt log of `Ledger::check` is
  kept in the fault-injection build or when a test switches it on (G requirement 3: no shared
  per-admission structure on the production path). The endpoint sweep of a settlement is
  skipped while no endpoint exists. `settlement_barrier` takes every shard's lock once.
- *Heap.* The worker count is an atomic, and the TLAB size is computed on the slow path only;
  the fast path reads no shared state. A worker publishes its TLAB top into the chunk table only
  when it changed. The copy is single-threaded and stops everyone, and under N allocating
  workers a fixed threshold made collection N times as frequent. So with several workers a
  collection that a full space forced also doubles the threshold when the mutators ran for less
  than eight pauses since the previous collection — up to the initial threshold times the number
  of workers, one worker's budget each (8 MB per worker by default). A requested collection
  (`collectGarbage`, the stress mode, an image save) never grows it by time, and one worker
  keeps the space-based rule alone, so reference mode collects where it always did. *A defect
  the soak found:* a first version had neither the cause nor the bound, and `HandOverTest`'s
  explicit collections, run back to back, read as pressure: the threshold doubled up to the
  2 GB reservation and the 1000-seed soak peaked at 4.1 GB resident. With both, a 300-seed
  soak peaks at 102 MB, and the 1000-seed soak's figure is in Evidence.
- *Executor.* A process carries `hosted`, `marked_running` and `transfer_endpoint`, so its
  settlement looks up no shared table for them (`World.hosted` is gone).

**Chase–Lev: not adopted.** The record makes it conditional on the mutex being the limit once
batch stealing and bulk spawn are in. It is not: profiled on 15 workers creating futures in
parallel, the deque and injection-queue locks account for about 1 % of the workers' samples.
The dispatch loop takes 78 %; the shared costs that remain are the single-threaded collection
(7 % parked at safepoints), the ledger's child shards (3 %) and the authority tables' lock,
which every child's region creation takes for writing and boundary validation for reading
(2 %). ADR-007 stays unchanged.

**Short futures: the goal.** It is met for bodies of 100 µs and more, and short bodies scale
once creation is parallel; it is not met for the slice-2 program's 10 µs and 1 µs rows. On 15
workers, 1 ms futures went from 11.1× to 12.0× and 100 µs futures from 5.9× to 10.3×. The
single-producer 10 µs futures no longer collapse — 2.4× on 4 workers, 2.0× on 15, where slice 2
fell to 0.26× — but they do not scale with the worker count either, and 1 µs futures stay at
0.3×. That program has one producer, which creates, awaits and sums every future itself: about
5 µs of its own time per future on 15 workers. A 10 µs body therefore keeps about two other
workers busy whatever their number, and a 1 µs body less than one. Created by 20 producers, the
same 10 µs bodies reach 6.1× on 15 workers (1.6× before) and 1 µs bodies 1.1× (0.21×).
What bounds those is the cost of a future itself — about 3.9 µs of overhead per future on one
worker, unchanged by this work — and the extra CPU time the same work takes on 15 workers, not
the scheduler. The figures are in Evidence ("M2 exit measurements"). Reaching the spike's
12–14× for 10 µs bodies would need a future that costs well under a microsecond, which is
interpreter and primitive work beyond M2's exit (a question for the administrator).

**`Task priority:` (C.4 `taskPriority`, `taskSetPriority`; §6.2, §6.6, §8.11.6).**

- A base priority is a band: 0 low, 1 normal, 2 high. A child inherits its creator's band
  (§6.2); slice 1 put every child in band 1.
- The `Task` handle records its permission. `PERMISSIONS` holds `PERMISSION_PRIORITY`,
  `PRIORITY_RANGE` is `#(0 2)`, and a new slot `task_object.PRIORITY` holds the band.
  `RUNTIME_LAYOUT_VERSION` stays 2: a `Task` is owner-bound, so no global, class-side variable
  or shared cell may hold one (E.3), and no image contains one (ADR-005 note).
- `priority:` checks, in order, before any effect: the principal (`OwnershipError`, §8.11.8),
  a transaction (`TransactionEffectError`, §8.11.6), the permission (`OwnershipError`) and the
  range (`InvalidPriority`).
- It then changes the ledger record's `base_priority`, the scheduler slot and the handle's
  `PRIORITY` together. Once the task's outcome is observable — the observation's `STATE` read
  with acquire — `priority:` is a no-op for the principal, as cancelling a terminal target is
  (§8.11.4), and `priority` keeps answering the band the task ran with.
- *The band-change protocol* is `Scheduler::set_band`. The slot's band is stored (sequentially
  consistent) and every push reads it. A queued process moves into the new band of its queue at
  the back: the queue its slot's `queue_at` names, or the one queue in reference mode. A
  waiting process is queued in the new band when woken; a running one when it next yields or
  parks. A push that read the old band meanwhile relocates the process itself. A batch steal
  places each stolen process by its slot's current band, and a steal or a help records the new
  queue before it reads the band, so a change made while the process is in transit is relocated
  at once rather than at the process's next push (integrator review). Base priority affects
  latency only:
  the weighted round-robin serves every band (§27.2), and settlement waits for no band.
- `Process >> priority` answers the band the scheduler holds. A child's `Process` object keeps
  the band it was created with in `BAND`, since the principal never writes another process's
  objects (ADR-015 §5).
- *Tests.* `Kernel-Tests.TaskSchedulingTest` (9 tests, both executors, also with a secondary
  pool) covers inheritance; a waiting, a queued and a running child changing band; a grandchild
  inheriting a changed band; the range; terminal tasks; and the pools. The reference executor
  shows the band order deterministically in `mt-interp`'s
  `base_priority_orders_the_bands_in_reference_mode`: two equal loops, one lowered to 0 and one
  raised to 2, finish high band first under seeds 1 to 20, and swapping the priorities swaps
  the order. `a_queued_task_moves_into_its_new_band` covers a child that has never run. The
  scheduler's own tests cover relocation in both modes. No test asserts an order under the
  parallel executor, where two bands run at once on different workers.

**Pools (H.1, §6.6, §27.1–27.4).**

- `Task execute:on:` and `execute:on:under:` take `#default` or `#secondary`; without `on:` a
  child keeps its creator's pool (§6.2). A pool without workers, or another designator, is
  refused with `InvalidArgument` before anything is created (§27.4: an unsatisfiable pool
  configuration is rejected, never silently accepted).
- `RuntimeDiagnostics processes` reports each process's pool as a seventh element.
- *How the secondary pool gets its workers* is a decision the record left open. It is made as
  the smallest one the specification allows, and is a question for the administrator:
  `--secondary-pool N` starts N worker threads of its own beside the default pool's N (ADR-003: "one
  default pool of cores − 1 workers plus a flag-configured second pool"). They have their own deques
  and their own injection queue, so eligibility is structural: a default worker never holds a
  secondary process, and helping is pool-checked. The reference executor's one worker serves every
  pool; a single physical worker is eligible for both, which keeps the pool's service promise.
- A `Pool` class with a creation protocol still waits for M4's task scopes.

**Parallel safety of the code paths that change runtime tables.**

- *Symbols.* The symbol-table lock moved from `World` to `SharedHeap::symbols_lock`, below both
  crates that intern. `Interpreter::intern` and `mt_boot::LiveHeap::intern_symbol` look up and
  insert under it. Neither holds it across an allocation: the Symbol is allocated first (and a
  doubled table, outside the lock, when the table is full), and under the lock the table is
  searched again — a Symbol another worker interned meanwhile wins — and changed in place.
  Every lookup (`find_symbol`, `symbol_named`, the live compiler's search) takes the lock too,
  so none sees entries half shifted. The interpreter's lookup and insertion point are binary
  searches now, as the live compiler's were: slice 2 scanned the table linearly without the
  lock, and a linear scan under the lock would have serialized every worker's `asSymbol` for the
  length of the table.
- *Run-time value classes.* `mt_boot::define_value_class` creates the records, the class and
  metaclass objects and the descriptor, and publishes nothing. The `valueClassDeclare` primitive
  publishes them as a code modification (`publish_new_class`, H7): it allocates the larger
  `SUBCLASSES` arrays of the superclass and its metaclass, and a larger `CLASS_TABLE` when
  needed. With the world stopped it re-reads the current arrays, copies and extends them,
  publishes them and advances the code-modification epoch. A preparation another definition
  made stale is made again.
- *The audit.* Every other primitive and host path that writes a runtime-shared table:
  - global bindings and the globals table: `globalAtPut`, inside the stop since slice 2;
  - method dictionaries: `behaviorInstallMethod` and `behaviorRemoveSelector`, also inside it;
  - the sealing of bindings (`bindingsSeal`): it retags headers, which ADR-015 §5.2 confines to
    handshake rounds, so it now runs inside a world stop too, although only the
    single-worker boot phase calls it;
  - class records in the heap's `ClassTable`: append-only under its definition mutex; only a
    record not yet published is ever set;
  - value descriptors: fresh objects with domain ids from an atomic generator;
  - escape schemas: frozen at boot, no run-time writer;
  - the `World`: every field behind its lock or an atomic.

  No other path writes a table another worker reads. One diagnostic read is recorded, not
  changed: `processesSnapshot` reads another process's `NAME` slot as one word (benign), and the
  name may be a String that process owns.
- *Tests.* `Kernel-Tests.RuntimeTablesTest` (3 tests, in the soak) interns fresh names from
  several processes through `asSymbol` and `Compiler evaluate:` at once and checks one identity
  per name. It defines value classes concurrently and checks `subclasses`, the metaclasses and
  the class table, through the new diagnostic `RuntimeDiagnostics classTableIncludes:`
  (primitive `classTableIncludes`, kernel table 128 + 12 + 12). A third test mixes both. Built
  with the slice-2 binary, the same tests fail within the first seeds ("the selector is not
  interned").

**Integrator verification of main** (WS-A3's commit, the band-change fix of the review and the
merge of ADR-016, 2026-10-18): `scripts/check.sh` green; the whole suite 545 tests, 538 passing,
7 skipped under each executor (81 s each, the parallel one on 15 workers); `manytalk test
--filter Scheduler --seed 7` prints the same checkpoint trace as the binary of c6fc730; the
fault-injection build 7 of 7, also over 1000 seeds; the Rust rows 3 of 3; the soak 182 tests
over seeds 1..1000, 175 passing and 7 skipped, in 521 s with a peak resident size of 332 MB
(1742 s user and 62 s system time — system time fell from 21 % of the CPU time in slice 2's
soak to 3.5 %; load average 3.6 at the start, 6.7 at the end); the gate `--require-mode
reference,parallel --require-soak 1000` 87 of 87 rows, `stage2_plan --check` and
`conformance_sync --check` clean; `build`, `verify`, `lint` and `convert` report nothing to
change; both browser checks pass on a private server (the second tab answered in 7 ms while the
first evaluated for 3.5 s).

## The administrator's decisions at M2's close (2026-10-18)

The administrator accepted the integrator's recommendations on the five questions of the M2 exit
notes.

1. **The exit criterion for futures** is met as restated: futures scale on 16 cores for bodies of
   100 µs and more (10.3× and 12.0× on 15 workers) and for 10 µs bodies created by several
   processes (6.1× with 20 producers). Short futures that one process creates one at a time are
   bounded by the cost of a future — about 3.9 µs of overhead, and about 5 µs of the creator's
   own time per future on 15 workers — not by the scheduler. Making futures cheaper moves to M4,
   whose parallel collections create many children in one step: bulk creation inside
   `parallelCollect:` and `parallelDo:`, and a cheaper `childCreate` (its capture and boundary
   work, the per-child ledger reservation, the authority tables' lock). M4's exit demo takes
   over the 10 µs granularity. M2 is closed.
2. **The secondary pool keeps workers of its own.** `--secondary-pool N` adds N threads beside
   the default pool's; nothing is taken from the default pool.
3. **A `Task`'s priority range stays all three bands.** §8.11.6 asks only that the handle
   records an accepted range and checks it. Base priority affects latency only (§27.2); whether
   a band is reserved for system services is revisited with M3's service actors.
   *Decided at ADR-017's acceptance (2026-10-18, roadmap D17):* no band is reserved; the
   `Transcript`, `SystemChangeNotifier` and listener actors run in the default band.
4. **The processes tool shows each process's pool** (`pool` in the rows of `diag.processes`,
   `ToolSession >> describeProcessRow:`, a Pool column in `<mt-processes>`; ADR-008 note), and
   the `manytalk test` summary reports a secondary pool's workers apart from the default
   pool's ("3 workers + 2 in the secondary pool").
5. **`Task execute:on:under:` keeps its keyword order.** The plan comes last, as in
   `execute:transferTo:under:` and `futureTransferTo:under:` (ADR-013).

## Amendment (ADR-018, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed) amends this record: **cheaper futures** are delivered
by its G (runtime-protected `Process` objects, lazy and retired regions, drivers); the question of
a **cache of boundary verdicts** assigned to M4 is answered by its G.4 (not built unless the exit
profile shows the walk above 5 %); **independent children take a snapshot of the creator's dynamic
bindings** like structured ones (E.9, the inheritable bindings: those whose values may cross).
Built in slice M4.0 (2026-10-18): the ledger's `ScopeIdx` placeholder is replaced by
`mt_core::ScopeIdx` (A.1); and **C.3's packed minimal failure record drops its origin**, which
moves to an `ORIGIN` slot beside each handle's outcome slot (`future_object`, `transfer_receiver`,
`scoped_result`): settlement writes it with the outcome, before the state's release store, without
allocating, and the first observation's materialisation reads it, because a 48-bit pid at bit 24
would need 72 bits where a SmallInteger holds 62. `FailureDescription of:` answers the 24-bit form,
its origin being the caller.

*WS-C5 (round 2, 2026-10-18; ADR-018 "Implementation notes (WS-C5)").* D.2's `Violation` gains
`PlanUnderLease`, a reporting variant: a store under a lease (`Recipient::Owner`, ADR-018 B.4 step
5) of a `CapturePlan`, `BorrowRequest` or `AllocationRequest` that the walk refuses answers it in
place of the walk's violation, so the `BoundaryViolation` says to assemble the plan outside the
lease selection; the verdict is unchanged. `BoundaryKinds` lists the two request classes from the
well-known classes and `CapturePlan` by name (`add_plan_element`), as it lists `RegionControl`.

## Fix notes (WS-K3, M4): sleeps under `manytalk serve` and `manytalk run` (2026-10-18)

WS-E5 found that `SystemClock sleepMillis:` under `manytalk serve` could last until the server
stopped (ADR-008 notes "M4, the region and lease inspector"; ADR-018 K's notes). A.1's clock rule
was the cause. The clock is now the command's choice: the virtual clock stays the test device of
`manytalk test`, and `manytalk run` and `manytalk serve` sleep on the monotonic clock, as the
parallel executor always has.

### Evidence

- **`serve`** (0c83ac7, release build; `manytalk serve --port 8793 < /dev/null`, two WebSockets).
  The evaluation `| t | t := SystemClock monotonicMillis. Task execute: [ SystemClock
  sleepMillis: 200. Transcript show: 'slept ', (SystemClock monotonicMillis - t) printString ].
  'forked'` answered at once, and the task wrote nothing within 10 s. An evaluation sleeping
  200 ms itself did not answer within 10 s. With `--parallel` both took about 0.2 s (`slept 200`).
- **`run`**. A 1000 ms sleep measured 0 ms on the monotonic clock (the whole command took 7 ms);
  a future's 500 ms sleep measured 0 ms too. With `--parallel`: 1000 ms and 499 ms.

### Cause

The executor (`run_one`) advances the virtual clock to the earliest deadline only when nothing
is runnable **and no service operation is pending** (`Scheduler::advance_to_next_timer`, slice 1
notes). A service completion is an external event that the virtual clock cannot order against,
so a sleep waits for every pending operation.

`manytalk serve`'s listener actor waits for connections in 250 ms `netAccept` slices (ADR-017 J),
and every connection task polls `netRead`. So whenever nothing was runnable, an operation was
pending: the clock never moved, and every sleep in a served image waited for the server's end.
The runtime had made the sleeper depend on unrelated processes: the kind of runtime-created
obstruction §27.4 rules out.

`manytalk run` met the opposite surprise. With nothing pending, a sleep jumped the clock and
returned at once. The parallel executor was never affected: its clock is monotonic (A.2).

### The rule per command

| Command | Executor | Sleeps end |
|---|---|---|
| `manytalk test` | reference | on the virtual clock (unchanged): once nothing else can run and no service operation is pending |
| `manytalk build` (boot phase, drain) | reference | on the virtual clock (unchanged) |
| `manytalk run`, `manytalk serve` | reference | on the monotonic clock (new): after their duration in real time, whatever else is runnable or pending |
| any command with `--parallel` or `--workers N` | parallel | on the monotonic clock (unchanged) |

Reading a clock is an external input (§30.1), and replay need not reproduce timing (§32). So the
clock that measures a sleep is the host's choice, not the program's.

- **The virtual clock** is a test device. A test's interleaving, sleeps included, is a function
  of its seed, and a test never waits for a sleep.
- **The monotonic clock** serves a user: a command asked for 200 ms waits 200 ms. `manytalk run`
  still draws every scheduling decision from its seed, so a program that does not sleep replays
  exactly as before. In one that sleeps, where a sleep ends follows real time, as under
  `--parallel`, and the decisions after it may differ from run to run.
- **The rejected alternative** was a virtual clock that catches up with the monotonic one while
  services are pending. It would still end `run`'s sleeps at once when nothing is pending. It
  would also keep nothing deterministic for `serve`, whose service completions are not.

No flag selects the clock (question 2 for the administrator).

### Fix

- **`mt_sched::Clock`** (`Virtual`, `Monotonic`), with `Scheduler::with_clock` and `clock`.
  Reference mode starts on the virtual clock. Parallel mode stays on the monotonic clock whatever
  is asked.
- **Reading the clock.** `now` and `deadline_in` read the chosen clock. On the monotonic clock,
  `deadline_in` rounds the current millisecond up, so a sleep never ends before its duration has
  passed. This holds under either executor; before, a sleep could end up to 1 ms early.
- **The idle wait.** `Scheduler::until_next_timer` answers the time to the earliest deadline on
  the monotonic clock. The reference executor's idle wait (`IDLE_SLICE`, 20 ms, cut short by a
  service completion) ends there instead of up to a slice later. In a release build, a sleep of
  5 to 300 ms with nothing else to run ended about 1 to 2 ms after its duration, the rounding
  included; the operating system's timer slack adds more under load. `advance_to_next_timer`
  answers `false` on the monotonic clock (before: in parallel mode). The parallel executor's
  2 ms idle slices are unchanged.
- **The commands.** `manytalk::session::RuntimeOptions::clock` defaults to the virtual clock and
  is applied by `Session::over_with`. `run` and `serve` choose `Clock::Monotonic`; `test` and the
  boot phase keep the default.

### Not changed

- **`manytalk test`, byte for byte.** The whole suite's output under the reference executor
  equals 0c83ac7's except for the elapsed time. `--filter Scheduler --seed 7` prints the same
  checkpoint trace, `#(#childAccepted #seededLeft #childAccepted #awaitOutcomeParked
  #seededRight)`. The virtual clock's coupling of sleeps to pending services stays a property of
  `manytalk test` until M10's replay records service completions (open question "Deterministic
  service completions in reference mode").
- **Deadlock reports.** A deadlock is reported only once no timer is pending, as before. A timer
  outlives a sleep that ended otherwise (a cancellation delivered at its park). Under `run`, as
  under `--parallel` before, a deadlock beside a sleep cancelled with 3 s left is therefore
  reported 3 s later (measured; question 1 for the administrator). The virtual clock jumps over such
  a timer at once.
- **A clean stop of `serve`.** A task that an evaluation left sleeping no longer finishes at once
  after the stop: it is abandoned when the grace period (5 s) ends.

### Tests

- **`mt-sched`.** `sleeps_run_on_the_monotonic_clock_when_the_host_chooses_it`: a 200 ms sleep
  with no jump and no early end, `until_next_timer`, and parallel mode keeping its clock. The
  virtual-clock test now also checks the default clock.
- **`mt-interp/tests/executor.rs`.** `a_pending_service_holds_a_virtual_sleep_but_not_a_monotonic_one`
  is the reproduction: a 100 ms sleep beside an accept pending for 800 ms times out after 500 ms
  on the virtual clock and ends after its 100 ms on the monotonic one.
  `a_sleep_on_the_monotonic_clock_lasts_its_duration` sleeps 300 ms with nothing else to run and
  checks that two 200 ms futures overlap.
- **`crates/manytalk/tests/serve.rs`.** In `a_forked_sleep_ends_in_real_time_while_the_listener_waits`,
  a task forked from the workspace sleeps 200 ms and writes after 200–5000 ms while the listener
  waits, and a sleeping evaluation answers after its sleep. With `serve` put back on the virtual
  clock, the test fails after 20 s.
- **`crates/manytalk/tests/run.rs`.** `sleeps_last_their_duration_in_real_time`: a 300 ms sleep
  and a future's 200 ms sleep, under both executors.
- **`manytalk`'s session unit test.** The virtual clock is the default of `RuntimeOptions`.

### Verification

On the final code (2026-10-18): `scripts/check.sh` green. The whole suite has 852 tests, 774
passing and 78 skipped, under `manytalk test` (release build, 1.7 s) and under `manytalk test
--parallel` (1.9 s). The reference run's output equals 0c83ac7's but for the elapsed time, and so
does `manytalk test --filter Scheduler --seed 7`'s. `cargo test -p manytalk --test serve` passes
its 9 tests and `--test run` its 13. The reproduction against the fixed binary: the forked task
wrote `slept 203` after 0.22 s, the sleeping evaluation answered `206` after 0.21 s, and `manytalk
run` measured 1006 ms for a 1000 ms sleep (1000 ms with `--parallel`). No browser check was
needed: the page is unchanged.

### Questions for the administrator

1. **Cancelled sleeps.** Should a sleep that ends otherwise (a cancellation at its park) drop its
   timer, so that a deadlock beside it is reported at once on every clock? This needs a
   generation check when the timer fires, or a removal from the heap.
2. **A clock flag.** Should `manytalk run` offer the virtual clock (`--virtual-clock`), so that a
   program that sleeps replays its whole interleaving from its seed, as under `manytalk test`?

*Decided at ADR-018's acceptance review (2026-10-19; roadmap D18):* a cancelled sleep will drop
its timer in a later small fix; `manytalk run` gets no virtual-clock flag.

### Note (2026-11-04; ADR-026 B.4, the administrator's decision D62; slice WS-N3.2): sleeps on Windows

Windows ends the standard library's `park_timeout` and `Condvar::wait_timeout` on its 15.6 ms
tick, so a sleep on the monotonic clock ended up to a tick late there: the parallel executor's idle
workers park for their 2 ms slice and the reference executor's idle wait for the time to the
earliest deadline, and both waits ended on the tick (ADR-024 B.8). On Windows a sleep now ends
through the scheduler's timer thread: a scheduler shared through `Scheduler::shared`, as every
session's is, starts one thread at the first `Sleep` deadline a park registers on the monotonic
clock, which waits on a high-resolution waitable timer (`mt_platform::HighResolutionTimer`) for the
earliest pending deadline and fires the due timers itself; a park whose deadline comes before every
pending one signals it, and the scheduler's drop ends and joins it. The rule per command above is
unchanged — the virtual clock starts no thread —, and so are the idle waits, which end on the tick
as before. Two rules of these notes extend to the thread, which hands its timers over as the
blocking-service pool hands over its completions:

- *WS-K5*: its wake of a sleeper leaves `wake_pending` (`WokenBy::TimerThread`), as a completion's
  does, since it too can meet a process between its park's publication of `Waiting` and the park's
  look at the flag;
- *WS-K4*: a timer it has taken counts as pending until its process is queued
  (`Scheduler::pending_timers`), and on Windows the deadlock report reads the timers, like the
  services, before the run queues; between the wake's transition and its push the reference
  executor would otherwise see the sleeper neither waiting, nor queued, nor behind a timer, and
  report a process parked beside it as a deadlock.

## Amendment (M4 close, 2026-10-19): the handshake's waits yield after spinning

*Accepted with ADR-018 at its acceptance review (2026-10-19; roadmap D18).*

A.2's waiters — a worker parked at a safepoint until the round's release, the leader until every
other worker is parked and again until each has left `PARKED`, a requester until it may lead, an
idle worker until no leader holds it — spin 256 looks (`mt_heap::handshake::Backoff::SPINS`)
and then yield their thread between looks; nobody sleeps. A round still completes within the spin
on a machine where every worker has a core, so the Evidence's latency holds; on one with more
runnable threads than cores the yield lets the thread a round waits for back onto a core, where
fourteen spinning waiters kept it off before (ADR-018 "Implementation notes (integrator, M4
close)": a test that stops the world for every claim ran six times slower under 32 busy loops and
timed out now and then, two soaks at once stalled). The idle loop and the versioned cell's hold
wait yield the same way.

## Amendment (2026-10-19): observing a cancelled producer

Status: Accepted as built (the administrator's approval 2026-10-19: "D25, D26, ADR-011-A11 and ADR-018-A12 approved"), its implementation notes part of
the record. Built as the integrator's slice A11 after the administrator's review of cancellation
contagion (2026-10-19) and the Foundation revision drafted with it, which the administrator approved
(2026-10-19: "Foundation amendments approved"; §4.19.3, §8.8, §9.3, §9.8.1; §34.3 F-34.3-213 and
F-34.3-214).

**Context.** C.4 and F.3 delivered a cancelled producer to whoever observed it with `value`,
`join` or `claim` as outcome-mediated cancellation (§8.8): `Pending::Terminate(Cancelled)` in the
observer, which no handler could stop. The observer's cancellation domain is independent of the
producer's (§8.6), so this made cancellation contagious — the holder of a task's cancellation
capability could cancel every process that observed the task, and each cancelled observer
cancelled its own observers in turn — while `awaitOutcome`, the only escape, had to be used by
every library on the way. F-34.3-067's test showed it: a task nobody cancelled ended cancelled
because one callback of its `parallelCollect:` observed a cancelled future.

**Decision.**

- `value`, `join` and `result` of a `Future` (and so `Task >> join` and actor-request futures)
  and `TransferReceiver >> claim` on a cancelled producer signal `ProducerCancelled`, an ordinary
  non-resumable `Error` of `Kernel-Concurrency` carrying the producer's `CancellationDescription`
  (the description `awaitOutcome` answers, one identity, §9.8.4) in `cancellationDescription`,
  with a typed escape schema (`#cancellationDescription : #survivingReference`). Handlers may
  handle it; unhandled, it fails the observer like any failure, so the observer's observers see
  a failure — the typed `ProducerCancelled` again — and never a cancellation it did not receive.
- `Future >> exception` answers a fresh `ProducerCancelled` without signalling it.
- The observer's own cancellation comes first: when it is pending and deliverable as the
  observer finds its producer cancelled (`Process::accept_cancellation`), it is delivered as
  cancellation (`Pending::Terminate(Cancelled)`) instead of the condition — the case where both
  were cancelled, and the wake-up race after the producer's settlement.
- The class is looked up by name, as `TransferAbandoned` is (`futures::producer_cancelled_on`), so
  the runtime layout keeps version 6 and the well-known classes stay 73.
- Unchanged: `awaitOutcome` (§9.8), scope joins and the cancellation-only settlement of
  structured operations (§8.9, ADR-018 E–F), which keep outcome-mediated cancellation: in the
  baseline a structured child is cancelled only through its operation's own propagation, so that
  cancellation belongs to the invoker's own domain.

**Consequences.** A cancelled dependency is a recoverable failure for its observers: a library's
`value` no longer cancels its caller, and a supervisor may still use `awaitOutcome` for data. A
callback that observes a cancelled future fails its operation instead of cancelling it, so the
tests of the cancellation-only rows (F-34.3-068 to F-34.3-070, F-34.3-077 and their kernel
counterparts) cancel the invoker itself while a callback holds, and F-34.3-067, F-34.3-193 and
`TestRunnerTest` expect the condition. Observers that wanted the old propagation cancel what they
hold a capability for in a handler.

**Verification** (slice A11, 2026-10-19; the M4 Max, other sessions open). The whole suite is 909
tests, 881 passing and 28 skipped, under each executor, all 909 passing in the fault-injection
build. The stage-4 gate: the soak selection — 520 tests, 492 passing and 28 skipped — passed 1000
parallel seeds in 854 s; the fault-injection build's 78 tests passed 1000 seeds in 46 s; the Rust
rows passed with `MT_SOAK_SEEDS=1000`. The gate passed with all 184 rows of stages 1 to 4 and was
ingested (F-34.3-213 and F-34.3-214 `passing`). The changed suites pass under
`MANYTALK_GC_STRESS` 3 and 7, and the seed-7 scheduler trace is unchanged. A first gate run met
two problems outside this slice: F-34.3-211's test (slice A10) raced its own fork at 2 of 4000
parallel seeds and was fixed; and an abandoned endpoint record leaked once, as after the
specification's editorial revision. Two soaks since, the second with `MANYTALK_LEDGER_WATCH`
naming any test that leaves a record live, met no leak; its cause remains open. *Most likely
found in M8: "Fix notes (WS-K11, M8)" below.*

## Note (2026-10-19): collection cost under parallel execution (roadmap D31)

The Foundation's revision of 2026-10-19 adds §29.1: a stop-the-world pause grows with the live
heap and the root set, not with the workers, while collections grow more frequent with the
aggregate allocation rate, so collection bounds parallel speedup; runtime structures are roots
whose contribution should follow live obligations; §34.4 measures collection apart. For this
record's collector (the stop-the-world semispace copy above, one collector while the other workers
park: 80 MB live copied in 65 ms under 16 workers, the stop itself 4.9 µs):

- **Ledger roots followed the peak, not the live records.** `Ledger::trace_roots` visited every
  slot of every slab up to its high-water mark, free ones included: after a burst of 65 536
  children every later collection still walked 65 536 entries. *Done in slice A15 (2026-10-20):*
  `Slab` keeps a live bitmap — set by `insert` and `insert_taken`, cleared by `remove`, sized only
  by `ensure_capacity`, so acceptance and settlement still allocate nothing — and `iter`,
  `iter_mut`, `sweep` and with them the root trace of the child, endpoint, lease and scope slabs
  read one word per 64 slots and touch only live entries. Measured (release build, best of 50
  warm traces): after a burst of 65 536 children with 3 live, 34.5 µs → 0.42 µs, the same 6 oops;
  with 65 536 live, 108.8 µs → 106 µs. The actor table, at most `--ledger-actors` (4096) small
  slots, keeps its scan. Queued actor messages are roots too; the default mailbox bound (D30)
  bounds them per actor.
  *Corrected in slice A16 (2026-10-20, after a review of A15):* A15's walks tested every bit
  position of a word that held a record — 64 steps per such word —, so survivors scattered one per
  64 slots cost a trace what the full scan did, and its `sweep` made a dense sweep a fifth slower.
  The walks now step over set bits (`trailing_zeros`, then the lowest set bit cleared; `iter_mut`
  advances the entries iterator to each live slot in one step, a plain `next` within a dense run;
  `sweep` takes a full word's 64 slots in a straight run), `Ledger::scopes_owned_by` walks
  `live_slots`, and the tests bound the walks' steps (a test-only step counter: one step per live
  record, which a per-position loop or a full scan fails), where A15's test also passed on the
  code before it. Debug builds check that the bitmap counts the live records and that every marked
  slot holds one. Measured on a slab of 65 536 slots (release, warm, a walk that touches each
  record): 3 survivors clustered 36.5 µs before A15, 0.27 µs with A15, 0.46 µs now; 1 024
  survivors one per 64 slots 40.2 µs, 39.1 µs, 1.5 µs; random survivors alike; all 65 536 live
  52–55 µs, 55 µs, 57 µs. The endpoint table now counts its records' recipients per bucket of pids
  (the lease table's `HolderFilter`, ADR-018 G.4): an endpoint's recipient is the process that
  created it, so `abandon_endpoints_of` — every process settlement — skips the sweep when the
  settling pid receives none, where each member of a transfer collection swept every endpoint the
  collection held (quadratic in its size): `(1 to: 16384) asArray parallelCollectTransfer: [ :i |
  TransferResult build: [ Array with: i ] ]` takes 0.19 s on the reference executor, against
  0.49 s with A15 and 0.39 s before it.
- **Roots that still follow a peak** (recorded by the review of A15; for M7's §34.4 collection
  baseline): the actor table's trace scans its slots up to the high-water mark of the actors that
  existed at once (`ActorTable::trace`); `AuthorityTables::trace` iterates the `regions` map and
  the grant table its `by_lease` map, std `HashMap`s that keep their buckets after a burst's
  regions and grants retire; the scheduler's `trace_roots` collects the pids of its slot shards'
  maps, which keep theirs too. The review measured about 4.5 µs per collection for the regions
  map after a burst of 60 000 allocating futures (under 0.05 µs with no burst) and about 250 µs
  for an actor table whose high-water mark reached a million slots. Shrinking a sparse map at
  retirement, or a live bitmap like the ledger's, are the candidates.
- **Measurement.** Collection enters M7's §34.4 baseline: pause length against live heap, root
  set and worker count, frequency against the aggregate allocation rate.
- **A parallel copying collector** — work-stealing copy over the workers the stop already holds —
  is considered after M7, only if that baseline shows collection limiting speedup.

## Amendment (ADR-019: transactions over M2's machinery, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) amends this record:

- **A.1 and B.2**: a hold at a checkpoint that follows an effect — the six `#atomic…` checkpoints
  of a transaction's boundary — resumes the frame that arrived (`frame_checkpoint`) instead of
  re-sending, which would repeat the effect (ADR-019 P).
- **B.2 and B.3**: a FIFO access queue's entry leaves with its `AccessWait` frame on every exit, so
  "wakers never need to remove entries" holds for `WaitList`s only; a grant's return wakes the
  first access in the queue whose wait it has ended and the attempts that wait on the grant
  (ADR-019 I.2 with its amendment on the waiting accesses' turn, I.3).
- **"Quiescence (ADR-002)"**: for a registration or a grant over a shared region, the installation
  and the parked processes' flush run inside the round, before its release, instead of the flush
  after it (ADR-019 J.6).
- **E.2**: `wait_for_hold` waits for commits too (a transactional hold is one allocation-free
  step, D.6), and the reference executor never meets a hold. **E.3**: `global_binding { KEY,
  VALUE, OREC }` is built at layout version 7, WS-T2.0's measurement having taken D.1's fallback,
  while the other region-0 locations — `#globals` instances, objects the boot process allocated,
  class-side `var` slots — take striped orecs instead of E.3's plan.
- **F.2**: the encoder gains the abort-boundary recipient and copies values out of an aborted
  attempt (ADR-019 L.3); the reserved failure pool is one `TransactionFailure` per boundary,
  reserved at entry (L.7). **F.3**: the non-resumable record of a reconstruction gains a kind,
  `Reconstructed` or `Boundary`, so that resuming a boundary's reconstruction signals
  `TransactionBoundaryError` (L.5).

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* the binding's `OREC`
at layout version 7 (`Unlocked(0)` at creation, unread); the `AccessWait` frame and
`WaitReason::Access`; the signature of `Recipient::AbortBoundary` with interim verdicts; the fault
operations `AttemptEntry`, `FailureReconstruct` and `SharedRegionCreate`. The waits, the queues,
the install step, the encoder's recipient and the non-resumable kind are the streams' (WS-A9,
WS-T2, WS-X1).

## Fix notes (WS-K4, M5): the server's spurious deadlock exit (2026-10-21)

WS-E6.2 saw a throw-away `manytalk serve` exit on its own a few seconds after
`tools/browser_check.py --actor-cycle`, with `manytalk serve: deadlock: …`, while its listener
actor was alive and accepting (ADR-019 "Implementation notes (WS-E6.2)"). The check's doit leaves
two actors in a request cycle that no turn can leave (§15.9.1), by design. A.1 reports such work
parked for good only once nothing else can make progress, and `serve.rs` ends the server on a
report while the listener lives, on the rule that the listener's turn then waits on a service
operation. The rule held. The accounting under the report did not.

### Cause

A blocking-service operation completes on a thread of the pool (§27.1), which hands it over to
the scheduler (B.3). `Scheduler::service_completed` removed the operation's registration first.
Then it woke the process: the slot's transition to `Runnable`, then the push onto the run queue.
Between the removal and the push, the operation was not pending (`pending_services`) and its
process was not queued (`runnable_count`). And the reference executor's report skips a `Runnable`
slot: its worker asks between its own steps, and the report took no other thread into account.

The listener's accept completes every 250 ms, or at each connection. When it was the only
operation pending, a report inside that window saw nothing runnable, nothing pending and the
cycle's processes parked. It reported `deadlock: process 8 waiting on a future; process 9 waiting
on a future; wait chains: actor 'cycleA' (turn 8) waits for #ask: to 'cycleB' (active, turn 9);
…`, which names the cycle and not the listener. The report read the run queues before the
services, which left a second form of the same gap: a whole handover between the two reads was
seen by neither.

The parallel executor's report treats a `Runnable` or `Running` slot as progress (A.2). That closed
the main window there, but a narrow form remained. The confirming report could read a slot
`Waiting` just before the wake's transition, and the wake could take its wait edge before the
report locked the process. The report would then list it as `parked`.

A served image is exposed only while some work is parked for good beside its listener: an
evaluation's actor cycle, or a process waiting on a future nothing settles. Without such work the
report finds nothing parked and returns `None`.

### Evidence

- **The scheduler.** `a_completion_handed_over_to_its_process_is_never_a_deadlock` holds the
  wake between the transition and the push. The code before the fix reported `deadlock: process 2
  waiting on a future` there. The stress form, a thread completing every operation the listener
  registers, reported at its second round in 50 runs of 50. Each half of the fix is needed (20 to
  50 runs of each variant):

  | Variant | Held window | Stress |
  |---|---|---|
  | before the fix | fails | fails at round 2 |
  | registration kept through the wake, run queues read first | passes | fails between rounds 2 and 1822 |
  | services read first, registration removed first | fails | fails at round 2 to 4 |
  | the fix | passes | passes |

- **Servers, window widened.** A scratch build slept 3 ms on the pool thread between the
  transition and the push (never committed). Before the fix, reference servers left with the cycle
  exited with the report above: 3 of 4 within 60 s, after 10.3, 10.4 and 51.0 s, and 8 of 8 within
  5 minutes, after 1.3 to 70.2 s. Under `--workers 2` none of 4 exited in 60 s. With the fix, none
  of 12 exited under either executor (4 for 60 s and 8 for 5 minutes each). With a 10 ms sleep, the
  new serve test (below) failed in 10 runs of 10 before the fix and passed in 10 of 10 with it.
- **Servers, natural.** None of 16 reference and none of 8 parallel servers built before the fix
  exited within 10 minutes with the cycle, at load 70 to 110 (32 busy loops beside them). None of 8
  exited while serving about 25 requests a second each for 2 minutes. The window is the span of
  one wake, about a microsecond or less, so the exit is rare, not impossible: one report inside it
  ends the server.

### Fix

- **`Scheduler::service_completed`** removes the registration only after the wake, once the
  process is queued (or, still running, has the wake remembered for its park). The operation stays
  pending throughout its handover.
- **`Scheduler::deadlock_report`** reads the services before the run queues, so a handover that
  ends after the first read is seen by the second.

Together, no deadlock is reported while a service operation is pending or completing, under either
executor. A.1's rule is unchanged, and so is `serve.rs`. A real deadlock of the listener, its turn
parked on anything but a service operation, still ends the server. Work parked for good beside a
serving listener never does.

### Not changed

- **The report's content** (§31.1, `diag.waitChains`), and what `--actor-cycle` evaluates.
- **The virtual clock.** `manytalk test`'s clock jumps only while no operation is pending. A
  completion's handover now keeps the operation pending for the span of its wake, so a jump that
  falls inside it waits one idle slice (20 ms, real time) longer. Service completions were never
  deterministic in reference mode (open question "Deterministic service completions").
- **A wake from the pool that meets a running process.** In reference mode `wake` clears
  `wake_pending` when its transition fails and the slot is not `Running`, which is safe for the
  worker's own wakes. A completion that arrives while its process runs, between its registration
  and its park, could in principle have that clear land between the park's `set_state(Waiting)` and
  its swap of the flag. That would be a lost wake, not a report: the process would wait on a
  completed operation. A scratch probe ran 3 000 000 such races at load 74, 283 791 of them
  completing before the park, and lost none, since the window is two adjacent instructions of the
  park. It is left as it is (question 1 for the administrator).

### Tests

- **`mt-sched`**: `a_completion_handed_over_to_its_process_is_never_a_deadlock`, deterministic. It
  holds the slot's process lock, which the wake takes after its transition and before its push,
  and then checks that a listener parked on anything but a service is still reported.
  `completions_from_another_thread_never_look_like_a_deadlock` runs at least 5000 rounds whatever
  the load, and up to 20 000 within 2 s.
- **`crates/manytalk/tests/serve.rs`**: `an_actor_cycle_an_evaluation_leaves_does_not_end_the_server`
  watches a server for 3 s under each executor after the cycle's doit. It is a guard, not the
  reproduction: the natural window is too narrow to meet in 3 s.
- **`mt-interp/tests/executor.rs`**: WS-D5's round 2 met a load-only failure there, "every driver
  retired: left 1". The A7.3 helper behind `invocations_run_on_their_drivers_worker_and_leave_nothing_behind`
  and its two siblings asserted no live driver as soon as the owner's result was in, but a driver
  retires on its next step that finds nothing ready (ADR-018 G.1), which a descheduled worker
  delays. The helper now runs worker 0's loop until nothing is live, within the test's deadline,
  and then checks. Before: 1 of 400 runs failed at load 90. After: none of 400.

### Verification

On the final code (2026-10-21, base 88a0eba): `scripts/check.sh` green. The whole suite has 1117
SUnit tests, 1081 passing and 36 skipped, under each executor, and 1117, all passing, in the
fault-injection build under each executor; each run's per-test outcomes equal the base's.
`cargo test --release -p manytalk --test serve` passed 20 runs in a row (11 tests each); `-p
mt-sched` passes 41 tests and `-p mt-interp --test executor` 35. Each scheduler variant ran 20
more times against the final tests, with the same outcome as the table above. Ten throw-away
servers on port 8798, one after the other, each passed `tools/browser_check.py --actor-cycle` and
then stayed alive for 5 minutes, answering a request every 10 s, with nothing on standard error.
The tenth then passed the single check, `--two-tabs`, `--regions` and `--attempts`, every `ok`
true and no browser problems, and was still serving afterwards.

### Questions for the administrator

1. **The reference executor's clear of a moot wake.** Should a wake from a thread that is not the
   executor's (a service completion) leave `wake_pending` for the next park, as the parallel
   executor's wakes do? That closes the theoretical lost wake above. At worst it causes a spurious
   wake, which the re-executed primitive tolerates. *Decided 2026-10-21 (roadmap D34): yes, built
   as fix slice WS-K5.*

### At the merge (integrator, 2026-10-21)

Merged onto `main` 88a0eba, unmoved since the slice's base, without conflicts. The merged tree,
verified on a quiet machine (load 1.8 to 5.2): `scripts/check.sh` green; 1117 SUnit tests, 1081
passing and 36 skipped, under each executor in the release and the debug build, and 1117 passing
in the fault-injection build under each; in release, `-p mt-sched` 41 tests, `-p mt-interp --test
executor` 35 and `-p manytalk --test serve` 11 in each of three runs; the web suites (`Web-` and
`ToolSessionTest`, 119 tests) over 20 seeds under each executor, and the stage-5 soak selection
(302 tests, 297 passing and 5 skipped) over 20 parallel seeds, without a failed seed; the stage-4
gate's 188 rows and stage 5's 39 passing in a dry run, no row changed. Question 1 for the
administrator is put to the administrator at this merge. The administrator's own server
runs a binary built before the fix: it is exposed only while an evaluation it ran has left work
parked for good, and a restart on a binary built from this merge closes the gap.

## Fix notes (WS-K5, M5): a completion's wake keeps its flag in reference mode (2026-10-21)

WS-K4 left a theoretical lost wake in place ("Fix notes (WS-K4, M5)", "Not changed", third
bullet), and the administrator decided to close it (its question 1 for the administrator; roadmap
D34). In reference mode `Scheduler::wake` cleared `wake_pending` when its transition from `Waiting`
failed and the slot was not `Running`. That is safe for the reference worker's own wakes, since that
worker alone parks. A completion's wake from the blocking-service pool (§27.1) is not the worker's.
Arriving while its process ran, between the registration and the park, it failed its transition on
`Running`; reading the slot after the park's `set_state(Waiting)`, it cleared the flag, and when the
clear came before the park's swap of the flag, the park found no wake remembered. The process then
waited for ever on a completed operation: a hang, not a deadlock report, since a process waiting
on a service operation counts as progress (A.1). The same clear, delayed by a pool thread
descheduled after it had read the slot `Runnable`, could also erase a wake remembered later for
another park of the process.

### Fix

- **`Scheduler::service_completed`** wakes through `wake_by(pid, WokenBy::ServicePool)`, whose moot
  wake leaves the flag under either executor, as parallel mode's wakes have since slice 2 (B.2,
  A.2). The process's next park consumes it, at worst as a spurious wake, which the re-executed
  primitive tolerates (B.2). A pick clears it first when the process was already queued, and the
  slot's next life when the process had settled.
- **`Scheduler::wake`** is `wake_by(pid, WokenBy::Executor)`: the reference worker's own moot
  wakes clear the flag as before, so seeded runs without services replay exactly as before.
- The rest of a wake is unchanged: its transition, its push, and the clear after a transition
  that succeeded, which comes before the same thread queues the process.

### The audit

The callers of `wake` and `wake_all` that can run on a thread other than the reference worker's:

- **`service_completed`** alone, through the `CompletionQueue` waker that `manytalk::host::NetPool`
  installs. It runs on the pool's threads (`mt-net-service-N`) at every completion, and on the
  thread that drops the pool, whose `ServicePool::shutdown` fails the pending operations (under
  the reference executor, the session's own thread).
- **No other.** `fire_timers`, the checkpoint releases (`reach`, `pass`, `uninstall_script`) and
  `register_service`'s wake of an early completion run on the executor's thread. So do the wakes
  of settlements, cancellations, actors, structured operations and grants in `mt-interp` and
  `mt-facilities`, and `manytalk test`'s `cancel_leftovers` between runs. The early completion's
  process is the running one, so its flag stays for the park either way. Under `manytalk serve`
  the only other thread, `serve-stdin`, sets a flag that the serving loop reads, and the loop
  sends `#stop` from the session's thread. Parallel mode's workers wake from many threads and
  never clear.
- **Tests.** The fake host of `mt-interp/tests/executor.rs` completes on a thread of its own,
  through `service_completed`. The `wake` calls of `mt-interp`'s `local_grants` and
  `allocation_leases` tests and of `mt-conformance`'s `tx_grants` come from the thread that drives
  the executor, between its runs.

### Tests

- **`a_completion_that_meets_its_process_running_is_kept_for_its_park`** (`mt-sched`) is
  deterministic. Two pause points hold the threads: `Pause`, a thread-local hook compiled into
  `mt-sched`'s test build alone. The completion's wake is held after its failed transition while
  the process runs, and the park after it has published `Waiting` until the wake has ended. The
  park must answer `WokenMeanwhile`, and the process must run again with `last_wait` its service.
  With `service_completed` waking as the executor does (the code before the fix, plus the two
  points), the park answered `Waiting` in 3 runs of 3 (`left: Waiting, right: WokenMeanwhile`).
- **`the_executors_moot_wake_clears_the_flag_and_a_completions_leaves_it`** (`mt-sched`). The
  process waits on an operation, and a cancellation's wake queues it. The completion's moot wake
  then leaves the flag, the next pick takes it, and the next park meets no spurious wake; the
  executor's own moot wake still clears it. Before the fix this failed at "the completion's moot
  wake leaves it".

### Verification

On the final code (2026-10-21, base 4231ee2): `scripts/check.sh` green. In release, `-p mt-sched`
passed its 43 tests, `-p mt-interp --test executor` its 35 and `-p manytalk --test serve` its 11,
in each of five runs in a row. The whole suite has 1117 SUnit tests, 1081 passing and 36 skipped,
under each executor, and 1117, all passing, in the fault-injection build under each; under the
parallel executor every test's outcome equals the base build's. The seeded reference runs are
unchanged, on one image: at seeds 1 and 7 every test's results entry, and the whole output but for
the timings and the results file's name, equal the base build's, and so do the interleaving
packages' 53 tests over reference seeds 1..300. The fixed build boots an image byte for byte equal
to the base build's.

### Question for the administrator

1. **Early completions of synchronous operations.** `netListen`, `netLocalPort`, `netShutdown`
   and `netClose` run synchronously through the same pool (`SyncNet`), whose waker calls
   `service_completed` for them too. No registration ever follows, so each leaves its id in the
   service table's early completions for the session's lifetime, under `manytalk serve` one or two
   per connection served. Should such operations bypass the waker, or the scheduler drop an early
   completion that no registration claims? *Decided 2026-10-21: synchronous operations bypass the
   waker (fix slice WS-K6). Built: "Fix notes (WS-K6, M5)".*

### At the merge (integrator, 2026-10-21)

Merged onto `main` 4231ee2, unmoved since the slice's base, without conflicts. The merged tree:
`scripts/check.sh` green; 1117 SUnit tests, 1081 passing and 36 skipped, under each executor in
the release and the debug build, and 1117 passing in the fault-injection build under each; in
release, `-p mt-sched` 43 tests, `-p mt-interp --test executor` 35 and `-p manytalk --test serve`
11 in each of three runs; the interleaving packages' 53 tests over reference seeds 1..300 and the
web suites' 119 over 20 parallel seeds, without a failure.

## Fix notes (WS-K6, M5): synchronous service operations bypass the completion waker (2026-10-21)

WS-K5's audit found a slow leak, and the administrator decided that synchronous operations bypass
the waker (its question 1 for the administrator, 2026-10-21). A session's one blocking-service pool
(`manytalk::host::NetPool`, §27.1) called its completion waker, `Scheduler::service_completed`,
for every operation it completed. The synchronous externals of B.3 run through `mt_net::SyncNet`,
whose `run` submits and then blocks the calling worker on the completion queue. No process
registers for them, so the id of each completion stayed among the scheduler's early completions
for the session's lifetime. A probe build (never committed) printed their count when `manytalk
serve` stopped. A server started and stopped kept 4: `netListen`, `netLocalPort`, the token's
`entropyBytes` and the listener's `netClose`. After 50 requests it kept 154, 3 per connection:
the connection task's `monotonicMillis` for its head deadline, `netShutdown` after the response
and `netClose`. The same build with the fix kept none in either case.

### Fix

- **`mt_net::ServicePool::submit_without_waker`** queues an operation that its submitting thread
  then waits for itself. Its completion joins the one `CompletionQueue` in completion order and
  wakes the queue's waiters (`wait_for`, `pop_timeout`) as any other does, but never the waker.
  Each pending operation carries the mark (a private `Notify`), so `ServicePool::shutdown` fails
  a pending operation of either kind the way it was submitted.
- **`SyncNet::run`** submits through it, so every `SyncNet` operation bypasses the waker, and with
  them every operation of the host's `net_operation`.
- **`ServicePool::submit`** is unchanged. The operations the host's `submit` sends, which a process
  registers for and parks on, reach `service_completed` on the pool's thread as before, with
  WS-K4's handover order and WS-K5's `WokenBy::ServicePool`.
- **`Scheduler::early_completions`** counts the early completions, for the tests below.

### The audit

Which host primitives run an operation synchronously and which submit one for a process to park
on, by `mt-interp`'s primitive table and `manytalk::host::CliHost`:

| Primitives | Path | Pool operation |
|---|---|---|
| `netListen`, `netLocalPort`, `netShutdown`, `netClose`, `clockMonotonicMillis`, `clockWallMillis`, `entropyBytes` | `host_operation`, `net_operation`, `SyncNet` | synchronous: bypasses the waker |
| `netAccept`, `netRead`, `netWrite`, `fileRead` | `host_service`: `submit`, `register_service`, park on `WaitReason::Service` | submitted: wakes through the waker |
| the same four, for a process outside the scheduler | `host_service`'s fallback to `net_operation` | synchronous: bypasses the waker |
| `clockSleepMillis` | `clock_sleep`: `WaitReason::Sleep` on the scheduler's clock (WS-K3); outside the scheduler, `net_operation` | none; outside the scheduler synchronous |

Nothing else submits to the pool. `NetPool` owns it, and the scheduler registers only the ids that
`submit` answered.

### Tests

The first two were written against the unfixed `mt-net`, with only the accessor added, and failed
there as quoted. The pool's threads are joined before the count, so each failure is deterministic.

- **`synchronous_operations_bypass_the_waker_and_submitted_ones_still_wake_it`**
  (`mt-net/tests/sync_net.rs`) runs every `SyncNet` operation over 40 connections, with one
  submitted operation per round, and a recording waker. Before the fix it heard of 520 synchronous
  operations (560 calls). With the fix it hears of the 40 submitted ones, each once.
- **`synchronous_operations_leave_no_early_completion_in_the_scheduler`** (`manytalk`'s
  `host.rs`) wires a scheduler to a `NetPool` as a session does. It runs `net_operation`'s
  externals over 50 connections, then submits 8 operations that are not yet registered. Before the
  fix the scheduler kept 458 early completions. With the fix it keeps the 8, which their
  registrations then claim.
- **`completions_of_both_kinds_share_the_order_and_only_a_submitted_one_calls_the_waker`** (the
  queue) and **`shutdown_tells_the_waker_of_the_submitted_operations_alone`** (`mt-net`), and the
  services test of `mt-sched`, which now counts an unclaimed early completion and a claimed one.

### Not changed

- **The services' semantics.** Cancellation of pool operations and the determinism of service
  completions (M10) are not changed either.
- **Seeded runs.** A synchronous operation's id was never registered, so its call to
  `service_completed` only recorded it and woke nothing: no scheduling decision depended on it.

### Verification

On the final code (2026-10-21, base 512226c, the merge of WS-K5): `scripts/check.sh` green. In
release, `-p mt-net` passed its 25 tests, `-p mt-sched` its 43 and `-p manytalk --test serve` its
11, in each of three runs. The whole suite has 1117 SUnit tests, 1081 passing and 36 skipped,
under each executor, and 1117, all passing, in the fault-injection build under each. The fixed
build boots an image byte for byte equal to the base build's, and on it the seeded reference runs
are unchanged: at seeds 1 and 7 every test's results entry, and the whole output but for the
timings and the results file's name, equal the base build's. Under the parallel executor every
test's outcome equals the base build's. The web suites (`Web-` and `ToolSessionTest`, 119 tests)
passed 20 seeds under each executor without a failed seed. The probe's servers ran on port 8799
and stopped cleanly.

### At the merge (integrator, 2026-10-21)

Merged onto `main` 512226c, unmoved since the slice merged it, without conflicts. The merged tree:
`scripts/check.sh` green; 1117 SUnit tests, 1081 passing and 36 skipped, under each executor in
the release and the debug build, and 1117 passing in the fault-injection build under each; in
release, `-p mt-net` 25 tests, `-p mt-sched` 43, `-p mt-interp --test executor` 35 and `-p
manytalk --test serve` 11 in each of three runs; the interleaving packages' 53 tests over
reference seeds 1..300 and the web suites' 119 over 20 parallel seeds, without a failure.

## Amendment (ADR-020: closed children's checkpoints and waits, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record: A.1's runtime-internal checkpoints gain ADR-020 P's eight
(`nestedEntered`, `nestedMerged`, `nestedRolledBack`, `childCompleted`, `childEstablished`,
`childInvalidated`, `childPromoted`, `familyDoomed`); B.1's wait reasons gain `Turn`, which a
candidate's access also waits on (J.3); F.3's non-resumable kind `Boundary` covers a layer's
reconstruction; the reference executor's seeded decisions order members as any processes (K.1).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* `WaitReason::Turn(ScopeIdx)` with the kind `turn`, which registers nothing and which
`waitChains` reads as no edge until WS-F4.1; P's checkpoint names in the stage-6 vocabulary of
`tools/stage_plan.py`, no runtime site reaching them before T3.1, F4.1 and F4.2.

## Amendment (ADR-021: the structured-op lock, the snapshot primitives, the collection baseline, E.3, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: the **structured-op lock** of the implementation notes ("a
change made of several primitives, such as a class definition: the structured-op lock of the
editing tools (M7) groups those") is the `PackageManager` actor's turn (ADR-021 C.1) — one writer,
non-reentrant turns, for every compound code modification of the tools, the primitives themselves
staying individually atomic —; F-34.3-186's layout-change leg of the class-rebinding test is
appended (I; WS-D7.2 with WS-C8.2); the collection baseline is measured (E.4 g, `gc_costs`: pauses
against live heap, root set and worker count) and a root that follows a peak (the note's actor
table, regions map, `by_lease` and slot shards) is fixed by rule in A11.2; the reflective snapshot
primitives `behaviorMethodDictionary` and `behaviorSubclasses` take the published object's
reference once, before their first allocation, and read only it, with a parallel test (A11.1,
L.12); and **E.3 is unchanged in its rule** — the objects it admits into class-side bindings gain
those the declaration path allocates into region 0 for a run-time class's forms (C.8, alternative
(a′); the administrator's decision D37, question 16); under alternative (a) the rule itself would
have been amended to let the manager's turn run `initialize` with the boot process's allocation
privilege, which the administrator did not choose, so a hand-written class-side `initialize` of a
run-time class stays under E.3 exactly as today.

*Declared in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* nothing of the
runtime's rules changed; the placeholders of C.3 (`classDefine`, `classSeal`, `classBind`,
`classUpdate`, `globalBinding`, `globalRemove`) are registered for WS-A11.1
(`corpus/PRIMITIVES.md`).

*Built in slice WS-C8.1 (2026-10-24; ADR-021 "Implementation notes of slice C8.1"):* the
structured-op lock is the `PackageManager` actor's turn (`corpus/System/PackageManager.class.st`):
every compound change of the tools is one request, `PackageManager apply: aCodeChange`, applied in
one non-reentrant turn — a save's compile, staleness check, install and notification complete
before the next request's turn begins, which `PackageManagerTest`'s scripted interleaving shows
(the manager's turn held at `#packageManagerCompiled` while a second request is accepted) — while
the primitives stay individually atomic and a direct `addSelector:withMethod:` outside the manager
stays legal. E.3 is unchanged: `WriteOnce`'s unbound marker, a region-0 object the boot phase
allocates, is what E.3 admits into the facility's cell, and a rule's result or a `value:` argument
that E.3 refuses leaves the cell unbound (`BoundaryViolation`).

*Built in slice WS-A11.1 (2026-10-24; ADR-021 "Implementation notes of slice A11.1"):* the six
primitives of C.3 are built in `mt-interp/src/primitives/system.rs` over `mt_boot::define_class`
(the generalisation of `define_value_class`, which now calls it), each a reflective modification
the effect gate refuses inside a transaction; **E.3 is unchanged in its rule** — `classDefine`
builds the forms' facilities into region 0 itself (`mt_boot::declared`: what the class's generated
`initializeDeclaredBindings`, installed with the class and never run at run time, would bind, from
rules that are literals — read-only — or blocks — runtime-protected safe callables with the class
as `self`; an expression rule is refused), so the objects E.3 admits into class-side bindings gain
exactly those, and a hand-written class-side `initialize` of a run-time class that stores a fresh
identity object still fails with `BoundaryViolation` (`ClassDefinitionTest >>
testAHandWrittenInitializeStoringAFreshIdentityObjectIsRefused`). The **reflective snapshot
primitives** read one published version: `behaviorMethodDictionary` copies the published
selectors and methods pairwise into one runtime Array before its first `at:put:` send — in one
stretch of Rust without a safepoint, re-read after the Array's allocation until the dictionary,
its arrays and its size are the ones the copy was sized for — and its continuation frame
(`NativeKind::BuildDictionary`, which now carries the snapshot and the count) reads the copy
only; `behaviorSubclasses` takes the published `SUBCLASSES` Array's reference once, before its
allocation, which suffices because every publisher (`publish_new_class`, `classBind`) installs a
fresh, longer Array under the stop and never writes one in place (since slice WS-K81 the publishers
append in place into spare room and the primitive copies the counted entries: ADR-021's notes of
slice WS-K81). `BehaviorSnapshotTest`
(`Kernel-Tests`) races one writer installing and removing methods, or defining and binding
subclasses, against three readers under both executors — every snapshot internally consistent —
and the soak takes it. The collection baseline's counters of E.1 (`Heap::collect`: the longest
pause, the live words and the roots visited by the last collection) serve `RuntimeDiagnostics
collections`; the peak-following roots stay A11.2's.

*Built in slice WS-C8.2 (2026-10-27; ADR-021 "Implementation notes of slice C8.2"):* the
structured-op lock groups **a class definition** as the implementation notes foresaw ("a change
made of several primitives, such as a class definition"): in one `PackageManager` turn the methods
are compiled, `classDefine` defines the class, the methods are installed, the class-side
`initialize` runs, `classSeal` seals and `classBind` publishes — or, for a new version, rebinds the
name, the old class retired —, each primitive still an atomic synchronization boundary of its own;
a second request, a definition of the same name included, waits for the turn's end, which
`PackageManagerTest >> testTwoProcessesClassDefinitionsNeverInterleaveInTheManager` scripts (the
first definition held between its compile and its `classDefine` while the second is accepted: the
second finds the name bound and is refused). The F-34.3-186 layout-change leg is WS-D7.2's over
`PackageManager apply: (ClassSave … newVersion: true)`, which this slice builds. E.3 is unchanged:
a run-time class's class-side `initialize` that stores a fresh identity object is refused with
`BoundaryViolation`, and the manager's refusal adds C.8's sentence.

## Amendment (ADR-022: helper entries, the slot protocol, `run_for`'s dispatch, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: a Level 0 attempt is a schedulable entry
(`SlotKind::Helper(Level0Ref)`, a token with ids beside the drivers'), offered to the issuing
worker's deque and taken by a thief or by the continuation itself (helping as a `prefer`-like claim,
H.1); its slot protocol is a new hand-over primitive with a model check (H10, K.3);
`WaitReason::Level0(slot)`, kind `#level0`, is a managed wait and a cancellation point whose park
re-checks the slot; `run_for`'s dispatch gains the shell's and the flag's branches; the reference
executor's seeded decisions interleave the entry (F.4); `Process` gains `level0` and `kind`;
`futureState`'s "a Level 0 observation barrier" is E row 2.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* the scheduler's helper
entry (`offer_level0`, `claim_level0`, `requeue_level0`, `retire_level0`, the `Helper` arm of
`pick`, `park_level0` and `wake_level0`) — in reference mode a token goes into the one queue, where
the seed picks it like any entry; in parallel mode onto the issuing worker's own deque with one
`wake_one` —; the park's protocol over the slot's `waiting` word, a wake arriving before the park
answering `Parked::WokenMeanwhile` as B.2 has it; `run_for`'s dispatch in C.4's order (`Shell →
Speculative`, `txn → InAttempt`, `World::level0 → Level0`, else `Plain`), the two new modes
skeletons whose access and steps are `Plain`'s, run out of line. Everything is called by nothing;
with the flag off the dispatch is the release's.

*As built in slice WS-L1.1 (2026-10-29; ADR-022 "Implementation notes of slice L1.1"):* the dispatch
of C.4 also chooses the mode of `Interpreter::send` and of the public `Interpreter::step`, so that a
re-dispatched send (`perform:`) and the one-step API run a shell in `Speculative` and a flagged
continuation in `Level0`. The helper entry is live under `--level0`: in reference mode the token is
one more entry of the one queue, which the seed picks like any other, and the owner helps an
unclaimed attempt at its observation, so a seed replays the same interleaving (F.4: no clock is read
for Level 0); in parallel mode the token goes onto the issuing worker's own deque with one
`wake_one`, a thief or the owner claims it, and a park follows B.2's protocol over the slot's
`waiting` word (`Parked::WokenMeanwhile` when the helper published first). The runtime-internal
checkpoints of ADR-022 N.2 are ordinary checkpoints: every arrival recorded in the trace, an
unconstrained one a seeded decision in reference mode (A.1's rule 4), the helper's under its
owner's name.

## Amendment (ADR-023: the world's weak tables under the runtime policy, 2026-10-30)

ADR-023 (weak references in M8, Proposed; the administrator's decisions D47) gives the collector a
weak policy by the weak object's own H1 tag (B.2), built by slice WS-W2.1 at runtime layout
version 10. The world's two weak tables of WS-F3.6 — `World::non_resumable` and
`boundary_non_resumable`, runtime-protected objects of the weak format allocated outside every
attempt — carry tag 0 and get the **runtime's treatment**, allocation-weak: every entry nothing else
reaches is cleared, exactly what the format did before the policy, so a reconstructed exception
still lasts as long as the exception does and a long run keeps only the reachable ones. Nothing
about the tables changed; the hooks that answer the policy (`mt_authority::TagReissue`,
`SessionWeakPolicy`) are installed by the session as it is wired, beside the tag census, and a
collection's leader asks them once the roots — among them every process, which reports itself when
it is inside a transaction attempt — are traced (ADR-023's notes of slice W2.1).

## Fix notes (WS-K11, M8): an endpoint record its producer kept outlived its recipient (2026-11-01)

The release gate of 0.2.0 found it on the administrator's x86_64 machine at 63 workers; ADR-024's
"Implementation notes of slice K11" have the finding and every run. C.1's rule for endpoint
records — the record lives until the endpoint is terminal *and* its producer has settled, and the
side that makes both true frees it (§4.20.4) — was kept by every side but the producer, in one
order.

### The window

At its settlement a transfer-mode producer — a child, or an actor's request turn — takes its
endpoint step: the executor's `settle_endpoint` turns the still-`Pending` endpoint of a failed or
cancelled producer `Failed` or `Cancelled`, frees a terminal record, and keeps a `Ready` one for
the claim. Only afterwards does `Ledger::settle_child` remove the producer's child record, which
is what the recipient side reads, through `child_lives`, as "the producer has settled". A recipient
whose termination swept in between (`abandon_endpoints_of`) turned the `Ready` record `Abandoned`
and its unit to managed discard, found the child still live and kept the record for a late offer;
the producer, past its endpoint step, never touched the record again. Each side read the other's
flag, but the producer before it set its own. A claim or an explicit abandonment in the window
kept the record as well, until the recipient's own termination swept it; a termination in the
window kept it for good, with the committed count and its recipient's bucket. Most likely this
was also the record that slice A11's first gate run met once in M4 ("Amendment (2026-10-19):
observing a cancelled producer", *Verification*), whose cause stayed open.

### Fix

- **`EndpointRecord::producer_settled`** (C.3's record gains the field; endpoint records are not
  saved, so neither the runtime layout nor the image changes): the bound producer has taken its
  endpoint step and kept the record — its offer, if it made one, is behind it.
- **`Ledger::settle_endpoint(idx, step)`** is the producer's endpoint step, under the slab lock
  inside a `NoAllocZone` (§27.6.8): the caller's transition with its handle's writes, then the
  record freed when the endpoint is terminal and marked otherwise; a freed record's bookkeeping
  follows outside the zone, as `free_endpoint`'s does. The executor's `settle_endpoint` and the
  actors' `end_endpoint` call it.
- **`EndpointRecord::awaits_producer(child_settled)`**: a producer is bound, has not taken its step
  and its child record lives. The termination's sweep frees a terminal record that awaits no
  producer; `Ledger::free_endpoint_once_settled`, the last step of a claim and of an explicit
  abandonment (`mt-facilities`' `free_if_producer_settled`), does the same, reading the child's
  record after the slab lock is released.
- Every order frees the record exactly once: of the producer's step and the recipient side's
  terminal transition, the one that takes the slab lock second sees the other's mark or state and
  frees; a second removal meets a stale index.
- Unchanged: `producer` stays bound, so an endpoint keeps one producer (C.6); the child's record
  still counts for a producer that never takes the step (a child whose materialisation fault
  injection refuses settles without it); a transfer collection's endpoints, which no producer is
  bound to, stay their owner's to dispose of (ADR-018 F.5).

### The other producers and dispositions

- *A transfer collection's callback* (the executor's invocation branch) takes the same step on
  its operation's private endpoint, received by the invoker, no producer bound: a `Ready` record
  is kept and marked, and the owner claims every endpoint at the hand-off or abandons them at
  `dispose_endpoints`, freeing each unconditionally — after every member has settled, so no
  member's step can follow; the invoker's own termination cannot sweep them sooner, since a
  structured owner waits for its members (ADR-018 D.6). No window.
- *A request that never ran* (`actors.rs`' `settle_record`, through `end_endpoint`) settles
  `Failed` or `Cancelled` — drained by the actor's close, withdrawn, refused at its start —, so
  its endpoint is terminal at the step and freed there; it takes the ledger's step all the same.
- *A turn that ran* settles through the executor's child branch, the window's own path, and is
  fixed with it.

### Tests

In `mt-ledger`: the window's order — the offer, the producer's step, the recipient's termination,
the child's settlement — leaves no record
(`a_recipient_terminating_between_the_producers_endpoint_step_and_its_settlement_frees_it`), and
over every interleaving of a producer's script with a recipient's, 39 schedules, the record lives
until the producer's step and is freed exactly once by the end: no endpoint record outlives both
its recipient and its producer
(`every_interleaving_of_producer_and_recipient_frees_the_endpoint_record_exactly_once`). Without
the mark, the code before the fix moved into the ledger, the first fails and four schedules of the
second, each with the recipient's termination between the producer's step and its settlement.

*Follow-up (ADR-028 M row 3f, 2026-11-08):* the rows these notes left for the integrator are slice
WS-K12's (ADR-028 O.4): the sweep reading the producer's child record inside the endpoint slab's
lock, against ADR-018 D.1's order, by the administrator's decision D73 (item 1); a transfer-mode
child refused by fault injection leaving its endpoint `Pending`, and the documents naming the window
(items 4 and 5). The amendment below records them.

## Amendment (ADR-028: the chain's checkpoints, the step budget, the sweep's order, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) amends this record: the reference executor's
seeded decisions include the arrivals at its three runtime-internal checkpoints of R.2 —
`#level0Validated`, `#level0Published`, `#level0Recovered`, each before or after an effect,
recorded and never rolled back (A.1 rule 5) —, through which seeds and scripts interleave a writer
with a chain (ADR-028 K.2, K.4); `run --eval`'s step budget (`STEP_BUDGET`) counts the doit
process's own steps, not those its worker ran for other work while the process helped (slice
WS-K12, item 3); and the termination's sweep takes its locks in ADR-018 D.1's order, the endpoint
slab's lock never held while a child shard's is taken (WS-K12, item 1; the "Fix notes (WS-K11,
M8)" above).

*Declared in slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* the three checkpoint
names, `mt_interp::level0::VALIDATED`, `PUBLISHED` and `RECOVERED`, after N.2's seven in
`mt_interp::level0::CHECKPOINTS`, arrived at by nothing; `run_for`'s dispatch unchanged,
`World::level0` answering either form of the flag as on. The step budget and the sweep are
WS-K12's.

*Built by slice WS-K12 (2026-11-08; ADR-028's "Implementation notes of slice WS-K12", items 1 and
3):* the sweep as ADR-018's amendment of the same date records it — the records decided on their
own word under the endpoint slab's lock, the producers of those kept read with it released, a
second pass freeing each whose producer settled; and `Executor::run_until_own`, `run_until` whose
budget counts only the quanta of its target (the worker's other runs — a driver's invocations, a
helper's attempt, a helped producer — spend none of it), which `Session::run_own_bounded` and so
`manytalk run` use under either executor. `run_until` keeps counting every step its worker runs,
for `manytalk test`, `serve` and the boot phase.

*Item 4 (the same slice):* the producer's endpoint step is `Interpreter::take_endpoint_step`, the
executor's settlement step moved there unchanged, and `childCreate` takes it too when fault
injection refuses a transfer-mode child's materialisation (`AfterChildAcceptance`): its endpoint
turns `Failed` with the child's minimal failure and goes with it, so the claimer answers the failure
at once. The "Fix notes (WS-K11, M8)"'s exception — a producer that never takes its step — no
longer occurs in the runtime; the sweep's second pass still reads the child record of a producer
bound without its step.

*The trace's two budgets (slice WS-D9.2, 2026-11-08; ADR-028's notes of slices WS-L2.1, finding 7,
and WS-D9.2; the integrator's ruling of 09:30):* the pass trace that `scheduleStatus` answers keeps
two budgets, by the name's class: the passes of Level 0's runtime-internal checkpoints — the names
beginning with `level0`, ADR-022 N.2's and ADR-028 R.2's — and, apart from them, every other
name's, each the newest `TRACE_LIMIT` (4096) of its class, merged in pass order by a session
sequence number (reference mode) or the passes' times after the workers' logs are merged (parallel
mode; `mt_sched::scheduler::TraceRings`). The reason: under `--level0=broad` an issue arrives at
about nine checkpoints, so one ring of 4096 let a test's own Level 0 work evict the program's
passes — the 63-worker soak met it once in 100 seeds, `TransactionTest >>
testTheTranscriptDefersToTheCommit` losing its `#atomicRetrying` —; with two budgets no amount of
Level 0 work evicts a program pass, and a trace of fewer than 4096 passes of each class, every
trace with the flag off among them, is the one ring's, pass for pass.

## Open questions

- **Transcript fan-out through the host device** (H.5) is an interim until the M3 actor; the
  alternative — the host delivering transcript text to browser sessions directly — was rejected
  because it moves tool logic into Rust (ADR-008 "Rust serves bytes only"). The administrator may
  prefer to pull the Transcript actor forward into M2's tail instead. (Implemented as the interim by
  WS-E: the event follows the evaluation's reply instead of preceding it as the M1 listener did.)
  *Assigned to M3 (acceptance review, 2026-10-18):* the Transcript actor of ADR-014 replaces it.
- ~~**Settled children keep their scheduler slots** (WS-E's implementation notes): a long-running
  `manytalk serve` grows by one slot and `Process` object per served request.~~ Slice 2 forgets a
  settled child's process and slot (`Scheduler::forget_settled`) but left an empty entry per pid
  in the slot vector; since M2's exit the sharded slot table drops the entry.
- **Pools in M2**: one default pool plus a flag-configured second pool is the minimum that lets
  `Task execute:on:` exist; a `Pool` class with creation protocol is deferred to M4's task scopes.
  M2's exit implements it with `--secondary-pool N` starting N workers of its own beside the
  default pool's (notes "M2 exit"). ~~Question for the administrator: should the secondary pool's
  workers instead be carved out of the default pool's cores − 1, so that the two pools never
  oversubscribe the cores?~~ Decided at M2's close: workers of their own ("The administrator's
  decisions at M2's close", item 2).
- **`SharedDictionary` single-writer discipline** is convention, not enforcement; an
  owner-bound write path (`SharedStorageControl` as the only writer) would enforce it at the cost
  of making the control a non-bearer argument of every `at:put:`. *Assigned to M3 (acceptance
  review, 2026-10-18):* the convention stays; M3 revisits it, where an actor is the natural owner
  of a dictionary that several processes write.
- **Boundary verdict caching**: the engine walks on every shared write and every child creation;
  if the soak shows it, immutable verdicts can be cached per completed value (Companion §5.5).
  *Assigned to M4* with the cheaper futures: capture and boundary work is 13 % of the M2-exit
  profile on 15 workers.
- ~~**`RwLock<AuthorityTables>` versus a seqlock** for the slow-path reads in slice 2.~~ Slice 2
  uses an `RwLock` (`SharedTables`). A seqlock waits until a profile shows the read lock
  (Implementation notes, slice 2).
- **Reserved failure pool** (decision-queue item 5): M2 needs none because the minimal failure
  fits a SmallInteger; M5's per-boundary `TransactionFailure` reservation stays open. *Assigned
  to M5.*
- **Deterministic service completions in reference mode**: external I/O is non-deterministic by
  nature; a recorded-completion replay (`--replay`) is M10's replay contract (§32), not M2.
  *Assigned to M10.* Until then the virtual clock, which waits for every pending service
  operation, is the clock of `manytalk test` only; `manytalk run` and `manytalk serve` sleep on
  the monotonic clock ("Fix notes (WS-K3, M4)").
- ~~**Short futures from one producer** (M2 exit; a question for the administrator).~~ Decided at
  M2's close: the criterion is met as restated and cheaper futures move to M4 ("The administrator's
  decisions at M2's close", item 1); the levers below are M4's starting points. The scheduler no
  longer limits them; the cost of a future does: about 3.9 µs of overhead on one worker and about 5
  µs of the producer's own time per future on 15 workers. The levers, with their share of the
  samples on 15 workers: the work of creation itself (`childCreate`'s capture and boundary work, 13
  %), parallel copying by the parked workers (the collection, 7 %), the ledger's child shards (3 %;
  more shards or a per-worker reservation) and the authority tables' lock taken by every
  child's region (2 %).

## Implementation notes of slice WS-K25 (2026-11-19)

The amendment of A ("Seeds.", 2026-11-19), as built in `crates/manytalk/src/cli.rs`; WS-D2 found
the four acceptances while writing `docs/use/cli.md` from the parser, and the administrator gave the
go-ahead on 2026-11-19 at 13:37 ("Yes, please still start what can be prepared").

- **Where.** `cli::parse` keeps the first runtime option given before the command, as given.
  `without_session` refuses it for `build`, `inspect`, `convert` and `lint` once the command's
  own arguments are parsed, so that their help (`build --help`) is printed as before; `build`'s
  refusals of the Level 0, heap and collector options keep their reasons (ADR-022 A.1, ADR-032
  E.8, D.3, D.4, ADR-034 B.1) and come first. `parse_verify` refuses the first runtime option,
  before the command or after it, without `--fixpoint`, after `--package needs --fixpoint`;
  `refuse_test_options` refuses `--seeds` and `--timeout` for `run`, `serve` and `verify`;
  `parse_test` refuses `-o` (or `--output`) without `--coverage`. `--coverage` without `-o` stays
  `test::run`'s refusal (exit 2, no help).
- **The messages.** "`--seed` is not a build option: the runtime options apply to `run`, `test`,
  `serve` and `verify --fixpoint` (ADR-011 A)" (`inspect`, `convert`, `lint` alike); "`--seeds`
  is not a run option: it applies to `test` alone (ADR-011 A.1)" (`serve`, `verify`, and before
  a command without a session); "`--parallel` needs `--fixpoint`: the runtime options configure
  the fixpoint's session, and `verify` opens none without it (ADR-021 B.4)"; "`-o` needs
  `--coverage`: it names the results file `--coverage` writes, and `test` writes none without
  it". Each is printed as every parser usage error is, with the general help, exit status 2.
- **Beyond the four the brief named.** `inspect`, `convert` and `lint` refuse a runtime option
  before them as `build` does, and `verify --fixpoint` refuses `--seeds` and `--timeout` as `run`
  and `serve` do: the same acceptance of an option that changes nothing, found while making the
  four. `help`, `version` and `pack` are left as they were.
- **Callers.** No script, tool, bench, page or guide gave a refused form; one test did:
  `statement.rs` ran `verify <corpus> <image> --level0` without `--fixpoint`, and now runs the
  fixpoint over `Kernel-Transfer` with each form and checks the refusal without it.
- **Tests.** `cli.rs`'s unit tests, one per refusal — before a command without a session,
  `verify` without `--fixpoint`, `--seeds` and `--timeout` outside `test`, `-o` without
  `--coverage` — and one that every accepted form still parses (the runtime options before and
  after the four session commands, `--coverage` with `-o` in either order, `--parallel` after
  `--workers N`, the help and version forms after a runtime option); `tests/cli.rs` checks six of
  the refusals end to end: exit status 2, the message and the help on standard error, nothing on
  standard output.

## Fix notes (WS-K28, after 0.5.0): a held settlement woken before its release (2026-11-20)

0.5.0's release gate, on the administrator's x86_64 Windows machine, failed
`ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` (F-34.3-011) for
one seed of its stage-7 soak (`--parallel --level0 --seeds 1..1000`, 63 workers): "Assertion
failed", the third plain assertion, `producer isPending`. The test was unchanged since 0.4.0, and
so were the code paths below; 0.4.0 fails the same way. The administrator's decision D128: 0.5.0
ships its runtime as gated, with the failure as a known limit since 0.4.0, and the fix merges after
the tag, once reviewed.

### The window

The producer's settlement arrives at `#escrowPublishBeforeAcceptance` and holds there (C.3); its
arrival releases the recipient, which returns, and its termination abandons the endpoint before
its outcome becomes visible (§4.20.4). The test then asserts the producer still pending and
releases the publication with `#releasePublication`, which re-validates the endpoint and sends the
unit to managed discard. The parallel executor leaves a moot wake for a process's next park
(`Scheduler::wake`; B.2, A.2) — under `--level0` the wake a helper sends after its owner went on
without parking (ADR-022 C.5's `wake_level0`) is one, and the producer's own transfer block issues
and drops an attempt —, so the settlement's park at the hold could answer `WokenMeanwhile` and the
executor resumed the settlement from its stash. A resumed settlement re-runs its assembly, which is
what a release needs, but the assembly reads the endpoint's state before it arrives at the
checkpoint: once the recipient had abandoned, the abandoned branch sent the unit to managed discard
and the producer succeeded without arriving at the hold again. The test saw the producer completed,
the receiver abandoned and one more discarded unit before `#releasePublication`. The publication
itself was a permitted order (§4.20.2); the script's hold was what broke. The reference executor
clears a moot wake of its own, so the soaks' leftover wakes never reached its holds; but any wake
that is not the release reaches a held settlement under either executor — a cancellation request,
`Task cancel` on the held producer, wakes it (`request_cancel`'s callers) — and took the same
branch, and a hold at `#escrowPublished`, resumed, went on past it to settlement proper.

### Fix

`PendingSettlement` records the checkpoint a held settlement parked at (`hold`), and the
executor, about to resume a stashed settlement with a hold, asks `Scheduler::holds_at_checkpoint`
whether the process is still on the hold list at that checkpoint — an entry that a release and an
uninstall remove before they wake its process, and that an install, which wakes nobody, clears —
and parks it at the hold again if so, whatever the wake was. A release between the look and the
park is that park's `WokenMeanwhile`. Only the hold's own checkpoint counts (the review's m1): a
process cancelled while held at another declared checkpoint keeps that entry, since the
cancellation is delivered at the re-sent primitive without a re-arrival, and its settlement's later
hold — `#leaseReturnBeforeAcceptance` for a borrower — must resume on its own release. A
settlement parked for another reason (ADR-018 D.6, ADR-020 H.3) checks its reason again, as
before. Nothing changes without a script: a settlement holds only under one.

### Tests

In `mt-interp`'s executor tests, each driving the reference executor and waking the held process
from the host with a wake that is not the release:
`a_held_settlement_woken_before_its_release_holds_again` — the test's script and the recipient's
termination; the producer stays pending and its unit undiscarded until `#releasePublication`, then
succeeds into managed discard;
`a_settlement_held_at_escrow_published_woken_before_its_release_holds_again` — the producer has
published and holds at `#escrowPublished`; it stays pending until the release, then succeeds and
the recipient claims the unit (a re-park that lost the stashed settlement fails it);
`a_cancelled_hold_does_not_hold_a_later_settlement_hold` — the review's probe: a borrower
cancelled while held at a Smalltalk checkpoint, whose settlement then holds at
`#leaseReturnBeforeAcceptance`, settles on that hold's release. The first two fail without the fix;
the third passes without it and failed with the fix's first form, which looked at the pid alone.

### Evidence

WS-K28's runs on the administrator's Windows machine, data and not measurements: rounds of 1000
seeds of the test and of a copy whose assertions name themselves, the narrowed stage-7 soak
(`--parallel --level0 --seeds 1..1000 --test-budget 100`), one process at a time or eight side by
side. Every failure of the copy was the third assertion with the producer completed, the receiver
abandoned and one more discarded unit.

| Runtime, setting | Failing seeds |
|---|---|
| 0.5.0's candidate, 63 workers, one process at a time | 1 in 90 000 |
| 0.4.0, 63 workers, one process at a time | 1 in 30 000 |
| 0.5.0's candidate, eight side by side: 63 workers | 9 in 640 000 |
| the same, 8 workers / 2 workers | 8 / 36 in 400 000 |
| the same, `--gc-compact never` / `always` | 4 / 4 in 400 000 |
| the same, without `--level0` | 0 in 400 000 |
| 0.4.0, eight side by side, 63 workers, with / without `--level0` | 5 / 0 in 400 000 |
| the reference executor, `--level0`, seeds 1..1000 | 0 |
| the fix, eight side by side, 63 workers | 0 in 640 000 |

A diagnostic build — the fix with a line for every held settlement picked before its release —
counted such picks: 6 in 160 000 seeds at 63 workers and 15 at 8 workers under `--level0`, none in
160 000 without it. The moot wake comes with Level 0; that it is `wake_level0`'s, the one wake
Level 0 documents as stale, is read from the code. With the fix, the image's suite passes under
the reference executor with and without `--level0`, as do the tests of `mt-sched`, `mt-interp` and
`mt-facilities`.

## Fix notes (WS-K29, after 0.5.0): a wait left by a cancellation at a checkpoint (2026-11-21)

The WS-K28 review's m1, left open by its re-check: a process cancelled while held at a declared
checkpoint keeps its entry in the hold list. B.4 delivers the cancellation at the `Resend` frame's
safepoint and leaves the wait unperformed, and the process never arrives at the checkpoint again,
so nothing took the entry off: only a release, an uninstall or the next install do. The same holds
for an `await:`'s registration among the awaiters, and for the Level 0 holds delivered at a
`ReExecute` or `Level0Checkpoint` frame (ADR-022 N.2, F.4), which list the process's own pid. The
slice's review found a fourth place, older than the slice: a join held at `#scopeJoinParked`
(ADR-018 E.5, ADR-020 D.1) looks at its scope before it would arrive at the checkpoint again, so a
step that accepts the owner's cancellation in the join and finds the scope settled — or a family
join that abandons after a doom — ends the hold without a re-arrival, its entry left behind.

### What a leftover did

- **The release woke the pid** (from the code). B.2 tolerates such a wake by construction: pids
  are never reused, a terminated process's wake is moot, and a process waiting for something else
  re-validates and parks again. Harmless, but a spurious wake for nothing.
- **The deadlock report named the wait the process had left** (confirmed). It looks a parked
  process up by its pid, the first entry first: a process cancelled at `#k29Held` whose `ensure:`
  block then awaited `#k29After` was reported "parked at #k29Held waiting for #k29Late"; an awaiter
  cancelled at `#k29Never` and awaiting `#k29Cleanup` from its `ensure:` block, "awaiting
  #k29Never"; a scope's or a family's owner cancelled at `#scopeJoinParked`, "parked at
  #scopeJoinParked waiting for #k29Late".
- **A counted awaiter kept parallel mode's unscripted passes on the lock** (confirmed). The
  awaiters' count stayed raised, so every later checkpoint pass without a script took the
  checkpoint lock to wake the awaiter (`pass_if_unscripted` answered `false`; the M2 exit's
  measurements showed that lock at 8 % of 15 workers), until somebody arrived at the name or a
  script was uninstalled. From the code: `manytalk test --parallel` cancels the processes a test
  left behind, awaiters among them, and uninstalls only a script, so such an awaiter stayed
  counted for the rest of the run.
- **A settlement's later hold** no longer waits for the old entry since WS-K28 compares the
  hold's own checkpoint (`holds_at_checkpoint`).
- **Not affected.** A script's completion and `orders` read the script's progress, where the
  arrival stays recorded (A.1: a process cancelled while holding still completes the script);
  `RuntimeDiagnostics processes` and the Processes view read each process's own wait edge.

### Fix

- **The delivery.** `Scheduler::withdraw_checkpoint_waits(pid)` takes, under the checkpoints'
  lock, the process's entries off the hold list and off the awaiters, and lowers the awaiters'
  count by the entries it took. The interpreter calls it where a wait resumes and the
  cancellation is delivered — the `Resend`, `ReExecute` and `Level0Checkpoint` frames, through
  `exec::safepoint_at_wait` — before the unwinding runs any `ensure:` block. A process is listed
  for the one wait it parked at, so every entry naming it is that wait's. *Since then
  `Interpreter::withdraw_wait` takes back in the same place whatever else a cancelled wait leaves
  behind: a sender's place at a mailbox (ADR-017 B.5), the registrations for a transaction-local
  grant (ADR-020 I.5) and the reason of the wait.*
- **The re-arrival.** The arrival and the name's holder stay recorded: a process that arrives at
  the name again from an `ensure:` block is the holder's re-arrival, as before, held until the
  release, and `reach` now lists it again when its entry was withdrawn (a re-arrival used to find
  itself listed).
- **The scope's join and exit** (`structured.rs`, `resume_join_hold`): a step after a park at a
  checkpoint hold asks `holds_at_checkpoint` first. The owner's cancellation, accepted in the join,
  ends the hold and withdraws its entry; any other wake finds the hold standing and parks there
  again, as a held settlement does since WS-K28 — the review's n1 for the scope's join. A release
  between the look and the park is that park's `WokenMeanwhile`.
- **The family's join** (`families.rs`, `run_acceptor`): a step after a park at a checkpoint hold
  withdraws the owner's entries first; a step that arrives at the checkpoint again while the hold
  stands is held and listed again. A wake that is not the release still ends a hold at
  `#scopeJoinParked` when the family has work or has settled, as before the slice: a member's wake
  of its owner is part of the acceptor's protocol (ADR-020 D.1 as amended by slice WS-A11.2), so
  parking at the hold again there would change what the hold holds. **Follow-up** (the review's n1
  for families): whether the acceptor should park at a standing hold, and which of its wakes may
  end one, `families.rs`'s `run_acceptor`, before its loop. *Settled by slice WS-WK (its fix
  notes): it parks there again; a release, a cancellation request and a doom end the hold.*
- **A helper's hold entry** (ADR-022 F.4) is listed under its own id, never the owner's pid, and
  the owner's cancellation reaches it through the attempt's abandonment (C.8), not through this
  path: its token is stale at the release, whose pick retires it.
- **The cost.** While a script is installed or any process awaits a checkpoint, every
  cancellation delivered where a wait resumes takes the checkpoints' lock once; without either,
  two loads. A scope join's step after a checkpoint park makes one look, one load without a
  script; a family join's step withdraws the owner's entries at its start, two loads, or the
  checkpoints' lock once while a script is installed or a process awaits (the re-check's note).
  `reach`'s re-arrival that does not pass scans the hold list for its entry, under a script only.
  No other path changes.

### Tests

In `mt-interp`'s executor tests, under the reference executor at seeds 1 to 4:
`a_hold_cancelled_at_its_checkpoint_leaves_the_hold_list` (the deadlock report names the await,
the hold list no longer names the process),
`an_await_cancelled_at_its_checkpoint_leaves_the_awaiters` (no script),
`a_cancelled_hold_arriving_again_holds_until_its_release` (the re-arrival from the `ensure:` block
holds and resumes on the release),
`a_join_hold_ended_by_the_owners_cancellation_leaves_the_hold_list` (the review's probe) and
`a_join_held_at_scope_join_parked_woken_before_its_release_holds_again` (a wake from the host, the
scope settled: the exit stays held until `#k29Late`); under the parallel executor at two workers,
`an_await_cancelled_under_the_parallel_executor_leaves_the_unscripted_pass_free`; in the
transaction tests, `a_family_join_hold_ended_by_the_owners_cancellation_leaves_the_hold_list` (the
owner held at its second arrival at `#scopeJoinParked`, its member settled). Every one but the
re-arrival's fails without its part of the fix; the re-arrival's passes without it. Mutations, each
killed: without the re-arrival's listing the re-arrival's test fails; withdrawing the hold but not
the await fails the two awaiter tests; the scope's join without `resume_join_hold` fails both join
tests, without its withdrawal the probe, without its re-park the woken join; the family's join
without its withdrawal fails the family test. A family join abandoned after a doom passes the same
withdrawal and has no test of its own.

## Fix notes (WS-K39, after 0.5.0): a reconstructed `MessageNotUnderstood`'s text (2026-11-24)

Found by slice WS-CC1 while writing the plugin's skills (ADR-035's notes of WS-CC1, "Findings, for
the integrator"): `[ Transaction atomic: [ nil foo ] ] on: Error do: [ :e | e messageText ]`
signalled a new `MessageNotUnderstood` from the handler. So did `[ [ nil foo ] future value ] on:
Error do: [ :e | e messageText ]` and `[ nil foo ] future exception messageText`: every typed
reconstruction of the class (F.3; §19.11.8), at a transaction's abort boundary (ADR-019 L.3) as from
a future's failure.

### Cause

`MessageNotUnderstood`'s schema declared `messageText` and omitted `message` and `receiver`, working
objects, with the default `nil` (§19.11.6). `Object >> doesNotUnderstand:` never sets
`messageText`, so the encoder carried `nil` across, and `Exception >> messageText` fell back to
`description`, which answered `'Message not understood: ', message selector` — `nil selector` in a
reconstruction. The original exception was never affected; neither was the unhandled report
(`describe_exception` reads the `messageText` slot alone), nor `MessageNotUnderstood new
messageText` before the fix — that failed the same way, with no boundary involved.

### Fix

- **The selector is a field of its own.** `#instVars : [ 'message', 'receiver', 'selector' ]`;
  `message:` sets `selector` from the message, and the schema declares it, `#selector :
  #immutableText` (a Symbol is a text kind, F.2's table; §19.11.9 names selectors among the causal
  information a schema may keep). `message` and `receiver` stay omitted. `description` reads
  `selector`, never `message`: `'Message not understood: foo'` in the domain and in a reconstruction
  alike, `'Message not understood'` for an instance never given a message. `MessageNotUnderstood >>
  selector` answers it. No runtime layout changes: nothing in Rust knows the class's slots beyond
  `exception_object`'s three (`mt_core::layout`), and the interpreter never makes the exception —
  `doesNotUnderstand:` does, in the corpus.
- *Not chosen*: setting `messageText` in `doesNotUnderstand:` — the unhandled report reads that
  slot, so every unhandled `MessageNotUnderstood` would have printed `Unhandled
  MessageNotUnderstood: Message not understood: foo` where the kernel's other errors (`ZeroDivide`,
  `KeyNotFound`, `SubscriptOutOfBounds`) print their class alone, and every send that is not
  understood would build a String; a nil guard in `description` alone — it ends the failure but
  loses the selector across every boundary.
- **The other schemas, checked.** Of the image's 72 escape schemas, three omit a field of their
  class's own: `MessageNotUnderstood`'s, `ExampleImportFailure`'s (`workingRows`; example 17) and
  `ConformanceValidationFailure`'s (`workingObject`; F-34.3-177), and of the last two no method but
  the field's accessor reads the field. Every other class's `description` or
  `messageText` reads declared fields only — `KeyNotFound`'s `key`, `SubscriptOutOfBounds`'s
  `index`, `CodeChangeRefused`'s `refusal` (nil-guarded), `TransactionFailure`'s `tag` — or none,
  and the probes across an abort boundary answer their texts (`'key not found: #abc'`, `'subscript
  out of bounds: 5'`, `'division by zero'`). The classes without a schema of their own cross
  descriptively and run no method of theirs.
- **The owner-bound refusal's text** (C.5; the same finding). `Violation::OwnerBound`'s text named
  `Task`, `SharedStorageControl`, `RegionControl` and `OwnedRegion`, so the refusal of a captured
  `ActorControl` read "it captures c (an ActorControl): an owner-bound capability (Task,
  SharedStorageControl, RegionControl, OwnedRegion) cannot cross the boundary". It names the nine
  well-known owner-bound classes of C.5's table as amended — `Task`, `TaskScope`, `ScopedResult`,
  `ChildAuthority`, `ActorControl`, `SharedStorageControl`, `OwnedRegion`, `BorrowLease`,
  `AllocationLease` — and `RegionControl`, which the interpreter adds by name; `from_well_known`
  takes its list from the same constant, `OWNER_BOUND_WELL_KNOWN`. The text keeps its first words,
  "an owner-bound capability", which callers and examples match.

### Tests

`TransactionFailureTest >> testAReconstructedMessageNotUnderstoodNamesItsSelector` (Kernel-Tests):
reconstructed at an abort boundary and from a future's failure, the exception is a
`MessageNotUnderstood` without message or receiver whose `selector` and `messageText` name the
selector; the original's text and a fresh instance's. It fails without the fix (an unhandled
`MessageNotUnderstood`, the image built from the slice's corpus with the old class) and passes under
both executors. `boundary::tests::owner_bound_text_names_every_owner_bound_class` (`mt-authority`):
the text lists exactly the classes of `OWNER_BOUND_WELL_KNOWN` and `RegionControl`; the old text
fails it.

## Amendment (ADR-036 B.8: the reference executor runs no compiled code; slice WS-J1a, 2026-12-02)

ADR-036 B.8 as built. `--jit on|off` joins the runtime options of A (off by default until slice
WS-J5a, below; `run`,
`test`, `serve`, `mcp` and `verify --fixpoint`; `MANYTALK_JIT` when it is absent). The reference
executor of A.1 stays the interpreter and the oracle: **`--jit on` with it — given as
`--reference` or the default — is a usage error**, exit status 2 ("`--jit on` needs the parallel
executor (`--parallel` or `--workers <n>`): the reference executor runs no compiled code (ADR-036
B.8)"), and `MANYTALK_JIT=on` is ignored there, so that an oracle's run in an environment that sets
it stays the interpreter's; a worker of the reference executor never makes a JIT, whatever a
session set up (`mt-interp`'s `run_jit`). The parallel executor's quantum (A.2) is spent alike
with compiled code: it charges each straight-line run's instructions and tests the budget at its
polls, so that a quantum ends at the first poll after its budget — a few instructions past where
the interpreter would end it, never past a poll —, the steps a process counts staying the
interpreter's (ADR-036 B.3); the attention word and the cancellation request are polled at the
interpreter's places in `accept`'s order, and their delivery is the interpreter's.

**Since slice J1c** (ADR-036 B.8; checked against what runs, 2026-12-03). The reference executor is
the JIT's oracle in `scripts/check.sh`: its whole-suite run writes the results file with which
`tools/level0_diff.py` pairs every run under `--parallel --jit on` (the suite, the stage-6 soak's
selection, the exit stress, the verifying binary), and the workloads' and rows' oracle runs are
`--reference` too. As the amendment says, `--jit on` beside `--reference` is the usage error, and
`MANYTALK_JIT=on` leaves a reference run interpreted: its counts read `compiled=0`.

**Since slice WS-J5a** (ADR-036 F, the administrator's decision D164 (2); 2026-12-06, the candidate
J5's go/no-go reads). Under the parallel executor `--jit` defaults to `on` (`MANYTALK_JIT=off` or
`--jit off` the opt-out); A.1's reference executor stays every command's default executor (until D269,
which gave `run` and `serve` the parallel one) and runs no compiled code, so a session given neither `--parallel` nor `--workers N` is interpreted, without
an error or a notice, and only an explicit `--jit on` beside it is the usage error above. C.1's
notice that the JIT is off is given where the session asked for the JIT, or where a system the JIT
is built for refused its region; where the build makes none (Linux, Windows on arm64) the default
runs interpreted without it.

**Since slices WS-J6 and WS-J6b** (ADR-036 B.3 as amended; 2026-12-08). A.2's quantum under the
JIT: while the session's JIT is on, outside Level 0, the parallel executor's quantum is
`mt_interp::jit::JIT_QUANTUM_SCALE` (8) times `Scheduler::next_quantum`'s — 8 192 steps for
`DEFAULT_QUANTUM`'s 1 024 — (`Executor::run_quanta`, `Executor::quantum_scale`): one `run_for`
outside a transaction's attempt; inside one (slice WS-J6b; WS-J6 had kept the scheduler's there)
8 sub-quanta of 1 024 steps, each a `run_for` whose entry polls a family member's doom and turn
(ADR-020 E.3's note), a sub-quantum that spent its budget going on to the next without the
scheduler — only the scaled quantum's end, or a yield before its budget's end, asks
`may_run_on`. The run-on bound (`RUN_ON_QUANTA`, 64) counts the scheduler's quanta, a scaled one
as 8 and a sub-quantum as 1, so a process returns to the loop — timers, retirement, a host's
deadline — within 65 536 steps as before (since WS-J6b without WS-J6's overshoot to 72 704 for a
process that left an attempt near its run's end: a run refills its quanta in whole scaled quanta,
so it never takes more than 64 of the scheduler's). Compiled code charges the interpreter's steps
and runs about ten times as many a µs outside an attempt (about 18 on x86-64), so that a quantum
of 1 024 lasted a tenth of an interpreted one and every structured
invocation that outlived it passed the scheduler (requeue, pick, wake, steal) about ten times as
often (ADR-018's amendment of the slice; G.5 read 7.20× with the JIT against 10.19× without at
0.8.0). The scale keeps the quantum's time for code the JIT speeds up about 8 times or more;
interpreted code, code bound by entries and helper sends and compiled `InAttempt` code get a
quantum up to 8 times longer in time (at worst about 58–75 µs against 7.3 µs for interpreted
`Plain` code, more for interpreted code inside an attempt, whose steps cost more, ADR-036 D.3;
§27.2 promises eventual service only), while the time to a safepoint is unchanged (attention is
polled at every send and backward jump) and a family member's doom poll stays 1 024 steps apart,
in its attempt and out of it (slice WS-J6b's review). The steps
a process counts, the reference executor's seeded quanta (rule 4 above: the reference executor
never compiles), the JIT off and Level 0 are unchanged, and every budget below the executor's
quantum counts steps.

## Implementation notes of slice WS-K77 (2026-12-09): the test runner's leftovers and its limits at size

The size-sensitivity audit's F19 and F10 (`docs/maintain/archive/size-sensitivity-audit.md`). A.1's per-test limit
and the runner's step budget were fixed, and every test of a run shared one session.

- **What a test leaves ends with the session.** After every seed the runner cancels the test's
  process if it did not settle and, since this slice, what the test began after a settled test too:
  every live record that is no actor message and whose origin is the test's process
  (`Ledger::request_cancel_descendants`), each run for the grace to unwind — never an actor's turn
  nor what a turn began (D40; the review of a7ea1b0d: cancelling every child begun after the test
  made `PackageManager`'s turns, which compile with `parallelCollect:`, fail). **The record's
  origin** (`ChildRecord::origin`, C.3's layout above; `Process::origin`): the pid of the process
  whose work the record is part of — its creator's origin, copied at creation (one word: a Task, a
  `future`, a scope's fork, a Level 0 shell), its own pid for a host-admitted process and an actor
  message, which starts an origin of its own (`Ledger::accept_message` sets it). A collection's,
  reduction's or family's invocation takes its operation's origin instead: a driver materialises
  it with a pid-0 anchor as creator, so the owner's origin is recorded at the operation's admission
  (`ScopeInit::origin`, read through `OperationView::origin`; the review of 2ff8068d: a Task begun
  in a `parallelCollect:` callback had origin 0 and outlived its test). `accept_child` asserts, in
  a debug build, that no record has origin 0. So a grandchild whose creator settled and was freed
  is found all the same (the review of 669bff7e: a walk of the live records' creators broke there,
  and left a grandchild of a settled Task, of a completed `future` and of a scope's fork alive for
  the next test). The cost: 8 bytes more per child record (192 with it) and per `Process` (784),
  8 per operation's scope record, one copied word at creation, nothing at settlement; the clean-up
  is one sweep of the live records. What still lives — a process that
  ignores its cancellation, or a failing test's active actor turn, which the runner never cancels
  (§8.1) — ends with the session: its pool workers are stopped and joined, its transcript kept, a
  session is opened afresh from the same image with the same options — after the old pool stopped,
  so that its collector's count-up (D107) finds the machine as the first one found it — and the old
  one is dropped (`manytalk/src/test.rs`, `Runner::renew`). Chosen over ending such a process
  without unwinding inside the live session, which would need a scheduler and ledger operation that
  leaves its attempts, claims and endpoint records consistent, and would leave an image service's
  turn half-done for every later test: the audit's leftover was `PackageManager`'s walk behind a
  timed-out `sendersOf:`. A normal run opens no second session; a fresh one costs the image's open
  (0.05 s today, 0.19 s at application size) and its pool's start.
- **Knock-ons.** A passing test's active turn stays a report (ADR-022 J row 8; D40, question 8). A
  later test that ends at its time limit, a deadlock or the step budget's `SINCE_CAP` while one
  lives — its work could have caused that end; the budget proper counts the test's own steps alone,
  so reaching it is the test's own end —, or whose failure names one, is run once more in a fresh
  session, and both runs are reported. An assertion's failure, or an error naming none, is the
  test's own and never run again, whatever lives beside it (the review of a7ea1b0d: today's suite
  leaves a `SystemChangeNotifier` turn after 96 passing tests, so a rule taking any failure beside a
  live turn for a knock-on hid real failures).
- **The step budget counts the test's processes.** `Executor::run_until_since(target, first, …)`
  counts the quanta of the processes whose pid is at least `first` — the test's process, its
  children and the actor turns begun after it — and the quanta run for no one process (a driver's
  invocations, a helper's attempt), as `run_until` does, so its count never exceeds `run_until`'s
  for the same run; every step still counts towards `SINCE_CAP` (4) budgets, so a test waiting on an
  earlier process ends. Under the parallel executor it counts the host's worker only, as `run_until`
  does. The test knob `MANYTALK_TEST_STEP_BUDGET` sets a smaller budget at scale 1 for the runner's
  own tests (`a_tests_step_budget_counts_none_of_an_earlier_tests_steps`).
- **Limits in proportion to the image.** The step budget, A.1's 10 s and the grace are multiplied by
  the image's scale, its methods over 20 000 or its classes over 1 300, whichever is larger, at
  least 1 (`test::Limits`); an explicit `--timeout` is not scaled. Until 0.9 it was 12 000 methods, a
  deviation from the approved plan's 10 000, accepted by the integrator: the image then held exactly
  10 000 methods (and 667 classes), so that over 10 000 the next method added would have scaled it by
  1.1. The image of 0.10 passed 12 000 (12 071, and 805 classes), and until 0.11 it was 16 000 and 1 000. The image of 0.12
  has 991 classes, and with a small project over 1 000. Today's image keeps the unscaled
  limits. A scaled run states its scale and lists the tests that passed only
  within the scaled limits (`slow at size`), a report, so that a walk whose cost grows faster than
  the image still shows.

Measured on 2026-12-09 at a7ea1b0d, before the review's corrections (wall-clock runs beside other
work, not holds); the corrections narrow which failures are run again and cancel what the test began
rather than every child begun after it (what a turn began now goes on), and the runs at size met no
knock-on, their one fresh session following a failing test. Today's suite keeps its outcome under
the slice (2 274 passed, 133 skipped; no fresh session, no knock-on) and its wall time, main's
binary against the slice's in turn: under the reference executor 59.5 s and 59.0 s, under the
parallel one with the JIT off 66.5 s and 66.3 s (80.7 s and 76.3 s in a busier first round), with it
on 39.0 to 39.2 s and 39.6 to 40.0 s in three rounds, 1 to 2 % more; with the corrections (the
origin included), again unchanged in outcome, 59.2 s and 58.5 s, 66.9 s and 66.7 s, 39.0 s and
39.5 s. At application size (the audit's point `c30000m10`, 30 667 classes and 310 000 methods, the
limits ×30.7) the suite ends with 1 error with the JIT off and 1 with it on, where main's runner on
the same image ends with 74 with the JIT off (the audit's run: 80 and 61), and no failure names
another test's process (28 there; 30 and 16 in the audit's). The one error is
`McpEndpointTest>>testTheSeamHasNoSecondPath`: nine `sendersOf:` walks of about 35 s each outlast
even the scaled 307 s, and the walk's turn of `PackageManager` they leave is the run's one
fresh session. Of the 47 tests that failed alone it is the only one still failing; 37 and 44 tests
passed only within the scaled limits (`slow at size`), the slowest in 174 s, 5 and 15 of them past
the unscaled step budget. The run takes longer, as the tests main's runner ended at 10 s now
complete: 1 807 s against 1 109 s with the JIT off, 1 547 s with it on.

## Implementation notes of slice WS-K86 (2026-12-11): the test runner's sessions side by side

The profiling round's item B1 (the administrator's decision D187): `manytalk test --jobs N` runs the
selection in N sessions side by side, each a process of its own (`manytalk/src/test/jobs.rs`;
`docs/use/cli.md`, "Sessions side by side"). One job stays the default, and what it does is unchanged to
the byte; the checks and gates run one job this round.

- **One binary, two roles.** The process started selects the tests as before and runs first, in its
  own session and one at a time, the tests whose method declares `<runsAlone>` (below) and the error
  entries of a failed selection. Then it starts one child per share: its own binary with its own
  arguments, so that every runtime option and variable is the child's too, and `MANYTALK_TEST_SHARD`
  set to the share's number (the supervisor's precedent, ADR-035 J.6). The child reads one start
  line from its standard input — the image, and each test by class-table index, selector, name and
  category, so that it selects nothing — opens a session of its own from that image and runs its
  share in name order as one job runs its tests: A.1's limits, the step budget, seeds, soak budgets,
  knock-ons and fresh sessions alike, each child renewing its own session. It writes one `r` line
  per test (the aggregate as JSON) and an `e` line at its end (its replacements and transcript); a
  child whose standard input ends ends at once, so no child outlives its parent. The start line
  travels through the pipe, never on a command line, whose length every system bounds. Nothing in
  the spawn and wait paths is Unix's; a signal's status is read under `cfg(unix)` alone, for the
  report and for the run's exit status (128 plus its number); on Windows a session's abort is an
  exception code, and the run exits 1. The start line carries each test's class index with the
  class's qualified name, which the child checks against its image before it runs a test: an image
  replaced since the parent selected would otherwise run other classes' methods under the parent's
  names (the review of 70773fe4).
- **The sessions' count.** At most twice `available_parallelism` sessions side by side (the review
  of 70773fe4): each holds two of the parent's file descriptors for the run, and `--jobs 1024` met
  macOS's default soft limit of 256 past about 120 sessions, which then failed to start. Above the
  cap the run states it on standard error.
- **The merged run has one job's form.** The lines in the order the tests end, the transcript (the
  process started first, then the shares'), the summary with `, --jobs N: A alone, then K sessions
  side by side` (A the `<runsAlone>` tests, not a failed selection's error entries, which the
  process started reports first too), the reports, the results file's schema with its entries in name order, and the exit
  status. A child that ends before it reported its share — a panic, a verifying build's abort, a
  signal — is named after the reports with the tests it did not report; the run ends with its status
  (128 plus the signal's number) and writes no results file, as one job that ends so writes none.
- **The plan.** Longest processing time first over test classes from an earlier results file's
  `duration_ms` (`--timings FILE`, else the file `-o` names), a class above the run's total over N
  split into its tests (`McpEndpointTest` alone is a third of the suite), a test the file does not
  name counting the median of those it does; without a file the tests are dealt out in name order. A
  test the file names that the run does not select still counts in the median. The plan decides the
  run's time, never its outcome: every share runs its tests in name order.
- **`<runsAlone>`.** A method pragma like `<expectsBoundaryRejection>`, data for the runner with no
  effect on the test (TestCase's class comment). Three tests carry it, those that time themselves by
  the wall clock less the collections' pauses against a bound: `MethodCompilerTest>>
  testLongLiteralsCompileAsTheRustCompilerCompilesThemInLinearTime`, `ParserTest>>
  testLongLiteralsParseInTimeLinearInTheirLength` and `BorrowTest>>
  testTenThousandRangeRegistrationsAreQuick` — the three `scripts/check.sh` and the release gate
  already single out. *Since 2027-01-01 two:* the third compared two times of one run and failed once on a
  loaded machine; the authority tables' tests count instead what a registration looks at, and
  `testElevenThousandRangesOfOneRegion` keeps the rest without a clock. The two classes that serve in real time (`HttpServerTest`, `ToolSessionTest`)
  and `McpEndpointTest`'s helpers wait up to ten seconds of the monotonic clock for an event, not
  for a bound, and kept their outcomes beside 15 other sessions under the parallel executor on a
  loaded machine: they run beside.
- **Order dependence: none found.** Every test class run alone in a session of its own (218), and
  every test alone (2 431), gave the outcomes and messages of the whole run under the reference
  executor. What a session's history does change is report data: the pass traces of some entries (28
  to 177 of 2 431 in the slice's runs, by form and plan: identity hashes, serials, an earlier test's
  `actorTurnEnded`), `leftover_turns`, the turns an earlier test of the same session left, and the
  knock-ons, which happen only beside what an earlier test of the same session left, with their
  `knock_on_*` fields, report and fresh session; a knock-on's outcome is its rerun's, the same under
  every plan.

Measured on 2026-12-11 in a hold under D55 (`crates/mt-conformance/benches/RESULTS.md`, "WS-K86"),
the slice's release binary at L0, medians of three rounds: the whole suite under the reference
executor 56.09 s at one job, 16.47 s at four (3.40×) and 9.41 s at eight (5.96×); under `--parallel`
37.51 s, 10.70 s (3.51×) and 5.90 s (6.36×); every one of the 30 runs 2 298 passed and 133 skipped.
The plan's longest share was an eighth of the total at eight: what eight sessions take over the
ideal 7.0 s is the three tests run alone first, each session's open and the sessions' contention for
the machine. Untimed, on a machine other work loaded to 100 %, 16 sessions kept every outcome under
both executors, the JIT on and off.

## Amendment of slice WS-K91 (2026-12-15): a safe callable over immutable bindings shares one environment

The administrator's decision D189 (round GC0's measures): D.1's activation built one synthetic
`Context` per captured scope level on every invocation — three quarters of the words of
`family_costs`' scaling rows (WS-GC2's census: G.5's body captures `l`, two contexts of 12 and 14
words a body inside `Transaction atomic:`, one outside). Since this slice a callable whose
template holds **immutable bindings only** carries one environment, built with its template, and
every invocation runs in it; every other callable keeps D.1's environment per invocation.

- **The rule** (`capture::ResolvedPlan::shares_environment`): the plan captures at least one
  binding and snapshots no cell — every entry an immutable binding (an argument, an assign-once or
  initialised temporary, ADR-012 §1). Decided once, at construction, for the callables invoked
  repeatedly: `asSafeCallable`/`asSafeCallableUnder:` (`safeCallableCreate`) and a collection's or
  a reduction's common callable (`structured_callable`, F.2). One-shot callables — `childCreate`'s,
  a fork's — and every template with a snapshotted cell build theirs per invocation as before
  (§6.9.4's private cells, F-34.3-037, F-34.3-039, F-34.3-148).
- **Why nothing writes it.** Its slots are the outer slots the block's manifest names. Only
  `StoreOuterTemporary` of the block or of a block nested in it stores into one. The verifier, which
  every compiled block the runtime runs has passed (ADR-005), refuses a store into an argument or
  binding slot, own or outer, and requires a manifest to list exactly the outer slots the block and
  its nested blocks use, a `#mutableCell` exactly for a `var` temporary. No `#mutableCell`, so no
  store. No program reaches the environment otherwise: no `Context` primitive answers an outer
  context, `instVarAt:` refuses runtime-protected objects, and a closure's outer context is always
  a frame's own (`create_block`), never the environment.
- **Why sharing is allowed** (§6.8.2: "the runtime may share code, immutable metadata, and other
  representation components" if the semantics of separate logical environments hold; §6.9.7:
  environments may be represented lazily if reflection keeps them separate). An immutable binding
  reads the same in each logical environment (§6.8.4), and the environment's identity is not
  observable: reflection during an invocation sees its own activation (`thisContext`, its `tempAt:`
  and `tempNames`, its senders), a fresh frame context each time, whose `OUTER` no primitive
  answers.
- **Where it lives.** `safe_callable::ENVIRONMENT`, an appended slot 5 (`SLOT_COUNT` 6): the
  innermost context, or `nil`. A callable without the slot reads as having none
  (`primitives::blocks::shared_environment`), so the five-slot callables of an image an earlier
  binary wrote, and hand-built ones, take the per-invocation path. No layout-version change: ADR-005's
  amendment of this slice.
- **The environment** (`primitives::blocks::build_environment`, `shared`): D.1's contexts, built
  right after the template from the same scratch slot, `for_runtime` (never charged to a lease, as
  the template is not). `PROCESS` stays `nil` — it belongs to no process —, so every reader of that
  slot answers "another process's" for it: `home_status` (`Foreign`), `live_frame_of_context`
  (none), `foreign_cells` and the `Context` primitives' ownership check (`foreign_context`) — the
  last two except for a process without a `Process` object, the boot's, which they answer "not
  foreign" before reading the slot; none reaches it, but the direction is the refusing one. Once
  filled, each context is tagged read-only (`Tag::VALUE`, like the template): a store the rule above
  would have had to miss faults — `rt_set_slot`'s completed-value check, `StoreOuterTemporary`
  through the mode (`Immutable`, a broken layout), the compiled store's tag test sending it there —
  and ends the run rather than reaching another invocation; a `Context` primitive, which takes a
  runtime-protected context only, fails for it. The read-only tag replaces the runtime-protected
  one, so the environment's safety also rests on no program reaching it: a later optimisation that
  built closures over a frame's `outer` (clean blocks) would be refused as forged
  (`Interpreter::is_runtime_closure`) and would have to admit these contexts explicitly.
- **Transactions** (§6.9.10, ADR-019 C.8, C.11). The environment is allocated in the allocation
  frame the template is: inside an attempt in its chunks, so that a retry or an abort discards it
  with the callable and its template and a commit keeps it with them; built before an attempt, it
  is older than the attempt and only read in it. Invocations read it with plain loads, as they read
  the template: no read-set entry, no undo entry, nothing to validate or roll back. A member of a
  transactional family reads an environment its owner's attempt allocated, as it reads the
  callable.
- **Processes and workers.** Several processes, on several workers, run in one environment at once,
  read-only: its slots are written before the callable is published, by its constructor, as the
  template's are. A frame of process B can therefore point into an environment its creator A
  allocated: a future process-local young space (WS-GC3's M3) must publish the environment
  together with the callable, and must not assume that a frame's `outer` is its own process's
  storage. A collection moves it at a stop (ADR-032) like any object; it is traced from the
  callable and from every frame's `outer`. Level 0's outer-read guard (ADR-022 B.2) admits its
  slots by the block's manifest (an immutable binding), as it admitted the attempt-owned private
  environment. The JIT's templates read outer temporaries through `frame.outer` as before.

The census (untimed, release binaries of main d69daec8 and of the slice, G.5's operation over
K = 100 000 bodies, a fixed 8 GiB heap so that no collection falls inside it, the words the active
semispace carved, chunk tails included; the JIT on and off alike): inside `Transaction atomic:`
40.2 → 8.2 words a body on one worker and 40.9 → 8.9 on 15; outside 20.4 → 6.6 and 24.9 → 11.2 (15
workers' chunk tails); at the default heap the run inside an attempt collects once before and never
after. 20 000 direct invocations of a callable over two bindings two scopes deep carve no word;
its twin over a snapshotted cell 524 288. Timed (`crates/mt-conformance/benches/RESULTS.md`,
"WS-K91", two holds at L0 and L1, the JIT off and on): no scaling row is slower; G.5's 10 µs
bodies inside a transaction, window 16, on 15 workers take 12 % less (D38's check 2.89× →
3.28×), an invocation inside on one worker 1.10 µs instead of 1.29, and §34.4's three checks hold
on both arms.

Tests: `SafeCallableTest >> testOneCallableAnswersAlikeFromEveryProcess` (shared and private
callables, captures two scopes deep, in turn, from a parallel collection's and a reduction's
invocations and from eight futures at once; run at 4 and 15 workers and under `MANYTALK_GC_STRESS`),
`testAnInvocationsFramesReadAsAnyOthers` (a walk through `sender` and the activation's reflection, a
handler outside, `TestRunner`'s stack of the signal, a resumption, an `ensure:` unwinding, a
non-local return through it to a live home and to a dead one),
`ConformanceTransactionalCallableTest >> testASharedEnvironmentLivesAndDiesWithItsTemplate` (built in
a committing and an aborting attempt, built before and invoked in both; the retry leg is
`testACallableBuiltInARetriedAttemptIsDiscarded`'s, whose callable over `seen` shares its
environment); `interp.rs`'s `a_callable_without_a_shared_environment_builds_one_per_invocation` (five
and six slots), `every_invocation_reads_a_shared_environment_and_a_store_into_it_faults` (a seeded
store) and `every_reader_of_a_shared_environments_process_slot_answers_another_process`;
`safe_callable_environments.rs` (the environment's shape, which callables carry one, no allocation).

## Amendment (slice WS-K89: a process's events — watched cells and the wait for an event, 2026-12-15)

The administrator's decision D189 (round GC0's M0): the MCP endpoint and its workspaces' sessions
wait for their inputs without polling (ADR-035's notes of the slice). The WS-C notes above foresaw
the primitive ("a `sharedAwaitChange` parking until a cell's version changes would replace the
loops"); it is built as a count of events per process, so that one wait covers many inputs. No
wait reason, process record, bytecode or image format changes.

- **B.1, the event count.** Every process slot carries an event count (`mt_sched::ProcessSlot`'s
  `events`, zero at the spawn). `Scheduler::signal_event(pid)` raises it and wakes the process —
  queued if `Waiting`, the wake left for its next park otherwise, from any thread (`WokenBy::Signal`,
  a moot wake keeping `wake_pending` as a completion's does). `Scheduler::wake_all` raises the count
  of every waiter it wakes, so that a settlement a process watches is an event too; the wake itself
  is unchanged. The count is read by `processEventCount` and compared by `processAwaitEvent`.
- **B.2, the wait.** `processAwaitEvent` (`Processor awaitEventAfter: aCount forMillis: ms`)
  answers `true` at once when the count is not `aCount`, else parks on `WaitReason::Sleep` (B.3's
  timer, wait kind `#sleep`, never part of a deadlock) and its re-executed send answers `true` on a
  changed count — withdrawing the timer (`Scheduler::cancel_timer`) —, `false` at the deadline, and
  parks again on a spurious wake. A waiter reads the count, looks at its inputs, and waits with the
  count it read: a signal after the look ends the wait, and one whose wake a park in between
  consumed is still seen, which `wake_pending` alone could not promise.
- **Watched cells.** `sharedWatchCell` (`SharedReference >> watchAt:`, `SharedQueue >>
  watchPuts`, `watchTakes`) registers the active process for a cell or every cell of a storage in
  `mt_authority::watch`'s registry — keyed by the session's shared heap and the storage's identity
  hash (ADR-001), so that the registry holds no reference a collection must trace; a collision
  between two storages is a spurious signal —; every publication of a value into the cell signals
  it (ADR-019's note of the slice: the choke point). Registering again changes nothing;
  `sharedUnwatchCell` and `processUnwatchAll` withdraw registrations, and the scheduler withdraws
  a process's when it settles (`Scheduler::note_watching`, `watch::unwatch_process`), so that a
  pid's next life inherits none; a dropped session's go at the next registration. A storage with a
  registration carries the `WATCHED` bit of its `STATE` word (ADR-019's note), so that a
  publication into a storage nobody watches costs one sequentially consistent load of that word,
  lock-free and exact, whatever else the operating-system process watches; one into a watched
  storage takes the registry's lock. The slice's two holds (2026-12-15; `RESULTS.md`, "WS-K89")
  found the cost within noise at L0 and L1: family_costs' scaling rows inside `Transaction
  atomic:` at 15 workers and at one, with no watcher and with twenty watched storages registered
  in the measured process, and seven of the eight interpreter rows (`Plain` not measured: the Mac
  slept during the second hold).
- **Watched settlements.** `futureWatch` (`Future >> watchSettlement`) registers the active process
  once among the waiters of the producer's record, the registration `futureValue` makes before it
  parks, without the park.
- **C.4.** The six rows `sharedWatchCell`, `sharedUnwatchCell`, `processUnwatchAll`,
  `processEventCount`, `futureWatch` (process state) and `processAwaitEvent` (suspension), each
  forbidden inside a transaction and a barrier for Level 0 (`corpus/PRIMITIVES.md`).
- **Not changed.** `SharedQueue >> next` and `nextPut:` still wait by `Processor yield`; a consumer
  of several inputs waits with the count instead. (Until the amendment "A queue's wait" below.)

## Amendment (slice WS-SQ: a queue's wait, 2027-01-01)

`SharedQueue >> next` of an empty queue and `nextPut:` of a full one, and the generator's pull, parked
nowhere: they yielded and looked again, held a worker, were `#running` in the diagnostics and in no wait
chain, and a program that waited there for ever never ended. They use the events above now, in two
further forms of existing rows; no primitive, layout, bytecode or image format changes.

- **The wait.** `processAwaitEvent` with a Symbol in place of the milliseconds and a `SharedReference`
  as the third argument (`Processor awaitEventAfter: aCount for: aSymbol of: aSharedReference`) parks on
  `WaitReason::Change`, without a deadline: wait kind `#change`, a cancellation point, an edge to nobody
  in a wait chain. It is part of a deadlock. A shared cell is written by processes of the session alone;
  whoever can still be woken from outside, by a timer or by another session's request waits on
  `WaitReason::Service` or `Sleep`, and with one of those pending nothing is reported. The report reads
  the Symbol and the identity hash of the reference from the parked send on the process's stack
  (`Scheduler::deadlock_report_in_words`, `actor_diagnostics::awaited_change`): "process 1 waiting for
  an element of a SharedQueue (its reference's identityHash is 12345)". A host's input raises the count of its own process
  too; who waits for that takes the form with a deadline.
- **The watch.** `sharedWatchCell` sent as `privateWatchAt:` answers whether the registration is new, so
  that the wait withdraws its own and leaves one that the program has made (`watchPuts`).
- **The order** is B.2's: register, read the event count, look at the cell, park with the count.
- **Sixteen looks first.** Between two processes at work a sleep costs more than a yield. 200,000 elements
  through a queue of one took 0.22 s with yields alone, 1.2 s with a sleep at once, and 0.27 s with 8, with
  32 and with 100 looks before it; through a queue of 16 all of them 0.16 s.
- **`SharedQueue new:` is for many on both sides** (ADR-019 H.3's note of this slice).

Tests: `SharedQueueTest`, `GeneratorTest >> testTheConsumerSleepsUntilAnElementOrTheEndComes`; in
`crates/manytalk/tests` `run.rs` (`futures_run_and_deadlocks_are_reported_under_either_executor`: an
empty queue, a full one, two processes at each other's queue, one whose partner sleeps), `serve.rs`
(`an_actor_cycle_an_evaluation_leaves_does_not_end_the_server`) and `mcp.rs`
(`a_process_at_a_queue_waits_with_an_idle_server_and_costs_nothing`).

## Fix notes (WS-K96, after 0.8.1): fatal errors reported, out of memory at the creator (2026-12-17)

Found by slice WS-K95: under `--heap-fixed 24M` sixty-four Tasks that ran out of memory outside a
lease settled `Failed` with the minimal `VmFault` and printed nothing, on 0.8.1 too, so the
program that waited for them spun with no sign of why, where an unhandled `ZeroDivide` in a Task
prints its report. A.1's loop says `Error(e) → settle(pid, process, VmFault(e)); report`; only the
host's processes were reported, by the command (`manytalk run: fatal interpreter error: …`), and
`Executor::assemble` turned every other process's `Step::Error` into the minimal record and
dropped the error.

**Fix.** `Executor::settle`, the one entry of every process's end under both executors and with
the JIT on or off, reports `Step::Error(e)` of a process that is not `hosted` before anything else
of its settlement — before B.7's rollback and before ADR-018 D.6 parks the settlement of an owner
until its members settle — through the host's `report_unhandled`, the reporter an unhandled
exception's report takes: standard error under `run`, the `Transcript` service under `serve` and
`mcp` (ADR-021 D.5), the quiet record of a test under `test`. One line, `fatal interpreter error
in process <pid>[ '<name>'][ (<role>)]: <e>`, the name the `Process` object's (not a turn's,
whose role names its actor), the role read from the records — `a turn of actor
'<name>' for #<selector>` or `the init turn of actor …` (`Interpreter::actor_label`'s name,
`an unnamed actor (identity hash N)` without one), `a fork of a TaskScope`, `a Task` or `a
Future` (the handle's kind), `an invocation of a structured operation` — and `e` as the command's
line gives it, for an out-of-memory the words requested and the semispace capacity. A host's
process is not reported there: its command reads the raw outcome and prints its own line,
unchanged. The settlement is unchanged: `Failed` with the minimal `VmFault` (C.3). A one-way
turn's failure is still reported to its actor's reporter beside it (ADR-017 C.6).

**Out of memory is a resource failure at the creator** (the administrator's decision of
2026-12-17, D199: "not in the task, but merely where it was created"; the main process's still
ends the program). Before, an out-of-memory in a process other than the host's settled the
minimal `VmFault` like any fatal error, which its creator met as `IndependentFailure` carrying a
`#minimal` description of reason `#vmFault` — catchable, but as a defect of the VM, where a
fork's materialisation that found no memory already settles `ApplicationExhaustion` (§27.6.7).
`Executor::assemble` now settles `Error(Allocation(OutOfMemory))` as C.3's amended row says: a
minimal record, `ApplicationExhaustion` with `DETAIL_OMITTED` and the new flag `OUT_OF_MEMORY`,
because at result assembly the process's frames still root everything it allocated, so a
description made there fails exactly when the process filled the heap itself. The record is made
a typed `ResourceExhausted` (its message `process N ran out of memory outside an allocation
lease`, its `ORIGIN` that process's pid) where it is first observed, in the observer's context,
once the process and its live set are gone: `futures::failure_payload` (`value`, `exception`,
`awaitOutcome`, a transfer receiver's `claim`), `Interpreter::minimal_description` (a
`ScopeFailure`'s, `CollectionFailure`'s or `ReductionFailure`'s entries) and a one-way turn's
report to its actor's reporter. F.2's hook takes the origin a description names
(`FailureEncoder`'s last argument, `mt_facilities::failure::Limits::origin`): `None` at
settlement, the encoding process's as before, and the failed process's pid here. A
transactional operation's member hands in the same record (`settle_family_member`, which
allocates nothing); its owner's delivery of the aggregate, inside the transaction's attempt, is
the record's only observation (a wait on a future is refused there), so the typed description is
made there too, an allocation of the attempt that is discarded with it (the review RV-K96). Where
the observer itself finds no memory, or the encoding inside an attempt retries or exhausts its
witnesses, the `#minimal` description of reason `applicationExhaustion` stands in. A one-way or
init turn's description is made after its settlement, while the turn's frames still root what it
allocated: a turn whose own frames filled the heap leaves no room, and its reporter is told the
failure without a description (the report line names it). Other VM errors keep the minimal
`VmFault`; an element count beyond the allocation limit was among them until 2026-12-28 and
settles as out of memory since: it is what a program asked for, and no fault of the runtime. The typed description is
§19.11's, made by the trusted encoder: F-34.3-182's `IndependentFailure` stays the delivery of a
`#descriptive` or `#minimal` description.

**Tests.** `crates/manytalk/tests/heap_limit.rs`: a Task out of memory under `--heap-fixed 32M`
reports its line and the program goes on with `#failed`, a request's and a one-way turn of an
actor likewise, the reporter told `ResourceExhausted`; `ResourceExhausted` caught from a Task's
`value` — also of a Task that filled the heap itself —, a `future`'s, an actor's reply, and a
`ScopeFailure`'s and a `CollectionFailure`'s entry tagged `ResourceExhausted`, `exception`'s
reconstruction naming the process, an element count beyond the limit the same since 2026-12-28; a
transactional operation's member — `parallelCollect:`, `parallelDo:` and
`parallelReduceFixed:initial:` inside `Transaction atomic:` — a typed `ResourceExhausted` entry,
also when the transaction then aborts; under the reference executor and four
workers with the JIT off and on, each run held to a minute; the main process's out-of-memory
prints its own line once and no other, exit status 1.
`crates/manytalk/tests/serve.rs`: under `serve` a Task's report reaches a subscribed tab as
`transcript.output` and not standard error.

## Note (slice WS-PF6, 2026-12-18 and its review RV-PF6, 2026-12-22: the resized objects' table gone; D205)

The world's table of resized objects that the "Long runs" item above and the list of the world's
state name — `resized`, which "still holds its objects" — is gone: an object `basicResize:` shrank
carries its logical length itself, H0's bit 7 RESIZED and the length in its dropped tail (ADR-001's
amendment of slice WS-PF6, the administrator's decision D205), so nothing roots it and no
indexed-size read takes a lock. The resize is the owner's alone: region 0's objects, a shared
region's, a closure, lent and sealed storage refuse it, and it is forbidden in an attempt.

## Amendment (slice WS-PF7: the stopped workers sleep through a long stop, 2026-12-18)

A.2's handshake spun and then yielded in every wait, never sleeping, since a round completes in
about a microsecond and parking costs 30–100× with a millisecond tail (Evidence). That holds for
the round; it does not hold for the stop it opens. A collection's stop lasts milliseconds, and
every stopped worker yielded through it: in WS-PF3's profile 286 s of 303 s of system time sat in
idle workers held through each stop (WS-PF3's profile, round PF's item C3).

**The rule.** The round's own waits are as before: the leader's wait for the workers to park, its
close's wait for them to leave `PARKED`, a requester's wait to lead. A *stopped worker's* wait — a
parked one's for `released`, a held one's until the leader hands it back — spins 256 looks, yields
64 more (`Backoff::snooze_or_sleep`), then sleeps (`WorkerSlot::sleep`): it raises its slot's
`sleeping` flag, fences (sequentially consistent), looks at its wait's condition and at the job
slot's offer again (ADR-032 B.1: a seat left), and parks when neither holds, for at most 50 ms.

**The wakes.** `Handshake::close` stores `released` (after handing the held slots back), fences,
and then looks at each stopped slot's flag in turn, unparking the slot's registered thread and
taking the flag down when it was raised; every seat offer does the same after its publish
(`WorkerSlot::wake_for_seats`, ADR-032 B.1 as amended). The sleepers are woken one after another
by the leader: no tree, since a serial unpark of 127 sleepers ends within 0.3 ms (WS-AVL) and the
close waits for them anyway.

**No wake is lost.** At every path: (close and release) the waker's store, fence, look and the
sleeper's raise, fence, look are a Dekker pair, so in the fences' total order either the waker's
look follows the raise and sees the flag, or the sleeper's look follows the store and it does not
park; an unpark that lands between the sleeper's look and its park leaves the thread's token and
the park returns at once. (Seat offer) the same pair over the job slot's address and seats, which
the publish stores sequentially consistent. (Retract) a retracted job only narrows the condition: a
worker woken for a seat that is gone looks, finds none and sleeps again until the release. (Abort)
a panic inside a stop with workers stopped ends the process (WS-K88), so nothing waits for a wake.
The sleeper parks only on the thread the wakers unpark: it registers itself as the slot's thread
when its handle moved without registering. `copy_model.rs` checks the protocol with two stopped
workers, a seat offer and the release, and finds three seeded lost wakes: a park without the second
look, the release's looks before its store, and a seat offer that unparks the held worker alone (the
code before this amendment).

**The backstop and its counters.** The 50 ms timeout is a safety net, never the mechanism (Windows
rounds any shorter timeout to its 15.6 ms tick; no `timeBeginPeriod`). The release marks each slot
it passed (`woke`); a sleeper that wakes with its flag still raised after its round's mark was
passed over, which the pairs above rule out, counts a lost wake (`SharedHeap::stop_sleeps`'
`timeout_wakes`, beside the sleeps; 0 in a healthy run, which `copy_tests` asserts over stops whose
workers sleep and finds positive when the release's wakes are left out); so does a waker that
claims a flag and finds the thread it unparks is not the one that raised it (RV-PF7: a handle
moved to another thread). A seat offer that wakes no one is not counted — the release ends that
sleep — and `copy_tests`' offer test, whose sleeper has no backstop, catches it. The measuring build
`gc-log` records each collection's whole stop, from the round's open to its close's end, the wakes
included (`stop_ns`), and the timeout wakes so far, beside the pause, which leaves the close out.
WS-PF3's adaptive skip (park at once after long waits) is left out: on both x86 machines it read
within noise of the plain form (WS-AVW, WS-AVL).

**The readings** (RESULTS.md, WS-PF7; ws-pf7 cd08dacd against main c52e00f6, L0 and L1): the
verifying compact form at 15 workers kept its wall (0.995–0.998) with system time 0.13 of base's on
the Mac and 0.08–0.09 on Windows; at 127 workers on Windows wall 0.975 and system time 0.04; the
ordinary parallel run (63 workers), par15 and scal15 within 1 % of wall. Not flagged by the rule,
but reported: the medians of G.5's 10 µs bodies inside a transaction read 15–17 % less speed-up on
Windows at both layouts, and outside 3.5–4.6 % less. Neither is the mechanism's: the review
(RV-PF7) counted no stop of another worker and no sleep in either row; the inside row's times are
bimodal in both arms (226–257 and 275–318 ms; the slow mode 5 of 13 tries for base, 9 of 14 for
this slice, p = 0.26), its cause unknown, and the outside row's 3.5 % is unexplained. The Mac's
par and scal15 rows were not read (the second hold cancelled).

## Fix notes (WS-MW, before 0.9.0): a park's late look took the next park's wake (2026-12-22)

**The window.** B.2's park publishes `Waiting`, then looks for a wake remembered while the process
ran. The look was a swap of `wake_pending` followed by the transition `Waiting → Runnable`. Under
several workers the process is anybody's from the publication on. When the parking worker is
descheduled between the two, a first wake can end the park, a second worker run the process, and a
second wake find it `Running` and leave the flag for the park to come; the late swap then took that
flag, its transition failed, and the next park found nothing remembered. The process waited for ever
on a wait that was over: a deadlock report when all else was parked (a true one: the detector reads
the slots with the world stopped), otherwise one process that hangs. No moot wake is needed, two
ordinary settlements suffice. The code is slice 1's, exact with one worker, and slice 2 kept it.

**The rule.** A park clears the flag only after its own transition succeeded
(`ProcessSlot::take_remembered_wake`, the one look of `park` and `park_level0_hold`). Then a park and
a wake clear it only where they have just made the slot `Runnable`, before anybody can pick it, and
the pick clears it before the process runs, so the process always runs after such a clear and
re-executes its primitive. The other clears meet no park: a requeue's, a settlement's and an
install's, made by the slot's one holder, and the reference worker's own moot wake (B.2). Where the
clear stands matters: after the push it would lose wakes again (RV-MW's model). A look that comes
late and
meets the next park already published may end that park itself: the flag was meant for it, and one
of the two transitions wins. The look is a load now, so the two pairs — `Waiting` stored, the flag
loaded; the flag stored, the transition tried — are sequentially consistent. By the assembly, not
timed: on Apple's AArch64 the stores stay what they were and a park has one atomic fewer; on Windows'
AArch64 a park and a wake each gain a barrier (`dmb ish`); on x86-64 a park's locked instruction
moves from the swap to the store, and a wake gains one, as does a park that finds a wake. Timed
afterwards on the release Mac alone (slice WS-M3's third hold, 2026-12-22; `RESULTS.md`), against
main at ccb0cbfb: an actor's request and a future, each awaited before the next, take 0.992 to 1.001
of their time at one worker and 0.988 to 1.009 at 15, so neither a cost nor a gain is seen.

**Evidence.** `a_late_look_of_a_park_leaves_the_wake_remembered_for_the_next_park` holds a worker at
the publication and fails on the old look; its neighbour holds it until the next park is published
and checks that the process is queued once. The defect was found by a scratch build that delays the
workers at random and wakes parked processes for nothing: 14 deadlock reports in 136 000 seeds of
three tests, none with the rule, and in each of the 11 traces kept the late look met the slot
`Running`. The unmodified runtime was never seen to lose a wake, not once in 4.6 × 10⁸ parks of a
stress of the scheduler alone. The independent review (RV-MW) enumerated the atomic steps of 2 to 4
workers and 2 or 3 wakes, with x86-64's store buffers too: the old look loses the wake in each of the
12 configurations, the new one in none, and none queues or runs a process twice.

## Fix notes (WS-WK, after 0.9.0): a wake for nothing ends neither a hold nor a wait for a turn (2026-12-23)

**The defects.** B.2 lets a wake reach a process whose wait is not over, because the re-executed
primitive looks at its condition again. That holds only where the step comes back to the place at
which the process waited. In two waits it need not:

- **A script's hold.** `ActorControl >> close` arrives at `#actorClosed` after the transition; held
  there and executed again, it finds the actor closed and answers without arriving. So a wake for
  nothing ended the hold, and what the script ordered after the release happened before it. Seven
  tests of five classes failed so in the scratch build named below, among them tests that cancel a
  claim, a region's creation and a collection's hand-off around their acceptance. The slices WS-K28
  and WS-K29 had closed this for a settlement and for a scope's join.
- **A candidate's wait for its turn** (ADR-020 J.3). A preceding position's grant returns at that
  position's establishment, before the turn's flag is set. A wake for nothing between the two let
  the access through as a candidate's, ahead of its turn: its witness was then contradicted and the
  member executed a second time. The outcome was right, the work wasted, and a test that counts
  executions saw two.

Only a wake for nothing shows either. The parallel executor leaves a wake that found its process
running or runnable for that process's next park (A.2), a completion of the service pool does so
under both executors (WS-K5), and a pid left in a wait list wakes its process later. The defects
were found in a scratch build that delays the workers and wakes random parked processes. The
unmodified build makes such wakes too — with the fix it parked a held process again 320 times in the
soak list at 100 seeds in parallel, and 389 times with `--level0`, a waiting candidate never —, but
the tests that failed in the scratch build passed there before the fix, at 2 497 seeds or more.

**The rule.** `run_one` looks before the step (`Executor::waits_on`). A process whose `last_wait` is
a checkpoint or a turn parks for the same reason again, without running a step, while

- the script's hold list names it at that checkpoint (`Scheduler::holds_at_checkpoint`), or it is a
  candidate of that family still under the `ReExecute` or `Resend` frame it waited with
  (`Interpreter::still_waits_for_turn`); and
- nothing else calls it: no cancellation is requested, masked or not, its transaction is not doomed
  and its turn has not come (`Interpreter::family_calls`).

What else a wake was for therefore reaches the step as before. A cancellation is delivered at the
hold. While a masked request is pending the step runs at every wake, one for nothing too, and waits
again only where it comes back to the checkpoint: `ActorControl >> close` in a cleanup, held at
`#actorClosed`, goes on before the release then, as it did before the slice. A doomed member abandons at its quantum's poll; a turn
promotes at the same poll, a candidate held at a checkpoint included, which is then held on.

**Nothing is lost between the look and the park.** A release takes the entry off the hold list
before it wakes; the turn's flag, a doom and a request are set before their wakes. A wake that comes
after the look finds the process `Running`, is remembered, and the park answers `WokenMeanwhile`;
the next look sees what it was for.
`a_release_between_the_look_at_a_hold_and_its_park_is_that_parks_wake` (`mt-sched`) makes that order
for a release.

**The family's join** (WS-K29's follow-up). A held owner is one more held process: only the release,
a cancellation request or a doom lets its step run. A member's hand-in wakes the owners registered
with the scope, and an owner registers after `#scopeJoinParked`, so a hand-in never ended a hold at
the first arrival; it could at a later one, through a registration left from the wait before. Now it
does at none, and the contribution waits for the release.

**The cost.** Without a script a process woken from anything but a checkpoint or a turn pays one
compare of `last_wait`; a candidate woken from its wait pays the look, a few loads and no lock. In
the whole suite under the reference executor, its scripts included, 11 217 of 44 489 159 runs of a
process made the look (counted, not timed). `last_wait` is consumed by a look that lets the step
run, so there is one look for each wake; a join's step still reads it and consumes it itself.

**The reference executor.** A look that lets the step run changes nothing the scheduler decides
from, while one that parks the process leaves a draw from the seed out (`Scheduler::next_quantum`).
In the whole suite at ten seeds, without Level 0 and in both its forms, no look parked a process. In
the soak list at 20 seeds, in the same three modes, each run is the same step for step before and
after — which process ran, for how many steps, in which order — but for two tests of the
`SystemChangeNotifier`, whose runs differ between two executions of the old build as well.

**Tests**, each failing without its part: `a_hold_outlasts_a_wake_for_nothing` (`close` at
`#actorClosed`, both executors), `a_cancellation_ends_a_hold_that_outlasted_a_wake` and
`a_hold_a_masked_request_passed_never_parks_its_process_later` (a look at every run would park the
process at a hold it has left), in `mt-interp`'s executor tests;
`a_family_join_held_at_scope_join_parked_woken_before_its_release_holds_on`,
`a_candidate_woken_for_nothing_waits_on_for_its_turn` (a primitive's access, a bytecode's, a nested
admission; both executors; without Level 0 and in both its forms) and
`a_cancellation_and_a_doom_end_a_candidates_wait_after_a_wake_for_nothing`, in its transaction
tests. Each wakes the parked process from the host and finds it parked again with no step run. The
unit test `a_candidate_waits_for_its_turn_until_its_turn_or_a_doom_calls` asks the two predicates
alone.

**In the scratch build**, in parallel, the nine tests that had failed — seven at a hold, among them
`ActorTest >> testActorClosedFollowsTheTransition`, whose observer waited for a close that no longer
held, and two at a turn — fail at 400 seeds without the slice and pass with it, without Level 0 and
with `--level0`. The soak list at 100 seeds, in all three modes, has one failure left, a test's: a
tool session's test took `inTransaction` from a row whose process was out of its slot at that look.
It and two that look the same way now repeat the look until the row shows it.

## Amendment (slice R7a, 0.10.0): the end of a receiving process cancels its producers (2026-12-24)

**The defect.** The termination's sweep (`Ledger::abandon_endpoints_of`) abandoned every unclaimed
endpoint of the process and asked nothing of the producers. §4.20.4 gives the termination "the effects
of explicit abandonment", and §4.20.2 counts the request for the producer's cancellation among them.
The sentence of §4.20.4 that the producer "remains subject to its own cleanup, settlement, and service
guarantees" had been read as an exception from it. It says how the producer ends, not that nobody asks
it. In 0.9.2 a producer nobody could claim from ran to its end, and one that waited for something that
never came stayed for good.

**The change** (ADR-041 K, whose offers R7 adds at the same place). The sweep's second pass already
takes the terminal records whose producer has not made its endpoint step in batches of sixteen, and
looks at the producers with no ledger lock held (D.1's order: a child shard before the endpoints). For
each producer whose endpoint was abandoned before a publication it now calls `Ledger::request_cancel`,
which sets the word, and hands the pid to the caller's `wake`, the scheduler's. `abandon_endpoints_of`
has a fourth parameter for that. No record changes its layout, and nothing allocates.

- **Which producers.** A record that is `Abandoned` and names no region was never published. One that
  names a region was: its producer is past its offer, its unit is discarded in the first pass, and it is
  not asked. The producer of a claimed, failed or cancelled endpoint is not asked either.
- **Asked twice.** The producer of an endpoint that the process had abandoned itself, and which still
  runs, is asked again. That changes nothing (§8.4).
- **Nothing waits.** The endpoint is abandoned before its producer can notice the request. The outcome
  of the receiving process is published while a producer may still run a cleanup block, which runs once
  and to its end. A producer inside its publication is masked, as for an explicit abandonment: it
  publishes, and its unit is discarded.
- **Actors.** A receiver that a turn creates names the process of the turn, so it ends with the turn. A
  request in transfer mode has a turn as its producer. One that has not started is asked too: its turn
  starts, takes the request at its first safepoint and does nothing. It is not withdrawn from the
  queue, as `Task >> cancel` would withdraw it, since that allocates; §15.6 leaves it open.
- **The private endpoints of a transfer collection** are disposed of by their operation, which settles
  before its owner does. They are not concerned.

**The offers of a supervised producer** (slice R7, ADR-041 K; §19.12.12). `EndpointRecord` has one field
more, `channel`, the producer's offer channel, which `bind_producer` sets. An explicit abandonment and
the sweep's first pass close it, under the endpoints' lock, in the event that makes a `Pending` endpoint
`Abandoned`. The word and the wake follow as before. The handle has the slot `SUPERVISOR` (C.2): after
the endpoint has settled its record is gone, and only the handle can say whether its producer was
supervised, and by whom.

**Tests.** Three had expected the producer to go on and deliver late, and are turned round: F-34.3-031's
first order, F-34.3-197 (an actor closed while its turn waits for a transfer) and `mt-facilities`'
`recipient_termination_abandons_and_discards`. In each the producer's cleanup block is held, and the
termination is over before it ends.
`ReceiverTerminationTest`: a producer that is parked, yields, computes or joins a child; a receiving
process that returns, fails or is cancelled; forty producers; a claimed result's producer.
`ActorMailboxTest`: a turn's receiver, and requests in transfer mode, one running and one queued. In
`mt-ledger`, `a_termination_asks_every_producer_that_has_not_published_to_cancel`: the order of the word
and the wake, no lock held, and who is not asked. All but the tests of who is not asked fail without
the change.

## Amendment (a failure description with the offer that lapsed, 2026-12-24)

Foundation 0.10.0, §19.12; [ADR-041](ADR-041-restart-offers.md) H. The encoder of F.2 receives a `Failed`: the
exception, and the record of the restarts that its process or transaction offered. Where there is one it
makes an `OfferDescription` with a second description of the exception, the summary, in the same payload
(`mt_facilities::offers`). `FailureDescription` has three slots more: `lapsedOffer`, and in a summary
`exceptionClass` and `withheld`. `IndependentFailure` and the typed reconstruction answer `lapsedOffer`
too. A process that offers nothing pays a walk over its frames when an exception ends it.

## Amendment (2026-12-24): the body of a child has no home

**The defect.** D.1's entry activation, `activate_safe_callable`, is a block's frame without a
closure. It left the frame's `home` at `Oop::NULL`, which says "a method's frame, its own home", so
that `materialise` made the body's own context the home of the blocks made in it. A `^` in such a block
found that home alive and returned to it: the child ended with the value (§6.8.8 "Boundary invocation
does not rehome a block's non-local returns"). A `^` in the body itself read the frame's empty home
and signalled `CannotReturn`, which is what the tests asked. It was so from the first interpreter on.

**The rule.** A block's frame names its home, or `nil` where it has none; `Oop::NULL` stands for a
method's frame alone. The entry activation sets `nil`, and `activate_block` does for a closure without
an outer context. `home_status` reads `nil` as dead; `materialise` hands it on as `HOME`, as the
contexts of an imported environment always had it. `materialise` asserts the rule in debug builds and
does no more work than before.

**Which activations this concerns.** Futures and tasks, forks, the invocations and the members of
parallel collections and reductions, and a safe callable invoked in its own process, whose block has no
`^` (§6.9.6). Every other block the runtime starts — a handler, a cleanup, the block of a transaction,
a scope or a commit action — is a closure and has its maker's home; an actor's turn, its initializer
and a doit are methods. Compiled code has no rule of its own: a `^` leaves to the interpreter.

**What a program sees.** `CannotReturn` in the child at such a `^`, but for one that leaves a cleanup of
a cancellation or of an abortive exit, which is not performed (§8.3, §18.4: `invalid_return` reads a
home of `nil` as one that was not entered while the cleanup ran). `Context >> home` answers `nil` for
the body and its blocks, `isBlockContext` true.

**Images.** The format is unchanged. No image holds a block with a `^` made in a child: the build
refuses to save an actor that holds a child's storage. A context of a safe callable's body that an
older build saved names itself as its home; `Context >> home` answers it, and no return reaches it,
since its process has ended.

**Tests.** `ChildReturnTest`, and F-34.3-042's test for a nested block; each test of a `^` in a child
fails without the change.

## Amendment (0.10.0): a host call and the queue behind its caller (2026-12-24)

**The defect.** A worker that waits in the operating system with a process in hand keeps its deque.
The others steal only when their own deque and the injection queue are empty (A.2). While each of them
had a process that never parks, what was queued behind the caller did not run for as long as the call
lasted: with a full pipe, until somebody read it. §27.2 promises runnable work service, whatever
another process waits for. 0.9.2 and before have the same.

**The mark.** A worker is marked as stalled while it is in a host call that may wait:
`Scheduler::mark_stalled` answers a guard, `Stalled`, whose end clears the mark — at the return, on an
early return, while a panic unwinds. One bit per worker, 64 to a word. It says that the worker waits
inside a step with a process in hand, not for what: another wait of that kind can take the same guard,
and those who look need to know nothing of it. On every eighth pick, where a worker looks at the
injection queue before its own deque, it now looks at the marked workers of its pool too. It takes one
process, the front one of the highest band in the first marked deque that has any, and runs it at once.
The two looks take turns at being first, since either of them can find work every time. The round over
the marked workers starts one further each time, so that a worker found in one short call after the
other does not hide one that stands in a long call; a start at the pick count, as an ordinary steal has
it, would be the same worker at every look in a pool of four or eight. Queues, counts, priorities and
`queue_at` are what they were; the caller's deque stays its own, and what nobody took when the call
returns runs there.

**One process, not half the deque.** An ordinary steal takes half, for a worker whose own deque is empty:
whoever moves gets nearer to the front. A worker that looks at the marked ones has work of its own.
What it took beside the process it runs would go behind that work, and where many processes make short
calls, every look finds a marked worker, so the oldest processes would go to the back again and again. The
first version did so. Driven step by step, two workers that take turns, with 24 processes each that all
end their turns in a call, left 14 of the 48 without another turn in 20,000 rounds. In 4,400 such
arrangements — 2 to 12 workers, 1 to 40 processes each, five orders of the workers, every process or every
second one making calls — a process had at most two turns in 1,000 rounds in 9 with half a deque, in 3 with
eight processes at most, and in none with one. A process now leaves its place in a deque only to run.

The price is a slower drain behind a long call: beside one busy worker the last of 40 processes runs at
that worker's 313th pick, with half a deque at the 41st. The wait has a bound: eight picks for each process
in front, more where several marked deques or the injection queue share the looks. A worker that runs out
of work takes half as before.

**Which calls.** All that go through `Interpreter::in_host` — output, its flush, the reports — and all
of `host_operation`: `fileAppend`, the `sources…` and `journal…` calls, the synchronous net calls, which
listen, close and shut down, and the clock and the entropy too, since each of them waits for a free thread
of the service pool. `netAccept`, `netRead`, `netWrite`, `fileRead` and `fileWrite` park their process and
keep no worker, but for a `fileWrite` under a sources root, which takes this path as well. And the
executor's four reports of an internal error. One function takes the guard for all of them,
`Interpreter::in_operating_system`, which also tells a transaction that runs alone that the worker is
away (the amendment on the wait kind `#precedence`). The mark ends with the call, also where the worker
stays away because such a transaction runs by then. Not the
compiler and the class definitions: they compute, as a long primitive does. No host call is made within
another (`in_host` leaves the interpreter without a host, and a host has no interpreter); if one were,
the inner guard would leave the mark to the outer.

**A push during the call.** The worker's own thread makes none, and completions come from the pool's
threads and go to the injection queue. But `spawn_parallel` claims a polling worker first and pushes
into its deque afterwards, and by then that worker can have found other work and be in a call with it.
The next look finds the process there. That push wakes nobody, because it counts on the worker it
claimed; so the pusher reads the mark after it and wakes a sleeping worker when it is set
(`wake_beside`), and a worker that enters a call with something in its deque wakes one as well. While
nobody sleeps, that wake is two loads: whether a worker of the pool polls, and the idle bits.

**Memory order.** The wake rests on one pair of accesses, all four sequentially consistent:

| | first | then |
|---|---|---|
| the caller, `mark_stalled` | sets its mark (`StalledWorkers::mark`) | reads the length of its deque |
| the pusher, `spawn_parallel` | publishes the length (`RunQueueGuard`'s drop) | reads the mark (`is_marked` in `wake_beside`) |

Of a call and a push at the same time at least one side sees what the other wrote. Weakened to
release and acquire, or in the other order, both could miss, and the process would wait for the end of
a sleeper's idle slice. The look on the pick path is not part of the pair, and a relaxed load: it
publishes nothing and reads nothing but the mark, and what follows from it is a steal, which takes the
deque's lock.

- *A mark seen after the call* leads to a process taken from a worker that is back at work. That is
  allowed at any time: every worker without work does it.
- *A mark not yet seen*, or a deque whose lock is taken at that moment, costs time and nothing else. The
  mark stays for as long as the call lasts, a store becomes visible to the other threads in finite time,
  and each of them looks again on its next eighth pick. A process that computes without a yield runs on
  for up to 64 quanta between two picks, so a look can be 512 quanta away.

**A stop of the world.** In `in_host` the worker is idle for a stop, in `host_operation` it is not, and
the stop waits for the call as before ("What remains"). The mark is set before the roots are lent and
cleared after they are back; in between the worker touches no queue.

**The reference executor** has one worker and no deques: nothing is marked, nothing drawn, no order
changed.

**Not chosen: handing the deque to the injection queue before the call.** It moves the whole queue, two
locks and a look-up of the slot for each process, at every call that finds one, and the worker's next
pick takes a share back: with many processes that each read the clock, work in proportion to the queue
at every pick. And it misses the push during the call without a check like the one above.

**What remains.** What is queued behind any of these still waits while no other worker of the pool is
out of work:

- a primitive that computes for long, the product of two very large integers for example, or a
  compilation. A look into other deques whether marked or not would cure it; its price has to be
  measured first;
- a call in a pool of one worker, or one whose workers are all in such calls;
- the host's own work on worker 0's thread between two slices of `serve` and `mcp`.

And a collection waits for every call of `host_operation`. From the next collection on all processes stand
still until such a call returns, those behind the caller among them, whatever the mark says. The calls of
`in_host` lend their roots and have no such limit.

**Cost, not measured:** two atomic read-modify-writes and a load per host call, one load per 64 workers
on every eighth pick, one load at a spawn into a polling worker's deque. Where many processes read the
clock, workers are marked often, and a look then takes a process whose own worker is back at once.
With many processes that make short calls all the time the turns also get less even: a look does not
care which deque is short, and whoever sits in a short one comes round more often. Of 400 tasks on 8
workers that each read the clock and yield, 500 turns each being even, the fewest turns were 140 to 235
and the most 2,901 to 7,003 in four runs, against 337 to 394 and 927 to 1,297 without the mark. Nobody
was left out.

**Tests.** `mt-sched`: a worker that always has work empties the deque of a marked one, and does not
without the mark; of two workers whose processes all make short calls every process goes on running; the
two looks take turns, and so do the marked workers; a sleeping worker is woken by a push during the call
and by a call after the push; pools, and more than 64 workers; the guard. `mt-interp`,
`a_process_queued_behind_a_host_call_runs_during_the_call`: a host that lets the call return only once
the process behind the caller has ended. `manytalk`,
`output_nobody_reads_holds_up_no_process_queued_behind_it`: a pipe that is read only after every task
had turns beside the writer.

## Amendment (a transaction that runs alone: the wait kind `#precedence`, a worker that is away, 2026-12-24)

ADR-019's amendment "A bound on the discards of a transaction" (§16.8.2) needs three things of the
scheduler.

- **`WaitReason::Precedence`**, kind `#precedence`: a process that such a transaction holds back, or a
  transaction that waits for the session's token. It is a cancellation point and counts for the
  deadlock report as any wait. `WaitReason::is_for_own_family` classifies every reason.
- **A worker's published word** (`WorkerRun::turn`): it runs something, or nothing, or it is *away*,
  in a call of the host that may wait in the operating system. The pick sets it before it asks whether
  a transaction runs alone, and the transaction asks for the words after it has changed the state, so
  one of the two sees the other. A worker whose call returns beside a transaction that runs alone
  stays away until its run ends, but counts as running for what goes on in that run: the settlement of
  a process that ended fatally, and a driver's look before its next position (`Scheduler::run_on`). It
  is not the word of the diagnostics and is never answered to a program.
- **Entries set aside** (`Scheduler::put_aside`, `take_back`): while a transaction runs alone, a pick
  that is not of its family leaves the queues and stays `#runnable`. The end of the pause queues all
  of them again, in the order they were picked.

A primitive that blocks its worker remains a bug (above). The calls that do it all the same are away:
output to the command's reader in `Interpreter::in_host`, which also lets a stop of the world pass,
and the host's synchronous services in `Interpreter::in_operating_system`. A transaction that wants
to run alone does not wait for them.

## Amendment (the encoder asks for every cause, 2026-12-26)

F.2 reads by trusted access, and `FailureDescription of:` asked for the exception alone before it. The
causes were read without a question, at a settlement and at an abort boundary too. So a process could
have the text and the class of an exception described that it may not read itself, if it held a
reference: one in storage that is lent, or that of a running sibling in a slot which both borrow in turn.

- **Every cause is asked for as the exception is**, before anything of it is read, its class included
  (§19.11.5: "Extraction must respect the source execution's valid access"; `Encoder::readable`, which
  the projections have asked from the start). A cause that may not be read ends the chain, and the
  description is `TRUNCATED`. That is no error, and nothing says which cause it was.
- **With whose authority:** that of the process that encodes. At a settlement it is the producer, whose
  leases go back after the description is made. A cause in a borrow that it still holds is told.
- **The list of children** of a structured failure (`failures`) is asked for as well, and read through the
  process's mode. A program can write the field: what is no Array, or may not be read, is left out as a
  whole, `TRUNCATED`. Something else than an Array ended the run with a fatal error before.
- **The exception itself** was not asked for at a settlement and at an abort boundary, because the text did
  not say what an outcome tells then. It does now: the next amendment.
- **A candidate** (ADR-020 J.3) may not learn that an earlier position holds what it describes, and an
  export cannot wait as an access does. `Encoder::readable` gives its speculation up
  (`WitnessLog::give_up`), as for a witness that has passed its bound (F.6): it waits for its turn and
  runs again as the head. An object in a `#projection` field was described as unreadable before, or
  not, as the candidate was faster than the position before it or slower.

Tests: `ConformanceWithheldCauseTest`; `TransactionalCollectionTest >>
testACandidateDescribesWhatAPrecedingPositionHoldsAtItsTurn`.

## Amendment (a failure whose exception may no longer be read, 2026-12-26)

§19.11.5 now says when access is judged: "when the failure is described". A process that signals an exception may
write it. But a cleanup block can return the storage before the outcome is made. An own exception never lies in
storage that can be lent (§4.14.5); one that a settled child has left in an explicit region does. Such a failure
was described with its text, by trusted access, although the process could not read it any more.

- **`encode_one` asks first** (`Encoder::readable`), for the exception as for every cause, with the authority of
  the process that encodes. Its leases go back after the description is made, so whatever it still holds is told.
- **Without access** the description is `#descriptive`: the protected type tag and the schema where the class has
  one, else the class name, no text, no field, no cause, no child of a structured failure. It is `OMITTED`, and
  `TRUNCATED` since nobody looks for causes. The failure stays established. Where the delivery needs a typed
  description, §19.8's rule applies as before: a `TransactionFailure` or an `IndependentFailure` stands for it. A
  cancellation that the failure has taken the place of is still told (§8.9): it is the process's.
- **The class comes from the object's header.** The allocation writes it, and only a collection writes the word
  again, when it moves the object. Every send reads it before any question of access. An edit that changes a class
  makes another class object with an index of its own, and the objects of the older one keep theirs (ADR-021 C.5).
  The name and the schema are read from the class object, at the description. No slot of the exception is read.
- **A part that may not be read** is treated as unsupported by itself: a cause ends the chain (for the failure of a
  scope's body the scope failure has a description that stands in its place, ADR-041 H.4), the list of children
  is left out, a projection says `#unreadable`. A text, a number and any completed value has no owner and can
  always be read. A `messageText` that is something else, and may not be read, sets `OMITTED`.
- **A lapsed offer keeps its summary**, and the description takes nothing from it. For that it has to be
  described where it is made: ADR-041 H.3.
- **`FailureDescription of:` still refuses** an exception that the caller may not read, with `InvalidArgument`.
  Nothing has failed there; a program asks and can handle the answer.
- **At an abort boundary nothing is lost** on the way from the signal: no lease is returned in a transaction
  (§4.16.1), and the grants that end with a scope end after its failure has been described. The encoder asks there
  too, by the same function.

Tests: `ConformanceWithheldFailureTest` (F-34.3-865, F-34.3-866).

## Amendment (C.4, G row 2: an accepted child that cannot start settles, 2026-12-27)

`childCreate` materialises its child after the acceptance. The fault hook's denial there settled the child
with a minimal failure (`X-27.6.10-02`), and nothing else did: where the heap itself refused the child's
`Process` object, the error went to the creator, as an error of its own instruction. It ended, the main
process with the program, any other as D199 says. The accepted record stayed without an outcome, and with
it a tag credit, for the rest of the session: §27.6.7 demands that such a child stays accepted, records a
safe failure and settles. Nobody waited for it, for the creation had not answered its handle yet. A fork, an
invocation of a parallel operation and an actor's turn settled already where the heap refused them.

**Rule.** After the acceptance no error of the start is the creator's. The child settles with a minimal
failure, `ApplicationExhaustion` where an allocation was refused and `VmFault` for anything else, and its
tag credit goes back; the creation answers the handle. Where the heap was full the record is that of a
process out of memory, which its creator observes as `ResourceExhausted` (D199). A fault is reported in
one line, as the executor reports it for an invocation (`Interpreter::reason_not_to_start`). The same now
holds for a fault of a fork (ADR-018 E.3), which had ended the scope's owner. An operation's invocations
need nothing of this kind: its admission only requests their drivers (`Interpreter::materialise_ready`),
which cannot fail, and a driver settles the invocation that it cannot start (ADR-018 G.1).

**Test.** `mt-interp`'s `an_accepted_child_that_cannot_start_settles`: the heap refuses each allocation in
turn of a future, a task, a fork and a parallel operation. On 0.9.3 the first two leave a child behind.
In `jit.rs`, `a_comparisons_working_storage_that_cannot_be_had_is_the_existing_out_of_memory` meets such a
future among its cases. An injected failure is not a full heap, so both observe an `IndependentFailure`.

## Amendment (a primitive's arguments, 2026-12-27)

A primitive takes a certain number of arguments, and `<primitive:>` is open to any method. Nothing compared
that number with the number of arguments that the method has. The exception markers have the same need: the
search for a handler, the unwinder, a restart and an answer plan take the arguments of the activation that
the marker names.

**The rule:** a method that has fewer arguments than its primitive takes has no primitive. Its body runs, as
after a primitive that fails.

- **Where it is asked:** in `Interpreter::resolve_primitive`, which every send's primitive comes through, and
  which runs on a miss of the method cache alone. The resolution is what the cache keeps, so a hit costs
  nothing new; compiled code sends through the same cache, and its inline caches hold methods that resolve to
  their body. A method that is replaced is resolved again with the next epoch, as before.
- **The numbers:** `mt_interp::primitives::ARGUMENTS`, one for each row of the registry's three tables. Where
  methods with different numbers share a primitive, such as `blockValue`, it is the least, and the primitive
  looks at the number of the send itself. A test holds the table against the registry in both directions and
  against the corpus: a row without a number, or with another than its methods have, fails it.
- **More arguments** than the primitive takes stay allowed. It does not read them.
- **Nobody is told.** The method is compiled and installed as before, and its body runs in silence. Both
  compilers know the primitives' names already; to refuse such a method where it is compiled is noted for
  0.11.
- **The markers are for the corpus's own methods.** Of any other method that has one, this rule asks only the
  number of its arguments. What they have to be is a matter of whoever reads the marker: ADR-040 for a
  restart's, ADR-041 for an answer plan's.

Tests: `every_primitive_has_its_number_of_arguments` in `manytalk`'s `tests/compile.rs`,
`PrimitiveArgumentsTest`.

## Amendment (C.4: the arguments of a child's block, 2026-12-27)

A child evaluates its block with no argument, and `childCreate` did not ask whether the block takes any. The
difference showed when the accepted child was started, as a fault of the runtime: in 0.10.0 it ended the
creator, the main process with the program, and since the amendment on a child that cannot start it was a
`vmFault` of the child. It is an error in the program that calls `future`, so it is told there.

**Rule.** An operation that takes a block for another process determines how many arguments the block may take,
and rejects one that takes another number with `InvalidArgument` before effect, also where its input is empty
(§6.8.2, §4.11.4, §11.2). There is no child then (§6.1), and the block is not activated.

- **`childCreate`** takes a block of no argument. It asks after the transaction, whose
  `TransactionEffectError` comes first as with `scopeFork`, and before it reads the plan, the transfer receiver
  or the pool. So `future` and its forms and `Task execute:` and its forms refuse alike.
- **`scopeFork`** (none, or the `ChildAuthority`), **`collectionRun`** (one, or two with the authority),
  **`reductionRun`** (two or three) and **`Generator on:`** (one) asked already.
- **`parallelSort:`** takes a block of two. It asks before it cuts its slices (ADR-018 F.7). Before, a wrong
  block was a `CollectionFailure` of the callbacks, and nothing at all where there was nothing to compare; an
  argument that is rejected for some input is rejected for an empty one (§11.2).
- **`asSafeCallable`** makes a callable of any block: whoever evaluates it gives the arguments, and
  `numArgsError:` answers a wrong number there.

An operation that takes a block for another process declares it, `<boundaryBlock: position kind: #kind>`
(ADR-013). The test goes by that declaration, so an operation added later is tried as well: it fails the test
when it does not ask, and until the test has been told how many arguments its block may take.

Test: `BlockForAnotherProcessTest`, which tries each of them with blocks of 0 to 4 arguments, and also the
operations that keep their block in the calling process.

## Amendment (what identifies an activation, 2026-12-28)

§28.1 has the identification of an activation answered, "its process, its method or block, its selector, and a
source position", for a live and a dead context of the own process, and for another process as far as the home
descriptor permits. `Context >> selector` sent `selector` to a `CompiledBlock`, which has none, so a block's
context did not understand it and did not print.

- **`selector`** of a block's activation is that of the method the block is written in, however deep it is
  nested. The table names `nil` where an operation may answer it, and not here. The block's capture manifest
  holds that selector in its home descriptor (§6.8.8), so nothing is granted. `TestRunner` and `ToolSession`
  name a block's activation by the same method.
- **`printOn:`** writes `[] in Class>>selector` for a block, once, as a test's stack does. The class is that of
  the receiver, as for a method. The body of a child or of a safe callable has no home (amendment of
  2026-12-24), and its receiver is `nil` unless the block uses `self`: there it is the class that the method
  was compiled for.
- **The other accessors** do not take the code of a block for a method. `tempNames` asks which it is.
- **Not changed:** the receiver of a dead context, or of another process's, is still answered, and printing reads
  its class. That belongs to the deviation "contexts of live activations only".

Test: `ContextReflectionTest`, in every kind of process, after the exit, and by another process while the
activation runs and when it has ended.

## Amendment (a send that a primitive makes, 2026-12-28)

`perform:withArguments:` is a primitive that sends the message it has been given in place of its own, from its own
function. Where that message was a `perform:withArguments:` again, the second primitive ran within the first, and so
on: from some thousand of them on, the stack of the thread overflowed, which ends the whole program. An Array that
holds itself as the arguments makes a chain without an end, which nothing could stop.

**The rule:** at most 16 sends of primitives run within one another (`NESTED_SENDS`). `Interpreter::send`, through
which every primitive sends, counts them. The next one is not made there: it pushes a `Resend` frame over the
receiver and the arguments (B.2) and returns, and the run loop makes the send at the next step of the process, with
the native stack empty. The count is the worker's, since the stack is: when a process waits, yields or ends, all of
these sends have returned, so that it is 0 whenever a worker takes up a process. A debug build asserts that at every
`Resend` frame.

- **What it costs:** two additions for a send that a primitive makes, and nothing for any other send. The sends of
  bytecodes and of a frame's step do not come through here.
- **What it is for the program:** a loop like any other. The step is a safepoint, so the process can be cancelled there, it
  gives way at the end of its quantum, a collection stops it, and its steps count towards a limit. What the last send
  answers or signals is that of the first.
- **An attempt of Level 0** is dropped at the seventeenth, as where it would wait.
- **A host's entry send** (`Interpreter::start_send`) may be such a chain. No activation lies below its `Resend` frame, so
  where a primitive answers it, the process ends with that value.
- **`value` to a block that is refused** (`Interpreter::invoke_block`) is sent at once at any depth. The primitive that
  evaluates the block may need the frame that this pushes: `Transaction stepLimit:during:` binds its limit to it,
  and it is the error's then. No chain comes of it: the primitive fails into a method's body, or the error's `signal` is
  counted.
- **`value` to another object in place of a block** is counted. A cleanup of `ensure:` may be any object, and its `value` a
  primitive that completes a handler: the unwinding goes on to the next cleanup within that primitive.
- **The `Resend` frame** has the number of arguments in 32 bits now, where B.2 gave it 16: a parked primitive has few, but a
  send that `perform:withArguments:` makes has as many as its selector has colons. The size of a frame is as before.
- **Who sends so:** `performWithArguments`, through which all the `perform:` forms go, those of a stand-in too;
  `actorMessageRun`; and the runtime, which sends `signal` to an error that it has made, and `value` in place of a
  block that is none. A program can make chains of these as well: with a method `signal` of its own in the class of an
  error, whose primitive ends in the same error, and with cleanups as above.
- **What is no such chain:** methods and blocks that call each other. They push frames, as ever.

Test: `SendMadeAgainTest`, with chains around 16 and of 20,000, some of which end in a wait or are repeated with their
transaction, and with two that have no end, until a cancellation or a limit of steps ends them.

## Amendment (a cause keeps the failures of its children, 2026-12-31)

A structured operation's failure can be the cause of another failure: that of a parallel collection in the body of a
scope is the cause of the scope's failure, and a handler may name one as the cause of its own. F.2 encoded the
failures of children for the outermost exception alone. The description of such a cause had empty `CAUSES`, and
`TRUNCATED` was false, though §19.11.9 has truncation marked. Who read the outcome learned that the collection had
failed, and not of what, nor that something was missing.

**The rule** (F.2; ADR-020 F.2 for an abort boundary). Every link of the chain that is a structured operation's
failure keeps the descriptions that it retains, as the `CAUSES` of its own description. The chain itself stays flat:
the links are causes of the root.

- **One bound for a description** (§27.6.6, §19.8). The root's own entries come first, all of them. The other links
  share, the nearest first, what these leave of the entries that one operation retains (`Limits::aggregate_entries`,
  16). The descriptions that must be made again are one payload together, and `Limits::child_failures` counts them
  together. So a chain of such failures brings into a description what one of them could bring before.
- **What is left out is marked where it was lost:** `TRUNCATED` on the description of the link whose entries are
  missing, and on no other. So is a failure of the operation itself (`StructuredFailure >> operationFailures`), of a
  link as of the root. It is none of a child's (§10.5), was never among the causes, and was dropped without a word. And
  so are all children under `FailureDescription of:`, which describes the exception and its causes alone.
- **What the recipient may hold** is judged for these children as for the root's (§19.11.10): the same function takes a
  description as it is where the recipient may have all that it holds, and makes it again without the rest.
- **Exhaustion** ends the export in the minimal record, as before (§27.6.4). The `CAUSES` of a link are one more
  allocation of the class Reporting, behind the same fault hook.

No layout changes. An export without such a cause allocates nothing more.

Tests: `ChildFailureExportTest`, in the outcome of a process, after a transaction and after a closed child: what a
cause keeps, the bound and its marks, a reference that the recipient may not have, a failure of the operation itself,
and a fault at every allocation of the reporting.

## Amendment (the report of an unhandled exception, 2026-12-31)

The report that `Interpreter::describe_exception` makes at a process's end (§8.3) is read by whoever runs the
program, and it had two gaps for them. It named `MessageNotUnderstood`, `ZeroDivide`, `KeyNotFound` and
`SubscriptOutOfBounds` without their text, since these classes make it in `description` and the report reads the slot
`messageText` alone (the fix notes of WS-K39). And it began with "Unhandled" for every process, also for a future whose
error the program then handled where it asked for the value.

- **The text of the four classes** is made in the runtime from the field that their `description` reads
  (`text_of_exception`): the selector, the key or the index. An Integer, a Character, a String, a Symbol, `nil` and a
  Boolean stand there as they print; anything else has its class. The runtime now knows the place of these fields.
  `an_error_is_reported_with_its_text_and_who_receives_it` compares each text with `messageText`.
- **No method runs for the report**, of the kernel or of the program: the process is ending, and what it called could
  fail, wait or not end, with the outcome its creator waits for held back. So the report of an exception whose class of the
  program's makes its text has the class alone. `manytalk run` and `manytalk test` ask the exception of the process they
  wait for once it has ended, for a second at most (`Session::completed_first_line`).
- *Not chosen*: storing the text as the exception is signalled, which costs every signal a String, crosses boundaries
  with it and makes `signalerText` answer a text that no signaller gave.
- **How the process ended** is the report's beginning (`Ending`): a future, a Task, a child of a task scope, a call of
  a parallel operation's block or a request to an actor "ended with" the error, and a second line says who receives it.
  That is true at this moment, whether or not somebody handles it later. "Unhandled" is left for the process that a
  command waits for, for a one-way message and for the turn that makes an actor, whose errors nobody else receives.
  No report is delayed or left out.
- A class's own side has its name in the stack, `Error class>>signal`, where `?>>signal` stood.

## Amendment (an evaluation's own steps count on every worker, 2026-12-31)

`manytalk run` ends an evaluation after 200 million steps of its own (`STEP_BUDGET`; ADR-028 O.4 item 3). The count was
kept by the host's worker, worker 0, from the quanta that it ran itself. Under the parallel executor an evaluation goes
on on another worker after almost any wait, and what it ran there spent nothing. So an endless loop after a wait ended
only once enough of it had come back to worker 0: after 3, 15 and 23 seconds in three tries with 15 workers, where the
reference executor took 2. An evaluation of a little more than the budget was stopped in some runs and answered in others.

**The rule.** The steps of the process that the host waits for count wherever it runs. `Scheduler::meter` names the process,
the worker that ran it adds its steps before it publishes where the run left the process (`count_steps`: a relaxed load
for every run of any other process, none for a send), and the host's worker asks the sum before each decision
(`Executor::run_until_own`). It looks at the state first and at the sum then: a settled process's steps are all counted.
So the same evaluation ends at the budget, or answers, under both executors and at any number of workers. The host's worker
notices the end at its next look, one idle wait later at most.

*Not changed:* `run_until` and `run_until_since`, the counts of `manytalk test` and of the boot phase, are the worker's own.
Under the parallel executor a test is bounded by its wall-clock limit (A.1).

Test: `an_own_budget_counts_the_targets_steps_on_every_worker` (`mt-interp`), with an endless process of the secondary pool,
which the host's worker never runs. With the former count it waits for its deadline.

## Amendment (what a process runs under is set before it is admitted, 2026-12-31)

`serve` and `mcp` admitted the process of their start and set what it runs under afterwards: the rule that holds the port's
connections until they send a request (ADR-035 C.5), the channel's owner, and where the process's error report goes. With one
worker, the host's own, nothing ran in between. With several, another worker had often bound the port by then, so the rule
never applied: silent connections reached the image, and under a limit of 24 descriptors the server answered nobody any more.
A taken port was reported with a stack instead of its one line.

**What a command sets for a process it sets before it admits it** (`Session::eval_process`, then `Session::admit`). The
endpoint's waker is set before the endpoint is admitted, for the same reason: a line that came between the endpoint's first
look and the waker would have signalled nobody.

Test: `a_taken_port_is_said_in_one_line`, under both executors.

## Amendment (`run` and `serve` on all cores by default, 2026-12-31)

The administrator's decision D269: without an option `manytalk run` and `serve` use the parallel executor of A.2 with its
worker count, the hardware threads less one and at least one, and compiled code with it (ADR-036 F). `test`, `mcp` and
`verify --fixpoint` keep the reference executor of A.1: a test's order repeats, and the plugin's server is D170's.

- **The way back.** `--reference` for any command, as before. `--seed N` alone means it too for `run` and `serve`: a
  seed is given for an order that repeats, and only the reference executor has one. An option that names the executor
  counts more than a seed, before it or after it; the last of `--reference`, `--parallel` and `--workers` counts, and
  `--parallel` keeps the count of an earlier `--workers N` (`RuntimeOptions::executor_option`, `cli::all_cores_by_default`).
  `--parallel` stays accepted and changes nothing for the two.
- **`--jit on`** needs no other option for the two any more. It is the usage error of B.8 with `--reference`, with a
  `--seed` alone, whose message names the seed, and for the other three commands, as before.
- **`--level0`** follows the command: `run --level0` has helper workers now, and `run --reference --level0` is the
  deterministic form (ADR-022).
- **`serve --mcp`** is `serve`: an endpoint that a client attaches to runs in parallel, the one that `mcp` serves over
  standard input does not.
- **The count is not divided or capped** where many processes run, nodes on one machine say; `--workers N` does that. The
  start doesn't suffer from many workers: `run --eval '3 + 4'` took 59 ms with one worker of the reference executor, 63 ms
  with 15 and 67 ms with 127, a `serve` was ready after 58, 59 and 63 ms and had 75, 79 and 113 MiB (medians of 10, 16
  hardware threads; indicative, the machine was in use).

Tests: `run_and_serve_take_all_cores_by_default` and `the_jit_setting_is_parsed_and_needs_the_parallel_executor` (the parser),
`the_default_compiles_under_the_parallel_executor_alone`, `futures_run_and_deadlocks_are_reported_under_either_executor`,
and `serve`'s tests of silent connections and of a server without descriptors, which failed until the order of the amendment
above was right. The release gate's step `jit-default` reads the default itself.

## Amendment (`run` has no step limit on several workers, 2026-12-31)

The administrator's decision D271. Until now `manytalk run` ended every evaluation after 200 million steps of its own
(`STEP_BUDGET`; ADR-028 O.4 item 3). With compiled code, the default of D269, an empty loop was there after 0.1 s, start of
the command included, where the interpreter took 1.1 s: a short program met "step budget exhausted". Under the parallel executor `run` gives no budget any more: a program
ends when it ends, or a signal's default action stops it. Under the reference executor, `--reference` or a `--seed` alone,
the budget stays, since a run that repeats is to end in the same place too. `--no-step-limit` (ADR-T01 F row H12) lifts it
there and is accepted everywhere. No option sets a limit. A run without the budget keeps no copy of its Transcript, as under
`--no-step-limit` before. `test`, `mcp`, `serve` and the boot phase keep their limits.

`Executor::run_until_own` counts as the amendment "an evaluation's own steps count on every worker" says. `run` is its only
caller, so no command gives it a budget with several workers now.

Tests: `only_the_reference_executor_ends_an_evaluation_after_its_steps`, `a_serving_evaluation_runs_until_a_signal_stops_it`.

## Amendment (the end of a program of several workers, 2026-12-31)

`manytalk run` ended a program of the parallel executor as one of the reference executor's, whose one worker is the command's
own thread. Three things were not so with several.

- **The command's own sends count their own steps.** Before it prints the result the command drains the Transcript service and
  sends the result `printString`. Both had the budget of 200 million steps, counted over everything that the host's worker ran.
  Beside processes that never end it was spent by them, compiled in some 40 ms: the lines still on their way were lost, with
  exit status 0 and no word, and an Array printed as `an Array`. Both use `Executor::run_until_own` now, whose budget others
  don't spend. The result's `printString` has a budget only where the evaluation has one (D271).
- **The workers stop before the result is printed.** The program is over with its evaluation, so processes that still run stop
  there, as they always did under the reference executor. The drain comes after the stop, on the host's worker, and the
  result after the drain. A line that a process left open is ended first (`HostSettings::line_open`), so that the result has the
  last line to itself, and so has what the command says of a deadlock or a spent budget.
- **The deques of the workers that have ended are gathered** (`Scheduler::gather_deques`), into their pools' injection queues, once
  all have been joined. A worker takes from another's deque only while its own is empty. The host's worker, left alone beside
  processes that never end, would never have come to what the others left behind, the Transcript's turn among them, and the drain
  would have waited for ever. No worker gives its own away as it ends: another may fill it afterwards, since a spawn claims a
  polling worker first and fills its deque then.

Tests: `a_result_and_the_lines_before_it_are_whole_beside_processes_that_never_end`, whose reader comes late,
`the_result_has_the_last_line_to_itself` and, for the deques,
`what_waits_in_the_deques_of_ended_workers_runs_beside_an_endless_process`,
`a_spawn_into_the_deque_of_a_worker_that_ends_at_that_moment_is_not_left_behind` and, with real threads,
`nothing_is_left_behind_however_the_workers_end`.

## Amendment (an idle worker sleeps until it is woken, 2026-12-31)

Until now an idle worker of the parallel executor slept in slices of 2 ms (A.2, `PARALLEL_IDLE_SLICE`). With `serve` on all
cores by default (D269) an idle server took 7 % of a core with 15 workers, 29 % with 63 and 59 % with 127.

**Who needed the slices.** Pushes and wakes have always unparked a worker. What follows had not, and was found at the next
slice. It was read from the source and then confirmed by a build without the slices, which found one more, the budget. Two
reviews and a second reading found the rest: each flag that says "I looked in vain" or "somebody is awake", and every place
where it has to be taken back.

| What | Now |
|---|---|
| a sleep's deadline (on Windows the timer thread's, ADR-026 B.4), the idle trigger's T and its backstop (ADR-032 E.10) | one waiting worker keeps the earliest (`IdleWorkers::attended`) and sleeps until then |
| a deadline that a busy worker registers before it turns to other work, or that its keeper leaves behind when it finds work | `hand_deadlines_on`, at the next pick after a sleep or a registration: a sleeping worker is woken for it |
| a stop, a host's process settled, the last process gone, between a worker's look at them and its sleep | the stirs: `rouse_all` counts, and `wait_for_work` doesn't sleep when the count that its executor saw is out of date |
| a host's own deadline | the wait's `limit` |
| a deadlock, when the last process parks on another worker | the last worker that stops looking wakes the hosts; whatever a worker's pick finds takes its count of vain waits back (`back_to_work`), so that it comes to that place again after each run |
| a deadlock that stood before a host began its loop | a host looks once in each of its loops before it sleeps for long (`enter_loop`) |
| the same after a timer that fires, or a completion that comes, for a process that is gone | both wake the hosts |
| a host's budget of its target's own steps, spent on another worker | the worker that counts the last step wakes the hosts |
| a pause of §16.8.2, which ends when nothing else can run, so from the moment the last running worker goes into a call of the host, or leaves its loop | that worker wakes one that looks (`look_again`) |
| low space left through the idle trigger's own collection | announced by the worker that collected, before it sleeps |
| processes pushed while a worker polls: the pushes wake nobody, the poller takes one and wakes one worker, which woke nobody | a worker that finds more than it takes after its sleep wakes the next (`wake_beyond`) |
| what waits in a worker's deque when it begins something else: a process requeued alone, one that came along from another queue, one that a spawn handed to it as it polled | the worker that begins a run wakes a sleeping one (`begin_run`); a spawn that fills the deque after that does (`wake_beside`) |
| the injection queue's processes, behind a worker that runs on because "an idle worker takes them" (`may_run_on`) | follows from the two before |
| what a host leaves behind with its loop: work that it was woken for or that waits in its deque, a deadline, another host that counts on its looks | `leave_loop` wakes one for each; until it comes back its deque counts as a stalled worker's |
| the deadlines on Windows, should the timer thread end | they are the workers' again, and one is woken |

**The rule.** A worker without work polls as before. Its first 16 waits in a row that bring nothing (`IDLE_LOOKS`) are the
slices of before, so that a busy image, whose workers are idle for moments, runs the same code as it did. After them it sleeps
until it is woken. Each of the pairs above is a store followed by a load on both sides, all sequentially consistent: a worker
counts itself among the sleepers and then reads the queues, the deadlines and the stirs; whoever changes one of these does it
first and reads the sleepers then. So one of the two sees the other.

**The backstop.** A sleep ends after a second at the latest. No event depends on it. It bounds what a wake that is lost
after all would cost, at one look a second for each worker.

**The proof.** The test build `idle-events-only` leaves out the 16 looks, but for a host's first, after which it looks for a
deadlock, and makes the backstop ten minutes, so that a lost wake is a hang. In it passed: the tests of `mt-sched` and
`mt-interp`, the image's suite at 2, 5 and 127 workers (at 2 but for one test, which fails now and then without this change
too), TESSERA's suite at 5, and the stage-6 gate's soak selection over the seeds 1 to 40 at 5 and 127. After the reviews'
repairs the tests ran in it again, with those of `serve`, `run` and `mcp` and the image's suite at 5, 15 and 127 workers; the
soak selection and TESSERA's suite did not, nor were the times below taken again. `scripts/check.sh` runs
the tests of the scheduler, the executor and the transactions in it. In the shipped build each event has a test that waits for
less than the backstop, or measures no time, and each was seen to fail with its event switched off, but for two: a pause beside
a host whose time is over at the moment its last process parks, which rests on reading; and the end of the timer thread on
Windows, whose test covers who has the deadlines then and not the wake.

**What that build shows, and what it doesn't.** It shows work, a deadline or a report that nobody ever comes to. It doesn't
show lost parallelism: a process that waits while a worker sleeps is taken in the end by a worker that has finished something
else, and the test passes, later. Nor does it show much under `serve` and `mcp`, whose hosts come round every 100 and 20 ms and
take what waits, fire what is due and look for a deadlock. So each wake that brings a second worker has a test of its own, which
waits for less than the first worker computes. A stress over random schedules was to find what no such test names. It didn't
find the wakes that were switched off for it, on either build, and was left out: its silence said nothing.

**Measured** on machines in use, processor time of an idle `serve` over 20 s: with 16 hardware threads 1.43 s before and 0.05 s
now with 15 workers, 5.79 s and 0.05 s with 63, 11.87 s and 0.08 s with 127; the reference executor takes 0.03 s. With 128
hardware threads and 127 workers 4.70 s and 0.17 s, the reference executor 0.12 s. In a busy image nothing moved: futures one
after the other, chains of them and `parallelCollect:` took 0.99 to 1.01 of their time. 200 sleeps of 1 ms take 0.78, since
their deadline's keeper wakes for it and not at the end of a slice. The first 100 tasks after 80 ms of rest take 1.04 (the
pairs' quartiles 0.96 and 1.09). With 127 workers the first future after such a rest takes 90 µs, where it took 69: the
processors sleep now too. Indicative, not a baseline's readings.

**A park that ends for nothing** (2027-01-02). `park_timeout` may return early though nobody has unparked the thread. On
Windows it does so often. The standard library parks on an address there (`WaitOnAddress`), and a wake for one address
also ends waits for others, those with the same low bits. Three threads that waited for addresses nobody else touched
came back 290,000 times a second each while eight pairs of threads woke one another at addresses a multiple of 4 KiB
away, and never while the pairs' addresses lay otherwise. So whom it meets depends on where the threads' handles lie in
memory. macOS and Linux weren't seen to do it.

In `wait_for_work` such a return is a look that brought nothing: the worker goes round its loop and sleeps again. That
costs nothing that matters, since it happens only while threads are woken. In eight seconds an idle `serve` with 32
hardware threads had at most 3 among 1,700 parks, an idle `run` 2 among 500. Futures made one after the other as fast as
one process can had 900 to 13,000 among 200,000 to a million, and took the same processor time with a worker that sleeps
on without going round. That form was left out: the leader of a collection unparks a waiting worker to have its help
with the copy, and a worker that sleeps on must ask for that too. Without the question, collections that eight threads
had copied were often copied by one. `wait_for_runnable` is to wait for its whole time, so on a worker it does sleep on,
where nothing but tests calls it; under the reference executor the loop goes round. All other timed waits of the runtime
look at what they wait for and at the clock.

Two tests took the early return for something else. `a_park_that_ends_for_nothing_is_no_wake` ends the parks itself, on
every system.

## Amendment (A.2: a stop in which no worker is inside an operation, 2027-01-01)

A.2's stop is over the other workers wherever they can park. Most of these places are inside an
operation: `basicNew` has computed a length when its allocation waits to lead a collection,
`shallowCopy` the receiver's size, and a primitive may ask for a safepoint itself. For a stop that
moves objects that is no harm, since what moves is traced. A stop that gives instances another
shape (§28.3; ADR-032's amendment of the same day) makes such a number wrong, and nothing would
notice.

- **A park says where it stands** (`handshake::Place`): `Between` two instructions, or `Inside`.
  `Heap::safepoint_between` is the first, and the executor calls it at its one safepoint; `safepoint`,
  a wait to lead and a wait to stop the world are the second. A managed wait (`Heap::idle`) is
  `Between`: the executor's own, the end of the pool, and a host call, whose closure has no heap.
  Its five callers were read: they hold oops, through the interpreter's scratch, and no length or
  slot number. A new caller has to keep to that.
- **`Heap::stop_world_clean`** opens a round. Where a worker stands inside, it releases the round,
  waits until every other worker stands between two instructions, and opens the next. Meanwhile it
  parks through the rounds of others. An idle worker that sleeps is not woken for it: the leader
  takes its managed wait as it is.
- **The gate.** With a round in vain every worker that isn't there yet gets an attention bit,
  `ATTN_GATE`. It ends the worker's quantum, and `safepoint_between` keeps the worker until the stop
  has come, parking it through the rounds in between. So each worker finishes the operation that it
  is in and begins no other one: the stop comes after the longest of these operations, however many
  workers there are, and in its second round. The executor asks for the bit where it asks for a stop.
- **The asker alone has a clock.** An operation may wait for something that a worker at the gate has
  yet to do. So after 10 ms, and then after twice as long each time up to 80 ms, the asker opens the
  gate: everybody there goes on for a step. The time of other workers' rounds is not counted, for
  they are what it waits for. After a long wait it is an eighth of all the waiting: see "The wait has an end".
- **Nobody fights for the lead.** Only the first round is opened without the gate, and only where nobody leads. Otherwise the
  asker waits until all others stand at the gate, and takes the lead then.
- **The wait has an end**, if every operation has one. Before the first opening each worker does at most one operation more than the
  one that it is in. An opening lets each begin another one. With a longest patience, workers whose operations take longer could take
  turns for ever. As the patience grows with the waiting, it is longer than the longest operation after eight to ten times
  its length, and then all come to the gate before the next opening. That is for one asker (10.0 operations of 100 ms measured).
  The openings of each asker let everybody go on, so several wait longer: 20.2 operations for two, 39 for eight by a simulation.
  An operation that waits for N steps of a worker at the gate gets one at each opening, and becomes slow: 20 steps took 2.0 s, 40
  more than 12. The runtime has no such operation. There is no limit of time, and no error: an operation that
  lasts for minutes holds up every stop of the world, a collection's too.
- **An event that has to be prepared again keeps the gate** (`Heap::hold_the_gate`). Otherwise the others could put each preparation out of date.
- **What a parked worker has published lasts through several rounds.** Before the gate each park of the
  executor was one round, so the `Process` object that it publishes for the diagnostics
  (`Scheduler::publish_parked`) could be read in that round alone, where nothing moved. At the gate a
  collection can lie between two rounds: the next leader read an old address, which ended the whole
  session. The published object is a root now (`Scheduler::trace_roots`), and was the only oop in a
  word of a worker's that no root visit reached. The rest of what a worker publishes is made anew at
  each park (its allocation frame, the state of its hash stream, where it stands), or is a number.
- **Whoever waits for a clean stop counts as `Between`.** Otherwise each asker would cost the others
  rounds, and without the gate two of them could send each other away without end. So its own locals
  are the asker's affair: in the stop it compares what it had prepared with the code epoch and the
  class table (`ReshapePlan::still_holds`).

The first form had no gate. A single worker that was inside an operation nearly always, for it did
nothing but collect, then let two askers open millions of rounds for 2,000 stops: each found it
outside by chance. And the chance falls with every worker.

The second form had a clock for each stay, 10 ms, and opened a round every 50 µs to 1.6 ms. Where the
rounds made the stay longer, an operation that waited for a worker at the gate never ended. Where they
didn't, eight workers that collected an image of 32 MB one after the other never stood there together:
each had left when the last one came. That was no matter of load; it showed on a quiet machine. And how
many rounds it took was: 113 for ten stops on a full one, since a worker that was slow to wake found the
next round open already and parked again. Now a round in vain is followed by one that all are ready for.

The third form sent the others to the gate after a round in vain alone, and ran against them for the lead of the first. A worker that
leads is awake when its round ends, and the asker has slept through it: where a process collects without pause, its next round came first, again
and again. On the Mac, with 15 workers and two processes that do nothing but collect, 100 changes waited 33 ms each and one 485 ms, nearly all of
it for the lead; on Windows, where a sleeper wakes later, 20 changes once took more than 10 s. Now 100 changes wait 7 ms each, none longer than 25 ms,
and no more than two collections pass.

Rejected: to let the workers run on to their next safepoint inside the round, which a worker that
waits to lead never reaches; and to make every length in the runtime a traced one.

**Read**, on a machine in use: with 5 workers about one stop in twenty found a worker inside an
operation (16,677 stops of the image's suite; 1 in 22 under a heap limit of 48 MiB).

## Amendment (an operand that is no number, 2027-01-01)

`3 + 'a'` sends the operand `adaptToInteger:andSend:` (`Number`'s double dispatch), which it doesn't understand, and the text of the
`MessageNotUnderstood` named that selector. Now the exception says `+ takes a number, not a String`.

- **The text is given when the exception gets its receiver** (`MessageNotUnderstood >> receiver:`), for the four selectors of the
  dispatch alone. It is the `messageText` of the exception, which the encoder carries and the report of an unhandled error reads, so it
  says the same beyond every boundary. WS-K39's fix, above, did not set `messageText` for every message that isn't understood, and that
  stays so.
- **The class of the exception, its selector and `resume:` are as before.** An operand that understands one of the four, a class of an
  application that works with Integers alone, for instance, gets the text with the selector that it lacks.
- *Not chosen*: methods in `Object` that answer the four. `RemoteObject` is below `Object`, and a stand-in would answer there what its
  object should be asked. Nor `isFraction` and `isScaledDecimal` there, which a `Fraction` and a `ScaledDecimal` ask the operand
  before they dispatch: an application that has added one of them to `Object` could no longer be built. Of these two the text says
  that they are a question for a number.
- Compiled and interpreted arithmetic is untouched: all of this runs after the dispatch has failed.

## Amendment (a transfer is judged by its whole unit, 2027-01-01)

D.2 judged a transfer by what its root reaches. §4.17.4 asks for every member of the unit, and a member is whatever
somebody holds (§4.12.4). So a unit went through with an object that referred to its former owner's storage if the root
didn't lead there; and a weak reference, which holds nothing, was followed like any other, so that a unit was refused for an
object that nobody held. The code is `mt_interp::unit_members`.

**Who can hold an object of the unit decides what has to be looked through.**

| The owner | Who can hold one that the root doesn't reach | What is done |
|---|---|---|
| ends with the transfer: a future, a task, a callback | nobody | the walk from the root |
| goes on: the sender of a message; an actor whose turn answers with a unit, which goes on with its state alone | the owner | a second walk through the owner's own storage, from the process's stack and bindings (`Process::for_each_held`) and the actor's state |
| either, where others can hold one | the owner, and others | everybody is asked: see the amendment "who else holds an object of a unit" |

A process that ends holds nothing, and while it ran it could leave such an object in no storage that outlives it: each store
there is validated for its destination (ADR-018 B.4 step 5). There is one exception. What a structured child allocates for
itself is its invoker's, can be linked in the invoker's storage, and nothing looks into it there. The store marks the child's
lease as escaped (ADR-018 A9.1), and with the mark the third row applies. It applies as well when an earlier owner may have
kept an alias (`Region::held_outside`, which each transfer says anew), and while the owner has children that run.

**What counts as held** is less than the collector's roots. Left out are the logs of an attempt, what execution ahead of an
answer has read (ADR-022 D.7) and the exceptions held in reserve. A closure holds what its code captures, by its manifest, and
not the whole context that it was made in. A context holds its receiver and its variables while its activation runs, and nothing
afterwards (§28.1). A footprint's descriptor and a region's list of registrations hold nothing. A
variable counts until it is bound again or its activation ends, whether or not it is read again (§4.12.4 leaves that open; the
administrator's decision of 2027-01-01), so there is no `VariableReleased`. A variable of a block that the compiler has merged
into its method counts until the method ends, which is longer than it should (see the conformance statement).

**What nobody holds is left out**, once the transfer is accepted and before anybody else can reach the unit. Weak references to
it and ephemerons whose key it is are cleared, in the unit and in the owner's storage. The registration of a range over it ends,
and a subregion goes on without it. A refused transfer clears nothing.

Three things hold nothing and yet yield an object to a program that asks: a weak reference; the context of an activation
that has ended, whose variables are still read until the rows "contexts of live activations only" are met, and which a
block leads to that asks for `thisContext home`; and the descriptor of a footprint. So the walk notes their slots alike. What one
designates in the unit, and nobody holds, is cleared there. What one designates in the owner's own storage, its other regions
included, may lead to an object that is left out: then it is cleared too. The first version followed weak references alone.

**A weak reference that leads out of the unit** would yield its referent to the new owner. If the referent is the former owner's
and the owner still holds it, or if somebody else may hold it, it is judged as what any other reference designates. If nobody
holds it, the reference is cleared and the unit goes. A collection just before the transfer would have had the same effect, and
the outcome mustn't depend on one (§4.17.4). The random graphs showed that under forced collections; the first version refused.

Of a shared, a protocol or a read-only object no walk through one owner's storage can tell whether somebody holds it. So a weak
reference to one is followed last, as if somebody did. What has refused the unit before then refuses it for certain, and most
of these references lead to nothing, since a shared object holds nothing of a process's. Where a refusal does hang on one,
everybody is asked (the amendment "who else holds an object of a unit"). The first version had a collection decide.

**No limit, and in steps.** `MAX_OBJECTS` no longer applies to a unit. After 4,096 slots a walk lets go of the tables and
answers a stop. Only the owner could change what it has seen, and the owner's process is in the walk; storage that the owner
has lent to children that run isn't looked into. What the walk has found are roots (`Interpreter::unit_walks`), and after a
collection its index is made again. A step that follows one is at least as long as the index, so that making it again never
takes more than the walk itself, however many collections others force. A run with forced collections forces one after each
step. For a message the walks come before the world stop of ADR-017 B.4, which asks again who owns the unit, whether
it is sealed and whether a part of it is lent.

**The price** is paid by a sender that goes on: for each message with a unit everything it holds is looked through. The next
amendment spares it that where all that lies in the region may go along.

**The proof.** The rows of §34.3 (`ConformanceTransferUnitTest`) and each place in which an owner can hold something
(`ConformanceUnitHoldersTest`), in five modes. 400 random graphs, among them ones with weak references and ephemerons, agree
with the rule written down a second time over numbers, without a collection and with forced ones. Fourteen faults planted in the
walks were each found by a test, the missing index after a collection only in a run with forced collections. An independent
review of the first version found the contexts of ended activations, the registrations of other regions, the weak references to
read-only and shared objects, and what an owner holds of a unit that had another owner before; each has its test.

## Amendment (what lies in the region first, 2027-01-01)

With the walks of the amendment before, a message with a unit costs as much as its sender holds, however small the unit is.
§4.17.4 offers a shorter way ("Carried"): examine every allocation that is physically present in the unit, and accept if all of
them validate. Then nobody has to know who holds which of them, nothing is left out, and no weak reference is cleared. The code
is `mt_interp::unit_region`.

**Counted first**, for eight typical ways to fill a region, and a sender with 100,000 objects of its own: seven of them leave
something in the region that the root doesn't lead to, so a walk through the sender's storage would have been the rule. Only two
leave something that may not go along, such as a stream over a list of the sender's.

**Where the objects lie** is known from their allocation (`mt_heap::Stretches`, one for each region that `OwnedRegion create` has
made). `Interpreter::alloc_unengaged`, through which every allocation of the program under a selection goes, notes the object.
If it lies at most 128 words behind the one before, in the same chunk, the stretch becomes longer: a few loads and comparisons
and a store. Otherwise a new stretch begins, two words in a list. What others have allocated in between lies in the
stretch as well, and the look passes over it by its tag. No compiled code, no store and no collector knows of this, and neither
does an image.

**The stretches know everything or nothing.** They are given up

- when a collection has come since the first object, since it moves them;
- when somebody else can allocate in the region: with every fresh subdivision of a lease, and with the default leases of structured
  children (`AuthorityTables::new_subdivision`, `add_default_leases`);
- when an attempt allocates in the region, since its chunks may be discarded.

Without them the walks decide, as before. A registration changes an object's tag, but neither its place nor its region.

**The look** judges each object of the region by what it is and by each of its slots, a weak one and an ephemeron's included, and
the values behind them. An object of the region needs no entry in a table of what has been seen, as it is met where it lies.
The first thing that may not go ends the look, without a verdict: the walks follow and find out whether somebody holds it. So
a refusal and its text come from the walks alone. The look goes in steps like the walks, also within a long object, and holds the
lock of the authority tables for one step at a time. If a collection comes between two of them, the walks decide.

**After an acceptance by the look** nobody has looked who holds an object of the unit, so the region is marked as if its former
owner did (`Region::held_outside`). The next transfer of the same region can go by a look too, which doesn't ask for that mark.

**Measured** on a quiet arm64 machine with 32 cores, two workers, medians of 45 values: two million allocations in a selected
region take 205 ms, and 199 ms without the note, which is 3 % or 3 ns for each. By count a note is 68 instructions; an iteration
of that loop has 2,758 without it. (The first form had 129 and took 4.5 %.) A message with a unit of 50 objects takes 38 µs,
whether its sender holds nothing else or 100,000 objects, and 40 µs without the two amendments. With the walks alone, a
message from the second sender took 3.7 ms; that is an indication, for the machine was in use.

*Only for a sender that goes on.* A process that ends with its unit holds nothing, and there the walk from the root does as well.

*Not chosen*: a count of the region's objects, compared with what the root reaches, since seven of eight builders leave
something behind; a mark set by a store of a doubtful reference, since every store into the region would have to ask, in compiled
code too, and a forgotten one would be a hole; chunks of its own for each region, since a region for each element of a parallel
collection would take a chunk each. A list of the region's objects that the collector keeps up to date is left for the
day when units that live through collections turn out to matter more than the next amendment provides for.

**The proof.** In the build that verifies the heap each acceptance by the look goes through the whole heap for an object of the
region that nobody has noted (`Interpreter::assert_nothing_missed`). The random graphs know both permitted outcomes. What makes the
look decide, and what leaves the decision to the walks, has a test each (`mt-interp/tests/allocation_leases.rs`).

## Amendment (who else holds an object of a unit, 2027-01-01)

An earlier owner of a unit may have kept a reference into it; so may the invoker in whose storage a callback has linked its own;
and so may children of the owner that still run. Until now such a unit was judged by what its root reaches and what its owner
holds (the third row of the table two amendments before). §4.17.4 ("What an acceptance must learn") asks for the holder of each such
reference, where it lies.

**In this order**, and the first that decides ends it:

1. *The look at the region* (the amendment before). It asks nobody, so it does as well here.
2. *The same look after a walk through the heap*, if it isn't known where the objects lie. The world stops, every object of the
   semispace is passed once, and what belongs to a sealed region is noted (`WorldStop::find_again`,
   `Interpreter::find_regions_again`). That serves all sealed regions, so that the units that an actor passes on after a
   collection cost one such walk together and not one each. Not under `--low-latency`: there children allocate in young
   spaces that only their processes can go through, and the third way follows at once.
3. *Everybody is asked* (`mt_interp::unit_members::everybody`), where something in the region may not go along. The world
   stops, and the walk of `unit_members` goes through what every process and every actor holds. It follows their storage
   alone: no store puts a reference to owned storage into shared storage.

**Another region of the owner that had another owner before.** That one can hold an object there, which the owner's storage doesn't tell, and
which leads to something of the unit, or is designated by a weak reference in it. So the owner's own walk goes on, last, from all objects
of such regions, as if somebody held them (`UnitWalk::maybe_held`). An acceptance stands then. Only a refusal that hangs on one of
them asks everybody. The first version asked everybody as soon as there was such a region, and an actor in the middle of a pipeline has
one always. These regions are gone through only if the look at the unit's own region has found something that may not go along, or can't
tell, in steps as everything else. Between two steps whoever waits to write the authority tables goes first
(`SharedTables::give_way`), for otherwise the walk has their lock back before anybody has woken up. Where the objects lie is known
from the stretches. If not, after a collection for example, everybody is asked about these regions first, as below, and the walk
through the heap looks only for what is left. The unit's own region is no reason for that walk as long as nobody else can hold anything of
it: children of the owner may have filled it, and then its stretches are given up for every unit.

**Received regions become their owner's own.** An actor that receives one unit after the other would go through all of them for each unit
of its own with something left behind, until a collection comes. Tried with units of 1,000 objects on a machine in use: 1.5 ms for the first
messages, 13 ms after 250. So everybody is asked now and then, once for all these regions, who else can get at an object there
(`Interpreter::ask_if_it_pays`). Whatever leads there counts, weak references too. A region that nobody else can get at counts
like one that has had no other owner. All others stand still for that, so it is done only once the owner has gone
through ten times as many objects as the question took last time. Then each message took 1.2 to 1.4 ms, with one stop
in 40 messages. A region that somebody does have something of counts half as much after each such answer.

No decision depends on when everybody is asked. But a transfer for which everybody has been asked about the unit clears more weak references
than it has to (`clear_doubted`), and one that needs no such question leaves them alone. Nobody holds what they designate, so a
program that reads one finds its object or nil, as with a collection. Of 3,000 random programs that read them, one went another way.

The tables find these regions by their owner, through lists that the records themselves link (`AuthorityTables::held_outside`). A
region gets another owner where a process settles, too, and nothing may be allocated there (§27.6.8). The first version had a set for each owner.

**What somebody holds** he says himself: `Roots` has a second question beside the collector's, `held`, with the answers of
`mt_heap::Held`. So a kind of holder can't be added for the collector and forgotten here: who doesn't answer counts as
holding all that the collector visits. A process answers by its activations, as in slice one; an interpreter by the handles of its
embedder and by what an operation under way keeps; the ledger and the world by their records.

- **In a transaction** a process holds what it held at the entry: the frames up to the boundary, the stack below it, the bindings of the
  checkpoint. What its attempt has written in place counts by the old contents in the undo log (`Held::Displaced`); of nested
  attempts the outer one's count, whose id is the lower. A member of a transaction's family holds nothing, since it began inside.
- **Ahead of an answer** (Level 0) a process hands both what it has now and what it would go back to. The first is too much: a transfer can
  be refused for what a process has only ahead. It can be tried again once the answer is there. Of a chain only the segments that
  haven't been released count as displaced: what the others have written is established (`Attempt::released_entries`).
- **A structured operation in a transaction** holds nothing, and neither do its members. The transaction that has begun it
  answers for it: it says that the operation's record is tentative (`Held::Tentative`), and it hands what members have displaced that
  have finished and wait for their turn. For they have handed in their logs (`TxFamily::for_each_record`).
- **An idle actor** that nobody can reach holds its state until a collection ends it, as §4.12.4 has it. Its reference is held
  while it has a turn, which can ask for `Actor current`, or a message that waits, whose target it is.
- **A weak slot in shared storage** counts as an ordinary one, for no collection clears it there (ADR-023 C.2).

**What nobody holds is left out in the same stop.** At the acceptance, a moment later, somebody could have read it from a weak
reference. So in this third case weak references are cleared before the acceptance, and stay so if the transfer is refused
after all, because the actor has ended meanwhile, say. To a program that is what a collection does at any time.

**Clearing is final** (§28.4). If the unit's weak reference to an object outside it is cleared, nothing yields that object any more,
and nothing from which it can be reached. So the weak references of the owner, or of everybody who was asked, are cleared with
it (`UnitWalk::gone`), as one collection would clear them together. So are the variables of ended activations. An open attempt that has
read one of these objects runs again.

**What leads to a member that goes** counts as a way to hold it, whether it holds anything or not (`UnitWalk::doubt`). Somebody who keeps
a weak reference to an object of their own can take that object out of it, and with it they hold all that it refers to.
So the region is marked as one that somebody else may have something of (`Region::held_outside`). Until 2027-01-01 only a weak
reference to the member itself counted. Nobody gets at foreign storage that way: each access to such a member signals `OwnershipError`.

**Only once.** What is left behind lies in the region until a collection comes. But nobody gets to it, so the region's stretches
are noted anew from the members alone (`Heap::note_all`), and the next transfer needs no more than a look. Counted for a unit of 1,100
objects that goes 1,000 times between two actors, beside 4,000 idle ones: no stop if it stays as it is, one if something is left behind once,
1,000 if something is left behind each time, and one after each collection (36 in a program that makes much garbage). Under `--low-latency` the
same, but that the one after a collection asks everybody.

**No collection decides.** Whether somebody holds an object is told by a walk from the holders of §4.12.4 alone. The reason: the
collector follows more than they hold, registrations and the variables of ended activations for example, and "a collection
establishes this only if it traces from the holders of that section alone" (§4.17.4). The first version had a collection tell
where a refusal hung on a read-only or a shared object that a weak reference designates. So with a registration in play one
program was refused, and accepted after an earlier collection; a review found it. Now the walk that asks everybody tells:

- *By everybody's own storage*, of whatever belongs to somebody. Shared storage can't lead there, since a store that would make it do so
  is refused. What the runtime has made is looked into as well: a message that waits has a unit that its receiver still gets.
  It tells of a read-only copy as well: a refusal hangs on one only if the copy leads to something that belongs to somebody or can't
  cross, and no shared storage has such a one either (`UnitWalk::is_bound`).
- *Through shared storage too*, from the globals on, if a refusal still hangs on an object that all may share: the key of an ephemeron.
  That is a walk through everything that is held, and it tells of every object.

**An open attempt that has such an object** has read it from a weak reference, and is run again (`Roots::recall`, F-34.3-330). It gets a
code epoch that the session never has (`Attempt::RUN_AGAIN`), so it goes the way of an attempt whose code has changed: at its
next send, its next quantum or its commit. Whether it has one is found by a walk from its own state, which ends at
everything that somebody holds. Published contents that it has displaced are cleared in its log, so that a rollback brings nothing back.

**The price.** The second way costs a walk through the heap, the third one through what all processes and actors own, both in a
stop. The third is taken only if an object that may not go along lies in a region that somebody else has had. Shorter
would be to ask the earlier owners alone; but they can have handed the reference on to their children, and the
region would have to know them all. Tried once, on a machine in use and with a process that holds 100,000 objects: an actor passes a
unit of 50 objects on in 20 µs by the look, in 0.4 ms with the walk through the heap first, and in 3.5 ms where everybody is asked.

The walk through shared storage is the longest, and the world stands still for it. Indications, on a quiet arm64 machine with 32
cores, 4 workers, with the key of an ephemeron that one of many shared objects holds, or nobody: 32 and 60 ms with a million shared
objects, 129 and 177 ms with four millions, 325 and 417 ms with ten, three to five times as long as a collection. It is taken only if an ephemeron of the unit, or of a holder, has a key that all
may share, and the unit would be refused on account of the value. *Not chosen*:

- *steps* between which the others go on: they could hand what is asked for from a place that the walk hasn't seen to one that it
  has, and no store tells of that;
- *a number of objects after which the unit is refused*: it wouldn't depend on a collection, but it would refuse on account of an object
  that nobody holds, which §4.17.4 forbids, and only in programs with much shared storage.

What a walk has seen is a bit for each word of the heap, in pages (`unit_members::addresses`). With a hash table this walk took twice
as long. On the same machine a message for which everybody is asked takes 0.2 ms beside 100 processes and 100 actors, and 9 ms beside
10,000 processes that wait and 4,000 idle actors, all with a few objects. `RuntimeDiagnostics transferStops` counts these stops and
tells the longest.

*Left for later:* a program that tries again and again what is refused after a walk through shared storage takes most of the time from
all others. Whoever has caused such a stop could wait before its next one, ten times as long as the last has taken. That changes no
answer. But a send that waits begins anew, and it already does so for a place in the mailbox (ADR-017 B); the two waits have
to be told apart.

**The proof.** The build that verifies the heap asks everybody after each decision that the owner's storage or the region alone
has made, and compares (`assert_everybody_agrees`), without an exception. 15,000 random programs of a review, which send a unit to and
fro, have the same outcomes with a collection before each message as without one. 200 random units go on from one
actor to another, with nodes that this process, the actor or nobody holds, and with a rule written down a second time. The rows
F-34.3-279 to -281, -330 and -862 have a test each (`ConformanceUnitHeldOutsideTest`). A second review found the released segments,
the actor's reference, the weak references of others that still yielded what was cleared, and that one object left behind made every
later transfer ask everybody; a third one the attempts that had read what was cleared. Each has its test.

## Amendment (the control of a region follows its owner, 2027-01-01)

§4.17.5: whoever receives a unit owns its region and can use the region's control; the previous owner's has ended. Until now the new
owner had no way to it. They could neither dissolve the unit nor allocate in the region nor hand it on.

**The control is the same object for every owner.** `RegionControl` lies in storage of the runtime, names the region by its
number, and every operation asks the tables who owns that. So nothing changes in it when a unit goes, nothing has to
be prepared before the acceptance, and nothing can fail there (§4.11.3). What the previous owner has kept signals `OwnershipError` at every use,
as it did before.

**The handle is each owner's own.** An `OwnedRegion` is an ordinary object in the storage of who made it, with the region's descriptor and
control in its slots. The new owner can't read the old one, and gets another at each question (`Interpreter::region_handle`). Two
handles of one region are not the same object; their descriptors are. *Not chosen: one handle for all in runtime storage.*
It would pass every boundary, which today's doesn't.

| Question | Primitive | How it finds the region |
|---|---|---|
| `OwnedRegion containing: x` | `ownedRegionContaining` | by the tag of `x`; the region has a control, which a home region has not |
| `receiver region` | `transferRegion` | by the `RegionDescriptor` that the claim writes into the receiver (`transfer_receiver::REGION`) |
| `results regionAt: i` | `arrayRegionAt` | by the collection's identity (`World::handed_off`) |
| `region unit` | `regionUnit` | by the region's record, which has the `TransferUnit` object since its definition (`AuthorityTables::region_unit`) |

All four read tags, numbers and the tables, never the contents of an object. So no grant suspends them, and there is nothing to roll
back in a transaction (`E::ManagedReadWrite`).

**The receiver answers its domain, not its process.** A turn of an actor can claim, and another turn can ask. So the receiver has its domain
(`transfer_receiver::DOMAIN`) beside the pid. An actor that owns the unit by now and holds the receiver is another execution (the table in
§4.19.2), and gets `OwnershipError`.

**The answer of `parallelCollectTransfer:` stays an `Array`.** §11.9.3 wants the association of a position with its region protected:
no store changes it, and a copy has none. It stands beside the collection in a table that holds the collection weakly, as the
descriptors of shared storages are held (ADR-018 G.3's amendment), and has the regions' numbers alone. It is written before the
acceptance, where a lack of memory is still a failure of the operation. *Not chosen: a subclass of `Array` with a hidden slot.*
Its instances would have another class, be unequal to an `Array` with the same elements, and take the association along when copied.

## Amendment (A.2: nobody leads twice past a worker that waits; the watch over `--timeout`, 2027-01-01)

**What happened.** On a machine with one processor and two or more workers, two processes that asked for
`RuntimeDiagnostics processes` in a loop stopped the world in turns only in name: one of them got every stop, and the
other waited for its first one for ever. Neither held anything back. A worker that waits for the lead parks through the
rounds of others, and every wait yields the processor after 256 looks. But whoever closes a round frees the lead and
runs on, so that its next request finds the lead free, while the one that waits runs only when the other yields, which
is inside a round. The lead was never free while it looked. This was so in every release that could be run again, from
0.3.0 on, and the code is as old as the parallel executor. On two processors chance ends the wait.

**The turn** (`mt_heap::handshake`, "Whose turn it is"). A worker that waits says so in its slot, with the number of the
last round when it began. A worker that has led that round or a later one doesn't take the lead past it. So each of the
others leads once more at most, however many they are and whatever they lead a round for: a collection, a diagnostic, a
question of a transfer, a changed class, the checks of the local space. They share one lead, so they share the turn.

- *No two wait for each other.* One worker leaves the turn to another that began to wait no later than the first one last
  led. A worker begins to wait after it has last led. Where two left the turn to each other, all four moments would be the
  same round, which both would have led.
- *The collector.* A worker that wants a collection looks between two attempts whether it still needs one (`Heap::lead`).
  It counts as waiting during each attempt, since its first one, and not in between.
- *The clean stop* keeps its gate, which holds everybody else back until the stop has come. Its first attempt, without the
  gate, leaves the turn like any other.
- *What it costs* where nobody waits: a load and a comparison. A stop of the world with nothing in it takes 331 instructions
  where it took 327 (one worker; 564 and 559 with three), the way into a collection 450 and 448.

Rejected: the lead by numbered tickets, where a worker that no longer needs its collection would hold everybody up; and a
yield at the end of each round, which costs every stop a call of the system and orders nothing where several wait.

**The watch.** `--timeout` didn't end that test. The thread of `manytalk test` is worker 0, which looks at the clock
between two quanta, and here it was the worker that waited. The same holds for a primitive that takes hours. Where
another worker is in it, worker 0 ends the test and then waits for that worker, to replace the session or at the end
of the run. So another thread looks as well (`test/watch.rs`), from the beginning of a test until the next one can
begin, and over the end of the run. It needs no heap and nothing else that a worker may hold, so it doesn't matter
whether the test has stopped the world; what it tells of the processes it has read beside itself, for five seconds at
most. A thread can't be ended from outside without what it holds, so the watch can't end the test alone: it says which
test it was, what its processes are doing and who stops the world, and that the results file is not written where one
was asked for; it removes the directories that the run has made; and it ends the process with the status 1. It waits
nine times the limit beyond it, 20 seconds at least and 10 minutes at most, but never less than four times the limit.
By then the worker has ended the test itself if it can, its cleanups included. The selection of the tests is not
watched.

**The watch's clock.** It counts the time in which the process runs. It waits a second at a time, and a second that
came back late counts as one. A run that was stopped (`SIGSTOP`, a debugger) or whose machine slept would be ended for
it otherwise, where worker 0 ends one test at most. `Instant` alone is not enough: it goes on while a process is
stopped, on every system. While the machine sleeps it stands still on macOS (`CLOCK_UPTIME_RAW`) and on Linux
(`CLOCK_MONOTONIC`), and goes on on Windows (`QueryPerformanceCounter`). A stopped process was tried; a machine that
sleeps was not, on any system.