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
| M6 Closed parallel transactions | 6 | done (2026-10-23): `Transaction atomicNested:`, a closed child transaction inside a transaction; `parallelCollect:`, `parallelDo:` and the reductions inside a transaction, their invocations closed child transactions — members of a family established in logical order, each with a witness of the reads and the authority verdicts its evaluation depends on —, later members running ahead of their turn as candidates within a speculation window (`--speculation-window`, 16 by default) and promoted or re-executed at their turn, a failed member's sibling cancellation derived only after its establishment, whole-outer-attempt retry when an established outcome loses its justification, failures across child boundaries; plans' borrows and allocation leases inside transactions as transaction-local grants returned at each member's establishment; families as trees in the web tools' provisional-attempts view; the §33.6 examples 4, 15 and 24–26; a `stateright` model check of the family protocol (ADR-020); M6's costs measured, the owner's scaling target met (100 µs bodies inside one transaction 7.95× on 15 workers); every stage-1 to stage-6 row passing under both executors, with a 1000-seed soak; 1266 SUnit tests, 1222 passing, 44 skipped; the stage-6 gate passing with all 277 rows |
| M7 First outcome: ManyTalk 0.1 for macOS | — | done (2026-10-28): ManyTalk 0.1 — the reference language, stages 1 to 6 under both executors with Level 0 disabled, and a staged-conformance statement whose every refusal is tested (`StagedConformance current` in the image); the in-image compiler, `Kernel-Compiler`, at the bootstrap fixpoint over the whole corpus (`manytalk verify --fixpoint`, 0 differences in about 20 s on 15 workers); code modification through one writer, `PackageManager` — methods, packages and classes of every kind defined at run time, a class header classified before it is saved (§28.6.1), new versions with the old class retired and its values kept —; the class-side forms `local`, `dynamic` and `once` with `WriteOnce` and `SharedCache`; the editing browser with an inspector, the diagnostics and an error-report viewer, a divider between a class's definition and its comment, `serve --open` and `--sources-dir`; the §34.4 baseline of every category, measured on the release candidate and re-checked on the release tree, with `#[inline]` on the heap accessors, the ASCII kind and a worker-local batch of subdivision records among its decisions — G.5's 10 µs bodies 10.26× on 15 workers, 100 µs bodies inside one transaction 8.81×, 10 µs bodies inside one transaction 5.72× against the owner's 8× (D38: checked at 5× on the release machine, the levers to M8) —; runtime layout version 9; the archive `manytalk-0.1.0-macos-arm64.tar.gz`; 1606 SUnit tests, 1562 passing, 44 skipped under each executor; the release gate passing every step, with all 286 rows of stages 1 to 6 over 1000 seeds; a clean installation from GitHub on a second machine, an Apple M3 Ultra, passing every step there but the bench rerun of D38's row, whose check binds the release machine (D39); ADR-021 accepted as built (2026-10-28, D39) |
| M8 Restricted Level 0 as a flagged experiment | 7 | in progress (started 2026-10-28): the design record [ADR-022](docs/adr/ADR-022-m8-restricted-level0-runtime-interfaces.md), Proposed, its twelve questions decided by the owner (D40); slice M8.0 merged (2026-10-29): the session flag `--level0`, off by default and read into the session (`RuntimeDiagnostics levelZeroMode`), and the vocabulary round 1 builds on — nothing speculates yet, and with the flag off nothing changes; round 1 with eight slices, among them durable browser sessions by the owner's decision D42; its documentation slice WS-H2.1 merged (2026-10-29: the documents' plan for the release, the architecture's Level 0 section, the glossary's terms); WS-D8.1 merged (2026-10-29: the statement's Level 0 row, the stage-7 plan and the skipped `Conformance-LevelZero` skeletons, the test runner's soak line, per-test budget and leftover-turn report, the baseline's machine line); WS-E9.0 merged (2026-10-29: durable browser sessions — a reload reattaches to its session, the tools keep answering during an evaluation, which the Processes view cancels); the weak-reference design record [ADR-023](docs/adr/ADR-023-weak-references.md) merged Proposed (2026-10-29, the owner's decision D44: W1 the corpus concept, W2 the runtime), its eleven questions decided by the owner (2026-10-30, D47: values refused by weak structures, the test runner's close of idle actors ended by W2's reclamation, the release 0.2.0 whether or not the flag is kept); WS-B8.1 merged (2026-10-30: a literal `under:` plan built once in both compilers — a future under an empty plan 2.50 µs against 13.50 —, and `manytalk inspect`'s census of the methods restricted Level 0 may speculate by their bytecode); WS-L1.1 merged (2026-10-30: restricted Level 0's mechanism behind `--level0` — a send of a pure method may run as a speculative attempt on a helper worker, the answers the flag-off answers; 32 of the stage-7 conformance tests run; with the flag off the costs inside the measurements' spread; the 4-way kernel of 100 µs bodies 1.76–1.87× on 15 workers, under the go/no-go's 2×, its lever named for the next slices); WS-A12.2 merged (2026-10-30: the grant table's range index — a member of a 10 000-member structured operation costs what it costs at 2 000, the whole operation 107 ms against 1 379); WS-A12.1 merged (2026-10-30: D38's three levers for 10 µs bodies inside one transaction — drivers waiting with the supply raised, members settled by their establisher, a lock-free claim word — built, measured on 15 workers and not kept, none moving the row beyond its spread; the row's check, at least 5×, holds at 5.6×); WS-P2.1 merged (2026-10-30: the flag-off §34.4 baseline's pass 1 on M8.0's base — every check holds, 9.99×, 8.41× and 5.76× cold, 10.73×, 8.57× and 5.76× warm, `baseline_check.py` reporting the warm numbers beside the checks —, and `level0_costs`, the bench of restricted Level 0's costs and gains; with the flag on and nothing speculated the `Plain` loop costs 0.69 % more, inside the go/no-go's 2 %); round 1 complete (2026-10-30, main c75a80c), the owner closing the 8× target of 10 µs bodies inside one transaction for 0.2, its check staying at least 5× (D46); round 2 running (2026-10-30); WS-B8.2 merged (2026-10-30: the in-image compiler's literals cost time linear in their length whatever their characters — a 64 KB string literal beginning with é parses in 53 ms where it took 2.3 s —, the compiled methods unchanged); WS-W1.1 merged (2026-10-30: weak references' corpus concept — `WeakArray`, `WeakIdentitySet`, `Ephemeron` and `WeakIdentityKeyDictionary`, their contract final while every entry is still held strongly, a value refused at the store (D47) —, every class reader refusing the weak shapes until the runtime clears them); WS-E9.1 merged (2026-10-30: the browser's Implementors and Senders — a Method menu and a selector's context menu listing the methods that define or send a selector, answered from a selector index that `PackageManager` keeps exact as it applies changes —, and `manytalk inspect` in 0.3 s where it took 12.5 s in a debug build); WS-L1.2 merged (2026-10-30: restricted Level 0's policy and its deterministic form — the predictor credits the overlap of what an attempt ran while its owner was busy, a suppressed method counts down in the method cache, `RuntimeDiagnostics withoutLevelZeroDo:`, Level 0 attempts listed by `RuntimeDiagnostics attempts`, holds at a helper's checkpoints for the deterministic tests, 40 of the stage-7 conformance tests running —; on 15 workers the 4-way kernel of 100 µs bodies 3.09–3.26× and the 8-way 3.11–3.14×, the thrash workload 1.01×, the idle loop under the flag 2.08 % against the go/no-go's 2 %, its lever named; WS-P2.2's table decides); WS-A12.3 merged (2026-10-30: retired region tags issued again once a full collection's census proves that no live object carries them, the free tags before the budget's high-water mark grows — on 15 workers 90 305 of 100 000 tags returned during allocating callbacks —, the collector's pauses over live heaps unchanged within 0.3 %, a collection during allocating futures about 0.2 ms longer, `RuntimeDiagnostics tagBudget` counting the reissued tags); WS-E9.2 merged (2026-10-30: the Processes view's Workers column by the owner's decision D43 — per process the workers running it, its speculative attempts and its structured operations' members, with a busy-of-total line —, the session's actors listed with Close, the inspector's elements paged, Level 0's attempts marked among the provisional attempts; the tool operations M7 left unavailable all built); WS-D8.2 merged (2026-10-30: the stage-7 gate — restricted Level 0's workloads in eight families, a differential check of every test's outcome, 65 tests' pass traces and the workloads' digests under the flag against the reference executor without it, `scripts/stage7-gate.sh`, and the release gate's stage-7, `--level0`, durable-session, `--cancel` and `--workers` steps; all 47 of the stage-7 conformance tests running, the gate passing every step over 100 seeds); WS-L1.3 merged (2026-10-30: the idle row's two levers measured on a quiet machine and not kept — there the idle loop under the flag costs 0.00–0.26 %, the 2.08 % of L1.2's hold that session's noise); WS-W2.1 merged (2026-10-30: weak references made weak, at runtime layout version 10 — a `WeakArray` or `WeakIdentitySet` in a private region forgets an identity object nothing else reaches at the next collection, and holds strongly in region 0, in a shared or lent region and while its owner is inside a transaction attempt; reflection too refuses a value in a weak slot (D47); images of layout 9 are rebuilt; the collector's root rows 0.3–1.9 % dearer, its pauses over heaps without weak objects unchanged); WS-W2.2 merged (2026-10-31: ephemerons — an `Ephemeron`'s value part lives exactly as long as its key is reached from elsewhere, `WeakIdentityKeyDictionary` forgetting the entries of unreached keys —, a sixth format kind at the same layout 10; a collection over 10⁵ ephemerons within 1.53× of the same heap held strongly, linear in the pairs, a heap without ephemerons and the `Plain` loop unchanged); WS-P2.2 merged (2026-10-31: restricted Level 0's win measured, the go/no-go table for the owner's decision — on 15 workers the 4-way kernel of 100 µs bodies 3.15–3.45× and the 8-way 5.10–5.53× against 2× and 3×, the idle cost below zero against 2 %, the thrash workload within 1.02× against 1.5×, the flag-off checks holding at 10.19×, 9.10× and 5.81× —; 10 µs bodies gain nothing by default, and the corpus's own tests run 10–12 % longer under the flag); WS-L1.4 merged (2026-10-31: a send that finds its process's attempt table full runs inline at once — such a send costs 50 ns rather than 92 — and the predictor's floor at 15 µs, so that the 8-way kernel of 10 µs bodies gains 1.86× on 15 workers; the attempt counts' gauge proven exact); WS-W2.3 merged (2026-10-31: the runtime's weak structures — the symbol table drops a Symbol nothing else reaches and stays compact, and an idle actor nothing reaches is reclaimed at the next collection, a spawn that finds the actor table full collecting once —, so `manytalk test` no longer closes each test's idle actors (the owner's decision D47); the stage-3 soak 1.6 % longer on the tests both builds run, a collection of a small heap up to 0.28 ms longer); WS-H2.2 merged (2026-10-31: the documents of the release written from round 2's reports — the staged-conformance statement of 0.2, getting-started's restricted Level 0, the web tools, the security model with 0.2.x the supported series (D45), the contribution gates, the architecture's weak references —; the CHANGELOG's cut and the version 0.2.0 wait for round 3); round 2 complete (2026-10-31); two more items earmarked for 0.2.0 by the owner (D48): a review of the corpus for Level 0 and a Windows version; the go/no-go (D49, 2026-10-31): the flag kept, off by default; WS-L1.5 merged (2026-10-31: restricted Level 0's own penalties lowered — a refused candidate teaches the predictor, a loop of independent sends in a long-lived frame keeps speculating (2.34× where it ran 1.01×), the four-way kernel of 10 µs bodies 1.46–1.51× on 15 workers where it gained nothing —, and a per-method attribution of the flag's costs, a measuring build never shipped); WS-C9.1 merged (2026-10-31: the corpus reviewed for restricted Level 0 — three walks of the image sort only the classes they keep, the corpus's tests 4.2 % faster without the flag and 6.4 % faster with it, the flag's cost on them 7.9 % where it was 10.6 % —, the owner's question answered: a better runtime, not a language mechanism); the review's question decided (D51, 2026-11-01): no hint and no compiler analysis, the runtime's levers in slices WS-L1.6 (round 3) and WS-L1.7 (after 0.2.0); the Windows version's design record [ADR-024](docs/adr/ADR-024-windows-version.md) merged Proposed (2026-10-31), its five questions decided (D52, 2026-11-01): Windows' foreign calls in a small platform crate of their own, the archive unsigned, verified by a `git clone` and the full release gate on the owner's x86_64 machine; WS-P2.3 merged (2026-11-01: the §34.4 baseline of 0.2.0 on the release candidate — every check holding, on the release tree 10.07×, 9.20× and 5.73× cold, 10.83×, 8.88× and 5.62× warm, `tools/baseline_check.py` green with and without `--with-benches` —, and restricted Level 0's numbers beside it: on 15 workers the 4-way kernel of 100 µs bodies 3.1×, the 8-way 5.1×, the 4-way and 8-way of 10 µs bodies 1.5× and 2.0×, an attempt 0.89 µs on one worker and 1.36 µs on 15, the idle cost −2.3 to +0.4 %, the thrash workload 0.97–1.00×, and on the tests both settings pass the corpus's own tests 4.7 % and the soak's selection 9.3 % longer under the flag) |

