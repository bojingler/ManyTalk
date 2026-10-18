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
| M3 Actors | 3 | in progress (started 2026-10-18 with the design round: ADR-017, Proposed, fixes the actor runtime interfaces and the work streams); beside it, ADR-016 §2–3 done (2026-10-18): reference-free values cross every boundary in O(1), and classes declare export projections that failures carry as bounded `ProjectedDescription`s; the actor core (WS-A4) runs actors — spawning, one-way sends and requests as turns in acceptance order, bounded mailboxes, closing, transfer envelopes, `RuntimeDiagnostics actors` and `waitChains` with cycles, idle actors saved in the image; every stage-3 row has its conformance tests (WS-D3: `Conformance-Actors` and example 6), passing under both executors and in a 200-seed soak; primitives that receive application storage go through the access barrier, so a retained alias into a unit an actor owns gains nothing through them (WS-K1); the system services are actors (WS-E4): an asynchronous `Transcript` service (the default reporter of actor failures) and a `SystemChangeNotifier`, and the web listener is an actor with a clean stop (a `stop` line, the end of a piped or terminal input, or the page's `server.stop`) and an actor inspector in the processes tool (665 SUnit tests, 656 passing, 9 skipped without `--features fault-injection`) |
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
target/release/manytalk serve                                  # serve the browser tools on 127.0.0.1, prints the URL; type stop to stop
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
