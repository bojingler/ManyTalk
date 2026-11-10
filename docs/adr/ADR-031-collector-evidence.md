# ADR-031: The concurrent collector's synthesis: what ADR-030 and ADR-030A have in common, which reading decides each difference, and one shared evidence round whose first code sample is the owner's buffer loop

Status: Proposed (2026-11-10; defaults apply until the owner decides). Written by the owner's
decision D85 ("Yes, have an agent make a synthesis and have it reviewed."). An independent review
follows. Documents only; no code changed. This record is not a third design: it takes
[ADR-030](ADR-030-concurrent-collector.md) (parked by D84) and
[ADR-030A](ADR-030A-concurrent-marking.md) (Proposed) as they stand on main 39442f3f, and it chooses
no base. Date: 2026-11-10. Spec: §29, §29.1, §34.4. ADR-002, -012, -023, -026, -028, -029; roadmap
decisions D31, D39, D75, D81 to D85; [the engine plan](../engine-plan.md).

## Context

**The owner's words for this step, verbatim (D85).** On the code samples: "we should first try
something simple, like" the loop of G.1 "and vary the buffer size." On a context never being
interrupted but captured at its next park: "yes, that is true." Earlier the same day: "I would
expect that most garbage is coming from intermediate objects and the code sample will have more
impact than anything else." And, on movability: "This depends much on what is going on in the
Context and cannot be judged by a simple A/B test." The standing words on the collector are quoted
in both records and are not repeated here.

**The asymmetry of the two records.** ADR-030 was written from the owner's two-level shape and
parked before the owner's inputs of 12:05, 12:34 and 12:58 (forwarding and load barriers, their
cost, a context captured at its next park). ADR-030A was free to use one level and has those inputs.
A difference that exists only for that reason is marked below and treated as what the other design
could take over. ADR-030 had three review passes and an integrator's check; ADR-030A one review, a
re-check and its later amendments. **The composition of the two (level one in front of ADR-030A's
marking) has been reviewed by no one as a design**, and is treated here only as far as the evidence
needs it.

**What is on record, and what is not.** `RESULTS.md` reads pauses on synthetic live heaps (0.30 to
0.34 ms per MB live) and the pauses' share under allocating callbacks (13.2 % on 15 workers). No
record reads a real program's allocation by class, site or death point, and neither design has a
prototype. Both records propose a stop rule; D85 asks that the base not be chosen before its
numbers.

## Decision

### A. What this record does

It says once what the two records share (B) and what they both owe (C); for each difference, which
reading decides it (D); how numbers lead to a base (E); what numbers cannot decide (F); and it lays
out one evidence round that serves every outcome, simple sample first (G to N). **Only rung 1 is
committed. Each later rung is chosen by the owner after reading the one before.**

### B. What is common, whichever base is taken

Each row was checked against both records' current text.

