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

## Amendment (slice WS-K90: the `ifNil:` family inlined, 2026-12-15)

The administrator's decision D189 (round GC0's measures): the compiler inlines `ifNil:`,
`ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:` as it inlines `ifTrue:` (the Decision's
binding-block paragraph, and "Reader and compiler notes"). The list of inlined forms is now: the
`ifTrue:` family, `and:`, `or:`, the `while` forms, `repeat`, `to:do:`, the binding blocks of the
`value:` family and `valueWithArguments:` of a literal array, and the `ifNil:` family.

**The forms.** With literal block arguments — a nil arm (`ifNil:`'s) without parameters, a not-nil
arm (`ifNotNil:`'s) without a parameter or with one — and a receiver other than `super`. Everything
else stays a send: a block held in a variable, `perform:`, a nil arm with a parameter, a not-nil
arm with two, `super ifNil: [ … ]` (inlined, `super` would be a value, refused by the policy), and,
by the rules above, a not-nil arm inside a loop whose parameter a closure captures (the
binding-block rule) and an arm re-executed in a loop that declares a binding a closure captures
(ADR-012's amendment). The capture analysis asks the same `inline_form`, so "is this block a
closure?" keeps one answer.

**The standard form** (D6). `x ifNotNil: [:y | body]` is `(x == nil) ifTrue: [nil] ifFalse:
[[:y | body] value: x]` with `x` evaluated once; `x ifNil: [a]` is `(x == nil) ifTrue: [a]
ifFalse: [x]`; the two-armed forms join the two. The not-nil arm's parameter is therefore a
binding block's parameter: a `TempKind::Binding` slot of the enclosing scope bound by
`popBindTemporary`, which a store into is `CannotStoreIntoArgument` with the binding's wording.

**The code**, no new bytecode (ADR-005, the image format, the JIT's templates and Level 0's
candidacy rules unchanged; a method's summary follows its code, so an inlined form's method counts
one send fewer and no block): `<x> dup pushNil sendSpecial == jumpIfFalse|jumpIfTrue L`, the
first arm, `jump E` when there is a second, `L:` the second arm, `E:` — the arms in source order, the jump
`jumpIfFalse` over a first nil arm and `jumpIfTrue` over a first not-nil arm. A nil arm pops the
receiver; a not-nil arm binds it or pops it; a missing arm leaves the receiver as the form's value,
as `Object >> ifNil:` and `UndefinedObject >> ifNotNil:` answer `self`. `Kernel-Compiler`'s
`CodeGenerator` (`nilTest:first:second:at:`) and `PolicyRules` (`areNilTestArms:of:`) mirror it,
and the whole-corpus fixpoint holds (10 097 methods, 10 833 blocks, 0 differences, at the slice's
last commit).

**Why the semantics allow it.**
- *The corpus.* The four selectors are implemented by `Object` (`ifNil:` answers `self`, the
  others `notNilBlock cull: self`) and `UndefinedObject` (`nilBlock value`, `ifNotNil:` answers
  `self`) and by nothing else: no proxy, no `doesNotUnderstand:` forwarder, no root but `Object`.
  The inlined form answers what those methods answer for every receiver whose `==` is
  `Object`'s, `cull:` of a block of no or one parameter included. The test is the `==` special
  selector: its fast path answers equal words (identical) and two immediates (not), and every
  other pair is a send of `==`, in the interpreter and in compiled code alike — for a receiver of
  the corpus `identityEqual` (representation identity, §1.1), which a second completed
  `UndefinedObject` would pass as `UndefinedObject`'s methods would dispatch it, and which resolves
  a deferred reference of Level 0 as the send did.
- *The specification* says nothing of these selectors (no section, no conformance row). §28.3's
  "dispatch assumptions are validated resources" is answered as for `ifTrue:`, `to:do:` and the
  binding blocks: an inlined form is a control structure of the language, not a dispatch, in every
  classic Smalltalk compiler (Pharo, VisualWorks, Squeak inline the same four).
- *What a program sees change:* an override of the four selectors is not reached from a literal
  site, only by a send with a block held in a variable or by `perform:` — the one change, as for
  an override of `ifTrue:` or `to:do:`. The one such override in the corpus is a test fixture's:
  `ToolSessionTest >> reflectiveOverrides`' class-side lies `ifNil: aBlock ^ aBlock value` and
  `ifNotNil: aBlock ^ nil`, which show that no tool follows them. Literal sites no longer reach
  them; the tools' own nil tests of a class stay `== nil` (ADR-035's WS-K44 notes), and the short
  check's new step (`assertTheNilRow:liesOnlyWhenSentTo:`) shows that each lie is in effect for a
  send and that a literal site is not misled. Inside an arm `thisContext` is the enclosing frame,
  and a failure's logical stack has no `Object >> ifNotNil:` and no block activation for the arm.
  An override of `==` or `~~` (no corpus class has one; the review's probe made one, now
  `IdentityOverrideFixture`) is reached by the inlined test as by any `== nil`: such an object that
  answers `== nil` true is taken for nil, under both executors alike
  (`ObjectProtocolTest >> testAnOverrideOfIdentityIsWhatBothExecutorsSend`). Whether defining `==`
  or `~~` becomes a policy error is the administrator's open item (main, 2026-12-15).
- *Two side effects that help:* ADR-017's WS-MV6 note — an argument of a program's own class whose
  `ifNotNil:` runs code in a service's turn — no longer applies at literal sites; and ADR-022's
  drop of attempts at `ifNil:ifNotNil:` → `cull:` → `blockNumArgs` no longer happens there.

**The cost and the gain.** A non-nil receiver's test is a send of `==` answered by the
`identityEqual` primitive, about 35 ns on the release machine (untimed), since nil is a heap
object and the fast path answers equal words and two immediates only; nil's own test is the fast
path. Before, every such site made a closure, materialised its frame's context and sent
`ifNotNil:` and `cull:`. Untimed, words carved and collections on the release machine (gc-log
builds of main d69daec8 and of the slice):

| Workload | Words before | Words after | Change | Threshold collections | All collections |
|---|---|---|---|---|---|
| the image suite, reference executor (2 298 passed either way) | 297.3 M | 201.5 M | −32.2 % | 109 → 72 | 264 → 227 |
| the suite, `--parallel --jit off` (15 workers) | 257.5 M | 186.4 M | −27.6 % | 94 → 66 | 246 → 217 |
| the suite, `--parallel --jit on` | 258.5 M | 186.8 M | −27.7 % | 93 → 65 | 245 → 216 |
| an MCP edit session (WS-GC1's driver: 100 requests, 0.5 s gaps, `--workers 4 --jit on`, a final collection) | 15.4 M | 9.3 M | −39.5 % | 8 → 5 | 11 → 8 |
| an idle MCP endpoint's polling (600 s quiet, the same options) | 84–88 K words/s | 28–32 K words/s | about −64 % | 21 → 7 in the 600 s (126 → 42 an hour) | — |

(Words carved between collections, from the collections' records; the polling's rate is bounded
by its last collection's tail.) No request of the MCP sessions failed. Timed, in a hold under the
measuring rules on 2026-12-15 (MEASURING 04:56:28–05:52:09, D55's floor, five rounds; main
d69daec8 against the slice's b4fd9b30 at L0 and L1; `crates/mt-conformance/benches/RESULTS.md`,
"WS-K90"): `platform_costs`' new `interp` row `ifNotNil` takes 0.60 of main's time at both layouts
(480 ns an iteration against 289 ns), the eight other rows 0.984 to 1.015, none flagged, and the
image suite's wall 0.984 and 0.988 of main's under the reference executor and 0.984 and 0.983
under `--parallel --jit on`, ranges apart, with the slice running four tests more.

**`True basicNew` and `UndefinedObject basicNew`.** Construction storage of `UndefinedObject`
(`UndefinedObject basicNew`) prints as nil and answers `isNil` true, but is neither `==` nor `=`
to nil: it is not nil's representation (§1.1). Sent, `ifNil:` dispatched it to `UndefinedObject`'s
methods; inlined, the form takes it for a non-nil receiver — as an inlined `ifTrue:` takes `True
basicNew` for a non-Boolean (`mustBeBoolean`). Nothing in the corpus makes one;
`ObjectProtocolTest >> testTheNilIdentityTestOfEveryKindOfOperand` pins the behaviour. Whether
`basicNew` should refuse on `UndefinedObject`, `True` and `False` is the administrator's separate
item (main, 2026-12-15).

**A nil fast path of `==`, the follow-up.** The slice built one in the interpreter (nil's word
against an immediate or a reference of another class than `UndefinedObject` answered without the
send; the administrator's word, main, 2026-12-15) and took it out after its review: against an
object whose class overrides `==` the interpreter then answered differently from the JIT's
compiled `==`, which sends. Once the administrator has decided whether defining `==` or `~~` is a
policy error, such a fast path can go into both executors — the interpreter's `special_fast_path`
and the JIT's `sendSpecial ==` templates with their golden listings (ADR-036's notes of the
slice) —, saving most of the 35 ns a test.
