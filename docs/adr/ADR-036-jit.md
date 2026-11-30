# ADR-036: The JIT compiler: a baseline tier on the interpreter's frames, a spike, slices J1 to J5

Status: Proposed (2026-12-01; the engine plan's step J0, the administrator's decision D163).
Written by slice WS-J0B beside WS-J0A, which measures where the interpreter's time goes; documents
only, no code changed. Its questions (the section "Questions for the administrator") are open, and
defaults apply until the administrator decides. The spike of E is slice WS-J0C's, after this record
and WS-J0A; J0's go/no-go follows the spike.
Date: 2026-12-01
Spec: §3.3, §4.10, §5.2, §6, §8.2, §8.3, §16 to §20, §21 to §26, §28.3, §28.5, §29, §32, §34.4.
ADR-001, -002, -003, -004, -006, -007, -011, -015, -019, -021, -022, -023, -024, -026, -028, -029,
-032, -033, -034; the administrator's decisions D37, D52, D75, D79, D82, D99 to D101, D130, D135,
D136, D153, D163; [the engine plan](../engine-plan.md).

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
- ADR-007: the runtime crates are std only, `unsafe` lives in `mt-core`, `mt-heap` and
  `mt-platform` alone, and a dependency is the administrator's decision. The integrator's note of
  2026-12-01: the spike's plan needs no dependency.

**What the record says** (each figure with its source).

- *The step.* About 23 ns a plain step on the release machine (the engine plan's section 6; ADR-022's
  notes: `testGroupsPartitionEveryClass`, about 35 M steps in 0.82 s under the reference executor),
  against 0.6 ns a bytecode of the barrier spike's flat loop, which has no sends, returns or
  allocation (`spikes/authority-barrier`; ADR-002, Evidence), a factor of about 38.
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
- *The collector's share grows as the mutator speeds up* (the engine plan's section 5): about 12 % of
  the time in pauses on allocating callbacks at 8 workers becomes about 21 % if the mutator runs
  twice as fast and about 30 % at three times (derived; the pause stays, the mutator's time halves
  or thirds).

**The interpreter a compiler meets** (`crates/mt-interp` on main 9f42adc8).

- *Modes.* `exec::step::<M>` is instantiated once per mode — `Plain`, `InAttempt`, `Level0`,
  `Speculative` and `Level0Chain` (`transactions.rs`'s `Mode`; ADR-019 C.1, ADR-022 C.4, ADR-028
  B.5) — and `Interpreter::run_for` picks the mode once per quantum: a speculative shell runs
  `Speculative`, a process with `Process.txn` `InAttempt`, every other process of a `--level0`
  session `Level0` or the chain, the rest `Plain`; `Step::ModeSwitch` re-dispatches.
- *A step* counts `Process.steps`, reads the frame's bytecodes through the heap (`rt_bytes`), decodes
  one instruction, copies the frame record and matches on the instruction; an arm answers `Exec`,
  among them `Retry` (a barrier miss refilled the authority caches and the instruction runs again,
  ADR-002), `Attention` and the parks.
- *Frames* are Rust records in `Process.frames` (`mt-process`'s `Frame`: kind, marker, code,
  bytecodes, pc, base, temporaries, receiver, closure, outer, home, context, generation, epoch), the
  temporaries and operands in `Process.stack`. `pushThisContext` and every `createBlock` materialise
  the frame as a heap `Context`, its temporaries moving into it; on real code `Context` is 43 to 60 %
  of the words allocated and `BlockClosure` 17 to 23 % (ADR-033's context, WS-P8.0d's census).
- *Polls* at every `send`, `superSend`, `sendSpecial` and `jumpBackward`: the worker's attention word
  (one relaxed load; ADR-011 A.2, ADR-015 §1) and the cancellation request unless delivery is masked
  (`CancelState::accept`, §8.2, §8.3). The quantum is a step budget, the reference executor's
  preemption model ("with the same seed the same preemption points", ADR-011 A.2), and the heap
  rule's clock adds each quantum's steps (ADR-032 E.7).
- *Sends.* The special selectors' SmallInteger fast paths run inline; every other send goes through
  `send_at::<M>`: the per-worker method cache (1 024 sets of two ways keyed by the class index and
  the selector's identity hash, each entry stamped with the code-modification epoch, emptied at
  every collection; ADR-026 B.5 as amended, D153), a primitive through the registry (one that
  re-enters Smalltalk pushes a native frame and returns to the loop), else `activate_method` pushes a
  frame. `to:do:` is not inlined (ADR-004), so a counted loop activates a block every iteration.