| # | Common | ADR-030 | ADR-030A |
|---|---|---|---|
| 1 | Two collectors in one binary, `--gc=stw\|concurrent\|auto`, chosen once at start-up, `stw` the default until the numbers | H.1, H.4 | R, X |
| 2 | The existing collector stays: the reference executor's always (`--reference --gc=concurrent` refused), image save (a forced collection first), machines below the crossover | F.3, H.3, I.6, P | I.10, L.4, Q |
| 3 | The forced collection is the existing collector and the only stop the collector causes; it abandons a running cycle; the runtime's own rounds are unchanged | A.2, F.2, G | D.5, E.5, E.6 |
| 4 | Non-moving reclamation in the first build: mark-region, lines and holes, a TLAB's limit the end of a hole, both semispace reservations kept | I.1, I.2 | E.3, G, L.2 |
| 5 | Marks in the collector's own side tables; no header bit for marking; image format 1, bytecode 2 | I.3, K.1 | B, M |
| 6 | Snapshot at the beginning over the whole heap, per-worker arrival, what dies during a cycle waits for the next | E.1, E.2 | C |
| 7 | Allocation black only after the worker's own capture, coloured per hole or grant, never per object | E.2 step 1 | E.3 |
| 8 | Roots read without writing back; a per-process stamp or epoch so that nobody is missed; idle workers answered for by compare-and-swap; collector threads are `WorkerSlot`s, stoppable by a round | E.2, E.5, L.1 | D.1 to D.6 |
| 9 | References held in Rust memory become a typed field that a scan must take (`RootOop`, `Held`), converted by a compile-breaking slice | E.2 step 4 | F.4 |
| 10 | Marking is declared complete only with roots, queues and barrier records accounted for, across a final flush | E.2 step 6 | H |
| 11 | The weak contract of ADR-023 A.4 is kept; weak slots ordinary in marking; ephemeron fixpoint; idle actors and the tag census settled by an ordinary cycle | N | O |
| 12 | Attempts' chunks labelled, not reclaimed before the attempt ends, `discarded` state handled explicitly; deferred references never followed; Level 0 under the new collector is a later stage | M | N, W |
| 13 | A model check with seeded defects, a race stress mode, a heap verifier, an independent review that stops a merge | O | P |
| 14 | The not-engaged cost is measured at five placements against the owner's tolerance, never claimed from a listing | J.4, R | S, V |
| 15 | The crossover in cores is measured, not assumed; the user can override; low-core rows by affinity on the owner's other machines | B.4, H.2 | J row E.5, R |
| 16 | The test forms under the owner's word: the reference executor exercises the old collector throughout; the release gate covers both once | X.2 | W |

**Roots at each worker's own boundary** are now common too: the owner's "yes, that is true" (D85)
answers ADR-030's question 3 and ADR-030A's question 1 alike. A worker does its part at a boundary
it reaches anyway, and no context is interrupted from outside. ADR-030A already works this way
(D.3); ADR-030 can (its stamp already scans at park, pick-up and quantum end), by moving its
handshake bits from the attention poll to `run_for`'s entry, which every run of a process passes
(`run_quanta` in `crates/mt-interp/src/executor.rs`). That is an edit, not a redesign (asymmetry).
A level-one trace is different: the context does it itself at an allocation, and it pauses that
context. Whether that counts as interruption is the owner's (F).

**One source of truth for free storage** is common as an obligation and not yet as a mechanism:
ADR-030A has it as a single coordinator with a claim by compare-and-swap (E, G); ADR-030's line maps
are the record, but two levels write them and per-worker pools hold pieces (I.2).

### C. What both records owe, said once

1. **"The forced collection is unchanged" is true in substance only.** Reused storage breaks the
   copier's linear parse of `discarded` chunks in both (found as S5 and T3), and ADR-030A's chunk
   table also changes `Copier::fwd`. Each record states its fix.
2. **Termination's counter.** The review of ADR-030A found that "queues empty across a round" is
   unobservable when a full buffer is handed in and popped during the round (T6), and fixed it with
   a monotone counter (H.2). ADR-030's E.2 step 6 says "empty across a handshake" and carries the
   same hole. Its reviewers did not raise it.
3. **A field left out of a scan still compiles**, in both. ADR-030A says so (F.4); ADR-030's "does
   not compile" holds for a field offered to `trace`, not for one nothing visits. The verifier and
   the review carry that risk.
4. **A helper's deposit with no heap store** (`Level0Slot.result` and `shell`, T7) needs a typed
   field in ADR-030's stage R3 as well: M.3 scans these with the owner's domain, which has the gap
   T7 describes.
5. **Per-worker caches.** ADR-030 L.1 argues that the method and operation caches need no emptying
   because only plain level-one objects move. Under a non-moving heap the question is reclamation:
   an entry holds method and selector oops (the comment in `Interpreter::trace`). ADR-030A empties
   them at capture (D.2). ADR-030 owes that or an argument.
6. **Neither weak read is ordinary.** Marking treats weak slots as any other in both, but a read
   racing the verdict needs a read-side path in both (ADR-030 N.1, ADR-030A O.3).

### D. What differs, and what decides each difference

"Reading" names the measurement of K. "Review" means numbers cannot decide it.

