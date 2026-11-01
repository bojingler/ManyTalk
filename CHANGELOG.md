# Changelog

All notable changes to ManyTalk are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow semantic versioning
from 0.1.0 on.

## [Unreleased]

### Added

- ADR-022 (Proposed, 2026-10-28; revised 2026-10-29 after its independent review), the design of
  milestone M8: restricted Level 0 (stage 7) as a
  flagged experiment — `--level0`, off by default; speculative pure prefetch on helper workers with
  deferred references; the barriers; the differential oracle against the reference executor; the
  §34.4 measurement with a go/no-go rule; M7's hand-overs scheduled
  ([ADR-022](docs/adr/ADR-022-m8-restricted-level0-runtime-interfaces.md)). Documentation only;
  nothing of the runtime changes before the owner decides its questions.
- ADR-022's twelve questions decided by the owner on 2026-10-29 (roadmap decision D40), the record
  staying Proposed and every question as it proposed: the go/no-go rule (the flag kept, off by
  default, at 2× on the 4-way and 3× on the 8-way kernel of 100 µs bodies on 15 workers, the idle
  cost within 2 %, the thrash workload within 1.5×, the flag-off rows holding); `--reference
  --level0` as the deterministic test form; 0.2.0 if the flag is kept and 0.1.1 if not, no 0.1.1
  before; D38's row's check 5× cold with the owner's 8× the target by the number; the hand-overs
  as tabled; the stream letter `WS-L`; the leftover-turn check a report; runtime guards with a
  static candidacy summary, stack-only deferred references, borrowed storage out, no speculation
  inside transactions.
- Slice M8.0, the vocabulary of M8, nothing of which speculates: the session flag `--level0`
  (`--level0=restricted`; any other value, and `--level0` given to `build`, a usage error) for
  `run`, `test`, `serve` and `verify`, read into the session — `RuntimeDiagnostics levelZeroMode`
  answers `#restricted` under it and `#disabled` without, `RuntimeDiagnostics levelZero` the record
  of the session's counts (all 0 until restricted Level 0 is built), `StagedConformance current`
  the session's mode —; the interpreter's skeleton `Level0` and `Speculative` modes and `run_for`'s
  dispatch over them; the attempt table, the shell's process kind and the scheduler's helper entry,
  called by nothing; the deferred reference's encoding and the static candidacy summary; the stage-7
  vocabulary with an empty plan, and the staged-conformance statement's stage-7 rows listed apart
  from the later ones. With the flag off nothing changes.
- Slice WS-L1.1, restricted Level 0's mechanism behind `--level0` (ADR-022 B–E, H.1–H.2, I): a
  send of a method that may speculate, its operands admissible, runs as a speculative attempt on
  a helper worker, its result a deferred reference on the continuation's stack — accepted at the
  first observation or barrier after the code epoch's check, or dropped (a guard, a signal, a
  moved epoch, a cancellation, a resource refusal) and the issuing frame rewound to the send,
  which executes inline —; the `Speculative` mode's guarded barrier (completed values and the
  attempt's own allocations, everything else a guard) and the third column of 70 primitive rows;
  the predictor; the counts of `RuntimeDiagnostics levelZero`; a model check of the slot
  protocol, which made the owner store a drop request before its compare-and-swap; 32 of
  `Conformance-LevelZero`'s tests un-skipped (those that waited for this slice alone), which
  `scripts/check.sh` runs under the flag on both executors. Every answer is the flag-off answer;
  without the flag nothing of it runs. Fixed on the way: a re-armed process — `manytalk test`'s
  `runCase` — kept the cancellation mask of its last settlement.
- `docs/history.md`, the owner's background and technical overview of the project, which the
  README links: released by the owner on 2026-10-29 (ADR-021, question 11); the link check's
  allow-list loses its one entry.
- Slice WS-H2.1, M8's documents in round 1 (ADR-022 L.2, L.4), written as ADR-022 fixes M8 with
  every part not yet built marked in progress: the development guide's work-stream table with M8's
  streams and their files, `--level0` in the `test`, `serve` and `verify --fixpoint` rows and a
  debugging note on telling a flagged run (`RuntimeDiagnostics levelZeroMode` and `levelZero`,
  §21.6); the architecture's section 7 rewritten for restricted Level 0 behind the flag, beside a
  paragraph on the four attempt modes; the glossary's Level 0 terms — guard, candidacy summary,
  resolution, rewind, shell, slot and token, the deterministic form, the differential oracle, the
  committed projection — beside the closed children's; `docs/conformance.md`'s reference mode
  naming `--reference --level0` the deterministic test form, never the oracle (D40, question 2);
  and the documents' plan for round 2 and the release in ADR-022's notes.
