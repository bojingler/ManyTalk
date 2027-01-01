# 8. Level 0

**Modules:** `crates/mt-interp/src/level0*.rs` · `crates/mt-process/src/level0.rs` ·
`crates/mt-interp/src/primitives/speculative.rs` · `tools/level0_diff.py` · `tools/level0_bound.py`

Level 0 is implicit ordered speculation (spec Part VI), under which an execution's committed
projection must stay a permitted reference trace (§21.4). ManyTalk has two forms behind a session
flag, off by default: restricted Level 0 (`--level0`), where a pure or immutable-read send runs
ahead on a helper worker while its caller goes on with a deferred reference, and broader Level 0
(`--level0=broad`), where the continuation runs on past stores as a chain of segments. **The flag
off is the product**: every execution without it is a reference execution.
[ADR-022](../../maintain/adr/ADR-022-m8-restricted-level0-runtime-interfaces.md) governs the restricted form and
[ADR-028](../../maintain/adr/ADR-028-m9-broader-level0.md) the broader one; both spend ADR-006's hooks. The
terms are the [glossary](../../use/glossary.md)'s.

## Scope and vocabulary

- **Restricted Level 0** is stage 7, "pure or otherwise readily validated computations and
  deferred references" (§34), built as a **flagged experiment** (decision D3; M8). The flag adds it
  beside the reference execution, off by default, on a measured §34.4 win (G.5; WS-P2.2's go/no-go
  table, [below](#the-oracle-and-the-flags-rule)). ADR-022's questions were decided by D40,
  and it was accepted as built at M8's close (D53).
- **Broader Level 0** is stage 8 — segments, conditional views, the irrevocable prefix, fallback
  beyond suppression — behind `--level0=broad` (M9; [below](#broader-level-0-the-chain)).
- **Words of its own.** Level 0 never uses the closed children's *candidate*, *window* or
  *promotion* ([part 4](processes-and-scheduler.md#ahead-of-their-turn-candidates); ADR-022 A.5),
  and its *segment* is §23.1's, never a layer's log range (ADR-028 A.6).
- **Where it was built.** Slice M8.0 built the vocabulary, nothing of which speculates, and slice
  WS-L1.1 the mechanism (ADR-022 "Implementation notes of slice L1.1"). Each subsection below
  names the ADR-022 sections and slices of its part.

## Restricted Level 0

### The flag and the modes

See: ADR-022 A.1–A.2, C.4; M8.0.

- **Commands.** `--level0` (`--level0=restricted`) is accepted by `run`, `test`, `serve` (every
  connection's doit) and `verify --fixpoint`, and refused by `build`, whose boot phase never
  speculates. `--level0=broad` is its second form (M9.0; ADR-028 A.2); any other value is a usage
  error.
- **Modes.** `Interpreter::run_for` picks the mode once per quantum
  ([part 3](ownership-and-authority.md#attempt-modes)):

| Process | Mode |
|---|---|
| a speculative attempt's shell | `Speculative`, its access guarded |
| a process inside a transaction | `InAttempt` |
| a process with an open chain, under `--level0=broad` | `Level0Chain` |
| any other process of a flagged session | `Level0`, the continuation's mode |
| the rest | `Plain`: the release's code but for the barrier's `GUARDED` test, a constant false |

- **The deterministic form.** Under the reference executor the flag gives the deterministic form:
  each attempt is one more entry the seed interleaves. It is a test form, never the oracle, which
  stays `--reference` without the flag (§34.2; D40, question 2; `docs/maintain/conformance.md`, "Reference
  mode"; WS-L1.1). In the scripted holds a hold on a helper's checkpoint parks the attempt's entry
  (WS-L1.2).

### The candidate send

Soundness rests on guards, never on an analysis (ADR-022 B, C.1; WS-L1.1).

- **The candidacy summary** (`mt_bytecode::summary::candidacy`, M8.0) is stored nowhere, so no
  compiler, bytecode or image changes. It only says whether a send is worth trying: no managed
  store, no `thisContext`, an admissible primitive of the method's own, and whether its code reads
  the receiver (its slots, a send to `self`, `self` passed on or answered by a block; the method's
  own `^ self` excepted, WS-L1.6). A loop and its send count are cost hints. Code that goes to a
  variable by name, after a changed class layout
  ([part 7](syntax-sources-image.md#code-under-a-changed-class-layout)), is no candidate.
- **Its cost.** The summary is computed once per worker and method, its decision packed into a
  byte beside the method-cache entry, so that a method that may never speculate costs one bit test.
  The byte is in a slot of the cache's sets of two ways (since 0.7.0), as many as the cache has
  (WS-M2, [part 1](layers.md)), and follows the entry the slot holds (ADR-022 B.1 as amended). An
  issue remembers its set; after a clear or a resize its lesson finds the method's own entry there
  or none (ADR-039 D).

In the `Level0` mode a `Send` or `SuperSend` to a compiled method is a candidate send when:

1. the method's summary says it may speculate;
2. its operands are resolved and admissible: immediates, values, read-only objects, classes, an
   object of the process's own home under a method that never reads its receiver, blocks capturing
   only immutable bindings;
3. the process is outside a transaction and unmasked;
4. the predictor agrees;
5. a slot of the process's attempt table is free.

Otherwise the send runs inline, as without the flag. A send that finds its table full runs inline
at once, before the operands' checks, the authority's verdict and the scheduler's slot lookup
(WS-L1.4).

`manytalk inspect` counts the speculable methods (B.4; WS-B8.1): `speculable methods: N of M (by their
bytecode)`, the summary over every method of the image read back from the heap.

### The speculative attempt

The types date from M8.0, the mechanism from WS-L1.1 (ADR-022 C.2–C.4). To issue an attempt, the
continuation:

1. takes a slot of its process's attempt table (`Level0Table`: eight slots, a slot's state and
   generation one word);
2. snapshots the issuing frame;
3. moves the receiver and arguments into the slot's **shell**, a `Process` without logical
   identity (`ProcessKind::Shell`);
4. offers a token to its own worker's deque in its band and pool (`Scheduler::offer_level0`);
5. pushes the deferred reference and goes on.

**The helper.** The worker that pops or steals the token claims the slot by one compare-and-swap
of its word; a stale token fails whatever the slot did meanwhile. The helper runs the shell in the
`Speculative` mode under a Level 0 label (chunks of 2⁸ words), preemptible. Every movement of the
shell between threads is one release-acquire pair, hand-over H10 (ADR-015 §2), which
`level0_model.rs` model-checks. A helper that drops its attempt after it has published it holds
the shell's lock until it has cleared the slot, and the owner's `free` waits for that lock, so
nothing of a past attempt reaches the slot's next one.

**The guards** (B.2) let an attempt read completed values, read-only identity objects, sealed
bindings and its own allocations, write only the latter, and call a primitive only through its
speculative instantiation (`PrimitiveEntry.fun_speculative`; `basicNew`'s and `basicNew:`'s guard
their receiver and run the row's `::<Plain>`, the allocation with no test of `--low-latency`, which
Level 0 excludes, since WS-Y4). Any other access, `objectId`,
`thisContext`, a signal, a non-local return out of it or a moved code epoch drops it before any
effect. A changed class layout drops it, and a chain, before its next instruction
([part 6](transactions.md#conflicts-and-retry)). Nothing inside an attempt runs a handler, delivers a cancellation, parks or issues an
attempt.

### The deferred reference

The encoding dates from M8.0, its use from WS-L1.1 (ADR-022 D):

- **Encoding.** `Oop::deferred(slot, generation)` is the reserved tag with a slot of the issuing
  process's table and its generation, never an address
  ([part 2](object-header.md#immediates)).
- **Where it lives.** Only on the issuing frame's operand stack and temporaries. The heap's
  assertions, the image loader and value completion refuse it, and the collector passes it
  through. It never outlives the frame, whose return resolves it.
- **Observation.** Every operation that needs the value **observes** it: a send's receiver or
  argument, a store, a block's capture, a return or unwind, `thisContext`, reflection, a
  conditional jump.
- **Resolution.** Observation **resolves** the process's live slots in issue order, forwarding
  each result into the frame's slots that hold its reference: no identity created or exchanged,
  nothing copied or published (§25.2–25.3). Only the `Level0` mode pays for the tests (D.6).

### Acceptance and the rewind

See: ADR-022 C.5–C.8; WS-L1.1.

- **Acceptance.** A completed attempt is accepted after one validation, the code epoch's; there is
  no read set to check. Its chunks join the committed state, an identity result keeping the hash it
  got at allocation (§2.2).
- **Who holds what, ahead of an answer.** A transfer that asks everybody what he holds (§4.17.4) gets from a process with live attempts
  what it has now and what it would go back to (`Level0Table::each_rewind_point`). If it has an object that is left out, its
  attempts are rewound as after a change of code (`Level0Table::rewind_all`).
- **Helping and waiting.** An attempt that no worker runs at the moment is run by the continuation
  itself, *helping*; a running or held one is waited for with a managed `#level0` wait, a
  cancellation point.
- **The bound.** A continuation that observes nothing resolves its live attempts as a barrier does
  once it has run `LEVEL0_LIVE_STEPS` steps since the earliest issue, asked at the end of a quantum
  (`Interpreter::level0_bound`; ADR-022's amendment of H.3; §26.3). It does not wait there for an
  attempt that a worker runs.
- **A wait** is a barrier, whatever the process waits for: the attempts are resolved, and a chain is
  released or recovered, before it waits (`Interpreter::level0_before_wait`, where a run ends with a
  park). A waiting process takes no steps towards the bound, and the signal or the write that would
  end its wait may be its own. An abandoned attempt that a worker still runs does not count: a wait
  behind a barrier stays as it is, and a host call is submitted once.
- **Cancellation.** A cancellation accepted with live attempts drops them all and is delivered at
  the earliest one's send after the rewind.
- **Errors.** A fatal error of the continuation ends its process only where no attempt lives. Met
  beside a live one it rewinds as a cancellation does, and the issuing frame speculates no more: the
  send before it may signal, so that the reference execution never comes to it (§25.4), or a rewind
  point may hold the memory it lacks (`Interpreter::level0_error_met`; ADR-022's amendment of C.8).

A dropped attempt **rewinds** the issuing frame to the send (§23.2, §25.4):

1. the frames above it are dropped without cleanups;
2. the program counter, the temporaries and the operands pending under the send are restored from
   the snapshot;
3. every later attempt is dropped;
4. the send runs inline at its own position, binding its result or signalling into the
   continuation's handlers where the reference execution would.

A drop costs the prefix's work once.

### Barriers

An operation of the continuation that publishes, observes or controls resolves first, then
proceeds, in code only the `Level0` mode instantiates (ADR-022 E; WS-L1.1). The barriers are:

- spawning and actor sends, observing a future or a lifecycle;
- cancellation and process control, synchronisation, authority and grants;
- transaction entry, external effects, reflection, signals;
- non-local returns and unwinding, managed stores, a block's capture of a deferred reference;
- diagnostics, a turn's end, `objectId`.

Reads are not barriers: every drop rewinds the prefix that made them before anything incorporated
their values (§23.7.4).

### Scheduling and the predictor

A helper entry is ordinary runnable work on the idle workers, which the closed children's drivers
draw on too (ADR-022 H, C.9; WS-L1.1).

**The predictor** (§26.3) suppresses a method after its first drop, after its first send refused
for an operand (WS-L1.5), or after four observations without overlap (WS-L1.1). An attempt's
overlap is credited for what it ran while its owner was busy: a wait shared with a later attempt is
no zero overlap (WS-L1.2). A suppressed method's send costs one test of its method cache byte.
Fallback is inline execution, never displaced. The defaults are set on the measured numbers:

| Default | Value |
|---|---|
| floor on an attempt's own run | 5 µs (WS-L1.5) |
| floor from the issue, for an attempt without a recorded start | 15 µs (WS-L1.4) |
| back-off cap after a drop or a refused operand | 2 |
| back-off cap after zero-overlap observations | 10 |

- **Lessons last until the method changes.** The record is keyed by the callee's identity rather
  than the code epoch, so a modification elsewhere keeps it (ADR-028 J.4; WS-L2.3).
- **Shared lessons.** The workers share their lessons through a lock-free, lossy table in the
  `World`, merged into a worker's record when it classifies the method: advice that a race may lose
  or delay, never an outcome.
- **Reset.** `RuntimeDiagnostics resetLevelZeroPredictor` starts the predictor afresh on every
  worker, as `manytalk test` does before each test's seed under the flag.
- **A record for every candidate** (ADR-029 K row 6's replacement rule; WS-K69). The records sit
  in two-way sets chosen by the class index and the selector. A method that may be a candidate
  always gets one: in a full set it takes the way of a record no send has used since the set's
  last eviction, else of the record that keeps least that nothing else keeps, a lasting
  suppression first, then the shorter countdown. The evicted lesson, its zero-overlap run
  included, goes to the shared table for its method's next placement. Before, such a method was
  never a candidate on that worker, so candidacy depended on the class count (at 654 classes
  seven scripted `Conformance-LevelZero` tests hung).
- **Tables of the image's size** (WS-K82; the size audit's F3 to F5). When the session opens the
  interpreter counts the image's methods and gives each worker a method record and a site record
  per four of them, and the shared table a word per method, each rounded up to a power of two
  (4 096 records and 16 384 words for today's image, 131 072 and 524 288 for 300 000 methods;
  1 024 and 4 096 at the least). The shared table's sets are two-way, a newcomer taking the way of
  the lesson worth least. The sizes are fixed for the session: code loaded at run time keeps
  them. The same image gives the same sizes, so a seed's trace stays put. The reset moves stamps —
  the predictor's on its records, the generation's 15 bits on the shared words — instead of
  emptying tables that grow with the image.

### Where it gains, and collection

- **Not inside transactions.** No attempt exists inside a transaction: `Transaction atomic:`
  resolves the live ones first (§22.5). Transaction-heavy code gains nothing, nor do loops and
  collections whose block frame returns the deferred reference at once (D.5).
- **Loops in one frame.** An accepted slot is freed at its acceptance (WS-L1.5; D.5 amended), so a
  long-lived frame that sends from its own loop keeps speculating.
- **The gain** is on several independent pure sends inside one method (G.3). Guard drops and their
  rewinds in compiler-like code make the corpus's own tests run somewhat longer under the flag.
  The readings are in ADR-022's notes of slices P2.2, L1.5 and P2.3 and in RESULTS.md's Level 0
  sections.
- **Collection** (D.7, I). The table's snapshots, results and shells are its process's roots, a
  running shell its helper's. No deferred reference reaches a heap slot or an image; image format
  1 and bytecode 2 stay (M.2; runtime layout 10 since the weak policy, ADR-023 D.2).
- **Code modification.** An attempt across a code modification is dropped, the epoch validated
  again at acceptance.

### The oracle and the flag's rule

Correctness is the differential oracle (ADR-022 F, G, K; WS-D8.1, WS-D8.2, WS-L1.2, WS-P2.1 to
WS-P2.3):

- workloads of pure sends compared as program-level digests with and without Level 0 in one
  process (`Level0WorkloadTest`);
- the suite's outcomes under the flag, both executors, against `--reference` without it
  (`tools/level0_diff.py`);
- both in a stage-7 gate beside the rows `F-34.3-191` and `F-34.3-192`.

The §34.4 baseline stays the flag-off one and must hold (G.4). The flag's numbers (`level0_costs`)
go into sibling sections of `crates/mt-conformance/benches/RESULTS.md`. The administrator's
go/no-go applies G.5's rule to them (D40); the flag is kept, off by default, when:

| Criterion | Bound |
|---|---|
| the 4-way kernel of 100 µs bodies on 15 workers | at least 2× |
| the 8-way kernel of 100 µs bodies on 15 workers | at least 3× |
| the idle cost | within 2 % |
| the thrash workload | within 1.5× |
| the flag-off rows and the three checks | holding |

WS-P2.2's table on the release machine and WS-P2.3's on the release candidate and the release tree
meet every criterion. The readings are in RESULTS.md: "ManyTalk 0.2: restricted Level 0 behind
`--level0` (pass 2 …)", "(pass 3 …)" and "ManyTalk 0.2: the §34.4 baseline, re-checked after slice
WS-K11 (8336b21f)".

## Broader Level 0: the chain

ADR-028 was accepted as built (D77). Under `--level0=broad`, beside `restricted` and off by default
(A.2), the speculative callee stays restricted Level 0's: the guards, the summary, the predictor,
deferred references on the issuing frame alone. Unlike restricted Level 0's, the continuation does
not stop at a store: while its process has live attempts it runs on as a **chain** of **segments**,
one per attempt, each from its attempt's issue to the next (B.1). The chain is
`mt_interp::level0_chain` (WS-L2.1).

### The chain's record and mode

- **The record.** The chain's logs are one attempt record of a third kind,
  `AttemptKind::Level0Chain`, held in `Process.attempt` with `txn` empty: the process is in no
  transaction (§22.1). Each segment is a layer of it, so that part 6's layers serve it unchanged
  (B.2; [part 6](transactions.md)).
- **The mode.** The chain runs in a fifth mode, `Level0Chain` (`Mode::CHAIN`), whose access is the
  transactions' `AttemptAccess` (B.5).
- **Owned stores** are made in place after the undo log has recorded the old contents. The callee
  reads no owned storage, so rollback coverage is all that private storage needs (C.1, C.5;
  §3.4.1).
- **Shared accesses.** A shared read is recorded under a coherent read version and a shared write
  buffered, as `Tx::read` and `Tx::write` do inside a transaction (C.2).
- **Barriers that remain** resolve the chain first; a store into a materialised frame's temporary
  and every block's creation are among them (I.1).

### Resolution: release and recovery

An observation or a barrier resolves the chain in issue order (D.1):

1. the whole chain is validated, which publishes nothing (§23.7.1);
2. then each segment, its callee accepted, is either released or recovered.

- **Release** is one step, `Tx::release_level0`: it locks the orecs the segment wrote, validates
  the reads it made after the chain's first buffered write, writes back and releases at ordinary
  versions without a tick. Every release uses segment-wide coordination (D.3, E; §23.7.6).
- **Recovery** replays the segment's undo entries, truncates its logs, discards its and the later
  segments' allocations, restores the issuing frame at the segment's rewind point and re-executes
  the continuation from there (D.4; §23.6). After a callee's drop the rewind point is at the send,
  which runs inline once; when only the segment failed it is after the send, the accepted result
  standing.

**Labels.** Only the innermost segment's label is open on the worker, so a release or a recovery
decides a label no worker has open. A candidate send under an open chain refuses an operand an
unreleased segment allocated, so that no helper ever holds a reference into a label a recovery
discards. A primitive the chain runs through its `fun_in_attempt` column builds the transactions'
access over the same record, whose rules follow the record's kind (WS-L2.1's notes).

### The frontier and the bounds

- **The frontier**, the first unreleased slot, ends the irrevocable prefix. A recovery never
  reaches behind it: a released write is never retracted or repeated, and an established read stays
  established (D.5, D.6; §23.7.3).
- **The bound.** A chain holding a buffered write is resolved within a bound of its owner's steps,
  and under the parallel executor as its owner gives its worker up at a pick's end (B.7; §26.1).
  Under the reference executor, whose one worker ends a pick at every quantum, the step bound acts
  alone.

### Bookkeeping and its failure

- **Reservation.** Every entry the chain records is reserved before its access: the undo log's
  before an owned store, the redo buffer's and its index's before a shared write, the read set's as
  a transaction's is. The record, the layer and the rewind point are reserved before the issue.
  Bookkeeping that cannot be secured makes the access a barrier or the send inline, never a failure
  (B.4, F.1; §23.7.7; WS-L2.4).
- **Fault injection.** In the fault-injection build the point `afterLevel0EffectPublished`,
  consulted right after every release, stands for the failure of the chain's next bookkeeping after
  a published effect. Every unreleased segment is recovered from the frontier and re-executed inline
  with candidacy suppressed until its issuing frame returns, the released write standing once. Its
  application class fails the continuation's next allocation instead, `ResourceExhausted` after the
  published prefix (F.2; `X-27.6.10-06`).

### Per-site lessons

Fallback is inline execution with per-site lessons (J; WS-L2.3; `mt_interp::level0_predictor`). A
segment recovered by interference, an epoch or an authority change teaches its issuing site — the
callee, the issuing code and the `pc`, in a site table of the worker's predictor beside the
methods' records — as a drop teaches a method. A continuation that keeps meeting another process's
writes stops opening a segment there, while the method's other sites speculate.

### Where it gains, and the vocabulary

- **The gain** is where restricted Level 0 stopped: independent pure sends separated by stores
  inside one method. A block that is not inlined ends a chain where it is created, so most
  collection code gains nothing more, nor does work inside a transaction, where nothing speculates
  (L.2, I.4).
- **Isolation.** Nothing of it runs with the flag off or under `restricted` (C.6), and image format
  1, bytecode 2 and runtime layout 10 stay (P.2).
- **The vocabulary** (M9.0): the form `Level0Form`, read by `World::level0_form()`; the record's
  kind; `Level0Issue.layer`; `Level0Table.frontier`; `Mode::CHAIN`; the checkpoints
  `#level0Validated`, `#level0Published` and `#level0Recovered`; the chain's fourteen counts in
  `RuntimeDiagnostics levelZero`. WS-L2.1 built the chain, its checkpoints arrived at and its counts
  counted; WS-L2.4 built its resources, the injection point and row 6's path.
- **The oracle** gains a trace check beside the differential one (K; WS-D9.2). The §34.4 baseline
  stays the flag-off one, and `broad` is kept, off by default, its win published but not required
  (L.5; D74, item 2; D76). The go/no-go rows — the `segment` kernels, `broad`'s idle cost against
  `restricted`'s on G.1's kernel rows, `thrash-broad` with the site's suppression — are in
  RESULTS.md's "ManyTalk 0.3: the go/no-go rows on the release candidate (9cf29e97)" (WS-P6.3).

## The Level 0 levers

None of [ADR-029](../../maintain/adr/ADR-029-level0-levers.md)'s levers is built: the ADR was accepted with the
study and "not built" (D81), and the administrator closed the study when its calibration failed.
The levers would open the corpus's loops and collections to Level 0, as deferred references in
owned heap slots with block-value candidates and a sliding window; owned reads under validation
would need a design amendment first. The study had two stages: a census (WS-P7.1), then an eager
prototype only for levers the census left open, on step counts under the reference executor, the
stop rules written before the numbers.