- *The rule a compiler keeps*: "No native frame lives across a logical suspension point" (the
  development guide's conventions). A process parks, migrates between workers (ADR-015 H1), is
  preempted at its quantum's end and unwinds, and only the frames in `Process` go with it.

**WS-J0A's division.** *[Placeholder until WS-J0A hands back: its section "Where the interpreter's
time goes (J0; WS-J0A)" in RESULTS.md, cited here with the shares per workload, the headroom table
and the modes' shares.]* Its plan, fixed before its timed runs: ten categories — barrier,
allocation, collection, method cache, primitives, return, send, polls, dispatch with operand work,
other — read by sampling the program counter over the `interp` rows, the reference suite's ten
heaviest tests and two application-like programs (the in-image compiler, `Json`), with counts from a
measuring build, and a bound per workload on what a compiler can remove, against floors fixed
beforehand: 0.6 ns a bytecode, 0.3 ns a check, a direct call with an inline cache's compare, a poll's
load, an inline bump allocation. E.7 uses that bound.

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
  bytecode; how much of that is the interpreter's overhead, and so removable, is WS-J0A's question,
  and the spike's.

**What this record is.** The design space with its costs and one design (A), each invariant of the
engine plan's section 3 with its mechanism (B), executable memory with unsigned archives (C), the
modes (D), the spike with its thresholds fixed before its numbers (E), the slices J1 to J5 (F) and
the administrator's questions. Nothing ships from it; the spike runs on a branch that never merges.

## Decision

### A. The design space, and the design (item 2)

**A.1 The tier.**

| | What | What it removes | Cost | Risk |
|---|---|---|---|---|
| T0 | No compiler: a cheaper interpreter step (instructions decoded once per method, the frame record not copied, threaded dispatch) | part of the dispatch share | S to M; no `unsafe`, no executable memory, both platforms at once | the flag-off rows move; sends keep their shape |
| T1 | **A baseline compiler on the interpreter's frames**: each method's bytecodes to machine code by templates; the frame records and the value stack kept exactly as the interpreter keeps them; inline caches at send sites; sends and returns between compiled methods linked by jumps; every exit an interpreter frame at a bytecode `pc` | dispatch and decoding, the frame record's copy, operands in registers within an instruction, the send's lookup on a hit; the frame push stays | L for arm64 (J1), M to L for x86-64 (J2) | small where the step's overhead is not dispatch |
| T2 | A baseline with native frames: temporaries in registers and on a native stack per process, stack maps at every safepoint, frames rebuilt as interpreter frames (deoptimisation) at every exit and on reflection | T1's and most of the send's frame work | XL: stack maps for both root visits, a native stack per process (a process migrates), deoptimisation at every exit, M10's debugger through it | every invariant of B becomes a mechanism to prove |
| T3 | An optimising tier: inlining by type feedback, checks removed under §4.10's verified analysis, register allocation; deoptimising to T1's frames | the most | XL, after T1's readings | a second compiler |

*The design: T1 first.* It is the one tier for which B's invariants hold by construction rather
than through deoptimisation: compiled code never owns a frame the interpreter cannot read, so
`thisContext`, non-local return, exceptions, recovery, the debugger, both root visits and the polls
stay the interpreter's own. T2 and T3 deoptimise to T1's frames, so T1 is their first step too, and
WS-J0A's send category says how much a later tier could add. T0 is the yardstick that E.6's
marginal band names.

**A.2 The code generator** (question 1).

| | What | Dependency and `unsafe` | Architectures | Cost and fit |
|---|---|---|---|---|
| G1 | Hand-written templates per instruction and per architecture, through an encoder in the repository (some 60 to 80 instruction forms each for T1) | none; one crate holds the generated code's `unsafe` (C.4) | two template sets and two encoders, each tested against golden encodings | L for arm64, M to L for x86-64; the registers, the exits and the store site's helper this project's own |
| G2 | Copy-and-patch: stencils compiled ahead of time and patched at run time (CPython 3.13's form) | a compiler toolchain at build time (CPython's: LLVM), or stencils a tool generates and the repository keeps; an object-file reader | the stencils' compiler covers both | M to L; the register discipline across stencils is the stencil compiler's calling convention, not this project's |
| G3 | Cranelift (`cranelift-jit` 0.138.0, Apache-2.0 WITH LLVM-exception) | a normal dependency of a runtime crate, against ADR-007's rule: thirteen normal dependencies of its own (among them `libc`, `memmap2`, `region` and `windows-sys`) before `cranelift-codegen`'s | both, with stack maps | an IR and a register allocator per method, slower to compile than templates; a fit for T3 rather than T1; the binary and the third-party notice grow (D154, D161) |
| G4 | dynasm-rs (the `dynasm` macros, `dynasmrt` 5.1.0, MPL-2.0) | a dependency: a procedural macro at build time and a small runtime, MPL-2.0's file-level terms in the notice | both, written as assembly | G1 with the encoding done by the library |

*Recommendation: G1.* T1's templates are small; the exits, the helpers' calling convention and the
store site's helper are the design's centre and stay in the project's hands; the runtime stays std
only. The encoders are tested against golden encodings (the bytes of each instruction form, checked
once against a disassembler by hand and kept in the tests). G3 is the candidate for T3, a dependency
decision then.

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
  never change after their publication, an edited method gets new code (it is a new method), and
  dead code is freed in a stop.

**A.4 When a method is compiled, and the code's space** (J1's choice; the spike's compile time its
input). Activations are counted in a per-worker side table keyed by the method's identity hash (H1,
stable across moves: ADR-001), never in the method, whose words nobody writes after it exists
(ADR-033 G.4; ADR-015 §5 item 1). The code lives in one region reserved when the JIT is on (C.1),
under a budget; code whose method died is freed in a stop (B.2). The spike compiles every method of
its subset at its first activation.

