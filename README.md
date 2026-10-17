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
| M1 Executable reference core | 1 | in progress |
| M2 Scheduler and independent concurrency | 2 | planned |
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
- **Headless by default.** The image serves its own browser-based tools.

## Quickstart (planned interface; available from milestone M1)

```sh
cargo build --release
manytalk build corpus/ -o build/kernel.mtimage   # compile the corpus into an image
manytalk test                                     # run the conformance suite
manytalk serve                                    # open the web tools on 127.0.0.1
```

Until then, `scripts/check.sh` runs the build, test, lint and documentation gates.

## Documentation

- [Getting started](docs/getting-started.md) (from M1)
- [Development guide](docs/development.md) — build, test, repository map, work streams
- [Architecture](docs/architecture.md) — load-bearing layouts, kept consistent with the ADRs
- [Architecture decision records](docs/adr/README.md)
- [Roadmap](docs/roadmap.md)
- [Conformance](docs/conformance.md) — how the specification is turned into tests
- [Glossary](docs/glossary.md) — the specification's vocabulary
- [Contributing](CONTRIBUTING.md), [Security](SECURITY.md), [Changelog](CHANGELOG.md)

## License

MIT; see [LICENSE](LICENSE).
