"Conformance tests for shared storage as versioned cells (spec §4.14; ADR-011 E), transfer units
(§4.17) and transfer endpoints (§4.18–4.20; Companion §1.5, §5; ADR-011 C.3–C.6): a write of a
process-owned reference is rejected with BoundaryViolation before the cell changes while values,
shared objects and protocol objects are stored (F-34.3-017; M5 adds the same rule for a shared
region's object and for a var class variable, outside and inside Transaction atomic:, ADR-019
Q.3 — skeletons of WS-D5's round 1; the var class variable's runs since WS-T2.2, the shared
region's since WS-A9.4); the read-only mode is
checked before anything else; the management control is owner-bound; global bindings are shared
storage under the same rule (§4.9, ADR-011 E.3); shared references outlive their manager
(C-6-003); a transfer unit seals its region and dissolves again; and the endpoint protocol —
publication racing
recipient termination and claim (F-34.3-011), re-validation after a mutation of a defined unit
(F-34.3-026), cancellation before and after claim acceptance (F-34.3-028), repeated claims
(F-34.3-029), the sequential orders of claim and abandonment (F-34.3-030), recipient termination
while the producer is pending (F-34.3-031), late completion after abandonment (F-34.3-032),
managed discard leaving nothing claimable (F-34.3-033; since M4 also with a structured borrower
whose alias, kept after its lease returned, revives nothing, a skeleton of WS-D4 that runs since
WS-F3.6), no implicit claim through value or
awaitOutcome (F-34.3-112), a late claim of a result whose producer has ended (F-34.3-337), the
receiver as a non-authorizing capture (F-34.3-146), and the stale shareability assessment (C-6-010,
C-6-015, C-6-016). Every method cites its §34.3 or Companion §6 bullet.

Recipients are tasks, so that a receiving domain can terminate inside a test; they create their
receiver (TransferReceiver new), spawn the producer (ADR-011 C.6) and report through
SharedStorage cells — a receiver crosses into the log as a non-authorizing reference whose state
any holder may read (§4.18.4, harness requirement 3) while claim and abandon stay bound to the
recipient (OwnershipError elsewhere). Transfer-result creation answers the designated receiver,
not an observation handle (§8.11.3, §4.18.1: 'the receiver is not an ordinary repeatedly
observable future result'), so a test that asserts the producer's own outcome spawns it with
Task execute:transferTo: and logs the task's observation Future, which crosses as a protocol
object; a producer whose outcome is not asserted is spawned with futureTransferTo:. A child's
failure reaches an observer typed when its class has a typed escape schema (ADR-011 F.3,
§19.11.8): the tests expect BoundaryViolation and OwnershipError, not IndependentFailure.
Interleaving rows bind the runtime-internal checkpoints of ADR-011 A.1 to the roles 'producer'
and 'recipient' with checkpoint:for:, one method per order. Every test passes since WS-F2 and
WS-C landed (M2 round 2)."
Class {
	#name : #ConformanceTransferTest,
	#superclass : #TestCase,
	#category : 'Conformance-Transfer'
}

{ #category : #fixture }
ConformanceTransferTest >> settle: aFuture [
	"Yield until aFuture is terminal; answer it."
	[ aFuture isPending ] whileTrue: [ Processor yield ].
	^ aFuture
]

{ #category : #fixture }
ConformanceTransferTest >> footprint [
	"The admission-ledger footprint { children. childrenCapacity. endpoints. endpointsCapacity.
	pendingEndpoints. readyEndpoints. abandonedEndpoints. discardedUnits. ... } (ADR-011 C.4)."
	^ RuntimeDiagnostics ledgerCounts
]

{ #category : #fixture }
ConformanceTransferTest >> readyEndpointsOf: aFootprint [
	^ aFootprint at: 6
]

{ #category : #fixture }
ConformanceTransferTest >> discardedUnitsOf: aFootprint [
	^ aFootprint at: 8
]

{ #category : #tests }
ConformanceTransferTest >> testSharedWriteRejectsOwnedReferenceBeforeMutation [
	<conforms: 'F-34.3-017'>
	| shared owned readOnly |
	shared := SharedStorage size: 3 initial: 0.
	owned := OrderedCollection new.
	"A process-owned identity object never enters shared storage: BoundaryViolation, and the
	cell keeps its value (§4.14.2)."
	self should: [ shared at: 1 put: owned ] raise: BoundaryViolation.
	self assert: (shared at: 1) equals: 0.
	"An ordinary block is rejected alike (F-34.3-143), as is a value embedding an owned
	identity reference (§6.8.4)."
	self should: [ shared at: 1 put: [ 3 ] ] raise: BoundaryViolation.
	self should: [ shared at: 1 put: 1 -> owned ] raise: BoundaryViolation.
	self assert: (shared at: 1) equals: 0.
	"Values, read-only literals, shared objects and protocol objects are stored."
	shared at: 1 put: 42.
	self assert: (shared at: 1) equals: 42.
	shared at: 2 put: 'text'.
	self assert: (shared at: 2) equals: 'text'.
	shared at: 3 put: #(1 2 3).
	self assert: (shared at: 3) equals: #(1 2 3).
	shared at: 3 put: 1 -> 'one'.
	self assert: (shared at: 3) key equals: 1.
	shared at: 3 put: Transcript.
	self assert: (shared at: 3) == Transcript.
	shared at: 3 put: OrderedCollection.
	self assert: (shared at: 3) == OrderedCollection.
	shared at: 3 put: shared readOnly.
	self assert: (shared at: 3) isReadOnly.
	self assert: ((shared at: 3) at: 1) equals: 42.
	"A read-only reference rejects every write before inspecting the value or the index."
	readOnly := shared readOnly.
	self should: [ readOnly at: 1 put: owned ] raise: OwnershipError.
	self should: [ readOnly at: 1 put: 7 ] raise: OwnershipError.
	self should: [ readOnly at: 9 put: 7 ] raise: OwnershipError.
	self assert: (readOnly at: 1) equals: 42.
	self assert: readOnly isReadOnly.
	self deny: shared isReadOnly.
	"Bounds are checked before the value."
	self should: [ shared at: 0 put: 1 ] raise: SubscriptOutOfBounds.
	self should: [ shared at: 4 put: owned ] raise: SubscriptOutOfBounds.
	self should: [ shared at: 4 ] raise: SubscriptOutOfBounds.
	self should: [ shared at: 'x' ] raise: SubscriptOutOfBounds.
	self assert: shared size equals: 3.
	self assert: readOnly size equals: 3
]

{ #category : #tests }
ConformanceTransferTest >> testSharedRegionWritesRejectOwnedReferencesBeforeMutation [
	<conforms: 'F-34.3-017'>
	| shared slots owned refused |
	"§34.3 'shared writes rejecting owned references before mutation', the shared-region leg of
	stage 5 (§4.14.5 'Stored references'; ADR-019 J.4, D.4, Q.3): a store into an object of a
	shared region is validated for repeated sharing before the slot changes, outside a
	transaction and inside one alike. A process-owned Array stored into an Array the region
	allocated is BoundaryViolation outside a transaction and inside one, where the transaction
	handles it, goes on and commits its other write; the slot keeps its value."
	shared := SharedRegion create.
	slots := shared allocateDuring: [ Array with: #entry with: #entry ].
	owned := Array with: #owned.
	self should: [ slots at: 1 put: owned ] raise: BoundaryViolation.
	self assert: #entry equals: (slots at: 1).
	refused := Transaction atomic: [
		| fault |
		fault := [ slots at: 1 put: owned. #stored ]
			on: BoundaryViolation
			do: [ :e | e return: #BoundaryViolation ].
		slots at: 2 put: #committed.
		fault ].
	self assert: #BoundaryViolation equals: refused.
	self assert: #entry equals: (slots at: 1).
	self assert: #committed equals: (slots at: 2)
]

{ #category : #tests }
ConformanceTransferTest >> testRegionZeroWritesRejectOwnedReferencesBeforeMutation [
	<conforms: 'F-34.3-017'>
	| owned refused |
	"§34.3 'shared writes rejecting owned references before mutation', the region-0 leg of stage 5
	(§3.4.1, §4.9.1: a mutable class-side binding is shared storage; ADR-019 D.7, D.4, Q.3): a var
	class variable is a region-0 location that ordinary and transactional writes reach under its
	orec. Storing a process-owned Array into it fails with BoundaryViolation before the binding
	changes — outside a transaction, and inside one, where the transaction handles it and goes
	on —; a value stored inside the transaction is published by its commit."
	owned := Array with: #owned.
	ConformanceSharedBinding current: #entry.
	self should: [ ConformanceSharedBinding current: owned ] raise: BoundaryViolation.
	self assert: #entry equals: ConformanceSharedBinding current.
	refused := Transaction atomic: [
		| fault |
		fault := [ ConformanceSharedBinding current: owned. #stored ]
			on: BoundaryViolation
			do: [ :e | e return: #BoundaryViolation ].
		ConformanceSharedBinding current: #committed.
		fault ].
	self assert: #BoundaryViolation equals: refused.
	self assert: #committed equals: ConformanceSharedBinding current.
	ConformanceSharedBinding current: nil.
	self assert: ConformanceSharedBinding current isNil
]

{ #category : #tests }
ConformanceTransferTest >> testStorageControlIsOwnerBoundAndCellsAreNeverExposed [
	| control readWrite readOnly |
	control := SharedStorage managedSize: 2 initial: nil.
	readWrite := control readWrite.
	readOnly := control readOnly.
	readWrite at: 1 put: #a.
	self assert: (readOnly at: 1) == #a.
	self assert: (readWrite at: 2) isNil.
	"The control is owner-bound (ADR-011 C.5): it never enters shared storage."
	self should: [ readWrite at: 1 put: control ] raise: BoundaryViolation.
	self assert: (control boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible.
	"Reflection reaches a reference's own slots only, never a cell (§4.14.1, §28.2)."
	self should: [ readWrite basicAt: 1 ] raise: OwnershipError.
	self should: [ readWrite instVarAt: 1 put: 3 ] raise: Error.
	"Creation validates its arguments and the initial value."
	self should: [ SharedStorage size: -1 initial: 0 ] raise: InvalidArgument.
	self should: [ SharedStorage size: 1 initial: OrderedCollection new ] raise: BoundaryViolation.
	self assert: (SharedStorage size: 0 initial: nil) size equals: 0.
	self should: [ (SharedStorage size: 0 initial: nil) at: 1 ] raise: SubscriptOutOfBounds.
	self assert: (SharedStorage size: 2 initial: 'x') printString equals: 'a SharedReference(2 readWrite)'
]

{ #category : #tests }
ConformanceTransferTest >> testGlobalsAreSharedStorage [
	| before previous |
	"A global binding may not expose a process-owned reference (§4.9; ADR-011 E.3): the store
	is rejected before the binding exists or changes; values and classes are fine. The binding
	survives the test (there is no removal protocol), so a later seed of the same image finds
	the class the previous run bound: the test asserts the binding is unchanged by a rejected
	store, not that it is absent."
	previous := Smalltalk at: #ConformanceTransferScratch ifAbsent: [ #absent ].
	self should: [ Smalltalk at: #ConformanceTransferScratch put: OrderedCollection new ] raise: BoundaryViolation.
	self assert: (Smalltalk at: #ConformanceTransferScratch ifAbsent: [ #absent ]) == previous.
	self should: [ Smalltalk at: #ConformanceTransferScratch put: [ 1 ] ] raise: BoundaryViolation.
	self assert: (Smalltalk at: #ConformanceTransferScratch ifAbsent: [ #absent ]) == previous.
	Smalltalk at: #ConformanceTransferScratch put: 3.
	self assert: (Smalltalk at: #ConformanceTransferScratch) equals: 3.
	self should: [ Smalltalk at: #ConformanceTransferScratch put: Array new ] raise: BoundaryViolation.
	self assert: (Smalltalk at: #ConformanceTransferScratch) equals: 3.
	Smalltalk at: #ConformanceTransferScratch put: OrderedCollection.
	self assert: (Smalltalk at: #ConformanceTransferScratch) == OrderedCollection.
	"The Transcript's listener registry is shared storage too: a block is rejected, a
	SafeCallable accepted (TranscriptStream >> addListener:)."
	before := Transcript.
	self should: [ before addListener: [ :text | text ] ] raise: BoundaryViolation.
	self assert: (OrderedCollection new boundaryAssessmentFor: #shared mode: #repeatedSharing) == #inadmissible.
	self assert: (3 boundaryAssessmentFor: #child mode: #repeatedSharing) == #admissible.
	self should: [ 3 boundaryAssessmentFor: #shared mode: #sideways ] raise: InvalidArgument.
	self should: [ 3 boundaryAssessmentFor: #nowhere mode: #transfer ] raise: InvalidArgument
]

{ #category : #tests }
ConformanceTransferTest >> testSharedReferenceSurvivesManagerTermination [
	<conforms: 'C-6-003'>
	| manager reference readOnly |
	"Companion §6 'shared references surviving manager termination' (§4.14.4 'Loss or
	termination of that manager does not invalidate outstanding shared references'; Companion
	§1.3): task M creates managed storage, writes through its read-write reference and answers
	the reference; after M terminated the test reads the write, writes another cell, attenuates
	to read-only and reads through it. The manager's control never crosses (owner-bound)."
	manager := Task execute: [
		| control readWrite |
		control := SharedStorage managedSize: 2 initial: 0.
		readWrite := control readWrite.
		readWrite at: 1 put: 7.
		readWrite ].
	reference := manager observation value.
	self assert: manager observation isCompleted.
	self assert: reference class == SharedReference.
	self assert: 7 equals: (reference at: 1).
	reference at: 2 put: 8.
	self assert: 8 equals: (reference at: 2).
	readOnly := reference readOnly.
	self assert: readOnly isReadOnly.
	self assert: 8 equals: (readOnly at: 2).
	self should: [ readOnly at: 1 put: 0 ] raise: OwnershipError.
	self assert: 2 equals: reference size.
	"The management capability itself is owner-bound and never crosses as a result: the child
	fails with the safe boundary failure, delivered typed (BoundaryViolation, ADR-011 F.3)."
	self should: [ (Task execute: [ SharedStorage managedSize: 1 initial: 0 ]) observation value ] raise: BoundaryViolation
]

{ #category : #tests }
ConformanceTransferTest >> testTransferUnitSealsAndDissolves [
	| region unit shared |
	region := OwnedRegion create.
	unit := TransferUnit define: region.
	self assert: region isSealed.
	self assert: unit isSealed.
	self assert: unit region == region descriptor.
	"A sealed region accepts no further unit and no structural change (§4.17.1)."
	self should: [ TransferUnit define: region ] raise: RegionSealed.
	self should: [ region registerRangeOf: (Array new: 2) from: 1 length: 1 ] raise: Error.
	"The descriptor is a read-only identity object that passes a boundary (ADR-011 C.5)."
	self assert: unit isReadOnly.
	self should: [ unit instVarAt: 1 put: nil ] raise: ProtectedObjectError.
	shared := SharedStorage size: 1 initial: nil.
	shared at: 1 put: unit.
	self assert: (shared at: 1) == unit.
	"Dissolution unseals the region; a second unseal is a state error."
	unit unseal.
	self deny: region isSealed.
	self deny: unit isSealed.
	self should: [ unit unseal ] raise: TransferStateError.
	self should: [ TransferUnit define: 3 ] raise: InvalidArgument.
	"A dissolved unit's region can be sealed again by a fresh definition."
	self assert: (TransferUnit define: region) isSealed
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testRecipientTerminatesWhileProducerInsidePublication [
	<conforms: 'F-34.3-011'>
	| script log var recipient before var receiver var producer |
	"§34.3 'transfer races with acceptance and termination' (§4.18.3, §4.20.4; Companion §1.5),
	order 1: recipient R creates its receiver, spawns producer P and terminates while P is held
	inside publication at #escrowPublishBeforeAcceptance (ADR-011 A.1, C.3): R's termination
	abandons the endpoint without waiting for P (#abandoned is observed before P moves), and the
	cancellation it requests is masked there, as an explicit abandonment's is (F-34.3-032): the
	released publication re-validates the endpoint state and sends the unit to managed discard
	(one more discarded unit, no ready endpoint), P's outcome is Succeeded, never Failed, and
	nothing is claimable — the test is not the receiving domain (OwnershipError)."
	script := ScheduleScript named: #recipientTerminatesWhileProducerInsidePublication.
	script checkpoint: #escrowPublishBeforeAcceptance for: #producer.
	script checkpoint: #recipientReturns for: #recipient.
	script checkpoint: #releasePublication.
	script order: #escrowPublishBeforeAcceptance before: #recipientReturns.
	script order: #releasePublication before: #escrowPublishBeforeAcceptance.
	log := SharedStorage size: 2 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				log at: 2 put: (Task execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				Checkpoint reach: #recipientReturns.
				#returned ].
		self assert: recipient observation value == #returned.
		receiver := log at: 1.
		producer := log at: 2.
		self assert: receiver state == #abandoned.
		self assert: producer isPending.
		Checkpoint reach: #releasePublication.
		self settle: producer ].
	self assert: producer isCompleted.
	self assert: receiver state == #abandoned.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint).
	self should: [ receiver claim ] raise: OwnershipError.
	self should: [ receiver abandon ] raise: OwnershipError
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testPublicationBeforeRecipientTermination [
	<conforms: 'F-34.3-011'>
	| script log var recipient before var receiver var producer |
	"§34.3 'transfer races with acceptance and termination', order 2: P publishes (the endpoint
	is Ready, the unit in escrow) and R terminates without claiming: the endpoint becomes
	Abandoned at R's termination and the escrowed unit goes to managed discard atomically
	(§4.20.2, §4.20.4); nothing is claimable afterwards and the unit never returns to the
	producer."
	script := ScheduleScript named: #publicationBeforeRecipientTermination.
	script checkpoint: #escrowPublished for: #producer.
	script checkpoint: #recipientReturns for: #recipient.
	script order: #escrowPublished before: #recipientReturns.
	log := SharedStorage size: 3 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				log at: 2 put: (Task execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				Checkpoint reach: #recipientReturns.
				log at: 3 put: endpoint state.
				#returned ].
		self assert: recipient observation value == #returned.
		receiver := log at: 1.
		producer := log at: 2.
		self settle: producer ].
	self assert: (log at: 3) == #ready.
	self assert: receiver state == #abandoned.
	self assert: producer isCompleted.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint).
	self should: [ receiver claim ] raise: OwnershipError
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testClaimBeforeRecipientTermination [
	<conforms: 'F-34.3-011'>
	| script log var recipient before var receiver var producer |
	"§34.3 'transfer races with acceptance and termination', order 3: R claims (the claim
	acceptance moves the unit into R's domain) and terminates: the endpoint stays Claimed, the
	unit is R-owned storage that termination makes inaccessible (Companion §1.2, §1.5 'Already
	claimed units are not returned to escrow') and is neither in escrow nor discarded. The root's
	size crosses as a value."
	script := ScheduleScript named: #claimBeforeRecipientTermination.
	script thread: #recipient sequence: #(claimAccepted recipientReturns).
	log := SharedStorage size: 3 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				log at: 2 put: (Task execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				log at: 3 put: endpoint claim size.
				Checkpoint reach: #recipientReturns.
				#returned ].
		self assert: recipient observation value == #returned.
		receiver := log at: 1.
		producer := log at: 2.
		self settle: producer ].
	self assert: 3 equals: (log at: 3).
	self assert: receiver state == #claimed.
	self assert: producer isCompleted.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint).
	self should: [ receiver claim ] raise: OwnershipError
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testMutationAfterUnitDefinitionFailsPublication [
	<conforms: 'F-34.3-026'>
	| log recipient before |
	"§34.3 'transfer validation after mutation of a previously defined unit' (§4.18.3 'current
	outgoing references', §4.17.2): the producer defines its unit, then stores a reference to
	producer-owned storage outside the unit into the root and completes; publication validates
	the current references and fails safely — the receiver is #failed, claim delivers the
	boundary failure as a safe description, no escrow exists. The control stores a value instead
	and the claim answers the root."
	log := SharedStorage size: 5 initial: nil.
	before := self footprint.
	recipient := Task
		execute: [
			| endpoint producer control |
			endpoint := TransferReceiver new.
			producer := (Task execute: [
				| var root result |
				result := TransferResult build: [ root := Array new: 3 ].
				root at: 1 put: OrderedCollection new.
				result ] transferTo: endpoint) observation.
			log at: 1 put: ([ endpoint claim. #claimed ] on: Error do: [ :e | e return: e class name ]).
			log at: 2 put: endpoint state.
			"The endpoint fails before the producer's own outcome is published: a claimer that arrives
			in between finds the producer pending (ADR-011, implementation notes), so await it."
			producer awaitOutcome.
			log at: 3 put: producer state.
			control := TransferReceiver new.
			[ | var root result |
			  result := TransferResult build: [ root := Array new: 3 ].
			  root at: 1 put: 'value'.
			  result ] futureTransferTo: control.
			log at: 4 put: (control claim at: 1).
			log at: 5 put: control state.
			#done ].
	self assert: recipient observation value == #done.
	self assert: ((log at: 1) == #IndependentFailure or: [ (log at: 1) == #BoundaryViolation ]).
	self assert: (log at: 2) == #failed.
	self assert: (log at: 3) == #failed.
	self assert: 'value' equals: (log at: 4).
	self assert: (log at: 5) == #claimed.
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testCancellationBeforeClaimAcceptance [
	<conforms: 'F-34.3-028'>
	| script log var recipient before receiver |
	"§34.3 'cancellation before and after claim acceptance' (§4.19.2 'Cancellation before
	acceptance: no ownership change occurs'; §4.20.4), order 1: recipient task T claims a Ready
	endpoint and is cancelled at the runtime-internal checkpoint #claimBeforeAcceptance (ADR-011
	A.1): T is Cancelled, its ensure: logs no root, the endpoint is abandoned at T's termination
	and the unit is discarded."
	script := ScheduleScript named: #cancelBeforeClaimAcceptance.
	script checkpoint: #claimBeforeAcceptance for: #recipient.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #claimBeforeAcceptance.
	log := SharedStorage size: 2 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint var root |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				[ TransferResult build: [ Array new: 3 ] ] futureTransferTo: endpoint.
				[ endpoint state == #ready ] whileFalse: [ Processor yield ].
				[ root := endpoint claim.
				  Checkpoint reach: #claimReturned ]
					ensure: [ log at: 2 put: (root ifNil: [ #none ] ifNotNil: [ :r | r size ]) ] ].
		Checkpoint await: #claimBeforeAcceptance.
		recipient cancel.
		Checkpoint reach: #cancelRequested.
		self settle: recipient observation ].
	receiver := log at: 1.
	self assert: recipient observation isCancelled.
	self assert: (log at: 2) == #none.
	self assert: receiver state == #abandoned.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testCancellationAfterClaimAcceptance [
	<conforms: 'F-34.3-028'>
	| script log var recipient before receiver |
	"§34.3 'cancellation before and after claim acceptance' (§4.19.2 'Cancellation after
	acceptance: ownership remains with the recipient ... cancellation does not return the unit to
	escrow'), order 2: T is cancelled at the checkpoint right after claim returned: T is
	Cancelled but its ensure: logs the root's size, the endpoint is Claimed and the unit is
	T-owned — neither in escrow nor discarded."
	script := ScheduleScript named: #cancelAfterClaimAcceptance.
	script checkpoint: #claimReturned for: #recipient.
	script checkpoint: #cancelRequested.
	script order: #cancelRequested before: #claimReturned.
	log := SharedStorage size: 2 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint var root |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				[ TransferResult build: [ Array new: 3 ] ] futureTransferTo: endpoint.
				[ endpoint state == #ready ] whileFalse: [ Processor yield ].
				[ root := endpoint claim.
				  Checkpoint reach: #claimReturned ]
					ensure: [ log at: 2 put: (root ifNil: [ #none ] ifNotNil: [ :r | r size ]) ] ].
		Checkpoint await: #claimReturned.
		recipient cancel.
		Checkpoint reach: #cancelRequested.
		self settle: recipient observation ].
	receiver := log at: 1.
	self assert: recipient observation isCancelled.
	self assert: 3 equals: (log at: 2).
	self assert: receiver state == #claimed.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testRepeatedClaimIsRejected [
	<conforms: 'F-34.3-029'>
	| log recipient |
	"§34.3 'repeated claim rejection' (§4.19.3 'Claimed: signal AlreadyClaimed', §9.5 'Repeated
	claims fail with a defined already-claimed condition'): the first claim answers the root,
	the second signals AlreadyClaimed, the first root stays usable by the recipient and the state
	stays #claimed."
	log := SharedStorage size: 4 initial: nil.
	recipient := Task
		execute: [
			| endpoint root |
			endpoint := TransferReceiver new.
			[ TransferResult build: [ Array with: 1 with: 2 with: 3 ] ] futureTransferTo: endpoint.
			root := endpoint claim.
			log at: 1 put: root size.
			log at: 2 put: ([ endpoint claim. #claimedAgain ] on: AlreadyClaimed do: [ :e | e return: #alreadyClaimed ]).
			root at: 1 put: 9.
			log at: 3 put: (root at: 1).
			log at: 4 put: endpoint state.
			#done ].
	self assert: recipient observation value == #done.
	self assert: 3 equals: (log at: 1).
	self assert: (log at: 2) == #alreadyClaimed.
	self assert: 9 equals: (log at: 3).
	self assert: (log at: 4) == #claimed
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testClaimAndAbandonmentAreOrderedAgainstTheEndpointState [
	<conforms: 'F-34.3-030'>
	| log recipient before |
	"§34.3 'claim racing with abandonment' (§4.20.5), the two sequential orders inside the one
	receiving domain of M2 — the concurrent race is
	mt-conformance::ledger_rows::claim_racing_abandonment_accepts_exactly_one (ADR-011 I): claim
	then abandon leaves the unit the recipient's and abandon signals TransferStateError; abandon
	then claim delivers TransferAbandoned and establishes no recipient authority; in neither
	order is a unit both delivered and discarded."
	log := SharedStorage size: 6 initial: nil.
	before := self footprint.
	recipient := Task
		execute: [
			| first second root |
			first := TransferReceiver new.
			[ TransferResult build: [ Array with: 1 with: 2 with: 3 ] ] futureTransferTo: first.
			root := first claim.
			log at: 1 put: root size.
			log at: 2 put: ([ first abandon. #abandoned ] on: TransferStateError do: [ :e | e return: #stateError ]).
			log at: 3 put: first state.
			second := TransferReceiver new.
			[ TransferResult build: [ Array new: 3 ] ] futureTransferTo: second.
			[ second state == #ready ] whileFalse: [ Processor yield ].
			second abandon.
			log at: 4 put: second state.
			log at: 5 put: ([ second claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
			log at: 6 put: (root at: 1).
			#done ].
	self assert: recipient observation value == #done.
	self assert: 3 equals: (log at: 1).
	self assert: (log at: 2) == #stateError.
	self assert: (log at: 3) == #claimed.
	self assert: (log at: 4) == #abandoned.
	self assert: (log at: 5) == #abandonedCondition.
	self assert: 1 equals: (log at: 6).
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testRecipientTerminatesWhileProducerPending [
	<conforms: 'F-34.3-031'>
	| script log var recipient before var receiver var producer |
	"§34.3 'recipient termination while a producer is pending' (§4.20.4 'It has the effects of
	explicit abandonment', 'It does not wait for a noncooperating producer to terminate', 'The
	producer remains subject to its own cleanup'; Companion §1.5; ADR-041 K), order 1: R spawns P,
	which holds at an application checkpoint before offering its result, and returns without
	claiming. P is cancelled there, and its cleanup block is held in turn: by then R's outcome is
	established and the endpoint #abandoned, while P is pending. Released, the block runs to its end
	and still reads the root of P's unit (§4.20.2 'no unaccepted unit is silently taken from it'). It
	ran once, P is cancelled, and no unit was discarded."
	script := ScheduleScript named: #recipientTerminatesWhileProducerPending.
	script checkpoint: #producerWorking for: #producer.
	script checkpoint: #recipientReturns for: #recipient.
	script checkpoint: #cleanupGoesOn for: #producer.
	script checkpoint: #terminationSeen.
	script order: #producerWorking before: #recipientReturns.
	script order: #terminationSeen before: #producerWorking.
	script order: #terminationSeen before: #cleanupGoesOn.
	log := SharedStorage size: 4 initial: nil.
	log at: 3 put: 0.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				log at: 2 put: (Task execute: [
					| region root unit |
					Processor activeProcess name: 'producer'.
					region := OwnedRegion create.
					root := region allocateDuring: [ Array new: 3 ].
					unit := TransferUnit define: region.
					[ Checkpoint reach: #producerWorking.
					  TransferResult root: root unit: unit ]
						ensure: [
							log at: 3 put: (log at: 3) + 1.
							Checkpoint reach: #cleanupGoesOn.
							log at: 4 put: root size ] ] transferTo: endpoint) observation.
				Checkpoint reach: #recipientReturns.
				#returned ].
		self assert: recipient observation value == #returned.
		receiver := log at: 1.
		producer := log at: 2.
		self assert: receiver state == #abandoned.
		Checkpoint await: #cleanupGoesOn.
		self assert: producer isPending.
		self assert: (log at: 4) isNil.
		Checkpoint reach: #terminationSeen.
		self settle: producer ].
	self assert: producer isCancelled.
	self assert: 1 equals: (log at: 3).
	self assert: 3 equals: (log at: 4).
	self assert: receiver state == #abandoned.
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testProducerPublishesBeforeRecipientTerminates [
	<conforms: 'F-34.3-031'>
	| script log var recipient before var receiver var producer |
	"§34.3 'recipient termination while a producer is pending', order 2 (the control): P
	publishes first — the endpoint is #ready when R returns — and R's termination abandons the
	Ready endpoint, discarding the escrowed unit; P's outcome is Succeeded."
	script := ScheduleScript named: #producerPublishesBeforeRecipientTerminates.
	script checkpoint: #escrowPublished for: #producer.
	script checkpoint: #recipientReturns for: #recipient.
	script order: #escrowPublished before: #recipientReturns.
	log := SharedStorage size: 3 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				log at: 1 put: endpoint.
				log at: 2 put: (Task execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				Checkpoint reach: #recipientReturns.
				log at: 3 put: endpoint state.
				#returned ].
		self assert: recipient observation value == #returned.
		receiver := log at: 1.
		producer := log at: 2.
		self settle: producer ].
	self assert: (log at: 3) == #ready.
	self assert: producer isCompleted.
	self assert: receiver state == #abandoned.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testAbandonmentWhileProducerInsidePublication [
	<conforms: 'F-34.3-032'>
	| script log var recipient before |
	"§34.3 'late producer completion after endpoint abandonment' (§4.20.2 'If a valid transfer
	result subsequently reaches publication, the runtime atomically revokes producer authority
	and sends the unit directly to managed discard. It never becomes claimable'), order 1: the
	recipient abandons the Pending endpoint while P is held inside masked publication at
	#escrowPublishBeforeAcceptance (the hold keeps the mask, so the abandonment's cancellation
	request is not delivered there, ADR-011 A.1, C.3): the released publication completes into
	managed discard, the endpoint stays Abandoned, claim delivers the abandoned condition and P
	is Completed, never Failed."
	script := ScheduleScript named: #abandonWhileProducerInsidePublication.
	script checkpoint: #escrowPublishBeforeAcceptance for: #producer.
	script checkpoint: #abandonRequested for: #recipient.
	script order: #abandonRequested before: #escrowPublishBeforeAcceptance.
	log := SharedStorage size: 4 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint producer |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				producer := (Task execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				Checkpoint await: #escrowPublishBeforeAcceptance.
				endpoint abandon.
				Checkpoint reach: #abandonRequested.
				[ producer isPending ] whileTrue: [ Processor yield ].
				log at: 1 put: endpoint state.
				log at: 2 put: producer state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
				#done ].
		self assert: recipient observation value == #done ].
	self assert: (log at: 1) == #abandoned.
	self assert: (log at: 2) == #completed.
	self assert: (log at: 3) == #abandonedCondition.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testAbandonmentBeforeProducerOffers [
	<conforms: 'F-34.3-032'>
	| script log var recipient before |
	"§34.3 'late producer completion after endpoint abandonment', order 2 (§4.20.2 'If the
	producer instead fails or is cancelled before offering a transfer result, no unaccepted unit
	is silently taken from it'): the abandonment of the Pending endpoint requests P's
	cancellation while P holds at an application checkpoint before offering; P is cancelled
	there and its ensure: still reads its unit's root; the endpoint is Abandoned, claim delivers
	the abandoned condition and no unit was discarded."
	script := ScheduleScript named: #abandonBeforeProducerOffers.
	script checkpoint: #producerWorking for: #producer.
	script checkpoint: #abandonRequested for: #recipient.
	script order: #abandonRequested before: #producerWorking.
	log := SharedStorage size: 5 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint producer |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				producer := (Task execute: [
					| region root unit |
					Processor activeProcess name: 'producer'.
					region := OwnedRegion create.
					root := region allocateDuring: [ Array new: 3 ].
					unit := TransferUnit define: region.
					[ Checkpoint reach: #producerWorking.
					  TransferResult root: root unit: unit ]
						ensure: [ log at: 5 put: root size ] ] transferTo: endpoint) observation.
				Checkpoint await: #producerWorking.
				endpoint abandon.
				Checkpoint reach: #abandonRequested.
				[ producer isPending ] whileTrue: [ Processor yield ].
				log at: 1 put: endpoint state.
				log at: 2 put: producer state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
				#done ].
		self assert: recipient observation value == #done ].
	self assert: (log at: 1) == #abandoned.
	self assert: (log at: 2) == #cancelled.
	self assert: (log at: 3) == #abandonedCondition.
	self assert: 3 equals: (log at: 5).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testAbandonmentAfterReady [
	<conforms: 'F-34.3-032'>
	| script log var recipient before |
	"§34.3 'late producer completion after endpoint abandonment', order 3 (§4.20.2 'For a Ready
	endpoint: the endpoint becomes Abandoned and its escrowed unit becomes inaccessible under
	managed discard, atomically'; §4.20.3 idempotence): the recipient abandons after
	#escrowPublished: Abandoned and discarded at once, claim delivers the abandoned condition, a
	second abandon is a no-op and P's outcome is Completed."
	script := ScheduleScript named: #abandonAfterReady.
	script checkpoint: #escrowPublished for: #producer.
	script checkpoint: #readyObserved for: #recipient.
	script order: #escrowPublished before: #readyObserved.
	log := SharedStorage size: 5 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint producer |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				producer := (Task execute: [ Processor activeProcess name: 'producer'. TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
				Checkpoint reach: #readyObserved.
				log at: 1 put: endpoint state.
				endpoint abandon.
				log at: 2 put: endpoint state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
				log at: 4 put: ([ endpoint abandon. #idempotent ] on: Error do: [ :e | e return: e class name ]).
				[ producer isPending ] whileTrue: [ Processor yield ].
				log at: 5 put: producer state.
				#done ].
		self assert: recipient observation value == #done ].
	self assert: (log at: 1) == #ready.
	self assert: (log at: 2) == #abandoned.
	self assert: (log at: 3) == #abandonedCondition.
	self assert: (log at: 4) == #idempotent.
	self assert: (log at: 5) == #completed.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testManagedDiscardLeavesNothingClaimable [
	<conforms: 'F-34.3-033'>
	| log recipient before |
	"§34.3 'managed discard without authority revival through retained aliases' (§4.20.1), the
	consequences observable in the image — the barrier assertion on retained aliases is
	mt-conformance::ledger_rows::managed_discard_revives_no_authority_through_retained_aliases
	(ADR-011 I): after a Ready endpoint is abandoned its state is #abandoned, claim delivers the
	abandoned condition, abandoning again is idempotent, the unit counts as discarded and the
	producer's outcome stays Completed; no retained reference of the producer ever reaches the
	recipient (its root crossed only as a size)."
	log := SharedStorage size: 4 initial: nil.
	before := self footprint.
	recipient := Task
		execute: [
			| endpoint producer |
			endpoint := TransferReceiver new.
			producer := (Task execute: [ TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
			[ endpoint state == #ready ] whileFalse: [ Processor yield ].
			endpoint abandon.
			log at: 1 put: endpoint state.
			log at: 2 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
			log at: 3 put: ([ endpoint abandon. #idempotent ] on: Error do: [ :e | e return: e class name ]).
			log at: 4 put: producer state.
			#done ].
	self assert: recipient observation value == #done.
	self assert: (log at: 1) == #abandoned.
	self assert: (log at: 2) == #abandonedCondition.
	self assert: (log at: 3) == #idempotent.
	self assert: (log at: 4) == #completed.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testBorrowersRetainedAliasRevivesNothingAfterDiscard [
	<conforms: 'F-34.3-033'>
	| log before recipient descriptor process |
	"§34.3 'managed discard without authority revival through retained aliases' (§4.16.1,
	§4.20.1, §8.11; ADR-018 M.2), the in-image leg with a structured borrower: a producer lends
	its whole region to a fork of its TaskScope, which writes, returns its lease explicitly and
	keeps its alias — the alias faults with OwnershipError at once, the returned grant leaving no
	authority behind, while the producer reaches the region again. The producer then defines
	the region as a unit and publishes it; the recipient abandons the endpoint, so the unit is
	discarded; and neither the region's descriptor nor the borrower's Process reference, both
	kept by the test, revives any authority: the descriptor names the region but selecting it as
	an allocation domain fails with OwnershipError, and the Process reference answers its name
	and no lifecycle query."
	log := SharedStorage size: 7 initial: nil.
	before := self footprint.
	recipient := Task
		execute: [
			| endpoint producer |
			endpoint := TransferReceiver new.
			producer := (Task
				execute: [
					| region buffer |
					region := OwnedRegion create.
					buffer := region allocateDuring: [ Array new: 2 ].
					log at: 1 put: region descriptor.
					TaskScope run: [ :scope |
						scope
							fork: [ :authority |
								Processor activeProcess name: 'borrower033'.
								buffer at: 1 put: #lent.
								authority leases first return.
								log at: 2 put: Processor activeProcess.
								log at: 3 put: ([ buffer at: 1. #reached ] on: OwnershipError do: [ :e | e return: #OwnershipError ]).
								#returned ]
							under: (BorrowRequest exclusive: region control wholeRegionFootprint).
						scope join ].
					log at: 4 put: (buffer at: 1).
					TransferResult root: buffer unit: (TransferUnit define: region) ]
				transferTo: endpoint) observation.
			[ endpoint state == #ready ] whileFalse: [ Processor yield ].
			endpoint abandon.
			log at: 5 put: endpoint state.
			log at: 6 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
			log at: 7 put: producer state.
			#done ].
	self assert: recipient observation value == #done.
	self assert: #OwnershipError equals: (log at: 3).
	self assert: #lent equals: (log at: 4).
	self assert: #abandoned equals: (log at: 5).
	self assert: #abandonedCondition equals: (log at: 6).
	self assert: #completed equals: (log at: 7).
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint).
	descriptor := log at: 1.
	self assert: descriptor class == RegionDescriptor.
	self assert: descriptor regionId isInteger.
	self should: [ AllocationDomain select: descriptor during: [ Array new: 1 ] ] raise: OwnershipError.
	process := log at: 2.
	self assert: process class == Process.
	self assert: 'borrower033' equals: process name.
	self should: [ process isTerminated ] raise: OwnershipError
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testNoImplicitClaimOfTransferResultStorage [
	<conforms: 'F-34.3-112'>
	| var log var recipient |
	"§34.3 'no implicit claim of transfer-result storage' (§4.18.1 'Ordinary value or join must
	not implicitly claim the transfer', §9.5, §9.8.5 'It cannot claim storage, expose escrowed
	contents, or discharge an unclaimed-result obligation'): transfer-result creation answers the
	designated receiver, not a result-observation handle (§8.11.3), and the receiver has no value
	protocol; on the producer's observation handle (through Task execute:transferTo:) value and
	awaitOutcome answer no contents — the transfer-mode child's outcome is Succeeded with nil
	(ADR-011 C.3) — and claim nothing: the endpoint stays #ready until one claim answers the root."
	log := SharedStorage size: 8 initial: nil.
	recipient := Task
		execute: [
			| endpoint |
			endpoint := TransferReceiver new.
			log at: 8 put: ([ TransferResult build: [ Array new: 3 ] ] futureTransferTo: endpoint) == endpoint.
			log at: 1 put: endpoint state.
			log at: 2 put: ([ endpoint value. #answered ] on: MessageNotUnderstood do: [ :e | e return: #rejected ]).
			log at: 3 put: ([ endpoint join. #answered ] on: MessageNotUnderstood do: [ :e | e return: #rejected ]).
			log at: 4 put: ([ endpoint awaitOutcome. #answered ] on: MessageNotUnderstood do: [ :e | e return: #rejected ]).
			log at: 5 put: endpoint state.
			log at: 6 put: endpoint claim size.
			log at: 7 put: endpoint state.
			#done ]
		under: #(log).
	self assert: recipient observation value == #done.
	self assert: (log at: 8).
	self assert: ((log at: 1) == #pending or: [ (log at: 1) == #ready ]).
	self assert: (log at: 2) == #rejected.
	self assert: (log at: 3) == #rejected.
	self assert: (log at: 4) == #rejected.
	self assert: ((log at: 5) == #pending or: [ (log at: 5) == #ready ]).
	self assert: 3 equals: (log at: 6).
	self assert: (log at: 7) == #claimed.
	"The producer's own observation handle: nil and a succeeded outcome, nothing claimed."
	log := SharedStorage size: 5 initial: nil.
	recipient := Task
		execute: [
			| endpoint producer |
			endpoint := TransferReceiver new.
			producer := (Task execute: [ TransferResult build: [ Array new: 3 ] ] transferTo: endpoint) observation.
			log at: 1 put: producer value.
			log at: 2 put: producer awaitOutcome isSucceeded.
			log at: 3 put: endpoint state.
			log at: 4 put: endpoint claim size.
			log at: 5 put: endpoint state.
			#done ]
		under: #(log).
	self assert: recipient observation value == #done.
	self assert: (log at: 1) isNil.
	self assert: (log at: 2).
	self assert: (log at: 3) == #ready.
	self assert: 3 equals: (log at: 4).
	self assert: (log at: 5) == #claimed
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testTransferReceiverCaptureGrantsObservationOnly [
	<conforms: 'F-34.3-146'>
	| receiver observer claimer |
	"§34.3 'owned, borrowed, and actor-exclusive captures being rejected' (§6.9.3; §8.11.2
	'Transfer receiver ... bound to its receiving ownership domain'; ADR-011 C.5), the
	transfer-receiver leg of SafeCallableTest >> testOwnedAndOwnerBoundCapturesAreRejected: a
	receiver is neither owned storage nor an owner-bound capability but a non-authorizing
	reference, so a safe callable may capture it and observe its state anywhere, while claim and
	abandon through the capture fail with OwnershipError before inspection in every process but
	the recipient's (§8.11.8) — the futures deliver that failure typed, as OwnershipError (ADR-011
	F.3) — and the endpoint is unchanged."
	receiver := TransferReceiver new.
	self assert: receiver state == #pending.
	observer := [ receiver state ] asSafeCallable.
	self assert: observer value == #pending.
	self assert: ([ observer value ] future) value == #pending.
	claimer := [ receiver claim ] asSafeCallable.
	self should: [ ([ claimer value ] future) value ] raise: OwnershipError.
	self should: [ ([ receiver abandon ] future) value ] raise: OwnershipError.
	self assert: receiver state == #pending.
	self assert: (receiver boundaryAssessmentFor: #child mode: #repeatedSharing) == #admissible
]

{ #category : #'tests - assessment' }
ConformanceTransferTest >> testOutgoingReferenceMutationBetweenAssessmentAndAcceptance [
	<conforms: 'C-6-010'>
	| log recipient before |
	"Companion §6 'outgoing-reference mutation between preliminary checking and acceptance'
	(Companion §5.3 'A preliminary assessment does not ... freeze outgoing references', §5.4):
	the producer assesses an element of its transfer root for transfer (admissible), then stores
	a reference to producer-owned storage outside the unit into the root and completes: the
	actual publication validates again and rejects — receiver #failed, claim delivers the safe
	failure, no escrow and no recipient authority. The assessment was data, never authority."
	log := SharedStorage size: 4 initial: nil.
	before := self footprint.
	recipient := Task
		execute: [
			| endpoint producer |
			endpoint := TransferReceiver new.
			producer := (Task execute: [
				| var root result |
				result := TransferResult build: [ root := Array with: 1 with: 'two' with: 3 ].
				log at: 1 put: ((root at: 2) boundaryAssessmentFor: #child mode: #transfer).
				root at: 2 put: OrderedCollection new.
				result ] transferTo: endpoint) observation.
			log at: 2 put: ([ endpoint claim. #claimed ] on: Error do: [ :e | e return: e class name ]).
			log at: 3 put: endpoint state.
			"The endpoint fails before the producer's own outcome is published: a claimer that arrives
			in between finds the producer pending (ADR-011, implementation notes), so await it."
			producer awaitOutcome.
			log at: 4 put: producer state.
			#done ].
	self assert: recipient observation value == #done.
	self assert: (log at: 1) == #admissible.
	self deny: (log at: 2) == #claimed.
	self assert: (log at: 3) == #failed.
	self assert: (log at: 4) == #failed.
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint).
	self assert: (self discardedUnitsOf: before) equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - assessment' }
ConformanceTransferTest >> testAssessedThenAbandonedBeforePublication [
	<conforms: 'C-6-015'>
	<conforms: 'C-6-016'>
	| script log var recipient before trace |
	"Companion §6 'a positive shareability assessment becoming stale through revocation' and
	'actual boundary validation rejecting that stale assessment without partial effect'
	(Companion §5.3 'A positive assessment may become stale before use', §5.4), order 1:
	producer P assesses the elements of its transfer root (admissible), logs the verdict, marks
	#assessed and offers its result; its publication holds at #escrowPublishBeforeAcceptance
	(masked: the cancellation the abandonment requests is recorded, never delivered, ADR-011
	C.3) while the recipient abandons the Pending endpoint — the revocation a holder can observe
	in M2 (ADR-011 I). The released publication re-validates: the recorded assessment is
	unchanged data while the endpoint is Abandoned, the publication establishes nothing claimable
	(claim delivers the abandoned condition), the unit goes to managed discard without ever
	entering escrow, no recipient authority exists and P's outcome is Completed, not Failed. The
	hold cannot be an application
	checkpoint: parked there, P would be cancelled by the abandonment before offering (§4.20.2),
	which is F-34.3-032's order 2, not a stale assessment."
	script := ScheduleScript named: #assessedThenAbandonedBeforePublication.
	script thread: #producer sequence: #(assessed escrowPublishBeforeAcceptance).
	script checkpoint: #abandonRequested for: #recipient.
	script order: #abandonRequested before: #escrowPublishBeforeAcceptance.
	log := SharedStorage size: 5 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint producer |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				producer := (Task execute: [
					| var root result |
					Processor activeProcess name: 'producer'.
					result := TransferResult build: [ root := Array with: 1 with: 'two' ].
					log at: 1 put: ((root at: 2) boundaryAssessmentFor: #child mode: #transfer).
					Checkpoint reach: #assessed.
					result ] transferTo: endpoint) observation.
				Checkpoint await: #escrowPublishBeforeAcceptance.
				log at: 5 put: endpoint state.
				endpoint abandon.
				Checkpoint reach: #abandonRequested.
				[ producer isPending ] whileTrue: [ Processor yield ].
				log at: 2 put: endpoint state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
				log at: 4 put: producer state.
				#done ].
		self assert: recipient observation value == #done ].
	trace := RuntimeDiagnostics checkpointTrace.
	self assert: (log at: 1) == #admissible.
	self assert: (log at: 5) == #pending.
	self assert: (log at: 2) == #abandoned.
	self assert: (log at: 3) == #abandonedCondition.
	self assert: (log at: 4) == #completed.
	self assert: (trace indexOf: #assessed) < (trace indexOf: #abandonBeforeAcceptance).
	"The resumed publication re-validated and discarded: the unit never entered escrow, so the
	trace has no pass of #escrowPublished (ADR-011 C.3)."
	self deny: (trace includes: #escrowPublished).
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint).
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - assessment' }
ConformanceTransferTest >> testAssessedThenPublishedThenAbandoned [
	<conforms: 'C-6-015'>
	<conforms: 'C-6-016'>
	| script log var recipient before |
	"Companion §6 'a positive shareability assessment becoming stale through revocation' and
	'actual boundary validation rejecting that stale assessment without partial effect', order 2
	(the control): P assesses and publishes (Ready) before the recipient abandons at
	#escrowPublished: the assessment stays positive data, the escrowed unit is discarded with
	the abandonment, claim delivers the abandoned condition, P is Completed."
	script := ScheduleScript named: #assessedThenPublishedThenAbandoned.
	script checkpoint: #escrowPublished for: #producer.
	script checkpoint: #readyObserved for: #recipient.
	script order: #escrowPublished before: #readyObserved.
	log := SharedStorage size: 5 initial: nil.
	before := self footprint.
	self runSchedule: script during: [
		recipient := Task
			execute: [
				| endpoint producer |
				Processor activeProcess name: 'recipient'.
				endpoint := TransferReceiver new.
				producer := (Task execute: [
					| var root result |
					Processor activeProcess name: 'producer'.
					result := TransferResult build: [ root := Array with: 1 with: 'two' ].
					log at: 1 put: ((root at: 2) boundaryAssessmentFor: #child mode: #transfer).
					result ] transferTo: endpoint) observation.
				Checkpoint reach: #readyObserved.
				log at: 5 put: endpoint state.
				endpoint abandon.
				[ producer isPending ] whileTrue: [ Processor yield ].
				log at: 2 put: endpoint state.
				log at: 3 put: ([ endpoint claim. #claimed ] on: TransferAbandoned do: [ :e | e return: #abandonedCondition ]).
				log at: 4 put: producer state.
				#done ].
		self assert: recipient observation value == #done ].
	self assert: (log at: 1) == #admissible.
	self assert: (log at: 5) == #ready.
	self assert: (log at: 2) == #abandoned.
	self assert: (log at: 3) == #abandonedCondition.
	self assert: (log at: 4) == #completed.
	self assert: (self discardedUnitsOf: before) + 1 equals: (self discardedUnitsOf: self footprint)
]

{ #category : #'tests - assessment' }
ConformanceTransferTest >> testDissolvedUnitFailsPublicationAfterPositiveAssessment [
	<conforms: 'C-6-016'>
	| log recipient before |
	"Companion §6 'actual boundary validation rejecting that stale assessment without partial
	effect', the same-process revocation (ADR-011 I: unit dissolution is the other revocation a
	holder can observe in M2): the producer assesses its result's elements (admissible), then
	dissolves the unit and completes: publication finds no sealed unit and fails safely — the
	receiver is #failed, claim delivers the failure, no escrow exists."
	log := SharedStorage size: 4 initial: nil.
	before := self footprint.
	recipient := Task
		execute: [
			| endpoint producer |
			endpoint := TransferReceiver new.
			producer := (Task execute: [
				| var root result |
				result := TransferResult build: [ root := Array with: 1 with: 'two' ].
				log at: 1 put: ((root at: 2) boundaryAssessmentFor: #child mode: #transfer).
				result unit unseal.
				result ] transferTo: endpoint) observation.
			log at: 2 put: ([ endpoint claim. #claimed ] on: Error do: [ :e | e return: e class name ]).
			log at: 3 put: endpoint state.
			"The endpoint fails before the producer's own outcome is published: a claimer that arrives
			in between finds the producer pending (ADR-011, implementation notes), so await it."
			producer awaitOutcome.
			log at: 4 put: producer state.
			#done ].
	self assert: recipient observation value == #done.
	self assert: (log at: 1) == #admissible.
	self deny: (log at: 2) == #claimed.
	self assert: (log at: 3) == #failed.
	self assert: (log at: 4) == #failed.
	self assert: (self readyEndpointsOf: before) equals: (self readyEndpointsOf: self footprint)
]

{ #category : #tests }
ConformanceTransferTest >> testAReadyResultIsClaimableHoweverLate [
	<conforms: 'F-34.3-337'>
	| report recipient |
	"§34.3 'a Ready endpoint remaining claimable while its receiving domain lives, whatever time
	passes and although its producer has terminated, with a later claim succeeding (§4.20.6)': the
	producer has published and ended, and a cancellation of it comes too late. The clock moves on,
	collections run, and other results are produced and claimed; the endpoint is #ready still, and
	its claim answers the producer's object, which the recipient writes as its owner."
	report := SharedStorage size: 5 initial: nil.
	recipient := Task execute: [
		| endpoint producer start root |
		endpoint := TransferReceiver new.
		producer := Task
			execute: [ TransferResult build: [ Array with: #kept337 ] ]
			transferTo: endpoint.
		report at: 1 put: producer observation awaitOutcome isSucceeded.
		producer cancel.
		start := SystemClock monotonicMillis.
		[ SystemClock monotonicMillis - start < 2 ] whileTrue: [ Processor yield ].
		RuntimeDiagnostics collectGarbage.
		#(1 2 3) do: [ :i |
			| other |
			other := TransferReceiver new.
			[ TransferResult build: [ Array with: i ] ] futureTransferTo: other.
			other claim.
			RuntimeDiagnostics collectGarbage ].
		report at: 2 put: endpoint state.
		root := endpoint claim.
		report at: 3 put: (root at: 1).
		root at: 1 put: #written.
		report at: 4 put: (root at: 1).
		report at: 5 put: endpoint state ].
	recipient observation value.
	self assert: (report at: 1).
	self assert: #ready equals: (report at: 2).
	self assert: #kept337 equals: (report at: 3).
	self assert: #written equals: (report at: 4).
	self assert: #claimed equals: (report at: 5)
]

{ #category : #'tests - endpoints' }
ConformanceTransferTest >> testAReceiverLetsGoOfWhatWasClaimed [
	"§4.12.4: an endpoint holds the values of its outcome until its claim. So the receiver keeps nothing alive that the
	claimer has let go of."
	| receiver weak |
	receiver := TransferReceiver new.
	[ TransferResult build: [ Array with: #produced ] ] futureTransferTo: receiver.
	weak := self class weaklyClaimedFrom: receiver.
	RuntimeDiagnostics collectGarbage.
	self assert: (weak at: 1) isNil.
	self assert: receiver isClaimed.
	self should: [ receiver claim ] raise: AlreadyClaimed
]

{ #category : #support }
ConformanceTransferTest class >> weaklyClaimedFrom: aReceiver [
	^ RuntimeDiagnostics withoutLevelZeroDo: [ WeakArray with: aReceiver claim ]
]
