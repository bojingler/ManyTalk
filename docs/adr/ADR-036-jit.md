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
- *A step* counts `Process.steps`, reads the frame's bytecodes through the heap (`rt_bytes`),
  decodes one instruction, copies the frame record and matches on the instruction; an arm answers
  `Exec`, among them `Retry` (a barrier miss refilled the authority caches and the instruction runs
  again, ADR-002), `Attention` and the parks.
- *Frames* are Rust records in `Process.frames` (`mt-process`'s `Frame`: kind, marker, code,
  bytecodes, pc, base, temporaries, receiver, closure, outer, home, context, generation, epoch), the
  temporaries and operands in `Process.stack`. `pushThisContext` and every `createBlock` materialise
  the frame as a heap `Context`, its temporaries moving into it; on real code `Context` is 43 to
  60 % of the words allocated and `BlockClosure` 17 to 23 % (ADR-033's context, WS-P8.0d's census).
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

**WS-J0A's division.** *[Placeholder until WS-J0A hands back: its section "Where the interpreter's
time goes (J0; WS-J0A)" in RESULTS.md, cited here with the shares per workload, the headroom table
and the modes' shares.]* Its plan, fixed before its timed runs: ten categories — barrier,
allocation, collection, method cache, primitives, return, send, polls, dispatch with operand work,
other — read by sampling the program counter over the `interp` rows, the reference suite's ten
heaviest tests and two application-like programs (the in-image compiler, `Json`), with counts from a
measuring build, and a bound per workload on what a compiler can remove, against floors fixed
beforehand: 0.6 ns a bytecode, 0.3 ns a check, a direct call with an inline cache's compare, a
poll's load, an inline bump allocation. E.7 uses that bound.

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
| T1 | **A baseline compiler on the interpreter's frames**: each method's bytecodes to machine code by templates; the frame records and the value stack kept exactly as the interpreter keeps them; inline caches at send sites; sends and returns between compiled methods linked by jumps; every exit an interpreter frame at a bytecode `pc` | dispatch and decoding, the frame record's copy, operands in registers within an instruction, the send's lookup on a hit; the frame push stays | L for arm64 (J1), M to L for x86-64 (J2) | a small gain where the step's time is not dispatch |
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
| `pushTemporary`, `storeTemporary`, `popStoreTemporary`, `popBindTemporary` | the value stack's slot, or the materialised `Context`'s, a store through B.5's helper | — |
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
  interpreter's operands and `Process.steps` is exact. A safepoint in compiled code therefore *is*
  an interpreter frame, and the interpreter can take a process over at any exit. Sends between
  compiled methods push the callee's frame record and jump; returns pop it and jump to the caller's
  continuation; the native stack holds one compiled activation at most, called from the loop, and
  no native frame outlives an exit (the development guide's rule).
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
- *The frame record's fields for compiled code* (J1; ADR-003's amendment): the compiled code a frame
  runs (an index into the code table, 0 for none) and the native continuation of a send, written
  with the `pc` it belongs to. A continuation is a function of the code and the `pc`, so the
  compiled return jumps to it only while the frame's code and `pc` still match, and the interpreter
  never clears it. `Frame` becomes `#[repr(C)]` so that compiled code addresses its fields by
  offset. Not taken: the continuation looked up in the code table's map of `pc`s at every return.
