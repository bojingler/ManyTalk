# ManyTalk

ManyTalk is a parallel Smalltalk: several CPU cores execute Smalltalk `Process` instances
simultaneously inside one image. Images are headless and expose a web application for
interaction. The first outcome is a Smalltalk image corpus and a VM for macOS.

If you are interested in the motivation and history of the project, please visit [Background and Technical Overview](docs/history.md)

The language is defined by a normative semantic contract, the
[Foundation Specification](spec/foundation_specification.md), completed by the
[Companion](spec/companion.md). The specification is the contract; the implementation tracks its
coverage in a conformance matrix.

## Status

| Milestone | Spec stage | Status |
|---|---|---|
| M0 Foundation | — | done (2026-10-17) |
| M1 Executable reference core | 1 | done (2026-10-17) |
| M2 Scheduler and independent concurrency | 2 | done (2026-10-18): a seeded reference executor with checkpoints and a parallel executor running N workers over one shared heap (ADR-011, ADR-015); futures, tasks with cancellation and priority, pools, shared storage, transfer endpoints and failure publication; immutable temporaries, one `under:` plan per operation and sealed class-side state (ADR-012 to ADR-014); a web server with one task per connection and a processes tool; every stage-1 and stage-2 row passing under both executors, with a 1000-seed soak; 545 SUnit tests, 538 passing, 7 skipped without `--features fault-injection`; futures of 100 µs and more scale 10–12× on 15 workers, and shorter ones move to M4's parallel collections |
| M3 Actors | 3 | done (2026-10-18): actors with a home region and turn authority (ADR-017, runtime layout version 3); one-way messages and requests run as turns in acceptance order, with non-reentrant exclusion across waits; bounded mailboxes with rejecting or waiting admission; transfer envelopes accepted all-or-none; the lifecycle of §15.7; `RuntimeDiagnostics actors` and `waitChains` with cycles; idle actors saved in the image; the `Transcript` and `SystemChangeNotifier` services and the web listener are actors, with a clean server stop and an actor inspector in the processes tool; beside it, reference-free values and declarative export projections (ADR-016 §2–3), and primitives that receive application storage now go through the access barrier; every stage-1 to stage-3 row passing under both executors, with a 1000-seed soak; 665 SUnit tests, 656 passing, 9 skipped without `--features fault-injection` |
| M4 Structured execution | 4 | done (2026-10-19): grants and borrows — owners suspended through retained aliases, exclusive and read-only borrows, disjoint plans, sequential lending, delegation and allocation-free returns (§4.15–4.16); allocation leases with bounded redelegation, one quota per lease tree, consolidation and temporary footprints (§4.21–4.23); task scopes, parallel collections, reductions and transfer collections, each taking its plan with one `under:` keyword and accepted all or none over the full admission ledger, with bounded aggregates and the fault-injection rows of §27.6.10 (ADR-018, runtime layout version 5, 48-bit pids); cheaper children — runtime-protected processes, regions created at a child's first allocation and retired with their owners, scheduler drivers — so 10 µs callbacks of one `parallelCollect:` reach 10.2× on 15 workers and cost 0.6 µs each on one; structured work inside actor turns; terminated actors' records reclaimed; a region and lease inspector in the web tools; the §33.6 examples 1–3, 8, 12–14, 23 and 27–29 and the corpus patterns of §4.22.11, §4.22.12.5 and §4.23.9; every stage-1 to stage-4 row passing under both executors, with a 1000-seed soak; 897 SUnit tests, 869 passing, 28 skipped without `--features fault-injection`; follow-up slice A9 (2026-10-19, after the Foundation revision of that day): structured children allocate under default allocation leases without an allocation plan, private allocation is a request, redelegation has no depth and an owner may make a lease nondelegable (ADR-018 amendment, runtime layout version 6); examples 13, 27 and 28 withdrawn, example 30 added; 903 SUnit tests, 875 passing, 28 skipped; the stage-4 gate passing with all 179 rows of stages 1 to 4; slice A10 (same day): a scoped result readable once its fork has settled, waiting for that fork before the join (D21); slice A11 (same day): observing a cancelled producer signals `ProducerCancelled`, an ordinary failure, instead of cancelling the observer (D22); slice A12 (same day): the parallel sequential fold `parallelFold:` withdrawn, a sequential fold being `inject:into:` (D26); slice A13 (same day): compile-time warnings for a block sent to a boundary operation that captures a `var` cell without a snapshot or a process-owned `self`, run-time capture failures that name the capture and the fix, and the corpus idiom for work over a receiver (D27); slice A14 (same day): mailboxes bounded by a published default capacity unless declared otherwise, runtime admission exhaustion never waited for (D30); slices A15–A16 (2026-10-20): the admission ledger's walks take one step per live record, and a settlement skips the endpoint sweep it does not need (D31); 915 SUnit tests, 885 passing, 30 skipped; the stage-4 gate passing with all 188 rows |
| M5 Transactions | 5 | done (2026-10-21): `Transaction atomic:` with its abort boundary — owner-only state rolled back through an undo log, execution state (lexical cells, dynamic bindings, process-local state, allocation) restored, internal retry with backoff and cancellation at the retry point, `afterCommit:`, code changes dooming attempts; TL2 over every shared location inside transactions and out, with strong isolation — `SharedStorage` cells, `var` bindings with an inline orec, region-0 objects and class-side `var` slots under striped orecs; failure export across the boundary (typed reconstruction, `TransactionFailure`, a reserved failure under exhaustion, descriptions read in the attempt's view) and the Foundation's §18.1 rule for warnings and notifications; the effect gate (`TransactionEffectError` before any effect); `AccessSuspended` with the waiting forms `awaitAt:` and `awaitAt:put:`, and waits on transaction-local grants; shared regions of ordinary objects (`SharedRegion create`, allocation by selection, lending through the management capability); the web tools' provisional-attempts view and shared regions in the region and lease inspector; examples 16–19 with `SharedDictionary` and `SharedQueue` updates under `Transaction atomic:` (ADR-019, runtime layout version 7, one transactional memory in both executors); the commit clock decided by measurement — one clock ticked by writing commits — and the §34.4 costs of transactions recorded (an empty transaction 1.0 µs, a shared read 9–19 ns, ordinary code within 1 % of before); every stage-1 to stage-5 row passing under both executors, with a 1000-seed soak; 1117 SUnit tests, 1081 passing, 36 skipped without `--features fault-injection`; the stage-5 gate passing with all 227 rows |
| M6 Closed parallel transactions | 6 | done (2026-10-23): `Transaction atomicNested:`, a closed child transaction inside a transaction; `parallelCollect:`, `parallelDo:` and the reductions inside a transaction, their invocations closed child transactions — members of a family established in logical order, each with a witness of the reads and the authority verdicts its evaluation depends on —, later members running ahead of their turn as candidates within a speculation window (`--speculation-window`, 16 by default) and promoted or re-executed at their turn, a failed member's sibling cancellation derived only after its establishment, whole-outer-attempt retry when an established outcome loses its justification, failures across child boundaries; plans' borrows and allocation leases inside transactions as transaction-local grants returned at each member's establishment; families as trees in the web tools' provisional-attempts view; the §33.6 examples 4, 15 and 24–26; a `stateright` model check of the family protocol (ADR-020); M6's costs measured, the administrator's scaling target met (100 µs bodies inside one transaction 7.95× on 15 workers); every stage-1 to stage-6 row passing under both executors, with a 1000-seed soak; 1266 SUnit tests, 1222 passing, 44 skipped; the stage-6 gate passing with all 277 rows |
| M7 First outcome: ManyTalk 0.1 for macOS | — | done (2026-10-28): ManyTalk 0.1 — the reference language, stages 1 to 6 under both executors with Level 0 disabled, and a staged-conformance statement whose every refusal is tested (`StagedConformance current` in the image); the in-image compiler, `Kernel-Compiler`, at the bootstrap fixpoint over the whole corpus (`manytalk verify --fixpoint`, 0 differences in about 20 s on 15 workers); code modification through one writer, `PackageManager` — methods, packages and classes of every kind defined at run time, a class header classified before it is saved (§28.6.1), new versions with the old class retired and its values kept —; the class-side forms `local`, `dynamic` and `once` with `WriteOnce` and `SharedCache`; the editing browser with an inspector, the diagnostics and an error-report viewer, a divider between a class's definition and its comment, `serve --open` and `--sources-dir`; the §34.4 baseline of every category, measured on the release candidate and re-checked on the release tree, with `#[inline]` on the heap accessors, the ASCII kind and a worker-local batch of subdivision records among its decisions — G.5's 10 µs bodies 10.26× on 15 workers, 100 µs bodies inside one transaction 8.81×, 10 µs bodies inside one transaction 5.72× against the administrator's 8× (D38: checked at 5× on the release machine, the levers to M8) —; runtime layout version 9; the archive `manytalk-0.1.0-macos-arm64.tar.gz`; 1606 SUnit tests, 1562 passing, 44 skipped under each executor; the release gate passing every step, with all 286 rows of stages 1 to 6 over 1000 seeds; a clean installation from GitHub on a second machine, an Apple M3 Ultra, passing every step there but the bench rerun of D38's row, whose check binds the release machine (D39); ADR-021 accepted as built (2026-10-28, D39) |
| M8 Restricted Level 0 as a flagged experiment | 7 | done (2026-11-02): ManyTalk 0.2 for macOS and Windows — the reference language as in 0.1 in every execution without `--level0`, and with the session flag, kept off by default by the administrator's go/no-go (D49), restricted Level 0 (stage 7): a send of a pure method runs ahead on a helper worker as a speculative attempt, its result a deferred reference resolved at first use, every drop rewound and the send run again inline, checked by the stage-7 gate's differential oracle against the reference executor and by the two stage-7 rows (ADR-022); on 15 workers several independent pure sends of 100 µs bodies inside one method run 3.1× (four) and 5.1× (eight) faster, of 10 µs bodies 1.5× and 2.0×, an attempt 0.89 µs on one worker and 1.36 µs on 15, and with nothing to speculate a loop stays within 2.3 % of its time without the flag, either way, while loops, collections and transactions gain nothing and the corpus's own tests run 4.7 % longer under the flag (10–12 % at the go/no-go), the soak's selection 9.3 % — round 3 lowered the flag's own costs (WS-L1.5, WS-L1.6) and reviewed the corpus for it (WS-C9.1), the administrator choosing the runtime's levers over a hint or a compiler analysis (D51; WS-L1.7 after the tag) —; weak references — `WeakArray`, `WeakIdentitySet`, `Ephemeron` and `WeakIdentityKeyDictionary`, the collector's weak policy, ephemerons, the weak symbol table and idle actors reclaimed (ADR-023, runtime layout version 10); the Windows version — `manytalk.exe` for Windows 11 on x86_64, Windows' foreign calls behind the platform crate `mt-platform`, the scripts and gates under Git Bash, ARM64 kept compiling untested, verified on the administrator's x86_64 machine (ADR-024, D52) —; durable browser sessions (D42), Implementors and Senders, the Workers column (D43) and the tools 0.1 left out; M7's hand-overs — a literal plan built once, the grant table's range index, the tag census and reissue, D38's levers measured and not kept (the 8× target closed for 0.2, D46); a second class without a superclass refused as the third root of `Object` is (WS-K10); the flag-off §34.4 baseline on the release candidate, re-checked on the release tree after WS-K11, its checks 10.07×, 9.20× and 5.73× cold and 10.83×, 8.88× and 5.62× warm (WS-P2.3); the archives `manytalk-0.2.0-macos-arm64.tar.gz` and `manytalk-0.2.0-windows-x86_64.zip`; 1817 SUnit tests, 1726 passing and 91 skipped under each executor, 1773 and 44 with `--level0`; the release gate passing every step, with all 292 rows of stages 1 to 7 over 1000 seeds, on the release machine and on the administrator's x86_64 machine; ADR-022 and ADR-023 accepted as built (2026-11-02, D49), ADR-024 by the administrator's decision D53 |
| The platform levers: ManyTalk 0.2.1 | — | done (2026-11-06): a patch release of ManyTalk 0.2 for macOS and Windows, the language, the tools and the formats 0.2.0's, with two of the round's five levers (ADR-026; the platform study before it measuring only, ADR-025): the release build in one codegen unit — on the release machine the interpreter's loops at 0.956 and 0.927 of the round's base at its two code layouts, the suites about 0.95 — and on Windows a timer thread for the runtime's sleeps, `SystemClock sleepMillis: 1` about 2 ms in place of the system's 15.6 ms tick; the heap's access path on Windows (D65), the segment heap and a larger method cache measured and not kept; the §34.4 baseline re-taken on the release candidate over two code layouts, D39's checks 9.76×, 8.72× and 5.52× cold; the archives `manytalk-0.2.1-macos-arm64.tar.gz` and `manytalk-0.2.1-windows-x86_64.zip`, which replace 0.2.0's; the release gate passing every step over 1000 seeds on the release machine and on the administrator's x86_64 machine; ADR-025 accepted as built (2026-11-04, D60), ADR-026 by the administrator's decision D67 |
| The levers' follow-ups: ManyTalk 0.2.2 | — | done (2026-11-07): a patch release of ManyTalk 0.2 for macOS and Windows, the language, the tools and the formats 0.2.1's, with one of the round's levers (ADR-027): on Windows alone the heap's access path, a semispace's reservation lending the words below its bump pointer — on the administrator's Windows machine the interpreter's loops at 0.726 and 0.723 of the round's base at its two code layouts, the reference suite at 0.794 and 0.793 —, with the Windows build's run-time option `--zeroed-semispaces`, off by default; thin and fat LTO measured on both machines and not kept; the release machine's code 0.2.1's, its layout moved by the version's bump alone; the §34.4 baseline re-taken on the release candidate over two code layouts, D39's checks 10.02×, 8.75× and 5.51× cold; the archives `manytalk-0.2.2-macos-arm64.tar.gz` and `manytalk-0.2.2-windows-x86_64.zip`, which replace 0.2.1's; the release gate passing every step over 1000 seeds on the release machine and on the administrator's x86_64 machine; ADR-027 accepted as built by the administrator's decision D72 |
| M9 Broader Level 0 as a flagged experiment | 8 | done (2026-11-10): ManyTalk 0.3 for macOS and Windows — the reference language as in 0.2 in every execution without `--level0`, restricted Level 0 behind `--level0` as in 0.2, and with `--level0=broad`, off by default, broader Level 0 (stage 8): the continuation of a process with live speculative attempts run on as a chain of segments, owned stores logged and shared writes buffered, the chain validated whole and released segment by segment, a segment that can no longer be justified recovered and run again inline, every released write standing (ADR-028); checked by the stage-8 gate's differential oracle and trace check and the eight stage-8 rows, 300 of the 311 rows passing and every test of stages 1 to 8 run over 1000 seeds on both machines. The corpus's 1857 tests: 1727 passed and 130 skipped without the flag, 1775 and 82 under `--level0`, 1810 and 47 under `--level0=broad`. `--level0=broad` kept by ADR-028 L.5's rule (the administrator's decisions D76 and D77): 3.05× for four and 4.84× for eight independent pure sends separated by stores on 15 workers, thrash within 1.03× of the flag off; its idle cost and `--level0`'s, over their limits on some rows, named in the CHANGELOG's known limits. Tagged `v0.3.0` with both archives |
| The Level 0 levers | — | closed, not built (2026-11-10; D81, [ADR-029](docs/adr/ADR-029-level0-levers.md)): a two-stage study of what would open the corpus's loops and collections to Level 0. No lever was built and nothing shipped. In a model of the levers, long independent pure work inside `collect:` or a `to:do:` loop storing its results gained 2.6× to 4.6× over `--level0=broad`; the corpus has almost none of that, and its suite and soak showed no gain. The model's own calibration failed, reading below the speed-ups measured on real runs, so these numbers are information and not verdicts. The levers stay deferred to a re-measurement on a larger corpus. |
| The parallel copying collector: ManyTalk 0.4 | — | done (2026-11-17): ManyTalk 0.4 for macOS and Windows — the language, the tools, Level 0's two forms and the formats 0.3.0's — with ADR-032's collector, after the concurrent collector's evidence round (ADR-030, ADR-030A, ADR-031), which parked it (D93): one stop-the-world collector whose copy the stopped workers and the heap's copy threads make together, the serial copy its one-thread setting and kept in the tests as the oracle; the reference executor copying with threads, its collection points repeating per seed by exact counts; a count-up at every start choosing the threads per collection (about 11 ms of a start on the release machine, 27 and 34 ms on the administrator's 64-core machines), `--gc-threads` and `--gc-placement` its overrides; a heap rule keeping pauses near 2.5 % of the time under a ceiling of a quarter of physical memory, `--heap-limit` the ceiling and `--heap-fixed` the hold; foreign functions on macOS and Linux for the copy threads' placement, the memory and the pages given back (D.8). On every counted sample but one the default meets the administrator's 50 ms and 5 % on the three machines read (rung 11's eight programs at most 8.03 ms and 1.00 %; rung 10's churn over 128 and 512 MiB at most 32.87 ms, where 0.3 paused 232.67 ms over 512 MiB on the release machine); the churn over 1 GiB passes at the cores less one (18.83 to 44.31 ms) and not at the count-up's choice (74.52 to 96.43 ms), for which the documents advise `--gc-threads` (D108, D109); zoning and sliding compaction designed (ADR-033, ADR-034), not built; the §34.4 baseline on the release candidate over two code layouts, D39's checks 9.66×, 8.84× and 5.27× cold at L0 (every reading of the third, 4.96× to 5.62×, published: D110); the archives `manytalk-0.4.0-macos-arm64.tar.gz` and `manytalk-0.4.0-windows-x86_64.zip`, which replace 0.3.0's; the corpus's 1 858 tests: 1 728 passed and 130 skipped without the flag under both executors, `Conformance-LevelZero`'s 82 at 48 passed under `--level0` and all 82 under `--level0=broad`; the release gate over 1000 seeds passing every step on the release machine, step 1d the collector's checks, and every step but one seed of a broad Level 0 test's ordering check on the administrator's Windows machine (the test's assumption, which 0.3 shares; WS-K19); ADR-031 and ADR-032 accepted as built (D111). Tagged `v0.4.0` with both archives |
| Sliding compaction: ManyTalk 0.5 | — | done (2026-11-21): ManyTalk 0.5 for macOS and Windows — the language, the tools, Level 0's two forms and the formats 0.4.0's — with [ADR-034](docs/adr/ADR-034-sliding-compaction.md)'s sliding compaction beside ADR-032's parallel copy: a full collection compacts the heap in place where its copy would not fit under the ceiling (`--gc-compact auto`, the default; `never` the copy alone, `always` every collection), a parallel mark into a bitmap of live words, new addresses from prefix sums over regions and blocks, the regions slid in dependency order with every reference rewritten in the same pass, one layout at any thread count, so that `--heap-limit` holds a live set up to about 98 % of itself where 0.4 held half; `RuntimeDiagnostics collectGarbageCompacting` and `compactions`; the collector's settings changed at run time, open to the image's code (D120), and the web tools' System reporter; on Windows the ceiling bounding the commit charge too and `--zeroed-semispaces` halved (D124 to D126); the browser's pane menus; application projects (D119, D121); [the command line](docs/cli.md); at the default ceiling no counted sample compacts and D92's passes and fails are 0.4.0's; where the heap compacts a pause 2.0 to 2.9 times the copy's on the release machine and 1.0 to 3.0 times on the x86-64 machines; the archives `manytalk-0.5.0-macos-arm64.tar.gz` and `manytalk-0.5.0-windows-x86_64.zip`, which replace 0.4.0's; the corpus's 1 904 tests: 1 774 passed and 130 skipped without the flag under both executors, `Conformance-LevelZero`'s 82 at 48 passed under `--level0` and all 82 under `--level0=broad`; 0.5.0's §34.4 baseline on the release candidate over two code layouts, D39's checks 9.90×, 8.87× and 6.12× cold at L0; the release gate over 1000 seeds on the release candidate on the release machine and the administrator's Windows machine, step 1d the collector's and the compaction's checks, every step passing on the final candidate's code once the baseline was measured (step 5's rerun 10.50×, 8.97× and 5.78×) and three checks the tools had left stale were fixed (WS-K27: the inspector leg's tab count, a time-dependent test the aligned comparison now leaves out, a test stub Windows could not start), but one seed of 1000 on the Windows machine of a scripted test passing its checkpoint by a leftover wake, a bug of the scheduler's scripted checkpoints, which only tests install, that 0.4 shares, shipped as a known limit (D128) and passing when rerun; ADR-034 accepted as built (D129). Tagged `v0.5.0` with both archives |
| The frozen code region (zoning's stage C): ManyTalk 0.6 | — | done (2026-11-26, released as ManyTalk 0.6.0; [ADR-033](docs/adr/ADR-033-zoning.md)'s stage C, D133, D135, D136, D151): zoning's evidence round (the store site shipped in 0.5 as a no-op; the counts, the barrier's costs, an image zone and tenuring prototyped and read on a branch that never merges) ended in stage C alone, built to production (D135): at the load the image's code — its methods and blocks, their literals, the Symbols and the completed values, 2 038 557 words (15.55 MiB) for the kernel image in a reservation of 64 MiB — lies in a region no collection copies or traces, its outward slots listed at the load, no store barrier, on by default (`--gc-frozen-code off` the opt-out), on macOS and Windows, where it is a reservation of its own counted once in the commit charge; small programs copy 5 to 22 % of the MiB they copy without it and the `serve` soak 5.7 %, no D92 number failing where the copy alone passes on the release machine, one on the administrator's Linux machine (rung 10's churn over 512 MiB, its longest pause 51 to 53 ms against 47 to 49 without the region, set by runs whose count-up chose 8 copy threads), beside a set-aside count-up run (128 MiB at 127 workers, 151.40 against 20.74 ms, one `noBreakEven` run on one copy thread); the re-form, `RuntimeDiagnostics collectCodeGarbage`, reclaiming replaced code and folding new code in (D136); the region's verifiers as gates in `scripts/check.sh` and the release gate; rung 10's extra collection at 15 workers a known limit (D138); read on the release machine (WS-Z5r, WS-FC3, WS-FC5, and the release's own readings at both settings, WS-P12.1) and on both x86-64 machines (WS-P12.2), the `Plain` loop about 14 % longer at `on` on the release machine a known limit found after the release (D152), closed in 0.7.0 (D153); each slice reviewed independently. With it, main's MCP commands as a preview (D136, question 4; the row below). The release gate over 1000 seeds on the release candidate d3c22e8e passed every step on the release machine but step 5, whose baseline WS-P12.1 then measured on it under the machine's working load (D150), every check of it passing; on the administrator's Windows machine the first candidate's gate found five failures, each fixed since (the quickstart's test lines, a time-dependent test class left out of the aligned comparison, the fixed heap below the grown image, a soak test's growing registry, the plugin check's file order on Windows), and the fixes passed there in a partial rerun, the stage soaks not run again; the administrator accepted the release as gated (D151) |
| Claude Code with a running image: ManyTalk 0.7 | — | released in ManyTalk 0.7.0, MCP's own release (cut 2026-11-28; [ADR-035](docs/adr/ADR-035-claude-code-mcp.md), D119, D122, D136 question 4, D140; next: the §34.4 baseline on a quiet night, the release gates on both machines, the administrator's walkthrough and acceptance, D155 to D158): application projects (`--project`) and the MCP endpoint in the image released in 0.5, its commands a preview in 0.6 and released in 0.7 — `manytalk mcp`, which serves the image to Claude Code or another MCP client over standard input and output ([the command line](docs/cli.md#mcp)), `serve --mcp` over HTTP, tests in the running image, and the Claude Code plugin `manytalk` with its six skills, its check and its evals, with the guide to developing applications with it ([Claude Code](docs/claude-code.md)); recovery — snapshots, the change journal and the rewind — and supervision, `manytalk mcp` restarting a crashed or hung image inside and `serve --project --mcp` holding its port and tokens across a restart; and Claude Code beside the browser and other writers on one image (D140): a numbered stream of code changes and a dependency registry, the browser's views following it with conflicts compared side by side, a Changes view and Follow, Claude Code's notices with their gate and the user's approval of a write over another's work in the dialog or the browser page (D142; [Claude Code](docs/claude-code.md#12-claude-the-browser-and-other-writers)), every workspace of one Claude Code session one writer that replaces its own code unasked, one writer name for all of one's sessions by default (D144 to D146), files changed on disk — a package's `package.st` among them since 0.7 — noticed and taken in on the user's word, never overwritten, packages edited in the browser, and a second process on a project served read-only, which since 0.7 takes writing over when the writer ends; on Windows since 0.7 the change journal its user's alone wherever the project lies. With it, the method cache of two ways a set chosen by the selector's identity hash (D153; ADR-026 B.5 as amended), with which the `Plain` loop's cost with the frozen code region is gone, and a third-party notice in both archives (D154) |

ManyTalk 0.7 implements the reference language — stages 1 to 6 under both executors, Level 0
disabled — in every execution without `--level0`, with restricted Level 0 (stage 7) behind
`--level0` and broader Level 0 (stage 8) behind `--level0=broad`, each off by default, as in 0.6.
Its collector is 0.6's — collections stop the world, the stopped workers and the heap's own copy
threads copy the survivors together, a count-up at every start choosing how many (ADR-032); where
a copy would not fit under the heap's ceiling the heap is compacted in place instead, so that
`--heap-limit` holds a live set up to about 98 % of itself (ADR-034); and from the load the
image's code, 15.55 MiB of the kernel image, lies in the frozen code region, which no collection
copies or traces (ADR-033's stage C; on by default, `--gc-frozen-code off` the opt-out,
`RuntimeDiagnostics collectCodeGarbage` its re-form; [Getting started](docs/getting-started.md),
section 13). What 0.7 adds is MCP's own release: the MCP commands with which Claude Code develops
an application in a live image, a preview in 0.6, are released — `manytalk mcp`, `serve --mcp`,
the Claude Code plugin `manytalk` in `claude-code/` with its guide, recovery, supervision, and
Claude Code beside the browser and other writers, each change noticed and an overwrite asked of
the user ([Developing applications with Claude Code](docs/claude-code.md)) —, with a second
process that takes writing over when the writer ends and packages edited in the browser and taken
in from disk; and a method cache of two ways a set, chosen by the selector's identity hash, with
which the `Plain` loop's cost with the frozen code region is gone (ADR-026 B.5 as amended, D153).
It leaves out replay, public
`become:`, unrestricted native integration, describers, persisted non-quiescent images, parcels, a
debugger, platforms other than macOS on Apple Silicon and Windows on x86_64, and remote access,
each refused before effect with a test: see the staged-conformance statement in
[docs/conformance.md](docs/conformance.md#the-staged-conformance-statement-of-manytalk-07), of which
the image carries its own copy, `StagedConformance current`. Broader Level 0 gains, as in 0.3, where
restricted Level 0 stopped: several independent pure sends of 100 µs or more inside one method,
separated by stores to the method's own objects or to shared cells — 3.05× for four and 4.84× for
eight on 15 workers, where `--level0` gains about 1.0× —, and nothing more on loops and collections,
whose blocks end the chain where they are created, nor on work inside `Transaction atomic:`, where
nothing speculates; the corpus's own tests ran 8 to 9 % longer under `--level0=broad` (ADR-028 L.2;
the section "ManyTalk 0.3: broader Level 0 behind `--level0=broad`" of
`crates/mt-conformance/benches/RESULTS.md` in the repository). The §34.4 performance baseline is
measured with the flag off — every category, with the release gate's three checks — in the last
of that file's sections naming it, "ManyTalk 0.7: the §34.4 baseline (release candidate
88b60ca9)", over two code layouts (ADR-026 C.2), measured on a quiet night with the release machine
otherwise idle (D156), 0.6.0's numbers beside it (measured under the working load, D150) and 0.5.0's
where 0.6.0's moved; the flags' numbers are in sibling sections whose headings do not name the
baseline, "ManyTalk 0.7: restricted's and broad's idle rows on the release candidate (88b60ca9)",
"ManyTalk 0.3: the go/no-go rows on the release candidate" and those of
restricted Level 0 kept from 0.2 (ADR-022 G.1; ADR-028 L.1), the collector's in "The collector's
build on the release machine" and its two siblings for the administrator's Windows and Linux
machines, the compaction's in "Sliding compaction: the release machine's readings" and "Sliding
compaction on x86-64", the frozen code region's in "Zoning: the frozen code region's timed
readings (WS-Z5r; D133)", "The frozen code region on the release machine (ADR-033 stage C, H.3;
D136, D138; WS-P12.1)" and "The frozen code region on x86-64 (ADR-033 stage C, H.3; D136;
WS-P12.2)", and the method cache's in "The method cache for 0.7.0: two ways by the selector's
identity hash (D153; WS-SC1)" and "The method cache on the administrator's Windows machine (D153;
WS-SC1 part X)". See [docs/roadmap.md](docs/roadmap.md) for what comes next and what is done, and
[docs/decisions.md](docs/decisions.md) for the administrator's decisions.

