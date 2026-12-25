"The row F-34.3-701 (§19.12.3, 'Withholding and fallback affect the summary only'; ADR-041 H.2): an offer
whose failure summary is the fallback, a summary without any field. The restarts are listed and can be
chosen as with any other, and the failure is delivered as if there were no summary. One method for each way
in which a failure gets to whoever chooses: out of a transaction, out of a process, while the child waits,
and inside the failure of an operation, where the descriptions are made again.

ask:with: is the body that fails, with #use and #skip on offer. Its reason says why the summary is the
fallback: #withheldField, the failure holds shared storage for which its schema has no alternative;
#noSchema, the class of the failure has no schema; #tooLarge, the failure fits into the limits of a
description and leaves too little of them for a summary beside it (64000 nodes and a read-only sequence of
1024 elements, of 65536; the sequence counts again in the summary)."
Class {
	#name : #ConformanceFallbackOfferTest,
	#superclass : #TestCase,
	#category : 'Conformance-Schemas'
}

{ #category : #fixtures }
ConformanceFallbackOfferTest class >> failure: aReason with: aCell [
	"See the class comment."
	aReason == #noSchema ifTrue: [ ^ ConformanceSchemaless new ].
	^ aReason == #tooLarge
		ifTrue: [ ConformancePayloadFailure new
			setPayload: (aCell at: 1)
				reference: nil
				items: (Array new: 1024 withAll: 1) asReadOnlyCopy;
			yourself ]
		ifFalse: [ ConformancePayloadFailure new setPayload: 1 -> 'two' reference: aCell items: #(3 4); yourself ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest class >> ask: aReason with: aCell [
	"See the class comment. Class-side, so that a child need not capture the test case."
	^ [ [ (self failure: aReason with: aCell) signal: 'whole'. #wentOn ]
		withRestart: #use
		offering: { #given -> #completedValue }
		report: 'Use another'
		do: [ :given | given ] ]
			withRestart: #skip offering: #() do: [ #skipped ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest class >> buildOrAsk: aReason with: aCell [
	"The same for the producer of a transfer result."
	^ [ (self failure: aReason with: aCell) signal: 'whole' ]
		withRestart: #use
		offering: { #given -> #completedValue }
		do: [ :given | TransferResult build: [ Array with: given ] ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest >> reasonsDo: aBlock [
	"Each reason with a cell: what the failure holds for #withheldField, and what has the large value for
	#tooLarge, which is made once."
	#(#withheldField #noSchema) do: [ :reason | aBlock value: reason value: (SharedStorage size: 1 initial: 7) ].
	aBlock value: #tooLarge value: (SharedStorage size: 1 initial: (ConformanceValueSizeTest chain: 32000))
]

{ #category : #fixtures }
ConformanceFallbackOfferTest >> run: aBlock in: way answering: aPlanOrNil receiver: receiver [
	"Evaluate receiver, whose argument runs aBlock in a transaction, a closed child or a future, governed by
	the plan if there is one. The receiver of a child's failure is in the transaction around the child."
	way == #child ifTrue: [
		^ Transaction atomic: [
			receiver value: [
				aPlanOrNil isNil
					ifTrue: [ Transaction atomicNested: aBlock ]
					ifFalse: [ Transaction atomicNested: aBlock answering: aPlanOrNil ] ] ] ].
	way == #future ifTrue: [
		^ receiver value: [
			(aPlanOrNil isNil ifTrue: [ aBlock future ] ifFalse: [ aBlock futureAnswering: aPlanOrNil ]) value ] ].
	^ receiver value: [
		aPlanOrNil isNil
			ifTrue: [ Transaction atomic: aBlock ]
			ifFalse: [ Transaction atomic: aBlock answering: aPlanOrNil ] ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest >> failureOf: aBlock [
	^ aBlock on: Exception do: [ :e | e return: e ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest >> assert: anOfferDescription listsBeside: aReason [
	"The summary has no field, for aReason, and both restarts are there with all that was said of them."
	| summary restarts |
	summary := anOfferDescription summary.
	self assert: summary isFallback.
	self assert: aReason equals: summary reason.
	self assert: summary fields isNil.
	self assert: 'whole' equals: summary messageText.
	restarts := anOfferDescription restarts.
	self assert: #(#use #skip) asArray equals: (restarts collect: [ :each | each name ]) asArray.
	self assert: 'Use another' equals: (restarts at: 1) reportText.
	self assert: #(#(given completedValue)) equals: (restarts at: 1) parameters.
	self deny: anOfferDescription isTruncated
]

{ #category : #fixtures }
ConformanceFallbackOfferTest >> assert: aFailure isWhole: aReason with: aCell [
	"aFailure is the typed reconstruction with every field. A class without a schema has none."
	aReason == #noSchema ifTrue: [ ^ self assert: aFailure isDescriptive ].
	self assert: ConformancePayloadFailure equals: aFailure class.
	self assert: 'whole' equals: aFailure messageText.
	aReason == #tooLarge
		ifTrue: [
			self assert: aFailure payload == (aCell at: 1).
			self assert: aFailure reference isNil.
			self assert: 1024 equals: aFailure items size ]
		ifFalse: [
			self assert: 1 -> 'two' equals: aFailure payload.
			self assert: aFailure reference == aCell.
			self assert: #(3 4) asArray equals: aFailure items asArray ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest >> leaving: way [
	"The failure leaves way with its lapsed offer. Either restart is chosen for the operation executed
	again, by a plan made from the offer (§19.12.11), and by one made beforehand (§19.12.6)."
	self reasonsDo: [ :reason :cell |
		| body failure offer |
		body := [ ConformanceFallbackOfferTest ask: reason with: cell ].
		failure := self run: body in: way answering: nil receiver: [ :run | self failureOf: run ].
		offer := failure lapsedOffer.
		self assert: offer listsBeside: reason.
		self assert: failure isWhole: reason with: cell.
		{ (offer planChoosing: #use with: { 5 }) -> 5.
			(offer planChoosing: #skip) -> #skipped.
			(AnswerPlan on: Error choose: #use with: { 6 }) -> 6 } do: [ :expected |
				self
					assert: expected value
					equals: (self run: body in: way answering: expected key receiver: [ :run | run value ]) ] ]
]

{ #category : #tests }
ConformanceFallbackOfferTest >> testAFailureThatLeavesATransaction [
	<conforms: 'F-34.3-701'>
	#(#transaction #child) do: [ :way | self leaving: way ]
]

{ #category : #tests }
ConformanceFallbackOfferTest >> testAFailureThatLeavesAProcess [
	<conforms: 'F-34.3-701'>
	self leaving: #future
]

{ #category : #tests }
ConformanceFallbackOfferTest >> testAnOfferOfAWaitingChild [
	<conforms: 'F-34.3-701'>
	"§19.12.8: 'A withheld field or a fallback summary does not prevent posting'. The answer reaches the
	restart. A declined offer lapses, and the failure that comes with it is complete."
	self reasonsDo: [ :reason :cell |
		| ask var child var offer failure |
		ask := [ [ ConformanceFallbackOfferTest ask: reason with: cell ] futureSupervised ].
		{ [ :live | live answer: #use with: 5 ] -> 5. [ :live | live answer: #skip ] -> #skipped } do: [ :expected |
			child := ask value.
			offer := child awaitOutcomeOrOffer.
			self assert: offer description listsBeside: reason.
			self assert: child isPending.
			expected key value: offer.
			self assert: expected value equals: child value ].
		child := ask value.
		offer := child awaitOutcomeOrOffer.
		offer decline.
		failure := self failureOf: [ child value ].
		self assert: failure isWhole: reason with: cell.
		self assert: failure lapsedOffer listsBeside: reason.
		self assert: #declined equals: failure lapsedOffer disposition.
		self assert: (failure lapsedOffer isSameOfferAs: offer description).
		self
			assert: 6
			equals: ([ ConformanceFallbackOfferTest ask: reason with: cell ]
				futureAnswering: (failure lapsedOffer planChoosing: #use with: { 6 })) value ]
]

{ #category : #tests }
ConformanceFallbackOfferTest >> testAnOfferAtTheWaitOfEveryFacility [
	<conforms: 'F-34.3-701'>
	"§19.12.12: the condition that each wait signals has the same description."
	self reasonsDo: [ :reason :cell |
		| var seen answered var receiver |
		seen := 0.
		answered := [ :wait |
			wait
				on: RestartOffered
				do: [ :offer |
					self assert: offer description listsBeside: reason.
					seen := seen + 1.
					offer answer: #use with: 5 ] ].
		self assert: 5 equals: (answered value: [
			(Task executeSupervised: [ ConformanceFallbackOfferTest ask: reason with: cell ]) value ]).
		self assert: 5 equals: (TaskScope run: [ :scope | | result |
			result := scope forkSupervised: [ ConformanceFallbackOfferTest ask: reason with: cell ].
			answered value: [ scope join ].
			result value ]).
		self assert: #(1 5) asArray equals: (answered value: [
			#(1 2) parallelCollectSupervised: [ :i |
				i = 1 ifTrue: [ i ] ifFalse: [ ConformanceFallbackOfferTest ask: reason with: cell ] ] ]) asArray.
		self assert: 3 equals: seen.
		receiver := TransferReceiver new.
		[ ConformanceFallbackOfferTest buildOrAsk: reason with: cell ]
			futureTransferTo: receiver
			under: CapturePlan supervised.
		self assert: 5 equals: ([ receiver claim ]
			on: RestartOffered
			do: [ :offer |
				self assert: reason equals: offer description summary reason.
				self assert: (offer description includes: #use).
				offer answer: #use with: 5 ]) first.
		receiver := TransferReceiver new.
		[ ConformanceFallbackOfferTest buildOrAsk: reason with: cell ]
			futureTransferTo: receiver
			under: CapturePlan supervised.
		receiver awaitOutcomeOrOffer decline.
		self assert: (self failureOf: [ receiver claim ]) isWhole: reason with: cell ]
]

{ #category : #fixtures }
ConformanceFallbackOfferTest class >> collect: aReason with: aCell [
	"A collection whose second callback fails."
	^ #(1 2) parallelCollect: [ :i |
		i = 1 ifTrue: [ i ] ifFalse: [ ConformanceFallbackOfferTest ask: aReason with: aCell ] ]
]

{ #category : #tests }
ConformanceFallbackOfferTest >> testAFailureInsideTheFailureOfAnOperation [
	<conforms: 'F-34.3-701'>
	"The failure of a callback is a description in the failure of the collection (§11.6), and another one,
	made of it, where that failure leaves a process or a transaction (§19.11.9)."
	self reasonsDo: [ :reason :cell |
		| plain left outcome |
		plain := (self failureOf: [ ConformanceFallbackOfferTest collect: reason with: cell ]) failures first.
		left := (self failureOf: [
			Transaction atomic: [ ConformanceFallbackOfferTest collect: reason with: cell ] ]) description causes first.
		outcome := [ ConformanceFallbackOfferTest collect: reason with: cell ] future awaitOutcome.
		{ plain. left. outcome failureDescription causes first } do: [ :description |
			| offer |
			offer := description lapsedOffer.
			self assert: offer listsBeside: reason.
			self assert: 2 equals: offer position.
			reason == #noSchema
				ifTrue: [ self assert: description isDescriptive ]
				ifFalse: [ self assert: description reconstruct isWhole: reason with: cell ].
			self
				assert: #(1 5) asArray
				equals: (#(1 2)
					parallelCollect: [ :i |
						i = 1 ifTrue: [ i ] ifFalse: [ ConformanceFallbackOfferTest ask: reason with: cell ] ]
					answering: (offer planChoosing: #use with: { 5 })) asArray ] ]
]

{ #category : #tests }
ConformanceFallbackOfferTest >> testTheResumeOfTheSignal [
	<conforms: 'F-34.3-701'>
	"§19.12.2: #resume is declared by the schema and not established by a block. It is offered, and its value
	arrives at the signal, whatever became of the summary."
	| cell body child offer |
	cell := SharedStorage size: 1 initial: 7.
	body := [ (ConformanceOfferedCondition holding: cell) signal: 'whole' ].
	child := body futureSupervised.
	offer := child awaitOutcomeOrOffer.
	self assert: #withheldField equals: offer description summary reason.
	self assert: (offer description includes: #resume).
	offer answer: #resume with: 5.
	self assert: 5 equals: child value.
	#(#transaction #child #future) do: [ :way | | failure |
		failure := self run: body in: way answering: nil receiver: [ :run | self failureOf: run ].
		self assert: failure lapsedOffer summary isFallback.
		self assert: ConformanceOfferedCondition equals: failure class.
		self assert: failure holder == cell.
		self
			assert: 6
			equals: (self
				run: body
				in: way
				answering: (failure lapsedOffer planChoosing: #resume with: { 6 })
				receiver: [ :run | run value ]) ]
]