- *Native code and Rust's unwinding*: compiled code registers no unwind information; the helpers it
  calls are `extern "C"` and never unwind into it (a panic there aborts, ADR-032 A.3's policy); a
  sampling profiler sees compiled code as anonymous addresses, so J1's measuring build writes a map
  of its symbols.
- *Test* (J1): the exit stress, `MANYTALK_JIT_STRESS=exit`, which leaves compiled code at every
  safepoint it passes and enters it again, the suite's outcomes equal to the reference executor's;
  and B.8's differential.

**B.2 Roots.**

- *Machine code embeds no heap reference* (J1). Literals, selectors and bindings are read through
  the frame's method; `nil`, `true`, `false` and the special selectors from a constants block of the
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
  budget at the polls. In the parallel executor a quantum so ends at the first poll after its
  budget, a few instructions past where the interpreter would end it, never past a poll; no rule
  observes that: the deterministic quanta are the reference executor's, which stays the interpreter
  (B.8), and the heap rule's clock (ADR-032 E.7) receives the same counts.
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
  a repeated check of one holder for one operation between two polls of one compiled method. The
  construction: a tag changes only inside a handshake round (ADR-015 §5 item 2), and a process's
  caches are flushed only at its safepoints (ADR-002), so between two polls neither changes. The
  slice writes that argument here with its test — the barrier's counts with the JIT on equal to the
  interpreter's less the removed, and a seeded defect that removes a check across a poll, caught —
  before it ships. Nothing else is removed. The prize is ADR-002's 0.3 ns a check in a tight loop.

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

**B.6 The epoch, invalidation, and code as shared data** (ADR-006 hook 8; ADR-015 H7, §5 item 3;
§28.3: "Code and layout modification establish synchronization boundaries and invalidate affected
assumptions.").

- *What can go stale is a lookup, never machine code.* A method's bytecodes never change once it
  exists (ADR-033 G.4), so its compiled code is never wrong; an edit installs a new method. An
  inline cache's entry is stamped with the epoch it was filled under and compared at every hit (a
  load and a compare, as the method cache's entries are), a stale entry refilled. Sealed bindings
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
  x86-64 the serialising instruction of Intel's rule for cross-modifying code, J2's to confirm. Once
  per generation, at a quantum's start. A new row of ADR-015's hand-over table records it, "H9
  compiled code" (J1's amendment).
- *The method cache* is unchanged with the flag off; compiled code uses it only on an inline cache's
  miss. Inline caches hold no oop, so a collection need not empty them. Not emptying the
  interpreter's method cache for entries in the frozen region (ADR-033 H.7: "J0's to weigh") is not
  taken in J1: it changes the flag-off path, and a re-form moves the region's objects. A bounded
  look after J1's readings, if the misses after each collection show.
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
- *The flag-off rows*: compiled code is entered from `run_for`'s dispatch, one test of a session
  flag per quantum beside `World::level0`, so the step loop's code is unchanged with the flag off.
  The frame record grows by B.1's fields, which every frame push initialises; J1 reads the guard
  rows at two layouts, since code layout alone can move them (ADR-030 R).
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

### C. Executable memory with unsigned archives (item 4; D37, D52)

**C.1 The rule, on both platforms.**

- *W^X at every address, for every thread*: no thread may write and execute one address at the same
  time, even where a system would allow it (Windows allows an RWX page; it is never used).
- *One region*, reserved when the JIT is on and only then, its size a budget (a judgement: 64 MiB of
  address space, committed as it fills); code appended into it and never written once published
  (A.3); a page given back only in a stop, when every code on it is dead. One region also because a
  hardened runtime allows exactly one `MAP_JIT` region (C.2), should the macOS binary ever be
  notarised.
- *Instructions made coherent* after every write and before their first execution (C.2, C.3), and
  the instruction stream of every other executing worker synchronised once per code generation
  (B.6).
- *Refused, the JIT is off*: where the system refuses executable memory — `MAP_JIT` under a
  hardened runtime without the entitlement, a Windows process under ACG (C.3) —, the session runs
  interpreted with one notice and no retry, as with `--jit off`.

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
- After writing: "Always call sys_icache_invalidate" before running the new instructions, since
  "the instruction caches aren't coherent with data caches".
- The newer entitlement `jit-write-allowlist` replaces the switch by a callback that writes
  (`pthread_jit_write_with_callback_np`) for hardened apps; it has no bearing on an unsigned
  binary.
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
    once writable for the compiler and once executable for the workers (`MapViewOfFile3` with
    `PAGE_READWRITE` and `PAGE_EXECUTE_READ`), the handle closed after mapping; code written through
    the writable view, then `FlushInstructionCache` over the executable range ("Applications should
    call FlushInstructionCache if they generate or modify code in memory"). A section created
    `PAGE_READWRITE` refuses the executable view;
  - **a protection change**: pages committed `PAGE_READWRITE` (`VirtualAlloc`, as `mt-platform`'s
    `Reservation` commits the heap's, ADR-024 B.6), written, then made `PAGE_EXECUTE_READ` by
    `VirtualProtect`, then flushed. The protection is the process's and a page's, so a worker
    running code on a page would fault while it is writable: with it, a page is written only
    before it first becomes executable (A.3's write-once code).

  Both worked in a build with CFG, under a restricted medium-integrity token, from a freshly
  unpacked directory and with a mark of the web on the executable (`Zone.Identifier`, `ZoneId=3`).
- *The costs* (WS-J0W's loops, means over 1 000, data and not a measurement): a writable-executable
  flip pair by `VirtualProtect` 1.7 to 1.9 µs for one page (3.4 to 3.8 µs with eight more threads of
  the process busy), a whole patch cycle by it 1.9 to 2.2 µs (5.8 to 6.1 µs); a patch through dual
  mapping 62 to 69 ns (66 ns with the threads busy); `FlushInstructionCache` 3 to 4 ns; setting up
  and tearing down a 64 KiB dual mapping 5.0 to 5.8 µs.
- *The design for Windows (J2): dual mapping*, the protection change its fallback. It keeps W^X at
  every address, lets the other workers execute while code is written, and costs a patch about
  65 ns against microseconds that grow with the busy threads (WS-J0W's conclusion, taken).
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

**C.4 The foreign functions, and the crate that holds the `unsafe`** (question 5).

- *macOS* (`libSystem`): `mmap` with `PROT_EXEC` and `MAP_JIT` (D130's `mmap` maps "anonymous,
  private, readable and writable" pages today), `pthread_jit_write_protect_np`,
  `pthread_jit_write_protect_supported_np` and `sys_icache_invalidate`; `munmap` as today.
- *Windows* (`kernel32`, declared by hand and linked `raw-dylib` as D52's are): for dual mapping
  `CreateFileMappingW`, `MapViewOfFile3` (or `MapViewOfFileEx`) and `UnmapViewOfFile`, beside
  D62's `CloseHandle`; `FlushInstructionCache`; `GetProcessMitigationPolicy` for C.3's ACG test;
  `VirtualProtect` only should the fallback be built.
- Each behind a safe wrapper in `mt-platform`: a code region with a write of bytes at an offset
  above the published part and a publication of a range, whose contract keeps W^X and coherence.
  Entering the code is `mt-jit`'s `unsafe` (B.9).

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

*The administrator's Windows machine*: read by WS-J0W on 2026-12-01 (C.3), every item the brief
named — W^X by `VirtualProtect`, RWX, dual mapping, the default mitigation policies of the probe's
process and of the 0.7.0 executable's, its `DllCharacteristics`, Defender's reaction with and
without a mark of the web, and the costs. J2 repeats the passing form in `manytalk.exe` itself,
with the ACG test of C.3.

### D. The modes (item 5)

**D.1 `Plain` (J1, J2).** The JIT compiles the `Plain` mode alone, and `run_for` enters compiled
code only where it would run `run_mode::<Plain>`: no shell, no `Process.txn`, no `World::level0`. A
process inside an attempt, a speculative shell and every process of a `--level0` session run
interpreted.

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
through the attempt's ownership test, constant time (`Attempt::owns`, ADR-028's slice WS-L2.2);
shared locations and the effect gate on primitives (ADR-019 H.1) out of line, through the mode's
access. Whether
J3 pays is WS-J0A's share of time inside attempts (its modes' shares) against J3's size.

**D.4 Level 0 (J4).** Two ways:

- (a) the `Level0` continuation mode compiled as `Plain` with its additions out of line — a send's
  candidacy, one test of the method cache's summary byte (ADR-022 D.6), and every resolution while
  an attempt is live, as exits —, the `Speculative` and `Level0Chain` modes interpreted;
- (b) every Level 0 mode interpreted, recorded as the decision, a `--level0` session running no
  compiled code, with a test that says so.

*Recommendation: (b)*, unless WS-J0A's modes' shares show a `--level0` session's continuation
spending enough time outside attempts to pay for (a): both flags are off by default, the levers wait
for a larger corpus (D79, D81), and ADR-029 E.4 expects fewer sends to clear the 15 µs floor once
bodies run faster. Question 3.

### E. The spike (item 6; slice WS-J0C)

**E.1 What it compiles.** arm64, the `Plain` mode, A.5's instructions as far as the eight `interp`
rows need them: the rows' doits, `Object >> yourself`, `Float >> +`, `Behavior >> basicNew` and
`new:`, and the `Plain` loop's `at:put:`, `at:`, `Magnitude >> max:` and `OrderedCollection`'s
`addLast:`, `size` and `removeFirst` with what they send (the rows' loops are inlined `to:do:`
loops, so no block is activated on their paths). Every method whose
instructions all lie in the set is compiled at its first activation; the rest run interpreted.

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

- Interpreter-shaped frames and value stack, with the frame record's fields for compiled code
  (B.1).
- The polls with the masking rule, the step count and the quantum's budget (B.3).
- ADR-002's inline check at every instance-variable and outer-context access, its misses exiting
  (B.4); every store through `emit_ref_store` (B.5).
- Inline caches with the epoch compared at every hit (B.6); the code table and the constants block
  as roots, no reference in machine code, no oop in a register across a GC point (B.2), surviving
  the collections that the `Float`, `object`, `Array` and `garbage` rows make.
- `locate`'s address computation and its two checks (B.7).
- W^X with `MAP_JIT` and the per-thread switch, the instruction cache made coherent after every
  write (C.2).

**E.4 What it leaves out**: each a cost J1 adds off the rows' hot paths, or a gain J1 may add.

- x86-64 and Windows (J2); every mode but `Plain` (D); the instructions outside the set (exits).
- Code shared between workers (the rows run on one worker), the code's budget and the freeing of
  dead code, the trigger (A.4).
- Primitives inlined: the spike calls every primitive through the registry, a gain J1 may add that
  the spike's ratio does not count; and the closures' activations compiled as sends (J1b), which the
  rows do not meet.
- The barrier's removal (B.4), embedded region addresses (B.7) and polymorphic inline caches (the
  spike's are monomorphic; WS-J0A's simulated hit rates say what more entries would add).

**E.5 The readings** (their definitions fixed now).

- *Rows*: `platform_costs --only interp --executors 1`, the eight rows on one worker of the parallel
  executor — `Plain` among them, `tx_costs`' loop verbatim, whose own bench runs it under the
  reference executor, which never compiles —, the JIT on and off in one binary alternating run by
  run, at the layouts L0 and L1 (ADR-026 C.1, C.2), medians of five runs after a warm-up.
- *The ratio*: r(row) is the median with the JIT on over the median with it off, in one session at
  one layout; a row's r is the larger of its two layouts'.
- *Correctness*: every row's doit checks its result, as today; untimed, the image suite on one
  worker with the spike on against `--reference` (`level0_diff.py results`' pairing). A difference
  is a defect of the spike, fixed or reported.
- *Read beside, never criteria*: the compile time per method and per bytecode, the code's bytes per
  bytecode, the exits by cause on each row, C.5's item 8, and the rows' ratios at 15 workers if the
  spike runs there.

**E.6 The thresholds and the statuses** (fixed on 2026-12-01, before any number of the spike;
question 6).

- **Go** (J1 recommended): r(`Plain`) ≤ 0.50, r(`loop`) ≤ 0.50 and r(`send`) ≤ 0.50; no row's r
  above 1.05; correctness as E.5 states it.
- **Marginal** (the administrator decides on the record): r(`Plain`) above 0.50 and at most 0.67, or
  r(`Plain`) ≤ 0.50 with `loop` or `send` above 0.50; no row above 1.05; correctness. The
  recommendation then names what J1 would add that the spike left out (E.4's gains) and what T0
  could reach by WS-J0A's dispatch share.
- **No-go** (J1 not recommended; T0 as a bounded look, or nothing): r(`Plain`) above 0.67, a row
  above 1.05 that the spike cannot explain and fix within its bound, or a difference in correctness
  it cannot fix.
- *Why these numbers* (a judgement, written before the numbers). J1 to J5 come to two slices of
  size L and three smaller ones (F), and their code — a second architecture's templates and a
  compiler beside the interpreter — is kept through every later change to the interpreter. A factor
  of two on dispatch-bound code is the least that pays for that; the engine plan's illustration,
  three, would be r = 0.33, and the go asks less because T1 is also the first step of T2 and T3. A
  gain under a factor of 1.5 (r above 0.67) lies where a cheaper interpreter step (T0) might reach
  with no `unsafe` and no executable memory — a judgement WS-J0A's dispatch share tests. The 1.05
  allows a measured row's noise and no harm.

**E.7 The stop rule from WS-J0A** (fixed now). WS-J0A's headroom table bounds each workload's gain
from above, against floors fixed for any compiler (its plan, Context), so that no baseline tier
can exceed it. If its bound for the `Plain` row is under
2.0, the go cannot be met: the spike is not built, and J0's go/no-go reads no-go from the bound
alone when it is under 1.5 and marginal from 1.5 to 2.0. If the bound for `Plain` is 2.0 or more but
the bound for the reference suite's ten heaviest tests is under 1.5, the spike is built and the
record says that the rows overstate the corpus's gain.

**E.8 Its bound.** Size M. At most three holds of at most 60 minutes each (planned at most 48) under
the measuring lock, D55's quiet rule first (60 s below 5 %), on the release machine; every binary
built from a `git archive` of the branch's commit, its SHA-256 recorded. If the subset does not run
correctly within the slice, WS-J0C reports what it has, and the go/no-go reads marginal at best.

### F. The slices J1 to J5 (item 8)

| Slice | What | Size | Machines | From the administrator |
|---|---|---|---|---|
| WS-J0C | The spike (E) and C.5's macOS probe | M | the release machine: at most three holds | nothing beyond this record |
| J1 | `Plain` on arm64 behind `--jit on` or `off` (off by default) and `MANYTALK_JIT`; `mt-jit` with G1's arm64 encoder and A.5's templates; the region through `mt-platform` (C.2, C.4); B's mechanisms and tests; the differential, the exit stress, GC stress and the bypass test in `scripts/check.sh`; the flag-off guard rows at two layouts and the rows with the JIT on; `docs/cli.md`; the amendments below. In three parts: J1a the crate, the region, the templates without sends (every send an exit); J1b inline caches, linked frames and returns, the closures' activations; J1c the oracle, the stresses, the gates and the readings | L | the release machine; quiet holds for the readings | questions 1 and 5 decided (the generator, the crate, the foreign functions) before J1a |
| J2 | x86-64: its templates and encoder; Windows' region (C.3) and its views (B.7); Windows on arm64 kept compiling; the gates on Windows with the JIT on | M to L | the administrator's Windows machine: a build and suite visit (about two hours) and a readings visit (about three hours), each told a day ahead; the Linux machine optional, untimed, for the x86-64 templates' tests | the visits |
| J3 | The `InAttempt` mode compiled (D.3) | L | the release machine; its Windows run within J2's or J5's visit | question 3 |
| J4 | Level 0: D.4 (b) recorded with its test, or D.4 (a) | S for (b), M to L for (a) | the release machine | question 3 |
| J5 | The default's go/no-go: both release gates with the JIT on, §34.4's baseline with the JIT on and off, the release (a minor version) | M | the release machine; the administrator's Windows machine for its gate (about a day) | question 2; the go/no-go; the release |

*The order*: WS-J0C, then J0's go/no-go (the administrator's, on E.6's statuses); J1a, J1b, J1c in
turn; J2 after J1b, once the templates' shape is fixed; J3 after J1c; J4 beside J3; J5 last. A
release behind the flag after J2 is question 3's (a). Section 4's tuning steps read after J5.

## Consequences

- Compiled code is a faster way to execute an interpreter frame's instructions, never a frame of its
  own: every invariant of the engine plan's section 3 holds by construction (B), and the interpreter
  can take any process over at any exit, which is also what makes mixed execution, the modes'
  switches and M10's features cheap.
- The gain is bounded by the interpreter's own work per instruction: T1 removes dispatch, decoding
  and the lookup on a hit, and keeps the frame push, the value stack's traffic and the primitives'
  calls. If WS-J0A puts most of the step there, the gain is a later tier's (T2, T3), which
  deoptimises to T1's frames.
- The flag-off build changes in `run_for`'s dispatch and in the frame record's size alone; J1 reads
  the guard rows at two layouts.
- Process records change in J1 (the frame record's fields and `#[repr(C)]`; ADR-003), a fourth crate
  holds `unsafe` (`mt-jit`; ADR-007), and `mt-platform` gains executable memory on both platforms
  (ADR-007, ADR-024): each the administrator's decision (questions 1 and 5).
- The reference executor, replay, the stage gates' oracle and the image format stay as they are;
  machine code is never saved.
- The collector's share of the time grows as the mutator's shrinks (Context; the engine plan's
  section 5), which J5's §34.4 reading reports.
- Section 4's tuning steps, the Level 0 levers' re-measurement and Level 0 inside transactions read
  after J5 (the roadmap's items 5 to 7).

## Amendments to earlier records (applied by the slices named)

- **ADR-002** (J1): compiled code's inline fast path and its re-execution by exit; B.4's rule for
  removing a check.
- **ADR-003** (J1): the frame record's fields for compiled code; `Frame` as `#[repr(C)]`.
- **ADR-007** (J1, J2): `mt-jit`, a fourth crate that may hold `unsafe`; `mt-platform`'s
  executable-memory functions (C.4).
- **ADR-011** (J1): `--reference` runs no compiled code; `--jit on` beside it a usage error.
- **ADR-015** (J1): the hand-over row H9, compiled code's publication (B.6); §5 item 3's "future
  inline caches or JIT code" as built — write-once code, inline caches per worker.
- **ADR-033** (J1): B.9 as built — `emit_ref_store`, the bypass test and the region verifier's write
  guard with the JIT on; H.7's facts as taken (B.7).
- **ADR-034** (J1): A.5's note — the JIT's tables as an implementor of `Roots`, no reference in
  code.
- **ADR-024** (J2): Windows' executable memory (C.3) and the views (B.7).
- **ADR-019** (J3): B.10 and C.3 in compiled code.
- **ADR-022, ADR-028** (J4): D.4's decision.
- **The engine plan and the roadmap** (this slice): J0's row and item 4, J0 under way.

## Questions for the administrator (item 7)

1. **The code generator, and the crate that holds the generated code's `unsafe`** (A.2, B.9).
   - (a) G1: hand-written templates per architecture through an encoder in the repository, no
     dependency; a fourth crate, `mt-jit`, opting into `unsafe` (ADR-007's amendment).
   - (b) G2: copy-and-patch, with stencils a compiler toolchain makes at build time or a tool makes
     for the repository to keep.
   - (c) G3: Cranelift, a normal dependency of a runtime crate with its own dependencies (about
     thirteen direct, `windows-sys` among them), the first in the runtime.
   - (d) G4: dynasm-rs, a build-time macro and a runtime, MPL-2.0.
   - *Recommendation: (a).* T1's value lies in its exits, its helpers' calling convention and its
     store-site helper, which stay the project's own; the runtime stays std only, as every runtime
     crate is today. Cranelift is the candidate for an optimising tier, decided with it.
2. **Whether the JIT is ever on by default** (F's J5).
   - (a) Never: an option for good, off by default.
   - (b) On by default once J5's go/no-go reads both release gates and §34.4's baseline with it on,
     `--jit off` the opt-out, as stage C's region was switched on (D136).
   - (c) On by default on macOS alone.
   - *Recommendation: (b).* The JIT is worth its code only if most programs run it; J5's gates and
     baseline are the evidence, and the opt-out keeps the interpreter one flag away.
3. **Which modes it must cover before a release** (D).
   - (a) `Plain` alone for a release behind the flag (after J2, a preview); transactions (J3) before
     the default is switched on; Level 0 left interpreted (D.4 (b)).
   - (b) `Plain` and transactions before any release.
   - (c) Every mode, Level 0's included, before any release.
   - *Recommendation: (a)*, with WS-J0A's modes' shares as the check: if time inside attempts is a
     large share of real programs, J3 moves before the first release. Both Level 0 flags are off by
     default and their levers wait for a larger corpus (D79, D81).
4. **Whether M10 interleaves** (B.1).
   - (a) M10 after the JIT's first release, the engine plan's order (its section 5).
   - (b) M10's debugger and `become:` interleaved before J3, so that the JIT is built against them.
   - (c) M10 first.
   - *Recommendation: (a).* With T1 every compiled safepoint is an interpreter frame, so M10's
     features need of the JIT only what B.1 states: a `become:` drops the inline caches in its stop,
     an edit is a new method under a new epoch, a persisted image holds no machine code. Nothing in
     M10 changes T1's design, and M10's parcels bring the larger corpus J5 and the levers want.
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
6. **The go/no-go's thresholds** (E.6, E.7).
   - (a) As fixed in E.6: go at r(`Plain`), r(`loop`) and r(`send`) at most 0.50 with no row above
     1.05; marginal up to 0.67; E.7's stop rule from WS-J0A's bound.
   - (b) Stricter: r(`Plain`) at most 0.33, the engine plan's illustration of three times.
   - (c) Looser: r(`Plain`) at most 0.80 with no harm.
   - *Recommendation: (a)*, for E.6's reasons; whichever is chosen, it is fixed before the spike's
     numbers.

## What the record does not settle

- The trigger, the code's budget and polymorphic inline caches: J1's, by its readings and WS-J0A's
  simulated hit rates.
- T2 and T3, and the generator of T3: after J5's readings.
- The frozen region's addresses embedded in code (B.7), the method cache kept across collections for
  the region's entries (B.6) and the barrier's removal (B.4): levers after J1, each bounded (D75).
- An image format carrying the region as a segment (ADR-033 H.2): not J0's.
- A JIT for Linux: nothing ships for Linux.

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
