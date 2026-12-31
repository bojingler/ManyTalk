"Example 38 of spec §33.6: a failure whose reconstructed exception retains a process-owned reference
while the failure summary of its lapsed offer withholds it (§19.12.3).

	[ self post: 30 to: ledger ]
		on: ExampleUncoveredPosting
		do: [ :failure |
			failure ledger at: #balance put: (failure ledger at: #balance) + failure missing.
			monitor report: failure lapsedOffer ]

One failure is described twice. The handler belongs to the process that owns the ledger, so the exception
that it gets has the ledger itself. The offer is for every process, and so is the summary in it: it says
which exception it was, its text and how much was missing, and that a ledger was withheld. The offer goes
to another process; the failure does not, for it has the ledger. See
docs/understand/programming-model/38-withheld-ledger.md."
Class {
	#name : #Example38WithheldLedger,
	#superclass : #TestCase,
	#category : 'Examples-ProgrammingModel'
}

{ #category : #examples }
Example38WithheldLedger >> post: anAmount to: aLedger [
	"Take anAmount from aLedger in a transaction, which offers to post what there is."
	^ Transaction atomic: [
		[ | balance |
		balance := aLedger at: #balance.
		aLedger at: #balance put: balance - anAmount.
		balance < anAmount ifTrue: [
			ExampleUncoveredPosting signalIn: aLedger missing: anAmount - balance ].
		anAmount ]
			withRestart: #postAvailable
			offering: #()
			report: 'Post what the ledger has'
			do: [ aLedger at: #balance put: 0 ] ]
]

{ #category : #examples }
Example38WithheldLedger class >> report: anOffer [
	"What a process that has nothing but the offer can say of it."
	| summary |
	summary := anOffer summary.
	^ summary messageText , ': ' , (summary fieldAt: #missing ifAbsent: [ nil ]) printString
		, ' missing, withheld: ' , summary withheld first
		, ', on offer: ' , (anOffer restarts at: 1) reportText
]

{ #category : #examples }
Example38WithheldLedger >> testTheHandlerGetsTheLedgerAndTheSummaryDoesNot [
	<conforms: 'E-33.6-38'>
	| ledger failure offer |
	ledger := Dictionary new.
	ledger at: #balance put: 20.
	failure := [ self post: 30 to: ledger ]
		on: ExampleUncoveredPosting
		do: [ :caught | caught return: caught ].
	self assert: failure ledger == ledger.
	self assert: 10 equals: failure missing.
	self assert: 20 equals: (ledger at: #balance).
	offer := failure lapsedOffer.
	self assert: offer summary exceptionClass == ExampleUncoveredPosting.
	self assert: nil equals: (offer summary fieldAt: #ledger ifAbsent: [ #none ]).
	self assert: #(#ledger) asArray equals: offer summary withheld asArray.
	self
		assert: 'insufficient funds: 10 missing, withheld: ledger, on offer: Post what the ledger has'
		equals: [ Example38WithheldLedger report: offer ] future value.
	self should: [ [ failure messageText ] future value ] raise: BoundaryViolation
]
