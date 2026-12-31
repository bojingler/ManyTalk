# ADR-009: Bootstrap in phases and a ManyTalk-native corpus

Status: Accepted (the administrator's approval 2026-10-17)
Date: 2026-10-17
Spec: §33 (the corpus is designed for these semantics rather than inherited), §4 (ownership
domains), §4.14 (shared storage), §6.9 (safe callables), §9–12 (explicit and structured
concurrency), §13–15 (actors), §16 (transactions), §19.11 (escape schemas), §28.6 (value
evolution), §34 (implementation sequence)

## Context

Decision D2 made the image a pure product of the Rust-hosted compiler and image builder. The
first milestone exposed two consequences:

1. **The builder cannot run Smalltalk.** Image-resident shared state — the `#globals` instances
   such as `Transcript`'s listener list, any class-side cache — is left uninitialised, and the
   host improvised an initialisation at `manytalk run` start. Initialising from an ordinary
   process does not even work: objects a process allocates belong to its own region (ADR-002), so
   every other process gets `OwnershipError` when it touches them.
2. **The stage-1 corpus is a classic Smalltalk-80 kernel.** ManyTalk's distinctive facilities —
   ownership domains, values, safe callables, structured concurrency, actors, transactions, escape
   schemas — appear in conformance tests and the web server, but the kernel itself does not yet
   profit from them.

The request behind this record: rework the bootstrap plan so that the corpus profits from
ManyTalk's specific features — in how the image comes to be and in how the kernel is written.

## Decision 1 — The bootstrap has three phases, each a product of the previous

| Phase | Runs in | Produces | Status |
|---|---|---|---|
| **1. Lowering** | Rust (`mt-compiler`, `mt-boot`) | the pre-boot heap: classes, methods, literals, value descriptors, globals bound | done (M1b) |
| **2. In-image boot** | ManyTalk, inside `manytalk build` | the post-boot image: `Smalltalk bootstrap` has run in the privileged boot process | M1 (this record) |
| **3. Self-hosting boot** | ManyTalk | packages compiled and installed by the in-image compiler, in parallel; parcels loaded as transfer units | M4 onward, M7 fixpoint, M10 parcels |

Phase 2 in detail: after lowering, `manytalk build` starts the interpreter on the fresh heap,
creates the boot process whose allocation domain is the image-shared region
(`Interpreter::new_shared_process`, ADR-003), sends `Smalltalk bootstrap` and runs it to
completion, then saves the image. `SystemDictionary >> bootstrap` is ordinary corpus code
(`corpus/System/SystemDictionary.class.st`):

- `bootstrapGlobals` sends `initialize` to the instances the builder created for the `#globals`
  declarations, so their state is allocated in shared storage that every later process may read;
- `bootstrapClasses` runs the class-side `initialize` of every class that defines one
  (superclasses first) — the place for class-side constants and caches from now on;
- `bootstrapCheck` verifies invariants a saved image must satisfy.

Rules: build-time initialisation logic lives in the corpus, never in Rust; the host performs no
initialisation at `run` start; the boot runs in one process and is deterministic, so two builds
stay byte-identical; the corpus hash that `verify` checks covers the boot code; `inspect` reports
whether an image is pre- or post-boot; a conformance test boots a pre-boot heap and checks the
invariants. The boot process is privileged (it allocates into the shared region), so `bootstrap`
stays small and reviewed.

Phase 3 reuses the same mechanism: once the corpus contains the ManyTalk compiler (M7 fixpoint),
`bootstrap` compiles and installs packages itself — with `parallelCollect:` under a task scope
from stage 4 — and later loads parcels as transfer units (§4.17–4.20, M10). The Rust compiler
remains the stage-0 compiler for the kernel and the oracle of the fixpoint test.

## Decision 2 — Principles of a ManyTalk-native corpus

- **P1 Shared state is shared storage.** State reached through a global is never a process-owned
  object: `#globals` instances are initialised by the boot process in the shared region (M1);
  state with concurrent writers becomes `SharedStorage` (§4.14, M2) or an actor (§13, M3) —
  `Transcript` becomes an actor whose `show:` is an asynchronous send and whose `addListener:` is
  a request; compound updates of shared structures use `atomic:` (M5).
  *Amended 2026-10-17 (ADR-011 E.3):* enforced from M2 — a write into region 0 (a global binding, a
  class-side slot, a slot of a `#globals` instance) is boundary validated and rejects a
  process-owned reference with `BoundaryViolation`, so a class-side cache or a global holds values,
  read-only objects, protocol objects and objects the boot process allocated, never a
  process-owned object; lazily built class-side caches are built in `bootstrapClasses` or live in
  `SharedStorage`. M1's `Transcript addListener:` storing a process-owned block into a shared
  `OrderedCollection` is exactly what this rejects (ADR-011 H.5 replaces it).*
- **P2 Immutable by default.** Data that crosses processes is a value (`String`, `Symbol`,
  `ByteArray`, `Association`, `Interval`, `Fraction`; later `Point`, `Rectangle`, `Date`, `Time`,
  `Message`) or a read-only literal; identity collections stay process-owned. An indexed value
  collection (`ValueArray`) follows once `mt-values` completes indexed pointer values.
- **P3 Blocks that cross processes are safe callables or follow capture plans** (§6.8–6.9):
  predicates and sort blocks offered to parallel protocols are `SafeCallable`s; `TestRunner`,
  the parallel collection protocols and the web tools use `snapshotting:` explicitly.
- **P4 Concurrency is structured inside the corpus.** `Collection` gains `parallelCollect:`,
  `parallelDo:`, `parallelFold:` (withdrawn 2026-10-19, ADR-018), `parallelReduceFixed:` and `parallelCollectTransfer:` with
  authority plans (stage 4) and the kernel uses them; `TestRunner` runs one task per test under a
  `TaskScope` (M4; independent `Task`s with `awaitOutcome` as the M2 step); the web server runs a
  task per connection (M2) and an actor per listener and session (M3); the in-image compiler
  compiles packages in parallel (phase 3).
  *Amended 2026-10-17 (ADR-011 H.5):* the M2 row of the roadmap's corpus table reads
  "`SharedStorage`-backed `SharedDictionary` for the web session table (single writer) and
  `SharedQueue` for transcript fan-out" instead of a Transcript listener registry in shared
  storage — a multi-writer registry cannot be built safely from M2's facilities alone (no
  compare-and-swap, no actor).*
