"Example 9 of spec §33.6: rejection of an ordinary captured block despite snapshot capture of its
binding (§6.8.11, §6.9, §7).

A block is not data. Boundary invocation imports the bindings a block references, under a
capture plan; it is not a licence to pass ordinary blocks around (§6.8.11). An ordinary block
held in a captured variable, an argument, a result or a collection stays subject to boundary
validation, and nothing about its binding makes it admissible: not that the cell is snapshotted,
not that the binding is immutable, not that its captures look immutable, not that its code is
pure, not that it has run before without mutating anything, not that it is wrapped in a value.
The reason is §6.8.1: an ordinary closure has unrestricted access to its creator's activation —
its receiver, its mutable cells, its handler and transaction context — and would carry that access
into the child.

Snapshotting the cell block := [ :x | x * 2 ] (declared | var block |, a mutable cell, ADR-012)
copies a reference to that closure; the boundary engine (ADR-011 D.2) rejects it before
acceptance with BoundaryViolation (F-34.3-143): no future, no process, no partial effect. An immutable binding to the same block (a binding block's
argument) is rejected the same way, and so is the block embedded in a value (an Association).
What crosses is the explicit conversion of §6.9: block asSafeCallable validates a protected
callable representation — no source closure, no activation, invocation in the invoker's process
with the invoker's authority — and the safe callable is admissible for every boundary (§7.5), so
[ callable value: 3 ] future answers 6 (callable is an assign-once binding, imported by copy
without a plan, ADR-012). The preliminary assessment
(Companion §5) agrees before any attempt: #inadmissible for the block, #admissible for the
callable. See docs/programming-model/09-captured-block-rejected.md."
Class {
	#name : #Example09CapturedBlockRejected,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example09CapturedBlockRejected >> testOrdinaryBlockIsRejectedDespiteSnapshotCapture [
	<conforms: 'E-33.6-09'>
	| var block callable |
	block := [ :x | x * 2 ].
	"The cell block is snapshotted as the plan asks; the value it holds is an ordinary closure,
	which the boundary rejects before acceptance (§6.8.11, F-34.3-143): no handle exists."
	self should: [ [ block value: 3 ] futureSnapshotting: #(block) ] raise: BoundaryViolation.
	self assert: #inadmissible equals: (block boundaryAssessmentFor: #child mode: #repeatedSharing).
	"An immutable binding to the block fares no better: the rule is about the closure, not the
	cell (§6.8.11: immutability of the binding establishes nothing)."
	[ :twice | self should: [ [ twice value: 3 ] future ] raise: BoundaryViolation ] value: block.
	"Nor does wrapping the block in a value: validation follows embedded references (§7.2)."
	self should: [ [ (1 -> block) value value: 3 ] futureSnapshotting: #(block) ] raise: BoundaryViolation.
	"Explicit conversion establishes the protected callable protocol (§6.9): the safe callable
	crosses as a repeatedly shareable handle and is invoked in the child's process (§6.9.5)."
	callable := block asSafeCallable.
	self assert: #admissible equals: (callable boundaryAssessmentFor: #child mode: #repeatedSharing).
	self assert: 6 equals: ([ callable value: 3 ] future) value.
	"The converted callable does not make its arguments or results independently shareable
	(§7.5): a process-owned result still fails the future at settlement (§9.4), and the safe
	failure reaches the observer typed, as a fresh BoundaryViolation (§19.11.8; ADR-011 F.3)."
	self should: [ ([ Array with: (callable value: 3) ] future) value ] raise: BoundaryViolation.
	"The original block is still an ordinary block for local use."
	self assert: 6 equals: (block value: 3)
]
