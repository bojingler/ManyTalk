# 6. Transactions

**Modules:** `crates/mt-tx` · `crates/mt-interp/src/transactions.rs` ·
`crates/mt-interp/src/families.rs` · `crates/mt-interp/src/local_grants.rs` ·
`crates/mt-interp/src/non_resumable.rs` ·
`crates/mt-process/src/attempt.rs` · `crates/mt-process/src/family.rs` ·
`crates/mt-authority/src/tm.rs` · `crates/mt-authority/src/orecs.rs` ·
`crates/mt-authority/src/shared.rs` · `crates/mt-authority/src/grants/access_queues.rs` ·
`crates/mt-facilities/src/failure.rs` · `crates/mt-facilities/src/offers.rs` ·
`crates/mt-facilities/src/projection.rs` ·
`crates/mt-facilities/src/shared.rs` · `crates/mt-boot/src/projection.rs` ·
`corpus/Kernel-Transactions` · `corpus/Kernel-Shared` · `corpus/System/RuntimeDiagnostics.class.st`

`Transaction atomic:` runs a block as an attempt of its process. Only storage that two executions
can hold authority over at once needs conflict detection: those shared locations run a TL2-hybrid
protocol of versioned cells, orecs and a global clock, while private writes are made in place
under an undo log and allocations go into per-attempt chunks. A failure crosses the abort boundary
as an exported description, never as a live object, and closed children nest as layers and
families inside the attempt. ADR-006 reserved the hooks;
[ADR-019](../../maintain/adr/ADR-019-m5-transactions-runtime-interfaces.md) governs transactions (its questions
decided by D32 and D33, accepted as built by D34) and
[ADR-020](../../maintain/adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md) closed children (D35,
accepted as built by D36).

## What needs conflict detection

Instrumentation follows authority (Foundation §3.4.1, as revised on 2026-10-19; decision D29):

- **Needs it:** storage that two executions can hold authority over at once — shared regions,
  `var` class variables, live-shared lexical cells.
- **Needs none:** process-owned, actor-owned and borrowed storage, which is single-writer for an
  attempt; and sealed class-side and global bindings (ADR-014), which are immutable.

