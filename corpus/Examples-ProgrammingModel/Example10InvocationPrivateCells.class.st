"Example 10 of spec §33.6: independent invocation-private cells initialised from one safe-callable
template (§6.9).

A safe callable is an immutable template. A block that references a mutable lexical cell of its
creator (a temporary that is assigned somewhere) cannot become a safe callable unless the creator
states a capture policy for that cell (§6.8.3, §6.9.3); without one, construction fails before
any handle exists. With the *snapshot* policy — asSafeCallableUnder: #(total), the one plan
argument of ADR-013 (the specification writes asSafeCallableSnapshotting:, §6.9.1) — construction
reads the cell once, under the creator's authority, and records the value in the template (§6.9.4
Snapshot capture).

Every invocation then starts from the template: it receives a fresh, invocation-private mutable
cell initialised from the recorded value. Assignments inside an invocation reach neither the
creator's cell nor any other invocation, and later assignments to the creator's cell do not reach
the template. Two invocation environments can be alive at the same time, each with its own cell,
when the callable answers closures. Snapshot capture is shallow: it records a reference or an
immediate, it copies nothing.

This is the model behind passing a callable to another process, a parallel collection or an actor
(examples 8, 9 and 11, later stages): the template carries no live binding, so there is nothing
to race on. See docs/programming-model/10-invocation-private-cells.md for the narrative."
Class {
	#name : #Example10InvocationPrivateCells,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example10InvocationPrivateCells >> testIndependentInvocationPrivateCells [
	<conforms: 'E-33.6-10'>
	<expectsBoundaryRejection>
	| var total template accumulator first second |
	total := 100.
	"Without a policy for the mutable cell, construction is rejected before any handle exists."
	self should: [ [ :amount | total := total + amount ] asSafeCallable ] raise: InvalidCapture.
	"Snapshot: the template records the value 100 now (§6.9.4)."
	template := [ :amount | total := total + amount. total ] asSafeCallableUnder: #(total).
	"Each invocation has its own cell initialised from the template: the second invocation
	does not see the first one's assignment."
	self assert: (template value: 5) = 105.
	self assert: (template value: 7) = 107.
	"The creator's cell is untouched by the invocations, and the template is untouched by the
	creator's later assignment."
	self assert: total = 100.
	total := 0.
	self assert: (template value: 1) = 101.
	"Two invocation environments alive at once: a callable answering closures gives each
	closure the cell of the invocation that created it."
	accumulator := [ [ :amount | total := total + amount. total ] ] asSafeCallableUnder: #(total).
	first := accumulator value.
	second := accumulator value.
	self assert: (first value: 1) = 1.
	self assert: (first value: 2) = 3.
	self assert: (second value: 10) = 10.
	self assert: (first value: 3) = 6.
	self assert: (second value: 10) = 20.
	self assert: total = 0.
	self assert: (template value: 1) = 101
]