## What is different

- **Ownership-controlled storage.** Possession of a reference and authority to access it are
  separate; every protected access is checked against the current logical process.
- **Four levels of parallelism.** Implicit ordered speculation (Level 0; since 0.2 its restricted
  form, speculative pure prefetch, behind `--level0`, since 0.3 its broader form, the continuation
  run on as a chain of segments, behind `--level0=broad`, each off by default), futures, structured
  task scopes and parallel collections, and tasks and actors — each with explicit semantics.
- **Values and identities.** `Object` splits into `ValueObject` and `IdentityObject`; value
  equality and hashing are runtime-protected, not application methods.
- **Transactions with execution-state rollback** and safe failure export across abort
  boundaries.
- **Immutable by default.** Temporaries are assign-once bindings unless declared `var`,
  class-side state is sealed after its class's initialisation, and every capture or authority plan
  is one explicit value passed with `under:` — what crosses a process boundary, and who may change
  shared state, is visible in the source (ADR-012 to ADR-014, accepted and
  implemented 2026-10-17).
- **A parallel copying collector that compacts where memory is tight and leaves the code in
  place.** Collections stop the world for a copy that the stopped workers and the heap's own copy
  threads make together, their number counted up on the machine at every start (since 0.4;
  ADR-032), and where a copy would not fit under the heap's ceiling the heap is compacted in place
  instead, so that a ceiling holds a live set up to about 98 % of itself (since 0.5; ADR-034); the
  image's code lies in a region no collection copies or traces (since 0.6; ADR-033's stage C);
  under the seeded reference executor a collection falls at the same point of a run at any thread
  count, so a seed repeats.
