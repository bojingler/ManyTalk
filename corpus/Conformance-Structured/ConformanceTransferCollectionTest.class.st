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
	discarded."
	self skip: 'needs WS-F3.5 (ADR-018 N)'.
	units := SharedStorage size: 3 initial: nil.
	before := self ledgerFootprint.
	roots := #(10 20 30) parallelCollectTransfer: [ :each |
		| result |
		result := TransferResult build: [ Array with: each with: nil ].
		units at: each // 10 put: result unit.
		result ].
	after := self ledgerFootprint.
	self assert: 3 equals: roots size.
	self assert: #(10 20 30) equals: (roots collect: [ :root | root at: 1 ]) asArray.
	self assert: ([ (units at: 1) unseal. #unsealed ] future) awaitOutcome isFailed.
	1 to: 3 do: [ :i |
		(units at: i) isSealed ifTrue: [ (units at: i) unseal ].
		(roots at: i) at: 2 put: #writtenByTheInvoker.
		self assert: #writtenByTheInvoker equals: ((roots at: i) at: 2) ].
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after).
	self assert: (self pendingEndpointsOf: before) equals: (self pendingEndpointsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self abandonedEndpointsOf: before) equals: (self abandonedEndpointsOf: after).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: after)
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
	self skip: 'needs WS-F3.2 and WS-F3.5 (ADR-018 N)'.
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
	self assert: #(2) equals: failure positions asArray.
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
	self skip: 'needs WS-F3.5 (ADR-018 N)'.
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
	self skip: 'needs WS-F3.5 (ADR-018 N)'.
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
	| log cancelled before target invoker after |
	"§34.3 'cancellation-only transfer collection settlement discarding unclaimed successful
	units' (§11.9.4; §11.9.7 fourth row: no failure, a cancelled child, the same disposition and
	cancellation delivered; ADR-018 F.5): callbacks 1 and 3 publish their units; then callback 2
	observes a cancelled future and is cancelled by it. The operation claims nothing, discards both
	escrowed units and delivers cancellation — not a failure — to its invoker, which neither logs
	a result nor sees an Error."
	self skip: 'needs WS-F3.5 (ADR-018 N)'.
	log := self newLog.
	cancelled := self cancelledFuture.
	before := self ledgerFootprint.
	target := (self readyEndpointsOf: before) + 2.
	invoker := Task execute: [
		[ #(1 2 3) parallelCollectTransfer: [ :each |
			each = 2 ifTrue: [
				ConformanceStructuredCase waitForReadyEndpoints: target.
				cancelled value ].
			TransferResult build: [ Array with: each ] ].
		  ConformanceStructuredCase logEntry: #answered in: log ]
			on: Error
			do: [ :failure |
				ConformanceStructuredCase logEntry: #failureSignalled in: log.
				failure return: nil ] ].
	self settle: invoker observation.
	after := self ledgerFootprint.
	self assert: invoker observation isCancelled.
	self assert: (self entriesOf: log) isEmpty.
	self assert: (self discardedUnitsOf: before) + 2 equals: (self discardedUnitsOf: after).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: after).
	self assert: (self endpointsOf: before) equals: (self endpointsOf: after)
]
