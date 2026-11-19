# ADR-004: Syntax policy, Tonel sources, declarative forms and literals

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended")
Date: 2026-10-17
Spec: §1.7.1 (value declarations), §1.8 (exceptional domains), §6.8.3–6.8.6 (capture manifests
and plans), §6.8.4 (enforced immutable-binding form), §6.9 (safe callables), §19.11.1 (escape
schemas), §33.1 (required distinctions), §20.13.2 (counterexample using literal arrays)

## Context

The specification requires forms that no existing Smalltalk provides: an enforced
immutable-binding form, explicit capture plans, declarative value classes and declarative
exception escape schemas. Decision D6 says: express each within standard Smalltalk-80/ANSI syntax
first; any extension is only a shortcut that desugars to the standard form. Sources must be
git-friendly text (decision D2).

## Decision

### Syntax: standard Smalltalk-80/ANSI, unextended

- **Immutable bindings (§6.8.4).** Method and block arguments are already enforced immutable
  bindings: the compiler rejects stores into arguments and the runtime rejects reflective stores
  into argument slots (`thisContext tempAt:put:` on an argument index fails). An immutable local
  is introduced with a *binding block*:

  ```smalltalk
  [:input |
      future := [ Compute evaluate: input ] future.
      ... ] value: self computeInputValue
  ```

  The compiler inlines a literal block receiver sent a `value:`-family message of matching arity,
  exactly as it inlines `ifTrue:`: no closure is allocated, non-local returns and temporaries
  behave as in the enclosing method, and the capture manifest classifies `input` as an immutable
  binding importable by copy, so no capture plan is needed. A non-literal receiver or an arity
  mismatch is an ordinary send. Ordinary `| x |` temporaries remain mutable cells.
- **Capture plans (§6.8.6)** are ordinary keyword messages (`futureSnapshotting: #(input)`,
  `parallelCollect:snapshotting:borrowing:allocating:`). The compiler attaches a protected capture
  manifest (immutable bindings, mutable cells, `self`, non-authorizing home descriptor,
  dependencies of nested blocks) to every `CompiledBlock`. A literal symbol-array plan is resolved
  against the manifest at compile time; unknown or ambiguous names are compile errors. A
  non-literal plan is resolved at boundary setup.
- **Safe callables (§6.9)**: `asSafeCallableSnapshotting:` is an ordinary message whose
  primitive validates the block's manifest; a lexical non-local return anywhere in the block
  body is a construction failure.

### Sources: Tonel-compatible packages

One class per file, one package per directory, a `package.st` manifest. ManyTalk declarations are
*data in the class header*, loaded through privileged primitives — never ordinary sends:

```
corpus/Kernel-Values/package.st
    Package { #name : #'Kernel-Values', #requires : [ #'Kernel-Objects' ] }

corpus/Kernel-Values/Point.class.st
    Class {
        #name : #Point, #superclass : #ValueObject, #kind : #value,
        #fields : [ #x, #y ], #equalityKey : [ #x, #y ],
        #constraints : { #x : #number, #y : #number } }
    Point >> + aPoint [ ^ Point x: x + aPoint x y: y + aPoint y ]
```

Exception classes add `#escapeSchema : { #tag : #ValidationFailure, #delivery : #typed,
#fields : { #code : #completedValue, #fieldName : #immutableText }, #omitting : { #workingObject
: nil }, #causalLimit : 16 }` (§19.11.1). `ValueClass named:fields:equalityKey:` exists only as a
workspace façade over the same privileged primitive. Extension methods live in
`*.extension.st`. Parcels (later) are packages plus precompiled bytecode plus sources.

### Literals (§33.1 required distinctions)

- `'text'`, `#symbol` and `#[1 2 3]` literals are **values** (`String`, `Symbol`, `ByteArray`
  have immutable representation and protected value equality; mutable text uses `StringBuilder`
  and `ByteBuffer`, which are identity objects).
