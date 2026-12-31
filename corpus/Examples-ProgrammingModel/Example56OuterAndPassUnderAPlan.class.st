"Example 56 of spec §33.6: a handler that enters a transaction governed by an answer plan and forwards
its resumable exception with outer, beside the same handler forwarding with pass (§18.5, §19.12.4).

	[ ExampleMissingValue signal ]
		on: ExampleMissingValue
		do: [ :missing |
			Transaction
				atomic: [ shared at: 1 put: missing outer. ""or: missing pass"" ]
				answering: (AnswerPlan on: ExampleMissingValue choose: #resume with: { 0 }) ]

The handler stands outside the transaction and enters it. outer asks: it is a signal of its own, raised
inside the transaction. No handler in there takes it, and before it leaves, the plan is asked. The entry
answers, the outer expression has the value 0, the store is made, and the transaction commits. No
handler outside has heard of it.

pass hands on the signal that was raised before the transaction began. Nothing was signaled in the
transaction, so the plan has nothing to answer. The transaction is discarded, and the handlers outside
receive the exception; it carries no offer.

Example 50 has the same two words without a transaction. See
docs/understand/programming-model/56-outer-and-pass-under-a-plan.md."
Class {
	#name : #Example56OuterAndPassUnderAPlan,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example56OuterAndPassUnderAPlan >> forwardingInto: aCell with: aBlock [
	"What the exception comes to when a handler enters a transaction with a plan and forwards it there
	with aBlock: the value of the transaction, or what a handler outside is told of an offer."
	^ [ [ ExampleMissingValue signal ]
		on: ExampleMissingValue
		do: [ :missing |
			Transaction
				atomic: [
					aCell at: 2 put: #entered.
					aCell at: 1 put: (aBlock value: missing) ]
				answering: (AnswerPlan on: ExampleMissingValue choose: #resume with: { 0 }) ] ]
			on: ExampleMissingValue
			do: [ :left | left return: { #left. left lapsedOffer } ]
]

{ #category : #examples }
Example56OuterAndPassUnderAPlan >> testThePlanAnswersOuterAndNotPass [
	<conforms: 'E-33.6-56'>
	| var shared |
	"outer: the plan answers inside the transaction, which commits."
	shared := SharedStorage size: 2 initial: #before.
	self assert: 0 equals: (self forwardingInto: shared with: [ :missing | missing outer ]).
	self assert: { 0. #entered } equals: { shared at: 1. shared at: 2 }.
	"pass: nothing to answer. The transaction is discarded, and the failure carries no offer."
	shared := SharedStorage size: 2 initial: #before.
	self
		assert: { #left. nil }
		equals: (self forwardingInto: shared with: [ :missing | missing pass ]).
	self assert: { #before. #before } equals: { shared at: 1. shared at: 2 }
]
