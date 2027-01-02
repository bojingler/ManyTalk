# ADR-005: Bytecode set and image format

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended")
Date: 2026-10-17
Spec: §2.1 (image identity domain), §1.7–1.8 (descriptors and domains persist), §19.11.2
(schema tag identity persists), §28.3 (code-modification epoch), §29 (relocation), §33 (corpus
is a build artefact of sources, decision D2)

## Context

The VM needs a compact, verifiable bytecode that the Rust-hosted compiler emits and the
interpreter executes, with safepoints where the scheduler, GC and quiescence handshake need
them (ADR-002, ADR-003), and an image format that preserves everything the specification says
must survive save and restore.

## Decision

### Bytecode

A stack-based set, one byte opcode with optional operand bytes, grouped as:

| Family | Instructions | Notes |
|---|---|---|
| Push | receiver, `self`, `super` marker, `nil`/`true`/`false`, literal, instance variable, temporary, outer temporary (scope level, index), `thisContext` | `thisContext` produces a lazy `ContextRef` |
| Store / pop-store | instance variable, temporary, outer temporary | every store is routed through the access barrier and the epoch store hook (ADR-002, ADR-006); stores into argument slots are rejected by the verifier |
| Send | send (literal selector index, arity), super send, special-selector sends for arithmetic and comparison with fallback to ordinary send | a send is a safepoint |
| Control | jump, jump-if-true/false, backward jump | a backward jump is a safepoint |
| Return | method return, block return (local), non-local return (`^` inside a block) | non-local return checks the home descriptor (`CannotReturn`) |
| Closure | create block (CompiledBlock literal index, copied values); the block's capture manifest is a literal of the CompiledBlock | inlined binding blocks and `ifTrue:`-family blocks compile to control flow, not closures |
| Primitive | method header field, not an instruction; every primitive carries its effect category (§30.1) | |

A verifier shared by compiler, image builder and runtime checks stack depth, literal indices,
scope levels, jump targets, argument-store rejection and manifest consistency before a method is
installed. Exact opcode numbering is fixed when codegen lands and recorded in an amendment.

### Image format (`.mtimage`)

Little-endian, 8-byte aligned segments with a table of contents:

1. **Header**: magic, format version, bytecode version, hash salt (§1.7.5), corpus content hash
   (for `manytalk verify`), flags.
2. **Protected metadata**: class table; region and subdivision tables (ids only, never
   addresses); `IdTable` and ID generator state (48-bit high-water mark, bijection key, abandoned
   blocks are not recorded — they are simply never reused); value descriptors and equality
   domains (incl. the privileged numeric domain descriptor and its version); escape-schema
   descriptors with tag identities; code-modification epoch; ledger capacities.
3. **Heap**: objects with both header words; loaded by a copying relocation pass that rewrites
   references and rebuilds `IdTable`.
4. **Symbol table**.

Images are saved only at quiescence through stage 6 (assumption A7): no runnable processes,
open transactions, live leases or escrow endpoints; persisted stacks and ledgers come later.

## Implementation notes (M1a image format, 2026-10-17)

