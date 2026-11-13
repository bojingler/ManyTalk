# ADR-033: Zoning before the JIT: an old zone the image seeds and a young zone with tenuring, read in an evidence round of ADR-031's form; the store barrier's contract fixed now and shipped as a no-op

Status: Proposed (2026-11-13; defaults apply until the owner decides). Written by the owner's
decisions D99, D100 and D101, taken on a review of two papers (VisualWorks' memory management and
arXiv 2512.23768). Documents only; no code changed. Date: 2026-11-13. Spec: §3.2, §4.10, §27.6.8,
§28.4, §28.5, §29, §29.1, §34.4. ADR-001, -005, -011, -015, -019, -020, -022, -023, -030, -030A,
-031, -032; roadmap decisions D82, D86, D92 to D101; [the engine plan](../engine-plan.md).

## Context

**The owner's words, verbatim (2026-11-13; `docs/roadmap.md` D99 to D101).**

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
  as an input, and shipped code keeps it a no-op until the owner decides on zoning, with a test that
  no store bypasses the site.

**Earlier words that still bind.** D92 (2026-11-11): "I agree to the 50ms and the 5%." (per counted
sample, the longest pause at most 50 ms and at most 5 % of elapsed in pauses). D93 (2026-11-11):
"Yes, a shorter stop is acceptable in place of no stop at all." and "The claim was more that an
application … would rarely need to pause for GC." 2026-11-10 (ADR-031's context): "I would expect
that most garbage is coming from intermediate objects and the code sample will have more impact
than anything else." D86 (2026-11-10): "In the end it is about weighting in synchronisation
overhead against a stop-the-world." D82 (2026-11-10): "one other goal still is to have a concurrent
GC", parked by D93 with its evidence.

**What the papers offer** (a review written for the owner on 2026-11-13 and kept outside the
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
  sees, into a `Context` apart", reference executor, today's rule): 0.5 % (T1, T3) to 38.6 % (T4)
  of the stores; S 13.4 %, F 5.2 %. An upper bound of the records a young zone would take at
  today's collection spacing, since the value's age is not in that table (derived).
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
readings, statuses and thresholds fixed before any number, outcomes as statements per sample), for
D99's zones; the store barrier's contract of D101 in full; and the order before J0. Nothing here
adds a zone to the shipped runtime: only the store site, as a no-op (B.8), ships before the owner's
decision.

## Decision

### A. The zones (item 1)

**A.1 Two address zones, three kinds of object.** The heap gets a **young zone**, where every
object is allocated, and an **old zone**, which the image's objects fill at load and tenured
objects join. The zone by provenance, the image, is the old zone as the load leaves it; the zone by
age is the young zone, with tenuring into the old one. Built in two stages, each read on its own
(D):

- **Stage I, the image zone.** The old zone holds the image alone; nothing is tenured; a minor
  collection copies everything allocated since the load that is still reached, and leaves the
  image where it is. It brings every generational mechanism but tenuring: the store site engaged,
  the remembered set, minor against full collections, serial steps restricted to the young zone.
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
E.9; no memory is reserved by a number): the young zone's two semispaces at `base` and
`base + SPACE_STRIDE`, the old zone's at `base + 2·SPACE_STRIDE` and `base + 3·SPACE_STRIDE`,
`base` today's 2⁴⁴. `locate` computes `off = oop − base` and `(off >> SPACE_SHIFT) & 1` today; it
becomes `& 3`, the zone bit 1 and the semispace bit 0, the same instructions with another mask and
a bound of four strides in its assertion. **The zone test** is one shift of an offset the accessor
holds already: a holder is young when `off >> (SPACE_SHIFT + 1)` is 0, a value when
`(value − base) >> (SPACE_SHIFT + 1)` is 0 and the value is a reference. The young zone sits at the
base so that both tests subtract the base `locate` already uses. The count-up's scratch heap, a
heap of its own at `base + 2·SPACE_STRIDE` today (`count_up.rs`), moves to `base + 4·SPACE_STRIDE`
and keeps one zone, its copy a whole heap's as today; ADR-025's placement feature puts each zone's
second semispace a stride above its first. Each zone has its own semispace pair, chunk table,
active index and threshold; a reference never denotes a machine address (ADR-006 hook 10,
unchanged).

**A.3 What each collection collects, and what triggers it.**