| # | Difference | ADR-030 | ADR-030A | Decided by |
|---|---|---|---|---|
| 1 | A level per execution context | Level one (D): recycles at the budget or the domain's end, a default `Freeze` on unaudited paths | None: every object waits for a whole-heap cycle (E.3, K) | Reading: the census per sample (P8.1), then the marker's and level one's prototypes (E). Then the owner (F) |
| 2 | The store's fast path, engaged | A kind-table test; every holder not plain level one takes the slow path always (J.3) | A per-worker flag test; slow path only during a cycle (F.6) | Reading: the barrier spike (P8.3), and the store census by holder per sample, which says how often the slow path runs |
| 3 | Not engaged | Mode twins, no added instruction in `Plain`, up to ten instantiations (J.4) | The same flag test (I.11 item 4) | Reading, late: five placements on whichever is built. ADR-030A may adopt twins |
| 4 | Rust-memory holders and the insertion half | Shaded on put and removal, hybrid shading for the whole cycle (E.2) | Scanned between Arm and capture; insertion half only until capture (C.3, D.3) | Review. ADR-030A's order removes work by argument, and ADR-030 can take it |
| 5 | Barrier-buffer exhaustion | Hands the block over and waits for an empty one (E.2 step 4) | Marks directly, never waits (F.5) | Review. ADR-030A's is the safer inside `NoAllocZone` |
| 6 | The weak read | Pending slot state `R†`, no wait on either side (N.1) | One verdict at `Settled`, a read retries through Closing; a corpus change, layout 11 (O.3) | Review, with the census's count of weak reads per sample |
| 7 | Compaction | Level one's own, per context, on hold (D.6) | Section I, concurrent, with a flag test on every physical access, built only on E.6's reading | Reading over a whole run, per sample and by context state, once a prototype exists (K, row 9) |
| 8 | Line size and block | 128 bytes, the census choosing among 64 to 256 (I.2) | 256 bytes, 256 KiB blocks (terms) | Reading: free lines at each size per sample |
| 9 | Parallel copying as a comparison | Yes (P8.5) | No such row | Reading: P8.5 joins the shared round |

The five parts of ADR-030A that ADR-030 could take over whichever way E ends: the physical-store
layer (F.1), handshakes at quantum entry (D.3), holders between Arm and capture (D.3), the
termination counter (H.2) and the claim-based line map (G). Item 5 of C goes with them.

### E. From the numbers to a base

The readings are per named sample; "counted" means a sample the owner has said counts (F). The
outcomes:

| Outcome | What it is | Status as a design |
|---|---|---|
| **Stop** | Today's collector stays; the numbers are recorded | Nothing to design |
| **Parallel copying alone** | ADR-030 off-ramp 1: a parallel `scan_all`, no barrier | Sketched (WS-R1P) |
| **ADR-030A** | One level, first build without the compactor | Reviewed |
| **ADR-030A, level one later** | The above, with level one added as a later stage | Composition unreviewed |
| **ADR-030 with the five parts** | Two levels, level one built first | Parts reviewed separately, the whole not |

The order of reading (each step a statement about samples, not one figure):

1. **Pauses first (P8.2).** If every counted sample's pause per collection and time in pauses are
   below the owner's numbers: **stop**. If they are reached only by changing the collection
   threshold (G.5), the owner may prefer that to any of the rest.
2. **Can a stop merely be shortened (P8.5)?** If parallel copying brings the counted samples within
   the numbers and the owner accepts a shorter stop in place of none: **parallel copying alone**.
3. **The barrier spike (P8.3).** If the flag test misses its limit (L.1) on a platform and no
   variant meets it: **stop**, as ADR-030A J says. If only the kind test misses, the outcomes with
   level one close, unless ADR-030's header form (K.2) meets it.
4. **The census, per sample (P8.1).** Level one is a candidate only for samples where most
   allocation is free at line granularity at its boundary, with the freezes counted, and the `Safe`
   list needed is one the owner accepts. If that holds for no counted sample: **ADR-030A**.