- **P5 Ownership-aware builders.** `StringBuilder` and `ByteBuffer` grow inside the owner's
  allocation domain (already); graph builders use allocation leases and temporary footprints
  where the specification prescribes them (§4.21–4.23) — the required examples become kernel
  patterns, not only tests.
- **P6 Failure export everywhere.** Every kernel exception declares an escape schema (done);
  `TestResult` records safe failure descriptions obtained through `awaitOutcome` (M2) instead of
  exception objects.
- **P7 Reflection respects descriptors.** Tools classify class-header edits through the §28.6
  workflow (M7).

## Decision 3 — Level 0-friendly code, reconsidered class concepts, deferred compatibility

Added 2026-10-17 at the administrator's request. The corpus is **not an import of the Standard
Smalltalk library**: every class concept is reconsidered from the ManyTalk perspective and methods
are written so that the later stages — Level 0 ordered speculation above all — can profit from them.

- **P8 Level 0-friendly methods.** Restricted Level 0 (§21–26, ADR-006) speculatively executes
  sends whose checked effect summary is *pure computation* or *immutable read* (§30.1) and whose
  operands are resolved; everything else is a barrier or must wait. Kernel code therefore keeps
  computation pure wherever it can: it operates on values and read-only data, returns new values
  instead of mutating arguments, separates pure computation from the managed writes that publish
  it, and keeps hot paths free of barriers (§22.4–22.6: no observation of futures or lifecycle
  state, no cancellation requests, no synchronisation, no reflection, no diagnostics, no external
  effects, no `thisContext`, no dynamic-binding or process-local reads inside computational
  methods). Methods stay small so their effect summaries stay precise, primitives declare their
  effect category exactly (`corpus/PRIMITIVES.md`), and unknown effects are avoided because §30.2
  forces the conservative choice on them. A method's effect profile is part of its design, named
  in its comment when it is not obvious.
- **P9 Reconsidered class concepts.** Each area is redesigned from the ManyTalk perspective while
  keeping the well-known class and method names: numbers as one canonical privileged domain;
  strings, symbols and byte sequences as values with owned builders (`StringBuilder`,
  `ByteBuffer`) instead of mutable strings; the two collection roots (owned `Collection`,
  immutable `ValueSequence`) with shared variants on `SharedStorage`; streams as positionable
  readers over values and owned writers, with pure `collect:`-style pipelines preferred in kernel
  code; exceptions with escape schemas and in-domain resumability; `Transcript` as an actor;
  `Smalltalk` as shared bindings; `Processor` as a runtime-protected object; time and entropy as
  external-effect interfaces with value results (`Date`, `Time`, `Duration` as values; a
  process-local generator distinct from `EntropySource`, §30.4); concurrency only through the
  spec's facilities (no `Semaphore`, `Delay` or `fork` in the kernel).
