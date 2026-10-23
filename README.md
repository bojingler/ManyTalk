# ManyTalk

ManyTalk is a parallel Smalltalk: several CPU cores execute Smalltalk `Process` instances
simultaneously inside one image. Images are headless and expose a web application for
interaction. The first outcome is a Smalltalk image corpus and a VM for macOS.

If you are intrested in the motivation and history of the project, please visit [Background and Technical Overview](docs/history.md)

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
| M6 Closed parallel transactions | 6 | in progress: ADR-020 (Proposed, 2026-10-21; its questions decided by the owner, D35) fixes the runtime interfaces — `Transaction atomicNested:`, transaction-compatible collections and reductions as families of closed children, ordered establishment with the authority verdicts each child depends on recorded in its witness, whole-outer-attempt retry, transaction-local grants for families — and M6's streams; built so far (2026-10-22): the vocabulary (slice M6.0, nothing behaving differently yet), a `stateright` model check of the family protocol (WS-T4.0: 16 354 478 states at its full bound, no defect in the design), the family's transactional memory — the layered redo, the frozen views, validation and the fold — held to that model by a threaded harness (WS-T4.1), transaction-local grants that know their family, their verdicts recorded with their deciders (WS-A10.1), the stage-6 plan with a test for every row, each skipping until its slices merge (WS-D6.1), `Transaction atomicNested:` inside a transaction (WS-T3.1: F-34.3-219 to 223 run), and `parallelCollect:`, `parallelDo:` and the reductions inside a transaction, their invocations closed child transactions run one at a time and established in logical order (WS-F4.1: thirteen more stage-6 rows run), and children's failures placed in the domain they belong to after the child's abort, the reserved failure armed only when it is delivered (WS-X2.1: F-34.3-103, C-6-006 and F-34.3-222's placement leg run), and those operations' plans granting inside a transaction — transaction-local borrows and allocation leases held by the invocations and returned at each member's establishment, deferred explicit returns, temporary footprints (WS-A10.2: seventeen more stage-6 rows run), and the programming-model examples 4, 15 and 26 — an inserted node and a recursive construction rolled back with their failed children, and §20.13's counterexample: transaction order is no access authority (WS-C7.1: E-33.6-04, 15, 26 and R-4.22.11-02 pass); every slice of round 1 built; round 2: the families in the provisional-attempts view — a family's members listed as a tree under their parent's attempt with the family's counts, each marked head or candidate, a candidate outcome provisional until established, transaction-local grants shown only as diagnostics (WS-E7.1), and the candidate's view and its witness in the transactional memory — reads recorded by datum, validated against the predecessors' writes at the member's establishment or its promotion (WS-T4.2), and the window — later members run ahead of their predecessors' establishment as candidates (`--speculation-window`, 16 by default), promoted or re-executed at their turn, a candidate's nested admission and its access to a preceding position's grant waiting for its turn, every member polling its transaction's doom once per quantum (WS-F4.2: the nine M6b rows' tests run), and the programming-model examples 24 and 25 — a later invocation's failure detected at once but established and answered only after an earlier, long-running invocation's outcome, and one batch's established failures varying with the schedule while their order does not (WS-C7.2: E-33.6-24 and 25 pass), and M6's measurements — the relabel of each member's chunks made a merge instead of a sort of the parent's whole list, so the default window is no longer slower than serial readiness, and ADR-020 Q measured for the owner, who sets M6's scaling target next: inside one transaction G.5's bodies reach 0.58× the inline loop with 1 µs bodies, 2.44× with 10 µs and 7.95× with 100 µs, bounded by the operation's owner establishing in order (WS-F4.3), and every stage-6 row passing under both executors, under collector stress and over 300 reference seeds, with the stage-6 gate as one command — `scripts/stage6-gate.sh`, all 277 rows of stages 1 to 6 over 100 seeds — and the family's opacity tested in the image (WS-D6.2); round 3, the 1000-seed gate, the browser checks and M6's close, remains |
| M7 First outcome: ManyTalk 0.1 for macOS | — | planned |

Level 0 (ordered speculation, spec stages 7–8) is deferred past the first outcome. See
[docs/roadmap.md](docs/roadmap.md) for scope and exit criteria of every milestone.

## What is different

- **Ownership-controlled storage.** Possession of a reference and authority to access it are
  separate; every protected access is checked against the current logical process.
- **Four levels of parallelism.** Implicit ordered speculation (Level 0), futures, structured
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
- **Headless by default.** The image serves its own browser-based tools.

## Quickstart

```sh
cargo build --release
target/release/manytalk build corpus -o build/kernel.mtimage   # compile the corpus into an image (≈ 20 ms)
target/release/manytalk run --eval '100 factorial'             # evaluate an expression in that image
target/release/manytalk run --eval '([ 3 + 4 ] future) value'  # spawn an independent child, await its result (seeded reference scheduler)
target/release/manytalk inspect build/kernel.mtimage           # describe the image
target/release/manytalk verify corpus build/kernel.mtimage     # prove the image matches the sources
target/release/manytalk test --coverage -o build/results.json  # run the image's SUnit suite, write the results
target/release/manytalk test --parallel                        # the same suite on cores − 1 worker threads over one shared heap
target/release/manytalk serve                                  # serve the browser tools on 127.0.0.1, prints the URL; type stop to stop
```

Open the printed URL (it carries the per-launch session token): the page opens on a view-only
system browser (packages, classes, protocols, method sources of the live image), with the
workspace and the transcript behind the next menu items.
`scripts/check.sh` runs the build, test, lint and documentation gates.

## Documentation

- [Getting started](docs/getting-started.md)
- [Web tools](docs/web-tools.md) — the system browser, workspace, transcript, processes tool and region and lease inspector: URL and token flow, protocol ops, security headers, one task per connection
- [Development guide](docs/development.md) — build, test, repository map, work streams
- [Architecture](docs/architecture.md) — load-bearing layouts, kept consistent with the ADRs
- [Architecture decision records](docs/adr/README.md)
- [Roadmap](docs/roadmap.md)
- [Conformance](docs/conformance.md) — how the specification is turned into tests
- [Compatibility plan](docs/compatibility-plan.md) — classic behaviour the kernel deliberately lacks, and the deferred bridges
- [Glossary](docs/glossary.md) — the specification's vocabulary
- [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Changelog](CHANGELOG.md)

## License

MIT; see [LICENSE](LICENSE).
