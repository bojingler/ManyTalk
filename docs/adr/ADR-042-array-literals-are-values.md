# ADR-042: Array literals are values — the class `LiteralArray`, its domain, and what a program writes instead

Status: **Accepted** (2026-12-24)
Date: 2026-12-24
Spec: §1.1, §1.2, §1.3, §1.11 (the literal-array domain), §6 (literals as captures), §7.5, §11.4,
§19.3, §19.11.4, §28.2, §28.7; required tests F-34.3-371 to F-34.3-374 (and the neighbouring rows of
§1.11, F-34.3-375 to F-34.3-377). Amends ADR-004 ("Literals"), ADR-005 (runtime layout 14, image
format 3), ADR-013 (a plan's facets) and ADR-018 F.7 (`asReadOnlyCopy`).

## Context

**The rule until 0.9.2** (ADR-004): `#(1 2 3)` is a read-only identity `Array` — H1 tag 1, BRANCH
identity —, because the specification compared the result of a `parallelCollect:` with a literal
(§20.13.2) and §1.1 makes `=` false across the branches.

**The rule since the revised Foundation** (§1.11): an array literal is a **value** of a domain of its
own. Its class is not the class of a mutable array and shares none with it below `Object`. Two
literals are `==` when their elements are, `=` when their elements are, and a literal never equals a
mutable collection. A brace expression is no literal: each evaluation allocates a mutable array.

| Expression | Until 0.9.2 | From 0.10.0 |
|---|---|---|
| `#(1 2) == #(1 2)` | false (two objects) | true |
| `#(1 2) = {1. 2}`, `{1. 2} = #(1 2)` | true | **false** |
| `#(1 2) class == Array`, `#(1 2) isKindOf: Array` | true | **false** |
| `#(1) = #(1.0)`, `#(1) == #(1.0)` | true, false | true, false |
| `#(1 2) at: 1 put: 9` | `ImmutableError` | `ImmutableError` |
| `Set withAll: { #(1 2). {1. 2} }` holds | one member | two members |

**What it touches**, counted by `tools/literal_arrays.py` over f456be8e: 1 154 assertions in 128
files of the corpus have a literal as a whole operand, 44 more places compare one with `=` or `==`, 71
hold one inside a brace expression that is compared, `{ name. #(1 2) } equals: answer`, 50 use one as a
key or an element looked up, and 79 ask for the class `Array`. The kernel's own code
outside the tests has none of the first four kinds; what it asks is the class.

## Decision

### A. The class

**`LiteralArray`**, a concrete value class below `ValueSequence`, in Kernel-Collections:

```smalltalk
Class {
	#name : #LiteralArray,
	#superclass : #ValueSequence,
	#kind : #value,
	#type : #variable,
	#domain : #literalArray,
	#category : 'Kernel-Collections'
}
```

The name is the specification's ("the literal-array domain"). `ImmutableArray` and `ReadOnlyArray` would
claim what `Array >> asReadOnlyCopy` answers, which is an identity object and stays one (B.5).
`ValueSequence` is the value branch's sequence root (ADR-010) and has the reading protocol already:
`do:`, `collect:`, `inject:into:`, `indexOf:`, `copyFrom:to:`, `sorted`, `readStream` and the rest.

| Message to a literal | Answer | Until 0.9.2 |
|---|---|---|
| `at:`, `size`, `do:` … | as `Array`'s | the same |
| `at:put:`, `basicAt:put:`, `instVarAt:put:` | `ImmutableError`, nothing stored | the same |
| `at:put:` and the other storing messages of `SequenceableCollection` (`swap:with:`, `replaceFrom:…`, `atAllPut:`) | `at:put:` is defined to signal `ImmutableError`; the rest are not understood | `ImmutableError` |
| `copy`, `shallowCopy`, `deepCopy` | the receiver | the receiver |
| `collect:`, `select:`, `reject:`, `copyFrom:to:`, `,`, `copyWith:`, `reversed`, `sorted`, `with:collect:` … | a new mutable `Array` (`species` is `Array`) | the same |
| `asArray` | **a new mutable `Array`** | the literal itself |
| `asOrderedCollection`, `asSet`, `asBag`, `readStream` … | as `Array`'s | the same |
| `isArray` | true | true |
| `isReadOnly`, `isValue`, `isCompleted` | true, **true**, true | true, false, false |
| `class`, `isKindOf: Array` | **`LiteralArray`, false** | `Array`, true |
| `=`, `==`, `hash`, `identityHash` | protected, by elements (C) | `=` by elements within the class, `==` by allocation |
| `printString` | `#(1 2 #a 'b')`, as `Array`'s | the same |
| `asReadOnlyCopy` | the receiver | a fresh read-only `Array` |
| `asLiteralArray` | the receiver | not understood |

- **Derived sequences are mutable `Array`s.** §1.11 lets the corpus choose. A program that writes
  `#(1 2) , more` or `#() copyWith: x` today gets a writable `Array` whose elements may be anything, and
  keeps it. Were the result a literal, its class would depend on whether the elements happen to be
  core values.
- **`isArray`** asks for the protocol, "an array, literal or mutable": what the encoders, the inspector
  and the tools want to know. `isKindOf: Array` and `class == Array` ask for the mutable class.
- **`LiteralArray class >> withAll: aCollection`** and **`Collection >> asLiteralArray`** (repeated in
  `ValueSequence`) are the conversion §1.11 allows: they answer the value that is `==` to a literal with
  the same elements. Every element must be a value of §1.11 — a number, a character, a Symbol, a
  String, a ByteArray, `nil`, `true`, `false` or a `LiteralArray` —, else `ValueConstructionError` before
  anything is answered. The conversion is **shallow**: an `Array` inside is refused, never converted.
- **No subclass**: a class below a class of a privileged domain is refused already (§1.7.2).

### B. The representation

1. **The object**: `Format::Pointers`, one slot for each element in order, BRANCH value, COMPLETED, tag
   `VALUE`, the semantic hash in `IDENT_HASH`. No header bit and no format kind is new. Every member is
   reference-free (ADR-016 §2, FORMAT bit 14), because its elements are: boundary validation decides it
   by one bit, and an identity reference can never hide in it.
2. **The domain**: the sixth privileged equality domain, `#literalArray`, id 6
   (`mt_values::PrivilegedDomain::LiteralArray`), claimed by the known class alone.
3. **The known class**: `KnownClasses::literal_array`, and a position of its own among the well-known
   classes (`well_known_classes::LITERAL_ARRAY`), because the primitives that read an Array argument ask
   for it (D). This is a change of the runtime layout: **layout 14** (13 is another branch's). The number
   of the position is written in `mt_core::layout` alone: another branch uses the same one in its layout
   13, and whichever branch is merged second moves its positions.
4. **Image format 3.** The loader compares the format alone. An image of format 2 has `Array`s in its
   literal frames and no `LiteralArray`; loaded by this runtime its literals would keep the old meaning
   in silence. With format 3 it is refused with the remedy, and rebuilt from its sources (D201). The
   file's structure is unchanged. **The bytecode stays at version 2**: no instruction, no operand and no
   kind of literal is new; `Literal::Array` of `mt-bytecode` only becomes another object.
5. **What stays an identity `Array`**: brace arrays; `asReadOnlyCopy`'s answers and the runtime's
   read-only records (tag 1, BRANCH identity), whose elements may be references; the runtime's own
   tables; the outer Array of a pragma's arguments; the Arrays of a class header's schema. An array
   literal *among* a pragma's arguments is a `LiteralArray`.

### C. Equality, hashing, completion (`mt-values`)

- `Relation::look` answers `Parts::fields` for two completed members of equal length, in both relations.
  The walk of `compare.rs` bounds the cost of shared and deeply nested literals (§1.4) without a change.
  Any other pair is `Look::Different`: another domain, or an identity object.
- The hash mixes the domain, the elements' semantic hashes in order and their number. So `#(1)` and
  `#(1.0)` hash alike, as they must.
- Completion checks each element's domain (a protected check of the class, §1.9.2) and refuses
  anything else, an identity reference, a value of an application class or an unfinished value
  included (`CompletionError::NotALiteralElement`).
- `=` of an `Array` with a literal is false because `SequenceableCollection >> =` compares the classes
  first. The rule that no identity class can answer otherwise (§1.7.4) is another slice's.

### D. Where a literal comes from, and who accepts one

- **The builder** (`mt-boot`'s `lower.rs`, for the image and for code compiled at run time) allocates
  the elements first, innermost arrays before outer ones, and completes each array. Equal literals of
  one method share a slot of its frame, as equal literals do today; nothing folds literals across
  methods, and nothing has to: two copies are `==`.
- **The in-image compiler** makes the same value by `asLiteralArray` (`LiteralArrayNode >> literalValue`),
  and the fixpoint compares it with the builder's by structure as before (ADR-021 B).
- **A capture-plan literal** (`under: #(a b)`): `snapshotting` holds the `LiteralArray`, and an empty facet
  the empty one, as in a plan the corpus builds from a literal. So a plan written at the call and the
  same plan built at run time are `=`.
- **Primitives that take an Array of arguments, names, specifications or elements** take both forms
  through one question, `Interpreter::is_array`: an `Array`, or a `LiteralArray`. `perform:withArguments:`,
  `valueWithArguments:`, an actor's `send:withArguments:`, `ValueObject class >> fromFields:`, the plans,
  footprints and schedule scripts, class definitions, `forkAll:`, and the parallel collections and
  reductions as their receivers. The `Array` is asked for first, so that an `Array` costs what it cost.
- **Primitives that write into or grow their argument** keep asking for `Array`.
- **What `asArray` costs now.** Sent to a literal it allocated nothing; now it allocates in the
  selected domain, so it can fail, or place an object where none was placed: under a selected region
  that is sealed or lent, inside an attempt, in a child's lease. The kernel's own methods that only read
  an array of names, footprints or arguments therefore take the literal as it is
  (`CapturePlan class >> namesFrom:`, `requestsFrom:`), and ask `isArray` where they check.
- **An instance of an application's subclass of a core value class** is no member of that class's domain
  (§1.7.2), so no element of a literal: the completion asks for the exact class.
- **No new primitive**: `LiteralArray class >> withAll:` is `ValueObject class >> fromFields:`
  (`valueFromFields`), which takes as many fields as the Array has for a class of this domain.

### E. Processes, transactions, speculation, compiled code

- **Passage.** A completed reference-free value crosses every boundary (`mt_authority::boundary`, rule 2)
  and belongs to no region, so nothing is suspended, lent or transferred with it. It arrives as the same
  object, hence `==`; a trusted copy (failure export out of an aborted attempt) is `==` by content.
- **Allocation.** Evaluating a literal pushes a constant. `asLiteralArray` allocates a value: never in a
  selected region, inside an attempt in the attempt's chunks (ADR-018 C.2, ADR-019 C.6).
- **Reading** a literal is a read of immutable storage: untracked in a transaction and allowed to every
  speculation, as before, since the tag is the same.
- **Compiled code** pushes literals as constants and reaches elements by sends. No template asks for the
  class `Array`. The JIT does not change.
- **The collector** needs nothing: a value of format `Pointers`. The frozen code region takes a completed
  value reached from a literal frame by its general rule (ADR-033 G.1).
- **Instance enumeration** does not exist in ManyTalk; F-34.3-373's last clause holds by its absence.

### F. What a program writes

1. **Where an `Array` is expected, write one**: `{ 1. 2 }`, or `#(1 2) asArray`. Where a literal is
   expected, write the literal.

   ```smalltalk
   self assert: #(2 4) asArray equals: (#(1 2) collect: [ :each | each * 2 ]).
   self assert: #(2 4) equals: (#(1 2) collect: [ :each | each * 2 ]) asLiteralArray.
   ```

   The first form is the one tests use from now on: it still fails when the answer is of another class,
   as the old assertion did, and it accepts elements of every kind. For nested arrays the outer one is a
   brace array: `{ #(1 101) asArray. #(2 102) asArray }`.
2. **`assert:equals:` says what is wrong** where the two sides print alike: `Expected #(2 4)
   (LiteralArray) but was #(2 4) (Array)`; and where the difference is inside, `element 2 is #(4)
   (Array), not #(4) (LiteralArray)`.
3. **A key** of a Dictionary or a member of a Set is found by the form it was stored in. Literals are the
   better keys: their hash is by content and definitive.
4. **A test of the class** becomes `isArray`, or stays when the mutable class is meant.
5. **A method answers one kind.** Where its answer is an `Array`, its empty answer is `Array new: 0`, not
   `#()`; a service that answers another process makes it read-only. The kernel's public methods do:
   `Context >> tempNames`, the lists of `StructuredFailure` and `ProjectedDescription`, the queries of
   `PackageManager` and `SystemChangeNotifier`, the compiler's warnings. A table and a default that only
   their own method reads stay literals.

### G. The conversion of this repository

`tools/literal_arrays.py` has three modes. The list reads the sources alone. `--observe` writes a copy of
the corpus in which each literal of an assertion or a comparison, one inside a brace expression
included, reports, when a test runs it, whether its counterpart was an `Array`, a `LiteralArray` or
neither, level by level. `--convert` rewrites the sources from what the run saw, and lists what no test
reached or what met both. So a converted assertion has been seen to meet an `Array`, and none is
converted by guessing. A literal handed to a helper that compares it is in no list: the converted suite,
run in every mode, fails there and names the classes (F.2). The tool runs again, alone, over the tests
that other branches add. The class tests and the kernel's own tables are read one by one.

## Consequences

- **Gains.** A literal is data: shared, passed and used as a key by its content; two sites with the same
  literal agree; a value that holds one is reference-free, so plans, packages and specifications built
  from literals compare by content.
- **Losses.** Comparisons of a literal with a computed collection are false without an error. The
  CHANGELOG names the search; the failure text of an assertion names the classes.
- Images are rebuilt from their sources (format 3).

## Alternatives

- **A read-only `Array` that compares by content**: violates §1.1 (one branch) and §1.11 (the class).
- **The class found by its domain, without a well-known position**, as `ScaledDecimal` is (D175): no layout
  change, but every primitive that reads an argument Array would search or cache it, and image format 3
  is needed all the same.
- **A new assertion** (`assert:elements:`): would hide the class of the answer, which today's assertions
  check, and add protocol for a transition.
- **A deep `asLiteralArray`**: convenient in tests, but it would turn an `Array` that a program still
  holds and changes into a value without a word.

## Settled with the acceptance

1. The names `LiteralArray` and `asLiteralArray`.
2. Runtime layout 14 with a well-known position, and image format 3 (B.3, B.4).
3. **The printed form** is unchanged: `{1. 2} printString` stays `#(1 2)`, and F.2 makes assertions
   clear. `{1. 2}` would tell the two apart everywhere, and would change every printed Array in the
   tools' output, the documentation and the tests.
4. `asArray` of a literal answers a new mutable `Array`, where it was the literal itself (D, "What
   `asArray` costs now").
5. The tool stays in `tools/`, with tests of its own, for the branches still to come and for users who
   convert their own tests.