**A.5 What T1 compiles, instruction by instruction** (`mt-bytecode`'s `Instruction`; J1's set).

| Instruction | Compiled form | Exits to the interpreter on |
|---|---|---|
| `pushTemporary`, `storeTemporary`, `popStoreTemporary`, `popBindTemporary` | the value stack's slot, or the materialised `Context`'s through B.5's helper | — |
| `pushOuterTemporary`, `storeOuterTemporary`, `popStoreOuterTemporary` | the outer context's slot, through B.4's check and B.5's helper | a miss, a refusal |
| `pushReceiverVariable`, `storeReceiverVariable`, `popStoreReceiverVariable` | B.4's inline check, then the load or B.5's store | a miss; tag 0 or 1; region 0; a class-side slot |
| `pushLiteral`, `pushSelf`, `pushNil`, `pushTrue`, `pushFalse` | read through the frame's method and the worker's constants (B.2) | — |
| `pushGlobal` | a sealed binding's value read plainly (ADR-015 §1) | a `var` binding (the versioned protocol) |
| `storeGlobal`, `popStoreGlobal`, `pushThisContext`, `returnNonLocal` | — | always: boundary validation, `materialise`, the unwinder |
| `send`, `superSend` | the poll (B.3); the inline cache (B.6): a compiled body's frame pushed and jumped to, a primitive through the registry's helper | a miss, an uncompiled callee, `doesNotUnderstand:`, a park |
| `sendSpecial` | the poll; SmallInteger arithmetic and comparisons with overflow tests, `==` and `~~` | an operand that is no SmallInteger, an overflow |
| `jump`, `jumpIfTrue`, `jumpIfFalse` | branches | a non-Boolean (`mustBeBoolean`) |
| `jumpBackward` | the poll and the quantum's count (B.3) | attention, cancellation, the budget spent |
| `returnMethod`, `returnBlock` | the frame popped, the value pushed, a jump to the caller's continuation | a caller without compiled code, a marker frame |
| `createBlock` | the interpreter's `create_block` as a helper (materialisation, allocation: a GC point) | — |
| `pop`, `dup` | the value stack | — |

### B. The invariants of the engine plan's section 3, each with its mechanism (item 3)

**B.1 Frames that map back to interpreter frames at every safepoint.**

