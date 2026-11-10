# ADR-030A: Concurrent marking by ragged handshakes, mark-region reclamation, one coordinator, and the compactor

Status: Proposed (2026-11-10); defaults apply until the owner decides. Written by the owner's
decision D84 ("Let us park ADR-030 and have an alternative approach ADR-030A to compare afterwards")
as a real alternative, independently of ADR-030. Documents only; no code changed. An independent
review follows; then the owner compares the two records.
Date: 2026-11-10.
Spec: §29, §29.1, §1.1–1.3, §1.7.5, §2.1–2.5, §3.2–3.4, §4.1, §4.10, §4.13–4.16, §9, §14.1, §16.3,
§16.7, §17.2, §19, §22–§26 (Level 0), §27.6.8, §28.3–28.5, §34.2, §34.4; Companion §1, §4, §5.
ADR-001, -002, -003, -005, -006, -011, -015, -018, -019, -020, -022, -023, -024, -025, -026, -027,
-028; [the engine plan](../engine-plan.md), sections 3 to 6; roadmap decisions D6, D31, D39, D75,
D82 to D84.

Terms. *Line*: 32 words (256 bytes). *Block*: 1024 lines (256 KiB). *Hole*: a free run of lines.
*Old*: an object present before the last worker's capture of the current cycle. *New*: allocated
after that worker's capture, live for the cycle. *Worker*: a `WorkerSlot` holder running Smalltalk.
*Collector threads*: marking, sweeping and compaction threads, each a `WorkerSlot` of a kind not
counted among the workers.

## Context

The owner's request (2026-11-10, D84), verbatim: "Please try something around: tri-color marking,
Incremental-update marking, Snapshot-at-the-beginning marking (freeze the object graph, then inspect
it), roots protocol, coordinator for allocation and reclamation (e.g. treat newly allocated objects
(nursery) as live for the current cycle) and GC barriers for certain objects. Coordinate sweeping
with the allocator so they cannot disagree about whether storage is available. Before declaring
marking complete, ensure that roots, marking queues, and pending barrier records have all been
accounted for." And, the same day at 12:05: "Please still add: forwarding information and read/load
barriers for the compactor."

The owner's standing words on the collector, which this record takes as binding unless shown not to
hold (D82): "one other goal still is to have a concurrent GC"; "the basic idea is to have a
collector that is working independent and does not need to stop the world. The only stop would occur
if the heap allocator runs out of space (forced collection)"; "The collector does not need to
collect everything in one cycle"; "the concurrent gc does not replace the existing one and we still
have to figure out when it will be engaged. Obviously, it does not make sense on a one core CPU and
may not even below 4 cores"; "we may abstain from still testing the old GC while building the new
one"; "the collector does not need to change anything the world can see (and can have its own data
stuctures) and that garbage is irrelevant (and can thus be recycled)"; "I don't see any reason why
there should be a special treatment for weak references". The owner has not said whether per-worker
waits are compatible with "does not stop the world"; so section D states exactly who waits for whom.

Section titles name the item of this round's design brief they settle. The eleven facts of the code
this design must answer are verified on main e3851161 at their sources (the citations hold). They
are answered as follows; the section is named at each:

| Fact | Where the design answers it |
|---|---|
| 1. References live in Rust memory | D.1, D.2, F.4 |
| 2. Reference stores are everywhere | F.1, F.2 |
| 3. Not every point can poll or allocate | D.4, F.3, I.5 |
| 4. Workers and rounds | D.2, D.3, D.5 |
| 5. `Tag::RUNTIME` allocations | F.2 row 6, I.2 |
| 6. Caches | D.2 class A |
| 7. The chunk table | G.1, L.4 |
| 8. The weak contract | O |
| 9. A store into an object nobody scanned | C.3, D.3, E.3 |
| 10. Reclamation against readers | G.4, H.4, I.7 |
| 11. Code layout | S, V |

## Decision

### A. The design in one page

One level, whole heap, non-moving during marking. A **cycle** marks everything reachable at a
snapshot and reclaims what it did not reach; what dies during a cycle waits for the next one. The
snapshot is taken by **ragged per-worker handshakes**: no world stop, and no worker ever waits for
another worker (D.5). Marking runs on collector threads under a **deletion barrier** with a bounded
insertion half (C). Colours live in the collector's own side tables; the world's words are read,
never written, by marking (B). Reclamation is **mark-region**: a free run of 32-word lines is a
hole, and a TLAB is a hole (G). One component, the **coordinator**, owns one line map and is the
only party that says storage is free (E, G). The **existing stop-the-world collector stays**: it is
the reference executor's collector, the forced collection when the allocator truly runs out of
space, and today's compactor (L). A **concurrent compactor** (I) is designed in full and built last,
only if the evidence asks for it (J); the first build leaves it out without closing a door.

Two things ManyTalk already guarantees do much of the work: running code never sees an address and
every physical access passes through a handful of `mt-heap` accessors, so a barrier there covers
every store site above them, enforced by the compiler (F); and owned storage has one writer at a
time, handed over only at ADR-015's H1 to H8, which decides who may copy what in the compactor
(I.2).

### B. Tri-colour marking (item 1)

