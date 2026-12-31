# ADR-010: Iterable, the common contract of collections and streams, with two roots

Status: Accepted (the administrator's approval 2026-10-17)
Date: 2026-10-17
Spec: §1 (every application-visible object belongs to exactly one branch; subclass creation
preserves the division), §30.1 (effect categories), §33.1 (immutable sequences versus owned
mutable collections), §33.2 (collection protocol contracts, parallel protocols); ADR-009
Decision 3 (class concepts reconsidered under the well-known names)

## Context

GNU Smalltalk consolidates collections and streams under one abstract class, `Iterable`, whose
only required method is `do:`; the rest of the enumeration protocol is defined in terms of it,
and `collect:`/`select:` on a stream answer lazy streams. The administrator asked for the same
consolidation in ManyTalk (2026-10-17), with the contract "the receiver can supply elements to a
block; enumeration may consume input; repeatability is not guaranteed".

The corpus today has `Collection` (identity branch, under `IdentityObject`) as the root of the
owned mutable collections and `ValueSequence` (value branch, under `ValueObject`) as the root of
the immutable sequences `String`, `Symbol`, `ByteArray` and `Interval`; `ValueSequence` repeats
the enumeration protocol of `SequenceableCollection` method by method. Streams
(`PositionableStream` and its subclasses) descend from `IdentityObject` directly, and only
`ReadStream` understands `do:`.

ManyTalk cannot copy the GNU hierarchy literally: the specification puts every object in exactly
one branch and requires ordinary subclassing to preserve that division, so no abstract class can
be the superclass of both an identity collection and a value sequence.

## Decision

1. **Iterable is a contract with two class roots.** The identity branch gains the abstract class
   `Iterable`, superclass of `Collection` and of a new abstract `Stream`. The value branch keeps
   `ValueSequence` as its root. Both roots implement the same contract, and one shared contract
   test (`IterableContractTest`, run against every concrete class of both roots) keeps them from
   drifting. The duplication left in `ValueSequence` is the price of the branch model and is kept
   to the dozen methods defined in terms of `do:`.

2. **The contract.** An Iterable supplies its elements one at a time to a block, evaluated in the
   enumerating process under that process's authority; enumeration never shares or transfers
   elements. `do:` is the only required method; the derived protocol is defined in terms of it
   and inherits its effects. Enumeration may consume the receiver's input, so repeating it is not
   guaranteed to supply the same elements, or any. Repeatability comes in three tiers:

   | Receiver | Effect of `do:` (§30.1) | Repeatable |
   |---|---|---|
   | value sequence | pure | always |
   | owned collection | immutable read of the receiver | while the receiver is not mutated |
   | stream | mutates the receiver's own position | no |
   | weak collection (`WeakArray`, `WeakIdentitySet`, `WeakIdentityKeyDictionary`; ADR-023 A.5, since slice WS-W1.1) | immutable read of the receiver, in this record's sense: it reads the receiver without changing it (in §30.1's categories a managed read, ADR-023 A.4 item 6) | for the entries something else holds; an entry nothing else holds may be gone at the next enumeration |

   A client that needs repetition asks for a collection (`isCollection`) or materialises one
   (`asArray`, `upToEnd`).

3. **Protocol placement.** In `Iterable` and `ValueSequence`: required `do:`; derived
   `do:separatedBy:`, `detect:`, `detect:ifNone:`, `inject:into:`, `anySatisfy:`, `allSatisfy:`,
   `noneSatisfy:`, `count:`, `includes:`; and the kind-preserving `collect:`, `select:`,
   `reject:`, abstract in `Iterable`: collections answer collections of their species, streams
   answer lazy read streams that pull from the source as they are read. Not part of the contract,
   and therefore defined on `Collection` and below: `size`, `isEmpty`, `notEmpty`, random access,
   `add:`/`remove:`, `readStream`, and the parallel protocols of §33.2 (`parallelCollect:`,
   `parallelDo:` and the reductions need a partitionable, repeatable receiver).

