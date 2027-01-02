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
: nil }, #causalLimit : 16 }` (§19.11.1); for restart offers also `#resumption : #scalar` and
`#summary : { #ledger : #absent }` (§19.11.2, §19.12.3; ADR-041 H.2). `ValueClass named:fields:equalityKey:` exists only as a
workspace façade over the same privileged primitive. Extension methods live in
`*.extension.st`. Parcels (later) are packages plus precompiled bytecode plus sources.

### Literals (§33.1 required distinctions)

- `'text'`, `#symbol` and `#[1 2 3]` literals are **values** (`String`, `Symbol`, `ByteArray`
  have immutable representation and protected value equality; mutable text uses `StringBuilder`
  and `ByteBuffer`, which are identity objects).
- `#(1 2 3)` array literals are **values of the class `LiteralArray`** since 0.10.0 (§1.11;
  ADR-042, which replaces the rest of this item). *Until 0.9.2:* read-only identity `Array`s
  (immutable-content identity objects, §19.11.4). Reason then: §1.1 makes `=` false across branches, and the specification's own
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
  *Since ADR-042* a nested literal is a `LiteralArray` as the outer one is; the store is rejected
  as before.
- ~~Selector flavour where the specification leaves a corpus choice (decision queue item 9).~~
  *Closed:* the specification's illustrative selectors, VisualWorks flavour for packaging and
  parcels; compatibility aliases belong to the compatibility parcel (decision D9,
  `docs/use/compatibility-plan.md`).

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
  or `~~` becomes a policy error is the administrator's open item (main, 2026-12-15). Decided:
  D190 refuses such a definition, and the fixture and its test are gone (the amendment of slice
  WS-K93).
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
item (main, 2026-12-15). Decided: D190 (2) refuses it, and the test's last part is gone (the
amendment of slice WS-K93).

**A nil fast path of `==`, the follow-up.** The slice built one in the interpreter (nil's word
against an immediate or a reference of another class than `UndefinedObject` answered without the
send; the administrator's word, main, 2026-12-15) and took it out after its review: against an
object whose class overrides `==` the interpreter then answered differently from the JIT's
compiled `==`, which sends. Once the administrator has decided whether defining `==` or `~~` is a
policy error, such a fast path can go into both executors — the interpreter's `special_fast_path`
and the JIT's `sendSpecial ==` templates with their golden listings (ADR-036's notes of the
slice) —, saving most of the 35 ns a test. Built by slice WS-K93 after D190 (its amendment below).

## Amendment (slice WS-K93: identity is the VM's, 2026-12-15)

The administrator's decision D190, about 09:39, after WS-K90's review found that the interpreter's
`== nil` fast path skipped an override of `==` that the JIT sent: "We may do that. But please ask
TESSERA. I am also afraid of other implementations of RemoteObject that may need to override it.
But we can always state that such override has to happen in the VM." TESSERA answered that its
stand-ins define `==` and `~~` only as the primitive `identityEqual` and its negation. About 09:41,
to the three points: "Yes, fine with me." About 09:42, to the second: "Yes this would even be
mandatory as there are only one instance of each class by definition." About 09:59, the fourth:
"Yes, we should not allow subclasses of UndefinedObject, True and False and we should state why.
One can still clone that to another tree."

**(1) The runtime answers `==` and `~~`, before any lookup, for every receiver.** One computation,
`Interpreter::identical`: the same word, or `mt_values::representation_identical` (completed
values, §1.1–1.2). The `identityEqual` primitive computes the same thing. The answer comes before
the send prelude and the lookup, after an attempt's code-epoch test (ADR-019 B.10):

- in `send_at`, so for a `send` or `superSend` of either selector, every `perform:` form (one
  primitive, `performWithArguments`), a native frame's send and a re-issued one;
- in `send_for_jit`, the JIT's send helper, with no inline cache filled;
- in `sendSpecial`'s slow path, without loading the selector, after the same epoch test (a change
  takes the send, which retries or drops the attempt) and on the operands as Level 0's resolution
  left them (the review's finding 3).

So a class that understands neither selector answers identity. So does a class whose lookup is its
own: the mini image's `Confined` root, with a hand-installed `==` and a forwarding
`doesNotUnderstand:` (`tests/interp.rs`), the analogue of a remote stand-in. On main the send
prelude acts on no header bit (`Header0::SEND_PRELUDE_MASK` is 0). On a branch where it does, the
identity answer still comes first, so a stand-in's `==` is never forwarded.

For every other receiver this is the method the lookup found before: `Object >> ==` and its
primitive, `Object >> ~~` and its negation. Both are pure, admitted in a speculative attempt and
no barrier of Level 0 in either form, so Level 0 is as sound as before. A pair with a deferred
reference and two different words takes the old path (`Interpreter::identity_answer` answers
`None`). D.3 resolves every operand of a send first, so none reaches it from a send.

**`Object`'s two methods stay as they are** (until the Foundation 0.10.0: the amendment at the end
of this ADR). `==` keeps `<primitive: #identityEqual>` with
`primitiveFailed`, and `~~` stays `(self == anObject) not`. No send reaches them now. They remain
what the browsers, `respondsTo:` and Implementors show. The primitive `identityEqual` itself still
runs for a method of another selector that names it.

**The policy.** A method `==` or `~~` in any class but `Object` is refused, `Object class` and every
other metaclass included:

- `mt-compiler` refuses it as `PolicyRule::IdentityDefinition`, before anything else of the
  method, at the pattern (`== anObject`).
- `Kernel-Compiler`'s `CodeGenerator >> checkIdentityDefinition:` refuses it as the
  `PolicyError` `#identityDefinition` (`PolicyError class >> definitionRules`), with the same text:
  "== cannot be defined in Foo: == and ~~ are the runtime's identity, answered before any lookup,
  and only Object defines them (D190)". `PolicyRules`, which has no class, leaves it to the
  generator, as it leaves `#storeIntoDynamicBinding`.

