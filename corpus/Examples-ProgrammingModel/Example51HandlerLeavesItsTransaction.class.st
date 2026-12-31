"Example 51 of spec §33.6: a handler that enters a transaction and performs return: or retry inside
it, beside the same handler performing the operation after the transaction has completed (§18.5).

	[ self post: entry ]
		on: Error
		do: [ :busy | Transaction atomic: [
			ledger at: 1 put: #noted.
			busy return: #postponed ] ]

	[ self post: entry ]
		on: Error
		do: [ :busy |
			Transaction atomic: [ ledger at: 1 put: #noted ].
			busy return: #postponed ]

The handler was established outside the transaction that it enters, so completing the exception
inside leaves the transaction. That abandons it: the first form answers #postponed and the ledger
holds what it held before. No error says so. The second form lets the transaction complete, which
publishes the note, and completes the exception afterwards. retry behaves in the same way, and the
protected block finds the ledger without the note, or with it. So do retryUsing: and resume:.

A result that the transaction computes leaves with its value: busy return: (Transaction atomic:
[ ... ]). A ^ is no completion of an exception. It leaves a transaction as a normal exit does, which
commits. See docs/understand/programming-model/51-handler-leaves-its-transaction.md."
Class {
	#name : #Example51HandlerLeavesItsTransaction,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #handlers }
Example51HandlerLeavesItsTransaction class >> noteAndReturnFrom: aLedger [
	"Leave the transaction, and me, with a ^ inside it."
	[ Error signal: 'the ledger is busy' ]
		on: Error
		do: [ :busy | Transaction atomic: [
			aLedger at: 1 put: #noted.
			^ #postponed ] ]
]

{ #category : #examples }
Example51HandlerLeavesItsTransaction >> testCompletingInsideTheTransactionAbandonsItAndAfterItPublishes [
	<conforms: 'E-33.6-51'>
	| ledger var answer var attempts |
	ledger := SharedStorage size: 1 initial: #empty.
	"return: inside the transaction: the value arrives, the write is discarded."
	answer := [ Error signal: 'the ledger is busy' ]
		on: Error
		do: [ :busy | Transaction atomic: [
			ledger at: 1 put: #noted.
			busy return: #postponed ] ].
	self assert: #postponed equals: answer.
	self assert: #empty equals: (ledger at: 1).
	"return: after the transaction: the write is published."
	answer := [ Error signal: 'the ledger is busy' ]
		on: Error
		do: [ :busy |
			Transaction atomic: [ ledger at: 1 put: #noted ].
			busy return: #postponed ].
	self assert: #postponed equals: answer.
	self assert: #noted equals: (ledger at: 1).
	"retry inside the transaction: the protected block runs again, without the write."
	ledger at: 1 put: #empty.
	attempts := 0.
	answer := [
		attempts := attempts + 1.
		attempts = 1 ifTrue: [ Error signal: 'the ledger is busy' ].
		ledger at: 1 ]
			on: Error
			do: [ :busy | Transaction atomic: [
				ledger at: 1 put: #noted.
				busy retry ] ].
	self assert: 2 equals: attempts.
	self assert: #empty equals: answer.
	self assert: #empty equals: (ledger at: 1).
	"retry after the transaction: the protected block finds the write."
	attempts := 0.
	answer := [
		attempts := attempts + 1.
		attempts = 1 ifTrue: [ Error signal: 'the ledger is busy' ].
		ledger at: 1 ]
			on: Error
			do: [ :busy |
				Transaction atomic: [ ledger at: 1 put: #noted ].
				busy retry ].
	self assert: 2 equals: attempts.
	self assert: #noted equals: answer.
	self assert: #noted equals: (ledger at: 1)
]

{ #category : #examples }
Example51HandlerLeavesItsTransaction >> testAReturnOutOfTheBlockCommits [
	"The contrast: a ^ exits the transaction normally (§18.4), and its value may be computed there."
	| ledger |
	ledger := SharedStorage size: 1 initial: #empty.
	self assert: #postponed equals: (Example51HandlerLeavesItsTransaction noteAndReturnFrom: ledger).
	self assert: #noted equals: (ledger at: 1).
	self
		assert: #noted
		equals: ([ Error signal: 'the ledger is busy' ]
			on: Error
			do: [ :busy | busy return: (Transaction atomic: [ ledger at: 1 ]) ])
]