- *The mechanism.* Compiled code keeps no state of its own across an exit. It reads and writes the
  frame records in `Process.frames` and the operands in `Process.stack` where and as the interpreter
  does; registers hold copies within an instruction, or across instructions only between two exits.
  At every exit — a poll that asks, a send to a method without compiled code, a helper that may
  allocate, park, unwind, collect or signal, an instruction left to the interpreter — the top
  frame's `pc` names the instruction to execute next (or again), the value stack holds the
  interpreter's operands and `Process.steps` is exact. A safepoint in compiled code therefore *is* an
  interpreter frame, and the interpreter can take a process over at any exit. Sends between
  compiled methods push the callee's frame record and jump; returns pop it and jump to the caller's
  continuation; the native stack holds one compiled activation at most, called from the loop, and
  no native frame outlives an exit (the development guide's rule).
- *`thisContext`*: `pushThisContext` exits and the interpreter materialises. A frame materialised
  from elsewhere (a callee's `thisContext sender`) has its temporaries moved into its `Context` while
  it waits at a send, so compiled code reads the frame's `context` field again after every exit it
  resumes from and reaches its temporaries through the context when it is set, as `write_temp` does.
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
- *The frame record's fields for compiled code* (J1; ADR-003's amendment): the compiled code a frame
  runs (an index into the code table, 0 for none) and the native continuation of a send, written
  with the `pc` it belongs to. A continuation is a function of the code and the `pc`, so the
  compiled return jumps to it only while the frame's code and `pc` still match, and the interpreter
  never clears it. `Frame` becomes `#[repr(C)]` so that compiled code addresses its fields by offset.
  Not taken: the continuation looked up in the code table's map of `pc`s at every return.
- *Native code and Rust's unwinding*: compiled code registers no unwind information; the helpers it
  calls are `extern "C"` and never unwind into it (a panic there aborts, ADR-032 A.3's policy); a
  sampling profiler sees compiled code as anonymous addresses, so J1's measuring build writes a map
  of its symbols.
- *Test* (J1): the exit stress, `MANYTALK_JIT_STRESS=exit`, which leaves compiled code at every
  safepoint it passes and enters it again, the suite's outcomes equal to the reference executor's;
  and B.8's differential.

**B.2 Roots.**

- *Machine code embeds no heap reference* (J1). Literals, selectors and bindings are read through the
  frame's method; `nil`, `true`, `false` and the special selectors from a constants block of the
  worker's; an inline cache holds a class index (the class table's, stable) and a code-table index,
  never an oop. So no collection — a copy, a compaction, a re-form — patches code, and ADR-033 B.9's
  "References embedded in compiled code and its inline caches are roots of every minor collection"
  holds vacuously for code and caches.
- *The JIT's tables are roots.* The code table (each compiled method's `CompiledMethod` or
  `CompiledBlock` and its bytecodes object) and the constants block are one implementor of `Roots`,
  which gives the same locations in the same order in both of a compaction's visits, its mark
  visit writing nothing back and its rewrite visit mapping each oop once, the two records compared
  (ADR-034 A.5); a copy visits them once. The code table holds its methods weakly, as the symbol
  table holds Symbols (ADR-023 D.3): an entry whose method died is cleared by the weak pass and its
  code freed in a later stop; no frame can run a dead method, since a frame holds its method.
- *No oop in a register across a GC point.* Every allocation, every helper that may send, park or
  collect, and every exit is a GC point; compiled code keeps what it needs after one in the frame
  record or the value stack, which the process's trace already visits, and reloads it. No stack map
  exists, because no native frame holds an oop at a GC point.
