# The documents

## To use ManyTalk

- [Installing](use/installing.md) — the release archives, unsigned programs on macOS and Windows, where the image is found
- [Getting started](learn/getting-started.md) — from a checkout or the archive to the image, the
  browser tools and editing in the browser, futures, structured concurrency, transactions,
  restricted and broader Level 0 and the collector
- [The command line](use/cli.md) — every `manytalk` command, option and environment variable,
  with its default and the decision behind it
- [Web tools](use/web-tools.md) — the system browser and its editing half, the workspace,
  transcript, processes tool, region and lease inspector and object inspector: URL and token flow,
  protocol ops, security headers, a durable session of two processes per tab, writing the sources
  with `--sources-dir`
- [Developing applications with Claude Code](use/claude-code.md) — the guide: Claude Code in a live image of an application project through the plugin `manytalk`
  in `claude-code/` — setup on macOS and Windows, attaching to a running image, the workflow, the
  tools, security and permissions, troubleshooting, recovery —, and the plugin's check and evals
- [Programming-model examples](understand/programming-model/README.md) — the §33.6 examples, each an
  executable class with its narrative
- [Compatibility plan](use/compatibility-plan.md) — classic behaviour the kernel deliberately
  lacks, and the deferred bridges
- [Glossary](use/glossary.md) — the specification's vocabulary and ManyTalk's
- [What is different](understand/what-is-different.md) — ownership, the four levels of parallelism, transactions and errors, each with its
  design record
- [Releases](use/releases.md) — a line for each

## What it is meant to be

- [Background and Technical Overview](understand/history.md) and the [mission statement](../spec/mission_statement.md) — why ManyTalk exists
- [The Foundation Specification](../spec/foundation_specification.md), completed by the [Companion](../spec/companion.md) — the language,
  as a contract that the implementation is tested against
- [TESSERA's specification](../spec/TESSERA_foundation_specification.md) and
  [its design record](maintain/adr/ADR-T01-tessera-remote-objects.md) — remote objects, an extension of
  ManyTalk. A release archive holds these documents, and its `manytalk` the parts under the hood; the
  extension itself is not in the archive but in ManyTalk's repository on GitHub, in the directory
  `tessera/` under the release's tag: [its README](../tessera/README.md)

## Records of the project

These are for whoever works on ManyTalk or wants to know why something is as it is. They name work slices, decisions by number
(D37) and design records (ADR-012), and older ones say what was true when they were written.

- [Development guide](maintain/development.md) — build, test, repository map, work streams
- [Architecture](understand/architecture.md) — load-bearing layouts, kept consistent with the ADRs: an
  index of ten parts in `docs/understand/architecture/`, the heap and the collector
  ([part 5](understand/architecture/heap-and-collector.md)) among them; each part names its modules and
  is updated with them (D194)
- [Architecture decision records](maintain/adr/README.md)
- [Roadmap](maintain/roadmap.md) — where things stand, what comes next and in which order, what is
  done
- [Decisions](maintain/decisions.md) — the administrator's decisions, which the records cite by number
- [Conformance](maintain/conformance.md) — how the specification is turned into tests; the
  staged-conformance statement of ManyTalk 0.11, the stage-7 and stage-8 gates and the release
  gate with the collector's checks
- [Library audit](maintain/archive/library-audit.md) — the corpus against ANSI's protocols and the everyday
  Pharo and VisualWorks selectors, and round L's scope
- [Size-sensitivity audit](maintain/archive/size-sensitivity-audit.md) — where the corpus's size and layout
  change what runs, the headroom of every limit and table at Pharo size and at application size,
  and the size sweep
- [Engine plan](maintain/archive/engine-plan.md) — the concurrent collector and the JIT compiler: what is on
  record, what they must honour and in which order they come
- [Coverage](maintain/coverage.md) — every requirement of the specification with its tests, generated
- [Contributing](../CONTRIBUTING.md), [Security](../SECURITY.md), [Changelog](../CHANGELOG.md)
- [Third-party notices](../THIRD-PARTY-NOTICES.txt) — the licences and copyright notices of the Rust
  standard library, the crates built into it and core's Unicode data, which the `manytalk`
  executable contains, for macOS arm64 and Windows x86_64 (beside [LICENSE](../LICENSE); D161)
- [Credits](../CREDITS.md) — the work of others that ManyTalk stands on
