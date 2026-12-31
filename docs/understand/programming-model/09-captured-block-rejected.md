# Example 9 — Rejection of an ordinary captured block despite snapshot capture of its binding

Spec: §33.6 item 9, §6.8.11, §6.9, §7. Executable form:
`corpus/Examples-ProgrammingModel/Example09CapturedBlockRejected.class.st` (matrix row E-33.6-09).
Run it with `manytalk test --filter Example09`.

## A block is not data

Boundary invocation imports the bindings a block references under a capture plan (§6.8.6). It is
not a licence to pass ordinary blocks around (§6.8.11): an ordinary closure has unrestricted
access to its creator's activation — receiver, mutable cells, handler and transaction context — and
would carry that access into the child.

```smalltalk
| var block |
block := [ :x | x * 2 ].
[ block value: 3 ] futureUnder: #(block).             "BoundaryViolation, before acceptance"
```

The cell `block` (a `var` cell: since ADR-012 a plain temporary would be an assign-once binding,
imported by copy without a plan) is snapshotted exactly as the plan asks — the plan is the one
`under:` argument of the operation (ADR-013), which the specification writes
`futureSnapshotting: #(block)` (§6.8.6); what the snapshot holds is an ordinary closure, and the
boundary engine rejects it before any handle or process exists (F-34.3-143).
Nothing about the binding changes that (§6.8.11): not that the cell is snapshotted, not that the
binding is immutable, not that the block's captures look immutable, not that its code is pure, not
that it has run before without mutating anything, not that it is wrapped in a value.

```smalltalk
[ :twice | [ twice value: 3 ] future ] value: block.                       "BoundaryViolation"
[ (1 -> block) value value: 3 ] futureUnder: #(block).                     "BoundaryViolation"
block boundaryAssessmentFor: #child mode: #repeatedSharing.               "#inadmissible"
```

## What crosses: the explicit conversion

```smalltalk
callable := block asSafeCallable.
callable boundaryAssessmentFor: #child mode: #repeatedSharing.            "#admissible"
[ callable value: 3 ] future value.                                        "6"
```

`callable` is assigned once, so it is an immutable binding the future imports by copy (ADR-012).
`asSafeCallable` validates a new protected callable representation (§6.9): no source closure, no
activation, a fresh invocation-private environment per invocation, invocation in the invoker's
process with the invoker's authority (§6.9.5). A safe callable passes every boundary under its
protected protocol (§7.5), so the child invokes it. Conversion is explicit and happens once; it is
never implied by wrapping.

The callable's admissibility does not make its arguments or results independently shareable (§7.5):
a child that answers `Array with: (callable value: 3)` still fails at settlement, because the Array
is process-owned (§9.4). `(Array with: (callable value: 3)) asLiteralArray` passes: an array literal
is a value ([what a program writes](array-literals.md)).

## In the kernel

Every higher-order kernel method states whether it takes ordinary local block input or a safe
callable (§6.9.11): `Collection >> do:` and friends take blocks and invoke them in the enumerating
process; `Generator on:` converts its producer block to a safe callable before any process exists
(ADR-011 H.7); the parallel collections take a block at the call and validate its captures (§11.2).
The compatibility parcel may later wrap blocks that capture nothing owned
(`docs/use/compatibility-plan.md`); the kernel never does it silently.
