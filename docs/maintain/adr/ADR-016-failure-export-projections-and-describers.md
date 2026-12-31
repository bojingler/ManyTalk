# ADR-016: Failure export beyond the fixed vocabulary — reference-free values, declarative projections, contained describers

Status: Accepted (the administrator's approval 2026-10-18: "ADR-016 and the amendment to ADR-001
approved", after the administrator's proposal of an optional trusted-serializer extension that keeps
the baseline strictly declarative); §2–3 implemented 2026-10-18 (WS-V, runtime layout version 3; see
the implementation notes), §4 not built
Date: 2026-10-18
Spec: §19.1–19.11 (failure export; in particular §19.3 value encoding, §19.5 discarded
allocations, §19.7 schemas, §19.8 reporting limits, §19.11.3–19.11.12 declarative escape
schemas), §1.3 (completion), §7 (boundary validation), §9.7 (failure publication), §16.7 and §20
(witnesses), §18.2 (abort-boundary interception), §27.6.4 (minimal failure), §28.3 (code
modification), §30.1 (effect classification)
Related: ADR-001 (amended: FORMAT bit 14 marks reference-free values), ADR-004 (class-header
declarations), ADR-006 (failure export in transactions), ADR-011 D and F (the boundary engine and
the trusted encoder), ADR-015 (completed values are read with plain access)

## Context

The owner observed that the declarative escape schemas of §19.11 are safe but may be too
restrictive for debugging. An exception that holds a large immutable diagnostic structure must
either encode it as a `#completedValue` (expensive, or impossible when it contains identity
references), omit it (losing the information) or pass it through a descriptive conversion
(truncating it). Nothing lets a specific class describe itself. The administrator proposed an
optional trusted-serializer extension through which specific classes register a verified serializer,
with the baseline kept strictly declarative.

**What the specification fixes.** §19.3: "Encoding must not invoke arbitrary application:
equality; hashing; printing; serialization", and "Registration of an arbitrary application
serializer does not establish a trusted failure-export encoding." §19.7: a declaration "is
descriptive, not executable extraction or reconstruction code", and "Ordinary method replacement
cannot install or replace arbitrary schema callbacks". §19.11.3 keeps the validator and the
encoder in the protected semantic core; §19.11.5 lists what extraction never invokes (getters,
constructors, equality, hashing, printers, serializers, validation blocks, conversion callbacks);
§19.11.12 forbids method replacement from changing an established schema's behaviour. A
serializer called *by the encoder* is therefore outside the specification, not merely risky.

**Why the rule matters in ManyTalk.**

- *Mandatory paths.* Export runs while a transaction rolls back and while a finished child is
  published and settled, and those must complete even when reporting resources are exhausted
  (§19.11.11). The M2 encoder falls back to a `MinimalFailure` that packs into a SmallInteger so
  that settlement allocates nothing (§27.6.4, ADR-011 F). Application code there can loop, raise,
  wait or exhaust memory.
- *Tentative state.* In a transaction the export reads state that rollback discards; allocations
  made there live in attempt chunks that rollback drops, and every read joins the witness that
  closed parallel children must revalidate (§19.11.5, §16.7, §20).
- *Method replacement.* A serializer's callees are ordinary methods, so code modification would
  change what an established schema exports (§19.11.12).
- *Authority.* Extraction must not read more than the failing execution may read (§19.11.5).

**The three cases against what M2 built.**

| Case | What limits it | Answer |
|---|---|---|
| A large `#completedValue` is expensive | The encoder (`mt-facilities/src/failure.rs`) passes a completed value by reference; the cost is the boundary engine's walk over its embedded identity references, bounded by `MAX_DEPTH` 64 and `MAX_NODES` 65 536 (`mt-authority/src/boundary.rs`). A larger or deeper value fails `TooDeep`, and the export falls back to descriptive delivery with the field omitted. | §2: reference-free values are admitted without the walk. Copying a value allocated inside an aborted attempt (§19.5, M5) stays necessary and bounded by the reporting limits. |
| It contains identity references | §19.1 and §19.5: identity objects allocated in the aborted scope never survive. No serializer can change that; it can only describe them. | §3: a declared, bounded description, produced by the trusted encoder. |
| A descriptive conversion truncates | The vocabulary of trusted conversions is small and fixed (§19.11.7). | §3 extends it with class-declared projections; §4 adds application describers as an opt-in extension. |

One idiom needs no extension at all: the signaling code computes the description as a value when
it creates the exception (`ParseFailure new report: aReport asDiagnosticValue; signal`) and the
schema declares the field `#completedValue`. Its cost is eagerness: the description is computed
even when a local handler handles the exception.

## Decision

### 1. The baseline stays strictly declarative

Escape schemas keep exactly the mechanism of §19.11. The trusted encoder never sends a message to
an application object, and the conformance rows that pin it (F-34.3-175: extraction runs no
method of the exception; F-34.3-176: reconstruction runs no constructor) stay as they are.
Conformance runs use the baseline only; §4's describers are off in them.