- `#(1 2 3)` literal arrays are **read-only identity `Array`s** (immutable-content identity
  objects, §19.11.4). Reason: §1.1 makes `=` false across branches, and the specification's own
  normative assertion `answers = #(#denied #updated)` (§20.13.2) compares a `parallelCollect:`
  result — allocated in the invoking execution's allocation domain, hence an identity collection
  (§11.4) — with a literal; the literal must therefore be an identity object. Read-only
  identity arrays are boundary-shareable under the immutable-content protocol.

## Consequences

- No parser extension is needed for stage 1; the parser's acceptance test is a syntax-only parse
  of the local Pharo 12 `.sources` file with zero false rejections.
- The compiler must implement binding-block inlining, argument-store rejection and manifest
  construction before any concurrency facility exists (M1b).
- Development tools must classify a header edit that changes `#fields`, `#equalityKey`,
  `#kind` or `#escapeSchema` as descriptor-changing evolution (§28.6.1).
- The `mt-syntax` parser (M0) accepts the Smalltalk-80 grammar plus the Pharo-era conventions
  found in the acceptance corpus — brace arrays, `#[ ]` byte arrays, scaled decimals, radix floats,
  `||` temporaries after block parameters, punctuation symbols inside `#( )`, repeated periods,
  statements after `^`, `^` inside a brace array, `true`/`false`/`nil` as unary selectors, `##foo`,
  the Unicode operators `· × ÷ ±`. Acceptance by the parser is not acceptance by ManyTalk: the
  compiler applies the ManyTalk policy on top — statements after `^` are errors, `^` is not a
  brace-array element, `true`/`false`/`nil` are never selectors, and brace arrays compile to
  `Array with:…` sends (D6: sugar for a standard form). The permissive parser stays so that Pharo
  sources remain usable as a syntax oracle.

## Corpus vocabulary (M1d, 2026-10-17)

