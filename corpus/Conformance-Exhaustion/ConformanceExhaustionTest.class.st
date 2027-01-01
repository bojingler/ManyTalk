"Conformance tests of the required exhaustion rows of stage 2 (spec §27.6.10 rows 1 and 2, §34.3
'resource failure before escrow publication'; ADR-011 G, C.3; docs/maintain/conformance.md 'Fault
injection'): an admission or application allocation failing immediately before compound
acceptance establishes nothing (X-27.6.10-01), an application allocation failing after child
acceptance settles the accepted child with a safe minimal failure and returns its authority
(X-27.6.10-02) — a transfer-mode child's endpoint failing with it, so that its claim answers at
once (slice WS-K12) —, and an admission failure before escrow publication leaves the producer with a
safe failure, the receiver failed and no escrow (F-34.3-027).

Every test runs its scenario under failAt:class:operation:during:, which installs the counting
governor of RuntimeFaultInjection runtime-wide for the block's extent (reference mode runs
nothing else, ADR-011 G) and asserts that the governor fired, so an injection never passes
vacuously; the operation discriminator targets one acceptance (childCreate, regionCreate,
sharedStorageCreate, rangeRegister, endpointCreate, escrowPublish). Footprints are compared through
RuntimeDiagnostics ledgerCounts: a creation that fails before anything is established leaves the
whole record unchanged. The governor counts every matching step of the operation it targets, so
a scenario under a childCreate governor spawns no helper task before the creation it means to
fail: the test process itself is the recipient of the transfer legs. In an image without the
cargo feature fault-injection
the primitive answers #notAvailable and every test skips (TestCase >> skip:, reported as the
status skipped with the message 'needs feature fault-injection'), so the rows become passing
only from the results of the fault-injection build (cargo build --release --features
fault-injection -p manytalk)."
Class {
	#name : #ConformanceExhaustionTest,
	#superclass : #TestCase,
	#category : 'Conformance-Exhaustion'
}