- **Headless by default.** The image serves its own browser-based tools and, since 0.7 (a preview
  in 0.6), an MCP server through which Claude Code works in the live image beside you (ADR-035).

## Quickstart

From a checkout, on macOS on Apple Silicon or Windows 11 on x86_64, with the stable Rust toolchain
`rust-toolchain.toml` names (`rustup` installs it; on Windows with Visual Studio's C++ build
tools) and Python 3. Every line's expected effect stands beside it; the block is what
`scripts/quickstart-check.sh` runs line by line on a fresh clone (ADR-021 G.5), so it is kept
true. On Windows it runs as written in PowerShell and in Git Bash — `target/release/manytalk` is
`manytalk.exe` there —, not in `cmd.exe`, whose quotes are double (ADR-024 B.9).

```sh
cargo build --release                                           # the VM, target/release/manytalk: no dependency is downloaded or built (cargo reads the crates.io index once, for a test-only dependency); seconds to minutes
target/release/manytalk build corpus -o build/kernel.mtimage    # compile the corpus into an image: "… 0 errors, 0 warnings", "boot: Smalltalk bootstrap done", under a second
target/release/manytalk run --eval '3 + 4'                      # evaluate an expression in that image: prints 7
target/release/manytalk run --eval '([ 3 + 4 ] future) value'   # spawn an independent child and await its result (the seeded reference scheduler): prints 7
target/release/manytalk inspect build/kernel.mtimage            # describe the image: versions, segments, classes, primitives, the idle actors it carries
target/release/manytalk verify corpus build/kernel.mtimage      # prove the image matches the sources: "ok: build/kernel.mtimage matches corpus"
target/release/manytalk test                                    # the image's SUnit suite, one process per test under the reference executor: every test passes or is skipped, none fails; about two minutes
target/release/manytalk test --parallel                         # the same suite on cores − 1 worker threads over one shared heap: the same counts
target/release/manytalk serve                                   # serve the browser tools on 127.0.0.1 and print their URL; type stop to stop
```