### 2. Reference-free values

A completed value is **reference-free** when its representation contains no identity reference at
any depth: every slot holds an immediate (SmallInteger, Character, SmallFloat), `nil`, `true` or
`false`, or a completed value that is itself reference-free. Completed byte and word values
(`String`, `Symbol`, `ByteArray`, `LargePositiveInteger`, boxed floats) are reference-free.

- **Recorded at completion.** Completion (§1.3) computes the mark from the slots' marks in
  O(slots) — the parts of a value are completed before it — and stores it in FORMAT bit 14
  (`REFERENCE_FREE`, the ADR-001 amendment of this record). A clear bit means "not known to be
  reference-free", so images written before the change are correct without migration, and an
  object that is not reference-free is validated exactly as before.
- **Used by validation and export.** The boundary engine admits a reference-free completed value
  at once, without the walk, for every recipient and mode (§7; since 0.10.0 a failure summary alone
  has it walked, for a request in it, ADR-041 H.2). `#completedValue` export becomes
  O(1) for such values, independent of size and depth; `MAX_DEPTH`/`MAX_NODES` keep bounding
  only values that embed identity references. Copying a reference-free value out of an aborted
  attempt (M5) needs no reference validation.
- **Unchanged.** Equality, hashing and the value's protocol do not observe the mark; the
  reflection protocol does not expose it (it is an implementation observation, §31).

### 3. Declarative export projections

A class — identity or value — may declare an **export projection**: a declarative description of
its instances that the trusted encoder produces with raw slot reads. Projections extend the
"other explicitly declared protected encoding rules" of §19.11.5 and the trusted descriptive
conversions of §19.11.7. A projection describes; it never preserves identity, aliasing or the
original class (§19.5).

**Declaration.** Class-header data, as `#escapeSchema` (decision D6, ADR-004):

```smalltalk
"ParseReport.class.st"
Class {
	#name : #ParseReport,
	#superclass : #Object,
	#instVars : [ 'source', 'errors', 'tree', 'scratch' ],
	#exportProjection : { #fields : { #source : #immutableText, #errors : #projection, #tree : #projection }, #limits : { #depth : 32, #nodes : 20000, #bytes : 1048576 } },
	#category : 'Compiler-Diagnostics'
}

"ParseFailure.class.st"
Class {
	#name : #ParseFailure,
	#superclass : #Error,
	#instVars : [ 'report' ],
	#escapeSchema : { #tag : #ParseFailure, #delivery : #typed, #fields : { #messageText : #immutableText, #report : #projection } },
	#category : 'Compiler-Diagnostics'
}
```

- **Field kinds.** The schema vocabulary of §19.11.4 (`#scalar`, `#immutableText`,
  `#immutableBytes`, `#completedValue`, `#survivingReference`, `#optional`, `#boundedSequence`)
  plus `#projection`: describe the referenced object through the projection of its class. A field
  the projection does not name is never read, as with omission (§19.11.6), and no hidden reference
  to it remains.
- **Kernel projections.** The kernel's collections (`Array`, `OrderedCollection`, `Set`,
  `Dictionary`, `Interval`, `StringBuilder`, `ByteBuffer`, the streams) have built-in projections
  provided by the trusted encoder: their logical elements, or associations, as a bounded
  sequence, each encoded as a value where admissible and otherwise through its own class's
  projection. The application never has to describe kernel layouts.
- **Descriptor.** A projection is validated completely when its class is established (in the
  boot phase or by a run-time definition): the fields resolve, the kinds are known, the limits are
  valid. It becomes an immutable descriptor with a fresh nominal tag identity (as §19.11.2 gives
  schemas), retained while referenced (§19.11.12). Class-layout changes incompatible with an
  established projection are rejected; establishing one is code modification and is forbidden
  inside transactions.
- **Inheritance.** A projection applies to instances of its class and of subclasses that declare
  none. A subclass instance described through an inherited projection is marked `#inherited` and
  records its own safe class name; its additional fields are not read. (Schemas, by contrast, are
  not inherited, §19.11.2: a schema promises typed reconstruction, a projection only describes.)

**Encoding.** The trusted encoder produces a fresh read-only `ProjectedDescription` value: the
projection tag, the safe class name of the described object, the described field names with their
encoded values, and explicit marks.

- **Marks.** `#truncated` with its reason (depth, nodes, bytes, sequence length), `#cycle`,
  `#unreadable`, `#noProjection` (the referenced object's class declares none: only its safe class
  name is recorded), `#inherited`. Truncation and conversion are always explicit (§19.11.7).
- **No aliasing.** A shared subobject is described again at each occurrence and counts against the
  budget each time; a reference back to an object on the current path is cut with `#cycle`, the
  bounded notation of §19.11.9. No identity or aliasing relationship is exported (§19.5).
- **Authority.** The encoder reads with the failing execution's read authority (§19.11.5): an
  object that execution may not read is recorded as `#unreadable` with its safe class name only.
