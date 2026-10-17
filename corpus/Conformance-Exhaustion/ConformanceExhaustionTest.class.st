"Conformance tests of the required exhaustion rows of stage 2 (spec §27.6.10 rows 1 and 2, §34.3
'resource failure before escrow publication'; ADR-011 G, C.3; docs/conformance.md 'Fault
injection'): an admission or application allocation failing immediately before compound
acceptance establishes nothing (X-27.6.10-01), an application allocation failing after child
acceptance settles the accepted child with a safe minimal failure and returns its authority
(X-27.6.10-02), and an admission failure before escrow publication leaves the producer with a
safe failure, the receiver failed and no escrow (F-34.3-027).

Every test runs its scenario under failAt:class:operation:during:, which installs the counting
governor of RuntimeFaultInjection runtime-wide for the block's extent (reference mode runs
nothing else, ADR-011 G) and asserts that the governor fired, so an injection never passes
vacuously; the operation discriminator targets one acceptance (childCreate, regionCreate,
sharedStorageCreate, endpointCreate, escrowPublish). Footprints are compared through
RuntimeDiagnostics ledgerCounts. In an image without the cargo feature fault-injection the
primitive answers #notAvailable: the helper notes the skip on the Transcript and the test
returns without asserting (SUnit has no skip protocol and manytalk test no skipped status yet),
which is why the stage-2 gate runs the fault-injection build. The transfer and awaitOutcome
legs are forward-written against ADR-011 and fail until WS-F2 and WS-C land."
Class {
	#name : #ConformanceExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #injecting }
ConformanceExhaustionTest >> failAt: pointSymbol class: classSymbol operation: operationSymbol during: aBlock [
	"Run aBlock with the governor of RuntimeFaultInjection installed (nth: 1); answer true when
	it fired, nil when the image has no fault hook (the caller returns: the test is a skip in
	all but name), and fail the test when the injection point was never reached."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: classSymbol operation: operationSymbol nth: 1 during: aBlock.
	fired == #notAvailable ifTrue: [
		Transcript show: self printString; show: ' skipped: needs feature fault-injection'; cr.
		^ nil ].
	self
		assert: fired == true
		description: 'the injection point ', pointSymbol printString, ' of ', operationSymbol printString, ' was never reached'.
	^ true
]

{ #category : #fixture }
ConformanceExhaustionTest >> footprint [
	"The admission-ledger footprint { children. childrenCapacity. endpoints. endpointsCapacity.
	pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. ... } (ADR-011 C.4)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeChildAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	| before signalled handle |
	"§27.6.10 row 1 'Immediately before compound acceptance → No child, lease, endpoint, or
	partial authority change is established' (§27.6.3; ADR-011 G: childCreate consults the hook
	with class #admission before reserve): [ 42 ] future signals ResourceExhausted
	synchronously, answers no handle and leaves the ledger footprint unchanged; a future created
	afterwards runs."
	before := self footprint.
	signalled := false.
	handle := nil.
	(self failAt: #beforeCompoundAcceptance class: #admission operation: #childCreate during: [
		handle := [ [ 42 ] future ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ])
			ifNil: [ ^ self ].
	self assert: signalled.
	self assert: handle isNil.
	self assert: before equals: self footprint.
	self assert: 42 equals: [ 42 ] future value
]

