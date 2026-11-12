# The execution engine's next steps: the concurrent collector and the JIT compiler

Status: a plan, not a design (the owner's decision D82, 2026-11-10). Neither a concurrent collector
nor a JIT exists or is designed. Each design is a future ADR, started on the owner's word. This file
gathers what the project has said about them, what they must honour, what waits for them, and in
which order they come. The collector's design has since been written to the owner's shape, as
[ADR-030](adr/ADR-030-concurrent-collector.md), parked by D84 beside an alternative, [ADR-030A](adr/ADR-030A-concurrent-marking.md),
Proposed, the two compared and synthesised in [ADR-031](adr/ADR-031-collector-evidence.md), whose
shared evidence round comes first: two levels that change nothing the world can
see, a forced collection as the only stop, and the existing collector kept, the concurrent one
engaged by a rule. It stands to them as [the compatibility plan](compatibility-plan.md) stands
to the compatibility parcel: the running list.

## 1. Where it stands

Two of the battle plan's working assumptions set today's engine:

- A4: "Bytecode interpreter first; no JIT in the first outcome."
- A5: "Stop-the-world moving collector (sufficient per §29)."

The first outcome shipped as ManyTalk 0.1 on 2026-10-28, so A4 has been met and no longer rules a
JIT out, and A5 still describes the collector: one thread copies while the others park, and the
mutators pay no collector barrier. The records have referred to a JIT in passing, usually as a
reason to stop tuning the interpreter, and to a better collector only as a later measurement, but no
milestone or work stream carried either. They are now work streams R (reclamation) and J (JIT).

## 2. What is on record

The specification names neither a JIT nor a concurrent collector, and requires neither. It binds any
technique: implicit parallelism "is an optimization of reference semantics" (the opening statement),
a check may be removed only by verified analysis or construction (§4.10), a stop-the-world moving
collector "is sufficient for baseline conformance" (§29), and §34.4 asks that the costs be measured
separately.

**The JIT**

| Source | What it says | What it means |
|---|---|---|
| [ADR-002](adr/ADR-002-ownership-and-access-barrier.md), Consequences | In tight loops the access check costs about +0.3 ns per access (+28 % of a 0.6 ns bytecode), "which only a per-method hoist or a later JIT can remove" | A stated gain, and §4.10 limits how it may be taken |
| [The barrier spike](../spikes/authority-barrier/RESULTS.md), §6 item 6 | The cost in tight loops is interpreter-only, "to be recovered by the JIT/elision later" | The same gain, on a loop with no sends or allocation |
| [ADR-015](adr/ADR-015-memory-model-race-freedom-through-ownership.md), forbidden item 3 | No executing thread mutates shared code objects, "future inline caches or JIT code"; caches are per worker or published atomically under H7 | A binding constraint |
| D60; [ADR-025](adr/ADR-025-platform-performance-study.md); [ADR-026](adr/ADR-026-platform-levers.md) | Windows' zeroed semispaces, the interpreter in one codegen unit and the stack band are "revisited when a JIT compiler arrives" | Parked |
| [ADR-027](adr/ADR-027-levers-follow-ups.md); ADR-026 | "no JIT": outside those rounds | Scope notes only |
| [ADR-028](adr/ADR-028-m9-broader-level0.md), M row 5a | D60's revisit, "recorded" | The same item |
| The owner, 2026-11-08; D75 | "We should consider that JIT will probably still change things and it might not be worth digging into something that is transient." | Interpreter cost swings get bounded looks only |
| D76; ADR-028's acceptance; `RESULTS.md` (WS-P6.4) | `restricted`'s idle cost accepted for 0.3.0; "the JIT will change this path" | Parked |
| [ADR-029](adr/ADR-029-level0-levers.md), E.4 | Overlap survives a JIT, but bodies get faster, so fewer sends clear the 15 µs floor; the idle costs are the interpreter's alone | The Level 0 levers' value must be read after it |
| ADR-029, K row 11 | Bimodal `restricted` rows, "read if the JIT changes this" | Parked |
| D81 | "the JIT compiler will likely still shift measurements" | Interpreter-era studies do not carry over |

**The collector**

| Source | What it says | What it means |
|---|---|---|
| The owner, 2026-11-10 (D82) | "one other goal still is to have a concurrent GC" | A goal beyond conformance |
| §29.1; D31 | Pauses grow with the live heap and the roots, not the workers, and collections with the aggregate allocation rate, so collection "acts as a serial fraction that bounds parallel speedup" | The reason it matters here |
| D31; [ADR-021](adr/ADR-021-m7-first-outcome.md), item 13 | "a parallel copying collector after M7 only if measured worthwhile" | Still open |
| [ADR-011](adr/ADR-011-m2-runtime-interfaces.md) | 80 MB live copied in 65 ms under 16 workers, the stop itself 4.9 µs | The pause is the copy |
| `RESULTS.md` (WS-P6.3) | The tests: 298 collections, 4.05 ms each, 4.98 % of their time; allocating callbacks on 8 workers, about 12 % of the time in pauses | Today's share, on small live heaps |
| ADR-021, M7's notes | The compiler's parallel run about 3.8× faster on 15 workers, "well below linear", collections named among the causes | Already visible in the corpus |

## 3. What each must honour

Each item is an existing rule. Neither changes what the language means.

**Both**

- **The reference executor stays the interpreter with the stop-the-world copy, its collection points
  deterministic per seed (ADR-032 C; slice WS-R1P.1).** It is the deterministic oracle, and work
  under either stream is checked against it (`--reference`, `tools/level0_diff.py`). Replay lives
  in reference mode (ADR-011).
- **The modes and transactions.** `Plain`, `Level0`, `Speculative`, `Level0Chain` and code running in
  a transaction's attempt each treat the same bytecodes differently, and each would meet a barrier
  or compiled code differently.
- **The memory model** (ADR-015): object words accessed atomically, and its ordering rules.
- **The flag-off rows.** The concurrent collector is optional, so a run under the existing collector
  aims at today's rows, though code layout alone can move them (ADR-030 R). What it may cost where
  engaged, and what shift is tolerated where it is not, are the owner's to set.
- **The platforms.** The release machine is arm64 macOS and binds the checks (D39); Windows x86-64
  ships.

**The concurrent collector** (§29)

- One tracing domain over committed and provisional objects. The roots include state for execution,
  validation, rollback, deferred results, transaction checkpoints and pending ownership operations.
- All retained references participate in relocation, tentative references stay in domain-controlled
  representations, and collection must neither force a deferred computation nor bypass validation.
- Runtime structures are roots, and their cost follows live obligations (§29.1).
- Weak references and ephemerons are settled in the collection's round (ADR-023).
- Identity survives movement: H1 is never derived from an address (ADR-001), and IDs live in a side
  table.
- M10's features that move or persist objects. Public `become:` (§28.5) and persisted non-quiescent
  images (the battle plan's A7) depend on how objects move and how roots are found, so R0 takes
  them as obligations even though they are built later.

**The JIT**

- **The access barrier** (ADR-002, §4.10). A check is removed only where verified analysis proves
  the same class of access, and per-process caches are still flushed by handshake.
- **Code as shared data** (ADR-015, H7). Compiled code and inline caches are per worker or published
  atomically, and a code modification advances the epoch and invalidates what depends on it.
- **Roots and polls.** Compiled frames expose their roots to the collector, and polls stay wherever
  the interpreter's are, including its masking rule.
- **Frames that can return to the interpreter.** `thisContext`, non-local return, exceptions and
  recovery need interpreter-shaped frames. M10 needs them too: debugger edit and restart, public
  `become:` and persisted non-quiescent images. The invariant to test is that every safepoint in
  compiled code maps back to an interpreter frame.
- **Executable memory** under W^X on both platforms, with archives unsigned (D37, D52).
- **The dependency and `unsafe` rules** ([ADR-007](adr/ADR-007-rust-dependency-policy.md);
  `CONTRIBUTING.md`). Generated code needs `unsafe` in a crate that opts in, and a code-generation
  library would be a dependency decision for the owner.

## 4. What waits for them

These are the "later tuning steps" (D82), read once both exist:

| Item | State today | Source |
|---|---|---|
| The idle costs | `restricted` +3.65 % against the 2 % limit; `broad` against `restricted` over 2 % on 2 of 12 kernel rows. No longer a condition of the next release | D82; ADR-029 G; `RESULTS.md` (WS-P7.2) |
| WS-P7.2's reverted fix | 746afeff and b366171a, 1.43 points better on idle, flag-off guard rows above their spread | ADR-029's notes of WS-P7.2 |
| D60's optimisations | One codegen unit and Windows' heap path shipped; the stack band left out. The collector may replace what the heap path is built on | ADR-025, ADR-026, ADR-027 |
| LTO's rows | Fat LTO for Windows alone; what LTO did to the release machine's transaction rows | ADR-028 M rows 4a to 4c |
| The Level 0 levers' re-measurement | Deferred, on a larger corpus, its calibration fixed first | D79, D81; ADR-029 |
| Level 0 inside transactions | Not started. It adds a mode, and whether it pays depends on the floor | ADR-028 M rows 1d and 2 |
| Interpreter-scheduling transients | Recorded, undug | ADR-029 K row 11 |

Not waiting: Windows' processor groups (ADR-028 M row 3b), which is scheduler work, and M10's
functional items.

## 5. The order

**The concurrent collector comes before the JIT, and its design round is the next round**, ahead of
the JIT, Level 0 inside transactions, the platform round's LTO rows and M10. The owner asked the
integrator to decide this (D82). Rounds start on the owner's word, so this is the order and not a
start.

- **One engine to convert instead of three.** A concurrent collector fixes the barrier on reference
  accesses, the allocation path, the use of the header's bits and how frames are scanned. A compiler
  bakes all four into generated code on two architectures. Built first, the collector changes the
  interpreter and the runtime alone, and the JIT compiles the final contract.
- **One re-baselining.** A barrier moves every mutator number and a JIT moves them again. In this
  order the tuning steps read once, after both. The other way the JIT's gains and every tuning
  reading would be taken twice.
- **The JIT raises the collector's share.** Pause time stays while mutator time shrinks: if compiled
  code ran three times as fast (an assumption, for illustration), about 12 % in pauses becomes about
  30 %. The JIT's gain under parallel load depends on the collector.
- **The larger risk first.** The collector's interplay with transaction logs, deferred references
  and ephemerons is the engine's biggest unknown, and it is cheaper to learn before a compiler adds
  more paths.

What speaks against it, and how the plan contains it:

- **An interpreter hides a barrier's cost.** ADR-002 read 2.2 to 2.4 % in dispatch-bound code and
  +28 % in a tight loop. So R0 prices each candidate barrier as compiled code would pay it, on a
  spike, and states the contract a JIT will inherit.
- **The JIT comes later**, and with it the numbers parked in section 4. That is accepted: they would
  have to be read again after the collector anyway.
- **§29 does not ask for it.** A stop-the-world collector stays conformant, so R0 carries a go/no-go.

The rest follows from section 4. Level 0 inside transactions and the levers' re-measurement come
after the JIT's first release. M10's features reach into frames and code, so R0 and J0 take them as
obligations; with the invariant of section 3 a process that needs a bytecode-exact frame runs
interpreted, so M10 follows the JIT's first release and its parcels supply the larger corpus the
levers want. Windows' processor groups can go any time, given the Windows machine.

## 6. The steps

| Step | What | Size |
|---|---|---|
| R0 | The design, [ADR-030](adr/ADR-030-concurrent-collector.md), and its evidence round E: what dies where, realistic heaps, the barrier and fault-cost spikes, a level-one prototype, the crossover in cores, and a stop rule | M to L |
| R1 | Level one, on the owner's go | L |
| R2 | Level two | L |
| R3 | Transactions and Level 0 under it | L |
| R4 | The default's decision, §34.4's baseline re-read, both platforms, the release | M |
| J0 | The JIT's design round, a new ADR: measure where the time goes, a spike on the release machine, the invariants of section 3, the owner's questions and a go/no-go | M |
| J1 | `Plain` on arm64 behind a flag, off by default, mixed with the interpreter; the differential oracle and the flag-off rows | L |
| J2 | Windows x86-64 | M to L |
| J3 | Compiled code inside transactions, with their instrumentation | L |
| J4 | The Level 0 modes, or the decision to leave attempts interpreted | M to L |
| J5 | The default's go/no-go, §34.4's baseline re-read, the release | M |

Sizes are first estimates, and each design round replaces them. After J5 come section 4's tuning
steps.

**The collector's questions for the owner** are ADR-030's open questions.

**J0's first question** is how much a compiler can remove. WS-P7.4's samples put the average plain
step at about 23 ns on the release machine, against 0.6 ns for a bytecode of the barrier spike's
flat loop, which has no sends, returns or allocation. How that 23 ns divides among dispatch, sends,
barriers, primitives and allocation decides the gain, and the division has not been measured.

**Questions J0 puts to the owner**: the code generator (hand-written templates, copy-and-patch, or a
library such as Cranelift, a dependency decision); whether the JIT is ever on by default; which
modes it must cover before a release; whether M10 interleaves; and how the archives meet each
platform's rules for executable memory while unsigned.

**What the last study teaches.** ADR-029's model read below real speed-ups and never calibrated. R0
and J0 should measure real time on a working spike rather than a modelled clock, fix their
thresholds before their numbers, and keep every look bounded.