`mt-heap::image` implements the format: header = magic `MTIMAGE\0`, format version 1, bytecode
version, hash salt, 32-byte corpus content hash, flags, segment count and a table of contents of
(kind, offset, length); segments: protected metadata (saved base, `nil`, image root, ID
high-water mark and bijection key, per-worker hash-stream states, immediate classes, class
table, persisted roots, sorted `IdTable`), heap (a chunk directory of `(start, top)` pairs
followed by each chunk's words), and a one-word symbol-table placeholder. `save` refuses with
`AttemptOpen` while any attempt chunk is open (assumption A7), collects first so the image holds
only live objects, then writes. `load` validates everything — object walk, every reference hits
an object start, no deferred references, HAS_ID ⇔ `IdTable` entry, no collector bits, chunk
directory, no trailing bytes — before a copying relocation pass into a fresh heap at the caller's
base. Mutator chunk sizes are capacity-relative and copier chunk sizes bound-relative, so a heap
and its restored image lay objects out identically (tested word for word).

## Implementation notes (M1b bytecode and boot plan, 2026-10-17)

`mt-bytecode`, `mt-compiler` and the heap-independent half of `mt-boot` fixed the following:

- **Opcode numbering** (`BYTECODE_VERSION = 1`): push 0x00–0x09, store 0x10–0x13, pop-store
  0x18–0x1B, `popBindTemporary` 0x1C, sends 0x20–0x22 (`send`, `superSend`, `sendSpecial` with 14
  special selectors `+ - * / // \\ < > <= >= = ~= == ~~` and ordinary-send fallback), jumps
  0x30–0x33 (u16 little-endian distances from the end of the instruction), returns 0x40–0x42,
  `createBlock` 0x50, `pop`/`dup` 0x60/0x61, `ext` 0xF0 (extends the next instruction's byte
  operands to 16 bits). Safepoints: `send`, `superSend`, `sendSpecial`, `jumpBackward`.
- **Additions to the planned table**: `pushGlobal` / `storeGlobal` / `popStoreGlobal` — globals
  and class variables are binding literals (`Literal::Global`, `Literal::ClassVariable`) so their
  stores route through the access barrier (ADR-006 hook 1); and `popBindTemporary`, the only
  writer of `TempKind::Binding` slots (inlined binding-block parameters and `to:do:` loop
  variables). The verifier rejects any store into an Argument or Binding slot, own or outer, and
  any bind into a non-Binding slot; methods and blocks carry `temps: Vec<TempDecl>` with kinds so
  the runtime can reject reflective stores into those slots too.
- **Closures** copy nothing (`createBlock n 0`; the `copied` operand is reserved); every outer
  access is `pushOuterTemporary level index` through the outer-context chain. Manifests list
  exactly the outer slots a block or its nested blocks use, plus `self`; the verifier checks
  exactness.
- **Compiled-code slot layout** (`mt_bytecode::layout`): a `CompiledCode` object has ten header
  slots — method: NUM_ARGS, NUM_TEMPS, MAX_STACK, SELECTOR, CLASS, PRIMITIVE, BYTECODES, TEMPS,
  PRAGMAS, SOURCE; block: NUM_ARGS, NUM_TEMPS, MAX_STACK, HOME_METHOD, HOME_DEPTH, CONTAINS_NLR,
  BYTECODES, TEMPS, MANIFEST, SOURCE — followed by the literals from slot 10; bytecodes live in a
  separate `Bytes` object (ADR-001 implementation notes). Integers outside ±2^62 lower to
  `LargeInteger` byte objects. (Amended by bytecode version 2 below: eleven header slots, the
  literals from slot 11.)
- **Image root**: a special-objects array with the indices Nil, True, False, Smalltalk,
  ClassTable, SymbolTable, EntryPoint (`mt_boot::SpecialObject`); the builder hands out root-set
  handles rather than oops because collection may run inside any allocation (ADR-003), and drops
  its root set before `Heap::save` so everything hangs off that array.
- **Corpus content hash**: SHA-256 over package, class and extension names and file texts with
  length prefixes, in load order, path-independent (`BootPlan::corpus_hash`); `image_meta` fills
  `ImageMeta { bytecode_version, corpus_content_hash, flags }`.
- **Primitive effects**: a pragma `effect:` or the `GlobalScope::primitive_effect` table; both
  present and different is an error; absent is `Unclassified`, treated per §30.2 by the runtime,
  whose own table remains authoritative (§30.1).

Measured on the Pharo 12 sources (release): 138 076 methods compile or fail only with a policy or
undeclared-variable error in 0.58 s — 89 262 compiled (34 950 blocks, 2.4 MB of bytecode),
408 policy rejections, 48 406 undeclared instance variables under the empty class context, 0
panics. The whole ManyTalk corpus (15 packages, 137 classes, 1 340 methods) compiles with 0 errors
into 227 blocks, 5 434 literals and 38 535 bytecode bytes.

To confirm when M1c lowers code into the heap: the interpreter exposes its primitive table
(name → effect) for `BootOptions.primitive_effects`; `#ephemeron` has no heap format and is
rejected until a non-moving space exists; `CompiledCode` records have `instance_size` 10 with
the literals as the indexed part; the instance layouts of the corpus classes `CompiledMethod`,
`CompiledBlock` and `CaptureManifest` (Kernel-Closures) must match these slots.

## Implementation notes (bytecode version 2: method protocols, 2026-10-17)

The view-only system browser (ADR-008 implementation notes) and §28.1 reflection need the
protocol a method is filed under, which the Tonel reader already parsed (`{ #category : #name
}`, `PlannedMethod::category`) and the lowering dropped. `BYTECODE_VERSION` is now **2**:

- **Slot.** `method::CATEGORY = 10` holds the protocol as an interned Symbol, or `nil` for a
  doit (`mt-boot::live` passes none) or a method whose source declared no category; the method
  literal frame starts at slot 11. Blocks gained the matching `block::RESERVED = 10` (`nil`) so
  that `method::LITERALS_START == block::LITERALS_START`: the interpreter addresses the literal
  frame of whatever code a frame runs with one constant, and a layout test asserts the equality.
  `CompiledCode` records therefore have `instance_size` 11 with the literals as the indexed part.
- **Reading it.** Compiled code is runtime-protected, so the corpus reaches the new slot through
  the immutable-read primitives `methodCategory` (`CompiledMethod >> category`) and
  `methodSource` (`sourceCode`, the SOURCE slot, `nil` in a `--no-sources` image); with them came
  `methodPrimitiveName` (the name of the `PRIMITIVE` declaration, which is not among `pragmas`,
  so the former `pragmaAt: #primitive:` implementation always answered `nil`) and
  `behaviorPackage` (`ClassDescription >> package`, the class object's `PACKAGE` slot, `nil` for
  run-time classes); the documented `escapeSchemaFor` is implemented (the `DESCRIPTOR` slot when
  it holds an `ExceptionEscapeSchema`). `corpus/PRIMITIVES.md` has the rows (123 kernel
  primitives).
- **Pragma arguments.** The argument Array of a pragma is now lowered as a read-only literal
  array (`Tag::VALUE`, like `#( )`), not as a `RUNTIME` table: `CompiledMethod >> pragmas` and
  `pragmaAt:` answer it to the corpus, which the browser's `code.source` uses. The PRAGMAS array
  and its pairs stay `RUNTIME`.
- **Where the version shows.** The image header carries it; `manytalk verify` compares it,
  `manytalk inspect` prints `bytecode version: 2` and `crates/manytalk/tests/cli.rs` asserts it;
  `crates/mt-boot/tests/image_round_trip.rs` checks the `CATEGORY` slot and the read-only pragma
  arguments. The golden disassembly (`mt-compiler`) is unchanged: it describes the compiler's
  model, not the heap layout.

## Implementation notes (M1b slice 2 lowering, 2026-10-17)

`mt-boot::lower` lowers a `BootPlan` through the `ImageBuilder` heap primitives; `mt-boot::lower`'s
module documentation is the authoritative table. Essentials:

- Class table: for `n` planned classes in superclass-first order, class `k` has index `k` and its
  metaclass index `n + k`; metaclass objects are instances of `Metaclass`. The instance layouts of
  `Behavior`, `Class`, `Metaclass` and every class side start with the 15 runtime slots of
  `mt_core::layout::class_object` (names such as `<superclass>` that no source can write), so a
  class-instance variable compiled as `pushReceiverVariable i` addresses slot `i` of the class
  object and class-instance variables start at 15.
- Tags: compiled code, class and metaclass objects, method dictionaries and the runtime tables
  (special objects, class table, well-known classes, special selectors, symbol table, TEMPS,
  PRAGMAS, PRIMITIVE, instance-variable-name, class-variable and subclass arrays) are
  `Tag::RUNTIME`; completed values (nil/true/false, symbols, strings, byte arrays, large
  integers, floats, bytecodes) `Tag::VALUE`; literal `#( )` arrays, value descriptors and capture
  manifests (with their arrays) `Tag::VALUE` as read-only identity objects; global and
  class-variable bindings, the globals table and the `#globals` instances `IMAGE_SHARED_TAG`.
- Method dictionaries: parallel SELECTORS/METHODS arrays, capacity `(size + 1).next_power_of_two()`,
  entries in plan order, linear scan comparing Symbol identity. Since image format 2 the arrays are
  hashed by the selectors (ADR-039 B and G; the note of slice WS-M1 below).
- Compiled code: PRIMITIVE = `nil` or a 4-slot Array `[name Symbol, module Symbol|nil, effect
  Symbol, error-variable temp index|nil]`; BYTECODES = a completed ByteArray; TEMPS = Array of
  `[name Symbol, #argument|#temporary|#binding]` pairs; PRAGMAS = `nil` or Array of `[selector
  Symbol, Array of literal arguments]` (`primitive:` excluded); SOURCE = the method source String
  (methods) or a `[start, end]` byte-range Array into the home method's source (blocks), `nil` with
  `--no-sources`; blocks: HOME_METHOD the CompiledMethod, HOME_DEPTH, CONTAINS_NLR; MANIFEST a
  `CaptureManifest` instance filled by the corpus instVar names (`immutableBindings` and
  `mutableCells` as Arrays of `[name, level, index]`, `referencesSelf`, `homeDescriptor` as
  `[class name, selector, depth, hasNLR]`, `nestedDependencies` the nested manifests,
  `hasNonLocalReturn`). Integer literals outside ±2^62 become LargeInteger byte values; scaled
  decimals were rejected (no corpus class) — *since slice WS-L1a2 (2026-12-08, the
  administrator's decision D175) a scaled decimal becomes a completed `ScaledDecimal`, a pointer
  value of the corpus's three fields `numerator denominator scale` (`lower::SCALED_DECIMAL_SLOTS`,
  checked against the class), like any other completed value in the frame: no new literal kind,
  no format change; one written with a radix or with a scale above 1000 is rejected
  (`LowerError::UnsupportedLiteral`; no literal has both a scale and an exponent: `1.5e2s2` is
  the Float `1.5e2` sent `s2`), and an image without the class rejects all of them
  (`LowerError::MissingClass`). Loading re-checks no completion rule: a completed
  `ScaledDecimal` whose scale exceeds 1000, which only a crafted image holds, is no number to the
  runtime (`Values::number_of`) and prints its fields*.
- `class_object::DESCRIPTOR` holds the value descriptor of a value class *or*, for an exception
  class, its escape-schema descriptor (an `ExceptionEscapeSchema` instance with the corpus slots
  `exceptionClass tagName version delivery fields omissions causalLimit`, tag 1); decided
  2026-10-17 so `escapeSchemaFor` needs no new class-object slot. The lowering fills the slots
  from the class's own `#escapeSchema` header (slot indices resolved from the corpus class's
  layout, schema version 1, `fields` and `omissions` as read-only Arrays of pairs); schemas are
  not inherited (§19.11.2), so a subclass without a header holds `nil`. *Since 0.10.0* the slot of an
  abstract value class with a constrained field holds a read-only Array of its fields' constraints
  (ADR-004's amendment of 2026-12-25); a reader asks for the kind of the class or for the class of
  what it finds.
- Globals: one `global_binding` per class name, `#globals` entry (a fresh instance of the named
  identity class) and `extra_globals` entry, sorted by name; `Smalltalk` is both the special
  object and the global's value.
- Special objects per `mt_core::layout::special_objects` (CLASS_TABLE holds class objects at
  `0..n` and metaclass objects at `n..2n`; SYMBOL_TABLE sorted by UTF-8 bytes, *hashed since
  image format 2 (the notes of slice WS-S1 below)*; WELL_KNOWN_CLASSES by name, all 32 present —
  *amended 2026-10-17 (ADR-011): 50 from layout version 2, see the notes below*). Image flags:
  `RUNTIME_LAYOUT_VERSION` in bits 0–15, `HAS_SOURCES` in bit 16, `BOOTED` in bit 17 (set
  once the in-image boot phase has run, ADR-009). Exactly one persisted root: the value-domain
  state bytes (`ValuesState`, 16 bytes) as a completed ByteArray; `mt_boot::open_image` restores `mt_values::Values` from it. Boot order:
  class records → completer installed and nil/true/false allocated uncompleted → symbols → class
  objects → value-class declarations (interned field, key and constraint Symbols) → nil/true/false
  completed → dictionaries, bindings, methods, globals, special objects.
- Measured on the corpus (19 packages, 144 classes, 1 387 methods, 361 blocks): 1 078 208 bytes
  with sources (794 112 without), 15 705 objects, 288 class records, 1 674 symbols; lowering and
  saving take 3 ms in release; two builds are byte-identical.

## Implementation notes (M1b slice 3: boot phase, run-time declarations, test runner, 2026-10-17)

- `manytalk build` is lower → boot → save. The boot phase starts the interpreter on the lowered
  heap and sends `Smalltalk bootstrap` from a shared-region process
  (`Interpreter::new_shared_process`; its allocations carry `IMAGE_SHARED_TAG`); the process is
  dropped before the save, so the image keeps only what the boot made reachable. The boot is
  deterministic (two builds stay byte-identical), takes about 1 ms and sets `IMAGE_FLAG_BOOTED`;
  `--no-boot` writes a pre-boot image, and `run`/`test` warn when they open one. An unhandled
  exception, a fatal interpreter error or an exhausted step budget fails the build with the
  report. `inspect` prints `boot: done` or `boot: pre-boot`.
- Run-time value classes (`valueClassDeclare`, `ValueClass named:fields:equalityKey:constraints:`):
  `mt_boot::define_value_class` adds class-table records and class/metaclass objects with the
  `class_object` slots (`KIND_VALUE`; `PACKAGE` and `CATEGORY` `nil`, a run-time class belongs to
  no package), extends the superclass's `SUBCLASSES`, grows the `CLASS_TABLE` special array and
  establishes the descriptor through `mt_values::Values::declare_value_class` (fields = inherited
  fields followed by the class's own, a fresh nominal domain). The class is answered, not bound;
  a rejected declaration creates nothing and the corpus signals `InvalidDeclaration`.
- Results are printed inside their process: a process's allocations belong to its region, so
  `run` re-arms the same process with `printString` instead of reading the result from another.
- `manytalk test [--image] [--filter] [--coverage -o results.json]` runs every `test*` selector
  of every `TestCase` subclass in the image as `(Class selector: #sel) runCase`, one fresh
  process per test, against the post-boot image (no initialisation in Rust), and writes the
  version-1 results schema of `docs/maintain/conformance.md` (`mode: reference`, test names
  `Package.Class>>selector`). The whole corpus suite runs in about a minute in release.

## Implementation notes (runtime layout version 2: M2 slice 0, 2026-10-17; ADR-011 amendment)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **2** (image flag bits 0–15; `manytalk verify`
compares it, `manytalk inspect` prints `layout version:   2`, `crates/manytalk/tests/cli.rs` and
`crates/mt-boot/tests/image_round_trip.rs` assert it). The bytecode version stays 2. What changed:

- **Well-known classes 32–49** (ADR-011 C.1), appended after the 32 of version 1 so that no
  existing position moves: `Future`, `Task`, `CancellationCapability`, `Outcome`,
  `FailureDescription`, `CancellationDescription`, `SharedStorage`, `SharedReference`,
  `SharedStorageControl`, `TransferUnit`, `TransferResult`, `TransferReceiver`,
  `BoundaryViolation`, `IndependentFailure`, `ResourceExhausted`, `TransferStateError`,
  `AlreadyClaimed`, `InvalidCapture`; `inspect` reports `well-known classes: 50 of 50 present`.
  The corpus packages `Kernel-Concurrency`, `Kernel-Shared` and `Kernel-Transfer` declare them.
- **Runtime layouts** of ADR-011 C.2 in `mt_core::layout`: `future_object`, `task_object`,
  `cancellation_capability`, `outcome_object`, `failure_description`, `cancellation_description`,
  `shared_storage_object` (three named slots and `2·SIZE` indexed cells of value and orec),
  `shared_reference`, `shared_storage_control`, `transfer_unit`, `transfer_result`,
  `transfer_receiver`. The handles are `Tag::RUNTIME` objects without corpus instance variables;
  `Outcome`, `FailureDescription`, `CancellationDescription`, `TransferUnit` and `TransferResult`
  are read-only identity objects declared with `#instVars` in layout order, like
  `RegionDescriptor`.
- **`process_object.BAND`** (slot 2; `SLOT_COUNT` 3) for the own-process accessors, `nil` until
  the scheduler records it.
- **`exception_object.CAUSE`** (slot 2): `Exception` gains the instance variable `cause`
  (`signal:cause:`, `cause`, `cause:`; ADR-011 F.2). `signalContext` and `cause` are
  runtime-handled exception-control fields (§19.11.1): the boot plan's schema validator
  (`BootErrorKind::Schema`, `mt_boot::plan`) accepts a schema that does not list them, rejects
  them as payload fields, and otherwise requires every stored instance variable to be a declared
  field or an explicit omission. Images built before this change are refused by `verify` (layout
  version mismatch) and rebuilt by `manytalk build`.

## Implementation notes (ADR-012: temporaries as bindings, 2026-10-17)

The `TEMPS` table's kind `#binding` now also records assign-once and initialised temporaries
(`| x |`, `| x := expr |`); `var` cells are `#temporary`. The runtime's refusal of reflective
stores into `#binding` slots covers them unchanged, so `BYTECODE_VERSION` stays 2 and no layout
changes. The capture manifest classifies the former as `#immutableBinding`. (Implemented by
WS-B3: `Context >> tempAt:put:` had refused argument slots only and now reads the slot's kind from
`TEMPS`; a binding statement is `popBindTemporary`, the only writer of `#binding` slots.)

## Implementation notes (ADR-014: sealed class-side state, 2026-10-17)

- **Metaclass slot 5.** `class_object::CLASS_VARIABLES` of a *metaclass* object, `nil` until now
  (class variables belong to the class), holds the class side's declarations record
  (`class_object::CLASS_SIDE_DECLARATIONS`): an Array of the Symbols the class declares `var` —
  every class-side variable under `#classVariables : #classic` — lowered runtime-protected for
  every class (`mt-boot::lower`), empty and read-only for a value class defined at run time
  (`mt-boot::live`). Its H1 tag is the class side's sealed state.
- **Tags in the image.** `Smalltalk bootstrapSeal` retags every global binding, every
  class-variable binding not declared `var` and every declarations record to tag 1 before the
  save; the image keeps them, so a loaded image is sealed. `manytalk inspect` prints `sealed: N of
  M class sides, … class variables, … globals (ADR-014)`.
- **No version bump.** `RUNTIME_LAYOUT_VERSION` and `BYTECODE_VERSION` stay 2: no slot index,
  object size or header field changed, and a record of `nil` — an image built before ADR-014, a
  heap built by hand — reads as "no `var` declarations, unsealed", so such an image behaves as it
  did. Images are build artefacts, and `manytalk verify` refuses an image of older sources by the
  corpus hash.
- **Primitives.** The kernel table has 126 entries: `bindingsSeal` (reflective modification, the
  privileged sealing of the boot phase) and `codeModificationState` (diagnostics: the
  code-modification epoch and the sealed state) were added.

## Implementation notes (M2 exit: `Task priority:`, 2026-10-18)

- **`task_object.PRIORITY`** (slot 5, `SLOT_COUNT` 6) holds a task's base priority (ADR-011
  C.4, "Implementation notes (M2 exit)"). It is appended, so no other index moves.
  `RUNTIME_LAYOUT_VERSION` stays 2 because no image can contain a `Task`: the handle is
  owner-bound, and the boundary rules keep it out of every global, class-side variable and shared
  cell (ADR-011 C.5, E.3), so nothing reachable from an image root holds one.