The stage-1 kernel (after M1d increment 2: 19 packages including the web and conformance
packages, 144 classes, 1 387 methods, 119 primitives documented in `corpus/PRIMITIVES.md`, which is
the interpreter's contract) fixed these corpus choices:

- Header keys beyond standard Tonel: `#kind` (`#value` | `#abstract`), `#fields`, `#equalityKey`,
  `#constraints` with the vocabulary `#number #integer #text #value #identity`, `#domain :
  #numeric | #text | #symbol | #bytes | #character` for classes of a privileged domain (§1.8;
  their descriptor comes from the runtime and `#fields` names only compiler-visible slots),
  `#type : #variable | #variableByte` for indexed layouts, `#escapeSchema`. `package.st` takes a
  package comment, `#requires` (load order) and `#globals : { #Processor : #ProcessorScheduler }`
  (the image builder binds the global to a fresh instance).
- `nil`, `true` and `false` are zero-field values. `Symbol` is a `String` subclass with its own
  `#symbol` domain, so `#abc ~= 'abc'` (§1.7.2: subclassing confers no domain membership). Two
  collection roots: `Collection` (identity, owned mutable) and `ValueSequence` (value root of
  `String`, `Symbol`, `ByteArray`, `Interval`). One `LargeInteger` class.
- Numeric domain contract: exact cross-representation equality (`1 = 1.0`, `(1/2) = 0.5`,
  `(1/3) ~= (1/3) asFloat`), `0.0 = -0.0`, every NaN equal to every NaN so `=` stays reflexive
  (§1.5), the IEEE relation through `ieeeEquals:`.
- Value construction: `basicNew` answers construction storage, the class's own methods store the
  fields, the `complete` primitive produces the completed value; reflective writes to construction
  storage are rejected (§1.10).
- Exceptions: six control primitives plus two always-failing marker primitives (`handlerMarker`,
  `unwindMarker`); every built-in exception carries a typed `#escapeSchema`.
- Primitive dispatch by selector and arity (`integerArithmetic`, `floatCompare`, `blockValue`, …)
  keeps the table at 119 entries (123 since the browser's reflection primitives `behaviorPackage`,
  `methodCategory`, `methodSource` and `methodPrimitiveName` of the same day, ADR-005 bytecode
  version 2).

## Reader and compiler notes (M1b, 2026-10-17)

- **Inlining exclusions** (refinement of the binding-block rule): a `to:do:` whose loop variable
  is captured by a real closure, and a binding block inside a loop whose parameter is captured by
  a closure, compile as ordinary sends, because re-executing the inlined form would rebind a
  captured immutable binding (§6.8.4). Every other literal-block control message and binding
  block inlines as described above; inlined `to:do:` answers its receiver, the while-forms answer
  `nil`, inlined-block temporaries are reset to `nil` on every entry.
- **Policy rules enforced by the compiler**: statement after `^`, `^` inside a brace array,
  reserved word as selector, store into an argument, store into a reserved word, numbered
  primitive (only symbolic names), `super` as a value (`t := super`, accepted by Pharo, rejected
  here).
- **Tonel shapes**: the corpus writes `#type : #variableByte` and `#variableWord`; Pharo's
  `#bytes` and `#words` are accepted as synonyms. `#domain` and the dictionary form of
  `#globals` are first-class reader output (`ClassDef::domain`, `GlobalDecl::class_name`);
  unknown header keys are kept as data in `extra`.
- Binding blocks are used in the kernel (`Object >> printString`, `HashedCollection >> growTo:`,
  `TestCase class >> run`), and a `Conformance-Execution` test asserts that a store into a binding
  parameter is a compile error.

## Options considered and deferred

- `let x := expr.` statement — pure sugar for the binding block; contextual keyword at
  statement start; defer until after M1 and decide by owner (decision queue item 1).
- `x ::= expr` single-assignment operator — same semantics, non-standard token; deferred.
- Method pragma `<immutable: #(x y)>` marking temporaries assign-once — standard syntax,
  method-level only; deferred.

## Amendment (ADR-012, 2026-10-17)

ADR-012 closes decision queue item 1 by inverting the default: a plain `| x |` temporary is an
assign-once immutable binding (exactly one assignment, at the declaring level, before any use or
capture), `| x := expr |` is the initialised binding, and `| var y |` declares the mutable
lexical cell that `| y |` used to be. All three desugar to the binding block above. The deferred
options (`let`, `::=`, `<immutable:>`) are not adopted. Classic code loads under the package
policy `#temporaries : #classic` or is converted by `manytalk convert`. The sentence "Ordinary
`| x |` temporaries remain mutable cells" above is superseded.

## Amendment (ADR-013, 2026-10-17)

Capture plans stay ordinary messages, but each operation takes its plan through one keyword,
`under:`, whose argument is a `CapturePlan` value (or an element answering one: a `BorrowRequest`,
an `AllocationRequest`, or an Array of Symbols as the snapshot shorthand). The keyword-per-facet
selectors above (`futureSnapshotting:`, `parallelCollectTransfer:snapshotting:borrowing:allocating:`)
are replaced; a literal Symbol array passed to `under:` keeps the compile-time resolution
described here.

## Open questions

Both closed at the acceptance review (2026-10-18):

- ~~Whether nested literal arrays inside `#(...)` are also read-only identity arrays (default
  yes).~~ *Closed:* yes, as built: a store into `#(#(1 2)) first` raises `ImmutableError`.
- ~~Selector flavour where the specification leaves a corpus choice (decision queue item 9).~~
  *Closed:* the specification's illustrative selectors, VisualWorks flavour for packaging and
  parcels; compatibility aliases belong to the compatibility parcel (decision D9,
  `docs/compatibility-plan.md`).

## Amendment (ADR-016, 2026-10-18)

Two more class-header declarations, data like `#escapeSchema` and established through the same
privileged path: `#exportProjection : { #fields : { … }, #limits : { … } }` (a declarative
description of instances for failure export) and `#exportDescriber : #selector` (an optional,
off-by-default describer method, ADR-016 §4). Escape schemas gain the field kinds `#projection`
and `#described`. Neither declaration adds syntax.

*Implemented 2026-10-18 (WS-V; ADR-016 implementation notes):* the Tonel reader keeps
`#exportProjection` as `ClassDef::export_projection` (`ExportProjectionDecl`: `#fields` → kind
Symbols, `#limits` → integers, other keys kept for the validator), and the boot plan validates it
completely (`BootErrorKind::Projection`: unknown keys, fields that are not instance variables or
are named twice, unsupported kinds, unknown, repeated or out-of-range limits, a declaration on a
kernel class). The plan now also rejects an escape-schema field kind outside the vocabulary
(`#scalar #immutableText #immutableBytes #completedValue #survivingReference #optional
#boundedSequence #projection #described`, §19.11.4). The run-time form is the façade
`ValueClass named:fields:equalityKey:constraints:exportProjection:` with `{ #fields -> { … }.
#limits -> { … } }`, through the same validator. `#exportDescriber` is not read (ADR-016 §4 is
not built); a header that declares it keeps the key as unknown data.

## Amendment (ADR-021: the class-side forms as markers, the in-image header reader, the two roots, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: the class-side forms `local`, `dynamic` and `once` of §4.9.1
are **markers inside declaration strings** beside ADR-012's `var` — `'local Cache := [ Dictionary
new ]'`, `'dynamic Current := nil'`, `'once Default := [ self new ]'` in `#classVars` and
`#classInstVars` alike, and in the classic definition string (`tonel::parse_variable_names`'s
contract) — with an optional `:= rule` as a block or a literal (ADR-021 F.1; the administrator's
decision D37, question 4), the standard form stated first (D6): a constant binding holding a
`ProcessLocal`, a `DynamicBinding` or a `WriteOnce` initialised in the class-side `initialize`, read
`value` and stored `value:`, the marker a shortcut the compiler desugars to it (WS-B7.1; mirrored by
`Kernel-Compiler`, WS-B6.3). `ClassDefinitionReader` (`Kernel-Compiler`, WS-B6.1) is the in-image
reader of the Tonel class header as a `ClassDefinition` value, headers only, the unknown keys kept
as data; `#exportDescriber` is read and kept as data. The boot planner refuses a third direct
subclass of `Object` (F.7, `BootErrorKind::Branch`; WS-B7.1 after WS-C8.0 re-parents the 42
classes of Appendix A), the reader's default kind `Identity` for a missing `#kind` unchanged.

*Declared in slice M7.0 (2026-10-23):* nothing of the syntax changes yet — the forms are WS-B7.1's
—; the metaclass's declarations record already holds `{ name. form }` pairs (ADR-005, runtime
layout version 8), every one `{ name. #var }`, so a form has its place in the image.