- **Bounds.** The projection's `#limits` apply, capped by the export's reporting limits (§19.8).
  Every allocation is `AllocationClass::Reporting`; exhaustion ends in the existing minimal
  failure (§27.6.4), so mandatory paths stay unaffected.
- **Transactions.** Projection reads are payload extraction: they belong to the failing attempt's
  witness (§19.11.5, §16.7, §20). The description is a fresh value, so no discarded identity
  survives (§19.5).
- **Delivery.** Typed reconstruction installs the `ProjectedDescription` in the field declared
  `#projection`; descriptive delivery lists it as a payload. Either way the application receives
  a description and knows it: the field's declared kind says so, and the value is never presented
  as the original object (§19.3).

### 4. Contained describers (optional extension, outside the baseline)

A **describer** is the lazy form of describing at signal time: application code that computes a
description only when a failure actually crosses a boundary, and that computes nothing the failing
code could not have computed itself before signaling. It is the owner's verified serializer, with
"verified" meaning enforced by the runtime rather than trusted.

- **Declaration.** `#exportDescriber : #describeForExport` in the class header names a unary
  instance method. The field kind `#described` uses the describer when describers are enabled,
  else the class's projection, else a `#noProjection` description. A program written for
  describers therefore runs unchanged, with less detail, when they are off.
- **Captured at establishment.** The descriptor holds the `CompiledMethod`, so replacing the
  describer method changes nothing that is established. The methods it sends are ordinary and
  follow the current code: the extension's documented, weaker guarantee against §19.11.12.
- **Where it runs.** In the failing execution, once the runtime knows that the failure will cross
  a boundary and before unwinding: an unhandled failure of an independent child or an actor turn
  before publication; a transaction failure at the abort-boundary interception (§18.2). Never
  inside the trusted encoder, never during settlement, never when the reporting reservation fails
  (exhaustion), never for invalid speculative attempts or internal conflict retries (§19.2),
  never for a cancellation outcome, never in Level 0.
- **Verified by enforcement.**
  - *Authority:* the failing execution's read authority; writes only into objects the describer
    allocated, in a fresh export allocation domain; any other store is refused.
  - *Effects:* only primitives classified pure or immutable-read (§30.1) and allocation in the
    export domain. Shared storage, actors, futures and tasks, waits, checkpoints, I/O, clocks,
    entropy, reflective writes and code modification are refused before effect.
  - *Budget:* an instruction budget and an allocation quota taken from the reporting limits; no
    waits; cancellation masked for the duration.
  - *Containment:* an exception, a refused effect or an overrun ends the describer and falls back
    to the projection (else `#noProjection`), marked `#describerFailed` with the reason.
- **Output.** The result must be a completed value admissible as `#completedValue` (§19.3–19.5).
  It is wrapped as a `ProjectedDescription` marked `#described`: application-described, never
  faithful.
- **In a transaction.** The describer runs inside the aborting attempt: its writes are tentative
  and discarded by rollback, its reads join the witness, and of its allocations only the result
  leaves, copied out by the encoder.
- **Gate.** Off by default; enabled only by an explicit image or session setting for development
  and debugging. Conformance runs keep it off, and the staged-conformance statement (M7) lists it
  as an extension outside the baseline.
- **When.** It needs the enforced effect classes of §30.1 (M5a) and benefits from Level 0's purity
  checks (§30, M8). Its contract is fixed now, so that corpus and tools can rely on `#described`
  degrading to projections; it is implemented only when projections prove insufficient for a
  recorded case.

### 5. Placement

- Reference-free values and projections: one slice after M2 closes, beside M3 — the encoder and
  the boundary engine (work stream F), the class-header reader and descriptor establishment (B),
  the kernel projections and `ProjectedDescription` (C), tests over both executors (D).
- Describers: not before M5a, on the administrator's request.

## Consequences

- Large reference-free diagnostics cross every boundary in O(1), whatever their size and depth.
- Identity graphs — parse trees, validation reports, request snapshots — cross as bounded,
  explicit descriptions, produced without application code; the encoder stays in the protected
  core and the baseline rows keep passing unchanged.
- One header bit (FORMAT bit 14) and an O(slots) step at completion; one more descriptor kind to
  validate, retain and save with the image; `ProjectedDescription` is a new kernel value class.
- A projection exports whatever its declared fields hold. As with schemas, what crosses is the
  class author's explicit decision, visible in the class header.
- Describers, when built, add a restricted execution mode and weaken §19.11.12 for their callees;
  they stay outside conformance and off by default.

## Implementation notes (§2–3, WS-V, 2026-10-18)

The slice of §5 built §2 and §3; §4 (describers) is not built. Runtime layout version 3 (ADR-005
note). Where the code departs from the record, the departure and its reason are given at the end.

**§2 Reference-free values.**

- *The bit.* `mt_core::Header0::REFERENCE_FREE` is H0 bit 14; `FORMAT_MASK` narrowed from `0x7F`
  to `0x3F` (kinds 5–63 stay unassigned and read as a corrupt header); `reference_free()` and
  `with_reference_free()` are the accessors. The collector clears only its own bits, so the mark
  moves with every copy.