- **Primitives.** The kernel table has 128 + 12 + 12 entries — `classTableIncludes`, a §31
  diagnostic, joins it — and the facilities' table 27, with `taskPriority` and `taskSetPriority`.

## Amendment of slice WS-K91 (2026-12-15): `safe_callable.ENVIRONMENT`, appended at layout 10

Beside `task_object.PRIORITY`, and like it without a version change, though for a reason of its
own: **`safe_callable.ENVIRONMENT`** (slot 5, `SLOT_COUNT` 6) holds the one read-only environment
of a callable over immutable bindings only, or `nil` (ADR-011's amendment of slice WS-K91). It is
appended, so no other index moves. Unlike a `Task`, an image does contain `SafeCallable`s: the
image builder makes one for each class-side `local` or `once` declaration's rule
(`mt_boot::declared`), nine in the kernel image, each over a block that captures nothing — an empty
template, so an environment never arises there and the slot holds `nil`. `RUNTIME_LAYOUT_VERSION`
stays 10 because neither binary misreads the other's image:

- **an earlier binary** reading an image of this slice's finds six slots where it reads five and
  ignores the sixth: it reads slots 0 to 4 only, and checks only that the capture names' slot 4
  exists (`safeCallableCaptureNames`);
- **this binary** reading an earlier image's five-slot callable reads a missing slot 5 as "no
  shared environment" (`primitives::blocks::shared_environment` asks the object's length first),
  and every invocation builds its environment from the template as before — for those callables
  none, the template being empty.

Checked both ways on the slice's release binaries: each ran the other's kernel image through the
safe-callable, process-local, write-once and declared-binding tests, all passing; `interp.rs`'s
`a_callable_without_a_shared_environment_builds_one_per_invocation` runs a five-slot callable. The
kernel image grows by the nine slots (72 bytes). Bytecode 2 and image format 1 are unchanged.

## Implementation notes (runtime layout version 3: ADR-016 §2–3, 2026-10-18)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **3**; the bytecode version stays 2 and the image
format version 1 (the segments are unchanged). `manytalk verify` refuses an image of layout 2
("mismatch: runtime layout version") and `manytalk build` rebuilds it; `inspect` prints `layout
version:   3` and `well-known classes: 52 of 52 present` — 60 of 60 once the actor classes of
ADR-017 joined, below (`crates/manytalk/tests/cli.rs`, `crates/mt-boot/tests/image_round_trip.rs`).
What changed:

- **H0 bit 14** is the reference-free mark (ADR-001 amendment): set by completion, copied by the
  collector, saved and restored with the header words, and validated by the loader — a mark on an
  object that is not a completed value whose slots keep it reference-free makes the image
  corrupt.
- **`class_object::EXPORT_PROJECTION`** (slot 15; `SLOT_COUNT` 16): a class's own established
  `ExportProjection`, or `nil` (every metaclass). The runtime slot names of the plan gained
  `<exportProjection>`, so class-instance variables start at slot 16 and every class side is one
  slot longer; run-time value classes get the slot from their superclass's class-object size.
- **New layouts** `export_projection` (the descriptor, 8 slots, read-only; the corpus class's
  instance variables must be exactly these, `mt_boot::EXPORT_PROJECTION_SLOTS`, or the lowering
  fails) and `projected_description` (the value the encoder fills, 6 fields, with the mark
  bits).
- **Well-known classes 50–51**: `ExportProjection` and `ProjectedDescription`, appended.
- **The lowering** establishes a projection for every class that declares one and for every
  kernel collection and stream of the plan (`mt_boot::KERNEL_PROJECTIONS`); the build summary
  counts them (`… 44 escape schemas, 16 export projections`, eleven of them kernel ones).
- **Primitives.** The kernel table has 130 + 12 + 12 entries: `exportProjectionFor` (immutable
  read) and the §31 diagnostic `valueIsReferenceFree`; `valueClassDeclare` takes an optional
  fifth argument, the projection.

## Implementation notes (runtime layout version 3, continued: M3 slice A4.0, 2026-10-18; ADR-017 amendment)

The actor layouts of ADR-017 A.1 and H share version **3** with ADR-016 §2–3 above (ADR-017 H:
two layout changes of one integration share the bump); WS-A4 built them beside WS-V and merged
main before slice A4.3. The bytecode version stays 2. What changed:

- **Well-known classes 52–59**, appended after ADR-016's 50–51 so that no position moves:
  `ActorReference`, `ActorControl`, `ActorMessage`, `ActorFailureReport`, `MailboxFull`,
  `ActorUnavailable`, `ActorTerminated`, `ActorSpec` (the corpus package `Kernel-Actors`);
  `inspect` reports `well-known classes: 60 of 60 present`. (A4.0 had placed them at 50–57;
  the merge with ADR-016 renumbered them, positions are build-time constants and no image of
  the earlier numbering was ever published.)
- **Runtime layouts** in `mt_core::layout`: `actor_reference` (`ACTOR`, `NAME`, `STATE`),
  `actor_control` (`ACTOR`, `PRINCIPAL`, `REFERENCE`), `actor_message` (`SELECTOR`, `ARGUMENTS`,
  `KIND`, `SENDER`) — all runtime-protected without corpus instance variables —,
  `actor_failure_report` (a read-only identity object declared with `#instVars` in layout order,
  like `Outcome`), `actor_spec` (the fields of the `ActorSpec` value in declaration order) and
  `actor_table_entry`, the per-actor entry of persisted root 1 (filled from slice A4.6).
- **Persisted roots 1 and 2** (slice A4.6, ADR-017 H): an image that carries actors has, after
  the value-domain state, the actor table (a runtime-protected Array of `actor_table_entry`, in
  actor-id order) and the authority marks `{ regionCount. nextTag }` (a runtime-protected Array of
  two SmallIntegers) that the restore retires; `manytalk inspect` reports `persisted roots: 3`
  and the actors. An image without actors keeps exactly one persisted root and is unchanged
  byte for byte.
- Images of version 2 are refused by `verify` (layout version mismatch) and rebuilt by `manytalk
  build`.

## Implementation notes (runtime layout version 4: M4 slice 0, freeing actor records, 2026-10-18; ADR-017 amendment)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **4**; the bytecode version stays 2 and the image
format version 1 (the segments are unchanged). A terminated actor's record is now reclaimed and its
table slot reused under a new generation (ADR-017, "Amendment (M4 slice 0, D17)"), which changes
what an image carries:

- **Actor ids are a slot and a generation**, packed like a child index (31 bits each, one
  SmallInteger) into `actor_reference::ACTOR` and `actor_control::ACTOR`; before, the slot held the
  dense index of a table that never shrank.
- **`actor_reference` has two slots** (`ACTOR`, `NAME`): the unused `STATE` slot is removed, as
  D17 asked for the next runtime layout bump.
- **Persisted root 1** holds the idle accepting actors only, in spawn order; an entry's actor is
  the id its reference carries, not its position, and `STATE` is always 0. Terminated actors no
  longer travel: a reference to one that the image keeps restores as the reference of a terminated
  actor.
- **Persisted root 2** is the session marks `{ regionCount. nextTag. actorSlots }`
  (`mt_core::layout::session_marks`): `actorSlots` holds, per slot of the saving actor table, the
  generation the slot's next actor takes (`nil` for a retired slot), and the restore starts every
  slot there, so no actor id a saved reference or control carries names a later actor. The two
  roots exist whenever the session ever had an actor; an image of a session without one keeps
  exactly one persisted root and is unchanged byte for byte.
- `manytalk inspect` prints `layout version:   4` (`crates/manytalk/tests/cli.rs`,
  `crates/mt-boot/tests/image_round_trip.rs`); `manytalk verify` refuses an image of layout 3
  ("mismatch: runtime layout version") and `manytalk build` rebuilds it. The kernel image carries
  three idle actors as before; the reference of a fourth, which the boot phase spawns and closes
  (`ActorTestRecorder retired`), travels in a sealed class variable while its record does not.

## Implementation notes (runtime layout version 5: M4 slice M4.0, 2026-10-18; ADR-018 amendment)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **5**; the bytecode version stays 2 and the image
format version 1. The vocabulary of structured execution (ADR-018 A.1–A.2) changes what the
runtime reads:

- **Well-known classes 60–73** after `ActorSpec`: `TaskScope`, `ScopedResult`, `ChildAuthority`,
  `BorrowRequest`, `AllocationRequest`, `BorrowLease`, `AllocationLease`, `StructuredFailure`,
  `ScopeFailure`, `CollectionFailure`, `ReductionFailure`, `NoResult`, `ScopeStateError`,
  `AllocationDelegationDepthExceeded` (74 in all; `manytalk inspect` prints "74 of 74 present").
- **New layouts**: `task_scope`, `scoped_result`, `child_authority`, `borrow_lease`,
  `allocation_lease` (runtime-protected handles), `borrow_request` and `allocation_request` (the
  fields of two value classes read by position) and `structured_failure` (the exception prefix,
  then the aggregate).
- **An `ORIGIN` slot beside every outcome slot that can hold a packed minimal failure**:
  `future_object::ORIGIN` is slot 3 and `KIND` moves to 4 (five slots); `scoped_result` shares the
  future's first four slots; `transfer_receiver::ORIGIN` follows `RESULT` (five slots). The packed
  SmallInteger keeps category, reason and flags only (24 bits), because the origin is a 48-bit pid.
- **`footprint_descriptor_object::LEASE`**, a second hidden slot after `FOOTPRINT_ID` (8 slots):
  the packed `LeaseIdx` of a temporary footprint's issuing allocation lease, `nil` for a
  registration.
- `session_marks::REGION_COUNT` holds the region high-water mark (the same number as before while
  no region retires).

The image carries the new classes (the `Kernel-Structured` package and the new `Kernel-Ownership`
classes, 309 classes in all) but no instance of a structured handle; `manytalk verify` refuses an
image of layout 4 and `manytalk build` rebuilds it. Apart from the version, the layout byte of the
flags and the counts the new classes and methods add, `manytalk inspect` reports the kernel image
as before.

## Implementation notes (runtime layout version 6: M4 follow-up slice A9, 2026-10-19; ADR-018 amendment)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **6**; the bytecode version stays 2 and the image
format version 1. The default allocation leases and redelegation without a depth (ADR-018 A9,
the Foundation revision of 2026-10-19) change what the runtime reads:

- **`allocation_request::MODE`** replaces `DEPTH`: `nil`, `#nondelegable` or `#private`
  (`AllocationRequest >> nondelegable`, `AllocationRequest private`).
- **`allocation_lease::KIND`** replaces the handle's `DEPTH` slot: `#explicit`, `#nondelegable` or
  `#default`; a default lease's handle has `LEASE` nil (`AllocationDomain defaultLease`).
- **Well-known class 73, `AllocationDelegationDepthExceeded`, is removed**: 73 in all
  (`manytalk inspect` prints "73 of 73 present").
- **Primitives.** The kernel table has 131 + 12 + 12 entries: `allocationDomainDefaultLease`
  (A9.4).

The kernel image has 349 classes and 3387 methods (353 and 3390 at layout 5): the slice removes
`AllocationDelegationDepthExceeded`, `ConformanceTreeBuilder`, `ExampleContext` and examples 13,
27 and 28, and adds `ConformanceDefaultAllocationTest` and example 30. `manytalk verify` refuses an
image of layout 5 and `manytalk build` rebuilds it.

## Implementation notes (runtime layout version 7: M5 slice M5.0, 2026-10-20; ADR-019 amendment)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **7**; the bytecode version stays 2 and the image
format version 1. The vocabulary of transactions (ADR-019 A.2) changes what the runtime reads:

- **Every global binding has three slots**: `KEY`, `VALUE` and `OREC`, the inline orec of the
  binding's `VALUE` — D.1's fallback, which the stripe measurement WS-T2.0 took —, the SmallInteger
  0 (`Unlocked(0)`) when the binding is created, by the image builder as by `Smalltalk at:put:`. A
  sealed binding's orec stays `Unlocked(0)` and is never read; a `var` binding's comes under the
  versioned protocol with WS-T2.2.
- **New layouts**: `transaction_failure` (the exception prefix, then `DESCRIPTION`, `TAG`,
  `REASON`, `MINIMAL`, `ORIGIN`) and `shared_region` (`REGION`, `DESCRIPTOR`, `MANAGER`, `CONTROL`;
  runtime-protected).
- **Well-known classes 73–75** after `ScopeStateError`: `TransactionFailure`, `AccessSuspended`,
  `SharedRegion` (76 in all; `manytalk inspect` prints "76 of 76 present").

An image keeps region 0 as its only shared region: a save that finds an object of another shared
region refuses ("a shared region is live", ADR-019 J.8). Neither the striped orec table nor the
global version clock is saved: a restored session's table starts unlocked at version zero, and the
versions saved in `SharedStorage` orecs and binding orecs may lie above the clock, which the lazy
clock of ADR-019 D.3 absorbs (M).

The kernel image carries the new classes (the `Kernel-Transactions` package, `AccessSuspended` and
`SharedRegion`, 357 classes in all) but no instance of a transaction's or a shared region's object;
`manytalk verify` refuses an image of layout 6 and `manytalk build` rebuilds it. Apart from the
version, the layout byte of the flags, the corpus hash and the sizes and counts the new classes and
methods add, `manytalk inspect` reports the kernel image as before (ADR-019 "Implementation notes
(M5.0)").

## Implementation notes (runtime layout version 8: M7 slice M7.0, 2026-10-23; ADR-021 amendment)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **8**; the bytecode version stays 2 and the image
format version 1. ADR-021 F.1's class-side forms (`local`, `dynamic`, `once`; §4.9.1) change what
the runtime reads from one slot, and ADR-021 B.1–B.2 add primitives over the compiled-code layout:

- **The metaclass's declarations record** (`class_object::CLASS_SIDE_DECLARATIONS`, slot 5 of a
  metaclass object; ADR-014) is an Array of **`{ name. form }` pairs** instead of the bare `var`
  Symbols: each entry a read-only two-slot Array (tag 1) of the binding's name Symbol and its form
  Symbol — `#var` (`class_object::FORM_VAR`), and `#local`, `#dynamic` or `#once` once WS-B7.1
  lowers the forms (a form's initialisation rule lives in the facility the binding holds, not in
  the record) —, the record itself runtime-protected (tag 0) until `Smalltalk bootstrapSeal` retags
  it with the class side's sealed state, as before. `mt-boot`'s lowering writes the pairs
  (`declarations_record`); `mt-interp`'s class-side store path
  (`Interpreter::is_sealed_class_side_slot`) and `bindingsSeal` read them through
  `runtime::declares_var` — a name is `var` when a pair names it with the form `var`, so a `local`,
  `dynamic` or `once` entry is a constant binding to the store path —; `ImageView::var_declarations`
  reads the `var` names back. Every entry the corpus declares is `{ name. #var }`, so nothing
  behaves differently; no slot index, object size, well-known class or header bit changed.
- **New primitives.** `compilerCompile` (ADR-021 B.1; `Compiler class >> compile:in:classified:`),
  the method twin of `compilerEvaluate`: `mt_boot::compile_method_into_image` compiles a method's
  source in a class's or metaclass's scope under `#immutable` and lowers it through the same
  `CodeLowerer` as the boot with its category and source, installing nothing — built, with a
  round-trip test (`crates/manytalk/tests/compile.rs`) that the result equals the installed method
  slot by slot. The always-failing placeholders `compiledMethodAssemble` (a `MethodModel` lowered
  into the eleven header slots of bytecode version 2 and the literal frame, re-verified by
  `mt_bytecode::verify_method`) and the reflection rows `methodBytecodes`, `methodLiterals`,
  `methodHeader`, `methodTemps` and `methodDisassemble` (B.2) are WS-B6.2's.
- **`manytalk version` and `--version`** print `manytalk 0.1.0 (image format 1, bytecode 2,
  runtime layout 8)` (ADR-021 G.2), the three format versions a user reporting a mismatch needs.

The kernel image carries no new class. `manytalk verify` refuses an image of layout 7 and `manytalk
build` rebuilds it. Apart from the version, the layout byte of the flags, the corpus hash, the pairs
and the sizes and counts the new methods add (`Compiler class >> compile:in:classified:`,
`SystemChange`'s and `ToolSession`'s constants, `CompilerTest`, one more primitive in use),
`manytalk inspect` reports the kernel image as before (ADR-021 "Implementation notes (M7.0)").

*Slice WS-B7.1 (2026-10-24; ADR-021 "Implementation notes of slice B7.1"):* the record's pairs
carry the real forms — `#var`, `#local`, `#dynamic`, `#once`, as `mt_syntax::ClassSideForm::symbol`
spells them; a constant still has no entry —, written by `mt_boot::lower::declarations_record`
from `PlannedClass::declarations` and read back by `ImageView::declarations` (every pair) beside
`var_declarations` (the `var` names); the runtime keeps reading `var` alone (`declares_var`), so a
`local`, `dynamic` or `once` entry is a constant to the store path, as M7.0 arranged. No slot
index, object size, well-known class or header bit changed, and the layout version stays 8. Two
things the image carries beyond the layout: the generated class-side method
`initializeDeclaredBindings` of every class with a facility to bind (an ordinary `CompiledMethod`
with its source, category `class initialization`) and the package records of ADR-021 C.1 —
`Package` values (`System`, `#kind : #value`) in a read-only Array bound as the VALUE of
`SystemDictionary`'s class variable `Packages` (`mt_boot::lower::PACKAGE_SLOTS`,
`PACKAGES_CLASS_VARIABLE`), read back by `ImageView::packages`, so that `compilerCompile` compiles
under the class's package's temporaries policy (`ImageView::package_temporaries`).

