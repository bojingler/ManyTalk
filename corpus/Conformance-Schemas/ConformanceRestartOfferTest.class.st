"The rows of §34.3 on what a failing process or transaction offers to the outside when nobody answers
(spec §19.12.2 to §19.12.4, §19.12.11, §18.3, §18.5; ADR-041 A to C, H): which restarts the lapsed
offer of the failure lists (F-34.3-641, F-34.3-690, F-34.3-695), that they have ended (F-34.3-650,
F-34.3-696), and what its summary holds of the exception (F-34.3-698 to F-34.3-700, F-34.3-702,
F-34.3-703, F-34.3-705 to F-34.3-707). Each failure leaves a transaction, a closed child of one, or a
future (#transaction, #child, #future). ConformanceFallbackOfferTest has F-34.3-701, that nothing but the
summary suffers from a fallback, and ConformanceRestartExitTest F-34.3-646, that a cancellation makes no
offer."
Class {
	#name : #ConformanceRestartOfferTest,
	#superclass : #TestCase,
	#category : 'Conformance-Schemas'
}

{ #category : #fixtures }
ConformanceRestartOfferTest class >> crossingOf: anObject [
	"#crossed if anObject may go to another process and into a shared binding, or the refusals."
	| refusals cell |
	refusals := OrderedCollection new.
	cell := SharedStorage size: 1 initial: nil.
	[ [ anObject isNil ] future value ] on: Error do: [ :e | refusals add: e class name ].
	[ cell at: 1 put: anObject ] on: Error do: [ :e | refusals add: e class name ].
	^ refusals isEmpty ifTrue: [ #crossed ] ifFalse: [ refusals asArray ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> offering: aBlock [
	"A block that offers #use, with one parameter, around aBlock."
	^ [ aBlock withRestart: #use offering: { #given -> #completedValue } do: [ :given | given ] ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> offering: aBlock in: way [
	"The same for way. The block of a future captures no ordinary block, so it gets a safe callable."
	| body |
	way == #future ifFalse: [ ^ self offering: aBlock ].
	body := aBlock asSafeCallable.
	^ [ [ body value ] withRestart: #use offering: { #given -> #completedValue } do: [ :given | given ] ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> run: aBlock in: way receiver: receiver [
	"Evaluate receiver, whose argument runs aBlock in a transaction, a future, or a closed child; there
	the receiver is in the transaction around the child."
	way == #child ifTrue: [ ^ Transaction atomic: [ receiver value: [ Transaction atomicNested: aBlock ] ] ].
	^ way == #future
		ifTrue: [ receiver value: [ aBlock future value ] ]
		ifFalse: [ receiver value: [ Transaction atomic: aBlock ] ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> failureOf: aBlock in: way [
	"The exception that a handler outside receives when aBlock fails; that aBlock could not run at all is
	another matter."
	| failure |
	failure := self run: aBlock in: way receiver: [ :run | run on: Exception do: [ :e | e return: e ] ].
	self deny: (failure isKindOf: BoundaryViolation).
	^ failure
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> waysDo: aBlock [
	#(#transaction #child #future) do: aBlock
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> namesOffered: aBlock in: way [
	"The names on offer, innermost first, each with whether it is the signal's own; #none without an
	offer."
	| offer |
	offer := (self failureOf: aBlock in: way) lapsedOffer.
	^ offer isNil
		ifTrue: [ #none ]
		ifFalse: [ (offer restarts collect: [ :each | each name -> each isStandard ]) asArray ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> arrivalsAt: aSymbol [
	^ RuntimeDiagnostics checkpointTrace count: [ :each | each == aSymbol ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> has: anObject with: aBlock [
	"Whether aBlock answers true for anObject or something that can be reached from it, by its
	variables and elements."
	| seen todo |
	seen := IdentitySet new.
	todo := OrderedCollection with: anObject.
	[ todo isEmpty ] whileFalse: [ | each |
		each := todo removeFirst.
		(each isNil or: [ (each isKindOf: Behavior) or: [ seen includes: each ] ]) ifFalse: [
			(aBlock value: each) ifTrue: [ ^ true ].
			seen add: each.
			((each isKindOf: Number) or: [ (each isKindOf: String) or: [ each isKindOf: Boolean ] ]) ifFalse: [
				1 to: each class instSize do: [ :i | todo add: (each instVarAt: i) ].
				((each isKindOf: Array) or: [ each isKindOf: LiteralArray ]) ifTrue: [
					each do: [ :element | todo add: element ] ] ] ] ].
	^ false
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testAnOfferDescribesWhatWasEstablished [
	"§19.12.3: names, reports, declarations, innermost first; who offered; how it ended; and an identity
	of its own. A local restart in between is not on offer."
	self waysDo: [ :way | | failure offer first |
		failure := self
			failureOf: [
				[ [ [ Error signal: 'no entry' ]
					withRestart: #use offering: { #given -> #completedValue } report: 'Use another' do: [ :given | given ] ]
					withRestart: #local do: [ nil ] ]
					withRestart: #skip offering: #() do: [ nil ] ]
			in: way.
		offer := failure lapsedOffer.
		self assert: #(#use #skip) asArray equals: (offer restarts collect: [ :each | each name ]).
		first := offer restarts at: 1.
		self assert: 'Use another' equals: first reportText.
		self assert: #(#(given completedValue)) equals: first parameters.
		self assert: 1 equals: first parameterCount.
		self assert: first isOfferable.
		self deny: first isStandard.
		self assert: (offer restarts at: 2) reportText isNil.
		self assert: 0 equals: (offer restarts at: 2) parameterCount.
		self assert: #unanswered equals: offer disposition.
		self assert: offer position isNil.
		self assert: (offer origin isKindOf: Integer).
		self deny: offer isTruncated.
		self deny: failure isOfferOmitted.
		self assert: 'no entry' equals: offer summary messageText.
		self assert: (offer isSameOfferAs: offer).
		self deny: (offer isSameOfferAs: (self failureOf: [ [ Error signal ] withRestart: #skip offering: #() do: [ nil ] ] in: way) lapsedOffer) ]
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testALocalRestartIsNeverOffered [
	<conforms: 'F-34.3-690'>
	"§19.12.2: neither under its name nor in the summary; and without another there is no offer."
	self waysDo: [ :way | | failure |
		self
			assert: { #use -> false }
			equals: (self
				namesOffered: (self class offering: [ [ Error signal ] withRestart: #local do: [ nil ] ] in: way)
				in: way).
		failure := self failureOf: [ [ Error signal: 'plain' ] withRestart: #local do: [ nil ] ] in: way.
		self assert: failure lapsedOffer isNil.
		self deny: failure isOfferOmitted.
		"It hides the outer one of its name, which is on offer again when it has ended (§19.12.3)."
		self assert: #none equals: (self
			namesOffered: (self class offering: [ [ Error signal ] withRestart: #use do: [ :given | given ] ] in: way)
			in: way).
		self assert: { #use -> false } equals: (self
			namesOffered: (self class offering: [
				[ 3 ] withRestart: #use do: [ :given | given ].
				Error signal ] in: way)
			in: way) ]
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testWhenResumeIsOffered [
	"§19.12.2: the restart of the signal comes first, with the kind that the schema names. Whether the
	exception can be resumed its class has said once, as the signal began (§5.5.5): the offer does not ask,
	and a class that computes its answer has the restart like any other."
	self waysDo: [ :way | | offer |
		offer := (self failureOf: [ ConformanceOfferedCondition signal ] in: way) lapsedOffer.
		self assert: 1 equals: offer restarts size.
		self assert: #resume equals: (offer restarts at: 1) name.
		self assert: (offer restarts at: 1) isStandard.
		self assert: #(#(value scalar)) equals: (offer restarts at: 1) parameters.
		self assert: { #resume -> true. #use -> false } equals: (self
			namesOffered: (self class offering: [ ConformanceOfferedCondition signal ] in: way)
			in: way).
		self assert: { #resume -> true } equals: (self namesOffered: [ ConformanceComputedCondition signal ] in: way) ].
	self assert: #(#transaction #child #future) size equals: (self arrivalsAt: #askedIsResumable)
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testTheKernelsResumableExceptionsOfferTheirResume [
	"§19.12.2, §5.5.5: these four answer themselves that their signal can be resumed, so a subclass whose
	schema names a kind offers #resume. Nothing resumes its reconstruction (§18.3): signalled again, that
	one offers what the code around it has established, and no #resume."
	{ ConformanceOfferedWarning. ConformanceOfferedNotification. ConformanceOfferedZeroDivide.
		ConformanceOfferedNotUnderstood } do: [ :type |
		#(#transaction #child) do: [ :way | | failing failure |
			failing := [ :exception | [ exception signal ] on: type do: [ :e | e pass ] ].
			self assert: { #resume -> true } equals: (self namesOffered: [ failing value: type new ] in: way).
			failure := self failureOf: [ failing value: type new ] in: way.
			self assert: type equals: failure class.
			self assert: { #use -> false } equals: (self
				namesOffered: (self class offering: [ failing value: failure ])
				in: way) ] ]
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testAReconstructionCannotBeResumedWhateverItsClassSays [
	"§18.3, §5.5.5: both classes say that they can be resumed, one as a constant. The reconstruction answers
	false, in its signal as outside one, and offers no #resume. Its class is not asked: once for each first
	signal is all."
	{ ConformanceOfferedCondition. ConformanceComputedCondition } do: [ :type |
		self waysDo: [ :way | | failure |
			failure := self failureOf: [ type signal ] in: way.
			self assert: type equals: failure class.
			self deny: failure isResumable.
			self assert: #(false false 0) asArray equals: ([ failure signal ]
				on: type
				do: [ :e | e return: { e isResumable. e hasRestart: #resume. e restarts size } ]).
			self assert: #none equals: (self namesOffered: [ failure signal ] in: #transaction) ] ].
	self assert: 3 equals: (self arrivalsAt: #askedIsResumable)
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testAResumeThatIsNotOfferedHidesTheName [
	<conforms: 'F-34.3-695'>
	"§19.12.3: the signal's own #resume is what a handler reaches by the name, so the one that the
	program has established is not on offer: neither where the schema names no kind for the signal's own,
	nor beside it. The other restarts are. A signal that cannot be resumed has none, and hides nothing."
	{ ConformanceResumableFailure -> #none.
		ConformanceComputedCondition -> { #resume -> true }.
		ConformanceComputedLocalCondition -> #none.
		Error -> { #resume -> false } } do: [ :expected |
		#(#transaction #child) do: [ :way | | type |
			type := expected key.
			self assert: expected value equals: (self
				namesOffered: [ [ type signal ]
					withRestart: #resume offering: { #given -> #scalar } do: [ :given | given ] ]
				in: way) ] ].
	self assert: { #use -> false } equals: (self
		namesOffered: (self class offering: [ [ ConformanceResumableFailure signal ]
			withRestart: #resume offering: { #given -> #scalar } do: [ :given | given ] ])
		in: #transaction).
	"A class that computes its answer, when that is no."
	self assert: { #resume -> false } equals: (self
		namesOffered: [ [ ConformanceComputedCondition signal: 'final' ]
			withRestart: #resume offering: { #given -> #scalar } do: [ :given | given ] ]
		in: #transaction)
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testTheOfferOfASecondSignalAndTheFirstOnesResume [
	<conforms: 'F-34.3-641'>
	"§5.5.5, §19.12.3: a handler for a resumable signal fails. The offer is that of the failure: the first
	signal's #resume is not in it, and the program's #resume is, whether or not the first one could be
	offered itself."
	{ ConformanceOfferedCondition. ConformanceResumableFailure } do: [ :first |
		self waysDo: [ :way |
			self assert: { #resume -> false } equals: (self
				namesOffered: [
					[ [ first signal ] on: first do: [ :e | Error signal: 'second' ] ]
						withRestart: #resume offering: { #given -> #scalar } do: [ :given | given ] ]
				in: way).
			self assert: { #use -> false } equals: (self
				namesOffered: (self class offering: [
					[ first signal ] on: first do: [ :e | Error signal: 'second' ] ] in: way)
				in: way) ] ]
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testAFailureHasTheOfferOfItsLastBoundary [
	"§19.12.11: a failure that crosses another boundary has the offer made there, or none. The earlier
	one does not come along; a restart outside the block is not on offer at its boundary."
	| inner plain offering forwarded |
	inner := self class offering: [ Error signal: 'inner' ].
	plain := self failureOf: [ Transaction atomicNested: inner ] in: #transaction.
	self assert: plain lapsedOffer isNil.
	self deny: plain isOfferOmitted.
	offering := self
		failureOf: [ [ Transaction atomicNested: inner ] withRestart: #outer offering: #() do: [ nil ] ]
		in: #transaction.
	self assert: 1 equals: offering lapsedOffer restarts size.
	self assert: (offering lapsedOffer includes: #outer).
	forwarded := self
		failureOf: [
			[ [ Error signal: 'inner' ] withRestart: #use offering: { #given -> #scalar } do: [ :given | given ] ] future value ]
		in: #future.
	self assert: 'inner' equals: forwarded messageText.
	self assert: forwarded lapsedOffer isNil
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testTheOfferOfADescribedFailureAtALaterBoundary [
	"§18.5, §19.12.11: an exception without a schema leaves a child as a TransactionFailure, and that one
	leaves the transaction. Its offer is the one made at the transaction's boundary, or none. The offer
	made at the child's stays with the description of the exception that failed there."
	| inner child plain offering |
	inner := self class offering: [ ConformanceSchemaless new signal: 'inner' ].
	child := Transaction atomic: [
		[ Transaction atomicNested: inner. nil ] on: TransactionFailure do: [ :e | e return: e ] ].
	plain := self failureOf: [ Transaction atomicNested: inner ] in: #transaction.
	offering := self
		failureOf: [ [ Transaction atomicNested: inner ] withRestart: #outer offering: #() do: [ nil ] ]
		in: #transaction.
	RuntimeDiagnostics collectGarbage.
	self assert: 1 equals: child lapsedOffer restarts size.
	self assert: (child lapsedOffer includes: #use).
	self assert: plain lapsedOffer isNil.
	self deny: plain isOfferOmitted.
	self assert: 1 equals: offering lapsedOffer restarts size.
	self assert: (offering lapsedOffer includes: #outer).
	{ child. plain. offering } do: [ :failure |
		self assert: TransactionFailure equals: failure class.
		self assert: #ConformanceSchemaless equals: failure tag.
		self assert: 'inner' equals: failure description messageText.
		self assert: 1 equals: failure description lapsedOffer restarts size.
		self assert: (failure description lapsedOffer includes: #use) ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> failInACallback [
	"The second callback fails, offers #skip, and carries an object of its own."
	^ #(1 2) parallelCollect: [ :i |
		i = 1 ifTrue: [ i ] ifFalse: [
			[ (ConformanceOfferedFailure ledger: nil owner: Array new witness: nil) signal: 'the second' ]
				withRestart: #skip offering: #() report: 'Leave it out' do: [ nil ] ] ]
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testEachEntryOfAnAggregateHasItsOffer [
	"§19.12.11, §19.12.3: the failure of a callback keeps its offer in the failure of the collection, with
	the place of the callback. So it does where the collection's failure leaves a transaction or a
	process and the descriptions below it are made again (§19.11.9)."
	| plain member left outcome |
	plain := [ self class failInACallback. nil ]
		on: CollectionFailure
		do: [ :e | e return: e failures first ].
	member := Transaction atomic: [ [ ConformanceRestartOfferTest failInACallback. nil ]
		on: CollectionFailure
		do: [ :e | e return: e failures first ] ].
	left := [ Transaction atomic: [ ConformanceRestartOfferTest failInACallback ]. nil ]
		on: TransactionFailure
		do: [ :e | e return: e description causes first ].
	outcome := [ Transaction atomic: [ ConformanceRestartOfferTest failInACallback ] ] future awaitOutcome.
	RuntimeDiagnostics collectGarbage.
	{ plain. member. left } do: [ :description | | offer |
		self assert: 'the second' equals: description messageText.
		offer := description lapsedOffer.
		self assert: 2 equals: offer position.
		self assert: 1 equals: offer restarts size.
		self assert: 'Leave it out' equals: (offer restarts at: 1) reportText.
		self assert: 'the second' equals: offer summary messageText.
		self assert: offer summary exceptionClass == ConformanceOfferedFailure.
		self assert: #(#owner) asArray equals: offer summary withheld asArray.
		self assert: #Array equals: (offer summary fieldAt: #owner ifAbsent: [ nil ]).
		self assert: offer summary causes isEmpty ].
	self assert: outcome isFailed.
	self assert: outcome failureDescription lapsedOffer isNil
]

{ #category : #'tests - what is offered' }
ConformanceRestartOfferTest >> testMoreRestartsThanAnOfferLists [
	"§19.12.3, §19.11.9: the 32 innermost, and the offer says that there were more."
	| var body var offer |
	body := [ Error signal ].
	33 to: 1 by: -1 do: [ :i | | inner name |
		inner := body.
		name := ('r' , i printString) asSymbol.
		body := [ inner withRestart: name offering: #() do: [ nil ] ].
		i = 2 ifTrue: [
			offer := (self failureOf: body in: #transaction) lapsedOffer.
			self assert: 32 equals: offer restarts size.
			self deny: offer isTruncated ] ].
	offer := (self failureOf: body in: #transaction) lapsedOffer.
	self assert: 32 equals: offer restarts size.
	self assert: offer isTruncated.
	self assert: (offer includes: #r33).
	self deny: (offer includes: #r1)
]

{ #category : #'tests - afterwards' }
ConformanceRestartOfferTest >> testARestartOfADiscardedTransactionIsNotInvoked [
	<conforms: 'F-34.3-650'>
	"§18.3, §18.5: the offer names it, and invoking it through the failure that was reconstructed signals
	TransactionBoundaryError. A name that nobody knows is another matter, and so is the restart of a
	process that has ended."
	{ #transaction -> #TransactionBoundaryError.
		#child -> #TransactionBoundaryError.
		#future -> #RestartSelectionError } do: [ :expected | | answers ran |
		ran := SharedStorage size: 1 initial: 0.
		answers := self
			run: [ [ ConformanceOfferedFailure signal ]
				withRestart: #use offering: { #given -> #scalar } do: [ :given | ran at: 1 put: 1 ] ]
			in: expected key
			receiver: [ :run | run
				on: ConformanceOfferedFailure
				do: [ :e |
					self deny: (e hasRestart: #use).
					e return: { ConformanceTransactionExportTest faultOf: [ e invokeRestart: #use with: 1 ].
						ConformanceTransactionExportTest faultOf: [ e invokeRestart: #use ].
						ConformanceTransactionExportTest faultOf: [ e invokeRestart: #unknown ] } ] ].
		self assert: { expected value. expected value. #RestartSelectionError } equals: answers.
		self assert: 0 equals: (ran at: 1) ]
]

{ #category : #'tests - afterwards' }
ConformanceRestartOfferTest >> testTheReceiversRestartIsChosenUnderAnOfferedName [
	<conforms: 'F-34.3-696'>
	"§18.5, §5.5.4: both have a restart #use. The receiver's runs, once, and the one of the block that
	failed never."
	self waysDo: [ :way | | ran answer |
		ran := SharedStorage size: 1 initial: 0.
		answer := self
			run: [ [ ConformanceOfferedFailure signal ]
				withRestart: #use offering: { #given -> #scalar } do: [ :given | ran at: 1 put: 1 ] ]
			in: way
			receiver: [ :run | [ run withRestart: #use do: [ :given | #receiver -> given ] ]
				on: ConformanceOfferedFailure
				do: [ :e |
					self assert: (e lapsedOffer includes: #use).
					self assert: (e hasRestart: #use).
					e invokeRestart: #use with: 7 ] ].
		self assert: #receiver -> 7 equals: answer.
		self assert: 0 equals: (ran at: 1) ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> faultsOfAnswering: anOfferDescription [
	^ ({ [ anOfferDescription answer: #use ].
		[ anOfferDescription answer: #use with: 1 ].
		[ anOfferDescription answer: #none withArguments: { 1. 2 } ].
		[ anOfferDescription decline ] }
			collect: [ :each | ConformanceTransactionExportTest faultOf: each ]) asReadOnlyCopy
]

{ #category : #'tests - afterwards' }
ConformanceRestartOfferTest >> testADescriptionCannotBeAnswered [
	"§19.12.11: TransactionBoundaryError for the offer of a transaction, else OfferStateError, whatever is
	asked for and whoever asks."
	{ #transaction -> #TransactionBoundaryError.
		#child -> #TransactionBoundaryError.
		#future -> #OfferStateError } do: [ :expected | | offer faults |
		offer := (self failureOf: (self class offering: [ Error signal ] in: expected key) in: expected key) lapsedOffer.
		faults := Array new: 4 withAll: expected value.
		self assert: faults equals: (self class faultsOfAnswering: offer) asArray.
		self assert: faults equals: ([ ConformanceRestartOfferTest faultsOfAnswering: offer ] future value) asArray ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> choosingUseFor: anObject [
	"What a handler gets that chooses #use, which nothing establishes, for an exception that reflection
	gave anObject for its lapsed offer."
	^ [ Error new instVarAt: 4 put: anObject; signal ]
		on: Error
		do: [ :e | e return: (ConformanceTransactionExportTest faultOf: [ e invokeRestart: #use with: 1 ]) ]
]

{ #category : #'tests - afterwards' }
ConformanceRestartOfferTest >> testAnImitationDescribesNoOffer [
	"§28.2, §19.12.11: an object that basicNew made is no offer, even when reflection gave it every field
	of a transaction's lapsed one. It prints as any object. Whoever answers it, or asks it for restarts,
	gets OfferStateError. In the place of a lapsed offer it changes nothing: a restart that nothing
	establishes is no choice (§5.5.4)."
	| offer filled |
	offer := (self failureOf: (self class offering: [ Error signal ] in: #transaction) in: #transaction) lapsedOffer.
	filled := OfferDescription basicNew.
	1 to: OfferDescription instSize do: [ :i | filled instVarAt: i put: (offer instVarAt: i) ].
	{ OfferDescription basicNew. filled } do: [ :imitation |
		self assert: 'an OfferDescription' equals: imitation printString.
		self
			assert: (Array new: 4 withAll: #OfferStateError)
			equals: (self class faultsOfAnswering: imitation) asArray.
		{ [ imitation restarts ].
			[ imitation includes: #use ].
			[ imitation planChoosing: #use with: { 1 } ] } do: [ :each |
				self assert: #OfferStateError equals: (ConformanceTransactionExportTest faultOf: each) ].
		self assert: #RestartSelectionError equals: (self choosingUseFor: imitation) ].
	self deny: (OfferDescription basicNew isSameOfferAs: OfferDescription basicNew).
	self assert: #RestartSelectionError equals: (self choosingUseFor: #use).
	self assert: #TransactionBoundaryError equals: (self choosingUseFor: offer)
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testNothingOfTheProgramRunsWhileAnOfferIsMade [
	<conforms: 'F-34.3-698'>
	"§19.12.3, §19.11.5: the accessors, printer, equality and hash of ConformanceNoisyFailure count, and
	ConformanceComputedCondition notes that it was asked whether it can be resumed, which its signal does
	once and the offer never. A future's failure is reported by its process, which prints it: there the
	offer adds nothing to the count."
	#(#transaction #child) do: [ :way | | noisy offer |
		noisy := ConformanceNoisyFailure new setPayload: 'stored'; yourself.
		ConformanceNoisyFailure resetLog.
		offer := (self failureOf: (self class offering: [ noisy signal ]) in: way) lapsedOffer.
		self assert: 0 equals: ConformanceNoisyFailure touches.
		self assert: 'stored' equals: (offer summary fieldAt: #payload ifAbsent: [ nil ]).
		self failureOf: (self class offering: [ ConformanceComputedCondition signal ]) in: way ].
	self assert: 2 equals: (self arrivalsAt: #askedIsResumable).
	self
		assert: (self touchesOf: [ (ConformanceNoisyFailure new setPayload: 'stored'; yourself) signal ])
		equals: (self touchesOf: (self class offering: [ (ConformanceNoisyFailure new setPayload: 'stored'; yourself) signal ] in: #future))
]

{ #category : #fixtures }
ConformanceRestartOfferTest >> touchesOf: aBlock [
	ConformanceNoisyFailure resetLog.
	self assert: (self failureOf: aBlock in: #future) class == ConformanceNoisyFailure.
	^ ConformanceNoisyFailure touches
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testAChildsFailureKeepsWhatItsSummaryLeavesOut [
	<conforms: 'F-34.3-699'>
	<conforms: 'F-34.3-700'>
	"§19.12.3's example: the ledger is older than the child, so the handler in the parent gets it. The
	summary has the alternatives of the schema, and says which fields they stand for."
	Transaction atomic: [ | ledger var failure var summary |
		ledger := Array with: #entry.
		failure := self
			failureOf: (self class offering: [
				ledger at: 1 put: #tentative.
				(ConformanceOfferedFailure ledger: ledger owner: ledger witness: nil) signal: 'overdrawn' ])
			in: #child.
		self assert: ConformanceOfferedFailure equals: failure class.
		self assert: failure ledger == ledger.
		self assert: failure owner == ledger.
		self assert: #entry equals: (ledger at: 1).
		summary := failure lapsedOffer summary.
		self deny: (self class has: failure lapsedOffer with: [ :each | each == ledger ]).
		self assert: #(#ledger #owner) asArray equals: summary withheld asArray.
		self assert: nil equals: (summary fieldAt: #ledger ifAbsent: [ #none ]).
		self assert: #Array equals: (summary fieldAt: #owner ifAbsent: [ #none ]).
		"A field that is empty is not withheld."
		self assert: nil equals: (summary fieldAt: #witness ifAbsent: [ #none ]).
		self assert: 'overdrawn' equals: summary messageText.
		self assert: #OfferedFailure equals: summary tag.
		self assert: summary isDescriptive.
		self deny: summary isOmitted.
		self assert: summary reconstruct isNil.
		"Without an alternative there is no field at all."
		failure := self
			failureOf: (self class offering: [
				(ConformancePayloadFailure new setPayload: 5 reference: ledger items: #(); yourself) signal: 'strict' ])
			in: #child.
		self assert: failure reference == ledger.
		summary := failure lapsedOffer summary.
		self assert: summary isFallback.
		self assert: #withheldField equals: summary reason.
		self assert: summary fields isNil.
		self assert: 0 equals: summary withheld size.
		self assert: #ConformancePayloadFailure equals: summary tag.
		self assert: 'strict' equals: summary messageText.
		self deny: (self class has: failure lapsedOffer with: [ :each | each == ledger ]) ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryKnowsTheClass [
	<conforms: 'F-34.3-702'>
	"§19.12.3: the class itself, with a schema, without one, and where the summary has no fields. An
	exception without a schema is delivered as a description, whose offer is that of the failure."
	self waysDo: [ :way | | var summary |
		summary := (self failureOf: (self class offering: [ ConformanceOfferedFailure signal ] in: way) in: way) lapsedOffer summary.
		self assert: summary exceptionClass == ConformanceOfferedFailure.
		self deny: summary isFallback.
		self assert: summary reason isNil.
		summary := (self failureOf: (self class offering: [ ConformanceSchemaless signal: 'bare' ] in: way) in: way) lapsedOffer summary.
		self assert: summary exceptionClass == ConformanceSchemaless.
		self assert: summary isFallback.
		self assert: #noSchema equals: summary reason.
		self assert: summary fields isNil.
		self assert: #ConformanceSchemaless equals: summary className.
		self assert: 'bare' equals: summary messageText ].
	#(#transaction #child) do: [ :way | | summary |
		summary := (self
			failureOf: (self class offering: [
				(ConformancePayloadFailure new setPayload: nil reference: Array new items: #(); yourself) signal ])
			in: way) lapsedOffer summary.
		self assert: summary exceptionClass == ConformancePayloadFailure.
		self assert: summary isFallback ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testAnOfferCrossesWhereItsFailureDoesNot [
	<conforms: 'F-34.3-703'>
	"§19.12.3, §19.12.14: a process's own object is in the failure, as the reconstruction has it and as
	the description of a failure has it that could not be reconstructed, since another field holds an
	object of the transaction."
	#(#transaction #child) do: [ :way | | own typed descriptive |
		own := Array with: 1.
		typed := self
			failureOf: (self class offering: [ (ConformanceOfferedFailure ledger: own) signal ])
			in: way.
		self assert: typed ledger == own.
		descriptive := self
			failureOf: (self class offering: [
				(ConformanceOfferedFailure ledger: own owner: Array new witness: nil) signal ])
			in: way.
		self assert: descriptive isDescriptive.
		self assert: (descriptive description fieldAt: #ledger ifAbsent: [ nil ]) == own.
		{ typed. descriptive } do: [ :failure |
			self assert: #crossed equals: (self class crossingOf: failure lapsedOffer).
			self assert: #crossed equals: (self class crossingOf: failure lapsedOffer summary) ].
		self assert: #(#BoundaryViolation #BoundaryViolation) asArray equals: (self class crossingOf: typed).
		self assert: #(#BoundaryViolation #BoundaryViolation) asArray equals: (self class crossingOf: descriptive description) ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryLeavesOutWhatGivesAccess [
	<conforms: 'F-34.3-705'>
	"§19.12.3: each of the three may be shared with everybody, and permits something. The failure has
	them, from a future too."
	self waysDo: [ :way | | cell task capability control actor failure summary |
		cell := SharedStorage size: 1 initial: 0.
		task := Task execute: [ 1 ].
		capability := task cancellation.
		control := Actor spawn: ConformanceLiteralActor with: (ActorSpec named: 'witness').
		actor := control reference.
		failure := self
			failureOf: (self class offering: [
				(ConformanceOfferedFailure ledger: cell owner: capability witness: actor) signal ] in: way)
			in: way.
		self assert: failure ledger == cell.
		self assert: failure owner == capability.
		self assert: failure witness = actor.
		summary := failure lapsedOffer summary.
		self assert: #(#ledger #owner #witness) asArray equals: summary withheld asArray.
		self assert: nil equals: (summary fieldAt: #ledger ifAbsent: [ #none ]).
		self assert: #CancellationCapability equals: (summary fieldAt: #owner ifAbsent: [ #none ]).
		self assert: actor class name equals: (summary fieldAt: #witness ifAbsent: [ #none ]).
		self deny: (self class has: failure lapsedOffer with: [ :each |
			each == cell or: [ each == capability or: [ each class == actor class ] ] ]).
		task join.
		control close ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> failHolding: aLease noting: aCell [
	"In a child that holds aLease and owns a region: leave a transaction with a failure that has the
	region's descriptor, its footprint, a class, the control capability and the lease. aCell receives the
	offer, whether the summary has the originals, and what another process can do with them."
	| region control footprint offer summary |
	region := OwnedRegion create.
	region allocateDuring: [ Array with: #secret ].
	control := region control.
	footprint := control wholeRegionFootprint.
	offer := ([ Transaction atomic: (self offering: [
			((ConformanceOfferedFailure ledger: control owner: aLease witness: nil)
				region: region descriptor footprint: footprint type: OwnedRegion) signal ]) ]
		on: Exception
		do: [ :e | e return: e ]) lapsedOffer.
	summary := offer summary.
	aCell at: 1 put: offer.
	aCell at: 2 put: (summary fieldAt: #region ifAbsent: [ nil ]) == region descriptor.
	aCell at: 3 put: (summary fieldAt: #footprint ifAbsent: [ nil ]) == footprint.
	aCell at: 4 put: (summary fieldAt: #type ifAbsent: [ nil ]) == OwnedRegion.
	aCell at: 5 put: [ ConformanceRestartOfferTest borrowBy: offer ] future value
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> borrowBy: anOfferDescription [
	"What a process gets that asks for the storage which the summary's footprint names."
	| footprint |
	footprint := anOfferDescription summary fieldAt: #footprint ifAbsent: [ nil ].
	^ TaskScope run: [ :scope |
		ConformanceTransactionExportTest faultOf: [
			(scope fork: [ 1 ] under: (BorrowRequest exclusive: footprint)) value ] ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryKeepsDescriptorsAndClasses [
	"A part of F-34.3-706, which allows every footprint descriptor (a known deviation, #'footprint
	descriptors in a failure summary'). §19.12.3, §4.11.2: the region's descriptor, the footprint and the class are the originals; the
	control capability and the lease are left out. With the footprint another process borrows nothing,
	while the region lives. The footprint is that of a whole region; the next test has the others."
	| cell summary lent footprint |
	cell := SharedStorage size: 5 initial: nil.
	lent := OwnedRegion create.
	footprint := lent control wholeRegionFootprint.
	TaskScope run: [ :scope |
		(scope
			fork: [ :authority | ConformanceRestartOfferTest failHolding: authority leases first noting: cell. nil ]
			under: (BorrowRequest exclusive: footprint)) value ].
	2 to: 4 do: [ :i | self assert: i -> true equals: i -> (cell at: i) ].
	self assert: #OwnershipError equals: (cell at: 5).
	summary := (cell at: 1) summary.
	self assert: #(#ledger #owner) asArray equals: summary withheld asArray.
	self assert: nil equals: (summary fieldAt: #ledger ifAbsent: [ #none ]).
	self assert: #BorrowLease equals: (summary fieldAt: #owner ifAbsent: [ #none ])
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryKeepsTheDescriptorsOfWhatIsRegistered [
	<conforms: 'F-34.3-706'>
	"§19.12.3: a transfer unit's descriptor, that of a range and that of a shared storage's footprint
	identify storage and grant nothing. The summary has each, == to the original, and nothing in it
	is the object whose elements the range covers. Whoever else holds a footprint's descriptor is told
	nothing that leads to the storage."
	| region held range unit storage |
	region := OwnedRegion create.
	held := region allocateDuring: [ Array with: #secret with: #other ].
	range := region control registerRangeOf: held from: 1 length: 1.
	unit := TransferUnit define: OwnedRegion create.
	storage := (SharedStorage managedSize: 1 initial: #secret) footprint.
	{ unit. range. storage. FootprintDescriptor unionOf: { range } } do: [ :descriptor | | failure offer |
		failure := self
			failureOf: (self class offering: [
				((ConformanceOfferedFailure ledger: nil) region: nil footprint: descriptor type: nil) signal ])
			in: #transaction.
		offer := failure lapsedOffer.
		self assert: (offer includes: #use).
		self assert: (offer summary fieldAt: #footprint ifAbsent: [ nil ]) == descriptor.
		self deny: offer summary isFallback.
		self assert: (self class has: offer with: [ :each | each == descriptor ]).
		self deny: (self class has: offer with: [ :each | each == held ]).
		descriptor == unit ifFalse: [
			self
				assert: (descriptor kind == #union ifTrue: [ nil ] ifFalse: [ #refused ])
				equals: [ [ descriptor target ] on: OwnershipError do: [ :e | e return: #refused ] ] future value ] ].
	unit unseal
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest class >> failOverARangeNoting: aStorage [
	"Register a range of an Array that holds a new mark, fail in a transaction with its descriptor, and put
	the lapsed offer and the mark into the first two cells of aStorage."
	| region mark range |
	region := OwnedRegion create.
	mark := SharedRegion create allocateDuring: [ Array new: 1 ].
	range := region control registerRangeOf: (region allocateDuring: [ Array with: mark ]) from: 1 length: 1.
	[ Transaction atomic: (self offering: [
		((ConformanceOfferedFailure ledger: nil) region: nil footprint: range type: nil) signal ]) ]
		on: ConformanceOfferedFailure
		do: [ :e | aStorage at: 1 put: e lapsedOffer. e return: nil ].
	aStorage at: 2 put: mark
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> weakMarkIn: aStorage [
	"The mark in the second cell of aStorage, held weakly, and there no more."
	| weak |
	weak := WeakArray with: (aStorage at: 2).
	aStorage at: 2 put: nil.
	^ weak
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testAKeptSummaryHoldsNothingOfAnEndedOwner [
	"§19.12.3, §4.12.4: a summary retains no hidden reference to what it does not carry. The process whose
	transaction failed has ended, and the offer is kept. The descriptor in its summary still says what it
	is, and a collection takes the storage that it described."
	| cells weak descriptor |
	cells := SharedStorage size: 2 initial: nil.
	(Task execute: [ ConformanceRestartOfferTest failOverARangeNoting: cells ]) awaitOutcome.
	weak := self weakMarkIn: cells.
	descriptor := (cells at: 1) summary fieldAt: #footprint ifAbsent: [ nil ].
	self assert: { #range. 1. 1 } equals: { descriptor kind. descriptor first. descriptor length }.
	(1 to: 20) do: [ :i |
		weak first isNil ifFalse: [ RuntimeDiagnostics collectGarbage. Processor yield ] ].
	self assert: weak first isNil.
	self assert: descriptor target isNil
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryLeavesOutRequests [
	"§19.12.3, §4.11.2, §4.18.2: a request describes an operation that somebody intended. The failure has
	it and no summary does, whether it holds a reference or none, by itself or in another value, made
	before the scope or in it."
	| region descriptor footprint |
	region := OwnedRegion create.
	descriptor := region descriptor.
	footprint := region control wholeRegionFootprint.
	{ [ BorrowRequest exclusive: footprint ].
		[ AllocationRequest into: descriptor named: #growth ].
		[ AllocationRequest private ].
		[ 1 -> AllocationRequest private ] } do: [ :maker |
		#(#transaction #child) do: [ :way |
			{ false. true } do: [ :inside | | request failure offer |
				request := maker value.
				failure := self
					failureOf: (self class offering: [ | held |
						held := inside ifTrue: [ maker value ] ifFalse: [ request ].
						(ConformanceOfferedFailure ledger: held owner: held witness: nil) signal ])
					in: way.
				self assert: ConformanceOfferedFailure equals: failure class.
				self assert: request equals: failure ledger.
				offer := failure lapsedOffer.
				self assert: #(#ledger #owner) asArray equals: offer summary withheld asArray.
				self assert: nil equals: (offer summary fieldAt: #ledger ifAbsent: [ #none ]).
				self assert: request class name equals: (offer summary fieldAt: #owner ifAbsent: [ #none ]).
				self deny: (self class has: offer with: [ :each |
					(each isKindOf: BorrowRequest) or: [ each isKindOf: AllocationRequest ] ]) ] ] ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testACapturePlanInASummaryCountsByWhatItHolds [
	"§19.12.3 does not name a plan. One that only names cells is kept, one with a request is not."
	| region footprint |
	region := OwnedRegion create.
	footprint := region control wholeRegionFootprint.
	{ (CapturePlan snapshotting: #(total)) -> true.
		(CapturePlan snapshotting: #(total) borrowing: { BorrowRequest readOnly: footprint } allocating: nil) -> false.
		(CapturePlan snapshotting: nil borrowing: nil allocating: { AllocationRequest private }) -> false } do: [ :expected |
		#(#transaction #child) do: [ :way | | plan failure summary |
			plan := expected key.
			failure := self
				failureOf: (self class offering: [ (ConformanceOfferedFailure ledger: plan) signal ])
				in: way.
			self assert: plan equals: failure ledger.
			summary := failure lapsedOffer summary.
			self
				assert: (expected value ifTrue: [ plan ] ifFalse: [ nil ])
				equals: (summary fieldAt: #ledger ifAbsent: [ #none ]).
			self assert: expected value equals: summary withheld isEmpty ] ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryLeavesOutATransfersResult [
	"§19.12.3, §4.18.2: it describes one transfer and crosses no boundary by itself (§7.5), so here the
	failure does not have it either."
	| unit result failure summary |
	unit := TransferUnit define: OwnedRegion create.
	result := TransferResult root: #root unit: unit.
	failure := self
		failureOf: (self class offering: [ (ConformanceOfferedFailure ledger: nil owner: result witness: nil) signal ])
		in: #transaction.
	self assert: failure isDescriptive.
	self assert: #none equals: (failure description fieldAt: #owner ifAbsent: [ #none ]).
	summary := failure lapsedOffer summary.
	self assert: #(#owner) asArray equals: summary withheld asArray.
	self assert: #TransferResult equals: (summary fieldAt: #owner ifAbsent: [ #none ]).
	unit unseal
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testASummaryKeepsIdentitiesThatPermitNothing [
	"§19.12.3, §8.11.7: the identity of a process and a boolean, in a completed value."
	self waysDo: [ :way | | process failure summary payload |
		process := Processor activeProcess.
		failure := self
			failureOf: (self class offering: [
				(ConformancePayloadFailure new setPayload: process -> true reference: nil items: #(); yourself) signal ] in: way)
			in: way.
		self assert: ConformancePayloadFailure equals: failure class.
		summary := failure lapsedOffer summary.
		self deny: summary isFallback.
		payload := summary fieldAt: #payload ifAbsent: [ #none -> #none ].
		self assert: payload key == process.
		self assert: payload value == true ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testAProjectionInASummaryIsMadeForTheSummary [
	"§19.12.3, §19.11.10: a value with an object of the process and one of the transaction in it is
	described. The recipient's description has the process's object itself; that of the summary, which
	everybody may have, is another one and has neither."
	#(#transaction #child) do: [ :way | | own failure described offer |
		own := Array with: #own.
		failure := self
			failureOf: (self class offering: [
				(ConformanceMeasuredFailure measured: (ConformanceProjectedValue kept: own made: (Array with: #made))) signal ])
			in: way.
		self assert: ConformanceMeasuredFailure equals: failure class.
		self assert: (failure measured fieldAt: #kept) == own.
		offer := failure lapsedOffer.
		self deny: offer summary isFallback.
		described := offer summary fieldAt: #measured ifAbsent: [ nil ].
		self assert: #ConformanceProjectedValue equals: described className.
		self assert: #Array equals: (described fieldAt: #kept) className.
		self assert: #made equals: ((described fieldAt: #made) fieldAt: #elements) first.
		self deny: (self class has: offer with: [ :each | each == own ]) ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testOnlyAnArrayIsASequenceInASummary [
	"§19.11.4, §19.12.3: a field of the kind #boundedSequence. An array literal and a read-only copy are
	in the summary. A description is read-only too and has parts, but it is no sequence, and the summary
	says nothing of what it holds."
	{ #(1 two) -> true. (Array with: 1 with: #two) asReadOnlyCopy -> true.
		(FailureDescription of: (Error new messageText: 'secret'; yourself)) -> false } do: [ :expected | | offer |
			offer := (self
				failureOf: (self class offering: [
					(ConformancePayloadFailure new setPayload: 1 reference: nil items: expected key; yourself) signal ])
				in: #transaction) lapsedOffer.
			self assert: (offer includes: #use).
			self assert: expected value equals: offer summary isFallback not.
			expected value
				ifTrue: [ self assert: #(1 two) asArray equals: (offer summary fieldAt: #items ifAbsent: [ nil ]) asArray ]
				ifFalse: [ self assert: #withheldField equals: offer summary reason ] ]
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> permitsNothing: anOfferDescription [
	"Whether everything that can be reached from anOfferDescription is a value, a class or a description
	that nobody can change."
	^ (self has: anOfferDescription with: [ :each |
		((each isKindOf: ValueObject) or: [ (each isKindOf: OfferDescription) or: [
			(each isKindOf: FailureDescription) or: [ (each isKindOf: ExceptionEscapeSchema) or: [
				each isKindOf: Array ] ] ] ]) not or: [ (each isKindOf: Array) and: [ self canChange: each ] ] ]) not
]

{ #category : #fixtures }
ConformanceRestartOfferTest class >> canChange: anArray [
	^ anArray size > 0 and: [
		(ConformanceTransactionExportTest faultOf: [ anArray at: 1 put: (anArray at: 1) ]) == #ok ]
]

{ #category : #'tests - the summary' }
ConformanceRestartOfferTest >> testAnOfferPermitsNothing [
	<conforms: 'F-34.3-707'>
	"§19.12.3, §19.12.14: the failure has shared storage, the cancellation capability of a task that runs
	and an actor. In a process that holds the offer only: it is not answered, nothing of it can be
	changed, and nothing that can be reached from it is anything but a value, a class or a description.
	So there is nothing to write, send to, cancel, observe or invoke; the storage, the task and the
	actor are as they were."
	self waysDo: [ :way | | cell task control capability actor offer held |
		cell := SharedStorage size: 1 initial: #entry.
		task := Task execute: [ [ (cell at: 1) == #entry ] whileTrue: [ Processor yield ]. #ended ].
		capability := task cancellation.
		control := Actor spawn: ConformanceLiteralActor with: (ActorSpec named: 'witness').
		actor := control reference.
		offer := (self
			failureOf: (self class offering: [
				(ConformanceOfferedFailure ledger: cell owner: capability witness: actor) signal ] in: way)
			in: way) lapsedOffer.
		held := [ { ConformanceRestartOfferTest permitsNothing: offer.
			ConformanceTransactionExportTest faultOf: [ offer answer: #use with: 1 ].
			ConformanceTransactionExportTest faultOf: [ offer instVarAt: 1 put: nil ].
			ConformanceTransactionExportTest faultOf: [ offer summary instVarAt: 1 put: nil ] }
				inject: '' into: [ :text :each | text , each printString , ' ' ] ] future value.
		self assert: 'true '
			, (way == #future ifTrue: [ #OfferStateError ] ifFalse: [ #TransactionBoundaryError ]) printString
			, ' #ImmutableError #ImmutableError ' equals: held.
		self assert: #entry equals: (cell at: 1).
		self deny: capability isRequested.
		cell at: 1 put: #go.
		self assert: #ended equals: task value.
		control close ]
]
