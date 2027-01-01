# ADR-034: Sliding compaction: a parallel mark into a bitmap of live words, new addresses from prefix sums over regions and blocks, an in-place slide of the regions in dependency order with every reference rewritten in the same pass, one layout at any thread count; compaction where the copy cannot run, so that a ceiling no longer needs twice the live words

Status: Accepted as built (2026-11-20, the administrator's decision D129, at release 0.5.0 of
2026-11-21; proposed 2026-11-13; reviewed and revised the same day, the findings and their
resolution at the end; its questions decided by the administrator the same day, D104: all as
recommended).
Written by the administrator's decision D102 on ADR-033's question 7, which builds sliding
compaction whatever zoning's outcome, its interface with the zones being ADR-033 E.3. Documents
only; no code changed. Date: 2026-11-13.
Spec: §2.1, §28.4, §28.5, §29, §29.1, §34.4. ADR-001, -011, -019, -020, -023, -024, -027, -030,
-030A, -031, -032, -033; roadmap decisions D86, D92, D93, D94, D99, D102, D103; [the engine
plan](../archive/engine-plan.md).

## Context

**The administrator's words, verbatim.**

- D102 (2026-11-13), on ADR-033's question 7: "Re 7: we should build sliding compaction in any case
  as we do not know the memory constraints of real applications and effective --heap-limit
  settings."
- D102, on its question 15: "… there should not be a threshold a priori. This needs to be decided
  on metrics (i.e. what percentage would be a break-even between both concepts." Said of zoning;
  this record applies it wherever it would otherwise fix a threshold before a reading, and says
  where (B.6).
- D92 (2026-11-11): "I agree to the 50ms and the 5%." (per counted sample, the longest pause at
  most 50 ms and at most 5 % of elapsed in pauses), and "regarding the memory ceiling: a quarter of
  physical memory would be fine as a default, if --heap-limit can go beyond (which I understood is
  currently not the case)."
- 2026-11-11 22:43 (ADR-032's context): "parallel copying is likely very platform dependent as it
  will be memory bandwidth bound." D86 (2026-11-10): "In the end it is about weighting in
  synchronisation overhead against a stop-the-world."
- D99 (2026-11-13): "we should at least measure zoning to have a decision base and I think we need
  to do this before JIT as any decision on the GC will affect JIT."
- D103 (2026-11-13), the administrator: "Understood and agreed." — read by the integrator as making
  ADR-033 D.5's memory clause a reported metric, no criterion, on D102's principle. This record has
  no memory criterion either: memory is reported (E.1, E.5).

**What the record says** (each figure with its source).

- *The copy needs a second space.* A heap holds about twice its highest threshold, since a
  semispace's pages stay touched after a copy, so the threshold's bound is half the ceiling: 16 GiB
  of the release machine's default 32 GiB ceiling (128 GiB of memory; ADR-032 E.8). So
  `--heap-limit C` admits a live set below C/2, `--heap-fixed SIZE` reserves twice SIZE, and under
  Windows' `--zeroed-semispaces` the ceiling is 2 GiB and the threshold at most 1 GiB (E.8, and
  WS-R1P.3's notes). A request that does not fit after a collection is out of memory
  (`ResourceExhausted` under a lease, the fatal error in plain code; ADR-031 J.2). On Windows'
  reservation arm the copy commits its to-space ahead, a refusal being the process's out-of-memory
  report (`gc_par`'s module documentation).
- *The copy's pauses.* Rung 10's churn at 15 threads: about 6.7, 22.5 and 38.4 ms at 128 MiB,
  512 MiB and 1 GiB (19 359 525, 72 491 914 and 143 335 098 live words); at 8 threads the 1 GiB
  heap read 54.5 and 55.7 ms (WS-P8.5; ADR-032 D.2, E.6). One thread copies 0.309 to 0.345 ms per
  MB live on the release machine, 0.291 to 0.403 on the administrator's Linux machine (ADR-025 S3)
  and 0.34 to 0.44 on the administrator's Windows machine's heap arm (ADR-027's context). First
  touch costs 50.5, 178.2 and 207.3 µs per MiB on the three machines (ADR-025 S4).
- *The header has no room for forwarding beside it.* H0 and H1 are both full (ADR-001's table:
  the GC bits, branch, completion, ID, format, class and size; the identity hash and the ownership
  tag). The copy overlays a forwarding address on the from-space's H0 because that copy is
  abandoned; a slide must read its objects' headers until it moves them, so its forwarding lives
  in side tables. H0's GC mark (bit 0, `Header0::GC_MARK`, `mt-core`'s `header.rs`) has one user
  today, the ephemeron index, which marks a deferred key's from-space H0 and threads the key's
  waiters through its H1 (`ephemeron.rs`; the image's load refuses a saved mark): A.2 says what
  that means in place.
- *ADR-032 C.3 (c)* named this layout as an alternative to the copy: "a deterministic parallel
  layout, for instance survivors placed in from-space order after a parallel mark and a prefix
  sum", and did not recommend it in the copy's place ("a second pass over the live heap and a
  different locality"). Here it is built beside the copy, for memory.
- *ADR-033 E.3, the interface with the zones* (as amended by D102): it compacts the old zone, or
  the whole heap where there is one zone; the young zone always copies; it runs inside a full
  collection's stop, never in a minor one; at its end the old zone's live objects lie from the
  active semispace's base to its top, with no flip; B.4's postcondition holds when the stop ends.
- *ADR-030A I*, the parked concurrent compactor, needs forwarding side tables per block and a load
  barrier on every physical access (+0.069 to +0.147 ns with its flag clear, ADR-030A I.5;
  `spikes/gc-barrier/RESULTS.md`). Here objects move only in a stop: no load barrier, no store
  barrier, and the side tables die with the stop.

**Published techniques** (from the author's knowledge; nothing fetched; each detail marked where
it is recollection). The reviewer's report on two papers (2026-11-13, kept outside the repository,
section 5) names the first two.

- *Kermany and Petrank, the Compressor* (PLDI 2006), as recalled: a mark bit vector and an offset
  table over small blocks computed by a prefix sum, from which an object's new address follows in
  constant time with no forwarding word; one pass over the heap that moves each object and rewrites
  its references from the computed addresses; parallel by handing threads destination pages, which
  it fills in fresh virtual pages while unmapping the evacuated ones, its concurrent form using page
  protection. Whether it marks every live word or each object's first and last word, recollection
  does not settle.
- *Abuaiadh, Ossia, Petrank and Silbershtein* (OOPSLA 2004), as recalled: a parallel compaction
  over a mark bit vector and an offset table, the heap split into areas compacted in parallel at the
  price of a little space left between areas, references rewritten from the computed addresses. Its
  areas' exact rules are not recalled reliably.
- *HotSpot's parallel old-generation collector* (general knowledge, as recalled): a parallel mark
  into bitmaps; a summary that gives each region its destination by a prefix sum and leaves a dense
  prefix in place; a parallel compaction in which a region is overwritten only once the live data it
  held has been copied out, tracked by a count per region.

This record takes the bit vector and the offsets (the Compressor), the count per region
(HotSpot's), and an in-place slide rather than fresh pages: E.3 asks for no flip, and fresh pages
pay first touch (50.5 to 207.3 µs per MiB above) where the active semispace's pages are touched
already.

**What this record is.** The design of D102's build, reviewed before the administrator answers its
questions, then built by the slices of F. Nothing here adds a barrier, a header bit or a level;
the image format (1), the bytecode (2) and the runtime layout (10) are unchanged.

## Decision

### A. The algorithm (item 1)

**A.1 One stop, four phases.** A compacting collection is a full collection in the same round of
the handshake (`Heap::lead`): the same world stop, the same seats, stopped workers and copy
threads (ADR-032 B), the same job slot and phase termination (A.3: private stacks, donation
deques, the busy word), and ADR-032 D.4's thread count per collection, min(knee, ⌊L ÷ V₀⌋). The
observer (ADR-032 D.5) compares copies alone with the count-up.

| Phase | Work | Threads | What it writes into the heap |
|---|---|---|---|
| Mark | the roots' first visit (A.5), the scan, the ephemeron roots, the weak policy, the ephemerons' fixpoint; then the symbol table and the weak pass | the job's phases; the serial steps on the leader | slots cleared to `nil`: weak, discarded, dropped Symbols (A.6) |
| Summary | per region its live words and block offsets, its destination by a prefix sum, its dependencies | parallel over regions, a scan of the region totals | nothing (side tables) |
| Slide | the roots' second visit, the `IdTable` rekeyed, the chunk table rebuilt (leader); the regions slid in dependency order, every reference slot rewritten | the leader's steps, then the job | every live object above the dense prefix moved; every reference slot rewritten |
| Install | the top, the threshold (E's rule), the ephemeron roots settled, the census, the statistics; the bitmap cleared between rounds | the leader; copy thread 0 after the round | nothing |

**A.2 Marking: in parallel, on ADR-032's job, into a bitmap of live words.**

- *The bitmap.* One bit per word of the active semispace's carved range (`0..top`), 1/64 of it.
  A thread claims an object by an atomic or of the bit of its first word (H0). The thread that set
  it settles the object's header (the next item), then scans it at once or pushes it; whoever scans
  it sets the bits of its other words (an atomic or on each bitmap word it shares with a neighbour,
  a store on words wholly inside it) and visits its slots. Every object has at least two words (H0
  and H1), so H0's bit set and H1's clear means claimed and not yet scanned.
- *The header settled at the claim* (the review's B1). The copy's ephemeron index marks a deferred
  key's H0 with the GC mark and threads the key's waiters through its H1, the true H1 saved aside
  (`EphemeronIndex::defer`); the copy writes the saved H1 into the to-space and drops the from-space
  with its marks (`Job::fwd`). In place, a surviving key would keep a wrong identity hash and
  ownership tag, which the census and the weak policy read, and the next collection would meet a
  stale mark. So the thread that claims an object whose H0 carries the GC mark releases its waiters
  (`EphemeronIndex::release`, under the index's mutex as in the copy), writes the saved H1 back in
  place and clears the mark, before anything scans the object or reads its tag. The released waiters
  go to a list of the thread's own, never to the bounded stack below, so none is lost, and the
  thread stays busy until that list is empty, as the copy's lane keeps its `released` (`gc_par`; the
  re-check's N6). Deferral runs in the leader's serial steps between phases, as in the copy, while
  no thread claims.
- *A reference's visit.* Its target's bit set: nothing more. Clear: the visitor reads the target's
  H0; a forwarding header with address 0 marks a discarded chunk's object (written before the phase
  starts, as the copy writes it, `copy_parallel`), and the slot is cleared to `nil` (§28.4) — a heap
  slot; a root is left for the rewrite visit to clear (A.5) —; otherwise it claims. A deferred key's
  GC mark is not a forwarding header, so it reads as a key to claim. So a reference costs a bitmap
  load where the copy's costs a header load and, at the first visit, a compare-and-swap.
- *Work.* The copy's: private stacks, donation deques, pieces of 256 slots of a large pointer
  object, a phase's end by the busy word (ADR-032 A.3, `gc_par`). The copy's work is implicit in
  its to-space (Cheney's frontier); marking keeps it on a stack, so each thread's stack is bounded
  (64 Ki items, 1 MiB; a judgement). A push past the bound leaves a whole object claimed and
  unpushed. A piece of a large object is never left so, since the object's scanner set all its
  bits, H1's among them, when its scan began, and no rescan would find it (the review's M2): when
  the stack is full the thread scans the piece at once, which pushes nothing of its own. A phase
  that overflowed is followed by a rescan over the bitmap's regions that scans every claimed,
  unscanned object (found by walking each run of set bits by its headers), repeated until none
  overflows. The rescans are counted (E.2's `shapes`, a long chain).
- *A region's first object.* The scanner of an object writes the object's end into the record of
  every region whose start lies inside it, every such region of a large object included (the
  review's m1), so the summary knows where each region's first object starts without reading a
  header.
- *Weak references, ephemerons, the symbol table, the census* (ADR-023 B.2, D.1, D.3, D.4; ADR-022
  J row 5): as the copy, "copied" read as "marked". The weak policy is decided once the roots are
  traced, and strong weak objects are traced. The fixpoint's index is the copy's
  (`EphemeronIndex`, by word index; nothing moves while marking), a key's state read from its bit
  (`key_state`: reached when set or a value, discarded, pending), its marks undone at the claim as
  above; what is still deferred when the fixpoint ends is taken by the keys whose bit is clear,
  never by the H0 mark (`drain`). The symbol table's array is marked with its slots untraced and
  settled after the fixpoint (`settle_symbols`: a Symbol survives when its bit is set; the
  survivors move down the array in byte order, `SIZE` lowered, old addresses kept for the slide to
  rewrite). The weak pass clears unmarked referents to `nil` in place. The census takes each
  scanned object's H1 tag, settled at its claim. *Amended 2026-12-22 (ADR-038 B, H (d); slices
  WS-S1 and WS-S3):* the hashed table's survivors stay where they are, a dropped Symbol leaving a
  tombstone, and over a large table the pass is a phase of the job after the marking's last one,
  the threads sharing the array's slots (`gc::SymbolPass`).
- *So when marking ends*, every reference slot of every marked object refers to a marked object
  (the heap verifier checks it before the slide in test builds, E.4).

**A.3 New addresses from prefix sums: no forwarding word.**

- *Regions and blocks.* A region is 2 048 words (16 KiB: the release machine's page, four of
  x86-64's; a judgement, read at 512 and 8 192 words by E.2); a block is 64 words, one bitmap word.
- *The summary* gives each region its live words (popcounts), each block the live words before it
  within its region (16 bits), and each region its destination D(r), the live words below its start
  (an exclusive prefix sum over the regions: per-thread sums over ranges, a scan of the ranges'
  totals on the leader, the regions' values filled in parallel).
- *The new index* of a word A in block b of region r: **new(A) = D(r) + offset(b) + popcount(bits
  of b below A)**. Defined for every word; an object's new index when A is its first word. Three
  loads and a popcount from tables about 1/45 the heap's size; nothing reads the object, so a
  reference is rewritten whether its target has moved or not (the Compressor's property).
- *Memory* (derived): per region 256 bytes of bitmap, 64 bytes of block offsets and about 40 bytes
  of record (its destination, its first object, its dependency count and the range it unblocks,
  A.4): 360 bytes per 16 KiB, **2.2 % of the carved words**; 22.5 MiB for a 1 GiB heap, 360 MiB at
  the release machine's 16 GiB bound. They live beside the heap, one allocation sized for the
  semispace's reservation and touched as far as the carved words (C.4). The copy's price for the
  same is a second semispace of at least the live words.
- *A guard*: new() asserts that its argument's bit is set wherever it rewrites a root (A.5).
- *Amended 2026-11-21 (the administrator's decision D132; slice WS-RC6), as built.* **The record is
  32 bytes**: its destination, its first objects' start, its count, the range it unblocks, its
  first object and its shadow state (A.4's amendment); the range it waits for is no longer kept,
  the plan being one sweep. So **the tables are 352 bytes per region** — 256 of bitmap, 64 of
  block offsets, 32 of record —, about 2.15 % of the carved words, and **the shadow pool lies
  beside them**, a fourth table sized by the heap's copy threads, not by its words (A.4's
  amendment): made, taken up, committed, counted and given back with the tables, and reserved by
  C′ (C.1's amendment). *As first built the record's 8 bytes were the pool's, one word per region;
  the independent review's M1 and the integrator's ruling on it sized the pool by threads
  instead, the same day.*

**A.4 The slide: regions moved in dependency order, each object's references rewritten in the same
pass.**

- *A region's slide* takes the objects whose first word lies in region s, in address order (after
  each object's end the next set bit starts the next), reads each header where the object lies,
  moves the object to new(A) (an overlapping move, its destination never above its source), then
  rewrites each of its reference slots that points into the compacted range to new(target). With
  first(s) the first object starting at or after the region's start, its read range is R(s) =
  [first(s), first(s + 1)), empty where no object starts in s, and its write range W(s) =
  [new(first(s)), new(first(s + 1))). The read ranges tile the carved words, and new(x) ≤ x.
- *The hazard and its order.* W(s) can overlap the read ranges of s and of regions below it. Its
  own is safe in address order (each object's destination at or below its source, the objects
  before it read already). A lower region's must have been read first: s waits for every region s'
  < s whose read range meets W(s) and holds an object — a contiguous range, of a few regions
  unless a large object starting in s makes W(s) long, since W(s) holds the live words of the
  objects starting in s. And no slide of a region below s ever writes into R(s), since W(s') lies
  below first(s' + 1) ≤ first(s).
- *The counts.* The summary gives each region the number of regions it waits for and the range of
  regions it unblocks (two sweeps over the region records). A thread that finishes a slide lowers
  the counts of the regions it unblocks and pushes those that reach zero onto its own stack, as
  work the job donates and steals like any other; the regions that wait for none are the first
  work. The phase ends by the busy word, and every region has slid (asserted). A model check covers
  it (E.4).
- *One thread* slides in ascending order, each region's waits done already: the plain sliding
  compaction, and the same layout (A.8).
- *The dense prefix.* The regions below the first dead word have new(x) = x: their slides move
  nothing and only rewrite slots, they wait for none, and no slide writes into them. The prefix is
  exact; a prefix that leaves dead words in place to move less is a choice by readings (B.6).
- *A large object* moves whole in its first region's slide; its slots are then rewritten in pieces
  of 256 slots pushed as work. The words it lands on are that slide's alone: no other object
  starts inside it.
- *Chunk tails* (the words between a chunk's top and its end: the copy's tails, abandoned TLABs')
  are dead words like garbage. The first compaction after copies removes them; later ones meet only
  what died since.
- *The parallelism the order allows* (derived from a model of uniformly scattered garbage at live
  fraction f, labelled so): the longest chain of waits is about (1 + ln(n(1 − f))) ÷ (1 − f)
  regions for n regions. For a 1 GiB carved range (n = 65 536): at f = 0.88, rung 10's retained
  heap when its budget is the floor (18 of 148 words survive an iteration, ADR-033's context),
  about 83 regions, 1.3 MiB slid in sequence; at f = 0.99 about 750 (12 MiB), the slide at most
  about 87 times one thread's; at f = 0.999 about 5 200 (81 MiB), at most about 13. Garbage near
  the top, the young garbage of most programs, leaves a long dense prefix and short chains.
  Rung 10's is not of that kind: each replaced `Array` lies anywhere in the retained heap, so its
  dense prefix is near zero and nearly every live word slides (the review's m3).
  HotSpot's answer (recollection) is a dense prefix that leaves some garbage in place; here that is
  B.6's choice by readings, and E.2's `compact` row reads chains on clustered and on scattered
  garbage.

*Amended 2026-11-21 (the administrator's decision D132, "Build shadow slides (Recommended)"; slice
WS-RC6), as built: **shadow slides**, every chain of waits bounded at a cap.*

- *Why* (WS-RC5's notes below, D131): W(s) starts δ(s) words below first(s), δ(s) the dead words
  below s, and while δ(s) is under two regions' words s waits for s − 1, so a large live run with
  little garbage below it waits in one chain and slides near one thread's rate: chains of up to
  35 456 regions, 159 to 282 ms on the x86-64 machines. The model above, which reads the heap's f,
  does not see it.
- *The plan is one sweep* (`compact::plan_slides`). As it sets each region's waits it sets the
  ranges each region unblocks as its two pointers pass them — a region's range begins at the
  first region whose waits end past it and ends at the first whose waits begin past it, the
  former second sweep — and computes **the region's chain**, one more than the longest of the
  regions it waits for (a monotone deque over the window; linear).
- *The cut.* **A region whose chain would pass the cap k = 256 regions becomes a shadow**
  (`compact::SHADOW_CAP`) where it waits for some region and its write range is at most two
  regions' words, a buffer's, so that a large object's region never does. A shadow's chain is one
  for the regions above it, so every chain of the plan is at most k + 1, its copy back the last of
  it, where shadowable regions follow one another, and a few more where large objects' regions
  stand between: WS-RC5's prototype read k + 1 and k + 2.
- *A shadow's slide* reads its read range R(s) as a slide does and writes its objects into a buffer
  of its own, W(s)'s start at the buffer's, each reference slot of an object within a piece
  rewritten there: it writes nothing of the heap, so it waits for none. It then lowers the counts
  of the regions it unblocks, which waited for its read alone.
- *Its copy back* is work these waits gate: once every region whose read range meets W(s) has
  read it, the buffer's words are copied into W(s), the slots of an object past a piece rewritten
  there in pieces pushed as work, as a large object's are, and the buffer goes back to the pool.
  Nothing waits for a copy back: no other slide reads or writes W(s) once its waits are done.
- *The join* is the region's shadow state (`Region::shadow`: planned, taken, slid, ready, in place,
  copied): whichever of its slide's end and its waits' end comes second pushes the copy back, each
  one compare-and-swap.
- *The pool* (the integrator's ruling on the independent review's M1): a table beside the side
  tables (A.3's amendment) of **one buffer of two regions' words for each copy thread the heap
  may run with — the start's count or the most a run-time setting takes (the processors less
  one), whichever is more (the integrator's ruling on the re-check's m1) —, at most a 128th of its
  memory** — the ceiling, else the fixed heap, else the reservation — (`compact::shadow_buffers`,
  `HeapConfig::shadow_pool_words`; none below 4 MiB, whose compactions cannot have a
  chain past the cap); a compaction lends min(its copy threads, the pool's buffers, its planned
  shadows). **Buffers are taken again**: a thread takes a shadow only when it has no other work,
  the lowest first, with a free buffer, and returns the buffer at the copy back. **A would-be
  shadow without a buffer waits as before**: where its waits end before a thread takes it, it
  slides in place, as without shadows. The pool's memory counts against the ceiling as the
  tables' do — made, taken up, committed, counted and given back with them —, and C′ reserves it
  (C.1's amendment).
- **The bound is on the run, with the pool sized by threads.** The cap bounds the plan's chain,
  which counts no buffer; but a buffer is held from its shadow's take to its copy back, which
  waits about k regions for the segment below, so a shadow that finds no buffer free waits for a
  copy back: with B buffers only about B + 1 segments slide at once, and **the run's chain** — the
  chain of waits the run met, a shadow's slide one more than the copy back that returned its
  buffer (`gc-log`'s `chain_run=`) — is about max(n ÷ T, n ÷ (B + 1)) + k for n regions slid at
  T threads (the review read 530 of 1 040 regions at one buffer, and 2 120, 1 542, 1 028 and 514
  of 4 160 at 15 threads with 1, 2, 4 and 16 buffers, the plan's chain 257 in each). With a buffer
  for each copy thread it is about n ÷ T + k: 4 160 regions read 1 093 at 4 threads and 514 at 15.
- *What the cut does not reach* (the review's m1): **a region whose write range passes two
  regions, a large object's, is never shadowed**, so a run of such regions still waits in one
  chain, one region for each object. Each step moves one object of more than 4 096 words whole,
  its slots rewritten in pieces off the chain, so the time along it is at most those objects'
  words at one thread's copy rate. No cheap bound was found: moving the object in pieces in
  parallel overlaps its own unread words wherever it moves down less than its size, as in a
  near-whole slide; a buffer as large as the object would cut it, at the object's words. Recorded,
  not built.
- *The invariants.* **No write into an unread range**: a shadow writes the heap only at its copy
  back, after A.4's waits, and its buffer is its own from its take to its copy back. **One
  thread's order and A.8's layout**: one thread takes a shadow only once it has no other work, by
  when every shadow's waits are done, so it slides each in place in A.4's order and never takes a
  buffer; at any thread count every object still lands at new(A), so the layout is A.8's word for
  word. **Every region slides once**, into its buffer or in place, and **every shadow taken is
  copied back before the phase ends**: both asserted in every build; in the test builds every
  shadow ends copied back or in place and every buffer is back in the pool.
- *The phase's end* stays the busy word's: a thread never goes idle while it could take a shadow
  with a free buffer, and where every buffer is held the lowest holder's waits depend on regions
  below it alone, every shadow below it taken or slid in place, so some thread is busy until that
  holder's copy back returns its buffer.
- *Planned against run*: `chain=` reads the plan's chain, at most about k + 2; `chain_run=` the
  run's, the measure of the slide's waits (the test and `gc-log` builds keep a depth for each
  region and buffer: `compact::Run`).
- *The cost*: the words a shadow takes into a buffer are copied twice (0.01 to 1.07 M words of a
  compaction at k = 256 in WS-RC5's what-ifs), and a shadow is two items of work.

*The passes priced against the copy's one* (ADR-032 A.3, A.4; the words per live word derived,
the times a judgement until E.2 reads them):

| | The copy | The compaction |
|---|---|---|
| Trace | each live object read from the from-space, written to the to-space, its slots read again when scanned; each reference reads its target's header and claims it by a compare-and-swap | each live object's header and slots read; each reference loads its target's bit from a bitmap 1/64 the heap's size and claims it by an atomic or; nothing written but cleared slots |
| Summary | none | the bitmap read once; the region and block tables written |
| Move and rewrite | (in the trace) | each live object above the dense prefix read and written once, in address order; each reference slot of every live object rewritten from three table loads and a popcount |
| Roots | visited once | visited twice (A.5) |
| Words of the heap read and written per live word | about three: read, written, read when scanned | about three: read when marked, read and written when slid (fewer in the dense prefix), but in two passes, so a heap larger than the caches is fetched twice |
| Memory beyond the live words | the to-space: the live words and the tails | the side tables: 2.2 % of the carved words |

*A judgement, for E.2 to read*: about one to two times the copy's pause at the same thread count
where the garbage lies near the top, more where it is scattered at high live fractions (the
chains above). For the 1 GiB churn at 15 threads that is about 38 to 77 ms against the copy's
38.4 ms, and since its garbage is scattered the upper half, past D92's 50 ms, is what to expect
there. Whether the slide, a stream of moves, meets the memory
bandwidth sooner than the copy on the x86-64 machines (ADR-032 D.2: past one L3 slice's link from
about 10 to 15 copying threads) is E.3's reading.

**A.5 The roots, visited twice.**

- *The protocol.* The copy visits each root once and rewrites it (`Roots::trace`; "a holder traced
  twice is a bug", `SharedHeap::copy`'s documentation). A compaction visits every root twice in its
  stop: in the mark phase with a visitor that marks and leaves the oop as it is, and in the slide
  phase with one that rewrites it to new(oop). Every implementor of `Roots` must give the same
  locations in the same order in both visits: the heap's own (`nil`, the image root, the class
  table), the lent roots (`WorkerSlot::trace_lent`), and the runtime's, among them `Interpreter`,
  `Process`, `AuthorityTables`, the logs and frozen sets of `tm.rs`, `Values`, the builder's and the
  live compiler's roots and the primitives' pairs (`crates/*/src`, about twenty implementors).
  WS-RC0 checks each and states the contract in the trait's rustdoc.
- *The thread-local contexts* are open in both visits: `weak::begin_reports` and
  `ephemeron::begin_naming`, so that a holder of ephemeron roots names its pairs and visits none of
  their locations in either visit (ADR-023 D.4; `EphemeronRoots::open`); the second visit's
  reports and namings are dropped and the first's used; the named pairs are settled after the slide
  with their oops rewritten (`EphemeronRootTable::settle`). `Interpreter::trace` empties the method
  and operation caches in each visit, which changes nothing.
- *The hazard, and the check* (the review's M3 and the re-check's N1 and N2; the integrator's
  rulings). A location visited twice in the second visit would be rewritten twice, to new(new(x));
  one skipped there would keep its old address; a holder whose locations depend on what the first
  visit did would give two sets. The copy's from-space check catches only its own double visit,
  new()'s assertion sees only the roots visited, and the heap verifier only heap slots.
- *One mapping, in the rewrite visit.* **The mark visit's visitor writes nothing back**: it marks,
  and with two zones copies a young root's target (D.1), but leaves every word as it was handed, a
  root into a discarded chunk included. **The rewrite visit's visitor maps each oop once**: a
  target whose H0 is a forwarding header with address 0, a discarded chunk's object, becomes `nil`
  (counted in `discarded_refs_cleared`, as the copy's `fwd` counts it); a young from-space oop
  becomes its forwarding header's address; an oop in the compacted range becomes new(oop), its bit
  asserted, in release builds too (roots are thousands, not millions); anything else stays. Every
  header it reads is still in place, since it runs before the slides start (below) and the young
  from-space is reset only at the stop's end. *Argued against the other choice*, holders writing
  back in the mark visit what its visitor leaves: then a holder that rebuilds a table keyed by
  oops would rebuild it in both visits, and a hash table rebuilt from other keys need not iterate
  in the same order the second time — `World`'s `resized`, rebuilt by value through a local
  (`mt-interp`'s `lib.rs`) — so a sound holder's records would differ; one mapping keeps every
  holder a plain visitor in the mark visit and the zones' and discarded chunks' cases in `mt-heap`
  once. A holder that rebuilds a structure keyed by oops, as `World` does, rebuilds it in the
  rewrite visit alone, `Roots` being told its visit (WS-RC0).
- *The records.* **Each visit records the oops it is handed, in order, and the two records must be
  equal**; with the mapping above the first visit's handed and left values are the same. A location
  skipped, repeated or added in either visit makes them differ, a repeat in the second visit handing
  its mapped value the second time. A location is known by its place in that order, not by its
  address, since some holders hand a temporary (`World`'s, above). Every build keeps each visit's
  count and an order-sensitive digest and aborts on a difference (A.9); the test builds keep the
  records and name the first difference. **In the test builds a third visit**, read-only, after the
  rewrite, hands oops that must equal the rewrite's mapping of the first record, element by
  element: a holder that dropped what the rewrite wrote, as a `World` that skipped its rebuild
  would, is found (the re-check's N2). The heap verifier runs after every compaction in the tests
  (E.4).
- *The second visit runs on the leader before the slides start*: a holder's trace is not audited
  for heap reads, which a slide in progress would make wrong. Overlapping it with the slides is a
  later lever.
- *What J0 takes from it.* Compiled code's embedded references and inline caches are roots (ADR-033
  B.9; ADR-030 S item 6). Under a compaction they are visited twice in one stop, in the same order,
  the first visit's visitor writing nothing back and the second mapping each oop once, the two
  records compared: that contract is an input of the JIT's design round (F.2).

**A.6 The serial steps under compaction** (ADR-032 A.5; ADR-033 A.6).

| Step | The copy | The compaction |
|---|---|---|
| Roots | once, on the leader | twice, on the leader (A.5) |
| Discarded chunks (§28.4) | their objects' headers set to a forwarding address of 0 before the copy; references to them cleared | the same; their words become free space |
| Symbol table (ADR-023 D.3) | its array copied with its slots untraced, settled after the fixpoint | marked with its slots untraced, settled in place, its slots rewritten by the slide; a large table by the job's threads in either (slice WS-S3) |
| Weak policy and weak pass (B.2) | decided after the roots; dead referents cleared in the to-space | the same over the marked weak objects, in place |
| Ephemerons (D.1, D.4) | the indexed fixpoint by from-space word | the same by bits; the roots' pairs settled with rewritten oops |
| `IdTable` (ADR-001) | rebuilt from the pairs the lanes collected | rekeyed from the old table on the leader after the summary: new(k) for every marked key, the others dropped (IDs are never reissued, §2.1) |
| Tag census (ADR-022 J row 5) | the copied objects' tags | the scanned objects' tags |
| Chunk table (the `join`) | the lanes' chunks merged | rebuilt from the old table on the leader: each chunk's live words become [new(start), new(top)) (new() of a chunk's bounds counts the live words below them), empty chunks dropped, neighbours with the same label merged |
| Method and operation caches | emptied | emptied in each visit |
| The bitmap and the region records' first objects | none | cleared between rounds by copy thread 0 (ADR-032 E.3's work), what is left cleared in the next compaction's pause |

**A.7 Chunks and attempt labels** (ADR-006 hook 11; ADR-019 B.3; ADR-020 A.5).

- *Labelled objects slide*, like any other, within their chunk: a slide keeps address order and a
  chunk's objects lie back to back, so each chunk's survivors stay one run with its label. A
  labelled chunk's new range is tight (its tail gone), and neighbouring chunks of one label merge,
  so a label's ranges are at most as many as before; with two zones every labelled object is young
  and never in the compacted zone (ADR-033 A.4, C.1).
- *`Attempt::owns`* reads its ranges again when the attempt stamp changes, a collection among the
  causes (`mt-process`'s `attempt.rs`): a compaction needs nothing more.
- *Discard*: a discarded chunk's objects are never marked, and a reference to one is cleared (A.2),
  as the copy clears it. *Commit* relabels chunks between collections, as today. *TLABs*: every
  TLAB is gone after any collection (`alloc.rs`); the first allocation opens a chunk above the new
  top.

**A.8 Determinism, and what it gives.**

- *The layout* after a compaction is every survivor in address order from the semispace's base,
  chunk by chunk, with no gap: a function of the heap before it and of reachability, the same at
  any thread count and under any interleaving (ADR-032 C.3 (c)'s property). E.4 compares it word
  for word across thread counts.
- *Collection points.* The live words L a compaction counts (the marked words) are the words a
  copy of the same heap copies (one reachability, one weak policy, one fixpoint), the next
  collection is placed as a budget above the top (ADR-032 C.3 (a)), and E.7's κ is the same for
  both methods. So where the rule reads counts, under E.7's counts at the reference executor and
  under `--heap-fixed`, and the bound is the same for both, where collections fall does not depend
  on the method (E.4 tests it). Under the wall clock ĉ is read per method (C.2), so there it does
  (the review's nit).
- *Level 0 under the reference executor* copies at one thread, since the layout reaches Level 0's
  decisions through the method cache's index (ADR-032's notes of WS-R1P.1). A compaction's layout
  is its one-thread layout at any count, so there a compaction may use the collection's threads
  (question 7). With two zones, the young zone's copy inside a compacting full collection is
  ADR-032's, whose layout follows the threads, so there it stays at one thread and only the old
  zone's mark and slide use them (D.1; the review's m8).
- *The image's save keeps the one-thread copy and never compacts.* A copy lays the image out in the
  graph's order from the roots, whatever the addresses before, so a save after a load reproduces
  the image (`restore_at_a_different_base_is_identical_up_to_relocation`); a slide keeps the
  addresses' order, which the load's relocating copy does not reproduce. A save copies whatever the
  setting and B.2's test does not apply to it: where a heap compacts near its ceiling, its
  from-space and its copy may together hold up to about twice the bound for the save's moment (the
  to-space's reservation, the ceiling, holds the copy). Saves exist only in `manytalk build`
  (`build.rs`), at the default ceiling, where nothing compacts; a save at run time, M10's persisted
  images, decides it then (the review's nit).

**A.9 Failure, and Windows' views.**

- *A panic inside a compaction aborts the process at any thread count* (ADR-032 A.3's policy,
  `gc_par::or_abort`): from the first cleared slot on, the heap is neither the old one nor the new.
- *Windows' reservation arm* (ADR-027 B.1 (ii), ADR-032 F item 4): nothing is carved during a
  compaction, so one view of the active semispace serves the whole stop; the side tables are a
  `Reservation` of their own, committed ahead of the mark up to the carved range's share. A refused
  commit leaves the compaction impossible: out of memory (B.2), or under `always` the copy where
  B.2's test passes (C.4).
- *A copy on the arm can still fail halfway* (the review's m4): one that carves past its commit
  ahead commits on demand (`Space::acquire`), and a refusal there fails `Job::carve`'s `expect`
  mid-copy, an abort with helpers (`or_abort`), as it does today. B.2's test catches the commit
  made ahead, not that one.
- *Amended 2026-11-19 (slice WS-RC3), as built.* **One view and one borrow**: a compaction takes
  one view of the active semispace and one borrow of its side tables (`compact::Side`, each
  table's committed prefix) before the mark, and they serve every phase; the install's
  `lower_top` carves the live words again after the last slide, and the give-backs of the rule
  step's pause (C.5, B.4) follow the last use of either. **The side tables** are three
  reservations, one a table (`mt_platform::ReservedTable`, a `Reservation` lent as a table of
  atomics), over the semispace's reservation's share; the commit ahead of the mark covers whole
  regions up to the one that holds the top, since the count and the clear write that region's
  blocks whole. **A refused commit of the tables** gives their pages back, what the refused call
  committed with the rest, counted with the pages the pause gives back (WS-RC3's review n2), and
  the collection copies within its reservation under every setting (C.4 as WS-RC2's ruling built
  it), its round at the copying bound. **The copy's commit ahead is
  part of B.2's test** (`SharedHeap::copy_fits`): where the counts pass, the leader commits the
  to-space as the copy would before anything moves, and a refusal sends the collection to the
  compaction. That holds under `auto` with a ceiling alone, where B.2's test chooses the method.
  **What stays an abort**: a carve past the commit ahead mid-copy (above); and the copy's commit
  ahead refused where no compaction stands in, the process's out-of-memory report before anything
  moves, as before. That is every copy B.2's test does not choose: under `never`; in a heap under
  `--heap-fixed` or without a ceiling, whatever the setting; for an image's save or load and the
  count-up's scratch heap; and for the copy a refused round of the tables falls back to.

### B. When it runs (item 2)

**B.1 Four settings** (`HeapConfig::compaction`; `--gc-compact WHEN` and `MANYTALK_GC_COMPACT`,
the option first, runtime options of `run`, `test`, `serve` and `verify --fixpoint` read by
`manytalk`'s session alone, as `--gc-threads` is, ADR-032 A.6). C is the ceiling, C′ the ceiling
less the side tables (C.1). The count-up's scratch heap copies whatever the setting: its copies are
what it measures (ADR-032 D.4).

| Setting | Which full collections compact | The threshold's bound under a ceiling C |
|---|---|---|
| `never` | none (today's heap) | C/2 |
| `auto` (the default) | those whose copy fails B.2's test | C′ from the start (B.3, D116); the copying bound divides its pages (B.2) |
| `always` | every one, requested ones included; but where its side tables are refused, the copy where B.2's test passes (C.4); the image's save copies (A.8) | C′ |

*Amended 2026-11-19 (the administrator's decision D116; slice WS-RC2d):* `auto` takes the meaning of
the measuring setting `budget` — its threshold's bound C′ from the start, its method B.2's test —,
and `budget` is retired: its row, the word in `--gc-compact` and `MANYTALK_GC_COMPACT`, the
measuring builds `compact-budget`. Before, `auto`'s bound was the copying bound while the heap
copied and C′ from a switch until a return (B.2).

*Amended 2026-11-19 (the administrator's choice of the System reporter's collector knobs; slice
WS-E10.2):* the setting is no longer fixed for the session. `RuntimeDiagnostics compactionSetting:`
(the web tools' *Tunables* row, `system.set`) changes it while the session runs. The world is
stopped for the change, so the next collection reads it from its start, never a pause that has
begun. `auto` and `always` are taken both ways. `never` is taken where the heap holds what `never`
from the start would: refused while `auto` has switched, with the ceiling below twice the live
words (C.3's rule at the live words of now), with the threshold past half the ceiling, and with
pages a compaction touched beyond what `never` holds. After any setting change, the copy threads'
too, the switch is decided again by one rule: the threshold, the carved words or the active
semispace's touched or planned pages past the copying bound switch the heap, counted as a load's
switch, and it leaves the switch only by B.2's return, in a pause; entering `always` ends it (the
notes of slice WS-E10.2, with its review's fixes).

**B.2 `auto`: compaction where the copy cannot run** (the review's M1; the integrator's ruling).

- *The test, at each full collection's start.* Before anything moves, the leader decides, in the
  ceiling's unit, touched pages (ADR-032 E.8; `RuleState`'s marks of what each semispace has had
  touched): the copy runs where the active semispace's touched pages, the larger of the idle
  semispace's touched pages and its carved words with the copy's tails (a chunk for each copying
  thread and one for each label, ADR-032 A.4), and the side tables' touched pages fit under C — the
  worst case, every carved word surviving while the from-space's pages are held (the re-check's N3)
  — and, on Windows' reservation arm, where its commit ahead is granted. Otherwise the collection
  compacts. A physical test from counts, not a threshold fixed before a reading.
- *The copying bound.* So that a heap whose threshold stays within today's bound keeps copying,
  `auto`'s bound while it copies is C/2 less the last copy's tails, the workers' TLAB tails and
  half the next copy's tails (the threshold is placed above the last copy's top, ADR-032 C.3,
  `place_threshold`; a few MiB, at most 15 lanes of 512 KiB on the release machine, derived; the
  re-check's N4). Touched pages never pass what a copy or the mutators carved and what a touch
  ahead reached toward the next copy's extent (ADR-032 E.3's marks), so a heap whose carved range
  stays within that bound passes the test; `never` keeps C/2. A request served
  past the threshold after a collection can still make the next collection compact.
- *The switch, inside a pause.* The request that sent a worker into a collection is carried into
  its round: `reserve_after_collecting` hands its words to `Heap::lead`, and a requested collection
  carries none (today the out of memory is found after the round, alloc.rs). After the collection,
  of either method, the leader asks whether the live words and that request fit under the copying
  bound. Where they do not but fit under C′, it switches the heap in the same pause: the idle
  semispace's pages are given back (C.5), so that the heap's memory stays within C; the bound
  becomes C′; E's rule places the threshold under it; and the round ends with room for the
  request. Where they do not fit under C′ either, the request is out of memory. A requester that
  did not lead the round finds no room after it and leads the next round itself, carrying its
  request: its switch costs a second full collection's pause (the re-check's N7).
- *The return.* Under C′ the carved words can pass C/2 though E's rule placed the threshold within
  it, since a request served after a collection may carve up to the bound
  (`SharedHeap::allocation_bound`). So the method stays B.2's test at every full collection, and the
  heap takes the copying bound again once a full collection copied, its test passed, with E's
  threshold within that bound (E's shrink after four quiet intervals brings it there, D94, or the
  live words' fall alone). Since the test counts touched pages, every pause that places E's
  threshold within the copying bound while the heap compacts gives the semispaces' pages above the
  threshold and its tails back (C.5), so that the test can pass and the heap return; no number of
  its own. *Amended 2026-11-18 (the administrator's decision D113; slice WS-RC2b):* the return
  waited for E.3's give-back after a shrink, which never came where the budget held at C′ less the
  live words already was E's target for the dropped live set — `--heap-limit 768M` in WS-P10.1's
  smoke, any ceiling below about 256 MiB. Near the bound the test's own counts are the hysteresis: a
  threshold within the copying bound by less than the side tables a compacting heap holds and the
  copy's chunks still fails it, and the heap stays compacting. A switch needs the live words plus
  the round's leading request past the copying bound, so a large request switches the heap from any
  live set and the next collection returns it (the review's m7, recorded in the notes of WS-RC2b).
  The copy never runs where its worst case would pass the ceiling. *The return's price* (the
  re-check's N8): that first copy writes the live set into the idle semispace given back at the
  switch, paying first touch over it, B.4's rates (about 52 ms per GiB on the release machine);
  question 6 treats it as the requested compaction's.
- *What it changes*: nothing for a run whose threshold stays within the copying bound, which is
  today's bound less a few MiB. Compaction replaces today's out of memory, and a heap held at
  today's bound compacts where its copy's worst case would pass the ceiling; the switch and the
  return are that test and E's own rule, so no threshold is fixed here.
- *Under `--heap-fixed`* `auto` copies, the test aside: the hold's out of memory at SIZE is its
  meaning. *Without a ceiling* (the library's default heap) the reservation bounds both methods
  alike, so `auto` never compacts. *At the load* (the review's m6): a `--heap-limit` between about
  1.02 times the image and twice it, which `load_configured` refuses today (the carved words at or
  past C/2), loads under `auto` already switched, the bound C′, and its first full collection
  compacts by the test.

*Amended 2026-11-19 (the administrator's decision D116; slice WS-RC2d): what remains of the switch
and the return now that `auto`'s bound is C′ from the start (B.3).* D113's return holds where C′
holds from the start, and is superseded where it read a bound that switched.

- *The test*: unchanged, at every full collection's start.
- *The copying bound* bounds no threshold of `auto`'s: E's rule places it under C′ from the heap's
  first collection, at least twice the live words (E's floor), so a heap whose live words pass
  about C/4 holds a threshold past C/2 and its full collections compact where its copy squeezed
  E's budget before. The copying bound divides `auto`'s pages instead, a copying heap's (ADR-032's
  touch ahead, the side tables given back) or a compacting heap's (C.5), and it bounds the round
  of a refusal (C.4, as ruled on the review's m1).
- *The switch* is the pause that places E's threshold past the copying bound — or whose live words
  and leading request pass it and fit under C′, as before —: in it the idle semispace's pages are
  given back, no touch ahead of it is planned, and from the next pause (from this one after a
  switch by the request) the rule reads the compaction's ĉ (C.2). The bound no longer changes in
  it. B.4's `switches` and `compaction_switches` count these pauses, and a heap loaded switched
  counts one. A request that passes C′ is out of memory, the heap as it was.
- *The return* is unchanged: a full collection that copied, B.2's test passed, with E's threshold
  and the round's request within the copying bound; ADR-032's pages from it on, the side tables
  given back. `compaction_returns` counts it. Its pause gives both semispaces' pages above the
  threshold and its tails back, as D113's give-back does (WS-RC2d's review, M1): a return by an
  early copy — a requested collection, or the first full one after the live words dropped —
  otherwise left the old active semispace, carved past the copying bound, touched as the idle one,
  every later collection compacting unswitched over the ceiling (1.071 C read).
- *D113's give-back* is kept: while the heap is switched, every pause whose E threshold lies within
  the copying bound gives both semispaces' pages above it and its tails back, so that B.2's test
  can pass and the heap return; it is now how a threshold that falls — the live words dropping
  below about C/4 — leaves the compacting pages.
- *The hysteresis*: a switch needs E's threshold past the copying bound, a return a copy with it
  within, B.2's test passing, whose margin is the side tables a compacting heap holds and the
  copy's chunks (about 2 % of C′ once the heap has compacted; WS-RC2b's oscillation test). Before
  D116 a switch needed the live words themselves past the copying bound, about twice what a return
  needed. Now a threshold that straddles the copying bound in a heap that has not compacted, no
  side tables held, switches and returns in turn, each cycle a give-back of the idle semispace and
  its touch ahead again (WS-RC2d's notes: 15 cycles in 40 collections); and a switched heap whose
  threshold dips within the copying bound by less than that margin gives back above it in each
  such pause and carves the pages again, with no return (WS-RC2d's review: 45.2 M words in 60
  collections under a 64 MiB ceiling, where `budget` gave back none). What the new `auto` gives
  back is about one idle semispace a switch, and D113's give-back while switched, not `budget`'s
  bound. *Open* (WS-RC2d's review, recorded): a margin, so that D113's give-back and the return
  run only with the threshold inside the copying bound by B.2's own margin, to be taken should
  E.2's `switch` row (WS-P10.2) show this churn.
- *At the load* the bound is C′ and the heap loads switched where the load's threshold, twice the
  image (E.5), or the image itself passes the copying bound: a `--heap-limit` between about 1.02
  and about four times the image. *At the heap's creation* the initial threshold stays within the
  copying bound, the heap starting as a copying heap (the retired `budget` placed it within C′).
- *What it changes*: nothing for a heap whose E threshold stays within the copying bound, every
  counted sample at the default ceiling among them (D116's "below C/4": E's floor is twice the live
  words; a B* that asks for more than the copying bound now takes up to C′ and compacts where its
  budget was capped before). Where the live words lie between C/4 and C/2 the heap compacts at E's
  floor where it copied with a squeezed budget, collecting as often as `always` (WS-RC2d's test).

**B.3 `budget`, read and decided on metrics.** With live words between C/4 and C/2, today's heap
copies with a budget that the ceiling holds below E's floor and B* (`rule.rs`: min(B, bound − L)),
collecting more often as L grows until out of memory. `budget`, whose bound is C′ from the start
and whose method is B.2's test, compacts there, with E's budget under C′: fewer and longer pauses.
Which is better is a share and a pause per sample on E.1's tight grid, so by D102's principle the
administrator decides on those readings whether `auto` takes `budget`'s meaning. `budget` exists in
the measuring builds alone until then.
*Decided 2026-11-19 by D116* (the administrator: "Re 1: auto is approved."): `auto` takes `budget`'s
meaning, on WS-P10.1's readings of the tight grid; built by slice WS-RC2d, which amends B.1, B.2 and
C.5 to match and retires the measuring word `budget`.
*Built 2026-11-19 by slice WS-RC2d:* `Compaction::Budget`, the features `compact-budget` (`mt-heap`,
`manytalk`), `--gc-compact budget` and `MANYTALK_GC_COMPACT=budget` (now a usage error naming
`never`, `auto` and `always`), `scripts/check.sh`'s `compact-budget` steps and `gc_costs`' `+budget`
condition are retired; `--gc-compact never|auto|always` remain.

**B.4 On request: a compacting collection, and its diagnostics.**

- *`RuntimeDiagnostics collectGarbageCompacting`* (a class-side method beside `collectGarbage` and
  ADR-033 C.3's `collectYoungGarbage`, D6's standard syntax; VisualWorks' `ObjectMemory
  compactingGC` is the familiar name, the administrator's to choose): a full collection that
  compacts whatever the setting, but under `never`, where it copies, so that code that calls it runs
  on every build. It answers the number of collections so far, never fails, and is a primitive of
  `collectGarbage`'s row in `corpus/PRIMITIVES.md` (category *diagnostics*). In its pause the idle
  semispace's pages are given back before the side tables are touched, so that the heap stays
  within its ceiling, and after it the active one's above the threshold; no touch ahead is planned
  until the next collection: an application about to go idle returns memory. *Its price* (the
  review's m5): the next collection, where it copies, writes the live set into pages none has
  touched, about 52 ms per GiB at the release machine's 50.5 µs per MiB and 182 to 212 ms per GiB
  at the x86-64 machines' 178.2 to 207.3 (ADR-025 S4, a rate per MiB; derived), so past 50 ms from
  about 1 GiB live on the release machine and from about a quarter of that on x86-64. E.2's
  `switch` row reads it; whether D92 counts it is question 6, by default reported and not counted,
  as ADR-032 G.1 treats a setup's first touch.
- *Inside an open attempt* it is a diagnostic primitive, not rolled back (`TxClass::Diagnostic`),
  as `collectGarbage` is; the attempt's labelled objects slide within their chunks (A.7). *Under
  the reference executor* it is an exact collection point, the step that sends it. *With two
  zones* it compacts the old zone.
- *`RuntimeDiagnostics compactions`* (primitive `compactionStats`, beside ADR-032's
  `copyThreads`): a read-only record `{ compactions. lastMillis. maxMillis. lastLiveWords.
  lastMovedWords. densePrefixWords. lastThreads. setting. switches. sideTableWords }`.
  `RuntimeDiagnostics collections` is unchanged (positional, asserted key for key by
  `ToolSessionTest`): its count and longest pause span both methods. `gc-log` records each
  collection's method, the words moved, the dense prefix, the longest chain of waits and the
  phases' times.

**B.5 With two zones** (D): the old zone by the same settings, on its own readings, its ceiling
what the young zone's two semispaces leave of the ceiling (ADR-033 A.8); the young zone always
copies.

**B.6 Where D102's principle applies in this record.** It fixes no threshold before a reading:

1. *The method* is B.2's physical test at each full collection's start, the switch today's
   out-of-memory point carried into its round, the return E's own rule (B.2); the earlier switch,
   `budget`, is decided on E.1's tight grid (B.3). *Decided by D116 (2026-11-19):* the bound C′
   from the start, the switch E's threshold past the copying bound (B.2's amendment).
2. *The dense prefix* is exact (A.4); a prefix that leaves dead words to move less is decided on
   its reading, per sample: the words it would not move against the words it would leave dead.
3. *Under zones*, `always` for the old zone (one semispace's memory against longer full pauses) is
   decided on WS-Z3r's and E.2's readings, should zoning be built (D).
4. *D92 under a tight ceiling* is reported; whether it binds there is the administrator's (question
   6).

What it does fix are judgements, each read by E.2: regions of 2 048 words and blocks of 64, the
stack's bound, and ADR-032 D.4's thread count per collection for compactions as for copies.

### C. Memory (item 3)

**C.1 The bound.** C′ = C × 16 384 ÷ 16 744, about 0.978 C: the threshold and its side tables
within the ceiling (derived from A.3's 360 bytes per 16 KiB). The ceiling keeps ADR-032 E.8's unit,
the heap's memory, and counts the side tables' touched pages in it. So under `auto` a ceiling
admits a live set up to about 0.98 C less a budget where today it admits C/2: on the release
machine the default 32 GiB ceiling bounds the threshold at about 31.3 GiB compacting against
16 GiB copying (derived). *Amended 2026-11-21 (D132; slice WS-RC6 and the integrator's ruling on
the independent review's M1 and on its re-check's m1), as built:* the tables are 352 bytes per
region (A.3's amendment) and the shadow pool P lies beside them, a buffer of 4 096 words (32 KiB)
for each copy thread the heap may run with — the start's count or the most a run-time setting
takes (`copyThreadsMaximum`, the processors the process may use less one), whichever is more —,
at most a 128th of the ceiling (`compact::shadow_buffers`, `HeapConfig::shadow_pool_words`), so
**C′ = (C − P) × 16 384 ÷ 16 736** (`compact::compacting_bound_words`), at least about 0.971 C.
P is 480 KiB where the machine allows 15 copy threads (the release machine), 1.97 MiB at 63 and
3.97 MiB at 127; the 128th binds below a ceiling of 60 MiB, 252 MiB and 508 MiB. At the default
32 GiB ceiling C′ is 31.327, 31.325 and 31.323 GiB (31.312 before: the 8 bytes per region the
record gave up outweigh the pool); at 64M 8 152 026 words at 15 and 8 148 016 at 16 or more (the
128th), where it was 8 208 250. **C′ is the machine's**: the same at every start on one machine,
whatever the count-up chooses, unless `--gc-threads` starts above the maximum; it differs between
machines, so a repeatable bound is stated per machine. The charge on Windows' reservation arm (C.6)
reads the pool's committed prefix too: six acquire loads where it read five.

**C.2 E's rule.** Its form is unchanged: B = max(B*, floor), then min(B, bound − L), the bound C/2
or C′ (B.1). ĉ is read per method, the median of the last three collections of that method (before
three, of those so far; E.5), and the rule takes the one of the method the heap is in (B.2): where
the compaction's places the threshold within C/2, the next collection copies, its smaller ĉ only
lowering the budget further. Under E.7's counts κ is the same for both (A.8).
The floor stays twice the live words, the ceiling's bound winning where they conflict, as E.2 says.

**C.3 `--heap-limit` and `--heap-fixed` no longer need twice the live words.**

- *`--heap-limit C`* runs a live set up to about 0.98 C under `auto`, where today it reports out of
  memory past C/2. Its usage error moves with it: under `auto` and `always` (and the retired
  `budget`) a ceiling is refused below the image and its side tables (about 1.02 times the
  image), where today it is refused below twice the image (`ImageError::BelowHeapLimit`); under
  `never` as today.
- *`--heap-fixed SIZE`* copies under `auto` and `never`, so the study's held cells compare with
  ADR-032's; under `always` each full collection compacts, holding SIZE and its side tables, about
  1.02 SIZE, instead of about twice SIZE, at the same collection points (B = SIZE − L either way).
  The reservation stays twice SIZE: address space, which a save's copy may use.

*Amended 2026-11-20 (the administrator's decisions D124 and D125; slice WS-RC4):* on Windows'
reservation arm `--heap-limit C` bounds the heap's commit charge too, as E.8's unit always said
("committed memory on Windows"): C.6. `--heap-fixed` has no ceiling and is unchanged; its commit
may reach both reservations, twice SIZE each, as before. Under `--zeroed-semispaces` each
semispace is half the ceiling, the threshold's bound half of it under every setting (C.4's
amendment, C.6).

**C.4 The reservations, per platform.**

- *macOS and Linux*: the side tables are one zeroed allocation of the reservation's share (2.2 % of
  `max_words`: about 0.7 GiB of address space beside the release machine's 32 GiB semispaces),
  made at the first compaction and backed as touched. A refusal (ADR-032 E.9: Linux's overcommit
  heuristic) leaves that compaction impossible: under `auto` (and the retired `budget`) the
  collection is out of memory, as today's would be there; under `always` it copies where B.2's
  test passes, and only where not is it out of memory (the review's m10; the integrator's ruling).
  No foreign function. *Amended 2026-11-19 (slice WS-RC2d; its review's m2), as WS-RC2's notes
  record the integrator's ruling on that review's m1:* under every setting the collection copies
  within its reservation, the ceiling passed during that copy alone; under `auto` the round's
  bound is the copying bound with no switch in its pause, so that the request that led it past the
  copying bound is out of memory, and the next full collection asks for the tables again.
- *Windows' reservation arm*: a `Reservation` of their own (ADR-024 B.6), committed ahead of the
  mark up to the carved range's share and decommitted by `Reservation::decommit_from` (D94's
  `VirtualFree`), with ADR-032 E.3's argument: above its bump pointer, no view of it lent.
  *Amended 2026-11-19 (slice WS-RC3), as built:* a reservation for each of the three tables
  (`mt_platform::ReservedTable`), made at the first compaction over the semispace's reservation's
  share with nothing committed (address space alone: about 1.4 GiB beside the administrator's
  Windows machine's 64 GiB semispaces); committed ahead of the mark in whole regions, and ahead of
  the work between rounds' touch, which commits before it touches; given back where macOS and
  Linux give theirs back (C.5, B.4) by decommitting every committed page, the reservations kept, so
  that the next commit hands the pages out zeroed — the tables' words between compactions are
  zero or written before they are read (`SideTables`' rustdoc) —; a refusal of the commit as
  A.9's amendment says.
- *`--zeroed-semispaces`* (ADR-027 B.2): its commit stays 4 GiB at the heap's creation; under
  `auto` the threshold may reach C′ of its 2 GiB ceiling (about 1.96 GiB instead of 1 GiB), the
  side tables committed beside it (about 45 MiB, derived). `--heap-limit` above 2G and
  `--heap-fixed` above 1G stay usage errors with it. Its idle semispace is a zeroed allocation
  committed whole (`manytalk`'s session), which cannot be given back, so B.2's "within C at every
  moment" does not hold under the switch; it never did in the switch's unit, both semispaces
  committed from the heap's creation (the review's m9). Its side tables are a zeroed allocation
  too, committed whole at the first compaction. *As built (slice WS-RC3):* over the reservation's
  share, about 45 MiB at its 2 GiB, freed where the other platforms' tables are given back (no
  page of an allocation can be decommitted) and made again at the next compaction. *Amended
  2026-11-20 (the administrator's decision D125, "Halve its semispaces"; slice WS-RC4):* each
  semispace is half the ceiling (`manytalk`'s session sets `max_words` to C/2 under the switch),
  so that both, committed whole from the heap's creation, are the ceiling's commit — 2 GiB at most,
  where it was 4.3 GiB at any ceiling —; C′ is capped by the reservation
  (`HeapConfig::compacting_bound_words`), so the threshold's bound is C/2 under every setting and
  the live set the switch holds lies below half the ceiling (about 1 GiB at its 2 GiB, where the
  threshold reached about 1.96 GiB). The side tables are made over the semispace's share, about
  22.5 MiB at 2 GiB, committed whole at the first compaction beside the ceiling's commit (C.6).
  *Amended 2026-11-20 (the administrator's decision D126, "Keep half, document it"):* the
  semispaces stay exactly half the ceiling; so once the heap has compacted, its side tables'
  share, about 1.1 % of the ceiling, is committed above it, until they are given back and freed.
- *Two zones*: ADR-033 A.8's reservations; the side tables cover the old zone's semispaces.

**C.5 Pages given back, and touched** (ADR-032 E.3 and F item 3's work between rounds).

- *At `auto`'s switch* the idle semispace's touched pages are given back inside that pause, before
  the bound rises; its time is read (E.2's `switch` row). No touch ahead of the idle semispace is
  planned while the heap compacts.
- *While it compacts* E.3's give-back after a shrink applies to the active semispace itself, above
  the new threshold and its tails, inside the pause that shrank it: mutators carve that semispace
  between rounds, so E.3's background give-back, whose argument needs a semispace no view lends,
  does not apply to it (on Windows' arm `decommit_from` lowers the committed prefix that carves
  read). *And, while `auto` has switched the heap, in every pause whose E threshold lies within the
  copying bound* (D113; slice WS-RC2b), shrink or none, the same give-back of both semispaces above
  the threshold and its tails, for B.2's return; E.3's numbers do not gate it, the copying bound
  does; `always` (and the retired `budget`), compacting from the start with no return, keeps E.3's
  trigger alone. Either
  give-back keeps the words of the round's leading request, which its leader carves from the bump
  pointer in the same round, up to C′ and its tails: it starts at the larger of the threshold's
  index with its tails and the top with that request (the review's n8). Once given back the mutators
  carve below the threshold's index, so a later pause finds nothing more to give back until the
  threshold rises past it, whose pages the work between rounds takes back first. The side tables
  stay touched; their first touch is paid in the first compaction (for a 1 GiB heap 22.5 MiB, about
  1.1 ms at the release machine's 50.5 µs per MiB, 4.0 ms at the Linux machine's 178.2; derived);
  after it the work between rounds touches them ahead as the carved range grows.
- *On the return to the copy* the first copy pays first touch over the live set (B.2), then the side
  tables' pages are given back and the idle semispace touched ahead (F item 3). After a requested
  compaction both are given back (B.4).
- *The bitmap is cleared by stores*, never by a give-back: macOS's give-back leaves a word "its
  value or zero" (ADR-032's notes of WS-R1P.3).

*Amended 2026-11-19 (the administrator's decision D116; slice WS-RC2d): what `auto` gives back, and
when, now that its bound is C′ from the start.*

- *While its E threshold lies within the copying bound* the heap copies and its pages are
  ADR-032's, unchanged: the idle semispace touched ahead between rounds, E.3's background give-back
  after a shrink of a quarter and 64 MiB, the side tables given back after any collection that
  leaves the heap copying.
- *At the switch* — the pause that places E's threshold, or the live words and the leading
  request, past the copying bound (B.2's amendment) — the idle semispace's touched pages are given
  back inside that pause, and in every pause after it while the heap compacts (a copy's from-space
  among them, the review's M1), so that a threshold up to C′, the active semispace and the side
  tables stay within the ceiling; nothing is touched ahead of the idle semispace, the side tables
  are kept and touched ahead as the threshold grows.
- *When the threshold falls* within the copying bound while the heap compacts — the live words
  dropping below about C/4, or E's shrink —, both semispaces' pages above it and its tails are given
  back in that pause (D113's give-back, kept), shrink or none; with a shrink of E.3's quarter and
  64 MiB the same give-back runs above a threshold still past the copying bound.
- *On the return* the first copy pays first touch over the live set, both semispaces' pages above
  the threshold and its tails are given back in that pause (the review's M1: the old active
  semispace, carved past the copying bound, is the idle one now), the side tables' pages are given
  back (the tables kept on macOS and Linux, WS-RC2c) and the idle semispace touched ahead again.
- *What `budget` kept and `auto` gives back*: as built, `budget` gave its idle semispace back in
  every pause and never touched it ahead, whatever its threshold; the new `auto` does so only while
  its threshold lies past the copying bound, so a heap within it keeps ADR-032's touch ahead and
  pays no first touch at each copy. WS-RC2d's notes answer whether `budget` held memory C.5 would
  give back (WS-P10.1's 244 MiB at three times S's peak): it did not.

**C.6 The commit charge on Windows' reservation arm** (the administrator's decisions D124 and
D125; slice WS-RC4). The administrator, 2026-11-20, asked what `--heap-limit` should mean on
Windows, chose "Cap the charge at the ceiling (Recommended)": "give back unused committed memory
only when the charge passes the ceiling, so normal pauses pay nothing extra" (D124); and on the
design's two questions "Halve its semispaces" for `--zeroed-semispaces` and "Cap it
(Recommended)" for the copy's commit ahead (D125).

- *The finding* (WS-P10.2 Part C; its notes below). Windows charges every committed page, touched
  or not, and a copy commits its to-space ahead up to `gc_par`'s `copy_bound`: the from-space's
  carved words, a lane chunk's tail a thread and a copy chunk's a label — 512 KiB a label at a 1
  GiB ceiling. With a thousand attempts open (m6) each copy carved its labels' chunks, about half
  the ceiling, and committed its to-space to the whole reservation; nothing gave it back, since
  the touched marks, by which the give-backs go, never counted it, nor the carve's 16 MiB step: the
  peak commit read 2.1 GiB at 1G under `never`, about 200 MiB touched.
- *The charge* is the heap's, E.8's unit with C.1's tables: both semispaces' committed words and
  the side tables', read from the reservations' committed prefixes — five acquire loads, no system
  call (`Space::committed_words`, `SideTables::committed_words`). The process's other commit (the
  class table's 40 MiB, the collector's allocated tables, the binary) stays outside it, as touched
  pages outside the heap do on macOS and Linux.
- *At a copy's commit ahead*, where the peak is reached — the to-space committed for the copy while
  the from-space holds its carved words (`SharedHeap::fit_copy_commit`, at a collection's start
  inside the pause, before anything moves, for `copy_fits` under `auto` and for every copy): where
  the from-space's commit, the to-space's commit or the copy's bound, whichever is more, and the
  side tables' pass the ceiling, the excess is given back — the to-space above the copy's bound,
  then the from-space above its bump pointer, which the copy does not read —, and the commit ahead
  stops at the room left (`charge::copy_cuts`; `RuleCell::copy_cap`). The copy's carves commit
  past it on demand (D125). Where B.2's counts pass, the room holds the bound but for a few pages,
  so B.2's answers are unchanged.
- *At the rule step* (`fit_charge`, the last of the pages `rule_after` plans): the *planned* charge
  — the idle semispace's commit or its planned touch ahead, the active one's commit or its need
  (the threshold's index, and the round's request with a mutator chunk and the commit step its
  carve may take within the allocation's limit), the side tables' commit or, while the heap
  compacts, their share of the index; none where the pause gives them back — is brought within the
  ceiling by giving back the excess alone, from the top of each range down, at whole pages, rung by
  rung, the idle semispace first in each (`charge::cuts`): (1) commit no mark counts, never touched,
  above the marks and the need; (2) touched pages nothing uses before the next collection, above
  the threshold's index and the next copy's tails (E.3's target, brought into the pause); (3) the
  idle semispace down to its bump pointer, its planned touch clipped, then the active one down to
  its need. Never below a bump pointer (E.3, A.9), never the side tables in use (C′ budgets them).
  Each give-back is `give_back_now`'s argument, by the committed prefix rather than the touched
  mark; each counts in the pause's note (`gc-log`'s `given_back_words`) and in `GcStats`'
  `charge_give_backs` and `charge_given_back_words`.
- *Between pauses* nothing passes what the rule step counted: a carve's commit step stops at the
  carve's limit (`Reservation::carve`; ADR-024 B.6 as amended), the mutators' the threshold's index,
  and the touch ahead is planned within the rung's floors.
- *Below the ceiling* no give-back is made and the cap is none: D124's "normal pauses pay nothing
  extra", five loads at each check.
- *The bound.* Outside a copy the charge never passes the ceiling where the heap's own need fits
  under it: the active semispace up to its threshold's index and the round's request, the idle
  one's planned touch ahead, the side tables' share. Where that need alone passes it — `never`
  with a copy's label tails above C/2, C.4's copy past the ceiling with its tables refused —, the
  charge is that need, the idle semispace given back whole: the touched unit's own excess, which
  E.8's "about twice the threshold" and C.4 admit. Inside a copy the charge passes the ceiling by
  at most what the copy carves past the room: the live words it copies (its tails are bounded by
  the reservation less the from-space's carved words, K15's budget), a copy chunk and one 16 MiB
  step; the pause that passed it returns within it. A save's copy under a compacting heap passes
  it so (C.3). So the promise is "never outside a copy; inside one by at most its live words and a
  step; within it again by that pause's end". *Two more excesses* (WS-RC4's review, m5), stated
  rather than given back, since giving back first would not be cheap: **inside a compaction that
  B.2's test chose with no switch**, the idle semispace keeps its commit — ADR-032's touched
  pages, which the heap returns to after it — and the side tables are committed beside it for
  that compaction, so the charge may pass the ceiling by their share, up to about 2.2 % of the
  carved words (A.3), until the pause gives the tables back (C.5); and **side tables held through
  a capped copy** (a copy while `auto` has switched the heap, a save's copy under `always`) are in
  the room's reckoning but not in the copy's tails' budget, so such a copy may carve past the room
  by their committed words. As read on the administrator's Windows machine (WS-RC4's notes), m6's
  copies carved past the room by 42 words, a page above the from-space's top.
- *The refusal inside a copy* (D125; ADR-024 B.6 as amended). The commit ahead stops at the room,
  so a copy that carves past it — `never` near its bound with many open labels, a save's copy under
  a compacting heap — commits on demand, and **a commit the system refuses there ends the process
  inside the copy**, the objects half moved, with the out-of-memory report the commit ahead gives
  before anything moves (`Space::carve_for_copy`'s `handle_alloc_error`). The system's refusal
  means its commit limit: a copy refused there was past the ceiling's room, and would have been
  refused the larger commit ahead before.
- *The settings.* `never` is where the excess forms (m6), and where it bites. `auto` copies where
  B.2's counts pass, compacts where not: its decisions are unchanged, its charge checked as above.
  `always` gives its idle semispace back in every pause (C.5) and passes the ceiling only by the
  carve's step or a save's copy. `--heap-fixed` has no ceiling: nothing changes. The default
  ceiling is a ceiling: D124 holds there too.
- *`--zeroed-semispaces`* (D125, "Halve its semispaces"): its semispaces are allocations committed
  whole, which no give-back lowers, so neither check runs; each semispace is half the ceiling
  instead (C.4's amendment), its commit the ceiling's from the start and, once a compaction has
  made them, its side tables' allocation above it, about 1.1 % of the ceiling (D126, "Keep half,
  document it": the semispaces stay exactly half, the tables' share stated, not held within).
- *macOS and Linux* charge touched pages, and the marks bound the heap already (B.2, E.8): nothing
  changes there. Every item is the arm's (`cfg(all(windows, not(feature = "zeroed-semispaces")))`)
  but the ladder's arithmetic (`mt_heap::charge`), tested on every platform, and `GcStats`' four
  counts, 0 off the arm.
- *The cost* past the ceiling is the excess's decommit, inside the pause: Windows' 48 to 68 µs per
  touched MiB (WS-P10.2 Part C's switch), the never-touched pages of rung 1 to be read; and the
  first touch of rung 3's pages where they are used again.
- *The frozen code region* (ADR-033 H.8's "C.6 with the region's commit"; slice WS-FC2,
  2026-11-25): on this arm the region is a reservation of its own, committed up to its words as
  the load fills it and as each re-form's fold adds to them, the pages above a re-form's new top
  given back (ADR-024 B.6 as amended). **The charge counts its committed words once**, beside the
  side tables' and, like them, never cut — they are the image's code, which the heap rule's floor
  and the ceiling count already (ADR-033 G.2, H.9) —: both checks take them in their `side`
  (`SharedHeap::region_committed_words`), the pause's peak and its charge after the cuts with them
  (`GcStats`' `peak_charge_words`, `last_charge_words`). A fold commits its words inside the
  re-form's stop after the copy's commit ahead was capped, so that copy may pass the room by the
  words folded — the region's growth, which the semispace's copy no longer carries —, and the
  rule step after it holds the charge within the ceiling again. Under `--zeroed-semispaces` the
  region stays a reservation committed as it fills, its words above the ceiling's commit beside the
  side tables' (as D126 states theirs).

### D. Two zones (ADR-033 E.3)

**D.1 A full collection that compacts the old zone.**

- *One trace.* A reference into the young zone is copied as ADR-033's full collection copies it
  (ADR-032's job, forwarding in the young from-space); one into the old zone is marked (A.2). The
  zone test, one shift (ADR-033 A.2), chooses. The ephemeron index then records each key's zone
  with its word index, since `EphemeronIndex::defer` keys by one space's word index today: a young
  key's waiters are released by the copy's claim, an old key's by its marking claim (A.2; the
  re-check's N5).
- *The young zone copies within itself, and nothing tenures.* ADR-033 A.4 tenures every unlabelled
  young survivor at a full collection in stage T; at a compacting one it does not (its amendment,
  below): the old zone's new top is known only after the summary. The survivors lie below the young
  copy's top, so the next minor collection tenures them at their next survival (A.4's rule). Where
  the compacted old zone has less room than those survivors, that minor collection fails ADR-033
  A.8's headroom again and runs as a full collection, and so on: each collection is a full
  compaction until a request fails. The old zone is then at its bound, the out-of-memory regime a
  single zone meets as well; tenuring after the slide would not help, the room being the same
  (the review's m7).
- *The slide* covers the old zone's regions. The roots' first visit copies a young root's target
  and marks an old one, writing nothing back; the second maps a young from-space oop through its
  forwarding header and an old one by new() (A.5). The young survivors'
  references into the old zone are rewritten by a pass over the young to-space's chunks, in
  parallel by chunk.
- *Records* (ADR-033 B.4's postcondition). The slide's rewriting pass and the dense prefix's, which
  read every slot of every live old object after every other writer (the weak pass, the fixpoint,
  the symbol table), record each old holder with a slot into the young zone, at its new address;
  in a compacting full collection the other writers record nothing for old holders.
- *The rest*: the old zone's `IdTable` rekeyed (A.6), the young zone's rebuilt by its copy; the old
  zone's chunk table rebuilt, committed chunks only, so one chunk from its base to its top; E's rule
  on the old zone's L; no touch ahead of the idle old semispace while the old zone compacts.

**D.2 Minor collections are unchanged**: the old zone's objects move only in a full collection's
stop, and tenuring appends above the compacted top (ADR-033 A.4, A.5).

**D.3 Under `--zeroed-semispaces`** the heap has one zone (ADR-033 A.8), compacted whole.

### E. The evidence (item 4; ADR-031's form)

**E.1 Fixed now, before any number** (ADR-031 L.1, L.2).

- *The samples*: D92's counted ones, rung 11's eight programs and rung 10's three heaps. Counted at
  the default, where D92 binds as ADR-032 G.1 reads it; reported under every other setting
  (question 6).
- *The settings*:
  - (a) *the default* (`auto`, the default ceiling). No compaction is expected on a counted sample:
    the 1 GiB churn's threshold is about 2.1 GiB at 15 workers and 5.9 GiB at the reference
    executor against a 16 GiB bound (ADR-032's consequences and the notes of WS-R1P.3). A
    compaction there is a finding.
  - (b) *`always`* at the default ceiling, both executors.
  - (c) *`--heap-fixed`* at ADR-032's held sizes, the copy and `always`: the same collection points
    (A.8), so pause against pause.
  - (d) *the tight grid*: `--heap-limit` at 1.25, 1.5 and 1.9 times each sample's peak live words,
    where the copy cannot run, and at 3 times, `budget`'s range (B.3); under `auto` and `budget`,
    and the base (main at 0.4.0) at the same limits, out of memory expected below about twice the
    live words.
- *The definitions*: ADR-032 G.1's pause number and share (ADR-033 D.1's when there are zones),
  compactions and copies apart (their counts, the longest of each, the words moved, the dense
  prefix, the longest chain of waits, the switches); memory as the peak of touched pages,
  semispaces and side tables, per sample beside the copy's.
- *Statements, not pass marks* (ADR-031; D100's form): per sample and setting, what compaction
  changes against the copy.

**E.2 The release machine's readings** (slice WS-P10.1; in holds, ADR-031 J.4's method: the
measuring lock, the quiet-window protocol, medians of five, two layouts where builds are compared,
each binary from a `git archive` with its SHA-256).

| Row | What it reads |
|---|---|
| `counted` | E.1 (a) to (c) per sample, both executors, the count-up's threads and `--gc-threads 1` |
| `tight` | E.1 (d) per sample |
| `compact` | in `gc_costs`: the pause per live MiB at 1, 4, 8 and 15 threads over heaps of 10 MB to 1 GiB, at live fractions 0.5, 0.9, 0.99 and 0.999 with the garbage at the top and scattered: each phase, the dense prefix, the longest chain; regions of 512, 2 048 and 8 192 words |
| `switch` | `auto`'s switch and return over a sample that grows past C/2 and then drops: the give-back's time in the pause, the first touch on the return; and the first copy after a requested compaction, its first touch (B.4) |
| `shapes` | ADR-032 G.2's `shapes` under `always`: a long chain (the stack's bound and its rescans), many weak objects, ephemerons and IDs, a thousand attempts open at a collection, one attempt's large graph |
| `guard` | ADR-032 G.3's guard rows at two layouts, the build against its base: at the default (nothing compacts, so layout alone moves them) and under `always` (the slide's order against the copy's, a layout effect reported) |
| `idle` | an idle `serve` for 60 s: nothing added |

**E.3 x86-64** (slice WS-P10.2; the administrator's Linux and Windows machines, told a day ahead):
the `compact` and `tight` rows at the machines' default workers and the count-up's choice, `spread`
and `compact` placements: whether the slide meets the bandwidth the copy meets there (ADR-032 D.2);
on Windows' arm the side tables' commit ahead and the switch's decommit. With them, untimed, E.4's
oracles at 63 and 127 threads. About four hours a machine in holds and one more untimed (an
estimate; F.1).

**E.4 Correctness** (ADR-032 G.4 extended).

- *The oracle*: `Copier` (compiled for the tests) collecting the same heap: the same survivors up to
  isomorphism, every survivor's H1 word for word (A.2's settled header), the same L, IDs, weak
  referents, ephemerons and Symbols cleared, discarded references cleared, and the labels'
  contents.
- *The layout oracle*: a serial slide written for the tests (`slide_oracle`) gives every survivor's
  expected address; the compaction's heap equals it word for word at 1, 4, 8 and 15 threads, and at
  63 and 127 on the administrator's machines (`MT_COPY_COUNTS`; within WS-P10.2's visit, E.3).
- *The aligned comparison* (image level): `--gc-compact always` under `MANYTALK_GC_STRESS=10000`
  against the oracle build, per collection the cause, the words carved, the live words and the
  weak, ephemeron and Symbol counts, on S and F (ADR-032's notes of WS-R1P.1).
- *Determinism* (ADR-032 C.3's test): the reference seeds main repeats, under `always` and the
  tight grid, at 1 and 15 threads: the same collections and checkpoint traces; under `--heap-fixed`
  and the reference executor the same collection points with the copy and with `always`; Level 0's
  forms with compactions at 15 threads (A.8).
- *The heap verifier* (feature `heap-verify`, shared with ADR-033 D.4, built once by whichever of
  WS-RC0 and WS-Z3a runs first), after every
  collection in the tests and under stress: every header valid, every reference slot at an object's
  first word below the top of the active semispace (and the young zone's), the chunk table covering
  the carved words; before the slide, every reference of a marked object marked. (*Amended
  2026-12-11 by slice WS-K87*: the same checks, the objects walked twice and the slots'
  walk spread over the collection's threads; the amendment at the end.)
- *The roots' records* of A.5, compared at every compaction in every build, and the third visit in
  the test builds.
- *A bounded model check* of the slides' waits (`stateright`, `compact_model.rs` beside
  `copy_model.rs`), its ground truth the words each slide reads and writes, generated from object
  layouts (objects crossing regions, a large object over several), never the waits' own formula
  (the review's m2): no slide writes a word before it is read, every region slides, no state is
  stuck. And a test under an adversarial order, one thread taking the ready region highest first,
  where a missing wait overwrites deterministically. *Amended 2026-11-21 (D132; slice WS-RC6):*
  the model check runs the plan's shadows too — at caps of one and two regions, with pools of one
  and two buffers, a thread taking a shadow with a free buffer at any step, its slide into the
  buffer, the join and the copy back each a step — and checks that no copy back writes before its
  waits, that every buffer's words are its shadow's when copied back, and that every shadow ends
  copied back or in place, every buffer back. And the run's chain: a near-whole slide of n
  regions at T copy threads, a buffer each, runs its chain within n ÷ T + k + 64 regions at 4 and
  15 threads, and at 63 on the administrator's Linux machine.
- *Seeded defects*, each found by a named check:

  | Defect | Found by |
  |---|---|
  | A region's count one short (a slide before its waits) | the layout oracle, the verifier, the model check |
  | A reference slot not rewritten | the verifier, the oracle |
  | A root rewritten twice | the roots' records, new()'s assertion |
  | A root skipped in the second visit | the roots' records |
  | A holder that rebuilds its oop-keyed table in the mark visit | the roots' records |
  | `World`'s rebuild skipped in the rewrite visit | the third visit (test builds) |
  | A root into a discarded chunk left as it was, or cleared in the mark visit | the roots' records, the oracle (discarded references) |
  | A zoned heap's young root left at its from-space address | the roots' records, the third visit, the heap verifier |
  | A deferred key's H1 not restored at its claim | the oracle (H1 word for word), the census |
  | A deferred key's GC mark not cleared | the oracle at the next collection, the image's load test |
  | A large object's piece dropped by a full stack (a tiny stack, arrays over 256 slots) | the oracle, the verifier |
  | The dense prefix one region too high | the layout oracle |
  | A region's first object missed (its record wrong; an object over three or more regions) | the verifier, the layout oracle |
  | A discarded chunk's object marked | the oracle (discarded references, labels) |
  | A dead weak referent kept, an ephemeron not released | the oracle |
  | The bitmap not cleared between compactions | the oracle at the next compaction |
  | An overflow's rescan skipped (a tiny stack in the tests) | the oracle |
  | An `IdTable` entry dropped | the oracle (IDs) |
  | A label lost in the chunk table's rebuild | the oracle, the attempt tests |
  | A large object's pieces not all rewritten | the verifier |
  | A shadow's copy back not awaiting its waits (D132) | the model check (W), the overwrite's checks under the eager order |
  | A shadow's buffer returned before its copy back (D132) | the model check (W), the copy back's walk, the layout oracle |

- *The suites*: the image suite and GC stress under `always` at every thread count;
  `heap_limit.rs`: a live set above C/2 runs under `auto` and is out of memory under `never`, and
  out of memory falls at C′.
- *The stage gates* 6 to 8 at 300 seeds under `always` on the release machine, and at 1 000 seeds
  on both machines at the release.
- *An independent review* of the slide, its waits and the roots' two visits before WS-RC1 merges
  (ADR-031 B row 13's form).

**E.5 The outcome's form.** Statements per sample and setting. The build is accepted when (i)
every check of E.4 passes; (ii) at the default no counted sample compacts, and D92's numbers and
ADR-032 G.3's guard rows lie within the base's spread or layout range; (iii) every cell of the
tight grid is stated (runs or out of memory, its pause, share and memory). The administrator then
decides on these readings `budget` against `auto`, the dense prefix, whether D92 binds under a tight
ceiling, and, under zones, `always` for the old zone (B.6).

### F. The slices, the order and the machines (item 5)

**F.1 The slices.**

| Slice | What | Size | After | Machines |
|---|---|---|---|---|
| WS-RC0 | The roots' two visits: `Roots` told its visit, each of about twenty-two implementors checked and the oop-keyed rebuilds moved to the rewrite visit, the contexts of A.5, the roots' records; the heap verifier, unless WS-Z3a built it first (ADR-033 D.4); the layout oracle, a serial compaction of its own | M | 0.4.0 | Release machine |
| WS-RC1 | The compaction, at one thread first and then in parallel: marking on ADR-032's job (bits, pieces, the bounded stacks and their rescan, the regions' first objects), the summary, the slides and their waits, the serial steps (A.6), the side tables; `--gc-compact never` and `always`, `MANYTALK_GC_COMPACT`; the model check, the oracle tests, GC stress under `always`, the determinism test; the review before it merges | L | WS-RC0 | Release machine |
| WS-RC2 | When it runs and the memory: `auto` and `budget` (measuring builds), the bound C′, ĉ per method, the switch's give-back and the return, the side tables' pages between rounds, `--heap-fixed` under `always`, `collectGarbageCompacting` and `compactions`, `gc-log`; `heap_limit.rs`; the documents | M | WS-RC1 | Release machine |
| WS-RC3 | Windows' reservation arm (one view, the side tables' reservation and commit, a refused copy commit compacting, the decommit) and `--zeroed-semispaces`; run there | S to M | WS-RC2 | The administrator's Windows machine, about two hours, told a day ahead |
| WS-P10.1 | E.2's readings | M | WS-RC2 | Release machine, in holds: about five of at most 60 minutes (an estimate) |
| WS-P10.2 | E.3's readings, and E.4's oracles at 63 and 127 threads | M | WS-P10.1, WS-RC3 | The administrator's Linux and Windows machines: about four hours each in holds and one more untimed (an estimate), told a day ahead |
| WS-RCH | The release: documents, the gates on both machines (E.4) | S, and the gates | WS-P10.2 | Both |

Between L and XL in all (M, L, M, S to M, M, M and S): ADR-032's build, which started from a
prototype, was about L, and this one starts from none (the review's m11).

**F.2 The order.** After release 0.4.0, beside ADR-033's zoning round and independent of its
outcome. **Before J0**, for D99's reason: the compaction adds no barrier and moves objects only in
a stop, but a collection may now visit every root twice in one stop, compiled code's embedded
references and inline caches among them (A.5), which J0 takes as an input; built before the JIT,
it is compiled against, not retrofitted. The heap verifier is built once, by whichever of WS-RC0
and WS-Z3a runs first, and serves both (ADR-033 D.4, amended by this record); WS-Z3a's branch,
which never merges, takes the compaction from main if WS-RC1 has merged, else its old zone copies.

**F.3 The release** that carries it is a minor version (a collector's new behaviour, an option, a
diagnostics selector), as ADR-032 H's 0.4.0 was, planned by the integrator beside the zoning
round's first release (WS-Z0).

## Consequences

- A ceiling no longer needs twice the live words: under `auto` a live set up to about 98 % of
  `--heap-limit`, less its budget, runs, and `--heap-fixed` under `always` holds about 1.02 times
  its size instead of twice. The side tables cost 2.2 % of the carved words while the heap compacts.
- Nothing changes for a run whose threshold stays within the copying bound, today's bound less a
  few MiB: at the default the heap copies as ADR-032 built it. Compaction replaces out of memory,
  and runs where a copy's worst case would pass the ceiling, never otherwise. An earlier switch
  (`budget`) waits for its readings.
- Where it runs its pauses are longer than the copy's would be: about one to two times at the same
  threads (a judgement), the 1 GiB churn at 15 threads about 38 to 77 ms, the upper half, past
  D92's 50 ms, expected there since its garbage is scattered; with scattered garbage at high live
  fractions the waits bound its parallelism (A.4). Tight memory is paid in pause, as the
  administrator's limit chooses. A requested compaction makes the next copy pay first touch (B.4).
- The layout after a compaction is the same at any thread count, so collection points stay per
  seed and a compaction may use threads where Level 0's reference runs copy at one; the image's
  save keeps the copy's layout.
- Roots are visited twice in a compacting stop, the same oops in the same order, the mark visit's
  visitor writing nothing back and the rewrite visit's mapping each oop once, the two records
  compared in every build: a contract every holder keeps, and an
  input of J0 for compiled code's references.
- No barrier, no header bit, no level; the image format, the bytecode and the runtime layout are
  unchanged; the concurrent collector stays parked (D93) and with it ADR-030A I's compactor.
- With zones the old zone compacts by the same settings, nothing tenures in a compacting full
  collection, and the old zone's chunk table is one chunk.

## Amendments to earlier records (applied by the slices named)

- **ADR-033 E.3** (this record's branch, 2026-11-13): the settings and the rule (B), the two
  visits (A.5), nothing tenured in a compacting full collection (D.1, A.4's sentence for full
  collections read for copying ones), the slide's and the dense prefix's passes as the recording
  writers for old holders (D.1). **ADR-033 D.4** (this record's branch, 2026-11-13): the heap
  verifier built once, by whichever of WS-Z3a and WS-RC0 runs first (F.2). **ADR-033 E.4**:
  parallel marking answered (A.2), a note by the integrator at this record's merge.
- **[The engine plan](../archive/engine-plan.md)** (this record's branch, 2026-11-13): section 6's RC row
  (the slices, the order before J0, its size) and section 5's sentence on what J0 takes from it
  (A.5). J0's row gains "ADR-034 A.5's two visits" as an input, by the integrator at this record's
  merge.
- **ADR-001**: its table's "the forwarding pointer overlays H0 during compaction" reads "during a
  copy; a sliding compaction forwards from side tables (ADR-034 A.3)", and its notes gain the side
  tables beside the semispaces (WS-RC1, WS-RC2).
- **ADR-011** A.2 and `mt_heap::Roots`' rustdoc: two visits in a compacting stop, the same oops in
  the same order, the mark visit's visitor writing nothing back, oop-keyed rebuilds in the rewrite
  visit alone (WS-RC0).
- **ADR-023** D.1, D.3 and D.4: the index's marks undone at the claim and its leftovers taken by
  the bitmap in a compaction, the symbol table settled in place, the naming open in both visits
  (WS-RC1).
- **ADR-032**: A.5 (the compaction's steps, A.6), C.3 (c) (built beside the copy, for memory),
  G.4 (E.4's checks) by WS-RC1; E.2 and E.8 (the bound C′, ĉ per method), E.3 and F item 3 (the
  switch's give-back, the side tables' pages) by WS-RC2; E.3 (D113's give-back while compacting)
  by WS-RC2b.
- **ADR-024** B.6 and **ADR-027** B.2: the side tables' reservation on the arm, the bound under the
  switch (WS-RC3); the commit charge within the ceiling, the commit ahead capped at the room, a
  refusal past it inside the copy, the carve's step within its limit, and the switch's semispaces
  half the ceiling (WS-RC4; D124, D125). **ADR-032** E.8: its unit's "committed memory on Windows"
  held (WS-RC4).
- **ADR-019** and **ADR-020**: a note that labelled objects slide within their chunks (A.7;
  WS-RC1).
- `corpus/PRIMITIVES.md` and `RuntimeDiagnostics`' class comment (`collectGarbageCompacting`,
  `compactions`), `docs/understand/architecture.md`, `docs/maintain/development.md` (`--gc-compact`,
  `MANYTALK_GC_COMPACT`), `docs/learn/getting-started.md` (`--heap-limit`'s reach), `README.md` and
  `CHANGELOG.md` with each slice (WS-RC2; the integrator's files by their own rule).

## Open questions (the administrator's; decided on 2026-11-13 by D104, all as recommended)

The administrator, 2026-11-13: "I am fine with all recommendations. However, a question regarding
the compactor: how is he supposed to split work to execute in parallel?" The integrator answered
from A.2 to A.4 (a parallel mark on ADR-032's job; the summary by stripes of regions; the slide by
regions in the order of their waits, a region waiting only for the few below it that its
destination meets; both zones worked by every thread, the young copy inside the trace); E.2's
`compact` row reads how far that pays, and question 1's alternative (a), the slide on one thread
with the mark still parallel, stays open to the readings.

1. **The algorithm** (A): a parallel mark on ADR-032's job into a bitmap of live words; new
   addresses from prefix sums over regions of 2 048 words and blocks of 64, no forwarding word; an
   in-place slide of the regions in the order their waits allow, each object's references rewritten
   in the same pass, a deferred key's header settled at its claim; the roots visited twice, the
   same oops in the same order, compared in every build; the layout the same at any thread count;
   a panic aborts. *Recommended: yes.* Otherwise (a) one thread only, the parallel slide later on a
   reading (the 1 GiB churn's 1.15 GB live would then take about 0.4 to 0.8 s a compaction at the
   one-thread copy's 0.309 to 0.345 ms per MB, derived); or (b) the Compressor's fresh pages in the
   idle semispace's range, which flips, pays first touch and changes E.3's interface.
2. **When it runs** (B.1, B.2): `--gc-compact auto` by default. Each full collection copies where
   its worst case fits under the ceiling in touched pages (the active semispace's, the larger of
   the idle one's and the carved words with the tails, the side tables'; Windows granting its
   commit ahead), else compacts; the bound rises to C′ inside the round
   whose request does not fit (today's out of memory) and returns once a copy runs within the
   copying bound, today's bound less a few MiB. With `always` and `never`; `budget`, the earlier
   switch, read on the tight grid and decided on the readings. *Recommended: yes.*
3. **Memory** (C): the ceiling's unit unchanged with the side tables counted in it; the bound C′,
   about 0.978 of the ceiling, while the heap compacts; the idle semispace given back at the switch,
   the copy resumed by E's shrink; `--heap-fixed` copying unless `always`; under `always` the copy
   where the side tables are refused and the copy fits; under `--zeroed-semispaces` the same 4 GiB
   commit with a bound near 2 GiB. *Recommended: yes.*
4. **A requested compaction and its diagnostics** (B.4): `RuntimeDiagnostics
   collectGarbageCompacting`, which compacts and gives pages back (a copy under `never`), and
   `RuntimeDiagnostics compactions`. *Recommended: yes*, the selector's name the administrator's
   (VisualWorks' `ObjectMemory compactingGC` is the familiar one).
   *The name decided 2026-11-19 by D117*: `collectGarbageCompacting`; `compactingGC` is a bridge
   for the compatibility parcel.
5. **The dense prefix** (A.4, B.6): exact, no dead word left behind; a prefix that leaves some is
   decided on its reading. *Recommended: exact.*
6. **D92 under a tight ceiling, after a requested compaction and on the return to the copy** (E.1,
   B.2, B.4): the counted samples bind at the default, where nothing compacts; under `always` and
   the tight grid D92's numbers are reported beside the copy's, not counted; and the first touch of
   the copy after a requested compaction and of the first copy after `auto`'s return (about 52 ms
   per GiB live on the release machine) is reported, not counted, as ADR-032 G.1 treats a setup's.
   *Recommended: yes.* Otherwise they bind there too, and a ceiling's compaction or that first touch
   past 50 ms fails the build.
7. **Determinism** (A.8): compactions use the collection's threads also under the reference
   executor with a Level 0 form, a zoned heap's young copy inside them staying at one thread; the
   image's save keeps the one-thread copy and never compacts. *Recommended: yes.*
8. **Two zones** (D): the old zone by the same settings; a compacting full collection copies the
   young zone within itself and tenures nothing; `always` for the old zone decided on readings.
   *Recommended: yes.*
9. **The order and the slices** (F): after 0.4.0, beside the zoning round, before J0; WS-RC0 to
   WS-RC3, WS-P10.1 and WS-P10.2, between L and XL in all; the administrator's Windows machine for
   about two hours (WS-RC3) and both x86-64 machines for about five hours each (WS-P10.2), each told
   a day ahead; a minor release. *Recommended: yes.*

## What the record does not settle

- *The compaction's pause*: no reading exists; A.4's one to two times the copy is a judgement, the
  chains' bounds come from a model of scattered garbage, and the x86-64 machines' bandwidth under a
  stream of moves is unread (E.2, E.3).
- *The holders' two visits*: each `Roots` implementor is to be checked by WS-RC0; a holder whose
  trace has an effect beyond the visitor's would change A.5.
- *The switch's give-back* inside a pause: its time over many GiB (macOS's and Linux's `madvise`,
  Windows' decommit) is unread (E.2's `switch`).
- *The published techniques' details* are recollection (Context).
- *Linux's overcommit* for the side tables' reservation is unread, as ADR-032 E.9's is.
- *The copying bound's tails* in practice (B.2): how often a request served past the threshold
  makes a heap compact that today copies.

## Review findings and their resolution (2026-11-13)

An independent review of 9af4c6bb found 1 blocking, 3 major and 12 minor findings and 4 nits. Each
was checked against the code before it was acted on; none is rejected, one is corrected in a detail
(m4), and one alternative it offered is declined with its reason (m7). The integrator ruled on B1,
M1, M2, M3, m5, m10, m11 and the F.2 nit (2026-11-13), and the resolutions follow those rulings.
The branch was merged with main at a2fa781b (D103) first. A re-check of 03974978 (2026-11-13) found
all twenty resolved and m7's decline sound, and 1 major and 4 minor findings and 3 nits more,
each checked against the code and resolved in the last eight rows, "re-check (2026-11-13)".

| Finding | Checked | What was done, and where |
|---|---|---|
| B1, the ephemeron index corrupts surviving keys' headers in place | Confirmed: `EphemeronIndex::defer` marks a key's H0 and writes `key << 32 \| head` into its H1, the true H1 saved aside; the copy writes it into the to-space (`Job::fwd`) and drops the from-space; `drain` reads the H0 mark (`ephemeron.rs`, `gc_par.rs`) | A.2: the claimer of a marked H0 releases the waiters under the index's mutex, writes the H1 back and clears the mark before anything scans the object or reads its tag; released waiters on a list of the thread's own, never the bounded stack; `drain` by the bitmap; E.4: the oracle compares H1 word for word, two seeded defects; Context: the GC mark's one user; ADR-023 D.1 in the amendments (the integrator's ruling 1) |
| M1, `auto`'s switch has no pause, and its return can pass the ceiling | Confirmed: `reserve_after_collecting` returns from `lead` before `reserve` fails; a request after a collection may carve up to `allocation_bound` (`alloc.rs`) | B.1's table rewritten; B.2: the physical test at each full collection's start (twice the carved words, the tails and the side tables under C; Windows' commit ahead), `auto`'s copying bound, the request carried into the round and the switch in its pause, the return by the test; B.3, B.6, question 2, the Consequences (the integrator's ruling 2) |
| M2, a bounded stack can lose a large object's pieces | Confirmed from A.2's own text: a piece's object reads as scanned | A.2: a piece that finds the stack full is scanned at once, never left unpushed; E.4: a seeded defect with a tiny stack and arrays over 256 slots (ruling 3) |
| M3, a root skipped in the second visit goes undetected | Confirmed; and the record of addresses the fix names would fail on a sound holder: `World`'s trace hands each `resized` key through a local (`mt-interp`'s `lib.rs`) | A.5: each visit records the oops it is handed, in order, and the two records must be equal, a location known by its place in the order; a count and an order-sensitive digest in every build, the lists in the tests; the mark visit changes nothing, oop-keyed rebuilds in the rewrite visit alone; this replaces the double-visit detector and is the contract J0 inherits (A.5, F.2, the Consequences); E.4: seeded defects, a skipped root and a rebuild in the mark visit (ruling 3) |
| m1, the region records of an object over several region starts | Confirmed: "that region's record" | A.2: every region whose start lies inside the object; E.4: a seeded defect over three or more regions |
| m2, the model check's ground truth | Accepted | E.4: per-word reads and writes from object layouts, never the waits' formula; an adversarial order, the ready region highest first |
| m3, rung 10's pause understated | Confirmed: its replaced `Array`s lie anywhere in the retained heap | A.4 and the Consequences: its dense prefix near zero, the upper half past 50 ms expected there |
| m4, a copy on Windows can fail halfway | Confirmed, one detail corrected: past the commit ahead the refusal is `Job::carve`'s `expect` (an abort with helpers), not `handle_alloc_error`, which is the commit ahead's (`gc_par.rs`, `space.rs`) | A.9: stated, as today; B.2's test catches the commit ahead only |
| m5, first touch after a requested compaction | Confirmed (ADR-025 S4's rates) | B.4: about 52 ms per GiB on the release machine, 182 to 212 on x86-64; E.2's `switch` row reads it; question 6: reported, not counted, as ADR-032 G.1 treats a setup's (ruling 4) |
| m6, the load under `auto` | Confirmed: `load_configured` refuses a held heap whose copy's top reaches the bound (`image.rs`) | B.2: such a limit loads already switched, its first full collection compacting by the test; C.3's usage error |
| m7, zones: failed headroom repeats | Confirmed. Its alternative, tenuring after the slide, is declined: the room it would tenure into is the same room the headroom test found too small | D.1: stated, the out-of-memory regime a single zone meets as well |
| m8, zones and determinism | Confirmed: the young copy's layout follows the threads | A.8 and question 7: the young copy stays at one thread there, the old zone's mark and slide use the threads |
| m9, `--zeroed-semispaces` | Confirmed: the switch's semispaces are zeroed allocations committed whole (`manytalk`'s session) | C.4: the idle semispace cannot be given back, "within C at every moment" never held in that unit; the side tables a zeroed allocation committed whole |
| m10, side tables refused under `always` | Confirmed | C.4, B.1 and question 3: under `always` the copy where B.2's test passes, out of memory only where not (ruling 5) |
| m11, sizes and the administrator's machines | Accepted | F.1: WS-RC0 M, between L and XL in all; WS-P10.1 about five holds; WS-P10.2 about four hours a machine in holds and one untimed for the oracles at 63 and 127 threads; question 9 (ruling 6) |
| m12, D103 | Accepted | Context: D103 cited; memory reported, no criterion (E.1, E.5) |
| Nit, A.8's "does not depend on the method" | Confirmed: under the wall clock ĉ is read per method | A.8: under E.7's counts and `--heap-fixed` only |
| Nit, a save that does not fit | Confirmed: saves exist only in `build.rs` | A.8: a save copies whatever the setting, B.2's test does not apply, its moment's memory stated; M10 decides a run-time save |
| Nit, the GC mark's use | Confirmed (`header.rs`; read by the ephemeron index, the copy and the image's load alone) | Context |
| Nit, who builds the heap verifier | Confirmed: ADR-033 D.4 had WS-Z3a build it | F.2, F.1, E.4 and ADR-033 D.4 amended: built once by whichever of WS-RC0 and WS-Z3a runs first (ruling 7) |
| N1, re-check (2026-11-13): the first visit's visitor can change a root | Confirmed: with zones it forwards young roots (D.1); a discarded root is cleared by the copy's `fwd` (`GcStats::discarded_refs_cleared`); `World`'s `resized` is rebuilt by value (`mt-interp`'s `lib.rs`) | A.5: the mark visit's visitor writes nothing back; the rewrite visit's maps each oop once (a discarded target to `nil`, a young from-space oop through its forwarding header, a compacted one by new()), the other choice argued against; A.2's root clearing, D.1's roots; E.4: seeded defects, a discarded root and a zoned young root |
| N2, re-check (2026-11-13): a holder dropping what the rewrite wrote | Accepted | A.5: a third, read-only visit in the test builds, equal to the rewrite's mapping of the first record element by element; E.4: `World`'s rebuild skipped as a seeded defect |
| N3, re-check (2026-11-13): the test in carved words, the ceiling in touched pages | Confirmed: ADR-032 E.8 counts touched pages, kept in `RuleState`'s marks (`gc.rs`) | B.2's test in touched pages: the active semispace's, the larger of the idle one's and the carved words with the tails, the side tables'; the return waits for E.3's give-back while compacting; question 2 |
| N4, re-check (2026-11-13): the copying bound's tails | Confirmed: the threshold sits above the last copy's top (`place_threshold`) | B.2: C/2 less the last copy's tails, the TLAB tails and half the next copy's tails |
| N5, re-check (2026-11-13): the index under two zones | Confirmed: `EphemeronIndex::defer` keys by one space's word index (`ephemeron.rs`) | D.1: each key's zone recorded with its word index, a young key released by the copy's claim, an old one by its marking claim |
| N6, re-check (2026-11-13): released waiters and the phase's end | Confirmed: the copy's lane counts `released` as work (`gc_par.rs`) | A.2: the claiming thread stays busy until its list is empty |
| N7, re-check (2026-11-13): a requester that did not lead | Confirmed: `reserve_after_collecting` retries and leads a round of its own (`alloc.rs`) | B.2: its switch costs a second full collection's pause |
| N8, re-check (2026-11-13): the return's first touch | Confirmed: no touch ahead is planned while compacting (C.5) | B.2's return and C.5 state it; question 6: reported, not counted, beside the requested compaction's |

## Implementation notes of slice WS-RC0 (ADR-034 A.5, E.4; 2026-11-18)

On branch `ws-rc0` from main dff22c19 (the administrator, 2026-11-17 23:57: "Please go on."), on the
release machine. Sliding compaction's first slice: the roots told their visit and checked against
A.5's contract, the roots' records, the heap verifier and the layout oracle. Nothing compacts in a
shipped build yet (WS-RC1); nothing changes for the copy.

**`Roots` told its visit.** `mt_heap::Roots::trace(&mut self, visit: Visit, visitor)`, the visit
one of `Visit::Copy` (a copy's one visit), `Mark` and `Rewrite` (a compaction's two) and `Read`
(the test builds' third visit, and every look at the roots outside a collection: an image save's
enumeration of its persisted roots, the tests'); `Visit::rewrites` is true for `Copy` and
`Rewrite`. A required parameter rather than a provided method, so that every implementor and every
wrapper passes it on (a wrapper that dropped it would hand its holders the copy's visit). The
contract is the trait's rustdoc: the same locations in the same order in every visit of one stop,
nothing chosen by what an earlier visit's visitor did, a structure keyed by oops rebuilt only where
the visit rewrites and its order kept across the rebuild, the weak policy's reports, the ephemeron
roots' naming and the emptying of caches allowed in every visit. `WorkerSlot::trace_lent`,
`Scheduler::trace_roots`, `SharedTables::trace_roots`, `Level0Table::trace` and `World::trace`,
which call a holder's trace or rebuild, take the visit too.

**The implementors and their verdicts.** Every implementor in `crates/*/src` and in the tests,
read against A.5's contract; none needed A.5 changed.

| Implementor | What it hands | Verdict |
|---|---|---|
| `Oop`, `Vec<Oop>`, `&mut T`, `RootSet` (`mt-heap`) | itself, in order; `&mut T` passes the visit on | plain |
| `Several` (`mt-heap`'s `alloc.rs`: what a worker lends) | its holders in order | wrapper, passes the visit on |
| the heap's own: `nil`, the image root, `ClassTable::trace` (not `Roots`) | each class's name and object, its descriptor only when set — no mapping turns a set word into 0 | plain; WS-RC0's oracle visits them in each visit, in the copy's order |
| `Process` (`mt-process`) | the object, the stack, the frames and their native states, authorities, bindings, locals, handlers, the reserved exhaustion and failure (only when not null: stable, no mapping makes a reference null), the attempt record, the pending count, its Level 0 table, the state | plain. Effects beyond the visitor's: the report of a process inside an attempt (A.5's context, open in each visit) and the undo log's filter cleared in each visit, idempotent and no location (as the interpreter's caches) |
| `Level0Table::trace` (through `Process`) | each slot's temporaries, method and result, and its shell's `Roots::trace` with the visit | plain |
| `Interpreter` (`mt-interp`) | the special oops, selectors, scratch, pinned, parked processes, outcome and actor symbols; with `traces_shared` the authority tables, the `World`, the scheduler's processes and the ledger's records | plain; the method and operation caches emptied in each visit (A.5) |
| `World::trace` (through `Interpreter`) | outcomes, pending settlements, sequential lendings, orphaned families, the weak tables' objects, the resized objects' keys | **its keyed table rebuilt**: before WS-RC0 drained and refilled at every trace, a hash table's order; now rebuilt where the visit rewrites alone, its keys in the order of their first resize, kept across the rebuild (`Resized`) |
| `Scheduler::trace_roots` (`mt-sched`) | every slot's process, by sorted pid | plain, passes the visit on |
| `SharedTables::trace_roots` → `AuthorityTables` (`mt-authority`) | regions' controls (a map by region id), live grants' coverage, the access queues' storages | plain: no map is keyed by an oop, none changes while the world is stopped. (Since 2026-12-26 the access queues are found by their storages' oops. The visit still walks the table of the queues; a visit that has rewritten one enters the map again in place, whose order no visit sees) |
| `Ledger::trace_roots_with` (through `actors::trace_ledger`) | children, endpoints, scopes, leases, actors — an idle unheld actor named as an ephemeron root, its locations not visited | plain: the naming is A.5's context, open in each visit; `is_collectable` cannot change between them |
| `Both` ×2, `BothRoots`, `Both` (`mt-interp`'s `lib.rs`, `actors.rs`, `numbers.rs`, `system.rs`) | their holders in order | wrappers, pass the visit on |
| `Values`, `DeclarationRoots`, `Pair` (`mt-values`) | none; a caller's holder and locals; two holders | plain / wrappers |
| `BuilderRoots`, `LiveRoots` (`mt-boot`) | handles, Symbols by name (a `BTreeMap`); a caller's holder and handles | plain / wrapper |
| Tests: `Holder`, `InsideAttempt`, `StandInRoots` (`mt-heap`'s properties); `Logs`, `FnRoots`, `Frozen`, `InsideAttempt` (`mt-authority`); `ProcRoots`, `Lent`, `Kept`, `AttemptRoots` (`mt-conformance`); `Held` ×2 (`manytalk`) | their fields in order; a report or ephemeron roots named | plain |

Seventeen implementors in the crates' sources and thirteen in the tests, beside the heap's own
roots. One rebuilds a structure keyed by oops, `World`; the effects beyond the visitor's are the
caches emptied, the undo filter cleared and the two contexts A.5 opens in each visit.

**`World`, and what A.5 did not say.** A.5 moves an oop-keyed rebuild to the rewrite visit. The
third visit asks more: the rebuilt structure must hand its keys in the first visit's order, and a
hash table refilled from the moved keys does not (`slide_tests`'
`a_table_refilled_in_every_visit_as_world_did_is_caught_by_the_third_visit`). So `World`'s table
keeps a hash map by the raw oop for the indexed-size reads — one lookup, as before — and beside it
the keys in the order of their first resize, which every visit walks and a rewriting visit maps in
place. Two keys a rebuild maps to one oop (two objects of a discarded chunk
to `nil`) stay two entries of the order; `basicResize:` is forbidden in a transaction, so no
resized object should lie in a discarded chunk. A finding: before this slice the copy visited the
resized objects in the hash table's order, which its random seed changed from run to run; it now
visits them in a fixed order.

**The contexts** (A.5). Each visit opens `weak::begin_reports` and `ephemeron::begin_naming` on
the leader and closes them; the first visit's reports go to the weak policy and its namings to the
fixpoint, the second's and the third's are dropped, and the named pairs are mapped after the
summary and settled after the slide (`EphemeronRootTable::settle`).

**The roots' records** (A.5, A.9; `mt_heap::roots`). `RootRecord` notes each oop a visit is
handed: a count and an order-sensitive digest (`mix64` of the digest rotated and the oop), and in
the test builds the oops themselves (`TEST_BUILD`: the unit tests and `heap-verify`).
`RootRecord::compare` names the first difference — the position and both oops, or the counts, or
the digests where nothing more is kept. The rewrite visit records each oop before it maps it, and
records what it wrote back; the read-only third visit is compared with that, element by element. A
difference panics, naming it; WS-RC1's compaction runs inside `or_abort`, where a panic is the
abort A.9 asks for. `mt_heap::check_visits` runs the three visits over one holder outside any heap,
the contexts open, for the holder's own crate's tests: `World` and `Process` are checked so
(`mt-interp`'s `world_tests`, `mt-process`'s
`a_process_hands_the_same_oops_in_every_visit_of_a_compaction`). The type is compiled in every
build, for WS-RC1's compaction; today only the test builds compact.

**The heap verifier** (E.4; ADR-033 D.4; `mt_heap::verify`, the feature `heap-verify`, never
shipped, and the unit tests). After every collection — the copy's in `collect_world` and the
oracle's —, the world still stopped: the chunk table a sorted partition of the carved words with no
discarded chunk left; every header of an assigned format kind, neither GC bit set, its object
within its chunk's top; every reference slot at an object's first word below the active
semispace's top, which also catches a reference into the idle semispace; the heap's own roots so
too; the `IdTable` naming exactly the objects whose header has the ID bit. A fault panics, naming
it. The hook for the check before a slide is `verify::verify_marked` (every reference of a marked
object marked); the oracle calls it over its own marks, WS-RC1's mark will. Its cost in the tests,
read once each on a machine other slices were using (indicative, no timing): `cargo test -p
mt-heap`'s unit tests 4.2 s before, 5.1 s with it and the new tests; the property tests with
`--features heap-verify` 23.8 s against 16.6 s, which `scripts/check.sh` now runs.

**Beside WS-Z0's `barrier-verify`** (ADR-033 B.8; main merged at 6a4a6e31). The two test
builds run in one build: after a copy the heap verifier follows barrier-verify's snapshot, and the
layout oracle's path runs barrier-verify's check before its compaction and its snapshot over the
compacted space after it, so that an interval's slots are compared across a compaction too;
`scripts/check.sh` lints the two features together. Read with `manytalk --features
barrier-verify,heap-verify` under `MANYTALK_SLIDE_ORACLE=1` and `MANYTALK_GC_STRESS=10000`, every
collection compacting: the image suite passed under the reference executor (1 728 tests, 1 163
intervals verified, no store bypassed the site) and at 15 workers (1 728, 1 166 intervals).

**The layout oracle** (E.4; `mt_heap::slide_oracle`, the tests and `heap-verify`). A serial
sliding compaction in the copy's round (`collect_world` hands it the collection when asked:
`Heap::collect_by_slide_oracle`, `slide_oracle::set_slide_oracle_always`, and in the unit tests a
switch per thread): the mark into a bitmap of every live word (A.2: the claim sets the first word's
bit and settles a deferred key's header in place, its GC mark cleared and its true H1 written back;
the scan sets the other words' bits), the roots' first visit, the ephemeron roots, the weak policy,
the fixpoint, the symbol table settled in place and the weak pass as the copy runs them; the check
before the slide; A.3's summary — per region of 2 048 words the live words below it, per block of
64 the live words before it in its region, new(A) from three loads and a popcount —; the roots'
second visit and the records' comparison; the named pairs mapped; the `IdTable` rekeyed; the chunk
table rebuilt (each chunk's live words [new(start), new(top)), empty and discarded chunks dropped,
neighbours of one label merged: A.7); the slide in address order, each object moved down and its
reference slots rewritten from the tables alone, each destination checked against the running sum
of the sizes before it; the install without a flip, the top lowered to the live words; the third
visit, each reference it is handed also checked to be a live object's first word; the verifier.
Its threshold is the rule's over the live words with no pages planned (WS-RC2's).

Its tests (`mt-heap`'s `slide_tests`, 17): new(A) against a naive count over random bitmaps of up
to ten regions; the copy's test heap with a symbol table and a chain of fifty ephemerons, each
deferred and released in turn, compacted twice beside `Copier`'s two copies of the same heap —
the same objects, words, weak referents, values, ephemerons and discarded references cleared, the
same Symbols dropped and the next threshold, the graph equal up to isomorphism with every H1 word
for word, every ID, the survivors from the base with no gap and in their old address order, the
kept label's objects within its ranges, fewer of them —; copies and compactions alternating over
one heap with allocation between; a workload whose collections fall at the same allocations, with
the same counts, whether every one copies or compacts (A.8); a parked and an idle worker's lent
roots visited twice and rewritten once; a sound holder of an oop-keyed table; a root into a
discarded chunk cleared in the rewrite visit and counted.

**The seeded defects of E.4 this slice catches**, each a test that expects its check's panic:

| Defect | Test | Caught by |
|---|---|---|
| A root rewritten twice | `a_root_rewritten_twice_is_caught_by_new_s_guard`; where nothing moves, `…where_nothing_moves_is_caught_by_the_records` | new()'s guard (its second mapping finds new(x) unmarked); the records where new(x) is x |
| A root skipped in the second visit | `a_root_skipped_in_the_rewrite_visit_is_caught_by_the_records` | the records |
| A holder rebuilding its oop-keyed table in the mark visit | `…in_the_mark_visit_is_caught_by_the_records` (a fresh hash table each visit); `…refilled_in_every_visit_as_world_did…` | the records; the third visit where the mark visit's refill kept the order |
| `World`'s rebuild skipped in the rewrite visit | `mt-interp`'s `a_world_that_skips_its_rebuild…`; `mt-heap`'s `a_rebuild_skipped_in_the_rewrite_visit_is_caught_by_the_third_visit` | the third visit |
| A root into a discarded chunk cleared in the mark visit | `a_discarded_root_cleared_in_the_mark_visit_is_caught_by_the_records` | the records |
| A root into a discarded chunk left as it was | `a_discarded_root_left_as_it_was_is_caught_by_the_third_visit` | the third visit's check that a root is a live object's first word (E.4 names the records and the oracle's discarded references; the records cannot see it, the rewrite visit having handed the oop it kept) |
| A reference slot not rewritten | `a_reference_slot_not_rewritten_is_caught_by_the_verifier` | the verifier |

The roots.rs unit tests seed the same defects into a holder under `check_visits`, and
`the_verifier_names_a_reference_into_an_object_and_a_header_with_a_gc_bit` makes the verifier's
faults by hand.

**Nothing changes for the copy.** The copy's text changed in two places, each passing
`Visit::Copy` to the roots' trace (`gc_par.rs`, `copier.rs`), and in `collect_world` the oracle's
dispatch and the verifier's call, both compiled into the test builds alone; the image save
enumerates its persisted roots as `Visit::Read`. The per-object paths — the claim, `fwd`, the scan,
the carves, the join — are the same text, so no reading of G.2's `heap` row was taken: the change on
the copy's path is one more argument to each holder's trace, a few dozen calls a collection on the
leader, and `World`'s table walked in a vector's order instead of a hash table's. Shown:
`cargo test -p mt-heap` in debug and `--release` (the copy against `Copier` at 1, 4, 8 and 15
threads; green), the image suite under both executors (`scripts/check.sh`), and on this Mac, under
the measuring lock, the release gate's step 1d's comparisons with an oracle build of this branch
(`--features copier-oracle,gc-log`): `tools/gc_checks.py aligned` over the suite (`Copier` twice
repeating all 947 collections, each of 1, 4, 8 and 15 threads equal to it over all 947,
1 557 758 372 words copied) and over the fixpoint (2 904 collections, 5 831 037 114 words, 0
differences, at every count), and `determinism` over the interleaving rows' seeds 1..300 at 15
threads, under the heap rule with `MANYTALK_GC_STRESS=1000` (13 973 collections) and under
`--heap-fixed 16M` (600): every seed repeated at one thread and alike at 15 threads and under the
count-up. All passed.

**The image suite under the oracle** (`manytalk --features heap-verify`, `MANYTALK_SLIDE_ORACLE=1`,
`MANYTALK_GC_STRESS=10000`; under the measuring lock, so that the runs disturbed no other slice's
checks): every full and requested collection compacted by the layout oracle — the runtime's
holders as they are, the interpreters, processes, scheduler, ledger with its actors named as
ephemeron roots, authority tables, `World` and the stopped workers' lent roots — the records
compared, the third visit and the verifier after each. Under the reference executor 1 728 tests
passed, none failed, 130 skipped, in 60 s; under the parallel executor at 15 workers the same in
47 s. The same binary copying, the verifier after every copy: the same counts in 58 and 39 s. An
allocation loop of 200 000 Strings under the same stress collected 169 times either way, at the
same live words after the last (2 490 086, A.8's collection points), the serial oracle's longest
pause 207 ms against the copy's 79 ms (a test's tool, no reading).

**Departures.**
- The third visit also checks that each reference it is handed is a live object's first word, so
  that a discarded root the rewrite visit kept is found in the visits themselves (above).
- The oracle takes the fixpoint's leftovers by the index's H0 marks (`EphemeronIndex::drain`), not
  by the bitmap (A.2): it clears a key's mark at the key's claim, so the two are the same keys.
- `World`'s table keeps the order of the first resize (above), beyond A.5's "rebuilds it in the
  rewrite visit alone".
- `Visit::Read` serves the image save's enumeration and the tests' looks as well as the third visit.
- No CHANGELOG line: nothing a user of ManyTalk sees changes (a test build and an internal trait).

**Findings.**
- A.5's third visit needs every rebuild keyed by oops to keep its order (`World`, above); a hash
  table's own iteration does not.
- The copy's order over the resized objects was random from run to run (above); it is fixed now.
- Before the oracle's checks, a dense heap hides a root rewritten twice from new()'s guard, since
  new(x) is x; the records find it there.

## Implementation notes of slice WS-RC1 (ADR-034 A, B.1, E.4; 2026-11-18)

On branch `ws-rc1` from main 9645458c (the administrator, 2026-11-17 23:57: "Please go on."; D102,
D104), on the release machine. The compaction itself, at one thread and in parallel, behind
`--gc-compact always`; the shipped default stays `never`, today's copy, until WS-RC2's `auto`.

**What was built** (`mt_heap::compact`; `HeapConfig::compaction`, `serial_copies`).

- *One stop, four phases* (A.1). Under `Compaction::Always` every full and requested collection
  compacts in the copy's round (`collect_world`), an image's save and the count-up's copies still
  copying (A.8). The job is ADR-032's — the heap's `JobSlot` and `Helpable`, the stopped workers
  first, then the copy threads, private stacks, donation deques, the phase word
  `generation << 32 | registered << 16 | busy` and `left` —, its protocol's text repeated in
  `compact` so that the copy's code is untouched; `copy_model.rs` checks that protocol. Its work
  items: an object to scan, a slice of slots to visit, a range of chunks to rescan, a stripe of the
  summary's count or fill, a region to slide, a slice of a moved object's slots to rewrite, a
  stripe of the side tables to clear. The thread count is ADR-032 D.4's per collection.
- *Marking* (A.2). A claim is an atomic or of the object's first-word bit; its winner settles a
  deferred key's header (its waiters released under the index's mutex onto a list of its own, its
  true H1 written back, its GC mark cleared by a release store) and pushes the object, or, its
  stack at 64 Ki items, leaves it claimed and sets the phase's overflow flag. Who scans is decided
  by a second atomic or, of the H1 word's bit, so that a rescan and a pop never scan one object
  twice; the scanner sets the other words' bits (an or on the bitmap words it shares, a store on
  those wholly inside), writes the object's end into the record of every region whose start lies
  inside it, notes its tag and visits its slots a piece of 256 at a time, the rest pushed as one
  item and visited at once when the stack is full (M2). After a phase that overflowed, a rescan
  phase walks the collection's chunk table by headers, a stripe of about 1 MiB of chunks an item,
  and scans every object whose H0 bit is set and H1 bit clear — one whose H0 still carries a
  deferred key's mark is being settled by its claimer, which pushes it or overflows again —,
  repeated until no phase overflows (`GcStats::mark_rescans`). The ephemeron roots, the weak policy,
  the fixpoint (a key's state its bit; the leftovers the keys whose bit is clear,
  `EphemeronIndex::drain_unmarked`), the symbol table settled in place and the weak pass in place
  follow as the copy runs them (A.6). In the test builds `verify::verify_marked` runs before the
  summary.
- *The summary* (A.3). Stripes of 64 regions, in parallel: each region's live words (popcounts),
  its blocks' offsets, where its objects begin (the larger of its start and the end its record
  holds, the record then replaced) and its first object (the next set bit from there within the
  region), and each stripe's total; the leader scans the totals; stripes fill each region's D(r).
  The dense prefix is exact: the regions below the first dead word (the first region whose words
  are not all live, then its first clear bit). Then on the leader the two sweeps of A.4 over the
  regions that hold an object, `compact::plan_slides`: W(s) = [new(first(s)), new(first(next))),
  where new(first(s)) is D(s) and the words of the object over the region's start — no popcount —;
  the regions s waits for are a range of the list, found by two pointers since both bounds rise
  with s, and the range each region unblocks by two more. The side tables are A.3's: one bit a
  word and one word more, 16 bits a block, a record of 40 bytes a region (destination, where its
  objects begin, its first object's offset, its count, the range it waits for and the range it
  unblocks) — 360 bytes per 16 KiB, three zeroed allocations made at the first compaction over the
  semispace's reservation (C.4) —; the sweeps add a transient list of 4 bytes per region that holds
  an object.
- *The slide* (A.4, A.5). The roots' second visit on the leader before any slide, each oop mapped
  once (a discarded chunk's object to the new `nil`, counted; an oop of the semispace to new(oop),
  its bit asserted in every build), the records compared in every build — count and
  order-sensitive digest, the whole lists in the test builds —, the named ephemeron roots' oops
  mapped, the `IdTable` rekeyed and the chunk table rebuilt (A.6, A.7). The regions that wait for
  none are the first work, the lowest taken first; a region's objects are read where they lie in
  address order, each moved down to new(A) unless the region lies in the dense prefix, and its
  reference slots rewritten from the tables alone — a body over 256 slots moved whole and its
  slots rewritten in pieces pushed as work, at every thread count —; a region that finishes lowers
  the counts of the regions it unblocks (`fetch_sub` with acquire and release) and pushes those
  that reach zero. Every region that holds an object slid (asserted).
- *The install*. No flip: the top lowered to the live words, the chunk table and the `IdTable`
  installed, the ephemeron roots settled, the census's hooks, the rule's threshold
  (`rule_after_compaction`, no pages planned, C.5) with no tails, the statistics (`GcStats`'
  `compactions`, `words_moved`, `mark_rescans`, `last_dense_prefix_words` beside the copy's
  counts), a `gc-log` record of the copy's form whose to-space top is the live words. In the test
  builds the roots' third visit, its oops each a live object's first word, and the heap verifier.
- *A panic aborts* (A.9) at any thread count: the leader's steps run under `compact::or_abort` in
  the frame that owns the job, every helper's part under it too, with a message of the
  compaction's own.
- *The settings* (B.1): `--gc-compact never|always` and `MANYTALK_GC_COMPACT`, the option first,
  for `run`, `test`, `serve` and `verify --fixpoint`, read by `manytalk`'s session alone; not a
  build option; another word a usage error. Question 7: under the reference executor with a Level 0
  form every copy stays at one thread (`HeapConfig::serial_copies`) while a compaction takes the
  collection's threads, the count-up running for them under `always`.
- *Windows' reservation arm* (A.9, C.4): one view of the active semispace for the whole stop; the
  side tables are zeroed allocations over the carved words (twice them, at least 1 Mi words,
  grown when a later top passes them), committed when made — compiling and correct, unmeasured;
  their reservation committed ahead is WS-RC3's. A refusal on any platform leaves the collection to
  the copy (C.4's `always`; B.2's test is WS-RC2's), at one thread under `serial_copies`.

**Nothing changes for the copy, or for the mutator, under `never`.** The copy's text is untouched
but for two lines in `collect_world` — a branch on `HeapConfig::compaction`, and the copy that
stands in for a refused compaction keeping one thread under `serial_copies` — and one in
`collection_threads` (`serial_copies`); the allocation path, the store site and the safepoint are
as they were, and `SharedHeap`'s fields keep their offsets (the departures below). The image suite
under `never` passed as before, and the release gate's step 1d's copy parts all passed on this
branch (below).

**The checks of E.4 that are this slice's.**

| Check | Where | Result |
|---|---|---|
| The oracle, `Copier` collecting the same heap | `compact_tests`' `the_compaction_keeps_what_the_copy_keeps_at_every_thread_count`: the fixture of `slide_tests` (40 000 objects, a symbol table, a chain of fifty ephemerons, a kept and a discarded label) collected twice at 1, 4, 8 and 15 threads | the same counts, live words, IDs, weak referents, ephemerons, Symbols and discarded references cleared, the graph up to isomorphism with every H1, the kept label's contents |
| The layout oracle, word for word | `the_compaction_equals_the_layout_oracle_word_for_word_at_every_thread_count`, the same fixture | equal at every count, both rounds: every word below the top, the chunk table, the `IdTable`, the roots, the counts |
| Collection points (A.8) | `compactions_fall_where_copies_fall_at_every_thread_count`: under the floor, the rule on counts and `--heap-fixed` | the copy's allocations and counts at every count |
| The aligned comparison, S and F | `tools/gc_checks.py aligned --gc-compact always`: the oracle build, `Copier` twice against the compaction at 1, 4, 8 and 15 threads, `MANYTALK_GC_STRESS=10000` | equal over all 947 collections of the suite (1 557 758 372 live words) and all 2 904 of the fixpoint (5 831 037 114 words, 0 differences) at every count, every collection compacted |
| Determinism under `always` at 1 and 15 threads | `tools/gc_checks.py determinism --gc-compact always`: the interleaving rows' seeds 1..300 at one thread twice, at 15 and under the count-up, and each seed once more copying at one thread | under the rule (`MANYTALK_GC_STRESS=1000`) 13 973 collections and 18 900 traces, under `--heap-fixed 16M` 600 collections: every seed repeated, alike at 15 and under the count-up, and alike to its copy |
| The heap verifier after every compaction | the unit tests (every compaction of `mt-heap`'s tests); `scripts/check.sh`'s suite under `--gc-compact always`, `MANYTALK_GC_STRESS=10000` and 15 workers with the `barrier-verify,heap-verify` build | no fault: 1 728 passed in 40 s, every collection compacted and verified, the roots' third visit at each; barrier-verify compared 1 138 intervals across them, no store bypassing the site |
| The roots' records and the third visit | every compaction; the third visit in the test builds | (the seeded defects below) |
| The model check | `mt-conformance`'s `compact_model.rs` | 100 layouts, five by hand (objects crossing regions, a large object over three regions and one over four, garbage first, a dense prefix) and 95 generated, two threads over every one and three over the hand-written ones, 9 947 states: no slide writes a word before it is read, no state stuck; its two seeded defects found (waits one short: 75 layouts; an unblocked range one short: 100) |
| The adversarial order | `the_adversarial_order_lays_the_heap_out_as_the_oracle` | equal to the layout oracle |
| Helpers take part | `a_compaction_at_4_and_15_threads_is_shared_by_its_helpers` (the review's m2): eight compactions of the fixture at 4 and at 15 threads, the copy threads with the heap | at least two threads did a compaction's work at each count |
| The overflow and its rescans | `a_tiny_marking_stack_overflows_into_rescans_that_mark_everything`: a stack of four items at every count | rescans in every compaction, equal to the layout oracle |
| The image suite and GC stress under `always` | the release binary: the reference executor at 1, 4, 8 and 15 copy threads, 15 workers, `MANYTALK_GC_STRESS=10000` at 1 and 15 threads and 15 workers; step 1d's GC stress (`MANYTALK_GC_STRESS=2000`) under both executors | 1 728 passed, 0 failed, 130 skipped each, as under `never` |
| Repetition | `compact_tests` 20 times in `--release` | all passed |
| A panic aborts | `a_panic_inside_a_compaction_aborts_the_process`: a corrupt slot, a child process at 1 and 4 threads | `SIGABRT` with the compaction's message |

**The seeded defects of E.4's table**, each a test of `compact_tests` with a switch of its own
(`compact::seed_defect`, a one-thread compaction that unwinds instead of aborting):

| Defect | Test | Caught here by |
|---|---|---|
| A region's count one short | `a_regions_count_one_short_…_under_the_adversarial_order`: every waiting region one short, the ready region taken highest first | the overwritten words read again inside the slide (`Space::index`'s assertion); `compact_model.rs`' (W) |
| A reference slot not rewritten | `a_reference_slot_not_rewritten_is_caught_by_the_verifier` | the verifier |
| A root rewritten twice | `a_root_rewritten_twice_is_caught_by_new_s_guard_and_by_the_records` | new()'s guard; where nothing moves, the records |
| A root skipped in the second visit | `a_root_skipped_and_a_rebuild_in_the_mark_visit_are_caught_by_the_records` | the records |
| A holder that rebuilds its oop-keyed table in the mark visit | the same test (a fresh hash table each visit) | the records |
| `World`'s rebuild skipped in the rewrite visit | `a_rebuild_skipped_in_the_rewrite_visit_is_caught_by_the_third_visit` (a holder of its form) | the third visit |
| A root into a discarded chunk cleared in the mark visit, or left as it was | `a_discarded_root_cleared_in_the_mark_visit_or_left_is_caught` | the records; the third visit (no live object's first word) |
| A deferred key's H1 not restored at its claim | `a_deferred_keys_h1_not_restored_is_caught_by_the_oracle` (the fixture's chain) | the layout oracle, word for word |
| A deferred key's GC mark not cleared | `a_deferred_keys_gc_mark_not_cleared_is_caught_by_the_verifier` | the verifier (a GC bit after the collection), before any next collection |
| A large object's piece dropped by a full stack | `a_large_objects_piece_dropped_by_a_full_stack_is_caught` (a stack of four; objects of 600, 9 000 and 70 000 slots) | the check before the slide |
| The dense prefix one region too high | `the_dense_prefix_one_region_too_high_is_caught_by_the_layout_oracle`: small survivors after the first dead word in its region, the test build's own checks after the compaction quiet (`compact::quiet_here`) | the layout oracle; beside it, with a large object after the dead word, the overwritten words read again inside the slide (`Space::index`) |
| A region's first object missed (an object over three or more regions) | `a_regions_first_object_missed_is_caught` (records past the second region left unwritten) | the verifier before the slide (each region's first-object record against a walk of the marked objects, since the review's m1); before that check, the slide's header read inside the large object (the shape's `expect`) |
| A discarded chunk's object marked | `a_discarded_chunks_object_marked_is_caught_by_the_oracle` | the verifier (the chunk table), before the oracle's counts |
| A dead weak referent kept | `a_dead_weak_referent_kept_and_an_ephemeron_not_released_are_caught` | the check before the slide |
| An ephemeron not released | the same test | the check before the slide |
| The bitmap not cleared between compactions | `the_bitmap_not_cleared_is_caught_at_the_next_compaction` | the next compaction: in a debug test build the symbol array's claim, its bit stale |
| An overflow's rescan skipped | `an_overflows_rescan_skipped_is_caught` (a stack of four) | the check before the slide |
| An `IdTable` entry dropped | `an_id_table_entry_dropped_is_caught` | the verifier (the `IdTable` against the ID bits) |
| A label lost in the chunk table's rebuild | `a_label_lost_in_the_chunk_tables_rebuild_is_caught_by_the_oracle_and_the_attempt_ranges` | the layout oracle (the chunk table); the kept label's ranges gone |
| A large object's pieces not all rewritten | `a_large_objects_pieces_not_all_rewritten_are_caught_by_the_verifier` | the verifier |

The check before the slide (`verify::verify_marked`, E.4's "before the slide, every reference of a
marked object marked") is the first to meet four defects E.4 gives to the oracle; it is a test
build's check, and in a release build the oracle and the verifier would see them.

A zoned heap's young root (E.4's row) has no zone to seed: nothing zoned is built (D).

**E.4's determinism as written** (the integrator's condition of 2026-11-18). Under `always` with the
rule and with `--heap-fixed`: the test of C.3, each seed also run as a copy at one thread whose
collection points, results and traces must be the compactions' (A.8). Level 0's forms with
compactions at 15 threads: `Conformance-LevelZero` under each form over seeds 1..300 with
`MANYTALK_GC_STRESS=1000`, its copies at one thread and its compactions at the cores less one
(question 7): restricted 19 216 collections and 2 400 traces, broad 30 825 and 4 800, every seed
repeated at one thread and alike at 15 threads — every compaction of the 15-thread runs planned
at 15 — and under the count-up. **The tight grid cannot be read yet**: under
`always` this slice keeps the threshold's bound at half the ceiling, so the grid's limits below
twice the live words are out of memory for both methods alike; the bound C′ is WS-RC2's, and with
it the grid.

**Step 1d on the release machine** (the integrator's question; 2026-11-18, 02:12 to 02:30, the parts
one after another as `lane_gc` runs them, this branch's binaries and image, the counts 1, 4, 8 and
15; under the measuring lock, the machine not checked quiet: indicative). Every part passed. The
parts 1d ran before took 510 s — the heap's tests 25 s (183 passed, the compaction's among them),
the eight suites 27 to 29 s each, GC stress 32 and 33 s, the aligned comparisons 27 and 94 s,
determinism 49 and 24 s —, the oversubscription soak not run here (255 s over 100 seeds in WS-H6.2's
rehearsal), so about 765 s, as that rehearsal's 775 s. The compaction's eight parts took 589 s more:
GC stress 41 and 41 s, the aligned comparisons 27 and 102 s, determinism 73 s under the rule, 30 s
under the fixed heap, 97 s restricted and 178 s broad. Step 1d alone goes from about 13 to about 23
minutes; in phase B it runs in its own lane beside the stage gates' runs.

**Departures.**
- *The rescan walks the chunk table by headers*, not "each run of set bits by its headers": while
  other threads mark, a walker can read an object's body bits before the bit of its first word (the
  scanner's or follows the claim, but a walker reading forward meets them in the other order), take
  a body word for a header and misread the heap. Headers' sizes never change while marking, so a
  walk from each chunk's start is safe; the bitmap still says which objects are claimed (H0's bit)
  and scanned (H1's).
- *The bitmap and the first-object records are cleared at the compaction's end*, in its pause, by
  the job's threads (a stripe an item), not between rounds by copy thread 0 (A.6's last row): the
  side tables' pages between rounds are WS-RC2's (F.1). The region records' other fields are
  written by every summary before they are read.
- *The protocol of the job is repeated* in `compact` rather than shared with `gc_par`, so that the
  copy's text, and its compiled code, stay as they were.
- *Three allocations* for the side tables, not one (C.4); the same bytes.
- *The measuring builds* (after main's WS-Z1 merged into this branch): under `gc-census` a
  compaction calls WS-Z1's interval hooks — its start before anything moves, its end with every
  slid object's old and new address and words, the space's base and the labelled ranges after the
  slide —, but not `zones::copied`, which reads a copy's forwarding headers: the second trace's
  floating words are not counted for compactions. Under `gc-log` a compaction's record carries U
  (`labelled_words`) and no nursery budget: WS-Z1's nursery knob spaces copies alone.
- *A large object's slots are rewritten in pieces at every thread count*, one included (A.4 says
  so of the parallel slide): the layout does not depend on it.
- *The compactor's state lives in the heap rule's boxed cell* (`RuleCell::compactor`) and
  `HeapConfig`'s two new one-byte fields fit its padding, so that the fields the allocation path
  loads keep their offsets in `SharedHeap` (ADR-032's notes of WS-R1P.1); `lib.rs`' offset test
  passes.

**Findings.**
- *The abort, twice* (A.9). The first build ran the leader's steps under `or_abort` one frame above
  the job and ended the job by a drop guard. A probe loop (a corrupt slot, a child process each)
  found 8 hangs in 40 runs at 4 threads — the leader's unwinding ran the guard, whose retraction
  waits for helpers that spin in a phase the leader will never end: the copy's review finding M1
  again — and, with the guard gone, one segmentation fault in 30 at 15 threads — the unwinding left
  the frame that owns the job while helpers still read it. The leader's steps now run under
  `or_abort` in that frame and the job ends explicitly: 60 of 60 at 15 threads, 40 of 40 at 4 and
  10 of 10 at 1 abort with the message.
- *Two seeded defects are caught first inside the slide*: a count one short under the adversarial
  order, and the dense prefix one region too high, overwrite words another slide has not read; a
  large object's pending rewrite piece then reads a word that is no reference, and
  `Space::index`'s assertion stops the compaction before the layout oracle can compare. Where the
  heap comes out whole — the dense prefix's test with small survivors alone, since the review —,
  the layout oracle catches it; the model check catches the first.
- *A stale bitmap* (the bitmap not cleared) is caught at the next compaction, in a debug test build
  first by the symbol array's claim, whose bit is already set.
- *A save under `always`* copies at one thread as before (`a_save_copies_under_always`).

**Review findings and their resolution** (the independent review of 4e6669bc, 2026-11-18: 0
blocking, 0 major, 2 minor, 4 nits; each checked against the code before it was acted on).

| Finding | Checked | What was done |
|---|---|---|
| m1, two seeded defects never shown caught by E.4's named check | Confirmed: the dense prefix's test and the first object's accepted incidental panics, which fired first | The verifier before the slide compares every region's first-object record with a walk of the marked objects: the first object missed is caught there, before the slide reads a header. The dense prefix's test adds small survivors after the dead word, the test build's own checks after the compaction quiet (`compact::quiet_here`), and the layout oracle catches it; the incidental catch is kept beside, with a large object |
| m2, no test shows a compaction ran on more than one thread | Confirmed: the tests asserted `last_copy_threads <= threads` alone, and a compaction's `gc-log` record names no thread | `a_compaction_at_4_and_15_threads_is_shared_by_its_helpers`: at least two threads did the work at 4 and at 15. The record's threads would need `gc-log`'s compaction records (the method, the words moved, the dense prefix, the chain, the phases' times), WS-RC2's (F.1): left to it |
| n1, each overflow round walks every object of every chunk, and a rescan item can overflow again | Confirmed; correct, a cost | No change. E.2's `shapes` row (a long chain, the stack's bound and its rescans) reads it: a rescan walks the whole heap by headers, live and dead, once per round, so a heap whose marking overflows again and again pays a heap walk each time |
| n2, the tests' unwinding is not tied to one thread | Confirmed | A debug assertion: a compaction with helpers never unwinds |
| n3, `LEVEL0_BOUND_IN_GC` is not set around a compaction | Confirmed (measuring build `level0-bound`) | Set before a compaction and cleared after it, as around a copy |
| n4, a compaction can take the `count-up-knobs` probe's count, which is read on the copy's path alone | Confirmed (measuring build `count-up-knobs`) | The smaller change: a compaction takes no probe's count, so an armed probe waits for a copy; reading the probe on the compaction's path would compare a compaction with the count-up's copies |

## Implementation notes of slice WS-RC2 (ADR-034 B, C, E.4; 2026-11-18)

On branch `ws-rc2` from main 223ac9be (the administrator, 2026-11-17 23:57: "Please go on."; D102,
D104), on the release machine. When the compaction runs and its memory: `--gc-compact auto`, the
default, the bound C′, the switch and the return, the pages, the requested compaction and the
diagnostics. Untimed throughout: no hold was taken (WS-P10.1 reads).

**What was built.**

- *The settings* (B.1; `Compaction`): `never`, `auto` — the default of `HeapConfig` and of the
  session —, `always`, and `budget` in the measuring build `compact-budget` alone (B.3), whose word
  the shipped binary refuses naming the feature. A heap without a ceiling, the library's default,
  or held by `--heap-fixed` never compacts by the test (B.2), but a requested compaction does.
- *B.2's test* (`SharedHeap::method_for`, `copy_fits`), by the leader at each full or requested
  collection's start, the world stopped, before anything moves: the active semispace's touched
  words (its mark, at least its carved words), the larger of the idle one's mark and the carved
  words with a lane chunk for each of the collection's copying threads and a copy chunk for each
  label (`ChunkTable::label_count`), and the side tables' touched words, against the ceiling. The
  marks are now kept for every heap, not only those that plan pages, and the records of the work
  between rounds are folded into them at the test as well as after the collection; a semispace's
  mark is read as the larger of what was touched and what the work between rounds was planned to
  touch ahead, so that the answer does not depend on how far a touch got before the round
  cancelled it (the review's m4).
- *The copying bound* (`HeapConfig::copying_bound_words`): half the ceiling less the last
  collection's tails, a mutator chunk a worker (at most `CHUNK_WORDS`) and half the next copy's
  tails as B.2's test counts them (`next_copy_tails`: a lane chunk for each of the heap's copying
  threads over the live words and a copy chunk for each attempt label open at the collection, at
  least `copy_tails`, a copy chunk a copying thread and one more, up to which the idle semispace is
  touched ahead; the review's M3); `never` keeps half the ceiling. A heap made under a ceiling
  starts within it, counted with a copy's tails as the last ones, so that the floor's second term
  (E.2: the initial threshold) stays within it after any copy.
- *C′* (`compacting_bound_words`, `HeapConfig::compacting_bound_words`): the ceiling × 16 384 ÷
  16 744, the bound under `always` and `budget` and under `auto` from the switch.
- *The rule step, one for both methods* (`SharedHeap::rule_after`, replacing WS-RC1's
  `rule_after_compaction`): the readings, the marks, the bound in force, the switch, the decision,
  the return and the pages, answering the threshold and the bound that `place_threshold` installs.
  **The switch**: where the live words and the request that led the round — carried into it by
  `reserve_after_collecting` through `Heap::lead`, 0 for a requested collection — pass the copying
  bound and fit under C′, under `auto` alone. **While the heap compacts** (after a switch, and
  under `always` and `budget`) its idle semispace holds no touched page: the pause of the switch
  and of every copy that leaves the bound at C′ — B.2's test passed while switched, `budget`'s
  copies, a save's under `always` — gives it back (the review's M1). **The return**: a collection
  that copied (its test passed) with E's threshold and the round's request with the live words
  within the copying bound, so that the round ends with room for its request (the review's M2); the
  heap then plans ADR-032's work between rounds again, the idle semispace touched ahead. **The side
  tables are held while the heap compacts alone**: given back on the return, after a requested
  compaction, and after any collection that leaves the heap at the copying bound — a compaction
  B.2's test chose with no switch, a round whose tables were refused (the review's M4).
- *ĉ per method* (C.2; `Rule::after_in`, `rule::Method`): the last three pauses per live word of
  each method; B* reads the one of the method the bound belongs to — the copy's under the copying
  bound and `never`, the compaction's under C′ —, and while that method has no reading, the
  other's. Under counts κ is both's.
- *Pages* (C.5). While the heap copies, ADR-032's plan, unchanged (`plan_pages`). While it
  compacts (`plan_compacting_pages`): nothing touched ahead of the idle semispace; after a shrink
  that lowers the threshold's high-water mark by a quarter and 64 MiB (E.3's trigger), both
  semispaces' pages above the new threshold and the copy's tails given back inside that pause
  (`give_back_now`); the active semispace's given-back pages below them taken back between rounds;
  and after a compaction the side tables touched ahead between rounds up to the threshold's index
  (`Step::side`, `Chore::TouchSide`, `SideTables::touch`: a compare-and-swap of a word with its own
  value a page of each table, slices of about 11 MiB of heap words between looks at the cancel
  flag). The side tables' touched words are a mark beside the semispaces' (`side_touched`).
- *The requested compaction* (B.4; `Heap::collect_compacting`, `Cause::Compacting`): compacts under
  every setting but `never`, where it copies; the idle semispace's pages given back before the side
  tables are touched, the active one's above the threshold and the copy's tails after it, the side
  tables given back after the round's last lock on them, nothing planned between rounds.
- *Pages given back inside a pause* (`give_back_now`): `Space::give_back` over the words above the
  semispace's bump pointer, the work between rounds cancelled and joined by the leader before the
  round (ADR-032 E.3's argument, read for a pause); the words noted as given back, so that a later
  touch or carve takes them back first; their words and nanoseconds in the pause's `gc-log` record.
- *The load* (m6, C.3): under `auto` an image at or past the copying bound loads already switched,
  the bound C′, its first full collection compacting by the test; under `auto`, `always` and
  `budget` a ceiling is refused only where the image reaches C′, the error naming the image and its
  side tables (`below`), about 1.02 times the image; under `never` as before.
- *The diagnostics* (B.4): the primitives `collectGarbageCompacting` and `compactionStats` (two
  kernel rows, 258 in all, both diagnostics), `RuntimeDiagnostics collectGarbageCompacting` and
  `compactions` with their class comment and `InspectorPrimitivesTest`'s test, their rows in
  `corpus/PRIMITIVES.md`; `GcStats` gains the last and longest compaction's pause, its live words,
  words moved and threads, `auto`'s switches and returns and the side tables' words; `collections`
  is unchanged. `gc-log` records `method=copy` or `method=compact`, a compaction's threads, words
  moved, dense prefix, longest chain of waits (`compact::longest_chain`, a window's maximum over
  A.4's plan), rescans and five phases (mark, summary, slide, clear, install), and `switched=1`,
  `returned=1` and the pages given back in a pause: the threads joined in a compaction that WS-RC1's
  review left to this slice (its m2). A requested compaction's cause is `compacting`, never a
  label's, so that it is told from one `auto`'s test chose. The stop's pause in `GcStats` and the
  record counts the pages given back in it; the rule and the observer read the method's own pause.
  `tools/gc_checks.py` reads `method=` where a record has it.
- *The session*: `--gc-compact auto` the default and its help; `budget`'s word refused but in the
  measuring build. *Windows* (ADR-024 B.6, ADR-027 B.2): the arm compiles with the slice's code and
  is unmeasured (WS-RC3): its give-backs are `Reservation::decommit_from` above the bump pointer,
  its side tables still zeroed allocations, and B.2's commit ahead granted is not in the test. For
  WS-RC3 (the review's n2): a re-grow of the tables that the system refuses leaves the round at the
  copying bound and gives the old tables back, `side_touched` and `side_table_words` reset with
  them.
- *A refusal of the side tables* (C.4, as the integrator ruled on the review's m1, C.4's "out of
  memory" read as the request's): under every setting the collection copies within its
  reservation, which always holds it — the ceiling may be passed during that one copy, C.4's case
  —; for that round the bound is the copying bound and no switch is made in its pause, so that a
  request that led it past the copying bound is out of memory; the next full collection asks for
  the tables again (`SharedHeap::side_tables_refused`, `RuleCell::refuse`; the tests' hook
  `compact::refuse_side_tables_here`).
- *A load already switched* counts in `compaction_switches` (the review's n1).
- *The leader's request* (the review's re-check; ADR-032 C.3 and E.8 amended):
  `reserve_after_collecting` carves the request of the worker that led a collection inside that
  round, after the collection and before the other workers are released, under every setting,
  `never`'s copy included; before, it carved after the release, and the released workers' TLAB
  refills could take the room first, an out of memory (`ResourceExhausted` under a lease) though the
  collection left the request room — a bug of the copy before ADR-034, which contradicted the
  function's own contract and B.2's out of memory only past C′.
  `a_request_that_fits_after_the_collection_it_leads_is_served_beside_refilling_workers`: 392 of 400
  requests refused before the fix, none after. At one worker nothing changes.

**At the default nothing changes for a run within the copying bound** (B.2, the brief's demand). The
code shows it: at the default ceiling, a quarter of the memory (32 GiB here), B.2's test passes for
every heap whose threshold stays within the copying bound — the worst case of the copy fits, the
bound reserving the tails the test counts —, unless attempt labels opened since the last collection
add copy chunks the bound did not reserve (then that collection compacts, and its side tables are
given back after it), so every collection copies, through the copy's unchanged text; the rule's
bound differs from half the ceiling by the copying bound's few MiB alone (here 16 GiB less about 20
MiB at 15 workers), so its decisions, and the load's threshold, are those of `never` wherever the
threshold stays below it; the marks the test reads are bookkeeping under the rule's lock after each
collection, as the work between rounds kept them; under the reference executor with a Level 0 form
the start is as it was. The runs show it below: the counted samples at the default compact nothing
of their own, and under the reference executor each that repeats itself repeats `--gc-compact never`
collection by collection.

**The checks** (E.4's of this slice; the integrator's list in the brief).

| Check | Where | Result |
|---|---|---|
| A live set above C/2 runs under `auto`, out of memory under `never`; out of memory at C′ (E.4's `heap_limit.rs`) | `heap_limit.rs`' `a_live_set_above_half_the_ceiling_runs_under_auto_and_is_out_of_memory_under_never`, `out_of_memory_falls_at_c_prime`, both executors | under `--heap-limit 64M` about 50 MiB live runs under `auto`, one switch, the collection requested after it compacted; under `never` the fatal out of memory; filled, the report names the capacity at C′, 8 208 250 words, under `never` at 4 194 304 |
| `--heap-fixed` under `always` (E.1's) | `heap_limit.rs`' `the_fixed_heap_under_always_compacts_at_the_copys_collection_points`; `auto_tests`' `a_fixed_heap_under_always_holds_about_1_02_times_its_size` | the same collections as the copy (`auto` copies a fixed heap), every one compacted, side tables within 2.3 % of SIZE; in the unit test the idle semispace never touched and **1.0220 times SIZE held** (1 048 576 words active, 23 046 of side tables) against the copy's 2.0341, out of memory at SIZE under both |
| The switch | `lib.rs`' `under_auto_a_live_set_past_half_the_ceiling_runs_to_c_prime`; `auto_tests`' `auto_switches_past_the_copying_bound_and_returns_after_the_shrink` | one switch, the idle semispace's touched words 0 after it, the collections after it compacting, out of memory at C′, the heap's memory within the ceiling and two copy chunks |
| The return | `auto_switches_past_the_copying_bound_and_returns_after_the_shrink` (32 MiB, counts) | after the drop and E's shrinks, the give-backs inside the pauses, a copy within the copying bound: one return, the side tables given back, copies only after it |
| The load already switched (m6), C.3's refusal | `a_loaded_heap_takes_its_ceiling_or_fixed_heap_and_is_refused_below_its_image` | a ceiling under twice the image refused under `never`, loaded switched under `auto`, its first collection a compaction; below the image refused naming its words and side tables |
| The requested compaction (B.4) | `a_requested_compaction_gives_memory_back` | under `auto` and `always` the idle semispace and the side tables given back, the active one's touched words at most the threshold and the copy's tails; a copy under `never`; a heap without a ceiling compacts on request alone |
| `budget` (B.3) | `budget_is_bounded_by_c_prime_from_the_start` (`compact-budget`) | out of memory at C′, no switch, copies while the copy fits |
| ĉ per method (C.2), the longest chain | `the_rule_reads_the_pause_per_method`, `the_longest_chain_of_waits` | as specified |
| `gc-log`'s record | `gc_log`'s `a_compaction_is_recorded_with_its_method_moves_chain_and_phases` | `method=`, the compaction's fields, its phases summing to its pause |
| The selectors | `InspectorPrimitivesTest>>testCollectGarbageCompactingCompactsAndCompactionsReportIt`; the primitive tables' pins (`mt-interp`, `mt-tx`) | in the image suite under every leg below |
| The image suite | the release binary: `--gc-compact always` at the reference executor; check.sh's legs at the default under both executors | 1 729 passed, 0 failed, 130 skipped |
| GC stress | the `barrier-verify,heap-verify` build, `MANYTALK_GC_STRESS=10000`, the heap verifier after every collection: `always` at the reference executor (and check.sh's at 15 workers); the default under both (check.sh) | 1 729 passed; 1 162 intervals verified, no store bypassed the site |
| A tight ceiling, every path of `auto` in the suite | `--heap-limit 48M`, the `gc-log` build without and with `MANYTALK_GC_STRESS=10000`, and the verify build with it, both executors | 1 729 passed in every leg; at 15 workers without stress 91 of 179 collections compacted after a switch, with it one switch; at the reference executor no switch, the suite's live words within the copying bound. After the review's fixes: 19 of 21 runs at 15 workers passed (`auto`, `always`, `never`, the release and `gc-log` builds), two met the storm of the findings below |
| E.5 (ii)'s premise: the counted samples compact nothing at the default (untimed) | `counted_samples.py` in this slice's scratch: rung 11's eight programs and rung 10's three heaps at the reference executor and 15 workers, the `gc-log` build at the default | **no compaction and no switch** in any of the 22 runs but S's one requested compaction (InspectorPrimitivesTest's, `cause=compacting`); the largest threshold 776.6 M words (5.8 GiB, rung 10's 1 GiB heap at the reference executor) against a copying bound of about 16 GiB |
| At the default the copy's collections (the brief's "show it") | the same runs, at the reference executor under the default and under `--gc-compact never`, the exact counts compared collection by collection (cause, words carved, live words, logical threshold, weak, ephemeron and Symbol counts) | alike for T1, T3, T4, T5, F (123 collections), F1 and rung 10's three heaps; S and T2 do not repeat themselves under `never` (two runs of `never` differ from collection 49 and from the first), so they read nothing |
| clippy, `-D warnings` | the workspace; `gc-log` with `compact-budget`, `compact-budget`, `gc-census`, `count-up-knobs`, `barrier-verify` with `heap-verify`, `heap-verify`, `level0-bound`, `placement`; both Windows targets, default and all features | clean |

**Departures.**

- *The bitmap's clear stays in the pause*, at the compaction's end, by the job's threads (WS-RC1's
  departure): C.5 asks the side tables touched ahead between rounds, which is built, and says the
  bitmap is cleared by stores, not when; A.6's "cleared between rounds by copy thread 0" would move
  the clear's share of the pause out of it at the price of a cancellable task over the tables and a
  finish in the next pause. Left to E.2's `compact` row, whose `clear_ns` reads it.
- *The side tables are given back by freeing them* — on the return, after a requested compaction and
  after a collection that leaves the heap at the copying bound —, the next compaction making them
  again (C.4's allocation, its refusal C.4's case): the same pages back as a give-back over the
  three allocations, and their address space with them, with no foreign function beside
  `alloc_zeroed`'s and no `unsafe`. *Superseded by slice WS-RC2c (2026-11-19)*: the remaking
  zero-filled the reservation's share on macOS (WS-P10.1's finding); on macOS and Linux the tables
  are now kept and their pages given back, elsewhere still freed (its notes below).
- *ĉ without a reading of its method* is the other method's, not none: a heap that just switched
  keeps its rule's budget, the copy's smaller ĉ erring on the side of more collections (E.5's).
- *Under the reference executor with a Level 0 form `auto` keeps the start as it was*: one thread
  and no count-up, so that the default's start is unchanged (the brief's demand), and the rare
  compaction there runs at one thread; question 7's threads for compactions stay `always`'s, where
  the count-up runs for them as WS-RC1 built it.
- *The allocation bound while the heap compacts is C′ plus the tails of the collection that
  placed it*, as a copy's bound is (ADR-032 C.3: out of memory at the same logical word whatever the
  tails): after a copy that leaves the bound at C′, the mutators may carve C′ and that copy's tails,
  and the heap's memory pass the ceiling by about those tails and their side tables' share. The
  tails are the copy's top less its live words — a lane chunk's tail for each copying thread, a
  copy chunk's for each open label, and the lanes' fragments of the review's m2 —, not only "16 copy
  chunks"; and the excess does not end at the next compaction (the review's m3): the active
  semispace's touched mark and the side tables' stay at C′ and those tails until a shrink's
  give-back lowers them. The review's check reads the heap within the ceiling and two copy chunks
  at one thread.
- *The copying bound counts a mutator chunk a worker* as B.2 says, though a carve never passes the
  threshold's index, so that term is a margin: up to 7.5 MiB at 15 workers.
- *The initial threshold under a ceiling* lies within the copying bound (above), where `never`'s
  is at most half the ceiling: for ceilings whose half is below the default 8 MiB alone.
- *`budget` under `--heap-fixed`* copies, as `auto` does.
- *The initial threshold under `always` and `budget`* lies within C′, their bound from the start, as
  the load's does (the review's n4).
- *The side tables' touch ahead* steps at the system's page — 16 KiB on macOS on Apple silicon,
  4 KiB elsewhere —, aligned to the address space, so that every page of each table's range is
  touched once (the review's n3).

**Findings.**

- *A small heap that switched does not return.* The return waits for E.3's give-back after a shrink
  (B.2), whose trigger is a lowering of the high-water mark by a quarter and 64 MiB: a ceiling
  below about 256 MiB can never lower it by 64 MiB, so such a heap, once switched, compacts on —
  its memory within the ceiling, its pauses a compaction's — until it ends. The unit test of the
  return lowers the 64 MiB for its heap of 32 MiB (`gc::give_back_min_here`); the suite under
  `--heap-limit 48M` at 15 workers switched and compacted 91 of its 179 collections, returning
  none. Whether the return should not wait for 64 MiB under a small ceiling is the administrator's
  (E.3's numbers are judgements, ADR-032 question 7).
- *Under a ceiling a few times the image the initial threshold is the copying bound's*, so a run
  near such a ceiling collects a little more often than under `never`; at the default ceiling
  nothing moves.
- *B.2's worst case does not bound the copy's tails* (the review's m2, inherited from B.2's text):
  a lane leaves a fragment at every chunk it ends, not one tail a thread — its chunks are the serial
  chunk over the threads, 4 369 words at 15 threads below about 573 MB live, against objects of up
  to a few thousand words —, so a copy of large objects can reach about 1.46 times its live words
  where the test counted the carved words and half a MiB. The copy never fails for it, the
  to-space's reservation and the tail budget holding it (ADR-032 A.4); only the ceiling is passed,
  by those fragments, during and after that copy.
- *Near a tight ceiling at more than one copying thread the collection points can vary between runs
  of one seed* (the review's m4; for the administrator): the copying bound subtracts the last copy's
  actual tails, as B.2 says and D104 accepted, and those tails follow the copy's interleaving, so
  where the copying bound binds, the budget and the switch follow them; at one thread everything is
  deterministic. B.2's test no longer reads how far the work between rounds' touch got (above). The
  residual (the re-check's): a give-back chore between rounds, after an E.3 shrink alone, still
  lowers both marks by how far it got before the next round cancelled it, so near the test's edge
  its answer can follow that timing.
- *Just below the copying bound the heap can collect hundreds of times before it switches* (found
  after the review's fixes; for the administrator, B.3's question): where the live words stay a few
  hundred thousand words below the copying bound, E's budget is what is left below it, the workers'
  TLABs fill it at once, and every request fits, so no switch comes until one does not. In the suite
  under `--heap-limit 48M` at 15 workers two runs of twenty-one met it, 557 copies in a row at the
  copying bound, and in both `ActorReclamationTest>>testATableFullOfBusyActorsRefusesASpawn` counted
  two busy actors fewer than it spawned, the actor tests after it failing on a full table; every
  collection before the failure copied. Its cause is not shown. The re-check read a path that fits
  (ADR-023 D.4 never reclaims a busy actor, so two turns must have ended early): the leader's
  request carved after the round's release, the released workers' TLAB refills taking the room first
  in the storm, where the threshold is the allocation bound, an out of memory — `ResourceExhausted`
  inside a recorder's turn, which ends it, the actor then idle and reclaimed. That race is real,
  demonstrated and fixed (*the leader's request*, above); whether it was these two failures was not
  reproduced. `never` meets the same regime below half the ceiling (B.3: "collecting more often as L
  grows until out of memory"); `budget` is B.3's answer, decided on E.1's tight grid.
- *Many open attempts drive the copying bound down* (the re-check's m6; for the administrator): the
  copying bound reserves half a copy chunk for each label open at the collection, B.2's test
  counting a chunk's tail for each though a label's tail is untouched address space; under
  `--heap-limit 64M` at 15 workers about 100 open attempts bring the copying bound to 0, the heap
  then switching at any live size and unable to return while they stay open. The heap's memory stays
  within the ceiling; only the method changes, the heap compacting where the copy would fit.
  Counting a label's tail by the pages its objects touch would be the refinement. At the default
  ceiling nothing changes below about 15 labels.
- *`heap_limit.rs`' closures at the limit*: under C′ the 64 MiB ceiling holds about twice the
  closures, and the presized list of 1.5 million slots filled first, its growth then the request
  out of memory; the list is 3 million slots under the ceiling now.

**Review findings and their resolution** (the independent review of c2885214, 2026-11-18: 0
blocking, 4 major, 4 minor, 7 nits; each checked against the code before it was acted on; the
integrator's rulings of 05:17).

| Finding | Checked | What was done |
|---|---|---|
| M1, a copy while switched keeps its from-space past the ceiling (1.50 C read) | Confirmed: no give-back of the from-space where no return follows the copy | While the heap compacts its idle semispace is given back in every pause that leaves the bound at C′ (the switch, a copy while switched, `budget`'s, a save's under `always`). `auto_tests`' `a_copy_that_leaves_the_bound_at_c_prime_gives_its_from_space_back`: the idle semispace held 0 at every switched collection, the heap within the ceiling and two copy chunks — passes |
| M2, a return in the pause of a request past the copying bound makes it out of memory | Confirmed: the return read E's threshold alone | The return also needs the live words and the round's request within the copying bound. `a_request_within_c_prime_is_served_in_the_pause_that_could_return`: served, no return in that pause — passes |
| M3, open labels make `auto` compact within the copying bound | Confirmed: the bound reserved (k + 1) copy chunks, the test counted k lanes and a chunk a label | The copying bound reserves the next copy's tails as the test counts them, the labels open at the collection (`next_copy_tails`). `open_labels_within_the_copying_bound_leave_the_heap_copying`: 0 compactions with six labels as with none — passes; a label opened after the bound was placed can still send one collection to the compaction (M4's case) |
| M4, side tables kept after an unswitched compaction, a compaction every collection | Confirmed | The tables are given back after any collection that leaves the heap at the copying bound. `an_unswitched_compaction_gives_its_side_tables_back`: tables 0 after the compaction 64 labels caused, copies only once they were committed; the control `without_labels_the_heap_copies_at_the_copying_bound`: no compaction — both pass |
| m1, the C.4 refusal path | Confirmed | The integrator's ruling: under every setting the copy within the reservation, the round at the copying bound with no switch, the tables asked for again; the ceiling passed during that copy recorded as C.4's case. `refused_side_tables_copy_under_the_copying_bound_and_are_asked_for_again` (a refusal hook), `auto` and `always` — passes |
| m2, B.2's worst case does not bound the lanes' fragments | Confirmed (inherited from B.2's text) | Recorded as a finding with its bound: the reservation holds the copy, only the ceiling is passed; the test unchanged, a sound bound of the fragments costing a copy's chunk count |
| m3, the switching copy's excess understated | Confirmed | The departure corrected after M1: the tails named, the excess kept until a shrink's give-back |
| m4, collection points near a tight ceiling at more than one thread | Confirmed | B.2's formula kept (D104), recorded as a finding for the administrator; B.2's test reads the planned touch ahead, not its progress |
| n1, a load already switched not counted | Confirmed | Counted in `compaction_switches` |
| n2, a refused re-grow on Windows' arm leaves stale marks | Confirmed | The refused round now gives the tables' marks back (M4's rule); a note for WS-RC3 |
| n3, the side tables' touch steps 4 KiB from an unaligned start | Confirmed | Page-aligned steps at the system's page size (`compact::touch_pages`) |
| n4, the initial threshold under `always` and `budget` clamped to the copying bound | Confirmed | Within C′ there, as at the load |
| n5, `heap_limit.rs` compared counts, not points | Confirmed | The iterations at which the count moved compared one by one, `auto` (copies) against `always` |
| n6, the oracle's path ignores `drop_side` and the requested compaction's give-back | Confirmed | Both done there |
| n7, the cli's `budget` branch never run | Confirmed | check.sh's `gc-census` step builds with `compact-budget` too and runs the cli's test: about a second more |
| m5 (the re-check, 4118a0f2), a refusal while switched leaves the old active semispace held (1.46 C read) | Confirmed: `compacting_mode` excluded the refused round, so nothing was given back | The refused round gives its copy's from-space back in its pause. `a_refused_round_gives_its_from_space_back`: the idle semispace 0 after the refused copy, the heap within the ceiling and two copy chunks at every later collection, which copy — passes |
| m6 (the re-check), many open attempts drive the copying bound to 0 | Confirmed (argued) | Recorded as a finding for the administrator: memory within the ceiling, only the method changes; counting a label's tail by its touched pages the refinement. No code change (the integrator's ruling) |
| The residual (the re-check), a background give-back still lowers the marks by its progress | Confirmed | One sentence in m4's finding |
| The leader's race (the re-check's reading of the actor failure), the request carved after the round's release | Confirmed and demonstrated: `a_request_that_fits_after_the_collection_it_leads_is_served_beside_refilling_workers` refused 392 of 400 before the fix | The request is carved inside the round it led, under every setting (`reserve_after_collecting`); the test refuses none — passes; ADR-032 C.3 and E.8 amended; the storm note rewritten, the actor failure's cause not shown |

## Implementation notes of slice WS-RC2b (ADR-034 B.2, C.5; the administrator's decision D113; 2026-11-18)

On branch `ws-rc2b` from main 3d3d80f2, main bf6b512b (D113) merged, on the release machine.
Untimed: no hold was taken.

**The cause.** WS-P10.1's smoke at `--heap-limit 768M` switched and never returned after its live
words dropped (189 records, 160 compactions, 1 switch, 0 returns). B.2's test reads the active
semispace's touched pages, still those of the carved range at C′; only C.5's give-back after a
shrink of E's budget lowered them, and at 768M the budget held at C′ less the held live words
(about 26 M words) already was E's target for the dropped live set: no shrink, no give-back, no
return. At 1G the held budget was above the target, so E's quiet intervals shrank it and the heap
returned four collections after the drop; below about 256 MiB the threshold can never fall by
E.3's 64 MiB. A first fix (a give-back wherever the threshold fell a quarter and 64 MiB) was a new
trigger strictly read; the administrator chose option (b) instead (D113), and it was reverted.

**What was built** (`SharedHeap::plan_compacting_pages`, gc.rs). While `auto` has switched the heap
— the one state with a return; `always` and `budget` hold C′ from the start, their pages as WS-RC2
built them — a pause whose E threshold lies within the copying bound (`capacity <= copying`, the
bound the return reads) gives both semispaces' pages above the threshold's index and its tails back,
inside the pause, as E.3's give-back after a shrink does there (`give_back_now`, its argument
unchanged: the words lie above the bump pointer, the compaction's top its live words and a copy's
its live words and tails, both within the index; asserted in the debug builds). No number was added;
E.3's trigger stays as it was beside it, and the copy's own page plan (`plan_pages`) is untouched.
B.2 and C.5 are amended above, ADR-032 E.3 by a sentence.

**Tests** (`auto_tests.rs`, every shipped number as shipped; each fails without the change):

- `after_a_drop_at_768ms_proportions_the_heap_returns`: 384 MiB, about 0.72 of it live in
  10 000-slot Arrays, switched, dropped to four objects under the library's clock (no shrink ever):
  the drop's collection compacts and gives back, the next copies and returns; ten copies follow, no
  second switch, memory within the ceiling.
- `under_a_small_ceiling_the_heap_returns_after_a_drop`: the same at 48 MiB, return the collection
  after the drop.
- `near_the_copying_bound_the_switch_and_the_return_do_not_oscillate`: 64 MiB, E on counts, a live
  set wiggled by 2 % at every collection. At 0.495 to 0.505 of the copying bound the threshold, at
  E's floor of twice the live words, straddles the bound: the pauses within it give back, but B.2's
  test still fails by the side tables (about 2 % of C′) and the copy's chunks, so 60 collections
  compact with no switch and no return; at 0.45 the heap returns once and then copies; wiggled
  across the copying bound, one switch more and no return. The bound is the rule's hysteresis: a
  switch needs the live words plus the round's leading request past the copying bound, a return a
  threshold of at least twice the live words within it, so with small requests a switch after a
  return needs the live words to about double and a return after a switch to about halve; a large
  request needs neither (m7 below).
- `a_recurring_large_temporary_switches_and_returns_each_time` (the review's m7 and n8): six
  temporaries, six switches, six returns, no compaction, the heap within the ceiling; from the
  second cycle on the switching pause keeps the request's words (n8).
- The earlier `auto_tests` and `heap_limit.rs` stay green unchanged.

**WS-P10.1's reproduction** (`rule_doit`, reference executor, `--gc-threads 8`, a `gc-log` build of
this branch beside one with the change disabled, untimed). 768M: the switch at n = 45 as before; the
drop's collection n = 58 places the threshold at 27 617 469 words, within the copying bound of
49 971 200, and gives 70 279 168 words back in 2.2 ms of its pause; n = 59 copies and returns; 30
compactions of 189 records where there were 160 and no return. 1G: the return comes at the
collection after the drop instead of four after it (the drop's threshold 60 450 472 within the
bound, 70 279 168 words given back in 2.2 ms), three compactions of 2.7 to 5.8 ms fewer; the
threshold then stays 60.45 M words for two copies until E's shrink brings it to 31.05 M as before,
the copy's give-back after that shrink running between rounds. (The switch's own collection varies
between runs at 1G, n = 40 to 52: B.2's test reads touched pages, which the work between rounds
moves; the paths are compared from the drop. WS-RC2b's first estimate, one collection earlier,
misread the smoke's table.)

**Review of ccf3b6c3** (the integrator, 2026-11-18 10:05: the give-back correct, the three tests
sound, the restriction to `auto`'s switched heap kept).

- *m7, a finding for the administrator* (demonstrated by the reviewer; pre-existing since WS-RC2,
  B.2 working as designed; no behaviour change by the integrator's ruling): with the live words
  steady at about 0.35 of the copying bound, each large temporary takes the live words and its
  request past the copying bound, so its pause switches the heap — the request cannot be copied —
  and the next collection, the temporary dead, copies and returns. Six temporaries made six switches
  and six returns with no compaction (`a_recurring_large_temporary_switches_and_returns_each_time`,
  32 MiB, 688 194 words live, a copying bound of 1 966 080). The cost of a cycle: 1 409 024 words
  given back (the idle semispace at the switch and the active one above the request; 1 859 584
  before n8's fix, 712 704 in the first cycle), about 0.72 of the copying bound, and the same pages
  touched again within the cycle — the live set's 688 194 words first-touched by the return's copy
  among them. bf6b512b made the same six switches and returns. Hysteresis on the request, or a
  request past the copying bound served without the switch where it alone fits C′, would be the
  administrator's to weigh; nothing was changed.
- *n8* (fixed): the switching pause led by a large request gave the active semispace back above the
  threshold's index and tails, and the leader then carved its request onto those pages in the same
  round, re-touching them at once. Both give-backs while compacting now start at the larger of that
  and the top with the request (one expression in `plan_compacting_pages`); the test above asserts
  the active semispace's touched mark at the request's end, and fails without it (C.5 and the
  rustdoc say so).
- The oscillation test's doc comment, the bullet above and B.2's hysteresis sentence now name the
  request: a switch needs the live words plus the leading request past the copying bound.

## Implementation notes of slice WS-P10.1 (ADR-034 E.2, E.5; 2026-11-18 and 19)

On branch `ws-p10.1` from main 0591a8e1 (the administrator, 2026-11-17 23:57: "Please go on."; D102,
D104), on the release machine. E.2's readings: the build, main 0591a8e1, against its base, 0.4.0
(1bd0956b), in holds under the measuring lock and the quiet-window protocol. Every number is in
`benches/RESULTS.md`, "Sliding compaction: the release machine's readings (ADR-034 E.2, WS-P10.1)",
with the method, the holds and every binary's SHA-256. This slice reads; it proposes no floor, cap
or tolerance (D95, D100).

**What was built** (measuring code; nothing shipped changes):

- `gc_costs`: grids G10 and G11 take E.1's settings as conditions — `+always` and `+budget`
  (`--gc-compact`), `@F` (`--heap-limit` at F times a sample's peak live words, `--peaks`), the
  base at the build's keys (`base-ref-1`) and `refheld` (the reference executor held) —; a tight
  run may end out of memory or refused, which its lines record, and a rung 11 run is stopped at
  `--tight-timeout`; `--footprint on` reads every run's peak memory footprint; `--timed off` reads a
  cell from its `gc-log` runs alone. New sections `compact` and `switch` (E.2's rows).
- The measuring feature `compact-regions` (`mt-heap`, `manytalk`; never shipped): the region size
  from `MANYTALK_COMPACT_REGION_WORDS` at compile time, 512 to 8 192 words, 2 048 when unset. The
  shipped build has no such knob; its region stays the constant `REGION_WORDS`, and the slice's
  archive builds the shipped `manytalk` with main's code sections byte for byte.

**What was read** (E.2's rows, in ten holds on 2026-11-18 and 19, 6 h 7 min under the lock; the
integrator's plan of 07:40 and its replan of 19:20): `counted` — E.1 (a) at both executors, the
count-up's threads and `--gc-threads 1`, the build against its base, (b) `always`, (c) the held
heaps, the copy against `always`; `tight` — E.1 (d) timed at the reference executor and untimed at
15 workers; `compact` — 10 MiB to 1 GiB, four live fractions, the garbage at the top and scattered,
1 to 15 threads, three region sizes; `switch` — on WS-RC2b's merge; `shapes` under `always`;
`guard` — G.3's rows at two layouts at the default and under `always`; `idle`. Untimed beside: the
counted samples' `gc-log` at the default, the suite under `--heap-limit 48M` 21 times, the tight
grid at 15 workers.

**Departures** (the integrator's word of 2026-11-18 07:40 on the plan):

- *D1, cells read from their `gc-log` runs alone*: (b) `always`, (c) the held heaps, the
  `--gc-threads 1` cells and the tight grid take three `gc-log` runs a cell, their pauses and their
  elapsed from those runs; the default (a) at the count-up keeps WS-P9.1's form (five shipped runs,
  three for F at the reference executor, and three `gc-log` runs). The `gc-log` build's own
  difference, read on (a)'s cells, is stated in RESULTS.md.
- *D2, the tight grid timed at the reference executor alone*; at 15 workers it is read untimed,
  outside the holds, from the `gc-log` builds, each cell twice, the two runs compared (the
  integrator's addition: RC2's storm and m4 are at more than one thread).
- *D3, memory is the process's peak footprint* (`/usr/bin/time -l`), the same reading for build and
  base: `gc-log`'s record has no touched-page marks, so the heap's own unit is not read.
- *D4, the `compact` row's live fraction is the graph's*: the image's 13 MB lie below the graph as
  a dense prefix, and the live words over the carved words are printed beside; five repetitions a
  process, three from 512 MiB; regions of 512 and 8 192 words (and the region builds' own 2 048) at
  1 GiB and 1 and 15 threads, beside the 2 048 grid at 10, 100 and 1 024 MiB and 1, 4, 8 and 15.
- *D5, the guard rows*: G.3's at L0 and L1, three rounds, interp (the reference executor and one
  worker), the reference suite, `tx_costs` and the scaling at 1 and 15 workers with the 10 µs body;
  under `always` the same set run again with `MANYTALK_GC_COMPACT=always` in its environment (0.4.0
  ignores the variable), the rows that collect.
- *D6, the switch row* on WS-RC2b's merge 36699b0d (the integrator's word of 2026-11-18 10:30), 1G
  with 768M beside, its first copy after a requested compaction on 0591a8e1; every other row on
  0591a8e1. H7 was split into H7 (`compact`) and H8 (the switch row) and G3 into G3a and G3b, every
  projection of a bracketed command raised by a quarter (H1's awake rate), each hold at 48 minutes
  or less (the integrator's word of 19:20).
- *The holds*: the hold driver voids a hold whose run spans a sleep and starts only on AC power,
  after H1's first start slept with the lid closed (its records set apart). G2's first start was
  voided once by a disturbance.

**E.5 (ii), answered.** *No counted sample compacted at the default*: untimed `gc-log` runs of
every counted sample at the reference executor and at 15 workers show no collection that `auto`'s
test chose to compact and no switch (S's one compaction is the suite's own request,
`InspectorPrimitivesTest`'s `collectGarbageCompacting`); the holds' runs at the default show the
same. *D92's numbers*: at every condition — the count-up's threads and `--gc-threads 1`, both
executors — each pass and each fail against 50 ms and 5 % is the base's own; the build's medians lie
within the base's range in 26 of 72 readings and otherwise within a few per cent (the longest pause
−11.4 to +9.0 %, the share −8.7 to +5.4 %), but the 512 MiB churn's share at the default, 18.6 %
below the base's because the build's shipped binary ran that loop slower (intermittently, H8's
repeat included). *The guard rows* lie within the layout range: interp
0.974 to 1.004 at L0 and 0.988 to 1.007 at L1, the reference suite 0.998 / 0.996, `tx_costs` and the
scaling 0.875 to 1.021 / 0.913 to 1.007, one row at 1 + σ at L0 alone (the empty transaction
outside an attempt, 1.021, σ 0.021; 1.000 at L1).

**E.5 (iii), answered.** Every cell of the tight grid is stated: the 132 cells at the reference
executor, timed (RESULTS.md, "E.1 (d): the tight grid, timed"), and the same 132 at 15 workers
twice, untimed ("The tight grid at 15 workers"). The build runs every cell down to 1.25 times the
peak live words; the base refuses or ends out of memory in every cell below three times.

**Findings.**

- *The side tables made again after a give-back cost a pass over the reservation's share* (a defect
  of WS-RC2's give-back, the integrator's reading of 2026-11-18 22:4x; a slice of its own fixes it).
  WS-RC2 gives the tables back by freeing them (its departure); the next compaction allocates them
  zeroed again (`try_zeroed`, `alloc_zeroed`) over the reservation's share, 2.2 % of the default
  ceiling's 32 GiB, about 0.7 GiB, and the allocator hands back the freed, dirty region and
  zero-fills it: that compaction takes about 30 ms more and the process's footprint rises by about
  750 MB, whatever the heap's size. Reproduction, the build's shipped binary over its 13 MB image:
  `manytalk run --gc-compact always --eval '(RuntimeDiagnostics collectGarbageCompacting;
  collectGarbage; compactions) printString'` under `/usr/bin/time -l` — the second compaction 32 to
  35 ms, footprint 764 MiB; two `collectGarbage` instead: 2.3 and 5.5 ms, 46 MiB; under `auto` two
  `collectGarbageCompacting`: the second 33.9 ms, 764 MiB; with `--heap-limit 1G`: 3.2 and 4.2 ms,
  66 MiB. Where it shows in the readings: S under `always` (its suite requests one compaction, and
  the next one remakes the tables: S's longest pause of 33 to 36 ms and its 813 to 821 MiB), the
  reference suite under `always` (G3a), and the switch row's compactions after a return.
- *`auto` returned at 1G and 1536M but not at 768M on 0591a8e1* (the switch smoke, its records
  outside the repository, handed to WS-RC2's author): the return waited for an E.3 shrink that never
  came where the switched hold's budget C′ − L already equalled E's budget at the dropped live set.
  WS-RC2b (36699b0d, D113) gives the pages above a threshold within the copying bound back while
  switched; the switch row reads that commit.
- *The storm below the copying bound, read*: before the switch at 768M (the smoke, the reference
  executor) sixteen compactions at no budget, 900 ms of pauses in 913 ms; at three times the peak
  live words `auto` compacts most collections without a switch and collects 3 to 9 times as often as
  `budget` and the base (T1 112 collections against 16 and 31; S 322 against 181 and 210), its share
  2.9 to 3.8 % on T1, T2, T5 and F1 against about 1 %; F at 1.9 collects 389 to 391 times against
  `budget`'s 124. At 15 workers the same (F at 3: 324 to 356 against 44 to 56 and 121 to 122).
- *Collection points at 15 workers vary between runs near a tight ceiling* (WS-RC2's m4, read): of
  132 tight cells run twice, 37 differ by one to five collections and F under `auto` by up to 32;
  the outcome, the switches and the returns agree in every cell; the base varies as well where it
  runs.
- *The compaction against the copy at the same collection points* (the held heaps): 2.0 to 2.9 times
  the copy's pause at the count-up's threads and about 1.6 at one thread, about half the peak
  footprint (2 126 MiB against 4 144 at 1 GiB).
- *The default's shipped binary ran rung 10's 512 MiB and 1 GiB loops 1.8 times slower in H1* (5.6
  to 6.5 s against 3.1 to 3.4 for every other condition and the build's own `gc-log` runs), in all
  five rounds; three reruns after the hold read 3.1 to 3.3 s, and H8's repeat read it slow again in
  2 of 5 rounds at 512 MiB and 4 of 5 at 1 GiB, the base never: an intermittent slowdown of the
  build's shipped binary alone, at the count-up with a large heap and no collection in the loop. It
  moves the share's denominator only. Reported, not hunted (D75); for the integrator.
- *`budget` at three times S's peak* peaks at 244 MiB of footprint against `auto`'s 117 and the
  base's 109 at the reference executor (106 to 108 at 15 workers); not looked into (D75).
- *The regions* (A.3's judgement of 2 048 words, read): at 15 threads 8 192 words compact the 1
  GiB graph 20 % faster with the garbage at the top (0.061 to 0.064 ms per live MiB against 0.077
  to 0.081) and alike scattered but at 0.999 (0.094 against 0.071); 512 words read 60 % slower with
  the garbage at the top (the summary's 3.7 to 5.1 ms); at one thread the three lie within 3 %.
  Reported; the size stays A.3's.
- *The compaction's rate*: 0.066 to 0.080 ms per live MiB at 1 GiB and 15 threads, 0.50 to 0.55 at
  one thread, 1.3 to 1.8 times the copy's, within A.4's judgement; the mark is half to two thirds of
  the pause; the longest chain of waits (2 187 regions at 1 GiB, scattered, 0.999) costs little.
- *The switch row on 36699b0d* (H8): at 1G and at 768M every run switches once and returns once at
  both executors; the switch's give-back of the idle semispace (50 to 67 M words) takes 1.5 to 2.9
  ms inside its 19 to 41 ms pause; the return's first copy of the dropped live set (13 MB) 1.1 to
  2.0 ms against the next copy's 0.9 to 1.2. *The first copy after a requested compaction*
  (0591a8e1) pays about 10 ms per GiB live of first touch (8 to 12 ms at 1 GiB against B.4's derived
  52): the pages given back are taken back faster than fresh ones; question 6's "reported, not
  counted" stands on a smaller number than B.4 feared.
- *The 48M series*: 21 of 21 runs of the suite under `--heap-limit 48M` at 15 workers passed.

**What the administrator decides on these readings** (E.5, B.6), each with this slice's
recommendation:

1. *`budget` against `auto`* (B.3). From 1.25 to 1.9 times the peak they read alike but for F (at
   1.9 `auto` collects three times as often). At three times the peak, `budget` collects 2 to 9
   times less often than `auto` on every rung 11 program, at a share of about 1 % against 3 to 4 %,
   with longest pauses within a millisecond of `auto`'s; its price is the large heap's single pause,
   which compacts where `auto` copies (the 1 GiB churn at three times: 193 ms against 84 and the
   base's 55; all three past 50 ms). *Recommended: `auto` takes `budget`'s meaning* — the bound C′
   from the start under a ceiling, B.2's test unchanged —, since it removes the storm below the
   copying bound that the readings show at three times the peak, at the price of a longer pause
   where a ceiling holds a large heap between a quarter and half of it.
2. *The dense prefix* (A.4, question 5). The `compact` row reads the slide's cost as the rewrite of
   every reference slot, not the moves: with the garbage at the top nothing moves (the dense prefix
   is the whole live heap) and the 1 GiB graph's slide still takes 32 to 35 ms at 15 threads,
   against 12 to 30 ms with the garbage scattered and nearly everything moved. A prefix that leaves
   dead words in place to move less would save little of that. *Recommended: exact, as built*
   (question 5's default).
3. *Whether D92 binds under a tight ceiling* (question 6). Below about twice the live words 0.4.0
   cannot run at all; there the build pays memory with pause by construction (the 1 GiB churn's
   share 7 to 27 %, rung 11's 2 to 5 % at 1.25 times). *Recommended: reported, not counted*
   (question 6's default, D104): binding there would fail every tight cell of rung 10 by the ceiling
   the administrator chose, not by the collector.
4. *WS-RC2's open findings*. Small ceilings that never return: read here as a condition on the held
   budget's headroom (768M did not return, 1G did), fixed by WS-RC2b (D113), the switch row read on
   it. m4, collection points at more than one thread near a tight ceiling: read, one to five
   collections between runs, the outcome alike in every cell; *recommended: accept as is*. m6, open
   attempts and the copying bound: not read by these samples (the shapes' thousand attempts run at
   the default ceiling). The storm just below the copying bound: read at three times the peak and
   for F at 1.9; *recommended: recommendation 1 answers it*.

## Implementation notes of slice WS-RC2c (ADR-034 C.5, B.4, A.3; 2026-11-19)

On branch `ws-rc2c` from main 2951134e (the administrator, 2026-11-17 23:57: "Please go on."; D102,
D104), on the release machine. WS-P10.1's first finding, a defect of WS-RC2's give-back, fixed.
Untimed throughout: no hold was taken (below).

**The defect.** WS-RC2 gave the side tables back by freeing them (its departure, now marked
superseded): on `auto`'s return, after a requested compaction and after any collection that
leaves the heap at the copying bound. The next compaction made them again with `alloc_zeroed`
over the reservation's share, 2.2 % of a semispace's reservation, about 0.7 GiB at the default
32 GiB ceiling, and macOS's allocator handed back the freed, dirty region and zero-filled it whole
(WS-P10.1's reading, confirmed here by its place: the remaking falls in the next compaction's mark
phase, 35 to 43 ms of its 36 to 44). C.5's "their first touch" became a pass over the whole share,
and the footprint rose by it.

**The fix** (the brief's option (a)).

- *The tables kept, their pages given back*, on macOS and Linux (`SideTables::give_back`,
  `SharedHeap::give_back_side_tables`): `mt_platform::give_back` over each table's share of the
  heap words in use — `MADV_FREE_REUSABLE` on macOS, `MADV_DONTNEED` on Linux, the semispaces' own
  path (ADR-032 E.3) —, at the same three places as before, inside the pause; its words and time
  in the pause's note (`gc-log`'s `given_back_words` and `give_back_ns`, the stop's pause, the
  heap's `pages_counts`). Elsewhere the tables are freed, as before; and where the system refuses
  a table's `madvise` too, since kept tables would then hold pages that the rule's marks, reset
  with the give-back, no longer count (the review's n5).
- *Taken back before use* (`SideTables::take_up`): a compaction takes the share of its carved
  words and the word at its top into use before the mark, and the work between rounds the share
  it touches ahead before it touches it; what a give-back gave back of that share is taken back
  first (`MADV_FREE_REUSE` on macOS, widened to whole granules, since a give-back advises whole
  granules alone; nothing on Linux). Two marks a set of tables, the share in use and the words
  below which it was given back, changed by a pause's leader or by the work between rounds, never
  by both at once (the leader cancels and joins that work first).
- *`mt-platform`* (a commit of its own, 16fb0e03): `give_back` and `take_back` take a slice of any
  `Atomics` type — an unsafe marker trait for values held in naturally aligned atomic integers
  alone, each valid at zero, so that a page given back leaves each atomic its value or zero —
  where they took `AtomicU64` words; the region record implements it, in place of the local
  `Zeroed` trait.

**Why a word left its value or zero is safe** (the brief's condition; `SideTables`' rustdoc).
What each table holds between compactions, and what the next compaction does with it:

| Table | Between compactions | At the next compaction |
|---|---|---|
| The bitmap | zero: every word a compaction set is cleared by its job at its end (A.6's departure) | read by the mark, which needs zero |
| The regions' first-object records | zero, cleared with the bitmap | set by the mark's scanners where an object covers a region's start, read by the count, which needs zero elsewhere |
| The block offsets | the last compaction's values | written by the count, for every block up to the carved top, before new() reads one |
| The records' destinations and first objects | the last compaction's values | written by the count and the prefix sum, for every region up to the carved top, before any read |
| The records' waits and two ranges | the last compaction's values | written by the plan's two sweeps for the regions that hold an object, the only ones read |

Zero stays zero, and every other word is written before it is read, so a word a give-back leaves
its value or zero is a word a compaction may find. Nothing needed a clear it did not have.

**The checks.**

- *Before the mark*, in the test builds and `heap-verify`: the bitmap and the first-object
  records read zero over what the compaction's count reads, every region up to the one that holds
  its top and that one whole (`SideTables::verify_zero`, the review's n1; a fault
  `heap-verify (ADR-034 C.5) before the mark: …`), whatever left a stale word — a missed clear, a
  give-back that kept a value, a take-back.
- *A poison*, in the same builds: the clear writes `0x7E…` into every other word (an offset and a
  first object past every region, waits never reached, ranges past every list, a destination past
  every semispace), so that a word read before its write meets the poison where it would meet the
  last compaction's value: in tables kept to the next compaction, and on macOS after a give-back
  that kept the value. Where such a word reads zero instead — fresh tables at the first
  compaction, the share past the last compaction's top, Linux after a give-back — the poison
  changes nothing, and no seeded defect shows it catching a read: a guard, not a demonstrated
  check (the review's n3).
- *Seeded defects* (E.4's form): `BitmapNotCleared` is now caught by the check before the mark at
  the next compaction (before, by the symbol array's claim in a debug build or by the oracle); the
  new `StartNotCleared`, the first-object records left, by the same check
  (`a_region_start_not_cleared_is_caught_at_the_next_compaction`).

**The test** (`auto_tests`' `a_give_back_keeps_the_side_tables_and_the_next_compaction_makes_none`;
committed alone as 90b15fc7, it failed on main 2951134e at its first check: no tables held after
the give-back, 0 bytes against 23 593 010). WS-P10.1's reproduction in a unit test, under `always`
(a requested compaction, then a full one) and `auto` (two requested compactions), over a 1 GiB
ceiling whose tables are about 22.5 MiB, against a heap of about 12 MiB, every object kept. It
checks that after the requested compaction the tables are the ones made at the first, over the
reservation, their touched share 0 in the rule's marks and in `sideTableWords`, the share the
compaction used reported given back with none in use, and on macOS and Linux that the system took
at least a granule of their pages back, which the heap's count of words given back in the pause
shows too (the review's m2: the test's first heap, 210 364 carved words, gave no whole granule
back, and its marks alone were bookkeeping); that the next compaction makes no tables again, its
share
in use at least its carved words and at most the threshold, up to which the work between rounds
touches ahead, never the reservation, and its touched mark its carved words; and that the
survivors are whole. The footprint is not read in the test; the reproduction reads it.

**Before and after** (untimed: main 2951134e against a603f7da, the shipped binary under
`/usr/bin/time -l` three times and the `gc-log` build three times for each line, over the same
13 MB image; the integrator's `check.sh` ran beside the before):

| Reproduction | Footprint, before → after | Second compaction, before → after |
|---|---|---|
| `always`: `collectGarbageCompacting; collectGarbage` | 763 to 764 → 45 MiB | 36.3 to 37.9 ms (its mark 35.2 to 36.6) → 1.48 to 1.56 ms |
| `always`: two `collectGarbage` (the control) | 45 → 45 MiB | 2.3 to 2.9 → 1.58 to 1.63 ms |
| `auto`: two `collectGarbageCompacting` | 763 → 45 MiB | 36.7 to 43.9 → 2.0 to 2.4 ms |
| `auto --heap-limit 1G`: the same | 65 to 67 → 45 MiB | 3.6 to 3.8 → 1.56 to 1.61 ms |

S, the image suite (`manytalk test --seed 1`) under `--gc-compact always`, the footprints WS-P10.1
marked (813 to 821 MiB against the copy's 125), read again untimed: main once a leg, a603f7da
twice, each with its `gc-log` run. Its one requested compaction (`InspectorPrimitivesTest`'s) is
followed by a compaction that remade the tables:

| S under `always` | Footprint, before → after | The compaction after the request, before → after | Longest pause, before → after |
|---|---|---|---|
| The reference executor | 811 → 81 to 82 MiB | 30.89 ms (its mark 30.26) → 1.60 to 1.62 ms | 30.89 → 6.03 to 6.23 ms |
| 15 workers | 818 → 85 MiB | 34.92 ms (its mark 34.17) → 2.44 to 2.47 ms | 34.92 → 6.24 to 7.65 ms |

Every run passed 1 729 tests, 0 failed, 130 skipped. The requested compaction's pause now gives
57 344 words of the tables' pages back.

**Windows** (decided by reading, as the brief asked; unmeasured, the arm WS-RC3's): the tables are
still freed there, as on every system but macOS and Linux. `mt_platform::give_back` gives nothing
back on Windows (D.8: the reservation's arm decommits its own words), so kept tables would keep
their pages. On the reservation arm the tables cover twice the carved words, at least 1 Mi words,
not the reservation, so their remaking after a free is a pass over the share of twice the carved
range — twice what C.5's first touch of the carved range costs, not a pass over the reservation's
share —, whatever the system's heap does with the freed block (the review's n4 corrected the
factor); WS-RC3 gives them a reservation of their own, decommitted by `decommit_from` (A.9, C.4).
Under `zeroed-semispaces`, a measuring build, they cover the 2 GiB ceiling's share, about 45 MiB;
whether the system's heap zero-fills a reused block of that size was not read.

**Departures.**

- *C.5's text unchanged*: it names no freeing (the side tables' pages "given back"), and the
  tables are still "made at the first compaction" (C.4), now once.
- *The pause's note counts the tables' pages*: `gc-log`'s `given_back_words` and `give_back_ns`
  and the stop's pause include them on the return, after a requested compaction and after a
  collection that leaves the heap at the copying bound, beside the semispaces'.
- *Whole granules*: a give-back advises the 64 KiB granules wholly inside each table's share, so
  up to two granules a table stay touched — the reproduction's 13 MB heap gave 16 384 words back
  of about 37 000, in under 0.01 ms; at 1 GiB of carved words about 22.5 MiB against at most
  384 KiB kept.
- *The tables' address space stays reserved* for the heap's life once made on macOS and Linux
  (0.7 GiB at the default ceiling; untouched pages cost nothing): there C.4's refusal can now come
  only at the first compaction and after a refused give-back, where WS-RC2 asked again after each
  give-back; elsewhere the tables are freed at each give-back and asked for again at the next
  compaction, as before (the review's n4). Its path and its test are unchanged, and so are RC2's
  M4 behaviour and its test, which now read the share in use 0.
- *The last region's tail* (the review's n2, accepted): a compaction's count and clear write the
  blocks of the region that holds its top whole, up to 31 bitmap and block-offset words past the
  share it takes up. On macOS, where the share ends within those words of a granule's end and an
  earlier give-back reached the page past it, that page — at most one in each of the two tables —
  is written without its take-back and left out of the footprint until a later take-up reaches
  it. The words' values are not at stake (`SideTables`' rustdoc).

**The hold, skipped** (the brief: skip it where the untimed numbers settle the matter beyond
doubt). The compaction after a give-back fell from 31 to 44 ms to 1.5 to 2.5 ms, fourteen to
twenty-five times, in every run of both readings, and the footprint from 763 to 818 MiB to 45 to
85 MiB, which no machine's load moves; the remaking's time sat in the mark phase, where its
zero-fill falls. A quiet hold would refine numbers no decision waits on.

**Review findings and their resolution** (the independent review of 90b15fc7..39fdfe53,
2026-11-19: 0 blocking, 0 major, 2 minor, 7 nits; a static review, the measuring lock held by
WS-Z3r's gates throughout; each checked against the code before it was acted on; the
integrator's dispositions).

| Finding | Checked | What was done |
|---|---|---|
| m1, no CHANGELOG entry for a fix of about 0.7 GiB and 30 ms in the default the Unreleased section ships | Confirmed | One `### Fixed` entry, in RC2b's form |
| m2, the test checked the bookkeeping, not the give-back: `given` comes from `fetch_max(used)` whatever `give_back` answered, an `Err` swallowed | Confirmed: the test's heap, 210 364 carved words, gave 0 bytes back, no whole granule lying in the bitmap's share, and the test passed | The heap is about 12 MiB, every object kept; on macOS and Linux the test asserts that the system took at least a granule of the tables back (a test count of the bytes `madvise` gave back) and that the heap's count of words given back in the pause grew by them — passes; a refused `madvise` now answers `None` (n5) |
| n1, `verify_zero` checks fewer bitmap words than `count` reads, up to 31 of the last region | Confirmed | It checks the blocks of every region up to the one that holds the top, that one whole |
| n2, the count and the clear write the last region's tail outside the share taken back | Confirmed: on macOS, at most one page in each of two tables, where the share ends within 31 words of a granule's end | Accepted: stated in `SideTables`' rustdoc and the departures above |
| n3, the poison overstated: fresh tables, a grown share and Linux after a give-back read zero, and no seeded defect shows it catching anything | Confirmed | The checks' text and the clear's rustdoc say where the poison is read, where zero is, and that it is a guard, not a demonstrated check |
| n4, the Windows reasoning undercounts the remake (twice the carved words); the refusal "only at the first compaction" holds off Windows only | Confirmed | Corrected: the remake is a pass over twice the carved range's share; the refusal's sentence split by system |
| n5, the split is `cfg(not(windows))`, but pages go back on macOS and Linux only; elsewhere, or on a failed `madvise`, kept tables keep their pages while the ceiling counts none | Confirmed | Kept on macOS and Linux alone, freed elsewhere; a give-back the system refuses frees them too (`SideTables::give_back` answers `None`, `SharedHeap::free_side_tables`), stated in the rustdoc |
| n6, stale docs: `Step::side`, `background.rs`' module doc, `architecture.md` | Confirmed | Corrected, with every "off Windows" the slice wrote |
| n7, the `StartNotCleared` test catches any record that is not zero, here region 1's, not the harmful case its text describes | Confirmed: region 1's record, 2 050 | The test's text says what it shows — the check, not the harm — and when such a record would mislead the count |

## Implementation notes of slice WS-RC2d (ADR-034 B.1 to B.3, C.5; D116; 2026-11-19)

On branch `ws-rc2d` from main 559614bd (the administrator, 2026-11-19 09:55: "Re 1: auto is
approved."; D116), on the release machine. Untimed throughout: no hold was taken (the brief:
WS-P10.1's `budget` readings stand for the release machine, WS-P10.2 reads x86-64). The readings are
in `benches/RESULTS.md`, "`auto` with `budget`'s meaning (ADR-034 B.3, D116; WS-RC2d)".

**What was built** (`SharedHeap::rule_after`, `Compaction`, the load, the heap's creation).

- *The bound* (B.1, B.3): under `auto` with a ceiling, E's rule places the threshold under C′ from
  the heap's first collection (`Compaction::bound_is_compacting` answers `auto` too), as the
  measuring setting `budget` was built; the method is B.2's test, unchanged (`method_for`,
  `copy_fits`). The index allocation may reach after a collection is C′ and the tails, as under
  `always`; a round whose side tables were refused keeps the copying bound (C.4, as ruled).
- *What remains of the switch and the return* (B.2's amendment). `RuleState::switched` keeps its
  name and marks a compacting heap's pages, no longer a bound. **The switch** is the pause that
  places E's threshold past the copying bound (`capacity > copying`), or, as before, whose live
  words and leading request pass it within C′: the idle semispace is given back in it, nothing is
  touched ahead of it, the side tables are kept, and the rule reads the compaction's ĉ from the next
  pause (from this one after a switch by the request, the method's ĉ being chosen before the
  threshold is placed). **The return** is unchanged: a full collection that copied with E's
  threshold and the round's request within the copying bound; since this slice's review (M1, below)
  its pause gives both semispaces' pages above the threshold and its tails back. **D113's
  give-back** is unchanged:
  while the heap is switched, every pause whose threshold lies within the copying bound gives both
  semispaces' pages above it and its tails back. `compaction_switches`, `compaction_returns`, B.4's
  `switches` and `gc-log`'s `switched=1` and `returned=1` count these pauses, and a heap loaded
  switched counts one switch, which `gc-log` records in no collection.
- *The load* (B.2, C.3): under `auto` the bound is C′, and the heap loads switched where the load's
  threshold, twice the image (E.5), or the image itself passes the copying bound — a ceiling between
  about 1.02 and about four times the image, where before it was below twice the image.
- *The heap's creation*: under `auto` the initial threshold stays within the copying bound, the heap
  starting with a copying heap's pages, as before.
- *Retired* (B.3): `Compaction::Budget`; the features `compact-budget` of `mt-heap` and `manytalk`;
  the word in `--gc-compact` and `MANYTALK_GC_COMPACT`, now the usage error that names `never`,
  `auto` and `always`; `scripts/check.sh`'s `compact-budget` steps (its `gc-log` clippy and
  unit-test steps as before WS-RC2, its `gc-census` steps without the cli's branch); `gc_costs`'
  `+budget` condition; `#budget` in `InspectorPrimitivesTest` and the primitive's documents; the
  unit test `budget_is_bounded_by_c_prime_from_the_start`, whose claim, out of memory at C′ with the
  copy while it fits, is `under_auto_a_live_set_past_half_the_ceiling_runs_to_c_prime`'s for `auto`.
- *The command line* (development.md's rule since slice WS-D2, a CLI change updating
  `docs/use/cli.md` in the same change): the page's `--gc-compact` and `MANYTALK_GC_COMPACT` rows, the
  heap's bound under each setting, its "Compaction" section and the measuring builds' table without
  `compact-budget`; `manytalk help`'s `--heap-limit`, which said "at most half the ceiling" and "a
  ceiling below twice the image" for every setting, now names C′ and the image with its side
  tables, half the ceiling and twice the image under `never` alone.

**The choices**, each said in B.2's and C.5's amendments.

- *The pages follow the copying bound, not `budget`'s every pause.* As built, `budget` gave its idle
  semispace back in every pause and planned no touch ahead whatever its threshold, so every copy
  wrote into pages given back. D116 keeps heaps below C/4 as they were, so the new `auto` does that
  only while its threshold lies past the copying bound, where a threshold up to C′, the active
  semispace and the side tables leave the idle semispace no room; within it ADR-032's pages stay.
- *The switch by the threshold.* The copying bound no longer caps the threshold, so the pause that
  places it past must give the idle semispace back there: the mutators carve up to that threshold
  before the next collection, and the idle semispace touched ahead to the last copy's extent beside
  it would pass the ceiling.
- *The initial threshold within the copying bound*, not `budget`'s C′ (the review's n4): the heap
  starts with ADR-032's pages, as `auto` did; the difference is the first collection's alone, for
  ceilings under about 17 MiB, whose half lies below the default initial threshold.
- *No number added*: the switch and the return read E's threshold against the copying bound, and
  D113's give-back is as it was.

**The tests** (`auto_tests`, `lib.rs`, `compact_tests`, the cli; every shipped number as shipped).

| Test | What it shows | Before (main 559614bd) → after |
|---|---|---|
| `between_a_quarter_and_half_the_ceiling_auto_compacts_at_the_floor` (new; the brief's) | 0.35 C live under a 32 MiB ceiling, E's floor alone, then 6 Mi words of garbage: every collection compacts, the heap switched, as often as `always` | 13 copies and no compaction (`budget`, in its build, and `always` 4 compactions) → 4 compactions |
| `a_loaded_heap_takes_its_ceiling_or_fixed_heap_and_is_refused_below_its_image` (extended) | a ceiling of three times the image loads switched, one of six times as a copying heap | at three times loaded copying, its threshold capped at the copying bound (6 210 words against 6 330) → switched |
| `open_labels_within_the_copying_bound_leave_the_heap_copying` (M3, rewritten) | live words swept from 0.40 to 0.56 of the copying bound with 0 and 6 labels: every heap that did not switch copied at every collection; at least three switch | — (the threshold no longer sits at the copying bound by the cap); with the labels' chunks taken out of the copying bound the check fails: six labels at 0.46 compact three times unswitched |
| `a_compaction_by_late_labels_returns_and_gives_its_side_tables_back` (M4, renamed) | 64 labels opened after the threshold was placed make B.2's test fail: that collection compacts and its pause switches; the side tables kept while it compacts, given back at the return once the labels close, copies after | an unswitched compaction, its tables given back at once → a switched one, its tables given back on the return |
| `without_labels_the_heap_copies_at_the_copying_bound` (M4's control) | the same heap without labels copies, its threshold within the copying bound | E's floor alone now, the clock's B* passing the copying bound |
| `refused_side_tables_copy_under_the_copying_bound_and_are_asked_for_again` (m1) | the refused round is the full collection the garbage leads at C′: a copy, the round at the copying bound, its request out of memory; the next compaction makes the tables, the heap switched again | a requested collection was refused; the next collection may now copy, B.2's test passing after the refused copy, and serve the request under C′ |
| M1, M2, m5, D113's three, m7, the switch and the return | unchanged code, passing; the switch's and the oscillation test's documents name the new switch | — |
| `the_gc_compact_setting_is_parsed_for_run_test_serve_and_verify`, `compact_tests` | `budget` a usage error, `Compaction::parse("budget")` none | `budget` accepted in the measuring build alone → refused everywhere |

M4's case as the review stated it, a compaction that leaves the heap copying with its side tables,
lapses for late labels: the labels that make B.2's test fail lower the copying bound below E's
threshold in the same pause, which therefore switches (a threshold within the copying bound the
labels lower passes B.2's test with those labels, M3's own guarantee, so where the test fails the
threshold lies past that bound). Its concern, no compaction at every collection and no side tables
held while the heap copies, is the renamed test's; the expression that gives the tables back after a
collection that leaves the heap copying still serves the return and the refused round.

**S's 244 MiB** (WS-P10.1's finding: `budget` at three times S's peak, 42 655 KiB, read 229 to 256
MiB of peak footprint in H6's gc-log runs against `auto`'s 111 to 123 and the base's 113 to 114).
Neither the threshold rising to C′ by design nor pages that C.5 would give back:

- the heap's touched pages are bounded by the ceiling, 41.7 MiB, which B.2's test and C.5's
  give-backs keep, so a rise to C′ adds at most about half the ceiling to `auto`'s; and `budget`
  gives back more than `auto` there, not less (198 M words in 108 pauses over the suite against
  `auto`'s 7.8 M in 156, the reference executor);
- the excess is the process's footprint over its resident set — RSS read 118 to 120 MiB under
  `budget`, `auto` and the base alike in H6 —, and it is intermittent: WS-P10.1's own binaries
  (0591a8e1) read 114, 120 and 150 MiB in its harness today, 119 and 120 run alone; main 559614bd's
  `budget` read 92 to 109 MiB in 23 of 25 runs and 131 and 152 in two, `auto` 96 to 108 in five; a
  build of main recording the footprint in each `gc-log` record put the peak's rises at the suite's
  first collection (55 MiB), its 27th and 59th, and the requested compaction (n = 131), to 91 to 95
  MiB in nine runs;
- the tight grid below reads S at three times at 119 to 120 MiB at the reference executor and 103 to
  111 MiB at 15 workers, main's `auto` and `budget` and the new `auto` alike.

What makes the footprint pass the resident set now and then is not established; the new `auto` gives
back what `budget` gave back at three times S's peak (its threshold lies past the copying bound
there), so it may show it too. Reported, not hunted (D75). Nothing was changed for it.

**E.5 (ii) at the default** (untimed; RESULTS.md's section): every counted sample, both executors,
each binary's `gc-log` build over main's image: **no collection that `auto`'s test chose compacted
and no pause switched in any of the 44 runs** of the branch, as of main (S's one compaction is
`InspectorPrimitivesTest`'s request). The collection counts are main's in all eleven samples at the
reference executor — the runs alike collection by collection in nine; S and T2 differ as main's own
runs of `auto` and `never` differ there, which WS-RC2 found does not repeat itself — and in nine at
15 workers, F (44 against 52) and the 128 MiB churn (10 against 14) within the wall clock's spread
(WS-P10.1 read 92 and 15).

**The tight grid** (untimed; RESULTS.md's section and its two tables, E.1 (d)'s 44 cells at each
executor, two `gc-log` runs a cell): the new `auto` reads as main's `budget`. At the reference
executor its outcome is `budget`'s in all 44 cells (every one runs), its collections lie within five
of `budget`'s in 44 (as many or fewer in 43; S at three times one more, 181 against 180), its peak
footprint within 10 % of `budget`'s in 44. At 15 workers the same three counts read 44, 44 and 44,
the collections at most `budget`'s in 33 and one more in eleven: in eight, the 512 MiB and 1 GiB
churns, during the setup's growth, where the new `auto` still copies with ADR-032's pages and reads
a shorter pause per word than `budget`, whose copies wrote into pages given back, so that its rule
placed smaller budgets; S at three times (178 against 167 and 177), T4 at three times and F at 1.9
within a run's spread. Against main's `auto` it removes the storm below the copying bound: at three
times the peak F collects 54 to 55 times at 15 workers against 280 to 341, T1 16 times against 112
and S 180 to 181 against 319 at the reference executor; and where main's `auto` held the copy's
memory it holds `budget`'s (the 1 GiB churn at three times, 15 workers: 2 336 MiB against 3 302). It
departs from `budget` in its compactions where its threshold falls back within the copying bound: F
at three times at the reference executor collects 123 times as `budget` does, 19 compactions against
49, switching and returning three times and copying between.

**The suite under `--heap-limit 48M` at 15 workers, 21 times** (WS-P10.1's series, the branch's
release binary over its image, 2026-11-19 10:47 to 10:57): **21 of 21 runs passed**, 1 729 passed, 0
failed, 130 skipped each (main read 21 of 21, WS-P10.1). The heap loads switched there (twice the
image's 1.63 M live words past a copying bound of about 2.9 M) and its `gc-log` run compacts 50 of
181 collections at either executor, where main's `auto` copied 231 times and main's `budget`
compacted 50 of 180; under `MANYTALK_GC_STRESS=10000` it copies all but the requested one of about 1
150, giving the idle semispace back in each pause.

**E.4's checks under the new `auto` at `--heap-limit 48M`** (RESULTS.md's section): the heap
verifier after every collection (`heap-verify`) and GC stress at `MANYTALK_GC_STRESS=10000` with
both verifiers, each at the reference executor and at 15 workers: 1 729 passed in every run, no
store bypassed the site. The suite compacts 50 of its 181 collections there (the `gc-log` build;
main's `auto` copies 231 times, main's `budget` compacts 50 of 180). The layout oracle's mode,
`MANYTALK_SLIDE_ORACLE=1`, passed 1 728, its one failure a pre-existing one (below); the layout
oracle's own check is `mt-heap`'s unit tests, 169 passed.

**Findings.**

- *At the copying bound's edge the switch and the return can alternate* (B.2's amendment's
  hysteresis). With no compaction before it a switched heap holds no side tables, so B.2's margin is
  the copy's chunks alone, and a threshold that straddles the copying bound switches and returns in
  turn: under a 64 MiB ceiling, E on counts, a live set wiggled between 0.490 and 0.500 of the
  copying bound switched and returned 15 times in 40 collections, none compacting, and gave back
  60.7 M words, about seven times the ceiling; main's `budget` gave back 127.0 M words in the same
  run (its idle semispace in every pause), main's `auto` none (its threshold capped). Wiggled from
  0.48 to 0.52 or 0.46 to 0.54 the heap switched once and compacted 25 of 40 times, giving back 21.4
  and 23.8 M words against `budget`'s 25.5 and 26.0 M. (A scratch test, not kept.) That is not a
  bound in general (the review's m1): a switched heap whose threshold dips within the copying bound
  by less than B.2's margin gives back above it in each such pause (D113) and carves the pages
  again, with no return — the review read 45.2 M words in 60 collections at 0.490 under 64 MiB, 50
  compactions and no return, where `budget` gave back none. The new `auto` gives back about one
  idle semispace a switch, and D113's give-back while switched. The refinement the review records
  as open, to be taken should E.2's `switch` row (WS-P10.2) show the churn: a margin, so that
  D113's give-back and the return run only with the threshold inside the copying bound by B.2's
  own margin. The rule first suggested here, a switch only where keeping the idle semispace would
  pass the ceiling in touched pages, is not safe as stated: a compacting heap left unswitched would
  hold the idle semispace and the side tables at once, which C.3 would then need to count.
- *The build with both verifiers aborts under a tight ceiling without GC stress*, on main as on the
  branch: at `--heap-limit 48M` the suite's second collection comes after more than 1 Mi stores,
  which overflow the barrier log (1 Mi records), and that build aborts on an overflow, its last line
  `barrier-verify: the interval after collection 2 overflowed and is not verified`.
  `scripts/check.sh` runs it under GC stress alone, where it passes; E.4's verifier runs above took
  `heap-verify` alone.
- *The layout oracle's mode fails one test* on main as on the branch, at 48M and at the default
  ceiling: `InspectorPrimitivesTest>>testCollectGarbageCompactingCompactsAndCompactionsReportIt`,
  since the oracle's compactions are not counted in `RuntimeDiagnostics compactions`. Reported.
- *D116's "below C/4" read exactly*: a heap is unchanged where E's threshold stays within the
  copying bound. E's floor of twice the live words keeps a heap below about C/4 there unless its B*
  asks for more, which the copying bound capped before and C′ caps now: such a heap now compacts
  where its budget was squeezed, as `budget` did. At the default ceiling no counted sample comes
  near it (the largest threshold 5.8 GiB against about 16 GiB).

**Review findings and their resolution** (the independent review of e5b60776, 2026-11-19: merge
after fixes; each checked against the code before it was acted on; the integrator's rulings of
13:24).

| Finding | Checked | What was done |
|---|---|---|
| M1, a return by an early copy keeps the old from-space touched: every later full collection fails B.2's test and compacts unswitched, the heap at 1.071 C (main 1.073 C, through a switch by a large request) | Confirmed: the reviewer's reproduction failed on e5b60776 at 32 MiB (2 600 592 + 1 890 120 words against 4 325 376) and 512 MiB, pages on and off | The pause that returns gives both semispaces' pages above the threshold and its tails back, as D113's give-back does, the leading request's words kept (`rule_after`; B.2, C.5 amended). `a_return_by_an_early_copy_gives_the_old_from_space_back` and `…_at_512_mib`, committed failing first (5fed756b), pass. The m7 test's n8 check no longer reaches a give-back, so n8 has its own test, `a_give_back_keeps_the_words_of_the_request_that_led_its_round` (fails with the give-back from the index alone) |
| The test gap: no test covered an unswitched compaction | Confirmed: after the fix no test reaches one (late labels switch the heap in the compaction's pause; M1's state was the other way there) | `an_unswitched_compaction_gives_its_side_tables_back`, through a test-only hook that fails B.2's test once (`gc::copy_unfit_once_here`): no switch, the side tables given back, the heap within the ceiling and two copy chunks, copies after; fails without the tables' give-back |
| m1, "at most what `budget` gave back" is not a bound | Confirmed: 45.2 M words in 60 collections at 0.490 under 64 MiB, 50 compactions and no return, against `budget`'s none | B.2's hysteresis and the finding above restated: about one idle semispace a switch and D113's give-back while switched; the review's margin recorded as open; the page rule first suggested here not safe as stated |
| m2, C.4 still said a refusal under `auto` is out of memory | Confirmed | C.4 amended to the ruling on WS-RC2's m1 |
| n1, compact.rs's "leaves the heap at the copying bound" | Confirmed | "leaves the heap copying" |
| n2, `switches` docs omitted the load's switch | Confirmed | B.2's amendment, these notes, `corpus/PRIMITIVES.md`, `RuntimeDiagnostics compactions`' comment and the primitive's rustdoc (`mt-interp`, a commit of its own) |
| n3, the layout oracle's compactions not counted | Confirmed, on main too | A small fix of its own, not this slice's (the integrator) |
| n4, the two verifiers' build aborts on an overflow | By design | None |

*The readings again* (the integrator's ruling: the tight-grid cells whose `gc-log` shows a return,
both executors, untimed, two runs each, on 5a1552f1's `gc-log` build): only F at three times
returns. At the reference executor its peak footprint read 152.2 and 152.9 MiB before the fix and
149.0 and 150.1 MiB after, 123 collections each, 19 and 18 compactions, three switches and returns
in one run and two in the other (WS-RC2's m4 residual); at 15 workers, where it does not return,
177.7 and 178.6 MiB before and 173.1 and 173.2 after, 54 to 60 collections, one switch.

## Implementation notes of slice WS-K24 (ADR-034 B.2, B.4, E.4; 2026-11-19)

On branch `ws-k24` from main d86c47f5, rebased on edf474b9 (WS-RC2d's merge), on the release
machine (the administrator, 2026-11-19 13:37: "Yes, please still start what can be prepared.").
The WS-RC2d review's n3, a defect of the test build `heap-verify`: under `MANYTALK_SLIDE_ORACLE=1`
every full and requested collection compacts by the layout oracle (E.4), and its statistics never
counted a compaction, so `RuntimeDiagnostics compactions` read none and
`InspectorPrimitivesTest>>testCollectGarbageCompactingCompactsAndCompactionsReportIt` failed in
that mode, on main as on `ws-rc2d`.

**Counted now** (`slide_oracle.rs`' module documentation, "What it counts"): the count; the live
words; the words moved, an object's whose destination is not its source (the compaction's count,
new(A) being A in the dense prefix); the dense prefix as the compaction reads it (question 5),
though the oracle uses none; the stop's pause, the pages the rule step gave back in it included,
for the compaction's and the collections' pauses alike, the serial oracle's time; one thread;
`auto`'s switches and returns and the side tables' words as the rule step placed them. Left as
they are: `mark_rescans` (the oracle's marking stack never overflows) and the setting, which
`RuntimeDiagnostics compactions` reads from the session's configuration and the oracle does not.

**A second defect, which the run before the fix showed.** The oracle handed the rule step no
request (B.2: 0, where the copy and the compaction hand it the words of the allocation that led
the round), so under `auto` a round that a request past the copying bound led made no switch by
the request. On d86c47f5, before D116, the bound stayed the copying bound and the request was out
of memory: in oracle mode at `--heap-limit 48M` and 15 workers 16 errors in one run and 1 in the
next, in different tests, the first run's leaving the actor table full and attempts held, 82
errors and 6 failures more. Since WS-RC2d (D116: C′ from the start) the request is served, but the
switch is neither made nor counted (`switches`) and the idle semispace keeps its pages in that
pause. Fixed by one line of `gc.rs` (`collect_world` passes the request on), a commit of its own.

**Tests.** `slide_tests`' `the_layout_oracles_compactions_are_counted_as_the_compactions_are`: the
fixture and a heap with a dense prefix of two regions, each compacted twice by the oracle and twice
by the compaction at one thread, read the same count, live words, words moved and dense prefix
each round. `under_the_oracle_a_request_past_the_copying_bound_switches_auto_and_is_served`: a
request of the copying bound and 8 192 words, through the oracle under `auto` and a 32 MiB ceiling,
is served and switches. `oracle_mode_copies_under_never_as_the_shipped_build_does`: with oracle
mode on its thread, a heap under `never` copies a full collection, a requested one and a requested
compaction, under `auto` the oracle compacts all three. On main's sources the first fails (0
compactions against 1), the second makes no switch (before D116 it was out of memory); the third
fails on the decision before the ruling (a compaction under `never`).

**The image suite in oracle mode** (`heap-verify`, `MANYTALK_SLIDE_ORACLE=1`, `--heap-limit 48M`,
`--workers 15`, an image of the corpus): on edf474b9, before 1 728 passed and 1 failed (n3's test,
WS-RC2d's reading), after 1 729 passed, 0 failed, 0 errors. On d86c47f5 before, 1 625 passed, 5
failed and 100 errors, then 1 727 passed, 1 failed and 1 error (out of memory); after, 1 729
passed, twice.

**The gates' exposure.** Neither gate runs the image suite in oracle mode, so neither would have
failed on either defect. `scripts/check.sh` builds `heap-verify` with `barrier-verify` and runs the
suite with it under `--gc-compact always` and `MANYTALK_GC_STRESS=10000`, without
`MANYTALK_SLIDE_ORACLE`; `scripts/release-gate.sh`'s step 1d builds no `heap-verify` binary (its
oracle build, `copier-oracle,gc-log`, is the copy's oracle) and runs its compaction checks under
`--gc-compact always`. The layout oracle runs in them only inside `mt-heap`'s unit tests
(`check.sh`'s `cargo test`, step 1d's at the machine's counts, step 7), which now include the two
tests above. Nothing was added to the gates.

**Oracle mode under `never`: the integrator's ruling** (2026-11-19, 14:2x: "In oracle mode, the
layout oracle respects `--gc-compact never`: it replaces compactions and never creates them where
the setting forbids one. Under `never`, oracle mode copies as the shipped build does."). Once its
compactions were counted, n3's test failed in its `never` branch under `MANYTALK_SLIDE_ORACLE=1` and
`--gc-compact never` (run alone: expected 0, was 1; it had passed only because nothing was counted),
since the oracle compacted every full and requested collection, `collectGarbageCompacting`'s among
them, where the shipped heap copies (B.4). Now `slide_oracle::compacts` takes the setting: oracle
mode (`set_slide_oracle_always`, and `compact_here`, its form on one test thread) compacts every
full and requested collection but under `never`, where the collection copies;
`Heap::collect_by_slide_oracle`, the tests' own ask for one compaction, compacts whatever the
setting, as the layout oracle's tests on `never` heaps need. One line of `gc.rs` passes the setting.
`docs/use/cli.md`'s row of `MANYTALK_SLIDE_ORACLE` says so. With it, the image suite in oracle mode
(as above, on c51aad3e) passes at the default setting and under `--gc-compact never`, 1 729 each.

**Not in the CHANGELOG**: the test builds are not shipped, and the shipped binary's behaviour is
unchanged.

## Implementation notes of slice WS-E10.2 (ADR-034 B.1; 2026-11-19)

**What was built.** The setting in force lives in the boxed `RuleCell` beside the copy threads
(ADR-032's notes of this slice) and starts as `HeapConfig::compaction`. Every collection reads it
through `SharedHeap::compaction`: `compacts`, B.2's test (`tests_the_copy`), `method_for`, the rule
step's bound and pages and the copying bound (`HeapConfig::copying_bound_words_under`).
`WorldStop::set_compaction` changes it under a quiescence round of the collections' own handshake,
so a collection reads one setting from its start to its end. The load keeps the start's setting.

**`never`'s admission** (as the review's m3 left it): `never` is taken where the heap holds what
`never` from the start would hold. It is refused, with the reason named:
- while `auto` has switched;
- with the ceiling below twice the live words (C.3);
- with the logical threshold past `never`'s own bound, half the ceiling (`PastNeverBound`, a heap
  under `always` that grew past it);
- where a semispace's touched or planned pages lie past what `never` holds, its bound, the last
  copy's tails and the next copy's (`TouchedPages`: pages a compaction touched), read from the
  marks without folding the work between rounds, which may run meanwhile.

A heap that ran under `never` takes it back after `always` or `auto` with no collection between.
The first build refused it there, against `auto`'s copying bound, a few MiB below half the ceiling,
with a message saying the copy "would not fit" of a heap that was copying. A fixed heap and a heap
without a ceiling take `never` at once: their bound is the copy's already.

**The choice this admission makes** (the re-check's request, 2026-11-19): `never`'s admission
accepts `never`'s own steady state, not B.2's strict test. In that steady state, a threshold near
half the ceiling with a copy's tails above it in each semispace, B.2's worst case reads 1.04 to
1.075 C, so B.2's test would refuse heaps that `never` from the start runs as a matter of course.
The admission instead bounds what each semispace holds by what `never` itself places there, and in
the review's probes no heap it took went past what `never` from the start holds. A heap a compaction
touched beyond that is refused (`TouchedPages`) until `auto` returns it to the copy.

**The switch, one rule** (the review's M1 and n1). After every setting change, of either setter,
`SharedHeap::redecide_switch` decides `auto`'s switch again, the world still stopped:
- under `auto`, with a ceiling and no fixed heap, the heap is switched where its logical
  threshold, its carved words, or its active semispace's touched or planned pages lie past the
  copying bound, the one in force, which moves with the copy threads (a lane chunk a thread);
- a switch so made is counted in `switches`, as a load's is; a switched heap stays switched and
  leaves the switch only by B.2's return, inside a pause, where its pages above the threshold are
  given back (C.5);
- under `always` and `never` the heap is not switched: entering `always` ends a switch with no
  return counted, and `never` takes no switched heap.

The first build decided the switch on entering `auto` from the threshold and the carved words
alone. A heap that had grown past half the ceiling under `always` and dropped entered `auto`
unswitched with its active semispace touched where `always` had carved. Every later full collection
failed B.2's test and compacted unswitched, the idle semispace touched ahead, and nothing gave the
active one back: 1.107 C for good on a 32 MiB ceiling (the review's probe). With the touched pages
in the rule the heap enters switched and returns in one collection, within the ceiling. Raising the
copy threads lowered the copying bound under an unswitched heap (n1); the copy-thread setter now
decides the switch again too.

**The first compaction under `always`** (the review's n2): every compaction under `always` gives
the idle semispace's pages back before the side tables are touched, as a requested compaction does
(B.4). From the start that is a no-op, every pause having given them back already. After `always`
was set on a copying heap whose idle semispace was touched ahead (the review's probe: 1.027 C in
B.2's unit before the first compaction, against 1.016 C for `never` alone), the first compaction now
gives that semispace back before it begins, so that its marks and the side tables are never held
together. After the compaction the marks are 0 in either build: the first build gave the semispace
back in the compaction's rule step, a compacting heap's pause, after the side tables were touched
(the re-check's correction of what these notes first said). WS-E10.2b's test pins the order: the
idle semispace's marks are 0 as the compaction begins.

**Who may set it** (the administrator's decision D120): any code of the image, as VisualWorks'
`ObjectMemory` settings are open; `SECURITY.md` says so, and no capability guards the setters.

**Readings and tests.** `RuntimeDiagnostics compactions` reports the setting in force; `heap`
reports `switched`, and its touched words count the plans as B.2's test does (the review's n5).
`mt-heap`'s `settings_tests.rs` covers:
- `always` and `auto` both ways, each the next collection's, and a requested compaction copying
  under `never`;
- `never` refused while switched, past half the ceiling or with touched pages after `always`, by
  C.3 under `always` with a live set past half the ceiling, and by pages a compaction touched
  (`TouchedPages`);
- a heap that ran under `never` taking it back, and `never → auto` switching only where the rule
  says, a small heap not;
- a fixed heap and a heap without a ceiling under `never`;
- the review's M1 probe as a regression test (it fails without the touched pages in the rule);
- the pages in B.2's unit after every setting change, a few collections later, within what `auto`
  from the start holds (1.013 C for that heap with no setting changed);
- since slice WS-E10.2b, four rules each pinned by a test that fails without it: the copy-thread
  setter deciding the switch again, the start's count taken above the cap, the idle semispace given
  back before a compaction under `always` begins (a test-only reading of its marks then), and
  `touched_words` counting the plans.

## Implementation notes of slice WS-RC3 (ADR-034 A.9, B.2, C.4, C.5; 2026-11-19)

On branch `ws-rc3` from main 970df1ce (the administrator, 2026-11-17 23:57: "Please go on."; D102,
D104), written on the release machine and rebased onto main bbb12601 (WS-RC2d, WS-K24, WS-E10.2
and WS-AP1 merged) before its checks ran on the administrator's Windows machine, on the evening of
2026-11-19. What ADR-034 leaves to Windows' reservation arm,
`cfg(all(windows, not(feature = "zeroed-semispaces")))`.

**What was built.**

- *The side tables' reservation* (A.9, C.4; ADR-024 B.6). `mt_platform::ReservedTable<T:
  Atomics>`, a commit of its own (f1717a3d): a `Reservation` lent as a table of `T` by its
  committed prefix, as whole elements and never as words (`commit_to`, `committed_elements`,
  inlined, and the unsafe `decommit_from`, whose contract is `Reservation::decommit_from`'s). No
  foreign function is added. On the arm `SideTables` holds three of them (`compact::Table`), made
  at the first compaction over the semispace's reservation's share — the size off the arm, where
  WS-RC1 had zeroed allocations over twice the carved words, at least 1 Mi words, grown with them
  — with nothing committed.
- *The commit ahead of the mark* (C.4). `SideTables::take_up`, before the mark, commits each
  table's elements up to the end of the region that holds the top: the count and the clear write
  that region's blocks whole (WS-RC2c's review n2), and on the arm a word past the commit is past
  the borrow, which its bounds check stops. The work between rounds' touch ahead commits first
  (`SideTables::touch`, as `Space::touch` does) and stops where the system refuses.
- *The decommit* (C.5, B.4). Where macOS and Linux give the tables' pages back — on `auto`'s
  return, after a requested compaction and after any collection that leaves the heap copying —
  the arm decommits every committed page of the three tables and keeps the reservations
  (`SideTables::give_back`, now an `unsafe fn` on every platform: inside a pause, no other thread
  using the tables and no borrow of them used after the call); the next commit hands the pages
  out zeroed, which the tables' contents between compactions allow (`SideTables`' rustdoc). Under
  `--zeroed-semispaces` (`HeapConfig::zeroed_semispaces`) the tables are zeroed allocations over
  the reservation's share, committed whole when made, freed when given back (C.4).
- *One view, one borrow* (A.9). As built, one view of the active semispace and one borrow of the
  tables (`compact::Side`: on the arm the three committed prefixes, borrowed after the commit
  ahead; off it `&SideTables`) serve the whole stop; nothing carves the semispace or commits the
  tables until the install, whose `lower_top` carves the live words again after the last slide;
  the give-backs in the rule step's pause follow the last use of either, and the test builds'
  third visit takes a view of its own.
- *A refused commit of the tables* (C.4; WS-RC2's review n2). The compaction gives the tables'
  pages back — what the refused call committed with the rest —, keeps the reservations, and the
  collection copies within its reservation, its round at the copying bound (C.4 as WS-RC2 built
  the integrator's ruling); the rule step of that round resets the tables' marks.
- *A refused copy commit compacts* (B.2; F.1's row). `SharedHeap::copy_fits` on the arm: where
  the counts pass, the leader commits the to-space as the copy would before anything moves
  (`copy_commit_granted`: the active semispace's carved words, a lane chunk's tail for each
  copying thread, a copy chunk's for each label, `gc_par`'s `copy_bound`), and a refusal sends the
  collection to the compaction instead of the process's out-of-memory report. The copy that
  follows a granted commit finds it made.
- *What stays an abort* (A.9, the review's m4). A carve past the commit ahead mid-copy, as
  before; and the copy's commit ahead refused where no compaction stands in — under `never`, where
  B.2's test does not apply (`--heap-fixed`, no ceiling), for an image's save or load, and for the
  copy a refused round of the tables falls back to: the process's out-of-memory report before
  anything moves.
- *The switch's decommit of the idle semispace* (C.5): nothing of the arm's own was left to build.
  Since WS-RC2d (D116) the switch, the return and the shrink give pages back through one path,
  `SharedHeap::give_back_now`, whose `Space::give_back` on the arm is the reservation's decommit
  from the given word on (`Reservation::decommit_from`, WS-RC2's code), above the semispace's bump
  pointer and inside the pause (ADR-032 E.3's argument); the next carve or copy commits first.

**Off the arm nothing changes.** `Side` is `&SideTables` there and the reads the compaction makes
of the tables are one text for both (`side_reads!`); `take_up` and `touch` answer whether a commit
was granted, always so off the arm; `give_back` is an `unsafe fn` with the contract it had in
prose. `cargo test -p mt-heap -p mt-platform` on the release machine: 168 and 35 passed.

**Tests** (`arm_tests.rs`, compiled on the arm alone; the test hooks `space::limit_commits_here`
and `compact::side_commit_limit_here` give a semispace or the tables a commit limit, so that the
reservation's own refusal is what the tests meet):

- `the_side_tables_are_reserved_committed_ahead_of_the_mark_and_decommitted`;
- `a_refused_commit_of_the_side_tables_copies_and_gives_them_back` (C.4, n2);
- `a_later_tables_refused_commit_gives_back_what_the_earlier_ones_committed` (WS-RC3's review m3,
  pinning n2): at the first compaction, the tables' marks 0, the bitmap's and the offsets' commit
  granted and the region records' refused; the compaction's own give-back leaves nothing
  committed, counted with the pauses' pages (`compact::side_table_commit_limits_here` gives each
  table a limit of its own);
- `a_refused_commit_of_the_copy_compacts` (B.2): every collection compacts with the to-space's
  commit limited, none without;
- `what_stays_an_abort`: under `never`, and under `always` with the tables refused too, the
  process's out-of-memory report (child processes);
- `under_zeroed_semispaces_the_side_tables_are_allocations_and_the_threshold_reaches_c_prime`;
- `mt-platform`'s `a_reserved_table_commits_lends_and_decommits_whole_elements` and
  `a_reserved_tables_refused_commit_leaves_its_prefix`; and WS-RC2c's
  `a_give_back_keeps_the_side_tables_and_the_next_compaction_makes_none` now counts the arm among
  the platforms that keep the tables.

**The checks.** On the release machine before the rebase: clippy `-D warnings` for both Windows
targets (`mt-heap` and `mt-platform`, all targets, default and all features) and the workspace for
macOS, clean; `cargo test -p mt-heap -p mt-platform`, 168 and 35 passed. After it, on the
administrator's Windows machine (x86-64, 64 cores, rustc 1.99.1), at 5a1e52a5 (the rebase's two
corrections below) — data, never a measurement. On the release machine after the rebase, clippy
for macOS and `scripts/check.sh` wait for WS-Z3r's holds (pending when the slice handed back).

| Check | Result |
|---|---|
| `cargo fmt --check`; clippy `-D warnings`, the workspace, all targets, x86-64, default and all features | clean |
| clippy `-D warnings`, the workspace, all targets, `aarch64-pc-windows-msvc`, default and all features | clean (`cargo +1.99.1`, below) |
| `cargo test -p mt-platform` (the reserved table's two tests among them) | 37 passed |
| `arm_tests`, the five tests of the arm | 5 passed |
| `cargo test -p mt-heap`, default and with `heap-verify` | 201 and 35 passed, each |
| `cargo test -p mt-heap --features zeroed-semispaces` | 189 passed, 3 failed — the same three on main bbb12601 (below) |
| `cargo test --workspace` | 1 506 passed, 0 failed, 7 ignored (94 test binaries) |
| `cargo test --workspace --features manytalk/zeroed-semispaces --no-fail-fast` | 1 476 passed, 21 failed, 7 ignored: `mt-heap`'s three above and eighteen of `manytalk`'s (below), none in WS-RC3's code |
| the image suite: both executors (the parallel one at 63 workers), at the default and under `always`; `--zeroed-semispaces` under the reference executor and, under `always`, the parallel one | 1 742 passed, 0 failed, 130 skipped, in each of the six |
| the image suite at `--heap-limit 48M` and 15 workers (WS-P10.1's series): three times, once under `always`, once in the `gc-log` build | 1 742 passed, 0 failed, in each of the five; the `gc-log` run: 188 collections: 132 copies and 56 compactions (49 full collections, 5 requested ones, 2 requested compactions); 330.8 M words given back |
| E.4's oracles under `always`, both executors: the slide oracle (`MANYTALK_SLIDE_ORACLE=1`, GC stress 10 000) and the heap verifier after every collection under GC stress 10 000 (the `heap-verify` build); GC stress 2 000 on the shipped binary | 1 742 passed, 0 failed, in each of the six |
| `--zeroed-semispaces`, 1.25 GB live (156.2 M words, past half of the 2 GiB ceiling, 134.2 M words) | ran: one compaction, the heap switched; peak commit 4 271 MiB, working set 1 264 MiB |

**The footprint** (`run --eval`, each three times; the process's peak commit and peak working set
from `K32GetProcessMemoryInfo`, MiB; the base is main bbb12601's shipped binary and image):

| Case | Peak commit, base | Peak commit, WS-RC3 | `sideTableWords` after |
|---|---|---|---|
| `always`, `collectGarbageCompacting` then `collectGarbage` | 170.1 to 180.3 | 170.1 to 180.2 | 37 020 (both) |
| `always`, `collectGarbage` twice (the control) | 168.5 to 170.6 | 170.3 to 170.5 | 74 041 (base), 71 286 |
| `auto`, `collectGarbageCompacting` twice | 170.2 to 180.0 | 168.2 to 180.6 | 0 (both) |
| the same at `--heap-limit 1G` | 170.1 to 170.8 | 168.1 to 170.5 | 0 (both) |
| `3 + 4` | 168.2 to 170.5 | 170.2 to 170.4 | — |
| `3 + 4` under `--zeroed-semispaces` | 4 260.9 to 4 270.6 | 4 260.7 to 4 261.0 | — |

The working set stays 92 to 97 MiB in every case. What it shows (C.5): at the default ceiling
(about 64 GiB here, a quarter of the machine's memory) the tables reserve the ceiling's share,
about 1.4 GiB, and the peak commit does not move: the commit ahead takes the carved share alone
(the kernel image's 1.68 M live words), as C.4 says, and a requested compaction gives it back
(`sideTableWords` 0; the `gc-log` build's requested compaction gave 38 925 words back in its
pause). At this live set the share is under a MiB, within the reads' 10 MiB spread, so the
decommit's saving does not show in the peak; the arm's old tables, over twice the carved words,
were no larger here. `--zeroed-semispaces` commits its 4 GiB at creation (ADR-027 B.2), on both.

**The rebase's two corrections** (5a1e52a5), found by the machine's first run: WS-E10.2 had split
`copy_fits`, and the rebase carried the arm's commit ahead granted into `fits_under`, whose `state`
is a reference — its `drop` released nothing, so `copy_commit_granted` ran under the rule's lock
(clippy's `dropping_references`); it is asked in `copy_fits` again, after the guard is dropped.
And `a_refused_commit_of_the_side_tables_copies_and_gives_them_back` cleared its commit limit
before the first compaction, where the tables read it when they are made: the limit never applied.

**The review's fixes** (WS-RC3's independent review, 2026-11-19 23:56: merge after three minor
fixes; the ceiling, the lock order, the refused commit, A.9 and the merge held), as new commits:
m1, the rustdoc of `compact`'s module, `free_side_tables`, the copy's give-back on the return and
`gc_log`'s `given_back_words`, which still described the arm before the slice; m2, `docs/use/cli.md`
(`--gc-compact auto`: a refused copy commit compacts on Windows; `--zeroed-semispaces`: its side
tables, about 45 MiB, committed whole); m3, the test above, which fails without the give-back in
`collect_world_by_compaction`'s refused path; n2, that give-back counted with the pages the pauses
give back (`Background::note_given_back`) and in the pause's note (`RuleCell::note_given_now`,
taken by the copy's rule step); n3, `copy_fits`' rustdoc: on the arm it commits, asked at a
collection's start inside the pause alone; n6, the CHANGELOG line and A.9's amendment: the
refused copy commit compacts under `auto` with a ceiling alone, and what stays an abort is every
copy B.2's test does not choose. n4 (the tables' commit can pass the counted share by about one
region's share and three pages, more after a refused touch ahead, until the next give-back) and
n5 (a refused commit of the tables almost always means the commit limit, where the fallback copy
needs far more and reports out of memory; any change is the administrator's design) stand as
documented. On the administrator's Windows machine at 3a833fc9, on 2026-11-20 from 03:18, in
worktrees of their own: `cargo fmt --check` and clippy `-D warnings` for x86-64 and
`aarch64-pc-windows-msvc`, default and all features, clean; `arm_tests` 6 passed, the new test
among them; `cargo test -p mt-heap` 202 passed. The release machine's macOS clippy and
`scripts/check.sh` wait for WS-Z3r's holds.

**Findings, not WS-RC3's.**

- Under the measuring feature `zeroed-semispaces` on Windows three of `mt-heap`'s tests fail, the
  same on main bbb12601: `auto_tests::a_recurring_large_temporary_switches_and_returns_each_time`
  ("nothing given back at the switch"),
  `auto_tests::near_the_copying_bound_the_switch_and_the_return_do_not_oscillate` ("no give-back
  at the edge") and `tests::a_quiet_heap_shrinks_and_gives_its_pages_back` ("pages given back").
  That build's semispaces are zeroed allocations, which give nothing back (D.8); the tests assert
  a give-back's words.
- Under the same feature `lookup`'s
  `the_corpus_next_to_the_executable_builds_the_default_image_into_the_working_directory` fails,
  the same on main bbb12601: the default ceiling's two zeroed semispaces, about 128 GiB, are
  refused there, and the heap's lowering notice (ADR-032 E.9) breaks the test's empty standard
  error. The default build reserves, and passes.
- Under the same feature sixteen of `serve`'s tests and `test_cmd`'s
  `filtered_suite_passes_and_writes_valid_results` fail at their start ("the system refused to
  reserve 4294967296 bytes for the heap's two semispaces"): that build commits every process's
  semispaces at once, and the test processes running side by side reach the system's commit
  limit. One at a time (`cargo test -p manytalk --features manytalk/zeroed-semispaces --test
  serve --test test_cmd -- --test-threads=1`, the review's n7) they pass, at 3a833fc9 and at main
  bbb12601 alike: `serve` 20 passed, `test_cmd` 5 passed.
- The repository's `rust-toolchain.toml` selects `stable`, which there holds no
  `aarch64-pc-windows-msvc` standard library; the toolchain `1.99.1`, the same rustc, does, so
  clippy for that target ran as `cargo +1.99.1 clippy`.

## Implementation notes of slice WS-P10.2 (ADR-034 E.3, E.4; D118's m6; 2026-11-19 and 20)

On branch `ws-p10.2`: Part A from main d86c47f5, Part B rebased on main bbb12601 (the
administrator, 2026-11-17 23:57: "Please go on."; 2026-11-19 22:38: "The Mac, the Windows and the
Linux machine are yours."). These notes are Part B's: E.3's readings on the administrator's Linux
machine; the Windows machine's (Part C) are their own. Every number is in `benches/RESULTS.md`,
"Sliding compaction on x86-64 (ADR-034 E.3, E.4; WS-P10.2)", with the method, the holds and every
binary's SHA-256. This slice reads; it proposes no floor, cap or tolerance (D95, D100).

**What was built** (measuring code; nothing shipped changes):

- `gc_costs`'s `compact` row takes `--compact-threads`: thread counts with a placement, and the
  count-up's choice.
- `--compact-copy on` sets the copy beside each cell: a process of its own under `never`, the same
  doit, binary, threads and placement.
- `--footprint on` reads GNU time's maximum resident set on Linux, and a wrapper's on Windows
  (`--footprint-wrapper`). The `switch` row's runs are read too.
- A new row, `m6`, reads D118's m6.

**What was read** on the Linux machine: C, main bbb12601 (after WS-RC2d and WS-K24), against
0.4.0, from 2026-11-19 22:55 to 2026-11-20 02:21.

- Seven holds: `compact` (h1, h2); E.1 (d)'s tight grid at the reference executor and at the
  default 127 workers (h3 to h6); m6 (h6); and h7, the base `run --eval nil` with the `switch` row
  at 1G and 768M.
- 173.7 minutes under the lock (projected 247), none voided, every reading 0.0 to 0.1 %.
- Untimed after them: E.4's oracles at 63 and 127 threads, and the suite under `--heap-limit 48M`.

**E.3's answer (the Linux machine): the slide meets the copy's bandwidth where the copy is bound by
it.**

- At 1 GiB the compaction's pause per live MiB falls as threads are added. Against the copy's from
  the same binary in the same hold, it is 1.98 to 2.65 times at one thread, 1.32 to 1.60 at 15,
  1.16 to 1.43 at 32, 1.07 to 1.35 at 63 and 0.97 to 1.34 at 127.
- Both stop gaining past 32 threads. The copy's best, 0.030 ms per live MiB, counted three times
  as ADR-032 D.2 counts, is about the machine's copy stream (ADR-025 S3).
- Below 1 GiB the copy slows past 32 threads more than the slide: from 63 threads the compaction is
  the faster (0.56 to 0.95 times the copy at 100 MiB).
- The two named placements read within 5 % of each other at 1 GiB. The count-up chose 16 threads
  in every 1 GiB and 100 MiB cell.

**E.4 at 63 and 127 threads.**

- The layout oracle (`compact_tests` against `slide_oracle`, word for word) and the copy's oracle
  pass at both counts (`MT_COPY_COUNTS=63,127`, 226 passed): E.4's "at 63 and 127 on the
  administrator's machines" is answered for Linux.
- The heap verifier and the slide oracle under `always` pass at both counts and both executors.
- GC stress passes in the release gate's form and in check.sh's: no store bypassed the site.
- The aligned comparison of the fixpoint is equal over 2 973 collections.
- **The aligned comparison of the suite differs as on main; WS-K26 investigates.** It differs at
  collection 850 of 959 at 63 and 127 threads alike, as at 2 and 4.
- The suite under `--heap-limit 48M` passed 10 of 10 (five runs at 15 workers, five at 127).

**E.5 (iii).** Every cell of the tight grid is stated at both executors:

- The build runs all 44 cells down to 1.25 times the peak live words, and `never` all 11 at three
  times.
- The base runs at three times alone; below that it is refused in 20 cells and out of memory in 13.
- The outcome is the release machine's new `auto`'s in every cell. The collections are within five
  of its in 35 and 36 of 44 cells: S, T1 and T2 collect more often here under the release
  machine's ceilings.
- This machine's own peak live words lie 0.0 to 4.4 % above the release machine's (ruling 2:
  none more than 5 % apart).

**m6, stated** (D118). The open attempts make the new `auto` compact where the copy would have
fitted:

- at 256M, seven of seven collections, against the committed control's one;
- at 1G, three of seven, against none.

Its longest pause is 9.9 to 15.8 ms against the control's 7.8 to 14.9, and its peak resident set 42
to 78 MiB against `never`'s 109 to 194. Every run exits 0. The readings call for no refinement.

**The `switch` row and B.2's open margin.** The refinement was to be taken should WS-P10.2's
`switch` row show the churn. On this machine it does not:

- every run at 1G and 768M, at both executors, switches once and returns once;
- one pause a run gives pages back while switched (D113's, at the live set's drop), and in one run
  also the copy right after the switch;
- there is no cycle of switches and returns, and no give-back in each pause.

**Departures** (each accepted by the integrator on the plan, 2026-11-19, or on its word since):

- *Memory is the process's peak* (GNU time's maximum resident set), not the heap's touched pages:
  `gc-log` records no touched-page marks (WS-P10.1's D3).
- *The tight grid's ceilings are the release machine's peaks*, so that the cells compare; this
  machine's own are stated beside (ruling 2).
- *The `up` cells mix thread counts where the count-up's choice varies*: here it was 16 in every 1
  GiB and 100 MiB cell, 8 or 16 at 10 MiB; stated with the threads that worked.
- *One layout* (L0): no difference to the base is read as a finding (D75).
- *h7 is an addition*. The tight cells run under `--timed off`, so the base `run --eval nil`, rung
  11's share's denominator, was timed in a hold of its own; the `switch` row was read in the same
  hold on the integrator's word of 2026-11-19 23:2x.
- *Windows' commit ahead* has no time of its own in `gc-log`: that departure is Part C's.

**Findings** (reported, not looked into, D75):

- *Giving pages back takes several times the release machine's time here.* The switch's give-back
  of the idle semispace, 33 to 58 M words, takes 9.4 to 17.8 ms; WS-P10.1 read 1.5 to 2.9 ms for 50
  to 67 M words on the release machine. The drop's give-back takes 11.4 to 34.3 ms.
- *A heap that slides nearly whole forms one long chain of waits.* In the `switch` row, the
  compactions of a large live set (42 to 73 M words) whose words nearly all move have a longest
  chain of 6 474 to 35 402 regions. They slide in up to 210 to 282 ms on 16 threads: 0.41 to 0.56 ms
  per live MiB, near the one-thread rate. The `compact` row's chains are 439 regions at most, at
  0.05 to 0.09 ms per live MiB on 16 threads.

## Implementation notes of slice WS-P10.2, Part C (ADR-034 E.3, E.4, C.5; 2026-11-19 and 20)

The administrator's Windows machine, on branch `ws-p10.2w`: WS-RC3's 5a1e52a5 with this slice's
measuring commit on it (a755e1f1, its `gc_costs.rs` e25e3d53's). The administrator, 2026-11-19
22:38: "The Mac, the Windows and the Linux machine are yours."; 22:42: "Windows will not be quite
from 8am on." These notes are Part C's, beside Part B's (the Linux machine). Every number is in
`benches/RESULTS.md`, this slice's section, "The administrator's Windows machine". The slice reads;
it proposes no floor, cap or tolerance (D95, D100).

**What was read.** C, WS-RC3's 5a1e52a5, against the base 0.4.0, each built on the machine from a
`git archive` at L0, from 2026-11-19 23:57 to 2026-11-20 03:16:

- Seven holds: `compact` at 1, 4, 8, 15, 32, 63 and 127 threads and the count-up's choice with
  the copy beside each cell (h1, h2); E.1 (d)'s tight grid at the reference executor and the
  default 63 workers (h3 to h6); m6 (h6); and h7, Windows' arm: the side tables' commit ahead and
  decommit, `--zeroed-semispaces` at its 2 GiB ceiling, the `switch` row at 1G and 768M and the
  base `run --eval nil`.
- 166 minutes under the work directory's lock (projected 249.5), none voided, D55's 1 % at each
  start (`OocOn=false` before each); four of the benches' 505 bracketed processes kept marked
  (readings of 1.0 to 6.7 %).
- Untimed after them: E.4's oracles at 63 and 127 threads, and the suite under `--heap-limit 48M`.
- The chain ran under a deadline of 07:45 that no hold or run could pass; nothing was dropped.

**E.3's answer (the Windows machine): the slide does not meet the copy's bandwidth.**

- At 1 GiB the compaction takes 2.2 to 2.9 times the copy's pause per live MiB at one thread and
  1.6 to 3.0 times from 32 threads up: 2.6 to 3.0 with the garbage at the top, where the slide
  rewrites every slot and grows past 32 threads, 1.6 to 2.1 scattered.
- The compaction's best, 0.028 ms per live MiB at 63 threads, is about the Linux machine's; the
  copy's, 0.014, is about twice as fast as there, 0.63 of this machine's copy stream counted three
  times (ADR-025 S3: 3.37 times the Linux machine's).
- Below 1 GiB both slow past 32 threads; at 100 MiB the compaction takes 0.84 to 1.37 times the
  copy at 63 and 127. The two named placements read within 0.94 to 1.07 of each other from 100
  MiB. The count-up chose 8, 16 or 63 threads, start by start.

**Windows' arm** (A.9, C.4, C.5), as WS-RC3 built it:

- *The side tables' commit ahead* takes the carved share alone: 37 020 words over the kernel
  image's live set, the peak commit 168.5 to 179.8 MiB at the default ceiling in every case, as
  WS-RC3 read it beside main bbb12601. Its time falls in the mark.
- *Their decommit* falls in a requested compaction's pause: 38 925 words in 29 to 39 µs, and
  under `auto` the second's 37 035 in 23 to 35 µs; under `always` the later collection keeps them.
- *The switch's decommit of the idle semispace*, 44.7 to 58.8 M words, takes 16.5 to 30.6 ms of
  the switch's 21 to 42 ms pause, the drop's give-back 26.0 to 34.5 ms: about 1.5 times the Linux
  machine's time a word, several times the release machine's (Part B's finding).
- *`--zeroed-semispaces` at its 2 GiB ceiling* commits 4 373 MiB from the start; its tables are
  allocations, freed when given back.

**E.4 at 63 and 127 threads** (untimed).

- The layout oracle and the copy's oracle pass at both counts (`MT_COPY_COUNTS=63,127`, the arm's
  five tests among them: 237 passed): E.4's "at 63 and 127 on the administrator's machines" is
  answered for Windows.
- The heap verifier and the slide oracle under `always` pass at both counts and both executors;
  GC stress passes in the release gate's form and in check.sh's (1 742 passed in each of sixteen
  runs).
- The aligned comparison of the fixpoint is equal over 2 973 collections.
- **The aligned comparison of the suite differs exactly as on the Linux machine** (WS-K26's):
  at collection 850 of 959, 1 700 437 live words against the oracle's 1 700 386, at 63 and 127
  alike. With the arm here and main bbb12601 there, the same numbers say that the arm does not
  cause it.
- The suite under `--heap-limit 48M` passed 10 of 10 (five runs at 15 workers, five at 63).

**E.5 (iii).** Every cell of the tight grid is stated at both executors: the build runs all 44
down to 1.25 times the peak live words, `never` all 11 at three times; the base runs at three
times alone, refused in 20 cells below it and out of memory in 13. This machine's peak live words
lie 0.0 to 4.4 % above the release machine's (ruling 2: none more than 5 % apart).

**m6, stated** (D118; 15 and 63 workers). As on the Linux machine, the open attempts make the new
`auto` compact where the copy would have fitted: at 256M seven of seven collections, all within
C/2, against the committed control's one; at 1G three of seven against none. Its longest pause is
9.2 to 15.5 ms against the control's 6.5 to 17.9, and below `never`'s; every run exits 0; the
touched memory (the peak working set, 66 to 109 MiB) lies below `never`'s (130 to 212). The
readings call for no refinement.

**The `switch` row and B.2's open margin.** As on the Linux machine no churn shows: every run at
1G and 768M, at both executors, switches once and returns once; one pause a run gives pages back
while switched (the drop's), and in one run also the copy right after the switch.

**Departures** (each accepted by the integrator, on the plan or on its word since):

- *C before WS-RC3's independent review* (the integrator's word): if the review changes the arm's
  code, the rows it touches are read again (h7, and the `compact` and tight rows where the copy's
  commit ahead counts). The two Cs differ outside `cfg(windows)` code in form only: WS-RC3's
  shared lines in `compact.rs`, `gc.rs` and `background.rs`, whose answers off the arm are those
  of before; the images are byte for byte the same.
- *63 workers* (ruling 6): no 127-worker cells; the copy threads at 63 and 127 stay.
- *Memory is the process's peak commit and peak working set* (`K32GetProcessMemoryInfo`), not the
  heap's touched pages, which `gc-log` does not record (WS-P10.1's D3).
- *The side tables' commit ahead has no time of its own*: it falls in the mark; its size shows in
  `sideTableWords` and the peak commit.
- *The `up` cells mix thread counts*: the count-up chose 8, 16 or 63 threads, start by start.
- *One layout* (L0): no difference to the base is read as a finding (D75).
- *base11 is an addition* (the integrator's word, 2026-11-19 23:5x, as on the Linux machine): the
  base `run --eval nil`, rung 11's share's denominator, timed in h7.

**Findings** (reported, not looked into, D75):

- *The copy is about twice as fast here as on the Linux machine*, the compaction about as fast, so
  the slide does not meet the copy's bandwidth on this machine while it does on that one.
- *Giving pages back takes several times the release machine's time on both x86-64 machines*,
  here a little longer than on Linux: the switch's decommit is its pause's larger part.
- *A heap that slides nearly whole forms one long chain of waits*, as on the Linux machine: in the
  `switch` row the longest chains reach 32 197 to 35 402 regions, the slides 159 to 227 ms on 8
  threads, 0.33 to 0.46 ms per live MiB, near the one-thread rate.
- *Under `never` at 1G with attempts open (m6) the peak commit is 2 101 to 2 120 MiB*, twice the
  ceiling, against the committed control's 651 to 655; its working set is 162 to 212 MiB. A
  commit, not a touch, stated as read.

## Implementation notes of slice WS-RC4 (ADR-034 C.3, C.6; D124, D125; 2026-11-20)

On branch `ws-rc4` from main c6d68b45 (the administrator's decisions D124, 2026-11-20 07:3x, and
D125, 07:5x, on the design the slice sent first). What C.6 says, built on Windows' reservation
arm, `cfg(all(windows, not(feature = "zeroed-semispaces")))`, but the arithmetic.

**What was built.**

- *The charge, read cheaply*: `Space::committed_words` (the reservation's committed prefix, one
  acquire load; a plain allocation's length) and `SideTables::committed_words` (three loads),
  `SharedHeap::side_committed_words` taking the tables' lock, never under the rule's — a copy reads
  it before its commit ahead and before its rule step, a compaction from the tables it holds
  (`Readings::side_committed`).
- *`mt_heap::charge`*, compiled and tested on every platform: `cuts`, the rule step's ladder (C.6's
  three rungs, the excess alone, at whole pages, at most one cut a semispace), and `copy_cuts`, the
  commit ahead's check and cap.
- *At a copy's commit ahead*: `SharedHeap::fit_copy_commit`, asked by `copy_commit_granted` (B.2's
  test under `auto`) and by `collect_world` before every copy, the chunks not yet taken; the cap
  kept in `RuleCell::copy_cap`, which `copy_parallel` and the oracle's `copy_serial` read
  (`copy_bound(…).min(cap)`); an image's load has none. `Space::carve_for_copy` carves a copy's
  chunk on both arms: on the reservation's arm a commit the system refuses there is the process's
  out-of-memory report (`handle_alloc_error` with the words asked), where the copy's `.expect`
  stood; a carve past the reservation stays the panic.
- *At the rule step*: `fit_charge`, the last of `rule_after`'s pages, `cut_charge` giving back by
  the committed prefix (`give_back_now`'s argument, not gated on the touched mark), the idle
  semispace's planned touch clipped in the pending task where rung 3 cut below it.
- *The carve's step within its limit*: `Reservation::carve` (and the measuring build `placement`'s
  copy of it) commits `step` beyond the carve's end only up to the carve's limit.
- *Counts*: `GcStats::charge_give_backs`, `charge_given_back_words`, `last_charge_words`,
  `peak_charge_words` (0 off the arm); `gc-log`'s `charge_peak_words=` and `charge_words=` on the
  arm.
- *`--zeroed-semispaces` halved* (D125): `RuntimeOptions::heap_config` sets `max_words` to half the
  ceiling under the switch; `HeapConfig::compacting_bound_words` caps C′ by the reservation
  already, so the threshold's bound is C/2 under every setting. The help, the usage error's text,
  `docs/use/cli.md`, `docs/learn/getting-started.md` and `docs/understand/architecture.md` say what it holds now.

**Departures, each named.**

- *The side tables under the switch* lie beside the ceiling's commit once a compaction has made
  them: about 1.1 % of the ceiling (22.5 MiB at 2 GiB), an allocation over the halved semispace's
  share. D125 read "each semispace C/2"; holding the tables within the ceiling too would need
  semispaces of about 0.4946 of it. Asked, the administrator chose "Keep half, document it
  (Recommended)" (D126): stated in C.4's and C.6's amendments and in `docs/use/cli.md`.
- *The side tables are no rung* of the ladder: C.1's C′ budgets them, so their share of any top
  within C′ lies within the ceiling; RC3's n4 surplus (a region's share and three pages) stays the
  bound's slack.
- *`GcStats`' four counts and `Placed`'s two fields exist on every platform*, 0 off the arm: the
  statistics read them in one text; no call or load is added off the arm.

**Tests.** On every platform, `charge`'s six: below the ceiling no cut; the excess alone from the
top down; the cheapest pages first, rung by rung; the heap's own need never cut; cuts at whole
pages; the copy's commit ahead within the room. On the arm (`arm_tests.rs`), four new and one
changed: `m6s_open_labels_keep_the_charge_within_the_ceiling` (m6's shape scaled to a 256 MiB
ceiling, 256 labels whose copy chunks are half of it, six requested collections under `never`,
`auto` and `always`: the charge within the ceiling after every one, the peak within C + the live
words + a copy chunk + a step, under `never` the give-backs fired and the peak past C),
`below_the_ceiling_the_heap_makes_no_give_back_call`, `a_copys_commit_ahead_stays_within_the_room`,
`a_refused_commit_past_the_room_ends_the_process_inside_the_copy` (D125's case: the to-space
refuses commits halfway between the room and what the copy carves, read from a run without the
limit, the heap deterministic; a child process ends with the out-of-memory report), and
`under_zeroed_semispaces_the_side_tables_are_allocations_and_the_threshold_stays_within_half`
(RC3's test, now at D125's halved semispaces). `mt-platform`'s
`a_carves_commit_step_stops_at_its_limit`. `manytalk`'s switch test reads half the ceiling a
semispace and C/2 as the bound under each setting.

**The checks.** On the release machine: clippy `-D warnings` for macOS, for `x86_64-pc-windows-msvc`
(default and all features) and for `aarch64-pc-windows-msvc`, `mt-heap`, `mt-platform` and
`manytalk`, all targets, clean; `cargo test -p mt-heap -p mt-platform`, 196 and 35 passed;
`scripts/check.sh` at e4923512 under the measuring lock, from 08:25 to 08:40: all gates passed.

**On the administrator's Windows machine** (x86-64, 64 cores, rustc 1.99.1), 2026-11-20 from
09:13 to 09:35, the administrator's use beside it: builds, tests and counted readings, never a
timing. The tip 8b89a8ae against the base main 630bab6c, each built there from its own worktree.

- *Tests*: `cargo fmt --check` clean; at 8b89a8ae two of the new tests failed as written and were
  corrected (4ce639c3): the refusal past the room, whose copy carved past the room by 42 words
  where the test put its limit halfway, and `mt-platform`'s carve step, whose second limit lay past
  a whole step; at 4ce639c3 `mt-platform` 46 passed, `arm_tests` 10 passed, `mt-heap` passed,
  `manytalk`'s binary tests passed. `mt-heap` under the measuring feature `zeroed-semispaces`: 195
  passed, 3 failed, WS-RC3's known three.
- *m6* (D118's row, three runs a cell, the process's peak commit from `K32GetProcessMemoryInfo`,
  MiB; the base's `never` cells read the same day, Part C's beside): under `never` with attempts
  open at 1G 1 118 to 1 121 at 15 workers and 1 136 to 1 139 at 63, against the base's 2 100 to
  2 102 (Part C 2 100 to 2 120) — the design's prediction about 1.2 GB —; at 256M 400 to 424
  against 624 to 648; at 64M 212 to 235 against 244 to 267. The heap's charge in `gc-log`: at its
  peak 1 040 MiB at 1G (1.016 C), 288 at 256M (1.125 C), 96 at 64M (1.5 C), each after its rule
  step within the ceiling (1 024, 252 to 253, 64), the give-backs made in 18 to 33 pauses of the
  run's records; the committed control under `never` lowered too where the base passed the ceiling
  (256M: 387 to 408 against 611 to 635), and at 1G unchanged (640 to 655). Under `auto` every cell
  read as Part C's within a few MiB (1G with attempts open 816 to 877 against 790 to 838), but the
  committed control at 256M, 190 to 201 against 178 to 189: data.
- *The controls*: `run --eval '3 + 4'` 170.2 to 170.4 MiB of peak commit against the base's
  170.1 to 180.3; under `--zeroed-semispaces` 2 207.5 to 2 209.0 against 4 260.9 to 4 261.0 (the
  prediction about 2.2 GB); with `--heap-limit 1G` beside it 1 182.7 to 1 182.8 against 4 261.0 to
  4 270.5. The working set 92 to 97 MiB in each.
- *The suite under `--heap-limit 48M`*: four runs at 15 and 63 workers, each exit 0 at 128.8 to
  131.1 MiB of peak commit; in the `gc-log` build 189 collections, the heap's charge at most 48.0
  MiB at a pause's peak and 28.7 after its rule step, never past the ceiling.

The timed readings — a give-back's time in m6's pauses, a never-touched decommit against a touched
one — wait for a quiet window.

**The review's fixes** (WS-RC4's independent review of 4ce639c3: no major finding; merge after
fixes): m1, the charge read at the top of the rule step as well, so that the pause's peak counts
a copy's from-space before the switch's or the return's give-backs; m2, the to-space's commit read
right after the commit ahead (`space::committed_ahead_here`) and the refusal's report sized as a
carve's, so that a copy without the cap fails both tests; m3, rung 2's line pinned by a case of its
own; m4, under the halved switch a ceiling below twice the image is refused naming twice the image
(`image::below`, its `docs/use/cli.md` line; the test's halved shape on every platform); m5, C.6 states
the two excesses that remain; m6, a test with the work between rounds on and allocation-led
collections (`with_the_work_between_rounds_the_charge_stays_within_the_ceiling`); n2, the refusal's
check of the top, which could race with other copying threads' carves, dropped; n5 to n7, wording.
n3 stands as stated: a decommit the system refuses leaves the prefix lowered and its pages
committed, so the charge reads low until a later commit, as before the slice
(`Reservation::decommit_from`).

**The review's rerun on the administrator's Windows machine** (2026-11-20 from 11:37, after the
administrator's restart; at 3403759e, tests and counted readings): `cargo fmt --check` clean;
`mt-platform` 46 passed; `arm_tests` 11 passed in each of three runs, the work between rounds'
test among them; `mt-heap` 213 passed. m1's cross-check: in m6's `auto` cells the heap's charge at
its peak now counts a copy's from-space — at 1G with attempts open 818 MiB at 15 workers where
the run before the fix read 795 —, and lies 51 to 81 MiB below the process's highest peak commit
of the cell's runs in every cell, the process's own commit outside the heap. m4: `--zeroed-semispaces --heap-limit 24M
--gc-compact auto run` at the tip is a usage error, exit 2, naming 27 134 752 bytes, twice the
kernel image, as the need; at the base it loads and answers 7. The work directory was removed
afterwards; nothing of the slice is left on the machine.

**Findings** (stated, not looked into, D75).

- *The deeper lever is the copy's chunk for every open label* (ADR-032 A.4; the integrator's word:
  not this slice's). In m6 every one of a thousand labels gets a 512 KiB copy chunk at a 1 GiB
  ceiling: about 500 MiB carved for 28 MiB live, each copy's to-space carved to half the ceiling.
  That carve is what commits, what B.2 counts as the copy's worst case — why `auto` compacts in m6
  where the copy would fit (D118's m6) —, and what C.6 can give back only once a copy has carved
  it. A smaller first copy chunk for a label, doubling as a mutator's does, would shrink all three.

## Implementation notes of slice WS-RCH (ADR-034 F.3, E.4; 2026-11-20)

The release that carries sliding compaction, ManyTalk 0.5.0, a minor version (F.3). The
administrator, 2026-11-20, asked what goes into 0.5.0, chose "Cut from main now (Recommended)": the
compaction, Windows' commit cap (D124 to D126) and WS-N5's measuring-only groups (D123), with
WS-MC1a's endpoint in the image and not yet reachable; WS-MC1b and WS-MC2 merge after the cut, and
the MCP work ships in a release of its own (D119). Asked when the gates run: "Both gates now."

**The cut** (branch `ws-rch` from main d2408b20, merged as d8f129a0, the release candidate):

- *The version 0.5.0* wherever 0.4.0's cut set it: the workspace version and the lock file's 18
  members; `StagedConformance`'s record and its tests, the statement of ManyTalk 0.5
  (`docs/maintain/conformance.md`, `tools/spec_matrix.py`'s heading, the README's and getting-started's
  anchors); the tests that pin the version line and the archive names; the release gate's step 8 and
  its test; `docs/use/cli.md`'s help line. The image format, the bytecode and the runtime layout stay
  0.4.0's (1, 2 and 10; the Consequences above).
- *`CHANGELOG.md`'s `[0.5.0]`*, in `[0.4.0]`'s structure under an empty `[Unreleased]`, its date the
  placeholder `2026-11-XX` until the tag. The fixes of code 0.4.0 never shipped (WS-RC2c's side
  tables, WS-K26's comparison) are left out; 0.4.0's known limits are re-read against the code, two
  dropped as fixed (one attempt's large graph, WS-R1P.10; the broad Level 0 test, WS-K19) and
  Windows' processor groups moved to Changed (D123); the compaction's five are added (its pauses
  where it runs, the slide's wait chain on a near-whole slide, Windows' slow decommit, a copy chunk
  per open attempt label, zoning designed with its prototypes read and not built) beside the commit
  charge's remaining excesses (C.6).
- *The documents*: README (the paragraph under the table, What is different, the quickstart's
  sentence, the archives), SECURITY (0.5.x alone, D45), CONTRIBUTING (the seventh release), the
  roadmap (0.5.0 current, row 2 released), getting-started, architecture and the engine plan.
- *Checks*: `scripts/check.sh` under the measuring lock at the cut, all gates passed (the suite
  1 904 tests, 1 774 passed and 130 skipped under both executors; `Conformance-LevelZero`'s 82, 48
  passed under `--level0` and all 82 under `--level0=broad`); step 8 alone; `tools/docs_check.py`,
  `tools/spec_matrix.py --check`.

**The release gate on d8f129a0** (`scripts/release-gate.sh --seeds 1000`, on both machines without
`--with-benches`, since no baseline of 0.5.0 existed yet (the integrator's word of 13:04); rustc
1.99.1 (58cf8f9c3 2026-10-13) on both):

- *The release machine*, 2026-11-20 13:07:58 to 15:00:59 (1 h 53 min), exit 1, the other slices
  asked to leave the machine quiet. Passed: step 0; the stage-6 gate (runs 5 636 s; all 240 rows of
  stages 1 to 5 and all 290 of stages 1 to 6, the soak's 1 033 tests over 1000 parallel seeds on 15
  workers), the stage-7 gate (5 627 s; the differential check of 3 532 test outcomes, 65 traces and
  400 workload runs, none disagreeing; all 292 rows) and the stage-8 gate (5 656 s; 3 540 test
  outcomes, the trace check over 381 690 events; all 300 rows), side by side; step 1d but its two
  suite comparisons — the heap's tests, the suite under both executors at 1, 4, 8 and 15 copy
  threads, GC stress under both executors copying and compacting, the fixpoint's comparison in both
  forms, C.3's determinism under the heap rule and a fixed heap, copying and compacting, and
  compacting under both Level 0 forms, the oversubscription soak —; the fixpoint (7 579 methods,
  8 450 blocks, 0 differences); the statement in six legs and the matrix; the quickstart on a fresh
  clone (95 s); `scripts/check.sh` (855 s); the version; the archive. Failed: step 1d's
  `gc-aligned-suite` and `gc-aligned-suite-compact`, step 4 and step 5 (below).
- *The administrator's Windows machine*, from the clone kept there since WS-P10.2, the candidate
  fetched from an incremental bundle sent by scp (never the share's mount), the gate started
  detached through WMI, 13:07:57 to 15:36:02 (2 h 28 min), exit 1, at 63 workers and 47 test
  threads. The administrator used the machine during the gate: its times are data, not measurements.
  Passed: step 0; the stage-6 gate (7 829 s; all 290 rows, the soak's 1 033 tests over 1000 seeds on
  63 workers); the stage-8 gate's runs (8 118 s; the trace check over 381 690 events); step 1d but
  the same two comparisons, at 1, 4, 8, 63 and 127 copy threads; steps 2, 3, 6, 8 and 9. Failed: the
  same two 1d parts and steps 4 and 5, and steps 1b (with 1b's and 1c's judging) and 7 (below).

**The failures, each with its cause.**

1. *Step 5, "re-measure"* (both machines): `tools/baseline_check.py`'s commit is 0.4.0's baseline,
   2db0c934, and the code has changed since. Slice WS-P11 measured 0.5.0's §34.4 baseline on the
   candidate (its notes below). On the final candidate, 7188cf6e, step 5 ran alone with
   `--with-benches` on the release machine, 2026-11-20 23:23 to 23:40, under the measuring lock and
   with the other slices asked to leave the machine quiet (2.7 % at the start; the bench's run 4.6 %
   before and 3.1 % after it, not marked): it passed, the baseline measured on that tree, the
   recorded checks 9.90×, 8.87× and 6.12× and the benches' rerun 10.50×, 8.97× and 5.78×, against
   8×, 7× and 5×.
2. *Step 4, `--inspect`* (both, 14 of 15 legs passed): the leg's verdict asked for six main-menu
   tabs ending in the inspector (WS-E8.3's check), and WS-E10.2 added the System view, a seventh;
   every sub-check of the leg passed. The check is fixed by slice WS-K27 (4fe96592).
3. *Step 1d, the aligned comparison of the suite in both forms* (both): the oracle, run twice,
   parted from itself at collection 990 or 991 of about 1 170 (in the release machine's copy form
   its two runs agreed again from collection 1 105; in Windows' copy form they happened to agree,
   and every count, one thread included, parted from it there instead): one test's allocation
   depended on time. `Mcp-Server.McpEndpointTest` (WS-MC1a, merged after WS-K26's exclusions) serves
   its endpoint slice by slice, sleeping a millisecond between slices and waiting on the monotonic
   clock, as `ToolSessionTest` and `HttpServerTest`, excluded, do; WS-K27 (6f5865fb) excludes it
   too, seven exclusions in all. Every other part of step 1d passed.
4. *Windows' step 1b*:
   `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication`
   (`Conformance-Transfer`; F-34.3-011) failed seed 701 of the stage-7 soak (`--parallel --level0`,
   63 workers; 1 033 tests, 950 passed, 1 failed, 82 skipped), its 1000 seeds passing in the stage-6
   and stage-8 soaks there and in all three on the release machine; with it the stage-7
   differential's one disagreement and the stage-7 and stage-8 judges (291 of 292 and 299 of 300
   rows). Slice WS-K28 found the cause in the scheduler's scripted checkpoints, which only tests
   install: a leftover wake lets a process pass a hold that a test's `ScheduleScript` set, under
   `--level0` only and in scripted tests only, about once in 30 000 to 90 000 seed runs, and 0.4.0
   has it too. The administrator chose to ship 0.5.0 as gated, the bypass a known limit and its fix
   merged after the tag (D128). On int-050's tip 32701f45 (WS-K27's three commits, the runtime and
   corpus d8f129a0's) the stage-7 runs and their judge, and the stage-8 judge over the gate's own
   stage-8 runs, passed on that machine, 17:10 to 18:49: the soak's 1 033 tests, 951 passed, 0
   failed and 82 skipped over 1000 seeds on 63 workers, the differential of 3 532 test outcomes, 65
   traces and 400 workload runs none disagreeing, all 292 and all 300 rows.
5. *Windows' step 7*: three tests of `tools/tests/test_serve_soak.py` (WS-Z1) failed with
   `WinError 193`: their stub server is a `#!` script, which `tools/serve_soak.py` started directly
   and Windows cannot execute; every other part of `scripts/check.sh` passed (402 s). WS-K27
   (19ee0842) starts the server through `proctree.args`, and on 32701f45 `scripts/check.sh` passed
   whole on that machine, 16:55 to 17:10, the tools' 549 tests among it.

**The reruns on int-050** (9542dde6: d8f129a0 with WS-K27's first two commits, its runtime and
corpus d8f129a0's byte for byte), counts and not timings, so neither the measuring lock nor a quiet
window: step 4 passed all 15 legs on both machines; step 1d's `gc-aligned-suite` and
`gc-aligned-suite-compact` with the seven exclusions passed on both, the oracle repeating all 983
collections and every count (1, 4, 8 and 15; 1, 4, 8, 63 and 127) equal to it over all 983, every
one compacted in the second form. The cause of failure 3 is confirmed. With the reruns on 32701f45
(items 4 and 5), from which the final candidate 7188cf6e differs in documents alone, and step 5 on
7188cf6e (item 1), every step of both gates passes on the final candidate's code, the one seed of
item 4 excepted as D128's known limit; the administrator's Windows machine has no rerun of step 5,
whose checks bind the release machine alone (D39).

**The archives** (local; published only on the administrator's acceptance):
`manytalk-0.5.0-macos-arm64.tar.gz`, 10 889 989 bytes, SHA-256
`f2cc95f602676551e5bce0630a9cfe26f6adc659d49bffd2904a99f023066883`, and
`manytalk-0.5.0-windows-x86_64.zip`, 11 322 549 bytes, SHA-256
`2cf06ee2ba49662b9a1633fb04a3041667f95d0c1153c10f62907a195d51cb13`, both built by the gates' step 9
from d8f129a0, each smoke test passed. No log of either gate held a session token.

## Implementation notes of slice WS-P11 (ADR-034 F.3; the §34.4 baseline of 0.5.0; 2026-11-20)

The §34.4 baseline of 0.5.0, measured on its release candidate, main d8f129a0 (the administrator,
2026-11-20: "Cut from main now" and "Both gates now."), as WS-P9.3 measured 0.4.0's: every category
of ADR-021 E.1 at L0, the bytes that ship, and L1, `-C metadata=placement-1`, the three D38 checks
among them (D46), 0.4.0's numbers beside every row, and Part 2, the flag's idle rows the release
states. The sections are `benches/RESULTS.md`'s "ManyTalk 0.5: the §34.4 baseline (release candidate
d8f129a0)", the one `tools/baseline_check.py` reads from now on, and "ManyTalk 0.5: restricted's and
broad's idle rows on the release candidate (d8f129a0)". Measuring and documents only; no code
changed.

**The builds** (2026-11-20, 15:03 to 15:06, each a `git archive` of d8f129a0 in a tree of its own,
without the lock): L0 `e72bc801…` (5 572 624 bytes, code sections `7e018b9f…`, `step::<Plain>` at
page offset 9 460); L1 `d4e0c208…`, the seed moving `step::<Plain>` to 13 236 (3 776 bytes; 0.4.0's
moved 4) and `send_at::<Plain>` from 7 552 to 7 680, so L1 is the reseeded build and `fn-32` is not
needed; the fault-injection builds `dd846f09…` and `1b346b3e…`, the measuring build `a72301b9…`;
every tree's image `904923d8…`, 14 164 576 bytes against 0.4.0's 13 111 976 (+8.0 %, the corpus);
e4b4bfb and its image byte for byte 0.4.0's, the toolchain 0.4.0's; the placements for G1, `-C
metadata=placement-2` to `-4`, beside them. Every command of the plan passed a `--quick` smoke
before the first hold.

**The holds** (the plan the integrator approved: WS-P9.3's four holds as five, every command the
driver may repeat projected at 1.75 times its estimate, so that each projects at most 48 minutes;
Part 2 in a hold of its own; the chain keeping the round's quiet-wanted file from its first quiet
start to its end): H1 18:19–18:51 (32.0 min, floor 2.87 %), H2 18:58–19:36 (37.4, 3.61 %), H3
19:44–20:07 (23.7, 3.86 %), H4 20:19–20:41 (22.0, 3.06 %), H5 21:58–22:28 (29.6, 2.71 %), G1
22:37–23:06 (28.5, 3.02 %); 173.1 minutes of the lock, every command exit 0, nothing deferred, so no
remainder hold. H1's quiet start waited 157 minutes (the administrator's session and macOS's
mediaanalysisd, left alone; at the 45-minute mark the administrator chose "Keep waiting"). H5's
first try was voided at 21:22 by macOS's own background work (its XProtect remediators, duetexpertd,
media-indexer, syspolicyd): two settle guards in a row found no quiet reading; its records were set
aside unread and H5 ran again once, as the rules allow; its second try's first floor and G1's were
refused once (9.96 % and 6.95 %), the lock taken again after a new quiet start (21:58, 22:37). Kept
marked after two tries: `tm_costs@L0` (H1) alone.

**The checks** (D39, D46), the recorded `measured` numbers cold at L0: **9.90×, 8.87×, 6.12×**
against 8×, 7× and 5×; at L1, the reshuffle, reported and never checked, 10.09×, 8.92×, 6.01×; warm
11.05×, 9.17×, 6.15× (10.72×, 9.00×, 6.20×). 0.4.0's candidate read 9.66×, 8.84×, 5.27× (9.99×,
8.63×, 4.93×). `tools/baseline_check.py`: green without `--with-benches`; with it, on the release
machine under the lock after the holds (23:13 to 23:17), its rerun of the gate's `family_costs
--runs 3 --only scaling` reads 9.49×, 9.16× and 5.90×, each passing (CPU 1.8 % at the bench's
start). `python3 -I tools/docs_check.py` green.

**Part 2** (Hold G1; RESULTS.md's section of its own): G.5 (ii), `restricted`'s idle cost on the
`Plain` loop, **+2.98 %**, the median of five placements (+2.46 to +4.29 % per placement; L0
+4.29 %, L1 +3.06 %), against 0.4.0's +3.29 % (+3.14 to +3.80 %): the ranges meet; by D82 reported,
not a condition of the release. `idle-broad` on the `Plain` loop, `broad` against `restricted`,
−0.61 to +0.28 % over three sizes and two layouts (0.4.0's −4.00 to +0.13 %), within L.5 (ii)'s 2 %.

**Rows beyond 0.4.0's range** (named in the section's list, never explained away, D75): of the 537
values put beside 0.4.0's, **184 lie beyond their range, 61 of them by 3 % or more** — 38 up, 23
down —, against 94 and 14 that 0.4.0's own two runs on the same binaries put beyond each other's,
read by the same code. The largest groups: the collector's root-set pauses at the base, 8 to 14 %
longer row by row, and the soak's fewer, longer collections (327 against 438 at 1.58 against 1.10 ms
each, its share 2.14 % against 2.03 %), named beside the image's 8 % growth; and the members' rows
inside a transaction, an empty member 0.80 µs against 1.03 at window 16 and D38's row 6.12× against
5.27×, no slice timing them (WS-K23 changed the start under a window of 0 alone). At the default
ceiling `auto`'s test chose no compaction in any of the counted samples WS-P10.1 and WS-RC2d read
(E.5 (ii)). The stack band's rows read 0.969 to 1.025 of 0.4.0's at the same layout, the `Plain`
loop through e4b4bfb 0.928 to 1.007 (0.943 to 1.016 at L1): no layout landed in the band.

**For ADR-025 D.4's question 2** (the evidence WS-Z3r recorded; the rule unchanged): the driver's
reading after a command read 5 % or more after 13 of the 74 tries, before none, where WS-Z3r's
evening read 83 of 93 after; this driver repeats a bench on its own marked sections alone, so those
readings repeated nothing.

**Departures**, each in the section: the five holds and their grouping (the plan, approved); G.5
(ii) over five placements, WS-P9.3's approved departure kept so that 0.4.0's reading compares; the
barrier counts' rows without their test counts, which grow with the corpus. **Findings**: none that
needs code.

## Verification at the release (0.5.0, 2026-11-21; the administrator's decision D129)

The release gate, `scripts/release-gate.sh --seeds 1000`, on release candidate d8f129a0, the steps
it failed rerun on int-050, whose code and corpus are d8f129a0's but for slice WS-K27's fixes of
three stale checks (the notes of slice WS-RCH): on the release machine with `--with-benches`, every
step passed, step 5 alone on 7188cf6e once slice WS-P11 had measured 0.5.0's §34.4 baseline (the
recorded checks 9.90×, 8.87× and 6.12×, the benches' rerun 10.50×, 8.97× and 5.78×). From a git
clone on the administrator's Windows machine (D52) every step passed but one seed of stage 7's
soak, `ConformanceTransferTest>>testRecipientTerminatesWhileProducerInsidePublication` at seed 701,
which slice WS-K28 traced to the scheduler's scripted checkpoints: a leftover wake lets a process
pass a hold that a test's `ScheduleScript` set, under `--level0` only, and 0.4.0 has it too (D128,
a known limit, its fix merged after the tag); step 5's checks bind the release machine alone
(D39). The administrator, 2026-11-20: "Accept, release now (Recommended)" and "ADR-034 as built
(Recommended)": this record is accepted as built, with the departures in the slices' notes and the
amendments made at the merges; ADR-033 and ADR-035 stay Proposed. 0.5.0 is dated 2026-11-21 and
tagged `v0.5.0` with both archives, built by the gate's steps 8 and 9 from the tagged commit on
both machines.

## Notes of slice WS-RC5 (ADR-034 A.4, B.6; the administrator's decision D131; 2026-11-21)

A bounded look of about two hours, from main 88b20485, at 0.5.0's known limit "A heap that slides
nearly whole waits in one long chain". It reads; the fix it recommends is decided separately
(D131). Everything run was untimed, on the administrator's Linux machine, which was not quiet: a
time read there is information, never a verdict. Chains and counts are exact.

**What was built** (the slice's branch only; nothing shipped changes): the measuring build
`gc-log` records beside each compaction's `chain` the chain its own plan would have under two
choices (`compact::what_if`, `compact::cut_chain`, `gc_log::WHAT_IF_NAMES`), from the plan alone:
nothing slides differently. A model of A.4's plan over synthetic layouts was kept outside the
repository. The `switch` row's first sample (both executors, 768M and 1G) and the `compact` row's
sample at 1 GiB (f = 0.9, 0.99 and 0.999 scattered, 0.999 at the top) were run on that build.

**Why the chain forms: confirmed.** A.4's rule makes region s wait for the regions below whose read
range meets W(s), and W(s) starts δ(s) words below first(s), δ(s) the dead words below s. While
δ(s) is less than two regions' words, s waits for s − 1 (and s − 2), the longer of them s − 1; at
δ(s) of k regions it waits for s − k. So the chain is Σ over the regions above the dense prefix of
1 ÷ max(1, ⌊δ(s) ÷ R⌋), R the region's 2 048 words. That sum matched A.4's plan within 4 % in every
layout modelled (a gap of 18 to 82 080 words below 8 192 live regions; scattered garbage at f = 0.9
to 0.99999). A.4's model is the sum for uniformly scattered garbage (4 to 14 % below the plan at f
= 0.9 to 0.999), says nothing where n(1 − f) < 1, and reads the heap's f, while garbage above a run
shifts nothing in it. In the `switch` row's long chains (rerun here: 3 092 to 35 455 regions) the
chain is, within about 1 %, the count of regions from the dense prefix to where the dead words
below pass four regions' words: δ stays under two regions' words for nearly every region of the
run, and under 7 600 words for all of it (the first option's count, below). In the worst (72.7 M
words moved) the 58 M dead words of the young garbage lie above the live set.

**How often.**
- In the `switch` row (`auto` under 768M and 1G) 21 of 159 compactions have a chain past 1 000
  regions on the Linux machine, 20 of 138 on the Windows machine, 17 of 207 in WS-P10.1's runs on
  the release machine; the longest slide of a run is one of them in 12 of 12 runs, 10 of 12 and 8
  of 12.
- The shapes: a few dead words at the semispace's base (the dense prefix reads 0.0 M), where a
  copy's order puts the roots' first referents, a program's own collections among them
  (plausible); a small death low in a held live set, an `OrderedCollection`'s outgrown array
  (plausible); a growing live set whose new words hold thin garbage (the `compact` row's
  compactions while its graph is built under `always`: chains of 3 319 to 5 027; scattered at f =
  0.999: 5 785).
- At the default ceiling (a quarter of physical memory, D92) `auto` compacts only past about a
  quarter of the ceiling live (D116), a sixteenth of physical memory; a near-whole slide at the
  rate read, 0.33 to 0.56 ms per live MiB, takes about 0.34 to 0.57 s per GiB slid (derived).
  Requested compactions and `always` meet it at any size.

**What would break it** (the chains the prototype read on the same heaps; the costs derived):

| Option | The chains read | Words, passes, memory | A.4's invariants, A.8 |
|---|---|---|---|
| A dense prefix that leaves dead words in place (B.6), a budget of 4 regions' words | `switch`: every chain past 1 000 to 2 to 16, the words moved 0 to 20.8 M where 6.3 to 72.7 M moved; `compact` while built: 2 652 to 4 389 | fewer words moved; no pass; the dead words kept, at most the budget (64 KiB) | no write into an unread range holds; the layout keeps gaps, each written as a filler (their slots are stale); the oracle and the threshold over the top to be checked |
| The same at 0.1 % and 1 % of the live words | `compact` while built: 517 to 2 409 and 1 | 1 % kept all the garbage at f = 0.99, 0.1 % at 0.999: nothing reclaimed | as above |
| Shadow slides at a cap k: a region whose chain would pass k slides into a buffer of its own (W at most two regions), its copy back gated by A.4's waits | every chain to k + 1 or k + 2 (a large object's region is never shadowed): 65 to 66 at k = 64, 257 to 258 at 256 | every word still moved; 12 to 1 417 regions shadowed at 64, 3 to 529 at 256, their 0.02 to 2.72 M and 0.01 to 1.07 M words copied twice; buffers as large, or a pool | no write into an unread range holds; the layout word for word (A.8); the model check to add the shadow and its copy back |
| Read ranges buffered at a stride (not prototyped) | as shadows where δ is under two regions | δ(s) words a cut, growing with δ; a slide that reads from two places | a reader of two sources to model |
| A shift rounded to whole regions | (not prototyped) | a shift can only shrink, so it keeps dead words: the prefix's option, spread | as the prefix |
| Destination-driven filling | the same order: a destination waits for its sources to be read | — | — |

Destination-driven parallel compactors meet the same chain; HotSpot's answers (recollection, not
checked) are a dense prefix with dead wood and, later, shadow regions: the first and third rows.

**The recommendation.** A fix slice of shadow slides, medium by judgement (about 300 to 500 lines
with its tests): the cut in the plan (one linear pass), a shadow's slide and its copy back as work
(a large object's pieces rewritten after it), a bounded pool of buffers (a would-be shadow without
one waits as today), the model check and a seeded defect (E.4); then the `switch` and `compact`
rows timed on the x86-64 machines. It bounds every chain whatever the garbage's shape and keeps
A.8. The slide then runs at the parallel rate: about 28 to 50 ms for 72.7 M words at the `compact`
row's 0.05 to 0.09 ms per live MiB (derived), against WS-P10.2's 159 to 282 ms. The prefix with
dead words stays B.6's choice by readings: here a four-region budget would move nothing in the
`switch` row's worst compactions, but it changes A.8's layout and leaves long chains on thin
garbage.

## Implementation notes of slice WS-RC6 (ADR-034 A.3, A.4, E.4; D132; 2026-11-21)

The fix WS-RC5 recommended and the administrator chose, "Build shadow slides (Recommended)"
(D132): from main c5ec27cd, WS-RC5's branch merged first so that its notes and its what-if record
land with it. A.3's, A.4's and E.4's amendments above say what was built; these notes say why, how
it is tested and what was read. Every reading below is untimed, from the administrator's Linux
machine, which was not quiet: chains and counts are exact, and no time is reported.

**What was built** (`crates/mt-heap/src/compact.rs`):

- *The plan* (`plan_slides`, one sweep): the waits, the ranges each region unblocks and the chain
  with the cut at `SHADOW_CAP`; `SlidePlan` gains the unblocked range's two ends apart, the chain
  kept for the sweep (the compaction keeps it in the record's `unblock_to` until that range's end
  is known) and `set_shadow`, and loses `waits`. The plan answers `PlanReadings`: the chain with
  the cut, the chain without it (the test and `gc-log` builds), the shadows and their words.
- *The side tables*: the record is 32 bytes (`Region::shadow` in its old padding, the wait range
  gone), the tables 352 bytes per region; the shadow pool a fourth table of
  `HeapConfig::shadow_pool_words`, made, taken up, committed, decommitted and given back whole
  with the others (`SideTables`), and counted with them wherever they are counted
  (`gc::side_table_words`: B.2's test, the rule's reading, C.6's planned charge, the load's
  refusal below the image and its tables).
- *The slide*: `Job::take_shadow` (the lowest shadow still planned, with a free buffer, for a
  thread with no other work, in `run_phase` before its idle wait and in the idle wait's poll),
  `Job::shadow` (the slide into the buffer, its unblocking, the join), `Job::waits_done` (a count
  at zero: a plain region slides, a planned shadow slides in place, a taken one is marked ready,
  a slid one is copied back) and `Job::copy_back`. The install asserts in every build that every
  region slid once and every shadow taken was copied back; the test builds, before the clear,
  that every shadow ended copied back or in place and every buffer is back.
- *The run's chain* (`compact::Run`, the test and `gc-log` builds): a depth for each region of the
  list and each buffer, so that the run's chain of waits, a buffer's reuse among them, is read.
- *The measuring build `gc-log`*: `chain=` is the plan's chain with the cut, beside
  `chain_uncut=`, `chain_run=`, `shadows=`, `shadow_words=`, `shadows_buffered=`,
  `shadows_in_place=` and `shadow_buffers=` (the buffers lent); `gc_costs`' `compact` row's raw
  line reads them.
- *WS-RC5's prototype*: its dense-prefix what-ifs are kept in the `gc-log` record (`dw4r_*`,
  `dw01_*`, `dw1_*`; `compact::what_if` over the new sweep), since the dense prefix with dead
  words stays B.6's choice by readings; its shadow what-ifs (`sh64_*`, `sh256_*`, `dw01sh64_*`),
  `longest_chain` and `cut_chain` are gone: the built shadows report their own chain and counts,
  and the plan computes both chains.

**k and the pool, and why.** *k = 256 regions*: WS-RC5's what-ifs read every chain at 257 or 258
with 3 to 529 shadows and 0.01 to 1.07 M words copied twice, where 64 cost about four times the
shadows and 2.5 times the words for chains that already leave the worst slide read (35 456
regions) about 137 chains' worth of parallel work; a chain of 258 regions at one thread's rate is
about 1.4 to 2.3 ms (derived from WS-P10.2's 0.33 to 0.56 ms per live MiB). *The pool*: a buffer
for each copy thread the heap may run with, the start's count or the machine's maximum for a
run-time setting, whichever is more, at most a 128th of its memory — the integrator's rulings on
the review's M1 and its re-check's m1, below: with T buffers about T segments slide at once, so the
run's chain is about n ÷ T + k. 480 KiB at the release machine's 15 threads, 1.97 MiB at 63,
3.97 MiB at 127; C′ reserves it (C.1's amendment).

**The invariants, and how each is tested** (`shadow_tests.rs`, `compact_tests.rs`,
`compact_model.rs`):

- *No write into an unread range*: the model check's (W) over the shadows' slides, joins and
  copies back; the near-whole slides against the layout oracle; two seeded defects (below).
- *One thread's order and A.8's layout word for word*: a heap of 40 regions that slides nearly
  whole (a garbage object of 100 words at its base, A.4's chain through all of it), cut at a cap
  of 4 with pools of one and three buffers, equals the layout oracle's two compactions — words,
  chunk table, `IdTable`, roots and counts — at 1, 4, 8 and 15 threads (`MT_COPY_COUNTS`), in the
  job's order, in the eager orders (a thread takes every shadow it can first, sliding it at once
  or behind its other work, so that one thread slides into buffers and takes a buffer again) and
  the adversarial one, objects of 600 slots among the shadowed words; at one thread in the job's
  order no buffer is taken. At 63 and 127 threads the compaction's and the shadows' tests pass on
  the administrator's Linux machine.
- *Every region slid exactly once; every shadow copied back before the phase ends*: asserted at
  every compaction of every test; `shadows_buffered` + `shadows_in_place` = `shadows` in every
  record read.
- *The cut*: over 400 seeded layouts of 1 to 300 regions at caps of 1 to 40, the sweep's waits and
  ranges are A.4's two sweeps' (slice WS-RC1's code kept in the test), its chains a brute-force
  longest path through the cut plan and, uncut, A.4's; with every write range within a buffer the
  chain is at most the cap and one, and every shadow waits; hand-made runs (each region waiting for
  the one, or the two, below it; ten regions' dead words below) and write ranges of two regions
  and of two regions and a word (never shadowed).
- *The plan's chain at most about k + 2*: 4 160 regions at k = 256 with the side tables' pool
  plan 257 where A.4's chain is 4 161; so does a heap that reserves 4 Mi words and slides 1 040
  regions (8 buffers at most there), each laid out as the oracle lays it, at 1 and 4 threads.
- *The run's chain at most about n ÷ T + k*: the 4 160 regions, a buffer a thread, ran 1 093 at 4
  threads, 514 at 15 and 257 at 63 (the Linux machine), each within n ÷ T + k + 64, where a pool
  of one buffer ran 2 119 to 2 311.
- *The pool*: `shadow_buffers` and `HeapConfig::shadow_pool_words` at 15, 63 and 127 threads, a
  128th, none below 4 MiB; C′'s form and its value at the release machine's ceiling; the pool in
  `gc::side_table_words`; on Windows' reservation arm a refused commit of the pool, after the
  three tables' granted, leaves the compaction impossible and gives the three back (compiled
  here, run on the arm: below).

**The model check** (E.4's amendment): over the layouts that have a shadow at caps of one and two
regions with one and two buffers, 251 layouts and cuts with 549 shadows, 402 471 states at two
threads and three over the six hand-written layouts (a near-whole slide among them), (W) and (S)
hold. Seeded: `ShadowNotJoined` (a copy back ready at its slide's end) broke (W) on 71 layouts,
`BufferReleasedEarly` (a buffer returned at its slide's end) on 63; the plan's two defects as
before. In the compaction the same two defects, seeded into a one-thread compaction in the eager
and adversarial order with one buffer, are caught: the first by `Space::index`'s assertion when a
region below reads what the early copy back wrote, the second by the copy back's walk of its
objects past a piece, the third visit and the layout oracle behind both.

**The chains read** (untimed; the Linux machine; WS-RC5's doits rerun on this branch's `gc-log`
build: first at ffe28744, then with the pool sized by threads at 8cc9f953, whose run reads below):

| Row | Compactions | A.4's chain, the long ones | The plan's chain | The run's chain against n ÷ T + k | Shadows (words) | In a buffer / in place | Buffers |
|---|---|---|---|---|---|---|---|
| `switch` (both executors, 768M and 1G) | 64, 9 with a chain past 1 000 | 1 066 to 35 446 | 257 in all 12 with shadows | 507 to 9 509; within it in 10, 1.04 and 1.41 times it in two (4 and 16 threads) | 22 to 138 (0.04 to 0.28 M) | 16 to 138 / 0 to 16 | 4 to 16 |
| `compact` at 1 GiB (f = 0.9, 0.99, 0.999 scattered, 0.999 at the top) | 28, 9 past 1 000 | 3 319 to 5 785 | 257 in all 22 with shadows | 257 to 2 467; within it in 19, 1.21 and 1.76 times it in three | 3 to 529 (0.01 to 1.07 M) | 1 to 246 / 0 to 299 | 3 to 16 |

n is the regions slid (the words moved ÷ 2 048), T the threads that took part. A.4's chains are
WS-RC5's within run-to-run noise (35 444 where it read 35 456). Where the run passed n ÷ T + k a
shadow had slid in place, its waits done before a thread was free to take it (the 794-region
slides: two of their three shadows; the 768M run's 16 threads: 2 of 97), or a buffer came back
late; the near-whole test heap at 4, 15 and 63 threads stays within it.

**What stays** (the review's m1): regions of objects larger than two regions are never shadowed, so
a run of them chains, one step each, each a move of one object of more than 4 096 words, its slots
rewritten in pieces off the chain; no cheap bound was found (A.4's amendment). (Copy threads set at
run time past the start's took no more buffers until the re-check's m1; now the pool covers every
count a run-time setting can reach.)

**Departures, with reasons.** *Buffers taken again* (a shadow taken at run time, the plan not
limited by the pool): a pool used once per compaction would need a buffer for every shadow, up to
529 in the readings, or leave a large heap's top chain uncut. *The tests' switches*
(`shadow_cap_here`, `shadow_buffers_here`, `eager_here`, `last_slide`): a test heap's pool is the
machine's, and one thread never takes a buffer. *`heap_limit.rs` reads the machine's C′*: the
pool follows the machine's copy-thread maximum since the re-check's m1, so the test takes it from
`HeapConfig::shadow_pool_words` and checks the literal for 15 buffers (the release machine's,
8 152 026 words) or 16 (the 128th at 64M, 8 148 016); the review round's `--gc-threads 4` pin is
gone.

**The independent review** (2026-11-21, on a345d6ae; the code found correct — one compare-and-swap
a transition, the ordering, the invariants, the memory accounting, the model check and every
mutation —, merge after fixes) **and the fixes**:

| Finding | What was done |
|---|---|
| M1 (confirmed with a run-depth counter): the cap bounds the plan's chain, not the run's; with B buffers only about B + 1 segments slide at once, the run's chain about max(n ÷ T, n ÷ (B + 1)) + k | The integrator's ruling: the pool a buffer for each copy thread at the start, at most a 128th of the memory, min(threads, pool, shadows) lent; C′ reserves it (C.1); the per-region pool share and the one-buffer floor of the first hand-back gone; `chain_run=` and the run-chain test at 4, 15 and 63 threads; the documents say the bound is on the run with the pool sized by threads |
| m1: objects larger than two regions never shadowed, their runs still chained | Recorded in A.4's amendment and the CHANGELOG's known-limit sentence; no cheap bound (a piecewise parallel move overlaps the object's own unread words) |
| n1: text from before the floor and the fourth table | Rewritten: the module documentation, the tables' counts (four tables, four acquire loads, C.6's six), A.4, these notes |
| n2: the third visit catches `BufferReleasedEarly` where the cut moves a region | Among the defect tests' named checks |
| n3: rustdoc lines over 100 characters | Rewrapped |
| n4: no test made Windows refuse the pool's commit | The commit hook's fourth limit and an arm test of the pool's refused commit, compiled for the Windows targets here; it runs on the administrator's Windows machine with the arm's tests |

**The re-check** (the integrator, 2026-11-21, on 7f7eb27f: merge, after these) **and the fixes**:

| Finding | What was done |
|---|---|
| m1 (confirmed): copy threads raised at run time got no more buffers — started at 4 and raised to 15, 4 buffers and a run's chain of 1 027 against 514; started at 1, 2 120 | The ruling: the pool sized by max(the start's count, `copy_threads_maximum`) within C/128 (`HeapConfig::shadow_pool_words`), so C′ is the machine's; the test `copy_threads_raised_at_run_time_find_their_buffers` (start at 4, raise to 15 under the stop: 15 buffers, the run's chain 514, within n ÷ T + k + 64 = 597); `heap_limit.rs` without its pin |
| m2: C′ depends on the machine | `cli.md`'s `--heap-limit` text and its run-time paragraph for `copyThreads:` say that the compacting bound reserves the pool, at most C/128, by the machine's maximum, and that the bound is the machine's |
| n: the `switch` row ran d6e6244a's `gc-log` build | Named in the row's paragraph below and in `RESULTS.md` as a second confound against rc6, beside the thread count |

**The timed rows** (D132; `RESULTS.md`'s section "Shadow slides on x86-64"): the administrator's
Linux machine, quiet for the slice on 2026-11-21 from 11:42 to 12:43 (D55), WS-P10.2's hold
driver, five repetitions a cell, no run marked. **The base is c5ec27cd** (ws-rc6's merge-base)
**and rc6 d6e6244a**, each from a `git archive` of its commit, so that the two differ by the
slice's branch alone (the slide, the pool, WS-RC5's measuring what-ifs); main's newer commits
(WS-K30's mappings, nothing on Linux; WS-MC3) stay out.

- *The `compact` row at 1 GiB, the first hold (base against rc6)*: rc6's pause read 3 to 11 %
  longer where nothing shadowed — the summary 2.8 to 6.8 ms against 1.2 to 2.8, the slide 1.06
  to 1.13 times the base's in the top cells at 127 threads —, the measuring build's own work
  (the what-ifs and the uncut chain in the summary, the run counter's one shared word in the
  slide), which the shipped build does not do. On the integrator's word it was moved off the
  measured pause (20c9881c, rc6′: the counter in 64 shards by region; the what-ifs and the uncut
  chain under `MANYTALK_GC_WHATIF=1` alone), rc6′'s shipped binary rc6's byte for byte (SHA-256
  1a180aae… from its own `git archive`), and the hold ran again; the first's records are kept.
- *The rerun (base against rc6′), the comparison*: where the cut binds, f 0.999 scattered, the
  slide takes 0.95, 0.49 and 0.44 of the base's at 16, 63 and 127 threads (43.4 against 45.7 ms,
  21.3 against 43.9, 21.0 against 48.0) and the pause 0.98, 0.62 and 0.60; f 0.99 scattered
  1.03, 0.94 and 0.80; where nothing shadows 0.97 to 1.04 (pauses 0.98 to 1.04). The summary
  takes 0.2 to 0.5 ms more than the base's, the one-sweep plan. **Why 16 threads gain little on
  a 1 GiB heap**: the run's chain is about n ÷ T + k, and at 16 threads n ÷ T is about 4 096 of
  its 65 536 regions, near the base's own chain of 2 186 to 5 785, so the cut hardly binds; at 63
  and 127 (n ÷ T about 1 040 and 520) it does.
- *The `switch` row (base against rc6, both executors at 768M and 1G, five runs each)*: these
  are the heaps whose chains reached 35 402 regions in WS-P10.2's readings, the case where 16
  threads should gain, and they do. The longest slide of each process, a median: 265.0 against
  15.8 ms at 1G under the reference executor (0.06; A.4's chain 35 429 to 35 454, the run's 2 313
  to 4 628), 235.0 against 15.1 at 768M (0.06), 274.5 against 30.3 at 768M with 127 workers
  (0.11), 211.2 against 40.3 at 1G with 127 workers (0.19); the longest pause 0.12 to 0.33 of the
  base's. **The confound, against rc6**: the count-up chose the session's copy threads per
  process, 32 in each of the base's ten and 16 in nine of rc6's ten (8 in one), and rc6's pool
  followed it (16 buffers, 8 in that one; since the re-check's m1 the pool follows the machine's
  maximum instead); so rc6 slid at half the base's threads, or a quarter, and still in about a
  tenth of its time where the chains were long. **A second confound, against rc6**: the row ran
  d6e6244a's `gc-log` build, so rc6's numbers carry the first hold's measuring work (the what-ifs
  and the uncut chain in each summary, the run counter's shared word in each slide; 3 to 11 % of
  that hold's pauses where nothing shadowed), which rc6′ took off the measured pause and the base
  does not do. Not rerun pinned or with rc6′ (the integrator: both confounds run against rc6, the
  direction clear).

**What is left**: the integrator's look at the re-check's fixes, and the merge. The Linux
machine's work directory is removed; the records are in the slice's scratch.

## Amendment (ADR-033 slice WS-FC1: B.2 and `never` with the frozen code region, 2026-11-22)

Under `--gc-frozen-code on` (ADR-033 stage C, G.2, G.3, H.8) the image's code lies in a region of
its own that a compaction neither marks, slides nor rewrites: the mark leaves a reference into it
as it is (the address test), the outward list's slots are marked in the first visit and rewritten
in the second as the roots' are, a key or referent in it counts as reached, a Symbol in it is kept,
`nil` in it keeps its address and its objects' `IdTable` entries are carried over. The ceiling
counts the region's words once: **B.2's copy-or-compact test** (`fits_under`) and **`never`'s
twice-live check** (`compactionSetting: #never`, C.3) take the ceiling less the region's words, and
C′ and the copying bound are computed from it so. The region's slide is slice WS-FC3's re-form (A's
summary and slide over its range); E.4's oracles, the layout oracle among them, are taught the
region by slice WS-FC4 — until then `MANYTALK_SLIDE_ORACLE` refuses a heap with one by an
assertion. At `off`, the default until WS-FC4, nothing changes.

## Implementation notes of slice WS-K35 (ADR-034 A.4, A.9, C.4; 2026-11-22)

On branch `ws-k35` from main 5eb7ee1d (the integrator's message of 2026-11-22, 12:00: the three
Windows-only defects slice WS-W1 found on the administrator's Windows machine). This section is
the first of them; the other two are in ADR-035's notes of the slice.

**The defect.** Slice WS-RC6 put the shadow pool beside the side tables as a fourth table (A.4 as
amended), and on Windows' reservation arm each table is a reservation of its own
(`mt_platform::ReservedTable`, A.9). A heap below 128 buffers' words — a ceiling, fixed size or
reservation under 4 MiB — has no pool (`shadow_buffers` answers 0), and the pool's table of no
elements was a reservation of no bytes, which the system refuses (`VirtualAlloc` of size 0;
`ReservedTable::new` documents it an error). `SideTables::try_new` answered `None`, the compaction
was impossible, and every collection that should have compacted copied (C.4's fallback). Twelve
of `mt-heap`'s tests failed there: ten of `compact_tests`,
`tests::a_loaded_heap_takes_its_ceiling_or_fixed_heap_and_is_refused_below_its_image` ("the first
collection compacts") and `tests::under_auto_a_live_set_past_half_the_ceiling_runs_to_c_prime`
(out of memory at C′, nothing compacting). macOS and Linux were not affected: their empty table is
an empty allocation (`try_zeroed(0)`).

**The fix.** `Table::Empty`, the arm's table of no elements: nothing reserved, committed or given
back; its commit is granted, its decommit answers 0 bytes and keeps the tables (B.4).
`Table::new(0, …)` makes it whatever `plain` says; under `--zeroed-semispaces` the tables'
give-back still frees them, since the bitmap's allocation answers first. `mt_platform` is
unchanged: a reservation of no bytes stays an error there.

**The test.** `arm_tests::a_heap_without_a_shadow_pool_makes_its_tables_and_compacts` (2¹⁸ words,
`always`): the tables made at the first compaction over the semispace's share alone, committed
ahead of the mark, decommitted and kept by a requested compaction, the next compaction compacting
again. At its own commit d499b2f1, before the fix, it failed on the administrator's Windows machine
(the collection copied: one collection, no compaction); after the fix it passes, with the twelve.

**Results** (the administrator's Windows machine, ws-k35 at 15b8b944; data): `arm_tests` 13
passed; `cargo test -p mt-heap` every test passed (224 in the library); `scripts/check.sh`'s lanes
and its binaries run alone passed (73 binaries, 1 139 tests; 9 alone, 479), the image suite under
both executors and under `barrier-verify`; one image test failed once at 15 workers under GC
stress and passed in two reruns (ADR-035's notes of the slice).

## Amendment (ADR-033 slice WS-FC3: the region's slide in the re-form, 2026-11-24)

ADR-033 G.7's re-form (H.9; the administrator's decision D136) slides the frozen code region by
this record's summary and slide over the region's range, inside a copy's stop, never a
compaction's: **A.3's formula** with a block of 64 words — the live words before the block (an
exclusive prefix over the blocks) and a popcount of the block's live bits below the address, so
that `new(A) = prefix(b) + popcount(bits of b below A)` — the region's dense prefix, the words
below its first dead object, mapped to themselves, and A.3's guard, the mapped reference's
first-word bit, asserted in every build; then **A.4's one-thread order**, the live objects in
address order, each moved down and its references into the region mapped
(`mt_heap::reform::RegionMap`). The stop's copy maps every other reference into the region —
the semispace's slots, the roots, the weak pass's referents and the symbol table's entries — through
the same map. Neither a compaction nor B.2's test changes: B.2's test (`fits_under`) counts the
region's words as they stand since the re-form (`SharedHeap::region_words`), and a re-form under a
ceiling first asks it with the region's garbage counted (ADR-033 H.9's trigger). The region's slide
runs at one thread: about 1.7 M words of the kernel image in 5 to 7 ms on the release machine,
untimed (slice WS-FC3's notes).

## Amendment (ADR-033 slice WS-FC4: E.4's layout oracle with the frozen code region, 2026-11-24)

ADR-033 H.8 for slice WS-FC4: **E.4's layout oracle** (`slide_oracle`, `MANYTALK_SLIDE_ORACLE=1`
under `heap-verify`) knows the frozen code region as the compaction does, and the assertion that
refused a heap with one is gone. It neither marks, moves nor traces the region: a reference into it
is left as it is wherever the oracle meets one (the mark, the key test, the weak pass, the symbol
table's sweep, the rewrite of the slid objects' slots); the outward list is visited among the
roots in each of the three visits, after the class table — marked, then mapped and stored back,
then read —; `nil`, which lies in the region, keeps its address; and the region's `IdTable`
entries are kept where they lie. `mt-heap`'s `frozen_tests` check the oracle against `Copier` on a
heap whose load formed the region (the same survivors, counts and IDs) and the parallel compaction
against the oracle at 1, 4, 8 and 15 threads word for word (the active semispace, the region's
words with its outward slots mapped, the chunk table, the `IdTable`, the roots and the counts).
The release gate's compacting comparisons and determinism tests run at both settings (step 1d).

*A.4's shadows with the region* (D132; WS-FC4's fix, its review's n2): the rewrite of a shadow's
buffer (`Job::rewrite_words`, slice WS-RC6) lacked the address test of the region that the rewrite
in place (`rewrite_range`) has, so that a helper's shadow took a reference into the region for the
semispace's and the compaction aborted ("lies above the allocated part of the space", A.9). Found
by WS-FC4's gate — step 1d's aligned comparison of the fixpoint under `--gc-compact always` with
the copy threads made (`MANYTALK_GC_EAGER=1`), at 4, 8 and 15 threads, passing at one: only a
helper's shadow slides into a buffer, and only a heap with copy threads takes helpers. The buffer's
rewrite now leaves a reference into the region as it is, as the rewrite in place does; the
compaction against the layout oracle with the slide cut into shadows, the buffers among the slid
words, is in `frozen_tests` at every thread count. At `off` nothing changed.

## Amendment (ADR-036 B.2: the JIT's code table among the roots; slice WS-J1a, 2026-12-02)

A.5 as built for the JIT. Compiled code embeds no reference — literals, selectors and bindings are
read through the frame's method; `nil`, `true` and `false` from a context taken again after every
point at which a collection may run —, so no copy, compaction or re-form patches code. The code
table's references, each entry's method or block, are kept beside the native table in the worker's
interpreter (`Interpreter::jit_methods`) and handed by its `Roots::trace` in the same order at both
of a compaction's visits, among the interpreter's other roots; the table is keyed by identity hash
(H1, stable across moves), so that no visit rebuilds anything and the test builds' third, read-only
visit hands the rewrite's mapping in order. They stay with the interpreter while it is lent to a
collection inside a helper call, when the native half is taken out. Slice J1a holds them strongly
(ADR-036 B.2's weak hold comes with slice J1b's flush), bounded by the region: a full region takes
no entry.

**Since slices J1b and J1c** (ADR-036 B.2 as built; checked against what runs, 2026-12-03). Slice
J1b moved the code table's references out of the interpreter: each entry's method and bytecodes
are the slots `2k` and `2k + 1` of one runtime-protected weak array of the world's
(`World::jit_methods`), which the world's `Roots::trace` hands as one oop, in the same place at
both of a compaction's visits, and whose slots the weak pass clears when their method died (the
space comes back at the region's next flush); `Interpreter::jit_methods` is gone, and the worker's
JIT holds no oop. Slice J1c runs the compaction's checks with the JIT on as a gate:
`scripts/check.sh`'s verifying binary runs the image suite under `--parallel --jit on`,
`MANYTALK_GC_STRESS=10000` and `--gc-compact always` — the two visits' records compared, the heap
verifier after every compaction —, and the exit stress runs under GC stress with the frozen code
region off, where methods move under the code table, both paired with the reference executor's
outcomes.

## Amendment (slice WS-K87: E.4's heap verifier cheaper, the same checks, 2026-12-11)

E.4's heap verifier (`SharedHeap::verify_heap`) checks what it checked, after the same collections,
at less cost (WS-PF3 found the verifiers at 28 to 29 % of the verifying forms' processor time,
serially inside the stop). It walks the objects twice: the first walk checks every header and notes
the first words, as before; the second reads each object's shape again and checks its slots, where
a list of every object's shape, kept between the two, cost about a tenth of its time. The region's
top is read once. The second walk — the frozen region's slots, then the active semispace's — runs
in parts of 32 768 words, each the objects whose first words lie in it, offered to the collection's
other threads through the heap's job slot as the copy's job is (ADR-032 B.1, B.3; ADR-033's notes of
the slice); the first fault of the first part that has one is the fault reported, the one a walk in
order meets. The walk of the region gains one check, which the parts need: a region object that ends
past the region's top is a fault ("in the frozen region ends past its top"), where the slots' walk
read past it before. The slice's review added the test of that order over two parts
(`of_two_bad_references_in_two_parts_the_verifier_names_the_lower`: a bad reference in an object of
the first part and one in the last, the lower named) and of the aggregation itself
(`counted_in_order`); the timed readings of the verifying forms are RESULTS.md's "WS-K87".

## Note (ADR-037 H, slice WS-Y3, 2026-12-16): no compaction under `--low-latency`

Under `--low-latency` every collection copies: the heap's compaction setting is `never` for the
session, `--gc-compact always` is refused with the switch, `RuntimeDiagnostics
compactionSetting:` answers its refusal (`SettingRefused::LowLatency`), and the slide oracle and
the frozen region's re-form are not taken (`collectCodeGarbage` collects without re-forming).
Compaction with space 3 (ADR-037 H) is slice WS-Y4's. *Superseded by the amendment below.*

## Amendment (ADR-037 H, slice WS-Y4, 2026-12-16): compaction with space 3

Under `--low-latency` a compaction takes space 3 as a copy does (ADR-037 E.3 (a)), and every
setting holds: `--gc-compact always`, `auto` under a ceiling, a requested compaction; WS-Y3's
refusals are gone (`SettingRefused::LowLatency` removed, the session's `never` under the switch
removed, `manytalk` takes `--low-latency` with `--gc-compact always`). What changed, by phase:

- **The tail** (A.3 for space 3). Before the side tables' commit the leader carves space 3's carved
  words off the active semispace above its top (`collect_world_by_compaction`): ADR-037 A.3 keeps
  the active space's top and space 3's carved words within the allocation bound together, so the
  tail fits the reservation, and on Windows' reservation arm the carve commits it; a refused carve
  leaves the collection to the copy, as refused side tables do (C.4). The job's top, its regions
  and the tables' share cover the semispace and the tail.
- **The mark** (A.2). A reference into space 3 is claimed in a bitmap of space 3's own, a bit a
  word (made for the collection: space 3's mark table has a bit per two words and cannot tell an
  object's first word), and the object is pushed for its scan past the stack's bound (no rescan
  walks space 3, which is parsable only by its domains' records); its scan counts and notes it as
  any object's and visits its slots, a slot into a discarded chunk cleared. No weak object or
  ephemeron is local (ADR-037 B.3). An ephemeron whose key is an unmarked identity object of
  space 3 waits in the leader's list, released between marking phases once the key is marked and
  cleared at the fixpoint's end (no header of space 3 is threaded); the weak policy keeps a value
  referent of space 3 as one of the semispace; the weak pass clears a referent whose bit is clear.
- **The evacuation** (new, on the leader, after the weak pass and before A.2's check): the marked
  objects of space 3, in its address order, copied to the tail back to back — each copy's words
  marked as a scan marks them, its end recorded for the regions whose start it spans (A.2's first
  objects) —, each old header made a forwarding header to its copy.
- **The summary, the plan and the slide** (A.3, A.4) are unchanged: the copies are the semispace's
  last objects. The slide's rewrite (in place and in a shadow's buffer), the roots' second visit
  (A.5's records compared as before: the first visit wrote nothing), the ephemeron roots and the
  `IdTable`'s rekey map a reference into space 3 through its forwarding header to new(copy) —
  outside the semispace's stride first, so that the region's address test and this one cost the
  semispace's references one compare as before. The rebuilt chunk table has the tail as its last
  chunk; the install empties space 3 (`local_after_stop`) and counts the evacuated words.
- **One layout at any thread count** (A.8) holds: the tail's order is space 3's, whatever thread
  marked what (`mt-heap`'s `a_compaction_with_space_3_lays_out_alike_at_any_thread_count`, at 1
  and 4 threads). **The layout oracle** (E.4) does not know space 3 and is not taken under the
  switch; the parallel compaction's own checks (A.2's before the slide, A.5's records, the heap
  verifier after it) run.
- **B.2's test** counts space 3's carved words in the copy's need and its pages beside the active
  semispace's (`fits_under`), so that `auto` compacts where the copy that would take space 3 does
  not fit.
- **The re-form** (ADR-033 G.7): its mark traces space 3 (a bitmap of its own), so that a region
  object only a local object names is reached; the copy that follows takes space 3 and maps its
  references into the region as any other's.

Tests: `mt-heap`'s `a_compaction_evacuates_space_3_and_empties_it`, `a_compaction_clears_and_
follows_weak_referents_and_keys_in_space_3`, the layout test; `crates/manytalk/tests/
young_space_stops.rs`: `--gc-compact always` and a 64 MiB ceiling over 40 MB live (an out of memory
under the switch before the slice) in the three executors. The image suite with `--low-latency
--gc-compact always` under the three executors (untimed): every outcome the oracle's, no
violation.

## Note (slice WS-PF6, 2026-12-18: the world keys nothing by oops; D205)

`World`'s `resized` — the holder A.5's contract and the notes of slice WS-RC0 name, rebuilt by value
in the rewrite visit, and its E.4 seeded defect — is gone: a resized object carries its logical
length (H0's RESIZED, ADR-001's amendment of slice WS-PF6), which the compaction slides with the
object. The world's visits hand the same locations in every visit and rebuild nothing; `mt-heap`'s
`slide_tests.rs` keeps the contract's test with its own keyed holder (`Keyed`) and defect.

## Note (B: a changed class layout always copies, 2027-01-01)

The collection that gives instances another shape (ADR-032's amendment of the same day) copies under
every setting of `--gc-compact`, as an image's save does: a slide in place has no room for an object
that grows. Its own test of the room takes the place of B.2's. A heap past half of a given ceiling is
refused that change; a slide that first moves the growing instances above the top would serve it, and
is not built. What the rule does afterwards is what it does after a save's copy: `auto` may return, and
a heap that compacts gives the idle semispace back.
