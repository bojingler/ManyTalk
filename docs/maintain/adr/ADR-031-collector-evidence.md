# ADR-031: The concurrent collector's synthesis: what ADR-030 and ADR-030A have in common, which reading decides each difference, and one shared evidence round whose first code sample is the administrator's buffer loop

Status: Accepted as built (2026-11-17, the administrator's decision D111, at release 0.4.0; proposed
2026-11-10). Written by the administrator's decision D85 ("Yes, have an agent make a synthesis and
have it reviewed."). An independent review has been applied ("Review and revision", at the end).
Documents only; no code changed. This record is not a third design: it takes
[ADR-030](ADR-030-concurrent-collector.md) (parked by D84) and
[ADR-030A](ADR-030A-concurrent-marking.md) (Proposed) as they stand on main 39442f3f, and it chooses
no base. Date: 2026-11-10. Spec: §29, §29.1, §34.4. ADR-002, -012, -023, -026, -028, -029; roadmap
decisions D31, D39, D75, D81 to D85; [the engine plan](../archive/engine-plan.md).

## Context

**The administrator's words for this step, verbatim (D85).** On the code samples: "we should first
try something simple, like" the loop of G.1 "and vary the buffer size." On a context never being
interrupted but captured at its next park: "yes, that is true." Earlier the same day: "I would
expect that most garbage is coming from intermediate objects and the code sample will have more
impact than anything else." And, on movability: "This depends much on what is going on in the
Context and cannot be judged by a simple A/B test." And, at 13:51: "We may need to introduce a heap
size limit (CLI) to effectively test the collector." (J.2.) The standing words on the collector are
quoted in both records and are not repeated here.

**The asymmetry of the two records.** ADR-030 was written from the administrator's two-level shape
and parked before the administrator's inputs of 12:05, 12:34 and 12:58 (forwarding and load
barriers, their cost, a context captured at its next park). ADR-030A was free to use one level and
has those inputs. A difference that exists only for that reason is marked below and treated as what
the other design could take over. ADR-030 had three review passes and an integrator's check;
ADR-030A one review, a re-check and its later amendments. **The composition of the two (level one in
front of ADR-030A's marking) has been reviewed by no one as a design**, and is treated here only as
far as the evidence needs it.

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
committed, with the small slice it needs (J.2). Each later rung is chosen by the administrator after
reading the one before.**

### B. What is common, whichever base is taken

Each row was checked against both records' current text.

| # | Common | ADR-030 | ADR-030A |
|---|---|---|---|
| 1 | Two collectors in one binary, `--gc=stw\|concurrent\|auto`, chosen once at start-up, `stw` the default until the numbers | H.1, H.4 | R, X |
| 2 | The existing collector stays: the reference executor's always (`--reference --gc=concurrent` refused), image save (a forced collection first), machines below the crossover | F.3, H.3, I.6, P | I.10, L.4, Q |
| 3 | The forced collection is the existing collector and the only stop the collector causes; it abandons a running cycle; the runtime's own rounds are unchanged | A.2, F.2, G | D.5, E.5, E.6 |
| 4 | Marking moves nothing and the global space is reclaimed in place: mark-region, lines and holes, a TLAB's limit the end of a hole, both semispace reservations kept. ADR-030's one exception is level one's compaction of a context's own objects on hold (D.6) | I.1, I.2 | E.3, G, L.2 |
| 5 | Marks in the collector's own side tables; no header bit for marking; image format 1, bytecode 2 | I.3, K.1 | B, M |
| 6 | Snapshot at the beginning over everything the marker traces (in ADR-030 the global space and escaped objects, plain level-one objects being outside it), per-worker arrival, what dies during a cycle waits for the next | E.1, E.2 | C |
| 7 | Allocation black only after the worker's own capture, coloured per hole or grant, never per object | E.2 step 1 | E.3 |
| 8 | Roots read without writing back; a per-process stamp or epoch so that nobody is missed; idle workers answered for by compare-and-swap; collector threads are `WorkerSlot`s, stoppable by a round | E.2, E.5, L.1 | D.1 to D.6 |
| 9 | References held in Rust memory become a typed field that a scan must take (`RootOop`, `Held`), converted by a compile-breaking slice | E.2 step 4 | F.4 |
| 10 | Marking is declared complete only with roots, queues and barrier records accounted for, across a final flush | E.2 step 6 | H |
| 11 | The weak contract of ADR-023 A.4 is kept; weak slots ordinary in marking; ephemeron fixpoint; idle actors and the tag census settled by an ordinary cycle | N | O |
| 12 | Attempts' chunks labelled, not reclaimed before the attempt ends, `discarded` state handled explicitly; deferred references never followed; Level 0 under the new collector is a later stage | M | N, W |
| 13 | A model check with seeded defects, a race stress mode, a heap verifier, an independent review that stops a merge | O | P |
| 14 | The not-engaged cost is measured at five placements against the administrator's tolerance, never claimed from a listing | J.4, R | S, V |
| 15 | The crossover in cores is measured, not assumed; the user can override; low-core rows by affinity on the administrator's other machines | B.4, H.2 | J row E.5, R |
| 16 | The test forms under the administrator's word: the reference executor exercises the old collector throughout; the release gate covers both once | X.2 | W |

**Row 2 amended (slice WS-R1P.1, 2026-11-12; ADR-032 C.3, the administrator's decision D94 question
2).** D93 chose parallel copying alone and parked both concurrent designs, so no second collector
exists to refuse. The existing collector's copy is now parallel under both executors: the reference
executor's collection copies with the heap's copy threads, its collection points kept per seed by
exact counts (the threshold, the TLAB size and the diagnostics read the words the copy copied), so
the gates' reference seeds and checkpoint traces repeat at any thread count (ADR-032's notes of
slice WS-R1P.1). The image's save and load copy at one thread.

**Roots at each worker's own boundary** are now common too: the administrator's "yes, that is true"
(D85) answers ADR-030's question 3 and ADR-030A's question 1 alike. A worker does its part at a
boundary it reaches anyway, and no context is interrupted from outside. ADR-030A already works this
way (D.3); ADR-030 can (its stamp already scans at park, pick-up and quantum end), by moving its
handshake bits from the attention poll to `run_for`'s entry, which every run of a process passes
(`run_quanta` in `crates/mt-interp/src/executor.rs`). That is an edit, not a redesign (asymmetry).
A level-one trace is the context's own work at an allocation it reaches anyway: it pauses only that
context, and its length is read (I.4).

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
| 1 | A level per execution context | Level one (D): recycles at the budget or the domain's end, a default `Freeze` on unaudited paths | None: every object waits for a whole-heap cycle (E.3, K) | Reading: the census per sample (P8.1), then the marker's and level one's prototypes (E). Then the administrator (F) |
| 2 | The store's fast path, engaged | A kind-table test; every holder not plain level one takes the slow path always (J.3) | A per-worker flag test; slow path only during a cycle (F.6) | Reading: the barrier spike (P8.3), and the store census by holder per sample, which says how often the slow path runs |
| 3 | Not engaged | Mode twins, no added instruction in `Plain`, up to ten instantiations (J.4) | The same flag test (I.11 item 4) | Reading, late: five placements on whichever is built. ADR-030A may adopt twins |
| 4 | Rust-memory holders and the insertion half | Shaded on put and removal, hybrid shading for the whole cycle (E.2) | Scanned between Arm and capture; insertion half only until capture (C.3, D.3) | Review. ADR-030A's order removes work by argument, and ADR-030 can take it |
| 5 | Barrier-buffer exhaustion | Hands the block over and waits for an empty one (E.2 step 4) | Marks directly, never waits (F.5) | Review. ADR-030A's is the safer inside `NoAllocZone` |
| 6 | The weak read | Pending slot state `R†`, no wait on either side (N.1) | One verdict at `Settled`, a read retries through Closing; a corpus change, layout 11 (O.3) | Review, with the census's count of weak reads per sample |
| 7 | Compaction | Level one's own, per context, on hold (D.6) | Section I, concurrent, with a flag test on every physical access, built only on E.6's reading | Reading over a whole run, per sample and by context state, once a prototype exists (K row 10) |
| 8 | Line size and block | 128 bytes, the census choosing among 64 to 256 (I.2) | 256 bytes, 256 KiB blocks (terms) | Reading: free lines at each size per sample |
| 9 | Parallel copying as a comparison | Yes (P8.5) | No such row | Reading: P8.5 joins the shared round |

The five parts of ADR-030A that ADR-030 could take over whichever way E ends: the physical-store
layer (F.1), handshakes at quantum entry (D.3), holders between Arm and capture (D.3), the
termination counter (H.2) and the claim-based line map (G). Item 5 of C goes with them.

### E. From the numbers to a base

The readings are per named sample; "counted" means a sample recorded as counting before its reading
(L.2). **E is the order of decisions, not of measurements**: a reading may exist earlier (the census
will), but a decision waits for its reading on every counted sample and for the decision before it.

| Outcome | What it is | Status as a design |
|---|---|---|
| **Stop** | Today's collector stays; the numbers are recorded | Nothing to design |
| **The threshold rule alone** | Today's collector with a larger or fixed heap: a changed rule or `--heap-limit` (J.2; `--heap-fixed` since ADR-032 E.8) | A small slice if reached |
| **Parallel copying alone** | ADR-030 off-ramp 1: a parallel `scan_all`, no barrier | Sketched (WS-R1P) |
| **ADR-030A** | One level, first build without the compactor | Reviewed |
| **ADR-030A, level one later** | The above, with level one added as a later stage | Composition neither designed nor reviewed |
| **ADR-030 with the five parts** | Two levels, level one built first | Parts reviewed separately, the whole not |

1. **Pauses first (K row 3, at held heaps).** If every counted sample's pause per collection and
   time in pauses are below the administrator's numbers as the runtime stands: **stop**. If they are
   below them only at a larger held heap, and the administrator accepts the memory: **the threshold
   rule alone**.
2. **A shorter stop (K row 6).** If parallel copying brings the counted samples within the numbers
   and the administrator accepts a shorter stop in place of none: **parallel copying alone**.
3. **The barrier spike (K row 4).** It is read first, and the administrator then sets a limit per
   form, applied per sample and weighted by that sample's store rate from the census (a derived
   figure, labelled so: stores per step times cost per store). A form outside the limit on the
   counted samples closes the outcomes that need it. If no form is left, the administrator chooses
   among stop, the threshold rule and parallel copying. Nothing here stops automatically.
4. **The census, per sample, against the fixed `Safe` list (K row 2).** Level one is a **candidate**
   on a sample where most allocation is free at line granularity at its boundary, freezes counted,
   by the administrator's number. The ranking of freeze causes says what a longer list would buy; a
   longer list is a new fixed list, dated, before the next census run. **This step waits for open
   question 2**: if the two-level shape binds, the outcomes without level one close.
5. **Read the marker, and read level one too where it is a candidate.** Neither is privileged.
   (a) *The marker*: first a derived reading, labelled so: from WS-R0.3's mark rate, a sample's
   allocation rate and the free space at its held heap, the words a cycle floats. It can only rule
   a marker out (it ignores pacing and fragmentation). What it does not rule out is read on the
   running prototype WS-R0.4 (K row 8), which reads forced stops by cause, floating words and
   capture time. "Holds" means within the administrator's memory and forced-stop numbers.
   (b) *Level one*, where the census made it a candidate: the prototype P8.4 (K row 9). "Pays" means
   the administrator's numbers on its pause share and pause length.

