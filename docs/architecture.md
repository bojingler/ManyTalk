# Architecture

This document describes the ManyTalk VM as it is now: its crates, its load-bearing layouts and how
the runtime's parts work together. The [architecture decision records](adr/README.md) hold the
decisions and their history and are authoritative: when this document and an accepted ADR
disagree, the ADR wins and this document is corrected. The specification is the contract:
`spec/foundation_specification.md` (cited as §n) and `spec/companion.md` (cited as *Companion*).
The [CHANGELOG](../CHANGELOG.md) records what changed when, and
[RESULTS.md](../crates/mt-conformance/benches/RESULTS.md) the measurements. The administrator's
decisions cited by number (D37, D94) are in [decisions.md](decisions.md); terms are the
[glossary](glossary.md)'s.

## Contents

1. [Layers](#1-layers):
   [The crates](#the-crates) · [The JIT](#the-jit) · [The platform layer](#the-platform-layer)
2. [Object header](#2-object-header):
   [The two header words](#the-two-header-words) · [Immediates](#immediates) · [Formats](#formats) ·
   [Strings](#strings) · [Identity hashes and object IDs](#identity-hashes-and-object-ids)
3. [Ownership and authority](#3-ownership-and-authority):
   [The authority structures](#the-authority-structures) ·
   [The authority tables and the tag budget](#the-authority-tables-and-the-tag-budget) ·
   [The access barrier](#the-access-barrier) ·
   [What primitives may read and write](#what-primitives-may-read-and-write) ·
   [Closures and method installation](#closures-and-method-installation) ·
   [The rule for future writers](#the-rule-for-future-writers) ·
   [The quiescence handshake](#the-quiescence-handshake) ·
   [Transaction-local grants](#transaction-local-grants) · [The memory model](#the-memory-model) ·
   [Attempt modes](#attempt-modes)
4. [Processes, scheduler, ledger](#4-processes-scheduler-ledger)
5. [Transactions](#5-transactions)
6. [Syntax, sources, image, the in-image compiler](#6-syntax-sources-image-the-in-image-compiler):
   [Standard Smalltalk first](#standard-smalltalk-first) ·
   [Immutable temporaries](#immutable-temporaries) ·
   [Capture and authority plans](#capture-and-authority-plans) ·
   [Sealed class-side state](#sealed-class-side-state) ·
   [The class-side forms](#the-class-side-forms) · [Shared facilities](#shared-facilities) ·
   [Packages, declarations and the image format](#packages-declarations-and-the-image-format) ·
   [The one writer](#the-one-writer) · [The in-image compiler](#the-in-image-compiler)
7. [Level 0](#7-level-0):
   [Scope and vocabulary](#scope-and-vocabulary) · [Restricted Level 0](#restricted-level-0) ·
   [Broader Level 0: the chain](#broader-level-0-the-chain) ·
   [The Level 0 levers](#the-level-0-levers)
8. [Bootstrap phases and the ManyTalk-native
   corpus](#8-bootstrap-phases-and-the-manytalk-native-corpus):
   [The three phases](#the-three-phases) · [The corpus](#the-corpus) ·
   [The library's everyday protocol](#the-librarys-everyday-protocol) ·
   [The primitive table and the versions](#the-primitive-table-and-the-versions) ·
   [Defining classes at run time](#defining-classes-at-run-time) ·
   [The §34.4 baseline](#the-344-baseline)
9. [The web tools and the code-modification path](#9-the-web-tools-and-the-code-modification-path):
   [The server and the tool session](#the-server-and-the-tool-session) ·
   [Browsing code](#browsing-code) · [Editing code](#editing-code) ·
   [The inspector](#the-inspector) · [Where a debugger would be](#where-a-debugger-would-be) ·
   [Diagnostics in the tools](#diagnostics-in-the-tools) · [The sources](#the-sources) ·
   [The MCP endpoint](#the-mcp-endpoint) ·
   [The change journal and recovery](#the-change-journal-and-recovery) ·
   [The change stream and the dependency registry](#the-change-stream-and-the-dependency-registry) ·
   [The Claude Code plugin](#the-claude-code-plugin)

## 1. Layers

ManyTalk is a stack of Rust crates under the `manytalk` command, its dependencies pointing
downward, with the kernel written in ManyTalk carried by the image above them. The implementation
principle is the specification's own foundational principle: ordinary code is logical sequential
execution, concurrency is exposed through explicit facilities, and provisional parallel work is
permitted only when its accepted behaviour remains justified by the reference language. The JIT
compiles onto the interpreter's own frames ([ADR-036](adr/ADR-036-jit.md)), and one crate holds
every foreign call of the platforms ([ADR-024](adr/ADR-024-windows-version.md)).

### The crates

```
manytalk (CLI)    build | inspect | verify | run | test | serve | lint    --reference | --parallel
                  | --level0 | --level0=broad (Level 0, off by default; part 7)
mt-boot           corpus → image, verify; doits, methods and classes lowered into a running image
mt-tx             transactions, closed children, failure export       (stages 5–6)
mt-facilities     futures, tasks, scopes, collections, reductions, actors
mt-interp         interpreter loop, method cache, closures, primitives; run_jit (--jit on)
mt-jit            the JIT: arm64 and x86-64 templates on the interpreter's frames (ADR-036)
mt-sched          workers, pools, waits, helping, schedule injection   (implements Quiescer)
mt-process        Process, frames (#[repr(C)], ADR-036 B.10), cancellation, checkpoints
mt-authority      domains, regions, footprints, leases, escrow, access barrier
                  (consumes Quiescer)
mt-ledger         admission records (children, endpoints, actors; lease and scope types
                  from M4.0), minimal failure representation, settlement walkers
mt-values         descriptors, equality domains, completion, semantic =/hash,
                  == as representation identity, the numeric domain's total order
mt-heap           shared heap, worker handles + TLABs, chunks, moving GC, safepoint handshake,
                  IdTable, image I/O; the parallel copy and its copy threads, the heap rule,
                  the count-up (ADR-032); the tag census; the weak policy, the ephemeron
                  fixpoint and the ephemeron roots' interface, the weak symbol table
                  (ADR-022 J row 5, ADR-023)
mt-core           Oop tagging, header layout, IDs, error categories; the stacks' type
mt-syntax → mt-compiler → mt-bytecode      (compiler side; mt-bytecode is shared with the runtime)
mt-net            external effects: sockets, files, clock, entropy
mt-platform       the platforms' foreign calls behind safe wrappers (ADR-024; ADR-032 D.8)
```

Dependencies point downward. Three traits break the cycles the runtime would otherwise have:

- `Quiescer`: authority asks the scheduler for a safepoint handshake.
- `TxPolicy`: the interpreter and authority ask the transaction layer how to treat a store or
  conflict.
- `Roots`: the heap asks every holder of references to enumerate them for GC, told which visit of
  the collection's stop it is — once in a copy, twice in a sliding compaction's (to mark, then to
  rewrite) — and given the same oops in the same order each time (ADR-034 A.5; WS-RC0).

Above the crates, the image carries the kernel written in ManyTalk, built from `corpus/`
([part 8](#8-bootstrap-phases-and-the-manytalk-native-corpus)). Among it are the in-image compiler
(`Kernel-Compiler`, [part 6](#6-syntax-sources-image-the-in-image-compiler)), `PackageManager`,
the one writer of code modification (parts [6](#6-syntax-sources-image-the-in-image-compiler) and
[9](#9-the-web-tools-and-the-code-modification-path)), and the web tools with their server
([part 9](#9-the-web-tools-and-the-code-modification-path)).

### The JIT

`mt-jit` compiles a method's or block's bytecodes into arm64 code on macOS and x86-64 code on
Windows, by templates that run on the interpreter's own frame records and value stack. Every exit
therefore leaves an interpreter frame at a `pc`, and the interpreter takes over there (ADR-036
B.1; WS-J1a, WS-J1b, WS-J1c, WS-J2a, WS-J3b1, WS-J3b2, WS-J3b3, WS-J5a).

#### When it runs

- **The switch.** `--jit on|off`, on by default under the parallel executor
  (`session::DEFAULT_JIT`; WS-J5a).
- **The reference executor**, every command's default executor, never compiles, so a plain
  `manytalk run` stays interpreted. It is the JIT's oracle (B.8; see
  [the oracle](#the-oracle-and-the-gates) below).
- **No region.** Where this build makes no region (`mt_platform::JIT_BUILT` false), the default
  runs interpreted without C.1's notice, which only a session that asked for the JIT gets. A
  session under either Level 0 form makes no region (`RuntimeOptions::jit` false).
- **Level 0 stays interpreted** (D.4 (b); WS-J4). `run_for` gives a `--level0` session's quanta
  to Level 0's modes before it tests the JIT, `run_jit` being the only way into compiled code; the
  tests that say so read the JIT's own counts at zero.

#### Running compiled code

`mt-interp`'s `run_jit`, which `run_for` chooses for a `Plain` quantum while the session's JIT is
on, enters compiled code at the frame's entry point and steps the interpreter between. It keeps
the invariants of ADR-036 B:

- no oop in machine code;
- ADR-002's check inline, its misses re-executed by the interpreter;
- every reference store through the store site's helper;
- the interpreter's polls and step counts;
- `locate`'s checks.

**Sends and returns** are compiled (WS-J1b):

1. A send tries its worker's inline cache: the receiver's class index and the code-modification
   epoch it was filled under, held as data, no oop.
2. On a hit it pushes the callee's frame record and jumps into its code.
3. On a miss it calls the interpreter's own send (`send_prelude`, the one function the
   interpreter's send and the caches' fill go through), entering the code of a frame the send
   pushed.
4. A return pops its frame and jumps to its caller's continuation, which the worker finds in its
   own table by the send site the caller's record names.

The process's two stacks are `mt_core::Stack`s with `#[repr(C)]` headers, and the frame record is
`#[repr(C)]` with a code field (ADR-003's amendments), for every build.

#### Inside a transaction's attempt

Code inside a transaction's attempt is compiled too (D.3; WS-J3b1 on arm64, WS-J3b2 on x86-64):

- **Modes.** The mode is a compile-time parameter of the templates (`Plain`, `InAttempt`), as `M`
  is of `step::<M>`. A method is compiled once per mode it runs in, each a code-table entry of its
  own. Bit 31 of a frame's code field marks `InAttempt` code, so that no stamp a send writes or a
  return trusts joins code of two modes.
- **Entry.** `run_for`'s attempts' arm (`run_in_attempt`) runs `run_jit::<InAttempt>`, which
  compares the attempt's code epoch inline at a cache's hit, a backward jump and a sealed
  binding's read.
- **Stores.** An owned store into an object the attempt's innermost label allocated is made
  inline. The label's range of its last hit is a window, which the worker's context copies at the
  entry and after every call into the runtime. Any other store goes through a helper that makes
  the interpreter's store, undo entry included.
- **Both architectures** use the same templates; x86-64's compares `rax` with the context's words
  where arm64 loads them into registers.

#### The quantum

The parallel executor's quantum under the JIT is `JIT_QUANTUM_SCALE` (8) times the scheduler's
steps (`Executor::run_quanta`, `quantum_scale`; ADR-036 B.3 as amended; WS-J6). Compiled code
counts the interpreter's steps but runs about ten times as many a µs; scaling keeps the quantum's
time for such code, and a structured invocation that outlives it passes the scheduler as often as
an interpreted one.

Inside a transaction's attempt, the scaled quantum runs as 8 sub-quanta of 1 024 steps (WS-J6b):

- each sub-quantum is a `run_for` whose entry polls a family member's doom and turn (ADR-020's
  doom poll, 1 024 steps apart as without the JIT);
- a family member outside its attempt, which may begin a new one, runs sub-quanta too;
- only the scaled quantum's end goes to the scheduler;
- the run-on bound counts a scaled quantum as 8 and a sub-quantum as 1, unchanged in steps.

#### The code region and the code table

- **The region** is one of `mt-platform`'s (`CodeRegion`): on macOS a `MAP_JIT` mapping, W^X per
  thread; on Windows one section mapped twice, writable for the compiler and executable for the
  workers (WS-J2a).
- **The code table** is shared by the workers. A method is compiled once and published under the
  table's lock, with an `isb` (`cpuid` on x86-64) before a worker's first jump into code of a
  newer generation (ADR-015's H11).
- **Weakness and flush.** The table holds its methods weakly (the world's weak array). Once the
  code budget (`MANYTALK_JIT_CODE_BUDGET`) or the table is full, the region is flushed whole in a
  world stop.

#### The oracle and the gates

The reference executor never compiles (B.8), so it is the JIT's oracle (B.11; WS-J1c, WS-J3b3):

- `scripts/check.sh` pairs every outcome of the image suite, the stage-6 soak's selection, the
  Level 0 workloads and E.5's rows under `--parallel --jit on` with its own, through
  `tools/level0_diff.py`;
- beside them run the exit stress with the flush and moving collections, and the verifying binary
  with the JIT on;
- the rows include five inside an attempt (three loops, stores into older objects, an aborted
  attempt's restored state);
- each of the four suites' runs must have entered `InAttempt` code (`MANYTALK_JIT_STATS`'
  `attempt_entries`), so that attempts run interpreted fail the gate.

### The platform layer

ManyTalk runs on macOS and, from 0.2.0 on, Windows 11 (ADR-024 B). Every difference between them
is an item or an arm under `cfg(windows)` beside the macOS code, so macOS compiles and runs what
it did.

#### Foreign calls

Windows' foreign calls live in one crate, `mt-platform`, behind five safe
wrappers, so that `mt-net`, `mt-heap`, `mt-sched` and the CLI hold no Windows `unsafe` (ADR-007,
D52):

| Wrapper for | Windows call |
|---|---|
| the entropy | `ProcessPrng` |
| a handle's file type | `GetFileType` |
| a socket's readability | `WSAPoll` |
| a reservation of address space | `VirtualAlloc`, `VirtualFree` |
| a high-resolution timer | `HighResolutionTimer`, a waitable timer and an event (ADR-026 B.4) |

#### The Windows arms

- **Serving.** `serve` watches standard input when it is a console, a pipe or a socket, and
  `--open` runs `cmd`'s `start` on the corpus's URL alone.
- **Paths.** The host turns the image's `/` paths into `\` under its canonical roots, and the
  sources writer refuses Windows' device names.
- **Sockets.** The blocking-service pool waits for a read with `WSAPoll` and never lets a receive
  time out. A write takes one timeout of at most 30 s, failing the connection when a send times
  out (Windows does not say how many of its bytes left).
- **Sleeping.** A sleep's deadline on the monotonic clock ends through a timer thread of the
  scheduler's own, which waits on that timer for the earliest pending deadline and fires the due
  ones. A 1 ms sleep lasts about 2 ms in place of the system's 15.6 ms tick, without
  `timeBeginPeriod` and without waking the idle workers more often (ADR-024 B.8's note).

#### The heap on Windows

The heap's semispaces are reserved and committed ahead of use, since
Windows' process heap would charge a heap's whole reservation at once (ADR-011 A.2's note):

- The reservation carves, committing up to a carve's end and beyond before it moves its own bump
  pointer. Every heap operation borrows the words carved below that pointer once, through a view
  that is `&Space` off Windows, so that no word access calls into `mt-platform` (ADR-024 B.6's
  note, ADR-027 B.1).
- The collector's copy keeps a view per copying thread, taken again whenever an index another
  thread carved reaches it, and commits its to-space ahead by a chunk's tail a thread and a label
  (ADR-032 F item 4; WS-R1P.2).
- On the reservation's arm the heap's commit charge is held within its ceiling: a pause past it
  gives back the excess alone, and a copy commits ahead only within the room left (ADR-034 C.6,
  D124; WS-RC4).
- The Windows build's run-time option `--zeroed-semispaces`, off by default, gives a process
  zeroed semispaces instead, half the ceiling each, the ceiling's commit from the heap's creation
  (ADR-027 B.2; ADR-034 C.6, D125).

#### The JIT on Windows

The Windows arms of the JIT (ADR-036 C.3, B.7; WS-J2a):

- The code region is one section backed by the paging file and mapped twice, writable and
  executable, after the test of the process's Arbitrary Code Guard.
- Compiled code reaches a space's words below the reservation's own bump pointer, as the views
  do.
- The region registers its unwind data — the trampolines' frames, compiled code at the entry's
  depth from an `int3` just before it — so that Windows' stack walks pass through compiled code
  (`RtlAddFunctionTable`). The test of ADR-036's notes of WS-J2b and WS-J2c unwinds from every
  instruction of the trampolines and of two golden methods, each compiled as a fresh region's
  first code.

#### ARM64, macOS and Linux

Windows on ARM64 is kept compiling by `scripts/check.sh` and pinned to the ARMv8.1
atomics the macOS suites run (ADR-024 A.4, D.4).

`mt-platform` serves macOS and Linux too (D94; ADR-032 D.8; WS-R1P.4): the
machine's memory for the heap's ceiling, its cores by L3 slice for the copy threads' count-up,
the copy threads' placement and the pages a heap gives back. Each foreign function sits behind a
safe wrapper with its `std`-only fallback (ADR-007's note of 2026-11-12).

## 2. Object header

Every heap object starts with two 64-bit header words, which travel with it through relocation
and image save. They hold the object's branch (identity or value), its completion state, format,
class and size, its identity hash and its ownership tag; immediates are tagged words instead.
[ADR-001](adr/ADR-001-object-header-ids-hashes.md) governs the layout, amended by ADR-016 §2
(reference-free values), ADR-021 E.4 b (the ASCII kind) and ADR-023 D.1–D.2 (ephemerons, the weak
format).

### The two header words

| Word, bits | Field | Notes |
|---|---|---|
| H0 0 | GC mark | see below |
| H0 1 | FORWARDED | the forwarding pointer overlays H0 during a move |
| H0 2 | PINNED | |
| H0 3 | BRANCH | 0 identity, 1 value (§1) |
| H0 4 | COMPLETED | construction storage vs completed value (§1.3) |
| H0 5 | HAS_ID | a 64-bit object ID exists in the side table |
| H0 6–7 | reserved | for transaction and Level 0 barriers; unused (see below) |
| H0 8–13 | FORMAT: the kind | see [Formats](#formats) |
| H0 14 | FORMAT: reference-free | a completed value with no identity reference at any depth |
| H0 15 | FORMAT: overflow length | a length word follows the header |
| H0 16–39 | CLASS_INDEX | class table index; the class record holds the optional value descriptor |
| H0 40–63 | SIZE | slot count; larger objects use a length word |
| H1 0–31 | IDENT_HASH | see [Identity hashes](#identity-hashes-and-object-ids) |
| H1 32–63 | LEAF_SUBDIVISION | the ownership tag (§4.13.1), see below |

- **The GC mark** (bit 0) is set during a copy on a from-space key that deferred ephemerons wait
  on; that key's H1 then threads their list (ADR-023 D.1; WS-W2.2). An image's loader refuses a
  header carrying it.
- **Bits 6–7** stay unused: an attempt's allocations, a transaction's or a speculative attempt's,
  are told apart by its chunk ranges instead (ADR-022 M.2).
- **The reference-free bit** (bit 14) is set at completion and marks a value that holds no
  identity reference at any depth (ADR-016 §2).
- **The ownership tag** in H1 is 0 for runtime-protected storage, 1 for a completed value, and
  otherwise an index into the subdivision table ([part 3](#3-ownership-and-authority)).

### Immediates

Immediates (SmallInteger, Character, SmallFloat) are tagged words in the value branch. The tag
scheme is Spur-style:

| Low bits | Meaning |
|---|---|
| bit 0 set | SmallInteger (63-bit) |
| `000` | reference |
| `010` | Character |
| `100` | SmallFloat (reserved) |
| `110` | deferred reference (§25), internal to Level 0 |

A deferred reference (`Oop::deferred`, M8) holds a slot and a generation of the issuing process's
attempt table. It is never an address and never appears in a heap slot or an image
([part 7](#7-level-0)).

### Formats

FORMAT bits 8–13 hold the kind. The kinds are the six formats and one variant of the bytes
format:

| Kind | Format | Notes |
|---|---|---|
| 0 | pointers | |
| 1 | bytes (`Bytes`) | |
| 2 | words | |
| 3 | compiled code | |
| 4 | weak | cleared as the collector's weak policy decides (runtime layout version 10) |
| 5 | `Ephemeron` | key first, value part after it (ADR-023 D.1; WS-W2.2) |
| 33 | `variableByteAscii` | the bytes kind with bit 13 set (runtime layout version 9; WS-A11.3) |

- **The weak format** means what the collector's weak policy decides (ADR-023 D.2; WS-W2.1; see
  [part 4](#4-processes-scheduler-ledger), "Weak references"). An ephemeron is never a value's
  and never reference-free.
- **The ASCII kind** marks a completed byte value whose bytes are all ASCII (ADR-021 E.4 b).
  Only completion writes it, in one pass over the bytes (`SharedHeap::complete_value`; ADR-015
  §5.1). Every reader of the format reads it as `Bytes` — the collector, the image, the barrier,
  the boundary, equality, hashing and `==` — so that only `Header0::ascii` tells it apart.
- **Decoding.** The runtime decodes its heap's headers from the kind's low five bits
  (`Header0::live_format`), the formats' own code. The loader validates every kind exactly
  (`Header0::format`).

### Strings

A String is a byte value holding UTF-8; `at:` and `size` count characters. The primitives read
the bytes in place, never copying them:

- **A String or Symbol of the ASCII kind** (ADR-021 E.4 b, the ADR-001 amendment) answers `at:`
  with the byte at the index and `size` with its byte count, in O(1).
- **Any other String** (one with a byte from 0x80 on, or one from an image older than the kind)
  answers `at:` with the byte at the index when the bytes before it are ASCII, checked a word at
  a time, and decodes up to the index otherwise; `size` of an ASCII one is its byte count. That
  is O(index) and O(length) with a small constant (WS-K2).
- **A completed String that is not of the ASCII kind** decodes `at:` from the position each
  worker keeps for the last few such Strings it read, forward or backward, so that a loop over
  its characters is linear (`CharPositions` in `mt-interp`, emptied at every collection like the
  method cache; WS-K54). A byte object that is not a completed value keeps the path above.

The measurements (`sched_costs --only strings`) are in
`crates/mt-conformance/benches/RESULTS.md` (E.4 b) and in ADR-021's implementation notes of
slices A11.3 and WS-K54.

### Identity hashes and object IDs

- **The identity hash** (H1 0–31) is assigned at allocation from a per-worker,
  address-independent generator (§2.2). For a value, completion replaces it with the semantic
  hash, so that `identityHash = hash` (§1.1).
- **Object IDs** (§2.1) are separate from hashes. A 64-bit ID is a 48-bit counter value in the
  low bits plus 16 high bits reserved for future use (zero today, preserved verbatim, never
  interpreted).
- **Assignment.** Counter values are assigned lazily, on first numeric observation, ledger use
  or image save. They come from a global 48-bit counter handed out in per-worker blocks and
  scrambled by a keyed 48-bit bijection, so that no order is encoded.
- **Persistence.** The key, the high-water mark and the `IdTable: Oop → u64` form the identity
  domain saved with the image.
- **Exhaustion** of the 48-bit space is an allocation failure, never wrap-around.

## 3. Ownership and authority

Authority is a function of (current logical process, storage tag, operation), never of the
reference. Every object carries its subdivision's tag in H1 from allocation; the authority tables
map tags to regions, grants and leases, and one access barrier per logical location checks each
access against the process's cached tag sets before it touches contents. Because another process
is refused before it reads, private storage needs no fences: ownership pays for the memory model.
[ADR-002](adr/ADR-002-ownership-and-access-barrier.md) governs it, with ADR-018 (leases and
footprints) and [ADR-015](adr/ADR-015-memory-model-race-freedom-through-ownership.md) (the memory
model); the terms are the [glossary](glossary.md)'s.

### The authority structures

Runtime-protected structures reference each other by id, never by address:

- `Domain = Process(pid) | Actor(aid) | Shared | Escrow | Discarded | Runtime`; an `aid` is an
  actor table slot and its generation (M4 slice 0).
- `Region { domain, root_sub, sealed, escrow, grant_tree, range_grants }`
- `Subdivision { region, parent, children, kind: Registered | Fresh(LeaseIdx) | Default(Pid) }`
- `Footprint = Sub(id) | Range { obj, first, len, layout_ver } | Union(..)`
- `Lease { kind: Exclusive | ReadOnly | Alloc { dest, delegable, quota, fresh_sub }, footprint,
  principal, issuer, lifetime, state, grant_class: Ordinary | TransactionLocal(age),
  ledger links, wait_queue }`
- `SharedRef { region, RW | RO }`, `TransferUnit { region }`,
  `Endpoint { state, recipient_domain, unit, disposition }`

**Subdivisions.** A fresh-storage footprint is one subdivision per allocation lease. Allocating
under the lease writes its id into H1, so the footprint grows only by fresh allocation. It is
parented under the issuing lease's subdivision at creation, so a return consolidates by ending
(ADR-018 C.4). A `Default` subdivision is a structured child's default allocation lease, created
at its first allocation (ADR-018 A9.1).

**Regions.** A region is a logical ownership domain, never a root set (ADR-002 amendment):

- membership is the subdivision tag each object carries from allocation;
- region state is one table entry, so transfer and discard touch no object;
- liveness is ordinary reachability, so the collector reclaims unreachable members of a region
  or a sealed unit at any time;
- escrow publication validates only what the root reaches, and explicit registrations are the
  one structure that keeps members alive.

### The authority tables and the tag budget

The tables hold regions, subdivisions and footprints by id in maps, each with a high-water mark
(ADR-018 A.7, M4.0).

- **Retired tags.** A tag below the mark without a record is retired. It belongs to no region and
  keeps one bit, the kind of its former owner, so retirement changes no verdict. A freed
  footprint keeps one validity bit.
- **The tag budget** counts the tags issued and the tag credits admissions hold. An image lineage
  holds at most 2³² − 3 tags at once.
- **Batches of reserved subdivision records** (ADR-021 E.4 f; ADR-002's amendment; WS-A11.5).
  Each worker's thread takes 64 tags at a time under one write lock. A structured child's default
  lease takes its record from its worker's batch without the lock. Such a record answers a lookup
  by tag as one of the map does, moves into the map before anything would change it, and ends and
  retires in its slot under the read lock. The budget counts the batches' unused tags as
  reserved, neither issued nor available.
- **The tag census** (ADR-022 J row 5; ADR-002's amendment; WS-A12.3). A retired tag awaits a
  census: every full collection after a session's first retirement batch notes each survivor's
  tag in a bitmap over the issued range. The tables free the retired tags it proves absent —
  their bits cleared, every authority cache flushed inside the collection's round — and issue them
  again before the mark grows, the mark coming down over the free tags at its top.
- **Batches and the census.** A batch's retired slots and unused tags return once the batch has
  left the tables; no tag inside a batch the tables hold is freed. The budget counts the tags
  returned (`reissued`) and the tags held below the mark, against which an admission's credit is
  checked.

### The access barrier

Each process carries an `AuthorityContext { home_domain, alloc_stack, leases, cache_rd[16],
cache_wr[16] }`. The two caches are per-operation tag sets: a hit means "this tag may be read" or
"may be written", which makes the fast path two loads and one compare.

**One access barrier per logical location** dispatches on the H1 tag:

| H1 tag | Access |
|---|---|
| value | reads allowed, writes rejected |
| runtime-protected | rejected outside trusted primitives |
| shared region | the versioned-cell protocol ([part 5](#5-transactions)) |
| private region | tag-set probe (two loads, one compare), then direct access |

A miss refills the sets in one cold call and re-executes the bytecode. The slow path walks
subdivision → region → grant tree → the process's leases, and fails with `OwnershipError` before
touching contents. The barrier costs 2.2–2.4 % in dispatch-bound interpreter code (ADR-002
Evidence).

**The caches** (ADR-021 E.4 a, c; WS-P1.2):

- The sets are direct-mapped, a tag's way `tag & 15`. Collisions are rare: the measuring build
  (`--features barrier-stats`, never shipped; each context remembering the last 8 tags of each way
  since its flush) counted them on at most 0.000 49 % of the probes over the suite, G.5's program,
  the stage-6 soak's selection and a browser session. The other misses are a tag's first use and
  its first use after a flush.
- The heap's header and slot accessors that a shared read crosses crates for are `#[inline]`
  (ADR-019 D.9 "Inlining"), so the barrier's and the bytecodes' code reads the heap without a
  call, as thin LTO would have it; the release profile keeps `lto = false`.
- A subdivision with a live range grant is decided per access. That decision reads the grant
  table's range index — the range parts of the live grants per target identity hash, ordered by
  first slot, apart from a region's subtree grants — and finds the grants over the slots it
  touches in O(log n) (ADR-022 J row 4; WS-A12.2; measured by `family_costs`' `parks`).

### What primitives may read and write

- **Arguments through the barrier.** A primitive reads a caller-supplied object through the
  barrier too. The argument Arrays that `perform:withArguments:`, both `valueWithArguments:`,
  `fromFields:` and an actor send spread are read with the process's authority
  (`primitives::read_arguments`), so a retained alias cannot launder contents through a trusted
  read (ADR-002 notes, ADR-017 review fixes).
- **Application storage.** More generally, a primitive that receives application storage, as its
  receiver, as an argument or through them, authorizes each read and write under the calling
  process's authority before its first effect. The trusted accessors serve runtime-protected
  objects and completed values, and storage that is fresh or already authorized. The host has no
  authority context, so a host primitive authorizes what the host will read (ADR-002, WS-K1).
- **Positive identity.** What a trusted primitive reads or writes *through* — a class's method
  dictionary, a control's registrations, a closure's block and outer context, a handle's record
  index — it takes by positive identity, never by class, shape or length. Any method may name any
  primitive, and `basicNew:` makes an instance of any class with chosen slots (WS-K33, WS-K34;
  §28.2, §28.3).

What counts as positive identity:

- a behavior, only when the class table records it (`Interpreter::is_recorded_behavior`);
- compiled code, contexts and the runtime's capabilities (controls, shared regions, lease, task,
  cancellation, transfer-receiver, scope, shared-reference and actor handles, safe callables),
  only when runtime-protected, as only the runtime's constructors allocate them;
- a failure description, only as the encoder completed it.

### Closures and method installation

The rule takes a closure's block and outer context each as the runtime's. What binds them as the
pair the closure was made over is that **a closure's slots are written by the runtime alone**
(WS-K40; §6.8.1, §6.8.4):

- `createBlock` fills them, and `shallowCopy` copies the three as they are.
- `instVarAt:put:` and `basicAt:put:` refuse a `BlockClosure` with `OwnershipError`, as for
  runtime-protected storage. The string builder and `exceptionSignal` fail into their methods
  (`Interpreter::is_closure`). A closure is its creator's own object, and the barrier alone
  admits those stores.
- No receiver-variable store reaches a closure, without a check per store, because **a method is
  installed only in the class it was compiled for or a subclass of it** (D141; §28.3, active
  storage safety). `behaviorInstallMethod`, which every install path reaches, refuses another with
  `InvalidArgument`.

Every method a receiver runs, a super send's too, was therefore compiled for an ancestor of its
class; the verifier bounds its receiver-variable indices by that class's instance variables; and
`BlockClosure`, `IdentityObject` and `Object` declare none. The rule keeps a closure's copy, given
another context of its own process, from writing that context's argument slots (which
`Context >> tempAt:put:` refuses) and from returning from a live activation it was never given a
block of. No layout changed: ADR-005's closure keeps its three slots. A new writer of program
objects, and a new install path, keeps the rule.

### The rule for future writers

A trusted writer refuses an object of tag 1, and an object of tag 0 unless the lowering is
building it. So nothing writes a compiled method or block, its inner objects, a Symbol or a
read-only literal once the method exists for anyone else (ADR-033 G.4, H.3; WS-FC1).

- The frozen code region (`--gc-frozen-code on`; [part 4](#4-processes-scheduler-ledger), "The
  shared heap") rests on this rule: it has no store barrier, and a store into it would leave a
  slot outside its outward list.
- Every new writer keeps the rule: a primitive, the in-image compiler's install (which writes the
  method dictionary, never the method), M10's `become:` and save, the JIT's compiled stores.
- The region verifier's write guard (`frozen-verify`) fails a writer that breaks it; it is a gate
  of `scripts/check.sh` and of the release gate (WS-FC4).

### The quiescence handshake

Suspending authority through retained aliases (§4.15.6) uses a **quiescence handshake**:

1. the grant is marked pending;
2. every worker executing an affected principal flushes its authority cache at its next
   safepoint;
3. the grant becomes active.

The same handshake serves transfer acceptance, registration, sealing and GC. Boundary validation
(§7) runs under the acceptance lock and the handshake, so mutation cannot invalidate it.

### Transaction-local grants

Inside a transaction (M6; ADR-020 H.2, H.5, H.7, I; WS-A10.2), a plan admitted inside an attempt
grants with the same compound acceptance, but its borrows and allocation leases are
*transaction-local*:

- **Class and holders.** They are of class `TransactionLocal(age)`, the transaction's, held by
  the invocations (`Holder::Invocation`), each per-position grant knowing its position. A
  member's default allocation lease excludes transaction-locally too, without a lease record.
- **Exclusion.** Such a grant excludes for real: the holder and its delegates are admitted,
  another execution of the same transaction meets `OwnershipError`, and an external one that only
  it refuses waits for its return and revalidates (§4.16.6).
- **Return.** The family's owner returns the grants: a member's at its establishment, after the
  merge or the discard; the operation's at its end; an abandoned operation's once every member
  has stopped. They never return at a re-execution. A member's explicit return of one is deferred
  to its establishment, and an explicit return of an ordinary lease stays refused inside an
  attempt.
- **Inspection.** Ordinary inspection never shows them; `RuntimeDiagnostics leases` answers
  `#transactionLocal` with the transaction.

### The memory model

Ownership pays for the memory model (ADR-015). Owned and actor-owned storage, completed values
and sealed bindings are accessed with plain loads and stores (relaxed single-word atomics, no
fence, no log), because another process is refused before it touches the contents (§4.2). Only
shared cells use sequentially consistent operations (§3.3–3.4).

Privacy belongs to the logical process, not the thread. A process, its authority or an actor turn
moves between workers only through a synchronizing hand-over, each a release on one side and an
acquire on the other, once per hand-over:

- the scheduler's queue;
- a handshake round;
- borrow and lease acceptance and settlement;
- escrow publication and claim;
- the mailbox;
- the code-modification boundary.

### Attempt modes

Transactions and Level 0 add their logging, validation and guards only inside an attempt, by
mode-specialised dispatch instead of a test per access (ADR-015 §4, as amended by ADR-019,
ADR-022 and ADR-028). `Interpreter::run_for` picks a process's mode once per quantum, and every
function a step reaches — the barrier's slot, byte and word accesses, the send, a primitive's
instantiation — is compiled once per mode.

| Mode | What runs in it |
|---|---|
| `Plain` | ordinary execution |
| `InAttempt` | a transaction's attempt (M5; ADR-019 C.1) |
| `Level0` | the continuation in a session under `--level0` (M8.0; [part 7](#7-level-0)) |
| `Speculative` | a helper running a speculative attempt (M8.0) |
| `Level0Chain` | a process with an open chain under `--level0=broad` (M9.0; ADR-028 B.5; WS-L2.1) |

- **Guarded access.** The barrier's `dispatch` tests the access mode's constant
  `AccessMode::GUARDED` first. It is false for `Plain` and `InAttempt`, whose instantiations the
  compiler keeps as they were, and true for the `Speculative` mode's access (WS-L1.1). That
  access reaches only what any process reads plainly — completed values, read-only identity
  objects, sealed bindings (ADR-015 §1) — and the attempt's own allocations, tracking nothing.
- **The chain's mode** (`Mode::CHAIN`) is the one `run_level0` dispatches to. Its access is the
  transactions' `AttemptAccess` over the chain's record: an owned store logged and a shared one
  buffered ([part 7](#7-level-0)).

## 4. Processes, scheduler, ledger

*Governing ADRs: ADR-003.* (This part awaits its restructuring.)

A `Process` is a runtime-protected identity object with state, continuation, dynamic bindings,
process-local storage, cancellation state (`requested`, `reason`, `mask_depth`), pool, base
priority, trace, authority context, ledger link and transaction slot. Its continuation is a
heap-allocated segmented logical stack of frames `{method, pc, receiver, temps, operands, home,
epoch, marker}`; the interpreter is a flat loop and no native frame lives across a logical
suspension point. A step reads its frame's bytecodes at the place its worker last located them,
valid until the next round of the handshake, and decodes the instruction inline (slice WS-T0;
ADR-005's amendment). Migration hands the `Process` to another worker; helping runs another
process's continuation with that process's authority. `thisContext` is a lazy `ContextRef`.

Cancellation requests are set by capability holders and delivered only at `park()`, explicit
checks and safepoint polls when `mask_depth == 0`; only the runtime masks, during continuation
establishment, publication, authority return and settlement.

The scheduler runs N workers (default cores − 1) over per-worker deques and a global injection
queue, with stealing filtered by pool eligibility and three priority bands under weighted
round-robin. A per-worker `attention` word polled at sends and backward branches stops the
worker at a safepoint for a collection, a quiescence or a stop. `--reference` replaces this with
one deterministic seedable worker and named checkpoints. As built in M2 slice 2 (ADR-011 A.2 and
its implementation notes):

- The deques are mutex-protected band queues; Chase–Lev waits for a measurement that shows the
  lock (at M2's exit the queue locks took about 1 % of the samples, so it is not adopted).
- Cancellation reaches a parked target by a wake, not through the attention word. A target parked
  at a checkpoint — held there under a script, or in `Checkpoint await:` — leaves the hold list or
  the awaiters where the cancellation is delivered, before its `ensure:` blocks run
  (`Scheduler::withdraw_checkpoint_waits`; ADR-011's fix notes "WS-K29"); its arrival stays
  recorded. A join held at `#scopeJoinParked` whose step goes on without arriving there again —
  the owner's cancellation accepted, the scope settled — leaves the list too; a scope's join that
  any other wake reaches parks at the hold again.
- `--reference` stays the default.
- `--parallel`/`--workers N` select the parallel executor, and with it the JIT, on by default
  since slice WS-J5a (ADR-036 F; `--jit off` the opt-out). On Windows the default is one processor
  group's processors less one, and Windows places the workers at every count: the administrator's
  decision D123 (`session::WORKER_DEFAULT`; ADR-024's section "Windows' processor groups for the
  workers", slice WS-N5). Only the measuring build `worker-groups` gives each worker a whole group,
  the groups' shares proportional to their processors (`mt_platform::WorkerPlacement`).
- Sleeps end on the scheduler's clock (`mt_sched::Clock`, ADR-011 notes "WS-K3"). The parallel
  executor's clock is the monotonic one. The reference executor's is a virtual clock under
  `manytalk test` and the boot phase: it jumps to the earliest deadline once nothing is runnable
  and no service operation is pending, so a test's sleeps replay with its seed. Under `manytalk
  run` and `manytalk serve` it is the monotonic clock, and its idle wait ends at the earliest
  deadline.
- A deadlock is reported only while no service operation is pending, and an operation stays
  pending until its completion, handed over on a thread of the blocking-service pool (§27.1), has
  queued its process (`Scheduler::service_completed`; ADR-011 notes "WS-K4"). Only the operations
  a process parks on are handed over: a synchronous one, which its worker waits for itself,
  bypasses the pool's waker (ADR-011 notes "WS-K6").

At M2's exit (ADR-011, "Implementation notes (M2 exit)") the parallel scheduler gained the
levers that short futures need:

- *Batch stealing.* A thief takes the front half of a victim's deque in one steal.
- *Spawning into idle workers.* A spawn goes into the deque of a polling idle worker, or into the
  pool's injection queue.
- *Idle workers.* An idle worker polls for a few tens of microseconds, then sleeps on its own
  thread until a push wakes it — one worker per push.
- *Global locks.* The slot table is sharded, the ledger's child records live in 16 shards
  with atomic admission, and no shared lock remains on the allocation fast path.
- *Base priority.* `Task priority:` changes a child's band wherever the child is, and children
  inherit their creator's band (§6.2, §8.11.6).
- *Pools.* `--secondary-pool N` adds a second pool with workers of its own (`Task execute:on:
  #secondary`, §6.6).

*A concurrent collector was designed (ADR-030, parked by D84 beside an alternative, ADR-030A,
parked by D93; the collector work stream R, not built): beside the stop-the-world collector
described below, a non-moving one with a level one in an execution context and a global, partial
level two, recycling garbage in place, the forced collection the only stop. The administrator chose
parallel copying alone instead (D93; ADR-032, decided by D94): one stop-the-world collector whose
copy the stopped workers and the heap's copy threads run together, built since slice WS-R1P.1
("Rounds" below), under ADR-032 E's heap rule and ceiling since slice WS-R1P.3, released as
ManyTalk 0.4. Zoning by age and by provenance (ADR-033) is designed, Proposed, its prototypes read
on a branch that never merges, and not built; its stage C, the frozen code region, is built (the
administrator's decisions D135 and D136; slices WS-FC1 onwards, "The frozen code region" below) and
released as ManyTalk 0.6 (H.3), on by default; sliding compaction (ADR-034) is built by slices
WS-RC0 to WS-RC4, `--gc-compact auto` the default since WS-RC2, and released as ManyTalk 0.5
(F.3); both come before the JIT's design round (the administrator's decisions D99 and D102; the
engine plan's rows RZ and RC).*

**The shared heap (M2 slice 2).** One `SharedHeap` serves every worker:

- *Semispaces.* Two semispaces of atomic words are reserved at their maximum size, so a word
  never moves and every access is a single-word atomic (§3.2); their virtual bases lie
  `SPACE_STRIDE`, 4 TiB, apart since slice WS-R1P.3 (ADR-032 E.9), and a session's heap reserves
  its ceiling per semispace (below), a refused reservation answered, never an abort. On macOS and
  Linux each semispace is a fresh anonymous mapping (`mt_platform::Mapping`: `mmap` and `munmap`,
  the administrator's decision D130; slice WS-K30), backed as its pages are touched and returned
  whole when the heap is dropped, so that a heap made after another pays the first touch of what
  it touches alone (the allocator's zeroed allocation before it, whose freed block macOS's
  allocator cleared whole for the next heap); the loader's from-space, which the image is decoded
  into and copied from once, is one too, and the heap's other blocks (the class table among them)
  stay the allocator's. On Windows the semispaces are the reservation described above; shared
  cells and region 0 (`var` class variables, class-side cells, region-0 objects) run the versioned
  protocol over their orecs, every access of it SeqCst (§3.3; ADR-019 D.2, since WS-T2.2 for
  region 0).
- *Worker handles.* Each worker holds a `Heap` handle with its own TLAB, attempt chunks,
  identity-hash stream and ID block.
- *The store site* (ADR-033 B; the administrator's decision D101; slice WS-Z0). Every store of an
  oop slot passes one function, `SharedHeap::store_site`, which the three physical stores call —
  `set_slot`, `set_slot_seqcst` and a `compare_exchange_slot` that takes —, and through them the
  interpreter's, the primitives', the shared protocol's, a commit's and a rollback's stores. It is
  the contract a young zone's check and a concurrent marker's half would fill and the JIT takes
  (B.9), shipped as a no-op: its body is behind features no shipped build enables (the census's
  store hook, and `barrier-verify`, the test in `scripts/check.sh` that no store bypasses it), so
  the shipped machine code is the same as before it.
- *Rounds.* An allocation that finds the space above the threshold leads a round of the
  safepoint handshake (`mt_heap::handshake`). The leader sets every other worker's attention
  word and waits until each slot is `PARKED` (or takes an `IDLE` slot to `HELD`). It then copies
  the live graph, tracing the roots the parked workers *lent* in place, and releases the round;
  since slice WS-A12.3 the copy also takes the **tag census** the heap's collection hooks ask for
  (`mt_heap::CollectionHooks`: every survivor's tag noted where the copy reads its header, the
  authority tables reading the bitmap before the release; ADR-022 J row 5, section 3).
  Every wait of a round spins 256 looks and then yields its thread between looks, never sleeping,
  so a worker the system has descheduled gets a core back (ADR-011 amendment at M4's close).
  Authority quiescence is the same round without a copy. A code modification
  (§28.3) rewrites its method dictionary or the globals table inside such a round (a *world
  stop*, ADR-015 H7).
- *The copy, parallel* (ADR-032 A to C; slice WS-R1P.1, the administrator's decision D94). Since
  slice WS-R1P.1 the copy is `mt_heap`'s `gc_par`: the leader offers a collection's seats — k − 1
  for k copying threads, chosen per collection since slice WS-R1P.4 (the count-up, below) —
  through the heap's job slot.
  The stopped workers take them first, a parked one from its safepoint's spin and a held idle one
  from its managed wait, whose thread the leader unparks; then the heap's **copy threads**,
  parked between collections — made by the count-up at the session's start (below), or under
  `--gc-threads` after the round of the first collection past 32 MiB live — and woken by the
  leader before it waits for the workers to park. The copy never waits for a
  seat, so under the reference executor, whose only worker leads, the copy threads are its
  helpers. Threads claim objects by a compare-and-swap of their header, scan from private
  stacks, hand work to idle threads through donation deques, and end each scan phase on one
  busy count; an attempt label's open chunk is shared by the threads, so its ranges stay as few
  as the serial copy's. Only the stops change: allocation, stores and the safepoint poll are as
  they were (A.1). The threshold, the TLAB size and `RuntimeDiagnostics collections`'
  `lastLiveWords` read the words the copy counted, not the to-space's top with its chunk
  tails, so a collection falls at the same word of a program at any thread count (C.3). An
  image's save and its load copy at one thread, the same code with no helper, so a heap and its
  restored image lay their objects out alike; so does every collection under the reference
  executor with a Level 0 form, whose candidacy reads the method cache, direct-mapped by the
  selector's address until 0.6.0, so that only one layout makes a seed repeat (ADR-032 question 2's
  scope as amended on 2026-11-12); since 0.7.0 the cache chooses a set by the selector's identity
  hash, two ways a set, so which entries it holds no longer follows where objects lie (ADR-026 B.5
  as amended, D153). The serial copy that came before, `Copier`, stays
  in the tests as the oracle the copy is checked against and is no longer shipped: since slice
  WS-R1P.2 Windows' reservation arm runs the same parallel copy, each copying thread reading the
  to-space through a view of its own (ADR-032 F item 4). Since slice WS-RC0 the tests and the
  never-shipped build `heap-verify` run a heap verifier after every collection, and hold the
  layout oracle of sliding compaction (ADR-034 E.4; `mt_heap::slide_oracle`): a serial compaction
  in place, the roots visited twice in its stop and the two visits' records compared, the
  survivors slid down in address order, whose heap ADR-034's parallel compaction must equal.
- *Sliding compaction* (ADR-034 A, B.1; slice WS-RC1; `mt_heap::compact`). Under `--gc-compact
  always` every full and requested collection compacts the active semispace in place, in the
  copy's round and on its job, its stopped workers and copy threads helping: a parallel mark into a
  bitmap of live words (an object claimed by an atomic or of its first word's bit, a deferred
  ephemeron key's header settled at its claim, bounded marking stacks with a rescan after an
  overflow), a summary that gives each region of 2 048 words its destination by a prefix sum and
  each block of 64 its offset, so that new(A) is three loads and a popcount with no forwarding
  word, the roots visited twice in the stop — to mark, then to rewrite, their records compared in
  every build —, and the regions slid in the order their waits allow, each object's references
  rewritten as it moves; the dense prefix below the first dead word moves nothing. **Shadow
  slides** (ADR-034 A.4 as amended; the administrator's decision D132; slice WS-RC6) bound the
  chains of those waits: the plan, one sweep, makes a region whose chain would pass 256 regions a
  shadow where its write range fits two regions; a thread with no other work takes it, lowest
  first, with a buffer of the shadow pool — a buffer of two regions for each copy thread the heap
  may run with (the start's count or the machine's most for a run-time setting, whichever is
  more), at most a 128th of its memory, made and counted with the side tables —, slides it
  into the buffer, waiting for none, and once its own waits are done copies it back and returns
  the buffer; a shadow whose waits end first slides in place. The cap bounds the plan's chains;
  the pool's buffer a thread bounds the run's, about n ÷ T + 256 regions for n regions slid at T
  threads, where too few buffers would leave about n ÷ (B + 1). So a heap that slides nearly
  whole no longer waits in one chain, and the layout is unchanged; regions of objects larger than
  two regions are never shadowed and still chain. The survivors
  lie from the base in address order with no gap, the layout oracle's at any thread count, and the
  collections fall where the copy's fall; the side tables, 2.2 % of the semispace, are made at the
  first compaction. An image's save copies. **When it runs** (ADR-034 B, C; slice WS-RC2):
  `--gc-compact auto`, the default, compacts the full collections whose copy would not fit under the
  ceiling — B.2's test at the collection's start in touched pages: the active semispace's, the
  larger of the idle one's and the carved words with the copy's tails, and the side tables' —, under
  a threshold bounded from the start by C′, the ceiling less the side tables, about 0.978 of it
  (the administrator's decision D116; slice WS-RC2d), so that a heap whose live words pass about a
  quarter of the ceiling compacts at E's floor of twice them instead of collecting more often. A
  heap copies while its threshold stays within the copying bound (half the ceiling less the
  chunks' tails, an open label's chunk among them), its pages ADR-032's; the pause that places
  E's threshold, or the live words and the leading request, past it **switches** the heap's pages
  — the idle semispace's given back in every pause while the heap compacts, the side tables kept —
  and a full collection that copies with E's threshold and its request back within the copying
  bound **returns**; the side tables are given back on the return and whenever a collection leaves
  the heap copying, and where they are refused the collection copies within its reservation, its
  round at the copying bound. `never` keeps the copy under half the ceiling, `always` compacts
  every full collection under C′; `RuntimeDiagnostics collectGarbageCompacting` compacts on
  request and gives the idle semispace's pages, the active one's above the threshold and the side
  tables' back, and `RuntimeDiagnostics compactions` reports the compactions (B.4). Since slice
  WS-E10.2 the setting, and the copy threads' count, change while the session runs
  (`RuntimeDiagnostics compactionSetting:` and `copyThreads:`, the web tools' System reporter):
  each is kept in force beside the heap rule, changed inside a world stop and read by the next
  collection from its start (`mt_heap::WorldStop::set_compaction`, `set_copy_threads`; ADR-034
  B.1 and ADR-032 B, D.4 as amended).
- *The frozen code region* (ADR-033 stage C, G.1 to G.8, H; the administrator's decisions D133,
  D135, D136; slice WS-FC1; `mt_heap::frozen`). Under `--gc-frozen-code on` (or
  `MANYTALK_GC_FROZEN_CODE=on`; on by default since slice WS-FC4) a session's load runs G.1's
  rule over the saved words — every compiled method and block, their inner objects and read-only
  literals that are no binding, every Symbol, `nil`, `true`, `false` and every completed value:
  about 13 MiB of the kernel image's 13.9, 94.8 % — and lays the selection out at `base +
  2·SPACE_STRIDE`, a mapping of exactly its words (`mt_platform::Mapping`) filled once, each
  selected object's from-space header forwarding there so that the load's copy answers it at its
  region address. No collection copies, marks or traces the region, requested ones and compactions
  included: wherever the collector meets a reference it first asks whether it lies in the region's
  stride (`space::in_region_range`, a precise range) and leaves it as it is — found by masking a
  semispace's base down to `2·SPACE_STRIDE`, so a heap that forms the region has its base aligned
  so, as the default base is, and no heap's semispace reaches past that boundary (both asserted; the
  review of slice WS-FC1, m1). The region's slots that refer out of it — the methods' `CLASS` slots
  and the bindings, about 19 500 on the kernel image — form the **outward list**, made at the load
  and roots of every collection: the copy forwards them and stores the new address back (the
  collector's own store, inside the stop), the compaction marks and rewrites them. A referent or key
  in the region counts as reached, a Symbol in it is kept, its objects' `IdTable` entries are
  carried over unchanged. Nothing else stores into it (G.4: "The rule for future writers" above), so
  it needs no barrier and the list changes only at a re-form. `locate` masks four spaces
  (`SharedHeap` declared `repr(C)` so that `active` stays within an acquire load's reach) and the
  count-up's scratch heap lies four strides up, whether a session forms the region or not. The heap
  rule's floor counts the region's words with the live ones, so that collections fall where they
  fall without it; a ceiling and a fixed heap count them once, B.2's test and `never`'s twice-live
  check on the ceiling less them, as they stand (G.2). Code compiled after the load lives in the
  ordinary heap until a re-form folds it in. A replaced method stays in the region as floating
  garbage, bounded by the region's words (G.6); **what only dead region code names** — a removed
  global's value, a class no table names — stays reached through the outward list (the review's m3;
  read as none on G.6's workloads) until a re-form or the next load. **The re-form** (G.7, H.9; the
  administrator's decision D136; slice WS-FC3; `mt_heap::reform`), asked by `RuntimeDiagnostics
  collectCodeGarbage` or tried under a ceiling where an estimate of the region's garbage — the words
  of the region's methods replaced or removed at an install since — covers the copy's shortfall in
  B.2's test, runs in one stop before the collection's copy: a full mark from the roots at the
  collection's threads (the leader and the helpers that take the seats of the heap's job slot), the
  region traced and the outward list no root, every object that holds oops traced strongly but the
  symbol table's array (so the mark is a superset of what the copy reaches); the fold-in's
  selection, G.1's rule run from the methods the class table's method dictionaries hold over the
  marked semispace (never a binding, an object of a tag above 1 or an open attempt's), what fits the
  reservation; the region's slide by ADR-034 A.3's formula over its range (64-word blocks, a dense
  prefix) in A.4's one-thread order; the selection copied above the slid top, its semispace headers
  forwarding there; then the copy, its `fwd`, batched claims, weak pass and symbol table mapping
  every reference into the region through the slide (`Region::map`, held for that copy alone), its
  roots the new region's slots that refer out of it. After it the `IdTable`'s region entries at
  their new keys, the outward list remade, the floor and the bounds on the region's new words, the
  pages above its new top given back. Under a ceiling the copy must pass B.2's test with the
  region's garbage counted, else the re-form is declined and the collection runs as it would have.
  The region is reserved at four times its load's words, at least 64 MiB of address space; a fold-in
  past it folds what fits. A heap with the region does not save (`ImageError::FrozenRegion`, G.5):
  only `manytalk build` saves, from a heap no load gave a region, and a running image's save, which
  would thaw it, is M10's. `RuntimeDiagnostics frozenCode` reads the region (`{ setting. words.
  objects. outwardSlots. formMillis. loadMillis. reforms. declined. reclaimedWords. foldedWords.
  lastReform }`: the region's own cost at the load, the whole load's time, the re-forms);
  `collections`, `heap` and `compactions` count the semispaces alone. On Windows since slice WS-FC2
  the region is a reservation of its own on the reservation arm, committed up to its words as the
  load and each re-form's fold fill it and given back above a re-form's new top, its commit counted
  once in the heap's commit charge under the ceiling (ADR-024 B.6, ADR-034 C.6; D124, D125).
  The measuring build `frozen-knobs` reports the region (`MANYTALK_FROZEN_REPORT`; the floor's
  alternative read on the semispace's own L retired by D138) and re-forms every n-th collection for
  the checks (`MANYTALK_FROZEN_REFORM`), the test build `frozen-verify` its verifier (a write guard in
  every physical store, the region against its load's or its last re-form's snapshot, the outward
  list's exactness, the symbol table's count) and seeded defects of the region and of the re-form
  (G.8, H.9), since slice WS-FC4 a gate: `scripts/check.sh`'s verifying binary runs the image suite
  under GC stress with the region formed, and the release gate's step 1d at the machine's counts.
  The serial oracles know the region since WS-FC4 — `Copier` (`copier-oracle`) and the layout oracle
  (`MANYTALK_SLIDE_ORACLE`) leave it in place and take its outward list among the roots, and after a
  re-form `Copier` maps its references through the slide as the parallel copy does —, so the release
  gate's aligned comparisons and determinism tests run at both settings.
- *The heap rule and its ceiling* (ADR-032 E, F item 3; slice WS-R1P.3, the administrator's
  decisions D92 and D94; `mt_heap::rule`). Each collection places the next as a budget B above the
  copy's top, read from its own readings, nothing counted on the allocation path: the full
  collections' allocation rate (the words carved over the mutators' time, the mean of three
  intervals) and every collection's pause per live word (the median of three) give the budget that
  keeps the pauses at 2.5 % of the time, at least the floor of twice the live words and the initial
  threshold, at most the threshold's bound; a smaller budget waits for four quiet intervals and
  halves at most. Requested collections never grow it. Under the reference executor time is
  counts — the steps the executor adds once a quantum, κ = 0.11 steps per copied word for the
  pause —, so its collection points repeat per seed at any copy-thread count; the parallel
  executor's rule reads the wall clock. The **ceiling** is the heap's memory over both semispaces,
  a quarter of physical memory by default (`--heap-limit` sets it, above the quarter or below):
  each semispace reserves the ceiling, and the threshold's bound is half of it under
  `--gc-compact never` and C′ under `auto` and `always` (ADR-034 B.1, B.3, C.1; D116), the pause
  per live word read per method (C.2); at
  the bound a request that still does not fit after a collection is out of memory, counted from
  the copy's top. `--heap-fixed` holds the heap at a size instead, the rule inert, for runs whose
  collection points must not depend on it. Between rounds copy thread 0 touches the idle
  semispace ahead of the copy that will fill it — up to the live words, their growth since the
  last collection and the copy's tails, no growth expected after a requested collection (F item 3
  as amended by D138; slice WS-FC6) —, and gives its pages back after a shrink
  (`madvise`, Windows' decommit); a collection's leader cancels and joins that work before it
  opens the round. While the heap compacts nothing is touched ahead of the idle semispace, the
  side tables are touched ahead instead, and a shrink's give-back runs inside the pause, as it does
  in every pause of a switched heap whose threshold lies within the copying bound, for the return
  (ADR-034 C.5; D113). On the return, after a requested compaction and after any collection that
  leaves the heap copying, the side tables' pages are given back and the tables kept,
  so that the next compaction pays the first touch of its share alone (slice WS-RC2c; on macOS and
  Linux, and on Windows' reservation arm, whose tables are reservations of their own committed
  ahead of the mark and decommitted, slice WS-RC3; elsewhere they are freed). The rule replaced
  the threshold's doubling when the survivors filled half of it, and its doubling by time under
  several workers.
- *The count-up* (ADR-032 D.3 to D.6; the administrator's decision D95; slice WS-R1P.4). At every
  start of `run`, `test`, `serve` and `verify --fixpoint`, before the image loads, the session
  counts its copy threads up on a scratch heap of its own (`mt_heap::count_up`), copied by the
  shipped copy: first a doubling sweep from 64 KiB to 4 MiB at one and at two threads finds V₀, the
  smallest copy two threads do faster than one; then a copy beyond the largest cache the machine
  reports (`Topology::cache_bytes` and a quarter more, at least V₀), so that the knee reflects
  memory rather than cache, runs at 2, 4, 8 threads and on to the cores less one, stopping at the
  first step that gains less than 5 % — the knee —, within a budget of 100 ms looked at before each
  step (D97; the start waits for it, D96). On Linux the scratch heap alone is advised for huge pages
  (`madvise(MADV_HUGEPAGE)`), which cuts its first touches. Its footprint stays under the session's
  own heap ceiling and its copy at most 256 MiB; where the copy beyond the cache does not fit, or
  the count-up cannot count (one core, a refused scratch heap, the budget spent before the knee's
  first step), the knee is D.6's count, placed `spread`. Each step creates its copy threads, placed
  as `--gc-placement` says (`compact` with the count-up: a slice's cores, then the next slice's, by
  affinity on Linux and Windows, by the QoS class on macOS; on both around the start thread's
  processor, whose core no copy thread takes); those of the knee stay and are lent to the session's
  heap (`CopyPool`). Each collection then copies with one thread below V₀ of the last live words L
  and min(knee, ⌊L ÷ V₀⌋) above it: L is an exact count, so the count follows the program and moves
  no collection point. Nothing is kept between starts; `--gc-threads` replaces the count-up, and the
  reference executor with a Level 0 form copies at one thread without one. **A start on a busy
  machine** counts up as it finds the machine, and nothing counts again later (the administrator's
  decision D107: "a busy machine results in a different tune-in as the machine can well also stay
  busy. So a CLI override would be a better idea to handle this."): there `--gc-threads <n>` (or
  `MANYTALK_GC_THREADS`) sets the count and skips the count-up. **Large live heaps** are the
  override's other case (the administrator's decisions D108 and D109): the knee is read on a copy of
  some tens of MiB, and on the three machines read it stopped mostly at 8 on the release machine, at
  8 or 16 on the administrator's Windows machine and at 8, 16 or 32 on the administrator's Linux
  machine, while rung 10's churn over 1 GiB live paused 74.52, 96.43 and 84.29 ms there under the
  default and 18 to 44 ms at the cores less one (15, and 63 on the 64-core machines), the count at
  which every counted sample passed D92's 50 ms and 5 % on all three (slices WS-P9.1 and WS-P9.2).
  So the documents advise `--gc-threads` with the cores less one from about half a GiB live, a
  reading of three machines, not a default. A probe that tried the next count up on a session's own
  full collections (D108; slice WS-R1P.9) stays in the measuring build `count-up-knobs`
  (`MANYTALK_GC_PROBE=1`) and is not shipped (D109): its one-collection comparison was flattered
  by a heap's growth and deflated by a collection's place in a loop. The scratch graph is trees of
  small objects with pages of 1 000 slots among their leaves and, since slice WS-R1P.7 (D105), a
  share of its words in salt, very small objects of 0 to 3 slots scattered among the pages and
  leaves (`count_up::SALT_PERMILLE`, 0 as shipped: on none of the three machines did a share or
  one of slice WS-R1P.8's variants of the knee's copy make the grid's best count the usual knee,
  and the count-up is left as it stands, D108; the measuring build sets the share at run time with
  `MANYTALK_COUNT_UP_SALT`). An observer
  compares every full collection over 64 MiB live with the count-up's rate and reports a mismatch
  when 4 of the last 8 read past 2.5 times the count-up's prediction (`count_up::OBSERVER_FACTOR`,
  set from slice WS-P9.1's readings; `RuntimeDiagnostics copyThreads`, `gc-log`); it changes
  nothing during a run, and a count chosen too low reads as on time to it. Windows' reservation arm
  counts up and places alike since slice WS-R1P.2.
- *Hand-overs.* Owned words are plain relaxed atomics with no fence (ADR-015). Every movement of
  a process or of authority between workers is a synchronizing hand-over: the scheduler's slot
  and queue mutexes, the round's acknowledge and release, the ledger's locks, the service
  queue. ADR-011's slice-2 notes list each with its ordering.
- *Shared state.* State every worker must see lives in the session's `World` (code epoch,
  outcomes, fault scope) and in `SharedTables` (`RwLock<AuthorityTables>`). The symbol table is
  read and changed under the heap's symbol lock (`SharedHeap::symbols_lock`), which the
  interpreter's interning and the live compiler's share, a full table growing by a copy made and
  installed in one critical section; since slice WS-W2.3 it is weak: every copy, a collection's
  and an image load's, drops a Symbol nothing else reaches and compacts the table in its order
  (ADR-023 D.3). Facility handles are published with release/acquire ordering: settlement writes
  `STATE` last, and observers read it first.
- *Code modification.* The code-modification world stop (ADR-015 H7) covers method
  installation and removal, `Smalltalk at:put:`, the publication of a value class declared at
  run time (its superclass's `SUBCLASSES` and the class table) and the sealing of bindings.

**Weak references (ADR-023; slices WS-W1.1, WS-W2.1, WS-W2.2 and WS-W2.3, runtime layout version
10).** The corpus's weak structures — `WeakArray` (`#type : #weak`, the weak format, kind 4) with
the `WeakIdentitySet` over it, and `Ephemeron` (`#type : #ephemeron`, kind 5) with the
`WeakIdentityKeyDictionary` over it — are cleared by the copy itself. The copier records every weak
object and ephemeron it moves and leaves their slots; once the roots are traced and the scan has
drained, it asks the collection's **weak policy** for the treatment of each one's own H1 tag
(ADR-023 B.2; `mt_heap::weak`, the tables' `AuthorityTables::weak_treatment` behind the hooks'
`weak_policy`): the runtime's own tables (tag 0) allocation-weak; region 0 and every shared region
strong; a process's or an actor's region strong while a grant or a structured operation's default
allocation lease lends it, or while its domain is inside a transaction attempt — the processes the
collection traces report it themselves —, and otherwise application-weak, an identity referent
nothing else reaches cleared to `nil`, a value never (a store refuses one, decided by the
referent's header branch: the administrator's decision D47). A strong one's slots are forwarded as a
pointer object's, so its referents live exactly as they would; the policy is computed afresh at
every collection, and no access path, barrier or cache changes. An ephemeron whose key the copy has
not reached waits — the first deferral on a key sets the GC mark of its from-space header and
threads the waiters through its H1 —, and is released when the copy reaches the key, each at most
once; those still waiting when the scan drains are cleared, key and value part together, so a value
that reaches its own key keeps nothing alive (D.1). The weak pass then clears the weak slots whose
referents did not survive. The runtime's own structures are weak too (slice WS-W2.3): the symbol
table (above; D.3), and the actor table, whose idle, unheld records the ledger names to the copy as
**ephemeron roots** — each record's reference the key, its behaviour, name, reporter and environment
the value part (`mt_heap::EphemeronRoots`, settled after the fixpoint) —, so the collection that
finds an idle actor unreached passes it to `#terminated` and reclaims its record (D.4), and a spawn
that finds the table full collects once before it refuses. Nothing is finalized (Companion §1.4).
An image's load holds every weak object but tag 0's, and every ephemeron, strongly (D.6). What it
costs on the release machine: a heap without weak objects collects as before, 100 000 four-slot
`WeakArray`s add about 0.19 ms to a 10 ms pause, a collection over 10⁵ ephemerons in a chain
pauses 1.48 times as long as over the same pairs held strongly, linear in the pairs, and the symbol
table's pass adds 0.03 to 0.3 ms to a collection of a small heap (ADR-023's notes of slices W2.1,
W2.2 and W2.3).

The **admission ledger** (§27.6) holds slabs of `ChildRecord` (in sixteen shards),
`EndpointRecord`, `LeaseRecord` and `ScopeRecord` (each with its bounded aggregate inline), which
grow at reservation time, never at acceptance, up to the published capacities; a live bitmap per
slab keeps every walk of a slab's records — the collector's root trace among them — to one step
per live record and one word read per 64 slots of the slab's peak (slices A15–A16, Foundation
§29.1). The actor table's trace and the authority and scheduler tables' maps still follow their
peaks (ADR-011's note on §29.1).
`ledger.reserve(plan)` precedes every compound acceptance; acceptance flips the reserved records;
settlement walks their intrusive links without allocating. Every allocation carries an
`AllocationClass` (Application, Admission, Settlement, Reporting) for fault injection.

**M2 interfaces (ADR-011, Accepted 2026-10-18).** The design round of milestone M2 fixes, in one record, the
interfaces the implementation streams consume: the reference executor and its arrive-and-hold
checkpoints (A), the wait protocol — `WaitReason`, `wait_edge`, park as a re-executed send (B) —,
the facility objects as runtime-protected heap layouts plus ledger records that die at settlement
(C), boundary invocation and validation (D), shared storage as versioned cells (E), failure
publication through the trusted encoder and `Exception cause` (F), the ledger skeleton and the
fault hook with its operation discriminator (G), and the corpus classes of `Kernel-Concurrency`,
`Kernel-Shared` and `Kernel-Transfer` (H). It is long and detailed, so this document does not restate it;
slice 0 (the shared vocabulary in `mt-core`, `mt-process`, `mt-ledger`, `mt-conformance`, the
corpus skeletons and runtime layout version 2) landed on 2026-10-17, and slice 1 (WS-A: the
reference executor in `mt-sched` and `mt_interp::executor`, the ledger records, the wait protocol
— `Step::Parked`, the `Resend` frame, `run_for` —, the checkpoint and schedule primitives, the
`childCreate` skeleton with `Future`/`Task`, `--seed`/`--seeds`) the same day; its deviations are
listed in ADR-011 "Implementation notes". Round 2 of the facilities (WS-F2, the same day) completed
C.3–C.4: a child's unhandled exception is encoded by the trusted encoder at result assembly —
reached from the executor through `Interpreter::set_failure_encoder`, since the encoder lives
above `mt-interp` — and delivered typed or as `IndependentFailure` by `futureValue`, which moved to
`mt-facilities` with `futureException` and `futureAwaitOutcome`; a cancelled child publishes a
`CancellationDescription`; a transfer-mode child's `TransferResult` is published into escrow by a
resumable settlement that parks at `#escrowPublishBeforeAcceptance`/`#escrowPublished` — and,
since slice WS-K28, parks there again when any wake but the release picks it —, claimed through
`TransferReceiver` (`claim_escrow`), abandoned into managed discard (`discard`), and
abandoned with its unit discarded when the recipient terminates; the cancellation capability is
a bearer handle over the child record. Settlement proper still allocates nothing. The corpus protocol of H landed with WS-C the same day: `SharedQueue`, `SharedDictionary`, `Generator` over a producer task, `TestRunner isolated`, `TransferResult build:` and `Context >> tempNames`.

**M3 interfaces (ADR-017, accepted 2026-10-18).** The design round of milestone M3 fixes the actor
runtime: an actor is a ledger record (the actor table) with a home region in `Domain::Actor`, one
shareable `ActorReference` object (its identity) and an owner-bound `ActorControl`; turn authority
is an `actor` field of the turn's `AuthorityContext`, admitted by the slow path of the barrier;
every accepted message is a child record whose turn process materialises when the turn starts, so a
queued message has no process and no scheduling decision can start it early (§13.1); acceptance
follows §15.2 under the actor's lock, inside a world stop when transfer envelopes move regions into
the actor; mailboxes reject (`MailboxFull`) or let senders wait with a FIFO hand-off (Companion §3);
requests answer a `Task`; closing runs the seven steps of §15.7; `RuntimeDiagnostics actors` and
`waitChains` present known wait edges and cycles (§31.1); idle actors travel in the image as a
persisted root under their original region tags. `Transcript`, `SystemChangeNotifier` and the web
listener become actors (ADR-014 §5), the listener with a clean stop. WS-A4 builds the actor core
slice by slice: the vocabulary (A4.0) is `mt_ledger::actors` (the actor table beside the child
records), `AuthorityContext.actor` with `Principal` in `mt-authority`, `Process.turn`, the actor
layouts of runtime layout version 3 and the corpus package `Kernel-Actors`. Turns (A4.1) live in
`mt_interp::actors`: a message accepted while its actor is idle starts at once in its sender's
primitive (`start_turn`), a turn's settlement ends with `finish_turn` on the settling worker, which
reports a failed one-way turn and starts the next queued message there; the actor primitives are
implemented beside that machinery and registered by `mt-facilities`. The diagnostics of §31.1 (A4.5)
are `mt_interp::actor_diagnostics`: the wait chains are computed from `Scheduler::wait_edges` and
the ledger without allocating — inside a world stop for `RuntimeDiagnostics waitChains`, inside the
executor's quiescence for the deadlock report, which names actor cycles. Idle actors travel in the
image (A4.6, `mt_interp::actor_persistence`): the build drains the boot phase, saves the actor table
and the authority marks as persisted roots 1 and 2, and opening the image retires every saved region
id and tag except the actor regions' tags, which are restored.

**System services and the web listener as actors (ADR-017 J, WS-E4).** The boot phase spawns the
`Transcript` service (`TranscriptService`) and the `SystemChangeNotifier`, binds their references
to sealed class variables (`TranscriptStream`'s and `SystemChangeNotifier`'s `Service`) and the
build saves them idle. `Transcript show:` is a one-way message: the service's turns write the
host device (`transcriptWrite`) and offer each piece to their subscribers — actor references and
`SharedQueue`s, never blocks (`ServiceSubscribers`) —, so output is asynchronous and ordered per
sender, `Transcript flush` is a request, and the CLI drains the service before it reads the
device (`Session::drain_transcript`: `run` before the result, `test` after every test). The
service keeps a bounded buffer of recent output (`contents`, `TranscriptService bufferLimit`
characters) in an `OrderedCollection` used as a queue, whose Array stays within four times its
largest size (WS-K2). The service is the default reporter of actor failures (`Actor
defaultReporter`). The code-modification
methods announce immutable `SystemChange` values to the notifier after their primitive succeeded.
The web server's `HttpServer` is the behaviour of a listener actor: each turn is one serving slice
ending with a message to itself (§15.9.4), so `#stop` — from `manytalk serve`, which drives the
executor in slices (`Executor::run_all_until`) and sends it with `Executor::send_to_actor` on a
`stop` line or the end of a watched standard input, or from the `server.stop` operation — is
served between slices; connection tasks stay `Task`s, kept across turns by their observation and
cancellation capability, through which `#cancelConnection:` (the `server.cancelConnection`
control, ADR-021 D.5, slice WS-E8.4) cancels one of them by the pid it recorded in its control
cell. The processes tool shows `RuntimeDiagnostics actors` and `waitChains`
(`diag.actors`, `diag.waitChains`) with cycles highlighted. Under `serve`, the host's
`report_unhandled` queues each report and `serve` hands the queue to the `Transcript` service
between two slices, in a doit of its own (D.5); `run` and `test` print it on standard error. With
`--sources-dir`, a `SourcesWriter` actor, whose turns are the one writer of the granted directory's
Tonel files, rewrites a class's file in place after each browser save — and since slice WS-E8.2
after each class definition, header change and new version, and a package's `package.st` after its
definition — through `mt-net`'s `fileWrite`, which the host confines to the package directories'
Tonel files (`mt_net::sources`; D.6); a removal is a warning naming what to delete by hand.

**Freeing actor records (M4 slice 0; ADR-017 amendment, D17).** An actor's record counts its
holds — every accepted message until its child record has settled and its turn's process is gone,
every endpoint naming the actor — and the release of the last hold of a terminated actor reclaims
the record (`Ledger::release_actor`: the executor after a turn, the paths that settle a message
without a turn, the closer of an actor that terminated at once). The actor table is a vector of
slots with generations; a reclaimed slot is reused under the next generation, and an `ActorId` is
a slot and a generation, carried whole by references and controls (packed like a child index),
`Domain::Actor`, turn contexts and principals. A stale id therefore names nobody: every lookup
compares the generation, a reclaimed actor's reference reads as terminated, and its regions keep
its id, which no later turn holds. `--ledger-actors` bounds the actors that exist at once;
`RuntimeDiagnostics actors` lists them and `actorCounts` counts the reclaimed ones. An image
(runtime layout version 4) carries the idle accepting actors at their ids and, per slot, the
generation its next actor takes, so a saved reference to a terminated or reclaimed actor restores
terminated. An idle actor nobody can reach is reclaimed by the collection that finds it so — its
record traced as an ephemeron root, its reference the key (ADR-023 D.4; slice WS-W2.3, "Weak
references" above) —, which ended the test runner's close of idle actors (the administrator's
decision D47).

**M4 interfaces (ADR-018, accepted 2026-10-19).** The design round of milestone M4 fixes structured
execution. Borrow and allocation requests are values in the one `under:` plan of a fork or a
collection; an accepted request is a lease record in the ledger and a grant in the authority tables,
which the barrier's slow path consults (subtree grants are cached like ownership, range grants are
checked per access, writes under a lease are boundary validated against the target's domain),
accepted under the tables' lock with the issuer's caches flushed and returned without a world stop
or an allocation. An allocation lease owns a fresh subdivision of its destination region, parented
under its issuing lease, so a return consolidates by ending. `TaskScope` forks are child records of
a scope record whose inline aggregate keeps K = 16 failures in aggregation order; parallel
collections and reductions are compact operations whose invocations materialise lazily on the
workers that run them, started by scheduler drivers. Every structured child polls its scope's sticky
cancellation word, settles its leases before its outcome, and every join accepts the owner's
cancellation without abandoning settlement (§8.9, §10.7). No structured obligation ends abruptly: an
owner that ends in a fatal error settles its structured children before it settles, and exhaustion
under a lease is a catchable `ResourceExhausted`. Primitive fills of storage under a lease validate
what they store, and a child's result is judged by the invoker's authority, fresh storage by lease
ancestry. The regions of forgotten processes and reclaimed actors are retired, one kind bit per tag
keeping every verdict unchanged. Tags stay 32-bit, so the tag space bounds a long-running image:
admission secures a tag credit for every child, so exhausting it is a `ResourceExhausted`, and
reissuing retired tags that a full collection proves absent was left to M7 — which measured the
tag budget's horizon and published it as a known limit of 0.1 —, the census and the reissue going
to M8 (the administrator's decision D37, question 10; ADR-021 E.4 h), where slice WS-A12.3 built
them (ADR-022 J row 5; section 3): since then the space bounds the tags held at once, not every tag
ever issued, and the horizon is the longest interval between two full collections it allows.

**Slice M4.0 (ADR-018 A, built 2026-10-18).** The vocabulary every M4 stream compiles against:
48-bit pids, `LeaseIdx` and `ScopeIdx` (`mt-core`); runtime layout version 5 with the structured
layouts and an `ORIGIN` slot beside every outcome slot that can hold a packed minimal failure —
settlement writes the origin there, because the packed SmallInteger keeps category, reason and
flags only; `WaitReason::Scope`, `Process.invocation`, sticky cancellation words,
`Marker::ScopeBoundary` and the `ScopeExit` and `StructuredJoin` native frames (`mt-process`); the
lease and scope record types with the inline aggregate and their capacities (`mt-ledger`); the
tables' map storage with retired tags and the tag budget, `Recipient::Owner`, `validate_result`
and `validate_structured` (`mt-authority`); the fallible allocation path
`Interpreter::alloc_tag` with its `home_tag` hook and lease branch, and `Interpreter::return_all`,
which settlement calls, as a stub (`mt-interp`); the structured primitive rows registered failing
(`mt_interp::structured`, `mt_facilities::structured`); the `Kernel-Structured` skeleton.

**Grants and borrows (WS-A6, ADR-018 B).** A lease is two records under one `LeaseIdx`: its
bookkeeping in the ledger's lease slab — holder chain by pid, lease tree, waiters, handle — and its
authority in the tables' grant table (`mt_authority::grants`): coverage (a subtree, a range of one
identity-confirmed object, a union, fresh storage, a shared storage's cells), mode, delegation,
holder, parent. A compound acceptance validates the plan under the tables' read lock, reserves
the ledger's records (whose indices the reservation pre-assigns) and the table's capacity, then
installs every grant under the write lock — the acceptance point — before the records are filled;
the issuer flushes its caches. The slow path admits an owner unless a covering grant suspends it
and a non-owner through a lease of its context; owners' and lease reads' verdicts are cached, a
write under a lease never is and has its stored reference validated against the target's domain.
A return removes the grant and frees the record without allocating, descendant-first, and
`Interpreter::return_all` runs it for every settling holder. A lent range takes its object's
subdivision off the cached path: every access to it is decided per object and slot (the barrier
probes the slots on a miss), primitives resolve whole objects (`resolve_object`), and structural
operations on lent storage answer `BorrowConflict` (ADR-018 C.8). A grant over a shared
storage is accepted inside a world stop, which marks the storage's `STATE` and orecs (B.5); the
shared primitives consult the grant table only while `STATE` records a grant. A plan's borrow
requests are resolved for the operation that carries them (`Interpreter::resolve_borrows`, B.7's
assignments) and validated whole; a sequential lending reuses one ledger record; a borrowing
entry that names a lexical cell is `InvalidCapture` (B.9).

**Allocation leases (WS-A8, ADR-018 C).** An allocation lease is a fresh subdivision of its
destination region, created at acceptance under the destination's root — or under the issuing
lease's fresh subdivision for a redelegation — from a tag credit its reservation secured, with a
record (`mt_authority::fresh`: holder, whether it is delegable — a depth until slice A9 —, quota
lease) beside its grant
(`Coverage::Fresh`) in the grant table; one `install_plan` accepts a plan's borrows and leases
under one write lock. Selected with `allocateDuring:`, the lease makes every allocation the
program asks for carry the fresh tag, while the objects the runtime creates for the execution
(closures, exceptions, reflective messages, templates, descriptors, completed values) stay in the
process's default domain (`Interpreter::runtime_tag`: its home region, or since slice A9 its default
allocation lease). The slow path's first rule for such a tag is the nearest
live fresh subdivision: its holder alone is admitted, with every write validated for the
destination's domain, as is every reference a primitive copies into storage it allocated there.
A lease ends by removal: its subdivision then names a dead lease, so the walk passes on to the
issuing lease's, or to the region and its owner — consolidation without relabelling an object.
A tree's quota is one counter in its root lease, charged in `Interpreter::alloc`; exhaustion under
a lease is `ResourceExhausted` in the allocating process. Temporary footprints are range records
over slots of a lease's fresh storage — named slots numbered from `NAMED_SLOTS` — that its holder
lends through the borrow plans and that end with the lease; a borrow of a dead one is
`InvalidFootprint` for every issuer, checked before the issuer's authority (one bit per footprint
id ever issued as a temporary).

**The stage-4 harness (WS-D4; ADR-018 I and M).** A schedule script binds a checkpoint to a role
and, since M4, to the role's *n*-th arrival there (`checkpoint:for:occurrence:`): the scheduler
asks the installed `ScheduleProgress` to count the arrivals of the matching processes per name and
constrains only the bound one, so the turns of one actor, which share its name, and the unnamed
invocations of a collection can be ordered one by one. `ActorControl >> close` arrives at
`#actorClosing` before the closing transition and at `#actorClosed` after it, before it answers.
The stage-4 rows are planned in `conformance/stage4-plan.toml`, and the conformance packages
`Conformance-Borrowing`, `Conformance-Allocation` and `Conformance-Structured` hold their tests as
skeletons that skip until the streams of ADR-018 N land (docs/conformance.md "Stage 4 plan").

**Cheaper children, slice A7.1 (ADR-018 G.2–G.3, built 2026-10-18).** Every `Process` object is
runtime-protected, so a child needs no region to exist: its `AuthorityContext` starts unbound and
`Interpreter::home_tag`, the allocation path's default branch, creates its region at its first
allocation from the tag credit its admission secured (`Process::tag_credit`; settlement hands an
unspent one back). A child that only computes never takes the tables' write lock. Run-time
creation is counted against the tag budget —
`OwnedRegion create`, a subregion's registration, a host's process, a child's or an actor's
admission refuse a spent budget with `ResourceExhausted` before any effect; an actor's home tag is
reserved with its record. Retirement is batched: `Scheduler::forget_settled` records the pid in its
slot shard, the ledger counts reclaimed actors, and `Interpreter::retire_settled` — asked at every
scheduling decision, forced when a host forgets a process — scans the live regions once and retires
those of forgotten processes and of actors whose record is gone, freeing their footprint records in
one pass (`mt_interp::retirement`). One batch runs at a time, and one more per threshold the
pending pids pass beyond the first, so a batch whose worker the system deschedules holds the next
back by a threshold at most (G.3 as amended at M4's close); a forced batch runs alone.

**Drivers, slice A7.2 (ADR-018 G.1, built 2026-10-18).** A collection's or reduction's invocations
are started by drivers: scheduler entries of kind `SlotKind::Driver(scope)` without a process, whose
ids lie beyond the pid space, so no reflection lists them, runnable in the bands like processes —
picked, requeued, stolen. An operation starts with as many as its pool has workers (one under the
reference executor) and a settlement that makes a position ready requests one if none is live
(`Interpreter::materialise_ready`, `Scheduler::request_drivers`). A driver step
(`Executor::run_driver`) claims up to 16 ready positions — one under the reference executor, so a
seed decides every interleaving — materialises them at once as runnable processes and requeues
itself behind them, so it never holds a claimed position unstarted; a step that finds nothing
ready retires the driver unless a position became ready meanwhile. An owner joining its operation
helps one of its drivers (`helper_hint` for `WaitReason::Scope`).

**The per-invocation path, slice A7.3 (ADR-018 G.4–G.5, built 2026-10-18).** Each worker's
interpreter caches the operations it serves (`mt_interp::invocations`): their `OperationView` —
kind, owner, band, pool, cancellation word, pid block, the per-position operands, consumers,
endpoints and plan leases the record shares as `Arc` slices, the operation's oops — read once under
the scope slab's lock and emptied at every collection, the entry selectors interned once, and up to
32 settled invocations' native processes, re-armed for the next ones. A collection's successful
invocation settles by one compare-and-swap of its position and one decrement of the unsettled count
(`MemberStates`, `Ledger::settle_succeeded`); the last one takes the lock to record the outcome.
Under the parallel executor a driver runs the positions it claims on its own worker, each for one
quantum (under the JIT eight times the steps outside an attempt, slice WS-J6) in a slot `Running`
from the start (`Executor::run_claimed`, `Scheduler::install_running`); one that yields or parks
becomes an ordinary scheduled process and the rest of the claim is spawned on the driver's worker
(`Scheduler::spawn_local`). The admission enumerates an `Interval` of small integers itself. The
scheduler keeps per-invocation state per worker: re-used slots, local spawns,
the forgotten count published in steps, one retirement batch at a time while the backlog allows,
padded counters, and unscripted checkpoint passes that touch no shared reference count; the lease
table answers a pid that holds no lease without its lock (`HolderFilter`).

**Retirement of what a soak kept, slice A7.4 (ADR-018 G.3 as amended, built 2026-10-18).** A
retirement batch also takes a forgotten owner's sealed regions — only the owner could unseal
them — and every managed discard; escrowed and shared regions stay. A retired tag keeps two bits
for its region's kind (process, actor, discard) and one for whether it was sealed, a retired
region id one bit (sealed), so the boundary engine, the barrier, `is_sealed` and
`RegionDescriptor >> isSealed` answer as before (`AuthorityTables::retire`,
`retirement_candidates`, `region_is_sealed`).

**Structured execution (WS-F3, round 1, built 2026-10-18).** A structured operation is a scope
record in the ledger (`mt_ledger::scopes`): its owner, the cancellation word every member polls
as its own, sticky (`Cancellation::sticky`), its members by position, the unsettled count, the
inline aggregate — the earliest 16 failures by position whatever their arrival order, the rest
counted, operation-level failures apart —, the recorded outcome of §8.9 and the owner's waiters;
a delivered failure names them by 1-based position and presents a minimal record as a `#minimal`
`FailureDescription`.
A task scope's forks are child records that name the scope and their position; each fork's
settlement (`Executor::settle_from`, D.3) returns its leases, hands back an unspent tag credit,
publishes its outcome into its `ScopedResult` and then records it in the scope, a failure or a
cancellation setting the word, which wakes the running members. The owner joins in a
`StructuredJoin` native frame, masked from its push to its pop, that accepts the owner's own
cancellation as C (`Cancellation::accept_in_join`) and parks on `WaitReason::Scope` until the
scope has settled. `TaskScope run:` runs its block above a `ScopeExit` frame: the unwinder stops
there as at an `ensure:` (`structured::innermost_boundary`), handler search for an `Error` stops at
its `ScopeBoundary` marker, and the frame's exit protocol settles the children and completes,
replaces or delivers the transfer by §10.8 (`mt_interp::structured`). A process that ends in
`Step::Error` while it owns structured operations parks its settlement until their members have
settled (D.6).
A parallel collection is one scope record admitted at once (Companion §4.4): a runtime-protected
input snapshot, a result Array, a pid block and per position a state byte and the operands its
invocation takes (`mt_ledger::Topology`). An invocation has no child record: its process is
materialised when its position is claimed (`Ledger::claim_positions`,
`Interpreter::materialise_invocation`, by the operation's drivers), carries
`Process.invocation`, enters at `SafeCallable >> privateCallback:` and settles into its position:
its result judged for the invoker and written into the result Array, its failure into the
aggregate. The invoker joins in the same `StructuredJoin` frame as a task scope's owner.
A reduction is the same operation with readiness: a fixed tree's node takes its two operands'
results (leaves from the input snapshot, `initial` first), and the settlement that brings a node its last operand pushes it onto the record's ready stack
and requests a driver when none is live.
A transfer collection gives each position a private endpoint received by the invoking domain;
its callbacks publish into escrow at their settlement, and the join hands every unit to the
invoker in one world stop, all or none, or discards every escrowed unit before it delivers a
failure or a cancellation (§11.9).
**Plans (WS-F3.6, round 2).** An operation's `under:` argument is resolved before any effect
(`mt_interp::plans`): its borrows by WS-A6's resolver with the operation's assignment, its
allocation requests one lease per child or position by WS-A8's; captures and inputs are judged with
the footprints the plan grants. The children's or positions' leases are reserved with the
operation and installed with it under one write lock (`install_plan`; inside a world stop when a
grant covers shared storage, whose marks it sets), and the ledger records name the children
(`Holder::Child`) or positions (`Holder::Invocation`). A read-only footprint lent to a whole
collection is one grant held by the operation's pid block (`Grant::span`), returned when the
operation ends; a sequential lending reuses one record, granted to each invocation as it starts
(the record's `Topology` is chained). A child's `ChildAuthority` holds its `BorrowLease` and named
`AllocationLease` handles. The mandatory return passes `#leaseReturned` (`Scheduler::pass`, which
never holds) before the holder's outcome is visible.

**The corpus side (WS-C5, round 2).** A plan is runtime input, never data of a lease's
destination: the kernel makes every `CapturePlan` — its constructors, `,`, `build:`, a request's
`asCapturePlan` — in the creating process's own region whatever allocation domain is selected, as
the requests are, with read-only facets (`Array >> asReadOnlyCopy`, a tag-1 copy that crosses
boundaries with its elements validated), so a builder composes its descendants' plans while it
allocates under its lease. A container the program allocates under the lease is fresh storage, and
a request stored into it is refused by the store validation of ADR-018 B.4 step 5 with
`Violation::PlanUnderLease`, whose text says to assemble the plan outside the lease selection. The
kernel uses the structured facilities itself: `parallelSort:` sorts read-only slices in
`parallelCollect:` callbacks under the sort block as a safe callable and merges them in the
invoker, and `TestRunner isolated` runs each test as the single fork of a `TaskScope` that a `Task`
owns, so a test's cancellation reaches the runner as data. The §33.6 examples of stage 4 and the
patterns of §4.22.11 (`TreeBuilder`) and §4.23.9 live in `Examples-ProgrammingModel`, and since
WS-C7.1 and WS-C7.2 the stage-6 examples 4, 15, 24, 25 and 26 that run them inside transactions.

**The region and lease inspector (WS-E5; ADR-018 K, ADR-008).** The web tools' Regions view
(`<mt-regions>`) has a logical part and a diagnostic one, as the namespaces of ADR-008 separate
them. `lifecycle.regions` is ordinary authority state: the connection's `ToolSession` keeps the
`OwnedRegion`s its evaluations answered — its task created them and owns them — and describes
them through the owner-only protocol (`registeredFootprints`, `OwnedRegion >> grants`, §4.16.7's
second treatment). `diag.grants` reads `RuntimeDiagnostics leases`, `scopes` and `ledgerCounts`
across the image: counts, kinds, states and pids, with the holders' and owners' process names,
bounded like `diag.actors`. Both read the runtime's records by position and pass any element
they do not know on generically (`field<n>`, a value shown by its class name only), and the page
renders unknown fields as columns, so a record the runtime extends — WS-A8's allocation leases —
needs no change of the tools.
Since M5 (WS-E6.2, ADR-019 J.9) the session keeps the `SharedRegion`s its evaluations answer in the
same bound and describes each with its kind, as its manager through the management capability
(`control`, `SharedRegion >> grants`) or, for one another process created, as any holder may know
it; a lease over a shared region is one more lease record in `diag.grants`.

**Default allocation leases, slice A9 (ADR-018 amendment A9 after the Foundation revision of
2026-10-19; built 2026-10-19).** A structured child allocates, without a plan element, as fresh
storage of the allocation domain its invoker had selected when the operation was accepted: the
innermost explicit selection, the invoker's own default lease, or its home region (§4.3). Beneath a
delegable explicit lease the child's default lease is a descendant, charged to its quota; a
nondelegable lease, and a plan's `AllocationRequest private`, give the children private
allocation, a lazy home region as before. A default lease has neither a ledger record nor a grant:
the destination is recorded with the child (`AuthorityContext.default`; once per operation for a
collection's positions), its storage is a `Default(pid)` subdivision created at the child's first
allocation from the tag credit its admission secured — since slice WS-A11.5 its record taken from
the worker's batch of reserved subdivision records, without the tables' write lock (ADR-021 E.4 f)
—, and the destination region — and an explicit parent lease, whose return waits for them — counts
the live ones. The barrier's fresh arm admits the
holder alone, as an owner (cached; its stores are not validated, since a child keeps its handles,
blocks and exceptions there), and refuses everyone else; settlement ends the lease allocation-free,
and its storage then answers as its parent does, so the invoker reads what the child installed or
answered without a transfer or a copy. The runtime's objects for the child (closures, exceptions,
messages, descriptors) are default storage too; a closure that another process evaluates signals
`OwnershipError` before its body when its environment names a mutable cell, and so do `tempAt:` and
`tempAt:put:` on another process's context. The boundary engine marks a default subdivision escaped
when it admits an object of it for a target outside it, and the retirement batch retires the default
subdivisions that never escaped, so a long-lived destination keeps only the storage that joined its
graph. Redelegation has no depth: an owner restricts a lease with `AllocationRequest >>
nondelegable`, through which a descendant request is `OwnershipError`.

**Scoped results observed per fork, slice A10 (ADR-018 E.7 as amended; Foundation §10.3 as
revised on 2026-10-19).** A fork's `ScopedResult` answers once that fork has settled, before or
after its scope settles: before, `value` and `outcome` park the owner on the fork's record as a
future's observer parks (the handle's first four slots are a future's), and the fork's
settlement — authority returned first — wakes it. The scope stays open meanwhile, its
arbitration unchanged, so an owner consumes results while siblings run and forks more children
with them; `state` and `isSettled` answer without waiting.

**Observing a cancelled producer, slice A11 (ADR-011 amendment; Foundation §8.8, §9.3 as
revised on 2026-10-19).** A process's own cancellation — a request against it, or its enclosing
structure's propagation — is a non-resumable control transfer; observing that some other,
independent activity was cancelled is not. `value`, `join` and `claim` on a cancelled producer
signal `ProducerCancelled`, an ordinary failure carrying the producer's cancellation description,
unless the observer's own cancellation is pending, which wins. Structured joins and
cancellation-only settlement keep delivering cancellation as control: a structured child is
cancelled only through its operation's propagation, so that cancellation is the invoker's own.

**Boundary-capture warnings, slice A13 (ADR-013 amendment).** Admissibility of a capture is
decided at boundary setup (§6.8.5, §6.8.7), but the compiler already holds the capture manifest
the runtime will resolve. The corpus declares its boundary operations with
`<boundaryBlock: position kind: #independent | #structured>`; `mt_compiler::boundaries` checks
every block literal sent to one of them and warns — never rejects, since whether `self` crosses
depends on the receiver — about a `var` cell no literal plan snapshots and about `self` of an
identity class (independent operations always, structured ones without an `under:` plan). The boot
planner records the warnings in `BootPlan::warnings` (`manytalk build` prints them, `manytalk lint`
reports them as `boundary-capture`, a gate of `scripts/check.sh`); live doits take the table from
the image's method pragmas (`mt_boot::doit_warnings_in_image`, `Compiler warningsFor:`, the
workspace). The capture engine's refusals carry the refused capture
(`capture::TemplateError::Boundary(violation, captured)`), so the run-time `BoundaryViolation` and
`InvalidCapture` name the binding or `self`, its class and the fix.

**No parallel sequential fold, slice A12 (ADR-018 amendment; Foundation §12.2 as revised on
2026-10-19).** A fold whose every step depends on its predecessor's result has no parallelism:
run as a reduction, it made one logical process per element and ran them one at a time. The
baseline's reductions are the fixed tree and the associative contract, whose nodes combine
independent operands; a sequential fold is `inject:into:` in the invoking process, a shape Level 0
may speculate on (Part VI) — not restricted Level 0, whose deferred references never leave the
frame that issued them, so a fold's block gains nothing in M8 (ADR-022 D.5; section 7).

**Inside a transaction: families of closed children, slice WS-F4.1 (ADR-020 B.3–B.5, C.6, D, E,
F.1, F.3, H, K.3–K.5; M6a, built 2026-10-22).** `parallelCollect:`, `parallelDo:` and the two
reductions are transaction-compatible: inside an attempt `collectionRun`'s and `reductionRun`'s
second functions admit the operation as a **family** (`mt_interp::families`). The admission is the
same compound acceptance, but the owner also allocates one `Process` object per position, in its
attempt's chunks beside the input snapshot, the result Array and the minimal failure. It freezes its
redo buffer and read set into the family (P, R_P) and starts the family's read version at its own. The
transaction's `TxRoot` is created at its first family. The scope record becomes transactional with
**serial readiness**: position *i* is ready once *i* − 1 is established (window 0, J.1) — since
WS-F4.2 the window's, below.

A driver materialises a ready position with its preallocated `Process`, under a `ChildBoundary`
frame below `SafeCallable >> privateCallback:`, and begins the member's own attempt record: a
fresh label, the transaction's age, the family's read version and its own entry checkpoint. The
member reads through the family's view and completes: its value validated for its recipient, an
escaping exception exported in its view, or a cancellation. It then arrives at `#childCompleted`,
hands its record in and waits on `#turn`.

The owner's `StructuredJoin` step is the **acceptor**, in logical order. It extends and validates
the frontier's contribution: base reads current, verdicts holding, code epoch unchanged. A valid
success merges into the family's delta and the parent's logs, its chunks relabelled into the
parent's label and its result stored in the result Array. A failure or a cancellation is
discarded, its reads kept as its witness, and derives the operation's cancellation (E.4). Either
way the owner arrives at `#childEstablished`. An invalid member re-executes with the same
`Process` (`#childInvalidated`). At the end the family folds into the parent's record and the
outcome is delivered as M4 delivers it.

A doom (`#familyDoomed`, first writer wins) stops every member: in M6a the member that runs
detects it itself, and the others meet it when they hand in, wake or re-execute. The owner then
abandons the operation, discarding the contributions allocation-free, and retries the whole outer
attempt. A member that admits an operation is the parent of a nested family.

**Ahead of their turn: candidates, slice WS-F4.2 (ADR-020 J.2–J.5, C.3, D.2, E.3, H.6, K; M6b,
built 2026-10-22).** The ledger's readiness is the **window's**: position *q* is ready once *q* ≤
frontier + W and its operands are established results (a reduction keeps its readiness by
operands), W the session's `--speculation-window` (`World::speculation_window`, default 16, the
drivers' claim chunk; 0 is M6a's serial readiness, and an operation a sequential lending chains
keeps it, its members always heads). The ready positions are claimed lowest first, and an
establishment that brings positions into the window requests drivers for them. A member started
while a predecessor is unestablished runs as a **candidate**: its mode is decided and published
in its slot under the slot lock; its reads skip the delta and record their datums (WS-T4.2's view);
its contribution is validated with D.2's item 2 beside the others at its establishment, a
contradicted one discarded and re-executed as the head. After each establishment the owner sets
the turn flag of the frontier's running candidate and wakes it; the candidate validates at its
next quantum's poll — `tm::validate_promotion` — and continues as the head (`#childPromoted`),
re-executes as the head, or dooms the transaction, so a candidate spinning on its predecessor's
write is restarted at its turn; one whose witness log passes its bound (F.6) is discarded at once
and waits for its turn to re-execute as the head (`ChildPhase::Restart`), which records no datum.
A candidate's nested admission parks on `#turn`, and so does an
access whose verdict a preceding position's grant decides: the access mode's `awaits_turn` turns
that verdict into `AccessFault::Turn` before it reaches the evaluation or the witness, a bytecode
parks under a `ReExecute { Turn }` frame and a primitive under its `Resend` frame, and the access
runs again after the promotion under the authority then applicable (J.3). The same quantum poll is
every member's **doom poll** (E.3's note): a member checks its transaction's doom once per
quantum, at the start of `Interpreter::run_for`, so the sends and backward jumps of every loop pay
nothing for it; a doomed member that accepts a cancellation — the owner's abandonment sets the
operation's word — abandons at that cancellation point instead of unwinding, so none of its cleanups
runs (`Interpreter::unwind`). A frontier position the derived decision settled before it was claimed
is passed, so that a later candidate's contribution never waits behind it.
`parallelCollectTransfer:` and the task scopes stay refused, naming §11.9.6 and §10.6. A plan's
borrows and allocation leases are transaction-local grants of the transaction, held by the
invocations and returned by the owner at each member's establishment (WS-A10.2; section 3 and
section 5).

**What a family costs, slice WS-F4.3 (ADR-020 Q, A.5; 2026-10-22).** An establishment relabels the
member's chunks into the parent's label by merging the member's sorted chunk list into the
parent's (`space::merge_sorted_run`), at a cost of the member's chunks and the predecessors' chunks
opened beside it, never the parent's whole list, which grows with every establishment until a
collection. A family is bounded by its owner, one process establishing in order: the
establishment's own TM work is tens to hundreds of nanoseconds (`tm::validate_contribution`,
`Delta::establish`), the owner's time per member 1.5 µs on 4 workers and 4 µs on 15 (1 µs bodies),
where its
locks — the chunk table's, the ledger's, the family's slots, the scheduler's — are the members'
too. `mt-conformance/benches/family_costs.rs` measures it, its numbers in ADR-020's Evidence and
`benches/RESULTS.md`.

**A family's establishment, slice WS-A11.2 (ADR-020 D.1, C.2, J.3, K.4 as amended by ADR-021;
2026-10-27).** Under the parallel executor with no script installed the establishments are no longer
the owner's alone: the family's **acceptor's role** (`TxFamily::acceptor`, one atomic flag) is taken
by a compare-and-swap, by the owner for its join step or by a member for its hand-in, so
establishments stay one at a time and in logical order. A member that hands in marks its position
complete in the operation's shared states (no ledger lock), takes the role when it is free and
establishes its own contribution at the frontier and the complete successes after it
(`accept_as_member`); a success that would touch the parent's record or a grant (undo entries,
`afterCommit:` blocks, quota charges, deferred returns, temporaries, local grants, layers, a report
label, a lease its member holds), an invalid contribution, a failure, a cancellation, an exhaustion
and a doom stay the owner's, which the member wakes; when the frontier's member has not completed
the holder leaves the role and looks at the frontier once more, so a hand-in that found the role
taken is never left waiting. The owner, woken only for what is its own, the last settlement or a
frontier to pass, sleeps in its join otherwise; under the reference executor and under a script it
establishes everything, as M6 built it, so schedules and traces are unchanged. A member whose
hand-in found the role taken — its contribution one a member may establish, its pool at least half
the window's size, its body short — waits up to 30 µs for its establishment while it is at most 8
establishments away (`await_establishment`) and then settles unwoken; one that parks marks its slot
parked under the slot's lock, and an establishment wakes only a parked member. The slots are striped
over up to 32 cache-line-padded leaf locks (`mt_process::family::Slots`), a member's mode is decided
from the frontier under its own slot's lock — under a window of 0 it is always the head, since a
position is ready there only once its predecessor's success is established (slice WS-K23) —, and
the hot shared locks — the scope slab's, the chunk table's, the open labels' and the slots' — try a
few times before they block
(`mt_core::sync::lock`): macOS's mutex otherwise convoys under fifteen workers. `family_model.rs`
checks the role, the owner's sleep and its wakes at full bound. G.5's 10 µs bodies inside one
transaction reach 6.02× the inline loop on 15 workers (1.90× before); the bound left is the role's
holder, one member establishing at about 1.5 µs per position, and the members' own path through the
scheduler and the heap (ADR-021's notes of slice A11.2).

**The role holder's runs, slice WS-A11.4 (D38; ADR-020's amendment, "As built by slice A11.4";
2026-10-27).** The one more lever the administrator allowed — the role's holder taking each shared
lock once per run of establishments instead of once per position — was built in two forms and kept
in neither: the runs measured 1.7 to 2.7 positions on average, since the holder catches up with the
frontier's member, still running, at the end of nearly every tenure, and G.5's 10 µs bodies inside
one transaction stay at 6.04× the inline loop on 15 workers, below the administrator's 8×. The bound
is no longer the holder but the operation's supply of drivers and the cost of members waiting for
their turn: about 11 live drivers for 15 workers while about 8 ready positions wait some 15 µs for
one, the row flat from 11 to 15 workers; more drivers or a wider window add members that finish
early only to spin or park. Those levers are M8's (ADR-021's notes of slice A11.4).

## 5. Transactions

*Governing ADRs: ADR-006.* (This part awaits its restructuring.)

*M5's design round (2026-10-20):* ADR-019 (Proposed, revised after an independent review; the
administrator decided all nine of its questions the same day, decisions D32 and D33) proposes how to
complete this design and M5's runtime interfaces — `Transaction atomic:`, the attempt record and its
abort boundary, mode-specialised dispatch (`Plain` and `InAttempt`) instead of the `TxPolicy` trait
named in §1, which was never built, an undo log for owner-only storage and TL2 for shared storage,
the effect gate, failure export with `TransactionFailure`, `AccessSuspended` and `awaitAt:`, shared
regions of ordinary objects, and the stage-5 gate. Decided: one TM in both executors; an inline orec
in `var` bindings and a striped orec table for every other shared location but `SharedStorage`
cells, as the stripe measurement before the first slice decided; and, through a revision of the
Foundation's §18.1 (D33), which exceptions cross the abort boundary: every exception that no handler
inside accepts but a `Warning` or `Notification`, which stays inside unless a handler there forwards
it. Where the paragraphs below differ from it, ADR-019 is the newer proposal. M5's streams built it,
and M5 closed on 2026-10-21 with every stage-5 row passing under both executors (ADR-019
"Verification at M5's close"), and ADR-019 was accepted as built the same day (decision D34).

**Slice M5.0 (ADR-019 A, built 2026-10-20; "Implementation notes (M5.0)").** The vocabulary every
M5 stream compiles against, behaviour unchanged: the attempt ids, runtime layout version 7 with
the inline `OREC` of every global binding (`Unlocked(0)`), the `transaction_failure` and
`shared_region` layouts, the well-known classes 73–75 and three fault operations (`mt-core`);
`AllocRequest::outside_attempt`, built (`mt-heap`); the access modes — `mt_authority::mode`'s
`AccessMode` with `Plain`, the barrier's slot, byte and word functions generic over it —, the
`tm` types (`Location`, `ReadSet`, `RedoBuffer`, `Conflict`), the session's striped orec table
(`orecs::StripeTable` in `SharedTables`, sized by `--orec-stripes`), `AccessFault::Suspended`,
`Resolution::Shared`, the third cache set `cache_sh` and `Recipient::AbortBoundary`
(`mt-authority`); the attempt record (`mt_process::attempt`), `Process.attempt` and
`reserved_failure`, the `AtomicBoundary` and `AccessWait` frames and `WaitReason::Access`
(`mt-process`); `Step::ModeSwitch`, which `run_for` absorbs by re-dispatching on the mode,
`PrimitiveEntry.tx` with ADR-019 H.2's classification and the empty `fun_in_attempt` slot,
`TxHooks`, the `transactions` stubs and `retry_attempt`'s signature, `sharedAt` and `sharedAtPut`
through the mode (`mt-interp`, `mt-facilities`); `mt_tx::PRIMITIVES` and `mt_tx::install`; the
`Kernel-Transactions` package, `AccessSuspended`, `SharedRegion` and `awaitAt:` as skeletons whose
primitives fail into their bodies. No attempt exists before WS-T1.1. The stage-5 rows are planned
in `conformance/stage5-plan.toml`, and the conformance packages `Conformance-Transactions` and
`Conformance-SharedAccess`, additions to five earlier ones and the Rust row
`mt-conformance/tests/tx_rows.rs` hold their tests, which skipped until the slices of ADR-019 R
landed — every one runs since WS-A9.4 — (docs/conformance.md "Stage 5 plan"); the stage-5 gate is
one command, `scripts/stage5-gate.sh` (WS-D5's round 2).

**Slice WS-T2.1 (ADR-019 D.2–D.6, B.9; built 2026-10-20).** TL2 over `SharedStorage` cells in
`mt_authority::tm`: a `Tx` borrows an attempt record's age, read version, read set and redo buffer
for one access or one commit. A read answers the attempt's own write first, records a version
within the read version, and extends past it in D.3's order — sample the clock with
`fetch_max`, revalidate, recheck, only then raise the read version —; a write is buffered, keyed by
identity hash and unit; a commit locks with the transaction's age (older wins), ticks the clock,
validates, writes back and releases at `max(wv, v + 1)`, and a read-only one takes no lock and no
tick. Readers and writers wait for a commit's hold as for an ordinary writer's, which the reference
executor's single worker never meets, and an exclusive grant returns its cells above the clock.
Region 0 and `var` bindings followed with WS-T2.2 (below).

**WS-A9.1 (ADR-019 I.1, built 2026-10-20).** The authority tables tell suspended authority from
missing authority: the slow path decides as before and classifies a refusal of the grant table
— `AccessFault::Suspended`, signalled as `AccessSuspended`, when the context's authority (its
ownership, a lease of its context, a fresh-storage lease it holds) is present and only the live
grants that exclude it refuse the access; `AccessFault::Ownership` otherwise —, and every refusal
of a `SharedStorage`'s grants is a suspension, the reference being the authority.

**WS-A9.2 (ADR-019 I.2, I.4, built 2026-10-20).** The waiting forms queue where the grants live:
`mt_authority::AccessQueues`, a generation-checked slot table of FIFO queues keyed by the
storage, sits behind the authority tables' lock, so the decision to wait (under the write lock,
with the grant check) and a return's wake (`Interpreter::return_lease` reads the head under the
same lock, wakes it after the marks are restored) cannot interleave into a lost wake. The at-once
rule compares the suspending grants with the waiter's structured ancestry
(`Ledger::structured_ancestry`: scope memberships climbed to their owners), asked before the
tables' lock is taken. A queued access is a `NativeKind::AccessWait` frame beneath the `Resend`
frame of its park; whatever ends the access pops it — the access performed, a failed
revalidation, a cancellation's unwind, the fatal end (`Process::leave_access_waits` in
`Executor::settle`) — and its `RuntimeCleanup` hook (`mt_process::AccessExit`, installed by the
primitive, allocation-free) removes the ticket and wakes the next head. `mt-process` knows neither
the tables nor the scheduler; the hook object does. The diagnostics follow an `#access` edge to
the grants' holders (`AuthorityTables::access_dependency`).

**WS-T1.2 (ADR-019 B.6, B.9, D.3–D.5, built 2026-10-20).** The attempt's mode drives WS-T2.1's TL2:
`AttemptAccess` reads and writes `SharedStorage` cells through a `tm::Tx` over the record's age,
read version, read set and redo buffer, and the boundary commits through `Tx::commit` in its own
step. The shared primitives are generic over the interpreter's `Mode`, so that the mode's access
over `Process.attempt` is built at the access while the rest of the primitive keeps the record in
place. A conflict never re-executes an access: the shared primitives and `raise_fault` (for the
barrier's `AccessFault::Conflict`) call `Interpreter::retry_attempt`, which drops the frames above
the boundary without their cleanups, rolls back and leaves the boundary frame in its `Retry` phase
outside any attempt — the phase carries the transaction's age and retry count, the record being
gone —; the frame's later steps arrive at `#atomicRetrying`, deliver a pending cancellation, back
off with yields and begin the next attempt. A conflict met while a delivered cancellation unwinds
the attempt's cleanups ends the attempt as a cancellation instead, which a retry would erase.
`RetryWait::Grants`'s wait is a hook the in-attempt waiting forms install (`RetryWaitHook`).

**WS-A9.2b (ADR-019 I.3, built 2026-10-20).** Inside an attempt the waiting forms never queue: a
suspended access retries the attempt with `RetryWait::Grants { storage, op }`, and the boundary
frame's retry point calls `mt_facilities::shared::retry_wait`, which checks the grants and
registers the process among the storage's retry waiters (`mt_authority::RetryWaiters`, beside the
FIFO in the same `AccessQueues` entry, no ticket) under the tables' write lock; the return takes
them whole under the lock that removes the grant and reads the FIFO's head, and wakes them after
the marks are restored, so the decision and the wake cannot interleave into a lost wake and the
return allocates nothing. The registration lives in the tables rather than on the leases'
`waiters`, which a return wakes later under the ledger's lock — the two locks never nest. The
boundary frame's drop hook (`AccessExit::leave_retry`) removes a registration on every other exit.
The return restores the storage's marks (`return_exclusive`, `return_read_only`) in the same
step, under the tables' lock, that removes the grant: every access is admitted under that lock,
so none sees the grant gone while the marks still record it — which would send its write down the
holder's in-place path, without the orec's version.

**WS-X1.1 (ADR-019 L.3–L.7, built 2026-10-20).** The abort boundary's export is three pieces. The
boundary engine's `Recipient::AbortBoundary` arm (`mt_authority::boundary`) first asks the chunk
table (`Heap::attempt_of`): an identity object of the aborted attempt fails whatever its class
(`Violation::DiscardedAllocation`), a completed value of it is descended into; outside the chunks
the receiving domain's own storage passes as `Recipient::Owner`'s does, without marking an escape.
The trusted encoder (`mt_facilities::failure`) runs unchanged otherwise, with a `Placement` —
outside the attempt's chunks with the runtime tag, never charged to a lease — and copies out every
value of the attempt it would hold (`Encoder::out`: the value's class, slots copied recursively,
completed again; bounded by the payload budget and `MAX_DEPTH`); an exception living in region 0
is read through the attempt's mode, so TL2 reaches the export when it reaches such locations.
`mt_tx::export` holds the hooks: the entry's reservation, reused per receiving domain; the export,
which first arms the reservation with the tag and the origin — so that a delivery under
exhaustion only adds the reason and the packed record, inside a `NoAllocZone`, whatever phase
failed —; the reconstruction, typed through `failure::reconstruct_in` or a fresh
`TransactionFailure`. The non-resumable record keeps two weak tables, one per `NonResumable` kind;
a typed reconstruction at a boundary takes an entry of the boundary kind, while a
`TransactionFailure` is of that kind by its class, so the reservations take none and the
delivery under exhaustion allocates nothing. `exceptionResume` dispatches on the kind
(`TransactionBoundaryError` or `ProtectedSemanticsError`) and, by arity, serves
`Exception >> resume:`'s check before `isResumable`.

**WS-T1.3 (ADR-019 H, L.1, B.10, N, built 2026-10-20).** Everything an attempt may not do is
decided at its send, which is the attempt's mode's own instantiation, so ordinary execution pays
nothing: `send_in::<InAttempt>` compares the attempt's code epoch before the lookup and refuses a
`Forbidden` or `Staged` primitive (`PrimitiveEntry::tx`) before its function runs; the rows whose
answer depends on the receiver (another process's name, priority, termination; `outer` of an
exception handled below the boundary) refuse in their `fun_in_attempt`. The code epoch is also
compared where code metadata is read without a send — `InAttempt`'s backward jump, its reads of
sealed bindings and class-side slots —, at the commit and at the export, each a retry. The handler
search decides at the boundary marker by class tests and the handler bookkeeping alone: a
`Warning` or `Notification` with no handler activation above the boundary stays inside; anything
else crosses through `#atomicAbortIntercepted`. `afterCommit:` registrations live in the record and
move, at the commit, onto the boundary frame's operand stack, where the frame's `Committed` phase
runs them one at a time as ordinary code after the commit point — no native frame waits across
them —, and the `Transcript` defers through it. The diagnostics read the records and retry points
of the processes in their scheduler slots.

**The provisional-attempts view (WS-E6.1; ADR-019 N, ADR-008).** The web tools show a
transaction in progress only as diagnostics (§4.16.7): `diag.attempts` reads one snapshot of
`RuntimeDiagnostics attempts` and answers its records generically, through the readers of
`diag.grants`, so the fields M6 appends need no change of the tools; the Processes view lists
them under *Provisional attempts*, marks the processes of `diag.processes` that run one, and
words a waiting shared-storage access in the wait chains with the processes' names, highlighting
a cycle through it. No `lifecycle.*` operation shows an attempt.

**Families in the provisional-attempts view (WS-E7.1; ADR-020 N, ADR-008).** `RuntimeDiagnostics
attempts` lists the members of a closed-child family beside the transactions: a member that runs,
one whose candidate outcome is handed in and waits on `#turn` (read from its family's slot), and
one that re-executes or abandons. A member names its parent's pid, its position, mode, state,
candidate outcome and re-executions. The record of a family's parent carries the family's entry,
counted under the family's slot lock and from its atomics; `TxFamily` keeps the invalidations and
each position's re-executions for it, off every hot path. Every record also counts its process's
transaction-local grants, by holder, from the ledger's live leases, and its open layers.
`diag.attempts` answers the records as a tree, which the Processes view draws, a candidate
outcome marked provisional until established (§20.12.1). Both selectors answer a process's
`String` name as a copy, so that no snapshot reaches into a discarded attempt's chunks.

**WS-C6.1 (ADR-019 H.3, Q.1, built 2026-10-21).** The corpus adopts transactions where a kernel
structure updates several cells, with no runtime change. `SharedDictionary` runs each update — the
bucket's new chain and the count — as one `Transaction atomic:`, and takes its enumerations from
one read-only attempt that copies the bucket chains (immutable values) into an Array, whose commit
takes no lock (D.5), before it runs any callback outside. `SharedQueue` keeps its one-producer,
one-consumer protocol byte for byte and gains `AtomicSharedQueue`, a facade that runs the
operations of a side of many inside `Transaction atomic:`; the mode is a Symbol in a cell after the
two counters, which `on:` reads once, so every process builds the matching facade. A many-consumer
`next` on an empty queue polls inside its attempt: the read set records the write counter once
(the dedup filter), and the producer's write makes the next re-read's extension fail (D.3), which
retries the attempt (B.6). The examples 16–19 run the failure export of WS-X1.1 on domain classes.

**WS-T1.4 (ADR-019 C.11, built 2026-10-21).** The runtime's trusted accessors bypass the mode as
well as the authority, so they follow one rule: inside an attempt a trusted store writes only an
object the attempt allocated, or runtime bookkeeping that §16.7.2 keeps out of snapshot data, which
says so with `rt_set_bookkeeping_slot` (`mt_authority::write_bookkeeping_slot_trusted`) and its
reason — the symbol table, an older frame's `Context` and the export's allocations outside the
chunks (C.6), the process's own name and a live context's sender link. A store the runtime makes
on the program's behalf into storage the program could write itself goes through the mode
(`rt_set_owned_slot`, `rt_set_owned_byte`: `write_owned` first): `StoreOuterTemporary`,
`contextTempAt:put:`, an exception's `signalContext` — so an abort restores it (§17.4) — and the
string builder's in-place appends. A read of a shared location goes through the mode in every mode
(`rt_shared_slot`, `mt_authority::read_shared_slot_trusted`, for a binding's `VALUE`
`rt_binding_value` and `read_binding_trusted` since WS-T2.2, and the class-side path of `exec`):
`Smalltalk at:` of a `var` binding, the encoder's region-0 fields, reflective reads (`instVarAt:`,
`basicAt:`, now mode-instantiated) and the argument Arrays a primitive spreads; outside an attempt
that is `Plain`'s ordinary protocol, inside one the attempt's view, its own redo first. In round 1
the mode read region 0 with one sequentially consistent load, which the attempt's census counted
as untracked; WS-T2.2 brought it under its orecs in the mode's bodies (below). Debug builds panic
on a trusted store, inside an attempt attached to the worker, into an object outside its chunks
(`Heap::current_attempt`, `Heap::attempt_of`); both suites, the fault-injection build's and the
Rust tests run with it silent. Completing construction storage older than the attempt — a header rewrite no undo entry
restores — is refused inside an attempt. The bulk reads behind `resolve_object` (`shallowCopy`,
the builder, `arrayAsReadOnlyCopy`, the encoder's projections) stayed plain loads, owner-only
storage's read, until WS-A9.4's audit (J.3, below); the projections in the attempt's view are
WS-X1.2's.

**WS-T2.2 (ADR-019 D.1, D.2, D.7, built 2026-10-21).** Region 0 is under its orecs, for ordinary and
transactional accesses alike, so globals and class-side state are fully transactional (§3.4.1,
§4.9.1). Every shared location runs one protocol over its orec — read: the orec, a wait while it is
held, the value, the orec again; write: CAS `Unlocked(v)` to `TxLocked(0)`, store, release
`Unlocked(max(GVC, v) + 1)` without a tick — and `mt_authority::shared`'s `OrecAt` puts the orec
where D.1 does: a cell's inline, a `var` binding's `VALUE` under the binding's own `OREC` slot
(`tm::Location::Binding`), and every other region-0 location — a slot of a `#globals` instance or of
an object the boot process allocated, a class-side `var` slot of a class object, the 64-bit unit of
a byte or word object — under the session's stripe at `mix(identity hash, unit)`
(`orecs::StripeTable`, one per session in `SharedTables`); an access locates its object once
(`SharedHeap::pointer_body`) and loads the orec, the value and the orec again from its words. A
binding is an `Array` like other region-0 objects, so the callers that know they hold one name it:
`pushGlobal` and `storeGlobal` (`mt_authority::read_binding`, `write_binding`) and `Smalltalk at:`
with the runtime's reads of globals by name (`read_binding_trusted`); no other path reaches a
binding, so its `VALUE` has one orec. The barrier's byte and word accessors send a region-0 object's
units to the mode (`AccessMode::read_shared_unit`, `write_shared_unit`; `Heap::unit_seqcst`,
`update_unit_seqcst`). Inside an attempt `tm::Tx` reads these locations in the attempt's view — its
own redo first, a read-set entry of the binding or of the stripe's index (no oop, so the collector
traces nothing of it), the extension —, buffers their writes (a unit read first, then buffered
whole) and commits them under their orecs with the cells: each distinct orec locked once — two
locations of one stripe are one lock, the commit's sorted scratch of held stripes answering a
read-set entry's validation —, the clock ticked, the read set validated, the values and units
written back, every orec released at `max(wv, v + 1)`. The scratch and the table are reached before
the commit's allocation-free step (`Tx::prepare_commit`). The attempt's own allocations stay
owner-only wherever they live (J.7), and a region-0 exception's `signalContext` is written through
the shared write. Round 1's refusal of region-0 writes inside an attempt is gone, and with it the
census's count of untracked reads; sealed bindings stay plain loads, while a sealed class-side slot
read inside an attempt takes a stripe's entry like a `var` one, since telling them apart costs a
metaclass walk. The bulk byte reads of a region-0 object stayed plain loads until WS-A9.4's audit
(below); the kernel image keeps no region-0 byte object after the boot phase.

**WS-A9.3 (ADR-019 F.3, A.5, built 2026-10-21).** What an execution does when it meets another
attempt's transaction-local grant (§4.16.6). Such a grant — class `TransactionLocal(attempt)`, held
by the attempt (`mt_ledger::Holder::Attempt`), listed in `Attempt::local_grants` — is given through
the grant API (`Interpreter::establish_local_grant`: B.3 for one request, accepted inside a world
stop that flushes every cache in the same round), for M5's Rust harness, until M6's closed children
establish them; their rows are stage 6. The authority tables classify before they refuse: an access
that only the transaction-local grants of other attempts refuse is *otherwise authorized* and
answers `AccessFault::Coordinate(lease)` (`verdict_at`, `shared_verdict`, `GrantRefusal::local`,
`Lent::Local`), an independent reason — missing authority, an ordinary grant — refusing first.
Nothing coordinating is ever signalled: a bytecode gets `Denied::Wait(lease)`, its `pc` left at the
instruction, and parks under a `NativeKind::ReExecute` frame in the grant's lease queue
(`WaitReason::Access`), whose step runs the safepoint and lets the instruction execute again; a
primitive (through `primitives::fault`), a borrow establishment (`plans::signal_refusal`) and a
structural operation (`lent_storage_conflict`, `unregister:`) park through their `Resend` frame,
before any effect; a `SharedStorage` access — `at:` and `at:put:` too — queues in the storage's FIFO
as a local ticket, with the waiting forms' frame and baton rule. Another attempt that meets such a
grant retries and waits at its retry point (`RetryWait::Lease`). Every wait registers under the
tables' write lock only while the grant lives, and the return takes the registrations under the
lock that removes it (`take_local_waiters`), so no wake is lost; the commit returns an attempt's
grants before it locks anything and every rollback returns them (`return_local_grants`). Fairness:
an external waiter flagged the grant's entry and a storage's local tickets made it pending external
(`PENDING_EXTERNAL` in `STATE`, kept until the last had performed); either refused another
transaction-local grant over the footprint inside the establishing attempt, which retried and
waited until the flag cleared — since WS-A10.1 the pending counts of ADR-020 I.5 (below). The
diagnostics follow such a wait as an `#access` edge to the granting attempt's
process; the ordinary inspection omits the grants (§4.16.7). `mt-conformance/tests/tx_grants.rs`
and `mt-interp/tests/local_grants.rs` drive it.

**WS-A9.4 (ADR-019 J, built 2026-10-21).** Shared regions of ordinary objects (§4.5, §4.14.5).
`SharedRegion create` makes an empty region of `Domain::Shared` whose record names its manager —
the creating process, or the actor its turn runs for —, after the fault hook `(BeforeCompoundAcceptance,
Admission, SharedRegionCreate)` and outside any transaction; nobody owns its objects, and
`AuthorityTables::manages` stands for ownership wherever the owned region's control rows ask
(registrations, the whole-region footprint, grants and their inspection). Any holder allocates into
it through `allocateDuring:` (`AllocationDomain select:during:`): the selecting execution's
allocations take the region's tag from allocation on, while an exception, a value's construction
storage and a structured child's allocations stay in the process's own domain; existing objects are
never converted. Access: the grant table answers a shared region's tag `Verdict::Shared` — cached in
the third set `cache_sh` while no grant covers the region, decided per access and never cached
while one does —, the barrier's dispatch probes the third set on a miss (region 0 keeps its
constant-tag test first) and answers `Admit::Shared`, and the slot, byte and word accessors route
such an access to the mode's `read_shared`/`write_shared` (and the unit forms) as they route region
0's: `Plain`'s versioned protocol under the object's stripes, an attempt's TL2, every store validated
with `Recipient::Shared` before the slot changes (J.4). `resolve_object` answers
`Resolution::Shared`, and its callers outside the barrier — which tell a shared region's tag by a
lock-free filter of those tags, taking the tables' lock only for a tag the filter may hold — read
and write the region's objects as shared locations — `shallowCopy` slot by slot through the mode,
the string builder's slots and in-place appends, `arrayAsReadOnlyCopy`, a String argument's
bytes, the encoder's fields and projections — or refuse them: the host primitives' graph reads,
`basicResize:`, `transferUnitDefine`. Inside an attempt the region's allocations are tentative,
owner-only to the attempt until it commits, and a write to another of its objects goes through TL2
(J.7). Lending (J.6): a registration's retagging and every grant over a shared region —
`install_borrows`, a plan's `install_requests`, a sequential regrant — are installed inside one
world stop that flushes every parked process's caches and advances a shared epoch
(`Interpreter::install_in_round`), the caller flushing its own after it; a context empties
`cache_sh` when its epoch is older, which reaches a process whose worker parked through the round
inside an allocation's collection request and so flushed nothing. No execution keeps a cached
shared verdict across the install; a borrower's writes stay versioned, and a commit checks that
every shared-region location it writes is still open to it before it locks
(`shared_writes_admitted`). A save refuses while a shared region is live (J.8: an image keeps
region 0 as its only shared region). `SharedRegionTest`, the shared-region legs of the litmus tests
(`TransactionLitmusTest`, `SharedCellLitmusTest`, `shared_cells.rs`) and of `tx_stress.rs`, and the
rows F-34.3-224 to F-34.3-228 and R-3.4.1-01 exercise it.

**WS-X1.2 (ADR-019 L.3, built 2026-10-21).** The failure export reads what the execution that fails
sees (§19.2). `Encoder::field` and `Encoder::bytes_of` — through which the exception's fields, a
cause's and every slot, 64-bit unit and table entry a projection describes are read — ask
`mt_authority::shares` and read a shared location, region 0's or a shared region's, through the
process's mode built over `Process.attempt` (`rt_shared_slot`, `rt_shared_bytes`, which answer the
mode's refusal as the mode gave it), owner-only storage plainly. The abort boundary exports before
the rollback with the attempt's record in place, and a `FailureDescription of:` inside an attempt
runs in it, so both read in the attempt's view — its own redo first, every other read a read-set
entry, an extension past `rv` revalidating the rest —; a settlement exports after B.7 rolled the
attempt back and ordinary execution has no record, so both read `Plain`'s committed values. A read
that cannot be made consistent — a failed extension, or inside an attempt a hold that outlasted the
wait budget (D.6) — marks the export a retry (`failure::refused`): the encoder reads and builds
nothing more, `encode` answers `Encoded::Retry` and `mt_tx::export` `Export::Retry`, the boundary
retries the attempt through WS-T1.2's transition, and the next attempt's export delivers. A
reference read out of a shared location, possibly out of the redo buffer, meets the boundary
engine's verdicts like any other: one into the aborted attempt's chunks makes a `#survivingReference`
field a violation, so the delivery is descriptive, and is described by a projection; one from
before the attempt keeps its identity. `ExportProjectionTest`, `TransactionFailureTest`,
`abort_export.rs` (an attempt record installed by hand: read-set entries, redo first, extension,
retry, units) and `transaction_export.rs` (the retry under both executors and collector stress, an
exception object of a shared region) exercise it.

Instrumentation follows authority (Foundation §3.4.1 since the revision of 2026-10-19; decision
D29): only storage that two executions can hold authority over at
once — shared regions, `var` class variables, live-shared lexical cells — needs conflict
detection. Process-owned, actor-owned and borrowed storage is single-writer for an attempt, and
sealed class-side and global bindings (ADR-014) are immutable, so they need none.

Shared-domain locations are `VersionedCell { value, orec }` with `orec ∈ { Unlocked(v) |
TxLocked(attempt) | Granted(lease) }` and a global clock (TL2-hybrid): transactional reads
validate against the entry cut, writes go to a redo buffer keyed by identity hash, commit locks,
validates and writes back; ordinary shared accesses use the same orec, so partial publication is
never observed (§3.4) and every shared access is one linearizable event (§3.3). Ordinary writes
release with `Unlocked(max(GVC, old) + 1)` and do not advance the global clock — a per-write
clock tick serialises all shared writes machine-wide (ADR-006 Evidence) — so transactional reads
raise the clock lazily when they meet a newer version. Private writes
are in place with an eager undo log; frames and cells carry an attempt epoch, and a store into
anything older than the current attempt logs the old value (§17.2). Allocation uses per-attempt
chunks. An ordinary exclusive grant over shared storage sets `Granted(lease)`; a transaction-local
one leaves the orecs `Unlocked` and marks the storage exclusively lent (ADR-020 I.3, since
WS-A10.1), its holder's writes staying in the redo buffer; external conflicting access waits on
the lease's return (a cancellation point) and revalidates (§4.16.6).

*M6's design round (2026-10-21):* ADR-020 (Proposed; its questions decided by the administrator,
D35) proposes how to complete the closed-children paragraph below and M6's runtime interfaces:
`Transaction atomicNested:` as a layer of the invoking process's attempt record,
transaction-compatible collections and reductions whose invocations are members with records of
their own, a family view (the parent's frozen tentative state, the established members' delta, one
base view, an `rv` per member under an invariant the model check states — and, since slice
WS-T4.0, checks with the protocol's other properties in `mt-conformance/tests/family_model.rs`),
the acceptor in the owner's join, whole-outer-attempt retry for an established outcome that loses
its justification, transaction-local grants that know their family, and a witness that records each
authority verdict a child's evaluation depends on, validated against its actual entry state at its
establishment (D35) instead of the authority-plan epoch below. Where this section differs from it —
the closed-children paragraph below; the paragraph above's `Granted(lease)` for transaction-local
grants, which ADR-020 I.3 drops for shared storage, follows it since WS-A10.1 — ADR-020 is the
newer proposal. M6's streams built it, and M6 closed on 2026-10-23 with every stage-6 row passing
under both executors (ADR-020 "Verification at M6's close"); ADR-020 was accepted as built the same
day (decision D36).

*Slice M6.0 (2026-10-22)* put ADR-020 A's vocabulary in the tree, and nothing behaves differently:
the attempt record's layers, member link, operation, root and witness log (`mt_process::attempt`);
the family's types (`mt_process::family`: `TxFamily`, `TxRoot`, `FrozenView`, `Delta`, `Slot`,
`Contribution`); the layers' and members' boundary frames and the turn wait (`WaitReason::Turn`,
`#turn`); `tm`'s layered-redo and view signatures, `Conflict::Doomed`, and the verdicts' deciders
(`Decided`, `Decider`, `VerdictEntry`), computed and never consulted; `AuthorityContext.family`,
`None` everywhere; the scope record's transactional fields; `#nestedEntry`; the `families` stubs;
`--speculation-window`; and `Transaction atomicNested:`, which answers `atomic:` outside a
transaction and still fails inside one. `mt-heap`'s part (A.5) is built: a chunk list per label, so
a commit, a discard or a label's ranges walk the label's own chunks — since WS-F4.3 a relabel into a
parent label merges the child's sorted list into the parent's instead of sorting the parent's whole
list —; a relabel stamp; a 128-word first chunk for a nested label; and a debug assertion that a
label is open on one worker at a time.
Round 1 builds the rest (ADR-020 S).

*Slice WS-T4.1 (2026-10-22)* built the TM of closed children in `mt_authority::tm`: the layered
redo of an `atomicNested:` layer, whose writes shadow the enclosing layers' entries, whose discard
drops its entries and whose merge folds them into the enclosing layer (`fold_above` takes that
layer's mark beside its own); the parent's view frozen into its family with atomic oop words; a
member's reads through the family view — its own redo, the established members' delta for the
head, the parent's frozen redo, the parent's chain, the base at its own `rv` — with extensions that
revalidate the family's retained reads before its own (a stale retained read dooms the transaction)
and a head that raises the family's `rv`; the acceptor's family extension and validation; the
establishment into the delta and the retained reads, deduplicated and bounded (ADR-020 F.6); and the
fold, which writes the delta in place where the parent owns the object and into its innermost
layer elsewhere. `mt-conformance/tests/tx_families.rs` holds it to WS-T4.0's model on threads and
over seeded interleavings.

*Slice WS-A10.1 (2026-10-22)* makes transaction-local grants know their family (ADR-020 I.1, I.3,
I.5, I.7, D.3). A grant is of class `TransactionLocal(age)`, its transaction's; an attempt's start
puts its context in that family (`AuthorityContext::enter_transaction`), its commit and rollback
take it out. Every verdict path — the barrier's slow path, `shared_verdict`, a plan's validation,
a structural operation's `Lent` — tells the grant's locality for the executing context: the holder
and its delegates are admitted, another execution of the same transaction meets `OwnershipError`,
an external one coordinates and waits; and each answers its decider in D.3's order — an independent
reason, then external authority, then the family's own grants (the position the grant is held for,
or the parent). A closed child's record records every verdict its evaluation takes in its witness:
the barrier's slow path and a primitive's resolution through the attempt's mode
(`AccessMode::record_verdict`, which `Plain` inlines away, the cache-hit path untouched),
`SharedStorage` verdicts, the plan checks of an establishment, a store's boundary check under a
lease. A transaction-local exclusive grant over a storage takes the local form (`EXCLUSIVE_ACTIVE`,
orecs left `Unlocked`, returned without a version change), so its holder reads and writes through
TL2. Fairness is a pending count per footprint in the access queues (`QueueKey::Count(PendingKey)`):
an ordinary waiter's registration holds back every transaction-local establishment over the
footprint until its re-executed access has its verdict — the `ReExecute` step runs the instruction
itself, a re-issued `Resend` primitive releases it after —, a doomed transaction's, registered with
its age, every younger one's until the transaction ends, and an establishment held back retries
and waits for the count (`RetryWait::Pending`); `pending_regrant` is the sequential regrant rule
WS-F4.1 calls. Over a shared region's footprint `establish_local_grant` advances the shared epoch
(I.7). `tx_grants.rs` drives it under both executors, the harness standing in for the members.

*Slice WS-T3.1 (2026-10-22)* built `Transaction atomicNested:`'s layers (ADR-020 B.2, G, F.5;
§20.14): a layer is a segment of the invoking process's own attempt record — marks in its logs, a
fresh label whose chunks lie above the enclosing label's on the worker, its entry checkpoint and
its own reservation — under a `NestedBoundary` frame that the unwinder and the handler search stop
at as at the attempt's boundary. Ownership splits in two inside layers: an object of any label of
the record bypasses the TM, and only the innermost label's objects skip the undo log, so a layer's
store into an older object is logged in its segment; the undo filter is cleared at every layer's
entry and exit, the layer's shared writes shadow the enclosing ones in the redo buffer (WS-T4.1's
`put_layered`), and quota charges coalesce above its mark only. A merge relabels the layer's
chunks into the enclosing label and folds its redo layer; a discard replays and truncates its
segments allocation-free, keeps its reads as its failure witness, and reconstructs its failure in
the enclosing attempt; a retry or a fatal end drops open layers with the attempt.

*Slice WS-F4.1 (2026-10-22)* built the members and their acceptor (ADR-020 B.3–B.5, C.6, D, E,
F.1, F.3, H, K.3–K.5): `parallelCollect:`, `parallelDo:` and the reductions inside a transaction,
serial (M6a), described with the structured operations in section 4. With it the closed-children
paragraph below is built, except for one later part, the speculation window (WS-F4.2); the
member export's report label and arming are WS-X2.1's and the plans' transaction-local grants
WS-A10.2's (below).

*Slice WS-X2.1 (2026-10-22)* places the failures of closed children (ADR-020 F.2, F.5, F.6, G.4;
§19.9: "after a child abort, they belong to the parent transaction"). A layer's reservation is
allocated at its entry in the enclosing label's chunks, and at its boundary the layer's own label
is detached before the export, so the description, the reconstruction built after the discard and
the reservation delivered under exhaustion all lie in the enclosing attempt — an outer abort
refuses them as surviving references, a retry discards them with the rest. A member encodes its
failure in its view, for the invoker's domain, under a report label of its own (opened above its
label for the encoding, kept in its record until the hand-in, then in its contribution), which the
establishment of the failure relabels into the parent's label and an invalidation or abandonment
discards. The reservation is armed only when it is delivered: the export answers the tag and the
origin in its `Export`, the boundary frame keeps them across a hold, and `deliver_reserved` writes
them with the reason and the record, so an export that retries leaves the reservation unarmed.
`outer` and `pass` of an exception whose handler lies below a layer's boundary are refused inside
the layer, as below a transaction's (ADR-019 L.1, D33), and an export's read that cannot join the
read set takes F.6's path at every boundary.

*Slice WS-A10.2 (2026-10-22)* gives the members' plans their grants (ADR-020 H.2, H.3, H.5, H.7,
I.5, I.6, I.8). Inside an attempt `admit_positions` installs a plan's requests as M4 does —
`plans::install_requests`, in the round that advances the shared epoch for a shared region —, but
as transaction-local grants of the transaction's age held by the invocations, each per-position
grant recording its position for D.3's decider (`set_grant_position`), a closed child's validation
recorded in its witness (`validate_borrows_recorded`); a request that meets a pending count the
transaction does not outrank retries the admitting attempt, which waits for the count (I.5). A
member's default allocation lease, created inside its attempt, is marked transaction-local in the
fresh-storage table (`set_default_class`), so its fresh storage excludes as an explicit lease's
does, with no lease record. A member holds its position's leases from its materialisation and again
from each re-execution; its grants return by the owner at its establishment (`return_member_grants`),
the operation's at its end, an abandoned operation's after every discard
(`return_operation_grants`), each return passing `#leaseReturned` in the owner's name. A
sequential lending's member installs its grant at its start, doomed by an older transaction's
pending registration or waiting out an ordinary waiter's. `leaseReturn` and
`leaseTemporaryFootprints` became transactional with attempt functions: a member's return of its
own transaction-local lease is deferred (`Attempt::deferred_returns`, its handle written under the
undo log; completed at the establishment, undone by a re-execution or a discarded layer);
temporary footprints over a lease of the transaction are recorded in the attempt
(`Attempt::temporaries`) and die with the execution or layer that made them; over an ordinary
lease both refuse with `TransactionEffectError`. `RuntimeDiagnostics leases` answers the class
`#transactionLocal` and the transaction's age as a seventh field.

*Slice WS-C7.1 (2026-10-22)* is corpus and documentation only: the programming-model examples 4,
15 and 26 run these paths as application code would (ADR-020 R.1, S). Example 4's plan lends a
slot of the owner's node to each callback with an allocation lease into its region, and a failed
callback's insertion and node go with its discard while its siblings' commit; example 15 runs
`TreeBuilder`'s nested families under default leases and under a one-position collection's
explicit root lease, a descendant's unhandled failure discarding each level's contribution on the
way out; example 26 runs §20.13.2's all-at-once disjoint plan, a returned grant and a sequential
lending inside a transaction. No runtime change was needed. `Transaction`'s class comment is the
corpus's account of nesting, `atomicNested:` and the transaction-compatible collections, and
`Collection`'s states §20.12.3's latency consequence.

*Slice WS-T4.2 (2026-10-22)* built the family-coherent view of a member run ahead, M6b's TM half
(ADR-020 C.3, D.2–D.3, J.3, F.6; §16.7.5–16.7.9). Every execution sees one frontier: a head the
frontier at its start, D included; a **candidate** none. A candidate runs under the implicit summary
of its unestablished predecessors, "success, empty delta", so its reads skip D and answer from its
own redo, the parent's frozen view, the parent's chain or the base. Each read that one of the last
three answers is recorded in its witness log as a datum `(location, word)`: an oop's bits for a
pointer-valued location, a unit's contents for a byte or word object. `Tx::with_view` takes the
member's witness log for that. A read its own redo answers records nothing (§16.7.9), and a re-read
takes no second datum. Its extensions revalidate its own view only and keep its `rv` private, so a
candidate's observations are explained by one state S_rv ⊕ P. At its establishment the acceptor
compares every datum with D by the exact word (`tm::witness_holds`, D.2 item 2; §16.7.6's
observational agreement: an equal value held as another object compares unequal, a conservative
invalidation); a location D does not hold was predicted correctly. When the frontier reaches a
candidate that still runs, it validates at its turn (`tm::validate_promotion`, J.3): the family
extension when its `rv` exceeds the family's, then its datums against D, now stable, and its base
reads. Valid, it continues as the head and reads D from its next access on; invalid, it re-executes
as the head. The verdicts it recorded as a candidate meet D.2's item 3 at its establishment, which
is what invalidates a candidate that ran on past a preceding position's grant with J.3's parking
rule off. Datums count against the witness's bound with the verdicts, and a candidate whose log is
full answers `Conflict::Exhausted`; at its turn it re-executes as the head, which keeps no datums.
`tx_families.rs` drives candidates through the view, the datum validation and the promotion beside
other transactions and ordinary writers, and checks every establishment against its entry state;
`family_model.rs` holds `tm::witness_holds` to the model's. The interpreter's window, which makes
members candidates, is WS-F4.2's.

*Slice WS-C7.2 (2026-10-22)* is corpus and documentation only: the programming-model examples 24
and 25 run members ahead of their turn as application code would (ADR-020 R.1, S; §20.12), each
order forced by a schedule script and skipping under a window too small for it. Example 24 holds
a long-running first invocation halfway while the second fails at once: a watcher task reads the
candidate failure in `RuntimeDiagnostics attempts` — complete, `#failed`, nothing established —,
and the failure is established, the third invocation cancelled and the aggregate delivered only
after the first invocation's establishment, where the same invocations outside a transaction are
cancelled at once. Example 25 runs one batch under two schedules that establish two different
sets of failures, reported in one position order. No runtime change was needed.

*WS-D6's round 2 (WS-D6.2, 2026-10-23)* changed no runtime file: every stage-6 row passes under
both executors, under `MANYTALK_GC_STRESS` and over reference seeds 1..300, the stage-6 gate is
one command, `scripts/stage6-gate.sh` (ADR-020 R.6; docs/conformance.md "The stage-6 gate"), and
`FamilyLitmusTest` holds the family's opacity in the image (R.4): a member, head or candidate, that
read `x` before a commit moved `x` and `y` re-executes at its next read of `y`, before it could act
on the pair. The gate over 100 seeds recorded all 277 rows of stages 1 to 6 passing.

Closed children (§20) are nested attempts sharing the family's entry cut. A parent-local acceptor
loop establishes outcomes in logical order by validating each child's reads against accepted
predecessors; invalid candidates are discarded and re-executed with the same `Process`; failures
are encoded before discard; derived sibling cancellation is raised only after establishment.
The witness is a member's base reads with their versions, a candidate's datums for the reads its
view answered, the authority verdicts its evaluation depended on and the code epoch (ADR-020 D.3,
built since WS-A10.1 and WS-T4.2; it replaced the authority-plan epoch). Invalidation of an
established outcome retries the whole outer attempt.

Failure export (§18–19) intercepts handler search at the abort-boundary frame, unwinds
tentatively, settles children, encodes payloads through the immutable schema descriptor with raw
slot reads, rolls back, establishes the receiving continuation and reconstructs a fresh exception;
every process reserves a receiving-domain `TransactionFailure` per outstanding boundary so
reporting never needs allocation. A closed child's failure lands where its receiving domain lives
after the child's abort: an `atomicNested:` layer's reservation, description and reconstruction in
the enclosing layer's chunks, a family member's description under a report label that its
establishment relabels into the parent's; a member has no reservation of its own, its aggregate
entry falling back to the minimal record. A reservation is armed only when it is delivered.

Beyond the fixed vocabulary of §19.11 (ADR-016), the baseline stays strictly declarative: the
encoder never runs application code. A reference-free completed value crosses every boundary
without a walk, whatever its size. A class may declare an export projection, which the encoder
turns into a fresh `ProjectedDescription` — a bounded description with explicit truncation, cycle
and unreadable marks that never preserves identity or aliasing — so identity graphs such as parse
trees and reports can cross as data. Application describers are an optional, off-by-default
extension outside conformance that runs in the failing execution, contained, before the encoder.

§2–3 are implemented (2026-10-18, runtime layout version 3). Completion (`mt_heap::SharedHeap::
complete_value`) writes the reference-free mark from the slots' marks; the boundary engine admits
a marked value before taking the authority tables' lock and never walks into one, and the image
loader refuses a mark the slots do not support. `#exportProjection : { #fields : { … }, #limits :
{ … } }` is validated completely when the class is established — by the boot plan, or by
`ValueClass named:fields:equalityKey:constraints:exportProjection:` at run time — into a
read-only `ExportProjection` in the class object's sixteenth slot; the kernel collections and
streams have built-in ones (`mt_boot::KERNEL_PROJECTIONS`). The encoder's projection module
(`mt-facilities`) reads with the producer's authority, describes recursively within the
projection's limits capped by the export's, allocates only `Reporting` storage after the fault
hook and falls back to the minimal failure on exhaustion.

**Broader Level 0's release (ADR-028 D.3, ADR-019 as amended; slice WS-L2.1).** Beside `Tx::commit`
and `Tx::commit_with`, `Tx::release_level0` publishes one segment of a chain (section 7) as ordinary
writes: it locks each orec the segment wrote with the chain's age, validates the segment's reads
made after the chain's first buffered shared write, writes back and releases every orec at an
ordinary version, without a tick of the commit clock — `NoTick`'s rule and ADR-006 hook 1's —; a
failed step releases what it locked and answers the conflict, and the segment is recovered. It
neither allocates nor reaches a safepoint, as a commit does (ADR-019 D.6), and the code epoch is
compared by its caller in the same step.

**The ownership test made cheap (ADR-036 D.3; ADR-019 B.8 and C.2 as amended; slice WS-J3a).**
`Attempt::owns`, which every owned write inside an attempt asks — did the attempt allocate this
object? —, took 19.7 of the 20.7 points of an attempt's own cost on `Plain` (WS-J0A). Its ranges
were many because the reference executor detaches an attempt at every quantum's end and the next
attach opened a fresh chunk. Since slice WS-J3a a worker keeps the allocation frames of the four
live labels it detached last (a label committed or discarded gives its frame up), and a label
attached again there before a collection continues in the chunk it left (`Heap::end_attempt`, the
chunk checked under the chunk table's lock), so an attempt holds few chunks; and the record's check
tries the range of its last hit before it halves the ranges, which the heap answers in address order
(`ChunkRanges::contains`). J3b's compiled `InAttempt` mode is to inline the common path — the
stamp's compare and the hint's range — and call the test out of line otherwise.

## 6. Syntax, sources, image, the in-image compiler

ManyTalk's syntax is standard Smalltalk-80/ANSI first (decision D6): every extension is a shortcut
defined by its desugaring to a standard form. Temporaries are immutable by default, every
boundary-crossing operation takes its capture and authority plan as a value, class-side state is
sealed after its class's initialisation, and every compound code modification of the tools goes
through one writer. The image carries its own compiler, which reproduces the Rust compiler's output
byte for byte. ADR-004 (syntax), ADR-005 (bytecode and image), ADR-012, ADR-013, ADR-014 and
ADR-021 B, C and F govern this part.

### Standard Smalltalk first

Method and block arguments are immutable bindings. An immutable local is a binding block
`[:x | ...] value: expr`, which the compiler inlines like `ifTrue:`.

### Immutable temporaries

Temporaries are immutable by default (ADR-012):

- `| x |` is an assign-once binding: one assignment statement at its declaring level, before any
  read or capture; it is `[:x | rest] value: expr` at that statement.
- `| x := expr |` is an initialised binding.
- Only `| var y |` is a mutable cell.

The compiler enforces the rule (`mt_compiler::bindings`). It records bindings as `#binding` slots
written only by `popBindTemporary` and imports them by copy (`#immutableBinding` in manifests), so
captures of bindings need no snapshot plan. A captured binding is never rebound: a re-executed
inlined block that would rebind one compiles as a real block.

**Classic code** loads under the package policy `#temporaries : #classic`, or is converted by
`manytalk convert`, whose result compiles to the classic bytecode up to the reclassification.
`manytalk lint` reports plan entries that name bindings, or names the block does not capture.

### Capture and authority plans

Capture and authority plans are values (ADR-013). Every boundary-crossing operation has a plain
form and one `under:` form: `futureUnder:`, `Task execute:under:`, `asSafeCallableUnder:`, and
from M4 `fork:under:` and the parallel collection operations. The corpus passes every plan with
`under:`; `manytalk lint` rewrites a keyword-per-facet selector.

- **Building a plan.** The argument is a `CapturePlan` composed with `,` from snapshot names,
  `BorrowRequest`s and `AllocationRequest`s, or built with a cascade (`CapturePlan build:`).
- **The snapshot shorthand.** A literal Symbol array is resolved against the compiler's capture
  manifest at compile time. Both compilers compile such a literal in the `under:` position to a
  capture-plan literal (`mt_bytecode::Literal::CapturePlan`, pushed by `pushLiteral`; no
  bytecode, verifier or image format change): the completed plan that its standard form
  `CapturePlan snapshotting: #(…)` answers, built once by the lowering and taken by the façades
  as it is. No plan is built at the establishment (ADR-022 J row 3; WS-B8.1).
- **Properties.** A plan is inert, validated whole before acceptance, determines the ledger
  reservation, and is never read from a scope or a process.
- **Independent operations** take snapshot names only (since M2): futures, tasks, generators and
  safe callables reject borrow and allocation requests with `InvalidCapture` before acceptance
  (§4.21.2). The runtime resolves the `CapturePlan` value itself
  (`mt_interp::capture::resolve_plan`).

### Sealed class-side state

Class variables, class-side instance variables and the global bindings are bound during their
class's initialisation — the boot phase for the corpus — and sealed afterwards (`Smalltalk
bootstrapSeal`; ADR-014). Their reads are therefore plain loads and need no versioned-cell
protocol. A `var` class variable (`'var Armed'`) stays a shared versioned cell.

- **The sealed state is an H1 tag.** A sealed binding is tag 1, which the access barrier already
  refuses to write (`ImmutableError`).
- **A class side is sealed** when its metaclass's declarations record is, which the class-side
  store path checks before the ADR-011 E.3 validation.
- **The declarations record** holds `{ name. form }` pairs, the form `var`, `local`, `dynamic` or
  `once`; a constant has no entry, and a class-side variable is a cell exactly when a pair names
  it `var` (runtime layout version 8; M7.0; ADR-021 F.1; the forms WS-B7.1).

**Every rebinding is code modification** (§28.3). `Smalltalk at:put:` advances the
code-modification epoch and is refused inside a transaction. The class-definition primitives of
ADR-021 C.3 (WS-A11.1) define a class at run time in four steps:

1. the new class is answered unbound and unsealed;
2. its class-side `initialize` stores into its fresh bindings;
3. `classSeal` seals them;
4. `classBind` publishes the subclasses links and the name, last.

An existing class is never unsealed; a header change beyond comment, category, package and added
class variables is a new version.

**Mutable system state** lives behind services, which are actors from M3, reached through sealed
class variables: `Transcript` and `SystemChangeNotifier` (WS-E4), `PackageManager` (WS-C8.1).

### The class-side forms

`local`, `dynamic` and `once` are shortcuts over facilities (ADR-021 F.1, §4.9.1; WS-B7.1). They are
markers before the name in `#classVars`, `#classInstVars` and the classic definition string, with an
optional `:= rule`: a block, a literal or a parenthesised expression (`'local Cache := [ Dictionary
new ]'`, `'dynamic Current := nil'`, `'once Default := [ self new ]'`; `mt_syntax::tonel`'s
grammar). Each is a constant binding holding a facility:

| Form | Facility |
|---|---|
| `local` | `ProcessLocal` |
| `dynamic` | `DynamicBinding` |
| `once` | `WriteOnce` (WS-C8.1) |

**Desugaring** (D6, standard Smalltalk first). The Rust compiler desugars the plain name to the
facility's protocol:

- a read is the binding followed by `value`;
- a store is the binding, the value and `value:`;
- a store into a `dynamic` is a compile error; `Current value: x during: [ ... ]` binds an extent
  and reaches the facility itself.

The shortcut and the standard form compile to the same bytecode
(`crates/mt-compiler/tests/forms.rs`, the golden cases).

**Binding the facilities.** A class-side method that the boot planner generates with its source
text from the header, `initializeDeclaredBindings` (category `class initialization`), binds them:
`Cache := ProcessLocal fresh: [ Dictionary new ] asSafeCallable`, the block a safe callable
because the rule runs in the accessing process. `Smalltalk bootstrapClasses` runs it before the
class-side `initialize`. A subclass gets one for its own slot of an inherited class-side instance
variable. It is the one method compiled without the desugaring, so the fixpoint recompiles it from
its source to the same bytecode.

**Reflection** respects the forms: `classVarNamed:` and `classVarNamed:put:` compile in the
class's scope, whose forms the image's record supplies (`mt_boot::live::class_context`).

### Shared facilities

Beside the manager, `Kernel-Shared` holds the facilities of D19's forms (ADR-021 F.1, F.2):

- **`WriteOnce`**, the once form's cell. It is unbound until a first store, which wins by one
  `Transaction atomic:` of read-check-store; the rule is evaluated in the reading process, inside
  the attempt when there is one; a later store fails with `ImmutableError`. A private region-0
  marker makes `nil` bindable (ADR-019 K.1 realised in the facility; the untracked bound read
  deferred).
- **`SharedCache`**, a cache over buckets of immutable chains with any number of writers. A fill
  is one linearizable write that may be lost but never leaves a bucket inconsistent; inside a
  transaction it is deferred to the commit (K.2).

### Packages, declarations and the image format

- **Package records** (ADR-021 C.1). `Smalltalk packages` is a read-only Array of `Package`
  values — name, requirements, the two policies, the comment — lowered from the manifests and
  sealed with `SystemDictionary`'s class side. `compilerCompile` compiles under the class's
  package's temporaries policy from them.
- **The boot planner's refusals.** It refuses a third direct subclass of `Object`
  (`BootErrorKind::Branch`, F.7) and a second class without a superclass (WS-K10).
- **Declarations** (value classes, escape schemas) are data in the Tonel class header, loaded
  through privileged primitives.

The image format carries:

- a header: format version, hash salt, corpus content hash;
- a protected-metadata segment: class table, region/subdivision tables, `IdTable` and generator
  state, value descriptors, equality domains, escape-schema descriptors, code-modification epoch;
- the heap;
- the symbol table.

### The one writer

Every compound code modification the tools make is one request to the `PackageManager` actor
(ADR-021 C.1, C.2, C.6; WS-C8.1): `PackageManager apply: aCodeChange`. The manager is the third
system service, spawned in the boot phase, bound to its sealed class variable `Service` and idle in
the saved image.

- **The requests.** `CodeChange` is a value hierarchy: `MethodSave`, `MethodRemoval`,
  `PackageDefinition`, `PackageRemoval`, `ClassSave`, `ClassUpdate` and `ClassRemoval` (the class
  changes WS-C8.2's).
- **One writer.** The manager's turn is ADR-011's structured-op lock: one writer, non-reentrant
  turns in acceptance order, so two tools' changes never interleave.
- **Inside a transaction** the request is refused before effect (ADR-019 H.4).

A method save:

1. compiles through `Compiler compile:in:classified:`;
2. is refused as `stale` when the method changed after the epoch the requester read it at — the
   epoch of its last change, which `SystemChangeNotifier lastChangeEpochOf:side:selector:` answers
   for every announced writer;
3. installs through `Behavior >> addSelector:withMethod:`, the primitive refusing the protected
   selectors of a value class;
4. answers a `CodeChangeResult` (`kind`, `className`, `side`, `selector`, `category`, `epoch`,
   `warnings`).

**A refusal** is a `CodeChangeRefusal` value — `compileFailed`, `stale`, `refused` (with a
`reason` and the `properties` it concerns), `unavailable`, `notFound` — signalled as
`CodeChangeRefused` by `apply:` or handed to the block of `apply:ifRefused:`; the image is as it
was. The browser's `code.save` and `code.removeMethod` (`ToolSession`, WS-E8.1) are one `apply:`
each.

**The primitives stay individually atomic** (§28.3), so a direct `addSelector:withMethod:` outside
the manager stays legal. Every change the manager applies is published to `SystemChangeNotifier`
as the direct path publishes it: the package operations as `#packageDefined` and
`#packageRemoved` (C.7), and a package's redefinition in place (its requirements and comment,
ADR-035 K.4 item 3) as `#packageChanged` (WS-K42).

The class changes the manager applies — a class defined at run time, the classifier, new versions,
removal — and the browser that sends every change are described in
[part 9](#9-the-web-tools-and-the-code-modification-path).

### The in-image compiler

The image carries the compiler as kernel code mirroring the Rust crates class by class (ADR-021 B.1;
`corpus/Kernel-Compiler`; WS-B6, slices B6.1 to B6.3). `Compiler compile:in:classified:`, the
browser's save, compiles in the image on `MethodCompiler`. Its Rust twin
`primCompile:in:classified:` (`compilerCompile`) remains for the tests that compare the two, and
doits stay on the Rust path (D37, question 13).

#### The front end

| Class | Role |
|---|---|
| `Scanner` | the token classes of `mt_syntax::lexer` over the UTF-8 bytes of the source |
| `NumberParts` | numeric literals, exactly: a decimal float to the Rust parser's binary64 |
| `Parser` | the permissive grammar of `mt_syntax::parser`, into a `ProgramNode` tree |
| `PolicyRules` | ADR-004's seven rejections with `mt_compiler`'s messages, as `PolicyError` |
| `ClassDefinitionReader` | a Tonel class header into a `ClassDefinition` value |

- **The tree's nodes** are `MethodNode`, `DoItNode`, `SequenceNode`, `ReturnNode`,
  `AssignmentNode`, `SendNode`, `CascadeNode`, `BlockNode`, `LiteralNode`, `LiteralArrayNode`,
  `BraceArrayNode`, `VariableNode`, `TemporaryNode` with its ADR-012 form, and `PragmaNode`. They
  carry Rust-style byte spans and are identity objects built once and only read.
- **The errors** are `PolicyError`, with `ParseError` and `CompileError` beside it.
- **The models** are the interface between the front end and the back end: `MethodModel`,
  `BlockModel`, `ManifestModel`, `TempDecl`, `PragmaModel`, `PrimitiveModel`, `BindingReference`.
  They are values mirroring `mt_bytecode::model` field by field, naming classes and bindings
  instead of holding heap objects, printed in the disassembler's format over the opcode table
  `Bytecodes`.
- **`ClassDefinitionReader`** reads a header, never a file (B.6), into a `ClassDefinition` with
  its `VariableDeclaration`s, `EscapeSchemaDefinition` and `ExportProjectionDefinition`. It reads
  the declaration grammar of `mt_syntax::tonel` with its refusals and positions.

Every method of every class in the image parses and passes the policy in the image, and every
header the browser renders reads back (the headers leg of B.4).

#### The back end

The back end mirrors `mt_compiler` and `mt_bytecode::verifier`:

- **`ScopeAnalyser`** is the class context of a class or metaclass as
  `mt_boot::live::class_context` builds it: the instance variables of the chain root first, behind
  the sixteen runtime slots of a class object for a class side or a class-like receiver; the class
  variables with their declaring classes; Smalltalk's globals; the primitive table's effects. It
  reads every class-side name's form from its declaring class's declarations record
  (`Class >> classSideDeclarations`, an immutable read of the metaclass's `{ name. form }` pairs).
- **`BindingRules`** decides ADR-012 §2's verdicts under `#immutable` and `#classic`.
- **`CodeGenerator`** (with `CodeScope` and `ManifestBuilder`) emits bytecode version 2 exactly as
  `mt_compiler::codegen` does: the special selectors, the inlined control forms and binding blocks
  with their loop-capture exclusions, cascades, brace arrays, pragmas and primitives, `maxStack`,
  the capture manifests of §6.8.3. It enforces ADR-004's policy at the generator's points.
- **The class-side forms** are desugared in the image as `mt_compiler` desugars them:
  `CodeGenerator` reads and stores a `local`, `dynamic` or `once` name through its facility's
  `value` and `value:`, refuses a store into a `dynamic` one, lets `value:during:` reach a
  `dynamic` facility, and compiles the generated `initializeDeclaredBindings` plainly.
- **`BytecodeVerifier`** applies the Rust verifier's rules with its messages.
- **`BoundaryRules`** gives slice A13's warnings.

**Assembly.** The façade `MethodCompiler` answers a `MethodModel` with no effect
(`modelFor:in:policy:`), or assembles it into a `CompiledMethod` installed nowhere through the
privileged primitive `compiledMethodAssemble`. That primitive re-verifies the model with
`mt_bytecode::verify_method`, the verifier of record, and lowers it through the boot's live
lowering, Symbols interned and bindings resolved to the image's own binding objects. Five
immutable reads reflect an installed method: `methodBytecodes`, `methodLiterals`, `methodHeader`,
`methodTemps`, `methodDisassemble`.

#### The fixpoint

The bootstrap fixpoint is the proof of D2 that in-image recompilation yields byte-identical
bytecode (ADR-021 B.4, B.5):

- **Per package.** `Recompiler fixpointReportFor:` recompiles every method of a package in the
  image and compares each model with the installed method in B.4's order (`manytalk verify
  <corpus> <image> --fixpoint --package P`). `scripts/check.sh` runs it over `Kernel-Objects` with
  the debug binary.
- **The whole corpus.** `Recompiler fixpointReport` walks every package in load order and compiles
  its methods as the callbacks of one plain `parallelCollect:` over `{ class. selector. source }`
  triples, then compares them serially in B.4's order. The callbacks capture nothing owned, lend
  nothing and answer values: a `MethodModel` and its boundary warnings' texts (B.5).
- **The result.** Every method of the corpus, the generated ones included, reaches the fixpoint
  with no difference (`manytalk verify <corpus> <image> --fixpoint [--parallel]`, the release
  gate's step 2).
- **The headers leg** reads every class's header as the browser renders it — the forms and rules
  of its class-side declarations and its own export projection included — back into a
  `ClassDefinition` equal to what the class answers reflectively.

## 7. Level 0

Level 0 is implicit ordered speculation (spec Part VI), under which an execution's committed
projection must stay a permitted reference trace (§21.4). ManyTalk has two forms behind a session
flag, off by default: restricted Level 0 (`--level0`), where a pure or immutable-read send runs
ahead on a helper worker while its caller goes on with a deferred reference, and broader Level 0
(`--level0=broad`), where the continuation runs on past stores as a chain of segments. **The flag
off is the product**: every execution without it is a reference execution.
[ADR-022](adr/ADR-022-m8-restricted-level0-runtime-interfaces.md) governs the restricted form and
[ADR-028](adr/ADR-028-m9-broader-level0.md) the broader one; both spend ADR-006's hooks. The terms
are the [glossary](glossary.md)'s.

### Scope and vocabulary

- **Restricted Level 0** is stage 7, "pure or otherwise readily validated computations and
  deferred references" (§34), built as a **flagged experiment** (decision D3; M8). The flag adds it
  beside the reference execution, off by default, on a measured §34.4 win (G.5; WS-P2.2's go/no-go
  table, [below](#the-oracle-and-the-flags-rule)). ADR-022's questions were decided by D40,
  and it was accepted as built at M8's close (D53).
- **Broader Level 0** is stage 8 — segments, conditional views, the irrevocable prefix, fallback
  beyond suppression — behind `--level0=broad` (M9; [below](#broader-level-0-the-chain)).
- **Words of its own.** Level 0 never uses the closed children's *candidate*, *window* or
  *promotion* ([part 4](#4-processes-scheduler-ledger), "Ahead of their turn"; ADR-022 A.5), and
  its *segment* is §23.1's, never a layer's log range (ADR-028 A.6).
- **Where it was built.** Slice M8.0 built the vocabulary, nothing of which speculates, and slice
  WS-L1.1 the mechanism (ADR-022 "Implementation notes of slice L1.1"). Each subsection below
  names the ADR-022 sections and slices of its part.

### Restricted Level 0

#### The flag and the modes

The flag and the modes (ADR-022 A.1–A.2, C.4; M8.0):

- **Commands.** `--level0` (`--level0=restricted`) is accepted by `run`, `test`, `serve` (every
  connection's doit) and `verify --fixpoint`, and refused by `build`, whose boot phase never
  speculates. `--level0=broad` is its second form (M9.0; ADR-028 A.2); any other value is a usage
  error.
- **Modes.** `Interpreter::run_for` picks the mode once per quantum
  ([part 3](#attempt-modes)):

| Process | Mode |
|---|---|
| a speculative attempt's shell | `Speculative`, its access guarded |
| a process inside a transaction | `InAttempt` |
| a process with an open chain, under `--level0=broad` | `Level0Chain` |
| any other process of a flagged session | `Level0`, the continuation's mode |
| the rest | `Plain`: the release's code but for the barrier's `GUARDED` test, a constant false |

- **The deterministic form.** Under the reference executor the flag gives the deterministic form:
  each attempt is one more entry the seed interleaves. It is a test form, never the oracle, which
  stays `--reference` without the flag (§34.2; D40, question 2; `docs/conformance.md`, "Reference
  mode"; WS-L1.1). In the scripted holds a hold on a helper's checkpoint parks the attempt's entry
  (WS-L1.2).

#### The candidate send

Soundness rests on guards, never on an analysis (ADR-022 B, C.1; WS-L1.1).

- **The candidacy summary** (`mt_bytecode::summary::candidacy`, M8.0) is stored nowhere, so no
  compiler, bytecode or image changes. It only says whether a send is worth trying: no managed
  store, no `thisContext`, an admissible primitive of the method's own, and whether its code reads
  the receiver (its slots, a send to `self`, `self` passed on or answered by a block; the method's
  own `^ self` excepted, WS-L1.6). A loop and its send count are cost hints.
- **Its cost.** The summary is computed once per worker and method, its decision packed into a
  byte beside the method-cache entry, so that a method that may never speculate costs one bit test.
  The byte is in a slot of the cache's 1 024 sets × 2 ways (since 0.7.0) and follows the entry the
  slot holds (ADR-022 B.1 as amended).

In the `Level0` mode a `Send` or `SuperSend` to a compiled method is a candidate send when:

1. the method's summary says it may speculate;
2. its operands are resolved and admissible: immediates, values, read-only objects, classes, an
   object of the process's own home under a method that never reads its receiver, blocks capturing
   only immutable bindings;
3. the process is outside a transaction and unmasked;
4. the predictor agrees;
5. a slot of the process's attempt table is free.

Otherwise the send runs inline, as without the flag. A send that finds its table full runs inline
at once, before the operands' checks, the authority's verdict and the scheduler's slot lookup
(WS-L1.4).

`manytalk inspect` counts the speculable methods (B.4; WS-B8.1): `speculable methods: N of M (by
their bytecode, ADR-022 B.3)`, the summary over every method of the image read back from the heap.

#### The speculative attempt

The types date from M8.0, the mechanism from WS-L1.1 (ADR-022 C.2–C.4). To issue an attempt, the
continuation:

1. takes a slot of its process's attempt table (`Level0Table`: eight slots, a slot's state and
   generation one word);
2. snapshots the issuing frame;
3. moves the receiver and arguments into the slot's **shell**, a `Process` without logical
   identity (`ProcessKind::Shell`);
4. offers a token to its own worker's deque in its band and pool (`Scheduler::offer_level0`);
5. pushes the deferred reference and goes on.

**The helper.** The worker that pops or steals the token claims the slot by one compare-and-swap
of its word; a stale token fails whatever the slot did meanwhile. The helper runs the shell in the
`Speculative` mode under a Level 0 label (chunks of 2⁸ words), preemptible. Every movement of the
shell between threads is one release-acquire pair, hand-over H10 (ADR-015 §2), which
`level0_model.rs` model-checks.

**The guards** (B.2) let an attempt read completed values, read-only identity objects, sealed
bindings and its own allocations, write only the latter, and call a primitive only through its
speculative instantiation (`PrimitiveEntry.fun_speculative`). Any other access, `objectId`,
`thisContext`, a signal, a non-local return out of it or a moved code epoch drops it before any
effect. Nothing inside an attempt runs a handler, delivers a cancellation, parks or issues an
attempt.

#### The deferred reference

The encoding dates from M8.0, its use from WS-L1.1 (ADR-022 D):

- **Encoding.** `Oop::deferred(slot, generation)` is the reserved tag with a slot of the issuing
  process's table and its generation, never an address
  ([part 2](#immediates)).
- **Where it lives.** Only on the issuing frame's operand stack and temporaries. The heap's
  assertions, the image loader and value completion refuse it, and the collector passes it
  through. It never outlives the frame, whose return resolves it.
- **Observation.** Every operation that needs the value **observes** it: a send's receiver or
  argument, a store, a block's capture, a return or unwind, `thisContext`, reflection, a
  conditional jump.
- **Resolution.** Observation **resolves** the process's live slots in issue order, forwarding
  each result into the frame's slots that hold its reference: no identity created or exchanged,
  nothing copied or published (§25.2–25.3). Only the `Level0` mode pays for the tests (D.6).

#### Acceptance and the rewind

Acceptance and the rewind (ADR-022 C.5–C.8; WS-L1.1):

- **Acceptance.** A completed attempt is accepted after one validation, the code epoch's; there is
  no read set to check. Its chunks join the committed state, an identity result keeping the hash it
  got at allocation (§2.2).
- **Helping and waiting.** An attempt that no worker runs at the moment is run by the continuation
  itself, *helping*; a running or held one is waited for with a managed `#level0` wait, a
  cancellation point.
- **Cancellation.** A cancellation accepted with live attempts drops them all and is delivered at
  the earliest one's send after the rewind.

A dropped attempt **rewinds** the issuing frame to the send (§23.2, §25.4):

1. the frames above it are dropped without cleanups;
2. the program counter, the temporaries and the operands pending under the send are restored from
   the snapshot;
3. every later attempt is dropped;
4. the send runs inline at its own position, binding its result or signalling into the
   continuation's handlers where the reference execution would.

A drop costs the prefix's work once.

#### Barriers

An operation of the continuation that publishes, observes or controls resolves first, then
proceeds, in code only the `Level0` mode instantiates (ADR-022 E; WS-L1.1). The barriers are:

- spawning and actor sends, observing a future or a lifecycle;
- cancellation and process control, synchronisation, authority and grants;
- transaction entry, external effects, reflection, signals;
- non-local returns and unwinding, managed stores, a block's capture of a deferred reference;
- diagnostics, a turn's end, `objectId`.

Reads are not barriers: every drop rewinds the prefix that made them before anything incorporated
their values (§23.7.4).

#### Scheduling and the predictor

A helper entry is ordinary runnable work on the idle workers, which the closed children's drivers
draw on too (ADR-022 H, C.9; WS-L1.1).

**The predictor** (§26.3) suppresses a method after its first drop, after its first send refused
for an operand (WS-L1.5), or after four observations without overlap (WS-L1.1). An attempt's
overlap is credited for what it ran while its owner was busy: a wait shared with a later attempt is
no zero overlap (WS-L1.2). A suppressed method's send costs one test of its method cache byte.
Fallback is inline execution, never displaced. The defaults are set on the measured numbers:

| Default | Value |
|---|---|
| floor on an attempt's own run | 5 µs (WS-L1.5) |
| floor from the issue, for an attempt without a recorded start | 15 µs (WS-L1.4) |
| back-off cap after a drop or a refused operand | 2 |
| back-off cap after zero-overlap observations | 10 |

- **Lessons last until the method changes.** The record is keyed by the callee's identity rather
  than the code epoch, so a modification elsewhere keeps it (ADR-028 J.4; WS-L2.3).
- **Shared lessons.** The workers share their lessons through a lock-free, lossy table in the
  `World`, merged into a worker's record when it classifies the method: advice that a race may lose
  or delay, never an outcome.
- **Reset.** `RuntimeDiagnostics resetLevelZeroPredictor` starts the predictor afresh on every
  worker, as `manytalk test` does before each test's seed under the flag.

#### Where it gains, and collection

- **Not inside transactions.** No attempt exists inside a transaction: `Transaction atomic:`
  resolves the live ones first (§22.5). Transaction-heavy code gains nothing, nor do loops and
  collections whose block frame returns the deferred reference at once (D.5).
- **Loops in one frame.** An accepted slot is freed at its acceptance (WS-L1.5; D.5 amended), so a
  long-lived frame that sends from its own loop keeps speculating.
- **The gain** is on several independent pure sends inside one method (G.3). Guard drops and their
  rewinds in compiler-like code make the corpus's own tests run somewhat longer under the flag.
  The readings are in ADR-022's notes of slices P2.2, L1.5 and P2.3 and in RESULTS.md's Level 0
  sections.
- **Collection** (D.7, I). The table's snapshots, results and shells are its process's roots, a
  running shell its helper's. No deferred reference reaches a heap slot or an image; image format
  1 and bytecode 2 stay (M.2; runtime layout 10 since the weak policy, ADR-023 D.2).
- **Code modification.** An attempt across a code modification is dropped, the epoch validated
  again at acceptance.

#### The oracle and the flag's rule

Correctness is the differential oracle (ADR-022 F, G, K; WS-D8.1, WS-D8.2, WS-L1.2, WS-P2.1 to
WS-P2.3):

- workloads of pure sends compared as program-level digests with and without Level 0 in one
  process (`Level0WorkloadTest`);
- the suite's outcomes under the flag, both executors, against `--reference` without it
  (`tools/level0_diff.py`);
- both in a stage-7 gate beside the rows `F-34.3-191` and `F-34.3-192`.

The §34.4 baseline stays the flag-off one and must hold (G.4). The flag's numbers (`level0_costs`)
go into sibling sections of `crates/mt-conformance/benches/RESULTS.md`. The administrator's
go/no-go applies G.5's rule to them (D40); the flag is kept, off by default, when:

| Criterion | Bound |
|---|---|
| the 4-way kernel of 100 µs bodies on 15 workers | at least 2× |
| the 8-way kernel of 100 µs bodies on 15 workers | at least 3× |
| the idle cost | within 2 % |
| the thrash workload | within 1.5× |
| the flag-off rows and the three checks | holding |

WS-P2.2's table on the release machine and WS-P2.3's on the release candidate and the release tree
meet every criterion. The readings are in RESULTS.md: "ManyTalk 0.2: restricted Level 0 behind
`--level0` (pass 2 …)", "(pass 3 …)" and "ManyTalk 0.2: the §34.4 baseline, re-checked after slice
WS-K11 (8336b21f)".

### Broader Level 0: the chain

ADR-028 was accepted as built (D77). Under `--level0=broad`, beside `restricted` and off by
default (A.2), the speculative callee stays restricted Level 0's: the guards, the summary, the
predictor, deferred references on the issuing frame alone. The continuation no longer stops at a
store: while its process has live attempts it runs on as a **chain** of **segments**, one per
attempt, each from its attempt's issue to the next (B.1). The chain is `mt_interp::level0_chain`
(WS-L2.1).

#### The chain's record and mode

- **The record.** The chain's logs are one attempt record of a third kind,
  `AttemptKind::Level0Chain`, held in `Process.attempt` with `txn` empty: the process is in no
  transaction (§22.1). Each segment is a layer of it, so that part 5's layers serve it unchanged
  (B.2; [part 5](#5-transactions)).
- **The mode.** The chain runs in a fifth mode, `Level0Chain` (`Mode::CHAIN`), whose access is the
  transactions' `AttemptAccess` (B.5).
- **Owned stores** are made in place after the undo log has recorded the old contents. The callee
  reads no owned storage, so rollback coverage is all that private storage needs (C.1, C.5;
  §3.4.1).
- **Shared accesses.** A shared read is recorded under a coherent read version and a shared write
  buffered, as `Tx::read` and `Tx::write` do inside a transaction (C.2).
- **Barriers that remain** resolve the chain first; a store into a materialised frame's temporary
  and every block's creation are among them (I.1).

#### Resolution: release and recovery

An observation or a barrier resolves the chain in issue order (D.1):

1. the whole chain is validated, which publishes nothing (§23.7.1);
2. then each segment, its callee accepted, is either released or recovered.

- **Release** is one step, `Tx::release_level0`: it locks the orecs the segment wrote, validates
  the reads it made after the chain's first buffered write, writes back and releases at ordinary
  versions without a tick. Every release uses segment-wide coordination (D.3, E; §23.7.6).
- **Recovery** replays the segment's undo entries, truncates its logs, discards its and the later
  segments' allocations, restores the issuing frame at the segment's rewind point and re-executes
  the continuation from there (D.4; §23.6). After a callee's drop the rewind point is at the send,
  which runs inline once; when only the segment failed it is after the send, the accepted result
  standing.

**Labels.** Only the innermost segment's label is open on the worker, so a release or a recovery
decides a label no worker has open. A candidate send under an open chain refuses an operand an
unreleased segment allocated, so that no helper ever holds a reference into a label a recovery
discards. A primitive the chain runs through its `fun_in_attempt` column builds the transactions'
access over the same record, whose rules follow the record's kind (WS-L2.1's notes).

#### The frontier and the bounds

- **The frontier**, the first unreleased slot, ends the irrevocable prefix. A recovery never
  reaches behind it: a released write is never retracted or repeated, and an established read stays
  established (D.5, D.6; §23.7.3).
- **The bound.** A chain holding a buffered write is resolved within a bound of its owner's steps,
  and under the parallel executor as its owner gives its worker up at a pick's end (B.7; §26.1).
  Under the reference executor, whose one worker ends a pick at every quantum, the step bound acts
  alone.

#### Bookkeeping and its failure

- **Reservation.** Every entry the chain records is reserved before its access: the undo log's
  before an owned store, the redo buffer's and its index's before a shared write, the read set's as
  a transaction's is. The record, the layer and the rewind point are reserved before the issue.
  Bookkeeping that cannot be secured makes the access a barrier or the send inline, never a failure
  (B.4, F.1; §23.7.7; WS-L2.4).
- **Fault injection.** In the fault-injection build the point `afterLevel0EffectPublished`,
  consulted right after every release, stands for the failure of the chain's next bookkeeping after
  a published effect. Every unreleased segment is recovered from the frontier and re-executed inline
  with candidacy suppressed until its issuing frame returns, the released write standing once. Its
  application class fails the continuation's next allocation instead, `ResourceExhausted` after the
  published prefix (F.2; `X-27.6.10-06`).

#### Per-site lessons

Fallback is inline execution with per-site lessons (J; WS-L2.3; `mt_interp::level0_predictor`). A
segment recovered by interference, an epoch or an authority change teaches its issuing site — the
callee, the issuing code and the `pc`, in a site table of the worker's predictor beside the
methods' records — as a drop teaches a method. A continuation that keeps meeting another process's
writes stops opening a segment there, while the method's other sites speculate.

#### Where it gains, and the vocabulary

- **The gain** is where restricted Level 0 stopped: independent pure sends separated by stores
  inside one method. A block that is not inlined ends a chain where it is created, so most
  collection code gains nothing more, nor does work inside a transaction, where nothing speculates
  (L.2, I.4).
- **Isolation.** Nothing of it runs with the flag off or under `restricted` (C.6), and image format
  1, bytecode 2 and runtime layout 10 stay (P.2).
- **The vocabulary** (M9.0): the form `Level0Form`, read by `World::level0_form()`; the record's
  kind; `Level0Issue.layer`; `Level0Table.frontier`; `Mode::CHAIN`; the checkpoints
  `#level0Validated`, `#level0Published` and `#level0Recovered`; the chain's fourteen counts in
  `RuntimeDiagnostics levelZero`. WS-L2.1 built the chain, its checkpoints arrived at and its counts
  counted; WS-L2.4 built its resources, the injection point and row 6's path.
- **The oracle** gains a trace check beside the differential one (K; WS-D9.2). The §34.4 baseline
  stays the flag-off one, and `broad` is kept, off by default, its win published but not required
  (L.5; D74, item 2; D76). The go/no-go rows — the `segment` kernels, `broad`'s idle cost against
  `restricted`'s on G.1's kernel rows, `thrash-broad` with the site's suppression — are in
  RESULTS.md's "ManyTalk 0.3: the go/no-go rows on the release candidate (9cf29e97)" (WS-P6.3).

### The Level 0 levers

None of [ADR-029](adr/ADR-029-level0-levers.md)'s levers is built: the ADR was accepted with the
study and "not built" (D81), and the administrator closed the study when its calibration failed.
The levers would open the corpus's loops and collections to Level 0, as deferred references in
owned heap slots with block-value candidates and a sliding window; owned reads under validation
would need a design amendment first. The study had two stages: a census (WS-P7.1), then an eager
prototype only for levers the census left open, on step counts under the reference executor, the
stop rules written before the numbers.

## 8. Bootstrap phases and the ManyTalk-native corpus

The image is built from the corpus's Tonel sources in three phases: Rust lowering, an in-image boot
that runs the corpus's own initialisation, and self-hosting, reached as the in-image compiler and
its fixpoint. Build-time initialisation lives in the corpus, so no run initialises anything at its
start. The corpus is ManyTalk-native: kernel protocols written for the runtime's facilities, under
the well-known class and method names. [ADR-009](adr/ADR-009-bootstrap-phases-and-native-corpus.md)
governs the phases (accepted 2026-10-17); ADR-021 B governs self-hosting and ADR-021 E the
baseline.

### The three phases

Each phase hands a heap to the next:

1. **Rust lowering** (`mt-boot`). The corpus is read, compiled and lowered into a pre-boot heap:
   classes, methods, literals, descriptors, escape schemas, globals, special objects. Nothing in
   this phase runs Smalltalk, so the instances bound to the packages' `#globals` have `nil`
   fields.
2. **In-image boot** (`manytalk build`, ADR-009 phase 2). The interpreter starts on that heap and
   sends `Smalltalk bootstrap` from a privileged shared-region process, whose allocations carry
   `IMAGE_SHARED_TAG` and are readable by every later process. The corpus method initialises the
   globals (`bootstrapGlobals`), runs the class-side `initialize` methods (`bootstrapClasses`)
   and checks the image (`bootstrapCheck`). The boot process is dropped and the image is saved
   with the `BOOTED` flag.
3. **Self-hosting** (M7; ADR-021 B.3, B.4), reached as a **mechanism and a fixpoint**. The
   in-image compiler (`Kernel-Compiler`, [part 6](#the-in-image-compiler)) compiles every method
   the tools install: the browser's save, a class defined at run time, a new version
   ([part 9](#9-the-web-tools-and-the-code-modification-path)). The bootstrap fixpoint recompiles
   every method of the corpus in the image, the generated ones included, to the bytecode `build`
   installed, byte for byte: 0 differences (`manytalk verify <corpus> <image> --fixpoint
   --parallel`, the release gate's step 2).

Build-time initialisation therefore lives in the corpus, never in Rust, and never at run start:
`run`, `test` and `serve` initialise nothing.

**Phase 3's limits.** `manytalk build` keeps the Rust lowering of phase 1 to build the image (the
administrator's decision D37, question 14: the fixpoint only, a self-hosted build deferred,
ADR-009's phase 3 amended), and doits stay on the Rust compiler (question 13). Parcels (M10) will
be the first build-time users of the in-image path. ADR-021 was accepted as built (D39), its
sixteen questions decided by D37.

### The corpus

The corpus is ManyTalk-native rather than an import of a standard library:

- kernel protocols adopt shared storage, values, safe callables, structured concurrency, actors
  and transactions as the milestones deliver them (the per-milestone table is in
  `corpus/README.md`);
- methods are written to be Level 0-friendly: pure or immutable-read wherever possible,
  barrier-free hot paths, stated effects;
- class concepts are reconsidered under the well-known class and method names, so existing
  application code keeps working;
- classic behaviour the kernel deliberately lacks is logged in `docs/compatibility-plan.md` for a
  deferred compatibility parcel rather than built into the kernel.

### The library's everyday protocol

Three primitives serve selectors the corpus cannot write alone (WS-L1a; D174;
`docs/library-audit.md`, L1a). They are appended at the end of the table, so that no row's index
moves.

- **`objectIsOwned`** answers whether the calling process owns an object's region
  (`AuthorityTables::owns` over the region its tag names; never for a value, the runtime's tag or
  the image's shared tag). `deepCopy` copies what the caller owns, once each through an
  `IdentityDictionary`, and answers everything else as itself (D174 (3)). The hashed collections,
  the weak ones included, rebuild from their members' copies, whose hashes are their own.
- **`exceptionEnclosingSelectors`**, for ANSI's `isNested`, reads the exception selectors of the
  handler frames below the active handler, stopping where the outer search stops (an abort
  boundary; a task scope's for an `Error`).
- **`exceptionResumeEvaluating`**, ANSI's `resignalAs:`, is `exceptionResume`'s unwind with
  `Pending::Resume { evaluate: true }`, in three steps: the frames above the `HandlerRun` frame
  are dropped and their cleanups run; the `HandlerRun` frame is popped without a value, its
  handler armed again by `prune_handlers`; the replacement's signal block is invoked over the
  waiting `signal`, whose value becomes the block's.

`Random` (xoshiro128**, SmallInteger arithmetic only) binds `entropyBytes` itself;
`schedulerSeed` answers a LargeInteger past the SmallIntegers.

### The primitive table and the versions

- **Versions.** `manytalk version` prints the image format, bytecode and runtime layout versions
  beside the workspace version (ADR-021 G.2).
- **Placeholder rows.** A placeholder row always fails. It says that it is a placeholder
  (`PrimitiveEntry::placeholder`), never its function's address, which a linker may fold with
  another's (WS-K61); `corpus/PRIMITIVES.md` marks such rows. ADR-021's rows of B.2, C.3, D.3, E.1
  and E.4 (h) began as sixteen placeholders for WS-B6 and WS-A11 (M7.0; ADR-021 K).
- **`compilerCompile`** is `Compiler compile: aString in: aBehavior classified: aSymbol`, the
  method twin of `compilerEvaluate` over `mt_boot::compile_method_into_image`. It compiles a method
  in a class's scope through the boot's own lowering and installs nothing, equal slot by slot to
  what `build` installed (`crates/manytalk/tests/compile.rs`); the browser's save (WS-E8.1)
  started from it.
- **The declarations record's pairs** (F.1) are read by `mt-core`'s constant and shape,
  `mt-boot`'s lowering, and `mt-interp`'s class-side store and `bindingsSeal` paths.
- **Notifications and tool operations.** `SystemChange` has the six kinds of C.7, and
  `ToolSession` the eighteen operation names of D.1, D.3, D.5 and D.7 (`diag.workers` and
  `lifecycle.actors` cut, D37).

### Defining classes at run time

The runtime gives the one-writer path and the inspectors what they need (ADR-021 C.3, C.8, L.12,
D.3, D.7, E.1, E.4 e, E.4 h; WS-A11.1; ADR-021 "Implementation notes of slice A11.1"):

- **`mt_boot::define_class`** generalises `define_value_class` to a class of any kind — identity,
  value or abstract value — validated completely before anything is created.
- **The `classDefine` primitive** (`mt-interp/src/primitives/system.rs`) parses an Array of header
  pairs, refuses `Object` and a privileged-domain superclass, publishes the class-table entries
  under the world stop and answers the class unbound and unsealed.
- **The class side** gets the generated `initializeDeclaredBindings` that the boot would generate
  from the same header (`mt_boot::declared`, B7.1's text). The `ProcessLocal`, `DynamicBinding`
  and `WriteOnce` facilities that method would bind are built into region 0 from the rules — a
  literal, or a block as the safe callable `asSafeCallable` makes — so it never runs at run time.

| Primitive | What it does |
|---|---|
| `classSeal` | seals the bindings, re-using `bindingsSeal`'s mechanism |
| `classBind` | links and binds in one publication (a new version rebinds) |
| `classUpdate` | applies the ordinary header changes in place |
| `globalBinding` | answers the binding objects the literal frames hold |
| `globalRemove` | removes a name under `globalAtPut`'s protocol |
| `behaviorMethodDictionary`, `behaviorSubclasses` | snapshots: read one published version |
| `objectId` | observes ADR-001's lazy ID |
| `ownerOf` | answers an object's domain |
| `tagBudget` | counts the tag space |

- `classUpdate` regenerates the method for an added `local`, `dynamic` or `once` class variable.
- `Heap::collect` keeps the longest pause, the live words and the roots of the last collection
  for `collections`, and a lease record names its region in `RuntimeDiagnostics leases`.
- `AuthorityTables` keeps a sorted index of each region's valid range registrations, so that
  §4.13.4's disjointness test costs O(log n).

### The §34.4 baseline

The performance baseline (ADR-021 E) measures every §34.4 category on a release candidate, at both
code layouts, with D39's checks. It lives in `crates/mt-conformance/benches/RESULTS.md`:

- **The baseline is the last section naming it.** The release gate's step 5
  (`tools/baseline_check.py`) reads the last level-2 section whose heading names the §34.4
  baseline. The section names its commit, and a later change to code, corpus or web makes the
  step ask for a re-measure.
- **Sections of data never name it.** Level 0's numbers behind `--level0` and `--level0=broad`,
  other machines and the studies are data, not checks; their headings do not name the baseline,
  which stays the flag-off one of the release machine (ADR-022 G.1; G.4 and G.5's go/no-go
  tables, ADR-028 L.3 and L.5 for broader Level 0's).
- **The studies** include the platform study (ADR-025; D54, measuring only), the platform levers
  (ADR-026; D60, D61), the levers' follow-ups (ADR-027; D68 to D71), the Level 0 levers
  (ADR-029), and the collector's rounds (ADR-031, ADR-032, ADR-034).

## 9. The web tools and the code-modification path

The image serves its own development tools (decision D4): `manytalk serve` drives an in-image HTTP
and WebSocket server, a page in the browser speaks JSON to its connection's `ToolSession`, and
every change of code goes through the one writer, `PackageManager`. The same operations serve an
agent through the image's MCP endpoint, which adds a change journal, a change stream with a
dependency registry, approvals and recovery. [ADR-008](adr/ADR-008-web-protocol-and-security.md)
governs the protocol and its security, ADR-021 C and D code modification and the tools, and
[ADR-035](adr/ADR-035-claude-code-mcp.md) the MCP endpoint and everything built on it.

### The server and the tool session

`manytalk serve` drives the in-image HTTP and WebSocket server of `corpus/Web-Server`. Its listener
is an actor, and every connection is a task of its own
([part 4](#4-processes-scheduler-ledger), "System services and the web listener as actors").

- **The page** — `web/`, embedded in the image as `WebAssets` by `web/embed.py` — is plain HTML,
  CSS and ES modules, one custom element per tool. It speaks JSON over one WebSocket to its
  connection's `ToolSession` (`corpus/Web-Tools`): requests answered by id, events pushed.
  `docs/web-tools.md` has the protocol and the shapes.
- **The session** outlives its connection: an id the tab keeps reattaches a reload to it (D42;
  WS-E9.0). It is two processes. Its front process, the connection task that started it, answers
  the browser, the diagnostics, the transcript and the server's controls. Its evaluator actor's
  turns run the evaluations and the operations that read what they answered (`inspect.*`,
  `diag.owner`, `lifecycle.regions`), so a long evaluation holds up the workspace and the inspector
  only.
- **No privilege.** Editing adds none: whoever holds the session token can evaluate code, which
  already grants everything (ADR-021 D.8; `SECURITY.md`).

Every operation runs under its process's authority, and its namespace says what kind of fact it
handles (§28.1, §31):

| Namespace | What it does |
|---|---|
| `eval.*` | evaluates |
| `code.*` | reads and changes code through logical reflection, implementors and senders too |
| `inspect.*`, `lifecycle.*` | answers what the session's own task may know |
| `diag.*` | answers implementation observations; never a lifecycle API |
| `server.*` | controls the server itself |

- `code.*` answers implementors and senders since WS-E9.1; `inspect.*` and `lifecycle.*` answer
  for the actors the task holds a handle for too (WS-E9.2).
- `diag.*` observes the scheduler's processes, the actors and their wait chains, the provisional
  attempts ([part 5](#5-transactions)), the leases and scopes
  ([part 3](#3-ownership-and-authority)), the collector's counters, and since M8 the workers'
  counts, each process's Workers column and restricted Level 0's mode, counts and attempts
  ([part 7](#7-level-0)).
- Later subsections add `test.run`, the `changes.*` operations and `approvals.answer`.

### Browsing code

**Implementors and senders** (ADR-022 J row 7; WS-E9.1). `code.implementors` and `code.senders`
answer from a selector index that `PackageManager` keeps: two `IdentityDictionary`s from a selector
to the names of the bound classes whose own method dictionary, instance or class side, holds it.

- **Building.** The index is built at a session's first query, never at boot, since the
  code-modification epoch that tells whether it is exact starts again in every session.
- **Upkeep.** Every change the one writer applies maintains it in place, each advancing the epoch
  by a number the manager knows. Any other modification leaves the index at its old epoch, and the
  next query walks the classes again, so every answer is the image's at the manager's turn.
- **Senders** are found by a walk over the indexed methods' literal frames, a block's included. A
  selector the compiler inlines or sends by `sendSpecial` is named as such, since no literal
  records its sends.
- **Paging.** The browser's method menu pages both lists (100 rows a page).

**The pane menus** (WS-E10.1). Every list of the browser has a menu. Three `code.*` operations
serve them, read in the session's own process and changing nothing but through the one writer:

- `code.findClass` walks the linked classes and reads their names in place, matching by prefix,
  by capitals and by substring.
- `code.references` walks the methods of the bound classes for the class's global binding
  (`Smalltalk bindingAt:`, the literal a method holds for a global), bracketed by the
  code-modification epoch as the senders' walk is; the selector index has no entry for bindings.
- `code.removeProtocol` checks every method first and then removes each through
  `code.removeMethod`'s path, one `PackageManager apply:` each, so a refusal leaves the protocol
  whole.

An empty protocol exists only in the page (ADR-005: a protocol is its methods' categories, and
Tonel stores none empty).

### Editing code

#### Methods

Method editing goes through the one writer (ADR-021 D.1, D.4; WS-E8.1, WS-C8.1):

- **`code.save`** is one `MethodSave` sent to `PackageManager`
  ([part 6](#the-one-writer)): the method is compiled in the image by
  `Compiler compile:in:classified:` on `MethodCompiler` (WS-B6.3), refused as `stale` when it
  changed after the epoch the page read it at, and installed through
  `Behavior >> addSelector:withMethod:`.
- **`code.removeMethod`** is one `MethodRemoval`.
- **`code.export`** renders a class or a package as Tonel text from reflection, the generated
  `initializeDeclaredBindings` left out and `#type` rendered from `Behavior >> instanceShape`.
- **`code.subscribe`** pushes `SystemChangeNotifier`'s change records to the tab as `code.changed`
  events, so that one tab's change refreshes another's lists.
- **The editor** is a `<textarea>` (D37, question 1). A compile error is marked at its line and
  column; a saved method's boundary-capture warnings are listed as the workspace lists an
  evaluation's.

#### Classes: definition, the classifier and new versions

The manager applies the class changes over WS-A11.1's primitives (ADR-021 C.3–C.6, C.8; WS-C8.2;
[part 8](#defining-classes-at-run-time)). A `ClassSave` carries the package (one of the registry's,
never the kernel's), the Tonel header text, the comment, the methods and `newVersion`. Applying it:

1. `Kernel-Compiler`'s `ClassDefinitionReader` reads the header.
2. Every method is compiled first, against the definition. `ScopeAnalyser
   forDefinition:superclass:meta:` gives the compiler the context of the class that does not exist
   yet, so the in-image compiler, by B.5's `parallelCollect:` from eight methods on, answers the
   models before anything is defined. Any failure refuses the whole change before effect, every
   failure listed.
3. `Behavior primDefine:` defines the class, its argument built from the `ClassDefinition`:
   instance variables or fields, the class-side declarations with their rules' source text, the
   schema and projection as pairs, the package.
4. The models are assembled and installed.
5. The class-side `initialize` runs (never `initializeDeclaredBindings`, whose facilities
   `classDefine` built into region 0: C.8).
6. `privateSealDefined`, `primBind` and `#classDefined` follow.

A class-side `initialize` that stores a fresh identity object meets ADR-011 E.3 and abandons the
definition, refused with C.8's text.

- **The classifier.** `PackageManager classify:against:`, a request that changes nothing, compares
  a header with the class's reflective state row by row (C.4; the comparison B.4's headers leg
  makes, the type through WS-E8.4's `Behavior >> instanceShape`). It answers a `Classification`:
  `#noChange`, `#ordinary`, `#descriptorChanging` or `#refused`, the properties that decide it,
  `newVersionPossible`, and the subclasses that prevent one.
- **`ClassUpdate`** applies an ordinary header change in place through `Class >> primUpdate:`
  (`#classChanged`) and refuses any other with its classification.
- **A new version.** A `ClassSave` with `newVersion` recompiles every method of the class bound to
  the name from its source against the new definition, defines the new class under that name and
  rebinds it (`#classVersioned`). The old class is retired: unbound, still linked, its descriptor,
  domain, schema, methods and instances kept, so old values keep their class and hash (§28.6.6). A
  class with subclasses gets no new version (D37 question 12).
- **`ClassRemoval`** refuses a kernel class and one with subclasses, and otherwise unbinds the name
  through `Smalltalk removeKey:`, which publishes `#classRemoved`; the class object is left to
  reachability.
- **Lint.** `manytalk lint` checks the corpus's class and package comments, and that only
  `Behavior`, `Class`, `ValueClass` and `SystemDictionary` declare the code-modification
  primitives (C.2, F.6).

#### Classes and packages in the browser

The tools reach the manager's class changes through `ToolSession`, one `apply:` per operation
(ADR-021 D.1, D.2, D.6, D.9; WS-E8.2):

| Operation | Sends |
|---|---|
| `code.classify` | the classifier's request for a header the page holds |
| `code.defineClass` | a `ClassSave` (a new class or a new version), or a `ClassUpdate` |
| `code.removeClass` | a `ClassRemoval` |
| `code.definePackage`, `code.removePackage` | the package changes |

- **`code.classify`** is the dry run Save makes first. **`code.defineClass`** sends a
  `ClassUpdate` for a header of a bound name.
- **Refusals.** The session reads the header first only to know which change it is, and maps every
  refusal onto D.1's error tags, a refused header change with its classification.
- **`code.classes`** lists a retired class beside the one bound to its name, with its version and
  an identity hash by which the read operations reach it. It reads `PackageManager`'s retired index
  (`classesOfPackage:`; WS-K46), which keeps the retired versions apart by package, each a row read
  once, so that a listing reads the package's live classes alone and copies the retired rows
  (ADR-021 C.5's amendment).
- **`code.packages`** lists the registry's packages, a run-time one without a class included,
  counted from the same index (`packageCensus`).
- **`<mt-browser>`** edits a class's header and comment in its source pane and classifies before it
  saves. It offers Create new version for a descriptor-changing header and says why there is none
  otherwise (the subclasses named), lists retired classes marked and shows them read-only, and
  shows the generated `initializeDeclaredBindings` derived.
- **Sources.** Under `--sources-dir` every class and package change asks the `SourcesWriter` for
  its files ([below](#the-sources)).

### The inspector

`eval.evaluate` answers a handle for a result with state, which the session keeps in its table of
inspected objects (ADR-021 D.3; WS-E8.3): at most 64, a root of the connection's task, the least
recently handed out released beyond the bound, a handle never reused. The inspected objects are the
session's evaluator actor's, and every read runs in its turns (WS-E9.0).

| Operation | Answers |
|---|---|
| `inspect.object` | class, kind, print string, hashes, descriptor, whether its class is retired |
| `inspect.fields` | the named instance variables, each with a handle of its own |
| `inspect.elements` | the indexed elements, paged: 64 by default, at most 256 at a time |
| `inspect.id` | the numeric object ID, on request only |
| `inspect.release` | drops a handle |
| `diag.owner` | the owning domain (`RuntimeDiagnostics ownerOf:`) |

- **IDs.** `inspect.id` answers only on request, since observing an ID reserves it (§2.5; the
  primitive `objectId`).
- **Elements.** `inspect.elements` paging was one of the administrator's cuts from 0.1 (D37
  question 6); WS-E9.2 built it, under the same authority.
- **Authority.** Every read is an ordinary read under the task's authority, through the access
  barrier, so an object another principal owns, or one a live grant suspends, answers
  `notReadable` and nothing of its contents (§28.2).

### Where a debugger would be

ManyTalk has no debugger and no debug authority (ADR-021 D.5; WS-E8.4; D37, question 2); the
staged-conformance statement lists the debugger among what 0.8 leaves out (row `R-21.1-08`). In its
place:

- a failed evaluation answers its logical stack — one `{ className, selector, isBlock }` per
  activation of the session's own process, from the exception's signaller through `sender`, never
  a value — which the workspace lists under its status line;
- under `serve`, a callback's unhandled-error report reaches the `Transcript` service instead of
  standard error;
- `server.cancelConnection` cancels another tab's connection task through the cancellation
  capability the listener holds for it, reading nothing of that process;
- `server.cancelEvaluation` cancels an evaluation through the session that started it (WS-E9.0).

### Diagnostics in the tools

The Workers column and restricted Level 0 in the tools (ADR-022 J row 9, N.3; D43; WS-E9.2):

- **Publication.** Each worker publishes the pid it runs in a word of its own (`Scheduler.runs`,
  two relaxed stores per run in `run_quanta`, the parked object and steps only at a world stop).
- **The Workers column.** `RuntimeDiagnostics processes` reads the snapshot inside a world stop
  under the parallel executor when another worker runs anything. Each row counts the workers
  running the process, its speculative attempts' shells and its structured operations' members at
  any depth, and a process another worker holds is named with its steps. `RuntimeDiagnostics
  workers` answers the counts (`diag.workers`).
- **Level 0.** `diag.levelZero` answers the session's Level 0 mode and counts. `diag.attempts`
  lists the speculative attempts beside the transactions, a Level 0 record holding a transaction's
  seventeen elements and then its kind, its method's class and selector and its slot.

### The sources

The browser's changes live in the running image and vanish with it — no image is saved at run time
(ADR-005) — unless `manytalk serve --sources-dir <dir>` grants the working copy the image was built
from (ADR-021 D.6; WS-E8.4, WS-E8.2; D37, question 9):

- **The writer.** The `SourcesWriter` actor then rewrites a class's Tonel file in place after every
  method save and removal, class definition, header change and new version, and a package's
  `package.st` after its definition. A class or package removal deletes nothing: a warning names
  the file to delete.
- **Confinement.** It writes through `fileWrite`, which the host confines to the Tonel files of the
  directory's packages (`mt_net::sources`; [part 4](#4-processes-scheduler-ledger), "System
  services and the web listener as actors").
- **The loop closes.** `manytalk build` and `manytalk verify` from the directory then see the
  change, and the bootstrap fixpoint
  ([part 8](#8-bootstrap-phases-and-the-manytalk-native-corpus)) proves that the in-image compiler,
  which compiled it, agrees with the Rust compiler on every method.

### The MCP endpoint

#### The endpoint and its workspaces

`corpus/Mcp-Server`'s `McpEndpoint` answers the Model Context Protocol's JSON-RPC in both eras —
2026-07-28 statelessly, the legacy revisions through `initialize` — over whatever carries its
lines: standard input and output (WS-MC1b), HTTP (WS-MC3). It is corpus code over `Json`, the host
moving bytes only (ADR-035 C, E, J.9; WS-MC1a).

Each tool is one `ToolSession` operation or a few, so the browser and an agent share one
implementation:

- the browsing and the code tools are answered by the endpoint's own session, which evaluates
  nothing;
- `evaluate`, `inspect` and `release` are answered by the durable session of the workspace their
  handle names: a tab's two processes over an in-image channel instead of a WebSocket, its front
  process named `session <n> mcp <name>`, bounded and closed when idle.

#### Tests in the running image

`ToolSession`'s `test.run`, the MCP tool `run_tests`, runs SUnit tests in a turn of the session's
evaluator, so that the session's own cancel ends it as it ends an evaluation (ADR-035 E.3, E.4;
WS-MC2).

- **Isolation.** `TestRunner isolated` runs each test as the fork of a `TaskScope` that a `Task`
  owns. A watchdog `Task` holding only the test task's `CancellationCapability` ends a test at its
  limit, and the fork's handler records a failure's safe description and stack in a shared cell as
  data.
- **Hygiene.** Between tests the runner keeps `manytalk test`'s hygiene in the image. The
  scheduler's script and the fault governor are the runtime's, so a script the test installed —
  known by the install's number and the installer token the test's processes inherit — is
  uninstalled (`scheduleInstalled`, `scheduleUninstall`), the governor cleared (`faultClear`) and
  the change journal's recorder the test found put back. Its cleanup awaits the test's task and the
  watchdog on every exit, a cancel's included, so that no process of the run outlives it.
- **Progress.** A workspace's evaluator writes the run's progress into the control cell it shares
  with the endpoint: the count of tests done last, after the name of the test that runs next; the
  endpoint reads the count first (WS-K31). Each test's end extends the call's deadline, up to a cap
  for the whole run, and a run its cap or a cancel ends answers with the counts so far.
- **Schedules.** In a served image `runSchedule:during:` skips: a schedule script is runtime-wide
  (ADR-011 A.1) and would steer the listener and every session.

#### The stdio host

`manytalk mcp` is a front and a body (ADR-035 C.3, J.9; D127; WS-MC1b):

- **The front** holds the project's lock (a marker since WS-MV5: a second process serves
  read-only), the leftover temporaries, `SIGINT`, `SIGTERM` and `SIGHUP` (WS-K38) caught by
  `mt-platform`'s `on_termination`, and the line channel.
- **The body** builds and loads the image and serves until the channel's input ends, knowing
  nothing of the process that started it, so that a supervisor can run it as a child
  ([below](#supervision)).
- **Lines.** The channel's reader and writer threads move lines and nothing else. The image takes
  and puts them through two host primitives, `stdioReadLine` and `stdioWriteLine`, which the host
  grants to the process that serves the endpoint alone (`Host::admits`).
- **Setup.** That process first runs the setup — the sources writer and, with `--web-port`, the
  listener — and is then re-armed with the carrier's `serve`, so that the process-owned endpoint
  and its workspaces are its own.
- **The browser.** With `--open` (or `--browser on`; WS-CC3) the body launches the default browser
  on the listener's URL between the two, through `serve`'s launcher, for the first image of the
  first child alone (`mcp::OpenBrowser`); a URL of any other shape than the page's is refused first.
- **Standard error** passes a bounded writer thread, so that a client that does not read it never
  holds the interpreter up.

#### Supervision

`manytalk mcp` and `manytalk serve --project --mcp` are a parent and a child of one binary
(`crate::supervisor`; the child marked by `MANYTALK_SUPERVISED`; ADR-035 J.6; D122, J4 (a), J5 (b);
WS-RJ2). The parent keeps the client's channel, the lock, the signals and, under `serve`, the port
and both tokens. The child runs the body over a framed pipe pair:

| Prefix | Lines |
|---|---|
| `m ` | messages |
| `c ` | control lines: the start, `ready`, `stopped`, `stop` |
| `h ` | health lines, from `HostProgress` and the shared heap's open safepoint round |

- **The watchdog.** The child's reporter thread writes the health lines. The parent's watchdog
  takes a child for hung on silence, on a host loop whose slices stopped ending, or on a request
  past its own deadline (a `Tracker` of the requests in flight, per workspace).
- **Restarts.** A crash or a hang is a kill and a new child, whose journal recovers the session
  ([below](#recovery)); the parent answers the requests in flight. Three restarts within ten
  minutes are the limit.
- **Under `serve`** the parent forwards each connection on the held port to the child's private
  listener, which the host binds and `mt-net` adopts (`ServicePool::adopt_listener`) with a
  `Handshake`: the parent's secret read first, then the child's greeting sent, which the parent
  checks before it forwards a byte. A passed deadline makes the parent ping the endpoint, and only
  one that does not answer is hung. The image serves the adopted handle
  (`McpHttp serveOn:listenerHandle:…`).
- **Ending.** A child whose parent vanished ends at once. After the end of the client's input the
  child answers what was queued and then begins its stop. One left idle without beginning it —
  every line answered, no host work or collection — is killed as a hung one after the watchdog's
  `stop` (5 s), so that no idle image outlives its client holding the project's lock; a signal
  meanwhile stops one that makes no progress for 5 s (WS-K63).

#### Streamable HTTP

`manytalk serve --mcp` routes `POST /mcp` beside the page and `/ws` on the one listener actor
(ADR-035 C.5, D.3; WS-MC3).

- **Exchanges.** Each request stays a connection task (`McpHttpExchange`). It checks the protocol
  headers against the body, puts the message on the endpoint's inbox — a queue of many producers
  (the tasks, and the listener's `stop`) and one consumer — with the reference of a reply queue of
  its own, and waits on that queue while it polls its socket. A client's closing of a modern
  response stream thus reaches the endpoint as that request's cancellation.
- **The carrier.** The endpoint's carrier (`McpHttp`) runs in the process `serve` re-armed after
  its setup doit, as `manytalk mcp`'s does. The endpoint stays transport-free, told only which
  message ends an exchange and which call its client gave up.
- **Tokens and origins.** Both tokens are made by the command, apart from the image's body, and
  handed in (J.9). The handler checks `Host` on every route and `Origin` on `/ws` and `/mcp`
  before any token.
- **The front's duties** (WS-MC3b). The front also holds C.3's project lock under
  `--project --mcp`, and a watcher thread that, once `SIGINT` or `SIGTERM` (`SIGHUP` too, WS-K38)
  has set the flag of D127's handler, removes the token files and ends the process as the signal
  would have (D134).
- **Leftover tokens** (WS-K53). Each token file's holder is recorded in the default token
  directory: a file the server holds the system's lock on, which goes with the process however it
  ends, and a record naming the token file. Every start, and `manytalk mcp header`, removes the
  files a kill or a crash left (`token_holders`).
- **Reading.** `NetSocket` reads in time proportional to a read's length: its buffer slides or
  doubles, and a long count is read in chunks kept as they arrive, so that its memory follows what
  arrived. Only `/mcp` reads a body.

### The change journal and recovery

#### The change journal's seam

Every change made through the tools and the package manager, every evaluation and every change
record passes one seam, `ChangeJournal record:` (ADR-035 J.9; WS-MC1a):

- `PackageManager`'s turn records each change in apply order, under a sequence number of its own;
- the session records the files its writer wrote for it under that number (the writer's turns ask
  the manager, so the manager's turn cannot wait on it), and every evaluation with its source and
  outcome;
- the endpoint records each change record the tools did not make, and a gap entry for any its feed
  missed;
- every reply waits for its entries.

**Primitives announce themselves** (ADR-035 K.2; WS-MV1). What an evaluation changes through a
code-modification primitive's own selector (`primAt:put:`, `primRemoveKey:`,
`primAddSelector:withMethod:`, `primRemoveSelector:`, `primDefine:`, `primBind`, `primUpdate:`,
`ValueClass primNamed:…`) announces itself and is an `#installed` entry.

- The private primitive methods those selectors wrap change code unannounced only in the build's
  load step or for the code-modifying classes' methods, and announce when anything else sends
  them.
- A primitive method a program compiles under its own name is the notifier's backstop's, reported
  as a gap, and recovery still lists an evaluation whose epochs no entry covers.

#### Recovery

Snapshots and the change journal recover a session (ADR-035 J; D122; WS-RJ1):

- **The recorder.** Under a project the endpoint installs a recorder actor, `McpJournal`, which
  appends each entry of the seam as one line of `build/journal/journal.jsonl` through the host's
  confined `fileAppend`, before the call that made it is answered.
- **Units.** A unit closes at a quiet point after an end intent (`checkpoint`; the plugin's hooks
  as hints). The sources writer takes its snapshot in its own turn — every Tonel file hashed into
  a content store and a manifest per unit — and the journal records the close.
- **Recovery at a start.** The host's half (`crates/manytalk/src/journal.rs`) reads the journal as
  untrusted data at a start that finds a session without its clean stop. It restores the image's
  own writes since the last unit from the store and builds the image. The image installs again the
  methods evaluations installed and offers what followed (`replay_entry`, `replay_unit`, each
  checked against its target's prior state).
- **Rewind.** The host follows every write into the sources root, so that a comparison before each
  call finds files that no longer match — Claude Code's rewind. `rewind_image` rebuilds the image
  from a unit's files in the same process, the channel kept.

### The change stream and the dependency registry

#### The stream and the registry

The stream and the dependency registry (ADR-035 K.2, K.3; D140; WS-MV1):

- **The stream.** `SystemChangeNotifier` numbers what it publishes (`seq`, in acceptance order),
  names each record's package and writer, keeps the latest 1 024 for replay, and counts the
  epoch's advances its records cover, so that a change no record announced shows as a gap. A
  browser tab subscribes with `changes.subscribe { since? }` and receives `changes.changed` and
  `changes.gap`.
- **Aspects.** The notifier's service also holds the dependency registry. `CodeAspect` values name
  code by place: a method; a class's definition, comment or protocols; a package's classes or
  record; the packages; the implementors, senders and references lists; a whole class or package.
- **Dependents.** `anAspect addDependent: aCodeDependent` registers a workspace or a tab (its owner
  word, the actor or queue told). Every record is matched against the table and delivered as
  `update:with:from:`: once per dependent, never to the change's own maker, at once for a change
  between a read and its registration.
- **Bounds.** 2 000 registrations a workspace and 500 a tab, coarsened to the class and then
  dropping the oldest implicit ones.

The browser's views (WS-MV2) and the MCP workspaces' reads, `watch` and the notices in replies
(WS-MV3) build on it.

#### The browser on the stream

The page's browser is a view of the code (ADR-035 K.3; WS-MV2):

- **Watching.** `ToolSession`'s `changes.watch` registers what it shows as `CodeAspect`s for a
  `CodeDependent` of its own (the tab's session and the view, a `ToolView` with its queue), and its
  notices drive the browser's reloads. A gap reloads what it shows and checks the open editor
  against the image.
- **Bases and conflicts.** The editors keep a base: an epoch, a class's header and comment, or
  *absent* for a New pane. `PackageManager`'s turn compares it as it compares a journal replay's
  prior state, in the one form an MCP write's base takes too (an expectation list). A conflict is
  shown side by side (`web/mt-browser.js`), never overwritten.
- **The page's own views.** The page keeps the stream itself (`web/mt-changes.js`: the Changes
  view, Follow) and reads the marks of what the MCP workspaces depend on (`changes.marks`, the
  registry's owners by prefix). The listener actor (`HttpServer`) carries the sessions' activity to
  the Processes views.

#### Notices, the gate and the user's approval

Notices, the gate and the user's approval (ADR-035 K.4; D140; WS-MV3):

- **Notices.** Each MCP workspace is a `CodeDependent` whose queue the endpoint drains into its
  pending notices. A read naming the workspace registers what it read from the stream's `seq`
  before it, a write its target.
- **Delivery.** A reply to a call naming the workspace heads its notices, which delivers them, in
  batches within what Claude Code keeps whole (an error reply's 9 500 characters, a success's
  45 000).
- **The gate.** Before a call that changes or runs code the endpoint flushes the notifier and
  refuses the call with `dependenciesChanged` while any notice is undelivered.
- **Watching.** The watch task, an `McpTask` too, completes when the workspace has a notice, its
  result delivering nothing; `notices` counts a client's workspaces' notices for the plugin's
  prompt hook.

**Other writers' code.** A workspace's evaluation cannot install or remove another writer's method:
the install point refuses it (`CodeChangeConflict`, from the notifier's record of each method's
last writer). Nor can it rebind the change journal's writer or origin to pose as another
(`ChangeJournalBinding`). The class-level and global changes of a workspace's evaluation are
checked as its method installs are (the notifier keeps each name's last writer).

**Bases.** Every write carries a base: the target's kind, the epoch it was read at and the image's
hash of its text. It is checked against the target now and against the endpoint's record of each
target's latest writer, which the endpoint's change feed keeps and the change journal restores at
a start. The package manager's turn checks it again against the state the write read before its
check (`PackageManager class >> expectationOf:`, the expectation list the class pane's base uses
too).

**Approval.** A write whose target's latest writer is another asks the user by MCP elicitation,
in the form the client's era supports:

- 2026-07-28's `input_required` with a `requestState` naming a record of the endpoint's
  (`McpApproval`, single-use, ten minutes);
- the legacy era's `elicitation/create` request on the call's stream;
- an approval task (`McpTask`, the tasks extension's `tasks/get`, `tasks/update`,
  `tasks/cancel`).

Every answer is settled by one path, and the same dialog guards a unit closed over files that
differ, bound to their digest. The dialog holds only where no Claude Code hook answers it. Every
approval is also published to the listener serving the tabs (`ApprovalBoard`), answered from a
live tab's session (`approvals.answer`) and settled by the same path; a 2026-07-28 retry and the
model's repeated call find the page's answer, and `--approve-in browser` makes it the only yes
(WS-MV3b; D142).

**Containment** (WS-MV6; ADR-035's WS-MV6 notes):

- An actor a workspace's evaluation spawns carries its writer into every turn
  (`ChangeJournalCarrier`), through `Actor privateSpawn:spec:` too, the spawn primitive spawning
  for `Actor`'s own methods alone.
- The services a program can reach take their protocol alone (`ActorMessage >> runOn:` asks
  `acceptsActorMessage:`, the primitive `actorMessageSelector`) and plain data alone, told by class
  (`SystemChange class >> isPlainData:`).
- What crosses back into the endpoint, a tab or the Transcript is a String.

#### Files on disk and a second process

Files on disk and a second process (ADR-035 K.7, K.8; D140, K6 (b), K7 (a); WS-MV5):

- **Bases on disk.** The host keeps the base of every Tonel file of a granted sources root — what
  the image last read, wrote or took in (`crates/manytalk/src/sources.rs`) — and compares the file
  with it before every `fileWrite`, refusing a write over a file changed since.
- **Polling.** The sources writer polls the files against the bases (`sourcesDiverged`; before each
  MCP call, every two seconds while a tab is connected). It cuts a differing file and its base into
  chunks, compares them with the image and publishes each change on disk as a record of the writer
  `disk`, which the registry delivers to the views and workspaces that registered the target.
- **Taking changes in.** A session refuses a change of such a target before effect.
  `code.loadFromDisk` (the page's Load from disk…, the endpoint's `adopt_changes` after the user's
  approval) takes the disk's versions in through the manager, a `package.st`'s too, read by
  `ClassDefinitionReader readPackage:` and taken in as the package's redefinition (WS-K45).
- **The project's lock** (C.3) is a marker: the process that takes it writes; another serves the
  project read-only (`Floor`: no journal, an image of its own, every write refused).

**Taking over** (K.7; WS-MV10; `crates/manytalk/src/takeover.rs`). The read-only process takes
writing over when the writer ends:

1. the process that holds its floor — the supervisor's parent, or a browser-only server itself —
   tries the marker every two seconds;
2. once it holds it, it describes itself, removes a writer's leftovers and tells its body (the
   control line `{"floor": …}` under a supervisor);
3. the body opens the change journal — a session the writer left without its stop ended, not
   recovered under the running image — before it opens the host's floor;
4. the image's sources writer reads the floor at every poll, the endpoint starts the journal and
   says so in its next reply, and each tab's session pushes `session.floor`.

A file the writer changed stays refused by the compare until it is taken in.

### The Claude Code plugin

The plugin is nothing of the runtime (ADR-035 H; WS-CC1). `claude-code/` is a marketplace of one
plugin, `manytalk`, whose server `image` is `manytalk mcp --project` for the session's project,
with six skills and the evals, shipped in the release archive.

- **Held to the release** by `tools/plugin_check.py` in `scripts/check.sh`: the manifests at the
  workspace's version; the tools the skills and the guide name in the image's table
  (`manytalk mcp --list-tools`); the tables rendered from it (the workflow skill's
  `references/tools.md` and, since WS-CC2, the guide's); the skills' examples evaluated; the
  server's instructions within their bound ([Claude Code](claude-code.md), the guide to developing
  applications with Claude Code).
- **Options** — the binary, the watch task and `browser` (WS-CC3) — reach the binary as flags its
  `.mcp.json` always passes, a placeholder left unexpanded read as off.
- **Checkouts.** A checkout's binary finds the checkout's corpus for a project
  (`session::find_corpus`), so the plugin's entry serves a checkout's binary too.
