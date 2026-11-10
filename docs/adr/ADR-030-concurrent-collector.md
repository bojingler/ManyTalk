# ADR-030: The concurrent collector — a two-level collector that does not stop the world, beside the existing one: level one in a worker's context, level two global and partial, a forced collection as the only stop; the evidence and its stop rule, when it engages, the barriers, the contract for compiled code

Status: Proposed (2026-11-10; "defaults apply until the owner decides"; the owner's words to go on:
D82, D83, and the design input of 2026-11-10 quoted below). The design round of work stream R (step
R0 of `docs/engine-plan.md`). Documents only, no code changed. A concurrent collector is a goal
beyond conformance (§29: "A stop-the-world moving collector is sufficient for baseline
conformance"), so this round must be able to stop, and B says how. Date: 2026-11-10. Spec: §1.1,
§1.4, §1.6, §2.1, §2.2, §2.4, §3.2–§3.4, §4.10, §4.15, §4.21–§4.23, §6.8, §7, §16.7, §17, §20,
§21.2–§21.4, Part VI (§22–§26), §27.6, §28.1, §28.4, §28.5, §29 and §29.1 whole, §30, §32, §34.2,
§34.4; ADR-001 to ADR-029 with their amendments; roadmap decisions D1–D83.

## Context

**The owner's design input, verbatim (2026-11-10).**

"Still some thoughts for the collector design round: the basic idea is to have a collector that is
working independent and does not need to stop the world. The only stop would occur if the heap
allocator runs out of space (forced collection). The collector is two level: level one is working in
the context of a worker. We may even have them running as twins (tbd). Level 2 is global. The
collector does not need to collect everything in one cycle as this would anyway not be possible
without a world stop."

"One more important aspect: the concurrent gc does not replace the existing one and we still have to
figure out when it will be engaged. Obviously, it does not make sense on a one core CPU and may not
even below 4 cores."

"Regarding the time to run the tests: we may abstain from still testing the old GC while building
the new one."

This record takes that shape as its starting point (A) and says plainly where a word in it needs a
reading the owner should confirm (open questions 1 and 3) and where the premise differs from what
the record finds: a whole-space snapshot trace needs no world stop, only per-worker handshakes
(E.1); "in the context of a worker" cannot mean "the worker's objects", because workers are not
processes (D.1). Neither is a block: nothing in the specification or the evidence on record stops
the shape.

**The state of main (3cf717a8, 2026-11-10), verified.** ManyTalk 0.3.0 is released for macOS arm64
and Windows x86_64; `Cargo.toml`'s workspace version is `0.3.0`; image format 1, bytecode 2, runtime
layout 10 (`crates/mt-boot/tests/image_round_trip.rs:1055`); ADR-001 to ADR-029 accepted with their
amendments, ADR-029 "not built" (D81). The engine plan (D82) put the collector before the JIT.

**The collector today, verified at the source.** `crates/mt-heap/src/gc.rs`: a stop-the-world
semispace copy (Cheney; `SharedHeap::copy`, `collect_world` at `gc.rs:1031`), one leader copying
while every other worker is parked or held with its roots lent (`crates/mt-heap/src/handshake.rs`).
A reference is `base + 8 · word_index` into one of two semispaces `SPACE_STRIDE` = 2³⁶ bytes apart
(`space.rs:42`), and every collection relocates every reference (ADR-006 hook 10). Mutators pay no
collector barrier: `SharedHeap::set_slot` (`crates/mt-heap/src/lib.rs:960`) is a relaxed store.
Allocation: a per-worker TLAB of the active space; a collection is led by the worker whose
allocation found the space above its threshold (`alloc.rs`, `Heap::alloc_with`). GC points are
allocation sites, the attention polls at sends and backward jumps, quiescence sites and managed
waits: "no oop lives in a Rust local across it" (`Interpreter::quiesce`,
`crates/mt-interp/src/lib.rs:1815`). Every object lies in exactly one chunk, labelled with its
attempt (`space.rs:77`); a weak object's and an ephemeron's treatment, the symbol table and the tag
census are settled inside the copy (ADR-023; ADR-022 J row 5).

**What is measured, verified in `crates/mt-conformance/benches/RESULTS.md`** ("Garbage collection
(§29.1, D31: `gc_costs`)", last section line 25946; 0.3.0's candidate, L0): pauses over live heaps
of 10 MB, 100 MB and 1 GB — a synthetic graph of 144-byte Arrays held by the invoker, one worker to
fifteen — read 7.1 to 7.5 ms, 38.9 to 39.9 ms and 352.8 to 366.6 ms, 0.30 to 0.34 ms of pause per MB
live, almost independent of the workers; the base pause of the booted image's own heap (12 to 14 MB
live) 3.6 to 3.7 ms; ten thousand live obligations among the roots 0.3 to 2.6 ms; allocating
callbacks 8.1 % of the time in pauses on 4 workers, 12.3 % on 8 and 13.2 % on 15 (4 collections);
the soak's selection 4.98 % of the tests' time (298 collections of 4.05 ms). So a synthetic 1 GB
heap is on record; **what is not on record is a realistic heap's shape, roots and mutator activity**
(B.2).

**Three structural facts decide the design, verified at the source.**

1. **Authority already sees most of what a thread-local collector's write barrier exists to find.**
   Every crossing goes through the boundary engine (`crates/mt-authority/src/boundary.rs`; §7): a
   reference-free completed value passes in O(1), a value's fields are walked, a process- or
   actor-owned reference is rejected (rules 0, 2, 5). Stores into shared locations run
   `shared_store_check` (`barrier.rs:483`, `write_shared_slot` at `:946`), stores through a lease
   `validate_store` (`:807`). A structured child's default storage has an `escaped` mark set when
   the engine admits an object of it for a target above it (ADR-018 A9.1; `batch.rs`,
   `fresh.rs:920`).
2. **Objects carry their owner in their header, allocations carry a tag,** and the runtime's own
   objects for an execution take the home or default-lease tag (`Interpreter::runtime_tag`,
   `crates/mt-interp/src/allocation.rs`, ADR-018 C.2 as amended), so "this object belongs to this
   process or actor" is a fact the runtime already keeps.
3. **Per-attempt chunks are labels already.** An attempt's allocations go to chunks labelled with
   it, attached to the worker that runs its process only while it runs, relabelled at commit and
   discarded at abort (ADR-019 B.8, `alloc.rs`, `space.rs`'s `ChunkTable`).

## Decision

### A. The shape and the family (the owner's input; item 3)

**A.1 The recommendation, in one paragraph.** ManyTalk gets a **two-level concurrent collector
beside the existing stop-the-world collector** (the owner's 10:03; F). **Level one** covers the
young objects of one *allocation domain* (a process or an actor) and runs in the worker that is
running that domain, at that domain's own GC points: no other worker waits, because no other party
can hold a reference into that space — authority sees every way out (D). **Level two** is a global
background collector over everything else: concurrent marking (a snapshot taken by per-worker
handshakes) and reclamation of whole chunks, never moving an object (E). **The forced collection** —
the only stop of the world — is the existing collector, unchanged, run when the allocator is out of
space (F). It is also the only compaction, and it serves the reference executor and machines below
the engagement threshold (H). Objects move only at level one (inside their own domain) and in the
forced collection; **nothing another worker can hold ever moves outside a world stop**, so Rust
locals stay exactly as sound as today (L).

**A.2 The map.**

| | Level one | Level two | Forced collection |
|---|---|---|---|
| Covers | one domain's young chunks (D.1) | the global space, one snapshot per cycle (E.1) | everything, one stop |
| Runs | on the worker running the domain, inside an allocation or poll | background thread(s) beside the workers (E.5) | the requester, as today (`collect_world`) |
| Who waits | that domain's process only | each worker for one handshake at its own poll, one at a time | every worker |
| Moves objects | yes, inside the domain's level-one space; promotes survivors (D.4) | never | every live object (today's copy) |
| Barrier | one store test (D.3) | one test on the store path while marking | none |
| Trigger | the domain's budget | the global space's occupancy | the allocator out of space (F) |

**A.3 The families, as comparisons (item 3).** Numbers below that come from other systems are
general knowledge, labelled so, a reason to measure here and nothing this record relies on.

| Family | Pause | Mutator cost | What it would mean here | Verdict |
|---|---|---|---|---|
| Parallel stop-the-world copying (D31's open question) | ∝ live ÷ copiers; the serial fraction shrinks, the stop stays | none | a work-stealing `scan_all`, every copier a parked worker | **a comparison and an off-ramp** (B.3 outcome 1): no barrier, no shape change, and the spike reads what it alone would give |
| Generational (nursery + old, stop-the-world) | minor ∝ survivors; major ∝ live | a store barrier on every reference store | a global nursery shared by the workers | inside this shape level one *is* the nursery, per domain instead of global, and needs no stop |
| Concurrent marking + short parallel evacuation | ∝ evacuation set; needs remembered sets for it, or a pause ∝ live | store barrier (SATB) and remembered-set upkeep | a region heap; G1's shape (general knowledge) | **partly adopted**: level two's marking, without evacuation and so without remembered sets (E); evacuation stays with the forced collection |
| Fully concurrent copying | near-constant | a load barrier on every reference load, in the interpreter, the primitives and every Rust local | address-keyed structures (`Attempt::owns`' ranges, the ID table) rebuilt around moving objects while other workers run | **rejected**: it needs what ownership already gives level one for free, at the highest soundness and JIT cost; no pause target this record proposes needs it |
| Ownership-partitioned heaps (Erlang-style, every process its whole heap) | ∝ one process's heap | none for owner-only objects | every object lives in its owner's heap | **no**: retained aliases (§4.15.6), lent storage and embedded references (§1.4) cross owners, and mutable state must not be duplicated; level one is its sound part |

**A.4 What the first stage does for the last.** Level one is useful without level two (B.3, W's
off-ramp 2), and neither needs parallel copying; the forced collection is today's code. The stages
are: **evidence → level one → level two → transactions and Level 0 under both → the engagement
default** (W). Engine plan section 6's R1 ("parallel copying first") becomes a question inside the
evidence: built only on outcome 1 or if forced collections are measured to matter (B.3, U).

**A.5 What could block the shape, checked.** §29's "one tracing domain" (N.5, read there); "All
retained references participate in relocation" (level one finds every retained reference by I1, the
forced collection by today's root walk); "Abort permits reclamation only after affected execution
has stopped accessing discarded state" (M.1); §3.3 sequential consistency of shared cells
(untouched: the marker reads with relaxed loads and never writes a program-visible word, O.1); §4.10
(no check is removed: the escape checks are the existing boundary rules). None blocks it. Two are
readings the owner confirms: level one's unit and level two's partiality (open questions 1 and 3).

### B. The evidence first (item 1)

**B.1 The principle.** ADR-029's model never calibrated. So: **real time on real code, thresholds
fixed before the numbers exist, no modelled clock**. A census counts what the shipped runtime does;
prototypes on branches are measured in real time; a bounded look is bounded (D75). Nothing below is
a reason to build beyond its rule.

**B.2 The slices (stream P; none merges a collector).** All on the release machine under the
measuring lock and the HOLD quiet-window protocol, ADR-028 L.3's method where it applies.

*WS-P8.1, the level-one census (size M; the first thing measured, the owner's words: "how much
allocation dies at level one's boundary and how much escapes, by workload").* A never-shipped cargo
feature `gc-census` (`#[cfg]` on every line, text byte-equal without it, `scripts/check.sh` lints
it; the method of `level0-bound`, ADR-029 A.2). It instruments the shipped runtime and changes no
collector:

- per allocation: the allocating domain (process, actor), its kind (home, default lease, explicit
  lease, explicit region, shared or region 0, runtime tag), words;
- **per domain, at each level-one boundary** — the domain's end and a budget of 64 KiB, 256 KiB and
  1 MiB of its allocation — a real trace from its real roots (`Process`' `Roots`, the actor record)
  through the objects it allocated, counted, nothing moved: the words reached;
- **per escape channel of D.2**: how many of the domain's young objects cross, in words;
- **per reference store** (the barrier's frequencies): holder young or older, value young, older or
  an immediate, by mode.

The workloads, none invented: **W1** the reference suite (`manytalk test --reference`), **W2** the
stage-6 soak's selection on 15 workers, **W3** G.5's allocating callbacks and futures (`gc_costs`'
`rate`), **W4** `verify corpus --fixpoint --parallel`, **W5** actors: the actor suites and a
scripted `serve` session (one `tools/browser_legs.py` leg), **W6** transactions
(`Conformance-Transactions`, `tx_costs`' loops), **W7** the realistic heap: see below.

*WS-P8.2, pauses on realistic heaps (size S to M).* A new `gc_costs` section `realistic`. **W7**:
the in-image compiler's parse trees and method models of every method of the image, kept live in a
`Dictionary` per iteration (K iterations) — the corpus's own data with its real mixture of small
objects, arrays, strings and symbols, **no corpus invented** — scaled by K to live heaps of about 64
MB, 256 MB and 1 GB, with 1 000 parked processes holding deep stacks as the roots' share (the
existing `roots` kinds). Rows: pause against live heap and roots, the share of time in pauses and
the serial fraction at 1, 2, 4, 8 and 15 workers, for W1 to W7. The compiler selectors are the
slice's to name (corpus choices).

*WS-P8.3, the barrier spike (size S; `spikes/collector-barrier`, stream P's).* J's candidates
compiled as generated code would pay them, beside a no-barrier baseline: a tight store loop and a
dispatch-bound loop, arm64 on the release machine and x86-64 on the owner's Windows machine (Y). The
form of `spikes/authority-barrier`. Results go into J's table.

*WS-P8.4, the level-one prototype (size M; a branch never merged, as WS-P7.4's).* Level one for
`Plain` under a build feature: per-domain budgets, the copy, an escape treated as "freeze the
domain" (D.4) and the existing collector for the rest, enough to run W1 to W3 and W7 in real time at
1 to 15 workers, with its barrier in place. It gives the rows no census can: pause share,
throughput, level-one pause lengths, and mutator cost at one worker.

*WS-P8.5, the parallel-copying prototype (size S to M; a branch never merged).* Only `scan_all`'s
copy parallel over the parked workers (the comparison A.3 owes): pause against live heap at 1, 4, 8
and 15 workers on W7 and the `rate` row.

**B.3 The stop rule, fixed before any number exists.** `dead(W)` is the share of the words W
allocates (after boot) that are unreached at their first level-one boundary at the 256 KiB budget;
`pause(W, k)` the share of W's time in pauses at k workers; `seen` means read on the release machine
at L0 and L1 (ADR-026 A.1's two layouts) with its spread stated.

| Reading | Test (fixed now) | Meaning |
|---|---|---|
| L1 pays (census) | `dead` ≥ 70 % on each of W2, W3 and W4, and words escaping by D.2's channels ≤ 15 % of the words allocated on each of W1 to W4 | the young objects die where level one can reclaim them |
| L1 pays (real time) | P8.4 on W3's allocating callbacks at 15 workers: pause share ≤ 0.4 × today's (13.2 % → ≤ 5.3 %), and at one worker the barrier's cost ≤ 3 % on `platform_costs --only interp`'s geometric mean and ≤ 5 % on the reference suite, and a level-one pause ≤ 1 ms at the 99.9th percentile | the census's promise is met on real code |
| Parallel copying pays | P8.5 on W7 at 1 GB and W3 at 15 workers: pause ≥ 3× shorter | the comparison |

| Outcome (read in this order) | Then |
|---|---|
| **2. Two levels**: L1's two rows hold | level one is built (R1); level two follows on C.3's rule after R1 (off-ramp 2 = level one and the forced collection alone) |
| **1. Parallel copying only**: L1 fails a row, parallel copying pays | off-ramp 1 (W.3): build parallel copying alone (size M), no barrier, no concurrency; the goal "a concurrent collector" recorded as parked, with the numbers |
| **0. Stop**: L1 fails a row and parallel copying does not pay | the numbers recorded, nothing built, the existing collector stays (off-ramp 0) |

A reading between the thresholds (for instance `dead` of 65 %) is not "close enough": the outcome is
the table's and the owner may decide otherwise with the numbers before them.

**B.4 The engagement crossover** (H; the owner's hypothesis "may not even below 4 cores"). P8.4 and
the existing collector at 1, 2, 3, 4, 6, 8, 12 and 15 workers, W2 and W3, wall time and the pause
share, both layouts: the crossover **T** is the smallest worker count at which the prototype's wall
time is no slower than the existing collector's beyond the spread. **The release machine cannot pin
threads to cores** (ADR-029 E.2: macOS offers a thread its QoS, no affinity), so its row is
`--workers N` on a machine with 16 cores, and the machine's idle cores absorb the marker and the OS:
that reads the cost of level one alone, not a 3-core machine. The honest low-core rows come from
**the owner's Linux machine under `taskset` and the owner's Windows machine under
`start /affinity`** at 1, 2, 3, 4, 6 and 8 cores (machine time in Y). The record's T is the larger
of the machines' crossovers; the rule (H) reads T.

### C. The honest expectation (item 2; ADR-028 L.2's form, for the README and the CHANGELOG)

**C.1 What it buys.** Parallel allocation-heavy work stops being limited by stop-the-world
collections: today's 13 % of the time in pauses on 15 workers should fall to a few per cent, because
most young objects die where a worker can reclaim them without anyone else stopping. No more stops
of the world except when memory truly runs out; pauses of a domain's own work bounded by its budget,
independent of the live heap; level two reclaims the global space in the background.

**C.2 What it costs.** A store test on every reference store when engaged (priced in J; not charged
when not engaged, R), a marker thread taking part of a core (E.5), memory headroom: level-one spaces
per domain and floating garbage until the next cycle (E.1), weak references and idle actors
reclaimed later than today (N.1), and a forced collection when the space runs out, which still
pauses every worker for time proportional to the live heap. It is not expected to help a program of
one worker, or a program whose allocations outlive their domain.

**C.3 Level two's own rule.** After R1 is built, WS-P8.6 reads how much the global space grows under
W5 and W7 with level one and the forced collection alone: if the forced collections stay within the
owner's limit (open question 6) over a long run (one hour of W5, W7 at 1 GB), level two is not built
(off-ramp 2): the expectation then says "the concurrent collector reclaims young objects without a
stop; long-lived garbage waits for a forced collection".

**C.4 The sentence for the README, should the shape be built:** "On machines with enough cores,
ManyTalk reclaims most short-lived objects per worker without stopping the others and reclaims the
rest in the background; the stop-the-world collector remains for one- and few-core machines and as
the safety net when memory runs out."

### D. Level one: its unit, who can hold a reference into it, what is left

**D.1 The unit: the allocation domain, in the worker's context (open question 1).** Workers are not
processes: a process migrates between workers (ADR-015 H1), a worker runs thousands of processes in
quanta, TLABs and attempt chunks are per worker, ownership per process. A nursery keyed by the
worker would hold objects whose frames another worker is running the moment a process is stolen. So:
**level one's unit is an allocation domain**: a process, with its home region or default lease
(ADR-018 A9.1), or an actor's home (a turn process runs under it, ADR-017). Its **level-one space**
is the set of chunks its allocations filled since its last level-one collection, held by the
domain's record (`Process`, or the actor record between turns), carved from a per-worker chunk pool
(I.2). The work runs **in the context of the worker that is running the domain, at that domain's own
GC point** (its allocation or its poll): that is the sense of "level one is working in the context
of a worker". Like an attempt (ADR-019 B.8), the domain's current chunk is attached to the worker
for a quantum and detached at the quantum's end; a stolen process takes its chunk list with it,
nothing else moves.

*What goes into it*: requests with the domain's own home or default-lease tag, the objects the
runtime creates for the execution (`runtime_tag`, closures, exceptions) included. **Never**: an
explicit lease's or an explicit region's storage, shared regions and region 0, `Tag::RUNTIME`
protocol objects (`BoundaryKinds`: `Future`, `Process`, cancellation capabilities), an interned
Symbol, a method's code: those allocate in the global space directly, as `outside_attempt`
allocations do today.

**D.2 Who else can hold a reference into it, and what already sees it (the owner's question).**
Invariant **I1** (O.1): a reference into a domain's level-one space is held only by the domain's own
frames and locals, its own level-one objects, its own remembered slots (D.3) and its own attempt
records. Every way out of the domain passes one of these existing checks; each row says what level
one adds at it:

| Channel | Existing check that sees it | What level one does there |
|---|---|---|
| Shared cell, region-0 or shared-region store (§4.14) | `shared_store_check` / `write_shared_slot` (boundary engine, `Recipient::Shared`) | **escape** of the validated value (below) |
| Task, future, scope, collection arguments and captures (§6.8, §7) | boundary validation (`capture.rs`, `structured.rs`, `primitives/concurrency.rs`) | escape |
| Results, failure exports (§19) | `validate_result`, the trusted encoder (a reference-free value copied out, ADR-016) | escape; at the domain's end a Cheney from the result closure (D.4) |
| Actor messages and replies (§15) | boundary validation (`actors.rs`) | escape |
| A store through a lease, an admitted identity object of default storage (ADR-018 A9.1) | `validate_store`, `validate_store_into`, the `escaped` mark (`fresh.rs:920`) | freeze (below) |
| Exclusive and read-only borrows, grants, allocation leases to children (§4.15, §4.21) | acceptance under the tables' write lock with a cache flush (H3; ADR-018 B.3) | the lender's level-one space is **frozen** before the acceptance (below) |
| Transfer publication (§4.17–§4.18) | the unit's walk and retag inside a world stop (H4, §7.5) | the unit's level-one chunks frozen first |
| A family's frozen parent view (ADR-020; H9) | the family's lock | the parent's level-one space frozen before members start |
| A Level 0 attempt's operands (§22–§25; ADR-022 D) | the issue: operands are resolved values or the shell's own | M.3; `--level0` is refused when engaged until R3 |
| Method install, class definition (§28.3, H7) | the code-modification boundary | the installed objects allocated global; a compile's literals frozen |
| Process migration, helping | H1 | nothing moves: the chunk list follows the process |
| Deferred references (§25) | never stored in the heap (`Oop::is_deferred`) | not a reference into a space at all |
| Runtime records (ledger, scheduler, tables), reflection | built only from validated or runtime-created references | none: they hold what the rows above already made global; a domain's own record (its `Process`, an actor record's behaviour) is that domain's root (D.4) |

**Escape** is by the object's BRANCH. A **value** crossing is **copied out**, closure and all (the
engine has already walked it): a value has representation identity (§1.1), so the two copies are
unobservable, and the original stays in level one until it dies there. Its cost is bounded by what
the census reads (B.2). An **identity object** cannot be duplicated, so it is **frozen**.
**Freezing** a domain's chunks (or a unit's) is O(chunks): their kind-table entries (I.2) are
changed to global, in place; nothing moves; the domain continues in fresh chunks. It is the
conservative answer at every row above that names it, and the census counts how often it happens.

*Reference-free values:* the engine's O(1) pass (rule 0) stays O(1) for validation; the copy out is
the closure's size, the value and any values it embeds, in level one. *A validation that fails*
fails before anything is promoted.

**D.3 What is left, and only what is left: older storage of the same domain.** A process storing a
young object into its own older object (`items at: i put: x` where `items` was promoted, frozen or
came from the image) is admitted by the owned path of `barrier::write_slot` (`Admit::Owned`,
`barrier.rs:905`) with no check that could tell the object's age. **This is the one case the
authority model does not catch**, the classic generational store. So, when engaged, a reference
store tests: holder not young and value young → the slot is remembered in the domain's **remembered
set** (a `Vec` in its record: roots for its next level-one collection). The test's form and cost is
J's. A remembered slot needs no other reader's cooperation: a holder of the domain is read only by
the domain (a grant freezes first, D.2). Should a domain's remembered set overflow a bound, the
domain freezes (D.4).

**D.4 One level-one collection** (the budget hit, at the GC point, or the domain's end):

1. Roots: `Process`'s roots (frames, stack, handlers, bindings, attempt records) or, for an actor
   between and during turns, its record's own fields (behaviour, name, environment); the primitive's
   lent roots as at any allocation today, the interpreter's `scratch`, the remembered set. Nothing
   else, by I1. If the domain is **frozen for good** — its remembered set overflowed, or a mode says
   so (M) — the collection only flips the kind of its chunks to global and returns.
2. Cheney over the level-one from-space into its twin space (D.5). A survivor of its second
   level-one collection is **promoted** — copied into a global chunk from the worker's promotion
   buffer — with its kind set global; a slot of a promoted object that still refers into the
   level-one space joins the remembered set; forwarding is written into the from-space object's H0
   (the domain's own storage, no other thread can see it, K). Rust locals: rooted as at every GC
   point, unchanged (L). **While a cycle is on** (E.2), each promoted object's references into the
   global space are pushed to the marker as the copy writes them, since the handshake reads only
   level-one objects.
3. Every frame slot, every level-one slot, every remembered slot rewritten; the from-space chunks go
   back to the worker's pool, whole, at once.
4. At the domain's **end** (settlement): the result's closure promoted in one Cheney with the
   remembered slots as roots, everything else dropped in O(chunks). Most allocation should die here
   (what B.2 measures).

**D.5 Twins (open question 2).** Readings of "we may even have them running as twins":

| Reading | Needs | Costs | Verdict |
|---|---|---|---|
| (a) Twin **spaces**: each level-one space is a from/to pair, alternating at each collection | nothing beyond D.4 | a copy reserve of the live young data | **recommended**: D.4 is written this way |
| (b) Twin **threads**: each worker has a collector thread doing level one concurrently beside it | a load barrier or a concurrent-copying protocol inside level one, since the mutator would run during the copy | twice the runnable threads against cores (the release machine has no SMT; the owner's Windows machine does); the soundness risk A.3 rejected | not recommended; only if P8.4 reads a level-one pause above the target with spare cores |
| (c) A twin **thread for parked domains** (a helper that runs level one for domains not running, in idle time) | locking a parked domain's slot, as the marker does (E.2) | small | a later lever (`after the evidence`), not designed now |
| (d) Twin **ages**: two nursery ages by survivor chunks | the promotion rule of D.4 | none extra | is reading (a)'s step 2 |

### E. Level two: global and partial

**E.1 What one cycle covers (open question 3; the owner's "does not need to collect everything in
one cycle").** There are two readings, and they differ in cost:

- **Temporal partiality (recommended).** A cycle takes one snapshot of the whole global space and
  reclaims what was unreachable at that snapshot. Everything that dies during the cycle — all
  floating garbage — waits for the next cycle; chunks with some survivors wait for the forced
  collection. That is "does not collect everything in one cycle", and it costs nothing beyond the
  store test.
- **Spatial partiality.** A cycle covers only a part of the global space (some blocks). Then
  references into the part from everywhere else have to be known: a remembered set over the global
  space kept by a store barrier between parts (what G1 keeps, general knowledge) and a way to
  reclaim cycles spanning parts: it needs everything level two otherwise avoids by not moving
  objects.

**The record's reading of the owner's premise:** a snapshot of the whole space does **not** need a
world stop, only one handshake with each worker in turn (the classic on-the-fly result, general
knowledge, here tested by the model of O.2); what it cannot do is reclaim, in that cycle, what dies
during it. The owner's conclusion stands for that reason.

**E.2 A cycle.** Started when the global space's occupancy (what is carved, less what level one and
earlier cycles returned) passes **50 %** of `capacity` — the rule of `collect_world` read as a
fraction —, by the marker thread (E.5); the concrete pacing waits for P8.6.

1. *Barrier on.* The global word `marking` is set; a first per-worker handshake (an attention bit at
   each worker's own poll) turns on its store test's SATB half (J.3) and retires the worker's
   current global allocation chunk, so that global allocation after it lies in black chunks (step
   3); no worker waits for another.
2. *Roots, per worker.* A second handshake: each worker, at its poll, pushes what its running
   domain's frames, stack, level-one objects and interpreter roots reference in the global space.
   Parked domains are scanned by the marker under the scheduler slot's mutex (the lock
   `Scheduler::trace_roots` takes today, `scheduler.rs:4029`; a domain that wakes takes the same
   lock) and an actor between turns under its record's lock. Runtime structures — the ledger, the
   authority tables, the class table, the symbol table — are scanned under their own locks; today
   they are walked only in a stop, so R2.1 audits each traversal, and a structure with no lock or a
   walk that assumes a stop gets a lock or is scanned at a handshake.
3. *Concurrent marking.* The marker pops references: a global object (the kind table says so) is
   claimed by a compare-and-swap of its bit in the side **mark bitmap** (I.3), its slots read with
   relaxed loads (ADR-015 §5.5) and pushed; a reference into level one or a discarded chunk is not
   followed. A global chunk carved during the cycle is **black** (all its objects live for this
   cycle), and so is a chunk **frozen** during it: a freeze while a cycle is on first runs the
   domain's step-2 scan, so that the frozen objects' references are pushed.
4. *Termination.* A third handshake flushes each worker's SATB buffer into the marker's queue; when
   the queue and every buffer stay empty across a handshake, marking is done. The handshake that
   follows turns every worker's SATB half off and drops, per domain, the remembered entries whose
   holder is unmarked and not black: that holder is unreachable (SATB), its slot no root, and its
   chunk may be reclaimed.
5. *Reclaim.* A global chunk with no mark bit and not black is returned whole to the chunk pool, its
   kind-table entry reset; the bitmap is cleared lazily at the next cycle's start. Nothing else is
   freed, nothing moves, no slot of any object is written by the marker.

**E.3 How references across the parts stay known.**

| From → to | Known by |
|---|---|
| global → level one | the domain's remembered set (D.3); only that domain can create it |
| level one → global | scanned at the roots handshake; a store made after it holds a value live at the snapshot or allocated after it |
| one domain's level one → another's | none, by I1 |
| global → global | the snapshot, kept honest by SATB (J.3) |
| runtime structures | scanned once per cycle at step 2 under their locks; what they gain later was already live or is allocated after the snapshot |

**E.4 Everything unreachable is reclaimed eventually (the owner's condition).** By the forced
collection at the latest (F), and earlier as follows: level one's garbage at the domain's next
collection or end; global garbage by the next cycle after it becomes unreachable, when its chunk is
wholly dead; garbage in a partly-live chunk by the forced collection; weak referents, ephemerons,
the tag census's proof, the symbol table's weak entries and unreachable idle actors by the forced
collection or a `collectGarbage` request (N.1), whose semantics today assume a complete pass and
keep it.

**E.5 Where the work runs.** Level one: on the worker, no extra thread. Level two: one background
marker thread by default, started only when engaged. Workers default to cores − 1 (ADR-011 A.2), so
the release machine's sixteenth core (and, at utility QoS, an efficiency core) is what the marker
spends; P8.2's rows and U read what it costs.

### F. The forced collection (the only stop)

**F.1 What "out of space" means.** The allocator cannot carve a chunk within the threshold:
`Space::acquire` fails, the free-chunk pool (I.2) empty — the condition of today's
`reserve_after_collecting`. Requested collections (`RuntimeDiagnostics collectGarbage`, the stress
mode, image save, a full actor table's `reserve_actor`) go the same way, as today.

**F.2 What it does.** **Today's code, unchanged in substance**: the requester leads
`collect_world(Cause::Full)` under the handshake's stop (handshake.rs), the existing
`SharedHeap::copy` copies every live object. Beforehand, any running level-two cycle is abandoned
(its bitmap dropped); every domain's level-one chunks are among the from-space (a copy needs no
table of them beyond the chunk records). Afterwards every survivor is in the global space, level-one
spaces are empty, remembered sets cleared, the kind table rebuilt from the new chunk table. The
serial copy stays as long as U's numbers do not ask otherwise; a parallel copy (B.3 outcome 1) is
then a separate decision.

**F.3 What it serves**: the reference executor always (H.3), a machine below the engagement
threshold, a `collectGarbage`, an image save, every weak and census obligation (N).

**F.4 How often before the design counts as failing (open question 6).** Default: on W2, W3 and W5
no forced collection in steady state; on W7 (the retained heap) at most one per minute of a long run
and under 1 % of its time. More than that and the design is failing the keep rule (U): the fix is
the level-two pacing or the budgets; if none fixes it, off-ramp 2 or 3.

### G. What "does not stop the world" allows, plainly (the owner's question)

The collector causes **three kinds of waits** when engaged, and only the third stops every worker;
the fourth row is not the collector's.

| Wait | Who waits, for what | How long | Stops the world? |
|---|---|---|---|
| Level one | the domain's own process, on its own worker, at its budget or end | ∝ its live young data, ≤ 1 ms at the 99.9th percentile as the target (U; open question 5) | no |
| Level two's handshakes (three per cycle, E.2) | each worker separately, at its own next poll, for its own roots | a poll, plus scanning its running domain; the target is U's | **no global stop**, but it is a per-worker handshake: every worker must answer; a worker in a long primitive delays only the cycle, never another worker |
| Forced collection | every worker | ∝ live (today's) | **yes**, the only one the collector ever causes |
| The runtime's non-collector rounds: authority quiescence, transfers, code modification, image save (ADR-011 A.2 step 6, ADR-015 H2) | every worker, microseconds | unchanged by this record, and not collector stops | yes, and they stay |

If the owner reads "does not need to stop the world" as forbidding the per-worker handshakes too,
the design has no answer: a snapshot needs each worker's roots and a moment the barrier is on. The
record says so here for the owner to judge; open question 3 carries it.

### H. Two collectors and when the concurrent one is engaged (the owner's 10:03)

**H.1 Two collectors, one binary, chosen once per process.** `--gc=stw`, `--gc=concurrent` and
`--gc=auto` (the default after R4, until then `--gc=stw` is the default and nothing engages
unasked). `stw` is today's collector in all respects. `concurrent` engages this record's collector.
`auto` reads the rule. The corpus sees it as `RuntimeDiagnostics collector` answering
`#stopTheWorld` or `#concurrent` (names corpus choices, ADR-022 A.1's form).

**H.2 The rule for `auto` (open question 4).** The concurrent collector engages when both hold:

- **Cores.** `P ≥ T`, P the performance cores this process can use: `hw.perflevel0.physicalcpu` on
  Apple Silicon (12 on the release machine, the 4 efficiency cores not counted); physical cores
  within the process's affinity on Windows and Linux (`tools/machine.py topology`'s counting,
  implemented in `mt-platform`), SMT threads not counted, Windows as `available_parallelism` reads
  it (one processor group). T is B.4's measured crossover, **4 until measured**.
- **Workers.** `W ≥ 2` for the session's worker count, which is settable (`--workers`) and defaults
  to cores − 1; a single-worker session has nothing to gain and never engages.

The rule reads **neither the heap's size** (not knowable at start-up, and level one pays on small
heaps too) **nor anything at run time**. The user overrides it with `--gc=stw` or `--gc=concurrent`,
both accepted on any machine (below T a warning at start-up, no refusal).

**H.3 Which collector does what.**

| Situation | Collector |
|---|---|
| `--reference`, the reference executor (the oracle; P) | the existing one, always; `--reference --gc=concurrent` is a usage error (exit 2) |
| `manytalk build`, boot, image save | the existing one |
| A machine below T, or `--gc=stw` | the existing one |
| `--gc=concurrent`, or `auto` above T | level one and level two; the forced collection is the existing one |
| `manytalk test --level0…`, before R3 | `--gc=concurrent` with `--level0` is a usage error until R3 (M.3); then allowed |

**H.4 When it is chosen.** Once, at start-up, before the heap is created (`HeapConfig` gains the
choice). Switching at run time would need: at a world stop, every domain's level-one space flushed
(the forced collection does exactly that), the store test's code path swapped for every process at
its next `Step::ModeSwitch`, the side tables created or dropped, a marker started or stopped. It is
possible, and **the record does not recommend it**: no workload on record changes its core count at
run time, it would need its own tests, and a switch at a forced collection could be added later
without changing this record's interfaces.

**H.5 What is the same under both.** One object format (the header words are unchanged, K), one
image format (I.5), the same two semispace reservations (I.1): an image runs under either; `verify`,
`inspect` and `RuntimeDiagnostics` unchanged. The side tables and the marker exist only when
engaged.

### I. The heap's shape (item 4)

**I.1 The two semispaces stay.** One reference form (`base + 8 · word_index`), `SPACE_STRIDE` and
the reservation of `max_words` words per semispace do not change. The forced collection is a copy
from one semispace to the other as today, so every semispace reservation ADR-024 to ADR-027 built
keeps its code, and an image relocated at load lands in the active semispace. Under the concurrent
collector the active semispace is simply **the address range the heap uses**; nothing else uses the
other until a forced collection flips them.

**I.2 Chunks: a per-worker pool, the level-one spaces, a kind table.** Today's chunks stay the unit
of carving (the bump pointer of `Space::acquire`, committed ahead of use on Windows, ADR-027 B.1).
Under the concurrent collector a chunk that level one or a cycle freed goes to a **free-chunk pool**
(per worker, size-classed by chunk size) and is reused before the bump pointer moves; recycled words
are filled at allocation, as every allocation is today (`alloc_with`), so recycling zeroes nothing.
A **chunk kind table**, one byte per 4 KiB of the heap's virtual range (both semispaces, so that the
test's base is a constant of the heap; the table is virtual, only its used part touched), created
only when engaged, says of a word's chunk: *free, global, level one*. Level-one chunks are at least
4 KiB, the granule, so one chunk has one kind; freezing or promoting a whole chunk writes its
entries; the marker and the store test read them. Chunk metadata stays in the chunk table for global
chunks and in each domain's list for level-one ones; `from_chunks` at a forced collection is their
union. The table's sorted order is the forced collection's to restore (`ChunkTable::replace`
re-sorts after a copy); between forced collections global chunks are registered and retired under
the table's lock, as today's chunks are carved. *Whether the table is a chunk-level or a
smaller-granule one is the spike's and P8.4's to confirm.*

**I.3 The mark bitmap.** One bit per two words of the active semispace (the smallest object is two
words), side memory, created only when engaged (16 MiB per 2 GiB semispace, committed on Windows
through the same reservation as the heap), never in the header (K); a cycle clears it lazily.

**I.4 The memory headroom and Windows' path.** A domain's level-one space: a budget of 256 KiB by
default (P8.1 and P8.4 choose among 64 KiB, 256 KiB and 1 MiB; a domain with a large live young set
adapts) and, during a collection, the copy reserve of its live data; floating garbage until the next
cycle (E.1); a level-one survivor's second home until promotion. Level two's trigger is 50 %
occupancy of `capacity` (E.2), so the headroom is the distance to the forced collection. Windows'
reservation (ADR-024 B.6, ADR-027 B.1 (ii), D60's items): a chunk recycled below the bump pointer
stays committed, the `View`'s carved prefix already covers it, so the access path does not change
and `--zeroed-semispaces` keeps its meaning. **The new heap shape replaces nothing the platform
rounds built**; D60's revisit is unaffected.

**I.5 Image save and restore (ADR-005).** Unchanged. Saving requires a forced collection first (it
already collects); an image holds no level-one objects, no kinds and no bitmap. The loader
(`Heap::load` through `copy`) lands everything in the active semispace; a run under the concurrent
collector then treats all of it as global, carved as one global chunk per load chunk. Image format
stays 1.

### J. The barriers (item 5)

**J.1 Every path that loads or stores a reference, classified.** Loads never need a test: nothing an
in-flight reference can point to moves except at a GC point of that reference's own domain or in a
stop (A.1). Stores are the whole question.

| Path (sites on main 3cf717a8) | Class | What it takes when engaged |
|---|---|---|
| Interpreter stores through the access barrier: `write_slot`, `Admit::Owned` (`barrier.rs:905`), the `Mode` hooks | owned | the D.3 test, in the mode's owned-write hook; never in `Plain` not engaged (J.4) |
| Stores to shared locations: `write_shared_slot`, `Plain`'s versioned protocol (`shared.rs`, 8 `set_slot_seqcst`), `tm.rs`'s commit write-back (7), `Tx::release_level0` | shared | holder always global; the validated value already escaped (D.2): only the SATB half (J.3) |
| Runtime writes: `set_slot` in `mt-interp` primitives (`system.rs` 33, `objects.rs` 7), `transactions.rs` 5, `lib.rs` 5, `mt-values`, `mt-boot` (`live.rs` 70, boot only) | trusted | classified per site by slice R1.3: an **initialising** write into a just-allocated object takes none; any other goes through a new `Heap::write_ref` (the dynamic test, J.4) |
| Undo-log rollback, `AttemptAccess`'s restores (`transactions.rs`), Level 0 recovery | trusted | `write_ref`; §29's rollback is a write like any other |
| TM read set and redo buffer entries | no slot writes (the buffer is Rust memory) | roots only |
| Value completion (`complete_value`) | no reference store; rewrites H0/H1 of owner-only construction storage | none |
| The ledger, endpoints, tables holding `Oop` fields (Rust memory, not heap slots) | not heap stores | none; they are roots (L) |
| Bulk operations (`replaceFrom:to:with:`, copies, `at:all:put:`) | primitive, through `write_slot`/`set_slot` | one test per slot, or per object for fresh targets (R1.3 reads which) |

**J.2 Can it share work with the access barrier (ADR-002)?** Partly. The access barrier's owned arm
has already proved the holder writable, and D.3's test sits after it and uses nothing else of it.
The shared arm is the one place where the two run together cheaply: every region-0 and shared store
is already slow (orec, validation) and the SATB half joins it. The access barrier's tag cannot do
D.3's work: a tag says who owns an object, not how old it is.

**J.3 The candidates, priced on the spike as compiled code would pay them (P8.3).**

| Candidate | Test | Notes |
|---|---|---|
| **K (kind table)** | `kind(holder) ≠ L1` then, on the taken side, `kind(value) = L1` → remember | no layout change; two byte loads on a store into a global holder, one on a young holder; needs the table address (a register in compiled code) |
| **H (header bit)** | bit 6 of the holder's H0 (a word the interpreter's accessor already loaded): the holder is global; value as K | one branch on a loaded word in the interpreter; compiled code loads H0 for it; a layout change (K.2) and a write of the bit at promotion and freeze |
| **SATB half** | `marking` (one global word or one per worker), then, on the holder-global side, the old value's kind → enqueue | one test on the global-holder path only |
| **L (load barrier)** | a test on every reference load, for comparison | the price A.3 rejects, as a number |

The rule for choosing, fixed now: **K unless H is more than 0.3 ns per store cheaper on the tight
loop on both machines**, since K needs no layout change. A store whose holder is known to be young
at compile time (the receiver of an allocation site) needs neither test (S.2).

**J.4 What a mutator pays when not engaged (the owner's aim: nothing).** Three ways, each priced by
R1.4 and P8.3:

| Way | Cost not engaged | What it costs otherwise |
|---|---|---|
| (a) A **mode specialisation**: `Mode` gains `const ENGAGED: bool`; each of the five modes gets an engaged twin (`Plain`/`PlainC`, …), `step`, `exec` and `send_at` monomorphised per mode, the D.3 test only in the twins' `write_owned` hook | none: the `Plain` instantiation is the same machine code (ADR-022 G's and WS-P6.4's check) | the mode count goes from 5 to up to 10 instantiations of the interpreter, text size and compile time to be read; only `Plain`, `InAttempt` before R3, then the three Level 0 modes |
| (b) A load-time choice: two copies of the interpreter's hot functions, one per collector, selected once at start-up | a function-pointer dispatch at quantum boundaries, otherwise none | what (a) costs in text, and a build arrangement; no gain over (a) |
| (c) A dynamic test: `if heap.engaged { … }` in every store | one byte load and branch per store, charged to every run | what P8.3 reads for it: the `Plain` flag-off rows would have to carry it |

**Recommended: (a) for the interpreter's store path, (c) for the trusted runtime writes
(`Heap::write_ref`: one test of `heap.engaged`; those paths are not hot and are measured by the
guard rows).** The worker's `run_for` chooses the engaged twin once per quantum (`Step::ModeSwitch`,
as today's attempt switch; one test at dispatch of `heap.engaged`, in a path with others like it),
so that a run under `--gc=stw` keeps every flag-off row (R) and the barrier exists in the machine
code only where it is used.

### K. The object header and the layouts (item 6)

**K.1 No new header bit in the recommended form.** The mark is in the side bitmap (I.3), forwarding
in level one uses H0's existing FORWARDED bit and address encoding in **from-space objects the
domain alone can reach** (ADR-015 §5.2 amended: headers change only in a handshake round **or in
storage no other worker can reach, by the worker that owns it at its GC point**; the rows of O.1).
H0's PINNED and the two reserved bits stay unused. The runtime layout stays **10**, the image format
1, the bytecode 2 (ADR-001's rule: every header change bumps the version).

**K.2 If the spike picks candidate H:** bit 6 of H0 becomes GLOBAL, set at promotion and freeze, by
level one and by the forced collection; layout **11** and an ADR-001 amendment. An image's saved
headers have it clear, the loader sets it.

### L. Roots under §29; Rust locals (item 7)

**L.1 What is traced when.**

| Root | Level one | Level two |
|---|---|---|
| A process's frames, stack, handlers, bindings, the attempt record's logs and witnesses (`Process: Roots`, `crates/mt-process/src/lib.rs:1137`) | its own domain's, at its GC point | at the roots handshake (running) or under its slot lock (parked) (E.2) |
| The interpreter's `scratch`, specials (`Interpreter: Roots`, `lib.rs:2137`) | the running worker's | its worker's handshake |
| The ledger's records, the actor table, the authority tables, the scheduler's slots, the class and symbol tables | not touched (they hold no level-one references, D.2; an actor's own record is its domain's root, D.4) | scanned at E.2 step 2 under their own locks (§29.1: every walk is one per live record, the slabs' bitmaps of ADR-011's note) |
| Level 0's table, shells | not touched before R3 | as `Level0Table::trace`, under the slot's locks, per-domain (M.3) |
| Weak and ephemeron roots, the census | none | none: the forced collection's (N) |

**L.2 Rust locals: the same rule, and no new risk.** Rust locals holding references across polls are
the largest soundness risk of a moving collector. The rule today: an oop is live in a Rust local
only between GC points; a GC point is a call that may lead or wait for a collection, and every
primitive holds what it needs across one through lent roots. Under this design:

- **Level one runs only at the GC points of the domain whose objects it moves**, with exactly the
  roots an allocation lends today, so no primitive's locals change. No other worker's locals can
  name those objects (I1). A primitive allocating with a local into its own level-one object is
  exactly today's case.
- **Level two never moves an object**, and its handshake is at a poll, itself a GC point, so a
  snapshot never meets a Rust local that holds an oop outside the lent roots.
- **The forced collection is today's stop.**

So the rule "no oop in a Rust local across a GC point" is sufficient as it stands, and that risk (a
Rust local missed when an object moves) can come only in the new level-one paths, inside one worker,
at one GC point, by the same mechanism that catches them today.

**L.3 How it is kept sound.** The GC-stress hook (`MANYTALK_GC_STRESS=N`) keeps meaning "collect at
every N-th allocation of each worker": under the concurrent collector the collection is a level-one
collection of the running domain (and every N-th of those a forced one), which exercises every
primitive's locals as today; the debug assertion that a stored reference lies in the active space
(`set_slot`) stays and is extended to "and is a global or the current domain's". The verifier and
the race mode are O.3 and O.4.

**L.4 The masking rule.** `mask_depth` (cancellation masking, `mt_process`) does not touch the
attention poll. A handshake is answered at the poll wherever it falls; a masked region delays
cancellation, never a handshake, as today. A primitive that runs without a poll delays a level-two
cycle's progress, never another worker (G).

**L.5 §29.1 and the root set.** Every level-two root walk is the walk of today's trace: proportional
to live obligations (the ledger's and scheduler's bitmaps, ADR-011's note; the rows of
`gc_costs --only roots` stand), and a level-one collection's roots are one domain's. The "root set"
row of §34.4 gains level two's handshake pause and level one's per-domain pause (U). Bounded
admission capacities (§27.6.2, §15.10) bound these roots as they do today.

### M. Transactions and Level 0 under it (item 8)

**M.1 Attempts.** An attempt's allocations stay in chunks labelled with it (ADR-006 hook 11),
allocated through the existing path as **global chunks** when engaged; a commit relabels them as
committed global chunks; an abort discards them, reclaimed at the next level-two reclaim after the
attempt has ended — which is §29's "only after affected execution has stopped accessing discarded
state", the same moment today's next collection reads — or at a forced collection. Level one **does
not run while a process is inside an attempt** (R1–R2); its budget may be exceeded in global chunks
meanwhile and the forced collection has every label it needs. A later slice may let level one run
inside an attempt (U).

**M.2 Logs and rollback.** Undo logs, read sets, redo buffers, witnesses and checkpoints are Rust
memory traced by `Process`'s roots (ADR-019 M, ADR-020 M): level two reads them at its handshake,
level one is off during the attempt. Rollback's writes are ordinary stores through `Heap::write_ref`
(J.1): a restored slot of a global holder takes the SATB half, and a restored reference into level
one is a remembered slot. A commit's write-back of buffered shared values uses the shared arm (J.1)
and its validated values are global (D.2). A reference into a discarded chunk found by the marker is
not followed and is counted (today's copy clears it, `discarded_refs_cleared`, normally zero); any
non-zero count keeps that chunk for the forced collection.

**M.3 Level 0.** Refused with `--gc=concurrent` until R3 (H.3). In R3: shells allocate only into
their attempt-labelled chunks (M.1); the owner's operands handed to a shell are values and protocol
objects (ADR-022 B.2) and escape (D.2) at the issue; a shell's result is copied out at acceptance;
chains' owned writes are undo-logged and rolled back as attempts' are; the engaged twins of
`Level0`, `Speculative` and `Level0Chain` (J.4). No level-one collection runs for a process with
live slots or an open chain.

**M.4 §29's other sentences.** "Collection must not force a deferred computation": no level touches
a deferred reference, which `Oop::is_reference` skips as today (`gc.rs:387`). "Tentative references
remain in domain-controlled representations": an attempt's objects stay in its labelled chunks and
its frames.

### N. Weak references, the census, the symbol table, idle actors, hashes and IDs (item 9)

**N.1 Weak referents and ephemerons.** Level one and level two treat a weak slot or an ephemeron's
value as a **strong** edge: neither clears anything. ADR-023's policy — clearing by the weak
object's tag and the ephemeron fixpoint — runs only inside the forced collection, unchanged. This
defers reclamation of weakly-held objects, never loses or resurrects anything; a weak-read barrier
and clearing in the concurrent cycle (the mutator could otherwise resurrect a dying referent) are
not built, and the cost is "weak references clear at a forced collection or a `collectGarbage`, not
at every collection": a tradeoff stated in C, the corpus's tests that wait for a clear already force
a collection (ADR-023 F).

**N.2 The tag census.** `CollectionHooks::census_limit`'s proof needs a complete pass; only the
forced collection gives one. A tag shortage (the tag budget's low-water mark) becomes a requested
forced collection when engaged, which is today's `census_limit` policy from the other side.

**N.3 The weak symbol table.** Symbols are global allocations (D.1); level two treats the table's
array as strong; the forced collection compacts it (ADR-023 D.3).

**N.4 Idle actors.** The ledger's ephemeron-root mechanism (ADR-023 D.4) runs only in the forced
collection; an idle unreachable actor is reclaimed there. A long-running server holds its idle
actors until then, a cost named in C; a `reserve_actor` that finds the table full collects once, as
today.

**N.5 Identity hashes, IDs, value completion, and §29's "one tracing domain".** H1 is copied
verbatim (ADR-001); a level-one move rewrites an object's `IdTable` entry under its lock, only for
objects with HAS_ID (rare); completion is unchanged. **"One tracing domain" against two levels:**
§29 says committed and provisional objects are in one domain and "publication state does not
determine liveness": it forbids separating objects by publication state, and this design does not.
Level one partitions by owner and age (an allocation domain's young objects, committed or not — the
attempt's chunks of M.1 are global), level two by whether level one still holds them, and the union
is one reachability relation, computed in two steps: every reference from a level-one object into
the global space is a root of level two (E.3), and every reference from global storage into a
level-one space is a remembered slot (D.3). The two levels are one tracing domain with a partition
of *work*, which §29.1's text anticipates and does not rule out.

### O. Soundness and the oracle (item 10)

**O.1 The invariants, with collector threads in the memory model (ADR-015).**

- **I1 (confinement).** A reference into a domain's level-one space is held only by that domain's
  frames, its GC-point-rooted locals, its own level-one objects, its remembered slots and its
  attempt records.
- **I2 (no other mover).** An object is moved only by level one of its own domain, at that domain's
  GC point, or by the forced collection in a world stop.
- **I3 (snapshot).** Every object reachable at a cycle's snapshot is marked by the cycle's end, or
  allocated in a black chunk after it (SATB, E.2).
- **I4 (reclaim).** A chunk is reused only when no reference to anything in it can exist: level
  one's from-space after its copy rewrote every reference (I1 names them all); a global chunk after
  termination with no mark and not black; a discarded attempt's chunk under M.1's rule.
- **I5 (escape first).** Every crossing of D.2's table runs its escape action before the reference
  becomes visible to anyone but its domain.

ADR-015's tables change as "Amendments" lists: §1 gains the level-one row (the domain's own storage,
moved by its worker: plain, no other thread touches it), the marker's reads (relaxed atomic loads of
global objects, racing only with mutator stores, for which SATB supplies the old value), the mark
bitmap (a CAS per mark), the kind table (written by the owning worker, read relaxed by the marker
and the store test) and the SATB buffers; §2 gains **H11**, the level-two handshake (release by the
requester, acquire by the worker at its poll, per worker, never stopping another); §5's item 2 is
amended (K.1). §3.3's sequentially consistent shared cells and the versioned protocol are untouched.

**O.2 A model check, where it earns its place** (precedents: `level0_model`, `level0_chain_model`,
`family_model`; stateright, ADR-007's dev-dependency).
`crates/mt-conformance/tests/collector_model.rs`, slice WS-D10.1: two domains, a shared cell, a
global object, a level-one collection with a remembered slot and a freeze, one marker with E.2's
handshakes, a domain parked and woken, stores and escapes interleaved. Checked: I1, I3, I4 (no
reachable object reclaimed; no stale reference dereferenced), that no store's old value escapes
SATB. Seeded defects, each to be found: the freeze omitted at a grant, the SATB half skipped on one
worker, termination before a buffer's flush, reclaim of a black chunk, a remembered slot dropped, a
promotion during a cycle without its push (D.4), a freeze during a cycle without its scan.

**O.3 The heap verifier.** `MANYTALK_GC_VERIFY=1`, also a debug-build mode: at the end of every
level-one collection and every level-two cycle a full walk of the heap: every reference points at a
valid object of the right kind, every reference from outside a domain into its level-one space is a
remembered slot of that domain (I1), the mark bitmap and the chunk kinds agree. It is the mechanised
form of today's debug assertions and is run by gate forms (X.2).

**O.4 A race-oriented stress mode, beside `MANYTALK_GC_STRESS`.** `MANYTALK_GC_RACE=N` (concurrent
collector only): a level-one collection at every N-th allocation, a level-two cycle always running
(the next starts when the last ends), the marker and the workers yielding at seeded points,
handshakes delayed by seeded amounts. It runs over the soak's selection under the seeds the gates
use. Every fault here is a harness bug or a real one; there is no third kind.

**O.5 The differential oracle.** The reference executor under the existing collector is the oracle
(Engine plan section 3; ADR-011 A). `tools/gc_diff.py`, in the manner of `tools/level0_diff.py`'s
`results` and `tests`: every test's outcome under `--parallel --gc=concurrent` against
`--reference`, the status and the failure text equal once the seed prefix is dropped; `workloads`
compares a program's digest across the two collectors. Level 0 runs keep `level0_diff.py` under the
collector they run under (X.2).

**O.6 An independent soundness review is a step of the plan, placed to stop a merge.** Before R1's
first merge (level one and its escape catalog), before R2's first merge (the marking protocol) and
before R3's (transactions and Level 0): a reviewer in a fresh context is given the code and the
invariants, not this record's arguments, and asked for counterexamples to I1 to I5. A blocking
finding stops the merge until it is fixed and re-read. This is W's WS-R1.R, R2.R and R3.R.

### P. Determinism (item 11)

The reference executor keeps today's collector. That requires: `--reference` runs `copy()` and
`collect_world` as today (no flag combination reaches the concurrent collector, H.3); the
concurrent-collector code is reachable only when `heap.engaged`; the store test and level one do not
exist in a reference run. The reference run's `gc_stress`, its collection timing (allocation-driven,
one worker) and its logical schedule are untouched, so **the gates' reference seeds and checkpoint
traces read exactly what they read today** (ADR-011 A, ADR-022 F, ADR-028 K). The parallel
executor's traces were never deterministic; under the concurrent collector they stay what they are.
§34.2's reference interpreter and §32's replay (reference mode, ADR-011) are unaffected: replay is a
reference-mode feature.

### Q. The form, the flag and the statement (item 12)

**Q.1 The flag** as H.1. Two collectors live in one binary (the owner's 10:03; settled). The
concurrent collector's code is compiled in every build; the engaged modes (J.4) are the only
hot-path difference. `RuntimeDiagnostics collector` and the statement's fact
(`StagedConformance current collector`, a corpus choice, beside `levelZero`) report what runs; a
test can read it. `manytalk version` does not change.

**Q.2 How the modes meet it (ADR-022's and ADR-028's method).** One constant `M::ENGAGED`, compiled
away in the twins it is false for; the hooks are `write_owned` (whose signature takes the value for
D.3's test), `write_shared`'s SATB half and the allocation's domain chunk selection, each
`#[inline]` behind the constant. Each mode's engaged twin is reached from `run_for` by
`heap.engaged` beside today's dispatch (`crates/mt-interp/src/lib.rs:1590`, as `world.level0()`
chooses `run_level0` once per quantum; `run_for`'s `Plain` arm keeps its code).

**Q.3 `StagedConformance` and §34.4.** Conformance stages do not change: §29 is met by the existing
collector, the concurrent one is beyond them, and the stage rows read under either. §34.4's "garbage
collection" category gains level one's pause, the handshake pause and the forced collection's
frequency, beside the existing rows (U).

### R. The flag-off cost (item 13)

A barrier charges every mutator something; this record answers it with the owner's aim: **a run not
engaged pays nothing, and item 13's limit applies only where it is engaged.**

- **Not engaged (`--gc=stw`, every below-threshold machine, the reference executor)**: ADR-026 A.1's
  "no row above its spread" **holds as written**, shown by ADR-029 H.2's method: the machine-code
  listing of `Plain`'s `step`, `exec` and `send_at` (same instruction count, J.4 (a)) and the guard
  rows at both layouts on both platforms' release builds.
- **Engaged** (`--gc=concurrent`, or `auto` above T): **the owner sets the limit (open question
  7).** Recommended: at one worker on the `interp` rows' geometric mean ≤ 3 %, on the reference
  suite ≤ 5 %, at 15 workers no row slower than `--gc=stw` beyond the spread; per P8.3's figure the
  barrier's cost on a tight store loop as generated code would pay it, recorded and not a condition.
  The owner may instead say that any engaged cost is acceptable for what level one buys; the
  record's numbers show the trade.

### S. The contract for compiled code (item 14; short and binding; stream J inherits it)

1. **Compiled code is for one collector at a time**, chosen at start-up (H.4): a JIT compiles either
   the store test or nothing, and the same run never mixes them.
2. **Stores.** Every reference store into a slot takes the store test (J.3) unless the holder is
   provably just allocated by this domain at this site with no GC point in between. The verified
   rule of §4.10: removal by analysis, never an annotation.
3. **Allocation.** Compiled allocation bumps the domain's current level-one chunk (the worker's
   attached bump pointer and limit); a miss calls the runtime, a GC point. A survivor of a level-one
   copy is relocated, so compiled code holds no raw address past a GC point except through frame
   slots.
4. **Polls** are where the interpreter's are: sends and backward branches, the attention word (one
   relaxed load). The handshake bits are answered there, at the worker's own poll; `mask_depth` does
   not touch them.
5. **Frames and roots.** Every safepoint maps back to an interpreter frame (engine plan section 3).
   Roots are the frame's slots through the mapping; level one and the handshake trace the
   interpreter's frame form. A store test in a compiled frame between two safepoints holds nothing a
   GC point could invalidate.
6. **References embedded in code** name global objects only (literals, classes, selectors, all
   global by D.1 and the install rule); level one can never have moved them; the forced collection
   rewrites code holding oops exactly as it rewrites literal arrays today (a code root). Shared code
   is published under H7 (ADR-015).
7. **The barrier is cheap by design and removed by analysis, never by annotation**: a JIT's analysis
   may elide a store test only under §4.10's verified construction.

### T. M10's obligations (item 15): what this design must not preclude

| M10 feature | What it needs of the collector | Status under this design |
|---|---|---|
| Public `become:` (§28.5: optional, to be specified) | all references to an object rewritten, or a stop | implementable as a forced-collection pass; no level-one or level-two assumption stands in the way (a forwarded object in level one is never seen by a second domain) |
| Persisted non-quiescent images | the state of running work saved | under a world stop as today (the forced collection flushes every level-one space); the kind table and bitmap are not persisted (I.5) |
| Debugger edit and restart | interpreter-shaped frames | frames stay Rust records of `Process`; a domain's frames are seen by the debugger at the domain's own GC point; `Process` slot locks as today |

Nothing here is built. M10's own design records its use of the forced stop.

### U. The measurement and the keep rules (item 16)

**U.1 The method** is ADR-028 L.3's: the release machine (D39 binds there), a quiet machine, the
measuring lock, medians of 5 (the HOLD protocol), each change at L0 and L1
(`-C metadata=placement-1`), the base and the change alternating run by run where the bench takes
two builds, each table naming its commit, binary and command. New rows: `gc_costs --only level1`
(level-one pause and survivors per domain), `level2` (handshake pause, cycle length, marker CPU,
global-space occupancy), `forced`(forced collections per workload-hour), and P8.2's `realistic`.
`RESULTS.md` sections "ManyTalk 0.4: the concurrent collector" (no baseline name, ADR-022 G.1's
rule).

**U.2 The keep rule, per stage** (fixed now, in ADR-026 A.1's form; each threshold is at both
layouts).

| Stage | Kept when | Guards (not engaged, `--gc=stw`) |
|---|---|---|
| R1 (level one) | W3's callbacks at 15 workers pause share ≤ 0.4 × `stw`'s; W2 and W4 at 15 workers no slower than `stw` beyond the spread; level-one pause ≤ 1 ms at the 99.9th percentile (open question 5); the engaged costs of R within the owner's limit (open question 7) | ADR-026 A.1's guard rows unchanged, `Plain`'s machine code the same |
| R2 (level two) | no forced collection in steady state on W2, W3, W5; W7 within open question 6; each worker's handshake wait ≤ 200 µs at the 99th percentile; the marker's CPU ≤ 1 core-equivalent while running | as R1 |
| R3 (transactions, Level 0) | `tx_costs --only plain,rollback` and `level0_costs`' rows under the concurrent collector within 1.10 × of `stw`'s (attempts still interpret-speed bound); the stage-7 and stage-8 gates' forms pass (X.2) | as R1 |
| R4 (default and release) | the engagement rule's T measured on the machines of B.4; D39's three checks hold under `--gc=stw` (they bind the release machine, not the default); if the default becomes `auto` the owner reads them also under `auto` | as R1 |

The pause target itself is the owner's (open question 5); the numbers above are the record's
default.

**U.3 On kept** the slice merges, its section in `RESULTS.md` and its numbers recorded. **On not
kept** the branch stays (`ws-r…`), `RESULTS.md` records "not kept" with the numbers (ADR-022's L1.3
and WS-L2.2's precedent), main is unchanged, and the round goes on, or takes an off-ramp (W.3).

### V. The hand-over inventory (item 17; every item; none dropped)

| # | Hand-over | Source (verified) | Decision |
|---|---|---|---|
| 1 | "a parallel copying collector after M7 only if measured worthwhile" | D31; ADR-011 note; ADR-021 item 13 (K row 13, E.4 g) | **WS-P8.5** measures it on realistic heaps (B.3 outcome 1); built only there, or if U's numbers ask |
| 2 | Collections serialising allocation-heavy work; the compiler's 3.8× on 15 workers | ADR-021's notes of the whole-corpus fixpoint ("the stop-the-world collections B6.1 named") | **WS-P8.2's** W4 row and P8.4's: what level one does to it, read at R1's keep rule |
| 3 | The engine plan's section 3 lists, whole | `docs/engine-plan.md` section 3 | taken item by item: reference executor (P, H.3), modes and transactions (J.4, M), memory model (O.1), flag-off rows (R), platforms (I.4, Y); the collector's: one tracing domain (N.5), retained references (D.2, I1), runtime structures (L.5), weak references (N.1), identity (N.5), M10's (T) |
| 4 | Windows' heap path and D60's revisit | ADR-027 B.1 (ii); D60 | **unchanged**: the heap keeps its semispaces and carved prefix (I.4); D60's revisit stays with the JIT |
| 5 | The census and weak-table passes inside the collection's round | ADR-023 B.2, D; ADR-022 J row 5 | **kept in the forced collection** (N.1, N.2), which is the round that has them |
| 6 | Flag-off rows read again by the next baseline | ADR-029 K rows 9 and 13 | **WS-P8.9**, the 0.4 §34.4 baseline, re-reads them at R4 with the `stw` build |
| 7 | Not this round's | D82, D75; ADR-028 M rows 1d, 2, 3b, 4a–c, M10 | **stay deferred**, confirmed: stream J, Level 0 inside transactions, Windows' processor groups, the LTO rows, M10's build; R3 covers only that Level 0 and transactions keep working under the collector |

### W. Streams, rounds, slices and the off-ramps (item 18)

**W.1 Streams and files.** Stream **R** takes the heap over from stream A for the round
(`docs/development.md`'s table): `crates/mt-heap` (the new modules `level_one.rs`, `level_two.rs`,
`kind_table.rs`, and `alloc.rs` when engaged; `gc.rs` and `space.rs` changed only for the forced
collection's hooks), the engaged twins in `crates/mt-interp/src/transactions.rs` and `barrier.rs`'s
hook, `Heap::write_ref` and the escape actions at the boundary engine's call sites. **Stream P**:
the benches and spikes (B.2, U), `RESULTS.md`. **Stream D**: `tools/gc_diff.py`, the verifier's and
the race mode's test legs, `collector_model.rs`, the gate forms (X). **Stream H**: documents (Z).
Integration points: the boundary engine (`mt-authority`, stream A's; R1.3's small changes),
`mt-process`' records (the domain's chunk list), `mt-interp`'s `Mode`.

**W.2 Rounds and slices.**

| Round | Slices (size) | Exit |
|---|---|---|
| **E, the evidence** | WS-P8.1 census (M), P8.2 realistic heaps (S–M), P8.3 barrier spike (S), P8.4 level-one prototype (M, branch), P8.5 parallel copy prototype (S–M, branch), run in parallel | B.3's table read by the integrator and put to the owner (with open questions 1 to 8) |
| **R1, level one** (after the owner's go) | WS-R1.0 vocabulary (the flag, `RuntimeDiagnostics collector`, the statement's fact, the usage errors; S); R1.1 kind table, chunk pool, domain lists, the allocation path (M); R1.2 the level-one collection, remembered set, promotion (L); R1.3 the escape catalog: boundary engine's call sites, freeze, `write_ref` classification (L); R1.4 the engaged twins of `Plain`/`InAttempt`, the store test (M); WS-D10.1 verifier, race mode, `collector_model` (M); WS-D10.2 `gc_diff.py`, gate forms (S); WS-R1.R the review; WS-P8.6 the keep rows and C.3's reading | U's R1 rule; C.3 |
| **R2, level two** | WS-R2.1 cycle, handshakes, marking (L); R2.2 reclaim, the free pool under the marker, mixing with promotion (M); R2.3 the SATB half in every store path (M); WS-D10.3 model and verifier for the cycle (S); WS-R2.R the review; WS-P8.7 keep rows | U's R2 rule |
| **R3, transactions and Level 0** | WS-R3.1 attempts under the collector: `InAttempt` engaged in full, level one's restart around attempts (M); R3.2 Level 0's three modes engaged, the `--level0` refusal lifted (L); WS-D10.4 the Level 0 forms (S); WS-R3.R the review; WS-P8.8 | U's R3 rule |
| **R4, the default and the release** | WS-P8.9 the 0.4 baseline (S–M); WS-H6 documents (M); the owner's answer to open question 4; both release gates (X) | R's and D39's rows; acceptance |

The critical path: P8.1 → the owner's go → R1.0 → R1.1 → R1.2 → R1.3 → R1.4 → WS-R1.R → P8.6 → (C.3)
→ R2.1 → R2.3 → WS-R2.R → P8.7 → R3.1 → R3.2 → WS-R3.R → P8.8 → P8.9 → release gates. Sizes as
ADR-029's: R0's evidence M; R1 L; R2 L; R3 L; R4 M — the concurrent collector is about the size of
M9.

**W.3 The off-ramps** (each a place the round stops, what remains, and what it means).

| Off-ramp | Where | What remains |
|---|---|---|
| 0: stop | after round E, outcome 0 | the census and prototypes on their branches; nothing built, `RESULTS.md` records the numbers; existing collector stays |
| 1: parallel copying only | after round E, outcome 1 | WS-R1P, a parallel `scan_all` (size M), no barrier, no flag; §29.1's serial fraction reduced; the concurrent collector parked |
| 2: level one and the forced collection | after R1 (C.3) | `--gc=concurrent` means level one only, level two not built |
| 3: not under Level 0 | after R2, if R3 misses its rule | `--gc=concurrent` with transactions, `--level0` still refused; Level 0 stays under `--gc=stw` |
| 4: never default | after R4, the owner's decision | `--gc=concurrent` opt-in, `auto` not the default |

### X. Versions, the release, and the test load (item 19; the owner's third input)

**X.1 Versions.** The round's first release is **0.4.0** (open question 8: one minor version over
0.3, because a whole collector is added, `--gc`'s default as the owner decides); image format 1,
bytecode 2, runtime layout 10 (11 if candidate H, K.2). Off-ramps 0: no release; 1: a 0.3.1-sized
release of the parallel copy, the owner's call. D45 unchanged (the current series alone). D82: the
idle costs do not bind the next release, and stay parked for after both streams.

**X.2 The test load: which forms run, while stream R builds, and at the release (the owner's
10:09).** The existing collector is exercised by the reference executor (the oracle) whatever the
forms; what is dropped during the build is **the parallel executor under the existing collector**.

| Form | While stream R builds (R1 to R3) | At the release gate, once, at the end |
|---|---|---|
| Reference executor (the oracle), every stage's suite and seeds, all three flag-forms (`--level0` off, `=restricted`, `=broad`) | runs as today (existing collector) | runs as today |
| Parallel executor under the **existing** collector, flag off, `restricted`, `broad` | **dropped** (the owner's input) | **runs once**: today's stage gates at 1 000 seeds, since it ships for machines below the threshold; **its flag-off rows re-read** |
| Parallel executor under the **concurrent** collector | flag off: from R1 on (seeds up to 1 000 at each round's end, 100 per slice); restricted and broad: from R3 on | stage gates' parallel steps at 1 000 seeds, each flag-form (restricted, broad) |
| GC stress, the verifier, the race mode (O.3, O.4), `gc_diff.py` | every slice, at the soak's selection | at 1 000 seeds with the soak |

*What it costs, once, at the end.* Today's release gate takes **4 h 48 min** on the release machine
and **5 h 47 min** on the owner's Windows machine (ADR-028's "Verification at the release"); the
concurrent forms add the three parallel soaks: an estimate of about 2 hours on the release machine
and 2 h 30 min on the Windows machine, to be measured by WS-D10.2's rehearsal. While stream R
builds, the parallel-under-existing legs are saved (the soaks are the largest part of each stage
gate; the stage-6 gate took 5 272 s on the release machine; the rehearsal measures the saving). A
gate run in round R1 reads flag-off parallel results under the concurrent collector, and the
differential tool compares them with the reference run.

**X.3 Both platforms' release gates** run from a `git clone` on the owner's Windows machine (D52);
the checks of D39 bind the release machine alone. The Windows check at the end of R2 and of R3
mirrors ADR-028's O.5.

### Y. The machines (item 20; the owner told a day ahead of each use)

| When | Machine | Why | How long |
|---|---|---|---|
| WS-P8.3 (round E) | the owner's Windows machine | the barrier spike on x86-64 (a binary run, no build) | about 30 min |
| WS-P8.4/B.4 (round E) | the owner's Linux machine under `taskset`, the owner's Windows machine under `start /affinity` | the low-core crossover at 1, 2, 3, 4, 6, 8 cores | about 2 h each |
| R2's end, R3's end | the owner's Windows machine | the Windows check (the gates' forms at 50 seeds, ADR-028 O.5's size) | about 1 h 30 min each |
| R4 | the owner's Windows machine | the release gate from a `git clone` | about 8 h 20 min (5 h 47 min + 2 h 30 min) |

The release machine carries the rest of round E and every U measure; nothing here needs the owner's
machine for the runtime's code outside these windows, since the concurrent paths are portable Rust.

### Z. The documents (item 21; the owner's standing rule; who writes what and when)

| Document | Change | By | When |
|---|---|---|---|
| `README.md` | status row "the concurrent collector", then C.4's sentence at the release | integrator (the README's rule) | each round; R4 |
| `CHANGELOG.md` | each slice's entry | the merging integrator | each merge |
| `CONTRIBUTING.md` | the GC modes (`--gc`, `MANYTALK_GC_VERIFY`, `MANYTALK_GC_RACE`) under debugging | WS-H6 | R4 |
| `SECURITY.md` | the known limits (weak references later; idle actors until a forced collection, N) | WS-H6 | R4 |
| `docs/architecture.md` | §4's pointer now; a section "The concurrent collector" with R1 and R2; §5 and §7's notes with R3 | WS-H6 with each round | each round |
| `docs/getting-started.md`, `docs/glossary.md` | `--gc`, level one, level two, forced collection, the kind table | WS-H6 | R1.0 onward, R4 |
| `docs/conformance.md` | the statement's collector fact (Q.3), the gate forms' paragraph (X.2) | WS-D10 | R1.0, R4 |
| `docs/development.md` | flags, the work-stream table's R row, the gates' forms | WS-H6 / WS-R | R1.0 onward |
| `docs/web-tools.md` | the collections view: level-one and level-two counters beside the forced collections | WS-H6 | R2 |
| `docs/roadmap.md`, `docs/engine-plan.md` | the pointers below now; section 6's R rows replaced by W's at the merge | integrator | merge of this record |
| The ADR index | this record's row, Proposed | this slice | now |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | `collector` (corpus choice) | WS-R1.0 | R1.0 |
| `docs/history.md` | the owner's: unchanged | — | — |

## Consequences

- If round E's rule says go, ManyTalk gains a collector that does not stop the world except when
  memory runs out, at the cost of a store test where it is engaged, a small background marker, and
  weak-reference clearing that waits for the forced collection. The existing collector stays exactly
  as it is, for one- and few-core machines and as the oracle.
- The authority model does the work it already does: the escape catalog is the boundary engine's own
  walk and acceptance points, plus one store test.
- No object another worker can hold moves outside a world stop, so Rust locals are not a new
  soundness risk; the risk is the escape catalog and the marking protocol, which the model check,
  the verifier, the race mode and three independent reviews are built to attack.
- A second collector means two sets of rows, gate forms and diagnostics; the owner's third input
  limits the first during the build.
- Parallel copying, the engine plan's first step, is demoted to a comparison and an off-ramp.

## Amendments to earlier ADRs (for the integrator, each applied when its condition holds)

- **ADR-015**: §1's new rows, §2's H11, §5's item 2 (O.1, K.1), when R1.0 merges.
- **ADR-001**: bit 6 of H0 (layout 11) **only if** the spike picks candidate H (K.2).
- **ADR-005**: no change (I.5).
- **ADR-006**: hook 10's note ("every collection relocates every reference" holds for the forced
  collection; level one relocates what it moves, level two nothing); hook 11's chunk labels used for
  level one (M.1).
- **ADR-011**: A.2's "Nothing moves outside a round" (in `mt-heap`'s module documentation too)
  becomes "outside a round, or inside a domain's own level one"; the note on D31 points here.
- **ADR-018**: A9.1's `escaped` mark is an escape point of D.2.
- **ADR-019/-020/-022/-028**: M.1 to M.3's rules.
- **ADR-023**: under the concurrent collector weak clearing, the ephemeron fixpoint, the census, the
  symbol table and idle-actor reclamation run only in the forced collection (N).
- **ADR-024/-026/-027**: no change (I.4).
- **`docs/engine-plan.md`** section 6's R rows and "Questions R0 puts to the owner" replaced by W
  and the open questions below.

## Open questions (defaults apply until decided)

**The owner's** (each with a recommendation; these are the ones round E's result is read with).

1. **Level one's unit.** *Recommended*: the allocation domain (a process, an actor) executed in the
   worker that runs it (D.1); the alternative, a worker's nursery, fights migration. Does "in the
   context of a worker" mean this?
2. **Twins.** *Recommended*: reading (a), twin spaces, no twin threads (D.5).
3. **Level two's partiality and the handshakes.** *Recommended*: temporal partiality with a snapshot
   by per-worker handshakes, weak references and idle actors cleared by the forced collection; a
   global stop nowhere but the forced collection (E.1, G, N.1). Is a per-worker handshake
   acceptable?
4. **The engagement rule and the default above the threshold.** *Recommended*: `auto` engages at
   `P ≥ T` and `W ≥ 2` (H.2), T measured, 4 until then; `--gc` overrides; the default after R4 is
   `auto` if U's R1, R2 and R3 rules hold and D39's three checks hold under it, otherwise `stw`.
5. **The pause target.** *Recommended*: level one ≤ 1 ms at the 99.9th percentile, a worker's
   handshake wait ≤ 200 µs at the 99th, no stop of the world but a forced collection (U).
6. **How often a forced collection may happen.** *Recommended*: never in steady state on W2, W3, W5;
   on W7 at most one per minute of a long run and under 1 % of its time (F.4).
7. **What the store test may cost where it is engaged** (R). *Recommended*: ≤ 3 % on `interp`, ≤ 5 %
   on the reference suite, nothing not engaged.
8. **Versions.** *Recommended*: 0.4.0 at R4 (X.1).

**Defaults this record takes without asking** (they can change at the slice that reads the numbers):
the level-one budget of 256 KiB and the promotion after two survivals (P8.1, P8.4 choose); one
marker thread (E.5); level one off during attempts (M.1); `--gc=stw` until R4 (H.1); candidate K
over H (J.3).

*The questions are put with round E's numbers, so that the owner decides on real figures, not on
this record's expectations.*
