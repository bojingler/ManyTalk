# ADR-030: The concurrent collector — a two-level, non-moving collector decoupled from execution, beside the existing one: level one in an execution context, level two global and partial, garbage recycled in place, a forced collection as the only stop; the evidence and its stop rule, when it engages, the smallest coupling, the contract for compiled code

Status: **Parked** (the administrator's decision D84, 2026-11-10: neither accepted nor rejected, an
alternative,
ADR-030A, to be written and compared; "The administrator's decisions (D84)" at the end). Proposed
(2026-11-10; "defaults apply until the owner decides"; the administrator's words to go on:
D82, D83, and the design input of 2026-11-10 quoted below). The design round of work stream R (step
R0 of `docs/maintain/archive/engine-plan.md`). Documents only, no code changed. A concurrent collector is a goal
beyond conformance (§29: "A stop-the-world moving collector is sufficient for baseline
conformance"), so this round must be able to stop, and B says how. Date: 2026-11-10. Spec: §1.1,
§1.4, §1.6, §2.1, §2.2, §2.4, §3.2–§3.4, §4.10, §4.15, §4.21–§4.23, §6.8, §7, §16.7, §17, §20,
§21.2–§21.4, Part VI (§22–§26), §27.6, §28.1, §28.4, §28.5, §29 and §29.1 whole, §30, §32, §34.2,
§34.4; ADR-001 to ADR-029 with their amendments; roadmap decisions D1–D83.

## Context

**The administrator's design input, verbatim (2026-11-10).**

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

"The basic idea is to decouple collection completely from execution. The premise is that this should
be possible as the collector does not need to change anything the world can see (and can have its
own data stuctures) and that garbage is irrelevant (and can thus be recycled). The reason for the
two level design is that an execution context is likely the place where the most garbage is
produced. I don't see any reason why there should be a special treatment for weak references." (the
administrator's governing idea, 11:01)


This record takes that shape as its starting point (A) and says plainly where a word in it needs a
reading the administrator should confirm (open questions 1 and 3) and where the premise differs from
what the record finds: a whole-space snapshot trace needs no world stop, only per-worker handshakes
(E.1); "in the context of a worker" cannot mean "the worker's objects", because workers are not
processes (D.1); and the collector can indeed change nothing the world sees, but a tracer reading
while the world writes still needs something to tell it about writes it would otherwise miss, so J
states the coupling that remains and does not claim zero. Nothing in the specification or the
evidence on record stops the shape.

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

### A. The shape and the family (the administrator's input; item 3)

**A.1 The recommendation, in one paragraph.** ManyTalk gets a **two-level, non-moving concurrent
collector beside the existing stop-the-world collector** (the administrator's 10:03). The governing
idea is the administrator's (11:01): collection decoupled from execution, because the collector need
change nothing the world can see and garbage is irrelevant. So **no object moves at level one or
level two** (one exception: level one may compact memory only its own context can see, while that
context is on hold, D.6), the collector's knowledge lives in its **own side tables** (kinds, mark
and escape bits, line maps), and dead space is **recycled in place**: the allocator bumps through
the holes between live objects. **Level one** covers one *allocation domain* (an execution context:
a process or an actor), run in the context of the worker running it (D): it traces the domain's
level-one chunks and recycles their dead lines, without any other worker waiting, because authority
sees every way a reference can leave. **Level two** is global (E): concurrent marking under
per-worker handshakes, recycling the global space's dead lines. **The forced collection** — the only
stop of the world and the only moving, compacting collection — is the existing collector, unchanged,
run when the allocator is out of space (F); it also serves the reference executor and machines below
the engagement threshold (H). The collector is therefore invisible to the world except for two
effects, stated plainly in J: a store test in code where it is engaged, and a weak reference
answering `nil` once it is proven dead (N).

**A.2 The map.**

| | Level one | Level two | Forced collection |
|---|---|---|---|
| Covers | one domain's level-one chunks (D.1) | the global space, one snapshot per cycle (E.1) | everything, one stop |
| Runs | on the worker running the domain, at its GC point (the twin question, D.5) | a background marker beside the workers (E.5) | the requester, as today (`collect_world`) |
| Who waits | that domain's process only | each worker for one handshake at its own poll | every worker |
| Moves objects | never, except level-one compaction of its own plain objects (D.6) | **never** | every live object (today's copy) |
| Reclaims | dead lines of its chunks, in place | dead lines of the global space, in place | everything, by compaction |
| Coupling | the store test (D.3, J) | the same test's slow path shades during a cycle (E.2, J) | none (a stop) |
| Trigger | the domain's budget, or its end | the global space's occupancy, a pressure, a long interval | the allocator out of space (F) |

**A.3 The families, as comparisons (item 3).** Numbers from other systems are general knowledge,
labelled so, a reason to measure here and nothing this record relies on.

| Family | Pause | Mutator cost | What it would mean here | Verdict |
|---|---|---|---|---|
| Parallel stop-the-world copying (D31's open question) | ∝ live ÷ copiers; the stop stays | none | a work-stealing `scan_all` over the parked workers | **a comparison and an off-ramp** (B.3 outcome 1) |
| Generational copying (nursery + old, stop-the-world) | minor ∝ survivors | a store barrier on every store | a global nursery; the copy moves objects | no: copying is what the administrator's idea drops; level one is its non-moving, per-domain counterpart |
| Concurrent marking + short parallel evacuation | ∝ evacuation set; needs remembered sets | store barrier and remembered-set upkeep | a region heap (G1's shape, general knowledge) | **partly adopted**: level two's marking, without evacuation; compaction stays with the forced collection |
| Fully concurrent copying | near-constant | a load barrier on every reference load, the interpreter's and every Rust local | every address-keyed structure rebuilt around moving objects | **rejected**: the highest soundness and JIT cost, and against the idea that the collector changes nothing the world can see |
| Non-moving mark-region (Immix, general knowledge), in place | ∝ marking | the store test | lines in the collector's maps, bump allocation through holes | **adopted** for both levels |

**A.4 What the first stage does for the last.** Level one is useful without level two (B.3, W's
off-ramp 2), and neither needs parallel copying; the forced collection is today's code. The stages
are: **evidence → level one → level two → transactions and Level 0 under both → the engagement
default** (W). The engine plan's R1 ("parallel copying first") becomes a question inside the
evidence: built only on outcome 1 or if forced collections are measured to matter (B.3, U).

**A.5 What could block the shape, checked.** §29's "one tracing domain" (N.5); "All retained
references participate in relocation" (only the forced collection relocates, as today); "Abort
permits reclamation only after affected execution has stopped accessing discarded state" (M.1); §3.3
(untouched: the marker reads with relaxed loads and never writes a program-visible word, O.1); §4.10
(no check is removed). None blocks it. Two are readings the administrator confirms: level one's unit
and level two's partiality (open questions 1 and 3). Where the administrator's premise needs care:
"the collector does not need to change anything the world can see" holds for moves and space; a
tracer that reads while the world writes still needs **something** to tell it about writes it would
otherwise miss. J states what remains of that coupling and does not claim zero.

### B. The evidence first (item 1)

**B.1 The principle.** ADR-029's model never calibrated. So: **real time on real code, thresholds
fixed before the numbers exist, no modelled clock**. A census counts what the shipped runtime does;
prototypes on branches are measured in real time; a bounded look is bounded (D75). Nothing below is
a reason to build beyond its rule.

**B.2 The slices (stream P; none merges a collector).** All on the release machine under the
measuring lock and the HOLD quiet-window protocol (ADR-028 L.3's method where it applies), except
where Y names another machine.

*WS-P8.1, the level-one census (size M, the first thing measured; the administrator's premise that
an execution context produces most garbage).* A never-shipped cargo feature `gc-census` (`#[cfg]` on
every line, text byte-equal without it, `scripts/check.sh` lints it; the method of `level0-bound`,
ADR-029 A.2). It instruments the shipped runtime and changes no collector, and it applies this
record's own rules, so that its numbers are the design's and no idealisation:

- per allocation: the domain (process, actor), the kind (home, default lease, explicit lease,
  explicit region, shared or region 0, runtime tag), words, and **the route D.1 would give it**
  (level one or global);
- **the design's freezes**, with exactly the `Safe` primitives named in D.2's first row counted as
  audited, so that the numbers cannot be tuned afterwards (S10): which of D.2's defaults fires at
  each primitive, native step, unwind and store, and **the words that freeze makes global**
  (whole-domain, counted as the design would retain them: this is the reviewer's point, R11, that a
  freeze retains the whole domain while "words crossing" does not count it);
- **per escape channel of D.2**: the words the closure walk would mark escaped;
- **at each level-one boundary** — the domain's end and a budget of 64 KiB, 256 KiB and 1 MiB of its
  allocation — a real trace from its real roots (`Process`' `Roots`, the actor record; nothing
  moved): the words reached, **and the yield measured at the granularity recycling actually
  reclaims** — words in lines (of 64, 128 and 256 bytes) and in chunks wholly dead, each domain's
  objects laid out in its own allocation order rather than at the shipped TLAB's addresses (S10 e) —
  and the words re-traced at each boundary (a survivor counts every time it is traced, S6);
- **the words that die with their allocating activation** (the administrator's 11:19: the activation
  allocating an object returns, and nothing outside it can have seen the object), by workload,
  beside what dies at level one's boundary: a census bucket; activation-scoped reclamation is
  designed only if this number is large (below);
- the store census: reference stores by holder (plain level one, escaped, global) and value (level
  one, escaped, global, an immediate), by mode;
- **for level two's yield**: at simulated cycles, of the dead global-bound words, how many lie in
  free lines (`y`, below).

The workloads, none invented: **W1** the reference suite, **W2** the stage-6 soak's selection on 15
workers, **W3** G.5's allocating callbacks and futures (`gc_costs`' `rate`), **W4**
`verify corpus --fixpoint --parallel`, **W5** actors: the actor suites and a scripted `serve`
session (one `tools/browser_legs.py` leg), **W6** transactions (`Conformance-Transactions`,
`tx_costs`' loops), **W7** the realistic heap (below), and **W8** a long-lived process: one process
of W7's shape updating and allocating over minutes (a `serve` session under load, or a retained
`Dictionary` with churn), since suites and a compiler do not by themselves show what a long-lived
execution context does.

*WS-P8.2, pauses on realistic heaps (size S to M).* A new `gc_costs` section `realistic`. **W7**:
the in-image compiler's parse trees and method models of every method of the image, kept live in a
`Dictionary` per iteration (K iterations) — the corpus's own data with its real mixture of small
objects, arrays, strings and symbols, no corpus invented — scaled by K to live heaps of about 64 MB,
256 MB and 1 GB, with 1 000 parked processes holding deep stacks as the roots' share. Rows: pause
against live heap and roots, the share of time in pauses and the serial fraction at 1, 2, 4, 8 and
15 workers, for W1 to W8. The compiler selectors are the slice's to name (corpus choices).

*WS-P8.3, the barrier spike (size S; `spikes/collector-barrier`, stream P's).* J.3's candidates
compiled as generated code would pay them, beside a no-barrier baseline, a tight store loop and a
dispatch-bound loop, on arm64 and x86-64 (Y). **WS-P8.3b, the OS fault-cost spike (size S;
`spikes/write-fault`):** the cost of a first-write fault per page and a page's protection flip, on
macOS (`mprotect` and a Mach exception handler), Windows (`VirtualProtect` and a vectored handler)
and Linux (`userfaultfd` write protection), so that J.1's OS rows have numbers (S12: the
administrator wants the decoupling complete).

*WS-P8.4, the level-one prototype (size L: it must be sound by default, so it carries R1.1's and
R1.3's rules in small; a branch never merged; **after P8.1's census has passed its rows**).* Level
one for `Plain` under a build feature, non-moving: the routing, the default freeze, the store test,
line recycling, hole bumping, the live bound, and the existing collector for the rest, running W1 to
W3, W7 and W8 in real time at 1 to 15 workers. It gives what no census can: pause share, throughput,
level-one pause lengths, mutator cost, the waste and the forced rate.

**A later stage the census may ask for (the administrator's 11:19).** If the activation bucket is
large, an activation-scoped reclamation would need: the kind test's knowledge that an object never
left its activation (returns, blocks and captured `Context`s make that hard), and the existing fresh
and escape marks of ADR-018 A9.1; nothing of it is designed until the number exists.

*WS-P8.5, the parallel-copying prototype (size S to M; a branch never merged).* Only `scan_all`'s
copy parallel over the parked workers (the comparison A.3 owes): pause against live heap at 1, 4, 8
and 15 workers on W7 and the `rate` row.

**B.3 The stop rule, fixed before any number exists.** For workload W: `dead(W)` is the share of the
words W allocates (after boot) that are free **at line granularity (128 bytes) at their first
level-one boundary at the 256 KiB budget**, the design's freezes and escapes counted as not free;
`retained(W)` the share made global by freeze or escape; `y(W)` the share of the global-bound words
whose lines are wholly dead at the simulated cycles; `pause(W, k)` the share of W's time in pauses
at k workers; each read at L0 and L1 with its spread (ADR-026 A.1's two layouts). **Every number is
argued or labelled a judgement:**

| Reading | Test (fixed now) | Its basis |
|---|---|---|
| L1 pays (census) | `dead` ≥ 70 % on each of W2, W3, W4 and W8 | Arithmetic plus a judgement: level one's cost per allocated word is the words it traces per word allocated (which the census reports, S6) times the trace rate, at most about 3 GB/s (the copy rate of `gc_costs`, 0.33 ms per MB); at W3's 107 MB/s per worker and `dead` = 70 %, tracing each survivor once costs about 1 % of a worker. **A judgement that level one should cost about 1 % of a worker** |
| Retention | `retained` ≤ 30 % on each of W2 to W4 and W8 | **A judgement**: above about a third, too much allocation becomes level two's work for "most garbage dies in the execution context" to be borne out |
| L1 pays (real time) | P8.4 on W3 at 15 workers: pause share ≤ 0.4 × today's, at one worker the store test's cost ≤ 3 % on `interp` and ≤ 5 % on the reference suite, a level-one pause ≤ 1 ms at the 99.9th percentile | 0.4× a **judgement**; 3 %/5 % the record's precedents (ADR-002's 2.2–2.4 %, the 10 % budget, E.4 a's 2 %); 1 ms from the live bound (D.4) at 3 GB/s |
| Fragmentation | P8.4 on W8: waste (lines lost, bytes held in holes unusable by the next allocation) ≤ 30 % of the space in use; the forced collections within open question 6 | **A judgement**, and the go/no-go for the main open variable (S10 d); level-one compaction (D.6) is built and read here |
| L2 has something to do | `y` ≥ 50 % on W8 (S10 b: of the dead global-bound words, the share in free lines) | **A judgement**: a non-moving level two recycles only free lines; W7 retains by construction and is dropped |
| Parallel copying pays | P8.5 on W7 at 1 GB and W3 at 15 workers: pause ≥ 3× shorter | **A judgement** (general knowledge: parallel copiers reach about half to two thirds of linear at this core count) |

| Outcome (read in this order) | Then |
|---|---|
| **2. Two levels**: the L1 census and real-time rows, Retention and Fragmentation hold, and L2 has something to do | level one is built (R1); level two follows on C.3's rule after R1 |
| **1a. Level one only**: L1's rows and Fragmentation hold, `y` < 50 %, and the forced collections within open question 6 | level one built; no level two |
| **1. Parallel copying only**: L1 fails a row, parallel copying pays | off-ramp 1: build parallel copying alone (size M), the goal "a concurrent collector" recorded as parked |
| **0. Stop**: L1 fails a row and parallel copying does not pay | the numbers recorded, nothing built (off-ramp 0) |
| **Level two alone** | not an outcome of this table: open question 10, the administrator's, read with the census (no level one's store test, a strictly cycle-only coupling, at the cost of level one's whole yield) |

A reading between the thresholds is not "close enough": the outcome is the table's, and the
administrator may decide otherwise with the numbers before them.

**B.4 The engagement crossover** (H; the administrator's hypothesis "may not even below 4 cores").
P8.4 against the existing collector at 1, 2, 3, 4, 6, 8, 12 and 15 workers, W2 and W3, wall time and
the pause share, both layouts; **T** is the smallest worker count at which the prototype is no
slower than the existing collector beyond the spread. **The release machine cannot pin threads to
cores** (ADR-029 E.2: macOS offers a thread its QoS, no affinity), so its row is `--workers N` on a
16-core machine, where the idle cores absorb the OS: that reads level one's own cost, not a 3-core
machine. The honest low-core rows come from **the administrator's Linux machine under `taskset` and
the administrator's Windows machine under `start /affinity`** at 1, 2, 3, 4, 6 and 8 cores (Y). P8.4
has no marker or SATB, the part that costs cores on a small machine, so **T is read a second time at
R2's end with level two running** (Y's second low-core window), and the engagement rule (H) reads
the later T.

### C. The honest expectation (item 2; ADR-028 L.2's form, for the README and the CHANGELOG)

**C.1 What it buys.** Parallel allocation-heavy work stops being limited by stop-the-world
collections: today's 13 % of the time in pauses on 15 workers should fall to a few per cent, because
most young objects die where a worker can recycle them without anyone else stopping. No stop of the
world except when memory truly runs out; a domain's own pause bounded by its budget, independent of
the live heap; level two reclaiming the global space in the background.

**C.2 What it costs.** A store test on every reference store where engaged (J; not charged when not
engaged, R); a marker thread taking part of a core (E.5); space the mark-region form cannot use:
line waste and fragmentation (I.4), which a forced collection compacts, and floating garbage until
the next cycle (E.1); a weak reference's read consulting the collector's data (N). Level-one
compaction adds jitter to parallel operations (D.6). A forced collection when the space runs out
still pauses every worker for time proportional to the live heap. Level one's coverage is
deliberately narrower than "all allocation": everything the runtime allocates for its own records is
global (D.1), and any path not audited freezes the domain (D.2), so the census may show less yield
than the administrator's premise hopes. It is not expected to help a program of one worker, or a
program whose allocations outlive their domain.

**C.3 Level two's own rule.** After R1 is built, WS-P8.6 reads how much the global space grows under
W5, W7 and W8 with level one and the forced collection alone: if the forced collections stay within
the administrator's limit (open question 6) over a long run, level two is not built (off-ramp 2):
the expectation then says "the concurrent collector reclaims young objects without a stop;
long-lived garbage waits for a forced collection".

**C.4 The sentence for the README, should the shape be built:** "On machines with enough cores,
ManyTalk reclaims most short-lived objects per worker without stopping the others and reclaims the
rest in the background; the stop-the-world collector remains for one- and few-core machines and as
the safety net when memory runs out."

### D. Level one: its unit, who can hold a reference into it, what is left

**D.1 The unit, and what goes into it: an allocation domain, in the worker's context (open question
1).** The administrator's reason for two levels (11:01) is that an execution context is likely where
most garbage is produced, and that is what level one's unit is: **an allocation domain**, a process
with its home region or default lease (ADR-018 A9.1), or an actor's home (a turn process runs under
it, ADR-017). "In the context of a worker" is how it is executed, not what it covers: workers are
not processes, a process migrates between workers (ADR-015 H1), a worker runs thousands of processes
in quanta, and a nursery keyed by the worker would hold objects whose frames another worker is
running the moment a process is stolen. Its **level-one space** is the set of chunks that domain's
level-one allocations filled since it last gave them up, held by the domain's record (`Process`, or
the actor record between turns), carved from the chunk pool (I.2); like an attempt (ADR-019 B.8) its
current chunk is attached to the worker for a quantum, and a stolen process takes its chunk list
with it.

**Allocation is global unless its site says level one.** `AllocRequest` gains a route, by default
global, and a request is routed to level one only at the sites of this list, when engaged, outside
an attempt (M.1), and only under the domain's own home or default-lease tag
(`process.authority.alloc_stack` empty, `Interpreter::alloc_tag`):

- the `basicNew` and `basicNew:` primitives (program instances);
- a `BlockClosure` (bytecode `PushClosure`) and the `Context` of a frame;
- the number boxes (`alloc_float`, `alloc_integer`), the values the compiled code builds
  (`PushConsArray`, the value constructors) and the other allocating bytecodes.

Everything else — the non-test `with_tag(Tag::RUNTIME)` lines (51 on this tree) but one, the
`Collect` results Array (`structured.rs:2937`), `new_array` and `new_runtime_array` wherever they
are not on the list, every facility's objects, an explicit lease's or region's storage, shared
regions, region 0, Symbols, code — is global. **`Context` is level one**, the one `Tag::RUNTIME`
exception: `blocks.rs:58` allocates it for every block-creating frame and moves the frame's
temporaries into it, so it is the execution's own, and `boundary.rs`' rule 1 refuses to pass it
(`Violation::Context`).

**D.2 Who else can hold a reference into it: invariant I1, and how it is enforced (the
administrator's question).** **I1**: an object of a domain's level-one space that is not marked
escaped is referenced only from the domain's own frames and rooted locals, its own level-one
objects, and its own records (`Process`, attempt record, actor record's fields). An escaped object's
referents are escaped or global. A level-one object that is recycled must be unreachable, and the
only references level one can see are the domain's, so I1 is what makes recycling sound; it is
enforced, not assumed: **every Rust path that runs on behalf of a domain is either audited as
level-one-safe or begins by freezing the domain**. The review's counterexamples (a `Collect` result
Array shared with `OperationView`s, a `SafeCallable`'s template, `binding_snapshot` copying dynamic
bindings into a scope record) are all Rust paths writing references into runtime holders; none is
safe to audit away one by one, so the rule is a default and the audit covers the exceptions.

| Rust path on behalf of a domain | Default | Exceptions |
|---|---|---|
| A primitive (`corpus/PRIMITIVES.md`: about 240 names; the registry's `PrimitiveEntry`) | a new column `escape`: **`Freeze`** by default, or `Safe` after audit (the registry's other per-mode columns are the precedent) | WS-R1.3 audits the hot ones in the census's ranking: `basicNew`, `basicNew:`, `at:`, `at:put:`, `size`, the numbers, `==`, block `value…`, the byte primitives. `Safe` means: stores references only with the store test, hands no reference to Rust memory or another domain |
| A native frame's step (`step_native`) | `Freeze` | audited individually when the census says they matter |
| Unwinding and signal delivery (`unwind`, exception allocation, DNU's message) | `Freeze` | none needed at first |
| A process's end (`Executor::settle`) | the result's closure escapes (below), then the domain's chunks are given up in O(chunks) | allocation-free, so inside §27.6.8's settlement rule |
| The bytecodes in `exec::<M>` | audited in R1.4 (`PushClosure`, `Store*`, the allocating bytecodes, `Send`'s DNU path) | a shared store with a level-one value: the escape (below) |
| The scheduler's park, wake, pick-up | hands over the domain's own record | nothing |

**Freeze** (`Heap::freeze_domain`): every level-one chunk of the domain becomes global in place (its
kind entries, I.2); nothing moves, nothing allocates; O(chunks); the domain goes on with fresh
chunks. It is sound with no argument per site: a path that freezes first has no level-one object
left to mishandle. **Escape** (per object, in the collector's own side bitmap): the closure of a
reference is walked and each level-one object reached gets the sticky **escaped** bit, its chunk
kind becoming `L1X` so that stores into it take the slow path of J.3. It allocates nothing (a
pre-reserved stack; on overflow the domain freezes). The walk follows weak and ephemeron slots too
(their referents escape; S3). Escaped objects are live for level one and reclaimed only by level two
(E) or a forced collection; an escape while a cycle runs also sets the object's level-two mark until
recycling ends (E.2, S4 c).

The channels, all landing on the rows above:

| Channel | Path | What happens |
|---|---|---|
| Fork, future, scope, collection arguments and captures (§6.8, §7; `capture.rs`, `structured.rs`) | a primitive, default `Freeze` | everything global before the walk; the boundary engine stays non-allocating; `binding_snapshot`'s values global at the write |
| Results (`validate_result`), failure export | a process's end | the result's closure escapes before settlement |
| Actor messages and replies (§15) | a primitive, `Freeze`, or `Escape` of the arguments after audit | as a fork's |
| A shared cell, region-0 or shared-region store (`shared_store_check`, `write_shared_slot`) | a bytecode or a primitive | the value's closure escapes at the store (no allocation, no new GC point) |
| A store through a lease, an admitted object of default storage (`validate_store`, the `escaped` mark, `fresh.rs:920`) | a primitive or a store | `Escape` of the value's closure (`Freeze` by default) |
| Borrows, grants, allocation leases (§4.15, §4.21) | primitives | `Freeze`: the lender's level one becomes global before the acceptance |
| Transfer publication, a family's frozen view, method install, class definition | primitives | `Freeze` |
| A Level 0 attempt's operands (§22–§25) | the issue (R3; M.3) | escape of the operands, or `Freeze` |
| Process migration, helping | the scheduler | nothing moves; the chunk list follows the process |
| Deferred references (§25) | never in a heap slot | not a reference into a space at all |
| `OperationCache`, the method cache, the ledger, the tables, `Interpreter` specials | written only by the rows above | hold no reference to a non-escaped level-one object |

**D.3 What is left: older or escaped storage, and the store test.** A process storing a young object
into a global holder of its own (`items at: i put: x`, `items` frozen or from the image), a holder
lent to it, or an escaped object, is admitted by the owned path of `barrier::write_slot`
(`Admit::Owned`, `barrier.rs:905`) with no check that could tell the object's age: **the one case
the authority model does not catch**. When engaged, a reference store tests the holder's kind (J.3):
**holder plain level one → no further test** (only the domain writes it and level one reads it only
when the domain is stopped); **any other holder, the slow path: a level-one, not-escaped value's
closure escapes** (D.2's walk), and while a cycle runs the store shades (E.2). There is no
remembered set. A holder that is level-one and known fresh takes no test at all, the site's own
allocation being level one by routing (the `Context` fill).

**D.4 One level-one collection** (the budget hit, at an allocation site; or a parked domain, D.5).
Non-moving, mutator paused for it (the domain's own process alone):

1. **Roots.** The domain's `Process` or actor-record fields, the primitive's lent roots, the
   worker's `scratch`, read through a read-only visitor over the existing `Roots` walks (no slot is
   rewritten).
2. **Mark.** From each root reference into the domain's `L1`/`L1X` chunks: an escaped object is left
   alone (its referents are escaped or global), any other is marked in the side level-one bitmap and
   its slots scanned. A weak slot is not followed. **An ephemeron**, as ADR-023 D.1's fixpoint in
   small: a key that is global, escaped or already reached counts as reached and its value is
   traced; a plain level-one key not yet reached defers the ephemeron until it is, and an ephemeron
   whose key is never reached is cleared (S3).
3. **Recycle in place.** Per chunk, the line map is rebuilt: a line is free if no marked or escaped
   object overlaps it. The domain's chunk list records the holes; a wholly free chunk returns to the
   pool. The marks are cleared. **Above a live bound (four times the budget, a judgement) the domain
   freezes instead of carrying its survivors from trace to trace, so that re-tracing is bounded
   (S6).** The domain's own weak slots whose referents proved dead are set to `nil` directly (N.1),
   the domain being stopped.
4. **At the process's end** (`Executor::settle`, before `settle_from`; allocation-free, §27.6.8):
   the result's closure is escaped and the domain's non-escaped objects simply die: its chunks'
   lines are given up without a trace, O(chunks). An actor's domain outlives a turn and collects at
   its own GC points. **Most allocation should die here or at the budget: what B.2 measures.**

What is **not** done, at a level-one trace, is what R3, R7, R8 and R9 were about: no copy, no
promotion, no forwarding, no second home, no remembered set (compaction, D.6, is the one exception,
and it runs only on a context on hold).

**D.5 Twins (open question 2).** The natural reading of "we may even have them running as twins" is
**threads**: a collector thread paired with each worker, working on that worker's level one beside
it, which is what decoupling collection from execution asks for. What it needs:

| Reading | What it needs | What it costs | Recommendation |
|---|---|---|---|
| (a) A **twin collector thread** beside each worker tracing the worker's running domain concurrently | a consistent view of a running domain: its frames at a handshake (Rust memory), and every store into its level-one objects during the twin's trace reported: the domain's chunks get kind `L1T` for the trace so that stores into them take the slow path (J.3), and recycling waits for a handshake; a thread per worker, or a small pool, kept off the workers' cores | twice the runnable threads where cores are scarce (the release machine has no SMT and 16 cores for 15 workers; the administrator's Windows machine has two threads a core), the store test's slow path taken on the domain's own stores during its trace | **the administrator's question**; recommended as a second stage, after level one on the worker is measured: its pause is expected to be tens of microseconds to a millisecond (B.3), and a twin removes only that |
| (b) A twin for **parked** domains, tracing a domain while it does not run, under its slot lock | a pool of helper threads and the slot-lock path the marker uses (E.2); no store test, because no one is running the domain | one thread of work where it is free; cannot help a domain that never parks | built with (a) or before it, if the census shows L1 budget hits on domains that park |


**D.6 Level-one compaction (the administrator's 11:28; the one exception to "nothing moves outside
the forced collection").** "We may allow the level 0 collector to compact "his" memory when the
worker is on hold and a fragmentation threshold is reached." (Read as level one; the record keeps
that name, Level 0 being speculation here.) It answers level one's fragmentation, and only that.

- **What may move.** Only plain level-one objects of the domain: never an escaped object, a frozen
  chunk, or anything another worker or the runtime can hold (I1). An object with an ID is escaped
  (N.5).
- **On hold.** A context no worker runs. A **parked** context compacts on the worker that takes it
  up, that worker waiting; only a twin, which must be a `WorkerSlot` so that a round can stop it,
  makes it so that no worker waits (D.5 (b)). A **running** context compacts at its own GC point,
  and its worker waits ("the worker cannot continue before"): that worker alone, for that context
  alone.
- **How every reference is found.** The compaction runs from D.4's GC point: the roots' existing
  `Roots` visitors (which rewrite) over frames, stack, handlers, the primitive's lent roots,
  `scratch`, the domain's records; plain level-one objects' slots as they are copied. An escaped
  object's referents are escaped or global (I1), so none refers to what moves. Rust locals: the
  GC-point rule, unchanged (L.2). The method and operation caches hold no level-one reference (D.2).
  **The per-context log holds references only during a level-two cycle, and no compaction runs
  during a cycle** (below), so it is empty. Attempts: level one is off (M.1).
- **How.** After the trace the marked words are known: **fresh level-one chunks for them are
  reserved first, and if that fails the compaction is skipped**. Then a Cheney over plain objects
  into those chunks, forwarding in the from-space object's H0 (domain-only storage, K.1), and the
  freed chunks return to the pool.
- **Level two.** Forbidden while a cycle runs: a compaction that would start is **skipped**. The
  test reads the per-worker flag set at that worker's own poll, not the global `marking` word, so
  that a worker that has not yet answered the first handshake compacts only before its own
  barrier-on, while no other worker can hold a reference into its context.
- **The threshold** (a judgement, tuned by P8.6): compact after a level-one trace when **waste is
  high**: the marked words are less than half the words in the domain's occupied lines (what `dead`
  ≥ 70 % predicts after every trace is healthy recycling, not waste, so the test does not read chunk
  occupancy).
- **The jitter.** The pause is the copy of the domain's live plain data, bounded by the live bound
  (D.4), about 1 ms at 3 GB/s in the worst case; it lands on one worker at unpredictable moments,
  which adds jitter to parallel operations that wait for that worker; **measured** by the `level1`
  row's pause histogram with and without compaction on W2 and W3's callbacks at 15 workers, and read
  at the keep rule (U).
- **The forced collection with it.** Compaction removes level one's fragmentation; the global space,
  frozen chunks and escaped objects still fragment, and they are the forced collection's to compact:
  P8.6 reads the forced rate on W7 and W8 with compaction on.

### E. Level two: global and partial

**E.1 What one cycle covers (open question 3; the administrator's "does not need to collect
everything in one cycle").** Two readings, different in cost:

- **Temporal partiality (recommended).** A cycle takes one snapshot of the whole global space and
  reclaims what was unreachable at that snapshot. Everything that dies during the cycle waits for
  the next one; lines with survivors stay until they are free or a forced collection compacts. That
  is "does not collect everything in one cycle", and it costs nothing beyond J's coupling.
- **Spatial partiality.** A cycle covers part of the global space: references into the part must
  then be known from everywhere else (a remembered set over the global space, what G1 keeps, general
  knowledge), and cycles spanning parts need a way out.

**The record's reading of the administrator's premise:** a snapshot of the whole space needs no
world stop, only per-worker handshakes (the classic on-the-fly result, general knowledge, here
tested by the model of O.2); what it cannot do is reclaim, in that cycle, what dies during it. The
administrator's conclusion stands for that reason.

**E.2 A cycle.** Triggers: occupancy (lines in use, in the kind and line maps) passes **50 %** of
`capacity` (a judgement: half leaves the cycle room to finish before the forced collection, P8.6
tunes it); or pressure a cycle can relieve (the actor table above 75 %, the tag budget's low-water
mark); or a long interval while the heap has grown, so that settlement is bounded in time. The
steps:

1. **Barrier on (first handshake; an attention bit at each worker's own poll).** The worker turns on
   the slow path's **hybrid** shading (J.3): a store into a global, `L1X` or `L1T` holder shades the
   old and the new value. Global objects it allocates are **white until its own root scan** (step
   2); after it, the worker's global allocation goes into holes it records as black (black per
   recorded hole, no per-allocation mark). An **idle or held** worker does not poll: the requester
   answers for it with the compare-and-swap `IDLE → HELD` a round's leader uses (`handshake.rs`),
   acting on its behalf from its lent roots, and restores it; the marker's own `WorkerSlot` is
   attached (E.5).
2. **Roots, per domain, with a cycle stamp (second handshake).** A worker scans **its current
   domain**: frames, stack, `scratch`, and every live level-one object reachable from them, pushing
   each reference into the global space or to an escaped object; then stamps the domain. The
   **marker** scans the domains no worker holds under the scheduler slot's mutex
   (`Scheduler::trace_roots`' walk skips a running process, `scheduler.rs:4031`). **The stamp closes
   the hole of a domain that runs when the walk passes and parks before its worker's poll**: a
   worker that parks a domain, picks one up or ends a quantum scans it first if its stamp is old,
   and a domain created during a cycle is stamped at creation, its initial references shaded by its
   creator. Actors between turns are scanned by the marker under their record's lock, **as ephemeron
   roots** (the reference's reach deciding the value part, ADR-023 D.4), so that a self-reference
   held in an idle actor's state does not keep it alive (S11).
3. **Runtime structures** are scanned under their locks, by a rule rather than a per-table argument
   (S8): no walk writes, and every field a shared holder keeps is a `RootOop` (step 4).
4. **Every oop entering or leaving a Rust-memory root is shaded while a cycle is on** (R4 c): frames
   are scanned at the stamp; everything else that holds references in Rust memory — a mailbox, an
   endpoint, a future result, a lease, a scope record — becomes a typed **`RootOop`** field whose
   assignment shades the old and new values and whose removal shades the value. WS-R2.0 converts the
   fields of **every shared structure a level-two walk reads** — `mt-ledger` (about 90: `lib.rs` 13,
   `scopes.rs` 43, `leases.rs` 5, `actors.rs` 31), the authority tables' grants' targets and region
   controls, the access queues, the family words (`tm.rs:2506`) and `World` — and their `trace`
   takes `&RootOop`, so that an unconverted `Oop` field does not compile; the walks read and never
   write back (`mt-ledger/src/lib.rs:809` would otherwise lose a concurrent result). An exhausted
   log block inside a `NoAllocZone` hands its full block to the marker and waits for an empty one
   (S8).
5. **Marking.** The marker pops references: a global object or an escaped object in level-one space
   is claimed in the side level-two bitmap (I.3) by a compare-and-swap, its slots read with relaxed
   loads (ADR-015 §5.5) and pushed; a reference to a plain level-one object is not followed (it is
   not in this domain of tracing, E.3), nor one into a discarded attempt chunk. Black allocations
   and objects of chunks frozen during this cycle count as marked (a freeze first runs the domain's
   step-2 scan). **A line level one has freed during a cycle stays with level one until the cycle
   ends**, so a stale reference the marker holds can never meet memory reused as a global object (R4
   d, I.2).
6. **Termination (third handshake).** Each worker flushes its SATB buffer (pre-reserved blocks, no
   allocation; a full block goes to the marker) to the marker; with every domain stamped, every
   structure scanned, and the queue and all buffers empty across a handshake, marking is done.
7. **Settlement (the fourth handshake, then the verdict, then a fifth).** At the fourth handshake
   each worker flushes its log and **retires its current global hole**; **every global hole a worker
   opens from then on is recorded and excluded from step 8 until recycling ends** (S4 b). The marker
   drains its queue to empty. **Dead, for a weak referent, means: global or escaped, unmarked,
   outside every recorded black hole and `GlobalBlack` chunk**; a plain level-one referent has no
   level-two mark and is never judged here (level one judges it, N.1). The verdict, slot by slot
   with no wait on either side (the pending state, N.1): the marker CASes the slot from `R` to the
   pending `R†`, fences and reads the mark; **`nil` is written only if no reader has won**. The
   marker answers a stop's poll only between slots, so it never holds a pending slot across one. The
   fifth handshake flushes the shades of reads that were in flight (a read does not span a poll) and
   carries the census's cache flush; the marker drains again. Then the idle actors' ephemeron roots
   and the tag census (N.2, N.4) and the filter of the `escaped` bits of unmarked objects (an object
   escaped after its worker turned the hybrid off was given a mark by the escape, S4 c). The hybrid
   half turns off.
8. **Recycle in place.** Global chunks' line maps are rebuilt from the level-two marks and the
   recorded black holes (the bitmap itself cleared lazily at the next cycle's start, S15), holes
   opened after the fourth handshake excluded until this step ends. **An `L1X` chunk of a live
   domain has only its dead objects' escaped bits filtered: the owner's next trace frees those
   lines, a level-two mark saying nothing about plain objects there (S4 a)**; only ended domains'
   chunks are rebuilt by level two. A chunk wholly free joins the pool; a chunk that an abort marked
   `discarded` has its table label reset when it is recycled (S5). The marker never writes a
   program-visible word but those `nil`s.

The model of O.2 must seed each defect: R4 (a) to (d), the stamp, `RootOop`.

**E.3 How references across the parts stay known.**

| From → to | Known by |
|---|---|
| global or escaped → level one plain | none, by I1 (D.2, D.3): the store test escapes the value first |
| level one → global or escaped | the domain's root scan pushes them (step 2) |
| one domain's level one → another's | none, by I1 |
| global → global | the snapshot, kept honest by the hybrid shading (step 1, J.3) |
| Rust-memory roots ↔ anything | scanned at step 3; every entry and removal after that shaded (step 4) |

**E.4 Everything unreachable is reclaimed eventually (the administrator's condition).** Level one's
garbage at the domain's next collection or end; an unreachable escaped or global object by the next
cycle after it becomes unreachable, its lines free when no live object overlaps them; the rest (a
line with a live neighbour, fragmentation) by the forced collection; weak referents, ephemerons,
unreachable idle actors and retired tags **at the next cycle's settlement or at a level-one trace,
ordinary in both (N)**.

**E.5 Where the work runs.** Level one: on the worker, no extra thread (twins, D.5). Level two: one
background marker thread, started only when engaged; **the marker is a `WorkerSlot`** attached as
the others are, so a forced round stops it at its poll (between bursts of marking, holding no oop
across one). Workers default to cores − 1 (ADR-011 A.2), so the sixteenth core is what the marker
spends, and U reads what it costs.

### F. The forced collection (the only stop, the only compaction)

**F.1 What "out of space" means.** The allocator can find neither a hole big enough in the free pool
nor a fresh chunk within the threshold (`Space::acquire` fails, the condition of today's
`reserve_after_collecting`). With fragmentation (I.4) this can come while some lines are free: the
numbers on W7 and W8 say how often. Requested collections (`RuntimeDiagnostics collectGarbage`, the
stress mode, image save) go the same way. A full actor table or a tag shortage **starts a cycle**
(N.2, N.4), not a stop, when level two is built, and the requester waits for that cycle's
settlement; on off-ramp 2 it is a forced collection, stated plainly.

**F.2 What it does.** **Today's code, unchanged in substance**: the requester leads
`collect_world(Cause::Full)` under the handshake's stop. The marker is one of the workers stopped;
any level-two cycle is abandoned (its bitmaps dropped, every SATB buffer and the marker's queue
reset); weak references, ephemerons and the census run as they do today, over slots the cycles have
already reset to `nil` where proven dead (`copy` reads them in `gc.rs:655` and `:771`, S2), no slot
left pending (N.1). A chunk an abort marked `discarded` and that a cycle recycled has lost that
label (E.2 step 8), so `copy`'s linear parse of discarded chunks (`gc.rs:855`) still parses only
what it should (S5). Every live object ends in the to-space compacted, global, with the side tables
reset (level-one chunk lists emptied, escaped bits cleared). The serial copy stays as long as U's
numbers do not ask otherwise.

**F.3 What it serves**: the reference executor always (H.3), a machine below the engagement
threshold, `collectGarbage`, an image save, and the compaction level two cannot do.

**F.4 How often before the design counts as failing (open question 6).** Default: on W2, W3, W5 and
W8 no forced collection in steady state; on W7 (the retained heap) at most one per minute of a long
run and under 1 % of its time. More than that fails the keep rule (U); the fixes are level-one
compaction's threshold (D.6), the level-two pacing, the budgets and the line size; if none works, an
off-ramp.

### G. What "does not stop the world" allows, plainly (the administrator's question)

The collector causes **three kinds of waits** when engaged, and only the third stops every worker;
the fourth row is not the collector's.

| Wait | Who waits, for what | How long | Stops the world? |
|---|---|---|---|
| Level one | the domain's own process, at its budget (at its end nothing is traced) | ∝ its live level-one data; ≤ 1 ms at the 99.9th percentile as the target (U; open question 5) | no |
| Level two's handshakes (five per cycle, E.2) | each worker separately, at its own next poll, or answered for when idle | a poll, plus its domain's root scan at the second; each short | **no global stop**, but every worker must answer each; a worker in a long primitive delays only the cycle, never another worker |
| Forced collection | every worker | ∝ live (today's) | **yes**, the only one the collector ever causes |
| The runtime's non-collector rounds: authority quiescence, transfers, code modification, image save (ADR-011 A.2 step 6, ADR-015 H2) | every worker, microseconds | unchanged, and not collector stops | yes, and they stay |

If the administrator reads "does not need to stop the world" as forbidding the per-worker handshakes
too, the design has no answer: a snapshot needs each worker's roots and a moment the barrier is on.
The record says so for the administrator to judge; open question 3 carries it.

### H. Two collectors and when the concurrent one is engaged (the administrator's 10:03)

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
| `--gc=concurrent` with `--level0` before R3 | a usage error until R3 (M.3); `auto` with `--level0` before R3 (or on off-ramp 3) chooses `stw` silently |

**H.4 When it is chosen.** Once, at start-up, before the heap is created. Switching at run time is
possible at a forced collection (the side tables created or dropped, the marker started or stopped,
the store test's path swapped at the next `Step::ModeSwitch`), and it is **not recommended**: no
workload on record changes its core count at run time.

**H.5 What is the same under both.** One object format (the header words are unchanged, K), one
image format (I.5), the same two semispace reservations (I.1): an image runs under either; `verify`,
`inspect` and `RuntimeDiagnostics` unchanged. The side tables (kinds, line maps, bitmaps) and the
marker exist only when engaged; hole allocation (I.2) is reached only when engaged.

### I. The heap's shape (item 4)

**I.1 The two semispaces stay.** One reference form (`base + 8 · word_index`), `SPACE_STRIDE` and
the reservation of `max_words` words per semispace do not change. The forced collection is a copy
from one semispace to the other as today, so every semispace reservation ADR-024 to ADR-027 built
keeps its code, and an image relocated at load lands in the active semispace. Under the concurrent
collector the active semispace is **the address range the heap uses**; nothing else uses the other
until a forced collection flips them.

**I.2 Chunks, lines and holes: what bump allocation becomes.** Today's chunks stay the unit of
carving (the bump pointer of `Space::acquire`, committed ahead of use on Windows). **The chunk table
stays as it is: append-only, sorted by start (R9)**, each entry a chunk the bump pointer once
carved; recycling happens **inside** chunks, never by entering new ones, so `push`, positions and
`attempt_of` keep their invariants. An engaged run adds the collector's own structures, none of them
visible to the world:

- **A chunk kind table**, one byte per 512-byte granule of the heap's virtual range (a constant
  base, the table virtual and touched only where used; level-one chunks start and end on granules,
  so one chunk has one kind): `Global`, `L1`, `L1X` (a level-one chunk holding an escaped object),
  `L1T` (being traced by a twin, D.5), and `GlobalBlack` (frozen during the current cycle,
  whole-chunk black, E.2). Zero is `Global`.
- **A line map per chunk** (one byte per 128-byte line; 64 and 256 are the census's alternatives):
  "occupied" as the last level-one trace or level-two cycle computed. Objects may span lines, as
  today they span whatever they span.
- **The free runs ("holes") of a chunk** (a small list rebuilt with the line map). **The allocator's
  fast path is unchanged**: bump a pointer against a limit; the limit is now the end of the current
  hole, and the slow path goes to the chunk's next hole, then the chunk pool, then the bump pointer.
  An object too big for a hole goes to the next hole that fits, an empty chunk, or a dedicated chunk
  off the bump pointer. An object is filled at allocation (as `alloc_with` always does), so recycled
  lines need no clearing.
- **A chunk's kind changes** at a freeze (`L1`/`L1X` → `Global` or `GlobalBlack`), at an escape
  (`L1` → `L1X`), and when wholly free (returned to the **chunk pool**, reusable under any kind, but
  never as global during a cycle if it was level-one in that cycle: E.2's rule against the marker's
  stale reference, R4 d). A pool holds free chunks and global holes; each worker keeps a small
  bounded cache of them, handed back at the handshakes and drained before a forced collection, so
  that per-worker pools cannot strand memory before a stop (R9).

**I.3 The bitmaps.** One bit per two words of the heap (the smallest object is two words), side
memory, created only when engaged, never in the header (K): the level-one mark, the sticky
**escaped** bit and the level-two mark. 16 MiB per 2 GiB semispace each.

**I.4 Fragmentation and the forced collection's frequency.** Recycling at the line wastes what lies
under a live neighbour and what a hole is too small for: a program of many small objects loses
little, a heap of mixed sizes loses more, and level two reclaims nothing inside a line a live object
overlaps. Only the forced collection compacts. So the **forced collection's frequency is what
fragmentation costs**: a heap that cannot place a large object and has no fresh chunk within the
threshold stops the world. The census reads the hole-size distribution and the waste at each line
size (P8.1, W7, W8), P8.6 reads real forced rates on long runs, and F.4's limit is what the design
answers to. Over-threshold growth is bounded by the threshold as today.

**I.5 The memory headroom.** A domain's level-one budget (256 KiB by default; P8.1 chooses among 64
KiB, 256 KiB and 1 MiB); floating garbage until the next cycle; lines lost to fragmentation. Level
two's trigger is 50 % occupancy of `capacity` (E.2). Windows' reservation (ADR-024 B.6, ADR-027 B.1
(ii), D60): a recycled chunk stays committed, and the `View`'s carved prefix already covers it, so
**the access path does not change and `--zeroed-semispaces` keeps its meaning; the new heap shape
replaces nothing the platform rounds built**, and D60's revisit is unaffected.

**I.6 Image save and restore (ADR-005).** Unchanged. Saving requires a forced collection first (it
already collects), which resets the side tables and leaves the image with none of them; the loader
(`Heap::load` through `copy`) lands everything in the active semispace. Image format stays 1.

### J. The smallest coupling, and the barriers (item 5; the administrator's 11:01)

**J.1 The premise, and what it does not remove.** The administrator is right that collection need
change nothing visible, and that garbage stays garbage. It does not by itself remove one thing: **a
tracer reading while the world writes can miss a live object** (a reference moved from a place not
yet scanned to one already scanned, the original cleared), and such an object would be recycled in
use. So something must tell the collector about those writes, or give it a consistent view. The
candidates, each for both platforms, and what remains of each:

| Candidate | What it asks of code | What it asks of the machine | The cost that remains | Verdict |
|---|---|---|---|---|
| **A per-context log, kept only while a cycle runs** (the administrator's reasoning of 11:14: every reference move passes through a running execution context, which is the one place that sees each move): the context's own store path notes what it stores and overwrites in a buffer of its own, which the collector drains | one local check of a per-worker flag on the store path, and an append while a cycle runs | nothing: a worker-local buffer (per worker, since a quantum runs one context; pre-reserved blocks, drained at the handshakes) | during a cycle, an append per store into a global, `L1X` or `L1T` holder; no shared write per store, no stop, no change the world can see. **It is what level two's shading is** (J.3), and **it sits in the access barrier's owned store arm, after its admission**, sharing that path's cost and nothing of its tag test | **Recommended for level two**. It is cycle-only by its nature: outside a cycle it costs a flag test or, if the D.3 kind test already exits first, nothing |
| **A store test active only where needed** (J.3): the slow path of a one-byte kind test on every reference store; the shading it does during a cycle | one load and one branch per reference store where engaged | nothing | the test everywhere (priced by P8.3), the shading during a cycle | **Recommended; it is also level one's own need** (D.3), so level two's coupling adds only the shading |
| **No barrier in code, the operating system tracks written pages**: a final rescan of dirty pages, or **fault-time SATB** (general knowledge: write-protect at the cycle's start, a first-write fault logs the page's old references, which needs no final stop) | none | Windows `MEM_WRITE_WATCH`/`GetWriteWatch` or `VirtualProtect`; Linux soft-dirty or `userfaultfd`; macOS `mprotect` and an exception handler per first write | a fault per first write to each page per cycle (P8.3b's numbers), a final stop for the dirty-page form, per-platform machinery, Rust-memory roots unaddressed; level one's need remains (D.3) | **priced by P8.3b, not recommended unless its numbers change this**: the administrator wants the decoupling complete, so the fault-time form's numbers go to the administrator (open question 7) |
| **A copy-on-write snapshot of the heap** | none for the world | macOS: `mach_vm_remap` copy, Windows: `PssCaptureSnapshot`, Linux: `fork` of a multi-threaded process (only the caller survives), so three different mechanisms | a stop to take a snapshot consistent with the roots; page copies on every first write; again a stop | **not recommended**, for the same reasons |
| **What ManyTalk's rules already give** | none | none | single-writer ownership: **the owner alone writes its owned storage**, so a domain traced while stopped needs nothing for its plain level-one stores (D.3, D.4); the authority checks catch every cross-domain store into a slow path; shared stores already pay a versioned protocol, so the slow path joins them | **Used in full**, and it removes the need on plain level-one stores; it does not remove the need for level two, whose objects a second thread reads while their owners write |
| **None: no coupling** | — | — | a tracer would then miss a store it did not see, so **the design cannot claim zero coupling**: unsound | excluded |

**What the per-context log does not cover.** Every reference a *context* moves is seen by its own
store path, but references also move **through the Rust runtime**: a message taken from a mailbox, a
result deposited in an endpoint, a future's result, a lease's or scope record's field, a `Process`'s
frames when another worker takes it. Those moves are not stores of a context, so the log alone does
not see them; they are `RootOop` fields shaded on assignment and removal (E.2 step 4), and frames
are scanned at the stamp (E.2 step 2): the same consistency, on the runtime's side. The log is also
of no use to level one's own need, which is not a cycle's: a global holder that receives a level-one
reference between two traces must be known **at the next trace, whenever that is** (D.3), so level
one's test is always on while engaged (with a log, a remembered set; with an escape, what D.3 does;
either way the same test); a level-two-only design (no level one at all) would be truly cycle-only,
at the cost of level one's whole yield, which the census weighs (B.3).

**What remains, stated plainly (open question 7; the full list, S9). Level one is not decoupled from
execution until a twin exists**: it stops its own context for its trace. What the design couples, in
full:

1. when engaged, a **one-byte kind test on every reference store**, with a slow path on
   non-plain-level-one holders (level one's need, D.3), and in `Heap::write_ref` and `RootOop::set`
   the same test, which also tests the **value's** kind and escapes it, panicking in a debug build,
   so that the runtime's own writes are caught by construction (S7);
2. **while a level-two cycle runs**, the store path's own log of old and new references, a local
   buffer drained by the marker; black allocation per retired hole, no per-allocation mark; the
   arm64 store-store fence on publication of a global object (O.1);
3. **per-worker handshakes**, five in a cycle (the fifth also the census's cache flush), answered at
   a poll or, idle, by a compare-and-swap;
4. **`RootOop` shading** on Rust-memory roots during a cycle, which cover what the log cannot see
   (references moved through the Rust runtime);
5. **a weak read**: a format test on `PushReceiverVariable` and `instVarAt:` while a cycle is on, a
   shade, a fence and a re-read of the slot, helping a pending slot (`R†`), with no wait (N.1);
6. **a freeze at every unaudited Rust path** (D.2), and a level-one trace's or compaction's pause of
   its own context (the only collector wait a context sees outside a forced collection).

When not engaged, none of this is present (R). The coupling is not zero.

**J.2 Every path that loads or stores a reference, classified (the full table, R6; counted on this
tree, tests and comments excluded).** Loads need no test: an object moves only in a stop or, a plain
level-one object, at its own context's compaction at a GC point (D.6), and no reference to it is
held elsewhere. The store sites:

| Path | Sites | Class | What it takes when engaged |
|---|---:|---|---|
| Interpreter stores through the access barrier: `write_slot`, `Admit::Owned` (`barrier.rs:905`), the `Mode` hooks (`write_owned`, which gains the value), `write_temp` (`exec.rs:750`, `blocks.rs:138`) and `rt_set_owned_slot` | 4 | owned | the D.3 test, behind `M::ENGAGED` (J.4) |
| Stores to shared locations: `write_shared_slot`, the versioned protocol (`shared.rs`: 7 `set_slot_seqcst`), TM's commit write-back (`tm.rs`: 3), `Tx::release_level0` | ~11 | shared | holder always global: the slow path (value's closure escapes; shading during a cycle) |
| `rt_set_slot`, trusted runtime writes | 345 (`structured.rs` 45, `primitives/ownership.rs` 40, `primitives/concurrency.rs` 30, `executor.rs` 27, `actors.rs` 27, `actor_diagnostics.rs` 24, `primitives/objects.rs` 20, `actor_persistence.rs` 17, `primitives/system.rs` 17, `allocation.rs` 15, others) | runtime | inside default-`Freeze` paths nothing is level one (D.2): no test needed there beyond the holder-global shading of a running cycle, which `Heap::write_ref` does; the audited `Safe` primitives' sites are named by R1.3 |
| `.set_slot` direct | 163 (69 + 16 in `mt-boot`, boot only; 33 + 7 in primitives; 9 in `descriptor.rs`) | runtime, boot | boot writes need nothing; the others as above |
| `compare_exchange_slot`, undo-log rollback (`transactions.rs`), Level 0 recovery | 4 + a few | shared, rollback | `write_ref`; rollback is a store like any other and its shading uses the pre-reserved SATB blocks (no allocation inside `NoAllocZone`) |
| TM read set, redo buffer; the ledger, endpoints and tables holding `Oop` fields | Rust memory | roots | `RootOop` (E.2 step 4) |
| Value completion (`complete_value`) | 1 | no reference store (H0/H1 of the owner's own construction storage) | none |
| Bulk operations (`replaceFrom:to:with:`, copies) | primitives | through the rows above | per slot or per object as the audit says |

This is more than the 7-row sketch of the first version: R1.3's inventory work follows the table.

**J.3 The test and its forms, priced on the spike as compiled code would pay them (P8.3).**

| Form | The test | Notes |
|---|---|---|
| **K (kind table)** | `kind(holder)` ≠ `L1` → slow path; on it, the value's kind and escaped bit, the shading | one byte load, one branch on a plain-L1 holder; needs the table address (a register in compiled code); no layout change |
| **H (header bit)** | bit 6 of the holder's H0 (a word the interpreter's accessor already loaded) | one branch on a loaded word in the interpreter; compiled code loads H0 for it; a layout change (K.2) and a write of the bit at escape and freeze |
| **The shading (the per-context log)** | during a cycle, in the slow path: the old and the new value, appended to the worker's own buffer (J.1, E.2) | cycle-only; the marker drains it; a full block goes to the marker |
| **L (load barrier)** | a test on every reference load, for comparison | the price A.3 rejects, as a number |

The rule for choosing: **K unless H is more than 0.3 ns per store cheaper on the tight loop on both
machines**. So whether the layout changes is **decided by this number, not asked of the
administrator, who is told at the go/no-go** (S14): the engine plan's question "whether the heap's
layout may change" is answered here. The store of a holder known fresh in level one needs no test
(D.3, S.2).

**J.4 What a mutator pays when not engaged (the administrator's aim: nothing; R5).** The record
**does not claim** "no row above its spread" (ADR-026 A.1): WS-P7.2's notes show `step::<Plain>`
kept every instruction and 14 rows still moved above 1 + σ, worst 1.040/1.035, on layout alone, and
up to ten instantiations in the kept one-codegen-unit build will move layout more. What it aims at
and measures:

| Way | Not engaged | Otherwise |
|---|---|---|
| (a) A **mode specialisation**: `Mode` gains `const ENGAGED: bool`, each of the five modes an engaged twin, `step`, `exec`, `send_at` and the primitives' `fun` columns monomorphised per mode, `write_temp` generic | `Plain`'s body unchanged **in the instructions it runs**; but code placement changes with the text size and the registry's new columns | up to ten instantiations of the interpreter (text size and compile time read by R1.4); only `Plain`, `InAttempt` before R3 |
| (b) A load-time choice: two copies of the hot functions, selected at start-up | none at run time, as (a) | as (a) with a build arrangement; no gain over (a) |
| (c) A dynamic test (`if heap.engaged`) per store | one byte load and a branch per reference store, every run | the cost P8.3 reads for it |

**Recommended: (a) for the interpreter's and the hot primitives' store paths; `Heap::write_ref`, in
runtime paths, tests `heap.engaged` (those paths are off the hottest loops and the guard rows cover
them); the allocator's fast path is the same bump, since holes only change its limit (I.2), and the
level-one route is chosen in the slow path and by the engaged twins' sites.** The machine-code
listing of `Plain`'s `step`, `exec` and `send_at` is compared (ADR-029 H.2's method) to show no
added instructions, and **the not-engaged cost is read by the five-placement method of ADR-029 G.2;
the tolerance is the administrator's (open question 8)**.

### K. The object header and the layouts (item 6)

**K.1 No new header bit in the recommended form.** The marks, the escaped bits and the line maps are
in the collector's side tables (I.2, I.3), H0's GC_MARK and FORWARDED bits are used by the forced
collection alone as today. No object word is written by level one or level two but two: the `nil`
the marker writes into a weak slot after every read already answers `nil` (E.2 step 7), and
level-one compaction's forwarding in the context's own from-space (D.6), on storage no other worker
can reach; ADR-015's §5.2 is amended only for the second. PINNED and the two reserved bits stay
unused. The runtime layout stays **10**, the image format 1, the bytecode 2.

**K.2 If the spike picks form H:** bit 6 of H0 is written at escape and freeze (an owner-only write
of a header word, in an amendment of ADR-015 §5.2), layout **11** and an ADR-001 amendment; an
image's saved headers have it clear.

### L. Roots under §29; Rust locals (item 7)

**L.1 What is traced when.** Level one's roots are read through a dedicated visitor over the
existing walks, without rewriting any oop: no new `Roots` semantics beyond a read-only visitor.
Level two's are scanned at the handshakes (E.2). `Interpreter::trace`
(`crates/mt-interp/src/lib.rs:2137`) is not used: it walks the shared world and clears the method
and operation caches (`:2156-2166`), and **those caches need no emptying under level one or level
two**: they hold no plain level-one reference (D.2), and only such a reference can move outside a
stop (D.6); the forced collection still empties them as today.

| Root | Level one | Level two |
|---|---|---|
| A process's frames, stack, handlers, bindings, the attempt record's logs and witnesses (`Process: Roots`, `mt-process/src/lib.rs:1137`) | its own domain's, at its GC point, read-only | at the root handshake (running) or under its slot lock (parked), with the stamp (E.2) |
| The worker's `scratch` | the running worker's | its worker's handshake |
| The ledger's records, the actor table, the authority tables, the scheduler's slots, class and symbol tables | not read (they hold no plain level-one reference, D.2), but an actor's own record is its domain's root | E.2 steps 3 and 4; their cost follows live obligations as today (§29.1, the slabs' bitmaps, `gc_costs --only roots`) |
| Level 0's tables and shells | before R3: not touched | as `Level0Table::trace`, under the slot's locks, per domain (M.3) |

**L.2 Rust locals: the same rule, and no new risk.** The rule today is that no oop lives in a Rust
local across a GC point. A level-one trace and a level-two cycle **move nothing**, and a compaction
moves only plain level-one objects at the GC point itself, rewriting the rooted locals as any
collection does; level one recycles only what the roots do not reach, and a Rust local holding a
reference is covered by the rooted-locals rule at GC points (the allocation sites' lent roots) or is
the domain's own `scratch`. Level two's handshakes are at polls. The moving collector is the forced
collection, today's. So **the rule "no oop in a Rust local across a GC point" remains as sufficient
as today**, for the same defect class: a Rust local that missed a GC point would read recycled
memory, which the verifier (O.3) and the race mode (O.4) must catch. Level-one compaction (D.6) runs
at a GC point with exactly that rule.

**L.3 How it is kept sound.** `MANYTALK_GC_STRESS=N` keeps its meaning: under the concurrent
collector a level-one trace of the running domain, **recycled lines poisoned**, every N-th of those
a compaction (D.6) and every N-th a forced collection; `set_slot`'s debug assertion stays.

**L.4 The masking rule.** `mask_depth` (cancellation masking) does not touch the attention poll. A
handshake is answered at the poll wherever it falls; a masked region delays cancellation, never a
handshake.

**L.5 §29.1 and the root set.** Every level-two root walk is the walk of today's trace: proportional
to live obligations (the ledger's and scheduler's bitmaps, ADR-011's note); bounded admission
capacities (§27.6.2, §15.10) bound these roots as they do today. The "root set" row of §34.4 gains
level two's handshake wait (U).

### M. Transactions and Level 0 under it (item 8; ADR-019, ADR-020, ADR-022, ADR-028)

**M.1 Attempts.** An attempt's allocations stay in chunks labelled with it (ADR-006 hook 11;
`Attempt.chunks` keeps its ranges, `attempt_of` and `Attempt::owns` unchanged, the chunks being the
table's), allocated when engaged as **global chunks** (D.1's route is off during an attempt, and
`Context`s of a frame older than the attempt stay outside it as ADR-019 C.3 requires); a commit
relabels them committed global; an abort discards them, and the next level-two recycle or a forced
collection reclaims them: §29's "only after affected execution has stopped accessing discarded
state", the moment today's next collection reads (ADR-019 M: chunks marked at rollback, reclaimed
after the process dropped its frames). **Level one does not run while a process is inside an
attempt**: `atomicRun` is an unaudited primitive, so its entry freezes the domain by D.2's default,
its level-one space becoming global (S7); the attempt's allocations are global-labelled. A later
slice may let level one run inside an attempt (U).

**M.2 Logs and rollback.** Undo entries (targets and old values), redo entries, read-set entries,
witnesses, the frozen view (`AtomicU64`-held in ADR-020's M), checkpoints and `reserved_failure` are
Rust memory traced by `Process`'s roots and the family's records: level two reads them at its
handshake (E.2), `RootOop` where a shared structure holds them (the family's delta and slots). Level
one is off during the attempt. The redo buffer and the dedup filter key on `(identity hash, unit)`
(ADR-019 M), so a non-moving heap changes nothing for them. Rollback's writes are stores through
`Heap::write_ref`: nothing moves; a restored reference into level one needs **no bookkeeping**,
since there is no remembered set; during a cycle the slow path shades, with SATB buffers
pre-reserved, so rollback stays allocation-free (ADR-019 B.7's `NoAllocZone`; R8). A commit's
write-back of buffered shared values uses the shared path (J.2). A reference into a discarded chunk
found by the marker is not followed and is counted (today's copy clears it,
`discarded_refs_cleared`, normally zero); **any non-zero count keeps that chunk for the forced
collection**, which clears such a reference as today (S5).

**M.3 Level 0.** Refused with `--gc=concurrent` until R3 (H.3). In R3: shells (ADR-022 C.2) allocate
only into attempt-labelled global chunks (M.1), and the owner's operands handed to a shell are
values and protocol objects (ADR-022 B.2) whose closure escapes at the issue; a shell's result is
global when accepted (its chunks relabel into committed state, ADR-022 I); a shell's frames are its
worker's and are scanned at the root handshake; `Level0Table`'s `temps`, `operands` and `result` are
its owner's and are scanned with the owner's domain (`Level0Table::trace` under the slot's locks); a
chain's segments (ADR-028 B) allocate under layer labels and log owned writes by undo as attempts'
do. No level-one collection runs for a process with live slots or an open chain.

**M.4 §29's other sentences.** "Collection must not force a deferred computation": no level touches
a deferred reference (`Oop::is_reference` is false for it, as `gc.rs:387`'s test relies on).
"Tentative references remain in domain-controlled representations": attempts' objects stay in their
labelled chunks and frames; "Publication state does not determine liveness" (N.5).

### N. Weak references and what settles with them (item 9; the administrator's "no special treatment")

**N.1 Weak references and ephemerons are ordinary in both levels.** A weak slot's referent is not
traced as a strong edge; a level-one trace or a level-two cycle that finds it unreached has proven
it dead, by the same mark that decides everything else. Clearing is the one effect the world can
see, so it is reconciled with the premise: **a weak read answers from the collector's data, and the
collector's write of `nil` comes after every read already answers `nil`**.

- **Level one** (the domain stopped): the trace writes `nil` into the domain's own weak slots whose
  plain level-one referents it did not reach; no reader exists. A referent that is global or escaped
  waits for level two. Ephemerons by D.4's fixpoint.
- **Level two.** While a cycle is on (until recycling ends) a slot holds its referent `R`, the
  pending `R†` (the same referent, distinguishable from a plain reference) or `nil`, and **`nil` is
  written only when no reader has won**; every operation below is sequentially consistent. The
  **marker**, for a dead referent (E.2 step 7): CAS `R` → `R†`, fence, read the mark; marked: CAS
  `R†` → `R` (a failure means a reader already restored it); unmarked: CAS `R†` → `nil` (a failure
  means a reader won and the referent is kept). The **reader** (the `basicAt:` family for
  `WeakArray`, `instVarAt:` and `PushReceiverVariable` for an `Ephemeron`'s named slots, with a
  format test in the engaged twins while a cycle is on, J.1): load; `nil`: answer `nil`; plain `R`:
  set `R`'s mark in the side bitmap, where the marker reads it, and log it for scanning, fence,
  re-read: the same `R`: answer `R`; `nil`: answer `nil`;
  `R†`: as below; `R†`: mark, CAS `R†` → `R`, then answer what the slot now holds. By the Dekker
  order on mark and slot, a reader that answers `R` has its mark seen or its restoring CAS win, so
  **`nil` is final, no reader answers `nil` while another holds the referent, and ADR-023 A.4's
  items 1 and 2 hold** (an entry something reaches is never lost; a vanished entry never returns); a
  reader's mark that loses is only floating. **Neither side waits**, so no round can deadlock
  against a reader and no worker waits for another (G). An ephemeron's key takes this protocol, its
  value part is cleared after the key's `nil`, and a read of the value part answers `nil` once the
  key is `nil`. Marks a late read adds are flushed by the fifth handshake and drained before
  recycling.

**`R†`'s representation (recommended: a reserved pattern in the word).** `R† = R | 0b110`, the tag
ADR-001 reserves for deferred references, which never reach a heap slot (ADR-022 D.2; ADR-028 H.1),
so in a heap slot the pattern is free and unambiguous, one atomic word with the referent in it. The
alternative, a sentinel with the referent in the collector's own table, needs a lookup on the
reader's path and a second word to keep consistent: rejected. Should heap-slot deferred references
ever be built (ADR-029 C, not built), `R†` moves to another pattern. **A stop normalises `R†` to `R`
before it traces**: the marker answers a stop's poll only between slots, so no slot is pending at a
stop, and the leader's `copy` masks the tag if it meets one (a debug assertion that it does not),
the forced collection and an abandoned cycle alike. **Raw readers treat `R†` through the same read**
(`shallowCopy`, transfer walks; a store's old value, as the shading logs it, masks the tag; R1.5
audits them), and so no raw reader, shading of an old value, undo entry or the copier ever meets a
stale slot naming reused memory: the slot is `nil` before any line is recycled (S2).

A weak object in level-one space is reached by level two through its domain's root scan; a referent
reached by neither is cleared at whichever level proves it first. Weak objects ADR-023 B.2 holds
strongly (tag 1, region 0, a shared region's, a lent region's, an owner inside an attempt) are
traced strongly by `CollectionHooks::weak_policy`, asked per tag as the marker visits.

**N.2 The tag census.** `CollectionHooks::census_limit`'s proof asks "no live object carries this
tag". Level two's marking notes every marked object's tag (reading H1, as today's copy does); the
domains' root scans note level-one live objects' tags; a retired tag no longer appears in a new
allocation, so the proof holds at settlement (step 7): **the census is an ordinary product of a
cycle**, reissue under the tables' write lock with a per-worker cache-flush handshake (as the
retirement needs today). A tag shortage starts a cycle (F.1).

**N.3 The weak symbol table.** Symbols are global (D.1). The array is a runtime table that today's
copy treats as weak; level one and level two hold it strongly, and only the forced collection
compacts it (ADR-023 D.3): **the one place weak-on-allocations treatment stays with the forced
collection**, because a compaction `find_symbol`'s binary search could see is not worth a second
mechanism (S15), and a Symbol's dead entry costs only its bytes until then.

**N.4 Idle actors.** The ledger's ephemeron roots (ADR-023 D.4) are settled in the cycle's step 7:
an idle record whose `reference` is unmarked at settlement, still `is_collectable` under its lock,
passes to `Terminated` as today (a record lock, not a stop), since SATB proves no reference to it
existed at the snapshot and no new one can be made without a surviving reference. **So idle actors
are reclaimed by ordinary cycles** (and the actor-table pressure trigger starts one when needed,
F.1; off-ramp 2 leaves them to the forced collection, stated plainly).

**N.5 Identity hashes, IDs, value completion, and §29's "one tracing domain".** H1 is copied
verbatim by the forced collection (ADR-001) and untouched by level one and level two. **The ID
table's address keys stay sound**: an object with an ID never moves (it is treated as escaped, so
compaction leaves it, D.6), but a dead object's address can be reused, so an object with HAS_ID is
treated as escaped (sticky, level two alone can free it) and its `IdTable` entry is dropped when
level two finds it unmarked. Completion is unchanged. **"One tracing domain" against two levels:**
§29 says committed and provisional objects are in one domain and "publication state does not
determine liveness": it forbids separating objects by publication state, and this design does not.
Level one partitions by owner and age, level two by what has escaped or never was level one, and the
union is one reachability relation computed in two steps: every reference from a level-one object
into the global space is a root of level two (E.3), and no reference exists from global storage into
a plain level-one object (D.3). Two levels are one tracing domain with a partition of *work*, which
§29.1's text anticipates and does not rule out.

### O. Soundness and the oracle (item 10)

**O.1 The invariants, with collector threads in the memory model (ADR-015).**

- **I1 (confinement; D.2).** A plain level-one object of a domain is referenced only from the
  domain's frames, rooted locals, level-one objects and records; an escaped object's referents are
  escaped or global.
- **I2 (no mover).** Only the forced collection moves an object, and level-one compaction moves
  plain level-one objects of a context on hold (D.6), never during a cycle.
- **I3 (snapshot).** Every object reachable at a cycle's snapshot is marked by the cycle's end, or
  allocated after it (black).
- **I4 (reclaim).** A line is reused only when no reference to any object in it can exist: level one
  recycles only lines no marked or escaped object overlaps; level two only lines its marks leave
  empty, after settlement; a discarded attempt's chunk under M.1's rule; a line freed by level one
  during a cycle is never reused as global memory in that cycle.
- **I5 (escape first).** Every crossing of D.2's table runs its action before the reference becomes
  visible to anyone but its domain.

ADR-015's tables change as "Amendments" lists: §1 gains rows for level one's reads (the domain's own
storage, its worker alone), the marker's reads (relaxed atomic loads of global and escaped objects),
the mark bitmaps, the kind table and the SATB buffers; §2 gains **H11**, the level-two handshake
(release by the requester, acquire by the worker at its poll, per worker, never stopping another, a
`HELD` slot answered by the requester). §3.3's sequentially consistent shared cells and the
versioned protocol are untouched. **Publication on arm64**: the marker must see a global object's
initialised words; the engaged allocator's publication of a **global** object carries a store-store
fence (`dmb ishst` on arm64, nothing on x86-64) before its reference can reach a holder or a root; a
level-one allocation needs none, the marker not following those, and an escape carries the one fence
before its object can be reached by the marker. WS-R2.1 puts it where a cycle needs it and P8.3
prices it.

**O.2 A model check, where it earns its place** (precedents: `level0_model`, `level0_chain_model`,
`family_model`; stateright, ADR-007's dev-dependency).
`crates/mt-conformance/tests/collector_model.rs` (WS-D10.1): two domains, a shared cell and a global
object, level one's trace with an escape and a freeze, one marker with E.2's handshakes, a domain
parked and woken, stores, escapes and weak reads interleaved. Checked: I1, I3, I4, that no store's
old value escapes the hybrid shading, that a weak read's shade precedes any verdict on its referent,
and **"a vanished entry never returns" (ADR-023 A.4)**: once a slot has read `nil` it reads `nil`
until the program stores into it, and no reader answers `nil` while another holds the referent.
**Seeded defects, each to be found**: the freeze omitted at a grant; a black object allocated before
its worker's scan (R4 a); a domain running when the walk passes and parked before its poll (R4 b); a
message moved between an unscanned and a scanned root without its shade, a `RootOop` skipped (R4 c);
a level-one chunk reused as global in the cycle (R4 d); a freeze during a cycle without its scan;
termination before a buffer's flush; a line recycled before settlement; a weak read that does not
shade, or does not help a pending slot; `nil` written while a reader holds the referent; a slot left
stale past recycling; a worker's current hole freed at step 8; an object escaped after the hybrid's
end recycled by the filter (S4 c); a compaction during a cycle, or one that misses a frame or the
log.

**O.3 The heap verifier.** `MANYTALK_GC_VERIFY=1`, also a debug-build mode: at the end of every
level-one trace and level-two cycle a full walk of the heap: every reference points at a valid
object of the right kind; no reference from outside a domain into a plain level-one object of it,
and no such reference from a global object (I1); no marked object in a line recorded free. It is the
mechanised form of today's debug assertions.

**O.4 A race-oriented stress mode, beside `MANYTALK_GC_STRESS`.** `MANYTALK_GC_RACE=N` (concurrent
collector only): a level-one trace at every N-th allocation, a level-two cycle almost always
running, with a **compaction forced between two cycles**, in the window when none is on (D.6), the
recycled lines poisoned, the marker and the workers yielding at seeded points, handshakes delayed by
seeded amounts. It runs over the soak's selection under the seeds the gates use.

**O.5 The differential oracle.** The reference executor under the existing collector is the oracle
(engine plan section 3; ADR-011 A). `tools/gc_diff.py`, in the manner of `tools/level0_diff.py`'s
`results` and `tests`: every test's outcome under `--parallel --gc=concurrent` against
`--reference`, the status and the failure text equal once the seed prefix is dropped; `workloads`
compares a program's digest across the two collectors.

**O.6 An independent soundness review is a step of the plan, placed to stop a merge.** Before R1's
first merge (level one and its escape catalog), before R2's first merge (the marking protocol) and
before R3's: a reviewer in a fresh context is given the code and the invariants, not this record's
arguments, and asked for counterexamples to I1 to I5. A blocking finding stops the merge until it is
fixed and re-read. This is W's WS-R1.R, R2.R and R3.R.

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

**Amended (slice WS-R1P.1, 2026-11-12; ADR-032 C, the administrator's decisions D93 and D94 question
2).** This record is parked (D84, D93) and the collector built instead is ADR-032's: one
stop-the-world collector whose copy is parallel under both executors. "The reference executor keeps
today's collector" now reads: the reference executor's collection copies with the heap's copy
threads, and its collection timing stays allocation-driven and per seed because the threshold, the
TLAB size and the diagnostics read the copy's exact counts, never the to-space's top; the gates'
reference seeds and checkpoint traces read what they read at one thread (ADR-032's notes of slice
WS-R1P.1).

### Q. The form, the flag and the statement (item 12)

**Q.1 The flag** as H.1. Two collectors live in one binary (the administrator's 10:03; settled). The
concurrent collector's code is compiled in every build; the engaged modes (J.4) are the only
hot-path difference. `RuntimeDiagnostics collector` and the statement's fact
(`StagedConformance current collector`, a corpus choice, beside `levelZero`) report what runs; a
test can read it. `manytalk version` does not change.

**Q.2 How the modes meet it (ADR-022's and ADR-028's method).** One constant `M::ENGAGED`, compiled
away in the twins it is false for; the hooks are the owned-store path (`write_owned`, which gains
the value for D.3's test), `write_shared`'s shading, `write_temp` (generic over `M`, R5) and the
allocating bytecodes' and hot primitives' level-one route, each behind the constant.
`Interpreter::alloc` and `alloc_with` take no `M`: the route is chosen by the engaged twins' sites,
and the hole-bumping (I.2) lives in the allocator's slow path, so a not-engaged run keeps today's
fast path. Each mode's engaged twin is reached from `run_for` by `heap.engaged` beside today's
dispatch (`crates/mt-interp/src/lib.rs:1590`, as `world.level0()` chooses `run_level0` once per
quantum; `run_for`'s `Plain` arm keeps its code).

**Q.3 `StagedConformance` and §34.4.** Conformance stages do not change: §29 is met by the existing
collector, the concurrent one is beyond them, and the stage rows read under either. §34.4's "garbage
collection" category gains level one's pause, the handshake wait and the forced collection's
frequency, beside the existing rows (U).

### R. The flag-off cost (item 13)

A barrier charges every mutator something. This record's position, after the review:

- **Not engaged (`--gc=stw`, every below-threshold machine, the reference executor)**: the aim is
  that a run pays nothing: the engaged twins and hooks compile away from `Plain` (J.4), the
  allocator's fast path is the same bump (I.2), and the registry column and the kind tables are not
  reached. **The record does not claim that ADR-026 A.1's "no row above its spread" holds as
  written** (J.4: layout moves rows above 1 + σ by itself). What is measured: the instruction
  listing of `Plain`'s `step`, `exec` and `send_at` (ADR-029 H.2) and the guard rows, read as the
  median of **five placements** (ADR-029 G.2), on both platforms, against a tolerance **the
  administrator sets (open question 8)**. Recommended tolerance: a shift of at most 1 % of the
  median-of-five on `interp`'s geometric mean and the reference suite, above which the difference is
  treated as a real cost and explained.
- **Engaged**: the store test's cost as P8.3 and U read it; the limit is the administrator's (open
  question 7). Recommended: at one worker on the `interp` rows' geometric mean ≤ 3 %, on the
  reference suite ≤ 5 %, at 15 workers no row slower than `--gc=stw` beyond the spread.

### S. The contract for compiled code (item 14; short and binding; stream J inherits it)

1. **Compiled code is for one collector at a time**, chosen at start-up (H.4): a JIT compiles the
   store test (J.3) or nothing, and a run never mixes them.
2. **Stores.** Every reference store into a heap slot takes the store test unless the holder is
   known at that site to be level one (the object a level-one route just allocated, no GC point
   between); an analysis may remove further tests only under §4.10's verified construction, never an
   annotation. A store to a shared location compiles to the slow path and may allocate nothing: its
   value's escape walk is the same non-allocating walk (D.2).
3. **Allocation.** Compiled allocation bumps the worker's current limit (the current hole); a miss
   calls the runtime, a GC point. The route follows D.1: a process with a selected lease
   (`alloc_stack` non-empty), an attempt's process, and a `Tag::RUNTIME` request other than
   `Context` allocate through the runtime slow path to a global or labelled chunk, the compiled fast
   path taking only the level-one route. An object is fully initialised before its reference can
   reach a holder (O.1's fence, global objects only).
4. **Polls** are where the interpreter's are: sends and backward branches, the attention word (one
   relaxed load). The handshake bits are answered there; `mask_depth` does not touch them.
5. **Frames and roots.** Every safepoint maps back to an interpreter frame (engine plan section 3).
   A level-one trace and a level-two root scan read the interpreter's frame form through that
   mapping. **An allocation miss is a GC point at which a compaction (D.6) may relocate the
   context's plain level-one objects**, so compiled code holds a plain reference across one only in
   a frame slot that the safepoint's mapping can rewrite.
6. **References embedded in code** name global objects only (literals, classes, selectors: global by
   D.1 and the install rule). Level two reaches them through the code objects' own slots as today's
   code objects hold them; a compiled-code root table, if a JIT keeps oops outside code objects, is
   a Rust-memory root (`RootOop`, E.2 step 4). The forced collection rewrites code as it rewrites
   literal arrays today. Shared code is published under H7 (ADR-015).
7. **The poll answer** for a compiled frame includes flipping its store test's shading state (via
   the per-worker handshake), which the compiled store test reads as data, never as patched code.
8. **Weak reads and primitive freezes.** A compiled read of a weak or ephemeron slot goes through
   the weak read (N.1); a compiled send of a primitive whose registry row is `Freeze` freezes the
   domain first (D.2).

### T. M10's obligations (item 15): what this design must not preclude

| M10 feature | What it needs of the collector | Status under this design |
|---|---|---|
| Public `become:` (§28.5: optional, to be specified) | all references to an object rewritten, or a stop | implementable as a forced-collection pass |
| Persisted non-quiescent images | the state of running work saved | under a world stop as today (the forced collection resets the side tables, I.6); the kind table, line maps and bitmaps are not persisted |
| Debugger edit and restart | interpreter-shaped frames | frames stay Rust records of `Process`; a frame's references stay valid across collection, a compaction rewriting a held context's frames at its GC point (D.6) |

Nothing here is built. M10's own design records its use of the forced stop.

### U. The measurement and the keep rules (item 16)

**U.1 The method** is ADR-028 L.3's on the release machine (D39 binds there), the not-engaged rows
at five placements (R). New rows: `gc_costs --only level1` (level-one pause with and without
compaction, lines recycled per domain, the census's yield), `level2` (handshake wait, cycle length,
marker CPU, occupancy), `fragmentation` (waste by line size, hole sizes, forced rate on long runs)
and P8.2's `realistic`. `RESULTS.md` sections "ManyTalk 0.4: the concurrent collector" (no baseline
name, ADR-022 G.1's rule).

**U.2 The keep rule, per stage** (fixed now, in ADR-026 A.1's form; each threshold is at both
layouts).

| Stage | Kept when | Guards (not engaged, `--gc=stw`) |
|---|---|---|
| R1 (level one) | W3's callbacks at 15 workers pause share ≤ 0.4 × `stw`'s; W2 and W4 at 15 workers no slower than `stw` beyond the spread; level-one pause ≤ 1 ms at the 99.9th percentile (open question 5), compaction's included, its jitter on W2 and W3 read (D.6); the engaged costs within the administrator's limit (open question 7) | `Plain`'s listing shows no added instructions; the guard rows at five placements within open question 8's tolerance |
| R2 (level two) | no forced collection in steady state on W2, W3, W5, W8; W7 within open question 6; each worker's handshake wait ≤ 200 µs at the 99th percentile; the marker's CPU ≤ 1 core-equivalent while running; T re-read (B.4) | as R1 |
| R3 (transactions, Level 0) | `tx_costs --only plain,rollback` and `level0_costs`' rows under the concurrent collector within 1.10 × of `stw`'s (a judgement: attempts add their own costs and the collector should not add a tenth); the stage-7 and stage-8 gates' forms pass (X.2) | as R1 |
| R4 (default and release) | the engagement rule's T measured on the machines of B.4; D39's three checks hold under `--gc=stw`; if the default becomes `auto` the administrator reads them also under `auto` | as R1 |

The pause target itself is the administrator's (open question 5); the numbers above are the record's
default.

**U.3 On kept** the slice merges, its section in `RESULTS.md` and its numbers recorded. **On not
kept** the branch stays (`ws-r…`), `RESULTS.md` records "not kept" with the numbers (ADR-022's L1.3
and WS-L2.2's precedent), main is unchanged, and the round goes on, or takes an off-ramp (W.3).

### V. The hand-over inventory (item 17; every item; none dropped)

| # | Hand-over | Source (verified) | Decision |
|---|---|---|---|
| 1 | "a parallel copying collector after M7 only if measured worthwhile" | D31; ADR-011 note; ADR-021 item 13 (K row 13, E.4 g) | **WS-P8.5** measures it on realistic heaps (B.3 outcome 1); built only there, or if U's numbers ask |
| 2 | Collections serialising allocation-heavy work; the compiler's 3.8× on 15 workers | ADR-021's notes of the whole-corpus fixpoint ("the stop-the-world collections B6.1 named") | **WS-P8.2's** W4 row and P8.4's: what level one does to it, read at R1's keep rule |
| 3 | The engine plan's section 3 lists, whole | `docs/maintain/archive/engine-plan.md` section 3 | taken item by item: reference executor (P, H.3), modes and transactions (J.4, M), memory model (O.1), flag-off rows (R), platforms (I.5, Y); the collector's: one tracing domain (N.5), retained references (A.5, I2), runtime structures (L.5), weak references (N.1), identity (N.5), M10's (T) |
| 4 | Windows' heap path and D60's revisit | ADR-027 B.1 (ii); D60 | **unchanged**: the heap keeps its semispaces and carved prefix (I.5); D60's revisit stays with the JIT |
| 5 | The census and weak-table passes inside the collection's round | ADR-023 B.2, D; ADR-022 J row 5 | **ordinary in the cycles of both levels** (N), and the forced collection as today |
| 6 | Flag-off rows read again by the next baseline | ADR-029 K rows 9 and 13 | **WS-P8.9**, the 0.4 §34.4 baseline, re-reads them at R4 with the `stw` build |
| 7 | Not this round's | D82, D75; ADR-028 M rows 1d, 2, 3b, 4a–c, M10 | **stay deferred**, confirmed: stream J, Level 0 inside transactions, Windows' processor groups, the LTO rows, M10's build; R3 covers only that Level 0 and transactions keep working under the collector |

### W. Streams, rounds, slices and the off-ramps (item 18)

**W.1 Streams and files.** Stream **R** takes the heap over from stream A for the round
(`docs/maintain/development.md`'s table): `crates/mt-heap` (new modules for the kind table and line maps,
holes, level-one trace, level two, `gc.rs` and `space.rs` changed only for the forced collection's
hooks), the engaged twins (`crates/mt-interp/src/transactions.rs`, `barrier.rs`'s hook, `blocks.rs`'
`write_temp`), the registry's `escape` column, `Heap::write_ref`, the freeze and escape actions at
their paths. **Stream P**: benches and spikes (B.2, U), `RESULTS.md`. **Stream D**:
`tools/gc_diff.py`, the verifier's and race mode's test legs, `collector_model.rs`, gate forms (X).
**Stream H**: documents (Z). Integration points: the boundary engine's call sites (`mt-authority`),
`mt-process`' records (the domain's chunk list, the stamp), `mt-interp`'s `Mode`.

**W.2 Rounds and slices.**

| Round | Slices (size) | Exit |
|---|---|---|
| **E, the evidence** | WS-P8.1 census (M), P8.2 realistic heaps (S–M), P8.3 barrier spike and P8.3b fault-cost spike (S), P8.5 parallel copy prototype (S–M, branch), in parallel; then, **gated on P8.1's rows**, P8.4 the level-one prototype (L, branch) | B.3's table read by the integrator and put to the administrator (with open questions 1 to 9) |
| **R1, level one** (after the administrator's go) | WS-R1.0 vocabulary (the flag, `RuntimeDiagnostics collector`, the statement's fact, usage errors; S); R1.1 the kind table, line maps, holes and the hole allocator, the chunk pool (M–L); R1.2 the level-one trace, recycling, the live bound and compaction (M–L); R1.3 the escape catalog: the registry column and its audit, freeze, the escape walk, `write_ref` (L); R1.4 the engaged twins of `Plain` and `InAttempt`, the store test (M); R1.5 weak references and ephemerons in level one, the weak read (M); WS-D10.1 verifier, race mode, `collector_model` (M); WS-D10.2 `gc_diff.py`, gate forms (S); WS-R1.R the review; WS-P8.6 the keep rows, C.3's reading | U's R1 rule; C.3 |
| **R2, level two** | WS-R2.0 the `RootOop` conversion (M); R2.1 the cycle, handshakes, stamps, marking (L); R2.2 recycling in the global space (M); R2.3 the shading in every store path; settlement: weak, ephemeron, census, idle actors, `L1X` lines (L); WS-D10.3 model and verifier for the cycle (S); WS-R2.R the review; WS-P8.7 keep rows, the second low-core T | U's R2 rule |
| **R3, transactions and Level 0** | WS-R3.1 attempts under the collector, `InAttempt` engaged in full, level one around attempts (M); R3.2 Level 0's three modes engaged, the `--level0` refusal lifted (L); WS-D10.4 the Level 0 forms (S); WS-R3.R the review; WS-P8.8 | U's R3 rule |
| **R4, the default and the release** | WS-P8.9 the 0.4 baseline (S–M); WS-H6 documents (M); the administrator's answer to open question 4; both release gates (X) | R's and D39's rows; acceptance |

The critical path: P8.1 → P8.4 → the administrator's go → R1.0 → R1.1 → R1.2 → R1.3 → R1.4 → WS-R1.R
→ P8.6 → (C.3) → R2.0 → R2.1 → R2.3 → WS-R2.R → P8.7 → R3.1 → R3.2 → WS-R3.R → P8.8 → P8.9 → release
gates. Sizes as ADR-029's: R0's evidence M to L; R1 L; R2 L; R3 L; R4 M — about the size of M9.

**W.3 The off-ramps** (each a place the round stops, what remains, and what it means).

| Off-ramp | Where | What remains |
|---|---|---|
| 0: stop | after round E, outcome 0 | the census and prototypes on their branches; nothing built, `RESULTS.md` records the numbers; existing collector stays |
| 1: parallel copying only | after round E, outcome 1 | WS-R1P, a parallel `scan_all` (size M), no barrier, no flag; §29.1's serial fraction reduced; the concurrent collector parked |
| 2: level one and the forced collection | after R1 (C.3, B.3's 1a) | `--gc=concurrent` means level one only; level two not built; idle actors and weak settlement then at forced collections, stated plainly |
| 3: not under Level 0 | after R2, if R3 misses its rule | `--gc=concurrent` with transactions, `--level0` still refused (and `auto` with `--level0` chooses `stw`, H.3); Level 0 stays under `--gc=stw` |
| 4: never default | after R4, the administrator's decision | `--gc=concurrent` opt-in, `auto` not the default |

### X. Versions, the release, and the test load (item 19; the administrator's third input)

**X.1 Versions.** The round's first release is **0.4.0** (open question 9): one minor version over
0.3, because a whole collector is added and the default is the administrator's; image format 1,
bytecode 2, runtime layout 10 (11 if form H, K.2). Off-ramps 0: no release; 1: a release of the
parallel copy, the administrator's call. D45 unchanged (the current series alone). D82: the idle
costs do not bind the next release, and stay parked for after both streams.

**X.2 The test load: which forms run, while stream R builds, and at the release (the administrator's
10:09; R12).** The existing collector is exercised by the reference executor (the oracle) whatever
the forms; what is dropped during the build is **the parallel executor under the existing collector,
with the flag off**.

| Form | While stream R builds (R1 to R3) | At the release gate, once, at the end |
|---|---|---|
| Reference executor (the oracle), every stage's suite and seeds, all three flag-forms (`--level0` off, `=restricted`, `=broad`) | runs as today (existing collector) | runs as today |
| Parallel under the **existing** collector, flag off | **dropped** (the administrator's input) | **runs once**: today's stage-6 gate at 1 000 seeds, since it ships for machines below the threshold; **its flag-off rows re-read** |
| Parallel under the **existing** collector, `restricted` and `broad` | **kept under `stw` until R3**, because R1 and R2 change `Mode` and `--level0` is refused under the concurrent collector (R12): at the lowest cost that gates: `Conformance-LevelZero` under both forms in `scripts/check.sh` (seconds, already there) at every slice, and the stage-7 and stage-8 parallel soaks at **50 seeds** at each round's end (ADR-028 O.5's size for a Windows check), about 15 minutes in all per round end, an estimate for the rehearsal to measure | runs once at 1 000 seeds as today's gates |
| Parallel under the **concurrent** collector | flag off: from R1 on (100 seeds per slice, 1 000 at each round's end); `restricted` and `broad`: from R3 on | the stage gates' parallel steps at 1 000 seeds under each flag-form |
| GC stress, the verifier, the race mode (O.3, O.4), `gc_diff.py` | every slice, at the soak's selection | at 1 000 seeds with the soak |

*What it costs, once, at the end.* Today's release gate takes **4 h 48 min** on the release machine
and **5 h 47 min** on the administrator's Windows machine (ADR-028's "Verification at the release");
the concurrent forms add the three parallel soaks: an estimate of about 2 hours on the release
machine and 2 h 30 min on the Windows machine, to be measured by WS-D10.2's rehearsal. While stream
R builds, the parallel flag-off stage-6 legs are saved (the soaks are the largest part of each stage
gate; the stage-6 gate took 5 272 s on the release machine; the rehearsal measures the saving), and
the kept 50-seed Level 0 legs add the 15 minutes above. A gate run in round R1 reads flag-off
parallel results under the concurrent collector, and the differential tool compares them with the
reference run. The integrator tells the administrator the cost of the kept legs.

**X.3 Both platforms' release gates** run from a `git clone` on the administrator's Windows machine
(D52); the checks of D39 bind the release machine alone. The Windows check at the end of R2 and of
R3 mirrors ADR-028's O.5.

### Y. The machines (item 20; the administrator told a day ahead of each use)

| When | Machine | Why | How long |
|---|---|---|---|
| WS-P8.3 (round E) | the administrator's Windows machine | the barrier spike on x86-64 (a binary run, no build) | about 30 min |
| P8.4 (round E) and B.4 | the administrator's Linux machine under `taskset`, the administrator's Windows machine under `start /affinity` | the low-core crossover at 1, 2, 3, 4, 6, 8 cores | about 2 h each |
| R2's end (WS-P8.7, B.4's second reading) | the administrator's Linux and Windows machines under affinity | T re-read with level two running | about 2 h each |
| R2's end, R3's end | the administrator's Windows machine | the Windows check (the gates' forms at 50 seeds, ADR-028 O.5's size) | about 1 h 30 min each |
| R4 | the administrator's Windows machine | the release gate from a `git clone` | an estimated 8 h 20 min (5 h 47 min + 2 h 30 min) |

The release machine carries the rest of round E and every U measure; nothing else needs the
administrator's machines, the concurrent paths being portable Rust. The integrator tells the
administrator a day ahead of each use.

### Z. The documents (item 21; the administrator's standing rule; who writes what and when)

| Document | Change | By | When |
|---|---|---|---|
| `README.md` | status row "the concurrent collector", then C.4's sentence at the release | integrator (the README's rule) | each round; R4 |
| `CHANGELOG.md` | each slice's entry | the merging integrator | each merge |
| `CONTRIBUTING.md` | the GC modes (`--gc`, `MANYTALK_GC_VERIFY`, `MANYTALK_GC_RACE`) under debugging | WS-H6 | R4 |
| `SECURITY.md` | the known limits (weak references later; idle actors until a forced collection, N) | WS-H6 | R4 |
| `docs/understand/architecture.md` | §4's pointer now; a section "The concurrent collector" with R1 and R2; §5 and §7's notes with R3 | WS-H6 with each round | each round |
| `docs/learn/getting-started.md`, `docs/use/glossary.md` | `--gc`, level one, level two, forced collection, the kind table | WS-H6 | R1.0 onward, R4 |
| `docs/maintain/conformance.md` | the statement's collector fact (Q.3), the gate forms' paragraph (X.2) | WS-D10 | R1.0, R4 |
| `docs/maintain/development.md` | flags, the work-stream table's R row, the gates' forms | WS-H6 / WS-R | R1.0 onward |
| `docs/use/web-tools.md` | the collections view: level-one and level-two counters beside the forced collections | WS-H6 | R2 |
| `docs/maintain/roadmap.md`, `docs/maintain/archive/engine-plan.md` | the pointers below now; section 6's R rows replaced by W's at the merge | integrator | merge of this record |
| The ADR index | this record's row, Proposed | this slice | now |
| `corpus/README.md`, `corpus/PRIMITIVES.md` | `collector` (corpus choice) | WS-R1.0 | R1.0 |
| `docs/understand/history.md` | the administrator's: unchanged | — | — |

## Consequences

- If round E's rule says go, ManyTalk gains a collector that does not stop the world except when
  memory runs out and moves objects only in that stop and, for a context's own plain objects, in a
  level-one compaction while it is on hold (D.6); its knowledge lives in its own tables. The costs
  are a store test where it is engaged, a background marker, fragmentation that a forced collection
  compacts, and weak reads that consult the collector's data. The existing collector stays exactly
  as it is, for one- and few-core machines and as the oracle.
- The authority model does most of the coupling's work: a domain's level-one objects can only be
  written by that domain, so tracing a stopped domain needs no test for them, and every other way a
  reference can leave a domain is a Rust path that the default-freeze rule makes conservative.
- What is left of the coupling is stated (J.1): a one-byte store test, cycle-only shading,
  per-worker handshakes, `RootOop` shading, the weak read. It is not zero and is put to the
  administrator (open question 7).
- A second collector means two sets of rows, gate forms and diagnostics; the administrator's third
  input limits the first during the build, and R12's Level 0 legs are what remain of the parallel
  existing-collector forms during it.
- Parallel copying, the engine plan's first step, is demoted to a comparison and an off-ramp.
  Recycling in place means fragmentation becomes the design's real open variable; F.4 and U answer
  it with a forced-collection rate.

## Amendments to earlier ADRs (for the integrator, each applied when its condition holds)

- **ADR-015**: §1's new rows, §2's H11, the publication note (O.1), when R1.0 merges (§5.2 amended
  for level-one compaction's forwarding, K.1, and for form H should it be chosen, K.2).
- **ADR-001**: bit 6 of H0 (layout 11) **only if** the spike picks form H (K.2).
- **ADR-005**: no change (I.6).
- **ADR-006**: hook 10's note ("every collection relocates every reference" holds for the forced
  collection; levels one and two relocate nothing); hook 11's chunk labels unchanged.
- **ADR-011**: the D31 note points here; A.2's "nothing moves outside a round" gains one exception,
  level-one compaction of a context's own plain objects at its GC point (D.6).
- **ADR-018**: A9.1's `escaped` mark is an escape point of D.2.
- **ADR-019, -020, -022, -028**: M.1 to M.3's rules (attempts, labels and rollback; §29's
  reclamation under a non-moving heap).
- **ADR-023**: under the concurrent collector the weak treatment is applied by the cycles of both
  levels: the reads answer from the marks, and the `nil` is written after they do (N.1).
- **ADR-024/-026/-027**: no change (I.5).
- **`docs/maintain/archive/engine-plan.md`** section 6's R rows and "Questions R0 puts to the owner" replaced by W
  and the open questions below.

## Open questions (defaults apply until decided)

**The administrator's** (each with a recommendation; these are read with round E's result):

1. **Level one's unit.** *Recommended*: the allocation domain (a process, an actor) as "the
   execution context", executed in the worker that runs it (D.1). Does "in the context of a worker"
   mean this?
2. **Twins.** Do you mean a collector **thread** beside each worker? *Recommended*: level one on the
   worker first, measured; a twin thread (D.5 (a)) as a second stage only if its pause or the
   administrator's decoupling goal asks, and a helper for parked domains (D.5 (b)) when the census
   shows the need.
3. **Level two's partiality and the handshakes.** *Recommended*: temporal partiality: a snapshot by
   per-worker handshakes, line-level recycling; no global stop but the forced collection (E.1, G).
   Is a per-worker handshake acceptable?
4. **The engagement rule and the default above the threshold.** *Recommended*: `auto` engages at
   `P ≥ T` and `W ≥ 2` (H.2), T measured (B.4), 4 until then; `--gc` overrides; the default after R4
   is `auto` if U's rules hold and D39's checks hold under it, otherwise `stw`.
5. **The pause target.** *Recommended*: a domain's level one ≤ 1 ms at the 99.9th percentile; a
   worker's handshake wait ≤ 200 µs at the 99th; no stop of the world but a forced collection (U).
6. **How often a forced collection may happen.** *Recommended*: never in steady state on W2, W3, W5,
   W8; on W7 at most one per minute of a long run and under 1 % of its time (F.4).
7. **What coupling is acceptable, and what it may cost** (J.1's full list, S9; R). *Recommended*:
   J.1's list as it stands, the fault-time OS form judged on P8.3b's numbers, level one not
   decoupled until a twin exists; its cost at most 3 % on `interp` and 5 % on the reference suite
   where engaged.
8. **The tolerance not engaged** (R, J.4). *Recommended*: a shift of at most 1 % of the
   median-of-five on `interp`'s geometric mean and the reference suite, measured by ADR-029 G.2's
   five placements, with the listing showing no added instructions; above it, explained.
9. **Versions.** *Recommended*: 0.4.0 at R4 (X.1).
10. **Level two alone** (the administrator's question, read with the census): a strictly cycle-only
    coupling, no store test outside a cycle, against level one's yield. *Recommended*: decide with
    P8.1's numbers; if level one's yield is at the census's thresholds, two levels; otherwise level
    two alone.

**Defaults this record takes without asking** (they can change at the slice that reads the numbers):
the level-one budget of 256 KiB; the line size of 128 bytes; a level-two cycle's occupancy trigger
of 50 %; one marker thread (E.5); level one off during attempts (M.1); `--gc=stw` until R4 (H.1);
form K over H (J.3, the number deciding).

*The questions are put with round E's numbers, so that the administrator decides on real figures,
not on this record's expectations.*

## Review and revision (2026-11-10)

An independent review of the first version (commit 9d256449) found five blocking and nine major
findings, all accepted (the review's findings, kept outside the repository); the administrator's
governing idea of 11:01 then replaced the copying level one by a non-moving one. Disposition: R1 and
R2 by D.1's default-global routing, D.2's default `Freeze` and `Context` classified; R3 dissolved
(nothing is copied, no new GC points); R4 (a) to (d) in E.2 with `collector_model`'s seeded defects;
R5 withdrawn (J.4, R, open question 8); R6 J.2's table; R7, R8, R9 mostly dissolved (nothing moves:
L.1, D.4, M.2, I.2); R10 N; R11 B.3; R12 X.2; R13 E.5 and E.2; R14 S; R15 D.5 and open question 2;
R16 J.3; R17 E.2's trigger, N.5, H.3.

## Second review and revision (2026-11-10)

A second review of the revised record (commit 71278ef2) found five blocking and ten further
findings, all accepted (the second review's findings, kept outside the repository); the
administrator's 11:19 and 11:28 inputs arrived with them. S1: a pending slot state `R†` with readers
helping, no wait on either side, after re-checks found a wait a deadlock and an undo of `nil` a
violation of ADR-023 A.4 (E.2 step 7, N.1). S2: the marker writes `nil` into dead weak slots before
recycling, and dead means global or escaped, unmarked and outside recorded black holes (E.2 step 7);
no `cleared` bits (K.1). S3: level-one ephemeron fixpoint; the escape walk follows weak slots (D.4,
D.2). S4: `L1X` filtered only, holes retired at the fourth handshake, an escape marks until
recycling ends. S5: `discarded` labels reset, the marker's count keeps a chunk (E.2 step 8, F.2,
M.2). S6: the live bound. S7: `write_ref`/`RootOop::set` test the value's kind; `atomicRun` freezes
(M.1). S8: `RootOop` is the type of a shared structure's `trace`, so an unconverted `Oop` no longer
compiles; R2.1's audit stated as a rule (no walk writes). S9: J.1's full list. S10, S11, S12
(P8.3b), S13, S14, S15 as noted in their sections. The administrator's 11:28 compaction: D.6.

## The administrator's decisions (D84, 2026-11-10)

The administrator, answering this record's first questions: "Let us park ADR-030 and have an
alternative approach ADR-030A to compare afterwards. Please try something around: tri-color marking,
Incremental-update marking, Snapshot-at-the-beginning marking (freeze the object graph, then inspect
it), roots protocol, coordinator for allocation and reclamation (e.g. treat newly allocated objects
(nursery) as live for the current cycle) and GC barriers for certain objects. Coordinate sweeping
with the allocator so they cannot disagree about whether storage is available. Before declaring
marking complete, ensure that roots, marking queues, and pending barrier records have all been
accounted for."

**This record is parked**: neither accepted nor rejected, and round E does not start. ADR-030A is
written beside it and the two are then compared. Of its open questions two are answered, should it
be taken up: level one's unit is the process or actor (question 1, "Process or actor"), and twins
come
after level one on the worker (question 2, "Worker first, twin later"). Question 3, the per-worker
handshakes, was not answered; the others wait.

## Note (ADR-033, slice WS-Z0, 2026-11-18): the store site

S item 2 (the store test) is superseded for stores by ADR-033 B (the administrator's decision D101):
every store of an oop slot passes one site, `SharedHeap::store_site`, called by the three physical
stores (B.1), shipped as a no-op (B.8, slice WS-Z0) and checked by the test build `barrier-verify`
in `scripts/check.sh`; compiled code emits it through one helper with the elisions B.9 allows. Its
item 6 (references embedded in code are roots) is taken by ADR-033 B.9, as roots of every minor
collection. The record stays parked (D84, D93).

## Note (ADR-037, slice WS-Y2, 2026-12-16): J.4 (a) built for M3

J.4's way (a) is built for ADR-037's process-local young space (the administrator's decision
D195 (3)), its level one revisited: `Mode` carries a store form (`Mode::Store`, the constant
`Mode::LOW_LATENCY` derived from it), and `Plain` alone has an engaged twin (`PlainLowLatency`) —
`InAttempt` needs none, since an attempt's entry freezes its domain and its allocations are
global (M.1's reading, ADR-037 H), and Level 0's modes are refused with the switch (R3's
position). The hot primitives take (a) as well, as a second table of the registry for the
engaged twin rather than a column (ADR-037 F.3, as built); the runtime paths and the other
primitives test the heap's switch as J.4 recommends. The listing of the off twin's `step`, `exec`
and `send_at` against main's is ADR-037 F.3's; the five placements' reading comes at the end of
the build. The record stays parked (D84, D93).

## Note (ADR-037, slice WS-Y3, 2026-12-16): D's level one and L.3's poisoning, as built for M3

ADR-037 builds D's level one as a fourth space of process-local chunks (D.1's sites and WS-Y1's
safe rows allocate there under B.1's conditions; D.2's freeze column read around each row), and
L.3's poisoning as `MANYTALK_LOCAL_POISON`: the words a local collection recycles are written with
a poison word instead of a filler header, with the I1 checker and the hole check at every local
collection and every domain's end (`MANYTALK_LOCAL_VERIFY`) and the local GC stress
(`MANYTALK_LOCAL_STRESS`). The record stays parked (D84, D93).

## Note (ADR-037, slice WS-Y3b, 2026-12-16): D.2's column gains a class

D.2's freeze column, as ADR-037 B.2 reads it, has a fourth class since slice WS-Y3b, `handover`:
a primitive that hands other processes its closures — a creation the creator's dynamic bindings
too — escapes them first and allocates global while it runs, without freezing the domain (D.2's
default stays the freeze). D.2's native frames are read per kind: those that move their own
process's frames run as the bytecodes do.