4. **Streams.** `Stream` is abstract under `Iterable`; `PositionableStream`, `ReadStream`,
   `WriteStream` and `ReadWriteStream` descend from it. `Stream >> do:` supplies the remaining
   elements until `atEnd` (the ANSI gettable-stream `do:`), so `detect:` and `includes:` consume
   as the contract says. The lazy transformation streams (`CollectStream`, `SelectStream`; reject
   is select with the negated block) are read-only streams over a source, owned by the process like
   any stream, and are Level 0-friendly because they allocate no intermediate collection.

5. **Names.** `Iterable`, `Collection`, `Stream` and `ValueSequence` are the well-known names; no
   selector of Smalltalk-80 or ANSI changes meaning for collections. Where a stream now answers
   differently from a classic image (a lazy stream from `select:`/`collect:`, a consuming
   `detect:`/`includes:`, no inherited `size`/`isEmpty` on the contract), the classic behaviour is
   a row of `docs/use/compatibility-plan.md`, not a kernel feature (ADR-009 Decision 3).

## Consequences

- One contract test instead of two hand-aligned protocols; new iterables (a `Generator` fed by a
  logical process in M2, shared collections over `SharedStorage` in M2) implement `do:` and get
  the derived protocol, stating their tier in the class comment.
- Effect summaries stay per method (§30.1): `Collection >> detect:` is an immutable read,
  `Stream >> detect:` a mutation of process-owned state; nothing in the contract makes an
  operation an external effect.
- The remaining duplication between `Iterable` and `ValueSequence` could only disappear with a
  shared-protocol mechanism, which would be a syntax extension and therefore a decision-queue
  item under D6 (standard Smalltalk first), not part of this change.

## Open questions

- A `Generator` stream over a logical process (milestone M2, with the scheduler).
  *Closed 2026-10-17 (ADR-011 H.7):* `Generator on: [ :yielder | … yielder yield: x … ]` runs the
  block in a `Task` created under `futureSnapshotting:` rules; elements cross through a
  `SharedQueue` (producer: the task; consumer: the enumerating process), so a generator supplies
  values — a process-owned element fails at `yield:` with `BoundaryViolation`; `do:` consumes
  (tier "stream"); `close` cancels the task through its control handle. The class comment states
  the tier and the restriction.*

## Decided (2026-10-17, with the contract test)

- **`WriteStream` is not iterable.** A put-only stream has no elements to supply, so it refuses
  rather than silently supplying nothing: `WriteStream >> do:`, `next`, `collect:` and `select:`
  answer `shouldNotImplement`, and `WriteStream >> isIterable` answers `false` although the class
  descends from `Stream`; everything `Iterable` derives from `do:` (`detect:`, `includes:`, …)
  fails through it. `ReadWriteStream`, which reads back what was written, restates the four
  methods and answers `true`. Rationale: ANSI's puttable-stream protocol does not include the
  gettable `do:`; a fresh write stream is always `atEnd`, so an inherited `do:` or a lazy
  `collect:` over it would supply nothing without a word, hiding bugs and making `isIterable`
  lie; the explicit refusal keeps one failure point. Classic images inherit the silent `do:` and
  fail on `next` only after `reset`; recorded as row 23 of `docs/use/compatibility-plan.md` (status
  `none`). Tested by `StreamTest >> testWriteStreamIsNotIterable` and
  `testReadWriteStreamIsIterable`.
- **Shape of the contract test.** `IterableContractTest` (package `Kernel-Tests`) holds the
  assertions once, against fixture hooks (`newIterable`, `elements`, `isOrdered`, `fixtureKind`,
  `absentElement`, `collectBlock`, `selectBlock`). It is concrete, with the read-only literal
  `Array` as its own fixture, and one small subclass per other concrete class overrides the
  hooks (`OrderedCollection`, `Set`, `Dictionary`, `Interval`, `String`, `Symbol`, `ByteArray`,
  `ReadStream`, `ReadWriteStream`, `CollectStream`, `SelectStream`): `manytalk test` enumerates
  every `TestCase` subclass regardless of `isAbstract`, so nothing abstract is left for it to
  run without a fixture.
- **Where the read protocol lives.** `upToEnd`, `upTo:`, `next:`, `skip:` (forward), `peekFor:`,
  `skipSeparators` and `contents` (= `upToEnd` on a lazy stream) are defined once on `Stream` in
  terms of `next`, `atEnd` and `peek`, building results with `contentsSpecies` (`Array` by
  default, the underlying sequence's species on `PositionableStream`, the source's on
  `SelectStream`); `PositionableStream` keeps positioning (`position:`, `reset`, `setToEnd`,
  two-way `skip:`, the non-moving `contents`, `isEmpty`), and `ReadStream` keeps its copy-based
  `upToEnd`, `upTo:` and `next:`.

