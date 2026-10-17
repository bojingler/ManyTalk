# ADR-005: Bytecode set and image format

Status: Proposed (defaults apply)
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
  `LargeInteger` byte objects.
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

## Consequences

- The verifier makes "no store into an argument" and "every store is a barrier" structural
  properties of installed code, not conventions.
- `manytalk verify` can detect any divergence between sources and image by recompiling and
  comparing the content hash.
- Descriptors are retained in the image while any value, schema or reconstruction record needs
  them (§28.6.6, §19.11.12).

## Open questions

- Extended operand encodings for large literal frames and deep scope levels.
- Whether the image embeds the web assets (default yes, as `ByteArray` values) or references a
  directory.