## Implementation notes (runtime layout version 9: the ASCII kind, slice WS-A11.3, 2026-10-27)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **9**; the bytecode version stays 2 and the image
format version 1 (the segments are unchanged). ADR-021 E.4 (b)'s rule adopted the ASCII mark, and
slice WS-A11.3 built it as a format kind (ADR-001's amendment):

- **The image's format kinds.** H0's FORMAT bits 8–13 hold six kinds: pointers 0, bytes 1, words
  2, compiled code 3, weak 4 and **`variableByteAscii` 33** — the bytes kind with bit 13 set: a
  completed byte value whose bytes are all ASCII, written by completion only —; 5 to 32 and 34
  to 63 stay unassigned and make the image corrupt. An image built by this layout carries kind
  33 on most of its byte values (the kernel
  image: 35 421 of its 37 727 completed byte values — the Symbols, the ASCII Strings of the
  sources and literals, the bytecode arrays with no byte from 0x80 on); a binary of layout 8 would
  read it as a corrupt header, which is why the version moves although no slot index, object
  size, well-known class or other header bit changed. (ADR-021 E.4 b expected "the same runtime
  layout version"; this note's reason is ADR-005's: an older binary would misread the image.)
- **The loader** checks every object of kind 33 as it checks the reference-free mark: a completed
  value of the value branch whose bytes are all ASCII, a word at a time; otherwise
  `ImageError::Corrupt("ASCII kind on an object that is not an all-ASCII byte value")`. A
  completed byte value of kind 1 is valid whatever its bytes, so a layout-9 binary reads an image
  of layout 8 correctly; `manytalk verify` refuses it ("mismatch: runtime layout version") and
  `manytalk build` rebuilds it.
- **`manytalk inspect`** prints `layout version:   9` and a line `byte values:      N completed,
  M of the ASCII kind (ADR-021 E.4 b)` (`ImageView::byte_value_counts`), and `manytalk version`
  `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 9)` (`crates/manytalk/tests/cli.rs`,
  `crates/mt-boot/tests/image_round_trip.rs`, `tools/tests/test_package.py`).
- **Primitives.** The kernel table has 133 + 20 + 13 + 12 entries: `valueIsAscii`, the §31
  diagnostic `RuntimeDiagnostics isAscii:`, joins `valueIsReferenceFree` (`corpus/PRIMITIVES.md`).

## Amendment (ADR-022: no opcode, no image change, the candidacy summary runtime-side, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: no opcode, no verifier change and no image
change; `mt_bytecode::summary::candidacy` is runtime-side and stored nowhere; bytecode 2, image
format 1 and runtime layout 9 are unchanged (M.2): a new use of the oop tag reserved since layout 1,
which every reader already classifies as `OopKind::Deferred`, is no layout change, and
`AttemptKind`, `Level0Table` and `ProcessKind` are runtime-internal.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):* the module
`mt_bytecode::summary` — `candidacy(&CompiledMethod) -> Candidacy`, B.3's bits `NO_MANAGED_STORE`,
`NO_THIS_CONTEXT`, `NO_RECEIVER_READ`, `PRIMITIVE_OK` and `HAS_LOOP`, a four-bit send count
saturating at 15, `may_speculate()` — over the method's bytecode and its blocks', called by nothing;
`manytalk --version` still prints `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 9)`.

*Built in slice WS-B8.1 (2026-10-29; ADR-022 "Implementation notes of slice B8.1"): the literal
frame gains a kind of literal, not a version.* A literal `under:` plan (J row 3) compiles to
`mt_bytecode::Literal::CapturePlan(names)`, pushed by `pushLiteral`, which the verifier admits as
it admits every plain literal (not a block, not a binding) — no opcode, no verifier change, bytecode
version 2 —; `mt-boot`'s lowering makes the slot hold a completed `CapturePlan` value (`Pointers`,
five fields, tag `VALUE`: the read-only Array of the names, one empty read-only Array for the
`borrowing` and `allocating` facets, the `snapshotKey` String, `requestKey` `nil`), an ordinary
heap object for the image writer, so image format 1 and runtime layout 9 are unchanged; the
compiled-code reflection reads it back as the same literal (`methodDisassemble`, the
`compiledMethodAssemble` of a `MethodModel` holding a `CapturePlan`). `manytalk inspect` prints
ADR-022 B.4's census, `speculable methods: N of M (by their bytecode, ADR-022 B.3)`, over the
methods' bytecodes.