- *Where completion computes it.* In `mt_heap::SharedHeap::complete_value`, not in `mt-values`:
  every path that completes a value — `mt-values` for the corpus, the boot's completer, the
  interpreter's stub semantics, run-time value classes — reaches that one function, so the heap
  alone guarantees "mark ⇒ no identity reference at any depth". It writes the mark with COMPLETED
  after one pass over the slots: an immediate, the heap's `nil` (by definition; in an image `nil`
  is itself a marked zero-field value) or a marked referent; byte and word values always;
  compiled-code and weak shapes never. The pass reads the headers the validation of `mt-values`
  has just read. `SharedHeap::is_reference_free` and `keeps_reference_free` are the readers.
- *Images.* Saved verbatim; the loader validates every mark — a mark on an object that is not a
  completed value whose slots keep it reference-free is `ImageError::Corrupt` — so a hand-made or
  damaged image cannot make the boundary engine skip a walk over an identity reference.
- *The boundary engine.* `boundary::validate` answers a marked root before it takes the
  authority tables' read lock, `validate_in` before its first classification, and the walk
  neither pushes, visits nor counts a marked part; `MAX_DEPTH` and `MAX_NODES` therefore bound
  only values with identity references (`deep_and_wide_values_with_identity_references_hit_the_limits`,
  `reference_free_values_pass_without_the_walk`).
- *The encoder.* `Encoder::admissible` and `#completedValue` answer a marked value at once.
- *Not observable to applications.* Equality, hashing, the barrier and reflection never read the
  bit. The §31 diagnostic `RuntimeDiagnostics isReferenceFree:` (primitive
  `valueIsReferenceFree`, effect diagnostics) exists for the tests.

*Measured* (Apple M4 Max, release; the benchmark `completion_cost_benchmark` in
`crates/mt-values/tests/values.rs`, median of 5 rounds, run three times before and after):

| Load | Before | After |
|---|---|---|
| completion of a two-field value over SmallIntegers | 294–302 ns | 292–296 ns |
| completion of a two-field value over two completed values | 88.4–90.8 ns | 89.8–92.0 ns |
| completion of a 4096-byte String | 1926–2020 ns | 1923–1935 ns |
| 500 000 `Association key:value:` in the image | 470–481 ms | 470–480 ms |
| 20 000 4097-byte Strings built with a `StringBuilder` | 1271–1292 ms | 1279–1292 ms |
| 100 000 shared-cell writes of a 61-level `Association` chain | 260–270 ms | 36–38 ms |
| 10 000 futures capturing and answering that chain | 247–250 ms | 193–204 ms |

The mark costs nothing measurable at completion; admission of a deep value becomes O(1)
(7× for the shared-cell write, where the walk dominated, and the two walks of a future's capture
and result, about 5 µs, gone). A chain 1000 levels deep — rejected with `TooDeep` before — now
crosses every boundary (`ReferenceFreeValueTest`).

**§3 Declarative export projections.**