**Invariant maintained**: the **weak tri-colour invariant** with grey protection. Every white old
object that some root or black object references is reachable from a grey source by a path of white
objects (Dijkstra's weak form, as Yuasa's deletion barrier and Go's hybrid barrier maintain it).
Grey sources are not only objects: an uncaptured root holder is a grey source too. The invariant is
argued at the barrier sites in H.3 and model-checked in P.

**The colours and where they live** ("can have its own data structures"):

| Colour | Meaning | Where it lives |
|---|---|---|
| White | An old object not yet reached this cycle | Bit clear in the mark bitmap (side table, 1 bit per heap word, reserved beside the space) |
| Grey | Reached, slots not yet scanned | An entry in a marker's stack or the coordinator's queues, or a barrier record in a worker's buffer; and every uncaptured root holder |
| Black | Reached and scanned | Bit set, no pending entry |
| New | Allocated since the allocating worker's capture: live for this cycle, never scanned, never marked | Line state `New` (E.2, G.2) |

The bitmap is one table, per active semispace; marking never writes a header. H0's GC-mark bit and
FORWARDED bit stay what they are for the stop-the-world copier and nobody else. The header layout
and runtime layout version do not change for marking (M).

Bitmap words are set with `fetch_or` by markers (and the barrier's overflow path, F.5). A marker
reads only the parts of H0 that are immutable after allocation (size, overflow length, kind:
`object_id` and `complete_value` write other bits) and H1's tag for the weak policy (O.2), each one
atomic word (ADR-015 forbidden item 5).

### C. Snapshot at the beginning against incremental update (item 2)

**C.1 The two, designed far enough to compare on this codebase.**

*Incremental update* (Dijkstra, the strong invariant): each store shades the new value; a black
object never points to white. Allocation may stay white, so objects that die within the cycle can be
reclaimed in it, and floating garbage is less. But an insertion barrier must then see every path by
which a reference reaches a black holder, and most of ManyTalk's reference traffic never reaches a
heap slot: a reference moves from a stack to a mailbox, a ledger record, a future's payload, a frame
(fact 1). So either every such move is instrumented, including every frame push, or the roots are
rescanned at termination, and a concurrent rescan does not end unless the world stops (CMS's remark,
Go 1.7's stack rescan: general knowledge). Incremental update therefore has a stop at the end by
nature, and the stop grows with the root set §29.1 names as the cost to reduce.

*Snapshot at the beginning* (Yuasa, the deletion barrier): each overwrite of an old reference first
records the old value; marking traces the graph as it stood at the snapshot; new objects are live.
References moving through Rust memory need nothing once the snapshot is taken, because anything
reachable at the snapshot is retained wherever it later travels. Its costs: floating garbage (what
dies after the snapshot waits for the next cycle), and new objects are never reclaimed in their own
cycle.

**C.2 What each costs here**:

| | Incremental update | Snapshot at the beginning |
|---|---|---|
| Reference store | shade the new value | record the old value (one extra load of the slot) |
| Rust-memory moves | instrument every move, or a final rescan | nothing after the snapshot (D) |
| Termination | a stop, or an unbounded rescan | ragged flushes; no stop (H) |
| Same-cycle reclamation of new objects | possible | no |
| Floating garbage | less | everything that dies after the snapshot |


**C.3 Recommendation: snapshot at the beginning, with a bounded insertion half.** Marking is SATB
with a deletion barrier. The snapshot cannot be atomic without a world stop; it is built raggedly,
one worker at a time. While a worker has not captured its own roots, it holds references nothing has
scanned, and a store of one into a new or already-scanned object can hide it (fact 9). So until that
worker's capture, its barrier also shades the **stored** value. After the capture the insertion half
is off for that worker. This is the shape of Go's hybrid barrier (general knowledge), argued here,
not borrowed: it costs one branch in the out-of-line slow path, for the moments between a worker's
arm and its capture, and it makes per-worker captures and new-object colouring sound (proof H.3,
model check P).

**C.4 What the snapshot is, when it is taken and how it is logically frozen.** "Freeze the object
graph, then inspect it": the frozen object is the *old-line map plus the SATB view*:

1. *Armed* (handshake 1, D.3): every worker's barrier is on. From here every overwrite of an old
   reference is recorded, so the graph's old edges can no longer vanish silently: this is what
   freezes the graph. Nothing in the world changed to freeze it, and the world keeps running.
2. *Holders scanned*: the coordinator reads the shared Rust holders once (D.2 class C).
3. *Captured* (handshake 2): each worker greys its own roots, retires its TLAB and from then on
   allocates new (black) objects.
4. *Marking*: only after the last capture does a marker scan a first object. All object scanning
   therefore sees old objects whose initialisation and header are ordered before the marker's first
   read by the capture acknowledgements (ADR-015 H2's pattern).

An object is **retained by this cycle** when it was reachable after the arm handshake from a root or
by a recorded deletion, or is new; what became unreachable after the snapshot is floating garbage
for the next cycle.

### D. The roots protocol (item 3)

**D.1 Principles.** A cycle's root work is one scan per root holder, read-only, performed by the
holder's owner where it has one. The existing `Roots::trace` keeps its meaning for the
stop-the-world collector; concurrent scans use a new required method, `Roots::scan(&self, f: &mut
dyn FnMut(Oop))`, that visits and never writes back (fact 1: today's walks write back, for example
`OutcomeRecord::trace`, and a write-back races a concurrent store). The method has no default, so
the compiler lists every holder that must implement it.

**D.2 Every class of root, and who scans it, when:**

| Class | What | Who scans, and when |
|---|---|---|
| A. Worker-private | `Interpreter` scratch, pinned oops, the selector tables, the worker's parked list, its operation views, its caches | The worker itself, at its capture (handshake 2). Caches are not scanned: the worker **empties its own method and operation caches at its capture**, the same contract as today's `Interpreter::trace` (fact 6) |
| B. Per-process | `Process`: `stack`, `frames`, `alloc_authorities`, `dyn_bindings`, `proc_local`, `handlers`, reserved failures, the attempt record with undo log, read/redo sets, checkpoint, witnesses, deferred results, Level 0 table and shells | The worker running it at its capture (the current process), or, for a parked or runnable process, a collector thread under the slot's mutex, or the worker that picks it, whichever comes first (D.3). Per-process epoch |
| C. Shared Rust holders | Ledger records and their payloads, mailboxes and envelopes, future results, grants' targets and access queues, region controls, the `World` tables, `families` and the frozen witness words, class table, `nil`, image root, the scheduler's outcome records | A collector thread, once, **after every worker is armed and before any worker's capture** (D.3), each holder under its own lock or by atomics. Every **put** into such a holder goes through `Held<Oop>` (F.4) |
| D. Immutable or heap-held | Compiled code and class objects reach marking through the heap | Marking |

Class C's holders (about fifteen kinds) are the one place where the design asks for new typing in
the runtime's data structures: F.4 is the audit list. The compactor (I) adds healing at the same
points.

**D.3 The handshakes: exactly what each worker does, for how long.** A handshake is a phase word the
coordinator publishes (`SeqCst`) and a per-worker acknowledgement (`ATTN_GC`, one more bit in the
existing attention word: the poll at sends and backward jumps is unchanged, one relaxed load). Each
worker does its part at its **next poll** (`Step::Yield` with the bit set is handled in `run_quanta`
beside `ATTN_SAFEPOINT`, or at the top of `run_one`). The coordinator waits; no worker does.

| Handshake | The worker's action at its next poll | Its cost |
|---|---|---|
| Arm | Set `SATB` and `WINDOW` in its flag byte; acknowledge | One store |
| Capture | Retire its TLAB (E.3); scan classes A and its current process B, shading each reference into its barrier buffer (F.5); set the current process's epoch; empty its caches; clear `WINDOW`, set the allocation colour to new; acknowledge | A stack walk plus scratch: an estimate of 1 to 50 µs, to be measured (J) |
| Close (one or more) | Hand its partial buffer to the coordinator (a pointer push); acknowledge | One push |
| Done | Clear `SATB`; acknowledge | One store |

Between handshakes a worker picking a process checks `process.gc_epoch` at `Interpreter::run_for`'s
entry, the one path by which any process's bytecode runs (`mt-interp` `lib.rs:1590`, every
`Scheduler::pick`, driver's inline run, helper's shell): if the epoch is not the current cycle's and
the phase is Capturing or later, the worker captures the process there, at the cost of that
process's stack. This single check closes fact 4: a process that was running when a walk passed and
parked before its worker's poll keeps its old epoch, and the next `run_for` or the coordinator's
final table walk (H.2) captures it. **A process created by a worker after its capture is born with
the current epoch** (its stack holds nothing that is not already protected, because the creator's
own roots are captured); one created before the creator's capture stays uncaptured and is found by
the table walk. New frames need nothing: a frame's references come from a captured stack or a load
of a protected object. Masking (`mask_depth`) governs only cancellation delivery and has no bearing
on these polls.

**D.4 Paths that cannot poll or allocate (fact 3)** never participate: `read_slot`, the boundary
engine, `build_judged`'s verdicts, settlement, rollback inside `NoAllocZone`, and the shared-store
primitives run between two polls of their worker and use only fixed barrier buffers (F.5): no park,
no heap allocation, no Rust allocation (a debug global allocator check enforces this inside
`NoAllocZone`, `mt_core::no_alloc`), and no wait on any other thread. A handshake cannot complete
through such a path and a barrier in it cannot delay one.

**D.5 What waits for what (the owner's open question).**

| Waiter | Waits for | Bound |
|---|---|---|
| The coordinator | Every worker's poll, per handshake | One quantum of the slowest worker, a long primitive's length; workers are not told to hurry, and nothing else waits for the coordinator |
| A worker waking from a managed wait | The collector thread scanning its lent roots, if it woke mid-scan (`HELD_BY_GC`, D.6) | One lent root set: microseconds |
| A worker picking a process a collector thread is scanning | The slot's mutex | One process's stack: microseconds; the worker may instead `try_lock` and pick another |
| A worker granting a hole | The coordinator's grant lock (E.4) | As today's chunk-table lock |
| A weak reader of a white referent during Closing (O.3) | The verdict, at its polls | Only the rare reader of an undecided referent, at most the Closing window; a poll, so it still acknowledges handshakes |

**No worker waits for another worker in any phase.** The forced collection (L.1) remains the one
stop, and it is today's: every worker is parked by it, as now.

**D.6 Idle, held and detached workers.** `IDLE` workers (fact 4) never poll. They lent their roots
at `Heap::idle`, and the coordinator treats an `IDLE` slot's Arm as acknowledged by CAS, and scans
its lent roots for Capture, taking the slot from `IDLE` to a new state `HELD_BY_GC` (never `HELD`,
which a round leader reads as parked and would then trace the same roots: fact 4's interplay), the
leader of a round waiting a moment for that state as for a running worker. On waking from `IDLE`, a
worker reads the coordinator's phase and sets its flag byte accordingly before touching the heap
(the coordinator's publication and the wake's exchange are `SeqCst`, so neither can miss the other).
`DETACHED` slots hold nothing. A round (a forced collection, an authority quiescence, a code
modification, an image save) stops the collector threads like any worker: a collector thread holds a
`WorkerSlot`, polls between small work quanta (a few microseconds of marking, a block of sweeping,
one object copy) and at a poll lends nothing and parks (fact 4's last sentence). A forced collection
then **abandons the cycle** (E.5).

### E. The coordinator for allocation and reclamation (item 4)

**E.1 One component.** `Coordinator` in `mt-heap` (a new module, `coord.rs`) holds the cycle's state
machine, the handshake words, the line map (the only record of whether storage is free, G.1), the
block table, the grant path and the pacing inputs. Collector threads and workers do everything
through it, and no other code changes a line's state.

**E.2 The state machine.**

    Idle → Armed → HoldersScanned → Capturing → Marking → Closing → Settled → Clearing
       → Quiesced → Reclaiming → Idle
    (from any state) → Abandoned → Idle   (a forced collection, E.5)

| State | What is true |
|---|---|
| Idle | No barrier on; allocation white; the coordinator watches the pacing |
| Armed | Every worker has acknowledged Arm; barriers on (D.3); the `WINDOW` half on |
| HoldersScanned | Class C scanned |
| Capturing | Capture published; each worker captures at its next poll; acks tally |
| Marking | Every worker captured; markers run; new objects allocated as `New` |
| Closing | The markers and queues ran dry; Close flushes and the ephemeron fixpoint run until quiescent (H) |
| Settled | Marks final: published at one instant (H.2, O.3) |
| Clearing | Weak settlement, ID-table purge, symbol-table compaction, fates told to holders (O) |
| Quiesced | Done passed: every worker past a poll since Settled, barriers off (G.4) |
| Reclaiming | Blocks are swept (lazily, on claim: G.3); `New` lines become old |

**E.3 What allocation colours, from when to when, and what a TLAB becomes.** The colour is decided
at the **grant**, never per object. A worker's TLAB is a **hole** (a contiguous free run of lines),
or a run of fresh lines at the space's bump frontier when no hole fits, and `Frame { top, end }` is
unchanged: the fast path of `alloc_with` is the same compare and bump it is today, with no
per-object store of any new kind. The slow path, `reserve`/`open_chunk`, becomes
`Coordinator::grant`.

- **Before the worker's capture** (Idle through its Capture acknowledgement): a white grant: the
  lines are marked `Occupied` at the grant, so objects allocated in them are old for this cycle.
- **At the capture**: the TLAB is retired, the lines of its unused tail return to the coordinator as
  free (a frame's top is published as `publish_tlab` does today).
- **After the capture, for the rest of the cycle**: a black grant: the lines become `New`, and
  everything allocated in them is **live for the current cycle**: never scanned, never a barrier's
  business, never reclaimed by this cycle's sweep. This is the owner's "nursery".
- **Not a generation**: `New` is a state of a run of lines, for one cycle. Nothing is promoted,
  nothing is remembered, no write barrier tracks old-to-new references, and nothing bounds a New
  object to a place. At the sweep's claim it simply becomes old.

A hole can be any run of lines; the attempt chunk sizes (32 words, 128, 256, 1 024, a doubling
sequence, `ATTEMPT_CHUNK_WORDS` and its kin) are all whole lines, so a chunk is a hole with a label
(G.1). A large object (over half a block) takes dedicated lines from the bump frontier or a free run
of blocks, exactly as today's dedicated chunk.

**E.4 The grant.** A worker holds one *current block* from the coordinator and takes successive
holes from it with no lock; only when the block runs out does it call into the coordinator for
another (claiming and sweeping it, G.3). Lock traffic is per block (256 KiB), not per hole.

**E.5 A forced collection during a cycle.** The leader of a stop-the-world collection clears every
worker's flags and buffers, marks the cycle abandoned, drops all coordinator work and runs
`collect_world` exactly as today (the world is stopped, the copy reads objects through their
headers, no side table consulted). It installs the to-space as the active space and rebuilds the
line map (`Occupied` up to the survivors' top); a collector thread clears the bitmap. **Nothing in
the copier changes for marking**; for the compactor one branch (I.8).

**E.6 Pacing and trigger.** The coordinator starts a cycle when free space, counted in lines, falls
below `allocation rate × expected cycle time × margin` (rates kept per worker and read by the
coordinator; the first cycle at half the threshold). `capacity_words` keeps today's growth rule.
When a worker cannot be granted a hole at the threshold, the coordinator lets the bump frontier
extend, up to `max_words`, while a cycle runs or can start; only a refused reservation or commit
requests a forced collection. So the only stop is when the allocator runs out of space, as the owner
has it.

### F. GC barriers for certain objects (item 5)

**F.1 One physical layer.** Fact 2 lists about 345 `rt_set_slot` sites and the rest. The barrier
sits below all of them, in the five physical stores of `mt-heap`:

- `Heap::set_slot` (a new inherent method on the worker's handle, which shadows
  `SharedHeap::set_slot`, itself reduced to `pub(crate)`; every `heap.set_slot` in the workspace on
  a `Heap` resolves to it, and any other caller stops compiling),
- `SharedHeap::set_slot_seqcst` and `SharedHeap::compare_exchange_slot` (shared locations: the
  versioned protocol and the shared-cell store, including `tm.rs`'s redo write-back and the shared
  store `shared.rs` and `transactions.rs` make),
- bulk store loops (`objects.rs`) go through `Heap::set_slot`; the fills of `alloc_with` need none
  (a fresh object).

`Oop` slot stores outside these are not expressible in safe code: object words are private
`AtomicU64` of `mt-heap` (the one public view, `PointerBody::slots`, is reduced to read-only loads
plus the orec's compare-and-swap, its only store today, an immediate). So **fact 2 is answered by
construction**: the workspace's own compile catches any store path that bypasses the barrier. Paths
with only `&SharedHeap` (`tm.rs`'s `write_back`, the versioned writes) reach the worker's buffer
through a thread-local pointer (the `mt_core::no_alloc` precedent) because the two seqcst stores are
themselves slow paths; `Heap::set_slot` uses the handle, no thread-local.

**F.2 Which objects need which barrier, and which none:**

| # | Object or store | Barrier | Why, and how enforced |
|---|---|---|---|
| 1 | Any old object, any oop slot, while a cycle runs (the default) | Deletion (`SATB`) | The snapshot's edge is about to vanish; `Heap::set_slot` and the two seqcst stores (F.1) |
| 2 | Any store by a worker that has not captured (the `WINDOW` flag) | Deletion plus insertion (shade the stored value) | C.3: a stack reference not yet scanned |
| 3 | Bytes and words (`set_byte`, `set_word`, `update_unit_seqcst`) | None | They hold no references; separate accessors, by type |
| 4 | A completed value | None (never written) | §1.3; `complete_value` runs once; the access barrier refuses writes (ADR-002) |
| 5 | A store of an immediate over an immediate (a very common case: counters) | The slow path's early exit: the old word is not a reference | Tested in the slow path |
| 6 | `Tag::RUNTIME` objects (`Context`, callables' templates, binding snapshots; fact 5) | Ordinary: rows 1 and 2 | No special treatment; a young `Context` in a `New` line is row 7's filter |
| 7 | A store into a `New` object | Deletion: the old value is `nil` or a post-snapshot value, always protected | The slow path's cheap filter drops the record when the target's line state is `New` (bitmap not touched) |
| 8 | Weak slots and ephemeron slots | As row 1 (the old referent is recorded: conservative, it floats one cycle) | No format test in the barrier; no special treatment (O) |
| 9 | A rollback's restoring stores, a commit's publication, a value completion's fill, an image load | As row 1 | They are heap stores like any other (F.3); value completion writes construction storage in a `New` line |

What ownership (ADR-015) gives, precisely: it does not remove the deletion barrier (a marker reads
every process's storage, and the snapshot's edge is real whoever overwrites it). It gives (a) that
the barrier's read-old-then-store needs no atomicity, since one writer's store races only the
marker's atomic read, and (b) that the compactor can copy without racing a writer (I.2). A shared
location with several writers needs no more: each records the old value it saw before its store; a
value the second overwrites was written after the snapshot by a thread whose stack is protected, so
it is not lost (H.3).

**F.3 Every store path of fact 2, accounted:**

| Path | Barrier from | Notes |
|---|---|---|
| Bytecode store (`rt_set_owned_slot`, `write_slot::<M>`, `StoreTemporary` → `write_temp` → `rt_set_slot` in `Plain`, too) | `Heap::set_slot` | A frame without a `Context` writes its stack and pays nothing |
| Primitives and `structured.rs`, `actors.rs` etc. (`rt_set_slot`, `write_slot_trusted`, bookkeeping) | `Heap::set_slot` | |
| Shared locations (`write_shared_slot`, the versioned protocol, shared cells) | `SharedHeap::set_slot_seqcst` | Old value read before the store in the slow path |
| CAS paths (`compare_exchange_slot`, the state machines in `access_queues.rs`, `shared.rs`) | `compare_exchange_slot` | The barrier records the expected word |
| Rollback (`NoAllocZone`, ADR-019 B.7): restoring undo-log values | `Heap::set_slot` | Fixed buffers: no allocation (F.5) |
| Commit publication, redo write-back | the two seqcst stores | |
| Value completion and fills | `Heap::set_slot` (the fill is into `New` or construction storage) | A completed value is never written again |
| Bulk copies (array copy, `Array` growth) | `Heap::set_slot` per slot | One flag test per slot; the slow path only during a cycle |
| The collector's own stores (weak clears, the symbol table's compaction, and at forced collections the copy) | No barrier: they run after termination or in the world stop | |

**F.4 References in Rust memory: `Held<Oop>`.** The class C holders' reference fields (D.2) become a
newtype `Held` (a `Cell`-free wrapper over one `AtomicU64`, or a field accessed under the holder's
existing lock), whose `put` applies the insertion half: while the putter's `WINDOW` flag is set it
shades the value (only while uncaptured: a captured worker's stack is protected and needs nothing).
Scanning reads the field. Crates below `mt-heap` (`mt-ledger` depends on `mt-core` alone) reach the
putter's flag through the same thread-local (F.1). No other code holds a raw `Oop` in those fields,
which makes this enforceable by the type system: the slice's first step is a compile-breaking
conversion of each holder type. The audit list (about fifteen holder kinds, confirmed by the slice):
`mt-ledger`'s outcome, scope, child, mailbox, endpoint and lease records; `mt-authority`'s grants,
access queues, region controls, family and frozen witness words; `mt-interp`'s `World` tables and
the scheduler's outcome map; `mt-heap`'s class table, `nil` and image root.

**F.5 The barrier's buffers.** Each worker has a fixed array of 1 024 words (8 KiB) and a fixed
small pool of further arrays, all allocated when the worker attaches, none ever by a barrier. A full
buffer is handed in to a lock-free stack in the coordinator and an empty one taken; **no barrier
ever allocates or waits** (fact 3). Should the pool be empty (the collector is far behind; never
under normal pacing), the barrier falls back to **marking the old value directly** (`fetch_or` on
the bitmap) and setting the object's line's `Dirty` byte, a side-table flag telling the marker to
rescan marked objects of that line at Closing (a Rust worklist is not assumed available in
`NoAllocZone`). The overflow path is exercised on purpose by the stress mode (P.3).

**F.6 Candidate barriers priced as compiled code would pay them (evidence row E.3 of J).** The
candidates: (a) flag test, out-of-line slow path (recommended); (b) flag test with inlined old-value
load and filter; (c) a card table (for comparison, no recommendation); (d) no barrier and a STW
window (the control). Each is measured on the release machine's arm64 and the owner's Windows
machine's x86-64 as compiled code pays (E.3: a release-build spike with `black_box` boundaries, on
ADR-002's shape, whose interpreter reading was 2.2 to 2.4 % dispatch-bound and +28 % in a tight
loop). (a) stands by default: **one byte load of the per-worker flag and one conditional branch**,
the store unchanged, the test never on addresses.

### G. Sweeping, coordinated with the allocator (item 6)

**G.1 The one source of truth.** The **line map**: one byte per line of the active space, kept by
the coordinator, with the states `Free`, `Occupied`, `New`, `Live` (`Occupied` with a marked object
in it, written by markers as a relaxed store). Whether storage is available is the map's answer and
no other's; a free run exists exactly when the map shows it free, and the sweeper and the allocator
are not two readers of one table but one protocol (G.3). The chunk table (fact 7) stops being a
record of storage: it records only **labelled** chunks (`Some(attempt)` or `discarded`), keyed by
start in a sorted map, with label lists holding starts rather than table positions; a committed TLAB
has no chunk record at all. `attempt_of` answers from the labelled chunks only (`None` for any
address not in one), which is what its callers ask. Reused storage therefore cannot break an
ascending-starts assumption: nothing assumes one. In `--gc=stw` mode the same table keeps today's
contents.

**G.2 Who may hand out what, and when.**

| State of a line | How it got there | Who may change it |
|---|---|---|
| `Free` | Sweep, or a retired TLAB's tail | The coordinator's grant only |
| `Occupied` | A white grant; or a cycle's end (`New`/`Live` become `Occupied` at the sweep's claim) | The sweep's claim (to `Free` when no mark is on it) |
| `New` | A black grant during a cycle | The claim of the sweep that closes this cycle (to `Occupied`) |
| `Live` | A marker, while marking | The claim |

**G.3 Lazy, by claim.** After Quiesced, each block is `Unswept`. Whoever needs storage claims a
block with one CAS (`Unswept → Claimed`), sweeps it (one pass over its 1 024 line bytes and a clear
of its 4 KiB of bitmap), and then the claimant *owns the holes it found*: an allocating worker takes
them as its next TLABs directly; a collector thread sweeping eagerly (when no allocator is claiming)
publishes them to the coordinator's hole lists. There is no moment when a sweeper has decided a line
is free and an allocator believes otherwise, because the claim that produces a hole is the only way
a hole comes to exist. The next cycle's Armed waits until no block is `Unswept` (the coordinator
claims stragglers itself). Claim-time sweeping costs an allocator one bounded pass per block (J row
E.4); fully eager sweeping by collector threads is the other arm of the keep rule (V): same claim,
different claimant.

**G.4 A worker's current hole, and readers against reclamation (fact 10).** A worker's current TLAB
at the sweep was granted black, so its lines are `New`, and the sweep leaves them (G.2). A reference
in a live root or in a slot of a live object always designates a marked or `New` object (H.4), so no
line a reader can reach is ever `Free`. Reuse of storage happens only after Quiesced: every worker
has passed a poll since Settled, so no in-flight weak read (O.3) holds a reference from before the
verdict, and no marker is reading (markers stopped at Settled). A new object in a reused line owes
nothing to its predecessor: the allocation's header and fill overwrite the stale words before the
reference escapes, and the marker never scans a `New` line.

### H. Termination (item 7)

**H.1 What must be accounted for.** "Before declaring marking complete, ensure that roots, marking
queues, and pending barrier records have all been accounted for":

| Account | What it covers | How it is known |
|---|---|---|
| Roots | Every worker captured; every process with the current epoch; every class C holder scanned | The acks of Capture; the coordinator's walk of the process table (`pids`), each slot's epoch, under its lock; the holder pass |
| Marking queues | Marker stacks, the coordinator's work queues, `Dirty` lines (F.5), the ephemeron index | Markers idle and queues empty, under one marker-count word |
| Pending barrier records | Every worker's partial buffer and the completed-buffer stack | Close's flush: every worker hands in at a poll |

**H.2 The protocol.** The coordinator runs, in Closing (entered when the markers first run dry):

1. Close the weak gate (O.3): publish `Closing`.
2. Loop:
   - Drain markers and queues to empty, all marker threads idle (a marker that finds work wakes
     the others).
   - Walk the process table, capture any process whose epoch is stale.
   - Run the ephemeron fixpoint (O.4). If any of these produced work, repeat.
   - Run a **flush handshake** (Close): every worker hands in its partial buffer and acknowledges.
     Workers in `IDLE`, `HELD_BY_GC` or `DETACHED` have no partial buffer (a worker publishes its
     partial buffer when it goes idle).
   - If every acknowledgement carried nothing and the queues stayed empty and no `Dirty` line was
     set, **exit**.
3. Publish `Settled`. Termination is proved at the first acknowledgement of the last flush round.

**H.3 What it proves.** Protected, for an object X at time t (after Arm): X is `New`, or marked, or
sits in a marker stack, queue or buffer, or is reachable by a chain of current slots or roots from
an uncaptured holder, an unscanned grey object, or a buffered record. Claim: any reference to an old
object held in a captured root, a scanned object or a class C holder refers to a protected object.
It holds at Arm trivially, and each action preserves it:

| Action | Why the claim holds after it |
|---|---|
| A worker (barrier on, any) overwrites a slot holding Y | Y is recorded before the store (deletion barrier, F.5) |
| An uncaptured worker stores X (from its stack) anywhere, or puts X into a class C holder (`Held`) | X is shaded (`WINDOW`, F.4): the case fact 9 names |
| A captured worker stores X | X is on a captured stack, or loaded from a protected path: already protected |
| A worker loads X from a slot or a class C holder | If its source was protected, X is protected by the chain; a later overwrite of the source is recorded |
| A worker takes X from a class C holder | By D.3's order the holders were scanned after every worker's Arm and before any capture: X was there at the scan (greyed), or put since, shaded by `WINDOW` (F.4) or by a captured worker and so protected |
| Allocation by a captured worker | `New`; its slots hold nothing old it could not have had (protected) |
| Allocation before the capture (white) | The object is old and reached as any object is |
| A process parks unscanned, or is created by an uncaptured worker | It stays a grey source (epoch stale) until scanned: H.2's walk |
| Reading a weak slot | Shaded while Marking; gated at Closing (O.3) |

**H.4 Why nothing can arrive after the declaration.** At the first acknowledgement of the last flush
round, every buffer not yet handed in was empty (it was empty at its own acknowledgement and records
only accumulate), the queues and marker stacks were empty, every root was captured: **no grey source
existed at that instant**. By the invariant, no white object was reachable then. From there, a
barrier record can only name a marked or `New` object (nothing else is reachable), so it creates no
work; a weak read cannot produce a white object because the gate was closed before the final round.
Marking is therefore complete, and the marks are final when the coordinator publishes Settled.
Workers' records after that are dropped at Done.

### I. The compactor (item 7a)

**I.1 What it is for, and its place.** Non-moving reclamation leaves live objects scattered, and a
large object or a long run may find no hole; the stop-the-world collector then compacts (L.1). A
concurrent compactor is the design's answer to fragmentation *without a stop*. It is built last,
only if the evidence asks (J row E.6, V), and the first build leaves it out (I.9). **Forwarding** is
side tables; **read/load barriers** are a flag test on every reference load; that no running code
ever observes an old address is argued in I.7.

**I.2 What may be moved (the selection).** After a cycle's Settled, the coordinator selects blocks
for evacuation with live words below a limit (an evidence-set number), enough `Free` lines to
receive them (I.8), and whose live objects are all **movable**:

- **V (immutable)**: completed values and other tag-1 objects (the access barrier's "immutable
  contents"). Any thread may copy them: the from-copy never changes. Equal bytes copied twice are
  the same object.
- **P (owned)**: objects whose H1 tag names a region private to a live process or actor, not lent
  (no borrow or lease over it), not in a chunk of an open attempt. The right to copy P is the
  **owner's alone**, at its own polls and writes (I.6), or the collector's while the owner is
  parked, under its slot's mutex (the same exclusion the capture uses). The source is the hand-over
  rule of ADR-015: a private object has one writer, its owner, at a time, handed over only at H1 to
  H8.
- **Not movable**: everything else: region 0 and shared regions (their words are read and written by
  many workers under the versioned protocol; never selected), tag 0 runtime objects (`Context`,
  templates, snapshots: fact 5; their blocks are simply not selected), lent and leased storage,
  storage of a process with a live Level 0 table or a process inside an attempt, and any object
  whose owner the tables cannot name. A block with an unmovable live object is not selected. A
  process about to lend or to issue a Level 0 attempt first copies its not-yet-copied P objects
  (I.6), so nothing becomes readable by a second thread before it is copied.

The selection consults the authority tables through one more `CollectionHooks` method,
`evacuation_policy(tag)`, as the weak policy does (ADR-023 B.2).

**I.3 Forwarding information.** Where: **side tables, one per selected block, never in the object**
(the from-copy's words are not touched; H0's FORWARDED bit stays the stop-the-world copier's alone).
A table holds, for each live object in the block, in address order: its from-offset, its destination
(block and offset) and a state byte: `NotCopied → Claimed → Copied`. Lookup from a reference is by
line index into the table, then a scan of that line's entries (at most 16 objects in a 32-word
line).

| Question | Answer |
|---|---|
| When built | During planning, by a collector thread, after Settled and before any flag is set (from the mark bitmap and the live objects' headers) |
| Destinations | **Pre-assigned at planning**, into blocks reserved at the same moment (state `Destination`): the destination's H0 and H1 are written then, bodies not yet |
| When published | One release store of the table set and the `cset` bitmap (one bit per block), read by the barrier's slow path, before the flip (I.4) |
| Immutable after publication | Everything but the state bytes |
| When discarded | After the marking of the **next** cycle has healed every remaining reference (I.8) |
| Memory | About 9 bytes per moved object (8 for the mapping, 1 for state) plus one bitmap bit per block; for a selection of blocks 20 % live, about 4 % of the selected blocks, for one cycle |

**I.4 The flip: ragged, per worker and per process, in two steps.** Each worker first sets its
`RELOC` flag at its next poll or `run_for` entry and acknowledges (*H-Prepare*): from then on its
physical accessors understand a reference into a destination (I.5's translation), though none exist
yet. Only after every worker has acknowledged does the coordinator publish `Relocating`. Each worker
then, at its next poll or `run_for` entry, heals its own class A roots and its current process,
rewriting every reference into a selected block to its canonical form (the destination);
`Process.reloc_epoch` works exactly as `gc_epoch` does (D.3): a process is healed before its next
`run_for`, by the worker that picks it or by a collector thread while it is parked, and a worker's
loads canonicalise from its own heal on. So **a process's running code uses one address per object
from its heal on**. Before its heal a process uses only from-addresses and writes only from-copies;
the copy right (I.2) does not let anyone copy its objects until it is healed or parked. A canonical
reference reaches a worker not yet healed only for a V object stored by a healed worker; H-Prepare
has made such a worker able to read it (the from-copy until `Copied`).

**I.5 The read/load barrier.**

| Load | Barrier |
|---|---|
| A reference loaded from a heap slot (`Heap::slot`, `read_slot::<M>`'s physical load, `rt_slot`, every reference load in compiled code) | Flag test (`RELOC`); on a set flag, the cset test (one bit); on a hit, the canonical address from the table, and the slot is **healed** (CAS from stale to canonical; failure is harmless) |
| The stack, frames, a process's Rust state | None: healed once, at the process's heal (I.4) |
| Worker-private Rust roots | None: healed at the worker's heal |
| `Held<Oop>` reads (shared Rust holders, F.4) | The same check as a heap load |
| Shared locations (`pointer_body`, the versioned protocol) | None needed: region-0 and shared objects are never selected, and a `debug_assert` holds it |
| Bytes and words | None; a value object's bytes are immutable |

Only during a relocation is the flag set; only for references into selected blocks is the slow path
taken. The check is the same shape as the store barrier's, one byte load and one conditional branch
(`ldrb` + `tbnz`), and the two flag bits share one byte. Priced on the spike as compiled code pays
it (E.3): reference loads are the most frequent heap operation, so it can cost more than the store
barrier. Its keep rule is the same (V). **The load barrier's slow path only translates**: it never
copies, never allocates, never polls, never waits: so `read_slot`, the boundary engine, settlement
and rollback inside `NoAllocZone` can carry it (fact 3). The physical access that follows, when `R'`
is in a selected destination and not yet `Copied`, reads through the from-copy (a translation in
`locate`, active only while `RELOC` is set): while an object is not `Copied`, the from-copy is its
authoritative copy.

**I.6 Copying, and the races.** Copying happens in three places: a collector thread, during the
relocation, with the owner's right (parked owners under the slot mutex, V objects any time, owners
already healed); an owner at its polls, a small budget per poll; and on the owner's **write**.

| Race | Resolution |
|---|---|
| A writer (a healed owner) and an uncopied object | The physical store sees `NotCopied`: claims by CAS on the state byte (`→ Claimed`), copies the from-body into the destination, sets `Copied` (release), then writes the to-body |
| A mutator and the compactor both copying | The claim CAS picks one. A writer that loses waits (spins; bounded by one object's copy; the other copier is running, not blocked) and then writes the to-body. A compactor that loses moves on |
| A reader and a copier | The reader reads the from-body until it sees `Copied` (acquire), then the to-body. Both are valid, the from-body remains intact |
| A writer holding a stale address | Impossible in a worker's run: stale addresses exist only before its own heal, and copy rights exclude copying until then (I.2); the worker's stores before its heal hit the from-body, which is what will be copied |
| Two copiers of V | Claim by CAS; identical bytes |
| Trusted runtime stores | Trusted stores go through the same physical writers (F.1): the claim runs for them too |
| Copy of an object at the start of a lend or Level 0 issue | I.2's rule: the owner copies first; settled before the second thread exists |

The copy is word by word with `Relaxed` atomics into storage no other thread reaches until `Copied`
is released; a `Claimed` by another thread is treated as `NotCopied` by a reader (from-body).
Evacuation never races marking: it runs between cycles (I.8).

**I.7 No running code ever observes an old address.**

- **Addresses are unobservable by design.** No primitive answers an address; `identityHash` is H1,
  independent of it (ADR-001); an ID comes from the side table; references are virtual (ADR-006 hook
  10).
- **Canonical forms.** From a process's heal on, every reference it holds is canonical: its roots
  were healed once; a load through the barrier is canonical; a store writes a canonical value; a
  `Held::get` is canonical; a new object contains only what was stored. A process not yet healed
  uses only from-addresses, and such a process cannot exist on a flipped worker (I.4), so it does
  not mix the two for any object it can write (I.2).
- **`==`** compares words (`special_fast_path`), and both operands are canonical: they came from a
  healed process's roots or its loads. For values `identityEqual` compares representations (§1.1,
  `primitives/objects.rs:30-41`), so stale or canonical makes no difference. An unhealed process
  sees no to-address for an object it can write (only V objects may be copied while their owner is
  unhealed).
- **Identity hash**: H1 is copied with the header, and written once at the planning (I.3); never
  address-derived (§2.2). **The ID table**: keyed by canonical address: the planning re-keys the
  entries of the selected objects under the table's lock (`IdTable` entries are few and hash-keyed).
  `object_id` and `peek_id` canonicalise their argument first; HAS_ID is written to both copies
  while the object is selected and not `Copied`.
- **The access barrier's checks**: H1 tag and H0 are at the canonical address from the planning on,
  with the value they have at the from-address (the tag is the same); `set_tag` (only under a
  quiescence round) writes both copies while the object is selected. Lock words and orecs live in
  shared objects (never moved) or side tables.
- **Rust locals across polls (fact 3).** A process's references change form only at its heal, and a
  heal happens only at a poll or at `run_for`'s entry. No poll runs inside `read_slot`, a boundary
  walk, a verdict, a settlement or a rollback, and no oop lives in a Rust local across a poll in
  code that has not listed it among `roots` (ADR-003's discipline, unchanged: allocation sites and
  polls are GC points). Between two polls every reference a Rust local holds stays valid: both the
  to-copy and the from-copy are live, and storage is retired only after a full handshake and a cycle
  (I.8).
- **A retained alias** on a stack not yet healed is either healed on load or can dereference only a
  V object or its own objects.

**I.8 To-space, marking and sweeping composed.** **Destination storage is reserved before
publication**: the plan is made only if enough `Free` lines exist for its whole live volume, and the
destination's commit (Windows) is done then. Copying therefore cannot fail: there is no
out-of-to-space evacuation path, and no mutator ever has to allocate to copy. If the plan cannot be
made it is smaller or absent.

Relocation runs between cycles, never during marking: selection at Settled, flip and copy after
Reclaiming's start, the next cycle's Armed waiting for `pending_copies = 0`. The next cycle's
marking is the update-references pass: a marker canonicalises each reference it reads and heals the
slot it read it from by CAS (a shared location under its stripe's lock, I.11 item 2). So the
from-blocks stay in state `Forwarding` (no line of them `Free`) until that next cycle has Terminated
and every root and live slot is canonical; then `RELOC` is cleared by handshake and the coordinator
discards the tables and publishes the from-blocks as free (the one source of truth is the same map:
`Destination` lines turn `Occupied`, `Forwarding` blocks turn `Free` in one coordinator step). A
forced collection during any of this abandons the plan: the copier's `fwd` canonicalises through the
table and reads the current body, one branch while tables are live, and all tables die with the
flip.

**I.9 Can compaction be left out and added later? Yes.** The first build has no load barrier at all;
the coordinator's state machine has no relocation states. Everything else (side tables, per-process
epochs, the physical-store layer) is what the compactor reuses. A later build adds the flag test on
reference loads in `Heap::slot` and compiled code; so the contract (T) requires, from the first JIT
build, that every reference load and store go through one code-generation helper. Loads pay nothing
until a build has the compactor.

**I.10 What remains of the forced collection's role.** It stays the only stop, and it stays with
these uses: (a) the allocator truly out of space (the owner's words): the reservation, or a commit
refused, or no hole and no room at the frontier; (b) the reference executor's collector, always (Q);
(c) a compaction of last resort, when fragmentation defeats the concurrent compactor or it is not
built (the first build); (d) image save (L.4); (e) the tag census's reissue (O.5). Its cost is what
it is today.

**I.11 Treating the load barrier's cost.** The owner, 2026-11-10 12:34: "To mitigate the load
barrier cost, consider making the fast path extremely small, making barriers 'self-healing', let the
compiler eliminate redundant barriers, specialising barriers by collection state and moving work
away from reads—or avoid relocation." Each in turn. (Other collectors' experience is a reason to
measure here, not a number this record relies on: E.3 prices what follows.)

1. **The smallest fast path this word format allows.** A reference is `base + 8 · index` with tag
   `000`; the word carries no colour and `==` compares words, so a colour in spare high bits would
   have to be masked at every compare and every `Oop` key (refused: ZGC-style colours buy nothing
   here). Three forms:

| Form | What is tested | arm64 | x86-64 | Verdict |
|---|---|---|---|---|
| **Flag** | The worker's flag byte, `RELOC` bit, off the worker register | `ldrb` + `tbnz`: 2 instructions | `test byte [worker+off], 2` + `jne`: 2 instructions | Recommended: the loaded value need not be touched; one load and one not-taken branch while no relocation runs |
| Value bit | The loaded word's space bit (destination in the other semispace) with its tag bits | mask materialised, `tst`, `b.eq`: 3 (the mask is not one logical immediate) | `mov`, `test`, `jne`: 3 (the mask does not fit imm32) | Not smaller; needs a phase-dependent sense and tag handling |
| Zero | Protect the selected pages; a stale access traps | 0 | 0 | Refused: a fault handler inside the accessors (ADR-007's `unsafe` rule), three platforms' fault models, traps on paths that cannot poll |

2. **Self-healing, by whom.** On a hit, a load canonicalises; whether it then writes the canonical
   word back depends on what the loader may do to that slot:

| Slot | Healed by the load? | Why |
|---|---|---|
| A slot read under `Admit::Owned` by a process that may write it | Yes: CAS stale to canonical (`Relaxed`; failure harmless) in the slow path of `read_slot`, which has the tag and the authority context at hand | Its own storage; not a reader-side write |
| A read-only borrow's, a completed value's or an immutable object's slot; a trusted `rt_slot` read | No | ADR-015 forbidden item 1: no reader-side writes; the next cycle's marker heals it |
| A shared location (region 0, a shared region) | No | The word is versioned and witnesses validate "by the exact word" (`witness_holds`, ADR-020 D.2): the marker heals it under its stripe's lock with the version unchanged, and while `RELOC` is set `witness_holds` canonicalises both words |

Memory model: a heal is one atomic compare-and-swap of a word whose two values denote one object;
nobody learns anything from it. Not healing a slot only repeats the slow path on later loads of it,
during a relocation; every stale form is gone before the from-blocks are freed (I.8).

3. **What a compiler could eliminate (stream J's; the contract must allow it).** The rule the
   contract states: *a worker's `RELOC` and `SATB` flags change only at its own polls or `run_for`
   entry.* So compiled code may: test a flag once per poll-free region and fall into a barrier-free
   variant of the region; omit the load barrier on a slot already loaded in the region; omit it for
   a reference into storage it can prove unselected (a fresh allocation, a literal, a class); omit
   the store barrier on a fresh object of the region. It must canonicalise before first use after a
   poll, and it may omit a barrier only on verified analysis (§4.10's rule for the access check,
   here for GC checks). Nothing in this record depends on such elimination.

4. **Specialisation by collection state.** `step::<M>` is monomorphised over five modes (`Plain`,
   `Level0`, `Speculative`, `Level0Chain`, attempts); a relocating variant would double what carries
   the check (ten loops, or six if only `Plain` is specialised), and a worker can select its loop at
   its poll, because state only changes there. Cost: the binary size of the doubled step loops and
   fact 11's layout noise; gain: no flag test at all in the off state. Default: **no
   specialisation**; it is adopted only if E.3's interpreter row misses S's limit and the doubled
   code passes V's rules. Twin bodies for compiled code are stream J's, allowed by (3).

5. **Moving work away from reads.** Already done, and it is the shape the owner cites: the load
   barrier handles **relocation only** (translate, and heal under (2)). Marking is entirely the
   store barrier's (SATB, F.1); there is no remembered set because there is no generation; a load
   barrier does nothing for marking, not even during a cycle (weak reads are a format-specific path,
   O.3); and even the copying is on stores, polls and collector threads (I.6), never on loads.

6. **Avoiding relocation altogether, as a real option.**

| | A. No relocation (the first build) | B. The compactor (I) |
|---|---|---|
| Load barrier, per reference load | None, ever, in the interpreter or compiled code | One flag test always, priced by E.3 |
| Fragmentation | Line-granular reuse; large objects need frontier space | Bounded by selected blocks being evacuated |
| Stops | None but the forced collection, today's pause, when fragmentation or exhaustion forces it | None but the forced collection, when space truly runs out |
| Build and audit | Nothing beyond the mark-sweep core | One more L; the copy-right rule is the audit's largest item |
| What a JIT compiles | Plain loads through one helper | That helper with the barrier |
| Right when | E.6's rows are below their limits: fragmentation rarely forces a collection | E.6 asks for it and E.3's price holds |

**Recommendation: A for the first build, and it stays the outcome unless E.6's rule (J) calls for
B;** B then costs one flag test per load (E.3, S). Either way everything else in this record holds.

### J. Evidence first, with a stop rule (item 8)

Evidence here is real time on real code (ADR-029's lesson): no modelled clock, thresholds fixed
before the numbers, each labelled measured, argued or judged.

| Row | What is measured | How | Independent of this design? |
|---|---|---|---|
| E.1 | The collection share of wall time and pause distribution against live heap and root set, on realistic heaps: the compiler's parallel fixpoint, the parallel callbacks at 8 and 15 workers, a long-running service-shaped workload, at live heaps from 50 MB to 1 GB | Instrumented release build; `RuntimeDiagnostics collections`; three runs | Yes: any design wants this |
| E.2 | Allocation and death rates per workload: words per second, the fraction of allocated words dead at the next collection, by age | Periodic forced collections, a survival census; real workloads | Yes |
| E.3 | The barriers' cost as compiled code pays it: the store barrier (flag off; on with no records; on with records), the load barrier's forms of I.11 (flag, value bit; off and on), and the interpreter's guard rows, on arm64 and x86-64, in tight loops and dispatch-bound shape | `spikes/gc-barrier/`, release, `black_box`; the ADR-002 spike's shape | Yes: any barrier design reads this |
| E.4 | Concurrent mark and sweep rate on real heaps, mutators idle and running | A prototype marker over a saved heap and over a running one | Partly: other designs may reuse the workloads |
| E.5 | The crossover in cores: workers × marker threads, 1 to the machine's count, against stop-the-world, per workload | The R1 prototype | Partly |
| E.6 | Fragmentation in real runs: hole-fit failures, forced collections caused by fragmentation per hour, blocks by live ratio | The R1 prototype, long workloads | Partly |

**Stop rule (thresholds proposed; argued or judged, for the owner to set):**

| After | Rule |
|---|---|
| E.1 | **Stop** if the collection share of wall time is below 3 % at every worker count on all three families (with the JIT's expected tripling of mutator speed, a labelled assumption, the share would still be under 10 %). **Narrow** (a smaller build, or the evidence rows alone) between 3 % and 8 %. **Go** if at least 8 % at 8 workers or more in two of three families. Judged |
| E.3 | The flag-test barrier must read at most 1 % on the dispatch-bound row and 5 % on the tight-loop row of the compiled spike, on each platform; otherwise variant (b) of F.6, or **stop**. Argued from ADR-002's reading |
| R1 prototype | At equal or better wall time than stop-the-world at some worker count K ≤ the machine's cores, with no row worse by more than 5 %; otherwise **stop** or engage only above K. Judged |
| E.6 | Build the compactor only if forced collections caused by fragmentation would occur more than once per hour of a realistic run, or hole-fit failures exceed 5 % in a long run; otherwise the compactor stays designed and unbuilt. Judged |

The owner keeps the go/no-go: §29 does not ask for this (engine plan section 5).

### K. The honest expectation (item 9, in words the README can carry)

*What it buys*: a collection no longer stops the program, except when the heap truly runs out. The
time spent collecting moves to other cores: on a machine with cores to spare, parallel programs stop
paying the serial fraction §29.1 names, and pause length no longer grows with the live heap or the
root set. *What it costs*: a little throughput where it is engaged (a flag test per reference store,
more while a cycle runs), headroom (one cycle's allocation floats, plus about 2 % for side tables),
a core or more for marking, and young garbage waits for the next cycle instead of dying cheaply as
in today's copying collector. It may not pay at all without spare cores; the engagement rule (R)
exists for that. Without the compactor a long-running heap can fragment until a forced collection
compacts it, which still costs today's pause.

### L. The heap's shape (item 10)

**L.1 Moving or not.** Non-moving during marking ("does not need to change anything the world can
see"); moving only at a forced collection, as today, or under the compactor's argument (I.7). The
price is fragmentation.

**L.2 The space.** The two semispaces stay as reservations (virtual); only the active one holds
objects; the other is a to-space for the forced collection only. Side tables are reserved at heap
creation beside them (about 2 % of `max_words` of address space: bitmap 1/64, line map 1/256, block
table a few words per block), committed as the space's carve commits on Windows (the `Reservation`
ahead-of-use of ADR-024 B.6; ADR-027's `View` is unaffected because the frontier stays monotone:
holes lie below it).

**L.3 Fragmentation and the forced collection's frequency.** Reclamation is by lines; a line dies
whole, and small allocations use small holes; large objects need contiguous lines, and fragmentation
shows first there (E.6 reads real runs). A forced collection compacts and resets it, at today's
pause.

**L.4 Image save.** Image save (`Heap::save` paths, `image.rs`) writes the chunk table and the
active space's words; it needs a compact, parseable space, so it **first runs a forced collection**
(it is a quiescent, rare operation already: "an image may only be saved when no attempt",
`Heap::open_attempt`). The copier leaves today's bump-contiguous chunks, and the image format does
not change.

### M. The object header and layouts (item 11)

No header word changes for marking (B). H0's GC-mark and FORWARDED bits remain the copier's, PINNED
stays unused and reserved, and bits 6 and 7 stay reserved. Runtime layout version stays 10, image
format 1, bytecode 2. The compactor (I) keeps forwarding in side tables, so it changes no header
either. The Ephemeron corpus change (O.3) adds one primitive and changes no layout.

### N. Transactions and Level 0 under it (item 12)

| Concern | How it works |
|---|---|
| Rollback (`NoAllocZone`) | Restoring stores go through the physical barrier with fixed buffers (F.3); the undo log is class B, captured with its process |
| Undo logs, witnesses, checkpoints as roots | Class B: part of `Process::scan`; the frozen witness words are class C (`Held`) |
| Per-attempt chunks | A chunk is a labelled hole; its label table keeps ranges by start (G.1). The sweep skips every line of a chunk with an open label: an attempt's objects are not reclaimed before the attempt ends, so `ChunkRanges` (the attempt's "did I allocate this?") stays true of every address it answers |
| A chunk's commit and discard | As today (`relabel`, `discard`, the chunk table's lock). After commit, the lines are ordinary `Occupied` at the next sweep |
| A discarded chunk's objects | §29: "Abort permits reclamation only after affected execution has stopped accessing discarded state". `discard_attempt` runs after the attempt is closed on every worker; its lines are simply unmarked at the next cycle and freed by the sweep. A strong reference into a discarded chunk (the case today's copier clears and counts as `discarded_refs_cleared`, debug-asserting zero) is treated by the marker as ordinary (the object is live for this cycle), counted, and fails in debug builds |
| Weak slots into discarded chunks | Cleared as unmarked referents (O.5) |
| Provisional and committed objects | One tracing domain (§29); no phase distinction |
| Deferred references (§25, stack-only) | `Oop::is_reference()` is false for the deferred tag: never followed. A scan of a frame reads and ignores them ("must not force a deferred computation") |
| Validation | Marking reads words with no effect on orecs or logs ("or bypass validation") |
| Level 0 helpers and shells | A running shell is the helper's class B root at its capture; the owner's scan covers its table; helper stores go through the barrier |
| `Level0`, `Speculative`, `Level0Chain` modes | Marking changes no mode's bytecodes; the barrier is in the physical store they all reach. Under `--level0` the forms stay gated until R3 (W) |
| Weak policy `inside attempt` | A process in an attempt (or with an open Level 0 chain) when captured, or entering an attempt during the cycle, reports its owners to the coordinator; weak objects of those owners are strong for this cycle (ADR-023 C.3, O.2) |

### O. Weak references and ephemerons, with no special treatment (item 13)

**O.1 What "no special treatment" means here.** Weak slots go through the same store barrier and the
same marking pass as any other objects (the marker skips a weak slot's referent as today's copier
does); no extra stop, no extra phase. The contract (ADR-023 A.4: an entry something else reaches is
never lost; "A vanished entry never returns") holds by one gate at the single moment of the cycle's
verdict.

**O.2 Marking.** When a marker reaches a weak or ephemeron object, it records it (a collector list,
the Copier's `weak` and `weak_pass` analogues) and applies the policy of its tag (Strong,
Application, Allocation, as ADR-023 B.2; the hooks answer `weak_policy`) without scanning weak
slots. Owners inside attempts report as `note_inside_attempt` does (N).

**O.3 The weak read (fact 8).** A weak read returns a referent R from a weak or ephemeron slot. At
the physical read:

| Phase | R immediate, marked, or `New` | R white and old |
|---|---|---|
| Idle | R | R (no cycle is running) |
| Armed through Marking | R | Shade R (record it in the worker's buffer, marking it live); return R |
| Closing | R | The verdict is pending: the read **re-executes after the next poll** (`Denied::Retry`, or a `ReExecute` frame, the interpreter's existing path that re-runs an instruction after a yield, ADR-011 B.4): the process is not blocked in Rust and still acknowledges handshakes |
| Settled, Clearing | R | `nil` (the entry has vanished) |

**What makes the verdict one instant**: the transition to Closing is one `SeqCst` store; the
Marking-state shades of in-flight reads complete before their worker's next poll, and the final
flush (H.2 step 2) waits for those polls. Closing publishes no verdict; it only stops new shades of
white objects. The verdict is one store of `Settled`, published after H.4's proof, so any reader
before it either got R (shaded and marked, or marked already) or re-executes, and any reader after
gets the final bit. There is no window in which a reader answers `nil` and another keeps R alive.

The Retry is at a bytecode or primitive boundary, never inside `read_slot` itself: a weak read runs
through `basicAt:` (`primitives/objects.rs`) or, for ephemerons, through the corpus methods `key`
and `value`, which in the first build are changed to call a primitive (the corpus selector is
`ephemeronRead:`, a corpus choice). A `manytalk lint` check refuses a direct instance-variable read
of `key` and `value` in `Ephemeron` and its subclasses, so no bytecode field read of a weak-format
object exists.

The runtime's own weak tables (`WeakTable` of `World`, allocation-weak, tag 0) only compare entries
under their locks: such a read keeps no reference and needs no gate; its entries are cleared in
Clearing like any weak slots.

**O.4 Ephemerons: the fixpoint.** Discovered ephemerons wait on their key in the marker's own index
(a hash map from key to ephemerons, the collector's own data rather than today's H1 threading). Once
the queues are dry, the index is walked: each ephemeron whose key is marked has its value part
marked. Repeat until no key becomes marked. This runs in Closing, inside the loop of H.2, so the
ephemeron fixpoint is part of the termination proof (roots accounted for). A read of `key` or
`value` follows O.3, the value part as a weak read that also keeps the key (the pair).

**O.5 Settlement, in Clearing (before any storage can be reused):**

- *Weak slots and ephemerons*: slots of marked weak objects whose referents are white are cleared by
  CAS from the referent to `nil` (the owner may have stored since: the CAS then leaves the slot);
  ephemerons with white keys cleared together, as today (`clear_ephemeron`).
- *The symbol table*: weak on allocations (ADR-023 D.3) as today: its slots are not traced, and the
  table's array is compacted **under the symbol lock** at Clearing with the survivors in order.
  Every reader and every interning path holds the same lock across its reads of the table, so the
  read and the drop serialise (a Symbol is a byte object: the interner may mark a white Symbol
  directly, since it has no children to trace, and need not retry). No reader meets a hole; `SIZE`
  is lowered as today (ADR-023 D.3).
- *Idle actors*: the ledger's ephemeron roots (ADR-023 D.4) are named at the holder scan and settled
  at Clearing: an unreached actor's record is reclaimed then, under the ledger's locks.
- *The ID table*: `retain` the entries whose objects are marked or `New`, under its lock; a dead
  object's ID is never re-issued (the counter only moves forward, ADR-001).
- *Identity hashes*: in H1, untouched (non-moving).
- *The tag census* (ADR-022 J row 5) needs the world stopped; the first build leaves it to the
  forced collection as today. Retired tags wait (ADR-018 G.3); past half the tag space the
  coordinator requests a forced collection. A concurrent census with a short quiescence for the
  reissue is left as a lever.

### P. Soundness and the oracle (item 14)

**P.1 ADR-015's memory model with a collector thread in it.** Marking reads object words with
`Relaxed` atomics (ADR-015 forbidden item 5 holds). A new hand-over row, **H9: collector
handshakes**, joins the exhaustive table: a worker's writes before its acknowledgement of a
handshake happen before the coordinator's reads after collecting it (release/acquire on the ack
word), which covers barrier buffers handed in, the retired TLAB's top and the objects a marker
reads. Black grants are never a marker's business (the marker reads line states it knows to be
`Occupied`, B, G.2). The forbidden items are respected as written: the collector writes nothing a
running process reads as data except at Clearing (the weak slots and symbol table, by CAS or under
the symbol lock), and the compactor's heals are invisible (each stale slot stands for the same
object, and a load of it is canonicalised).

**P.2 The model check.** `crates/mt-heap/tests/mark_model.rs` (in the manner of `level0_chain_model`
and T4.0's `family_model`), exhaustive over small heaps (2 to 3 workers, two processes, one class C
holder, a few objects; every interleaving of arm, capture, load, store, put, take, allocate, weak
read, flush, the marker's step and the sweep), checks that no reachable object is ever freed, that
no white object is reachable at Settled, and that the coordinator's line states never disagree with
the allocator. Its **seeded defects**, each of which it must find as a lost object or a wrong
verdict: the insertion half removed (fact 9's stack-to-new-object hiding); the holders scanned after
a capture; a store without the deletion barrier; black allocation before the capture; a parked
process uncaptured at termination (fact 4); a flush that misses a buffer; the weak gate removed
(fact 8); sweeping before Quiesced; reuse of a `New` line in its own cycle. For the compactor (R3
only): a copy while the owner is unhealed; a canonical reference used before H-Prepare; a slot
healed in a to-copy that is not yet `Copied`.

**P.3 A race-oriented stress mode**, `MANYTALK_GC_RACE=N`, beside `MANYTALK_GC_STRESS=N`: every N
allocations a cycle is forced to start, with the poll acknowledgement delayed randomly per worker,
buffer pools reduced to one, and cycles running back to back. It runs over the conformance suites in
parallel (stage gates' selections) and is reported in the results schema.

**P.4 The heap verifier**, a test-build feature `--gc-verify`: at Settled, one stop-the-world
reachability walk (it stops the world, the only thing it is for) asserts every reachable old object
is marked and every `New` is live; before Reclaiming it asserts that no reachable object's line is
`Free`; it also audits the line map against the objects. Under the compactor, at the next Terminated
it asserts no stale reference remains in any live object or root.

**P.5 An independent soundness review** is a step of the plan (W): after R1's slices are merged and
before R1's keep; and again before R3's compactor merges.

### Q. Determinism (item 15)

The reference executor keeps today's collector, always: `--reference` refuses `--gc=concurrent` and
has no collector thread; `HeapConfig::collector` is `Stw` there and the barrier flags stay clear.
Replay and the differential oracle (`tools/level0_diff.py`, `--reference`) are unchanged. Concurrent
collection runs only under the parallel executor.

### R. The form and the engagement rule (item 16)

Two collectors in one binary. `HeapConfig { collector: Stw | Concurrent }`, chosen at session start,
by `--gc=stw|concurrent|auto` (the `run`/`test`/`serve` options; `MANYTALK_GC` for the tools) and
refused for `--reference` and `build`. The default in the first release is `stw`; `auto` is the
proposal once R has its numbers. A user can always override `auto`.

`auto` reads: the worker count requested, the machine's performance cores
(`hw.perflevel0.physicalcpu` on macOS, `GetLogicalProcessorInformationEx` on Windows, as
`tools/machine.py` does), and the total cores. **The crossover is measured**, not assumed (J row
E.5): "may not even below 4 cores" (the owner) is the hypothesis. Rule shape, parameters from E.5:
concurrent when workers ≥ K and spare cores ≥ M, else stop-the-world. The release machine cannot pin
threads, so E.5 on it reads workers and marker-thread counts, not placements; the owner's Windows
machine reads placements too (ADR-025's kit).

Mode specialisation: none added (I.11 item 4). `step::<M>` is not duplicated; the flag test is one
branch in the physical accessors, the slow paths out of line, and what that does to code layout is
measured (S, V; fact 11).

### S. What it costs, engaged and not engaged (item 17)

Proposed limits for the owner to set, measured as ADR-026's two-layout rule reads them (fact 11):

| Scenario | Measure | Proposed limit |
|---|---|---|
| Not engaged (`--gc=stw`), the guard rows | Flag test on every reference store; layout | at most 1 % at both layouts |
| Engaged, no cycle running | Flag test + side tables | at most 2 % |
| Engaged, cycle running | Throughput during the cycle | at most 10 %; report the fraction of time in a cycle |
| Memory | Peak resident against `stw`, equal live | at most 1.3× |
| Load barrier, only with the compactor | The flag test on every reference load (I.11) | S's first row's limit (E.3) |
| Worst pause | The forced collection | as today's collector |
| Net | Wall time, per workload | better than `stw` from the crossover up |

These are judged limits; the release gate records them in `RESULTS.md`'s §34.4 section.

### T. The contract for compiled code (item 18, short and binding)

- **Reference store**: `ldrb flag, [worker, #gc_flags]; cbnz flag, slow; str value, [slot]`. The
  slow path is out of line, never polls, never allocates, never waits. Every store of a reference
  goes through one code-generation helper, `emit_ref_store`.
- **Reference load, first build**: a plain `ldr`, through one helper, `emit_ref_load`. If the
  compactor ships, the helper gains the same flag test (`RELOC`, sharing the flag byte) and an
  out-of-line canonicalisation (I.5). Compiled code never carries a raw reference across a poll
  except through a stack map (next item).
- **Redundancy**: a worker's `RELOC` and `SATB` flags change only at its own polls or `run_for`
  entry, so a compiler may test each once per poll-free region and omit proven-redundant barriers on
  verified analysis (I.11 item 3); a load canonicalises before its first use after a poll.
- **Healing**: the load barrier heals a slot only where the loader may write it (I.11 item 2).
- **Allocation**: the existing bump in `Frame.top` against `Frame.end`: unchanged by this design;
  the refill calls the runtime (a `GC point` as today). The TLAB is a hole; no per-object colour
  store.
- **Polls**: where the interpreter's are, at sends and backward jumps, loading the worker's
  attention word: one more bit is set in it; nothing else changes.
- **Frames**: at every poll and call site, a stack map names every slot holding a reference, with
  the invariant of the engine plan's section 3: a safepoint maps back to an interpreter frame. The
  worker's capture and heal use those maps. `Process.gc_epoch`/`reloc_epoch` checks are at the entry
  the runtime already owns (`run_for`).
- **`==`**: a word compare; the runtime resolves value representation identity in its slow path, as
  it does for the interpreter.

### U. M10's obligations (item 19)

Public `become:` (§28.5) runs under a quiescence round (ADR-015 H2), which stops the collector
threads like any worker (D.6), and rewrites what it needs by its own walk or, with the compactor, by
a forwarding entry per object. Persisted non-quiescent images: root enumeration is already per
process and per holder (`Roots::scan`), and an image save stops the world first (L.4). Debugger edit
and restart: frames and `Context`s are ordinary objects and class B roots; nothing here depends on
their shape.

### V. The measurement and keep rules (item 20)

- **Slice-level keep** (ADR-026's manner): every slice with a code cost measures the guard rows of
  `family_costs` at two layouts before and after; the flag-off rows hold to S's first row.
- **A round's keep** (R1, R2, R3): the concurrent build against `stw` on E.1's workloads and S's
  rows, three runs, quiet machine rule; recorded in `RESULTS.md`.
- **Off-ramps**: J's go/no-go; R1's crossover; E.6. A slice that misses its limit is reworked once,
  then the owner decides (D75). "Not engaged costs nothing" is never claimed from a listing (fact
  11): the guard rows at two layouts are the evidence.

### W. Streams, rounds, slices, critical path, size, off-ramps, gates (item 21)

Stream R, with the engine plan's steps R1 to R4 re-read if this design is chosen:

| Round | Slice | What | Size | Depends on |
|---|---|---|---|---|
| R0 | WS-R0.1 | E.1, E.2: the realistic workloads and their census | S | ADR accepted |
| R0 | WS-R0.2 | E.3: the barrier spike, both platforms | S | none |
| R0 | WS-R0.3 | E.4: a prototype marker (a branch, thrown away) | M | none |
| go/no-go | | The owner, on J's rows | | R0 |
| R1 | WS-R1.0 | Vocabulary: `Roots::scan`, `Held`, flags, the physical-store layer, `--gc` (off), `ATTN_GC` | M | go |
| R1 | WS-R1.1 | Coordinator, line map, grants, the claim sweep, side tables, Windows commit | L | R1.0 |
| R1 | WS-R1.2 | Handshakes and captures (Arm, Capture, `run_for`, idle workers) | L | R1.0 |
| R1 | WS-R1.3 | Markers, Closing, the termination loop | M | R1.2 |
| R1 | WS-R1.4 | Weak gate, ephemeron fixpoint, Clearing, symbols, IDs | M | R1.3 |
| R1 | WS-R1.5 | `mark_model`, `MANYTALK_GC_RACE`, `--gc-verify`, independent review | M | R1.3 |
| R1 | WS-R1.6 | Keep and crossover (E.5), the numbers | S | R1.4 |
| R2 | WS-R2.1 | Transactions under it: chunks, rollback, witnesses | M | R1 |
| R2 | WS-R2.2 | Level 0 under it, its gates | M | R2.1 |
| R3 (only if E.6) | WS-R3.1 to 3.4 | Planning and tables; flip and load barrier; evacuation and claims; model and verifier extended, review | L | R2 |
| R4 | WS-R4.1 | The default's decision, `auto`'s rule, §34.4's baseline re-read | S | R2 or R3 |
| R4 | WS-R4.2 | Documents, the release gate on both collectors once, the release | M | R4.1 |

Critical path: R0 → go/no-go → R1.0 → R1.2 → R1.3 → R1.4 → R2 → R4. The build (without the
compactor) is about L to XL; the compactor, one more L. **Off-ramps**: after R0 (stop); after R1
(crossover or the keep rule); R3 not built (the compactor stays designed); R2 ending at transactions
with Level 0 gated. Each leaves the product shippable: `--gc=stw` is untouched.

**The gates** under the owner's word ("we may abstain from still testing the old GC while building
the new one"): during R1 and R2 the parallel forms run under `--gc=concurrent`; the reference
executor's forms always exercise the old collector, by construction; a parallel Level 0 form stays
gated on `--gc=stw` until R2 has Level 0 under the new collector; the release gate at the end covers
each collector in full once.

### X. Versions, machines, documents, amendments (item 22)

**Version.** ManyTalk 0.4.0 carries the concurrent collector behind `--gc=concurrent` (off by
default) if R1 and R2 are kept; the default's change is a later release, by the owner. Runtime
layout 10 stays, image format 1, bytecode 2.

**Machines.** The owner's Windows machine, told a day ahead: E.3's x86-64 leg and E.5 (about 2
hours, one window) in R0/R1; the release gate (about 5.5 hours) at the end. The owner's Linux
machine is optional (E.3 cross-check, about 1 hour, only if the owner offers it). Everything else on
the release machine, under the measuring lock and quiet-machine rule (D39).

**Documents** (the owner's standing rule): `README.md` status with K's words; `CHANGELOG.md`;
`docs/roadmap.md`; `docs/architecture.md`; `docs/engine-plan.md` section 6; `docs/development.md`;
`docs/conformance.md`; rustdoc. `docs/history.md` is the owner's.

**Amendments to earlier ADRs** (to be made by the slices that build them):

- ADR-002: the physical stores under the access barrier carry the collector's barrier (F.1).
- ADR-003, ADR-011 A.2: `ATTN_GC`, `HELD_BY_GC`, the collector threads as slots (D.3, D.6);
  `run_for`'s capture check.
- ADR-005: one primitive added (`ephemeronRead:`, O.3); no layout change.
- ADR-006 hook 11, ADR-011: `Roots::scan` beside `trace` (D.1).
- ADR-015: H9 (P.1); the collector's reads are named among the accesses it permits.
- ADR-019 B.7: rollback's stores pass the barrier, with no allocation (F.3); C.2: labelled chunks
  (G.1). ADR-020 A.5: the chunk table's lists hold starts, not positions.
- ADR-023: the read gate (O.3), the Ephemeron corpus change, Clearing's order (O.5).
- ADR-024 B.6, ADR-027 B.1: side tables' commit (L.2).
- The engine plan (sections 5 and 6) if this design is chosen.

## Consequences

- The collection's work leaves the mutators, except a short capture per process and a flag test.
  Workers never wait for each other.
- Every reference store pays one branch, always, and when a cycle runs a record per old reference
  overwritten. Without the compactor, loads pay nothing.
- Garbage waits one cycle at least; headroom must absorb the allocation of a cycle; a long-running
  program's fragmentation is bounded only by a forced collection until the compactor exists.
- The collector can be turned off (`--gc=stw` everywhere), and the design can stop after any round.
- Runtime data structures gain a typed reference field (`Held`) and one trait method; about fifteen
  holder kinds change type.
- Several limits are judged numbers; the owner sets them.

## Open questions (defaults apply until decided; the owner's are marked)

1. **Owner.** The go/no-go thresholds of J (defaults as written).
2. **Owner.** The tolerance for the not-engaged cost (S; default 1 % at both layouts) and for the
   engaged rows.
3. **Owner.** The default of the first release: `stw` (default), or `auto` once E.5 reads.
4. **Owner.** The compactor: built only if E.6 asks (default), or always; with its load barrier's
   limit (S) the same as the store's.
5. **Owner.** Whether the owner's Windows machine (about 2 hours in R0/R1, 5.5 at the end) and,
   optionally, the Linux machine are offered as in X.
6. The corpus change (O.3): `Ephemeron >> key` and `value` through a primitive and a lint check
   (default: yes).

## Summary for comparison

**Marking**: tri-colour, snapshot at the beginning, deletion barrier with a bounded insertion half.
**Reclamation**: mark-region, lazy claim-time sweeping. **Compactor**: designed, side-table
forwarding with a load barrier; built only on evidence (E.6).

| Criterion | This design |
|---|---|
| What waits, who, how long | No worker waits for another. The coordinator waits on polls (a quantum). A waking worker may wait for a scan of its own lent roots (µs); a pick of a process being scanned, one stack (µs). The one stop is the forced collection when the allocator truly runs out of space, today's. Weak reads of undecided referents re-execute at polls during Closing |
| Coupling per store | Always: one flag test. During a cycle: one extra load and a record when the old value matters; the insertion half only between a worker's arm and its capture |
| Coupling per load | Without the compactor (option A of I.11, the first build): none. With it (only if built): one flag test always (2 instructions; E.3), a slow path only during a relocation and only for selected blocks, which only translates |
| Coupling at polls | One more attention bit; 4 acknowledgements per cycle per worker; one capture per process per cycle |
| Memory | Side tables about 2 % of the active space's reservation; the to-space for a forced collection, reserved as today; headroom for one cycle's allocation; compactor: about 9 bytes per moved object, transient |
| Garbage a running process produces | Allocated `New`, kept for the current cycle, reclaimed by the next cycle's sweep; no generation, no remembered set; a line where all objects die is free at the next cycle |
| Fragmentation | Line-granular holes reused by TLABs; large objects need contiguous lines; forced collection (or the compactor) resets it |
| The soundness audit | The physical store layer, about fifteen holder kinds' `Held` conversion (compiler-checked), handshakes and captures, the sweep's claim; a small model check with nine seeded defects (twelve with the compactor); the compactor's ownership rule is the largest single item |
| What a JIT must compile | Store: flag test, out-of-line slow path. Load: plain in the first build, through one helper. Allocation: the bump as today. Polls: as today. Frames: stack maps at polls and calls |
| Size of the build | R0 S–M, R1 L, R2 M, R4 S–M; the compactor one more L; about six to ten slices without the compactor |