| Census | Marker holds | Level one pays | Outcome |
|---|---|---|---|
| Not a candidate on any counted sample | yes | not read | **ADR-030A** |
| Not a candidate on any counted sample | no | not read | No base: **stop**, **the threshold rule alone** or **parallel copying alone**, the administrator's with the numbers |
| Candidate | yes | yes | Either two-level outcome: they differ in the order of building, which the evidence does not settle (the administrator's) |
| Candidate | yes | no | **ADR-030A** |
| Candidate | no | yes | **ADR-030 with the five parts** |
| Candidate | no | no | As the second row |

**The two two-level outcomes are close to one end state with a different order of building**, and
neither is a design yet. Before either is built, the composition needs a design and then its own
review. As far as the evidence needs it, it would cost a kind test on every store, the whole
confinement audit (I1), a capture that traces the domain's live objects, a second party freeing
lines beside a single map, and allocation colouring that excludes level-one space. The census and
prototypes can price those; they cannot make the design sound.

### F. What the evidence cannot answer, and what is simply the administrator's

Numbers cannot decide: whether a design is sound (reviews and the model check do); the form of the
weak read; how much audit risk is acceptable; the composition's correctness.

The administrator's, whatever the numbers: whether the two-level shape binds regardless of the
census (open question 2); whether a shorter stop would ever do; which samples count; what numbers
they are held to; the default engagement. **Already answered by D85:** a context is never
interrupted from outside, and does its part at a boundary it reaches anyway.

### G. The first sample

**G.1 The sample.** As the administrator wrote it, it does not run in ManyTalk, for two reasons. A
temporary assigned inside a block must be declared `var` (ADR-012 §2), and `ByteArray` is an
immutable value here (§1.8, ADR-004), mutable bytes being `ByteBuffer`. The runnable form:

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

**G.3 The grid (fixed now).** Two grids over one sample. Grid A runs today's threshold rule; grid B
holds the heap with `--heap-limit` (J.2).

| Variable | Values | Why |
|---|---|---|
| Buffer bytes (A) | 32, 256, 1 024, 8 192, 65 536, 1 048 576 | The administrator's size; a line in ADR-030A; the smoke's; a size between; a quarter of both records' 256 KiB unit; above today's 512 KiB chunk (a dedicated chunk, large in both records) |
| Iterations (A) | 20 000, 200 000, 2 000 000 | The owner's count collects nothing at small sizes (G.4). A cell allocating over 32 GiB is left out: 15 cells remain |
| Heap limit (B) | 32, 64, 128, 512, 2 048 MiB | From about 2.5× the image to the default reservation |
| Buffer and iterations (B) | 32 and 1 024 bytes at 2 000 000; 65 536 bytes at 200 000 | Three allocation rates; 15 cells |
| Executor (A, B) | reference; parallel at 1, 2, 4, 8, 15 workers | As the administrator asked (one context runs: G.5) |
| Control (A) | The same loop allocating one buffer before it | Separates the loop's own time from allocation |

**What the heap axis shows that the buffer and iteration axes cannot.** Those two change only the
volume allocated. Held heaps show, with everything else fixed: that a pause does not depend on the
heap's size; how the frequency follows volume ÷ (limit − live); time in pauses as a function of the
heap alone, which is what the outcome "the threshold rule alone" reads; the mutator's own time
against heap size (elapsed less pauses: pages first touched, cache and TLB, which the rule
confounds); and the worker count alone at one heap (G.5).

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

**G.5 What it already suggests, to be measured properly.** At the administrator's size and count
nothing is collected at all. A pause is about 3.5 ms whatever the buffer size, because a copying
collector's cost is what survives (the image) and dead buffers cost nothing; the buffer's size sets
only how often a pause comes.

**The two executors differ because of the threshold rule, not the collector.** After a load the
threshold is twice the image, 25 MiB (12.5 MiB free), and `gc.rs`'s rule grows it only under `busy`
(more than one worker, and `ran < pause × 8`, about 28 ms), to `min(2 × capacity, initial_words ×
workers)`. By arithmetic, that matches the smoke within chunk waste: 2 000 000 × 1 040 bytes ÷ 12.5
MiB is 158 collections. Low-rate cells are never `busy`; two workers allow 16 MiB, below 25, so no
growth; 15 workers allow 120 MiB. It also sits on an edge: `used × 2` equals the capacity after a
load, and one more copy chunk of survivors doubles the threshold. Since one context runs, grid A's
worker axis has three separate contrasts: **reference against parallel at 1** (the executor alone);
**1 against 2 workers** (workers alone, no threshold change); **4 and up on fast cells** (the
threshold). Grid B holds the threshold, so its worker axis is workers alone. Neither record weighs
this lever; a comparison of designs must hold it equal or report it.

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

Only rung 1 is committed. **Rungs do not accumulate**: each is rung 1 plus **one** property, except
where a property needs another, named in the row. This is the order proposed; the administrator
chooses each next rung after reading the one before, and may skip or reorder.

| Rung | The one property added | What it would separate |
|---:|---|---|
| 1 | The administrator's loop (G): allocation and immediate death | The ceiling, the threshold's effect, what the collector to beat costs |
| 2 | One reference store per iteration, into an old holder | The first thing a barrier sees. ADR-030: the buffer escapes, its closure walked; ADR-030A: a flag test and, in a cycle, a record |
| 3 | Survivors over a sliding window of buffers (uses rung 2's store) | Copying pays for survivors; lines are pinned; the first fragmentation |
| 4 | Real blocks: a frame that creates a block, `Context`s, a captured binding | Where `Context`s die; ADR-030's one exception to its global route; what pins a block in ADR-030A |
| 5 | Boxed Floats | Intermediates from a routed site, made and dropped in the using frame: the administrator's 13:20 hypothesis at its simplest |
| 6 | `collect:` results | Intermediates through sends and block activations |
| 7 | String building | Intermediates a non-routed primitive allocates: global from birth in ADR-030 |
| 8 | Objects that escape to another process (fork, future, result) | ADR-030's freeze and escape cost; ADR-030A indifferent |
| 9 | Many contexts at once (parallel callbacks) | Allocation in parallel; the pauses' serial fraction; the first honest worker counts |
| 10 | Churn over a large retained heap, at held heaps | A whole-heap mark's price against pause ∝ live; ADR-030A's worst case |
| 11 | The corpus's suites and the compiler, per class and phase, and a service session | Real mixtures, read inside the mixture |

### I. What is read, per sample, never as one aggregate

**I.1 Every rung.** Elapsed, from the run. From `RuntimeDiagnostics collections`: collections, total
and maximum pause, hence time in pauses and a mean pause. Those counters have neither the threshold
nor the words allocated, and `lastLiveWords` is `to.top()` (a whole number of copy chunks: 1 638 400
is 25 × 65 536, which would hide a small window at rung 3). So the measuring feature `gc-log` (J)
adds, per collection: its cause, its pause, the words used at its start (so the words allocated
since the last), the words exactly copied, `to.top()` and the threshold after it. Across samples:
the spread and the worst, never a mean alone.

**I.2 From the census (when a rung needs it, K).** Per allocation: class, site (method and bytecode
position, or primitive), words, ADR-030's route, and the death point (I.3). Per reference store: the
holder's and the value's kind, as ADR-030's store census has it. Freeze causes ranked by primitive,
with the words each retained. Weak reads counted. Free space at lines of 64, 128 and 256 bytes.

**I.3 The death point: three axes, fixed before the census runs.** ADR-030's bucket "dies with its
allocating activation" (the administrator's 11:19), taken literally, is empty for anything made by
`new`: `new:` returns what it allocates, so the object leaves its allocating activation at once. So
the census records an object's **home activation**, the oldest frame it has been returned to, and
reads three independent axes, on each of which every object counts once:

- **Against its home activation:** unreachable when it returns, or not. Reclamation at return would
  take everything unreachable then, what died earlier as well, which is the administrator's 11:19
  case. Rung 1's buffers are unreachable long before it.
- **At a level-one boundary** (64 KiB, 256 KiB, 1 MiB of the domain's allocation, and its end): free
  at line granularity, or not. This axis is `dead`; rung 1's buffers count here too.
- **By escape and by age:** never left the domain, escaped (naming the channel) or frozen (naming
  the primitive), which gives `retained`; and how many simulated cycles it survived.

*Method.* The second and third axes are real traces at those boundaries, ADR-030's P8.1. Exact death
per return needs reachability at every return (general knowledge: Merlin-style tracing), beyond size
M. So the first axis reads **a lower bound, labelled so**: objects that a store-and-hand-over hook
shows never left their home activation, which are certainly unreachable at its return. An exact
reading is a later upgrade (size L), only if the bound proves inconclusive. The administrator's
expectation that most garbage is intermediates is **a hypothesis these test**, sample by sample;
nothing on record measures it. WS-P8.1 states the rule for "left its home" before its first run.

**I.4 Design-specific, only with a prototype.** Level one: pause length, re-traced words, waste.
Marker: cycle length, the marker's CPU, floating words per cycle, capture time, forced stops by
cause. Compaction, over a whole run and per sample: how much fragmented space was selectable and
what pinned the rest, by the state of the context holding it (running, parked, lent, in an attempt),
as ADR-030A's E.6 now reads it, the administrator's 13:16 being why.

### J. The instruments

**J.1 What exists and what is new.**

| Instrument | State | Note |
|---|---|---|
| `RuntimeDiagnostics collections` | exists | `{ count. totalMillis. maxMillis. lastLiveWords. lastRootsVisited }`: not enough alone (I.1) |
| `gc_costs` | exists | Sections `heap`, `roots`, `rate`, `serial`, `burst`, `soak`. WS-P8.0 adds `ladder` |
| Measuring features | precedents | `barrier-stats`, `level0-stats`, `level0-bound` (ADR-029 A.2): never shipped, linted by `scripts/check.sh`, the default text byte-equal (ADR-029 H.3) |
| `--heap-limit` | new (S; WS-K15) | J.2. A runtime option, owner-visible |
| `gc-log` | new (S; in WS-P8.0) | I.1's per-collection records, nothing per allocation; never shipped. Elapsed and totals are read from the shipped binary, the log's runs being separate |
| `gc-census` | new (M) | Per allocation and store (I.2, I.3); never shipped. **Timing is never read from it** |
| Barrier spikes | new (S) | `spikes/`, compiled shape, `black_box`, the ADR-002 spike's form |

**J.2 The heap limit (the administrator, 13:51; slice WS-K15, size S, before rung 1).** Today no
option reaches `HeapConfig`.

- **Form.** A runtime option `--heap-limit SIZE`, for `run`, `test`, `serve` and `verify
  --fixpoint`, before or after the command as `--zeroed-semispaces` is, under both executors. `SIZE`
  is a positive integer with `K`, `M` or `G` (powers of 1 024): `64M`, `2G`. A bare number, another
  unit, zero, a missing value, or a size whose reservation (below) would not fit `SPACE_STRIDE`, so
  32 GiB or more, is a usage error, exit 2. So is a limit below what the image needs, reported at
  open with the image's size.
- **What it limits: the initial threshold and the allocation bound together.** Allocation may occupy
  at most `SIZE` of a semispace; the threshold starts at `SIZE` and stays there. It is **not** the
  reservation, which becomes twice `SIZE`, because a copy's chunk tails may exceed the live data and
  `gc.rs` treats a to-space that cannot hold them as a panic (`acquire(...).expect("to-space holds
  at most the live data plus chunk tails")`). It is not a target live size, which is the sample's
  business. A limit on the reservation alone would leave the threshold rule free below it; a
  threshold alone would bound nothing. In `HeapConfig`: a new `limit_words: Option<usize>`, read
  where `reserve_after_collecting` and the threshold rule read `max_words`, with `initial_words` set
  to the limit; the load path, whose threshold today is `max(capacity, top × 2)`, takes it too.
- **At the limit.** A request that does not fit under the limit leads today's collection, the forced
  collection of both records. If it still does not fit: `AllocError::OutOfMemory`, and from there
  the two cases of today's code, which the limit makes reachable at a chosen size and to which it
  adds nothing (amended at WS-K15, the integrator's ruling). **Under a selected allocation lease**:
  `AllocFault::HeapExhausted`, and the send signals `ResourceExhausted` (ADR-018 C.6), with
  settlement and rollback still progressing without general allocation (§27.6.8). **In plain
  code** — a primitive outside a lease, or a bytecode's own allocation such as a block closure —:
  the fatal `VmError::Allocation(OutOfMemory)`, exit status 1 with the existing message, never a
  panic. A run's failure does not change meaning because a limit was given.
  *Amended 2026-12-17 (the administrator's decision of 2026-12-17, D199; slice WS-K96; ADR-011
  C.3):* three cases. In plain code the fatal error ends the main process — the host's, the
  command's —, as before; **in any other process** — a Task, a `future`, a scope's fork, an
  invocation, an actor's turn — it ends that process, reported on the session's reporter, and its
  creator meets `ResourceExhausted` where it observes it (a typed description made at the first
  observation): the class a lease's refusal signals, though under a lease the allocating process
  meets it first and may handle it itself.
- **The threshold rule.** Under the option every branch of the rule leaves the threshold at the
  limit, since `target.min(limit).max(capacity)` is the limit: `busy` and the worker count have no
  effect, so a cell is held at a chosen heap and worker count. Without it the rule runs as today.
- **The default stays today's, byte for byte in behaviour.** Without the option `limit_words` is
  `None` and every value of `HeapConfig` is today's; only the allocator's slow path, the end of a
  collection, the load and the CLI change. Shown by a unit test that the options' `heap_config()`
  equals `HeapConfig::default()`, the gates' reference seeds and traces unchanged, and the guard
  rows at two layouts as for any change to a shipped binary. A listing proves nothing here
  (ADR-030A's fact 11).
- **Tests.** Parsing and each usage error, before and after the command; the threshold held across
  collections at 1 and 15 workers, `busy` or not; a limit reached under a lease giving
  `ResourceExhausted`, and in plain code, inside an attempt and for a bytecode allocation the
  existing fatal error, neither a panic (amended at WS-K15); a settlement inside the limit still
  progressing (§27.6.8); a collection with live data near the limit and adversarial chunk tails
  completing; a limit below the image.
- **Documents.** The CLI's usage text; `docs/learn/getting-started.md` beside the runtime options;
  `docs/maintain/development.md`'s `manytalk run` row; rustdoc of `HeapConfig`; `CHANGELOG.md`.

*Amended 2026-11-12 (ADR-032 E.8, E.9; slice WS-R1P.3; the administrator's decisions D92 and D94):*
`--heap-limit SIZE` is now the heap's **ceiling**, its memory over both semispaces, the heap rule
(ADR-032 E.2) adapting the threshold below half of it, a quarter of physical memory by default,
any size below 4 096 GiB (`SPACE_STRIDE` is 2⁴² since then); the hold this section describes is
**`--heap-fixed SIZE`** (`HeapConfig::fixed_words`, `HeapConfig::limit_words` gone), with one
change: the threshold is held as a budget of SIZE less the live words above the copy's top, and
out of memory falls when the live words and the words carved since reach SIZE, so its
collections fall at the same words at any copy-thread count (ADR-032 C.3, the review's M3). A
SIZE below 2 048 GiB (its reservation twice it); both options together are a usage error; the
study's records read `--heap-limit X` as `--heap-fixed X`, and `gc_costs`' grids B pass
`--heap-fixed`. "The default stays today's" no longer holds: the default is ADR-032's rule under
its ceiling.

**J.3 The census's first test is rung 1 itself.** Its answer is known by hand (G.2): one class, one
site, one object per iteration, free at the first boundary, never left its home activation. If the
census does not reproduce that exactly, it is wrong. This is a counter checked against a known
count, not a model calibrated against what it predicts (ADR-029's lesson).

**J.4 The method** is ADR-028 L.3's on the release machine (D39): the measuring lock and the
quiet-window protocol, total CPU below 5 %, medians of 5, each table naming the commit, the binary,
the command and the conditions. **Where a percentage is compared between builds**: two layouts
(ADR-026 A.1), and five placements for a not-engaged cost (ADR-029 G.2). Rung 1 compares no builds,
so it needs neither.

### K. The shared measurements, merged, and the design-specific ones

| Row | Merged measurement | ADR-030 | ADR-030A | Size | Placed |
|---:|---|---|---|---|---|
| 0 | The heap limit (J.2) | new | new | S | First; committed |
| 1 | The ladder runner, `gc-log` and rung 1 | new | new | S | After row 0; committed |
| 2 | The census, per sample, by class, site and the axes of I.3 | P8.1 | E.2 | M | When the first rung needing it is chosen; decided at E step 4 |
| 3 | Pauses on realistic heaps, per sample, at held heaps, pause rows first | P8.2 | E.1 | S to M | At the large-heap rung, or on the samples the administrator counts; decided at E step 1 |
| 4 | The barrier spike, every form: kind, header bit, flag, flag with inlined old value, a flag per physical access; arm64 and x86-64 | P8.3 | E.3 | S | Any time after rung 1; decided at E step 3 |
| 5 | The OS fault-cost spike | P8.3b | none | S | With row 4. It stands by the ruling on S12 unless the owner drops it |
| 6 | Parallel copying on a branch | P8.5 | none | S to M | After row 3 |
| 7 | The marker's rates on a branch, over a saved heap and a running one | none | E.4 (WS-R0.3) | M | After rows 2 to 4 |
| 8 | The running marker on a branch: flag barrier, handshakes and captures, coordinator and claim sweep, the forced collection behind it, `Plain` only | none | E.5 to E.7 (WS-R0.4, new) | L | E step 5 (a), where row 7's derived reading does not rule it out |
| 9 | The level-one prototype on a branch | P8.4 | none | L | E step 5 (b), where the census makes level one a candidate |
| 10 | Fragmentation per sample over a run, the crossover in cores | P8.4, B.4 | E.5, E.6 | with rows 8 and 9 | With those prototypes |

Rows 0 to 4 are the ones the owner pays for once whatever comes next. Rows 8 and 9 are the same size
on purpose: where level one is a candidate both are read. ADR-030's P8.1 records no class or site,
and ADR-030A's E.2 does since its amendment; row 2 takes the wider form. If a prototype is built, W3
is read as one synthetic sample among several (it is nearly level one's best case), not as ADR-030
B.3's one real-time row.

*Note (slice WS-Z2, 2026-11-18; ADR-033 D.3):* row 4's spike gained zoning's rows, parts z and s
of `spikes/gc-barrier`: the generational filter of ADR-033 B.3 in its states, the record of B.4
through the thread-local (one word and two, with and without the one-entry filter), the context in
a register (B.7), the conditional, checked and unconditional card marks, the combined site (B.6),
the hand-in alone, and k threads storing into neighbouring holders; on arm64 and x86-64. The rows
and the costs ADR-033 D.1 reads are in the spike's `RESULTS.md` section 12 and `zcosts.tsv`, the
notes at the end of ADR-033.

### L. What each reading decides, and which numbers are fixed in advance

**L.1 Fixed now, and why.**

| Fixed | Why now |
|---|---|
| The sample's text, both grids (G.3), the ladder's rule of one property per rung | So that the samples cannot be chosen to suit |
| A sample's status is recorded before its reading (L.2) | So that which samples count cannot be chosen to suit |
| The definitions: pause, time in pauses, the axes of I.3, `dead` and `retained` at line granularity with the freezes counted | They define the reading |
| The `Safe` list the census assumes, named before it runs (ADR-030's S10 a) | Otherwise the yield can be tuned afterwards |
| The method (J.4), and that pauses are read before share | The review's T8; a share alone cannot stop a round |
| No go/no-go on one aggregate figure | The administrator's 13:20 and 13:16 |
| The not-engaged method (five placements) and a proposed tolerance of 1 % | Both records; WS-P7.2 showed what layout alone does. The value is the administrator's |
| No model that needs calibrating | ADR-029 |

**L.2 Set by the administrator after reading, and how they cannot be chosen to suit.** The pause
number for each counted sample; the share; a floor for `dead` and a ceiling for `retained`; the
memory limit; the forced-stop rate; capture time; **the barrier spike's limit**, read first and
weighted per sample (E step 3). No reading of these kinds exists on the costs that matter, so a
number today would be arbitrary: ADR-002's 2.2 to 2.4 % and +28 % read another barrier under an
interpreter. ADR-030's 70 % and 30 %, its 3 % and 5 %, and ADR-030A's 10 ms, 8 %, 3 %, 100 µs, 1 %
and 5 % stand as proposals only.

**The rules.** A number is set after a reading of its kind exists and before the reading it judges
exists, recorded in the roadmap's decision table with its date. **A sample's status, counted or not,
is recorded the same way before its reading**: a status changed later keeps both readings and says
why. The numbers for a rung are set after the rung before it, and each applies per sample: the
outcome is a statement of which samples pass.

**L.3 Each record's single-figure gates, replaced.** ADR-030's B.3 required `dead` at 70 % on four
workloads at once, and read real time on W3, and fragmentation and `y` on W8 alone. ADR-030A's E.1
reads per family, its E.3 is a pass or fail per platform (here read first and set by the
administrator), and its E.6 and E.2 have been amended to per-sample readings. Those gates are read
here as per-sample statements, and neither record's outcome table applies as written.

**L.4 A reading between numbers is not "close enough"**; the administrator may decide otherwise with
the readings before them.

### M. The honest limits

A micro-sample says little about a real program. Rung 1 has one allocating site, one context, no
survivors but the image, no escape and no reference store. It **can** check the instruments, show
what a pause costs and what sets its frequency, separate the threshold from the collector, and bound
the most any design could save on that sample. It **cannot** say anything about level two's yield,
fragmentation, a barrier's cost, escapes, parallel allocation or a base. It favours copying by
construction, and it favours level one by construction as well. Later rungs each lift one of those
limits. Even rung 11 is the corpus's code, which may not resemble the programs the administrator has
in mind.

### N. Slices, order, off-ramps

| Slice | What | Size | Depends on | Committed |
|---|---|---|---|---|
| **WS-K15** | `--heap-limit` (J.2) | S | This record merged | **Yes** |
| **WS-P8.0** | `gc_costs --only ladder`, `gc-log`, rung 1's grids, the disassembly check of G.2; its `RESULTS.md` section | S | WS-K15 | **Yes** |
| Rung slices | Each next rung's samples in `ladder` | S each | The administrator's choice after the last | On the administrator's word |
| WS-P8.1 | The census (K row 2), rung 1 as its test | M | The first rung needing it | On the administrator's word |
| WS-P8.2 | Realistic heaps (K row 3) | S to M | The large-heap rung | On the administrator's word |
| WS-P8.3, WS-P8.3b | The barrier spike and the OS fault spike (K rows 4, 5) | S each | Any time after rung 1 | On the administrator's word |
| WS-P8.5 | Parallel copying (K row 6) | S to M | K row 3 | On the administrator's word |
| WS-R0.3 | The marker's rates (K row 7) | M | K rows 2 to 4 | On the administrator's word |
| WS-R0.4 | The running marker (K row 8) | L | E step 5 (a) | On the administrator's word |
| WS-P8.4 | The level-one prototype (K row 9) | L | E step 5 (b) | On the administrator's word |
| The composition | A design and then its review, if E reaches it | Not estimated: no design exists | E's last table | On the administrator's word |

Every prototype stays on a branch and never merges. **Off-ramps**: after rung 1 and after any later
rung the administrator may stop or change course, and every rung leaves the product as it is. Then
E's outcomes, in its order: stop or the threshold rule alone after K row 3; parallel copying alone
after K row 6; after step 5 the last table. Only WS-K15 changes the shipped runtime, by one option;
nothing here adds a barrier or changes a layout.

### O. The machines

| When | Machine | Why | How long |
|---|---|---|---|
| WS-P8.0, and the ladder's rungs | The release machine | D39 binds there; under the measuring lock | Rung 1's two grids, two holds of under an hour each; the slice's smoke run confirms |
| WS-P8.3, WS-P8.3b | The administrator's Windows machine, and the administrator's Linux machine for the fault cost | The spikes on x86-64 and the OS fault paths (binary runs, no build); told a day ahead | About 30 minutes to an hour each |
| Rung 1 again, if the administrator wants it | The administrator's Windows machine | The allocation path differs there (ADR-027) | About an hour; told a day ahead |
| With a prototype | The administrator's Windows machine by `start /affinity`, the administrator's Linux machine by `taskset` | Low-core rows; the release machine cannot pin threads | About 2 hours each; told a day ahead |

### P. The documents

This record's slice: this record, an index row in `docs/maintain/adr/README.md`, a pointer in the collector's
bullet of `docs/maintain/roadmap.md`. At its merge, the integrator: `docs/maintain/archive/engine-plan.md` section 6's R0 row
and the decision table. WS-K15: J.2's list. WS-P8.0: its `RESULTS.md` section. Every later slice its
usual entries.

## Consequences

- The owner pays once for what any outcome needs: a first reading, then a census, realistic pauses
  and one spike, each only when a rung calls for it.
- The base stays open until numbers exist. ADR-030 and ADR-030A stay as they are; their stop rules
  are read per sample here.
- The first result is modest by design: how much a collector could save on the simplest program,
  and what today's threshold rule contributes.
- The composition stays undesigned and unreviewed until the evidence reaches it.
- The one change to the shipped runtime is an owner-visible option, `--heap-limit`, off by default.

## Open questions (defaults apply until decided; all the administrator's)

1. **Rung 1's two grids** (G.3), including the heap axis, the control and no second form of the
   loop; and the form of the limit (J.2). Default: as written.
2. **Is the two-level shape binding whatever the census says?** ("The collector is two level", the
   administrator's 10:01; D84 parked that design and D85 chooses no base.) No default: while it is
   unanswered, E's step 4 waits. If it binds, the outcomes without level one close.
3. **Would parallel copying alone, or a larger heap alone, ever be an acceptable end**, a shorter or
   rarer stop in place of none? Default: only if the administrator says so when E reaches it.
4. **The OS fault-cost spike (P8.3b)** stands by the ruling on S12, the administrator wanting the
   decoupling complete. Default: it stays, unless the owner drops it.
5. **The administrator's machines**: as in O. Default: the Windows machine for the spikes, the Linux
   machine for the fault cost, told a day ahead.

After rung 1, and after each rung: which rung next, which samples count, and the numbers (L.2).

## Review and revision (2026-11-10)

An independent review of the first version (commit 27d05595) found three blocking, five major and
four minor findings, all accepted. Disposition: U1, WS-R0.3 kept for rates, the running marker
WS-R0.4 added at size L, and a derived reading labelled as ruling out only (E step 5, K). U2, the
administrator's `--heap-limit` (J.2) and a sixth outcome. U3, E as an order of decisions agreeing
with K and N, both prototypes read where level one is a candidate, and the branch where the marker
does not hold. U4, the spike read first and its limit the administrator's (E step 3, L). U5, a
sample's status before its reading, and the fixed `Safe` list (L, E step 4). U6, I.3's three axes
and a lower bound. U7, `gc-log` (I.1). U8, G.5's contrasts. U9, rungs split and not accumulating.
U10, B rows 4 and 6. U11, the composition unsized. U12, question 2 holds step 4, D85's answer
stated, the fault spike kept.

## Implementation notes of slice WS-K15 (ADR-031 J.2, 2026-11-10)

**What was built.** `--heap-limit SIZE` for `run`, `test`, `serve` and `verify --fixpoint`, before
or after the command, under both executors (`cli::parse_heap_limit`,
`RuntimeOptions::heap_limit_words`).
`HeapConfig::limit_words: Option<usize>`, `None` by default, and `HeapConfig::limited(words)`:
the limit, `initial_words` at it, `max_words` twice it. `SharedHeap::allocation_bound`, the limit
or else the reservation, is what `reserve_after_collecting` and the threshold rule read. The rule
moved unchanged into `SharedHeap::threshold_after`, where a test reaches every branch.

**The form.** `SIZE` is a positive integer of digits with `K`, `M` or `G`, upper case, powers of
1 024. A bare number, another unit, zero, a missing value and 32 GiB or more are usage errors, exit
status 2. So is the option before `build`, as `--level0` is; after `build` it is an unknown option.

**The margin (the brief's point 1): neither of the two named, a third way, which the integrator
accepted.** Twice `SIZE` is not a bound. A fixed margin cannot be sized either: attempt labels are
unbounded, each may cost a whole copy chunk, and the slice's adversarial test holds 200 labels whose
chunks alone would take 409 600 words of a 131 072-word reservation. An `OutOfMemory` cannot take the panic's
place, since a copy cannot stop half way and a check before it would refuse a heap of mostly
garbage. So under a limit the copier spends its chunk tails from a budget (`Copier::tail_budget`,
`Copier::chunk_for`): it starts as the reservation less the from-space's carved words, each chunk
opened pays its tail beyond its first object, and a chunk the budget cannot pay is exactly its
object's size. The first objects are distinct objects of the from-space, so a copy carves at most
the from-space's words plus the budget, the reservation: the `.expect` is unreachable at any limit,
with no margin. The default path changes by one branch where a chunk opens, and its chunks are
today's. Negative control: with the budget made unbounded the adversarial test panics at that
`.expect`.

**The load (the brief's point 2).** The signature that changed is `Heap::load_configured(bytes,
HeapConfig)`: it was Windows' alone and is now every platform's, the one body of the load, reading
the base, reservation, initial threshold and limit from the configuration. `Heap::load_with(bytes,
base, max_words)` keeps its signature as a wrapper over it, so its callers do not change, and the
thread-local `LoadSemispaces`, which only carried the kind into `load_with`, is gone. `mt_boot`'s
`open_image_with` and `open_image_bytes_with` and the `placement` build's `open_image_with` follow,
and `Session::open_with` opens through `heap_config()` on every platform. A new test reads the
opened heap's threshold, with the limit and without one.

**A limit below the image.** `ImageError::BelowHeapLimit` carries both sizes, in two places: before
the copy, when the saved words reach the reservation, and after it, when the relocated words reach
the limit. `Session::open_with` answers `OpenError`, whose exit status is 2 for this case alone.

**`test` and `verify --fixpoint` (the brief's point 3).** Each reads the option through
`Session::open_with`. An integration test ends each command with a limit below the image, status 2
and the image's size named, and `test` also passes under a limit it fits. By hand `--heap-limit 64M
verify corpus <image> --fixpoint --package Kernel-Objects` gave 0 differences.

**Departures.**

- J.2's "That path exists today" holds under a lease only; the sentence and the test list are
  amended above (the integrator's ruling: option (c)). No new path was built.
- J.2's guard rows at two layouts are not run in this slice (the integrator's ruling): the change
  is off by default and in slow paths only, WS-P7.2 showed those rows move by more than this could
  through code layout alone, and the administrator has said old-collector testing may wait while the
  new one is built. The next baseline reads them.

**An observation, not a change.** Heap exhaustion in plain code is fatal today, with or without a
limit: `primitive_error` leaves `VmError::Allocation(OutOfMemory)` a `Step::Error`, and a bytecode's
allocation is the same. Only a lease has the path to `ResourceExhausted`. A later slice can take
this up if the collector work needs it.

**Findings.**

- Live data is what the limit bounds only up to chunk tails: allocation stops when the carved words
  reach the limit, and tails count. A heap whose copy leaves many tails meets `OutOfMemory` with
  less live data than `SIZE`; J.2's "not a target live size" covers it, and rung 1's readings of
  a held heap should take the live words from the collection records.
- A sweep of the debug binary from 12 784 KiB to 32 MiB, in steps of 16 KiB near the image's
  13.1 MB, running an evaluation, an allocating loop under the reference executor and four workers,
  and a test class, gave exit status 0, 1 or 2 throughout and no panic.

## Implementation notes of slice WS-P8.3 (ADR-031, 2026-11-10)

**Built:** `spikes/gc-barrier/`, standard library only, release, one codegen unit, with
`RESULTS.md` and `analyse.py`, which builds the tables from the runs' output. It reads K row 4 on
the release machine (arm64): the forms of ADR-030 J.3 (kind table, header bit) and ADR-030A F.6
(flag, flag with the old value inlined), I.5 and I.11 (the compactor's flag on every physical
access, the value bit), with the ADR-002 check, a fence and a CAS for scale; and, as distributions,
the record into a per-worker buffer with its hand-in (F.5), the translation through a side table
(I.3) and the wait on a copier (I.6). **It produces numbers and nothing else:** no limit, no
verdict, no weighing against a pause (L.2, E step 3). The numbers, and what they do and do not say,
are in its results (`spikes/gc-barrier/RESULTS.md` in the repository), in ns per store and per
load so that a sample's rates (K row 2) can turn them into time. The x86-64 rows are a later step
(O).

No "to be verified" item of this record is the slice's. J.3's rule between K and H needs both
machines and is not applied; its arm64 figures at layout L0 are K +0.155 and H +0.167 ns per store
against the loop with no barrier.

**Departures and choices.**

1. *Loop unrolling off.* Every binary is built with `-C llvm-args=-unroll-count=1`. Without it LLVM
   unrolls the load-side baseline and no other tight loop, so the baseline would be cheaper by the
   unrolling. The integrator asked for a row without it: U0 reads `none` 0.345 against 0.427 ns per
   load, the forms within 0.01 ns, so `c-off`'s difference on loads would read +0.144 instead of
   +0.069 (`RESULTS.md` 4.4).
2. *The value bit on a store* tests the store's target word. I.11 names only the loaded word; this
   is the slice's reading, so that the form has a figure on stores at all.
3. *Layout L1's move* was checked with `nm` on the barrier loops, since `tools/platform_study.py
   seed` looks for `step::<Plain>`, which the spike does not have.
4. *Efficiency cores* are reached by QoS background (`pthread_set_qos_class_self_np`), not by a pin:
   a macOS process cannot pin a thread. `pthread_cpu_number_np` confirms where the threads ran.
5. *Not read:* F.6's card table (candidate (c), not in the brief's list), the `WINDOW` insertion
   half, J.3's value-kind and escaped-bit work in the slow path, healing, F.5's fallback marking
   (the empty pool is counted only), a wait across a cluster boundary (every wait read had both
   threads in one cluster), a copy of cold memory, x86-64.
6. *Two holds.* H1 took 37.4 minutes against the 22 projected, because marked runs are repeated once
   (below); H2 is a control of about 6 minutes for the marks, by the integrator's leave.

**Findings.**

- On the release machine `cntvct_el0` yields differences close to nanoseconds, in steps of the
  41.67 ns quantum, not ticks of 41.67 ns each: the binary calibrates its unit and states it.
- The interpreter shapes do not resolve the cheap fast paths: at layout L0 the barrier-free
  `interp-tiled` baseline reads slower than eight of the cheap forms, and at L1 faster than all of
  them, and the random stream's cheap rows disagree in sign between layouts. The tight loops do
  resolve them, with a layout effect of up to 0.15 ns (`fi-off`).
- F.5's empty pool happens: on efficiency cores in every run (up to 40 150 of 200 000 hand-ins) and
  in some runs on performance cores (up to 2 459). The spike counts it and does not measure the
  fallback; the single-reading hand-in row mixes those events, as `RESULTS.md` section 6 says.
- Two defects of the spike itself were found by its smoke runs and fixed before any number was
  kept: a wait that hung when a small object was copied before the mutator saw the claim, and a
  buffer pushed twice onto the stack of full buffers when the pool was empty (it now takes the empty
  buffer first, as F.5 words it).
- 19 of the 25 kept runs are marked, every one by the reading after the run (over all 46 tries a
  median of 6.2 % and a maximum of 21.9 %; every reading before a run below 5 %). The control hold
  H2 did not reproduce it: after a no-op, a 15-second CPU-bound spin at either QoS and a short run
  of the binary, eleven of twelve readings were below 5 %. **The marks are unexplained** and are
  reported so; by the integrator's ruling no further control was run. The tables use the kept
  tries as they are.
- Efficiency-core readings are not one value: in 6 of the 19 such tries one of the three rows
  checked ran 1.6 to 2.5 times faster than in the others, on the same cores. The cause is not
  established.

## Implementation notes of slice WS-P8.0 (ADR-031 G, I.1, J.1, K row 1; 2026-11-10)

**What was built.** The measuring feature `gc-log` (`mt_heap::gc_log`, `manytalk`'s `gc-log`; I.1,
J.1): one record per collection — its cause, its pause, the words used at its start, the words the
copier copied exactly, the to-space's top and the threshold after it — written as the command
returns under `MANYTALK_GC_LOG`; nothing per allocation, never shipped. `scripts/check.sh` lints it
and runs its unit test, and `docs/maintain/development.md` has its row. The default build's machine code is
main's: `__TEXT,__text` of main c91edf66's binary and of this tree's (a4ee93cf), built from archives
at paths of the same length, 3 321 916 bytes, SHA-256 of `otool -t`'s dump 9107d897…, equal.
`gc_costs --only ladder` (K row 1): G.3's grids A and B, the administrator's widening (below) as
grids T and C, G.2's disassembly check, the medians of five runs of the shipped binary and the
separate `gc-log` runs, each run's readings printed. It reads and decides nothing;
`crates/mt-conformance/benches/RESULTS.md`, "The collector study's ladder, rung 1", has the
readings, measured on b75e0fc2 in three holds.

**G.2, verified from the disassembly** (`gc_costs` prints the doit's and fails on a miss): the
`to:do:` is inlined (no `createBlock`, no `to:do:` send); no `pushThisContext` and no
outer-temporary access, so no frame materialises and the temporaries are stack slots
(`Process::temp_location`); every store is `popStoreTemporary` or `popBindTemporary`, none to a
receiver variable or a global. `var` adds no object: `buffer` and `checksum` are temporary slots,
`iterations` and `i` bindings. Each iteration allocates one object, and there is no reference store
into the heap: `at:put:` is a send reaching `Object >> basicAt:put:`'s primitive `basicAtPut`,
writing a byte. `ByteBuffer new:` reaches `ArrayedCollection class >> new:` and `Behavior >>
basicNew:`'s primitive `basicNewSize`, `at:` the primitive `basicAt`, `bitAnd:` `Integer`'s
`integerArithmetic`. The sample is 39 interpreter steps an iteration, counted from the disassembly
and its three callee frames and confirmed by `run`'s budget: 5 100 000 iterations pass, 5 200 000
exhaust 200 million steps.

**The administrator's widening** (2026-11-10 15:40, "My sample was meant to show level one effects,
you may change it to cover the full spectrum"; the integrator's reading, approved with the revised
plan): grids A and B as G.3 fixes them; grid T, the heap axis's full range past `run`'s step budget,
the loop in a forked `Task` with one overlap cell in both forms; grid C, a star of single properties
around one base cell (1 024 B × 3 000 000 at `--heap-limit 1024M`, at 1, 8 and 15 workers): what
survives (a sliding window of 1, 10 and 50 % of the space between collections), a retained live heap
of 100 and 500 MiB, an escape into a shared cell, and an escape as a future's result, which is a
process per iteration as well (`gc_costs`' `LadderForm`).

**Departures.**

- *Grid B's 32-byte cell* (the brief's point 1): raised from 2 000 000 to 5 000 000 iterations, the
  most `run`'s step budget allows; it collects at the 32, 64 and 128 MiB limits and reads 0
  collections at 512 and 2 048 MiB, by the integrator's ruling a reading of what a large heap does.
  Grid T reads those two limits past the budget (24 and 46 million iterations, forked).
- *G.3's 1 024-byte cell at 2 048 MiB* allocates 1 984 MiB and reads 0 collections (left as G.3
  fixes it, by the integrator's ruling); grid T adds 1 024 B × 2 200 000 there, in the doit's form.
- *Executors*: grid T at the reference executor and 15 workers only (cost: 36 s a run at 2 048 MiB);
  grid C at 1, 8 and 15 workers, as the integrator set it.
- *`gc-log` runs*: five per cell and executor in grid A, three in grids B, T and C (the holds'
  length). No control outside grid A: G.3's control belongs to grid A, the loop's own time not
  depending on the heap limit.
- *The hold driver* (a departure from the round's hold tool, a scratch tool as WS-P8.3 adapted it):
  hold 2's driver ran under an outer time limit that counted its long pre-wait; at 19:00:53 the
  limit ended the driver, which released MEASURING and HOLD on exit and left its bench running. The
  slice took both files again at 19:03:04 for that bench's pid (no other holder and no build in the
  gap) until it ended at 19:17:08, inside the hold's cap; `RESULTS.md` names the cell rounds that
  may overlap the gap beside the same cells' other rounds. The driver now stops its command's
  process group before it releases the files, and hold 3 ran without an outer limit (the driver's
  own three-hour pre-wait and 59:50 bound apply).

**Findings.**

- `run`'s step budget is the hard bound on a doit's iterations: the sample is 39 steps an iteration,
  so about 5 million at most.
- G.5's edge moves whole cells: at 65 536 B and 1 MiB the first collection's survivors take one more
  copy chunk (the to-space's top 13.0 MiB against half of 25), the threshold doubles to 50 MiB, and
  the 65 536 B × 20 000 cell collects 39 times under the reference executor where G.4's smoke read
  114.
- The first collection of a run is about 0.5 ms longer than the later ones (4.29 against 3.75 ms,
  medians); 15 workers add about 0.2 ms a collection, and every pause of 6 ms or more in grids A and
  B was at 15 workers.
- "Workers alone" at 32 and 64 MiB (the brief's point 2): the 65 536-byte cell's collections at 8
  and 15 workers move by exactly what the mutator chunk's unused tail gives (751 to 877 and 701 at
  32 MiB, 280 to 261 at 64 MiB).
- Grid C's escape into a shared cell costs the mutator 1.4 µs an iteration more than the base, and
  the future-per-iteration row's pause is 10.2 to 10.8 ms against 4.0 to 4.1 with the same live
  words and about the same roots visited: two readings this slice does not explain.
- 2026-11-10 15:06 this slice started a build while WS-P8.3's `HOLD` (`smoke-full`, a smoke whose
  data P8.3 does not use) existed; stopped after about 30 s, no harm (the integrator). The build
  script waits for `HOLD` to go first.

## Implementation notes of slice WS-P8.1a (ADR-031 H row 2, I.2, J.3, E step 3; 2026-11-10)

**What was built.** The census's first part, the never-shipped measuring feature `gc-census`
(`mt_heap::gc_census`, with hooks in `mt-heap`'s physical accessors, its allocator and its copier,
`mt-authority`'s versioned reads and tag classifier, `mt-interp`'s step; `manytalk --features
gc-census` reports under `MANYTALK_GC_CENSUS`; I.2, J.1). It counts interpreter steps per mode and
per instruction; every store and load of an oop slot a barrier would see, by the holder's kind and,
for a store, the value's kind and the word it overwrites, initialising stores apart; byte and word
accesses apart; objects and words allocated. Timing is never read from it. `#[cfg]` on every line:
the default build's `__TEXT,__text` is main's byte for byte (SHA-256 of `otool -t`'s dump 9107d897…
for main 5b012687 and for this slice's measured commit bef2f301, both built from archives at paths
of the same length; WS-P8.0 recorded the same hash for b75e0fc2). `scripts/check.sh` lints it and
runs its unit test and J.3's test; `docs/maintain/development.md` has its row. In `gc_costs --only ladder`:
rung 2 (`LadderForm::Holder`, H row 2) with its disassembly check, grids A2 and B2, and the census
mode (`--manytalk-census`, `--census-only on`, `--timed`), which also prints E step 3's derived
table.

**The rule, fixed before the first counted run** (the module's documentation, written before the
first census run at 21:11:34):

- *A store* is a call by a mutator thread of one of the three physical stores of an oop slot,
  `SharedHeap::set_slot`, `set_slot_seqcst` and a `compare_exchange_slot` that takes, whatever the
  value: where ADR-030A F.1 puts its barrier, and the paths ADR-030 J.2's rows reach. Never counted:
  the collector's own stores (a thread inside a collection counts nothing), an allocation's fill and
  the image load (raw stores of `mt-heap`, F.2's "fills of `alloc_with`"), the orec words a shared
  access updates through `PointerBody` (immediates outside F.1's barrier). A failed compare-exchange
  is counted apart.
- *An initialising store* is one into an object the same interpreter step allocated, counted apart.
- *A load* is a call by a mutator thread of `SharedHeap::slot` or `slot_seqcst`, or the versioned
  read of a shared location's value word through `PointerBody`: every load of a word from an oop
  slot, the interpreter's own (a method's literals, a class's `CLASS_INDEX` at every send, an
  activation's header slots) as much as the program's, since I.5's flag sees every physical access.
  Loads of a reference (`nil` included) are told apart.
- *Byte and word accesses*, one unit at a time, apart; headers and the bulk byte views (`bytes`,
  `set_bytes`: the decoder's bytecode view among them) never.

**Kinds** (the brief's point 1): what today's runtime says exactly. The region by the H1 tag — `own`
(the running process's home region, its default lease's subdivision, or a region of its domain),
`runtime` (0), `immutable` (1), `region0` (2), `shared`, `process`, `actor`, `other`, `unknown` —,
the age (allocated since the last collection or not, by a record per object that the copier moves
with its object) and who allocated it (`self`, another `process`, the `runtime` outside any step,
`before`: the image). ADR-030's three holder kinds follow only in part: `global` is every holder not
`own`; whether an `own` holder is plain level one or escaped needs ADR-030 D.2's escape tracking and
D.1's routing, which the census does not simulate.

**J.3, answered: the census reproduces the hand counts exactly.** The hand count was written at
21:05, from main 5b012687's sources and before any census run (assumptions: every send of the loop
hits the method cache, no collection between the two counts, every class record carries its class
object): per iteration rung 1 39 steps, 32 slot loads (12 of a reference: 10 from the doit's method,
21 from the image's three callee methods and the class objects, 1 the sealed binding's `VALUE`), no
store, two byte accesses, one object of 6 words; rung 2 49 steps, 40 loads (15 references), one
store into slot 0 of the aged holder (own, old, allocated by the running process) of the iteration's
buffer (own, young) over the previous buffer. The census's difference between 1 000 and 3 000
iterations matched every one of these on its first run, the loads by holder too. It is now
`crates/manytalk/tests/gc_census.rs`.

*Counted anew on 2027-01-01* (slice WS-SP1), since `at:` and `at:put:` of an Array and a ByteBuffer answer by primitives of their own and no
longer send `basicAt:`. Each `at:` lost 4 steps and each `at:put:` 5, and each of both 5 loads: `NUM_ARGS`, `NUM_TEMPS` and `BYTECODES` of its activation, the
inner selector, and the `CLASS_INDEX` of the inner send. Derived by hand in the test's comments before the census ran, which then agreed
at once. The stores, the byte accesses and the objects are the same. What `RESULTS.md` and these records measured before that day stands on the old counts.

| Per iteration | Steps | Loads | of a reference |
|---|---|---|---|
| Rung 1 | 39 → 30 | 32 → 22 | 12 → 8 |
| Rung 2 | 49 → 35 | 40 → 25 | 15 → 9 |
| Rung 3 | 53 → 39 | 41 → 26 | 15 → 9 |
| Rung 4a | 47 → 38 | 52 → 42 | 24 → 20 |
| Rung 4b | 49 → 40 | 67 → 57 | 36 → 32 |
| Rung 10 | 71 → 53 | 59 → 39 | 22 → 14 |

**The holder (the brief's point 3): a doit cannot store its mutable `ByteBuffer` into an object
outside its own domain.** A store into a shared region's object takes only data admissible for
repeated sharing (§4.14.5 "Stored references", §7.5; F-34.3-225), and so do `var`, write-once and
shared-cell bindings, class-side state included (§4.9.1); a process-owned identity object is none.
Read on the binary: into a shared region's `Array` and into a `SharedStorage` cell, a home
`ByteBuffer` answers `BoundaryViolation`. What a store outside the domain needs is a buffer
allocated in the shared region itself (`SharedRegion allocateDuring:`), stored into a shared
region's holder: that moves the buffer's domain and makes its byte accesses shared, versioned
accesses (§4.14.5 "Access"), more than one property. It is not added (the integrator's ruling); it
is what an escape would need, a property of a later rung.

**Departures and choices.**

- *The census counts the loop's own work*: every sample is run at its iterations and at none, and
  the difference is reported, so that the session's start, the doit's compilation and a sample's
  setup (a retained heap, the holder) drop out exactly. A kind whose two runs' collections age it
  differently leaves a small remainder (below 0.001 per iteration), summed into one row.
- *Rung 2's doit* is the brief's text inside the bench's frame: the bench assigns `iterations` and
  `checksum` (immediates, stack slots) before the holder's two statements, and reads the clock and
  the collections around the loop only.
- *E step 3's derived figure* uses WS-P8.3's tight-loop costs at layout L0 on performance cores,
  form by form and state by state; two further columns use the census's own split of the stores a
  barrier sees (by the word overwritten for the flag form in a cycle, by the holder's region for the
  kind table), labelled so, and never a share of time in a cycle. Grid C's mutator times are
  WS-P8.0's timed rows (the shipped build of b75e0fc2, SHA-256 c76a8c06…), whose `__TEXT,__text` is
  the same as H1's shipped build's (bef2f301, daa7fe2b…): 9107d897… for both.
- *The compactor's flag* (C) is priced on the counted accesses only: oop-slot loads and stores and
  byte and word accesses; headers are not counted, so its figure is a floor.
- *Grid C's escape into a shared cell* cannot run at no iteration (its reader answers the cell's
  initial `0`, to which its check sends `at:`), so its census is the difference against one
  iteration, over one iteration fewer; grid C's census ran with the bench of 63fe3ba4, which has
  that change and the tables' buffer and heap columns, against H1's census binary.
- *The derived table's mutator time* is the median over the runs of elapsed less pauses, which
  differs from the timed tables' difference of medians by about a millisecond.
- *Hold H1* (grid A2, then B2: 21:33:37 to 21:50:01, 16.4 min) waited 626 s for its quiet start
  while an operating-system scan ran; both grids' after-readings were marked (10.8 and 6.9 %), and
  in the rounds the bench repeated 3 and 3 and kept 2 and 2 marked.

**Findings.**

- J.3 held on the first counted run, the loads by holder included.
- Rung 2's statement costs the mutator 0.23 to 0.28 µs an iteration in all 21 pairs, about what its
  ten steps cost in rung 1; collections, pauses and survivors are rung 1's, except one cell where
  today's threshold rule found the slower mutator less often `busy` and grew the threshold to 50 MiB
  instead of 100 (1 024 B × 2 000 000 at 15 workers: 53 collections against 26; G.5).
- 39 of rung 2's 40 slot loads an iteration are the interpreter's own (literals, `CLASS_INDEX` at
  every send, method headers at every activation); every collection costs the mutator 490 to 510
  slot loads afterwards, because the method cache is emptied at every collection (`send.rs`): a cost
  of today's collector that no pause shows.
- Grid C's escape into a shared cell stores six words an iteration, three of them into the doit's
  own frame, which the reader's block materialised (`buffer`, `checksum` and `i` are slots of a heap
  `Context`), and loads 16 of its 69 words from it: part of what WS-P8.0 read as 1.4 µs an iteration
  more than the base, not separated here. A shared cell's storage is runtime-tagged, not region 0.
- `scripts/check.sh`'s steps after a measuring build's integration test ran that build: cargo links
  `target/debug/manytalk` with the features of the test it last built, so `lint corpus` and the
  Level 0 legs ran `level0-bound`'s build before this slice and `gc-census`'s with it, whose locks
  and lookups at every slot access timed out two Level 0 tests under the parallel executor. The
  step now rebuilds the default binary after the census's test.

## Implementation notes of slice WS-P8.0b (ADR-031 H row 3, I.1, I.2, J.3, E step 3; 2026-11-11)

**What was built.** Rung 3 in `gc_costs --only ladder` (`LadderForm::Survivors`, H row 3): rung 2's
loop with its store going into a sliding window, `window at: (i \\ W) + 1 put: buffer`, an `Array`
of W slots allocated before the loop and aged by one collection, at windows holding 1, 8 and 32 MiB
of buffers (W as the brief fixes it, checked by the bench against the volume over the buffer
object's bytes); grids A3 (today's threshold rule) and B3 (`--heap-limit 64M` and `512M`), each
rung-3 cell beside rung 2's same cell in every round, at the reference executor and 15 workers; its
disassembly check; three tables (rung 3 against rung 2; the pause against what survived, collection
by collection, with the words copied against the hand count; how often a buffer is copied). J.3's
test `crates/manytalk/tests/gc_census.rs` gained rung 3 over a window of 100 slots. No change to the
runtime: the three `manytalk` builds and the image measured are byte for byte WS-P8.1a's, and the
shipped build's `__TEXT,__text` is main's (9107d897…). The readings are in
`crates/mt-conformance/benches/RESULTS.md`, "The collector study's ladder, rung 3: survivors over a
sliding window".

**The sample's runnable form** (the brief's point 1, accepted by the integrator): as written it does
not compile, because `window := nil` after the loop assigns the plain temporary `window` a second
time (ADR-012 §2); declared `var window`, as G.1 declared `buffer` and `checksum`. `var` adds no
object: the temporary is a stack slot (`popStoreTemporary`), the frame not materialised.

**J.3, answered: both hand counts held exactly.** Written at 00:23:18, before the census ran rung 3
and before any `gc-log` run read a collection inside its loop. *The census*: 53 steps, 41 loads (15
of a reference), one store into the own, old window of the own, young buffer over a reference, two
byte accesses, one object of six words per iteration; it matched on its first run (00:23:43) and is
now the third case of J.3's test. *The copy*: a collection after the window filled copies rung 2's
same cell's words plus (W − 1) × (b + 1) (the brief's W − 1 further buffers of b words and the
window's W − 1 further slots) plus d = 4 words (3 at 65 536 B and W = 16), the doit's own objects: a
`run --eval` doit keeps its method, bytecodes, temporaries and source string, and rung 3's has one
literal more, two bytecode bytes more (one word) and a source one or two words longer. d is the
slice's hand count; the method was checked first on rung 1 → rung 2 (+27 words in WS-P8.1a's
records, exactly what it gives). Every loop collection of every cell matched, the smoke's and the
holds'; a collection before the window filled copies the full count less whole buffers.

**Departures and choices.**

- *The doit's frame*: as rung 2's, the bench assigns `iterations` and `checksum` before the window's
  two statements and reads the clock and the collections around the loop only.
- *`--grid a3`* is read as a list name: before, a name was a list's only with a comma or a `2`, so
  `--grid a3` would have run grid A (found by the first smoke, before any reading).
- *`--buffers` and `--limits`* narrow grids A3 and B3 (smoke runs; a hold split by limit, not
  needed).
- *The pause against what survived* is read per collection from `gc-log` (the measuring build), the
  elapsed times and totals from the shipped binary, as I.1 and J.1 say. `gc-log` records words, not
  objects, so the per-object figure is the window's own: rung 3's median full-window pause less rung
  2's, over its W − 1 further buffers.
- *The census* ran over grids A3 and B3, both rungs, every cell and executor, at its iterations and
  at none, untimed and outside the holds.
- *Holds*: H1 grid A3 (00:38:46 to 00:51:35, 12.8 min), H2 grid B3 (01:07:41 to 01:35:02, 27.3 min),
  each after a quiet start (H2 waited 16 min: an operating-system file-provider process after a
  reboot). H2 kept 20 of its 120 rounds marked (readings to 26.4 %, its run's after-reading 7.08 %);
  every kept marked round's mutator time lies inside its cell's unmarked range or within 99 ms (2.7
  %) of it, so no hold was repeated. The split of H2 by limit the plan allowed was not needed.
- *The smoke* (full size, one run a cell, 00:24 to 00:35, not quiet) ran under the measuring lock
  and `HOLD` as WS-P8.1a's did; it showed every cell runnable (no cell out of memory at 64 MiB) and
  is not a reading.

**Findings.**

- **Survivors set the pause, and the three buffer sizes do not separate one per-object from one
  per-byte cost**: at a window of 32 MiB the full-window pause is 13 to 15 ms at 32 B, 7.4 to 9.0 at
  1 024 B and 6.3 to 6.6 at 65 536 B (rung 2: 3.7 to 4.0); the window's share is 0.26 to 0.31 ms per
  MiB at 32 B, 0.11 to 0.16 at 1 024 B and 0.08 to 0.09 at 65 536 B. Against the 65 536 B rate per
  MiB the rest per buffer is 9 to 12 ns at 32 B and 19 to 73 ns at 1 024 B (derived).
- **Today's threshold rule doubles the threshold when survivors fill half of it**, so the windows
  collect less often than rung 2 at 32 and 1 024 B under it; at a held 64 MiB the window of 32 MiB
  leaves 14 to 19 MiB between collections, and its 65 536 B cell spends 90 % of elapsed (6.3 s) in
  949 pauses, each buffer copied about twice.
- **The mutator's own time of rung 3 exceeds rung 2's by up to 0.82 µs an iteration in some cells,
  not monotonically in the window and also at 512 MiB where nothing is collected; the census counts
  41 to 201 further slot loads an iteration there, all from the image's methods and class objects,
  the steps and the store unchanged**, and the time follows them (0.06 µs plus 3.65 ns a load over
  all 54 cells, derived). The integrator's ruling (D75): reported, not attributed. Their size is one
  or two method lookups an iteration (WS-P8.1a read about 500 loads to refill the loop's six method
  cache entries).
- At 512 MiB the 32 B cells, rung 2 and rung 3 alike, have no collection inside the loop (91.6 MiB
  allocated); reported as read, no cell added (the integrator's ruling).
- **The census's counts and the copy's words are exact to the word in every reading**, so the
  per-collection survivors of rung 3 are known without the census's per-object records.

## Implementation notes of slice WS-P8.0c (ADR-031 H row 4, I.1, I.2, J.3, E step 3; 2026-11-11)

**What was built.** Rung 4 in `gc_costs --only ladder` (H row 4): rung 1's loop plus a block created
each iteration that captures the doit's binding, in two forms fixed by the brief — 4a the block in
the doit's own frame (`LadderForm::BlockInDoit`), 4b a frame entered each iteration that creates it
(`LadderForm::BlockInCallee`) —; grids A4 (today's threshold rule) and B4 (`--heap-limit 64M` and
`512M`), rung 1, 4a and 4b of each cell side by side in every round, at the reference executor and
15 workers; rung 4's disassembly check; its tables (4a and 4b against rung 1 with the derived
differences of the mutator's own time; every loop collection's copied words against rung 1's); the
census's rung-4 table (the stores a barrier sees into a `Context` apart, old or young, by the word
overwritten; the initialising stores and the allocations by class); and in E step 3's derived table
one pair of columns more, the stores into a `Context` per second and the kind table's figure under
ADR-030 D.1's routing (a store into a `Context` `k-l1`, every other `k-global`), labelled so. The
census (`mt_heap::gc_census`, the measuring build `gc-census` only, `#[cfg]` on every line) gained a
class axis (I.2) on every kind, holder and value alike — `Context`, `BlockClosure` or `other`, read
from the object's header against the classes `mt_interp` registers (`set_classes`, the image's
well-known `Context` and `BlockClosure`) — and the allocations by the same class (`alloc class=…
what=objects|words`, the request's class index), which the integrator accepted as part of the class
axis. A kind is written `region/age/allocator/class`. J.3's test gained both forms; rungs 1 to 3
keep their counts under the new labels. The default build's `__TEXT,__text` is main's byte for byte:
main 8534e5b1 and the measured commit bd32fe14, built from archives at paths of the same length,
SHA-256 of `otool -t`'s dump 9107d897… (3 321 916 bytes each); the whole shipped files differ
(daa7fe2b… against 0d7a10d9…) only outside the text section, by the line numbers of the cfg-gated
lines added to `mt-interp`'s `lib.rs`.

**The sample's runnable form** (the brief's point 1, accepted by the integrator): both forms run as
written, but the compiler inlines a literal block sent `value` (ADR-004's binding block,
`inline_shape`), so 4a as written creates no block and 4b's `add` none inside it. Each block is
named in a temporary of its body (`| step | step := [ … ]. step value`), the same change in both;
the inlined loop resets `step` to `nil` at each iteration (one more store into 4a's `Context`).

**J.3, answered: both hand counts held.** Written at 03:47:32, before the census ran rung 4 and
before any `gc-log` run of rung 4. *The census* (32 B, 1 000 and 3 000 iterations): 4a 47 steps, 52
loads (24 of a reference), five stores a barrier sees, all into the doit's `Context` (`step := nil`,
`buffer`, `step :=` the closure, `checksum`, `i`), three initialising (the closure's), two objects
of 11 words; 4b 49 steps, 67 loads (36), five stores, all into `Context`s (the doit's `buffer`,
`checksum` and `i`, `add`'s `step` and its `PC` at the return), fourteen initialising (`add`'s new
`Context` and the closure), three objects of 25 words. The first run (03:49:27) matched every count;
one line's label differed — the census splits a load of `nil` (the closure's `RECEIVER`) from one of
another reference, which the hand count had written on one line —, and the test was corrected to
that split before 4b's comparison ran; 4b matched every count and line (03:49:48). *The copy*: a
loop collection copies rung 1's same cell's words plus, in 4a, the doit's `Context` (22 words), the
doit's own objects (69) and one buffer more (b: below), and in 4b the `Context` (22), `add`'s
closure (5) and the doit's own objects (138, the new Symbol `#add` among them), plus `add`'s
`Context` of the iteration (14) when the collection falls on the inner closure's allocation. Every
loop collection of the smoke and both holds matched (counts in `RESULTS.md`).

**Departures and choices.**

- *The census's base* for rung 4 is one iteration, not none, so that 4a's frame is materialised (at
  its first iteration) in both runs, as the shared-cell sample's base is one.
- *4b's `add :=`* follows the bench's assignments of `iterations` and `checksum`, as rung 2's holder
  did; the clock and the collections are read around the loop only.
- *The absolute rung-1 counts* the hand count quoted were rung 2's (WS-P8.0b's table): rung 1's are
  27 words fewer; the count is relative to rung 1's same cell, read beside it, and unaffected.
- *The allocations by class* (the brief's point 2 asked for the holder's and the value's class):
  added inside the census, the request's class index passed to its allocation hook; accepted by the
  integrator as part of the class axis, so that the census sees the `Context` objects (none an
  iteration in 4a's loop, one in 4b's) and counts objects and words by class.
- *Holds*: H1 grid A4 (03:59:22 to 04:08:35, 9.2 min, its quiet start after 63 s) and H2 grid B4
  (04:16:46 to 04:32:03, 15.3 min, after 8 min of short bursts), as planned and approved; 13 of 45
  and 13 of 90 cell rounds kept marked (readings to 12.9 and 37.0 %; H2's after-reading 29.6 %, its
  run marked). Every kept marked round lies inside its cell's unmarked range or within 50 ms (2.0 %)
  in H1 and 116 ms (4.8 %) in H2; leaving them out moves no median mutator time by more than 23 ms
  (0.94 %). Neither hold was repeated. The smoke (03:51:54 to 03:57:07) ran under the measuring lock
  and `HOLD`, not held quiet, and is not a reading.
- *The bench's "allocated" column* printed the buffers' volume alone during the holds; `allocated()`
  now counts rung 4's closure and `Context`, and `RESULTS.md` gives the loop's whole allocation.

**Findings.**

- **Every store a barrier sees in rung 4 goes into a `Context`**: five an iteration in both forms,
  none into a closure or any other object. 4a's go into the doit's one `Context`, young until the
  loop's first collection and old after it (old 4.63 of 5 at 32 B under today's rule, up to 5.00 at
  65 536 B; young throughout where nothing is collected); 4b's three into the doit's `Context` age
  likewise, and its two into `add`'s `Context` of the iteration (its `step` and its `PC` at the
  return) are young. Old words: 4a two immediates, one `nil`, two references; 4b three, one, one.
  Initialising stores apart: 4a three (the closure's fill), 4b fourteen (`add`'s `Context` and the
  closure).
- **The pause does not move; the collections follow the words allocated**: 3.6 to 4.1 ms per
  collection for rung 1, 4a and 4b alike; 4a allocates 11 words an iteration at 32 B where rung 1
  allocates 6, 4b 25, and the collections go 7 / 13 / 30 (today's rule, 32 B). What an iteration
  leaves alive at a collection is 97 to 8 285 words against rung 1's 1.63 million.
- **The mutator's own time** (derived): 4a less rung 1 0.15 to 0.27 µs an iteration, 4b less 4a 0.20
  to 0.27, in every cell of both grids, collected or not.
- **A finding of today's runtime, not of the sample, not changed here**: materialising a frame
  copies its temporaries into the `Context` and leaves the frame's stack slots as they were, and the
  process's trace still reads them (`Process::trace`), so 4a keeps iteration 1's buffer alive for
  the whole loop and every collection copies it (b words of 4a's difference, in the copy's hand
  count). How much such slots retain in other programs is not read.
- **Today's threshold rule reads the slower mutator** (G.5's `busy` edge, as at rung 2): at 1 024 B
  and 15 workers rung 1's threshold grows to 100 MiB and 4a's and 4b's to 50 MiB, so they collect
  twice as often (56 and 62 against 28); a held heap removes it.
- **The class axis changes E step 3's kind-table reading**: by the census's region alone a
  `Context`, tagged as the runtime's, is a global holder (4a 4 155 to 4 432 µs a second at 32 and
  1 024 B); with ADR-030 D.1's routing (a store into a `Context` the L1 holder's path) 746 to 796.
  Derived, labelled so, never a share of time.
- 4b's collections at the inner closure's allocation (179 words over rung 1's) were all at 32 B
  under 15 workers (12 of 11 929 checked); under the reference executor none fell there. Reported,
  not examined.

## Implementation notes of slice WS-P8.0d (ADR-031 H row 11, I.1, I.2, K row 2; 2026-11-11)

**What was built.** Rung 11's first part in `gc_costs --only ladder` (H row 11; D90): no doit, but
`manytalk` commands over one image built by the measured binary — S the suite (`test --seed 1`), T1
to T5 its five heaviest test classes alone (`--classes`, each `--filter .CLASS>>`; `--choose11 on`
applies the rule that chose them), F the in-image compiler's bootstrap fixpoint (`verify CORPUS IMG
--fixpoint`) and F1 the same over `Kernel-Objects` —, beside the base `run --eval nil` in every
round: grid A11 (every program at the reference executor and 15 workers, today's threshold rule) and
grid B11 (S and F at the reference executor, `--heap-limit 64M` and `512M`). It times each command's
wall time, bracketed, with its tests' or fixpoint's counts and its failing tests; reads the
collections by cause from `gc-log` runs; runs the census per program (the command less its base,
labelled so) with its top classes and E step 3's derived figure per program. The bench was the
slice's choice over a tool under `tools/`, for its brackets, its `gc-log` reader and E step 3's
code. Two measuring-build changes, `#[cfg]` on every line: **the census names every class**
(`mt_heap::gc_census`'s named lines `cstore` and `calloc`, beside the kind lines, which are
unchanged, so that rungs 1 to 4's tables read as before; I.2), and **`gc-log` records the test
runner's collection between two tests as `runner`** (`gc_log::Label`, set by `Session::collect`; the
integrator's approval, which declined the same label for the actor table's collection). J.3's test
gained one hand-countable check of the names. The default build's machine code is main's: the
shipped binary of main 9bf308ca and of the measured commit e26fa0a6, built from archives at paths of
the same length, are the same file (SHA-256 0d7a10d9…), `__TEXT,__text` 9107d897… after both
changes. The readings are in `crates/mt-conformance/benches/RESULTS.md`, "The collector study's
ladder, rung 11's first part: real code"; rung 11's status is not counted (D90's default, L.2),
recorded there before its reading.

**T1 to T5, chosen before any timed reading** by the brief's rule (one untimed `--coverage` run of S
under the reference executor, seed 1, 05:32:34 to 05:35:07, the machine at 8 to 9 %: a selection,
not a reading): `Kernel-Compiler-Tests.CorpusParseTest` (9 661 ms), `Web-Tools.ToolSessionTest`
(4 705), `Kernel-Compiler-Tests.RecompilerTest` (1 664), `Kernel-Tests.ClassDefinitionTest` (1 610),
`Kernel-Compiler-Tests.CodeGeneratorTest` (1 189). Ranks 5 to 8 lay within 82 ms of one another; the
rule was applied once.

**J.3, answered: the names held.** The hand count of the named lines was written at 05:20:51, before
any census run of them: rung 2's one store a barrier sees has an `Array` holder (old) and a
`ByteBuffer` value over a reference, its one object a `ByteBuffer` of six words; rung 4a's five go
into the doit's `Context` (young: no collection) — `nil` over a reference, a `ByteBuffer` over a
reference, a `BlockClosure` over `nil`, two immediates over immediates — and the closure's three
initialising stores into the `BlockClosure` (its `CompiledBlock`, its outer `Context`, `nil`), its
objects a `ByteBuffer` (6 words) and a `BlockClosure` (5). Every line matched on the first run that
produced a report (05:30:48); the four earlier tests kept their hand counts.

**Departures and choices.**

- *The census inside a settlement zone* (a departure, the integrator's point): the extended test's
  first run (05:28:47) panicked before any report: a debug build's allocator refuses an allocation
  inside a `NoAllocZone` (§27.6.8), and the census's new keys grew its per-thread table and read
  class names there. Fixed in the census alone, `#[cfg]` as the rest: each thread's table is
  reserved (2¹⁵ keys) before its first count, and a class met inside a zone is named at its next
  meeting outside one (else `class#N`).
- *H1's first start* (06:10:47) was stopped by the slice at 06:17:14, by its exact pid (the driver
  stopped the bench's group and released both lock files): its command passed `--classes` and the
  five names as one argument, which took `--runs` as its value, so the bench ran no T1 to T5 and
  seven runs a cell. Not a reading; H1 ran again as planned (the integrator told).
- *The census's counts* are each command's less its base's under the same executor and heap, as the
  integrator accepted; `test`'s and `verify`'s own start-up beyond `run`'s (the runner's
  enumeration, `verify`'s recompilation and comparison in Rust before the fixpoint) is inside them.
  The accesses outside any interpreter step (`op name=outside`) are shown as the command's own, not
  less the base's, whose are other work (`run` compiles its doit).
- *`requested`* mixes a program's own `RuntimeDiagnostics collectGarbage` and the collection a full
  actor table leads (the integrator's ruling); which test classes' calls they are is read by running
  each class whose source names `collectGarbage` alone under `gc-log` (`RESULTS.md`).
- *Runs*: five of the shipped binary per cell, three for F under the reference executor (68 s);
  three `gc-log` runs per cell (no cell above 5 minutes); one census run per cell, untimed, after
  both holds. The holds' quiet starts waited 15.8 (the stopped first start), 18.8 and 21.3 minutes:
  short bursts of 5 to 16 % every one to two minutes broke the 60-second spans. No "to be verified"
  item of this record is the slice's.

**Findings** (numbers only; `RESULTS.md` has every table):

- **The pause side on real code is the image's copy**: every program's median pause per collection
  is 3.7 to 5.5 ms, F's survivors reach 22.9 MiB and its longest pause 12.3 ms; the time in pauses
  is 0.3 to 2.1 % of elapsed less the base under today's rule. Of S's 147 collections 15 are the
  threshold's, 4 the runner's (`runner`) and 128 its tests' own `RuntimeDiagnostics collectGarbage`
  (`requested`; the classes whose source calls it, run alone, read 129: weak references, ephemerons,
  the actors' reclamation, transactions); at a held 512 MiB S still pauses 133 times (1.8 %), F 3
  times (0.03 %).
- **The barrier side**: 0.8 to 2.3 million stores a barrier sees per second of the mutator's own
  time (0.022 to 0.051 a step), 8.8 to 36.1 % of them into a `Context`, almost all young; `Array`
  among the first three holder classes in every program. **Allocation**: 2.7 to 8.5 million words a
  second, `Context` 43 to 60 % of the words and `BlockClosure` 17 to 23 %.
- **E step 3's derived figure**, labelled so, at the reference executor: F set without a record 625
  to 2 026 µs a second of the mutator's own time, with a record 2 262 to 7 338, K global 617 to
  2 001, ADR-030 D.1's routing 474 to 1 763, beside 2.8 to 20.9 ms of pauses a second.
- **The mutator's own time moves with the held heap**: F 68.00 s at 64 MiB, 68.42 s under today's
  rule, 68.91 s at 512 MiB (+1.3 %), with the same steps, stores and allocation to the word and 3.6
  % more oop loads at 512 than at 64 MiB; S the same way, more mildly (+0.7 %, loads +5.4 %).
  Reported with the census's counts beside it, not attributed (D75).
- **Unnamed classes**: three classes S's tests define at run time (their class objects are allocated
  before their records are named) and one class the base meets only inside a settlement zone read
  `class#N`; nothing else.
- **The suite's own shape** shows in its counts: its forced collections (`runner`, `requested`), and
  2.7 million oop loads, 234 000 stores and 58 000 objects outside any interpreter step (the
  runner's and the session's own, in Rust).

## Implementation notes of slice WS-P8.0e (ADR-031 H row 10, I.1, I.2, J.3, E step 3; 2026-11-11)

**What was built.** Rung 10 in `gc_costs --only ladder` (H row 10; D91): rung 1's loop over a
retained heap of R = 128 MiB, 512 MiB and 1 GiB (grid C's `retained` heap: 933, 3 729 and 7 457
pages of 1 000 16-slot Arrays) of which one Array is replaced each iteration (`LadderForm::Rung10`,
`Rung10::Churn`), beside its two controls in every round, rung 1 (`Rung10::Base`) and the same heap
left unchanged with the same setup collection (`Rung10::Unchanged`); grids A10 (today's threshold
rule; the reference executor and 15 workers) and B10 (`--heap-limit` 256M and 512M for 128 MiB, 1G
and 2G for 512 MiB, 2G and 4G for 1 GiB; the reference executor), `--mibs` and `--limits` narrowing
them; its disassembly check on the code it measures; its tables (rung 10 against both controls with
the churn's and the retained heap's cost to the mutator, derived; the overlap pair; the pause
against what survives over the loop's collections alone; the copy against the controls'); and in the
census mode the named lines per sample and, with the timed outputs, the stores a barrier sees per
second and the counts a whole-heap marker would face, as counts. `gc-log`'s `log:` lines carry each
collection's cause, so that the census mode tells the loop's collections from the setup's. J.3's
test gained rung 10 over two pages in both frames. No change to the runtime: the three `manytalk`
builds and the image measured are WS-P8.0d's byte for byte, the shipped one main's code
(`__TEXT,__text` 9107d897…). The readings are in `crates/mt-conformance/benches/RESULTS.md`, "The
collector study's ladder, rung 10: churn over a large retained heap"; rung 10's status is not
counted (D91's default, L.2), recorded there before its reading.

**The runnable form (the integrator's ruling, before any timed reading).** As written the sample
exceeds `run`'s budget of 200 million of the doit's own steps at 512 MiB (201.3 million: the setup
15.9 steps an Array, the loop 71 an iteration) and 1 GiB (260.7 million); the shipped binary ended
the 512 MiB cell `step budget exhausted` after 5.2 s (09:07:51). Every sample runs forked, the whole
sample in a `Task` whose steps the budget does not count (ADR-028 O.4 item 3, grid T's precedent),
the clock and the collections read around the loop inside it, its readings answered as a String (a
process-owned `Array` cannot cross back); plus one overlap pair as written in the doit's frame at
128 MiB, timed in the same rounds as its forked twins.

**J.3, answered: both hand counts held.** Written at 09:19:58 before the census ran J.3's test of
rung 10 and before any `gc-log` run of rung 10; at 09:06 the census's `totals` line of the churn had
been read for the budget question (71 steps, 59 loads with 22 references, one store, two objects an
iteration), and that is said where the counts are. *The census*: 71 steps, 59 loads (code 11 / 9,
image 26 / 10, two sealed bindings, the page from `pages`), one store a barrier sees (the page, own
and old, the new `Array`, young, over a reference), two objects of 24 words at 32 B; matched on its
first comparison in both frames (09:22:57) after the test's first run (09:21) had stopped on the
test's own check: at 1 000 iterations `iterations := 1000` shares a literal slot with the sample's
1000, so rung 10's test runs at 1 001 and 3 001 iterations. *The copy*: rung 10 − unchanged = d (+23
at 128 MiB, +24 at 512 MiB and 1 GiB and in the doit's frame), unchanged − rung 1 = P × 19 002 + P +
2 + 149; all 616 loop collections of the smoke and the holds matched (12 of them against rung 1's
count from the other cells, their own control collecting nothing).

**Departures and choices.**

- *The runnable form* above, and *the overlap pair* (the integrator's ruling).
- *J.3's test at 1 001 and 3 001 iterations* for rung 10 (the shared literal), rungs 1 to 4 at 1 000
  and 3 000 as before.
- *H1's repeat* (the integrator's rule, fixed before the repeat's numbers): H1 (09:51:25 to
  10:10:42) kept 35 of its 45 cell rounds marked; its repeat H1r (11:29:15 to 11:43:23) 8, and is
  kept; H1's medians are in the section beside H1r's, never mixed. H2 (10:51:52 to 11:07:45) kept 21
  of 85 marked, under the third that would have repeated it. H2's quiet start waited 41 minutes (an
  operating-system media-analysis process), H1r's 21.5.
- *Cells without a loop collection* (rung 1 at a held 2 GiB and 4 GiB, both 1 GiB forms at 4 GiB),
  found by the smoke, are reported as read, as the brief fixes them.
- *The census's tables* were printed by the bench of a later commit, which differs only in printing
  a dash where a cell has no loop collection.
- *J.3's test's image* (a fix of the test, found by `scripts/check.sh` at 12:34): every test built
  its image in one directory per process, and the five tests run on threads of one process, so one
  test's rebuild met another's run (`truncated image`, rung 3's and rung 10's tests); each test now
  builds its own (`gc_census.rs`, `image()`). No count changed.

**Findings** (numbers only; `RESULTS.md` has every table):

- **The pause is what survives, to the word, and churn lengthens the copy of the same words**: every
  loop collection copies 147.7, 553.1 or 1 093.6 MiB; unchanged it pauses 48.7 to 49.9, 182.2 to
  189.4 and 362.2 to 374.2 ms (0.33 to 0.34 ms per MiB live, grid C's figure), churned 52.7 to 63.6,
  202.5 to 254.7 and 409.7 to 438.3 ms (0.36 to 0.46), the longest pause of a run 64, 258 and 428
  ms. At 128 MiB and 512 MiB the churned figure is higher where more was carved between two
  collections; reported beside the copy's hand count, not attributed further.
- **Time in pauses**: under today's rule 470 to 850 ms in 8, 2 and 2 pauses (10 to 21 % of elapsed);
  held at about 1.8 times the live set 799 to 1 054 ms (20 to 21 %), at 3.6 times 247 and 374 ms (7
  to 8 %) and none for the 1 GiB heap at 4 GiB.
- **The churn's cost to the mutator** (derived): 0.72 to 0.76 µs an iteration at 512 MiB and 1 GiB
  at every heap and in the doit's frame at 128 MiB; 1.29 to 1.38 µs in the forked cells at 128 MiB,
  whose census counts 154 to 174 further slot loads an iteration from the image's methods and class
  objects with the same 71 steps (reported, not examined: D75). The retained heap alone costs the
  mutator −0.05 to +0.05 µs an iteration.
- **The barrier's side**: one store an iteration, an old `Array` holder, a young `Array` value, over
  a reference; 6.25 to 6.56 × 10⁵ a second of the mutator's own time (4.62 to 4.76 × 10⁵ in the
  forked cells at 128 MiB), no initialising store. E step 3's derived figure, labelled so: F set
  with a record 1 978 to 2 076 µs a second, F set without one 546 to 573, K global 539 to 566,
  beside 78 to 266 ms of pauses a second where the loop collects.
- **What a whole-heap marker would face**, counts only: 19 359 525, 72 491 914 and 143 335 098 live
  words at every loop collection, while 4.62 to 6.56 × 10⁵ stores a second overwrite a reference. No
  marking time is estimated.

## Implementation notes of slice WS-P8.2 (ADR-031 E step 1, K row 3, L.1, L.2; D92; 2026-11-11)

**What was built.** No code: the counted reading of D92's counted samples with today's collector,
in `crates/mt-conformance/benches/RESULTS.md`, "The collector study's counted reading: today's
collector against D92's numbers (E step 1)". Its status line ("Counted (D92): rung 11's eight
programs and rung 10's three heaps; the controls are not counted"), the earlier readings' status
and the definitions were committed (a710450c) before the first hold. The commands and grids are
WS-P8.0d's (A11, B11, the same T1 to T5) and WS-P8.0e's (A10, B10), on main af4a54a6, whose
shipped binary is their file byte for byte (SHA-256 0d7a10d9…, `__TEXT,__text` 9107d897…), as are
`gc-log` and the image; three holds (H1 grid A11, H2 grid B11, H3 grids A10 and B10), none near the
repeat rule's third of marked runs; no census runs (the brief). No "to be verified" item of this
record is the slice's.

**The definitions** (fixed before any reading; the integrator's ruling on rung 10's setup): per
counted sample and condition, the longest pause (the most and the median of the runs' maxima) and
the time in pauses as a share of elapsed, against 50 ms and 5 % each apart. *Rung 10*: the loop's,
as the sample defines its reading; its setup's own `collectGarbage`, before the loop, is shown
beside it as "setup, not the loop's" and not counted. *Rung 11*: its timed commands print no pause,
so the longest pause comes from every `gc-log` record and the time in pauses is the `gc-log` runs'
median over the timed elapsed less the base, as WS-P8.0d read it.

**E step 1, read** (numbers only; the statement is in `RESULTS.md`):

- Rung 11's eight programs pass both numbers as the runtime stands, at both executors (the longest
  pause at most 12.10 ms, the time in pauses at most 2.06 %), and S and F at 64 and 512 MiB too.
- Rung 10's three heaps fail both numbers under today's rule. The 128 MiB and 512 MiB churn fail
  the pause number at every heap read (56.26 to 65.02 ms; 205.29 to 256.54 ms) and the share as
  well (8.19 to 19.66 %; 7.13 to 20.97 %): for these two samples "stop" and "the threshold rule
  alone" are closed, and E step 2 (WS-P8.5) reads them next. The 1 GiB churn fails both under
  today's rule and at 2 GiB (410.69 to 432.69 ms; 20.43 to 21.28 %); held at 4 GiB (3.1 % of the
  release machine's 128 GiB) it **passes by the run's length; its heap's collection is ~409 ms**: no
  collection falls in its 2 000 000 iterations, and its setup's collection pauses 408.66 ms.
- **The new readings repeat the earlier ones**, which keep their status (not counted) and stand
  beside them (L.2): the same collections in every counted cell, the most within −1.95 to +0.41 ms
  (rung 11) and −28.63 to +2.80 ms (rung 10), the share within −0.14 to +0.02 and −0.60 to +0.29
  points; no cell's pass or fail differs.

**Departures and choices.**

- *The smoke* was narrowed (each grid's command once, at one or two programs or heaps; 3.6 min under
  the measuring lock and `HOLD`), with the integrator's approval, so that WS-P8.5's builds waited
  less; the holds' minutes were projected from WS-P8.0d's and WS-P8.0e's holds of the same commands.
- *The earlier readings* were read from WS-P8.0d's and WS-P8.0e's records (WS-P8.0e's kept H1r for
  grid A10) by this slice's tool and definitions; their most, time in pauses and share equal the
  figures of their sections, which checked the tool before any reading.
- *The bench* is af4a54a6's (7985f918…), which differs from the one WS-P8.0e measured with only in
  printing a dash for a cell without a loop collection.
- *The holds*: H1 13:57:55 to 14:26:23, H2 14:48:02 to 15:12:12, H3 15:16:39 to 15:43:54; their
  quiet starts waited 10.6, 21.7 and 4.4 minutes; 9 of 83, 2 of 21, and 3 of 45 and 6 of 85 timed
  runs or rounds kept marked.

## Implementation notes of slice WS-P8.5 (ADR-031 E step 2, K row 6, L.2, N; 2026-11-11)

**What was built, on a branch that never merges** (N). Branch `ws-p8.5`, its last commit
51f5bec0: `mt_heap::gc_par`, today's stop-the-world copy run in parallel by the stopped workers
during the same stop, under the parallel executor; the reference executor keeps `crate::gc`'s serial
copy unchanged. ADR-030's sketch ("only `scan_all`'s copy parallel over the parked workers") and its
off-ramp 1 (WS-R1P), with the brief's constraints:

- *Forwarding*: a compare-and-swap of the from-space H0 to a busy mark (the GC mark and FORWARDED
  with address 0, which no other header carries during a copy), the copy, then the forwarding header
  (release); a loser waits for it and takes the winner's copy. A key deferred ephemerons wait on is
  released by the claim's winner alone, the index under a lock.
- *Space*: each thread fills copy chunks of its own, one open chunk per attempt label, carved off
  the to-space's bump pointer by its compare-and-swap; the threads' chunks sorted are the chunk
  table. A thread's chunk is the serial copy chunk over the thread count, the heap limit's tail
  budget shared.
- *Work*: scan ranges — each thread's frontier (Cheney's scan pointer per chunk) and slices of 256
  slots of larger pointer objects —, a shared pool that busy threads feed when another is idle and
  the pool is empty, a scan ending when every thread that joined it is idle with the pool empty.
- *Who copies*: the leader and the other workers, from where the round stopped them — a parked
  worker from its safepoint's spin (`Heap::park_if_requested`), a held idle one from its managed
  wait (`WorkerSlot::wake_helping`), whose thread the leader unparks (`unpark_if_held`) so that it
  does not sleep out its 2 ms idle slice; they find the job through the heap's job slot, one seat
  per worker but the leader, which the leader withdraws, waiting until nobody is inside, before the
  job ends. `--workers N` gives N copying threads (`SharedHeap::set_copy_threads`, from the
  session).
- *Serial*: the roots (on the leader, whose thread the weak policy's reports and the ephemeron
  roots' naming are), the weak policy's decisions, the ephemerons' fixpoint outside the scans, the
  symbol table, the weak pass, the merge of the chunks, the `IdTable` and the tag census; each timed
  per collection by the branch's `gc-log` (`threads=`, `prep_ns=` … `install_ns=`).
- *Windows' reservation arm* keeps the serial copy (its views are one thread's, re-taken after
  every carve; this slice reads the release machine alone).
- *A test knob of the branch alone*, `MANYTALK_GC_THREADS=N`: N copying threads, N − 1 spawned per
  collection, under either executor; no timed cell sets it.
- `gc_costs --only ladder --grid p10,p11` with `--control` and `--control-log` (main's binaries):
  both builds in every round, their order alternating by round; the slice's tools make the tables
  from its lines.

**K row 6's reading, answered** (ADR-030's sketch: "pause against live heap at 1, 4, 8 and 15
workers"). On rung 10's heaps (19.4 to 143.3 million words live) the loop's mean pause falls with
the copying threads to 1/3.7 to 1/3.9 of the prototype's one-thread pause at 4, 1/6.6 to 1/7.3 at 8
and 1/8.8 to 1/10.3 at 15, and to 1/3.9 to 1/4.1, 1/6.8 to 1/7.7 and 1/9.0 to 1/10.8 of main's at
the same worker count; the one-thread parallel code is within 1 to 4 % of main's serial copy.
ADR-030 B.3 judged, as general knowledge, that "parallel copiers reach about half to two thirds of
linear at this core count": here about 0.9 to 1.0 of linear at 4, 0.8 to 1.0 at 8 and 0.6 to 0.7 at
15 on these wide heaps; its row "pause ≥ 3× shorter" named W7 and W3, which this round's ladder
replaced (L.3: neither record's table applies as written), so it is information, not a verdict. On
rung 11's image (12.4 MiB) the pause per collection falls from about 3.9 ms (S) and 5.3 ms (F) to
0.9 to 1.7 ms at 4 to 15 workers, the speed-up 3.1 to 4.4 times and no further from 8 to 15 workers:
15 to 36 % of the pause there is serial, mostly the roots the leader traces alone.

**Departures and choices.**

- *The image save's collection stays serial* (the integrator's ruling): properties' restore test
  asserts that a saved heap and its restored image lay their objects out alike, and the loader's
  relocation is serial; it failed under `MANYTALK_GC_THREADS=8` before the fix
  (`gc_par::SerialCopy`). Only `manytalk build` saves an image; no timed cell does.
- *The copied words, aligned by GC stress*: under today's threshold rule the collections of two
  builds are not the same ones (the to-space's top includes the copy chunks' tails, laid out
  otherwise, so the next threshold collection falls at another allocation); the comparison with the
  serial collector's same collection is made with a requested collection every 10 000th allocation
  (`MANYTALK_GC_STRESS`), where both builds collect at the same allocations.
- *Three `check.sh` runs failed before the green one* (17:42:51 to 18:04:53 on 51f5bec0): at rustfmt
  and at the Windows clippy (the test helpers on the reservation arm), each fixed by a commit that
  leaves the binaries' code as it was (the measured commit's shipped and `gc-log` builds are byte
  for byte those of the commit before the second fix); and once on a test of main's, not the
  prototype's: `ToolSessionTest>>testClosesABusyActorWhoseTurnThenSettles` under `--parallel` at 15
  workers, "Expected 43628 but was 43630", which fails on main's shipped binary (af4a54a6) as on the
  prototype's when `manytalk test` runs it alone under `--parallel --workers 15 --seeds 1..3000`
  (first failing seeds 714, 115 and 11 on main, 371, 473 and 249 on the prototype); the test is
  unchanged and the race gets its own slice (the integrator's ruling); `RESULTS.md` has the command
  in full.
- *A collection after the loop*: one `gc-log` collection of the prototype (128 MiB held at 256 MiB,
  8 workers) fell after the forked `Task` had ended and copied 1 629 104 words; it is left out of
  the loop's readings, which the definitions (WS-P8.2's) take after the setup's requested
  collection.

**Findings** (numbers only; `RESULTS.md` has every table, "The collector study's parallel copying
on a branch (E step 2)"):

- **E step 2, per counted sample on the prototype**: rung 10's churn comes within 50 ms and 5 % at
  15 workers on every heap under both rules (the loop's longest pause 6.6 to 41.6 ms, the time in
  pauses 1.4 to 3.7 %); at 8 workers at 128 MiB and 512 MiB, the 1 GiB heap missing 50 ms by 4.5
  and 5.7 ms; at 4 workers at 128 MiB under today's rule alone; at one worker nowhere. Main's serial
  copy misses both at every worker count (55.4 to 420.3 ms, 10 to 21 %). Rung 11's eight programs
  pass on both builds at every worker count read.
- **The setup's collection**, not the loop's: at 1 GiB the first collection to copy the whole heap
  into its to-space takes 45.8 to 74.0 ms at 8 and 15 workers against 38.8 to 55.7 ms for the
  loop's; not root-caused (D75).
- **The threshold rule reads the prototype's to-space otherwise** (reported, not changed, by the
  integrator's ruling): the image's serial copy ends exactly at half of the 25 MiB threshold, the
  parallel copy's open per-thread tails above it, so the threshold grows to 50 MiB and T1 collects 6
  times against 16; and the `busy` growth reads the pause, so F at 15 workers keeps 50 MiB (58
  collections) where main reaches 100 MiB (41).
- **The mutator** moves in one place: the forked churn's own time at 128 MiB is 25 to 30 % shorter
  on the prototype at every worker count (its churn costs 0.71 to 0.80 µs an iteration, the other
  heaps' figure, against main's 1.30 to 1.38), the cell WS-P8.0e found slower than the same churn in
  the doit's frame; elsewhere within −4.9 to +1.4 % (rung 10) and −0.9 to +1.3 % (rung 11). Not
  examined (D75).
- **Every collection of the holds had its full thread count** (3 851 records of the prototype's
  `gc-log`); the busiest thread copied up to three times the idlest's words at 128 MiB with 15
  threads, 1.5 times at 1 GiB.

## Note of slice WS-Z1 (ADR-033 D.2; 2026-11-18): K row 2's census gains zoning's lines

The census of K row 2 (`mt_heap::gc_census`) gains zoning's counts, ADR-033 D.2's, in its own
module (`gc_census::zones`), with the nursery knob of ADR-033 A.8 in `gc-log` and `gc-census`
(`MANYTALK_GC_NURSERY`, `mt_heap::nursery`): each birth record keeps its object's survivals as
ADR-033's stage T ages them and whether an open attempt labelled it; the lines `zstore` (the stores
by the holder's and the value's survivals), `interval` (per interval between two collections the
stores, B.3's three states and, under both meanings of old, the records ADR-033 B.4 would make, the
remembered set's size, the slots a minor collection would read, buffers, pools and stores without a
buffer) and `collection` (the words copied, the image's, the first and second survivals, U, L_O,
the large young survivors, old weak objects and ephemerons with young referents, floating garbage).
The kind lines and the named lines are unchanged, and J.3's earlier hand counts hold; J.3's test
gains three tests of the new lines, counted by hand first. The readings are in ADR-033's notes of
slice WS-Z1 and in `crates/mt-conformance/benches/RESULTS.md`, "Zoning's counts".