- *Test* (J1): the image suite with the JIT on under `MANYTALK_GC_STRESS=10000`, under
  `--gc-compact always` (the two visits' records compared in every build) and with the heap
  verifier after every collection (`heap-verify`).

**B.3 Polls, the masking rule, the quantum.**

- *Where*: at every `send`, `superSend`, `sendSpecial` and `jumpBackward`, the interpreter's places
  (ADR-011 A.2; ADR-006 hook 3), before the instruction's effect. Compiled code loads the worker's
  attention word (one relaxed load, its address in the worker's context) and reads the process's
  cancellation state as `CancelState::accept` does — the mask depth first, so that a masked process
  takes no delivery (§8.2, §8.3), then the request word —; either asking exits to the interpreter at
  that `pc`, whose step yields at the handshake or delivers as it does today. One delivery path, the
  interpreter's.
- *The quantum*: compiled code charges each straight-line run's instructions at its end and at every
  exit inside it, so `Process.steps` and the quantum's budget are exact at every exit, and tests the
  budget at the polls. In the parallel executor a quantum so ends at the first poll after its budget,
  a few instructions past where the interpreter would end it, never past a poll; no rule observes
  that: the deterministic quanta are the reference executor's, which stays the interpreter (B.8),
  and the heap rule's clock (ADR-032 E.7) receives the same counts.
- *Test* (J1): WS-J0A's poll counts equal with the JIT on and off on the `interp` rows; a compiled
  loop without sends (`[ true ] whileTrue`) cancelled while unmasked and not while masked; a
  collection another worker requests reached by a compiled loop.

**B.4 The access barrier** (ADR-002; §4.10).

- *Compiled.* Every instance-variable and outer-context access runs ADR-002's dispatch with its fast
  path inline — the holder's tag from H1; tag 1, tag 0 and region 0 out of line; a private region's
  probe of the process's per-operation tag set (`cache_rd` or `cache_wr`: two loads and a compare) —
  and its misses out of line: the slow path refills the sets and the instruction runs again, by the
  interpreter at the same `pc` (ADR-002's refill-then-re-execute, whose reason, the registers spilled
  around an inline slow path, holds for compiled code too). Compiled code reads the process's own
  caches, never a copy, so a handshake's flush (§4.15.6; ADR-015 H3) reaches it at the safepoint at
  which it reaches the interpreter.
- *Removed only under verified construction* (§4.10: "Static ownership analysis, effect analysis,
  and verified construction may remove checks."). J1 compiles every check. A later slice may remove a
  repeated check of one holder for one operation between two polls of one compiled method. The
  construction: a tag changes only inside a handshake round (ADR-015 §5 item 2), and a process's
  caches are flushed only at its safepoints (ADR-002), so between two polls neither changes. The
  slice writes that argument here with its test — the barrier's counts with the JIT on equal to the
  interpreter's less the removed, and a seeded defect that removes a check across a poll, caught —
  before it ships. Nothing else is removed. The prize is ADR-002's 0.3 ns a check in a tight loop.

**B.5 Every reference store through the store site's helper** (ADR-033 B; D101).

- One code-generation helper, `emit_ref_store` (ADR-030A T's name; ADR-033 B.9), emits every compiled
  store of a reference into a heap slot — an instance variable, an outer temporary, a materialised
  frame's temporary, any compiled bulk store in its per-slot form or B.5's range form —: the plain
  64-bit store, then the site's body, empty while the shipped site is the no-op (B.8), so that today
  the compiled store is the store alone. Should zoning be decided, the helper emits B.3's predicate
  inline and B.7's out-of-line call — the holder, the slot index and the new value, the old value
  while the pre-write half is on; the worker's context in a register set at entry; every register
  preserved but a documented scratch set; no stack map, since the call reaches no safepoint — and
  nothing else changes.
- The elisions B.9 allows and no other: a store into a holder the same compiled run allocated with no
  GC point between, while every allocation is young; a store of an immediate known as such.
- The tag-0 and tag-1 refusals that ADR-033 G.4 rests on stay: a compiled store reaches a slot only
  through B.4's dispatch, which refuses both, so the frozen region's argument for no barrier holds
  with compiled code.
- *Test* (J1): the bypass test (`barrier-verify`; B.8: a slot whose word changed without a record
  fails) and the region verifier's write guard (`frozen-verify`; G.8) run with the JIT on, as B.9
  asks.

**B.6 The epoch, invalidation, and code as shared data** (ADR-006 hook 8; ADR-015 H7, §5 item 3;
§28.3: "Code and layout modification establish synchronization boundaries and invalidate affected
assumptions.").

- *What can go stale is a lookup, never machine code.* A method's bytecodes never change once it
  exists (ADR-033 G.4), so its compiled code is never wrong; an edit installs a new method. An inline
  cache's entry is stamped with the epoch it was filled under and compared at every hit (a load and a
  compare, as the method cache's entries are), a stale entry refilled. Sealed bindings and class-side
  slots are read when they run, as the interpreter reads them, never folded into code (J1).
- *Ordering*: H7's handshake round orders the epoch's advance before any other worker runs the new
  code; a worker's inline caches are its own and need no round.
- *Publication* (A.3's P2): the compiling worker writes the code into a fresh part of the region —
  writable for its own thread alone on macOS, not yet executable on Windows (C) —, makes its
  instructions coherent (`sys_icache_invalidate`, `FlushInstructionCache`) and publishes the
  code-table entry by a release store. Another worker reads the entry by an acquire load and, before
  its first jump into code of a generation it has not run, synchronises its instruction stream: on
  arm64 an `isb`, as the architecture asks of a processor executing instructions another wrote; on
  x86-64 the serialising instruction of Intel's rule for cross-modifying code, J2's to confirm. Once
  per generation, at a quantum's start. A new row of ADR-015's hand-over table records it, "H9
  compiled code" (J1's amendment).
- *The method cache* is unchanged with the flag off; compiled code uses it only on an inline cache's
  miss. Inline caches hold no oop, so a collection need not empty them. Not emptying the
  interpreter's method cache for entries in the frozen region (ADR-033 H.7: "J0's to weigh") is not
  taken in J1: it changes the flag-off path, and a re-form moves the region's objects. A bounded
  look after J1's readings, if the misses after each collection show.
- *Inside an attempt* the epoch compared at sends, backward jumps and class-side reads (ADR-019 B.10)
  is the `InAttempt` mode's and comes with it (J3); a speculative attempt's drop on a moved epoch
  with J4.
- *Test* (J1): a method replaced while a compiled loop sends to it, the new method running from the
  next send; compiled frames of the old method finishing in its code; an epoch advanced on one
  worker taking effect at another's compiled send.

**B.7 The frozen region's stable addresses, and objects moving only in a stop** (ADR-033 G, H.7;
ADR-034 A.5).

- Objects move only inside a stop — a copy, a compaction, a re-form — and a stop is entered at
  safepoints, which in compiled code are exits (B.1). No address held in a register survives a move,
  and B.2's rule is the whole mechanism.
- *The heap's access path.* An oop is `base + 8 × index` over four spaces — the two semispaces, the
  region, an empty fourth: `locate`'s mask (G.2) —, each space's words lent by a mapping at an
  address the system chose. Compiled code computes the space and the word's address as `locate`
  does, the space table read from the heap, and keeps `locate`'s two checks (an oop in the span, its
  index under the space's top) as exits to a fatal error. Windows' reservation arm reaches its words
  through views; how compiled code reaches them there is J2's.
- *The region's stable addresses are a later lever*, not J1's: an address embedded in code (a
  Symbol, a method, `nil`) saves a load per literal and costs discarding or patching code at every
  re-form (G.7; H.9's fold-in moves new code into the region). J1 keeps code free of references; the
  spike's literal loads price the lever.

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
- *The flag-off rows*: compiled code is entered from `run_for`'s dispatch, one test of a session
  flag per quantum beside `World::level0`, so the step loop's code is unchanged with the flag off.
  The frame record grows by B.1's fields, which every frame push initialises; J1 reads the guard rows
  at two layouts, since code layout alone can move them (ADR-030 R).
- *The platforms*: arm64 macOS first, the release machine binding the checks (D39); x86-64 Windows
  second (J2); Windows on arm64 keeps compiling (ADR-024 A.5), with the JIT compiled out or with the
  arm64 templates over Windows' memory calls, J2's choice; nothing ships for Linux.
- *Dependencies and `unsafe`* (ADR-007): no dependency (A.2's G1). One crate opts into `unsafe`,
  `mt-jit`: the entry into generated code, the writes of the code buffer, the raw access that
  compiled code's layouts need (the value stack's and the frame stack's raw parts); the platform's
  memory calls in `mt-platform` behind safe wrappers (C.4); every block with its `// SAFETY:`
  comment. ADR-007 is amended by J1 on the administrator's decision (question 1).

**B.10 The invariants at a glance.**

| Invariant (the engine plan's section 3) | Mechanism | Test | Slice |
|---|---|---|---|
| Frames that map back | compiled code runs on the interpreter's frames; every exit an interpreter frame at a `pc` | exit stress; the differential | J1 |
| Roots | no reference in code; the JIT's tables a `Roots` implementor; no oop in a register across a GC point | GC stress, `--gc-compact always`, `heap-verify` | J1 |
| Polls and masking | the interpreter's poll points and `accept`'s order; the steps exact at exits | counts equal; cancellation masked and unmasked | J1 |
| The access barrier | ADR-002's fast path inline, misses re-executed; no removal but by construction | barrier counts; a seeded removal | J1 |
| The store site | `emit_ref_store`, empty today | `barrier-verify`, `frozen-verify` with the JIT on | J1 |
| The epoch and invalidation | write-once code; inline caches stamped with the epoch; H9's publication | a method replaced under a compiled loop | J1 |
| Stable addresses, moves in a stop | moves only at exits; `locate`'s computation and checks | as for roots | J1 |
| The reference executor and oracle | `--reference` never compiles | the differential in `check.sh` | J1 |
| Executable memory | W^X, one region, write-once pages (C) | C.5's checks | J0C, J1, J2 |
| Dependencies and `unsafe` | G1; `mt-jit`; `mt-platform`'s wrappers | the lints | J1 |