{ #category : #running }
ConformanceExhaustionTest >> setUp [
	"The tests compare the counts of the whole image (SystemAtRest)."
	super setUp.
	SystemAtRest awaitFor: self
]

{ #category : #injecting }
ConformanceExhaustionTest >> failAt: pointSymbol class: classSymbol operation: operationSymbol during: aBlock [
	"Run aBlock with the governor of RuntimeFaultInjection installed (nth: 1); answer true when
	it fired, skip the test when the image has no fault hook (the primitive answers
	#notAvailable), and fail the test when the injection point was never reached."
	| fired |
	fired := RuntimeFaultInjection failAt: pointSymbol class: classSymbol operation: operationSymbol nth: 1 during: aBlock.
	fired == #notAvailable ifTrue: [ self skip: 'needs feature fault-injection' ].
	self
		assert: fired == true
		description: 'the injection point ', pointSymbol printString, ' of ', operationSymbol printString, ' was never reached'.
	^ true
]

{ #category : #fixture }
ConformanceExhaustionTest >> footprint [
	"The admission-ledger footprint { children. childrenCapacity. endpoints. endpointsCapacity.
	pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. regions.
	sharedStorages } (ADR-011 C.4)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeChildAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	<conforms: 'F-34.3-142'>
	| before var signalled var handle |
	"§27.6.10 row 1 'Immediately before compound acceptance → No child, lease, endpoint, or
	partial authority change is established' (§27.6.3; ADR-011 G: childCreate consults the hook
	with class #admission before reserve): [ 42 ] future signals ResourceExhausted
	synchronously, answers no handle and leaves the ledger footprint unchanged; a future created
	afterwards runs."
	before := self footprint.
	signalled := false.
	handle := nil.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #childCreate during: [
		handle := [ [ 42 ] future ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ].
	self assert: signalled.
	self assert: handle isNil.
	self assert: before equals: self footprint.
	self assert: 42 equals: [ 42 ] future value
]

{ #category : #tests }
ConformanceExhaustionTest >> testApplicationFailureBeforeChildAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	<conforms: 'F-34.3-142'>
	| before var signalled var handle |
	"§27.6.10 row 1, the application allocation of the handle (ADR-011 G: childCreate consults
	the hook with class #application before allocating the handle, after the admission step
	reserved the record; the reservation is released): the creation signals ResourceExhausted,
	answers no handle and leaves the footprint unchanged."
	before := self footprint.
	signalled := false.
	handle := nil.
	self failAt: #beforeCompoundAcceptance class: #application operation: #childCreate during: [
		handle := [ [ 42 ] future ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ].
	self assert: signalled.
	self assert: handle isNil.
	self assert: before equals: self footprint
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeRegionAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	<conforms: 'F-34.3-142'>
	| before var signalled var answer |
	"§27.6.10 row 1 for region creation (§4.12.1; ADR-011 G 'and so on for every operation of
	the enum', operation #regionCreate): OwnedRegion create signals ResourceExhausted, answers
	nothing and leaves the footprint unchanged — the region count included, because the hook
	precedes the region's creation — when its admission step fails; it works again afterwards."
	before := self footprint.
	signalled := false.
	answer := nil.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #regionCreate during: [
		answer := [ OwnedRegion create ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ].
	self assert: signalled.
	self assert: answer isNil.
	self assert: before equals: self footprint.
	self assert: OwnedRegion create class == OwnedRegion
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeSharedStorageAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	<conforms: 'F-34.3-142'>
	| before var signalled var answer |
	"§27.6.10 row 1 for shared storage (§4.14.1; ADR-011 G, operation #sharedStorageCreate): a
	shared storage has no ledger record (ADR-011 E.1), so the allocation the hook guards is the
	storage object itself, an application-class allocation of the creating process;
	SharedStorage size:initial: signals ResourceExhausted, answers nothing and leaves the
	footprint unchanged when it fails; it works again afterwards."
	before := self footprint.
	signalled := false.
	answer := nil.
	self failAt: #beforeCompoundAcceptance class: #application operation: #sharedStorageCreate during: [
		answer := [ SharedStorage size: 2 initial: 0 ] on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ].
	self assert: signalled.
	self assert: answer isNil.
	self assert: before equals: self footprint.
	self assert: 2 equals: (SharedStorage size: 2 initial: 0) size
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeARangeIsRegisteredEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	<conforms: 'F-34.3-142'>
	| control before kept |
	"§27.6.10 row 1 for the registration of ranges of a shared storage (§4.13.3, §4.14.1; operation
	#rangeRegister): a batch and a single range each signal ResourceExhausted, and nothing is
	registered: what was registered before is all there is, and the same ranges are registered
	afterwards. What is refused for another reason does not reach the point."
	control := SharedStorage managedSize: 6 initial: 0.
	kept := control registerRangeFrom: 1 length: 1.
	before := self footprint.
	{
		[ control registerDisjointRanges: #( #(2 2) #(4 1) ) ].
		[ control registerRangeFrom: 2 length: 2 ] } do: [ :each |
			| var signalled |
			signalled := false.
			self failAt: #beforeCompoundAcceptance class: #admission operation: #rangeRegister during: [
				self should: [ control registerRangeFrom: 1 length: 2 ] raise: InvalidFootprint.
				each on: ResourceExhausted do: [ :e | signalled := true. e return: nil ] ].
			self assert: signalled.
			self assert: 1 equals: control registeredFootprints size.
			self assert: control registeredFootprints first == kept ].
	self assert: before equals: self footprint.
	self assert: 2 equals: (control registerDisjointRanges: #( #(2 2) #(4 1) )) size
]

{ #category : #tests }
ConformanceExhaustionTest >> testAdmissionFailureBeforeEndpointAcceptanceEstablishesNothing [
	<conforms: 'X-27.6.10-01'>
	<conforms: 'F-34.3-142'>
	| var before var created endpoint var spawned after |
	"§27.6.10 row 1 for the transfer acceptances: TransferReceiver new (operation
	#endpointCreate) and a transfer-mode future (operation #childCreate with a bound receiver)
	each signal ResourceExhausted, answer nothing and leave the children and every endpoint count
	unchanged — the first leaves the whole footprint unchanged —; a receiver created afterwards is
	#pending and stays so when its producer's creation fails. The test process is the recipient
	(§4.18.1: the receiver is bound to the creating process's domain): a helper task would itself
	be the first childCreate the second governor counts."
	before := self footprint.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #endpointCreate during: [
		created := [ TransferReceiver new. #created ] on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
	self assert: created == #exhausted.
	self assert: before equals: self footprint.
	endpoint := TransferReceiver new.
	self assert: endpoint state == #pending.
	before := self footprint.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #childCreate during: [
		spawned := [ [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: endpoint. #spawned ] on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
	self assert: spawned == #exhausted.
	self assert: endpoint state == #pending.
	after := self footprint.
	self assert: (before at: 1) equals: (after at: 1).
	self assert: (before at: 3) equals: (after at: 3).
	self assert: (before at: 5) equals: (after at: 5).
	self assert: (before at: 6) equals: (after at: 6).
	"The endpoint is still bindable: a producer created afterwards publishes into it."
	self assert: (Task execute: [ TransferResult build: [ Array new: 1 ] ] transferTo: endpoint) observation value isNil.
	self assert: 1 equals: endpoint claim size
]

{ #category : #tests }
ConformanceExhaustionTest >> testApplicationFailureAfterChildAcceptanceSettlesSafely [
	<conforms: 'X-27.6.10-02'>
	<conforms: 'F-34.3-142'>
	| before log var future var error outcome |
	"§27.6.10 row 2 'After child acceptance but before application execution → Accepted child
	records a safe failure, settles, and returns its authority' (§27.6.7; ADR-011 G: the child's
	materialisation consults the hook after acceptance): the handle exists, the body never runs,
	the outcome is a failure with the application-exhaustion reason — delivered as control
	without allocation (a minimal failure, §27.6.4, materialised as a #minimal FailureDescription
	at the first observation, ADR-011 round 2) and as data — and the child record has settled,
	the child count back at the baseline."
	before := self footprint.
	log := SharedStorage size: 1 initial: nil.
	future := nil.
	self failAt: #afterChildAcceptance class: #application operation: #childCreate during: [
		future := [ log at: 1 put: #ran. #done ] future.
		error := [ future value. nil ] on: Error do: [ :e | e return: e ] ].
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
ConformanceExhaustionTest >> testATransferChildRefusedAfterAcceptanceFailsItsEndpointAtOnce [
	| endpoint before var receiver var claimed after |
	"§27.6.10 row 2 for a transfer-mode child (§4.20.3, §4.20.4; ADR-028 O.4 item 4, slice
	WS-K12): a child whose materialisation the governor refuses after its acceptance takes its
	endpoint step as it settles, as a producer's settlement does. The receiver is #failed at once
	and its claim answers the child's application-exhaustion failure without waiting — before the
	slice the endpoint stayed #pending, and a claim waited until its recipient, here the test
	process, terminated —; the endpoint record goes with the child's, the footprint one pending
	endpoint lighter."
	endpoint := TransferReceiver new.
	before := self footprint.
	self failAt: #afterChildAcceptance class: #application operation: #childCreate during: [
		receiver := [ TransferResult build: [ Array new: 1 ] ] futureTransferTo: endpoint ].
	self assert: receiver == endpoint.
	self assert: endpoint state == #failed.
	claimed := [ endpoint claim. #claimed ] on: Error do: [ :e | e return: e ].
	self deny: claimed == #claimed.
	self assert: ((claimed isKindOf: ResourceExhausted) or: [ claimed isKindOf: IndependentFailure ]).
	(claimed isKindOf: IndependentFailure)
		ifTrue: [ self assert: claimed failureDescription reason == #applicationExhaustion ].
	after := self footprint.
	self assert: (before at: 1) equals: (after at: 1).
	self assert: (before at: 3) - 1 equals: (after at: 3).
	self assert: (before at: 5) - 1 equals: (after at: 5)
]

{ #category : #tests }
ConformanceExhaustionTest >> testResourceFailureBeforeEscrowPublicationFailsSafely [
	<conforms: 'F-34.3-027'>
	| before log var recipient |
	"§34.3 'resource failure before escrow publication' (§4.18.3: 'resources needed for escrow
	and disposition' are validated before acceptance, 'Failure before acceptance: the future or
	task establishes a safe failure'; ADR-011 G: publication consults the hook with operation
	#escrowPublish before revoking the producer's authority): with the admission step failing
	the producer's outcome is a safe failure with the admission reason, the receiver is #failed,
	claim delivers that failure, no escrow exists (no ready endpoint, no discarded unit) and the
	governor fired. The producer is spawned with Task execute:transferTo: so that its outcome is
	observable (futureTransferTo: answers the receiver, §8.11.3)."
	before := self footprint.
	log := SharedStorage size: 4 initial: nil.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #escrowPublish during: [
		recipient := Task
			execute: [
				| endpoint producer |
				endpoint := TransferReceiver new.
				producer := (Task execute: [ TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				log at: 1 put: producer awaitOutcome isFailed.
				log at: 2 put: endpoint state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: Error do: [ :e | e return: e class name ]).
				log at: 4 put: producer awaitOutcome failureDescription reason.
				#done ].
		recipient observation value ].
	self assert: (log at: 1).
	self assert: (log at: 2) == #failed.
	self deny: (log at: 3) == #claimed.
	self assert: (log at: 4) == #admissionExhaustion.
	self assert: (before at: 6) equals: (self footprint at: 6).
	self assert: (before at: 8) equals: (self footprint at: 8)
]

{ #category : #tests }
ConformanceExhaustionTest >> testASendAtExhaustionIsAResourceFailureBeforeAcceptance [
	<conforms: 'C-6-018'>
	<conforms: 'X-27.6.10-08'>
	<conforms: 'F-34.3-142'>
	| actor region root envelope before var refused |
	"Foundation §15.10, §27.6.10, Companion §3.7 (slice A14): an admission failure at a send
	(operation #actorSend) signals ResourceExhausted, never MailboxFull: no message is accepted,
	the footprint is unchanged and the transfer argument the send carried stays the sender's."
	actor := (Actor spawn: OrderedCollection) reference.
	(actor request: #yourself) value.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: #stays ].
	envelope := TransferArgument root: root unit: (TransferUnit define: region).
	before := self footprint.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #actorSend during: [
		refused := [ actor send: #value: with: envelope. #accepted ]
			on: ResourceExhausted
			do: [ :e | e return: #exhausted ] ].
	self assert: refused == #exhausted.
	self assert: before equals: self footprint.
	self assert: #prepared equals: envelope state.
	self assert: envelope unit isSealed.
	envelope unit unseal.
	self assert: #stays equals: (envelope root at: 1).
	self assert: actor == (actor request: #yourself) value
]

{ #category : #tests }
ConformanceExhaustionTest >> testAWaitingSendDoesNotWaitForRuntimeResources [
	<conforms: 'C-6-019'>
	<conforms: 'X-27.6.10-08'>
	<conforms: 'F-34.3-142'>
	| actor before var refused |
	"Foundation §15.10, Companion §3.6–3.7 (slice A14): a waiting mailbox waits for capacity,
	never for runtime admission resources — an admission failure at the send ends it at once with
	ResourceExhausted, nothing accepted."
	actor := (Actor spawn: OrderedCollection with: (ActorSpec build: [ :spec | spec capacity: 4; admission: #wait ])) reference.
	(actor request: #yourself) value.
	before := self footprint.
	self failAt: #beforeCompoundAcceptance class: #admission operation: #actorSend during: [
		refused := [ (actor request: #yourself) value. #accepted ]
			on: ResourceExhausted
			do: [ :e | e return: #exhausted ] ].
	self assert: refused == #exhausted.
	self assert: before equals: self footprint.
	self assert: actor == (actor request: #yourself) value
]

{ #category : #tests }
ConformanceExhaustionTest >> testActorCreationAdmissionFailureEstablishesNothing [
	<conforms: 'F-34.3-142'>
	<conforms: 'F-34.3-590'>
	<conforms: 'X-27.6.10-09'>
	"Foundation §15.12.2, §27.6.10: a resource failure immediately before the acceptance, for an actor from a unit and for one with a unit among the
	arguments of its initializer. No actor, and the unit and its argument are what they were."
	{ [ :argument | Actor createFrom: argument spec: (ActorSpec named: 'exhausted 1') ].
		[ :argument | Actor createWith: [ :it | it root ] asSafeCallable arguments: { argument } spec: (ActorSpec named: 'exhausted 2') ] }
		doWithIndex: [ :create :i |
			| region root argument before var refused |
			region := OwnedRegion create.
			root := region allocateDuring: [ Array with: #stays ].
			argument := TransferArgument root: root unit: (TransferUnit define: region).
			before := self footprint.
			self failAt: #beforeCompoundAcceptance class: #admission operation: #actorSpawn during: [
				refused := [ create value: argument. #accepted ] on: ResourceExhausted do: [ :e | e return: #exhausted ] ].
			self assert: refused == #exhausted.
			self assert: before equals: self footprint.
			self deny: (RuntimeDiagnostics actors anySatisfy: [ :row | (row at: 1) = ('exhausted ', i printString) ]).
			self assert: #prepared equals: argument state.
			self assert: region isSealed.
			self assert: #stays equals: (root at: 1).
			self assert: (create value: argument) initialization value isNil not ]
]

{ #category : #tests }
ConformanceExhaustionTest >> testAnInitializationThatCannotBeStarted [
	"Foundation §15.12.2, §15.12.3: after the acceptance a lack of resources is no refusal any more. The creation answers, the initialization has failed,
	the actor ends without a turn, and the unit stays with it. An actor from a unit has no first turn, so nothing can fail there."
	| region root argument var creation tests log reporter |
	tests := ActorTest new.
	log := tests newLog.
	reporter := tests recorderOn: log named: 'reporter'.
	(reporter request: #yourself) value.
	region := OwnedRegion create.
	root := region allocateDuring: [ Array with: 1 ].
	argument := TransferArgument root: root unit: (TransferUnit define: region).
	self failAt: #afterChildAcceptance class: #application operation: #actorTurn during: [
		creation := Actor createWith: [ :it | it root ] asSafeCallable arguments: { argument } spec: (ActorSpec reporter: reporter) ].
	(reporter request: #yourself) value.
	self assert: #(#failed #initialization) asArray equals: (tests entriesOf: log) asArray.
	self assert: creation initialization awaitOutcome isFailed.
	self assert: creation reference state == #terminated.
	self should: [ creation reference send: #size ] raise: ActorUnavailable.
	self assert: #accepted equals: argument state.
	self should: [ root at: 1 ] raise: OwnershipError.
	self should: [ region unit ] raise: OwnershipError
]