- Slice WS-D8.1, the conformance side of M8's round 1: the staged-conformance statement's Level 0
  row for restricted Level 0 — off by default; one entry point, the session flag `--level0`; no
  class, no application primitive —, its row `R-21.1-01` reading "Level 0 off by default, behind
  `--level0`" and its tests holding with and without the flag under both executors; the stage-7
  plan with both rows (F-34.3-191, F-34.3-192) planned, their tests and the stage-7 gate's checks
  written as 43 skeletons in the new package `Conformance-LevelZero`, each skipping until the
  slices it names have merged; `manytalk test` giving a soak's lines each test's wall time and the
  results file `duration_ms`, stopping a soaked test whose seeds use `--test-budget K` times the
  per-test limit (20 by default, 0 for none; the stage-6 gate's soak runs under 100, for
  `PackageManagerTest`'s two walks over every linked class) and reporting, never failing, the
  actor turns that outlive their test; and `tools/baseline_check.py` reading the release machine
  from the baseline's `**Machine:**` paragraph, a rerun of the regression rows elsewhere reported
  as data with the note "not the release machine (D39)".
- Durable tool sessions in the browser (the owner's decision D42, slice WS-E9.0): every tab's
  session has an id, kept in the tab's session storage, so that a reload reattaches to its session
  — an evaluation running across the reload answers afterwards, and the workspace's text, the
  browser's selection, the inspector's objects and the kept regions come back —, while a missing or
  unknown id starts a new session and a duplicated tab takes the session over, the older tab saying
  so; a session is two processes, a front process that serves the socket and every tool and keeps
  answering during an evaluation, and an evaluator actor whose turns run the evaluations and hold
  the inspector's objects; a session whose tab is gone lives a minute, and while its evaluation
  runs; during an evaluation the workspace and the inspector do not react and show a busy cursor,
  and the evaluation — this tab's or another's — is cancelled from the Processes view
  (`server.cancelEvaluation`), its session going on ([docs/web-tools.md](docs/web-tools.md),
  [ADR-008](docs/adr/ADR-008-web-protocol-and-security.md)); `web/embed.py` cuts an asset into
  literals of at most 8 KB, which the image's parser reads in a fifth of the time
  (`web/EMBED.md`).
- ADR-023 (Proposed, 2026-10-29, revised after its independent review), the design of weak
  references for M8 by the owner's decision D44 ([ADR-023](docs/adr/ADR-023-weak-references.md)):
  W1, the corpus concept — `WeakArray`, `WeakIdentitySet`, `Ephemeron`,
  `WeakIdentityKeyDictionary` — with its contract final while every entry is still held strongly;
  W2, the runtime that makes it weak — the collector's weak policy at runtime layout version 10,
  ephemerons, the weak symbol table, the reclamation of unreachable idle actors. Documentation
  only.
- ADR-023's eleven questions decided by the owner on 2026-10-30 (roadmap decision D47), the record
  staying Proposed: nine as it proposed — the two steps, runtime layout 10 with the collector's
  policy, ephemerons, strong holds in shared storage, in lent regions and inside transactions, the
  weak symbol table, the slices' placement, the stream letter `WS-W`, four rows — and two otherwise:
  a weak structure refuses a value at the store, which `docs/compatibility-plan.md` notes for the
  compatibility package (row 36), and `manytalk test`'s close of idle actors ends once W2 reclaims
  the idle actors nothing reaches. The release is 0.2.0 whether or not the Level 0 flag is kept.
- The go/no-go of restricted Level 0 taken by the owner on 2026-10-31 (roadmap decision D49): the
  `--level0` flag is kept, off by default, all four of ADR-022 G.5's criteria met on slice
  WS-P2.2's table; ADR-022 and ADR-023 are accepted as built at M8's close. Slice WS-E9.2's
  question (D50): ADR-017 E.2's rule stays for an actor an earlier evaluation spawned.
  Documentation only.
- The corpus review's question decided by the owner on 2026-11-01 (roadmap decision D51): no hint
  pragma and no compiler analysis for restricted Level 0 — ADR-022 A.5 stands, Level 0 adding no
  syntax — but the runtime levers the review measured: the summary counting a push of `self` as a
  read of the receiver (slice WS-L1.6, before 0.2.0), the predictor keeping its lessons until a
  method changes and sharing them among the workers, and a constant-time ownership test (slice
  WS-L1.7, after 0.2.0). Documentation only.
- ADR-024's five questions decided by the owner on 2026-11-01 (roadmap decision D52): Windows'
  foreign calls behind safe wrappers in a small crate of their own, `mt-platform`; the Windows
  archive unsigned; a `git clone` and the full release gate over 1000 seeds on the owner's x86_64
  machine as what "verified" means; the owner's own access to that machine; the baseline on
  Windows published as information. Documentation only.
- Two more items earmarked for 0.2.0 by the owner on 2026-10-31 (roadmap decision D48): a review
  of the corpus with regard to restricted Level 0 — the corpus using Level 0 where it gains and the
  flag's penalties lowered where it does not, measured, and whether hints to speculation or a
  compiler with data-flow analysis would gain more —, and a Windows version of `manytalk`,
  designed in ADR-024 before it is built, shipped for x86_64 and kept compiling for ARM64; the cut
  of 0.2.0, P2.3's baseline and the release gate follow them (ADR-022 L.6). Documentation only.
- ADR-024 (Proposed, 2026-10-31; revised the same day after its independent review), the design of
  the Windows version by the owner's decision D48 ([ADR-024](docs/adr/ADR-024-windows-version.md)):
  `manytalk` for Windows 11 on x86_64, shipped as a second archive of 0.2.0 and verified on a
  machine the owner provides, and kept compiling for ARM64 by a step of `scripts/check.sh`, without
  binaries, its atomics the ARMv8.1 instructions the macOS suites run; the platform layer (the
  entropy source, standard input's kind, the browser launch, the host's path separator, the heap's
  reservation, a socket's timeouts), the gates under Git Bash, the slices of stream `WS-N` and five
  questions for the owner. Documentation only.
- Slice WS-B8.1 (ADR-022 J row 3, B.4): a literal `under:` plan is built once. The plan argument
  of an `under:` form written as a literal array of Symbols — `[ … ] futureUnder: #(total)`, the
  shortcut of `[ … ] futureUnder: (CapturePlan snapshotting: #(total))` — compiles in both
  compilers to a capture-plan literal, the completed `CapturePlan` value the standard form answers,
  which the façades take as it is: no plan is built when the operation runs
  (`[ 7 ] futureUnder: #()` 2.50 µs against 13.50 with `childCreate` at 1.50, eight names 3.75 µs
  against 199, a structured fork under `#()` 4.8 µs against 29.7). No bytecode, image-format or
  runtime-layout change; the bootstrap fixpoint compares the two compilers' plans field by field.
  `manytalk inspect` prints the census of restricted Level 0's static candidacy summary,
  `speculable methods: N of M (by their bytecode, ADR-022 B.3)`.
- Slice WS-P2.1, M8's measuring stream in round 1 (ADR-022 G.1–G.4, J row 2): the bench
  `level0_costs` — restricted Level 0's costs and gains, the flag on against the flag off, in G.1's
  seven sections `attempt`, `handoff`, `idle`, `thrash`, `kernels`, `collect` and `corpus`, each
  printing the candidacy summaries of the methods it sends —; `family_costs --only scaling --warm`,
  the release gate's three checks measured warm beside the cold ones (three operations in one
  process, the first discarded), which `tools/baseline_check.py` reports beside each check and
  never checks (D40, question 4); and the flag-off §34.4 baseline's pass 1 on M8.0's base (9e0b819)
  in `crates/mt-conformance/benches/RESULTS.md`, the baseline the gate reads from now on: the checks
  9.99×, 8.41× and 5.76× (warm 10.73×, 8.57×, 5.76×), and the flag's cost when nothing is taken
  +0.69 % on C.1's dispatch-bound loop.
- Weak references' corpus concept (ADR-023's first step, W1; slice WS-W1.1): `WeakArray`,
  `WeakIdentitySet`, `Ephemeron` and `WeakIdentityKeyDictionary` in `Kernel-Collections`, which
  hold identity objects without keeping them alive, their contract final in their class comments —
  an entry something else reaches is never lost, one nothing else reaches may vanish at any
  collection, enumerations supply each live entry once, derived collections are strong snapshots,
  nothing is finalized. In this step every entry is still held strongly; the collector's weak policy
  and ephemerons follow, and code written now needs no change then. They compare by identity and
  refuse values at the store, `InvalidArgument` before any change (`WeakArray with: 3`, a
  `WeakIdentitySet` of Strings, a weak dictionary keyed by Symbols), a value having no lifetime to
  end (the owner's decision D47); an ephemeron's value part and a dictionary's values take any
  object. Every reader refuses `#type : #weak` and `#type : #ephemeron` until the collector handles
  them, and a subclass of `WeakArray` or `Ephemeron` in M8; `WeakIdentitySet` and
  `WeakIdentityKeyDictionary` may be subclassed. The corpus conventions say when a structure holds
  weakly ([corpus/README.md](corpus/README.md)); `docs/compatibility-plan.md` gains rows 37 to 41
  (weak collections, finalization, dependents, weak subscriptions, the symbol table), the glossary
  *weak reference* and *ephemeron*, and ADR-010 the weak tier of the Iterable contract.
- With the collector's weak policy (slice WS-W2.1, ADR-023 B.2): `RuntimeDiagnostics
  weakReferences`, the session's counts `{ cleared. ephemeronsCleared. symbolsDropped.
  actorsCollected }` — the weak slots the collections cleared, the others 0 until slices WS-W2.2 and
  WS-W2.3 —, a diagnostic (§31) over the new primitive `weakStats`; `#type : #weak` in a class
  definition — the Tonel reader, the boot planner, `ClassDefinitionReader` and `Behavior
  primDefine:`, which `PackageManager` lists among an identity class's types — for a class without
  named instance variables, its own or inherited (every slot of a weak object is weak); the rows
  `R-28.4-01` to `R-28.4-03` of §28.4 in the conformance matrix, passing
  (`Conformance-Execution.WeakReferencesTest`: no aborted or retried attempt's allocation exposed
  through a weak slot, an attempt's and a borrower's reads explained by one state, a slot cleared
  only when nothing else reaches its referent); and a programming-model idiom,
  `ExampleForgettingRegistry`: a registry of open documents that forgets the ones nothing holds.
- With ephemerons (slice WS-W2.2, ADR-023 D.1): `RuntimeDiagnostics weakReferences`' second
  field, `ephemeronsCleared`, counts the ephemerons the collections cleared; `#type : #ephemeron`
  in a class definition — the Tonel reader, the boot planner, `ClassDefinitionReader` and
  `Behavior primDefine:`, which `PackageManager` lists among an identity class's types — for an
  identity class whose named instance variables are the key, first, and the value part; `manytalk
  inspect` counts the image's weak objects and ephemerons (`weak objects: N of kind 4 (weak), M of
  kind 5 (ephemerons; ADR-023 B.2, D.1)`); and the row `R-28.4-04` of §28.4 in the conformance
  matrix, passing (`Conformance-Execution.WeakReferencesTest`: an ephemeron's value part kept
  exactly while its key is reached from elsewhere, a value that refers back to its own key keeping
  nothing; a value refused as its key; no aborted or retried attempt's allocation exposed through
  one).
- Implementors and senders in the browser (slice WS-E9.1, ADR-022 J row 7): a method's menu —
  **Method ▾** in the selectors' tool bar, or a selector's context menu — offers **Implementors**
  and **Senders** of its selector, which open a list above the source pane that browses each of its
  methods and stays open, a page of 100 at a time with **More**. Two new tool operations answer
  them, `code.implementors` (the classes bound to their names that define the selector) and
  `code.senders` (the methods whose literal frame, or one of their blocks', holds it), each paged
  and naming a selector the compiler inlines or sends by `sendSpecial`, whose sends no literal
  shows; `PackageManager implementorsOf:` and `sendersOf:` answer them from a selector index the
  manager builds at the first query of a session and maintains at every change it applies, built
  again after any other code modification, so that every answer is exact.
- Slice WS-L1.2, restricted Level 0's policy and its deterministic form behind `--level0` (ADR-022
  H.2, F.4, N.1–N.3): the predictor credits an attempt's overlap for what it ran while its owner
  was busy — an owner's wait shared with a later attempt in flight, or after the attempt ran
  30 µs beside it, is no zero overlap, so an n-way kernel's first observation no longer
  suppresses its method, while attempts observed at once and attempts a guard drops stay
  suppressed —; a method the predictor suppresses carries a suppression bit in its method cache
  byte, counted down without the predictor's lookup, and is no candidate at all once suppressed
  until the code changes; `RuntimeDiagnostics withoutLevelZeroDo: aBlock` evaluates a block with
  candidacy off in the calling process (its primitive built with it); `RuntimeDiagnostics
  attempts` lists the live speculative attempts beside the transactions, each record going on
  `{ … kind. class. selector. slot }` with `#level0`; and a script's hold at a Level 0
  checkpoint holds — `#level0Started` and `#level0Completed` hold the helper's attempt, whose
  entry the hold list keeps and the release re-offers, model-checked first in `level0_model.rs`
  with four new seeded defects —, so every test of `Conformance-LevelZero` runs under the flag but
  the three that wait for slice WS-D8.2. A held attempt never outlives its owner: an owner's
  abandonment drops it at once, and a hand-back looks at the drop request again (GC stress found a
  held shell read after its owner had ended, the model's new property (O) records it). A Level 0
  wait delivers a cancellation requested while its process was queued instead of parking (the
  reference soak found an owner waiting for ever on an attempt held until its own cancellation's
  outcome). With the flag off nothing changes.
- Slice WS-E9.2 (ADR-022 J row 9; the owner's decision D43): the web tools' cuts to 0.1.x and
  the Workers column. The Processes view's table counts, for each process, the workers active for
  it — the one running it, those running its speculative attempts and those running the members
  of its structured operations, so that a workspace evaluation running a `parallelCollect:` over
  fifteen workers shows 15 —, a line above it gives the busy workers of the total
  (`diag.workers`, counts only), and under the parallel executor a process another worker runs
  is listed with its name and steps (`RuntimeDiagnostics processes`' records gain `workers` and
  `workerParts`; `RuntimeDiagnostics workers`; each worker publishes the process it runs, a
  relaxed word read by the diagnostics only). "This session's actors" (`lifecycle.actors`) shows
  the session's evaluator, the server's listener and the actors its evaluations answered, each one
  row with its current turn's pid, and **Close…** (`lifecycle.closeActor`) where the session may
  close the actor (§15.7). The Inspector pages an object's indexed elements
  (`inspect.elements`, 64 a page). Under `manytalk serve --level0` *Provisional attempts* lists
  restricted Level 0's speculative attempts beside the transactions — the owner's pid, the state,
  the method's class and selector — with the badge *Level 0* and a line of the session's counts
  (`diag.levelZero`; ADR-022 N.3): counts and names, never a value. `tools/browser_check.py`
  gains `--cancel` (another session's task cancelled from the Processes view), `--workers` (the
  column under `serve --parallel`) and `--attempts`' Level 0 steps (an attempt held at its
  completion, listed from a second tab, under `serve --level0`)
  ([docs/web-tools.md](docs/web-tools.md),
  [ADR-008](docs/adr/ADR-008-web-protocol-and-security.md)).
- Slice WS-D8.2, the stage-7 gate (ADR-022 F.2–F.4, K.3, K.4): `scripts/stage7-gate.sh`, every row
  of stages 1 to 6 with the flag off, the suite and the stage-6 soak's selection with `--level0`
  under both executors, the two stage-7 rows, `Conformance-LevelZero` on one worker and under GC
  stress, the exit tests of restricted Level 0 and the model check of its slot protocol at its
  full bound; `tools/level0_diff.py`, the differential check across sessions — every test's outcome
  and failure message under the flag against the reference executor's without it, the oracle; the
  pass traces of the scripted tests whose scripts fix every arrival
  (`conformance/level0-trace-tests.toml`), flag on against off; the workloads' digests under
  `manytalk run`; a disagreement fails the gate —; and F.3's seeded pure workloads in
  `Conformance-LevelZero` (`Level0Workload`, `Level0WorkloadRun`, `Level0Kernels`): numeric kernels
  in two- to eight-way independent sends, sequence pipelines, string building, hashed structures,
  signals handled in the issuing frame, guarded sends before a long prefix, the thrash workload and
  the corpus's own pure methods, whose digests under the flag equal the oracle's. `manytalk test
  --coverage` writes the pass trace of a passing scripted test in a single-seed run. The gate's
  first rehearsal found two races in tests, both fixed: `Level0Case`'s helper let the
  `SystemChangeNotifier` turns it had started speculate inside a test's region, and
  `TaskSchedulingTest`'s read the processes' snapshot twice where a process another worker runs is
  listed without its name.
- Slice WS-P2.2, restricted Level 0's win measured for the owner's go/no-go (ADR-022 G.1–G.5,
  H.2): every row of G.1 with the flag on against the flag off on main c4cf6df's runtime, in seven
  holds of the measuring lock, every run bracketed by CPU readings. On 15 workers the 4-way kernel
  of 100 µs bodies runs 3.15–3.45× and the 8-way 5.10–5.53× faster with the flag (G.5 asks 2× and
  3×), the 8-way of 1 000 µs bodies 6.4×; the idle cost of the candidacy test is −0.2 to −0.7 % of
  C.1's `Plain` loop (2 % allowed), the thrash workload within 1.02× (1.5×), the flag-off checks
  10.19×, 9.10× and 5.81×; an attempt costs 0.86 µs on one worker and 1.37 µs on 15. With the
  stream defaults 10 µs bodies, loops and collections gain nothing, and the corpus's own tests run
  10 to 12 % longer under the flag, from guard drops and their rewinds in compiler-like code. A
  predictor floor of 15 µs brings the 8-way kernel of 10 µs bodies to 1.6–1.9×; a back-off cap of
  2, tried for the corpus's cost, was not confirmed beside it and takes part of its gain — both
  measured in scratch builds with slice WS-L1.4's change, which ships them as the integrator
  decides. The go/no-go table is in
  `crates/mt-conformance/benches/RESULTS.md` and
  [ADR-022](docs/adr/ADR-022-m8-restricted-level0-runtime-interfaces.md)'s notes of slice P2.2.
  `level0_costs` brackets every run, gives every candidate send a method of its own — a send from
  a doit's own loop filled its frame's eight slots and measured the full-table path instead —,
  defines its class and waits for the image's actors with candidacy off, measures the kernels over
  environment sizes and 1 µs bodies, and gains the `idle` rows of a suppressed callee and of a full
  table, the reference executor in `thrash` and the seeded workloads in `corpus`.
- Slice WS-L1.5's per-method attribution of restricted Level 0, a measuring build never shipped
  (`cargo build --release --features level0-stats -p manytalk`; for WS-C9.1's review of the
  corpus): per candidate method its candidacies and suppressions, the refusals by C.1's cause,
  attempts, acceptances (the zero-overlap ones among them), drops by cause, rewinds, the lessons
  that lengthened its suppression and the accepted attempts' own runs, every worker's counts summed
  by `Class>>selector`. `MANYTALK_LEVEL0_STATS=1` prints the table to standard error as the
  command returns, any other value names a file it is appended to. The default build compiles none
  of it — its machine code is byte for byte the same with and without it —, and `scripts/check.sh`
  lints the feature (ADR-022 "Implementation notes of slice L1.5").
- Slice WS-C9.1's step columns in that attribution: `steps_done`, `steps_preempted` and
  `steps_dropped`, the interpreter steps of each candidate method's attempt runs by how they ended,
  and `steps_rewound`, the continuation's steps a rewind threw away — what a drop costs, which the
  counts alone did not show. Exact under either executor; the default build's machine code is
  still byte for byte the same (ADR-022 "Implementation notes of slice C9.1").
- Slices WS-N1.1 and WS-N1.3, the Windows version's platform layer (ADR-024 B; D52), compiled for
  `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, its tests passing on the owner's x86_64
  machine; on macOS nothing changes:
  - a crate of its own, `mt-platform`, holds Windows' foreign calls behind safe wrappers — the
    entropy (`ProcessPrng`), a handle's file type (`GetFileType`), a socket's readability
    (`WSAPoll`) and a reservation of address space committed as it fills (`VirtualAlloc`,
    `VirtualFree`) —, the third crate that may hold `unsafe` (ADR-007 amended);
  - the arms that call it: standard input's kind for `serve`'s stop, `--open` through `cmd`'s
    `start`, Windows' device names refused as package and class names, the image's `/` paths
    under the host's roots, a socket's read waiting with `WSAPoll` and a write with one timeout
    of at most 30 s, the heap's semispaces committed ahead of use rather than charged whole;
  - `.cargo/config.toml` for the two Windows targets — the C runtime linked in, an 8 MiB main
    thread as on macOS, the ARMv8.1 atomics on ARM64 — and `.gitattributes`, LF everywhere;
  - `scripts/check.sh` lints both targets, with and without all features, and documents x86_64;
    a contributor installs them once with `rustup target add` (`CONTRIBUTING.md`, ADR-024 A.5)
  (ADR-024 "Implementation notes of slices N1.1 and N1.3").
- Slice WS-N1.2 (ADR-024 G.3, the owner's decision D52): the scripts and tools that the gates, the
  archive and the quickstart run work under Git Bash on Windows as they work on macOS, whose
  commands are unchanged. Four new standard-library tools: `tools/proctree.py` runs a command as a
  process tree — a process group on POSIX, a Job Object on Windows that holds every descendant —
  under a wall-clock limit, the gates' Windows step runner; `tools/machine.py` names the machine
  with each count for what it counts, reads the CPU usage of every processor group, and sizes the
  test threads; `tools/package_zip.py` writes the Windows archive's zip and digest; and
  `tools/pe_imports.py` checks that `manytalk.exe` imports no C runtime and reserves an 8 MiB
  stack. The stage gates and the release gate take `--test-threads N` for the Rust rows and the
  exit tests, by default bounded by the machine's memory (47 on the owner's 255 GB machine, none on
  the release machine), and every gate's summary names `rustc --version`. `scripts/package.sh`
  packs `manytalk-<version>-windows-x86_64.zip`; the quickstart check runs the README's lines
  through PowerShell on Windows; the browser check drives Edge there, or Chrome; the baseline check
  names a machine that is no Mac and reads its CPU usage; the benches find `manytalk.exe` and read
  the CPU usage on Windows; the tools write LF on every platform (ADR-024 "Implementation notes of
  slice N1.2").
- Slice WS-N2.1, the Windows version verified at rehearsal size on the owner's x86_64 machine
  (ADR-024 G.5, D52). From a clean clone of a bundle, `scripts/check.sh` passed every gate, both
  suites with and without `--level0` and the fault-injection build's gave macOS's counts at 63
  workers, the image was the Mac's byte for byte, the executable imports no C runtime, and the
  ARM64 build links. The release gate over 100 seeds with the benches ran in 1 h 14 min,
  detached through WMI, every step passing but the version (0.2.0 comes with the cut) and the
  baseline, which waits for slice WS-P2.3's; its three other failures were Windows findings, fixed
  and confirmed there. Probes: a heap's commit charge 118 MB for `run --eval '3 + 4'` (4.2 GB before
  slice WS-N1.3); a sleep of 1 ms lasting the system's 15.6 ms tick; reads byte-exact through
  minutes of frames against 20 ms polls; Windows running the 63 workers in one processor group
  after a few seconds. The README and `SECURITY.md` gain their Windows lines: the quickstart on
  Windows 11 in PowerShell or Git Bash, the zip with its digest check, `Unblock-File` and
  SmartScreen note, and `--open`'s command line, which event logs that audit process creation
  keep (ADR-024 "Implementation notes of slice N2.1").
- Slice WS-P2.3, the §34.4 baseline of 0.2.0 (ADR-022 G.6): every category measured with the flag
  off on the release candidate, pass 1's and 0.1.0's numbers beside each, restricted Level 0's
  rows with the flag on beside them, every run bracketed by CPU readings, and a re-check on the
  release tree, which `tools/baseline_check.py` reads. The three checks hold on the release tree —
  10.13×, 9.18× and 5.83× cold against 8×, 7× and 5×, 10.82×, 9.33× and 5.88× warm (the candidate
  10.28×, 8.80× and 5.60×). On 15 workers four independent pure sends of 100 µs bodies run 3.1×
  and eight 5.1× faster with the flag, four of 10 µs bodies 1.5× and eight 2.0×; an attempt costs
  0.89 µs on one worker and 1.36 µs on 15; with nothing taken the flag costs nothing measurable
  (−2.3 to +0.4 % of C.1's loop), a workload whose every attempt a guard drops runs at 0.97–1.00×
  its flag-off time, and the corpus's own tests run 4.7 % longer under the flag, the soak's
  selection 9.3 % (the tests both settings pass). `level0_costs`' printed notes and labels follow
  round 3's predictor: the `full` idle row is no longer a full table, the floor is 5 µs of an
  attempt's own run, a drop backs off at most twice (`crates/mt-conformance/benches/RESULTS.md`;
  ADR-022's notes of slice P2.3).

### Changed

- `SECURITY.md` names the security contact, `incident@hyper-go.com` (the owner's decision D41,
  2026-10-29), instead of deferring it until the repository goes public.
- An access to an object with lent ranges finds the grants over its own slots through an index —
  every range part of the live grants by its object's identity hash, ordered by first slot, apart
  from a region's subtree grants — instead of walking every grant of the object and of its region,
  and a plan's admission checks its requests' overlaps by sorting their ranges instead of comparing
  every pair (ADR-022 J row 4, slice WS-A12.2). A family whose members each hold one slot of one
  Array now costs as much a member at 10 000 members as at 2 000 (`family_costs --only parks`: a
  park 1.3 µs a member at 10 000 against 81.3 before, 1.0 at 2 000 against 16.0; a denial 9.9
  against 57.3). Each holder's list of grants is reserved by the grants it takes and leaves with
  its last one, where M4 reserved a plan's length for every holder and kept every list. Verdicts
  are unchanged.
- The levers 0.1.0's known limits left to M8 for G.5's 10 µs bodies inside one transaction — the
  operation's supply of drivers, the members' wait for their turn, lock-free claims — were built
  and measured by slice WS-A12.1 and none is kept: none moves the row beyond its spread (5.74× on
  15 workers against the owner's 8×), and the forms that start every position as it becomes ready
  make the family's serial establishment dearer. The runtime is unchanged and the row's check stays
  at least 5× (D40).
- The owner's 8× target for G.5's 10 µs bodies inside one transaction is closed for 0.2 (roadmap
  decision D46, 2026-10-30): the row's check stays at least 5× in the cold shape on the release
  machine, and the establishment's shared structures, which bound the row, are work for after M8.
- `manytalk inspect <image>` takes about 0.3 s in a debug build where it took 12 s, its output
  unchanged (slice WS-E9.1, ADR-022 J row 7): the primitive names the image uses are read with
  each method dictionary once, where every selector was looked up again through the symbol table,
  and the binary's primitive registry is built once rather than once a name.
- Retired region tags are issued again once a full collection proves that no live object carries
  them (ADR-022 J row 5, slice WS-A12.3; ADR-018 G.3's open question 6): while a retired tag awaits
  a proof, a collection notes the tag of every object it keeps in a census over the issued range,
  and inside its round the authority tables free the retired tags none carries, every authority
  cache flushed; a free tag goes to the next region, registration, lease or worker's batch, with a
  fresh record, before the lineage's high-water mark grows. A tag a live object carries — a
  retained alias's — stays retired, so the alias keeps failing with `OwnershipError`. The tag
  budget's limit, 2³² − 3, now bounds the tags held at once: 0.1.0's known limit, a lineage spent
  after about an hour and a quarter of allocating callbacks on 15 workers, becomes the interval
  between two full collections such a workload may not exceed — about 1.3 hours, where it collects
  about every half second (ten operations of 100 000 such callbacks collect twice, and their
  censuses return 57 % of the tags they spent). A collection's pause over live heaps of 10 MB to
  1 GB is unchanged; where a census returns tags it adds about 0.2 ms to a collection of
  allocating futures on 1 and 15 workers and nothing measurable elsewhere. `RuntimeDiagnostics
  tagBudget` answers a fifth field, `reissued`, the tags the session's collections returned, and
  its `issued` counts a reissued tag at each issue. The image format and the runtime layout are
  unchanged.
- The release gate admits M8's release (ADR-022 K.4, M; slice WS-D8.2): its step 1b runs the
  stage-7 gate on step 1's results, step 3 runs the statement's tests with and without `--level0`
  under both executors, step 4 runs the durable sessions' four browser legs of slice WS-E9.0, and
  step 8 expects the release's version, 0.2.0 whether or not the flag is kept (the owner's
  decision D47), of `Cargo.toml`, `manytalk --version` and the CHANGELOG — failing until round 3
  sets it, as the gate intends.
- Weak references are weak (ADR-023's second step, W2; slice WS-W2.1, its first part): a
  `WeakArray` — now of `#type : #weak` — and the `WeakIdentitySet` over it lose an entry nothing
  else reaches at a collection, its slot reading `nil` from then on. The collector decides each weak
  object's treatment at every collection by the region it lives in: in a process's or an actor's
  own storage an entry nothing else reaches is cleared; in region 0 (class-side state, globals) and
  in shared regions, in storage a borrow or a grant lends (a lease's fresh storage included) and
  while the owner is inside `Transaction atomic:`, every entry is held for that collection, so that
  no transaction, borrower or reader of shared storage sees an entry vanish under it; the runtime's
  own tables lose every unreached entry as before. Code written against the contract of the first
  step needs no change: when, and whether, a collection clears an entry was never promised.
  `Ephemeron` and `WeakIdentityKeyDictionary` keep their entries strongly until the heap gets
  ephemerons (slice WS-W2.2). Reflection cannot place a value in a weak slot either: `basicAt:put:`
  on a weak object refuses every value but `nil` with `InvalidArgument`, decided by the object's
  header, not by `isValue` (the owner's decision D47). **Runtime layout version 10**
  (`manytalk version` prints `runtime layout 10`): images of layout 9 are refused by `manytalk
  verify` and rebuilt with `manytalk build`, and since `run`, `test` and `serve` load an image
  without comparing the layout, a server's binary is swapped only with a fresh image. Image format 1
  and bytecode 2 are unchanged. Against 0.1.x's collector: a collection's pause over live heaps of
  10 MB to 1 GB stays within 1.6 % either way, the in-process root-set bench reads 0.3 to 1.9 %
  (at most 0.11 ms) slower, and the dispatch-bound loop, `at:put:` among its sends, is unchanged.
- Ephemerons clear (ADR-023's second step, W2; slice WS-W2.2, its second part): an `Ephemeron`
  — now of `#type : #ephemeron`, the heap's format kind 5 — keeps its value part only while its key
  is reached from somewhere other than ephemerons' value parts, and a collection that finds nothing
  else reaching the key clears key and value part together, so a value that refers back to its own
  key no longer keeps it; a chain of ephemerons, each value reaching the next key, lives exactly as
  long as its first key. The `WeakIdentityKeyDictionary` over them loses an entry whose key nothing
  else reaches, its value with it. The same strong holds as for weak slots apply: region 0 and
  shared regions, lent storage, an owner inside `Transaction atomic:`. The collector's fixpoint
  defers an ephemeron whose key it has not reached yet and releases it when it reaches the key, each
  at most once, so a chain costs what independent keys cost. Reflection cannot place a value as a
  key: `instVarAt: 1 put:` on an ephemeron refuses every value but `nil` with `InvalidArgument`,
  decided by the object's header (the owner's decision D47), and so does `Ephemeron key:value:`,
  which stores through it. The runtime layout version stays **10**, but an image built before this
  change holds `Ephemeron` of the pointers format: rebuild it with `manytalk build`. A collection
  over 10⁴ to 10⁵ ephemerons — in a chain, each value part the next key, or in a fan — pauses at
  most 1.53 times as long as over the same pairs held strongly, linear in the pairs; a heap without
  ephemerons collects no slower, and the dispatch-bound loop is unchanged.
- The runtime's own structures are weak (ADR-023's W2, its last part; slice WS-W2.3). **The symbol
  table** keeps a Symbol only while something else uses it — a method, a class, a binding, any
  object, the runtime's own known selectors —: a collection drops the others and closes the table
  up in its order, so a long session that interns names without end no longer keeps them all, and
  an image carries only the Symbols its objects use. Interning stays unobservable: a name interned
  again answers a Symbol `==` to every Symbol of that name, with the same hash. A full table now
  grows by a copy made and installed under the symbol lock at once, so that no collection between
  the two can lose an insertion. **Idle actors nothing reaches are reclaimed**: an actor past its
  init turn, with no turn running, nothing in its mailbox and no message still being done with,
  whose reference only its own state reaches — no other object, process, message, root or
  `ActorControl` —, is passed to `#terminated` by the next collection and its record freed, as if
  it had been closed; nothing is sent to it, a weak structure that held its reference is cleared,
  and an actor something still reaches lives on however long it is idle. A busy actor stays, and
  so do two actors deadlocked in a request cycle. A spawn that finds the actor table full collects
  once before it signals `ResourceExhausted`. So a long `serve` no longer keeps the idle actors its
  evaluations dropped, and **`manytalk test` no longer closes the idle actors each test leaves**
  (the owner's decision D47): a collection reclaims those nothing reaches, as outside the runner
  — the runner collects between two tests once sixteen have accumulated, so that no test's
  footprint checks see an earlier test's actors go —, and what the runner keeps about a test's
  actors it keeps by serial, pid and text.
  `RuntimeDiagnostics weakReferences` now counts the Symbols dropped and the actors collected, the
  latter also among `actorCounts`' reclaimed. Against the tree before the slice: the stage-3 soak
  over 200 seeds runs 5.5 % longer — two thirds of it the slice's two new interning tests, 1.6 %
  the runner's collections — with at most 22 actor records at once instead of 7; each collection
  pays 0.03 to 0.3 ms for the symbol table's pass (within 0.5 % from 100 MB of live heap up); the
  suite's time stays within 1.1 %.
- The documents of the release (slice WS-H2.2; ADR-022 L.4–L.6, M as the owner's decision D47
  amends it): `docs/conformance.md`'s statement is ManyTalk 0.2's — the reference language in every
  execution without `--level0`, restricted Level 0 behind it, broader Level 0 left out, weak
  references part of the reference language, the tag budget's horizon as the census leaves it —,
  under the heading "The staged-conformance statement of ManyTalk 0.2" (`tools/spec_matrix.py`
  reads it); the README points to it with restricted Level 0's measured gain and what gains nothing,
  the flag-off baseline and the flag's sections, and names the archive `manytalk-0.2.0-…` with
  runtime layout 10; `docs/getting-started.md` gains "Restricted Level 0" (section 11) and "What
  0.2 leaves out" (12), the durable browser sessions, the Implementors and Senders and weak
  references; `SECURITY.md` supports 0.2.x alone (the owner's decision D45), says that
  `serve --level0` grants nothing, names the new diagnostics and lifecycle operations and states
  that an idle actor nothing reaches is reclaimed; `CONTRIBUTING.md` names the stage-7 gate and
  the measuring rules; `docs/architecture.md` gains weak references beside the collector and the
  web tools' M8 operations, `docs/web-tools.md`, `docs/development.md`, the glossary,
  `docs/compatibility-plan.md`, `corpus/README.md` and `corpus/PRIMITIVES.md` follow round 2's
  slices.
- Under `--level0`, restricted Level 0's own penalties are lower (slice WS-L1.5, four levers
  measured alone and together; ADR-022 C.1, D.5, H.2):
  - a candidate send refused for its receiver or an argument teaches the method's predictor
    record, as a drop does, so a receiver that is never admissible stops costing a candidacy test
    at every send (the suite's refusals −88 %);
  - an accepted attempt's slot is freed at its acceptance, not when its frame returns, so a loop
    in a long-lived frame keeps speculating (a doit's own loop of four 470 µs sends on 15
    workers: 2.34× where it ran 1.01×);
  - a drop or a refusal backs a method off with a cap of 2 (`LEVEL0_DROP_BACKOFF_MAX`), suppressing
    it for good after three lessons, while zero-overlap lessons keep 10;
  - the predictor's floor measures an attempt's own run, its wake left out, against 5 µs
    (`LEVEL0_RUN_FLOOR_NS`): the four-way kernel of 10 µs bodies runs 1.46–1.51× faster on 15
    workers where it ran 1.00×, the eight-way 1.94× where it ran 1.87×.

  The 100 µs kernels, the idle rows (all within 2 %), thrash (within 1.00×, suppressed after 3
  drops instead of 11) and the flag-off checks (10.07×, 8.99×, 5.59×) hold. The corpus's tests
  under the flag cost what they cost before (0.999×): that cost does not sit in refusals (ADR-022
  "Implementation notes of slice L1.5"). Without the flag nothing changes.
- Three walks of the image sort only the classes they keep, not every class first (slice WS-C9.1,
  the corpus reviewed for restricted Level 0 by the owner's decision D48): `BoundaryRules class >>
  tableFromImage` keeps the classes that declare a boundary operation, `Recompiler class >>
  packageGroupsOfImage` and `classesOf:` sort each package's group as before, and
  `ClassDefinitionTest`'s own-header tests select their group first. The answers are the same —
  `Smalltalk allClasses` is `Object withAllSubclasses` sorted by a stable sort — and three tests
  compare them with the old computation. Over the tests both trees pass (parallel executor,
  medians of 5), the corpus runs 4.2 % faster without the flag and 6.4 % faster with it, the
  fixpoint's `RecompilerTest` 31 % faster without it, and the flag's cost on the suite falls from
  10.6 % to 7.9 %: under `--level0` an attempt of these methods sorted every class and then met a
  guard, throwing the sort away. The idle rows, the kernels, the soak's selection and the flag-off
  checks (9.65×, 8.94×, 5.84×) hold. The review's findings — where the flag's cost sits, method by
  method — are in ADR-022's notes of slice C9.1, with prototypes measured for the owner's question:
  a hint pragma on 60 methods takes 1.7 % off the suite under the flag, a summary that counts sends
  to `self` as receiver reads 3.0 %, a predictor that keeps its lessons across code modifications
  and shares them among workers 4.1 % (13 % of the soak's selection), and three primitive columns
  nothing. The recommendation, the runtime's levers rather than a language mechanism, is the
  owner's decision D51.
- Under `--level0`, a method that sends to `self`, passes `self` on or answers it from a block
  speculates only on an immediate, a value or other read-only object, or a class (slice WS-L1.6, the
  owner's decision D51; ADR-022 B.3, C.1). A push of `self` clears the candidacy summary's
  `NO_RECEIVER_READ`, except the method's own `^ self`. An ordinary receiver is refused at
  candidacy, which the predictor learns from, where an attempt was dropped at its first read or ran
  its whole body guarded while the caller waited. The corpus's tests under the flag run 3.4 % faster
  with the parallel executor and 0.7 % with the reference one, the soak's selection 7.0 %; the
  reference run's attempts fall from 89 227 to 69 845 and its drops from 18 777 to 6 942. The
  kernels, the idle rows, thrash, the long loop and the flag-off checks (10.03×, 9.13×, 5.67×) hold
  (ADR-022 "Implementation notes of slice L1.6"). Without the flag nothing changes.

### Fixed

- Two Windows findings of the release gate's rehearsal (slice WS-N2.1): the browser check's legs
  that shoot a tab another tab covers timed out under headless Edge, which draws no frame for such
  a tab — on Windows the tab now comes to the front before its screenshot —; and
  `tools/proctree.py` handed a relative program missing under a command's directory to
  `CreateProcess`, which looks it up in the parent's directory instead — it now stays a path under
  the command's directory, as POSIX resolves it. On Windows, too, a close does not wake a write
  blocked on a peer that stopped reading: the write ends at its own send timeout, at most 30 s,
  which a test now pins and `mt_net::pool`'s documentation states (ADR-024 B.12).
- The in-image compiler took time quadratic in the length of a literal holding a non-ASCII
  character (since M7): `Parser` unquoted a string's or a quoted symbol's decoded text and dropped
  a symbol's hashes by index (`copyFrom:to:`, `includesSubstring:`, `do:`), and `CodeGenerator`
  concatenated a literal into its sharing key with `,`, where a non-ASCII `String` indexes its
  characters in linear time. The values are now decoded once from the scanner's UTF-8 bytes and the
  keys written into a `StringBuilder`, in time linear in the literal's length whatever its
  characters; the values are byte for byte the same, and the fixpoint finds 0 differences. A 64 KB
  string literal beginning with é parses in 53 ms where it took 2.3 s, `WebAssets` in 0.25 s where
  it took 1.8 s, `CorpusParseTest >> testParsesClassGroup16` in 0.6 s where it took 2.2 s (ADR-022
  "Implementation notes of slice B8.2").
- Under `--level0`, a candidate send that finds its process's attempt table full now runs inline at
  once, before the operands' checks, the authority's verdict and the scheduler's slot lookup. The
  table fills when a loop's own frame keeps its eight resolved slots until it returns. On that path
  a send costs about 60 ns where it took 86 (the idle full-table row +1.37 % under the flag where it
  was +3.03 %, WS-P2.2's measurement), and nothing else moves. The predictor's floor is 15 µs where
  it was 30 (WS-P2.2's Holds 6 and 7): the eight-way kernel of 10 µs bodies runs 1.86× faster with
  the flag on 15 workers where it ran 1.01× (slice WS-L1.4; ADR-022 "Implementation notes of slice
  L1.4"). Without the flag nothing changes.
- The boot planner refused a third direct subclass of `Object`, but not a second class without a
  superclass (since M7): a class declared `#superclass : nil` planned at depth 0, a root beside
  `Object` that `Smalltalk allClasses` and every walk from `Object` missed. In a corpus that defines
  `Object`, every other class without a superclass is now refused as the third subclass is:
  `manytalk build`, `manytalk lint` and the corpus test fail, naming the class and what to declare
  instead (Foundation §1; ADR-021 F.7). At run time `Behavior primDefine:` and `PackageManager`
  already refused one before effect, which a test of `manytalk run` now guards. Nothing in the
  corpus declared one, and the image is byte for byte the same (slice WS-K10; ADR-022
  "Implementation notes of slice K10").

## [0.1.0] - 2026-10-28

ManyTalk 0.1, the first outcome of the mission statement — a Smalltalk image corpus and a VM for
macOS on Apple Silicon: the reference language of the Foundation Specification, stages 1 to 6 under
both executors, Level 0 disabled. Built with rustc 1.99.1 (58cf8f9c3 2026-10-13); the archive
`manytalk-0.1.0-macos-arm64.tar.gz` holds `manytalk`, `kernel.mtimage`, `corpus/`, `spec/` and the
documents, its SHA-256 beside it.

### Added

- **M0 Foundation (2026-10-17).** The repository: the specification under `spec/`, the documentation
  set, a Cargo workspace of 17 crates (Rust 1.99, edition 2024), the conformance matrix generated
  from the specification, `scripts/check.sh`, the MIT license; ADR-001 to ADR-008 with the evidence
  of four spikes — lazy side-table object IDs, the access barrier's per-operation cache, native
  continuation frames, a commit clock that ordinary shared writes do not tick —; `mt-syntax` parsing
  all 138 076 methods of the Pharo 12 sources with no false rejection.
- **M1 Executable reference core (2026-10-17), stage 1.** `manytalk build`, `inspect`, `verify`,
  `run --eval`, `test` and `serve`: the Tonel corpus compiled by the Rust compiler, lowered and
  booted by `Smalltalk bootstrap` in the image (ADR-009's first two phases), two builds of the same
  sources byte-identical; the object header, object IDs and identity hashes; values with
  descriptors and equality domains; process-owned regions behind the access barrier; the
  interpreter with closures, capture manifests and safe callables; the kernel corpus, every class
  commented; the in-image web server with a token-gated page, the workspace, the transcript and
  the view-only system browser (bytecode version 2); every stage-1 row passing.
- **M2 Scheduler and independent concurrency (2026-10-18), stage 2.** A seeded reference executor
  with checkpoints and schedule scripts, and a parallel executor running N workers over one shared
  heap (ADR-011, ADR-015); futures, tasks with cancellation and priority, pools, shared storage,
  transfer endpoints and failure publication; immutable temporaries (`| var x |` for a cell), one
  `under:` plan per operation and sealed class-side state (ADR-012 to ADR-014), with `manytalk
  convert` and `manytalk lint`; one task per web connection and the processes tool; every stage-1
  and stage-2 row passing under both executors, with a 1000-seed soak.
- **M3 Actors (2026-10-18), stage 3.** Actors with a home region and turn authority (ADR-017):
  one-way messages and requests run as turns in acceptance order, with non-reentrant exclusion
  across waits; bounded mailboxes with rejecting or waiting admission; transfer envelopes accepted
  all or none; the lifecycle of §15.7; wait-chain diagnostics with cycles; idle actors saved in the
  image; the `Transcript`, `SystemChangeNotifier` and the web listener as actors, with a clean
  server stop and an actor inspector; reference-free values and declarative export projections
  (ADR-016 §2–3); runtime layout version 3; every stage-1 to stage-3 row passing under both
  executors, with a 1000-seed soak.
- **M4 Structured execution (2026-10-19), stage 4.** Grants and borrows (§4.15–4.16), allocation
  leases with redelegation, one quota per lease tree and temporary footprints (§4.21–4.23); task
  scopes, parallel collections, reductions and transfer collections, each taking its plan with one
  `under:` keyword and accepted all or none over the full admission ledger, with bounded aggregates
  and the fault-injection rows of §27.6.10 (ADR-018); after the Foundation's revisions of
  2026-10-19, default allocation leases, scoped results observed per fork, the cancelled-producer
  condition, compile-time boundary-capture warnings and default-bounded mailboxes; terminated
  actors' records reclaimed; cheaper children (10 µs callbacks of one `parallelCollect:` 10.2× on
  15 workers); structured work inside actor turns; the region and lease inspector; the §33.6
  examples of stage 4; runtime layout versions 4 to 6; every stage-1 to stage-4 row passing under
  both executors, with a 1000-seed soak.
- **M5 Transactions (2026-10-21), stage 5.** `Transaction atomic:` with its abort boundary —
  owner-only state rolled back through an undo log, execution state restored, internal retry with
  backoff, `afterCommit:`, code changes dooming attempts —; TL2 over every shared location with
  strong isolation and one commit clock ticked by writing commits; failure export across the
  boundary (typed reconstruction, `TransactionFailure`, a reserved failure under exhaustion) and
  §18.1's rule for warnings and notifications; the effect gate; `AccessSuspended`, `awaitAt:` and
  waits on transaction-local grants; shared regions of ordinary objects; the provisional-attempts
  view; the §33.6 examples 16–19 (ADR-019, runtime layout version 7); every stage-1 to stage-5 row
  passing under both executors, with a 1000-seed soak.
- **M6 Closed parallel transactions (2026-10-23), stage 6.** `Transaction atomicNested:`;
  `parallelCollect:`, `parallelDo:` and the reductions inside a transaction, their invocations
  closed child transactions — members of a family established in logical order, each with a
  witness of the reads and authority verdicts its evaluation depends on —, later members running
  ahead of their turn as candidates within the speculation window (`--speculation-window`, 16 by
  default); whole-outer-attempt retry; failures across child boundaries; plans' borrows and
  allocation leases inside transactions as transaction-local grants; families in the
  provisional-attempts view; the §33.6 examples 4, 15 and 24–26; a `stateright` model check of
  the family protocol (ADR-020); 100 µs bodies inside one transaction 7.95× on 15 workers, the
  owner's target; every stage-1 to stage-6 row passing under both executors, with a 1000-seed
  soak.
- **M7 First outcome: ManyTalk 0.1 for macOS (2026-10-28).** Designed in ADR-021 and
  decided by the owner (D37), built in three rounds:
  - *The vocabulary* (slice M7.0): version `0.1.0`; `manytalk --version` naming the image format,
    bytecode and runtime layout versions; runtime layout version 8, the class-side declarations
    record holding `{ name. form }` pairs.
  - *The in-image compiler* (WS-B6): `Kernel-Compiler`, the Rust compiler's front end, back end
    and verifier mirrored in ManyTalk — `Scanner`, `Parser`, `ClassDefinitionReader`,
    `ScopeAnalyser`, `BindingRules`, `CodeGenerator`, `BytecodeVerifier`, `MethodCompiler` —, its
    models assembled by `compiledMethodAssemble` under the Rust verifier; the bootstrap fixpoint,
    `manytalk verify --fixpoint`: every method of the corpus recompiled in the image to the
    bytecode `build` installed, 0 differences, each package's methods compiled by one
    `parallelCollect:`; the browser's saves compiled in the image.
  - *The class-side forms and the package records* (WS-B7): `local`, `dynamic` and `once` before
    a class-side variable's name, shortcuts compiled to the bytecode of their standard form — a
    constant holding a `ProcessLocal`, a `DynamicBinding` or a `WriteOnce` —; `Smalltalk
    packages`; the boot planner refusing a third root of `Object`.
  - *The runtime* (WS-A11): the class-definition primitives — a class of any kind defined at run
    time, sealed and bound last, its forms' facilities built into region 0 —; methods and subclasses
    read in one published version; `objectId`, `ownerOf:`, the collection and tag-budget counters;
    closed children toward M4 parity (WS-A11.2) — a family member's hand-in establishes its own and
    its successors' successes under the family's acceptor's role, the hot shared locks tried before
    they block —, so G.5's 10 µs bodies inside one transaction reach 6.02× on 15 workers (1.90×
    before); the format kind `variableByteAscii`, written when an all-ASCII byte value is completed,
    so that `String >> at:` and `size` take constant time on it (WS-A11.3; runtime layout version
    9); a worker-local batch of reserved subdivision records, so that a structured child's first
    allocation takes no global lock and allocating callbacks scale as compute-only ones do
    (WS-A11.5).
  - *Code modification and the corpus* (WS-C8): the two roots of `Object`, 42 classes re-parented
    under `IdentityObject` or `ValueObject`; `PackageManager`, the one writer of code modification:
    method saves and removals, packages, classes of any kind defined at run time, the §28.6.1
    classifier, new versions with the old class retired and its values kept, class removal;
    `WriteOnce` and `SharedCache`; `manytalk lint`'s checks of class and package comments and of
    where the code-modification primitives are declared.
  - *The web tools* (WS-E8): the editing browser — methods, packages and classes, a header
    classified before it is saved, Create new version, retired classes listed read-only, the Tonel
    export — with change events across tabs and a textarea editor; `manytalk serve --open`, and
    `--sources-dir`, under which every change is written back to the Tonel files through
    `fileWrite`; the object inspector; the collection diagnostics and the leases' regions;
    `server.cancelConnection`; where a debugger would be, a failed evaluation's logical stack and
    callbacks' unhandled errors in the Transcript.
  - *Conformance and the release gate* (WS-D7): the staged-conformance statement in
    `docs/conformance.md` and in the image (`StagedConformance current`), rows `R-21.1-01` to
    `-08` proving its refusals; row `R-1-01`, the two roots; the M7 legs of F-34.3-186 and
    F-34.3-187; `docs_check.py` and `web/embed.py --check` among the gates;
    `scripts/release-gate.sh` — the stage-6 gate, the fixpoint, the statement, the browser checks,
    the baseline, the clean-machine quickstart, `check.sh`, the version and the archive —,
    `scripts/quickstart-check.sh` and `tools/baseline_check.py`.
  - *The baseline* (WS-P1): the §34.4 baseline of every category, `sched_costs` and `gc_costs`
    beside M5's and M6's benches, in `crates/mt-conformance/benches/RESULTS.md`; ADR-021 E.4's
    experiments decided by their rules (WS-P1.2): `#[inline]` on the heap accessors a shared read
    crosses crates for, not thin LTO, the release profile written out in `Cargo.toml`, the barrier's
    caches kept as they are; the two ratified numbers and D38's check of the owner's target row as
    the release gate's regression checks; every category measured again on the release candidate
    (WS-P1.3): G.5's 10 µs bodies 10.17× on 15 workers (at least 8×), 100 µs bodies inside one
    transaction 8.79× (at least 7×), 10 µs bodies inside one transaction 5.68× (at least 5×); and
    re-checked on the release tree (WS-P1.4), the candidate's binaries over an image with WS-K8's
    test and WS-K9's assets, every other category carried over: 10.26×, 8.81× and 5.72×. On a
    second machine, an Apple M3 Ultra (WS-P1.5), a clean installation from GitHub passes the
    quickstart and every step of the release gate but step 5's rerun of D38's row, which reads 4.50×
    on 15 workers there (the ratified rows 11.10× and 11.35×).
  - *Documentation and the release* (WS-H1): `scripts/package.sh` with the archive's smoke test;
    the image found next to the executable and through `$MANYTALK_IMAGE`; the README's quickstart
    as the clean-machine check's input; the release documentation.
  - 1606 SUnit tests, 1562 passing and 44 skipped under each executor, all 1606 passing in the
    fault-injection build; every row of stages 1 to 6 passing under both executors; the release
    gate passing every step over 1000 seeds on the release machine, and on a clean installation
    from GitHub on an Apple M3 Ultra every step but the bench rerun of D38's row, whose check
    binds the release machine (D39).

### Changed

- The Foundation revisions consumed as the owner approved them (see Specification): `==` on a
  value is representation identity and numbers have one total order, NaN above every number;
  structured children allocate under default allocation leases, private allocation is a request
  and redelegation has no depth (D20); a scoped result is observed once its fork has settled
  (D21); observing a cancelled producer signals `ProducerCancelled` instead of cancelling the
  observer (D22); a block sent to a boundary operation that captures a `var` cell without a
  snapshot or `self` of an identity class draws a compile-time warning, and capture refusals name
  the capture and the fix (D27); a mailbox spawned without a capacity holds 1024 messages and
  rejects beyond them (D30); the admission ledger's walks take one step per live record (D31);
  a `Warning` or `Notification` that no handler inside a transaction accepts stays inside it
  (D33).
- The two roots of `Object` (slice WS-C8.0): every class is a subclass of `IdentityObject` or
  `ValueObject`; a class defined at run time under `Object` is refused before effect, and the
  boot planner refuses a third root.
- `Transcript` output is asynchronous, through the `Transcript` service (M3); `manytalk run`
  drains it before the result and `manytalk test` after every test.
- The runtime layout versions 3 to 9 and bytecode version 2: an image is rebuilt from its sources
  by the binary that runs it, and `manytalk --version` names the versions that binary expects.
- The image lookup (slice WS-H1.1): `--image`, `$MANYTALK_IMAGE`, `build/kernel.mtimage` in the
  working directory, then `kernel.mtimage` next to the executable, before an image is built from
  `corpus/`.
- The default speculation window is 16 (M6): members inside a transaction run ahead of their
  turn.

### Removed

- The parallel sequential fold `parallelFold:initial:` and its `under:` form (D26): a fold whose
  every step depends on its predecessor's result is `inject:into:`.
- The redelegation depth with its protocol (D20), and the programming-model examples 13, 27 and
  28; their matrix rows keep the status `withdrawn`.
- The keyword-per-facet plan selectors of the specification's illustrative forms
  (`futureSnapshotting:`, `fork:borrowing:` and their kin): one `under:` plan per operation
  (ADR-013), into which `manytalk lint --fix` rewrites them.
- `transcriptTake` (M3) and `mt-net`'s unused `allow_remote` parameter: no switch can bind the
  server beyond loopback.
- Not shipped, by the owner's decision (D37, question 6): `diag.workers`, `lifecycle.actors` and
  `lifecycle.closeActor`, for a 0.1.x release.

### Fixed

- `WebSocketFrame` read a client frame of 127 payload bytes as carrying a 64-bit length, ending
  the connection (present since M1; RFC 6455 §5.2).
- M4's quadratic footprint registration: §4.13.4's disjointness test over a sorted index per
  region, 10 000 registrations in about 82 ms where they took 101.6 s (ADR-021 E.4 e).
- A layer's failure export named the attempt instead of the layer as the aborted scope, so a
  value the layer allocated inside a typed payload referred into discarded storage (M6).
- `Json renderString:on:` walked a String with `at:`, O(index) on non-ASCII text, so a package's
  export ran past its step budget (M7).
- `String >> at:` and `size` copied and decoded the whole string at every call, so every
  character loop was quadratic (WS-K2, M4).
- Primitives that read or wrote the application storage they received without the access barrier
  (WS-K1, M3; A4.7); mixed numeric comparisons converted to a Float; `SystemClock sleepMillis:`
  under `manytalk serve` lasting until the server stopped (WS-K3); blocking-service wakes and
  completions that could be lost or kept (WS-K4 to WS-K6); a borrow's return restoring its marks
  outside the tables' lock; allocation chunks appended out of address order; rooting bugs found by
  the collector's stress mode; reconstructed exceptions kept alive for the whole session; races in
  tests of the serve command, actors, mailboxes and scopes.
- `manytalk` panicked when the reader of its output went away (`manytalk inspect … | head`); it now
  exits with status 141, as a shell expects after a broken pipe (WS-K7).
- A method change named by a class that had been removed installed into the retired class; it is
  refused, and a package's classes are read from the global table instead of a walk over every
  subclass of `Object` (WS-K7).
- The archive's README linked `spec/` and `CONTRIBUTING.md`, which the archive lacked: it ships
  both, and the release gate checks the archive's links (WS-K7; ADR-021 G.1).
- The release gate's 1000-seed soak spent about four seconds a seed, over an hour in all, in
  `PackageManagerTest>>testTwoProcessesClassDefinitionsNeverInterleaveInTheManager`: its check
  that one class bears the name sorted every linked class by name (`Smalltalk allClasses`), some
  29 000 after the earlier tests' seeds, since a removed or replaced class stays linked; it counts
  the name among `IdentityObject`'s subclasses, 40 ms a seed there (WS-K8).
- The browser's text panes had grips that resized nothing, the class definition's and the comment's
  among them: a pane that grows with the window takes its share of the space, whatever height a
  grip sets. The class pane's definition and comment now share its height through a divider, the
  *Comment* row between them, which the pointer drags and the arrow keys move (the WAI-ARIA window
  splitter), the tool bar under them staying where it is; the method editor, the export's text and
  the workspace's text, each the one pane at its tool bar, fill their space without a grip (WS-K9).

### Specification

- 2026-10-17: the Foundation Specification, the Companion and the mission statement moved into
  `spec/` unchanged.
- 2026-10-19: an editorial revision and thirteen revisions drafted with the owner and approved by
  them — value identity and the numeric domain (§1.1, §1.2, §1.5, §1.8.4), the forms of global
  and class-side bindings (§4.9.1–4.9.2, D19), default allocation leases and redelegation without
  a depth (§4.3, §4.21–4.22, D20), scoped results observed per child (§10.3, D21), observing a
  cancelled producer (§9.3, §8.8, §4.19.3, D22), suspended and waiting shared-storage access
  (§4.11.4, §4.14.2, D23), synchronous closed child transactions (§18.1, §20.14, D24), no
  parallel sequential fold (§12.2, D26), shared regions of ordinary objects (§4.14.5, D25),
  live-cell policies as extensions (§6.8.5, D28), instrumentation following authority (§3.4.1,
  D29), mailbox capacity and admission outcomes (§15.10 and Companion §3, D30), collection cost
  under parallel execution (§29.1, D31). §34.3 gained F-34.3-189 to F-34.3-228, C-6-017 to
  C-6-019, X-27.6.10-08, R-3.4.1-01 and R-4.22.11-02, and ten rows were withdrawn with the
  redelegation depth.
- 2026-10-20: §18.1 states which exceptions cross an abort boundary (D33); F-34.3-229 and
  F-34.3-230.
- Pending: F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the owner's
  next revision of the Foundation (D35, D36); the row is tested unconditionally.

### Known limits

- **What 0.1 leaves out** (the staged-conformance statement, `docs/conformance.md`), each refused
  before effect with its test: Level 0, restricted and broader (no entry point; `--level0` is a
  usage error; `R-21.1-01`); replay (`--replay` and `--record` are usage errors; `R-21.1-02`);
  public `become:` (it refuses; `R-21.1-03`); unrestricted native integration (the primitive table
  alone, `fileRead` under `--assets-dir` and `fileWrite` under `--sources-dir`; `R-21.1-04`);
  describers (kept as data, never run; `R-21.1-05`); persisted non-quiescent images (only `build`
  saves; `R-21.1-06`); parcels (`manytalk pack` refuses; `R-21.1-07`); a debugger (the
  error-report viewer instead; `R-21.1-08`); platforms other than macOS on Apple Silicon, and
  remote access (loopback only). The eleven rows of stages 7 to 9 stay `missing`.
- The tag budget: an image lineage issues at most 2³² − 3 region tags and reissues none in 0.1.
  Every child process that allocates spends one, so parallel callbacks that each allocate exhaust
  a lineage in about an hour and a quarter on 15 workers (thirteen hours on one), while
  compute-only callbacks and futures spend none, the stage-6 soak about 8 400 a seed (eleven and a
  half days of soaking) and a browser session about 130 a minute (decades); a lineage whose tags
  are spent refuses its next region creation with `ResourceExhausted` before any effect; the census
  and the reissue are M8's (D37, question 10; measured on the release candidate, WS-P1.3, the
  soak's figure on the release tree, WS-P1.4).
- The browser's edits live in the running image unless `manytalk serve --sources-dir` writes them
  to the sources (D37, question 9); a method installed by evaluating code in the workspace is never
  written, and a removal deletes no file.
- Cut to a 0.1.x release (D37, question 6): `diag.workers`, `lifecycle.actors` with
  `lifecycle.closeActor`, the inspector's paging of indexed elements (`inspect.elements`), and
  the browser check's `--cancel` leg.
- A new version of a class with subclasses is refused (D37, question 12); a class defined at run
  time holds only shareable data in its class-side bindings beyond its forms' facilities (ADR-021
  C.8; D37, question 16).
- `manytalk build` builds the image with the Rust compiler; the in-image compiler compiles the
  browser's changes and the fixpoint proves the two agree (D37, question 14), and doits compile on
  the Rust path (question 13).
- The archive is unsigned and not notarised (D37, question 15): the README's Gatekeeper note says
  what to do.
- `SECURITY.md`'s known limits: whoever holds the session token controls the image; an
  authenticated user can spawn tasks and actors until the ledger and the actor table are full;
  an actor spawned from the workspace and never closed stays for the server's lifetime; no TLS.
- The owner's target of M4 parity for closed children (D37, question 3) is not met: G.5's 10 µs
  bodies inside one transaction reach 6.04× on 15 workers against 8× (WS-A11.2, WS-A11.4), 5.68× on
  the release candidate, whose inline loop `#[inline]` made faster (WS-P1.3). By D38 the release
  gate checks that row at at least 5× on the release machine (D39; an Apple M3 Ultra reads it at 4.3
  to 4.9×, the family's serial establishment binding, WS-P1.5, WS-A11.6), and the remaining levers —
  the operation's supply of drivers, the members' wait for their turn, lock-free claims — are M8's.
- An `under:` plan is built in Smalltalk at every establishment, 14 to 263 µs against
  `childCreate`'s 1.7 µs (WS-P1.1); building a literal plan once is M8's.
- A park in a large family costs more as the family grows, 81 to 96 µs at 10 000 members against
  14.5 to 16 µs at 2 000: every access to a lent object walks all its region's grants and the
  object's range grants (WS-P1.2); indexing the range grants by slot is M8's.