*Built in slice WS-B7.1 (2026-10-24; ADR-021 "Implementation notes of slice B7.1"):* the Tonel
reader's grammar for a class-side declaration is `[ form ] name [ ':=' rule ]`, `form` one of
`var`, `local`, `dynamic`, `once`, `rule` a block, a literal or a parenthesised expression
(`mt_syntax::tonel`'s module documentation; `ClassSideForm`, `DeclaredRule`,
`parse_variable_names` for the classic definition string). The standard form, stated first: a
constant binding holding the facility — `Cache := ProcessLocal fresh: [ Dictionary new ]
asSafeCallable`, `Current := DynamicBinding default: nil`, `Default := WriteOnce rule: [ self new
] asSafeCallable` in the generated class-side `initializeDeclaredBindings` — read `Cache value`
and stored `Cache value: x`; the marker is the shortcut the compiler desugars to it (`mt-compiler`;
the golden cases `ADR-021 F.1 …` and `tests/forms.rs`). Refused conservatively: a rule without a
form, a rule on `var`, a block rule on `dynamic`, a `once` without a block rule, a bare variable
as the rule (ambiguous in the classic string: `local Cache := Transcript foo`), a form or a rule
on an instance variable. The boot planner refuses a third direct subclass of `Object`
(`BootErrorKind::Branch`); the reader's default kind stays `Identity`. `#exportDescriber` is a
known header key kept as data (`ClassDef::export_describer`), as ADR-016's amendment intended.
