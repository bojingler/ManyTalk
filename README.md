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
| M5 Transactions | 5 | in progress: ADR-019 proposes M5's runtime interfaces and its streams, and the owner decided all nine of its questions on 2026-10-20 (among them the twelve transaction-local-grant rows re-staged to stage 6, `Transaction atomic:`, one TM in both executors, and — through a revision of the Foundation's §18.1 — a `Warning` or `Notification` unhandled inside a transaction staying inside unless a handler there forwards it); round 1 is complete: the vocabulary (runtime layout version 7, the access modes, the attempt record, every primitive's transaction class), `Transaction atomic:` over owned state with its abort boundary, undo log, commit and rollback, TL2 over `SharedStorage` cells inside and outside transactions with internal retry, backoff and cancellation at the retry point, failure export across the abort boundary (typed reconstruction, `TransactionFailure`, a reserved failure under exhaustion), `AccessSuspended` with the waiting forms `awaitAt:` and `awaitAt:put:` inside and outside transactions, the effect gate (`TransactionEffectError` before any effect), the boundary's rule for warnings and notifications, `afterCommit:` and code changes dooming attempts, the web tools' *Provisional attempts* view, examples 16–19 with `SharedDictionary` and `SharedQueue` updates under `Transaction atomic:`, and an audit of the runtime's trusted accessors; round 2 has brought globals and class-side state under their orecs inside transactions and out, waits on transaction-local grants (a bytecode access parks until the grant returns), shared regions of ordinary objects (`SharedRegion create`, allocation by selection, lending through the management capability, compound updates under `Transaction atomic:`), failure descriptions read in the attempt's view (a projection's read that a concurrent commit invalidates retries the attempt instead of exporting), shared regions in the web tools' region and lease inspector, and the commit clock decided by measurement (one clock ticked by writing commits stays: without the tick disjoint commits ran twice as fast, but contended ones aborted or re-read half as often again) with the §34.4 costs of transactions measured; a fix keeps `manytalk serve` serving beside work an evaluation leaves parked for good (a blocking-service completion no longer looks like a deadlock while it is handed over to its process); all 39 stage-5 rows passing; 1117 SUnit tests, 1081 passing, 36 skipped without `--features fault-injection`; round 2 is complete; still to come: the stage-5 gate and M5's close (round 3) |
| M6 Closed parallel transactions | 6 | planned |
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
