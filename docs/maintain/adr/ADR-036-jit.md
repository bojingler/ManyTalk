# ADR-036: The JIT compiler: a baseline tier on the interpreter's frames, a spike, slices J1 to J5

Status: Accepted as built (2026-12-07, at release 0.8.0: the administrator's decision D173, with
D171's and D172's amendments; accepted 2026-12-02, J0's go: D167). Proposed on 2026-12-01
(the engine plan's step J0, the administrator's decision D163). Written by slice WS-J0B beside
WS-J0A, which measured where the interpreter's time goes; documents only, no code changed. Reviewed
and revised the same day, the findings and their resolution at the end; WS-J0A's numbers cited and
E.7 applied the same day (05:13 onward), which added question 8; its eight questions decided by D164
(2026-12-01 about 11:20), every one as recommended. It stayed Proposed until J0's go/no-go. The
spike of E is slice WS-J0C's, after this record and WS-J0A; J0's go/no-go follows the spike. The
spike was built and read by WS-J0C on 2026-12-02 (its notes at the end): E.6 gives go; the
administrator decided go (D167, 2026-12-02 09:25), J1a next.
Date: 2026-12-01
Spec: §3.3, §4.10, §5.2, §6, §8.2, §8.3, §16 to §20, §21 to §26, §28.3, §28.5, §29, §32, §34.4.
ADR-001, -002, -003, -004, -006, -007, -011, -015, -019, -020, -021, -022, -023, -024, -026, -028,
-029, -030, -030A, -032, -033, -034; the administrator's decisions D37, D52, D75, D79, D82, D99 to
D101, D130, D135, D136, D153, D163; [the engine plan](../archive/engine-plan.md).

## Context

**The administrator's word.** 2026-12-01 00:06: "Go on with JIT's design round" (D163). J0 is the
engine plan's step (its sections 3, 5 and 6; [the roadmap](../roadmap.md), item 4): a new record,
the invariants of section 3, ADR-033 B's store-site contract as an input, a spike on the release
machine, the administrator's questions and a go/no-go.

**Earlier words that still bind.**

- D99 (2026-11-13): "any decision on the GC will affect JIT." The collector's rounds came first:
  sliding compaction built (ADR-034), zoning's stage C built and stages I and T not (D135), the
  store site a no-op until zoning is decided (D101).
- D75 (2026-11-08): "We should consider that JIT will probably still change things and it might not
  be worth digging into something that is transient." With the engine plan's lesson from ADR-029,
  whose model was never calibrated: measure real time on a working spike, fix the thresholds before
  the numbers, keep every look bounded (section 6).
- D37 (question 15) and D52 (question 2): both release archives unsigned.
- ADR-007: the runtime crates are std only, `unsafe` lives in `mt-core`, `mt-heap` and `mt-platform`
  alone, and a dependency is the administrator's decision. The integrator's note of 2026-12-01: the
  spike's plan needs no dependency.

**What the record says** (each figure with its source).

- *The step.* About 23 ns a plain step on the release machine (the engine plan's section 6;
  ADR-022's notes: `testGroupsPartitionEveryClass`, about 35 M steps in 0.82 s under the reference
  executor), against 0.6 ns a bytecode of the barrier spike's flat loop, which has no sends, returns
  or allocation (`spikes/authority-barrier`; ADR-002, Evidence), a factor of about 38.
- *The `interp` rows* of 0.7.0's baseline (`crates/mt-conformance/benches/RESULTS.md`, "ManyTalk
  0.7: the §34.4 baseline", the stack band's rows, at L0), per iteration, derived from the medians:

  | row | one worker of the parallel executor | over `loop` | reference executor |
  |---|---:|---:|---:|
  | `loop` (`1 to: n do: [ :i \| x := i ]`) | 107 ns | — | 107 ns |
  | `send` (`x := i yourself`) | 172 ns | 66 ns | 200 ns |
  | `SmallInteger` (`x := x + i`) | 139 ns | 32 ns | 139 ns |
  | `Float` (`f := f + 1.5`, a boxed Float) | 319 ns | 212 ns | 323 ns |
  | `object` (`x := Message basicNew`) | 189 ns | 82 ns | 172 ns |
  | `Array` (`x := Array new: 16`) | 269 ns | 162 ns | 295 ns |
  | `garbage` (`x := Array new: 1000`) | 720 ns | 613 ns | 720 ns |
  | `Plain` (`tx_costs`' `Plain` loop) | 2 817 ns | — | 3 148 ns |

- *The barrier as the runtime pays it*: `tm_costs`' heap accessors 2.17 and 2.24 ns a read and a
  write against 1.34 ns for the loop alone; the authority caches miss on 0.038 % of the probes over
  the suite (the same baseline, "Ownership checks"). In a tight loop the check is "≈ +0.3 ns per
  access (+28 % of a 0.6 ns bytecode), which only a per-method hoist or a later JIT can remove"
  (ADR-002, Consequences).
- *The collector's share grows as the mutator speeds up* (the engine plan's section 5): about 12 %
  of the time in pauses on allocating callbacks at 8 workers becomes about 21 % if the mutator runs
  twice as fast and about 30 % at three times (derived; the pause stays, the mutator's time halves
  or thirds).

**The interpreter a compiler meets** (`crates/mt-interp` on main 9f42adc8).

- *Modes.* `exec::step::<M>` is instantiated once per mode — `Plain`, `InAttempt`, `Level0`,
  `Speculative` and `Level0Chain` (`transactions.rs`'s `Mode`; ADR-019 C.1, ADR-022 C.4, ADR-028
  B.5) — and `Interpreter::run_for` picks the mode once per quantum: a speculative shell runs
  `Speculative`, a process with `Process.txn` `InAttempt`, every other process of a `--level0`
  session `Level0` or the chain, the rest `Plain`; `Step::ModeSwitch` re-dispatches.
- *A step* counts `Process.steps`, reads the frame's bytecodes — since slice WS-T0 at the place
  its worker last located them (`fetch::CodePlaces`, valid until the next round of the handshake;
  ADR-005's amendment), before it through the heap at every step (`rt_bytes`) —, decodes one
  instruction (since WS-T0 inline, `Instruction::decode_inline`), copies the frame record and
  matches on the instruction; an arm answers
  `Exec`, among them `Retry` (a barrier miss refilled the authority caches and the instruction runs
  again, ADR-002), `Attention` and the parks.
- *Frames* are Rust records in `Process.frames` (`mt-process`'s `Frame`: kind, marker, code,
  bytecodes, pc, base, temporaries, receiver, closure, outer, home, context, generation, epoch), the
  temporaries and operands in `Process.stack`. `pushThisContext` and every `createBlock` materialise
  the frame as a heap `Context`, its temporaries moving into it; on real code `Context` is 43 to 60
  % of the words allocated and `BlockClosure` 17 to 23 % (ADR-033's context, WS-P8.0d's census).
- *Polls* at every `send`, `superSend`, `sendSpecial` and `jumpBackward`: the worker's attention
  word (one relaxed load; ADR-011 A.2, ADR-015 §1) and the cancellation request unless delivery is
  masked (`CancelState::accept`, §8.2, §8.3). The quantum is a step budget, the reference executor's
  preemption model ("with the same seed the same preemption points", ADR-011 A.2), and the heap
  rule's clock adds each quantum's steps (ADR-032 E.7).
- *Sends.* The special selectors' SmallInteger fast paths run inline; every other send goes through
  `send_at::<M>`: the per-worker method cache (1 024 sets of two ways keyed by the class index and
  the selector's identity hash, each entry stamped with the code-modification epoch, emptied at
  every collection; ADR-026 B.5 as amended, D153), a primitive through the registry (one that
  re-enters Smalltalk pushes a native frame and returns to the loop), else `activate_method` pushes
  a frame. `to:do:` over a literal block whose loop variable no closure captures is compiled into a
  loop of jumps (`mt-compiler`'s `compile_to_do`), as are the conditionals and `whileTrue:`; any
  other block runs by a send of `value`, `value:` and their kin, which activates it.
- *The rule a compiler keeps*: "No native frame lives across a logical suspension point" (the
  development guide's conventions). A process parks, migrates between workers (ADR-015 H1), is
  preempted at its quantum's end and unwinds, and only the frames in `Process` go with it.

**WS-J0A's division** (`crates/mt-conformance/benches/RESULTS.md`, "Where the interpreter's time
goes (J0; WS-J0A)", 2026-12-01, as corrected after its review; main 9f42adc8 under the reference
executor, at L0 with L1 beside). **Measured under the night's background load** — 4 to 9 % total CPU
from macOS's own services — in D150's form (start and settle below 10 %, a run read at 5 % or more
marked and repeated once): the integrator's decision, approved by D164 (question 8). Every figure
below carries that caveat. A step's time is the doit's own clock over the steps a measuring build
counts; a share is a category's fraction of the interpreter thread's samples (Instruments' time
profiler at 100 µs over the line-table build, which reads the release rows within 4 % on ten of
thirteen rows). The split of dispatch, and dispatch's 58.1 % as a whole, rest on that build's inline
frames, its text 320 bytes from the release build's (a rule of WS-J0A's plan relaxed before its
first timed run, as the section states); counted by function alone, `Plain`'s decode reads 28.0 %
and its fetch 12.7 %.

| workload | ns a step | dispatch (fetch, decode, step) | operand | send | method cache | return | primitives | barrier | polls | allocation |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `Plain` | 21.2 | 58.1 % (14.3, 27.9, 15.9) | 6.7 | 14.4 | 4.3 | 2.7 | 4.8 | 4.7 | 1.9 | 0.1 |
| compiler (the in-image compiler) | 22.8 | 53.3 % (13.2, 24.4, 15.7) | 7.0 | 17.9 | 4.7 | 3.1 | 7.2 | 2.5 | 1.7 | 1.3 |
| json (`Json` out and back) | 21.1 | 55.6 % (14.2, 25.0, 16.4) | 5.4 | 18.4 | 4.9 | 3.4 | 5.5 | 3.1 | 1.8 | 0.5 |
| the suite's ten heaviest tests | 30.5 | 38.6 % (10.2, 16.6, 11.7) | 3.8 | 11.2 | 3.3 | 1.9 | 35.7 | 2.8 | 1.3 | 0.3 |
| `loop` | 12.1 | 86.9 % | 7.3 | 0.5 | 0.0 | 0.0 | 0.0 | 0.0 | 2.8 | 0.0 |
| `send` | 14.9 | 72.4 % | 5.2 | 11.9 | 2.7 | 3.4 | 0.0 | 0.0 | 2.5 | 0.0 |
| `Float` | 25.8 | 33.9 % | 3.8 | 4.1 | 1.6 | 0.0 | 51.2 | 0.0 | 1.6 | 1.8 |

- *Dispatch is most of a step and little of it is the jump*: decoding (`Instruction::decode` out of
  line) takes 17 to 28 % of the programs' time and fetching (the frame's bytecodes object located
  again through the heap at every step) 10 to 14 % by inline frames — by function alone decode 24.5
  to 28.0 % and fetch 11.8 to 12.7 % in `Plain` and the two programs. Both are the interpreter's own
  work, which an interpreter change could remove without a compiler — a confound for the JIT's case
  (question 7).
- *Per event*: about 32 to 35 ns a send with its lookup and return, the cache about 6 ns of it;
  about 6 ns a barrier check; 0.14 to 0.18 sends, 0.09 to 0.16 checks and 0.26 to 0.28 polls a step;
  a last-class inline cache would hit 99.6 % of `Plain`'s sends, 95.7 % of the ten tests', 94.5 % of
  the compiler's and 78.0 % of json's.
- *Not the interpreter's*: one primitive, `char_at` behind `String >> at:`, scans for ASCII up to
  the index on a String not of the ASCII kind — O(index), 30 % of the ten tests' time, a defect for
  a fix of its own; half of `Float`'s time completes the boxed result as a value whose hash goes
  through `mt-values`' big integers.

*The headroom* (the same section): the **zero-floor bound**, `1 / (1 − removable share)`, the
speed-up if dispatch, operand work, sends, the cache, returns, the barrier, polls and allocation
cost nothing (primitives, the collector and the rest kept), and beside it the bound at WS-J0A's
floors (0.6 ns a bytecode, 1.125 ns a send, 0.3 ns a check, 0.103 ns a poll, about 2 ns an
allocation), a model:

| workload | zero-floor bound, L0 (L1) | at the floors (modelled), L0 |
|---|---:|---:|
| `Plain` | **20.5×** (19.5×) | 11.3× |
| compiler | 13.6× (13.6×) | 9.0× |
| json | 17.8× (18.8×) | 10.3× |
| the suite's ten heaviest tests | **2.79×** (2.80×); about 11.9× without `char_at`'s time (derived) | 2.59× |
| `loop`, `send`, `SmallInteger` | unbounded (nothing kept) | 17.6× to 20.7× |
| `Float` | 1.95× (1.96×) | 1.83× |
| `Plain` inside an attempt | 4.1× | 3.6× |

*The modes* (the same section, L0): restricted Level 0 adds 2 % a step on `Plain` and 6 % on the two
programs, its division the flag-off run's within a point. Inside a transaction's attempt a step
costs 28 to 29 % more, and 19.7 of the 20.7 points of `Plain`'s attempt time spent in the mode's
machinery are `Attempt::owns`, the containment test each write asks; hence the bound of 4.1×.

**What other systems teach** (the sources at the end).

- Deutsch and Schiffman (1984): methods translated to native code on first use, inline caches at
  send sites, and contexts kept as stack frames that become objects only when the program reflects
  on them — the lineage of VisualWorks' engine and of Cog.
- V8's Sparkplug compiles bytecode with "interpreter-compatible stack frames", which makes switching
  tiers "trivial"; it gained "around 5–15%" of main-thread time over V8's interpreter.
- CPython 3.13's copy-and-patch JIT has "a build-time dependency on LLVM", was "about as fast as the
  existing specializing interpreter" when proposed, and used about 10 to 20 % more memory.
- The lesson: a baseline tier removes the interpreter's per-instruction overhead and little else, so
  it gains little over a fast interpreter. ManyTalk's step is about 38 times the flat loop's
  bytecode, and WS-J0A finds about 95 % of `Plain`'s step in what a compiler can remove; how much of
  it a baseline tier removes in fact is the spike's question.

**What this record is.** The design space with its costs and one design (A), each invariant of the
engine plan's section 3 with its mechanism (B), executable memory with unsigned archives (C), the
modes (D), the spike with its thresholds fixed before its numbers (E), the slices J1 to J5 (F) and
the administrator's questions. Nothing ships from it; the spike runs on a branch that never merges.

## Decision

### A. The design space, and the design (item 2)

**A.1 The tier.**

| | What | What it removes | Cost | Risk |
|---|---|---|---|---|
| T0 | No compiler: a cheaper interpreter step (instructions decoded once per method, threaded dispatch, superinstructions, the frame record not copied) | part of the dispatch share | S to M; no `unsafe`, no executable memory, both platforms at once | the flag-off rows move; sends keep their shape |
| T1 | **A baseline compiler on the interpreter's frames**: each method's bytecodes to machine code by templates; the frame records and the value stack kept exactly as the interpreter keeps them; inline caches at send sites; sends and returns between compiled methods linked by jumps; every exit an interpreter frame at a bytecode `pc` | dispatch and decoding, the frame record's copy, operands in registers within an instruction, the send's lookup on a hit; the frame push stays | L for arm64 (J1), M to L for x86-64 (J2) | a small gain where the step's time is not dispatch |
| T2 | A baseline with native frames: temporaries in registers and on a native stack per process, stack maps at every safepoint, frames rebuilt as interpreter frames (deoptimisation) at every exit and on reflection | T1's and most of the send's frame work | XL: stack maps for both root visits, a native stack per process (a process migrates), deoptimisation at every exit, M10's debugger through it | every invariant of B becomes a mechanism to prove |
| T3 | An optimising tier: inlining by type feedback, checks removed under §4.10's verified analysis, register allocation; deoptimising to T1's frames | the most | XL, after T1's readings | a second compiler |

*The design: T1 first.* It is the one tier for which B's invariants hold by construction rather than
through deoptimisation: compiled code never owns a frame the interpreter cannot read, so
`thisContext`, non-local return, exceptions, recovery, the debugger, both root visits and the polls
stay the interpreter's own. T2 and T3 deoptimise to T1's frames, so T1 is their first step too, and
WS-J0A's send category says how much a later tier could add. T0 competes for the same share at a
fraction of the cost and helps every mode: whether it comes first, or beside the spike, is
question 7.

**A.2 The code generator** (question 1).

| | What | Dependency and `unsafe` | Architectures | Cost and fit |
|---|---|---|---|---|
| G1 | Hand-written templates per instruction and per architecture, through an encoder in the repository (some 60 to 80 instruction forms each for T1) | none; one crate holds the generated code's `unsafe` (B.10) | two template sets and two encoders, each tested against golden encodings | L for arm64, M to L for x86-64; the registers, the exits and the store site's helper this project's own |
| G2 | Copy-and-patch: stencils compiled ahead of time and patched at run time (CPython 3.13's form) | a compiler toolchain at build time (CPython's: LLVM), or stencils a tool generates and the repository keeps; an object-file reader | the stencils' compiler covers both | M to L; the register discipline across stencils is the stencil compiler's calling convention, not this project's |
| G3 | Cranelift (`cranelift-jit` 0.138.0, Apache-2.0 WITH LLVM-exception) | a normal dependency of a runtime crate, against ADR-007's rule: thirteen normal dependencies of its own (among them `libc`, `memmap2`, `region` and `windows-sys`) before `cranelift-codegen`'s | both, with stack maps | an IR and a register allocator per method, slower to compile than templates; a fit for T3 rather than T1; the binary and the third-party notice grow (D154, D161) |
| G4 | dynasm-rs (the `dynasm` macros, `dynasmrt` 5.1.0, MPL-2.0) | a dependency: a procedural macro at build time and a small runtime, MPL-2.0's file-level terms in the notice | both, written as assembly | G1 with the encoding done by the library |

*Recommendation: G1; decided by D164 (question 1).* T1's templates are small; the exits, the
helpers' calling convention and the store site's helper are the design's centre and stay in the
project's hands; the runtime stays std only. The encoders are tested against golden encodings: the
bytes of each instruction form, kept in the tests and checked by a tool against the system's
disassembler wherever one is installed. G3 is the candidate for T3, a dependency decision then.

**A.3 The unit, and how code is shared.**

- *Per method and per block*: a `CompiledMethod` or `CompiledBlock` compiled whole from its
  bytecodes, with an inline cache per send site. Not traces: a trace compiler records paths through
  sends, which a baseline tier does not need, and its recordings depend on timing.
- *Publication*, three ways:
  - P1, per worker: each worker compiles its own copy; nothing shared, memory and compile work times
    the workers (15 on the release machine, 63 by default on the administrator's Windows machine);
  - **P2, the design: machine code shared, written once and never patched, published atomically;
    inline caches per worker, as data.** A method's code-table entry is published by a release store
    after its code is executable and its instructions coherent, and read by an acquire load (B.6).
    Each worker's inline caches are its own table, so no executing thread writes shared code or a
    shared cache (ADR-015 §5 item 3: "caches are per worker or published atomically under H7");
  - P3, shared caches patched in place: rejected (ADR-015 §5 item 3; cross-modifying code).
- "Nothing writes code once it exists" (ADR-033 G.4, H.3) extends to machine code: compiled bytes
  never change after their publication, an edited method gets new code (it is a new method), and the
  region's space comes back by a flush of the whole region in a stop (A.4).

**A.4 When a method is compiled, and the code's space** (J1's choice; the spike's compile time its
input). Activations are counted in a per-worker side table keyed by the method's identity hash (H1,
stable across moves: ADR-001), never in the method, whose words nobody writes after it exists
(ADR-033 G.4; ADR-015 §5 item 1). The code lives in one region reserved when the JIT is on (C.1),
under a budget, appended and never freed piece by piece: a page would come back only when all of its
code had died, and a long session's doits — each a new method compiled once, as an MCP session's are
— would pin pages. *When the region is full*, the next stop flushes it whole: the code table and
every worker's inline caches are emptied and the region's flush count advances, so that every
frame's code field goes stale (B.10); methods compile afresh as they run. B.1 makes the flush cheap,
since every frame is an interpreter frame, no worker runs compiled code inside a stop (a stop is
entered at exits, B.7), and nothing but the tables refers to the code — a frame's code field is
checked against the flush count. *Test* (J1): the suite under a small budget
(`MANYTALK_JIT_CODE_BUDGET`), flushing many times, its outcomes the reference executor's. The spike
compiles every method of its subset at its first activation.

- *Amended by slice WS-K80* (the code budget at size; the size-sensitivity audit's F9): **a full
  region is flushed only once its code has paid for itself** (the payback rule). A working set
  whose code exceeds the budget, called in a cycle, defeated the flush of the whole region — every
  pass compiled everything again, the JIT slower than the interpreter (the audit's round robin,
  section 6); a partial flush (oldest or coldest first) would not help, since no replacement
  policy hits in a cyclic working set larger than the cache. When the budget, the table's
  entries (budget / 256) or the sites (2^22) are full, the region is marked *full* and compiles
  nothing more: a lookup of a method the table does not hold answers full without adding an entry
  (the worker notes the hash absent in its own index), an entry not yet compiled is refused before
  any work (the worker notes it in a bitset), and the frame's code field is stamped "no entry"
  under the current flush count (B.10), so the method runs interpreted. The code compiled runs on:
  every worker finds, mirrors and enters what the table holds. The flush is asked for once the
  steps every worker has run since the last flush reach `PAYBACK_STEPS_PER_BYTE` (16) times the
  bytes of code compiled since then; the next turn of `run_jit` then flushes in a stop as above.
  Sixteen steps a byte bound the compilation's share of a cycle: compiling takes about 1.2 ns a
  byte of code (the suite: 160 to 200 ms for 131 to 134 MB), and sixteen steps take at least about
  20 ns compiled (compiled code runs about ten times the interpreter's steps a µs, B.3's amendment
  by WS-J6, and the interpreter takes 12 to 30 ns a step, the table of WS-J0A's readings above),
  so a cycle spends at most about 6 % of its time compiling, and far less where its steps run
  interpreted. The notes, the bitset and the stamps go stale when the flush count moves: a worker's
  `sync` clears its notes and bits, and a frame's stamp no longer matches the count, so the next
  turn looks the method up afresh and compiles it. *The steps* are the step budget's: `run_jit`
  adds each quantum's budget spent to its worker's count, the interpreter's step loop counting
  nothing more, and the worker adds its count to the region's every 65 536 steps (`STEP_BATCH`).
  *Determinism*: whether and when a method compiles now depends on the steps of every worker,
  as it already depended on which worker ran a method first and on the flush's stop; the
  reference executor never compiles (B.8), so no seeded run and no oracle moves. *Under the exit
  stress* (B.1) a full region is flushed at once, as before: the stress is the flush's test, and
  `scripts/check.sh`'s stress lane, at a 1M budget, counts its flushes. *Test*: a region at the
  smallest budget filled — nothing added or compiled while full, the code mirrored and entered by
  another worker, the flush asked for one step past the payback and not before, the methods
  refused meanwhile compiled after it, a stamp stale (`mt-jit`'s tests); the doits under the
  smallest budget with fewer flushes than the stress's; 200 blocks called round robin, each
  compiled once at most where the stress recompiles them every pass; a method deferred while the
  region waits runs compiled after the payback's flush (`mt-interp`'s `tests/jit.rs`).
- *Amended again by slice WS-K80* (the administrator's decision D185: **the region grows on its
  misses**, instead of a budget sized from the image's code, which tells nothing of the hot path):
  the region reserves its *limit*'s address space when it is made — `--jit-code-limit`
  (`MANYTALK_JIT_CODE_LIMIT`), 1 GiB by default, any size from 16K up to what the mechanics take
  (below) — and starts with 64 MiB of it usable (`mt_jit::REGION_BYTES`; the limit where smaller).
  *A miss* is an activation of a method or block the full region refused before on the same
  worker (the worker's note of the hash or its bit of the entry found: counted on the paths the
  refusal already takes, added to the table's count every 16 under its lock) or a compilation of
  a method the payback rule's last flush took away (the table keeps the sorted identity hashes of
  the methods compiled before that flush; exact but for two methods of one 32-bit hash: a first
  compilation is taken for a recompilation with the chance n / 2³² for n methods compiled before
  the flush, about 5·10⁻⁶ at 20 000 and 7·10⁻⁵ at 300 000). A dead-code flush adds none and takes
  out those it flushed (the review of b3decb83, finding 1): the live part it drops compiles again
  because it was dropped, and counted, its recompilations would grow at the next fill a region
  whose working set fits — repeated, a ratchet up to the limit, whose memory is not given back.
  The misses count activations, not methods: one hot refused method activated about an eighth as
  often as the region compiled since its last flush is enough to grow it. A first refusal is no miss: a method
  activated once — a doit, compiled once — shows nothing of a working set that does not fit, and
  a series of 300 000 doits grew the region to its 1 GiB cap while first refusals counted, 99.99 %
  of its code dead at the last fill (the slice's notes). Nothing on compiled code's path or an
  inline cache's hit counts.
  *The decision* (D185 as the integrator widened it after the doit series' census): a full region
  asks for a world stop at its fill, when below its limit its misses since its last flush or
  growth reach the compilations since its last flush divided by `GROW_SHARE` (8), and again while
  it waits, every `RECHECK_STEPS_PER_BYTE` (1) step a byte of its code (at least
  `MIN_RECHECK_STEPS`, 16 million steps). In the stop `mt-interp` takes the census of its code —
  an entry's code is dead when the runtime's weak array let its method go — and
  `Region::decide` chooses:

  | The census and the misses | The decision |
  |---|---|
  | dead code at least half the code (`DEAD_SHARE`) | **the flush**, at once, whatever the payback |
  | otherwise, below the limit, misses at least an eighth of the compilations since the last flush | the region **doubles**, at most to its limit |
  | otherwise | it **waits** for its payback (16 steps a byte since the last flush), and decides again after 1 step a byte |

  The dead-code flush costs little: the live part, at most half, recompiles at about 1.2 ns a byte
  (10 MB in about 13 ms), and the next fill needs as much new code again, so no cycle of flushes
  follows. The census sees dead only what a collection let go, and collections space out as the
  heap grows: in a doit series the code left live at a fill grew from 2 600 entries to 8 700 over
  four fills, the fourth found 45 % dead and waited, and its repeated decision 67 million steps
  later found 28 live entries and flushed (the slice's notes) — hence the repetition. A method
  whose code is larger than the region's whole size grows it at once (no flush would make room).
  Below its limit a full region is not flushed before its workers ran `WINDOW_STEPS_PER_BYTE` (1)
  step a byte of its code while full — about 67 million steps at 64 MiB, where the payback counted
  from the last flush is often met at the fill already —, so that the misses can show whether the
  working set fits; at the limit the dead-code rule and the payback rule are left, and so they are
  where the inline caches' sites filled the region (`MAX_SITES`), which a growth would not change.
  Under the exit stress a full region takes no decision: it is flushed at once.
  *Growing moves nothing*: the reservation's base is fixed, the code, the table's entries and
  indices, every worker's mirror, continuations and inline caches and every frame's code field
  stay valid, the flush count does not move; the region's growth count advances, so that the
  workers' notes of refused methods go stale (`Jit::sync`) and so do `mt-interp`'s "no entry"
  stamps, which carry its low 16 bits above `mt_jit::ENTRY_LIMIT` (no entry index reaches there;
  compiled code never enters such a frame, its continuation's ordinal 0). The table holds an entry
  per 256 bytes of the size now. *No branch range binds*: compiled code reaches the trampolines and
  the helpers by absolute addresses on both back ends (arm64 `movz`/`movk` and `blr`/`br`, x86-64
  `movabs`), and branches with a range stay inside one method's code. W^X is unchanged: macOS
  writes the same `MAP_JIT` mapping with the thread's switch, Windows the writable view. *The
  limit's ceiling*: on Windows on x86-64 the unwind table's offsets from the region's base are 32
  bits (`RUNTIME_FUNCTION`), so the region with its trampolines stays below 4 GiB — at most
  4095M —; elsewhere the entries' 32-bit indices below `ENTRY_LIMIT` bind nothing, and 1024G is
  the largest reservation asked (macOS granted a 1 TiB `MAP_JIT` reservation to a test program);
  the inline caches' sites (2²²) fill a region first past about 4 GiB of code of the suite's
  density (about 1 KB of code a site: the suite's 116 365 sites in 119 MB). *Memory*: on macOS the
  pages written are the memory; on Windows the section is `SEC_RESERVE`'s and its pages are
  committed as the region grows (C.1's amendment), the commit charge the region's size and a page
  — at the default cap 1 GiB and 4 KiB —: the system's commit charge, not the process's private
  bytes, the section's pages being shared; the reservation adds its views' page tables to the
  private bytes and the section's page entries to the system's, together about 0.6 % of the limit
  (run on Windows by slice WS-K80W, the slice's notes).
  A grown region keeps its pages after a flush, resident
  on macOS and committed on Windows: the region keeps its size, which its working set asked for,
  and refills it (giving pages back at a flush is a follow-up, the slice's notes). Each worker's
  inline-cache array grows with the sites, 32 bytes a site: about 2 MiB at 64 MiB of the suite's
  density, about 32 MiB at 1 GiB, for each worker (15 workers: 480 MiB at the default cap), 128
  MiB at the sites' bound; 96 bytes more for a site that saw several classes (B.6's amendment of slice WS-SP1).
  `MANYTALK_JIT_CODE_BUDGET`
  stays a test knob of a fixed size, never grown; under the exit stress a full region is flushed at
  once, never grown. *Test*: a region at the smallest size grows on its misses without moving its
  code, compiles what it refused, grows to its limit and waits under the payback rule there; the
  decision's branches — code mostly dead at the fill flushed without the payback, live code with
  misses grown, code that died while the region waited flushed instead of grown when a hot set's
  misses come —, a waiting region's decision repeated before its payback, and the live code a
  dead-code flush drops recompiled without growing the region (after a payback flush, the same
  recompilations grow it); 2 GiB reserved and grown past 1 GiB, on Windows grown a little
  (`mt-jit`'s and `mt-platform`'s tests); a doit's compiled frames and inline
  caches live across five growths, no flush; the region grown to its limit and no further; a
  region full of dead doits flushed for a hot working set instead of grown (`mt-interp`'s
  `tests/jit.rs`); the option's parsing and range (`manytalk`'s).

**A.5 What T1 compiles, instruction by instruction** (`mt-bytecode`'s `Instruction`; J1's set).

| Instruction | Compiled form | Exits to the interpreter on |
|---|---|---|
| `pushTemporary`, `storeTemporary`, `popStoreTemporary`, `popBindTemporary` | the value stack's slot, or the materialised `Context`'s, a store through B.5's helper | — |
| `pushOuterTemporary`, `storeOuterTemporary`, `popStoreOuterTemporary` | the outer context's slot, through B.4's check and B.5's helper | a miss, a refusal |
| `pushReceiverVariable`, `storeReceiverVariable`, `popStoreReceiverVariable` | B.4's inline check, then the load or B.5's store | a miss; tag 0 or 1; region 0; a class-side slot |
| `pushLiteral`, `pushSelf`, `pushNil`, `pushTrue`, `pushFalse` | read through the frame's method and the worker's constants (B.2) | — |
| `pushGlobal` | a sealed binding's value read plainly (ADR-015 §1) | a `var` binding (the versioned protocol) |
| `storeGlobal`, `popStoreGlobal`, `pushThisContext`, `returnNonLocal` | — | always: boundary validation, `materialise`, the unwinder |
| `send`, `superSend` | the poll (B.3); the inline cache (B.6) and its recorded resolution (B.1): a compiled body's frame pushed and jumped to, a primitive by a helper call, then `yield_requested` tested | a miss, an uncompiled callee, a marker method, an unknown primitive, a primitive that pushes a frame or answers a control step, `doesNotUnderstand:`, a park, a yield |
| `sendSpecial` | the poll; SmallInteger arithmetic and comparisons with overflow tests, the same on Floats in the reference (the amendment of slice WS-SP5), `==` and `~~` | an operand that is neither, a result that no immediate holds |
| `jump`, `jumpIfTrue`, `jumpIfFalse` | branches | a non-Boolean (`mustBeBoolean`) |
| `jumpBackward` | the poll and the quantum's count (B.3) | attention, cancellation, the budget spent |
| `returnMethod`, `returnBlock` | the frame popped, the value pushed, a jump to the caller's continuation | a caller without compiled code, a marker, a handler list not empty |
| `createBlock` | the interpreter's `create_block` by a helper call (materialisation, allocation: a GC point) | — |
| `pop`, `dup` | the value stack | — |

### B. The invariants of the engine plan's section 3, each with its mechanism (item 3)

**B.1 Frames that map back to interpreter frames at every safepoint.**

- *The mechanism.* Compiled code keeps no state of its own across an exit. It reads and writes the
  frame records in `Process.frames` and the operands in `Process.stack` where and as the interpreter
  does; registers hold copies within an instruction, or across instructions only between two exits.
  At every exit — a poll that asks, a send to a method without compiled code, a helper that may
  allocate, park, unwind, collect or signal, an instruction left to the interpreter — the top
  frame's `pc` names the instruction to execute next (or again), the value stack holds the
  interpreter's operands and `Process.steps` has been charged (B.3). A safepoint in compiled code
  therefore *is* an interpreter frame, and the interpreter can take a process over at any exit.
  Sends between compiled methods push the callee's frame record and jump; returns pop it and jump to
  the caller's continuation; the native stack holds one compiled activation at most, called from the
  loop, and no native frame outlives an exit (the development guide's rule).
- *Exits and helper calls.* An **exit** leaves compiled code for the loop below (`run_jit`, next
  bullet) with an exit code, so that the interpreter may run instructions before compiled code runs
  again; a **helper call** calls into the runtime and returns into compiled code, which goes on (a
  primitive that completes, an allocation, the barrier's refill when the access is retried in place,
  an inline cache's fill). Both are GC points (B.2) and safepoints for B.4's argument.
- *The way back: a run loop for the JIT, chosen once per quantum.* With the JIT on, `run_for` runs a
  `Plain` process's quantum in `run_jit` instead of `run_mode::<Plain>` (one test of the session's
  flag: the flag-off path's control flow is unchanged, its data layout not, B.9). `run_jit` spends
  the same budget: at each turn it looks at the top frame — its compiled code (B.10's code field,
  else a lookup in the code table by the method's identity hash, the answer written into the frame)
  and that code's entry for the frame's `pc` — and enters the code there, or else executes one
  interpreter step and looks again. *Entry points* are the `pc`s at which the interpreter can find a
  frame after an exit: 0, every backward jump's target, every poll instruction's own `pc` (an exit
  for attention leaves it there), and the `pc` after every send and after every instruction left to
  the interpreter (A.5) — the continuations, where an interpreted callee's return, the unwinder's
  landing after `^ e`, an exception's resumption or return — at the `pc` after the signalling send
  or after `on:do:` — and the end of a primitive's native frame leave the frame below. At an entry
  point every operand is in the value stack; between two entry points a straight-line run may keep
  operands in registers. Each compiled method carries its entries as a table of `pc`s and offsets,
  sorted. *Their cost*: an exit and the re-entry are a return to the loop, a turn's look (a load of
  the frame's code field, a search of the entry table) and a call back into the code with its
  context registers set, some nanoseconds against a step's 11 to 23 (WS-J0A, Context), paid only
  after an exit; the spike measures the pair (E.3, E.5). So after `^ e`, an uncompiled callee, a
  primitive's native frame or a barrier's miss the caller resumes compiled code at its next entry,
  the next instruction, not at the next quantum.
- *Sends' resolutions* (B.6's inline cache records what the lookup resolved to): a method body
  pushes its frame and jumps; a primitive runs through a helper call, after which compiled code
  tests `yield_requested` (`processYield`, a Level 0 arrival) and exits if it is set; a marker
  method (`ensure:`, `ifCurtailed:`, `on:do:`: `unwindMarker`, `handlerMarker`) and an unknown
  primitive exit, so that the interpreter's `activate_method` stamps the marker that handler search
  and unwinding look for.
- *Returns*: compiled code pops a frame and jumps to the caller's continuation only when the frame
  carries no marker, the process's handler list is empty (else `return_value`'s pruning runs, by an
  exit) and the caller has compiled code with that continuation; otherwise it exits.
- *`thisContext`*: `pushThisContext` exits and the interpreter materialises. A frame materialised
  from elsewhere (a callee's `thisContext sender`) has its temporaries moved into its `Context`
  while it waits at a send, so compiled code reads the frame's `context` field again after every
  exit it resumes from and reaches its temporaries through the context when it is set, as
  `write_temp` does.
- *Non-local return* exits; the unwinder runs `Pending::Return` over interpreter frames, `ensure:`
  blocks included.
- *Exceptions*: a signal is a send, and handler search walks the frames' markers (ADR-003; §18.2's
  interception) as today.
- *Recovery*: a rollback discards and restores frames (ADR-019 B.3, C.3), interpreter frames; until
  J3 an attempt runs interpreted (D).
- *M10's features*: the debugger's edit and restart act on interpreter frames, an edited method
  being a new method (ADR-033 G.4) under a new epoch (B.6), a restarted frame resuming in the
  interpreter or in the new method's code; public `become:` (§28.5) meets machine code that holds no
  reference (B.2) and drops every inline cache in its stop; a persisted image never holds machine
  code.
- *Native code and Rust's unwinding*: compiled code registers no unwind information; the helpers it
  calls are `extern "C"` and never unwind into it (a panic there aborts, ADR-032 A.3's policy); a
  sampling profiler sees compiled code as anonymous addresses, so J1's measuring build writes a map
  of its symbols.
- *Test* (J1): the exit stress, `MANYTALK_JIT_STRESS=exit`, which exits at every poll and at every
  continuation and lets `run_jit` enter again at the same `pc`, the suite's outcomes equal to the
  reference executor's; and B.8's differential.

**B.2 Roots.**

- *Machine code embeds no heap reference* (J1). Literals, selectors and bindings are read through
  the frame's method; `nil`, `true`, `false` and the special selectors from a constants block of the
  worker's; an inline cache holds a class index (the class table's, stable) and a code-table index,
  never an oop. So no collection — a copy, a compaction, a re-form — patches code, and ADR-033 B.9's
  "References embedded in compiled code and its inline caches are roots of every minor collection"
  holds vacuously for code and caches.
- *The JIT's tables are roots.* The code table (each compiled method's `CompiledMethod` or
  `CompiledBlock` and its bytecodes object) and the constants block are one implementor of `Roots`,
  which gives the same locations in the same order in both of a compaction's visits, its mark visit
  writing nothing back and its rewrite visit mapping each oop once, the two records compared
  (ADR-034 A.5); a copy visits them once. The code table holds its methods weakly, as the symbol
  table holds Symbols (ADR-023 D.3): an entry whose method died is cleared by the weak pass, its
  space coming back at the region's next flush (A.4); no frame can run a dead method, since a frame
  holds its method.
- *No oop in a register across a GC point.* Every allocation, every helper that may send, park or
  collect, and every exit is a GC point; compiled code keeps what it needs after one in the frame
  record or the value stack, which the process's trace already visits, and reloads it. No stack map
  exists, because no native frame holds an oop at a GC point.
- *Test* (J1): the image suite with the JIT on under `MANYTALK_GC_STRESS=10000`, under `--gc-compact
  always` (the two visits' records compared in every build) and with the heap verifier after every
  collection (`heap-verify`).

**B.3 Polls, the masking rule, the quantum.**

- *Where*: at every `send`, `superSend`, `sendSpecial` and `jumpBackward`, the interpreter's places
  (ADR-011 A.2; ADR-006 hook 3), before the instruction's effect. Compiled code loads the worker's
  attention word (one relaxed load, its address in the worker's context) and reads the process's
  cancellation state as `CancelState::accept` does — the mask depth first, so that a masked process
  takes no delivery (§8.2, §8.3), then the request word —; either asking exits to the interpreter at
  that `pc`, whose step yields at the handshake or delivers as it does today. One delivery path, the
  interpreter's.
- *The quantum*: compiled code charges each straight-line run's instructions at its end and at every
  exit inside it, so that at every exit `Process.steps` and the quantum's budget count what was
  executed — as the interpreter counts, but for its re-executions: the interpreter counts an
  instruction it executes again after a barrier's miss twice —, and tests the budget at the polls.
  In the parallel executor a quantum so ends at the first poll after its budget, a few instructions
  past where the interpreter would end it, never past a poll; no rule observes that: the
  deterministic quanta are the reference executor's, which stays the interpreter (B.8), and the heap
  rule's clock (ADR-032 E.7) receives the same counts.
- *Amended by slice WS-J6* (the quantum's length under the JIT; ADR-018 G.4, ADR-011 A.2 and
  ADR-020 E.3's note amended with it): the steps stay the interpreter's, but the parallel
  executor's quantum of a process outside a transaction's attempt is `JIT_QUANTUM_SCALE` (8) times
  the scheduler's under the JIT — `Executor::run_quanta` multiplies `Scheduler::next_quantum` by
  it while the session's JIT is on, outside Level 0, under the parallel executor
  (`Executor::quantum_scale`; WS-J6 for a process whose `Process.txn` is unset alone, WS-J6b's
  amendment below inside an attempt too) —, so that a quantum of code the JIT speeds up about 8
  times or more lasts about as long in time as an interpreted one. Compiled
  code runs about ten times the interpreter's steps a µs on the arithmetic loops the §34.4 checks
  size their bodies with (about 18 times on x86-64), and at the scheduler's 1 024 steps a 10 µs
  body of G.5's operation spanned 14 quanta where the interpreter's spans 2, each end after a
  claim's first yield a round trip through the scheduler (the slice's notes). Inside an attempt
  the quantum stayed the scheduler's (until WS-J6b's amendment below): compiled `InAttempt` code
  gains 1.9 to 3.2 times (D.3), below the rule's premise, and a family member polls its doom and
  turn once per quantum (ADR-020 E.3's note), which stays at most 1 024 steps apart. The run-on
  bound (`RUN_ON_QUANTA`, 64) counts the scheduler's quanta, a scaled one as 8, so it is unchanged
  in steps. **Not the same time** for every process: under `--jit on` code outside an attempt that
  runs interpreted (a method not yet compiled or refused, the bottom return) or compiled code
  bound by its entries and its helpers' sends gets a quantum up to 8 times longer in time — at
  worst about 58–75 µs, against 7.3 µs before; §27.2 promises eventual service only. The time to
  a safepoint and ADR-031's pauses are unchanged: attention, cancellation and yields are polled at
  every send and backward jump whatever the budget, and `run_quanta` parks mid-quantum. Every
  budget below `run_quanta` — `run_for`'s, `run_jit`'s, `run_in_attempt`'s and a step limit's
  that clamps it — counts steps as before, and `Process.steps` is unchanged; the reference
  executor's seeded quanta, the JIT off and Level 0 keep the scheduler's quantum. *Test*: the
  quantum 8 192 under the JIT and the parallel executor, 1 024 otherwise, and a compiled loop's
  quantum ends every 8 192 steps outside an attempt and every 1 024 inside one; the run-on bound
  as many picks with the JIT as without; G.5's operation with bodies of about equal time picked as
  often an element in both arms; a budget below the executor spent in steps under the JIT
  (`mt-interp`'s `tests/jit.rs`).
- *Amended by slice WS-J6b* (the scaled quantum inside an attempt; ADR-020 E.3's note, ADR-018
  G.4 and ADR-011 A.2 amended with it): inside a transaction's attempt the quantum is the scaled
  one too, run as `JIT_QUANTUM_SCALE` sub-quanta of the scheduler's steps, each its own `run_for`,
  whose entry polls a family member's doom and turn (`Interpreter::poll_member`): ADR-020's bound,
  at most 1 024 steps between polls, holds as written for a family member, in its attempt and out
  of it (below). A sub-quantum that spent its budget goes on to the next without the scheduler
  while the attention word is clear; only the scaled quantum's end asks `Scheduler::may_run_on`
  and requeues, as does a yield that spends fewer steps than its sub-quantum's budget (a
  `processYield`). Any yield on or after the budget's last step counts as a spent budget — a
  `processYield` there, `#atomicRetrying`'s backoff, a send compiled code reaches past its
  overshoot —, so such a yield waits at most 7 sub-quanta (7 168 steps) for the scheduler.
  Leaving an attempt partway through a scaled quantum, a process runs the quantum's rest in one
  `run_for`; entering one, it runs the rest of that `run_for` in the attempt. A family member is
  never delayed so: it begins in its attempt, and outside it — after its hand-in, woken to
  re-execute, restart or settle, its bottom frame its `ChildBoundary` — it runs sub-quanta too
  (the review's finding 1: a re-execution, whose new attempt begins inside a `run_for` that goes
  on in it, had polled first up to 8 192 steps late); any other process polls nothing there.
  The run-on bound counts a sub-quantum as 1, and a run refills its quanta in whole scaled quanta,
  so it never takes more than `RUN_ON_QUANTA` of the scheduler's (WS-J6's overshoot to 72 704
  steps is gone); a scale of 1 — the JIT off, the reference executor, Level 0 — is the scheduler's
  quantum at a time, as before. **Why**: compiled `InAttempt` code gains 1.9 to 3.2 times only
  (D.3), below the rule's premise, but a quantum's end inside an attempt cost what it costs
  outside: where another member is runnable (a window of 16) a requeue, a pick and the attempt
  detached and attached again (ADR-019 B.8), about 0.25–0.5 µs (WS-J6's notes: its first form,
  scaled inside attempts as one `run_for`, ran window 16 at 8 workers in 207 ms against 335 ms on
  the administrator's Windows machine at equal L); a sub-quantum's end costs a `run_for`'s entry
  alone, about 0.07 µs. **Time**: a scheduling quantum inside an attempt becomes 8 192 steps,
  2.5 to 4 times an interpreted quantum for compiled `InAttempt` code and up to 8 times for
  interpreted code, §27.2 promising eventual service only. The 58–75 µs above bound interpreted
  `Plain` code (8 times 7.3 µs, the interpreted quantum of G.5's loop); an interpreted step inside
  an attempt costs more — 28 to 29 % more at WS-J0A, `Plain`'s loop 2.5 % more since WS-J3a's
  ownership test (D.3), stores into older contexts undo-logged and shared locations through the
  barrier more again —, so interpreted code inside an attempt gets a longer quantum still, by that
  factor. The poll's latency and the time to a safepoint are unchanged. *Test*: a family member's
  budget exits every 1 024 steps and its picks one a scaled quantum; a doomed member abandoned
  within 1 024 steps of its doom, in its first run or a later one, on one worker and on four, and
  re-executed; an explicit yield inside an attempt passing the scheduler; the attention word
  ending a run between sub-quanta; the run-on bound inside an attempt as many picks with the JIT
  as without (`mt-interp`'s `tests/jit.rs`; ADR-036's notes of slice WS-J6b).
- *Test* (J1): WS-J0A's poll counts equal with the JIT on and off on the `interp` rows; a compiled
  loop without sends (`[ true ] whileTrue`) cancelled while unmasked and not while masked; a
  collection another worker requests reached by a compiled loop.

**B.4 The access barrier** (ADR-002; §4.10).

- *Compiled.* Every instance-variable and outer-context access runs ADR-002's dispatch with its fast
  path inline — the holder's tag from H1; tag 1, tag 0 and region 0 out of line; a private region's
  probe of the process's per-operation tag set (`cache_rd` or `cache_wr`: two loads and a compare) —
  and its misses out of line: the slow path refills the sets and the instruction runs again, by the
  interpreter at the same `pc` (ADR-002's refill-then-re-execute, whose reason, the registers
  spilled around an inline slow path, holds for compiled code too). Compiled code reads the
  process's own caches, never a copy, so a handshake's flush (§4.15.6; ADR-015 H3) reaches it at the
  safepoint at which it reaches the interpreter.
- *Removed only under verified construction* (§4.10: "Static ownership analysis, effect analysis,
  and verified construction may remove checks."). J1 compiles every check. A later slice may remove
  a repeated check of one holder for one operation between two consecutive safepoints of one
  compiled method — polls, GC points, helper calls and exits alike, since a collection or another
  handshake round may begin at any of them. The construction: a tag changes only inside a handshake
  round (ADR-015 §5 item 2), and a process's caches are flushed only at its safepoints (ADR-002), so
  between two consecutive safepoints neither changes. The slice writes that argument here with its
  test — the barrier's counts with the JIT on equal to the interpreter's less the removed, and a
  seeded defect that removes a check across a safepoint, caught — before it ships. Nothing else is
  removed. The prize is ADR-002's 0.3 ns a check in a tight loop.

**B.5 Every reference store through the store site's helper** (ADR-033 B; D101).

- One code-generation helper, `emit_ref_store` (ADR-030A T's name; ADR-033 B.9), emits every
  compiled store of a reference into a heap slot — an instance variable, an outer temporary, a
  materialised frame's temporary, any compiled bulk store in its per-slot form or ADR-033 B.5's
  range form —: the plain 64-bit store, then the site's body, empty while the shipped site is the
  no-op (ADR-033 B.8), so that today the compiled store is the store alone. Should zoning be
  decided, the helper emits ADR-033 B.3's predicate inline and B.7's out-of-line call — the holder,
  the slot index and the new value, the old value while the pre-write half is on; the worker's
  context in a register set at entry; every register preserved but a documented scratch set; no
  stack map, since the call reaches no safepoint — and nothing else changes.
- The elisions ADR-033 B.9 allows and no other: a store into a holder the same compiled run
  allocated with no GC point between, while every allocation is young; a store of an immediate known
  as such.
- The tag-0 and tag-1 refusals that ADR-033 G.4 rests on stay: a compiled store reaches a slot only
  through B.4's dispatch, which refuses both, so the frozen region's argument for no barrier holds
  with compiled code.
- *Test* (J1): the bypass test (`barrier-verify`, ADR-033 B.8: a slot whose word changed without a
  record fails) and the region verifier's write guard (`frozen-verify`, ADR-033 G.8) run with the
  JIT on, as ADR-033 B.9 asks.
- *ADR-037's post-write half* (amended by its build; the notes of slices WS-Y2, WS-Y3 and WS-Y5):
  under `--low-latency` `emit_ref_store` emits C.3's predicate, (i) and (ii), inline before the
  store in `Plain` code on both architectures, its miss the instruction's step stub (the
  interpreter's on twin); without the switch, and in `InAttempt` code, the store alone, as above.

**B.6 The epoch, invalidation, and code as shared data** (ADR-006 hook 8; ADR-015 H7, §5 item 3;
§28.3: "Code and layout modification establish synchronization boundaries and invalidate affected
assumptions.").

- *What can go stale is a lookup, never machine code.* A method's bytecodes never change once it
  exists (ADR-033 G.4), so its compiled code is never wrong; an edit installs a new method. An
  inline cache's entry (one of up to four, by the amendment of slice WS-SP1) is stamped with the
  epoch it was filled under and compared at every hit (a load and a compare, as the method cache's
  entries are), a stale entry refilled. Sealed bindings
  and class-side slots are read when they run, as the interpreter reads them, never folded into code
  (J1).
- *Ordering*: H7's handshake round orders the epoch's advance before any other worker runs the new
  code; a worker's inline caches are its own and need no round.
- *Publication* (A.3's P2): the compiling worker writes the code into a fresh part of the region —
  writable for its own thread alone on macOS, through the writable view on Windows (C.3) —, makes
  its instructions coherent (`sys_icache_invalidate`, `FlushInstructionCache`) and publishes the
  code-table entry by a release store. Another worker reads the entry by an acquire load and, before
  its first jump into code of a generation it has not run, synchronises its instruction stream: on
  arm64 an `isb`, as the architecture asks of a processor executing instructions another wrote; on
  x86-64 the serialising instruction of Intel's rule for cross-modifying code, J2's to confirm. The
  generation is the code table's global count, which every publication advances; each worker keeps
  the count it last synchronised at and compares it on every path that takes code: at a quantum's
  start against the global count — which covers the lower frames' code of a process that moved from
  another worker —, and at `run_jit`'s lookup and an inline cache's fill against the entry's
  generation; a newer one costs the `isb` before the jump. A cache's hit needs no check, since its
  entry was filled after one. A new row of ADR-015's hand-over table records it, "H11 compiled code"
  (J1's amendment; H9 and H10 are ADR-020's and ADR-022's).
- *The method cache* is unchanged with the flag off; compiled code uses it only on an inline cache's
  miss. Inline caches hold no oop, so a collection need not empty them. Not emptying the
  interpreter's method cache for entries in the frozen region (ADR-033 H.7: "J0's to weigh") is not
  taken in J1: it changes the flag-off path, and a re-form moves the region's objects. A bounded
  look after J1's readings, if the misses after each collection show. *Note (slice WS-M2,
  2026-12-22)*: the method cache's size now follows the image and its clear is an increment of its
  entries' stamp (ADR-039 C.2). The inline caches stay as they are: their entries carry the bare
  epoch, hold no oop and outlive a collection; a miss reaches the larger cache.
- *Inside an attempt* the epoch compared at sends, backward jumps and class-side reads (ADR-019
  B.10) is the `InAttempt` mode's and comes with it (J3); a speculative attempt's drop on a moved
  epoch with J4.
- *Test* (J1): a method replaced while a compiled loop sends to it, the new method running from the
  next send; compiled frames of the old method finishing in its code; an epoch advanced on one
  worker taking effect at another's compiled send.

**B.7 The frozen region's stable addresses, and objects moving only in a stop** (ADR-033 G, H.7;
ADR-034 A.5).

- Objects move only inside a stop — a copy, a compaction, a re-form — and a stop is entered at
  safepoints, which in compiled code are exits (B.1). No address held in a register survives a move,
  and B.2's rule is the whole mechanism.
- *The heap's access path.* An oop is `base + 8 × index` over four spaces — the two semispaces, the
  region, an empty fourth: `locate`'s mask, ADR-033 G.2 —, each space's words lent by a mapping at
  an address the system chose. Compiled code computes the space and the word's address as `locate`
  does, the space table read from the heap, and keeps `locate`'s two checks (an oop in the span, its
  index under the space's top) as exits to a fatal error. Windows' reservation arm reaches its words
  through views; how compiled code reaches them there is J2's.
- *The region's stable addresses are a later lever*, not J1's: an address embedded in code (a
  Symbol, a method, `nil`) saves a load per literal and costs discarding or patching code at every
  re-form (ADR-033 G.7; H.9's fold-in moves new code into the region). J1 keeps code free of
  references; the spike's literal loads price the lever.

**B.8 The reference executor stays the interpreter and the oracle** (ADR-011; ADR-032 C).

- `--reference` runs no compiled code, and `--jit on` beside it is a usage error. Replay (§32, M10)
  lives in reference mode and never meets compiled code.
- *The differential*: the image suite, the stage gates' selections and `level0_diff.py`'s workloads
  under `--parallel --jit on` against `--reference`, through `tools/level0_diff.py results`' pairing
  (every test's outcome and message equal once the seed prefix is dropped; ADR-022 F.2), in
  `scripts/check.sh` from J1 on and in the release gate from J5 on; beside it B.1's exit stress,
  B.2's collector stresses and B.5's bypass test.

**B.9 The memory model, the flag-off rows, the platforms, the dependency and `unsafe` rules.**

- *The memory model* (ADR-015): compiled loads and stores of object words are aligned 64-bit plain
  accesses, which is what the heap's relaxed atomics compile to on both architectures (§5 item 5);
  every sequentially consistent operation — shared cells, the versioned protocol, the exchanges —
  stays in the runtime's accessors, out of line.
- *The flag-off rows*: `run_jit` is chosen in `run_for`'s dispatch, one test of a session flag per
  quantum beside `World::level0` (B.1), so the step loop's control flow is unchanged with the flag
  off. Its data layout is not: B.10 replaces both `Vec`s by `mt-core`'s stack type and gives `Frame`
  and its enums C layouts, which give up Rust's niche packing, so the frame record that `exec`
  copies at every step grows by more than its new fields, and every frame push initialises them. The
  flag-off build changes layout; E.5's off arm over main's build is the first reading of its cost,
  and J1 reads the guard rows at two layouts, since layout alone can move them (ADR-030 R).
- *The platforms*: arm64 macOS first, the release machine binding the checks (D39); x86-64 Windows
  second (J2); Windows on arm64 keeps compiling (ADR-024 A.5), with the JIT compiled out or with the
  arm64 templates over Windows' memory calls, J2's choice; nothing ships for Linux (until 0.12: C.6).
- *Dependencies and `unsafe`* (ADR-007): no dependency (A.2's G1); where the `unsafe` lives and how
  compiled code sees the runtime's records, B.10.

**B.10 How compiled code reaches the runtime's records, and where the `unsafe` lives** (J1;
ADR-003's and ADR-007's amendments).

- *The two stacks.* `Process.stack` and `Process.frames` are `Vec`s, whose layout is private. They
  become one type of `mt-core`'s, which already opts into `unsafe`: a stack whose header — base
  pointer, length, capacity — is `#[repr(C)]`, over storage it owns, with the safe push, pop,
  truncate and index the interpreter uses today and its raw parts lent to compiled code. Compiled
  code writes within the capacity and calls a helper to grow (an exit when it may move the storage),
  and reloads the base after every helper call and every entry. *Amended 2026-12-28* (ADR-003's
  amendment "the storage of large stacks comes from the system"): behind the three words the stack
  keeps a word for its owner, which for the frames is the generation counter below, at the place where
  it was, and then which kind of storage it has. Compiled code is the same, byte for byte.
- *The frame record.* `Frame` becomes `#[repr(C)]`, its enums `FrameKind` and `Marker` `#[repr(C,
  u8)]` (a defined tag-and-payload layout), so that compiled code writes a method's or a block's
  activation from a template prepared when the method is compiled and tests a frame's kind and
  marker by their tag bytes. It gains a code field: the compiled code the frame runs (an index into
  the code table with the region's flush count, A.4, so that a frame from before a flush finds its
  code gone) and the native continuation of a send with the `pc` it belongs to. A continuation is a
  function of the code and the `pc`, so the compiled return jumps to it only while both still match,
  and the interpreter never clears it. Not taken: the continuation looked up in the entry table at
  every return. *Amended by slice WS-J3b1*: bit 31 of the flush count's half of the field, which no
  flush count carries, marks code of the `InAttempt` mode (D.3), and the running code's flush word
  carries it too, so that a compiled send stamps its callee in its own mode and a compiled return
  goes on only into a caller of its mode (ADR-003's amendment of the slice).
- *`push_frame`'s stamps and `return_value`'s pruning*: a compiled activation increments the
  process's generation counter, held beside the frame stack's header, stamps it and copies the
  process's attempt epoch into the frame, as `push_frame` does; a compiled return exits whenever the
  handler list is not empty (B.1), so that `prune_handlers` stays the runtime's.
- *The other fields* compiled code reads — the worker's attention word, the process's mask depth and
  request word, its per-operation tag sets, the heap's space table — are reached through raw
  pointers that safe code takes when it builds the worker's context at entry (`ptr::addr_of_mut!`,
  no `unsafe`), so `Process` and the rest keep their Rust layout.
- *Where the `unsafe` lives*: in `mt-jit` alone, besides `mt-core`'s stack and `mt-platform`'s
  memory calls (C.4). `mt-interp` depends on `mt-jit` and stays free of `unsafe`: `mt-jit` defines
  the worker's context and a safe trait for the runtime's half (a send's miss, a primitive, the
  barrier's slow path, `create_block`, an allocation, growing a stack), which `mt-interp` implements
  over its `Interpreter`, `Heap` and `Process`; the `extern "C"` helpers that compiled code calls
  are `mt-jit`'s shims, which turn the context's raw pointer back into a reference and call through
  the trait. Compiled code and Rust never touch the stacks at once: before a helper call compiled
  code writes its lengths back, and after it reloads them. Every block has its `// SAFETY:` comment;
  ADR-007 is amended by J1 on the administrator's decision (question 1).

**B.11 The invariants at a glance.**

| Invariant (the engine plan's section 3) | Mechanism | Test | Slice |
|---|---|---|---|
| Frames that map back | compiled code runs on the interpreter's frames; every exit an interpreter frame at a `pc`; `run_jit` enters again at the next entry point | the exit stress and the differential, gates of `scripts/check.sh` since J1c (its notes) | J1 |
| Roots | no reference in code; the JIT's tables a `Roots` implementor; no oop in a register across a GC point | in `scripts/check.sh` since J1c: GC stress with the region off (methods moving) under the exit stress; GC stress, `--gc-compact always` and `heap-verify` in the verifying binary | J1 |
| Polls and masking | the interpreter's poll points and `accept`'s order; the steps exact at exits | counts equal; cancellation masked and unmasked (`mt-interp`'s `tests/jit.rs`, J1a) | J1 |
| The access barrier | ADR-002's fast path inline, misses re-executed; no removal but by construction | the differential (J1 compiles every check); barrier counts and a seeded removal with a removal's slice (B.4) | J1 |
| The store site | `emit_ref_store`, empty today | `barrier-verify`, `frozen-verify` with the JIT on: the verifying binary's lane of `scripts/check.sh` since J1c, a seeded bypass caught. That build emits no compiled reference store (`emit_ref_store` exits to the interpreter's `set_slot` there, ADR-033's amendment), so the lane proves that no compiled path stores outside `emit_ref_store`; the shipped store path, the plain store, is judged by the outcomes the differential compares | J1 |
| The epoch and invalidation | write-once code; inline caches stamped with the epoch; H11's publication | a method replaced under a compiled loop (`manytalk`'s `tests/jit.rs`, J1b) | J1 |
| Stable addresses, moves in a stop | moves only at exits; `locate`'s computation and checks | as for roots | J1 |
| The reference executor and oracle | `--reference` never compiles | B.8's usage error (the command line's tests) and no JIT on a reference worker (`mt-interp`'s `tests/jit.rs`); the differential in `scripts/check.sh` since J1c | J1 |
| Executable memory | W^X, one region, write-once pages (C) | C.5's checks (WS-J0C); `mt-jit`'s W^X test, a store into published code faulting (J1a) | J0C, J1, J2 |
| Dependencies and `unsafe` | G1; `unsafe` in `mt-jit`, `mt-core`'s stack and `mt-platform`'s wrappers (B.10) | the lints | J1 |

### C. Executable memory with unsigned archives (item 4; D37, D52)

**C.1 The rule, on both platforms.**

- *W^X at every address, for every thread*: no thread may write and execute one address at the same
  time, even where a system would allow it (Windows allows an RWX page; it is never used).
- *One region*, reserved when the JIT is on and only then, its size a budget (a judgement: 64 MiB of
  address space, committed as it fills); code appended into it and never written once published
  (A.3); its space reclaimed by a flush of the whole region in a stop (A.4). One region also because
  a hardened runtime allows exactly one `MAP_JIT` region (C.2), should the macOS binary ever be
  notarised.
- *Instructions made coherent* after every write and before their first execution (C.2, C.3), and
  the instruction stream of every other executing worker synchronised once per code generation
  (B.6).
- *Refused, the JIT is off*: where the system refuses executable memory — `MAP_JIT` under a hardened
  runtime without the entitlement, a Windows process under ACG (C.3) —, the session runs interpreted
  with one notice and no retry, as with `--jit off`.
  *Since slice WS-J5a* (the JIT on by default under the parallel executor, D164 (2)): the notice is
  given where the session asked for the JIT (`--jit on`, `MANYTALK_JIT=on`) or where the build is
  one that makes regions (`mt_platform::JIT_BUILT`: macOS on arm64, Windows on x86-64), so that the
  refusal is the system's; where the build makes none (Linux, macOS on x86-64, Windows on arm64)
  the default runs interpreted without it (D164 (5): a property of the build, not a refusal). The
  region is then made by every parallel session that does not opt out: 64 MiB of address space and
  the trampolines' 4 KiB on macOS, committed as code is written, and on Windows a section the system
  charges to the commit limit whole when it is made (C.3 as built by WS-J2a: `SEC_COMMIT`).
  *Since slice WS-K80* (A.4's growth, D185): the region reserves its limit's address space (1 GiB
  by default, `--jit-code-limit`) and starts at 64 MiB usable; on Windows the section is
  `SEC_RESERVE`'s and its pages are committed as the region grows, its commit charge the region's
  size (ADR-024's amendment; run on Windows by slice WS-K80W, the notes of slice WS-K80: the
  system's commit charge, not the process's private bytes).

**C.2 macOS on arm64** (Apple's documentation, read on 2026-12-01).

- Every arm64 binary carries a signature, and the linker gives cargo's builds an ad-hoc one:
  `codesign -dv` of a release build reads `flags=0x20002(adhoc,linker-signed)`, no hardened runtime
  (read on 2026-12-01 on a release build of 2026-11-19; the release binary's ad-hoc signature is in
  ADR-021's notes). "Unsigned" in D37's sense means that: no Developer ID, no notarisation, no
  hardened runtime.
- On Apple silicon memory protection is on "for all apps, regardless of whether they adopt the
  Hardened Runtime". Code is written into a region mapped with `MAP_JIT`, which a thread switches
  between writable and executable with `pthread_jit_write_protect_np` — it "sets whether MAP_JIT
  region write protection is enabled for this thread" (its manual page) —, so one worker writes
  while the others execute, and "MAP_JIT regions are never writeable and executable simultaneously".
- The entitlement `com.apple.security.cs.allow-jit` "is required only when an app adopts the
  Hardened Runtime"; without it, ManyTalk's case, "you don't need the entitlement to use the MAP_JIT
  flag". With the hardened runtime and the entitlement an app can create only one region with
  `MAP_JIT` set: hence C.1's one region.
- After writing: "Always call sys_icache_invalidate" before running the new instructions, since "the
  instruction caches aren't coherent with data caches".
- The newer entitlement `jit-write-allowlist` replaces the switch by a callback that writes
  (`pthread_jit_write_with_callback_np`) for hardened apps; it has no bearing on an unsigned binary.
- Gatekeeper and the quarantine attribute (the README's note, D37) judge the executable at its
  launch, before any code is generated.
- `mprotect` from writable to executable on a mapping without `MAP_JIT` is not documented for Apple
  silicon; C.5 records its answer, and the design does not use it.

**C.3 Windows on x86-64** (Microsoft's documentation, read on 2026-12-01; slice WS-J0W's probe on
the administrator's Windows machine, Windows 11 Pro with Defender's defaults, 2026-12-01 00:18 to
00:27: a program of the standard library alone, built with the release profile and `+crt-static`,
run unsigned from a plain directory).

- *Two ways keep W^X, and both work by default*, as does an RWX page (recorded, never used):
  - **dual mapping**: a section backed by the paging file and created with execute and write as its
    maximum protection (`CreateFileMappingW` with `PAGE_EXECUTE_READWRITE | SEC_COMMIT`), mapped
    once writable for the compiler and once executable for the workers (`MapViewOfFileEx` with
    `FILE_MAP_WRITE` and with `FILE_MAP_READ | FILE_MAP_EXECUTE`, both forms the probe passed with;
    `MapViewOfFile3`, its other form, is exported by `kernelbase`, not `kernel32`), the handle
    closed after mapping; code written through the writable view, then `FlushInstructionCache` over
    the executable range ("Applications should call FlushInstructionCache if they generate or modify
    code in memory"). A section created `PAGE_READWRITE` refuses the executable view;
  - **a protection change**: pages committed `PAGE_READWRITE` (`VirtualAlloc`, as `mt-platform`'s
    `Reservation` commits the heap's, ADR-024 B.6), written, then made `PAGE_EXECUTE_READ` by
    `VirtualProtect`, then flushed. The protection is the process's and a page's, so a worker
    running code on a page would fault while it is writable: with it, a page is written only before
    it first becomes executable (A.3's write-once code).

  Both worked in a build with CFG, under a restricted medium-integrity token, from a freshly
  unpacked directory and with a mark of the web on the executable (`Zone.Identifier`, `ZoneId=3`).
- *The costs* (WS-J0W's loops, means over 1 000, data and not a measurement): a writable-executable
  flip pair by `VirtualProtect` 1.7 to 1.9 µs for one page (3.4 to 3.8 µs with eight more threads of
  the process busy), a whole patch cycle by it 1.9 to 2.2 µs (5.8 to 6.1 µs); a patch through dual
  mapping 62 to 69 ns (66 ns with the threads busy); `FlushInstructionCache` 3 to 4 ns; setting up
  and tearing down a 64 KiB dual mapping 5.0 to 5.8 µs.
- *The design for Windows (J2): dual mapping*, the protection change its fallback. It keeps W^X at
  every address, lets the other workers execute while code is written, and costs a patch about 65 ns
  against microseconds that grow with the busy threads (WS-J0W's conclusion, taken).
- *The mitigation policies* of the shipped 0.7.0 `manytalk.exe`, read from its running process
  (`GetProcessMitigationPolicy`), with and without a mark of the web: ACG
  (`ProcessDynamicCodePolicy`) off, CFG off, the signature policy off, CET shadow stacks off, DEP
  on; its `DllCharacteristics` `0x8160` (high-entropy addresses, a dynamic base, `NX_COMPAT`,
  terminal server aware), no `GUARD_CF` — rustc's `-C control-flow-guard` is off unless asked for
  ("do not enable Control Flow Guard (the default)") and the build asks nowhere
  (`.cargo/config.toml`) —, no Authenticode certificate; no Exploit Protection override, Smart App
  Control off and no attack surface reduction rule on that machine.
- *ACG*, were it imposed from outside (`ProhibitDynamicCode`: "prevent the process from generating
  dynamic code or modifying existing executable code"), refuses both ways alike with error 1655
  (`ERROR_DYNAMIC_CODE_BLOCKED`), each refusal logged. The JIT reads `ProcessDynamicCodePolicy` at
  its start and takes a set policy or a 1655 as C.1's refusal: the interpreter runs, with one
  notice.
- *CFG*, were it on: executable memory from `VirtualProtect`, `VirtualAlloc` or an executable view
  is a valid call target by default, so calls work without `SetProcessValidCallTargets`; the
  narrower form (`PAGE_TARGETS_INVALID`, then `PAGE_TARGETS_NO_UPDATE` and the call) works through a
  static import, and fast-failed the process when called through a pointer from `GetProcAddress`
  (`mt-platform` imports statically, `raw-dylib`). *CET shadow stacks*, were they on, ask that
  generated code keep `call` and `ret` paired: T1's code is called once from the loop and returns
  once, and links methods by jumps, never rewriting a return address.
- *Defender and SmartScreen*: no detection, block or quarantine over about 100 probe processes and
  more than 200 000 protection changes; the only events were two cloud submissions ("file uploaded
  for further analysis") of the copies with a mark of the web at their first run. SmartScreen's
  prompt belongs to a start from Explorer, before any code is generated (ADR-024 E.2; WS-J0W's
  inference, not observable over a remote shell). No signing, entitlement or setting is needed.

**C.4 The foreign functions, and the crate that holds the `unsafe`** (question 5; decided by D164:
as designed here).

- *macOS* (`libSystem`): `mmap` with `PROT_EXEC` and `MAP_JIT` (D130's `mmap` maps "anonymous,
  private, readable and writable" pages today), `pthread_jit_write_protect_np`,
  `pthread_jit_write_protect_supported_np` and `sys_icache_invalidate`; `munmap` as today.
- *Windows* (`kernel32`, declared by hand and linked `raw-dylib` as D52's are): for dual mapping
  `CreateFileMappingW`, `MapViewOfFileEx` and `UnmapViewOfFile`, beside D62's `CloseHandle` (not
  `MapViewOfFile3`, which `kernelbase` exports: a `raw-dylib` import of it from `kernel32` fails at
  load); `FlushInstructionCache`; `GetProcessMitigationPolicy` for C.3's ACG test; `VirtualProtect`
  only should the fallback be built.
- Each behind a safe wrapper in `mt-platform`: a code region with a write of bytes at an offset
  above the published part and a publication of a range, whose contract keeps W^X and coherence.
  Entering the code is `mt-jit`'s `unsafe` (B.10).

**C.5 What must be verified, per machine.**

*The release machine* (a probe of the standard library alone, run by WS-J0C beside the spike;
untimed but for item 8):

1. `codesign -dv` of a cargo release build and of the 0.7.0 archive's binary: ad-hoc, linker-signed,
   no hardened-runtime flag.
2. In such a binary: `mmap` of 64 MiB with `PROT_READ | PROT_WRITE | PROT_EXEC` and `MAP_PRIVATE |
   MAP_ANON | MAP_JIT` succeeds; `pthread_jit_write_protect_supported_np` answers 1; the switch off,
   `mov w0, #42; ret` written, the switch on, `sys_icache_invalidate`, the call answers 42.
3. Per thread: a second thread calls that function in a loop while the first holds the region
   writable and writes a second function further on; neither faults.
4. Refused, each in a child process: a store into the region while the thread's protection is on; a
   readable, writable and executable `mmap` without `MAP_JIT`.
5. Recorded, not used: `mprotect` to read-execute on an ordinary anonymous mapping, and whether the
   call then runs.
6. Re-signed `codesign -s - -f -o runtime`: `MAP_JIT` refused; with an entitlements file holding
   `allow-jit`: accepted or refused under an ad-hoc signature (for question 5's (d)).
7. Launched from a terminal with a `com.apple.quarantine` attribute: Gatekeeper's verdict, expected
   to be 0.7.0's binary's.
8. The costs: a pair of switches (off, on), the median of a million, in ns; `sys_icache_invalidate`
   of 4 KiB and of 64 KiB.

*The administrator's Windows machine*: read by WS-J0W on 2026-12-01 (C.3) — W^X by `VirtualProtect`,
RWX, dual mapping, the default mitigation policies of the probe's process and of the 0.7.0
executable's, its `DllCharacteristics`, Defender's reaction with and without a mark of the web, and
the costs. J2 repeats the passing form in `manytalk.exe` itself, with the ACG test of C.3.

**C.6 Linux on x86-64** (slice WS-JL, 2027-01-01; built for 0.12, the first release with an archive for Linux).

- *The mapping*: C.3's, in Linux's calls. `memfd_create` makes a file that lives in memory, `ftruncate` gives it the limit's length, which costs
  nothing yet, and two shared mappings show it: one readable and writable, one readable and executable. C.1's rule holds at every address for every thread.
- *The pages* come from `fallocate`, a megabyte at a time, before the first write to them, the first with the region itself. A store into such a mapping for which the system has no
  memory would end the process with `SIGBUS`; `fallocate` answers instead, and the region counts as full. All 64 MiB at the start would cost
  every session that memory, however little it compiles.
- *Dumps* leave both views out (`madvise` with `MADV_DONTDUMP`). Who dumps a process reads every page of a shared mapping, which makes the page: `gcore` on a running
  loop took the region from 24 KiB to 2 GiB, the limit counted twice, until this was added (found by the review).
- *Who refuses*: a seccomp filter or `vm.memfd_noexec=2` at `memfd_create`, SELinux for a confined service at the executable mapping. Both were tried with a
  filter that answers so. A limit on the size of files is asked for first, because `ftruncate` beyond it is the signal `SIGXFSZ`. In each case C.1's
  notice names the call. systemd's `MemoryDenyWriteExecute` allows the two mappings, and was tried too.
- *Rejected*: one mapping whose pages `mprotect` turns from writable to executable. Each of the two calls for a method interrupts every processor that
  runs a worker, and no other worker may run code of a page while it is writable, so a method would need pages of its own, or a stop.
- *The calling convention* is System V's: the entry takes its arguments in `rdi` and `rsi`, the helper trampoline hands them over in registers, and the
  answer of two words comes back in `rax` and `rdx`. These two trampolines have a second form (`compile_x64.rs`, `Convention`); everything else
  of the templates is one code, byte for byte, because compiled code jumps and never calls by a convention. System V lets a helper change `rsi`, `rdi` and every `xmm`
  register. Compiled code loads `rsi` and `rdi` again after each helper's call, as it always did, and keeps nothing in the others.
- *Rejected*: Rust's `extern "win64"` for the entry and the helpers, which would need no second form. Each helper would save and restore ten `xmm` registers, at every send that
  goes through the runtime.
- *Coherence*: B.6's `cpuid`, which the processor asks for and not the system. A publication calls nothing.
- *Unwinding*: no frames are registered. A panic in a helper ends the process at the helper's `extern "C"`, as elsewhere, and a backtrace ends at the helper trampoline, whose
  address the unwinder doesn't know (`a_backtrace_from_a_helper_comes_to_an_end`). `__register_frame` could name the Rust frames below it,
  which are always the scheduler's.
- *Signals*: none is used for an exit, and none is blocked. A handler runs below compiled code's stack as below any other, which keeps nothing under `rsp`.
- *By default* the JIT is on there under the parallel executor, as D164 (2) says for a build that makes regions. Linux on arm64 makes none.

### D. The modes (item 5)

**D.1 `Plain` (J1, J2).** The JIT compiles the `Plain` mode alone, and `run_for` enters compiled
code only where it would run `run_mode::<Plain>`: no shell, no `Process.txn`, no `World::level0`. A
process inside an attempt, a speculative shell and every process of a `--level0` session run
interpreted. *Since slice WS-J3b1* a process inside an attempt runs `InAttempt` code on arm64 (D.3
as built), *since slice WS-J3b2* on x86-64 too.

**D.2 Switching modes.** A mode changes only where `run_for` dispatches again (`Step::ModeSwitch`, a
quantum's start). Compiled code reaches such a point by an exit — entering `Transaction atomic:` is
a primitive's send, which exits with its frames pushed —, and every frame is an interpreter frame
(B.1), so leaving compiled code and entering it again needs no translation: when the attempt ends,
its process returns to `Plain` and its compiled frames below the boundary resume where their `pc`s
stand.

**D.3 Transactions (J3).** The `InAttempt` mode compiled as a second instance of the templates where
the mode differs, the mode a compile-time parameter as in `step::<M>`, a method compiled once per
mode it runs in: the code epoch compared at sends, backward jumps and class-side reads (ADR-019
B.10); a store into a `Context` older than the attempt undo-logged (ADR-019 C.3) and an owned store
through the attempt's ownership test (`Attempt::owns`, ADR-028's slice WS-L2.2); shared locations
and the effect gate on primitives (ADR-019 H.1) out of line, through the mode's access. WS-J0A
(Context, its load caveat with it): inside an attempt a step costs 28 to 29 % more, 19.7 points of
it `Attempt::owns`, so the zero-floor bound there is 4.1× — the test's cost decides J3's gain, not
the interpreter's. J3 therefore makes the ownership test cheap first, a change that serves the
interpreter too, and then compiles the mode with the test inline (*the first part built by slice
WS-J3a*, its notes below: an attempt's own cost on `Plain` counted down from +38 % to +2.5 %). How
much of real programs' time runs inside attempts is not read (the ten tests and the two programs run
outside them). A step limit inside an attempt (TESSERA's `Transaction stepLimit:during:`,
its H3) clamps the budget `run_for` gives the mode; J3 takes the attempt's budget as clamped, a
budget of zero or less at entry included, and ends as B.3's quantum does, at the first poll past it,
never past a poll: such a limit is exact under the interpreter and at most one straight-line run
late in compiled code (the integrator's answer to TESSERA, 2026-12-02).

*As built by WS-J3b1* (2026-12-05; its notes): the mode a compile-time parameter of the templates
(`mt-jit`'s `CodeMode`) and of `run_jit::<M>`; a method's entry in the code table one per mode,
each mode with its own index; bit 31 of a frame's code field and of the running code's flush word
the mode's (B.10 as amended), so that no stamp joins code of two modes. `run_for`'s attempts' arm
calls `run_in_attempt`, `run_mode`'s shape — `(heap, process, &mut left) -> Step`, the unspent
budget given back, 0 after an overshoot, never a wrapped value —, so that TESSERA's
clamp calls it where it called `run_mode::<InAttempt>`; it runs `run_jit::<InAttempt>` with the
session's JIT on, outside Level 0 and where the templates compile the mode (arm64; x86-64 from
WS-J3b2), else the attempt's own interpreter. `InAttempt` code compares the session's code epoch
with the attempt's inline — at an inline cache's hit, after a backward jump's poll, at a sealed
binding's read —, the attempt's copied into the worker's context at the entry and after every
helper call (`AttemptView`), a change going to the interpreter, whose send or step retries the
attempt. An owned store — an instance variable's, an outer temporary's — tests its object against
a window, the innermost label's range of its last hit (touching chunks joined, ADR-019's amendment
of WS-J3b1), read under the worker's current stamp: inside it the store is made inline, no undo
entry needed; outside, the store helper makes it through the interpreter's `rt_set_owned_slot` in
the attempt's mode (the ownership test, the undo entry, the mode's refusals), under `createBlock`'s
discipline.

*As built by WS-J3b2* (2026-12-06; its notes): the same on x86-64 — its templates compare the
attempt's code epoch at the same three places and test the window at the same two stores, comparing
`rax` with the context's words where arm64 loads them, the store helper called through the helper
trampoline as the other helpers are —, so both architectures compile both modes;
`mt_jit::COMPILES_IN_ATTEMPT` is gone, and `run_in_attempt` runs `run_jit::<InAttempt>` with the
session's JIT on and outside Level 0.

*Read by WS-J3b3* (2026-12-06, on the release machine under D55's rule; RESULTS.md's "J3b: the JIT
on inside attempts (WS-J3b3)", its notes below): with the JIT on, `Plain`'s loop inside one attempt
runs in 0.312 of its time before J3b, which ran attempts interpreted, and the compiler in 0.529; the
JIT's gain inside an attempt is 3.23× and 1.90×, against 3.5× and 2.0× outside (J1c): close to the
gain outside, and short of the 4.1× bound above, which the ownership test's cost set before J3a
made that test cheap. An attempt's own cost under the JIT is 9.4 % and 5.9 % of the loop outside (57 ns an
iteration on `Plain`'s, 34 ns under the interpreter): the primitives' sends in the attempt's mode,
the inline compares and window tests; the window took 99.975 % and 99.80 % of the owned stores.
`tx_costs`' attempts of 1 000 operations read 0.32 to 0.67 of their time before; an empty
transaction reads 1.073, an entry into compiled code and an exit at its return each attempt.

*On the TESSERA branch* (its hood item H14, ADR-019 C.12 as amended; 2026-12-06): an attempt that
records its owned reads (`Transaction recordReads`) runs interpreted on both architectures from
the primitive on — `run_in_attempt` takes compiled `InAttempt` code only while the attempt does not
record, since compiled code's inline loads tell the mode of no read. `crates/mt-interp/tests/jit.rs`
(`a_recording_attempt_runs_interpreted_and_records_every_owned_read`) pins it: after
`recordReads`, `readObjects` answers every object of the loop, and the attempt's `InAttempt`
entries stop after the send, where its control enters compiled code more than a hundred times.

**D.4 Level 0 (J4).** Two ways:

- (a) the `Level0` continuation mode compiled as `Plain` with its additions out of line — a send's
  candidacy, one test of the method cache's summary byte (ADR-022 D.6), and every resolution while
  an attempt is live, as exits —, the `Speculative` and `Level0Chain` modes interpreted;
- (b) every Level 0 mode interpreted, recorded as the decision, a `--level0` session running no
  compiled code, with a test that says so.

*Recommendation: (b)* for the first release, (a) left open for J4 or later; decided by D164
(question 3: Level 0 interpreted). WS-J0A (Context): restricted Level 0 costs 2 to 6 % a step and
leaves the division unchanged, so (a) would carry most of `Plain`'s gain into a `--level0` session's
continuation at J4's size. (b) stays recommended because both flags are off by default, the levers
wait for a larger corpus (D79, D81), and ADR-029 E.4 expects fewer sends to clear the 15 µs floor
once bodies run faster. Question 3.

*(b), as built by WS-J4* (2026-12-05; the implementation notes of slice WS-J4): `run_for` gives
every quantum of a `--level0` session to Level 0's modes before it tests the JIT, and `run_jit` is
the only way into compiled code, so a session under either form runs no compiled code with `--jit
on` beside it, which the command line accepts without a notice of its own (C.1's notice that the
JIT is off stays where the system gives no code region). The tests that say so read the
JIT's own counts: `mt-interp`'s `jit::a_level0_session_runs_no_compiled_code` and `manytalk`'s
`jit::a_level0_session_with_the_jit_on_runs_no_compiled_code`. (a) stays open for later.

*Beside the default* (slice WS-J5a): a `--level0` session of the parallel executor, the JIT on by
default, runs as one with `--jit on` beside the flag — nothing compiled, no notice of its own —, and
`manytalk`'s test reads its counts at zero under the default too. Since the slice's review neither
makes a code region: `RuntimeOptions::jit()` answers false under either Level 0 form, so that such
a session reserves no 64 MiB, on Windows no commit charge, for code it never compiles; `run_for`
still tests Level 0 before the JIT, which `mt-interp`'s test proves on a world that has both, and
`manytalk`'s unit test of the setting reads `jit()` false under both forms, asked for or not.

### E. The spike (item 6; slice WS-J0C)

**E.1 What it compiles.** arm64, the `Plain` mode, A.5's instructions as far as the eight `interp`
rows and the `block` row (E.5) need them: the rows' doits, `Object >> yourself`, `Float >> +`,
`Behavior >> basicNew` and `new:`, and the `Plain` loop's `at:put:`, `at:`, `Magnitude >> max:` and
`OrderedCollection`'s `addLast:`, `size` and `removeFirst` with what they send. The eight rows'
loops are inlined `to:do:` loops whose sends all reach compiled code or a primitive that completes,
so they barely exit; the `block` row exits and enters again every iteration (its block runs through
`value:`'s primitive, which pushes the block's frame), and the exit stress (B.1) makes every row
exit at every poll and continuation. Every method whose instructions all lie in the set is compiled
at its first activation; the rest run interpreted.

**E.2 Where it lives.** On a branch that never merges (`ws-j0c`), as the zoning prototypes and
WS-P7.4's eager prototype did: a crate `crates/mt-jit` that opts into `unsafe` (each block with its
`// SAFETY:` comment), compiled into `mt-interp` and `manytalk` by a measuring feature, `jit-spike`,
which no shipped build has; at run time `MANYTALK_JIT_SPIKE=1` turns it on, so that one binary
measures both settings at one code layout. Its foreign functions (C.4's macOS ones) are declared in
the crate itself on that branch; J1 moves them behind `mt-platform`'s wrappers on the
administrator's decision. No dependency (ADR-007; the integrator's note of 2026-12-01). What merges
is its readings: a section of `RESULTS.md` and this record's notes.

**E.3 What it must include**: every cost J1 cannot avoid on the rows' paths, so that its ratio is no
underestimate.

- Interpreter-shaped frames and value stack, with B.10's code field, `push_frame`'s stamps and the
  stacks' raw parts as J1 would have them.
- `run_jit` with its entry points and entry tables, the exits and the re-entry at the next entry
  point (B.1), the exit stress among its settings.
- The polls with the masking rule, the step count and the quantum's budget (B.3).
- ADR-002's inline check at every instance-variable and outer-context access, its misses exiting
  (B.4); every store through `emit_ref_store` (B.5).
- Inline caches with the epoch compared at every hit and their recorded resolutions, a primitive's
  helper call followed by the test of `yield_requested` (B.1, B.6); the code table and the constants
  block as roots, no reference in machine code, no oop in a register across a GC point (B.2),
  surviving the collections that the `Float`, `object`, `Array` and `garbage` rows make.
- `locate`'s address computation and its two checks (B.7).
- W^X with `MAP_JIT` and the per-thread switch, the instruction cache made coherent after every
  write (C.2).

**E.4 What it leaves out**: each a cost J1 adds off the rows' hot paths, or a gain J1 may add.

- x86-64 and Windows (J2); every mode but `Plain` (D); the instructions outside the set (exits).
- Code shared between workers (the rows run on one worker), the code's budget and the freeing of
  dead code, the trigger (A.4).
- Primitives inlined: the spike calls every primitive through the registry, a gain J1 may add that
  the spike's ratio does not count; and the closures' activations compiled as sends (J1b): the
  `block` row meets one every iteration and goes through `value:`'s primitive and an exit instead,
  so its ratio counts an exit that J1 removes.
- The barrier's removal (B.4), embedded region addresses (B.7) and polymorphic inline caches (the
  spike's are monomorphic; WS-J0A's simulated hit rates say what more entries would add).

**E.5 The readings** (their definitions fixed now).

- *Rows*: `platform_costs --only interp --executors 1`, the eight rows on one worker of the parallel
  executor — `Plain` among them, `tx_costs`' loop verbatim, whose own bench runs it under the
  reference executor, which never compiles —, and `block`, WS-J0A's row `x := b value: i` (a
  one-argument block held in a temporary) in the same timed-loop form through `manytalk run
  --workers 1`.
- *Three arms*, alternating run by run in one session: the spike's binary with the JIT on, the same
  binary with it off, and main's release build of the commit the spike's branch starts from — the
  spike's own interpreter copies a larger frame record at every step and tests its flag once per
  quantum, so it is no fair denominator alone. Each at the layouts L0 and L1 (ADR-026 C.1, C.2),
  medians of five runs after a warm-up. Should question 7 bring a cheaper interpreter's prototype
  (T0) beside the spike, it is a fourth arm.
- *The ratio*: r(row) is the median with the JIT on over the faster of the other arms' medians, in
  one session at one layout; a row's r is the larger of its two layouts'. The spike's off arm over
  main's is reported beside (a first reading of J1's flag-off cost).
- *The exit's price*: the eight rows again under the exit stress; the time it adds over the JIT on,
  divided by the exits it adds (counted by the spike), is the price of an exit and its re-entry.
- *Correctness*: every row's doit checks its result, as today; untimed, the image suite on one
  worker with the spike on and under the exit stress against `--reference` (`level0_diff.py
  results`' pairing). A difference is a defect of the spike, fixed or reported.
- *Read beside, never criteria*: the compile time per method and per bytecode, the code's bytes per
  bytecode, the exits by cause on each row, C.5's item 8, and the rows' ratios at 15 workers if the
  spike runs there.

**E.6 The thresholds and the statuses** (fixed on 2026-12-01, before any number of the spike;
question 6).

- **Go** (J1 recommended): r(`Plain`) ≤ 0.50, r(`loop`) ≤ 0.50 and r(`send`) ≤ 0.50; r(`block`) ≤
  0.80, so that code that exits and enters again every iteration still gains; no row's r above 1.05;
  correctness as E.5 states it; E.7 allowing a go.
- **Marginal** (the administrator decides on the record): r(`Plain`) above 0.50 and at most 0.67, or
  r(`Plain`) ≤ 0.50 with `loop` or `send` above 0.50 or `block` above 0.80, or E.7 (ii) capping the
  status; no row above 1.05; correctness. The recommendation then names what J1 would add that the
  spike left out (E.4's gains) and what T0 could reach by WS-J0A's dispatch share.
- **No-go** (J1 not recommended; T0 as a bounded look, or nothing): r(`Plain`) above 0.67, a row
  above 1.05 that the spike cannot explain and fix within its bound, or a difference in correctness
  it cannot fix.
- *Why these numbers* (a judgement, written before the numbers). J1 to J5 come to two slices of size
  L and three smaller ones (F), and their code — a second architecture's templates and a compiler
  beside the interpreter — is kept through every later change to the interpreter. A factor of two on
  dispatch-bound code is the least that pays for that; the engine plan's illustration, three, would
  be r = 0.33, and the go asks less because T1 is also the first step of T2 and T3. A gain under a
  factor of 1.5 (r above 0.67) lies where a cheaper interpreter step (T0) might reach with no
  `unsafe` and no executable memory — question 7, and a judgement WS-J0A's dispatch share tests. The
  `block` row's 0.80 asks that exits not eat the gain of code that leaves often. The 1.05 allows a
  measured row's noise and no harm.

**E.7 The stop rules from WS-J0A** (fixed now). WS-J0A bounds each workload's gain from above. The
rules read its *zero-floor bound*: the measured time over the time left when every category a
compiler can remove — dispatch with its operand work, the polls, the method cache, the send's and
the return's bookkeeping, the barrier — costs nothing, so that no model of a compiled instruction's
cost enters it (the engine plan's section 6 warns against a modelled clock; the bound against
WS-J0A's floors, 0.6 ns a bytecode among them, is read beside).

- (i) If the zero-floor bound for `Plain` is under 2.0, the go cannot be met: the spike is not
  built, and J0's go/no-go reads no-go under 1.5 and marginal from 1.5 to 2.0.
- (ii) If the zero-floor bound for the reference suite's ten heaviest tests is under 1.5, J0's
  status is at most marginal whatever the spike reads, so that micro-rows cannot recommend J1 to J5
  for a gain the corpus cannot reach; the record states the corpus's bound beside the rows'.

*Applied on 2026-12-01 to WS-J0A's section* (Context; its load caveat with it):

- (i) The zero-floor bound for `Plain` reads 20.5× at L0 and 19.5× at L1, far above 2.0: **the spike
  is built**.
- (ii) The ten heaviest tests read 2.79× (2.80×), above 1.5: **no cap**. Their kept share is
  inflated by `char_at`'s O(index) scan, 30 % of their time and no interpreter's work; without it
  the derived bound reads about 11.9×. The rule reads the measured number, as written: the fix is no
  part of J0, and the higher bound after it changes no status here, since 2.79× already passes. The
  thresholds stay as fixed.
- Beside the rules: `loop`, `send` and `SmallInteger` keep nothing (unbounded); `Float` keeps half
  its time in completing the boxed result's value (1.95×), so its r cannot fall far below 0.5
  whatever the compiler does — no criterion of E.6 reads it, and no row may exceed 1.05.
- Should question 7's (b) put T0 in first, E.7 is read again on its interpreter: the kept time is
  unchanged, so each bound falls by T0's own saving (a T0 that saved 30 % of `Plain`'s time would
  leave about 14×), still far above 2.0.

**E.8 Its bound.** Size M. At most three holds of at most 60 minutes each (planned at most 48) under
the measuring lock, D55's quiet rule (60 s below 5 %) first and, after 30 minutes of waiting in a
booked slot, D150's form — start and settle below 10 %, a run read at 5 % or more marked and
repeated once, the load recorded through the hold, the readings carrying that caveat (question 8,
D164) —, booked in the measuring schedule beside the other sessions that measure, on the release
machine. The plan, by the 0.7.0 rows' times on one worker (about 7 s for the nine rows' loops,
start-ups and readings besides): hold 1 at L0, every arm (three or four) through the nine rows, a
warm-up and five runs each, then the exit stress over the eight rows on the JIT's arm, about 15 to
25 minutes with the bench's readings and settle guards; hold 2 the same at L1; hold 3 kept for a row
read under load (5 % or more) and repeated, or a fourth arm that missed the first two; every binary
built from a `git archive` of the branch's commit, its SHA-256 recorded. If the subset does not run
correctly within the slice, WS-J0C reports what it has, and the go/no-go reads marginal at best.

### F. The slices J1 to J5 (item 8)

| Slice | What | Size | Machines | From the administrator |
|---|---|---|---|---|
| T0 (D164, question 7) | The interpreter's two fixes: the frame's bytecodes located once per activation, the decode inlined or driven by a table; the flag-off rows at two layouts | S to M | the release machine; holds for its rows under E.8's rule | decided (D164) |
| WS-J0C | The spike (E) and C.5's macOS probe | M | the release machine: at most three holds | nothing beyond this record |
| J1 | `Plain` on arm64 behind `--jit on` or `off` (off by default) and `MANYTALK_JIT`; `mt-jit` with G1's arm64 encoder and A.5's templates; the region through `mt-platform` (C.2, C.4); B's mechanisms and tests; the differential, the exit stress, GC stress and the bypass test in `scripts/check.sh`; the flag-off guard rows at two layouts and the rows with the JIT on; `docs/use/cli.md`; the amendments below. In three parts: J1a the crate, `mt-core`'s stack and the frame record (B.10), the region, `run_jit` with its entry points, the templates without sends (every send an exit); J1b inline caches, linked frames and returns, the closures' activations, the region's flush (A.4); J1c the oracle, the stresses, the gates and the readings | J1a M, J1b M to L, J1c M: together L to XL, above the engine plan's first estimate (L) | the release machine; quiet holds for the readings | decided by D164 (questions 1 and 5: the generator, the crates, the foreign functions) |
| J2 | x86-64: its templates and encoder; Windows' region (C.3) and its views (B.7); Windows on arm64 kept compiling; the gates on Windows with the JIT on | M to L | the administrator's Windows machine: a build and suite visit (about two hours) and a readings visit (about three hours), each told a day ahead (D169: an untimed visit whenever the machine is available, the administrator told while it runs; the readings visit on a reserved machine); the Linux machine optional, untimed, for the x86-64 templates' tests | the visits |
| J3 | The ownership test made cheap (a fifth of an attempt's time, WS-J0A), then the `InAttempt` mode compiled (D.3). *Built in four parts*: WS-J3a the test, WS-J3b1 the mode on arm64, WS-J3b2 on x86-64, WS-J3b3 the gates and the readings (`Plain`'s loop inside an attempt in 0.312 of its time with the JIT on before J3b, the compiler 0.529; the notes of each) | L | the release machine; its Windows run within J2's or J5's visit (J3b2's build and suite visit; the x86-64 readings with the JIT on in J5's) | question 3 |
| J4 | Level 0: D.4 (b) recorded with its test, or D.4 (a) | S for (b), M to L for (a) | the release machine | question 3 |
| J5 | The default's go/no-go: both release gates with the JIT on, §34.4's baseline with the JIT on and off, the release (a minor version). *The candidate built by slice WS-J5a*: `--jit` on by default under the parallel executor (the reference executor, every command's default executor, still never compiling), C.1's notice where the JIT was asked for or a system refused, `scripts/check.sh`'s interpreter runs under the parallel executor stated `--jit off`, the release gate for 0.8.0 run as it ships with three `--jit off` runs beside, and the cut, version 0.8.0 (its notes below) | M | the release machine; the administrator's Windows machine for its gate (about a day) | question 2; the go/no-go; the release |

*The order* (D164, question 7): T0's slice first, then WS-J0C, then J0's go/no-go (the
administrator's, on E.6's statuses); J1a, J1b, J1c in turn; J2 after J1b, once the templates' shape
is fixed; J3 after J1c; J4 beside J3; J5 last. A release behind the flag after J2 is question 3's
(a). Section 4's tuning steps read after J5.

## Consequences

- Compiled code is a faster way to execute an interpreter frame's instructions, never a frame of its
  own: every invariant of the engine plan's section 3 holds by construction (B), and the interpreter
  can take any process over at any exit, which is also what makes mixed execution, the modes'
  switches and M10's features cheap.
- The gain is bounded by the interpreter's own work per instruction: T1 removes dispatch, decoding
  and the lookup on a hit, and keeps the frame push, the value stack's traffic and the primitives'
  calls. If WS-J0A puts most of the step there, the gain is a later tier's (T2, T3), which
  deoptimises to T1's frames.
- The flag-off build changes: `run_for`'s dispatch, the stacks' type and the frame record's layout
  (B.10), the record larger by more than its new fields since C layouts give up Rust's niche
  packing. E.5's off arm over main's build reads the cost first, and J1's guard rows at two layouts
  read it again.
- Process records change in J1 (the frame record's fields and C layouts, the two stacks' type;
  ADR-003). `unsafe` grows in three places, each decided by D164 and amended into ADR-007 by J1 (J2
  for Windows' functions): a fourth crate opting in, `mt-jit`, with its shims, and a new `unsafe`
  item inside a crate that already opts in, `mt-core`'s stack type, so no fifth crate (question 1);
  and `mt-platform`'s executable memory on both platforms, also ADR-024's (question 5).
- The reference executor, replay, the stage gates' oracle and the image format stay as they are;
  machine code is never saved.
- The collector's share of the time grows as the mutator's shrinks (Context; the engine plan's
  section 5), which J5's §34.4 reading reports.
- Section 4's tuning steps, the Level 0 levers' re-measurement and Level 0 inside transactions read
  after J5 (the roadmap's items 5 to 7).

## Amendments to earlier records (applied by the slices named)

- **ADR-002** (J1): compiled code's inline fast path and its re-execution by exit; B.4's rule for
  removing a check.
- **ADR-003** (J1): the frame record's code field, `Frame` as `#[repr(C)]` with its enums `#[repr(C,
  u8)]`, the two stacks as `mt-core`'s type, the generation counter beside the frame stack's header
  (B.10).
- **ADR-007** (J1, J2): `mt-jit`, a fourth crate that may hold `unsafe`, with its shims; `mt-core`'s
  new `unsafe`, the stack type; `mt-platform`'s executable-memory functions (C.4).
- **ADR-011** (J1): `--reference` runs no compiled code; `--jit on` beside it a usage error.
- **ADR-015** (J1): the hand-over row H11, compiled code's publication (B.6); §5 item 3's "future
  inline caches or JIT code" as built — write-once code, inline caches per worker.
- **ADR-033** (J1): B.9 as built — `emit_ref_store`, the bypass test and the region verifier's write
  guard with the JIT on; H.7's facts as taken (B.7).
- **ADR-034** (J1): A.5's note — the JIT's tables as an implementor of `Roots`, no reference in
  code.
- **ADR-024** (J2): Windows' executable memory (C.3) and the views (B.7).
- **ADR-003** (J3): the code field's bit 31, the compiled code's mode (slice WS-J3b1).
- **ADR-019** (J3): B.10 and C.3 in compiled code; B.8 (a label's open chunk kept across its detach
  on its worker) and C.2 (the ownership test's hint and halving), slice WS-J3a; C.2's touching
  ranges joined, so that the hint's range is compiled code's window (slice WS-J3b1).
- **ADR-020** (J3): A.5, its labels continuing their chunks across a detach (slice WS-J3a).
- **ADR-022, ADR-028** (J4): D.4's decision.
- **ADR-011, ADR-018, ADR-020** (WS-J6): A.2's quantum and G.4's one inline quantum of a claimed
  invocation outside an attempt, `JIT_QUANTUM_SCALE` times the scheduler's steps under the JIT,
  the run-on bound unchanged in steps; E.3's doom poll a scheduler's quantum apart as before (B.3
  as amended).
- **ADR-011, ADR-018, ADR-020** (WS-J6b): the scaled quantum inside an attempt too, as sub-quanta
  of the scheduler's steps, each polling a family member's doom and turn at its `run_for`'s
  entry; the run-on bound counts a sub-quantum as 1 (B.3 as amended).
- **The engine plan and the roadmap** (this slice): J0's row and item 4, J0 under way.

## Questions for the administrator (item 7; decided on 2026-12-01 by D164)

The administrator, 2026-12-01 about 11:20, shown the record after its review and re-check with
WS-J0A's numbers, chose the recommended option of every question (D164). The options stay as they
were put, the record of what was weighed; the text they settle follows the decisions.
1. **The code generator, and the crate that holds the generated code's `unsafe`** (A.2, B.10).
   - (a) G1: hand-written templates per architecture through an encoder in the repository, no
     dependency; a fourth crate, `mt-jit`, opting into `unsafe`, and the stacks' type as a new
     `unsafe` item in `mt-core`, which already opts in (B.10; ADR-007's list amended for both).
   - (b) G2: copy-and-patch, with stencils a compiler toolchain makes at build time or a tool makes
     for the repository to keep.
   - (c) G3: Cranelift, a normal dependency of a runtime crate with its own dependencies (about
     thirteen direct, `windows-sys` among them), the first in the runtime.
   - (d) G4: dynasm-rs, a build-time macro and a runtime, MPL-2.0.
   - *Recommendation: (a).* T1's value lies in its exits, its helpers' calling convention and its
     store-site helper, which stay the project's own; the runtime stays std only, as every runtime
     crate is today. Cranelift is the candidate for an optimising tier, decided with it.
   - *Decided 2026-12-01 by D164*: (a), G1 with `mt-jit` and `mt-core`'s new `unsafe` item, ADR-007
     to be amended by J1, as recommended.
2. **Whether the JIT is ever on by default** (F's J5).
   - (a) Never: an option for good, off by default.
   - (b) On by default once J5's go/no-go reads both release gates and §34.4's baseline with it on,
     `--jit off` the opt-out, as stage C's region was switched on (D136).
   - (c) On by default on macOS alone.
   - *Recommendation: (b).* The JIT is worth its code only if most programs run it; J5's gates and
     baseline are the evidence, and the opt-out keeps the interpreter one flag away.
   - *Decided 2026-12-01 by D164*: (b), on by default once J5's gates and baseline pass with it on,
     `--jit off` the opt-out, as recommended. *Amended 2026-12-06 by D172* (J5's go/no-go): on by
     default, the §34.4 checks binding with the JIT off and the JIT-on readings recorded beside them
     (the notes of slice WS-J5c). *Amended 2026-12-22 by D206 and D208*: from 0.9 on the checks bind
     with the JIT on, D38's at 2.5× in the 0.9 series too (the notes of slice WS-R090).
3. **Which modes it must cover before a release** (D).
   - (a) `Plain` alone for a release behind the flag (after J2, a preview); transactions (J3) before
     the default is switched on; Level 0 left interpreted (D.4 (b)).
   - (b) `Plain` and transactions before any release.
   - (c) Every mode, Level 0's included, before any release.
   - *Recommendation: (a).* WS-J0A puts an attempt's step at 28 to 29 % above a plain one, a fifth
     of it the ownership test, with a zero-floor bound of 4.1× there, so J3's gain rests on that
     test first; how much of real programs' time runs inside attempts is not read, and if it proves
     large J3 moves before the first release. Restricted Level 0 costs 2 to 6 % a step with the
     division unchanged; both Level 0 flags are off by default and their levers wait for a larger
     corpus (D79, D81).
   - *Decided 2026-12-01 by D164*: (a), `Plain` first, J3 before the default is switched on, Level 0
     interpreted, as recommended.
4. **Whether M10 interleaves** (B.1).
   - (a) M10 after the JIT's first release, the engine plan's order (its section 5).
   - (b) M10's debugger and `become:` interleaved before J3, so that the JIT is built against them.
   - (c) M10 first.
   - *Recommendation: (a).* With T1 every compiled safepoint is an interpreter frame, so M10's
     features need of the JIT only what B.1 states: a `become:` drops the inline caches in its stop,
     an edit is a new method under a new epoch, a persisted image holds no machine code. Nothing in
     M10 changes T1's design, and M10's parcels bring the larger corpus J5 and the levers want.
   - *Decided 2026-12-01 by D164*: (a), M10 after the JIT's first release, as recommended.
5. **Executable memory while the archives are unsigned, and its foreign functions** (C).
   - (a) C as designed: on macOS `MAP_JIT` with the per-thread switch in the linker-signed binary,
     no hardened runtime and no entitlement; on Windows dual mapping, a section backed by the paging
     file with one writable and one executable view, the protection change its fallback; one region;
     the JIT off with one notice where a system refuses (ACG, a hardened runtime without the
     entitlement); C.4's foreign functions in `mt-platform`. Windows' facts are read (WS-J0W), the
     Mac's checks run with the spike (C.5).
   - (b) As (a), with the protection change on Windows in place of dual mapping: two foreign
     functions fewer (`VirtualProtect` and `FlushInstructionCache` beside D52's), at about 2 µs a
     patch, 6 µs with busy threads, and a page never written once it is executable.
   - (c) Pages writable and executable at once: rejected (W^X; the engine plan's section 3).
   - (d) Signing: a Developer ID with the hardened runtime, the `allow-jit` entitlement and
     notarisation on macOS, Authenticode on Windows — a reversal of D37 and D52, and not needed: no
     signing, entitlement or setting is asked by either system for this (C.2, C.3).
   - *Recommendation: (a).* It keeps W^X at every address on both systems at the lowest price per
     patch, and C.1's one region keeps (d) open without a change of design.
   - *Decided 2026-12-01 by D164*: (a), executable memory as C designs it, as recommended.
6. **The go/no-go's thresholds** (E.6, E.7).
   - (a) As fixed in E.6: go at r(`Plain`), r(`loop`) and r(`send`) at most 0.50 and r(`block`) at
     most 0.80, with no row above 1.05; marginal up to 0.67; E.7's stop rules on WS-J0A's zero-floor
     bounds.
   - (b) Stricter: r(`Plain`) at most 0.33, the engine plan's illustration of three times.
   - (c) Looser: r(`Plain`) at most 0.80 with no harm.
   - *Recommendation: (a)*, for E.6's reasons; whichever is chosen, it is fixed before the spike's
     numbers.
   - *Decided 2026-12-01 by D164*: (a), the thresholds as E.6 and E.7 fix them, as recommended.
7. **A cheaper interpreter step first (T0)?** (A.1; the review's finding 10.)
   - (a) No: the spike and J1 as planned; the interpreter keeps its step.
   - (b) T0 first, bounded to two fixes of what WS-J0A locates: the frame's bytecodes located once
     per activation instead of at every step (fetch, 14.3 % of `Plain`'s time by inline frames, 12.7
     % by function alone) and the decode inlined or driven by a table (27.9 %), in the shipped
     interpreter, kept by its rows at two layouts; then the spike measured against it (E.5's faster
     arm), E.6's thresholds unchanged and E.7 read again. Threaded dispatch and superinstructions
     not before the spike.
   - (c) Both side by side: the same two fixes as a prototype on a branch that never merges, read
     beside the spike as E.5's fourth arm, the go/no-go choosing among T0 alone, T0 then T1, or T1.
   - *Recommendation: (b).* Fetching and decoding are about 41 % of `Plain`'s time (40.7 % by
     function alone, 42.2 % by inline frames) and 36 to 39 % of the two programs' (Context), in two
     places the section locates — a decode out of line, the bytecodes object located again at every
     step — and the interpreter itself could fix. Those fixes help every mode — attempts, Level 0,
     the reference executor and the oracle's own runs —, on both platforms at once, with no `unsafe`
     and no executable memory, and they belong in the interpreter whatever J0 decides, so a
     prototype that never merges, (c), would be built twice. With them in, the spike is judged
     against the interpreter that would ship beside it, the honest denominator: T1 is credited only
     with what T0 does not reach. The price is one slice of size S to M before the spike, and a
     ratio for T1 less flattering by design. If dispatch still dominates after the two fixes,
     threaded dispatch and superinstructions are a later bounded look (D75), not a precondition.
   - *Decided 2026-12-01 by D164*: (b), T0 first, as recommended.
8. **The spike's holds if the release machine does not reach quiet** (E.8).
   - (a) D55's rule alone (60 s below 5 %), waiting night after night if need be.
   - (b) D55's rule first; after 30 minutes of waiting in a booked slot, D150's form — start and
     settle below 10 %, a run read at 5 % or more marked and repeated once, the load recorded
     through the hold —, the readings carrying that caveat, as WS-J0A's do.
   - (c) D150's form from the start.
   - *Recommendation: (b).* E.6's ratios are taken within one session, the arms alternating run by
     run, so a steady background load falls on every arm alike; the night of 2026-12-01 never
     reached 5 % (WS-J0A waited 57 minutes, then measured at 4 to 9 %), and (b) keeps the stricter
     rule wherever the machine allows it. Approving WS-J0A's use of D150's form is the same
     decision.
   - *Decided 2026-12-01 by D164*: (b), D55's rule first and D150's form after 30 minutes in a
     booked slot, which approves WS-J0A's holds of the night of 2026-12-01, as recommended.

## What the record does not settle

- The trigger, the code's budget and polymorphic inline caches: J1's, by its readings and WS-J0A's
  simulated hit rates.
- T2 and T3, and the generator of T3: after J5's readings.
- The frozen region's addresses embedded in code (B.7), the method cache kept across collections for
  the region's entries (B.6) and the barrier's removal (B.4): levers after J1, each bounded (D75).
- An image format carrying the region as a segment (ADR-033 H.2): not J0's.
- `char_at`'s O(index) scan behind `String >> at:` (30 % of the ten heaviest tests) and a `Float`'s
  completion through big integers (half the `Float` row): defects WS-J0A found, each a fix of its
  own outside the JIT. The scan was removed for completed Strings by WS-K54; WS-K59 (2026-12-02)
  found it none of the ten tests' time since, their zero-floor bound about 6.4× on its samples
  (derived, `RESULTS.md`).
- A JIT for Linux: nothing ships for Linux. (Slice WS-JL built it on 2027-01-01 for 0.12: C.6.)

## Review findings and their resolution (2026-12-01)

An independent design review of the first draft found one blocker and nine findings to fix, all
text; each is resolved in the record as follows.

1. *Blocker: the way back into compiled code was never defined* — compiled code entered only at a
   quantum's start, so that after `^ e`, an uncompiled callee, a primitive's native frame or a
   barrier's miss the caller would run interpreted for the rest of its quantum, and the spike's
   rows, which never exit, would not carry over. Resolved: `run_jit`, chosen once per quantum, with
   entry points at 0, loop heads, polls and continuations, an entry table per method and the price
   of an exit and its re-entry (B.1); the spike measures a row that exits and re-enters every
   iteration and the price of the pair under the exit stress (E.1, E.3, E.5, E.6).
2. *E.7's stop rule read a modelled floor and let micro-rows decide*: it reads the zero-floor bound,
   and the corpus's bound under 1.5 caps the status at marginal (E.7 (i), (ii)).
3. *E.5's denominator was the spike's own interpreter*: main's build is a third arm, and r divides
   by the faster (E.5).
4. *B.6's `isb` left a gap at an inline cache's fill mid-quantum*: every path that takes code from
   the code table compares generations, the fill among them (B.6).
5. *"H9" collided with ADR-020's H9 and ADR-022's H10*: the row is H11 (B.6, the amendments).
6. *`MapViewOfFile3` is `kernelbase`'s*: C.3 and C.4 name `MapViewOfFileEx`, `kernel32`'s, which the
   probe passed with.
7. *`#[repr(C)]` on `Frame` was not enough*: B.10 states the stacks' layout (`mt-core`'s type), the
   enums' (`#[repr(C, u8)]`), `push_frame`'s stamps and `return_value`'s pruning, the raw pointers
   to the other fields, and where the `unsafe` lives (`mt-jit`'s shims over a safe trait that
   `mt-interp` implements).
8. *A send's resolution and `yield_requested`*: the inline cache records the resolution, a marker
   method exits so that the interpreter stamps its marker, and every primitive's helper call is
   followed by the test of `yield_requested` (B.1, A.5).
9. *Code reclamation*: the region is flushed whole in a stop when full, tested under a small budget
   (A.4; B.10's flush count).
10. *A missing question, T0 first*: question 7, its recommendation settled after WS-J0A's numbers
    (2026-12-01): (b), T0's two named fixes first.

The nits: B.4's argument covers every safepoint between two checks, GC points and helper calls among
them; B.1 defines an exit apart from a helper call; B.3 no longer calls the step count exact (the
interpreter counts a retried instruction twice); A.2's golden encodings are checked by a tool
against the system's disassembler; F sizes J1a, J1b and J1c apart; the short lines are reflowed.

## Sources (read on 2026-12-01)

Apple:

- Porting just-in-time compilers to Apple silicon:
  <https://developer.apple.com/documentation/apple-silicon/porting-just-in-time-compilers-to-apple-silicon>
- `pthread_jit_write_protect_np(3)`, as published from Xcode's manual pages:
  <https://keith.github.io/xcode-man-pages/pthread_jit_write_protect_np.3.html>

Microsoft:

- `FlushInstructionCache`:
  <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-flushinstructioncache>
- `PROCESS_MITIGATION_DYNAMIC_CODE_POLICY`:
  <https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-process_mitigation_dynamic_code_policy>
- Control Flow Guard: <https://learn.microsoft.com/en-us/windows/win32/secbp/control-flow-guard>

Rust and crates:

- rustc's code generation options (`control-flow-guard`):
  <https://doc.rust-lang.org/rustc/codegen-options/index.html>
- `cranelift-jit` 0.138.0 and its dependencies: <https://crates.io/crates/cranelift-jit>
- `dynasmrt` 5.1.0: <https://crates.io/crates/dynasmrt>

Other systems:

- V8's Sparkplug: <https://v8.dev/blog/sparkplug>
- PEP 744, JIT compilation (CPython): <https://peps.python.org/pep-0744/>
- L. Peter Deutsch and Allan M. Schiffman, "Efficient Implementation of the Smalltalk-80 System",
  POPL 1984 (cited from the literature, not read on that day).

## Implementation notes (slice WS-T0: T0 built, 2026-12-01)

Question 7 (b) as decided (D164 (7)): the two fixes are in the shipped interpreter — the frame's
bytecodes read at the place its worker last located them (`fetch::CodePlaces`, valid until the
next round of the handshake) and the decode inlined (`Instruction::decode_inline`) —, behaviour,
step counts and every layout unchanged ([ADR-005](ADR-005-bytecode-and-image-format.md)'s
amendment of slice WS-T0). Their readings, `crates/mt-conformance/benches/RESULTS.md`, "T0: the
interpreter's fetch and decode (WS-T0)": on the release machine `Plain` takes 0.70 of main's time
(a step 14.7 ns where it was 21.0), the compiler 0.74, json 0.72, `loop` 0.62, at both layouts;
on the administrator's Windows machine 0.83, 0.83, 0.80 and 0.75; the reference suite's ten
heaviest tests 0.73 on the release machine; no row slower than its base.

- **E.5's faster arm** is this interpreter: the spike's off arm and main's release build are
  T0's, so r(row) credits T1 only with what T0 does not reach.
- **E.7 read again**, as written there: the kept time is unchanged, so each zero-floor bound falls
  by T0's own saving — `Plain`'s from 20.5× to about 14.4× at L0 (19.5× to about 13.8× at L1),
  still far above 2.0: the spike is built. WS-J0C restates the bounds on its own readings.
- **Not done in T0** (A.1): threaded dispatch, superinstructions, the frame record not copied;
  dispatch's remaining share is J0C's denominator and, if the spike reads marginal or no-go, a
  later bounded look (D75).

## Implementation notes (slice WS-J0C: the spike, 2026-12-02)

The spike of E, built on the branch `ws-j0c` from main e7575b2a (it never merges; what merges is
these notes and `RESULTS.md`'s section "J0C: the JIT's spike (WS-J0C)"). `crates/mt-jit` holds
every `unsafe` block of it, each with its `// SAFETY:` comment, and is compiled into `mt-interp`
and `manytalk` only with the measuring feature `jit-spike`, which no shipped build has
(`cargo build --release` without it builds what main's does: the workspace's default members leave
`mt-jit` out). `MANYTALK_JIT_SPIKE=1` turns it on, `stress` adds B.1's exit stress; unset, the
same binary runs the interpreter with the feature's frame record (E.5's off arm). No dependency.

**What it compiles (E.1).** arm64, the `Plain` mode, every method and block at its first
activation (`run_jit`'s look or an inline cache's fill), each instruction in one of three forms:

- compiled in full: the temporaries (the value stack's slot, or the materialised `Context`'s after
  a `createBlock` or `thisContext`), the receiver's variables and `pushGlobal`'s sealed binding
  through ADR-002's dispatch inline (B.4), `pushOuterTemporary`, the literals and constants,
  `send` and `sendSpecial` through monomorphic inline caches (the SmallInteger and identity fast
  paths inline, every other `sendSpecial` a compiled send through its own cache), the jumps, the
  local returns, `pop` and `dup`;
- by a helper call: `createBlock` (the interpreter's `create_block`, a GC point) and every
  primitive a cache resolves to (through the registry, then `yield_requested` tested);
- left to the interpreter (an exit, the instruction executed there, compiled code entered again at
  the next entry point): `pushThisContext`, the outer stores, `storeGlobal` and
  `popStoreGlobal`, `superSend`, `returnNonLocal`, `createBlock` with copied values.

The eight `interp` rows exit only where a quantum's budget ends (and some twenty times at
start-up); the `block` row once an iteration, after `value:`'s primitive pushes the block's frame,
the return then linked to the caller's continuation (E.1).

**What it includes (E.3)**, each with its place in the code:

- Interpreter-shaped frames and value stack: compiled code reads and writes `Process.frames`'
  records and `Process.stack`'s slots where the interpreter does; a compiled send's callee pushes
  its frame record whole as `Frame::new` and `push_frame` make it — the process's generation
  counter advanced and stamped, its attempt epoch copied — with B.10's code field (the code-table
  index, the native continuation and the `pc` it belongs to); `Frame` is `#[repr(C)]`, its enums
  `#[repr(C, u8)]`, in the feature's build.
- `run_jit`, chosen once per quantum in `run_for` (one test of the session's flag), with entry
  points at 0, at every backward jump's target, at every poll's own `pc` and after every send and
  every instruction left to the interpreter, each method's entries a sorted table; the exits by
  cause (`mt_jit::EXIT_*`), the re-entry at the next entry point, the exit stress.
- The polls at every send, `sendSpecial` and backward jump: the step count charged per straight
  run (and given back where the instruction exits), the quantum's budget tested, the worker's
  attention word, the mask depth then the request word (B.3).
- ADR-002's check inline at every instance-variable access and `pushGlobal` (the reference, the
  format, the size, the tag, the process's tag set: two loads and a compare), its misses exiting
  to the interpreter, which refills and executes the instruction again; every store a plain store
  with the store site's empty body (B.5).
- Inline caches stamped with the code epoch, compared at every hit, their resolution recorded (a
  body's send entry, or a primitive); the code table's oops in a traced table of the interpreter
  (`jit_oops`, two per entry), the constants (`nil`, `true`, `false`) refreshed from the
  interpreter's traced fields after every helper call; no oop in machine code, none in a register
  across a helper call or an exit (B.2).
- `locate`'s computation over the space table (base, the space by the offset's bits 42 and 43,
  the index under the space's bump pointer) with its two checks, a failure a fatal exit (B.7).
- W^X: one `MAP_JIT` region per worker (E.4: no code shared), written with the thread's switch off
  and made coherent with `sys_icache_invalidate` before it runs (C.2).

**Deviations, recorded.**

- The two stacks stay `Vec`s (B.10 has `mt-core`'s stack type with a `#[repr(C)]` header): the
  brief keeps `unsafe` in `mt-jit` alone, so compiled code is lent their raw parts at each entry
  and after each helper call, and `mt-jit` sets their lengths back at each exit and before each
  helper call — the same loads and stores the header would cost.
- A compiled return exits whenever the process's handler list is not empty (B.1's rule), as built.
- The space table, the constants and the process's addresses are copied into the context after
  every helper call rather than read in place: a cost J1 may avoid, which makes the ratio no
  smaller.
- Outer-context reads are compiled as the interpreter makes them (`rt_slot`: a `Context` is the
  runtime's, its slots read without the ownership check), through `locate`.
- The code table holds its methods strongly (B.2 has them weak): the spike frees no code (E.4).
- Two of B's checks are left out, each at most a load and a compare a return or a re-entry, a
  few per cent at most where returns dominate (found by the independent review): the code field
  carries no flush count, so a compiled return compares only the continuation's `pc` (B.10); and
  a cache's lookup and fill neither compare the code's generation nor issue B.6's `isb` (the
  spike never frees or rewrites code, E.4). J1b adds both.

**The probe (C.5), the release machine** (2026-12-02 02:37 to 03:07, item 8 in hold H1 at 05:26;
a program of the standard library alone):

1. `codesign -dv`: the 0.7.0 archive's binary (of 649ec2cf) and the spike's cargo release build
   read `flags=0x20002(adhoc,linker-signed)`, no hardened-runtime flag, no entitlements, no team.
2. `mmap` of 64 MiB, readable, writable and executable with `MAP_JIT`, succeeds;
   `pthread_jit_write_protect_supported_np` answers 1; `mov w0, #42; ret` written with the switch
   off, the switch on, `sys_icache_invalidate`: the call answers 42.
3. A second thread calling that function in a loop (302 M calls) while the first held the region
   writable and wrote a second function further on (9.7 M writes): neither faulted.
4. Refused, each in a child process: a store into the region with the thread's protection on
   (`SIGBUS`); a readable, writable and executable `mmap` without `MAP_JIT` (`EACCES`, 13).
5. Recorded, not used: `mprotect` to read-execute on an ordinary anonymous mapping is accepted,
   and the call runs (answers 42).
6. A copy re-signed `codesign -s - -f -o runtime`: `MAP_JIT` refused (`EINVAL`, 22); a copy
   re-signed so with an entitlements file holding `allow-jit`: accepted under the ad-hoc
   signature, the call answers 42 (question 5's (d): the entitlement works without an identity).
7. Read without launching (a copy of the 0.7.0 binary with a `com.apple.quarantine` attribute):
   `spctl --assess --type execute` answers "rejected" (as for the unquarantined original);
   `syspolicy_check distribution` reports "Adhoc Signed App" (a warning) and "Notary Ticket
   Missing" (fatal). No quarantined copy was launched: that waits for the administrator's word.
8. A pair of switches (off, on): 21.2 ns, the median of a million (in batches of a hundred);
   `sys_icache_invalidate` 416 ns for 4 KiB and 2 875 ns for 64 KiB, medians of 10 000 (hold H1,
   D150's caveat).

**E.6's table and status** (`RESULTS.md`, "J0C: the JIT's spike (WS-J0C)": two holds of 21
minutes, L0 and L1, three arms — the spike's binary with the JIT on and off, main's release build
of e7575b2a —, medians of five; D55's rule met at each start, the load through each hold a median
of 6 %, so every reading carries D150's caveat):

| row | r at L0 | r at L1 | r | threshold |
|---|---:|---:|---:|---|
| `Plain` | 0.172 | 0.173 | **0.173** | go ≤ 0.50 |
| `loop` | 0.086 | 0.086 | **0.086** | go ≤ 0.50 |
| `send` | 0.067 | 0.065 | **0.067** | go ≤ 0.50 |
| `block` | 0.452 | 0.451 | **0.452** | go ≤ 0.80 |
| `SmallInteger` | 0.098 | 0.098 | 0.098 | ≤ 1.05 |
| `Float` | 0.655 | 0.667 | 0.667 | ≤ 1.05 |
| `object` | 0.384 | 0.380 | 0.384 | ≤ 1.05 |
| `Array` | 0.287 | 0.310 | 0.310 | ≤ 1.05 |
| `garbage` | 0.831 | 0.846 | 0.846 | ≤ 1.05 |

**E.6 gives: go** — every criterion met, E.7 allowing it, correctness as reported below; the
go/no-go is the administrator's. The spike's off arm over main's build (the first reading of J1's
flag-off cost, B.9): 0.985 to 1.040 at L0, 0.991 to 1.027 at L1, medians 1.013 and 1.011.

**E.7 restated** on the slice's readings (the kept time unchanged since WS-J0A): `Plain` 2 050 ms
on main's build, 14.5 ns a step, **13.9×** at both layouts (above 2.0: the go allowed); the
reference suite's ten heaviest tests 12.87 s and 12.90 s, **2.03×** at both layouts (above 1.5: no
cap).

**The exit's price** (the eight rows under the exit stress, paired with the JIT on in the same
hold, over the exits the spike counted): **17 to 24 ns an exit and its re-entry** (19 ns on `loop`,
24 ns on `Plain`, at both layouts), about one and a half of T0's steps.

**Correctness** (the image suite, 2 139 tests, against `--reference` through `level0_diff.py
results`' pairing): under the exit stress every outcome the oracle's; with the JIT on (and again
under `MANYTALK_GC_STRESS=10000`) one difference, reported and found the test's, not the spike's:
`CapturePlanTest>>testIndependentOperationsTakeSnapshotEntriesOnly` compares the session's ledger
count across its body, which earlier tests' children settling on the parallel executor change; it
passes alone in every setting, and on one worker over a selection of Kernel-Tests the interpreter
fails it where the JIT, the exit stress and the reference executor pass.

**Read beside**: compile time 6.3 µs a method and 141 ns a byte of bytecode (the suite's 15 555
methods and blocks in 98.7 ms); 96 bytes of code a byte of bytecode; the rows not read at 15
workers.

**The independent review** (2026-12-02, before the go/no-go went to the administrator): every r
recomputed from the holds' raw records matches to three decimals, the first tries alone or the
unmarked runs alone moving an r by 0.02 at most; the arms are E.5's, each tree a `git archive` of
its commit; E.3's costs each found in the code, with the two checks above left out; the step
counts identical with the JIT off, on and under the stress. Its one caution: the timed doits check
their results only in part, `Plain`'s not at all, as on main; the review's untimed runs found the
nine rows' answers identical in the three settings. J1c's differential checks `Plain`'s final
state (`RESULTS.md`'s section has the details).

## Implementation notes (slice WS-J1a: the JIT's first part, 2026-12-02)

F's J1a, built on the branch `ws-j1a` from main 39d42f89 after J0's go (the administrator,
2026-12-02 09:25: "please go now for the JIT", D167), porting what fitted of WS-J0C's spike and
none of its shortcuts. Behind `--jit on|off` (off by default) and `MANYTALK_JIT`, on `run`, `test`,
`serve`, `mcp` and `verify --fixpoint`; `on` needs the parallel executor (B.8, ADR-011's
amendment: with the reference executor, the default or `--reference`, a usage error, and
`MANYTALK_JIT=on` ignored there). The `Plain` mode alone (D.1); arm64 on macOS alone, elsewhere the
session runs interpreted with one notice (C.1). The documents: `docs/use/cli.md` ("The JIT"), the
amendments of ADR-002, ADR-003, ADR-007, ADR-011, ADR-033 and ADR-034 this slice owns; ADR-015's
H11 waits for slice J1b, since no code crosses workers here.

**What compiles, what exits** (A.5 as J1a builds it, `mt_jit`'s `compile`):

- *compiled*: the temporaries (the value stack's slot, or the materialised `Context`'s through
  `rt_slot`'s check, a completed value refused for a store), the receiver's variables and
  `pushGlobal`'s sealed binding through B.4's check inline, `pushLiteral` (the index checked at
  compile time, the method's size again at run time), `pushOuterTemporary` (`outer_context`'s walk,
  `rt_slot`'s check at each step), `pushSelf`, `pushNil`, `pushTrue`, `pushFalse`, `pop`, `dup`,
  the jumps (a non-Boolean exits), `jumpBackward` with its poll, and `sendSpecial` with its poll:
  `+`, `-`, `*`, `/`, `//`, `\\`, the comparisons with their overflow tests, `==` and `~~`, as the
  interpreter's `special_fast_path` computes them (tested against it value by value);
- *by a helper call*: `createBlock` without copied values — the interpreter's `create_block` through
  the safe trait `mt_jit::Runtime`, a point at which a collection may run;
- *left to the interpreter* (an exit, the instruction executed there, compiled code entered again at
  the next entry point): **every `send`, `superSend` and return** — the part's defining limit, J1b's
  —, `pushThisContext`, the outer and global stores, `createBlock` with copied values, an index the
  method does not have, and unreached code.

Entry points (B.1): `pc` 0, every backward jump's target, every poll's own `pc` (`jumpBackward`,
`sendSpecial`), and the `pc` after every send, every instruction left to the interpreter and every
conditional jump (where `mustBeBoolean`'s send comes back), each with the operand depth the code's
static analysis gives there; a method whose depths disagree where paths meet is refused and runs
interpreted.

**B's mechanisms as built.**

- *B.1*: `run_for` runs a `Plain` quantum in `run_jit` while the session's flag is on (one relaxed
  load per quantum beside `World::level0`'s); at each turn the top frame's code field, else the code
  table by identity hash, compiled at the first activation, its entry point at the frame's `pc`,
  else one interpreter step. **The exit stress** (`MANYTALK_JIT_STRESS=exit`, a session setting)
  exits at every entry point once before it runs, `run_jit` entering again past that exit: a
  superset of B.1's "every poll and every continuation", since in J1a every continuation is an entry
  point.
- *B.2*: no oop in machine code; `nil`, `true` and `false` and the heap's view in a context taken
  again at every entry and after every helper call; no oop in a register across the helper call or
  an exit; the code table's methods and blocks in the worker interpreter's roots
  (`Interpreter::jit_methods`), held strongly in J1a (below).
- *B.3*: the poll at every `jumpBackward` and `sendSpecial` — the budget, the worker's attention
  word, then the mask depth and the request word, `accept`'s order —; each straight-line run charged
  at its end and its exits giving back what the interpreter executes again, so that a process
  counts the interpreter's steps (`mt-interp`'s `tests/jit.rs`: equal with the JIT off, on and
  under the stress at quanta of 7, 997 and 100 000; the integrator's note on TESSERA's per-attempt
  budget needs nothing more); a compiled loop without sends cancelled while unmasked, not while
  masked (the same test file).
- *B.4*: ADR-002's dispatch inline (that record's amendment), the decode's masks and shifts from
  `mt-core`'s constants (made public for it: `Header0::FORMAT_SHIFT` and its kin,
  `Header1::TAG_SHIFT`), so that a header change — TESSERA's stand-in bit among them — changes the
  compiled check with it; no check removed.
- *B.5*: `emit_ref_store`, the plain store with the no-op site's empty body; in the test builds that
  observe every store (`mt_heap::STORE_SITE_OBSERVED`: `barrier-verify`, `frozen-verify`) no
  compiled store at all, the instruction exiting to the interpreter's `set_slot` (ADR-033's
  amendment).
- *B.6*: nothing goes stale in J1a: no inline cache exists and every send is the interpreter's, so
  an edit takes effect at the next send as it does interpreted; compiled code is never wrong (a
  method's bytecodes never change). B.6's tests come with J1b's caches.
- *B.7*: `locate` over the heap's space table (`mt_heap::JitView`: the base, each space's words and
  bump pointer) with both checks, a failure the fatal error the interpreter's `locate` makes.
- *B.8*: the reference executor never compiles: a worker of it makes no JIT whatever the session
  says (`mt-interp`'s `tests/jit.rs`).
- *B.10*: `mt_core::Stack` with its `#[repr(C)]` header for both stacks, the generation counter
  beside the frames' header (`FrameStack`), `Frame` `#[repr(C)]` (160 bytes) with the code field
  (`jit_index`, `jit_flush`, `jit_cont_pc`, `jit_cont`), `FrameKind` and `Marker` `#[repr(C, u8)]`
  (ADR-003's amendment). Compiled code writes the value stack's length into its header at every exit
  and before the helper call and reads it again after. **Memory safety does not rest on the
  runtime**: `Jit::run` enters only where the top frame is a method or block activation with the
  code's temporaries, at the entry's `pc` with exactly the operand depth the analysis gives there,
  after reserving the room the code's deepest point needs (compiled code checks no capacity);
  compiled code reaches an object's words only through `rt_slot`'s check and below the space's
  allocated top, whatever the word in hand (finding 7 below); after the runtime's `create_block`
  the shim checks that it left the frame and its operands as the contract says,
  reserves the value stack's room again (the runtime may have replaced its storage) and takes the
  process's addresses and the heap's view afresh; the view borrows the heap it names
  (`mt_heap::JitView<'h>`), so a runtime cannot hand over the addresses of a heap it does not hold.
  What a safe runtime can still break is the answers, never memory. C.4's functions behind
  `mt-platform`'s `CodeRegion` (ADR-007's note).

**The `unsafe`, per crate** (each block with its `// SAFETY:` comment): `mt-jit` four blocks and
one `unsafe extern "C" fn` (the entry, the trait object's lifetime, the shim's two), five more in
its tests; `mt-core` six blocks and `Send` and `Sync` in `stack` (one more in a test);
`mt-platform` five blocks in `code_region.rs`. `mt-interp`, `mt-heap`, `mt-process` and `manytalk`
hold none.

**Departures, recorded; each J1b's unless said.**

- *Code per worker* (A.3's P1, not P2): every worker compiles its own code into the session's one
  region (C.1) and runs only what it wrote, so no instruction stream meets code another thread
  wrote: no publication, no H11, no generation compare and no `isb` yet (B.6's, with J1b's shared
  table, as the WS-J0C review's two checks asked; the code field's flush count is in place). The
  code field's `jit_flush` is the table's count, which every table starts at a number no other table
  holds, so a process that moved finds its frames' code stale and is looked up afresh.
- *The code table holds its methods strongly* (B.2 has them weakly) and the region is not flushed
  (A.4): once the region is full the table takes no entry and later methods run interpreted, so the
  strong hold is bounded by the region; the flush, `MANYTALK_JIT_CODE_BUDGET` and the weak hold are
  J1b's.
- *The outer stores and `storeGlobal`* (A.5 compiles the former) stay the interpreter's.
- *A sticky cancellation word* already accepted by its process makes each compiled poll exit (the
  interpreter then delivers nothing): correct, slower, and only while such a process unwinds.
- *`--jit on` with the default executor* is a usage error too: B.8 names `--reference`; the default
  is the same executor, and a flag that silently changed nothing would mislead.

**The independent review of 9b4a8afd** (2026-12-02, 11:27): the `unsafe` inventory as counted, the
`// SAFETY:` comments holding but one; the suite runs reproduced (`--workers 1 --jit on` under the
exit stress, and with `MANYTALK_GC_STRESS=10000`, equal to `--reference`). Its findings and what
became of them:

1. *Must fix, fixed*: the shim checked the frame and the operand count after the runtime's call but
   not the value stack's capacity, and the heap's view (`Copy`) was not tied to the heap: a safe
   runtime that replaced the value stack's storage (a clone's capacity is its length) made compiled
   pushes write past the allocation (the review's safe-code test: `Jit::run`'s assertion, then a
   fault). Now the shim reserves the entry's room again after the call and the view borrows the
   heap (above); `mt-jit`'s test `a_careless_runtime_cannot_make_compiled_code_write_past_the_stack`
   is the review's case, failing without the fix. Off the flag-off path: the shim and the view are
   the JIT's alone.
2. *Should fix, fixed*: `tools/a64_golden_check.py` names the target (`--target=arm64-apple-macos`,
   read alike by every clang) instead of Darwin's `-arch arm64`, asks each assembler for one `ret`
   first and skips with a line where none targets arm64, and calls `llvm-objdump -d` without
   options newer versions alone know.
3. *Recorded*: `tbz` and `tbnz` reach ±32 KiB, so a method whose code puts a stub farther away is
   refused (`CompileError::Unresolved`) and runs interpreted, never miscompiled. J1b takes it if its
   readings show large methods refused (a `tst` with `b.cond`, as the barrier's tests already use).
4. *Recorded*: no entry point follows an instruction that can miss, so after a barrier's miss the
   interpreter runs to the next entry point where B.1 says the next instruction: speed alone. J1b
   takes it with its readings of the exits by cause.
5. *Made structural*: the code table's two halves — the native entries and the runtime's
   `jit_methods` — start empty together (a worker's JIT made afresh clears the methods) and grow
   together in one place, which asserts it; they lined up by push order alone before.
6. *Recorded*: a panic in the shim (its contract check, or the runtime's own) aborts at the
   `extern "C"` boundary, as B.1 says: the helpers never unwind into compiled code.
7. *The re-check of 08811585, must fix, fixed*: `pushLiteral`'s check compared the index with the
   method's SIZE alone, which counts bytes for a byte object, so a frame whose `code` is one (a safe
   caller may build any frame, a safe runtime set any `code`) read past it — the reviewer's
   safe-code case pushed the next object's slot. Now every compiled read and write of an object's
   words, the literals' among them, is `rt_slot`'s check — a reference whose format holds oops,
   without an overflow length, the slot within its size — and, beyond what the interpreter's Rust
   bounds checks give it, every word up to the slot below the space's allocated top (`locate`
   answers the room beside the address), so that a word in hand that is no object's start reads
   nothing past the words allocated, its header claiming any size. `mt-jit`'s test
   `a_literal_of_no_method_is_never_read` is the reviewer's case. JIT-on code alone (a few
   instructions a literal); the measuring arms were rebuilt from the fix.
8. *Recorded*: the golden check's probe assembles `ret`, which is valid x86 too, so it cannot tell
   an assembler that ignores `--target`; no clang does.
9. *The re-check of 19c368c3, must fix, fixed*: a check the shim took on beside the fix of 7 — that
   the runtime left the frame's method (`code`) as it was — aborted the process where a collection
   inside `create_block` moved the method, the frame's traced `code` following it (the reviewer:
   `--workers 1 --jit on --gc-frozen-code off` under `MANYTALK_GC_STRESS=1` or `3`, blocks created
   in a loop; with the frozen code region on, the default, methods never move, which had hidden it).
   Dropped: 7's checks make the memory safe without it. `mt-interp`'s test
   `blocks_created_under_collection_stress_answer_as_the_interpreter` is the reviewer's case, and
   the correctness runs add the image suite at `--gc-frozen-code off` under GC stress.

**For slice J1b** (the integrator's note of 2026-12-02 on TESSERA): in J1a every send is the
interpreter's, so its send path stays authoritative; J1b's inline caches must keep whatever the
interpreter's send does before its lookup — TESSERA's forwarding of a stand-in in `send.rs` among
it —: a cache's resolution never bypasses it.

**Checks** (targeted, the integrator's batch running the full one): `mt-jit` 11 tests (the golden
encodings, 65 forms, matched by `tools/a64_golden_check.py` against the system's assembler; W^X —
a store into the published region faults, in a child process —; the special selectors' templates
against the interpreter's fast path; entry points, depths and refusals; the review's careless
runtime); `mt-core`'s stack 5;
`mt-process`'s layout 3; `mt-platform`'s region; `mt-interp`'s `tests/jit.rs` 4; the CLI's parse.

**The flag-off guard rows** (B.9; `crates/mt-conformance/benches/RESULTS.md`, "J1a: the flag-off
guard rows (WS-J1a)"; the rule written before any number: the `interp` rows, `Plain` and the two
programs, the slice's binary with the JIT off against main's release build of its base, `39d42f89`,
at L0 and L1, medians of five, the arms alternating; a row above 1.03 at both layouts flagged).
Two holds the evening of 2026-12-02, H1 19:48 to 20:05 under the reference executor (D150's form,
after 48 minutes without D55's quiet) and H2 20:18 to 20:43 on one worker (D55's rule), the load a
median of 6 % through both, the slice's arm `628c67a2`: **no row flagged**. With the JIT off the
twenty rows read 0.960 to 1.041 of the base's — the one above 1.03, `Float` at L0 under the
reference executor, reads 0.994 at L1 —, `Plain` 1.010 and 1.013 (reference) and 1.000 and 1.002
(one worker), the programs 0.993 to 1.008: the larger frame record and the stack type cost about 1 %
where they show at all. Beside, the JIT on (one worker): `loop` 0.09 and `SmallInteger` 0.10 of the
base's time, `object` 0.62, `send` 0.77, `Float` 0.83, `Array` 0.87, `Plain` 0.92, `garbage` 0.96 to
0.97, and the two programs slower, the compiler 1.05 to 1.06 and json 1.07 to 1.08 — every send two
exits in J1a; compiled sends and returns are J1b's, and J1c reads the rows again.

**Correctness, the final binary** (`628c67a2`; the image suite, 2 139 tests, against `--reference`
through `level0_diff.py results`): `--workers 1 --jit on`, the same under the exit stress, both
again at `--gc-frozen-code off` with `MANYTALK_GC_STRESS=1000`, and 15 workers with `--jit on` and
under the exit stress: each 2 009 passed, 0 failed, 130 skipped, every outcome the oracle's.

**On the administrator's Windows machine** (slice WS-W4, 2026-12-03 from 00:01 to 04:27;
`crates/mt-conformance/benches/RESULTS.md`, "J1a on the administrator's Windows machine (WS-W4)"):
J1a's first build and run on x86-64, where clippy had been its only check. Correctness on main
`3b1c0109`: the tests of `mt-core`, `mt-platform`, `mt-jit`, `mt-process` and `mt-interp` in release
and debug (400 and 401 passed, none failed; `mt-jit`'s tests that run code are macOS on arm64's, and
`mt-interp`'s `tests/jit.rs` skip themselves where no region is given); the image suite under the
default settings, `--workers 1 --jit on` and `--parallel --jit on` (63 workers), each 2 009 passed,
0 failed, 130 skipped, every outcome the reference executor's; C.1's notice, `manytalk: the JIT is
off: Windows' executable memory comes with slice J2 (ADR-036 C.1)`, once a session, the exit status
unchanged, and B.8's usage error under the reference executor; `cargo build --target
aarch64-pc-windows-msvc -p manytalk` builds. The flag-off guard rows, B.9's rule as WS-J1a applied
it (main `e87ae007` against `3b1c0109`, between them J1a's code alone; L0 and L1; medians of five,
the arms alternating; the reference executor and one worker; the machine's floor rule, in three
holds): **no row flagged**. The forty read 0.972 to 1.040; the two above 1.03 are `Float` at L0
(1.036 and 1.040), which read 0.99 at L1, as on the release machine; `Plain` 0.987 to 1.013; `send`
1.019 to 1.028 and the two programs 1.005 to 1.016, so the larger frame record and the stack type
show in a send and its return by about 2 % on x86-64, below the rule.

## Implementation notes (slice WS-J1b: compiled sends and returns, 2026-12-02)

F's J1b, built on the branch `ws-j1b` from main 3b1c0109 (J1a merged), behind `--jit on|off` as
J1a's, the `Plain` mode alone, arm64 on macOS alone. The documents: `docs/use/cli.md` ("The JIT":
`MANYTALK_JIT_CODE_BUDGET`, `MANYTALK_JIT_STATS`), ADR-015's H11 and §5 item 3 as built, ADR-003's
amendment of the code field's continuation, ADR-007's note of the slice's `unsafe`.

**What compiles, what exits** (A.5 as J1b builds it):

- *compiled since J1b*: `send` and `superSend` — the poll (B.3), then the worker's inline cache of
  the site (below): a hit pushes the callee's frame record in compiled code and jumps to its code at
  `pc` 0; a miss calls the send helper —; `sendSpecial`'s cases without a fast path through the send
  helper (J1a exited there); `returnMethod` and `returnBlock` (below); the outer stores
  `storeOuterTemporary` and `popStoreOuterTemporary` (the outer context's walk, `rt_slot`'s check,
  a completed value refused, the store site's helper; J1a left them to the interpreter);
- *the send helper* (`mt_jit::Runtime::send`, `mt-interp`'s `Interpreter::send_for_jit`): the
  interpreter's own send — `send_prelude`, the method cache's lookup, `doesNotUnderstand:`, a
  primitive by its function, a marker method's activation — then its yield request. Compiled code
  then goes on at the continuation (a primitive answered in place, the frame and its operands
  checked), or enters the code of the one method or block activation the send pushed (a method, a
  block a primitive activated — B.1's "closures' activations": `value` and its kin enter the
  block's compiled code at once —, a marker method such as `ensure:` or `on:do:`), checked as
  `Jit::run` checks an entry and its room reserved, or exits (`reenter`: native frames, a callee
  without code; `result`: a park, an error, a mode switch, a yield);
- *left to the interpreter* (an exit): `pushThisContext`, `returnNonLocal`, `storeGlobal` and
  `popStoreGlobal` (A.5's "always" row), a return that does not link (below), `createBlock` with
  copied values (which the interpreter refuses too, `CopiedValuesUnsupported`: no compiler emits
  it), an index the method does not have, unreached code.

Entry points (B.1) as J1a's, plus every send's own `pc` (its poll) and the `pc` after it (its
continuation), and — the review's finding 4 of J1a, taken — the `pc` after every instruction whose
check can miss, so that compiled code takes over again right after the interpreter executed the
missed instruction. Finding 3, taken: `sendSpecial`'s SmallInteger tests are `tst` with `b.cond`
(±1 MiB) instead of `tbz` (±32 KiB), so no large method is refused for its stubs' distance.

**B's mechanisms as J1b builds them.**

- *Inline caches* (A.3, B.6, B.2): per worker, as data — a `Vec` of 32-byte entries by the site's
  number (the method's first site's number, given by the code table at its compilation, plus the
  site's ordinal) holding the receiver's key (a reference's class index from H0, as `class_of` reads
  it; an immediate's tag with bit 31, a SmallInteger's one tag bit whatever its value's; a constant
  for a super send), the code-table index of the method it resolved to, the code-modification epoch
  it was filled under, the callee code's entry, its temporaries and arguments, and the value stack's
  room its activation needs; never an oop. A hit compares the key and the epoch (a load-acquire, as
  `code_epoch` reads it) and reads the method and its bytecodes from the code table's methods
  (below), refusing a cleared entry. The cache records only what the interpreter's own send resolved
  (the send helper's fill): a compiled method without a primitive or a marker (`Resolved::Body`), a
  receiver `send_prelude` answered cacheable — **the one function the interpreter's send and the
  caches' fill go through** (ADR-036's note "For slice J1b"), where TESSERA's forwarding of a
  stand-in lands once, answering `cacheable: false` for a receiver it acts on; such a receiver's
  header bits are `Header0::SEND_PRELUDE_MASK`'s, which every hit tests (the review of 038eee19,
  item 3).
- *Compiled frames* (B.10): a cache's hit writes the callee's record as `activate_method` and
  `push_frame` do — the generation counter beside the frame stack's header advanced once and
  stamped, never reset, so that a `FrameRef` of a frame gone never names a live one (the
  integrator's note of 2026-12-03: TESSERA's step limit keys its meters on `FrameRef`; tested by
  `mt-interp`'s `a_compiled_push_advances_the_generation_as_an_interpreted_one`, which a push
  without the advance fails),
  the process's attempt epoch copied, the method, bytecodes and receiver, `pc` 0, the base, the
  temporaries, the marker `None`, the code field (the callee's index, the flush count, no
  continuation) — within the frame stack's capacity and the value stack's room it checks (else the
  helper, which grows them in Rust), `nil` in the temporaries beyond the arguments.
- *Compiled returns* (A.5, B.1): linked when the process's handler list is empty, the frame carries
  no marker and its caller is a method or block activation without a marker whose code field is
  current; a materialised frame's `pc` stored into its `Context` first (`return_from_top`'s store,
  a SmallInteger). The continuation is not read from the frame: the caller's record names its send
  site's ordinal (`jit_cont`) and `pc` (`jit_cont_pc`), and the return finds the continuation in
  the returning worker's own table of the caller's code (`ContTable`, by the entry's index), its
  `pc` compared with the caller's, then checks the caller's operands (the length the continuation
  expects) and the room its deepest point needs, stores the value into the receiver's slot, pops the
  frame and jumps. Otherwise the interpreter returns (`step_return`). ADR-003's amendment of the
  slice.
- *Code shared across workers* (A.3's P2, B.6; ADR-015's H11): one code table in the session's
  `Region`; a method is compiled once, under the table's lock, its record (entry points, the sites'
  continuations, its generation) published there and mirrored by each worker's `Jit` when it first
  needs it. The publication is ordered by the lock (B.6 says a release store and an acquire load:
  the lock's release and acquire are those); the region's generation count advances with every
  publication, and a worker executes an `isb` before its first jump into code of a generation newer
  than the one it synchronised at — compared at every quantum's start against the global count and
  at every mirroring of a record —, in the entry trampoline or in the helper trampoline after the
  helper that mirrored it.
- *The code table's methods, held weakly* (B.2): the world's weak array, a runtime-protected object
  of format `Weak` — the method and the bytecodes of entry `k` at slots `2k` and `2k + 1` —, grown
  by doubling outside every attempt's chunks and replaced under the table's lock; the world traces
  the array, not its slots, so the collection's weak pass clears the entry of a method that died and
  its space comes back at the next flush. Compiled code reads the pairs through `Heap::jit_body` (a
  validated borrow of the array's words, taken again at every entry and after every helper call).
- *The flush* (A.4): a compilation that finds the code budget (`MANYTALK_JIT_CODE_BUDGET`, 64 MiB by
  default, 16 KiB at least) or the table's entries full asks for it; the next turn of `run_jit`, on
  whichever worker, flushes in a world stop: the weak array emptied, the table emptied, the flush
  count advanced (every frame's code field and every worker's caches and mirror go stale, each
  worker emptying its own at its next look), and the code's space taken back (`CodeRegion::rewind`,
  an `unsafe fn`). Memory safety does not rest on the stop: the rewind happens only once every
  worker's flag "executing compiled code" reads clear after the flush count advanced (sequentially
  consistent on both sides), and a worker sets its flag before it reads the count, so that it
  neither enters code of an older count (`Jit::run`) nor returns into it from a helper: every helper
  call goes through a helper trampoline in the region's first page, which no flush takes back, and
  which, when the shim saw the count move during the call, restores the entry's stack pointer and
  leaves compiled code without returning into it (`flushed`).
- *The exit stress* keeps B.1's meaning: every entry point — every poll and every continuation after
  a send among them — exits once before it runs, whether reached from `run_jit`, a cache's hit (the
  callee's `pc` 0), the send helper or a linked return.
- *Exits by cause*: J1a's `step_instr` is split by the instruction it leaves (`step_send`,
  `step_return`, `step_nonlocal`, `step_context`, `step_store`), and `reenter` and `flushed` join
  them; `MANYTALK_JIT_STATS` writes the counts as a command returns.

**Departures, recorded.**

- *The publication by a lock* (B.6 names a release store and an acquire load): the record's
  publication and its mirroring take the table's lock, whose release and acquire order them; the
  compiled path never reads the table, only the worker's mirror, caches and continuations.
- *A continuation is an ordinal, not an address* (B.10: "the native continuation"): a frame record
  is the runtime's to write, so a compiled return goes only to an address of its worker's own
  table; the lookup costs a bounds check and two loads.
- *The flush is asked for by a compilation and made at a turn of `run_jit`*, in a stop of its own
  (A.4 says "the next stop"): the turn is outside compiled code, so the stop needs no exit; a
  collection's stop does not flush.

**The `unsafe`, per crate** (each block with its `// SAFETY:` comment; ADR-007's note of the
slice): `mt-jit` seven blocks and three `unsafe fn`s — the entry's two, the shims' common part
(`parts`, two), each shim's one (`helper_create_block`, `helper_send`), the flush's rewind (one) —,
five more in its tests, as J1a's; `mt-platform` `CodeRegion::rewind`, an `unsafe fn` without a
block, and two blocks in its test; `mt-core` as J1a left it. `mt-interp`, `mt-heap`,
`mt-process` and `manytalk` hold none.

**Correctness** (the image suite, 2 139 tests, against `--reference` through `level0_diff.py
results`; the binaries `3161264f` and, for the budget's runs, `4db166e8`, the image built by them):
`--workers 1 --jit on`, the same under the exit stress, both again at `--gc-frozen-code off` with
`MANYTALK_GC_STRESS=1000`, 15 workers with `--jit on` and under the exit stress, and
`MANYTALK_JIT_CODE_BUDGET=4M` on one worker, under the exit stress and on 15 workers (1 083 to
1 226 flushes a run, about 750 000 compilations): each 2 009 passed, 0 failed, 130 skipped,
every outcome the oracle's. Under the smallest budget, `16K` (64 entries), the suite's outcomes
agreed but for 37 tests that passed their 10 s limit (the compiler's parse tests: 54.7 M flushes
and 199 M compilations in 977 s, a working set that never fits); the budget's own tests run doits
under `16K` (`mt-interp`'s `tests/jit.rs`, `manytalk`'s `tests/jit.rs`). Untimed, one worker:
`--jit on` 48 to 66 s against the reference executor's 78 s.

**What the suite's run counts** (`MANYTALK_JIT_STATS`, one worker, the default budget; read beside,
never a criterion): 18 910 methods and blocks compiled, none refused, 117 MB of code — 6.2 KB a
method, the bytecodes' 136 times, so that the suite flushes the 64 MiB region once —, 6.2 M entries
from `run_jit`, 364 M sends through the helper (primitives, the caches' misses, `sendSpecial`'s slow
cases), 68.5 M callees the helper entered directly, 21.4 M inline caches filled; exits by cause:
`budget` 4.36 M, `step_return` 1.39 M, `step_nonlocal` 153 K, `result` 143 K, `step_miss` 104 K,
`reenter` 46 K, `step_context` 8.4 K, `step_poll` 8.3 K, `step_store` 1.1 K. J1c reads the rows with
these beside: the code's size (a send site's inline frame push is the largest template), the
primitives' sends through the full interpreter send, and the monomorphic caches' refills are the
readings' candidates.

**B.6's tests** (`manytalk`'s `tests/jit.rs`, against the reference executor, under `--jit on`, the
exit stress, a `16K` budget and four workers): a method replaced while a compiled loop sends to it
runs from the next send (500 sends of each); a compiled frame of the replaced method finishes in its
code (100, then 0); an epoch advanced on one worker takes effect at another's compiled send (a
future loops on a compiled send until the method answers 2, which the doit's own process installs).
Beside them: sends linked through the caches, a non-local return out of `do:` and across 50
compiled frames, `ensure:` run by it, `ZeroDivide` returned and `Warning` resumed through 30
compiled frames, a compiled caller's context materialised by its callee and written through
(`thisContext sender tempAt:put:`). `mt-interp`'s `tests/jit.rs` adds the doits under the
smallest budget and a process whose worker's JIT is dropped between its quanta — a move to another
worker mid-chain — counting the interpreter's steps; `mt-jit`'s tests a careless runtime's send
(the helper's checks) and the flush's rewind waiting for a worker in compiled code.

**Checks** (targeted, the integrator's batch running the full one): `mt-jit` 14 tests (76 golden
encodings, 11 new — `madd`, `ldar`, `isb`, `cmn`, `mov sp`, the zero register's stores, two
bitmask `orr`s, the indexed store — matched by `tools/a64_golden_check.py`); `mt-core`,
`mt-platform`, `mt-process`, `mt-interp` (its `tests/jit.rs` 8) and the binary's unit tests;
`manytalk`'s `tests/jit.rs` 2; clippy for macOS with the measuring and verifying builds' features
and for both Windows targets, rustdoc for macOS and Windows, fmt, `tools/docs_check.py`,
`tools/cli_doc_check.py`. The branch merged `ws-k60` (the integrator's: the JIT test names an
unhandled exception by its class), its `unhandled` taking J1b's answers too.

**The independent review of 038eee19** (2026-12-03, 00:3x): the `unsafe` inventory as counted; the
reviewer's suite runs equal to the reference executor's (15 workers at a `1M` budget: 23 547
flushes). Its findings and what became of them:

1. *Must fix, fixed*: a run's end was lost after a flush. Another worker's flush while this one
   waited inside the send helper (at an allocation's GC point) made the helper leave compiled code
   with `flushed` even when the send had ended the run, and `run_jit` looked at the frames again,
   dropping the step — `atomic:`'s mode switch (the attempt's body then running as `Plain`, without
   its undo log), a park, an error; the reviewer's 15-worker runs took that path 4 and 7 times. Now
   the helper's abort carries its cause (`result` when the run ended; the helper trampoline takes it
   from `x1`), and `run_jit` returns a kept step after `flushed` and `reenter` alike. `mt-jit`'s
   test `a_send_that_ends_the_run_during_a_flush_still_answers_result` is the reviewer's.
2. *Should fix, fixed*: a safe runtime could make compiled code run flushed code by swapping the JIT
   it is lent (`Runtime::top_entry`) for one of the same region that never followed the flush: the
   entry it answered fitted that JIT's own count. Now every helper leaves compiled code when the JIT
   is no longer of the context's flush count (J1a's rule), whatever the region's count says;
   `a_swapped_jit_cannot_make_compiled_code_run_code_the_flush_took_back` is the reviewer's case.
   And the `isb` record (the generation a JIT's thread synchronised at) is tied to the thread: `Jit`
   is `Send` (an interpreter, which holds it, moves to its worker's thread), so `Jit::run` compares
   a per-thread token and owes a thread it has not run on an `isb`
   (`a_jit_moved_to_another_thread_synchronises_it_afresh`), as does every helper returning into
   compiled code (the re-review of def8e510: a runtime may run the lent JIT on another thread inside
   a helper; `a_helper_returning_into_code_synchronises_its_own_thread`).
3. *Should fix, fixed — made structural* (the integrator's decision): an inline cache's hit compared
   the receiver's class index alone, so a receiver `send_prelude` acts on that keeps an ordinary
   receiver's class index (TESSERA's stand-in) would have hit a cache an ordinary receiver filled.
   `mt-core`'s `Header0::SEND_PRELUDE_MASK` names the receiver's header bits the prelude acts on — 0
   on main —; every compiled hit, a super send's included, tests a reference receiver's H0 against
   it and takes the miss path when a bit is set (the test emitted only while the mask is not 0), and
   `send_prelude` answers such a receiver uncacheable (a test that folds away while the mask is 0,
   reading no header on the flag-off path). **The rule: any receiver property `send_prelude` acts on
   must be a bit of `Header0::SEND_PRELUDE_MASK`**; TESSERA sets it to its stand-in bit at its
   merge.

   *Amended 2026-12-25 (TESSERA, the review before its merge):* a super send tests no receiver. Its
   lookup class is its site's whatever the receiver is, and the prelude acts on none, so its
   resolution is the same for each and may be cached for each; the test cost 20 to 24 instructions.

   *Amended 2026-12-03 (TESSERA, at its merge of main a7221c79; ADR-T01 D.2, T10):* on `TESSERA`
   the mask is `Header0::REMOTE` (bit 6, a single-bit logical immediate, so the hit's test is one
   `tst` and a branch), and `send_prelude` holds the stand-in's check that the interpreter's send
   held: a receiver without a lookup class whose H0 has `REMOTE` gets the stand-ins' protocol
   (`RemoteStandIn`'s own methods) as its class and `remote` in `SendTarget`, so that a miss
   forwards (`remote_forward`) in `send_at` and in `send_for_jit` alike, never
   `doesNotUnderstand:`; a super send's receiver keeps its lookup class and is uncacheable all the
   same. `mt-interp`'s `a_stand_in_never_takes_a_compiled_inline_cache_hit` (`tests/jit.rs`, the
   JIT on and under its stress): a site a resident filled sends a stand-in of its class through
   the helper, which forwards, and a stand-in passing first fills nothing a resident then hits;
   with the mask at 0 it fails (the stand-in ran the resident's method). A super send to a
   stand-in has no source in the image — only the protocol's own methods run with a stand-in as
   receiver, none of them sends to `super`, and no primitive runs a method on an arbitrary
   receiver —, so the super path's test is emitted but not reached (the integrator's review of
   1100e694: the rule's intent).

   *Amended 2026-12-04 (TESSERA, at its merge of main 0a3e638f):* the x86-64 encoder's golden
   listing (slice WS-J2a, `crates/mt-jit/golden/x64.lst`) is written under the branch's mask, so
   on `TESSERA` it holds the hit's test of `REMOTE` (`test …, 64` and a branch to the miss path)
   at each of the listing's three compiled cache hits, which main's listing, written with the mask
   at 0, has not: the file is regenerated on `TESSERA` (`MANYTALK_UPDATE_GOLDEN=1`; 4,489
   instructions, matched by `tools/x64_golden_check.py` against the system's assembler), and main
   takes it with the branch's merge, as it takes the mask.
   *Amended 2026-12-17 (TESSERA, at its merge of main 86601f54):* for the same reason
   `mt-jit`'s `the_off_emission_is_the_emitters_before_the_switch` (ADR-037 F.3, WS-Y2) expects
   the branch's own digests of the off emission under the mask `REMOTE`, and main's under the
   mask 0; with the mask set to 0 for one run the merged emitters gave main's digests.
4. *Notes, fixed*: `CodeRegion::rewind`'s contract named a world stop alone (a deferred rewind runs
   at a lookup or a compilation); the development guide's row of `mt-interp`; two lines over 100
   characters.

**Found by the exits read beside the holds** (2026-12-03, 01:22, before any timed reading): the
`send` row refilled its inline cache at every send — an immediate's key was the word's three low
bits, which for a SmallInteger hold two bits of its value, so consecutive integers keyed four
ways. A SmallInteger keys by its one tag bit since a14a0d93, in compiled code and in
`immediate_key` alike (`every_small_integer_has_one_inline_cache_key`); the row's 4 M fills fell
to 44. The measuring arms were built from that commit.

**The flag-off path changed** in one place: `send.rs`'s `send_at` reads its prelude and its method's
activation through two functions (`send_prelude`, `send_found`), each `#[inline(always)]`, so that
the JIT's send helper goes through the same prelude; the frame, the method cache, `run_for`'s
dispatch and the return are as J1a left them; the re-review of def8e510 found `send_at::<Plain>`
compiled to the same instructions as 038eee19's. The flag-off rows were read in the slice's holds
(B.9), the rule written before any number in the slice's notes.

**The flag-off guard rows and the JIT on** (B.9; `crates/mt-conformance/benches/RESULTS.md`, "J1b:
the guard rows and the JIT on (WS-J1b)"; the rule written before any number: J1a's rows, the slice's
binary with the JIT off against main's release build of its base, `3b1c0109`, at L0 and L1, medians
of five, the arms alternating; a row above 1.03 at both layouts flagged). Two holds the night of
2026-12-03, H1 03:13 to 03:32 under the reference executor and H2 04:13 to 04:38 on one worker, both
in D150's form after 30 minutes without D55's quiet, the load a median of 7.0 % and 6.0 %, the
slice's arm `a14a0d93`: **no row flagged**. With the JIT off the forty readings are 0.967 to 1.031
of the base's — the highest, `loop` under the reference executor (1.030) and `SmallInteger` on one
worker (1.031), both at L0, read 1.011 and 1.009 at L1 —, `Plain` 0.996 to 1.012, the programs 1.000
to 1.016. Beside, the JIT on (one worker): `send` 0.08 of the base's time (J1a: 0.77), `loop` 0.095,
`SmallInteger` 0.10, `Plain` 0.29 (J1a: 0.92), json 0.41 and the compiler 0.52 (J1a: 1.07 and 1.05,
slower than the interpreter), `Array` 0.46, `object` 0.54, `Float` 0.85 to 0.88, `garbage` 0.88 to
0.90 — the rows whose time is in primitives (`at:put:`, `basicNew`, Float arithmetic), which still
go through the interpreter's own send, gain least; J1c reads the rows again with the oracle and the
gates.

**On the administrator's Windows machine, with J1c** (slice WS-W5, 2026-12-03 from 22:14 to 23:09;
`crates/mt-conformance/benches/RESULTS.md`, "J1b and J1c on the administrator's Windows machine
(WS-W5)"): J1b's and J1c's first build and run on x86-64, where clippy had been their only check.
Correctness on main `e1a21fcc`: the tests of `mt-core`, `mt-platform`, `mt-jit`, `mt-process`,
`mt-interp` and `mt-heap` in release and debug (679 and 683 passed, none failed; `mt-jit`'s tests
that run code are macOS on arm64's, and `mt-interp`'s `tests/jit.rs` return where no region is
given), and `manytalk`'s `tests/jit.rs`, whose three tests run there, interpreted, and pass; the
image suite under the default settings, `--workers 1 --jit on` and `--parallel --jit on` (63
workers), each 2 009 passed, 0 failed, 130 skipped, every outcome the reference executor's; C.1's
notice, `manytalk: the JIT is off: Windows' executable memory comes with slice J2 (ADR-036 C.1)`,
once a session, the exit status unchanged; `MANYTALK_JIT_STATS` writing its line with every JIT
count 0; `check.sh`'s detection, run by hand in the machine's Git Bash: `uname -sm` answers
`MINGW64_NT-10.0-26300 x86_64`, so the JIT's gates print their skip line with that notice; `cargo
build --target aarch64-pc-windows-msvc -p manytalk` builds. The flag-off guard rows, B.9's rule as
WS-J1a and WS-W4 applied it (main `3b1c0109` against `e1a21fcc`, between them J1b's, WS-K60's and
J1c's code alone; L0 and L1; medians of five, the arms alternating; the reference executor and one
worker; the machine's floor rule, one hold): **no row flagged**. The forty read 0.948 to 1.029, none
above 1.03 at either layout — L0 0.977 to 1.023, L1 0.948 to 1.029 —; `Plain` 0.991 to 1.022,
`send` 0.956 to 1.019, the two programs 0.990 to 1.023: what J1b changed on the flag-off path shows
in no row beyond the layouts' spread on x86-64, and `send` is not raised beyond the 2 % J1a gave it
there.

## Implementation notes (slice WS-J1c: the oracle, the stresses and the gates, 2026-12-03)

F's J1c, built on the branch `ws-j1c` from main a7221c79 (J1a and J1b merged): the correctness runs
J1a and J1b made by hand become gates of `scripts/check.sh`, the differential checks `Plain`'s final
state, and B.11's test column reads as the gates are built. **No compilation is added or changed**:
the readings' candidates J1b's notes name — the code's size, primitives' sends through the full
interpreter send, the monomorphic caches' refills — are levers after J1 (the roadmap's "Levers after
J1", D75). The release gate stays as it is (B.8: the differential joins it from J5 on).

**The gates as built** (`scripts/check.sh`, one block in the quiet tail after the verifying binary's
four runs, one step: "the JIT's differential and stresses"). The reference executor's whole-suite
step writes its results file (`target/check/reference.json`), the oracle; then three lanes run side
by side — each suite runs its tests one at a time, a core or two each —, every run with no setting
of the JIT or the collector inherited, its results file and its JIT counts (`MANYTALK_JIT_STATS`) in
`target/check/jit`:

| Lane | Runs | Covers | Time alone (release machine, 2026-12-03 06:17) |
|---|---|---|---|
| differential | the image suite, `--parallel --jit on`; the stage-6 soak's selection verbatim, `--seeds 1..20 --test-budget 100`; `tools/level0_diff.py workloads --form jit` over seeds 1..50, the stage-7 gate's workload and the stage-8 gate's chain kinds; `tools/level0_diff.py rows` | B.8's differential, `Plain`'s final state | 49 s, 31 s, about 12 s each, 4 s |
| stress | the image suite, `--parallel --jit on --gc-frozen-code off --timeout 60` under `MANYTALK_JIT_STRESS=exit`, `MANYTALK_JIT_CODE_BUDGET=1M`, `MANYTALK_GC_STRESS=10000` | B.1's exit stress, A.4's flush (28 033 flushes, 5.25 M compilations), B.2's collections moving methods | 199 s |
| verify | the image suite on the verifying binary (`barrier-verify`, `heap-verify`, `frozen-verify`), `--parallel --jit on --gc-compact always --gc-frozen-code on --timeout 60` under `MANYTALK_GC_STRESS=10000` | B.5's bypass test and the region's write guard (ADR-033 B.8, G.8) — that build emits no compiled reference store (`emit_ref_store` exits to `set_slot`, some 54 M exits a run), so the lane proves that no compiled path stores outside `emit_ref_store`, the shipped plain store being judged by the outcomes —, B.2's GC stress, both compaction visits' records, the heap verifier after every collection | 84 s |

Then `tools/level0_diff.py results` pairs the three whole-suite runs with the oracle as
`--complete-pair`s (every outcome and message equal once the seed prefix is dropped, ADR-022 F.2,
and every test of the oracle run) and the soak as a `--selected-pair` (every test of the oracle its
selection selects run); `--jit-stats` asks each run's counts for methods compiled and entries into
compiled code (the first reading: 18 705, 5 249 896, 18 703 and 11 813 compiled; 6.5 M, 3.7 G,
68 M and 6.7 M entries), and `--jit-count` the stress lane's for at least 1 000 flushes (28 033 at
`1M`, one or two at the 64M default) and one stress exit; a run whose standard error says the
binary ignored a setting (`manytalk: MANYTALK_… ignored`) fails its lane. Each lane
runs every one of its runs whatever another answered, and the pairing runs whatever a lane answered,
so a failure names every disagreement. **The step took 199 s** (the stress lane the longest; the
differential lane about 105 s, the verify lane 84 s).

- *Each mechanism once, not every product* (J1b's nine settings the menu): the exit stress, the
  small budget and the moving collections share one run, and the verifying binary takes GC stress,
  `--gc-compact always`, the heap verifier and both store tests in one; one worker runs in the
  workloads and the rows alone, the reference executor's verifying run and 15 workers' with the JIT
  off stay as they were.
- *Left out to stay near five minutes*: one-worker suite runs (J1b's `jit1`, `stress1`,
  `budget1`), the exit stress apart from the budget and GC stress, the region off apart from the
  exit stress, the smallest budget over the suite (`16K` thrashes: J1b's 37 tests past their
  limit), the fault-injection build's selections (`target/fi` is not built by `check.sh`), the
  interleaving rows over reference seeds (reference-only: the JIT never runs there) and soaks over
  more than 20 seeds.
- *The limits*: the two stressed lanes run under a 60 s per-test limit (the parallel executor's
  default is 10 s): their settings slow every test by design (the slowest 5.6 s under the stress,
  2.7 s in the verifying binary, side by side), and the gate judges outcomes, not time; the
  differential's suite keeps the default.
- *Where the JIT is off*: the system decides, not the binary (`uname -sm`). On macOS on arm64 the
  step never skips, and C.1's notice from its probe (`manytalk run --parallel --jit on`, with the
  settings cleared as every run's are) fails it; anywhere else `--jit on` runs interpreted until
  J2, so the step prints the system and the notice and skips — its runs would be the parallel
  executor's again; J2 turns them on where its templates come.

**`Plain`'s final state** (WS-J0C's review's caution). The timed doits stay as they are —
`tx_costs`' loop verbatim, the rows comparable across slices —, and the differential checks the
answers instead: `tools/level0_diff.py rows` runs E.5's nine rows (`platform_costs`' eight `interp`
rows and WS-J0A's `block`) at 20 000 iterations, each checking its result as the timed doit does —
`Plain` checks its maximum, its `OrderedCollection` and every slot of its `Array` against their
closed forms — and answering its final state (`Plain`'s all three, `object`'s class and slots,
`Array`'s and `garbage`'s contents, the sums), under `--reference` and five configurations: one
worker and the default count with the JIT on, and on one worker the exit stress, the `16K` budget
and GC stress with the region off; every answer must be the oracle's, every flagged run must compile
and enter compiled code, every exit-stress run must count stress exits, the `16K` runs together must
flush — only the rows with sends flush there (`Plain` 44 736 times; `loop` and `SmallInteger`
compile too little to fill 16K), so the rows test the flush with a narrow working set and the suites
with a wide one —, and no run's binary may ignore a setting. The workloads and the rows run, their
oracle included, without the settings `check.sh`'s runs clear. `tools/tests/test_level0_diff.py`
keeps the rows' loops `platform_costs`' (a changed body or check fails it).

**The seeded failures** (in the scratch folder, never committed: a `git archive` of the branch with
three defects behind a variable of their own, both binaries built from it, the block run once per
defect against the same oracle):

- *A wrong answer under the JIT*: compiled `\\` one too large for a dividend of 2^14 or more:
  every lane failed — the three suites 482 to 486 outcomes and the soak 121 unlike the oracle's,
  the workloads 100 digests each, the rows 40 final states (an integer's `printString` takes its
  digits by `\\ 10`, so even `loop` answered `#(20001 20001)`) —, the pairing naming 1 573
  disagreements. Narrowed to a divisor of 100 (`i \\ 100` for `i` of 2^14 or more), the
  defect passed all three suites, the soak and the workloads — every outcome the oracle's — and
  was caught by `Plain`'s row alone, in all five configurations (its `at:put:` out of bounds, its
  check failing under `16K`): the final state the timed doit never checked is what finds it.
- *A bypassed store*: `emit_ref_store` storing plainly in the observing builds, so that compiled
  code's stores pass the recorder: the verify lane's run aborted at once — "barrier-verify: the
  interval after collection 4: 3 oop slots changed without a record (a store bypassed the site,
  ADR-033 B.8)" —, its lane and the pairing failing (no results file); the release binary's lanes
  passed, as they must, the defect being the observing builds' alone.
- *A flush that keeps a worker's inline caches* (`Jit::sync` emptying the mirror and the
  continuations but not the caches, so that a hit after a flush jumps to an address the rewound
  region reuses): the stress lane's run died of a bus error after five tests (its 1M budget
  flushing at once), the differential lane's suite of a segmentation fault (the one flush of the
  default 64M budget) and the rows under `16K` crashed or answered wrong (`Array`'s final state
  read "an Array"); the soak, which never flushed, and the verify lane passed. Three lanes and the
  pairing failed.

**The independent review of ee8c30a9** (2026-12-03, 09:20; its block runs reproduced the seeds
above: `store` caught by the verify lane alone, `mod100` by `Plain`'s row alone). Its findings and
what became of them:

1. *Must fix, fixed*: `--jit-stats` asked for methods compiled alone. Its seed `interp` — the top
   frame's method compiled, every quantum then run by the interpreter — passed the whole step
   (`entries=0` in every run, the stress lane at `flushes=0 exit_stress=0`), and a budget or stress
   variable the binary refuses is reported "ignored" and the run goes on. Now every run must count
   entries into compiled code, a run that claims a budget must flush (the stress lane at least
   1 000 times, the rows' `16K` runs together at least once), a run that claims the exit stress
   must count stress exits, and the binary's "ignored" notice fails the run (`check.sh`'s
   `jit_suite`, the rows and workloads in `tools/level0_diff.py`). The block run again: clean, it
   passed in 195 s; under the seed `interp` it failed — the pairing at `entries=0` in all four
   runs and the stress lane at `flushes=0` and `exit_stress=0`, the workloads 100 disagreements
   each, the rows 46 —; with the stress lane's budget dropped it failed at `flushes=1` (the 64M
   default), and with it refused (`1MB`) the binary's notice failed the stress lane and the
   pairing failed at `flushes=1`.
2. *Fixed*: the skip followed the binary's notice, with the environment not cleared; now
   `uname -sm` decides, and the notice fails the step on macOS on arm64.
3. *Fixed in the records*: the verify lane runs no compiled reference store; B.11 and the table
   above say what it proves (ADR-033's amendment said so).
4. *Fixed*: the soak's completeness (`--selected-pair` with its selection), the workloads' and the
   rows' runs without the cleared settings, the rows' `16K` note above. Its other seed, a wrong
   `+` only in code compiled after the region's first flush, was caught by the three suites (the
   64M default flushes once in the suite) and passed the soak (no flush), the workloads and the
   rows (whose `16K` flushes come in rows whose values stay small).

**Defects the gates found**: none; every run of the slice agreed with the oracle.

**The re-review of ae6551b6** (2026-12-03, 10:42) closed the four findings and found one gap:
nothing proved GC stress in force — a `MANYTALK_GC_STRESS` that is no whole number (`10k`, `1e4`)
was dropped unseen and the runs passed. Fixed at both ends: the session reports such a value
ignored, as the JIT's settings are (`manytalk`'s `session::parse_gc_stress`, its unit test, and
`tests/jit.rs`' `gc_stress_is_reported_ignored_when_malformed_and_counted_when_in_force`), and
`MANYTALK_JIT_STATS`' line ends with `gc_stress`, the collections GC stress forced
(`mt_heap::gc_stress_collections`, counted in the allocation's stress branch alone), which the
stress and verify lanes must show above 0 (`--jit-count`) and the rows' GC-stress runs together
(only the rows that allocate collect). Its note, taken: the exit stress must reach its entries,
not just exit once — stress exits are 0.999 of entries in the suite and 0.9999 in the rows, so
`--jit-ratio` asks for 0.9 in the stress lane and the rows ask it of every exit-stress run.
The block alone again (10:50 to 11:00): clean it passed in 197 s (`gc_stress` 2 554 in the stress
lane, 2 542 in the verify lane, 61 over the rows; stress exits 0.99923 of the entries); with the
stress lane's `MANYTALK_GC_STRESS=10k` the binary's notice failed the lane and the pairing failed
at `gc_stress=0`; with the variable dropped the pairing failed at `gc_stress=0`.

**The flag-off path** (B.9): send, return, the frame, the method cache and `run_for`'s dispatch are
as J1b left them, and the flag-off rows are not read again. Until the re-review the branch changed
no Rust code; its fix changes three places, none of them those: the session's setup reads
`MANYTALK_GC_STRESS` through `parse_gc_stress` (once a process, as before at each session's
start); the allocation's GC-stress branch — taken only while `MANYTALK_GC_STRESS` is set, so not
on any flag-off row — adds one relaxed atomic increment before the collection it forces; and the
JIT's stats line, written only under `MANYTALK_JIT_STATS`, appends the count (`git diff a7221c79
--stat -- crates`: `manytalk`'s `session.rs` and `tests/jit.rs`, `mt-heap`'s `alloc.rs` and
`lib.rs`, `mt-interp`'s `jit.rs`).

**Checks**: `scripts/check.sh` in full once, under the measuring lock (the integrator's wrapper;
2026-12-03 07:05:00 to 07:40:19, the branch at d51c7732): all gates passed in **35 min 19 s**, the
JIT's step 196 s; the integrator's last full check of main a7221c79 took 33 min 42 s, whose builds
took 42 s that took none here, so the step adds about 3 min 20 s. The release gate's step 7 runs
`check.sh` whole, within its limit of 3 600 s; `scripts/release-gate.sh` itself is unchanged.
`tools/tests/test_level0_diff.py` 24 tests (the pairing's additions, the JIT form and the rows over
stand-ins, the rows' loops `platform_costs`', `check.sh`'s soak selection the stage-6 gate's).

**The records** (item 4 of the brief): B.11's test column names the gates as built; ADR-033's B.9
note gains J1b's two compiled stores (the outer temporaries' and a linked return's `pc` into a
materialised `Context`, both through `emit_ref_store`) and the gate with its seeded bypass;
ADR-034's A.5 note gains J1b's weak array in place of `Interpreter::jit_methods`, which it named;
ADR-011's note holds as run (`MANYTALK_JIT=on` leaves a reference run interpreted, `compiled=0`).

**The readings** (`RESULTS.md`, "J1c: the JIT on, the rows and the exits (WS-J1c)"; one hold under
D150's form, 2026-12-03 23:46 to 2026-12-04 00:23, after the 19:00 booking was lost to the release
machine's sleep on battery). No flag-off guard rows: the binary's changes are off the step loop, as
above. One binary of main `e1a21fcc` at L0 and L1, the JIT off and on, at one worker and at 15:
`Plain` 0.28 to 0.29 of its JIT-off time, `send` 0.08, `loop` and `SmallInteger` about 0.10, the
compiler 0.50, json 0.40, `Array` 0.47, `Float` 0.83 to 0.90, `garbage` 0.86 to 0.90: J1b's gains
held, and 15 workers read as one within about 5 %. `object` read 0.68 where J1b's hold read 0.54;
an untimed look after the hold read J1b's and this binary alike at J1b's value, and the hold's
reading stays unexplained (D75; the row is read beside). Beside (E.5): 128 to 138 bytes of code per
bytecode byte, 3.5 to 5.7 µs of compile time a method, exits nearly all the quantum's end, and
primitives sent through the send helper 2 M times in `Float`, `object` and `Array`: the code's size
and a primitive's send through the helper stay the levers after J1 that J1b's notes name.

## Implementation notes (slice WS-J2a: the x86-64 half on the release machine, 2026-12-04)

F's J2, its first part: the x86-64 encoder and templates, Windows' region and the access path,
written and tested on the release machine (arm64), where no x86-64 code runs — no emulation is
installed, and none may be (a system change). Built on the branch `ws-j2a` from main fbffa140.
What runs code on x86-64 is the administrator's Windows machine's, at J2b's first visit.

**The design, written before the templates** (2026-12-04 01:35; the brief's item 2: "Registers and
the frame: your design, written into ADR-036's notes before code").

- *The shape.* `crates/mt-jit/src/x64.rs`, the encoder (G1), beside `a64.rs`; the x86-64 templates
  in `compile_x64.rs` beside `compile.rs`'s arm64 ones. What both share moves into `compile.rs`
  once, mechanically: the decode, the operand depths, the entry points, the send sites and their
  continuations, the exits by instruction, and the tables built from them — so that both
  architectures give one method the same entry points with the same depths and the same
  continuation records, and `lib.rs`'s contract (an entry is a byte offset with its `pc` and
  depth) holds unchanged. The arm64 bytes are checked unchanged by the refactor (every byte of a
  set of generated methods hashed before and after it). A build compiles with its target's
  templates (`target_arch`); both sets compile, and are tested as bytes, on every system.
- *The registers* (Microsoft's x64 convention: rbx, rbp, rdi, rsi, r12–r15 and xmm6–xmm15
  callee-saved):

  | Role | arm64 (J1a) | x86-64 |
  |---|---|---|
  | the context (`Ctx`) | x19 | rbx |
  | the value stack's base | x20 | r12 |
  | its top, the next free slot | x21 | r14 |
  | the top frame record | x23 | r15 |
  | the frame's temporaries | x24 | rsi |
  | the quantum's budget left | x26 | rdi |
  | the worker's attention word's address | x27 | r13 |
  | scratch | x0–x17 | rax, rcx, rdx, r8–r11, rbp |
  | an exit's cause, a helper's answer | x0 | rax |

  The pinned seven are callee-saved, so a helper's Rust code keeps them; compiled code reloads
  them after every helper call all the same (the stacks may move, B.10). rbp, saved by the entry,
  is compiled code's eighth scratch register: the helper trampoline keeps its return point in its
  own frame. `write_back` and `reload` clobber r10 and r11 alone, never rax. No vector register is
  touched (xmm6–xmm15 need no save) and the direction flag is never set.
- *The frame.* The entry `enter(ctx, target)` is Rust's `extern "C"`, Microsoft's on
  `x86_64-pc-windows-msvc` (ctx in rcx, target in rdx, the cause answered in rax): it pushes the
  eight callee-saved registers, takes 40 bytes more, so that rsp is 16-aligned, serialises when the
  context asks (B.6, below), loads the pinned registers and jumps to `target`. Compiled code runs
  at that rsp and never moves it. The exit writes the value stack's length and the budget back,
  gives the 40 bytes back, pops and returns the cause.
- *Helper calls.* Compiled code *jumps* to the helper trampoline (r10 the helper's address, r11
  its return point by a `lea` relative to rip, the helper's arguments after the context in r8, r9,
  rax and rdx). The trampoline takes 80 bytes — 32 of shadow space, the fifth and sixth arguments
  at rsp+32 and rsp+40, the 16-byte answer at rsp+48, the return point at rsp+64 —, calls the
  helper at a 16-aligned rsp with the answer's buffer in rcx and the context in rdx — Microsoft's
  convention returns a 16-byte structure through a hidden first argument, which rustc's code for
  the target confirms (the context, `kind`, `arity` in rdx, r8, r9; `site`, `depth` above the
  shadow space) —, reads the answer, gives its 80 bytes back and either leaves through the exit's
  restoring half with the cause (`ABORT`, B.1's flush) or serialises when asked and jumps to the
  return point with the answer in rax. So the only `call`s are Rust's into the entry and the
  trampoline's into a helper, each returned from once: methods, sends, returns and the helper
  trampoline's own entry and return are jumps, no return address is ever written or left behind,
  and C.3's CET note holds — CET's shadow stacks would run this code, though the shipped binary
  asks for none.
- *B.6 on x86-64*: `cpuid` (leaf 0), the serialising instruction of Intel's rule for
  cross-modifying code (the SDM's "Handling Self- and Cross-Modifying Code": the executing
  processor, having seen the writer's flag, executes a serialising instruction before the new
  code), where arm64 executes `isb`: in the entry trampoline when the context asks, in the helper
  trampoline when the helper's second word asks (rbx saved around it). Under a hypervisor `cpuid`
  exits to it — at most once a quantum and once a mirrored record per worker; `serialize`
  (CPUID.(7,0):EDX bit 14) is a later lever.
- *The memory model* (B.9): x86-TSO's loads are acquire loads, so the epoch's `ldar` is a plain
  `mov`; every compiled access of an object word is a plain aligned 64-bit `mov`, as on arm64.
- *Encodings*: every branch to a label is the rel32 form (no relaxation: a later lever, the code's
  size being J1b's lever already), absolute addresses by `movabs` and a jump through a register
  (position-independent code, as arm64's `movz`/`movk`). The golden encodings: `x64.rs`'s test
  `golden_encodings`, each form with its bytes and its Intel-syntax text, and a golden listing of
  every instruction the trampolines and a set of compiled methods — every template, both stress
  settings — emit, with its text (`crates/mt-jit/golden/x64.lst`, which `mt-jit`'s test regenerates
  and compares, `MANYTALK_UPDATE_GOLDEN=1` rewriting it); `tools/x64_golden_check.py` assembles both
  with the system's clang (`--target=x86_64-pc-windows-msvc`, `{disp32}` on every label branch, so
  that the assembler chooses the encoder's forms) and compares the bytes, skipping where no
  assembler for x86-64 is installed, as a64's does.
- *Helpers' panics*: the region carries no unwind data on either system, so no unwinder may walk
  the region's frames — Windows' would take each for a leaf function. *As built (2026-12-04
  02:10), this bullet's first text corrected:* no `catch_unwind` is added, for no helper changes.
  Every helper is an `extern "C"` function, and at that boundary rustc 1.99 for
  `x86_64-pc-windows-msvc` emits its abort guard as a catch-all handler (a `catchpad [ptr null,
  i32 64, ptr null]` that calls `panic_cannot_unwind`, read in the IR of a probe built for the
  target), so the search phase of Windows' exception handling stops at the helper's own frame and
  the process aborts there, as it does on arm64 (B.1's "a panic there aborts"), before any frame
  of the region is unwound.
- *The region* (C.3, C.4): one section backed by the paging file, `CreateFileMappingW` with
  `PAGE_EXECUTE_READWRITE | SEC_COMMIT` (its whole size charged to the commit limit at once — 64 MiB
  and a page by default —, backed as it is touched), mapped twice by `MapViewOfFileEx`, writable
  (`FILE_MAP_WRITE`) for the compiler and executable (`FILE_MAP_READ | FILE_MAP_EXECUTE`) for the
  workers, the handle closed; code written through the writable view above the published part,
  `FlushInstructionCache` over the executable range at each publication, both views unmapped at the
  drop (`UnmapViewOfFile`). The ACG test first: `GetProcessMitigationPolicy` with
  `ProcessDynamicCodePolicy`, a set `ProhibitDynamicCode` — or error 1655 from any of the calls —
  is C.1's refusal (one notice, interpreted). Behind `CodeRegion`'s contract as it stands (W^X:
  no view is both writable and executable; write-once; coherence). The protection change (C.3's
  second way) is recorded and built only if dual mapping fails at visit 1.
- *B.7 on Windows*: compiled code reaches the reservation arm's words as the interpreter's views
  do (ADR-027 B.1 (ii)), below the bump pointer, every word of which is committed. The JIT's view
  of a space names its words' address and the address of the counter below which they are carved
  — on the arm the reservation's own bump pointer (`Reservation`'s address of its counter, an
  integer: safe code gets no reference to store through), for plain words the space's —, in words
  as on macOS, so the compiled `locate` is one code on every system: the space's index and
  `locate`'s two checks, the counter read at each access as the interpreter's operations borrow
  theirs. A decommit gives back pages above the counter alone (`decommit_from`'s contract), so no
  compiled access reaches one.
- *Windows on arm64* (B.9): **the region is refused there** with C.1's notice, and everything
  compiles for it — the arm64 templates and the dual mapping both, linted by `check.sh`. The
  reason: no machine runs Windows on arm64 for its tests; turning it on is the region's one test
  and a visit.
- *Where `--jit on` compiles*: macOS on arm64 and, from this slice, Windows on x86-64; elsewhere
  C.1's notice (Linux, where nothing ships; macOS on x86-64, no target; Windows on arm64, B.9).
  `check.sh`'s JIT gates run on both systems that compile and skip elsewhere.
- *The flag-off path does not change*: `run_for`, `exec`, the frame, the method cache, send and
  return are untouched; `mt-heap`'s `jit_view` and `jit_body`, which the JIT alone calls, gain the
  reservation arm.

**What was built** (2026-12-04 02:10; the brief's items, the commits on `ws-j2a`):

1. *The encoder* (G1): `x64.rs`, the forms the templates use and no other, LLVM's choice of each
   encoding (the shortest displacement, `rax`'s short forms, the `D1` shift by one, the MR form of a
   register move); 108 golden encodings in its test and the golden listing of 4 459 instructions,
   every one of which `tools/x64_golden_check.py` finds equal to what the release machine's clang
   assembles from its text (`scripts/check.sh` lane P, beside a64's; its own tests in
   `tools/tests/test_x64_golden_check.py`).
2. *The templates*: `compile_x64.rs`, everything `compile.rs` compiles for arm64 — the polls and
   step counts, the inline barrier and `emit_ref_store` (with B.5's miss on the verifying build),
   the special selectors' fast paths, the sends through the inline caches and the interpreter's
   send, the returns through the continuations, the block creation and the literal and outer
   variable accesses —, on the trampolines of the design above. *The refactor of `compile.rs`,
   mechanical:* the decode, the operand depths, the entry points, the send sites, each instruction's
   exit and the entry and continuation tables move out of the arm64 emitter into functions both
   architectures call (`analyse`, `Analysis`, `tables`, `exit_cause`, `is_poll`, `can_miss`), and
   the layout constants become `pub(crate)`; nothing else changes, and every byte compiled for
   20 000 generated methods hashed the same before and after each step (19 973 compiled, 27
   refused). The test `both_architectures_give_every_method_the_same_entry_points` compiles 3 000
   generated methods with both and finds the same refusals, entry points (`pc` and depth),
   continuation records and deepest points, each x86-64 entry's resume point its exit stress's
   5-byte branch past it; `lib.rs` takes the templates of its target (`use compile_x64 as templates`
   on x86-64) and changes in no other line of code.
3. *The calling convention*: as designed — Microsoft's x64; the only `call`s are Rust's into the
   entry and the helper trampoline's into a helper, each paired with its `ret`; methods, sends,
   returns and helper calls link by jumps.
4. *The region*: as designed; two Windows tests,
   `the_writable_view_writes_what_the_executable_view_reads` and
   `a_process_that_prohibits_dynamic_code_is_refused_the_region` (a child process turns its own
   Arbitrary Code Guard on, then asks for a region: refused, with the reason the notice prints). The
   protection-change fallback is not built; visit 1 decides whether it is needed.
5. *B.7*: as designed — `mt-heap`'s `jit_view` names each space's words and its counter on both arms
   (`Space::jit_addresses`; the reservation's `carved_address`, in the measuring build `placement`'s
   type too), and `jit_body` compiles on every system.
6. *Windows on arm64*: refused, as designed; `scripts/check.sh` lints both Windows targets with and
   without every feature, as before.
7. *Turning it on*: an x86-64 build compiles with the x86-64 templates, so `--jit on` runs compiled
   code on Windows on x86-64 once the region is given; elsewhere C.1's notice says "the JIT compiles
   for macOS on arm64 and Windows on x86-64 alone". `scripts/check.sh`'s JIT gates run on `Darwin
   arm64` and on Git for Windows' `MINGW64_NT-… x86_64` (or MSYS's, Cygwin's), and skip elsewhere
   with that notice.

*What the release machine tests and what waits for visit 1.* On the Mac every x86-64 byte is tested
as bytes — the goldens, the listing, the entry points against arm64's —, never run. Every test that
runs compiled code is compiled where the JIT compiles (macOS on arm64, Windows on x86-64):
`mt-jit`'s `tests::running` (published code run while another thread writes, the flush, a `Jit`
moved between threads, a helper's synchronisation, careless runtimes, the store into the region that
must fault: `STATUS_ACCESS_VIOLATION` on Windows), the special selectors' templates against the
interpreter's model (`compile_x64::tests`, Windows on x86-64), `mt-interp`'s and `manytalk`'s
`tests/jit.rs`. **The flag-off path is unchanged**: `run_for`, `exec`, the frame, the method cache,
the send and the return; `Header0::SEND_PRELUDE_MASK` and `send_prelude` untouched; no dependency.

**Visit 1** (J2b; the administrator's Windows machine, Git for Windows' bash in a clone of the
branch, toolchain 1.99.1, x86-64; about two hours with the clone, the builds and the work
directory's removal). In order; a failure of step 1 makes the rest moot — bring its output back:

1. `cargo test -p mt-core -p mt-platform -p mt-jit -p mt-process -p mt-interp -p manytalk`: all
   pass. The first x86-64 code executed is `published_42`'s and the special selectors' (an illegal
   instruction, `0xC000001D`, or an access violation there points at an encoding or the frame, which
   the listing names byte by byte); then the trampolines and the helpers' convention (`mt-interp`'s
   `tests/jit.rs`), cpuid's paths (the thread moves), the region's two tests and W^X's child.
2. `cargo build --release -p manytalk`, `cargo build -p manytalk`, `./target/debug/manytalk build
   corpus -o target/check-level0/kernel.mtimage`; then with `M=./target/release/manytalk`,
   `I=target/check-level0/kernel.mtimage`: `MANYTALK_JIT_STATS=stderr $M run --image $I --parallel
   --jit on --eval '(1 to: 100000) inject: 0 into: [:a :b | a + b]'` answers `5000050000`, with no
   line "the JIT is off" and one `jit-stats:` line whose `compiled` and `entries` are above 0.
3. The suite with the JIT on against the reference executor (B.8): `$M test --image $I --coverage -o
   ref.json`; `MANYTALK_JIT_STATS=on.stats $M test --image $I --parallel --jit on --coverage -o
   on.json`; the same with `--workers 1` (`w1`) and with `--zeroed-semispaces` (`zs`, B.7's plain
   arm beside the reservation's); `python3 -B tools/level0_diff.py results --complete-pair ref.json
   on.json --complete-pair ref.json w1.json --complete-pair ref.json zs.json --jit-stats
   on.stats,w1.stats,zs.stats`: every outcome equal, every run compiled and entered code (about
   18 700 methods compiled and millions of entries on the release machine). About 2 min a run.
4. The exit stress, the flush and moving collections (B.1, A.4, B.2): `MANYTALK_JIT_STRESS=exit
   MANYTALK_JIT_CODE_BUDGET=1M MANYTALK_GC_STRESS=10000 MANYTALK_JIT_STATS=stress.stats $M test
   --image $I --parallel --jit on --gc-frozen-code off --timeout 60 --coverage -o stress.json`,
   paired with `ref.json` as above with `--jit-count stress.stats flushes 1000 --jit-count
   stress.stats exit_stress 1 --jit-ratio stress.stats exit_stress entries 0.9 --jit-count
   stress.stats gc_stress 1`. About 200 s on the release machine.
5. B.5's bypass test, the region's write guard and GC stress on the verifying binary:
   `CARGO_TARGET_DIR=target/barrier-verify cargo build --release -p manytalk --features
   manytalk/barrier-verify,manytalk/heap-verify,manytalk/frozen-verify`, then
   `MANYTALK_GC_STRESS=10000 MANYTALK_JIT_STATS=verify.stats
   ./target/barrier-verify/release/manytalk test --image $I --parallel --jit on --gc-compact always
   --gc-frozen-code on --timeout 60 --coverage -o verify.json`, paired with `--jit-count
   verify.stats gc_stress 1`.
6. `scripts/check.sh` whole: its JIT gates run on Windows on x86-64 now — steps 3 to 5 as one step,
   with the stage-6 soak's selection, the Level 0 workloads and E.5's rows —, every other gate as
   before; the step must not print "the JIT's gates skip".
7. `cargo build --target aarch64-pc-windows-msvc -p manytalk` still builds (B.9).

The `jit-stats:` lines of steps 2 to 5 are the visit's record of the counts. What the visit proves:
the encodings, the frame and Microsoft's convention as the processor executes them, the dual mapping
with W^X and the guard's test, B.6's `cpuid` paths, B.7 on both of Windows' arms, and compiled
code's outcomes equal to the interpreter's under every stress check.sh runs on the Mac.

**The review's findings, fixed on `ws-j2b`** (slice WS-J2b, 2026-12-04; the independent review of
b404578b found nothing to fix before a merge, one should-fix and five notes). *The design, written
before the code* (04:59):

- *Unwind data for the region* (the should-fix). Windows' unwinder finds no function entry for an
  address in the region and takes its frame for a leaf's (the return address at `rsp`), so a stack
  walk from compiled code, or from a helper below it, reads the entry frame's unwritten bytes: crash
  reports and debuggers show garbage, and no walk reaches the Rust frames that entered the code.
  The region now registers a function table when it is made (`RtlAddFunctionTable`, kernel32's,
  `raw-dylib`) and removes it before it is unmapped (`RtlDeleteFunctionTable`). Every address of
  the region has one of two frame shapes, compiled code never moving `rsp`: the entry's — eight
  pushes and 40 bytes — and, inside the helper trampoline, 80 bytes more. Four `RUNTIME_FUNCTION`s,
  sorted, their offsets from the executable view's base:
  1. the entry and the exit (the region's start to the helper trampoline): the primary
     `UNWIND_INFO`, the entry's prologue in Microsoft's codes — `UWOP_PUSH_NONVOL` for rbx, rbp,
     rdi, rsi and r12 to r15, `UWOP_ALLOC_SMALL` for the 40 bytes, each at the end of its
     instruction as the encoder placed it, so that the codes cannot drift from the bytes —; the
     exit's write-back runs at the entry's depth, and its `add rsp, 40`, pops and `ret` are the
     epilogue the unwinder recognises;
  2. the helper trampoline up to its `add rsp, 80`: a secondary `UNWIND_INFO`
     (`UNW_FLAG_CHAININFO`), `UWOP_ALLOC_SMALL` 80 at the end of its `sub rsp, 80`, chained to the
     first, so that a helper's return address there unwinds the 80 bytes, then the entry's frame;
  3. the rest of the helper trampoline (the answer's dispatch, `cpuid`, the jumps back and to the
     exit), at the entry's depth: an `UNWIND_INFO` of no code chained to the first;
  4. the compiled code, from the end of the trampolines' page to the region's end, every method,
     block and continuation at the entry's depth: the third's `UNWIND_INFO`.

  The infos and the table lie in the trampolines' page after their bytes (a `RUNTIME_FUNCTION`
  names its info by a 32-bit offset above the base), written and published with them, never
  written again: the flush keeps that page. No handler is named — the region handles no exception;
  a walk passes through it. `mt-platform`'s `CodeRegion` gains `register_unwind`, on Windows on
  x86-64 alone and `unsafe` (its caller vouches for the table), and its drop the removal;
  `compile_x64`'s `unwind_data` builds the bytes, tested as bytes on every system; `Region::new`
  registers them on Windows on x86-64. The test: a runtime's `create_block`, called through the
  helper trampoline from compiled code, captures the thread's stack (`RtlCaptureStackBackTrace`,
  one more kernel32 function, declared in the test alone), and the frames below the test's own
  function, captured before it entered the code, must follow a return address in the region: the
  walk passes the trampolines and reaches the Rust test. *As built* (visit 1 below):
  `RtlCaptureStackBackTrace` walks code in images alone and stopped at the region with the table
  registered, so the test walks as the unwinder does for debuggers and Rust's backtraces —
  `RtlCaptureContext`, then `RtlLookupFunctionEntry` and `RtlVirtualUnwind` frame by frame — and
  looks for three of its callers' frames after the region's.
- *The 1655 path* (note 4): the ACG child test also asks for the mapping with the policy read
  skipped (a test-only path of `imp::map`), so that the system's own refusal of the mapping, error
  1655, gives C.1's reason too — beside the policy read's, which it gave before.
- *`check.sh`* (note 5): the JIT's gates decide by rustc's host triple (`rustc -vV`), not `uname
  -sm`: `aarch64-apple-darwin` and `x86_64-pc-windows-msvc` run them; x64 Git emulated on Windows
  on arm64 answers `MINGW64_NT-… x86_64`, but its toolchain is `aarch64-pc-windows-msvc`: it skips,
  as everything else does, the skip line naming the triple.
- *The two tests that run code directly* (note 6), `published_42`'s and the special selectors':
  each states why it needs no serialising step. The Intel SDM (Vol. 3A 11.6) asks for one when
  code is changed through another linear address than the one it is fetched from, as the writable
  view is; the tests write their code once, at addresses the running thread has never fetched
  from, so no fetched or prefetched instruction there can be stale, and the second thread of
  `published_42`'s test runs only code published before it was spawned. The JIT itself takes B.6's
  step (`cpuid`) before running new code. (The integrator corrected this reason after the
  follow-up review: the slice first gave the SDM's same-address case, which the dual mapping is
  not.)
- *The send's second read of the method pair* (note 3): left, and said in the code. arm64 keeps the
  two words in registers from the check to the stores; x86-64 has none free there (rax, rcx, rdx, r8
  to r11 and rbp all carry the send's state), and matching it would reorder the checks, which is not
  mechanical. Nothing writes the pair between the reads: the table's pairs are written at an index
  added before any inline cache names it, and a collection, which may clear them, runs in a stop
  that compiled code does not reach between the two reads — so the second read gives the first's
  value.

**Visit 1 (WS-J2b)** (2026-12-04; the administrator's Windows machine, x86-64, Git for Windows' bash
in a clone of the branch; rustc 1.99.1 (58cf8f9c3 2026-10-13), the toolchain `1.99.1` named by
`RUSTUP_TOOLCHAIN` — the clone's `rust-toolchain.toml` picks `stable`, the same rustc, whose
installation there lacks the ARM64 standard library that `check.sh`'s lint of both Windows targets
needs). Two runs: the seven items above on b404578b, 04:16 to 05:30, the x86-64 half's first
execution — **every item passed at the first run, and no fix was needed** —; then, after the
review's findings were fixed (above), the same on the fixed tip with the review's three additions,
07:55 to 09:16.

*The first run*, on b404578b:

1. The six crates' tests in debug: 787 passed, none failed, 3 ignored (`export`'s largest class on
   the debug binary, `fixpoint`'s whole corpus, `mt-platform`'s test that needs an elevated token);
   21 minutes with the debug build. x86-64 code ran in `mt-jit`'s `tests::running` (all ten,
   `published_42` first; the W^X child ended with `0xC0000005` as asserted) and
   `compile_x64::tests`' special selectors against the interpreter's model, `mt-platform`'s two
   region tests (the ACG child refused, as asserted), `mt-interp`'s `tests/jit.rs` (all eight: the
   region is asserted there, so none returns early; their counts — more than 50 methods compiled,
   100 entries, 100 helper sends, 20 inline-cache fills and 1 000 stress exits — asserted) and
   `manytalk`'s (all three; `MANYTALK_JIT_STATS`' fills, entries and compilations asserted above
   10). None of the JIT's tests skipped.
2. The release build (38 s), the image (`ace79b38…`, the release machine's), and the eval:
   `5000050000`, no notice, `compiled=49 … entries=2254` — the release machine's counts exactly.
3. The image suite, `--parallel --jit on` (63 workers), `--workers 1 --jit on` and `--parallel
   --zeroed-semispaces --jit on`: each 2 009 passed, 0 failed, 130 skipped in 57 to 60 s, every one
   of the 2 139 outcomes the reference executor's (96 s); 20 869 or 20 870 methods compiled, 6.3 to
   6.5 M entries, two flushes each.
4. The exit stress under a 1M budget and GC stress: 2 009 passed in 284 s, every outcome the
   oracle's; 6.8 M compilations, 44 674 flushes, stress exits 0.99892 of the 3.75 G entries, 2 553
   collections forced.
5. The verifying binary: 2 009 passed in 108 s, every outcome the oracle's; "no store bypassed the
   site", "no store into the region, every outward slot listed"; 20 866 compiled, 67.6 M entries, 2
   532 collections forced.
6. `scripts/check.sh` whole: all gates passed in 39.5 minutes (04:50 to 05:30), no line "the JIT's
   gates skip". The JIT's step (308 s): the image suite under `--parallel --jit on`, the stress lane
   and the verifying binary, 2 139 outcomes each, and the soak's selection over seeds 1..20, 1 055,
   every one the oracle's; E.5's rows, 45 workload runs, every final state the oracle's; 20 869
   methods compiled and 6.5 M entries in the parallel run, 44 908 flushes and stress exits 0.99888
   of 3.75 G entries in the stress lane, 2 549 and 2 533 collections forced.
7. `cargo build --target aarch64-pc-windows-msvc -p manytalk` builds (13 s; `pe_imports`: arm64,
   PE32+, an 8 MiB stack reserve).

*The ACG check*: the policy is read and the region mapped. `GetProcessMitigationPolicy` read through
`Get-ProcessMitigation -Id` of a running `manytalk.exe` gives `ProcessDynamicCodePolicy` off (no
per-image Exploit Protection entry, the system default unset), and that process compiled and entered
code; a probe of the same calls in a process of its own read the policy (the call answers 1,
`ProhibitDynamicCode` 0) and made the section and both views. Dual mapping works there, so C.3's
protection change stays unbuilt. *Windows on arm64*: its refusal cannot run on this machine, which
runs x86-64 code alone — the ARM64 build links there but none of it executes, and no machine runs
Windows on arm64 for the tests (B.9). *C.1's notice*: none, in any run with the JIT on — `--workers
1`, `--parallel`, `MANYTALK_JIT=on`, the options before the command, `verify --fixpoint --parallel
--jit on` (796 methods compiled) and `check.sh`'s probe. The arm64 bytes and the flag-off path are
as J2a left them: the first run changed no code.

*The fixes*, one commit each on `ws-j2b`, as designed above: the region's unwind data (1221fa70;
`compile_x64::unwind_data`, tested byte for byte on every system, `CodeRegion::register_unwind` and
the drop's removal, `Region::new` registering them on Windows on x86-64, and the Windows test that
walks the stack from a helper called by compiled code into the Rust test), the ACG child through
error 1655 (a7b022ca), `check.sh` by rustc's host triple (485e8e47), the two direct-execution tests'
reasons (64371c1a) and the send's second read stated (57cda2e0). The second run's first step failed
once, at 07:55: the stack-walk test's walk (`RtlCaptureStackBackTrace`) stopped at the region's
frame. A scratch walk showed the table right — `RtlLookupFunctionEntry` answered the region's
entries, the live bytes were `unwind_data`'s, and `RtlVirtualUnwind` went from the helper's frame
through the trampolines (`rsp` up by 0xC0: 80, 40, the eight pushes and the return address) and
every Rust frame to `RtlUserThreadStart` —; `RtlCaptureStackBackTrace` walks code in images alone.
The test now walks as the unwinder does for debuggers and Rust's backtraces (14a176da, after
a092a244 made its check robust to inlining): it passes in debug and in release, and fails with the
registration skipped. The run was stopped and started again on that tip. No code byte changed: the
arm64 compiler's output over J2a's 20 000 generated methods hashes as before (`ok=19973 errs=27
hash=8012fdc0f6e8f00c`) and the x86-64 golden listing is unchanged. The flag-off path is unchanged;
against b404578b the crates differ in `mt-jit` (`compile_x64.rs`: the trampolines' marks,
`unwind_data`, comments; `lib.rs`: `Region::new`; `tests.rs`) and `mt-platform` (`code_region.rs`:
`register_unwind`, the drop, `map_reading_policy`, the ACG test) alone.

*The second run*, on the fixed tip (14a176da), 08:00 to 09:16, every exit status recorded whole in
hex, each `0x0` but where said: `cargo test -p mt-jit -- --test-threads 1 --nocapture` first, 25
passed, the stack walk and the unwind data's bytes among them; item 1 in debug, 789 passed, none
failed, 3 ignored (J2a's 787 and the two new tests), 21 minutes, the ACG child refused at the policy
read and, the read skipped, by the mapping's error 1655, each with C.1's reason; item 1 in release,
`0x65`: 785 passed, 4 ignored (the debug run's but `export`'s largest class, which ran, and the two
tests of the browser stub a release build does not read) and **one failure that is not the JIT's**:
`statement.rs`'s `every_primitive_the_image_uses_is_implemented` names `afterCommit` unimplemented.
`PrimitiveRegistry::is_implemented` compares function addresses with the placeholder
`not_implemented`, whose body `transactions::prim_after_commit` shares (`Ok(PrimResult::Fail)`), and
Microsoft's linker folds identical functions in a release build — main fbffa140's release binary's
map lists both at one address —, so the test and `manytalk inspect`'s report on Windows' release
builds are wrong while dispatch is not; a debug build and macOS's linker do not fold. The fix
belongs to the interpreter's registry, outside this slice and its flag-off rule, and is left to a
slice of its own. Items 2 to 5 and 7 as in the first run: `5000050000` with `compiled=49 …
entries=2254`; the suite under `--jit on` at 63 workers, at one and with zeroed semispaces in 57 to
60 s, the exit stress (284 s, 44 872 flushes, stress exits 0.99888 of 3.75 G entries, 2 550
collections forced) and the verifying binary (105 s, 2 534), each of the 2 139 outcomes the
reference executor's; the ARM64 build. `scripts/check.sh` whole, last, 08:37 to 09:16: all gates
passed, the JIT's gates run where rustc's host triple is `x86_64-pc-windows-msvc` (no skip line),
their step (327 s) with every outcome and final state the oracle's as in the first run (44 828
flushes, stress exits 0.99887). The Windows work directory was removed at 09:16, nothing left
running.

*The flag-off guard rows* (the quiet window's addendum: W5's rows and rule, main fbffa140 against
b404578b, the JIT off, medians of five, arms alternating, the reference executor and one worker):
one hold, 05:36 to 06:00, all twenty rows at both layouts, 400 timed runs, none repeated, the
readings 0.22 to 0.47 %. None reads above 1.03 at both layouts; `Float` reads 1.100 and 1.092 at L1
alone (0.992 and 0.989 at L0), a layout's effect by W5's rule. The readings wait in the slice's
records for visit 2's section of `RESULTS.md`.

*The follow-up review* (2026-12-04, of the fixes, b404578b to 4b8cc167): no must-fix and no
should-fix. The unwind data was checked by hand against the decoded trampolines: the four function
ranges, their codes, the chaining, alignment and offsets; the table lies in the page a flush never
rewinds and is deleted before the unmapping. Three notes are left for the readings visit's slice:
(1) the compiled code's range begins at `PREFIX`, the first method's first byte, which that
method's loop jumps back to, and Windows' unwinder takes a jump to a function's start for a tail
call — a debugger or profiler stopped on that very instruction would see a wrong stack, faults
are unaffected; an `int3` at `PREFIX`, or the range begun a byte earlier, removes it; (2) the
reason the two tests give for running without a serialising step cited the SDM's same-address case
(corrected by the integrator, above); (3) the stack-walk test covers a helper's return address
only, not the exit's epilogue, the helper trampoline's tail or compiled code itself, which a
synthetic `RtlVirtualUnwind` test would.

**WS-J2c** (2026-12-04; the review's two notes, J2's readings visit; the branch `ws-j2c` from main
21490851). *Note 1, the code's unwind range* (12:50): the fourth `RUNTIME_FUNCTION` begins a byte
before `PREFIX`, at an `int3` (`0xCC`) that `Region::new` writes as the trampolines' page's last
byte (offset 4095) on Windows on x86-64, so that no method's first byte begins a function. In the
bytes it changes that one byte and the table's fourth start (4095 for 4096): no trampoline byte and
no compiled byte (the x86-64 golden listing unchanged; the arm64 compiler's output over J2a's
20 000 generated methods `ok=19973 errs=27 hash=8012fdc0f6e8f00c`, unchanged). On this machine the
case did not arise: with the range begun at `PREFIX` again in a scratch build (the unwind bytes'
test failing, so the variant compiled), the test below unwound from the first method's jump back
to its first byte to the entering frame all the same — the unwinder of Windows 11 build
26300.10075 did not take that jump for a tail call, the documented rule the review cited, perhaps
because the code's info is chained. The guard byte keeps the range right under either reading, for
any unwinder that follows that rule.

*Note 3, the synthetic unwind* (`tests::running::unwinding::
every_instruction_of_the_region_unwinds_to_the_frame_that_entered_it`, Windows on x86-64): from
every instruction of the trampolines (66, in each of two regions) and of both golden methods,
each compiled as a region's first code (`a loop under the exit stress`, 530 instructions, its
jump back to its first byte at `PREFIX` among them, and `every template`, 3 863), one
`RtlLookupFunctionEntry` and one `RtlVirtualUnwind` from a context on the thread's own stack built
as the entry builds its frame — a return address into the test's image, the eight callee-saved
registers' values in their pushes' slots, the entry's 40 bytes, inside the helper trampoline 80
more, `rsp` at the instruction's depth as the trampolines' own text moves it, a register not yet
pushed or already popped in the context with junk in its slot and a pushed one the other way
round. Each of the 4 525 unwinds must answer the return address as `rip`, the word above it as
`rsp` and every register's value. It covers the entry's prologue, the exit's write-back and
epilogue (the unwinder emulating the `add rsp, 40`, the pops and the `ret` from each of them), the
helper trampoline inside its 80 bytes and its tail — the abort path's rel32 `jmp` to the exit's
restoring half, from the third function into the first, among it —, and compiled code with every
jump form it uses (rel32 inside a method, `jmp rcx` to the trampolines, `jmp rax` and `jmp rbp`
to code a helper or a continuation names, `jmp qword ptr [rcx + 16]` through an inline cache).
It passed at its first run on Windows; with the registration skipped (scratch) all 4 525 missed,
no function entry found.

*The Windows runs* (untimed, beside the administrator's other work, 12:45 to 13:30, on 79ead872;
every exit status recorded whole, in hex, each `0x0` but where said): `cargo test -p mt-jit --
--test-threads 1`, 26 passed, the stack walk and the synthetic unwind among them; the six crates'
tests in debug, 790 passed, none failed, 3 ignored (visit 1's three); in release `0x65`, 786
passed, 4 ignored and the one failure visit 1 named, `every_primitive_the_image_uses_is_implemented`
(`afterCommit`, the linker's folding of `prim_after_commit` into `not_implemented`; still on main,
not the JIT's); the release build, the image (`ace79b38…`, visit 1's) and the eval, `5000050000`
with `compiled=49 … entries=2254`, no notice; the image suite under the reference executor (2 009
passed, 130 skipped) and under `--jit on` at 63 workers, at one and with zeroed semispaces (58.7
to 61.3 s; 20 869 to 20 871 methods compiled, 6.25 to 6.49 M entries, two flushes each), every one
of the 6 417 outcomes the reference executor's (`tools/level0_diff.py results`); the exit stress
under a 1M budget and GC stress (293 s; 6.86 M compilations, 44 913 flushes, stress exits 0.99887
of 3.75 G entries, 2 555 collections forced), every outcome the oracle's. No run with the JIT on
printed C.1's notice. On the release machine the arm64 compiler's output over J2a's 20 000
generated methods hashes as before and the flag-off path is unchanged (`git diff 21490851 --
crates`: `mt-jit`'s `compile_x64.rs`, `lib.rs` and `tests.rs` alone).

*The independent review* (2026-12-04, of 79ead872 and 42f985f0): no must-fix — the `int3` and the
range are right, the test sound and complete for the three places. Fixed in e04cf553: the comments
say that an unwinder *may* take the jump for a tail call, by the documented rule; `unwind_data`
asserts the real constraint, its bytes ending below the `int3` (`Region::new`'s check of it goes);
the synthetic stack's address takes its provenance from the whole buffer; the unwind bytes' test
drops a constant compared with itself; `docs/understand/architecture.md` says what the test covers. On the
release machine fmt, both golden checks, clippy for macOS and both Windows targets with and
without `--all-features`, rustdoc and the six crates' tests passed (777 passed, 2 ignored, before
the review; `mt-jit`'s 24 after it), and on Windows `mt-jit`'s tests one thread at a time on
e04cf553 after the readings, 26 passed, `0x0`.

*The readings* (RESULTS.md's section "J2: the JIT on the administrator's Windows machine (WS-J2b,
WS-J2c)"; the rule in the slice's records before any timed number: W5's rows on one worker, the JIT
off against `--jit on` in one binary of 79ead872 at L0 and L1, `Plain` and the two programs at 15
workers besides, D55's floor rule first and D150's form after 30 minutes): one hold, 17:01 to
17:34, under D55's floor rule (met after 61 s; the readings around the runs a median of 0.85 %,
120 of 322 runs repeated after a mark). **No row flagged**: the JIT on reads below the JIT off in
every row at both layouts and both worker counts — `loop` 0.048, `SmallInteger` 0.050, `send` 0.067,
`Plain` 0.30, `Array` 0.38, json 0.40, the compiler 0.52, `object` 0.55, `garbage` 0.80 to 0.83,
`Float` 0.86 —, and every run's answer was the reference executor's. Fifteen workers read as one.
The counts are arm64's to the count (methods, bytecode, entries, helper sends, exits; json's helper
sends 5 apart), x86-64's code 1.2 times arm64's bytes; the loops' larger gain than on the release
machine and the compile times (7.6 to 11.8 µs a method) were not looked into (D75).

## Implementation notes (slice WS-J4: Level 0 left interpreted, recorded, 2026-12-05)

F's J4 row, D.4 (b) as the administrator decided it (D164, question 3), built on the branch
`ws-j4-k64` from main 0a3e638f. No code path changed: the slice checks that a `--level0` session
runs no compiled code, records it with two tests that read the JIT's own counts, and says what the
command line does with both flags. D.4 (a) is not built and stays open.

**Every way into compiled code, checked** (on 0a3e638f):

- *`run_for`'s dispatch* (`mt-interp`'s `lib.rs`): a shell first (`run_speculative`), then a
  process with `Process.txn` (`InAttempt`), then `World::level0` (`run_level0`: `Level0` or
  `Level0Chain`), and only then `World::jit` (`run_jit`). The Level 0 form is the session's, stored
  once before anything runs (`Session::over_with`) and never again: no primitive writes it.
- *`run_jit`* is crate-private and called from `run_for` alone. Inside it, `Jit::run` — the one
  function that executes compiled code — is called by `run_compiled` alone; `Jit::compile` by
  `jit_compile`, reached through `jit_entry`, which `run_compiled` and the runtime's `top_entry`
  call, the latter a callback of `Jit::run`, already inside compiled code; `send_for_jit` by the
  runtime's `send`, likewise. A worker's `Jit` is made by `make_jit`, called by `run_jit` alone.
- *The one-step API* (`Interpreter::step`, `run`: the boot loop, the kernel-image tests) has no JIT
  arm.
- *A closure's activation, a primitive's sends, `perform:`, callbacks*: the block primitives,
  `perform:withArguments:` (a flat re-dispatch through `Interpreter::send`), the marker methods,
  a structured child's callback entry (`activate_member_entry`, `SafeCallable >> privateCallback:`)
  and the exceptions' handler runs push interpreter frames and return to the step loop of the mode
  the quantum's dispatch chose; none calls into `mt-jit`. Inside compiled code a block's activation
  is a compiled send, which exists only under `run_jit`.
- *A process created inside a Level 0 session* — a future, a task, a structured child, an actor's
  turn, Level 0's own shells — is admitted to the executor, whose one call into the interpreter is
  `run_for` (`executor.rs`), dispatched by the session's flag as every other process is; a shell
  runs in `Speculative` before the JIT is tested.
- *Every other entry point of `mt-jit`*: only `mt-interp` depends on the crate. `Region::new` is
  `World::enable_jit`'s, which a `--level0` session with `--jit on` still calls, so the region is
  made — its trampolines published, nothing compiled into it — and C.1's notice is given where the
  system refuses it, as without `--level0`; `manytalk` reaches `mt-jit` only through `mt-interp`'s
  re-exported constants and the counts' report (`jit::stats_from_env`, `report_from_env`).

**The tests.** `mt-interp`'s `jit::a_level0_session_runs_no_compiled_code` runs the J1a doits —
which compile under the JIT alone — with Level 0's candidates (`30 factorial`, `gcd:`, a loop of
factorials), `perform:`, a future and `parallelCollect:` beside them, under one worker of the
parallel executor with the JIT on and each Level 0 form: every answer is the JIT-off answer, Level
0 issues attempts, and the JIT's counts (`mt_interp::jit::take_totals`) stay at zero — compiled,
entries, `run_jit`'s interpreter steps, helper sends and exits of every cause —, the code table is
empty (`Region::entries`) and the region's bytes are its trampolines' (`Region::used`). The same
doits under the JIT alone compile and enter code (more than 50 methods, 100 entries), so the counts
read are live. `manytalk`'s `jit::a_level0_session_with_the_jit_on_runs_no_compiled_code` runs a
doit of the same kinds through the binary under `--level0` and `--level0=broad` with `--jit on`, on
one worker and on four: the reference executor's answer, and `MANYTALK_JIT_STATS`' line names
`compiled=0`, `entries=0`, `interpreted=0` and `helper_sends=0`; `--jit on` alone compiles the doit
where the JIT compiles. A seeded change outside the commit — `run_for` testing the JIT before
Level 0 — fails both: the first with 212 methods compiled and 15 626 entries in the restricted form,
the second at `compiled` under `--workers 1 --level0`.

**The command line.** `--level0` (either form) with `--jit on` under the parallel executor is
accepted and runs interpreted, with no usage error and no notice of its own — C.1's notice that the
JIT is off still appears where the system gives no code region, Linux for one —: `docs/use/cli.md`'s
`--jit` row and its section "The JIT" say so. Under the reference executor `--jit on` stays B.8's
usage error, with `--level0` or without. No reading was taken: no flag-off path changed (the
slice's changes under `crates` are the two tests, three comments and `manytalk help`'s `--jit`
text, which since the review names x86-64 on Windows and `--level0` too).

On the administrator's Windows machine (slice WS-W6, 2026-12-05, the whole `scripts/check.sh` on
main ca011c3f, debug test binaries, untimed) both tests ran whole and passed: there
`region_available` asserts the region and `--jit on` alone must compile the doit, as on macOS on
arm64, so neither returns early. The check passed, exit 0, in 37 minutes (10:02:54 to 10:40:16 by
`date`), the JIT's differential and stresses among its steps (308 s); the two golden checks printed
their skip, no assembler being installed there, as at WS-J2b's visit.

## Implementation notes (slice WS-J3a: the ownership test made cheap, 2026-12-05)

F's J3, its first part (D.3: "J3 therefore makes the ownership test cheap first, a change that
serves the interpreter too"): `Attempt::owns` made cheap in the interpreter, no compiled code; the
JIT, `--jit` and `mt-jit` unchanged. Built on the branch `ws-j3a` from main 0a3e638f.

**The measurement first** (2026-12-05 01:50–02:00, untimed counts, the slice's records): WS-J0A's
attempt-`Plain` row (`Plain`'s loop inside one `Transaction atomic:`, its objects allocated
inside, `manytalk run --eval` under the reference executor as WS-J0A ran it), counted by a scratch
build of main with counters in the test, the refresh and the heap's attempt paths. Per 100 000
iterations:

| event | count | an iteration |
|---|---:|---:|
| `owns` calls (all hits, no layer) | 559 077 | 5.59 |
| ranges held at a call, mean (max) | 1 030 (2 189) | |
| ranges scanned before the hit, mean | 453 | 2 531 |
| refreshes (a stamp changed by the worker's `changes`) | 17 883 | 0.18 |
| ranges rebuilt by the refreshes | 18.4 M | 184 |
| attaches = detaches | 13 845 | one a 1 024 steps |
| attempt chunks opened, every one of the first size (1 024 words) | 4 546 | |
| attempt allocations, words | 4 551, 154 733 | 0.046, 1.5 |

Instructions retired (`/usr/bin/time -l`'s count, not a time; the difference of 200 000 and
100 000 iterations, medians of three): `Plain` 56 319 an iteration, attempt-`Plain` 78 121.
**Where the time went**: neither the stamp's compare nor the call — the linear scan, 2 531 range
compares an iteration over about 1 030 ranges, and the refreshes, 184 ranges rebuilt an iteration
under the chunk table's lock. Both scale with the number of ranges, and that number was an
artifact: the reference executor runs a process one quantum a run, `end_run` detaches the attempt
(ADR-019 B.8) and the next run attached it again with no TLAB, so nearly every allocation of the
attempt opened a fresh first chunk while 97 % of the label's chunk words stayed unused, the ranges
growing by one an allocation until a collection, which the waste brought on sooner. (Under
`--workers 1`, 64 quanta a run: 217 chunks and ranges.)

**The design** (chosen by the measurement; ADR-019 B.8 and C.2 and ADR-020 A.5 amended, their
amendments of slice WS-J3a):

- *The heap keeps a label's TLAB across its detach* (`mt-heap`'s `alloc.rs`). `Heap::end_attempt`
  keeps the popped allocation frame — chunk, top, end, the next chunk's size — in the worker's
  state, the four live labels' detached last (`WorkerState::detached`, a fixed array: the detach
  stays allocation-free inside a rollback's `NoAllocZone`; a commit or a discard gives the label's
  frame up, the review's fix below); `open_label` takes the label's frame back
  when the label is attached again on that worker before a collection, its chunk checked under the
  chunk table's lock (still the label's, undiscarded, top and end as left), and otherwise opens a
  fresh frame as before. B.8's own option, "carrying the open chunk in the record", was not taken:
  the record would carry a heap frame through `mt-process`, and every site that attaches or
  detaches a label — the executor's runs, the layers, a family's members, Level 0's attempts —
  would pass it on, an interface change through the interpreter; kept in the worker, the heap's
  interface and the record are unchanged, a label's first attach takes no lock, and a resumed one
  takes the chunk table's lock once, where it used to take it to open a chunk. A migration still
  opens a fresh chunk (the parallel executor runs a process up to 64 quanta a run).
- *The record's test: the range of the last hit, then halving* (`mt-process`'s `ChunkRanges`). The
  heap answers a label's ranges in address order and disjoint (A.5's sorted lists; checked in
  debug builds at every refresh, never sorted or merged), so `contains` tries the range of its last
  hit and otherwise searches by halving (`partition_point`, out of line), a hit remembering its
  range; equality ignores the hint. The answer is the scan's, exactly; its cost O(1) while the hits
  stay in one range and O(log n) at worst, where the scan's was O(n).
- *Not chosen*: an address-indexed map from a word's chunk to its label in the heap, the brief's
  example — O(1) without ranges or refreshes, but every collector path (the copy, the parallel
  copy, the slides and their shadows, the image's load) would have to keep it, a larger change to
  the chunk table than the cause needs, and it would leave the 97 % waste and the collections it
  brings in place.

**After** (the slice's build against main's, both release builds of `git archive`s, untimed):
instructions retired an iteration (`/usr/bin/time -l`'s count, the difference of two iteration
counts, medians of three; the compiler's outside row five, the builds alternating run by run),
under the reference executor as in step 1:

| row | main 0a3e638f | `ws-j3a` | slice / main |
|---|---:|---:|---:|
| `Plain` (100 000 → 200 000) | 56 324 | 56 333 | 1.000 |
| attempt-`Plain` | 77 873 | 57 724 | 0.741 |
| the compiler (WS-J0A's A1, 2 → 6 passes) | 1 505.0 M | 1 503.0 M | 0.999 |
| attempt-compiler | 1 983.6 M | 1 525.8 M | 0.769 |
| WS-L2.2's D1, a write missing (1 M → 2 M writes) | 10 599 | 8 161 | 0.770 |
| D1, a write hitting | 13 987 | 12 583 | 0.900 |

The attempt's own cost over its outside twin falls from 21 549 instructions an iteration (+38.3 %)
to 1 391 (+2.5 %) on `Plain`, and from +31.8 % to +1.5 % on the compiler. A counting build of the
heap's half (step 1's counters): the attempt-`Plain` row's label holds 8 chunks, 1 Ki words
doubling to 64 Ki, and at most 8 ranges, where it held 4 546 chunks and up to 2 189 ranges per
100 000 iterations. These are counts, not times; the timed rows wait for the hold.

**The guarantees of `owns`' and `owns_innermost`'s rustdoc, each with its test** (`mt-process`'s
`attempt.rs` unless named):

- exact answers: `the_check_answers_the_scan_at_every_edge` (the hint and the search against the
  linear scan over 1 000 ranges — every first and last word, every end, the gaps, below and above —
  in three probe orders, the hint on every range and out of bounds, touching ranges, an immediate,
  no range, one range over the whole space) and
  `the_test_answers_the_chunk_table_through_runs_layers_relabels_and_collections` (over a real
  heap, after every step, both predicates against the chunk table's `Heap::attempt_of` for every
  object);
- layers: the latter (both predicates with up to two open layers) and the existing
  `the_two_predicates_tell_the_labels_of_the_record_and_its_layers_apart`;
- relabels into a label and discards: the latter (layers merged into the enclosing label, layers
  discarded), `alloc.rs`'s `a_relabel_advances_the_workers_stamp` (unchanged) and
  `a_kept_frame_is_resumed_only_where_it_may_be` (a relabelled or discarded label's kept frame
  never resumed);
- a family member's establishment on another worker: the latter's last part (a member label
  opened, filled and relabelled into the record's on worker 1; `invalidate`, then the test finds
  its object);
- collections and the semispaces taking turns: the latter (a collection every eighth run) and the
  existing `an_attempts_own_objects_are_told_by_the_ranges_of_its_chunks` (two collections back
  into the starting semispace);
- `AllocRequest::outside_attempt`: the latter (an object outside the attempt in most runs, while
  the label continues its chunk);
- the heap's resumption (`alloc.rs`): `a_label_attached_again_continues_in_the_chunk_it_left` (60
  runs, one first chunk; chunks doubling across runs),
  `a_kept_frame_is_resumed_only_where_it_may_be` (after a collection, a relabel, a discard, the
  oldest of five; a nest of three labels all continuing) and
  `a_label_resumes_its_frame_only_on_the_worker_that_kept_it`; WS-F4.3's interleaving test asserts
  its interleaving now that a label continues its chunk.

**What J3b inlines.** The test stays one Rust function, `Attempt::owns` (and `owns_innermost`).
Its common path is a non-reference test, the stamp's compare (the record's `Option<AttemptStamp>`
against the worker id, the heap's collection count and the worker's change count) and the hint's
range, two compares: about fifteen instructions, which J3b's compiled `InAttempt` mode can emit
inline at a store once the record's and the heap's fields have fixed offsets (`#[repr(C)]` or
`offset_of!`, as B.10 fixed the frame record's); it calls the function out of line on a stamp
change (the refresh), a hint's miss (the search) and for the layers' labels.

**Flag off.** No function on `Plain`'s path outside attempts or on the allocator's fast path
changes (`reserve`'s fast path, `alloc_with`, `step::<Plain>`, the barrier); `WorkerState` gains
its array, read only by `open_label`, `end_attempt` and `forget_chunks`. `Plain`'s instructions
retired are the same on both builds (56 324 and 56 333 an iteration), and so are the compiler's
outside an attempt (1 505.0 M and 1 503.0 M): the flag-off guard rows were skipped, as the brief
allows when neither `Plain` outside attempts nor the allocator's fast path changed.

**The checks** (2026-12-05 02:40–03:05, the release machine beside other work, every step after
the measuring lock): fmt; `cargo test -p mt-heap -p mt-process` (311 passed, 1 ignored) and
`-p mt-interp -p mt-core` (289 passed); the transaction suites `tx_rows`, `tx_families`,
`tx_grants`, `tx_stress`, `shared_cells` (the last four with `tm_support`), `level0_rows`,
`level0_model`, `level0_chain_model` and `family_model` (95 passed, 3 ignored, as on main);
`alloc.rs`' tests under `MANYTALK_GC_STRESS` at 2, 3, 5, 7, 11, 50 and 200 (the new ones; the
existing `a_nested_label_opens_with_a_small_first_chunk_doubling` fails under the stress on main as
on the branch, an assertion of chunk sizes no collection may interrupt, left as it is); the image
suite on the release binary under both executors (2 009 passed, 130 skipped, as on main),
Conformance-LevelZero under `--level0` and `--level0=broad` with Example 20 under both, and the
verifying binary (barrier-verify, heap-verify, frozen-verify) over the image suite under
`MANYTALK_GC_STRESS=10000` with the region formed, under the reference executor and at 15 workers
with `--gc-compact always` (no store bypassed the site, every heap verified); clippy at the default
features for macOS and `x86_64-pc-windows-msvc`, and with `level0-bound`, `alloc.rs`' feature;
rustdoc with warnings as errors; `tools/docs_check.py`. No `unsafe`, no dependency.

**The review's findings, fixed on `ws-j3a`** (2026-12-05; the independent review of hand-back 1:
nothing blocking, the ownership answers exact):

- *Finished labels' kept frames.* The detach kept a frame before every commit and rollback too, and
  neither dropped it, so four short attempts committed a quantum beside a long one pushed the long
  one's frame out (the reviewer's probe: 11 chunks in 11 quanta). `Heap::commit_attempt` and
  `Heap::discard_attempt` now drop the label's kept frame on their worker
  (`WorkerState::drop_detached`), and every detach drops, under the chunk table's lock it takes
  anyway, the kept frames whose chunk the table no longer shows as their label's — a label finished
  on another worker (`drop_finished`); a new frame takes a free entry before it pushes the oldest
  out. The module doc, ADR-019 B.8's and ADR-020 A.5's amendments say what holds: four live labels
  a worker, and beyond them the oldest falls out and opens a fresh chunk at its next attach, as
  before the slice. Tests: `finished_labels_give_their_kept_frames_up` (the probe: one chunk in 11
  quanta beside 44 short attempts; four committed through another worker; a finished label's id
  reused) and the commit's and discard's drop in `a_kept_frame_is_resumed_only_where_it_may_be`.
- *The lists' order is load-bearing.* `space.rs`' doc and WS-F4.3's note in ADR-020 said nothing at
  run time relied on it; the halving search does. Both corrected, ADR-020's amendment says so, and
  debug builds now check it where `ChunkTable::replace` takes a collection's table and where
  `Heap::attempt_chunk_ranges` answers a label's ranges, beside `ChunkRanges::refresh`'s check.
- *Tests the review found missing*: a relabel into a label while its frame is kept, then its
  resumption (`a_label_relabelled_into_while_its_frame_is_kept_resumes_it`, its list interleaving
  with the child's and sorted); `resume_tlab`'s top and end checks rejecting
  (`a_kept_frame_whose_chunk_moved_on_is_not_resumed`); and `alloc_in_enclosing_label` with a
  collection between the layers' detach and their re-attach
  (`contexts_reified_inside_a_layer_for_its_enclosing_label_survive_a_collection_between` in
  `mt-interp`'s `tests/transactions.rs`, a layer merged and a layer discarded, under collector
  stress at every allocation; a probe confirmed the path runs four times a pass, each allocation
  collecting). The resumption's tests run on a heap without collector stress and assert that no
  collection came unasked, so that `MANYTALK_GC_STRESS` skips none of their assertions; a
  collection's case is a test of its own.
- *K65* (slice WS-K65, a commit of its own): `a_nested_label_opens_with_a_small_first_chunk_doubling`
  failed under `MANYTALK_GC_STRESS` on main too — the chunk-size cap rises with the threshold at each
  collection and the test compared every chunk with the cap read at its end; it now records the cap
  at each chunk's opening.

*The checks after the fixes* (2026-12-05 03:43–04:20, on 8526e0f3, every step after the measuring
lock): fmt; `cargo test -p mt-heap -p mt-process` (314 passed, 1 ignored) and `-p mt-interp -p
mt-core` (290 passed); the transaction suites as before with `level0_model` (95 passed, 3 ignored);
`alloc.rs`' tests under `MANYTALK_GC_STRESS` at 1, 2, 3, 5, 7, 11, 17, 50 and 200, `mt-heap`'s
whole library at 3 and 50, and `mt-interp`'s `tests/transactions.rs` (34 passed); on the release
binary Conformance-Transactions, Conformance-ClosedChildren, Conformance-TransactionLocal and
`NestedTransactionTest` under `MANYTALK_GC_STRESS=50` under both executors, Conformance-LevelZero so
under `--level0` and `--level0=broad`, the image suite under both executors (2 009 passed, 130
skipped) and the verifying binary under `MANYTALK_GC_STRESS=10000` as before; clippy for macOS,
`x86_64-pc-windows-msvc` and `level0-bound`, rustdoc, `tools/docs_check.py`. One run of `mt-heap`'s
whole library under the stress at 50 stopped after ten minutes in an existing test that allocates
outside any attempt and reads no stress setting (`auto_tests`'
`a_request_that_fits_after_the_collection_it_leads_is_served_beside_refilling_workers`: the test's
thread joining its workers inside `Heap::idle` while one of them, leading a collection, waited for
the others to park — a worker joined first seems to hold its attachment, a race of the test under
the machine's load); stopped by its pid, the rerun passed (227 in 29 s). Left to the integrator.

**The readings** (RESULTS.md's section "J3a: the ownership test (WS-J3a)", "The hold"; the rule in
the slice's records before any timed number, the integrator's word after the review): one hold,
the slot from 05:40; no 60 s below 5 % came (another slice's tests ran), so after 30 minutes the
hold took the measuring lock inside its slot (06:16) and ran under D150's form from 06:28:34 to
06:37:40, every reading under load (51 of 91 runs read at 5 % or more and run again). Main
0a3e638f against `ws-j3a` 8526e0f3, both from `git archive`s: WS-J0A's attempt-`Plain` row 3 079 →
2 164 ms, **0.703**; `Plain` 2 128 → 2 130 ms, 1.001; the compiler inside an attempt 1 597 →
1 183 ms, 0.741, outside 1 163 → 1 153 ms, 0.991 (spreads 2.4 to 2.8 %). An attempt's own cost over
the same loop outside falls from 1.447 to 1.016 on `Plain` and from 1.373 to 1.026 on the
compiler. `tx_costs`' rollback and detection rows, short attempts of at most one chunk, read 0.986
to 1.020 inside, as stated before the numbers.

## Implementation notes (slice WS-J3b1: the `InAttempt` mode compiled on arm64, 2026-12-05)

F's J3, its second part (D.3), the first of three (J3b1 arm64 and its tests, J3b2 x86-64, J3b3 the
gates and the readings). Built on the branch `ws-j3b` from main ca011c3f after a design note and its
independent review (the slice's records); the integrator's word of 10:43 settled the design's
questions. In two commits: the mode's separation with conservative exits, then the inline paths.

**The mode's identity** (`mt-jit`). `CodeMode` (`Plain`, `InAttempt`) is a parameter of the
templates (`compile`'s last argument) as `M` is of `step::<M>`. A code-table entry is a method in
one mode — `Entry.mode`, the table's and each worker's index one per mode
(`Jit::find_or_add(hash, mode, …)`) —, so a method compiled for both is two entries, recorded
twice in the world's weak array, each mirrored and flushed as before; `Compiled.mode` and
`EntryPoint::mode` carry it on. The stamp: bit 31 (`MODE_BIT`) of a frame's `jit_flush` and of the
context's flush word marks `InAttempt` code (B.10 and ADR-003 amended). Flush counts leave it free:
`next_flush_count` masks the process-wide counter to 31 bits and skips 0 (`flush_count_of`), the
counter wrapping through the bit — the review's note 8: a loop skipping half the range would spin
2^31 times there — so a count recurs after 2^31 tables and flushes. `Jit::run` writes
`flush | mode.bit()` into the context, so the compiled send's stamp of its callee (`ctx.flush << 32
| index`) and the compiled return's 32-bit compare of its caller's field carry the mode unchanged;
the helpers compare the flush count without the bit (`Ctx::table`). `Jit::stamp` and
`Jit::current` are the turn's half, which `run_jit`'s look uses: a frame stamped in the other mode
is looked up again.

**The run** (`mt-interp`). `run_jit::<M>`, `run_compiled::<M>`, `jit_entry::<M>`, `Rt<M>` and
`send_for_jit::<M>` are generic over the mode, `Mode::JIT` naming the compiled one (`None` for
Level 0's modes). `run_for`'s attempts' arm calls `run_in_attempt` — out of line as
`run_speculative` is (the review's note 9), `run_mode`'s shape `(heap, process, &mut u32) -> Step`
with the unspent budget given back, so that TESSERA's clamp (`run_metered`) calls it
where it called `run_mode::<InAttempt>` (the integrator's Q5/Q6) —, which runs
`run_jit::<InAttempt>` with the session's JIT on, outside Level 0 (D.4 (b): `Process.txn` is tested
before `World::level0`) and where `mt_jit::COMPILES_IN_ATTEMPT` (arm64; x86-64's attempts take
`run_mode::<InAttempt>`, never `run_jit`, until J3b2: Q7, the review's finding 5), else
`run_mode::<InAttempt>`. Without a JIT `run_jit::<M>` runs `run_mode::<M>` (the review's finding 1:
it ran `Plain`'s). A run is one mode: each turn of `run_compiled::<M>` first compares the mode with
`Process.txn` (and, inside, the attempt's record) and answers `Step::ModeSwitch` where they differ —
a family member's hand-in and re-execution change `txn` answering `Continue` (`families.rs`, the
review's note 7) —, and the runtime's send answers a `Continue` whose process changed mode as
`ModeSwitch` too, though main answers `switched` at every such send. `send_for_jit::<InAttempt>`
compares the attempt's code epoch first and retries (B.10), then runs `send_at::<InAttempt>`'s
prelude, lookup and activation, the effect gate and `fun_in_attempt` of a primitive (H.1) with it.
A primitive that answers `ModeSwitch` from compiled code — `atomic:` sent from `Plain` code — ends
the run through the helper (`EXIT_RESULT`, the step kept), and `run_compiled` hands it to
`run_for`, which dispatches again: main's path, now tested. The budget is B.3's: compiled code
charges what it runs, `left` falls to `(left − consumed).max(0)` — 0 after an overshoot, never a
wrapped value — and the run ends at the first poll past it.

**The templates, the first commit's conservative form** (arm64). Where `step::<InAttempt>` does
more than `step::<Plain>`, `InAttempt` code exits to it before the instruction (`EXIT_STEP_INSTR`,
`attempt_exit`): `jumpBackward` (the code epoch), `pushGlobal` (the epoch at a sealed binding),
`storeReceiverVariable` and `storeOuterTemporary` with their pops (the ownership test and the undo
log, C.2, C.3). Each is followed by an entry point (`can_miss`, a backward jump's target), so
compiled code takes the next instruction over. Sends go through the helper alone, no inline cache
read or filled (`NO_SITE`). Everything else is `Plain`'s template: the reads, which go through the
same access check; temporaries; the special selectors (arithmetic, comparisons, identity: no store);
`createBlock`; the returns, with the mode in their stamps. Class-side slots, `var` bindings,
shared regions and global stores already miss or exit in `Plain`'s templates (the design's §2.4).
x86-64's `compile` refuses the mode (`CompileError::Unsupported`).

**The templates, the second commit's inline paths** (arm64; the design's §2, the integrator's Q1 and
Q2, the review's findings 2 and 4). The exits of the first commit are gone (`attempt_exit`); the
mode's differences are inline, their slow halves out of line:

- *What compiled code reads of the attempt* (`AttemptView`, `Runtime::attempt_view`): the code
  epoch the attempt began under and the window, copied into the context (`attempt_epoch`,
  `own_lo`, `own_hi`) at `Jit::run` and in `back_into_code` after every helper — the only places
  where the record, its label's ranges or the stamp can change while compiled code runs (a chunk
  opens, a collection runs, a layer opens or closes only in Rust, inside a call; the design's
  §2.3, 4). `Rt<InAttempt>` answers the record's `code_epoch` and, while the innermost label's
  ranges are current under the worker's stamp, their range of the last hit
  (`Attempt::innermost_chunks`, `ChunkRanges::hint_range`); the trait's default knows nothing (an
  epoch no session reaches, no window), so every compare fails and every store goes out of line.
  J3a's fixed offsets into the record were not needed (Q1): no stamp moves inside compiled code.
- *The code epoch* (ADR-019 B.10): an inline cache's hit compares the attempt's epoch with the
  session's beside the cache's own (three instructions; a change takes the helper, whose
  `send_for_jit::<InAttempt>` retries the attempt); a backward jump compares after its poll, in the
  interpreter's order, and exits at the jump with the poll's charge given back
  (`stub(pc, EXIT_STEP_MISS, -1)`, finding 4), `step::<InAttempt>` retrying; `pushGlobal`'s
  barrier compares on its `VALUE` branch, a sealed binding's (`IMMUTABLE` is `VALUE`), a change to
  the step stub. Sends use their inline caches again, filled by the helper with the callee's
  `InAttempt` entry.
- *The owned stores* (ADR-019 C.2, C.3): `storeReceiverVariable` after the barrier's admission and
  `storeOuterTemporary` after `outer`'s checks test the object (`x0`, the oop) against
  `[own_lo, own_hi)` — two loads, two compares — and store inline inside it: the innermost label
  allocated the object, `log_owned` would log nothing. Outside, the store's out-of-line half
  (`SlowStore`) calls `helper_store` under `createBlock`'s discipline (Q2, finding 2): the charge
  flushed with the store's own and the frame's `pc` the store's before the call; the helper asks
  `Runtime::owned_store` — `Rt<InAttempt>`'s is the interpreter's `rt_set_owned_slot` through
  `M::access` (the slot's check, a completed value refused, the shared-tag refusal, the
  ownership test and the undo entry with its filter) — and on a store pops when the instruction
  pops and sets the `pc` to the next instruction's, answering 0, so that compiled code goes on
  (the register's charge given back, the two halves joining with the same pending charge) or,
  after a flush meanwhile, leaves with the frame as the interpreter would; on a refusal nothing is
  stored, the store's charge is given back and `EXIT_STEP_MISS` leaves the instruction to the
  interpreter. A store made is never left to the interpreter to make again — its undo entry would
  log the new contents as the old —: the helper asserts the frames and operands as they were. The
  helper allocates nothing managed, so it is no collection point. Under `STORE_SITE_OBSERVED`
  builds the inline store still misses (B.5) and the helper's store is the interpreter's
  `set_slot`, observed. `Stats::helper_stores` counts the helper's stores
  (`MANYTALK_JIT_STATS`).
- *The window's finding*: the range of the last hit alone ping-ponged — an `OrderedCollection`'s
  `addLast:` stores into the collection, its `at:put:` into the array in the label's next chunk,
  so the hint moved at every store and 2 745 of 3 000 stores into the attempt's own collection
  went through the helper. A label's chunks mostly lie back to back (each a doubling of the
  last, ADR-020 A.5), so `ChunkRanges::refresh` now joins touching ranges (ADR-019's amendment):
  the same addresses, fewer ranges, the hint's range holding them; 3 of 3 000 then, and 1 for the
  outer temporaries' case. Chunks apart still ping-pong; a second window is the next step should a
  reading show it.

**The assertions** (debug builds, the integrator's Q4, the review's finding 3: only where execution
goes on in compiled code, against the code's own mode): `Jit::run`'s entry (`process.txn` set
exactly for `InAttempt` code), `back_into_code` where a helper's answer is 0 or a code address, and
`helper_send`'s callee (its mode the running code's). An exit asserts nothing — a send of `atomic:`
ends a `Plain` run with `txn` set. A panic inside an `extern "C"` shim aborts, so the seeded failure
fires at `Jit::run`, which unwinds.

**The tests.** `mt-jit` (the review's finding 6, replacing the seeded failure (c1)):
`a_flush_count_never_carries_the_mode_bit`, `a_method_has_an_entry_of_its_own_in_each_mode`,
`a_frame_stamped_in_one_mode_is_looked_up_again_in_the_other`, and
`a_compiled_return_into_a_caller_of_the_other_mode_exits` (a linked return into a caller stamped in
its own mode, an exit into one of the other, both ways). `mt-interp`'s `tests/jit.rs`: the doits
gain eighteen inside attempts — loops, sends, recursion, the kernel's sort and printing,
exceptions, `ensure:`, `atomic:` from a compiled loop, rollbacks of older objects and outer
temporaries, `atomicNested:` layers, a non-local return out of an attempt, errors inside one — run
with the JIT off, on and under the exit stress, under a small code budget and under both Level 0
forms (the counts at zero; the control enters `InAttempt` code); the step counts and the collection
stress gain attempts; the reference executor runs attempts interpreted;
`a_worker_without_its_jit_runs_an_attempt_in_its_own_mode` (finding 1);
`a_mode_switch_from_compiled_code_goes_back_to_run_for` (fifty `atomic:` from a compiled loop in
one quantum, every one an `EXIT_RESULT`, `InAttempt` code entered between); and
`a_code_change_retries_an_attempt_running_compiled_code` (the epoch bumped between quanta during a
loop without sends: the steps within 5 % of the interpreter's, where a missed compare would about
double them). `manytalk`'s Level 0 test runs an attempt beside its doit, its control reading
`attempt_entries`. The test binary's registry gains `mt-tx`'s primitives. **Seeded failures**, each
run and failing, then reverted: `run_jit`'s fallback back to `Plain`'s interpreter (the withheld
worker's rollback answered 3, not 1); `jumpBackward` not exiting in `InAttempt` code (1 041 180 steps
against the interpreter's 575 042); the debug hook `jit_seed_plain_in_attempt` (the seeded failure
(c2): the look of `run_jit::<InAttempt>` made in `Plain`'s table), whose `Plain` entry inside the
attempt the entry's assertion stops (`plain_code_entered_inside_an_attempt_is_caught`).

The second commit's tests (`mt-jit`, arm64): `a_store_outside_the_window_goes_to_the_runtime`
(inline inside the window, through `owned_store` with no window or one ending at the object or
starting past it, the frame, operands and charge the same), the integrator's flush inside the
helper in `a_refused_or_flushed_store_leaves_the_frame_as_the_interpreter_would` (refused: nothing
stored, the operand kept, the `pc` the store's, only the instruction before charged; stored with a
flush meanwhile: `flushed`, the value popped, the `pc` the next instruction's, the store charged),
`a_backward_jump_exits_when_the_code_epoch_changed`,
`an_inline_cache_hit_compares_the_attempts_code_epoch` (a method sending itself: one send through
the runtime with the epochs equal, every one with them different) and
`a_sealed_binding_read_compares_the_attempts_code_epoch`; `mt-interp`'s
`an_attempts_stores_into_its_own_objects_go_inline_and_into_older_ones_through_the_helper` (an
`OrderedCollection` and an outer temporary, each made inside the attempt and before it: 3 and 1
helper stores of 3 000 against 3 027 and 3 001, the answers the interpreter's); `mt-process`'s
range test gains the join (one range for 2 000 objects, the window holding each). The epoch retry
(`a_code_change_retries_an_attempt_running_compiled_code`) now runs through the backward jump's
inline compare, still within 5 %. **Seeded failures**, each run and failing, then reverted: the
window always missing (S1: the inline case's runtime stores 1, not 0; the interpreter's own
collection 3 030 helper stores); no window test, every store inline (S2: the window and flush
tests, and the differential doit whose rollback undoes an older `OrderedCollection`'s `addLast:`
answers 3 for the interpreter's 1 — no undo entry); the helper not advancing the `pc` (S3: the flush
case leaves the frame at the store, `pc` 1 for 3); a refusal without the charge given back (S4: 2
steps charged for 1); no compare at the backward jump (S5: the loop runs on, `EXIT_BUDGET`; the
epoch retry's 1 041 180 steps against 575 042); none at the cache's hit (S6: one send through the
runtime with the epochs different); none at the sealed read (S7: the value pushed).

**The checks** (2026-12-05 10:50–11:15, every heavy step after the measuring lock's test, targeted
as D137 asks): `cargo test -p mt-jit` (28 passed), `-p mt-interp --test jit` (13), `-p manytalk
--test jit` (4); clippy for macOS with the default features and `interp-stats` and for
`x86_64-pc-windows-msvc`; rustdoc for both targets; and on the release binary, the image suite
under the reference executor and under `--parallel --jit on` paired by `tools/level0_diff.py
results` (2 139 outcomes, every one the oracle's; `attempt_compiled=2 222`,
`attempt_entries=333 320`), and the gates' stress lane — the exit stress, a 1M code budget,
`MANYTALK_GC_STRESS=10000`, `--gc-frozen-code off` — paired the same way (2 139, every one the
oracle's; 28 085 flushes, `attempt_entries=5 175 619`).

The second commit's checks (2026-12-05 11:35–11:52, the same way): `cargo test -p mt-jit` (33),
`-p mt-process` (47), `-p mt-interp --test jit` (14), `-p manytalk --test jit` (4), and for the
joined ranges `mt-interp`'s library and its `transactions`, `transaction_export`, `level0` and
`structured` suites and `mt-tx`; clippy and rustdoc as before; the image suite under
`--parallel --jit on` (2 139 outcomes, every one the oracle's; `attempt_compiled=2 258`,
`attempt_entries=59 997` — a fifth of the first commit's, its exits gone —, `helper_stores=2 550`),
the stress lane (2 139, every one the oracle's; 27 960 flushes, `attempt_entries=4 852 317`), and
the verifying binary's lane — `barrier-verify`, `heap-verify` and `frozen-verify` in one build,
`--gc-compact always`, `--gc-frozen-code on` — paired the same way (2 139, every one the oracle's;
no store bypassed the site, none into the frozen region).

**The code review's fixes** (2026-12-05 12:00–12:40; nothing blocking, two should-fix items, two
notes). *A test gap*: no doit discarded an `atomicNested:` layer after a store compiled code makes
inline into an object the enclosing label allocated, and `Attempt::innermost_chunks` seeded to
answer the record's own ranges, not the layer's, passed every test (the reviewer's seed). The
doits gain the reviewer's four (an `OrderedCollection` and an outer temporary stored in a layer
then discarded, answering 1 and 1; 3 000 stores of an outer temporary in one, answering 100; a
layer merged, then 2 000 stores after it, answering 2 000) and the first three again with a read of
a `SharedRegion`'s Array first inside the layer. Only the second set fails under the seed (the
first answers 1 with the JIT off, 2 on): inside a layer the record's own ranges are current only
after an ownership test of shared storage (J.7's `owner_only`) refreshed them under the layer's
stamp — the layer's attach moved the stamp, and nothing else refreshes them — so without one the
window stays empty and every store goes through the helper. *Stale words*: `--jit`'s help and
`docs/use/cli.md` named the `Plain` mode alone, and `cli.md` still gave the stores, the global reads
and the backward jumps to the interpreter. *A note*: `ChunkRanges::hint_range`'s doc said "one of
the label's chunks", now its ranges; `refresh` keeps the hint where it was, a position the ranges
may have moved under or past, as before the slice — the inline window is only a place to look
(after a join or a shrink `get` answers `None` and the window stays empty until the next
out-of-line hit), so nothing on the flag-off path changes. *A note, untested*: a retry noticed at
a compiled send (`helper_send`: `retry_attempt` answers `ModeSwitch`, `Rt::send` ends the run) has
no integration test. The epoch moves only when code is installed: a doit cannot install code
inside its own attempt and then reach the send deterministically, and another process's install
lands wherever the scheduler puts it. The in-process test that bumps the epoch between quanta
(`a_code_change_retries_an_attempt_running_compiled_code`) meets the compare at a backward jump.
The send's compare is tested in `mt-jit` (`an_inline_cache_hit_compares_the_attempts_code_epoch`);
its retry path through `helper_send` is checked by reading alone.

**The flag-off guard rows** (RESULTS.md's section "J3b1: the flag-off guard rows (WS-J3b1)", its
rule fixed before any number): a first hold was void (13:54 to 14:02, a system daemon at about
three cores, two settle guards above 10 %). The second, run by the integrator with the slice's
driver, ran under D150's form under load (lock 16:26:40 to 16:39:41, the load's median 7.0 %): it
read `tx_costs`' rollback, detection and failures sections and, of the reference executor's ten
rows, `loop`, `send`, `SmallInteger`, `Float` and part of `object`; `Array`, `garbage`, `Plain`,
the two programs and the part on one worker were deferred at the slot's end. **No row is above
1.03 at both layouts**: the rows 0.978 to 1.011, the attempts' twins 0.979 to 1.047 inside and
0.977 to 1.042 outside, each above 1.03 at one layout alone; the empty transaction 1.027 and
1.012. A third hold read the rows left (17:40 to 18:20, D150's form under load, lock 18:11:41 to
18:18:43): `Plain` 1.011 and 1.001, `Array` 1.012 and 0.991, `garbage` 1.000 and 1.000, `object`
1.004 and 1.000 at L0 and L1, none flagged; the compiler and json, deferred there, were read by a
fourth (19:20 to 20:15, D150's form under load, lock 19:52:54 to 19:57:16): the compiler 1.001
and 0.994, json 0.989 and 1.003. Every row of the rule is read; none is above 1.03 at both
layouts.

## Implementation notes (slice WS-J3b2: the `InAttempt` mode compiled on x86-64, 2026-12-06)

F's J3, its third part (D.3), the second of three (J3b1 arm64 and its tests, J3b2 x86-64, J3b3 the
gates and the readings). Built on the branch `ws-j3b2` from main 6f22519c, after WS-J3b1's design
(its §6, "Both architectures") and its review, which cited x86-64's sites; no design note of its
own.

**The templates** (`compile_x64.rs`; arm64's of WS-J3b1, the same places, this architecture's
forms). `Cx` carries the mode and the out-of-line stores (`SlowStore`); `barrier` becomes
`barrier_in`, as on arm64, `Plain`'s bytes unchanged:

- *The code epoch* (ADR-019 B.10): an inline cache's hit compares `r8`, the session's epoch it has
  just compared with the cache's, with the context's `attempt_epoch` (one `cmp` with memory, a
  change to the helper); a backward jump compares after its poll (`attempt_epoch_check`: two loads —
  x86-TSO's load is an acquire load, arm64's `ldar` — and a `cmp` with the context's word) and exits
  at the jump with the poll's charge given back (`stub(pc, EXIT_STEP_MISS, -1)`, the review's
  finding 4); `pushGlobal`'s barrier compares on its `VALUE` branch (`r9`, free there), a change to
  the step stub.
- *The window* (ADR-019 C.2, C.3): `storeReceiverVariable` after the barrier's admission and
  `storeOuterTemporary` after `outer`'s checks compare the object in `rax` with the context's
  `own_lo` and `own_hi` — two `cmp`s with memory, `jb` and `jae` to the out-of-line half, no
  register clobbered — and store inline inside it.
- *The store helper* under `createBlock`'s discipline (finding 2): the charge, the frame's `pc` the
  store's, the object moved from `rax` to `r8` before `rax` takes the third argument, the slot in
  `r9`, `next | pop << 32` in `rax` — Microsoft's convention through the helper trampoline, the
  answer's buffer in `rcx`, the context in `rdx`, `r8`, `r9`, then the third argument above the
  shadow space; then `test rax, rax; jne` the method's exit (a refusal's `EXIT_STEP_MISS`), else the
  charge given back in `rdi` and a jump to where the inline store's half goes on.
- *The stamps* (x86-64's 835 and 907-908, as the design's review cited them): no change — the send
  writes `ctx.flush << 32 | index` and the return compares 32 bits, so the mode's bit travels as on
  arm64; `a_compiled_return_into_a_caller_of_the_other_mode_exits` now runs both modes here.
- *The unwind data* (WS-J2c): nothing new in the trampolines — the store helper is called through
  the helper trampoline, as `createBlock`'s and the send's are —, and compiled code still never
  moves `rsp`, never `call`s, and reaches the trampolines by `jmp` through a register; the code's
  range from the `int3` before it covers the new code with the entry's depth.

**The gate goes** (the brief's choice: true on x86-64, or gone). `mt_jit::COMPILES_IN_ATTEMPT` and
`CompileError::Unsupported`, its refusal, are removed: both architectures compile both modes, and a
constant true everywhere would test nothing. Its readers: `mt-interp`'s `run_in_attempt` (now
`world.jit() && !world.level0() && process.attempt.is_some()`), `mt-jit`'s tests (the attempt tests,
no longer `cfg(not(target_arch = "x86_64"))`; `a_method_has_an_entry_of_its_own_in_each_mode` and
the linked-return test unconditional) and `mt-interp`'s `tests/jit.rs` (the attempts' counts
asserted on both architectures).

**The tests.** On every system: the cross-architecture test compares both modes (3 000 generated
methods, each in `Plain` and `InAttempt`: the same entry points, depths, continuations and
refusals); the golden listing (`golden/x64.lst`) gains "every template" and "a loop under the exit
stress" in `InAttempt` — its `Plain` sections and the trampolines unchanged, line for line —, and
`tools/x64_golden_check.py` matches its 108 goldens and the listing's 9 013 instructions with clang
and llvm-objdump; `the_x64_attempt_templates_compare_the_epoch_and_test_the_window` counts, in
"every template", five epoch compares (three caches' hits, the backward jump, the sealed read), four
tests of each end of the window and four store-helper calls in `InAttempt`, none in `Plain`, and
since the review's should-fix (the fifth commit) reads the branch after each compare — `jne` after
the epoch's, `jb` after the window's low end, `jae` after its high end —, as the golden listing is
written by the same code and a signed branch in the window would pass the running tests too (user
addresses below 2^47): `ja` seeded at the high end and `jl` at the low end each fail it. On Windows
on x86-64: `mt-jit`'s running tests of WS-J3b1 (the window, a refused store and a flush inside the
helper, the three epoch compares, the mode bit at the linked return) and the synthetic unwind test,
which walks every instruction of both golden methods in both modes.

**Seeded failures** (on the administrator's Windows machine, a clone of its own, `mt-jit`'s running
tests under each, then restored): the window always missing (X1: the inline case's runtime stores 1,
not 0); no window test, every store inline (X2: with no window, and with the runtime refusing, the
store made inline, the runtime never asked); no compare at the backward jump (X3: the loop runs on
to the budget), at the cache's hit (X4: one send through the runtime with the epochs different), at
the sealed read (X5: the value read inline); the slow store's charge not given back after a store
(X6: 4 steps charged for 2). Each failed the test of what it took out (exit 101), and no other.

**arm64 and the flag-off path.** *Same bytes* (J2a's check, a scratch test included into the base's
and the head's `mt-jit` by a temporary line): 45 000 generated methods (three seeds) hash the same
on 6f22519c and here for arm64 `Plain`, arm64 `InAttempt`, x86-64 `Plain`, and both trampolines;
only x86-64 `InAttempt` differs, refused there (`Unsupported`), compiled here with the same refusals
as the other three (30, 29, 16 of each seed's methods). *The flag-off path*, from the diff: `mt-jit`
runs only with the JIT on; `mt-interp`'s change is `run_in_attempt`'s condition, which on arm64 was
already `true && …` (the same code) and on x86-64 gains arm64's test of the JIT's flag, one load and
branch per attempt's quantum, never per step; `manytalk`'s is `--jit`'s help text. So arm64's
flag-off path changed nowhere and no Mac readings are needed; x86-64's attempts' dispatch gains the
one test arm64's has had since WS-J3b1 (its guard rows read, none flagged), and its guard rows
were read on the administrator's Windows machine (below, none flagged); the readings with the JIT
on belong to J3b3 and J5's visit.

**The checks on the release machine** (macOS on arm64; untimed): `mt-jit`'s 34 tests,
`mt-interp --test jit`'s 14, `manytalk --test jit`'s 4, `manytalk`'s unit tests and its `cli` test;
`clippy -D warnings` over `manytalk`, `mt-jit` and `mt-interp` with all targets for macOS, Windows
on x86-64 and Windows on arm64; rustdoc with `-D warnings` for macOS and Windows on x86-64;
`cargo fmt`, `tools/docs_check.py` and `tools/cli_doc_check.py`.

*A reader missed*: `manytalk`'s `a_level0_session_with_the_jit_on_runs_no_compiled_code` asserted,
off arm64, that its control run (`--jit on` alone) entered no `InAttempt` code — a reader of the
gate written as `cfg!(target_arch = "aarch64")`, not by the constant's name, so the search for the
constant's readers did not find it. On the administrator's Windows machine it read
`attempt_entries=38` and failed (in debug and in release); the second commit makes it assert
`InAttempt` code entered on both architectures.

**On the administrator's Windows machine** (x86-64, Rust 1.99.1, the repository by bundle; untimed,
non-exclusive under D169; from 00:24 on 2026-12-06). At the first commit, in debug and in release:
`mt-jit`'s 36 tests pass (the attempt tests, the golden listing, the attempt templates' listing
test, both unwind tests), `mt-interp --test jit`'s 14 (13 in release), `manytalk --test jit` 3 of 4
— the reader above, fixed by the second commit. The seeded failures above. The release and debug
builds and the image; a doit with two attempts under `--parallel --jit on` answered `5000050000`
(`attempt_compiled=20 attempt_entries=2460 helper_stores=3063`). The image suite with `--jit on`
against `--reference` (`tools/level0_diff.py results --complete-pair`): 2139 tests, 2009 passed, 130
skipped under each, every outcome the oracle's, at the default (63 workers: `compiled=23 576`,
`attempt_compiled=2 444`, `attempt_entries=62 483`, `helper_stores=2 574`, two flushes) and at one
worker (`attempt_entries=49 959`, `helper_stores=2 266`), both counts required at least 1. The exit
stress (`check.sh`'s stress lane: `MANYTALK_JIT_STRESS=exit`, a 1M code budget,
`MANYTALK_GC_STRESS=10000`, `--gc-frozen-code off`, at the default): every outcome the oracle's,
`flushes=45 172`, `exit_stress/entries` 0.999, `gc_stress=2 558`, `attempt_entries=4 944 987`,
`attempt_compiled=14 564`, `helper_stores=2 779`. `scripts/check.sh` whole on the third commit
(00:38 to 01:18): every gate passed (the assemblers' golden checks skip there, none installed; they
ran on the release machine), its JIT lanes entering `InAttempt` code in each — `attempt_entries`
65 621 in the differential at the default, 552 283 in the soak's selection, 4 934 043 under the exit
stress, 112 442 under the verifying binary with GC stress —; then `manytalk --test jit` in release,
4 of 4. The directory was removed afterwards, nothing left running.

**The flag-off guard rows on Windows** (the integrator's word after the hand-back; the rule fixed at
01:21 on 2026-12-06, before any number; RESULTS.md's section "J3b2: the flag-off guard rows on the
administrator's Windows machine (WS-J3b2)"). J3b1's rows and rule — the reference executor's ten
rows and `tx_costs`' rollback, detection and failures sections, a row above 1.03 at both layouts
flagged — on main `6f22519c` against the slice's `99548681`, release builds of `git archive`s at L0
and L1 in WS-W4's form, every command under `--jit off` and `MANYTALK_JIT=off`, medians of five,
WS-W4's quiet rule (a floor below 1 %, a run read at 1 % or more run again). Two holds, 02:06:57 to
02:56:54 and 03:36:18 to 04:33:42, each after 39 minutes of waiting for the floor, read every row:
**no row flagged**. The ten rows read 0.926 to 1.022 of the base's, `Plain` 0.997 and 1.005 (`Float`
at L1, 0.926, the base's L1 build slower than the other three); `tx_costs`' twins 0.945 to 1.042,
the one above 1.03 a twin outside an attempt at one layout (`SharedStorage` read at L1; L0 1.006),
the empty transaction inside 0.971 and 1.004. The directory was removed at 04:34, nothing left
running. The readings' arms precede the fifth and sixth commits, which change a test and the records
alone.

## Implementation notes (slice WS-J3b3: the gates and the readings with attempts, 2026-12-06)

F's J3, its last part (D.3), the third of three (J3b1 arm64 and its tests, J3b2 x86-64, J3b3 the
gates and the readings). Built on the branch `ws-j3b3` from main 010ddc1d, the design's §7.5 and
§8 (WS-J3b1's design note). **No crate code changes**: `scripts/check.sh`, `tools/level0_diff.py`
and its tests, and the records; so no flag-off guard rows (J3b1's and J3b2's stand, none flagged),
and the readings' J3b arm is main 010ddc1d itself.

**The gates** (`scripts/check.sh`, the JIT's pairing). Each of the four suites' runs — the
differential's image suite, the soak's selection, the stress lane's and the verifying binary's —
must count `attempt_entries` 1 or more (`--jit-count FILE attempt_entries 1`), so that a suite
whose attempts ran interpreted, whose transaction suites would then agree with the oracle and say
nothing of `InAttempt` code, fails; `level0_diff.py` names such a count as attempts run
interpreted, not as a setting dropped. *Shown failing* (a scratch build of 010ddc1d whose
`run_in_attempt` takes the attempt's interpreter under a seeded variable, never committed): the
parallel lane's command ran 2 139 tests, every outcome the oracle's, `compiled=18 704`,
`entries=6 403 023`, `attempt_entries=0`, and the pairing with the gate failed with that one
disagreement. `tools/tests/test_level0_diff.py` keeps a hand-edited stats line at
`attempt_entries=0` failing the count and check.sh asking it of the four runs.

**The rows** (`tools/level0_diff.py`'s `JIT_ROWS`). Five rows inside an attempt: `attempt-Plain`,
`attempt-loop` and `attempt-SmallInteger` in WS-J0A's form — the row's temporaries, setup, loop,
check and final state inside one `Transaction atomic:`, the objects allocated inside —;
`attempt-older`, `Plain`'s loop over an Array, an `OrderedCollection` and an outer temporary made
before an attempt that commits (its stores through the store helper and the undo log); and
`attempt-abort`, the same aborted by `ZeroDivide` caught outside it, the doit checking and
answering the restored state (`m` 0, the Array's slots nil, the collection 1 to 10). Each runs
under `--reference` and every configuration of `JIT_ROW_CONFIGURATIONS` (one worker, the default,
the exit stress, a 16K code budget, GC stress without the frozen code region), and each of their
runs with the JIT on must also count `attempt_entries` above 0. On 010ddc1d all 25 runs answer
the oracle's state; on main ca011c3f, whose attempts ran interpreted, every run of `attempt-loop`
with the JIT on is reported. *Shown failing* (the scratch build, a second seeded variable under
which the window's test emits nothing, so that every owned store is made inline without its undo
entry, as J3b1's seed S2): `attempt-abort` fails under all five configurations (the restored state
wrong: `m` 20 000 for 0, the collection 19 991 to 20 000 for 1 to 10), while `attempt-older` and
`attempt-Plain`, whose attempts commit, agree — which is why the abort row is there. The tool's
tests: the attempt rows are the rows' loops, the stand-in's seeded wrong answer of the aborted
attempt is the one disagreement, and a stand-in whose attempts run interpreted is reported for
every run of every attempt row and no other row.

**The readings** (RESULTS.md's "J3b: the JIT on inside attempts (WS-J3b3)"; the plan, its rows,
ratios and rules fixed in the slice's records at 08:15, before any number). Main ca011c3f against
main 010ddc1d, release builds of `git archive`s at L0, each with its own image, one worker, the JIT
off and on, a warm-up and seven rounds alternating. One hold, booked for 08:40: another session's
idle image server (a median of 1.2 % of one core through the lock, 4.2 % through the slot) and the
system's monitors held the readings at 5.1 to 6.5 % (one at 14.5 %); 60 s ran below 5 % at 08:50:48,
so the hold ran under D55's rule, the lock from 08:50:48 to 09:04:41, the floor's median 3.12 %,
every row read. The untimed counts first: 16 and 608 methods compiled for attempts, 138 220 and
109 284 entries into their code, 524 of 2 136 389 and 1 205 of 606 446 owned stores through the
helper (the window's hit rate 99.975 % and 99.80 %), no exit of the code epoch's. The rows:

- WS-J0A's attempt rows, J3b on against before J3b on: `Plain`'s loop 0.312 (2 123 → 663 ms), the
  compiler 0.529 (1 159 → 613 ms); the JIT's gain inside an attempt 3.23× and 1.90× (D.3 above).
- `Plain` and the compiler outside attempts, the JIT on: 1.000 and 1.005.
- `tx_costs`' rollback and detection sections: inside an attempt 0.322 to 0.674 for the rows of
  1 000 operations; outside 0.990 to 1.025 but one; with the JIT off 0.990 to 1.017.
- **Two rows above 1.03, flagged to the integrator by the rule:** the empty transaction inside,
  1.073 (1.056 in the command's first run; 40 to 53 ns an attempt over about 720), where J3b
  enters compiled code once an attempt and the block's return into `atomic:`'s frame exits
  (`attempt_entries` 400 000, `step_return` 400 007, `interpreted` 800 011: untimed, after the
  hold), the price of compiling an attempt that does nothing; and `SharedStorage` write's twin
  outside any attempt, 1.062 (1.037; 4.5 to 7.5 ns a write), where both binaries count the same
  entries, helper sends and exits, so the same path reads slower, not looked into further (D75).
That reading is one layout's (L0), and both `tx_costs` runs were read above D55's floor (5.4 % and
7.7 %), so whether it is the code or a layout swing is open: the row is read again quiet at both
layouts in J5's hold (the integrator, after the slice's review).

The x86-64 readings with the JIT on are J5's visit's. **The checks** (targeted, D137): the tool
tests (`test_level0_diff.py`, 28), `tools/docs_check.py`, `tools/cli_doc_check.py`, and the rows on
the release binary (above).

## Implementation notes (slice WS-W7: J5's x86-64 readings with the JIT on, 2026-12-06)

F's J5, its readings on the administrator's Windows machine (D169): the x86-64 readings with the
JIT on, attempts included, which J3b2 and J3b3 left to J5's visit. Readings only, on main
`11d9dd59` (WS-J5a's switch changes only the default, so they stand for the candidate); **no crate
code changes**, so no flag-off guard rows (J3b2's stand, none flagged). The branch `ws-w7` from
main `11d9dd59` holds the records alone.

**The rule** (RESULTS.md's "J3 and the JIT on, on the administrator's Windows machine (WS-W7)";
fixed in the slice's records at 11:21, sent to the integrator before the measuring lock and
approved as written, committed before the first number): release builds of a `git archive` of
`11d9dd59` at L0 and L1, `--workers 1 --jit off` against `--workers 1 --jit on` within one binary;
WS-J0A's two attempt rows, `tx_costs`' rollback and detection sections (through four wrapper
programs adding the executor's flags to `manytalk run`) and E.6's rows as WS-J2c read them; medians
of five, the arms alternating run by run, a whole row inside one hold, under WS-W4's quiet rule
(no D150 form); flagged at once: a JIT-on row above the JIT off at both layouts (F1), an attempt
row gaining less than half of arm64's (F2), a status or answer unlike the reference executor's
(F3).

**The counts first** (untimed, L0, one worker, 11:24): every count of the two attempt rows and
their twins outside is arm64's to the count (J3b3's table) — 16 and 608 methods compiled for
attempts, 138 220 and 109 284 entries into their code, 524 of 2 136 389 and 1 205 of 606 446 owned
stores through the store helper (the window's hit rate 99.975 % and 99.80 %), the same exits, none
of the code epoch's.

**The hold**: one, under D55's floor rule (met at 11:28:02 after 101 s of waiting, the floor
0.32 %), the lock from 11:28:02 to 11:50:38; every row of the rule read, in its order; 240 timed
runs, 48 warm-ups, 12 reference runs and the `tx_costs` command, 10 runs repeated after a mark,
the readings 0.24 to 3.65 % (median 0.33 %), no settle guard failed, every status 0 and every
answer the reference executor's. The builds' SHA-256: L0 `f8fe02e3…`, L1 `1b6826b2…`, the image
`7f272f93…` (J3b2's and J3b3's).

**The readings** (on / off, L0 and L1):
- WS-J0A's attempt rows: `Plain`'s loop inside an attempt 0.330 and 0.324 (3.03× and 3.09×; arm64
  3.23×), the compiler inside an attempt 0.538 and 0.545 (1.86× and 1.84×; arm64 1.90×). D.3's
  gain inside an attempt holds on x86-64 as on arm64, an attempt's own cost under the JIT 4 to
  10 % over its twin outside (arm64 6 to 9 %).
- E.6's rows as WS-J2c read them on `79ead872`: `Plain` 0.299 and 0.305 (J2c 0.301, 0.299), the
  compiler 0.520 and 0.522, json 0.404 and 0.408, `send` 0.067 and 0.069, `loop` 0.049 and 0.052,
  `SmallInteger` 0.048 and 0.051, `object` 0.551 and 0.555, `Array` 0.385 and 0.388, `garbage` 0.838
  and 0.824: J2c's within 2.6 %, `send` and the loops within their compiled millisecond. `Float`
  reads 0.768 and 0.825 against J2c's 0.860 and 0.860: the JIT on runs it in 780 and 785 ms (809 and
  803 then), and **the JIT off at L0 in 1 016 ms against 952 at L1 — a layout's swing of the JIT-off
  build at L0, which J3b2's guard rows saw in that row too (970 to 1 053 ms), is why the L0 ratio
  reads below J2c's**; at L1 it reads 4 % below J2c's, the JIT on 2 % faster than then.
- `tx_costs`: inside an attempt the rows of 1 000 operations read 0.31 to 0.71 of the JIT off's
  time (arm64's J3b on over off, in J3b3's command: 0.32 to 0.67), outside 0.30 to 0.70, the empty
  transaction outside 0.056 and 0.057.
- **F1, one flag: the empty transaction inside an attempt, 1.032 and 1.005** (436 → 450 and 439 →
  441 ms over 400 000 attempts, 35 and 5 ns an attempt), sent to the integrator at 11:40: J3b3's
  row — an empty attempt enters compiled code once and exits once and recovers neither (arm64
  0.948 for the same ratio, one layout, above the floor); every attempt that does work gains. The
  integrator: the known one, which the CHANGELOG's known limits carry. **F2 and F3: none.**

**The checks** (targeted, D137; records only): `tools/docs_check.py` and the `cli_doc_check` test.
On the machine: the slice's work directory, made at 11:21 and removed at 11:51:19, the repository
carried over as a git bundle; nothing of the slice's left running.

## Implementation notes (slice WS-J5a: the default's candidate, 2026-12-06)

The candidate J5's go/no-go reads (F's J5 row; D164 (2)), on main 11d9dd59, the design note
approved by the integrator at about 11:30 with four answers, built from 11:30 on.

**The default.** `session::DEFAULT_JIT` is true: `--jit` defaults to `on` wherever the parallel
executor runs (`--parallel`, `--workers N`), `--jit off` and `MANYTALK_JIT=off` the opt-outs, the
option before the environment. `RuntimeOptions::jit()` is unchanged (`is_parallel()` and the
option, else the environment, else the default) but for Level 0 — since the slice's review false
under either form, whose session therefore makes no region (D.4 above) —, and so is B.8: every session command's default
executor is the reference executor, which never compiles, so a plain `manytalk run`, `test`,
`serve` or `mcp` stays interpreted, without an error or a notice, and so does the Claude Code
plugin's server (no runtime option, D170); only an explicit `--jit on` beside it is the usage
error. Whether the parallel executor should become the default executor is outside D164 (the
integrator's answer (a)), and unchanged. Level 0 beside the default runs as with `--jit on` beside
it, interpreted and without a region (D.4 above).

**The notice** (C.1 as amended above; the integrator's answer 1). `session::jit_refusal_reported
(asked, built)`, a pure function, decides: the notice when the session asked for the JIT
(`RuntimeOptions::jit_asked`: `--jit on` or `MANYTALK_JIT=on`) or when the build makes regions
(`mt_platform::JIT_BUILT`: macOS on arm64, Windows on x86-64), so that a refusal there — ACG, a
hardened runtime without the entitlement — is reported under the default too; silent under the
default on a build that makes none (Linux, macOS on x86-64, Windows on arm64), where a line on
every parallel session would speak of the build, not of a refusal.

**The memory** (the integrator's answer (b)). Every parallel session now makes C.1's region unless
it opts out or runs Level 0: `MANYTALK_JIT_CODE_BUDGET` (64 MiB by default) of address space and 4 KiB of
trampolines; on macOS committed as code is written, on Windows one `SEC_COMMIT` section mapped
twice, charged to the commit limit whole when it is made. `docs/use/cli.md` ("The JIT") and the
CHANGELOG name it, `--jit off` the way out.

**The lanes.** `scripts/check.sh`: the interpreter's runs under the parallel executor state
`--jit off` (the whole suite in the quiet tail, the verifying binary's three runs at 15 workers),
the JIT's gates `--jit on` as before, the Level 0 legs and the Rust tests the default; the JIT's
settings unset at the start. The release gate for 0.8.0 (`docs/maintain/conformance.md`, "The gate with the
JIT on"): every parallel run that states nothing runs with the JIT — stage 6's soak and
fault-injection soak among them, the first runs of fault injection with the JIT on, and, run alone,
stage 5's `soak` and `soak-fi`, the stage-5 and stage-6 gates unsetting the JIT's settings as the
release gate does —, four runs state `--jit off` (1 `stage6-soak-jit-off` over min(N, 100) seeds,
the integrator's answer 2, and since the review 1 `stage6-soak-fi-jit-off`, the fault-injection
soak's selection in the fault-injection build over the same seeds, so that fault injection under
the parallel interpreter still runs somewhere — `scripts/check.sh` builds no fault-injection binary
—; 2 `fixpoint-jit-off`; 3 `statement-parallel-jit-off`), and 3 `jit-default` reads
`MANYTALK_JIT_STATS` to show that the default compiled where the JIT compiles.

**G.5's bodies under the JIT** (the integrator's answer (c); step 5 unchanged). `--with-benches`
reruns `family_costs --only scaling` through `manytalk run --workers n`, which now runs the JIT.
G.5's bodies are fixed iteration counts (L = 50, "10 µs" as the interpreter ran it), so under the
JIT each body is shorter, the fixed costs of a fork, a transaction or a join weigh more, and the
8×, 7× and 5× ratios may read lower without any regression; a reading below its threshold under
the JIT is read against the same row with `MANYTALK_JIT=off` (the baseline's off arm) before it is
called a regression. (Superseded by D171: the bodies are sized by duration since slice WS-J5b,
whose notes below give the first hold's numbers; and by D172: the checks bind with the JIT off,
`--with-benches` rerunning with `MANYTALK_JIT=off`, the notes of slice WS-J5c below.)

**The cut** in the same slice, separate commits in the order the integrator set (answer 3): the
switch 49b4d5f7 (this ADR's amendments above, `docs/use/cli.md`, the guide, the skills), the lanes
b2ef0126, the gate c223758a, the version 0.8.0 032c84ab, the CHANGELOG's `[0.8.0]` and the README
76a40f4a; after the independent review of 76a40f4a and the 20-seed rehearsal, the rehearsal's two
fixes (`HttpServerTest`'s port 0, K63's supervisor test) and the review's findings, each in a commit
of its own.

**What a no-go reverts** (the review's list, as the slice's tip stands). The default goes back to
`off`; the version, the lanes' `--jit off`, the fault-injection soak at `--jit off`, the Level 0
rule (no region), the benches' line naming the arm and the rest stay true either way:

1. The switch, 49b4d5f7. The review's commits changed some of its lines again — cli.rs's help,
   `RuntimeOptions::jit` and the J4 test, `World::enable_jit`'s doc, the Level 0 region's sentences
   in `docs/use/cli.md`, the guide and `docs/understand/architecture.md`, and these notes —, so `git revert` meets
   conflicts there (tried on 1debd834); each is resolved by keeping the later text with the default
   `off`. At its core: `session::DEFAULT_JIT = false`, the CLI's const assert and `tests/jit.rs`'
   test of the default turned round, `jit_refusal_reported` kept.
2. Step 3's `jit-default` in `scripts/release-gate.sh`, dropped or inverted — the default then
   compiles nothing, and the step as it stands fails —, with its test in
   `tools/tests/test_release_gate.py`.
3. The CHANGELOG's lines that say the default: the intro's "It is on by default under the parallel
   executor" with what follows on the reference executor, the Changed entry "The JIT is on by
   default under the parallel executor" with its memory, the Added entry "The release gate runs the
   release as it ships, the JIT on by default", and the known limit's G.5 note ("What the JIT's
   gates leave"); and the README's status paragraph ("where a baseline JIT is on by default"), the
   0.8 row of its table needing no change.
4. `docs/maintain/conformance.md`'s "The gate with the JIT on" and its step rows 1 to 3 that say "with the
   JIT, the default".
5. The header comments: `scripts/check.sh`'s on the default and on the Level 0 legs,
   `scripts/release-gate.sh`'s "The JIT (since slice WS-J5a …)", phases A and B and steps 1 to 3
   and 8, and since the review `scripts/stage5-gate.sh`'s and `scripts/stage6-gate.sh`'s.
6. The sentences the review's commits added that name the default: `docs/learn/getting-started.md`'s
   known limit on every parallel session's 64 MiB, `docs/use/claude-code.md`'s opening ("the JIT comes
   with more workers"), CONTRIBUTING's tenth release ("with the JIT on by default"), RESULTS.md's
   Method bullet, the benches' module docs and header text (`support::jit_setting`,
   `tools/platform_study.py`'s `jit_setting`), mt-jit's description and ADR-002's amendment, and
   SECURITY.md's bullet on compiled code ("Under the parallel executor the JIT writes machine
   code"), which under a no-go speaks of `--jit on`.

## Implementation notes (slice WS-J5b: the checks' bodies sized by duration, 2026-12-06)

**The first hold's numbers** (WS-P14 on the candidate 3449b5df, cold, 15 workers, L0). G.5's bodies
were fixed iteration counts (L = 5, 50 and 500 for "1, 10 and 100 µs"), G.5's interpreted rate of
M4. T0 had shortened them to 0.58 of 0.7.0's, and the JIT runs them in about a tenth of the
interpreter's time: a "10 µs" body read 0.51 µs with the JIT, 5.19 µs without it and 9.02 µs on
0.7.0; a "100 µs" body 5.0, 50.2 and 87.8 µs. The three checks missed accordingly: G.5's 10 µs
bodies outside a transaction 2.55× with the JIT, 8.80× without, 10.49× on 0.7.0 (at least 8×);
Q.2's 100 µs bodies inside 2.00×, 7.28× and 9.05× (at least 7×); D38's 10 µs bodies inside 0.34×,
3.55× and 5.83× (at least 5×), its operation about 150 ms in every arm, the transaction's fixed
cost. **Why**: nothing regressed; the inline loop shrank under the operations' fixed costs — a
fork, a transaction, a join —, which the JIT does not shorten, so the ratios were of other bodies
than the checks name. WS-J5a's note above had foreseen the drift and read it against the JIT-off
arm; T0's share of it, in that arm too, had gone unnoticed.

**The decision** (the administrator, 2026-12-06, "Fix tonight"; D171): each body takes its nominal
duration in the arm being read; the ratified numbers stay (8×, 7×, 5×) and the baseline is
re-measured on the new candidate. **The slice**: `family_costs` (`scaling`, `conflict`, `--warm`)
chooses L per body and worker count before the timed runs, in the same binary, `MANYTALK_JIT` and
worker count, a few probes of about 50 ms runs (half a second or so a body), so that one body's
median in the inline loop is the nominal duration within ±5 %; the quick run on the slice's tip
(`--quick`, 15 workers) chose L = 96, 962 and 10 081 with the JIT and 8, 96 and 1 000 without it,
the probes' medians within ±5 % (0.96 to 100.00 µs); its rows' own inline loops — a sixteenth of K,
about 60 ms on the millisecond clock — read the bodies at 0.96 to 104.0 µs, the 10 µs rows down to
9.44 µs (9.28 in `conflict`): inside the guard's ±10 %, some outside the calibration's ±5 %. The inline loop runs as one future the doit waits for,
since compiled code charges each instruction to the step budget (B.3), which counts the doit's own
steps: at L = 1 000 the top-level loop exhausted it. `tools/baseline_check.py` (contract item 6)
fails a 0.8 or later check whose recorded body lies outside its nominal ± 10 %, or that records no
L or duration, and so does a rerun's row on the release machine.

## Implementation notes (slice WS-J5c: the go/no-go, D172, 2026-12-06)

**The go/no-go, D172** (the administrator, 2026-12-06 at about 20:30, its second answer amended at
20:58; F's J5 row; D164 (2) amended above). The readings are WS-P14's on the candidate df19e2d0
(cold, 15 workers, the shipped layout L0; D171's bodies of their nominal duration in each arm):

| Check | Criterion | The JIT on | The JIT off |
|---|---|---|---|
| G.5's 10 µs bodies outside a transaction (ADR-018 G.5; the bench's `scaling` row) | at least 8× | 7.20× | 10.19× |
| Q.2's 100 µs bodies inside one transaction (ADR-020 Q.2; the bench's `scaling` row) | at least 7× | 8.31× | 8.66× |
| D38's 10 µs bodies inside one transaction (the cold doits) | at least 5×; 2.5× in the 0.8 series | 3.27× | 3.02× |
| the same, the bench's `scaling` row, which step 5 reruns | | | 2.93× (runs 2.85 to 3.08×) |

1. **"Go, checks bind JIT off."** The JIT stays on by default in 0.8.0 (D164 (2)). The §34.4
   scaling checks measure the runtime's parallel machinery and bind with the JIT off, the JIT-on
   readings recorded beside them. Two known limits (the CHANGELOG's `[0.8.0]`):
   - *G.5 with the JIT on, 7.20×* against the JIT off's 10.19×. Each `parallelCollect:` element
     starts interpreted, then pays six helper sends and three entries into compiled code, about
     0.9 µs more an element on one worker. The JIT on against off reads 1.07 on 1 worker, 1.22 on
     8, 1.34 on 12 and 1.35 on 15. It is not compilation (the warm operations read the same) and
     not the efficiency cores. **The entry cost per element** into compiled code is **the next JIT
     slice**.
   - *The callback cost*: about 0.1 µs more an invocation with the JIT on, 1.2 to 1.3 times the
     JIT off's (`tx_costs g5`, the explicit scheduling overhead), above E.6's 1.05 for any row: an
     entry into compiled code and an exit each invocation.
2. **"Known limit, 2.5× for 0.8"** (the administrator's amendment at 20:58 of the 3× first
   answered: "2.5×, by D38's own rule"). D38's criterion for the 0.8 series is the measured value
   less D38's margin: the bench row that step 5 reruns read 2.93× with the JIT off, its runs 2.85
   to 3.08× (the cold doits 3.02×), so 3× had no margin; less D38's margin (about 0.83, 5× under
   6.04× at 0.1), 2.43×, rounded to the half: 2.5×. From 0.9 on the check is 5× again unless a
   new decision says otherwise. **The cause**: T0 made an iteration outside a transaction 1.7
   times cheaper, not its cost inside one, so a 10 µs body takes about 100 iterations where
   0.7.0's took 50, and the operation inside the transaction follows L on both binaries (0.7.0's
   88b60ca9 at L 50, 100 and 200: 151, 403 and 503 ms; df19e2d0 with the JIT off: 147, 335 and
   389 ms). 0.7.0's own binary reads 4.28× at 100 iterations; it read 5.92× at 50 only because its
   slower interpreter filled 10 µs with them. Not a regression. 5× stays the target of the tuning
   round. *Note (slice WS-R090, 2026-12-22):* both answers hold for the 0.8 series alone. From 0.9 on
   the checks bind with the JIT on (D206), and D38's row stays at 2.5× in the 0.9 series (D208), 5×
   an open target bound to no release (the notes of slice WS-R090).

**The slice** (tools and documents only, so that the baseline measured that night stays valid:
`tools/baseline_check.py`'s `MEASURED_PATHS`). `tools/baseline_check.py`'s contract item 7:
- D38's criterion is 2.5× for a section whose heading opens with ManyTalk 0.8 (0.8.x included),
  5× before 0.8, from 0.9 on and for a heading without a version.
- From 0.8 on (the section's version read as item 6 reads it) the checks bind with the JIT off.
  The criteria read the last checks table, so the section has one, each `measured` cell with the
  JIT-off arm's number first and the JIT-on arm's in parentheses; the body guard reads every
  number. The tool does not tell the arms apart in the table — the column's header stays
  `measured`, and the section was not yet written when the slice was —, so the convention is
  documented (`docs/maintain/conformance.md`, "The baseline check", item 7), the section's text names the
  arms and the report says which binds.
- `--with-benches` runs the bench with `MANYTALK_JIT=off` and no other `MANYTALK_JIT*` setting of
  the caller's (the release gate unsets the JIT's settings at its start, which alone would leave
  the default, the JIT on, read against criteria that bind the JIT off), nor `MANYTALK_GC_STRESS`
  or `MANYTALK_GC_FROZEN_CODE`, so that the shipped collector's settings run.
- From 0.8 on a bench output's header names its JIT setting (`support::jit_setting`) as
  `MANYTALK_JIT=off`: another setting, or no such line, fails on the release machine and is data
  elsewhere.

## Implementation notes (slice WS-JH: 0.8.0's release gates and archives, 2026-12-06 and 07)

The release gate read with the JIT on, as 0.8.0 ships (D164 (2)), on both machines; the go/no-go
(D172) and the acceptance (D173) came between the two runs, so the Windows gate ran on the
candidate 3449b5df and the release machine's on the release commit 9b070e68, which adds to
3449b5df the benches, `tools/baseline_check.py`, documents and records (WS-J5b, WS-J5c, WS-P14's
section, D171 to D173).

**The release gate on the candidate 3449b5df on the administrator's Windows machine**
(`scripts/release-gate.sh --seeds 1000` without `--with-benches`, step 5 being data there; a fresh
work directory, the candidate from a full bundle sent by scp, the gate started detached under a
limit of six hours and waited on by its pid; 2026-12-06 15:16:16 to 18:24:07, 3 h 08 min, exit 1,
at 63 workers and 47 test threads, rustc 1.99.1 (58cf8f9c3 2026-10-13); the gate's phases side by
side, so its times are data): **every step passed but step 5.**

- Step 0 (the notice's list; five builds, 43 s side by side; the image).
- The stage-6 gate (runs 7 156 s; the soak's 1 055 tests over 1000 parallel seeds on 63 workers
  with the JIT on, 925 passed and 130 skipped; the fault-injection soak's 238, 236 passed and 2
  skipped; all 240 rows of stages 1 to 5 and all 290 of stages 1 to 6), the stage-7 gate (8 007 s;
  the differential check of 3 790 test outcomes, 65 traces and 400 workload runs, none disagreeing
  with the oracle; all 292 rows) and the stage-8 gate (8 537 s; 3 798 test outcomes, the trace check
  over 381 690 events; all 300 rows; every test of stages 1 to 8 over 1000 seeds or more), side by
  side.
- **Step 1's runs under `--jit off`** (WS-J5a): `stage6-soak-jit-off`, the soak's 1 055 tests
  under the parallel interpreter over seeds 1 to 100 (925 passed, 130 skipped; 317 s), and
  `stage6-soak-fi-jit-off`, the fault-injection soak's selection in the fault-injection build under
  the interpreter over the same seeds (236 passed, 2 skipped; 40 s): both passed.
- All 40 of step 1d's parts at 1, 4, 8, 63 and 127 copy threads (the oversubscription soak 1 642 s).
- Step 2's fixpoint (9 227 methods, 10 560 blocks, 0 differences; 11 s) and its run with `--jit
  off` (20 s); step 3's statement in its seven legs, `statement-parallel-jit-off` among them, and
  the matrix.
- **Step 3's `jit-default` on x86-64:** the parallel executor's run without `--jit` answered
  `#(4501500 4501500)` with compiled code counted (55 methods compiled, 90 entries, 39 entries in
  attempts); the reference executor's run and `--parallel --jit off`'s counted none: "the JIT is on
  by default under the parallel executor and compiles on x86_64-pc-windows-msvc, off under the
  reference executor and with --jit off".
- The browser checks, 16 of 16 legs (180 s); the quickstart on a fresh clone (200 s);
  `scripts/check.sh` (2 250 s); the version; the archive of 3449b5df and its smoke test.
- Step 5 failed as expected: `baseline_check` read 0.7's section (88b60ca9), 96 files changed
  since, "re-measure", on a machine that is not the release machine. It was not run again there:
  without benches it checks RESULTS.md's text, which the release machine's step 5 covers.

**WS-J5b's tree df19e2d0 on the same machine** (the gate's clone, fetched from an incremental
bundle; 2026-12-06 18:41:35 to 18:43:20): `cargo clippy --all-targets -- -D warnings`, the release
build, `family_costs --quick --only scaling` and `--only conflict` with `MANYTALK_JIT=on` and `off`
(a build-and-run check, not a measurement: no `L*`, every calibration converged, the probes'
medians 0.98–1.02 µs, 9.60–10.20 µs and 98–102 µs for the 1, 10 and 100 µs bodies; L 138–141,
1 330–1 415 and 13 889–14 205 with the JIT, 6, 74–78 and 781–806 without), and
`tools/tests/test_baseline_check.py` (35 tests): all passed.

**The Windows archive of 9b070e68** (`scripts/package.sh` alone in a fresh work directory from a
full bundle; 2026-12-07 00:26:57 to 00:27:50, the release build 39.6 s): the release build, a fresh
image, the archive and its smoke test (`--version`, `run --eval '3 + 4'` beside the executable and
from an unrelated directory, `verify`; no C runtime DLL imported, an 8 MiB main stack) passed;
`manytalk-0.8.0-windows-x86_64.zip`, 19 860 521 bytes, SHA-256
`d1a6ff7c8463195313a7fcd97d716b4cbe0d3fad88223f6d68c724a9c137590b` (the release's, below).

**The release gate on 9b070e68 on the release machine** (`scripts/release-gate.sh --seeds 1000
--with-benches` in this slice's worktree, the tree clean before and after; started detached under a
limit of five hours, `tmp/locks/QUIET-WANTED` held for its whole run and step 5's rerun under the
measuring lock `tmp/locks/MEASURING`, no other slice on the machine; 2026-12-07
00:27:10 to 02:41:53, 2 h 15 min, exit 0, at 15 workers and cargo's default test threads, rustc
1.99.1 (58cf8f9c3 2026-10-13)): **every step passed.**

- Step 0 (five builds, 35 s each side by side; the image); the stage-6 gate (runs 4 453 s; the
  soak's 1 055 tests over 1000 parallel seeds on 15 workers with the JIT on, 925 passed and 130
  skipped; the fault-injection soak's 238, 236 passed and 2 skipped; all 240 rows of stages 1 to 5
  and all 290 of stages 1 to 6), the stage-7 gate (5 053 s; the differential check of 3 790 test
  outcomes, 65 traces and 400 workload runs, none disagreeing with the oracle; all 292 rows) and the
  stage-8 gate (5 425 s; 3 798 test outcomes, the trace check over 381 690 events; all 300 rows;
  every test of stages 1 to 8 over 1000 seeds or more), side by side.
- Step 1's runs under `--jit off`: `stage6-soak-jit-off` (925 passed, 130 skipped; 225 s) and
  `stage6-soak-fi-jit-off` (236 passed, 2 skipped; 19 s).
- All 38 of step 1d's parts at 1, 4, 8 and 15 copy threads: the heap's tests (267 passed), the
  suite under both executors at each count, GC stress copying and compacting, every comparison
  with the oracle (the fixpoint's 4 094 collections equal at every count), every determinism leg,
  the verifying binary's four runs and the oversubscription soak (229 s).
- The fixpoint (9 227 methods, 10 560 blocks, 0 differences; 10 s) and with `--jit off` (19 s); the
  statement in its seven legs and the matrix; `jit-default` as on x86-64 (55 methods compiled, 90
  entries, 39 in attempts under the parallel executor; none under the reference executor or with
  `--jit off`; "compiles on aarch64-apple-darwin"); the browser checks, 16 of 16 legs (141 s); the
  quickstart on a fresh clone (150 s); `scripts/check.sh` (2 023 s); the version.
- Step 5 (270 s): WS-P14's section on df19e2d0, an ancestor with nothing measured changed since,
  on the release machine; its recorded checks, the JIT-off arm's, 10.19×, 8.66× and 3.02× (the last
  against D172's 2.5× for 0.8), each body within 10 % of its nominal duration (D171); the rerun of
  the regression rows in the arm that binds, `MANYTALK_JIT=off` (D172), on a quiet machine (CPU
  usage 1.4 %, under the measuring lock): 9.95×, 8.80× and 3.04×, the bodies 10.15, 99.4 and
  10.25 µs. "The §34.4 baseline is present, measured on this tree, every check holds."
- Step 9, the archive and its smoke test (`--version`, `run --eval '3 + 4'` beside the executable
  and from an unrelated directory, `verify`): `manytalk-0.8.0-macos-arm64.tar.gz` of 9b070e68,
  19 235 442 bytes, SHA-256 `87e65e26715bd63d0e9f191176f2b142f3ed069780998973446753e47ed728d1`
  and the Windows archive of 9b070e68 above, each with its `.sha256`, are the release's.

**The release.** After the acceptance (D173), 9b070e68 was pushed as main, tagged `v0.8.0` and
released on 2026-12-07 with both archives and their `.sha256` files, which verified when
downloaded again.

No log that left a machine held a session token. Nothing is left on the Windows machine: each
work directory removed after its run (the last at 2026-12-07 00:28), no process of ours running.

## Implementation notes (slice WS-J6: the quantum under the JIT, 2026-12-08)

The roadmap's JIT item after D172: G.5's 10 µs bodies outside a transaction read 7.20× with the
JIT against 10.19× without at 0.8.0, and the on/off ratio of the operation grew with the workers
(1.07 on 1, 1.35 on 15; WS-P14's look LK (b)). Traced on main 0df285ad from 23:58 on 2026-12-07,
the design finding sent to the integrator at 00:12 and approved with its conditions; built from
00:13 on.

**The trace** (counts, no timing: `MANYTALK_JIT_STATS` and two counters of the trace's own,
uncommitted, of requeues in `Executor::end_run` and of claims whose first invocation yielded in
`run_claimed`; G.5's operation over K = 10 000 at L 947, the JIT's 10 µs body, and L 96, the
interpreter's):

| G.5's operation, K = 10 000 | budget exits | requeues | claims whose first invocation yielded |
|---|---:|---:|---:|
| the JIT on, L 947, 1 worker and 15 | 130 013 (13 an element) | 130 000 and 129 973 | 625 of 625 |
| the JIT off, L 96, 1 worker and 15 | — | 10 000 and 9 993 (1 an element) | 625 of 625 |
| the JIT on, L 947, the quantum × 8 | 10 001 | 10 000 and 9 992 | 625 of 625 |
| the JIT on, L 947, the quantum × 16 | 0 | 0 | 0 |

- **The cause.** The parallel executor's quantum was `mt_sched::DEFAULT_QUANTUM`, 1 024 steps.
  Compiled code charges the interpreter's steps (B.3) and runs about ten times as many a µs, so a
  10 µs body is about 13 800 steps with the JIT — 14 quanta — and about 1 400 without — 2.
  ADR-018 G.4's driver runs each claimed invocation inline for one quantum; one that yields
  becomes a scheduled process and the claim's other positions (`DRIVER_CHUNK`, 16) are
  materialised runnable on the worker, so that every later quantum's end is a round trip through
  the scheduler: the requeue (the slot's lock, the deque's lock, `queue_at`'s store, the wake of an
  idle worker while the deque holds others), the next pick and the woken workers' steals. 13 of
  them an element with the JIT, 1 without. Their lines are shared, so each costs more with more
  workers: about 1 µs more an element on one worker (12 round trips), about 3 µs at 15.
- **The JIT's own entry path writes no shared line once warm**: the code table's lock only at a
  worker's index or mirror miss, the region's flush count and generation read, each worker's
  executing flag on a line of its own. (With `MANYTALK_JIT_STATS` set, every JIT quantum takes the
  process-wide totals' lock, so that counted runs on many workers are perturbed; no timed run sets
  it.)
- **LK (b)'s counts, read again.** The element's activation does not start interpreted: each is
  entered at `pc` 0 at its first turn, and its one interpreted step is its end (`privateCallback:`'s
  `^` has no compiled caller: `exit_step_return`, one an element). The operation's own helper
  sends are three an element — `Checkpoint reach:`, `privateLeaseGranted` and `value:`, primitives
  the inline caches never take (B.6) — with one callee entered by the helper (the block `value:`
  pushes); the other three and two came from the untimed check's `inject:into:` after the
  operation. The inline loop's 13 budget exits a body are real too, but its one process runs on
  (`may_run_on`, an empty deque) without the scheduler.

**The fix** (B.3 as amended above; ADR-018 G.4's and ADR-011 A.2's amendments).
`mt_interp::jit::JIT_QUANTUM_SCALE` = 8: `Executor::run_quanta` gives a process outside an attempt a
quantum of `Scheduler::next_quantum` × 8 steps while the session's JIT is on (`World::jit`, a region
made), outside Level 0, under the parallel executor (`Executor::quantum_scale`; one relaxed load a
quantum with the JIT off, beside `run_for`'s own test; inside an attempt the scheduler's, the
review's finding 1 below). The rule is a power of two below the measured speed ratio on both
platforms (about 10 on arm64, about 18 on x86-64; WS-J5b's and WS-JH's calibrations), so that a
compiled quantum lasts about as long in time as an interpreted one — 8 192 compiled steps of G.5's
loop about 5.9 µs on the release machine, 1 024 interpreted 7.3 µs —, as the quantum and G.4's one
inline quantum meant it. Counted: one requeue an element of G.5's operation, as without the JIT. The
steps, every budget below `run_quanta` and the reference executor's quanta are unchanged; compiled
code is unchanged, so `compile_x64.rs` is untouched.

**The review's findings** (2026-12-08; nothing blocking: determinism, the step budgets and the
safepoints unaffected), fixed in the slice:
1. *Inside an attempt the quantum stays the scheduler's* (`Executor::quantum_scale_for`: the
   scale for a process whose `Process.txn` is unset, 1 otherwise). Compiled `InAttempt` code
   gains 1.9 to 3.2 times (D.3, WS-J3b3's readings), so the rule gives 1 there; scaled, a family
   member's doom and turn poll at `run_for`'s entry (ADR-020 E.3's note) ran 8 192 steps apart,
   about three times the wasted time of a doomed member. A member begins in its attempt at its
   materialisation (`Interpreter::begin_member`), so the family driver's inline quantum and every
   later one are 1 024; a process that begins an attempt mid-quantum runs the quantum's rest in
   it (at most one quantum). ADR-020's poll note amended; ADR-030A D.3 (parked) noted there.
2. *The run-on bound unchanged in steps*: `run_quanta` counts a scaled quantum as its scale
   against `RUN_ON_QUANTA`, so a process alone on its worker returns to `run_one` — timers
   (`fire_timers`), retirement, a host's deadline — every 65 536 steps as without the JIT, not
   every 524 288 (about 4 ms of interpreted code, against 0.47 ms). Counted: G.5's operation keeps
   one requeue an element (its 13 800-step body lies far inside the bound). The bound can overshoot
   to 72 704 steps, 63 + 8 quanta: a process that ran 63 of the scheduler's quanta inside an
   attempt and leaves it near its run's end has one scaled quantum left to run.
3. *The time claims narrowed*: about the same time holds for code the JIT speeds up about 8 times
   or more. Under `--jit on` a process outside an attempt that runs interpreted (a method not yet
   compiled or refused, the bottom return) or compiled code bound by its entries and its helpers'
   sends gets a quantum up to 8 times longer in time — at worst about 58–75 µs, against 7.3 µs;
   §27.2 promises eventual service only. The time to a safepoint and ADR-031's pauses are
   unchanged: attention, cancellation and yield requests are polled at every send and backward
   jump whatever the budget (B.3), and `run_quanta` parks mid-quantum.

- *Not taken*:
  - 16, with which G.5's body (13 800 steps) settles within its first quantum and passes no
    scheduler at all, fewer round trips than the interpreter's: the check's body size read into
    the constant; the lever should the hold read G.5 below 8×.
  - Compiled steps discounted against `run_jit`'s budget (the budget × 8 at an entry, the steps
    consumed ÷ 8 after): finer, interpreted steps keeping 1, but the budget then counts no steps,
    and a caller that clamps it to a step limit — TESSERA's `run_metered`, which gives
    `run_in_attempt` the steps under `Transaction stepLimit:during:`'s limit — would run eight
    times past it.
  - An invocation run inline for more than one quantum (G.4's fast path widened): ADR-018's
    design and the JIT-off arm changed, outside this record.
  - A quantum measured in time (a clock read at each budget exit): a read a quantum, and the
    quantum timing-dependent.

**Tests** (`mt-interp`'s `tests/jit.rs`):
- `the_quantum_is_scaled_under_the_jit_outside_an_attempt_alone`: 8 192 under the JIT and its
  exit stress with the parallel executor; 1 024 under the reference executor (a region made), the
  JIT off and either Level 0 form; through `run_quanta`, a compiled loop's budget exits every
  8 192 steps outside an attempt and every 1 024 inside one (with the scale inside attempts too:
  158 exits for the attempt's 1 301 234 steps, which fails it).
- `a_family_members_quantum_stays_the_schedulers_under_the_jit`: G.5's operation inside a
  transaction, bodies of about 11 700 compiled steps, ends its members' quanta every 1 024 steps
  (at least 6 budget exits a member; with the scale, 40 for 40 members, which fails it).
- `the_run_on_bound_is_the_same_in_steps_under_the_jit`: a loop of 300 000 iterations alone on
  its worker takes as many picks with the JIT as without (within 2, at least 16; 60 without the
  JIT, and 8 with it when a scaled quantum counts as 1, which fails it).
- `a_compiled_body_passes_as_many_quantum_ends_as_an_interpreted_one_of_its_time`: G.5's
  operation over 160 positions, bodies of about equal time (L 800 compiled, L 80 interpreted):
  2.08 picks an element in both arms (12.08 with the JIT when the scale is set to 1, which fails
  it), one budget exit an element, the interpreter's answers.
- `a_budget_below_the_executor_counts_steps_under_the_jit`: `run_for` with a budget of 1 000 under
  the JIT spends 1 000 steps and at most one straight-line run more at each yield, outside an
  attempt and inside one, the process's steps and answer the JIT off's (fails when `run_jit`'s
  budget is scaled instead).
- The whole `tests/jit.rs` (17), `manytalk`'s `tests/jit.rs` (5) and `mt-jit`'s tests (34) pass,
  and so does `mt-interp`'s every test (241 after the review's fixes).
- `scripts/check.sh`'s JIT gates, run alone against a fresh reference run (again after the
  review's fixes, with the same counts): the stress, verify and
  differential lanes (the suite 2 009 passed, 0 failed in each; the soak's selection over seeds
  1..20, 925; the Level 0 workloads 150 and 150 runs, the rows 70, every digest the oracle's), the
  pairing 7 472 outcomes, none disagreeing; the suite under `--parallel --jit off`, and
  Conformance-LevelZero under either Level 0 form, pass; the stage-6 gate's soak selection under
  the parallel executor with the JIT on over seeds 1..100 passes (925, 0 failed). Clippy, on the
  host and for `x86_64-pc-windows-msvc`, and `cargo check` for that target pass: the scale is
  platform-independent.

**The cost an entry and a callback still pays** (the integrator's condition 5: named here, each
lever a later slice). The rows a quantum's scale does not reach — `tx_costs g5` and gc-burst
inside a transaction (L 50, 730 steps: one quantum in both arms), `(Task execute: [ i ]) value` —
pay, with the JIT, a fixed cost an invocation, flat in the worker count (`tx_costs g5` read
1.09–1.31 on 1 and on 15 workers at 0.8.0). Counted an invocation: G.5's callback 1 entry at
`pc` 0, 3 helper sends, 1 callee entered by the helper, 1 exit at the bottom frame's return and
its interpreted step; a `Task execute:` round trip 2 entries, 5 helper sends, 1 callee entered, the
bottom's exit, the park's and 2 interpreted steps. An entry looks the fresh frame's method up in
the worker's index and builds its context (the view, the process's addresses, `enter_code`); a
helper send leaves compiled code and comes back (the runtime's send, the view and the addresses
taken afresh, the flag's handshake). The three levers:
1. **The primitive inline cache** that A.5 describes ("a primitive by a helper call", the
   resolution recorded by the cache), which J1b did not build: the caches record compiled methods
   without a primitive alone, so every send to a primitive — the callback's three — goes through
   the interpreter's whole send.
2. **The helper's boundary**: the heap's half of the view (the attention word, the space table,
   whose addresses do not change while the heap lives) taken once an entry, not after every
   helper; the context's placeholder frame not built at every entry.
3. **A.4's handshake**: two sequentially consistent accesses at every entry and every helper's
   return (the worker's executing flag, then the flush count). `mt-interp` flushes only in a world
   stop, so they guard `Region::flush` called outside one; a cheaper protocol changes the rewind's
   safety argument.

**The readings** (the hold the integrator runs after the review, about 30 min, on the release
machine under D55, at L0 and L1, ws-j6's tip and main 0df285ad each with the JIT on and off): G.5's
scaling at 1, 8, 12 and 15 workers (15 binds at least 8×; the curve shows whether the growth is
gone), `tx_costs g5`, `sched_costs`' futures-loops (`Task execute`) and `gc_costs`' burst inside a
transaction, each against E.6's 1.05 of the JIT off with the remaining cost above; every JIT-off
row within 1.05 of main's. The brief's untimed direction runs were refused by the permission check
as timed readings; the counts above stand in for the direction.

**The hold's outcome** (2026-12-08, `crates/mt-conformance/benches/RESULTS.md`'s section "WS-J6:
the parallel quantum under the JIT"; D150's form from 01:55, the 5 % floor not met before). G.5's
10 µs bodies at 15 workers with the JIT on read 10.06× at L0 and 9.92× at L1 on 1e552074, against
7.39× and 7.14× on main 0df285ad, and 10.56× against 6.10× on the administrator's Windows machine;
the operation's time with the JIT on over off at 1/8/12/15 workers 1.01, 1.05, 1.02, 0.96 (0.8.0:
1.07 to 1.35, growing with the workers): the growth is gone. With the JIT off no row moved beyond
the spread. `tx_costs` g5, `Task execute` and the burst read as main's: their bodies end within a
quantum either way, and their remaining cost is the per-entry cost above. The integrator merged
1e552074 on these readings.

*A lesson for later holds* (the rule written for the in-transaction rows read raw elapsed).
`family_costs` sizes each body by its duration in the arm being read (D171), from the inline loop,
which runs outside any attempt. The scale makes that loop faster per iteration (fewer quantum
ends, each about 0.1 µs: the release machine about 10.3 → 9.9 ns, the Windows machine 7.2 → 6.2 ns),
so 1e552074's bodies held 3–8 % (release machine) and 22–24 % (Windows machine) more iterations
than main's, and inside attempts, where its quantum is main's, they ran them at main's speed: raw,
the in-transaction rows read up to 1.07 and 1.18 of main's; per iteration (elapsed over L)
0.95–1.003 and 0.83–0.97. Two arms whose code outside attempts differs are compared inside attempts
per iteration, or at an equal L. 14dcd125, which scaled the quantum inside attempts too, read
0.56–0.87 per iteration at 10 µs on the Windows machine: the gain inside attempts that slice
WS-J6b takes up, the scaled quantum run as sub-quanta of 1 024 steps, each polling a family
member's doom and turn (ADR-020's bound kept), only the scaled quantum's end going to the
scheduler.

## Implementation notes (slice WS-J6b: the scaled quantum inside attempts, as sub-quanta, 2026-12-08)

The roadmap's item 1 after WS-J6: inside a transaction's attempt the quantum had stayed 1 024
steps under the JIT, so that a family member polls its doom and turn every 1 024 steps (ADR-020
E.3's note), and every end of it where another member is runnable was a round trip through the
scheduler — requeue, pick, the attempt detached and attached again — of about 0.25–0.5 µs (WS-J6's
data; its first form, scaled inside attempts as one `run_for`, ran window 16 at 8 workers in 207 ms
against 335 ms on the administrator's Windows machine at equal L). Built from 04:03 on 2026-12-08
on main 4a774fe9, from WS-J6's proposal and its never-compiled draft.

**The design** (B.3 as amended above; ADR-020's poll note, ADR-018's and ADR-011's amendments).
`Executor::run_quanta` alone: `run_for`, the JIT and the scheduler are unchanged.
- The scale (`Executor::quantum_scale`: 8 under the JIT, the parallel executor and outside Level 0,
  1 otherwise) is read once a run. A run counts `ran`, the scheduler's quanta run against its
  bound, and `part`, what is left of the current scaled quantum, refilled to the scale at 0.
- Outside an attempt a quantum is the scaled quantum's rest in one `run_for`, as in WS-J6. Inside
  one it is a sub-quantum of the scheduler's steps, its own `run_for`, whose entry polls a family
  member's doom and turn (`Interpreter::poll_member`): ADR-020's bound as written. A family member
  outside its attempt runs sub-quanta too (the review's finding 1 below): `is_family_member`, its
  bottom frame its `ChildBoundary`, one load.
- A sub-quantum that spent its budget (`Process.steps` advanced by at least the sub-quantum's
  steps, safepoints parked in it counted) goes on to the next while the attention word is clear,
  without `Scheduler::may_run_on`, a requeue or a pick. Only the scaled quantum's end, or a yield
  before the budget's end (a `processYield`), asks the run-on test. Any yield on or after the
  budget's last step counts as a spent budget — a `processYield` there, `#atomicRetrying`'s
  backoff, a send compiled code reaches past its overshoot —, so such a yield waits at most 7
  sub-quanta for the scheduler.
- `ran + part` is a multiple of the scale whenever `part` is refilled, so a run never takes more
  than its bound's quanta (`RUN_ON_QUANTA`, 64, in a run of `run_one`; one scaled quantum in a
  driver's inline run, `quanta` = 1): WS-J6's overshoot to 72 704 steps is gone.
- With a scale of 1 `part` is 0 after every quantum, and the loop is main's quantum at a time: the
  JIT off, the reference executor's seeded quanta (one `next_quantum` draw each), Level 0.
- `Executor::quantum_scale_for` (WS-J6's review, finding 1) is removed.

**The review of the proposal** (before the build; no flaw sent): the draft was built as written.
Two notes. (1) The proposal's run-on bound "at most 72 704" no longer holds; the bound is exact.
(2) The split happens in every attempt, also where the poll does nothing — a transaction without a
family, a family's owner (`attempt.operation`): there a sub-quantum's end costs a `run_for` entry
(about 0.07 µs, 7 a scaled quantum) where main paid a `may_run_on` round trip each, never more than
main; a test of the member link would save them, not taken (any duty later added at `run_for`'s
entry keeps its bound).

**The review of the slice** (2026-12-08; nothing blocking: a scale of 1 is main's loop on every
exit path, the continue test right), fixed in the slice:
1. *A re-executing member ran up to about 8 190 steps without a poll*: its hand-in clears
   `Process.txn` (`families.rs`), so the wake that re-executes it ran outside an attempt — the
   scaled quantum's rest in one `run_for`, whose entry polls nothing there —, and
   `step_child_reexecute` began the new attempt inside that `run_for`, which goes on in it after
   the mode switch. Of the review's two ways — end `run_for` at a switch into an attempt with more
   than 1 024 steps left, or start a family member outside its attempt with a sub-quantum — the
   second is taken: `run_for`'s loop, the interpreter's hottest code, stays as it is (B.3's
   budget and every caller's clamp unchanged); the test is `run_quanta`'s, one load of the bottom
   frame a quantum outside attempts, beside the `Process.txn` test; and it covers every way a
   member enters an attempt from outside one (a re-execution after its hand-in, a restart after
   an exhausted witness log, ADR-020 F.6), where a `run_for` change would cover the mode switch
   alone. A member outside its attempt (waiting for its turn, settling) runs sub-quanta of
   nothing much: a wake is short. ADR-020's bound now holds for a family member in and out of its
   attempt; ADR-020's note and B.3's amendment say so.
2. *The documents*: the 58–75 µs worst case is for interpreted `Plain` code (8 times 7.3 µs);
   interpreted code inside an attempt costs more a step (D.3), so its quantum is longer still
   (B.3's amendment, `JIT_QUANTUM_SCALE`, ADR-011, ADR-018, the CHANGELOG). The run-on comment
   says what a driver's inline run (`quanta` 1) takes: one scaled quantum. Any yield on or after
   the budget's last step counts as spent (above).
3. *Tests*: four members at four workers (pool threads), a doom in a later run, the attention
   word ending a run between sub-quanta, and the first test's bounds in its own sub-quanta
   (below).
4. *The hold's plan*: rule 1 at 1 and 8 workers, 15 within 1.05; G.5 outside with the JIT on a
   rule; the conflict rows' re-executions counted beside their timings (below).

**Tests** (`mt-interp`'s `tests/jit.rs`; each with its mutation, run on the slice's tree):
- `a_family_member_polls_every_1024_steps_and_meets_the_scheduler_every_8192`: G.5's operation
  inside a transaction on one worker, 40 members of L 800 (about 11 700 compiled steps): 442
  budget exits, one a sub-quantum, at least twice the picks required, and 123 picks, at most an
  eighth of the exits and 2.5 a member besides required (155) — bounds in the bodies' own
  sub-quanta, whatever their steps (the review's finding 3; it compared with the JIT off's picks
  at L 80 before). Main's behaviour — the scheduler asked at every sub-quantum's end, the
  continuation removed — takes 522 picks, and WS-J6's first form (14dcd125: one `run_for` of
  8 192 steps inside the attempt) 40 budget exits: both fail it.
- `a_re_executed_member_doomed_in_its_new_attempt_is_abandoned_within_1024_steps` (the review's
  finding 1): every member reads and increments a shared counter; the first runs a long loop, the
  others a short one while the counter reads 0, so they hand in and park ahead of the head, whose
  increment invalidates their read; the second re-executes outside its attempt, and the probe
  dooms at its new attempt's first send: 972 steps on to its last probe. Without a family
  member's sub-quanta outside its attempt (the slice's first form), 8 136: fails.
- `a_member_doomed_in_a_later_run_is_abandoned_within_1024_steps`: the probe dooms 9 000 steps
  into a member's attempt, past its first scaled quantum; on one worker and on four (three pool
  threads), 200 steps on. One `run_for` of 8 192 steps inside the attempt: 7 360, fails.
- `the_attention_word_ends_a_run_between_sub_quanta`: two futures' transactions on two workers;
  the probe sets the stop bit of the pool worker it first runs on (the executor's shutdown): no
  further send there, one poll exit of compiled code (`EXIT_STEP_POLL`). The run going on whatever
  the attention word: 57 poll exits, the stopped worker stepping its process sub-quantum after
  sub-quantum to its run-on bound, fails. (A world stop's bit parks inside the sub-quantum; a
  cancellation is no attention bit.)
- `a_doomed_member_is_abandoned_within_1024_steps`: a test registry whose `transactionIsActive`
  row is a probe — the first family member that sends it dooms its transaction (`TxRoot::doom`,
  as a conflict on another worker would) without noticing, and every later send of that attempt
  records `Process.steps` (synchronised at every helper call) —; four members of 3 000 iterations,
  the doom at step 21 of the family driver's inline quantum, the member's last probe 1 000 steps
  later, then its poll abandons it, and the retried transaction answers. 14dcd125's behaviour runs
  8 160 steps past the doom: fails.
- `an_explicit_yield_inside_an_attempt_goes_to_the_scheduler`: 200 yields inside a transaction
  beside a future's loop (`may_run_on` false): 451 picks (at least 300 required); a continuation
  without the spent-budget test takes 123: fails.
- `the_run_on_bound_inside_an_attempt_is_the_same_in_steps_under_the_jit`: a loop alone in a
  transaction, 60 picks with the JIT and without; the bound counting a scaled quantum as 1, 8 with
  the JIT: fails (as WS-J6's outside test, which fails too).
- `the_quantum_is_scaled_under_the_jit_in_sub_quanta_inside_an_attempt` (WS-J6's test renamed):
  budget exits every 8 192 steps outside an attempt and every 1 024 inside; 14dcd125's behaviour
  158 for the attempt's 1 301 234 steps: fails.
- WS-J6's `a_family_members_quantum_stays_the_schedulers_under_the_jit` is replaced by the first
  test above; its others are kept and pass.

**The counts** (untimed, 2026-12-08 05:17, after the review's fixes; each arm a `git archive`
with counters of the trace's own, uncommitted — picks, requeues in `Executor::end_run`, `run_for`
entries inside an attempt, re-executions beside ADR-020 N.1's `note_reexecution` — and
`MANYTALK_JIT_STATS`; BASE main 4a774fe9, NEW ws-j6b 35206d3c; K = 10 000 bodies of L = 950, the
release machine's 10 µs with the JIT; every answer checked). Per element:

| operation | workers | window | picks, BASE / NEW | requeues, BASE / NEW | polls (`run_for` entries in the attempt), BASE / NEW | budget exits, BASE / NEW | re-executions, BASE / NEW |
|---|---:|---:|---:|---:|---:|---:|---:|
| G.5 inside | 1 | 0 | 4.0 / 2.0 | 2.0 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| G.5 inside | 1 | 16 | 14.0 / 2.0 | 13.0 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| G.5 inside | 8 | 0 | 3.3 / 2.8 | 1.3 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| G.5 inside | 8 | 16 | 9.5 / 2.7 | 7.3 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| G.5 inside | 15 | 0 | 3.3 / 2.9 | 1.3 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| G.5 inside | 15 | 16 | 4.4 / 3.0 | 2.1 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| conflict | 1 | 0 | 4.0 / 2.0 | 2.0 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| conflict | 1 | 16 | 14.0 / 2.0 | 13.0 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| conflict | 15 | 0 | 3.3 / 3.0 | 1.3 / 1.0 | 14.0 / 14.0 | 13.0 / 13.0 | 0 / 0 |
| conflict | 15 | 16 | 5.1 / 5.0 | 1.1 / 1.0 | 21.0 / 28.0 | 19.0 / 26.0 | 1.0 / 1.0 |

- A member's polls are the same in both arms where nothing re-executes, one every 1 024 steps of
  its body (about 13 800 steps, 14 `run_for` entries); NEW requeues an element once, BASE up to
  13 times where another member is runnable (window 16 on one worker; 7.3 at 8 workers).
- The conflict section re-executes only at 15 workers with window 16 (window 0 runs every member
  as the head; on one worker each candidate reads the counter after its predecessor established
  it): every element once in both arms (9 999 and 9 997 of 10 000; four repeats each, at 8
  workers too, 9 996 to 9 999), so both arms do the same work. NEW's 28 polls and 26 budget exits
  an element against BASE's 21 and 19 are the review's finding 1: BASE runs a re-execution's
  first 8 192 steps, begun outside the attempt, as one `run_for` without a poll and with one
  budget exit, NEW as 8 sub-quanta — the same steps, 7 more `run_for` entries an element (about
  0.5 µs at 0.07 µs each). (Before the fix, at 04:38, NEW read 21 and 19 too.)

**Checks** (2026-12-08 04:22–04:37, on the slice's tree): `mt-interp`'s every test (244, its
12 binaries side by side); clippy on the host and for `x86_64-pc-windows-msvc`, rustdoc of
`mt-interp` and `mt-jit`; `tools/docs_check.py` and `tools/cli_doc_check.py`; check.sh's JIT gates
verbatim against a fresh reference run (the suite 2 009 passed, 130 skipped): the stress, verify
and differential lanes (the suite 2 009 passed, 0 failed in each; the soak's selection over seeds
1..20, 925; the Level 0 workloads 150 and 150 runs, the rows 70, every digest the oracle's), the
pairing 7 472 outcomes, none disagreeing, every count it asks for met (`attempt_entries` in each
of the four); the suite under `--parallel --jit off` (2 009 passed), Conformance-LevelZero under
`--level0` (48 passed, 34 skipped) and under `--level0=broad` with Example 20 (84 passed). The full
check.sh is the batch's.
After the review's fixes (2026-12-08 05:06–05:35, the runtime code 35206d3c's): `mt-interp`'s
every test (247); clippy on the host and for Windows, rustdoc, `tools/docs_check.py` and
`tools/cli_doc_check.py`; the JIT gates as above against a fresh reference run: the stress, verify
and parallel lanes 2 009 passed each, the Level 0 workloads 150 and 150 runs and the rows 70, none
disagreeing; the suite under `--jit off` 2 009, `--level0` 48 (34 skipped), `--level0=broad` 84.
**One failure, not reproduced**: in the soak's selection (seeds 1..20, beside the other two lanes)
`FamilyLitmusTest>>testNoCandidateRunsOnAnInconsistentView` failed at seed 8 — two arrivals at
`'readX 1'` expected, one counted (its trace: C1's first execution, held there, re-executed
without passing it, after C0's establishment) —, so the pairing reported 1 disagreement of 7 472.
Not reproduced: three more runs of the soak's selection beside the stress lane, 923 passed each,
BASE's binary once too, and the test alone over seeds 1..200 with the JIT on and off. A race of
the script's release with the member's invalidation is the reading; the change touches members
outside their attempts, not a held one, only their timing. Open for the batch's check.sh.

**The hold's plan** (written before any number, 2026-12-08; the integrator books and runs it).
- *Arms.* BASE = main 4a774fe9 (WS-J6 merged), NEW = ws-j6b's tip; each a `git archive` built
  `cargo build --release -p manytalk` at L0 and L1 (`RUSTFLAGS=-C metadata=placement-1`), each tree
  building its own image; the benches named by `--manytalk` and `--image`; `MANYTALK_JIT=on` or
  `off`, nothing else of the JIT's set.
- *Commands*, each arm, layout and JIT setting: (1) `family_costs --only scaling --bodies 10
  --runs 3 --workers 1,8,15` (G.5's 10 µs rows outside a transaction and inside, windows 0 and
  16); (2) `family_costs --only conflict --runs 3 --workers 1,15` (real dooms: every candidate
  re-executes). L0 then L1; the JIT on (NEW first in each pair), then off (BASE first). L1 with the
  JIT off is cut first if the slot runs short.
- *The comparison*: every row per iteration, (elapsed / L)_NEW over (elapsed / L)_BASE, L per arm
  (D171), the raw ratio beside it — WS-J6's lesson: arms whose code differs are compared per
  iteration.
- *Rules* (amended after the slice's review, before any number): (1) the JIT on, G.5 inside with
  window 16 at 1 and 8 workers: NEW below BASE per iteration at L0 and L1; at 15 workers within
  1.05 (its counts moved least, picks 4.5 → 3.0 an element); (2) the JIT on, every
  in-transaction row of both commands within 1.05 of BASE per iteration; (3) the JIT on, the
  conflict rows within 1.05 (in rule 2, stated alone); (4) the JIT off, every row within 1.05 (a
  scale of 1 is main's loop); (5) the JIT on, G.5 outside a transaction within 1.05 at every
  worker count (`run_quanta` changed for every process); (6) beside, no criterion: still at
  least 8× outside at 15 workers, the raw ratios, the brackets. The conflict rows' re-executions
  an element, untimed, in both arms (the counts above), recorded beside their timings. A row
  failing rules 1, 2, 3 or 5 is reported with its untimed counts and, its bracket marked, run once
  more; the decision is the integrator's.
- *Expected*, read rather than required: window 16 at 1 and 8 workers about 0.80–0.95 per
  iteration on the release machine (the Windows machine's estimate 0.70–0.80), window 0 about
  1.00, the conflict rows about 1.00, the JIT off 1.00. About 40–50 minutes under the lock.

**The hold** (2026-12-08, the integrator's; RESULTS.md's "WS-J6b: sub-quanta inside attempts",
every ratio and bracket there): NEW 35206d3c against OLD 4a774fe9 at L0 and L1, the measuring lock
06:02:51–06:39:15 under D55's floor (5 %), the 16 commands once each, one noisy run repeated.
Rules 1, 2, 3, 5 and 6 met: window 16 at 1 worker 0.900 and 0.919 per iteration, at 8 workers 0.690
and 0.700 (the operation's speed-up 2.78× → 3.98× at L0), at 15 workers 0.943 and 0.927; window 0
0.964–0.979; the conflict rows 0.909–1.035, the highest at 15 workers with window 16 (1.035 and
1.023), read with the counts: the same re-executions, 7 more polls an element from the poll gap's
fix; G.5 outside 0.969–1.042, 9.80× and 10.01× at 15 workers. Rule 4 (the JIT off) not met at
one layout in 3 of 32 rows, met at the other (1.093, 1.059 and 1.060, each below 1.00 at its other
layout): read as layout and noise, the integrator's decision (D75), a scale of 1 being main's
loop in behaviour.

## Implementation notes (slice WS-P15: the JIT column on main, 2026-12-08 and 09)

Measuring and documents only; no code changed. Main's JIT-on arm at 3c1bf8b0, the binary's default
(every `MANYTALK_*` variable unset), read at L0 and L1 over every command WS-P14 read in both arms,
beside 0.8.0's JIT off and JIT on (RESULTS.md, "The JIT column on main (`3c1bf8b0`)"; five holds
under D55's rule on the night of 2026-12-08, 113.3 minutes of the measuring lock: H4 for the rows
read once in 0.8.0 that a change since could move, RH for H4's two marked commands once more). It
is not a baseline.
- *The checks on the JIT-on arm*, L0 (L1): G.5's 10 µs bodies outside a transaction on 15 workers
  9.15× (10.11×) against 8×, Q.2 8.60× (8.63×) against 7×, D38's row 3.43× (3.49×) against 2.5×
  for 0.8 (5× the target, not reached); 0.8.0's JIT on read 7.20×, 8.31× and 3.27×, its JIT off,
  which binds (D172 (1)), 10.19×, 8.66× and 3.02×. G.5's 8×, 0.8.0's known limit with the JIT on,
  is met. Whether the checks bind the JIT-on arm again (D172's condition) is the administrator's
  decision; these readings are its input.
- *Main against 0.8.0's JIT on*, every time and rate cell by cell, per iteration where the bench
  sizes its bodies (D171): 32 of 720 above 1.05 at both layouts (flagged), 21 in the section's
  table, 8 at the readings' resolution and 3 derived differences of rows in the table; 75
  more at one layout. J3b3's two inside-attempt rows over 1 000 locations (the first owned write
  1.079 (1.087), the `SharedStorage` read 1.066 (1.084); in the bench's added cost 7.0 (8.0) and
  6.5 (7.5) ns more) are WS-K71's exact index, as WS-K71's own hold found (RESULTS.md, "WS-K71: one
  read-set entry per location"); a
  discarded layer's replay (1.056 to 1.178) names WS-K71's undo-log index as a candidate, not
  checked. Named without a cause (D75): G.5's 10 µs bodies with window 0 on 2 workers (1.054 to
  1.067); the per-invocation cost of its 100 µs bodies with window 0 on one worker, a difference of
  two readings of about 1 000 ms (65 ms against 28 ms); a non-ASCII `size` at 16 384 characters; a
  scope's fork on one worker; fewer collections a second in `gc_costs`' allocating futures (0.540
  to 0.932, allocated MB/s 0.977 to 1.055 of 0.8.0's); and on the reference executor M4's
  `parallelCollect:` 1.070 (1.136) and an actor's request round trip 1.051 (1.063). Of the rows
  read once in 0.8.0 (H4, its two marked commands repeated in RH and the repeats kept), none is
  flagged: C.1's `Plain` loop at `MT_PAD` 0 read 1.009 (0.996) on the repeat, 1.063 (1.053) in H4's
  marked run; the kept readings of all of them, the stack band on the reference executor, the
  roots' pauses and Level 0's idle rows included, read 0.957 to 1.044.
- *The soaks*: the soak's wall 112.8 s for 1 063 tests against 0.8.0's 132.7 s for 1 055 with the
  JIT on, 0.843 (0.879) over the 925 tests both passed; `gc_costs --only soak` as 0.8.0's per test.
- *Untimed*: every JIT-on command compiled in some process (`MANYTALK_JIT_STATS`, refused 0), as
  many methods per process as in 0.8.0's smoke runs; the budget exits, as counts, 8 to 10 times
  fewer outside attempts and 1.0 to 1.6 times fewer inside them.

## Implementation notes (slice WS-K80: the code budget at size, 2026-12-10)

The size audit's F9 (WS-K70): the code table and the 64 MiB budget bound the working set, a full
region flushed whole, and a working set past it, called in a cycle, compiled everything again at
every pass — the audit's round robin over 300 000 methods compiled 900 164 times in three passes,
the JIT slower than the interpreter. Planned at 01:05 as a payback rule and a default budget sized
from the image's code; at 01:20 the administrator decided otherwise (D185): no sized default —
an image's count tells nothing of the hot path —, a region that grows on its misses up to a limit
the session may set, the payback rule kept; at 02:00, after the doit series' census, the integrator
widened it: a full region decides in a world stop with the census of its code (A.4's decision
table). Two commits, either of which may be dropped: the payback rule (A.4's first amendment),
then the growing region, its decision and `--jit-code-limit` (the second). No corpus, image
format, bytecode or frame layout changed.

- *Neither a partial flush nor denser code.* No replacement policy (oldest, least recently used)
  hits in a cyclic working set larger than the cache, so a partial flush would recompile as much
  in the round robin; the coldest first would count uses on compiled code's path, where an inline
  cache's hit never enters the runtime; and unlinking one method's code while frames, inline caches
  and continuations of other workers may name it is a correctness surface of its own. Denser code
  — a compiled send's inline-cache check and frame push are about 600 bytes of a method's 5.9 KB —
  would need an out-of-line stub on every compiled send, work on the hot path.
- *The payback rule as built* (`mt-jit`'s `Region::mark_full`, `check_payback`, `add_steps`;
  `Jit::count_steps`). *The steps are the step budget's* (the integrator's point): `run_jit`
  subtracts what is left of its quantum's budget from what it was given and hands the difference to
  `Jit::count_steps` once a quantum; the interpreter's step loop counts nothing more. A worker adds
  its count to the region's atomic every 65 536 steps (`STEP_BATCH`), and only while the region is
  full does that addition take the table's lock to test the payback. *Where the notes are cleared*
  (the integrator's point): a worker notes a hash it found absent in its own index (`ABSENT`) and
  an entry it found refused or left uncompiled in a bit; `Jit::sync`, at every turn of `run_jit`,
  clears them when the flush count moved — and, with the growth, the deferred ones when the growth
  count moved —, and a frame stamped "no entry" carries the flush count (and the growth count), so
  that a method refused during the wait is looked up afresh and compiled at its next activation or
  turn after the flush (`a_method_deferred_while_the_region_waits_runs_compiled_after_the_flush`,
  `a_full_region_waits_for_its_payback_then_compiles_what_it_refused`).
- *The growing region as built* (A.4's second amendment). `mt-platform`'s `CodeRegion::reserve`
  maps the limit's length and makes its first part usable, `CodeRegion::commit` the rest as asked;
  `mt-jit`'s `Region::growing(size, limit, stress)`, `Region::new` a fixed region of the test
  knob; the misses (`Jit::count_miss` on the repeat paths, `Table::previous` for the
  recompilations), `Region::consider_growth`, `grow_to`, `grow_to_fit` for code larger than the
  region, the observation window in `mark_full`; `mt-interp`'s "no entry" stamp with the growth
  count (`no_entry`), `World::enable_jit(stress, size, limit)`; `manytalk`'s `--jit-code-limit`,
  `MANYTALK_JIT_CODE_LIMIT`, `RuntimeOptions::jit_code_size`. The first measurements counted a
  first refusal as a miss, as the administrator's definition read: a series of 300 000 doits
  (`Compiler evaluate:`, each compiled once, as an MCP session's are) then grew the region to its
  1 GiB cap, its census at the last fill 36 live entries, 0.13 MB of live code and 1.07 GB of dead
  (maximum resident set 1.44 GB); a first refusal is no miss since. Then the region stayed full
  of dead doits, every later doit and any new hot method interpreted until the payback's 1.07
  billion steps: hence the decision (`Region::decide`, `DEAD_SHARE`, `RECHECK_STEPS_PER_BYTE`;
  `mt-interp`'s `jit_flush`, which takes the census in the stop it already made for the flush).
- *Windows* (the integrator's point): the section is `SEC_RESERVE`'s and its pages committed as the
  region grows (`VirtualAlloc` with `MEM_COMMIT` on both views), so that its commit charge follows
  the region's size as macOS's residency follows the code written; about 40 lines in
  `code_region.rs`. Compiled for `x86_64-pc-windows-msvc` and reviewed by reading in this slice;
  **run on the administrator's Windows machine by slice WS-K80W** (2026-12-11, main 5011ac04,
  rustc 1.99.1, untimed, beside another slice's builds), everything passing:
  - *the unit tests*: `mt-platform`'s six `code_region` tests —
    `a_region_grows_within_its_reservation_past_one_gib` among them (the commitment through both
    views, a write past 1 GiB read back through the executable view) —, `mt-jit`'s 43 (the growth
    and decision tests among them), `mt-interp`'s `tests/jit.rs` 30 (the x86-64 back end's growth
    under live compiled frames and inline caches, up to the limit and no further, a region of dead
    doits flushed for a hot set), `manytalk`'s `the_jit_code_limit_is_parsed_and_bounds_the_region`
    (4095M the largest, 4G refused);
  - *the image suite* on the release binary, `--parallel --jit on` (63 workers): at the default
    2 298 passed, 0 failed, 0 errors, 133 skipped (47 s), 19 638 compilations, no flush, **grown
    twice, to 256 MiB** — x86-64's code is larger, 144 MB where arm64's is 119 MB —, the census
    live at both fills (9 876 of 9 986 entries at 64 MiB, 18 210 of 18 734 at 128 MiB); under
    `MANYTALK_JIT_CODE_BUDGET=16K` the same results in 96 s, 52 400 compilations and 14 136
    flushes; with `--jit-code-limit 4095M` the same results (46 s, grown twice); `--jit-code-limit
    4096M` a usage error (exit 2: "`4096M` is not a code limit: … from 16K to 4095M (ADR-036
    A.4)"), and `MANYTALK_JIT_CODE_LIMIT=4096M` reported and ignored, the session at the default;
  - *the assumption, confirmed* (`a_page_committed_through_one_view_is_committed_in_the_other`,
    `VirtualQuery` of both views): a page committed through either view is the section's,
    committed in the other with that view's own protection (`PAGE_READWRITE`,
    `PAGE_EXECUTE_READ`); the second `VirtualAlloc` finds it committed and changes nothing — kept;
  - *the commit charge*
    (`a_growth_is_charged_to_the_system_by_its_size_and_not_to_private_bytes`): a growth by
    128 MiB raised the system's commit charge by exactly 131 072 KiB (by 262 144 KiB for 256 MiB
    in a first run) and the process's private bytes by nothing — the section's pages are shared
    commit, charged to the commit limit, not to the process's private bytes (Task Manager's
    commit size). The reservation itself charges the process its views' page tables, about a
    256th of the reservation (4 160 KiB of private bytes for 1 GiB, 8 208 KiB for 2 GiB), and the
    system the section's page entries, about a 512th: beside the 64 MiB committed, about 6 MiB at
    the default limit and 24 MiB at 4095M.
- *Determinism* (the integrator's point): whether and when a method compiles now depends on the
  steps and misses of every worker, as it already depended on which worker ran it first and on
  the flush's stop. The reference executor never compiles (B.8), so no seeded run and no oracle
  moves.
- *What moving compiled code would have to fix up* (the administrator's question of a compacting
  flush; nothing of it built, and D186 dropped it). The region does not fragment — it is
  appended to and flushed whole —, but it accumulates code nobody runs any more: methods the
  collector let go (their weak array slots cleared), edited methods' old code, doits run once. A
  compacting flush would slide the live code down and drop the rest. Compiled code itself is
  position-independent but for absolute addresses of the trampolines and the helpers, which do not
  move (the prefix stays) — no `adr`, no PC-relative literal of its own code, intra-method
  branches relative —, so a method moves by a copy; what names its address must be rewritten or
  dropped:
  - the table's records: each `Compiled`'s entry points (`EntryRecord::entry`, `resume`) and
    continuations (`Cont::address`) are absolute — rebuilt from the method's offsets at the new
    base, a new record published (the records are immutable and shared by `Arc`);
  - every worker's mirror and continuation table (`ContTable::records`, read by compiled returns)
    point at the old records — re-mirrored at a count that moves with the compaction, as `sync`
    follows a flush;
  - every worker's inline caches hold the callee's absolute entry (`IcEntry::entry`) — emptied
    (refilled at their next miss) or rewritten;
  - frames hold no code address — the code field is an index, the flush count and a
    continuation's ordinal (`jit_index`, `jit_flush`, `jit_cont`, `jit_cont_pc`) — so they stay
    valid where indices are kept; if the compaction renumbers entries, the runtime's weak array
    (indexed alike) and every frame's index must follow, or the flush count moves and every frame
    goes stale as at a flush;
  - the native stacks: no worker may be inside compiled code, nor inside a helper that returns
    into it, when the bytes move — the flush's rule (the workers' "executing" flags read clear, a
    helper aborting with `EXIT_FLUSHED` when the count moved), so the compaction runs in the world
    stop and is a flush for the code that runs;
  - icache coherence: the moved bytes are new code — written through the W^X path, published
    (`CodeRegion::publish`: `sys_icache_invalidate`, `FlushInstructionCache`), and a newer
    generation so that every worker's next entry makes its `isb`;
  - Windows' unwind table: its fourth `RUNTIME_FUNCTION` covers the whole code range, from the
    `int3` before it to the limit, with one unwind info (compiled code at the entry's depth),
    registered once over the reservation — unchanged;
  - the region's accounting: the published end, the payback's bytes and the growth rule's counts.

  What it would save is the recompilation of the live code a flush drops, at about 1.2 ns a byte —
  an upper bound, since live code is compiled again only where it runs again: nothing in the suite
  and the round robin, which never flush at the default (their code 0.3 % and 0 % dead at the fill);
  in the 150 000 doits 10.7, 19.1, 27.4, 0.1 and 25.8 MB at its five flushes, 0.1 to 33 ms a flush
  and about 100 ms over the series' 19.5 s (0.5 %); the suite under the 16K knob 181.5 MB over its
  13 914 flushes, about 13 KB and 16 µs a flush and 0.22 s over its 73 s (0.3 %), its code never
  found dead. Milliseconds a flush: no case for a compacting flush on these numbers, and the
  administrator dropped it (D186).
- *The review of b3decb83* (merge after fixes; growth's memory safety, the stamp, the hot path and
  the option held). Fixed in a third commit: a dead-code flush no longer refills the table's
  memory of recompilations (finding 1, A.4); a region its inline caches' sites filled no longer
  grows; Windows reports a refused first commitment as the Arbitrary Code Guard's where the system
  answers 1655, and its tests of a limit past 1 GiB grow the reservation by a megabyte, not a
  GiB; the documents say what the misses count and what memory a grown region holds. *Known
  limits*: the census sees dead only what a collection let go, so a decision the misses ask for
  before the collection has run — a hot set arriving just after a doit series, its methods not yet
  collected — grows where a flush would do; the limit bounds it, and the repeated decision flushes
  the dead code once the collector found it (the growth is kept). A grown region does not give
  its pages back at a flush. *Follow-ups*: giving a grown region's pages back at a flush above
  its first size — on macOS `madvise` (`MADV_FREE_REUSABLE`, then `MADV_FREE_REUSE` before the
  pages are written again, for the footprint's accounting) on the published part rewound, on
  Windows `VirtualFree(MEM_DECOMMIT)` of both views and a commitment as the appends reach the
  pages again (`CodeRegion::write` checks the committed part) — not built here: the region keeps
  its size because its working set asked for it and refills it, the gain is for a session idle
  after a dead-code flush, and the Windows half cannot be run here.
- *Numbers* (untimed counts of `MANYTALK_JIT_STATS` and `MANYTALK_JIT_CENSUS`, the release binary
  on macOS on arm64, `--parallel` with 15 workers; main 86b8e677 before; the round robin's image
  `c30000m10`, 300 000 methods, 3 passes, from WS-K70's sweep):

  | Run | Before | After |
  |---|---|---|
  | The suite, the default (2297 passed both) | 22 612 compilations, 1 flush | 19 480 compilations, no flush, grown once to 128 MiB |
  | The suite, `MANYTALK_JIT_CODE_BUDGET=16K` | 183 million compilations, 51 million flushes, 47 tests over their time limit (1 121 s) | 56 723 compilations, 13 914 flushes, 0 errors (73 s) |
  | The round robin, the default | 900 164 compilations, 8 flushes | 261 770 compilations, no flush, grown twice to 256 MiB |
  | The round robin, `--jit-code-limit 128M` | — | 204 340 compilations, grown once to the limit, no flush (the payback rule) |
  | 150 000 doits (`Compiler evaluate:`) | 150 296 compilations, 9 flushes, 185 MB resident at most | 87 390 compilations, 5 flushes, 64 MiB, 188 MB resident at most |

  The census at the suite's fill: 12 120 of 12 406 entries live, 66.8 MB of code live and 0.23 MB
  dead; the round robin's fills, nothing dead; 30 000 doits' fill, 2 679 entries live, 10.9 MB
  live and 56.0 MB dead (84 %: flushed). The round robin's passes on a busy machine, wall times,
  no timed result: 571, 557, 565 ms before, 322, 327, 260 ms after, 444, 457, 439 ms with the JIT
  off. The 300 000 doits of the first measurement no longer fit `manytalk run`'s 200 million
  steps of its own, whatever the JIT (with it off too); 150 000 do.
- *An image of 300 000 methods* (the integrator's question): at today's density — 2.1 compiled
  units a method run and about 6 KB of code a unit (the suite's 119 MB in 19 480) — all of its
  code would take about 3.7 GB, past the default limit: the region grows to 1 GiB where the misses
  show it, then flushes what died and waits for its payback. One session's commit charge on
  Windows there is the limit and the trampolines' page, 1 GiB and 4 KiB (64 MiB and 4 KiB until it
  grows); `--jit-code-limit 4095M` takes it to Windows' ceiling.
- *What could not run here*: the x86-64 back end and the Windows half — `SEC_RESERVE`'s commit as
  the region grows, the 4095M ceiling — are compiled (clippy for `x86_64-pc-windows-msvc`) and
  reviewed by reading, not run (run since by slice WS-K80W: the *Windows* bullet above); no timed
  reading was taken (no hold asked), so the before and after rows are counts.

## Implementation notes (slice WS-K85: the gates side by side in the check's tail, 2026-12-11)

The profiling round's A1 (the administrator's decision D187: no coverage trade) moves J1c's gates
into `scripts/check.sh`'s new tail. Every run, setting, limit and threshold above stays; what
changes is when the runs start and how many processes the exit stress takes.

- **The order.** The reference executor's whole suite runs alone, as before the oracle. Then the
  gates' runs start together with the tail's others — the legs and the suite under the parallel
  executor, the verifying binary's four runs —, each into a log of its own printed whole in a fixed
  order, every run going whatever another answered, and the pairing after them all. J1c's three
  lanes become four runs (`stress` in two), the differential's runs keeping their order within it.
- **The exit stress in two shards.** The stress lane was the gates' longest (199 s at J1c, 156 s in
  WS-PF2's shape), one process. It now runs as two, each the same command over half of the suite's
  classes: `tools/suite_shards.py plan` puts each class of the oracle's results file in one shard,
  the longest first by its summed duration (WS-PF2's runs: 79.0 and 76.3 s of the 155.3 s), each
  shard's `--filter Package.Class>>` arguments in a file of its own (a filter that would select
  another class's test is refused). `--complete-pair ORACLE stress-1.json,stress-2.json` pairs the
  two as one flagged run: every test of the oracle run once, every outcome the oracle's.
- **The thresholds per process.** J1c's counts are a process's: the flushes a 1M budget forces in
  what one process compiles, the exits the stress takes of the entries one process makes, the
  collections GC stress forces in one heap. Each shard is such a process, so each is asked for each
  count as the one run was — at least 1 000 flushes, one stress exit, stress exits at nine in ten
  entries or more, one forced collection, and methods compiled and entered (`--jit-stats`) —, not
  their sum, which would let one shard's count hide the other's loss. `attempt_entries` is the one
  count asked of the two together (`--jit-sum`, new in `tools/level0_diff.py results`): it asks
  that the suite's transaction classes entered code compiled for attempts, and a shard without one
  enters none legitimately. The margins, the one process against each shard (counts, not times:
  WS-K85's untimed check of 2026-12-11 on the release machine):

  | Count | At least | One process (5011ac04's check) | Shard 1 | Shard 2 |
  |---|---|---|---|---|
  | flushes | 1 000 | 28 946 | 12 969 | 15 822 |
  | exit_stress / entries | 0.9 | 0.99907 | 0.99884 | 0.99927 |
  | exit_stress | 1 | 2 758 373 421 | 1 345 735 009 | 1 326 514 167 |
  | gc_stress | 1 | 2 701 | 1 462 | 1 187 |
  | compiled | 1 | 5 406 973 | 2 414 996 | 2 978 575 |
  | entries | 1 | 2 760 951 484 | 1 347 294 684 | 1 327 479 210 |
  | attempt_entries | 1 (summed) | 44 786 386 | 43 731 770 | 1 107 428 (summed 44 839 198) |

  The flushes' margin falls from 29 times the threshold to 13 and 16 times, still an order of
  magnitude above what a lost budget leaves (one or two at the 64M default); the ratio's stays at
  0.999; the two shards together compile and flush what the one process did, within a percent
  (5.39 M against 5.41 M compilations, 28 791 against 28 946 flushes), each in a region of its own.
  Both shards entered attempts' code in this plan; the sum keeps a plan that puts every
  transaction class in one shard from failing the other. The shards were planned at 27.8 s each of
  the reference run's durations (178 classes and 1 895 tests, 40 classes and 536 tests). Two quiet
  checks at opt-level 1 (WS-K84's profiles) counted the same: 12 905 and 15 998, 12 431 and 16 498
  flushes; ratios 0.99878 to 0.99932; 1 446 and 1 204, 1 459 and 1 201 forced collections;
  attempt_entries summed 44 735 112 and 44 788 044. The shards took 98 and 85 s, 96 and 87 s,
  beside the tail's other runs.

- **The differential's workloads and rows** run eight at once (`--jobs 8`), each run with a stats
  file of its own, the report as at one (`tools/tests/test_level0_diff.py` compares the two).

## Implementation notes (slice WS-K90: the inlined `ifNil:` family, 2026-12-15)

ADR-004's amendment of slice WS-K90 compiles `ifNil:`, `ifNotNil:` and their two-argument forms
with literal blocks to `dup pushNil sendSpecial ==` and a conditional jump. The JIT compiles the
form through its existing templates — `dup`, `pushNil`, `sendSpecial ==`, the jumps,
`popBindTemporary` — and nothing in `mt-jit` changed: the differential's rows gained the
`ifNotNil` row (`platform_costs`' new `interp` row, an Array of eight objects and eight nils),
which passes in all five configurations, the exit stress, the 16K budget and GC stress among them.

**The follow-up, after the administrator's decision on overrides of `==` (main, 2026-12-15):**
a test of a heap or immediate operand against nil is a send of `==` (the template's fast path, A.5,
takes equal words and two immediates only), about 35 ns a test on the release machine (untimed,
the slice's measurement under the reference executor), the one cost per site the inlined form
adds. The slice built a nil fast path in the interpreter alone — nil's word against an immediate
or a reference whose class index is not `UndefinedObject`'s answered without the send — and took
it out after its review, since against a class that overrides `==` the interpreter then answered
otherwise than this template, which sends (`ObjectProtocolTest >>
testAnOverrideOfIdentityIsWhatBothExecutorsSend` holds both to the send). Once the administrator
has decided whether defining `==` or `~~` is a policy error, the fast path goes into both: the
interpreter's `special_fast_path` and a header load of the class index in the arm64 and x86-64
`sendSpecial ==` templates, with their golden listings and the Windows machine's runs. Built by
slice WS-K93 after D190, without the header load (its notes below).

## Implementation notes (slice WS-K93: identity is the VM's, the `== nil` fast path, 2026-12-15)

The administrator's decision D190 (ADR-004's amendment of slice WS-K93): the runtime answers `==`
and `~~` before any lookup, for every receiver, and no class but `Object` may define either. With
that, WS-K90's follow-up goes into both executors.

**The templates.** arm64's and x86-64's `sendSpecial ==` and `~~` (`special_fast` in `compile.rs`
and `compile_x64.rs`) answer the operand pairs the interpreter's `special_fast_path` answers:

- equal words: identical;
- two different immediates: not identical;
- nil against any other immediate or reference: not identical.

The last case is new. After the compare of the two words, each operand is tested by its tag. A
deferred word goes to the helper, and an immediate passes. A reference passes only when one of the
pair is nil's word, loaded from `Ctx`'s `nil` (arm64: `ldr x6, [ctx, nil]` once, then `cmp x0, x6`
and `cmp x1, x6`; x86-64: `cmp r8, [ctx + nil]` and `cmp r9, [ctx + nil]`). The null word goes to
the helper. The template needs no header load: no second `UndefinedObject` exists (D190 (2): `basicNew`, `fromFields:` and
the copies refuse one, the loader refuses an image that carries one), and no class answers `==`
itself, so `identityEqual` answers false for every such pair.

The arm64 template uses only forms the golden encodings already cover. x86-64's golden listing
(`crates/mt-jit/golden/x64.lst`) was rewritten and checked against the system's assembler
(`tools/x64_golden_check.py`: 108 goldens and the listing's instructions match, clang and
llvm-objdump). The template tests compare each selector's template with `special_model` over
`special_values`, which now holds nil's word (`SPECIAL_NIL`, in `Ctx::nil`), a second reference and
two deferred words, both operand orders. arm64's run on the Mac and pass. x86-64's ran against
the model on 2026-12-15, at the slice's head, on both x86 machines, and passed. On the
administrator's Windows machine (the Win64 convention) that was
`the_special_selector_templates_compute_as_the_interpreter`, beside the golden listing and the
unwinding tests, and `tests/jit.rs` with the identity doits under the JIT. On the Linux machine
(the System V convention) it was a scratch test, never committed, in an mmap'd region: 715 064
operand pairs over the 14 selectors. What the slice changed of x86-64 is this one template's body.
Its registers are the ones the template clobbered before (`r10`, and `rax`, `rdx`, `r11` by the
contract above): the trampolines, the unwind data and the calling convention are unchanged.

**The helper.** The case without a fast path still calls the send helper. Its `send_for_jit` now
answers `==` and `~~` before the prelude and the lookup (`Interpreter::identity_send`), as `send_at`
does. The answer fills no inline cache, so a literal send of either selector is answered there
every time. Two different references, neither nil, take this path: two completed values may be
identical in different words, and so may two of a branch's stand-ins.

**The general rule** for every identity fast path, template or interpreter: identical for equal
words; not identical for two different immediates, or for nil against another immediate or
reference; anything else asks `Interpreter::identical`. A fast path that answers false for two different
references, neither of them nil, would contradict representation identity (§1.1–1.2).

`tests/jit.rs`' differential gained three doits, which answer alike with the JIT off, on and under
the exit stress:

- `perform:` and `perform:withArguments:` of both selectors;
- separately built Fractions;
- nil against references, SmallIntegers, a Character, a Float, a Fraction and `true` on either
  side, with the inlined `ifNil:ifNotNil:`.

## Implementation notes (`=` and `~=` of the Foundation 0.10.0, 2026-12-24)

§1.7.4; ADR-004's amendment of the same date. No template changes on either architecture:
`special_fast` answers `sendSpecial =` and `~=` for two SmallIntegers alone and sends every other pair
to the helper, whose `send_for_jit` now decides `=` and `~=` before the prelude and the lookup
(`Interpreter::equality_send`), as `send_at` does.

**No inline cache holds an `=` method.** A hit enters the callee without a look at the argument. A
literal send of `=` whose site met an identity argument first would then activate the method for a
value; a compiled `super = x` even more so, since its site has one key for every receiver
(`SUPER_KEY`). `send_for_jit` therefore answers "not cacheable" for `=`. A `~=` between two identity
objects pushes two frames, the negating one and the `=` method's, so the helper answers
`EXIT_REENTER` and `run_jit` goes on with the frames as it finds them.

**A site that never fills its cache has no other effect.** `helper_sends` counts the call and
`ic_fills` does not move; both are read by the reports alone. Nothing recompiles, evicts or flushes on
misses: the payback rule counts a worker's steps (slice WS-K80), and Level 0's candidacy is asked in
the `Level0` mode, which runs no compiled code. `sendSpecial` sites never had a cache.

The cost and its unbuilt remedy — compiled code tests the argument's branch bit first and uses the
cache when both operands are identity objects — are in ADR-004's amendment.

`tests/jit.rs`' differential has two doits for it: a compiled `super =` site warm with an identity
argument that then meets values, with every other form beside it and the activations counted; and `~=`,
`hash` and `identityHash` in a compiled loop.

## Implementation notes (slice WS-Y2: B.5's `emit_ref_store` with ADR-037's predicate, 2026-12-16)

ADR-037's amendment of B.5, applied by the first slice of its build (the administrator's decision
D195 (3): "the JIT emits today's store and allocation sequences when the switch is off"). B.7 is
unchanged: nothing moves outside a stop (ADR-037 D.5).

- **The switch reaches the templates through the region.** `Region::set_low_latency`, set by the
  worker that makes its JIT from its heap's switch (`mt_interp`'s `make_jit`; every worker of a
  session the same value, before it compiles), and `Jit::compile` compiles `Plain` code with the
  predicate where it is set (`compile_as(…, local)`; `compile` is the off form, the tests' entry).
  `InAttempt` code never tests: no local object exists while an attempt runs (ADR-037 H, F.3).
- **arm64** (`compile.rs`): `emit_ref_store` emits ADR-037 C.3's (i) before the store,
  `ldr x2, [x19, #local_base]; sub x2, value, x2; lsr x2, x2, #42; cbz x2, miss` — the value's bits
  minus space 3's base, shifted by `SPACE_SHIFT`, zero only inside space 3 —, four instructions and
  `x2` clobbered (free at each of the three store templates). The miss is the instruction's step
  stub: the interpreter's on twin executes it and its store takes the out-of-line path. The
  context's `local_base` (`base + 3·SPACE_STRIDE`, taken with the other runtime words) is the
  context's last field, so that no offset compiled code read before moved. The prototype's
  address form subtracted `space_base` and compared the shifted value with 3, a fifth instruction.
- **C.5's omissions, as built**: a return's store of the `pc` into a materialised `Context`, a
  SmallInteger, emits no predicate (`emit_immediate_store`), on both architectures; a store into a
  holder the same compiled run allocated does not occur, since compiled code allocates through
  the runtime (`createBlock`); a store of a literal, `nil`, `true` or `false` pushed just before
  is not recognised by the baseline templates and tests (a later lever, ADR-037 C.5).
- **x86-64** (`compile_x64.rs`), until slice WS-Y5 brings the predicate: under the switch every
  compiled reference store jumps to the miss — the out-of-line call always, correct, the JIT on;
  the `pc`'s store stays inline. (WS-Y5's notes: the predicate inline, as on arm64.)
- **The off emission is the one before the switch, byte for byte**: the test
  `the_off_emission_is_the_emitters_before_the_switch` digests (FNV-1a) what each template set
  emits — bytes, entry points, continuations — for the golden methods and 3 000 generated ones in
  both modes, with and without the exit stress; written at the slice's base (main deb0ea59's
  emitters, the branch's first commit, before the emitters changed): arm64 `0x08a1aa26536dcd48`,
  x86-64 `0x5c61aee72379f426`, the same after the change. The x86-64 golden listing is unchanged
  too. `the_low_latency_emission_tests_every_reference_store` counts, per method over the golden
  and 500 generated ones, arm64's predicates against the stores x86-64 takes out of line (equal,
  over a hundred methods with a store), none in `InAttempt` code or without the switch.
- **Behaviour** (`mt-interp`'s `tests/low_latency.rs`): a store of a SmallInteger whose bits lie
  at space 3's base — the one value (i) cannot tell from a local reference — reaches the
  out-of-line path once per store under every executor with the switch and never without it, and
  under the JIT the compiled store misses at each (200 more misses than without the switch).

## Implementation notes (slice WS-Y3: B.7's span and B.5's (ii) under ADR-037's switch, 2026-12-16)

ADR-037's space 3 carries objects from slice WS-Y3 on, so code compiled under `--low-latency`
meets them; without the switch the emission is unchanged (the digest of WS-Y2's notes, the same).

- **B.7 under the switch**: `locate` admits four spaces (`SPACES_IN_HEAP`, `mt_heap::HEAP_SPAN`)
  where it admitted three, in code of either mode compiled under the switch (`compile_as(…, local,
  heap_span)`; `InAttempt` code reads escaped and frozen objects of space 3 too, which stay global
  in place). Nothing moves outside a stop, as before (ADR-037 D.5).
- **B.5's (ii) on arm64**: after (i) finds the value in space 3, `local_predicate` tests the holder
  — its H0 within space 3's allocated words, and its granule's owner entry the running domain's —
  and stores inline when both hold, the miss otherwise; the context gains `local_owner` (the owner
  table's first word) and `running_domain` (`u64::MAX` for none), after `local_base`, so that no
  offset read before moved; `x16` and `x17` clobbered besides `x2`. x86-64 keeps WS-Y2's form
  (every reference store out of line) until slice WS-Y5 (its notes).

## Implementation notes (slice WS-Y5: B.5's predicate on x86-64 under ADR-037's switch, 2026-12-16)

The administrator's decision D195 (3) ("So can't we have JIT to produce different code here?
[...] the compiler could avoid it at all for my understanding."): with `--low-latency` x86-64's
`Plain` code tests ADR-037 C.3 inline, as arm64's does since slices WS-Y2 and WS-Y3; without the
switch the code is the one before it. B.7 is unchanged.

- **The form** (`compile_x64.rs`'s `local_predicate`, which `emit_ref_store` emits where `local`
  holds, outside the builds that observe every store — arm64's condition):

  ```
  mov  r9, r8                              ; (i): the value's bits
  sub  r9, qword ptr [rbx + local_base]    ;   minus space 3's base
  shr  r9, 42                              ;   SPACE_SHIFT: ZF set inside space 3's stride
  jne  store
  mov  r9, rcx                             ; (ii): the holder's H0 address
  sub  r9, qword ptr [rbx + spaces[3][0]]  ;   minus space 3's first word's
  shr  r9, 3                               ;   its word index
  mov  r10, qword ptr [rbx + spaces[3][1]]
  cmp  r9, qword ptr [r10]                 ;   below the allocated top
  jae  miss
  shr  r9, 12                              ;   GRANULE_SHIFT: its granule
  mov  r10, qword ptr [rbx + local_owner]
  mov  r10, qword ptr [r10 + r9*8]         ;   the granule's owner entry
  cmp  r10, qword ptr [rbx + running_domain]
  jne  miss
  store:
  mov  qword ptr [rcx + offset], r8
  ```

  The compares are unsigned, so a holder of another space — its H0 in another mapping, below or
  above space 3's words — is never below the top. 15 instructions and 78 bytes, (i) 20 of them;
  `r9`, `r10` and the flags clobbered.
- **Per site.** The three stores hold the value in `r8`, the holder's H0 in `rcx` (`locate`'s
  answer) and the holder in `rax`: `storeTemporary`'s into a materialised frame's context after
  the slot's check and the completed value's refusal; `storeReceiverVariable`'s after B.4's
  dispatch (`barrier_in`); `storeOuterTemporary`'s after the outer walk's check and the refusal.
  `r9` and `r10` are dead at each (the checks' scratch), nothing after the store reads them, and
  the miss is the instruction's step stub (`EXIT_STEP_MISS`), which reads only the pinned
  registers: the interpreter's on twin executes the instruction and its store takes the
  out-of-line path, as on arm64. A return's `pc` store stays `emit_immediate_store` (C.5).
- **Where x86-64 differs from arm64.** Memory operands take arm64's loads of space 3's base and
  first word into the subtractions and of the top and the running domain into the compares, and the
  scaled index takes the owner table's `add`: (ii) is 11 instructions to arm64's 14, two registers
  to its three (`x2`, `x16`, `x17`). `shr` sets ZF from its result, so (i)'s `jne` needs no `test`
  (arm64's `cbnz` tests the register). The top is compared in words, the index shifted first, where
  arm64 shifts the top into bytes. The bytes are more, 78 to arm64's 72: the context's fields lie
  past 127 bytes (32-bit displacements) and every branch is `rel32`. Under the builds that observe
  every store (`barrier-verify`, `frozen-verify`) the store is the jump to the miss, as before, and
  no predicate is counted, as on arm64 (WS-Y2's x86-64 form counted them).
- **The off form.** Without the switch `emit_ref_store` emits what it emitted before:
  `the_off_emission_is_the_emitters_before_the_switch` keeps both digests (arm64
  `0x08a1aa26536dcd48`, x86-64 `0x5c61aee72379f426`), and `the_x64_golden_listing_holds` the golden
  listing, unchanged.
- **Tests that run on the Mac.** `the_low_latency_emission_tests_every_reference_store` now reads
  x86-64's predicates in its listing, per method over the golden methods and 500 generated ones: as
  many as arm64's (and as arm64's `local_stores`), each in its form and followed by its store;
  x86-64's stores the same with the switch as without it, each reference store behind a predicate
  and the rest the returns' `pc`; none without the switch or in `InAttempt` code.
  `the_x64_predicate_computes_c3s_answer` models the probe `predicate_probe` (the predicate wrapped
  as `f(value, holder, ctx)`) instruction by instruction from its listing's text, over `local_cases`
  — space 3 with five granules allocated (the running domain's L, its LX, F, another domain's L, its
  L in part), under the running domain, none and the other, 22 values by 21 holders, 1 386 stores —
  against C.3's model (`LocalTables::model`): each answer the model's, no word read but the
  context's four, the top's, the owner table's and the stack's, the store's `r8` and `rcx` holding
  the value and the holder's H0 after it (the review RV-Y5: the probe's own writes of both hid a
  predicate that clobbered them), and no other register written but the probe's `rax` and `rbx`
  (restored) and the predicate's `r9` and `r10`. Five mutations of the form (`jae` to `ja`, the
  granule's shift less one, the entry compared with another field, the index shifted by four, the
  owner entry loaded into `r8`) each fail it. The text is held to the bytes by nine goldens of the
  predicate's forms in `x64.rs`' `golden_encodings`, which `tools/x64_golden_check.py` assembles at
  every check; the listing of the golden methods compiled under the switch (4 592 instructions)
  matched LLVM's assembler once (`--listing`; not committed, the golden listing being the off
  form's). arm64's `local_predicate` runs natively over the same stores against the same model, the
  value in `x10` and the holder's H0 in `x1` as its stores hold them, both read back after it
  (`compile.rs`' `the_local_predicate_answers_c3s_model`).
- **On x86-64, as run** (2026-12-16, 20:37 to 20:51, untimed, on m3 2f4909d9: WS-Y4's form of the
  predicate, below; the administrator's Windows machine and the Linux machine side by side):
  - *The unit tests.* On Windows mt-jit's 47 lib tests passed, among them `compile_x64.rs`'
    `the_local_predicate_answers_c3s_model` (the probe natively over `local_cases`' 1 914 stores),
    the special selectors' templates and the unwinding tests; mt-heap's 18 local-space tests (the
    space's Windows reservation arm, its first run, ADR-037's notes of WS-Y3); mt-interp's
    `tests/low_latency.rs` (compiled x86-64 stores under the switch missing to the on twin). On
    Linux the same, with a scratch test (never committed) running the same probe natively in a
    mapping of its own, called as `extern "win64"`: 1 914 stores, each C.3's answer.
  - *The image suite's `--low-latency` legs*, each paired with the reference executor's run
    without the switch, every leg with `MANYTALK_LOCAL_VERIFY=1`: the reference executor's every
    outcome the oracle's on both machines; the interpreter's (`--parallel --jit off`, the
    verifying binary; 63 workers on Windows, 127 on Linux) and the JIT's on Windows (`--parallel
    --jit on`: 22 009 methods compiled, 2.66 M entries, 16 607 reference stores compiled with the
    predicate) every outcome the oracle's but one, `ActorReclamationTest>>
    testATableFullOfBusyActorsRefusesASpawn`, which timed out at the default 10 s: the run left
    out the legs' `--timeout 60` (ADR-037's notes of WS-Y3b, the review RV-Y3's F5 (e)). The test
    alone, 10 runs a form, `--parallel` at the default workers (min, median, max): without the
    switch 82, 88, 102 ms on Windows (`--jit on` 68, 71, 75) and 121, 124, 126 ms on Linux; with
    it 96, 99, 107 ms (`--jit on` 81, 84.5, 89) and 132, 136.5, 141 ms; with it and the local
    checks 23.8, 24.1, 27.4 s and 20.5, 20.9, 23.0 s, every run passing at `--timeout 60`. The
    cause is the checks' walk of the holders outside each local collection's roots (O(world +
    ledger + scheduler) a collection, RV-Y3's F5 (e)), which the legs' `--timeout 60` allows for.
    With the switch alone the medians read 12.5 % slower interpreted and 19 % compiled on Windows,
    10 % on Linux: untimed and actor-heavy (an actor's domain lives one turn, the review RV-Y3's
    F3), a row for the holds, not a finding. Every leg's local space allocated locally, and its
    checks found no violation. The first Windows step was at 20:45:30 for the diagnostic and at
    20:37:47 for the run, the last at 20:51:10; Linux was clean at 20:49:54.

## Implementation notes (slice WS-Y4: B.5's (ii) with the escaped bit, 2026-12-16)

ADR-037 C.3 (ii) as WS-Y4 amended it: a holder whose granule's owner entry is the running
domain's LX (a granule holding an escaped object, an adopted orphan's among them) is answered
inline when its own escaped bit is clear (the interpreter's on twin does the same). The context
gains `local_escaped`, the escaped bitmap's first word (a bit per two words of space 3), last,
after `running_domain`, so that no offset read before moved (512 on both architectures). The L
entry's path is as before but for its last branch, now to the store; the rest is reached only
where the entry is not the running domain's.

- **x86-64** (`compile_x64.rs`' `local_predicate`), after the owner entry's compare:

  ```
  je   store                               ; the domain's L
  xor  r10, qword ptr [rbx + running_domain]
  cmp  r10, 1073741824                     ; OWNER_LX alone: the domain's LX
  jne  miss
  mov  r9, rcx                             ; the holder's byte offset in space 3
  sub  r9, qword ptr [rbx + spaces[3][0]]
  shr  r9, 10                              ;   its bitmap word (two words a bit, 64 bits a word)
  mov  r10, qword ptr [rbx + local_escaped]
  mov  r10, qword ptr [r10 + r9*8]
  mov  r9, rcx                             ; the offset again (two registers)
  sub  r9, qword ptr [rbx + spaces[3][0]]
  shr  r9, 4                               ;   its bit, modulo 64 in bt
  bt   r10, r9
  jb   miss                                ; escaped
  store:
  ```

  The xor's compare holds where no domain runs (`u64::MAX`): no entry is `u64::MAX` xor LX.
  28 instructions and 147 bytes in all (WS-Y5's 15 and 78), (ii) 24 to arm64's 25; arm64 29
  words, 116 bytes (`orr` of LX into the running domain, the compare, the bitmap word by
  `ldr [x16, x17, lsl #3]`, `lsrv` and `tbnz`). Registers clobbered as before: `r9`, `r10`, the
  flags; `x2`, `x16`, `x17`.
- **Tests.** `LocalTables` gains the escaped bitmap, which `lend` names in the context, and its
  model the rule (the entry the running domain's L; or its LX with the holder's bit clear);
  `local_cases` marks objects in the LX granule — its first word's (so its second's), one in its
  second bitmap word, its last two words' — and one in an L granule of each domain (the entry
  answers first), and takes holders in the LX granule escaped and plain on either side of each
  (22 values by 30 holders under three running domains). Both architectures' predicates are held
  to it: arm64's natively, x86-64's in the instruction model (`bt` added to it: CF the bit, ZF
  unaffected) and natively on Windows. Eleven mutations each fail their test: on x86-64 `jb` to
  `jae`, the bit's shift 5, the word's shift 9, the xor with `local_base`, the bitmap read from
  `local_owner`, F for LX; on arm64 `tbnz` to `tbz`, the bit's shift 5, the word's shift 5, F for
  LX, the bitmap read from `local_owner`. Eight goldens of the new forms in `golden_encodings`
  (`tools/x64_golden_check.py`: 125 goldens), and the golden methods' `Plain` listing under the
  switch (4 683 instructions, seven predicates) matched LLVM's assembler once (`--listing`, not
  committed). `the_low_latency_emission_tests_every_reference_store` reads `jb` as (ii)'s last
  branch. The off emission's digests are unchanged.

## Amendment (slice WS-E11: the JIT's reading in the System view, 2026-12-17)

E.5's counts were read beside a run only, as `MANYTALK_JIT_STATS` writes them when the command
returns. The System view's group D (the counters' plan of 2026-12-15) reads the JIT while the
session runs, through `RuntimeDiagnostics jit` (primitive `jitStats`, a diagnostic), with **no
counter of its own**:

- *What A.4's region keeps already*: the session's setting (`#off`, `#on`, `#stress`); the code
  table's entries — a method in a mode each —, those with code and that code's bytes
  (`Region::census` with every entry counted live); the bytes published above the trampolines, the
  size now and the size it grows up to (`--jit-code-limit`); the flushes and growths; whether it is
  full, waiting for its payback. Read under the table's and the code's locks in their order, as the
  census at a decision reads them.
- *The exits by cause* (B.1, B.3): every exit counts in its worker's own `Stats`, merged into the
  process-wide totals once a quantum only while `MANYTALK_JIT_STATS` collects
  (`jit::collect_stats`). The reading shows them then, read in place (`jit::peek_totals`), and `nil`
  otherwise. Not built: an always-on merge would take a lock per quantum on every worker, and a
  shared count per exit would put an atomic on the exit path — the counters' plan's rule (never per
  exit) keeps both out. The compilations and refusals of the session are likewise in `Stats` alone,
  shown by the reading only as the table holds them now.

The templates and the compile driver are untouched: the off emission's digests are unchanged
(`the_off_emission_is_the_emitters_before_the_switch`). Test: `mt-interp`'s
`the_jit_reading_answers_the_regions_counts_and_the_exits_only_where_merged` (a doit grows the
region twice to its limit, the exits `nil` until collecting is on, the JIT off counting nothing),
`InspectorPrimitivesTest >> testTheJitReadingCountsTheCodeRegion` under every executor.

## Implementation notes (slice WS-R090: the checks from 0.9 on, D206 to D208, 2026-12-22)

D172 bound the §34.4 checks with the JIT off since 0.8.0 read G.5 at 7.20× with it on, against 8×:
a compiled body passed through the scheduler 13 times as often as an interpreted one. WS-J6 and
WS-J6b scaled the parallel quantum, and the readings of the three on the release machine with the
JIT on hold since, L0 (L1): WS-P15 at 3c1bf8b0 9.15× (10.11×) for G.5, 8.60× (8.63×) for Q.2 and
3.43× (3.49×) for D38's row; WS-K91's hold 10.60× (10.63×), 9.17× (9.19×) and 3.81× (3.81×);
WS-PF6's, the last before 0.9.0's image format, 10.66× (10.68×), 9.11× (9.04×) and 3.84× (3.88×)
(RESULTS.md). On 0.9.0's own code, 225bd8ab, WS-M3's third hold reads 9.38× (9.80×), 8.97× (8.86×)
and 3.69× (3.74×), and the first run of the release gate, the same evening, 9.57×, 9.01× and 3.86×.
By the administrator's decision D206 the checks bind, from 0.9 on, the arm that ships.

- *Two arms are read at once.* A release may keep an earlier baseline (D182), as 0.9.0 keeps 0.8.0's
  (D207; the next full one is measured with 0.10.0), so the arm is no longer one fact of the section. `tools/baseline_check.py` (contract item 7) reads the recorded section in
  the arm of the version its heading opens with — 0.8.0's stays the JIT off —, and the rerun in the
  arm of the tree's release, `Cargo.toml`'s workspace version; the criteria follow the same two
  versions. The report names each arm and where it was read, and the release gate's summary repeats
  the lines.
- *The arm is stated*, `MANYTALK_JIT=on`, though it is the default, so that the bench's header names
  it: a header that names the other arm, or leaves the setting to the default, is refused on the
  release machine.
- *What moves with it:* the three numbers of a 0.9 gate are not to be compared with the 0.8 gates',
  which read the JIT off.
- *D38's row* is checked at 2.5× in the 0.9 series too (D208), a second row of the tool's
  `D38_BY_SERIES`, the one place that decides it. The criterion D172 (2) took from a reading with the
  JIT off keeps more room under the JIT-on readings above; 5× is not met in either arm and stays an
  open target, bound to no release. A series without a row is at 5×.

## Amendment (the code table's array grows when it is full, 2026-12-28)

B.2's weak array (`World::jit_methods`) holds two slots for each entry of the code table and doubles
under the table's lock. A worker reads the array first and waits for the lock then. Where another one had
replaced the array meanwhile, it was told "no room" as if the array it had read were full, and doubled
the new one. That kept others waiting who had read the array before, so the growth went on by itself while
several workers brought new methods: 16 workers with 250 new blocks each went from 1,024 to 524,288 slots
while 87 entries were added, and four evaluations of 3,000 new blocks each on 8 workers to 4,194,304.

`jit_grow` is given the length of the array in which the caller found no room. Where the world's is longer
by now, the caller looks again. So a doubling happens at a full array alone. The bound is then the
entries' own, one for 256 bytes of the region: 2^19 slots, 4 MiB, for a region of 64 MiB. The array is
still not made shorter when a flush empties the table.

## Amendment (compiled code for a plain `run` and `serve`, 2026-12-31)

F's rule is unchanged: the JIT is on by default wherever the parallel executor runs. What changed is where that is: `run`
and `serve` take the parallel executor without an option (the administrator's decision D269; ADR-011's amendment of the
same date), so they run compiled code where the build makes any, and interpreted without a word where it makes none (D164
(5)). Notes above that call the reference executor every command's default describe the time before. `test`, `mcp` and
`verify --fixpoint` keep it, and stay interpreted; `--jit on` is a usage error for them and beside `--reference` (B.8).

A plain session now makes the code region (A.4): 1 GiB of address space, of which pages are committed as code is written
(macOS), or a section of 64 MiB at first in the system's commit charge (Windows). `--jit off` makes none.

**The notice is for those who asked.** C.1's notice that the JIT is off appeared under the default too where the system refused
the region, as some virtual machines do. With the default of D269 that was a line on every start of every program there. It is
printed only where the session asked for the JIT, by `--jit on` or `MANYTALK_JIT=on`, and says that the program runs interpreted.
`RuntimeDiagnostics jit` answers `#off` in any case, and the System view shows it. `scripts/check.sh` asks with `--jit on`; the
release gate's step `jit-default` reads the counts, which are 0 where the region was refused.

Test: `a_system_that_refuses_code_is_named_to_those_who_asked_for_it`, in a sandbox that forbids generated code.

## Amendment of A.4 (slice WS-LY2: all code dropped for a changed class layout, 2027-01-01)

Machine code has the slot numbers of the receiver's variables in its instructions. When a class gets other instance variables
(§28.3), the bytecodes are renumbered (ADR-005's amendment of the same date), and all machine code is dropped in the same world stop:
not that of the affected classes alone, since an inline cache may lead into it from anywhere.

It is the region's flush. Every frame's code field, every inline cache and every worker's own table go stale by the flush count, and
the table's weak array, which also holds the methods' old bytecodes, is emptied. Two things differ from a flush for room:

- **Whoever leads the stop may be inside a helper of compiled code**, for a primitive leads it. The helper's return finds the count
  moved and leaves compiled code, as it does when another worker flushed meanwhile (B.1). The activation goes on in the interpreter, at
  its `pc`, and comes back to compiled code when it is compiled anew.
- **What is compiled again is no miss** (`Region::drop_code`). The growth rule counts the recompilations after a flush for room as
  a sign of a working set that doesn't fit. Here the code was wrong, not too much.

An access by name has no template. It leaves to the interpreter as an instruction that the JIT doesn't compile (`EXIT_STEP_INSTR`), and the
code after it goes on compiled.

## Amendment of A.5 (slice WS-SP1: an element of a collection without a second send, 2027-01-01)

`Array >> at:` was a method whose body sends `basicAt:`, so an element took two sends, one of them with a frame, and the way out to
the primitive. The administrator's decision D276 takes up five steps for speed on one core; this is the first, and it changes no
machine code. `at:` of `Array`, `LiteralArray`, `ByteArray` and `ByteBuffer`, and `at:put:` of `Array` and `ByteBuffer`, declare a
primitive themselves, `elementAt` and `elementAtPut`. Their bodies stay.

**The primitive answers or fails, and does nothing else.** It makes the access of `basicAt:` in the process's mode. Where that access
is refused, has to wait or has no such slot, `basicAt`'s primitive signals or parks. This one fails, so the body sends `basicAt:`,
which meets the same refusal. No refusal has an effect, which is why an access may be made again at all (ADR-002). So every error has
the stack that it had, `basicAt:` over `at:`, a process waits at the same place, and what resumes or retries goes on there.

**A class may define `basicAt:` for itself,** and the body of an inherited `at:` has to send it. The primitive asks whether `basicAt:` and
`basicAt:put:` are `Object`'s for the receiver's class, and fails otherwise. Each worker remembers the answer, yes or no, for up to
sixteen classes and one code epoch, which every installation of a method moves.

| | Steps | Ways out of compiled code | Instructions, compiled | Instructions, interpreted |
|---|---|---|---|---|
| `Permute` | 0.72 | 1.00 | 0.94 | 0.72 |
| `Queens` | 0.77 | 1.00 | 0.93 | 0.75 |
| `Sieve` | 0.77 | 1.00 | 0.94 | 0.74 |
| `Richards` | 0.98 | 1.00 | 0.95 | 1.00 |
| `NBody` | 0.97 | 1.00 | 1.00 | 0.98 |
| `Json` | 0.95 | 1.00 | 1.00 | 0.95 |
| `Storage` | 0.92 | 1.00 | 0.98 | 0.92 |
| `DeltaBlue` | 0.92 | 1.00 | 0.96 | 0.92 |
| `CD` | 0.99 | 1.00 | 1.00 | 0.99 |
| `Havlak` | 0.89 | 1.00 | 0.98 | 0.89 |
| `Bounce` | 0.94 | 1.00 | 0.98 | 0.93 |
| `List` | 1.00 | 1.00 | 1.00 | 1.00 |
| `Mandelbrot` | 0.99 | 1.00 | 1.00 | 0.99 |
| `Towers` | 0.85 | 1.00 | 0.98 | 0.86 |

Counts, no times: one iteration of each of the fourteen programs of `examples/are-we-fast-yet`, now by before, one worker. An access costs
four steps less. The ways out stay, one for each element: the next step is about those.

Tests: `ElementAccessTest`. While this was built, 60,000 random accesses were compared with the version before, in six settings, with the
errors' stacks.

## Amendment of B.6 (slice WS-SP1: an inline cache of four classes, 2027-01-01)

An inline cache held the last class alone. Where receivers of two classes come to a send in turn, every send missed, went to the
runtime and filled the cache for the next one to miss. `Richards` and `List` do little else. The third of D276's steps lets a send
remember four classes.

**A site's own entry stays what it was,** 32 bytes, tried first and by the same instructions. When a second class comes, the site gets a
block of three more entries, 96 bytes, whose number its own entry holds (`IcEntry::more`; 0 is none). Compiled code compares the
receiver's key with these out of line, after the jump of the hit, and goes back into the hit's code with the entry it found. So every
entry is checked as the one was: the epoch, the attempt's epoch, the cleared method, the room. A send to `super` has one key for every
receiver and never looks further.

Four entries for each site from the start would have been simpler and would take 128 MiB for each worker where code fills 1 GiB, for
sends that nearly all see one class. For the number of the block, an entry gave up the count of arguments, which nobody read, and half
of the room that the callee needs. A callee that needs more than 65,535 slots is entered through the runtime each time.

**Which entry a fill takes** (`InlineCaches::slot`): the one with the key, or else one that holds nothing under the present epoch, or else
any of the four, by a number without a period. The oldest would be wrong: five classes in turn would each find their entry just
given away. No key is ever in two entries of a site. A change of the code makes all entries stale at once, as before, and they are
filled again without new blocks. A flush empties both tables.

What a cache may hold hasn't changed: a compiled method without a primitive, found by the interpreter's own send for a receiver that
`send_prelude` calls cacheable; no stand-in, no `=`, nothing of `doesNotUnderstand:`. Every worker still has caches of its own.

| Receivers of so many classes in turn | 1 | 2 | 4 | 5 | 20 |
|---|---|---|---|---|---|
| Sends that go to the runtime, before | 0 | 1 | 1 | 1 | 1 |
| now | 0 | 0 | 0 | 0.40 | 1 |
| Instructions for a round of the loop, before | 2,036 | 3,652 | 3,658 | 3,653 | 3,653 |
| now | 2,043 | 2,048 | 2,052 | 2,725 | 3,747 |

The round has a send of `at:` beside the one that is counted, some 1,700 instructions.

Of the fourteen programs of `examples/are-we-fast-yet`, two change, in instructions retired for an iteration, one worker: `Richards` to
0.61 and `List` to 0.68. Their ways out of compiled code go to 0.43 and 0.01. The others lie between 0.96 (`DeltaBlue`) and 1.02
(`Sieve`). All take as many steps as before.

*Memory*: 30,000 classes whose 150,000 methods all ran had 330,000 sends in compiled code. The caches of a worker take 10.6 MB for them
where each sees one class, which is what they took before, 11.2 MB where 2 % of the sends see more, and 16.6 MB where 18 % do. The code is
4 to 5 % longer, 48 bytes for a send on average, once for all workers.

Tests: `a_site_keeps_four_classes_and_never_one_of_them_twice`, `a_fifth_class_does_not_empty_the_cache` and, in compiled code,
`a_send_enters_the_method_of_every_class_it_sees` (`mt-jit`); `SendCacheTest`. While this was built, 60,000 random steps were compared
with the version before, in ten settings: classes made, changed in their layout and let go, methods saved, removed and overridden,
`perform:`, `super`, `doesNotUnderstand:`, transactions, and two processes at one place. None differed. Five defects put in one at a time
were all seen.

## Amendment of A.5 (slice WS-SP5: two Floats without a send, 2027-01-01)

Since ADR-001's amendment on SmallFloats most Floats lie in the reference itself. `+`, `-`, `*`, `/`, `<`, `>`, `<=`, `>=`, `=` and `~=` on two of
them, or on one and a SmallInteger, are now answered where the special selector is executed, in the interpreter and in compiled code,
as they always were on two SmallIntegers. `//` and `\\` stay sends.

**What is left to the send.** A result that no immediate holds: one too large or too small, an infinity or NaN, and so every division by
zero. And a comparison with a SmallInteger outside -2⁵³ to 2⁵³ - 1, since from there on not every integer is a Float, while §1.8.4
compares the exact numbers. An arithmetic operation takes any SmallInteger and rounds it once, as `asFloat` does. An immediate is never NaN,
so the processor's comparison is §1.8.4's order, with -0.0 = 0.0.

**No method is asked,** neither `Float >> +` nor `Integer >> +`. It is the same rule as for two SmallIntegers, and only an experiment in a
running image can see it, since no project changes a class of the kernel. No other class has the tag: a Float of a subclass can't exist
(§1.8), and a stand-in, a deferred reference or any other object sends as before, on either side. `perform:` sends. `sendersOf:` reads the
bytecodes' selectors and sees no difference.

**In compiled code** the SmallIntegers' path stays at each place, unchanged and first. What it leaves calls one of ten routines that lie
beside the trampolines (`float_routine`, in `compile.rs` and `compile_x64.rs`), which answers in a register, or 0 for the send. A
place grows by 20 bytes on arm64 and 31 on x86-64, and the routines take 1.7 and 2.3 KiB, once.
They touch no stack and allocate nothing, so no collection, poll or unwinding can begin in them. On Windows they lie within the entry's
function, whose depth is theirs.

*Rejected:* the routine's code at each place, which would spare a call and take some 200 bytes for each `+` of a program, most of which never
see a Float.

Instructions retired for an iteration of a program of `examples/are-we-fast-yet`, one worker, against the version before both parts:

| | compiled | interpreted | exits of compiled code |
|---|---|---|---|
| `Mandelbrot` | 0.05 | 0.40 | 0.003 |
| `NBody` | 0.21 | 0.63 | 0.12 |
| `CD` | 0.30 | 0.73 | 0.16 |

The other eleven hardly use a Float. Compiled, they lie between 0.994 and 1.006, ten iterations taken together. `Mandelbrot`
takes 0.96 of the steps and `CD` 0.99, for an integer beside a Float went through two methods. The other twelve take as many as before.

Tests: both architectures' templates run against a model of the interpreter's path on every pair of 664 operands, those at the borders among
them (`the_special_selector_templates_compute_as_the_interpreter`); `FloatFormsTest`, which sends each operation from a place and by `perform:`
and compares.

While this was built, 2.6 million random pairs were sent each of the operations from a place and by `perform:`, with a third of the Floats chosen so that a
result falls next to 2⁻¹²⁷ or 2¹²⁹ and an eighth of the integers next to the Float, and 5,000 steps of random programs were compared with the
version before, both in thirteen settings: interpreted, compiled, with an exit at each place, in little room for code, under low latency,
Level 0, compaction and frequent collections. Nothing differed. Seven defects put in one at a time made a test fall.
