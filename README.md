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
| M2 Scheduler and independent concurrency | 2 | in progress (started 2026-10-17; ADR-011 design round, slice 0 and slice 1 landed: the seeded reference executor with checkpoints and deadlock reports, the admission ledger with allocation-free settlement, the wait protocol, `[ ... ] future value`/`awaitOutcome`, `Task` with cancellation capabilities, shared storage as versioned cells, boundary validation, transfer units and endpoints with escrow, claim, abandonment and managed discard, failure publication through the trusted encoder; the M2 corpus protocol — `SharedQueue`, `SharedDictionary`, `Generator`, `TestRunner isolated`, `TransferResult build:`, `thisContext tempNames` — and the §33.6 examples 5, 9, 11, 21, 22; every stage-2 conformance row green in reference mode (stage-2 gate 87 of 87 rows from the plain build, the fault-injection build and the Rust rows); the web server is accept-and-spawn (one task per connection, transcript fan-out through `transcriptTake`) and the browser has a processes tool over `diag.processes`; temporaries are immutable by default, every capture plan is one `under:` argument, and class-side state and global bindings are sealed after the boot phase (ADR-012, ADR-013 and ADR-014 landed); the parallel executor (ADR-011 A.2) runs N workers over one shared heap with the hand-overs of ADR-015 and passes the suite with the reference counts, and the stage-2 gate runs over both executors with a 1000-seed soak of every stage-1 and stage-2 test; M2's exit work (WS-A3) added batch stealing, spawning into idle workers and an idle protocol that polls and then sleeps — 1 ms futures scale 12.0× and 100 µs futures 10.3× on 15 workers, 10 µs futures created by 20 producers 6.1×, while one producer of 10 µs futures stays at 2.0× because creating, awaiting and summing a future costs it about 5 µs —, `Task priority:` with band changes under both executors, `Task execute:on:` with a secondary pool (`--secondary-pool N`), and parallel-safe symbol interning and run-time value-class definition; 545 SUnit tests, 538 passing, 7 skipped without `--features fault-injection`, under either executor; remaining: the owner's decision on the exit criterion for short futures from a single producer) |
| M3 Actors | 3 | planned |
| M4 Structured execution | 4 | planned |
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
target/release/manytalk serve                                  # serve the browser tools on 127.0.0.1, prints the URL
```

Open the printed URL (it carries the per-launch session token): the page opens on a view-only
system browser (packages, classes, protocols, method sources of the live image), with the
workspace and the transcript behind the next menu items.
`scripts/check.sh` runs the build, test, lint and documentation gates.

## Documentation

- [Getting started](docs/getting-started.md)
- [Web tools](docs/web-tools.md) — the system browser, workspace, transcript and processes tools: URL and token flow, protocol ops, security headers, one task per connection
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
