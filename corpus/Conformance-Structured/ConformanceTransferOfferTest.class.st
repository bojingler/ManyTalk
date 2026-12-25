"The rows of §34.3 on restart offers in a transfer collection (§11.9.8; ADR-041 K): what an answer may be
(F-34.3-339, F-34.3-340), one handoff after an answer (F-34.3-341), a declined offer (F-34.3-342), a handler
that leaves (F-34.3-343), a sibling's failure (F-34.3-344), an actor's turn (F-34.3-345), the operation
again under a plan (F-34.3-346), and a selected region that its own handler seals (F-34.3-542).

A test names what each callback does by a role: #build builds a unit that holds the position; #ask waits
until the units of every #build are in escrow, then fails where three restarts offer to go on; #hold runs
until it is cancelled; #fail fails when the test sets the flag, and #failLast when one unit more is in
escrow than the #build callbacks make. Position i writes to cell i of a board and nobody else does, last its
unit, or #unwound when it was cancelled or its question was left. The flag is the board's last cell."
Class {
	#name : #ConformanceTransferOfferTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #callbacks }
ConformanceTransferOfferTest class >> build: anObject at: anInteger on: aBoard [
	| result |
	result := TransferResult build: [ Array with: anObject ].
	aBoard at: anInteger put: result unit.
	^ result
]

{ #category : #callbacks }
ConformanceTransferOfferTest class >> askAt: anInteger after: aCount on: aBoard [
	"#useItem builds a unit from the answer's data (§11.9.8, 'What an answer supplies'), #useOrdinary
	answers the data itself, and #useCell takes a reference."
	^ [ [ [ [ self waitForReadyEndpoints: aCount.
				aBoard at: anInteger put: #asked.
				Error signal: 'no item' ]
			ensure: [ aBoard at: anInteger put: #unwound ] ]
		withRestart: #useItem
		offering: { #item -> #completedValue }
		do: [ :item | self build: item at: anInteger on: aBoard ] ]
		withRestart: #useOrdinary offering: { #item -> #completedValue } do: [ :item | item ] ]
		withRestart: #useCell
		offering: { #cell -> #admissibleReference }
		do: [ :cell | self build: (cell at: 1) at: anInteger on: aBoard ]
]

{ #category : #callbacks }
ConformanceTransferOfferTest class >> callback: anInteger as: aRole after: aCount on: aBoard [
	"See the class comment. aCount ready endpoints say that every #build has published."
	aRole == #build ifTrue: [ ^ self build: anInteger at: anInteger on: aBoard ].
	aRole == #ask ifTrue: [ ^ self askAt: anInteger after: aCount on: aBoard ].
	aRole == #hold ifTrue: [
		^ [ aBoard at: anInteger put: #holding.
			self spinUntilCancelled ] ensure: [ aBoard at: anInteger put: #unwound ] ].
	aRole == #fail ifTrue: [ [ (aBoard at: aBoard size) = 0 ] whileTrue: [ Processor yield ] ].
	aRole == #failLast ifTrue: [ self waitForReadyEndpoints: aCount + 1 ].
	^ Error signal: 'the sibling'
]

{ #category : #operations }
ConformanceTransferOfferTest class >> collect: roles on: aBoard under: aPlan [
	"parallelCollectTransfer: with one callback for each of roles."
	| count |
	count := (RuntimeDiagnostics ledgerCounts at: 6) + (roles occurrencesOf: #build).
	^ (1 to: roles size)
		parallelCollectTransfer: [ :each | self callback: each as: (roles at: each) after: count on: aBoard ]
		under: aPlan
]

{ #category : #operations }
ConformanceTransferOfferTest class >> collect: roles on: aBoard [
	"The same with an offer channel."
	^ self collect: roles on: aBoard under: CapturePlan supervised
]

{ #category : #fixtures }
ConformanceTransferOfferTest >> newBoard [
	^ SharedStorage size: 5 initial: 0
]

{ #category : #fixtures }
ConformanceTransferOfferTest >> failureOf: aBlock [
	"The CollectionFailure of aBlock."
	^ [ aBlock value. self fail: 'the operation succeeded' ] on: CollectionFailure do: [ :failure | failure return: failure ]
]

{ #category : #fixtures }
ConformanceTransferOfferTest >> assertSettledSince: aFootprint discarding: anInteger [
	"The operation has left no child, no record and no endpoint, and anInteger units were discarded."
	| now |
	now := self ledgerFootprint.
	self assert: (self childrenOf: aFootprint) equals: (self childrenOf: now).
	self assert: (self scopesOf: aFootprint) equals: (self scopesOf: now).
	self assert: (self liveLeasesOf: aFootprint) equals: (self liveLeasesOf: now).
	self assert: (self endpointsOf: aFootprint) equals: (self endpointsOf: now).
	self assert: (self discardedUnitsOf: aFootprint) + anInteger equals: (self discardedUnitsOf: now)
]

{ #category : #fixtures }
ConformanceTransferOfferTest >> assert: roots hold: anArray unitsOf: aBoard [
	"roots hold the elements of anArray, and I own each unit: I unseal it and write to its root."
	self assert: anArray asArray equals: (roots collect: [ :root | root at: 1 ]) asArray.
	1 to: roots size do: [ :i |
		(aBoard at: i) unseal.
		(roots at: i) at: 1 put: #mine.
		self assert: #mine equals: ((roots at: i) at: 1) ]
]

{ #category : #'tests - answers' }
ConformanceTransferOfferTest >> testAnAnswerSuppliesNoStorage [
	<conforms: 'F-34.3-339'>
	"§11.9.8: 'inadmissible arguments reject the operation before any callback is accepted'; 'an answer
	transfers no ownership. Exclusively owned mutable storage is not an admissible argument'. A
	TransferResult, by which a unit is handed over, is none either (§7.5)."
	| before board region root argument roots |
	before := self ledgerFootprint.
	board := self newBoard.
	self assert: #BoundaryViolation equals: (ConformanceStructuredCase faultOf: [
		self class
			collect: #(#build #ask)
			on: board
			under: (CapturePlan answering: (AnswerPlan on: Error choose: #useCell with: { Array new: 1 })) ]).
	1 to: board size do: [ :i | self assert: 0 equals: (board at: i) ].
	self assertSettledSince: before discarding: 0.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: #owned ].
	argument := TransferResult root: root unit: (TransferUnit define: region).
	roots := [ self class collect: #(#build #ask) on: board ]
		on: RestartOffered
		do: [ :offer |
			{ Array with: 1. argument } do: [ :each |
				self
					assert: #BoundaryViolation
					equals: (ConformanceStructuredCase faultOf: [ offer answer: #useCell with: each ]).
				self assert: #asked equals: (board at: 2) ].
			offer answer: #useCell with: (SharedStorage size: 1 initial: 20) ].
	self assert: roots hold: #(1 20) unitsOf: board.
	self assertSettledSince: before discarding: 0
]

{ #category : #'tests - answers' }
ConformanceTransferOfferTest >> testARestartThatAnswersAnOrdinaryValueFailsTheContract [
	<conforms: 'F-34.3-340'>
	"§11.9.8: 'A restart block that answers an ordinary value fails the callback’s transfer-result
	contract, and that failure is a child failure.' For a plan and for a live offer."
	{ [ :board |
			self class
				collect: #(#build #ask)
				on: board
				under: (CapturePlan answering: (AnswerPlan on: Error choose: #useOrdinary with: #(20))) ].
	  [ :board |
			[ self class collect: #(#build #ask) on: board ]
				on: RestartOffered
				do: [ :offer | offer answer: #useOrdinary with: 20 ] ] } do: [ :each |
		| before board failure |
		before := self ledgerFootprint.
		board := self newBoard.
		failure := self failureOf: [ each value: board ].
		self assert: #(2) asArray equals: failure positions asArray.
		self assert: #BoundaryViolation equals: failure failures first className.
		self assert: failure operationFailures isEmpty.
		self assertSettledSince: before discarding: 1 ]
]

{ #category : #'tests - offers' }
ConformanceTransferOfferTest >> testOneHandoffFollowsTheAnswer [
	<conforms: 'F-34.3-341'>
	"§11.9.8: 'The operation exposes to it no endpoint, no endpoint state, and no escrowed unit'; 'A result
	that it later offers enters escrow under §11.9.2'; the handoff 'remains the one event at which the
	invoking execution obtains the units'."
	| before board roots |
	before := self ledgerFootprint.
	board := self newBoard.
	roots := [ self class collect: #(#build #ask #build) on: board ]
		on: RestartOffered
		do: [ :offer |
			| now |
			now := self ledgerFootprint.
			self assert: (self readyEndpointsOf: before) + 2 equals: (self readyEndpointsOf: now).
			self assert: (self pendingEndpointsOf: before) + 1 equals: (self pendingEndpointsOf: now).
			#(1 3) do: [ :i |
				self assert: #OwnershipError equals: (ConformanceStructuredCase faultOf: [ (board at: i) unseal ]) ].
			#(#claim #awaitOutcomeOrOffer #receiver #unit #root) do: [ :each | self deny: (offer respondsTo: each) ].
			offer answer: #useItem with: 20 ].
	self assert: roots hold: #(1 20 3) unitsOf: board.
	self assertSettledSince: before discarding: 0
]

{ #category : #'tests - offers' }
ConformanceTransferOfferTest >> testADeclinedOfferFailsTheCollection [
	<conforms: 'F-34.3-342'>
	"§11.9.8, 'Declined, or no accepting handler': 'Its signal proceeds as unhandled, and the callback
	fails'; the operation 'Follows §11.9.4. The collection failure carries the lapsed offer as declined'."
	| before board failure |
	before := self ledgerFootprint.
	board := self newBoard.
	failure := self failureOf: [
		[ self class collect: #(#build #ask #hold) on: board ]
			on: RestartOffered
			do: [ :offer |
				self waitUntil: [ (board at: 3) == #holding ].
				offer decline ] ].
	self assert: #(2) asArray equals: failure positions asArray.
	self assert: 'no item' equals: failure failures first messageText.
	self assert: #declined equals: failure failures first lapsedOffer disposition.
	self assert: (failure failures first lapsedOffer includes: #useItem).
	self assert: failure operationFailures isEmpty.
	2 to: 3 do: [ :i | self assert: #unwound equals: (board at: i) ].
	self assertSettledSince: before discarding: 1
]

{ #category : #'tests - offers' }
ConformanceTransferOfferTest >> testAHandlerThatLeavesDiscardsEveryUnitFirst [
	<conforms: 'F-34.3-343'>
	"§11.9.8, 'Exit through an offer handler': 'Before the transfer completes, unfinished callbacks are
	cancelled, every callback is settled, all unclaimed private endpoints are abandoned, and every escrowed
	unit undergoes managed discard. The operation delivers no partial result collection.'"
	| before board |
	before := self ledgerFootprint.
	board := self newBoard.
	self
		assert: #left
		equals: ([ self class collect: #(#build #ask #ask #hold) on: board ]
			on: RestartOffered
			do: [ :offer |
				self waitUntil: [
					(board at: 2) == #asked and: [ (board at: 3) == #asked and: [ (board at: 4) == #holding ] ] ].
				offer return: #left ]).
	2 to: 4 do: [ :i | self assert: #unwound equals: (board at: i) ].
	self assertSettledSince: before discarding: 1.
	self deny: #ok == (ConformanceStructuredCase faultOf: [ (board at: 1) unseal ])
]

{ #category : #'tests - offers' }
ConformanceTransferOfferTest >> testASiblingsFailureWithdrawsTheOffer [
	<conforms: 'F-34.3-344'>
	"§11.9.8, 'Withdrawn, because a sibling failure is established': the callback 'Unwinds under
	cancellation', and the operation 'Follows §11.9.4'. The first answer comes after the withdrawal and does
	nothing; the second comes before the failure, and its unit is discarded with the other."
	#(#(#fail 1 #unwound) #(#failLast 2 #published)) do: [ :each |
		| before board failure |
		before := self ledgerFootprint.
		board := self newBoard.
		failure := self failureOf: [
			[ self class collect: { #build. #ask. each at: 1 } asReadOnlyCopy on: board ]
				on: RestartOffered
				do: [ :offer |
					(each at: 1) == #fail ifTrue: [
						board at: board size put: 1.
						self waitUntil: [ (board at: 2) == #unwound ] ].
					offer answer: #useItem with: 20 ] ].
		self assert: #(3) asArray equals: failure positions asArray.
		self assert: 'the sibling' equals: failure failures first messageText.
		self
			assert: (each at: 3)
			equals: ((board at: 2) == #unwound ifTrue: [ #unwound ] ifFalse: [ #published ]).
		self assertSettledSince: before discarding: (each at: 2) ]
]

{ #category : #'tests - offers' }
ConformanceTransferOfferTest >> testATurnAnswersAnOffer [
	<conforms: 'F-34.3-345'>
	"§11.9.8: 'The operation therefore provides offer channels whatever its receiving domain, including when
	an actor turn invokes it and the receiving domain is the actor domain.' A later turn owns the units."
	| before board control |
	before := self ledgerFootprint.
	board := self newBoard.
	control := Actor spawn: ConformanceStructuredActor with: (ActorSpec build: [ :spec |
		spec name: 'offers345'; arguments: self newLog ]).
	self
		assert: #(1 20 3) asArray
		equals: (control reference request: #collectAnswering: with: board) value asArray.
	1 to: 3 do: [ :i |
		self assert: #OwnershipError equals: (ConformanceStructuredCase faultOf: [ (board at: i) unseal ]) ].
	self assert: 3 equals: (control reference request: #writeCollected: with: board) value.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint).
	control close
]

{ #category : #'tests - plans' }
ConformanceTransferOfferTest >> testTheOperationAgainUnderAPlanBuildsEveryUnitAnew [
	<conforms: 'F-34.3-346'>
	"§11.9.8, 'Answered re-execution': 'That invocation is a new operation, with new callbacks for every
	element, new endpoints, and new units. The units that the failed operation discarded are not recovered,
	and the callbacks that had succeeded run again.'"
	| before first second failure lapsed plan roots |
	before := self ledgerFootprint.
	first := self newBoard.
	second := self newBoard.
	failure := self failureOf: [
		self class collect: #(#build #ask #build) on: first under: #() asCapturePlan ].
	self assertSettledSince: before discarding: 2.
	lapsed := failure failures first lapsedOffer.
	self assert: (lapsed includes: #useItem).
	plan := AnswerPlan on: Error choose: #useItem with: #(20).
	roots := self class collect: #(#build #ask #build) on: second under: (CapturePlan answering: plan).
	#(1 3) do: [ :i |
		self deny: (first at: i) = (second at: i).
		self deny: #ok == (ConformanceStructuredCase faultOf: [ (first at: i) unseal ]) ].
	self assert: roots hold: #(1 20 3) unitsOf: second.
	self assertSettledSince: before discarding: 2
]

{ #category : #'tests - the selected region' }
ConformanceTransferOfferTest >> testAHandlerThatSealsTheSelectedRegion [
	<conforms: 'F-34.3-542'>
	"§11.9.9: under AllocationRequest private the operation's region is 'the destination of no lease', so
	the offer's handler can seal it, and the result collection cannot be allocated (§11.9.3, §11.9.4). A
	callback that allocates by default holds a lease on it, and the definition is refused. What the handler
	needs is made before the region is sealed."
	{ CapturePlan supervised , AllocationRequest private -> #ok. CapturePlan supervised -> #BorrowConflict } do: [ :each |
		| before board region arguments defined define failure |
		before := self ledgerFootprint.
		board := self newBoard.
		region := OwnedRegion create.
		arguments := Array with: 20.
		defined := SharedStorage size: 1 initial: nil.
		define := [ TransferUnit define: region ].
		failure := [
			region allocateDuring: [
				[ self class collect: #(#build #ask #build) on: board under: each key ]
					on: RestartOffered
					do: [ :offer |
						defined at: 1 put: (ConformanceStructuredCase faultOf: define).
						offer answer: #useItem withArguments: arguments ] ].
			nil ] on: CollectionFailure do: [ :signalled | signalled return: signalled ].
		self assert: each value equals: (defined at: 1).
		each value == #ok
			ifTrue: [
				self assert: failure failures isEmpty.
				self assert: 1 equals: failure operationFailures size.
				self assertSettledSince: before discarding: 3 ]
			ifFalse: [
				self assert: failure isNil.
				self assertSettledSince: before discarding: 0 ] ]
]
