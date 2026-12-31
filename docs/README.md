# The documents

Each page belongs to one of four layers, and each layer answers one kind of question. The first three describe ManyTalk as it is
now. The last one is the project's memory: it is dated, and what it says was true when it was written.

| Layer | The question it answers |
|---|---|
| [Learn](#learn) | How do I begin? |
| [Use](#use) | How do I write this? |
| [Understand](#understand) | Why does it work like that? |
| [Maintain](#maintain) | How was this decided, built and measured? |

The layers are new, and the pages have only just moved into them. Some long ones still mix two or three kinds: *Getting started*,
*Web tools*, *Developing with Claude Code* and *Conformance* are divided next ([roadmap](maintain/roadmap.md)). A short page at each old
address says where to go, until ManyTalk 1.0.

## Learn

- [Getting started](learn/getting-started.md) — from the archive or a checkout to the image, the browser tools and editing in the
  browser, futures, structured concurrency and transactions

## Use

- [Installing](use/installing.md) — the release archives, unsigned programs on macOS and Windows, where the image is found
- [The command line](use/cli.md) — every `manytalk` command, option and environment variable, with its default
- [Web tools](use/web-tools.md) — the system browser, the workspace, the transcript, and the tools that show processes, regions and
  objects; their addresses, tokens and protocol
- [Developing applications with Claude Code](use/claude-code.md) — Claude Code in a live image of your project: setup, workflow, tools,
  permissions, recovery
- [Compatibility plan](use/compatibility-plan.md) — what classic Smalltalk code finds missing, on purpose or for now
- [Glossary](use/glossary.md) — the words of the specification and ManyTalk's own
- [Releases](use/releases.md) — a line for each
- [Security](../SECURITY.md) — what is protected, what is not, and where to report a weakness

A reference of the language and of the library, written for people, is still missing. The guides in
`claude-code/` are no part of these layers: they are made for a coding agent, dense and complete, and not for reading.

## Understand

- [What is different](understand/what-is-different.md) — ownership, the levels of parallelism, transactions and errors, for somebody who
  knows Smalltalk or another language
- [Programming-model examples](understand/programming-model/README.md) — each an executable class with its story (§33.6)
- [Architecture](understand/architecture.md) — how the runtime is built, in ten parts; each part names its modules and changes with them
- [Background and Technical Overview](understand/history.md) and the [mission statement](../spec/mission_statement.md) — why ManyTalk
  exists
- [The Foundation Specification](../spec/foundation_specification.md), completed by the [Companion](../spec/companion.md) — the language as
  a contract, against which ManyTalk is tested
- [TESSERA's specification](../spec/TESSERA_foundation_specification.md) — remote objects, an extension of ManyTalk. A release archive holds
  this document; the extension itself is in ManyTalk's repository on GitHub, in the directory `tessera/` under the release's tag:
  [its README](../tessera/README.md)

## Maintain

These pages name work slices, decisions by number (D37) and design records (ADR-012).

- [Development guide](maintain/development.md) — build, test, repository map, work streams; and [Contributing](../CONTRIBUTING.md)
- [Roadmap](maintain/roadmap.md) — where things stand, what comes next and in which order, what is done
- [Decisions](maintain/decisions.md) — the administrator's decisions, which the records cite by number
- [Design records](maintain/adr/README.md) (ADRs)
- [Conformance](maintain/conformance.md) — how the specification becomes tests, the statement of what is left out, and the release gate
- [Coverage](maintain/coverage.md) — every requirement of the specification with its tests, generated
- [Changelog](../CHANGELOG.md) · [Credits](../CREDITS.md) · [Third-party notices](../THIRD-PARTY-NOTICES.txt), the licences of what the
  `manytalk` executable contains, for macOS arm64 and Windows x86_64 (beside [LICENSE](../LICENSE))
- Finished studies and plans: [library audit](maintain/archive/library-audit.md),
  [size-sensitivity audit](maintain/archive/size-sensitivity-audit.md), [engine plan](maintain/archive/engine-plan.md)
