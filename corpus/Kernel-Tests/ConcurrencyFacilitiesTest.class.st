"The kernel's tests of the ledger-dependent facilities of ADR-011 C.4 (M2, WS-F2): awaitOutcome
and the Outcome as data (§9.8), exception, the typed and descriptive delivery of a published
failure (§9.7, §19.11; ADR-011 F.3), the cancelled outcome's CancellationDescription (§8.8), the
bearer CancellationCapability (§8.11.4), transfer-result endpoints — claim, abandon, state, the
authority check before inspection (§4.18–4.20, §8.11.8) —, the managed discard of a ready unit
whose recipient terminated (§4.20.4), a late publication to an abandoned endpoint under a
ScheduleScript (§4.20.2), and the runtime-internal checkpoints of the facilities in the pass
trace. The conformance rows these shapes serve are cited in the comments; the rows themselves
live in the Conformance-* packages."
Class {
	#name : #ConcurrencyFacilitiesTest,
	#superclass : #TestCase,
	#category : 'Kernel-Tests'
}

{ #category : #fixture }
ConcurrencyFacilitiesTest >> discardedUnits [
	"The managed discards so far (RuntimeDiagnostics ledgerCounts, element 8)."
	^ RuntimeDiagnostics ledgerCounts at: 8
]

{ #category : #fixture }
ConcurrencyFacilitiesTest >> transferBlockAnswering: anObject [
	"A block for a transfer-mode child: a fresh owned region sealed into a unit, with anObject
	(a value) as the root. Built as the child's own OwnedRegion, so the child owns the unit."
	^ [ | region unit |
		region := OwnedRegion create.
		unit := TransferUnit define: region.
		TransferResult root: anObject unit: unit ]
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testAwaitOutcomeAnswersTheResultAsData [
	| outcome |
	outcome := [ 3 + 4 ] future awaitOutcome.
	self assert: outcome isSucceeded.
	self assert: outcome isCompleted.
	self deny: outcome isFailed.
	self deny: outcome isCancelled.
	self assert: #succeeded equals: outcome variant.
	self assert: 7 equals: outcome result.
	self assert: 7 equals: outcome value.
	self assert: outcome failureDescription isNil.
	self assert: outcome cancellationDescription isNil.
	self assert: outcome isReadOnly
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testAwaitOutcomeDescribesAFailureWithoutSignalling [
	"F-34.3-107, F-34.3-110, F-34.3-188: the description as data, one identity per outcome,
	fresh wrappers per observation."
	| future first second |
	future := [ Error signal: 'boom' ] future.
	first := future awaitOutcome.
	second := future awaitOutcome.
	self assert: first isFailed.
	self deny: first == second.
	self assert: first failureDescription == second failureDescription.
	self assert: first failureDescription tag == #Error.
	self assert: first failureDescription className == #Error.
	self assert: first failureDescription isTyped.
	self assert: first failureDescription messageText equals: 'boom'.
	self assert: first result isNil.
	self assert: future isFailed
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testAwaitOutcomeDescribesCancellationAsData [
	"§9.8.2–9.8.3: a cancelled producer supplies a Cancelled description; observing it as data
	does not cancel the observer (the shape of F-34.3-109's observer-independence leg)."
	| task future outcome |
	task := Task execute: [ Checkpoint await: #neverArrivesForOutcome ].
	future := task observation.
	5 timesRepeat: [ Processor yield ].
	task cancel.
	outcome := future awaitOutcome.
	self assert: outcome isCancelled.
	self deny: outcome isFailed.
	self assert: outcome cancellationDescription notNil.
	self assert: outcome cancellation == outcome cancellationDescription.
	self assert: outcome cancellationDescription reason isNil.
	self assert: outcome cancellationDescription origin > 0.
	self assert: outcome cancellationDescription isReadOnly.
	self assert: future isCancelled.
	self assert: Processor checkCancellation == Processor
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testExceptionAnswersTheFailureWithoutDelivering [
	"Future >> exception: nil for a completed producer, the typed reconstruction for a failed
	one (here CannotReturn from a non-local return meeting a dead home, §6.8.8)."
	| future exception |
	self assert: [ 3 ] future exception isNil.
	future := [ ^ 1 ] future.
	exception := future exception.
	self assert: exception class == CannotReturn.
	self assert: future isFailed.
	self assert: future awaitOutcome failureDescription tag == #CannotReturn
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testCancellationCapabilityIsABearer [
	"§8.11.4, E-33.6-22: the capability crosses to another child and delegates exactly the
	request; its status is its own lifecycle observation, ending with the target's. Under the
	parallel executor the target may observe the request and finish on another worker before the
	delegate looks again, and the capability's authority ends with the target's lifecycle
	(§8.11.4): the delegate sees the request either still pending or the capability ended."
	| task future capability delegated |
	task := Task execute: [ Checkpoint await: #neverArrivesForCapability ].
	future := task observation.
	capability := task cancellation.
	self assert: capability isActive.
	self deny: capability isRequested.
	delegated := [
		capability request.
		capability isRequested or: [ capability isActive not ] ] futureSnapshotting: #(capability).
	self assert: delegated value.
	[ future isPending ] whileTrue: [ Processor yield ].
	self assert: future isCancelled.
	self deny: capability isActive.
	self deny: capability isRequested.
	capability cancel.
	self deny: capability isActive.
	self deny: task cancellation isActive
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testObservationHandleCannotBeUpgraded [
	"§8.11.5, §8.11.8, F-34.3-131: a Future grants no cancellation authority and no path to a
	capability (OwnershipError before inspection); the capability of a finished task is ended."
	| task |
	task := Task execute: [ 1 ].
	self assert: 1 equals: task join.
	self deny: task cancellation isActive.
	self should: [ task observation cancellation ] raise: OwnershipError.
	self should: [ task observation cancel ] raise: OwnershipError.
	self should: [ [ 2 ] future cancel ] raise: OwnershipError
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testTransferResultMovesThroughTheReceiver [
	"§4.18–4.19 (the shape of F-34.3-028, F-34.3-029): the unit is published into escrow at
	the producer's settlement, the one-shot claim moves it into the recipient's domain."
	| receiver root answer |
	receiver := TransferReceiver new.
	self assert: receiver isPending.
	answer := [ | region unit payload |
		region := OwnedRegion create.
		payload := region allocateDuring: [ Array with: 1 with: 2 with: 3 ].
		unit := TransferUnit define: region.
		TransferResult root: payload unit: unit ] futureTransferTo: receiver.
	self assert: answer == receiver.
	root := receiver claim.
	self assert: receiver isClaimed.
	self assert: receiver isTerminal.
	self assert: #(1 2 3) equals: root.
	root at: 1 put: 10.
	self assert: 10 equals: (root at: 1).
	self should: [ receiver claim ] raise: AlreadyClaimed.
	self should: [ receiver abandon ] raise: TransferStateError
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testAbandonOfAReadyResultDiscardsTheUnit [
	"§4.20.1–4.20.2 (the shape of F-34.3-031, F-34.3-033): managed discard, idempotent
	abandonment, no later claim."
	| receiver before |
	before := self discardedUnits.
	receiver := TransferReceiver new.
	(self transferBlockAnswering: 42) futureTransferTo: receiver.
	[ receiver isPending ] whileTrue: [ Processor yield ].
	self assert: receiver isReady.
	receiver abandon.
	self assert: receiver isAbandoned.
	receiver abandon.
	self assert: receiver isAbandoned.
	self assert: before + 1 equals: self discardedUnits.
	self should: [ receiver claim ] raise: TransferAbandoned
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testAbandonOfAPendingEndpointCancelsTheProducer [
	"§4.20.2: abandoning a pending endpoint requests the producer's cancellation."
	| receiver task future |
	receiver := TransferReceiver new.
	task := Task execute: [ Checkpoint await: #neverArrivesForAbandon ] transferTo: receiver.
	future := task observation.
	3 timesRepeat: [ Processor yield ].
	receiver abandon.
	self assert: receiver isAbandoned.
	[ future isPending ] whileTrue: [ Processor yield ].
	self assert: future isCancelled.
	self should: [ receiver claim ] raise: TransferAbandoned
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testAFailedProducerFailsTheEndpoint [
	"§4.19.3, §4.20.3: the claim delivers the producer's safe failure; abandon is a no-op."
	| receiver |
	receiver := TransferReceiver new.
	[ Error signal: 'no result' ] futureTransferTo: receiver.
	self should: [ receiver claim ] raise: Error.
	self assert: receiver isFailed.
	self should: [ receiver claim ] raise: Error.
	receiver abandon.
	self assert: receiver isFailed
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testANonTransferResultFailsTheProducerAndTheEndpoint [
	"§4.18.2, §9.4: a transfer-mode child must answer a TransferResult it owns."
	| receiver |
	receiver := TransferReceiver new.
	[ Array new: 2 ] futureTransferTo: receiver.
	self should: [ receiver claim ] raise: BoundaryViolation.
	self assert: receiver isFailed
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testReceiverAuthorityIsCheckedBeforeInspection [
	"§8.11.8, §4.18.4: any holder observes the state; only the recipient claims, abandons or
	binds a producer (the shape of F-34.3-133 for receivers)."
	| receiver |
	receiver := TransferReceiver new.
	self assert: ([ receiver state ] futureSnapshotting: #(receiver)) value == #pending.
	self should: [ ([ receiver claim ] futureSnapshotting: #(receiver)) value ] raise: OwnershipError.
	self should: [ ([ receiver abandon ] futureSnapshotting: #(receiver)) value ] raise: OwnershipError.
	self should: [ ([ [ 1 ] futureTransferTo: receiver ] futureSnapshotting: #(receiver)) value ] raise: OwnershipError.
	self assert: receiver isPending.
	receiver abandon.
	self assert: receiver isAbandoned
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testOneProducerPerEndpoint [
	"§4.18.1, ADR-011 C.6: a second binding and a binding to a terminal endpoint fail."
	| receiver |
	receiver := TransferReceiver new.
	(self transferBlockAnswering: 1) futureTransferTo: receiver.
	self should: [ (self transferBlockAnswering: 2) futureTransferTo: receiver ] raise: TransferStateError.
	self assert: 1 equals: receiver claim.
	self should: [ (self transferBlockAnswering: 3) futureTransferTo: receiver ] raise: TransferStateError
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testRecipientTerminationDiscardsAReadyUnit [
	"§4.20.4, Companion §1.5 (the shape of C-6-004): the recipient's termination abandons its
	endpoints and a ready unit goes to managed discard."
	| before holder |
	before := self discardedUnits.
	holder := [ | receiver |
		receiver := TransferReceiver new.
		[ | region unit |
			region := OwnedRegion create.
			unit := TransferUnit define: region.
			TransferResult root: 7 unit: unit ] futureTransferTo: receiver.
		[ receiver isPending ] whileTrue: [ Processor yield ].
		receiver ] future.
	self assert: holder value isAbandoned.
	self assert: before + 1 equals: self discardedUnits
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testLatePublicationToAnAbandonedEndpointIsDiscarded [
	"§4.20.2 (the shape of F-34.3-031, F-34.3-032): the producer holds at
	#escrowPublishBeforeAcceptance, the recipient abandons meanwhile, the resumed settlement
	re-validates the endpoint and sends the unit to managed discard while the producer's
	outcome stays succeeded."
	| script receiver task before |
	before := self discardedUnits.
	script := ScheduleScript named: #abandonBeforePublication.
	script sequence: #(abandonBeforeAcceptance escrowPublishBeforeAcceptance).
	self runSchedule: script during: [
		receiver := TransferReceiver new.
		task := Task execute: (self transferBlockAnswering: 1) transferTo: receiver.
		Checkpoint await: #escrowPublishBeforeAcceptance.
		self assert: receiver isPending.
		receiver abandon.
		self assert: receiver isAbandoned.
		self assert: task awaitOutcome isSucceeded ].
	self assert: before + 1 equals: self discardedUnits.
	self should: [ receiver claim ] raise: TransferAbandoned
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testTransferResultRequiresOwnershipOfTheUnit [
	"§4.18.2, §7.5: the descriptor needs a sealed unit of the current process and a root in it
	or a value; it never crosses as an ordinary result."
	| region unit result |
	region := OwnedRegion create.
	self should: [ TransferResult root: 1 unit: 3 ] raise: InvalidArgument.
	unit := TransferUnit define: region.
	result := TransferResult root: 1 unit: unit.
	self assert: result unit == unit.
	self assert: 1 equals: result root.
	self assert: result isReadOnly.
	self should: [ TransferResult root: OrderedCollection new unit: unit ] raise: BoundaryViolation.
	self should: [ ([ TransferResult root: 1 unit: unit ] futureSnapshotting: #(unit)) value ] raise: OwnershipError.
	unit unseal.
	self should: [ TransferResult root: 1 unit: unit ] raise: TransferStateError.
	self should: [ (self transferBlockAnswering: 1) future value ] raise: BoundaryViolation
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testFacilityCheckpointsAreInTheTrace [
	"ADR-011 A.1: the runtime-internal checkpoints of a shared write, a publication and a claim
	are passes of the trace, in their causal order."
	| shared receiver trace |
	shared := SharedStorage size: 1 initial: 0.
	shared at: 1 put: 5.
	self assert: 5 equals: (shared at: 1).
	receiver := TransferReceiver new.
	(self transferBlockAnswering: 1) futureTransferTo: receiver.
	self assert: 1 equals: receiver claim.
	trace := RuntimeDiagnostics checkpointTrace.
	#(sharedWriteBeforeAcceptance childAccepted escrowPublishBeforeAcceptance escrowPublished claimBeforeAcceptance claimAccepted)
		do: [ :name | self assert: (trace includes: name) ].
	self assert: (trace indexOf: #escrowPublished) < (trace indexOf: #claimBeforeAcceptance).
	self assert: (trace indexOf: #claimBeforeAcceptance) < (trace indexOf: #claimAccepted)
]
