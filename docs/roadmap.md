# Roadmap

Where ManyTalk stands, what comes next and in which order, and what is done. The milestones
followed the specification's own implementation sequence (§34), each stage usable without later
ones; the next rounds follow [the engine plan](engine-plan.md), each started on the administrator's
word. The administrator's decisions are in [decisions.md](decisions.md), each milestone's and
round's design is its ADR ([adr/](adr/README.md)), each release's changes are in the
[CHANGELOG](../CHANGELOG.md), and the project's background is the administrator's
[history](history.md). Until 2026-11-17 this file also held the decision log, now `decisions.md`,
and every milestone's scope, exit criteria and progress, M0 to M9 and the rounds after them; that
text is in the repository's history, `git show v0.4.0:docs/roadmap.md`.

## Where things stand

**ManyTalk 0.6.0** (2026-11-26) is the current release and the one supported series (D45), for
macOS on Apple Silicon and Windows 11 on x86_64, with image format 1, bytecode 2 and runtime
layout 10. It implements the reference language, stages 1 to 6 under both executors, with
restricted Level 0 (stage 7) behind `--level0` and broader Level 0 (stage 8) behind
`--level0=broad`, each off by default. Its collector is
[ADR-032](adr/ADR-032-parallel-copying.md)'s: every collection still stops the world, its copy made
by the stopped workers and the heap's copy threads together, a count-up at every start choosing
how many, and a heap rule keeps pauses near 2.5 % of the time under a ceiling of a quarter of
physical memory; with [ADR-034](adr/ADR-034-sliding-compaction.md)'s sliding compaction
(`--gc-compact auto`, the default) a collection whose copy would not fit under the ceiling compacts
the heap in place instead, so that the ceiling holds a live set up to about 98 % of itself; and
with [ADR-033](adr/ADR-033-zoning.md)'s stage C, the frozen code region, on by default
(`--gc-frozen-code off` its opt-out), the image's code lies at the load in a region no collection
copies or traces, re-formed by `RuntimeDiagnostics collectCodeGarbage`. Its application projects
build an application's packages over the kernel (ADR-035 B), and its MCP commands are a preview
(D136, question 4): `manytalk mcp`, `serve --mcp`, the Claude Code plugin `manytalk` and its guide,
recovery, supervision and several writers on one image, MCP's own release, 0.7.0, following.
What it leaves out, stage 9 among it, is refused
before effect with a test
([the staged-conformance statement](conformance.md)). The [README](../README.md) gives the status
in full and the [CHANGELOG](../CHANGELOG.md) the release's known limits.

## What comes next

Each round starts on the administrator's word, so this is the order, not a start (the engine plan's
section 5; D82, D99).

