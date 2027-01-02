# 4. Processes, scheduler, ledger

**Modules:** `crates/mt-process` · `crates/mt-sched` · `crates/mt-ledger` · `crates/mt-facilities` ·
`crates/mt-conformance` · `crates/mt-net` · `crates/mt-authority/src/watch.rs` ·
`crates/mt-interp/src/actor*.rs` · `crates/mt-interp/src/executor.rs` ·
`crates/mt-interp/src/structured.rs` · `crates/mt-interp/src/invocations.rs` ·
`crates/mt-interp/src/plans.rs` · `crates/mt-interp/src/declarations.rs` ·
`crates/mt-interp/src/answer_plans.rs` · `crates/mt-interp/src/offers.rs` ·
`crates/mt-interp/src/allocation.rs` ·
`crates/mt-interp/src/defaults.rs` · `crates/mt-interp/src/retirement.rs` ·
`crates/mt-interp/src/families.rs` · `crates/mt-process/src/family.rs` ·
`crates/mt-interp/src/primitives/concurrency.rs` · `crates/mt-interp/src/primitives/processes.rs` ·
`corpus/Kernel-Processes` · `corpus/Kernel-Concurrency` · `corpus/Kernel-Actors` ·
`corpus/Kernel-Structured` · `corpus/Kernel-Transfer` · `corpus/System/RuntimeDiagnostics.class.st`