Open the printed URL (it carries the per-launch session token), or start the server with
`target/release/manytalk serve --open` to have the default browser open it. The page opens on the
system browser of the live image, which edits it too — save a method, define a package or a class,
change a class's header (classified before it is saved; a descriptor-changing header becomes a new
version of the class), export the Tonel text —, with the workspace, the transcript, the processes
tool, the region and lease inspector and the object inspector behind the other menu items; the
edits live in the running image unless `serve --sources-dir corpus/` writes them back to the Tonel
files ([Getting started](docs/getting-started.md), section 7). A reload keeps the tab's session: an
evaluation still running answers afterwards, and the workspace's text and the browser's selection
come back. `run`, `test` and `serve` take `--level0` to run restricted Level 0 and
`--level0=broad` to run broader Level 0, each off by default, and `--gc-threads`, `--heap-limit`,
`--heap-fixed`, `--gc-compact` and `--gc-frozen-code` for the collector ([Getting
started](docs/getting-started.md), sections 11 to 13); every command takes `--project <dir>` for an
application project of your own (section 7), and `manytalk mcp --project <dir>` serves its image to
Claude Code ([Developing applications with Claude Code](docs/claude-code.md)); [the command
line](docs/cli.md) lists every command, option and environment variable.
`scripts/check.sh` runs the build, test, lint and documentation gates.