- **P10 Modernisation with familiar names.** Where a well-known protocol has a clearer modern
  form, the kernel provides the modern form under the familiar names (`detect:ifNone:`,
  `at:ifAbsentPut:`, `ifEmpty:ifNotEmpty:`, `sum`, `max`, `join:`, `format:` are candidates),
  keeping application code recognisable while the semantics are ManyTalk's. The decision per
  protocol is recorded in `docs/use/compatibility-plan.md`.
- **P11 Compatibility is a parcel, deferred.** Bridges that re-create classic behaviour the kernel
  deliberately does not have — mutable strings and literal arrays, `Symbol`/`String` equality,
  classic process primitives, `become:`, permissive compiler modes for legacy code, and the like
  — live in a separate **compatibility parcel** (`Compatibility-*` packages, M10), never in the
  kernel, and their implementation is deferred. `docs/use/compatibility-plan.md` is the running plan:
  whenever a work stream meets a compatibility question it appends a row (classic behaviour,
  ManyTalk behaviour, bridge idea, status) and moves on.

*Amended 2026-10-23 (ADR-021 F.7, slice C8.0):* the review items of this decision gain **the two
roots of `Object`** (Foundation §1): a class is a subclass of `IdentityObject` or `ValueObject`,
never of `Object`; a class-side-only helper with a pure protocol is an abstract value class
(`#superclass : #ValueObject, #kind : #abstract`), one whose protocol is external effects or
mutation of its arguments an identity class, and an immutable object compared by content a value
class (`#kind : #value`, `#fields`, factories over `basicNew` and `complete`). Slice C8.0
re-parented the 42 direct subclasses of `Object` the administrator found on 2026-10-23 to the homes
of ADR-021 Appendix A (34 identity, 6 abstract value, `SessionToken` and `WebSocketFrame` as values)
and added row `R-1-01` (`Conformance-Execution.ObjectBranchesTest`); the boot planner's refusal of
a third root is WS-B7.1's.

## Amendment (ADR-014, 2026-10-17)

The boot phase ends by sealing class-side state: `Smalltalk bootstrap` runs `bootstrapGlobals`,
`bootstrapClasses`, then `bootstrapSeal` (every class variable and class-side instance variable
not declared `var`, and the `#globals` bindings of the package manifests, become read-only), then
`bootstrapCheck`. Class-side state of the native corpus is therefore boot-time constants; mutable
system state lives behind services (ADR-014 §5), which from M3 are actors that can be saved idle
in the image.

*Implemented 2026-10-17 (WS-B4, ADR-014 implementation notes):* `bootstrapSeal` sends
`privateSealClassSide` to every class (`Object withAllSubclasses`) and `privateSealGlobals` to
`Smalltalk`; both reach the privileged primitive `bindingsSeal`, which only the boot process may
run — its home region is the image-shared region, the same privilege that lets it allocate shared
storage. Every global binding is sealed, the class names included, not only the `#globals`. Two
builds stay byte-identical.

