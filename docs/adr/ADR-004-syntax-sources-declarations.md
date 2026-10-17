# ADR-004: Syntax policy, Tonel sources, declarative forms and literals

Status: Proposed (defaults apply)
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

## Options considered and deferred

- `let x := expr.` statement — pure sugar for the binding block; contextual keyword at
  statement start; defer until after M1 and decide by owner (decision queue item 1).
- `x ::= expr` single-assignment operator — same semantics, non-standard token; deferred.
- Method pragma `<immutable: #(x y)>` marking temporaries assign-once — standard syntax,
  method-level only; deferred.

## Open questions

- Whether nested literal arrays inside `#(...)` are also read-only identity arrays (default yes).
- Selector flavour where the specification leaves a corpus choice (decision queue item 9).
