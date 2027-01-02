"Transfer-result collections (spec §11.9; §4.17–4.20; Companion §4.5; ADR-018 F.5): the
transfer-collection rows of §34.3.

- F-34.3-044 ('transfer-result collection success with ordered ownership handoff'): the roots
  in input order, every unit claimed for the invoker in one handoff — readable, and writable
  once the invoker unseals it, by the invoker and nobody else —, every endpoint record freed,
  nothing discarded.
- F-34.3-045 ('mixed callback outcomes discarding unclaimed successful units'): a failing
  callback makes the operation claim nothing and discard every escrowed unit; the
  CollectionFailure names its position.
- F-34.3-046 ('cancellation immediately before and after collection handoff'), one method per
  order: the invoker held at #collectionHandoffBeforeAcceptance and cancelled there claims
  nothing and discards every unit; held at #collectionHandoffAccepted and cancelled there, the
  handoff stands — nothing is discarded — and the cancellation follows it.
- F-34.3-077 ('cancellation-only transfer collection settlement discarding unclaimed successful
  units'): a cancelled callback makes the operation discard every escrowed unit and deliver
  cancellation.

- F-34.3-536 (§11.9.1): a callback holds a default allocation lease, or none under AllocationRequest
  private, and reaches no storage of the invoker.
- F-34.3-537 and F-34.3-539 to F-34.3-541 (§11.9.9): the operation is admitted only where the invoker's selected
  allocation domain can hold the units and accepts an allocation: not in a shared region or an
  explicit allocation lease (BoundaryViolation), not in a sealed region (RegionSealed) nor in one
  that a child has borrowed whole (AccessSuspended); a region of the invoker's own, and a child's
  default lease, hold the result collection. F-34.3-538 has two tests, for a child with direct shared
  allocation (§4.21.2) and for an explicit lease. F-34.3-542, whose callbacks have offer channels
  (§11.9.8), is ConformanceTransferOfferTest's.

A callback's unit is in escrow once its endpoint is ready, which the ledger counts
(waitForReadyEndpoints:); the handoff's effects are read from the ledger's endpoint and discard
counts. Skeletons of WS-D4 (round 1): every test skips with the slices it needs (ADR-018 N)."
Class {
	#name : #ConformanceTransferCollectionTest,
	#superclass : #ConformanceStructuredCase,
	#category : 'Conformance-Structured'
}

{ #category : #support }
ConformanceTransferCollectionTest >> cancelledFuture [
	"The observation of a task the test cancelled: a Future whose outcome is a cancellation (§8.8)."
	| task |
	task := Task execute: [ ConformanceStructuredCase spinUntilCancelled ].
	task cancel.
	^ self settle: task observation
]

{ #category : #support }
ConformanceTransferCollectionTest >> transferInvokerLoggingInto: aLog [
	"A task named invoker046 that runs a two-position parallelCollectTransfer: and, should the
	operation answer, logs #handedOff and the first element of each root."
	^ Task execute: [
		| roots |
		Processor activeProcess name: 'invoker046'.
		roots := #(1 2) parallelCollectTransfer: [ :each | TransferResult build: [ Array with: each ] ].
		ConformanceStructuredCase logEntry: #handedOff in: aLog.
		ConformanceStructuredCase logEntry: ((roots at: 1) at: 1) in: aLog.
		ConformanceStructuredCase logEntry: ((roots at: 2) at: 1) in: aLog ]
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testHandoffClaimsEveryUnitInInputOrder [
	<conforms: 'F-34.3-044'>
	| units before roots after |
	"§34.3 'transfer-result collection success with ordered ownership handoff' (§11.9.1–11.9.3:
	one private endpoint per callback, the invoking domain as recipient, and after every callback
	succeeded one indivisible handoff — every unit leaves escrow, becomes the invoker's, its
	endpoint Claimed, and the ordered collection is installed; ADR-018 F.5): three callbacks each
	build a unit holding their input and log its TransferUnit descriptor. The operation answers the
	three roots in input order. Each unit is the invoker's: another process cannot unseal it
	(OwnershipError), the invoker reads its root, unseals it through the logged descriptor and
	writes it. No endpoint record is left — pending, ready or abandoned — and no unit was
	discarded. An Interval's positions are handed off alike, and an empty input answers an empty
	collection without a callback (§11.2)."
	units := SharedStorage size: 3 initial: nil.
	before := self ledgerFootprint.
	roots := #(10 20 30) parallelCollectTransfer: [ :each |
		| result |
		result := TransferResult build: [ Array with: each with: nil ].
		units at: each // 10 put: result unit.
		result ].
	after := self ledgerFootprint.
	self assert: 3 equals: roots size.
	self assert: #(10 20 30) asArray equals: (roots collect: [ :root | root at: 1 ]) asArray.
	self assert: ([ (units at: 1) unseal. #unsealed ] future) awaitOutcome isFailed.
	1 to: 3 do: [ :i |
		(units at: i) isSealed ifTrue: [ (units at: i) unseal ].
		(roots at: i) at: 2 put: #writtenByTheInvoker.
		self assert: #writtenByTheInvoker equals: ((roots at: i) at: 2) ].
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after).
	self assert: (self pendingEndpointsOf: before) equals: (self pendingEndpointsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self abandonedEndpointsOf: before) equals: (self abandonedEndpointsOf: after).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: after).
	self
		assert: #(1 2 3) asArray
		equals: (((1 to: 3) parallelCollectTransfer: [ :i | TransferResult build: [ Array with: i ] ]) collect: [ :root | root first ]) asArray.
	self assert: #() asArray equals: (#() parallelCollectTransfer: [ :i | 1 / 0 ])
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testAFailedCallbackDiscardsEverySuccessfulUnit [
	<conforms: 'F-34.3-045'>
	| before target failure after |
	"§34.3 'mixed callback outcomes discarding unclaimed successful units' (§11.9.4: on a child
	failure every unclaimed endpoint is abandoned and every escrowed unit undergoes managed
	discard, and no partial collection is delivered; §11.9.7 first row; §11.6 failure ordering by
	input position; ADR-018 F.5): callbacks 1 and 3 build and publish their units; callback 2
	waits until both are in escrow — two more ready endpoints — and fails. The operation claims
	nothing and signals a CollectionFailure of kind #collectTransfer whose one retained failure is
	position 2's, with no operation-level failure; both escrowed units went to managed discard and
	every endpoint record is gone."
	before := self ledgerFootprint.
	target := (self readyEndpointsOf: before) + 2.
	failure := [ #(1 2 3) parallelCollectTransfer: [ :each |
			each = 2 ifTrue: [
				ConformanceStructuredCase waitForReadyEndpoints: target.
				Error signal: 'callback 2 fails' ].
			TransferResult build: [ Array with: each ] ].
		nil ]
		on: CollectionFailure
		do: [ :signalled | signalled return: signalled ].
	after := self ledgerFootprint.
	self assert: (failure isKindOf: CollectionFailure).
	self assert: #collectTransfer equals: failure kind.
	self assert: 1 equals: failure failures size.
	self assert: #(2) asArray equals: failure positions asArray.
	self assert: 'callback 2 fails' equals: failure failures first messageText.
	self assert: failure operationFailures isEmpty.
	self assert: (self discardedUnitsOf: before) + 2 equals: (self discardedUnitsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testCancellationRightBeforeTheHandoffDiscardsEveryUnit [
	<conforms: 'F-34.3-046'>
	| log before script var invoker after |
	"§34.3 'cancellation immediately before and after collection handoff' (§11.9.4: enclosing
	cancellation accepted before the handoff abandons every endpoint and discards every escrowed
	unit; §11.9.7 third row; ADR-018 F.5, I), order cancelBeforeHandoff: both callbacks have
	published when the invoker arrives at #collectionHandoffBeforeAcceptance, where the script
	holds it until the test has cancelled it. The handoff never happens: no unit is claimed, both
	escrowed units are discarded, no endpoint record is left, the invoker's outcome is a
	cancellation and its continuation after the operation never runs."
	log := self newLog.
	before := self ledgerFootprint.
	script := ScheduleScript named: #cancelBeforeHandoff.
	script checkpoint: #collectionHandoffBeforeAcceptance for: 'invoker046'.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #collectionHandoffBeforeAcceptance.
	self runSchedule: script during: [
		invoker := self transferInvokerLoggingInto: log.
		Checkpoint await: #collectionHandoffBeforeAcceptance.
		invoker cancel.
		Checkpoint reach: #cancelRequested.
		self settle: invoker observation ].
	after := self ledgerFootprint.
	self assert: invoker observation isCancelled.
	self assert: (self entriesOf: log) isEmpty.
	self assert: (self discardedUnitsOf: before) + 2 equals: (self discardedUnitsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testCancellationRightAfterTheHandoffLeavesTheUnitsClaimed [
	<conforms: 'F-34.3-046'>
	| log before script var invoker after |
	"§34.3 'cancellation immediately before and after collection handoff' (§11.9.3: after the
	handoff cancellation does not return units to escrow or discard them, the result is established
	before pending cancellation is delivered; §11.9.7 last row; ADR-018 F.5, I), order
	cancelAfterHandoff: the invoker arrives at #collectionHandoffAccepted, after the handoff's world
	stop, and the script holds it there until the test has cancelled it. The handoff stands: no
	unit is discarded, no endpoint abandoned, every endpoint record was claimed and freed; the
	cancellation is delivered from the established receiving continuation, so the invoker's
	outcome is a cancellation."
	log := self newLog.
	before := self ledgerFootprint.
	script := ScheduleScript named: #cancelAfterHandoff.
	script checkpoint: #collectionHandoffAccepted for: 'invoker046'.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #collectionHandoffAccepted.
	self runSchedule: script during: [
		invoker := self transferInvokerLoggingInto: log.
		Checkpoint await: #collectionHandoffAccepted.
		invoker cancel.
		Checkpoint reach: #cancelRequested.
		self settle: invoker observation ].
	after := self ledgerFootprint.
	self assert: invoker observation isCancelled.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: after).
	self assert: (self abandonedEndpointsOf: before) equals: (self abandonedEndpointsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testACancelledCallbackDiscardsEverySuccessfulUnit [
	<conforms: 'F-34.3-077'>
	| log before target invoker after |
	"§34.3 'cancellation-only transfer collection settlement discarding unclaimed successful
	units' (§11.9.4; §11.9.7 third row: no failure, enclosing cancellation accepted before the
	handoff, the same disposition and cancellation delivered; ADR-018 F.5): callbacks 1 and 3
	publish their units; then callback 2 holds until it is cancelled, and the test cancels the
	invoker. The operation claims nothing, discards both escrowed units and delivers cancellation
	— not a failure — to its invoker, which neither logs a result nor sees an Error."
	log := self newLog.
	before := self ledgerFootprint.
	target := (self readyEndpointsOf: before) + 2.
	invoker := Task execute: [
		[ #(1 2 3) parallelCollectTransfer: [ :each |
			each = 2 ifTrue: [
				ConformanceStructuredCase waitForReadyEndpoints: target.
				ConformanceStructuredCase logEntry: #holding in: log.
				ConformanceStructuredCase spinUntilCancelled ].
			TransferResult build: [ Array with: each ] ].
		  ConformanceStructuredCase logEntry: #answered in: log ]
			on: Error
			do: [ :failure |
				ConformanceStructuredCase logEntry: #failureSignalled in: log.
				failure return: nil ] ].
	self waitUntil: [ (self entriesOf: log) includes: #holding ].
	invoker cancel.
	self settle: invoker observation.
	after := self ledgerFootprint.
	self assert: invoker observation isCancelled.
	self assert: #(#holding) asArray equals: (self entriesOf: log).
	self assert: (self discardedUnitsOf: before) + 2 equals: (self discardedUnitsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after)
]

{ #category : #support }
ConformanceTransferCollectionTest class >> holdsADefaultLease [
	"Whether the active process allocates by default under a lease (§4.21.4)."
	^ [ AllocationDomain defaultLease notNil ] on: OwnershipError do: [ :e | e return: false ]
]

{ #category : #support }
ConformanceTransferCollectionTest class >> transferOver: aCollection under: aPlanOrNil log: aLog [
	"parallelCollectTransfer: over aCollection, each callback logging its run in aLog, which is for
	showing that none ran: two at once may write one entry."
	| block |
	block := [ :each |
		ConformanceStructuredCase logEntry: #ran in: aLog.
		TransferResult build: [ Array with: each ] ].
	^ aPlanOrNil isNil
		ifTrue: [ aCollection parallelCollectTransfer: block ]
		ifFalse: [ aCollection parallelCollectTransfer: block under: aPlanOrNil ]
]

{ #category : #support }
ConformanceTransferCollectionTest class >> refusalsOver: anArray under: aPlanOrNil log: aLog [
	"What transferOver:under:log: signals over an empty Array and over anArray, as Symbols kept by a
	SharedStorage. Every allocation domain may be selected around me, sealed or lent ones too: the
	handler names one class, since a set of classes would be allocated there."
	| answers |
	answers := SharedStorage size: 2 initial: nil.
	answers at: 1 put: ([ self transferOver: #() under: aPlanOrNil log: aLog. #ok ] on: Error do: [ :e | e return: e class name asSymbol ]).
	answers at: 2 put: ([ self transferOver: anArray under: aPlanOrNil log: aLog. #ok ] on: Error do: [ :e | e return: e class name asSymbol ]).
	^ answers
]

{ #category : #support }
ConformanceTransferCollectionTest >> assert: aStorage holds: anArray [
	self assert: anArray asArray equals: ((1 to: anArray size) collect: [ :i | aStorage at: i ]) asArray
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testACallbackHoldsADefaultLeaseAndReachesNothingOfItsInvoker [
	<conforms: 'F-34.3-536'>
	| region existing holder slot |
	"§34.3 'a parallelCollectTransfer: callback holding a default allocation lease unless private
	allocation is selected, and gaining no access to existing storage of the invoking domain'
	(§11.9.1, §4.21.2, §4.21.6): each callback logs whether it has a default lease, reaches an object
	of its invoker through the one slot the plan lends it, and finds no authority over it
	(OwnershipError). The units are handed off as ever."
	region := OwnedRegion create.
	existing := region allocateDuring: [ Array with: #invokers ].
	holder := region allocateDuring: [ Array with: existing ].
	slot := region registerRangeOf: holder from: 1 length: 1.
	{ (BorrowRequest readOnly: slot) -> true.
	  (BorrowRequest readOnly: slot) , AllocationRequest private -> false } do: [ :each |
		| log roots |
		log := self newLog.
		roots := #(1)
			parallelCollectTransfer: [ :item |
				ConformanceStructuredCase logEntry: ConformanceTransferCollectionTest holdsADefaultLease in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ (holder at: 1) at: 1 ]) in: log.
				ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ (holder at: 1) at: 1 put: item ]) in: log.
				TransferResult build: [ Array with: item ] ]
			under: each key.
		self assert: { each value. #OwnershipError. #OwnershipError } equals: (self entriesOf: log).
		self assert: 1 equals: (roots at: 1) first ].
	self assert: #invokers equals: existing first
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testASharedRegionHoldsNoUnits [
	<conforms: 'F-34.3-537'>
	| shared input log before holding flag |
	"§34.3 'parallelCollectTransfer: invoked while a shared region is selected signaling
	BoundaryViolation before admission, for a nonempty and for an empty input: no callback running,
	no ordinary effect of a callback appearing, and no unit being built, and TransactionEffectError
	taking precedence inside a transaction' (§11.9.9, §11.9.6, §4.14.5): with private allocation as
	with the callbacks' default; no unit was discarded either. What the region is decides before
	what lends it: one that a child has borrowed whole is refused with the same error."
	shared := SharedRegion create.
	input := OrderedCollection with: 1 with: 2.
	log := self newLog.
	before := self ledgerFootprint.
	{ nil. AllocationRequest private } do: [ :plan |
		{ #(1 2). input } do: [ :items |
			self
				assert: (shared allocateDuring: [ self class refusalsOver: items under: plan log: log ])
				holds: #(#BoundaryViolation #BoundaryViolation) ] ].
	holding := self newFlag.
	flag := self newFlag.
	TaskScope run: [ :scope |
		scope
			fork: [
				holding at: 1 put: 1.
				ConformanceStructuredCase waitForFlag: flag ]
			under: (BorrowRequest exclusive: shared control wholeRegionFootprint).
		ConformanceStructuredCase waitForFlag: holding.
		self
			assert: (shared allocateDuring: [
				self class refusalsOver: #(1 2) under: AllocationRequest private log: log ])
			holds: #(#BoundaryViolation #BoundaryViolation).
		flag at: 1 put: 1.
		scope join ].
	{ #(). #(1 2). input } do: [ :items |
		self assert: #TransactionEffectError equals: (shared allocateDuring: [
			Transaction atomic: [ self class faultOf: [ self class transferOver: items under: nil log: log ] ] ]) ].
	self assert: (self entriesOf: log) isEmpty.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: self ledgerFootprint)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testAChildThatAllocatesInASharedRegionGetsNoUnits [
	<conforms: 'F-34.3-538'>
	| shared log before answers |
	"§34.3 'the same rejection for an invoking execution that is a structured child with direct shared allocation'
	(§11.9.9, §4.21.2): the child has selected nothing, and the region is its default domain. With a region of its own
	selected the operation is admitted."
	shared := SharedRegion create.
	log := self newLog.
	before := self ledgerFootprint.
	answers := shared allocateDuring: [
		TaskScope run: [ :scope |
			| child |
			child := scope fork: [
				| default private own |
				default := ConformanceTransferCollectionTest refusalsOver: #(1 2) under: nil log: log.
				private := ConformanceTransferCollectionTest refusalsOver: #(1 2) under: AllocationRequest private log: log.
				own := OwnedRegion create allocateDuring: [
					(ConformanceTransferCollectionTest transferOver: #(3 4) under: nil log: (SharedStorage size: 8 initial: 0))
						inject: 0 into: [ :sum :root | sum + root first ] ].
				{ default at: 1. default at: 2. private at: 1. private at: 2. own } asReadOnlyCopy ].
			scope join.
			child value ] ].
	self
		assert: #(#BoundaryViolation #BoundaryViolation #BoundaryViolation #BoundaryViolation 7)
		equals: answers asLiteralArray.
	self assert: (self entriesOf: log) isEmpty.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testAnExplicitLeaseHoldsNoUnits [
	<conforms: 'F-34.3-538'>
	| destination log ran before |
	"§34.3 'the same rejection ... for one that has selected an explicit
	allocation lease, and the operation being admitted for a structured child under its default
	allocation lease, whose result collection holds the claimed units' (§11.9.9, §4.21.5, §4.21.7).
	A child that has selected its lease is refused with BoundaryViolation over empty
	and nonempty input, before any callback. Without the selection, and with a region of its own
	selected inside the lease's, the operation is admitted, and the roots are the child's to write.
	The result collection is fresh storage of the default lease, which the explicit lease's may
	refer to, or the child's own; the claimed roots are the child's own, which it may not."
	destination := OwnedRegion create.
	log := self newLog.
	ran := self newLog.
	before := self ledgerFootprint.
	TaskScope run: [ :scope |
		scope
			fork: [ :authority |
				| growth workspace roots inner fresh |
				growth := authority allocationNamed: #growth.
				{ nil. AllocationRequest private } do: [ :plan | | answers |
					answers := growth allocateDuring: [ ConformanceTransferCollectionTest refusalsOver: #(1 2) under: plan log: ran ].
					ConformanceStructuredCase logEntry: (answers at: 1) in: log.
					ConformanceStructuredCase logEntry: (answers at: 2) in: log ].
				ConformanceStructuredCase logEntry: (ran at: 1) in: log.
				roots := ConformanceTransferCollectionTest transferOver: #(1 2) under: nil log: ran.
				(roots at: 2) at: 1 put: 20.
				ConformanceStructuredCase logEntry: (roots inject: 0 into: [ :sum :root | sum + root first ]) in: log.
				workspace := OwnedRegion create.
				inner := growth allocateDuring: [
					workspace allocateDuring: [ ConformanceTransferCollectionTest transferOver: #(3 4) under: nil log: ran ] ].
				(inner at: 2) at: 1 put: 40.
				ConformanceStructuredCase logEntry: (inner inject: 0 into: [ :sum :root | sum + root first ]) in: log.
				fresh := growth allocateDuring: [ Array new: 1 ].
				{ roots. roots at: 1. inner. inner at: 1 } do: [ :each |
					ConformanceStructuredCase logEntry: (ConformanceStructuredCase faultOf: [ fresh at: 1 put: each ]) in: log ].
				#done ]
			under: (AllocationRequest into: destination named: #growth).
		scope join ].
	self
		assert: { #BoundaryViolation. #BoundaryViolation. #BoundaryViolation. #BoundaryViolation. 0. 21. 43.
			#ok. #BoundaryViolation. #BoundaryViolation. #BoundaryViolation }
		equals: (self entriesOf: log).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testARegionOfTheInvokerHoldsTheUnits [
	<conforms: 'F-34.3-539'>
	| shared workspace slot log |
	"§34.3 'parallelCollectTransfer: with a region of the invoking execution selected around it,
	inside the selection of a shared region: the operation completing, the result collection and the
	claimed units being storage of the invoking execution, and a store of a claimed root into an
	object of the shared region failing with BoundaryViolation' (§11.9.9 'What a program writes
	instead', §11.9.3): the result collection is a member of the selected region, which registers a
	range of it, and the invoker writes it and the roots. An empty input is admitted there too."
	shared := SharedRegion create.
	slot := shared allocateDuring: [ Array new: 1 ].
	workspace := OwnedRegion create.
	log := self newLog.
	{ nil. AllocationRequest private } do: [ :plan | | widgets |
		widgets := shared allocateDuring: [
			workspace allocateDuring: [ self class transferOver: #(1 2) under: plan log: log ] ].
		self assert: 2 equals: widgets size.
		self assert: #(1 2) asArray equals: (widgets collect: [ :each | each first ]) asArray.
		self shouldnt: [ workspace registerRangeOf: widgets from: 1 length: 2 ] raise: Error.
		(widgets at: 1) at: 1 put: #written.
		self assert: #BoundaryViolation equals: (self class faultOf: [ slot at: 1 put: (widgets at: 1) ]).
		self assert: #BoundaryViolation equals: (self class faultOf: [ slot at: 1 put: widgets ]).
		widgets at: 2 put: nil.
		self assert: #written equals: (widgets at: 1) first.
		self assert: (widgets at: 2) isNil ].
	self assert: (workspace allocateDuring: [ self class transferOver: #() under: nil log: log ]) isEmpty.
	self assert: (slot at: 1) isNil
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testASealedRegionIsRefusedBeforeAnyCallback [
	<conforms: 'F-34.3-540'>
	| region before |
	"§34.3 'parallelCollectTransfer: invoked while a sealed region of the invoking execution is
	selected signaling RegionSealed before admission, with the default allocation of the callbacks
	and under AllocationRequest private alike, for a nonempty and for an empty input: no callback
	running, no ordinary effect of a callback appearing, and no unit being built' (§11.9.9, §4.12.2).
	The invoker seals the region while it has selected it; once it has dissolved the unit the same
	operation is admitted under the same selection."
	region := OwnedRegion create.
	before := self ledgerFootprint.
	{ nil. AllocationRequest private } do: [ :plan | | log var answers var ran roots |
		log := self newLog.
		roots := region allocateDuring: [ | unit |
			unit := TransferUnit define: region.
			answers := self class refusalsOver: #(1 2) under: plan log: log.
			ran := log at: 1.
			unit unseal.
			self class transferOver: #(1 2) under: plan log: log ].
		self assert: answers holds: #(#RegionSealed #RegionSealed).
		self assert: 0 equals: ran.
		self assert: #(1 2) asArray equals: (roots collect: [ :each | each first ]) asArray ].
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint)
]

{ #category : #tests }
ConformanceTransferCollectionTest >> testALentRegionIsRefusedUntilItsBorrowReturns [
	<conforms: 'F-34.3-541'>
	| region log before private |
	"§34.3 'parallelCollectTransfer: invoked under AllocationRequest private while a child of an
	enclosing task scope holds an exclusive borrow of the whole selected region: signaling
	AccessSuspended before admission with no callback running, and the same operation being admitted
	once that child has settled' (§11.9.9, §4.12.2, §4.15.6). The callbacks' default allocation
	gives the same answer, and so does a read-only borrow of the whole region, under which no
	execution allocates. A borrow of the operation's own plan is not live when it is admitted and
	has returned when the result collection is allocated."
	region := OwnedRegion create.
	log := self newLog.
	private := AllocationRequest private.
	before := self ledgerFootprint.
	{ BorrowRequest exclusive: region control wholeRegionFootprint.
	  BorrowRequest readOnly: region control wholeRegionFootprint } do: [ :request | | holding flag |
		holding := self newFlag.
		flag := self newFlag.
		TaskScope run: [ :scope |
			scope
				fork: [
					holding at: 1 put: 1.
					ConformanceStructuredCase waitForFlag: flag ]
				under: request.
			ConformanceStructuredCase waitForFlag: holding.
			{ private. nil } do: [ :plan |
				self
					assert: (region allocateDuring: [ self class refusalsOver: #(1 2) under: plan log: log ])
					holds: #(#AccessSuspended #AccessSuspended) ].
			self assert: (self entriesOf: log) isEmpty.
			flag at: 1 put: 1.
			scope join ] ].
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self ledgerFootprint).
	{ private. (BorrowRequest readOnly: region control wholeRegionFootprint) , private } do: [ :plan | | roots |
		roots := region allocateDuring: [ self class transferOver: #(1 2) under: plan log: log ].
		self assert: #(1 2) asArray equals: (roots collect: [ :each | each first ]) asArray ]
]