5. **Is a marker alone enough where level one was a candidate (WS-R0.3)?** If the marker keeps those
   samples within the memory and forced-stop numbers: **ADR-030A, level one later**, as a separate
   decision. If it does not: the level-one prototype (P8.4), then **ADR-030 with the five parts**.
   If that prototype does not hold those samples either, the round stops and the numbers go to the
   owner.

**The last two outcomes are close to one end state with a different order of building**, and neither
is a reviewed design. Before either is built, the composition needs its own design review. As far as
the evidence needs it, it would cost a kind test on every store, the whole confinement audit (I1), a
capture that traces the domain's live objects, a second party freeing lines beside a single map, and
allocation colouring that excludes level-one space. The census and prototypes can price those; they
cannot make the design sound.

### F. What the evidence cannot answer, and what is simply the owner's

Numbers cannot decide: whether a design is sound (reviews and the model check do); the form of the
weak read; how much audit risk is acceptable; the composition's correctness.

The owner's, whatever the numbers: whether the two-level shape binds regardless of the census
(open question 2); whether a shorter stop would ever do; which samples count; what numbers they are
held to; whether a level-one trace of a context by itself is acceptable as "not interrupted", or
needs a twin (D84 placed twins after the worker); the default engagement.

### G. The first sample

**G.1 The sample.** As the owner wrote it, it does not run in ManyTalk, for two reasons. A temporary
assigned inside a block must be declared `var` (ADR-012 §2), and `ByteArray` is an immutable value
here (§1.8, ADR-004), mutable bytes being `ByteBuffer`. The runnable form:

```smalltalk
| iterations var buffer var checksum |

iterations := 20000.
checksum := 0.

1 to: iterations do: [ :i |
    buffer := ByteBuffer new: 32.
    buffer at: 1 put: (i bitAnd: 255).
    checksum := checksum + (buffer at: 1)
].

buffer := nil.
checksum
```

**G.2 What it does, read from the sources** (WS-P8.0 confirms from the disassembly). The `to:do:` is
inlined, since its loop variable is not captured (`crates/mt-compiler/tests/golden.rs`), so there is
no closure, no `Context`, and the frame is not materialised (`temp_location` answers a stack slot).
Consequently:

- Each iteration allocates **one object**, the buffer; `var` adds no object here. A block-local
  temporary would add nothing to measure, so it is **not a separate form** in rung 1.
- **There is no reference store into the heap at all**: `buffer :=` and `checksum :=` write stack
  slots, and `at:put:` writes a byte. No store barrier of either design is exercised. Rung 2 adds
  one.
- The buffer becomes garbage at the next iteration's assignment, not with an activation: the loop is
  inlined, and the allocating activation is `ArrayedCollection class >> new:`, which returns it
  (I.3 turns this into a definition).
- `ByteBuffer new:`, `at:`, `at:put:` and `bitAnd:` reach only primitives on ADR-030's first audit
  list (D.2), so no freeze occurs inside the loop.

**G.3 The grid (fixed now).**

| Variable | Values | Why |
|---|---|---|
| Buffer bytes | 32, 256, 1 024, 8 192, 65 536, 1 048 576 | The owner's size; a line in ADR-030A; the smoke's; a size between; a quarter of both records' 256 KiB unit; above today's 512 KiB chunk (a dedicated chunk, large in both records) |
| Iterations | 20 000, 200 000, 2 000 000 | The owner's count collects nothing at small sizes (G.4). A cell allocating over 32 GiB is left out: 15 cells remain |
| Executor | reference; parallel at 1, 2, 4, 8, 15 workers | As the owner asked (one context runs: see G.5) |
| Control | The same loop allocating one buffer before it | Separates the loop's own time from allocation |

**G.4 The integrator's smoke read (2026-11-10): not evidence.** One run each, machine not held
quiet, `RuntimeDiagnostics collections` read around the loop, release binary, the live heap after
each collection 1 638 400 words (the image).

