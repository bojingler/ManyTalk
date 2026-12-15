# Architecture

This document describes the ManyTalk VM as it is now: its crates, its load-bearing layouts and how
the runtime's parts work together. The [architecture decision records](adr/README.md) hold the
decisions and their history and are authoritative: when this document and an accepted ADR
disagree, the ADR wins and this document is corrected. The specification is the contract:
`spec/foundation_specification.md` (cited as §n) and `spec/companion.md` (cited as *Companion*).
The [CHANGELOG](../CHANGELOG.md) records what changed when, and
`crates/mt-conformance/benches/RESULTS.md` the measurements. The administrator's
decisions cited by number (D37, D94) are in [decisions.md](decisions.md); terms are the
[glossary](glossary.md)'s.

Its ten parts are files of their own in `architecture/`, named by subject; the contents link each
part and its sections and say what each part holds.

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
[Identity hashes and object IDs][2.5]

[2.1]: architecture/object-header.md#the-two-header-words
[2.2]: architecture/object-header.md#immediates
[2.3]: architecture/object-header.md#formats
[2.4]: architecture/object-header.md#strings
[2.5]: architecture/object-header.md#identity-hashes-and-object-ids

### 3. [Ownership and authority](architecture/ownership-and-authority.md)

Authority is a function of the current logical process, the storage tag and the operation, never of
the reference. The authority tables map tags to regions, grants and leases, one access barrier per
logical location checks each access, and ownership pays for the memory model; what primitives may
read and write, the quiescence handshake and the attempt modes complete it.

[The authority structures][3.1] · [The authority tables and the tag budget][3.2] ·
[The access barrier][3.3] · [What primitives may read and write][3.4] ·
[Closures and method installation][3.5] · [The rule for future writers][3.6] ·
[The quiescence handshake][3.7] · [Transaction-local grants][3.8] · [The memory model][3.9] ·
[Attempt modes][3.10]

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
[The count-up][5.9] · [Weak references][5.10] · [The heap on Windows][5.11]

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
[Shared facilities][7.6] · [Packages, declarations and the image format][7.7] ·
[The one writer][7.8] · [The in-image compiler][7.9]

[7.1]: architecture/syntax-sources-image.md#standard-smalltalk-first
[7.2]: architecture/syntax-sources-image.md#immutable-temporaries
[7.3]: architecture/syntax-sources-image.md#capture-and-authority-plans
[7.4]: architecture/syntax-sources-image.md#sealed-class-side-state
[7.5]: architecture/syntax-sources-image.md#the-class-side-forms
[7.6]: architecture/syntax-sources-image.md#shared-facilities
[7.7]: architecture/syntax-sources-image.md#packages-declarations-and-the-image-format
[7.8]: architecture/syntax-sources-image.md#the-one-writer
[7.9]: architecture/syntax-sources-image.md#the-in-image-compiler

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
[The §34.4 baseline][9.6]

[9.1]: architecture/bootstrap-and-corpus.md#the-three-phases
[9.2]: architecture/bootstrap-and-corpus.md#the-corpus
[9.3]: architecture/bootstrap-and-corpus.md#the-librarys-everyday-protocol
[9.4]: architecture/bootstrap-and-corpus.md#the-primitive-table-and-the-versions
[9.5]: architecture/bootstrap-and-corpus.md#defining-classes-at-run-time
[9.6]: architecture/bootstrap-and-corpus.md#the-344-baseline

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
