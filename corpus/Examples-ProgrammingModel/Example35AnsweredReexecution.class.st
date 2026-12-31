"Example 35 of spec §33.6: answered re-execution of a transaction from the lapsed offer of its
reconstructed failure (§19.12.11).

	[ Transaction atomic: payment ]
		on: ExampleInsufficientFunds
		do: [ :failure | | plan |
			plan := failure lapsedOffer planChoosing: #useOverdraft.
			failure return: (Transaction atomic: payment answering: plan) ]

The payment knows a way to go on without enough money, the overdraft, but the caller has to want it. The
caller learns of it from the failure: the transaction is rolled back and its restart gone, and
lapsedOffer still says what was on offer. That is a description, not a way back. planChoosing: makes a
plan of it, and the payment is executed again under the plan. The second execution comes to the same
point, the plan chooses the restart that this execution has established, and the transaction commits.

It is a new execution in every respect. It reads the accounts as they are now. If it does not come to
that failure, the plan is not needed; if it comes to one of another class, the plan does not answer it,
because it names exactly the class of the failure it was made from. See
docs/understand/programming-model/35-answered-reexecution.md."
Class {
	#name : #Example35AnsweredReexecution,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example35AnsweredReexecution >> pay: anAmount from: anAccount to: anotherAccount [
	"A block that moves anAmount: the deposit first, then the withdrawal, which the overdraft may
	replace."
	^ [ anotherAccount deposit: anAmount.
		[ anAccount withdraw: anAmount ]
			withRestart: #useOverdraft
			offering: #()
			do: [ anAccount balance: anAccount balance - anAmount ].
		anAccount balance ]
]

{ #category : #examples }
Example35AnsweredReexecution >> testTheLapsedOfferMakesThePlanOfASecondExecution [
	<conforms: 'E-33.6-35'>
	| source destination payment var offered answer |
	source := ExampleAccount holder: 'Ada' balance: 30.
	destination := ExampleAccount holder: 'Bo' balance: 0.
	payment := self pay: 50 from: source to: destination.
	answer := [ Transaction atomic: payment ]
		on: ExampleInsufficientFunds
		do: [ :failure | | plan |
			"The first execution has left nothing but the description of its failure."
			self assert: 30 equals: source balance.
			self assert: 0 equals: destination balance.
			offered := failure lapsedOffer restarts collect: [ :each | each name ].
			plan := failure lapsedOffer planChoosing: #useOverdraft.
			failure return: (Transaction atomic: payment answering: plan) ].
	self assert: { #useOverdraft } equals: offered asArray.
	self assert: -20 equals: answer.
	self assert: -20 equals: source balance.
	self assert: 50 equals: destination balance
]

{ #category : #examples }
Example35AnsweredReexecution >> testThePlanIsNotNeededWhereTheSecondExecutionSucceeds [
	| source destination payment answer |
	source := ExampleAccount holder: 'Ada' balance: 30.
	destination := ExampleAccount holder: 'Bo' balance: 0.
	payment := self pay: 50 from: source to: destination.
	answer := [ Transaction atomic: payment ]
		on: ExampleInsufficientFunds
		do: [ :failure | | plan |
			plan := failure lapsedOffer planChoosing: #useOverdraft.
			source deposit: 100.
			failure return: (Transaction atomic: payment answering: plan) ].
	self assert: 80 equals: answer.
	self assert: 50 equals: destination balance
]