| Iterations | Buffer bytes | Executor | Elapsed | Collections | Total pause, ms |
|---:|---:|---|---:|---:|---:|
| 20 000 | 32 | reference | 0.03 s | 0 | 0 |
| 20 000 | 1 024 | reference | 0.03 s | 1 | 3.8 |
| 20 000 | 65 536 | reference | 0.46 s | 114 | 393 |
| 20 000 | 65 536 | parallel | 0.13 s | 15 | 55 |
| 2 000 000 | 32 | reference | 1.54 s | 7 | 25 |
| 2 000 000 | 1 024 | reference | 2.12 s | 158 | 550 |
| 2 000 000 | 1 024 | parallel | 1.67 s | 27 | 101 |

**G.5 What it already suggests, to be measured properly.** At the owner's size and count nothing is
collected at all. A pause is about 3.5 ms whatever the buffer size, because a copying collector's
cost is what survives (the image) and dead buffers cost nothing; the buffer's size sets only how
often a pause comes.

**The two executors differ because of the threshold rule, not the collector.** `gc.rs`'s rule
grows the threshold under `busy` (more than one worker, and collections close together) up to
`initial_words × workers`. By arithmetic on the rule, the reference executor keeps 25 MiB (12.5 MiB
free after the image), which matches the smoke within chunk waste: 2 000 000 × 1 040 bytes ÷ 12.5
MiB is 158 collections. At 15 workers the rule allows 120 MiB. And since one context runs, **the
worker count in rung 1 varies this threshold, the chunk size and little else**: a fall in time in
pauses with workers is the rule, not parallelism. The grid reads it as a natural experiment, so no
knob is needed. Neither record weighs this lever; a comparison of designs must hold it equal or
report it.

**G.6 What the sample means for each base (reasoning, unmeasured).** This is the copying collector's
best case, and the case a non-moving collector must beat on the cost of reclaiming dead objects. A
copier spends nothing on the dead; a non-moving collector spends something per unit of allocation.
The smoke read's bar is 0.04 to 0.3 ms of pause per MB allocated, depending only on the threshold.

- **ADR-030A.** Each cycle marks the image (the same live words the copier copies, on a collector
  thread); each 256 KiB block is claimed by a pass of 1 KiB of line bytes and a 4 KiB bitmap clear.
  The mutator pays claim sweeps in place of pauses; a core pays the marking. `New` floats, so free
  space must hold a cycle's allocation, here small.
- **ADR-030, level one.** Nothing escapes and no primitive in the loop freezes, so the doit's domain
  traces at each 256 KiB: survivors about one buffer, the image untouched, no level-two cycle at
  all. This is level one's best case too.
