"The kernel's tests of the ledger-dependent facilities of ADR-011 C.4 (M2, WS-F2): awaitOutcome
and the Outcome as data (§9.8), exception, the typed and descriptive delivery of a published
failure (§9.7, §19.11; ADR-011 F.3), the cancelled outcome's CancellationDescription (§8.8), the
bearer CancellationCapability (§8.11.4), transfer-result endpoints — claim, abandon, state, the
authority check before inspection (§4.18–4.20, §8.11.8) —, the managed discard of a ready unit
whose recipient terminated (§4.20.4), a late publication to an abandoned endpoint under a
ScheduleScript (§4.20.2), the runtime-internal checkpoints of the facilities in the pass
trace, and the regions of cheaper children (ADR-018 G.2-G.3, M4): a child's region is created at
its first allocation and retired once the child is forgotten — with the units it left sealed and
every managed discard (WS-A7, slice A7.4) —, so the live regions stay bounded however many
children run and whatever transfers they leave behind. The conformance rows these shapes serve
are cited in the comments; the rows themselves live in the Conformance-* packages."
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
		capability isRequested or: [ capability isActive not ] ] future.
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
	self assert: #(1 2 3) asArray equals: root.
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
	self assert: ([ receiver state ] future) value == #pending.
	self should: [ ([ receiver claim ] future) value ] raise: OwnershipError.
	self should: [ ([ receiver abandon ] future) value ] raise: OwnershipError.
	self should: [ ([ [ 1 ] futureTransferTo: receiver ] future) value ] raise: OwnershipError.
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
	| script var receiver var task before |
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
	self should: [ ([ TransferResult root: 1 unit: unit ] future) value ] raise: OwnershipError.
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

{ #category : #fixture }
ConcurrencyFacilitiesTest >> liveRegions [
	"The live regions of the authority tables (RuntimeDiagnostics ledgerCounts, element 9)."
	^ RuntimeDiagnostics ledgerCounts at: 9
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testChildrenThatOnlyComputeCreateNoRegion [
	"ADR-018 G.2-G.3: a child's Process object is runtime-protected and its own region is created
	at its first allocation in its default domain, so children that only compute leave the live
	regions as they were (a few may come and go meanwhile with work of earlier tests)."
	| before futures sum |
	before := self liveRegions.
	futures := (1 to: 400) collect: [ :i | [ i * 2 ] future ].
	sum := futures inject: 0 into: [ :total :f | total + f value ].
	self assert: 160400 equals: sum.
	self assert: self liveRegions - before < 40
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testRegionsOfForgottenChildrenRetire [
	"ADR-018 G.3: each child below allocates, so each creates its own region; once settled and
	forgotten its region retires in a batch, which starts when the forgotten processes reach 256
	or an eighth of the live regions, whichever is more. So 1000 children in rounds of 50 keep the
	live regions within two batches and a round of where they were — not 1000 above them while a
	batch is 256, as in a plain run of the suite. Two: a batch whose worker the system deschedules
	(a machine with more runnable threads than cores) holds the next one back until the pending
	pids reach twice the threshold. A long soak keeps the regions G.3 leaves alone — units in
	escrow, shared storage — so its batches grow with them, and the bound with the batch."
	| before highest batch |
	before := self liveRegions.
	highest := (1 to: 20) inject: before into: [ :peak :round |
		| futures |
		futures := (1 to: 50) collect: [ :i | [ (Array new: 2) size + i + round ] future ].
		futures do: [ :f | f value ].
		peak max: self liveRegions ].
	batch := 256 max: highest // 8.
	self
		assert: highest - before < (batch * 2 + 150)
		description: 'live regions before ', before printString, ', highest ', highest printString
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testARegionDescriptorAnswersAsBeforeItsRegionRetires [
	"ADR-018 G.3: a RegionDescriptor of a child's OwnedRegion answers isSealed false while the
	child lives and after its regions retired with it (a sealed one answers true, as
	testUnitsLeftSealedAndDiscardsRetireWithTheirOwners shows); the 300 allocating children after
	it make a retirement batch run."
	| descriptor futures |
	descriptor := [ OwnedRegion create descriptor ] future value.
	self deny: descriptor isSealed.
	futures := (1 to: 300) collect: [ :i | [ (Array new: 1) size + i ] future ].
	futures do: [ :f | f value ].
	self deny: descriptor isSealed
]

{ #category : #tests }
ConcurrencyFacilitiesTest >> testUnitsLeftSealedAndDiscardsRetireWithTheirOwners [
	"ADR-018 G.3 (WS-A7, slice A7.4): a unit a child leaves sealed — defined over its own region
	and never dissolved, or claimed from its producer and never unsealed — retires once the child
	is forgotten, since only its owner could unseal it, and every managed discard (a result its
	receiver abandoned once it was ready) retires too. So 30 rounds of 20 of each keep the live
	regions within two batches and a round of where they were — each child here leaves up to two
	regions, its home and its unit, so a batch of forgotten pids holds up to twice as many regions,
	and a batch whose worker the system deschedules holds the next one back until the pending pids
	reach twice the threshold (testRegionsOfForgottenChildrenRetire) — where every round left about
	60 regions behind before. A unit's descriptor answers isSealed as
	it did before its region retired."
	| before highest batch var kept |
	before := self liveRegions.
	highest := (1 to: 30) inject: before into: [ :peak :round |
		| futures units |
		futures := (1 to: 20) collect: [ :i |
			[ | region |
				region := OwnedRegion create.
				region allocateDuring: [ Array new: 2 ].
				TransferUnit define: region ] future ].
		units := futures collect: [ :f | f value ].
		kept isNil ifTrue: [ kept := units first ].
		(1 to: 20) do: [ :i |
			| receiver |
			receiver := TransferReceiver new.
			[ TransferResult build: [ Array with: i ] ] futureTransferTo: receiver.
			[ receiver isReady ] whileFalse: [ Processor yield ].
			receiver abandon ].
		((1 to: 20) collect: [ :i |
			[ | receiver |
				receiver := TransferReceiver new.
				[ TransferResult build: [ Array with: i ] ] futureTransferTo: receiver.
				receiver claim size ] future ]) do: [ :f | f value ].
		peak max: self liveRegions ].
	batch := 256 max: highest // 8.
	self
		assert: highest - before < (batch * 4 + 200)
		description: 'live regions before ', before printString, ', highest ', highest printString.
	self assert: kept isSealed.
	self assert: kept region isSealed
]