| | Minor collection | Full collection |
|---|---|---|
| Copies | The young zone's reached objects: into the young to-space, or, at their second survival, into the old to-space (stage T) | Both zones: the old zone's reached objects within the old zone; the young zone's within the young zone in stage I, and in stage T into the old zone, all but those an open attempt labels |
| Roots | Every root holder as today (ADR-011's `Roots`, the lent roots of stopped workers), and the remembered set's records (B.4) | Every root holder; the records are dropped |
| Reclaims | The young zone's garbage, discarded young chunks | Everything unreached, the image's garbage too: replaced methods, unreached Symbols, tenured garbage |
| Weak and ephemerons | Young referents; old weak objects and ephemerons reached by a record (C.2) | All, as today |
| Triggers | The young zone's budget carved (A.8) | The old zone's threshold passed at a minor's end (A.8); a requested collection (C.3); an image save; the tag budget near its end (C.5); a remembered set that overflowed (B.4); a request that a minor collection leaves unfit, before `OutOfMemory` |

A minor collection that leaves the old zone past its threshold makes the next collection a full
one; a request makes it at once. Either kind is one copy in one stop of today's handshake
(`Heap::lead`); a full collection is never a minor one followed by another copy.

**A.4 Tenuring by survivals, never by time.** An object's age is where it lies: in the young
from-space, below the last minor collection's copy top it survived once, above it never. So a minor
collection copies objects from above that top into the young to-space and objects from below it
into the old to-space: tenure at the second survival, no header bit, no counter, the same at any
thread count, since every survivor lies below the top whatever the layout and the chunk tails
(ADR-032 C.3's accounting, unchanged). Stage T reads tenure at the first survival beside it (the
young to-space then holds only new allocation), as a row, not a default. A full collection in
stage T tenures every young survivor that no open attempt labels, so that a long-lived set built
before a requested collection is not copied again by the next minor one, and the records left
after it are only those of old slots referring to labelled young objects. More ages would need the
two reserved H0 bits (ADR-001: bits 6 and 7, kept for transaction and Level 0 barriers), which this
record does not take. **An object of an open attempt is never tenured** (question 6, C.1): a
labelled object below the top is copied into the young to-space again, in its label's chunk
(ADR-032 A.4), until its attempt commits (its chunks relabelled committed, `commit_attempt`) or is
discarded.

**A.5 ADR-032's parallel copy serves both, unchanged in kind.** A minor collection is the same job
(ADR-032 A.3: claims by compare-and-swap of H0, private stacks, donation deques, the busy word's
termination) with another root set, the records as work items, and another destination rule:
`fwd` of an oop outside the collected zone answers it unchanged, and an object's destination is the
young or the old to-space by A.4. Tenured objects go into per-thread chunks of the old to-space,
committed only (A.4), so no label's chunk is shared there. **Threads**: ADR-032 D's count per
collection, `min(knee, ⌊L ÷ V₀⌋)`, at least one, where L is the last collection of the same kind's
copied words: the last minor collection's for a minor one, the last full collection's for a full
one. With V₀ 72 or 143 KiB on the release machine (ADR-032's notes of WS-R1P.4), a minor collection
copying less than that takes one thread. The reference executor with a Level 0 form copies at one
thread, as today (ADR-032's notes of WS-R1P.1).

**A.6 The serial steps, restricted in a minor collection** (ADR-032 A.5's list; checked in
`gc.rs`, `ids.rs`, `send.rs`):

| Step | Minor collection | Full collection |
|---|---|---|
| Roots (leader) | All root holders; then the records, as work items | As today |
| `join` | The young zone's chunks, and the old zone's new chunks appended | Both zones' |
| Symbol table (ADR-023 D.3) | Neither weak nor compacted: the table's array, old or young after a growth, is traced as any object, its young Symbols held and tenured with their second survival | Weak, compacted, as today |
| Weak policy and weak pass | Young weak objects as today; an old weak object's recorded slots go to the weak pass, never traced strongly (C.2) | As today |
| Ephemeron fixpoint | Young keys as today; an old key counts as reached; a recorded old ephemeron enters the fixpoint, never traced strongly | As today |
| `IdTable` | One table per zone; the young zone's rebuilt, a tenured object's entry moved to the old zone's table | Both rebuilt |
| Tag census (ADR-022 J row 5) | Not taken: a minor collection cannot prove a tag absent from the old zone | Taken when the hooks ask, as today |
| Method cache (`send.rs`, 1 024 entries a worker) | Emptied only of the entries whose selector or method lies in the young zone, their Level 0 bytes reset with them | Emptied whole, as today |
| Discarded chunks (§28.4) | Young chunks dropped; a recorded old slot into one cleared to `nil` | As today |

The diagnostics follow: `RuntimeDiagnostics collections` counts both kinds and its longest pause
spans both; its `lastLiveWords` is the last full collection's live words with the words tenured
and the young survivors since; `gc-log` records each collection's kind, its records and the words
it tenured.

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

**A.8 The heap rule and the ceiling, per zone** (ADR-032 E).

- *The young zone in stage I* holds every live object the load did not bring, so it keeps E's rule
  as today, on its own readings (L the young zone's live words, A the words carved): a fixed budget
  would copy a large live set every few megabytes.
- *The young zone in stage T* holds only what survived at most one minor collection: a fixed budget
  of N_Y words carved between minor collections, the same at both executors (so collection points
  stay exact counts, C.4), read over a grid (D.4); an adaptive young budget is a later choice by
  those readings.
- *The old zone*: E.2 and E.3 as written, on the old zone's readings: L the old zone's live words
  after the last full collection, A the words tenured since (the words carved, for the old zone), P
  and ĉ from full collections, the floor `max(L, initial − L)`, the target s* = 2.5 %, under the
  reference executor E.7's counts. A minor collection that ends with the old zone past L + B
  makes the next collection a full one (A.3).
- *The ceiling* (E.8) counts the heap's memory over all four semispaces; the old zone's bound is
  what the young zone's two semispaces leave of it. `--heap-fixed SIZE` holds the young zone as E.8
  holds today's heap in stage I, and in stage T the old zone's threshold at SIZE less N_Y, counted
  from the copy's top as E.8 counts it.

**A.9 What zoning here does not do.** No zone by access frequency (D99). No large space (header and
body apart would change ADR-001's layout; a dead large object costs a copying collector nothing): a
large survivor is copied at its first and second survival like any other, Z1 counts the young
survivors' words in objects over 64 Ki words, and allocating such objects old is a later choice by
that count. No fixed space (M10's native integration; H0's PINNED bit exists). No object table. No
collection in the idle loop by default (question 8).

### B. The store barrier's contract (item 2; D101)

**B.1 The store site, and every path that must pass it.** The site is one function in `mt-heap`,
called by the three physical stores of an oop slot, the place ADR-030A F.1 named and where the
census already counts (WS-P8.1a): `SharedHeap::set_slot`, `set_slot_seqcst`, and
`compare_exchange_slot` when it takes. Checked on main 7bac5608:

| Path | Reaches the site through | Note |
|---|---|---|
| The interpreter's stores: `write_slot` (`mt-authority`'s `barrier.rs`), `write_slot_trusted` and `rt_set_slot` (`mt-interp`'s `runtime.rs`), `write_temp` into a materialised `Context` | `set_slot` | A frame without a `Context` writes its own value stack, no heap slot |
| Primitives and the runtime's bookkeeping (`objects.rs`, `system.rs`, `structured.rs`, the actors', the ledger's) | `rt_set_slot` → `set_slot`, or `set_slot` directly | |
| The copying primitives (`shallow_copy`: slot by slot through `fill_slot`) | `set_slot` | No bulk oop copy exists in the runtime today |
| Shared locations: the versioned protocol (`shared.rs`'s `write_location`), shared cells, a commit's write-back (`tm.rs`) | `set_slot_seqcst` | `PointerBody::slots` writes orecs only, which are immediates |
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

**B.2 Its inputs.** The holder (a reference, already located by the accessor), the slot (index, or
the slot's virtual address), the old value (the word overwritten), the new value, and the worker's
context: its buffer and its mode word. The old value is read by the site only while a mode needs it
(B.6).

**B.3 The fast inline check.** For the young zone, after the store: **record when the new value is
a reference into the young zone and the holder is not in the young zone**; with A.2's numbering,
two shifts of offsets from `base` and two branches (by `SPACE_SHIFT + 1`, 43 today:
`(value − base) >> 43 ≠ 0` → done; `off >> 43 = 0` → done; else the out-of-line path). An
immediate whose bits fall in the young zone's range reaches the out-of-line path, which tests
`is_reference` first and returns. Everything else, an immediate, `nil`, an old value, a young
holder, returns inline. Which instruction sequence prices
lowest is Z2's reading (D.3); the predicate is the contract.

**B.4 The out-of-line path: what it may and may not do.**

- *May*: append one record to the worker's buffer, a fixed array of 1 024 words allocated when the
  worker attaches (ADR-030A F.5's size); hand a full buffer to the heap's list of full buffers and
  take an empty one from a fixed pool; when the pool is empty, set the heap's overflow flag, which
  makes the next collection a full one (A.3). A record names the holder; for a holder of more than
  256 slots, the copy's piece size, it names the slot as well, so that a minor collection reads one
  slot rather than a large array. Duplicates are allowed; the collection removes them.
- *May not*: allocate, on the Smalltalk heap or in Rust; reach a safepoint or poll; collect; wait
  for or take a lock a collection's leader can hold; call Smalltalk; unwind (a panic inside it
  aborts, ADR-032 A.3's policy); change the stored word. It runs inside a `NoAllocZone` (a
  rollback's) and on threads that hold only `&SharedHeap` (the versioned path, a commit's
  write-back), which reach the worker's buffer through a thread-local pointer (ADR-030A F.1's
  precedent). A store from a thread with no worker's buffer sets the overflow flag; Z1 counts such
  stores, none expected.
- *Draining*: the leader drains every worker's buffer inside the stop, as it reads the stopped
  workers' lent roots; a record is complete before its worker's next safepoint, since the site runs
  at the store.
- *The collection's side*: a minor collection drains every buffer, sorts and deduplicates the
  records, treats each as a root of its slot (or of the holder's slots), and leaves a record for
  every old slot that still refers into the young zone after it: an untenured young survivor
  referred to from an old holder, and a tenured object's slot that refers to an untenured one,
  which the copy records as it scans. A full collection drops every record and leaves the same.

**B.5 The range form, for bulk stores.** `before_range(holder, first, count)` before the first
store of a run of slots of one holder, and `after_range(holder, first, count)` after the last, mean
what the per-slot site would have meant for each slot: the pre-write half logs each old reference
while a marker's mode is on; the post-write half records the holder once if any slot of the range
now refers into the young zone and the holder is not young. Its users: a bulk copying primitive
(`replaceFrom:to:with:startingAt:` should one be added; compiled array copies), `become:` (M10),
which may instead run as a full collection's pass and record nothing; a rollback, which may call it
per holder or the per-slot site per entry (today's `replay_undo`, the range of one slot); the
image's load, one range over the loaded words, which records nothing because no young object exists
at load, the reason its cost is zero, asserted by a test (the remembered set empty after a load).

**B.6 One site, two checks.** The site holds both halves: the **post-write** young check above
(holder and new value), and a **pre-write** half for a concurrent marker (ADR-030A C.3: snapshot at
the beginning), which reads the old value and logs it while the worker's marking flag is set
(ADR-030A F.6 (a): one byte load and one branch, +0.037 ns a store on the spike). The marker's half
does not exist until a concurrent marker is built (parked, D93); the site keeps its place and its
inputs, so that the marker adds a body, not a site. A store in a young holder needs neither half
while marking allocates black (ADR-030A E.3).

**B.7 The out-of-line call's interface for compiled code.** Arguments the holder, the slot index
and the new value (the old value too when the pre-write half is on); the worker's context in the
register or thread-local the compiled code keeps it in; every register preserved but a documented
scratch set; no stack map needed, since it never reaches a safepoint (B.4).

**B.8 The no-op form shipped now, and the test that no store bypasses the site** (slice WS-Z0).

- *The no-op*: the site is an `#[inline(always)]` function whose whole body is behind features that
  ship in no build: `gc-census`'s store hook moves into it unchanged, and the bypass test's
  recorder (below) joins it. Default builds compile it to nothing: WS-P8.1a showed that hooks behind
  `#[cfg]` at these three accessors leave the default build's `__TEXT,__text` byte for byte main's
  (SHA-256 of `otool -t`'s dump 9107d897…), and WS-Z0 shows the same for its own build against its
  base, or reads G.3's guard rows at two layouts if it cannot.
- *The test* (a never-shipped feature, `barrier-verify`): the site records every store's holder and
  slot into the worker's buffer; at each collection the leader, before copying, compares every oop
  slot of every object that existed at the last collection's end (below the last copy's top) with
  the snapshot that collection left, and **fails on any slot whose word changed without a record**.
  It holds both halves' premises at once: a young check needs every store into an old holder seen,
  a snapshot marker every overwrite of an object older than its snapshot. Run by `scripts/check.sh`
  over the image suite under both executors and `MANYTALK_GC_STRESS` (a few hundred collections),
  with a seeded defect (a store that writes the word directly) that it must catch.
- *A hardening for the build, not for WS-Z0*: `PointerBody::slots`, the one public view of object
  words, becomes loads and the orec's operations only (ADR-030A F.1), so that a reference store
  outside the three accessors no longer compiles. Not in WS-Z0, whose shipped text must not move.

**B.9 What J0 takes from it.** The predicate (B.3) and the halves (B.6); the zone's bounds as
constants of the process (`base`, the young extent, one shift); the out-of-line call's interface
(B.7) and what it may not do (B.4); the range form for compiled bulk stores (B.5); every reference
store emitted through one code-generation helper (ADR-030A T's `emit_ref_store`), which compiles to
nothing while the shipped site is a no-op, so that a decision on zoning changes one helper; the
elisions allowed: a store into a holder the same compiled region allocated with no safepoint
between (its initialising stores), and a store of an immediate known as such, and no other without
§4.10's verified construction; the bypass test run with compiled code too.

**B.10 What the contract costs.** *As shipped now*: nothing, by construction and by the record
(B.8: the shipped text is the base's). *When a zone engages it* (derived from the spike's tight-loop
rows and the census's rates, labelled so; the interpreter's real cost is G.3's guard rows, Z3):
the inline check at about the spike's single-test forms, +0.13 to +0.17 ns a store, two of them at
most, on 0.8 to 2.3 million stores a second at the reference executor on rung 11 (WS-P8.0d): 0.1 to
0.8 ms a second, 0.01 to 0.08 %; a record at 2.0 ns for each store into a holder older than the last
collection, an upper bound, 0.013 ms a second on T3 to 1.8 ms on T4 (0.18 %); rung 10's one
old-to-young store an iteration, 6.25 to 6.56 × 10⁵ a second, about 1.4 ms a second (0.14 %). Under
a compiled mutator three times as fast (the engine plan's illustration, not a reading) each share
triples, to about 0.8 % at the most read here (T4: 0.26 % before). A young zone smaller than
today's collection spacing makes more holders old and more stores records: Z1 counts them at the
zones' own spacing.

### C. The obligations, checked against the code (item 3)

**C.1 Transactions** (ADR-019, ADR-020; `alloc.rs`, `transactions.rs`).

- *Never tenure an open attempt's objects* (the default, question 6). Checked: `discard_attempt`
  marks a label's chunks so that "the next collection drops their objects and clears any reference
  to them to `nil`"; with every labelled chunk young, the next minor collection does, as the next
  collection does today. `Attempt::owns` tests an oop against its label's ranges, read again when
  `attempt_stamp` changes (a collection among the causes): the ranges stay the young zone's, as few
  as ADR-032 A.4 keeps them. A tenured labelled object would leave its label's discard to the next
  full collection and put the label's ranges in two zones. Cost: a long attempt's survivors are
  copied at every minor collection while it is open; Z3 reads ADR-032 G.2's `shapes` row (a
  thousand attempts held at a checkpoint, one attempt's large graph) under zones.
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
  the policy of its tag decides (B.2's tags, unchanged); an old ephemeron reached by a record enters
  the fixpoint, deferred by a young key not yet copied and scanned at once by an old key. An old
  object counts as reached, so a young referent reached only from dead old objects survives until a
  full collection (floating garbage, labelled so in Z1's counts).
- *A full collection*: as today.
- *The runtime's ephemeron roots* (the idle actors, D.4): an old `ActorReference` is reached in a
  minor collection, so an idle unreached actor whose reference was tenured is reclaimed at a full
  collection, which the actor table's own collection when full is (C.3).
- *The symbol table* is weak at full collections only (A.6); its diagnostics count Symbols dropped
  there.

**C.3 Requested collections stay full** (question 9). `RuntimeDiagnostics collectGarbage`, the
test runner's collection, the actor table's (ADR-023 D.4), GC stress and the save are full
collections, so ADR-023's tests, the runner and `collectGarbage`'s meaning stay as they are. The
price: the suite's 128 requested collections of its 147 (WS-P8.0d) copy the image as today; S's
own pause share moves little under zones, and D's statements say so. GC stress gains a minor form
(`MANYTALK_GC_STRESS_MINOR`) so that the tests exercise both kinds.

**C.4 Determinism** (ADR-032 C.1). Minor collections fall at exact counts of the words carved (the
young from-space's top less the last copy's): N_Y in stage T, E's budget in stage I, under E.7's
counts at the reference executor; a full collection falls where the minor collection before it left
the old zone past its threshold in counted words; both at any thread count. Tenuring follows
survivals (A.4), never time or space pressure; which weak referents and ephemerons are cleared
follows the sequence of collections and reachability, both fixed by the program and the seed.
ADR-032 C.3's determinism test (its notes of WS-R1P.1 and WS-R1P.3) extends to the kind of each
collection, the words tenured and the records taken.

**C.5 The `IdTable`, the symbol table, the method cache, the tag census.** One `IdTable` per zone
(A.6): a minor collection rewrites the young table's moved keys and drops its dead ones, the old
table untouched but for the tenured entries it receives; IDs are still issued once (ADR-001). The
symbol table: A.6 and C.2. The method cache: A.6; its direct-mapped index reads the selector's
address (`MethodCache::index`), so image selectors, which no minor collection moves, keep their
entries, and the layout conflicts WS-R1P.1 found move only with young selectors (a reading, not a
claim: Z3's `lookups`). The tag census at full collections only: `TagBudget`'s own documentation
already says a workload exhausts the budget "only by spending it between two full collections", so
the build requests a full collection when the available tags fall below a margin (a judgement,
2²⁰ tags) before `TagSpaceExhausted`.

**C.6 Level 0 and deferred references.** Deferred references never reach a heap slot (the
accessors assert it; ADR-029's heap slots were not built), so the site's filter treats the
deferred tag as no reference. A helper's deposit with no heap store (`Level0Slot.result` and
`shell`, ADR-031 C.4) is a Rust root, traced at every collection. The reference executor with a
Level 0 form copies at one thread (A.5).

**C.7 M10.** Public `become:` (§28.5) runs under a world stop, as a full collection's pass or
through the range form (B.5). Persisted non-quiescent images save after a full collection (A.7).
Debugger edit and restart touch frames, not zones.

### D. The evidence round (item 4; ADR-031's form)

**D.1 Fixed now, before any number** (ADR-031 L.1, L.2).

- *The counted samples*: D92's, rung 11's eight programs and rung 10's three heaps, their status
  recorded. *Read and reported beside them*, their status the owner's (question 4): rung 3's
  sliding window (1 024 B, windows of 1, 8 and 32 MiB, WS-P8.0b) and a `serve` soak (`manytalk
  serve` on a throw-away port, its tool-session requests, browse, evaluate and compile as the web
  tools' tests make them, replayed by a driver for ten minutes with sessions kept open; the driver
  is WS-Z1's, size S).
- *The definitions*: WS-P8.2's and ADR-032 G.1's for the longest pause and the share, with D94's
  question 14 (a cell with no loop collection is read for the pause number from a collection it
  requests after its loop, a full one). Each table shows minor and full collections apart: their
  counts, the loop's longest minor pause, the longest full pause.
- *The thresholds that move the round on* (the integrator's, the owner's to change, question 15):
  stage I is prototyped if on at least one counted sample the image's words are at least half the
  words copied at the median collection under the build's default (Z1); stage T if on at least one
  counted sample the words surviving their second collection at N_Y = 16 MiB are at most 20 % of
  the words carved, at the median interval (Z1).
  Neither: the round ends after Z1 and Z2, nothing but the no-op site ships, and the outcome
  recommends leaving zoning out.
- *The method*: ADR-031 J.4's (the measuring lock, the quiet-window protocol, medians of five, two
  layouts where builds are compared, each binary from a `git archive` with its SHA-256).

**D.2 Z1: counts in measuring builds** (slice WS-Z1, size M, untimed, release machine). In
`gc-log` and `gc-census`, never shipped:

- *A nursery's spacing without a nursery*: a measuring knob that places collections every N_Y words
  carved, whatever the live words, so that today's whole-heap collections fall where a young
  zone's minor collections would; N_Y ∈ {4, 16, 64} MiB (a judgement: a quarter of, equal to and
  four times the release machine's largest cache, 16 MiB as `Topology::cache_bytes` reads it).
- *Per collection*: the words copied from above the last copy's top over the words carved since
  (young survival at the first survival); the census's birth records keep a survival count, so the
  words that survive a second time give it at the second (stage T's rule); the image's share of the
  words copied (the census's `before` allocator, objects without a birth record); the words a minor
  collection would tenure; the young survivors' words in objects over 64 Ki words (A.9).
- *Per interval*: stores of a young value into an old holder (the census's `store` lines carry both
  kinds' ages), their distinct holders and slots (the remembered set's size and its duplicates), and
  per second of the mutator's own time; such stores by a thread with no worker's handle (B.4); old
  weak objects and ephemerons with young referents at each collection; and the young words a minor
  collection would keep only because it counts every old object reached (a second trace with every
  old object as a root, against the whole collection's): its floating garbage.
- *On*: the counted samples, rung 3 and the `serve` soak, at the reference executor and 15 workers,
  N_Y's three sizes. The census's J.3 test gains each new line, counted by hand first.

**D.3 Z2: the barrier's spike rows** (slice WS-Z2, size S). In `spikes/gc-barrier`, its form (tight
loops, `black_box`, layouts L0 and L1, medians of five): the **generational filter** (B.3's two
tests in their three states: the value not young, the holder young, and an old holder with a young
value, recorded with the hand-in amortised); a **conditional card mark** (the same filter, then a
card byte store, cards of 512 bytes); the **per-worker record** of B.4 (holder alone, holder and
slot); the **combined site** (the filter and the marking flag clear, B.6); an unconditional card
mark for scale, as the fence and the CAS were. A shape with k threads storing into neighbouring
holders (k = 1, 4, 15 on the release machine; 1, 8, 32, 63 on x86-64) reads what card bytes cost
when cores share their lines and what per-worker records do not. **On arm64** (the release machine,
one hold) **and x86-64** (one of the owner's machines, told a day ahead, about an hour, binaries
built there from the archive).

**D.4 Z3: a prototype on a branch that never merges** (slices WS-Z3a, size M to L; WS-Z3b, size M;
the readings WS-Z3r, size M; release machine; Windows compiles with zoning off).

- *WS-Z3a, stage I*: A.2's numbering, the site engaged (B.3, B.4), minor and full collections
  (A.3), A.6's restricted steps, A.7's save and load, A.8's young budget and old rule, C's
  obligations; its correctness: the image suite under both executors, GC stress in both forms,
  `barrier-verify`, ADR-032 G.4's oracle comparison (every full collection against `Copier`), the
  determinism test of C.4, the stage gates at 300 seeds.
- *WS-Z3b, stage T*: A.4's tenuring at the second survival, the first survival as a row.
- *WS-Z3r, the readings*, each against the base (main at 0.4.0) in the same rounds, at the build's
  default (the count-up, the rule) and both executors, stage T's N_Y over {4, 16, 64} MiB:
  - per counted sample: the longest pause and the share (D92), minor and full apart;
  - **§34.4's baseline** at two layouts (D100): `tools/baseline_check.py`'s section re-measured on
    the prototype, its categories, the two ratified numbers and D38's check, each row beside its
    base's;
  - **ADR-032 G.3's guard rows** at two layouts (`platform_costs --only interp`, `tx_costs --only
    plain`, the reference suite, `family_costs --only scaling` at 1 and 15 workers, the attempt
    rows), and G.2's `shapes`;
  - **memory**: each zone's touched pages at their peak and the total, against the base's;
  - the method cache's lookups per collection (the census's `lookups`), the minor collection's
    serial steps (`gc-log`'s `ParLog`), and on the `serve` soak a row that collects when every
    worker is idle (question 8).

**D.5 The outcome's form.** A statement per sample: what stage I and stage T each change in the
longest pause (the counted number and the loop's), the share, §34.4's rows and memory. Then a
recommendation, and the owner decides (D100: no pass mark). **The integrator recommends building**
a stage when (i) on at least one counted sample its share or its loop's longest pause improves by
more than that sample's run-to-run spread, (ii) on no counted sample a D92 number worsens beyond
its spread, (iii) every §34.4 row at both layouts lies within its layout range (ADR-026 A.1's
reshuffle) or better, and (iv) every correctness check of D.4 passes. **The integrator recommends
leaving it out** when (i) fails, or (iv) fails, or a check of the release gate (D39's, which bind
already) would fail where its base passes. Between them, a gain with a §34.4 row beyond its layout
range, the integrator makes no recommendation: the gain and the cost per row are stated, with the
barrier's share tripled as the engine plan's illustration of a compiled mutator (D100's "impact").

**D.6 What the record lets one expect** (derived, labelled so; Z1 and Z3 decide).

- *Rung 11*: each threshold collection loses the image's 12.4 MiB copy, most of a pause of about
  1 ms at 15 threads; S's 128 requested collections stay full (C.3). Every program already passes
  D92 (WS-P8.2), so the statement will be about the share and the processor time.
- *Rung 10*: 36 million words of old garbage over the loop (2 000 000 replaced `Array`s of 18 words)
  against the old zone's floor B ≥ L of 19.4, 72.5 and 143.3 million words: at least one full
  collection in the loop at 128 MiB, none at 512 MiB and 1 GiB, the rest minor collections of the
  young survivors (about 12 % of the words carved, 18 of 148) and one record an iteration. So the
  loop's own longest pause falls, while the counted pause number, read by D94's question 14 from the
  full collection the sample requests, stays the whole copy's (38.4 ms at 1 GiB, 15 threads,
  WS-P8.5): zoning lowers the share and the processor time, not the counted pause. All of this is
  stage T's (the setup's requested collection tenures the retained heap, A.4); in stage I the
  retained heap stays young and every minor collection copies it, as today's collections do.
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
merged.

**E.3 The old zone: the copy, kept.** It needs twice the old zone's live words while it copies; on
the counted samples the largest old zone is about 1.1 GiB (rung 10 at 1 GiB) against a release
machine ceiling of 32 GiB (ADR-032 E.8). Sliding compaction (a mark bitmap, offsets by prefix sums;
no second space, the layout the same at any thread count) is designed only when a counted sample's
old zone reaches a quarter of the ceiling (question 7). Z3 reads the old zone's live words and
memory per sample.

**E.4 Parallel marking as the common base**: not in this round. It is the base of sliding
compaction (E.3) and of a concurrent marker (E.5), and is designed when either's trigger fires.

**E.5 Concurrency, and a concurrent compactor last, only on a reading.** Parked by D93 with
ADR-030, ADR-030A and ADR-031's readings, reopened "if heaps grow well beyond the counted ones or
the numbers tighten". Under zones only full collections would need it, and the site's pre-write
half (B.6) is its barrier's place. The reading that makes D93's condition a number, the largest
live heap whose full copy stays under 50 ms at the count-up's knee on each machine, comes from
ADR-032 G.1's `heap` rows at the knee; this record asks it of WS-P9.2. A concurrent compactor's
load barrier (ADR-030A I: +0.069 to +0.147 ns on every physical access, +4.9 ns translated) comes
after a marker and only on its own reading.

**E.6 What zoning does to compaction.** The young zone compacts by copying at every minor
collection; the old zone compacts at full collections, which are rarer as tenured garbage is; so
the cost of compaction moves to where the old zone's growth puts it, and the case for a concurrent
compactor recedes further.

### F. The order, the slices and the machines (item 6)

The round starts after release 0.4.0 (WS-P9.1, WS-P9.2, WS-H of ADR-032 H) and ends before J0
(D99). WS-Z0 ships; everything else is measuring builds, a spike and a branch.

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-Z0 | The store site, a no-op (B.8): the census's hook moved into it, `barrier-verify` and its test in `scripts/check.sh`, the shipped text compared with its base | S | 0.4.0 | Release machine |
| WS-Z1 | Counts (D.2): the nursery knob, survival, the image's share, old-to-young stores and their holders, old weak objects and ephemerons, the `serve` driver; J.3's hand counts | M | WS-Z0 | Release machine, untimed |
| WS-Z2 | The spike rows (D.3) | S | any time after 0.4.0 | Release machine (one hold); one of the owner's x86-64 machines (about an hour, told a day ahead) |
| WS-Z3a | Stage I on a branch (D.4) | M to L | WS-Z0; WS-Z1's stage-I threshold met | Release machine |
| WS-Z3b | Stage T on the same branch | M | WS-Z3a; WS-Z1's stage-T threshold met | Release machine |
| WS-Z3r | Z3's readings (D.4), in holds | M | WS-Z3a (stage I), WS-Z3b (stage T) | Release machine |
| WS-Z4 | The outcome (D.5): statements per sample, the recommendation, this record's notes | S | WS-Z1 to WS-Z3r | none |

**The owner decides** after WS-Z4 (a decision row). Should zoning be built, its build is a set of
slices this record's amendment plans then (the zones on Windows' reservation arm, the
`PointerBody` hardening, per-worker roots if E.2 fires, the documents and the gates; about L); J0
follows its release. Should it not, the no-op site stays (D101) and J0 follows WS-Z4. The engine
plan's sections 5 and 6 are amended to this order in this record's branch.

## Consequences

- Before the owner's decision, the shipped runtime changes by one thing: the store site, compiled
  to nothing, and a test in `scripts/check.sh` that no store bypasses it. J0 has the contract it
  compiles.
- The owner gets per-sample statements of what an image zone and a young zone change, with their
  cost on §34.4's baseline and in memory, before any compiler bakes a barrier in; the counted pause
  number is expected to stay the full copy's (D.6), the share and processor time to fall.
- Requested collections stay full; image garbage, tenured garbage and old weak referents wait for
  a full collection (C.2, C.3), within ADR-023 A.4.
- Open attempts never tenure: their survivors are copied at every minor collection while open.
- No header bit, no image format or layout version change; `SPACE_STRIDE` unchanged, two more
  strides of numbering used.
- The concurrent collector stays parked; parallel marking and sliding compaction wait for
  triggers fixed here (E.3, E.4).
- The JIT's design round waits for this round: about M to L before J0 if the outcome is "leave
  out", plus a build of about L if it is "build".

## Amendments to earlier records (applied by the slices named)

- **[The engine plan](../engine-plan.md)**, sections 5 and 6: the order 0.4.0, then this round,
  then J0; R1P and the zoning round as steps; J0's input (this record's branch, 2026-11-13).
- **ADR-032**: A.1's row "Stores and loads … no collector barrier" becomes "the store site, a no-op
  (ADR-033 B.8)" (WS-Z0); G.2's and G.3's rows are read again by WS-Z3r (a note there, WS-Z3r).
  Should zoning be built: A.5's thread count per kind of collection, C.1 with minor and full
  collections and tenuring, E per zone (A.8), F item 2's flush per zone (the build).
- **ADR-031**: K row 4 gains WS-Z2's rows and K row 2's census WS-Z1's lines (notes, WS-Z1 and
  WS-Z2); an outcome note after the owner's decision (the integrator).
- **ADR-030A**: F.1's physical layer is this record's site and T's reference store its B.9 (a note,
  WS-Z0); status unchanged (parked, D93).
- **ADR-030**: S item 2 (the store test) superseded for stores by B (a note, WS-Z0; parked).
- Should zoning be built, by its slices: **ADR-001**'s notes of the semispaces (the zones'
  numbering, A.2; no header change); **ADR-011** A.2 (the shared heap's spaces, the remembered set's
  buffers in the worker's handle); **ADR-019** C (labelled objects never tenured, C.1); **ADR-023**
  D.1 and D.3 (minor collections, C.2); **ADR-005**'s note that an image is the old zone's chunks
  (format 1 unchanged); **ADR-022** J row 5 (the census at full collections, C.5);
  `docs/architecture.md`, `docs/development.md` (`MANYTALK_GC_STRESS_MINOR`), `README.md` and
  `CHANGELOG.md` with each slice.

## Open questions (the owner's; defaults apply until decided)

Questions 1 to 3 are decided: zoning measured before the JIT (D99), the store barrier's contract
before J1 (D101), no target and no tolerance but the impact on §34.4's baseline reported (D100).

4. **Do rung 3's sliding window and a `serve` soak count?** (D.1). *Recommended*: both are read and
   stated beside the counted samples on equal footing in WS-Z4's statements, as zoning's adverse
   and its long-running cases; D92's counted set is unchanged.
5. **May image garbage wait for a full collection, and what triggers one?** (A.3, C.2).
   *Recommended: yes*; the triggers of A.3: the old zone's threshold at a minor collection's end, a
   requested collection, an image save, the tag budget near its end, a remembered set's overflow,
   and a request a minor collection leaves unfit before `OutOfMemory`.
6. **Are an open attempt's objects never tenured?** (A.4, C.1). *Recommended: yes*: discard,
   `Attempt::owns` and the label's chunks stay in the young zone, at the price of copying a long
   attempt's survivors at every minor collection, which G.2's `shapes` row reads.
7. **The old zone: the copy or sliding compaction?** (E.3). *Recommended: the copy*, built and
   deterministic by accounting; sliding compaction designed only when a counted sample's old zone
   reaches a quarter of the ceiling.
8. **Collect when every worker is idle?** (A.9, D.4). *Recommended*: not by default; WS-Z3r reads it
   on the `serve` soak under the parallel executor (it reads time, so never under the reference
   executor), and WS-Z4 states it.
9. **Requested collections stay full?** (C.3). *Recommended: yes*, so that ADR-023's tests and
   `collectGarbage` keep their meaning; S's share moves little under zones.
10. **One old zone for the image and the tenured objects?** (A.1). *Recommended: yes*: one filter,
    one remembered set; a separate image zone (VisualWorks' perm) only when an application's image
    is large enough that its full copy matters, in a later record.
11. **Tenure at the second survival by address?** (A.4). *Recommended: yes*, the first survival
    read as a row; no age bits in the header.
12. **WS-Z0 right after 0.4.0, its test in `scripts/check.sh`?** (B.8). *Recommended: yes*: it
    ships nothing that executes and fixes the site J0 compiles.
13. **Z3 read on the release machine alone, x86-64 only for Z2's rows?** (D.3, D.4). *Recommended:
    yes* (D39 binds the release machine); a build, if decided, carries Windows and its gates.
14. **The record**: two words for a holder of more than 256 slots, one otherwise, duplicates
    removed by the collection, no header bit (B.4). *Recommended: yes*; Z1 counts the duplicates
    and Z2 prices both records.
15. **The round's thresholds** (D.1: half the copied words for stage I, 20 % young survival at
    16 MiB for stage T) **and the recommendation rule** (D.5). *Recommended: as written*, each a
    judgement the owner may change before Z1's numbers exist.
