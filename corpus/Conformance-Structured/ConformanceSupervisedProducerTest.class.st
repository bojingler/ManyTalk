"The rows of §34.3 on a supervised producer of a transfer result (§19.12.12, 'Transfer-result producers';
ADR-041 K): whose receiver it takes (F-34.3-743), what awaitOutcomeOrOffer tells of an endpoint
(F-34.3-744), an offer at the wait of claim (F-34.3-745), and the abandonment of the endpoint before an
answer (F-34.3-746), after one (F-34.3-747) and before the offer point (F-34.3-748). The callbacks of a
transfer collection are ConformanceTransferOfferTest's.

ask:in: is the usual body of a producer: a failure where #useItem builds a unit from the answer's data.
Its log says #asked before the signal, #unwound when the protected block is left, and #ran when the
restart runs."
Class {
	#name : #ConformanceSupervisedProducerTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #producers }
ConformanceSupervisedProducerTest class >> ask: aString in: aLog [
	"See the class comment. The process takes the name aString."
	^ self ask: aString in: aLog thenWaitFor: nil
]

{ #category : #producers }
ConformanceSupervisedProducerTest class >> ask: aString in: aLog thenWaitFor: aFlagOrNil [
	"The same; the restart waits for aFlagOrNil before it builds."
	Processor activeProcess name: aString.
	^ [ [ self logEntry: #asked in: aLog.
			Error signal: 'no item' ]
		ensure: [ self logEntry: #unwound in: aLog ] ]
			withRestart: #useItem
			offering: { #item -> #completedValue }
			do: [ :item |
				self logEntry: #ran in: aLog.
				aFlagOrNil isNil ifFalse: [ self waitForFlag: aFlagOrNil ].
				TransferResult build: [ Array with: item ] ]
]

{ #category : #producers }
ConformanceSupervisedProducerTest class >> cleanUpAsking: aFlag in: aLog [
	"A producer that asks inside a cleanup block, once aFlag is set."
	^ [ TransferResult build: [ Array with: 1 ] ]
		ensure: [
			self logEntry: #cleaning in: aLog.
			self waitForFlag: aFlag.
			self ask: 'cleaning748' in: aLog ]
]

{ #category : #producers }
ConformanceSupervisedProducerTest class >> endWithAnOfferPendingIn: aLog receiver: aCell [
	"The body of a supervising process that ends while its producer waits for an answer."
	| receiver |
	receiver := TransferReceiver new.
	aCell at: 1 put: receiver.
	[ ConformanceSupervisedProducerTest ask: 'left746' in: aLog ] futureTransferTo: receiver under: CapturePlan supervised.
	^ (receiver awaitOutcomeOrOffer isKindOf: LiveOffer) ifTrue: [ #offered ] ifFalse: [ #settled ]
]

{ #category : #fixtures }
ConformanceSupervisedProducerTest >> producer: aString for: aReceiver in: aLog [
	"The observation of a supervised producer that asks."
	^ (Task
		execute: [ ConformanceSupervisedProducerTest ask: aString in: aLog ]
		transferTo: aReceiver
		under: CapturePlan supervised) observation
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testTheReceiverIsTheCreatorsOwn [
	<conforms: 'F-34.3-743'>
	"§19.12.12: 'A supervised creation that designates any other receiving domain is rejected before creation
	acceptance'; 'An endpoint bound to an actor ownership domain is not eligible, including when the creator
	is a turn of that actor'. No child runs, and the endpoint stays free for a producer."
	| cell release log before control own |
	cell := SharedStorage size: 1 initial: nil.
	release := self newFlag.
	log := self newLog.
	[ cell at: 1 put: TransferReceiver new.
	  ConformanceStructuredCase waitForFlag: release ] future.
	self waitUntil: [ (cell at: 1) notNil ].
	before := self ledgerFootprint.
	{ [ [ ConformanceSupervisedProducerTest ask: 'refused743' in: log ]
			futureTransferTo: (cell at: 1)
			under: CapturePlan supervised ].
	  [ self producer: 'refused743' for: (cell at: 1) in: log ] } do: [ :each |
		self assert: #InvalidArgument equals: (ConformanceStructuredCase faultOf: each) ].
	self assert: (cell at: 1) isPending.
	self assert: (self childrenOf: before) equals: (self childrenOf: self ledgerFootprint).
	release at: 1 put: 1.
	control := Actor spawn: ConformanceStructuredActor with: (ActorSpec build: [ :spec |
		spec name: 'offers743'; arguments: log ]).
	self assert: #InvalidArgument equals: (control reference request: #superviseAProducer) value.
	control close.
	self assert: (self entriesOf: log) isEmpty.
	own := TransferReceiver new.
	self producer: 'accepted743' for: own in: log.
	own awaitOutcomeOrOffer answer: #useItem with: 5.
	self assert: 5 equals: own claim first
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAReadyEndpointIsReportedWithoutItsResult [
	<conforms: 'F-34.3-744'>
	"§19.12.12: 'Ready | That the result is in escrow. No result, root, or reference into the unit'; 'It does
	not claim, expose escrowed contents, change the endpoint state'. Asked twice, then claimed."
	| receiver before |
	receiver := TransferReceiver new.
	before := self ledgerFootprint.
	[ TransferResult build: [ Array with: 7 ] ] futureTransferTo: receiver under: CapturePlan supervised.
	2 timesRepeat: [
		| outcome |
		outcome := receiver awaitOutcomeOrOffer.
		self assert: outcome isReady.
		self assert: outcome failureDescription isNil.
		self assert: outcome cancellationDescription isNil.
		self assert: #ready equals: [ outcome state ] future value.
		self assert: receiver isReady.
		self assert: (self readyEndpointsOf: before) + 1 equals: (self readyEndpointsOf: self ledgerFootprint) ].
	self assert: 7 equals: receiver claim first.
	self assert: receiver awaitOutcomeOrOffer isClaimed
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAFailedProducerIsReportedWithItsLapsedOffer [
	"§19.12.12: 'Failed | The safe failure description, with its lapsed offer if the producer made one'.
	Nothing is signalled."
	| log receiver outcome |
	log := self newLog.
	receiver := TransferReceiver new.
	self producer: 'declined744' for: receiver in: log.
	receiver awaitOutcomeOrOffer decline.
	outcome := receiver awaitOutcomeOrOffer.
	self assert: outcome isFailed.
	self assert: 'no item' equals: outcome failureDescription messageText.
	self assert: #declined equals: outcome failureDescription lapsedOffer disposition
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testACancelledProducerIsReportedWithItsDescription [
	"§19.12.12: 'Cancelled | The safe cancellation description'. Nothing is signalled."
	| receiver task outcome |
	receiver := TransferReceiver new.
	task := Task
		execute: [ ConformanceStructuredCase spinUntilCancelled ]
		transferTo: receiver
		under: CapturePlan supervised.
	task cancel.
	outcome := receiver awaitOutcomeOrOffer.
	self assert: outcome isCancelled.
	self assert: (outcome cancellationDescription isKindOf: CancellationDescription)
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testOnlyTheRecipientOfASupervisedProducerWaitsForItsOffers [
	"§19.12.12, §8.11.8: another process that holds the receiver gets OwnershipError before anything is
	observed, and so does everyone, the recipient too, where the producer has no offer channel. The answer
	does not depend on when they ask: pending, ready and claimed alike."
	#(true false) do: [ :supervised |
		| receiver release asked |
		receiver := TransferReceiver new.
		release := self newFlag.
		[ ConformanceStructuredCase waitForFlag: release.
		  TransferResult build: [ Array with: 1 ] ]
			futureTransferTo: receiver
			under: (supervised ifTrue: [ CapturePlan supervised ] ifFalse: [ #() asCapturePlan ]).
		asked := [
			self
				assert: #OwnershipError
				equals: [ ConformanceStructuredCase faultOf: [ receiver awaitOutcomeOrOffer ] ] future value.
			supervised ifFalse: [
				self
					assert: #OwnershipError
					equals: (ConformanceStructuredCase faultOf: [ receiver awaitOutcomeOrOffer ]) ] ].
		asked value.
		self assert: receiver isPending.
		release at: 1 put: 1.
		self waitUntil: [ receiver isReady ].
		asked value.
		self assert: 1 equals: receiver claim first.
		asked value ]
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAnOfferIsDeliveredAtTheWaitOfClaim [
	<conforms: 'F-34.3-745'>
	"§19.12.12: 'The wait of claim on a Pending endpoint' is a delivery point; 'A producer in an offer wait
	has not completed. Its endpoint remains Pending, nothing has entered escrow'. It stays pending after the
	answer until the producer has built its unit."
	| log receiver release before asked root |
	log := self newLog.
	release := self newFlag.
	receiver := TransferReceiver new.
	before := self ledgerFootprint.
	asked := [
		self assert: receiver isPending.
		self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self ledgerFootprint) ].
	[ ConformanceSupervisedProducerTest ask: 'asking745' in: log thenWaitFor: release ]
		futureTransferTo: receiver
		under: CapturePlan supervised.
	root := [ receiver claim ]
		on: RestartOffered
		do: [ :offer |
			asked value.
			self assert: #(#asked) asArray equals: (self entriesOf: log).
			offer offer answer: #useItem with: 20.
			self waitUntil: [ (self entriesOf: log) includes: #ran ].
			asked value.
			release at: 1 put: 1.
			offer resume: nil ].
	self assert: 20 equals: root first.
	self assert: receiver isClaimed.
	self assert: #(#asked #unwound #ran) asArray equals: (self entriesOf: log)
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAbandonmentWithdrawsTheOffer [
	<conforms: 'F-34.3-746'>
	"§19.12.12: 'If abandonment is accepted first, the offer is withdrawn in that event. A later answer or
	decline signals the offer-state error, or has no effect when it is given through the offer condition';
	'After abandonment, awaitOutcomeOrOffer returns Abandoned and delivers no offer.' With the offer as
	data, and through the condition, where the claim then says that the endpoint is abandoned."
	{ [ :receiver |
			| step |
			step := receiver awaitOutcomeOrOffer.
			receiver abandon.
			{ [ step answer: #useItem with: 1 ]. [ step decline ] } do: [ :each |
				self assert: #OfferStateError equals: (ConformanceStructuredCase faultOf: each) ] ].
	  [ :receiver |
			| handled |
			handled := OrderedCollection new.
			self
				should: [
					[ receiver claim ]
						on: RestartOffered
						do: [ :offer |
							handled add: offer.
							receiver abandon.
							offer answer: #useItem with: 1 ] ]
				raise: TransferAbandoned.
			self assert: 1 equals: handled size ] } do: [ :each |
		| before log receiver producer |
		before := self ledgerFootprint.
		log := self newLog.
		receiver := TransferReceiver new.
		producer := self producer: 'withdrawn746' for: receiver in: log.
		each value: receiver.
		self assert: receiver awaitOutcomeOrOffer isAbandoned.
		self assert: producer awaitOutcome isCancelled.
		self assert: #(#asked #unwound) asArray equals: (self entriesOf: log).
		self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint) ]
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testTheEndOfTheSupervisingProcessWithdrawsTheOffer [
	"§19.12.12: 'termination of the receiving process abandons the endpoint (§4.20.4). It closes the offer
	channel and withdraws a pending offer in the same way.'"
	| before log cell |
	before := self ledgerFootprint.
	log := self newLog.
	cell := SharedStorage size: 1 initial: nil.
	self
		assert: #offered
		equals: [ ConformanceSupervisedProducerTest endWithAnOfferPendingIn: log receiver: cell ] future value.
	self assert: (cell at: 1) isAbandoned.
	self waitUntil: [ (self childrenOf: before) = (self childrenOf: self ledgerFootprint) ].
	self assert: #(#asked #unwound) asArray equals: (self entriesOf: log).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: self ledgerFootprint)
]

{ #category : #fixtures }
ConformanceSupervisedProducerTest >> abandon: aReceiver of: aProducer while: aSymbol in: aLog [
	"Answer the offer of aProducer, then abandon aReceiver: #running, while the restart waits, or
	#publishing, while the producer publishes its result."
	| script |
	aSymbol == #running ifTrue: [
		aReceiver awaitOutcomeOrOffer answer: #useItem with: 1.
		self waitUntil: [ (self entriesOf: aLog) includes: #ran ].
		^ aReceiver abandon ].
	script := ScheduleScript named: #abandonAfterTheAnswer.
	script checkpoint: #escrowPublishBeforeAcceptance for: 'answered747'.
	script checkpoint: #abandonRequested.
	script order: #abandonRequested before: #escrowPublishBeforeAcceptance.
	self runSchedule: script during: [
		aReceiver awaitOutcomeOrOffer answer: #useItem with: 1.
		Checkpoint await: #escrowPublishBeforeAcceptance.
		aReceiver abandon.
		Checkpoint reach: #abandonRequested.
		self settle: aProducer ]
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAnAnswerBeforeTheAbandonmentTakesEffect [
	<conforms: 'F-34.3-747'>
	"§19.12.12: 'If the answer is accepted first, the offer is answered and the producer resumes. A later
	abandonment finds no pending offer. It requests cancellation of the running producer, and a result that
	the producer still publishes goes to managed discard'. The first producer is cancelled in its restart;
	the second has built its unit and publishes it."
	#(#running #publishing) do: [ :each |
		| before log flag receiver producer discarded |
		before := self ledgerFootprint.
		log := self newLog.
		flag := each == #running ifTrue: [ self newFlag ] ifFalse: [ nil ].
		receiver := TransferReceiver new.
		producer := (Task
			execute: [ ConformanceSupervisedProducerTest ask: 'answered747' in: log thenWaitFor: flag ]
			transferTo: receiver
			under: CapturePlan supervised) observation.
		self abandon: receiver of: producer while: each in: log.
		self assert: receiver awaitOutcomeOrOffer isAbandoned.
		self assert: (each == #running ifTrue: [ #cancelled ] ifFalse: [ #succeeded ]) equals: producer awaitOutcome variant.
		self assert: #(#asked #unwound #ran) asArray equals: (self entriesOf: log).
		discarded := each == #running ifTrue: [ 0 ] ifFalse: [ 1 ].
		self assert: (self discardedUnitsOf: before) + discarded equals: (self discardedUnitsOf: self ledgerFootprint).
		self assert: (self endpointsOf: before) equals: (self endpointsOf: self ledgerFootprint) ]
]

{ #category : #fixtures }
ConformanceSupervisedProducerTest class >> endWithAProducerArrivingIn: aLog observation: aCell [
	"The body of a supervising process that ends while its producer is held at its offer point."
	aCell at: 1 put: (Task
		execute: [ ConformanceSupervisedProducerTest ask: 'late' in: aLog ]
		transferTo: TransferReceiver new
		under: CapturePlan supervised) observation.
	ConformanceOfferWakeTest waitUntil: 'late' waitsOn: #checkpoint
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAProducerThatArrivesAfterTheAbandonmentIsCancelled [
	"§19.12.12: the abandonment 'closes the offer channel and requests cancellation of the producer in one
	event'. A producer that has arrived at its offer point and not yet looked at its channel sees both or
	neither: it ends as cancelled, as one that waited does. After an explicit abandonment and after the end
	of the receiving process. The script never releases the hold; the request ends it."
	#(#abandoned #ended) do: [ :each |
		| log cell script |
		log := self newLog.
		cell := SharedStorage size: 1 initial: nil.
		script := ScheduleScript named: #lateProducer.
		script checkpoint: #offerPoint for: 'late'.
		script checkpoint: #afterTheEnd.
		script order: #afterTheEnd before: #offerPoint.
		self runSchedule: script during: [
			each == #abandoned
				ifTrue: [
					| receiver |
					receiver := TransferReceiver new.
					cell at: 1 put: (self producer: 'late' for: receiver in: log).
					self waitUntil: [ self isProcessNamed: 'late' waitingOn: #checkpoint ].
					receiver abandon ]
				ifFalse: [
					[ ConformanceSupervisedProducerTest endWithAProducerArrivingIn: log observation: cell ]
						future value ].
			self assert: (cell at: 1) awaitOutcome isCancelled.
			Checkpoint reach: #afterTheEnd ].
		self assert: #(#asked #unwound) asArray equals: (self entriesOf: log) ]
]

{ #category : #tests }
ConformanceSupervisedProducerTest >> testAfterTheAbandonmentNoOfferIsMade [
	<conforms: 'F-34.3-748'>
	"§19.12.12: 'a later offer point of the producer lapses at once (§19.12.10)'. The producer is inside a
	cleanup block, which defers the cancellation, when its endpoint is abandoned; it asks afterwards, and
	settles although nobody answers."
	| before log flag receiver producer |
	before := self ledgerFootprint.
	log := self newLog.
	flag := self newFlag.
	receiver := TransferReceiver new.
	producer := (Task
		execute: [ ConformanceSupervisedProducerTest cleanUpAsking: flag in: log ]
		transferTo: receiver
		under: CapturePlan supervised) observation.
	self waitUntil: [ (self entriesOf: log) includes: #cleaning ].
	receiver abandon.
	flag at: 1 put: 1.
	self assert: producer awaitOutcome isFailed.
	self assert: 'no item' equals: producer awaitOutcome failureDescription messageText.
	self assert: #unanswered equals: producer awaitOutcome failureDescription lapsedOffer disposition.
	self assert: receiver awaitOutcomeOrOffer isAbandoned.
	self assert: #(#cleaning #asked #unwound) asArray equals: (self entriesOf: log).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: self ledgerFootprint)
]