## The release archive

ManyTalk 0.7 for macOS on Apple Silicon also comes as `manytalk-0.7.0-macos-arm64.tar.gz`, built by
`scripts/package.sh` with its SHA-256 beside it and attached to the repository's release `v0.7.0`
(ADR-021 G.1): the `manytalk` binary, a `kernel.mtimage` built from the `corpus/` it also carries,
this documentation and, since 0.7, the third-party notice — no installer, nothing to build. Its
runtime layout is 10 (ADR-023 D.2; unchanged in 0.3 to 0.7, ADR-028 P.2, ADR-032 E.9, ADR-034's
and ADR-033 H.8's consequences, ADR-035 I): `verify` refuses an image of 0.1, and `run`, `test` and
`serve` do not compare the layout, so rebuild such an image — a checkout's `build/kernel.mtimage`
among them — with `manytalk build` before a 0.7 binary runs it.

```sh
shasum -a 256 -c manytalk-0.7.0-macos-arm64.tar.gz.sha256   # "manytalk-0.7.0-macos-arm64.tar.gz: OK"
tar xzf manytalk-0.7.0-macos-arm64.tar.gz                   # unpacks into manytalk-0.7.0-macos-arm64/
cd manytalk-0.7.0-macos-arm64
xattr -dr com.apple.quarantine .                            # only if a browser downloaded the archive: see the Gatekeeper note
./manytalk --version                                        # manytalk 0.7.0 (image format 1, bytecode 2, runtime layout 10)
./manytalk run --eval '3 + 4'                               # 7 — the image is found next to the executable, no --image needed
./manytalk verify corpus kernel.mtimage                     # "ok: kernel.mtimage matches corpus": the image was built from these sources
./manytalk serve                                            # the browser tools, as above
```

**Gatekeeper.** The archive is unsigned and not notarised (the administrator's decision D37,
question 15). A copy that a browser downloaded carries macOS's quarantine attribute, and Gatekeeper
then refuses to run `manytalk` ("cannot be opened because the developer cannot be verified" or
"Apple could not verify …"). Either remove the attribute from the unpacked directory after checking
the digest — `xattr -dr com.apple.quarantine manytalk-0.7.0-macos-arm64`, the line above — or, after
the first refusal, allow it under System Settings › Privacy & Security ("Open Anyway") and run the
command again. A copy fetched with `curl` or `git`, or built from source as above, carries no
quarantine attribute.

For Windows 11 on x86_64 it comes as `manytalk-0.7.0-windows-x86_64.zip`, built by the same
script on Windows with the same contents (`manytalk.exe` in place of `manytalk`) and its SHA-256
beside it (ADR-024 E.1). The executable needs no Visual C++ Redistributable. In PowerShell:

```powershell
(Get-FileHash .\manytalk-0.7.0-windows-x86_64.zip -Algorithm SHA256).Hash -eq (Get-Content .\manytalk-0.7.0-windows-x86_64.zip.sha256).Split(' ')[0]   # True
Unblock-File .\manytalk-0.7.0-windows-x86_64.zip                           # only if a browser downloaded the archive: see the SmartScreen note
Expand-Archive .\manytalk-0.7.0-windows-x86_64.zip -DestinationPath .      # unpacks into manytalk-0.7.0-windows-x86_64\
cd manytalk-0.7.0-windows-x86_64
.\manytalk.exe --version                                                   # manytalk 0.7.0 (image format 1, bytecode 2, runtime layout 10)
.\manytalk.exe run --eval '3 + 4'                                          # 7
.\manytalk.exe verify corpus kernel.mtimage                                # "ok: kernel.mtimage matches corpus"
.\manytalk.exe serve                                                       # the browser tools, as above; type stop to stop
```

**SmartScreen.** The archive is unsigned too (the administrator's decision D52). A browser marks a
file it downloaded, and Windows' own extraction passes the mark on to what it unpacks: started from
Explorer, SmartScreen may then say "Windows protected your PC" (More info, then Run anyway).
`Unblock-File` on the zip after checking its digest, the line above, removes the mark before the
extraction. With Smart App Control on, which a fresh installation of Windows 11 may have, Windows
refuses an unsigned program it does not know outright: the archive may then not run at all, and
the one way out is to turn Smart App Control off, which Windows may not let you turn back on
without reinstalling it (ADR-024 E.2).

`manytalk run`, `test` and `serve` find the image in this order: `--image`, `$MANYTALK_IMAGE`,
`build/kernel.mtimage` in the working directory, then `kernel.mtimage` next to the executable;
with none of them they build one into `build/kernel.mtimage` from `corpus/` in the working
directory or next to the executable. So `./manytalk` works from the unpacked directory and through
a symlink into your `PATH`, and a checkout's `build/kernel.mtimage` still wins inside the
repository. Since 0.6 the archive also carries `claude-code/`, the marketplace of the Claude Code
plugin `manytalk`, which the guide installs from the unpacked directory, kept in a
stable place with `manytalk` linked into your `PATH`
([Developing applications with Claude Code](docs/claude-code.md#31-manytalk-in-a-stable-place)).
An image is code — see [SECURITY.md](SECURITY.md) before running `manytalk` in a directory you do
not trust.

## Documentation

- [Getting started](docs/getting-started.md) — from a checkout or the archive to the image, the
  browser tools and editing in the browser, futures, structured concurrency, transactions,
  restricted and broader Level 0 and the collector
- [Web tools](docs/web-tools.md) — the system browser and its editing half, the workspace,
  transcript, processes tool, region and lease inspector and object inspector: URL and token flow,
  protocol ops, security headers, a durable session of two processes per tab, writing the sources
  with `--sources-dir`
- [The command line](docs/cli.md) — every `manytalk` command, option and environment variable,
  with its default and the decision behind it
- [Developing applications with Claude Code](docs/claude-code.md) — the guide (since 0.7; a preview
  in 0.6): Claude Code in a live image of an application project through the plugin `manytalk`
  in `claude-code/` — setup on macOS and Windows, attaching to a running image, the workflow, the
  tools, security and permissions, troubleshooting, recovery —, and the plugin's check and evals
- [Development guide](docs/development.md) — build, test, repository map, work streams
- [Architecture](docs/architecture.md) — load-bearing layouts, kept consistent with the ADRs
- [Architecture decision records](docs/adr/README.md)
- [Roadmap](docs/roadmap.md) — where things stand, what comes next and in which order, what is
  done
- [Decisions](docs/decisions.md) — the administrator's decisions, which the records cite by number
- [Conformance](docs/conformance.md) — how the specification is turned into tests; the
  staged-conformance statement of ManyTalk 0.7, the stage-7 and stage-8 gates and the release
  gate with the collector's checks
- [Programming-model examples](docs/programming-model/README.md) — the §33.6 examples, each an
  executable class with its narrative
- [Compatibility plan](docs/compatibility-plan.md) — classic behaviour the kernel deliberately
  lacks, and the deferred bridges
- [Engine plan](docs/engine-plan.md) — the concurrent collector and the JIT compiler: what is on
  record, what they must honour and in which order they come
- [Glossary](docs/glossary.md) — the specification's vocabulary and ManyTalk's
- [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Changelog](CHANGELOG.md)
- [Third-party notices](THIRD-PARTY-NOTICES.txt) — the licences and copyright notices of the Rust
  standard library, the crates built into it and core's Unicode data, which the `manytalk`
  executable contains, for macOS arm64 and Windows x86_64 (beside [LICENSE](LICENSE); D161)

## License

MIT; see [LICENSE](LICENSE). Beside it, [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) holds
the licences and copyright notices of the Rust standard library, the crates built into it and
core's Unicode data, which the `manytalk` executable contains, for both release targets (the
administrator's decision D161); from 0.7.0 on, each release archive carries the same file beside
its `LICENSE` for its own target (D154). ManyTalk itself links no crates.io crate; the third-party
crates in `Cargo.lock` serve the conformance tests and benches alone and are never shipped.
