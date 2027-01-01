# Architecture

This document describes the ManyTalk VM as it is now: its crates, its load-bearing layouts and how
the runtime's parts work together. The [architecture decision records](../maintain/adr/README.md) hold the
decisions and their history and are authoritative: when this document and an accepted ADR
disagree, the ADR wins and this document is corrected. The specification is the contract:
`spec/foundation_specification.md` (cited as §n) and `spec/companion.md` (cited as *Companion*).
The [CHANGELOG](../../CHANGELOG.md) records what changed when, and
`crates/mt-conformance/benches/RESULTS.md` the measurements. The administrator's
decisions cited by number (D37, D94) are in [decisions.md](../maintain/decisions.md); terms are the
[glossary](../use/glossary.md)'s.

Its twelve parts are files of their own in `architecture/`, named by subject; the contents link each
part and its sections and say what each part holds.

**The parts follow the modules** (the administrator's decision D194; slice WS-D4). Each part names,
under its title, the modules it covers — crates, single source files where a crate spans parts,
corpus packages, the tools a part describes —, and [what no part describes](#what-no-part-describes)
lists the rest with its reason. A change to a module updates, in the same change, the part that
names it, or says in its commit message that the architecture it describes is unchanged, with a
line `Architecture: unchanged (reason)`, kept on one line; a bug fix changes the CHANGELOG and no
other document. A file belongs to a part that names the file itself, where one does; else to the
rows of [tests](#tests), which no part's pattern takes back; else to the entries that name it most
specifically: one that names the file before one that names a directory above it, a deeper
directory before a shallower one. Where two parts name it alike, either part's update keeps the
rule. `tools/architecture_check.py`, in `scripts/check.sh`'s lane P, holds the commits since
`origin/main` to the rule, each against its own map and its parent's — those that descend from
D194's commit or were committed after it; older history, a branch's public commits among it, is
neither judged nor annotated —, every tracked file to the map and every part's entry to a file
([the development guide](../maintain/development.md#conventions)).

## Contents

### 1. [Layers](architecture/layers.md)

The Rust crates under the `manytalk` command, their dependencies pointing downward, with the kernel
written in ManyTalk carried by the image above them. The JIT compiles onto the interpreter's own
frames, and one crate, `mt-platform`, holds every foreign call of the platforms.

[The crates][1.1] · [The JIT][1.2] · [The platform layer][1.3]

[1.1]: architecture/layers.md#the-crates
[1.2]: architecture/layers.md#the-jit
[1.3]: architecture/layers.md#the-platform-layer

### 2. [Object header](architecture/object-header.md)

The two 64-bit header words every heap object starts with: its branch, completion state, format,
class and size, its identity hash and its ownership tag. Immediates are tagged words instead; the
formats, Strings, identity hashes and object IDs follow.

[The two header words][2.1] · [Immediates][2.2] · [Formats][2.3] · [Strings][2.4] ·
[Identity hashes and object IDs][2.5] ·
[Comparing two values][2.6]

[2.1]: architecture/object-header.md#the-two-header-words
[2.2]: architecture/object-header.md#immediates
[2.3]: architecture/object-header.md#formats
[2.4]: architecture/object-header.md#strings
[2.5]: architecture/object-header.md#identity-hashes-and-object-ids
[2.6]: architecture/object-header.md#comparing-two-values

### 3. [Ownership and authority](architecture/ownership-and-authority.md)

Authority is a function of the current logical process, the storage tag and the operation, never of
the reference. The authority tables map tags to regions, grants and leases, one access barrier per
logical location checks each access, and ownership pays for the memory model; what primitives may
read and write, the quiescence handshake and the attempt modes complete it.

[The authority structures][3.1] · [The authority tables and the tag budget][3.2] ·
[The access barrier][3.3] · [What primitives may read and write][3.4] ·
[Closures and method installation][3.5] · [The rule for future writers][3.6] ·
[The quiescence handshake][3.7] · [Transaction-local grants][3.8] · [The memory model][3.9] ·
[Attempt modes][3.10] ·
[Allocation under a selected region][3.11] ·
[Returning a lease][3.12]

[3.1]: architecture/ownership-and-authority.md#the-authority-structures
[3.2]: architecture/ownership-and-authority.md#the-authority-tables-and-the-tag-budget
[3.3]: architecture/ownership-and-authority.md#the-access-barrier
[3.4]: architecture/ownership-and-authority.md#what-primitives-may-read-and-write
[3.5]: architecture/ownership-and-authority.md#closures-and-method-installation
[3.6]: architecture/ownership-and-authority.md#the-rule-for-future-writers
[3.7]: architecture/ownership-and-authority.md#the-quiescence-handshake
[3.8]: architecture/ownership-and-authority.md#transaction-local-grants
[3.9]: architecture/ownership-and-authority.md#the-memory-model
[3.10]: architecture/ownership-and-authority.md#attempt-modes
[3.11]: architecture/ownership-and-authority.md#allocation-under-a-selected-region
[3.12]: architecture/ownership-and-authority.md#returning-a-lease

### 4. [Processes, scheduler, ledger](architecture/processes-and-scheduler.md)

Logical processes with heap-allocated continuations, the workers that run them in quanta, and the
admission ledger, which reserves every record before acceptance. On these rest the facilities:
futures and tasks, actors, structured operations with their leases, and families of closed children
inside transactions.

[Processes][4.1] · [The scheduler][4.2] · [The admission ledger][4.3] ·
[Futures, tasks and transfers][4.4] · [Actors][4.5] · [Structured execution][4.6] ·
[Families inside a transaction][4.7]

[4.1]: architecture/processes-and-scheduler.md#processes
[4.2]: architecture/processes-and-scheduler.md#the-scheduler
[4.3]: architecture/processes-and-scheduler.md#the-admission-ledger
[4.4]: architecture/processes-and-scheduler.md#futures-tasks-and-transfers
[4.5]: architecture/processes-and-scheduler.md#actors
[4.6]: architecture/processes-and-scheduler.md#structured-execution
[4.7]: architecture/processes-and-scheduler.md#families-inside-a-transaction

### 5. [The heap and the collector](architecture/heap-and-collector.md)

One shared heap with a stop-the-world, parallel, moving collector serves every worker: the
semispaces and the store site, the collection rounds, the parallel copy, sliding compaction, the
frozen code region and its re-form, the heap rule with its ceiling and idle trigger, and the copy
threads' count-up. The weak references and the heap on Windows complete it; its opening names the
designs that are parked or Proposed.

[Semispaces, handles and the store site][5.1] · [Collection rounds][5.2] ·
[The parallel copy][5.3] · [Sliding compaction][5.4] · [When the heap compacts][5.5] ·
[The frozen code region][5.6] · [The re-form][5.7] · [The heap rule and the ceiling][5.8] ·
[The count-up][5.9] · [Weak references][5.10] · [The heap on Windows][5.11] ·
[The process-local young space][5.12]

[5.1]: architecture/heap-and-collector.md#semispaces-handles-and-the-store-site
[5.2]: architecture/heap-and-collector.md#collection-rounds
[5.3]: architecture/heap-and-collector.md#the-parallel-copy
[5.4]: architecture/heap-and-collector.md#sliding-compaction
[5.5]: architecture/heap-and-collector.md#when-the-heap-compacts
[5.6]: architecture/heap-and-collector.md#the-frozen-code-region
[5.7]: architecture/heap-and-collector.md#the-re-form
[5.8]: architecture/heap-and-collector.md#the-heap-rule-and-the-ceiling
[5.9]: architecture/heap-and-collector.md#the-count-up
[5.10]: architecture/heap-and-collector.md#weak-references
[5.11]: architecture/heap-and-collector.md#the-heap-on-windows
[5.12]: architecture/heap-and-collector.md#the-process-local-young-space

### 6. [Transactions](architecture/transactions.md)

`Transaction atomic:` runs a block as an attempt of its process: shared locations under a TL2-hybrid
protocol of versioned cells, private writes in place under an undo log, allocations in per-attempt
chunks. A failure crosses the abort boundary as an exported description, and closed children nest as
layers and families inside the attempt.

[What needs conflict detection][6.1] · [Shared locations][6.2] ·
[Private storage and the attempt's chunks][6.3] · [The attempt record and its vocabulary][6.4] ·
[Inside an attempt][6.5] · [Grants, suspension and waiting][6.6] ·
[Shared regions of ordinary objects][6.7] · [Failure export][6.8] · [Closed children][6.9] ·
[The corpus's transactions][6.10] · [The provisional-attempts view][6.11] ·
[Broader Level 0's release][6.12] · [The stage-5 and stage-6 gates][6.13]

[6.1]: architecture/transactions.md#what-needs-conflict-detection
[6.2]: architecture/transactions.md#shared-locations
[6.3]: architecture/transactions.md#private-storage-and-the-attempts-chunks
[6.4]: architecture/transactions.md#the-attempt-record-and-its-vocabulary
[6.5]: architecture/transactions.md#inside-an-attempt
[6.6]: architecture/transactions.md#grants-suspension-and-waiting
[6.7]: architecture/transactions.md#shared-regions-of-ordinary-objects
[6.8]: architecture/transactions.md#failure-export
[6.9]: architecture/transactions.md#closed-children
[6.10]: architecture/transactions.md#the-corpuss-transactions
[6.11]: architecture/transactions.md#the-provisional-attempts-view
[6.12]: architecture/transactions.md#broader-level-0s-release
[6.13]: architecture/transactions.md#the-stage-5-and-stage-6-gates

### 7. [Syntax, sources, image, the in-image compiler](architecture/syntax-sources-image.md)

Standard Smalltalk first (decision D6), immutable temporaries, capture and authority plans as
values, sealed class-side state, packages and the image format. Every compound code modification
goes through one writer, and the image carries its own compiler, which reproduces the Rust
compiler's output byte for byte.

[Standard Smalltalk first][7.1] · [Immutable temporaries][7.2] ·
[Capture and authority plans][7.3] · [Sealed class-side state][7.4] · [The class-side forms][7.5] ·
[Initialization rules][7.6] · [Shared facilities][7.7] ·
[Packages, declarations and the image format][7.8] · [The one writer][7.9] ·
[The in-image compiler][7.10] ·
[How deep a source nests][7.11] ·
[Protected selectors: equality and hashes][7.12] ·
[Code under a changed class layout][7.13]

[7.1]: architecture/syntax-sources-image.md#standard-smalltalk-first
[7.2]: architecture/syntax-sources-image.md#immutable-temporaries
[7.3]: architecture/syntax-sources-image.md#capture-and-authority-plans
[7.4]: architecture/syntax-sources-image.md#sealed-class-side-state
[7.5]: architecture/syntax-sources-image.md#the-class-side-forms
[7.6]: architecture/syntax-sources-image.md#initialization-rules
[7.7]: architecture/syntax-sources-image.md#shared-facilities
[7.8]: architecture/syntax-sources-image.md#packages-declarations-and-the-image-format
[7.9]: architecture/syntax-sources-image.md#the-one-writer
[7.10]: architecture/syntax-sources-image.md#the-in-image-compiler
[7.11]: architecture/syntax-sources-image.md#how-deep-a-source-nests
[7.12]: architecture/syntax-sources-image.md#protected-selectors-equality-and-hashes
[7.13]: architecture/syntax-sources-image.md#code-under-a-changed-class-layout

### 8. [Level 0](architecture/level0.md)

Implicit ordered speculation behind a session flag, off by default: restricted Level 0 (`--level0`),
a pure send run ahead with a deferred reference, and broader Level 0 (`--level0=broad`), a chain of
segments past stores. The flag off is the product.

[Scope and vocabulary][8.1] · [Restricted Level 0][8.2] · [Broader Level 0: the chain][8.3] ·
[The Level 0 levers][8.4]

[8.1]: architecture/level0.md#scope-and-vocabulary
[8.2]: architecture/level0.md#restricted-level-0
[8.3]: architecture/level0.md#broader-level-0-the-chain
[8.4]: architecture/level0.md#the-level-0-levers

### 9. [Bootstrap phases and the ManyTalk-native corpus](architecture/bootstrap-and-corpus.md)

The three phases that build the image from the corpus's Tonel sources — Rust lowering, the in-image
boot and self-hosting — and the ManyTalk-native corpus: its everyday protocol, the primitive table,
classes defined at run time and the §34.4 baseline.

[The three phases][9.1] · [The corpus][9.2] · [The library's everyday protocol][9.3] ·
[The primitive table and the versions][9.4] · [Defining classes at run time][9.5] ·
[The §34.4 baseline][9.6] ·
[The classes the runtime knows by name][9.7] ·
[Array literals and Arrays][9.8] ·
[The hashed collections' one walk][9.9]

[9.1]: architecture/bootstrap-and-corpus.md#the-three-phases
[9.2]: architecture/bootstrap-and-corpus.md#the-corpus
[9.3]: architecture/bootstrap-and-corpus.md#the-librarys-everyday-protocol
[9.4]: architecture/bootstrap-and-corpus.md#the-primitive-table-and-the-versions
[9.5]: architecture/bootstrap-and-corpus.md#defining-classes-at-run-time
[9.6]: architecture/bootstrap-and-corpus.md#the-344-baseline
[9.7]: architecture/bootstrap-and-corpus.md#the-classes-the-runtime-knows-by-name
[9.8]: architecture/bootstrap-and-corpus.md#array-literals-and-arrays
[9.9]: architecture/bootstrap-and-corpus.md#the-hashed-collections-one-walk

### 10. [The web tools and the code-modification path](architecture/web-tools-and-mcp.md)

The image serves its own development tools through an in-image HTTP and WebSocket server, and every
change of code goes through the one writer. The same operations serve an agent through the MCP
endpoint, with a change journal, a change stream, approvals, recovery and the Claude Code plugin.

[The server and the tool session][10.1] · [Browsing code][10.2] · [Editing code][10.3] ·
[The inspector][10.4] · [Where a debugger would be][10.5] · [Diagnostics in the tools][10.6] ·
[The sources][10.7] · [The MCP endpoint][10.8] · [The change journal and recovery][10.9] ·
[The change stream and the dependency registry][10.10] · [The Claude Code plugin][10.11]

[10.1]: architecture/web-tools-and-mcp.md#the-server-and-the-tool-session
[10.2]: architecture/web-tools-and-mcp.md#browsing-code
[10.3]: architecture/web-tools-and-mcp.md#editing-code
[10.4]: architecture/web-tools-and-mcp.md#the-inspector
[10.5]: architecture/web-tools-and-mcp.md#where-a-debugger-would-be
[10.6]: architecture/web-tools-and-mcp.md#diagnostics-in-the-tools
[10.7]: architecture/web-tools-and-mcp.md#the-sources
[10.8]: architecture/web-tools-and-mcp.md#the-mcp-endpoint
[10.9]: architecture/web-tools-and-mcp.md#the-change-journal-and-recovery
[10.10]: architecture/web-tools-and-mcp.md#the-change-stream-and-the-dependency-registry
[10.11]: architecture/web-tools-and-mcp.md#the-claude-code-plugin

### 11. [The web server, its sessions and the sources](architecture/web-server-and-sessions.md)

How a request becomes a session: the routes, the tokens, the listener and its connections, the two
processes of a session and what outlives a connection, the MCP endpoint over HTTP; and how the image
and the files on disk are kept in step, with one process that writes a project and others that read.

[The routes][11.1] · [Tokens and origins][11.2] · [The listener][11.3] · [A connection][11.4] ·
[A session][11.5] · [When the connection ends][11.6] · [Cancelling][11.7] · [The transcript][11.8] ·
[Stopping][11.9] · [What follows from this][11.10] · [An agent's workspace][11.11] ·
[The MCP endpoint at `/mcp`][11.12] · [Services for other programs][11.13] ·
[Writing the sources][11.14] · [Files that change outside the image][11.15] · [A second process][11.16]

[11.1]: architecture/web-server-and-sessions.md#the-routes
[11.2]: architecture/web-server-and-sessions.md#tokens-and-origins
[11.3]: architecture/web-server-and-sessions.md#the-listener
[11.4]: architecture/web-server-and-sessions.md#a-connection
[11.5]: architecture/web-server-and-sessions.md#a-session
[11.6]: architecture/web-server-and-sessions.md#when-the-connection-ends
[11.7]: architecture/web-server-and-sessions.md#cancelling
[11.8]: architecture/web-server-and-sessions.md#the-transcript
[11.9]: architecture/web-server-and-sessions.md#stopping
[11.10]: architecture/web-server-and-sessions.md#what-follows-from-this
[11.11]: architecture/web-server-and-sessions.md#an-agents-workspace
[11.12]: architecture/web-server-and-sessions.md#the-mcp-endpoint-at-mcp
[11.13]: architecture/web-server-and-sessions.md#services-for-other-programs
[11.14]: architecture/web-server-and-sessions.md#writing-the-sources
[11.15]: architecture/web-server-and-sessions.md#files-that-change-outside-the-image
[11.16]: architecture/web-server-and-sessions.md#a-second-process

### 12. [The tools' protocol](architecture/web-protocol.md)

The messages between the page and the image, as a reference for whoever writes another client: every
operation with its arguments, its answer and its errors, and every event.

[One connection][12.1] · [The session][12.2] · [Evaluating][12.3] · [Tests][12.4] ·
[The transcript][12.5] · [Reading code][12.6] · [Changing code][12.7] · [Files on disk][12.8] ·
[The changes][12.9] · [The approvals][12.10] · [The activity][12.11] · [Objects][12.12] ·
[Actors and regions of the session][12.13] · [Diagnostics][12.14] · [The system][12.15] ·
[The server][12.16] · [Where it is implemented][12.17]

[12.1]: architecture/web-protocol.md#one-connection
[12.2]: architecture/web-protocol.md#the-session
[12.3]: architecture/web-protocol.md#evaluating
[12.4]: architecture/web-protocol.md#tests
[12.5]: architecture/web-protocol.md#the-transcript
[12.6]: architecture/web-protocol.md#reading-code
[12.7]: architecture/web-protocol.md#changing-code
[12.8]: architecture/web-protocol.md#files-on-disk
[12.9]: architecture/web-protocol.md#the-changes
[12.10]: architecture/web-protocol.md#the-approvals
[12.11]: architecture/web-protocol.md#the-activity
[12.12]: architecture/web-protocol.md#objects
[12.13]: architecture/web-protocol.md#actors-and-regions-of-the-session
[12.14]: architecture/web-protocol.md#diagnostics
[12.15]: architecture/web-protocol.md#the-system
[12.16]: architecture/web-protocol.md#the-server
[12.17]: architecture/web-protocol.md#where-it-is-implemented

## What no part describes

The paths below are in no part; `tools/architecture_check.py` reads these tables' first column as
patterns of the map (D194) and wants a reason in the second. Everything else the repository tracks
is in a part.

### Tests

Tests, benchmarks and fixtures alone need no part's change (D194). A path these rows match is a
test whatever a part's pattern says; only a part that names the file itself, without a pattern,
takes it back.

| Paths | Why no part describes them |
|---|---|
| `crates/*/tests` · `crates/*/benches` · `crates/*/examples` · `**/tests.rs` · `**/*_tests.rs` · `crates/mt-jit/golden` | Tests, benchmarks, measuring programs and fixtures: they hold the code to what the parts describe |
| `corpus/Kernel-Tests` · `corpus/Kernel-Compiler-Tests` · `corpus/Conformance-*` | The image's tests and the conformance packages |
| `corpus/**/*Test.class.st` · `corpus/**/*Fixture.class.st` | A package's own test classes and their fixtures, beside its code |
| `claude-code/plugins/*/evals` | The plugin's evaluations: tests of its skills |

### Other paths

| Paths | Why no part describes them |
|---|---|
| `corpus/Examples-ProgrammingModel` · `examples` | Examples that run: the programming model's ([docs/understand/programming-model](programming-model/README.md)) and the example projects |
| `corpus/Web-Assets` | Generated: `web/embed.py` writes it from `web/` (part 10) |
| `Cargo.lock` · `THIRD-PARTY-NOTICES.txt` · `deny.toml` | Generated: by cargo, and by `tools/third_party_notices.py` (D161); and `cargo deny`'s settings (ADR-007) |
| `**/*.md` · `docs` · `spec` · `LICENSE` | Documents: the specification, the guides, the records, the corpus's contracts (`PRIMITIVES.md`) and these parts; the plugin's skills and commands are part 10's |
| `conformance` | The conformance matrix and the stages' plans: data the gates read ([conformance](../maintain/conformance.md)) |
| `tools` · `scripts` · `.github` · `.cargo` · `rust-toolchain.toml` · `.gitignore` · `.gitattributes` | The development's tools, gates, scripts and settings ([the development guide](../maintain/development.md)); a tool a part describes is in that part |
| `spikes` | Experiments of the design rounds, recorded in their ADRs; nothing of ManyTalk is built from them |
| `tessera` | TESSERA, an application project in the tree: its own documents and its design record (ADR-T01) describe it; what it adds to the kernel is in the parts |