## Amendment (ADR-018 F.1, 2026-10-18)

The parallel protocols of M4 — `parallelCollect:`, `parallelDo:`, `parallelCollectTransfer:`,
`parallelFold:initial:`, `parallelReduceFixed:initial:`, `parallelReduce:initial:` and their
`under:` forms — are defined on `Collection` and on `ValueSequence` (so `(1 to: n)
parallelCollect:` works), not on `Iterable`: a stream has no positions to snapshot at admission
(ADR-018 F.1, F.2). Slice M4.0 added them as extensions in `Kernel-Structured` whose primitives
fail into their bodies until WS-F3. (`parallelFold:initial:` was withdrawn on 2026-10-19,
ADR-018 "Amendment: no parallel sequential fold".)

## Note (ADR-023, Proposed, 2026-10-29): the weak tier

ADR-023 (weak references in M8, by the administrator's decision D44) proposes, with its slice
WS-W1.1, a row for Decision 2's table: a weak collection — `WeakArray`, `WeakIdentitySet`,
`WeakIdentityKeyDictionary` — whose `do:` is an immutable read of the receiver in this record's
sense (it reads the receiver without changing it; in §30.1's categories a managed read of owned
storage), repeatable for the entries something else holds, while an entry nothing else holds may
be gone at the next enumeration. Its `size` and `isEmpty` count the live entries when they are
asked, and its derived collections (`collect:`, `select:`, `keys`, `asArray`) are strong snapshots
of the species (ADR-023 A.4, A.5).

## Amendment (ADR-023 A.5, slice WS-W1.1, 2026-10-30): the weak tier built

Slice WS-W1.1 added the note's row to Decision 2's table: the weak collections — `WeakArray`,
`WeakIdentitySet`, `WeakIdentityKeyDictionary`, in `Kernel-Collections` — are collections
(`isCollection` true) whose `do:` reads the receiver without changing it, as an owned collection's
does, but whose enumeration is repeatable only for the entries something else holds: an entry
nothing else holds may vanish at any collection, so it may be gone at the next enumeration
(ADR-023 A.4 item 2; in 0.2's first step every entry is still held strongly, the collector's weak
policy following with slice WS-W2.1). `size` and `isEmpty` count the live entries when they are
asked, by a pass over the slots, and the derived collections are strong snapshots of the species —
`Array`, `IdentitySet`, `IdentityDictionary` —, `asArray` gathered in one enumeration so that an
entry vanishing between a count and a copy leaves no hole. `IterableContractTest` runs against
them as three fixtures of the second tier (`fixtureKind` `#collection`): `WeakArrayIterableTest`,
`WeakIdentitySetIterableTest` and `WeakIdentityKeyDictionaryIterableTest`, whose elements — the
dictionary's keys — are identity objects the fixture holds (`WeakElementFixture`, made in
`setUp`), since a weak position refuses values (the administrator's decision D47), so that the
contract holds whatever a collection would clear. `Ephemeron`, a pair rather than a collection, is
no `Iterable`.

## Amendment (ADR-023 B.2, slice WS-W2.1, 2026-10-30): the weak tier clears

Since slice WS-W2.1 the collector's weak policy clears a `WeakArray`'s slot, and with it an element
of the `WeakIdentitySet` over it, when nothing else reaches the referent and the array lives in a
private region outside every lend and transaction (ADR-023 B.2): the tier's "repeatable for the
entries something else holds" now meets entries that do vanish between two enumerations, which the
row already allowed — `do:`, `size` and the snapshots answer the entries live at the moment they
run, never a cleared one, and an entry something else holds is never lost. `IterableContractTest`'s
three weak fixtures hold their elements, so they pass unchanged; the weak suites' clearing legs
(`WeakArrayTest`, `WeakIdentitySetTest`) exercise the enumerations after real clears.
`WeakIdentityKeyDictionary` keeps every entry strongly until slice WS-W2.2 gives the heap
ephemerons.