| Order | Item | Design record | Status | What decides it |
|---|---|---|---|---|
| 1 | Zoning's evidence round (the engine plan's step RZ), then stage C's build (RZB) | [ADR-033](adr/ADR-033-zoning.md), Proposed, its questions decided (D102, D103); stage C's build planned by its amendment of 2026-11-22 (D135), its five questions decided (D136) | stage C released as ManyTalk 0.6.0 (2026-11-26; the release WS-FCH, ADR-033 H.3, D148): zoning's evidence round (WS-Z0 to WS-Z4, 2026-11-18 to 21) — the no-op store site released in 0.5.0 (D101), the counts and the barrier's costs, stage I and stage T prototyped and read on a branch that never merges (D114, D115) — ended in D.5's row "None: the trade stated per sample" for both, and the administrator, shown a third stage's prototype and readings (WS-Z5, WS-Z5r; D133), chose stage C alone (D135): WS-FC1 to WS-FC6 built and each reviewed — the frozen code region in the shipped build with `--gc-frozen-code` and `RuntimeDiagnostics frozenCode`, Windows' arm, the re-form `collectCodeGarbage` folding new code in, the verifiers as gates, the default switched on, the budget look (D138: rung 10's extra collection at 15 workers a known limit, the touch-ahead fixed) —, read on the release machine and on both x86-64 machines (WS-P12.2); stages I and T not built, for now; its known limits in the CHANGELOG's entry; J0 after 0.6.0 | the administrator: zoning's prototypes and build (D114, D135); the build's five questions (D136); the release's content (D148) |
| 2 | Sliding compaction (step RC), beside the zoning round | [ADR-034](adr/ADR-034-sliding-compaction.md), Accepted as built (D129), its questions decided (D104) | released as ManyTalk 0.5.0 (2026-11-21; the release WS-RCH, ADR-034 F.3): WS-RC0 to WS-RC4 built and each reviewed — the roots' two visits, the heap verifier and the layout oracle, the compaction, `--gc-compact auto` the default with its bound C′ from the start (D113, D116), `collectGarbageCompacting` (D117), Windows' reservation arm and its commit charge within the ceiling (D124 to D126) —, read on the release machine (WS-P10.1) and on both x86-64 machines (WS-P10.2), D118's findings answered; its known limits in the CHANGELOG's entry | built whatever zoning's outcome (D102); released by the gates on both machines |
| beside 1 and 2 | Claude Code sessions with a running image, for application development (MCP in the image, application projects, the plugin `manytalk` with its skills and a guide) | [ADR-035](adr/ADR-035-claude-code-mcp.md), Proposed, its questions decided (D119; section J, recovery, D122) | main's MCP commands released in ManyTalk 0.6.0 as a preview (D136, question 4; D148), MCP's own release 0.7.0 next; decided 2026-11-19; first WS-AP1 (application projects) after WS-E10.2, then WS-MC1a to WS-MC4, WS-CC1 and WS-CC2, WS-RJ1 and WS-RJ2 (recovery, D122), about XL. WS-AP1 and WS-MC1a (the endpoint in the corpus) done and released in 0.5.0; WS-MC1b (`manytalk mcp`, its stdio host; D127), WS-MC2 (tests in the running image), WS-MC3 and WS-MC3b (Streamable HTTP) done, with WS-K38 (`SIGHUP`, D139); the administrator's Claude Code sessions of WS-MC1b and WS-MC3 prepared; WS-CC1 (the plugin `manytalk` in `claude-code/`: its six skills, `tools/plugin_check.py` in `scripts/check.sh`, the evals prepared for the administrator's runs; [Claude Code](claude-code.md)) done; WS-CC2 (the guide, [Developing applications with Claude Code](claude-code.md); its Claude Code steps for the administrator's walk-through, its Windows half walked through in WS-MC4's visit) done; WS-RJ1 (recovery: snapshots, the change journal, `checkpoint`, replay and the rewind, with the plugin's hooks) done (2026-11-24); WS-RJ2 (supervision: `manytalk mcp` as a supervisor, `serve --project --mcp` holding its port and tokens across a restart) built on the Mac (2026-11-24), its Windows half run in WS-MC4's visit (2026-11-25; the journal's ACL outside the profile left for a later visit); the project lock to be replaced by change notification among several writers (D139 (3)): section K (WS-MV0, 2026-11-24), Claude Code and several browser tabs on one image with a dependency registry (notices in every reply with a gate, pushed by an opt-in MCP task where Claude Code serves them), the user's approval by elicitation, a second process read-only, decided as recommended (D140); WS-MV1 (the change stream, the code-modification primitives announcing, the registry) and WS-MV2 (the browser: its views registering, the compare view, the bases, the Changes view, Follow, the marks, the activity) built (2026-11-24), WS-MV3 (Claude Code: the gate, notices, elicitation) built, WS-MV3b (its review's gaps closed and the approval in the browser page, D142; the image's own code another writer's and what the guards guard against, D143) built (2026-11-24), WS-MV6 (the second review's audit: plain data at the boundaries of the privileged processes, hardened as far as its readings show is worth it, D143) after it; WS-MV5 (two processes and files on disk, K.7, K.8: the compare before every write, the poll feeding the registry with changes of the writer `disk`, `adopt_changes` on the user's approval and the browser's Load from disk…, the lock a marker under every `--project` and a second process read-only) built (2026-11-24); a read-only process taking writing over when the writer ends built by WS-MV10 (2026-11-27), a package's record taken in from disk built since by WS-K45 (2026-11-27, with the browser's Edit package…); WS-MV7 (the writer is the Claude Code session, D144, and a grant for one session, D145) built (2026-11-25), a fixed writer name for all of one's sessions (the plugin's `writer` option, `ClaudeMCP` by default) built by WS-MV8 (D146, 2026-11-25); WS-CC3 (`manytalk mcp --open` and the plugin's `browser` option, a checkout's binary finding its corpus, the hooks for an entry of one's own) built (2026-11-25), its Claude Code steps for the administrator's session; WS-MC4's Windows visit gains the console handler `SetConsoleCtrlHandler` (D139 (2)) | a minor release of its own; the administrator's Claude Code for two sessions and Windows machine for about two hours |
| 3 | Waiting workers beside the copy | ADR-032 B.3, B.4 | read on the x86-64 machines, not looked into; nothing built | the administrator's word, any look bounded (D75) |
| 4 | The JIT compiler, steps J0 to J5 (stream J) | [the engine plan](engine-plan.md), section 6; J0 writes its ADR | not started; after RZ, RZB if built, and RC | J0's questions to the administrator and its go/no-go; J5's go/no-go for the default |
| 5 | The tuning after both | the engine plan, section 4 | not started | readings after the collector and the JIT (D82) |
| 6 | Level 0 inside transactions | ADR-028 M rows 1d and 2 | not started; after the JIT's first release | whether it pays, which depends on the floor |
| 7 | The Level 0 levers' re-measurement | [ADR-029](adr/ADR-029-level0-levers.md) | deferred (D79, D81); after the JIT's first release | a larger corpus, the calibration fixed first |
| 8 | M10 Extensions (stage 9) | none yet | not started; after the JIT's first release | its design round |
| any time | Windows' processor groups | ADR-028 M row 3b; [ADR-024](adr/ADR-024-windows-version.md)'s section "Windows' processor groups for the workers" | done 2026-11-20 (slice WS-N5; the administrator's decision D123): the default 63 and Windows' own placement at every count; the spread in the measuring build `worker-groups` alone | — |

### Stream R's remainder (items 1 to 3)

Zoning and sliding compaction come before the JIT's design round J0 (D99; ADR-034 F.2).

- **Zoning** ([ADR-033](adr/ADR-033-zoning.md) F): a young zone with tenuring and an old zone the
  image seeds, measured before the JIT because any decision on the collector affects it (D99).
  WS-Z0 ships the store site as a no-op with a test in `scripts/check.sh` that no store bypasses
  it, the contract J0 compiles (D101); WS-Z1 counts in measuring builds and WS-Z2 reads the barrier
  spike's rows on arm64 and x86-64; the administrator then decides, on the break-evens in MiB copied
  with no threshold fixed beforehand (D102), whether the image zone and tenuring are prototyped on a
  branch (WS-Z3a, WS-Z3b, WS-Z3r); WS-Z4 states the outcome per sample, with each zone's and
  barrier's effect on §34.4's baseline against the reference executor (D100). The administrator
  decided stage C alone, the frozen code region (D135), whose build ADR-033's amendment planned
  (RZB, WS-FC1 to WS-FC6, WS-P12.1, WS-P12.2) and released as ManyTalk 0.6.0 (WS-FCH); stages I
  and T are not built, for now.
- **Sliding compaction** ([ADR-034](adr/ADR-034-sliding-compaction.md) F): built whatever zoning's
  outcome, since the memory constraints of real applications are not known (D102). Its slices:
  WS-RC0 the roots' two visits and the heap verifier, WS-RC1 the compaction, WS-RC2 when it runs
  and its memory, WS-RC3 Windows' reservation arm on the administrator's Windows machine, the
  readings WS-P10.1 on the release machine and WS-P10.2 on both x86-64 machines, WS-RC4 the commit
  charge on Windows, and the release WS-RCH, a minor version (F.3): ManyTalk 0.5.0. Objects move
  only in a stop and no barrier is added; J0 takes the roots' two visits as an input.
- **Waiting workers beside the copy.** On the administrator's Linux machine a collection with 127 −
  k workers waiting beside k copy threads paused 11 to 46 % longer than with none, on the
  administrator's Windows machine 0 to 13 % at 63 workers (ADR-032's notes of WS-P9.2). A reading:
  nothing is built for it, and nothing ships for Linux.

Settled or parked: the count-up's choice on large heaps stays as it is, `--gc-threads` with the
cores less one the advice from about half a GiB live (D108, D109; the probe of more threads stays
in the measuring build `count-up-knobs`); the concurrent collector (ADR-030, ADR-030A; the engine
plan's steps R1 to R4) is parked, to be reopened if heaps grow well beyond the counted ones or the
numbers tighten (D93).

### The JIT compiler (item 4)

J0, the design round, measures where the time goes (WS-P7.4's samples put the average plain step
at about 23 ns on the release machine, its division among dispatch, sends, barriers, primitives
and allocation unmeasured), builds a spike on the release machine and puts the administrator its
questions: the code generator (a library would be a dependency decision), whether the JIT is ever on
by default, which modes it must cover before a release, whether M10 interleaves, and executable
memory while the archives are unsigned. Then J1, `Plain` on arm64 behind a flag, off by default,
the reference executor staying the interpreter and the oracle; J2 Windows x86-64; J3 compiled code
inside transactions; J4 the Level 0 modes, or the decision to leave attempts interpreted; J5 the
default's go/no-go, §34.4's baseline re-read, and the release. Its constraints are the engine
plan's section 3.

### The tuning and the rounds after the JIT (items 5 to 8)

- **The tuning** reads once both exist (D82): the idle costs (`--level0`'s +3.29 % in 0.4.0
  against ADR-022 G.5's 2 %, no longer a condition of a release), WS-P7.2's reverted fix, D60's
  optimisations (the stack band left out), LTO's rows (fat LTO for the Windows build alone, and
  what LTO did to the release machine's transaction rows; ADR-028 M rows 4a to 4c) and the
  interpreter-scheduling transients (ADR-029 K row 11).
- **Level 0 inside transactions**: speculation inside transactions, with the finer recovery of
  closed children behind whole-outer-attempt retry; it adds a mode.
- **The Level 0 levers**: deferred references in heap slots, borrowed read-only storage, owned
  reads under validation, cluster-aware helpers and adaptive precision, studied and not built
  (D81), to be re-measured on a larger corpus, the study's calibration fixed first (D79).
- **M10 Extensions**: replay (§32, including deterministic service completions in reference mode,
  ADR-011), broader native integration, public `become:`, parcels loaded as transfer units
  (§4.17–4.20) with the compatibility parcel ([compatibility-plan.md](compatibility-plan.md)),
  persisted non-quiescent images, a Linux VM, debugger edit and restart. Its parcels supply the
  larger corpus the levers want; the collector's rounds and J0 take its features as obligations.

### Smaller items

Recorded in the documents, each for the stream that next works there:

- an index of the method cache independent of addresses, where today's is direct-mapped by the
  selector's address (ADR-032's notes of WS-R1P.1; ADR-026 B.5's simulations compared address- and
  hash-indexed caches); with 0.6.0's image and the frozen code region two selectors of the `Plain`
  guard loop share a slot, about 14 % of its time (D152; ADR-033's notes of WS-PL1);
- on macOS `calloc` clears a freed block it reuses in full, so a heap made after another was
  dropped clears two of the allocator's zeroed blocks whole: the class table's 40 MiB as it is made
  (a second default heap 42.7 MiB resident, made in 1.7 ms) and, where heaps compact, the side
  tables' about 46 MiB at its first compaction; the semispaces' 4.1 GiB went with D130, and
  mappings for these tables would widen it (ADR-032's notes of WS-K30 and WS-K37).

## Open questions for the administrator

- None is open in the decision queue: its thirteen items are decided
  ([decisions.md](decisions.md), "The decision queue").
- Which round starts next: each item above starts on the administrator's word.
- F-34.3-194's reference to "§3.1 item 3", which does not exist, waits for the administrator's next
  revision of the Foundation (D35, D36); the row is tested unconditionally.
- The decisions the items name come with their rounds: zoning's prototypes and its build (ADR-033
  F), J0's questions and go/no-go.

## Done

Each row's detail is in its design records, its release's CHANGELOG entry (compressed as releases
age, in full in the release's tag) and `git show v0.4.0:docs/roadmap.md`.

| Milestone or round | Release | Done | Design records | What it brought |
|---|---|---|---|---|
| M0 Foundation | — | 2026-10-17 | ADR-001 to ADR-008 | the repository, the specification, the workspace, the conformance matrix and four spikes |
| M1 Executable reference core (stage 1) | — | 2026-10-17 | ADR-009, ADR-010 | the corpus compiled into an image, the interpreter, process-owned regions, the web tools |
| M2 Scheduler and independent concurrency (stage 2) | — | 2026-10-18 | ADR-011 to ADR-015 | the reference and parallel executors, futures, tasks, shared storage; immutable temporaries, `under:` plans, sealed class-side state |
| M3 Actors (stage 3) | — | 2026-10-18 | ADR-016, ADR-017 | actors, turns and mailboxes; the system services as actors |
| M4 Structured execution (stage 4) | — | 2026-10-19 | ADR-018 | grants, borrows, allocation leases, task scopes, parallel collections |
| M5 Transactions (stage 5) | — | 2026-10-21 | ADR-019 | `Transaction atomic:`, one transactional memory with strong isolation, failure export |
| M6 Closed parallel transactions (stage 6) | — | 2026-10-23 | ADR-020 | closed child transactions in families, the speculation window |
| M7 First outcome | 0.1.0 | 2026-10-28 | ADR-021 | the in-image compiler at the fixpoint, code modification, the editing browser, the release gate |
| M8 Restricted Level 0 (stage 7) | 0.2.0 | 2026-11-02 | ADR-022, ADR-023, ADR-024 | `--level0`, weak references, the Windows version |
| The platform study | — | 2026-11-04 | ADR-025 | one measurement set on three machines, and placement; measuring only |
| The platform levers | 0.2.1 | 2026-11-06 | ADR-026 | the release build in one codegen unit; Windows' timer thread |
| The levers' follow-ups | 0.2.2 | 2026-11-07 | ADR-027 | Windows' heap access path; `--zeroed-semispaces` |
| M9 Broader Level 0 (stage 8) | 0.3.0 | 2026-11-10 | ADR-028 | `--level0=broad` |
| The Level 0 levers | — | 2026-11-10 | ADR-029 | a study, closed and nothing built (D81) |
| The collector's evidence round and build (steps R0, R1P) | 0.4.0 | 2026-11-17 | ADR-030 and ADR-030A (both parked), ADR-031, ADR-032 | parallel copying alone (D93): the count-up, the heap rule and its ceiling |
| The checks side by side (WS-K22) | 0.5.0 | 2026-11-17 | ADR-021's WS-K22 amendment | `scripts/check.sh` in lanes, the release gate in phases, the same coverage; 1000 seeds kept (D112) |
| 0.4.0's leftovers in tests and comments (WS-K21) | 0.5.0 | 2026-11-17 | ADR-028's and ADR-032's WS-K21 notes | three mt-heap tests robust under `--release`; three Level 0 tests hardened; comments cite decisions by number |
| One attempt's large graph (WS-R1P.10) | 0.5.0 | 2026-11-17 | ADR-032 A.4's WS-R1P.10 amendment and notes | batch claims of a label's objects: inside its attempt the 128 MiB graph pauses 5.19 ms at 15 copy threads, where 0.4.0 paused 375 ms; on x86-64 4.6 ms at 63, where 0.4.0 paused 53 ms |
| Sliding compaction (step RC) | 0.5.0 | 2026-11-21 | ADR-034 | a full collection compacts the heap in place where its copy would not fit under the ceiling, `--gc-compact auto` the default: a live set up to about 98 % of `--heap-limit`; on Windows the commit charge within the ceiling |
| Zoning's evidence round (step RZ) | — | 2026-11-22 | ADR-033 A to F, "Outcome", "Stage C, the frozen code region" | the store site a no-op (released in 0.5.0); stages I and T prototyped and read on a branch, not built (D135) |
| Shadow slides (WS-RC6) | 0.6.0 | 2026-11-21 | ADR-034 A.4's amendment (D132) | the slide's chains of waits bounded at 256 regions, 0.5.0's known limit |
| Stage C, the frozen code region (step RZB) | 0.6.0 | 2026-11-26 | ADR-033 "Stage C's build" (D135, D136) | the image's code in a region no collection copies or traces, on by default, `--gc-frozen-code off` its opt-out; the re-form `collectCodeGarbage`; the verifiers as gates; on macOS and Windows |
