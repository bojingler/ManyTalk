# ADR-033: Zoning before the JIT: an old zone the image seeds and a young zone with tenuring, read in an evidence round of ADR-031's form; the store barrier's contract fixed now and shipped as a no-op

Status: Accepted as built for stage C (2026-11-29, the administrator's decisions D157 and D160,
at release 0.7.0 of 2026-11-29; stage C released in 0.6.0; stages I and T not built, D135;
proposed 2026-11-13; reviewed and revised the same day, the findings and their resolution
at the end; its questions decided by the administrator the same day, D102 and D103; amended to
match, "The administrator's decisions (D102, 2026-11-13)" at the end, D103 with them; its
outcome stated on 2026-11-21 by slice WS-Z4, "Outcome (WS-Z4, 2026-11-21)" at the end, the
integrator's recommendation awaiting the administrator's decision whether zoning is built, which
waits for a frozen code region's readings, D133; that region designed as a third stage, C, on
2026-11-21, "Stage C, the frozen code region" at the end, prototyped by slice WS-Z5 on a branch
that never merges and read in timed holds by slice WS-Z5r on 2026-11-21 and 22, D.5's inputs for
stage C in its notes at the end; the administrator's decision D135, 2026-11-22: stage C is built,
stages I and T are not, for now; stage C's build planned on 2026-11-22 by slice WS-FC0, "Stage C's
build (the administrator's decision D135; an amendment of 2026-11-22)" at the end, its five
questions decided by the administrator the same day, D136). Written
by the administrator's decisions D99, D100 and D101, taken on a review of
two papers (VisualWorks' memory management and arXiv 2512.23768). Documents only; no code changed.
Date: 2026-11-13. Spec: §3.2, §4.10, §27.6.8, §28.4, §28.5, §29, §29.1, §34.4. ADR-001, -005, -011,
-015, -019, -020, -022, -023, -030, -030A, -031, -032; roadmap decisions D82, D86, D92 to D101; [the
engine plan](../archive/engine-plan.md).

## Context

**The administrator's words, verbatim (2026-11-13; `docs/maintain/roadmap.md` D99 to D101).**

- The request: "Please have an agent analyse the two papers … and to assess what still makes sense
  to consider for our implementation. I much like the idea of zoning as additional optimization
  concept. But I would also like to hear his assessment on how to best introduce paralellism to
  the collector and what that still mean for compaction as well as zoning will help to focus on the
  hot part of the heap."
- D99: "we should at least measure zoning to have a decision base and I think we need to do this
  before JIT as any decision on the GC will affect JIT. I leave the planning details to you."
- D100: "Not really, but we should know the impact it will have in the overall comparison against
  the refrence interpreter." No target for the share of time in pauses after the JIT, no tolerance
  for a barrier's cost; each zone's and each barrier's effect on §34.4's baseline, the comparison
  against the reference executor, is reported (the integrator's reading of "the reference
  interpreter").
- D101: "Ok for D101!", on the integrator's recommendation of the same day: the store barrier's
  contract is fixed before the JIT's first tier J1; this record states it in full (B), J0 takes it
  as an input, and shipped code keeps it a no-op until the administrator decides on zoning, with a
  test that no store bypasses the site.

**Earlier words that still bind.** D92 (2026-11-11): "I agree to the 50ms and the 5%." (per counted
sample, the longest pause at most 50 ms and at most 5 % of elapsed in pauses). D93 (2026-11-11):
"Yes, a shorter stop is acceptable in place of no stop at all." and "The claim was more that an
application … would rarely need to pause for GC." 2026-11-10 (ADR-031's context): "I would expect
that most garbage is coming from intermediate objects and the code sample will have more impact
than anything else." D86 (2026-11-10): "In the end it is about weighting in synchronisation
overhead against a stop-the-world." D82 (2026-11-10): "one other goal still is to have a concurrent
GC", parked by D93 with its evidence.

**What the papers offer** (a review written for the administrator on 2026-11-13 and kept outside the
repository, read here against both papers and the record; the integrator corrected one of its
readings, the Linux knee, which drifts between 8, 16 and 32 over sessions). The VGC preprint's zones
are classes of access frequency, need a counter on every read and write, and decide liveness without
a trace; nothing of it is taken (D99: "never by access frequency"). VisualWorks 7.7's note describes
a production Smalltalk's memory: new space (Eden and two survivor spaces) collected by a generation
scavenger that "flushes objects that expire while residing in New Space (which typically applies to
more than 95 percent of objects)", a remembered table of old and perm objects that refer into new
space, perm space holding "most of the objects in the system" and touched only by the global
collector, and a compacting collector "never invoked directly by the object engine, since the
duration of its operation could be disruptive". Its scavenger tenures "if the number of survivors
starts to slow down the speed of the scavenger's operation", a rule by time that ManyTalk's
determinism forbids (ADR-032 C.1; C.4 below).

**What the record says** (each figure with its source).

- *The pause on real code is the image's copy* (ADR-031, notes of WS-P8.0d): every collection of
  rung 11's programs copies the kernel image (12.4 MiB); the median pause per collection was 3.7 to
  5.5 ms with today's collector then, the time in pauses 0.3 to 2.1 %. The counted reading
  (WS-P8.2): the longest pause at most 12.10 ms, the share at most 2.06 %. In parallel (WS-P8.5) the
  image's pause fell to 0.9 to 1.7 ms at 4 to 15 workers, 15 to 36 % of it serial.
- *Allocation on real code* (WS-P8.0d's census): 2.7 to 8.5 million words a second, `Context` 43
  to 60 % of the words and `BlockClosure` 17 to 23 %; 0.8 to 2.3 million stores a barrier would see
  per second of the mutator's own time, 8.8 to 36.1 % of them into a `Context`, almost all young.
  Survival itself has never been read.
- *Stores into holders that survived a collection* (the same census's table "The stores a barrier
  sees, into a `Context` apart", reference executor, today's rule): 0.5 % (T1) and 0.6 % (T3) to
  38.6 % (T4) of the stores; S 13.4 %, F 5.2 %. An upper bound of the records a young zone would
  take at today's collection spacing, since the value's age is not in that table (derived).
- *Rung 10* (WS-P8.0e, WS-R1P.3): 148 words an iteration, 18 of them the `Array` that replaces one
  in the retained heap; one store an iteration of a young value into an old holder; at 15 workers
  under ADR-032's rule 10, 4 and 2 loop collections at 128 MiB, 512 MiB and 1 GiB, each a whole
  copy (about 6.7, 22.5 and 38.4 ms at 15 threads, ADR-032 E.6).
- *The barrier spike* (`spikes/gc-barrier/RESULTS.md` §1, arm64, tight loop, L0): a test on one
  loaded word or address +0.130 to +0.167 ns a store (value bit, header bit, kind table), the
  flag test +0.037 ns; a record into a per-worker buffer 2.0 ns at p50; the hand-in of a full buffer
  83 ns at p50. The generational filter and card marking were not read (ADR-030A F.6 (c)). The
  interpreter shapes do not resolve the cheap forms (its §9).
- *The heap's code* (main 7bac5608): every mutator store of a reference into an existing object
  passes one of three accessors, `SharedHeap::set_slot`, `set_slot_seqcst` and a successful
  `compare_exchange_slot` (B.1 below checks each path); the oops are virtual, `base + 8 × index`,
  the two semispaces `SPACE_STRIDE` (2⁴²) apart, and `SharedHeap::locate` finds the space by one
  shift.

**What this record is.** A design and an evidence round, in the form of ADR-031 (a ladder of
readings, statuses and definitions fixed before any number, outcomes as statements per sample; since
D102 decided on break-evens in MiB copied, with no threshold), for D99's zones; the store barrier's
contract of D101 in full; and the order before J0. Nothing here adds a zone to the shipped runtime:
only the store site, as a no-op (B.8), ships before the administrator's decision.

## Decision

### A. The zones (item 1)

**A.1 Two address zones, three kinds of object.** The heap gets a **young zone**, where every
object is allocated, and an **old zone**, which the image's objects fill at load and tenured
objects join. The zone by provenance, the image, is the old zone as the load leaves it; the zone by
age is the young zone, with tenuring into the old one. Built in two stages, each read on its own
(D):

- **Stage I, the image zone.** The old zone holds the image alone; no collection the program meets
  tenures anything (an image's save does, A.7); a minor collection copies everything allocated since
  the load that is still reached, and leaves the image where it is. It brings every generational
  mechanism but tenuring: the store site engaged, the remembered set, minor against full
  collections, serial steps restricted to the young zone.
- **Stage T, tenuring.** A young survivor's second survival copies it into the old zone (A.4).

*A departure from the review and from VisualWorks, said here.* VisualWorks keeps perm space apart
from old space, and needs a second remembered table (OldRT, perm into old) because its compacting
collector excludes perm. Here one zone holds the image and the tenured objects, and every full
collection copies both: an old-zone-only collection would need that second table and a second
filter at every store, to save at most the image's copy (about 1 ms at 15 threads on the kernel
image, WS-P8.5) in a collection that copies the whole tenured heap anyway. A separate image zone
stays possible later, should applications' images grow to where their full copy matters (question
10).

**A.2 Where they lie, and the zone test.** On the stride the oops are numbered by already (ADR-032
E.9; no memory is reserved by a number): the young zone's two semispaces at `base` and `base +
SPACE_STRIDE`, the old zone's at `base + 2·SPACE_STRIDE` and `base + 3·SPACE_STRIDE`, `base` today's
2⁴⁴. `locate` computes `off = oop − base` and `(off >> SPACE_SHIFT) & 1` today; it becomes `& 3`,
the zone bit 1 and the semispace bit 0, the same instructions with another mask and a bound of four
strides in its assertion. **The zone test** is one shift of an offset the accessor holds already: a
holder is young when `off >> (SPACE_SHIFT + 1)` is 0, a value when `(value − base) >> (SPACE_SHIFT +
1)` is 0 and the value is a reference. The young zone sits at the base so that both tests subtract
the base `locate` already uses. The count-up's scratch heap, a heap of its own at `base +
2·SPACE_STRIDE` today (`count_up.rs`), moves to `base + 4·SPACE_STRIDE` and keeps one zone, its copy
a whole heap's as today; ADR-025's placement feature, which chooses where a semispace's words really
lie (its numbering untouched), applies to each zone's pair. Each zone has its own semispace pair,
chunk table, active index and threshold; a reference never denotes a machine address (ADR-006 hook
10, unchanged).

**A.3 What each collection collects, and what triggers it.**

| | Minor collection | Full collection |
|---|---|---|
| Copies | The young zone's reached objects: into the young to-space, or, at their second survival, appended to the old zone's active semispace above its top (stage T; a minor collection does not flip the old zone) | Both zones: the old zone's reached objects within the old zone; the young zone's within the young zone in stage I, and in stage T into the old zone, all but those an open attempt labels |
| Roots | Every root holder as today (ADR-011's `Roots`, the lent roots of stopped workers), and the remembered set's records (B.4) | Every root holder; the records are dropped |
| Reclaims | The young zone's garbage, discarded young chunks | Everything unreached, the image's garbage too: replaced methods, unreached Symbols, tenured garbage |
| Weak and ephemerons | Young referents; old weak objects and ephemerons reached by a record (C.2) | All, as today |
| Triggers | The young zone's budget carved (A.8) | The old zone's threshold passed at a minor's end (A.8); a requested collection (C.3); an image save; the tag budget near its end (C.5); a remembered set that overflowed (B.4); a request that a minor collection leaves unfit, before `OutOfMemory`; a minor collection whose possible tenure has no room (A.8's headroom) |

A minor collection that leaves the old zone past its threshold makes the next collection a full
one; a request makes it at once. Either kind is one copy in one stop of today's handshake
(`Heap::lead`); a full collection is never a minor one followed by another copy.

**A.4 Tenuring by survivals, never by time.** An object's age is where it lies: in the young
from-space, below the last minor collection's copy top it survived once, above it never. So a minor
collection copies objects from above that top into the young to-space and appends objects from below
it to the old zone's active semispace: tenure at the second survival, no header bit, no counter, the
same at any thread count, since every survivor lies below the top whatever the layout and the chunk
tails (ADR-032 C.3's accounting, unchanged). Stage T reads tenure at the first survival beside it
(the young to-space then holds only new allocation), as a row, not a default. A full collection in
stage T tenures every young survivor that no open attempt labels, so that a long-lived set built
before a requested collection is not copied again by the next minor one, and the records left after
it are only those of old slots referring to labelled young objects. More ages need no header bit
either: copy chunks carry state already (`Chunk { attempt, discarded }`), so an age per copy chunk
would give a third; not proposed, since Z1's rung 3 reading says whether it would matter (the
review's m10). **An object of an open attempt is never tenured** (question 6, C.1): a labelled
object below the top is copied into the young to-space again, in its label's chunk (ADR-032 A.4),
until its attempt commits (its chunks relabelled committed, `commit_attempt`) or is discarded.

**A.5 ADR-032's parallel copy serves both, unchanged in kind.** A minor collection is the same job
(ADR-032 A.3: claims by compare-and-swap of H0, private stacks, donation deques, the busy word's
termination) with another root set, the records as work items, and another destination rule: `fwd`
of an oop outside the collected zone answers it unchanged, and an object's destination is the young
to-space or, tenured, the old zone's active semispace (A.4). Tenured objects go into per-thread
chunks carved above the old zone's top, committed only (A.4), so no label's chunk is shared there.
**Threads**: ADR-032 D's count per collection, `min(knee, ⌊L ÷ V₀⌋)`, at least one, where L is the
last collection of the same kind's copied words: the last minor collection's for a minor one, the
last full collection's for a full one. With V₀ 72 or 143 KiB on the release machine (ADR-032's notes
of WS-R1P.4), a minor collection copying less than that takes one thread. The reference executor
with a Level 0 form copies at one thread, as today (ADR-032's notes of WS-R1P.1).

**A.6 The serial steps, restricted in a minor collection** (ADR-032 A.5's list; checked in
`gc.rs`, `ids.rs`, `send.rs`):

| Step | Minor collection | Full collection |
|---|---|---|
| Roots (leader) | All root holders, the class table (`ClassTable::trace`) and the interpreters' among them; then the records, as work items | As today |
| `join` | The young zone's chunks, and the old zone's new chunks appended | Both zones' |
| Symbol table (ADR-023 D.3) | Neither weak nor compacted: the table's array, old or young after a growth, is traced as any object, its young Symbols held and tenured with their second survival | Weak, compacted, as today |
| Weak policy and weak pass | Young weak objects as today; an old weak object's recorded slots go to the weak pass, never traced strongly (C.2) | As today |
| Ephemeron fixpoint | Young keys as today; an old key counts as reached; a recorded old ephemeron enters the fixpoint, never traced strongly | As today |
| `IdTable` | One table per zone; the young zone's rebuilt, a tenured object's entry moved to the old zone's table | Both rebuilt |
| Tag census (ADR-022 J row 5) | Not taken: a minor collection cannot prove a tag absent from the old zone | Taken when the hooks ask, as today |
| Method cache (`send.rs`, 1 024 entries a worker) and operation cache (`invocations.rs`, ADR-018 G.4) | Emptied only of the entries holding an oop in the young zone, the method cache's Level 0 bytes reset with them | Emptied whole, as today |
| Discarded chunks (§28.4) | Young chunks dropped; a recorded old slot into one cleared to `nil` | As today |

Both caches are emptied today inside `Interpreter::trace`, a root holder's trace, which is told
nothing of the collection's kind (`Roots::trace`; `mt-interp`'s `lib.rs`): the kind becomes part of
what a root holder is told, so that a minor collection can flush in part (the review's m3). The
diagnostics follow: `RuntimeDiagnostics collections` counts both kinds and its longest pause spans
both; its `lastLiveWords` is the last full collection's live words with the words tenured and the
young survivors since; `gc-log` records each collection's kind, its records and the words it
tenured.

**A.7 The image's save and load.** The save's collection (`Cause::Save`, one thread, ADR-032 A.2,
C.4) becomes a full collection that tenures every survivor (no attempt is open at a save,
assumption A7, so every object is tenurable), so the old zone holds the whole heap and the young
zone is empty; the image is the old zone's chunks, its saved base the old semispace's, the
`IdTable`'s pairs the old table's. **Image format 1, bytecode 2 and runtime layout 10 are
unchanged**: an image stores its saved base and is relocated at load, whatever the base was
(`Heap::load_configured`). The load relocates into the old zone's active semispace at one thread,
as today, and leaves the young zone empty and the remembered set empty (B.5). A load that maps the
saved words without relocating, when the saved base is the load's, is a possible saving, not
proposed here.

**A.8 The heap rule, the ceiling, the reservations and the pages, per zone** (ADR-032 E, F item 3).

- *The young zone in stage I* holds every live object the load did not bring, so it keeps E's rule
  as today, on its own readings (L the young zone's live words, A the words carved): a fixed budget
  would copy a large live set every few megabytes.
- *The young zone in stage T* holds only what survived at most one minor collection, and the objects
  of open attempts, which never tenure (A.4). Its budget, the words carved between minor
  collections, is **B_Y = max(N_Y, U)**, U the words of labelled objects the last collection of
  either kind copied (the review's M2; a full collection copies them within the young zone too): an
  exact count, the same at both executors, so collection points stay exact (C.4); an open attempt's
  graph is then copied at most once per its own size of allocation, as E's floor allows today, not
  once per N_Y. N_Y is read over a grid (D.4); an adaptive young budget is a later choice by those
  readings.
- *The old zone*: E.2 and E.3 as written, on the old zone's readings: L the old zone's live words
  after the last full collection; A the words tenured since, **counted exactly by the copy, never
  read from the old zone's top**, which moves with the tenure chunks' tails and the threads'
  interleaving (the review's m8; C.4); P and ĉ from full collections; the floor `max(L, initial −
  L)`; the target s* = 2.5 %; under the reference executor E.7's counts. A minor collection that
  ends with the old zone past L + B makes the next collection a full one (A.3).
- *Headroom* (the review's m7): a minor collection's tenure is at most the young words below the
  last copy's top less those in chunks an open attempt labels when it starts (they never tenure,
  A.4), an exact count from the chunk table. Not U: an attempt that committed since the last
  collection had its chunks relabelled (`commit_attempt`), and its words tenure now (the re-check's
  N2). A minor collection that would find no room for them and a tail chunk a copying thread under
  the old zone's bound (or, on Windows' reservation arm, no commit for them, `copy_bound` counted
  per zone) runs as a full collection instead.
- *The ceiling* (E.8) counts the heap's memory over all four semispaces; the old zone's bound is
  what the young zone's two semispaces leave of it. **Reservations** (E.9): the numbering costs no
  memory, a reservation does. In stage I the young zone reserves as today's heap does and the old
  zone the image's words with their tails; in stage T both zones reserve as today's heap does, the
  ceiling a semispace, since an open attempt's young graph, which never tenures, may grow as large
  as today's heap allows (the re-check's N3). The numbering costs nothing; the reservations are
  address space, touched as used, and a default that the system refuses is halved as E.9 halves it
  today. Under Windows' `--zeroed-semispaces`, which commits every semispace whole at creation
  (ADR-027 B.2), the heap keeps one zone, so its commit stays B.2's 4 GiB rather than doubling.
  `--heap-fixed SIZE` counts the live words of both zones, the image's included, so that held cells
  still compare with the base's: in stage I the young zone's budget is SIZE less them; in stage T
  the old zone's threshold is SIZE less B_Y; both counted from the copy's top as E.8 counts.
- *Pages touched ahead and given back, per zone* (the review's M1; ADR-032 F item 3 and E.3, which
  the administrator carried for one zone by D94, question 10). After a collection, copy thread 0
  touches each zone's idle semispace up to that zone's next expected extent: the young zone's after
  every collection, the old zone's after a full collection and after a minor one that tenured past
  its touched mark. On rung 10 in stage T this means touching the idle old semispace up to about the
  retained heap, 1.1 GiB at 1 GiB, in the background after the setup's collection (about 57 ms of
  one thread at the release machine's 50.5 µs per MiB, ADR-025 S4, derived). Its memory is what
  today's heap holds already: both semispaces of the live set touched (E.8), here per zone. Pages
  are given back per zone by E.3's rule. Without the old zone's pre-touch, a full collection after
  a large tenure copies into untouched pages, the first-touch reading of D.6.

**A.9 What zoning here does not do.** No zone by access frequency (D99). No large space (header and
body apart would change ADR-001's layout; a dead large object costs a copying collector nothing): a
large survivor is copied at its first and second survival like any other, Z1 counts the young
survivors' words in objects over 64 Ki words, and allocating such objects old is a later choice by
that count. No fixed space (M10's native integration; H0's PINNED bit exists). No object table. No
collection in the idle loop by default (question 8, D103).

### B. The store barrier's contract (item 2; D101)

**B.1 The store site, and every path that must pass it.** The site is one function in `mt-heap`,
called by the three physical stores of an oop slot, the place ADR-030A F.1 named and where the
census already counts (WS-P8.1a): `SharedHeap::set_slot`, `set_slot_seqcst`, and
`compare_exchange_slot` when it takes. Checked on main 7bac5608:

| Path | Reaches the site through | Note |
|---|---|---|
| The interpreter's stores: `write_slot` (`mt-authority`'s `barrier.rs`), `write_slot_trusted` (also `barrier.rs`) and `rt_set_slot` (`mt-interp`'s `runtime.rs`), `write_temp` into a materialised `Context` | `set_slot` | A frame without a `Context` writes its own value stack, no heap slot |
| Primitives and the runtime's bookkeeping (`objects.rs`, `system.rs`, `structured.rs`, the actors', the ledger's) | `rt_set_slot` → `set_slot`, or `set_slot` directly | |
| The copying primitives (`shallow_copy`: slot by slot through `fill_slot`) | `set_slot` | No bulk oop copy exists in the runtime today |
| Shared locations: the versioned protocol (`shared.rs`'s `write_location`), shared cells, a commit's write-back (`tm.rs`) | `set_slot_seqcst` | `PointerBody::slots` writes orecs only: SmallIntegers, some of them into oop slots (a binding's or a cell's `OREC`) outside the accessors, which B.8's test exempts as no reference |
| The exchanges: a shared slot's (`barrier.rs`), the orec's and the shared cells' state words (`shared.rs`), the access queues' state (`access_queues.rs`) | `compare_exchange_slot` | A failed exchange stores nothing |
| Rollback (`transactions.rs`'s `replay_undo`, inside a `NoAllocZone`, §27.6.8) | `set_slot`, `set_slot_seqcst` | Restores old values into old holders: they must be recorded again |
| The boot's builder (`mt-boot`), the values' descriptors (`mt-values`) | `set_slot` | |
| `become:` (§28.5, M10) | Not built; B.5's range form, or a full collection's own pass | An obligation |
| The image's load | B.5's range form, trivially (no young object exists at load) | The relocation is the collector's copy |

*Not stores the site sees*, each for a reason it states: an allocation's fills (`alloc_with` writes
`nil` or zero into a fresh, young object: no old value, no old holder); headers (`set_tag`,
`complete_value`, the ID bit: no reference); byte and word accesses; the collector's own stores
inside a stop (the copy, the weak pass, the symbol table's compaction, an ephemeron's clearing, a
discarded reference's clearing), after which the collection leaves the records it owes (B.4).

**B.2 Its inputs.** The holder (a reference the accessor has already located, its offset from
`base` in hand), the slot (its index), the old value (the word overwritten) and the new value. The
old value is loaded by the site only while a half needs it (B.6), never by the no-op (B.8). The
worker's buffer is no input: every store path reaches the site through a `SharedHeap` method
(`Heap` dereferences to `SharedHeap`, `lib.rs`; `replay_undo` takes `&Heap` and calls the shared
accessor, `tm.rs`'s `write_back` and `write_in_place` take `&SharedHeap`), so the out-of-line path
reaches the buffer through a thread-local (B.4).

**B.3 The fast inline check.** For the young zone, after the store: **record when the new value is
a reference into the young zone and the holder is not in the young zone**; with A.2's numbering,
two shifts of offsets from `base` and two branches (by `SPACE_SHIFT + 1`, 43 today:
`(value − base) >> 43 ≠ 0` → done; `off >> 43 = 0` → done; else the out-of-line path), in either
order. An immediate whose bits fall in the young zone's range reaches the out-of-line path, which
tests `is_reference` first and returns. Everything else, an immediate, `nil`, an old value, a young
holder (an initialising store's among them), returns inline. Which instruction sequence prices
lowest is Z2's reading (D.3); the predicate is the contract.

**B.4 The out-of-line path: where its buffer lives, what it may and may not do, and what each
collection owes.**

- *Where the buffer lives* (the review's M5 and M6). In the worker's `WorkerSlot`, which the leader
  reaches in a stop as it reaches the stopped workers' lent roots. A thread-local names the heap and
  the slot. It is set only in `Heap::register_idle_thread`, which every handle calls on the thread
  that uses it (`Executor::run_worker`'s start, `executor.rs`; the session's thread, `session.rs`),
  **never in `attach`**: the session's thread attaches workers 1 to n − 1 and moves each handle to
  its worker's thread (`session.rs`), `attach` registers the attaching thread only until the handle
  moves (`lib.rs`), and `load_configured` attaches worker 0 on the loader's thread (`image.rs`). The
  `WorkerSlot` records the thread that registered last, and the out-of-line path compares it with
  its own: a mismatch, like a thread-local naming another heap or none, means no buffer, and the
  record sets the heap's overflow flag. So no two threads ever append to one buffer, and a store
  made before its handle's registration is never lost, only paid for by a full collection. The
  thread-local is cleared at detach. A test attaches two handles on one thread, moves one to another
  thread, and checks that each thread appends only to its own slot's buffer and that a record whose
  thread is not its slot's registered one sets the overflow flag (the re-check's N1). *The choice*,
  against ADR-030A F.1's `Heap::set_slot` shadowing the shared accessor: the paths that hold only
  `&SharedHeap` would need the thread-local anyway; shadowing changes the method resolution at every
  call site, which WS-Z0 could not show text-identical; the lookup is paid per record, on the
  out-of-line path, never by the inline check; and compiled code keeps the context in a register
  (B.7). Z2 prices the record with the lookup on arm64 and x86-64 (D.3).
- *May*: append one record to the slot's buffer, a fixed array of 1 024 words (ADR-030A F.5's size)
  allocated at attach, unless it equals the buffer's last record (a one-entry filter: a loop that
  stores young values into one old slot appends once while no other record comes between, not once a
  store); hand a full buffer to the heap's lock-free stack of full buffers (ADR-030A F.5's form) and
  take an empty one from the slot's fixed pool of four (a judgement; Z1 counts what overflows it);
  when the pool is empty, set the heap's overflow flag, which makes the next collection a full one
  (A.3). A record names the holder; for a holder of more than 256 slots, the copy's piece size, it
  names the slot as well, so that a minor collection reads one slot rather than a large array
  (*superseded 2026-11-18 by D115*: a card and one record a card, below). Other duplicates are
  allowed; the collection removes them.
- *Large holders: a card, one record a card* (*amended 2026-11-18 by D115*, before WS-Z3b: WS-Z1
  counted rung 10 and rung 3, a large old array updated slot by slot, overflowing the pool of four
  in every interval under stage T's records, so that each of their minor collections would be a
  full one). For a holder of more than 256 slots the out-of-line path appends no slot's record. It
  loads the byte of the slot's card — the old zone's words in cards of 512 bytes (64 words), a byte
  a card in a table of the heap's, reached through `&SharedHeap` as the site is, no thread-local —;
  a dirty card returns; a clean one is marked and gets one record of two words, the holder and the
  card, appended as above (the buffer, the one-entry filter, the hand-in, the pool and the overflow
  flag as written; a card marked whose record finds no buffer sets the flag). Two threads that both
  find a card clean both record it: a duplicate, which the collection removes. A minor collection
  reads a recorded card's slots, clipped to the holder, as roots, and cleans the card unless one of
  them still refers into the young zone (writer 2's card form: the card stays dirty and recorded);
  writers 1, 3, 4 and 5, for a holder of more than 256 slots, mark and record its card the same
  way; a full collection clears every card as it drops every record. Holders of 256 slots or fewer
  keep the holder's record. *The price* (WS-Z2, ns a store against the loop without a barrier): the
  filter and a checked mark +0.40 on the release machine and +0.27 on x86-64, at most +2.6 with 63
  threads storing into neighbouring holders (x86-64), where the filter and a two-word record cost
  +1.9 to +2.7; a record once a card, at most 64 slots read for it; rung 3's widest window about 505
  records an interval, rung 10's page 16. Both stages take it, the site being one; WS-Z3b builds it
  with stage T, D.4's remembered-set verifier checking every slot of a large holder through its
  card, with seeded defects for a card marked without its record and a card cleaned before its
  slots are read.
  *The integrator's ruling, 2026-11-18, within D115* (WS-Z3b's question): cards are not aligned to
  objects, so a large holder's last card may be the next large holder's first, and one dirty mark
  would let a store into the second find the card dirty with only the first's record. A card's byte
  therefore holds two marks: the *head* mark, for the large holder whose header lies in the card,
  and the *body* mark, for the large holder that covers the card without starting in it; a holder of
  more than 256 slots spans more than four cards, so each mark has at most one owner. A store tests
  and sets its holder's mark, the record (holder, card) names which, and a minor collection cleans
  the mark it read. A mark lost when two threads set a card's two marks at once costs a duplicate
  record, never a missing one. Not taken: the boundary cards recorded at every store (the filter
  lost on up to 128 slots a holder), a crossing map (a second table every copy into the old zone
  keeps), large holders aligned to cards (up to 512 bytes each, the copy's carving changed).
- *May not*: allocate, on the Smalltalk heap or in Rust (a debug build's allocator panics inside a
  `NoAllocZone`, `mt-core`'s `no_alloc.rs`, and rollback runs inside one); reach a safepoint or
  poll; collect; wait for or take a lock a collection's leader can hold; call Smalltalk; unwind (a
  panic inside it aborts, ADR-032 A.3's policy); change the stored word.
- *Detach and drain*: a worker that detaches (`WorkerSlot::detach`; a dropped handle detaches)
  first hands its partial buffer to the stack. Inside the stop, before the copy, the leader drains
  the stack and every slot's buffer, attached, parked or idle. A record is complete before its
  worker's next safepoint, since the site runs at the store.
- **The postcondition of every collection** (the review's B1): when the stop ends, **every slot of
  an old-zone object that refers into the young zone has a record** (a slot of a holder of more
  than 256 slots: its card dirty and recorded, D115). The writers that owe one, each
  recording into its copying thread's own list, the lists merged at the join:
  1. the scan of a tenured object, and in a full collection of every copied old object, whose slot
     now refers to a young survivor;
  2. a record's own slot, rewritten through `fwd`, that still refers into the young zone;
  3. the weak pass (`process_weak`, `gc.rs`), which writes a forwarded referent into an old or
     tenured weak object after the scan;
  4. the ephemeron fixpoint (`ephemeron.rs`), which settles an old or tenured ephemeron's key and
     value;
  5. the symbol table's compaction (`settle_symbols`, `gc.rs`), which in a full collection of stage
     I rewrites the old `SYMBOLS` array with Symbols that are still young;
  6. the clearing of a discarded slot, which writes `nil` and owes none.

  A minor collection keeps no record of a slot that no longer refers into the young zone; a full
  collection drops every record and keeps only those its writers make. D.4's verifiers check the
  postcondition at every minor collection, with a seeded defect for each writer.

**B.5 The range form, for bulk stores.** `before_range(holder, first, count)` before the first
store of a run of slots of one holder, and `after_range(holder, first, count)` after the last, mean
what the per-slot site would have meant for each slot: the pre-write half logs each old reference
while a marker's flag is set; the post-write half records the holder once if any slot of the range
now refers into the young zone and the holder is not young. **The integrator's reading of D101**
(2026-11-13; a ruling, not a question for the administrator): D101's row says that the copying
primitives, `become:`, a rollback and the image's load take a range form; a range form is offered
for bulk stores, and a primitive or a rollback that stores slot by slot through the site meets the
contract, since the site checks each slot. Its users: a bulk copying primitive
(`replaceFrom:to:with:startingAt:` should one be added) and compiled array copies; `become:` (M10),
or a full collection's pass that leaves the postcondition of B.4; a rollback, per holder or per
slot (today's `replay_undo`, slot by slot, `shallowCopy` too); the image's load, one range over the
loaded words, which records nothing because no young object exists at load, the reason its cost is
zero, asserted by a test (the remembered set empty after a load).

**B.6 One site, two checks.** The site holds both halves: the **post-write** young check above
(holder and new value), and a **pre-write** half for a concurrent marker (ADR-030A C.3: snapshot at
the beginning), which reads the old value and logs it while the worker's marking flag is set, **for
every holder, young or old** (ADR-030A F.6 (a): one byte load and one branch, +0.037 ns a store on
the spike). This contract grants no exemption from the pre-write half. One, for instance of a young
holder, is a marker's own design and must state its condition there (for instance, the young zone
scanned whole at the final handshake; allocating black covers objects allocated after a worker's
capture, not the young zone, ADR-030A E.3). The marker's half has no body until a concurrent marker
is built (parked, D93); the site keeps its place and its inputs, so that a marker adds a body, not
a site.

**B.7 The out-of-line call's interface for compiled code.** Arguments the holder, the slot index
and the new value (the old value too while the pre-write half is on); the worker's context (its
slot's buffer and marking flag) in a register or a frame slot set at the compiled code's entry,
where the interpreter reaches it through the thread-local (B.4); every register preserved but a
documented scratch set; no stack map, since the call never reaches a safepoint (B.4).

**B.8 The no-op form shipped now, and the test that no store bypasses the site** (slice WS-Z0).

- *The no-op*: the site is an `#[inline(always)]` function whose arguments are already in
  registers (the holder, its offset, the index, the new value) and whose whole body is behind
  features that ship in no build: `gc-census`'s store hook moves into it unchanged, and the bypass
  test's recorder joins it. The old value is loaded inside those bodies only: passed as an argument,
  a relaxed atomic load would stay in the shipped code though unused. Default builds compile the
  site to nothing. WS-P8.1a showed that hooks behind `#[cfg]` at these three accessors leave the
  default build's `__TEXT,__text` byte for byte main's (SHA-256 of `otool -t`'s dump 9107d897…);
  WS-Z0 shows the same for its own build against its base, or reads G.3's guard rows at two layouts
  if it cannot. That check covers macOS; Windows' reservation arm, whose `View` bodies differ, is
  compiled by `scripts/check.sh`'s Windows lint, its site's body empty under every shipped feature
  by its source, and the first Windows gate after it reads its rows.
- *The test* (a never-shipped feature, `barrier-verify`): the site records every store's holder and
  slot into a log of 2²⁰ records a worker, allocated when the worker attaches (a `NoAllocZone`
  forbids growing it). At each collection the leader, before copying, compares every oop slot of
  every object that existed at the last collection's end (below the last copy's top) with the
  snapshot that collection left, and **fails on any slot whose word changed without a record**,
  unless the old and the new word are both no reference (ADR-030A F.2 row 5). That exemption covers
  the orecs the versioned protocol writes through `PointerBody::slots` into a binding's or a cell's
  oop slot (`OrecAt::Inline`'s store and exchange, `shared.rs`; `release_range_unchanged`,
  `tm.rs`), which are SmallIntegers, and cannot hide a bypassing reference store. An interval whose
  log overflowed fails the test and names itself, so that a log too small is found, not hidden. It
  holds both halves' premises at once: a young check needs every store into an old holder seen, a
  snapshot marker every overwrite of an object older than its snapshot. Seeded defects it must
  catch: a store of a reference written straight into the word, and a reference stored through
  `PointerBody::slots`.
- *Its cost in `scripts/check.sh`* (the review's m13; derived, to be read by WS-Z0): a feature
  build of `manytalk`; the image suite twice, under the reference executor and at 15 workers, with
  `MANYTALK_GC_STRESS=10000`, about 1 000 collections over the suite's 10.1 million objects
  (WS-P8.0d's census), each adding a walk and a comparison of 13 to 23 MiB of live words, a few
  milliseconds; about one to two minutes a run. If `scripts/check.sh`'s time cannot bear it, the
  integrator moves it to the release gate.
- *A hardening for the build, not for WS-Z0*: `PointerBody::slots`, the one public view of object
  words, becomes loads and the orec's operations only (ADR-030A F.1), so that a reference store
  outside the three accessors no longer compiles. Not in WS-Z0, whose shipped text must not move.

**B.9 What J0 takes from it.** The predicate (B.3) and both halves, the pre-write one for every
holder (B.6); the young zone's bounds as constants of the heap the compiled code serves (`base`,
the young extent, one shift; a process whose code serves two heaps would need them per heap, which
none does: the tests' and the count-up's heaps run interpreted); the out-of-line call's interface
(B.7) and what it may not do (B.4); the range form for compiled bulk stores (B.5); every reference
store emitted through one code-generation helper (ADR-030A T's `emit_ref_store`), which compiles to
nothing while the shipped site is a no-op, so that a decision on zoning changes one helper. The
elisions allowed: a store into a holder the same compiled region allocated **with no GC point
between** (an allocation is one, `alloc.rs`; ADR-030 S item 2), which holds only while every
allocation is young (A.4's first-survival row and A.9's later choice of allocating large objects old
would end it); a store of an immediate known as such; no other without §4.10's verified
construction. References embedded in compiled code and its inline caches are roots of every minor
collection (ADR-030 S item 6, parked with ADR-030, taken here). The bypass test runs with compiled
code too.

**B.10 What the contract costs.** *As shipped now*: nothing, by construction and by the record
(B.8: the shipped text is the base's). *When a zone engages it* (derived from the spike's tight-loop
rows and the census's rates, labelled so; the interpreter's real cost is G.3's guard rows, Z3): the
inline check runs at every store through the accessors, the initialising stores among them, which
the interpreter cannot elide: 2.5 to 6.5 million stores a second of the mutator's own time on rung
11 at the reference executor (WS-P8.0d's census: S 35.6 million stores a barrier sees and 42.8
million initialising, T3 1.9 and 8.6, T4 3.6 and 2.9). At about the spike's single-test forms,
+0.13 to +0.17 ns a store and two tests at most, that is 0.3 to 2.2 ms a second, 0.03 % (T1) to
0.22 % (T3). A record at 2.0 ns for each store into a holder older than the last collection, an
upper bound **at today's collection spacing only**: 0.013 ms a second on T3 to 1.8 ms on T4, so T4
reads about 0.32 % in all, the most read here. Rung 10's one old-to-young store an iteration, 6.25
to 6.56 × 10⁵ a second, adds about 1.4 ms a second (0.14 %). Under a compiled mutator three times
as fast (the engine plan's illustration, not a reading) each share triples, to about 1 % at the
most. Stage T's young zone, smaller than today's collection spacing, makes more holders old and
more stores records: Z1 counts them at its spacing.

### C. The obligations, checked against the code (item 3)

**C.1 Transactions** (ADR-019, ADR-020; `alloc.rs`, `transactions.rs`).

- *Never tenure an open attempt's objects* (the default, question 6). Checked: `discard_attempt`
  marks a label's chunks so that "the next collection drops their objects and clears any reference
  to them to `nil`"; with every labelled chunk young, the next minor collection does, as the next
  collection does today. `Attempt::owns` tests an oop against its label's ranges, read again when
  `attempt_stamp` changes (a collection among the causes): the ranges stay the young zone's, as few
  as ADR-032 A.4 keeps them. A tenured labelled object would leave its label's discard to the next
  full collection and put the label's ranges in two zones. Cost: a long attempt's survivors are
  copied at minor collections while it is open, at most once per their own size of allocation by
  A.8's young floor (B_Y ≥ U); Z3 reads ADR-032 G.2's `shapes` row (a thousand attempts held at a
  checkpoint, one attempt's large graph) under zones with that floor.
- *Commit*: `commit_attempt` relabels the label's chunks as committed (or into the parent's label,
  a closed child's merge, ADR-020 B.2); their objects tenure at their next survival as any other.
- *Rollback* stores through `set_slot` and `set_slot_seqcst` (`replay_undo`) and so passes the site
  (B.1): an old holder restored to a young value is recorded again. The undo log, the read set and
  the redo buffer are Rust roots, traced at every collection, minor too.
- *Allocation outside the attempt* (`AllocRequest::outside_attempt`, ADR-019 C.6): committed state,
  tenurable.

**C.2 Weak references and ephemerons** (ADR-023 A.4, B.2, D.1, D.3, D.4). A.4 item 2 already
allows the delay: "When, and whether, a given collection clears it is not promised."

- *A minor collection*: young weak objects and ephemerons as today; an old weak object whose slot
  was recorded (a young referent stored into it) has that slot treated weakly by the weak pass, as
  the policy of its tag decides (ADR-023 B.2's tags, unchanged), and recorded again where its
  referent survives young (B.4's writer 3); an old ephemeron reached by a record enters the
  fixpoint, deferred by a young key not yet copied and scanned at once by an old key, its settled
  slots recorded where they still refer into the young zone (writer 4). An old object counts as
  reached, so a young referent reached only from dead old objects survives until a full collection
  (floating garbage, labelled so in Z1's counts).
- *A full collection*: as today.
- *The runtime's ephemeron roots* (the idle actors, D.4): an old `ActorReference` is reached in a
  minor collection, so an idle unreached actor whose reference was tenured is reclaimed at a full
  collection, which the actor table's own collection when full is (C.3).
- *The symbol table* is weak at full collections only (A.6); its diagnostics count Symbols dropped
  there.

**C.3 Requested collections: full by default, and the stages an application may request**
(amended 2026-11-13 by D102, question 9; the administrator: "the default should stay a full
collection. However, we may also want to expose other collection stages if they can be called
safely. This may help application designers to mitigate pauses in critical workflows.").

- *The default stays a full collection.* `RuntimeDiagnostics collectGarbage`, the test runner's
  collection, the actor table's (ADR-023 D.4), GC stress and the save are full collections, so
  ADR-023's tests, the runner and `collectGarbage`'s meaning stay as they are. The price: the
  suite's 128 requested collections of its 147 (WS-P8.0d) copy the image as today, and S's own
  pause share moves little under zones. GC stress gains a minor form (`MANYTALK_GC_STRESS_MINOR`)
  so that the tests exercise both kinds.
- *What "safely" means here*: a request breaks no invariant of A to C, keeps ADR-023 A.4's contract
  for weak references and ephemerons, never tenures an open attempt's object, and is an exact
  collection point under the reference executor. Two stages qualify:
  - **A young collection**: a minor collection (A.3) at the request. Its pause is the young zone's
    survivors and the records; afterwards the young zone holds only what it copied, so the next
    minor collection falls a whole young budget (B_Y, A.8) later. An application calls it before a
    latency-critical phase, so that no minor collection falls early in it.
  - **A full collection**: today's `collectGarbage`. Called before a critical phase it also puts
    the next full collection a whole old budget away.
- *Not a stage*: a collection of the old zone alone. It would have to trace the whole young zone as
  its roots (no record names a young object's references into the old zone), so it saves nothing on
  a full collection in stage T, and in stage I the young zone is most of the heap.
- *A candidate, read before it is offered*: **a young collection that tenures every survivor no
  open attempt labels**, as a full collection does in stage T (A.4). It leaves nothing in the young
  zone that a later minor collection would copy again, at the price of MiB tenured early. Z3
  exposes it on its branch only; the administrator decides on Z3r's reading whether it ships.
  Sliding compaction's own request, if any, is ADR-034's (E.3).
- *The selectors* (D6: standard Smalltalk, no new syntax): class-side methods of
  `RuntimeDiagnostics`, the class that answers `collectGarbage` today
  (`corpus/System/RuntimeDiagnostics.class.st`): **`collectYoungGarbage`** beside `collectGarbage`,
  and on Z3's branch the candidate, `collectYoungGarbageTenuring`. Each answers the number of
  collections so far, as `collectGarbage` does, and is a primitive of `collectGarbage`'s row in
  `corpus/PRIMITIVES.md`: it never fails, its effect category is *diagnostics*. With one zone
  (zoning not built, or under `--zeroed-semispaces`, A.8) the whole heap is young and
  `collectYoungGarbage` runs a full collection, so code that calls it runs on every build.
- *Who may call them*: whoever may call `collectGarbage` today. The *diagnostics* category names no
  capability the caller must hold; any process may send them.
- *What each settles*:

  | Stage | Weak references and ephemerons | Symbol table | Also |
  |---|---|---|---|
  | Young collection | Young referents and young keys; an old weak object's or ephemeron's young referents through its records (C.2); old referents wait for a full collection | Neither weak nor compacted: young Symbols held (A.6) | No tag census; an idle actor whose reference is old waits; the method and operation caches flushed in part (A.6) |
  | Full collection | All, as today | Weak and compacted, as today | The tag census when the hooks ask; the caches emptied whole |

- *Inside an open attempt*: a diagnostic primitive runs inside an attempt and is not rolled back
  (`TxClass::Diagnostic`, `mt-interp`'s `primitives/mod.rs`), as `collectGarbage` does today. Each
  stage keeps the attempt's labelled objects young and its logs as roots (C.1); the candidate
  tenures no labelled object either. Under a Level 0 form a diagnostic primitive is a guard, as
  today.
- *Under the reference executor*: the request is an exact collection point, the step that sends it;
  its kind is the selector's, so the sequence of collections and their kinds stays per seed (C.4),
  and the young budget restarts from the request.
- *What Z3 exposes, so that the stages are read*: the branch adds `collectYoungGarbage` and the
  candidate; `gc-log` records each request's stage; Z3r reads, per counted sample, each stage's
  pause when requested before the sample's loop and how far it moves the loop's first collection.

**C.4 Determinism** (ADR-032 C.1). Minor collections fall at exact counts of the words carved (the
young from-space's top less the last copy's): B_Y in stage T, E's budget in stage I, under E.7's
counts at the reference executor; a full collection falls where the minor collection before it left
the old zone past its threshold in counted words; both at any thread count. Tenuring follows
survivals (A.4), never time or space pressure; which weak referents and ephemerons are cleared
follows the sequence of collections and reachability, both fixed by the program and the seed.
ADR-032 C.3's determinism test (its notes of WS-R1P.1 and WS-R1P.3) extends to the kind of each
collection, the words tenured and the records taken.

**C.5 The `IdTable`, the symbol table, the method cache, the tag census.** One `IdTable` per zone
(A.6): a minor collection rewrites the young table's moved keys and drops its dead ones, the old
table untouched but for the tenured entries it receives; IDs are still issued once (ADR-001). The
symbol table: A.6 and C.2. The method cache and the operation cache: A.6, the collection's kind told
to the root holders; the method cache's direct-mapped index reads the selector's address
(`MethodCache::index`), so image selectors, which no minor collection moves, keep their entries, and
the layout conflicts WS-R1P.1 found move only with young selectors (a reading, not a claim: Z3's
`lookups`). The tag census at full collections only: `TagBudget`'s own documentation already says a
workload exhausts the budget "only by spending it between two full collections", so the build
requests a full collection when the available tags fall below a margin (a judgement, 2²⁰ tags)
before `TagSpaceExhausted`.

**C.6 Level 0 and deferred references.** Deferred references never reach a heap slot (the accessors'
`debug_assert!`s refuse one in debug builds; in release builds it holds by stage 7's rule that
deferred references live on the issuing frame's stack, ADR-022, and ADR-029's heap slots were not
built), so the site's filter treats the deferred tag as no reference. A helper's deposit with no
heap store (`Level0Slot.result` and `shell`, ADR-031 C.4) is a Rust root, traced at every
collection. The reference executor with a Level 0 form copies at one thread (A.5).

**C.7 M10.** Public `become:` (§28.5) runs under a world stop, as a full collection's pass or
through the range form (B.5). Persisted non-quiescent images save after a full collection (A.7).
Debugger edit and restart touch frames, not zones.

### D. The evidence round (item 4; ADR-031's form)

**D.1 Fixed now, before any number** (ADR-031 L.1, L.2; amended 2026-11-13 by D102, question 15).

- *The counted samples*: D92's, rung 11's eight programs and rung 10's three heaps, their status
  recorded. *Read and reported beside them*, blocking nothing unless the administrator says so
  (question 4, decided): rung 3's sliding window (1 024 B, windows of 1, 8 and 32 MiB, WS-P8.0b),
  the medium-lifetime sample, and a `serve` soak (`manytalk serve` on a throw-away port, its
  tool-session requests, browse, evaluate and compile as the web tools' tests make them, replayed by
  a driver for ten minutes with sessions kept open; the driver is WS-Z1's, size S).
- *The definitions*: WS-P8.2's and ADR-032 G.1's for the share. **The pause number of a counted
  sample** (fixed here, the review's M1): the longest of the loop's collections of either kind;
  where the loop had no full collection, also the full collection the sample requests after its
  loop, at the same setting; the larger of the two is the number. So a sample cannot pass the pause
  number by pushing its full collection past its loop, as D94's question 14 already refuses for a
  pass by the run's length. Each table shows minor and full collections apart: their counts, the
  loop's longest minor pause, the longest full pause, the requested one after the loop.
- **Zoning is stated and decided in MiB copied, not in objects** (D102): every count below is taken
  in words and stated in MiB.
- **No threshold is fixed before the readings** (D102). The decision is taken on two break-evens
  per counted sample, each stated beside its measured value:
  - **Stage I's break-even**, s_I\*: the image's share of the MiB each collection copies at which
    the MiB stage I saves equals the MiB it adds. *Saved*: the image's MiB at every collection that
    would be a minor one, that is every collection today's build makes but the requested ones,
    which stay full (C.3). *Added*: the full collections stage I makes beyond today's requested ones
    (those a remembered set's overflow forces, A.3), at their MiB; the barrier's time (the stores
    through the accessors, the records and the hand-ins, each at Z2's cost) converted into MiB at
    the measured copy rate R; and the slots the records make a minor collection read, counted as
    MiB copied (an upper bound). So s_I\* is the MiB added over the MiB copied at the collections
    that would be minor; the measured value s_I is the image's MiB over the same.
  - **Stage T's break-even**, q\*: the share of first-survival MiB that **would survive a second
    time** (the administrator's words; question 11's tenure at the second survival) at which zoning
    copies as many MiB as today's single space does on the same sample. *Zoning's copies*, at B_Y's
    spacing (A.8): the minor collections' first survivors F; the MiB tenured, q · F; the old zone's
    full collections, at E's floor L_O ÷ B_O MiB of full copy for each MiB tenured, with L_O the old
    zone's live MiB and B_O its budget by E's rule, replayed over the sample's measured sequence of
    tenured and surviving MiB; the open attempts' MiB copied again, U; the requested collections as
    today; the barrier's time and the records converted as for stage I. *Today's copies*, C: the MiB
    the build's single space copies on the same sample outside its requested collections. So q\*
    solves F + q · F · (1 + L_O ÷ B_O) + U + (the barrier and the records in MiB) = C; the measured
    value q is the MiB that survive a second time over F.
  - *Measured, never modelled* (ADR-029's lesson): every quantity is a count from Z1 (MiB copied,
    the image's MiB, F, the second survivals, U, the old zone's live MiB at each collection, the
    stores through the accessors, records, buffers and overflows), a time from Z2 (ns a store, a
    record, a hand-in), the copy rate R from WS-P9.1's counted reading of the build (the sample's
    MiB copied over its seconds in pauses, at the same executor and threads), or exact arithmetic on
    them; E's rule replayed over a measured sequence is such arithmetic. No constant is fitted.
  - *No gate*: after Z1 and Z2 the integrator brings each counted sample's two break-evens with
    their measured values, the adverse samples' beside them, to the administrator, who decides on
    these metrics whether Z3's prototypes are built: stage I, stage T, both or neither (a decision
    row). Neither: the round ends, and nothing but the no-op site ships.
- *The method*: ADR-031 J.4's (the measuring lock, the quiet-window protocol, medians of five, two
  layouts where builds are compared, each binary from a `git archive` with its SHA-256).

**D.2 Z1: counts in measuring builds** (slice WS-Z1, size M, untimed, release machine; amended
2026-11-13 by D102). In `gc-log` and `gc-census`, never shipped; every count in words, stated in
MiB:

- *A nursery's spacing without a nursery*: a measuring knob that places collections every N_Y words
  carved, whatever the live words, so that today's whole-heap collections fall where a young
  zone's minor collections would; N_Y ∈ {4, 16, 64} MiB (a judgement: a quarter of, equal to and
  four times the release machine's largest cache, 16 MiB as `Topology::cache_bytes` reads it). Each
  break-even of D.1 is stated per N_Y.
- *A survival count* (the review's m1): the census's birth record (`Birth`, `gc_census.rs`) holds
  the allocating process, the step and one bit, `young`, which `collection_ends` clears; WS-Z1 adds
  the collections an object has survived, kept by the copy as it moves the record. The store lines
  are then split by the holder's survivals, 0, 1, and 2 or more, the image's objects counted as 2
  or more: stage I's "old" is the image's, stage T's the image's and every object that survived
  twice.
- *Per collection*: the MiB copied, under the build's default (C, and its requested collections
  apart) and under the knob; the image's MiB among them (the census's `before` allocator, objects
  without a birth record); the MiB copied from above the last copy's top (F, the first survivals)
  and the MiB that survive a second time (q's numerator); the old zone's live MiB, the image's and
  the twice-survived objects' (L_O's sequence); the MiB of objects an open attempt labels (U); the
  young survivors' MiB in objects over 64 Ki words (A.9).
- *Per interval*: the stores through the accessors, the initialising ones among them; stores of a
  young value into an old holder by both meanings of "old", their distinct holders and slots after
  the one-entry filter of B.4 (the remembered set's size and its duplicates), the slots they would
  make a minor collection read, the buffers they would fill and hand in and the pools of four they
  would overflow, and per second of the mutator's own time; such stores by a thread with no
  worker's buffer (B.4); old weak objects and ephemerons with young referents at each collection;
  and the young MiB a minor collection would keep only because it counts every old object reached
  (a second trace with every old object as a root, against the whole collection's): its floating
  garbage.
- *On*: the counted samples, rung 3 and the `serve` soak, at the reference executor and 15 workers,
  N_Y's three sizes. The census's J.3 test gains each new line, counted by hand first. WS-Z1's notes
  state D.1's break-evens and measured values with Z2's costs, once both exist.

**D.3 Z2: the barrier's spike rows** (slice WS-Z2, size S). In `spikes/gc-barrier`, its form (tight
loops, `black_box`, layouts L0 and L1, medians of five): the **generational filter** (B.3's two
tests in their three states: the value not young, the holder young, and an old holder with a young
value, recorded with the hand-in amortised); a **conditional card mark** (the same filter, then a
card byte store, cards of 512 bytes); the **per-worker record** of B.4 reached **through the
thread-local** as B.4 chooses (holder alone, holder and slot; with and without the one-entry filter
on repeated stores into one old slot); the **combined site** (the filter and the marking flag
clear, B.6); an unconditional card mark for scale, as the fence and the CAS were. A shape with k
threads storing into neighbouring holders (k = 1, 4, 15 on the release machine; 1, 8, 32, 63 on
x86-64) reads what card bytes cost when cores share their lines and what per-worker records do
not. **On arm64** (the release machine, one hold) **and x86-64** (the administrator's Windows or
Linux machine, told a day ahead, about an hour, binaries built there from the archive).

**D.4 Z3: a prototype on a branch that never merges** (slices WS-Z3a, size M to L; WS-Z3b, size M;
the readings WS-Z3r, size M; release machine; Windows compiles with zoning off).

- *WS-Z3a, the zones and stage I*: A.2's numbering, the site engaged (B.3, B.4), minor and full
  collections (A.3), C.3's requested stages, A.6's restricted steps, A.7's save and load, A.8's
  budgets, reservations, headroom, pre-touch and give-back per zone, C's obligations.
- *WS-Z3b, stage T*: A.4's tenuring at the second survival, the first survival as a row, A.8's
  young floor from the untenurable words.
- *Its correctness, on both stages, and the zoning build's gates should it be built* (the review's
  B1): the image suite under both executors; GC stress in both forms, and a case that detaches a
  worker in the middle of an interval (B.4); `barrier-verify` (B.8); a **remembered-set verifier**,
  which at each minor collection's start walks the old zone and fails on any slot into the young
  zone with no record (B.4's postcondition); a **heap verifier** after each minor collection, every
  reference in both zones' active semispaces pointing at an object's header and none into a
  from-space (*amended 2026-11-13 by ADR-034 F.2*: built once, by whichever of WS-Z3a and ADR-034's
  WS-RC0 runs first, and shared; *note 2026-11-18*: built by WS-RC0 as `mt-heap`'s never-shipped
  test feature `heap-verify`, `mt_heap::verify`, run after every collection in the unit tests and
  that build, a reference anywhere but at an object's first word below the active semispace's top
  — the idle semispace included — a fault; WS-Z3a adds the young zone's active semispace to what a
  reference may reach; ADR-034's notes of WS-RC0);
  **ADR-032 G.4's oracle extended to minor collections** (`Copier`
  run on a copy of the
  same heap at the same point: every young object its whole trace reaches is one the minor
  collection kept) and kept for full collections; **seeded defects**, one for each writer of B.4's
  list (the weak pass's record dropped, the fixpoint's, a tenured scan's, the symbol table's, a
  record's root), a mutator's record dropped, and a detach that loses its buffer, each of which a
  verifier must catch; the determinism test of C.4; the stage gates at 300 seeds.
- *WS-Z3r, the readings*, each against the base (main at 0.4.0) in the same rounds, at the build's
  default (the count-up, the rule) and both executors, stage T's N_Y over {4, 16, 64} MiB:
  - per counted sample: the pause number of D.1 and the share (D92), minor and full apart;
  - **§34.4's baseline** at two layouts (D100): `tools/baseline_check.py`'s section re-measured on
    the prototype, its categories, the two ratified numbers and D38's check, each row beside its
    base's;
  - **ADR-032 G.3's guard rows** at two layouts (`platform_costs --only interp`, `tx_costs --only
    plain`, the reference suite, `family_costs --only scaling` at 1 and 15 workers, the attempt
    rows), and G.2's `shapes` with A.8's young floor in place;
  - **memory**: each zone's touched pages at their peak and the total, against the base's;
  - the method cache's lookups per collection (the census's `lookups`), the minor collection's
    serial steps (`gc-log`'s `ParLog`), the setup's and the requested full collections with and
    without the old zone's pre-touch, and on the `serve` soak a row that collects when every worker
    is idle (question 8).

**D.5 The outcome's form, and the recommendation rule** (the review's M7; amended 2026-11-13 by
D102). It applies to the stages the administrator decided to build after Z1 and Z2 (D.1), on Z3r's
readings, every quantity stated in MiB copied. A statement per sample: what stage I and stage T each
change in the MiB copied, the pause number, the loop's longest pause, the share, §34.4's rows and
memory, the adverse samples beside the counted ones. Then a recommendation, and the administrator
decides (D100: no pass mark). The criteria, per stage, against its base:

- (i) *gain*: on at least one counted sample the MiB copied over its run falls below its base's, and
  its share or its loop's longest pause improves by more than that sample's run-to-run spread;
- (ii) *harm*: on some counted sample the MiB copied over its run rises above its base's, or a D92
  number worsens beyond its spread;
- (iii) *baseline*: every §34.4 row at both layouts lies within its layout range (ADR-026 A.1's
  reshuffle) or better;
- (iv) *correctness*: every check of D.4 passes, and no check of the release gate (D39's, which
  bind already) fails where its base passes;
- (v) *memory*, reported and no criterion (D103, on D102's principle that no threshold is fixed
  a priori): each counted sample's peak of touched pages in MiB, beside its base's and the
  ceiling, stated with every recommendation for the administrator to weigh.

| (iv) | (i) | (ii) | (iii) | The integrator's recommendation, (v) stated with each |
|---|---|---|---|---|
| fails | any | any | any | Leave it out |
| holds | fails | any | any | Leave it out |
| holds | holds | a D92 number now fails where the base passed | any | Leave it out |
| holds | holds | more MiB copied, or a worse number within D92 | any | None: the trade stated per sample |
| holds | holds | none | fails | None: the trade stated per row, the barrier's share tripled as the engine plan's illustration of a compiled mutator (D100's "impact") |
| holds | holds | none | holds | Build |

The adverse samples, rung 3 and the `serve` soak, are reported beside and block nothing unless the
administrator says so (question 4). Said plainly: (i) is expected to hold on rung 11 (D.6), so the
rule turns on (ii), (iii) and (iv), with (v) stated beside.

**D.6 What the record lets one expect** (derived, labelled so; Z1's break-evens, the administrator
and Z3 decide).

- *Rung 11*: each threshold collection loses the image's 12.4 MiB copy, most of a pause of about
  1 ms at 15 threads; S's 128 requested collections stay full (C.3). What remains of a minor pause
  is mostly the serial steps, the roots first (15 to 36 % of today's parallel pause is serial,
  WS-P8.5), so E.2's trigger is likely to fire. Every program already passes D92 (WS-P8.2), so the
  statement will be about the share and the processor time.
- *Rung 10*: 36 million words of old garbage over the loop (2 000 000 replaced `Array`s of 18 words)
  against the old zone's floor B ≥ L of 19.4, 72.5 and 143.3 million words: at least one full
  collection in the loop at 128 MiB, none at 512 MiB and 1 GiB, the rest minor collections of the
  young survivors (about 12 % of the words carved, 18 of 148) and one record an iteration. The
  loop's own longest pause falls; the pause number of D.1 at 512 MiB and 1 GiB is the full
  collection the sample requests after its loop. In stage T the setup's requested collection
  tenures the retained heap into one old semispace while the other has held only the image, so the
  request after the loop copies the whole heap into pages no copy has touched: **with the old
  zone's pre-touch (A.8) the number stays the whole copy's, 38.4 ms at 1 GiB and 15 threads; without
  it, it rises to the first-touch reading, 45.8 to 74.0 ms on the prototype (WS-P8.5; ADR-032 F item
  3), past 50 ms.** Zoning lowers the share and the processor time, not the counted pause. In stage
  I the retained heap stays young and every minor collection copies it, as today's collections do.
- *Rung 3 and caches*: objects that live longer than two minor intervals are tenured and die old;
  the full collections remain and the barrier comes on top. This is zoning's adverse case.

### E. Parallelism and compaction (item 5)

**E.1 Parallel scavenging with ADR-032's job** (A.5): taken. Z3 reads minor pauses at the default
count and at `--gc-threads 1`, the threads each minor collection took, and the serial share per
step.

**E.2 Roots traced per worker** (ADR-032 A.5: "later, on a reading"): not built in Z3. The trigger,
fixed now: if the roots step is more than a third of the median minor pause on a counted sample at
15 workers (`gc-log`), the zoning build carries per-worker roots, each stopped worker tracing its
own lent roots with the weak policy's reports and the ephemeron roots' naming kept per thread and
merged. On rung 11 the trigger is likely to fire (D.6: what remains of a minor pause there is mostly
serial).

**E.3 The old zone: the copy, and sliding compaction built in any case** (amended 2026-11-13 by
D102, question 7; the administrator: "Re 7: we should build sliding compaction in any case as we do
not know the memory constraints of real applications and effective --heap-limit settings."). Sliding
compaction (a mark bitmap, offsets by prefix sums; no second space, the layout the same at any
thread count) is designed in a record of its own, ADR-034, which the integrator briefs, and built
whatever zoning's outcome. This record states only its interface with the zones:

- *Which zone it compacts*: the old zone; with one zone (zoning not built, or under
  `--zeroed-semispaces`, A.8), the whole heap. The young zone always copies.
- *When it runs instead of the copy*: inside a full collection's stop, never in a minor one. Which
  full collections compact rather than copy (for instance where the copy's second space would not
  fit under the ceiling or `--heap-limit`, or where A.8's headroom fails) is ADR-034's rule, fixed
  there before its readings.
- *What a minor collection expects of an old zone compacted in place*: the old zone's objects move
  only within a full collection's stop; at its end the live old objects lie from the active old
  semispace's base to its top, the active index unchanged (no flip), so tenuring appends above the
  top as before (A.4, A.5); B.4's postcondition holds when the stop ends, the compaction's own
  writers recording the moved holders' slots into the young zone at their new addresses, every
  young object's reference into the old zone rewritten in the same stop; the old zone's `IdTable`
  rekeyed and its chunk table rebuilt, committed chunks only; E's rule reading the compacted live
  words as L; the idle old semispace no longer touched ahead while the old zone compacts (A.8),
  its pages given back by E.3's rule of ADR-032.
- *What does not change*: objects move only in a stop, so B's contract, J0's inputs and the
  reference executor's exact collection points (C.4) are as they are; whether the compaction runs
  with threads, and how its layout stays deterministic, is ADR-034's.

Z3 reads the old zone's live MiB and memory per sample; ADR-034's evidence is its own.

*Amendment 2026-11-13 ([ADR-034](ADR-034-sliding-compaction.md), Proposed, its questions open;
applied by its branch):* which full collections compact is ADR-034 B's setting, by default
(`--gc-compact auto`) only where the copy cannot run — where today's heap reports out of memory
under its ceiling, or Windows refuses the copy's commit — and then while the old zone's threshold
lies above half of what the young zone leaves of the ceiling (A.8); `always` for the old zone is
decided on readings (ADR-034 B.6). A compacting full collection traces once, copying references into
the young zone and marking those into the old one; the young zone copies within itself and **nothing
tenures** in it, so A.4's tenure of every unlabelled young survivor at a full collection holds for
copying ones, and the survivors tenure at the next minor collection; the slide's rewriting pass and
the dense prefix's are B.4's writers for old holders, recording each at its new address, and the
other writers record none for old holders there; the roots are visited twice in its stop, to mark
and then to rewrite, an input of J0 beside B.9's (ADR-034 A.5, D.1).

**E.4 Parallel marking as the common base**: not in this round. It is the base of sliding
compaction, where ADR-034 decides whether it marks in parallel, and of a concurrent marker (E.5),
designed when E.5's reading reopens it.

**E.5 Concurrency, and a concurrent compactor last, only on a reading.** Parked by D93 with ADR-030,
ADR-030A and ADR-031's readings, reopened "if heaps grow well beyond the counted ones or the numbers
tighten". Under zones only full collections would need it, and the site's pre-write half (B.6) is
its barrier's place. The reading that makes D93's condition a number, the largest live heap whose
full copy stays under 50 ms at the count-up's knee on each machine, comes from ADR-032 G.1's `heap`
rows at the knee; the integrator adds it to WS-P9.2's brief (the amendment to ADR-032 H below). A
concurrent compactor's load barrier (ADR-030A I: +0.069 to +0.147 ns on every physical access, +4.9
ns translated) comes after a marker and only on its own reading.

**E.6 What zoning does to compaction.** The young zone compacts by copying at every minor
collection; the old zone compacts at full collections, which are rarer as tenured garbage is; so
the cost of compaction moves to where the old zone's growth puts it, and the case for a concurrent
compactor recedes further.

### F. The order, the slices and the machines (item 6)

The round starts after release 0.4.0 (WS-P9.1, WS-P9.2, WS-H of ADR-032 H) and ends before J0
(D99). WS-Z0 ships, in the first release after 0.4.0; everything else is measuring builds, a spike
and a branch. About L in all (S, M, S, M to L, M, M and S). Beside it and independent of its
outcome, ADR-034 designs and builds sliding compaction (E.3; D102).

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-Z0 | The store site, a no-op (B.8): the census's hook moved into it, `barrier-verify` and its test in `scripts/check.sh`, the shipped text compared with its base | S | 0.4.0 | Release machine |
| WS-Z1 | Counts (D.2): the nursery knob, the survival count, MiB copied, the image's MiB, first and second survivals, the old zone's live MiB, U, old-to-young stores and their holders, buffers and overflows, old weak objects and ephemerons, floating garbage, the `serve` driver; J.3's hand counts; D.1's break-evens with Z2's costs. It needs no site: the census's hooks count today | M | 0.4.0; WS-Z2 for the break-evens' barrier terms | Release machine, untimed |
| WS-Z2 | The spike rows (D.3) | S | 0.4.0 | Release machine (one hold); the administrator's Windows or Linux machine (x86-64), about an hour, told a day ahead |
| WS-Z3a | The zones and stage I on a branch (D.4), with D.4's verifiers and C.3's requested stages | M to L | WS-Z0; the administrator's decision on D.1's break-evens to build either stage | Release machine |
| WS-Z3b | Stage T on the same branch | M | WS-Z3a; the administrator's decision to build stage T | Release machine |
| WS-Z3r | Z3's readings (D.4), in holds, of the stages the administrator decided to build | M | WS-Z3a; WS-Z3b for stage T | Release machine |
| WS-Z4 | The outcome (D.5): statements per sample, the recommendation, this record's notes | S | WS-Z1 to WS-Z3r | none |

**The administrator decides** twice: after WS-Z1 and WS-Z2, on D.1's break-evens, whether Z3's
prototypes are built; after WS-Z4, whether zoning is built (decision rows). Should zoning be built,
its build is a set of slices this record's amendment plans then (the zones on Windows' reservation
arm and under `--zeroed-semispaces`, the `PointerBody` hardening, per-worker roots if E.2 fires, the
verifiers of D.4 as gates, C.3's `collectYoungGarbage`, the documents and the gates; about L); J0
follows its release. Should it not, the no-op site stays (D101) and J0 follows WS-Z4, or follows
the first decision if no prototype is built. The engine plan's sections 5 and 6 are amended to
this order in this record's branch.

## Consequences

- Before the administrator's decisions, the shipped runtime changes by one thing, in the first
  release after 0.4.0: the store site, compiled to nothing, and a test in `scripts/check.sh` that no
  store bypasses it. J0 has the contract it compiles.
- Zoning is decided in MiB copied, on two break-evens per counted sample beside their measured
  values, with no threshold fixed before the readings; the administrator decides after Z1 and Z2
  whether Z3's prototypes are built (D102).
- Where Z3 is built, the administrator gets per-sample statements of what an image zone and a young
  zone change, with their cost on §34.4's baseline and in memory, before any compiler bakes a
  barrier in; the counted pause number is expected to stay the full copy's with the old zone's
  pre-touch, and to rise past 50 ms on rung 10 without it (D.6); the MiB copied, the share and the
  processor time to fall.
- Requested collections stay full by default; should zoning be built, applications may request a
  young collection, `RuntimeDiagnostics collectYoungGarbage` (C.3). Image garbage, tenured garbage
  and old weak referents wait for a full collection (C.2), within ADR-023 A.4.
- Open attempts never tenure: their survivors are copied at minor collections while open, at a
  young budget no smaller than their words (A.8).
- No header bit, no image format or layout version change; `SPACE_STRIDE` unchanged, two more
  strides of numbering used.
- Sliding compaction is built whatever zoning's outcome, in ADR-034, with E.3's interface; the
  concurrent collector stays parked, parallel marking with it unless ADR-034 takes it (E.4).
- The JIT's design round waits for this round, about L before J0, and for a build of about L if the
  outcome is "build".

## Amendments to earlier records (applied by the slices named)

- **[The engine plan](../archive/engine-plan.md)**: sections 5 and 6, the order 0.4.0, then this round,
  then J0, R1P and the zoning round as steps, J0's input; its header, section 1's A5 sentence and
  section 3's obligations brought in line (this record's branch, 2026-11-13); ADR-034's sliding
  compaction beside the zoning round (this record's amendment, 2026-11-13, D102).
- **ADR-034** (to be written, briefed by the integrator): E.3's interface with the zones.
- **ADR-032**: A.1's row "Stores and loads … no collector barrier" becomes "the store site, a no-op
  (ADR-033 B.8)" (WS-Z0); G.2's and G.3's rows are read again by WS-Z3r (a note there, WS-Z3r); H:
  WS-P9.2 also reads, at the count-up's knee on each machine, the largest live heap whose full copy
  stays under 50 ms (E.5), which the integrator adds to WS-P9.2's brief, and its counted reading
  gives D.1 the copy rate R. Should zoning be built: A.5's thread count per kind of collection, C.1
  with minor and full collections and tenuring, E per zone (A.8), E.3's give-back and F item 3's
  pre-touch per zone, F item 2's flush per zone (the build).
- **ADR-031**: K row 4 gains WS-Z2's rows and K row 2's census WS-Z1's lines (notes, WS-Z1 and
  WS-Z2); an outcome note after the administrator's decision (the integrator).
- **ADR-030A**: F.1's physical layer is where this record's site sits, the three `SharedHeap`
  accessors; F.1's shadowing `Heap::set_slot` is not taken, the buffer reached through a
  thread-local instead (B.4); T's reference store is B.9's (a note, WS-Z0); status unchanged
  (parked, D93).
- **ADR-030**: S item 2 (the store test) superseded for stores by B, its item 6 (references in
  compiled code are roots) taken by B.9 (a note, WS-Z0; parked).
- Should zoning be built, by its slices: **ADR-001**'s notes of the semispaces (the zones'
  numbering and reservations, A.2, A.8; no header change); **ADR-011** A.2 (the shared heap's
  spaces, the record buffers in the worker's slot); **ADR-018** G.4 (the operation cache flushed per
  zone, A.6); **ADR-019** C (labelled objects never tenured, C.1); **ADR-023** D.1 and D.3 (minor
  collections, C.2); **ADR-005**'s note that an image is the old zone's chunks (format 1 unchanged);
  **ADR-022** J row 5 (the census at full collections, C.5); **ADR-027** B.2 (`--zeroed-semispaces`
  keeps one zone, A.8); `corpus/PRIMITIVES.md` and `RuntimeDiagnostics`' class comment
  (`collectYoungGarbage`, C.3); `docs/understand/architecture.md`, `docs/maintain/development.md`
  (`MANYTALK_GC_STRESS_MINOR`), `README.md` and `CHANGELOG.md` with each slice.

## Open questions (the administrator's; decided on 2026-11-13 by D102 and D103)

Questions 1 to 3 are decided: zoning measured before the JIT (D99), the store barrier's contract
before J1 (D101), no target and no tolerance but the impact on §34.4's baseline reported (D100).
The administrator's words of D102 are quoted in full under "The administrator's decisions (D102,
2026-11-13)".

4. **Do rung 3's sliding window and a `serve` soak count?** (D.1). *Decided as recommended (D102)*:
   both are read and reported beside the counted samples in WS-Z4's statements, as zoning's adverse
   and its long-running cases, and block no recommendation (D.5) unless the administrator says so
   here; D92's counted set is unchanged.
5. **May image garbage wait for a full collection, and what triggers one?** (A.3, C.2). *Decided as
   recommended (D102)*: yes; the triggers of A.3: the old zone's threshold at a minor collection's
   end, a requested collection, an image save, the tag budget near its end, a remembered set's
   overflow, and a request a minor collection leaves unfit before `OutOfMemory`.
6. **Are an open attempt's objects never tenured?** (A.4, C.1). *Decided as recommended (D102)*:
   yes: discard, `Attempt::owns` and the label's chunks stay in the young zone, at the price of
   copying a long attempt's survivors at minor collections spaced by B_Y (A.8), which G.2's
   `shapes` row reads.
7. **The old zone: the copy or sliding compaction?** (E.3). *Decided otherwise (D102)*: "we should
   build sliding compaction in any case as we do not know the memory constraints of real
   applications and effective --heap-limit settings." Sliding compaction is built whatever
   zoning's outcome, in ADR-034; this record states its interface with the zones (E.3). *Was
   recommended*: the copy, sliding compaction only when a counted sample's old zone reached a
   quarter of the ceiling.
8. **Collect when every worker is idle?** (A.9, D.4). *Decided (D103)*: not by default (the
   administrator, after the integrator's explanation: "Understood and agreed. Please continue with
   question 8 with "not by default"."); WS-Z3r reads it on the `serve` soak under the parallel
   executor (it reads time, so never under the reference executor), and WS-Z4 states it.
9. **Requested collections stay full?** (C.3). *Decided (D102)*: "the default should stay a full
   collection. However, we may also want to expose other collection stages if they can be called
   safely." The default stays full; C.3 designs the stages that can be requested safely, a young
   collection now (`RuntimeDiagnostics collectYoungGarbage`), a tenuring one as a candidate read on
   Z3's branch.
10. **One old zone for the image and the tenured objects?** (A.1). *Decided as recommended (D102)*:
    yes: one filter, one remembered set; a separate image zone (VisualWorks' perm) only when an
    application's image is large enough that its full copy matters, in a later record.
11. **Tenure at the second survival by address?** (A.4). *Decided as recommended (D102)*: yes, the
    first survival read as a row; no age bits in the header.
12. **WS-Z0 in the first release after 0.4.0, its test in `scripts/check.sh`?** (B.8). *Decided as
    recommended (D102)*: yes; should the test's minutes not fit `scripts/check.sh`, it moves to the
    release gate.
13. **Z3 read on the release machine alone, x86-64 only for Z2's rows?** (D.3, D.4). *Decided as
    recommended (D102)*: yes (D39 binds the release machine); a build, if decided, carries Windows
    and its gates.
14. **The record**: two words for a holder of more than 256 slots, one otherwise, a one-entry filter
    against repeats, a pool of four buffers a worker, other duplicates removed by the collection, no
    header bit, the buffer reached through a thread-local (B.4). *Decided as recommended (D102)*;
    Z1 counts the duplicates and the overflows, Z2 prices the records with the thread-local's
    lookup.
15. **The round's thresholds and the recommendation rule** (D.1, D.5). *Decided otherwise (D102)*:
    "the threshold for the young zone seem to contradict 11: these objects will already be gone.
    Let's assume: "would survive a second time" then my verdict would still be that this and zoning
    in general is to measure in MiBs copied not in number of objects and that there should not be a
    threshold a priori. This needs to be decided on metrics (i.e. what percentage would be a
    break-even between both concepts." D.1's thresholds are gone; D.1 defines the two break-evens in
    MiB copied, stage T's on the MiB that would survive a second time, and the administrator decides
    on them after Z1 and Z2 whether Z3 is built. D.5's table stands, in MiB copied; its memory
    clause became a reported metric (D103). *Was recommended*: half the copied words for stage I and
    20 % surviving twice at 16 MiB for stage T, as gates.

## Review findings and their resolution (2026-11-13)

An independent review of 878c1bf0 found 1 blocking, 7 major, 13 minor findings and 8 nits. Each was
checked against the code before it was acted on; none is rejected. The integrator ruled on B1, M1,
M2, M3, M5, M7, m6 and m12 (2026-11-13), and the resolutions follow those rulings. The papers'
quotations, which the review could not check, were read against both papers by this record's author.
A re-check of dba6f257 (2026-11-13) found 1 major, 3 minor findings and 3 nits, resolved in the last
five rows, "re-check (2026-11-13)".

| Finding | Checked | What was done, and where |
|---|---|---|
| B1, the collector's own records | Confirmed: `process_weak` writes forwarded referents after the scan, the fixpoint settles ephemerons, `settle_symbols` rewrites the old `SYMBOLS` array (`gc.rs`, `ephemeron.rs`) | B.4's postcondition: every old slot into the young zone has a record when the stop ends, with its six writers, each recording into its copying thread's list; D.4: a remembered-set verifier at each minor collection's start, a heap verifier after it, ADR-032 G.4's oracle extended to minor collections, a seeded defect per writer, all also the build's gates (the integrator's ruling 1) |
| M1, rung 10's counted pause | Confirmed: G.1's rule read literally takes the loop's minor pauses; ADR-032 F item 3's first touch, 45.8 to 74.0 ms | D.1 fixes the pause number before any reading: the longest loop collection of either kind and, without a full one in the loop, also the full collection requested after it, the larger; A.8 carries F item 3's pre-touch and E.3's give-back per zone, with their memory; D.6 and the Consequences tell the administrator that without the old zone's pre-touch rung 10's number rises to the first-touch reading, past 50 ms |
| M2, the fixed young budget and open attempts | Confirmed: labelled objects never tenure | A.8: B_Y = max(N_Y, U), U the labelled words the last collection copied, an exact count; C.1, D.4 (`shapes` read with it), the Consequences |
| M3, B.6's exemption | Confirmed: ADR-030A E.3 colours by capture, not by zone | B.6: the pre-write half for every holder while the flag is set; any exemption is a marker's own design with its condition; B.9 |
| M4, `barrier-verify` fails on main | Confirmed: `OrecAt::Inline`'s store and exchange write a binding's or cell's oop slot (`shared.rs`), `release_range_unchanged` (`tm.rs`); a debug build's allocator panics in a `NoAllocZone` (`no_alloc.rs`) | B.8: only a change of two non-references is exempt; a log of 2²⁰ records a worker allocated at attach, an overflowed interval fails the test; a seeded reference store through `PointerBody::slots`; B.1's row says so |
| M5, the site never has the worker's handle | Confirmed: the three accessors are `SharedHeap`'s, `Heap` dereferences to it (`lib.rs`), `write_back` and `write_in_place` take `&SharedHeap` (`tm.rs`) | B.2, B.4: the thread-local chosen and argued against F.1's shadowing; B.7 for compiled code; D.3: Z2 prices the record with the lookup on arm64 and x86-64; the ADR-030A amendment corrected (the integrator's ruling 5) |
| M6, draining and detach | Confirmed: the leader reaches `WorkerSlot`s; `WorkerSlot::detach` (`handshake.rs`) | B.4: the buffer lives in the `WorkerSlot`; a detach hands its partial buffer to the stack; the leader drains parked and idle workers' slots directly in the stop, so they need no hand-in; the thread-local names its heap, another's counts as none; D.4: a GC-stress case that detaches mid-interval |
| M7, the recommendation rule | Confirmed | D.5: every combination classified in a table before Z1, a memory clause (v), the adverse samples reported beside and blocking nothing unless the administrator says so (question 4), (i) said to be expected on rung 11 (the integrator's ruling 8) |
| m1, no survival count | Confirmed: `Birth` holds `pid`, `op`, `young` (`gc_census.rs`) | D.2: WS-Z1 adds the count; the store lines split by survivals, which "old" each stage uses |
| m2, initialising stores | Confirmed from `RESULTS.md` (WS-P8.0d) | B.10 recomputed with them: 0.03 % (T1) to 0.22 % (T3) inline, T4 about 0.32 % in all, about 1 % under the ×3 illustration; the upper bound said to hold at today's spacing only |
| m3, the caches and the class table | Confirmed: `Interpreter::trace` empties both caches, `Roots::trace` has no kind | A.6: the operation cache beside the method cache, the class table among the roots, the kind told to root holders; C.5; ADR-018 G.4 in the amendments |
| m4, "into the old to-space" | Confirmed | A.3, A.4, A.5: appended above the old zone's active top; no flip in a minor collection |
| m5, what J0 takes | Confirmed: an allocation is a GC point (`alloc.rs`) | B.9: "no GC point", the elision tied to young allocation, code's references and inline caches as roots, constants per heap |
| m6, the range form's reading | Ruled by the integrator (6) | B.5: the integrator's reading of D101, not a question for the administrator |
| m7, reservations | Confirmed: `--zeroed-semispaces` commits each semispace whole (ADR-027 B.2) | A.8: reservations per zone and stage, one zone under `--zeroed-semispaces`, `--heap-fixed` counting both zones, the headroom rule; A.3's trigger row; ADR-027 B.2 in the amendments |
| m8, the old zone's A | Confirmed | A.8: the words tenured, counted by the copy, never the top |
| m9, duplicates and the pool | Confirmed | B.4: a one-entry filter, a pool of four, a lock-free stack; D.2 counts overflows; D.3 a row on repeated stores |
| m10, more ages | Confirmed: `Chunk { attempt, discarded }` | A.4: an age per copy chunk named, not proposed |
| m11, the thresholds | Accepted | D.1: one line of reasoning each |
| m12, slices and order | Confirmed | F: WS-Z0 in the first release after 0.4.0, WS-Z1 and WS-Z2 after 0.4.0 alone, the x86-64 machine as the administrator's Windows or Linux machine, about L in all, WS-Z3a built when either threshold is met; E.5's request in the ADR-032 H amendment; the engine plan's RZ row L (the integrator's ruling 7) |
| m13, the test's cost | Accepted | B.8: N = 10 000, about 1 000 collections, one to two minutes a run (derived), the release gate as fallback; question 12 |
| n1 | Confirmed (`barrier.rs`) | B.1's row |
| n2 | Confirmed (`debug_assert!`) | C.6 |
| n3 | Confirmed (0.56 %) | Context: 0.5 % (T1) and 0.6 % (T3) |
| n4 | Confirmed | A.1: no collection the program meets tenures in stage I; the save does |
| n5 | Confirmed | A.2: the placement feature places a pair's words, its numbering untouched |
| n6 | Confirmed | The engine plan's header, section 1's A5 sentence and section 3's obligations |
| n7 | Accepted | B.8: the site takes no argument that needs a load; the Windows arm's identity argued from its source and read by its gate |
| n8 | Accepted | D.6 and E.2: E.2's trigger likely to fire on rung 11 |
| N1, re-check (2026-11-13): the thread-local set in `attach` | Confirmed: `attach` registers the attaching thread "until the handle moves" (`lib.rs`), the session's thread attaches workers 1 to n − 1 and moves them (`session.rs`), `load_configured` attaches worker 0 (`image.rs`), `register_idle_thread` runs on the using thread (`executor.rs`, `session.rs`) | B.4: the thread-local set only in `register_idle_thread`, never in `attach`; the `WorkerSlot` records the registered thread and the out-of-line path compares it, a mismatch setting the overflow flag; a test that attaches two handles on one thread and moves one |
| N2, re-check (2026-11-13): headroom counted the untenurable words | Confirmed | A.8: the possible tenure less the words in chunks an open attempt labels at the minor collection's start, from the chunk table; not U itself, since a commit since then relabels chunks (`commit_attempt`) and their words tenure |
| N3, re-check (2026-11-13): stage T's young reservation | Confirmed | A.8: both zones reserve as today's heap does in stage T, the ceiling a semispace; address space only, a refused default halved as E.9 does |
| N4, re-check (2026-11-13): `--heap-fixed` in stage T | Confirmed | A.8: SIZE less B_Y |
| Nits, re-check (2026-11-13) | Confirmed | C.4: B_Y; question 6: minor collections spaced by B_Y; A.8: U from the last collection of either kind |

## The administrator's decisions (D102, 2026-11-13)

The administrator, 2026-11-13, on questions 4 to 15 (`docs/maintain/roadmap.md` D102), verbatim: "Re 7: we
should build sliding compaction in any case as we do not know the memory constraints of real
applications and effective --heap-limit settings. Re 9: the default should stay a full collection.
However, we may also want to expose other collection stages if they can be called safely. This may
help application designers to mitigate pauses in critical workflows. Re 8: not sure why you
recommend "not by default". Please explain. Re 15: the threshold for the young zone seem to
contradict 11: these objects will already be gone. Let's assume: "would survive a second time" then
my verdict would still be that this and zoning in general is to measure in MiBs copied not in number
of objects and that there should not be a threshold a priori. This needs to be decided on metrics
(i.e. what percentage would be a break-even between both concepts. Rest approved as written."

What this record was amended to, 2026-11-13:

- **Questions 4, 5, 6 and 10 to 14**: decided as recommended; their text unchanged.
- **Question 7**: sliding compaction is built whatever zoning's outcome, in ADR-034; E.3 states its
  interface with the zones, E.4 and the Consequences follow, and the engine plan's sections 5 and 6
  gain its step beside the zoning round.
- **Question 9**: requested collections stay full by default; C.3 designs the stages that can be
  requested safely (a young collection, `RuntimeDiagnostics collectYoungGarbage`; a tenuring young
  collection as a candidate read on Z3's branch; no old-zone-only stage), their selectors, who may
  call them, what each settles, a request inside an open attempt and under the reference executor,
  and what Z3 exposes.
- **Question 15**: no threshold before the readings. D.1 defines stage I's and stage T's
  break-evens in MiB copied, stage T's on the MiB that would survive a second time, each beside its
  measured value, every term measured or exact arithmetic; D.2 counts what they need; after Z1 and
  Z2 the administrator decides on them whether Z3's prototypes are built (F, the Consequences).
  D.5's table stands, in MiB copied; its memory clause a reported metric since D103.
- **Question 8** (D103, 2026-11-13): not by default. The administrator, after the integrator's
  explanation (a collection when every worker is idle depends on timing, so never under the
  reference executor; it copies the whole live set whatever garbage there is; a request arriving
  during it waits; and it is unmeasured): "Understood and agreed. Please continue with question 8
  with "not by default"."
- **D.5's memory clause** (D103): a reported metric, no criterion: the integrator's reading of the
  administrator's "Understood and agreed", answering the integrator's question whether D102's
  principle applies to the clause too.

## Implementation notes of slice WS-Z0 (2026-11-18)

**What was built** (B.8; main dff22c19, the branch `ws-z0`).

- *The site*: `SharedHeap::store_site` (`mt-heap`'s `store_site.rs`), one `#[inline(always)]`
  function whose arguments the accessors already hold in registers — the holder, its space (on
  Windows' reservation arm the accessor's `View`), its body's word index, the slot's index, the new
  value — and how the old word is read (`Overwritten`: a plain store's relaxed, a SeqCst store's
  SeqCst, an exchange's the word it found), loaded only inside a body that needs it. `set_slot` and
  `set_slot_seqcst` call it before their store, `compare_exchange_slot` after an exchange that took;
  a failed exchange stores nothing and stays counted apart at the accessor. Its body is two blocks
  behind features no shipped build enables: the census's store hook, moved in unchanged as a
  commit of its own (f4f176d3, which WS-Z1 builds on; the census's unit tests and J.3's hand counts
  pass unchanged), and `barrier-verify`'s recorder. Its rustdoc states B.1 to B.8 and what J0
  takes (B.9).
- *Every path* (B.1, read again on dff22c19): every mutator store into an oop slot goes through the
  three accessors — `tm.rs`'s `write_back` (`set_slot_seqcst`) and `write_in_place` (`set_slot`)
  among them, and `replay_undo` —; outside them the workspace writes object words only as B.1 lists:
  the orecs through `PointerBody::slots` (`OrecAt::Inline`'s store and exchange,
  `release_range_unchanged`), SmallIntegers; and in `mt-heap` itself an allocation's fills, headers
  (`set_tag`, `complete_value`, `object_id`'s HAS_ID), the byte and word units, the collector's
  stores inside a stop and the loader's relocation. **No store path outside the three accessors
  was found**, and the test below finds none over the image suite.
- *The range form* (B.5) as B.8 needs it now: `SharedHeap::loaded_range(first, count)`, B.5's one
  range over the loaded words, called by the loader after its relocation; `#[inline(always)]`, a
  no-op in every shipped build, the first interval's snapshot under `barrier-verify`. No per-holder
  range form is built: no bulk oop store exists (the copying primitives and `replay_undo` store slot
  by slot, which B.5 accepts), so it comes with its first user.
- *`barrier-verify`* (`mt_heap::barrier_verify`, `manytalk`'s feature of the name), never shipped:
  the site records every store's slot — its word in the active space, which names the holder and
  the slot at once — into its worker's log of 2²⁰ records, a `WorkerSlot`'s, allocated at attach and
  never grown, with B.4's one-entry filter. The log is reached through a thread-local that names the
  heap (a number never reused) and the slot, set only in `Heap::register_idle_thread` and cleared at
  detach; the slot records the thread that registered last, and a mismatch means no buffer. At each
  collection the leader, before the copy, marks every record and compares every oop slot of every
  object in the last copy's chunks (`start..top`, below its top) with the snapshot that collection
  took at its end, the world still stopped; a slot changed without a record fails unless both words
  are no reference; a log that lost a record fails the interval before anything is compared. A
  failure names the interval ("the interval after collection n", "… after the image's load"), each
  slot (up to 20: the holder's address, class index and length, the slot, both words) and their
  number on standard error, and aborts the process, since the leader holds the world stopped; the
  tests record failures instead. `manytalk` writes one line as the command returns: the intervals
  verified, the slots compared, the changed ones with a record and between two non-references, the
  largest worker log's fill, the stores with no buffer.
- *Its unit tests* (`cargo test -p mt-heap --lib --features mt-heap/barrier-verify --
  barrier_verify`): B.8's two seeded defects caught — a reference written straight into the word
  and one stored through `PointerBody::slots`, each named by its slot —; an immediate over an
  immediate through `PointerBody::slots` exempt and an immediate over a reference not; the three
  accessors and a restoring store pass; an interval of 2²⁰ + 1 records fails and names itself, and
  the next starts empty; B.4's test of the re-check's N1 — two handles attached on one thread, one
  moved to another: each thread appends to its own slot's log only, a store before registration
  and a store on a thread whose slot another thread registered since have no buffer —; a bypass
  after an image's load caught by the loaded heap's first collection.
- *`scripts/check.sh`*: clippy over the feature (lane L); the binary built under `nice` into
  `target/barrier-verify` (lane I, beside lane T); in the quiet tail, after the image suite and the
  legs under the parallel executor, the whole image suite under it with `MANYTALK_GC_STRESS=10000`,
  under the reference executor and at 15 workers (`--workers 15`); its unit tests with the other
  measuring builds' tests. `docs/maintain/development.md` lists it with the measuring builds and the lanes.

**The text check** (B.8). The base dff22c19, f4f176d3 (the site with the census's hook) and
3744ba8f (`barrier-verify` added; this slice's code, unchanged since), each built in `--release`
from a `git archive` at a path of the same length in a target directory of its own: SHA-256 of
`otool -t`'s dump, its first line (the path) left out, **985e75a7…** for all three,
`__TEXT,__text` 3 405 756 bytes at 0x1000008c0 in each; the whole files differ (e24e1f77…,
fcb158f2…, d798d68a…) outside the text section. So the
default build compiles the site and the range form to nothing; G.3's guard rows were not needed.
*Windows*: clippy for `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` with the default
features, with `--all-features` and with `barrier-verify` alone, green. From the source, the
reservation arm's site is empty under every shipped feature: its body is the two blocks above,
`#[cfg(feature = "gc-census")]` and `#[cfg(feature = "barrier-verify")]`, neither a shipped feature
on any platform, no `cfg(windows)` inside it; the arm's `View` is passed by value to an
`#[inline(always)]` function that never reads it, as `loaded_range` takes two `usize`s it never
reads. The first Windows gate after the merge reads its rows.

**The test's minutes** (the release machine, outside a hold: untimed readings). The feature's
binary builds in 28 s cold in its own target directory (lane I, beside lane T's about 200 s). The image suite under it,
`MANYTALK_GC_STRESS=10000`, 1 858 tests, 1 728 passed and 130 skipped as by the default binary:
31 s under the reference executor and 31 s at 15 workers, against 28 and 30 s for the default
binary under the same stress (28 and 29 s without it): the suite's own time, which its tests that
wait and time themselves set, plus about 3 s of verification a run. In `scripts/check.sh` on this
slice's tree, under the measuring lock: the build 24 s in lane I, which ended at 66 s of the
lanes' 268 s, so it adds nothing; the two runs 36 s and 36 s in the quiet tail, where the default
binary's image suite took 33 and 30 s; check.sh 661 s in all. So the test adds about 72 s to
`scripts/check.sh`'s wall time, under the 2 minutes the brief set, and stays there (D102, question
12); B.8's estimate was one to two minutes a run. What each run verified:

| Run | Intervals verified | Oop slots compared | Changed with a record | Changed, both no reference | Largest worker log | Stores with no buffer |
|---|---|---|---|---|---|---|
| Reference executor | 1 166 (1 without a snapshot) | 619 376 108 | 1 114 941 | 33 | 685 131 of 2²⁰ | 85 224 |
| 15 workers | 1 142 (1 without a snapshot) | 610 362 010 | 990 682 | 36 | 469 908 of 2²⁰ | 85 224 |
| Reference, `--gc-threads 1` (no count-up) | 1 158 (0) | 616 278 706 | 1 117 103 | 32 | 684 531 of 2²⁰ | 0 |
| `scripts/check.sh`, reference executor | 1 167 (1) | 616 748 861 | 1 120 559 | 32 | 683 169 of 2²⁰ | 85 224 |
| `scripts/check.sh`, 15 workers | 1 139 (1) | 604 920 769 | 1 053 795 | 25 | 675 516 of 2²⁰ | 85 224 |

**Departures.**

1. *A store with no buffer is recorded, not only flagged.* B.4 sets the heap's overflow flag, which
   makes a zone's next collection full; the bypass test still has to see the store, so here it is
   counted and recorded into the heap's own log of 2²⁰ records, appended lock-free, which the leader
   reads with the workers' (an overflow of it fails the interval as a worker's does). Without it
   every interval of the count-up's scratch heap, which stores through `set_slot` on a thread that
   never registers, would be unverifiable.
2. *A record is the slot's word in its space*, one word naming the holder and the slot; B.4's
   zoning record (the holder, and the slot for a holder of more than 256 slots) is the zone's.
3. *A failure aborts the process*: a panic in the leader would leave the other workers parked in the
   stop. The tests record failures (`SharedHeap::barrier_verify_records_failures`).
4. *Where the site runs inside an accessor*: before a plain or SeqCst store, while the old word is
   in place (the pre-write half's, and the census's, point), after an exchange that took. B.3's
   "after the store" is the compiled sequence's; for the interpreter the store and its records
   complete before the worker's next safepoint, all a stop-the-world reader needs (B.4).
5. *A heap made empty* (`Heap::new`, the count-up's scratch heap) has no snapshot before its first
   collection, which compares nothing (the "without a snapshot" column); a session's heap starts
   from the load's.

**Findings.**

1. *B.4's premise holds over the image suite*: every store of the session's heap comes from a thread
   registered for its slot. The 85 224 stores with no buffer a run are the count-up's scratch
   heap's (none with `--gc-threads 1`, where no count-up runs; the same number at both executors).
   Under a zone the count-up's stores would set the overflow flag at each of its copies, which are
   full collections anyway; Z3 should know it.
2. *B.8's exemption is exercised*: 25 to 36 slots a run changed between two non-references without
   passing the site, the orecs of the versioned protocol; nothing else changed unrecorded.
3. *The log's margin is about 1.5×*: the largest interval held 685 131 records at the reference
   executor, and at 15 workers one worker's log 469 908 in one run and 675 516 in another (the
   stores of an interval fall to whichever worker runs them). A test that stores into more slots
   between two collections without allocating would overflow it, and the interval would fail and
   name itself.
4. The census's store hook moved without a change of count (J.3's hand counts pass), and WS-Z1
   extends its store lines on its own branch.
5. Not in this slice (B.8's last item): `PointerBody::slots`' hardening.

## Implementation notes of slice WS-Z1 (ADR-033 D.1, D.2; 2026-11-18)

**What was built** (measuring builds only; the default build compiles none of it). *The nursery
knob* (`mt_heap::nursery`, in `gc-log` and `gc-census`): `MANYTALK_GC_NURSERY=<size>` places every
collection B_Y = max(N_Y, U) words above the last copy's top (A.8), whatever the heap rule or a
fixed heap says, the ceiling's bound last, the first one B_Y above the load's top; `gc-log` records
B_Y and U. *Zoning's counts in the census* (`mt_heap::gc_census::zones`): each birth record keeps
the collections its object survived and whether an open attempt labelled it; per store a `zstore`
line by the holder's and the value's survivals; per interval between two collections the stores,
B.3's three states and, under each meaning of old, the records B.4 would make (one-entry filter,
buffers of 1 024 words, two words for a holder over 256 slots, a pool of four buffers a worker, a
thread with no worker's buffer apart), the remembered set's distinct records and the slots a minor
collection would read; per collection the words copied, the image's, F, the second survivals, U
(copied again and in all), L_O, the young survivors over 64 Ki words, the old weak objects and
ephemerons with a young referent, and the floating garbage of a second trace from every old
object. The census's store hook takes the slot's index from WS-Z0's store site (its one argument,
a commit of its own, 7a0199e2; the integrator's ruling on question 7). *The soak driver*
(`tools/serve_soak.py`) and its tests. J.3's test (`crates/manytalk/tests/gc_census.rs`) gains
three tests of the new lines. `scripts/check.sh` runs the knob's unit test beside the record's;
`docs/maintain/development.md` lists the knob, the lines and the driver.

**The integrator's rulings, 2026-11-18** (questions sent before any count; each a reading of this
record, the alternative beside):

1. *Survivals at a requested collection*: stage T's age — a collection the threshold or the knob
   placed adds one, a requested one (full under zoning, C.3) sets every unlabelled survivor to "2
   or more" (A.4) and adds one to a labelled one; F and the second survivals are counted at the
   non-requested collections only, and the MiB whose first survival was at a requested collection
   is reported. *Alternative*: one survival at every collection, requested ones too (then q could
   pass 1: a first survival at a request was never in F).
2. *The medium-lifetime sample* is rung 3's sliding window (D.2's "On:" names it). *Alternative*:
   a further sample.
3. *Stage I's "added" for an overflow-forced full collection*: its image MiB, which cancels the
   saving counted at it; the whole MiB beside as the upper bound. *Alternative*: the whole MiB.
4. *The pool of four*: four buffers a worker in all, the one in use among them, so the pool
   overflows at the fourth full buffer of one worker in one interval; each interval's most buffers
   one worker filled is reported, and a record by a thread with no worker's buffer counts as an
   overflow, in its own column. *Alternative*: four spares beside the one in use.
5. *Per second of the mutator's own time*: WS-P9.1's counted readings (rung 11 elapsed less base
   less pauses, rung 10 the loop's elapsed less pauses), WS-P8.0b's grid A3 for rung 3 (an older
   build), the soak's wall seconds. *Alternative*: a timed hold.
6. *R*: WS-P9.1's counted reading (Σ copied ÷ Σ pauses over its three gc-log runs); rung 11 every
   collection, rung 10 the loop's collections and the request after the loop (the setup's left
   out), at `default` for the reference executor and `par` for 15 workers; rung 3 and the soak take
   the counted samples' range at the same executor, both ends shown. *Alternative*: R symbolic.
7. *The slot's index*: one argument added to the census's call inside the store site's `gc-census`
   body, a commit of its own.
8. *The knob's spacing*: B_Y = max(N_Y, U), U reported and where it differed from N_Y.

**The runs.** Every count is in words, stated in MiB. The census runs fix the copy threads at 8
(`MANYTALK_GC_THREADS=8`, as J.3's harness does), so no count-up ran and no scratch heap existed:
every store, record and record without a buffer counted is the session's heap's (a scratch heap's:
none, by construction; WS-Z0 found the count-up's scratch stores, 85 224 a run, all without a
buffer, which these counts leave out), and the break-evens include the session's heap alone. Under
the knob, and under the reference executor's counts (ADR-032 E.7), where collections fall does not
depend on the copy threads, so the counts do not either; at 15 workers under the build's default
the heap rule reads the wall clock, and a census build's slower mutator moves its collections, so
C, today's MiB copied outside requested collections, comes from the gc-log build's runs of the same
commit at the build's default (the count-up's threads), at both executors, the census's own beside.

Readings accepted with them: the floating garbage's trace takes no weak object's or ephemeron's
slot as a root (C.2) and leaves discarded chunks out; stage T's "old" excludes an object an open
attempt labelled at its last collection (A.4); C at 15 workers comes from the gc-log build's runs.

**L_O ÷ B_O, replayed** (D.1; the integrator's word: the exact form): over each knob run's measured
sequence, at each non-requested collection the words that survived a second time are tenured into
the old zone; the old zone's budget is B_O = min(max(B\*, floor), bound − L_O), floor = max(L_O,
initial − L_O) (initial 1 Mi words, the session's), bound half the release machine's default
ceiling; under the reference executor B\* = r̂ κ L_O 39, r̂ the mean over the last three full
intervals of the words tenured per interpreter step (E.7, κ = 0.11); at 15 workers a census build
reads no time, so B\* = 0 and the floor governs. When the tenured words since the last full
collection reach B_O a full collection copies L_O (the image's and the unlabelled twice-survived
words after that collection) and the budget is read again; a requested collection is a full one
(C.3) and restarts it. ρ = the full collections' MiB over the MiB tenured. The floor is B\*'s lower
bound, so ρ is an upper bound on the full copies at the measured q.

**The break-evens' form, as computed** (D.1, every term a count of this slice, a cost of WS-Z2, R,
or arithmetic): s_I\* = (forced full collections' image MiB + the slots the records make minor
collections read, as MiB + the barrier's ns × R) ÷ C, C the MiB the non-requested collections
copied; s_I = the image's MiB at them ÷ C. q\* = (C_today − F − U − X_T) ÷ (F (1 + ρ)), X_T the
barrier's ns × R plus the slots read, C_today the default build's MiB outside requested
collections; q = the second survivals' MiB ÷ F. The barrier's ns: every store at its B.3 state's
cost (the value not young; the holder young), a store into an old holder at the filter's cost when
the one-entry filter dropped it and at a record's (one word or two) otherwise, every hand-in.

**J.3, answered: every hand count held on its first run.** Written at 00:24:23 (the B.3 states'
addition at 00:36:55), before the census ran their samples, except rung 3's knob collections, which
the instrument's smoke run (00:23, 100 000 iterations under 1M) had shown before they were written,
said so in the test: rung 2's store one `zstore` line a holder tenured by the request ("2") and a
young value, stage T's one-entry filter keeping one record of the loop's stores, none of stage I;
rung 10's 2 000 records of two words over 2 000 iterations, four more hand-ins, the pool of four
overflowed at the fourth buffer, 999 more distinct page-slot pairs; rung 3 under
`MANYTALK_GC_NURSERY=1M` 600 words of first survivals and none surviving twice at every knob
collection, one record and 100 slots to read an interval; four more old WeakArrays and Ephemerons
with a young referent and 24 more words floating for four more dead tenured holders; 10 000 more
words of large young survivors for 10 000 more slots. Rung 10's doits are WS-P8.0e's printed texts
byte for byte (the slice's driver compared them), with G.1's request after the loop inserted as
`g10_doit` inserts it.

**Stage T against stage I, q\*_I (the integrator's addition, 2026-11-18, beside D.1's figures and
replacing none).** Today's C copies the image at every collection, so q\* against today mixes stage
I's saving into stage T's. q\*_I solves F + q · F · (1 + ρ) + U + X_T = C_I, with C_I stage I's
copies on the same knob run, at the same N_Y spacing: every survivor that is no image object, at
each non-requested collection (the run's words copied less the image's), plus its overflow-forced
full collections' image MiB, plus X_I (stage I's barrier in MiB at R and the slots its records make
a minor collection read); X_T is stage T's. So q\*_I = (C_I − F − U − X_T) ÷ (F (1 + ρ)), every
input the measured one D.1's q\* takes. A q\*_I above 1 says that stage T copies less than stage I
however many first survivors survive a second time; below 0, that stage T copies more than stage I
even if none does.

**The break-evens beside their measured values** (D.1's figures at the release machine's arm64
costs, WS-Z2's of bf8e1062 read in its hold of 2026-11-18 06:52 and filled by this slice's script;
the x86-64 ones of the administrator's Windows machine, the same commit, in brackets where they
differ; the spread shown lowest–highest over layouts L0 and L1 and, for rung 3 and the soak, over
R's two ends). Stage I at today's spacing: s_I against s_I\*; stage T at each N_Y: q against D.1's
q\* and the integrator's q\*_I. Stage I saves more MiB than it adds where s_I lies above s_I\*,
stage T copies fewer than its comparison where q lies below q\* or q\*_I; "—" where the sample has
no collection that would be minor (T4, T5 and F1 allocate less than 64 MiB; rung 10's 1 GiB has none
at the reference executor at today's spacing).

| sample | executor | stage I, today's spacing: s_I / s_I\* [x86-64] | stage T, 4M: q / q\* / q\*_I [x86-64] | stage T, 16M: q / q\* / q\*_I [x86-64] | stage T, 64M: q / q\* / q\*_I [x86-64] |
|---|---|---|---|---|---|
| S | reference | 0.99 / 0.72–0.74 [0.40–0.44] | 0.28 / 23.66–24.54 / 9.28–9.29 [42.42–44.83 / 9.49–9.70] | 0.40 / 107.35–111.17 / 31.97–32.00 [188.09–199.41 / 32.24–32.37] | 0.00 / 536.17–555.05 / 31.54–31.65 [934.75–991.07 / 32.51–32.82] |
| S | 15 workers | 0.99 / 0.56–0.58 [0.28–0.31] | 0.26 / 30.74–31.60 / 5.59–5.60 [48.87–51.18 / 5.80–6.01] | 0.23 / 85.54–87.82 / 9.03–9.04 [133.83–140.59 / 9.18–9.26] | 0.00 / 769.45–789.78 / 2.17–2.29 [1198.57–1259.16 / 3.22–3.56] |
| T1 | reference | 1.00 / 0.50–0.51 [0.23–0.26] | 0.07 / 203.33–208.24 / 0.03–0.11 [308.36–319.47 / 0.90–1.91] | 0.00 / 1001.37–1025.07 / 0.00 [1507.18–1566.56 / 0.00] | 0.00 / 6537.54–6692.14 / 0.00 [9837.01–10224.39 / 0.00] |
| T1 | 15 workers | 1.00 / 0.43–0.44 [0.20–0.22] | 0.07 / 224.19–228.34 / 0.03–0.10 [312.91–322.24 / 0.81–1.70] | 0.00 / 706.18–718.99 / 0.00 [979.43–1011.51 / 0.00] | 0.00 / 7713.43–7853.09 / 0.00 [10694.20–11044.16 / 0.00] |
| T2 | reference | 0.97 / 0.39–0.40 [0.19–0.23] | 0.51 / 26.14–26.47 / 2.38–2.39 [33.14–34.37 / 2.49–2.62] | 0.53 / 52.94–53.58 / 0.63 [66.41–69.11 / 0.65–0.67] | 0.00 / 198.54–200.90 / 0.00 [248.08–258.11 / 0.00] |
| T2 | 15 workers | 0.97 / 0.41–0.42 [0.20–0.24] | 0.50 / 22.60–22.97 / 2.55–2.56 [30.48–31.82 / 2.70–2.87] | 0.69 / 60.11–61.04 / 0.81–0.82 [79.62–83.50 / 0.85–0.88] | 0.00 / 162.29–164.75 / 0.00 [214.12–224.56 / 0.00] |
| T3 | reference | 1.00 / 0.47–0.48 [0.24–0.29] | 0.16 / 62.87–64.02 / 0.12–0.16 [86.91–92.73 / 0.54–1.02] | 0.03 / 1369.37–1393.45 / -0.26–-0.01 [1871.64–2003.49 / 2.56–5.78] | 0.00 / 18294.01–18612.08 / 0.00 [24917.46–26720.33 / 0.00] |
| T3 | 15 workers | 0.99 / 0.28 [0.14–0.17] | 0.16 / 84.05–84.71 / 0.13–0.15 [97.82–101.12 / 0.39–0.68] | 0.04 / 2535.29–2554.44 / -0.23–-0.00 [2934.83–3039.16 / 2.33–5.26] | 0.00 / 8075.59–8135.84 / 0.00 [9330.27–9671.79 / 0.00] |
| T4 | reference | 0.99 / 0.94–0.95 [0.61–0.64] | 0.45 / 80.13–83.30 / 4.08–4.11 [146.90–153.63 / 4.27–4.31] | 0.91 / 180.19–187.25 / 159.87–159.93 [328.71–343.75 / 160.25–160.29] | 0.00 / — / — |
| T4 | 15 workers | 0.99 / 0.59–0.60 [0.27–0.30] | 0.59 / 87.91–91.13 / 5.15–5.18 [156.03–162.86 / 5.38–5.42] | 0.58 / 119.56–123.92 / 1.44–1.48 [211.16–220.43 / 1.68–1.71] | 0.00 / — / — |
| T5 | reference | 1.00 / 0.60–0.61 [0.28–0.31] | 0.02 / 184.57–191.21 / 0.00–0.03 [326.14–343.37 / 0.37–0.79] | 0.00 / 617.00–638.87 / 0.00 [1082.88–1141.46 / 0.00] | 0.00 / — / — |
| T5 | 15 workers | 1.00 / 0.51–0.52 [0.24–0.27] | 0.05 / 215.00–220.44 / 0.03–0.07 [331.16–345.22 / 0.39–0.79] | 0.00 / 595.99–610.95 / 0.00 [914.88–954.86 / 0.00] | 0.00 / — / — |
| F | reference | 0.84 / 0.39–0.40 [0.19–0.22] | 0.58 / 3.32–3.39 / 4.15–4.16 [4.59–4.74 / 4.19–4.23] | 0.50 / 6.42–6.52 / 1.55–1.56 [8.65–8.94 / 1.59–1.64] | 0.34 / 10.73–10.89 / 0.37–0.38 [14.23–14.74 / 0.41–0.44] |
| F | 15 workers | 0.84 / 0.28 [0.13–0.15] | 0.56 / 1.91–1.96 / 4.84 [2.78–2.88 / 4.86–4.90] | 0.49 / 4.02–4.09 / 1.72 [5.59–5.79 / 1.75–1.79] | 0.34 / 6.79–6.90 / 0.41 [9.22–9.56 / 0.43–0.46] |
| F1 | reference | 0.97 / 0.36–0.37 [0.18–0.21] | 0.16 / 13.61–13.79 / 0.19 [17.27–18.04 / 0.21–0.22] | 0.00 / 103.39–104.62 / 0.00 [129.21–134.83 / 0.00] | 0.00 / — / — |
| F1 | 15 workers | 0.96 / 0.34–0.35 [0.17–0.20] | 0.11 / 12.27–12.42 / 0.14–0.15 [15.34–15.98 / 0.16–0.17] | 0.00 / 106.12–107.29 / 0.00 [130.62–135.95 / 0.00] | 0.00 / — / — |
| r10-128 | reference | 0.08 / 0.02 [0.01–0.02] | 1.00 / 0.26–0.27 / 180.04–180.05 [0.21 / 179.98–179.99] | 0.99 / 0.26–0.28 / 44.54–44.56 [0.22 / 44.49–44.50] | 0.97 / 0.27–0.28 / 10.61–10.62 [0.22 / 10.55–10.56] |
| r10-128 | 15 workers | 0.08 / 0.01 | 1.00 / 2.65–2.67 / 179.99–180.01 [2.59 / 179.92–179.93] | 0.99 / 2.67–2.69 / 44.50–44.52 [2.61 / 44.43–44.44] | 0.97 / 2.70–2.72 / 10.56–10.58 [2.64 / 10.49–10.50] |
| r10-512 | reference | 0.02 / 0.02 [0.01–0.02] | 1.00 / 0.77–0.79 / 1109.88–1109.90 [0.69 / 1109.79–1109.80] | 0.99 / 0.77–0.80 / 276.99–277.01 [0.70 / 276.90–276.91] | 0.97 / 0.79–0.81 / 68.37–68.39 [0.71 / 68.28] |
| r10-512 | 15 workers | 0.02 / 0.01 [0.00–0.01] | 1.00 / 4.75–4.78 / 1109.85–1109.88 [4.67 / 1109.74–1109.75] | 0.99 / 4.77–4.80 / 276.96–276.99 [4.68–4.69 / 276.85–276.86] | 0.97 / 4.82–4.85 / 68.34–68.36 [4.73 / 68.23–68.24] |
| r10-1024 | reference | 0.00 / — | 1.00 / -1.24–-1.21 / 2220.66–2220.69 [-1.31 / 2220.57–2220.58] | 0.99 / -1.24–-1.21 / 555.11–555.14 [-1.32–-1.31 / 555.02–555.03] | 0.97 / -1.24–-1.22 / 137.93–137.95 [-1.32 / 137.84–137.85] |
| r10-1024 | 15 workers | 0.01 / 0.01 [0.00] | 1.00 / 6.67–6.70 / 2220.94–2220.97 [6.58–6.59 / 2220.83–2220.84] | 0.99 / 6.70–6.73 / 555.18–555.21 [6.61 / 555.08–555.09] | 0.97 / 6.76–6.79 / 137.89–137.92 [6.66–6.67 / 137.78–137.80] |
| r3-1 | reference | 0.92 / 0.03–0.05 [0.02–0.05] | 0.00 / -0.76–-0.69 / -0.10–-0.05 [-0.80–-0.72 / -0.15–-0.08] | 0.00 / -0.02–0.25 / -0.45–-0.21 [-0.19–0.13 / -0.65–-0.34] | 0.00 / 2.91–4.01 / -1.82–-0.87 [2.22–3.52 / -2.62–-1.39] |
| r3-1 | 15 workers | 0.92 / 0.00–0.01 | 0.00 / 0.35–0.45 / -0.13–-0.04 [0.30–0.43 / -0.19–-0.07] | 0.00 / 4.43–4.84 / -0.54–-0.19 [4.22–4.73 / -0.78–-0.30] | 0.00 / 20.71–22.36 / -2.19–-0.78 [19.88–21.91 / -3.15–-1.24] |
| r3-8 | reference | 0.61 / 0.03–0.06 [0.02–0.05] | 1.00 / -0.86–-0.84 / 0.90–0.91 [-0.86–-0.85 / 0.88–0.90] | 0.00 / -0.88–-0.85 / -0.05–-0.02 [-0.90–-0.86 / -0.07–-0.04] | 0.00 / -0.53–-0.39 / -0.22–-0.10 [-0.61–-0.45 / -0.32–-0.17] |
| r3-8 | 15 workers | 0.61 / 0.00–0.01 | 1.00 / -0.36–-0.34 / 0.54–0.56 [-0.37–-0.35 / 0.54–0.55] | 0.00 / -0.32–-0.26 / -0.06–-0.02 [-0.34–-0.28 / -0.09–-0.03] | 0.00 / 1.83–2.04 / -0.28–-0.09 [1.72–1.98 / -0.40–-0.15] |
| r3-32 | reference | 0.30 / 0.03–0.05 [0.02–0.05] | 1.00 / -0.83–-0.82 / 6.25–6.26 [-0.84–-0.82 / 6.24–6.25] | 0.99 / -0.83–-0.82 / 0.88–0.89 [-0.84–-0.83 / 0.87–0.88] | 0.00 / -0.86–-0.83 / -0.05–-0.02 [-0.88–-0.84 / -0.07–-0.04] |
| r3-32 | 15 workers | 0.28 / 0.00–0.01 | 1.00 / -0.26–-0.25 / 3.60–3.62 [-0.27–-0.25 / 3.60–3.61] | 0.99 / -0.27–-0.25 / 0.51–0.53 [-0.27–-0.26 / 0.51–0.52] | 0.00 / -0.02–0.03 / -0.06–-0.02 [-0.05–0.02 / -0.09–-0.03] |
| soak | reference | 1.00 / 0.38–0.71 [0.17–0.35] | 0.17 / 594.60–699.69 / 3.39–3.53 [713.69–766.78 / 4.27–6.50] | 0.21 / 273.67–567.80 / 1.79–2.19 [605.83–755.35 / 4.10–9.90] | 0.15 / 786.89–1656.85 / -0.00–1.09 [1766.04–2210.86 / 6.07–21.29] |
| soak | 15 workers | 1.00 / 0.32–0.79 [0.14–0.39] | 0.13 / 427.10–542.02 / 2.82–2.95 [528.15–584.30 / 3.45–5.66] | 0.18 / 181.22–565.48 / 1.55–1.99 [515.73–706.32 / 3.44–9.87] | 0.15 / 685.34–1924.46 / -0.18–1.11 [1760.27–2378.01 / 5.23–23.53] |

**What the counts say** (`crates/mt-conformance/benches/RESULTS.md`, "Zoning's counts", has every
table, the terms of each break-even and the soak's runs):

- *Stage I*: on every counted sample with a collection that would be minor, the image's share s_I
  (0.84 to 1.00 on rung 11; 0.08, 0.02 and 0.01 on rung 10) lies above s_I\* (0.28 to 0.95 [0.13 to
  0.64] on rung 11, the closest T4 at the reference executor, s_I 0.99 against 0.94–0.95; 0.005 to
  0.021 [0.003 to 0.019] on rung 10). The barrier's time dominates s_I\* (S at the reference
  executor, L0: 347 MiB of its 409 [188 of 250], its pool overflows 62 MiB, the records' slots
  0.007 MiB); the records of stage I overflow a worker's pool of four only in S (1 to 5 intervals)
  and T4 (1 of 2 or 3).
- *Stage T against today*: q\* lies above 1 on every rung-11 program and N_Y (1.9 to 18 612 [2.8
  to 26 720]), since today copies the image at every collection; on rung 10, where an Array that
  survives once survives twice (q 0.97 to 1.00), q\* is 0.26 to 0.81 [0.21 to 0.71] at the reference
  executor's 128 and 512 MiB, −1.2 [−1.3] at its 1 GiB (no collection in today's loop) and 2.7 to
  6.8 [2.6 to 6.7] at 15 workers.
- *Stage T against stage I*: at the arm64 costs q lies below q\*_I on S, T2, T4 and F at every N_Y
  (F at 64M the closest: q 0.34 against 0.38–0.41 [0.41–0.46]) and on F1 at 4M; within q\*_I's
  spread for T1 and T5 at 4M (q 0.07 against 0.03–0.11; 0.02 and 0.05 against 0.00–0.07), at or
  above it for T3 at 4M (q 0.16 against 0.12–0.16) and above it for T3 at 16M (q 0.03 and 0.04
  against −0.26 to −0.00 [2.3 to 5.8]); at the x86-64 costs q lay below q\*_I wherever something
  survives twice. q = q\*_I = 0.00 where nothing does (T1 at 16M and 64M, T5 and F1 at 16M, T2 and
  T3 at 64M); on rung 10 q\*_I is 11 to 2 221 [10 to 2 221] (stage I copies the retained heap at
  every minor collection).
- *The pool of four on rung 10 and rung 3*: a holder over 256 slots updated slot by slot (a page of
  1 000 slots; the window of 1 008 to 32 264) takes a two-word record a store, past what four
  buffers of 1 024 words hold in every interval at every N_Y and at today's spacing, so stage T's
  every minor collection there would be a full one (A.3). D.1's q\* does not count it; the interval
  table counts those collections beside it.
- *Small counts*: no record anywhere came from a thread without a worker's buffer; U at most 613
  words at one collection, all at requested ones, so B_Y never passed N_Y; large young survivors
  1.00 and 1.07 MiB in S at 4M only; old weak objects and ephemerons with a young referent in S
  only (at most two and one at a collection, stage T's); floating garbage at most 5.9 MiB on F,
  1.23 on S, 8.0 on rung 3's 8 MiB window at 15 workers and 64M.
- *The soak*: s_I 1.00 against 0.32–0.79 [0.14–0.39], q 0.13–0.21 against q\*_I −0.18–3.53
  [3.4–23.5], whose spread over R's two ends includes q at 64M; it served 1 087 to
  3 133 requests a run in ten minutes under the census build, against 17 287 and 17 538 under the
  gc-log build.

**Departures and choices.**

- *The runs' pause*: at the integrator's word (WS-Z2's hold, which then could not start for the
  administrator's system processes) the slice's driver started no run from 01:01 to 01:23; the five
  runs in flight finished, and the seconds its record gives them include the pause (no count depends
  on time but at 15 workers under the default, whose C comes from the gc-log runs).
- *A first start* of the census runs (00:39 on a6e1cf97) was stopped by the slice two minutes in, by
  its exact pids, to add B.3's state counters (299b484a), and its records discarded; the hand count
  of the counters was written before they ran.
- *The soak is bound by time*: its workload follows the build's speed (above), so its C today is the
  census build's own default run's; its shares compare across runs, its totals do not.
- *Rung 3's doits* are `gc_costs`' `ladder_doit` text as its source writes it, replicated by the
  slice's driver; rung 10's were compared with WS-P8.0e's printed doits, byte for byte.
- *C at the reference executor*: the gc-log build's equals the census's own to the word on every
  sample but S (579.5 against 566.5 MiB) and T2 (127.8 against 115.4), whose tests read the clock;
  D.1's q\* takes the gc-log build's.
- *The default build*: `__TEXT,__text` of 299b484a's shipped `manytalk` is the base's (main
  4d9b863b, WS-Z0's store site) byte for byte, f79079db… for both, built from archives at paths of
  the same length.

**Findings.**

- *The measured q splits by lifetime, not by sample*: wherever an object outlives two intervals
  (rung 10's churned Arrays; rung 3's window longer than two N_Y) q is 0.97 to 1.00; where nothing
  does (rung 11's tests at 16M and 64M, the soak) q is 0.00 to 0.21, F's compiler output in between
  (0.34 to 0.58).
- *B.4's pool of four does not hold a large old array updated slot by slot*: the counted rung 10
  and rung 3 overflow it in every interval. A per-slot record of a large holder is ADR-033's choice
  for the minor collection's reading (B.4); the count says what it costs in buffers.
- *Requested collections tenure most of S's survivors*: at 64M S's knob collections find nothing
  surviving a second time (q 0.00), since its 128 requested collections between them tenure every
  survivor (ruling 1); 0.6 to 2.1 MiB first survived at a request.
- *The census's rustdoc under `gc-census`* fails on an intra-doc link of WS-P8.1a's
  (`versioned_load` names the private `load`); no gate builds that documentation, and it is left as
  it is.

## Implementation notes of slice WS-Z2 (ADR-033 D.3, 2026-11-18)

**Built:** parts z and s of `spikes/gc-barrier` (`src/zone.rs`, `analyse_z.py`), in part A's form:
tight loops, `black_box`, every state of a form the same machine code, layouts L0 and L1, medians of
five runs, each binary from a `git archive` with its SHA-256. The site of B: the store, B.3's
filter, B.4's out-of-line path through the thread-local (one word, or two for a holder of more than
256 slots; the one-entry filter; the hand-in to the heap's lock-free stack and the slot's pool of
four); the filter's two orders and one comparison; without the one-entry filter; the context in a
register (B.7); a conditional card mark (512-byte cards), a checked one and an unconditional one;
the combined site (B.6); the hand-in alone; k threads storing into neighbouring holders. Nothing of
it ships. Read on the release machine (hold H1, 2026-11-18 06:52 to 06:56, its quiet start found
after 6.5 h of waiting) and on the administrator's Windows machine (x86-64, two jobs of the
integrator's, 2026-11-18 00:21 and 00:32, every run unmarked at 1 %); the first also read WS-P8.3's
parts A and B, never read on x86-64 before. The rows are in the spike's `RESULTS.md` sections 12 and
13, the costs D.1 reads in its `zcosts.tsv` (a row per cost, machine and layout, with the range of
the runs).

**The costs D.1 reads** (ns; a store's against the loop without a barrier, a record's over the store
the filter lets pass, its hand-in amortised in it; medians of five runs):

| Cost (ADR-033 D.1's terms) | arm64 L0 | arm64 L1 | x86-64 L0 | x86-64 L1 | unit |
|---|---:|---:|---:|---:|---|
| the loop's own store, no barrier (for scale) | 0.341 | 0.342 | 0.457 | 0.457 | ns/store |
| a store through the site, the value not young | +0.317 | +0.326 | +0.130 | +0.131 | ns/store |
| a store through the site, a young value into a young holder | +0.316 | +0.318 | +0.289 | +0.201 | ns/store |
| a store through the site, recorded (one word, hand-in amortised) | +1.627 | +1.844 | +1.293 | +1.322 | ns/store |
| a record: recorded less holder young | +1.316 | +1.522 | +1.004 | +1.121 | ns/record |
| a record of two words (holder of more than 256 slots) | +1.548 | +1.759 | +2.448 | +2.373 | ns/record |
| a record less its amortised hand-in (1/1 023) | +1.312 | +1.518 | +0.999 | +1.116 | ns/record |
| a hand-in (batch p50 / 64) | 3.906 | 3.906 | 5.477 | 5.477 | ns/hand-in |
| the thread-local's lookup: through it less context in a register | +0.107 | +0.283 | -0.015 | +0.010 | ns/record |
| repeated stores into one old slot, one-entry filter (a store) | +1.568 | +1.783 | +0.951 | +1.041 | ns/store |
| the same without the filter, each appends (a record) | +1.502 | +1.291 | +0.908 | +0.978 | ns/record |
| the marking flag's test alone, clear | +0.144 | +0.019 | +0.045 | +0.044 | ns/store |
| the combined site, flag clear, holder young | +0.350 | +0.349 | +0.255 | +0.471 | ns/store |
| the combined site, recorded | +1.856 | +1.853 | +1.446 | +1.514 | ns/store |
| conditional card mark, a card stored | +0.328 | +0.332 | +0.268 | +0.266 | ns/store |
| checked card mark | +0.400 | +0.396 | +0.274 | +0.273 | ns/store |
| unconditional card mark | +0.087 | +0.083 | +0.106 | +0.101 | ns/store |

**Answered here.**

- *B.3, "which instruction sequence prices lowest"*: on the release machine the two tests compile to
  one branch (`ccmp`) in either order and price alike, +0.32 ns a store in both states that return
  inline; the predicate as one comparison (`value zone < holder zone`, exact while offsets stay
  below four strides, A.2) +0.29. On x86-64 they compile to two branches, the value's test first in
  either order (the compiler's choice): +0.13 when the value is not young, +0.20 to +0.29 when the
  holder is young (the layouts swap the two orders' figures on identical code); the one comparison
  +0.255 in both states. So on the release machine the one comparison prices lowest by 0.03 ns; on
  x86-64 the two-branch form does for a value that is not young, and neither clearly for a young
  holder.
- *Question 14 and B.4, the record with the thread-local's lookup*: a store that records costs +1.63
  (L0) and +1.84 (L1) ns on the release machine and +1.29 and +1.32 on x86-64; over the store the
  filter lets pass, a record +1.32 and +1.52, and +1.00 and +1.12. The thread-local's lookup, the
  record through it less the same record with the context passed in a register (B.7), is +0.11 and
  +0.28 ns on the release machine, a call through macOS's thread-local descriptor, and nothing
  measurable on x86-64 (−0.015 and +0.010), three loads. A two-word record costs +0.23 ns more than
  a one-word one on the release machine; on x86-64 the B.4 lane reads +1.45 more but its twins
  +0.25, the scatter of a placement effect whose cause is not established. A hand-in costs 3.9 ns
  and 5.5 ns alone, into an uncontended stack. The one-entry filter's compare is within the layouts'
  reach on a miss; on repeated stores into one old slot it saves the appends (x86-64: 0.24 ns a
  store; on the release machine the layouts disagree, −0.25 and +0.17).
- *D.3, card bytes against per-worker records when cores share lines*: card bytes cost as their
  lines are shared. On x86-64 the conditional and unconditional marks rise from +0.26 and +0.12 ns a
  store at one thread to +3.3 at 8 threads, +7 at 15, +16 at 32 and +22 at 63; on the release
  machine to +0.7 and +0.8 at 4 threads on one cluster's cores, +0.3 to +0.4 at 8 and 15 over both
  clusters. A checked mark, which stores a card once, stays at +0.3 to +2.6 (x86-64) and +0.4 (the
  release machine). Per-worker records share no line but the heap's one stack of full buffers: with
  a stack of each thread's own (`g-rec-own`) a store that records reads +1.2 to +2.2 ns at 1 to 63
  threads on x86-64 and +1.6 to +2.1 at 1 to 15 on the release machine; B.4's one stack adds +0.36
  to +0.49 at 15 threads on both machines and +8 and +27 at 32 and 63 on x86-64, where every store
  records and the threads fill their buffers in lockstep, so that their hand-ins meet at the stack's
  head. That is a reading of the spike's shape; any change to B.4 is this record's and the
  administrator's.

**Departures and choices.**

1. *The holder's offset* is computed from the holder's address, one `sub` the real accessor, which
   holds `off` already (B.2), does not pay; the value's is the contract's.
2. *A stand-in for the stop's drain*: the record lanes run millions of records, so a slot whose pool
   is empty takes back the buffers it handed in, without popping the stack: the stack sees only the
   mutators' pushes, as between two stops. The hand-in alone is read in batches of 64 from a pool of
   64, the drain between batches untimed.
3. *Beside D.3*: a checked card mark (`ck`: the card loaded, stored only when clean, the usual
   answer to shared card lines), records with a stack of each thread's own (`g-rec-own`, added after
   the first x86-64 job to test whether the heap's one stack explained the records' cost at 32 and
   63 threads; the integrator ran a second job for it), k = 4 and 15 on x86-64 and k = 8 on the
   release machine beside D.3's, so that both machines share k.
4. *The spike's Windows build*: the repository's `.cargo/config.toml` sets `rustflags` for the
   Windows targets, which take precedence over the spike's `[build]` table, so its loop-unrolling
   setting was dropped on Windows; the spike's config now repeats it in both Windows targets' tables
   (cargo joins the arrays). Three lints of WS-P8.3's measured code are allowed rather than the code
   changed, so that `cargo clippy -D warnings` passes for macOS and both Windows targets.
5. *x86-64's clock* is the time-stamp counter between `lfence`s, its unit calibrated as on arm64; on
   the administrator's Windows machine its value moves in steps of 32 ticks (10.0 ns), which sets
   the resolution of a single reading there. Windows reports the core number
   (`GetCurrentProcessorNumber`).
6. *L1 on x86-64* is `-C metadata=placement-1`, checked to move the store loops within their 4 KiB
   page in the linker's map files of twin builds with `/MAP` (11 of 11, both jobs); on the release
   machine with `nm` (11 of 11 within their 16 KiB page).

**Findings.**

- *The quiet start on the release machine* took 6.5 h: the administrator's system processes and the
  other slices' work kept the Mac above 5 % from 00:21 to 06:52, through three starts of the driver
  (the first stopped by the slice in its wait to rebuild for `g-rec-own`, the second ended by its
  wrapper's own two-hour limit, the third with the integrator's leave until 07:00). WS-Z1 paused its
  runs for it. Every try of the hold was marked by its reading after it (5.9 to 9.9 %), none by the
  one before, as in WS-P8.3's hold: reported, not cleared.
- *B.10's derived inline cost* (+0.13 to +0.17 ns a store, two tests at most, from WS-P8.3's
  single-test forms) reads +0.32 on the release machine for the two tests with the holder's offset
  and +0.13 to +0.29 on x86-64; a record +1.3 to +1.5 and +1.0 to +1.1 ns over the passed store, not
  B.10's 2.0 (WS-P8.3's batch figure of another record).
- *WS-Z1's break-evens* now carry the release machine's costs, the x86-64 ones beside them
  (`crates/mt-conformance/benches/RESULTS.md`, "Zoning's counts", and WS-Z1's notes above; a commit
  of its own, at the integrator's word). At those costs s_I\* is 0.28 to 0.95 on rung 11 (0.13 to
  0.64 at x86-64's), T4 at the reference executor the closest to its s_I (0.94–0.95 against 0.99).
- *x86-64's single readings* resolve 10.0 ns: the administrator's Windows machine's time-stamp
  counter moves in steps of 32 ticks of 0.313 ns.
- *WS-P8.3's parts A and B on x86-64* (the spike's `RESULTS.md` section 13): the cheap tests cost
  about what they cost on arm64 (ADR-030 J.3's figures K +0.101 and H +0.102 ns a store against
  arm64's +0.155 and +0.167), the recorded states a third of arm64's, a fence or a compare-and-swap
  +3.2 to +3.4 ns.

## Implementation notes of slice WS-Z3a (ADR-033 A, B.3, B.4, C, D.4; 2026-11-18)

On branch `ws-z3a` from main 5369a32e (the administrator, 2026-11-18 09:33: "Please continue with
stage I as you suggested, then stage T.", D114), on the release machine; a prototype on a branch
that never merges, for WS-Z3r's readings, WS-Z3b's stage T continuing on it. No reading was taken
(D.4: they are WS-Z3r's); the counts below are the checks' own.

**What was built.**

- *The feature and the zoned heap* (D.4): `mt-heap`'s and `manytalk`'s feature `zones` compiles the
  store site's body; `HeapConfig::zoned` makes a heap of two zones, `false` by default — the
  library's heaps, the image builder's, the count-up's scratch heap (moved to `base +
  4·SPACE_STRIDE`, A.2) —, set by `manytalk`'s session under the feature. `mt_heap::ZONES` says
  whether a build can make one: the feature or `mt-heap`'s own tests, never Windows, whose two
  targets compile the code with zoning off (D.4). Without the feature nothing records and the
  copy is the zone-aware one with one zone (below).
- *Where the zones lie* (A.2): `SharedHeap::spaces` holds four semispaces, the young zone's at
  `base` and `base + SPACE_STRIDE`, the old zone's two strides higher (empty, reserving nothing,
  in a heap of one zone); `locate` masks `& 3` with a bound of four strides. Each zone has its own
  active index, chunk table and `IdTable` (A.6, C.5; `mt_heap::zones::Zones`, boxed). The
  structure is `repr(C)` on every platform now: with 128 bytes of semispaces the compiler's layout
  put `active` past an acquire load's reach
  (`the_allocation_paths_fields_stay_within_a_loads_offset`).
- *The site engaged* (B.3, B.4; `mt_heap::zones`): after the store site's two shifts and two
  branches the out-of-line path appends the record — the holder's address, or for a holder of more
  than 256 slots the holder with its low bit set and the slot as its word's offset —, unless it
  equals the buffer's last (the one-entry filter), to the worker's buffer of 1 024 words, four a
  worker in all (WS-Z1's ruling 4), allocated at attach in its `WorkerSlot`; a full buffer goes to
  the heap's lock-free stack and the next one is taken; with none left, or from a thread whose
  thread-local names no slot of the heap or a slot another thread registered, the overflow flag.
  The thread-local is set in `Heap::register_idle_thread` alone and cleared at detach; a detach
  hands the partial buffer to the stack. The path allocates nothing, takes no lock, reaches no
  safepoint.
- *Minor and full collections* (A.3, A.5, A.6; `SharedHeap::collect_zoned`): one copy in one stop
  of the handshake, on ADR-032's job made zone-aware (`gc_par`): a `Plan` names each zone's
  from-space — none for a zone not collected, whose references `fwd` leaves as they are — and
  destination, scan items and waiters name their space by a global word number (`space::global`),
  a thread keeps an open chunk per destination zone. A minor collection copies the young zone
  within itself, its roots every holder (told `Visit::Young`) and then the remembered set's records,
  traced on the leader; a full one copies both zones, each within itself (stage I), the records
  dropped. Its kind is decided by the leader in the stop (`zone_kind`): an allocation's and a
  requested young collection are minor unless the overflow flag, the old zone past its threshold
  at the last minor collection's end, a request a minor collection left unfit, the tag budget near
  its end (the authority's hooks' `wants_full`: a census awaited and fewer than 2²⁰ tags available,
  C.5) or, for C.3's candidate, A.8's headroom makes it full. A.6's restricted steps: the young
  zone's chunks joined (and a tenure's appended to the old zone's table), the symbol table neither
  weak nor compacted, young weak objects and ephemerons as before and a recorded old one through the
  weak policy, the weak pass and the fixpoint (C.2), the young `IdTable` rebuilt and a tenured
  object's entry moved to the old one, no tag census, the method and operation caches emptied of
  the entries holding a young oop alone (`MethodCache::flush`, `OperationCache::flush`, under
  `Visit::Young`), a recorded slot into a discarded chunk cleared through `fwd`. Thread counts per
  kind (A.5): L the last collection of the same kind's copied words.
- *B.4's postcondition*: every collection's writers record into their copying thread's list, merged
  at the join, the result the remembered set until the next stop — the scan of a copied old or
  tenured object and an old ephemeron's slots (writers 1, 4: `Job::forward` of a zone-1 slot that
  lands young), a record's own slot (2), the weak pass (3), the symbol table's compaction (5);
  clearing a discarded slot records none (6).
- *The old zone's compaction* (E.3, ADR-034 D.1): a full collection whose method `--gc-compact`
  makes `compact` (`method_for`) traces once — the young zone copied within itself, nothing
  tenured, the old zone marked where it lies by the job (`mark_old`: a bit per word claimed by an
  atomic or, a deferred key's waiters released and its H1 written back by the claim's winner) —
  then on the leader every reference into the old zone is mapped (the old objects', the young
  survivors', the heap's own roots, every holder in a second visit, `Visit::Rewrite`, the runtime's
  ephemeron roots, the records) and each marked object slid down in address order; no flip, one
  chunk from the base, the old `IdTable` rekeyed.
- *The save and the load* (A.7): the save's collection is a full one at one thread that tenures
  every survivor (no label exists at a save: `Heap::save` refuses an undecided chunk, A7), so the
  image is the old zone's chunks, its base the old semispace's, the pairs both tables'; the load
  relocates into the old zone's active semispace at one thread and leaves the young zone and the
  remembered set empty (B.5's range form records nothing). Image format 1, bytecode 2 and layout 10
  unchanged.
- *A.8*: the young zone keeps E's rule on its own readings, the old zone's live words left room
  under a ceiling or a fixed heap (both zones' live words count, the image's included); the old
  zone's threshold is L_O after the last full collection with E.2's floor above it, the words
  tenured since counted by the copy; the old zone's idle semispace touched ahead between rounds up
  to its next copy's extent after a full collection and after a minor one that tenured past its
  mark, its pages above it given back by E.3's trigger on its readings (`plan_old_pages`); A.8's
  headroom for C.3's candidate.
- *C.3's requested stages*: `RuntimeDiagnostics collectYoungGarbage`, `collectYoungGarbageTenuring`
  (the candidate, on the branch) and `zones` (primitives `collectYoungGarbage`,
  `collectYoungGarbageTenuring`, `zoneStats`; their `corpus/PRIMITIVES.md` rows, the class comment,
  `InspectorPrimitivesTest`), diagnostics as `collectGarbage` is; with one zone both are full
  collections. `collectGarbage` and the test runner's stay full. GC stress's minor form:
  `MANYTALK_GC_STRESS_MINOR=N`.
- *Diagnostics*: `gc-log`'s record of a zoned collection carries `zone=minor|full`, `forced=`,
  `overflowed=`, `records=`, `remembered=`, `tenured_words=` and each zone's live words, a request's
  cause `young` or `young-tenuring`; `GcStats::last_live_words` is both zones' live words;
  `MANYTALK_ZONES_REPORT` has `manytalk` report the zoned collections and the verifiers' work.

**The checks of D.4.**

| Check (D.4) | Where | Result |
|---|---|---|
| The image suite under both executors, zoned | `manytalk --features zones,barrier-verify,heap-verify` (`target/zones`) over the suite, `scripts/check.sh`'s quiet tail | 1 860 tests, 1 730 passed, 0 failed, 130 skipped in each run, as the build of one zone: the reference executor (35.9 s) and 15 workers (36.8 s) under the minor form, 15 workers under the full form and `--gc-compact always` (45.7 s); the default binary's suite took 28.1 s and 29.3 s in the same `scripts/check.sh` |
| GC stress in both forms | the same binary: `MANYTALK_GC_STRESS_MINOR=10000` under the reference executor and at 15 workers, `MANYTALK_GC_STRESS=10000` at 15 workers under `--gc-compact always` (check.sh); before it the full form under the reference executor | the minor form: 1 026 minor and 134 full collections under the reference executor (2 full ones forced by an overflow), 1 002 and 131 at 15 workers (2); the full form at 15 workers under `always`: 1 134 full collections, every one compacting the old zone, and the two young requests of `InspectorPrimitivesTest` minor; all passed |
| A worker detached in the middle of an interval (B.4) | `zone_tests::a_worker_detached_mid_interval_hands_its_buffer_in`: two handles attached on one thread, one moved, registered there, storing young references into old holders and detaching; and N1's other half, `…a_slot_another_thread_registered_since_has_no_buffer` | each thread appended to its own slot's buffer, the partial buffer handed in, the next minor collection's verifier passed and the objects kept; a store on a thread whose slot another thread registered since set the overflow flag, the next collection full |
| `barrier-verify` (B.8) | every zoned run above, each interval compared over both zones' active semispaces (the records' global word numbers) | no store bypassed the site: 1 167 and 1 146 intervals verified (620 and 606 million oop slots compared, 983 450 and 917 375 changed with a record, 32 and 28 between two non-references) in the minor form, 1 143 under `always`; the largest worker log 724 819 of 2²⁰; 85 224 stores with no buffer, the count-up's scratch heap's as in WS-Z0's runs |
| The remembered-set verifier at each minor collection's start | `zone_verify::verify_remembered`, every minor collection of the tests and of the `heap-verify` runs | every minor collection verified: 1 026 under the reference executor (137 862 old slots into the young zone found, each with a record), 1 002 at 15 workers (135 037); no fault; and every minor collection of the zone tests |
| The heap verifier after each collection, extended to the young zone | `verify::verify_heap` over both zones' active semispaces, chunk tables and `IdTable`s, after every zoned collection of the tests and the runs | no fault |
| ADR-032 G.4's oracle extended to minor collections, kept for full ones | `zone_verify::minor_oracle_mark` and `…_check` around every minor collection; `copy_tests` (`Copier` against the copy of one zone) unchanged; `zoned_collections_keep_what_one_zone_keeps_at_every_thread_count` (the copy tests' heap built twice, one zoned: a tenure, three rounds of stores and minor collections, two full collections, at 1, 4, 8 and 15 threads) and `a_compacting_full_collection_slides_the_old_zone…` | every young object the whole trace reached was kept: 3 066 866 in the reference executor's minor-form run, 2 866 644 at 15 workers; the zoned heap's full collections equal one zone's at every thread count (the graph up to isomorphism, the live words, each object's ID, and over the sequence the weak slots, ephemerons and discarded references cleared), compacting ones too |
| The seeded defects | `zone_tests`: each writer of B.4's list dropping its records (`zones::Writer`, a test switch), a mutator's record dropped, a detach that loses its buffer, a record not traced as a root | each caught by its named verifier, a test expecting its panic: the remembered-set verifier at the next minor collection's start for writer 1's record dropped (a full collection's scan, `a_scans_record_dropped…`, and a tenure's, `a_tenured_scans_record_dropped…`), writer 2's (`a_records_own_slot_dropped…`), writer 3's (`the_weak_passs_record_dropped…`), writer 4's (`the_fixpoints_record_dropped…`), writer 5's (`the_symbol_tables_record_dropped…`), a mutator's (`a_mutators_record_dropped…`) and a detach that loses its buffer (`a_detach_that_loses_its_buffer…`); the oracle for a record not traced as a root (`a_record_not_traced_as_a_root…`), the young object it alone kept dropped. The writers' fixture without a defect passes (`the_weak_pass_the_fixpoint_and_the_symbol_table_record_their_old_slots`) |
| The determinism test of C.4 | `zone_tests::zoned_collections_fall_alike_at_every_thread_count` (the kind, live words, records left, words tenured and old live words of every collection alike at 1, 4, 8 and 15 threads); `tools/gc_checks.py determinism` with a zoned record's kind, records and words tenured compared, over the stage gates' interleaving rows, seeds 1..300 at one thread twice, 15 threads and the count-up | passed: the unit test at every count; `gc_checks` with the zoned `gc-log` build (`zones,gc-log`), every seed repeated at one thread and alike at 15 threads and under the count-up — under GC stress's minor form (`--stress-minor 1000`, the tool's new option) 13 924 collections, under `--heap-fixed 16M` 600, under the full form (`--stress 1000`) 13 972, 18 900 checkpoint traces each |
| The stage gates at 300 seeds | `scripts/stage8-gate.sh --seeds 300 --no-build` (stages 6 to 8 inside) over the zoned binaries (`target/release`, `target/fi`, `target/l0t`, each with `zones`) | all three passed (11:03 to 12:14, under the measuring lock, the rehearsal's form, no matrix written): the soaks over seeds 1..300 at 15 workers — the flag off 903 passed of 1 033 (130 skipped), restricted Level 0 951, broad 986, 0 failed each; the fault-injection soaks 235, 235 and 237 —, the interleaving rows (152 tests, broad 84), GC stress under each form, one worker, the workloads, the trace check, the differential checks, the Rust rows, the exit tests and the model checks, every stage plan; every test of stages 1 to 8 ran 300 seeds |

**Departures.**

1. *The oracle of minor collections is a mark, not `Copier`* (D.4: "`Copier` run on a copy of the
   same heap at the same point"). `Copier` copies one space; the oracle (`zone_verify.rs`) is a
   whole trace of the same heap at the same point — every root holder read once (`Visit::Read`),
   the weak policy's treatments, the ephemerons' fixpoint, the runtime's ephemeron roots, the
   symbol table weak, a discarded chunk's objects never reached — and states the same property:
   every young object it reaches was kept. G.4's oracle is kept for full collections where it
   stands, `Copier` against the parallel copy of one zone (`copy_tests`), and a zoned heap's full
   collections are compared with that copy's (`zoned_collections_keep_what_one_zone_keeps…`).
2. *The old zone reserves as the young zone does* (A.8: "in stage I … the old zone the image's
   words with their tails"): the save's collection tenures the whole heap into it and C.3's
   candidate tenures above its top, which an image-sized reservation cannot hold; a reservation is
   address space, touched as used.
3. *The old zone's budget is E.2's floor* (L_O and `initial − L_O`) under the bound: its B\* (the
   rate of words tenured over its full intervals) is not read in stage I, where only C.3's candidate
   and the save tenure; stage T reads it (WS-Z3b).
4. *An old weak object or ephemeron is settled whole*: a record of one of its slots sends the
   object to the weak policy and the weak pass or the fixpoint, every slot treated (C.2 names the
   recorded slots).
5. *The records are traced on the leader*, as roots after the holders (A.6: "as work items"); the
   scan they start is the job's, in parallel.
6. *The old zone's slide is serial*, on the leader after the parallel mark (ADR-034 A.4's slide is
   parallel; WS-RC1's `compact` serves one space): a reference into an unmarked old object found
   while mapping aborts, as A.9 asks. Its roots' two visits are the copy's and `Visit::Rewrite`;
   ADR-034 A.5's records of the two visits are not compared here (the first visit rewrites the
   young oops it is handed).
7. *The records' encoding*: one word for a holder, two for a holder of more than 256 slots as B.4
   says, the slot named by its word's offset in the holder (its index plus the header words).
8. *The census* (`gc-census`, WS-Z1's instrument of one zone) is not taken by a zoned collection;
   the measuring builds `gc-log` and `gc-census` compile with the feature, the census's hooks not
   called by `collect_zoned`.
9. *`SharedHeap` is `repr(C)` on every platform* (above).

**Findings.**

- *A.1 to C hold as written for stage I*: no obligation failed, no serial step resisted being
  restricted, the buffers are owned as B.4 says (every store of the session's zoned heap came from a
  registered thread: the zoned runs' unbuffered stores were the count-up's scratch heap's alone,
  which has one zone and records nothing). Nothing needed the integrator's options.
- *The pool of four overflowed in the image suite's minor form* (two full collections an overflow
  forced in each minor-form run of about 1 000 collections): a worker filled four buffers in one
  interval of 10 000 allocations, and the next collection ran full as B.4 says.
- *The suite's GC stress in its full form makes every collection full*: the stress collections are
  requested ones, which stay full (C.3), so the minor form is what exercises minor collections and
  the remembered set; check.sh runs both.
- *A card-mark path for large holders can be added beside the buffers* (the integrator's note on
  B.4's amendment for WS-Z3b): `zones::record` already branches on a holder of more than 256 slots,
  where a card byte could be set instead of a two-word record, and the drain is the one place that
  would read the cards.
- *`SharedHeap`'s layout*: four semispaces moved `active` past an acquire load's reach under the
  compiler's layout; `repr(C)` keeps it at 128 (224 on Windows' reservation arm), the allocation
  path's loads as before.
- *Rustdoc and lints*: the zone-aware copy keeps the copy of one zone's text where it can (a heap of
  one zone has `froms[1]` empty and numbers zone 0 plainly), but a scan item now names its holder,
  so the copy's code is not the base's; WS-Z3r reads the zoned build against main (D.4), never this
  branch's build of one zone.

## Implementation notes of slice WS-Z3b (ADR-033 A.4, A.8, B.4 as amended by D115, C; 2026-11-18)

On branch `ws-z3a`, continuing WS-Z3a (accepted 2026-11-18), on the release machine: the
independent review's fixes first, then D115's cards (B.4 as amended, its text brought onto the
branch), then stage T. A prototype on a branch that never merges; no reading was taken (D.4).

**The review's fixes** (the review of WS-Z3a, 2026-11-18 12:49; each with a test that failed before
it, committed before the cards).

1. *M1, the caches' flush*: `MethodCache::flush` and the operation cache's do nothing under
   `Visit::Read` and `Visit::Mark` (the oracle's visit, a compaction's first, a save's
   enumeration), empty everything under `Copy` and `Rewrite` and in part under `Young`, so that a
   verified minor collection's partial flush is the one that runs shipped
   (`send::tests::the_cache_flushes_by_the_visit`: no young oop in a kept entry, the Level 0 bytes
   with them). `scripts/check.sh` builds the zoned binary with no verifier into
   `target/zones-only` and runs the image suite under it, both executors, in GC stress's minor form.
2. *M2, a forced full collection's thread count*: `Heap::lead` plans the zoned collection's kind
   (`SharedHeap::plan_zone_kind`: the overflow flag as it stands, the old zone's threshold, the tag
   budget, the candidate's headroom) before it wakes the copy threads and again once the world is
   stopped, and `collection_threads` reads L of the planned kind, so a collection a trigger makes
   full is counted and woken as a full one
   (`a_collection_the_overflow_flag_makes_full_takes_a_full_collections_thread_count`, after the
   review's test: 8 threads where it took 1).
3. *m3, the records as work items* (A.6; WS-Z3a's departure 5 ended): `Work::Records(a, b)`, 64
   records an item, split for idle threads like a slot range, in a phase of their own after the
   roots' scan, timed as `records_ns` in `gc-log`'s `ParLog` apart from `roots_ns`; an old weak
   object or ephemeron two threads find is settled once (`seen_old`). `ZoneStats` counts the
   threads that traced records and the records they traced
   (`the_records_are_traced_as_work_items_of_the_job`, at 1, 4, 8 and 15 threads).
4. *m4, the candidate's headroom on counts* (C.4): the words that may tenure are the young zone's
   live words after the last collection and the words carved since, less those of labelled chunks;
   they fit when the old zone's live words (the last full collection's and those tenured since,
   counted by the copy), they and an allowance of 16 copy chunks for each collection into the old
   zone since the last full one, that one's and this one's lie within its reservation — a count of
   collections, never a thread count or a top —, and under a ceiling or a fixed heap the two zones'
   live words with them within the bound. The old zone's top and the words within its reservation
   stay as a safety net. `the_candidates_headroom_falls_alike_at_every_thread_count_near_its_bound`
   (a heap with no ceiling, the candidates' kinds, the words tenured and the old zone's live words
   at 1, 4, 8 and 15 threads) differed at 4 threads before. *The allowance and the bound were
   corrected by the second review's fixes below.*
5. *n5, the writers' seeded defects*: `zones::Writer` names the paths — `Copied` (writer 1, a full
   collection's scan of an old object), `Tenured` (writer 1, a tenured object's scan), `Record`
   (2), `WeakPass` and `StrongWeak` (3), `Fixpoint` (4, an ephemeron settled at once) and
   `Deferred` (4, one released when its key is copied: it now forwards its slots at once, holding
   no claim, instead of pushing them as work), `Symbols` (5), `Mutator` and `RecordRoot`; the
   writers' fixture gains a weak object the policy holds strongly and two old ephemerons whose
   first is deferred, and each path has its seeded defect, the deferred one's new (it did not panic
   before).
6. *n6, a save that cannot fit*: a save whose survivors the old zone's reservation cannot hold
   (its from-space's and the young zone's carved words) copies each zone within itself and answers
   `ImageError::OutOfMemory` (`a_zoned_save_the_old_zone_cannot_hold_answers_out_of_memory`; the
   copy panicked before).
7. *n7, departure 4's cost, for WS-Z3r*: a minor collection that finds a record of an old weak
   object or ephemeron settles the whole object — its weak pass or its fixpoint reads every slot —,
   and the object is recorded again at every minor collection while one of its slots still refers
   into the young zone (writers 3 and 4). So an old weak table of n slots with one young referent
   costs O(n) a minor collection for as long as that referent stays young: in stage I until a full
   collection, in stage T until it tenures at its second survival. C.2's per-slot form would read
   the recorded slots alone; WS-Z3r reads it where a program keeps a large old weak collection (the
   runtime's allocation-weak tables). D115's cards leave it as it is: a large weak object's card
   record still settles the object whole.

**The second review's fixes** (the integrator's review of WS-Z3b, 2026-11-18 17:01, its
dispositions 17:05; each of 1, 2, 3 and 5 with a test that failed on the code before it).

1. *M, the tails' allowance and the forced collections' triggers*: 16 copy chunks a tenuring
   collection made stage T's held heaps run full by a count of tenures. The allowance is now the
   copy's worst case at the build's thread cap (`SharedHeap::copy_tails_at_cap`): the last chunk of
   each thread that copies into the old zone, no more threads than `MAX_COPY_THREADS` and than the
   objects copied (a header's words each), each the copy's chunk at that count
   (`gc_par::lane_chunk_words`, which shrinks as the threads grow, so that the bound covers every
   count below) — one serial chunk for a small tenure, what a copy at one thread leaves, and
   4 096 chunks of 64 words (2 MiB) at most for a tenure of more than 8 192 words while the young
   zone's live words stay under 8 MiB, a quarter of them above. `ZoneState::old_tails` sums it over
   the copies into the old zone since the last full collection (that one's included, none after a
   slide). `the_tail_allowance_forces_no_full_collection_by_a_count_of_tenures` (the review's
   test: eight tenures of 6 words under `--heap-fixed`) forced full collections before. A full
   collection a trigger forces now names it: `gc-log`'s
   `forced_by=none|overflow|threshold|headroom|tags|unfit` and `ZoneStats::forced_by` (`ForcedBy`;
   `ZoneState::full_due` says whether the old zone's threshold or a request left unfit made it due).
2. *m, the held bound*: the tenured words were counted twice (`most` is part of the young zone's
   live words). Under a ceiling or a fixed heap the old zone's words after the tenure and the young
   words that stay — the open attempts', and in stage T at least N_Y (A.8: "the old zone's
   threshold is SIZE less B_Y") — must lie within the bound.
   `the_held_bound_counts_the_tenured_words_once` (the review's test: a young set of 0.6 SIZE at
   its second survival) ran full before.
3. *n, a collection the stop makes full*: the plan before the stop asks no hook, so a collection
   the tag budget (or a late overflow) makes full in the stop woke too few copy threads. The leader
   now wakes the remaining ones in the stop — the round ends and a larger one starts —, so it takes
   a full collection's count
   (`a_collection_the_tag_budget_makes_full_in_the_stop_takes_a_full_collections_threads`: 8
   threads where it took 1).
4. *n, the physical net*: near the reservation the physical test and the save's read tops, so their
   decisions there may differ by thread count; it binds not only past the thread cap but wherever a
   chunk an object did not fit left a tail (objects of 1 to 4 Ki words at 15 threads can pass the
   allowance). Stated for WS-Z3r; no reading here showed it.
5. *n, the cards' clearing*: a full collection after an interval with no overflow clears the cards
   of the records it drops — every mark set has its record among them —, and scans the semispace
   it leaves only after one that overflowed (`ZoneStats::card_scans`;
   `a_full_collection_clears_the_cards_of_its_records_and_scans_only_after_an_overflow` counted a
   scan at every full collection before). Rung 10's serial scan of about 2.25 M card bytes, some
   1 ms of a full collection, is gone but after an overflow.
6. *n, stage T's compacting full collection*: under `--gc-compact always` (or a compaction `auto`
   chooses) a full collection of stage T tenures nothing (E.3: the old zone slides in place, the
   young zone is copied within itself), so the next minor collection tenures the whole young set
   that survived it. Stated for WS-Z3r's readings of stage T with compaction.

*Their checks* (on 5a03ed57, between WS-P10.1's holds): the zones' 50 tests and the verifier
features' 57 pass, each new test shown failing on the code before it; `scripts/check.sh` under the
measuring lock passed (19:44:42), its zoned tail in both stages with no forced full collection;
C.4's determinism in stage T over seeds 1..300 in its three forms passed (19:47:17). The stage
gates wait for the integrator's word after WS-P10.1's holds.

**What was built.**

- *D115's cards* (B.4 as amended, with the integrator's ruling of two marks): `zones::Cards`, a
  byte a card of 64 words over **both** of the old zone's semispaces (the first's cards, then the
  second's), so that a card's number follows from an address alone — no load of the active index
  at the site and no re-keying —, zeroed address space touched as cards are marked. The byte holds
  the head mark (the large holder whose header lies in the card) and the body mark (the one that
  covers it without starting in it). The out-of-line path, for a holder of more than 256 slots,
  computes the slot's card, tests its holder's mark with a plain load, returns when it is set, and
  otherwise stores it and appends the two-word record (the holder with its low bit set, the card);
  the buffer, the filter, the hand-in, the pool and the overflow flag as before. A minor collection
  traces a card record's slots clipped to the holder as a work item (writer 2 records the card
  again where a slot still refers young); at the install the marks follow the records — the read
  cards' marks cleaned, every card record of the new remembered set marked (writers 1 to 5 record
  a large holder's card, and the install marks it) —; a full collection clears both marks of every
  card of the semispace it leaves (or compacts); the slide maps a card record with its holder, to
  one card or two. The per-slot record (`Record::slot`) is gone.
- *Stage T* (A.4, A.8): `Plan::tenure` is a `zones::Tenure` — none, every survivor no open attempt
  labels, or those below a word, the young from-space's last copy top (`ZoneState::young_top`):
  stage T's minor collection tenures its second survivors, never a labelled one; a full collection
  of stage T tenures every survivor no label holds where the old zone's reservation holds them
  (exact counts, the save's physical test as a net), a compacting one none (E.3: the old zone
  slides in place); stage T's first-survival row `T1` tenures at every minor collection. B_Y =
  max(N_Y, U) replaces the young zone's rule (`Readings::young_budget`), U the labelled words the
  copy placed (`Collected::chunks_labelled_words`, now in every build). The old zone's budget is
  E's rule on its own readings (`Zones::old_rule`, at each full collection: L its live words, A the
  words tenured since the last full one counted by the copy, P the pause, M summed over the
  interval, `Placed::mutator`), at most the bound less the young zone's live words and B_Y — which
  ends WS-Z3a's departure 3, in both stages. The headroom per tenure: stage T's tenurable words are
  the young live words less the labelled words below the top, the candidate's and T1's every
  survivor's. Both zones reserve as today's heap (WS-Z3a's departure 2). The copy counts the young
  words it tenures (`Lane::tenured`).
- *The stage, chosen at run time*: `HeapConfig::zone_stage` (`mt_heap::ZoneStage`: `I` by
  default, `T`, `TFirst`) and `HeapConfig::young_words` (N_Y, 16 MiB by default), set by the zoned
  build's session from the measuring option **`MANYTALK_ZONES_STAGE=I|T|T1`** and WS-Z1's nursery
  knob `MANYTALK_GC_NURSERY` (the module `nursery` now compiles with `zones`; a heap of one zone in
  a `gc-log` build keeps the knob's old meaning, a zoned stage I ignores it). One binary serves both
  stages' readings; `MANYTALK_ZONES_REPORT` names the stage. Stage I is WS-Z3a's, with the cards.

**The checks** (the release machine; no reading taken).

- *The unit tests*: `mt-heap`'s 207 (the zones' 43: the fixes', the cards' — two holders sharing a
  card each owning a mark, in both orders, a card cleaned once its slots hold immediates, a mark
  set with no record a fault, a compaction moving a large holder's cards —, stage T's — the second
  survival in I, T and T1, an open attempt's objects never tenured and tenured once committed, B_Y
  from N_Y and from U, the old zone's threshold making the next collection full, keep-alike against
  one zone at 1, 4, 8 and 15 threads in T and T1, C.4's determinism test in stage T at 1, 4, 8 and
  15 threads with minor collections that tenured, a worker detached mid-interval in stage T), and
  53 under `zones,barrier-verify,heap-verify`.
- *Seeded defects*, each caught by its named verifier: in stage I as WS-Z3a's plus the deferred
  ephemeron's and the strong weak object's records (remembered-set verifier), a card marked without
  its record (remembered-set verifier), a card cleaned before its slots are read (the oracle), the
  wrong mark on a shared card (remembered-set verifier), a mark with no record (remembered-set
  verifier); in stage T all of them — writer 1 in both forms, 2, 3 in both, 4 in both, 5, the
  mutator's, a record's root, a detach that loses its buffer, the three of the cards — in one test
  (`every_seeded_defect_is_caught_in_stage_t`), and a second survivor not tenured (the oracle, which
  now checks every kept young survivor's zone against A.4). *Tenured twice* is not seeded: an
  object is copied by the one thread that wins its claim, so no second copy can exist, and no
  verifier could tell one from floating garbage.
- *The image suite zoned* (1 730 passed of 1 860, 130 skipped, every run): with both verifiers in
  GC stress's minor form (10 000), the reference executor and 15 workers, and its full form under
  `--gc-compact always`, in stage I and stage T; with no verifier (`target/zones-only`), both
  executors in the minor form and stage T, and without GC stress in I, T and T1. Stage T's minor
  form, the reference executor (`scripts/check.sh`'s run): 1 023 minor and 132 full collections,
  none forced, 10 985 records traced (stage I's run: 34 940), 1 080 764 words tenured, 68 630 old
  slots into the young zone verified, 387 354 young objects of the oracle's trace kept. Without GC
  stress at 15 workers stage T ran 40 minor collections and tenured 396 578 words, T1 538 760,
  stage I 54 minor collections.
- *`scripts/check.sh`* under the measuring lock, on 367fa187: all gates passed (13:59:22), its zoned
  tail as above; the clippy matrix (macOS and both Windows targets, zoning on and off, with the
  test features) clean; `tools/docs_check.py` and the tool tests (530) pass. The first two runs
  stopped on `cargo fmt --check` and on rustdoc's private links, fixed.
- *C.4's determinism* (`tools/gc_checks.py determinism`, a `zones,gc-log` build, seeds 1..300
  under the filters of WS-Z3a's runs, each seed at one copy thread twice, at 15 and under the
  count-up, the kind of every collection, its records traced and left and the words it tenured
  compared): in stage T and in stage I, each under GC stress's minor form (1 000; 13 924
  collections), `--heap-fixed 16M` (600) and the full form (1 000; 13 972), all six passed. Stage
  T's logs show minor collections tenuring (seed 77: 27 of its 47 minor collections tenured).
- *The stage gates at 300 seeds* (`scripts/stage8-gate.sh --seeds 300 --no-build` over the zoned
  binaries — `target/release`, `target/fi`, `target/l0t` built with `zones` —, each under the
  measuring lock, on 367fa187): stage T (`MANYTALK_ZONES_STAGE=T`) 14:04:29 to 15:13:58, then stage
  I with the cards 15:13:58 to 16:23:44, both passed — stage gates 6 (290 rows), 7 (292) and 8
  (300), the soaks of 300 seeds (stage 7's: 1 033 tests, 951 passed, 82 skipped), the GC stress,
  workload, trace and exit rows.

**Departures.**

1. *The card table covers both old semispaces*, not one re-keyed at each full collection (the
   brief's choice): an address names its card with no load, and a full collection clears the cards
   of the semispace it leaves.
2. *The collector's writers mark at the install*: they record a large holder's card as the site
   does, and the install marks every card record of the new remembered set and cleans the read
   ones first — the same marks as B.4's "mark and record", set in the stop after the copy rather
   than inside it.
3. *The headroom's allowance* (fix 4, as the second review's fixes made it): the tails each copy
   into the old zone since the last full one may leave at the build's thread cap, by its words,
   and this one's — counts, so the test is the same at any thread count —, with the old zone's top
   as a safety net (A.8 names a tail chunk a copying thread). The net is not only for counts past
   the cap: a chunk that an object did not fit leaves its tail too, which no count bounds (the
   second review's finding 4).
4. *A full collection of stage T tenures where it fits*: where the old zone's reservation could not
   hold the young survivors, it copies each zone within itself (A.4 names every survivor); a
   compacting one never tenures (E.3).
5. *The old zone's rule runs in stage I too*: with nothing tenured it reads no rate and keeps E.2's
   floor, as WS-Z3a did.
6. *A plain run of the barrier-verify build fails by design*: its log of 1 Mi records overflows over
   an interval of the default spacing and the interval fails; the verified runs are GC stress's,
   the plain ones the build with no verifier's.
7. *WS-Z3a's departures*: 1, 2, 6, 8 and 9 stand; 3 is ended (the old zone's rule) and 5 by fix 3;
   4 stands (n7 above); 7's encoding is now the card's (the holder with its low bit set, the card).

**Findings.**

- *The cards ended the pool's overflow in the minor form*: WS-Z3a's runs forced two full
  collections each by an overflow; with the cards none in either stage.
- *Stage T's records are a third of stage I's* in the minor form (10 985 against 34 940 traced): the
  survivors tenure, the old→young stores that remain are the newest objects'.
- *A tenuring minor collection may leave a partial copy chunk a thread above the old zone's live
  words* (512 KiB at the default bound): the headroom's allowance counts it, and WS-Z3r may read
  the old zone's top against its live words in stage T; a smaller tenure chunk is an option.
- *The design held*: A.4, A.8, B.4 as amended (with the ruling) and C were built as written but for
  the departures above; the one question (two large holders sharing a card) went to the integrator
  and was ruled within D115.

## Implementation notes of slice WS-Z3r (ADR-033 D.4, D.5; 2026-11-19 to 2026-11-21)

On branch `ws-z3r` from `ws-z3a` at fed9bc61 (never merges, never pushed), on the release machine:
zoning's readings, stage I and stage T, each against the base in the same rounds (D114, D115), for
D.5's statements and the integrator's recommendation. Every number is in `RESULTS.md`, "Zoning: the
release machine's readings (WS-Z3r)", with the holds, the commands and the binaries' hashes. The
code read is **f1e562d1**: fed9bc61, the slice's measuring code (features of their own, none in the
shipped zoned build) and one prototype fix, of the young zone's rule (below), made at the
integrator's word of 2026-11-19 after this slice found the defect before its first hold.

**What was added.** *Measuring code, never shipped*: `gc_costs` takes main's bench (WS-P10.1's
options, byte for byte) and adds the zoned build's conditions (`:I`, `:T.16`, `:T1.16`; `.np`
without the old zone's pre-touch), G10's request after the loop read from the timed binary
(`req_pause_us`) and G11's `--request-after on`; the measuring build `gc-log` gains each semispace's
touched words on a zoned record and, under `MANYTALK_GC_REQUEST_AFTER`, one full collection
requested after `test`'s and `verify --fixpoint`'s work (`cause=after`); the measuring build
`zones-knobs` (`MANYTALK_ZONES_PRETOUCH=0`) leaves the old zone's idle semispace untouched between
rounds; `tools/platform_study.py` gains the set `lever-zones` (G.3's guard rows over the base and
the zoned pair in both stages, six configurations), with its test. *One prototype fix* (f1e562d1):
the rule's readings gain the words a pause copied, so that a zoned collection's ĉ is its pause over
both zones' words (the finding below).

**The binaries** (each from a `git archive` in a tree of its own; L1 with `-C metadata=placement-1`,
which moves `step::<Plain>` in both): the zoned build f1e562d1 with `--features zones` alone, L0
`2b946608…` (`step::<Plain>` at page offset 1 380) and L1 `963b29c9…` (13 776), its image
`8a118652…` (the corpus is fed9bc61's); the base, main 5369a32e, the main the prototype branched
from (the integrator's reading of D.4's "main at 0.4.0"), L0 `e1d76dcc…` (15 716) and L1 `abbb0018…`
(15 656), its image `fb05205f…` — byte for byte WS-P10.1's builds of 0591a8e1 —; the measuring
builds of f1e562d1 (`zones,gc-log` `75175122…`, `zones,zones-knobs`, `zones,zones-knobs,gc-log`,
`zones,gc-census`) and the base's `gc-log` and `gc-census`. The stage gates' binaries
(`target/release`, `target/fi`, `target/l0t`, each with `zones`, built in a second archive of
f1e562d1) are the readings' byte for byte (`2b946608…`, fault injection `d1a538e3…`). fed9bc61's
builds (L0 `fa9adc18…`, L1 `4f02e3f9…`) served 2026-11-19's morning gates, counts and lookups, kept
below beside the re-runs. v0.4.0's ratified §34.4 numbers are read from `RESULTS.md` (the
integrator's word), not measured again.

**A finding against WS-Z3a's and WS-Z3b's rule: the young zone's ĉ read a full collection's pause
over the young zone's words alone** (found from the stage gates' memory column; fixed at the
integrator's word in f1e562d1, a prototype commit of its own on this branch, never merged).

- *What was seen*: stage I's gate soaks peaked at 11.5 to 11.9 GB resident (stage 7's restricted
  soak 11 470 MB, the broad soak 11 856 MB; WS-Z3a's and WS-Z3b's stage I gates the same, 11 455 to
  11 849 MB), stage T's at 0.25 to 0.28 GB, with the same run times (959 s and 960 s for the broad
  soak). The broad soak's command over seeds 1..40 in `zones,gc-log` at 15 workers: stage I made
  2 605 collections, 2 604 of them full (2 360 requested by the tests, 244 by the runner between
  tests) and **one** by allocation, after which the young zone's threshold stood at 15 417 MiB — the
  bound: half the default ceiling of 32 GiB on a machine of 128 GiB, less the old zone's words and
  the copy's tails —; the process's peak 1.22 GB. Stage T: 183 minor collections at B_Y = 16 MiB,
  165 MB. The base (5369a32e's `gc-log`, its own image): 212 collections by allocation, its
  threshold 26 to 50 MiB, 190 MB.
- *The mechanism*: `collect_zoned` handed E's rule (`SharedHeap::rule_after`) the young zone's live
  words as L at every collection, a full one too, and the rule reads ĉ = P ÷ L (ADR-032 E.2). A full
  collection's one pause copies the old zone too (A.3). Stage I's requested collections leave a few
  words young (3 words in the soak), so ĉ read the copy of the image's 1.63 M words over 3 words:
  3.1 to 3.4 × 10⁻⁴ s a word, some 5 × 10⁵ times the copy's cost per word (6 × 10⁻¹⁰ s). The next
  collection by allocation (L = 13 654 words) took the median of the last three, B\* = r̂ × ĉ × L ×
  39 = r̂ × 165 s, past the bound at any rate above 12 M words a second (the soak averaged 8.5 M,
  more in bursts). From then on the young zone collected only when a test or the runner requested
  it, and E.3 never shrank the budget (no interval by allocation read quiet), so the pages touched
  between two requests were never given back. So the young zone did collect whole at every request,
  to a few words, and did not grow to its reservation: its budget sat at the ceiling's bound, within
  E.8's cap, but not E's rule as A.8 intends ("on its own readings"), and against `rule.rs`'s own
  definition of L, "the live words the copy copied".
- *Where it acted*: stage I at the parallel executor (the wall clock), wherever a full collection
  that leaves few young words precedes one by allocation — the soaks; rung 11's S at 15 workers this
  morning read a threshold of up to 145 to 149 MiB and a young touched peak of 23.7 MiB. Under
  counts (the reference executor) ĉ is κ and B\* never read the pause; stage T's young budget is B_Y
  and replaces the rule's; the base has one zone. No hold's reading was taken on fed9bc61's
  binaries.
- *The fix* (f1e562d1): `rule::Reading` and `gc::Readings` gain `copied`, the words the pause copied
  — L with one zone, both zones' words in a zoned collection, an old zone it compacts counted by its
  marked words (`Collected::live_words`) —, for both zones' rules. It feeds ĉ = P ÷ copied under the
  wall clock and the pause κ × copied under counts (E.7); L stays the zone's own for the floor, B\*
  and the bound (A.8). A heap of one zone is unchanged (copied = L).
- *The test*: `zone_tests::stage_i_young_budget_reads_a_full_pause_over_both_zones_copied_words` — a
  stage I heap under the wall clock, an old zone of 512 Ki words tenured by C.3's candidate, three
  requested full collections that leave one object of 3 words young, then a young set of 16 Ki words
  and a collection by allocation — failed on fed9bc61 in three runs of three (the young threshold
  67 108 864 words of 67 108 864: the bound) and passes with the fix.
- *A zoned collection's ĉ now, per zone and stage* (P the collection's one pause): a **full**
  collection reads P ÷ (both zones' words it copied) in both zones' rules. In stage I that is the
  old zone's words (the image's) and the young survivors, copied each within its zone; the young
  rule's B\* multiplies it by the young zone's live words, and the old zone's rule reads no rate
  (nothing tenures but the save and C.3's candidate) and keeps E.2's floor (WS-Z3b's departure 5).
  In stage T a full collection tenures every survivor no label holds, so it is the old zone's words
  and the labelled young words copied young; the old zone's rule read P over the old zone's words
  alone before, so its ĉ falls by the labelled words' share (none where no attempt is open); the
  young rule's ĉ is read and unused (B_Y replaces its budget). A **minor** collection reads P ÷ (the
  young survivors and the words it tenured), in the young zone's rule alone, as before but for the
  words tenured (stage T; stage I tenures only at C.3's candidate's request). Under counts every
  pause is κ × those words.
- *After the fix* (the same 40-seed soak in f1e562d1's `zones,gc-log`, the Mac busy with other work,
  untimed): stage I made 371 collections by allocation, each minor, its young threshold after them
  8.0 MiB at the median and 44.9 MiB at most — the base's threshold, which holds the image's
  12.5 MiB too, 26.4 and 50.3 MiB —, and the process's peak was 225 MB (the base's 190 MB, stage T's
  165 MB, 207 minor collections at 16 MiB). C.4's determinism and both stages' gates passed on
  f1e562d1 (D.5 (iv) below), the gates' soaks peaking at 509 and 555 MB in stage I, 242 and 266 MB
  in stage T. **D.5 (v)'s input for stage I**: the 11.5 to 11.9 GB were the defect, and they are
  gone.

**D.5 (iv) on the code read.** Both checks of this slice ran twice: on fed9bc61 on the morning of
2026-11-19 and, after the fix, on f1e562d1, whose binaries the readings use (each in a `git archive`
of its commit, byte for byte the readings' builds).

- *C.4's determinism* (`tools/gc_checks.py determinism`, the commit's `zones,gc-log` build, seeds
  1..300 at one copy thread twice, at 15 and under the count-up, over the stage gates' interleaving
  rows), stage T and stage I, each under GC stress's minor form (1 000), `--heap-fixed 16M` and the
  full form (1 000): all six passed on fed9bc61 (2026-11-19 04:45 to 04:49) and on f1e562d1 (09:51
  to 09:58).
- *The stage gates at 300 seeds* (`scripts/stage8-gate.sh --seeds 300 --no-build`, each stage under
  the measuring lock): **on f1e562d1 both passed, every step** — stage I 10:05:25 to 11:20:15, stage
  T 11:31:52 to 12:43:04 (stage 7's restricted soak 1 033 tests, 951 passed, 0 failed, 82 skipped;
  its differential check passed: 3 488 outcomes, 65 traces) —, the soaks' peak resident size 509 MB
  (restricted) and 555 MB (broad) in stage I, 242 and 266 MB in stage T. On fed9bc61: stage I passed
  (06:14:12 to 07:23:36, every step); stage T failed one step (04:51:25 to 06:02:35): stage 7's
  restricted Level 0 soak (`--parallel --level0`, 15 workers; 1 033 tests, 950 passed, 1 failed, 82
  skipped) failed `TransactionLocalGrantTest>>testASequentialLendingInsideATransaction` at seed 2
  ("Expected 4 but was 5"), and stage 7's differential check on the same test (the oracle passed
  it); every other step passed. **That failure is main's, not zoning's**: the test alone under the
  same flags, in chunks of 20 000 seeds, failed in every chunk in all four binaries — stage T (its
  first failing seed 2 457 to 18 704 into a chunk), stage I (2 503 to 14 155), the base 5369a32e
  (1 272 to 22 519) and v0.4.0 (2 795 to 16 205) —, about one seed in 5 000 to 10 000, restricted
  Level 0 at 15 workers; the integrator opened a slice for it in main. At the integrator's word the
  two steps ran again under the lock (07:34:44 to 07:49:22, stage T): the soak passed (1 033 tests,
  951 passed, 0 failed, 82 skipped) and the differential check passed (3 488 outcomes, 65 traces).
- *The release gate's checks* (D39's, which bind): the stage gates are its zoning-relevant steps;
  the rest of D.4's checks are WS-Z3a's and WS-Z3b's (their notes above) on fed9bc61, whose code
  f1e562d1 changes only in the rule's readings (the fix and its test).

**The counted samples' counts at the reference executor** (D.4's first item, untimed: one `gc-log`
run a cell, exact under counts but for the records and the touched marks, below; f1e562d1's
`zones,gc-log` and the base's `gc-log`; MiB copied over the run, rung 10's over its loop and the
request after it; the base / stage I / T at 4, 16 and 64 MiB / T1 at 16 MiB; "–" no collection):

- *Rung 11*: S 2 284 / 1 720 / 1 717 / 1 722 / 1 719 / 1 721 (its 136 requested collections stay
  full, C.3: 1 705 to 1 718 MiB of each zoned figure); T1 199 / 0.3 / 0.5 / 0.1 / 0.0 / 0.1; T2 140
  / 17.2 / 17.9 / 14.8 / 12.9 / 14.0 (its one request 12.5 MiB); T3 87.5 / 0.4 / 1.0 / 0.0 / 0.0 /
  0.1; T4 37.5 / 0.4 / 0.2 / 0.1 / – / 0.1; T5 24.9 / 0.0 / 0.1 / 0.0 / – / 0.0; F 1 826 / 766 / 308
  / 379 / 95 / 549; F1 12.8 / 0.3 / 0.7 / 0.1 / – / 0.1. **Every zoned setting copies less than the
  base on every program of rung 11**: a minor collection leaves the image's 12.5 MiB where it is,
  and T1 to T5 and F1 make no full collection at all.
- *Rung 10*: 128 MiB 591 / 554 / 843 / 836 / 808 / 568; 512 MiB 1 106 / 1 094 / 1 102 / 1 099 /
  1 089 / 827; 1 GiB 1 094 / 2 175 / 1 643 / 1 640 / 1 630 / 1 368. Stage T copies the churned
  `Array`s twice — at their first survival and when they tenure (275 MiB tenured, about 540 MiB of
  minor copies over the loop) —, so at 128 MiB and at 1 GiB it copies more than the base, whose rule
  left three and no collections in the loop; T1 copies them once. Stage I's one minor collection at
  1 GiB copies the young retained heap whole (1 081 MiB) beside the request's 1 094 MiB: the
  retained heap never tenures there (D.6).
- *Forced full collections*: `forced_by=headroom` in no cell. F's remembered set overflowed (11 at
  T.16, 22 at T1.16, 1 at T.64) and its old zone passed its threshold (1 to 5 at T); rung 10 at
  128 MiB passed the old zone's threshold once in each stage T setting; stage I forced none.
- *Tenured and recorded*: stage T tenured 52 to 90 MiB on F, 2.2 to 5.0 MiB on S and 275 MiB on rung
  10; the minor collections traced up to 163 162 records (F at T.4), 2 941 on S in stage I against
  339 at T.16.
- *Memory* (the integrator's word on question 5: each zone's touched peak, which misses the image's
  load pages and shows the old zone's touch ahead, and the process's peak footprint, `/usr/bin/time
  -l`, as the total): rung 10's footprint at 128 MiB, 512 MiB and 1 GiB 714, 1 772 and 2 857 MiB at
  T.16 against the base's 2 226, 3 406 and 4 648 and stage I's 2 116, 3 415 and 4 576; rung 11's 66
  to 261 MiB against the base's 82 to 159 (T.64's young zone touches 129 MiB on S and T1, its
  footprint up to 232 MiB there).
- *Against 2026-11-19's morning counts on fed9bc61* (`zones,gc-log` of e346067b, the same collector
  before the fix), and a second run of that build read beside to tell a run's own variation: the
  collections' kinds and numbers, the forced ones and the MiB copied (to 0.05 MiB) and tenured are
  equal in 51 of the 55 cells. T2's minor collections vary from run to run with either build (31 or
  32 at T.4, 7 or 8 at T1.16: `ToolSessionTest`'s sessions), and S at T.4 made 167 against 166,
  within that variation (S runs T2's tests). Stage I's minor collections, as many as before, copied
  15.15 MiB against 14.86 on S and 4.72 against 4.54 on T2: the fix's pause κ × copied under counts
  reads stage I's full collections as less quiet (E.3), so its young budget shrinks later. The
  records a cell traces vary by up to 1 % between two runs of one build (rung 10 at 128 MiB and T.4:
  66 958 and 66 271), and the touched peaks by up to 14 MiB (the touch ahead runs between rounds on
  its own time): neither is compared.
- *At 15 workers* (three `gc-log` runs a cell, after the holds; `RESULTS.md` has the tables):
  **`forced_by=headroom` in no cell** — the headroom's allowance, about four times what 15 threads
  leave (the second review's n1), forces no full collection —; the forced full collections are the
  old zone's threshold alone (F 3 to 15 a run in stage T and T1, rung 10 at 128 MiB 3 in every stage
  T setting), no remembered set overflowing. Every zoned setting copies less than the base on every
  program of rung 11 (S 2 273 → 1 667 to 1 695 MiB, F 1 127 to 1 199 → 79 to 317, T1 to T5 and F1
  under 18 MiB); on rung 10 stage T copies 808 to 1 643 MiB against the base's 1 477 to 2 212, stage
  I 1 636, 2 175 to 2 716 and 3 256 at 128 MiB, 512 MiB and 1 GiB (the young retained heap copied
  whole, D.6).

**The method cache's lookups** (D.4's fifth item: the census's `lookups`, every fill of the
interpreter's method cache after a miss, over the run's collections; the `gc-census` builds of
f1e562d1 and the base at the reference executor; base / stage I / stage T at 16 MiB, thousands of
lookups and per collection): S 3 761 (20 892) / 3 065 (14 191) / 2 964 (17 033); T1 1 672 (104 505)
/ 1 236 (49 435) / 1 236 (102 989); T2 338 (30 728) / 924 (57 752) / 385 (48 130); T3 192 (27 457) /
485 (37 301) / 485 (80 819); T4 287 (95 744) / 304 (60 757) / 304 (151 894); T5 150 (74 786) / 142
(35 420) / 142 (70 840); F 12 705 (103 293) / 12 888 (46 695) / 11 754 (101 325); F1 61 (61 027) /
81 (40 395) / 81 (80 790). A minor collection empties the cache of its young entries alone (A.6), so
stage I, which collects more often, refills less per collection than the base on every program but
T2 and T3. Over the run the zoned stages fill as often as the base within 8 % on F, T4 and T5, less
often on S (18 to 21 %) and T1 (26 %), and more often on T2, T3 and F1, whose young selectors the
direct-mapped index, read by address (C.5), places anew at each collection. S and T2 vary from run
to run: stage T's S read 3 203 thousand on 2026-11-19's morning (fed9bc61's census build, the same
174 collections) and T2 295; stage I's S 2 472 and T2 316, its collections moved by the fix as well.

**Rung 3 at the reference executor** (beside, blocking nothing: D.1, question 4; the sliding window
of 1 024-byte objects over 1, 8 and 32 MiB, f1e562d1's `zones,gc-log` and the base's; collections
over the loop, MiB copied by minor and full collections; base / stage I / T at 4, 16 and 64 MiB / T1
at 16 MiB): 1 MiB 201 / 189 / 508 / 136 / 44 / 236; 8 MiB 197 / 190 / 4 061 / 1 004 / 260 / 1 130;
32 MiB 217 / 214 / 4 131 / 3 944 / 1 005 / 2 140. Stage T at 4 and 16 MiB and T1 copy 5 to 21 times
the base's MiB in the 8 and 32 MiB windows (T.64 1.3 and 4.6 times), as D.6 expects of objects that
outlive two minor intervals: tenured, then dead old, the old zone's threshold forcing 5 to 10 full
collections at T.4 and T1 in both windows and 6 at T.16 in the 32 MiB one. Stage I, whose budget
follows E's rule, copies the window as the base does. Every count equals 2026-11-19's morning ones
on fed9bc61. At 15 workers (after the holds), where the base's own rule collects three to four times
as often (54, 42 and 22 full collections against 15, 10 and 6), stage T at 4 and 16 MiB and T1 copy
1.2 to 5.4 times the base's MiB in the 8 and 32 MiB windows, the threshold forcing 25 to 46 full
collections (T.16 none at 8 MiB), their pauses' sum 72 to 331 ms against 46 and 39; T.64 0.3 and 1.1
times, stage I 0.65 and 1.37; in the 1 MiB window every zoned setting copies less; the longest pause
1.1 to 4.0 ms in every setting (the base's 1.4 to 4.1).

**The `serve` soak at 15 workers** (beside, blocking nothing; ten minutes, four sessions, a
throw-away server on `--port 0` stopped by its exact pid; after the holds): every zoned setting
collects in the young zone alone — no full collection against the base's 373 —, copying 1.8 to
33.2 MiB against 4 662, its pauses summing to 5 to 83 ms against 391, the longest 0.11 to 1.52 ms
against 2.28 (stage I 542 minor collections, 33.2 MiB, 48.8 ms; stage T at 16 MiB 270, 5.4 MiB,
23.2 ms).

**The holds** (2026-11-19 22:44 to 2026-11-20 08:00 and 2026-11-21 01:55 to 08:20; `RESULTS.md`
gives each): twenty holds under the measuring lock, the quiet-window protocol and WS-P10.1's
driver, none spanning a sleep. The first evening ran the core (Z10, rung 10 in every setting and
the pre-touch rows; Z11r-a, Z11rF-a and Z11p-a, rung 11; G1 to G3, ADR-032 G.3's guard rows) and
§34.4's C1, C6 and C5 but its last command, floors 1.77 to 2.38 %, none voided; its first start
waited 97 minutes for 60 s of quiet, the others 1 to 11. The second evening ran the remainder —
the integrator's re-read of rung 10 at 512 MiB (Z10r), §34.4's C2 to C4 in six holds (C2a to C4b,
C4b with the soak's stage I row and the base's L0 beside it), rung 11's other N_Y (Z11rN), E.1's
`--gc-threads 1` (Z1) and G.2's `shapes` (D1) —, floors 1.86 to 3.38 %, starts after 1 to 13
minutes, nothing dropped; two holds voided once by the machine's own services (C2a at its floor,
C3a after two settle guards in a row) and restarted at once, both restarts passing.

**Evidence for ADR-025 D.4's question 2** (whether a run read above the hold's idle floor repeats;
the rule is unchanged, the integrator's ruling of 2026-11-20). The driver reads the machine before
each command (a settle guard, up to 60 s for a reading below 5 %) and once after it. Over the first
evening every reading before a command was quiet (93 tries, at most 4.99 %), and the reading after
it read 5 % or more after 83 of the 93 tries, at 5.0 to 25.6 % — after 76 of the 79 tries of C1, C6
and C5 —, the next command's settle-guard reading quiet again; over the second evening after 63 of
its 107 tries (60 of the 100 in C2a to C4b), at 5.0 to 25.0 %, while two readings before a command
read 5 % or more (one settle guard, quiet on its next reading, and the voided C3a's); WS-P10.1's
holds of 2026-11-18 read the same, 18 of 19 tries at 5 % or more after the command and none before.
The reading after a command is `top`'s second sample over the two seconds after the command's
process exits, so on this machine it measures, by this inference (not a trace), the command's own
exit — its heap given back — rather than a disturbance. Under D.4's repeat-once rule each such
command was run twice and kept marked when both tries read so, which doubled the C holds'
commands (1.3 to 1.6 times their estimates in run time), stopped the first evening's chain at C5's
bound, and was planned for in the second (1.75 times); the benches that bracket their own rounds
(G10, G11, `shapes` and the guard sets) the driver runs once, their own marks counted in
`RESULTS.md`. A reading after a command that excludes the command's own exit — taken after the
settle guard's quiet reading of the next command, or a floor-relative test as question 2's (b) —
would tell a disturbance from the exit; that choice is the administrator's (D.4, question 2).

**The counted samples, timed: D.5's statement per sample** (the base → stage I / stage T at 16 MiB;
the reference executor first, 15 workers after the semicolon; MiB copied over the run under the
reference executor from the untimed exact counts above, at 15 workers over the loop from the holds'
`gc-log` runs; the share's spread the larger of the two settings' run-to-run ranges; the other N_Y
and T1 in `RESULTS.md`; "one thread": E.1's `--gc-threads 1`, hold Z1, `gc-log` runs alone):

- *S*: MiB 2 284 → 1 720 / 1 722; 2 273 → 1 695 / 1 670. Pause number 3.61 → 12.26 / 13.20; 3.29
  → 13.45 / 14.40 ms: in both stages its one compacting full collection of the run (12.6 MiB, the
  base's 1.9 to 3.6 ms) — **WS-Z3a's departure 6, the old zone's serial slide**, here the sample's
  pause number; the rest of its full collections, requested and full in both stages (C.3), take a
  median 0.85 to 1.01 ms as the base's. Share 0.62 → 0.51 / 0.50; 0.67 → 0.58 / 0.55 % (spread 0.02
  and 0.03). Footprint 122 → 115 / 139; 127 → 120 / 147 MiB. At the other N_Y (Z11rN, its own base
  3.39 ms and 0.62 %): 11.45, 14.34 and 12.39 ms at T.4, T.64 and T1, share 0.50 to 0.52 %,
  footprint 115, 236 and 132 MiB. One thread: 5.78 → 12.32 / 12.40; 6.12 → 13.07 / 13.06 ms.
- *T1*: MiB 199 → 0.3 / 0.1; pause number 1.42 → 0.05 / 0.04; 1.34 → 0.07 / 0.06 ms; share 0.16 →
  0.01 / 0.00 and 0.01 %; footprint 83 → 75 / 91; 85 → 79 / 95. One thread: 4.31 → 0.05 / 0.04;
  4.46 → 0.05 / 0.05 ms.
- *T2*: MiB 140 → 17.2 / 14.8; pause number 1.27 → 1.23 / 1.43; 2.00 → 1.34 / 2.10 ms (its one
  requested collection, 12.5 MiB, full in both stages); share 0.25 → 0.07 / 0.05; 0.22 → 0.10 /
  0.07 %; footprint 85 → 86 / 101; 87 → 88 / 104. One thread: 4.43 → 4.17 / 4.96; 4.44 → 4.84 /
  4.76 ms.
- *T3*: MiB 87.5 → 0.4 / 0.0; pause number 1.33 → 0.27 / 0.03; 1.66 → 0.55 / 0.07 ms; share 0.43 →
  0.03 / 0.01; 0.58 → 0.07 / 0.02 %; footprint 89 → 77 / 91; 87 → 102 / 99. One thread: 4.25 →
  0.26 / 0.04; 4.51 → 0.59 / 0.06 ms.
- *T4*: MiB 37.5 → 0.4 / 0.1; pause number 10.09 → 0.08 / 0.08; 2.00 → 0.35 / 0.12 ms; share 0.18
  → 0.02 / 0.01; 0.27 → 0.04 / 0.02 %; footprint 83 → 75 / 90; 84 → 81 / 97. One thread: 4.35 →
  0.08 / 0.08; 4.61 → 0.16 / 0.11 ms.
- *T5*: MiB 24.9 → 0.0 / 0.0; pause number 1.20 → 0.03 / 0.04; 1.54 → 0.06 / 0.05 ms; share 0.18 →
  0.01 / 0.01; 0.19 → 0.01 / 0.01 %; footprint 82 → 75 / 90; 83 → 77 / 93. One thread: 4.31 →
  0.03 / 0.04; 4.53 → 0.06 / 0.05 ms.
- *F*: MiB 1 826 → 766 / 379 (T.4 308, T.64 95, T1 549); 1 161 → 214 / 170. Pause number 2.64 →
  10.04 (a minor collection) / 3.13 (T1 2.99); 4.98 → 4.60 / 5.15 ms. Share 0.24 → 0.23 / 0.12;
  0.71 → 0.53 / 0.65 %. Footprint 161 → 143 / 180; 258 → 246 / 245. At the other N_Y (Z11rN, its
  own base 2.76 ms and 0.24 %): 2.54 and 3.05 ms at T.4 and T.64, share 0.24 and 0.04 %, footprint
  203 and 266 MiB. One thread: 10.88 → 5.88 / 12.53; 13.50 → 10.75 / 15.62 ms.
- *F1*: MiB 12.8 → 0.3 / 0.1; pause number 1.39 → 0.16 / 0.07; 1.63 → 0.29 / 0.21 ms; share 0.22 →
  0.04 / 0.01; 0.37 → 0.12 / 0.05 %; footprint 127 → 129 / 129; 129 → 130 / 134. One thread: 4.68 →
  0.17 / 0.07; 5.30 → 0.32 / 0.20 ms.
- *Rung 10 at 128 MiB*: MiB 591 → 554 / 836 (T.4 843, T.64 808, T1 568); over the loop 1 403 → 1 150
  / 687. Pause number 13.32 → 17.52 (the request after the loop) / 8.52; 9.22 → 10.75 / 9.67 ms
  (T1 26.57); the loop's longest 13.32 → 12.01 / 8.49; 9.22 → 8.05 / 8.43. Share 0.98 → 0.96 / 3.24
  (spread 2.5); 2.53 → 2.49 / 2.92 %. Footprint 2 228 → 2 116 / 722; 1 021 → 910 / 722. One thread:
  93.65 → 78.85 / 58.03; 108.31 → 111.03 / 63.68 ms, every setting past 50 ms.
- *Rung 10 at 512 MiB*: MiB 1 106 → 1 094 / 1 099 (T1 827); over the loop 1 659 → 1 892 / 545.
  Pause number 35.66 → **58.68** / 31.43; 30.55 → 31.61 / 31.86 ms — stage I's under the reference
  executor one timed run of five (unmarked, the bench's round 4) at its request after the loop, the
  other four 31.4 to 33.4 ms, their median 32.5, the hold's `gc-log` runs 31.4. **The re-read**
  (hold Z10r, the next evening, the integrator's word: the same cell, stage I against the base, five
  timed runs each in one round, none marked): stage I 30.89 to 31.19 ms (pause number 31.19),
  the base 33.41 to 33.67 (33.67); the high run did not recur. The loop's longest 30.29 → 31.45 /
  0.91; 30.55 → 26.55 / 0.95. Share 0.95 → 0.97 / 3.11; 2.78 → 2.45 / 2.74 % (the re-read 0.88 →
  0.96). Footprint 3 407 → 3 415 / 1 772; 2 505 → 2 336 / 1 787. One thread: 252.64 → 230.85 /
  219.70; 257.74 → 254.55 / 226.70 ms.
- *Rung 10 at 1 GiB*: MiB 1 094 → 2 175 / 1 640 (T1 1 368); over the loop 1 094 → 2 162 / 545. Pause
  number 66.49 → 58.30 / 58.83; 58.96 → 55.04 / 65.01 ms: every setting fails 50 ms, the base too.
  The loop's longest – (none) → 52.28 / 1.06; 57.84 → 50.24 / 0.94: stage I's one or two minor
  collections copy the young retained heap whole (D.6), stage T's loop pauses stay under 2 ms and
  its number is the request after the loop. Share 0.00 → 1.63 / 3.17; 1.82 → 3.05 / 2.73 %.
  Footprint 4 648 → 4 578 / 2 857; 4 500 → 4 408 / 2 858. One thread: 469.20 → 419.62 / 427.25;
  456.51 → 471.89 / 454.22 ms.

**The rest of D.4's list, timed.**

- *E.2's serial steps* (`ParLog`): on rung 10 the records' phase (`records_ns`, which includes the
  copy the records start: **WS-Z3b's departure, the records on a phase of their own**) is 0.14 to
  1.48 ms of stage T's median minor pause of 0.15 to 1.59 ms, the roots 1 to 8 %; on rung 11 the
  roots are 35 to 83 % of a median minor pause of 0.02 to 0.26 ms on T1, T3 and T5 in both stages,
  on S at 15 workers and in stage T, on T4 at 15 workers and on F1 in stage I: there E.2 would fire.
- *The minor collection at one thread* (E.1's `--gc-threads 1`, hold Z1): stage T's loop
  collections on rung 10 take at most 1.52 to 2.12 ms (140 and 141 a run); stage I's minor
  collections of the retained heap 78.9 to 471.9 ms; on rung 11 every zoned minor collection stays
  under 11 ms (F in stage I 5.88 and 10.75 ms its longest).
- *The old zone's pre-touch* (rung 10 at 1 GiB, stage T at 16 MiB, `zones-knobs`): the request after
  the loop reads 58.13 ms with and 58.67 without under the reference executor, 59.41 and 59.47 at
  15 workers (medians of five); the pre-touch adds 249 to 296 MiB of footprint. **D.6's expectation
  is not borne out on this build**: the request is not the whole copy's 38.4 ms with the pre-touch
  and not a first-touch reading above it without; both read as the base's own request at 15
  workers, 56.7 ms (59.0 at its most).
- *ADR-032 G.3's guard rows* (ADR-026 A.1's ρ and σ, two layouts): above 1 + σ 14 of 39 rows in
  stage I, 12 of 41 in stage T — the interpreter's `SmallInteger` and `loop` rows under both
  executors (ρ 1.007 to 1.042), `Float` in stage T, `family_costs --only scaling` at one worker (up
  to 1.054) —; the `garbage` row 32 to 36 % faster in both; the suites within σ.
- *G.2's `shapes` with A.8's young floor in place* (hold D1; requested full collections, medians):
  the zoned builds read 1.35 to 1.51 times the base's on the long chain (66.8 to 75.5 ms against
  49.6 to 50.7, the same 17.6 M live words), 1.18 to 1.43 on weak objects and ephemerons, 1.18 to
  1.27 on IDs and their control at one thread and the count-up's choice (1.01 to 1.07 at 15), one
  attempt's graph 1.02 to 1.17, the open attempts 0.92 to 0.96. Stage T reads above stage I on weak
  objects, IDs and the committed graphs, below it on the chain (66.8 against 75.0 ms at one thread).
  The bench does not separate what the zoned full collection adds — its two zones' passes and
  WS-Z3a's serial slide among them.
- *§34.4's baseline* (C1 to C6, C2a to C4b; ADR-021 E.1's categories, A.1's σ): **D39's checks met
  in every configuration** — cold at L0 9.61 / 10.48 / 10.22×, 8.87 / 9.00 / 8.96×, 6.01 / 5.56 /
  5.89× for the base, stage I and stage T (stage T at L1 9.52, 8.48, 6.01×) —, and
  `tools/baseline_check.py`'s form passes for each stage on a scratch section (f1e562d1, the release
  machine: every category present, fallback progress not applicable). Every category but fallback
  progress has cells outside 1 + σ in both stages: of 743 timed cells (D39's checks among them),
  stage I 265 (iL0), stage T 238 and 303 (tL0, tL1), and 138, 99 and 82 below 1 − σ; `gc-heap`'s
  requested full collections of a live heap 0 to 21 % slower than the base's, outside σ in 19 of 26
  cells (stage I) and 25 and 23 (stage T at L0 and L1); `gc-rate`'s allocation rows faster (26 to 34
  of 50 cells below 1 − σ); **the soak's pauses** (the stage-6 soak's selection, one pass at 15
  workers; each zoned cell against its own hold's base) 0.12 to 0.14 of the base's — 62 to 74 ms
  against 477 to 539, their share of the tests' time 0.27 to 0.31 % against 2.0 to 2.2 % —, its
  tests' time 1.6 to 5.6 % below; `strings` (E.4) 72 to 75 of 130 cells outside, up to +23 %;
  `Plain`'s medians 0.3 to 1.7 % slower, at or just outside σ.

**WS-Z3a's and WS-Z3b's departures beside the numbers**: the old zone's serial slide is S's pause
number in both stages and at every N_Y (above), and may be part of G.2's shapes' full collections
(not separated); the records' own phase is most of stage T's minor pause on rung 10 (E.2 above);
stage T's compacting full collection tenures nothing (WS-Z3b's n): S's one compacting collection in
stage T reads as stage I's (13.20 against 12.26 ms; 14.40 against 13.45); weak objects settled
whole: G.2's weak and ephemeron shape reads 1.18 to 1.43 times the base's; the partial chunks above
the old zone's live words and the physical net near the reservation touch no timed number — no
sample came near its reservation (the largest footprint, rung 10's base at 1 GiB, 4 648 MiB).

**D.5's inputs, per stage** (the recommendation per D.5's table is the integrator's):

- *Stage I*. (i) holds: every program of rung 11 copies less (S 2 284 → 1 720 MiB) and its share
  falls beyond its spread on S (0.62 → 0.51 %, spread 0.02), F at 15 workers and T1 to T5, F1. (ii)
  more MiB copied on rung 10 at 1 GiB (1 094 → 2 175) and over the loop at 512 MiB at 15 workers
  (1 659 → 1 892); worse numbers within D92 on S (3.6 → 12.3 and 13.5 ms; one thread 5.8 → 12.3, 6.1
  → 13.1) and F under the reference executor (2.6 → 10.0), and at 128 MiB (13.3 → 17.5); at 512 MiB
  under the reference executor **two readings of one cell**: Z10's pause number, D.1's longest over
  its timed runs, 58.68 ms against the base's 35.66 — a D92 number failing where the base passed, on
  one unmarked run of five —, and Z10r's re-read 31.19 against 33.67, every run within 30.89 to
  31.19 ms. G.2's shapes' full collections 0.90 to 1.51 times the base's (1.18 to 1.51 on the chain,
  weak objects and IDs at one thread and the count-up's choice). No D92 number fails at one thread
  where the base passes (rung 10 fails in every setting there, the base too). (iii) fails: cells
  outside 1 + σ in every category of E.1 but fallback progress (265 of 743 at L0; `gc-heap` 19 of
  26), 138 below 1 − σ (the soak's pauses 0.14 of the base's); G.3's guard rows 14 of 39 above. (iv)
  holds: C.4's determinism and both stage gates passed on f1e562d1, D39's checks met (10.48×, 9.00×,
  5.56×) as the base's are; scripts/check.sh green on this branch's final tree under the measuring
  lock (2026-11-21). (v) footprint 0.2 % above to 11 % below the base's on rung 10 (at one thread up
  to 8.7 % above, 1 GiB at 15 workers), 75 to 246 MiB on rung 11 against 82 to 258; the gates'
  soak-broad (40 seeds, 15 workers) 225 MB of RSS against 190.
- *Stage T* (at 16 MiB; N_Y 4 and 64 MiB and T1 as rows). (i) holds: every program of rung 11 copies
  less (F 1 826 → 379 MiB; at 64 MiB 95) and its share falls beyond its spread; rung 10 at 512 MiB
  and 1 GiB at 15 workers copies 545 MiB over the loop against 1 659 and 1 094, its loop's longest
  pause 0.95 ms against 30.6 and 57.8. (ii) more MiB copied on rung 10 under the reference executor
  at 128 MiB (591 → 836) and 1 GiB (1 094 → 1 640); worse numbers within D92 on S (3.3 and 3.6 →
  13.2 and 14.4 ms; 11.5 to 14.3 at the other N_Y; one thread 5.8 → 12.4, 6.1 → 13.1), at 128 MiB at
  15 workers (9.22 → 9.67), on F at one thread (10.9 → 12.5, 13.5 → 15.6); at 1 GiB at 15 workers
  58.96 → 65.01 ms, both past 50 ms; G.2's shapes' full collections 1.01 to 1.47 times the base's
  but the open attempts' (0.92 to 0.96). **No D92 number fails where the base passed**, on any
  reading of either evening. (iii) fails: as stage I's, 238 and 303 of 743 cells outside at L0 and
  L1 (`gc-heap` 25 and 23 of 26), 99 and 82 below (the soak's pauses 0.12 and 0.13 of the base's);
  G.3's 12 of 41 above. (iv) holds: D39's checks 10.22×, 8.96×, 5.89× (L1 9.52×, 8.48×, 6.01×). (v)
  footprint 0.3 to 0.9 of the base's on rung 10, 2 to 24 MiB above it on rung 11 (F at 15 workers 13
  below; at 64 MiB S 236 and F 266 against 121 and 160); the gates' soak-broad 165 MB of RSS against
  190.
- *The adverse samples, beside* (blocking nothing, question 4). Stage I: rung 3 copies the window
  as the base does under the reference executor (189 to 214 MiB against 197 to 217) and 0.28 to
  1.37 times the base's at 15 workers; the `serve` soak at 15 workers 33.2 MiB copied and 48.8 ms of
  pauses against 4 662 and 391, no full collection. Stage T: rung 3's tenure-then-die (D.6's adverse
  case) — 5 to 21 times the base's MiB in the 8 and 32 MiB windows under the reference executor at
  T.4, T.16 and T1, 1.2 to 5.4 times at 15 workers, the old zone's threshold forcing up to 46 full
  collections, the pauses' sum up to 331 ms against 46 —, T.64 0.3 to 4.6 times; the `serve` soak at
  16 MiB 5.4 MiB and 23.2 ms against 4 662 and 391, no full collection.
- *This slice's reading of D.5's rows*: stage T falls in the row "more MiB copied, or a worse
  number within D92" (None: the trade stated per sample), (iii) not deciding that row; stage I in
  the row "a D92 number now fails where the base passed" if Z10's reading stands as D.1's longest
  over the timed runs, and in stage T's row if the re-read decides the cell (ten timed runs of
  stage I over the two evenings, nine at 30.9 to 33.4 ms and one at 58.68; the base's ten at 33.4
  to 35.7) — that reading is the integrator's.

## Outcome (WS-Z4, 2026-11-21)

**Status: the outcome stated; the integrator's recommendation below is a draft. The administrator's
decision whether zoning is built waits (D133, 2026-11-21) for a third stage's readings: a frozen
code region, the image's immutable code objects in a region no collection copies or traces, its
re-forming priced, prototyped and read by D.5's form (slices WS-Z5 and WS-Z5r)** (F; D100: no pass
mark). Written by slice WS-Z4,
documents only, from WS-Z3r's readings (its notes above; `crates/mt-conformance/benches/RESULTS.md`,
"Zoning: the release machine's readings (WS-Z3r)") and the records behind them; no reading was
taken. Every quantity is in MiB copied (D102). The base is main 5369a32e (D.4's "main at 0.4.0",
the integrator's reading); stage T is read at N_Y = 16 MiB, its other N_Y and T1 in `RESULTS.md`.
The readings are the release machine's alone.

### The contested cell: rung 10 at 512 MiB under the reference executor, stage I

Two readings of one cell, each five timed runs of stage I and of the base alternating run by run:
hold Z10 (2026-11-20 00:22) and the re-read Z10r (2026-11-21 02:08, the integrator's word of
2026-11-20 08:17). Per timed run, the loop's one collection (the pause the sample reads around its
loop, one collection in every run of both settings), the collection requested after the loop
(`req_pause_us`) and D.1's number of that run, the larger of the two:

| hold | setting | the loop's collection, ms (runs 0 to 4) | the request after the loop, ms | D.1's number per run, ms | median of five | most |
|---|---|---|---|---|---:|---:|
| Z10 | the base | 32.17, 29.84, 30.41, 30.45, 30.19 | 35.66, 33.84, 33.90, 33.93, 34.04 | 35.66, 33.84, 33.90, 33.93, 34.04 | 33.93 | 35.66 |
| Z10 | stage I | 36.82, 30.63, 31.60, 30.55, 56.64 | 33.43, 31.40, 32.53, 31.45, 58.68 | 36.82, 31.40, 32.53, 31.45, 58.68 | 32.53 | 58.68 |
| Z10r | the base | 30.07, 30.07, 29.90, 29.96, 31.58 | 33.41, 33.67, 33.54, 33.66, 33.55 | the requests | 33.55 | 33.67 |
| Z10r | stage I | 30.17, 30.40, 30.35, 30.32, 30.50 | 30.89, 31.16, 31.19, 31.09, 31.14 | the requests | 31.14 | 31.19 |

**D.1's method, and the settlement.** D.1 fixes the pause number of a counted sample as "the longest
of the loop's collections of either kind; where the loop had no full collection, also the full
collection the sample requests after its loop, at the same setting; the larger of the two is the
number": a number of one run, its loop and the one request after it. D.1 takes WS-P8.2's and ADR-032
G.1's definitions "for the share" and fixes the pause number itself (the review's M1, which settled
which collections count, not how a cell's runs combine). For a cell's runs it names one rule, its
method, ADR-031 J.4's "medians of five"; and D.5's criteria (i) and (ii) judge the loop's longest
pause and a D92 number against "that sample's run-to-run spread", which a number per run has and a
maximum over the runs does not. **So by D.1's method the cell's pause number is the median of its
five runs' numbers: stage I 32.53 ms against the base's 33.93 in Z10, and 31.14 against 33.55 in
Z10r**, below 50 ms and below the base's in both holds. Stage I then falls in D.5's row "more MiB
copied, or a worse number within D92" (below).

**What the tables report for the base.** WS-Z3r's tables give every cell's pause number, the base's
as the build's, as the most over the cell's timed runs, the request's median beside: the base 35.66
ms (median 33.93) in Z10 and 33.67 (33.55) in Z10r. That is the form of WS-P8.2's and ADR-032 G.1's
tables ("the pause number is the most ... and the median of the runs' maxima beside it", WS-P9.1),
whose 50 ms column reads the most.

**The other reading, beside it (D75).** Read as those tables read it, the longest pause over the
cell's timed runs, stage I's number is 58.68 ms in Z10 against the base's 35.66: a D92 number
failing where the base passed, D.5's row "Leave it out" for stage I. On the re-read it is 31.19
against 33.67. Over both holds, one of stage I's ten timed runs lies above 50 ms (its request 58.68
and its loop's collection 56.64 ms), the other nine at 30.89 to 33.43 ms (the request) and 30.17 to
36.82 (the loop); the base's ten at 33.41 to 35.66 and 29.84 to 32.17. Under either reading no other
cell of either stage changes its side of 50 ms: rung 10 at 1 GiB fails in every setting, the base
too, and every other cell passes.

**The 58.68 ms run** (Z10's round 4) **was unmarked**: its round's CPU bracket read 2.4 % before
and 2.9 % after the round, whose first run it was; the hold's command that ran it, the whole grid
of 29 minutes, read 6.74 % after it, as 83 of the first evening's 93 tries did (WS-Z3r's notes: by
inference the command's own exit). Its record says more, beside the reading and explaining nothing
away: its count-up chose a knee of 4 copy threads after a prelude of 19.75 ms, where the cell's
other four starts chose 8 after 10.65 to 12.40 ms, and its request after the loop ran on 4 threads
(`last_threads`). Of Z10's 150 starts of the zoned build two chose 4 (141 chose 8, seven 15), both
stage I's under the reference executor and each the first run of its round (stage I under the
reference executor opens rounds 0, 2 and 4 of every cell: nine of the 150 starts): this one, and
round 2 at 128 MiB, whose request of 17.52 ms is that cell's most (its median 11.21). The base's
timed runs do not record their knee. The count-up is the build's default and the base's (ADR-032
D.4 to D.6; WS-P9.1 read a knee of 4 once among its starts); why these two starts chose 4 is not
established.

### D.5's rows, per stage

| Stage | (iv) correctness | (i) gain | (ii) harm | (iii) baseline | D.5's row, by D.1's method | under the other reading |
|---|---|---|---|---|---|---|
| I | holds | holds | more MiB copied, and worse numbers within D92 | fails | "more MiB copied, or a worse number within D92": **None, the trade stated per sample** | "a D92 number now fails where the base passed": Leave it out |
| T at 16 MiB | holds | holds | more MiB copied, and worse numbers within D92; no D92 number fails where the base passed | fails | the same row: **None, the trade stated per sample** | the same row |

- *(iv)*: C.4's determinism and the stage gates at 300 seeds passed on f1e562d1, the code read, in
  both stages; D.4's verifiers, seeded defects and image-suite runs on fed9bc61 (WS-Z3a's and
  WS-Z3b's notes), which f1e562d1 changes only in the young zone's rule; D39's three checks met in
  both stages (below). The one failure on fed9bc61's stage T gate was main's, failing in the base
  and v0.4.0 as well (WS-Z3r's notes).
- *(i)*: stage I copies less on every program of rung 11, its share falling beyond its spread (S
  0.62 → 0.51 %, spread 0.02); stage T copies less on every program of rung 11 (F 1 826 → 379 MiB)
  and its loop's longest pause on rung 10 at 512 MiB and 1 GiB at 15 workers falls from 30.55 and
  57.84 ms to 0.95 and 0.94.
- *(ii)*: stage I copies more on rung 10 at 1 GiB (1 094 → 2 175 MiB; 2 187 → 3 256 at 15 workers)
  and at 15 workers at 128 MiB; its numbers worsen within D92 on S (3.61 → 12.26 ms; 3.29 → 13.45),
  on F under the reference executor (2.64 → 10.04) and on rung 10 at 128 MiB by the most (13.32 →
  17.52; 9.22 → 10.75). Stage T copies more on rung 10 under the reference executor at 128 MiB (591
  → 836) and 1 GiB (1 094 → 1 640); its numbers worsen within D92 on S (13.20 and 14.40 ms), on rung
  10 at 128 MiB and 512 MiB at 15 workers (9.22 → 9.67; 30.55 → 31.86) and its share on rung 10
  (to 2.7 to 3.2 %, under 5 %); at 1 GiB at 15 workers 58.96 → 65.01 ms, both past 50 ms.
- *(iii)*: in both stages a third of §34.4's timed cells lie outside 1 + σ (below); it does not
  decide the row either stage falls in. Stage I's §34.4 rows were read at L0 alone (the
  integrator's cut of 2026-11-19).

### Statements per sample (D.5's form)

Each cell the base → stage I / stage T at 16 MiB. *MiB copied* over the run: rung 11 the whole run,
rung 10 its loop and the request after it; under the reference executor the exact counts, at 15
workers the timed holds' `gc-log` runs for rung 11 and the three untimed runs after the holds for
rung 10. *The pause number*: the tables' most over the timed runs, its source "L" the loop or "R"
the request after it, and for rung 10 the request's median of five beside it (the contested cell
above); rung 11 requests nothing after its work, so its run is its loop and its loop's longest pause
is its pause number. *Share* in % of elapsed; *footprint* the process's peak in MiB.

| sample | executor | MiB copied | pause number, ms | rung 10: the request's median, ms | the loop's longest, ms | share, % | footprint, MiB |
|---|---|---|---|---|---|---|---|
| S | reference | 2 284 → 1 720 / 1 722 | 3.61 → 12.26 / 13.20 | – | the pause number | 0.62 → 0.51 / 0.50 | 122 → 115 / 139 |
| S | 15 workers | 2 273 → 1 695 / 1 670 | 3.29 → 13.45 / 14.40 | – | the pause number | 0.67 → 0.58 / 0.55 | 127 → 120 / 147 |
| T1 | reference | 199 → 0.3 / 0.1 | 1.42 → 0.05 / 0.04 | – | the pause number | 0.16 → 0.01 / 0.00 | 83 → 75 / 91 |
| T1 | 15 workers | 199 → 0.3 / 0.2 | 1.34 → 0.07 / 0.06 | – | the pause number | 0.16 → 0.01 / 0.01 | 85 → 79 / 95 |
| T2 | reference | 140 → 17.2 / 14.8 | 1.27 → 1.23 / 1.43 | – | the pause number | 0.25 → 0.07 / 0.05 | 85 → 86 / 101 |
| T2 | 15 workers | 128 → 17.2 / 14.6 | 2.00 → 1.34 / 2.10 | – | the pause number | 0.22 → 0.10 / 0.07 | 87 → 88 / 104 |
| T3 | reference | 87.5 → 0.4 / 0.0 | 1.33 → 0.27 / 0.03 | – | the pause number | 0.43 → 0.03 / 0.01 | 89 → 77 / 91 |
| T3 | 15 workers | 100 → 0.6 / 0.1 | 1.66 → 0.55 / 0.07 | – | the pause number | 0.58 → 0.07 / 0.02 | 87 → 102 / 99 |
| T4 | reference | 37.5 → 0.4 / 0.1 | 10.09 → 0.08 / 0.08 | – | the pause number | 0.18 → 0.02 / 0.01 | 83 → 75 / 90 |
| T4 | 15 workers | 37.5 → 0.5 / 0.2 | 2.00 → 0.35 / 0.12 | – | the pause number | 0.27 → 0.04 / 0.02 | 84 → 81 / 97 |
| T5 | reference | 24.9 → 0.0 / 0.0 | 1.20 → 0.03 / 0.04 | – | the pause number | 0.18 → 0.01 / 0.01 | 82 → 75 / 90 |
| T5 | 15 workers | 24.9 → 0.0 / 0.0 | 1.54 → 0.06 / 0.05 | – | the pause number | 0.19 → 0.01 / 0.01 | 83 → 77 / 93 |
| F | reference | 1 826 → 766 / 379 | 2.64 → 10.04 / 3.13 | – | the pause number | 0.24 → 0.23 / 0.12 | 161 → 143 / 180 |
| F | 15 workers | 1 161 → 214 / 170 | 4.98 → 4.60 / 5.15 | – | the pause number | 0.71 → 0.53 / 0.65 | 258 → 246 / 245 |
| F1 | reference | 12.8 → 0.3 / 0.1 | 1.39 → 0.16 / 0.07 | – | the pause number | 0.22 → 0.04 / 0.01 | 127 → 129 / 129 |
| F1 | 15 workers | 12.9 → 0.3 / 0.1 | 1.63 → 0.29 / 0.21 | – | the pause number | 0.37 → 0.12 / 0.05 | 129 → 130 / 134 |
| rung 10, 128 MiB | reference | 591 → 554 / 836 | 13.32 L → 17.52 R / 8.52 R | 8.68 → 11.21 / 8.37 | 13.32 → 12.01 / 8.49 | 0.98 → 0.96 / 3.24 | 2 228 → 2 116 / 722 |
| rung 10, 128 MiB | 15 workers | 1 477–1 625 → 1 636 / 835 | 9.22 L → 10.75 R / 9.67 R | 7.84 → 8.61 / 8.61 | 9.22 → 8.05 / 8.43 | 2.53 → 2.49 / 2.92 | 1 021 → 910 / 722 |
| rung 10, 512 MiB | reference | 1 106 → 1 094 / 1 099 | 35.66 R → 58.68 R / 31.43 R; Z10r 33.67 → 31.19 | 33.93 → 32.53 / 30.07; Z10r 33.55 → 31.14 | 30.29 → 31.45 / 0.91 | 0.95 → 0.97 / 3.11 | 3 407 → 3 415 / 1 772 |
| rung 10, 512 MiB | 15 workers | 2 212 → 2 175–2 716 / 1 098 | 30.55 L → 31.61 R / 31.86 R | 28.22 → 31.24 / 30.34 | 30.55 → 26.55 / 0.95 | 2.78 → 2.45 / 2.74 | 2 505 → 2 336 / 1 787 |
| rung 10, 1 GiB | reference | 1 094 → 2 175 / 1 640 | 66.49 R → 58.30 R / 58.83 R, all past 50 | 63.36 → 58.19 / 58.21 | none → 52.28 / 1.06 | 0.00 → 1.63 / 3.17 | 4 648 → 4 578 / 2 857 |
| rung 10, 1 GiB | 15 workers | 2 187 → 3 256 / 1 639 | 58.96 R → 55.04 R / 65.01 R, all past 50 | 56.74 → 54.61 / 59.37 | 57.84 → 50.24 / 0.94 | 1.82 → 3.05 / 2.73 | 4 500 → 4 408 / 2 858 |

What the rows say, per stage:

- **Stage I** leaves the image's 12.5 MiB where it is at every minor collection, so every program
  of rung 11 copies less (25 % less on S, whose requested collections stay full, 134 and 135 of
  them, C.3; 58 to 100 % less on the others) and its share falls; T1, T3 to T5, F and F1 make no
  full collection. Its longest pause rises on S, from 3.3 to 3.6 ms to 12.3 to 13.5 ms (its one
  compacting full collection, WS-Z3a's serial slide of the old zone), and on F under the
  reference executor, to 10.0 ms (a minor collection); it falls on T1, T3, T4, T5 and F1. On rung
  10 the retained heap stays young (D.6), so each minor collection copies it whole: at 1 GiB the
  MiB copied rise 1.5 to 2 times, and the loop's one or two minor pauses read 50.2 to 52.3 ms
  where the base's loop had none or 57.8.
- **Stage T** tenures the churned `Array`s of rung 10 at their second survival, so its minor
  pauses stay at 0.9 to 1.1 ms at every heap (at 128 MiB one full collection the old zone's
  threshold forces reads 8.4 to 8.5 ms) and its pause number is the request after the loop, the
  whole copy as the base's (31.4 to 31.9 ms at 512 MiB, 58.8 to 65.0 at 1 GiB); it copies the
  `Array`s twice, at their first survival and when they tenure, so under the reference executor,
  whose base collects three times, once or not at all in the loop, it copies more at 128 MiB and
  1 GiB, and at 15 workers less at every heap (0.5 to 0.75 of the base's). Its share on rung 10
  rises to 2.7 to 3.2 %. Rung 11 as in stage I, with F's MiB falling further (379; 95 at 64 MiB)
  and S's pause number its compacting collection's, 13.2 to 14.4 ms (11.5 to 14.3 at the other
  N_Y). D.6's expectation for the old zone's pre-touch is not borne out: the request after the
  loop at 1 GiB reads 58.1 and 58.7 ms with and without it.

**§34.4's rows** (D100; ADR-021 E.1's categories, ADR-026 A.1's σ).

- *Stage I* (L0): D39's three checks met, 10.48×, 9.00× and 5.56× cold against the base's 9.61×,
  8.87× and 6.01× (D38's row at least 5×); of 743 timed cells 265 lie outside 1 + σ and 138 below
  1 − σ: `gc-heap`'s requested full collections 0 to 21 % slower (19 of 26 cells outside),
  `gc-rate`'s allocation rows faster (34 of 50 below), the soak's pauses at 0.14 of the base's,
  `strings` 73 of 130 outside (up to +21 %); ADR-032 G.3's guard rows 14 of 39 above 1 + σ (the
  interpreter's `SmallInteger` and `loop` rows +1.8 to +3.4 %, `family_costs --only scaling` up to
  +5.4 %; the `garbage` row 32 to 36 % faster); G.2's shapes' full collections 0.90 to 1.51 times
  the base's (the long chain 1.42 to 1.51).
- *Stage T* (L0 and L1): D39's checks 10.22×, 8.96× and 5.89× (L1 9.52×, 8.48×, 6.01×); 238 and 303
  of 743 cells outside 1 + σ, 99 and 82 below 1 − σ: `gc-heap` 25 and 23 of 26 outside, `gc-rate`
  27 and 26 below, the soak's pauses at 0.12 and 0.13 of the base's, `strings` 72 and 75 of 130;
  G.3's guard rows 12 of 41 above; G.2's shapes 1.01 to 1.47 times, the open attempts 0.92 to 0.96.
- *Both*: `Plain`'s medians 0.3 to 1.7 % above the base's over the three configurations, at or
  just outside σ; the checks' operations within −6.5 to +9.5 % of the base's.

**Memory, (v)** (each process's peak footprint; the default ceiling a quarter of the release
machine's 128 GiB, every footprint read at most 4 648 MiB, the base's on rung 10 at 1 GiB):

- *Stage I*: rung 10 from 11 % below to 0.2 % above the base's (0.89 to 1.00 times); rung 11 75 to
  246 MiB against 82 to 258, from 18 MiB below to 15 MiB above the base's; the gates' broad soak
  (40 seeds, 15 workers, untimed) 225 MB peak resident against the base's 190.
- *Stage T*: rung 10 0.32 to 0.71 of the base's (0.3 to 0.9 over N_Y), the old zone's pre-touch
  249 to 296 MiB of it at 1 GiB; rung 11 2 to 20 MiB above the base's (F at 15 workers 13 below;
  at 64 MiB S 236 and F 266 MiB against 121 and 160); the gates' broad soak 165 MB against 190.

**The adverse samples, beside** (blocking nothing, question 4), in MiB copied over the loop, the
base → stage I / stage T at 16 MiB (T at 4 MiB, T at 64 MiB and T1 in `RESULTS.md`):

| sample | reference executor | 15 workers |
|---|---|---|
| rung 3, the 1 MiB window | 201 → 189 / 137 | 726 → 202 / 137 |
| rung 3, the 8 MiB window | 197 → 190 / 1 005 (T at 4 MiB 4 061) | 854 → 553 / 1 005 (T at 4 MiB 4 374) |
| rung 3, the 32 MiB window | 217 → 214 / 3 944 (T at 4 MiB 4 131) | 932 → 1 279 / 3 876 (T at 4 MiB 5 015) |
| the `serve` soak, ten minutes | – | 4 662 → 33.2 / 5.4, no full collection against 373 |

Rung 3 is D.6's adverse case for stage T: objects that outlive two minor intervals tenure and die
old, so in the 8 and 32 MiB windows stage T at 4 and 16 MiB and T1 copy 5 to 21 times the base's MiB
under the reference executor and 1.2 to 5.4 times at 15 workers, the old zone's threshold forcing
5 to 10 full collections under the reference executor and 25 to 46 at 15 workers, where their
pauses sum to 72 to 331 ms against the base's 46 and 39; T at 64 MiB 0.3 to 4.6 times in those
windows. Stage I copies the window about as the base does (0.94 to 0.99 times under the reference
executor; 0.28 to 1.37 times at 15 workers). The `serve` soak collects in the young zone alone in
every zoned setting, its pauses summing to 5 to 83 ms against 391, the longest 0.11 to 1.52 ms
against 2.28.

### The integrator's recommendation (a draft of WS-Z4; the decision deferred by D133)

D.5's table gives neither stage "Build" (each harms some counted sample) and, by D.1's method,
neither "Leave it out" (no D92 number fails where its base passed, and (iv) holds). For both stages
the recommendation is therefore **None: the trade stated per sample**, with (v) beside, for the
administrator to weigh (D.5; D100). Stage I falls in "Leave it out" under the other reading of the
contested cell (above); that reading is the administrator's to weigh as well.

**Stage I: none; the trade.**

- *What it gains*: rung 11 copies 25 to 100 % fewer MiB (the image's 12.5 MiB at every
  non-requested collection) and spends less of its time in pauses (S 0.62 → 0.51 %; T1 to T5 and F1
  0.16 to 0.58 % → 0.01 to 0.12 %); the longest pause falls on five of its eight programs (1.2 to
  10.1 ms → 0.03 to 0.55); the `serve` soak, beside, copies 33 MiB against 4 662 with no full
  collection; §34.4's soak pauses fall to 0.14 of the base's.
- *What it costs*: rung 10's retained heap is copied whole at each minor collection (D.6), so the
  1 GiB churn copies 1.5 to 2 times the base's MiB and its loop's minor collections pause 50 to
  52 ms (the base's loop: none under the reference executor, 57.8 ms at 15 workers); S's pause
  number rises to 12.3 to 13.5 ms (the prototype's serial slide of the old zone, below) and F's to
  10.0 ms under the reference executor, all within D92's 50 ms; the contested cell as stated above;
  about a third of §34.4's cells outside 1 + σ at L0, `gc-heap`'s requested full collections up to
  21 % slower, G.2's full collections up to 1.51 times, the interpreter's guard rows +2 to +3 %.
- *(v)*: footprint within −11 % and +0.2 % of the base's on rung 10, within −18 and +15 MiB of it
  on rung 11.

**Stage T: none; the trade.**

- *What it gains*: rung 10's loop pauses fall to about 1 ms at 512 MiB and 1 GiB (30.3 to 57.8 →
  0.9 to 1.1 ms), and at 15 workers it copies 0.5 to 0.75 of the base's MiB at every heap; rung 11
  copies less still than in stage I (F 1 826 → 379 MiB; 95 at 64 MiB); the `serve` soak, beside,
  5.4 MiB against 4 662; §34.4's soak pauses 0.12 to 0.13 of the base's; the footprint on rung 10
  0.3 to 0.7 of the base's.
- *What it costs*: the counted pause number on rung 10 stays the request after the loop, the
  whole copy, so the 1 GiB churn still fails 50 ms (58.8 to 65.0 ms, as the base's 59.0 to 66.5)
  and the pre-touch does not change it; under the reference executor rung 10 copies more at 128 MiB
  and 1 GiB (the `Array`s copied twice) and its share rises to about 3 %; S's pause number 13.2 to
  14.4 ms (the same serial slide); rung 3, beside, copies up to 21 times the base's MiB with up to
  46 forced full collections; §34.4 much as stage I's, at both layouts, G.2's full collections up to
  1.47 times.
- *(v)*: footprint 0.3 to 0.9 of the base's on rung 10; 2 to 20 MiB above it on rung 11, up to
  115 MiB above at N_Y = 64 MiB.

### What either decision brings (F)

- **Zoning built** (stage I, stage T or both; stage T is built on stage I's zones, A.4's tenuring
  and A.8's young floor added, so building it carries stage I's barrier and minor collections):
  F's set of slices, planned then by this record's amendment, about L — the zones on Windows'
  reservation arm and under `--zeroed-semispaces` (the prototype compiled Windows with zoning off,
  and no x86-64 machine read it), the `PointerBody` hardening, per-worker roots, since E.2's trigger
  fires on rung 11 at 15 workers (the roots 41 to 83 % of median minor pauses of 0.04 to 0.26 ms on
  S, T1, T3, T4 and T5 in both stages and on F1 in stage I), D.4's verifiers as gates, C.3's
  `collectYoungGarbage`, the documents and the gates —; J0 follows its release, the JIT's design
  round waiting for it (the Consequences). The readings add what the amendment would carry: the
  young zone's rule as f1e562d1 fixed it (a zoned collection's ĉ over both zones' copied words);
  the old zone's compaction as ADR-034's parallel slide, not the prototype's serial one (WS-Z3a's
  departure 6; below); D115's cards; old weak objects and ephemerons settled whole (WS-Z3b's n7) or
  C.2's per-slot form.
- **Zoning not built**: the no-op store site stays (D101; shipped since 0.5.0, its bypass test in
  `scripts/check.sh`), J0 follows WS-Z4 and takes B's contract as an input; the prototype stays on
  its branches, never merged, and C.3's young requests do not ship.

Either way ADR-031 gains its outcome note after the decision (the integrator's, "Amendments to
earlier records"), this record's status follows the decision, and sliding compaction, released in
0.5.0, is unaffected (D102).

### What WS-RC6's shadow slides change for the old zone's slide (S's 12 to 14 ms)

Nothing in what was read. S's pause number in both stages and at every N_Y (11.4 to 14.4 ms in the
`gc-log` runs of the rung 11 holds, against the base's 2.5 to 3.6) is its one compacting full
collection, 1.65 M words (12.6 MiB) of the old zone slid serially on the leader after the parallel
mark (WS-Z3a's departure 6). That slide does not run ADR-034 A.4's parallel plan, so it has no chain
of waits for shadow slides to cut (D132; WS-RC6 is on its branch from c5ec27cd, its rows not yet
timed on the x86-64 machines and not yet reviewed).

For a build the change is small, derived and not read. A built old zone compacts by ADR-034's slide
(E.3). The base's compaction of S's heap with that slide (the same 1.65 M words, 1.61 to 1.63 M of
them moved) reads 2.5 to 3.6 ms in the same holds, its chain of waits 166 to 294 regions, its slide
1.0 to 1.7 ms and its mark 1.0 to 1.8 ms (the base's `gc-log` records; main 5369a32e, before the
shadows). WS-RC6's cap of 256 regions, with its floor's one buffer for a compaction of 257 to 4 095
regions (S's old zone is about 805), cuts only the chains above 256, to 257 or 258. So S's number in
a build would be expected near the base's 2.5 to 3.6 ms, with or without the shadows, rather than at
12 to 14 ms; the shadows bound the near-whole slides of large heaps (the `switch` row's chains of
1 217 to 35 453 regions, WS-RC5 and WS-RC6), not this one. G.2's shapes' full collections (1.01 to
1.51 times the base's) may hold the same serial slide; that bench does not separate it.

## Stage C, the frozen code region (the administrator's decision D133; an amendment of 2026-11-21)

*The administrator, 2026-11-21 (D133), shown WS-Z4's outcome: "Please prototype and measure this to
have a better decision base." And the same day, on a replaced method left in such a region: the
region needs a collector that reclaims it and re-forms it (VisualWorks' perm space and its perm save
the analogue).* A third stage of A.1, beside I and T and independent of them: it needs no zone, no
store barrier and no remembered set. Designed and prototyped by slice WS-Z5 on a branch that never
merges (its notes below), read by D.5's form against the base, stages I and T beside, by WS-Z5r. The
integrator's word of 2026-11-21 on the check-in: build it as designed (the feature `frozen`, the
default build's text the base's), price the re-form without building it, freeze every completed
value of the image (the code-only variant a census row), read E's rule on the semispace's own live
words with the region counted in the floor as one row for S and the `serve` soak, and fix the forged
receivers the census found as a slice of their own (WS-K33).

**G.1 What the region holds, and when it is made.**

- *The rule* (`mt_heap::frozen::select`, over the words the load placed): seeds every
  `CompiledMethod` and `CompiledBlock`, every `Symbol`, `nil`, `true` and `false`, and after the
  code's closure every completed value of the image (value branch, COMPLETED: §1.3, never written
  after completion); from a code object's header slots `TEMPS`, `PRAGMAS`, `PRIMITIVE`, a block's
  `MANIFEST` and `SOURCE`, the target and recursively the `Array`s and `CaptureManifest`s of tag 0
  or 1 it holds (the code's inner objects: the lowering writes them before the method exists for
  anyone else, and only code refers to them); from a code object's literal slots, the read-only
  literals (`Array`s and `CapturePlan`s of tag 1) that are **no binding**. Excluded by name: the
  globals' and every class's class-variable bindings (698 on the census's image), which code
  modification rebinds in place (`globalAtPut`'s `rebind`) though a sealed binding carries tag 1:
  for an identity object "tag 1" is not "immutable". *What the walk does, exactly* (the review's
  note): the seeds — methods, blocks, Symbols — are taken by their class, not their tag (every one
  on the image is tag 0 or tag 1); the inner mark passes on through every object the walk takes
  from a header or a literal slot, a value or a literal `Array` among them, so that an `Array` or a
  `CaptureManifest` of tag 0 or 1 reached so, at any depth, is taken as the code's inner object.
- *What that is*: on the census's image (main c5ec27cd, 13.72 MiB walked) 163 750 objects, 13.00
  MiB, 94.7 % of the image's words; on the prototype's (1bddb627, 13.87 MiB) 165 541 objects, 13.15
  MiB, 94.8 %. The code-only variant (no value but those code reaches): 12.05 and 12.19 MiB, 87.8 %.
  What stays copied: about 0.72 MiB — method dictionaries and their arrays, class and metaclass
  objects, bindings, the symbol table's array, the globals table, the runtime's tables.
- *When*: at every session's load (`Heap::load_configured` where `HeapConfig::frozen` asks; `run`,
  `test`, `serve`, `verify`, `mcp`), never at the image's build. Image format 1, bytecode 2 and
  runtime layout 10 unchanged. *Not built, a format question*: the build lays the region out and the
  image carries it as a segment, so that a load could map it without the rule's walk.

**G.2 Where it lies, and the address test.**

- The region is a space of its own at `base + 2·SPACE_STRIDE`, a mapping of exactly the selected
  words (`mt_platform::Mapping`, as the semispaces' since D130), filled once at the load, never
  carved, flipped or given back until the heap is dropped. `locate` masks `(off >> SPACE_SHIFT) & 3`
  over four spaces (the semispaces 0 and 1, the region 2, an empty 3; `SharedHeap` declared
  `repr(C)` so that `active` stays where an acquire load reaches it, as WS-Z3a found); the
  count-up's scratch heap moves to `base + 4·SPACE_STRIDE` (A.2's move). Windows compiles it off.
- *The address test*, wherever the collector meets a reference: the reference lies in the region's
  stride (`space::in_region_range`, a precise range, so that a corrupt reference elsewhere still
  fails the from-space's index assertion) — then it is left as it is.
- *The heap rule* (ADR-032 E) counts the region's words with the live ones in its floor
  `max(L, initial − L)` (each heap's `Rule::floor_extra`, set at the load that formed its region)
  and in E.5's threshold after the load — the base's index over the live and the region's words,
  less the region's, so that the first collection too falls a base's budget above the load (the
  review's M1: it fell a region's words late before) —, so that collections fall where the base's
  do and the MiB comparison is clean (the integrator's word of 2026-11-21,
  14:00, on the counts: it removes the one harm they showed, rung 10 at 1 GiB); L, B* and ĉ stay
  the semispace's own readings. *The alternative read* (`MANYTALK_FROZEN_FLOOR=own`, a row for S,
  rung 10 at 1 GiB and the `serve` soak): the floor on the semispace's own L, as stage I's young
  zone reads its own (A.8), which falls from about the image's words to `initial` less L, so
  collections at the floor come about twice as often, each copying a fraction of today's. A ceiling
  and a fixed heap count the region's words once (`HeapConfig::region_words`), so that held cells
  compare with the base's (B.2's copy-or-compact test and `never`'s twice-live check too).
`RuntimeDiagnostics`' live words and heap figures count the semispace alone; the region's words
are reported by `MANYTALK_FROZEN_REPORT`.

**G.3 How a collection treats it.**

| | Every collection, a copy or a compaction |
|---|---|
| Copies | The semispace's reached objects as today; nothing of the region |
| Roots | Every root holder as today, and **the outward list's slots** |
| The region | Neither copied, marked nor traced; references into it left as they are by the address test |
| Weak objects and ephemerons | As today; a referent or a key in the region counts as reached |
| Symbol table | Weak and compacted as today; a Symbol in the region is kept |
| `IdTable` | Rebuilt as today; the region's entries carried over unchanged (their keys never move) |
| Tag census | As today: the region holds tags 0 and 1 only, which no census counts |
| Discarded chunks | As today; a region object is the image's committed state, in no chunk (`attempt_of` answers none) |
| Method and operation caches | Emptied as today; the method cache's index, by the selector's address, is stable for the image's selectors (a layout effect, reported, D75) |

- *The outward list* replaces the remembered set: made at the load, the region's slots that refer
  out of it — 19 496 on the prototype's image, to 1 426 objects: the methods' `CLASS` slots (to
  class and metaclass objects) and the bindings (sealed ones of tag 1, `var` ones of region 0), held
  by methods, blocks and a few package values. A slot of the list is a root of every collection: the
  copy forwards it and stores the new address into the region (the collector's own store, inside the
  stop), a compaction's `Mark` visit marks its target and its `Rewrite` visit maps it. Since nothing
  else stores into the region (G.4), the list never changes after the load, and no region slot ever
  refers to an object newer than the load.
- *At the load* the region is formed before the heap: the selected objects are laid out in address
  order, each one's from-space header made a forwarding one to its region address, and every oop
  slot of the region is a root of the load's copy, which relocates it in place — a selected object
  answered at its region address, any other copied —; then the outward list and the region's
  `IdTable` entries.

**G.4 Why no barrier.** Nothing stores into the region after the load (the census's proof, the notes
of WS-Z5): the barrier refuses a tag-1 store (`Immutable`) and a tag-0 store (`Ownership`) of
Smalltalk code, its byte and word paths too; the trusted writers refuse tag 1 and write a tag-0 code
object only while the lowering builds it; the in-image compiler's install writes the method
dictionary, never the method; a method's category or source changes only by a new method
(`MethodSave`); retagging needs ownership, which no tag-0 or tag-1 object has; Level 0's guarded
mode refuses every tag-0 and tag-1 write; a rollback restores only slots a transaction wrote through
the barrier; the image is saved only by `manytalk build`, whose heap has no region. **Stage C
requires WS-K33's and WS-K34's refusals**: three trusted primitives took their targets from a forged
receiver (the census's finding; fixed by WS-K33), and a closure copied by `shallowCopy` with an
outer context of the program's making had `StoreOuterTemporary` write a region method's literal
slot (`exec.rs`; the review of this branch, confirmed by the region verifier's write guard; fixed
by WS-K34, which takes a closure's block and outer context only where the runtime made them).
WS-K34's open m1 — a closure over another runtime context of its own process — wrote that `Context`
alone, and no `Context` is ever frozen: the rule takes no object of that class (not code, a value, a
Symbol, an `Array` or a manifest). Slice WS-K40 closed it (2026-11-24 11:06; its review's fixes
12:53): nothing stores into a `BlockClosure` on a program's behalf — `instVarAt:put:` and
`basicAt:put:` signal `OwnershipError`, the string builder and `exceptionSignal` fail, and since the
administrator's decision D141 a method is installed only in the class it was compiled for or a
subclass of it (§28.3), so that no receiver-variable store reaches a closure, at no cost per store
—, which binds a closure and its copy to the block, context and receiver the runtime made it over;
the activation refuses a closure without the runtime's three slots (§6.8.1, §28.2; no layout
changes). Of the headers only HAS_ID is ever set in the region (`objectId`), with its `IdTable`
entry. So B's store site stays the shipped no-op (D101): stage C adds nothing to a mutator's path
but `locate`'s wider mask.

**G.5 A full collection, the image's save, a method replaced, `become:`, the class table.** There is
one kind of collection, and every one skips the region, requested ones too (stage I's stay full,
C.3). Only `manytalk build` saves, from a heap no load gave a region (the prototype asserts it); a
running image's save (M10) would copy the region's live objects as from-space objects, the image
format 1, the next load forming a fresh region — the re-form at a save (G.7). A replaced method (an
install, a `MethodSave`, a class reshaped, a package removed) and what only it reaches stay in the
region as floating garbage, its outward slots keeping their targets alive (an old class after a
reshape); bounded by G.6. `become:` (§28.5, M10) is not built: should it be, a region object is
never its argument, and a `become:` of an outward target is a stop that rewrites the outward slots
as every other reference. The class table's `name_symbol` (in the region) and `class_object`
(outside) are traced as today; a method's `CLASS` slot follows its class through the outward list.

**G.6 Where new code lives, and the region's garbage.** New code lives in the ordinary heap, copied
as anything else (a method with its blocks and literals about 1.6 KiB). So **the region never grows,
and its own garbage is bounded by its own words (13.15 MiB on the prototype's image), whatever the
code churn**: a method compiled after the load never enters it, and a second replacement frees
ordinary heap. *What that garbage keeps alive is not so bounded* (the review's m3): a dead region
object's outward slots stay roots, so a class the code named and a package's removal took away, its
class variables' values and a removed global's value stay reached — semispace objects copied at
every collection though garbage, bounded by what the image's code named at the load and what that
reaches, until a re-form (G.7) or the next load. Read untimed, by the measuring build
`frozen-census` (the rule's selection followed through the base's collections by forwarding headers)
and again by the region verifier's mark on the prototype:

| workload | saves | region garbage after the first pass | after the last pass |
|---|---:|---|---|
| `Kernel-Collections` re-saved whole (20 classes, 357 methods), 5 passes | 1 785 | 0.20 MiB (26 553 words, 3 174 objects) | the same |
| `Kernel-Compiler` re-saved whole (48 classes, 919 methods), 3 passes | 2 757 | 0.78 MiB (102 057 words, 9 991 objects) | the same |
| the `serve` soak, 10 minutes, 4 sessions, 15 workers | 2 626 | none (its saves are new code) | none |

What only dead region objects' outward slots keep alive in the semispace (m3), read untimed by the
region verifier's mark (`kept_words` in `MANYTALK_FROZEN_REPORT`'s line, the test build): none
on both recompile workloads (a replaced method's outward slots name what lives on — its class,
bindings, the class table's objects) and none after `Examples-ProgrammingModel`'s 53 classes removed
one by one (`ClassRemoval`), the class table keeping every record it defined, so that a removed
class and what it holds stay reached through it whatever the region does. The case the bound
misses is a removed global's value, or a class no table names, that only dead region code names;
none of the workloads reaches it.

*Not taken*: new code appended to the region, which would need a promotion step a copy cannot decide
by an object's header (the code's inner `Array`s are told apart only by the path that reaches them)
and would grow with the churn, a re-form then necessary.

**G.7 The re-form, priced and not built.** In one stop: a full mark of the heap from the roots, the
region traced as any object and the outward list no root; the region's marked objects slid down in
address order (ADR-034's summary and slide over its range); every reference into it — the
semispace's slots, the roots, the region's own — mapped by the slide's offsets; should new code be
folded in, the rule run over the live semispace from its live code and those objects copied above
the slid top with forwarding headers; then the stop's copy of the semispace, whose `fwd` maps region
references through the slide; the outward list remade by a walk of the new region. Its cost is a
full mark of the live heap and a slide of at most the region's words beside the copy a full
collection makes anyway: about a compaction of the whole heap. *When*, with no threshold fixed
before readings (D102): at the image's build or save (free: the next load re-forms); at an explicit
request, `RuntimeDiagnostics collectCodeGarbage` (D6: a class-side selector beside
`collectGarbage`); under a ceiling, where the region's garbage would make the heap compact or report
out of memory (ADR-034 B.2's physical test, the garbage in its count). None without a ceiling: the
garbage is bounded (G.6). Building it is about M (the mark over two spaces, the region's slide and
mapping inside the copy, the fold-in, its verifier and seeded defects, the request's primitive), no
format change; whether it is built is part of the administrator's decision. Its timed upper bound is
WS-Z5r's row: the base's requested compaction of each counted sample's heap (WS-Z5r's notes: rung
10's request 41, 63 and 116 ms at 128 MiB, 512 MiB and 1 GiB under the reference executor).

**G.8 The verifiers.** The heap verifier (`heap-verify`) knows the region: a reference may reach an
object's first word in it; its headers valid, none forwarded or marked; every region slot an
immediate, a region object's or an active one's first word; the slide's check skips region
references. The region verifier (the test build `frozen-verify`, with the heap verifier): a write
guard in every physical store; after every collection the region against its load's snapshot (only
the outward slots and HAS_ID may differ), the outward list exactly the region's oop slots that refer
out of it, and the symbol table holding every region Symbol it held at the load; and, under
`MANYTALK_FROZEN_REPORT`, before a requested collection (or every collection,
`MANYTALK_FROZEN_MARK=every`) a mark of the whole heap that counts the region's garbage. Seeded
defects (`MANYTALK_FROZEN_DEFECT`), each caught by its verifier: a store into a region slot (the
guard); an outward slot left out of the list (the heap verifier: a region slot refers outside the
active semispace after the next copy); the region's `IdTable` entries dropped (the heap verifier's
`IdTable` check); a region Symbol dropped from the symbol table (the region verifier's count).
*Amended 2026-12-11 (slice WS-K87; its notes below):* the same checks after the same collections,
cheaper — the region verifier's bitmaps kept with its snapshot while the lists they were built
from stand, every word still compared at every check, 64 words at a time; both verifiers' scans
spread over the collection's threads through the heap's job slot, the fault the one a scan in
order finds first; three more seeded defects, made after the bitmaps were kept (`cached-word`,
`cached-header`, `cached-outward`), each caught by the region verifier at the next collection.

**G.9 D.5 for stage C.** The same criteria (i) to (v) against the base, stated per sample beside
stages I and T (WS-Z3r's readings, their own base 5369a32e). The base is the same commit at two
settings, Z3a's pattern: the branch's default build, whose `__TEXT,__text` is main's with WS-K33
byte for byte, and its build with `frozen`. Read beside: the load's time with the rule's walk; the
outward list's trace (`gc-log`'s roots); the region's garbage on G.6's workloads; the re-form's
priced row; the method cache's lookups. *What the record lets one expect* (derived, then counted
untimed by WS-Z5, its notes): every collection skips 13 MiB of the image's 13.9, requested ones
too, at the base's collection points, so rung 11 and the `serve` soak copy a fraction of the base's
MiB and their pauses lose the image's copy; rung 10 saves 1 to 9 % of its MiB and its pause number
stays the retained heap's copy; §34.4 meets no barrier, `locate`'s mask and the stable method cache
index its only change on the interpreter's side; the footprint loses a semispace's copy of the image
where the heap is large and gains about the region's words where it is small (the semispaces keep
the base's budget).

**G.10 What stage C does not do.** No zone, no tenuring, no barrier, no remembered set, no header
bit, no format change. It composes with stages I and T — the region outside both zones, stage I's
old zone then holding the image's 0.72 MiB of mutable objects — and is not built with them here.

## Implementation notes of slice WS-Z5 (ADR-033 stage C, D133; 2026-11-21)

On branch `ws-z5` from main c5ec27cd, main 858ebb13 and WS-K33 merged in (never merges, never
pushed), on the release machine: the census, the design (stage C above, sent to the integrator
before anything of the region was built), the prototype and its gates. No timing was read
(WS-Z5r's). `crates/mt-conformance/benches/RESULTS.md`, "Zoning: the frozen code region's census and
prototype (WS-Z5; D133)", has the tables.

**What was built** (never shipped; Windows compiles all of it off).

- *The rule and the census* (`mt_heap::frozen::select`; mt-boot's example `frozen_census`, which
  reads the compiled-code layout from `mt_bytecode` and agrees with the rule's counts word for word;
  the measuring build `frozen-census`, which follows the rule's selection through the base's
  collections by forwarding headers under `MANYTALK_FROZEN_CENSUS`).
- *The region* (`mt-heap`'s and `manytalk`'s feature `frozen`; `mt_heap::frozen::region`;
  `HeapConfig::frozen`, set by `manytalk`'s session under the feature, `MANYTALK_FROZEN=0` keeping
  one space): G.1 to G.5 as written — the region formed at the load before the heap (the selection
  laid out in a mapping of its own, from-space headers forwarding, every region slot a root of the
  load's copy), `locate` over four spaces with `SharedHeap` declared `repr(C)`, the address test in
  the copy (`fwd`, the batched claims, the application-weak treatment), in `key_state`, the symbol
  table's settlement and the weak pass, and in the compaction (its mark, its slot rewriting, its key
  states, its weak and symbol passes, `nil`'s mapping, the `IdTable`'s rekeying); the outward list
  traced as roots by the copy (`Visit::Copy`) and the compaction (`Mark`, `Rewrite`); the
  `IdTable`'s region entries carried over; `Heap::attempt_of` answering committed state for a region
  object; the count-up's scratch heap at four strides; a ceiling and a fixed heap counting the
  region once (`HeapConfig::region_words`); the save asserting no region (G.5); the region's words
  in the heap rule's floor by default, `MANYTALK_FROZEN_FLOOR=own` the alternative read; the report
  `MANYTALK_FROZEN_REPORT`.
- *The verifiers* (G.8): the heap verifier extended to the region; the test build `frozen-verify`
  (the write guard, the snapshot, the outward list's exactness, the symbol table's count, the
  garbage mark under `MANYTALK_FROZEN_REPORT`, at every collection with
  `MANYTALK_FROZEN_MARK=every`) and its four seeded defects (`MANYTALK_FROZEN_DEFECT`);
  `crates/manytalk/tests/frozen.rs`.

**The census, answered** (ADR-033 G.1, G.3, G.6; the brief's first item).

- *The image by class*: 175 654 objects, 13.87 MiB on the prototype's image; Strings 6.30 MiB,
  `Array`s 3.12, methods 1.31, blocks 1.12, `ByteArray`s 0.92, manifests 0.53, Symbols 0.40, class
  and metaclass objects 0.16.
- *Immutable by the runtime's rules*: G.1's selection, 165 541 objects, 13.15 MiB, 94.8 % (code only
  12.19 MiB, 87.8 %). *The trap*: a sealed binding carries tag 1 and `globalAtPut` still rebinds it
  in place (`rebind`), so the rule excludes bindings by name, not by tag.
- *The store paths* (a reading of every physical store's callers, `mt-interp`, `mt-facilities`,
  `mt-authority`, `mt-tx`, `mt-values` and `manytalk`, by the object each can write): the barrier's
  slot, byte and word writes dispatch on the tag (tag 1 `Immutable`, tag 0 `Ownership`); the trusted
  writers refuse tag 1; `set_tag`'s callers retag only fresh objects, bindings at code modification
  and a subregion's members of the caller's own region (tags 2 and up); `complete_value` refuses a
  completed object; `basicResize` refuses tags 0 and 1; no write anywhere names a compiled method's
  or block's slot after the lowering; header bits 6 and 7 have no writer; the GC mark is the
  collector's alone; HAS_ID is set by `objectId` on identity objects, region ones included (G.4).
  **Three trusted primitives took their targets from the receiver after a shape-only check**, so a
  forged receiver had them write a tag-0 object: `behaviorInstallMethod` and
  `behaviorRemoveSelector` (an instance of `Object class` made by `basicNew`, its method
  dictionary's `METHODS` array a `CompiledMethod`, whose literal slot each overwrote) and
  `regionRegisterRange` through `append_registration` (a `RegionControl basicNew: 4` naming the
  caller's own region, its `FOOTPRINTS` a `CompiledMethod`, whose arity slot received a
  `FootprintDescriptor`). Main's latent hole, which under a region would leave a region slot outside
  the outward list; fixed by slice WS-K33 (the integrator's word: standalone commits on branch
  `ws-k33` from main 858ebb13 — the three tests first, failing, then the class-table check for
  behaviors and the runtime tag for controls — brought to main with a review of their own, merged
  into this branch).
- *The outward slots and the pointers in*: G.3; RESULTS.md's census.
- *The saving per collection*: the selection's 13.15 MiB at every collection, requested ones too.
  Derived for the check-in on WS-Z3r's base counts (its image 12.5 MiB, about 11.8 MiB a collection
  at 94.8 %), at the base's collection points: S 2 284 → about 160 MiB, T1 199 → 10, F 1 826 → 375,
  rung 10 591, 1 106 and 1 094 → 544, 1 082 and 1 082, the `serve` soak's 4 662 → 260; counted
  since (below, "The checks"), at the build's default: S 2 820 → 210, F 2 045 → 401.
- *The region's garbage*: G.6's table — flat after a first pass, bounded by the region's words.

**The checks** (the brief's fourth item) ran on two builds: **1bddb627**, the floor on the
semispace's own L as first built, and **cee2e916** (with c8676b46's rustdoc fix), the region
counted in the floor, the default the readings use (the integrator's word of 2026-11-21 14:00). The
table names each check's build; those of 1bddb627 that depend on collection points were run again
on the default.

| Check (the brief's list; D.4's as WS-Z3r ran it) | Where | Result |
|---|---|---|
| The image suite, the region formed | `manytalk --features frozen`, both executors, seed 1 | 1 952 tests, 1 822 passed, 0 failed, 130 skipped in each, as the base; on 1bddb627 and again on cee2e916 |
| With `--level0` and `--level0=broad` | the same binary, both executors | 1 870 passed, 82 skipped; 1 905 passed, 47 skipped; 0 failed in each of the four |
| The heap verifier and the region verifier under GC stress | `--features frozen-verify` (with `heap-verify`), `MANYTALK_GC_STRESS=10000`: the reference executor, 15 workers, 15 workers under `--gc-compact always` | all three passed, 1 822 each, on the builds before 1bddb627 and again on cee2e916's (1 570, 1 526 and 1 525 collections, every one verified: the region against its snapshot, the outward list, the symbol table's count, the heap verifier over both spaces, every compaction under `always` too) |
| The seeded defects (G.8) | `MANYTALK_FROZEN_DEFECT`, `crates/manytalk/tests/frozen.rs` | each caught by its verifier: `store` the write guard, `outward` the heap verifier (a region slot refers outside the active semispace after the next copy), `ids` the heap verifier's `IdTable` check, `symbols` the region verifier's count; the run without a defect passes |
| C.4's determinism | `tools/gc_checks.py determinism`, the `frozen,gc-log` build, seeds 1..300 over the stage gates' interleaving rows at one copy thread twice, at 15 and under the count-up | on 1bddb627 all three forms passed: GC stress (1 000; 13 972 collections), `--heap-fixed 16M` (900), GC stress under `--gc-compact always` (13 972, each seed also copied at one thread alike); on cee2e916 GC stress passed again |
| The stage 6 to 8 gates at 300 seeds | `scripts/stage8-gate.sh --seeds 300 --no-build` over the frozen binaries (`target/release`, `target/fi`, `target/l0t`, each with `frozen`) in a `git archive` of the build, under the measuring lock | on 1bddb627 all three passed (12:38:30 to 13:49:37): stage 6 (290 rows), 7 (292) and 8 (300), every test of stages 1 to 8 over 300+ seeds; the soaks at 15 workers flag off 903 passed of 1 033 (130 skipped), restricted Level 0 951 (82), broad 986 (47), 0 failed each, their peak resident sizes 656, 544 and 568 MB; the fault-injection soaks 235, 235 and 237; the interleaving rows, GC stress under each form, one worker, the workloads, the trace, the differential check, the Rust rows, the exit tests, the model checks and every stage plan; on c8676b46, the default, all three passed again (16:53:22 to 18:02:43): the same rows, the soaks 903, 951 and 986 passed, 0 failed, their peaks 692, 535 and 536 MB, the fault-injection soaks 235, 235 and 237 |
| The fixpoint | `manytalk verify corpus image --fixpoint`, the reference executor | 7 882 methods, 8 669 blocks, 0 differences |
| The unit tests with the features | `cargo test -p mt-heap --features frozen-verify,frozen-census` | 193 and 35 passed (the library's heaps form no region) |
| WS-K33's three tests | `crates/manytalk/tests/forged_receivers.rs` | fail on main, pass with the fix |
| The default build | `otool -t` of the branch's default `manytalk` against main 858ebb13 with WS-K33; after the review, the code sections' digest (WS-Z3r's `platform_study.py`) of 96e29291's against main da944a21's, archive builds | byte for byte, `66ddfe03…`; again byte for byte, `335d75bc…` (e293280d's was two instructions longer in the heap's constructor, 96e29291 writes it as main does) |
| Lints and `scripts/check.sh` | clippy `-D warnings`: the workspace by default, `frozen`, `frozen-verify` with `frozen-census`, both Windows targets with every feature; rustdoc `-D warnings`; `tools/cli_doc_check.py`, `tools/docs_check.py`; `scripts/check.sh` under the measuring lock | clean; check.sh green on c8676b46 (16:19:37 to 16:36:05; its run on 9e182365 failed on one rustdoc link to a field the feature alone has, fixed) |

**The counted samples' counts** (untimed, exact under the reference executor: one `gc-log` run a
cell, the branch's default build with `gc-log` as the base and `frozen,gc-log` as stage C — at its
default, the region counted in the heap rule's floor, and under `MANYTALK_FROZEN_FLOOR=own`, the
semispace's own L, the alternative read —, one image; MiB copied over the run, rung 10's over its
loop and the request after it; the process's peak footprint by `/usr/bin/time -l`):

| sample | collections (requested): base → C; C under its own L | MiB copied: base → C; own L | footprint MiB: base → C; own L |
|---|---|---|---|
| S | 199 (135) → 204 (135); 279 (134) | 2 819.7 → 210.2; 292.6 | 120 → 103; 85 |
| T1 | 15 → 15; 30 | 208.3 → 11.1; 22.2 | 78 → 67; 54 |
| T2 | 15 (3) → 15 (3); 27 (3) | 213.7 → 16.4; 29.3 | 81 → 70; 55 |
| T3 | 7 → 8; 15 | 97.3 → 6.3; 11.4 | 84 → 68; 56 |
| T4 | 3 → 3; 6 | 41.8 → 2.4; 4.7 | 77 → 67; 55 |
| T5 | 2 → 2; 4 | 27.8 → 1.5; 2.9 | 76 → 66; 55 |
| F | 125 → 125; 332 | 2 044.5 → 400.7; 1 115.8 | 169 → 156; 144 |
| F1 | 1 → 1; 2 | 14.2 → 1.1; 1.7 | 131 → 127; 127 |
| rung 10, 128 MiB | 4 (1) → 3 (1); 4 (1) | 596.6 → 408.0; 544.0 | 2 243 → 2 113; 2 095 |
| rung 10, 512 MiB | 2 (1) → 2 (1); 2 (1) | 1 109.0 → 1 082.7; 1 082.7 | 3 398 → 3 387; 3 387 |
| rung 10, 1 GiB | 1 (1) → 1 (1); 2 (1) | 1 095.0 → 1 081.9; 2 163.7 | 4 539 → 5 006; 4 551 |

At its default (the review's M1 fixed: the load's first budget the base's; counted again on
b8be6cda, the C column, the own-L column unchanged by the fix) stage C's collections fall where the
base's do wherever the floor sets the budget (S 204 against 199, F 125 and T1, T2, T4, T5, F1 alike,
T3 one more), and every counted sample copies less: rung 11 5 to 20 % of the base's MiB (S 7 %, F 20
%), rung 10 1 to 32 % less. Where B* sets it — rung 10's setup, its buffer growing — the semispace's
own pauses, which copy no region, give budgets about half the base's (B* on the semispace's own L,
G.2), so the setup collects at other points: at 128 MiB the loop then makes 3 collections against 4;
at 1 GiB the setup copies 550 MiB more before its request (outside the counted loop) and the peak
footprint is 5 006 MiB against 4 539 (+10 %), not looked into further (D75; the holds read it). The
footprint is 4 to 17 MiB below the base's on rung 11 (before the fix 10 to 16 MiB above on T1 to T4:
the late first budget beside the region, M1). Under its own L the rule collects about twice as often
at its floor, the footprint 15 to 31 % below the base's on rung 11, and rung 10 at 1 GiB makes a
loop collection the base does not — its setup's collections, at a smaller L, leave a smaller budget
before the setup's request, which E.4 does not raise — and copies twice the base's MiB; that is the
one harm the counts show, and the reason the default counts the region (the integrator's word,
2026-11-21 14:00).

**Departures.**

1. *The serial oracles do not know the region*: the copy's (`Copier`, `--gc-threads 0` and the
   measuring feature `copier-oracle`) asserts that the heap has no region, and the layout oracle's
   compaction (`MANYTALK_SLIDE_ORACLE`) was not run on the prototype; the parallel copy and the
   shipped compaction carry the address test, and the heap verifier runs after both.
2. *The region verifier's oracle is no keep-check*: a reference a missing outward slot holds is
   caught by the heap verifier after the next copy (it points into the old from-space), the list's
   exactness and the snapshot by the region verifier; the whole-heap mark counts garbage and checks
   nothing else (WS-Z3a's minor oracle had a keep-check of its own, which a heap with no partial
   collection does not need: every collection keeps what the outward list and the roots reach).
3. *The rule's compiled-code slots are repeated in `mt-heap`* (no dependency on `mt-bytecode`); the
   census example reads them from `mt_bytecode` and agrees word for word.
4. *`PointerBody` is not guarded*: it lends the slots for the versioned protocol's orec operations,
   reads included; no region object has an orec (bindings and cells are not frozen).
5. *The region's words are one mapping touched at the load* and never given back: E.3's give-back is
   the semispaces'.

**Findings.**

- *The address test must be a precise range*: "not in the from-space" let two compaction tests with
  seeded defects (a region count one short, the dense prefix one region too high) pass silently, a
  corrupt reference read as a region one; `space::in_region_range` keeps the index assertion for
  every other address.
- *`attempt_of` read a region object's word index against the semispace's chunk table* (the image
  suite's first run under the prototype, `ConformanceTransactionalAllocationTest`): fixed, a region
  object is committed state.
- *The default build is the base*: `__TEXT,__text` of the branch's default `manytalk` (1bddb627) is
  main 858ebb13 with WS-K33's (01f95777) byte for byte, `66ddfe03…`, built from archives at paths of
  the same length; after the review's merge 96e29291's is main da944a21's (`335d75bc…`, the code
  sections' digest); so WS-Z5r's base is that commit's default build, Z3a's two settings.
- *What the region costs a collection*: the outward list's trace, 60 to 90 µs (untimed); the load
  pays 12 to 16 ms for the rule's walk and the layout (untimed).

**The review** (independent, of 4547b4f4; the integrator's message of 2026-11-21 18:28) and what
was done (b8be6cda, 712d8257, the merge e293280d, b994f488, 96e29291):

- *M1, the load counted the region twice*: E.5's index after the load was max(initial, 2(L + R))
  over a semispace holding L alone, so that the first budget was the base's and R more; the
  index is now that less R (`image.rs`), and `the_first_collection_falls_where_the_base_puts_it`
  (`tests/frozen.rs`) counts `Array new: 1000` to the first collection: 1 777 under the base's
  placement (`MANYTALK_FROZEN=0`) and at the default, 3 459 before the fix, 932 under the own L.
  Rung 11 and rung 10 counted again (the table above).
- *M2, WS-K34's forged closure wrote a region method* (`StoreOuterTemporary`): main da944a21 with
  WS-K34 merged; the doit answers `#(#refused true true)` under the region verifier's write guard
  (it stopped on the guard before), and WS-K33's and WS-K34's 18 tests of
  `tests/forged_receivers.rs` pass in the `frozen-verify` build, a region formed. G.4 states the
  requirement and WS-K34's open m1.
- *m1*: B.2's copy-or-compact test (`fits_under`) and `never`'s twice-live check take the ceiling
  less the region's words. *m2*: `update_unit_seqcst` has the write guard. *m3*: G.6 (what dead
  region code keeps alive; read as none).
- *The notes*: the floor's extra is each heap's (`Rule::floor_extra`, set by `RuleCell::loaded`
  from `HeapConfig::region_words`; the `own` variable read once); G.1 says what the walk takes;
  `RuntimeDiagnostics` counts the semispace alone (G.2); a refused reservation drops the pending
  region (`frozen::region::drop_pending`).
- *Also found*: `cargo clippy --workspace` with `manytalk/frozen` did not compile `mt-values`' test
  heap, whose `HeapConfig` literal named every field (the lints above were run per package);
  fixed in b994f488, the workspace then clean in every setting.

The reruns after the fixes, on 96e29291 (the `frozen` binary and its `gc-log` build from the archive
the holds use, its image, and the worktree's `frozen-verify` build; under the measuring lock
18:56:31 to 19:02:33, a first time on e293280d 18:41:59 to 18:47:40 with the same results): the
region verifier and the heap verifier under `MANYTALK_GC_STRESS=10000` at the reference executor, 15
workers and 15 workers under `--gc-compact always`, 1 958 tests, 1 828 passed, 0 failed, 130 skipped
each (1 574, 1 532 and 1 533 collections verified); the suite under both executors the same, as the
base's archive build reads it; C.4's determinism under the rule, seeds 1..300 at one copy thread
twice, at 15 and under the count-up, 13 972 collections alike. **The stage 6 to 8 gates were not run
again**: the fixes move the first budget after the load and two ceiling tests no gate's heap has,
and add a test build's guard; the stage gates' interleavings and their fault injection are the
collector's, unchanged (the integrator's word, 18:28).

## Implementation notes of slice WS-Z5r (ADR-033 stage C, G.10, D.5; 2026-11-21 to 2026-11-22)

The timed readings of stage C on the release machine, by D.5's form, beside stages I and T (WS-Z3r's
readings, their base 5369a32e, not run again). The recommendation per D.5's table is the
integrator's; the administrator decides (D100, D133).

**What ran.** The binaries came from `git archive`s of 96e29291 (main da944a21 with WS-K34 merged,
the review's fixes, the heap's constructor as main writes it). The base is that commit's default
build, its code sections main da944a21's byte for byte (`335d75bc…`). Stage C is the same commit
with `--features frozen`: the region formed at the load and counted in the heap rule's floor (G.2),
with the semispace's own L as the alternative rows (`:own`). Each has L0 and L1 (`-C
metadata=placement-1`, `step::<Plain>` moved in both pairs), `gc-log` and `gc-census` at L0, and
`fault-injection` at L0 and L1. There was one image for all (`83d40f57…`); the bench was the
commit's own `gc_costs` (the slice's scratch build driver, WS-Z3r's adapted). The holds ran from
2026-11-21 19:22 to 2026-11-22 08:01 under WS-Z3r's rules (WS-Z3r's hold driver and chain, copied).
Each hold had the measuring lock and `HOLD`, a quiet start of 60 s below 5 %, a floor of ten
readings, a settle guard before every run and a run read at 5 % or more marked and repeated once; a
voided hold was restarted once. C10 and C11 ran at L0 for both builds, with medians of five, F's
too:

| hold | what | lock | floor, median % |
|---|---|---|---:|
| C10 | rung 10 at 128, 512 and 1 024 MiB, both executors; the own-L rows at 1 GiB; the base under `always` | 19:22–19:40 | 2.79 |
| C11r | rung 11 under the reference executor but F; S's own L | 20:19–20:50 (voided once at 20:09, floor 5.16) | 2.65 |
| C11rF | F under the reference executor, five runs | 21:09–21:39 | 2.65 |
| C11p | rung 11 at 15 workers but S | 21:43–22:00 | 2.23 |
| C11pSa, C11pSb | S at 15 workers: `par`, `par:own`; `base-par`, `base-par+always` | 07:20–07:36, 07:47–08:01 | 2.91, 2.54 |
| CG1 to CG3 | ADR-032 G.3's guard rows (`platform_study.py`'s `lever-frozen`, four configurations) | 23:52–00:14, 00:23–00:56, 01:06–01:30 | 2.51, 2.74, 2.67 |
| CD | G.2's shapes, the base and stage C | 01:37–01:54 | 2.47 |
| CC1a to CC6b | §34.4's flag-off cut over bL0, bL1, cL0, cL1 (WS-Z3r's block C, its `mkplan_c.py` adapted) in eleven parts | 02:09–06:54, CC1b 06:57–07:04 | 2.44 to 3.94 |

*What did not read on the first try.* C11pS's first run was cut at its time limit at 22:56 (its est,
4 minutes a condition, against 7.5 measured); it was set aside unread and run again at the night's
end as C11pSa and C11pSb. CC1b was voided twice (floors 11.6 and 12.3 % at 02:35 and 02:45, a burst
of unknown source right after the quiet span); it was set aside and passed at 06:57. C11r (20:09,
floor 5.16) and CC3a (03:51, two settle guards over `knowledgeconstructiond` and
`signpost_reporter`, about 50 and 45 %) were voided once and passed on their restart. The quiet
starts waited 1 to 55 minutes: corespotlightd and spotlightknowledged until 22:29, when the
administrator excluded the workspace's scratch and build directories from Spotlight (no Spotlight
burst was sampled after); then WindowServer and Terminal (about 21 and 5 %, the session's animated
status; CG1's 55 minutes); then the system's knowledge daemons around 03:50. The floors did not read
lower after the exclusion (median 2.65 % before it, 2.67 after). From CC2a on every binary and image
a hold uses was run and read once before its pre-wait (a warm-up script of the slice's scratch, the
integrator's word of 02:47). The benches' brackets on the rung holds: 220 runs, 33 repeated, 28 kept
marked (F's five of 15). The records set aside are kept with the slice's records, unread.

**The counted samples, stage C against the base** (medians of five; MiB copied over the run, rung
10's over its loop and the request after it, the gc-log runs' median; D.1's pause number, the loop's
longest pause against the request after it, rung 11's the longest collection; the share as WS-Z3r
computes it; the peak footprint from the timed runs). Every row is in RESULTS.md's section:

| sample | executor | MiB copied: base → C | pause number, ms: base → C | share, %: base → C | footprint MiB: base → C |
|---|---|---|---|---|---|
| S | reference | 2 884.7 → 211.6 | 6.78 → 1.79 | 0.52 → 0.20 | 122 → 101 |
| S | 15 workers | 2 842.1 → 202.3 | 3.67 → 3.12 | 0.47 → 0.21 | 122 → 107 |
| T1 to T5 | reference | 27.8 to 214.3 → 1.5 to 16.4 | 1.36 to 3.43 → 0.43 to 1.54, T4 10.07 | 0.12 to 0.30 → 0.04 to 0.13 | 78 to 85 → 66 to 71 |
| T1 to T5 | 15 workers | 27.8 to 228.9 → 1.5 to 15.6 | 1.38 to 20.06 → 0.47 to 2.04 | 0.12 to 0.39 → 0.04 to 0.16 | 79 to 84 → 68 to 73 |
| F | reference | 2 048.2 → 402.9 | 3.46 → 3.32 | 0.23 → 0.13 | 185 → 172 |
| F | 15 workers | 1 421.7 → 310.5 | 6.01 → 5.04 | 0.71 → 0.55 | 274 → 239 |
| F1 | both | 14.3 → 1.1 | 1.51, 1.48 → 0.44, 0.77 | 0.22, 0.34 → 0.07, 0.15 | 132, 135 → 128 |
| rung 10, 128 MiB | reference | 596.7 → 408.0 | 13.26 → 11.71 | 0.59 → 0.62 | 2 242 → 2 115 |
| rung 10, 128 MiB | 15 workers | 1 641.0 → 1 564.1 | 9.34 → 37.32 | 2.63 → 2.52 | 1 109 → 750 |
| rung 10, 512 MiB | reference | 1 109.1 → 1 082.7 | 33.67 → 31.46 | 0.55 → 0.79 | 3 399 → 3 396 |
| rung 10, 512 MiB | 15 workers | 1 386.4 → **2 165.5** | 29.53 → 25.42 | 2.76 → 2.36 | 2 491 → 2 283 |
| rung 10, 1 GiB | reference | 1 095.0 → 1 081.9 | 63.73 → 55.63 | 0 → 0 | 4 537 → **5 015** |
| rung 10, 1 GiB | 15 workers | 2 737.6 → **3 245.6** | 57.42 → 50.00 | 3.48 → 3.04 | 4 494 → 4 408 |

Two pause numbers are single collections of one gc-log run each. Rung 10 at 128 MiB at 15 workers
had one collection of 31 at 37.32 ms, its scan phase 27 ms against 7; the timed runs' longest pause
is 7.77 ms against the base's 28.01. T4 under the reference executor had one collection of nine at
10.07 ms, neither its scan nor its roots longer than 0.2 ms. Rung 10 at 1 GiB at 15 workers reads
49.997 ms. Its base, 57.42, and both builds under the reference executor at 1 GiB (the base 63.73)
are past D92's 50 ms already.

*The own-L rows* (`MANYTALK_FROZEN_FLOOR=own`). S collects 279 times under the reference executor
(267 at 15 workers) against 205 (197), copies 293.3 MiB (279.7) against 211.6 (202.3), and its share
is 0.27 % (0.28) against 0.20 (0.21) at a footprint of 87 MiB (95) against 101 (107). Rung 10 at 1
GiB under the reference executor makes one loop collection (2 163.7 MiB, pause number 51.36 ms,
footprint 4 553 MiB). At 15 workers it reads as the default. *The re-form's upper bound* (G.7: the
base under `--gc-compact always`, a whole-heap sliding compaction at each collection): rung 10's
pause number 41.37, 63.30 and 116.04 ms under the reference executor (21.62, 57.56 and 101.60 at 15
workers) against the base's 13.26, 33.67 and 63.73 (9.34, 29.53, 57.42). S at 15 workers reads 6.81
ms longest and a share of 0.95 % against 3.67 and 0.47.

**ADR-032 G.3's guard rows** (CG1 to CG3, `platform_study.py keep`, four configurations at three
rounds): one row of 63 above 1 + σ. It is the interpreter's garbage loop's pauses under the
reference executor, 1 → 2 ms: five collections against the base's one. The same loop's time per
allocation reads 0.88 of the base's. Every other row lies within, ρ₀ and ρ₁ 0.87 to 1.03.

**G.2's shapes** (CD, the count-up's choice, 1 and 15 threads): stage C's full collections 0.50 to
1.08 times the base's. Only weak objects and ephemerons at 15 threads are above, 8.76 against 8.14
ms. The open attempts read 0.54 to 0.71 and the chain 0.78 to 0.88.

**§34.4's flag-off cut** (WS-Z3r's comparison of the C holds, adapted, over CC1a to CC6b; a cell's σ
is the largest of the base's layout move, stage C's own and the row's printed range). Of 746 timed
cells, 105 lie outside 1 + σ at L0 and 99 at L1; 261 and 205 lie better than 1 − σ:

| §34.4 category | timed cells | outside 1 + σ: cL0 / cL1 | better than 1 − σ: cL0 / cL1 |
|---|---:|---|---|
| explicit scheduling overhead | 112 | 18 / 17 | 37 / 31 |
| context establishment | 26 | 2 / 6 | 14 / 10 |
| ownership checks | 6 | 3 / 2 | 1 / 1 |
| transaction tracking | 40 | 4 / 2 | 13 / 8 |
| speculative bookkeeping | 71 | 10 / 10 | 10 / 14 |
| conflict recovery | 69 | 19 / 11 | 8 / 8 |
| fallback progress | – | not applicable: Level 0 is disabled (A.2), as in 0.4.0's section | – |
| result and failure publication | 50 | 1 / 0 | 19 / 19 |
| garbage collection | 136 | 18 / 18 | 91 / 87 |
| E.4's rows (beside the nine) | 200 | 22 / 30 | 62 / 24 |
| D39's checks | 36 | 8 / 3 | 6 / 3 |
| **all** | 746 | 105 / 99 | 261 / 205 |

The largest moves are derived cells (a difference of two medians). `gc-heap`'s "roots visited"
counts the outward list's 19 534 slots each collection, as G.3 designs it. **D39's checks** are met
at every pad and both layouts: the lowest readings are 9.73×, 8.60× and 5.65× at cL0 and 10.10×,
9.03× and 5.87× at cL1, against the base's 9.82×, 8.66×, 5.95× and 9.81×, 8.75×, 5.93× and the bars
of 8×, 7× and 5×.

**The untimed tail** (2026-11-22 08:01 onwards, no lock, outside any hold; the slice's scratch
script).

*The adverse samples* (beside, blocking nothing). Rung 3 copies less than the base at every window
and executor: at 1 MiB 181.5 against 207.8 MiB under the reference executor and 119.0 against 282.4
at 15 workers; at 8 MiB 185.4 against 211.7 and 273.4 against 343.5; at 32 MiB 214.0 against 227.1
and 477.7 against 734.7. But at 1 and 8 MiB it collects 2 to 7.5 times as often (105 collections
against 14 at 1 MiB under the reference executor), with a pauses' sum up to 1.7 times the base's
(46.7 against 27.9 ms) and a longest pause up to 3.1 times (6.95 against 2.27 ms at 8 MiB under the
reference executor). The semispace's own short pauses give short budgets (B*), as on rung 10's
setup. The `serve` soak copies 244 and 261 MiB against 4 290 and 4 598 (5.7 %) at the base's
collection counts (307 and 328 against 307 and 329). Its pauses sum to 119 and 146 ms against 461
and 441, and its longest pause is 0.61 and 0.54 ms against 2.99 and 4.22. Under its own L it makes
595 and 644 collections and copies 473 and 512 MiB.

*The method cache's lookups* (the gc-census builds, rung 11 under the reference executor) fall to
0.33 to 0.93 of the base's on seven programs: S 3 717 848 against 4 912 763 (0.76), F 0.85, T3 0.33.
T1 rises to 1.06. The cache's key holds the selector's address (`send.rs`'s `index`): a collection
moves every Symbol in the base, and stage C's region does not move it.

*The load*: `run --eval nil` takes 34.0 ms (32.5 to 37.1) with the region against 28.9 (26.9 to
45.7) under `MANYTALK_FROZEN=0`, ten runs each, alternating. That is about 5 ms of the rule's walk
and the layout.

**D.5's inputs for stage C** (beside stages I and T above; the recommendation per D.5's table is the
integrator's):

- (i) *gain* holds. Every program of rung 11 copies 5 to 22 % of the base's MiB, and its share falls
  beyond its runs' range: S 0.52 → 0.20 % (range 0.19 to 0.20 against 0.52 to 0.53) and 0.47 → 0.21
  at 15 workers; F 0.23 → 0.13 and 0.71 → 0.55; T1 to T5 and F1 alike. S's pause number falls from
  6.78 to 1.79 ms. Rung 10 copies less under the reference executor at all three heaps, and its
  pause number falls there (13.26 → 11.71, 33.67 → 31.46, 63.73 → 55.63 ms).
- (ii) *harm* in two places. More MiB copied on rung 10 at 15 workers: 1 386 → 2 166 at 512 MiB and
  2 738 → 3 246 at 1 GiB, where the B* of the semispace's own pauses gives smaller budgets (the
  counts' finding, G.2). Worse numbers within D92: rung 10 at 128 MiB at 15 workers (9.34 → 37.32
  ms, one collection) and T4 under the reference executor (1.45 → 10.07, one collection). **No D92
  number fails where the base passed**: rung 10 at 1 GiB at 15 workers passes at 49.997 ms where the
  base fails at 57.42.
- (iii) *baseline* fails as stages I's and T's do: 105 and 99 of 746 cells outside 1 + σ at L0 and
  L1, in every category of E.1 but fallback progress (result publication none at L1), with 261 and
  205 better; the `Plain` path within 0.9 %. G.3's guard rows have 1 of 63 above (stage I 14 of 39,
  stage T 12 of 41).
- (iv) *correctness* holds. D.4's checks passed (WS-Z5's notes: the suites, the verifiers under
  stress, the seeded defects, C.4's determinism, the stage 6 to 8 gates, the fixpoint; after the
  review the stress, the suites and C.4's determinism again on 96e29291). D39's checks are met as
  the base's are. `scripts/check.sh` passed on f49d2ecb, 2026-11-21 19:04 to 19:19; WS-Z5r's commits
  after it are documents and tools.
- (v) *memory*: the peak footprint lies below the base's on every program of rung 11 (66 to 239 MiB
  against 78 to 274) and on rung 10 but one cell, 1 GiB under the reference executor: 5 015 MiB
  against 4 537 (+10.5 %), where the region adds its 13.2 MiB and the setup's smaller budgets touch
  more of both semispaces. The own-L rows read 87 and 95 MiB on S and 4 553 at 1 GiB.
- *The adverse samples, beside*: rung 3 copies less at every window but collects 2 to 7.5 times as
  often at 1 and 8 MiB, its pauses' sum up to 1.7 times the base's; the `serve` soak copies 5.7 % of
  the base's MiB at its collection counts, its pauses' sum about a quarter.
- *This slice's reading of D.5's rows*: stage C falls in the row "more MiB copied, or a worse number
  within D92" (None: the trade stated per sample), as stage T does, with (iii) not deciding that
  row. Its trade is narrower than stage T's: rung 11 gains throughout, at no worse D92 number but
  two single collections; rung 10 copies more only at 15 workers at the two larger heaps; no adverse
  sample reads stage T's tenure-then-die multiples. That reading is the integrator's.

## Stage C's build (the administrator's decision D135; an amendment of 2026-11-22)

*The administrator, 2026-11-22 (D135), shown D.5's statements for the three stages — each in the
row "None: the trade stated per sample" — and the integrator's reading beyond the rule, chose
"Build stage C (my reading)": the frozen code region is built to production — Windows' arm, its
re-form, its verifiers as gates —, planned by an amendment of this record; the store site stays a
no-op (D101); J0 follows stage C's release; stages I and T are not built, for now.* F says that a
build "is a set of slices this record's amendment plans then"; this is that amendment, for stage C
alone, written by slice WS-FC0 (documents only) from G.1 to G.10, the notes of WS-Z5 and WS-Z5r
with the review's findings, D.5's statements and RESULTS.md's "Zoning: the frozen code region's
timed readings". F's list for the zones (their reservation arm, the `PointerBody` hardening,
per-worker roots, C.3's `collectYoungGarbage`) does not apply: stage C has no zone. The prototype
was merged on 2026-11-22 (d5120ee6) behind the measuring feature `frozen`, off by default, the
default build's code sections main's. H.6's questions were decided by the administrator the same
day (D136): three as recommended, the re-form with surviving new code folded in, and the readings on
both x86-64 machines. The plan follows the decisions; the fold-in is designed in H.9.

**H.1 What the prototype leaves to the build.**

| | The prototype (d5120ee6) | The build | Slice |
|---|---|---|---|
| The region's code | behind the measuring feature `frozen`, never on Windows | in the shipped build, formed at the load where the option asks | WS-FC1 |
| The default and its option | `MANYTALK_FROZEN=0` keeps one space in the `frozen` build | `--gc-frozen-code on` or `off`, `MANYTALK_GC_FROZEN_CODE`, on every command that loads an image; on by default (D136) | WS-FC1; the default switched on by WS-FC4 |
| Windows | compiled off | the region on the reservation arm and under `--zeroed-semispaces` | WS-FC2 (done 2026-11-25; its notes) |
| The re-form | priced (G.7), its upper bound read by WS-Z5r | built with its triggers, reclaiming dead objects and folding surviving new code in (D136; H.9) | WS-FC3 |
| The verifiers | the test build `frozen-verify`, run by hand; the serial oracles assert that the heap has no region (WS-Z5's departure 1) | gates in `scripts/check.sh` and the release gate; the copy's oracle and the layout oracle taught the region | WS-FC4 |
| `RuntimeDiagnostics` | the semispace alone (G.2); the region in `MANYTALK_FROZEN_REPORT` | a read-only record of the region; the re-form's counts in it | WS-FC1; WS-FC3 |
| A running image's save | asserted none (G.5) | refused with an error naming G.5; the thaw is M10's, with that save (ADR-035 J1 (d)) | WS-FC1 |
| The budgets at 15 workers | read (D.5 (ii)) | a bounded look first, any fix decided separately (D136) | WS-FC5 |

**H.2 What the build keeps, what stays a measuring build, and what is not built.**

- *Kept as built and read*: G.1's rule over every completed value of the image (the code-only
  variant a census row); G.2's place — the third stride, `locate`'s mask over four spaces, the
  count-up's scratch heap at four strides — and the address test as a precise range; the region
  counted in the heap rule's floor and in E.5's index after the load less its words (the default
  WS-Z5r read; the review's M1); a ceiling and a fixed heap counting the region once, B.2's
  copy-or-compact test and `never`'s twice-live check on the ceiling less its words (the review's
  m1); G.3's treatment and the outward list; G.4's proof, with WS-K33's and WS-K34's refusals (both
  on main since 2026-11-21); G.6's rule that new code lives in the ordinary heap, now until a
  re-form folds it in, so that the region changes only at a re-form (H.9).
- *A measuring or test build, never shipped*: `frozen-census` (the rule's selection followed
  through the base's collections) and `mt-boot`'s example `frozen_census`; the floor on the
  semispace's own L (`MANYTALK_FROZEN_FLOOR=own`), kept for WS-FC5's look and retired after it
  unless the look's proposal uses it; `MANYTALK_FROZEN_REPORT` with the garbage mark
  (`MANYTALK_FROZEN_MARK`); the region verifier, the test build `frozen-verify` with its seeded
  defects (`MANYTALK_FROZEN_DEFECT`), as `heap-verify` and `barrier-verify` are, run by the gates
  (WS-FC4); `platform_study.py`'s `lever-frozen`, which then compares the option's two settings.
- *Not built, each with its reason*: the image carrying the region as a segment, so that a load
  maps it without the rule's walk (G.1: an image format change, for J0 or M10 to raise; the walk
  costs about 5 ms a load today); new code added to the region at its install (G.6's "Not
  taken": a copy cannot tell the code's inner objects by their headers), surviving new code being
  folded in at a re-form instead (D136; H.9); a running image's save with its thaw (G.5: M10's,
  beside ADR-035 J1 (d)'s save of the running image); `become:` of a region object (§28.5, M10;
  G.5).

**H.3 The slices.**

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-FC1 | The region in the shipped build: the feature `frozen` retired, its paths compiled on macOS and Linux and chosen at the load by `HeapConfig::frozen`; `--gc-frozen-code on` or `off` and `MANYTALK_GC_FROZEN_CODE` on `run`, `test`, `serve`, `verify` and `mcp` (`build` forms no region, G.1), off until WS-FC4 switches the default on (D136); `MANYTALK_FROZEN=0` retired; `RuntimeDiagnostics`' record of the region (its setting, objects, words and outward slots) with its row in `corpus/PRIMITIVES.md` and the class comment; the save's assertion a refusal returned; H.2's knobs behind a measuring feature; G.4's rule for future writers (a trusted writer refuses tags 0 and 1 outside the lowering) in `docs/understand/architecture.md` and `docs/maintain/development.md`; `docs/use/cli.md`, the CHANGELOG, rustdoc; the suite under both settings and `scripts/check.sh` | M | D136 | Release machine |
| WS-FC2 | **Done 2026-11-25** (its notes below). Windows' arm (ADR-024 B.6, WS-RC3's arm): the region from a reservation beyond its load's words (H.9), committed as the load fills it and as each re-form adds to it, counted once in the commit charge under the ceiling (D124, D125); under `--zeroed-semispaces` the semispaces stay half the ceiling and the region's words lie above it, stated in `docs/use/cli.md` as D126 states the side tables'; the count-up's scratch heap's stride; `not(windows)` removed; clippy on both Windows targets; run there: the suite under both executors at both settings, the heap and region verifiers under GC stress at 63 workers and under `--gc-compact always`, the seeded defects, C.4's determinism at the machine's counts | S to M | WS-FC1 | Written on the release machine; run on the administrator's Windows machine, about two hours, told a day ahead |
| WS-FC3 | The re-form (G.7; D136), reclaiming the region's dead objects and folding surviving new code in (H.9): in one stop a full mark from the roots, the region traced as any object and the outward list no root; the fold-in's selection, G.1's rule run from the installed methods over the marked semispace; the region's marked objects slid down by ADR-034's summary and slide over its range, every reference into it mapped (the semispace's slots, the roots, the region's own); the selection copied above the slid top behind forwarding headers; then the semispace's copy, its `fwd` mapping region references through the slide and following the folded objects' headers; the outward list, the region's `IdTable` entries and the heap rule's floor remade, the pages above the new top given back. Its triggers, one set for both halves: the build and a save (free), `RuntimeDiagnostics collectCodeGarbage`, and under a ceiling where the region's garbage would make the heap compact or report out of memory (ADR-034 B.2's test, the garbage counted). The region's reservation to its bound (H.9); the region verifier's snapshot taken again after each re-form; seeded defects for both halves (H.9); GC stress with re-forms under the suite, which installs methods as it runs, and C.4's determinism with them; its rows in one hold (H.9's cost); the review before it merges | M to L | WS-FC1 | Release machine, one hold |
| WS-FC4 | The verifiers as gates (G.8; D.4): `frozen-verify` in `scripts/check.sh`'s verifying binary beside `barrier-verify` and `heap-verify`, its three runs under GC stress (the reference executor, 15 workers, `--gc-compact always`) with the region formed and one leg at `off`, `cargo test --features frozen-verify` (the seeded defects) in the quiet tail; the copy's oracle (`Copier`, `copier-oracle`; ADR-032 A.2) and the layout oracle (`MANYTALK_SLIDE_ORACLE`) taught the region — the address test, the outward list as roots — so that the release gate's step 1d (the aligned comparisons and C.4's determinism, copying and compacting) runs the default that ships, its runs at `off` beside; `tools/gc_checks.py`; then the default switched on (D136), once WS-FC2 has merged | S to M | WS-FC1; WS-FC2 for the switch | Release machine |
| WS-FC5 | The heap rule's budgets at 15 workers, a bounded look (D75, in D131's form, about two hours): where rung 10's extra MiB come from at 512 MiB and 1 GiB at 15 workers (its setup or its loop), and the 1 GiB setup's 550 MiB and +10.5 % footprint under the reference executor, all read as B* on the semispace's own pauses (G.2); whether one change — the region's words in B*'s pause term, as they are in the floor — gives back the base's budgets and keeps rung 11's gain; a fix it proposes decided separately (D136) | S | WS-FC1 | Release machine, one hold of at most 60 minutes and untimed counts |
| WS-P12.1 | The readings on the release machine, of the candidate (WS-FC3, WS-FC4, WS-FC5 and a fix decided) at both settings, against 0.5.0 where the mutator's path is read: D.5's counted samples under both executors, D.5 (ii)'s two single collections over five `gc-log` runs each, ADR-032 G.3's guard rows at two layouts, the re-form's rows with and without new code (H.9), the MiB a session's new code adds to each collection before a re-form, the load's time, the `serve` soak and rung 3 beside; what WS-Z5r read is not read again where the code is unchanged; §34.4's baseline is the release gate's step 5 (WS-P11's form) | S to M | WS-FC3, WS-FC4, WS-FC5 | Release machine, about three holds of at most 60 minutes |
| WS-P12.2 | The readings on x86-64 (D136: both machines): on the administrator's Windows machine and Linux machine each, the counted samples at the machine's default workers (63 and 127) and under the reference executor at both settings, rung 10's budgets at that count, the re-form's rows with and without new code, G.3's guard rows at two layouts; on Windows also the commit charge with the region under the default ceiling and `--zeroed-semispaces`, and first WS-FC3's checks there (about an hour, untimed) where WS-FC3 merged after WS-FC2's run | M to L | WS-P12.1, WS-FC2 | The administrator's Windows and Linux machines, side by side where both are free: about three to four hours in holds each and one untimed, each told a day ahead; on the Linux machine a start below 1 % (D55) |
| WS-FCH | The release, 0.6.0 (D136), as WS-RCH's: the version, the CHANGELOG's entry with H.5's known limits and main's MCP commands as a preview (MCP's own release, 0.7.0, after it), the documents (README, SECURITY, CONTRIBUTING, the roadmap, getting-started, architecture, the engine plan), the release gate on both machines over 1000 seeds (D112), step 5's baseline on the release machine, the archives; this record's status at the acceptance the administrator's, as D129 accepted ADR-034 | S, and the gates | WS-P12.2 | The release machine and the administrator's Windows machine |

About L in all (M, S to M, M to L, S to M, S, S to M, M to L and S), the prototype's code the
start; the fold-in and the Linux machine (D136) put it at the upper end of L.

**H.4 The order.** WS-FC1 comes first and alone: every other slice builds on the region in the
shipped build. Then WS-FC2, WS-FC3, WS-FC4 and WS-FC5 run side by side; their files barely meet
(WS-FC2 the heap's spaces and `mt-platform`'s Windows arm, WS-FC3 the compaction's and the region's
modules with one primitive, WS-FC4 the oracles, `scripts/check.sh`, `scripts/release-gate.sh` and
`tools/gc_checks.py`, WS-FC5 nothing until its proposal is decided), and their holds take turns on
the release machine, one each for WS-FC3 and WS-FC5. WS-FC2 and WS-FC3 meet at one point, the
region's reservation beyond its load's words (H.9): WS-FC2 builds Windows' arm for it and WS-FC3
fills it, whichever merges second adapting to the other. The default is switched on at WS-FC4's
end, once WS-FC2 has merged, so that the gates check both settings first and the readings read the
default that ships (D136). WS-P12.1 reads the candidate, WS-P12.2 follows on both x86-64 machines,
then WS-FCH. The critical path is WS-FC1, WS-FC3 (the longest of the four with the fold-in,
reviewed before it merges), WS-P12.1, WS-P12.2 and WS-FCH. The administrator's Windows machine is
asked for three times, each told a day ahead: WS-FC2's two hours early, WS-P12.2's half day late
(with WS-FC3's checks there first where WS-FC3 merged after WS-FC2's run), and the release gate;
the Linux machine once, for WS-P12.2's half day, beside Windows' where both are free.

*What D136 changed from the recommended plan*: WS-FC3 gains the fold-in (H.9), M to L where the
reclaim alone was M, and WS-P12.2 reads on the Linux machine too, M to L where the Windows machine
alone was M. The default switched on at WS-FC4's end, the bounded look (WS-FC5) and the release,
0.6.0 with main's MCP commands as a preview, are as planned.

**H.5 Known effects, and what the build does with each** (D.5's inputs for stage C, WS-Z5r's
notes).

- *Rung 10 at 15 workers copies more*: 1 386 → 2 166 MiB at 512 MiB and 2 738 → 3 246 at 1 GiB,
  while its share (2.76 → 2.36 %; 3.48 → 3.04) and its pause number (29.53 → 25.42 ms; from
  57.42 to 50.00) fall. The B* of the semispace's own, shorter pauses gives smaller budgets where
  B* sets them (G.2; ADR-032 E.2). WS-FC5's look; question 3. *Read by WS-FC5 (2026-11-24;
  its notes)*: the 512 MiB figure was two runs' mean, but on one binary (the hold FC5H2) both
  heaps make one loop collection more at `on` in some runs (512 MiB in 4 of 5, 1 GiB in 2 of 5),
  B* at the floor's edge, the copy 16 to 18 % cheaper per word at equal threads; a known limit,
  no fix (the administrator, 2026-11-24). **A known limit of stage C** (the administrator's
  decision D138 (1), 2026-11-24, confirmed after FC5H2 with the limit widened): B* stays as
  built, on the semispace's own L; rung 10 at 512 MiB and at 1 GiB at 15 workers may make one
  loop collection more than at `off` (about 0.5 or 1 GiB more copied, 19 to 50 ms more in
  pauses), each pause shorter but, at equal copy threads, its share higher where the extra
  collection falls (FC5H2: 3.10 to 3.13 % against 1.94 to 1.96 % at 1 GiB and 8 threads, 2.32 to
  2.44 % against 2.15 % at 512 MiB and 15 threads; the medians over mixed thread counts read it
  lower, the batch review's m1); the administrator confirmed D138 (1) on that reading. WS-P12.1
  reads it at equal thread counts. The release states it (WS-FCH).
- *Rung 10 at 1 GiB under the reference executor*: the peak footprint 5 015 MiB against 4 537
  (+10.5 %), its setup copying 550 MiB more before its request, outside the counted loop; the same
  cause. WS-FC5's look. *Read by WS-FC5*: the setup copies less (656 against 1 248 MiB); the
  footprint is the touch-ahead after the setup's request (ADR-032 F item 3) at the setup's moved
  collection points; a fix of size XS recommended, decided separately (D136). *Fixed by WS-FC6*
  (D138 (1); its notes): a requested collection's touch-ahead expects no growth of the live words
  (ADR-032 F item 3 as amended), at both settings; the cell reads 4 484 MiB against `off`'s
  4 534 on main, no collection point moved. *The trade on x86-64* (slice WS-K41; Batch H's
  review, n2): a live set that grows after its request pays its new pages' first touch in its
  next full pause, 178 µs per MiB on the Linux machine and 207 on the Windows machine against the
  release machine's 50 (ADR-032 F item 3). WS-P12.2 reads one such cell on both x86-64 machines,
  this one at both settings: under counts its collection points are the release machine's, its
  loop at a steady live set making no collection after the setup's request (WS-FC5's item 3), so
  it reads the footprint the fix saves there and whether any pause pays the touch.
- *Two single collections worse within D92*: rung 10 at 128 MiB at 15 workers, one collection of
  31 at 37.32 ms against 9.34 (its scan phase 27 ms against 7; the timed runs' longest pause 7.77
  ms against 28.01), and T4 under the reference executor, one of nine at 10.07 ms against 1.45.
  WS-P12.1 reads both again; the release states what it reads.
- *m3, what dead region code keeps alive*: a dead region object's outward slots stay roots, so a
  removed global's value, or a class no table names, that only dead region code named stays
  reached until a re-form or the next load (G.6; read as none on G.6's workloads, a package's
  classes removed one by one among them). WS-FC3's re-form ends it; `docs/understand/architecture.md` states
  it.
- *Stage C requires WS-K33's and WS-K34's refusals* (G.4), both on main. WS-K34's open m1, a
  closure over another runtime context of its own process, wrote that `Context` alone, which the
  rule never freezes; slice WS-K40 closed it (2026-11-24 11:06, its review's fixes 12:53): a
  closure's slots are written by the runtime alone — the primitives that write a program's object
  refuse a `BlockClosure`, and a method is installed only in the class it was compiled for or a
  subclass of it (D141), so no receiver-variable store reaches one (G.4). WS-FC1 states G.4's rule
  for future writers; WS-FC4's gate, the region verifier's write guard in every physical store
  under the suite and GC stress, fails a writer that breaks it, M10's and the JIT's included.
- *The method cache's lookups* fall to 0.33 to 0.93 of the base's on seven programs of rung 11 and
  rise to 1.06 on T1: the cache is indexed by the selector's address, which the region holds
  still. Reported (D75); the index independent of addresses stays one of the roadmap's smaller
  items.
- *The load* takes about 5 ms more (`run --eval nil` 34.0 against 28.9 ms, ten runs each): the
  rule's walk and the layout. Reported; H.2's segment, not built, would remove it.
- *§34.4 and the guard rows* (D.5 (iii)): 105 and 99 of 746 cells outside 1 + σ at L0 and L1, 261
  and 205 better, D39's three checks met (9.73×, 8.60× and 5.65× the lowest); G.3's guard rows 1
  of 63 above (the interpreter's garbage loop's pauses, five collections against one). The
  release's step 5 measures the release's baseline; no slice's criterion (D100).
- *Under `--zeroed-semispaces` on Windows* the region's words, about 13 MiB, lie above the
  ceiling's commit, as D126's side tables do; WS-FC2 documents it.
- *No automatic fold-in trigger* (the administrator's decision D138 (2), 2026-11-24: "Not now,
  revisit later"): new code is folded in at H.9's triggers alone — a build or a save,
  `RuntimeDiagnostics collectCodeGarbage`, a ceiling's pressure —, so a session that installs code
  and never meets one copies that code at every collection, as without the region (about 1.6 KiB a
  method, G.6). A known limit, revisited when readings show it matters (D102); WS-P12.1 reads what
  a session's new code adds to each collection.

**H.6 Questions for the administrator (decided on 2026-11-22 by D136).**

The administrator, 2026-11-22 (D136), answering the questions as put: question 1 "On, with opt-out
(Recommended)", question 2 "Also fold in new code" (the recommendation was reclaim only), question
3 "Bounded look first (Recommended)", question 4 "0.6.0, MCP as preview (Recommended)", question 5
"Windows and Linux" (the recommendation was Windows only). The record follows the decisions — H.9
and WS-FC3 for question 2, WS-P12.2 for question 5 —, and the options stay as they were put.

1. **The default: on with an opt-out, or opt-in first?**
   - (a) *On by default*, `--gc-frozen-code off` (or `MANYTALK_GC_FROZEN_CODE=off`) the opt-out,
     on every command that loads an image.
   - (b) *Opt-in first*: off by default in the first release, `--gc-frozen-code on` the opt-in, the
     default decided for the release after on its users' experience and the x86-64 readings.
   - (c) *On, with no option*: the region always formed, as the copy is; the variable a measuring
     knob alone.
   - *Recommendation: (a).* Every program of rung 11 copies 5 to 22 % of the base's MiB, its share
     lower and its footprint below the base's, the `serve` soak 5.7 %, and no D92 number fails
     where the base passed. On by default, the gates and every session check the setting that
     ships, where an opt-in leaves it to the few who ask; the opt-out is the way back for a
     workload of rung 10's shape at many workers (more MiB copied, though its share and pause
     fall). Its cost is the gates' runs at both settings (WS-FC4).
   - *Decided 2026-11-22 by D136*: (a), as recommended.
2. **The re-form: in the first release, or later?**
   - (a) *In the first release, reclaiming only*: WS-FC3 with its triggers — the build and a save
     (free), `RuntimeDiagnostics collectCodeGarbage` (G.7's selector, D6: class-side, beside
     `collectGarbage` and `collectGarbageCompacting`), and under a ceiling where the region's
     garbage would make the heap compact or report out of memory; new code stays in the ordinary
     heap.
   - (b) *In the first release, with new code folded in*: (a), and at each re-form the rule run
     over the live semispace's code, what it selects copied into the region (G.7's fold-in); a long
     session's code frozen too, the region growing at re-forms; about S more and a verifier's case.
   - (c) *Later*: the first release without it, the region's garbage bounded by its own words
     (13.15 MiB on the prototype's image, G.6) and m3 known limits; J0 starts earlier by about
     WS-FC3's M, designed against a region that may later move.
   - *Recommendation: (a).* D133's and D135's words make the re-form part of the region; it is the
     one remedy for m3 short of a restart, and the request lets an application developer's long
     MCP session reclaim what its recompiles leave; and J0 gets a settled contract: region objects
     move only in a re-form's stop, which ADR-034 A.5's two root visits already cover. The fold-in
     waits: G.6's reason stands (a copy cannot decide promotion by an object's header), and a
     region that grows needs readings of its own.
   - *Decided 2026-11-22 by D136*: (b), "Also fold in new code", not the recommendation. A re-form
     also moves surviving new code into the region, by G.1's rule run after its full mark, which
     sees the paths a copy does not (H.9: what qualifies, the growth and its bound, the outward
     list remade, the triggers, the cost and its reading); WS-FC3 grows to M to L.
3. **The budgets at 15 workers: looked into before the release, or a known limit?**
   - (a) *A bounded look before the release* (WS-FC5, about two hours, D75, in D131's form), beside
     WS-FC3 and off the critical path; a fix it proposes put to the administrator separately, and
     without one the release states the effect as a known limit.
   - (b) *A known limit now*: no look; the CHANGELOG states rung 10's extra MiB at 15 workers and
     the 1 GiB footprint.
   - (c) *A fix before the release*: the base's budgets restored whatever a look reads (the region's
     words in B*'s pause term), its rows read by WS-P12.1; about S to M more and a hold.
   - *Recommendation: (a).* The effect is in MiB copied — processor time on 15 threads —, not in
     the counted pause or the share, which both fall; the look costs about two hours off the
     critical path, and whether a change to the heap rule ships stays the administrator's.
   - *Decided 2026-11-22 by D136*: (a), as recommended.
4. **The release: a minor version of its own, or a place in the MCP release?** Since 0.5.0 main
   has gained `manytalk mcp`, `serve --mcp` and `run_tests` (WS-MC1b, WS-MC2, WS-MC3, WS-MC3b);
   ADR-035's remainder is WS-CC1, WS-CC2, WS-MC4, WS-RJ1 and WS-RJ2, about L to XL, with the
   administrator's Claude Code and Windows machine; the MCP work ships in a minor release of its
   own (D119).
   - (a) *0.6.0, stage C's own*: cut from main once WS-P12.2 is done, carrying main's MCP commands
     as a preview, said so in the README and the CHANGELOG, without the plugin, the guide, Windows'
     half or recovery; the MCP release, 0.7.0, follows with ADR-035's remainder; J0 starts after
     0.6.0 (D135).
   - (b) *One release, 0.6.0, with stage C and the MCP work complete*: J0 waits for the later of
     the two.
   - (c) *0.6.0 for stage C without the MCP commands*: held out of the release build by a feature,
     a slice to hide them and one to bring them back.
   - *Recommendation: (a).* It keeps D135's order without tying J0 to ADR-035's remainder, and the
     MCP work keeps its release of its own, as 0.5.0 carried WS-MC1a's endpoint in the image before
     its commands existed.
   - *Decided 2026-11-22 by D136*: (a), as recommended.
5. **The readings on the x86-64 machines.**
   - (a) *The administrator's Windows machine*: WS-FC2's run (about two hours) and WS-P12.2's
     readings (about three to four hours in holds and one untimed); the Linux machine not read,
     since nothing ships for Linux.
   - (b) *Both x86-64 machines*, as WS-P10.2 read ADR-034: (a), and on the Linux machine the
     counted samples at its default workers, about three hours in holds.
   - (c) *No x86-64 readings*: WS-FC2's run and the release gate on Windows alone; stage C ships
     there read on the release machine only.
   - *Recommendation: (a).* Windows ships stage C, on by default under question 1 (a); its arm is
     new code, and the budget effect may grow with the worker count, 63 there. The Linux machine
     would add the largest count for a platform that ships nothing.
   - *Decided 2026-11-22 by D136*: (b), "Windows and Linux", not the recommendation. WS-P12.2 reads
     on both machines, about three to four hours in holds each, each told a day ahead, the Linux
     machine's starts below 1 % (D55); it grows to M to L.

**H.7 J0 and ADR-035's slices: the order and the overlap.**

- *J0 follows WS-FCH* (D135). Beside B's store-site contract, unchanged and still a no-op (D101),
  and ADR-034 A.5's two root visits, it takes stage C's facts as inputs: the image's code objects,
  Symbols and read-only literals lie at fixed addresses from the load, never copied or traced, so
  compiled code's references to them need no rewriting at an ordinary collection; they move only
  in a re-form's stop (question 2), whose mapping visits compiled code's embedded references as
  A.5's visits do; code compiled after the load lives in the ordinary heap, moving at every
  collection, until a re-form folds it in (H.9), and from then on moves only in a re-form's stop;
  `locate` masks four spaces; the method cache's index is stable for the image's
  selectors — since slice WS-SC1 (ADR-026 B.5 as amended for 0.7.0, D153) for every selector, its
  set chosen by the selector's identity hash rather than its address, two ways a set —, and the
  cache is still emptied at every collection: not emptying it for entries whose selector and method
  lie in the region (which no ordinary collection moves) is J0's to weigh, not WS-SC1's; compiled
  stores keep the tag-0 and tag-1 refusals G.4 rests on; H.2's segment is J0's or M10's to raise. J0
  starts after 0.6.0 (D136), not waiting for ADR-035's remainder.
- *ADR-035's remaining slices* (WS-CC1, WS-CC2, WS-MC4, WS-RJ1, WS-RJ2) touch neither the heap nor
  the formats (ADR-035 I) and run beside WS-FC1 to WS-FCH; they need no timing. Where they meet:
  - *files*: `crates/manytalk`'s options and session (WS-FC1's option; WS-RJ2's supervisor, which
    runs `manytalk mcp` as a child), `docs/use/cli.md` and the CHANGELOG: small rebases, each slice's
    own lines;
  - *machines*: the administrator's Windows machine for WS-FC2 (about two hours), WS-P12.2 (half a
    day) and WS-MC4 (about two hours), each told a day ahead, two on one day where both are ready,
    and the Linux machine for WS-P12.2's half day;
    the release machine's quiet holds are stage C's alone (WS-FC3, WS-FC5, WS-P12.1 and the
    release gate's step 5);
  - *behaviour*: an application project's code is in the image `build` makes, so a session's load
    freezes it (`mcp --project` builds, then loads); its recompiles leave the replaced methods in
    the region as garbage within the region's words (G.6), which a re-form reclaims, folding the
    application's surviving new methods in (H.9); WS-RJ1's
    recovery installs again into the ordinary heap; ADR-035 J1 (d)'s save of the running image,
    at M10, thaws the region (G.5);
  - *the release*: 0.6.0's gates run main's MCP tests as they stand (D136), and the MCP release,
    0.7.0, follows beside J0.
    *Note 2026-11-28 02:22 (slice WS-MCH; the administrator's decisions D153 and D155 to D158):*
    0.7.0, MCP's own release, came before J0, which has not started: cut on main b0c525d9 with
    WS-SC1's method cache (D153) and gated as D155 to D158 say; this record is marked Accepted as
    built at 0.7.0's acceptance (D157), its stages I and T not built.

**H.8 Amendments to earlier records (applied by the slices named).**

- **ADR-032**: E.2's floor and E.5's first collections with the region's words, as G.2 states, and
  D.4's scratch heap at four strides (WS-FC1); B* as WS-FC5's proposal, if decided, leaves it; A.2's
  oracle, the copier, taught the region (WS-FC4).
- **ADR-034**: B.2's copy-or-compact test and `never`'s check on the ceiling less the region's words
  (WS-FC1); the region's slide in the re-form by A's summary and slide (WS-FC3); E.4's oracles, the
  layout oracle among them, with the region (WS-FC4); C.6 with the region's commit (WS-FC2).
- **ADR-024** B.6: the region on the reservation arm, reserved beyond its load's words and
  committed as a re-form fills it, and under `--zeroed-semispaces` (WS-FC2, WS-FC3).
- **ADR-001**'s notes of the semispaces: the region's stride; no header change (WS-FC1).
- **ADR-005**: image format 1 unchanged; the load forms the region; the save refuses a heap with
  one; the segment not built (WS-FC1).
- **ADR-023** D.1 and D.3: a referent or a key in the region counts as reached, a Symbol in the
  region is kept (WS-FC1).
- **ADR-007**: no foreign function added, the region taking the semispaces' `Mapping` (D130) and
  Windows' reservation (WS-FC1, WS-FC2).
- **ADR-035** J1 (d): the running image's save at M10 thaws the region (a note, WS-FC1).
- **ADR-031**: its outcome note after D135 (the integrator's).
- `corpus/PRIMITIVES.md` and `RuntimeDiagnostics`' class comment (the region's record, WS-FC1;
  `collectCodeGarbage`, WS-FC3); `docs/use/cli.md` (WS-FC1, WS-FC2); `docs/understand/architecture.md`,
  `docs/maintain/development.md` (the gates, the variables), `README.md` and `CHANGELOG.md` with each slice;
  the roadmap and the engine plan at each merge (the integrator's).

**H.9 The fold-in (the administrator's decision D136, question 2).** *The administrator,
2026-11-22, chose "Also fold in new code"*: a re-form reclaims the region's dead objects and also
moves surviving new code into the region — methods compiled since the load or the last re-form,
their blocks, their inner objects, their read-only literals and the Symbols and completed values
they name, by G.1's rule. G.6 did not take new code at its install for two reasons: a copy cannot
decide promotion by an object's header, the code's inner `Array`s being told apart only by the path
that reaches them, and the region would grow with the churn. A re-form answers both: its full mark
has the paths, and it reclaims what an earlier re-form folded once that code is replaced.

- *What qualifies*, decided after the mark in the same stop: G.1's rule run from the **installed**
  code — every method of the method dictionaries of the classes in the class table, a root —
  over the marked semispace objects. Each such method qualifies; so do the `CompiledBlock`s, the
  inner objects (from `TEMPS`, `PRAGMAS`, `PRIMITIVE`, a block's `MANIFEST` and `SOURCE`, the
  target and the `Array`s and `CaptureManifest`s of tag 0 or 1 it holds, at any depth) and the
  read-only literals that are no binding, reached from it through code and immutable literals only,
  and the Symbols and completed values those name. The walk itself carries the path a copy lacks:
  which header or literal slot reached an `Array`. Never folded: a method no dictionary holds (a
  doit's, one replaced and still running in a context, one the lowering is still building); any
  binding, the globals' and the class variables' (G.1's exclusion by name); an object whose tag is
  not 0 or 1; one in an open attempt's chunk (`attempt_of`). A slot of folded code that refers to
  one of them is an outward slot. G.4's proof covers what is folded as it covers the load's
  selection: an installed method is complete, the install writing the dictionary after the
  lowering, and its inner objects, Symbols, completed values and tag-1 literals have no writer.
- *Where it goes*: above the slid region's top, in address order, each folded object's semispace
  header made a forwarding header to its region address, as the load lays the region out (G.3).
  The stop's copy follows those headers as it follows any forwarding one, so that every slot and
  root naming a folded object takes its region address, the region's own slots among them (outward
  slots until then); a folded object with an id carries its `IdTable` entry to its new key; a
  folded Symbol is a region Symbol, kept in the symbol table (G.3). Then the outward list is remade
  by a walk of the new region, the heap rule's floor counts the region's new words (G.2's
  `Rule::floor_extra`, set at each re-form; a ceiling counts them once, as B.2's test does), the
  region verifier's snapshot is taken again, and the method and operation caches are emptied as at
  every collection.
- *The growth and its bound*: after a re-form the region holds the code installed at that stop and
  what G.1's rule reaches from it — the image's code that survived and the new code folded in —,
  so its size follows the program's installed code, not the churn: a method replaced after a
  re-form leaves its region copy as garbage, at most once each, until the next re-form reclaims it.
  So between two re-forms the region holds at most twice the installed code of the last one (G.6's
  bound, counted from that re-form). The code a program installs would lie in the semispace without
  the fold-in, copied at every collection; the region adds no memory but the garbage G.6 bounds.
  The region's mapping is reserved at the load beyond its words, to a bound WS-FC3 states (a
  judgement, in its notes), its pages touched as a re-form fills them — on Windows' reservation arm
  committed then, within the commit charge (D124; WS-FC2) —; references are virtual, `base + 8 ×
  index`, so the reservation's size moves no oop. A fold-in that would pass the reservation folds
  what fits, in address order, and counts the rest, which stays in the semispace behind outward
  slots; it never fails a re-form.
- *When*: the reclaim's triggers, and no other (G.7): the image's build and save (free: the next
  load forms the region from the whole image's code), `RuntimeDiagnostics collectCodeGarbage`, and
  under a ceiling where the region's garbage would make the heap compact or report out of memory.
  Without one of them new code is copied at every collection, as today (about 1.6 KiB a method,
  G.6). A trigger by the volume of new code is not taken: no threshold is fixed before readings
  (D102), and WS-P12.1 reads what a session's new code adds to each collection.
- *Its cost, and how it is read*: the fold-in adds to G.7's re-form a walk of the method
  dictionaries (about 7 900 methods on the image, each a region one skipped by its address), the
  rule's closure over the new code and a copy of the words folded, beside the full mark, the
  region's slide and the semispace's copy that the reclaim pays; the words folded leave every
  later collection's copy. WS-FC3 reads it in its hold, WS-P12.1 and WS-P12.2 again on the
  candidate: the re-form's pause by phase (`gc-log`: the mark, the selection, the slide, the fold,
  the copy), with no new code on rung 10's three heaps and S (the reclaim alone, against G.7's
  upper bound) and with new code on G.6's recompile workloads (`Kernel-Collections` re-saved five
  times, `Kernel-Compiler` three) and the `serve` soak with requests between its passes; the words
  folded and reclaimed and the region's words before and after; the MiB the collections after a
  re-form copy against those before it, the gain the fold-in buys.
- *Its checks*, beside the reclaim's (WS-FC3): the heap verifier after every re-form (a folded
  object's semispace copy still named is a from-space reference after the copy); the region
  verifier's snapshot, outward list and symbol table after it; seeded defects, each caught by its
  verifier — an object of another tag folded (the write guard at its next store), a forwarding
  header of a folded object not followed (the heap verifier), an outward slot kept after its
  target was folded (the outward list's exactness), a folded Symbol dropped from the symbol table
  (the region verifier's count); GC stress with re-forms under the image suite, which installs and
  removes methods as it runs, under both executors and `--gc-compact always`; C.4's determinism
  with re-forms.

**What this amendment does not settle.** Whether a fix WS-FC5 proposes ships (D136: decided
separately; decided by D138: option (B), built by WS-FC6); a trigger of the fold-in by the volume
of new code, which no reading yet supports (no threshold before readings, D102; WS-P12.1 reads what
a session's new code adds to each collection; not now, D138 (2), a known limit in H.5);
the bound of the region's reservation, WS-FC3's (H.9); this record's status at the release, the
administrator's at the acceptance; stages I and T, designed and prototyped (D.4, the Outcome) and
not built for now (D135), a later decision on readings of their own, with which stage C composes
(G.10); the image's segment (H.2).

## Implementation notes of slice WS-FC1 (ADR-033 stage C, H.1 to H.3; D135, D136; 2026-11-22)

On branch `ws-fc1` from main dd52e20f, on the release machine (builds and tests only, no timing):
H.3's row, the region moved from the prototype's measuring feature into the shipped build.

**What was built.**

- *The feature `frozen` retired* (H.1's first row). Its paths are compiled on macOS and Linux
  (`cfg(not(windows))`) and chosen at the load by `HeapConfig::frozen`; Windows compiles them off
  until WS-FC2. So the default build on macOS and Linux carries, whether a session forms the region
  or not, `locate`'s mask over four spaces, `SharedHeap` declared `repr(C)`, the address test in the
  copy, the compaction, the key states and the weak and symbol passes, the outward list's (empty)
  visit, and the count-up's scratch heap four strides up (ADR-032's amendment). The prototype
  carried the region's `IdTable` entries over by a walk of the old table at every collection; that
  walk is skipped where the load formed no region.
- *The option* (H.1's second row): `--gc-frozen-code on|off` and `MANYTALK_GC_FROZEN_CODE` on `run`,
  `test`, `serve`, `verify --fixpoint` and `mcp`, through the runtime options' one parser
  (`RuntimeOptions::gc_frozen_code`); another word, a missing value, `verify` without `--fixpoint`
  and `build` (which forms no region, G.1, G.5) are usage errors; an unusable variable is reported
  and ignored, the option winning over it. **The default this slice ships is `off`**
  (`session::DEFAULT_GC_FROZEN_CODE`): D136 makes the region on by default, and H.3 and H.4 switch
  the default at WS-FC4's end, once WS-FC2 has merged, so that the gates check both settings first.
  On Windows the option is accepted and has no effect. `MANYTALK_FROZEN=0` is retired.
- *`RuntimeDiagnostics frozenCode`* (H.1's sixth row; primitive `frozenCodeStats`, a diagnostic):
  the read-only `{ setting. words. objects. outwardSlots. formMillis. loadMillis }`, `#on` where
  the load formed the region and `#off` otherwise, its words, objects and outward slots, what the
  region itself cost the load (the rule's walk, the layout, the outward list and its `IdTable`
  entries) and what the whole image load took, at either setting — two numbers since the review's
  m2 (below) — (`mt_heap::SharedHeap::frozen_code`, `FrozenCode`). On
  the kernel image of this branch at `on`: 1 727 628 words (13.18 MiB) and 165 899 objects of the
  image's 175 862, 19 535 outward slots; at `off` every count 0. Its row in `corpus/PRIMITIVES.md`,
  the class comment and the method's; the registry's count 267, its diagnostics 41.
- *The save's refusal* (H.1's seventh row): `Heap::save` of a heap whose load formed the region
  answers `ImageError::FrozenRegion` ("cannot save: the heap holds a frozen code region, and a
  running image's save, which would thaw it first, is not built (ADR-033 G.5)") before it collects,
  where the prototype asserted; the heap goes on.
- *H.2's measuring and test builds*: a measuring feature of its own, **`frozen-knobs`** (H.3 names
  none), holds `MANYTALK_FROZEN_REPORT` with the outward list's trace counters and their time, and
  `MANYTALK_FROZEN_FLOOR=own`; `frozen-verify` is `frozen-knobs` and `heap-verify` with the region
  verifier, `MANYTALK_FROZEN_MARK` and `MANYTALK_FROZEN_DEFECT`; `frozen-census` and `mt-boot`'s
  example are unchanged. `platform_study.py`'s `lever-frozen` compares the option's two settings on
  the commit's default build (an unread variable evens the environment's size). The two serial
  oracles refuse a heap with the region by an assertion naming the option and WS-FC4: the copy's,
  as the prototype's did, and the layout oracle's (`MANYTALK_SLIDE_ORACLE`), newly (WS-Z5's
  departure 1: it was not run on the prototype).
- *G.4's rule for future writers* in `docs/understand/architecture.md` (beside the trusted primitives'
  positive identity) and in `docs/maintain/development.md`'s conventions; the region's description, m3
  among its effects, in `docs/understand/architecture.md`'s shared heap; `docs/use/cli.md`, the CHANGELOG, rustdoc;
  H.8's amendments for WS-FC1 in ADR-001, ADR-005, ADR-007, ADR-023, ADR-032, ADR-034 and ADR-035.
  `SECURITY.md` is unchanged: the region changes nothing a program may observe but the collector's
  work and the read-only record — no store path is newly refused (G.4's refusals were main's), and
  identity hashes, IDs and Symbols' identity are as before.

**Departures.**

1. *`HeapConfig::frozen` and `HeapConfig::region_words` are fields on every platform*, read on
   macOS and Linux alone, so that the session and every struct literal set them without a `cfg`;
   Windows' code paths are main's otherwise.
2. *The record's `setting` is what the load did*, not what was asked: `#off` on Windows under `on`,
   as the option has no effect there.
3. *The outward list's trace counters and their clock* are `frozen-knobs`' with the report: the
   shipped build reads no clock for them at each collection.
4. *No corpus test of `frozenCode`*: the record is tested from Rust (below), so that the image
   suite's counts stay main's for the comparison H.3 asks.

**The checks** (untimed: outcomes and counts). Binaries from this branch's tree and from a `git
archive` of main dd52e20f, each in a target directory of its own; main's image `83d40f57…` (the
image WS-Z5r read), this branch's `bfdd56a9…` (one method more, `frozenCode`). The suites, the
fixpoints and the determinism runs below ran on binaries built before the tree's last changes —
the serial oracles' assertions, a test's constant assertion and the `placement` build, none of the
default build's paths —; the final tree's binaries (76a0d358) ran the reference suite on main's
image and the determinism runs there again, with the same outcome: main's counts, and 1 200 runs
alike with main's.

| Check | Result |
|---|---|
| The image suite, reference executor: main's binary and image; this branch's binary on main's image at `off`; its own image by default and at `on` | 1 958 tests, 1 828 passed, 0 failed, 130 skipped in each of the four; this branch's output on main's image, every line but the wall times, main's in one run of three — the other two differ in the leftover turns' report alone (below) |
| The same at 15 workers (`--parallel`) | the same counts in each of the four |
| The fixpoint (`verify corpus <image> --fixpoint`, the reference executor): main's; this branch's at `off` and `on` | 7 898 methods, 8 683 blocks, 0 differences on main; 7 899 (`frozenCode` the one more), 8 683, 0 differences at both settings |
| C.4's determinism (`tools/gc_checks.py determinism`, the release gate's form under the rule: the interleaving rows, seeds 1..300, `MANYTALK_GC_STRESS=1000`, one copy thread twice, 15 and the count-up), `gc-log` builds | passed at `off` and at `on` on this branch's image (13 975 collections and 18 900 checkpoint traces at one thread each), and main's on its image (13 972) |
| Main's binary and this branch's at `off` on main's image, those determinism runs compared run by run (every collection's cause, carved, copied, weak, ephemeron and Symbol counts at one thread; every result) | 1 200 runs alike, 0 differing; the 13 972 collections at one thread the same, collection by collection |
| `crates/manytalk/tests/frozen.rs` | the default build's five pass: the record at both settings under both executors, the variable and the option's precedence, the first collection within two allocations of `off`'s at `on` (the review's M1), GC stress at both settings under `auto` and `always`, the save's refusal and a save at `off`; under `frozen-verify` eight, adding the report, the region verifier under GC stress and the four seeded defects, each caught by its verifier; with `frozen-census` too nine, the census refused with the region formed (after the review) |
| `manytalk mcp --gc-frozen-code on` and `off` over standard input, its `collect_garbage` tool | the semispace's live words after the collection 99 081 at `on`, 1 826 705 at `off` |
| The option's parsing (`cli.rs`' unit tests) | `run`, `test`, `serve`, `mcp` and `verify --fixpoint`, before the command and after it; the default; refused words, a missing value, `build`, `verify` without `--fixpoint` and `mcp header` |
| Lints | clippy `-D warnings` over the workspace, `frozen-knobs`, `frozen-verify`, `frozen-census` and `frozen-verify` with `frozen-census` and `gc-log`, both Windows targets with default and all features; rustdoc `-D warnings` on macOS and Windows; `tools/cli_doc_check.py`, `tools/docs_check.py`, the tool tests |
| `scripts/check.sh` under the measuring lock | green on 76a0d358, 11:35:08 to 11:50:48 (the image suite 1 828 passed, 0 failed, 130 skipped under both executors, under `barrier-verify` and under `--gc-compact always`); its first run, on 9907d0e6, failed in lane L on the measuring build `placement` (Findings), every other lane passing; after the review's fixes green on 67b5ab05, 12:37:00 to 12:53:06, the same counts |

**Findings.**

- *The default build's behaviour at `off` is main's*, as the table reads it, though its code is not
  (H.3: the region's paths compiled in). The mutator's path gains only `locate`'s wider mask (G.4);
  what that costs is WS-P12.1's to read (H.3), the readings not this slice's.
- *The leftover turns' report varies from run to run* (ADR-022 J row 8: a report, never a
  failure): which tests leave a `SystemChangeNotifier` turn past their seed. Main's binary printed
  the same five over three runs; this branch's at `off` on main's image printed main's five in one
  run of three, four of them and another set of five in the others. Every test's outcome was the
  same in every run.
- *The measuring build `placement` did not compile with four spaces*: its report took every space
  as the semispaces' pair (`SharedHeap::placement_addresses`); it takes the two semispaces now. No
  build ever combined `placement` with the prototype's `frozen`; `scripts/check.sh`'s first run on
  this branch found it.
- *The library's saves are untouched*: every heap that saves — `manytalk build`'s, the tests' over
  `HeapConfig::default()` (`tests/object_id.rs` saves a loaded image's heap so) — has no region.
- *The bench `gc_costs`' `:own` key* (WS-Z5r's, `MANYTALK_FROZEN_FLOOR=own`) needs the
  `frozen-knobs` build with `MANYTALK_GC_FROZEN_CODE=on` in its environment now; its rustdoc, which
  names "the frozen build", is left to WS-FC5 and WS-P12.1, who read with it.

**The review** (independent, of 27a87119; the integrator's message of 2026-11-22 12:17): no major
finding; the equality with main at `off` confirmed, the compaction's path included (C.3's
determinism, 750 runs under `--gc-compact always` and 600 under `--heap-fixed 16M`, alike to
main's). What was done:

- *m1, the address test assumed an aligned base*: `space::in_region_range` masks a semispace's
  base down to `2·SPACE_STRIDE`, and the load checked only `base & 7`, so `frozen: true` at the
  tests' second base, `0x7F00_0000_0000`, panicked at the first collection. The load now asserts
  the base aligned to `2·SPACE_STRIDE` where `HeapConfig::frozen` is set, and the heap's
  constructor, at either setting, that no semispace reaches past the next such boundary above its
  base's (`space::region_test_sound`), where a reference would read as the region's — never at an
  aligned base, so at the tests' second base for semispaces below a TiB; unit tests for both and
  for a frozen load at another aligned base.
- *m2, `loadMillis` timed the whole load*, not the walk and the layout the documents said: the
  record has two numbers now, `formMillis`, the region's own cost (the rule's walk and the layout,
  the outward list and its `IdTable` entries), and `loadMillis`, the whole `Heap::load_configured`
  (decoding, validation, the reservation, the class table, the relocation copy), at either
  setting; the report has `form_ns` and `load_ns`; every document says which is which.
- *n1*: `gc_costs`' `:own` key sets `MANYTALK_GC_FROZEN_CODE=on` beside the floor's variable (it
  measured the base before). *n2*: `frozen-census` with the region formed is refused at the load
  (its census follows the base's collections), with a test. *n4*: `HeapConfig::region_words` is
  the heap's own — the constructor sets it from the region it takes, a caller's value ignored —,
  with tests.
- *Handed on*: n3, clippy over `frozen-knobs`, `frozen-verify` and `frozen-census` in
  `scripts/check.sh` (run by hand here), to WS-FC4 with the verifier's gate; n5, the option end to
  end on Windows, to WS-FC2.
- *The observation*: the reviewer's runs under `MANYTALK_GC_STRESS=10000` had
  `ToolSessionTest>>testCollectsGarbageOnRequestWithThePauseAndTheHeapBeforeAndAfter` fail 3 of 77
  times on the branch at `off` and 0 of 64 on main. Settled on main's image, main's binary and the
  branch's (27a87119's code, `off`) alternating, the reference executor, untimed: the test alone,
  150 runs each, none failed; the class `ToolSessionTest` whole, 150 runs each in five streams side
  by side, the test failed 4 times on main's binary and 2 times on the branch's, every other test
  passing. Each failure is the test's last assertion, the collections' count one higher than the
  test read it before its refused request ("Expected 126 but was 127"): a collection GC stress
  triggers between the two reads, at an allocation count that the printed pauses' lengths move from
  run to run. The rates are alike within noise; it is **the test's race**, not the branch's (WS-K35
  saw it on a branch without the region, the integrator's message of 12:35), handed to a K-slice.

## Implementation notes of slice WS-FC3 (ADR-033 G.7, H.9; D136; 2026-11-22 to 2026-11-24)

On branch `ws-fc3` from main 5f8e04a9, on the release machine alone — builds, tests and untimed
readings; the administrator's Windows and Linux machines were not used (not available until
2026-11-26, the administrator's word of 2026-11-24). H.3's WS-FC3 row: the re-form, reclaiming the
region's dead objects and folding surviving new code in (`mt_heap::reform`, `frozen::fold_select`).

**What was built.**

- *The re-form in one stop*, inside a collection's stop and before its copy
  (`SharedHeap::collect_world`), five phases:
  1. *The mark*: from `nil`, the image root, the class table, every root holder in a read-only
     visit (`Visit::Read`) and the lent roots, the region traced as any object and **the outward
     list no root**. At the collection's threads: the leader and the helpers that take the seats of
     the heap's job slot — the stopped workers and the woken copy threads, as a copy's (ADR-032 B)
     —, each claiming an object by its first word's bit in a bitmap of each space (a load before
     the atomic or, so that `nil`'s and the Symbols' bits stay shared among the caches), scanning
     from a stack of its own and handing batches of 256 to a pool; the mark ends when every
     thread that joined is idle with the pool empty. Every object that holds oops is traced
     strongly — a weak object's and an ephemeron's slots too — but the symbol table's array, so
     that the mark is a superset of what the copy that follows reaches; a discarded chunk's object
     is dead (§28.4). The marked set is the reachable set at any thread count; the test build
     checks it against the mark at one thread.
  2. *The selection* (H.9; `frozen::fold_select`, from the slice's work in progress of
     2026-11-22): G.1's per-slot step, factored out of the load's walk (`rule_step`), run from
     every method of the method dictionaries of the class table's classes that lies in the
     semispace, over the marked semispace — its blocks, inner objects, read-only literals that are
     no binding, and the Symbols and completed values they name; never a method no dictionary
     holds, a binding, an object of a tag above 1, an open attempt's or a discarded chunk's object.
     In address order while it fits the reservation above the slid top; the rest counted.
  3. *The slide* (`reform::RegionMap`; ADR-034's amendment of this date): A.3's formula over the
     region's range with 64-word blocks — an exclusive prefix of the live words per block and a
     popcount below the address —, the dense prefix mapped to itself, A.3's guard (the mapped
     reference's first word marked) asserted in every build; A.4's one-thread order, each live
     object moved down and its references into the region mapped.
  4. *The fold*: each selected object copied above the slid top in address order, its
     references into the region mapped, its semispace header made a forwarding one to its region
     address, as the load lays the region out (G.3).
  5. *The copy*: the collection's own (`SharedHeap::copy`), the outward list holding the new
     region's slots that refer out of it — the live objects' outward slots and the folded objects'
     references to the semispace — as its roots, and the slide's map held in the region's state
     for that copy alone (`Region::map`): `fwd`, the batched claims, the weak pass and the symbol
     table map a reference into the region through it, and the copy follows the folded objects'
     forwarding headers as any. After it the region's `IdTable` entries at their new keys and the
     folded objects' at their region addresses, the outward list remade from the slots that still
     refer out, the region's first words, the heap rule's floor over the region's new words
     (`RuleCell::set_floor_extra`), the pages above the new top given back, the region verifier's
     snapshot and its count of the table's region Symbols taken again, the re-forms' record.
- *The bounds* count the region as it stands (`SharedHeap::region_words`, `held_config`): B.2's
  test, the copying bound, C′, `never`'s checks and a fixed heap; `HeapConfig::region_words` stays
  the load's.
- *The triggers*, one set for both halves (H.9, G.7): `RuntimeDiagnostics collectCodeGarbage`
  (primitive `collectCodeGarbage`, a diagnostic; `Heap::collect_code_garbage`,
  `Cause::CodeGarbage`, `gc-log`'s `code-garbage`); **a ceiling's pressure** — a full or requested
  collection under a ceiling and `auto` whose copy B.2's test refuses with the region counted and
  would allow with the region less **the estimate of its garbage** — the words of the region's
  methods an install replaced or a removal took out since the load or the last re-form
  (`SharedHeap::note_code_replaced`, called by the install and removal primitives; the
  integrator's ruling on the batch review's m4), the re-form's own tables counted (n2) —; the build
  and a save (free: the next load re-forms).
  Under a ceiling and `auto` or `always` the re-form's copy must pass B.2's test with the garbage
  the mark found counted, else the re-form is declined and counted and the collection runs as it
  would have — under a ceiling, the compaction. After a declined attempt of the ceiling's the next
  waits until the collections have doubled since the session's start (a back-off on the attempts,
  the slice's judgement; no threshold on a volume, D102). The measuring build `frozen-knobs` adds
  `MANYTALK_FROZEN_REFORM=<n>`, a re-form at every n-th collection, for the checks.
- *The record*: `RuntimeDiagnostics frozenCode` grows to `{ setting. words. objects.
  outwardSlots. formMillis. loadMillis. reforms. declined. reclaimedWords. foldedWords. lastReform
  }`, the last the read-only `{ pauseMillis. markMillis. selectMillis. slideMillis. foldMillis.
  copyMillis }` (`mt_heap::FrozenReforms`); `gc-log` records a re-form's phases, its words
  reclaimed and folded and the region's words (`reform=1`, `gc_log::ReformLog`); the report adds
  the reservation and the re-forms, and the threads that scanned an object in the last re-form's
  mark and the most in one. The stop's pause counts every phase; the heap rule, the observer and
  the probe read the copy's own pause — the mark, the selection, the slide, the fold and the
  bookkeeping after the copy left out (the batch review's m2) —, so that a re-form moves no budget.
- *The reservation's bound* (H.9: "a bound WS-FC3 states (a judgement, in its notes)"): four times
  the load's selected words, at least 8 Mi words (64 MiB), of address space
  (`frozen::region::reservation_words`) — 64 MiB on the kernel image, so that a session may fold in
  about three times the image's code before a fold-in is cut; pages touched as a re-form fills
  them, given back above its new top. Windows' commit of it is WS-FC2's (ADR-024's amendment).
- *The seeded defects* (`MANYTALK_FROZEN_DEFECT`, the test build `frozen-verify`), each caught by
  its verifier: H.9's four — `fold-tag` (the bindings a folded method's literal slots name folded
  whatever their tag: the write guard at the global's next assignment), `fold-forward` (a slot
  naming a folded object left out of the copy's roots: the heap verifier, a reference outside the
  active semispace), `fold-outward` (a slot kept in the outward list after its target was folded:
  the region verifier, an outward slot that refers into the region), `fold-symbols` (a folded
  Symbol dropped from the symbol table: the region verifier's count) — and the reclaim's three,
  `reform-map` (the copy's references to the slid objects left at their old addresses: the heap
  verifier, not an object's first word in the region), `reform-ids` (the region's IDs carried at
  their old keys: the heap verifier's `IdTable` check) and `reform-slide` (a slid reference left
  unmapped by the slide: the slide's layout oracle, below).
- *The layout oracle for the region's slide* (the test build): the region's live objects copied
  before the slide, each one's place by a running sum instead of A.3's formula, compared word by
  word after it, every reference into the region through that sum; and the mark at several
  threads compared with the mark at one.

**Departures.**

1. *The mark is the re-form's own*, not the compaction's parallel mark in a re-form mode as the
   slice's plan of 2026-11-22 had it: a mark that is a superset of the copy's reach needs none of
   the compaction's tables, and the compaction's verified mark stays as it is. Its parallelism is
   the copy's job slot.
2. *Weak objects and ephemerons are traced strongly by the mark*: a region referent or key reached
   only weakly survives the re-form, as G.3 keeps it at every collection; the semispace's weak
   treatment is the copy's, unchanged.
3. *A region Symbol only the symbol table holds is dead in a re-form*, as a semispace Symbol is at
   every copy (ADR-023 D.3): G.3's "kept" is for the collections that do not trace the region.
4. *B.2's test with the garbage counted* takes the region less the garbage the mark found; the
   words the fold moves stay counted in the semispace's carved words.
5. *A re-form never takes a compaction's place*: a declined one leaves the collection as it would
   have run.

**Findings.**

- *G.6's counts reproduced*: the first re-form after `Kernel-Collections` re-saved whole reclaims
  26 553 words, after `Kernel-Compiler` 102 057 — G.6's garbage words exactly, now read by the
  re-form's mark —, and every re-form after that reclaims what the one before folded. The region
  holds its load's words after each (1 727 940 of the load's 1 727 944 words).
- *The ceiling's trigger fires and is declined on every workload read*: under a ceiling tight
  enough for B.2's test to fail, the test's worst case — the active semispace's touched words and
  every carved word surviving, about twice the semispace — passes the ceiling by more than the
  region's garbage can make up (2.7 MiB after removing `Kernel-Tests`' 1 143 methods), and on the
  recompile workloads the new code in the semispace takes the room the garbage frees.
  `Kernel-Compiler` re-saved once at ceilings of 16 to 27.3 MiB: 1 to 8 attempts each, all
  declined; `Kernel-Tests`' methods removed: 3 to 6, all declined. The request is the effective
  trigger; the ceiling's is kept as H.9 writes it, its attempts bounded by the back-off.
- *What the collections after a re-form copy*: `Kernel-Collections` re-saved five times, the
  requested collections copying 126 574 words before a re-form and 100 025 after it (−21 %);
  `Kernel-Compiler` three times, 208 621 and 106 568 (−49 %).
- *The serve soak's own code is small*: three minutes, four sessions, 15 workers, a re-form every
  25 collections (the knob): 90 collections, three re-forms folding 1 431, 1 376 and 1 376 words
  (the soak's class, its saves replacing the methods the re-form before folded), the collections
  after them copying 1.3 % less than those before.
- *The mark at several threads*, untimed on a loaded machine (rung 10's 128 MiB retained heap,
  the reference executor, eight threads joining): 30 ms at one thread before the parallel mark,
  5 ms with it; at 1 GiB, four threads joining, 69 ms, the selection 41 ms before its iteration
  over the selection's bits skipped empty words.

**The checks** (D137: targeted, no full `scripts/check.sh` on the branch; the release machine,
untimed). The image is the branch's corpus's kernel image (one method more than main's,
`collectCodeGarbage`; 7 900 methods, 8 683 blocks).

| Check | Result |
|---|---|
| The image suite under `frozen-verify` (the heap and region verifiers after every collection, the mark checked against one thread, the slide's layout oracle), `--gc-frozen-code on`, `MANYTALK_GC_STRESS=10000`, a re-form every fifth collection (`MANYTALK_FROZEN_REFORM=5`): the reference executor, 15 workers, 15 workers under `--gc-compact always` | 1 958 tests, 1 828 passed, 0 failed, 130 skipped in each; the reference leg made 315 re-forms, which folded 4 233 words of the tests' installed code and reclaimed 333 |
| The image suite, the default build: `off` and `on`, the reference executor and the parallel one | the same counts in each of the four |
| The fixpoint (`verify corpus <image> --fixpoint --gc-frozen-code on`, a re-form every fifth collection) | 7 900 methods, 8 683 blocks, 0 differences |
| C.4's determinism (`tools/gc_checks.py determinism`, the release gate's interleaving rows, seeds 1..300, `MANYTALK_GC_STRESS=1000`, one copy thread twice, 15 and the count-up; `gc-log,frozen-knobs`), `on` with a re-form every fifth collection | passed: 300 seeds ran, repeated at one copy thread, alike at 15 threads and under the count-up; 13 972 collections and 18 900 checkpoint traces at one thread each time, 10 800 of the four runs' records re-forms, their marks at the collections' threads |
| `crates/manytalk/tests/frozen.rs` | the default build's seven pass (two new: a request re-forms the region — `Kernel-Values` re-saved twice under both executors, the replaced methods reclaimed, the new ones folded, the second re-form reclaiming what the first folded, the region at its load's words and the recompiled code running; at `off` a requested collection —, and under a 20 MiB ceiling, since 2026-12-22 the image's bytes and 4 MiB, the re-forms the copy cannot hold declined); under `frozen-verify` thirteen, adding GC stress with re-forms under both executors and `always`, the verifiers under re-forms, and the seven seeded defects of the re-form, each caught by its verifier |
| `mt-heap`'s tests | 212 unit tests (three new: A.3's formula over the region) and the integration tests pass |
| `mt-interp`'s and `mt-tx`'s tests (the registry: 268 primitives, 42 diagnostics) | pass: 211 tests in 15 test binaries, the registry's two tests and `mt-tx`'s classification among them |
| Lints | clippy `-D warnings` over `mt-heap`, `manytalk`, `mt-interp` and `mt-tx` with all targets, at the default features and with `frozen-knobs`, `frozen-verify`, `frozen-verify` with `gc-log`, `frozen-census` with `frozen-verify`, `barrier-verify` with `heap-verify`, `mt-heap` with all features; both Windows targets at the default and all features; rustdoc `-D warnings` on macOS and Windows: green |
| `tools/docs_check.py`, `tools/cli_doc_check.py` | 0 unresolved; 37 variables, 0 missing, 0 stale |

**The readings** (untimed, the release machine shared with other slices' builds; the
measuring build `gc-log,frozen-knobs` of the branch, the kernel image of its corpus).

| Workload | Re-forms | Reclaimed words | Folded words | The region's words | Words a requested collection copies, before → after one re-form |
|---|---:|---|---|---|---|
| `Kernel-Collections` re-saved whole, five passes, a request after each | 5 | 26 553, then 26 549 each | 26 549 each | 1 727 944 → 1 727 940 | 126 574 → 100 025 (−21 %; one re-form after five passes) |
| `Kernel-Compiler` re-saved whole, three passes, a request after each | 3 | 102 053 to 102 057 each | 102 053 each | 1 727 940 | 208 621 → 106 568 (−49 %; one re-form after three passes) |
| `serve` soak, 3 minutes, 4 sessions, 15 workers, `MANYTALK_FROZEN_REFORM=25` | 3 of 90 collections | 4, 1 376, 1 376 | 1 431, 1 376, 1 376 | 1 729 371 after the first | 104 315 → 102 983 (the collections just before and after) |
| Rung 10's retained heap, 128 MiB, no new code, a request between three requested collections | 1 | 4 | 0 | 1 727 940 | 17 825 712 both |

The re-form's pause by phase on rung 10's heaps (untimed, other builds running; the reference
executor, eight threads joining at 128 MiB): 26 ms at 128 MiB (mark 5.3, selection 5.1, slide
6.0, fold 1.1, copy 8.7), 108 ms at 512 MiB (36.4, 0.8, 6.5, 1.2, 63.6), 124 ms at 1 GiB (42.1,
1.9, 7.0, 1.3, 72.2): the selection's 5.1 ms at 128 MiB was read before its iteration over set
bits, which brought it to 0.8 and 1.9 ms on the larger heaps. On the kernel image alone a re-form
takes about 9 ms (mark 1 to 2.5, slide 6.2 to 6.4, the copy 0.4). G.7's upper bound is WS-Z5r's
requested compaction, 41.37, 63.30 and 116.04 ms under the reference executor: the timed hold
below reads the re-form against it.

**The planned timed hold** (one, at most 60 minutes and planned at about 40; under the round's
rules — the measuring lock and `HOLD`, a start after 60 s below 5 % total CPU, the driver's floor
and a 60 s settle a part; not run by this slice, its start the administrator's). Binaries from a
`git archive` of the final commit, each in a target directory of its own, SHA-256 recorded: the
default build and `gc-log,frozen-knobs`, the layout L0 (no ADR asks for two here); the kernel
image of that commit's corpus.

1. *The reclaim alone, against G.7's upper bound*: rung 10's retained heaps of 128, 512 and
   1 024 MiB (gc_costs' `requested_compaction_doit` with the request replaced by
   `RuntimeDiagnostics collectCodeGarbage`: three requested collections, the request, three
   requested collections), the reference executor and 15 workers, five runs each under `gc-log`:
   the re-form's pause by phase against WS-Z5r's requested compaction, and the requested
   collections after it against those before. About 30 runs of 2 to 4 s: 6 minutes.
2. *With new code*: G.6's workloads — `Kernel-Collections` re-saved whole five times and
   `Kernel-Compiler` three, a request after each pass; and the same with `collectGarbage` after
   each pass and one request at the end — the reference executor and 15 workers, five runs each:
   the phases, the words reclaimed and folded, and the words each collection copies before and
   after a re-form. About 40 runs of 3 to 6 s: 6 minutes.
3. *The `serve` soak with requests between its passes*: ten minutes, four sessions, 15 workers,
   `MANYTALK_FROZEN_REFORM=25` under `gc-log`, and its base without the knob: 22 minutes.

About 34 minutes with the settles. Rung 11's program S with a request (H.9) is left to WS-P12.1,
whose readings of the candidate take it in gc_costs' `g11` grid; the bench has no request inside
S's loop today.

**The review and its fixes** (an independent review of 68259cae; the integrator's message of
2026-11-24, 04:45; built on the batch branch `ws-fc34`, main 691fc1d3 with WS-FC3 and WS-FC4 up to
a9b015d2 merged).

- *m1, the mark at one thread under the parallel executor*: a helper that took a seat, found no
  work and the pool empty, ended the mark before the leader had joined, so that the leader marked
  alone (the reviewer's instrumented build: 5 of 5 re-forms under `--parallel`). The leader is
  counted among the joined threads before the job is offered; a helper that finds no work waits for
  the leader's batches. The record counts the threads that scanned an object
  (`FrozenReforms::last_mark_threads`, `most_mark_threads`; the report's, `gc-log`'s
  `reform_mark_threads`); `mt-heap`'s `reform_tests` mark with a leader 5 ms late to its own job,
  failing before the fix and passing after it.
- *m2, the rule read the re-form's phases*: the pause `rule_after` read ran from the copy's branch,
  holding the selection, the slide, the fold and the bookkeeping after the copy. The rule, the
  observer and the probe now read the copy's own pause; a test spends 60 ms in the fold and 60
  after the copy and finds the stop's pause 120 ms longer and the rule's reading unchanged.
- *m3, the weak pass's mapping untested*: `tests/frozen.rs` takes the reviewer's doit — a
  `WeakArray` holding region methods and a literal across a re-form that slides them —, which fails
  under the reviewer's mutation B (the weak pass leaving region referents unmapped) in the default
  build as in the verifier's; `reform_tests` checks both weak treatments at unit level.
- *m4, the ceiling's trigger declined every attempt* (the integrator's ruling: keep it, gate it by
  an estimate): the trigger marks only where the estimate of the region's garbage covers B.2's
  shortfall (above), and the estimate starts again at each re-form. `reform_tests` scans ceilings
  down from where the copy fits on an image of 20 000 methods half removed: above the window no
  mark, inside it a re-form that passes B.2's test and runs, nothing declined.
- *n1*: `docs/understand/architecture.md` says the mark runs at the collection's threads; ADR-023's
  amendment of WS-FC1 says what a re-form does with D.1's keys, weak referents and D.3's Symbols.
- *n2*: the re-form's own tables — the mark's and the selection's bitmaps over the semispace, the
  mark's and the map's over the region — are counted against the ceiling with the region's words,
  as the compaction's side tables are (`SharedHeap::reform_table_words`).
- *n3*: `MANYTALK_FROZEN_ROOM=<words>` (`frozen-knobs`) caps a fold, and a test re-forms twice with
  1 000 words of room: what fits folded, the rest counted (`cut_words`) and folded in part by the
  next, the recompiled code running.
- *n4*: `mt-heap`'s `shadow_tests` failing under parallel load, on main too — noted, not this
  batch's.
- *WS-FC4's review, M1* (here because it meets the re-form): the serial `Copier` maps references
  into the region through the slide after a re-form — `fwd`, the symbol table, the weak pass — as
  the parallel copy does; `reform_tests` re-forms by `Copier` and by the parallel copy at 1, 4 and
  8 threads and finds the same graph and region, every reference mapped, and fails with `Copier`'s
  mapping removed. *Its m1*: the region verifier writes an exit line as the command returns — the
  collections after which it checked the region, the words and outward slots compared, the
  table's region Symbols — or `nothing checked` where no heap formed the region, tested at `on` and
  `off`. *Its n1*: step 1d's base is 44 minutes in `scripts/release-gate.sh` and WS-FC4's notes
  (0.5.0's gate log, its 24 parts); *n2*: ADR-034's amendment of WS-FC4 records the shadow
  buffer's fix (A.4, D132); *n3* (the `cfg(not(windows))` test of `compact.rs`) is WS-FC2's, *n4*
  noted.
- *Found by the batch's checks*: `InspectorPrimitivesTest`'s
  `testTheCollectorSettingsChangeAtRunTimeAndRefuseBeforeAnyChange` asserted that a requested
  collection under `--gc-compact always` compacts, and the knob `MANYTALK_FROZEN_REFORM` may make
  that collection a re-form, which copies: it failed once in the verifying build's suite at 15
  workers with a re-form every fifth collection, and every time with one at every collection. The
  assertion accepts the re-form; no shipped trigger re-forms a requested collection (the ceiling's
  needs `auto`).

The batch's targeted checks (D137; the release machine, untimed): `mt-heap`'s tests (220 unit
tests, the seven of the re-form among them), `mt-interp`'s and `mt-tx`'s, `manytalk`'s at the
default and with `MANYTALK_GC_FROZEN_CODE=on` (where one unit test of the default configuration
reads the variable by design), `tests/frozen.rs` under `frozen-verify` (15); the image suite under
the verifying build with GC stress and a re-form every fifth collection — the reference executor,
15 workers, `--gc-compact always` at 15 workers — and under the default build at `off` and `on`,
1 828 passed, 0 failed, 130 skipped each; the fixpoint at `on` with re-forms, 0 differences; C.4's
determinism with re-forms (`--gc-frozen-code on`, 300 seeds, 10 800 re-form records, marks at up
to nine threads); clippy on macOS over the region's builds and both Windows targets, rustdoc,
`tools/docs_check.py`, `tools/cli_doc_check.py` and the tools' tests. The integrator's full
`scripts/check.sh` runs on the batch.

## Implementation notes of slice WS-FC4 (ADR-033 stage C, G.8, D.4, H.3; D136; 2026-11-22 to 11-24)

On branch `ws-fc4` from main 5f8e04a9, on the release machine alone: H.3's WS-FC4 row — the
region's verifiers as gates, the serial oracles taught the region, clippy over the region's
builds (WS-FC1's n3), and the default switched on as the branch's last commit, held until WS-FC2
(Windows' arm) has merged (H.4).

**What was built.**

- *The serial oracles know the region* (H.1's verifiers row; H.8's amendments of ADR-032 A.2 and
  ADR-034 E.4, applied there; WS-Z5's departure 1 closed). The assertions that refused a heap with
  the region are gone from `SharedHeap::copy` and the layout oracle's collection. `Copier` leaves
  a reference into the region as it is (`space::in_region_range` before the forwarding read),
  takes the outward list after the class table, forwarded and stored back, as the parallel copy
  does, and keeps a referent of an application-weak object in the region; its key test, weak pass
  and Symbol sweep are the parallel copy's own functions, which knew the region since WS-FC1, and
  the region's `IdTable` entries the collection's, which carries them over. The layout oracle
  neither marks, moves nor traces the region — the address test in its visit, its key test, both
  weak passes, the symbol table's sweep and the rewrite of the slid objects' slots —, visits the
  outward list in each of its three root visits after the class table, keeps `nil` (a region
  object) where it lies and the region's `IdTable` entries where they lie, and notes the region's
  report line after its compaction as the compaction does.
- *The tests* (`mt-heap`'s `frozen_tests`, in every test build off Windows): one image — the
  copy's test heap with a `nil` of its own, 48 methods of the well-known `CompiledMethod` class
  (their inner and literal objects, IDs on four), completed values, weak objects of both
  treatments and ephemerons keyed by a method and by a doomed object —, loaded with the region
  formed (`nil` in it, as in a kernel image) and collected three times, a method and the doomed
  object dropped after the first: `Copier` against the parallel copy at 1, 4, 8 and 15 threads (or
  `MT_COPY_COUNTS`; the same counts, roots visited, graph through the region and region words),
  the layout oracle against `Copier` (the same survivors, counts and IDs), and the parallel
  compaction against the layout oracle word for word (the active semispace, the region with its
  outward slots mapped, the chunk table, the `IdTable`, the roots, the counts); a fourth, the
  shadow slides with the region (Findings). Each of the oracles' twelve region tests reverted
  alone (three of `Copier`'s, nine of the layout oracle's) fails two or three of the four tests;
  the shadow's address test reverted aborts the fourth.
- *`scripts/check.sh`*: lane L lints `frozen-knobs`, `frozen-verify` and `frozen-census` (WS-FC1's
  n3), and the verifying binary's three features in one build in place of the pair; lane I builds
  the verifying binary (`target/barrier-verify`) with `frozen-verify`; the quiet tail runs its
  three runs under `MANYTALK_GC_STRESS=10000` with `--gc-frozen-code on` stated — the reference
  executor, 15 workers, `--gc-compact always` at 15 workers —, a fourth, `--gc-compact always` at
  `off` (H.3's "one leg at `off`"), and `cargo test -p manytalk --test frozen --features
  manytalk/frozen-verify` (the region verifier under GC stress, the report's mark, the four seeded
  defects). On Linux the same steps run on the host; the Windows targets lint the features under
  `--all-features`, the region compiled off there.
- *The release gate*: step 0 builds the verifying binary as its fifth build (check.sh's features
  and target directory, so step 7 finds it built); step 1d runs every aligned comparison and
  determinism test, copying and compacting, at `on` and again at `off` (ten parts more, named
  `-off`), and the verifying binary's four runs at the machine's counts (`gc-verify-reference`,
  `-workers`, `-compact`, `-compact-off`): 30 + 2·c parts for c counts, 38 on the release machine.
- *`tools/gc_checks.py`*: `aligned` and `determinism` take `--gc-frozen-code on|off`, stated on
  every run (the oracle's too) and in the verdict; no run inherits `MANYTALK_GC_FROZEN_CODE` from
  the environment, so that a check left without the option runs the binary's default.
- *The default switched on* (D136; H.4): the branch's last commit, held until WS-FC2 merges —
  `session::DEFAULT_GC_FROZEN_CODE` true, the help, `cli.rs`' and `tests/frozen.rs`' assertions of
  the default, `docs/use/cli.md`, `docs/understand/architecture.md`, `docs/maintain/development.md`, the primitive's
  rustdoc and the CHANGELOG.

**Departures.**

1. *The leg at `off` is the compacting run at 15 workers*: H.3 names one leg and not which; that
   run takes the most of the collector's paths under both verifiers (every full collection
   compacted, the stopped workers' seats), and the default runs at `off` until the switch.
2. *Step 1d's verifier runs carry `MANYTALK_GC_EAGER=1` and the cores less one copy threads*, as
   every part of step 1d that names a count; check.sh's carry neither (its runs read the session's
   default copy threads).
3. *Clippy's pair became the triple*: the step that linted `barrier-verify` with `heap-verify`
   lints the verifying binary's three features, rather than a fourth step beside it.

**The checks** (the release machine, untimed but where a time is given: under other slices' work,
the machine at 75 to 97 % CPU, its readings no measurement).

| Check | Result |
|---|---|
| `mt-heap`'s tests | 213 unit tests (the four of `frozen_tests` among them) and the 39 of its test binaries pass; the oracles' twelve region tests, each reverted alone, fail two or three of the four `frozen_tests`, the shadow's fix reverted aborts the fourth |
| `tests/frozen.rs` under `frozen-verify` (check.sh's new quiet-tail step) | 8 passed (the region verifier under GC stress, the report's mark, the four seeded defects each caught by its verifier) |
| The verifying binary's four quiet-tail runs, by hand (`MANYTALK_GC_STRESS=10000`, before the verifier's bitmaps) | the reference executor and 15 workers at `on`, 1 828 passed, 0 failed, 130 skipped each (117 and 121 s); `--gc-compact always` at 15 workers at `on` 1 827 passed and one 10 s timeout (171 s; Findings), at `off` 1 828 passed (109 s); barrier-verify about 1 550 to 1 585 intervals each, no store bypassing the site |
| The image suite under `MANYTALK_SLIDE_ORACLE=1`, `--gc-compact always`, the region formed (the layout oracle end to end, the reference executor) | 1 828 passed, 0 failed, 130 skipped (135 s) |
| Step 1d's parts at `on`, by hand on this branch's oracle build (`tools/gc_checks.py`, the gate's commands and counts 1, 4, 8, 15) | `aligned --program fixpoint`: equal to the oracle over 3 261 collections at every count (1 559 756 832 words copied); C.4's determinism under the rule (300 seeds), under `--heap-fixed 16M --gc-compact always` (300 seeds) and under `--level0=broad --gc-compact always` (seeds 1..100): passed; `aligned --program fixpoint --gc-compact always`: failed at 4, 8 and 15 threads before the shadow's fix (Findings); after it equal to the oracle over 3 261 collections at every count, each a compaction; `aligned --program suite`, copying and compacting: equal to the oracle over 1 012 collections at every count (111 067 182 words copied), 1 640 passed of the 1 770 selected; C.4's determinism under the rule and `--gc-compact always` (300 seeds, 13 975 collections at one thread, every seed alike at 15 threads, under the count-up and to the copy): passed; the verifier's `gc-verify-compact` form (`MANYTALK_GC_EAGER=1`, 15 copy threads and workers): 1 827 passed, 130 skipped and one failure, `ToolSessionTest>>testCollectsGarbageOnRequestWithThePauseAndTheHeapBeforeAndAfter` ("Expected 1398 but was 1399": WS-FC1's observation, the test's race under GC stress), 142 s, the verifiers silent |
| The verifier before and after its bitmaps, side by side (the reference executor's suite, `MANYTALK_GC_STRESS=10000`, about 1 620 collections) | 125.5 s at `on` before, 71.8 s at `on` after, 79.5 s at `off` (barrier-verify compares 942 million slots at `off`, 160 million at `on`: the region is not in its snapshot) |
| Lints | clippy `-D warnings` over `frozen-knobs`, `frozen-verify`, `frozen-census` and the verifying binary's three features (`mt-heap`, `manytalk`), both Windows targets with default and all features; `tools/docs_check.py`, `tools/cli_doc_check.py`; the tool tests (550, 3 skipped) |
| `scripts/check.sh` under the measuring lock (copied, a 4-hour alarm counting the wait) | green on fce5043c, 03:44:33 to 04:05:31 (it waited from 03:35 for the integrator's run); the image suite 1 828 passed, 0 failed, 130 skipped under both executors and in each of the verifying binary's four runs (barrier-verify 1 538 to 1 624 intervals each, no store bypassing the site; 150 to 160 million slots compared at `on`, 905 million at `off`), `tests/frozen.rs` under `frozen-verify` 8 passed |

**What the gates add.**

- *`scripts/check.sh`*, read in its run under the lock on fce5043c (below) against main's
  check of c6d68b45: lane L's three clippy runs more took 7 s, beside the test binaries, and the
  lanes' wall time is lane T's; the quiet tail gained the fourth run (68 s), `cargo test --features
  frozen-verify` (109 s) and the region verifier in three runs, which took 58, 63 and 61 s where
  main's took 39, 39 and 43 s — in a run whose unchanged steps took 1.3 to 1.4 times main's (the
  image suites 42 and 48 s against 31 and 34, the timed binaries 235 against 192 s), the machine
  under the system's media analysis at about three cores. About 3 to 4 minutes more, the most of
  it the fourth run and the cargo test; the whole run 20 min 58 s, main's 14 min 28 s.
- *The release gate*: step 0 one build more, beside the four (check.sh's verifying binary, which
  step 7 then finds built). Step 1d gains the ten `-off` parts, whose twins took 1 769 s at
  0.5.0's gate on the release machine (two of them failing early there), and the four verifier
  runs, each about as long as check.sh's runs of the same form under the gate's load: about 35 to
  40 minutes more of step 1d's lane, from about 44 (0.5.0's gate on the release machine: its 24
  parts, 2 636 s, the figure `scripts/release-gate.sh` states) to about 80 minutes. Step 1d runs
  in phase B beside the stage gates' runs, which took 94 minutes at 1 000 seeds at 0.5.0's gate,
  so the gate's wall time should stay theirs (an estimate from those times; the gate was not run
  here).

**Findings.**

- *The shadow slides took a reference into the region for the semispace's* (fixed in a commit of
  its own, `compact.rs`, ADR-034's stream). The first try of step 1d's parts at `on` failed
  `gc-aligned-fixpoint-compact`: at 4, 8 and 15 copy threads a compaction's helper panicked,
  "Oop(ref 0x1800001d9810) lies above the allocated part of the space", and the process aborted
  (ADR-034 A.9); at one thread it passed, and so did every copying part. The rewrite of a shadow's
  buffer (`Job::rewrite_words`, slice WS-RC6's D132) had no address test of the region where the
  rewrite in place has one. A shadow slides into a buffer only on a helper (or under the tests'
  eager order), and a slide is cut into shadows only where its chain of waits passes the cap, 256
  regions (4 MiB): the suite's semispace at `on` holds far less, so check.sh's compacting run
  never cut a slide, and `frozen_tests`' heap was too small too; the fixpoint grows the heap past
  it. In the shipped build at `on` a session past 32 MiB live whose compaction cut its slide into
  shadows could have aborted so. The fix is the address test; the test, `frozen_tests`' fourth,
  grows the region's heap by 40 regions of objects naming `nil` and methods, cuts its slide into
  shadows at a cap of 4 with 3 buffers, in the job's order and the eager one, and compares it with
  the layout oracle word for word at 1, 4, 8 and 15 threads; without the fix it aborts at the first
  shadow.
- *The region verifier was the verifying binary's dearest check* (made cheaper in a commit of its
  own, `verify.rs`): after every collection it built two hash sets — the outward list's 19 535
  slots and the region's 165 899 first words — and looked each of the region's 1.7 million words
  up in both, about 33 ms a collection. Bits over the region's words now (the verifier's own
  `Starts`), the checks and their faults the same (the checks above).
- *The test's race of WS-FC1's notes, once*: `gc-verify-compact`'s form by hand failed
  `ToolSessionTest>>testCollectsGarbageOnRequestWithThePauseAndTheHeapBeforeAndAfter` with
  "Expected 1398 but was 1399" — the collections' count one higher than the test read before its
  refused request, a collection GC stress triggered between the two reads —, the verifiers silent.
  The race is main's, handed to a K-slice; the new runs under `MANYTALK_GC_STRESS=10000` (check.sh's
  fourth, step 1d's four) give it more chances to show.
- *A parallel test near its limit under load*: in the first try of the quiet tail's runs, beside
  this slice's own step 1d try and other slices' work (the machine at 96 % CPU),
  `ConcurrencyFacilitiesTest>>testUnitsLeftSealedAndDiscardsRetireWithTheirOwners` passed its 10 s
  limit once under `--gc-compact always` at 15 workers; alone at either setting it took 4 to 11.7 s
  in six runs under the same load, at `off` as at `on`: the load's, not the region's.

**The default switched on** (the branch's last commit, held: H.4 places it after WS-FC2, Windows'
arm, has merged, and the brief has it merged no sooner). `session::DEFAULT_GC_FROZEN_CODE` is
true: a session's load forms the region unless `--gc-frozen-code off` (or
`MANYTALK_GC_FROZEN_CODE=off`) opts out, and `RuntimeDiagnostics frozenCode` answers `#on` by
default; the help, `cli.rs`' and `tests/frozen.rs`' assertions of the default, `docs/use/cli.md`,
`docs/understand/architecture.md`, `docs/maintain/development.md`, the primitive's rustdoc and the CHANGELOG say so.
No session saves an image (only `build` does, which forms no region), so `ImageError::FrozenRegion`
meets no command at the default. Two tests assumed the default `off` and say the default now:
`cli.rs`' `without_an_option_the_heap_has_the_default_ceiling_and_the_rule` (the session's
`HeapConfig` with `frozen` the default's) and `tests/frozen.rs`' variable test (an unusable value
ignored, the default deciding); and `heap_limit.rs`' `out_of_memory_falls_at_c_prime` read C′ and
`never`'s half at the default's region, so it reads both settings now, at `on` over the ceiling
less the region's words that `frozenCode` reports (1 727 665 in this branch's image: C′ 6 460 698
words on the release machine, 8 152 026 at `off`). Checked on the commit: `cargo test -p manytalk`
whole (every test binary passing), clippy `-D warnings` for `manytalk` on macOS and both Windows
targets, rustdoc, `tools/docs_check.py` and `tools/cli_doc_check.py`. **Left for when WS-FC2 is
in** (H.4; the brief): the image suite, the fixpoint, C.4's determinism and the release gate's dry
run with the default on, on the merged tree, and check.sh's run of the batch.

## Implementation notes of slice WS-FC5 (ADR-033 H.3, H.5; D136, question 3; 2026-11-24)

The bounded look of H.3's row (D75, in D131's form, about two hours) at H.5's first two effects:
why rung 10 copies more MiB at 15 workers with the region, and its footprint at 1 GiB under the
reference executor; what would change them; a recommendation. A fix it proposes is decided
separately (D136). On main 5f8e04a9's code, the release machine alone.

**What ran.**

- *A probe in the measuring build `gc-log`* (ce042e7b, 8480d05d; the default build's code
  unchanged; `docs/use/cli.md`): a `gc-rule:` line per collection after the records, the heap rule's
  inputs and choice as `Rule::after_in` reads them (the clock, L, the interval's A, M and pauses,
  r̂, ĉ, B*, the floor with the region's words, the budget before and after, the bound); and two
  options the look reads, neither a decision: `MANYTALK_FC5_BSTAR=region`, B*'s pause term over
  L + R as the floor's is (`bstar` below), and `MANYTALK_FC5_TOUCH=flat`, a requested
  collection's touch-ahead expecting no growth (`flat`).
- *Untimed, beside other slices' builds* (the machine at 25 to 100 %), the probe's binary on one
  image: rung 10 at 128, 512 and 1 024 MiB and rung 3 at 1 and 8 MiB under the reference executor
  at `off`, `on`, `bstar` and `flat` (rung 10 also `off` with `flat`), one run each — under counts
  the collection points are the program's (E.7), not the load's —; rung 11 under the reference
  executor at `on` and `bstar` (S and F also at `off`, S four times at `on` and `flat`). Rung 10
  at 15 workers, three runs a cell, is **void**: at that load the count-up chose one or two copy
  threads and the copy read 3 to 4 ns per live word, ten times a quiet machine's, B* five to seven
  times the floor.
- *WS-Z5r's records read again*: its hold C10's `gc-log` and timed rows, and its counts.
- *One hold*, FC5H, planned at 108 runs and about 18 minutes (rung 10 at 15 workers at both
  settings, main's binary and the probe's, five runs a cell, `bstar` and `flat` beside; the
  binaries from `git archive`s of 5f8e04a9 and 8480d05d, one image): the other slices told from
  07:20, the pre-wait quiet from 07:36:22, the measuring lock and `HOLD` at 07:37:22, **the floor
  refused** at 07:37:44 (median 9.75 %, a burst right after the quiet span), every lock removed
  then. Its one restart was not run: the session's permission check refused it. The
  administrator then approved one hold more (2026-11-24, 08:54): rung 10 at 1 GiB and 512 MiB at
  15 workers, `on` against `off` on the probe's binary, five rounds each (20 runs, about 4
  minutes). Its start was refused by the same check at 08:55, before any lock was taken; **the
  administrator started it in their own terminal** (FC5H2, below). The first hold's records are
  kept, set aside.

**The quiet readings on one binary (hold FC5H2, started by the administrator, 2026-11-24).**
WS-FC5's driver, the lock taken first and quiet then waited for: the other slices told and the
measuring lock at 09:15:38, quiet for 61 s from 09:15:40, the floor's median 2.165 % at 09:17:03,
done at 09:20:35 (4.9 minutes), every lock removed then; one run (1 GiB at `on`, round 2) read
6.7 % after it, was marked and repeated, and its repeat is read. The probe's binary (8480d05d),
rung 10 at 15 workers, `on` and `off` alternating, five rounds a heap; medians of five, the
`gc-log` build's pauses:

| Cell | Loop collections | MiB copied, loop and request | Pause number, ms | Share, % | Footprint, MiB | ĉ at the loop, ns per word | B* ÷ floor after the loop's collections |
|---|---|---|---:|---:|---:|---:|---|
| 1 GiB, `off` | 2, 2, 1, 2, 1 | 3 285.1 | 39.68 | 2.48 | 4 428 | 0.275 | 0.78 to 0.93 at 15 threads; 1.12, 1.14 at 8 |
| 1 GiB, `on` | 2 in all five | 3 245.6 | 49.02 | 3.10 | 4 407 | 0.344 | 0.64 to 0.79 at 15 threads; 0.95 to 1.11 at 8 |
| 512 MiB, `off` | 3 in all five | 2 218.2 | 31.82 | 2.98 | 2 549 | 0.428 | 0.90 to 1.18 at 15 threads; 1.10 to 1.65 at 8 |
| 512 MiB, `on` | 4, 4, 4, 4, 3 | 2 706.8 | 19.23 | 2.42 | 2 245 | 0.264 | 0.69 to 0.99 at 15 threads; 0.92 to 1.30 at 8 |

The count-up chose 15 copy threads or 8 from run to run at both settings (1 GiB: `off` 15 in
three runs, `on` in two; 512 MiB: `off` in one, `on` in four), and the thread count moves every
timed column. At equal threads `on` copies 16 to 18 % cheaper per live word (1 GiB: 0.230 against
0.275 ns at 15 threads, 0.345 against 0.422 at 8; 512 MiB: 0.263 against 0.316, 0.355 against
0.429) and pauses shorter (1 GiB: 32.8 against 39.6 ms at 15 threads, 49.1 against 60.6 at 8;
512 MiB: 19.1 against 23.0, 25.3 against 31.9). The medians read 1 GiB's pause number and share
worse at `on` only because `on` drew 8 threads three times: at 8 threads `off`'s single loop
collection gives it a share of 1.95 % against `on`'s 3.11 (its pause number 60.6 ms, past D92's
50, against 49.1); at 15 threads `on` reads 2.10 to 2.23 % against 2.48 to 2.59.

**Why (question 1).**

1. *At 512 MiB and 15 workers there is no effect* (CONFIRMED, from WS-Z5r's records). D.5's MiB
   copied there is the median of two `gc-log` runs, so their mean: the base's 1 386.4 is 554.6
   (no loop collection) and 2 218.4 (three), stage C's 2 165.5 three in both runs. The base's
   first run read its first collection at 22.1 ms, 6.1 ns per live word against 0.5 to 0.6 in
   every other run; E.5's median of the collections so far then gave B* a threshold of 392 M words
   before the loop, past the loop's 296 M. The timed rows of the same hold read three loop
   collections in all five rounds at both builds. Per collection stage C copies 1.73 M words
   fewer, the region's (2.4 %). **But on one binary the effect is there** (FC5H2): `on` made four
   loop collections in 4 of 5 runs against `off`'s three in all five, 2 706.8 MiB against 2 218.2
   by the medians (+22 %), the pause number lower (19.23 against 31.82 ms) and the share's
   median too (2.42 against 2.98 %), but that median mixes thread counts: at 15 threads both, `on`
   reads 2.32 to 2.44 % against 2.15 % (the batch review's m1). It is the mechanism of item 2: at 15 threads `on`'s cheaper
   copy keeps B* below the floor (0.69 to 0.99) where `off`'s passes it (1.04, 1.18), and the
   loop collects at the floor once more. WS-Z5r's timed rounds had drawn 8 threads.
2. *At 1 GiB and 15 workers: B*'s pause term at the floor's edge* (CONFIRMED as the mechanism).
   The floor is the same at both settings (L + R = 143.53 M words, the base's L), and so is the
   budget the setup's request leaves (E.4). The loop's first collection falls after about 143 M of
   its 296 M words; a second falls where the budget after the first is below the about 153 M left.
   The base's B* passed that in 2 of its 5 timed rounds and 1 of its 2 `gc-log` runs (152.4 M,
   1.06 L), stage C's in none: its copy reads 0.35 ns per live word at the loop against the
   base's 0.40, at the same 8 copy threads (the count-up's choice at both), so its B* stays below
   the floor. Stage C made two loop collections in every run, the base one or two; the medians of
   five are two and two, stage C then copying 1.2 % less. **FC5H2 confirms it on one binary**:
   `off` made one loop collection in 2 of 5 runs, both at 8 threads (B* 1.12 and 1.14 of the
   floor), `on` two in every run (0.95 at 8 threads); the medians of five are two and two, 3 285.1
   against 3 245.6 MiB, the means 2 847 against 3 246. The cheaper copy is the region's: 16 to
   18 % per live word at equal threads (above). Why the copy is cheaper per word there is
   PLAUSIBLE: rung 10's leaves are 16-slot Arrays of `nil`, 84 % of the
   live words at 1 GiB, and `nil` is a seed of the region (G.1), so the address test passes over
   each such slot without reading `nil`'s header or writing the slot.
3. *The 1 GiB footprint under the reference executor: the setup's moved collection points and the
   touch-ahead after its request* (CONFIRMED: read with `flat`, and a model of each semispace's
   touched words over the records reads within 40 MiB of every peak). Under counts B* = r̂κL × 39
   sets the setup's budgets, about 5.1 L on the semispace's own L: after the first collection, at
   1.92 M live words against the base's 3.65 M, the budget is half the base's (the floor and the
   first budget after the load are the base's, the review's M1), so stage C's setup collects at
   1.9, 11.8 and 72.3 M words where the base's does at 3.6, 22.4 and 137.5 M. After the setup's
   request, at 141.8 M, the touch-ahead (ADR-032 F item 3; `plan_pages`) expects the live words to
   grow again as they grew since the last collection, from 72.3 M, and touches the idle semispace
   up to 211 M words: 530 MiB that no copy uses, the loop making no collection. The base's last
   setup collection, at 137.5 M, leaves it 6 M words. The footprint reads 4 999 MiB against 4 523
   (WS-Z5r's 5 015 and 4 537). **The setup copies less, not more**: 656 against 1 248 MiB; WS-Z5's
   "550 MiB more", and H.5's, read touched pages as copied. The overshoot is not the region's: in
   the untimed runs at 15 workers, whose collection points the load moved, one base run read
   5 105 MiB and its others 4 479 and 4 571, stage C's 4 633 to 5 323, as each setup's last
   collection fell.
4. *At 128 MiB under the reference executor the loop makes 3 collections against 4* by the same
   moved points, there in stage C's favour: 408 MiB copied against 597.
5. *Not the floor's inputs, not the count-up's threads* (CONFIRMED): the floor and the first
   budget are the base's in every run read. The count-up's threads are not the region's — in
   FC5H2 it chose 15 or 8 from run to run at both settings —, but they set where B* falls against
   the floor, so a cell's loop count follows the threads drawn as well as the setting.

So H.5's first effect is B* on the semispace's own pauses where B* governs — rung 10's setup, rung
3, the 512 MiB and 1 GiB loops at the floor's edge —, as E.6 (2) designs it (a shorter pause gives a
smaller heap at the same share), and what that costs or saves follows where the moved points fall
against a program's phases. Rung 11 is the floor's at both settings: under counts B* reads at most
0.11 of the floor in S and 0.18 in F at `on`.

**What would change it (question 2).** D102 holds: no threshold fixed before readings.

| Option | Under the reference executor (read) | At 15 workers | Risk; size |
|---|---|---|---|
| (A) B*'s pause term over L + R, as the floor's | the base's collection points at every cell: rung 10 at 1 GiB 4 514 MiB footprint (the base 4 523), 1 082 MiB copied (unchanged); at 128 MiB 544 MiB copied (now 408, the base 597); rung 3 at 1 MiB 14 collections (now 105) at 367 MiB (now 79), at 8 MiB 10 (22) at 533 (245); rung 11 as now (S 202 collections and 208 MiB, F 125 and 402.5, T3 7 against 8) | B* rises by R ÷ L, 1.2 % at 1 GiB, 2.4 % at 512 MiB; in FC5H2's traces `on`'s B* where a loop collection is decided is at most 0.96 of the floor, 0.98 with (A): the loop counts stay | gives back the memory stage C saves wherever B* governs on a small live set (rung 3's footprint 4.7 and 2.2 times), and under the wall clock counts a pause no copy pays, the share below s*; ADR-032 E.2 amended; S |
| (B) no growth expected after a requested collection (`flat`) | rung 10 at 1 GiB 4 468 MiB (now 4 999; the base 4 523, with it 4 489), no collection point moving; rung 10 at 128 and 512 MiB, rung 3 and S unchanged (S 201 to 204 collections and 85 to 102 MiB over four runs at either) | modelled: the nine untimed 1 GiB runs at 4 428 to 4 457 MiB touched, from 4 428 to 5 282; not read at quiet | a live set that grows after a request pays its pages' first touch in the next full collection (about 50 µs per MiB on the release machine, ADR-025 S4), the touch-ahead after it as now; ADR-032 F item 3 amended, both settings; XS |
| (C) a budget floor (B ≥ k L, or a size) | — | — | no reading supports a k (D102); moves the base's points too |
| (D) leave it | — | — | H.5 restated as read here |

**Recommendation (question 3).**

- *The budgets: no fix; H.5's first effect stays a known limit, restated.* At 512 MiB and 1 GiB at
  15 workers stage C can make one loop collection more than `off` where its cheaper copy keeps B*
  under the floor (FC5H2: 512 MiB in 4 of 5 runs, 1 GiB in 2 of 5), its pauses shorter at equal
  threads all the same — E.6 (2) as designed. (A) does not change that
  (R ÷ L is 1 to 2 % at those heaps); under counts it would put back the base's points, and with
  them the base's memory wherever B* governs on a small live set, and 136 MiB more copied at 128
  MiB. The release states: rung 10 at 512 MiB and 1 GiB at 15 workers may make one loop
  collection more than at `off` (about 0.5 or 1 GiB copied, 19 to 50 ms more in pauses).
- *The footprint: a fix slice of size XS*, option (B) in the shipped build at both settings — a
  requested collection's touch-ahead expects no growth (ADR-032 F item 3 amended; a unit test of
  `plan_pages`; the probe's `MANYTALK_FC5_TOUCH` retired with it) — read by WS-P12.1 with its rows:
  the one footprint cell where stage C reads above the base (D.5 (v)) reads 4 468 MiB against
  4 523, and the base's own overshoot, which other heaps meet, goes too. Without it, the release
  states the cell with its cause.
- *The administrator's decisions (the integrator's message of 2026-11-24, 08:54)*: B* stays as
  built, and the possible extra loop collection at 1 GiB is a known limit; option (B) becomes a
  fix slice of size XS, which also retires `MANYTALK_FROZEN_FLOOR=own`. FC5H2, read after them,
  adds 512 MiB to that known limit (one loop collection more in 4 of 5 runs): the administrator's
  to note.
- *For WS-P12.1*: D.5's MiB copied over five `gc-log` runs a cell, their median — two runs' mean
  made WS-Z5r's 512 MiB figure —, and the copy threads each run drew (the count-up's 8 or 15 move a
  cell's loop count and pauses as much as the setting does). `MANYTALK_FROZEN_FLOOR=own` is not used
  by this proposal: H.2 retires it; the probe's `gc-rule:` lines can stay in `gc-log`,
  `MANYTALK_FC5_BSTAR` retires with the decision.

## Implementation notes of slice WS-FC6 (ADR-033 H.5; ADR-032 F item 3; D138; 2026-11-24)

The fix the administrator's decision D138 (1) chose from WS-FC5's options, option (B), with the
retirements it names; size XS. On ws-fc5's head (2d04bc34, main 5f8e04a9's code with WS-FC5's
probe), the release machine alone, nothing timed.

**What was built.**

- *A requested collection's touch-ahead expects no growth* (ADR-032 F item 3 as amended, both
  settings). `SharedHeap::rule_after` passes `plan_pages` the growth term: the live words' growth
  since the last collection after a full-space collection (`Kind::Full`), none after a requested
  one (`Kind::Requested`: a program's `collectGarbage`, a save's, the count-up's on its scratch
  heap, a requested compaction's copy under `never`), so that the idle semispace is touched to the
  live words and the copy's tails. The probe's way, overwriting `RuleState::last_live` before the
  plan, is not used: `last_live` is read by the growth term alone and written at the rule step's
  end, so the probe's trick was the same behaviour, but passing the term keeps `last_live` the last
  copy's L and `plan_pages` a function of its arguments. A full-space collection's plan is
  unchanged.
- *The compacting path* (the brief's question): `plan_compacting_pages` estimates no growth —
  nothing is touched ahead of the idle semispace while the heap compacts (ADR-034 C.5), the side
  tables are touched to the threshold's index, and its give-backs keep the threshold's index with
  its tails and the leading request's words —, so nothing applies there and it is unchanged. No
  other place estimates growth after a request: E.4's budget after one (B raised to the floor) is
  the threshold's, not the pages', and Windows' charge plan (ADR-034 C.6) reads the planned marks
  `plan_pages` sets.
- *The probe's options removed*: `MANYTALK_FC5_TOUCH` (now the behaviour) and `MANYTALK_FC5_BSTAR`
  (declined, D138 (1)); the `gc-rule:` lines stay in `gc-log`. B*'s rustdoc says its pause term is
  the semispace's own L by decision.
- *`MANYTALK_FROZEN_FLOOR=own` retired* (H.2): `frozen::region::floor_extra` answers the region's
  words and is kept as the one place that names the floor's extra (main's re-form, WS-FC3, calls
  it with the new top); the comments of `rule.rs` and `image.rs`, both `Cargo.toml`s' feature
  comments, the bench's `:own` key and its condition field, `docs/use/cli.md`, `docs/maintain/development.md`,
  `docs/understand/architecture.md`; RESULTS.md's `:own` rows keep their readings with a line that the key is
  retired. `tests/frozen.rs`' first-collection test is rewritten: under `frozen-knobs` the variable
  now moves nothing (the same count as without it), where it asserted an earlier collection.
- *The test* (`gc::touch_ahead_tests`): the rule step over readings made for the test, 2 M words
  live at the collection before and 4 M at this one, carved to them: a full collection plans the
  idle semispace to the live words, their growth and the tails (4 M + 2 M + 131 072 words at the
  default heap's tails); a requested one, a save's and a requested compaction's copy plan the live
  words and the tails. With the growth kept for requests it fails (6 422 528 planned against
  4 325 376).
- *The documents*: ADR-032 F item 3's amendment; H.5's first effect a known limit as D138 (1)
  widened it, its second marked fixed, the fold-in trigger a known limit (D138 (2)), the open points
  of the amendment answered; the CHANGELOG's WS-FC5 line corrected after FC5H2 (one loop collection
  more at 512 MiB too) and a line under Changed; `docs/use/cli.md`'s pages touched ahead.

**The readings** (untimed, beside the slice's checks; one `gc-log` run a cell under the reference
executor, whose counts are exact; binaries from `git archive`s of 5f8e04a9, main's code here, and
of this slice's first commit 302bd875, both `--features gc-log` (`a3b45130…`, `4ba4c368…`), one
image (`a2614115…`, WS-FC5's); MiB copied over the run, rung 10's loop over its loop and the
request after it; the process's peak footprint by `/usr/bin/time -l`):

| sample | setting | collections (requested): main; WS-FC6 | MiB copied: main; WS-FC6 | footprint MiB: main → WS-FC6 |
|---|---|---|---|---|
| rung 10, 1024 MiB | `off` | 5 (2); 5 (2) | 3 437.5 (loop 1 095.0); the same | 4 534 → 4 481 |
| rung 10, 1024 MiB | `on` | 5 (2); 5 (2) | 2 819.8 (loop 1 081.9); the same | **5 006 → 4 484** |
| rung 10, 512 MiB | `off` | 5 (2); 5 (2) | 1 862.1 (loop 1 109.1); the same | 3 398 → 3 398 |
| rung 10, 512 MiB | `on` | 5 (2); 5 (2) | 1 728.5 (loop 1 082.7); the same | 3 387 → 3 388 |
| rung 10, 128 MiB | `off` | 6 (2); 6 (2) | 773.7 (loop 596.7); the same | 2 240 → 2 241 |
| rung 10, 128 MiB | `on` | 6 (2); 6 (2) | 648.3 (loop 408.0); the same | 2 114 → 2 113 |
| rung 3, 1 MiB | `off` | 14 (1); 14 (1) | 207.9; the same | 376 → 377 |
| rung 3, 1 MiB | `on` | 105 (1); 105 (1) | 181.5; the same | 78 → 80 |
| rung 3, 8 MiB | `off` | 10 (1); 10 (1) | 211.7; the same | 544 → 544 |
| rung 3, 8 MiB | `on` | 22 (1); 22 (1) | 185.4; the same | 248 → 246 |
| S (rung 11) | `off` | 203 (141); 203 (141) | 2 885.0; 2 885.2 | 120 → 119 |
| S (rung 11) | `on` | 204 (141); 204 (141) | 210.3; 210.4 | 101 → 103 |
| F (rung 11) | `off` | 125 (0); 125 (0) | 2 048.8; the same | 171 → 166 |
| F (rung 11) | `on` | 125 (0); 125 (0) | 402.5; the same | 157 → 155 |

- *The cell H.5 names reads as the base does*: rung 10 at 1 GiB at `on` peaks at 4 484 MiB where
  main peaks at 5 006 (−10.4 %), against 4 481 at `off` with the fix (main's 4 534; the batch
  review's n4), as WS-FC5's `flat` read it (4 468);
  no collection point moves and the MiB copied are main's to the tenth.
- *The base's own overshoot goes too*: at `off` 4 534 → 4 481 MiB, its last setup collection's
  growth (about 6 M words, WS-FC5's item 3) no longer touched ahead after the setup's request.
- *Everything else is main's*: the same collections, requested ones and MiB copied in every cell
  (S's 0.1 to 0.2 MiB the suite's own spread, its collections the same), the footprints within 5
  MiB — the run-to-run spread: F makes no requested collection, so its plans are main's by
  construction, and it reads 2 and 5 MiB apart. The suite passes at both settings on both binaries
  (1 828 passed, 0 failed, 130 skipped, seed 1) and the fixpoint reads 0 differences.
- *Not read here*: rung 10 at 15 workers, WS-P12.1's on one binary (WS-FC5's recommendation); the
  change moves no collection point there either, a request's plan being pages, not the rule's.

**Departures and notes for the merge.** `floor_extra` is kept as a function, not inlined: main's
re-form (WS-FC3, `reform.rs`) calls it, which this branch, cut before WS-FC3 merged, does not
have. `tests/frozen.rs`' test is rewritten, not removed (the brief's either). `docs/use/cli.md` gains
a paragraph on the pages touched ahead, the behaviour's one effect a user can see (the footprint).
No full `scripts/check.sh` (D137); the targeted checks are in the hand-back.

## Implementation notes of slice WS-K41 (ADR-033 H.5; 2026-11-24)

Two of Batch H's review's optional findings, on branch `ws-k41` from main b71d1aeb, on the release
machine (builds and tests only); from 12:09. ADR-032's note of the slice has its other items.

- *n3, the probe's `gc-rule:` lines* (WS-FC5's probe, kept by WS-FC6). The lines were the heap
  rule's steps, the count-up's copies of its scratch heap among them (`clock=off`), which `gc-log`
  records nothing of (ADR-032 D.4), so their count was not the records'. They are left out now
  (`Rule::after_in`'s `logged`, false for `Cause::CountUp`), not marked: in a heap the rule places
  the k-th line is the k-th record's collection. A fixed heap (`--heap-fixed`) takes no rule step
  and has no line, as before; under `MANYTALK_GC_NURSERY` a copy's `budget=` stays the rule's own,
  not the knob's B_Y in force, which the record's `nursery_words=` and `threshold_after_words=`
  give. Both are said in `docs/use/cli.md`'s `MANYTALK_GC_LOG` row and in `gc_log::RuleTrace`'s
  rustdoc. The test `gc_log::tests::the_count_ups_copies_leave_no_rule_trace` (two count-up copies
  and a requested collection of one heap: one trace and one record) reads three traces without the
  flag. The lines' format is unchanged.
- *n2, the touch-ahead's trade* (WS-FC6's paragraph in `docs/use/cli.md`): it gave the release
  machine's 50 µs per MiB alone; it gives ADR-032 F item 3's three costs now (50, 178 and 207 µs per
  MiB) and the trade, a live set that grows after the request paying its first touch in its next
  full pause (about 5 ms per 100 MiB on the release machine, 18 to 21 on x86-64). H.5's second
  effect says that WS-P12.2 reads one such cell on x86-64.

## Implementation notes of slice WS-FC2 (ADR-033 H.3; ADR-024 B.6; D124 to D126, D136; 2026-11-25)

On branch `ws-fc2` from main 36b353d3, written on the release machine and run on the
administrator's Windows machine (x86-64, 64 cores, 128 logical processors; untimed, beside other
slices' builds) from 21:38 to 22:34 on 2026-11-25, its work directory removed after: H.3's
WS-FC2 row, Windows' arm of the frozen code region, then WS-FC4's last commit, the default
switched on (H.4), cherry-picked as this branch's last.

**What was built.**

- *The region compiled on Windows.* Every `not(windows)` that compiled the region out is gone —
  `mt-heap` (the region's module and its re-form, the four spaces `locate` masks, the address test
  in the copy, the compaction, the key states, the weak and symbol passes and the oracles, the
  outward list's visit, the floor's and the bounds' region words, the record, the verifier and its
  seeded defects, the tests `frozen_tests` and `reform_tests`), `manytalk`'s report lines and
  `tests/frozen.rs` —, each with its Windows alternative (`SPACES` 2, `FrozenCode::default`, a
  region-less load and copy). `mt_heap::FROZEN` is true in every build. The count-up's scratch
  heap lies four strides up on Windows too.
- *The region on the reservation arm* (ADR-024 B.6's amendment). `Space::region` makes the
  region's space: off the arm the fresh mapping it was (D130); on it a reservation of
  `frozen::region::reservation_words` — four times the load's selected words, at least 64 MiB —
  of which the load's words alone are committed (the carve's step stopped at the region's top) and
  then written. A re-form commits the words its fold adds before it writes them
  (`Space::commit_region`); a commit the system refuses folds nothing, the selection counted as cut
  and left in the semispace behind outward slots, so that a fold never fails a re-form (H.9); the
  re-form's carve of the new top stops there too, and the pages above a re-form's new top are given
  back by the decommit, as before off the arm by `madvise`.
- *The commit charge counts the region once* (D124, D125; ADR-034 C.6's amendment):
  `SharedHeap::region_committed_words` joins the side tables' words in both checks' `side`, which
  neither cuts, and in the pause's peak and its charge after the cuts (`GcStats`'
  `peak_charge_words`, `last_charge_words`).
- *Under `--zeroed-semispaces`* the semispaces stay half the ceiling each, and the region, a
  reservation committed as it fills whatever that option says, lies above the ceiling's commit,
  about 13 MiB, as D126's side tables do: `docs/use/cli.md` says so beside D126's statement.
- *The region's own code on the arm.* `Space::load`, `store`, `index` and `shape_at` compile on
  the reservation's arm (they were the tests' there): the region's rule, its re-form, the outward
  list's visit and the verifiers read the region and the semispace inside a stop or at the load
  through the committed prefix, an acquire load an access; the mutator's operations index a
  view's borrow as before (ADR-027 B.1 (ii)). `Space::view` answers the space itself off the arm,
  so that a caller borrows a view on every arm alike.
- *Clippy on both Windows targets*: at the default features and with `--all-features` (check.sh's
  pair, the latter taking the measuring arm `zeroed-semispaces`), and by hand with the region's
  measuring and test builds on the reservation arm (`frozen-knobs`, `frozen-verify`,
  `frozen-census` with `frozen-verify`, the verifying binary's three, `copier-oracle` with `gc-log`
  and `frozen-knobs`, `placement`); rustdoc `-D warnings` for Windows.
- *FC4's n3*: the compaction's address tests, `cfg(not(windows))` in `compact.rs`, compile and run
  on Windows; `frozen_tests` (the oracles against the parallel copy and the compaction with the
  region) and `reform_tests` run there, with one test of the arm's own (below).

**Departures.**

1. *`Space::load`, `store`, `index` and `shape_at` on the arm in every build* (above), where the
   brief left the means open: the region's code is the collector's, inside a stop or at the load,
   and threading views through G.1's rule and the re-form would have changed every function of
   them on macOS and Linux too.
2. *A fold whose commit is refused folds nothing*, rather than the part that fits the commit:
   the system's refusal is its commit limit, and H.9's cut is counted either way.
3. *The fold's commit falls after the copy's commit ahead was capped* (`fit_copy_commit` runs
   before the re-form): inside a re-form's stop the charge may pass the ceiling's room by the
   words folded — the region's growth, which the semispace's copy no longer carries —, and the
   rule step after it holds it within the ceiling again.
4. *ADR-032 A.1's assertion lets one build off*: the measuring build `placement` on the
   reservation's arm, four spaces of 64 bytes, puts `active` at 256; it runs on x86-64 alone,
   where no immediate offset bounds a load, and Windows' ARM64 build is compiled, never run. The
   shipped arm's four spaces of 56 bytes put it at 224.

**The checks** (untimed: outcomes and counts; D137, targeted). The kernel image of the branch's
corpus (8 972 methods, 10 115 blocks), its region 2 038 557 words (15.55 MiB), 193 328 objects
and 22 384 outward slots on both machines.

*On the administrator's Windows machine* (the work directory a fresh clone of a bundle of the
branch, everything built there; first on the arm's commits, then again with the switch):

| Check | Result |
|---|---|
| The image suite, the default build, the reference executor and the parallel one (63 workers), `--gc-frozen-code on` and `off` | 2 084 tests, 1 954 passed, 0 failed, 130 skipped in each of the four; the first run at `off` under the reference executor had one error, `HttpServerTest>>testListenerActorServesUntilStopped` ("cannot listen on 127.0.0.1 port 8799": the two reference suites ran side by side, and the test listens on a fixed port), and passed alone |
| `mt-heap`'s and `mt-platform`'s tests | the unit tests 240 passed (the arm's new test among them, `frozen_tests` and `reform_tests` running on Windows for the first time) after the fix of `the_switch_makes_both_semispaces_zeroed_allocations` (Findings); every integration test binary and `mt-platform`'s passed |
| `manytalk`'s `--test frozen` and `--test heap_limit` | 8 and 11 passed, at the default `off` and again at `on` (the switch) |
| The seeded defects and the region verifier, `cargo test -p manytalk --test frozen --features manytalk/frozen-verify` | 15 passed (397 s): G.8's seeded defects and the re-form's, each caught by its verifier, the region verifier and GC stress with re-forms under both executors and `always` among them |
| `RuntimeDiagnostics frozenCode` after a requested collection: at `on` and `off`, under `--zeroed-semispaces --heap-limit 512M` at both, and under `--heap-limit 64M` at `on` | `#on` with the counts above in each `on` run, `#off 0 0 0 0.0` at `off`; the region's own cost 12.9 to 15.5 ms of a 22.8 to 27.5 ms load (data, not a measurement) |
| The verifying binary (`barrier-verify`, `heap-verify`, `frozen-verify`) under `MANYTALK_GC_STRESS=10000`, `--gc-frozen-code on`: 63 workers; 63 workers under `--gc-compact always` | 1 954 passed, 0 failed, 130 skipped each (140 and 143 s); barrier-verify 2 180 and 2 168 intervals, no store bypassing the site; the region checked after 2 167 and 2 161 collections, no store into it, every outward slot listed |
| The same, the reference executor | first run: the process aborted (Git Bash's exit 127, the abort's status) at barrier-verify's report "the interval after collection 1588 overflowed and is not verified: worker 0's log lost 167 743 records past its 1 048 576", in `McpEndpointTest`, the verifiers silent before it (Findings); run again: 1 954 passed, 0 failed, 130 skipped (145 s), 2 349 intervals, the largest log 940 917 records, the region checked after 2 336 collections |
| The leg at `off`: 63 workers under `--gc-compact always`; and the reference executor at `off` | 63 workers: 1 953 passed, 1 failed (`McpEndpointTest>>testABrowserTabsCancelReachesTheWorkspacesSession`, "schedule #mcpTabCancelHeld incomplete", without the region; Findings), 130 skipped, barrier-verify 2 169 intervals clean, the region verifier "nothing checked"; run again 1 954 passed, 0 failed, and `McpEndpointTest` alone three times 91 of 91 each; the reference executor at `off` 1 954 passed, the largest log 1 014 334 records |
| WS-FC3's re-forms under the verifying binary (`MANYTALK_FROZEN_REFORM=5`, GC stress, `on`): the reference executor, 63 workers, 63 workers under `--gc-compact always` | 1 954 passed, 0 failed, 130 skipped each (157, 169 and 168 s); verifiers clean (the reference leg: 2 321 intervals, the region checked after 2 314 collections, 12 505 region Symbols at the last check, the folded tests' code among them) |
| The fixpoint with re-forms (`verify corpus <image> --fixpoint --gc-frozen-code on`, `MANYTALK_FROZEN_REFORM=5`), the oracle build with `frozen-knobs` | 8 972 methods, 10 115 blocks, 0 differences (129 s); under the verifying binary the load's interval overflowed barrier-verify's log at once (the fixpoint is no check of that binary's) |
| C.4's determinism at the machine's count (`tools/gc_checks.py determinism`, the gate's interleaving rows, seeds 1..300, the oracle build with `gc-log` and `frozen-knobs`, `--threads 63`): under the rule at `on` and at `off`, under `--gc-compact always` at `on`, and at `on` with a re-form every fifth collection (`MANYTALK_FROZEN_REFORM=5`) | passed each: 300 ran, repeated at one copy thread, alike at 63 threads and under the count-up (and to the copy under `always`); 13 973 collections and 18 900 checkpoint traces at one thread each time; the re-form leg's records 10 800 re-forms of 55 892; at `on` the copies at 63 threads took 29 to 34 threads (the heap's live words smaller by the region's), at `off` 61 to 63 |
| The image suite once more at the default (the switch: nothing stated), the reference executor, then the parallel one | 1 954 passed, 0 failed, 130 skipped each (91 and 98 s, 63 workers) |

*On the release machine* (the switch's checks with the default on, nothing stated):

| Check | Result |
|---|---|
| The image suite, reference executor and parallel (15 workers) | 2 084 tests, 1 954 passed, 0 failed, 130 skipped each |
| The fixpoint (`verify corpus <image> --fixpoint`) | 8 972 methods, 10 115 blocks, 0 differences |
| C.4's determinism (`tools/gc_checks.py determinism`, the gate's interleaving rows, seeds 1..300, `MANYTALK_GC_STRESS=1000`, 15 threads, the oracle build) | passed: 300 ran, repeated at one copy thread, alike at 15 threads and under the count-up; 13 973 collections and 18 900 checkpoint traces at one thread each time |
| The release gate's dry run (`scripts/release-gate.sh --dry-run`) | exit 0: 64 steps listed over 1 000 seeds, nothing run; every aligned comparison and determinism part at `on` and at `off` as WS-FC4 wrote them |
| `mt-heap`'s and `mt-platform`'s tests; `manytalk`'s binary tests, `--test frozen`, `--test heap_limit` | pass (220 unit tests, every integration binary; 133; 8; 11) |
| Lints and documents | clippy `-D warnings`: macOS over `mt-heap`, `manytalk` and `mt-interp` at the default and the region's builds (`frozen-knobs`, `frozen-verify`, `frozen-census` with `frozen-verify`, the verifying binary's three, `gc-log` with `frozen-verify`, `placement`); both Windows targets over the workspace at the default and `--all-features` and over the region's builds on the reservation arm; rustdoc `-D warnings` on macOS and Windows; `tools/docs_check.py`, `tools/cli_doc_check.py` (70 options, 40 variables, 0 missing, 0 stale), the tools' tests (588, 3 skipped) |

**Findings.**

- *A Windows test read every space as a semispace*: ADR-027 B.2's test
  `the_switch_makes_both_semispaces_zeroed_allocations` iterated `SharedHeap`'s spaces, twice,
  which hold the region's and the fourth since the region compiles there; it reads the two
  semispaces now. No other code iterates them on the arm
  (the count-up's huge-page advice over its scratch heap's four spaces gives nothing there).
- *barrier-verify's log at its cap under the reference executor* (the verifying binary's
  reference leg, GC stress 10 000): the largest interval's records read 940 917, 943 245 (the
  release machine) and 1 014 334 (`off`) of the per-worker log's 1 048 576, so the cap is within 3
  to 10 % on this tree's suite; on the administrator's Windows machine one interval at `on`, after
  collection 1588 in `McpEndpointTest`, held 1 216 319, and the binary's abort form ended the run
  at barrier-verify's own report — an overflowed interval is a failure there —, Git Bash reading
  the abort's status as 127. The same binary at `on` again passed. The interval's stores follow a
  test's progress against the clock (the MCP tests poll), which differ from run to run and from
  machine to machine; the region adds no store and is outside barrier-verify's snapshot. A
  verifier's capacity, not the region's, handed on: the release gate's step 7 and check.sh's quiet
  tail run that leg (`--workers 15` and the reference executor) and may meet it.
- *A schedule test at `off`*: `McpEndpointTest>>testABrowserTabsCancelReachesTheWorkspacesSession`
  failed once under the verifying binary at 63 workers, `--gc-compact always` and `off` ("schedule
  #mcpTabCancelHeld incomplete": a schedule the test expects to run whole under GC stress); every
  other run of it passed — the whole leg again, and the class alone three times under the same
  settings —: a schedule's race under GC stress, without the region.
- *The suite's web test listens on a fixed port*: two reference-executor suites side by side on
  one machine collide on 8799 (above); a test's port, not the region's.
- *The region's size on this tree's image* is 15.55 MiB, where H.5 and WS-FC1 read 13.15 to 13.18
  MiB on the images of their day (about 1 000 methods fewer): the documents give "about 16 MiB".
- *The commit charge with the region* is WS-P12.2's reading (H.3), under the default ceiling and
  `--zeroed-semispaces`; this slice read the record and the arm's unit test, not the process's
  private bytes.

**The review and its fixes** (an independent review of 3edb561e; the integrator's message of
2026-11-25, evening: merge as is, with small fixes after it, no change to the shipped code —
WS-P12.2 reads the Windows binaries of 3edb561e —, the release machine alone, the Windows machine
in quiet holds).

- *m1, barrier-verify's log near its cap* (the Findings' item): `barrier_verify::LOG_RECORDS` is
  2²² now, in the test build alone. Its cost: 32 MiB a log, allocated zeroed at a worker's attach
  and the heap's own at its creation; on macOS and Linux the pages are backed as records touch
  them — the verifying binary's reference leg peaked at 764 MB resident against 739 MB at 2²⁰ on
  the release machine —, on Windows the process heap commits each log whole, about 2 GiB at 63
  workers where 2²⁰ committed 512 MiB, beside the machine's 255 GB. The leg at `on` (reference
  executor, `MANYTALK_GC_STRESS=10000`) passed with it: 1 954 passed, 0 failed, 130 skipped, 2 376
  intervals, no store bypassing the site, the largest log 944 947 of 4 194 304 records (22.5 %;
  944 039 of 2²⁰ on the old binary in the same session); B.8's seven unit tests pass, the
  overflowed interval's at 2²² + 1 records.
- *n1, the fold's commit after the copy's cap* (departure 3): **a known limit**, not changed —
  inside a re-form's stop on Windows' reservation arm the commit charge may pass the ceiling by the
  words the fold adds, the rule step at the stop's end holding it within again; `docs/use/cli.md`
  says so beside the region's commit, and 0.6.0's CHANGELOG states it (the integrator's).
- *n2, the refused commit's path is untested*: a fold whose commit the system refuses folds
  nothing (departure 2), but no test refuses the region's commit — the commit-limit hook of the
  arm's tests (`limit_commits_here`) names a semispace's base, and the region's reservation is not
  made through `Space::try_new` —; stated, not built tonight.
- *n3, the measuring build `zeroed-semispaces` on Windows*: there `Space::region` takes the
  mapping arm, whose fallback is the zeroed allocation, so the region's whole reservation, at
  least 64 MiB, is committed at once; `docs/use/cli.md`'s feature table and `docs/maintain/development.md`'s row
  of the measuring binaries say so.
- *n4*: ADR-032's amendment of this date states A.1's exemption of `placement` on the arm and D.4's
  scratch heap at four strides on Windows, its stale sentence corrected.
- *n5, a compile-time guard dropped*: `Space::load`, `store`, `index` and `shape_at` were the
  tests' alone on the reservation arm, so that no operation could read a semispace through the
  committed prefix (ADR-027 B.1 (ii)); since departure 1 they compile there in every build, and
  only review keeps the mutator's operations on a view's borrow.
- *For 0.6.0's CHANGELOG*: the region on this tree's kernel image is 2 038 557 words (15.55 MiB),
  193 328 objects and 22 384 outward slots, the same on both machines, in a reservation of 64 MiB.


## Implementation notes of slice WS-P12.2 (ADR-033 H.3, H.5, H.9; D136, D138; 2026-11-25 and 26)

H.3's WS-P12.2 row, the readings of stage C on the administrator's two x86-64 machines (D136,
question 5), in the order of priority the slice's brief gave them: D.5's counted samples at the
machine's default workers and under the reference executor at both settings; on Windows the commit
charge with the region (D124 to D126); the re-form's rows with and without new code (H.9); rung 10's
budgets at the machine's count (WS-FC5's question; D138 (1)); G.3's guard rows at two layouts. The
administrator, 2026-11-25 21:22: "Windows and Linux are now available for you exclusively until
Thursday 6 am." RESULTS.md's section "The frozen code region on x86-64" holds every row; these notes
state what was read and what it says, D.5's form, no pass mark (D100).

**A departure from H.4's order.** H.4 has WS-P12.1 (the release machine's readings of the candidate)
before this slice. The release machine stayed busy that night with other slices' builds, and the
x86-64 machines were the slice's only until 06:00, so WS-P12.2 read first and WS-P12.1 follows on
the release machine. Where these notes compare with the release machine they compare with WS-Z5r's
and WS-FC5's readings, not with WS-P12.1's, which do not exist yet.

**What ran.** Binaries from `git archive`s on each machine, L0, SHA-256 in RESULTS.md: on the Linux
machine main 36b353d3 (the region in the shipped build, its default `off` there), on the Windows
machine WS-FC2's branch at 3edb561e (Windows' arm b00ba24a, then WS-FC4's default switched on); the
shipped binary, `gc-log` and `gc-log,frozen-knobs`, one image (a84d89c2…, the same on both
machines), the bench `gc_costs` of this slice's commit c9c5015a, whose one change is measuring code:
a condition key of grids G10 and G11 takes `:on` or `:off`, run under `--gc-frozen-code`, so that
every row compares the two settings of one binary and names its setting whatever the default. The
two trees differ outside `cfg(windows)` code in the default and in WS-FC2's shared lines (the region
compiled on every target, `Space::view`, the region's committed words in the commit checks, zero off
the arm), which WS-FC2's notes state change nothing off the arm. 0.5.0 was built on both machines
and no row uses it: no row read here compares with a release. The holds ran under WS-P10.2's driver
and D55's 1 %: the work directory's lock, 60 s of quiet readings, a floor of ten, a settle guard and
a reading after each run, at most 60 minutes, a run read at 1 % or more marked and repeated once
(none was), and on the Windows machine a lock file on the release machine, kept while each hold ran,
that held the other slices off it.

*The holds.* The Linux machine: k10 (rung 10) 21:40 to 22:01, k11 (rung 11 but F, its five timed
rounds) 22:02 to 22:58, k11log (k11's `gc-log` runs) 22:59 to 23:30, k11f (F) 23:31 to 23:54, reform
23:55 to 00:15, countup 00:16 to 00:24, then G.3's guard rows (guards1 to guards3) and the `serve`
soak (guards1 00:36 to 01:07, guards2 01:08 to 01:53, guards3 01:54 to 02:44, soak 02:46 to 03:06);
every floor's median 0.00 %, every reading below 0.2 %. The Windows machine, the slice's for quiet
holds from 23:20 to 01:45 (the integrator's word; the release gate follows): arm 23:21 to 23:24, k10
23:27 to 23:38, k11s (S) 23:39 to 00:05, k11t (T1 to T5, F1) 00:08 to 00:25, k11f 00:27 to 00:50,
reform 00:53 to 01:11, k10e (rung 10 at 16 threads) 01:14 to 01:18, countup 01:20 to 01:28; floors
0.30 to 0.37 %, readings 0.24 to 0.69 %. No hold was voided.

**D.5's counted samples at both settings.**

- *Rung 11 gains on both machines as on the release machine.* Every program copies 4.6 to 19.4 % of
  `off`'s MiB at both executors (S 347.9 against 3 773.8 MiB under the reference executor on the
  Linux machine, 348.4 against 3 729.6 on the Windows machine); the share falls beyond its runs'
  range in every cell but F at 127 workers (0.30 against 0.34 %, the ranges overlapping); the pause
  number falls in every cell but one a machine: **F at 127 workers on the Linux machine, 13.40 ms
  against 11.02, and F under the reference executor on the Windows machine, 6.06 against 5.69**,
  worse numbers within D92. S collects a little more often under the reference executor (236 against
  222 on the Linux machine, 236 against 220 on the Windows machine), the semispace's own pauses
  giving B* smaller budgets, as on the release machine.
- *Rung 10 under the reference executor* copies less at 128 MiB (two loop collections against three)
  and 1 GiB (none against one) on both machines, the same at 512 MiB. H.5's touch-ahead cell (1 GiB,
  WS-K41's): the Linux machine's peak resident set reads 4 459 MiB at `on` against 4 476 and the
  Windows machine's working set 4 455 to 4 468 against 4 471 to 4 477, so WS-FC6's fix holds on
  x86-64; the request after the loop pays no first touch beyond what the settings differ by at equal
  threads (2 to 6 ms). **But the Windows commit charge reads 6 772 to 6 784 MiB at `on` against
  4 600 to 4 608** (at 512 MiB 4 575 to 4 582 against 3 647 to 3 656; at 1 GiB and 16 copy threads
  5 386 to 6 529 against 4 563 to 5 042): 0.9 to 2.1 GiB committed that no page touches. It stays
  within the default ceiling, which bounds the commit charge (D124); its source was not looked into
  (D75). WS-W3 found it: the copy's commit ahead at the largest copy, which the heap rule puts
  later at `on`, not the region (the section "WS-W3's look at the Windows commit charge" below).
- *Rung 10 at the machine's workers* follows the copy threads the count-up draws, at both settings
  (the Linux machine: 8, 16 or 32 from run to run; the Windows machine: 8 in most runs). In 2 of 15
  timed `par:on` runs on the Linux machine the count-up ended without a break-even and copied on one
  thread (pause numbers 151.40 and 676.91 ms); hold countup read that end in 2 of 30 starts at `off`
  and none at `on`, so it is the machine's, not the region's. At equal threads the Linux machine's
  `on` copies 1.4 to 2.8 % less at 512 MiB and 1 GiB with a lower pause number and share.
- **One D92 crossing, on the Linux machine at 512 MiB**: the churn's longest pause passes 50 ms at
  `on` where `off` stays below, 51.23 against 49.18 ms under the reference executor (both at 8
  copy threads) and 53.15 against 47.17 ms at 127 workers (`on` at 8 threads, `off` at 16 and
  32), set by `on`'s runs at 8 copy threads; at 16 threads both stay below, `on` lower (39.61
  against 47.67 ms). The 128 MiB cell at 127 workers, 151.40 against 20.74 ms, is not counted
  beside it: one count-up `noBreakEven` run on one copy thread sets it, which RESULTS.md sets
  aside (above).

**Rung 10's budgets at the machine's count (WS-FC5's question; D138 (1)).**

On the Linux machine at 127 workers, **no loop collection more at `on`**: three at 512 MiB and two
at 1 GiB in 9 of 10 `gc-log` runs at each setting, every run alike at 16 threads. On the Windows
machine at 63 workers, at the count-up's choice (8 threads) both make three at 512 MiB, and 1 GiB
sits at the floor's edge at both settings (one or two from run to run, `on`'s `gc-log` runs drawing
two in two of three); **at 16 copy threads `on` makes one or two loop collections more at 512 MiB**
(three or four against one or two, 2 165.6 against 1 113.9 MiB copied), each pause shorter (the
timed runs' longest 35 to 42 ms against 65 to 77) and the share higher (1.57 % against 1.19): D138
(1)'s known limit at x86-64's count, at 512 MiB and equal threads, with the setup's request leaving
`off` a threshold of 232 to 237 M words against `on`'s 144 to 152. At 1 GiB at 16 threads both make
one.

**The re-form's rows (H.9).**

Rung 10's retained heaps with no new code (the request a `collectCodeGarbage`): each re-form
reclaims 4 words and folds none, and the collections after it copy what those before it copied. On
the Linux machine it takes 32, 72 and 104 ms under the reference executor at 128 MiB, 512 MiB and
1 GiB and 49, 110 and 179 at 127 workers, **at or above G.7's upper bound**, the requested
compaction at `off` (20, 60 and 106; 25, 84 and 168); on the Windows machine 25, 61 and 108 and 29,
67 and 130, at or below it (26, 80 and 156; 27, 98 and 132). The mark and the copy take most of it,
each about the semispace's copy alone. With new code (G.6's workloads, a re-form after each pass) it
folds 26 549 and 102 103 words and reclaims as many, the region staying at its load's 2 038 553
words, in 8 to 23 ms; with one re-form after five or three passes the requested collections after it
copy 1.93 MiB against 2.13 (−9 %) and 2.43 against 3.21 (−24 %) on both machines, against WS-FC3's
−21 % and −49 % on the release machine.

**The commit charge with the region on Windows (D124 to D126).**

The region's 2 038 557 words (15.55 MiB) add about 19.5 MiB to the peak commit charge under the
default ceiling where the heap is the image's, and 34 MiB on rung 10's 128 MiB retained heap (the
heap rule's floor counts the region, so the semispace grows more); under `--zeroed-semispaces` the
commit is the ceiling's 2 GiB from the start and the region adds the same 19.5 MiB above it, as H.5
and WS-FC2's `docs/use/cli.md` state. On rung 11 the peak commit is 12 to 31 MiB higher at `on`. The
overshoot on rung 10 under the reference executor is above.

**G.3's guard rows at two layouts.**

On the Linux machine (`lever-frozen` at L0 and L1, three rounds): 2 of 45 rows above 1 + σ — the
interpreter's garbage loop's pauses under the reference executor, 1.5 times `off`'s (four
collections against one; the loop's time per allocation 0.73 and 0.71 of `off`'s), the row WS-Z5r
read above on the release machine, and the `Plain` loop on one worker, 1.014 and 1.038 against σ
0.037, a layout difference at the range's edge (D75) —; every other row's ρ₀ and ρ₁ between 0.708
and 1.042 within 1 + σ, the suites 0.973 to 0.992. Not read on the Windows machine.

**What was not read**, by the brief's order of priority:

- On the Windows machine: G.3's guard rows (priority 5) and the `serve` soak, past its time (the
  release gate follows from 01:45).
- On both: no row against 0.5.0 (none of the brief's rows compares with a release); rung 11's S with
  a request inside its loop (H.9 leaves it to WS-P12.1's `g11` grid); WS-FC3's checks on the Windows
  machine (H.3's row, where WS-FC3 merged after WS-FC2's run), not in this slice's brief.

**Departures.**

1. *The order*: this slice read before WS-P12.1 (above).
2. *Rung 11 in more holds than one*: S's 85 to 118 s a run on x86-64 put the four conditions' five
   timed rounds alone at 55 minutes; on the Linux machine hold k11 was stopped by its driver's exact
   pid after them and its `gc-log` runs read in a hold of their own; on the Windows machine S, T1 to
   T5 with F1, and F ran as three holds, with fewer runs (S two timed and two `gc-log`, T three and
   two, F three and two).
3. *A count-up look* (hold countup), not in the brief: 30 starts a setting and executor, after two
   `par:on` runs of rung 10 copied on one thread (`noBreakEven`), to tell whether that end is the
   region's.
4. *One layout* but for the guard rows (D75); the base 0.5.0 built and not used.
5. *Rung 10's equal-thread rows* at 16 copy threads (`par-16`), the count-up's most frequent choice
   on the Linux machine, beside the count-up's cells, so that WS-FC5's question reads at equal
   threads on both machines; on the Windows machine a hold of their own (k10e).
6. *Footprints* are the Linux machine's peak resident set (GNU time) and the Windows machine's peak
   commit charge, its peak working set beside (WS-P10.2's reader), as WS-P10.2 read them.

## WS-W3's look at the Windows commit charge (2026-12-01)

A bounded look (D75, in D131's form) at WS-P12.2's open item above: on the administrator's Windows
machine rung 10's peak commit charge reads 0.9 to 2.1 GiB higher at `on` than at `off` while the
peak working set is equal. Counted, not timed, on the release build of main 9f42adc8, 00:13 to
00:19: the bench `gc_costs`'s G10 cell at 1 GiB under the reference executor at both settings (one
timed and one `gc-log` run each, the footprint read by WS-P10.2's reader), and a measuring patch,
never committed, that traced every reservation's reserve, commit and decommit, which space each
belongs to, and the copy's commit ahead. Data, not a measurement; the work directory there was
removed after it.

**The reproduction.** Peak commit 6 777 MiB at `on` against 4 613, peak working set 4 463 against
4 481 MiB: WS-P12.2's readings. The collections are WS-P12.2's `gc-log` runs' too: at `on` the
setup's request copies 141.8 M words, the churn makes no collection, and the request after the loop
copies 141.8 M words out of a from-space of 438.6 M carved words; at `off` the loop collects once,
at 288.5 M words, and the request after it finds 297.4 M.

**The cause: the copy's commit ahead, not the region.**

- *The region* commits 16.3 MiB of its 65.2 MiB reservation, counted once. No space is committed
  at a size that counts the region's words twice, and the touch-ahead (WS-FC6) touches every page
  it commits.
- *A copy commits its to-space ahead* up to `copy_bound` — the from-space's carved words and a
  chunk's tail for each thread and label — before anything moves (ADR-024 B.6; ADR-034 C.6, "at a
  copy's commit ahead, where the peak is reached"), here through `copy_fits`' commit test under
  `auto` (ADR-034 B.2). The copy fills the live words alone. So the peak charge is about twice the
  from-space's carved words at the largest copy, whatever survives it.
- *Where the largest copy falls is the heap rule's.* At `on` the region takes the image's code out
  of the first copies (2.34 M live words against 4.47 M), which moves the rule's build schedule,
  about six times the live words a collection: a full collection lands at 88.2 M words, and the
  setup's request keeps its budget of 452 M words (E.4: a request changes B through the floor
  alone; D138 (1)). The churn's 296.5 M words then fit below the threshold, and the request after
  the loop copies the whole 3 347 MiB from-space: its to-space is committed from 1 086 to
  3 347 MiB, **2 260 MiB committed ahead and never touched** (the trace's peak 6 714 MiB: the
  semispaces 3 351 and 3 347 MiB, the region 16). At `off` the request leaves twice the live
  words, the loop collects at 288.5 M, and the churn after it carves into that copy's commit ahead
  (1 095 MiB), so the commit at the peak is touched (4 554 MiB: 2 284 and 2 270). The process's
  commit outside the reservations is 63 and 59 MiB (the class table and the collector's tables).
- *WS-P12.2's other cells read the same*: at 512 MiB twice the 59.6 M words between the two
  settings' from-spaces at the request after the loop is 910 MiB, against the 925 read; at 16 copy
  threads the loop's one collection falls at the threshold the setup's request left, 358 to 415 M
  words at `on` against 288 to 333 M.

**The options.**

- (a) *Record it* (this section, WS-P12.2's notes, RESULTS.md, the roadmap, `docs/use/cli.md`): no
  code, no risk. The charge stays within the ceiling (D124; D125's cap of the commit ahead).
- (b) *Give back the to-space above the copy's top after the copy*: small, but it lowers the charge
  between collections, not the peak, which falls inside the copy, and the mutator's carves commit
  those pages again.
- (c) *Commit ahead only an estimate* — the last collection's live words and a margin —, the copy's
  carves committing past it on demand (`Space::carve_for_copy`): a few lines in
  `fit_copy_commit`. A probe that capped the commit ahead at the live words and 64 MiB read the
  same collections, a peak commit of 4 572 MiB at `on` against 4 540 at `off`, the working set
  unchanged. But a commit refused past the estimate then ends the process inside the copy, where
  today the refusal comes before anything moves and under `auto` turns the collection into a
  compaction (ADR-034 B.2; ADR-024 B.6).
- (d) *(c) with a headroom test*: the full commit ahead kept wherever the system's available commit
  (`GlobalMemoryStatusEx`) does not hold the whole bound; a new foreign call (ADR-007), its answer
  advisory against other processes' commits; M.

(c) and (d) change what a refused commit does in the middle of a copy (B.2), so they are the
administrator's to decide. The slice recommended (a), which the integrator took (2026-12-01), the
administrator approving afterwards.

## Implementation notes of slice WS-FC2b (after the release gate; ADR-033 G.2, H.3; 2026-11-26)

On branch `ws-fc2b` from main e4f05b34, on the release machine alone (the administrator's
Windows machine in WS-P12.2's holds): three findings of 0.6.0's release gate on Windows, none of
them machine-specific.

- *Step 1d's fixed-heap determinism.* `gc-determinism-fixed` and `-fixed-off` failed with 1 201
  problems each: every run of the 300 seeds ended at its load with exit 2, "the fixed heap of
  16777216 bytes is below what the image needs" — the kernel image's heap is 2 228 224 words
  (17 MiB) where 0.5.0's was 1 835 008 (14 MiB). A larger constant does not keep the comparison's
  meaning: under a fixed heap the runs collect only where their allocation passes the room above
  the image, and the interleaving rows allocate less than about 6 MiB a seed — read on seeds
  1..10, 20M forces 2 collections a seed at both settings, 21M and 22M one, 24M and 32M none,
  which `tools/gc_checks.py` refuses as an empty comparison (the gates at 16M of slices WS-H6.2,
  WS-K22 and WS-RC1: 600 collections over 300 seeds, 2 a seed; WS-FC4's at `on`, 900). So
  `scripts/release-gate.sh` sizes the fixed heap from the image when step 1d runs
  (`gc_fixed_heap`): its bytes rounded up to a MiB and 3 MiB above — 20M for 0.6.0's kernel image
  of 17 509 344 bytes on the merged tree (17 514 224 on this branch's) —, so that the heap lies 3
  to 4 MiB above the image's bytes and every run collects once or twice a seed as the corpus
  grows (twice at 20M on 0.6.0's image, read again on the merged tree over seeds 1..20 at both
  settings: 40 collections each; not "two a seed" whatever the image, as this note first said,
  the review's n3). Where the image cannot be read the size falls back, silently, to a 17 MiB
  image's, 20M, which a dry run, building nothing, always lists. `docs/maintain/conformance.md`,
  `docs/maintain/development.md`, the script's comments and `tools/tests/test_release_gate.py` say so.
  *0.8.1's gate* (the release gate on its candidate, 2026-12-09): at 0.8.1's kernel image of
  19 098 512 bytes the rounding put the heap at 22M, 3.79 MiB above, and no collection fell in any
  seed of the four fixed-heap legs; at 21M one a seed. `gc_fixed_heap` now counts in KiB, the
  image's bytes and 3 MiB above (21722K for that image, one collection a seed over seeds 1, 7 and
  150; the fallback 20480K), so that the room above the image no longer swings with the rounding.
- *The refusal's figure at `on`* (shipped code, the message alone): with the region formed, the
  load's bound counts the region's words once, but the figure named the semispace's words alone —
  "below what the image needs: 1048576 bytes" for a fixed heap of 16 MiB. `image::below` adds the
  region's words once beside the semispace's (`--heap-fixed 16M`: 17 686 520 bytes at `on`,
  17 463 416 at `off`, the region's chunk tails the difference); which sizes are refused is
  unchanged. `tests/heap_limit.rs`' test
  `a_fixed_heap_below_the_image_names_what_it_needs_at_both_settings` reads both settings' figures
  above the fixed heap and within a MiB of each other.
- *Step 1d's `gc-aligned-suite` on Windows at 127 copy threads*, parted from collection 1159: the
  class `Mcp-Server.McpHttpTest`, whose allocations depend on wall time (a look's finding: its
  `testALegacyCancelEndsItsExchangeWithoutAWord` polls `serveSlice` with a 10 ms sleep, proved;
  `testALegacySessionAnswersTheEndpointsElicitationByAPost` placed by the collection counts, not
  proved), is left out of the aligned comparison as `McpEndpointTest` is (`gc_aligned_excluded`,
  `docs/maintain/conformance.md`, `tools/tests/test_gc_checks.py`' count of the exclusions).

**The checks** (the release machine, untimed).

| Check | Result |
|---|---|
| Step 1d's four fixed-heap determinism legs as the gate runs them (`tools/gc_checks.py determinism`, the interleaving rows, seeds 1..300, `--threads 15`, the oracle build, `--heap-fixed 20M`): `--gc-frozen-code on` and `off`, copying and under `--gc-compact always` | passed each: 300 ran, repeated at one copy thread, alike at 15 threads and under the count-up (and to the copy under `always`); 600 collections and 18 900 checkpoint traces at one thread each time, 2 a seed, as the gates at 16M read (173 to 212 s a leg) |
| The aligned comparison of the suite (`tools/gc_checks.py aligned --program suite`, the gate's exclusions with `McpHttpTest`), counts 1, 4, 8, 15, at `on` and `off` | passed both: the oracle repeats all 1 176 collections, every count equal to it over all 1 176; 1 688 passed, 0 failed, 130 skipped in each run |
| `tests/heap_limit.rs` | 12 passed, the new test among them (at `on` it read 1 048 576 before the fix) |
| `mt-heap`'s unit tests; clippy `-D warnings` for `mt-heap` and `manytalk` on macOS and both Windows targets; the tools' tests (`test_release_gate.py` reads the dry run's 20M, `test_gc_checks.py` the eight exclusions); `bash -n` and the gate's dry run; `tools/docs_check.py`, `tools/cli_doc_check.py` | pass |

## Implementation notes of slice WS-FCH (ADR-033 H.3; D136, D148; 2026-11-25 and 26)

The release that carries stage C, ManyTalk 0.6.0, a minor version, with main's MCP commands as a
preview (D136, question 4). The administrator, 2026-11-25 21:22: "please pack everything then
ready into 0.6.0" (D148): stage C with Windows' arm and the default on (WS-FC2), the slices of
batch L, WS-MC4 and WS-MV9 reviewed by the cut, the x86 readings taken (WS-P12.2, read before
WS-P12.1 since the window ended first); the branch TESSERA not in it.

**The cut** (branch `ws-fch` from main 36b353d3, then batch L merged, pushed as main e4f05b34 once
`scripts/check.sh` passed on it, 00:14 to 00:58):

- *The version 0.6.0* wherever 0.5.0's cut set it: the workspace version and the lock file's 18
  members; `StagedConformance`'s record and its tests, the statement of ManyTalk 0.6
  (`docs/maintain/conformance.md`, `tools/spec_matrix.py`'s heading, the README's and getting-started's
  anchors); the tests that pin the version line and the archive names; the release gate's step 8
  and its test; `docs/use/cli.md`'s help line; and, new since 0.5.0, the plugin's manifests at the
  workspace's version (`tools/plugin_check.py`'s rule) with the evals' mocks. The image format,
  the bytecode and the runtime layout stay 0.5.0's (1, 2 and 10; H.8's ADR-005 line).
- *`CHANGELOG.md`'s `[0.6.0]`*, in `[0.5.0]`'s structure with a Security section, under an empty
  `[Unreleased]`, its date the placeholder `2026-11-XX` until the tag: stage C's story (the region
  on by default, the re-form, Windows' arm, the checks as gates), the MCP commands as a preview,
  the browser beside several writers, H.5's known effects and the preview's limits (D143's
  mistake guard, D149's residue), 0.5.0's limits re-read (the slide's chain bounded by D132, the
  scripted checkpoint's bypass fixed by WS-K28); the fixes of code 0.5.0 never shipped left out.
- *The documents*: README (a status row for stage C, the paragraph under the table, What is
  different, the quickstart's sentence, the archives; the 0.4 row's archive names, which 0.5.0's
  cut had renamed, put back), SECURITY (0.6.x alone, D45), CONTRIBUTING (the eighth release), the
  roadmap (0.6.0 current, row 1 released), getting-started (a paragraph on the region in section
  13), architecture, the engine plan, the guide (a preview); `docs/maintain/decisions.md` D146 to D149.

**The release gate on e4f05b34 on the administrator's Windows machine** (`scripts/release-gate.sh
--seeds 1000` without `--with-benches`, step 5 being data there; from the clone kept since
WS-P10.2, the candidate fetched from an incremental bundle sent by scp, never the share's mount,
the gate started detached through WMI under a limit that ended it before the window's 05:45;
2026-11-26 01:30:23 to 04:29:42, 2 h 59 min, exit 1, at 63 workers and 47 test threads, rustc
1.99.1 (58cf8f9c3 2026-10-13); the machine was ours alone, but the gate's own phases ran side by
side, so its times are data, not measurements):

- *Passed*: step 0 (five builds, 41 s each side by side; the image), the fixpoint (2), the
  statement in its six legs and the matrix (3), the browser legs (4, 192 s), the version (8), the
  archive (9); and 39 of step 1d's 47 parts — the heap's tests at 1, 4, 8, 63 and 127 copy
  threads (276 passed), the suite under both executors at each count (2 139 tests, 2 009 passed,
  130 skipped), GC stress copying and compacting, every comparison of the fixpoint with the
  oracle (3 974 collections, the oracle repeating itself), every determinism run under the heap
  rule, copying and compacting and under both Level 0 forms, the four runs of the verifying binary
  (the region verifier after every collection under `MANYTALK_GC_STRESS=10000`) and the
  oversubscription soak (1 053 tests over seeds 1..100, 1 524 s). The stage-7 and stage-8
  differential checks over the 400 workload runs found no disagreement.
- *Failed, each with its cause, none fixed on the candidate*:
  - step 5: no baseline of 0.6.0 (`baseline_check`: 233 files changed since 0.5.0's d8f129a0);
    known, WS-P12.1 measures it on the tag's tree;
  - step 6: the quickstart's `manytalk test` lines passed their 60 s limit (the suite of 2 139
    tests, 45 and 47 s for 1 904 in 0.5.0's gate); slice WS-K44b made the override table's tests
    cheaper and gave the two lines 300 s;
  - step 1d's four aligned comparisons of the suite (copying, at `off`, compacting, compacting at
    `off`): one count parted from the oracle at collection 1159 of 1180 by tens of words (127 copy
    threads copying, 63 compacting), the oracle repeating itself — `Mcp-Server.McpHttpTest`'s
    allocations follow wall time; WS-FC2b leaves the class out, as `McpEndpointTest` is;
  - step 1d's four fixed-heap determinism legs: every run refused at its load, the kernel image of
    17 MiB above `--heap-fixed 16M`; WS-FC2b sizes the fixed heap from the image (20M);
  - steps 1, 1b and 1c, and their judges: each soak's one error,
    `Kernel-Tests.SystemChangeNotifierTest>>testRecordsNameTheirPackageAndTheirWriter`, its budget
    of 1 000 s spent at seed 426, 441 and 511: `testOnlyARecordOfTheNotifiersOwnIsTaken` notified
    a forged `#packageDefined` under a fresh name every seed and `CodeRegistry` kept each name, so
    that the package lookup walked a list growing by one a seed (2c287938, which notifies the
    name's removal; the class's soak over 200 seeds 60.8 s before, 9.9 s after, on the release
    machine). Alone over five seeds on the idle machine the test took 1.39 s under either
    executor, too few seeds to show the growth;
  - step 7: `tools/plugin_check.py`'s scratch check, the evals' scratch files ordered
    case-insensitively by Windows; fixed on ws-fxd (d3c22e8e). Step 1d's summary file names had
    logged `printf: … invalid number` under the machine's locale, as in 0.5.0's gate (WS-K44b: the
    printf under `LC_ALL=C`).
- *The archive*: `manytalk-0.6.0-windows-x86_64.zip` of e4f05b34, 13 818 986 bytes, SHA-256
  `95e101a09cf24e01e3557f058c2627fe8acbf10baa0d7724ffc51d2cbcd4b0c2` (local, not published).

**The rerun on ws-fx 2da7fc54 on the Windows machine** (04:36:54 to 04:56:59, rc 0; e4f05b34 with
WS-K44b, WS-FC2b and WS-P12.2's documents; each step's command and limit as ws-fx's own `--dry-run`
printed them there): step 0, step 8, step 6 (the test lines 114.1 and 120.9 s of 300; 2 111 tests),
step 1d's four fixed-heap determinism legs at 20M (300 seeds each, alike at one thread, 63 threads
and the count-up, and to the copy where compacting), its three aligned comparisons of the suite (the
oracle repeating all 1 176 collections, every count equal to it) and step 9 with its smoke test all
passed; the archive 13 828 157 bytes, SHA-256
`f61972d1dffdc4f5a5db6bdfbccac5b000d7663c1a0565866ddef69f30fa6991`.

**ws-fxd d3c22e8e on the Windows machine** (05:00 to 05:03, in a worktree beside the kept clone):
`tools/plugin_check.py` with that tree's release binary, all ten checks passed (the scratch check
included), `tools/tests/test_plugin_check.py` (33 tests, one skipped), the notifier test's probe
(five seeds, 1.393 s under the reference executor, 1.396 s at 63 workers), step 8 and step 9 with
its smoke test passed; the archive 13 828 964 bytes, SHA-256
`6d7bc6293d98430d87783100792052cc40801e01f75e9261d67693ec00f42f18`. The stage soaks were not run
again on ws-fx or ws-fxd (over two hours there).

**The release gate on ws-fxd d3c22e8e on the release machine** (the tree proposed for the tag:
ws-fx with the review's document fixes, 2c287938 and d3c22e8e; `scripts/release-gate.sh --seeds
1000` without `--with-benches`, in a fresh worktree, `tmp/locks/QUIET-WANTED` held for its whole
run and no other slice on the machine; Spotlight's indexing, the administrator's, left running;
2026-11-26 05:04:34 to 07:31:50, 2 h 27 min, exit 1, at 15 workers and cargo's default test
threads, rustc 1.99.1 (58cf8f9c3 2026-10-13)):

- *Passed*: step 0; the stage-6 gate (runs 6 095 s; the soak's 1 053 tests over 1000 parallel
  seeds on 15 workers, 923 passed and 130 skipped; 300 of the 311 rows passing, none failing),
  the stage-7 gate (6 090 s; the differential check of 3 760 test outcomes, 65 traces and 400
  workload runs, none disagreeing with the oracle; the soak under `--level0`, 971 passed and 82
  skipped) and the stage-8 gate (6 188 s; 3 768 test outcomes, the trace check over 381 690
  events; the soak under `--level0=broad`, 1 006 passed and 47 skipped), side by side; all 47 of
  step 1d's parts at 1, 4, 8 and 15 copy threads, the fixed-heap legs at 20M and the four
  aligned comparisons of the suite without McpHttpTest among them; the fixpoint (9 107 methods,
  10 255 blocks, 0 differences); the statement in six legs and the matrix; the browser checks,
  16 of 16 legs; the quickstart on a fresh clone (227 s; the test lines 96.5 and 103.3 s of 300
  for 2 111 tests); `scripts/check.sh` (2 207 s, all gates); the version; the archive.
- *Failed*: step 5 alone, `baseline_check`'s "re-measure" (known: WS-P12.1 measures 0.6.0's
  baseline on this commit after the gate).
- *The archive*: `manytalk-0.6.0-macos-arm64.tar.gz` of d3c22e8e, 13 236 016 bytes, SHA-256
  `77846d6fbe0cb476d3d90e3131cbfdfb617e8df67d2577b3474e02f732156446`, its smoke test passed
  (`--version`, `run --eval '3 + 4'` beside the executable and from an unrelated directory,
  `verify`); with ws-fxd's Windows archive above, local, not published.

No log that left a machine held a session token. Left on the Windows machine: the kept clone,
clean at 2da7fc54, with the gate's output (1.9 GB) and the rerun's (563 MB); nothing running.
This record's status at the acceptance is the administrator's (H.3).

**At the acceptance** (2026-11-26): the administrator accepted 0.6.0 as gated, "Accept, publish
all (Recommended)" (D151), on the tree of the release candidate d3c22e8e with this slice's
records, WS-P12.1's baseline (D150) and the acceptance; the tag `v0.6.0` on that tree, both
archives above, built from d3c22e8e, published beside it. This record's status stays Proposed:
stage C is built and released, stages I and T are not built (D135); stage C's release-machine
readings (WS-P12.1's part (A)) follow the release.

## Implementation notes of slice WS-P12.1 (ADR-033 H.3, H.5, H.9; D136, D138; 2026-11-26)

H.3's WS-P12.1 row on the release machine: (B) 0.6.0's §34.4 baseline on its release candidate
d3c22e8e (branch `ws-fxd`: main e4f05b34, the cut of 0.6.0, with the fixes after the Windows gate),
the release gate's step 5 (WS-P11's form), and (A) stage C's readings of the candidate at both
settings of `--gc-frozen-code`, in the order of the slice's brief. Measuring and documents only;
no shipped code changed. RESULTS.md's sections "ManyTalk 0.6: the §34.4 baseline (release
candidate d3c22e8e)", "ManyTalk 0.6: restricted's and broad's idle rows on the release candidate
(d3c22e8e)" and "The frozen code region on the release machine (ADR-033 stage C, H.3; D136, D138;
WS-P12.1)" hold every row; these notes state what was read and what it says, D.5's form, no pass
mark (D100).

**A departure from H.4's order** (as WS-P12.2's notes state it): H.4 puts this slice before
WS-P12.2. The x86-64 machines were free only until 06:00 on 2026-11-26, so WS-P12.2 read first,
the night before, and this slice followed on the release machine after 0.6.0's Mac gate had ended
(07:31). Where WS-P12.2's notes compared with the release machine they compared with WS-Z5r's and
WS-FC5's readings; the comparisons with this slice's cells are below.

**The builds** (2026-11-26, 07:33 to 07:39, without the measuring lock; rustc and cargo 1.99.1,
0.5.0's): every binary a release build of a `git archive` of d3c22e8e in a tree of its own.
L0 `3d9e226b…` (6 579 664 bytes, code sections `bf7b83a2…`, `step::<Plain>` at page offset 6 580);
L1 `9ed19d06…`, `-C metadata=placement-1` moving `step::<Plain>` to 1 232, so L1 is the reseeded
build and `fn-32` is not needed; the fault-injection builds `cbf461e1…` and `f6dd30a9…`, the
measuring build `barrier-stats` `7f6c6048…`; every tree's image `ef53c881…`, 17 509 672 bytes
against 0.5.0's 14 164 576; e4b4bfb and its image byte for byte 0.5.0's (and 0.4.0's), the
toolchain 0.5.0's; the placements `-C metadata=placement-2` to `-4` for G1; and for (A) the
measuring builds `gc-log` `ce92e5c1…` and `gc-log,frozen-knobs` `771e3e32…` in L0's tree. Every
command of the plan passed a smoke before the first hold but (A)'s rung 11 forms, whose smoke ran
every program instead of two (the smoke form's own bug, fixed; the measured commands unchanged).

**(B): measured under load, by the administrator's decision D150** (2026-11-26 10:41: "Measure
now, note the load"). H1's quiet start waited from 09:45:52 to 10:44:30, 58.6 minutes, without
60 s of readings below 5 % in a row: the administrator's session (WindowServer, Little Snitch
Agent, Finder, Mail, Outlook), macOS's services (spotlightknowledged.updater, mediaanalysisd,
corespotlightd) and another session's `manytalk`, all left alone. D150 waived the quiet rule's
figure for (B) alone — total CPU below 5 % for 60 s before a hold; D55's 1 % holds on the x86-64
machines —: each hold took the measuring lock as soon as it was free, read its floor without
refusing, gave each command a settle guard of up to 60 s that never voids, ran each command once
(the benches repeating their own marked runs, as 0.5.0's commands do), and sampled the load every
10 s: the machine's CPU, the slice's own benches included, at the holds' medians 8.68 to 14.73 %,
and the other processes' (every process not descending from the slice's chain, by `ps`) at 2.17
to 8.64 % of the machine, 0.1 to 38.2 % — WindowServer, Safari and its WebKit processes and
Little Snitch Agent most often among the busiest. (A)'s holds keep the quiet rule.

*The holds* (WS-P11's six, its commands unchanged; the chain's quiet-wanted file from H1 to the
gate's rerun): H1 10:44–11:31 (46.2 min, floor 3.72 %), H2 11:31–12:03 (32.5, 3.18 %), H3
12:03–12:51 (47.5, 3.16 %), H4 12:51–13:44 (53.0, 10.14 %), H5 13:44–14:43 (59.1, 13.73 %), G1
14:43–15:19 (36.6, 12.75 %); 274.7 minutes of the lock, hold by hold 0.9 to 2.4 times WS-P11's at
quiet holds (the benches repeating their marked runs: the checks' doits repeated 92 of their 120
runs), every command exit 0, nothing deferred, so no remainder hold.

*The checks* (D39, D46), the recorded `measured` numbers cold at L0: **10.35×, 8.73×, 5.81×**
against 8×, 7× and 5×; at L1, the reshuffle, 10.08×, 8.67×, 5.73×; warm 10.60×, 8.65×, 5.95×.
0.5.0's candidate read 9.90×, 8.87× and 6.12× at quiet holds. D38's row read 4.90× to 5.81× at L0
over its five forms (the doits at 1 280 and 2 560 bytes 5.03× and 4.92×, the scaling bench's cold
row 5.01×, the gate's first rerun 4.90×), where 0.5.0's run read 5.89× to 6.12×: every reading
published (D75; the integrator's word: no retry series).

*Part 2* (Hold G1): G.5 (ii), `restricted`'s idle cost on the `Plain` loop, **+2.85 %**, the
median of five placements (+1.94 to +3.00 % per placement; L0 +1.94 %, L1 +3.00 %), against
0.5.0's +2.98 %; by D82 reported, not a condition of the release. `idle-broad` on the `Plain` loop,
`broad` against `restricted`, −0.85 to +0.59 % over three sizes and two layouts (0.5.0's −0.61 to
+0.28 %), within L.5 (ii)'s 2 %.

*Rows beyond 0.5.0's range*: of the 537 values put beside 0.5.0's, **267 lie beyond their range,
153 of them by 3 % or more** — 104 up and 49 down —, each named in the section's list and marked
as measured under load (D150), against the 94 and 14 that 0.4.0's two runs on the same binaries put
beyond each other's at quiet holds. Named beside them, none explained away (D75): C.1's `Plain`
loop 3.0 to 4.1 % below e4b4bfb against 0.5.0's 14.5 to 14.8 % (the candidate 1.12 to 1.14 of
0.5.0's time where e4b4bfb itself took 1.03 of its own; WS-Z5r read stage C's `Plain` path at
quiet holds within 0.9 % of its base's); the collector's rows over the booted image, the soak's
selection at 0.51 ms a collection against 1.58 and 0.56 % of the tests' time against 2.14 %, the
region in place; the stack band's rows 0.940 to 1.208 of 0.5.0's, far from the band's 1.90.

*An order slip and its correction*: the chain ran the gate's rerun (WB, 15:24 to 15:28) before the
section was rendered and inserted, so that its section check read 0.5.0's section and said
"re-measure"; its bench, valid for this tree, read 10.45×, 8.95× and 4.90×. The section was then
inserted and committed (`baseline_check.py` without `--with-benches`: every check holds), and the
gate's command ran once more under D150:
15:35 to 15:39, one reading of 4.5 % before its bench, it read **10.58×, 8.72× and 5.87×**, each
passing, and "the §34.4 baseline is present, measured on this tree, every check holds".
`python3 -I tools/docs_check.py` green. The section names the first run's readings beside the
second's; none was retried until it passed (the integrator's word, D75).

*Not this slice's to change*: the README's paragraph naming the baseline's section still names
0.5.0's ("ManyTalk 0.5: the §34.4 baseline (release candidate d8f129a0)"); the release's documents
are WS-FCH's.

**(A): stage C's readings at both settings** (2026-11-26 22:45 to 2026-11-27 06:20; every row
`--gc-frozen-code on` against `off` on the candidate's own binary, D.5's form; the quiet rule kept:
60 s below 5 % before each hold, a floor of ten, settle guards, a direct run read at 5 % or more
marked and repeated once). RESULTS.md's section "The frozen code region on the release machine
(ADR-033 stage C, H.3; D136, D138; WS-P12.1)" holds every row.

*The holds.* After (B), the chain of (A)'s holds waited from 15:40 through the integrator's
`scripts/check.sh` under the lock and the release, and was stopped at 16:30, before any lock was
taken, for a restart of the release machine; it started again at 22:45, the machine up since about
22:26. The quiet starts waited on the system's indexing and analysis services after the restart
(Spotlight's `corespotlightd` and `spotlightknowledged.updater`, `mediaanalysisd`,
`fileproviderd`, `mds`, `searchpartyd`, Time Machine's `backupd`; all left alone): A1 54.9 minutes,
its floor then refusing (median 5.28 %) and its second pre-wait 29.4 minutes; A2 24.8; the later
ones 6 to 25 (each with the 300 s gap). Locks held (2026-11-27): A1 00:10–00:38 (floor 3.15 %), A2
01:02–01:36 (2.59 %), A3 01:42–02:30 (2.69 %), A3b 02:38–03:11 (2.68 %), A4 03:25–04:10 (3.07 %),
A5 04:35–05:32 (3.46 %), A6 05:49–06:20 (2.98 %). Every command exit 0 but A5's guard study, cut at
its time limit (below); nothing deferred, so no remainder hold.

*Departures.*

1. *The order*: this slice read after WS-P12.2 (above).
2. *Fewer runs on rung 11*: T1 to T5 and F1 at three timed rounds and two `gc-log` runs a cell, S
   and F at three and three (WS-Z5r's five and three; the integrator's plan, a planned departure):
   the candidate's S takes about 97 s a run under the reference executor and 104 at 15 workers (its
   1 981 tests against WS-Z5r's 1 828: about 41 and 46 s there), F 96 and 23 s.
3. *S's and F's timed rounds and `gc-log` runs in two holds* (A3 and A3b, `--log-runs 0` and
   `--timed off`), so that each fits a hold of at most 48 planned minutes; the share takes A3's
   timed elapsed and A3b's pauses, both on the same binaries.
4. *One layout* (L0) but for G.3's guard rows (D75), as WS-P12.2.
5. *A deadline*: the integrator's word, no measuring past 2026-11-27 07:30; the driver deferred
   any command that would end after it. The last hold ended at 06:20; nothing was deferred by it.

**D.5's counted samples at both settings.**

- *Rung 11 gains as on x86-64.* Every program copies 4.4 to 22.7 % of `off`'s MiB at both
  executors (S 387.8 against 4 066.5 MiB under the reference executor, 354.5 against 4 085.1 at 15
  workers); its share falls beyond its runs' range, its peak footprint and its pause number fall,
  in every cell (F under the reference executor about the same, 10.04 against 10.10 ms). S at
  `off` under the reference executor reads a pause number of 31.22 ms from one collection of one
  `gc-log` run, named, not looked into (D75). S collects more often at `on` under the reference
  executor (250 against 234) and F at 15 workers (106 against 88): B*'s smaller budgets from the
  semispace's own pauses, as WS-Z5r and WS-P12.2 read.
- *Rung 10 under the reference executor* copies less at 128 MiB (two loop collections against
  three) and 1 GiB (none against one), the same at 512 MiB, with a lower pause number and share
  everywhere. H.5's touch-ahead cell (1 GiB) reads a peak footprint of 4 490 MiB at `on` against
  4 499 (WS-Z5r's prototype 5 015 against 4 537): WS-FC6's fix holds on the candidate. Its pause
  number is above D92's 50 ms at both settings (62.44 ms at `on`, the request after the loop,
  against 65.08 at `off`, its one loop collection), as on x86-64.
- *Rung 10 at 15 workers* at the count-up's draw (8 or 15 copy threads from run to run, at both
  settings): 128 MiB copies 7.5 % more at `on` (eleven loop collections against nine) with a
  lower pause number and share; 512 MiB 2.8 % less; **1 GiB two loop collections against one**
  (3 245.7 against 2 195.5 MiB, the share 3.28 % against 1.98), at 8 threads: D138 (1)'s limit.
  No D92 number fails at `on` where `off` passes.

**D.5 (ii)'s two single collections, read again over five `gc-log` runs each**: neither recurs.
Rung 10 at 128 MiB at 15 workers: the longest collection 7.60 to 8.27 ms at `on` against 8.09 to
10.15 at `off` (WS-Z5r: 37.32 against 9.34); the timed runs' own longest 16.79 ms at `on` and
12.52 at `off` in the same round, 6.21 to 9.96 in the others. T4 under the reference executor:
0.42 to 0.62 ms against 1.46 to 1.81 over seven runs (WS-Z5r: 10.07 against 1.45). H.5's "the
release states what it reads": on the candidate, on the release machine, neither recurs.

**Rung 10 at equal copy threads (WS-FC5's question, D138 (1)).** At 1 GiB at 8 threads and at
512 MiB at 15 `on` makes one loop collection more in every one of five `gc-log` runs (two against
one; four against three), the request after the loop shorter, the share higher (3.18 % against 1.98;
2.58 against 2.21): D138 (1)'s known limit as WS-FC5's FC5H2 read it (3.10 to 3.13 against 1.94 to
1.96; 2.32 to 2.44 against 2.15). The pause number at 512 MiB and 15 threads, 30.88 ms against 25.33
(within D92), is a single collection, one timed run's request after the loop (round 0; the other
four's 16.50 to 17.01 ms, the `gc-log` runs' 16.56 to 16.97), as S's 31.22 is. At 1 GiB at 15
threads and 512 MiB at 8 both settings make the same collections, `on` copying 1.4 and 2.8 % less
with a lower pause number and share.

**The re-form's rows (H.9).** With no new code (rung 10's heaps, `collectCodeGarbage`) each re-form
reclaims 4 words and folds none, the collections after it copying what those before it did; it takes
19, 56 and 75 ms under the reference executor at 128 MiB, 512 MiB and 1 GiB and 19, 45 and 77 at 15
workers. **Longer than the same hold's requested compaction at `off`** under the reference executor
(11, 33 and 61) and at 128 MiB at 15 workers (19.38, 19.17 to 22.20, against 11.41, 10.76 to 14.28),
within that compaction's ranges at 512 MiB and 1 GiB there (47 and 89); **below G.7's own bound**,
WS-Z5r's requested compaction of the base, in every cell (41.37, 63.30 and 116.04 ms under the
reference executor; 21.62, 57.56 and 101.60 at 15 workers). Its mark and its copy each take about a
copy of the semispace, the region's slide about 7 ms at every heap. With new code (G.6's workloads,
a re-form after each pass) it folds 26 549 and 102 154 words and reclaims as many in 8 to 11 ms, the
region staying at its load's 2 079 170 words; with one re-form after all passes the requested
collections after it copy 1.93 MiB against 2.13 (−9.4 %) and 2.44 against 3.21 (−24 %), as on both
x86-64 machines.

**What a session's new code adds to each collection before a re-form** (D138 (2)): its installed
new code once, exactly the words a re-form then folds — 0.20 MiB for `Kernel-Collections`' re-saved
methods and 0.78 MiB for `Kernel-Compiler`'s, 10 and 32 % of the other live data those collections
copy —, flat from the third pass on, since each pass's replaced code dies. On the `serve` soak the
new code is about 11 KiB (1 376 words a re-form), 0.7 % of what a collection copies there.

**The load** takes 33.63 ms at `on` against 27.69 at `off` (`run --eval nil`, ten runs each,
alternating): 5.9 ms, as WS-Z5r read (H.5).

**G.3's guard rows at two layouts** (holds A4 and A5, `lever-frozen` at L0 and L1, three rounds;
A5's study cut at its time limit, `tx_costs` read two rounds): of 61 rows, **five lie above 1 + σ,
all the `Plain` loop**: `tx_costs`' C.1 loop at `on` 1.136 to 1.141 times `off`'s under the
reference executor and on one worker at both layouts (σ 0.016 to 0.024; 3 261 to 3 265 ms against
2 867 to 2 875 at L0 under the reference executor), and `tx_costs`' own `Plain` path 1.137 and
1.125. WS-Z5r read the prototype's `Plain` path at 0.998 to 1.009 of its base's and WS-P12.2 the
Linux machine's at 0.962 to 1.038; part (B)'s C.1 row put the candidate's `Plain` loop at the
default `on` at 1.12 to 1.14 of 0.5.0's time and its interpreter rows' `Plain` loop (the stack
band's) at 1.158 to 1.208. **A cost of the region's setting on the mutator's path, about 14 %, on
the release machine**: named, not looked into (D75); the integrator's and the administrator's to
weigh. At the merge (2026-11-27) the administrator's decision D152 records it as a known limit of
0.6.0 (`CHANGELOG.md`'s `[0.6.0]`, found after the release) and asks for one bounded look at its
cause. Every other row within 1 + σ (the suites' wall time 0.988 to 0.997 of `off`'s, the
interpreter's other loops 0.962 to 1.026, its garbage loop 0.864 to 0.886, the scaling 0.924 to
1.039) but WS-Z5r's one row above, the garbage loop's pauses, which reads at 1 + σ (ρ₀ 2.000 at σ
1.000), not above it.

**The `serve` soak** (ten minutes, four sessions, 15 workers, a throw-away server on `--port 0`):
at `on` it copies 8.3 % of `off`'s MiB (381.3 against 4 574.1), its pauses 140.7 ms against 375.0,
its longest 1.31 ms against 2.64; with a re-form every 25th collection (the measuring knob) ten
re-forms of 8.8 to 11.1 ms, the session's longest pauses, took 87.7 ms more and saved 0.4 MiB
(0.1 %). Every request answered. **Rung 3 beside it** (1, 8, 32 MiB windows, one run a cell): under
the reference executor `on` collects more often (104 against 12 at 1 MiB), each pause shorter at 1
and 8 MiB, the pauses' sum larger (38.3 against 15.8 ms at 1 MiB); at 15 workers it copies less
(162.5 against 828.1 MiB at 1 MiB) with a smaller sum, as WS-Z5r read.

**Not read again**: the method cache's lookups (the send path's code unchanged since WS-Z5r's
96e29291; its counts, which depend on the selectors' addresses, were not read again on the changed
image and region); G.2's shapes, not on the brief's list (the collector changed since, so WS-Z5r's
readings are the prototype's).

**Rows left**: G.3's guard rows' `tx_costs` third round and the suite's third at 15 workers at `on`
and L1 (A5's study cut at its time limit, its estimate WS-Z5r's 40 s suite where the candidate's
takes 96 to 105 s); the re-form with no new code on S (H.9), not in the plan. Every other row of
the brief's (A) list is read.

## Implementation notes of slice WS-PL1 (ADR-033 H.5; D152; 2026-11-27)

The bounded look D152 asked for: why the `Plain` loop of `tx_costs` runs 1.136 to 1.141 times
`off`'s time at `on` on the release machine (WS-P12.1's notes above), when no other guard row moves.
About an hour, on the release machine; measuring probes on a branch that never merges, no shipped
code changed.

**The cause: a collision in the method cache.** The cache is 1 024 slots, direct-mapped, indexed by
a hash of the class's index and the selector's address (`send.rs`, `MethodCache::index`). The region
lays out every Symbol, so at `on` the image's selectors sit at other addresses than at `off`; with
0.6.0's kernel image (SHA-256 `ef53c881…`) `OrderedCollection>>removeFirst` and the `isEmpty` it
sends, inherited from `Collection`, fall in one slot, 846, and evict each other once an iteration.
Each `isEmpty` miss searches three method dictionaries in turn.

- *Counts* (a measuring build of the candidate's code, both executors): `off` 70 misses and 4
  evictions over the loop; `on` 2 000 046 misses and 1 999 982 evictions.
- *Timings* (2026-11-27 09:55 to 09:59, under the measuring lock, the machine below 5 %, seven
  rounds alternating, medians): the release binary of the candidate at L0 2 913 ms at `off` against
  3 291 at `on`, 1.130; the measuring build with the cache's index as shipped 3 040 against 3 464,
  1.139; the same build at `on` with a salt XORed into the hash's selector key (a probe that
  resamples every slot, the collision gone) 3 066, 1.009. The whole cost is the collision: about 398
  ms over 2 million misses, about 200 ns a miss.
- *Why only here*: the collision is a layout accident of this image. WS-Z5r's prototype and
  WS-P12.2's Linux machine read other images and saw no such cost; any change to the kernel's code
  may move it, or bring another.

**Options** reported to the integrator: (1) a known limit with its cause named, no code — D152's
record, now with the cause (`CHANGELOG.md`'s `[0.6.0]`); (2) an index of the method cache that does
not depend on addresses, or a two-way cache, the roadmap's smaller item, about size M, which 0.2.1
measured and did not keep; (3) another hash, one line, which only moves the collision. The slice's
recommendation, (1) with this loop's case in (2)'s entry, is the record: the roadmap's smaller item
names it. The administrator then decided (2) for 0.7.0 (D153): slice WS-SC1 built it, a cache of
1 024 sets × 2 ways indexed by the selectors' identity hashes (ADR-026's notes of slice WS-SC1).

## Amendment (ADR-036 B.5, B.7: B.9 as built by the JIT's first part; slice WS-J1a, 2026-12-02)

B.9 as built. Every compiled store of a reference into a heap slot — an instance variable
(`storeReceiverVariable`, `popStoreReceiverVariable`), a materialised frame's temporary — goes
through one code-generation helper, `mt_jit`'s `emit_ref_store`: the plain 64-bit store, the store
site's body empty while the shipped site is the no-op (B.8), so that the compiled store is the
store alone and a decision on zoning changes that helper. In slice J1a compiled code stores no
other reference into the heap (the outer temporaries' and the globals' stores and every bulk store
are the interpreter's) and allocates nothing itself (`createBlock` calls the runtime), so no
elision is taken. The tag-0 and tag-1 refusals G.4 rests on stay: a compiled store reaches a slot
only through ADR-002's dispatch, which refuses both. **The test builds that observe every store**
(`barrier-verify`'s recorder, `frozen-verify`'s guard; `mt_heap::STORE_SITE_OBSERVED`) get no
compiled store: the instruction exits and the interpreter stores through `set_slot`, so that the
bypass test and the region verifier miss none with the JIT on (ADR-036 J1c runs them so). Compiled
code embeds no reference (ADR-036 B.2), so "references embedded in compiled code and its inline
caches are roots of every minor collection" holds vacuously. H.7's facts are taken as ADR-036 B.7
says: compiled code computes `locate` over the heap's space table (`mt_heap::JitView`, the four
spaces' words and bump pointers) with both of its checks, and embeds no address — the region's
stable addresses a later lever.

**Since slices J1b and J1c** (ADR-036; checked against what runs, 2026-12-03). Slice J1b compiles
two more reference stores into the heap, each through `emit_ref_store` behind B.4's dispatch: the
outer temporaries' (`storeOuterTemporary`, `popStoreOuterTemporary`) and a linked return's store
of the `pc` into a materialised frame's `Context` (`return_from_top`'s, a SmallInteger); the
globals' stores and every bulk store stay the interpreter's, so the helper still emits every
compiled store of a reference into a heap slot and no elision is taken. Slice J1c makes the two
tests with the JIT on gates (B.9's "the bypass test and the region verifier's write guard run with
the JIT on"): `scripts/check.sh`'s verifying binary (`barrier-verify`, `heap-verify`,
`frozen-verify`) runs the image suite under `--parallel --jit on`, `MANYTALK_GC_STRESS=10000`,
`--gc-compact always` and the region formed, its outcomes paired with the reference executor's.
Seeded for the slice and never committed, `emit_ref_store` storing plainly in the observing builds
— compiled code's stores past the recorder — was caught at once: "the interval after collection 4:
3 oop slots changed without a record (a store bypassed the site, ADR-033 B.8)", the run aborting.

## Amendment (ADR-037 C.3, F.3: the local space's predicate in B; slice WS-Y2, 2026-12-16)

ADR-037's amendment of B, applied by the slice that builds its first part (the administrator's
decision D195). **Space 3 is taken**: A.2's numbering's empty fourth space, `base + 3·SPACE_STRIDE`,
is ADR-037 A.4's local space (`mt_heap::LOCAL_SPACE`), empty until slice WS-Y3 carves its chunks;
zones, which are not built (D135), find their numbering closed there. **B.3's place is the local
space's**: the site's post-write half has a shipped body, ADR-037 C.3's escape test with the local
space in the young zone's place — (i) inline, the value's bits outside space 3 go on (B.3's form:
one subtraction, a shift and a compare with a branch; an immediate whose bits fall in the range
reaches the out-of-line path, which tests `is_reference` first), the out-of-line path cold
(`local_store_slow`) under B.4's may-nots. It runs where B.6 puts the halves, at the site, before a
plain or SeqCst store and, for a compare-exchange, before the exchange (not after it, as the census
hook): the escape's bits must precede the store that publishes the value (ADR-037's amendment of
ADR-015); an exchange that fails stored nothing, and a value it escaped stays global, which is
safe. **B.8's no-op holds where the switch is off, by form**: the site is generic over a store form
(`StoreForm`) — `Unengaged` (no half; the interpreter's off twins), `Engaged` (the predicate, no
test of the switch; `Plain`'s on twin) and `ByFlag` (one test of `HeapConfig::low_latency`; the
three physical stores themselves, so the runtime's store and every primitive's but the hot store
primitives', which store in their mode's form) —, so the interpreter's off twins and those
primitives compile the site to what it was, while the runtime's stores pay one test of the switch
(ADR-030 J.4's rule for runtime paths). B.9's elisions as ADR-036 B.5 takes them
(ADR-036's notes of slice WS-Y2). The bypass test (`barrier-verify`) and the region verifier are
unchanged: under them compiled code still stores through the interpreter, whose site runs the half
in its form.

## Implementation notes of slice WS-K87 (ADR-033 G.8; ADR-034 E.4; ADR-032 B.1; 2026-12-11)

On branch `ws-k87` from int-d186 da4c0f69: the verifiers made cheaper, the same checks after the
same collections (round PF's ranked list, its item D1; D187 (4)). WS-PF3's profile of the verifying
forms found the heap and region verifiers at 28 to 29 % of their processor time, serially inside
the stop, the region verifier about three fifths of it: it built WS-FC4's three bitmaps (the
outward slots, the first words, the oop slots) at every collection and compared the region's
words one at a time.

**What was built.**

- *The bitmaps kept with the snapshot* (`verify::Snapshot`, `verify::RegionBits`). The snapshot
  holds, beside the words, the bits derived from them: the outward slots, the first words, the oop
  slots read from the snapshot's headers, and two more — the oop slots outside the list whose
  snapshot word refers out of the region, and the oop slots that are also first words — with the
  two lists and the region's base they were built from. **What they rest on**, compared at every
  check: the snapshot itself (a re-take, the load's and each re-form's, drops the bits with the
  words), the outward list and the list of first words equal to the kept copies, and the same
  base; otherwise they are built again before the check. The bits never stand in for a check of
  the words: every word is compared with the snapshot at every check, so that a header changed
  after the bits were built is caught at its own word, which comes before every slot of its
  object, before a stale bit can mislead (the integrator's note on the plan). The first fault is
  the one WS-FC4's loop finds: the unit test
  `bits_kept_from_an_earlier_check_catch_what_bits_built_afresh_catch` runs 8 000 synthetic regions
  (objects of every kind, overflow lengths among them) with one to three corruptions of ten kinds,
  made after the bits were built, through a transcription of the old loop and through the new
  check, and requires the same fault text or none from both.
- *The compare in 64-word chunks* (`first_region_fault`): per chunk a mask of the changed words
  (each word against the snapshot, HAS_ID free at a first word), the outward bits tested for a
  reference into the region, and the candidates — an outward slot that refers into the region, a
  changed word, an oop slot outside the list that refers out, an oop slot that is a first word —
  checked in order by the old rule for one word (`region_word_fault`), the first that answers
  reported. A chunk without a candidate costs one pass of loads and XORs.
- *A list entry or an object past the region's words is a fault* where WS-FC4's bits panicked on
  an index ("the outward list names word k, past the region's n words", the same for the list of
  first words, "the object at word k reaches word e, past the region's n words"); the length check
  comes before the bits are built. *An outward entry that is no oop slot* of the region's objects
  (a header, a length word, a byte object's word) is a fault there too ("the outward list names
  word k, no oop slot of the region's objects"; the slice's review): the compare lets an outward
  slot change, so such an entry would leave its word unchecked, and WS-FC4's loop passed it or
  named another fault. The building costs nothing at a check that finds the bits kept. The heap
  verifier's walk of the region checks the same of every region object ("in the frozen region ends
  past its top"), so that its slots' walk reads no word past the region's top.
- *The heap verifier walks the objects twice* (ADR-034 E.4's amendment of this slice): the
  headers first, the slots in a second walk that reads each shape again, where a list of every
  object's shape cost about a tenth of its time; the region's top read once.
- *Both scans spread over the collection's threads* (`SharedHeap::in_parts`; ADR-032 B.1 to B.3).
  The region's compare and the heap verifier's two slot walks (the region's, then the active
  semispace's) run in parts of 32 768 words, each part the objects whose first words lie in it,
  published to the heap's job slot as the copy's job is: the other workers take a seat from their
  safepoint's or their idle wait, the copy threads woken for the round from theirs, the leader
  scans beside them, no thread is waited for to join, and `retract` waits until no helper is
  inside before the job leaves the leader's frame. Each part's answer is kept in its place and the
  first fault of the first part that has one is reported: the parts change which thread scans, not
  what is checked or which fault is named. Where no thread helps — outside a stop, or the
  reference executor before its heap made copy threads — the leader scans every part. A helper's
  panic aborts the process, as in the copy (ADR-032's M1); the faults are values until the leader
  reports them.
- *Seeded defects of the kept bits* (`MANYTALK_FROZEN_DEFECT`, made once, at the first check that
  finds the bits kept, through the space's own store, past the write guard): `cached-word` (a
  region word no list names), `cached-header` (an object's size one smaller), `cached-outward` (an
  outward slot dropped from the list, the snapshot kept). `tests/frozen.rs`'
  `a_corruption_made_after_the_region_verifiers_bits_were_kept_is_caught` requires each to be
  caught by the region verifier at that collection, and the run without one to pass. Each part of
  the compare removed alone fails the unit test (HAS_ID free at every word, the exactness check,
  either extra bitmap, the test of an outward slot), and a cache that ignores the lists fails
  `cached-outward`.
- *The first fault over two parts* (the slice's review: no test put faults in two parts, and the
  aggregation reversed passed every test). `cached-two-parts` changes a word in the first part of
  the compare and one in its last, `cached-header-outward` puts an object's header into the outward
  list; `of_two_faults_in_two_parts_the_lower_is_named_and_a_listed_header_is_caught` runs both
  under the parallel executor with four workers and requires the lower word named and the listed
  header caught. The unit tests
  `of_two_faulting_parts_the_lower_fault_is_named_whoever_scanned_them` (a synthetic region of
  four parts taken by five threads, the fault text WS-FC4's loop names),
  `the_slot_walks_count_every_part_or_name_the_first_faulting_one` (the two aggregations),
  `of_two_bad_references_in_two_parts_the_verifier_names_the_lower` (the heap verifier over a heap
  of three parts), `a_part_from_an_offset_names_its_words_by_their_place_in_the_region` and
  `an_outward_entry_that_is_no_oop_slot_is_a_fault_when_the_bits_are_built`; either aggregation
  reversed fails them. `in_parts` also wakes the held idle workers after it publishes, as the
  compaction does, so that they join from the start.

**Departures.**

1. *The job slot, not threads of the verifier's own*: the brief allowed the spread only if simple
   and safe. Threads made for the check would be made inside the pause, which ADR-032 B.4 rules
   out, and would compete with the other workers, which spin and yield on a core throughout the
   check; the slot is the copy's own mechanism, model-checked (ADR-032 G.4), and its helpers are
   those workers (B.1's stopped workers, the held idle ones among them) and the copy threads.
   What it adds is the job (`Parts`: a counter of parts and a cell for each answer) and the
   leader's publish, wake of the held workers and retract.
2. *New faults when the bits are built*, all of them from a corrupted list, never from a corrupted
   word: where WS-FC4's bits panicked on an index (an index past a bitmap), a text in place of the
   panic; where WS-FC4's bits had slack to the next 64 words (an object reaching past the region's
   last word but not past its last chunk), a fault where WS-FC4 passed or named a later word; and an
   outward entry that is no oop slot, a fault where WS-FC4 passed or named another fault. Each is
   named at the check, before the compare, so it comes earlier than WS-FC4's fault and is as strict
   or stricter. Everywhere else the texts and the word named are WS-FC4's.
3. *The barrier verifier's check* (`barrier_verify_check`, ADR-033 B.8, 0.6 % of WS-PF3's
   samples) is not this slice's.

**Findings.**

- *The other workers' wait was most of the verifying forms' system time.* A worker held in the
  executor's idle wait (`Executor::idle_wait`) or stopped at its safepoint waits for the round's
  end by spinning, then yielding, and takes a seat whenever one is offered (ADR-032 B.1); while the
  leader verified alone, the fourteen other workers yielded throughout (WS-PF3's finding). ver-15's
  system time, 299 to 363 s for the base (WS-PF2's hold A; untimed here), fell to 28 s with the
  parts taken by those workers, the processor's cycles to about a quarter.
- *Untimed readings* (release verifying binaries of the base and the slice from `git archive`s,
  one image, byte-equal from both trees; wall, user and system seconds of `time -l`, base against
  slice). The first three beside other slices' work (the walls not comparable), the last two on a
  quiet machine:

  | form | base | slice |
  |---|---|---|
  | ver-ref | 89.3, 101.9, 15.1 | 94.1, 90.2, 3.8 (under the heavier load: 48 % against 17 %) |
  | ver-15 | 95.5, 113.9, 299.2 | 87.8, 91.9, 27.7 |
  | compact-noregion | 110.5, 169.6, 466.1 | 102.7, 157.7, 402.9 |
  | compact-region | 96.0, 133.7, 394.0 | 76.1, 97.1, 118.4 |
  | jit-verify | 72.5, 107.8, 411.4 | 51.2, 73.9, 124.3 |

  The processor's cycles: ver-ref 456 G against 330 G, ver-15 1 487 G against 405 G,
  compact-noregion 2 323 G against 2 043 G. compact-noregion keeps most of its system time: with
  the region off the compaction itself is longer, and the held workers wait through it (WS-PF3),
  which the verifiers do not touch. The test build's step `cargo test -p manytalk --test frozen
  --features manytalk/frozen-verify` at opt-level 1, quiet: 47.9 s for the base (15 tests), 32.8 s
  for the slice (16).
- *The timed hold* (RESULTS.md, "WS-K87"; release verifying binaries at L0, the slice's arm
  cb8e40c5 with the review's fixes, three rounds, medians of 3, every run passing): the wall of
  ver-ref 84.85 s against 66.68 s (0.786), ver-15 92.95 s against 72.21 s (0.777), compact-region
  96.17 s against 75.77 s (0.788), compact-noregion 107.73 s against 101.41 s (0.941), jit-verify
  72.24 s against 51.39 s (0.711); the system time 360 s against 78 s for ver-15, 504 s against
  411 s for compact-noregion. A first try at 16:10 was void (macOS's media analysis and backup
  from 16:41); its readings before then agree within 1 %.
- *Profiles* (xctrace's Time Profiler, the slice's code in the release profile with line tables,
  untimed). ver-15: the verifiers took 29.1 % of the processor's samples at the base (WS-PF3),
  18.1 % with the bitmaps kept and the compare by chunks, 19.8 % with the parts — the same work,
  now spread over the other workers: the leader's samples 32.0 k against 25.0 k, the workers'
  yields 144.6 k against 81.2 k, the run 93 s against 77 s under the profiler. compact-noregion:
  404 k of its 422 k waiting samples are the idle workers' yields (`Executor::idle_wait`, WS-PF3's
  finding: the adaptive parking of D187's list), and what is left of the verifiers there runs
  serially — the check before the slide (`verify_marked` and the list of marked objects, about
  6 % of the processor's samples, on the compaction's leader between its phases, where the
  compaction's own job holds the slot), the heap verifier's first walk (about 3 %), and the
  barrier verifier's check and snapshot (B.8, about 5 %, not this slice's). The first could run as
  a phase of the compaction's job; the second over the semispace's chunks (the region's objects
  are found only by walking them); neither is done here.

## Note (ADR-037 A.4, C.3; slice WS-Y3, 2026-12-16): space 3 carries objects

A.2's space 3 holds ADR-037's local chunks from slice WS-Y3 on, reserved under `--low-latency`
alone (an empty space otherwise): the heap's `locate` admits four spaces (`HEAP_SPAN`) where it
admitted three — in the off form a different span check of the same instruction count —, and B's
post-write half tests (ii) in the on twin's form: the holder's granule's owner entry against the
running domain, the store inline when they agree. G.2's region keeps its space; the region's
re-form is not taken under the switch (ADR-034's note of WS-Y3).

## Note (ADR-037; slice WS-Y3b, 2026-12-16): B.8's recorder and space 3

B.8's recorder (the test build `barrier-verify`) records a store at its slot's word in the
holder's space, and the interval's snapshot is the active space's. A holder in space 3 is not
recorded since slice WS-Y3b: its word marked the active space's word at the same index as
recorded, which could hide a bypass there, and under `--low-latency` — most stores into local
objects, the global stops few (267 intervals in the suite against about 2 100) — its records
filled a worker's log past its end (WS-Y5's check on 6cee240d: the interval after collection 150
lost 238 212 records, the verifier's abort). The local space's own check
(`MANYTALK_LOCAL_VERIFY`, ADR-037 H) covers its objects. With the local space's stores out of the
logs the intervals stayed too long for them — WS-Y3b's suite has some 190 global stops under
the switch, its stores into global objects alone passed a log's end after collection 55 —, so a
log a quarter full now asks its interval's end: the heap's threshold is lowered, so that the next
chunk a mutator opens collects, and the local space's next refill refuses, which leads a global
stop at once (a log held at most 1.6 M of its 4.2 M records in the suite since). The verifying
build alone collects more often; no outcome changes.

## Amendment (stage C: the region and a changed class layout, 2027-01-01)

A change of a class's instance variables (§28.3; ADR-032's amendment of the same day) gives instances
their new shape in the copy, which doesn't touch the region. That is enough: G.1's rule takes code,
Symbols, values and read-only literals, and no instance of a class whose layout can change. The heap
verifier of the test builds holds the region's objects to their class's record too.

- **Code in the region** is found from its class's method dictionary, but for a method that was
  replaced. So `SharedHeap::region_code_was_replaced` says whether that ever happened in the session.
  It is a flag beside H.9's estimate of garbage, which a re-form starts again. `WorldStop::walk_region`
  then goes through the region's objects by `Region::starts`, which a re-form remakes. No list of
  addresses is kept, for a re-form moves them.
- **For M10.** The flag speaks of replaced methods alone. It doesn't say that the dictionaries lead to all code of
  the region: a load freezes methods and blocks too that are installed nowhere. The corpus has none,
  but the saved image of a running system may. Whoever saves or loads one, or finds the region's code by
  the dictionaries alone, has to look at that first.
- **No re-form inside it.** `Cause::Reshape` never begins one, and a stop that reshapes collects once.

## Amendment of G.4 (slice WS-LY2: the first writer of a frozen object, 2027-01-01)

G.4 says that nothing stores into the region after the load, and G.3 that the outward list never changes but at a
re-form. Both hold no longer for one slot: `BYTECODES` of a method or block whose class has got other instance variables
(§28.3; ADR-005's amendment of the same date). The code is the same code under other numbers, running activations and existing
blocks refer to it, and a copy outside the region would leave them on the old numbers.

**One function writes**, `WorldStop::patch_region` (`mt_heap::frozen`), and it exists in a world stop alone. For each object it
stores the new bytecodes and puts the slot into the outward list, which stays ascending and names a slot once. From then on
the slot is a root of every collection, like a method's `CLASS`. The function refuses an object outside the region, and a
value that isn't in the active semispace: one in the region needs no outward slot, one in a process's local space would die with it.

- *No barrier is needed*, as before. The store happens in a stop, and the list says where the value is.
- *The old bytecodes* are garbage in the region until a re-form, and are counted into the estimate that the ceiling's trigger
  reads (H.9).
- *The new ones stay in the semispace.* A re-form folds what installed code outside the region reaches, and passes over a region
  method by its address. So each collection copies the bytecodes of what was renumbered.
- *The write guard* (G.8) stands: `patch_region` doesn't pass it, every other store into the region still fails. The region verifier
  builds its bits anew when the list has changed, and checks the new slots as outward ones.

Tests: `what_is_patched_into_the_region_follows_every_collection` (the serial copy, the parallel one, both compactions and a
re-form that moves the objects), also in the build `frozen-verify`; and `mt-interp/tests/renumbering.rs`, whose programs run
frozen methods through many changes with collections forced.