A `Process` is a logical process with a heap-allocated continuation; workers run processes in
quanta, stop at safepoints for collections and quiescence, and hand processes over only through
synchronizing hand-overs. One shared heap with a stop-the-world, parallel, moving collector serves
every worker ([part 5](heap-and-collector.md)). The admission ledger reserves every record before
acceptance, so settlement never allocates. On these rest the facilities: futures and tasks, actors,
structured operations with their leases, and families of closed children inside transactions.
[ADR-003](../../maintain/adr/ADR-003-process-scheduler-ledger.md) governs processes, the scheduler and the
ledger, with ADR-011 (M2's interfaces), ADR-017 (actors), ADR-018 (structured execution) and
ADR-020 (families).

## Processes

A `Process` is a runtime-protected identity object with:

- state, continuation, dynamic bindings, process-local storage;
- cancellation state (`requested`, `reason`, `mask_depth`);
- pool, base priority, trace;
- authority context, ledger link and transaction slot.

**The continuation** is a heap-allocated segmented logical stack of frames `{method, pc, receiver,
temps, operands, home, epoch, marker}`. The interpreter is a flat loop, and no native frame lives
across a logical suspension point. A step reads its frame's bytecodes at the place its worker last
located them, valid until the next round of the handshake, and decodes the instruction inline
(WS-T0; ADR-005's amendment). Where a class's layout changes, each frame takes its code's new
bytecodes in the visit of that stop and goes on at its `pc` (`Frame::renew`;
[part 7](syntax-sources-image.md#code-under-a-changed-class-layout)).

**An activation has up to two objects of its own in the heap**, and most have none (ADR-005's amendment; §28.1).

- **The environment**, a `VariableEnvironment`, is made when the frame makes a block, and before a view
  (`Interpreter::materialise`; `Frame::context` names it). The arguments and temporaries move into it for good, and the
  frame's own code uses them there too. Closures name it, and its `OUTER` and `HOME` are environments. It lives as long as one
  of the activation's blocks does. No program gets one.
- **The view**, a `Context`, is made when somebody asks: `thisContext`, a walk of the senders, a home, a signal
  (`Interpreter::view_of_frame`). It names the process, the code, the frame with its stamp and the position when it was last
  asked for, and nothing that the activation holds, so a kept one keeps nothing alive. The environment names it, and two questions
  about one activation answer the same object. Of an activation that ended before anybody had asked, the position is 0: a return
  writes nothing down.

A view's reads ask first whether the activation is the asking process's (`OwnershipError`), then whether its
frame still stands (`live_frame_of_context`: the frame's stamp, which no other activation of the process
gets; `InvalidContextOperation`), and only then look. Which activation it is, everybody may know. No primitive
stores into a context, and none moves control to one.

**The bound of the stacks** (ADR-003's amendment; `mt_interp::stack_bound`). The frames and the values are
two growable arrays beside the heap. Together they may use the smaller of the heap's ceiling and 1 GiB. Before
a quantum, `Interpreter::run_for` asks a process whose stacks are large and secures their room, for 8,192 steps
at the most: a longer quantum ends there, and the stacks are asked again. Over the bound
it signals `ResourceExhausted` in the process, where a cancellation could be accepted: at a send or a backward
jump, and not in a cleanup. Handlers and `ensure:` blocks have room above it, and a process
that uses this up as well ends as one that has found the heap full. A push that needs more than the quantum's
room ends the quantum through the attention word. No send asks anything. A stack with 1 MiB or more of storage
has it from the system itself on macOS and Linux, so that it goes back there and not to the allocator
(`mt_core::Stack`).

**Migration** hands the `Process` to another worker; **helping** runs another process's
continuation with that process's authority.

**Cancellation** requests are set by capability holders and delivered only at `park()`, explicit
checks and safepoint polls when `mask_depth == 0`. Only the runtime masks, during continuation
establishment, publication, authority return, settlement and cleanups. A cleanup of `ensure:` is
masked from its protected block's end until it leaves, on both paths: the unwinder holds the mask
in its `UnwindContinue` frame, and an `ensure:` activation whose receiver completed holds it itself
(`Marker::MaskedCleanup`, released by `Process::run_drop_hook`). So a cleanup that began runs whole,
and one that never ends cannot be cancelled (ADR-003's amendment of slice WS-EN). An unwinding looks at each
frame a few times, however many cleanups it runs: it stops its walk at the first cleanup or boundary, and
notes how far down there is no mark that decides about a cleanup (`Process::nearest_marked`; ADR-003's
amendment "an unwinding walks the stack once").

An accepted cancellation begins a transfer that lasts as long as the process
(`Process::begin_cancellation`, `Cancellation::is_under_way`), and **a cleanup of an exit is a floor
for handlers**. The `UnwindContinue` frame of a cancellation's cleanup carries
`Marker::CancellationCleanup`, that of a cleanup of a transaction's or a closed child's abortive exit
`Marker::AbortCleanup`, and that of a cleanup of a failure which nobody has handled and which ends the
process or the body of a task scope `Marker::FailureCleanup`. A failure that leaves such a cleanup and takes the exit's place marks the
cleanups that it runs inside it as well (`Process::exit_mark`), so what the left cleanup block had
established ends with it. So does a completion or a restart that leaves a transaction. One that leaves the failing
body of a task scope marks only the cleanups of the body that remain: a cleanup that it runs before that, inside the
left one, still reaches the handlers there (§10.8). The exit frame of a collection or a reduction that is left on such
a way keeps the mark and hands it on (`Process::cleanup_mark`). `Process::live_frames_below` is the one walk every search for a handler reads:
it ends at the first mark, jumps from the second to the boundary of the scope that is left, and ends at the
third or jumps to the boundary of the task scope. So an
error in a cancellation's cleanup asks no handler outside the cleanup; it takes the cancelled
outcome's place, the cleanups that remain run, and the process ends as failed with the cancellation
retained in its description. A failure that a scope, a parallel operation or a transaction delivers to
a cancelled owner goes the same way (`Interpreter::signal_failure`). A `^` out of any of these cleanups ends
the cleanup, and the exit goes on; only the `^` of a handler outside a failing scope, which has taken a
signal of the cleanup, is a transfer of that handler and is performed, and so is one of its exception selector while it
is asked for such a signal. That transfer, and a completion or a
restart in its place, is not replaced in its turn by a `^` out of a cleanup that it runs within the scope.
Once a failure, or a transfer that stays in the cleanup, has replaced it, it does not come back
(`Process::return_stops_at`; §5.4, §8.3, §8.9, §10.8, §18.4; ADR-003's amendments of slice NF1 and of
2026-12-25).

**Handlers, signals and restarts are frames** ([ADR-040](../../maintain/adr/ADR-040-restarts-and-their-transfers.md)
A, B). An activation of `on:do:` carries `Marker::Handler`, one that establishes a restart
(`withRestart:do:`, §5.5) `Marker::Restart`, with the name, the text and the block, which the runtime checks as
it marks the activation (`Interpreter::establish_restart`), in its argument
slots. The signal of an exception is the frame of its search or of its running handler, or the
activation that runs its default action (`Marker::DefaultAction`). `pass` pushes such a frame too, which
says that it is no signal. `Process::signal_of` answers the innermost live one that is, and none where the
handler that goes on has outlived its own (§10.8): an earlier signal is another handler's. From a frame that
`pass` pushed it goes to the signal of the handler that has passed, though a later one may lie between. The search for a
handler leaves out those between a running handler block and the `on:do:` of its handler, and for what an
exception selector signals while it is asked, for a signal or by `isNested`, those between the signal and its `on:do:`
(`Process::search_frames_below`; §5.5.5). The frame of a signal also
holds whether the signal can be resumed: its first step asks the exception's class, once
(`Interpreter::ask_resumable`), and every later question is answered from there
(`Process::signal_resumable`). From the signal follow the restarts an exception sees (`Process::restarts_below`), where a resumption
returns to, and whether it is signalled in this process at all. Nothing is kept beside the stack, so a
rollback, a retry and a new process need no rule for restarts. Choosing one is an unwind like a
handler's `return:` (`Pending::Restart`): down to the establishing activation, whose marker goes, and the
restart's block runs above it. On its way it abandons the transactions it leaves
([transactions](transactions.md)).

A restart that may be offered outside its process (`withRestart:offering:do:`, §19.12.2;
[ADR-041](../../maintain/adr/ADR-041-restart-offers.md) D) is the same frame with a declaration in the slot where a
local one has `nil`. `mt-interp/src/declarations.rs` checks what the program wrote and copies it into an
array literal of pairs before the frame exists, and says whether an argument is an instance of a
declared kind. It compares representations and asks no authority: whether the argument may cross is the
boundary engine's question. Every place that takes an answer asks both.

**An answer plan** (`AnswerPlan`, §19.12.6; [ADR-041](../../maintain/adr/ADR-041-restart-offers.md) E, F) is a
read-only object that `mt-interp/src/answer_plans.rs` alone makes: rows of selector, restart, arguments
and bound, checked when it is constructed. The selectors are class objects and schemas, never names.
Whether its arguments may enter another process is the boundary engine's question when it goes there. An
activation of `privateGovernedBy:` carries `Marker::Governed`; its temporary holds how often each entry
has been applied. An exit ends handlers and restarts and no plan, so `live_frames_below` yields such a
frame from the part it passes over too. No walk begins there: it would not know of the exit. A child that
an operation creates under a plan begins in such an activation, a method of its safe callable
(`Interpreter::activate_governed`): the marker says `body: true` where the child's own base is below it,
and `false` for a closed child, whose base is an abort boundary.
`Transaction atomic:answering:` governs the block it evaluates, and `TaskScope run:answering:` the scope's
body: its activation lies two above the scope's boundary, by which `governs_scope_body` knows it.

The offer point (`mt-interp/src/offers.rs`) asks the plan of a process body, for an `Error` that is about to
end the body of a task scope in it too, or of a transaction's scope;
the search for a handler (`step_handler_search`) asks that of an inner `atomic:`, which has no boundary, and
that of the body of a task scope. Where the search ends inside further scopes, or the default action of a
`Warning` ends the process, `ask_scopes_below` asks the plans of the scopes around before the process's.
Both ask for a signal raised in the block: once a handler has forwarded with `pass`, the frame of the
signal that is passed decides (`Process::signal_passed_by`).
`apply_plan` compares classes by their superclass slots and arguments by the declared kinds, sends
nothing, raises the entry's count by a logged store, and unwinds to the restart as a handler's choice
does, or resumes the signal.

**Step limits** (ADR-T01 F row H3; ADR-019 B.12 as amended, TESSERA's decision
T47). `Process.steps`, the count a quantum spends, also bounds a transaction's attempt.
`Process::step_limit` answers the least limit of the attempt record's live meters that count —
one load and one compare without a meter —, dropping those whose activations are gone;
`has_live_meter` asks for one, paused or not. A handler search that moves below the activation of
a pause ends it there (`Process::end_pauses_above`), as an unwinding through it would, so that
nothing outside the pause runs uncounted. The meters and pauses are the record's
([part 6](transactions.md#conflicts-and-retry)). A meter may count the words that the process allocates
in place of its steps, and what the process's two stacks grow (`StepMeter::of_words`). Nothing ends such a one with its activation but
`Process::end_word_meters`, which `allocationLimit:during:` asks for where its block ends.
`Process.kept` holds what the attempt that a limit ended last had kept (`Attempt.kept`, `mt_process::Kept`: a
key, traced, and a number or bytes outside the heap), until the key's holder asks for it.

## The scheduler

The scheduler runs N workers (default cores − 1) over per-worker deques and a global injection
queue, with stealing filtered by pool eligibility and three priority bands under weighted
round-robin. A per-worker `attention` word, polled at sends and backward branches, stops the worker
at a safepoint for a collection ([part 5](heap-and-collector.md#collection-rounds)), a quiescence or
a stop. That safepoint lies between two instructions of the process (`Heap::safepoint_between`). While
another worker asks for a stop in which nobody is inside an operation, the word also has the bit
`ATTN_GATE`, and the worker stays there until that stop has come. Such a stop may change the layout of a
class, so a quantum begins by asking whether an attempt of its process is older than the last of these
changes ([part 6](transactions.md#conflicts-and-retry)). The reference executor replaces this with one deterministic seedable worker and named checkpoints
(ADR-011 A.2 and its implementation notes).

### Executors and workers

- **`run` and `serve`** take the parallel executor with the hardware threads less one, at least one
  (`RuntimeOptions::on_all_cores`; D269), and with it the JIT, on by default (ADR-036 F; WS-J5a;
  `--jit off` the opt-out). `--reference`, or a `--seed` alone, takes the reference executor.
- **`test`, `mcp`, `verify --fixpoint`** and every session opened without a command line
  (`RuntimeOptions::default`) take the reference executor; `--parallel` and `--workers N` the other.
- **The end of a program.** `manytalk run` stops the workers when the evaluation has ended, drains the
  Transcript on its own thread and prints the result last. What waited in the deques of the others goes to the
  injection queue once all have ended (`Scheduler::gather_deques`), and the command's own sends have a budget of their own
  steps (`Session::send_with`, `Session::drain_transcript`).
- **What a command sets for a process** it sets before it admits it (`Session::eval_process`): once
  admitted, the process may run on another worker at once.
- **On Windows** the default count is one processor group's processors less one, and Windows places the
  workers at every count (D123; `session::WORKER_DEFAULT`; ADR-024's section "Windows' processor
  groups for the workers"; WS-N5). Only the measuring build `worker-groups` gives each worker a
  whole group, the groups' shares proportional to their processors
  (`mt_platform::WorkerPlacement`).
- **The deques** are mutex-protected band queues. Chase–Lev waits for a measurement that shows the
  lock: at M2's exit the queue locks took about 1 % of the samples.

### The levers for short futures

See: ADR-011, "Implementation notes (M2 exit)".

- **Batch stealing.** A thief takes the front half of a victim's deque in one steal.
- **Stalled workers** (§27.2; ADR-011's amendment "A host call and the queue behind its caller"). A
  worker is marked while it waits in a host call (`Scheduler::mark_stalled`), and on every eighth pick
  the pool's other workers take the front process of a marked one's deque and run it, so what is queued
  behind the caller runs although nobody is idle. A long primitive marks nothing: the processes behind it
  wait until a worker runs out of work.
- **Spawning into idle workers.** A spawn goes into a polling idle worker's deque, or into the
  pool's injection queue.
- **Idle workers** (ADR-011's amendment "An idle worker sleeps until it is woken"). An idle worker polls
  for a few tens of µs, then waits on its own thread until a push wakes it, one worker per push. Its first
  16 waits in a row that bring nothing last 2 ms each, later ones until it is woken
  (`Scheduler::wait_for_work`). One of the sleeping workers keeps the image's next deadline: a sleep's, or
  the idle trigger's. So an idle image costs next to nothing with any number of workers.
- **What no queue shows** wakes a worker too: a stop, a host's process settled or its budget spent, the last
  worker gone to sleep (the host looks for a deadlock then), a timer that fired for nobody, a call of the
  host beside a pause. The scheduler counts these stirs, and an executor that has seen an older count
  doesn't sleep. That a sleep ends after a second at the latest is a backstop alone; the test build
  `idle-events-only` puts it at ten minutes and leaves out the 16 looks.
- **A host between two runs** (`Scheduler::leave_loop`, `enter_loop`) hands on what it was woken for, and its
  deque counts as a stalled worker's until it comes back. In each loop it looks once before it sleeps for long.
- **Global locks.** The slot table is sharded, the ledger's child records live in 16 shards with
  atomic admission, and no shared lock remains on the allocation fast path.
- **A budget of steps.** `manytalk run --reference` ends an evaluation that has run 200 million steps of
  its own; on several workers `run` has no such limit (D271). A host that gives one gets the same end at
  any number of workers: the steps count on whichever runs the process (`Scheduler::meter`,
  `Executor::run_until_own`).
- **Base priority.** `Task priority:` changes a child's band wherever the child is, and children
  inherit their creator's band (§6.2, §8.11.6).
- **Pools.** `--secondary-pool N` adds a second pool with workers of its own, which a task reaches
  by `Task execute:on: #secondary` (§6.6).

### Clocks, deadlocks and parked targets

- **Sleeps** end on the scheduler's clock (`mt_sched::Clock`; ADR-011 notes "WS-K3"). The parallel
  executor's clock is the monotonic one. The reference executor's is a virtual clock under
  `manytalk test` and the boot phase: it jumps to the earliest deadline once nothing is runnable and
  no service operation is pending, so a test's sleeps replay with its seed. Under `run --reference`,
  `serve --reference` and `mcp` it is the monotonic clock, and its idle wait ends at the earliest deadline.
- **Deadlocks** are reported only while no service operation is pending. An operation stays pending
  until its completion, handed over on a thread of the blocking-service pool (§27.1), has queued
  its process (`Scheduler::service_completed`; ADR-011 notes "WS-K4"). Only the operations a
  process parks on are handed over: a synchronous one, which its worker waits for itself, bypasses
  the pool's waker (ADR-011 notes "WS-K6").
- **Cancelling a parked target** is a wake, not the attention word. Where the cancellation is
  delivered, the target gives up everything it waited in before the unwinding begins
  (`exec::safepoint_at_wait`, `Interpreter::withdraw_wait`): its place at a checkpoint, held there
  under a script or in `Checkpoint await:` (ADR-011's fix notes "WS-K29"; its arrival stays
  recorded), among the senders that wait for a mailbox (ADR-017 B.5) and in the queues of the
  transaction-local grants (ADR-020 I.5). A cleanup may wait anew in the very step in which the
  unwinding begins, and what it registers then has to stay. The ticket of a queued access goes when
  the unwinding drops its frame, before it runs a cleanup.
- **A held join.** A join held at `#scopeJoinParked` whose step goes on without arriving there again
  — the owner's cancellation accepted, the scope settled — leaves the list too.
- **A wake for nothing.** The parallel executor may wake a parked process whose wait is not over,
  and most waits only look again. A process held at a checkpoint, and a candidate that waits for its
  turn, park there again before their step runs (`Executor::waits_on`), unless a cancellation is
  requested, their transaction is doomed or the turn has come (ADR-011's fix notes "WS-WK"). So a
  script's hold ends by its release or a cancellation, a family's also by a doom.
- **Events** (slice WS-K89; ADR-011's amendment). Every process slot counts the signals its
  process was sent (`Scheduler::signal_event`): a publication into a shared cell it watches
  (`mt_authority::watch`, keyed by the storage's identity hash, signalled after the value is
  visible — ADR-019's note: one store function, one announcement; a store into a storage nobody
  watches pays one load of its `STATE` word, whose `WATCHED` bit marks a watched one), a
  settlement it watches
  (`wake_all` raises each waiter's count), its host's input. `processAwaitEvent` parks on a sleep
  until the count moves or the deadline passes, comparing the count its caller read before it
  looked at its inputs, so that a process with many inputs waits without polling and loses no
  signal to a park in between. With words in place of the milliseconds it parks without a deadline on
  `WaitReason::Change` (wait kind `#change`): a `SharedQueue` waits so for an element or for room, after
  sixteen looks with a yield between them. Only a process of the session writes a shared cell, and a
  process that a host, a timer or a session may still wake waits on a service or a sleep, which keeps
  every deadlock from being reported; so this wait is part of a deadlock, and the report reads the words
  and the identity hash of the queue's reference from the parked send
  (`actor_diagnostics::awaited_change`).
- **Low space's watchers** (ADR-032 E.11.4 part 2, E.11.10; D200; WS-LS2). The heap counts its
  low-space signals (entries into low and critical) and level changes (entries and exits) at a
  global collection's end ([part 5](heap-and-collector.md#the-heap-rule-and-the-ceiling)). The
  executor's every scheduling decision (`Executor::run_one`, after the timers) hands both counts to
  `Scheduler::low_space_poll`, two relaxed loads and two compares while nothing moved: the first
  worker that sees the signal count moved wakes every process listed in `awaitLowSpaceAfter:`
  (`lowSpaceAwait`, wait kind `#lowSpace`, `WaitReason::LowSpace`), whose re-executed send
  compares again and parks again while unmoved; a moved change count signals the events of every
  process registered by `watchLowSpace` (`lowSpaceWatch`; withdrawn by `lowSpaceUnwatch`,
  `processUnwatchAll` and the process's settlement). So a signal from any collection, whoever led
  it, wakes them after its stop, and under the reference executor at the same step of every run
  of a seed. A low-space wait waits for allocation alone: the deadlock report names it ("waiting
  for low space") as any wait but a service's or a sleep's, and the report's confirmation polls the
  counts first (`Executor::deadlock`), so that a waiter whose wake is still due — the collection's
  leader held between its run's end and its next decision — is not reported.

### A transaction that runs alone

See: §16.8.2; ADR-019's amendment "A bound on the discards of a transaction"; ADR-011's of the same
date.

A transaction that conflicts keep discarding first holds back those who cause it
([part 6](transactions.md#the-bound-on-discards)) and then runs alone:

- **The pick** (`Executor::run_one`) publishes the worker's run, then reads the state of
  `mt_authority::precedence`. While a transaction runs alone, a process, a driver or a helper entry
  that is not of its family is set aside (`Scheduler::put_aside`). A foreign run ends with its quantum.
- **The beginning.** The transaction begins its attempt when every other worker rests or is *away*
  (`Scheduler::others_rest`): in a call of the host that may wait in the operating system
  (`progress::Away`). The same calls mark it as stalled for the others' steals (above). A worker that
  comes back while the pause stands counts as away on until its run
  ends, which it does before its process's next instruction. A process that ended fatally, whose report
  was the call, settles at once, and the worker counts as running for that (`Scheduler::run_on`); a
  driver that ran it looks again before it starts another position (`Executor::starts_another`).
- **The end.** After each quantum the family's steps are counted. A park of the family for anything
  but the family ends the pause, before the process is published as waiting. What was set aside is
  queued again, who was held back is woken, and the steps of all processes pay the debt before the
  next pause.
- **Nobody left to run.** An idle worker ends a pause whose family waits, and cancels a debt that
  nobody can pay, when nothing can run (`Scheduler::nothing_can_run`). It reads the workers' words
  twice and the queues and the slots in between, so that a process on its way into a run or out of
  it is not missed.

### Hand-overs, shared state and code modification

- **Hand-overs.** Owned words are plain relaxed atomics with no fence (ADR-015). Every movement of a
  process or of authority between workers is a synchronizing hand-over: the scheduler's slot and
  queue mutexes, the round's acknowledge and release, the ledger's locks, the service queue.
  ADR-011's slice-2 notes list each with its ordering.
- **Shared state.** State every worker must see lives in the session's `World` (code epoch,
  outcomes, fault scope) and in `SharedTables` (`RwLock<AuthorityTables>`). Facility handles are
  published with release/acquire ordering: settlement writes `STATE` last, and observers read it
  first.
- **The symbol table** is hashed by the Symbols' semantic hash (ADR-038 B; WS-S1): 2^k slots, probed
  linearly from the hash a Symbol's header holds, which no collection, compaction, re-form or load
  changes. It is read and changed under the heap's symbol lock (`SharedHeap::symbols_lock`) by one
  module, `mt_heap::symbols`, for the interpreter's interning, the live compiler's and the host's
  lookups: a lookup and an insertion read a few slots at every size; Symbols and tombstones fill at
  most half the slots, and the insertion that would pass that rehashes the live entries into an
  array of at least four times their number, allocated outside the lock, moved into and installed in
  one critical section. It is weak: a collection drops a Symbol nothing else reaches, its slot a
  tombstone, and moves no entry (ADR-023 D.3; WS-W2.3); a re-form of the code region rebuilds the
  table without tombstones (ADR-038 H).
- **Code modification.** The code-modification world stop (ADR-015 H7) covers method installation
  and removal, `Smalltalk at:put:`, the publication of a value class declared at run time (its
  superclass's `SUBCLASSES` and the class table) and the sealing of bindings.

## The admission ledger

The admission ledger (§27.6) holds slabs of `ChildRecord` (in sixteen shards), `EndpointRecord`,
`LeaseRecord` and `ScopeRecord`, each with its bounded aggregate inline:

- **Growth.** The slabs grow at reservation time, never at acceptance, up to the published
  capacities.
- **Walks.** A live bitmap per slab keeps every walk of a slab's records — the collector's root
  trace ([part 5](heap-and-collector.md#collection-rounds)) among them — to one step per live record
  and one word read per 64 slots of the slab's peak (A15–A16; Foundation §29.1). The actor table's
  trace and the authority and scheduler tables' maps still follow their peaks (ADR-011's note on
  §29.1).
- **The protocol.** `ledger.reserve(plan)` precedes every compound acceptance; acceptance flips the
  reserved records; settlement walks their intrusive links without allocating.
- **Fault injection.** Every allocation carries an `AllocationClass` (Application, Admission,
  Settlement, Reporting).
- **Reasons.** The minimal failure's reason codes (§27.6.4, a minimum) are `mt_ledger::Reason`'s
  seven, `VmFault` the runtime's own; for TESSERA an eighth and a ninth, `StepLimit` (7) and
  `AllocationLimit` (8), are the failures a transaction's attempt is delivered when it ends at one of its
  limits (ADR-019 B.12 and L.7 as amended for ADR-T01 H3).

**Records as holders** (§4.12.4). A transfer that asks everybody what he holds goes through the parked processes
(`Scheduler::each_parked`), the actors by their receiver, reporter, declared environment and messages (`Ledger::each_actor`), and the
other records (`Ledger::trace_all_but_actors`). What a creator has only offered for the environment of its actor
is no holder: nobody gets a value out of it who hasn't got it already.

## Futures, tasks and transfers

[ADR-011](../../maintain/adr/ADR-011-m2-runtime-interfaces.md) (Accepted 2026-10-18) fixes, in one record, the
interfaces of milestone M2; this document does not restate it:

| Section | Interface |
|---|---|
| A | the reference executor and its arrive-and-hold checkpoints |
| B | the wait protocol: `WaitReason`, `wait_edge`, park as a re-executed send |
| C | facility objects: runtime-protected heap layouts, ledger records that die at settlement |
| D | boundary invocation and validation |
| E | shared storage as versioned cells |
| F | failure publication through the trusted encoder and `Exception cause` |
| G | the ledger skeleton and the fault hook with its operation discriminator |
| H | the corpus classes of `Kernel-Concurrency`, `Kernel-Shared` and `Kernel-Transfer` |

### Where the interfaces live

- **Futures, tasks, processes, scopes, actors' handles and contexts** are protected runtime objects (§28.2): nothing but the
  primitives of this part makes one, and no reflection copies one or stores into it
  ([part 3](ownership-and-authority.md#protected-classes)).
- **The shared vocabulary** is in `mt-core`, `mt-process`, `mt-ledger`, `mt-conformance` and the
  corpus skeletons (runtime layout version 2; M2 slice 0).
- **The reference executor** is in `mt-sched` and `mt_interp::executor`, with the ledger records,
  the wait protocol (`Step::Parked`, the `Resend` frame, `run_for`), the checkpoint and schedule
  primitives, the `childCreate` primitive with `Future`/`Task`, and `--seed`/`--seeds` (WS-A). Its
  deviations are listed in ADR-011 "Implementation notes".
- **The corpus protocol of H** (WS-C): `SharedQueue`, `SharedDictionary`, `Generator` over a
  producer task, `TestRunner isolated`, `TransferResult build:` and `Context >> tempNames`.
- **A child's body has no home** (`activate_safe_callable_for`; ADR-011's amendment of 2026-12-24):
  the frame's `home` is `nil`, not `Oop::NULL`, which says "a method's frame, its own home". Every
  block made in the body inherits it through its context, so a `^` in one finds a dead home and
  signals `CannotReturn` (§6.8.8). Every other block's home comes from its closure
  (`activate_block`): a handler, a cleanup, a transaction's or a scope's block has its maker's.
- **The facilities' rows and the young space** (ADR-037 B.2; slice WS-Y1): `mt-facilities`' table
  carries the registry's `EscapeClass` too
  ([part 9](bootstrap-and-corpus.md#the-primitive-table-and-the-versions)). Its reads —
  `sharedAt`, `futureState`, `actorCurrent`, `actorMessageSelector`, `actorSenderBinding`, the re-dispatch
  `actorMessageRun` and the fresh read-only copy `arrayAsReadOnlyCopy` — are `Safe`; `actorSend`
  and `sharedAtPut` hand their arguments to another domain, an actor's mailbox and a cell every
  holder reads, and are `EscapeArgs`; since WS-Y3b `actorState`, `actorName`,
  `actorControlReference`, `sharedSize`, `sharedMode`, `sharedControlReference`, `futureValue`,
  `actorsSnapshot`, `processesSnapshot`, `processEventCount`, `processAwaitEvent` and
  `transferState` are `Safe`,
  and the creations (`childCreate`, `actorSpawn`, `scopeFork`), `actorClose` and
  `sharedStorageCreate` `Handover` —
  their closures and a creator's bindings escape, their allocations are global while they run,
  and the domain's other objects stay local —; every other row stays `Freeze`. A domain's end
  leaves its chunks with escaped objects as orphans the next domains adopt (C.4 as amended), and
  an actor's domain lives one turn (ADR-037's notes of WS-Y3b, F3).
- **A process's allocation domain** (ADR-037 A, G; slice WS-Y3). Under `--low-latency` each
  process allocates in a domain of its own, keyed by its pid while it lives
  ([part 5](heap-and-collector.md#the-process-local-young-space)): a worker attaches it for the
  on twin's quantum and detaches it after, so a migrated process finds its record on the next
  worker; the domain ends at the process's settlement (the executor's `local_settled`: the
  settled value escapes first, then the domain's chunks go to the pool), before its pid is freed.
  What the runtime hands from one process to another escapes where it crosses: an actor's accepted
  message and its arguments, the ledger's records (a scope's, a spawn's), a new process's roots
  and its `Init` behaviour, a settled `Done` or `Unhandled` value. `RuntimeDiagnostics
  collectLocalGarbage` collects the sender's domain alone (`concurrency::collect_local_garbage`).
  A local collection reads the process's roots from the stack's low-water mark (WS-Y4;
  `Process::local_roots_from`, `trace_local_roots`, `trace_below`): the frames from the topmost
  one the domain's last collection that left nothing plain reachable saw — found by the frames'
  generation stamps, which every push takes afresh — and the value stack from the lowest receiver
  slot among them, the rest as `Roots::trace` hands it ([part 1](layers.md#under---low-latency)).
  `RuntimeDiagnostics processes`' records gain `localWords` and `localFreezes` (WS-Y4): the
  domain's chunk words and freezes as its last slow path published them, `nil` without the switch.

### Outcomes, cancellation and escrow

See: ADR-011 C.3–C.4; WS-F2.

- **Failures.** A child's unhandled exception is encoded by the trusted encoder at result assembly,
  reached from the executor through `Interpreter::set_failure_encoder`, since the encoder lives
  above `mt-interp`. `futureValue` delivers it typed or as `IndependentFailure`; it lives in
  `mt-facilities` with `futureException` and `futureAwaitOutcome`.
  A structured operation's failure keeps the descriptions of its children's failures among its causes, and
  so does one that is itself a cause, as that of a collection in a scope's body (the module `children`;
  ADR-011's amendment of 2026-12-31). One description has as many of them as one operation retains, 16,
  the outermost failure's first, and marks itself truncated where some are missing.
- **The report.** As a process ends by an exception that nobody in it handled, the host gets a text for whoever runs the
  program (`Interpreter::describe_exception`): how the process ended and with what, who receives the error, and the
  stack. For it no method runs; the runtime makes the text of `ZeroDivide`, `MessageNotUnderstood`, `KeyNotFound` and
  `SubscriptOutOfBounds` from their fields (ADR-011's amendment on the report).
- **A child that cannot start.** Once accepted it settles with a minimal failure, whatever kept it from
  starting, and whoever created it goes on (`Interpreter::reason_not_to_start`; §27.6.7): a future, a
  task, a fork, an actor's turn (ADR-011's amendment to C.4). An invocation of a parallel operation
  settles as cancelled, and the operation has the failure (`Interpreter::materialise_invocation`).
- **The offer point** ([ADR-041](../../maintain/adr/ADR-041-restart-offers.md) A to C, H.3; `mt_interp::offers`). Where a
  default action gives up, and where the handler search meets an abort boundary or, for an `Error`, the
  boundary of a task scope, no frame has gone yet.
  `Interpreter::offer_point` walks the restarts that the signal sees, up to the base of the block that the
  failure is about to leave, and records those that were declared for the outside: the innermost of each
  name, at most 32. An answer plan that governs the block is asked before that, and finds the others
  too. `#resume` comes first when the signal can be resumed (`Process::signal_resumable`) and
  its escape schema names a kind of value; no method is evaluated. The record goes with the exception
  (`mt_process::Failed`) to the encoder: at an abort boundary with the failure, else where the signal ends
  (`Interpreter::end_signal`), before a cleanup block can change the exception or return its storage. Without
  such a restart nothing is allocated. At the exit of a task scope whose body has failed the exception itself
  keeps the described offer, until it is signalled again, and the description of a cause has it too. The
  `ScopeFailure` has a description of that failure beside it, with the offer, where there is one or where the
  exception lies in storage that the process may lose (`Interpreter::describe_failure_of_body`; H.4).
- **Fatal ends.** A process no host admitted that ends in a fatal VM error has it reported on the
  session's reporter as its settlement begins (`Executor::settle`; ADR-011 A.1, slice WS-K96) and
  settles the minimal `VmFault`; out of memory outside a lease settles an `ApplicationExhaustion`
  record marked `OUT_OF_MEMORY` instead, which its first observation — `futures`'
  `failure_payload`, an aggregate's `minimal_description`, an actor's reporter — makes a typed
  `ResourceExhausted` in the observer's context (`Interpreter::exhaustion_description`; the
  administrator's decision of 2026-12-17, D199). A host's process keeps its raw outcome.
- **Cancellation.** A cancelled child publishes a `CancellationDescription`. The cancellation
  capability is a bearer handle over the child record.
- **Escrow.** A transfer-mode child's `TransferResult` is published into escrow by a resumable
  settlement that parks at `#escrowPublishBeforeAcceptance`/`#escrowPublished`, and parks there
  again when any wake but the release picks it (WS-K28). It is claimed through `TransferReceiver`
  (`claim_escrow`) or abandoned: a published unit goes to managed discard (`discard`), and a producer
  still at work is asked to cancel. The recipient's termination does the same for every unclaimed
  endpoint (`Ledger::abandon_endpoints_of`; ADR-011's amendment of slice R7a) and waits for no
  producer.
- **No allocation.** Settlement proper allocates nothing.

### Observing a cancelled producer

A process's own cancellation — a request against it, or its enclosing structure's propagation — is
a non-resumable control transfer; observing that some other, independent activity was cancelled is
not (ADR-011 amendment; Foundation §8.8, §9.3 as revised on 2026-10-19; A11):

- `value`, `join` and `claim` on a cancelled producer signal `ProducerCancelled`, an ordinary
  failure carrying the producer's cancellation description, unless the observer's own cancellation
  is pending, which wins.
- Structured joins and cancellation-only settlement keep delivering cancellation as control: a
  structured child is cancelled only through its operation's propagation, so that cancellation is
  the invoker's own. The exception is a task scope that its owner cancelled: that cancellation is
  contained in the scope (§8.9, §10.5).

## Actors

[ADR-017](../../maintain/adr/ADR-017-m3-actors-runtime-interfaces.md) (accepted 2026-10-18) fixes the actor
runtime of milestone M3; WS-A4 built its core.

### The actor runtime

- **An actor** is a ledger record (the actor table) with a home region in `Domain::Actor`, one
  shareable `ActorReference` object (its identity) and an owner-bound `ActorControl`.
- **Its specification** is read once, with the creator's authority: another process may write a lent
  slot of an `ActorSpec` that isn't completed while `actorSpawn` runs. What the primitive judges, and
  what the actor gets, is the copy rooted in `Interpreter::scratch` (the amendment to E.1).
- **A creation** is judged, reserved and allocated first, and then accepted in one step
  (`Interpreter::accept_creation`; §15.12.2), inside a world stop if units go along. `Actor spawn:` answers the control.
  `createWith:arguments:` and `createFrom:` answer a handle for the start as well: the `Future` of the init message, or
  one that is complete, where the root of a unit is the receiver and no init turn runs. What an initializer answers is
  judged (`validate_receiver`), that of `Actor spawn:` too. An actor without a receiver closes, and its reporter hears of it, unless that is the
  Transcript and the exception has been reported already (`has_told_of_the_start`).
- **Turn authority** is an `actor` field of the turn's `AuthorityContext`, admitted by the slow path
  of the barrier.
- **Messages.** Every accepted message is a child record whose turn process materialises when the
  turn starts, so a queued message has no process and no scheduling decision can start it early
  (§13.1).
- **Acceptance** follows §15.2 under the actor's lock, inside a world stop when the message has transfer
  arguments, whose regions move into the actor then (§15.11.3).
- **A transfer argument** is one runtime-protected object for the sender, the message and the actor, so its state,
  `Prepared` or `Accepted`, is the same for all. The walk over a message's arguments finds it in a value too, and notes what
  refers into the sender's units (`boundary::validate_message`). Then its state is asked, who owns the unit, whether the unit is still
  there and whether something of it is lent (`Interpreter::check_unit`), before the message is made and once more in the
  stop. A member that may not go along is a `BoundaryViolation`
  ([the members of a unit](ownership-and-authority.md#the-quiescence-handshake)). The units of one message are judged together and may refer to
  each other, and so are those of one creation (§15.11.3).
- **A reference that the sender has kept** into what the receiving actor owns by now may come in a message, by itself, in
  a value or in a unit (§15.11.4; `Interpreter::sends_from_outside`). The actor and the children of its turn can't
  send what is the actor's.
- **Mailboxes** reject (`MailboxFull`) or let senders wait with a FIFO hand-off (Companion §3).
- **Requests** answer a `Task`. **Closing** runs the seven steps of §15.7.
- **Diagnostics.** `RuntimeDiagnostics actors` and `waitChains` present known wait edges and cycles
  (§31.1).
- **Persistence.** Idle actors travel in the image as a persisted root under their original region
  tags.

### Where the actor core lives

- **The vocabulary** (A4.0): `mt_ledger::actors` (the actor table beside the child records),
  `AuthorityContext.actor` with `Principal` in `mt-authority`, `Process.turn`, the actor layouts
  (runtime layout version 3) and the corpus package `Kernel-Actors`.
- **Turns** (A4.1): `mt_interp::actors`, with the actor primitives beside it, registered by
  `mt-facilities`.
- **Diagnostics** (A4.5): `mt_interp::actor_diagnostics`.
- **Persistence** (A4.6): `mt_interp::actor_persistence`.

**How they work:**

- **Turns.** A message accepted while its actor is idle starts at once in its sender's primitive
  (`start_turn`). A turn's settlement ends with `finish_turn` on the settling worker, which reports
  a failed one-way turn and starts the next queued message there.
- **Wait chains** are computed from `Scheduler::wait_edges` and the ledger without allocating:
  inside a world stop for `RuntimeDiagnostics waitChains`, inside the executor's quiescence for the
  deadlock report, which names actor cycles.
- **Persistence.** The build drains the boot phase and saves the actor table and the authority marks
  as persisted roots 1 and 2. Opening the image retires every saved region id and tag except the
  actor regions' tags, which are restored.

### Freeing actor records

An actor's record counts its holds: every accepted message until its child record has settled and
its turn's process is gone, and every endpoint naming the actor (ADR-017 amendment, D17; M4 slice
0).

- **Reclaiming.** The release of the last hold of a terminated actor reclaims the record
  (`Ledger::release_actor`: the executor after a turn, the paths that settle a message without a
  turn, the closer of an actor that terminated at once).
- **Generations.** The actor table is a vector of slots with generations; a reclaimed slot is reused
  under the next generation. An `ActorId` is a slot and a generation, carried whole by references
  and controls (packed like a child index), `Domain::Actor`, turn contexts and principals.
- **Stale ids** name nobody: every lookup compares the generation, a reclaimed actor's reference
  reads as terminated, and its regions keep its id, which no later turn holds.
- **Bounds and counts.** `--ledger-actors` bounds the actors that exist at once;
  `RuntimeDiagnostics actors` lists them and `actorCounts` counts the reclaimed ones.
- **Images** (runtime layout version 4) carry the idle accepting actors at their ids and, per slot,
  the generation its next actor takes, so a saved reference to a terminated or reclaimed actor
  restores terminated.
- **Actors that nothing can reach** (§4.12.4, "Collection of actors") are collected, alone or in groups
  that refer only to one another, by the collection that finds them so, the record traced as an
  ephemeron root with its reference the key
  ([Weak references](heap-and-collector.md#weak-references); ADR-023 D.4 and its amendment of
  2026-12-26). It is no termination: no code runs, and nothing is reported. The test runner
  therefore does not close idle actors (D47).

### System services and the web listener as actors

The boot phase spawns the `Transcript` service (`TranscriptService`) and the
`SystemChangeNotifier`, binds their references to sealed class variables (`TranscriptStream`'s and
`SystemChangeNotifier`'s `Service`), and the build saves them idle (ADR-017 J, ADR-014 §5; WS-E4).

**The Transcript service:**

- `Transcript show:` is a one-way message. The service's turns write the host device
  (`transcriptWrite`) and offer each piece to their subscribers — actor references and
  `SharedQueue`s, never blocks (`ServiceSubscribers`) — so output is asynchronous and ordered per
  sender.
- `Transcript flush` is a request. The CLI drains the service before it reads the device
  (`Session::drain_transcript`: `run` before the result, `test` after every test).
- A write that meets a full pipe waits in the operating system. The worker lends its roots for the
  call (`Interpreter::in_host`, a managed wait), as for the report of an unhandled exception, so a
  collection of another process goes on beside it, and so do the processes queued on it (ADR-011).
- The service keeps a bounded buffer of recent output (`contents`, `TranscriptService bufferLimit`
  characters) in an `OrderedCollection` used as a queue, whose Array stays within four times its
  largest size (WS-K2).
- It is the default reporter of actor failures (`Actor defaultReporter`).
- Under `serve`, the host's `report_unhandled` queues each report and `serve` hands the queue to the
  `Transcript` service between two slices, in a doit of its own (ADR-021 D.5); `run` and `test`
  print it on standard error.

**The notifier.** The code-modification methods announce immutable `SystemChange` values to the
notifier after their primitive succeeded, and tell it before the primitive that a change is under way.

**The web listener.** The web server's `HttpServer` is the behaviour of a listener actor; each turn
is one serving slice ending with a message to itself (§15.9.4), and the listener has a clean stop:

- `#stop` is served between slices. It comes from `manytalk serve`, which drives the executor in
  slices (`Executor::run_all_until`) and sends it with `Executor::send_to_actor` on a `stop` line or
  the end of a watched standard input, or from the `server.stop` operation.
- Connection tasks stay `Task`s, kept across turns by their observation and cancellation
  capability. Through it `#cancelConnection:` (the `server.cancelConnection` control, ADR-021 D.5;
  WS-E8.4) cancels one of them by the pid it recorded in its control cell.
- The processes tool shows `RuntimeDiagnostics actors` and `waitChains` (`diag.actors`,
  `diag.waitChains`) with cycles highlighted.

**The sources writer.** With `--sources-dir`, a `SourcesWriter` actor, whose turns are the one
writer of the granted directory's Tonel files, rewrites a class's file in place after each browser
save, class definition, header change and new version, and a package's `package.st` after its
definition (WS-E8.2). It writes through `mt-net`'s `fileWrite`, which the host confines to the
package directories' Tonel files (`mt_net::sources`; ADR-021 D.6). A removal is a warning naming
what to delete by hand.

**Outgoing connections, the data directory and the keys** (ADR-T01 F rows H4, H5
and H8; ADR-008's and ADR-021's amendments; TESSERA's decisions T32, T48, T69 and T70). More of the
host's grants ([part 1](layers.md#the-crates)) reach `mt-net`'s blocking-service pool beside `fileRead`
and `fileWrite`, all external effects refused inside a transaction:

- **`netConnect`** (`Operation::Connect`) connects to a place that the host admits before any attempt
  (`connectable`): a loopback port that one of the pool's open listeners is bound to, or an address
  with a port granted at the start (`ServicePool::grant`, `mt_net::Reach`; slice tessera-network),
  without which the pool itself refuses whatever is beyond loopback. It enters the connection in
  the handle table as an accepted one, held by the process that connected. A refusal, or a connection
  not made in time, answers `nil`. The connection is one attempt for all of its time, on a thread of its
  own; the worker waits for it in slices, so that it sees the pool's stop (TM7's slice 7r). `netListen` binds loopback, or an address granted for it.
  `netLocalPort` with nil tells which listeners are open, whoever holds them, and since when (`ServicePool::listeners`).
- **`netConnectBegin`** (`Operation::Begin`, `pool/attempt.rs`) answers the handle at once and makes
  the connection on a thread of its own, at most 64 at a time: over a network an attempt takes a round
  trip, or its whole time where nobody answers, and a loop that keeps connections to several machines
  can wait for none. The handle takes a carrier, is waited for and is closed as a connection's is.
  Whichever operation comes next puts the connection made in its place and starts its handshake. One
  that was refused, or not made in its time, is a connection that failed: `netReady` reports it, and
  `netCarrier` tells it from a handshake that failed.
- **The data directory's seven operations** (`Operation::Data`, `mt_net::data`) append with or
  without a sync, read a range of at most 16 MiB, size, list, delete, replace atomically — a
  temporary file beside the target, synced, renamed over it, the directory synced — and truncate.
  Each starts from the directory the host opened and holds; a path is relative, at most four plain
  names checked before any I/O, each opened in the one before it, and no symbolic link is followed.
  The data primitives reach nothing else, and `fileRead` and `fileWrite` do not reach the directory.
- **The host's own operations** (`Operation::Hosted`; F row H8, slice tessera-hood-trust) carry a
  primitive's name and a function the host made from its checked arguments, which a service thread
  runs: `mt-net` knows nothing of what it does. The trust suite's nine primitives on a key or a
  secret by name are of this kind (`manytalk`'s module `trust` over `mt-trust`), so a root signature
  of a quarter of a second holds up no interpreter worker. `trustVerify`, which uses no key of the
  process, is no operation of the pool: it is a pure row of the interpreter, whose algorithms the
  host lends through `Host::trust_verify`, and runs where it is sent, in a transaction too.

**Secured connections, one wait for many, pending places** (ADR-T01 F rows H7 and H8,
slice tessera-carrier; ADR-008's amendments). Seven operations more on the handle table's connections:

- **The line** (`mt-net`'s `pool/secured.rs`). A connection is plain until `netSecure` gives it a
  carrier, which it refuses once a byte was read or written or while an operation runs on it. A
  connection of which one end is no loopback address is never plain: until it has its carrier, a
  read, a write or a shutdown fails and closes it (`Line`'s `exposed`; slice tessera-network).
  `netRead`, `netWrite`, `netShutdown` and `netClose` then go through the carrier. One lock a
  connection covers the carrier and the socket together, so records leave in the order they were
  sealed and a record the socket took in part is finished before the next. It is held only for
  cryptography and for socket calls that do not block: the socket is non-blocking from `netSecure`
  on, and an operation waits outside the lock, in slices, so that a read and a write of one
  connection never hold each other up. Whichever operation comes takes both directions as far as
  they go; without one, nothing moves.
- **`netReady`** (`pool/ready.rs`) waits on one pool thread for up to 1,200 connections and
  listeners and answers the places of those that are ready: bytes to read, an end, a failure, a
  connection to accept, or a handshake that no operation has seen the end of. It carries running
  handshakes on by itself, so a connection that is only part of the way wakes no process.
- **The pending places** (`pending.rs`). `netPending` holds a listener to the process's one rule. Its
  accepts take a place before they accept; `netOpened` and `netClose` give it back; a thread of its
  own, there from the first rule on, closes the connection whose deadline came first, under the lock
  that `netOpened` takes, so that a connection either opened or was closed at its deadline.
- `netCarrier`, `netExporter` and `netRekey` look at the carrier, answer the connection's binding, and
  change its keys.

## Structured execution

[ADR-018](../../maintain/adr/ADR-018-m4-structured-execution-runtime-interfaces.md) (accepted 2026-10-19) fixes
structured execution, the design of milestone M4. Borrow and allocation requests are values in the
one `under:` plan of a fork or a collection. An accepted request is a lease record in the ledger and
a grant in the authority tables, which the barrier's slow path consults.

### The design

- **Grants.** Subtree grants are cached like ownership, range grants are checked per access, and
  writes under a lease are boundary validated against the target's domain. A grant is accepted
  under the tables' lock with the issuer's caches flushed, and returned without a world stop or an
  allocation.
- **Allocation leases.** An allocation lease owns a fresh subdivision of its destination region,
  parented under its issuing lease, so a return consolidates by ending. A primitive's fresh object
  is filled under the lease's rule (`Interpreter::fill_slot`, each reference validated for the
  destination); `shallowCopy` fills in its mode's store form since WS-Y4 (`fill_slot_as`, the off
  form `fill_slot_unengaged`, ADR-037 F.3).
- **Scopes.** `TaskScope` forks are child records of a scope record whose inline aggregate keeps
  K = 16 failures in aggregation order.
- **Collections.** Parallel collections and reductions are compact operations whose invocations
  materialise lazily on the workers that run them, started by scheduler drivers.
- **Cancellation and settlement.** Every structured child polls its scope's sticky cancellation
  word and settles its leases before its outcome. Every join accepts the owner's cancellation
  without abandoning settlement (§8.9, §10.7).
- **No abrupt ends.** An owner that ends in a fatal error settles its structured children before it
  settles, and exhaustion under a lease is a catchable `ResourceExhausted`.
- **Validation.** Primitive fills of storage under a lease validate what they store; a child's
  result is judged by the invoker's authority, fresh storage by lease ancestry.
- **Retired regions.** The regions of forgotten processes and reclaimed actors are retired, one kind
  bit per tag keeping every verdict unchanged.

**The tag space.** Tags stay 32-bit, so the tag space bounds a long-running image. Admission secures
a tag credit for every child, so exhausting it is a `ResourceExhausted`. Retired tags that a full
collection proves absent are reissued (D37, question 10; ADR-021 E.4 h; ADR-022 J row 5;
WS-A12.3; [part 3](ownership-and-authority.md#the-authority-tables-and-the-tag-budget)): the space
bounds the tags held at once, not every tag ever issued, and the horizon is the longest interval
between two full collections it allows.

### The vocabulary

See: ADR-018 A (slice M4.0).

- **`mt-core`**: 48-bit pids, `LeaseIdx`, `ScopeIdx`.
- **Runtime layout version 5**: the structured layouts, and an `ORIGIN` slot beside every outcome
  slot that can hold a packed minimal failure.
- **`mt-process`**: `WaitReason::Scope`, `Process.invocation`, sticky cancellation words,
  `Marker::ScopeBoundary`, the `ScopeExit` and `StructuredJoin` native frames.
- **`mt-ledger`**: the lease and scope record types with the inline aggregate and their capacities.
- **`mt-authority`**: the tables' map storage with retired tags and the tag budget,
  `Recipient::Owner`, `validate_result` and `validate_structured`.
- **`mt-interp`**: the fallible allocation path `Interpreter::alloc_tag` with its `home_tag` hook
  and lease branch (children that can allocate in an invoker's region end the record of where its objects lie;
  [part 3](ownership-and-authority.md#allocation-under-a-selected-region)), and `Interpreter::return_all`, which settlement calls.
- **The primitives and the corpus**: the structured primitive rows (`mt_interp::structured`,
  `mt_facilities::structured`) and the `Kernel-Structured` package.

Settlement writes the origin into the `ORIGIN` slot, because the packed SmallInteger keeps category,
reason and flags only.

### Grants and borrows

A lease is two records under one `LeaseIdx` (ADR-018 B; WS-A6):

- its bookkeeping in the ledger's lease slab: holder chain by pid, lease tree, waiters, handle;
- its authority in the tables' grant table (`mt_authority::grants`): coverage (a subtree, a range
  of one identity-confirmed object, a union, fresh storage, a shared storage's cells), mode,
  delegation, holder, parent.

**Acceptance.** A compound acceptance:

1. validates the plan under the tables' read lock;
2. reserves the ledger's records (whose indices the reservation pre-assigns) and the table's
   capacity;
3. installs every grant under the write lock, the acceptance point, before the records are filled;
4. has the issuer flush its caches.

**Access.** The slow path admits an owner unless a covering grant suspends it, and a non-owner
through a lease of its context. Owners' and lease reads' verdicts are cached; a write under a lease
never is, and has its stored reference validated against the target's domain.

**Return.** A return removes the grant and frees the record without allocating, descendant-first;
`Interpreter::return_all` runs it for every settling holder.

**Special cases:**

- **Lent ranges.** A lent range takes its object's subdivision off the cached path: every access to
  it is decided per object and slot (the barrier probes the slots on a miss), primitives resolve
  whole objects (`resolve_object`), and structural operations on lent storage answer
  `BorrowConflict` (ADR-018 C.8).
- **Shared storage.** A grant over a shared storage is accepted inside a world stop, which marks the
  storage's `STATE` and orecs (B.5); the shared primitives consult the grant table only while
  these say that a grant may cover the cell.
- **Resolution.** A plan's borrow requests are resolved for the operation that carries them
  (`Interpreter::resolve_borrows`, B.7's assignments) and validated whole. A sequential lending
  reuses one ledger record. A borrowing entry that names a lexical cell is `InvalidCapture` (B.9).

### Allocation leases

An allocation lease is a fresh subdivision of its destination region (ADR-018 C; WS-A8):

- **Creation.** It is created at acceptance under the destination's root, or under the issuing
  lease's fresh subdivision for a redelegation, from a tag credit its reservation secured.
- **Records.** A record (`mt_authority::fresh`: holder, whether it is delegable, quota lease) sits
  beside its grant (`Coverage::Fresh`) in the grant table. One `install_plan` accepts a plan's
  borrows and leases under one write lock.
- **Selection.** Selected with `allocateDuring:`, the lease makes every allocation the program asks
  for carry the fresh tag. The objects the runtime creates for the execution (closures, exceptions,
  reflective messages, templates, descriptors, completed values) stay in the process's default
  domain (`Interpreter::runtime_tag`: its home region, or its default allocation lease).
- **Access.** The slow path's first rule for such a tag is the nearest live fresh subdivision: its
  holder alone is admitted, with every write validated for the destination's domain, as is every
  reference a primitive copies into storage it allocated there.
- **Ending.** A lease ends by removal: its subdivision then names a dead lease, so the walk passes
  on to the issuing lease's, or to the region and its owner — consolidation without relabelling an
  object.
- **Quota.** A tree's quota is one counter in its root lease, charged in `Interpreter::alloc`;
  exhaustion under a lease is `ResourceExhausted` in the allocating process. A primitive refused
  after its allocation gives the charge back (`Interpreter::refund_refused`).

**Temporary footprints** are range records over slots of a lease's fresh storage — named slots
numbered from `NAMED_SLOTS` — that its holder lends through the borrow plans and that end with the
lease. A borrow of a dead one is `InvalidFootprint` for every issuer, checked before the issuer's
authority (one bit per footprint id ever issued as a temporary).

### Default allocation leases

A structured child allocates, without a plan element, as fresh storage of the allocation domain its
invoker had selected when the operation was accepted: the innermost explicit selection, the
invoker's own default lease, or its home region (§4.3; ADR-018 amendment A9 after the Foundation
revision of 2026-10-19; A9). While a selected owned region is sealed or no longer the invoker's, the
operation is refused before a child is accepted, as an allocation of the invoker's is
([part 3](ownership-and-authority.md#allocation-under-a-selected-region)).

- **Delegation.** Beneath a delegable explicit lease the child's default lease is a descendant,
  charged to its quota. A nondelegable lease, and a plan's `AllocationRequest private`, give the
  children private allocation, a lazy home region.
- **A shared region** gives no lease: the children allocate in it directly (§4.21.2; `ChildDefault::Shared`). Such a child starts
  with the region beneath every selection that it will make (`AuthorityContext::shared_default`), so whatever asks for the selected domain
  finds it: an allocation, a wait, the child's own children. Nothing is counted and nothing returns. What it runs on goes to a
  lazy home region.
- **No records.** A default lease has neither a ledger record nor a grant. The destination is
  recorded with the child (`AuthorityContext.default`; once per operation for a collection's
  positions).
- **Its storage** is a `Default(pid)` subdivision created at the child's first allocation from the
  tag credit its admission secured, its record taken from the worker's batch of reserved
  subdivision records, without the tables' write lock (ADR-021 E.4 f; WS-A11.5). The destination
  region — and an explicit parent lease, whose return waits for them — counts the live ones.
- **Access.** The barrier's fresh arm admits the holder alone, as an owner (cached; its stores are
  not validated, since a child keeps its handles, blocks and exceptions there), and refuses
  everyone else.
- **Ending.** Settlement ends the lease allocation-free, and its storage then answers as its parent
  does, so the invoker reads what the child installed or answered without a transfer or a copy.

**The runtime's objects** for the child (closures, exceptions, messages, descriptors) are default
storage too. A closure that another process evaluates signals `OwnershipError` before its body when
its environment names a mutable cell, and so does every read of another process's context.

**Escape and retirement.** The boundary engine marks a default subdivision escaped when it admits an
object of it for a target outside it, and the retirement batch retires the default subdivisions that
never escaped, so a long-lived destination keeps only the storage that joined its graph. A worker forgets a
settled child after it has published the outcome, so a batch can take the invoker, or the region, before the
child: the child's default lease record then goes with the subdivision
(`AuthorityTables::forget_ended_default`), and the child's own batch finds nothing.

**Redelegation** has no depth limit: an owner restricts a lease with `AllocationRequest >>
nondelegable`, through which a descendant request is `OwnershipError`.

### Cheaper children and retirement

Every `Process` object is runtime-protected, so a child needs no region to exist (ADR-018 G.2–G.3;
A7.1):

- **Lazy regions.** A child's `AuthorityContext` starts unbound, and `Interpreter::home_tag`, the
  allocation path's default branch, creates its region at its first allocation from the tag credit
  its admission secured (`Process::tag_credit`; settlement hands an unspent one back). A child that
  only computes never takes the tables' write lock.
- **The tag budget.** Run-time creation is counted against it: `OwnedRegion create`, a subregion's
  registration, a host's process, a child's or an actor's admission refuse a spent budget with
  `ResourceExhausted` before any effect. An actor's home tag is reserved with its record.

**Batched retirement** (`mt_interp::retirement`):

- `Scheduler::forget_settled` records the pid in its slot shard, and the ledger counts reclaimed
  actors.
- `Interpreter::retire_settled` — asked at every scheduling decision, forced when a host forgets a
  process — scans the live regions once and retires those of forgotten processes and of actors whose
  record is gone, freeing their footprint records in one pass. It takes from the descriptors of their
  registrations what these covered, for the shared storages of ended managers too, so that nobody who has
  kept one holds the storage. It looks at the descriptors of those managers alone, however many others
  live. Therefore whoever asks for a collection of the whole heap runs a batch first
  (`retire_before_collection`), and so does the idle collection; any other neither runs one nor makes
  one due.
- One batch runs at a time, and one more per threshold the pending pids pass beyond the first, so a
  batch whose worker the system deschedules holds the next back by a threshold at most (G.3 as
  amended at M4's close). A forced batch runs alone.

**What a batch takes** (ADR-018 G.3 as amended; A7.4). A batch also takes a forgotten owner's sealed
regions — only the owner could unseal them — and every managed discard; escrowed and shared regions
stay. A retired tag keeps two bits for its region's kind (process, actor, discard) and one for
whether it was sealed, a retired region id one bit (sealed), so the boundary engine, the barrier,
`is_sealed` and `RegionDescriptor >> isSealed` answer for a retired region as for the live one
(`AuthorityTables::retire`, `retirement_candidates`, `region_is_sealed`).

### Drivers

A collection's or reduction's invocations are started by drivers (ADR-018 G.1; A7.2):

- **What a driver is.** A scheduler entry of kind `SlotKind::Driver(scope)` without a process, whose
  id lies beyond the pid space, so no reflection lists it. It is runnable in the bands like a
  process: picked, requeued, stolen.
- **How many.** An operation starts with as many as its pool has workers (one under the reference
  executor), and a settlement that makes a position ready requests one if none is live
  (`Interpreter::materialise_ready`, `Scheduler::request_drivers`).
- **A driver step** (`Executor::run_driver`) claims up to 16 ready positions — one under the
  reference executor, so a seed decides every interleaving — materialises them at once as runnable
  processes and requeues itself behind them, so it never holds a claimed position unstarted. A step
  that finds nothing ready retires the driver unless a position became ready meanwhile.
- **Helping.** An owner joining its operation helps one of its drivers (`helper_hint` for
  `WaitReason::Scope`).

### The per-invocation path

Each worker's interpreter caches the operations it serves (`mt_interp::invocations`; ADR-018
G.4–G.5; A7.3):

- **The view.** Their `OperationView` — kind, owner, band, pool, cancellation word, pid block, the
  per-position operands, consumers, endpoints and plan leases the record shares as `Arc` slices, the
  operation's oops — is read once under the scope slab's lock and emptied at every collection.
- **Reuse.** The entry selectors are interned once, and up to 32 settled invocations' native
  processes are re-armed for the next ones.
- **Settling.** A collection's successful invocation settles by one compare-and-swap of its position
  and one decrement of the unsettled count (`MemberStates`, `Ledger::settle_succeeded`); the last
  one takes the lock to record the outcome.
- **Running claimed positions.** Under the parallel executor a driver runs the positions it claims
  on its own worker, each for one quantum (under the JIT eight times the steps outside an attempt;
  WS-J6), in a slot `Running` from the start (`Executor::run_claimed`,
  `Scheduler::install_running`). One that yields or parks becomes an ordinary scheduled process, and
  the rest of the claim is spawned on the driver's worker (`Scheduler::spawn_local`).
- **Intervals.** The admission enumerates an `Interval` of small integers itself.

**Per-worker scheduler state:** re-used slots, local spawns, the forgotten count published in steps,
one retirement batch at a time while the backlog allows, padded counters, and unscripted checkpoint
passes that touch no shared reference count. The lease table answers a pid that holds no lease
without its lock (`HolderFilter`).

### Task scopes

A structured operation is a scope record in the ledger (`mt_ledger::scopes`; WS-F3) holding:

- its owner and the cancellation word every member polls as its own, sticky
  (`Cancellation::sticky`);
- its members by position and the unsettled count;
- the inline aggregate: the earliest 16 failures by position whatever their arrival order, the rest
  counted, operation-level failures apart;
- the recorded outcome of §10.5 — failure over the owner's cancellation of the scope over
  cancellation over success — and the owner's waiters.

**The scope-cancellation condition** (§10.5; ADR-018's amendment of 0.10.0) is that word, set once,
in `ScopeRecord::cancel_members` under the scope slab's lock: by a child's failure or cancellation,
the owner's accepted cancellation, a failure of the body, or the owner's `cancel`. It is no state of
the scope: an open scope that carries it stays open and accepts forks. The first dispatch of a fork
(`Executor::run_one`) is a cancellation point, so such a fork settles cancelled without its body
having begun. `cancel` is contained in the scope: the join answers the scope and the exit completes
its return, unless a child failed or the owner itself was cancelled.

A delivered failure names the members by 1-based position and presents a minimal record as a
`#minimal` `FailureDescription`.

**A fork's settlement.** A task scope's forks are child records that name the scope and their
position. Each fork's settlement (`Executor::settle_from`, D.3) returns its leases, hands back an
unspent tag credit, publishes its outcome into its `ScopedResult` and then records it in the scope
(`Ledger::settle_fork`). A failure or a cancellation sets the word before the publication
(`Ledger::cancel_for_member`), so that an owner that has observed it forks into a cancelled scope;
setting it ends the members' pending offers and wakes the running members.

**The owner's join.** The owner joins in a `StructuredJoin` native frame, masked from its push to
its pop, that accepts the owner's own cancellation as C (`Cancellation::accept_in_join`) and parks
on `WaitReason::Scope` until the scope has settled. That acceptance is delivered whatever the scope
records (`ScopeRecord::observed_acceptance`), a failure excepted.

**The scope's exit.** `TaskScope run:` runs its block above a `ScopeExit` frame
(`mt_interp::structured`):

- the unwinder stops there as at an `ensure:` (`structured::next_stop`);
- handler search for an `Error` stops at its `ScopeBoundary` marker;
- the unfinished children are asked to end where the end of the body begins, before anything unwinds: by a
  failure, those of the next scope that it leaves (`Interpreter::begin_failure`), by the owner's accepted
  cancellation, those of every scope it is in (`Interpreter::cancel_bodies_above`); so are the invocations of
  every operation on the way, where either begins in the handler of an offer;
- the frame's exit protocol settles the children and completes, replaces or delivers the transfer
  by §10.8.

A process that ends in `Step::Error` while it owns structured operations parks its settlement until
their members have settled (D.6).

**Scoped results** (ADR-018 E.7 as amended; Foundation §10.3 as revised on 2026-10-19; A10). A
fork's `ScopedResult` answers once that fork has settled, before or after its scope settles. Before,
`value` and `outcome` park the owner on the fork's record as a future's observer parks (the handle's
first four slots are a future's), and the fork's settlement — authority returned first — wakes it.
The scope stays open meanwhile, its arbitration unchanged, so an owner consumes results while
siblings run and forks more children with them; `state` and `isSettled` answer without waiting.

**The next settled fork** (§10.3; ADR-018's amendment for D246). An owner that has sent `keepSettled`
before its first fork asks with `nextSettled` for the forks one by one, in the order in which they
settled. The scope's record then has a queue of the handles that are not answered yet
(`ScopeRecord::settled`), which keeps them alive, too. In such a scope a fork's settlement is one step
under the scope slab's lock: the word, the publication, the place in the queue and the count. So nobody
sees one fork settled and another not, and is answered the other first. The owner parks on
`WaitReason::Scope` with the mask as it is and is woken by the next settlement. The primitive takes a fork
off the queue as its last act, so a wait that ends otherwise has taken none.

### Offer channels

See: ADR-041 I; spec §19.12.8 to §19.12.10.

A supervised child whose failure finds no handler asks its supervising process what to do and waits.
What the two share is in the ledger (`mt_ledger::offers`), behind one lock, the last of the lock
order:

- An `OfferChannel` names the supervising process and queues the pending offers in posting order. A
  supervised future or task has one of its own; a scope or a parallel operation has one for all its
  supervised members. The child's record and the scope's record name it.
- An `OfferRecord` is one offer. It is `Pending` and then ends once, as `Answered`, `Declined`,
  `Abandoned` or `Withdrawn`. The offering process reads the ending and frees the record.

Two rules hold for everything that ends an offer:

- **Whoever ends it wakes its process.** The functions of the module answer whom to wake.
- **A request for cancellation sets the word, ends the offer, then wakes**, whatever its source
  (`ScopeRecord::cancel_members`, `Ledger::request_cancel` and the two clean-ups of a host). Posting
  reads the word under the offers' lock, so no answer is accepted after a request.

A channel opens with the acceptance of what it serves and goes with the child's record or the
scope's. One that closes before keeps how (`Closing`): by a withdrawal where the cancellation of its
children goes with the closing, an abandoned endpoint's or a cancelled scope's. A child that arrives
afterwards asks one question at each look, `OfferTable::refusal`: such a closing or its own word ends it
as cancelled outside every cleanup block, and any other closing lets its offer lapse. `RuntimeDiagnostics ledgerCounts` counts channels and offers.

**Posting** (`mt_interp::channels`). The offer point's second step pushes an `OfferWait` frame above
the signal. The frame has the offer described, posts it, parks on `WaitReason::Offer` (kind `#offer`) and
reads how the offer ended. Nothing has unwound until then, so an answer is a transfer to a restart that
is still there. A checkpoint stands before the first look at the channel (`#offerPoint`), one before the
posting (`#offerPosting`) and one after it (`#offerPosted`). A script's error there ends the offer and is
not offered itself. It is allocated while the frame waits, so a step keeps no reference across it.

**Delivery.** The supervising process is given an offer where it waits for the child, as an ordinary
send of `LiveOffer >> privateDeliver`, which signals `RestartOffered`. The activation of that method is
marked `Marker::Delivery`; while it is live its offer is not delivered again.

- **A future, a task, a scoped result, the next settled fork.** The observing primitive never parks in a
  process that supervises. It fails into its method, which loops over the primitive `offerAwait`: an offer or the
  outcome, whichever is first. `awaitOutcomeOrOffer` answers the same as data.
- **A claim** (§19.12.12). `TransferReceiver >> claim` does the same over `endpointAwaitOffer`, which
  parks on the endpoint. The handle names the supervising process, who must be the recipient. The
  receiver's `awaitOutcomeOrOffer` answers the `LiveOffer` or an `EndpointOutcome`.
- **A join, a collection, a reduction.** The `StructuredJoin` frame looks for an offer before it parks
  and sends from there (`deliver_from_join`). It gives its cancellation mask up while the handler runs
  (`JoinDelivery`) and takes it again when it is stepped next.
- **Leaving a collection from the handler.** The unwinder stops at the collection's frame, which
  becomes a `ScopeExit` frame. Its exit protocol cancels the operation as an owner cancels a scope,
  settles the invocations, returns the plan's authority, disposes of the endpoints, and completes the
  handler's transfer or signals the failure that was established.

**Closing.** `begin_scope_exit` requests the cancellation of the children first, where the body has
failed or was cancelled, and then closes the channel: their offers end as withdrawn, not as abandoned.
The channel of a collection or reduction stays open until the operation has settled, so that a callback just
before its offer point ends as cancelled too when a handler leaves.
A process that supervised closes its channels in its settlement, before its outcome is published
(`close_channels_of`). The endpoint of a supervised producer names the producer's channel, and the
abandonment of a `Pending` endpoint, explicit or by the end of its recipient, closes it in the same
event, under the endpoints' lock.

### Parallel collections and reductions

A parallel collection is one scope record admitted at once (Companion §4.4): a runtime-protected
input snapshot, a result Array, a pid block and, per position, a state byte and the operands its
invocation takes (`mt_ledger::Topology`).

- **Invocations** have no child record. An invocation's process is materialised when its position is
  claimed (`Ledger::claim_positions`, `Interpreter::materialise_invocation`, by the operation's
  drivers), carries `Process.invocation`, enters at `SafeCallable >> privateCallback:` and settles
  into its position: its result judged for the invoker, or for repeated sharing
  where the result Array lies in a shared region, and written into the Array, its
  failure into the aggregate. The entry method is no part of the child's logical stack: `Context >>
  sender` ends the chain at the callback's body, and in an actor's turn at the method that the message
  calls (`Interpreter::is_callback_entry`, §28.1), as it
  ends at the body of a future, a task or a fork, which has no entry method. The frame itself stays:
  what reads frames, as the report of an unhandled exception does
  (`Interpreter::describe_exception`), still shows it.
- **The join.** The invoker joins in the same `StructuredJoin` frame as a task scope's owner.
- **Reductions** are the same operation with readiness. A fixed tree's node takes its two operands'
  results (leaves from the input snapshot, `initial` first), and the settlement that brings a node
  its last operand pushes it onto the record's ready stack and requests a driver when none is live.
- **Transfer collections** give each position a private endpoint received by the invoking domain.
  Its callbacks publish into escrow at their settlement, and the join hands every unit to the
  invoker in one world stop, all or none, or discards every escrowed unit before it delivers a
  failure or a cancellation (§11.9). The collection of the roots is allocated in the invoker's
  selected domain at the handoff, once the operation's plan has ended. Whether that domain can hold
  the units is examined before admission (`refuse_transfer_domain`, §11.9.9): a region of the
  invoker's own or a child's default lease can, a shared region and an explicit lease cannot, and
  a sealed, lent or lost region refuses as it refuses an allocation.
- **Empty input** invokes nothing, and is judged all the same (§11.2). `judge_operation` is the one
  judgement of an operation's arguments before its admission: the plan's requests, the children's
  default allocation domain, the captures, the leaves. The admission takes it for its positions, an
  empty operation for one position held by pid 0, whose requests are never installed.

**No parallel sequential fold** (ADR-018 amendment; Foundation §12.2 as revised on 2026-10-19; A12).
A fold whose every step depends on its predecessor's result has no parallelism. The baseline's
reductions are the fixed tree and the associative contract, whose nodes combine independent
operands. A sequential fold is `inject:into:` in the invoking process, a shape Level 0 may speculate
on (Part VI) — not restricted Level 0, whose deferred references never leave the frame that issued
them, so a fold's block gains nothing there (ADR-022 D.5; [part 8](level0.md)).

### Plans

An operation's `under:` argument is resolved before any effect (`mt_interp::plans`; WS-F3.6):

- **One reading.** The operation first makes the plan its own (`plans::own_plan`): a plan that others can
  change is read once with the caller's authority into a read-only copy, which takes the argument's place.
  What starts the children long afterwards reads what was judged (ADR-018's amendment to B.3).
- **Resolution.** Its borrows are resolved by WS-A6's resolver with the operation's assignment, its
  allocation requests one lease per child or position by WS-A8's. Captures and inputs are judged
  with the footprints the plan grants.
- **Installation.** The children's or positions' leases are reserved with the operation and
  installed with it under one write lock (`install_plan`; inside a world stop when a grant covers
  shared storage, whose marks it sets). The ledger records name the children (`Holder::Child`) or
  positions (`Holder::Invocation`).
- **Spans.** A read-only footprint lent to a whole collection is one grant held by the operation's
  pid block (`Grant::span`), returned when the operation ends. A sequential lending reuses one
  record, granted to each invocation as it starts (the record's `Topology` is chained).
- **Handles.** A child's `ChildAuthority` holds its `BorrowLease` and named `AllocationLease`
  handles.
- **Return.** The mandatory return passes `#leaseReturned` (`Scheduler::pass`, which never holds)
  before the holder's outcome is visible.

### The corpus side

A plan is runtime input, never data of a lease's destination (WS-C5):

- **Where plans live.** The kernel makes every `CapturePlan` — its constructors, `,`, `build:`, a
  request's `asCapturePlan` — in the creating process's own region whatever allocation domain is
  selected, as the requests are, with read-only facets (`Array >> asReadOnlyCopy`, a tag-1 copy
  that crosses boundaries with its elements validated). So a builder composes its descendants' plans
  while it allocates under its lease.
- **The refusal.** A container the program allocates under the lease is fresh storage, and a request
  stored into it is refused by the store validation of ADR-018 B.4 step 5 with
  `Violation::PlanUnderLease`, whose text says to assemble the plan outside the lease selection.
- **The kernel's own use.** `parallelSort:` sorts read-only slices in `parallelCollect:` callbacks
  under the sort block as a safe callable and merges them in the invoker. `TestRunner isolated` runs
  each test as the single fork of a `TaskScope` that a `Task` owns, so a test's cancellation reaches
  the runner as data.
- **Examples.** The §33.6 examples of stage 4 and the patterns of §4.22.11 (`TreeBuilder`) and
  §4.23.9 live in `Examples-ProgrammingModel`, with the stage-6 examples 4, 15, 24, 25 and 26 that
  run them inside transactions (WS-C7.1, WS-C7.2).

### Boundary-capture warnings

Admissibility of a capture is decided at boundary setup (§6.8.5, §6.8.7), but the compiler already
holds the capture manifest the runtime will resolve (ADR-013 amendment; A13):

- **Declaration.** The corpus declares its boundary operations with
  `<boundaryBlock: position kind: #independent | #structured>`.
- **The check.** `mt_compiler::boundaries` checks every block literal sent to one of them and warns
  — never rejects, since whether `self` crosses depends on the receiver — about a `var` cell no
  literal plan snapshots and about `self` of an identity class (independent operations always,
  structured ones without an `under:` plan).
- **Reporting.** The boot planner records the warnings in `BootPlan::warnings`: `manytalk build`
  prints them, and `manytalk lint` reports them as `boundary-capture`, a gate of
  `scripts/check.sh`. Live doits take the table from the image's method pragmas
  (`mt_boot::doit_warnings_in_image`, `Compiler warningsFor:`, the workspace).
- **Run-time messages.** The capture engine's refusals carry the refused capture
  (`capture::TemplateError::Boundary(violation, captured)`), so the run-time `BoundaryViolation` and
  `InvalidCapture` name the binding or `self`, its class and the fix.

### The stage-4 harness

A schedule script binds a checkpoint to a role and to the role's *n*-th arrival there
(`checkpoint:for:occurrence:`; ADR-018 I and M; WS-D4):

- The scheduler asks the installed `ScheduleProgress` to count the arrivals of the matching
  processes per name and constrains only the bound one, so the turns of one actor, which share its
  name, and the unnamed invocations of a collection can be ordered one by one.
- `ActorControl >> close` arrives at `#actorClosing` before the closing transition and at
  `#actorClosed` after it, before it answers.
- The stage-4 rows are planned in `conformance/stage4-plan.toml`, and the conformance packages
  `Conformance-Borrowing`, `Conformance-Allocation` and `Conformance-Structured` hold their tests
  (docs/maintain/conformance.md "Stage 4 plan").

### The region and lease inspector

The web tools' Regions view (`<mt-regions>`) has a logical part and a diagnostic one, as the
namespaces of ADR-008 separate them (ADR-018 K; WS-E5):

- **`lifecycle.regions`** is ordinary authority state. The connection's `ToolSession` keeps the
  `OwnedRegion`s its evaluations answered — its task created them and owns them — and describes them
  through the owner-only protocol (`registeredFootprints`, `OwnedRegion >> grants`, §4.16.7's second
  treatment).
- **Shared regions.** The session keeps the `SharedRegion`s its evaluations answer in the same bound
  and describes each with its kind: as its manager through the management capability (`control`,
  `SharedRegion >> grants`), or, for one another process created, as any holder may know it
  (ADR-019 J.9; WS-E6.2). A lease over a shared region is one more lease record in `diag.grants`.
- **`diag.grants`** reads `RuntimeDiagnostics leases`, `scopes` and `ledgerCounts` across the image:
  counts, kinds, states and pids, with the holders' and owners' process names, bounded like
  `diag.actors`. A lease record names the holder. How many leases a process has issued itself is
  `RuntimeDiagnostics leasesIssued` (`Ledger::leases_issued_by`), a count for the asking process, which
  an evaluation that waits at its error tells (D243).
- **Unknown fields.** Both read the runtime's records by position and pass any element they do not
  know on generically (`field<n>`, a value shown by its class name only), and the page renders
  unknown fields as columns, so a record the runtime extends needs no change of the tools.

## Families inside a transaction

`parallelCollect:`, `parallelDo:` and the two reductions are transaction-compatible: inside an
attempt `collectionRun`'s and `reductionRun`'s second functions admit the operation as a **family**
(`mt_interp::families`; [ADR-020](../../maintain/adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md)
B.3–B.5, C.6, D, E, F.1, F.3, H, K.3–K.5; M6a; WS-F4.1). The transactional side — the family's TM,
its view and its grants — is [part 6](transactions.md#closed-children)'s.

### Admission and serial readiness

- **The admission** is the same compound acceptance, but the owner also allocates one `Process`
  object per position, in its attempt's chunks beside the input snapshot, the result Array and the
  minimal failure.
- **Freezing.** The owner freezes its redo buffer and read set into the family (P, R_P) and starts
  the family's read version at its own. The transaction's `TxRoot` is created at its first family.
- **Readiness.** The scope record becomes transactional. With a window of 0 it has **serial
  readiness**: position *i* is ready once *i* − 1 is established (J.1); otherwise readiness is the
  window's ([below](#ahead-of-their-turn-candidates)).

### Members

A driver materialises a ready position with its preallocated `Process`, under a `ChildBoundary`
frame below `SafeCallable >> privateCallback:`, and begins the member's own attempt record: a fresh
label, the transaction's age, the family's read version and its own entry checkpoint.

1. The member reads through the family's view.
2. It completes: its value validated for its recipient, an escaping exception exported in its view,
   or a cancellation.
3. It arrives at `#childCompleted`, hands its record in and waits on `#turn`.

A member that admits an operation is the parent of a nested family.

### The acceptor

The owner's `StructuredJoin` step is the **acceptor**, in logical order. It extends and validates
the frontier's contribution: base reads current, verdicts holding, code epoch unchanged.

- **A valid success** merges into the family's delta and the parent's logs, its chunks relabelled
  into the parent's label and its result stored in the result Array.
- **A failure or a cancellation** is discarded, its reads kept as its witness, and derives the
  operation's cancellation (E.4).
- Either way the owner arrives at `#childEstablished`.
- **An invalid member** re-executes with the same `Process` (`#childInvalidated`).
- **At the end** the family folds into the parent's record and the outcome is delivered as for any
  structured operation.

**Dooms.** A doom (`#familyDoomed`, first writer wins) stops every member: the member that runs
meets it at its doom poll ([below](#the-doom-poll)), and the others meet it when they hand in, wake
or re-execute. The owner then abandons the operation, discarding the contributions allocation-free,
and retries the whole outer attempt.

### Ahead of their turn: candidates

Readiness is the **window's** (ADR-020 J.2–J.5, C.3, D.2, E.3, H.6, K; M6b; WS-F4.2): position *q*
is ready once *q* ≤ frontier + W and its operands are established results (a reduction keeps its
readiness by operands).

- **W** is the session's `--speculation-window` (`World::speculation_window`, default 16, the
  drivers' claim chunk). 0 is serial readiness, and an operation a sequential lending chains keeps
  serial readiness, its members always heads.
- **Claiming.** The ready positions are claimed lowest first, and an establishment that brings
  positions into the window requests drivers for them.

**Candidates.** A member started while a predecessor is unestablished runs as a **candidate**:

- its mode is decided and published in its slot under the slot lock;
- its reads skip the delta and record their datums (WS-T4.2's view;
  [part 6](transactions.md#candidates-and-their-witness));
- its contribution is validated with D.2's item 2 beside the others at its establishment, a
  contradicted one discarded and re-executed as the head.

**Promotion.** After each establishment the owner sets the turn flag of the frontier's running
candidate and wakes it. The candidate validates at its next quantum's poll
(`tm::validate_promotion`) and then:

- continues as the head (`#childPromoted`);
- re-executes as the head; or
- dooms the transaction.

So a candidate spinning on its predecessor's write is restarted at its turn. One whose witness log
passes its bound (F.6) is discarded at once and waits for its turn to re-execute as the head
(`ChildPhase::Restart`), which records no datum.

**Waiting for the turn.** A candidate's nested admission parks on `#turn`, and so does an access
whose verdict a preceding position's grant decides. The access mode's `awaits_turn` turns that
verdict into `AccessFault::Turn` before it reaches the evaluation or the witness; a bytecode parks
under a `ReExecute { Turn }` frame and a primitive under its `Resend` frame, and the access runs
again after the promotion under the authority then applicable (J.3), not at a wake for nothing.

### The doom poll

The same quantum poll is every member's **doom poll** (E.3's note):

- A member checks its transaction's doom once per quantum, at the start of `Interpreter::run_for`,
  so the sends and backward jumps of every loop pay nothing for it.
- A doomed member that accepts a cancellation — the owner's abandonment sets the operation's word —
  abandons at that cancellation point instead of unwinding, so none of its cleanups runs
  (`Interpreter::unwind`).
- A frontier position the derived decision settled before it was claimed is passed, so that a later
  candidate's contribution never waits behind it.

**Refused inside an attempt:** `parallelCollectTransfer:` and the task scopes, naming §11.9.6 and
§10.6. A plan's borrows and allocation leases are transaction-local grants of the transaction, held
by the invocations and returned by the owner at each member's establishment (WS-A10.2;
[part 3](ownership-and-authority.md#transaction-local-grants),
[part 6](transactions.md#transaction-local-grants-in-families)).

### Establishment by the acceptor's role

Under the parallel executor with no script installed, the family's **acceptor's role**
(`TxFamily::acceptor`, one atomic flag) is taken by a compare-and-swap, by the owner for its join
step or by a member for its hand-in, so establishments stay one at a time and in logical order
(ADR-020 D.1, C.2, J.3, K.4 as amended by ADR-021; WS-A11.2).

- **A member's hand-in** marks its position complete in the operation's shared states (no ledger
  lock), takes the role when it is free, and establishes its own contribution at the frontier and
  the complete successes after it (`accept_as_member`).
- **What stays the owner's**, which the member wakes: a success that would touch the parent's record
  or a grant (undo entries, `afterCommit:` blocks, quota charges, temporaries, local grants, layers,
  a report label, a lease its member holds), an invalid contribution, a failure, a cancellation, an
  exhaustion and a doom.
- **Leaving the role.** When the frontier's member has not completed, the holder leaves the role and
  looks at the frontier once more, so a hand-in that found the role taken is never left waiting.
- **The owner** is woken only for what is its own, the last settlement or a frontier to pass, and
  sleeps in its join otherwise. Under the reference executor and under a script it establishes
  everything, so schedules and traces are the same as without the role.

**Waiting members.** A member whose hand-in found the role taken — its contribution one a member may
establish, its pool at least half the window's size, its body short — waits up to 30 µs for its
establishment while it is at most 8 establishments away (`await_establishment`), and then settles
unwoken. One that parks marks its slot parked under the slot's lock, and an establishment wakes only
a parked member.

**Locks:**

- the slots are striped over up to 32 cache-line-padded leaf locks (`mt_process::family::Slots`);
- a member's mode is decided from the frontier under its own slot's lock; under a window of 0 it is
  always the head, since a position is ready there only once its predecessor's success is
  established (WS-K23);
- the hot shared locks — the scope slab's, the chunk table's, the open labels' and the slots' — try
  a few times before they block (`mt_core::sync::lock`): macOS's mutex otherwise convoys under
  fifteen workers.

`family_model.rs` checks the role, the owner's sleep and its wakes at full bound.

### What bounds a family

- **Relabelling.** An establishment relabels the member's chunks into the parent's label by merging
  the member's sorted chunk list into the parent's (`space::merge_sorted_run`), at a cost of the
  member's chunks and the predecessors' chunks opened beside it, never the parent's whole list,
  which grows with every establishment until a collection (ADR-020 Q, A.5; WS-F4.3).
- **The bound** is the operation's supply of drivers and the cost of members waiting for their
  turn; more drivers or a wider window add members that finish early only to spin or park
  (ADR-021's notes of slice A11.4).
- **Shared locks.** An establishment's own TM work is `tm::validate_contribution` and
  `Delta::establish`; the role holder's locks — the chunk table's, the ledger's, the family's slots,
  the scheduler's — are the members' too.
- **Runs of establishments.** Taking each shared lock once per run of establishments instead of once
  per position was built in two forms and kept in neither: the holder catches up with the
  frontier's member, still running, at the end of nearly every tenure (D38; ADR-020's amendment,
  "As built by slice A11.4"; WS-A11.4).

`mt-conformance/benches/family_costs.rs` measures a family; the readings are in ADR-020's Evidence,
ADR-021's notes of slices A11.2 and A11.4, and
`crates/mt-conformance/benches/RESULTS.md`.
