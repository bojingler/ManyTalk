"Example 8 of spec §33.6: passing a safe callable as captured data to a parallel collection
callback (§6.9.1, §6.9.4–6.9.5, §6.8.11, §11.1–11.4; ADR-018 F.1–F.4).

§6.9.1's example:

	transformation := [ :item | item scaledBy: factor ] asSafeCallableSnapshotting: #(factor).
	answers := items parallelCollect: [ :item | transformation value: item ] snapshotting: #(transformation).

In the corpus factor and transformation are assign-once bindings (ADR-012), imported by copy, so
neither operation needs a plan: transformation := [ :item | item * factor ] asSafeCallable, and
items parallelCollect: [ :item | transformation value: item ]. They are still two distinct
operations: constructing the callable records factor in its immutable template; the collection
imports the callable's handle — a protocol object, admissible for every boundary (§7.5) — into
each callback. Neither shares an ordinary mutable lexical cell. Where the handle sits in a
mutable cell, the collection's one under: plan snapshots the cell (ADR-013), and rebinding the
cell afterwards reaches no callback: the plan imports the handle, not the cell.

Every callback is its own logical process (§11.1) and invokes the callable synchronously in that
process, each invocation starting from the template with fresh invocation-private cells (§6.9.4):
a callable that increments a snapshotted counter answers the same value in every callback, and
twice in one callback, since no invocation sees another's assignment. The results come back in
input-position order whatever the execution order (§11.4). An ordinary block captured the same
way is refused at the collection's admission with BoundaryViolation, before any callback runs: a
block is not data (§6.8.11, example 9). See docs/understand/programming-model/08-safe-callable-in-collection.md."
Class {
	#name : #Example08SafeCallableInCollection,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example08SafeCallableInCollection >> testASafeCallableIsCapturedDataOfTheCallbacks [
	<conforms: 'E-33.6-08'>
	| factor transformation answers var counter tally tallies fresh var current snapshot block |
	"§6.9.1: construct the callable, then let every callback import its handle."
	factor := 3.
	transformation := [ :item | item * factor ] asSafeCallable.
	answers := #(1 2 3 4 5) parallelCollect: [ :item | transformation value: item ].
	self assert: #(3 6 9 12 15) asArray equals: answers.
	"Invocation-private cells (§6.9.4): every invocation, in every callback, starts from the
	template's 100 — the callbacks share no cell, and two invocations in one callback neither.
	A callback answers an Association here; a fresh Array of its own would reach the invoker too,
	allocated under its default allocation lease in the invoker's domain (§4.3, §11.4)."
	counter := 100.
	tally := [ :amount | counter := counter + amount. counter ] asSafeCallableUnder: #(counter).
	tallies := #(1 2 3) parallelCollect: [ :amount | (tally value: amount) -> (tally value: amount) ].
	self assert: { 101 -> 101. 102 -> 102. 103 -> 103 } equals: tallies.
	self assert: 100 equals: counter.
	fresh := #(1 2) parallelCollect: [ :amount | Array with: amount with: (tally value: amount) ].
	self assert: { #(1 101) asArray. #(2 102) asArray } equals: fresh.
	"The handle in a mutable cell: the collection's plan snapshots the cell at admission; the
	callbacks invoke the callable the cell held then."
	current := transformation.
	snapshot := #(1 2) parallelCollect: [ :item | current value: item ] under: #(current).
	current := [ :item | item negated ] asSafeCallable.
	self assert: #(3 6) asArray equals: snapshot.
	self assert: #(-1 -2) asArray equals: (#(1 2) parallelCollect: [ :item | current value: item ] under: #(current)).
	"An ordinary block is not data: refused before any callback (§6.8.11)."
	block := [ :item | item * factor ].
	self should: [ #(1 2) parallelCollect: [ :item | block value: item ] ] raise: BoundaryViolation.
	self assert: #(3 6) asArray equals: (#(1 2) collect: [ :item | block value: item ])
]
