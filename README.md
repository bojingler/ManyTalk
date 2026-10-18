# ManyTalk

ManyTalk is a parallel Smalltalk: several CPU cores execute Smalltalk `Process` instances
simultaneously inside one image. Images are headless and expose a web application for
interaction. The first outcome is a Smalltalk image corpus and a VM for macOS.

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
| M4 Structured execution | 4 | in progress: first slice done (2026-10-18) — a terminated actor's record is reclaimed once nothing refers to it and its slot is reused under a new generation, so `--ledger-actors` bounds the actors that exist at once, references of reclaimed actors stay terminated, and `RuntimeDiagnostics actors` lists the actors that exist (ADR-017 amendment, runtime layout version 4); the stage-3 soak is linear in its seeds again (WS-K2: `String >> at:` read in place, a queue's `OrderedCollection` bounded; ADR-017 fix notes); the design round's ADR-018 (Proposed) fixes the runtime interfaces of grants, allocation leases, task scopes, parallel collections and reductions, and the work streams; slice M4.0 lands its vocabulary — 48-bit pids, runtime layout version 5, the ledger's lease and scope types, the authority tables held by id with retired tags and a tag budget, the shared boundary signatures, the structured primitives registered failing and the `Kernel-Structured` skeleton; `assert:equals:` describes only a failure, so the suite runs in under 2 s, schedule scripts bind the *n*-th arrival of a role, `close` arrives at an `#actorClosed` checkpoint after the transition, and the 75 stage-4 rows are planned, the 62 of the conformance packages with test skeletons that skip until their streams land (WS-D4); grants and borrows (WS-A6): the grant table and the barrier's slow path — owners suspended, holders admitted, writes under a lease validated and never cached —, ranges decided per slot, shared-storage grants accepted inside a world stop, compound acceptance and allocation-free returns, disjoint plans, sequential lending, delegation, `BorrowLease` handles and the lease diagnostics, ready for WS-F3's structured operations; allocation leases (WS-A8): fresh subdivisions selected with `allocateDuring:` — their holder alone admitted, the objects the runtime creates kept in the home region, every reference a primitive copies validated —, redelegation within a depth, consolidation by ending without relabelling an object, the explicit return, one quota per lease tree with `ResourceExhausted` in the allocating process, and temporary footprints over a lease's fresh storage that its builder lends, ready for WS-F3.6's plans; WS-A7 makes children cheaper — every `Process` object is runtime-protected, a child's region is created at its first allocation from a tag credit its admission secured, the regions of forgotten processes and reclaimed actors retire in batches without changing a verdict, so a long run keeps only its live regions, and a collection's invocations are started by scheduler drivers, which run them on their own workers — G.5's exit measurement passes: 10 µs callbacks of one `parallelCollect:` reach 10.3× on 15 workers and cost 0.54 µs each on one (WS-A7.3) —, and the units a gone owner left sealed and every managed discard retire too, so a soak's live regions no longer grow with its transfers (WS-A7.4); task scopes, parallel collections, reductions and transfer collections run (WS-F3), with plans (WS-F3.6): forks and collections borrow and allocate under their `under:` plans, all or none with the operation, each child holding its leases in its `ChildAuthority`, a read-only footprint one grant for a whole collection, sequential lending in input order, a builder redelegating while it allocates, and structured work inside actor turns; the web tools gain a region and lease inspector (WS-E5): a Regions view of the regions a session's evaluations created, with their registrations and grants, and of the image's leases and structured operations as diagnostics; sleeps under `manytalk serve` and `manytalk run` last their duration in real time, the virtual clock staying `manytalk test`'s (WS-K3); 61 of the 75 stage-4 rows pass under both executors over 100 seeds and F-34.3-137's test runs since WS-A8.5 (WS-D4, round 2); the remaining 13 — the §33.6 examples 1–3, 8, 12–14, 23 and 27–29 and the patterns of §4.22.12.5 (`TreeBuilder`) and §4.23.9 — have their tests and narratives (WS-C5), the kernel sorts with `parallelSort:` over read-only slices, `TestRunner isolated` runs each test as the fork of a task scope, plans are composed under a selected lease, and `manytalk lint` rewrites the specification's M4 plan selectors; 896 SUnit tests, 868 passing, 28 skipped (all of them without `--features fault-injection`, where every test passes) |
| M5 Transactions | 5 | planned |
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