{ #category : #tests }
ConformanceExhaustionTest >> testApplicationFailureBeforeChildAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	| before signalled handle |
	"§27.6.10 row 1, the application allocation of the handle (ADR-011 G: childCreate consults
	the hook with class #application before allocating the handle; the handle objects are
	Admission-class allocations whose failure is a pre-acceptance failure): the creation signals
	ResourceExhausted, answers no handle and leaves the footprint unchanged. Forward-written: the
	slice-1 primitive consults the hook with class #admission for both steps (WS-A)."
	before := self footprint.
	signalled := false.
	handle := nil.
	(self failAt: #beforeCompoundAcceptance class: #application operation: #childCreate during: [
		handle := [ [ 42 ] future ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ])
			ifNil: [ ^ self ].
	self assert: signalled.
	self assert: handle isNil.
	self assert: before equals: self footprint
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeRegionAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	| before signalled answer |
	"§27.6.10 row 1 for region creation (§4.12.1; ADR-011 G 'and so on for every operation of
	the enum', operation #regionCreate): OwnedRegion create signals ResourceExhausted, answers
	nothing and leaves the footprint unchanged when its admission step fails; it works again
	afterwards. Forward-written: regionCreate does not consult the hook yet (WS-A)."
	before := self footprint.
	signalled := false.
	answer := nil.
	(self failAt: #beforeCompoundAcceptance class: #admission operation: #regionCreate during: [
		answer := [ OwnedRegion create ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ])
			ifNil: [ ^ self ].
	self assert: signalled.
	self assert: answer isNil.
	self assert: before equals: self footprint.
	self assert: OwnedRegion create class == OwnedRegion
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeSharedStorageAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	| before signalled answer |
	"§27.6.10 row 1 for shared storage (§4.14.1; ADR-011 G, operation #sharedStorageCreate): a
	shared storage has no ledger record (ADR-011 E.1), so the allocation the hook guards is the
	storage object itself, an application-class allocation of the creating process;
	SharedStorage size:initial: signals ResourceExhausted, answers nothing and leaves the
	footprint unchanged when it fails; it works again afterwards."
	before := self footprint.
	signalled := false.
	answer := nil.
	(self failAt: #beforeCompoundAcceptance class: #application operation: #sharedStorageCreate during: [
		answer := [ SharedStorage size: 2 initial: 0 ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ])
			ifNil: [ ^ self ].
	self assert: signalled.
	self assert: answer isNil.
	self assert: before equals: self footprint.
	self assert: 2 equals: (SharedStorage size: 2 initial: 0) size
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeEndpointAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	| before log recipient |
	"§27.6.10 row 1 for the transfer acceptances: TransferReceiver new (operation
	#endpointCreate) and a transfer-mode future (operation #childCreate with a bound receiver)
	each signal ResourceExhausted, answer nothing and leave the endpoint and child counts
	unchanged; a receiver created afterwards is #pending. Forward-written: the transfer
	protocol (WS-F2, WS-C)."
	before := self footprint.
	log := SharedStorage size: 4 initial: nil.
	(self failAt: #beforeCompoundAcceptance class: #admission operation: #endpointCreate during: [
		recipient := Task
			execute: [ log at: 1 put: ([ TransferReceiver new. #created ] on: ResourceExhausted do: [ :e | e return: #exhausted ]). #done ]
			snapshotting: #(log).
		recipient observation value ])
			ifNil: [ ^ self ].
	self assert: (log at: 1) == #exhausted.
	self assert: before equals: self footprint.
	(self failAt: #beforeCompoundAcceptance class: #admission operation: #childCreate during: [
		recipient := Task
			execute: [
				| endpoint |
				endpoint := TransferReceiver new.
				log at: 2 put: ([ [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: endpoint. #spawned ] on: ResourceExhausted do: [ :e | e return: #exhausted ]).
				log at: 3 put: endpoint state.
				#done ]
			snapshotting: #(log).
		recipient observation value ])
			ifNil: [ ^ self ].
	self assert: (log at: 2) == #exhausted.
	self assert: (log at: 3) == #pending.
	self assert: (before at: 1) equals: (self footprint at: 1)
]

{ #category : #tests }
ConformanceExhaustionTest >> testApplicationFailureAfterChildAcceptanceSettlesSafely [
	<conforms: 'X-27.6.10-02'>
	| before log future error outcome |
	"§27.6.10 row 2 'After child acceptance but before application execution → Accepted child
	records a safe failure, settles, and returns its authority' (§27.6.7; ADR-011 G: the child's
	materialisation consults the hook after acceptance): the handle exists, the body never runs,
	the outcome is a failure with the application-exhaustion reason — delivered as control
	without allocation (a minimal failure, §27.6.4) and as data — and the child record has
	settled, the child count back at the baseline. Forward-written legs: the reason of a minimal
	FailureDescription and awaitOutcome (ADR-011 F.2, H.1)."
	before := self footprint.
	log := SharedStorage size: 1 initial: nil.
	future := nil.
	(self failAt: #afterChildAcceptance class: #application operation: #childCreate during: [
		future := [ log at: 1 put: #ran. #done ] futureSnapshotting: #(log).
		error := [ future value. nil ] on: Error do: [ :e | e return: e ] ])
			ifNil: [ ^ self ].
	self assert: future notNil.
	self assert: future isFailed.
	self assert: (log at: 1) isNil.
	self assert: error notNil.
	self assert: ((error isKindOf: ResourceExhausted) or: [ error isKindOf: IndependentFailure ]).
	self assert: (before at: 1) equals: (self footprint at: 1).
	(error isKindOf: IndependentFailure)
		ifTrue: [ self assert: error failureDescription reason == #applicationExhaustion ].
	outcome := future awaitOutcome.
	self assert: outcome isFailed.
	self assert: outcome failureDescription isMinimal.
	self assert: outcome failureDescription reason == #applicationExhaustion
]

{ #category : #tests }
ConformanceExhaustionTest >> testResourceFailureBeforeEscrowPublicationFailsSafely [
	<conforms: 'F-34.3-027'>
	| before log recipient |
	"§34.3 'resource failure before escrow publication' (§4.18.3: 'resources needed for escrow
	and disposition' are validated before acceptance, 'Failure before acceptance: the future or
	task establishes a safe failure'; ADR-011 G: publication consults the hook with operation
	#escrowPublish before revoking the producer's authority): with the admission step failing
	the producer's outcome is a safe failure with the admission reason, the receiver is #failed,
	claim delivers that failure, no escrow exists (no ready endpoint, no discarded unit) and the
	governor fired. Forward-written: the transfer protocol and awaitOutcome (WS-F2, WS-C)."
	before := self footprint.
	log := SharedStorage size: 4 initial: nil.
	(self failAt: #beforeCompoundAcceptance class: #admission operation: #escrowPublish during: [
		recipient := Task
			execute: [
				| endpoint producer |
				endpoint := TransferReceiver new.
				producer := [ TransferResult build: [ Array new: 3 ] ] futureTransferTo: endpoint.
				log at: 1 put: producer awaitOutcome isFailed.
				log at: 2 put: endpoint state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: Error do: [ :e | e return: e class name ]).
				log at: 4 put: producer awaitOutcome failureDescription reason.
				#done ]
			snapshotting: #(log).
		recipient observation value ])
			ifNil: [ ^ self ].
	self assert: (log at: 1).
	self assert: (log at: 2) == #failed.
	self deny: (log at: 3) == #claimed.
	self assert: (log at: 4) == #admissionExhaustion.
	self assert: (before at: 6) equals: (self footprint at: 6).
	self assert: (before at: 8) equals: (self footprint at: 8)
]