Every path that compiles a method meets one of the two compilers: the build and the boot, the
live compiler (`Compiler primCompile:in:classified:`), the browser's save and `PackageManager`
(`Compiler compile:in:classified:`), MCP's `save_method` and a load from disk. Since main's word
(2026-12-15) the install primitive `behaviorInstallMethod` also refuses `==` and `~~` on every
class but `Object`, metaclasses included. It signals `ProtectedSemanticsError` before any effect,
as it does for a value class's protected selectors. That covers a method compiled under another
selector and installed with `addSelector:withMethod:`.

The tests:

- `MethodCompilerTest >> testNoClassButObjectDefinesIdentity`: both compilers, one text;
- `PackageManagerTest >> testIdentityIsNeitherDefinedNorSubclassed`: the manager;
- `McpEndpointTest >> testIdentityIsNeitherDefinedNorSubclassedOverMcp`: MCP;
- `IdentityTest >> testOnlyObjectInstallsIdentity`: the install primitive;
- `tests/policy.rs`: the Rust rule.

**The edge cases of WS-K90 are gone.** No class can now answer `== nil` true for an object that is
not nil. `IdentityOverrideFixture` and its test are removed. `IdentityTest`'s
`testEveryPerformFormAndSuperAnswerIdentity` and `testTheNilTestOfEveryKindOfOperand` hold both
executors to identity instead. Construction storage of `UndefinedObject` (point 2) cannot be made.

