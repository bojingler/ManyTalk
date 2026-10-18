# ADR-016: Failure export beyond the fixed vocabulary — reference-free values, declarative projections, contained describers

Status: Accepted (owner approval 2026-10-18: "ADR-016 and the amendment to ADR-001 approved",
after the owner's proposal of an optional trusted-serializer extension that keeps the baseline
strictly declarative)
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
(truncating it). Nothing lets a specific class describe itself. The owner proposed an optional
trusted-serializer extension through which specific classes register a verified serializer, with
the baseline kept strictly declarative.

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
  at once, without the walk, for every recipient and mode (§7). `#completedValue` export becomes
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
- Describers: not before M5a, on the owner's request.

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

## Open questions

- The exact set of kernel projections (which streams, which views) is decided with the slice.
- Whether DAG sharing deserves an explicit non-identifying `#seen` mark instead of describing a
  shared subobject again; revisit with real diagnostics.
- Whether reporting limits should be adjustable per observation site (an `awaitOutcome` option,
  a transaction option) rather than only per projection and per export.
