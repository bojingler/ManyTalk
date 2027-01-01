# The documents

Each page belongs to one of four layers, and each layer answers one kind of question. The first three describe ManyTalk as it is
now. The last one is the project's memory: it is dated, and what it says was true when it was written.

| Layer | The question it answers |
|---|---|
| [Learn](#learn) | How do I begin? |
| [Use](#use) | How do I write this? |
| [Understand](#understand) | Why does it work like that? |
| [Maintain](#maintain) | How was this decided, built and measured? |

The layers are new, and the pages have only just moved into them. Some long ones still mix two or three kinds: *Conformance* is
divided next ([roadmap](maintain/roadmap.md)). A short page at each old
address says where to go, until ManyTalk 1.0.

## Learn

Eleven steps of 15 to 35 minutes, each building on the one before. You should know some programming language, but no Smalltalk.

1. [The first expression](learn/01-the-first-expression.md)
2. [Your first class](learn/02-your-first-class.md)
3. [Everyday words](learn/03-everyday-words.md)
4. [Several things at once](learn/04-several-things-at-once.md)
5. [Lending an object](learn/05-lending-an-object.md)
6. [A group of tasks](learn/06-a-group-of-tasks.md)
7. [When something goes wrong](learn/07-when-something-goes-wrong.md)
8. [Transactions](learn/08-transactions.md)
9. [Actors](learn/09-actors.md)
10. [Your own application, with tests](learn/10-your-own-application.md)
11. [Working with Claude Code](learn/11-working-with-claude-code.md)

## Use

- [Installing](use/installing.md) — the release archives, unsigned programs on macOS and Windows, what is missing on Linux, where the image is found
- [The language](use/language.md), beside standard Smalltalk — the differences in a table, temporaries, errors and restarts; and its pages on
  [source text](use/language/source-text.md), [classes](use/language/classes.md), [value classes](use/language/values.md),
  [class-side state](use/language/class-side.md) and [packages and files](use/language/packages.md)
- [The library](use/library.md), by what you want to do: [collections](use/library/collections.md), [numbers](use/library/numbers.md),
  [text and streams](use/library/text-and-streams.md), [exceptions](use/library/exceptions.md), [reflection](use/library/reflection.md),
  [time and randomness](use/library/time-and-randomness.md), [files and network](use/library/files-and-network.md); and for several things
  at once [which one do I take?](use/library/which-one.md), [futures and tasks](use/library/futures.md), [TaskScope](use/library/task-scope.md),
  [parallel collections](use/library/parallel-collections.md), [plans](use/library/plans.md), what a child may use,
  [answer plans](use/library/answer-plans.md), what happens if it fails, [transactions](use/library/transactions.md),
  [shared collections](use/library/shared-collections.md), [actors](use/library/actors.md) and
  [looking at the running program](use/library/runtime-diagnostics.md)
- [The command line](use/cli.md) — every `manytalk` command, option and environment variable, with its default
- [Web tools](use/web-tools.md) — starting them, the workspace, the changes and the approvals, and what to do when something goes
  wrong; [the browser](use/web-tools/browser.md); [looking inside](use/web-tools/looking-inside.md): processes, regions, objects, memory
- [Developing applications with Claude Code](use/claude-code.md) — Claude Code in a running image of your project;
  [setting it up](use/claude-code/setting-up.md), [one image for you and Claude](use/claude-code/shared-image.md),
  [what Claude may do](use/claude-code/permissions.md), [several writers, and going back](use/claude-code/changes-and-recovery.md),
  [the tools](use/claude-code/tools.md), [when it doesn't work](use/claude-code/troubleshooting.md)
- [Compatibility plan](use/compatibility-plan.md) — what classic Smalltalk code finds missing, on purpose or for now
- [Glossary](use/glossary.md) — the words of the specification and ManyTalk's own
- [Releases](use/releases.md) — a line for each
- [Security](../SECURITY.md) — what is protected, what is not, and where to report a weakness

Where one of the library's pages doesn't cover something yet, it says so. The class comments say the
rest: select a class in the browser. The guides in `claude-code/` are no part of these layers:
they are made for a coding agent, dense and complete, and not for reading.

## Understand

- Why it is as it is, four short pages with examples: [Ownership](understand/ownership.md),
  [Processes and tasks](understand/processes.md), [Transactions](understand/transactions.md) and
  [Errors and restarts](understand/errors-and-restarts.md)
- [What is different](understand/what-is-different.md) — ownership, the levels of parallelism, transactions and errors, for somebody who
  knows Smalltalk or another language
- [Programming-model examples](understand/programming-model/README.md) — each an executable class with its story (§33.6)
- [Architecture](understand/architecture.md) — how the runtime is built, in twelve parts; each part names its modules and changes with them
- [The tools' protocol](understand/architecture/web-protocol.md) — the messages between the page and the image, for whoever writes another client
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
- [The web tools](maintain/web-tools.md) and [the Claude Code plugin](maintain/claude-code-plugin.md) — changing and verifying them
- [Conformance](maintain/conformance.md) — how the specification becomes tests, the statement of what is left out, and the release gate
- [Coverage](maintain/coverage.md) — every requirement of the specification with its tests, generated
- [Changelog](../CHANGELOG.md) · [Credits](../CREDITS.md) · [Third-party notices](../THIRD-PARTY-NOTICES.txt), the licences of what the
  `manytalk` executable contains, for macOS arm64, Windows x86_64 and Linux x86_64 (beside [LICENSE](../LICENSE))
- Finished studies and plans: [library audit](maintain/archive/library-audit.md),
  [size-sensitivity audit](maintain/archive/size-sensitivity-audit.md), [engine plan](maintain/archive/engine-plan.md)