**The `== nil` fast path returns in both executors**: the interpreter's `special_fast_path` and the
JIT's `sendSpecial ==` and `~~` templates (ADR-036's notes of the slice). Equal words answer
identical. Two different immediates, or nil against any other immediate or reference, answer
not identical. The claim rests on two facts. No class answers `==` itself (above). No second
`UndefinedObject` exists (point 2), so `identityEqual` answers false for every such pair: a
reference is never nil. A deferred word or the null word takes the slow path. Tests: `exec.rs`'
unit test of `identity_fast` covers every kind of operand, deferred and null words included, in
both orders; the template tests (ADR-036's notes) do the same; `IdentityTest` and
`Level0OperandTest` run it in the image.

**The general rule, for every identity fast path (ADR-036's notes):** it may answer identical for
equal words and not identical for two different immediates, or for nil against another immediate
or reference. For two different references, neither of them nil, it asks `identityEqual`, since
two completed values and two of a branch's stand-ins (TESSERA's bodies) may be identical in
different words.

**(2) nil, true and false are the one instance of their class each** ("by definition", the
administrator's words). `Interpreter::is_singleton_class` names the three classes:

- `basicNew` and `basicNew:` fail on them. A program sees the Error that an abstract class's
  `basicNew` signals: "cannot instantiate UndefinedObject" (and "... with 2 indexed slots" for
  `basicNew:`). `Boolean basicNew` and `Object basicNew` say the same. `new` keeps its own
  refusal (`shouldNotImplement`), and the speculative `basicNew` is the same function.
- `fromFields:` fails into `ValueConstructionError`, as for an abstract value class. A completed
  `UndefinedObject` made that way was identical to nil by representation, yet another word.
- `shallowCopy` answers the receiver: by its value tag, as every value does, and since the slice
  by its class too. `copy`, `deepCopy` and `deepCopyIn:` answer a value itself. The parcel's
  `veryDeepCopy` is `deepCopy`.
- No primitive instantiates from a class otherwise. `failureReconstruct` takes exception classes
  only; the allocation primitives of the runtime's own classes name those classes.
- The image loader refuses an image that carries a second object of nil's, true's or false's
  class, completed or not, wherever it lies: `ImageError::Corrupt("a second instance of nil's,
  true's or false's class (D190)")`. The three classes are the special-objects array's well-known
  entries `UNDEFINED_OBJECT`, `TRUE_CLASS` and `FALSE_CLASS`, as `is_singleton_class` names them
  (the review's finding 5); their one instance is the metadata's nil and the array's `TRUE` and
  `FALSE`. The check runs in `validate`'s walk: each object's class index is compared with the
  three, at most three compares. A heap whose root holds no such entries, a test heap's, has
  nothing to check (`tests/image_round_trip.rs`; `mt-heap`'s frozen and re-form fixtures).

`isAbstract` stays false for the three: each class has its one instance. Tests:
`IdentityTest >> testNilTrueAndFalseHaveOneInstanceEach` and
`tests/interp.rs`' `nil_true_and_false_are_neither_copied_nor_instantiated`. The second runs the
`shallowCopy` primitive itself on the three, in a mini image whose three classes are identity
classes.

**(3) No warning for defining the `ifNil:` family.** Nothing was built. A class whose lookup is its
own, a stand-in, needs those methods for the sends that stay sends: a block held in a variable and
`perform:`. WS-K90's amendment states that an inlined site never reaches them. TESSERA's
`RemoteStandIn` answers them as the inlined test does.

**(4) `UndefinedObject`, `True` and `False` take no subclass.** The reason, in the refusal itself:
a subclass's instance would inherit `isNil` or `ifTrue:` answering as nil or a Boolean, while every
inlined site and the identity test take it for another object. A class that wants their protocol
copies it into a hierarchy of its own, "another tree". The three classes join ADR-023 A.6's list
in its three twins, with one text each, word for word (ADR-023's note of the slice):

- `mt_syntax::tonel::UNSUBCLASSABLE_CLASSES` and `unsubclassable_message`: the Tonel reader and
  the boot planner;
- `mt-interp`'s `UNSUBCLASSABLE_CLASSES`: `classDefine`, the run-time definition that
  `primDefine:`, `PackageManager`, MCP's `define_class` and a load from disk reach. It recognises
  the superclass by name, whether given as a Symbol or as the class, and a new version of an
  existing class re-parented under one of the three (a migration) is refused alike;
- `ClassDefinitionReader class >> unsubclassableMessageFor:`.

No primitive changes an existing class's superclass. **Nor is a new version of the three classes
made** (the review's finding 1): a version is a fresh class under the name, whose `basicNew` would
make another object answering `isNil` or `ifTrue:` as nil or a Boolean while the identity test
takes it for another object. `PackageManager` refuses a new version of any kernel class for every
tool. `classDefine` refuses the names `UndefinedObject`, `True` and `False` to every caller
("name: #True takes no new version (D190): ..."). These three names alone: a test's class merely
named after another kernel class stays definable (`SystemChangeNotifierTest`'s `Behavior`).
Tests: `IdentityTest >> testNilTrueAndFalseTakeNoNewVersion`, and `PackageManagerTest`'s refusal
of a new version of `True`. `Boolean` stays open.
Tests:

- `IdentityTest >> testNilTrueAndFalseTakeNoSubclass`: `primDefine:` and the reader;
- `PackageManagerTest >> testIdentityIsNeitherDefinedNorSubclassed`: the manager and a migration;
- `McpEndpointTest >> testIdentityIsNeitherDefinedNorSubclassedOverMcp`: MCP;
- `ClassDefinitionReaderTest`, `tonel.rs`' and `plan.rs`' tests;
- `system.rs`' `the_unsubclassable_classes_are_the_tonel_readers`: the twins alike.

**What a program sees change:**

- an override of `==` or `~~` is refused instead of reached;
- `perform: #==` answers identity for every receiver;
- a receiver that understood neither selector answers instead of `doesNotUnderstand:`;
- the three constructions above fail;
- the three subclasses are refused.

No corpus class defined `==` or `~~` outside `Object` (the fixture aside), made an instance of the
three classes, or subclassed them.

**For TESSERA's merge:**

- `RemoteStandIn >> ==` and `~~` must go, since the policy refuses them and TESSERA's corpus would
  not build. Its stand-ins stay identical by their bodies, inside `representation_identical`,
  which `Interpreter::identical` calls.
- `identity_send` must stay ahead of the stand-in branch of `send_at` and `send_for_jit`, so that
  a send of `==` or `~~` to a stand-in is answered and never forwarded.
- A `perform:` of `#==` or `#~~` sent to a stand-in is a send of `perform:with:` or
  `perform:withArguments:`. It misses `RemoteStandIn`'s dictionary and would be forwarded, never
  reaching the perform primitive's `identity_send` (the review's finding 2). TESSERA's way, agreed
  by main on 2026-12-15 in place of a case in the prelude: `RemoteStandIn` carries `Object`'s five
  `perform:` forms, `perform:withArguments:` the primitive `performWithArguments` and the other
  four delegating to it, as `Object`'s do. A `perform:` to a stand-in is then a send in every
  case, re-dispatched through `send_at` after the barrier's read of the arguments, so
  `identity_send` answers `#==` and `#~~` as for every receiver, the stand-in's own protocol
  answers locally and any other selector is forwarded as itself. No stand-in method is about
  identity, and no Rust case reads an arguments array outside the barrier.

**The cost, untimed.** Release builds of main 35cd3b1a (with D190's record, e804c19c) and of the
slice's 0961146a, on the release machine on AC power, 2026-12-15, 10:11 to 10:14. Not a hold: no
MEASURING lock, the floor not waited for (about 6 % total CPU at the start). Each row is a loop of
4 000 000 iterations timed inside the image (`SystemClock monotonicMillis`), run by `manytalk run
--eval`. Three executors: the reference executor, `--workers 1 --jit off` and `--workers 1 --jit
on`. Five runs per arm, the arms alternating run by run. The table gives the median ns per
iteration and the slice's over main's:

| Row (loop body) | reference | `--jit off` | `--jit on` |
|---|---|---|---|
| `loop` (`x := i`) | 65.8 → 66.5 (1.011) | 65.0 → 65.2 (1.004) | 6.5 → 6.5 (1.000) |
| `send` (`x := i yourself`) | 121.0 → 121.2 (1.002) | 119.8 → 120.2 (1.004) | 9.0 → 9.0 (1.000) |
| `ifNotNil` (`platform_costs`' row) | 290.8 → 280.2 (0.964) | 288.2 → 275.2 (0.955) | 89.0 → 70.8 (0.795) |
| `(o == nil) ifTrue: […]`, `o` a heap object | 109.2 → 89.0 (0.815) | 108.5 → 87.8 (0.809) | 41.8 → 9.5 (0.228) |
| `(nil == o) ifTrue: […]` | 110.2 → 88.0 (0.798) | 109.0 → 86.5 (0.794) | 42.5 → 9.0 (0.212) |
| `(o ~~ nil) ifTrue: […]` | 268.5 → 115.0 (0.428) | 266.5 → 113.8 (0.427) | 121.5 → 11.8 (0.097) |
| `(i == nil) ifTrue: […]`, `i` a SmallInteger | 109.5 → 91.5 (0.836) | 110.2 → 88.8 (0.805) | 40.5 → 9.5 (0.235) |
| `(u == nil) ifTrue: […]`, `u` nil (equal words, a fast path before) | 113.5 → 114.2 (1.007) | 111.5 → 113.2 (1.016) | 11.2 → 11.2 (1.000) |
| `(o == p) ifTrue: […]`, two heap objects | 110.2 → 92.5 (0.839) | 111.2 → 92.5 (0.831) | 42.5 → 30.0 (0.706) |

What the rows show:

- A nil test of a non-nil operand saves about 20 ns interpreted and about 32 ns compiled, where it
  was a send of `==` before.
- `~~` was a send to `Object >> ~~` and a send of `==` and `not` inside it, and is now answered
  where it stands.
- Two different references still take the slow path. It now has no lookup: the interpreter
  answers in `sendSpecial`, the JIT through its helper.
- The rows without an identity test are within 1.6 %, run to run. The 1.016 of the nil-against-nil
  row is that row's noise: its range overlaps main's.

Every send now compares its arity with 1, and every one-argument send compares its selector with
the two. Rows of one-argument sends measure that, together with the review's fixes. This second
run took release builds of main and of the slice's 248346c6, 2026-12-15, 11:13 to 11:15, under
the same conditions:

| Row (loop body) | reference | `--jit off` | `--jit on` |
|---|---|---|---|
| `loop` (`x := i`, no send) | 65.8 → 67.0 (1.019) | 65.2 → 66.8 (1.023) | 6.5 → 6.5 (1.000) |
| `send` (`x := i yourself`) | 121.8 → 122.8 (1.008) | 120.8 → 121.8 (1.008) | 9.2 → 9.0 (0.973) |
| `at:` (`x := a at: i \\ 16 + 1`, a primitive) | 207.5 → 211.5 (1.019) | 208.2 → 209.8 (1.007) | 62.2 → 62.5 (1.004) |
| `max:` (`x := i max: 3`, a method) | 161.5 → 160.2 (0.992) | 159.5 → 158.2 (0.992) | 11.0 → 11.0 (1.000) |
| `ifNotNil` | 292.8 → 281.0 (0.960) | 294.0 → 283.0 (0.963) | 91.0 → 71.5 (0.786) |
| `(o == nil) ifTrue: […]` | 111.2 → 90.0 (0.809) | 112.2 → 91.0 (0.811) | 43.0 → 9.5 (0.221) |
| `(o == p) ifTrue: […]` | 113.0 → 93.0 (0.823) | 110.5 → 92.8 (0.839) | 42.0 → 30.0 (0.714) |

The one-argument rows are within 2 %, with ranges overlapping main's, and so is the `loop` row,
which sends nothing: the compares are below what an untimed run resolves. The identity rows repeat
the first run's. No row is slower by 5 % or more, so no timed hold was booked.

## Amendment (the protected selectors of the Foundation 0.10.0: `=`, `~=` and the hashes, 2026-12-24)

Spec: §1.7.4, §28.3; F-34.3-347 to F-34.3-357. It extends point (1) of the amendment of slice
WS-K93 from `==` and `~~` to all six selectors, and replaces that amendment where it says that
`Object` defines `==` and `~~` and that the primitive `identityEqual` stays.

**What a program sees.** `=` with a value on either side is decided by the runtime. The `=` method of
an identity class runs between two identity objects alone, so `wrapper = 42`, `wrapper = nil` and
`42 = wrapper` are false whatever the class of `wrapper` defines. `~=` negates the answer of `=`, for
every receiver. `==`, `~~`, `~=` and `identityHash` are methods of no class; nor are `=` and `hash` of
a class of the value branch. `IdentityObject` holds the defaults of `=` and `hash`, which `Object`
held.

**Where `=` and `~=` are decided.** In `Interpreter::equality_send`, beside `identity_send` and
called with it from both send paths, `send_at` and `send_for_jit`: after an attempt's code-epoch test
and before the send prelude and the lookup. So it decides for `sendSpecial`'s slow path, a `send`, a
`superSend`, every `perform:` form, a send the runtime makes (an actor's message, a parked send
issued again) and the JIT's helper alike. The pair decides:

| Receiver | Argument | Answer of `=` |
|---|---|---|
| a value | any | value equality (`ValueSemantics::semantic_equal`), no lookup |
| an identity object | a value | false |
| an identity object | an identity object, one of the two a stand-in | identity, no lookup (since 2026-12-28; ADR-T01 D.3) |
| an identity object | any other identity object | the lookup, and the method it finds |

The branch is the header's branch bit, or the tag bits of an immediate; never the ownership tag,
which read-only identity objects share with completed values. The fast paths of `sendSpecial =` and
`~=` — the interpreter's `special_fast_path` and both compilers' templates — answer two SmallIntegers
alone, which are values: they are unchanged.

**The negation belongs to the send of `~=`.** Between two identity objects the runtime pushes the
native frame `AfterFault(FaultCompletion::Negate)` (ADR-003's amendment) and sends `=` to the receiver
above it, looked up in the receiver's own class, so that `super ~= x` is `self ~= x`. The frame takes
whatever answers the `=`: a method's return, a primitive, the value a handler resumes a signal in `=`
with, a send parked and issued again. It is dropped with the sender's operands by what leaves the
`~=`: a handler's `return:`, a non-local return, a discarded attempt, a dropped attempt of Level 0.
An answer that is neither `true` nor `false` signals an `Error` from that frame, in the sender of
`~=`, after the `=` has ended with its cleanups (F-34.3-353). An `Error` is not resumable, so nothing
is answered in its place. Before, `Object >> ~=` sent `not` to the answer, and a program got `Message
not understood: not` or whatever a `not` of its own answered.

**`hash` and `identityHash`** cost the send path nothing. They are recognised where the method cache
misses (`lookup_fill`), and the cache then holds `Resolved::ProtectedHash` in place of a method:
`identityHash` for every class, `hash` for a class of the value branch, and for a lookup that begins
at `Object` (a `super hash` in a method of `ValueObject`). `Interpreter::protected_hash` answers from
the header by the branch, never by the tag.

**The refusals.**

- `mt-compiler` (`PROTECTED_SELECTORS`) and `Kernel-Compiler`'s `CodeGenerator` refuse a method `==`,
  `~~`, `~=` or `identityHash` in every class, `Object` and the metaclasses included, as
  `PolicyRule::IdentityDefinition` (`#identityDefinition`) with one text.
- `behaviorInstallMethod` refuses the same four for a method compiled under another selector, and
  `=` and `hash` in `Object` and in a class of the value branch, abstract ones included, with
  `ProtectedSemanticsError`, before any effect.
- The boot planner refuses `=` and `hash` in the same classes (`BootErrorKind::ProtectedSemantics`),
  where no install primitive runs.

**Reflection.** `canUnderstand:` and `respondsTo:` ask `Behavior class >> protects:in:` before the
lookup. `includesSelector:`, `selectors`, `lookupSelector:` and `compiledMethodAt:` read the method
dictionaries, which hold no protected selector. The browser's and MCP's list of implementors is empty
for the four, with a note that says why.

**Two primitives are gone**, `identityEqual` and `identityHash`: no method can hold their selectors,
and the runtime's sends do not go through a primitive. A method of another selector that names one
runs its fallback code, as for every unknown name. `semanticEqual` and `semanticHash` stay for the two
defaults of `IdentityObject`; `semanticHash` is what a `hash` of an identity class names, a stand-in's
too, whose header hash it answers by the branch.

**What it costs**, not timed (D211):

- Every send of one argument on the slow send path makes two more comparisons of a word, the
  selector with `=` and with `~=`, beside the two of D190. A hit in a compiled site's inline cache
  does not come there.
- Compiled code no longer fills an inline cache with an `=` method, so `=` between two identity
  objects goes through the send helper every time. A hit enters the method without looking at the
  argument — a `super` send's under one key for every receiver —, and a value would pass the branch
  test by (ADR-036's notes of the same date). The remedy, not built: compiled code tests the branch
  bit of the argument first, and uses the cache when both operands are identity objects.
- `=` of a value and `hash` of a value do less than before: no method is activated for them, and for
  `=` none is looked up.

Tests: `Conformance-Values`' `IdentityEqualityTest`; `MethodCompilerTest >>
testNoClassDefinesAProtectedSelector`; `mt-interp`'s `tests/interp.rs`
(`a_super_send_of_a_protected_selector_needs_no_superclass` for a class without a superclass),
`tests/jit.rs`' differential and `tests/level0.rs`
(`a_negated_equality_is_decided_once_whatever_becomes_of_its_attempt`); `mt-compiler`'s
`tests/policy.rs`.

## Amendment (value classes that inherit representation fields, 2026-12-25)

§1.7.1 gives a value class "a finite, ordered list of representation fields" and a default equality
key that "contains every representation field in declaration order". A concrete value class may stand
under another, or under an abstract one that declares fields. Its representation fields are then the
inherited ones, the root's first, and its own after them: the layout of its instances. The header
shows the class's own fields. What follows from that was decided nowhere, and the paths disagreed. The
Tonel reader took the header's fields for all of them, so an image built from files, and a class saved
in the browser, had a default key without the inherited fields; `Behavior primDefine:` without a key
took every field.

**The rules.**

- **The default key** is every representation field, the inherited ones first, on every path. A
  subclass of a class with a narrower key does not inherit that key: its descriptor is its own
  (§1.7.2), and the default is every field.
- **An explicit `#equalityKey`** may name any representation field, in any order, and leave any out. An
  entry that names no field, own or inherited, is refused, a repeated one too.
- **`#constraints`** names the class's own fields. An inherited field keeps the constraint that the
  header declaring it gives it, an abstract class's header too. The specification says neither; a
  field that is a number in the methods of its class is one in the inherited methods as well. A
  constraint outside the vocabulary is refused where it stands (§1.9.2).
- **A header rendered from the image** has the class's own `#fields` and their `#constraints`.
  `#equalityKey` stands only where the key is not the default, `[ ]` for a key without fields. Written
  out, a default would no longer be one: a field that the class gains by an edit of the header, or a
  superclass gains in its file, would be missing from the key without a word. Files that write the
  default out read as they did; an export or a write under `--sources-dir` leaves the line away.

**Who checks what.** Neither reader sees the superclass. Both keep whether a key was given
(`ClassDef::equality_key` an `Option`, `ClassDefinition >> equalityKey` or `nil`), refuse a repeated
entry, and refuse an unknown one only in a class without a superclass. The rest is decided where the
chain is known:

| Path | The default key and the constraints | An entry that names no field, an unknown constraint |
|---|---|---|
| an image or a project built from files | `mt_boot::plan`, from the instance layout and the headers of the chain | `BootErrorKind::Value`, at the header's line and column |
| a class defined in a running image | `mt_boot::live::define_class`, the constraints from the nearest superclass that records any | the same texts, `InvalidDeclaration`; a constraint of an inherited field, which the readers refuse, too |
| the browser, MCP, `--sources-dir`, a load from disk | `PackageManager`, which leaves the key out of `classDefine`'s argument when the header has none | the same texts (`valueProblemsOf:superclass:`): a refusal, and `#refused` deciding `#equalityKey` or `#constraints` from the classifier |

**The classifier** compares a header's own fields and constraints with the class's own, and the key
that the definition gives, the default filled in, with the descriptor's. A default written out is
therefore no change. A field added to a header without `#equalityKey` changes `#fields` and
`#equalityKey`. Under a superclass that no class is bound to, the superclass alone is refused: no
field of it is known.

**Abstract value classes.** In a file one may declare `#fields`; at run time none may (ADR-021 C.3).
The manager passes the fields on, so that the definition is refused rather than made without them, and
the classifier answers that no new version is possible for a header that declares some.

An abstract class has no descriptor, and `valueDescriptor` answers `nil`, which tells it from a
concrete one. Its constraints matter to the classes under it, and a header rendered without them would
delete them from its file. So the image has them: `class_object::DESCRIPTOR` of an abstract value class
with a constrained field, its own or inherited, holds a read-only Array parallel to the instance
layout, the constraint Symbol of each field or `nil`, which is what a `ValueDescriptor` has under
`constraints`. For every other abstract value class the slot is `nil` as before, the kernel's among
them. The slot holds an exception class's escape schema already (ADR-005), and every reader of it but
one asked for the class of what it finds; `valueDescriptor` now asks for the kind of the class. `Behavior
class >> fieldConstraintsOf:` (the primitive `behaviorFieldConstraintsOf`) reads the constraints of
abstract and concrete classes alike; the header, the classifier and `define_class` go by them.
Neither the runtime layout nor the image format gets a new number: both are new since 0.9.3. *Rejected:* a
descriptor for abstract classes, since the kernel's tools and applications tell an abstract class by its
absence.

An `#equalityKey` in an abstract class's header is checked and has no effect, for a key is not
inherited. The image does not keep it.

No class of the kernel inherits a field, so every descriptor of the kernel is what it was.

Tests: `ValueEqualityTest`, with the fixtures `ConformanceQuantity`, `ConformanceBareQuantity`,
`ConformanceCount` and `ConformanceNotedCount`, which `CorpusParseTest` and `ClassDefinitionTest`'s
own-header tests meet too; `ClassDefinitionTest >> testAValueClassInheritsRepresentationFields`,
`testTheHeaderOfAValueClassThatInheritsFieldsReadsBack`,
`testAnEqualityKeyEntryThatNamesNoFieldIsRefused`, `testAConstraintThatAHeaderCannotGiveIsRefused`,
`testAnAbstractValueClassWithFieldsComesFromAFileAlone` and
`testTheConstraintsOfAnAbstractValueClassAreKept`; `ToolSessionTest >>
testDescribesAValueClassThatInheritsFields`; `ClassDefinitionReaderTest >>
testAnEqualityKeyMayNameInheritedFields`; `mt-boot`'s `plan.rs`; `manytalk`'s `tests/export.rs`.

## Amendment (how deep source text may nest, 2026-12-27)

The parser descends once for each level that a source nests, and every walk over a tree once for each
level of the tree: the analysis, the code generator, the warnings, `lint`, `convert`, and the drop of
the tree. A chain of messages is as high as it is long, for `a , b , c` is a send to a send. So the
length of a stack decided what compiled, and a stack that was full ended the whole system by a signal,
not the process that had asked. The released 0.10.0 on macOS compiled a chain of 2,400 messages on a
worker and one of 9,900 on the main thread, 810 and 3,300 operands in parentheses, 640 and 2,700 blocks in
blocks, and a few more were the end of it. Programs that generate code write such sources, and an
evaluation from a page or over MCP reaches the same compiler.

**The bound.** A source nests at most 32,768 levels, and at most 4,096 blocks one in another
(`mt_syntax::nesting`). Beyond it the parser's error is "nested too deep: more than 32768 levels", with
its position: a `CompilationError` at run time, a compile error of `manytalk build`. Both bounds are
above everything that the stacks of 0.10.0 held; the most was 16,500 levels, literal arrays on the main
thread. Blocks have a bound of their own because a block's manifest names what the blocks in it
use of the scopes around it (§6.8.3), so that all manifests together grow with the square of the depth.

**The captures.** They grow with the number of the variables too: 4,096 blocks of 8 arguments each, whose
innermost uses all of them, are half a megabyte of source and took 12.7 GB. So the manifests of a method
have 1,048,576 entries for variables together at most (`MAX_CAPTURES`, `CodeGenerator class >>
maxCaptures`). One more is the error "too many captured variables" at the variable, of the kind of "too
many literals", from both compilers. An entry is one variable in one block that captures it. The method of
the corpus with the most has 65.

This bound refuses methods that 0.10.0 compiled. More than 1,448 blocks one in another whose innermost uses
an argument of each: its main thread held 2,700 blocks. And fewer blocks with many arguments each, all used
by the innermost: 640 blocks, which a worker held too, may have five each now, not six.

The compiler in the image takes about an eighth of a millisecond for each entry, in several passes, so a save
at the bound would take some two minutes. It is a process like any other, which can be cancelled, and no
collection waits for it. Its verifier looks an entry up in a Set (`BytecodeVerifier >> checkManifest:enclosing:deps:`);
it compared each one with every other, and 400 such blocks took 39 seconds instead of ten.

**The stack.** The parser counts the height of what it builds. Up to 64 levels are read, compiled and
dropped on the stack the caller has, which is every method that a person writes. A higher source is read
again from its start on a thread with a stack of its own, and what walks its tree afterwards does so
there too: the entries of `mt-compiler` go by the height that `MethodNode` and `DoItNode` keep. The
stack is 256 MiB of reserved address space (1 GiB in a build with debug assertions), of which a source
takes as much as it nests. The tests hold every walk to half of it at the bound
(`crates/mt-compiler/tests/nesting.rs`). One compilation at a time has such a stack.

**What that thread knows.** The source, the class's variables and the names that it was given. A global
scope may be a view of the heap, and the heap keeps state for each of the threads that work on it. So
the names in the tree are looked up before, on the caller's thread, and the compiler's thread touches no
heap.

**If the system gives no such thread**, the error says that and not that the source nests too deep, and no
walk answers as if it had found nothing: `convert` names the methods that it did not convert and writes
nothing, `lint` ends with the reason, and a doit or a method that was not checked for captures is a warning.
A copy of a tree would be a walk that cannot answer an error. So there is none: the definitions read from a
file share their trees (`MethodDef::node`).

**The names.** The home descriptor of a block names the class and the selector, and an entry its variable. So
a selector of half a megabyte with half a megabyte of `[].` behind it would take 80 GB. A name of more than 64
bytes therefore counts wherever the code keeps it: a variable's in every block that captures it, the class's
and the selector in every block, and that of the class that declares a class variable in every literal frame
with the variable. They are at most 32 MiB together (`MAX_NAMES`, `CodeGenerator class >> maxNameBytes`).
Beyond it both compilers answer the error "names too long", at the variable or at the block. That is what
`check_shared` allows a model, so what the compiler in the image makes is assembled. Names of up to 64
bytes take no more than what refers to them and are not counted. No ordinary source comes near the bound: the
longest selector of the corpus with a block has 77 bytes, and no method there keeps more than about a
kilobyte of long names.

**While it compiles** the worker that asked waits in its primitive, as in every compilation, so a collection
that another worker calls waits for it. That is some tens of milliseconds for most sources at the bound, a
few times what a flat source of the same length takes. Inlined blocks one in another are the exception,
loops above all. The compiler looks through the body of each for captures, so the work grows with the square
of the depth: about a tenth of a second for 1,000 loops, one or two seconds for 4,000. The digits of a long
number are another: see below. With several such sources at once the last waits for the others. A
cancellation is taken when the primitive has ended. On Windows the stack is a reservation too: pages are
committed as they are touched, and all of it is given back when the thread ends.

**A number of many digits** becomes a binary number with work that grows with the square of its length, in
the primitive that compiles, and so does the way back in `disassembly`. Both take nine digits at a time, as
many as a limb of 32 bits holds, where they took one: for a million digits that is 5.8 billion steps of one
limb each (counted: n² / 173), seconds and not minutes. Digits in a radix that is a power of two are bits
and take no arithmetic. That is how a `LargeInteger` of a `MethodModel` is handed to the lowering, whose text
nobody else reads (`mt_interp::compiled_code`); it went through decimal digits twice. The literal has no
bound on its digits (§1.11 knows none). The work can neither be cancelled nor be cut into steps: it lies in
the midst of a compilation or a lowering that is one primitive. `asNumber`, `readFrom:`, `Json parse:` and
`printString` work in the image. They put a long number together from halves and divide it into halves, and
what they need of multiplication and division they ask for in pieces: one of them takes four million steps of
one limb at most, some milliseconds (`LongArithmetic class >> mostWork`). Between two pieces the process can be
interrupted, and a collection waits no longer than for one. The work still grows with the square of the length.
On the way there are Integers and blocks alone, so a number is read under any selected region (§4.12.2).
A Float needs no long number: its first 800 digits decide it, and whether anything but zeros follows
(`NumberParts class >> floatOfDigits:at:scale:`). An exponent, a scale and a radix are read no further than
they can matter.

**What was decided for a send is kept**, in both compilers (`Compiler::inline_form`, `CodeGenerator >>
inlineFormOf:`). Whether a send is compiled inline depends on what the blocks in it capture, and that on
which sends in them are compiled inline. Until now each of these questions was asked anew at every level
around, two or three times: 24 loops one in another took half a second, 22 with a temporary each a minute
and a half. No code changed by it.

**Compiled code.** After code generation only blocks and literal arrays nest. What reads, lowers,
verifies, prints and drops them runs on threads of the heap, and does it in loops, in the order it had:
`mt_boot::lower`, `mt_interp::compiled_code`, `mt_bytecode`. That holds for a `MethodModel` too, which a
program can make without any source.

**What a model shares** is written out: an Array that holds one literal array twice is two literals in the
code. Thirty Arrays, each holding the next one twice, would be a method of gigabytes. So
`compiledMethodAssemble` computes first how large the model is written out, looking at each object once, and
refuses one that takes more than 32 MiB beyond its own size with a `CompilationError`. An element counts 64
bytes there, and text of more than 64 bytes its length. What the compilers make shares only Symbols and the
references to class variables.

**The in-image compiler** compiles what is saved in a running image. Its own activations are objects and
need no bound. But the file is read again, by `manytalk build` and by the tools, which refused it, and the
project had no image any more. So its parser counts what the Rust parser counts and refuses the same
sources, with the same words at the same place (`Parser class >> mostLevels`, `mostBlocks`): in a save, and
in the methods of a class definition before the class is defined.

**What nothing reaches.** `[ … ] repeat` never completes, so the code generator leaves out what would take its
value. Two things say what a block contains, though, whether or not it is reached: the flag for a non-local
return, by which a safe callable is refused (§6.9.6), and the manifest (§6.8.3). So `^` and a store into a
variable of a scope around are emitted behind such a loop too, where nothing reaches them; a statement behind
it always was. Without them the verifier refused the block. What is an argument beside such a loop, or an arm
behind it, is not compiled at all, as before, and neither flag nor manifest names it.

The header of a Tonel file nests at most 256 arrays and dictionaries; the keys that mean something take
four at most.

*Rejected:* a check of the stack that is left, in every walk. Many of them have no way to answer an
error, and a drop has none at all; a walk without the check would be found by a crash. *Rejected too:* a
small fixed bound, which refuses sources that compiled.

Tests: `crates/mt-compiler/tests/nesting.rs` (every way to nest, at the bound and beyond it, each walk);
`a_limit_on_the_captures_of_a_method` in its `policy.rs`, and `CodeGeneratorTest` for the image's compiler;
the tests with small stacks in `mt-bytecode`; `DeepSourceTest` in `Kernel-Compiler-Tests` under every
executor.

## Amendment (slice WS-FL: `to:by:do:` with a literal step is inlined, 2026-12-31)

`start to: limit by: step do: [ :i | body ]` is compiled as `to:do:` is, into a loop in the method's own frame,
when these things hold:

- the step is a literal, a SmallInteger or a Float, and not zero. Its sign decides between `<=` and `>=`,
  which `Number >> to:by:do:` decides when it runs;
- the block is a literal with one parameter;
- the receiver is not `super`, as for `ifNil:`.

Everything else is a send as before. Standard Smalltalk is unchanged: there is no new syntax, and for a Number
the loop answers its receiver, evaluates the limit once and adds the step as the method does. No instruction is
new, and `BYTECODE_VERSION` stays 2.

## Amendment (slice WS-FL: the variables of a round, and which messages are sent, 2026-12-31)

**The fault.** An inlined block has its variables in slots of the scope around it, one slot each for as long as
that scope is active. In a loop all rounds used the same slots. For a parameter and a binding the compiler
noticed when a closure captured one, and compiled the loop as a send (ADR-012, §6.8.4). For a `var` cell it did
not:

```smalltalk
1 to: 3 do: [ :i | | var t | t := i. all add: [ t ] ]
```

kept three blocks that all answered 3. With `do:` over `#(1 2 3)` they answer 1, 2 and 3, and so they did here as
soon as any other closure in the block mentioned `i`, for then the loop was a send. A temporary lives as long as
its activation (§4.12.4, "Variables"), and each evaluation of a block is one. Whether the compiler inlines a
block must not change what a program answers. It can still be seen: in `thisContext` and in the stack of an error
a block that stays a closure has an activation of its own, and a merged one has none.

**One rule for all forms.** A block of an inline form *stays a closure* when

1. a loop evaluates it: it is the body or the condition of a loop, or lies inside one, not counting what is
   inside a real block; and
2. a closure in it captures a parameter or a temporary that it declares, a binding or a cell.

Every other block is merged into the scope around it, as before. The rule is about a block, not about the form:
the form is jumps in any case, and a block that stays a closure is evaluated in its place, by `value` or
`value:`. So `1 to: 3 do: B` is `<=`, `+` and `B value: i`. A loop makes the closure once, before its first
round, and keeps it in a hidden slot. For a binding block, evaluating the closure is the send as written.
Nothing in the instructions is new. The captured variables lie in the context of the round's activation, so
manifests, plans and the refusal of a `var` that crosses into another process are as for any block.

**Which messages are sent** follows from the text alone. An inline form never sends its message when its blocks
stand there as literals of the right shape, whatever is in them: a class with a `to:do:`, `to:by:do:` or
`ifTrue:` of its own is not asked at such a site. Before, it was asked where a closure captured the loop's
variable, or, for the other forms, something of a round. `perform:` and a block in a variable still send.

**The loop's variable** needs nothing of its own: it is a parameter of the block, and rule 2 names it.

**What it costs.** Only a loop whose block a closure keeps something of pays: an activation for each round, with
a context, as the send did. The corpus has 15 methods in which a `var` of a round was shared, TESSERA 3 more,
the well-known benchmarks none. All of them evaluate the closure within its round, so none relied on the sharing.
Beside these, 51 methods of the corpus and 57 of TESSERA have other bytecodes now: sends that became jumps. Rounds
with a captured `var` take 1.6 times as long as before; everything else takes as long as it did (measured on a
machine in use).

**The converter** marks a temporary `var` for ADR-012's rules alone. It had a reason of its own, "captured in a
re-executed inlined block", which kept the sharing.

**Which compiler decides.** `manytalk build` compiles with the Rust compiler of the binary, and so does every
evaluation: `run --eval`, a workspace, `Compiler evaluate:`. A method that is saved in an image is compiled by the
image's own compiler, which is as old as the image. So under a new binary an image of 0.11 evaluates by the new rule,
while its methods, and those saved in it, keep the old one until the image is built again. Saving a method again
does not change it.

**Finding the loops.** `manytalk lint --loop-variables` notes each `var` that all rounds of a loop shared while a
closure captured it. `mt_compiler::loops` decides that as the compiler of 0.11 did. Whether the closure outlives its
round it does not know, so a note is no finding. In the corpus and TESSERA it names the methods counted above, and
of 10,000 generated programs all 673 that answer otherwise have a note.

*Rejected:* **the whole form as a send** when one of its blocks stays a closure, as it was for parameters and
bindings. It answers the same, but then a kept variable decides whether a class's own `to:do:` is asked.
*Rejected too:* **a box for each captured cell**, made anew in each round. A box is an object that a process
owns, so a plan would copy a reference to it where it copies the variable today, and every tool that shows a
variable would show the box.

Both compilers decide alike (`Compiler::stays_a_closure`, `CodeGenerator >> staysAClosure:`). Tests: the cases of
`a_block_that_a_loop_evaluates_stays_a_closure_when_a_closure_keeps_its_variables`, in both compilers, with their
golden code; the whole corpus at the fixpoint; `LoopVariablesTest` in the image under every executor, of which six
methods fail with the compiler before. Beside them 120,000 generated programs, which nest all inline forms and
closures and capture at every level: each answers what the same program answers with every form written as a send.
Of those programs 8,280 answered something else before.

## Amendment (a literal block that is sent `value` is a closure, 2027-01-02)

The compiler no longer merges `[ … ] value`, `[ :x | … ] value: e` and their kin, up to four arguments and `valueWithArguments:` with a literal array,
into the method. Each is a closure and a send as any other. What the decision above says of the inlining of a binding block is withdrawn; its
meaning stays, as does the list of the control messages that are merged.

**Why.** §28.1: the chain of senders presents "the activations of its methods and blocks". A merged block has none. So a method that such a block calls saw
the method as its sender, unless `thisContext` stood in the block, for which one version of the compiler made an exception. That is a rule
nobody can guess: whether `ask` or `[] in ask` has called depended on a word elsewhere in the block.

**What it costs.** The form was merged because it was the only immutable local. Since ADR-012 `| x | x := e` is one, without a block, and the compiler still
merges nothing else for it. The corpus had some 45 such places outside its tests, TESSERA one, the well-known benchmarks none. Three of them ran often,
`printString`, the growth of a hashed collection and the search of a lazy stream, and have a temporary now. A program that evaluates such a block
in a hot loop pays a closure and an activation for each round. Compiled, a round of `1 to: n do: [ :i | s := s + ([ :x | x + 1 ] value: i) ]` takes
17 times the instructions of the one with a temporary, and 30 to 50 times with `x + i` in the block, for which each round makes an object of the loop's variables.

**What is left.** The blocks of `ifTrue:`, `and:`, `whileTrue:`, `to:do:`, `ifNil:` and the others are parts of the method, as in every Smalltalk, and `thisContext`
in one of them is the method's. With closures in their place, a round of a loop with an `ifTrue:` that adds a number would take 40 times the instructions.

Both compilers lost the form (`InlineForm::BindingBlock`, `#bindingBlock`), and the exception with it. Its parameter is an argument now, and the refusal of a store
into it says so. `code.senders` of `value` finds these places like all others.