- **Parallel copying** would shorten each pause (the image's copy) and not make it rarer; by how
  much is P8.5's to read.

The most any design can save by removing pauses on a cell is that cell's **time in pauses**, 1.6 %
to 85 % of elapsed where the smoke read saw a collection. That ceiling is what rung 1 gives. **It
says how much there is to win, not which base wins it.**

### H. The ladder: simple first

Only rung 1 is committed. Each later rung adds **one** property. This is the order proposed; the
owner chooses each next rung after reading the one before, and may skip or reorder.

| Rung | The one property added | What it would separate |
|---:|---|---|
| 1 | The owner's loop (G): allocation and immediate death | The ceiling, the threshold's effect, what the collector to beat costs |
| 2 | One reference store per iteration, into an old holder | The first thing a barrier sees. ADR-030: the buffer escapes, its closure walked; ADR-030A: a flag test and, in a cycle, a record |
| 3 | Survivors over a sliding window of buffers | Copying pays for survivors; lines are pinned; the first fragmentation |
| 4 | Real blocks: a frame that creates a block, `Context`s, a captured binding | Where `Context`s die; ADR-030's one exception to its global route; what pins a block in ADR-030A |
| 5 | Intermediates from `collect:`, `inject:into:`, string building, boxed Floats | The owner's 13:20 hypothesis, by class and site; which come from routed sites |
| 6 | Objects that escape to another process (fork, future, result) | ADR-030's freeze and escape cost; ADR-030A indifferent |
| 7 | Many contexts at once (parallel callbacks) | Allocation in parallel; the pauses' serial fraction; the first honest worker counts |
| 8 | Churn over a large retained heap | A whole-heap mark's price against pause ∝ live; ADR-030A's worst case |
| 9 | The corpus's suites and the compiler, per class and phase, and a service session | Real mixtures, read inside the mixture |

### I. What is read, per sample, never as one aggregate

**I.1 Always (existing counters; every rung).** Elapsed; collections; pause per collection (mean and
maximum from `RuntimeDiagnostics collections`, the distribution once rung 3 makes it vary); total
pause and time in pauses; the live words after a collection; the threshold in effect; bytes
allocated. Across samples: the spread and the worst, never a mean alone.

**I.2 From the census (when a rung needs it, K).** Per allocation: class, site (method and bytecode
position, or primitive), words, ADR-030's route, and the death point (I.3). Per reference store: the
holder's and the value's kind, as ADR-030's store census has it. Freeze causes ranked by primitive,
with the words each retained. Weak reads counted. Free space at lines of 64, 128 and 256 bytes.

**I.3 The death point: a definition, fixed before the census runs.** ADR-030's bucket "dies with
its allocating activation" (the owner's 11:19), taken literally, is empty for anything made by
`new`: `new:` returns what it allocates, so the object leaves its allocating activation at once.
So the census records an object's **home activation**, the oldest frame it has been returned to, and
these exclusive outcomes:

- **dead before its home activation returns** (rung 1's buffers, overwritten in a loop);
- **dead with its home activation**, the only part activation-scoped reclamation could take;
- **dead later**: at a level-one boundary (64 KiB, 256 KiB, 1 MiB of the domain's allocation), or at
  the domain's end;
- **escaped or frozen**, naming the channel;
- **survived** a simulated cycle, by age.

The owner's expectation that most garbage is intermediates is **a hypothesis this tests**, sample by
sample; nothing on record measures it. WS-P8.1 states the rule for "left its home" (returns, stores,
hand-overs) before its first run.

**I.4 Design-specific, only with a prototype.** Level one: pause length, re-traced words, waste.
Marker: cycle length, the marker's CPU, floating words per cycle, capture time, forced stops by
cause. Compaction, over a whole run and per sample: how much fragmented space was selectable and
what pinned the rest, by the state of the context holding it (running, parked, lent, in an attempt),
as ADR-030A's E.6 now reads it, the owner's 13:16 being why.

### J. The instruments

| Instrument | State | Note |
|---|---|---|
| `RuntimeDiagnostics collections` | exists | `{ count. totalMillis. maxMillis. lastLiveWords. lastRootsVisited }`; enough for rung 1 |
| `gc_costs` | exists | Sections `heap`, `roots`, `rate`, `serial`, `burst`, `soak`. WS-P8.0 adds `ladder` |
| Measuring features | precedents | `barrier-stats`, `level0-stats`, `level0-bound` (ADR-029 A.2): never shipped, linted by `scripts/check.sh`, the default text byte-equal (ADR-029 H.3) |
| `gc-census` | new (M) | Per allocation and store (I.2, I.3); never shipped. **Timing is never read from it** |
| A per-collection pause log | new (S) | A measuring build with nothing per allocation; needed from the rung where pauses vary |
| Barrier spikes | new (S) | `spikes/`, compiled shape, `black_box`, the ADR-002 spike's form |

**The census's first test is rung 1 itself.** Its answer is known by hand (G.2): one class, one
site, one object per iteration, dead before its home activation returns. If the census does not
reproduce that exactly, it is wrong. This is a counter checked against a known count, not a model
calibrated against what it predicts (ADR-029's lesson).

**The method** is ADR-028 L.3's on the release machine (D39): the measuring lock and the
quiet-window protocol, total CPU below 5 %, medians of 5, each table naming the commit, the binary,
the command and the conditions. **Where a percentage is compared between builds**: two layouts
(ADR-026 A.1), and five placements for a not-engaged cost (ADR-029 G.2). Rung 1 compares no builds,
so it needs neither.

### K. The shared measurements, merged, and the design-specific ones

| Row | Merged measurement | ADR-030 | ADR-030A | Size | Placed |
|---:|---|---|---|---|---|
| 1 | The ladder runner and rung 1 | new | new | S | First; committed |
| 2 | The census, per sample, by class, site and death point | P8.1 | E.2 | M | When the first rung that needs it is chosen |
| 3 | Pauses on realistic heaps, per sample, pause rows first | P8.2 | E.1 | S to M | At the large-heap rung |
| 4 | The barrier spike, every form: kind, header bit, flag, flag with inlined old value, a flag per physical access; arm64 and x86-64 | P8.3 | E.3 | S | Any time after rung 1; independent of the ladder |
| 5 | The OS fault-cost spike | P8.3b | none | S | Only on the owner's word |
| 6 | Parallel copying on a branch | P8.5 | none | S to M | After row 3 says pauses matter |
| 7 | The prototype marker on a branch | none | E.4 (WS-R0.3) | M | After rows 2 to 4 |
| 8 | The level-one prototype on a branch | P8.4 | none | L | Only if the census makes level one a candidate |
| 9 | Fragmentation, forced stops, the crossover | P8.4, B.4 | E.5 to E.7 | with its prototype | After a prototype exists |

Rows 1 to 4 are the ones the owner pays for once whatever comes next. ADR-030's P8.1 records no
class or site, and ADR-030A's E.2 does since its amendment; row 2 takes the wider form. If a
prototype is built, W3 is read as one synthetic sample among several (it is nearly level one's best
case), not as ADR-030 B.3's one real-time row.

### L. What each reading decides, and which numbers are fixed in advance

**L.1 Fixed now, and why.**

| Fixed | Why now |
|---|---|
| The sample's text, the grid (G.3), the ladder's rule of one property per rung | So that the samples cannot be chosen to suit |
| The definitions: pause, time in pauses, the death points (I.3), `dead` and `retained` at line granularity with the freezes counted | They define the reading |
| The `Safe` list the census assumes, named before it runs (ADR-030's S10 a) | Otherwise the yield can be tuned afterwards |
| The method (J), and that pauses are read before share | The review's T8; a share alone cannot stop a round |
| No go/no-go on one aggregate figure | The owner's 13:20 and 13:16 |
| The spike's limit: at most 1 % on the dispatch-bound row and 5 % on the tight-loop row (ADR-030A J) | A reading of this kind exists: ADR-002's 2.2 to 2.4 % and +28 % |
| The not-engaged method (five placements) and a proposed tolerance of 1 % | Both records; WS-P7.2 showed what layout alone does. The value is the owner's |
| No model that needs calibrating | ADR-029 |

**L.2 Set by the owner after reading, and how they cannot be chosen to suit.** Which samples count;
the pause number for each; the share; a floor for `dead` and a ceiling for `retained`; the memory
limit; the forced-stop rate; capture time. No reading of these kinds exists, so a number today would
be arbitrary. ADR-030's 70 % and 30 % and ADR-030A's 10 ms, 8 %, 3 % and 100 µs stand as proposals
only. **The rule: a number is set after a reading of its kind exists and before the reading it
judges exists, and is recorded in the roadmap's decision table with its date.** The numbers for a
rung are set after the rung before it, and each is applied per sample: the outcome is a statement of
which samples pass.

**L.3 Each record's single-figure gates, replaced.** ADR-030's B.3 required `dead` at 70 % on four
workloads at once, and read real time on W3, and fragmentation and `y` on W8 alone. ADR-030A's E.1
reads per family, its E.3 is a pass or fail per platform (kept: L.1), and its E.6 and E.2 have been
amended to per-sample readings. Those gates are read here as per-sample statements, and neither
record's outcome table applies as written.

**L.4 A reading between numbers is not "close enough"**; the owner may decide otherwise with the
readings before them.

### M. The honest limits

A micro-sample says little about a real program. Rung 1 has one allocating site, one context, no
survivors but the image, no escape and no reference store. It **can** check the instruments, show
what a pause costs and what sets its frequency, separate the threshold from the collector, and bound
the most any design could save on that sample. It **cannot** say anything about level two's yield,
fragmentation, a barrier's cost, escapes, parallel allocation or a base. It favours copying by
construction, and it favours level one by construction as well. Later rungs each lift one of those
limits. Even rung 9 is the corpus's code, which may not resemble the programs the owner has in mind.

### N. Slices, order, off-ramps

| Slice | What | Size | Depends on | Committed |
|---|---|---|---|---|
| **WS-P8.0** | `gc_costs --only ladder`, rung 1's grid, the disassembly check of G.2; its `RESULTS.md` section | S | This record merged | **Yes** |
| Rung slices | Each next rung's samples in `ladder` | S each | The owner's choice after the last | On the owner's word |
| WS-P8.1 | The census (K row 2), rung 1 as its test | M | The first rung needing it | On the owner's word |
| WS-P8.2 | Realistic heaps (K row 3) | S to M | The large-heap rung | On the owner's word |
| WS-P8.3 | The barrier spike (K row 4) | S | Any time after rung 1 | On the owner's word |
| WS-P8.3b | OS fault cost | S | The owner's word | Optional |
| WS-P8.5 | Parallel copying (K row 6) | S to M | K row 3 | On the owner's word |
| WS-R0.3 | The prototype marker (K row 7) | M | K rows 2 to 4 | On the owner's word |
| WS-P8.4 | The level-one prototype (K row 8) | L | The census | On the owner's word |
| A design review | The composition, if E reaches it | S to M | E step 5 | On the owner's word |

Every prototype stays on a branch and never merges. **Off-ramps**: after rung 1 and after any later
rung the owner may stop or change course, and every rung leaves the product as it is. After K row 3:
stop, or the threshold rule alone. After K row 6: parallel copying alone. After the census:
ADR-030A, or level one's prototype. Nothing here changes the runtime: no flag, no barrier, no
layout.

### O. The machines

| When | Machine | Why | How long |
|---|---|---|---|
| WS-P8.0, and the ladder's rungs | The release machine | D39 binds there; under the measuring lock | Rung 1 under an hour, one hold; the slice's smoke run confirms |
| WS-P8.3 | The owner's Windows machine | The spike on x86-64 (a binary run, no build); told a day ahead | About 30 minutes to an hour |
| Rung 1 again, if the owner wants it | The owner's Windows machine | The allocation path differs there (ADR-027) | About an hour; told a day ahead |
| With a prototype | The owner's Windows machine by `start /affinity`, the owner's Linux machine by `taskset` | Low-core rows; the release machine cannot pin threads | About 2 hours each; told a day ahead |

### P. The documents

This slice: this record, an index row in `docs/adr/README.md`, a pointer in the collector's bullet
of `docs/roadmap.md`. At its merge, the integrator: `docs/engine-plan.md` section 6's R0 row and the
decision table. WS-P8.0: its `RESULTS.md` section. Every later slice its usual entries.

## Consequences

- The owner pays once for what any outcome needs: a first reading, then a census, realistic pauses
  and one spike, each only when a rung calls for it.
- The base stays open until numbers exist. ADR-030 and ADR-030A stay as they are; their stop rules
  are read per sample here.
- The first result is modest by design: how much a collector could save on the simplest program,
  and what today's threshold rule contributes.
- The composition stays unreviewed until the evidence reaches it.

## Open questions (defaults apply until decided; all the owner's)

1. **Rung 1's grid** (G.3), including the control and no second form of the loop. Default: as
   written.
2. **Is the two-level shape binding whatever the census says?** Default: no, as D85 chooses no base.
   If it binds, E's step 4 cannot end in ADR-030A alone.
3. **Would parallel copying alone ever be an acceptable end**, a shorter stop in place of none?
   Default: only if the owner says so when E reaches it.
4. **The OS fault-cost spike (P8.3b)**: keep? Default: not until the barrier spike has read.
5. **The owner's machines**: as in O. Default: the Windows machine for the spike only, told a day
   ahead.

After rung 1, and after each rung: which rung next, which samples count, and the numbers (L.2).
