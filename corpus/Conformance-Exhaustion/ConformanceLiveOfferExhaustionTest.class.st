"A live restart offer that cannot be made (§19.12.15, §27.6.4; ADR-041 I.2): its description is built and
its record reserved before the offer is posted, so a shortage there leaves nothing half posted. The offer
lapses, the supervising process gets the failure, and the failure says that an offer was omitted. A later
offer of the same child is made as ever.

Each test runs under RuntimeFaultInjection failAt:class:operation:nth:during: with the operation
#offerPost, and skips without the cargo feature fault-injection."
Class {
	#name : #ConformanceLiveOfferExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #running }
ConformanceLiveOfferExhaustionTest >> setUp [
	"The tests compare the counts of the whole image (SystemAtRest)."
	super setUp.
	SystemAtRest awaitFor: self
]

{ #category : #injecting }
ConformanceLiveOfferExhaustionTest >> failThePostingDuring: aBlock [
	"Evaluate aBlock, in whose extent the first posting of an offer fails; it must come to one. Skip the
	test where the image has no fault hook."
	| fired |
	fired := RuntimeFaultInjection
		failAt: #beforeCompoundAcceptance
		class: #reporting
		operation: #offerPost
		nth: 1
		during: aBlock.
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self assert: fired
]

{ #category : #injecting }
ConformanceLiveOfferExhaustionTest >> records [
	"The children, endpoints, leases, scopes, offer channels and offers of the ledger. Its regions are not
	among them: that of an ended child stays until a collection."
	^ #(1 3 11 13 16 17) collect: [ :i | RuntimeDiagnostics ledgerCounts at: i ]
]

{ #category : #tests }
ConformanceLiveOfferExhaustionTest >> testAnOfferThatCannotBePostedLapses [
	"In a child of its own, in one of a scope and in the producer of a transfer result. Nobody is asked,
	and no channel or offer is left."
	| before |
	before := self records.
	self failThePostingDuring: [
		| outcome |
		outcome := [ [ Error signal: 'no entry' ] withRestart: #skip offering: #() do: [ #skipped ] ]
			futureSupervised awaitOutcomeOrOffer.
		self assert: outcome isFailed.
		self assert: 'no entry' equals: outcome failureDescription messageText.
		self assert: outcome failureDescription lapsedOffer isNil.
		self assert: outcome failureDescription isOfferOmitted ].
	self failThePostingDuring: [
		| asked |
		asked := OrderedCollection new.
		self
			should: [
				TaskScope run: [ :scope |
					scope forkSupervised: [
						[ Error signal: 'no entry' ] withRestart: #skip offering: #() do: [ #skipped ] ].
					[ scope join ] on: RestartOffered do: [ :offer | asked add: offer. offer answer: #skip ] ] ]
			raise: ScopeFailure.
		self assert: asked isEmpty ].
	self failThePostingDuring: [
		| receiver outcome |
		receiver := TransferReceiver new.
		[ [ Error signal: 'no entry' ]
			withRestart: #skip
			offering: #()
			do: [ TransferResult build: [ Array new: 1 ] ] ]
				futureTransferTo: receiver
				under: CapturePlan supervised.
		outcome := receiver awaitOutcomeOrOffer.
		self assert: outcome isFailed.
		self assert: outcome failureDescription isOfferOmitted ].
	self assert: before equals: self records
]

{ #category : #tests }
ConformanceLiveOfferExhaustionTest >> testADivisionByZeroWhoseOfferCannotBePostedFails [
	"The #resume of a ZeroDivide is an offer like any other: the child fails and does not wait."
	| before |
	before := self records.
	self failThePostingDuring: [
		| outcome |
		outcome := [ 1 / 0 ] futureSupervised awaitOutcomeOrOffer.
		self assert: outcome isFailed.
		self assert: #ZeroDivide equals: outcome failureDescription className.
		self assert: outcome failureDescription lapsedOffer isNil.
		self assert: outcome failureDescription isOfferOmitted ].
	self assert: before equals: self records
]

{ #category : #tests }
ConformanceLiveOfferExhaustionTest >> testTheNextOfferOfTheSameChildIsPosted [
	"The failure whose offer was omitted unwinds the child. A second signal on the way,
	in a cleanup block, makes an offer of its own, and it is posted."
	self failThePostingDuring: [
		| child offer |
		child := [
			[ [ Error signal: 'first' ] withRestart: #skip offering: #() do: [ #first ] ]
				ensure: [
					[ Error signal: 'second' ] withRestart: #skip offering: #() do: [ #second ] ] ]
						futureSupervised.
		offer := child awaitOutcomeOrOffer.
		self assert: (offer isKindOf: LiveOffer).
		self assert: 'second' equals: offer description summary messageText.
		offer answer: #skip.
		self assert: child awaitOutcome isFailed.
		self assert: 'first' equals: child awaitOutcome failureDescription messageText ]
]
