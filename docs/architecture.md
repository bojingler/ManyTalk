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
4. [Processes, scheduler, ledger](#4-processes-scheduler-ledger):
   [Processes](#processes) · [The scheduler](#the-scheduler) · [The shared heap](#the-shared-heap) ·
   [Weak references](#weak-references) · [The admission ledger](#the-admission-ledger) ·
   [Futures, tasks and transfers](#futures-tasks-and-transfers) · [Actors](#actors) ·
   [Structured execution](#structured-execution) ·
   [Families inside a transaction](#families-inside-a-transaction)
5. [Transactions](#5-transactions):
   [What needs conflict detection](#what-needs-conflict-detection) ·
   [Shared locations](#shared-locations) ·
   [Private storage and the attempt's chunks](#private-storage-and-the-attempts-chunks) ·
   [The attempt record and its vocabulary](#the-attempt-record-and-its-vocabulary) ·
   [Inside an attempt](#inside-an-attempt) ·
   [Grants, suspension and waiting](#grants-suspension-and-waiting) ·
   [Shared regions of ordinary objects](#shared-regions-of-ordinary-objects) ·
   [Failure export](#failure-export) · [Closed children](#closed-children) ·
   [The corpus's transactions](#the-corpuss-transactions) ·
   [The provisional-attempts view](#the-provisional-attempts-view) ·
   [Broader Level 0's release](#broader-level-0s-release) ·
   [The stage-5 and stage-6 gates](#the-stage-5-and-stage-6-gates)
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
                  (integers, fractions, scaled decimals, floats; §1.8.4)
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

Dependencies point downward. Two traits break the cycles the runtime would otherwise have:

- `Quiescer`: authority asks the scheduler for a safepoint handshake.
- `Roots`: the heap asks every holder of references to enumerate them for GC, told which visit of
  the collection's stop it is — once in a copy, twice in a sliding compaction's (to mark, then to
  rewrite) — and given the same oops in the same order each time (ADR-034 A.5; WS-RC0).

How the interpreter and authority treat a store or a conflict inside a transaction is decided by
mode-specialised dispatch ([part 3](#attempt-modes)), not by a trait: the `TxPolicy` trait an
earlier layer map named was never built (ADR-019).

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
- **Growth, weakness and flush** (ADR-036 A.4; WS-K80, D185). The region reserves its limit's
  address space (`--jit-code-limit`, 1 GiB by default) and starts with 64 MiB usable. Once its
  size, its table or its sites are full, it compiles nothing more and its code runs on, what it
  does not hold interpreted. Further activations of the methods it refused (not the first: a doit
  run once shows nothing), and compilations of methods a payback flush took, are misses. The full
  region decides in a world stop with the census of its code — at its fill, when its misses reach
  an eighth of the compilations since its last flush, and again after a step a byte while it
  waits: at least half of its code dead (the table holds its methods weakly, in the world's weak
  array, and the collector lets dead ones go), it is flushed at once; otherwise, below its limit
  with its misses at their share (not where its inline caches' sites filled it), it doubles,
  nothing moving, its pages kept after a later flush; otherwise it waits until the
  workers' steps since the last flush reach 16 a byte of its code (the payback rule) and is
  flushed whole. At the limit a working set past it, called in a cycle, compiles once in every
  payback period instead of at every pass. Under the exit stress, and with the fixed size of the
  test knob `MANYTALK_JIT_CODE_BUDGET`, the region never grows; under the stress it is flushed at
  once.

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

See: ADR-036 C.3, B.7; WS-J2a.

- The code region is one section backed by the paging file and mapped twice, writable and
  executable, after the test of the process's Arbitrary Code Guard. Since WS-K80 the section is
  reserved at the limit's size and committed as the region grows (`VirtualAlloc` on both views),
  so that its commit charge is the region's size; the limit stays below 4 GiB there (the unwind
  table's 32-bit offsets). Run on Windows since WS-K80W: a page committed through one view is
  committed in the other, and a growth is charged to the system's commit charge by its size, not
  to the process's private bytes.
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
| H0 6 | REMOTE | a stand-in of a remote object (branch TESSERA; ADR-T01 D.1, the decision T10; runtime layout version 11): the remote object's class in CLASS_INDEX, identity branch, `Bytes` of 24 — the OID and the timeline —, tag 1; set by `standInNew` alone, refused by the loader on any other shape |
| H0 7 | reserved | for transaction and Level 0 barriers; unused (see below) |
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
- **Bit 7** stays unused: an attempt's allocations, a transaction's or a speculative attempt's,
  are told apart by its chunk ranges instead (ADR-022 M.2). Bit 6, reserved for the same barriers
  on `main`, marks a stand-in on the branch TESSERA (`REMOTE`, below).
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
  [part 4](#weak-references)). An ephemeron is never a value's and never reference-free.
- **The ASCII kind** marks a completed byte value whose bytes are all ASCII (ADR-021 E.4 b).
  Only completion writes it, in one pass over the bytes (`SharedHeap::complete_value`; ADR-015
  §5.1). Every reader of the format reads it as `Bytes` — the collector, the image, the barrier,
  the boundary, equality, hashing and `==` — so that only `Header0::ascii` tells it apart.
- **Decoding.** The runtime decodes its heap's headers from the kind's low five bits
  (`Header0::live_format`), the formats' own code. The loader validates every kind exactly
  (`Header0::format`).

### Strings

**Stand-ins** (branch TESSERA; ADR-T01 B.1, D.1–D.4; runtime layout version 11). `Object` has a
third root, `RemoteObject` (well-known class 76), whose residents are identity objects of their
home's region; outside its home a remote object is a stand-in, an object with H0's `REMOTE` whose
body is its own 24 bytes, the OID and the big-endian timeline (`mt_core::layout::stand_in`), whose
identity hash is the OID's last four bytes modulo 2^30 and whose tag is 1. A send to it reads H0
once, for the class and the bit: its selector is looked up in `RemoteStandIn`'s own method
dictionary (well-known class 77) without a superclass walk, and a miss is sent to the stand-in's
class as `remoteForward:arguments:to:` — no `Message`, no `doesNotUnderstand:` (`mt_interp`'s
`send_at`); any other receiver pays one bit test. Two stand-ins with equal bodies are `==`
(`identityEqual`, `mt_values::stand_ins_identical`), and the boundary engine admits a stand-in
without a walk, as an `ActorReference`.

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
  call, as thin LTO would have it; since the administrator's decision D187 the release profile
  builds with thin LTO as well (ADR-027's amendment "Thin LTO measured again (D187)").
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

- The frozen code region (`--gc-frozen-code on`; [part 4](#the-frozen-code-region)) rests on this
  rule: it has no store barrier, and a store into it would leave a slot outside its outward list.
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
  compiler compiles without the guarded branch, and true for the `Speculative` mode's access
  (WS-L1.1). That access reaches only what any process reads plainly — completed values, read-only
  identity objects, sealed bindings (ADR-015 §1) — and the attempt's own allocations, tracking
  nothing.
- **The chain's mode** (`Mode::CHAIN`) is the one `run_level0` dispatches to. Its access is the
  transactions' `AttemptAccess` over the chain's record: an owned store logged and a shared one
  buffered ([part 7](#7-level-0)).

## 4. Processes, scheduler, ledger

A `Process` is a logical process with a heap-allocated continuation; workers run processes in
quanta, stop at safepoints for collections and quiescence, and hand processes over only through
synchronizing hand-overs. One shared heap with a stop-the-world, parallel, moving collector serves
every worker. The admission ledger reserves every record before acceptance, so settlement never
allocates. On these rest the facilities: futures and tasks, actors, structured operations with
their leases, and families of closed children inside transactions.
[ADR-003](adr/ADR-003-process-scheduler-ledger.md) governs processes, the scheduler and the
ledger, with ADR-011 (M2's interfaces), ADR-017 (actors), ADR-018 (structured execution), ADR-020
(families), ADR-023 (weak references) and ADR-032, ADR-033 and ADR-034 (the collector).

### Processes

A `Process` is a runtime-protected identity object with:

- state, continuation, dynamic bindings, process-local storage;
- cancellation state (`requested`, `reason`, `mask_depth`);
- pool, base priority, trace;
- authority context, ledger link and transaction slot.

**The continuation** is a heap-allocated segmented logical stack of frames `{method, pc, receiver,
temps, operands, home, epoch, marker}`. The interpreter is a flat loop, and no native frame lives
across a logical suspension point. A step reads its frame's bytecodes at the place its worker last
located them, valid until the next round of the handshake, and decodes the instruction inline
(WS-T0; ADR-005's amendment). `thisContext` is a lazy `ContextRef`.

**Migration** hands the `Process` to another worker; **helping** runs another process's
continuation with that process's authority.

**Cancellation** requests are set by capability holders and delivered only at `park()`, explicit
checks and safepoint polls when `mask_depth == 0`. Only the runtime masks, during continuation
establishment, publication, authority return and settlement.

### The scheduler

The scheduler runs N workers (default cores − 1) over per-worker deques and a global injection
queue, with stealing filtered by pool eligibility and three priority bands under weighted
round-robin. A per-worker `attention` word, polled at sends and backward branches, stops the worker
at a safepoint for a collection, a quiescence or a stop. `--reference` replaces this with one
deterministic seedable worker and named checkpoints (ADR-011 A.2 and its implementation notes).

#### Executors and workers

- **`--reference`** stays the default.
- **`--parallel`/`--workers N`** select the parallel executor, and with it the JIT, on by default
  (ADR-036 F; WS-J5a; `--jit off` the opt-out).
- **On Windows** the default is one processor group's processors less one, and Windows places the
  workers at every count (D123; `session::WORKER_DEFAULT`; ADR-024's section "Windows' processor
  groups for the workers"; WS-N5). Only the measuring build `worker-groups` gives each worker a
  whole group, the groups' shares proportional to their processors
  (`mt_platform::WorkerPlacement`).
- **The deques** are mutex-protected band queues. Chase–Lev waits for a measurement that shows the
  lock: at M2's exit the queue locks took about 1 % of the samples.

#### The levers for short futures

See: ADR-011, "Implementation notes (M2 exit)".

- **Batch stealing.** A thief takes the front half of a victim's deque in one steal.
- **Spawning into idle workers.** A spawn goes into a polling idle worker's deque, or into the
  pool's injection queue.
- **Idle workers.** An idle worker polls for a few tens of µs, then sleeps on its own thread until
  a push wakes it, one worker per push.
- **Global locks.** The slot table is sharded, the ledger's child records live in 16 shards with
  atomic admission, and no shared lock remains on the allocation fast path.
- **Base priority.** `Task priority:` changes a child's band wherever the child is, and children
  inherit their creator's band (§6.2, §8.11.6).
- **Pools.** `--secondary-pool N` adds a second pool with workers of its own, which a task reaches
  by `Task execute:on: #secondary` (§6.6).

#### Clocks, deadlocks and parked targets

- **Sleeps** end on the scheduler's clock (`mt_sched::Clock`; ADR-011 notes "WS-K3"). The parallel
  executor's clock is the monotonic one. The reference executor's is a virtual clock under
  `manytalk test` and the boot phase: it jumps to the earliest deadline once nothing is runnable and
  no service operation is pending, so a test's sleeps replay with its seed. Under `manytalk run` and
  `manytalk serve` it is the monotonic clock, and its idle wait ends at the earliest deadline.
- **Deadlocks** are reported only while no service operation is pending. An operation stays pending
  until its completion, handed over on a thread of the blocking-service pool (§27.1), has queued
  its process (`Scheduler::service_completed`; ADR-011 notes "WS-K4"). Only the operations a
  process parks on are handed over: a synchronous one, which its worker waits for itself, bypasses
  the pool's waker (ADR-011 notes "WS-K6").
- **Cancelling a parked target** is a wake, not the attention word. A target parked at a
  checkpoint — held there under a script, or in `Checkpoint await:` — leaves the hold list or the
  awaiters where the cancellation is delivered, before its `ensure:` blocks run
  (`Scheduler::withdraw_checkpoint_waits`; ADR-011's fix notes "WS-K29"); its arrival stays
  recorded.
- **A held join.** A join held at `#scopeJoinParked` whose step goes on without arriving there again
  — the owner's cancellation accepted, the scope settled — leaves the list too; a scope's join that
  any other wake reaches parks at the hold again.
- **Events** (slice WS-K89; ADR-011's amendment). Every process slot counts the signals its
  process was sent (`Scheduler::signal_event`): a publication into a shared cell it watches
  (`mt_authority::watch`, keyed by the storage's identity hash, signalled after the value is
  visible — ADR-019's note: one store function, one announcement; a store into a storage nobody
  watches pays one load of its `STATE` word, whose `WATCHED` bit marks a watched one), a
  settlement it watches
  (`wake_all` raises each waiter's count), its host's input. `processAwaitEvent` parks on a sleep
  until the count moves or the deadline passes, comparing the count its caller read before it
  looked at its inputs, so that a process with many inputs waits without polling and loses no
  signal to a park in between.

#### Hand-overs, shared state and code modification

- **Hand-overs.** Owned words are plain relaxed atomics with no fence (ADR-015). Every movement of a
  process or of authority between workers is a synchronizing hand-over: the scheduler's slot and
  queue mutexes, the round's acknowledge and release, the ledger's locks, the service queue.
  ADR-011's slice-2 notes list each with its ordering.
- **Shared state.** State every worker must see lives in the session's `World` (code epoch,
  outcomes, fault scope) and in `SharedTables` (`RwLock<AuthorityTables>`). Facility handles are
  published with release/acquire ordering: settlement writes `STATE` last, and observers read it
  first.
- **The symbol table** is read and changed under the heap's symbol lock
  (`SharedHeap::symbols_lock`), which the interpreter's interning and the live compiler's share; a
  full table grows by a copy made and installed in one critical section. It is weak: every copy, a
  collection's and an image load's, drops a Symbol nothing else reaches and compacts the table in
  its order (ADR-023 D.3; WS-W2.3).
- **Code modification.** The code-modification world stop (ADR-015 H7) covers method installation
  and removal, `Smalltalk at:put:`, the publication of a value class declared at run time (its
  superclass's `SUBCLASSES` and the class table) and the sealing of bindings.

### The shared heap

One `SharedHeap` serves every worker. Its collector is one stop-the-world collector whose copy the
stopped workers and the heap's copy threads run together (D93; ADR-032, decided by D94; WS-R1P.1;
ManyTalk 0.4), under ADR-032 E's heap rule and ceiling (WS-R1P.3). Sliding compaction (ADR-034;
WS-RC0 to WS-RC4; ManyTalk 0.5, F.3) and the frozen code region (ADR-033 stage C; D135, D136;
WS-FC1 onwards; ManyTalk 0.6, H.3) are built and on by default; both came before the JIT's design
round (D99, D102; the engine plan's rows RZ and RC).

**Designed, not built** (the collector work stream R): a concurrent collector (ADR-030, parked by
D84) — a non-moving one with a level one in an execution context and a global, partial level two,
recycling garbage in place, the forced collection the only stop — and its alternative, concurrent
marking (ADR-030A, parked by D93). Zoning by age and by provenance (ADR-033) is Proposed, its
prototypes read on a branch that never merges; only its stage C, the frozen code region, is built.

#### Semispaces, handles and the store site

- **Semispaces.** Two semispaces of atomic words are reserved at their maximum size, so a word never
  moves and every access is a single-word atomic (§3.2). Their virtual bases lie `SPACE_STRIDE`,
  4 TiB, apart (ADR-032 E.9; WS-R1P.3), and a session's heap reserves its ceiling per semispace
  ([below](#the-heap-rule-and-the-ceiling)); a refused reservation is answered, never an abort.
- **Mappings on macOS and Linux.** Each semispace is a fresh anonymous mapping
  (`mt_platform::Mapping`: `mmap` and `munmap`; D130; WS-K30), backed as its pages are touched and
  returned whole when the heap is dropped, so that a heap made after another pays the first touch
  of what it touches alone. The loader's from-space, which the image is decoded into and copied from
  once, is one too; the heap's other blocks (the class table among them) stay the allocator's.
- **On Windows** the semispaces are the reservation of [part 1](#the-heap-on-windows).
- **Shared cells and region 0** (`var` class variables, class-side cells, region-0 objects) run the
  versioned protocol over their orecs, every access of it SeqCst (§3.3; ADR-019 D.2; WS-T2.2 for
  region 0; [part 5](#shared-locations)).
- **Worker handles.** Each worker holds a `Heap` handle with its own TLAB, attempt chunks,
  identity-hash stream and ID block.

**The store site** (ADR-033 B; D101; WS-Z0). Every store of an oop slot passes one function,
`SharedHeap::store_site`, which the three physical stores call — `set_slot`, `set_slot_seqcst` and
a `compare_exchange_slot` that takes — and through them the interpreter's, the primitives', the
shared protocol's, a commit's and a rollback's stores. It is the contract that a young zone's check
and a concurrent marker's half would fill and that the JIT takes (B.9). It ships as a no-op: its
body is behind features no shipped build enables (the census's store hook, and `barrier-verify`,
the test in `scripts/check.sh` that no store bypasses it), so the shipped machine code is the same
as without it.

#### Collection rounds

An allocation that finds the space above the threshold leads a round of the safepoint handshake
(`mt_heap::handshake`):

1. the leader sets every other worker's attention word;
2. it waits until each slot is `PARKED`, or takes an `IDLE` slot to `HELD`;
3. it copies the live graph, tracing the roots the parked workers *lent* in place;
4. it releases the round.

- **The tag census.** The copy also takes the tag census the heap's collection hooks ask for
  (`mt_heap::CollectionHooks`: every survivor's tag noted where the copy reads its header, the
  authority tables reading the bitmap before the release; ADR-022 J row 5; WS-A12.3;
  [part 3](#the-authority-tables-and-the-tag-budget)).
- **Waiting.** Every wait of a round spins 256 looks and then yields its thread between looks,
  never sleeping, so a worker the system has descheduled gets a core back (ADR-011 amendment at
  M4's close).
- **Other rounds.** Authority quiescence is the same round without a copy. A code modification
  (§28.3) rewrites its method dictionary or the globals table inside such a round, a *world stop*
  (ADR-015 H7).

#### The parallel copy

The copy is `mt_heap`'s `gc_par` (ADR-032 A to C; D94; WS-R1P.1). The leader offers a collection's
seats — k − 1 for k copying threads, chosen per collection by the count-up
([below](#the-count-up); WS-R1P.4) — through the heap's job slot:

- **Seats.** The stopped workers take them first, a parked one from its safepoint's spin and a held
  idle one from its managed wait, whose thread the leader unparks. Then come the heap's **copy
  threads**, parked between collections and woken by the leader before it waits for the workers to
  park. The count-up makes them at the session's start, or `--gc-threads` after the round of the
  first collection past 32 MiB live.
- **No waiting for seats.** The copy never waits for a seat, so under the reference executor, whose
  only worker leads, the copy threads are its helpers.
- **Work.** Threads claim objects by a compare-and-swap of their header, scan from private stacks,
  hand work to idle threads through donation deques, and end each scan phase on one busy count. An
  attempt label's open chunk is shared by the threads, so its ranges stay as few as the serial
  copy's.
- **Only the stops change.** Allocation, stores and the safepoint poll are as without it (A.1).
- **Where collections fall.** The threshold, the TLAB size and `RuntimeDiagnostics collections`'
  `lastLiveWords` read the words the copy counted, not the to-space's top with its chunk tails, so
  a collection falls at the same word of a program at any thread count (C.3).

**One-thread copies.** An image's save and its load copy at one thread, the same code with no
helper, so a heap and its restored image lay their objects out alike.

**Serial copies under Level 0.** Under the reference executor with a Level 0 form every copy runs at
one thread, so that a seed repeats: a copy's layout reaches Level 0's decisions
(`HeapConfig::serial_copies`; ADR-032 question 2's scope as amended on 2026-11-12). A run-time
change of the copy threads is refused there (`SettingRefused::SerialCopies`), while a compaction
takes the collection's threads, its layout being its one-thread layout at any count (ADR-034 A.8,
question 7). The method cache, which Level 0's candidacy reads, chooses a set by the selector's
identity hash, two ways a set, so which entries it holds does not depend on where objects lie
(ADR-026 B.5 as amended, D153).

**Oracles and verifiers:**

- the serial copy, `Copier`, stays in the tests as the oracle the copy is checked against and is
  not shipped; Windows' reservation arm runs the same parallel copy, each copying thread reading the
  to-space through a view of its own (ADR-032 F item 4; WS-R1P.2);
- the tests and the never-shipped build `heap-verify` run a heap verifier after every collection
  (WS-RC0);
- they hold the layout oracle of sliding compaction (ADR-034 E.4; `mt_heap::slide_oracle`): a
  serial compaction in place, the roots visited twice in its stop and the two visits' records
  compared, the survivors slid down in address order, whose heap ADR-034's parallel compaction must
  equal.

#### Sliding compaction

Under `--gc-compact always` every full and requested collection compacts the active semispace in
place, in the copy's round and on its job, its stopped workers and copy threads helping (ADR-034 A,
B.1; WS-RC1; `mt_heap::compact`):

1. **a parallel mark** into a bitmap of live words: an object claimed by an atomic or of its first
   word's bit, a deferred ephemeron key's header settled at its claim, bounded marking stacks with
   a rescan after an overflow;
2. **a summary** that gives each region of 2 048 words its destination by a prefix sum and each
   block of 64 its offset, so that new(A) is three loads and a popcount, with no forwarding word;
3. **the roots visited twice** in the stop — to mark, then to rewrite — their records compared in
   every build;
4. **the slide**: the regions slid in the order their waits allow, each object's references
   rewritten as it moves; the dense prefix below the first dead word moves nothing.

The survivors lie from the base in address order with no gap, the layout oracle's at any thread
count, and the collections fall where the copy's fall. The side tables, 2.2 % of the semispace, are
made at the first compaction. An image's save copies.

**Shadow slides** bound the chains of those waits (ADR-034 A.4 as amended; D132; WS-RC6):

- **The plan**, one sweep, makes a region whose chain would pass 256 regions a shadow where its
  write range fits two regions.
- **The shadow pool** holds a buffer of two regions for each copy thread the heap may run with (the
  start's count or the machine's most for a run-time setting, whichever is more), at most a 128th
  of its memory, made and counted with the side tables.
- **Sliding a shadow.** A thread with no other work takes a shadow, lowest first, with a buffer of
  the pool, slides it into the buffer waiting for none, and once its own waits are done copies it
  back and returns the buffer. A shadow whose waits end first slides in place.
- **Bounds.** The cap bounds the plan's chains; the pool's buffer a thread bounds the run's, about
  n ÷ T + 256 regions for n regions slid at T threads, where too few buffers would leave about
  n ÷ (B + 1). A heap that slides nearly whole does not wait in one chain, and the layout is
  unchanged. Regions of objects larger than two regions are never shadowed and still chain.

#### When the heap compacts

See: ADR-034 B, C; WS-RC2.

| `--gc-compact` | Behaviour |
|---|---|
| `auto` (the default) | compacts the full collections whose copy would not fit under the ceiling |
| `never` | keeps the copy under half the ceiling |
| `always` | compacts every full collection under C′ |

- **`--gc-compact auto`'s test** is B.2's, at the collection's start, in touched pages: the active
  semispace's, the larger of the idle one's and the carved words with the copy's tails, and the side
  tables'.
- **C′** is the ceiling less the side tables, about 0.978 of it. The threshold under `auto` is
  bounded by C′ from the start (D116; WS-RC2d), so that a heap whose live words pass about a
  quarter of the ceiling compacts at E's floor of twice them instead of collecting more often.
- **Copying, switching, returning.** A heap copies while its threshold stays within the copying
  bound (half the ceiling less the chunks' tails, an open label's chunk among them), its pages
  ADR-032's. The pause that places E's threshold, or the live words and the leading request, past
  it **switches** the heap's pages: the idle semispace's are given back in every pause while the
  heap compacts, the side tables kept. A full collection that copies with E's threshold and its
  request back within the copying bound **returns**.
- **Side tables.** They are given back on the return and whenever a collection leaves the heap
  copying. Where they are refused, the collection copies within its reservation, its round at the
  copying bound.

**On request and at run time:**

- `RuntimeDiagnostics collectGarbageCompacting` compacts on request and gives the idle semispace's
  pages, the active one's above the threshold and the side tables' back;
  `RuntimeDiagnostics compactions` reports the compactions (B.4).
- The setting and the copy threads' count change while the session runs
  (`RuntimeDiagnostics compactionSetting:` and `copyThreads:`, the web tools' System reporter;
  WS-E10.2). Each is kept in force beside the heap rule, changed inside a world stop and read by
  the next collection from its start (`mt_heap::WorldStop::set_compaction`, `set_copy_threads`;
  ADR-034 B.1 and ADR-032 B, D.4 as amended).

#### The frozen code region

Under `--gc-frozen-code on` (or `MANYTALK_GC_FROZEN_CODE=on`; on by default since WS-FC4) a
session's load lays the code out in a region no collection touches (ADR-033 stage C, G.1 to G.8, H;
D133, D135, D136; WS-FC1; `mt_heap::frozen`):

- **Selection.** The load runs G.1's rule over the saved words: every compiled method and block,
  their inner objects and read-only literals that are no binding, every Symbol, `nil`, `true`,
  `false` and every completed value — about 13 MiB of the kernel image's 13.9, 94.8 %.
- **Placement.** It lays the selection out at `base + 2·SPACE_STRIDE`, a mapping of exactly its
  words (`mt_platform::Mapping`) filled once, each selected object's from-space header forwarding
  there, so that the load's copy answers it at its region address.
- **Untouched.** No collection copies, marks or traces the region, requested ones and compactions
  included. Wherever the collector meets a reference it first asks whether it lies in the region's
  stride (`space::in_region_range`, a precise range) and leaves it as it is.
- **Alignment.** The stride is found by masking a semispace's base down to `2·SPACE_STRIDE`, so a
  heap that forms the region has its base aligned so, as the default base is, and no heap's
  semispace reaches past that boundary (both asserted; the review of WS-FC1, m1).

**The outward list.** The region's slots that refer out of it — the methods' `CLASS` slots and the
bindings, about 19 500 on the kernel image — form the outward list, made at the load and roots of
every collection. The copy forwards them and stores the new address back (the collector's own
store, inside the stop); the compaction marks and rewrites them.

- **Reachability.** A referent or key in the region counts as reached, a Symbol in it is kept, and
  its objects' `IdTable` entries are carried over unchanged.
- **No barrier.** Nothing else stores into it (G.4; [part 3](#the-rule-for-future-writers)), so
  it needs no barrier and the list changes only at a re-form.
- **`locate`** masks four spaces (`SharedHeap` declared `repr(C)` so that `active` stays within an
  acquire load's reach), and the count-up's scratch heap lies four strides up, whether a session
  forms the region or not.
- **The heap rule's floor** counts the region's words with the live ones, so that collections fall
  where they fall without it. A ceiling and a fixed heap count them once, B.2's test and `never`'s
  twice-live check on the ceiling less them, as they stand (G.2).

**Garbage in the region.** Code compiled after the load lives in the ordinary heap until a re-form
folds it in. A replaced method stays in the region as floating garbage, bounded by the region's
words (G.6). **What only dead region code names** — a removed global's value, a class no table
names — stays reached through the outward list until a re-form or the next load (the review's m3;
read as none on G.6's workloads).

#### The re-form

`RuntimeDiagnostics collectCodeGarbage` asks for a re-form, and a collection under a ceiling tries
one where an estimate of the region's garbage — the words of the region's methods replaced or
removed at an install since — covers the copy's shortfall in B.2's test (G.7, H.9; D136; WS-FC3;
`mt_heap::reform`). It runs in one stop before the collection's copy:

1. **a full mark** from the roots at the collection's threads (the leader and the helpers that take
   the seats of the heap's job slot), the region traced and the outward list no root, every object
   that holds oops traced strongly but the symbol table's array, so that the mark is a superset of
   what the copy reaches;
2. **the fold-in's selection**: G.1's rule run from the methods the class table's method
   dictionaries hold over the marked semispace (never a binding, an object of a tag above 1 or an
   open attempt's), what fits the reservation;
3. **the region's slide** by ADR-034 A.3's formula over its range (64-word blocks, a dense prefix)
   in A.4's one-thread order;
4. **the selection copied** above the slid top, its semispace headers forwarding there;
5. **the copy**, its `fwd`, batched claims, weak pass and symbol table mapping every reference into
   the region through the slide (`Region::map`, held for that copy alone), its roots the new
   region's slots that refer out of it;
6. **after it**: the `IdTable`'s region entries at their new keys, the outward list remade, the
   floor and the bounds on the region's new words, the pages above its new top given back.

- **Declining.** Under a ceiling the copy must pass B.2's test with the region's garbage counted,
  else the re-form is declined and the collection runs as it would have.
- **Size.** The region is reserved at four times its load's words, at least 64 MiB of address
  space; a fold-in past it folds what fits.
- **Saving.** A heap with the region does not save (`ImageError::FrozenRegion`, G.5): only
  `manytalk build` saves, from a heap no load gave a region, and a running image's save, which
  would thaw it, is M10's.
- **Diagnostics.** `RuntimeDiagnostics frozenCode` reads the region (`{ setting. words. objects.
  outwardSlots. formMillis. loadMillis. reforms. declined. reclaimedWords. foldedWords. lastReform
  }`: the region's own cost at the load, the whole load's time, the re-forms); `collections`, `heap`
  and `compactions` count the semispaces alone.
- **On Windows** the region is a reservation of its own on the reservation arm, committed up to its
  words as the load and each re-form's fold fill it and given back above a re-form's new top, its
  commit counted once in the heap's commit charge under the ceiling (ADR-024 B.6, ADR-034 C.6;
  D124, D125; WS-FC2).

**Builds and gates** (G.8, H.9):

- the measuring build `frozen-knobs` reports the region (`MANYTALK_FROZEN_REPORT`; the floor's
  alternative read on the semispace's own L retired by D138) and re-forms every n-th collection for
  the checks (`MANYTALK_FROZEN_REFORM`);
- the test build `frozen-verify` runs its verifier — a write guard in every physical store, the
  region against its load's or its last re-form's snapshot, the outward list's exactness, the
  symbol table's count — and seeded defects of the region and of the re-form; since WS-K87 its
  bitmaps are kept with the snapshot, and both verifiers' scans are spread over the collection's
  threads through the heap's job slot (the stopped workers and the woken copy threads);
- as a gate (WS-FC4), `scripts/check.sh`'s verifying binary runs the image suite under GC stress
  with the region formed, and the release gate's step 1d at the machine's counts;
- the serial oracles know the region: `Copier` (`copier-oracle`) and the layout oracle
  (`MANYTALK_SLIDE_ORACLE`) leave it in place and take its outward list among the roots, and after a
  re-form `Copier` maps its references through the slide as the parallel copy does, so the release
  gate's aligned comparisons and determinism tests run at both settings.

#### The heap rule and the ceiling

Each collection places the next as a budget B above the copy's top, read from its own readings,
nothing counted on the allocation path (ADR-032 E, F item 3; D92, D94; WS-R1P.3; `mt_heap::rule`):

- **The budget.** The full collections' allocation rate (the words carved over the mutators' time,
  the mean of three intervals) and every collection's pause per live word (the median of three)
  give the budget that keeps the pauses at 2.5 % of the time. It is at least the floor of twice the
  live words and the initial threshold, and at most the threshold's bound. A smaller budget waits
  for four quiet intervals and halves at most. Requested collections never grow it.
- **Time.** Under the reference executor time is counts — the steps the executor adds once a
  quantum, κ = 0.11 steps per copied word for the pause — so its collection points repeat per seed
  at any copy-thread count. The parallel executor's rule reads the wall clock.
- **The ceiling** is the heap's memory over both semispaces, a quarter of physical memory by
  default (`--heap-limit` sets it, above the quarter or below). Each semispace reserves the
  ceiling. The threshold's bound is half of it under `--gc-compact never` and C′ under `auto` and
  `always` (ADR-034 B.1, B.3, C.1; D116), the pause per live word read per method (C.2).
- **Out of memory.** At the bound, a request that still does not fit after a collection is out of
  memory, counted from the copy's top.
- **A fixed heap.** `--heap-fixed` holds the heap at a size instead, the rule inert, for runs whose
  collection points must not depend on it.

- **The idle trigger** (ADR-032 E.10; D189; WS-K92). Beside the rule, one collection when the
  image has been quiet for T (0.5 s): no worker stepping a process, no runnable process, no request
  in progress (the host's count; under `manytalk mcp` the supervisor's word), no pending actor turn.
  It runs when the words allocated since the last collection reach half the budget, or a tenth of
  the live words where a pause of 10 ms or more is predicted, and the predicted pause (the live
  words times the idle collections' pause per word, or the fastest recent collection's where that
  is less; before the first idle collection an idle copy's default per copy thread) fits within
  100 ms, once a quiet gap; after 180 s quiet since the last gap that followed allocation or a
  request, a requested compaction gives a large idle semispace back. `RuntimeDiagnostics
  idleTrigger` answers its counts. The scheduler keeps the quiet (a worker busy from
  a decision that found work to one that found none, read with one load a decision), and the idle
  worker that claims a gap leads an ordinary stop, a requested collection to the rule. On by
  default under `serve` and `mcp` (`--gc-idle`), off under `run`, `test` and `verify --fixpoint`.

**Touching ahead and giving back:**

- Between rounds copy thread 0 touches the idle semispace ahead of the copy that will fill it — up
  to the live words, their growth since the last collection and the copy's tails, no growth
  expected after a requested collection (F item 3 as amended by D138; WS-FC6) — and gives its
  pages back after a shrink (`madvise`, Windows' decommit). A collection's leader cancels and joins
  that work before it opens the round.
- While the heap compacts nothing is touched ahead of the idle semispace; the side tables are
  touched ahead instead. A shrink's give-back runs inside the pause, as it does in every pause of a
  switched heap whose threshold lies within the copying bound, for the return (ADR-034 C.5; D113).
- On the return, after a requested compaction and after any collection that leaves the heap
  copying, the side tables' pages are given back and the tables kept, so that the next compaction
  pays the first touch of its share alone (WS-RC2c). That holds on macOS and Linux, and on Windows'
  reservation arm, whose tables are reservations of their own committed ahead of the mark and
  decommitted (WS-RC3); elsewhere they are freed.

#### The count-up

At every start of `run`, `test`, `serve` and `verify --fixpoint`, before the image loads, the
session counts its copy threads up on a scratch heap of its own (`mt_heap::count_up`), copied by the
shipped copy (ADR-032 D.3 to D.6; D95; WS-R1P.4):

1. a doubling sweep from 64 KiB to 4 MiB at one and at two threads finds V₀, the smallest copy two
   threads do faster than one;
2. a copy beyond the largest cache the machine reports (`Topology::cache_bytes` and a quarter more,
   at least V₀), so that the knee reflects memory rather than cache, runs at 2, 4, 8 threads and on
   to the cores less one;
3. it stops at the first step that gains less than 5 %, the knee, within a budget of 100 ms looked
   at before each step (D97; the start waits for it, D96).

- **Footprint.** On Linux the scratch heap alone is advised for huge pages
  (`madvise(MADV_HUGEPAGE)`), which cuts its first touches. Its footprint stays under the session's
  own heap ceiling and its copy at most 256 MiB.
- **Fallback.** Where the copy beyond the cache does not fit, or the count-up cannot count (one
  core, a refused scratch heap, the budget spent before the knee's first step), the knee is D.6's
  count, placed `spread`.
- **Placement.** Each step creates its copy threads, placed as `--gc-placement` says: `compact`
  with the count-up, a slice's cores, then the next slice's, by affinity on Linux and Windows and by
  the QoS class on macOS; on both around the start thread's processor, whose core no copy thread
  takes. Those of the knee stay and are lent to the session's heap (`CopyPool`).
- **Per collection.** Each collection copies with one thread below V₀ of the last live words L and
  with min(knee, ⌊L ÷ V₀⌋) above it. L is an exact count, so the count follows the program and
  moves no collection point.
- **No memory.** Nothing is kept between starts. `--gc-threads` replaces the count-up, and the
  reference executor with a Level 0 form copies at one thread without one. Windows' reservation arm
  counts up and places alike (WS-R1P.2).

**When to override it.** `--gc-threads <n>` (or `MANYTALK_GC_THREADS`) sets the count and skips the
count-up:

- **A start on a busy machine** counts up as it finds the machine, and nothing counts again later
  (D107: "a busy machine results in a different tune-in as the machine can well also stay busy. So
  a CLI override would be a better idea to handle this.").
- **Large live heaps** (D108, D109). The knee is read on a copy of some tens of MiB and stopped
  mostly at 8 to 32 on the three machines read, while a churn over 1 GiB live (rung 10) paused far
  less at the cores less one than under the default (WS-P9.1, WS-P9.2; RESULTS.md's sections on the
  collector's build on each machine). So the documents advise `--gc-threads` with the cores less
  one from about half a GiB live: a reading of three machines, not a default.

**The scratch graph and the measuring builds:**

- The scratch graph is trees of small objects with pages of 1 000 slots among their leaves, and a
  share of its words in salt, very small objects of 0 to 3 slots scattered among the pages and
  leaves (`count_up::SALT_PERMILLE`, 0 as shipped; D105, D108; WS-R1P.7, WS-R1P.8). The measuring
  build sets the share at run time with `MANYTALK_COUNT_UP_SALT`.
- A probe that tries the next count up on a session's own full collections stays in the measuring
  build `count-up-knobs` (`MANYTALK_GC_PROBE=1`) and is not shipped (D108, D109; WS-R1P.9): its
  one-collection comparison was flattered by a heap's growth and deflated by a collection's place
  in a loop.

**The observer** compares every full collection over 64 MiB live with the count-up's rate and
reports a mismatch when 4 of the last 8 read past 2.5 times the count-up's prediction
(`count_up::OBSERVER_FACTOR`, set from WS-P9.1's readings; `RuntimeDiagnostics copyThreads`,
`gc-log`). It changes nothing during a run, and a count chosen too low reads as on time to it.

### Weak references

The corpus's weak structures are cleared by the copy itself (ADR-023; WS-W1.1, WS-W2.1, WS-W2.2,
WS-W2.3; runtime layout version 10):

| Structure | Over | Format |
|---|---|---|
| `WeakIdentitySet` | `WeakArray` (`#type : #weak`) | the weak format, kind 4 |
| `WeakIdentityKeyDictionary` | `Ephemeron` (`#type : #ephemeron`) | kind 5 |

The copier records every weak object and ephemeron it moves and leaves their slots. Once the roots
are traced and the scan has drained, it asks the collection's **weak policy** for the treatment of
each one's own H1 tag (ADR-023 B.2; `mt_heap::weak`, the tables' `AuthorityTables::weak_treatment`
behind the hooks' `weak_policy`):

| H1 tag | Treatment |
|---|---|
| the runtime's own tables (tag 0) | allocation-weak |
| region 0, every shared region | strong |
| a process's or an actor's region, while lent or inside an attempt | strong |
| any other process's or actor's region | application-weak |

- **Lent or inside an attempt** means while a grant or a structured operation's default allocation
  lease lends the region, or while its domain is inside a transaction attempt; the processes the
  collection traces report it themselves.
- **Application-weak** clears an identity referent nothing else reaches to `nil`, a value never (a
  store refuses one, decided by the referent's header branch: D47).
- **Strong** forwards the slots as a pointer object's, so the referents live exactly as they would.
- **No access cost.** The policy is computed afresh at every collection, and no access path,
  barrier or cache changes.

**Ephemerons** (D.1). An ephemeron whose key the copy has not reached waits — the first deferral on
a key sets the GC mark of its from-space header and threads the waiters through its H1 — and is
released when the copy reaches the key, each at most once. Those still waiting when the scan drains
are cleared, key and value part together, so a value that reaches its own key keeps nothing alive.
The weak pass then clears the weak slots whose referents did not survive.

**The runtime's own weak structures** (WS-W2.3):

- the symbol table ([above](#hand-overs-shared-state-and-code-modification); D.3);
- the actor table, whose idle, unheld records the ledger names to the copy as **ephemeron roots**:
  each record's reference the key, its behaviour, name, reporter and environment the value part
  (`mt_heap::EphemeronRoots`, settled after the fixpoint). The collection that finds an idle actor
  unreached passes it to `#terminated` and reclaims its record (D.4), and a spawn that finds the
  table full collects once before it refuses.

Nothing is finalized (Companion §1.4). An image's load holds every weak object but tag 0's, and
every ephemeron, strongly (D.6). A heap without weak objects pays no measurable cost for them; the
costs of weak arrays, ephemerons and the symbol table's pass are in ADR-023's notes of slices W2.1,
W2.2 and W2.3.

### The admission ledger

The admission ledger (§27.6) holds slabs of `ChildRecord` (in sixteen shards), `EndpointRecord`,
`LeaseRecord` and `ScopeRecord`, each with its bounded aggregate inline:

- **Growth.** The slabs grow at reservation time, never at acceptance, up to the published
  capacities.
- **Walks.** A live bitmap per slab keeps every walk of a slab's records — the collector's root
  trace among them — to one step per live record and one word read per 64 slots of the slab's peak
  (A15–A16; Foundation §29.1). The actor table's trace and the authority and scheduler tables' maps
  still follow their peaks (ADR-011's note on §29.1).
- **The protocol.** `ledger.reserve(plan)` precedes every compound acceptance; acceptance flips the
  reserved records; settlement walks their intrusive links without allocating.
- **Fault injection.** Every allocation carries an `AllocationClass` (Application, Admission,
  Settlement, Reporting).

### Futures, tasks and transfers

[ADR-011](adr/ADR-011-m2-runtime-interfaces.md) (Accepted 2026-10-18) fixes, in one record, the
interfaces of milestone M2; this document does not restate it:

| Section | Interface |
|---|---|
| A | the reference executor and its arrive-and-hold checkpoints |
| B | the wait protocol: `WaitReason`, `wait_edge`, park as a re-executed send |
| C | facility objects: runtime-protected heap layouts, ledger records that die at settlement |
| D | boundary invocation and validation |
| E | shared storage as versioned cells |
| F | failure publication through the trusted encoder and `Exception cause` |
| G | the ledger skeleton and the fault hook with its operation discriminator |
| H | the corpus classes of `Kernel-Concurrency`, `Kernel-Shared` and `Kernel-Transfer` |

#### Where the interfaces live

- **The shared vocabulary** is in `mt-core`, `mt-process`, `mt-ledger`, `mt-conformance` and the
  corpus skeletons (runtime layout version 2; M2 slice 0).
- **The reference executor** is in `mt-sched` and `mt_interp::executor`, with the ledger records,
  the wait protocol (`Step::Parked`, the `Resend` frame, `run_for`), the checkpoint and schedule
  primitives, the `childCreate` primitive with `Future`/`Task`, and `--seed`/`--seeds` (WS-A). Its
  deviations are listed in ADR-011 "Implementation notes".
- **The corpus protocol of H** (WS-C): `SharedQueue`, `SharedDictionary`, `Generator` over a
  producer task, `TestRunner isolated`, `TransferResult build:` and `Context >> tempNames`.

#### Outcomes, cancellation and escrow

See: ADR-011 C.3–C.4; WS-F2.

- **Failures.** A child's unhandled exception is encoded by the trusted encoder at result assembly,
  reached from the executor through `Interpreter::set_failure_encoder`, since the encoder lives
  above `mt-interp`. `futureValue` delivers it typed or as `IndependentFailure`; it lives in
  `mt-facilities` with `futureException` and `futureAwaitOutcome`.
- **Cancellation.** A cancelled child publishes a `CancellationDescription`. The cancellation
  capability is a bearer handle over the child record.
- **Escrow.** A transfer-mode child's `TransferResult` is published into escrow by a resumable
  settlement that parks at `#escrowPublishBeforeAcceptance`/`#escrowPublished`, and parks there
  again when any wake but the release picks it (WS-K28). It is claimed through `TransferReceiver`
  (`claim_escrow`), abandoned into managed discard (`discard`), or abandoned with its unit
  discarded when the recipient terminates.
- **No allocation.** Settlement proper allocates nothing.

#### Observing a cancelled producer

A process's own cancellation — a request against it, or its enclosing structure's propagation — is
a non-resumable control transfer; observing that some other, independent activity was cancelled is
not (ADR-011 amendment; Foundation §8.8, §9.3 as revised on 2026-10-19; A11):

- `value`, `join` and `claim` on a cancelled producer signal `ProducerCancelled`, an ordinary
  failure carrying the producer's cancellation description, unless the observer's own cancellation
  is pending, which wins.
- Structured joins and cancellation-only settlement keep delivering cancellation as control: a
  structured child is cancelled only through its operation's propagation, so that cancellation is
  the invoker's own.

### Actors

[ADR-017](adr/ADR-017-m3-actors-runtime-interfaces.md) (accepted 2026-10-18) fixes the actor runtime
of milestone M3; WS-A4 built its core.

#### The actor runtime

- **An actor** is a ledger record (the actor table) with a home region in `Domain::Actor`, one
  shareable `ActorReference` object (its identity) and an owner-bound `ActorControl`.
- **Turn authority** is an `actor` field of the turn's `AuthorityContext`, admitted by the slow path
  of the barrier.
- **Messages.** Every accepted message is a child record whose turn process materialises when the
  turn starts, so a queued message has no process and no scheduling decision can start it early
  (§13.1).
- **Acceptance** follows §15.2 under the actor's lock, inside a world stop when transfer envelopes
  move regions into the actor.
- **Mailboxes** reject (`MailboxFull`) or let senders wait with a FIFO hand-off (Companion §3).
- **Requests** answer a `Task`. **Closing** runs the seven steps of §15.7.
- **Diagnostics.** `RuntimeDiagnostics actors` and `waitChains` present known wait edges and cycles
  (§31.1).
- **Persistence.** Idle actors travel in the image as a persisted root under their original region
  tags.

#### Where the actor core lives

- **The vocabulary** (A4.0): `mt_ledger::actors` (the actor table beside the child records),
  `AuthorityContext.actor` with `Principal` in `mt-authority`, `Process.turn`, the actor layouts
  (runtime layout version 3) and the corpus package `Kernel-Actors`.
- **Turns** (A4.1): `mt_interp::actors`, with the actor primitives beside it, registered by
  `mt-facilities`.
- **Diagnostics** (A4.5): `mt_interp::actor_diagnostics`.
- **Persistence** (A4.6): `mt_interp::actor_persistence`.

**How they work:**

- **Turns.** A message accepted while its actor is idle starts at once in its sender's primitive
  (`start_turn`). A turn's settlement ends with `finish_turn` on the settling worker, which reports
  a failed one-way turn and starts the next queued message there.
- **Wait chains** are computed from `Scheduler::wait_edges` and the ledger without allocating:
  inside a world stop for `RuntimeDiagnostics waitChains`, inside the executor's quiescence for the
  deadlock report, which names actor cycles.
- **Persistence.** The build drains the boot phase and saves the actor table and the authority marks
  as persisted roots 1 and 2. Opening the image retires every saved region id and tag except the
  actor regions' tags, which are restored.

#### Freeing actor records

An actor's record counts its holds: every accepted message until its child record has settled and
its turn's process is gone, and every endpoint naming the actor (ADR-017 amendment, D17; M4 slice
0).

- **Reclaiming.** The release of the last hold of a terminated actor reclaims the record
  (`Ledger::release_actor`: the executor after a turn, the paths that settle a message without a
  turn, the closer of an actor that terminated at once).
- **Generations.** The actor table is a vector of slots with generations; a reclaimed slot is reused
  under the next generation. An `ActorId` is a slot and a generation, carried whole by references
  and controls (packed like a child index), `Domain::Actor`, turn contexts and principals.
- **Stale ids** name nobody: every lookup compares the generation, a reclaimed actor's reference
  reads as terminated, and its regions keep its id, which no later turn holds.
- **Bounds and counts.** `--ledger-actors` bounds the actors that exist at once;
  `RuntimeDiagnostics actors` lists them and `actorCounts` counts the reclaimed ones.
- **Images** (runtime layout version 4) carry the idle accepting actors at their ids and, per slot,
  the generation its next actor takes, so a saved reference to a terminated or reclaimed actor
  restores terminated.
- **Unreachable idle actors** are reclaimed by the collection that finds them so, the record traced
  as an ephemeron root with its reference the key ([Weak references](#weak-references); ADR-023 D.4;
  WS-W2.3). The test runner therefore does not close idle actors (D47).

#### System services and the web listener as actors

The boot phase spawns the `Transcript` service (`TranscriptService`) and the
`SystemChangeNotifier`, binds their references to sealed class variables (`TranscriptStream`'s and
`SystemChangeNotifier`'s `Service`), and the build saves them idle (ADR-017 J, ADR-014 §5; WS-E4).

**The Transcript service:**

- `Transcript show:` is a one-way message. The service's turns write the host device
  (`transcriptWrite`) and offer each piece to their subscribers — actor references and
  `SharedQueue`s, never blocks (`ServiceSubscribers`) — so output is asynchronous and ordered per
  sender.
- `Transcript flush` is a request. The CLI drains the service before it reads the device
  (`Session::drain_transcript`: `run` before the result, `test` after every test).
- The service keeps a bounded buffer of recent output (`contents`, `TranscriptService bufferLimit`
  characters) in an `OrderedCollection` used as a queue, whose Array stays within four times its
  largest size (WS-K2).
- It is the default reporter of actor failures (`Actor defaultReporter`).
- Under `serve`, the host's `report_unhandled` queues each report and `serve` hands the queue to the
  `Transcript` service between two slices, in a doit of its own (ADR-021 D.5); `run` and `test`
  print it on standard error.

**The notifier.** The code-modification methods announce immutable `SystemChange` values to the
notifier after their primitive succeeded.

**The web listener.** The web server's `HttpServer` is the behaviour of a listener actor; each turn
is one serving slice ending with a message to itself (§15.9.4), and the listener has a clean stop:

- `#stop` is served between slices. It comes from `manytalk serve`, which drives the executor in
  slices (`Executor::run_all_until`) and sends it with `Executor::send_to_actor` on a `stop` line or
  the end of a watched standard input, or from the `server.stop` operation.
- Connection tasks stay `Task`s, kept across turns by their observation and cancellation
  capability. Through it `#cancelConnection:` (the `server.cancelConnection` control, ADR-021 D.5;
  WS-E8.4) cancels one of them by the pid it recorded in its control cell.
- The processes tool shows `RuntimeDiagnostics actors` and `waitChains` (`diag.actors`,
  `diag.waitChains`) with cycles highlighted.

**The sources writer.** With `--sources-dir`, a `SourcesWriter` actor, whose turns are the one
writer of the granted directory's Tonel files, rewrites a class's file in place after each browser
save, class definition, header change and new version, and a package's `package.st` after its
definition (WS-E8.2). It writes through `mt-net`'s `fileWrite`, which the host confines to the
package directories' Tonel files (`mt_net::sources`; ADR-021 D.6). A removal is a warning naming
what to delete by hand.

### Structured execution

[ADR-018](adr/ADR-018-m4-structured-execution-runtime-interfaces.md) (accepted 2026-10-19) fixes
structured execution, the design of milestone M4. Borrow and allocation requests are values in the
one `under:` plan of a fork or a collection. An accepted request is a lease record in the ledger and
a grant in the authority tables, which the barrier's slow path consults.

#### The design

- **Grants.** Subtree grants are cached like ownership, range grants are checked per access, and
  writes under a lease are boundary validated against the target's domain. A grant is accepted
  under the tables' lock with the issuer's caches flushed, and returned without a world stop or an
  allocation.
- **Allocation leases.** An allocation lease owns a fresh subdivision of its destination region,
  parented under its issuing lease, so a return consolidates by ending.
- **Scopes.** `TaskScope` forks are child records of a scope record whose inline aggregate keeps
  K = 16 failures in aggregation order.
- **Collections.** Parallel collections and reductions are compact operations whose invocations
  materialise lazily on the workers that run them, started by scheduler drivers.
- **Cancellation and settlement.** Every structured child polls its scope's sticky cancellation
  word and settles its leases before its outcome. Every join accepts the owner's cancellation
  without abandoning settlement (§8.9, §10.7).
- **No abrupt ends.** An owner that ends in a fatal error settles its structured children before it
  settles, and exhaustion under a lease is a catchable `ResourceExhausted`.
- **Validation.** Primitive fills of storage under a lease validate what they store; a child's
  result is judged by the invoker's authority, fresh storage by lease ancestry.
- **Retired regions.** The regions of forgotten processes and reclaimed actors are retired, one kind
  bit per tag keeping every verdict unchanged.

**The tag space.** Tags stay 32-bit, so the tag space bounds a long-running image. Admission secures
a tag credit for every child, so exhausting it is a `ResourceExhausted`. Retired tags that a full
collection proves absent are reissued (D37, question 10; ADR-021 E.4 h; ADR-022 J row 5;
WS-A12.3; [part 3](#the-authority-tables-and-the-tag-budget)): the space bounds the tags held at
once, not every tag ever issued, and the horizon is the longest interval between two full
collections it allows.

#### The vocabulary

See: ADR-018 A (slice M4.0).

- **`mt-core`**: 48-bit pids, `LeaseIdx`, `ScopeIdx`.
- **Runtime layout version 5**: the structured layouts, and an `ORIGIN` slot beside every outcome
  slot that can hold a packed minimal failure.
- **`mt-process`**: `WaitReason::Scope`, `Process.invocation`, sticky cancellation words,
  `Marker::ScopeBoundary`, the `ScopeExit` and `StructuredJoin` native frames.
- **`mt-ledger`**: the lease and scope record types with the inline aggregate and their capacities.
- **`mt-authority`**: the tables' map storage with retired tags and the tag budget,
  `Recipient::Owner`, `validate_result` and `validate_structured`.
- **`mt-interp`**: the fallible allocation path `Interpreter::alloc_tag` with its `home_tag` hook
  and lease branch, and `Interpreter::return_all`, which settlement calls.
- **The primitives and the corpus**: the structured primitive rows (`mt_interp::structured`,
  `mt_facilities::structured`) and the `Kernel-Structured` package.

Settlement writes the origin into the `ORIGIN` slot, because the packed SmallInteger keeps category,
reason and flags only.

#### Grants and borrows

A lease is two records under one `LeaseIdx` (ADR-018 B; WS-A6):

- its bookkeeping in the ledger's lease slab: holder chain by pid, lease tree, waiters, handle;
- its authority in the tables' grant table (`mt_authority::grants`): coverage (a subtree, a range
  of one identity-confirmed object, a union, fresh storage, a shared storage's cells), mode,
  delegation, holder, parent.

**Acceptance.** A compound acceptance:

1. validates the plan under the tables' read lock;
2. reserves the ledger's records (whose indices the reservation pre-assigns) and the table's
   capacity;
3. installs every grant under the write lock, the acceptance point, before the records are filled;
4. has the issuer flush its caches.

**Access.** The slow path admits an owner unless a covering grant suspends it, and a non-owner
through a lease of its context. Owners' and lease reads' verdicts are cached; a write under a lease
never is, and has its stored reference validated against the target's domain.

**Return.** A return removes the grant and frees the record without allocating, descendant-first;
`Interpreter::return_all` runs it for every settling holder.

**Special cases:**

- **Lent ranges.** A lent range takes its object's subdivision off the cached path: every access to
  it is decided per object and slot (the barrier probes the slots on a miss), primitives resolve
  whole objects (`resolve_object`), and structural operations on lent storage answer
  `BorrowConflict` (ADR-018 C.8).
- **Shared storage.** A grant over a shared storage is accepted inside a world stop, which marks the
  storage's `STATE` and orecs (B.5); the shared primitives consult the grant table only while
  `STATE` records a grant.
- **Resolution.** A plan's borrow requests are resolved for the operation that carries them
  (`Interpreter::resolve_borrows`, B.7's assignments) and validated whole. A sequential lending
  reuses one ledger record. A borrowing entry that names a lexical cell is `InvalidCapture` (B.9).

#### Allocation leases

An allocation lease is a fresh subdivision of its destination region (ADR-018 C; WS-A8):

- **Creation.** It is created at acceptance under the destination's root, or under the issuing
  lease's fresh subdivision for a redelegation, from a tag credit its reservation secured.
- **Records.** A record (`mt_authority::fresh`: holder, whether it is delegable, quota lease) sits
  beside its grant (`Coverage::Fresh`) in the grant table. One `install_plan` accepts a plan's
  borrows and leases under one write lock.
- **Selection.** Selected with `allocateDuring:`, the lease makes every allocation the program asks
  for carry the fresh tag. The objects the runtime creates for the execution (closures, exceptions,
  reflective messages, templates, descriptors, completed values) stay in the process's default
  domain (`Interpreter::runtime_tag`: its home region, or its default allocation lease).
- **Access.** The slow path's first rule for such a tag is the nearest live fresh subdivision: its
  holder alone is admitted, with every write validated for the destination's domain, as is every
  reference a primitive copies into storage it allocated there.
- **Ending.** A lease ends by removal: its subdivision then names a dead lease, so the walk passes
  on to the issuing lease's, or to the region and its owner — consolidation without relabelling an
  object.
- **Quota.** A tree's quota is one counter in its root lease, charged in `Interpreter::alloc`;
  exhaustion under a lease is `ResourceExhausted` in the allocating process.

**Temporary footprints** are range records over slots of a lease's fresh storage — named slots
numbered from `NAMED_SLOTS` — that its holder lends through the borrow plans and that end with the
lease. A borrow of a dead one is `InvalidFootprint` for every issuer, checked before the issuer's
authority (one bit per footprint id ever issued as a temporary).

#### Default allocation leases

A structured child allocates, without a plan element, as fresh storage of the allocation domain its
invoker had selected when the operation was accepted: the innermost explicit selection, the
invoker's own default lease, or its home region (§4.3; ADR-018 amendment A9 after the Foundation
revision of 2026-10-19; A9).

- **Delegation.** Beneath a delegable explicit lease the child's default lease is a descendant,
  charged to its quota. A nondelegable lease, and a plan's `AllocationRequest private`, give the
  children private allocation, a lazy home region.
- **No records.** A default lease has neither a ledger record nor a grant. The destination is
  recorded with the child (`AuthorityContext.default`; once per operation for a collection's
  positions).
- **Its storage** is a `Default(pid)` subdivision created at the child's first allocation from the
  tag credit its admission secured, its record taken from the worker's batch of reserved
  subdivision records, without the tables' write lock (ADR-021 E.4 f; WS-A11.5). The destination
  region — and an explicit parent lease, whose return waits for them — counts the live ones.
- **Access.** The barrier's fresh arm admits the holder alone, as an owner (cached; its stores are
  not validated, since a child keeps its handles, blocks and exceptions there), and refuses
  everyone else.
- **Ending.** Settlement ends the lease allocation-free, and its storage then answers as its parent
  does, so the invoker reads what the child installed or answered without a transfer or a copy.

**The runtime's objects** for the child (closures, exceptions, messages, descriptors) are default
storage too. A closure that another process evaluates signals `OwnershipError` before its body when
its environment names a mutable cell, and so do `tempAt:` and `tempAt:put:` on another process's
context.

**Escape and retirement.** The boundary engine marks a default subdivision escaped when it admits an
object of it for a target outside it, and the retirement batch retires the default subdivisions that
never escaped, so a long-lived destination keeps only the storage that joined its graph.

**Redelegation** has no depth limit: an owner restricts a lease with `AllocationRequest >>
nondelegable`, through which a descendant request is `OwnershipError`.

#### Cheaper children and retirement

Every `Process` object is runtime-protected, so a child needs no region to exist (ADR-018 G.2–G.3;
A7.1):

- **Lazy regions.** A child's `AuthorityContext` starts unbound, and `Interpreter::home_tag`, the
  allocation path's default branch, creates its region at its first allocation from the tag credit
  its admission secured (`Process::tag_credit`; settlement hands an unspent one back). A child that
  only computes never takes the tables' write lock.
- **The tag budget.** Run-time creation is counted against it: `OwnedRegion create`, a subregion's
  registration, a host's process, a child's or an actor's admission refuse a spent budget with
  `ResourceExhausted` before any effect. An actor's home tag is reserved with its record.

**Batched retirement** (`mt_interp::retirement`):

- `Scheduler::forget_settled` records the pid in its slot shard, and the ledger counts reclaimed
  actors.
- `Interpreter::retire_settled` — asked at every scheduling decision, forced when a host forgets a
  process — scans the live regions once and retires those of forgotten processes and of actors whose
  record is gone, freeing their footprint records in one pass.
- One batch runs at a time, and one more per threshold the pending pids pass beyond the first, so a
  batch whose worker the system deschedules holds the next back by a threshold at most (G.3 as
  amended at M4's close). A forced batch runs alone.

**What a batch takes** (ADR-018 G.3 as amended; A7.4). A batch also takes a forgotten owner's sealed
regions — only the owner could unseal them — and every managed discard; escrowed and shared regions
stay. A retired tag keeps two bits for its region's kind (process, actor, discard) and one for
whether it was sealed, a retired region id one bit (sealed), so the boundary engine, the barrier,
`is_sealed` and `RegionDescriptor >> isSealed` answer for a retired region as for the live one
(`AuthorityTables::retire`, `retirement_candidates`, `region_is_sealed`).

#### Drivers

A collection's or reduction's invocations are started by drivers (ADR-018 G.1; A7.2):

- **What a driver is.** A scheduler entry of kind `SlotKind::Driver(scope)` without a process, whose
  id lies beyond the pid space, so no reflection lists it. It is runnable in the bands like a
  process: picked, requeued, stolen.
- **How many.** An operation starts with as many as its pool has workers (one under the reference
  executor), and a settlement that makes a position ready requests one if none is live
  (`Interpreter::materialise_ready`, `Scheduler::request_drivers`).
- **A driver step** (`Executor::run_driver`) claims up to 16 ready positions — one under the
  reference executor, so a seed decides every interleaving — materialises them at once as runnable
  processes and requeues itself behind them, so it never holds a claimed position unstarted. A step
  that finds nothing ready retires the driver unless a position became ready meanwhile.
- **Helping.** An owner joining its operation helps one of its drivers (`helper_hint` for
  `WaitReason::Scope`).

#### The per-invocation path

Each worker's interpreter caches the operations it serves (`mt_interp::invocations`; ADR-018
G.4–G.5; A7.3):

- **The view.** Their `OperationView` — kind, owner, band, pool, cancellation word, pid block, the
  per-position operands, consumers, endpoints and plan leases the record shares as `Arc` slices, the
  operation's oops — is read once under the scope slab's lock and emptied at every collection.
- **Reuse.** The entry selectors are interned once, and up to 32 settled invocations' native
  processes are re-armed for the next ones.
- **Settling.** A collection's successful invocation settles by one compare-and-swap of its position
  and one decrement of the unsettled count (`MemberStates`, `Ledger::settle_succeeded`); the last
  one takes the lock to record the outcome.
- **Running claimed positions.** Under the parallel executor a driver runs the positions it claims
  on its own worker, each for one quantum (under the JIT eight times the steps outside an attempt;
  WS-J6), in a slot `Running` from the start (`Executor::run_claimed`,
  `Scheduler::install_running`). One that yields or parks becomes an ordinary scheduled process, and
  the rest of the claim is spawned on the driver's worker (`Scheduler::spawn_local`).
- **Intervals.** The admission enumerates an `Interval` of small integers itself.

**Per-worker scheduler state:** re-used slots, local spawns, the forgotten count published in steps,
one retirement batch at a time while the backlog allows, padded counters, and unscripted checkpoint
passes that touch no shared reference count. The lease table answers a pid that holds no lease
without its lock (`HolderFilter`).

#### Task scopes

A structured operation is a scope record in the ledger (`mt_ledger::scopes`; WS-F3) holding:

- its owner and the cancellation word every member polls as its own, sticky
  (`Cancellation::sticky`);
- its members by position and the unsettled count;
- the inline aggregate: the earliest 16 failures by position whatever their arrival order, the rest
  counted, operation-level failures apart;
- the recorded outcome of §8.9 and the owner's waiters.

A delivered failure names the members by 1-based position and presents a minimal record as a
`#minimal` `FailureDescription`.

**A fork's settlement.** A task scope's forks are child records that name the scope and their
position. Each fork's settlement (`Executor::settle_from`, D.3) returns its leases, hands back an
unspent tag credit, publishes its outcome into its `ScopedResult` and then records it in the scope;
a failure or a cancellation sets the word, which wakes the running members.

**The owner's join.** The owner joins in a `StructuredJoin` native frame, masked from its push to
its pop, that accepts the owner's own cancellation as C (`Cancellation::accept_in_join`) and parks
on `WaitReason::Scope` until the scope has settled.

**The scope's exit.** `TaskScope run:` runs its block above a `ScopeExit` frame
(`mt_interp::structured`):

- the unwinder stops there as at an `ensure:` (`structured::innermost_boundary`);
- handler search for an `Error` stops at its `ScopeBoundary` marker;
- the frame's exit protocol settles the children and completes, replaces or delivers the transfer
  by §10.8.

A process that ends in `Step::Error` while it owns structured operations parks its settlement until
their members have settled (D.6).

**Scoped results** (ADR-018 E.7 as amended; Foundation §10.3 as revised on 2026-10-19; A10). A
fork's `ScopedResult` answers once that fork has settled, before or after its scope settles. Before,
`value` and `outcome` park the owner on the fork's record as a future's observer parks (the handle's
first four slots are a future's), and the fork's settlement — authority returned first — wakes it.
The scope stays open meanwhile, its arbitration unchanged, so an owner consumes results while
siblings run and forks more children with them; `state` and `isSettled` answer without waiting.

#### Parallel collections and reductions

A parallel collection is one scope record admitted at once (Companion §4.4): a runtime-protected
input snapshot, a result Array, a pid block and, per position, a state byte and the operands its
invocation takes (`mt_ledger::Topology`).

- **Invocations** have no child record. An invocation's process is materialised when its position is
  claimed (`Ledger::claim_positions`, `Interpreter::materialise_invocation`, by the operation's
  drivers), carries `Process.invocation`, enters at `SafeCallable >> privateCallback:` and settles
  into its position: its result judged for the invoker and written into the result Array, its
  failure into the aggregate.
- **The join.** The invoker joins in the same `StructuredJoin` frame as a task scope's owner.
- **Reductions** are the same operation with readiness. A fixed tree's node takes its two operands'
  results (leaves from the input snapshot, `initial` first), and the settlement that brings a node
  its last operand pushes it onto the record's ready stack and requests a driver when none is live.
- **Transfer collections** give each position a private endpoint received by the invoking domain.
  Its callbacks publish into escrow at their settlement, and the join hands every unit to the
  invoker in one world stop, all or none, or discards every escrowed unit before it delivers a
  failure or a cancellation (§11.9).

**No parallel sequential fold** (ADR-018 amendment; Foundation §12.2 as revised on 2026-10-19; A12).
A fold whose every step depends on its predecessor's result has no parallelism. The baseline's
reductions are the fixed tree and the associative contract, whose nodes combine independent
operands. A sequential fold is `inject:into:` in the invoking process, a shape Level 0 may speculate
on (Part VI) — not restricted Level 0, whose deferred references never leave the frame that issued
them, so a fold's block gains nothing there (ADR-022 D.5; [part 7](#7-level-0)).

#### Plans

An operation's `under:` argument is resolved before any effect (`mt_interp::plans`; WS-F3.6):

- **Resolution.** Its borrows are resolved by WS-A6's resolver with the operation's assignment, its
  allocation requests one lease per child or position by WS-A8's. Captures and inputs are judged
  with the footprints the plan grants.
- **Installation.** The children's or positions' leases are reserved with the operation and
  installed with it under one write lock (`install_plan`; inside a world stop when a grant covers
  shared storage, whose marks it sets). The ledger records name the children (`Holder::Child`) or
  positions (`Holder::Invocation`).
- **Spans.** A read-only footprint lent to a whole collection is one grant held by the operation's
  pid block (`Grant::span`), returned when the operation ends. A sequential lending reuses one
  record, granted to each invocation as it starts (the record's `Topology` is chained).
- **Handles.** A child's `ChildAuthority` holds its `BorrowLease` and named `AllocationLease`
  handles.
- **Return.** The mandatory return passes `#leaseReturned` (`Scheduler::pass`, which never holds)
  before the holder's outcome is visible.

#### The corpus side

A plan is runtime input, never data of a lease's destination (WS-C5):

- **Where plans live.** The kernel makes every `CapturePlan` — its constructors, `,`, `build:`, a
  request's `asCapturePlan` — in the creating process's own region whatever allocation domain is
  selected, as the requests are, with read-only facets (`Array >> asReadOnlyCopy`, a tag-1 copy
  that crosses boundaries with its elements validated). So a builder composes its descendants' plans
  while it allocates under its lease.
- **The refusal.** A container the program allocates under the lease is fresh storage, and a request
  stored into it is refused by the store validation of ADR-018 B.4 step 5 with
  `Violation::PlanUnderLease`, whose text says to assemble the plan outside the lease selection.
- **The kernel's own use.** `parallelSort:` sorts read-only slices in `parallelCollect:` callbacks
  under the sort block as a safe callable and merges them in the invoker. `TestRunner isolated` runs
  each test as the single fork of a `TaskScope` that a `Task` owns, so a test's cancellation reaches
  the runner as data.
- **Examples.** The §33.6 examples of stage 4 and the patterns of §4.22.11 (`TreeBuilder`) and
  §4.23.9 live in `Examples-ProgrammingModel`, with the stage-6 examples 4, 15, 24, 25 and 26 that
  run them inside transactions (WS-C7.1, WS-C7.2).

#### Boundary-capture warnings

Admissibility of a capture is decided at boundary setup (§6.8.5, §6.8.7), but the compiler already
holds the capture manifest the runtime will resolve (ADR-013 amendment; A13):

- **Declaration.** The corpus declares its boundary operations with
  `<boundaryBlock: position kind: #independent | #structured>`.
- **The check.** `mt_compiler::boundaries` checks every block literal sent to one of them and warns
  — never rejects, since whether `self` crosses depends on the receiver — about a `var` cell no
  literal plan snapshots and about `self` of an identity class (independent operations always,
  structured ones without an `under:` plan).
- **Reporting.** The boot planner records the warnings in `BootPlan::warnings`: `manytalk build`
  prints them, and `manytalk lint` reports them as `boundary-capture`, a gate of
  `scripts/check.sh`. Live doits take the table from the image's method pragmas
  (`mt_boot::doit_warnings_in_image`, `Compiler warningsFor:`, the workspace).
- **Run-time messages.** The capture engine's refusals carry the refused capture
  (`capture::TemplateError::Boundary(violation, captured)`), so the run-time `BoundaryViolation` and
  `InvalidCapture` name the binding or `self`, its class and the fix.

#### The stage-4 harness

A schedule script binds a checkpoint to a role and to the role's *n*-th arrival there
(`checkpoint:for:occurrence:`; ADR-018 I and M; WS-D4):

- The scheduler asks the installed `ScheduleProgress` to count the arrivals of the matching
  processes per name and constrains only the bound one, so the turns of one actor, which share its
  name, and the unnamed invocations of a collection can be ordered one by one.
- `ActorControl >> close` arrives at `#actorClosing` before the closing transition and at
  `#actorClosed` after it, before it answers.
- The stage-4 rows are planned in `conformance/stage4-plan.toml`, and the conformance packages
  `Conformance-Borrowing`, `Conformance-Allocation` and `Conformance-Structured` hold their tests
  (docs/conformance.md "Stage 4 plan").

#### The region and lease inspector

The web tools' Regions view (`<mt-regions>`) has a logical part and a diagnostic one, as the
namespaces of ADR-008 separate them (ADR-018 K; WS-E5):

- **`lifecycle.regions`** is ordinary authority state. The connection's `ToolSession` keeps the
  `OwnedRegion`s its evaluations answered — its task created them and owns them — and describes them
  through the owner-only protocol (`registeredFootprints`, `OwnedRegion >> grants`, §4.16.7's second
  treatment).
- **Shared regions.** The session keeps the `SharedRegion`s its evaluations answer in the same bound
  and describes each with its kind: as its manager through the management capability (`control`,
  `SharedRegion >> grants`), or, for one another process created, as any holder may know it
  (ADR-019 J.9; WS-E6.2). A lease over a shared region is one more lease record in `diag.grants`.
- **`diag.grants`** reads `RuntimeDiagnostics leases`, `scopes` and `ledgerCounts` across the image:
  counts, kinds, states and pids, with the holders' and owners' process names, bounded like
  `diag.actors`.
- **Unknown fields.** Both read the runtime's records by position and pass any element they do not
  know on generically (`field<n>`, a value shown by its class name only), and the page renders
  unknown fields as columns, so a record the runtime extends needs no change of the tools.

### Families inside a transaction

`parallelCollect:`, `parallelDo:` and the two reductions are transaction-compatible: inside an
attempt `collectionRun`'s and `reductionRun`'s second functions admit the operation as a **family**
(`mt_interp::families`; [ADR-020](adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md)
B.3–B.5, C.6, D, E, F.1, F.3, H, K.3–K.5; M6a; WS-F4.1). The transactional side — the family's TM,
its view and its grants — is [part 5](#closed-children)'s.

#### Admission and serial readiness

- **The admission** is the same compound acceptance, but the owner also allocates one `Process`
  object per position, in its attempt's chunks beside the input snapshot, the result Array and the
  minimal failure.
- **Freezing.** The owner freezes its redo buffer and read set into the family (P, R_P) and starts
  the family's read version at its own. The transaction's `TxRoot` is created at its first family.
- **Readiness.** The scope record becomes transactional. With a window of 0 it has **serial
  readiness**: position *i* is ready once *i* − 1 is established (J.1); otherwise readiness is the
  window's ([below](#ahead-of-their-turn-candidates)).

#### Members

A driver materialises a ready position with its preallocated `Process`, under a `ChildBoundary`
frame below `SafeCallable >> privateCallback:`, and begins the member's own attempt record: a fresh
label, the transaction's age, the family's read version and its own entry checkpoint.

1. The member reads through the family's view.
2. It completes: its value validated for its recipient, an escaping exception exported in its view,
   or a cancellation.
3. It arrives at `#childCompleted`, hands its record in and waits on `#turn`.

A member that admits an operation is the parent of a nested family.

#### The acceptor

The owner's `StructuredJoin` step is the **acceptor**, in logical order. It extends and validates
the frontier's contribution: base reads current, verdicts holding, code epoch unchanged.

- **A valid success** merges into the family's delta and the parent's logs, its chunks relabelled
  into the parent's label and its result stored in the result Array.
- **A failure or a cancellation** is discarded, its reads kept as its witness, and derives the
  operation's cancellation (E.4).
- Either way the owner arrives at `#childEstablished`.
- **An invalid member** re-executes with the same `Process` (`#childInvalidated`).
- **At the end** the family folds into the parent's record and the outcome is delivered as for any
  structured operation.

**Dooms.** A doom (`#familyDoomed`, first writer wins) stops every member: the member that runs
meets it at its doom poll ([below](#the-doom-poll)), and the others meet it when they hand in, wake
or re-execute. The owner then abandons the operation, discarding the contributions allocation-free,
and retries the whole outer attempt.

#### Ahead of their turn: candidates

Readiness is the **window's** (ADR-020 J.2–J.5, C.3, D.2, E.3, H.6, K; M6b; WS-F4.2): position *q*
is ready once *q* ≤ frontier + W and its operands are established results (a reduction keeps its
readiness by operands).

- **W** is the session's `--speculation-window` (`World::speculation_window`, default 16, the
  drivers' claim chunk). 0 is serial readiness, and an operation a sequential lending chains keeps
  serial readiness, its members always heads.
- **Claiming.** The ready positions are claimed lowest first, and an establishment that brings
  positions into the window requests drivers for them.

**Candidates.** A member started while a predecessor is unestablished runs as a **candidate**:

- its mode is decided and published in its slot under the slot lock;
- its reads skip the delta and record their datums (WS-T4.2's view;
  [part 5](#candidates-and-their-witness));
- its contribution is validated with D.2's item 2 beside the others at its establishment, a
  contradicted one discarded and re-executed as the head.

**Promotion.** After each establishment the owner sets the turn flag of the frontier's running
candidate and wakes it. The candidate validates at its next quantum's poll
(`tm::validate_promotion`) and then:

- continues as the head (`#childPromoted`);
- re-executes as the head; or
- dooms the transaction.

So a candidate spinning on its predecessor's write is restarted at its turn. One whose witness log
passes its bound (F.6) is discarded at once and waits for its turn to re-execute as the head
(`ChildPhase::Restart`), which records no datum.

**Waiting for the turn.** A candidate's nested admission parks on `#turn`, and so does an access
whose verdict a preceding position's grant decides. The access mode's `awaits_turn` turns that
verdict into `AccessFault::Turn` before it reaches the evaluation or the witness; a bytecode parks
under a `ReExecute { Turn }` frame and a primitive under its `Resend` frame, and the access runs
again after the promotion under the authority then applicable (J.3).

#### The doom poll

The same quantum poll is every member's **doom poll** (E.3's note):

- A member checks its transaction's doom once per quantum, at the start of `Interpreter::run_for`,
  so the sends and backward jumps of every loop pay nothing for it.
- A doomed member that accepts a cancellation — the owner's abandonment sets the operation's word —
  abandons at that cancellation point instead of unwinding, so none of its cleanups runs
  (`Interpreter::unwind`).
- A frontier position the derived decision settled before it was claimed is passed, so that a later
  candidate's contribution never waits behind it.

**Refused inside an attempt:** `parallelCollectTransfer:` and the task scopes, naming §11.9.6 and
§10.6. A plan's borrows and allocation leases are transaction-local grants of the transaction, held
by the invocations and returned by the owner at each member's establishment (WS-A10.2;
[part 3](#transaction-local-grants), [part 5](#transaction-local-grants-in-families)).

#### Establishment by the acceptor's role

Under the parallel executor with no script installed, the family's **acceptor's role**
(`TxFamily::acceptor`, one atomic flag) is taken by a compare-and-swap, by the owner for its join
step or by a member for its hand-in, so establishments stay one at a time and in logical order
(ADR-020 D.1, C.2, J.3, K.4 as amended by ADR-021; WS-A11.2).

- **A member's hand-in** marks its position complete in the operation's shared states (no ledger
  lock), takes the role when it is free, and establishes its own contribution at the frontier and
  the complete successes after it (`accept_as_member`).
- **What stays the owner's**, which the member wakes: a success that would touch the parent's record
  or a grant (undo entries, `afterCommit:` blocks, quota charges, deferred returns, temporaries,
  local grants, layers, a report label, a lease its member holds), an invalid contribution, a
  failure, a cancellation, an exhaustion and a doom.
- **Leaving the role.** When the frontier's member has not completed, the holder leaves the role and
  looks at the frontier once more, so a hand-in that found the role taken is never left waiting.
- **The owner** is woken only for what is its own, the last settlement or a frontier to pass, and
  sleeps in its join otherwise. Under the reference executor and under a script it establishes
  everything, so schedules and traces are the same as without the role.

**Waiting members.** A member whose hand-in found the role taken — its contribution one a member may
establish, its pool at least half the window's size, its body short — waits up to 30 µs for its
establishment while it is at most 8 establishments away (`await_establishment`), and then settles
unwoken. One that parks marks its slot parked under the slot's lock, and an establishment wakes only
a parked member.

**Locks:**

- the slots are striped over up to 32 cache-line-padded leaf locks (`mt_process::family::Slots`);
- a member's mode is decided from the frontier under its own slot's lock; under a window of 0 it is
  always the head, since a position is ready there only once its predecessor's success is
  established (WS-K23);
- the hot shared locks — the scope slab's, the chunk table's, the open labels' and the slots' — try
  a few times before they block (`mt_core::sync::lock`): macOS's mutex otherwise convoys under
  fifteen workers.

`family_model.rs` checks the role, the owner's sleep and its wakes at full bound.

#### What bounds a family

- **Relabelling.** An establishment relabels the member's chunks into the parent's label by merging
  the member's sorted chunk list into the parent's (`space::merge_sorted_run`), at a cost of the
  member's chunks and the predecessors' chunks opened beside it, never the parent's whole list,
  which grows with every establishment until a collection (ADR-020 Q, A.5; WS-F4.3).
- **The bound** is the operation's supply of drivers and the cost of members waiting for their
  turn; more drivers or a wider window add members that finish early only to spin or park
  (ADR-021's notes of slice A11.4).
- **Shared locks.** An establishment's own TM work is `tm::validate_contribution` and
  `Delta::establish`; the role holder's locks — the chunk table's, the ledger's, the family's slots,
  the scheduler's — are the members' too.
- **Runs of establishments.** Taking each shared lock once per run of establishments instead of once
  per position was built in two forms and kept in neither: the holder catches up with the
  frontier's member, still running, at the end of nearly every tenure (D38; ADR-020's amendment,
  "As built by slice A11.4"; WS-A11.4).

`mt-conformance/benches/family_costs.rs` measures a family; the readings are in ADR-020's Evidence,
ADR-021's notes of slices A11.2 and A11.4, and
`crates/mt-conformance/benches/RESULTS.md`.

## 5. Transactions

`Transaction atomic:` runs a block as an attempt of its process. Only storage that two executions
can hold authority over at once needs conflict detection: those shared locations run a TL2-hybrid
protocol of versioned cells, orecs and a global clock, while private writes are made in place
under an undo log and allocations go into per-attempt chunks. A failure crosses the abort boundary
as an exported description, never as a live object, and closed children nest as layers and
families inside the attempt. ADR-006 reserved the hooks;
[ADR-019](adr/ADR-019-m5-transactions-runtime-interfaces.md) governs transactions (its questions
decided by D32 and D33, accepted as built by D34) and
[ADR-020](adr/ADR-020-m6-closed-child-transactions-runtime-interfaces.md) closed children (D35,
accepted as built by D36).

### What needs conflict detection

Instrumentation follows authority (Foundation §3.4.1, as revised on 2026-10-19; decision D29):

- **Needs it:** storage that two executions can hold authority over at once — shared regions,
  `var` class variables, live-shared lexical cells.
- **Needs none:** process-owned, actor-owned and borrowed storage, which is single-writer for an
  attempt; and sealed class-side and global bindings (ADR-014), which are immutable.

There is one TM in both executors (ADR-019). Mode-specialised dispatch (`Plain` and `InAttempt`;
[part 3](#attempt-modes)) decides how a store or a conflict is treated; there is no `TxPolicy` trait
(ADR-019).

### Shared locations

#### Versioned cells and the clock

Shared-domain locations are `VersionedCell { value, orec }` with `orec ∈ { Unlocked(v) |
TxLocked(attempt) | Granted(lease) }` and a global clock (TL2-hybrid):

- **Transactional access.** Reads validate against the entry cut; writes go to a redo buffer keyed
  by identity hash; the commit locks, validates and writes back.
- **Ordinary access** uses the same orec, so partial publication is never observed (§3.4) and
  every shared access is one linearizable event (§3.3).
- **No tick per write.** Ordinary writes release with `Unlocked(max(GVC, old) + 1)` and do not
  advance the global clock, because a per-write clock tick serialises all shared writes
  machine-wide (ADR-006 Evidence). Transactional reads raise the clock lazily when they meet a
  newer version.
- **Grants.** An ordinary exclusive grant over shared storage sets `Granted(lease)`. A
  transaction-local one leaves the orecs `Unlocked` and marks the storage exclusively lent, its
  holder's writes staying in the redo buffer (ADR-020 I.3). External conflicting access waits on
  the lease's return (a cancellation point) and revalidates (§4.16.6).

#### Where each orec lives

Region 0 is under its orecs, for ordinary and transactional accesses alike, so globals and
class-side state are fully transactional (§3.4.1, §4.9.1; ADR-019 D.1, D.2, D.7; WS-T2.2).
`mt_authority::shared`'s `OrecAt` puts the orec where D.1 does:

| Location | Its orec |
|---|---|
| a `SharedStorage` cell | inline |
| a `var` binding's `VALUE` | the binding's own `OREC` slot (`tm::Location::Binding`) |
| every other region-0 location | the session's stripe at `mix(identity hash, unit)` |

- **Stripes.** The other region-0 locations are a slot of a `#globals` instance or of an object the
  boot process allocated, a class-side `var` slot of a class object, and the 64-bit unit of a byte
  or word object. Their stripes are the session's `orecs::StripeTable` in `SharedTables`, sized by
  `--orec-stripes`.
- **Bindings.** Runtime layout version 7 gave every global binding an inline `OREC`
  (`Unlocked(0)`). A binding is an `Array` like other region-0 objects, so the callers that know
  they hold one name it: `pushGlobal` and `storeGlobal` (`mt_authority::read_binding`,
  `write_binding`), and `Smalltalk at:` with the runtime's reads of globals by name
  (`read_binding_trusted`). No other path reaches a binding, so its `VALUE` has one orec.
- **Units.** The barrier's byte and word accessors send a region-0 object's units to the mode
  (`AccessMode::read_shared_unit`, `write_shared_unit`; `Heap::unit_seqcst`,
  `update_unit_seqcst`).
- **Sealed state.** Sealed bindings stay plain loads, while a sealed class-side slot read inside an
  attempt takes a stripe's entry like a `var` one, since telling them apart costs a metaclass walk.
  The kernel image keeps no region-0 byte object after the boot phase.

#### Ordinary shared accesses

Every shared location runs one protocol over its orec:

- **read:** the orec, a wait while it is held, the value, the orec again;
- **write:** CAS `Unlocked(v)` to `TxLocked(0)`, store, release `Unlocked(max(GVC, v) + 1)` without
  a tick.

An access locates its object once (`SharedHeap::pointer_body`) and loads the orec, the value and
the orec again from its words. Readers and writers wait for a commit's hold as for an ordinary
writer's, which the reference executor's single worker never meets.

### Private storage and the attempt's chunks

Private writes are made in place with an eager undo log. Frames and cells carry an attempt epoch,
and a store into anything older than the current attempt logs the old value (§17.2). Allocation
uses per-attempt chunks.

**The ownership test** (ADR-036 D.3; ADR-019 B.8 and C.2 as amended; WS-J3a). `Attempt::owns`
answers whether the attempt allocated an object; every owned write inside an attempt asks it.

- **Few chunks.** A worker keeps the allocation frames of the four live labels it detached last; a
  label committed or discarded gives its frame up. A label attached again there before a
  collection continues in the chunk it left (`Heap::end_attempt`, the chunk checked under the
  chunk table's lock), so an attempt holds few chunks even under the reference executor, which
  detaches an attempt at every quantum's end.
- **A hint.** The record's check tries the range of its last hit before it halves the ranges,
  which the heap answers in address order (`ChunkRanges::contains`).
- **Compiled code** inlines the common path — the stamp's compare and the hint's range — and calls
  the test out of line otherwise ([part 1](#inside-a-transactions-attempt)).

### The attempt record and its vocabulary

See: ADR-019 A and its "Implementation notes (M5.0)".

- **`mt-core`:** the attempt ids, runtime layout version 7 with the inline `OREC` of every global
  binding, the `transaction_failure` and `shared_region` layouts, the well-known classes 73–75 and
  three fault operations.
- **`mt-heap`:** `AllocRequest::outside_attempt`.
- **`mt-authority`:** the access modes (`mt_authority::mode`'s `AccessMode` with `Plain`, the
  barrier's slot, byte and word functions generic over it); the `tm` types (`Location`,
  `ReadSet`, `RedoBuffer`, `Conflict`); the session's striped orec table; `AccessFault::Suspended`,
  `Resolution::Shared`, the third cache set `cache_sh` and `Recipient::AbortBoundary`.
- **`mt-process`:** the attempt record (`mt_process::attempt`), `Process.attempt` and
  `reserved_failure`, the `AtomicBoundary` and `AccessWait` frames, and `WaitReason::Access`.
- **`mt-interp`, `mt-facilities`:** `Step::ModeSwitch`, which `run_for` absorbs by re-dispatching
  on the mode; `PrimitiveEntry.tx` with ADR-019 H.2's classification and the `fun_in_attempt` slot;
  `TxHooks`, the `transactions` module and `retry_attempt`; `sharedAt` and `sharedAtPut` through
  the mode.
- **`mt-tx`:** `mt_tx::PRIMITIVES` and `mt_tx::install`.
- **The corpus:** the `Kernel-Transactions` package, `AccessSuspended`, `SharedRegion` and
  `awaitAt:`.

### Inside an attempt

#### Reads, writes and the commit

TL2 lives in `mt_authority::tm` (ADR-019 D.2–D.6, B.9; WS-T2.1, WS-T1.2). A `Tx` borrows an
attempt record's age, read version, read set and redo buffer for one access or one commit.
`AttemptAccess` reads and writes `SharedStorage` cells through a `tm::Tx`, and the boundary
commits through `Tx::commit` in its own step.

- **A read** answers the attempt's own write first, records a version within the read version,
  and extends past it in D.3's order: sample the clock with `fetch_max`, revalidate, recheck, only
  then raise the read version. The read set holds each `(orec, version)` once (slice WS-K71): a
  64-way filter answers a re-read with one compare, up to 8 entries recorded into a way another
  entry held are listed beside it (slice WS-K74), and only past them an exact index of entry
  numbers answers a miss, so a family member's bound counts distinct reads, a validation costs
  O(locations), and a small set whose locations collide by chance builds no index. The undo log
  of owned writes keeps each unit once per segment the same way.
- **Region-0 reads** are made in the attempt's view: its own redo first, then a read-set entry of
  the binding or of the stripe's index (no oop, so the collector traces nothing of it), then the
  extension.
- **A write** is buffered, keyed by identity hash and unit; a unit is read first, then buffered
  whole.
- **The shared primitives** are generic over the interpreter's `Mode`, so the mode's access over
  `Process.attempt` is built at the access while the rest of the primitive keeps the record in
  place.

**The commit:**

1. locks with the transaction's age (older wins), each distinct orec once — two locations of one
   stripe are one lock, the commit's sorted scratch of held stripes answering a read-set entry's
   validation;
2. ticks the clock;
3. validates the read set;
4. writes back the values and units;
5. releases every orec at `max(wv, v + 1)`.

The scratch and the table are reached before the commit's allocation-free step
(`Tx::prepare_commit`). A read-only commit takes no lock and no tick. An exclusive grant returns
its cells above the clock. The attempt's own allocations stay owner-only wherever they live (J.7),
and a region-0 exception's `signalContext` is written through the shared write.

**`afterCommit:`** registrations live in the record. At the commit they move onto the boundary
frame's operand stack, where the frame's `Committed` phase runs them one at a time as ordinary code
after the commit point; no native frame waits across them. The `Transcript` defers through it.

#### Trusted accessors

The runtime's trusted accessors bypass the mode as well as the authority, so they follow one rule
(ADR-019 C.11; WS-T1.4):

- **Trusted stores.** Inside an attempt a trusted store writes only an object the attempt
  allocated, or runtime bookkeeping that §16.7.2 keeps out of snapshot data. Bookkeeping says so
  with `rt_set_bookkeeping_slot` (`mt_authority::write_bookkeeping_slot_trusted`) and its reason:
  the symbol table, an older frame's `Context`, the export's allocations outside the chunks (C.6),
  the process's own name, a live context's sender link.
- **Stores on the program's behalf** into storage the program could write itself go through the
  mode (`rt_set_owned_slot`, `rt_set_owned_byte`: `write_owned` first): `StoreOuterTemporary`,
  `contextTempAt:put:`, an exception's `signalContext` (so that an abort restores it, §17.4) and
  the string builder's in-place appends.
- **Shared reads** go through the mode in every mode (`rt_shared_slot`,
  `mt_authority::read_shared_slot_trusted`; for a binding's `VALUE` `rt_binding_value` and
  `read_binding_trusted`; the class-side path of `exec`). They include `Smalltalk at:` of a `var`
  binding, the encoder's region-0 fields, reflective reads (`instVarAt:`, `basicAt:`,
  mode-instantiated) and the argument Arrays a primitive spreads. Outside an attempt that is
  `Plain`'s ordinary protocol; inside one, the attempt's view, its own redo first.
- **Bulk reads** behind `resolve_object` (`shallowCopy`, the builder, `arrayAsReadOnlyCopy`, the
  encoder's projections) read shared locations as such (WS-A9.4's audit, J.3;
  [below](#shared-regions-of-ordinary-objects)); the projections read in the attempt's view
  (WS-X1.2).
- **Checks.** Debug builds panic on a trusted store, inside an attempt attached to the worker, into
  an object outside its chunks (`Heap::current_attempt`, `Heap::attempt_of`); both suites, the
  fault-injection build's and the Rust tests run with it silent. Completing construction storage
  older than the attempt — a header rewrite no undo entry restores — is refused inside an attempt.

#### What an attempt may not do

Everything an attempt may not do is decided at its send, which is the attempt's mode's own
instantiation, so ordinary execution pays nothing (ADR-019 H, L.1, B.10, N; WS-T1.3):

- `send_in::<InAttempt>` compares the attempt's code epoch before the lookup and refuses a
  `Forbidden` or `Staged` primitive (`PrimitiveEntry::tx`) before its function runs.
- The rows whose answer depends on the receiver refuse in their `fun_in_attempt`: another
  process's name, priority, termination; `outer` of an exception handled below the boundary.
- The code epoch is also compared where code metadata is read without a send — `InAttempt`'s
  backward jump, its reads of sealed bindings and class-side slots — and at the commit and at the
  export, each a retry.
- The diagnostics read the records and retry points of the processes in their scheduler slots.

#### Conflicts and retry

A conflict never re-executes an access (ADR-019 B.6, B.9, D.3–D.5; WS-T1.2). The shared primitives
and `raise_fault` (for the barrier's `AccessFault::Conflict`) call `Interpreter::retry_attempt`,
which drops the frames above the boundary without their cleanups, rolls back, and leaves the
boundary frame in its `Retry` phase outside any attempt. The phase carries the transaction's age
and retry count, the record being gone. The frame's later steps then:

1. arrive at `#atomicRetrying`;
2. deliver a pending cancellation;
3. back off with yields;
4. begin the next attempt.

A conflict met while a delivered cancellation unwinds the attempt's cleanups ends the attempt as a
cancellation instead, which a retry would erase. `RetryWait::Grants`'s wait is a hook the
in-attempt waiting forms install (`RetryWaitHook`).

### Grants, suspension and waiting

#### Suspended or missing authority

The authority tables tell suspended authority from missing authority (ADR-019 I.1; WS-A9.1). The
slow path decides admission as [part 3](#the-access-barrier) describes, and classifies a refusal
of the grant table:

- `AccessFault::Suspended`, signalled as `AccessSuspended`, when the context's authority (its
  ownership, a lease of its context, a fresh-storage lease it holds) is present and only the live
  grants that exclude it refuse the access;
- `AccessFault::Ownership` otherwise.

Every refusal of a `SharedStorage`'s grants is a suspension, the reference being the authority.

#### The waiting forms

The waiting forms queue where the grants live (ADR-019 I.2, I.4; WS-A9.2):

- **Queues.** `mt_authority::AccessQueues`, a generation-checked slot table of FIFO queues keyed
  by the storage, sits behind the authority tables' lock. The decision to wait (under the write
  lock, with the grant check) and a return's wake (`Interpreter::return_lease` reads the head under
  the same lock and wakes it after the marks are restored) cannot interleave into a lost wake.
- **The at-once rule** compares the suspending grants with the waiter's structured ancestry
  (`Ledger::structured_ancestry`: scope memberships climbed to their owners), asked before the
  tables' lock is taken.
- **Frames.** A queued access is a `NativeKind::AccessWait` frame beneath the `Resend` frame of its
  park. Whatever ends the access pops it — the access performed, a failed revalidation, a
  cancellation's unwind, the fatal end (`Process::leave_access_waits` in `Executor::settle`) — and
  its `RuntimeCleanup` hook (`mt_process::AccessExit`, installed by the primitive, allocation-free)
  removes the ticket and wakes the next head.
- **Layering.** `mt-process` knows neither the tables nor the scheduler; the hook object does. The
  diagnostics follow an `#access` edge to the grants' holders
  (`AuthorityTables::access_dependency`).

#### Waiting inside an attempt

Inside an attempt the waiting forms never queue (ADR-019 I.3; WS-A9.2b):

1. a suspended access retries the attempt with `RetryWait::Grants { storage, op }`;
2. the boundary frame's retry point calls `mt_facilities::shared::retry_wait`, which checks the
   grants and registers the process among the storage's retry waiters
   (`mt_authority::RetryWaiters`, beside the FIFO in the same `AccessQueues` entry, no ticket)
   under the tables' write lock;
3. the return takes them whole under the lock that removes the grant and reads the FIFO's head,
   and wakes them after the marks are restored.

The decision and the wake cannot interleave into a lost wake, and the return allocates nothing.
The registration lives in the tables rather than on the leases' `waiters`, which a return wakes
later under the ledger's lock; the two locks never nest. The boundary frame's drop hook
(`AccessExit::leave_retry`) removes a registration on every other exit.

**Marks.** The return restores the storage's marks (`return_exclusive`, `return_read_only`) in the
same step, under the tables' lock, that removes the grant. Every access is admitted under that
lock, so none sees the grant gone while the marks still record it, which would send its write down
the holder's in-place path, without the orec's version.

#### Meeting a transaction-local grant

What an execution does when it meets another attempt's transaction-local grant (§4.16.6; ADR-019
F.3, A.5; WS-A9.3; ADR-020 I.5; [part 3](#transaction-local-grants)):

- **Giving one.** The grant API (`Interpreter::establish_local_grant`: B.3 for one request,
  accepted inside a world stop that flushes every cache in the same round) gives a grant held by
  the attempt (`mt_ledger::Holder::Attempt`), listed in `Attempt::local_grants`; the Rust harness
  uses it, while closed children establish theirs through their plans
  ([below](#transaction-local-grants-in-families)).
- **Classification.** The authority tables classify before they refuse. An access that only the
  transaction-local grants of other attempts refuse is *otherwise authorized* and answers
  `AccessFault::Coordinate(lease)` (`verdict_at`, `shared_verdict`, `GrantRefusal::local`,
  `Lent::Local`); an independent reason — missing authority, an ordinary grant — refuses first.
- **Nothing coordinating is ever signalled.** A bytecode gets `Denied::Wait(lease)`, its `pc` left
  at the instruction, and parks under a `NativeKind::ReExecute` frame in the grant's lease queue
  (`WaitReason::Access`), whose step runs the safepoint and lets the instruction execute again.

**Other waiters:**

- a primitive (through `primitives::fault`), a borrow establishment (`plans::signal_refusal`) and a
  structural operation (`lent_storage_conflict`, `unregister:`) park through their `Resend` frame,
  before any effect;
- a `SharedStorage` access — `at:` and `at:put:` too — queues in the storage's FIFO as a local
  ticket, with the waiting forms' frame and baton rule;
- another attempt that meets such a grant retries and waits at its retry point
  (`RetryWait::Lease`).

**No lost wake.** Every wait registers under the tables' write lock only while the grant lives, and
the return takes the registrations under the lock that removes it (`take_local_waiters`). The
commit returns an attempt's grants before it locks anything, and every rollback returns them
(`return_local_grants`).

**Fairness.** A storage's local tickets make it pending external (`PENDING_EXTERNAL` in `STATE`,
kept until the last has performed). External waiters are counted per footprint
([below](#transaction-local-grants-in-families)). The diagnostics follow such a wait as an
`#access` edge to the granting attempt's process, and the ordinary inspection omits the grants
(§4.16.7). `mt-conformance/tests/tx_grants.rs` and `mt-interp/tests/local_grants.rs` drive it.

### Shared regions of ordinary objects

See: §4.5, §4.14.5; ADR-019 J; WS-A9.4.

- **Creation.** `SharedRegion create` makes an empty region of `Domain::Shared` whose record names
  its manager — the creating process, or the actor its turn runs for — after the fault hook
  `(BeforeCompoundAcceptance, Admission, SharedRegionCreate)` and outside any transaction.
- **Management.** Nobody owns its objects. `AuthorityTables::manages` stands for ownership wherever
  the owned region's control rows ask: registrations, the whole-region footprint, grants and their
  inspection.
- **Allocation.** Any holder allocates into it through `allocateDuring:`
  (`AllocationDomain select:during:`). The selecting execution's allocations take the region's tag
  from allocation on, while an exception, a value's construction storage and a structured child's
  allocations stay in the process's own domain. Existing objects are never converted.

**Access through the barrier:**

- the grant table answers a shared region's tag `Verdict::Shared`, cached in the third set
  `cache_sh` while no grant covers the region, decided per access and never cached while one does;
- the barrier's dispatch probes the third set on a miss (region 0 keeps its constant-tag test
  first) and answers `Admit::Shared`;
- the slot, byte and word accessors route such an access to the mode's `read_shared`/`write_shared`
  (and the unit forms) as they route region 0's: `Plain`'s versioned protocol under the object's
  stripes, an attempt's TL2;
- every store is validated with `Recipient::Shared` before the slot changes (J.4).

**Access outside the barrier.** `resolve_object` answers `Resolution::Shared`. Its callers tell a
shared region's tag by a lock-free filter of those tags, taking the tables' lock only for a tag
the filter may hold. They read and write the region's objects as shared locations — `shallowCopy`
slot by slot through the mode, the string builder's slots and in-place appends,
`arrayAsReadOnlyCopy`, a String argument's bytes, the encoder's fields and projections — or refuse
them: the host primitives' graph reads, `basicResize:`, `transferUnitDefine`.

**Copies** (slice WS-K72; D178). A copy read slot by slot is consistent only inside a transaction,
so `copy` asks `objectIsShared` (`Object >> basicIsShared`, a basic method not to be overridden:
`mt_authority::shares`, region 0's constant tag test, then one atomic load of the shared tags'
filter, which takes the tables' read lock only for a tag it may hold — its bits alias tags modulo
16384, so while a shared region lives an owned object's tag may share a bit and take the lock) and
makes a region-0 or shared region's object's copy inside `Transaction atomic:` (`IdentityObject >>
atomicCopy`): its slots and the array `postCopy` copies are one view, a commit between two of the
reads retries the copy, and inside the caller's transaction the copy is part of it. The copy is the
attempt's allocation and outlives the commit in the caller's allocation domain (§4.12.2). The
caller's own and the read-only objects keep the path without a transaction, one primitive send more
per `copy`; the collections' `postCopy` copies their internal array with `shallowCopy`, an `Array`'s
copy, so the nested copy costs nothing more.

**Deep copies** (slice WS-K75; D180, amending D174 (3); ADR-019's WS-K75 amendment). Reading
suffices: `deepCopy` copies every object of a region it reaches — the caller's, a lent region's,
region 0's, a shared region's — once each, keeping sharing and cycles, into the caller's allocation
domain, and answers as themselves, unread, the values, the read-only and runtime-protected objects
(classes, methods, contexts, processes, futures, task scopes) and the classes that answer false to
`deepCopiesBySnapshot` (the protocol objects, the `Kernel-Shared` facilities, `Smalltalk`,
`Transcript`, `Processor`, `DynamicBinding`, `ProcessLocal`). The walk is `DeepCopies`, an
`IdentityDictionary` from each original to its copy, and each referent classifies itself in
`IdentityObject >> deepCopyIn:` with the header test `objectIsInRegion` (`Object >>
basicIsInRegion`: an identity object whose tag names a region's subdivision) and `objectIsShared`.
The copy is one moment's state: outside a transaction the walk runs without one while it reads only
what no other execution writes; at the first object of region 0 or of a shared region it is about to
read it abandons the walk (a non-local return; its copies are garbage) and walks again from the
receiver inside one `Transaction atomic:`, a new map per attempt; inside the caller's transaction it
walks in it, and while `allocateDuring:` selects a shared region it walks inside one from the start
(its map, allocated there, may hold no block). A documented limit: `aSharedRegion allocateDuring: [
anOwnedGraph deepCopy ]` raises `BoundaryViolation`, the map and a shallow copy in the shared region
holding the caller's objects. An object the caller may not read fails the walk as its read does
(`OwnershipError`, or `AccessSuspended` while the caller's own object is lent). A class's own
`deepCopyInto:` runs inside that transaction when the graph reaches a shared object, so its effects
are refused there (§16.6). The walk's parts — `walk:`, `afterWalk`, `defersCopyOf:` — are methods an
extension may redefine; on the main line they add nothing. `defersCopyOf:` is asked for every slot,
member and dictionary entry a copy holds (the hashed collections and `Bag` ask the map for each
member), and a deferred referent's place is recorded as `{ copy. role. referent. extra }` for
`afterWalk`. For a shared receiver a copy may retry without bound (no serial mode, ADR-019 B.9), an
exception it lets escape arrives reconstructed and not resumable (or as a `TransactionFailure`
without an escape schema), a `Notification` stays inside its transaction, and without transaction
hooks the copy of a region-0 object fails. The `Kernel-Shared` facilities copy as their class
comments say: `SharedDictionary` a `Dictionary` snapshot, the others refuse; `deepCopy` answers each
as itself.

- **Inside an attempt** the region's allocations are tentative, owner-only to the attempt until it
  commits, and a write to another of its objects goes through TL2 (J.7).
- **Lending** (J.6). A registration's retagging and every grant over a shared region —
  `install_borrows`, a plan's `install_requests`, a sequential regrant — are installed inside one
  world stop that flushes every parked process's caches and advances a shared epoch
  (`Interpreter::install_in_round`), the caller flushing its own after it.
- **Late flushes.** A context empties `cache_sh` when its epoch is older, which reaches a process
  whose worker parked through the round inside an allocation's collection request and so flushed
  nothing. No execution keeps a cached shared verdict across the install.
- **Commits.** A borrower's writes stay versioned, and a commit checks that every shared-region
  location it writes is still open to it before it locks (`shared_writes_admitted`).
- **Images.** A save refuses while a shared region is live (J.8: an image keeps region 0 as its
  only shared region).

`SharedRegionTest`, the shared-region legs of the litmus tests (`TransactionLitmusTest`,
`SharedCellLitmusTest`, `shared_cells.rs`) and of `tx_stress.rs`, and the rows F-34.3-224 to
F-34.3-228 and R-3.4.1-01 exercise it.

### Failure export

Failure export (§18–19) intercepts handler search at the abort-boundary frame, unwinds tentatively,
settles children, encodes payloads through the immutable schema descriptor with raw slot reads,
rolls back, establishes the receiving continuation and reconstructs a fresh exception. Every process
reserves a receiving-domain `TransactionFailure` per outstanding boundary, so reporting never needs
allocation. A reservation is armed only when it is delivered.

#### Crossing the abort boundary

**Which exceptions cross** (Foundation §18.1 as revised by D33). The handler search decides at the
boundary marker by class tests and the handler bookkeeping alone: a `Warning` or `Notification`
with no handler activation above the boundary stays inside; anything else crosses through
`#atomicAbortIntercepted`.

The export is three pieces (ADR-019 L.3–L.7; WS-X1.1):

- **The boundary engine's** `Recipient::AbortBoundary` arm (`mt_authority::boundary`) first asks
  the chunk table (`Heap::attempt_of`). An identity object of the aborted attempt fails whatever
  its class (`Violation::DiscardedAllocation`); a completed value of it is descended into. Outside
  the chunks the receiving domain's own storage passes as `Recipient::Owner`'s does, without
  marking an escape.
- **The trusted encoder** (`mt_facilities::failure`) runs with a `Placement`: outside the
  attempt's chunks with the runtime tag, never charged to a lease. It copies out every value of the
  attempt it would hold (`Encoder::out`: the value's class, slots copied recursively, completed
  again; bounded by the payload budget and `MAX_DEPTH`).
- **`mt_tx::export`** holds the hooks: the entry's reservation, reused per receiving domain; the
  export, which first arms the reservation with the tag and the origin, so that a delivery under
  exhaustion only adds the reason and the packed record, inside a `NoAllocZone`, whatever phase
  failed; the reconstruction, typed through `failure::reconstruct_in` or a fresh
  `TransactionFailure`.

**Non-resumable records.** The non-resumable record keeps two weak tables, one per `NonResumable`
kind. A typed reconstruction at a boundary takes an entry of the boundary kind, while a
`TransactionFailure` is of that kind by its class, so the reservations take none and the delivery
under exhaustion allocates nothing. `exceptionResume` dispatches on the kind
(`TransactionBoundaryError` or `ProtectedSemanticsError`) and, by arity, serves
`Exception >> resume:`'s check before `isResumable`.

#### Reading what the failing execution sees

The failure export reads what the execution that fails sees (§19.2; ADR-019 L.3; WS-X1.2):

- **Shared reads.** `Encoder::field` and `Encoder::bytes_of` — through which the exception's
  fields, a cause's and every slot, 64-bit unit and table entry a projection describes are read —
  ask `mt_authority::shares`. They read a shared location, region 0's or a shared region's, through
  the process's mode built over `Process.attempt` (`rt_shared_slot`, `rt_shared_bytes`, which
  answer the mode's refusal as the mode gave it), and owner-only storage plainly. An exception
  living in region 0 is thus read through the attempt's mode.
- **Which view.** The abort boundary exports before the rollback with the attempt's record in
  place, and a `FailureDescription of:` inside an attempt runs in it, so both read in the attempt's
  view: its own redo first, every other read a read-set entry, an extension past `rv` revalidating
  the rest. A settlement exports after B.7 rolled the attempt back, and ordinary execution has no
  record, so both read `Plain`'s committed values.
- **Retry.** A read that cannot be made consistent — a failed extension, or inside an attempt a
  hold that outlasted the wait budget (D.6) — marks the export a retry (`failure::refused`). The
  encoder reads and builds nothing more, `encode` answers `Encoded::Retry` and `mt_tx::export`
  `Export::Retry`, the boundary retries the attempt, and the next attempt's export delivers.
- **References.** A reference read out of a shared location, possibly out of the redo buffer,
  meets the boundary engine's verdicts like any other. One into the aborted attempt's chunks makes
  a `#survivingReference` field a violation, so the delivery is descriptive and is described by a
  projection; one from before the attempt keeps its identity.

`ExportProjectionTest`, `TransactionFailureTest`, `abort_export.rs` (an attempt record installed by
hand: read-set entries, redo first, extension, retry, units) and `transaction_export.rs` (the retry
under both executors and collector stress, an exception object of a shared region) exercise it.

#### Declarative descriptions

Beyond the fixed vocabulary of §19.11 (ADR-016), the baseline stays strictly declarative: the
encoder never runs application code.

- **Reference-free values.** A reference-free completed value crosses every boundary without a
  walk, whatever its size. Completion (`mt_heap::SharedHeap::complete_value`) writes the
  reference-free mark from the slots' marks; the boundary engine admits a marked value before
  taking the authority tables' lock and never walks into one; the image loader refuses a mark the
  slots do not support (§2–3 of ADR-016; runtime layout version 3).
- **Export projections.** A class may declare an export projection, which the encoder turns into a
  fresh `ProjectedDescription`: a bounded description with explicit truncation, cycle and
  unreadable marks that never preserves identity or aliasing, so that identity graphs such as parse
  trees and reports can cross as data.
- **Describers.** Application describers are an optional, off-by-default extension outside
  conformance that runs in the failing execution, contained, before the encoder.

**Projections in the runtime.** `#exportProjection : { #fields : { … }, #limits : { … } }` is
validated completely when the class is established — by the boot plan, or at run time by
`ValueClass named:fields:equalityKey:constraints:exportProjection:` — into a read-only
`ExportProjection` in the class object's sixteenth slot. The kernel collections and streams have
built-in ones (`mt_boot::KERNEL_PROJECTIONS`). The encoder's projection module (`mt-facilities`)
reads with the producer's authority, describes recursively within the projection's limits capped
by the export's, allocates only `Reporting` storage after the fault hook, and falls back to the
minimal failure on exhaustion.

### Closed children

Closed children (§20) are nested attempts sharing the family's entry cut (ADR-020):

- **The acceptor.** A parent-local acceptor loop, in the owner's join, establishes outcomes in
  logical order by validating each child's reads against accepted predecessors. Invalid candidates
  are discarded and re-executed with the same `Process`; failures are encoded before discard;
  derived sibling cancellation is raised only after establishment.
- **The witness** is a member's base reads with their versions, a candidate's datums for the reads
  its view answered, the authority verdicts its evaluation depended on and the code epoch (ADR-020
  D.3; WS-A10.1, WS-T4.2). It is validated against the member's actual entry state at its
  establishment (D35).
- **Invalidation** of an established outcome retries the whole outer attempt.
- **The family view** is the parent's frozen tentative state, the established members' delta, one
  base view, and an `rv` per member under an invariant that the model check
  `mt-conformance/tests/family_model.rs` checks with the protocol's other properties (WS-T4.0).

The members themselves — `parallelCollect:`, `parallelDo:` and the reductions inside a
transaction, and their window — are described with the structured operations in
[part 4](#families-inside-a-transaction) (ADR-020 B.3–B.5, C.6, D, E, F.1, F.3, H, K.3–K.5;
WS-F4.1, WS-F4.2).

#### The family's vocabulary

See: ADR-020 A (M6.0).

- the attempt record's layers, member link, operation, root and witness log
  (`mt_process::attempt`);
- the family's types (`mt_process::family`: `TxFamily`, `TxRoot`, `FrozenView`, `Delta`, `Slot`,
  `Contribution`);
- the layers' and members' boundary frames and the turn wait (`WaitReason::Turn`, `#turn`);
- `tm`'s layered-redo and view signatures, `Conflict::Doomed`, and the verdicts' deciders
  (`Decided`, `Decider`, `VerdictEntry`);
- `AuthorityContext.family`, the scope record's transactional fields, `#nestedEntry`, the
  `families` module and `--speculation-window`.

**The heap's part** (A.5): a chunk list per label, so that a commit, a discard or a label's ranges
walk the label's own chunks; a relabel into a parent label merges the child's sorted list into the
parent's (WS-F4.3); a relabel stamp; a 128-word first chunk for a nested label; and a debug
assertion that a label is open on one worker at a time.

#### Layers: `atomicNested:`

`Transaction atomicNested:` answers `atomic:` outside a transaction. Inside one, it is a layer of
the invoking process's own attempt record (ADR-020 B.2, G, F.5; §20.14; WS-T3.1):

- **A layer** is marks in the record's logs, a fresh label whose chunks lie above the enclosing
  label's on the worker, its entry checkpoint and its own reservation, under a `NestedBoundary`
  frame that the unwinder and the handler search stop at as at the attempt's boundary.
- **Ownership splits in two** inside layers: an object of any label of the record bypasses the
  TM, and only the innermost label's objects skip the undo log, so a layer's store into an older
  object is logged in its log range ([glossary](glossary.md), *Log range*).
- **Bookkeeping.** The undo filter is cleared at every layer's entry and exit, the layer's shared
  writes shadow the enclosing ones in the redo buffer (`put_layered`), and quota charges coalesce
  above its mark only.
- **Merge** relabels the layer's chunks into the enclosing label and folds its redo layer.
- **Discard** replays and truncates its log ranges allocation-free, keeps its reads as its failure
  witness, and reconstructs its failure in the enclosing attempt.
- **A retry or a fatal end** drops open layers with the attempt.

#### The family's TM

The TM of closed children is in `mt_authority::tm` (WS-T4.1):

- **Layered redo.** An `atomicNested:` layer's writes shadow the enclosing layers' entries; its
  discard drops its entries, and its merge folds them into the enclosing layer (`fold_above` takes
  that layer's mark beside its own).
- **The frozen view.** The parent's view is frozen into its family with atomic oop words.
- **A member's reads** go through the family view: its own redo, the established members' delta
  for the head, the parent's frozen redo, the parent's chain, the base at its own `rv`. Extensions
  revalidate the family's retained reads before its own (a stale retained read dooms the
  transaction), and a head raises the family's `rv`.
- **Establishment.** The acceptor's family extension and validation; the establishment into the
  delta and the retained reads, deduplicated and bounded (ADR-020 F.6); and the fold, which writes
  the delta in place where the parent owns the object and into its innermost layer elsewhere.

`mt-conformance/tests/tx_families.rs` holds it to WS-T4.0's model on threads and over seeded
interleavings.

#### Candidates and their witness

A member run ahead of its turn sees a family-coherent view (ADR-020 C.3, D.2–D.3, J.3, F.6;
§16.7.5–16.7.9; WS-T4.2). Every execution sees one frontier: a head the frontier at its start, D
included; a **candidate** none.

- **The implicit summary.** A candidate runs under the implicit summary of its unestablished
  predecessors, "success, empty delta", so its reads skip D and answer from its own redo, the
  parent's frozen view, the parent's chain or the base.
- **Datums.** Each read that one of the last three answers is recorded in its witness log as a
  datum `(location, word)`: an oop's bits for a pointer-valued location, a unit's contents for a
  byte or word object (`Tx::with_view` takes the member's witness log). A read its own redo answers
  records nothing (§16.7.9), and a re-read takes no second datum.
- **A private `rv`.** Its extensions revalidate its own view only and keep its `rv` private, so a
  candidate's observations are explained by one state S_rv ⊕ P.

**At its establishment** the acceptor compares every datum with D by the exact word
(`tm::witness_holds`, D.2 item 2; §16.7.6's observational agreement). An equal value held as
another object compares unequal, a conservative invalidation; a location D does not hold was
predicted correctly.

**At its turn**, when the frontier reaches a candidate that still runs, it validates
(`tm::validate_promotion`, J.3):

1. the family extension, when its `rv` exceeds the family's;
2. its datums against D, now stable;
3. its base reads.

Valid, it continues as the head and reads D from its next access on; invalid, it re-executes as the
head. The verdicts it recorded as a candidate meet D.2's item 3 at its establishment, which is what
invalidates a candidate that ran on past a preceding position's grant with J.3's parking rule off.
Datums count against the witness's bound with the verdicts; a candidate whose log is full answers
`Conflict::Exhausted` and at its turn re-executes as the head, which keeps no datums.
`tx_families.rs` drives candidates through the view, the datum validation and the promotion, and
`family_model.rs` holds `tm::witness_holds` to the model's.

#### Transaction-local grants in families

Transaction-local grants know their family (ADR-020 I.1, I.3, I.5, I.7, D.3; WS-A10.1):

- **The family.** A grant is of class `TransactionLocal(age)`, its transaction's. An attempt's
  start puts its context in that family (`AuthorityContext::enter_transaction`); its commit and
  rollback take it out.
- **Verdicts.** Every verdict path — the barrier's slow path, `shared_verdict`, a plan's
  validation, a structural operation's `Lent` — tells the grant's locality for the executing
  context. The holder and its delegates are admitted, another execution of the same transaction
  meets `OwnershipError`, an external one coordinates and waits. Each answers its decider in D.3's
  order: an independent reason, then external authority, then the family's own grants (the
  position the grant is held for, or the parent).
- **The witness.** A closed child's record records every verdict its evaluation takes: the
  barrier's slow path and a primitive's resolution through the attempt's mode
  (`AccessMode::record_verdict`, which `Plain` inlines away, the cache-hit path untouched),
  `SharedStorage` verdicts, the plan checks of an establishment, a store's boundary check under a
  lease.
- **Shared storage.** A transaction-local exclusive grant over a storage takes the local form
  (`EXCLUSIVE_ACTIVE`, orecs left `Unlocked`, returned without a version change), so its holder
  reads and writes through TL2. Over a shared region's footprint `establish_local_grant` advances
  the shared epoch (I.7).

**Fairness** is a pending count per footprint in the access queues
(`QueueKey::Count(PendingKey)`):

- an ordinary waiter's registration holds back every transaction-local establishment over the
  footprint until its re-executed access has its verdict (the `ReExecute` step runs the
  instruction itself; a re-issued `Resend` primitive releases it after);
- a doomed transaction's registration, made with its age, holds back every younger one's until the
  transaction ends;
- an establishment held back retries and waits for the count (`RetryWait::Pending`);
- `pending_regrant` is the sequential regrant rule WS-F4.1 calls.

`tx_grants.rs` drives it under both executors, the harness standing in for the members.

#### The members' plans and their grants

The members' plans get their grants (ADR-020 H.2, H.3, H.5, H.7, I.5, I.6, I.8; WS-A10.2).
Inside an attempt
`admit_positions` installs a plan's requests as outside one (`plans::install_requests`, in the
round that advances the shared epoch for a shared region), but as transaction-local grants of the
transaction's age held by the invocations:

- each per-position grant records its position for D.3's decider (`set_grant_position`), and a
  closed child's validation is recorded in its witness (`validate_borrows_recorded`);
- a request that meets a pending count the transaction does not outrank retries the admitting
  attempt, which waits for the count (I.5);
- a member's default allocation lease, created inside its attempt, is marked transaction-local in
  the fresh-storage table (`set_default_class`), so its fresh storage excludes as an explicit
  lease's does, with no lease record.

**Holding and returning.** A member holds its position's leases from its materialisation and again
from each re-execution. Its grants return by the owner at its establishment
(`return_member_grants`), the operation's at its end, an abandoned operation's after every discard
(`return_operation_grants`), each return passing `#leaseReturned` in the owner's name. A sequential
lending's member installs its grant at its start, doomed by an older transaction's pending
registration or waiting out an ordinary waiter's.

**Returns and temporaries inside an attempt.** `leaseReturn` and `leaseTemporaryFootprints` are
transactional, with attempt functions:

- a member's return of its own transaction-local lease is deferred (`Attempt::deferred_returns`,
  its handle written under the undo log), completed at the establishment, undone by a
  re-execution or a discarded layer;
- temporary footprints over a lease of the transaction are recorded in the attempt
  (`Attempt::temporaries`) and die with the execution or layer that made them;
- over an ordinary lease both refuse with `TransactionEffectError`.

`RuntimeDiagnostics leases` answers the class `#transactionLocal` and the transaction's age as a
seventh field.

#### Failures of closed children

A closed child's failure lands where its receiving domain lives after the child's abort (ADR-020
F.2, F.5, F.6, G.4; §19.9: "after a child abort, they belong to the parent transaction"; WS-X2.1):

- **A layer's.** A layer's reservation is allocated at its entry in the enclosing label's chunks,
  and at its boundary the layer's own label is detached before the export. The description, the
  reconstruction built after the discard and the reservation delivered under exhaustion thus all
  lie in the enclosing attempt: an outer abort refuses them as surviving references, and a retry
  discards them with the rest.
- **A member's.** A member encodes its failure in its view, for the invoker's domain, under a
  report label of its own (opened above its label for the encoding, kept in its record until the
  hand-in, then in its contribution). The establishment of the failure relabels it into the
  parent's label, and an invalidation or abandonment discards it. A member has no reservation of
  its own, its aggregate entry falling back to the minimal record.
- **Arming.** The reservation is armed only when it is delivered: the export answers the tag and
  the origin in its `Export`, the boundary frame keeps them across a hold, and `deliver_reserved`
  writes them with the reason and the record, so an export that retries leaves the reservation
  unarmed.
- **Forwarding.** `outer` and `pass` of an exception whose handler lies below a layer's boundary
  are refused inside the layer, as below a transaction's (ADR-019 L.1, D33), and an export's read
  that cannot join the read set takes F.6's path at every boundary.

### The corpus's transactions

The corpus adopts transactions where a kernel structure updates several cells, with no runtime
change (ADR-019 H.3, Q.1; WS-C6.1):

- **`SharedDictionary`** runs each update — the bucket's new chain and the count — as one
  `Transaction atomic:`. It takes its enumerations from one read-only attempt that copies the
  bucket chains (immutable values) into an Array, whose commit takes no lock (D.5), before it runs
  any callback outside.
- **`SharedQueue`** keeps its one-producer, one-consumer protocol byte for byte and gains
  `AtomicSharedQueue`, a facade that runs the operations of a side of many inside
  `Transaction atomic:`. The mode is a Symbol in a cell after the two counters, which `on:` reads
  once, so every process builds the matching facade.
- **Polling.** A many-consumer `next` on an empty queue polls inside its attempt: the read set
  records the write counter once (the dedup filter), and the producer's write makes the next
  re-read's extension fail (D.3), which retries the attempt (B.6).
- **Nesting.** `Transaction`'s class comment is the corpus's account of nesting, `atomicNested:`
  and the transaction-compatible collections, and `Collection`'s states §20.12.3's latency
  consequence.

**The programming-model examples** run these paths as application code would (ADR-020 R.1, S;
WS-C7.1, WS-C7.2):

- **16–19** run the failure export on domain classes.
- **4**: a plan lends a slot of the owner's node to each callback, with an allocation lease into
  its region; a failed callback's insertion and node go with its discard while its siblings'
  commit.
- **15** runs `TreeBuilder`'s nested families under default leases and under a one-position
  collection's explicit root lease; a descendant's unhandled failure discards each level's
  contribution on the way out.
- **26** runs §20.13.2's all-at-once disjoint plan, a returned grant and a sequential lending
  inside a transaction.
- **24** runs members ahead of their turn: a long-running first invocation is held halfway while
  the second fails at once.
- **25** runs one batch under two schedules that establish two different sets of failures,
  reported in one position order.

In example 24, a watcher task reads the candidate failure in `RuntimeDiagnostics attempts` —
complete, `#failed`, nothing established — and the failure is established, the third invocation
cancelled and the aggregate delivered only after the first invocation's establishment, where the
same invocations outside a transaction are cancelled at once. Examples 24 and 25 force each order
by a schedule script and skip under a window too small for it (§20.12).

### The provisional-attempts view

The web tools show a transaction in progress only as diagnostics (§4.16.7; ADR-019 N, ADR-020 N,
ADR-008; WS-E6.1, WS-E7.1):

- **The snapshot.** `diag.attempts` reads one snapshot of `RuntimeDiagnostics attempts` and
  answers its records generically, through the readers of `diag.grants`, so fields appended later
  need no change of the tools. No `lifecycle.*` operation shows an attempt.
- **The Processes view** lists them under *Provisional attempts*, marks the processes of
  `diag.processes` that run one, and words a waiting shared-storage access in the wait chains with
  the processes' names, highlighting a cycle through it.
- **Families.** `RuntimeDiagnostics attempts` lists the members of a closed-child family beside
  the transactions: a member that runs, one whose candidate outcome is handed in and waits on
  `#turn` (read from its family's slot), and one that re-executes or abandons. A member names its
  parent's pid, its position, mode, state, candidate outcome and re-executions.
- **Counts.** The record of a family's parent carries the family's entry, counted under the
  family's slot lock and from its atomics; `TxFamily` keeps the invalidations and each position's
  re-executions for it, off every hot path. Every record also counts its process's
  transaction-local grants, by holder, from the ledger's live leases, and its open layers.
- **The tree.** `diag.attempts` answers the records as a tree, which the Processes view draws, a
  candidate outcome marked provisional until established (§20.12.1). Both selectors answer a
  process's `String` name as a copy, so that no snapshot reaches into a discarded attempt's chunks.

### Broader Level 0's release

Beside `Tx::commit` and `Tx::commit_with`, `Tx::release_level0` publishes one segment of a chain
([part 7](#resolution-release-and-recovery)) as ordinary writes (ADR-028 D.3, ADR-019 as amended;
WS-L2.1):

1. it locks each orec the segment wrote, with the chain's age;
2. it validates the segment's reads made after the chain's first buffered shared write;
3. it writes back and releases every orec at an ordinary version, without a tick of the commit
   clock (`NoTick`'s rule and ADR-006 hook 1's).

A failed step releases what it locked and answers the conflict, and the segment is recovered. The
release neither allocates nor reaches a safepoint, as a commit does (ADR-019 D.6), and its caller
compares the code epoch in the same step.

### The stage-5 and stage-6 gates

- **Stage 5.** The stage-5 rows are planned in `conformance/stage5-plan.toml` (docs/conformance.md
  "Stage 5 plan"). The conformance packages `Conformance-Transactions` and
  `Conformance-SharedAccess`, additions to five earlier ones, and the Rust row
  `mt-conformance/tests/tx_rows.rs` hold their tests, every one running (WS-A9.4). The stage-5 gate
  is one command, `scripts/stage5-gate.sh` (WS-D5's round 2).
- **Stage 6.** Every stage-6 row passes under both executors, under `MANYTALK_GC_STRESS` and over
  reference seeds 1..300. The stage-6 gate is one command, `scripts/stage6-gate.sh` (ADR-020 R.6;
  docs/conformance.md "The stage-6 gate"; WS-D6.2).
- **Opacity.** `FamilyLitmusTest` holds the family's opacity in the image (R.4): a member, head or
  candidate, that read `x` before a commit moved `x` and `y` re-executes at its next read of `y`,
  before it could act on the pair.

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

The compiler inlines the control messages a classic Smalltalk compiler inlines, with literal
blocks: the `ifTrue:` family, `and:` and `or:`, the `while` forms and `repeat`, `to:do:`, the
binding blocks and, since slice WS-K90, the `ifNil:` family — `ifNil:`, `ifNotNil:`,
`ifNil:ifNotNil:`, `ifNotNil:ifNil:` — as in Pharo and VisualWorks (ADR-004's amendment). An
inlined `ifNil:` form is an identity test with nil, `dup pushNil sendSpecial ==` and a jump, and
sends no message, so an override of these selectors is reached only by a send with a block held
in a variable or by `perform:`. The not-nil arm's parameter binds the receiver as a binding block's
parameter does: `x ifNotNil: [:y | body]` is `(x == nil) ifTrue: [nil] ifFalse: [[:y | body] value:
x]`, `x` evaluated once. The form allocates nothing: before the slice each such site made a
closure and materialised its frame's context, a third of the suite's allocated words under the
reference executor and about two thirds of an idle MCP endpoint's polling. The test of a non-nil
receiver is a send of `==` (the special selector's fast path answers equal words and two
immediates only), in the interpreter and in compiled code alike, so an override of `==` is reached
as by any `== nil` (ADR-036's notes of slice WS-K90 hold a nil fast path as the follow-up).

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
- **Invocation environments** (ADR-011 D.1 and its amendment of slice WS-K91). A safe callable's
  read-only template records `(level, index, value)` per capture; an invocation runs in an
  environment of synthetic `Context`s, one per captured scope level. A template that snapshots a
  cell gets a fresh environment per invocation (§6.9.4's private cells), as a one-shot callable
  (a child's, a fork's) does. A template of immutable bindings only — the common case since
  temporaries are assign-once bindings (ADR-012) — gets one environment, built with the template
  (`safe_callable.ENVIRONMENT`), read-only and of no process, which every invocation shares,
  across processes and workers, allocating nothing: the verifier's manifest rule guarantees no
  code stores into it, and no reflection reaches it (§6.8.2, §6.9.7).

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

A class's `SUBCLASSES` Array holds its direct subclasses in link order, then nil spare room
(WS-K81; the size audit's F20). A publication stores the new class at the count under the world
stop, or, when the Array is full, moves the entries into one of twice the count allocated before
the stop. Nothing unlinks: a removal and a new version leave the old class linked. `subclasses`
answers a fresh exact copy of the counted entries, and a saved image holds exact Arrays
(`mt_boot::save_heap`), so the spare room never shows.

An existing class is never unsealed; a header change beyond comment, category, package and added
class variables is a new version.

**Lookups and walks that stay linear in the image** (WS-K76; the size audit's F7, F17):

- **The globals table** keeps its keys sorted by name in byte order. The builder writes them so,
  and `globalAtPut` and `classBind` insert at the sorted place. Each key is the interned Symbol
  of its name, one key a name. A completed Symbol made by `Symbol basicNew:` is bound as the
  interned Symbol it is `==` to, and an uncompleted, mutable one is refused. The interpreter's
  lookups are binary searches: `Smalltalk at:`, `includesKey:` and `bindingAt:`, `at:ifAbsent:`
  (one search where it made two), and `Interpreter::global`, which the runtime's own signals
  read. Since WS-K81 so are the live compiler's (F21): `mt_boot::ImageView::global_binding`, and
  the compiler's scope `mt_boot::ImageGlobals` asks the table for each name a compilation meets
  instead of a copy of every name. The insertion still shifts the later entries, one shift under
  the stop (F20).
- **`Smalltalk boundClasses`** answers the classes bound to their own names in one pass (the
  primitive `globalBoundClasses`). The tools' walks of `Smalltalk keys`, with a lookup per key,
  were quadratic in the globals.
- **`Smalltalk allClasses`** answers the runtime's list of the linked classes sorted by name
  (`mt_interp::class_order`; the primitive `linkedClassesByName`). It holds class indices, so it
  needs no root, in `World` under a lock never held across a safepoint. It is kept per
  code-modification epoch and class-table length. Every publication, new version and rebinding
  advances the epoch, and a class's name is written once, when its class object is made.
- **`classNamed:`** of a name no global binds searches the same list (`linkedClassNamed:`) where
  it walked every class.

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
| `NumberParts` | numeric literals exactly as the Rust lowering builds them (floats, decimals) |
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
  `mt_compiler::codegen` does: the special selectors, the inlined control forms (the `ifNil:`
  family since slice WS-K90) and binding blocks with their loop-capture exclusions, cascades,
  brace arrays, pragmas and primitives, `maxStack`, the capture manifests of §6.8.3. It enforces
  ADR-004's policy at the generator's points.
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
  *promotion* ([part 4](#ahead-of-their-turn-candidates); ADR-022 A.5), and
  its *segment* is §23.1's, never a layer's log range (ADR-028 A.6).
- **Where it was built.** Slice M8.0 built the vocabulary, nothing of which speculates, and slice
  WS-L1.1 the mechanism (ADR-022 "Implementation notes of slice L1.1"). Each subsection below
  names the ADR-022 sections and slices of its part.

### Restricted Level 0

#### The flag and the modes

See: ADR-022 A.1–A.2, C.4; M8.0.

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

See: ADR-022 C.5–C.8; WS-L1.1.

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
- **A record for every candidate** (ADR-029 K row 6's replacement rule; WS-K69). The records sit
  in two-way sets chosen by the class index and the selector. A method that may be a candidate
  always gets one: in a full set it takes the way of a record no send has used since the set's
  last eviction, else of the record that keeps least that nothing else keeps, a lasting
  suppression first, then the shorter countdown. The evicted lesson, its zero-overlap run
  included, goes to the shared table for its method's next placement. Before, such a method was
  never a candidate on that worker, so candidacy depended on the class count (at 654 classes
  seven scripted `Conformance-LevelZero` tests hung).
- **Tables of the image's size** (WS-K82; the size audit's F3 to F5). When the session opens the
  interpreter counts the image's methods and gives each worker a method record and a site record
  per four of them, and the shared table a word per method, each rounded up to a power of two
  (4 096 records and 16 384 words for today's image, 131 072 and 524 288 for 300 000 methods;
  1 024 and 4 096 at the least). The shared table's sets are two-way, a newcomer taking the way of
  the lesson worth least. The sizes are fixed for the session: code loaded at run time keeps
  them. The same image gives the same sizes, so a seed's trace stays put. The reset moves stamps —
  the predictor's on its records, the generation's 15 bits on the shared words — instead of
  emptying tables that grow with the image.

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

ADR-028 was accepted as built (D77). Under `--level0=broad`, beside `restricted` and off by default
(A.2), the speculative callee stays restricted Level 0's: the guards, the summary, the predictor,
deferred references on the issuing frame alone. Unlike restricted Level 0's, the continuation does
not stop at a store: while its process has live attempts it runs on as a **chain** of **segments**,
one per attempt, each from its attempt's issue to the next (B.1). The chain is
`mt_interp::level0_chain` (WS-L2.1).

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
`docs/library-audit.md`, L1a), and a fourth is `copy`'s test for a shared receiver (WS-K72; D178;
"Copies" under the shared regions). They are appended at the end of the table, so that no row's
index moves.

- **`objectIsInRegion`** (WS-K75; D180), `Object >> basicIsInRegion`, answers whether an object
  is an identity object whose tag names a region's subdivision — the caller's, another
  execution's, region 0's or a shared region's —, a header read with no authority asked:
  `deepCopy` copies such an object (unless its class opts out) and answers every other one as
  itself, its read failing at the barrier when the caller may not read it. It takes the row of
  `objectIsOwned` (WS-L1a, WS-K73's `mt_authority::holds_as_own`), never released, which asked
  whether the caller held the object as its own. `deepCopy` keeps sharing and cycles through
  `DeepCopies` ("Deep copies" under the shared regions). The hashed collections, the weak ones
  included, rebuild from their members' copies, whose hashes are their own.
- **`objectIsShared`** (WS-K72; D178), `Object >> basicIsShared`, answers whether an object is
  region 0's or a live shared region's (`mt_authority::shares`): `copy` takes such an object's
  copy inside `Transaction atomic:`, and `deepCopy` walks its whole graph inside one.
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
([part 4](#system-services-and-the-web-listener-as-actors)).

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
  code-modification epoch that tells whether it is exact starts again in every session. Since
  WS-K76 the build reads the bound classes in one pass (`Smalltalk boundClasses`), linear in
  the classes and their selectors, where a lookup per global made it quadratic.
- **Upkeep.** Every change the one writer applies maintains it in place, each advancing the epoch
  by a number the manager knows. Any other modification leaves the index at its old epoch, and the
  next query walks the classes again, so every answer is the image's at the manager's turn.
- **Senders** are found by a walk over the indexed methods' literal frames, a block's included. A
  selector the compiler inlines or sends by `sendSpecial` is named as such, since no literal
  records its sends.
- **Paging.** The browser's method menu pages both lists (100 rows a page).

**The pane menus** (WS-E10.1). Every list of the browser has a menu. Three `code.*` operations
serve them, read in the session's own process and changing nothing but through the one writer:

- `code.findClass` takes the classes bound to their names (`Smalltalk boundClasses`, one pass
  since WS-K76) and reads their names in place, matching by prefix, by capitals and by
  substring.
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

- **The classifier.** `PackageManager classify:against:`, a request that changes nothing, compares a
  header with the class's reflective state row by row (§28.6.1; ADR-021 C.4; the comparison B.4's
  headers leg makes, the type through WS-E8.4's `Behavior >> instanceShape`). It answers a
  `Classification`: `#noChange`, `#ordinary`, `#descriptorChanging` or `#refused`, the properties
  that decide it, `newVersionPossible`, and the subclasses that prevent one.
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
inspected objects (ADR-021 D.3; WS-E8.3): at most 64, the least recently handed out released beyond
the bound, a handle never reused.

**Who holds them.** Under `serve` a session is durable, and its evaluator actor, a `ToolEvaluator`,
holds the inspector's handles and objects (WS-E9.0). `ToolSession class >> evaluatorOperations`
forwards `eval.evaluate`, the `inspect.*` operations and `diag.owner` to it, and each is answered in
one of its turns. Only a session built without `serveAs:token:queue:control:` — one the tests or
another package build over a connection of their own — keeps them as a root of its connection's
task and reads them in its own process.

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
- **Authority.** Every read is an ordinary read under the authority of the evaluator's turn (of the
  session's own process without `serveAs:token:queue:control:`), through the access barrier, so an
  object another principal owns, or one a live grant suspends, answers `notReadable` and nothing of
  its contents (§28.2).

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

See: ADR-022 J row 9, N.3; D43; WS-E9.2.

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
  directory's packages (`mt_net::sources`; [part
  4](#system-services-and-the-web-listener-as-actors)).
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

#### Waiting without polling

The endpoint's loop (`serveFrom:`, `McpHttp >> serveRound`) and each workspace's durable session
(`ToolSession` over an `McpChannel`) wait for an event or their next deadline instead of sleeping
20 ms between rounds (D189's M0; slice WS-K89; ADR-035's notes of the slice):

- **The protocol.** A round reads the process's event count, looks at every input, and with
  nothing to do waits with the count it read (`Processor awaitEventAfter:forMillis:`).
- **The signals.** Each input is a queue or a cell the waiter watches (`SharedQueue >> watchPuts`,
  registered before its producer holds it), a future it watches (`Future >> watchSettlement`, a
  workspace's front process and a session's evaluator answers), or the host's line channel, whose
  feeder signals the serving process.
- **The deadlines** are the endpoint's `nextDeadline` — idle closes, call limits, progress,
  approvals, tasks, closing graces, the floor while read-only — and a session's grace.
- **The backstop.** No wait lasts over a second; a backstop wake looks at every input without
  allocating, and work it finds that no signal announced is a missed wake, counted and named on the
  Transcript. A quiet image with a workspace open wakes about twice a second (the endpoint's and
  the session's backstops) and allocates nothing; until 0.8.1 it woke 37 to 90 times a second and
  allocated 240 to 306 million words an hour (ADR-035's notes of the slice).

A browser tab's session and an HTTP exchange's connection task still poll their sockets, and an
idle parallel executor still looks for work every 2 ms.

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

See: ADR-035 K.2, K.3; D140; WS-MV1.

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

See: ADR-035 K.4; D140; WS-MV3.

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

See: ADR-035 K.7, K.8; D140, K6 (b), K7 (a); WS-MV5.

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