## Amendment (ADR-021: phase 3 reached as a mechanism and an acceptance test, not as the build, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record, **a departure recorded** (ADR-021 B.3; the administrator's
decision D37, question 14: the fixpoint only in 0.1): phase 3's "packages compiled and installed by
the in-image compiler, in parallel" and "once the corpus contains the ManyTalk compiler (M7
fixpoint), `bootstrap` compiles and installs packages itself" are not how 0.1 builds its image.
`manytalk build` keeps Rust lowering as phase 1 (about 20 ms, against seconds through the
interpreter), runs the boot phase and saves; the in-image compiler (`Kernel-Compiler`, WS-B6) is
**proven at the bootstrap fixpoint** — `manytalk verify --fixpoint`, every method recompiled in the
image and compared slot by slot with the installed one (B.4), the methods of a package as the
callbacks of one plain `parallelCollect:` (B.5, ADR-018 F.7) — and **used** by the browser's save
and the new-version workflow through `PackageManager` (C.2, C.5); D2 ("in-image recompilation yields
byte-identical bytecode, checked by `manytalk verify`") is met either way, and a `build
--self-hosted` that recompiles and reinstalls the corpus before saving is deferred (a round-2 slice
of WS-B6 if the administrator asks later). The ManyTalk-native table's M7 row ("`Smalltalk
bootstrap` compiles the corpus with the in-image compiler (fixpoint)") reads the same way; P7 is
delivered by ADR-021 C.4–C.5 (the classifier and the new-version workflow); Decision 3's review
items gain the two roots of `Object` (F.7: a class is a subclass of `IdentityObject` or
`ValueObject`, never of `Object`; a class-side-only helper with a pure protocol is an abstract value
class). The Rust compiler stays the stage-0 compiler for the kernel and the oracle of the fixpoint
test, as this record keeps it.

*Declared in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* `compilerCompile`
(B.1) compiles a method's source in a class's scope with the Rust compiler through the boot's own
lowering and installs nothing — the method twin of `compilerEvaluate`, which the browser's save
uses until WS-B6.3 switches `Compiler compile:in:classified:` to the in-image `MethodCompiler`.

*Reached in slice WS-B6.3 (2026-10-24; ADR-021 "Implementation notes of slice B6.3"):* phase 3 as
the acceptance test — every method of every class of a fresh image, package by package, each
package's methods compiled in the image as the callbacks of one `parallelCollect:`, equals the
method the Rust build installed: 0 differences over the whole corpus (about 5 900 methods and 6 600
blocks), in about 20 s under the parallel executor on 15 workers and 80 s under the reference
executor in release (`manytalk verify <corpus> <image> --fixpoint [--parallel]`). As the
mechanism, `Compiler compile:in:classified:` — the browser's save — compiles in the image since this
slice; `compilerCompile` stays as its Rust twin (`Compiler primCompile:in:classified:`) for the
tests that compare the two.

## Amendment (ADR-022: P8 measurable, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: P8 becomes measurable (B.4): `manytalk
inspect`'s census line (`speculable methods: N of M`, slice B8.1) and `RuntimeDiagnostics
levelZero`'s counters.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):*
`mt_bytecode::summary::candidacy`, the function the census line calls, and `RuntimeDiagnostics
levelZero`, whose counts are 0 until WS-L1.1; the boot phase never speculates — `build` refuses
`--level0`, given before the command as after it.

## Amendment (ADR-035: an application's build over several roots, its load step, 2026-11-19)

ADR-035 (Claude Code with a running image, for application development; its questions decided by
the administrator on 2026-11-19, D119) amends Decision 1 for an application's image (B.3, B.7):

- **Several roots.** `manytalk build` reads the kernel's corpus and an application's sources root
  (`--project <dir>`, or `build <corpus-dir> <root>… -o <image>`) and orders their packages
  together by their requirements, the kernel's first in their own order; a package name or a method
  two roots define is an error. The kernel's own build is one root and does not change: the same
  corpus gives the same bytes. The corpus hash is the one definition over the packages of every
  root in their load order, so `verify` proves both roots of an application's image.
- **The image is written atomically**: to a temporary file beside its target, flushed and renamed
  over it, so that no reader loads half an image; one plain write before.
- **Phase 2 boots the kernel alone, and a load step follows it** (B.7 (a), question 5): phase 1
  lowers the plan without the application's methods; phase 2 runs `Smalltalk bootstrapExcept:`
  with the application's class names, which initialises and seals the kernel's classes and the
  globals and sends no message to an application class; then, in ordinary processes and from the
  host — never in the privileged boot process —, the load step installs the application's
  methods, builds its classes' `local`, `dynamic` and `once` facilities as `classDefine` builds a
  run-time class's (ADR-021 C.8 (a′)), runs their class-side `initialize` in the packages' load
  order under ADR-011 E.3 as a run-time class's, and seals their class sides; the image is saved
  after it. The privilege Decision 1 gives the boot stays the kernel's: "Nothing of the
  application's runs in the privileged boot", and a built application class and one defined in
  the image follow one rule.

*Implemented in slice WS-AP1 (2026-11-19; ADR-035's implementation notes of slice WS-AP1).*

## Consequences

- `manytalk build` = lower → boot → save; `run` initialises nothing; `test` drives one process
  per test from the host until M2 moves the runner into the corpus.
- Work stream C adds, per milestone, the ManyTalk-native rewrites listed in `docs/maintain/roadmap.md`
  ("ManyTalk-native corpus"); work streams A and F deliver the facilities those rewrites need in
  the same milestone; work stream B owns the boot phase in the builder.
- The image format is unchanged; an image additionally records whether the boot ran (a flag bit,
  ADR-005 amendment).
- Decision D2 (self-contained bootstrap, sources are the truth) stands; this record changes how the
  image is *finished*, not where it comes from.
- Corpus reviews check Level 0-friendliness (P8), the familiar-names rule (P10) and, since ADR-021
  F.7 (2026-10-23), the two roots of `Object` the way they check class comments; compatibility
  questions are logged in `docs/use/compatibility-plan.md`, not solved in the kernel.

## Migration from the current state (M1)

1. Corpus: `SystemDictionary >> bootstrap` with `bootstrapGlobals`, `bootstrapClasses`,
   `bootstrapCheck` (this record).
2. Builder: run the boot phase in `manytalk build`, set the post-boot flag, report it in
   `inspect`; remove the host-side initialisation from `run`.
3. Conformance: a test that boots a pre-boot heap and checks `Transcript` is usable from a second
   process; `manytalk run --eval 'Transcript show: ''hi''; cr. 42'` prints `hi` and `42`.
4. Roadmap: the per-milestone table of kernel protocols that adopt ManyTalk facilities.