- *Declaration.* `mt-syntax` reads `#exportProjection` into `ExportProjectionDecl` (`#fields` a
  dictionary of kinds, `#limits` a dictionary of integers, other keys kept for the validator).
  `mt_boot::projection::validate_projection` validates it completely while the class is planned
  (`BootErrorKind::Projection`): no key besides `#fields` and `#limits`; every field an instance
  variable of the class (inherited ones included) named once; every kind in
  `REPRESENTATION_KINDS` (the vocabulary of §19.11.4 plus `#projection` and `#described`); every
  limit one of `#depth` 1..64, `#nodes` 1..2^20, `#bytes` 1..2^30, `#sequenceLength` 1..2^20,
  named once; no declaration on a kernel class. The same validator checks the kinds of every
  escape schema now (§19.11.4: "unsupported representation kinds are rejected at schema
  establishment"); every schema of the corpus already used known kinds.
- *Descriptor.* `ExportProjection` (`corpus/Kernel-Exceptions`, well-known class 50) with the
  layout `mt_core::layout::export_projection`: `projectedClass version fields kernel depthLimit
  nodeLimit byteLimit sequenceLimit`, read-only, its identity the nominal tag (`tagIdentity`
  answers it). It lives in the new class-object slot `class_object::EXPORT_PROJECTION` (15; the
  class object has 16 runtime slots, so class-instance variables start at 16), is retained by
  its class and saved with the image, and no method replacement reaches it. `ExportProjection
  for: aClass` (primitive `exportProjectionFor`) answers the class's own, `describing:` the one
  along the superclass chain. Run-time definitions establish one through
  `ValueClass named:fields:equalityKey:constraints:exportProjection:` (`valueClassDeclare` by
  arity; `mt_boot::define_value_class` validates it with the same validator before anything is
  created) — value classes are the only classes defined at run time.
- *Kernel projections* (the first open question, decided): `Array` (`#indexed`),
  `OrderedCollection` (`#ordered`), `Set`, `IdentitySet` (`#set`), `Dictionary`,
  `IdentityDictionary` (`#dictionary`), `StringBuilder` (`#text`), `ByteBuffer` (`#bytes`),
  `ReadStream`, `WriteStream`, `ReadWriteStream` (`#stream`) — real `ExportProjection`s with the
  `kernel` slot naming the extraction, so `for:` answers them and an application subclass is
  described through them, marked `#inherited`. They list `#size` and `#elements` (the logical
  elements, the internal array by instance-variable name), `#size` and `#associations` (fresh
  `Association`s of encoded keys and values, or the association itself when it crosses as a
  value), `#size` and `#contents` (a fresh String or ByteArray within the byte budget), or
  `#position`, `#readLimit` and `#collection`. `Interval` needs none: it is a reference-free value
  and crosses as itself. `CollectStream` and `SelectStream` have none (their state is a source
  stream and a block), nor do the shared facades (`SharedQueue`, `SharedDictionary`: their
  contents are shared storage, reached through primitives).
- *`ProjectedDescription`* (`corpus/Kernel-Concurrency`, well-known class 51) is a value class:
  `projection className fieldNames fieldValues marks truncation`, completed by the encoder through
  the value semantics (`Interpreter::complete_value`). `className` is the class record's name
  Symbol, never the class. The marks are a SmallInteger bit set (`marks` answers the Symbols);
  `truncation` keeps the first reason.
- *Encoding.* In a projected position a value crosses as itself when it is admissible as a value
  for the recipient (immediates, `nil`, booleans, reference-free values in O(1), completed values
  whose identity references pass); anything else is described through the projection of its
  class: its own, a superclass's (`#inherited`), a kernel one — or, with the class name only,
  `#noProjection`, `#cycle` (an object on the current path), `#truncated` `#depth` or `#nodes`,
  `#unreadable`. Such a marks-only description carries no projection and no field arrays, so it
  is itself reference-free. The fields are read with `rt_slot` by instance-variable name; no
  message is sent to the object (`testEncoderSendsNoMessageToTheDescribedObject`), and before an
  object's slots are read the producer's authority context must grant the read
  (`mt_authority::resolve`, `Access::Read`): another owner's object, or a runtime-protected one,
  is `#unreadable`. A shared subobject is described at each occurrence.
- *Bounds.* `Limits` gained `projection_depth` (32), `projection_nodes` (65 536) and
  `projection_bytes` (1 MiB); `sequence_len` (1024) caps sequences. A projection's declared
  limits narrow the caps for the subtree it describes: `#depth` levels from its object, `#nodes`
  and `#bytes` from the counts at its object, `#sequenceLength` per sequence. A node is a
  description or an encoded field or element value; the bytes are those of text and bytes the
  descriptions carry (`#immutableText`, `#immutableBytes`, a builder's contents) — a value in a
  projected position crosses whole, by reference, and is not counted. The encoder recurses
  natively, bounded by the depth cap (64 at most).
- *Allocation.* Every allocation — description, field arrays, cut copies, `Association`s — is
  `AllocationClass::Reporting` and follows the fault hook (`DuringFailureEncoding`,
  `FailureEncode`), so `RuntimeFaultInjection failAt: #duringFailureEncoding ... nth: k` reaches
  the middle of a projection; any failure makes the whole export the minimal failure
  (`projection_exhaustion_at_every_reporting_allocation_ends_in_the_minimal_failure` fails each
  Reporting allocation of a full export in turn; `testExhaustionEndsInTheMinimalFailure` in the
  fault-injection build).
- *Delivery.* `#projection` never violates its kind, so a typed schema stays typed: typed
  reconstruction installs the very description the outcome carries, descriptive delivery lists
  it (`testParseReportGraphCrossesTyped`, `testDescribedFieldIsListedByDescriptiveDelivery`).
- *Transactions.* Nothing to do before M5: projection reads will join the failing attempt's
  witness there (ADR-006 amendment). Built by ADR-019's slices WS-X1.1 and WS-X1.2: see the
  amendment below.

*Tests.* Rust: `mt-core` (the bit and the layouts), `mt-heap` (completion, collection, image
round trip, a forged mark refused), `mt-authority` (admission without the walk, the walk still
bounding identity-bearing values), `mt-syntax` (the header key), `mt-boot` (validation,
lowering and the image round trip of projections and marks), `mt-facilities` (encoding with
explicit marks, the failing execution's authority, every export cap, exhaustion at every
Reporting allocation). SUnit, `Kernel-Tests`, both executors and the soak: `ReferenceFreeValueTest`
(6) and `ExportProjectionTest` (13, one of them needs the fault-injection build). The suite has
564 tests, 556 passing and 8 skipped under each executor.

**Departures from the record, with reasons.**

1. *A `ProjectedDescription` is reference-free only when it lists no fields.* Its fields sit in
   two read-only identity Arrays and the projection is an identity object: the value model has
   no variable-size pointer value. A description re-crossing a boundary is therefore walked — a
   level of description costs two to four levels of walk, so the default depth cap of 32 keeps
   ordinary descriptions within `MAX_DEPTH`. Marks-only descriptions cross in O(1).
2. *A value that is not of its declared kind* (an `#immutableText` field holding a
   `StringBuilder`) is described through its own class's projection instead of making the
   export descriptive as a schema violation does (§19.11.6): a projection only describes, and
   the substitution is explicit — a `ProjectedDescription` where the declaration promised text.
3. *Marks-only descriptions carry no projection*, only the class name, as the record says for
   `#unreadable` and `#noProjection`; for `#cycle` and the early truncations the projection
   would only tell which projection did not run.
4. *The fourth limit is named `#sequenceLength`*, after the truncation reason; the record's
   example shows `#depth`, `#nodes` and `#bytes` only.
5. *Kernel projections are descriptors*, not a table inside the encoder, so they have tag
   identities like declared ones and are inherited like them; a kernel class may not declare its
   own.

## Amendment (ADR-019 L: export at an abort boundary, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) amends this record for transactions. The describers' hook point (§4) is the abort
boundary's interception, which M5 builds without describers: they stay off by default and unbuilt
(ADR-019 L.1). At an abort boundary, the encoder's projections read in the attempt's view — the
exception's fields and owned payloads plainly, shared locations transactionally, its own redo first
— and join its read set, so a read that cannot be made consistent retries the attempt instead of
exporting; a completed value allocated inside the aborted attempt is copied out within the reporting
limits, the copy being the value (a reference-free one needs no reference validation, §2); the
allocations go outside the attempt's chunks with `AllocationClass::Reporting` (ADR-019 L.3).

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* the interfaces the
boundary will call — `mt_interp::TxHooks { reserve_failure, export, reconstruct }` with
`mt_interp::Export`, set by `mt_tx::install`, and `Recipient::AbortBoundary` with interim verdicts
— and `AllocRequest::outside_attempt`. The export through the attempt's view is WS-X1's (X1.1,
X1.2).

*Built in slices WS-X1.1 (2026-10-20) and WS-X1.2 (2026-10-21; ADR-019's implementation notes of
both):* a projection's allocations go outside the aborted attempt's chunks and the values it keeps
are copied out of them (X1.1); every read of a projected object's storage — its slots, its
collection's elements and table entries, a builder's or `ByteBuffer`'s bytes — goes through the
failure encoder's `Encoder::field` and `Encoder::bytes_of`, which read a shared location (a
region-0 object's or a shared region's) through the process's access mode and owner-only storage
plainly (WS-A9.4 routed them; X1.2 proved and finished them). Inside a transaction — at its abort
boundary, before the rollback, and in a `FailureDescription of:` it runs — the reads are the
attempt's: its own redo first, the rest joining its read set and validated with its other reads,
an extension past its read version revalidating them; a read that cannot be made consistent ends
the export, which retries the attempt instead of delivering anything, and the next attempt's export
describes its own view (§19.2). Outside a transaction the reads are the ordinary versioned ones, the
committed values. A projection never makes a delivery descriptive: an identity object the aborted
attempt allocated, read out of a shared slot — out of the attempt's redo buffer — or not, is
described rather than kept, so no reference into the discarded chunks survives (§19.5). The
authority check of the producer (§19.11.5) reads no location and joins no read set: authority is
not snapshot data (§16.7.2).

## Amendment (ADR-020 F: export at a child's boundary, 2026-10-22)

ADR-020 (M6's runtime interfaces, Proposed; its questions decided by the administrator on 2026-10-21, D35) amends this record: the export at a member's or a layer's boundary reads in that child's
view, and its reads join the child's read set and witness; a member's description is allocated
under a report label that its establishment relabels into the parent's (ADR-020 F.2).

*Built in slice M6.0 (2026-10-22; ADR-020 "Implementation notes (M6.0)"):* the hook signatures a reservation per boundary needs (ADR-020 F.5): `TxHooks::reserve_failure`
takes the site (`ReservationSite::Entry`, or `NestedEntry`, whose fault operation is
`#nestedEntry`) and the held reservation, and answers the one it secured; `TxHooks::reconstruct`
takes the reservation it spends. `Contribution.report` names a member's report label. The export
itself is unchanged; WS-X2.1 builds F.2, F.5's placement and arming, and F.6.

## Amendment (ADR-021: describers in the statement, `#exportDescriber` as data, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: describers (§4) are listed in the staged-conformance statement
of ADR-021 A.2 as an extension outside the baseline that 0.1 leaves out, with a test that the
surface refuses before effect (`Conformance-Statement`, WS-D7.1); `#exportDescriber` in a class
header is read and kept as data by the in-image header reader `ClassDefinitionReader` (B.1), as the
Tonel reader keeps it. Nothing of §2–3 changes.

*Declared in slice M7.0 (2026-10-23):* nothing changed here.

## Amendment (ADR-022: the summary census, the first tool for describers' purity, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: its note that describers would profit from
purity checks gains its first tool, the summary census (`manytalk inspect`'s `speculable methods`
line, slice B8.1); no change to describers.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):*
`mt_bytecode::summary::candidacy`, the census's function, called by nothing.

## Amendment (one size for what a description carries, 2026-12-24)

The specification of 2026-12-24 says what a size limit measures (§1.4 "Shared components", §19.8): the
**representation size** — each distinct representation among the values once, with its fields or its
elements, however many paths reach it and however it was built; a number by its bits. Two values that
are `==` are treated alike at every limit, a value within the limits is neither cut nor refused, and a
number is never shortened. The implementation notes above counted otherwise. A value in a projected
position counted one node whatever it held, a value the aborted attempt had allocated was copied once
for each path to a part (thirteen shared levels passed the 4096 nodes, and the program's exception
arrived as a `TransactionFailure`), and one it had not allocated was not counted at all. What replaces
them:

- **One payload.** `Limits::payload_nodes` (65 536) and `payload_bytes` (16 MiB) bound everything one
  description carries. `projection_nodes` and `projection_bytes` are gone. A node is a field of the
  exception, an element of a sequence, a description, or a field of a distinct value. The bytes are
  the elements of each distinct text, byte sequence, word value, character and number: a number's bits
  as §1.4 counts them, eight to a byte, rounded up — the unit is part of the limits' declaration, for
  `#bytes` too. A float takes eight, a small integer between one and eight.
- **What does not fit.** A field of the exception is omitted as a whole, with `TRUNCATED` and
  `OMITTED` and descriptive delivery; a text is still cut to `text_bytes`, a sequence to
  `sequence_len`. In a projected position a value is described instead, `#truncated` with `#nodes` or
  `#bytes`: through its projection where it has one, by marks alone where not, as every number is.
- **The order.** The `#projection` fields of an exception are encoded after the others, so that a
  large projection leaves no other field out; the description lists them in the schema's order.
- **A projection's own `#nodes` and `#bytes`** count what its subtree carries, each distinct value
  once, whether or not the payload counted it before.
- **Values described field by field** — they hold a reference that may not cross, or do not fit — are
  described once for each depth below one object, and all occurrences there share the description: a
  value has no identity that this could alias. An identity object is described again at each
  occurrence, as before. A cycle is cut at the identity object it passes through, where a value on the
  path was a place to cut too.
- **One mechanism.** `mt_values::Representations` holds the distinct representations a description
  carries. It finds the one of a value from its class and its content or from those of its fields, a
  component before its container, so that no comparison descends; its walk has a stack of its own,
  costs time and native memory in proportion to the stored size, and stops at the first limit it
  meets. `Encoder::carry` is the one way for a value into a description. At an abort boundary it
  copies what the walk found new, component before container, each once. The copies are roots like the
  encoder's pins (`Interpreter::exported`).
- **The boundary engine** judges a value whatever its size and nesting: `MAX_DEPTH` is gone, and
  `MAX_OBJECTS` (65 536) bounds only the identity objects a walk descends into, those of a transfer
  unit and read-only arrays (`Violation::TooLarge`, before `TooDeep`). Departure 1 and the open
  question on a description that crosses again beyond `MAX_DEPTH` are settled by it.
- **The cost.** A settlement's export walks each value it carries once, a reference-free one too, whose
  admission alone stays O(1).

## Amendment (what a `#boundedSequence` is, 2026-12-24)

§19.11.4 names a "bounded immutable value sequence". The encoder asked only whether the object had
slots that hold references and could no longer be changed. Every completed value with fields passed,
and every read-only object of the runtime. An Interval in such a field arrived, in a failure delivered
as `#typed`, as an Array of its fields, a Point as its coordinates, and the descriptor of a transfer
unit as the runtime's own slots. The receiver could not tell this from a sequence that the program had
given.

- **A sequence is an array literal or a read-only Array** (`asReadOnlyCopy`), and nothing else. It is
  the only object that the encoder takes apart. A restart's declaration means the same by its
  `#boundedSequence` (ADR-041 D), and both ask one function, `declarations::is_sequence`.
- **Any other object violates the kind.** In a schema the field is omitted and the delivery is
  descriptive (§19.11.6), as for a mutable Array before. In a projection the object is described by
  the rule for a projected position: a value crosses as itself, an identity object through its class's
  projection or by its class name. That includes objects that a program may regard as sequences: an
  Interval is a value with three fields, and its elements are what its methods compute, which the
  encoder does not run (§19.11.5).
- **The other kinds had no such gap.** `#optional`, `#completedValue`, `#survivingReference` and the
  elements of a sequence carry a value or a reference whole.
- **The `array` of a kernel layout is asked in the same way** (*Kernel projections*). An
  `OrderedCollection`, a set or a dictionary has its elements in an `Array` or an array literal. With
  anything else there the layout is one that the encoder does not recognise, and it lists no fields.
- **Nor does it recognise a `StringBuilder` whose bytes are no UTF-8** (amendment of 2026-12-27). Its
  `contents` would be a String, and no String holds them (§1.8). A builder can have such bytes through
  reflection or from a String under construction, and a count that ends within a character has the same
  effect. The description lists no fields then, and the failure is delivered.

## Amendment (a description that leaves a second abort boundary, 2026-12-26)

A `ProjectedDescription` was to cross every further boundary as the value it is. It does, but for one place.
Its fields lie in two read-only Arrays (departure 1), which are identity objects, and what a closed child's
boundary makes is allocated in the transaction around it. When the failure leaves that too, the Arrays belong
to the discarded scope (§19.5), and the encoder found an object of a class without a projection: the handler
got a `ProjectedDescription` that described a `ProjectedDescription`, `#noProjection`, and the report was lost.
So it was after `atomicNested:` in a transaction, and for an invocation of a collection in a transaction.

**The encoder describes the same object again** (`Encoder::described_again`), as the module `children` does with a
failure description: the projection, the class name, the marks and the reason of a truncation as they are, and
every field encoded again.

- *By its kind.* The projection names the kinds of its fields, and the kernel projections have fixed fields. A
  value is carried, a description below is described again, a sequence element by element.
- *A reference is judged for this recipient.* §19.4: "A parent allocation may survive a child abort but not a
  later parent abort". One that does not survive is described now, through its own class's projection, as it is
  in the attempt that fails. Its owner's authority is asked for, as for every object.
- *The report is that of a first description of the same graph*, in the order of the fields, as if every object
  had been made in the scope that fails first. Whatever can be limited is counted as there: by the payload, which
  the descriptions of one export share, and by the projection's own `#limits`. Those hold for the subtree that a
  projection describes (section 3), and an object to which the holder had kept a reference belongs to it as soon
  as it is described. `#depth` counts from the holder, wherever that lies in the later report. A description with
  marks alone is one node again, though it could cross as a value of six fields.
- *What an earlier boundary saw whole may be cut further out*, with its mark, where something before it is
  described for the first time. Example: a holder with `#nodes : 12` keeps a list of three elements and describes
  one of five behind it. The first boundary counts one node for the reference, and the second list fits. At the
  next one the first list comes before it with its own four, and the second is cut after four elements,
  `#truncated` by `#nodes`. So it would have been if both had been made in the inner scope. Where nothing new
  comes before it, nothing is cut twice.
- *Three differences from a first description remain*, and nothing told is wrong in any of them. What an earlier
  boundary has cut stays cut, also where a first description has room for it: a value that crossed there as
  itself, with a reference in it, had counted its fields. An object of an outer scope that leads back to itself
  is told one round more: a description does not know its object, so the reference that the first boundary kept is
  followed once before `#cycle`. And a description with marks alone that a program itself has put into its report
  counts as a value at the first boundary and as one node later, since nothing tells it from one that the encoder
  made; the report can only show more for it.
- *One that is too large as a whole* is described field by field too, `#truncated`, under the class name of
  the object. It had marks alone, and its own class name.
- *What a program has put into an object of the class* (2026-12-27) is described again only where the encoder
  could have put it there. The projection is an established one. The names are fields of that projection, or the
  kernel's for its kind, in their order and each once, in a read-only Array as long as that of the values. The
  marks and the reason of a truncation are among those that exist, and the class name is a completed Symbol.
  Anything else makes it an object like any other, of a class without a projection. It is refused as a whole,
  and no field is left out alone: the rest would pass for a faithful report (§19.11.7), and the encoder has made
  no part of it.
- *Nothing is taken over as it stands.* The names come from the projection or the kernel, so there are never more
  than it has fields. The class name is the interned Symbol. One that no table has is the program's own, and it
  counts in the payload before it is interned (§19.8). The fields are encoded.
- *A shortage* ends in the minimal failure, as at the first boundary (§27.6.4).

The text of the specification does not ask for this: projections are ManyTalk's (§19.11.4 lists the minimum), and
the loss was marked (§19.11.7). The purpose of section 3 does. No layout changes.

Tests: `ProjectionAtFurtherBoundariesTest`; `ProjectionFilledByAProgramTest`; `ProjectedReportGraphTest` compares random graphs with their first
description.

## Open questions

- ~~The exact set of kernel projections (which streams, which views) is decided with the
  slice.~~ *Decided:* see the implementation notes.
- Whether DAG sharing deserves an explicit non-identifying `#seen` mark instead of describing a
  shared subobject again; revisit with real diagnostics.
- Whether reporting limits should be adjustable per observation site (an `awaitOutcome` option,
  a transaction option) rather than only per projection and per export.
- ~~A `ProjectedDescription` holding another description that is no longer admissible as a value
  (a re-crossing beyond `MAX_DEPTH`) is described `#noProjection`.~~ *Settled:* the nesting of a value
  makes it no longer inadmissible (the amendment of 2026-12-24).
- An exception inside a projected graph has a schema but no projection and is described by its
  class name only; describing it through its schema is a possible extension.