**Authority that comes back during an attempt** (ADR-019's amendment of slice WS-RA). Another
execution can give an attempt owner-only storage after it began. Three such events are treated: the
return of a borrow, the return of an allocation lease, and the acceptance of a message whose unit
becomes the property of the actor whose turn runs the attempt. The event leaves its clock position
on the storage's subdivision. The attempt's first access afterwards compares it with the read
version and, if it is later, extends the view past it as a shared read does (sample, revalidate,
raise), or retries. The storage enters no read set. Closed children do the same with their own read
version, bulk primitives through `resolve_object_in`, and the failure export through
`Encoder::readable`. A transaction-local grant's return records nothing, since the family's
order places it. The return of a sub-lease of a `SharedStorage` to its exclusive holder leaves its
position in the holder's grant, since the holder's cells carry no version (ADR-018's amendment on
sub-leases of a storage). One case is not covered: a value another execution completes in place while
the attempt holds a reference to its construction storage, a known deviation from §1.3.

**Refusals and grants in the view** (ADR-019's amendment of that name; `mt_authority::grant_versions`)
place what a grant decides about an attempt. The state of the ordinary grants over a `SharedStorage` or
a subdivision is a versioned location like a shared slot, two stripes of the orec table: one for
reads, one for writes. The establishment and the return of a grant are versioned writes of it. An
attempt records it as a read:

- with the write of a cell and with an access to a shared region's object;
- with an allocation into a selected shared region, for the whole region;
- with a plan of `under:` or of a borrow, for its footprints and for the regions that its allocation
  requests grow, admitted or refused;
- with every refusal, which is decided again after its versions were taken and kept only if it stands:
  a child that settles ends its default allocation lease under the read lock that both are under.

So the read set holds what the grants decided about the attempt, and an extension or the commit fails
once that no longer holds: a refusal and the same access made are never one attempt, and no
transaction is established while a borrow suspends what it did. An allocation into an owned region
needs no entry; it extends the view past the region's last return, as an access does. Grants of the
family's own are no events, so a transaction never discards itself.

There is one TM in both executors (ADR-019). Mode-specialised dispatch (`Plain` and `InAttempt`;
[part 3](ownership-and-authority.md#attempt-modes)) decides how a store or a conflict is treated;
there is no `TxPolicy` trait (ADR-019).

## Shared locations

### Versioned cells and the clock

Shared-domain locations are `VersionedCell { value, orec }` with `orec ∈ { Unlocked(v) |
TxLocked(attempt) | Granted(lease) | Lent(v) }` and a global clock (TL2-hybrid):

- **Transactional access.** Reads validate against the entry cut; writes go to a redo buffer keyed
  by identity hash; the commit locks, validates and writes back.
- **Ordinary access** uses the same orec, so partial publication is never observed (§3.4) and
  every shared access is one linearizable event (§3.3).
- **No tick per write.** Ordinary writes release with `Unlocked(max(GVC, old) + 1)` and do not
  advance the global clock, because a per-write clock tick serialises all shared writes
  machine-wide (ADR-006 Evidence). Transactional reads raise the clock lazily when they meet a
  newer version.
- **Grants.** An ordinary exclusive grant over shared storage sets `Granted(lease)`. A holder may
  lend the storage on: the innermost holder alone reaches the cells, and a sub-lease's return sets
  `Granted(outer lease)` again and records its clock position in the outer grant, for an open
  attempt of its holder (ADR-018's amendment on sub-leases of a storage). A
  transaction-local one leaves the orecs `Unlocked` and marks the storage exclusively lent, its
  holder's writes staying in the redo buffer (ADR-020 I.3). External conflicting access waits on
  the lease's return (a cancellation point) and revalidates (§4.16.6).
- **Grants over a part.** A read-only grant over some of the cells makes them `Lent(v)`, which keeps their
  version: whoever only reads treats it as `Unlocked(v)`, and a writer or a commit that comes to it is
  refused. An exclusive one makes them `Granted(lease)`. The storage's `STATE` says that a part is lent, so
  that an access looks at its cell's orec before it asks the tables (`shared::cell_is_lent`; ADR-018's
  amendment on the loans of a part).

### Where each orec lives

Region 0 is under its orecs, for ordinary and transactional accesses alike, so globals and
class-side state are fully transactional (§3.4.1, §4.9.1; ADR-019 D.1, D.2, D.7; WS-T2.2).
`mt_authority::shared`'s `OrecAt` puts the orec where D.1 does:

| Location | Its orec |
|---|---|
| a `SharedStorage` cell | inline |
| a `var` binding's `VALUE` | the binding's own `OREC` slot (`tm::Location::Binding`) |
| every other region-0 location | the session's stripe at `mix(identity hash, unit)` |

- **Stripes.** The other region-0 locations are a slot of a `#globals` instance or of an object the
  boot process allocated, a class-side `var` slot of a class object, and the 64-bit unit of a byte
  or word object. Their stripes are the session's `orecs::StripeTable` in `SharedTables`, sized by
  `--orec-stripes`.
- **Bindings.** Runtime layout version 7 gave every global binding an inline `OREC`
  (`Unlocked(0)`). A binding is an `Array` like other region-0 objects, so the callers that know
  they hold one name it: `pushGlobal` and `storeGlobal` (`mt_authority::read_binding`,
  `write_binding`), and `Smalltalk at:` with the runtime's reads of globals by name
  (`read_binding_trusted`). No other path reaches a binding, so its `VALUE` has one orec.
- **Units.** The barrier's byte and word accessors send a region-0 object's units to the mode
  (`AccessMode::read_shared_unit`, `write_shared_unit`; `Heap::unit_seqcst`,
  `update_unit_seqcst`).
- **Sealed state.** Sealed bindings stay plain loads, while a sealed class-side slot read inside an
  attempt takes a stripe's entry like a `var` one, since telling them apart costs a metaclass walk.
  The kernel image keeps no region-0 byte object after the boot phase.

### Ordinary shared accesses

Every shared location runs one protocol over its orec:

- **read:** the orec, a wait while it is held, the value, the orec again;
- **write:** CAS `Unlocked(v)` to `TxLocked(0)`, store, release `Unlocked(max(GVC, v) + 1)` without
  a tick.

An access locates its object once (`SharedHeap::pointer_body`) and loads the orec, the value and
the orec again from its words. Readers and writers wait for a commit's hold as for an ordinary
writer's, which the reference executor's single worker never meets.

## Private storage and the attempt's chunks

Private writes are made in place with an eager undo log. Frames and cells carry an attempt epoch,
and a store into anything older than the current attempt logs the old value (§17.2). Allocation
uses per-attempt chunks ([part 5](heap-and-collector.md#semispaces-handles-and-the-store-site)).

**The ownership test** (ADR-036 D.3; ADR-019 B.8 and C.2 as amended; WS-J3a). `Attempt::owns`
answers whether the attempt allocated an object; every owned write inside an attempt asks it.

- **Few chunks.** A worker keeps the allocation frames of the four live labels it detached last; a
  label committed or discarded gives its frame up. A label attached again there before a
  collection continues in the chunk it left (`Heap::end_attempt`, the chunk checked under the
  chunk table's lock), so an attempt holds few chunks even under the reference executor, which
  detaches an attempt at every quantum's end.
- **A hint.** The record's check tries the range of its last hit before it halves the ranges,
  which the heap answers in address order (`ChunkRanges::contains`).
- **Compiled code** inlines the common path — the stamp's compare and the hint's range — and calls
  the test out of line otherwise ([part 1](layers.md#inside-a-transactions-attempt)).

**The write set and the owned reads** (ADR-T01 F rows H2 and H14, C.1, C.5;
ADR-019's note of H2 and C.12 as amended). Owned storage still takes no read-set entry and no
validation; an attempt can list what it touched, for a turn's dependency set.
`Transaction writtenObjects` reads the logs the rollback keeps: the undo log's targets, then the
redo buffer's, each once, without runtime-protected objects, `var` bindings or the attempt's own
allocations (`Attempt::written_objects`). After `Transaction recordReads` the attempt records the
distinct objects of owner-only storage its code reads: the barrier tells the mode of each owned
read ([part 3](ownership-and-authority.md#attempt-modes)), and the attempt's mode records the
object out of line unless it is of tag 1 or tag 0 or the attempt's own. A last-object filter and
an index keyed by identity hashes keep each object once, so a moving collection leaves the record
valid, and a record that cannot grow ends the attempt as ADR-020 F.6's witness exhaustion does.
`Transaction readObjects` answers them in the order of their first read. The record is never
validated and never causes a retry; a retry or an abort drops it, and an `atomicNested:` layer's
end keeps its reads. A recording attempt runs interpreted
([part 1](layers.md#inside-a-transactions-attempt)).

## The attempt record and its vocabulary

See: ADR-019 A and its "Implementation notes (M5.0)".

- **`mt-core`:** the attempt ids, runtime layout version 7 with the inline `OREC` of every global
  binding, the `transaction_failure` and `shared_region` layouts, the well-known classes 73–75 and
  three fault operations.
- **`mt-heap`:** `AllocRequest::outside_attempt`.
- **`mt-authority`:** the access modes (`mt_authority::mode`'s `AccessMode` with `Plain`, the
  barrier's slot, byte and word functions generic over it); the `tm` types (`Location`,
  `ReadSet`, `RedoBuffer`, `Conflict`); the session's striped orec table; `AccessFault::Suspended`,
  `Resolution::Shared`, the third cache set `cache_sh` and `Recipient::AbortBoundary`.
- **`mt-process`:** the attempt record (`mt_process::attempt`), `Process.attempt` and
  `reserved_failure`, the `AtomicBoundary` and `AccessWait` frames, and `WaitReason::Access`.
- **`mt-interp`, `mt-facilities`:** `Step::ModeSwitch`, which `run_for` absorbs by re-dispatching
  on the mode (since slice WS-Y2 every mode with a store form, `Mode::Store`, the off twins'
  `Unengaged` and `Plain`'s on twin `PlainLowLatency`'s `Engaged`: ADR-037 F.3; `InAttempt` has
  no on twin, since under ADR-037 H's design, which WS-Y3 builds with the first local
  allocation, an attempt allocates global and its entry freezes its domain);
  `PrimitiveEntry.tx` with ADR-019 H.2's classification and the `fun_in_attempt` slot (beside
  ADR-037 B.2's `escape` column: since WS-Y3b `transactionIsActive` and `attemptsSnapshot`, reads
  of the process's attempt and of the diagnostics' records, are `Safe`; `atomicRun` stays `Freeze`,
  its attempt's entry freezing the domain in any case);
  `TxHooks`, the `transactions` module and `retry_attempt`; `sharedAt` and `sharedAtPut` through
  the mode.
- **`mt-tx`:** `mt_tx::PRIMITIVES` and `mt_tx::install`.
- **The corpus:** the `Kernel-Transactions` package, `AccessSuspended`, `SharedRegion` and
  `awaitAt:`.
- **For TESSERA** (ADR-019 B.3 and O as amended for ADR-T01 F rows H2, H3 and H14): the
  record also keeps its step meters (`StepMeter`: the limited block's activation, its limit, its
  key, its pauses and the least counting limit at or below it), their pauses (`StepPause`) and its
  owned reads (`OwnedReads`), whose keys and objects are its only new oops, traced with it, and one
  value copied out of the heap (`Kept`), which goes to `Process.kept` where a limit ends the attempt.
  `mt_tx::PRIMITIVES` gains eleven process-state rows, all transactional:
  `transactionWrittenObjects`, `transactionStepLimit`, `transactionStepPause`,
  `transactionStepResume`, `transactionStepCharge`, `transactionAllocationLimit`,
  `transactionLimitsRead`, `transactionRecordReads`,
  `transactionReadObjects`, `transactionKeep` and `transactionKept`. No heap or image layout
  changes.

## Inside an attempt

### Reads, writes and the commit

TL2 lives in `mt_authority::tm` (ADR-019 D.2–D.6, B.9; WS-T2.1, WS-T1.2). A `Tx` borrows an
attempt record's age, read version, read set and redo buffer for one access or one commit.
`AttemptAccess` reads and writes `SharedStorage` cells through a `tm::Tx`, and the boundary
commits through `Tx::commit` in its own step.

- **A read** answers the attempt's own write first, records a version within the read version,
  and extends past it in D.3's order: sample the clock with `fetch_max`, revalidate, recheck, only
  then raise the read version. The read set holds each `(orec, version)` once (slice WS-K71): a
  64-way filter answers a re-read with one compare, up to 8 entries recorded into a way another
  entry held are listed beside it (slice WS-K74), and only past them an exact index of entry
  numbers answers a miss, so a family member's bound counts distinct reads, a validation costs
  O(locations), and a small set whose locations collide by chance builds no index. The undo log
  of owned writes keeps each unit once per segment the same way.
- **Region-0 reads** are made in the attempt's view: its own redo first, then a read-set entry of
  the binding or of the stripe's index (no oop, so the collector traces nothing of it), then the
  extension.
- **A write** is buffered, keyed by identity hash and unit; a unit is read first, then buffered
  whole.
- **The shared primitives** are generic over the interpreter's `Mode`, so the mode's access over
  `Process.attempt` is built at the access while the rest of the primitive keeps the record in
  place.

**The commit:**

1. locks with the transaction's age (older wins; the younger gives everything back and waits for the
   end of the hold it met before it retries), each distinct orec once — two locations of one
   stripe are one lock, the commit's sorted scratch of held stripes answering a read-set entry's
   validation;
2. ticks the clock;
3. validates the read set;
4. writes back the values and units;
5. releases every orec at `max(wv, v + 1)`.

The scratch and the table are reached before the commit's allocation-free step
(`Tx::prepare_commit`). A read-only commit takes no lock and no tick. An exclusive grant returns
its cells above the clock. The attempt's own allocations stay owner-only wherever they live (J.7),
and a region-0 exception's `signalContext` is written through the shared write.

**`afterCommit:`** registrations live in the record. At the commit they move onto the boundary
frame's operand stack, where the frame's `Committed` phase runs them one at a time as ordinary code
after the commit point; no native frame waits across them. The `Transcript` defers through it. In a
write-once rule outside a transaction the block runs at once, free of the rule's restriction
([Initialization rules](syntax-sources-image.md#initialization-rules)).

### Trusted accessors

The runtime's trusted accessors bypass the mode as well as the authority, so they follow one rule
(ADR-019 C.11; WS-T1.4):

- **Trusted stores.** Inside an attempt a trusted store writes only an object the attempt
  allocated, or runtime bookkeeping that §16.7.2 keeps out of snapshot data. Bookkeeping says so
  with `rt_set_bookkeeping_slot` (`mt_authority::write_bookkeeping_slot_trusted`) and its reason:
  the symbol table, an older frame's environment and the view of it, with its position, the export's allocations outside the
  chunks (C.6), the process's own name.
- **Stores on the program's behalf** into storage the program could write itself go through the
  mode (`rt_set_owned_slot`, `rt_set_owned_byte`: `write_owned` first): `StoreOuterTemporary`,
  `contextTempAt:put:`, an exception's `signalContext` (so that an abort restores it, §17.4) and
  the string builder's in-place appends.
- **Shared reads** go through the mode in every mode (`rt_shared_slot`,
  `mt_authority::read_shared_slot_trusted`; for a binding's `VALUE` `rt_binding_value` and
  `read_binding_trusted`; the class-side path of `exec`). They include `Smalltalk at:` of a `var`
  binding, the encoder's region-0 fields, reflective reads (`instVarAt:`, `basicAt:`,
  mode-instantiated) and the argument Arrays a primitive spreads. Outside an attempt that is
  `Plain`'s ordinary protocol; inside one, the attempt's view, its own redo first.
- **Bulk reads** behind `resolve_object` (`shallowCopy`, the builder, `arrayAsReadOnlyCopy`, the
  encoder's projections) read shared locations as such (WS-A9.4's audit, J.3;
  [below](#shared-regions-of-ordinary-objects)); the projections read in the attempt's view
  (WS-X1.2).
- **Checks.** Debug builds panic on a trusted store, inside an attempt attached to the worker, into
  an object outside its chunks (`Heap::current_attempt`, `Heap::attempt_of`); both suites, the
  fault-injection build's and the Rust tests run with it silent. Completing construction storage
  older than the attempt — a header rewrite no undo entry restores — is refused inside an attempt.

### What an attempt may not do

Everything an attempt may not do is decided at its send, which is the attempt's mode's own
instantiation, so ordinary execution pays nothing (ADR-019 H, L.1, B.10, N; WS-T1.3):

- `send_in::<InAttempt>` compares the attempt's code epoch before the lookup and refuses a
  `Forbidden` or `Staged` primitive (`PrimitiveEntry::tx`) before its function runs.
- The rows whose answer depends on the receiver refuse in their `fun_in_attempt`: another
  process's name, priority, termination.
- The code epoch is also compared where code metadata is read without a send — `InAttempt`'s
  backward jump, its reads of sealed bindings and class-side slots — and at the commit and at the
  export, each a retry.
- The diagnostics read the records and retry points of the processes in their scheduler slots.
- For TESSERA `collectionRun` and `reductionRun` refuse with `TransactionEffectError`
  before effect while a limit on steps or on allocation is live or the attempt records its owned reads
  (`mt_interp::families`; ADR-019 B.12 and C.12 as amended): a member runs in a process of its
  own, whose steps and allocations the limit does not count and whose reads the record does not see.

### Conflicts and retry

A conflict never re-executes an access (ADR-019 B.6, B.9, D.3–D.5; WS-T1.2). The shared primitives
and `raise_fault` (for the barrier's `AccessFault::Conflict`) call `Interpreter::retry_attempt`,
which drops the frames above the boundary without their cleanups, rolls back, and leaves the
boundary frame in its `Retry` phase outside any attempt. The phase carries the transaction's age
and retry count, the record being gone. The frame's later steps then:

1. arrive at `#atomicRetrying`;
2. deliver a pending cancellation;
3. back off with yields;
4. begin the next attempt.

**A changed class layout** (§28.3; WS-LY3) discards every attempt that was open, before its next
instruction: a moved code epoch alone is met at the next send, and until there code would read its own
buffered writes under numbers that have moved. So each quantum begins with a comparison of the
attempt's code epoch with the layout epoch (`Interpreter::poll_layout`), for a change comes between two quanta; a Level 0
attempt and a chain ask the same. What is left to do is the rollback, and for that the change has given each
entry of the undo log its slot's new number (`UndoEntry::translate`). An entry of a removed variable restores nothing.

**An object that a transfer leaves out.** A transfer leaves out what nobody holds (§4.17.4). An open attempt can have such an
object all the same, out of a weak reference. Then it gets a code epoch that no session ever has (`Attempt::RUN_AGAIN`,
`Process::recall`), and runs again like an attempt whose code has changed. Old contents in its undo log that lead there become `nil`, so
that no rollback brings the object back. For the question who holds something, a process inside an attempt answers by the
state at its entry, with the contents that the attempt has displaced (`mt_heap::Held`; ADR-011's amendment "who else holds an
object of a unit").

A conflict met once the process's cancellation has begun inside the attempt (`Attempt::cancelling`)
ends the attempt as a cancellation instead, which a retry would erase. `RetryWait::Grants`'s wait is
a hook the in-attempt waiting forms install (`RetryWaitHook`).

### The bound on discards

See: §16.8; ADR-019's amendment "A bound on the discards of a transaction"; `mt_authority::precedence`,
`mt_interp::progress`.

ManyTalk may discard an attempt for causes that lie in the runtime: a neighbour in the same 64-bit
unit of a byte object, two locations on one stripe, any change of code, an orec held for a moment, an
access of another process that waits for a storage the transaction lends more than once.
**The published bound** (§16.8.2): when nothing that §16.8.1 lists happens to a transaction, at most 32
of its attempts are discarded; one more for each doubling from 2^16 steps up to the length of its body
with its closed children; one more for each time it waited for another process during a pause, or a
child of its own ended fatally then (in every attempt, if the memory it needs is not there: §16.8.2
presupposes that it is); and one more for each process that ended fatally beside it while it ran
alone, out of memory say, which is at most one for every other worker until the others go on.

1. **From 16 discards on** the transaction has the session's one token. Each cause of a further discard
   is marked, 8 at most. Whoever is about to change something marked waits before any effect
   (`#precedence`), passes when it is issued again, and so waits for one pause at most. An access that
   waits for a storage the transaction has lent goes before its next lending only if it began to
   wait before the transaction's first attempt began, whatever holds it back in between. Everybody
   else goes on.
2. **From 32 on**, or when a cause has no mark or no place, workers run its processes alone. The
   attempt begins when no other run is left. It has all the steps of its pause, however long that
   took; a pause that ends before is no attempt, and the next one is twice as long. A worker in a call
   of the operating system counts as at rest. Its process is set aside when the call returns, before
   its next instruction. A process that ends fatally settles at once.

A pause ends with the transaction, with its steps (2^16, doubled with each further discard), or when a
process of the family waits for anything but the family. Then as many steps must run, everybody's,
before the next pause. A transaction asks for the token at its retry point, in no attempt, and the oldest one
has it next. One that waits there for anything else, a borrow say, keeps nobody from it.

While no pause stands, an ordinary write to shared storage, a commit that writes, a quantum's end and
a park pay one relaxed load and a branch each.

**A step limit** (ADR-T01 F row H3, G item 3; ADR-019 B.12 as amended twice, TESSERA's
decision T47) ends an attempt without a retry. `Transaction stepLimit: aCount during:
aBlock` records a meter — the block's activation and the step count at which the attempt ends —,
live while that activation is; an inner limit only lowers an outer one, and the dispatch clamps the
attempt's steps to the least ([part 1](layers.md#inside-a-transactions-attempt)). At the limit the
attempt ends on ADR-020 F.6's exhaustion path: its frames dropped without their cleanups, rolled
back with its open layers, and the boundary's reserved `TransactionFailure` delivered at the
`atomic:` send with the reason `#stepLimit` (`Reason::StepLimit`) and the tag `#StepLimitExceeded`,
which no handler inside sees; a cancellation already unwinding wins, and one that waits for a
cleanup the limit ends, or whose place a layer's failure took, is delivered after it. A limit is so
the one thing that ends a cleanup that loops inside a transaction. A meter opened with a key
(`stepLimit:key:during:`) is reached by the key's holder alone: `uncounted:key:` pauses it, its
limit moved by the steps the pause took, and `chargeSteps:key:` lowers it, ending the attempt at the
charge when that reaches it. A key anyone can name is refused. A retry's record starts with no
meter. What `privateKeep:key:` has kept outlives the end at a limit, and nothing else of the attempt does:
`privateKeptKey:` answers it once at the `atomic:` send, so that the key's holder ends a transaction with a
result of its own and no code of the program runs on the way.

**A limit on what is allocated** (ADR-019 B.12, "a limit on what a run allocates"), `Transaction
allocationLimit: aByteCount during: aBlock`, ends an attempt in the same way, with the reason `#allocationLimit`
(`Reason::AllocationLimit`) and the tag `#AllocationLimitExceeded`. Its meter counts words on a clock of the attempt's
(`Attempt::words`) and shares everything else with the other kind: the nesting, the key and its pauses, the kept value,
the refusal of families. The heap counts and refuses ([part 5](heap-and-collector.md#semispaces-handles-and-the-store-site)), and the
dispatch takes a refused step for the end of the attempt. Its rollback takes the heap's limit away, so that the
delivery of the failure is no part of the run. When it ends, the attempt may have allocated up to 131,072
words (1 MiB) more than its limit, the rest of the two chunks in hand. A block that has passed its limit never
answers: `allocationLimit:during:` has the limits read again where its block ends, and the exact count decides there.
The process's stacks count as well, by their greatest height, which the dispatch looks at after at most 1,024 steps
(`Attempt::charge_stacks`); the first MiB is free.

## Grants, suspension and waiting

### Suspended or missing authority

The authority tables tell suspended authority from missing authority (ADR-019 I.1; WS-A9.1). The
slow path decides admission as [part 3](ownership-and-authority.md#the-access-barrier) describes,
and classifies a refusal of the grant table:

- `AccessFault::Suspended`, signalled as `AccessSuspended`, when the context's authority (its
  ownership, a lease of its context, a fresh-storage lease it holds) is present and only the live
  grants that exclude it refuse the access;
- `AccessFault::Ownership` otherwise.

Every refusal of a `SharedStorage`'s grants is a suspension, the reference being the authority.

Inside an attempt either refusal is an entry of the read set (["What needs conflict
detection"](#what-needs-conflict-detection)): a program that handles it and tries again after the
return runs its transaction again from the start.

### The waiting forms

The waiting forms queue where the grants live (ADR-019 I.2, I.4; WS-A9.2):

- **Queues.** `mt_authority::AccessQueues`, a generation-checked table of queues, each found by what it
  serves, sits behind the authority tables' lock. A storage with waiting accesses has one queue,
  which keeps the order of each slot: its tickets lie by slot and, for one slot, in the order in
  which the accesses began to wait (§4.14.2). Accesses to different slots do not wait for each
  other. The decision to wait (under the write lock, with the grant check) and a return's wakes
  cannot interleave into a lost wake: `Interpreter::return_lease` finds, for each slot the grant
  covered, whose turn it is under the same lock (`AuthorityTables::turns`) and wakes them after the
  marks are restored. It allocates nothing, so it takes 32 at a time, the further ones under a new
  lock.
- **Room.** The ticket's room, and that of its registration in the pending count, is secured before
  anything is entered; when it is denied the access signals `ResourceExhausted` and nothing has changed.
- **Whose turn it is.** For each slot the first ticket's whose wait has ended
  (`AuthorityTables::next_access_to_wake`): no grant of the kind it waits for, ordinary or
  transaction-local (`AccessTicket::local`), suspends it any more, judged by the grants its own
  process holds. It looks again and is performed, is refused, or waits on for a grant of the other
  kind. The storage's grants nest when it is lent on, so an earlier access may be suspended by the
  very grant whose holder waits behind it; the order binds only accesses that nothing suspends. An
  access whose turn it is has been woken since it last looked, or one to the same slot before it has: by a
  return, by a ticket that left, or by an access that was woken and waits on under a grant accepted
  meanwhile. ADR-019's amendments on the waiting accesses' turn and on a turn for each slot list what can
  end a wait.
- **The objects of a shared region** (§4.14.5). Inside `SharedRegion awaitAccessDuring:` the context of the process holds its structured
  ancestry (`AuthorityContext::awaits`), and the barrier answers an access that an ordinary grant suspends with `AccessFault::Coordinate`, as
  for a transaction-local one ([below](#transaction-local-grants)): `barrier::decide` asks `AuthorityTables::awaited`. So whoever reads or writes a
  slot has it wait already and makes it again from its start, a bytecode under `ReExecute`, a primitive under `Resend`. The wait differs in its
  order. The access takes a ticket for its slot in the queue of its object (`Process::access_ticket`), which names the grant it waits for
  (`AccessTicket::awaits`), and registers in that grant's lease queue (`AuthorityTables::await_grant`). The return wakes everybody registered
  there. Each looks again, and goes on unless an access to the same slot that began to wait earlier can go on as well
  (`lets_another_go_first`). The ticket leaves once the access has its verdict, and passes the turn on.
  An allocation into the region that a grant over all of it excludes waits in the grant's queue alone, in no order
  ([a lent region](ownership-and-authority.md)).
  What the runtime looks at to describe a failure waits for no loan (§4.14.5 "Limits", §19.11.5):
  `local_grants::resolve_at_once` puts the selection aside, so that a loan refuses there as outside an extent.
- **The at-once rule** compares the suspending grants with the waiter's structured ancestry
  (`Ledger::structured_ancestry`: scope memberships climbed to their owners), asked before the
  tables' lock is taken.
- **Frames.** A queued access is a `NativeKind::AccessWait` frame beneath the `Resend` frame of its
  park. Whatever ends the access pops it — the access performed, a failed revalidation, a
  cancellation's unwind, the fatal end (`Process::leave_access_waits` in `Executor::settle`) — and
  its `RuntimeCleanup` hook (`mt_process::AccessExit`, installed by the primitive, allocation-free)
  removes the ticket and wakes the access to the same slot whose turn it is then.
- **Layering.** `mt-process` knows neither the tables nor the scheduler; the hook object does. The
  diagnostics follow an `#access` edge to the grants' holders
  (`AuthorityTables::access_dependency`).

### Waiting inside an attempt

Inside an attempt the waiting forms never queue (ADR-019 I.3; WS-A9.2b):

1. a suspended access retries the attempt with `RetryWait::Grants { storage, slot, op }`;
2. the boundary frame's retry point calls `mt_facilities::shared::retry_wait`, which checks the
   grants and registers the process among the storage's retry waiters
   (`mt_authority::RetryWaiters`, beside the tickets in the same `AccessQueues` entry, with its slot and
   no ticket) under the tables' write lock;
3. the return takes them whole, whatever their slots, under the lock that removes the grant and finds
   whose turn it is among the tickets, and wakes them after the marks are restored.

The decision and the wake cannot interleave into a lost wake, and the return allocates nothing.
The registration lives in the tables rather than on the leases' `waiters`, which a return wakes
later under the ledger's lock; the two locks never nest. The boundary frame's drop hook
(`AccessExit::leave_retry`) removes a registration on every other exit.

**Marks.** The return restores the storage's marks (`AuthorityTables::unmark_cells`) in the
same step, under the tables' lock, that removes the grant. Every access to a cell that is marked is
admitted under that lock, so none sees the grant gone while the marks still record it, which would send
its write down the holder's in-place path, without the orec's version. An access that finds its cell free
already goes on without the lock: the cell has its version, and the event of the return came before.

### Meeting a transaction-local grant

What an execution does when it meets another attempt's transaction-local grant (§4.16.6; ADR-019
F.3, A.5; WS-A9.3; ADR-020 I.5; [part 3](ownership-and-authority.md#transaction-local-grants)):

- **Giving one.** The grant API (`Interpreter::establish_local_grant`: B.3 for one request,
  accepted inside a world stop that flushes every cache in the same round) gives a grant held by
  the attempt (`mt_ledger::Holder::Attempt`), listed in `Attempt::local_grants`; the Rust harness
  uses it, while closed children establish theirs through their plans
  ([below](#transaction-local-grants-in-families)).
- **Classification.** The authority tables classify before they refuse. An access that only the
  transaction-local grants of other attempts refuse is *otherwise authorized* and answers
  `AccessFault::Coordinate(lease)` (`verdict_at`, `shared_verdict`, `GrantRefusal::local`,
  `Lent::Local`); an independent reason — missing authority, an ordinary grant — refuses first.
- **Nothing coordinating is ever signalled.** A bytecode gets `Denied::Wait(lease)`, its `pc` left
  at the instruction, and parks under a `NativeKind::ReExecute` frame in the grant's lease queue
  (`WaitReason::Access`), whose step runs the safepoint and lets the instruction execute again.

**Other waiters:**

- a primitive (through `primitives::fault`), a borrow establishment (`plans::signal_refusal`) and a
  structural operation (`lent_storage_conflict`, `unregister:`) park through their `Resend` frame,
  before any effect;
- a `SharedStorage` access — `at:` and `at:put:` too — queues in the storage's queue as a local
  ticket, with the waiting forms' frame and baton rule;
- another attempt that meets such a grant retries and waits at its retry point
  (`RetryWait::Lease`).

**No lost wake.** Every wait registers under the tables' write lock only while the grant lives, and
the return takes the registrations under the lock that removes it (`take_local_waiters`). The
commit returns an attempt's grants before it locks anything, and every rollback returns them
(`return_local_grants`).

**Fairness.** A storage's local tickets make it pending external (`PENDING_EXTERNAL` in `STATE`,
kept until the last has left or waits on for an ordinary grant, whose holder it must not hold back).
External waiters are counted per footprint
([below](#transaction-local-grants-in-families)). The diagnostics follow such a wait as an
`#access` edge to the granting attempt's process, and the ordinary inspection omits the grants
(§4.16.7). `mt-conformance/tests/tx_grants.rs` and `mt-interp/tests/local_grants.rs` drive it.

## Shared regions of ordinary objects

See: §4.5, §4.14.5; ADR-019 J; WS-A9.4.

- **Creation.** `SharedRegion create` makes an empty region of `Domain::Shared` whose record names
  its manager — the creating process, or the actor its turn runs for — after the fault hook
  `(BeforeCompoundAcceptance, Admission, SharedRegionCreate)` and outside any transaction.
- **Management.** Nobody owns its objects. `AuthorityTables::manages` stands for ownership wherever
  the owned region's control rows ask: registrations, the whole-region footprint, grants and their
  inspection.
- **Allocation.** Any holder allocates into it through `allocateDuring:`
  (`AllocationDomain select:during:`). The selecting execution's allocations take the region's tag
  from allocation on, and so do those of the structured children that it starts meanwhile
  ([default allocation](processes-and-scheduler.md#default-allocation-leases)). Blocks, exceptions and a
  value's construction storage stay in the process's own domain. Existing objects are never converted.

**Access through the barrier:**

- the grant table answers a shared region's tag `Verdict::Shared`, cached in the third set
  `cache_sh` while no grant covers the region, decided per access and never cached while one does;
- the barrier's dispatch probes the third set on a miss (region 0 keeps its constant-tag test
  first) and answers `Admit::Shared`;
- the slot, byte and word accessors route such an access to the mode's `read_shared`/`write_shared`
  (and the unit forms) as they route region 0's: `Plain`'s versioned protocol under the object's
  stripes, an attempt's TL2;
- every store is validated with `Recipient::Shared` before the slot changes (J.4).

**Access outside the barrier.** `resolve_object` answers `Resolution::Shared`. Its callers tell a
shared region's tag by a lock-free filter of those tags, taking the tables' lock only for a tag
the filter may hold. They read and write the region's objects as shared locations — `shallowCopy`
slot by slot through the mode, the string builder's slots and in-place appends,
`arrayAsReadOnlyCopy`, a String argument's bytes, the encoder's fields and projections — or refuse
them: the host primitives' graph reads, `basicResize:`, `transferUnitDefine`.

**Copies** (slice WS-K72; D178). A copy read slot by slot is consistent only inside a transaction,
so `copy` asks `objectIsShared` (`Object >> basicIsShared`, a basic method not to be overridden:
`mt_authority::shares`, region 0's constant tag test, then one atomic load of the shared tags'
filter, which takes the tables' read lock only for a tag it may hold — its bits alias tags modulo
16384, so while a shared region lives an owned object's tag may share a bit and take the lock) and
makes a region-0 or shared region's object's copy inside `Transaction atomic:` (`IdentityObject >>
atomicCopy`): its slots and the array `postCopy` copies are one view, a commit between two of the
reads retries the copy, and inside the caller's transaction the copy is part of it. The copy is the
attempt's allocation and outlives the commit in the caller's allocation domain (§4.12.2). The
caller's own and the read-only objects keep the path without a transaction, one primitive send more
per `copy`; the collections' `postCopy` copies their internal array with `shallowCopy`, an `Array`'s
copy, so the nested copy costs nothing more.

**Deep copies** (slice WS-K75; D180, amending D174 (3); ADR-019's WS-K75 amendment). Reading
suffices: `deepCopy` copies every object of a region it reaches — the caller's, a lent region's,
region 0's, a shared region's — once each, keeping sharing and cycles, into the caller's allocation
domain, and answers as themselves, unread, the values, the read-only objects, the protected runtime
objects (§28.2, `basicIsProtected`) and the instances of the classes that answer false to
`deepCopiesBySnapshot` (the `Kernel-Shared` facilities, `Smalltalk`, `Transcript`,
`DynamicBinding`, `ProcessLocal`). A protected object that is itself asked refuses. The walk is `DeepCopies`, an
`IdentityDictionary` from each original to its copy, and each referent classifies itself in
`IdentityObject >> deepCopyIn:` with the header test `objectIsInRegion` (`Object >>
basicIsInRegion`: an identity object whose tag names a region's subdivision) and `objectIsShared`.
The copy is one moment's state: outside a transaction the walk runs without one while it reads only
what no other execution writes; at the first object of region 0 or of a shared region it is about to
read it abandons the walk (a non-local return; its copies are garbage) and walks again from the
receiver inside one `Transaction atomic:`, a new map per attempt; inside the caller's transaction it
walks in it, and while `allocateDuring:` selects a shared region it walks inside one from the start
(its map, allocated there, may hold no block). A documented limit: `aSharedRegion allocateDuring: [
anOwnedGraph deepCopy ]` raises `BoundaryViolation`, the map and a shallow copy in the shared region
holding the caller's objects. An object the caller may not read fails the walk as its read does
(`OwnershipError`, or `AccessSuspended` while the caller's own object is lent). A class's own
`deepCopyInto:` runs inside that transaction when the graph reaches a shared object, so its effects
are refused there (§16.6). The walk's parts — `walk:`, `afterWalk`, `defersCopyOf:` — are methods an
extension may redefine; the kernel's add nothing. Every deep copy begins with `LocalDeepCopies`, which adds
nothing either and abandons its walk at the first stand-in of a remote object; `RemoteDeepCopies` then walks
again, defers the stand-ins, asks an extension's hooks for whatever is none and runs its `afterWalk` last. `defersCopyOf:` is asked for every slot,
member and dictionary entry a copy holds (the hashed collections and `Bag` ask the map for each
member), and a deferred referent's place is recorded as `{ copy. role. referent. extra }` for
`afterWalk`. For a shared receiver a copy may retry without bound (no serial mode, ADR-019 B.9), an
exception it lets escape arrives reconstructed and not resumable (or as a `TransactionFailure`
without an escape schema), a `Notification` stays inside its transaction, and without transaction
hooks the copy of a region-0 object fails. The `Kernel-Shared` facilities copy as their class
comments say: `SharedDictionary` a `Dictionary` snapshot, the others refuse; `deepCopy` answers each
as itself, but for the protected ones, `SharedRegion` and the storages and their references, which refuse
both with `ProtectedObjectError` (§28.2).

- **Inside an attempt** the region's allocations are tentative, owner-only to the attempt until it
  commits, and a write to another of its objects goes through TL2 (J.7).
- **Lending** (J.6). A registration's retagging and every grant over a shared region —
  `install_borrows`, a plan's `install_requests`, a sequential regrant — are installed inside one
  world stop that flushes every parked process's caches and advances a shared epoch
  (`Interpreter::install_in_round`), the caller flushing its own after it.
- **Late flushes.** A context empties `cache_sh` when its epoch is older, which reaches a process
  whose worker parked through the round inside an allocation's collection request and so flushed
  nothing. No execution keeps a cached shared verdict across the install.
- **Commits.** A borrower's writes stay versioned, and a commit checks that every shared-region
  location it writes is still open to it before it locks (`shared_writes_admitted`).
- **Images.** A save refuses while a shared region is live (J.8: an image keeps region 0 as its
  only shared region).

`SharedRegionTest`, the shared-region legs of the litmus tests (`TransactionLitmusTest`,
`SharedCellLitmusTest`, `shared_cells.rs`) and of `tx_stress.rs`, and the rows F-34.3-224 to
F-34.3-228 and R-3.4.1-01 exercise it.

## Failure export

Failure export (§18–19) intercepts handler search at the abort-boundary frame, unwinds tentatively,
settles children, encodes payloads through the immutable schema descriptor with raw slot reads,
rolls back, establishes the receiving continuation and reconstructs a fresh exception. Every process
reserves a receiving-domain `TransactionFailure` per outstanding boundary, so reporting never needs
allocation. A reservation is armed only when it is delivered.

### Crossing the abort boundary

**Which exceptions cross** (Foundation §18.1). The handler search decides at the
boundary marker by class tests and by what began the search (`SearchBy`): a `Warning` or
`Notification` that `signal` signals, for the first time or again, stays inside, unless that `signal`
is the one by which the abort of an `atomicNested:` block delivers what its handler had forwarded;
anything else crosses through `#atomicAbortIntercepted`, what `pass` or `outer` forwards included.

The export is three pieces (ADR-019 L.3–L.7; WS-X1.1):

- **The boundary engine's** `Recipient::AbortBoundary` arm (`mt_authority::boundary`) first asks
  the chunk table (`Heap::attempt_of`). An identity object of the aborted attempt fails whatever
  its class (`Violation::DiscardedAllocation`); a completed value of it is descended into. Outside
  the chunks the receiving domain's own storage passes as `Recipient::Owner`'s does, without
  marking an escape.
- **The trusted encoder** (`mt_facilities::failure`) runs with a `Placement`: outside the
  attempt's chunks with the runtime tag, never charged to a lease. It copies out every value of the
  attempt it would hold, each distinct one once (`Encoder::carry`, below). A description names the
  encoding process
  as its origin unless `Limits::origin` names another (slice WS-K96: the typed `ResourceExhausted`
  a creator's observation makes for a process that ran out of memory, D199).
- **What was on offer** (§19.12.3; [ADR-041](../../maintain/adr/ADR-041-restart-offers.md) H). An exception that has
  left restarts with a declaration behind comes with a record of them (`mt_process::Failed`). The
  encoder (`mt_facilities::offers`) makes the `OfferDescription` that the failure's description holds as
  `lapsedOffer`: a row for each restart, and the *summary*, a second description of the exception for
  every reader. For it the engine runs in `Mode::Summary`, which admits values, classes, process
  identities and the descriptors that hold only such, but no request and nothing that gives access. A
  field that is not admitted carries the alternative its schema declares and is listed in `withheld`,
  or the summary has no fields. All of it counts in the description's one payload. That is so at an abort
  boundary. At the end of a process or of a scope's body the offer comes described, as the signal has
  made it.
- **`mt_tx::export`** holds the hooks: the entry's reservation, reused per receiving domain; the
  export, which first arms the reservation with the tag and the origin, so that a delivery under
  exhaustion only adds the reason and the packed record, inside a `NoAllocZone`, whatever phase
  failed; the reconstruction, typed through `failure::reconstruct_in` or a fresh
  `TransactionFailure`. A `TransactionFailure` that crosses a further boundary stays what it is: the
  encoder makes the description it carries again for the new recipient (`children::carried_description`),
  and the arming takes the tag and the origin from it.

**Non-resumable records** (`mt_interp::non_resumable`). The non-resumable record keeps two weak
tables, one per `NonResumable` kind, hashed by identity. Every signal asks them, so a question
takes no lock and looks at two or three places on average, however many reconstructions live or
have died since the last collection (ADR-019 L.5): a table is replaced, never rearranged, when half
its places have held an entry, and only a stopped world moves or clears one. A typed reconstruction
at a boundary takes an entry of the boundary kind, while a `TransactionFailure` is of that kind by
its class, so the reservations take none and the delivery under exhaustion allocates nothing.
`exceptionResume` dispatches on the kind (`TransactionBoundaryError` or `ProtectedSemanticsError`)
and, by arity, serves `Exception >> resume:`'s check before `isResumable`. `isResumable` answers
false for such an exception, whatever its class says, by the primitive `exceptionIsResumable`,
which runs before every method of that name (`Interpreter::resolve_method`).

### A handler that leaves a transaction

A handler inside a transaction may choose a restart that was established outside it. A handler may
also enter a transaction, and code inside it may complete or forward the exception the handler
handles. Such an operation abandons every attempt and layer it leaves (§18.5; ADR-019's amendment of
slice NF1, ADR-040 F); only the block's value and a non-local return commit.

- **At the send.** `Interpreter::extract_operand` makes the value or the replacement block fit to
  leave, for all the scopes at once: the hook `TxHooks::extract` (`mt_tx::transfer`) copies a completed
  value that one of them allocated, into the chunks of the scope that goes on or outside the attempt,
  rebuilds a block that one of them made, and refuses any other object of theirs with
  `TransactionBoundaryError`. Nothing has unwound then. It makes the final objects, so nothing is
  allocated after the rollback, where a shortage could no longer be reported at the send.
  `Interpreter::extract_arguments` does so for the arguments of a restart, all in one call, so that
  what they share arrives once, and makes the Array that carries them in the same place.
- **A rebuilt block** (ADR-040 F.2) has its old code. An environment it closes over that lies outside the
  scopes stays, and with it the bindings, as the rollback leaves them, and the home of a `^`. One that
  lies inside is replaced by one with the slots that the capture manifests name, carried as an
  operand is, and `nil` elsewhere, and without a view; it denotes an activation that has ended, so a `^` to it signals
  `CannotReturn`. One plan covers all operands: what two blocks shared they share again.
- **At each boundary**, innermost first and after the scope's cleanups, the frame finds a pending
  transfer that abandons (`Pending::abandons`). A layer is discarded and its reads stay in the read
  set. An attempt compares its code epoch and its read set as a commit does; an invalid one retries,
  which drops the transfer, and a valid one is rolled back. Then the unwind goes on below.
- **`pass` and `outer`** cross as a failure that names the forwarding handler's frame
  (`Pending::Forward`). `NativeKind::Forwarded` below the reconstruction's signal makes its search go
  on below that handler, so handlers it established around the transaction are not asked; so does a
  search that goes on with that signal after a `pass` (`Process::goes_on_with`).
- **Nobody takes the reconstruction.** Its default action runs, outside the outermost transaction, for a
  boundary around stops the search before. Where the action returns, its value comes back to the frame below
  the reconstruction's signal, `NativeKind::Forwarded`, or `Crossed` where no handler has forwarded. The value
  is discarded, and the transaction's expression signals a `TransactionFailure` with the exception as its
  cause (§18.2; `TxHooks::value_lost`).
- **During an exit.** A cleanup that such an unwind runs is one of the scope's abortive exit
  (`Marker::AbortCleanup`), and a completion, a forwarding or the choice of a restart outside takes
  the pending exit's place inside such a cleanup (§18.4).

### Reading what the failing execution sees

The failure export reads what the execution that fails sees (§19.2; ADR-019 L.3; WS-X1.2):

- **Shared reads.** `Encoder::field` and `Encoder::bytes_of` — through which the exception's
  fields, a cause's and every slot, 64-bit unit and table entry a projection describes are read —
  ask `mt_authority::shares`. They read a shared location, region 0's or a shared region's, through
  the process's mode built over `Process.attempt` (`rt_shared_slot`, `rt_shared_bytes`, which
  answer the mode's refusal as the mode gave it), and owner-only storage plainly. An exception
  living in region 0 is thus read through the attempt's mode.
- **What the process may read.** Trusted reads meet no barrier, so the encoder asks for the authority of the
  encoding process first (`Encoder::readable`): for the exception, for every cause, for the list of a
  structured failure's children, and for every object that a projection opens. A cause that may not be read
  ends the chain with `TRUNCATED`, unless a `ScopeFailure` has described its body's failure
  (`children::failure_of_body`); an object is marked unreadable. Of an exception that may no longer be read,
  since a cleanup block has returned the storage it lies in, the class alone is told (§19.11.5), from the
  object's header. `FailureDescription of:` refuses one. A candidate that meets an earlier position's grant
  there gives up and runs again at its turn (ADR-020 J.3, F.6; `WitnessLog::give_up`), since an export cannot
  park.
- **Which view.** The abort boundary exports before the rollback with the attempt's record in
  place, and a `FailureDescription of:` inside an attempt runs in it, so both read in the attempt's
  view: its own redo first, every other read a read-set entry, an extension past `rv` revalidating
  the rest. A settlement exports after B.7 rolled the attempt back, and ordinary execution has no
  record, so both read `Plain`'s committed values.
- **Retry.** A read that cannot be made consistent — a failed extension — marks the export a
  retry (`failure::refused`; a commit's hold is waited for, D.6), and so
  does owner-only storage that came back during the attempt and that no consistent view can take.
  The encoder reads and builds nothing more, `encode` answers `Encoded::Retry` and `mt_tx::export`
  `Export::Retry`, each with the conflict met; the boundary retries for it, and the next attempt's
  export delivers. The conflict decides a closed child's recovery: `Conflict::Doomed`, a stale read
  its parent's view holds, begins the whole transaction again, as a code change does; any other
  runs the child again.
- **References.** A reference read out of a shared location, possibly out of the redo buffer,
  meets the boundary engine's verdicts like any other. One into the aborted attempt's chunks makes
  a `#survivingReference` field a violation, so the delivery is descriptive and is described by a
  projection; one from before the attempt keeps its identity.

`ExportProjectionTest`, `TransactionFailureTest`, `abort_export.rs` (an attempt record installed by
hand: read-set entries, redo first, extension, retry, units) and `transaction_export.rs` (the retry
under both executors and collector stress, an exception object of a shared region) exercise it.

### Declarative descriptions

Beyond the fixed vocabulary of §19.11 (ADR-016), the baseline stays strictly declarative: the
encoder never runs application code.

- **Reference-free values.** A reference-free completed value crosses every boundary without a
  walk, whatever its size. Completion (`mt_heap::SharedHeap::complete_value`) writes the
  reference-free mark from the slots' marks; the boundary engine admits a marked value before
  taking the authority tables' lock and never walks into one; the image loader refuses a mark the
  slots do not support (§2–3 of ADR-016; runtime layout version 3).
- **Export projections.** A class may declare an export projection, which the encoder turns into a
  fresh `ProjectedDescription`: a bounded description with explicit truncation, cycle and
  unreadable marks that never preserves identity or aliasing, so that identity graphs such as parse
  trees and reports can cross as data. One that a closed child's boundary has made lies in the transaction
  around it, and is described again where the failure leaves that too (`Encoder::described_again`), in the order
  and within the limits of a first description of the same graph. A program can fill an object of the class by
  reflection; it is taken for a description only where the encoder could have written the same (`Draft::again`),
  and the names of its fields are read from the projection.
- **Describers.** Application describers are an optional, off-by-default extension outside
  conformance that runs in the failing execution, contained, before the encoder.

**The size of a payload** (§1.4, §19.8; ADR-016's amendment of 2026-12-24). `Encoder::carry`
(`mt_facilities`' module `carry`) is the one way for a value into a description. It adds the value to the
distinct representations that the description holds (`mt_values::Representations`), which counts nodes,
the fields, and bytes, the contents of texts, byte sequences and numbers, once for each distinct
representation and not for each path or each copy: values that are `==` meet a limit alike. A number
counts its bits and is never shortened. What does not fit is refused as a whole, and the description
says so. The limits are `Limits::payload_nodes` and `payload_bytes` for the payload; a projection's
`#nodes` and `#bytes` nest within them. The walk finds a component before its container and uses no
native stack for the nesting, and the copies out of an attempt follow the same order. The set's
references are roots of every collection beside the pins (`Interpreter::exported`). The boundary engine
visits each object once too, and its bound counts only the identity objects it descends into
(`boundary::MAX_OBJECTS`), such as read-only Arrays; a transfer unit has none.

**Projections in the runtime.** `#exportProjection : { #fields : { … }, #limits : { … } }` is
validated completely when the class is established — by the boot plan, or at run time by
`ValueClass named:fields:equalityKey:constraints:exportProjection:` — into a read-only
`ExportProjection` in the class object's sixteenth slot. The kernel collections and streams have
built-in ones (`mt_boot::KERNEL_PROJECTIONS`). The encoder's projection module (`mt-facilities`)
reads with the producer's authority, describes recursively within the projection's limits capped
by the export's, allocates only `Reporting` storage after the fault hook, and falls back to the
minimal failure on exhaustion.

## Closed children

Closed children (§20) are nested attempts sharing the family's entry cut (ADR-020):

- **The acceptor.** A parent-local acceptor loop, in the owner's join, establishes outcomes in
  logical order by validating each child's reads against accepted predecessors. Invalid candidates
  are discarded and re-executed with the same `Process`; failures are encoded before discard;
  derived sibling cancellation is raised only after establishment.
- **The witness** is a member's base reads with their versions, a candidate's datums for the reads
  its view answered, the authority verdicts its evaluation depended on and the code epoch (ADR-020
  D.3; WS-A10.1, WS-T4.2). It is validated against the member's actual entry state at its
  establishment (D35).
- **Invalidation** of an established outcome retries the whole outer attempt.
- **The family view** is the parent's frozen tentative state, the established members' delta, one
  base view, and an `rv` per member under an invariant that the model check
  `mt-conformance/tests/family_model.rs` checks with the protocol's other properties (WS-T4.0).

The members themselves — `parallelCollect:`, `parallelDo:` and the reductions inside a
transaction, and their window — are described with the structured operations in
[part 4](processes-and-scheduler.md#families-inside-a-transaction) (ADR-020 B.3–B.5, C.6, D, E, F.1,
F.3, H, K.3–K.5; WS-F4.1, WS-F4.2).

### The family's vocabulary

See: ADR-020 A (M6.0).

- the attempt record's layers, member link, operation, root and witness log
  (`mt_process::attempt`);
- the family's types (`mt_process::family`: `TxFamily`, `TxRoot`, `FrozenView`, `Delta`, `Slot`,
  `Contribution`);
- the layers' and members' boundary frames and the turn wait (`WaitReason::Turn`, `#turn`);
- `tm`'s layered-redo and view signatures, `Conflict::Doomed`, and the verdicts' deciders
  (`Decided`, `Decider`, `VerdictEntry`);
- `AuthorityContext.family`, the scope record's transactional fields, `#nestedEntry`, the
  `families` module and `--speculation-window`.

**The heap's part** (A.5): a chunk list per label, so that a commit, a discard or a label's ranges
walk the label's own chunks; a relabel into a parent label merges the child's sorted list into the
parent's (WS-F4.3); a relabel stamp; a 128-word first chunk for a nested label; and a debug
assertion that a label is open on one worker at a time.

### Layers: `atomicNested:`

`Transaction atomicNested:` answers `atomic:` outside a transaction. Inside one, it is a layer of
the invoking process's own attempt record (ADR-020 B.2, G, F.5; §20.14; WS-T3.1):

- **A layer** is marks in the record's logs, a fresh label whose chunks lie above the enclosing
  label's on the worker, its entry checkpoint and its own reservation, under a `NestedBoundary`
  frame that the unwinder and the handler search stop at as at the attempt's boundary.
- **Ownership splits in two** inside layers: an object of any label of the record bypasses the
  TM, and only the innermost label's objects skip the undo log, so a layer's store into an older
  object is logged in its log range ([glossary](../../use/glossary.md), *Log range*).
- **Bookkeeping.** The undo filter is cleared at every layer's entry and exit, the layer's shared
  writes shadow the enclosing ones in the redo buffer (`put_layered`), and quota charges coalesce
  above its mark only. A primitive that is refused after it allocated takes its charge back from
  the innermost layer's entry (`QuotaCharges::take_back`), so that no discard credits it again.
- **Merge** relabels the layer's chunks into the enclosing label and folds its redo layer.
- **Discard** replays and truncates its log ranges allocation-free, keeps its reads as its failure
  witness, and reconstructs its failure in the enclosing attempt.
- **A retry or a fatal end** drops open layers with the attempt.

### The family's TM

The TM of closed children is in `mt_authority::tm` (WS-T4.1):

- **Layered redo.** An `atomicNested:` layer's writes shadow the enclosing layers' entries; its
  discard drops its entries, and its merge folds them into the enclosing layer (`fold_above` takes
  that layer's mark beside its own).
- **The frozen view.** The parent's view is frozen into its family with atomic oop words.
- **A member's reads** go through the family view: its own redo, the established members' delta
  for the head, the parent's frozen redo, the parent's chain, the base at its own `rv`. Extensions
  revalidate the family's retained reads before its own (a stale retained read dooms the
  transaction), and a head raises the family's `rv`.
- **Establishment.** The acceptor's family extension and validation; the establishment into the
  delta and the retained reads, deduplicated and bounded (ADR-020 F.6); and the fold, which writes
  the delta in place where the parent owns the object and into its innermost layer elsewhere.

`mt-conformance/tests/tx_families.rs` holds it to WS-T4.0's model on threads and over seeded
interleavings.

### Candidates and their witness

A member run ahead of its turn sees a family-coherent view (ADR-020 C.3, D.2–D.3, J.3, F.6;
§16.7.5–16.7.9; WS-T4.2). Every execution sees one frontier: a head the frontier at its start, D
included; a **candidate** none.

- **The implicit summary.** A candidate runs under the implicit summary of its unestablished
  predecessors, "success, empty delta", so its reads skip D and answer from its own redo, the
  parent's frozen view, the parent's chain or the base.
- **Datums.** Each read that one of the last three answers is recorded in its witness log as a
  datum `(location, word)`: an oop's bits for a pointer-valued location, a unit's contents for a
  byte or word object (`Tx::with_view` takes the member's witness log). A read its own redo answers
  records nothing (§16.7.9), and a re-read takes no second datum.
- **A private `rv`.** Its extensions revalidate its own view only and keep its `rv` private, so a
  candidate's observations are explained by one state S_rv ⊕ P.

**At its establishment** the acceptor compares every datum with D by the exact word
(`tm::witness_holds`, D.2 item 2; §16.7.6's observational agreement). An equal value held as
another object compares unequal, a conservative invalidation; a location D does not hold was
predicted correctly.

**At its turn**, when the frontier reaches a candidate that still runs, it validates
(`tm::validate_promotion`, J.3):

1. the family extension, when its `rv` exceeds the family's;
2. its datums against D, now stable;
3. its base reads.

Valid, it continues as the head and reads D from its next access on; invalid, it re-executes as the
head. The verdicts it recorded as a candidate meet D.2's item 3 at its establishment, which is what
invalidates a candidate that ran on past a preceding position's grant with J.3's parking rule off.
Datums count against the witness's bound with the verdicts; a candidate whose log is full answers
`Conflict::Exhausted` and at its turn re-executes as the head, which keeps no datums.
`tx_families.rs` drives candidates through the view, the datum validation and the promotion, and
`family_model.rs` holds `tm::witness_holds` to the model's.

### Transaction-local grants in families

Transaction-local grants know their family (ADR-020 I.1, I.3, I.5, I.7, D.3; WS-A10.1):

- **The family.** A grant is of class `TransactionLocal(age)`, its transaction's. An attempt's
  start puts its context in that family (`AuthorityContext::enter_transaction`); its commit and
  rollback take it out.
- **Verdicts.** Every verdict path — the barrier's slow path, `shared_verdict`, a plan's
  validation, a structural operation's `Lent` — tells the grant's locality for the executing
  context. The holder and its delegates are admitted, another execution of the same transaction
  meets `OwnershipError`, an external one coordinates and waits. Each answers its decider in D.3's
  order: an independent reason, then external authority, then the family's own grants (the
  position the grant is held for, or the parent).
- **The witness.** A closed child's record records every verdict its evaluation takes: the
  barrier's slow path and a primitive's resolution through the attempt's mode
  (`AccessMode::record_verdict`, which `Plain` inlines away, the cache-hit path untouched),
  `SharedStorage` verdicts, the plan checks of an establishment, a store's boundary check under a
  lease.
- **Shared storage.** A transaction-local exclusive grant over a storage takes the local form
  (`EXCLUSIVE_ACTIVE`, orecs left `Unlocked`, returned without a version change), so its holder
  reads and writes through TL2. One over a part marks its cells `Lent(v)` instead, which TL2 takes for
  `Unlocked(v)`. One lent on from another exclusive grant leaves the marks as they
  are when it returns: they are the outer grant's. Over a shared region's footprint
  `establish_local_grant` advances the shared epoch (I.7).

**Fairness** is a pending count per footprint in the access queues
(`QueueKey::Count(PendingKey)`):

- an ordinary waiter's registration holds back every transaction-local establishment over the
  footprint until its re-executed access has its verdict (the `ReExecute` step runs the
  instruction itself; a re-issued `Resend` primitive releases it after). An access whose grant
  returned between its look and its registration has none: it stays registered and is issued again. A
  storage has one count, in which a queued access is registered with its slot, and it holds back the
  loans that cover that slot alone. Whoever waits for the return of a loan of a part is counted at that
  part's footprint;
- a doomed transaction's registration, made with its age, holds back every younger one's until the
  transaction ends;
- an establishment held back retries and waits for the count (`RetryWait::Pending`), as long as somebody
  in it waits for a slot of the footprint it wanted;
- a sequential regrant asks `pending_regrant` instead, since its transaction keeps its other grants
  while the next member waits: an older transaction's registration dooms its transaction, and an
  ordinary waiter is waited for only if no live transaction-local grant, whoever's it is, keeps it
  waiting. Such a waiter is passed by for this lending and stays registered. The verdict and the
  installation (`install_regrant`), or the verdict and the member's entry among the count's waiters
  (`register_regrant_wait`), are one hold of the tables' write lock; a registered waiter that waits on
  for another grant wakes the count's waiters, so that the member asks again (`take_waiters_behind`).

`tx_grants.rs` drives it under both executors, the harness standing in for the members.

### The members' plans and their grants

The members' plans get their grants (ADR-020 H.2, H.3, H.5, H.7, I.5, I.6, I.8; WS-A10.2).
Inside an attempt
`admit_positions` installs a plan's requests as outside one (`plans::install_requests`, in the
round that advances the shared epoch for a shared region), but as transaction-local grants of the
transaction's age held by the invocations:

- each per-position grant records its position for D.3's decider (`set_grant_position`), and a
  closed child's validation is recorded in its witness (`validate_borrows_recorded`);
- a request that meets a pending count the transaction does not outrank retries the admitting
  attempt, which waits for the count (I.5);
- a member's default allocation lease, created inside its attempt, is marked transaction-local in
  the fresh-storage table (`set_default_class`), so its fresh storage excludes as an explicit
  lease's does, with no lease record.

**Holding and returning.** A member holds its position's leases from its materialisation and again
from each re-execution. Its grants return by the owner at its establishment
(`return_member_grants`), the operation's at its end, an abandoned operation's after every discard
(`return_operation_grants`), each return passing `#leaseReturned` in the owner's name. A sequential
lending's member installs its grant at its start, doomed by an older transaction's pending
registration or waiting out an ordinary waiter's.

**Returns and temporaries inside an attempt.** `leaseReturn` is forbidden: the effect gate refuses
every explicit return, of an ordinary lease, a transaction-local one or a returned one, before the
primitive runs (§4.16.1). `leaseTemporaryFootprints` is transactional, with an attempt function:
temporary footprints over a lease of the transaction are recorded in the attempt
(`Attempt::temporaries`) and die with the execution or layer that made them; over an ordinary lease it
refuses with `TransactionEffectError`.

`RuntimeDiagnostics leases` answers the class `#transactionLocal` and the transaction's age as a
seventh field.

### Failures of closed children

A closed child's failure lands where its receiving domain lives after the child's abort (ADR-020
F.2, F.5, F.6, G.4; §19.9: "after a child abort, they belong to the parent transaction"; WS-X2.1):

- **A layer's.** A layer's reservation is allocated at its entry in the enclosing label's chunks,
  and at its boundary the layer's own label is detached before the export. The description, the
  reconstruction built after the discard and the reservation delivered under exhaustion thus all
  lie in the enclosing attempt: an outer abort refuses them as surviving references, and a retry
  discards them with the rest.
- **A member's.** A member encodes its failure in its view, for the invoker's domain, under a
  report label of its own (opened above its label for the encoding, kept in its record until the
  hand-in, then in its contribution). The establishment of the failure relabels it into the
  parent's label, and an invalidation or abandonment discards it. A member has no reservation of
  its own, its aggregate entry falling back to the minimal record.
- **What the failure contains.** The failures that the child's own structured operation retained are
  among the causes of its description (§19.11.9), at the outer boundary too. They are descriptions in
  the discarded label, so `mt_facilities`' module `children` makes them again beside the new one, all
  within one payload, level by level; what does not fit is marked truncated. The same module judges
  what a process's outcome takes over from its children. Where the failure of a structured operation is a
  cause of the one that leaves, its description keeps the failures below it in the same way, after those of the
  outermost and within the same bounds.
- **Arming.** The reservation is armed only when it is delivered: the export answers the tag and
  the origin in its `Export`, the boundary frame keeps them across a hold, and `deliver_reserved`
  writes them with the reason and the record, so an export that retries leaves the reservation
  unarmed.
- **Exhausted witnesses.** An export's read that cannot join the read set takes F.6's path at every
  boundary.

## The corpus's transactions

The corpus adopts transactions where a kernel structure updates several cells, with no runtime
change (ADR-019 H.3, Q.1; WS-C6.1):

- **`SharedDictionary`** runs each update — the bucket's new chain and the count — as one
  `Transaction atomic:`. It takes its enumerations from one read-only attempt that copies the
  bucket chains (immutable values) into an Array, whose commit takes no lock (D.5), before it runs
  any callback outside.
- **`SharedQueue`** has a one-producer, one-consumer protocol without a transaction, and
  `AtomicSharedQueue`, which `SharedQueue new:` answers, a facade that runs the operations of a side of
  many inside `Transaction atomic:`. The mode is a Symbol in a cell after the two counters, which `on:` reads
  once, so every process builds the matching facade.
- **Waiting.** A many-consumer `next` that finds the queue empty ends its transaction without an effect,
  sleeps until the write counter changes ([events](processes-and-scheduler.md)) and looks again in a new
  one. In a caller's transaction there is no such wait. There it polls inside the attempt: the read set
  records the write counter once (the dedup filter), and the producer's write makes the next
  re-read's extension fail (D.3), which retries the attempt (B.6).
- **Nesting.** `Transaction`'s class comment is the corpus's account of nesting, `atomicNested:`
  and the transaction-compatible collections, and `Collection`'s states §20.12.3's latency
  consequence.

**The programming-model examples** run these paths as application code would (ADR-020 R.1, S;
WS-C7.1, WS-C7.2):

- **16–19** run the failure export on domain classes.
- **4**: a plan lends a slot of the owner's node to each callback, with an allocation lease into
  its region; a failed callback's insertion and node go with its discard while its siblings'
  commit.
- **15** runs `TreeBuilder`'s nested families under default leases and under a one-position
  collection's explicit root lease; a descendant's unhandled failure discards each level's
  contribution on the way out.
- **26** runs §20.13.2's all-at-once disjoint plan, a returned grant and a sequential lending
  inside a transaction.
- **24** runs members ahead of their turn: a long-running first invocation is held halfway while
  the second fails at once.
- **25** runs one batch under two schedules that establish two different sets of failures,
  reported in one position order.

In example 24, a watcher task reads the candidate failure in `RuntimeDiagnostics attempts` —
complete, `#failed`, nothing established — and the failure is established, the third invocation
cancelled and the aggregate delivered only after the first invocation's establishment, where the
same invocations outside a transaction are cancelled at once. Examples 24 and 25 force each order
by a schedule script and skip under a window too small for it (§20.12).

## The provisional-attempts view

The web tools show a transaction in progress only as diagnostics (§4.16.7; ADR-019 N, ADR-020 N,
ADR-008; WS-E6.1, WS-E7.1):

- **The snapshot.** `diag.attempts` reads one snapshot of `RuntimeDiagnostics attempts` and
  answers its records generically, through the readers of `diag.grants`, so fields appended later
  need no change of the tools. No `lifecycle.*` operation shows an attempt.
- **The Processes view** lists them under *Provisional attempts*, marks the processes of
  `diag.processes` that run one, and words a waiting shared-storage access in the wait chains with
  the processes' names, highlighting a cycle through it.
- **Families.** `RuntimeDiagnostics attempts` lists the members of a closed-child family beside
  the transactions: a member that runs, one whose candidate outcome is handed in and waits on
  `#turn` (read from its family's slot), and one that re-executes or abandons. A member names its
  parent's pid, its position, mode, state, candidate outcome and re-executions.
- **Counts.** The record of a family's parent carries the family's entry, counted under the
  family's slot lock and from its atomics; `TxFamily` keeps the invalidations and each position's
  re-executions for it, off every hot path. Every record also counts its process's
  transaction-local grants, by holder, from the ledger's live leases, and its open layers.
- **The tree.** `diag.attempts` answers the records as a tree, which the Processes view draws, a
  candidate outcome marked provisional until established (§20.12.1). Both selectors answer a
  process's `String` name as a copy, so that no snapshot reaches into a discarded attempt's chunks.
- **The session's totals** (ADR-019 N as amended; WS-E11, the System view's group D). Beside the
  live attempts, `RuntimeDiagnostics transactions` (primitive `transactionStats`) answers what ended
  since the session began: the commits, the retries — those that wait for nothing beyond the
  backoff, the conflicts, and those that wait for a grant or a pending state —, and the aborts by a
  crossing exception or the completion of a handler outside, a cancellation (inside the attempt or
  delivered at its retry point) and a
  witness exhaustion. The boundary frame counts them where it ends an outer attempt (`commit_exit`'s
  success, `retry_attempt_for`'s step 3, `abort_crossing`, `abort_transfer`, `abort_cancelled`, `step_retry_point`'s
  delivery, `abort_exhausted`), never per read, store or send, one relaxed increment in the worker's
  own `TxCounters` on a cache line of its own (`TxSessionCounters`, the `World`'s last field and one
  without a niche, so that the fields the step and the send read keep their offsets); the retries
  and the aborts are their parts' sums at the read, so a reading's sums always hold. A family
  member's re-execution or abandonment and a speculative attempt's drop are not transactions' ends;
  the System view shows the totals.

## Broader Level 0's release

Beside `Tx::commit` and `Tx::commit_with`, `Tx::release_level0` publishes one segment of a chain
([part 8](level0.md#resolution-release-and-recovery)) as ordinary writes (ADR-028 D.3, ADR-019 as
amended; WS-L2.1):

1. it locks each orec the segment wrote, with the chain's age;
2. it validates the segment's reads made after the chain's first buffered shared write;
3. it writes back and releases every orec at an ordinary version, without a tick of the commit
   clock (`NoTick`'s rule and ADR-006 hook 1's).

A failed step releases what it locked and answers the conflict, and the segment is recovered. The
release neither allocates nor reaches a safepoint, as a commit does (ADR-019 D.6), and its caller
compares the code epoch in the same step.

## The stage-5 and stage-6 gates

- **Stage 5.** The stage-5 rows are planned in `conformance/stage5-plan.toml` (docs/maintain/conformance.md
  "Stage 5 plan"). The conformance packages `Conformance-Transactions` and
  `Conformance-SharedAccess`, additions to five earlier ones, and the Rust row
  `mt-conformance/tests/tx_rows.rs` hold their tests, every one running (WS-A9.4). The stage-5 gate
  is one command, `scripts/stage5-gate.sh` (WS-D5's round 2).
- **Stage 6.** Every stage-6 row passes under both executors, under `MANYTALK_GC_STRESS` and over
  reference seeds 1..300. The stage-6 gate is one command, `scripts/stage6-gate.sh` (ADR-020 R.6;
  docs/maintain/conformance.md "The stage-6 gate"; WS-D6.2).
- **Opacity.** `FamilyLitmusTest` holds the family's opacity in the image (R.4): a member, head or
  candidate, that read `x` before a commit moved `x` and `y` re-executes at its next read of `y`,
  before it could act on the pair.