## Note (ADR-023, Proposed, 2026-10-29): `#ephemeron`, layout 10 and the symbol table

ADR-023 (weak references in M8, by the administrator's decision D44) proposes to supersede this
record's note of M1b that "`#ephemeron` has no heap format and is rejected until a non-moving space
exists": its slice WS-W2.2 gives ephemerons FORMAT kind 5, cleared by a fixpoint that runs inside
the copy (ADR-023 D.1). Its slice WS-W2.1 moves the runtime layout version to 10, because its weak
policy changes what kind 4 means in an image while the loader compares only the image format
version, `verify` alone the layout (ADR-023 D.2; its question 3); image format 1 and bytecode 2
stay. Its slice WS-W2.3 treats the symbol table's array as weak on allocations and compacts it in
the collection round, the array keeping its pointer format in the image (ADR-023 D.3).

## Implementation notes (runtime layout version 10: the weak policy, slice WS-W2.1, 2026-10-30)

`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **10**; the bytecode version stays 2 and the image
format version 1 (the segments and the loader's checks are unchanged). Slice WS-W2.1 built
ADR-023's weak policy (B.2; ADR-001's amendment): a weak object's referents are cleared, kept or
traced strongly by its own H1 tag at every collection, and `WeakArray` is the corpus's first class
of the weak shape.

- **Why the version moves.** The format kinds are unchanged — kind 4 was weak since layout 1 —, but
  their meaning is not: a binary of layout 9 clears every weak slot whose referent nothing else
  reaches, values and region 0's included, where layout 10 keeps a value, holds region 0's and a
  shared region's weak objects strongly, and holds a lent region's and an owner's inside a
  transaction strongly for the collection. A binary of layout 9 would load an image of layout 10 —
  the loader compares the image format version only — and clear what layout 10 keeps (ADR-023 D.2:
  "W2 at layout 9" refused). An image of layout 9 holds no weak object of an application's (no
  corpus class had the shape), so a binary of layout 10 reads it correctly; `manytalk verify`
  refuses it all the same ("layout version:   image 9, this build 10", "mismatch: runtime layout
  version", exit 1) and `manytalk build` rebuilds it, as at every layout change. `run`, `test` and
  `serve` load an image without comparing the layout, so a server's binary is swapped only with a
  fresh image (ADR-023 G.8). *Amended on 2026-12-27:* they compare it since layout 16, and refuse
  such an image.
- **The load** relocates through the collector's copy, which takes a policy of its own since this
  slice (D.6, `mt_heap::LoadPolicy`): every weak object strong but the runtime's tables (tag 0) —
  the save collected first under the session's policy, and no attempt or lend exists yet —, so a
  loaded image keeps every referent its save kept.
- **`manytalk version`** prints `manytalk 0.1.0 (image format 1, bytecode 2, runtime layout 10)`
  and `manytalk inspect` `layout version:   10` (`crates/manytalk/tests/cli.rs`,
  `crates/mt-boot/tests/image_round_trip.rs`, `tools/tests/test_package.py`); `inspect` notes the
  version this build expects for an image of another layout.
- **Primitives.** The kernel table gains `weakStats`, the §31 diagnostic `RuntimeDiagnostics
  weakReferences` (`corpus/PRIMITIVES.md`): 134 + 20 + 13 + 12 + 3 entries.

## Implementation notes (format kind 5, the ephemeron, layout 10: slice WS-W2.2, 2026-10-31)

Slice WS-W2.2 built ADR-023 D.1 and D.6 (ADR-001's amendment): `mt_core::Format::Ephemeron`, FORMAT
kind 5, every body word an oop, the first the key and the rest the value part.

- **M1b's note superseded.** "`#ephemeron` has no heap format and is rejected until a non-moving
  space exists" no longer holds: the fixpoint runs inside the copy — an ephemeron whose key the
  copy has not reached waits, indexed by its key, and is released when the copy reaches the key or
  cleared when the scan drains without it (ADR-023 D.1) —, so no object needs to stay where it is.
  `mt_boot::heap_format` answers a format for every Tonel shape, `#ephemeron` lowering to kind 5
  with the class's named instance variables, the key first; the lowering's `UnsupportedShape`
  guard went with the last shape it guarded.
- **The version stays 10** (ADR-023 D.2): kind 5 shares it with slice WS-W2.1's weak policy, since
  no binary of layout 10 had been released when the slice merged — between the two merges a binary
  of layout 10 without the kind would have read an image carrying an ephemeron as corrupt while
  `verify` answered "ok", and images are rebuilt across that window, as at every layout change of a
  milestone. Image format 1 and bytecode 2 are unchanged.
- **The loader** validates an ephemeron as a pointer object — every slot an immediate, `nil` or a
  reference to an object start —, refuses one in the value branch, and refuses a header carrying
  the GC mark bit, which the copy that relocates the image would read as a key's waiters (ADR-001's
  amendment); the relocation holds every ephemeron strongly (ADR-023 D.6, the load's policy), the
  save having cleared what nothing reached.
- **`manytalk inspect`** lists the weak kinds: `weak objects:     N of kind 4 (weak), M of kind 5
  (ephemerons; ADR-023 B.2, D.1)` — a fresh image of the corpus carries two weak objects and one
  ephemeron: `WeakElementFixture`'s region-0 `WeakArray` and `Ephemeron`, and the empty `WeakArray`
  of `WeakIdentitySet`'s marker.
- **Primitives.** None added: `weakStats`' second field, `ephemeronsCleared`, now counts
  (`mt_heap::GcStats::ephemerons_cleared`).

## Implementation notes (the weak symbol table, slice WS-W2.3, 2026-10-31)

Section 4 of the format, the symbol table, keeps its form — special object 5 `{ SYMBOLS. SIZE }`,
a pointer array sorted by the Symbols' bytes, `SIZE` the entries in use, `nil` past it, and the
empty symbols segment — and changes what it holds (ADR-023 D.3): the collector treats the array
as weak on allocations, so every collection, the save's included, drops a Symbol nothing else
reaches and compacts the array in its order, `SIZE` lowered and the capacity kept. An image holds
the Symbols its objects use, which `manytalk inspect`'s `symbols:` counts, no longer every Symbol
the build interned (`lower`'s count, `BuildReport::stats`, is the upper bound); the load relocates
through the same copy and, its roots reaching what the save's reached, drops nothing more. No
version moves: a binary of layout 10 without the treatment (WS-W2.1's) reads such an image and
keeps every Symbol, and an image of WS-W2.1 is compacted by its first collection under WS-W2.3.
Two builds stay byte-identical, the boot and its collections being deterministic. *Superseded by
image format 2, below.*

## Implementation notes (image format 2: the hashed symbol table, slice WS-S1, 2026-12-22)

ADR-038 B and F and ADR-039 G (the administrator's decision D201). `mt_heap::FORMAT_VERSION` is
**2** and `mt_core::layout::RUNTIME_LAYOUT_VERSION` **12**; the bytecode version stays 2. The two
numbers cover both of the format's changes: this slice's symbol table and the hashed method
dictionaries of ADR-039 B, slice WS-M1's.

- **Section 4, the symbol table.** Special object 5 is `{ SYMBOLS. SIZE. TOMBSTONES }`
  (`mt_core::layout::symbol_table`, `SLOT_COUNT` 3). `SYMBOLS` is a pointer array of 2^k slots, at
  least 8, each `nil` (empty), the SmallInteger 0 (a tombstone, a dropped Symbol's slot) or a
  Symbol, placed by linear probing from `hash & (2^k − 1)`, the hash the one its H1 holds: the
  semantic hash of the image's salt and its bytes (`mt_heap::symbol_hash`). `SIZE` counts the
  Symbols, `TOMBSTONES` the tombstones, the two together at most half the slots. The order is the
  hashes' and no longer the spellings'.
- **The builder** fills the table in the order of the spellings at the capacity the rehash rule
  gives (the least 2^k of at least four times one more than the Symbols), so two builds of one
  corpus stay byte-identical; the save's collection may leave tombstones, which an image may carry.
- **The loader** validates the table before it relocates anything, and refuses the image at the
  first of: another shape than the one above; more than half the slots in use; an entry that is no
  completed byte value of the class Symbol; a stored hash that is not the hash of the salt and the
  bytes; a Symbol behind an empty slot of its probe sequence, which no search would find; one
  spelling twice; counts that are not the table's. A search ends at an empty slot and a comparison
  trusts the stored hash, so an image that broke one of these would answer a second Symbol for one
  spelling (§1.1).
- **No older format is read before 1.0** (D201 (1)): the loader compares the format first and
  answers "unsupported image format version 1: this ManyTalk reads format 2; rebuild it with
  `manytalk build` (or `build --project`)", the image's path before it; `inspect` says the same. A
  default image of another format in the working directory is refused, naming the image next to the
  executable it was taken over, and is not rebuilt in the user's place (`session::ensure_image`). A
  binary of format 1 refuses an image of format 2 by the same field.
- **`manytalk version`** prints `(image format 2, bytecode 2, runtime layout 12)`
  (`crates/manytalk/tests/cli.rs`, `crates/mt-boot/tests/image_round_trip.rs`,
  `tools/tests/test_package.py`).

## Consequences

- The verifier makes "no store into an argument" and "every store is a barrier" structural
  properties of installed code, not conventions.
- `manytalk verify` can detect any divergence between sources and image by recompiling and
  comparing the content hash.
- Descriptors are retained in the image while any value, schema or reconstruction record needs
  them (§28.6.6, §19.11.12).

## Open questions

Both answered (acceptance review, 2026-10-18):

- ~~Extended operand encodings for large literal frames and deep scope levels.~~ *Answered:* the
  `ext` prefix (0xF0) widens the next instruction's byte operands to 16 bits (M1b); anything
  larger is revisited only when a method needs it.
- ~~Whether the image embeds the web assets (default yes, as `ByteArray` values) or references a
  directory.~~ *Answered:* embedded, as `ByteArray` values answered by the generated `WebAssets`
  class (`web/embed.py`, ADR-008); `manytalk serve --assets-dir web/` serves from disk while
  developing.

## Amendment (ADR-033 slice WS-FC1: the load forms the frozen code region, 2026-11-22)

Under `--gc-frozen-code on` (ADR-033 stage C, G.1, G.3, G.5; the administrator's decisions D133,
D135, D136) a session's load runs G.1's rule over the saved words and lays the selection — the
compiled methods and blocks, their inner objects and read-only literals, the Symbols and the
completed values — out in a region of its own before the heap's relocation copy, every region slot
a root of that copy. **Image format 1, bytecode version 2 and runtime layout version 10 are
unchanged**: the image carries no region; the load forms it, at about 5 ms (the rule's walk), and
`manytalk build`, whose heap no load gave a region, saves as before. **A heap whose load formed
the region does not save**: `Heap::save` answers `ImageError::FrozenRegion`, naming G.5, before it
collects (slice WS-FC1; the prototype asserted). A running image's save would thaw the region —
its live objects copied back as the semispace's, the next load forming a fresh region — and is
M10's, beside ADR-035 J1 (d). **Not built**: the image carrying the region as a segment, so that a
load would map it without the rule's walk (ADR-033 G.1, H.2): a format change, for J0 or M10 to
raise.

## Amendment (the administrator's decision D141: a method runs on its compiled class's instances; slice WS-K40, 2026-11-24)

The verifier bounds a method's receiver-variable indices by the instance variables of the class it
is compiled for (`VerifyOptions::instance_variables`: the host compiler's `codegen` and
`mt_boot::assemble_method_into_image` pass that class's count). The bound holds for the receiver
only when the method runs on instances of that class or a subclass, and before slice WS-K40 the
install primitive took any recorded class: a method compiled for `OrderedCollection` installed in
`BlockClosure` stored into a closure's outer-context slot. Since the administrator's decision D141
(§28.3, active storage safety) `behaviorInstallMethod` refuses a method unless the class is the
method's `CLASS` or a subclass of it, with `InvalidArgument` naming §28.3 before any effect, at
every install path (`corpus/PRIMITIVES.md`). A super send already looks its method up from the
superclass of the sending method's `CLASS`, so every method a receiver runs is compiled for an
ancestor of its class. The boot's and the load step's lowering give every method its owner as
`CLASS`, so an image holds no other. **Bytecode version 2, image format 1 and runtime layout version
10 are unchanged**; ADR-021 C.2's install records the refusal beside `ProtectedSemanticsError`.

## Implementation notes (runtime layout version 15: the stand-in, slice tessera-hood-standin, 2026-11-24)

For TESSERA, ADR-T01's item H1 (B.1, D.1–D.4; the administrator's decision T10):
`mt_core::layout::RUNTIME_LAYOUT_VERSION` is **15** since the merge of main's changes to the
Foundation (2026-12-25). It was the branch's own 13 from the merge of main's 0.9.0 (2026-12-22) and
its own 11 before that; main gave 11 to the resized objects (D205), 12 to the hashed symbol table and
method dictionaries, and 14 to the array literals and the restart offers, and used no 13. The
bytecode version stays 2 and the image format was main's 3. *Amended 2026-12-27 (D256): the **image
format is 4** since TESSERA was merged, below.*

- **Why the version moves.** H0 bit 6 is `REMOTE` (ADR-001's amendment of the slice): a stand-in
  of a remote object, an identity object of a `RemoteObject` subclass's class whose body is not its
  class's shape but `mt_core::layout::stand_in`'s — `Bytes`, 24: the OID (16) and the timeline (8,
  big-endian) — and whose tag is 1. A binary of layout 14 would load such an image — the loader
  compares the image format only — and treat the object as an ordinary instance of its class, a
  send to it running the class's methods over a byte body. And the well-known classes gain
  positions 80 and 81, `RemoteObject` and `RemoteStandIn` (`manytalk inspect`: "82 of 82
  present"), appended, so no other position moves. An image of layout 14 holds no stand-in and is
  read correctly; `manytalk verify` refuses it (layout mismatch) and `manytalk build` rebuilds
  it, as at every layout change.
- **Why the format moves with the merge** (2026-12-27, D256). `run`, `test`, `serve` and `mcp` compare
  the format and not the layout. So the binary of 0.10.0, which reads format 3, opened an image of
  layout 15 without a word and misread every stand-in in it (tried with 0.10.0's packaged binary:
  `RemoteStandInTest >> testAStandInTravelsInTheImage` failed). `mt_heap::FORMAT_VERSION` is **4**: the
  file's structure is format 3's, and that binary refuses the image with the remedy. An image of format 3
  is refused here by the same field; it would have been read rightly (0.10.0's image passed its own 1,800
  tests under this runtime but for one that expects the text "two direct subclasses"). Nothing was
  released with layout 15 and format 3. `manytalk version` prints `(image format 4, bytecode 2, runtime
  layout 15)`.
- **The loader** (`mt_heap`'s image validation) refuses `REMOTE` on any other shape — an object
  not of the identity branch, completed, resized (D205), not `Bytes` of 24, or not of tag 1 —
  (`ImageError::Corrupt("REMOTE on an object that is not a stand-in")`), as it refuses a
  reference-free mark or the ASCII kind its object does not support; the heap verifier
  (`heap-verify`, the tests) checks the same after every collection. Nothing else in the image's
  save, its load or the frozen code region's rule reads an object's shape from its class: each
  takes it from the object's own header (`live_format`, `shape_at`), so a stand-in passes them as
  any byte object, and the region's rule (ADR-033 G.1) never selects one — no code, no Symbol, no
  completed value.
- **No opcode.** A send to a stand-in is the ordinary `Send`, `SendSpecial` or a native frame's
  send; `send_at` decides by the receiver's header (ADR-T01 D.2). The kernel table gains
  `standInNew`, `standInOid` and `standInTimeline` (`corpus/PRIMITIVES.md`).

## Amendment (ADR-T01 H10 and T18: a clean block described and rebuilt, 2026-11-25)

By slice tessera-hood-blocks.

Closures still copy nothing. TESSERA's block request (ADR-T01 F row H10) takes a **clean**
closure apart into its code and its captured values and makes one again from them, possibly in
another actor; three kernel rows do it (`blockCleanRefusal`, `blockCleanParts`,
`methodCleanBlockAtCopying`; `mt_interp::primitives::clean_blocks`, `corpus/PRIMITIVES.md`).

- **Clean** is a property of the compiled block and every block nested in it: no `self`, `super`
  or instance variable (the manifest's `referencesSelf`, which the verifier checks against the
  bytecode), no class variable (a global instruction whose literal binding is not the globals
  table's binding of its key), no `thisContext` (`pushThisContext`), no `var` cell of a scope
  outside the block (the manifest's `mutableCells`), no non-local return (`CONTAINS_NLR`, the
  manifest's `hasNonLocalReturn`). The manifest records three of the five and the code the other
  two, so **neither compiler records anything new** and the fixpoint is untouched.
- **What a clean closure holds** is the slots of its defining contexts that its manifest's
  immutable bindings name — `createBlock` materialised the frame, so they are a `Context`'s
  indexed slots —, in manifest order, which `mt_compiler::codegen` makes ascending by scope level,
  then slot index. ADR-012's rule 2 makes them the values the closure was made over.
- **A block's index** among its home method's blocks counts from 1, depth first over the literal
  frames in literal order, a block before the blocks nested in it: the order the disassembler
  (`disassemble_method`) lists them. A block literal is never shared between two slots
  (`literal_index`), so the index is unique; an inlined form's block is none.
- **The disassembly's text lasts.** TESSERA hashes it into the code identity of a block request, which
  a home records (`tessera/docs/edition.md`, section 3): a change of the text, as of an instruction's
  mnemonic, needs a new version of TESSERA's profile. And two methods whose code differs in what is
  shown have two texts. Both hold for the indentation too, which is bounded since 2026-12-28, for the
  text grew with the square of the depth: a line has two spaces for each of its levels up to 40, and a
  deeper one has those 80 spaces, its own level in brackets and one space, `[41] code`. The text is
  read from its start, not line by line: a String or a quoted Symbol keeps its line breaks and may
  hold such a line, but its quotes are doubled, so it is known where it ends. The bound of 40 levels came
  before the first release with TESSERA, and in the corpus and in TESSERA only one method is deeper, a
  test's. Names are written without quotes, so none may have a character that ends it there
  (`disassembler::is_plain_name`). Those of a source are identifiers but for a `primitive:` pragma, where
  both compilers refuse such a name; the assembly of a `MethodModel` refuses it everywhere.
- **A rebuilt closure** is a `BlockClosure` of the three slots `createBlock` fills, allocated where
  `createBlock` allocates one (ADR-018 C.2): `COMPILED_BLOCK` the block; `OUTER_CONTEXT` the
  innermost of one fresh runtime-protected `Context` per scope level the manifest names, chained
  through `OUTER`, `HOME` `nil`, `FRAME_ID` -1, `PROCESS` the calling process, each value at its
  binding's slot — the environment a safe callable's activation builds from its template
  (`activate_safe_callable`) —, or `nil` when the block captures nothing; `RECEIVER` `nil`, which
  no instruction of a clean block reads. `Interpreter::is_runtime_closure` admits it as it stands:
  its block and its contexts are the runtime's. A nested block created in its activation closes
  over that activation's own context as always.

**The bytecode, image format and runtime layout versions are unchanged**: no slot, no
well-known class (the refusals are signalled by name, `CleanBlockError`, from the methods'
bodies), no instruction.

## Amendment (the interpreter's fetch and decode, T0; slice WS-T0, 2026-12-01)

ADR-036's question 7 (b), the administrator's decision D164 (7): before the JIT's spike, two fixes
of what WS-J0A's division of the step locates go into the shipped interpreter
(`crates/mt-conformance/benches/RESULTS.md`, "Where the interpreter's time goes (J0; WS-J0A)" and
"T0: the interpreter's fetch and decode (WS-T0)"). **Bytecode version 2, image format 1 and runtime
layout version 10 are unchanged**; no instruction, encoding, record or frame field changes.

- **The decode** (`Instruction::decode_inline`, `mt-bytecode`): one `match` on the opcode byte,
  each arm reading its own operands with one bounds check, inlined into `exec::step`; before it the
  step called `Instruction::decode` out of line, which searched `Opcode::ALL` for the byte, matched
  the operand layout and then the opcode again. An `ext` prefix and every byte sequence `decode`
  refuses go to `decode`, so the answer — the instruction, the next `pc` or the error — is always
  `decode`'s; a test compares the two over every sequence of up to three bytes (the third from a
  sample) and every `ext` form over a sample. `Opcode::from_byte` reads a table of the 256 bytes,
  built from `Opcode::ALL` at compile time, instead of searching it.
- **The fetch** (`mt_interp`'s `fetch::CodePlaces`, `mt_heap::BytesAt`): the step no longer
  locates its frame's bytecodes object at every step. Each worker's interpreter keeps the places of
  the bytecodes objects it ran last — 256 ways, an object and its place, a place being the space,
  the body's first word and the length, stamped with the heap's serial and the round of the
  handshake it was read in — and a step reads the bytes there (`SharedHeap::bytes_there`: two
  compares and a borrow of the space's words) when the frame's `bytecodes` oop is the way's and the
  stamp is still the heap's; otherwise it locates the object as `rt_bytes` did, with the same tests
  and the same error, and keeps the place. Objects move only inside a round (ADR-034 A.5), and
  every round bumps the epoch before anything moves, so no place survives a move. A worker runs on
  between a round's opening and its own park at its next poll, and an object it locates then may
  move under that same epoch, so a place read while a round is open is not kept
  (`SharedHeap::bytes_and_place` answers the bytes with `BytesAt::NOWHERE`); the parallel
  executor's collector-stress tests caught a first version that kept them. Frame changes,
  process switches, quanta, unwinds and `thisContext`'s changes need no hook, since the place is
  keyed by the object and validated at every use. The slice of the bytes lives only in the step's
  decode, before `exec` borrows the heap mutably. No new `unsafe`: `mt-heap`'s accessor reuses its
  byte view's block (ADR-007).
- **Behaviour**: the same instructions, errors, step counts, polls and safepoints, so the same
  results, Level 0 clock (ADR-032 E.7), replay and determinism; `--reference` and the oracle's
  differential (`tools/level0_diff.py`) agree with the change as before it. The measuring build
  `interp-stats` counts the fetch's locates (`code_locates`).

## Note (a saved image's `SUBCLASSES` Arrays stay exact; slice WS-K81, 2026-12-10)

ADR-021's notes of slice WS-K81 (the size audit's F20): at run time a class's `SUBCLASSES` Array has
nil spare room after its counted entries, and an append stores into it under the world stop, or
moves the entries into an Array of twice the count when it is full. **Image format 1, bytecode
version 2 and runtime layout version 10 are unchanged**, and so is what an image holds:
`mt_boot::save_heap` trims every such Array to an exact one, its entries and no nil, before it
writes the heap (`mt_boot::trim_subclasses`, over the class table). Before this slice every Array
was exact already, so an image saved by this slice and one saved before it are read alike. The
lowering writes exact Arrays as before. A session over the image grows an Array at the first append
into it, as it does a build-time class's.

## Note (hashed method dictionaries in image format 2; slice WS-M1, 2026-12-22)

ADR-039 B, option 2, and G. A method dictionary keeps its three slots, `{ SELECTORS. METHODS.
SIZE }`, and its class; what the slots of its two arrays mean changes. Both have `2^k` slots,
`k ≥ 2`. A selector lies at the first slot that was free for it from its home slot
`h & (2^k − 1)` on, cyclically, `h` the identity hash in its `H1` — a completed Symbol's semantic
hash, a function of its spelling and the header's salt —, its method at the same slot of METHODS;
every other slot is `nil` in both. SIZE is the count of the entries, wherever they lie, at most two
thirds of the slots. The builder adds the entries in plan order to arrays made for their number, so
two builds stay byte-identical.

The loader validates every dictionary of the class table before it relocates anything (ADR-039
E.1): the three slots; two pointer arrays of one power of two from 4 on; SIZE a count within the
load factor and equal to the slots taken; both arrays free in the same slots and the dictionary's
own, neither one array nor shared with another dictionary; every method a CompiledMethod; every
selector a completed Symbol, found by the probe from its home slot at its own slot, so reachable and
in one slot only. A class object's dictionary is checked wherever a lookup would read one, whatever
the object's length. Anything else is `corrupt image`, with the defect's name. The bytecode version (2) is
unchanged; the runtime layout version is 12 (ADR-039's notes of the slice).

## Note (runtime layout version 14 and image format 3: array literals are values; slice literals, 2026-12-24)

ADR-042 B. `mt_core::layout::RUNTIME_LAYOUT_VERSION` is 14 (13 is another branch's): one well-known
class more, `LiteralArray`, after the last position. Header, formats and object sizes are unchanged.
`mt_heap::FORMAT_VERSION` is 3: the file's structure is that of format 2, but a literal frame's
array literals, a capture plan's names and an array literal among a pragma's arguments are completed
`LiteralArray`s, where format 2 has read-only `Array`s. The loader refuses format 2 with the remedy,
`manytalk build`, as every format before; a binary that reads format 2 refuses format 3 by the same
field. The bytecode version stays 2: no instruction, operand or kind of literal is new.
`manytalk version` prints `(image format 3, bytecode 2, runtime layout 14)`.

## Note (runtime layout version 14: what restart offers need; slice R4, 2026-12-24)

ADR-041 M, under the same version, which no release has carried yet. Three well-known classes more,
`OfferDescription`, `LiveOffer` and `AnswerPlan`, after `LiteralArray`. `Exception` has a fourth slot,
`lapsedOffer`, so that the slots of its subclasses move by one (`structured_failure`,
`transaction_failure`, `IndependentFailure`). `FailureDescription` has three slots after `origin`, an
`ExceptionEscapeSchema` two after `causalLimit` (`resumption`, a kind or `nil`; `summary`, read-only
pairs), which the lowering fills from the header's `#resumption` and `#summary`, and a `CapturePlan`
two fields after `requestKey`, `nil` and `false` in a capture-plan literal. A `Future` handle has a
sixth slot, `future_object::SUPERVISOR`, and so has a `TransferReceiver` handle,
`transfer_receiver::SUPERVISOR` after `ORIGIN` (slice R7): the process that supervises the producer, `nil`
where nobody does. Header, formats, image
format (3) and bytecode (2) are unchanged by this. A header key of a schema is checked before it is
lowered, as the others are (`mt_boot::escape_schema_problems`): the resumption kind is one of
`exception_escape_schema::ANSWER_KINDS`, and `#summary` gives declared fields one of
`SUMMARY_ALTERNATIVES`.

## Note (runtime layout version 16 and image format 4: the ranges of a shared storage, and what a footprint's descriptor covers; 2026-12-27)

ADR-018's amendments on the ranges of a shared storage (§4.14.1) and on what a footprint's descriptor holds
(§4.11.2). `RUNTIME_LAYOUT_VERSION` is 16; 15 is TESSERA's (above). Slots are appended, and none moves:

| Object | New slots |
|---|---|
| `footprint_descriptor_object` | `COVERED` (8), what a registered footprint covers, which reflection does not show; 9 slots. `TARGET` (2) is a temporary footprint's alone now, and `PARTS` (5) a union's |
| `shared_storage_control` | `FOOTPRINTS` (2) and `FOOTPRINT_COUNT` (3), its registrations; 4 slots |
| `session_marks` | `FOOTPRINT_COUNT` (3), the footprints issued; 4 slots |
| `structured_failure` | `BODY_FAILURE` (11), what a scope failure keeps of the failure of its body: a description, with the offer if the body made one, or `nil`, `true` or `false` (ADR-041 H.4); 12 slots. No subclass in the kernel has slots of its own |

In `shared_storage_object` no slot moves, and two words say more (ADR-018's amendment on the loans of a
part): `STATE` counts the read-only loans of the whole storage in 29 bits, one fewer, and bit 29 is
`PARTS_LENT`; an orec's fourth state, `0b11`, is `Lent(version)`. A saved storage has nothing lent, so every
image reads as before. The loader refuses one with a cell that is held or lent.

`PRINCIPAL` of a control and `MANAGER` of a storage may be negative, which names an actor.

**`mt_heap::FORMAT_VERSION` is 4.** The file's structure is format 3's, but two slots mean something else. An
image brings its own kernel, and the one of layout 14 answers `FootprintDescriptor >> target` and `parts`
by reading `TARGET` and `PARTS`. This runtime leaves them `nil` for the footprint of a range and of a subregion, and
has the object in `COVERED`, which such a kernel does not know. So the image opened without a word, since
`run`, `test`, `serve` and `mcp` compared the format and not the layout, and `target` answered `nil` for
an object that was there. A wrong answer without an error is what the format is for: the loader refuses
an image of format 3 with the remedy, `manytalk build`, as every format before. A binary that reads format 3
refuses format 4 by the same field, so an image of this layout does not open under a runtime that would
leave `COVERED` empty. No code is left that reads what an image of layout 14 has.

**An image of another layout does not run** (ADR-023 G.8 as amended). Format 4 alone does not tell
layout 16 from layout 15, which an image of another branch has with the same format, and that kernel
reads `TARGET` too. So `mt_boot::open_image_bytes_with`, where every session of `manytalk` opens its
image, compares the layout as well (`check_runnable`) and refuses an older and a newer one with the
remedy: "unsupported runtime layout version 15: this ManyTalk has runtime layout 16; rebuild it with
`manytalk build` (or `build --project`)". From here on a changed layout keeps an image from being
misread even where nobody thought of moving the format. The bytecode version is compared in the same
place: it was as unprotected, and an image marked with another one ran. `inspect` reads the image
and notes the difference.

**The kernel's sources name their layout too**, in `corpus/Kernel-Objects/runtime-layout.st`:
`RuntimeLayout { #version : 16 }`. The format protects images, and an image is built from sources
that were not compared with anything: this binary compiled the kernel of layout 14 without an error
and wrote an image of format 4 and layout 16, whose `target` answered `nil` again. An old `corpus/`
in the working directory is enough for that, since the search takes it first (ADR-021 G.1), and
"rebuild it with `manytalk build`" sends the owner of an old image there.

- **It is a number, and no comparison of the classes' slots.** `target` is a plain read of a slot
  whose meaning has changed, which no list of slots shows. The builder does compare those of
  `ExportProjection` and, since this note, of `StructuredFailure`, which the runtime writes by
  position; that finds a missing slot and nothing else.
- **Who compares:** `session::check_kernel_layout`, wherever a kernel is built (`build`, with and
  without `--project`; `run`, `test`, `serve` and `mcp` when they build an image themselves) and in
  `verify`. Sources without the file are older. A root without a package named `Kernel-Objects`,
  whatever its folder is called, is no kernel and is not refused. The planner compares nothing, so
  the small corpora of the crates' tests need no number. `lint`, `convert` and `inspect` only read.
- **It is a file and no key of `package.st`,** because of the other direction: a binary of layout 14
  passes over a key that it does not know, and over primitives that it does not have, and builds
  these sources without a word. It refuses a `.st` file that is neither `package.st` nor a class's
  or an extension's. The browser's write-back, which writes a `package.st` anew from the package's
  record, does not touch the file either.
- **A change of the layout writes the number there in the same commit.** A test compares it with
  `RUNTIME_LAYOUT_VERSION`. The corpus hash leaves the file out, since the image's header has the
  layout.

Header, format kinds, well-known classes and bytecode (2) are unchanged. `manytalk version` prints
`(image format 4, bytecode 2, runtime layout 16)`.

## Amendment (the verifier asks the counts, 2026-12-27)

Two instructions carry a number that has to agree with what they name, and the verifier asked only whether
the stack held as many values. `VerifyErrorKind::Count` is the rule:

- **`send` and `superSend`** have as many arguments as their selector takes, by the rule that `perform:`
  and the installation of a method use (`mt_bytecode::selector_arity`; ADR-021's amendment on a selector's
  first letter). Every Symbol has a count, so the rule needs none that is well formed: `#'a b'` takes none.
  With the install primitive's check, which asks the same rule, a send reaches a method of its own number of
  arguments.
- **`createBlock`** copies no value. A block reaches the variables around it through its context (§6.8.3),
  and the runtime has no other form; the operand stays in the encoding.

Both compilers have always made such code, so nothing that they compile is refused. The in-image
`BytecodeVerifier` has the same rule in the same words. The other operands name a literal, a slot or a place
in the code, and these the verifier has always asked; `sendSpecial` carries no count, and the number of its
selector is checked as it is decoded. An image is not verified when it is loaded, as before: its methods were
verified when they were made. Bytecode version, image format and runtime layout are unchanged.

Tests: `a_send_has_its_selectors_arguments` in `mt-bytecode`; `BytecodeVerifierTest >>
testASendHasItsSelectorsArguments` and `testAModelWithAnotherCountIsNotAssembled`.

## Amendment (slice WS-LY2: the numbers of instance variables change, and some go by name, 2027-01-01)

§28.3 lets a class get other instance variables while its instances exist and its methods run. An instruction that
reaches a variable of the receiver carries the variable's slot number, so the numbers have to follow.

**Code is renumbered, not recompiled.** `mt_bytecode::renumber` writes the new numbers into a copy of the bytecodes, by
the plan that also moves the instances' slots (`mt_core::reshape`). No instruction changes its length or its place, so a
running activation goes on at its `pc`. The result is the compiler's: of the corpus's 10,186 instance methods whose class
has variables, with their 20,694 blocks, none differs from the same source compiled under the changed headers
(`mt-boot/tests/renumber.rs`, three random changes of every class). A `BYTECODES` slot gets a new `ByteArray`. The old
one is a completed value, which nobody writes and a program may hold.

**Three instructions that no image carries.** Where no number can name the variable, the access goes by name:

| Opcode | Instruction | In place of |
|---|---|---|
| 0x0A | `pushReceiverVariableByName entry` | 0x00 |
| 0x14 | `storeReceiverVariableByName entry` | 0x10 |
| 0x1D | `popStoreReceiverVariableByName entry` | 0x18 |

That is so for a variable that the change removed, and for one whose number has passed 255 where the instruction has one
operand byte. The operand is an entry of a list that the session keeps for the class the code was compiled for. At each
access the interpreter asks the entry where the receiver has the variable at that moment and carries out the ordinary
instruction with that number, or signals `FieldRemoved` before any effect (F-34.3-595). A class has at most 256 entries. An
entry that no code uses is given back at the next change that renumbers the class; a change that needs more is refused.

**An entry holds the variable's place, not its name.** What old code means by a name is the variable that had it when the
code was compiled. A later change may give the name to another one: remove `b` and call `c` `b`, and code that looked `b` up
would read and overwrite what was `c`. So an entry says which instances have the variable and at which number: pairs of a
class, which stands for all below it too, and a slot. Every change carries the pairs along by the maps that move the
contents, so an entry and the contents can't part. Names have no say, and the name that `FieldRemoved` tells is text.

- *Several pairs* arise where a class loses a variable that classes below it keep. An instance of the class itself has it no more;
  if the class gets it back from below, it gets a new one, and only the instances of those classes have the old one.
- *Gone is for good.* A variable that is added later under the name of a removed one is another variable: it begins with
  `nil`, old code goes on to signal `FieldRemoved`, and code compiled since reaches it. §28.3 says what an access to a removed field
  does, and doesn't speak of a later one of its name. This reading never shows old code the contents of another variable.
  (A variable removed and added under its name in *one* change was never gone: fields correspond by name.)
- *Not chosen: a number for each variable* (its class, its name and the change that made it). It would have to stand beside every
  layout, in the image too, to say what the maps say already.

**Who refuses them.** They mean something in one session alone. So:

- the verifier refuses them (`VerifyErrorKind::SessionOnly`), and no compiler writes them;
- `mt_boot::save_heap`, the only writer of images, refuses a heap in which an installed method or a block of one has such an
  instruction, and names the method;
- the interpreter answers an error before any effect for an entry that the session never gave.

**No load looks for them.** A load reads no bytecodes today, only their version. To look at some 38,000 code objects at
every start, for what the one writer of images has refused already, would be paid by every start of every program.

Bytecode version (2), image format and runtime layout are unchanged: no image has the new opcodes, and every image that
there is means what it meant.

## Note (runtime layout version 17 and image format 5: immediate Floats; slice WS-SP5, 2027-01-01)

A Float that fits is an immediate (ADR-001's amendment on SmallFloats). In an image of format 4 every Float is an object:
in literal frames, in values and in the objects of a program. Opened as it is, its `1.5` would not be `==` to a `1.5` that is computed.
To convert it would mean to look at every slot, and to complete every value with a Float in it anew. An image can be built again from its
sources, so it is refused, by the format and by the layout, with the remedy.

The file's structure, the bytecode and every slot of the runtime's objects stay. The class index for SmallFloats, which the metadata
always had room for, is now that of `Float`.

**In the same version, which no release has had yet: two slots more in a `transfer_receiver`** (ADR-011's amendment on the control of a region;
§4.17.5, §4.19.2), appended: `DOMAIN` (6), the receiving domain, a process by its pid or an actor by its packed id `p` as `-1 - p`, and
`REGION` (7), the `RegionDescriptor` of the claimed unit's region; 8 slots.

## Amendment (§28.1: a context is a view of a running activation, 2027-01-02)

This record has `thisContext` produce a lazy context, whose accessors are primitives. They answered whatever the heap object held, so a kept context showed
the receiver and the variables of an activation long ended, `tempAt:put:` stored into them, and another process was refused the variables alone. §28.1 has a
table for all of it, and the primitives follow that.

- **Three questions in this order:** is it the asking process's activation (`OwnershipError`), has it ended (`InvalidContextOperation`), and what is asked. The
  process comes first, so another one doesn't learn from the error whether the activation lives. Whether it has ended, the frame's stamp tells
  (`live_frame_of_context`), at no cost for an activation that nobody looks at.
- **Identification** is for everybody and for ever: `process`, `method`, `selector`, `pc`, `isBlockContext`, `printString`. An activation that has ended or is
  another's is printed with the class of its method, since its receiver can't be asked.
- **The source position**, `sourceRange`, is no part of the compiled code: no table of positions in a method, and none in an image. Who asks has the method
  compiled again from its source by a generator that records for each instruction the expression it belongs to (`PositionedGenerator`, `SourcePositions`),
  at about ten microseconds a character of the source. Who asks for a whole stack has each method compiled once and says how many characters it is worth
  (`SourcePositions class >> ofCharacters:`). It answers only where the result is the method's code, by the comparison that the fixpoint of the compilers makes, and
  `nil` otherwise. For an activation that has ended or is another process's it answers the whole method or block: §28.1 wants a source position of it too,
  nothing writes down where one is when it returns or is unwound, and the last position that somebody asked for would pass for the one where it ended. A table would have cost memory in every image, a new format, and the same work in two compilers, for an answer that tools ask for.
- **No write and no control.** `contextTempAtPut` is gone. The corpus has the customary selectors, `tempAt:put:`, `sender:`, `return:`, `restart`, `terminate` and
  their kin, which refuse: a program from elsewhere gets the reason and no `MessageNotUnderstood`.
- **The home** of a block that isn't the asking process's is a `HomeDescriptor`, a value made of what the capture manifest says (§6.8.8).
- **`[ … ] value` with `thisContext` in the block** is a closure and has an activation of its own. ADR-004 merges such a block into its method, which nobody
  sees but `thisContext`. The blocks of the control messages stay merged, and `thisContext` there is the method's, as in other Smalltalks. What a method that is
  called from a merged block finds with `thisContext sender` is the method around the block: to show the block there every such block would have to be a closure.

## Amendment (runtime layout version 18: an activation's environment and the view of it are two objects, 2027-01-02)

Until now one object did two jobs: it was where the variables lie that an activation's blocks share, and what `thisContext` answered. §28.1 wants the second to
"keep alive nothing that the activation held", and the first has to outlive the activation as long as a block does. One object can't do both, since the collector
can't tell who holds it.

- **`VariableEnvironment`**, the well-known class 82, appended: `PROCESS`, `CODE`, `OUTER`, `HOME`, `FRAME_ID`, `GENERATION`, `RECEIVER`, `VIEW`, then the arguments and temporaries.
  Made where a `Context` was. `PC`, `SENDER` and `CLOSURE` are gone: nobody read the closure, `sender` is found in the stack, and the position belongs to the view.
- **`Context`**: `PROCESS`, `CODE`, `PC`, `FRAME_ID`, `GENERATION`, and no variables. Made when it is asked for; `VIEW` keeps it, so that one activation has one. It doesn't refer
  back. A live view reads through its frame.
- **A return stores nothing any more.** It wrote the position into each environment, in the interpreter and in both code generators. So the position of a view is that of the
  last question, and an activation that ended before anybody had asked has none (0).
- **In a transaction** both lie with the frame: outside the attempt for a frame that is older, in the enclosing label for a layer's. The store into `VIEW` is bookkeeping, without an undo
  entry, which a view that outlives the attempt allows.
- **Who reads a closure by number** doesn't get its environment: `basicAt:` signals `OwnershipError`.

Against the commit before, on a quiet arm64 machine, eleven runs of each by turns; the middle time, and the instructions of the whole process:

| | compiled | interpreted |
|---|---|---|
| sends | -1.1 %, instructions -0.3 % | +1.2 %, +4.5 % (0.0 and -0.3 % in two other counts) |
| the value of a block | 0.0 %, 0.0 % | +1.2 %, +0.1 % |
| a loop | -0.1 %, +1.0 % | +2.8 %, 0.0 % |
| an enumeration with a block | 0.0 %, -0.7 % | 0.0 %, 0.0 % |
| an activation that makes a block | -9.6 %, -9.8 % | -6.6 %, -7.8 % |
| `thisContext sender` | +30 %, +29 % | +20 %, +17 % |
| a walk of 50 senders | +28 %, +25 % | +12 %, +12 % |
| an error, signalled and handled | +5.1 %, +5.3 % | +4.5 %, +2.9 % |

The interpreted loop takes longer for the same instructions. Nothing that it runs was changed, so it is probably where the code lies in the binary; such a
swing is reported and not hunted (D75). Dearer are those who look, by a second object each time.

The image format stays 5, which no release has had yet, and an image has neither object.