ManyTalk 0.2 implements the reference language — stages 1 to 6 under both executors, Level 0
disabled — in every execution without `--level0`, and with `--level0`, off by default, restricted
Level 0 (stage 7): sends of pure methods run ahead on helper workers, their results deferred
references the caller resolves at first use, checked by the differential oracle and the two stage-7
rows. It leaves out broader Level 0 (stage 8), replay, public `become:`, unrestricted native
integration, describers, persisted non-quiescent images, parcels, a debugger, platforms other than
macOS on Apple Silicon and Windows on x86_64, and remote access, each refused before effect with a
test: see the staged-conformance statement in
[docs/conformance.md](docs/conformance.md#the-staged-conformance-statement-of-manytalk-02), of which
the image carries its own copy, `StagedConformance current`. Restricted Level 0's gain is on several
independent pure sends inside one method — on 15 workers 3.1× for four of 100 µs and 5.1× for eight,
1.5× and 2.0× for four and eight of 10 µs —, while loops, collections and transaction-heavy code
gain nothing in 0.2, and code that only looks pure pays: the corpus's own tests run 4.7 % longer
under the flag (ADR-022 G.3; the section "ManyTalk 0.2: restricted Level 0 behind `--level0`
(pass 3 …)" of `crates/mt-conformance/benches/RESULTS.md` in the repository). ManyTalk 0.2's §34.4
performance baseline is measured with the flag off — every category, with the release gate's three
checks — in the last of that file's sections "ManyTalk 0.2: the §34.4 baseline …", the flag's
numbers in their sibling sections "ManyTalk 0.2: restricted Level 0 behind `--level0` …", whose
headings do not name the baseline (ADR-022 G.1). See [docs/roadmap.md](docs/roadmap.md) for scope
and exit criteria of every milestone.

## What is different

- **Ownership-controlled storage.** Possession of a reference and authority to access it are
  separate; every protected access is checked against the current logical process.
- **Four levels of parallelism.** Implicit ordered speculation (Level 0; since 0.2 its restricted
  form, speculative pure prefetch, behind `--level0`, off by default), futures, structured task
  scopes and parallel collections, and tasks and actors — each with explicit semantics.
- **Values and identities.** `Object` splits into `ValueObject` and `IdentityObject`; value
  equality and hashing are runtime-protected, not application methods.
- **Transactions with execution-state rollback** and safe failure export across abort
  boundaries.
- **Immutable by default.** Temporaries are assign-once bindings unless declared `var`,
  class-side state is sealed after its class's initialisation, and every capture or authority plan
  is one explicit value passed with `under:` — what crosses a process boundary, and who may change
  shared state, is visible in the source (ADR-012 to ADR-014, accepted and
  implemented 2026-10-17).
- **Headless by default.** The image serves its own browser-based tools.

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
target/release/manytalk test                                    # the image's SUnit suite, one process per test under the reference executor: every test passes or is skipped, none fails; seconds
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
come back. `run`, `test` and `serve` take `--level0` to run restricted Level 0, off by default
([Getting started](docs/getting-started.md), section 11).
`scripts/check.sh` runs the build, test, lint and documentation gates.

## The release archive

ManyTalk 0.2 for macOS on Apple Silicon also comes as `manytalk-0.2.0-macos-arm64.tar.gz`, built by
`scripts/package.sh` with its SHA-256 beside it and attached to the repository's release `v0.2.0`
(ADR-021 G.1): the `manytalk` binary, a `kernel.mtimage` built from the `corpus/` it also carries,
and this documentation — no installer, nothing to build. Its runtime layout is 10 (ADR-023 D.2):
`verify` refuses an image of 0.1, and `run`, `test` and `serve` do not compare the layout, so
rebuild such an image — a checkout's `build/kernel.mtimage` among them — with `manytalk build`
before a 0.2 binary runs it.

```sh
shasum -a 256 -c manytalk-0.2.0-macos-arm64.tar.gz.sha256   # "manytalk-0.2.0-macos-arm64.tar.gz: OK"
tar xzf manytalk-0.2.0-macos-arm64.tar.gz                   # unpacks into manytalk-0.2.0-macos-arm64/
cd manytalk-0.2.0-macos-arm64
xattr -dr com.apple.quarantine .                            # only if a browser downloaded the archive: see the Gatekeeper note
./manytalk --version                                        # manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 10)
./manytalk run --eval '3 + 4'                               # 7 — the image is found next to the executable, no --image needed
./manytalk verify corpus kernel.mtimage                     # "ok: kernel.mtimage matches corpus": the image was built from these sources
./manytalk serve                                            # the browser tools, as above
```

**Gatekeeper.** The archive is unsigned and not notarised (the owner's decision D37, question 15).
A copy that a browser downloaded carries macOS's quarantine attribute, and Gatekeeper then refuses
to run `manytalk` ("cannot be opened because the developer cannot be verified" or "Apple could not
verify …"). Either remove the attribute from the unpacked directory after checking the digest —
`xattr -dr com.apple.quarantine manytalk-0.2.0-macos-arm64`, the line above — or, after the first
refusal, allow it under System Settings › Privacy & Security ("Open Anyway") and run the command
again. A copy fetched with `curl` or `git`, or built from source as above, carries no quarantine
attribute.

For Windows 11 on x86_64 it comes as `manytalk-0.2.0-windows-x86_64.zip`, built by the same
script on Windows with the same contents (`manytalk.exe` in place of `manytalk`) and its SHA-256
beside it (ADR-024 E.1). The executable needs no Visual C++ Redistributable. In PowerShell:

```powershell
(Get-FileHash .\manytalk-0.2.0-windows-x86_64.zip -Algorithm SHA256).Hash -eq (Get-Content .\manytalk-0.2.0-windows-x86_64.zip.sha256).Split(' ')[0]   # True
Unblock-File .\manytalk-0.2.0-windows-x86_64.zip                           # only if a browser downloaded the archive: see the SmartScreen note
Expand-Archive .\manytalk-0.2.0-windows-x86_64.zip -DestinationPath .      # unpacks into manytalk-0.2.0-windows-x86_64\
cd manytalk-0.2.0-windows-x86_64
.\manytalk.exe --version                                                   # manytalk 0.2.0 (image format 1, bytecode 2, runtime layout 10)
.\manytalk.exe run --eval '3 + 4'                                          # 7
.\manytalk.exe verify corpus kernel.mtimage                                # "ok: kernel.mtimage matches corpus"
.\manytalk.exe serve                                                       # the browser tools, as above; type stop to stop
```

**SmartScreen.** The archive is unsigned too (the owner's decision D52). A browser marks a file it
downloaded, and Windows' own extraction passes the mark on to what it unpacks: started from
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
repository. An image is code — see [SECURITY.md](SECURITY.md) before running `manytalk` in a
directory you do not trust.

## Documentation

- [Getting started](docs/getting-started.md) — from a checkout or the archive to the image, the
  browser tools and editing in the browser, futures, structured concurrency, transactions and
  restricted Level 0
- [Web tools](docs/web-tools.md) — the system browser and its editing half, the workspace,
  transcript, processes tool, region and lease inspector and object inspector: URL and token flow,
  protocol ops, security headers, a durable session of two processes per tab, writing the sources
  with `--sources-dir`
- [Development guide](docs/development.md) — build, test, repository map, work streams
- [Architecture](docs/architecture.md) — load-bearing layouts, kept consistent with the ADRs
- [Architecture decision records](docs/adr/README.md)
- [Roadmap](docs/roadmap.md)
- [Conformance](docs/conformance.md) — how the specification is turned into tests; the
  staged-conformance statement of ManyTalk 0.2, the stage-7 gate and the release gate
- [Programming-model examples](docs/programming-model/README.md) — the §33.6 examples, each an
  executable class with its narrative
- [Compatibility plan](docs/compatibility-plan.md) — classic behaviour the kernel deliberately
  lacks, and the deferred bridges
- [Glossary](docs/glossary.md) — the specification's vocabulary and ManyTalk's
- [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Changelog](CHANGELOG.md)

## License

MIT; see [LICENSE](LICENSE).
